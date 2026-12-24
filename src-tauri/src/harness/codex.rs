//! Codex.

use std::path::Path;

use serde_json::Value;

use super::{Harness, Launch, Link, Step, KEY_ENV, KEY_PLACEHOLDER};

pub static HARNESS: Harness = Harness {
    id: "codex",
    name: "Codex",
    about: "OpenAI's coding agent for the terminal.",
    docs: "https://learn.chatgpt.com/docs/codex/cli",
    program: "codex",
    package: "@openai/codex",
    install: &["npm", "install", "-g", "@openai/codex"],
    update: &["codex", "update"],
    min_context: 32768,
    launch,
    manual,
};

const PROFILE: &str = "mserver.config.toml";

/// Variables with another login, another place for Codex's data, or the marks of a sandbox it is started from.
const UNSET: &[&str] = &[
    "OPENAI_API_KEY",
    "OPENAI_BASE_URL",
    "OPENAI_ORGANIZATION",
    "OPENAI_PROJECT",
    "OPENAI_FEDERATION_RULE_ID",
    "OPENAI_IDENTITY_TOKEN_FILE",
    "OPENAI_WORKLOAD_IDENTITY_CONTEXT",
    "CODEX_API_KEY",
    "CODEX_ACCESS_TOKEN",
    "CODEX_SQLITE_HOME",
    "CODEX_SANDBOX",
    "CODEX_SANDBOX_NETWORK_DISABLED",
    "CODEX_THREAD_ID",
];

/// The profile, a layer over `config.toml`. Codex keeps writing its own choices to the latter.
fn profile(link: &Link) -> String {
    // A JSON string is also a TOML string.
    let text = |value: &str| Value::from(value).to_string();
    let model = text(&link.model);
    let url = text(&format!("{}/v1", link.url));
    let key = text(KEY_ENV);
    let context = link.context;
    // Codex sends no output limit, so the last quarter of the context stays free for the answer.
    let compact_at = context / 4 * 3;
    let tool_output = (context / 8).min(10000);
    let images = link.images;
    format!(
        r#"model = {model}
review_model = {model}
model_provider = "mserver"
model_context_window = {context}
model_auto_compact_token_limit = {compact_at}
tool_output_token_limit = {tool_output}
# The automatic reviewer is one of OpenAI's models.
approvals_reviewer = "user"
# OpenAI's web search, telemetry and update prompt.
web_search = "disabled"
check_for_update_on_startup = false

[model_providers.mserver]
name = "MServer"
base_url = {url}
env_key = {key}
wire_api = "responses"
# A sleeping server answers 503 for minutes. These add up to about 5 minutes of retries.
request_max_retries = 8
stream_max_retries = 5
# llama.cpp can be silent for minutes while it reads a long prompt.
stream_idle_timeout_ms = 1800000

[model_providers.mserver.capabilities]
remote_compaction = "unsupported"

[analytics]
enabled = false

[feedback]
enabled = false

[memories]
extract_model = {model}
consolidation_model = {model}

# llama.cpp leaves out the grouped tools of subagents and goals, so the model would never see them.
[agents]
enabled = false

[features]
goals = false
apps = false
plugins = false
remote_plugin = false
view_image = {images}
"#
    )
}

/// Settings for a home of its own only, as the first and last lines of the profile.
///
/// Codex's "elevated" Windows sandbox has accounts that all homes share, and setting it up in a second home changes
/// their passwords under the first. So it must not be asked for: `mxc` (`prefer_mxc`, which Codex calls unstable)
/// needs no accounts and no administrator, and `unelevated` is for Windows without it. A PowerShell profile can't
/// run inside `mxc`, so shells start without one.
const OWN_HOME_TOP: &str = "allow_login_shell = false\nsuppress_unstable_features_warning = true\n";
/// Goes on in `[features]`, the last table of the profile.
const OWN_HOME_END: &str = r#"prefer_mxc = true

[windows]
sandbox = "unelevated"
"#;

fn launch(link: &Link, folder: &Path) -> Launch {
    Launch {
        // Without --no-daemon, a background server started earlier could answer, with its own key and settings.
        args: ["--profile", "mserver", "--no-daemon", "--model", &link.model].map(String::from).to_vec(),
        // A home of its own: the user's login, settings and MCP servers stay out, and their files stay as they are.
        env: vec![("CODEX_HOME".into(), folder.display().to_string())],
        unset: UNSET.to_vec(),
        files: vec![(PROFILE, format!("{OWN_HOME_TOP}{}{OWN_HOME_END}", profile(link)))],
    }
}

fn manual(link: &Link) -> Vec<Step> {
    vec![
        Step {
            text: format!("In PowerShell, save your server's key in place of {KEY_PLACEHOLDER}. Then open a new terminal."),
            file: String::new(),
            code: format!("setx {KEY_ENV} {KEY_PLACEHOLDER}"),
        },
        Step { text: "Create this file.".into(), file: format!(r"%USERPROFILE%\.codex\{PROFILE}"), code: profile(link) },
        Step {
            text: "Go to your project folder and start Codex with that profile. \
                   Start it with just `codex` to use your normal setup again."
                .into(),
            file: String::new(),
            code: "codex --profile mserver --no-daemon".into(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::super::tests::link;
    use super::*;

    #[test]
    fn everything_goes_to_the_server() {
        let launch = launch(&link(), Path::new("C:/private folder"));
        let profile = &launch.files[0].1;
        assert!(profile.contains(r#"base_url = "https://me--llama-qwen-server.us-east.modal.direct/v1""#));
        assert!(profile.contains(r#"review_model = "qwen3.8-27b""#));
        assert!(profile.contains("model_context_window = 131072\nmodel_auto_compact_token_limit = 98304\n"));
        assert!(profile.contains("view_image = false"));
        assert_eq!(launch.env, [("CODEX_HOME".to_string(), "C:/private folder".to_string())]);
        assert!(launch.unset.contains(&"OPENAI_API_KEY"));
        assert!(profile.ends_with("prefer_mxc = true\n\n[windows]\nsandbox = \"unelevated\"\n"));
    }

    #[test]
    fn the_manual_asks_for_the_key() {
        let steps = manual(&link());
        assert_eq!(steps[0].code, "setx MSERVER_API_KEY YOUR_KEY");
        assert_eq!(steps[1].code, profile(&link()));
    }
}
