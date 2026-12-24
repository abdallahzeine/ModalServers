//! Reads the header of a GGUF file on Hugging Face without downloading the weights.

use std::collections::HashMap;

use reqwest::Response;
use serde::{Deserialize, Serialize};

/// Headers are a few MB, mostly the tokenizer. Anything past this is not a header.
const MAX_HEADER: usize = 96 * 1024 * 1024;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct GgufInfo {
    pub architecture: String,
    pub context_length: Option<u32>,
    pub layers: u32,
    /// Mixture of experts: how many there are, how many each token uses, and their share of the file.
    pub experts: u32,
    pub experts_used: u32,
    pub expert_share: f64,
    /// The file contains multi-token prediction layers.
    pub builtin_mtp: bool,
    /// Cached values per token, summed over layers that keep the whole context.
    pub kv_full_k: u64,
    pub kv_full_v: u64,
    /// The same for layers that only keep `sliding_window` tokens.
    pub kv_swa_k: u64,
    pub kv_swa_v: u64,
    pub sliding_window: Option<u32>,
    /// The model has a sliding window, but not which layers use it; all are counted as full.
    pub swa_unknown: bool,
}

#[derive(Debug, Clone)]
enum Value {
    Int(i64),
    Text(String),
    List(Vec<i64>),
    Other,
}

struct Reader {
    response: Option<Response>,
    buffer: Vec<u8>,
    position: usize,
}

impl Reader {
    async fn take(&mut self, n: usize) -> Result<&[u8], String> {
        let end = self.position.checked_add(n).filter(|e| *e <= MAX_HEADER).ok_or("The GGUF header is damaged.")?;
        while self.buffer.len() < end {
            let chunk = match &mut self.response {
                Some(r) => r.chunk().await.map_err(|e| format!("The connection to Hugging Face dropped: {e}"))?,
                None => None,
            };
            self.buffer.extend_from_slice(&chunk.ok_or("The GGUF header ends too early.")?);
        }
        let start = std::mem::replace(&mut self.position, end);
        Ok(&self.buffer[start..end])
    }

    async fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4).await?.try_into().unwrap()))
    }

    async fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take(8).await?.try_into().unwrap()))
    }

    async fn string(&mut self) -> Result<String, String> {
        let n = self.u64().await? as usize;
        Ok(String::from_utf8_lossy(self.take(n).await?).into_owned())
    }

    /// Numbers and booleans as integers, None for floats.
    async fn scalar(&mut self, kind: u32) -> Result<Option<i64>, String> {
        let size = match kind {
            0 | 1 | 7 => 1,
            2 | 3 => 2,
            4..=6 => 4,
            10..=12 => 8,
            _ => return Err(format!("The GGUF header has an unknown value type ({kind}).")),
        };
        let mut raw = [0u8; 8];
        raw[..size].copy_from_slice(self.take(size).await?);
        let n = i64::from_le_bytes(raw);
        Ok(match kind {
            6 | 12 => None,
            1 => Some(n as i8 as i64),
            3 => Some(n as i16 as i64),
            5 => Some(n as i32 as i64),
            _ => Some(n),
        })
    }

    async fn value(&mut self) -> Result<Value, String> {
        match self.u32().await? {
            8 => Ok(Value::Text(self.string().await?)),
            9 => {
                let kind = self.u32().await?;
                let n = self.u64().await?;
                let mut list = Vec::new();
                for _ in 0..n {
                    if kind == 8 {
                        let len = self.u64().await? as usize;
                        self.take(len).await?;
                    } else if let Some(x) = self.scalar(kind).await? {
                        if n <= 4096 {
                            list.push(x);
                        }
                    }
                }
                Ok(if list.is_empty() { Value::Other } else { Value::List(list) })
            }
            kind => Ok(self.scalar(kind).await?.map_or(Value::Other, Value::Int)),
        }
    }
}

struct Meta {
    values: HashMap<String, Value>,
    architecture: String,
}

impl Meta {
    fn get(&self, key: &str) -> Option<&Value> {
        self.values.get(&format!("{}.{key}", self.architecture))
    }

    fn int(&self, key: &str) -> Option<u64> {
        match self.get(key)? {
            Value::Int(n) => u64::try_from(*n).ok(),
            _ => None,
        }
    }

    /// A value stored once for the model or once per layer.
    fn per_layer(&self, key: &str, layer: usize) -> Option<u64> {
        match self.get(key)? {
            Value::Int(n) => u64::try_from(*n).ok(),
            Value::List(list) => list.get(layer).and_then(|n| u64::try_from(*n).ok()),
            _ => None,
        }
    }
}

pub async fn read(response: Response) -> Result<GgufInfo, String> {
    parse(Reader { response: Some(response), buffer: Vec::new(), position: 0 }).await
}

async fn parse(mut reader: Reader) -> Result<GgufInfo, String> {
    if reader.take(4).await? != b"GGUF" {
        return Err("This is not a GGUF file.".into());
    }
    reader.u32().await?; // version
    let tensors = reader.u64().await?;
    let keys = reader.u64().await?;
    let mut values = HashMap::new();
    for _ in 0..keys {
        let key = reader.string().await?;
        let value = reader.value().await?;
        // The model's own keys come first; the tokenizer is only needed to get to the tensor names.
        if !key.starts_with("tokenizer.") {
            values.insert(key, value);
        }
    }
    let architecture = match values.get("general.architecture") {
        Some(Value::Text(name)) => name.clone(),
        _ => return Err("The GGUF header doesn't name an architecture.".into()),
    };
    let all_tensors = match values.get("split.tensors.count") {
        Some(Value::Int(n)) => *n as u64,
        _ => tensors,
    };
    let meta = Meta { values, architecture };

    let mtp_layers = meta.int("nextn_predict_layers").unwrap_or(0);
    let experts = meta.int("expert_count").unwrap_or(0);
    let mut builtin_mtp = false;
    let mut starts = Vec::new(); // of each tensor's data, and whether it holds experts
    if mtp_layers > 0 || experts > 0 {
        for _ in 0..tensors {
            let name = reader.string().await?;
            // Some repositories move the MTP layers to a separate file but keep the count, so look for the tensors.
            builtin_mtp |= name.contains(".nextn.");
            let dimensions = reader.u32().await? as usize;
            reader.take(dimensions * 8 + 4).await?;
            starts.push((reader.u64().await?, name.contains("_exps")));
        }
        // Other shards aren't read; trust the count.
        builtin_mtp |= mtp_layers > 0 && all_tensors > tensors;
    }
    let mut info = describe(&meta, mtp_layers, builtin_mtp);
    if experts > 0 {
        info.expert_share = expert_share(starts);
    }
    Ok(info)
}

/// Share of the data that is expert weights.
fn expert_share(mut starts: Vec<(u64, bool)>) -> f64 {
    /// Usual share, for a first shard without expert tensors.
    const TYPICAL: f64 = 0.9;
    starts.sort_unstable();
    // The last tensor's size isn't in the header; one of hundreds doesn't matter.
    let sizes = starts.windows(2).map(|w| (w[1].0 - w[0].0, w[0].1));
    let (experts, total) = sizes.fold((0, 0), |(e, t), (size, expert)| (e + if expert { size } else { 0 }, t + size));
    if experts == 0 { TYPICAL } else { experts as f64 / total as f64 }
}

fn describe(meta: &Meta, mtp_layers: u64, builtin_mtp: bool) -> GgufInfo {
    let layers = meta.int("block_count").unwrap_or(0).saturating_sub(mtp_layers);
    let mut info = GgufInfo {
        architecture: meta.architecture.clone(),
        context_length: meta.int("context_length").map(|n| n as u32),
        layers: layers as u32,
        experts: meta.int("expert_count").unwrap_or(0) as u32,
        experts_used: meta.int("expert_used_count").unwrap_or(0) as u32,
        builtin_mtp,
        sliding_window: meta.int("attention.sliding_window").filter(|w| *w > 0).map(|w| w as u32),
        ..Default::default()
    };
    // Layers between sliding-window layers that see everything. llama.cpp hardcodes it for some models.
    let period = meta.int("attention.sliding_window_pattern").or(match meta.architecture.as_str() {
        "gemma2" | "gpt-oss" => Some(2),
        "gemma3" => Some(6),
        "cohere2" => Some(4),
        _ => None,
    });
    let interval = meta.int("full_attention_interval").unwrap_or(1).max(1);
    // The last layers may reuse the cache of earlier ones.
    let cached = layers.saturating_sub(meta.int("attention.shared_kv_layers").unwrap_or(0));

    for i in 0..cached as usize {
        let recurrent = (i as u64 + 1) % interval != 0 || meta.per_layer("attention.recurrent_layers", i) == Some(1);
        if recurrent {
            continue;
        }
        let Some(heads) = meta.per_layer("attention.head_count", i).filter(|h| *h > 0) else { continue };
        let kv_heads = meta.per_layer("attention.head_count_kv", i).unwrap_or(heads);
        let size = meta.int("embedding_length").unwrap_or(0) / heads;
        let sliding = info.sliding_window.is_some()
            && match meta.get("attention.sliding_window_pattern") {
                Some(Value::List(list)) => list.get(i) == Some(&1),
                _ => match period {
                    Some(p) => p > 0 && (i as u64 + 1) % p != 0,
                    None => {
                        info.swa_unknown = true;
                        false
                    }
                },
            };
        let length = |key: &str| {
            let swa = if sliding { meta.int(&format!("attention.{key}_swa")) } else { None };
            kv_heads * swa.or(meta.int(&format!("attention.{key}"))).unwrap_or(size)
        };
        let (k, v) = (length("key_length"), length("value_length"));
        if sliding {
            info.kv_swa_k += k;
            info.kv_swa_v += v;
        } else {
            info.kv_full_k += k;
            info.kv_full_v += v;
        }
    }
    info
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Builder(Vec<u8>, u64);

    impl Builder {
        fn string(&mut self, s: &str) {
            self.0.extend((s.len() as u64).to_le_bytes());
            self.0.extend(s.as_bytes());
        }
        fn int(mut self, key: &str, n: u32) -> Self {
            self.string(key);
            self.0.extend(4u32.to_le_bytes());
            self.0.extend(n.to_le_bytes());
            self.1 += 1;
            self
        }
        fn text(mut self, key: &str, s: &str) -> Self {
            self.string(key);
            self.0.extend(8u32.to_le_bytes());
            self.string(s);
            self.1 += 1;
            self
        }
        fn flags(mut self, key: &str, list: &[bool]) -> Self {
            self.string(key);
            self.0.extend(9u32.to_le_bytes());
            self.0.extend(7u32.to_le_bytes());
            self.0.extend((list.len() as u64).to_le_bytes());
            self.0.extend(list.iter().map(|b| *b as u8));
            self.1 += 1;
            self
        }
        fn finish(mut self, tensors: &[&str]) -> Vec<u8> {
            for name in tensors {
                self.string(name);
                self.0.extend(1u32.to_le_bytes());
                self.0.extend([0u8; 8 + 4 + 8]);
            }
            let mut out = b"GGUF".to_vec();
            out.extend(3u32.to_le_bytes());
            out.extend((tensors.len() as u64).to_le_bytes());
            out.extend(self.1.to_le_bytes());
            out.extend(self.0);
            out
        }
    }

    fn model(arch: &str) -> Builder {
        Builder(Vec::new(), 0)
            .text("general.architecture", arch)
            .int(&format!("{arch}.embedding_length"), 1024)
            .int(&format!("{arch}.attention.head_count"), 8)
            .int(&format!("{arch}.attention.head_count_kv"), 2)
            .int(&format!("{arch}.context_length"), 4096)
    }

    fn run(bytes: Vec<u8>) -> Result<GgufInfo, String> {
        tauri::async_runtime::block_on(parse(Reader { response: None, buffer: bytes, position: 0 }))
    }

    #[test]
    fn plain_model() {
        let info = run(model("llama").int("llama.block_count", 10).finish(&["blk.0.attn_k.weight"])).unwrap();
        // 10 layers x 2 heads x (1024 / 8) values
        assert_eq!((info.kv_full_k, info.kv_full_v, info.kv_swa_k), (2560, 2560, 0));
        assert_eq!((info.layers, info.context_length, info.builtin_mtp), (10, Some(4096), false));
    }

    #[test]
    fn hybrid_model_with_mtp_layer() {
        let header = || model("qwen35").int("qwen35.block_count", 9).int("qwen35.nextn_predict_layers", 1).int("qwen35.full_attention_interval", 4);
        let info = run(header().finish(&["blk.0.x", "blk.8.nextn.eh_proj.weight"])).unwrap();
        assert!(info.builtin_mtp);
        assert_eq!((info.layers, info.kv_full_k), (8, 2 * 256));
        // The count alone is not proof: the layers may be in a separate file.
        assert!(!run(header().finish(&["blk.0.x"])).unwrap().builtin_mtp);
        // Unless this is one shard of many.
        assert!(run(header().int("split.tensors.count", 5).finish(&["blk.0.x"])).unwrap().builtin_mtp);
    }

    #[test]
    fn sliding_window_layers() {
        let listed = run(model("m").int("m.block_count", 4).int("m.attention.sliding_window", 512)
            .flags("m.attention.sliding_window_pattern", &[true, true, true, false]).finish(&[])).unwrap();
        assert_eq!((listed.kv_swa_k, listed.kv_full_k, listed.swa_unknown), (768, 256, false));
        let unknown = run(model("m").int("m.block_count", 4).int("m.attention.sliding_window", 512).finish(&[])).unwrap();
        assert_eq!((unknown.kv_swa_k, unknown.kv_full_k, unknown.swa_unknown), (0, 1024, true));
    }

    #[test]
    fn expert_weights() {
        assert_eq!(expert_share(vec![(900, false), (0, false), (100, true)]), 800.0 / 900.0);
        assert_eq!(expert_share(vec![(0, false), (10, false)]), 0.9);
    }

    #[test]
    fn damaged_files_are_errors() {
        assert!(run(b"nope".to_vec()).is_err());
        assert!(run(model("m").finish(&[])[..40].to_vec()).is_err());
        let mut huge = b"GGUF".to_vec();
        huge.extend([3, 0, 0, 0]);
        huge.extend([0xff; 32]);
        assert!(run(huge).is_err());
    }
}
