//! Pi.

use std::path::Path;

use serde_json::{json, Value};

use super::{Harness, Launch, Link, Step, KEY_ENV, KEY_PLACEHOLDER};

pub static HARNESS: Harness = Harness {
    id: "pi",
    name: "Pi",
    about: "A small terminal coding agent that you can extend.",
    docs: "https://pi.dev/docs/latest",
    program: "pi",
    package: "@earendil-works/pi-coding-agent",
    install: &["npm", "install", "-g", "@earendil-works/pi-coding-agent"],
    update: &["pi", "update", "--self"],
    min_context: 16384,
    launch,
    manual,
};

fn launch(link: &Link, folder: &Path) -> Launch {
    let mut settings = patience();
    settings["defaultProvider"] = json!("mserver");
    settings["defaultModel"] = json!(link.model);
    settings["compaction"] = json!({
        "enabled": true,
        "reserveTokens": link.context / 5,
        "keepRecentTokens": (link.context / 8).min(20000),
    });
    // Every start looks like a new installation, because this file is written again.
    settings["enableInstallTelemetry"] = json!(false);
    Launch {
        args: ["--provider", "mserver", "--model", &link.model].map(String::from).to_vec(),
        // A folder of its own: Pi writes to it, and the user's extensions would connect to their own servers.
        env: vec![("PI_CODING_AGENT_DIR".into(), folder.to_string_lossy().into_owned())],
        files: vec![
            ("settings.json", settings.to_string()),
            ("models.json", models(link, &format!("${KEY_ENV}")).to_string()),
        ],
        ..Launch::default()
    }
}

/// Settings that sit out a sleeping server: it answers 503 for up to 3 minutes, and reading a long prompt can take
/// minutes too. Provider retries are at most 8 seconds apart, so 40 of them last about 4 minutes.
fn patience() -> Value {
    json!({
        "httpIdleTimeoutMs": 0,
        "retry": { "enabled": true, "maxRetries": 5, "provider": { "maxRetries": 40 } },
    })
}

fn models(link: &Link, key: &str) -> Value {
    let input: &[&str] = if link.images { &["text", "image"] } else { &["text"] };
    json!({ "providers": { "mserver": {
        "baseUrl": format!("{}/v1", link.url),
        "api": "openai-completions",
        "apiKey": key,
        // What llama.cpp understands.
        "compat": { "supportsDeveloperRole": false, "supportsReasoningEffort": false, "maxTokensField": "max_tokens" },
        "models": [{
            "id": link.model,
            "input": input,
            "contextWindow": link.context,
            "maxTokens": (link.context / 4).min(32000),
        }],
    } } })
}

fn manual(link: &Link) -> Vec<Step> {
    vec![
        Step {
            text: format!(
                "Add the server to this file (create it if it's missing). If it already has a \"providers\" part, add \
                 only \"mserver\" inside it. Put your key in place of {KEY_PLACEHOLDER}."
            ),
            file: r"%USERPROFILE%\.pi\agent\models.json".into(),
            code: format!("{:#}", models(link, KEY_PLACEHOLDER)),
        },
        Step {
            text: "The server sleeps when idle. Add these lines to your settings so that Pi waits while it wakes up. \
                   They apply to your other providers too."
                .into(),
            file: r"%USERPROFILE%\.pi\agent\settings.json".into(),
            code: format!("{:#}", patience()),
        },
        Step {
            text: "Start Pi with your model. Inside Pi, /model switches between your models.".into(),
            file: String::new(),
            code: format!("pi --provider mserver --model {}", link.model),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::super::tests::link;
    use super::*;

    #[test]
    fn a_session_only_uses_our_model() {
        let launch = launch(&link(), Path::new("C:/private"));
        assert_eq!(launch.args, ["--provider", "mserver", "--model", "qwen3.8-27b"]);
        assert_eq!(launch.env, [("PI_CODING_AGENT_DIR".to_string(), "C:/private".to_string())]);
        let file = |name| serde_json::from_str::<Value>(&launch.files.iter().find(|f| f.0 == name).unwrap().1).unwrap();
        let provider = &file("models.json")["providers"]["mserver"];
        assert_eq!(provider["baseUrl"], format!("{}/v1", link().url));
        assert_eq!(provider["apiKey"], "$MSERVER_API_KEY");
        assert_eq!(provider["models"][0]["contextWindow"], 131072);
        assert_eq!(file("settings.json")["defaultModel"], "qwen3.8-27b");
    }
}
