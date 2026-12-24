//! Hugging Face: model search, the files in a repository, and GGUF headers.

use std::collections::BTreeMap;
use std::sync::LazyLock;
use std::time::Duration;

use regex::Regex;
use reqwest::{Client, Response, StatusCode};
use serde::Serialize;
use serde_json::Value;

use crate::config::is_repo_id;
use crate::gguf::{self, GgufInfo};

const HOST: &str = "https://huggingface.co";
const RETRIES: u32 = 4;

#[derive(Serialize)]
pub struct Model {
    pub id: String,
    pub downloads: u64,
    pub likes: u64,
    pub updated: String,
    pub gated: bool,
    pub parameters: Option<u64>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct File {
    pub path: String,
    /// All shards together.
    pub size: u64,
    pub quant: String,
    pub shards: u32,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct DraftFile {
    pub path: String,
    pub size: u64,
    /// The `--spec-type` it is for.
    pub kind: &'static str,
}

#[derive(Serialize, Default, Debug)]
pub struct Files {
    pub models: Vec<File>,
    pub drafts: Vec<DraftFile>,
    pub projectors: Vec<File>,
}

#[derive(Serialize)]
pub struct Repo {
    pub id: String,
    pub downloads: u64,
    pub likes: u64,
    pub gated: bool,
    pub license: Option<String>,
    pub architecture: Option<String>,
    pub context_length: Option<u32>,
    pub parameters: Option<u64>,
    #[serde(flatten)]
    pub files: Files,
}

async fn get(client: &Client, token: Option<&str>, url: &str, query: &[(&str, &str)]) -> Result<Response, String> {
    let mut attempt = 0;
    loop {
        let mut request = client.get(url).query(query);
        if let Some(token) = token {
            request = request.bearer_auth(token);
        }
        match request.send().await {
            Ok(r) if r.status().is_success() => return Ok(r),
            Ok(r) if r.status().is_server_error() && attempt < RETRIES => {}
            Ok(r) => {
                return Err(match r.status() {
                    // Hugging Face answers 401 for repositories that don't exist, too.
                    StatusCode::UNAUTHORIZED | StatusCode::NOT_FOUND if token.is_none() => {
                        "Not found on Hugging Face. If it is private, add a token in Settings.".into()
                    }
                    StatusCode::UNAUTHORIZED | StatusCode::NOT_FOUND => "Not found on Hugging Face, or your token can't read it.".into(),
                    StatusCode::FORBIDDEN => "This model is gated. Accept its terms on Hugging Face and add a token in Settings.".into(),
                    StatusCode::TOO_MANY_REQUESTS => "Hugging Face is limiting requests. Wait a minute and try again.".into(),
                    status => format!("Hugging Face returned an error ({status})."),
                });
            }
            Err(_) if attempt < RETRIES => {}
            Err(_) => return Err("Can't reach Hugging Face. Check your connection and try again.".into()),
        }
        attempt += 1;
        tokio::time::sleep(Duration::from_millis(400 * attempt as u64)).await;
    }
}

async fn get_json(client: &Client, token: Option<&str>, url: &str, query: &[(&str, &str)]) -> Result<Value, String> {
    // The connection can also drop in the body.
    for _ in 0..2 {
        if let Ok(value) = get(client, token, url, query).await?.json().await {
            return Ok(value);
        }
    }
    Err("Hugging Face sent an incomplete answer. Try again.".into())
}

fn gated(value: &Value) -> bool {
    !matches!(value, Value::Null | Value::Bool(false))
}

pub async fn search(client: &Client, token: Option<&str>, text: &str, sort: &str) -> Result<Vec<Model>, String> {
    let mut query = vec![("filter", "gguf"), ("sort", sort), ("direction", "-1"), ("limit", "40")];
    query.extend(["downloads", "likes", "lastModified", "gated", "gguf"].map(|f| ("expand[]", f)));
    if !text.is_empty() {
        query.push(("search", text));
    }
    let found = get_json(client, token, &format!("{HOST}/api/models"), &query).await?;
    Ok(found
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| {
            Some(Model {
                id: m["id"].as_str()?.into(),
                downloads: m["downloads"].as_u64().unwrap_or(0),
                likes: m["likes"].as_u64().unwrap_or(0),
                updated: m["lastModified"].as_str().unwrap_or_default().into(),
                gated: gated(&m["gated"]),
                parameters: m["gguf"]["total"].as_u64(),
            })
        })
        .collect())
}

pub async fn repo(client: &Client, token: Option<&str>, id: &str) -> Result<Repo, String> {
    if !is_repo_id(id) {
        return Err("Use a Hugging Face id such as owner/name.".into());
    }
    let r = get_json(client, token, &format!("{HOST}/api/models/{id}"), &[("blobs", "true")]).await?;
    let siblings = r["siblings"].as_array().into_iter().flatten();
    Ok(Repo {
        id: r["id"].as_str().unwrap_or(id).into(),
        downloads: r["downloads"].as_u64().unwrap_or(0),
        likes: r["likes"].as_u64().unwrap_or(0),
        gated: gated(&r["gated"]),
        license: r["cardData"]["license"].as_str().map(Into::into),
        architecture: r["gguf"]["architecture"].as_str().map(Into::into),
        context_length: r["gguf"]["context_length"].as_u64().map(|n| n as u32),
        parameters: r["gguf"]["total"].as_u64(),
        files: classify(siblings.filter_map(|f| Some((f["rfilename"].as_str()?, f["size"].as_u64().unwrap_or(0))))),
    })
}

pub async fn header(client: &Client, token: Option<&str>, repo: &str, file: &str) -> Result<GgufInfo, String> {
    if !is_repo_id(repo) {
        return Err("Use a Hugging Face id such as owner/name.".into());
    }
    let mut url = reqwest::Url::parse(HOST).unwrap();
    url.path_segments_mut().unwrap().extend(repo.split('/')).extend(["resolve", "main"]).extend(file.split('/'));
    let mut result = Err(String::new());
    for _ in 0..3 {
        result = gguf::read(get(client, token, url.as_str(), &[]).await?).await;
        if result.is_ok() {
            break;
        }
    }
    result
}

fn classify<'a>(siblings: impl Iterator<Item = (&'a str, u64)>) -> Files {
    static SHARD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(.+)-(\d{5})-of-\d{5}\.gguf$").unwrap());

    let mut out = Files::default();
    let mut shards: BTreeMap<String, File> = BTreeMap::new();
    for (path, size) in siblings {
        let lower = path.to_lowercase();
        let name = lower.rsplit('/').next().unwrap_or_default();
        if !lower.ends_with(".gguf") || name.contains("imatrix") {
            continue;
        }
        let file = File { path: path.into(), size, quant: quant(path), shards: 1 };
        if name.contains("mmproj") {
            out.projectors.push(file);
        } else if let Some(kind) = draft_kind(&lower) {
            out.drafts.push(DraftFile { path: path.into(), size, kind });
        } else if let Some(shard) = SHARD.captures(path) {
            let group = shards.entry(shard[1].into()).or_insert(File { size: 0, shards: 0, path: String::new(), ..file });
            group.size += size;
            group.shards += 1;
            if &shard[2] == "00001" {
                group.path = path.into(); // llama.cpp finds the other shards itself
            }
        } else {
            out.models.push(file);
        }
    }
    out.models.extend(shards.into_values().filter(|f| !f.path.is_empty()));
    out.models.sort_by(|a, b| (a.size, &a.path).cmp(&(b.size, &b.path)));
    out.drafts.sort_by(|a, b| (a.kind, a.size).cmp(&(b.kind, b.size)));
    out.projectors.sort_by_key(|f| f.size);
    out
}

/// The kind of draft head in a (lowercase) path, None for a complete model.
fn draft_kind(path: &str) -> Option<&'static str> {
    const KINDS: [(&str, &str); 6] = [
        ("mtp", "draft-mtp"),
        ("dflash2", "draft-dflash2"),
        ("dflash", "draft-dflash"),
        ("dspark", "draft-dspark"),
        ("eagle3", "draft-eagle3"),
        ("lilicorr", "draft-lilicorr"),
    ];
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    let name = name.trim_end_matches(".gguf");
    KINDS.into_iter().find_map(|(key, kind)| {
        let own_file = name == key
            || name.starts_with(&format!("{key}-"))
            || folder.split('/').any(|part| part == key)
            // "model-MTP-Q4.gguf" is a whole model that includes the layers; the other kinds are always separate.
            || key != "mtp" && name.split(['-', '_', '.']).any(|part| part == key);
        own_file.then_some(kind)
    })
}

fn quant(path: &str) -> String {
    static SHARDS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(-\d{5}-of-\d{5})?\.gguf$").unwrap());
    static QUANT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)(?:^|[-._])((?:UD-)?(?:IQ\d|Q\d|TQ\d|BF16|F16|F32|(?:MX|NV)FP\d)[A-Za-z0-9_]*)$").unwrap());
    let name = path.rsplit('/').next().unwrap_or(path);
    let stem = SHARDS.replace(name, "");
    match QUANT.captures(&stem) {
        Some(found) => found[1].into(),
        None => stem.into_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_are_sorted_into_kinds() {
        let files = classify(
            [
                ("BF16/M-BF16-00001-of-00002.gguf", 50),
                ("BF16/M-BF16-00002-of-00002.gguf", 5),
                ("MTP/mtp-M-Q4_0.gguf", 1),
                ("M-DSpark.gguf", 2),
                ("M-MTP-Q8_0.gguf", 30),
                ("M-UD-Q4_K_XL.gguf", 17),
                ("imatrix_unsloth.gguf", 1),
                ("mmproj-F16.gguf", 1),
                ("README.md", 1),
            ]
            .into_iter(),
        );
        let models: Vec<_> = files.models.iter().map(|f| (f.quant.as_str(), f.size, f.shards)).collect();
        assert_eq!(models, [("UD-Q4_K_XL", 17, 1), ("Q8_0", 30, 1), ("BF16", 55, 2)]);
        assert_eq!(files.models[2].path, "BF16/M-BF16-00001-of-00002.gguf");
        let drafts: Vec<_> = files.drafts.iter().map(|f| f.kind).collect();
        assert_eq!(drafts, ["draft-dspark", "draft-mtp"]);
        assert_eq!(files.projectors.len(), 1);
    }

    #[test]
    fn quant_names() {
        for (path, expected) in [
            ("Muse-Glimmer-1.5-30B-INT4-Q4_K.gguf", "Q4_K"),
            ("Qwen3.5-4B-Q6_K.gguf", "Q6_K"),
            ("model.Q4_K_M.gguf", "Q4_K_M"),
            ("gpt-oss-20b-mxfp4.gguf", "mxfp4"),
            ("Muse-Glimmer-1.5-30B-NVFP4.gguf", "NVFP4"),
            ("my-model.gguf", "my-model"),
        ] {
            assert_eq!(quant(path), expected);
        }
    }
}
