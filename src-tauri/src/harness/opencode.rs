//! OpenCode, version 2 (`@opencode/cli`).

use std::path::Path;

use serde_json::{json, Map, Value};

use super::{Harness, Launch, Link, Step, KEY_ENV, KEY_PLACEHOLDER};

pub static HARNESS: Harness = Harness {
    id: "opencode",
    name: "OpenCode",
    about: "An open source coding agent that works in the terminal.",
    docs: "https://opencode.ai/docs",
    program: "opencode",
    package: "@opencode/cli",
    install: &["npm", "install", "-g", "@opencode/cli"],
    update: &["opencode", "upgrade"],
    min_context: 32768,
    launch,
    manual,
};

/// A provider name of its own, so that nothing in the user's settings is merged into it.
const SESSION: &str = "mserver-session";

fn launch(link: &Link, folder: &Path) -> Launch {
    let model = format!("{SESSION}/{}", link.model);
    let agents: Map<String, Value> = ["build", "plan", "general", "explore", "title", "summary", "compaction"]
        .into_iter()
        .map(|agent| (agent.into(), json!({ "model": model })))
        .collect();
    let config = json!({
        "model": model,
        "providers": { SESSION: provider(link, &format!("{{env:{KEY_ENV}}}")) },
        // Nothing else may answer: not the last used model, and not one that an agent of the user names.
        "policies": [
            { "action": "provider.use", "resource": "*", "effect": "deny" },
            { "action": "provider.use", "resource": SESSION, "effect": "allow" },
        ],
        "agents": agents,
        "compaction": { "auto": true, "buffer": "20%", "keep": { "tokens": (link.context / 8).min(15000) } },
        "plugins": [folder.join("plugin")],
    });
    Launch {
        // Without it, OpenCode uses its background service, which doesn't see these variables.
        args: vec!["--standalone".into()],
        env: vec![("OPENCODE_CONFIG_CONTENT".into(), config.to_string())],
        files: vec![("plugin/index.js", retry_plugin("mserver-session-retry"))],
        ..Launch::default()
    }
}

fn provider(link: &Link, key: &str) -> Value {
    let input: &[&str] = if link.images { &["text", "image"] } else { &["text"] };
    json!({
        "name": "MServer",
        "package": "@opencode/ai/providers/openai-compatible",
        // The first bytes can take minutes, while the server reads a long prompt.
        "settings": { "baseURL": format!("{}/v1", link.url), "apiKey": key, "headerTimeout": false, "chunkTimeout": false },
        "models": { (&link.model): {
            "capabilities": { "tools": true, "input": input, "output": ["text"] },
            "limit": { "context": link.context, "output": (link.context / 4).min(32000) },
            // llama.cpp's name for the output limit.
            "compatibility": { "maxTokensField": "max_tokens" },
        } },
    })
}

/// A sleeping server answers 503 for up to 3 minutes. OpenCode's 10 retries last about 90 seconds and their number
/// is fixed, so this plugin puts them further apart.
fn retry_plugin(id: &str) -> String {
    format!(
        r#"export default {{
  id: "{id}",
  async setup(ctx) {{
    await ctx.session.hook("retry", (event) => {{
      if (event.model.providerID.startsWith("mserver") && event.error.status === 503 && event.decision.retry)
        event.decision = {{ retry: true, delay: 25000 }}
    }})
  }},
}}
"#
    )
}

fn manual(link: &Link) -> Vec<Step> {
    let config = json!({ "providers": { "mserver": provider(link, KEY_PLACEHOLDER) } });
    vec![
        Step {
            text: format!(
                "Add the server to this file (create it if it's missing; yours may end in .jsonc). If it already has a \
                 \"providers\" part, add only \"mserver\" inside it. Put your key in place of {KEY_PLACEHOLDER}."
            ),
            file: r"%USERPROFILE%\.config\opencode\opencode.json".into(),
            code: format!("{config:#}"),
        },
        Step {
            text: "The server sleeps when idle. Save this as a new file, so that OpenCode waits while it wakes up.".into(),
            file: r"%USERPROFILE%\.config\opencode\plugins\mserver.js".into(),
            code: retry_plugin("mserver-retry"),
        },
        Step {
            text: "Start opencode, type this, and choose the model listed under MServer.".into(),
            file: String::new(),
            code: "/models".into(),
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
        assert_eq!(launch.args, ["--standalone"]);
        let config: Value = serde_json::from_str(&launch.env[0].1).unwrap();
        let provider = &config["providers"][SESSION];
        assert_eq!(provider["settings"]["baseURL"], format!("{}/v1", link().url));
        assert_eq!(provider["settings"]["apiKey"], "{env:MSERVER_API_KEY}");
        assert_eq!(provider["models"]["qwen3.8-27b"]["limit"], json!({ "context": 131072, "output": 32000 }));
        for agent in ["build", "title", "compaction", "explore"] {
            assert_eq!(config["agents"][agent]["model"], "mserver-session/qwen3.8-27b");
        }
        assert_eq!(config["policies"][1]["resource"], SESSION);
    }
}
