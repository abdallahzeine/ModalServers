//! Turns settings into the Python file `modal deploy` runs.

use serde_json::{Value, json};

use crate::config::{Config, GPUS};
use crate::llama;

pub const FILE_NAME: &str = "modal_server.py";
const TEMPLATE: &str = include_str!("../templates/modal_server.py");

/// The server, with this llama.cpp release.
pub fn render(cfg: &Config, release: &str) -> Result<String, String> {
    let gpu = GPUS.into_iter().find(|g| g.id == cfg.gpu).ok_or("Choose a GPU from the list.")?;
    let values = [
        ("APP_NAME", json!(cfg.app_name)),
        ("LLAMA_ARGS", json!(cfg.llama_args())),
        ("LLAMA_IMAGE", json!(llama::image(release, gpu.id))),
        ("CUDA_CACHE_DIR", json!(format!("/models/cuda-cache/{}", gpu.id))),
        ("PROMPT_CACHE_DIR", json!(cfg.prompt_cache_dir())),
        ("GPU", json!(format!("{}:{}", gpu.id, cfg.gpus))),
        ("CPU", json!(cfg.cpu)),
        ("MEMORY_MIB", json!(cfg.memory_gb * 1024)),
        ("MIN_CONTAINERS", json!(cfg.min_containers)),
        ("MAX_CONTAINERS", if cfg.max_containers == 0 { json!(null) } else { json!(cfg.max_containers) }),
        ("IDLE_MINUTES", json!(cfg.idle_minutes)),
        ("PARALLEL", json!(cfg.parallel)),
        ("REGION", json!(cfg.region)),
        ("PUBLIC", json!(cfg.public)),
    ];
    fill(&values)
}

/// The template with a Python literal for every "@@NAME@@".
fn fill(values: &[(&str, Value)]) -> Result<String, String> {
    let mut out = String::with_capacity(TEMPLATE.len() + 2048);
    let mut rest = TEMPLATE;
    // One pass, so a value that looks like a placeholder is left alone.
    while let Some((before, after)) = rest.split_once("\"@@") {
        let (name, after) = after.split_once("@@\"").ok_or("The server template has an unfinished placeholder.")?;
        let (_, value) =
            values.iter().find(|(key, _)| *key == name).ok_or(format!("The server template has an unknown placeholder: {name}"))?;
        out.push_str(before);
        out.push_str(&match value {
            Value::Bool(true) => "True".into(),
            Value::Bool(false) => "False".into(),
            Value::Null => "None".into(),
            Value::Array(items) => {
                let lines: Vec<String> = items.iter().map(|i| format!("    {i},\n")).collect();
                format!("[\n{}]", lines.concat())
            }
            other => other.to_string(), // JSON strings and numbers are valid Python
        });
        rest = after;
    }
    out.push_str(rest);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::tests::sample;
    use std::process::Command;

    #[test]
    fn values_are_python_literals() {
        let cfg = Config {
            template_kwargs: r#"{"a": "it's \"@@GPU@@\" \\ é"}"#.into(),
            max_containers: 0,
            public: true,
            ..sample()
        };
        let script = render(&cfg, "b13681").unwrap();
        assert!(script.contains("max_containers=None") && script.contains("unauthenticated=True"));
        assert!(script.contains("gpu=\"A10:1\"") && script.contains("llama.cpp:server-cuda-b13681\""));
        assert!(!script.replace("\\\"@@GPU@@", "").contains("@@"));

        // Python must read back exactly the arguments we meant.
        let code = "import ast,json,sys\nt=ast.parse(open(sys.argv[1],encoding='utf8').read())\n\
            v=[ast.literal_eval(n.value) for n in t.body if isinstance(n,ast.Assign) and n.targets[0].id=='LLAMA_ARGS'][0]\nprint(json.dumps(v))";
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE_NAME);
        std::fs::write(&path, &script).unwrap();
        let out = Command::new("python").arg("-c").arg(code).arg(&path).output().expect("python is needed for this test");
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        let args: Vec<String> = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(args, cfg.llama_args());
    }
}
