//! Server settings, their validation, and the llama.cpp arguments they turn into.

use serde::{Deserialize, Serialize};

use crate::gguf::GgufInfo;

#[derive(Serialize, Clone, Copy)]
pub struct Gpu {
    pub id: &'static str,
    /// GB per GPU.
    pub memory: u32,
    /// Most GPUs Modal attaches to one container.
    pub max: u32,
    #[serde(skip)]
    speed: Speed,
}

/// How fast llama.cpp generates on a GPU, see `tokens_per_second`.
#[derive(Clone, Copy)]
struct Speed {
    /// Memory bandwidth, GB/s.
    bandwidth: f64,
    /// Share of it llama.cpp reaches.
    efficiency: f64,
    /// Fixed cost of a layer, microseconds.
    layer: f64,
}

const fn gpu(id: &'static str, memory: u32, max: u32, bandwidth: f64, efficiency: f64, layer: f64) -> Gpu {
    Gpu { id, memory, max, speed: Speed { bandwidth, efficiency, layer } }
}

/// The speed figures are fitted to https://github.com/ggml-org/llama.cpp/discussions/15013 (Llama 2 7B Q4_0),
/// using the A40 for the A10 and the L40 for the L40S. The L4, H200, B200 and B300 aren't on that list and are
/// extrapolated from their bandwidth.
pub const GPUS: [Gpu; 11] = [
    gpu("T4", 16, 8, 320.0, 0.55, 40.0),
    gpu("L4", 24, 8, 300.0, 0.75, 30.0),
    gpu("A10", 24, 4, 600.0, 0.85, 45.0),
    gpu("A100-40GB", 40, 8, 1555.0, 0.55, 49.0),
    gpu("L40S", 48, 8, 864.0, 0.85, 40.0),
    gpu("A100-80GB", 80, 8, 2039.0, 0.55, 49.0),
    gpu("H100", 80, 8, 3350.0, 0.55, 46.0),
    gpu("RTX-PRO-6000", 96, 8, 1597.0, 0.85, 33.0),
    gpu("H200", 141, 8, 4800.0, 0.55, 46.0),
    gpu("B200", 180, 8, 8000.0, 0.55, 46.0),
    gpu("B300", 288, 8, 8000.0, 0.55, 46.0),
];

pub const REGIONS: [&str; 6] = ["us-east", "us-west", "ca-central", "eu-west", "ap-south", "ap-southeast-2"];

/// Cache types llama.cpp accepts, with the bytes one value takes.
pub const CACHE_TYPES: [(&str, f64); 10] = [
    ("f32", 4.0),
    ("f16", 2.0),
    ("bf16", 2.0),
    ("q8_0", 34.0 / 32.0),
    ("q5_1", 24.0 / 32.0),
    ("q5_0", 22.0 / 32.0),
    ("q4_1", 20.0 / 32.0),
    ("q4_0", 18.0 / 32.0),
    ("iq4_nl", 18.0 / 32.0),
    ("f8_e4m3", 1.0),
];

pub const DRAFT_TYPES: [&str; 8] = [
    "none",
    "draft-mtp",
    "draft-simple",
    "draft-eagle3",
    "draft-dflash",
    "draft-dflash2",
    "draft-dspark",
    "draft-lilicorr",
];
pub const NGRAM_TYPES: [&str; 6] =
    ["none", "ngram-mod", "ngram-simple", "ngram-map-k", "ngram-map-k4v", "ngram-cache"];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Config {
    // Model
    pub repo: String,
    pub file: String,
    pub quant: String,
    /// Bytes, all shards together.
    pub size: u64,
    /// "auto", "none", or a projector file in `repo`.
    pub mmproj: String,
    pub mmproj_size: u64,
    pub app_name: String,
    pub alias: String,

    // Hardware
    pub gpu: String,
    pub gpus: u32,
    pub cpu: u32,
    pub memory_gb: u32,
    pub region: String,
    pub idle_minutes: u32,
    pub min_containers: u32,
    /// 0 = no limit.
    pub max_containers: u32,
    pub public: bool,

    // Context
    /// Tokens per request; llama.cpp gets this times `parallel`.
    pub ctx: u32,
    pub parallel: u32,
    pub kv_unified: bool,
    pub cache_type_k: String,
    pub cache_type_v: String,
    pub flash_attn: String,
    pub kv_offload: bool,
    pub swa_full: bool,
    pub context_shift: bool,
    pub batch: u32,
    pub ubatch: u32,

    // Prompt cache
    pub cache_prompt: bool,
    /// MiB; 0 = off, -1 = no limit.
    pub cache_ram: i32,
    pub cache_reuse: u32,
    pub ctx_checkpoints: u32,
    /// MiB on the volume; 0 = off.
    pub cache_disk: u32,

    // Speculative decoding
    pub draft_type: String,
    /// "" = the model's own repository.
    pub draft_repo: String,
    /// "" = let llama.cpp find it.
    pub draft_file: String,
    pub draft_size: u64,
    pub draft_max: u32,
    pub draft_min: u32,
    pub draft_p_min: f32,
    pub draft_sampling: String,
    pub draft_cache_type: String,
    pub ngram_type: String,

    // Generation defaults; None = the model's or llama.cpp's own
    pub temperature: Option<f32>,
    pub top_k: Option<i32>,
    pub top_p: Option<f32>,
    pub min_p: Option<f32>,
    pub repeat_penalty: Option<f32>,
    pub presence_penalty: Option<f32>,
    pub frequency_penalty: Option<f32>,
    pub seed: Option<i64>,
    pub max_tokens: Option<i32>,
    pub reasoning: String,
    pub reasoning_effort: String,
    /// -1 = no limit.
    pub reasoning_budget: i32,
    pub template_kwargs: String,

    // Engine
    pub gpu_layers: String,
    pub split_mode: String,
    pub cpu_moe_layers: u32,
    /// 0 = automatic.
    pub threads: u32,
    pub metrics: bool,
    pub extra_args: String,
}

impl Default for Config {
    fn default() -> Self {
        let s = String::from;
        Config {
            repo: s(""),
            file: s(""),
            quant: s(""),
            size: 0,
            mmproj: s("auto"),
            mmproj_size: 0,
            app_name: s(""),
            alias: s(""),
            gpu: s("A10"),
            gpus: 1,
            cpu: 4,
            memory_gb: 16,
            region: s("us-east"),
            idle_minutes: 5,
            min_containers: 0,
            max_containers: 1,
            public: false,
            ctx: 32768,
            parallel: 1,
            kv_unified: false,
            cache_type_k: s("f16"),
            cache_type_v: s("f16"),
            flash_attn: s("auto"),
            kv_offload: true,
            swa_full: false,
            context_shift: false,
            batch: 2048,
            ubatch: 512,
            cache_prompt: true,
            cache_ram: 4096,
            cache_reuse: 0,
            ctx_checkpoints: 32,
            cache_disk: 0,
            draft_type: s("none"),
            draft_repo: s(""),
            draft_file: s(""),
            draft_size: 0,
            draft_max: 3,
            draft_min: 0,
            draft_p_min: 0.0,
            draft_sampling: s("greedy"),
            draft_cache_type: s("f16"),
            ngram_type: s("none"),
            temperature: None,
            top_k: None,
            top_p: None,
            min_p: None,
            repeat_penalty: None,
            presence_penalty: None,
            frequency_penalty: None,
            seed: None,
            max_tokens: None,
            reasoning: s("auto"),
            reasoning_effort: s("default"),
            reasoning_budget: -1,
            template_kwargs: s(""),
            gpu_layers: s("auto"),
            split_mode: s("layer"),
            cpu_moe_layers: 0,
            threads: 0,
            metrics: false,
            extra_args: s(""),
        }
    }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Problem {
    /// Config field it belongs to.
    pub field: &'static str,
    /// Errors block a deploy, warnings don't.
    pub error: bool,
    pub message: String,
}

pub fn is_repo_id(text: &str) -> bool {
    let mut parts = text.split('/');
    let valid = |p: Option<&str>| {
        p.is_some_and(|p| {
            !p.is_empty() && p != "." && p != ".." && p.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
        })
    };
    valid(parts.next()) && valid(parts.next()) && parts.next().is_none()
}

fn is_name(text: &str) -> bool {
    !text.is_empty() && text.len() < 64 && text.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}

/// A .gguf path inside a repository.
fn is_gguf_path(text: &str) -> bool {
    text.to_lowercase().ends_with(".gguf")
        && !text.chars().any(|c| c.is_control() || c == '\\' || c == ':')
        && text.split('/').all(|p| !p.is_empty() && p != "." && p != "..")
}

impl Config {
    pub fn gpu_info(&self) -> Option<Gpu> {
        GPUS.into_iter().find(|g| g.id == self.gpu)
    }

    pub fn ctx_total(&self) -> u64 {
        self.ctx as u64 * self.parallel as u64
    }

    pub fn drafts(&self) -> bool {
        self.draft_type != "none"
    }

    pub fn problems(&self, info: Option<&GgufInfo>) -> Vec<Problem> {
        let mut out = Vec::new();
        let mut error = |field, message: &str| out.push(Problem { field, error: true, message: message.into() });

        if !is_repo_id(&self.repo) || !is_gguf_path(&self.file) {
            error("repo", "Choose a model and quantization first.");
        }
        if !is_name(&self.app_name) {
            error("app_name", "Use 1 to 63 letters, digits, dashes, dots or underscores.");
        }
        if !is_name(&self.alias) {
            error("alias", "Use 1 to 63 letters, digits, dashes, dots or underscores.");
        }
        match self.gpu_info() {
            None => error("gpu", "Choose a GPU from the list."),
            Some(g) if self.gpus == 0 || self.gpus > g.max => {
                error("gpus", &format!("{} supports 1 to {} GPUs per container.", g.id, g.max))
            }
            _ => {}
        }
        if !(1..=64).contains(&self.cpu) {
            error("cpu", "Use 1 to 64 CPU cores.");
        }
        if !(1..=336).contains(&self.memory_gb) {
            error("memory_gb", "Use 1 to 336 GB of memory.");
        }
        if !REGIONS.contains(&self.region.as_str()) {
            error("region", "Choose a region from the list.");
        }
        if !(1..=60).contains(&self.idle_minutes) {
            error("idle_minutes", "Modal keeps idle servers for 1 to 60 minutes.");
        }
        if self.max_containers > 0 && self.min_containers > self.max_containers {
            error("min_containers", "Always-on containers can't exceed the maximum.");
        }
        if self.ctx < 256 {
            error("ctx", "Use at least 256 tokens.");
        }
        if !(1..=64).contains(&self.parallel) {
            error("parallel", "Use 1 to 64 parallel requests.");
        }
        if cache_bytes(&self.cache_type_k).is_none() {
            error("cache_type_k", "Choose a cache type from the list.");
        }
        if cache_bytes(&self.cache_type_v).is_none() {
            error("cache_type_v", "Choose a cache type from the list.");
        }
        if self.ubatch == 0 || self.ubatch > self.batch {
            error("ubatch", "The physical batch must be between 1 and the logical batch size.");
        }
        if self.cache_ram < -1 {
            error("cache_ram", "Use -1 for no limit, 0 to turn it off, or a size in MiB.");
        }
        if self.cache_disk > 0 && (!self.cache_prompt || self.cache_ram == 0) {
            error("cache_disk", "The disk cache needs the memory cache turned on.");
        }
        if !DRAFT_TYPES.contains(&self.draft_type.as_str()) {
            error("draft_type", "Choose a method from the list.");
        }
        if !NGRAM_TYPES.contains(&self.ngram_type.as_str()) {
            error("ngram_type", "Choose a method from the list.");
        }
        if self.drafts() {
            if !self.draft_repo.is_empty() && !is_repo_id(&self.draft_repo) {
                error("draft_repo", "Use a Hugging Face id such as owner/name.");
            }
            if !self.draft_file.is_empty() && !is_gguf_path(&self.draft_file) {
                error("draft_file", "Use a .gguf path inside the repository.");
            }
            if self.draft_type == "draft-simple" && self.draft_repo.is_empty() && self.draft_file.is_empty() {
                error("draft_repo", "A draft model needs its own repository or file.");
            }
            if self.draft_max == 0 || self.draft_min > self.draft_max {
                error("draft_max", "Draft at least 1 token, and no fewer than the minimum.");
            }
            if !(0.0..=1.0).contains(&self.draft_p_min) {
                error("draft_p_min", "Use a probability from 0 to 1.");
            }
        }
        if !matches!(self.gpu_layers.as_str(), "auto" | "all") && self.gpu_layers.parse::<u32>().is_err() {
            error("gpu_layers", "Use auto, all, or a number of layers.");
        }
        if !self.template_kwargs.trim().is_empty()
            && !serde_json::from_str::<serde_json::Value>(&self.template_kwargs).is_ok_and(|v| v.is_object())
        {
            error("template_kwargs", "This must be a JSON object, such as {\"enable_thinking\": false}.");
        }
        match shlex::split(&self.extra_args) {
            None => error("extra_args", "There is an unclosed quote."),
            Some(args) if args.iter().any(|a| matches!(a.split('=').next(), Some("--port" | "--host"))) => {
                error("extra_args", "MServer sets --host and --port itself.")
            }
            _ => {}
        }

        let mut warn = |field, message: String| out.push(Problem { field, error: false, message });
        if let Some(info) = info {
            if let Some(max) = info.context_length.filter(|m| self.ctx > *m) {
                warn("ctx", format!("The model was trained on {max} tokens. Longer requests may lose quality."));
            }
        }
        if self.cache_ram == -1 || self.cache_ram as i64 > self.memory_gb as i64 * 1024 * 3 / 4 {
            warn("cache_ram", "The cache can use most of the container's memory. Give the container more, or lower this.".into());
        }
        if self.public {
            warn("public", "Anyone with the URL can use this server at your cost.".into());
        }
        if self.min_containers > 0 {
            warn("min_containers", "An always-on container is billed around the clock.".into());
        }
        out
    }

    /// Arguments after `llama serve --host … --port …`. Settings left at llama.cpp's default are omitted.
    pub fn llama_args(&self) -> Vec<String> {
        let mut args = Args(Vec::new());
        args.pair("-hf", &self.repo);
        args.pair("--hf-file", &self.file);
        match self.mmproj.as_str() {
            "auto" => {}
            "none" => args.flag("--no-mmproj"),
            file => args.pair("--mmproj-url", format!("https://huggingface.co/{}/resolve/main/{file}", self.repo)),
        }
        args.pair("--alias", &self.alias);

        args.pair("--ctx-size", self.ctx_total());
        args.pair("--parallel", self.parallel);
        if self.kv_unified {
            args.flag("--kv-unified");
        }
        args.pair("--cache-type-k", &self.cache_type_k);
        args.pair("--cache-type-v", &self.cache_type_v);
        args.pair("--flash-attn", &self.flash_attn);
        if !self.kv_offload {
            args.flag("--no-kv-offload");
        }
        if self.swa_full {
            args.flag("--swa-full");
        }
        if self.context_shift {
            args.flag("--context-shift");
        }
        args.pair("--batch-size", self.batch);
        args.pair("--ubatch-size", self.ubatch);

        if self.cache_prompt {
            args.flag("--cache-prompt");
            args.pair("--cache-ram", self.cache_ram);
            if self.cache_reuse > 0 {
                args.pair("--cache-reuse", self.cache_reuse);
            }
            if self.cache_disk > 0 {
                args.pair("--cache-disk", self.prompt_cache_dir());
                args.pair("--cache-disk-max-size", self.cache_disk);
            }
        } else {
            args.flag("--no-cache-prompt");
            args.pair("--cache-ram", 0);
        }
        args.pair("--ctx-checkpoints", self.ctx_checkpoints);

        let methods: Vec<&str> =
            [self.draft_type.as_str(), self.ngram_type.as_str()].into_iter().filter(|t| *t != "none").collect();
        if !methods.is_empty() {
            args.pair("--spec-type", methods.join(","));
        }
        if self.drafts() {
            if !self.draft_repo.is_empty() || !self.draft_file.is_empty() {
                let repo = if self.draft_repo.is_empty() { &self.repo } else { &self.draft_repo };
                args.pair("--spec-draft-hf", repo);
                // With a draft repository set, llama.cpp reads this as a file inside it.
                if !self.draft_file.is_empty() {
                    args.pair("--spec-draft-model", &self.draft_file);
                }
            }
            args.pair("--spec-draft-n-max", self.draft_max);
            if self.draft_min > 0 {
                args.pair("--spec-draft-n-min", self.draft_min);
            }
            if self.draft_p_min > 0.0 {
                args.pair("--spec-draft-p-min", self.draft_p_min);
            }
            if self.draft_sampling != "greedy" {
                args.pair("--spec-draft-sampling", &self.draft_sampling);
            }
            if self.draft_cache_type != "f16" {
                args.pair("--spec-draft-type-k", &self.draft_cache_type);
                args.pair("--spec-draft-type-v", &self.draft_cache_type);
            }
        }

        args.option("--temp", self.temperature);
        args.option("--top-k", self.top_k);
        args.option("--top-p", self.top_p);
        args.option("--min-p", self.min_p);
        args.option("--repeat-penalty", self.repeat_penalty);
        args.option("--presence-penalty", self.presence_penalty);
        args.option("--frequency-penalty", self.frequency_penalty);
        args.option("--seed", self.seed);
        args.option("--predict", self.max_tokens);
        if self.reasoning != "auto" {
            args.pair("--reasoning", &self.reasoning);
        }
        if self.reasoning_effort != "default" {
            args.pair("--reasoning-effort", &self.reasoning_effort);
        }
        if self.reasoning_budget >= 0 {
            args.pair("--reasoning-budget", self.reasoning_budget);
        }
        if !self.template_kwargs.trim().is_empty() {
            args.pair("--chat-template-kwargs", self.template_kwargs.trim());
        }

        if self.gpu_layers != "auto" {
            args.pair("--gpu-layers", &self.gpu_layers);
        }
        if self.gpus > 1 {
            args.pair("--split-mode", &self.split_mode);
        }
        if self.cpu_moe_layers > 0 {
            args.pair("--n-cpu-moe", self.cpu_moe_layers);
        }
        if self.threads > 0 {
            args.pair("--threads", self.threads);
        }
        if self.metrics {
            args.flag("--metrics");
        }
        args.0.extend(shlex::split(&self.extra_args).unwrap_or_default());
        args.0
    }

    pub fn prompt_cache_dir(&self) -> String {
        if self.cache_prompt && self.cache_disk > 0 { format!("/models/prompt-cache/{}", self.app_name) } else { String::new() }
    }
}

struct Args(Vec<String>);

impl Args {
    fn flag(&mut self, name: &str) {
        self.0.push(name.into());
    }
    fn pair(&mut self, name: &str, value: impl ToString) {
        self.0.push(name.into());
        self.0.push(value.to_string());
    }
    fn option(&mut self, name: &str, value: Option<impl ToString>) {
        if let Some(value) = value {
            self.pair(name, value);
        }
    }
}

pub fn cache_bytes(kind: &str) -> Option<f64> {
    CACHE_TYPES.iter().find(|(name, _)| *name == kind).map(|(_, bytes)| *bytes)
}

/// Estimated GPU memory use, in bytes.
#[derive(Serialize, Clone, Debug, Default)]
pub struct Memory {
    pub weights: f64,
    pub vision: f64,
    pub draft: f64,
    pub context: f64,
    pub working: f64,
    pub total: f64,
    pub available: f64,
    /// Whether `context` is known. False without header data.
    pub context_known: bool,
    /// `context` is an upper bound, because the header doesn't say which layers use a sliding window.
    pub context_upper_bound: bool,
}

/// Compute buffers and CUDA itself, per GPU. Measured values vary with the model; this is a round figure.
const WORKING_PER_GPU: f64 = 1.0e9;

pub fn estimate_memory(cfg: &Config, info: Option<&GgufInfo>) -> Memory {
    let gpus = cfg.gpus.max(1) as f64;
    let mut m = Memory {
        weights: cfg.size as f64,
        vision: if cfg.mmproj == "none" { 0.0 } else { cfg.mmproj_size as f64 },
        draft: if cfg.drafts() { cfg.draft_size as f64 } else { 0.0 },
        working: WORKING_PER_GPU * gpus,
        available: cfg.gpu_info().map_or(0.0, |g| g.memory as f64 * 1e9 * gpus),
        ..Default::default()
    };
    if let (Some(info), Some(k), Some(v)) = (info, cache_bytes(&cfg.cache_type_k), cache_bytes(&cfg.cache_type_v)) {
        m.context_known = info.kv_full_k + info.kv_swa_k > 0;
        m.context_upper_bound = info.swa_unknown;
        if cfg.kv_offload {
            let total = cfg.ctx_total();
            let window = match info.sliding_window {
                Some(w) if !cfg.swa_full => total.min(w as u64 * cfg.parallel as u64 + cfg.ubatch as u64),
                _ => total,
            };
            m.context = total as f64 * (info.kv_full_k as f64 * k + info.kv_full_v as f64 * v)
                + window as f64 * (info.kv_swa_k as f64 * k + info.kv_swa_v as f64 * v);
        }
    }
    m.total = m.weights + m.vision + m.draft + m.context + m.working;
    m
}

/// How the settings would do on one GPU type.
#[derive(Serialize, Clone, Debug)]
pub struct Fit {
    pub gpu: &'static str,
    /// GPUs per container: the chosen number, or the most this type allows.
    pub count: u32,
    /// Share of the memory in use; above 1 it doesn't fit.
    pub used: f64,
    /// Estimated tokens per second for one request without drafting: in a short chat, and with a full context.
    /// None if the model isn't known well enough or part of it would run on the CPU.
    pub speed: Option<f64>,
    pub speed_full: Option<f64>,
}

pub fn compare_gpus(cfg: &Config, info: Option<&GgufInfo>) -> Vec<Fit> {
    let fit = |gpu: Gpu| {
        let count = cfg.gpus.clamp(1, gpu.max);
        let memory = estimate_memory(&Config { gpu: gpu.id.into(), gpus: count, ..cfg.clone() }, info);
        let on_gpu = memory.total <= memory.available
            && cfg.kv_offload
            && cfg.cpu_moe_layers == 0
            && matches!(cfg.gpu_layers.as_str(), "auto" | "all");
        let speed = |context: f64| {
            info.filter(|i| on_gpu && i.layers > 0 && cfg.size > 0).map(|i| tokens_per_second(gpu.speed, cfg.size as f64, context, i))
        };
        Fit {
            gpu: gpu.id,
            count,
            used: memory.total / memory.available,
            speed: speed(0.0),
            speed_full: speed(memory.context / cfg.parallel.max(1) as f64),
        }
    };
    GPUS.into_iter().map(fit).collect()
}

/// Every token reads all active weights and the context so far, so memory bandwidth sets the speed. Several GPUs
/// take turns with their layers, which adds memory but no speed.
fn tokens_per_second(speed: Speed, weights: f64, context: f64, info: &GgufInfo) -> f64 {
    let mut active = weights;
    let mut layer = speed.layer;
    if info.experts > 0 {
        // Only the chosen experts are read; choosing them costs extra steps in each layer.
        active *= 1.0 - info.expert_share * (1.0 - info.experts_used as f64 / info.experts as f64);
        layer *= 2.5;
    }
    let seconds = (active + context) / (speed.bandwidth * 1e9 * speed.efficiency) + info.layers as f64 * layer * 1e-6;
    1.0 / seconds
}

/// `llama-<model>` in the characters Modal allows.
pub fn slug(repo: &str) -> String {
    let name = repo.rsplit('/').next().unwrap_or_default().to_lowercase();
    let name = name.trim_end_matches("gguf").trim_end_matches(['-', '_', '.']);
    let slug: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' { c } else { '-' }).take(50).collect();
    if slug.is_empty() { "model".into() } else { slug }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn sample() -> Config {
        Config {
            repo: "unsloth/Qwen3.8-27B-GGUF".into(),
            file: "Qwen3.8-27B-UD-Q4_K_XL.gguf".into(),
            size: 17_659_407_264,
            app_name: "llama-qwen3.8-27b".into(),
            alias: "qwen3.8-27b".into(),
            ..Default::default()
        }
    }

    fn has(args: &[String], name: &str, value: &str) -> bool {
        args.windows(2).any(|w| w[0] == name && w[1] == value)
    }

    fn error_fields(cfg: &Config) -> Vec<&'static str> {
        cfg.problems(None).into_iter().filter(|p| p.error).map(|p| p.field).collect()
    }

    #[test]
    fn default_config_with_a_model_is_valid() {
        assert_eq!(error_fields(&sample()), Vec::<&str>::new());
        assert!(error_fields(&Config::default()).contains(&"repo"));
    }

    #[test]
    fn context_is_multiplied_by_parallel_requests() {
        let cfg = Config { ctx: 8192, parallel: 4, ..sample() };
        assert!(has(&cfg.llama_args(), "--ctx-size", "32768"));
    }

    #[test]
    fn mtp_sources() {
        let mut cfg = Config { draft_type: "draft-mtp".into(), ..sample() };
        let args = cfg.llama_args();
        assert!(has(&args, "--spec-type", "draft-mtp"));
        assert!(!args.iter().any(|a| a == "--spec-draft-hf" || a == "--spec-draft-model"));

        cfg.draft_file = "MTP/mtp-Qwen3.8-27B-Q4_0.gguf".into();
        let args = cfg.llama_args();
        assert!(has(&args, "--spec-draft-hf", "unsloth/Qwen3.8-27B-GGUF"));
        assert!(has(&args, "--spec-draft-model", "MTP/mtp-Qwen3.8-27B-Q4_0.gguf"));

        cfg.draft_repo = "someone/other-mtp".into();
        cfg.ngram_type = "ngram-mod".into();
        let args = cfg.llama_args();
        assert!(has(&args, "--spec-draft-hf", "someone/other-mtp"));
        assert!(has(&args, "--spec-type", "draft-mtp,ngram-mod"));
    }

    #[test]
    fn invalid_settings_are_reported_on_their_field() {
        let cases: Vec<(&str, Config)> = vec![
            ("gpus", Config { gpus: 5, ..sample() }),
            ("ubatch", Config { ubatch: 4096, ..sample() }),
            ("extra_args", Config { extra_args: "--foo 'bar".into(), ..sample() }),
            ("extra_args", Config { extra_args: "--port=1".into(), ..sample() }),
            ("template_kwargs", Config { template_kwargs: "[1]".into(), ..sample() }),
            ("draft_file", Config { draft_type: "draft-mtp".into(), draft_file: "../x.gguf".into(), ..sample() }),
            ("draft_repo", Config { draft_type: "draft-simple".into(), ..sample() }),
            ("cache_disk", Config { cache_disk: 1024, cache_ram: 0, ..sample() }),
            ("min_containers", Config { min_containers: 2, max_containers: 1, ..sample() }),
        ];
        for (field, cfg) in cases {
            assert_eq!(error_fields(&cfg), vec![field]);
        }
    }

    #[test]
    fn sliding_window_layers_stop_growing() {
        let info = GgufInfo { kv_full_k: 100, kv_full_v: 100, kv_swa_k: 100, kv_swa_v: 100, sliding_window: Some(1024), ..Default::default() };
        let cfg = Config { ctx: 100_000, ..sample() };
        let m = estimate_memory(&cfg, Some(&info));
        assert_eq!(m.context, 100_000.0 * 400.0 + (1024.0 + 512.0) * 400.0);
        let full = estimate_memory(&Config { swa_full: true, ..cfg }, Some(&info));
        assert_eq!(full.context, 100_000.0 * 800.0);
    }

    #[test]
    fn speed_matches_benchmarks() {
        let speed = |id: &str, size: f64, layers: u32| {
            let gpu = GPUS.into_iter().find(|g| g.id == id).unwrap();
            tokens_per_second(gpu.speed, size, 0.0, &GgufInfo { layers, ..Default::default() })
        };
        // Llama 2 7B Q4_0, measured with flash attention.
        for (gpu, measured) in [("T4", 44.0), ("L40S", 153.8), ("A100-80GB", 200.9), ("H100", 280.7)] {
            let estimate = speed(gpu, 3.83e9, 32);
            assert!((estimate / measured - 1.0_f64).abs() < 0.1, "{gpu}: {estimate:.0} instead of {measured}");
        }
    }

    #[test]
    fn speed_only_when_it_fits_on_the_gpu() {
        let info = GgufInfo { layers: 64, ..Default::default() };
        let fits = compare_gpus(&sample(), Some(&info));
        let of = |id: &str| fits.iter().find(|f| f.gpu == id).unwrap();
        assert!(of("T4").used > 1.0 && of("T4").speed.is_none());
        assert!(of("A10").speed.unwrap() < of("H100").speed.unwrap());
        assert!(compare_gpus(&sample(), None).iter().all(|f| f.speed.is_none()));

        // The same file is faster if most of it is experts that sit out.
        let experts = GgufInfo { experts: 128, experts_used: 8, expert_share: 0.9, ..info };
        assert!(compare_gpus(&sample(), Some(&experts))[2].speed > of("A10").speed);
    }

    #[test]
    fn slugs() {
        assert_eq!(slug("unsloth/Qwen3.8-27B-GGUF"), "qwen3.8-27b");
        assert_eq!(slug("a/some model_GGUF"), "some-model");
        assert_eq!(slug("a/GGUF"), "model");
    }
}
