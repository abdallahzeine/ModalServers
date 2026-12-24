//! Claude Code.

use std::path::Path;

use serde_json::{json, Map, Value};

use super::{Harness, Launch, Link, Step, KEY_PLACEHOLDER};

pub static HARNESS: Harness = Harness {
    id: "claude",
    name: "Claude Code",
    about: "Anthropic's coding agent for the terminal.",
    docs: "https://code.claude.com/docs/en/overview",
    program: "claude",
    package: "@anthropic-ai/claude-code",
    install: &["npm", "install", "-g", "@anthropic-ai/claude-code"],
    update: &["claude", "update"],
    min_context: 65536,
    launch,
    manual,
};

/// Variables that send requests elsewhere, change how they are built, or make Claude Code believe that another
/// Claude Code session started it.
const UNSET: &[&str] = &[
    "ANTHROPIC_API_KEY",
    "ANTHROPIC_CUSTOM_HEADERS",
    "ANTHROPIC_BETAS",
    "CLAUDE_CODE_OAUTH_TOKEN",
    "CLAUDE_CODE_USE_ANTHROPIC_AWS",
    "CLAUDE_CODE_USE_ANTHROPIC_GOOGLE_CLOUD",
    "CLAUDE_CODE_USE_BEDROCK",
    "CLAUDE_CODE_USE_FOUNDRY",
    "CLAUDE_CODE_USE_MANTLE",
    "CLAUDE_CODE_USE_VERTEX",
    "CLAUDE_CODE_PROVIDER_MANAGED_BY_HOST",
    "CLAUDE_CODE_EFFORT_LEVEL",
    "CLAUDE_CODE_AUTO_COMPACT_WINDOW",
    "CLAUDE_AUTOCOMPACT_PCT_OVERRIDE",
    "DISABLE_COMPACT",
    "DISABLE_AUTO_COMPACT",
    "CLAUDECODE",
    "CLAUDE_CODE_ENTRYPOINT",
    "CLAUDE_CODE_CHILD_SESSION",
    "CLAUDE_CODE_SESSION_ID",
    "CLAUDE_CODE_SESSION_ATTENDED",
    "CLAUDE_CODE_MESSAGING_SOCKET",
    "CLAUDE_CODE_MESSAGING_TOKEN",
    "CLAUDE_CODE_CHILD_NOTES_DIR",
    "CLAUDE_CODE_TASK_LIST_ID",
    "CLAUDE_CODE_ENABLE_CFC",
    "CLAUDE_CODE_SIMPLE",
];

fn variables(link: &Link) -> Vec<(&'static str, String)> {
    let mut variables = vec![("ANTHROPIC_BASE_URL", link.url.clone())];
    // Every role, so that nothing asks for one of Anthropic's models.
    variables.extend(
        [
            "ANTHROPIC_MODEL",
            "ANTHROPIC_DEFAULT_OPUS_MODEL",
            "ANTHROPIC_DEFAULT_SONNET_MODEL",
            "ANTHROPIC_DEFAULT_HAIKU_MODEL",
            "ANTHROPIC_DEFAULT_FABLE_MODEL",
            "ANTHROPIC_SMALL_FAST_MODEL",
            "CLAUDE_CODE_SUBAGENT_MODEL",
        ]
        .map(|name| (name, link.model.clone())),
    );
    variables.extend([
        ("CLAUDE_CODE_SUBAGENT_MODEL_FORCE", "1".into()),
        // Claude Code can't know the model's window, and would assume a million tokens.
        ("CLAUDE_CODE_MAX_CONTEXT_TOKENS", link.context.to_string()),
        ("CLAUDE_CODE_MAX_OUTPUT_TOKENS", (link.context / 4).min(32000).to_string()),
        // A sleeping server answers 503 for minutes. 15 is the most retries allowed, over 5 minutes of waiting.
        ("CLAUDE_CODE_MAX_RETRIES", "15".into()),
        // llama.cpp can be silent for minutes while it reads a long prompt.
        ("API_TIMEOUT_MS", "3600000".into()),
        ("API_FORCE_IDLE_TIMEOUT", "0".into()),
        ("CLAUDE_STREAM_IDLE_TIMEOUT_MS", "1800000".into()),
        ("CLAUDE_CODE_DISABLE_NONSTREAMING_FALLBACK", "1".into()),
        // Only Anthropic's servers understand these.
        ("CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS", "1".into()),
        ("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1".into()),
        ("ENABLE_TOOL_SEARCH", "false".into()),
        // A changing line at the start of the prompt would make llama.cpp read all of it again every time.
        ("CLAUDE_CODE_ATTRIBUTION_HEADER", "0".into()),
        // Suggestions cost a request after every answer.
        ("CLAUDE_CODE_ENABLE_PROMPT_SUGGESTION", "false".into()),
    ]);
    variables
}

/// A settings file for `--settings`. It wins over the user's and the project's settings, variables included.
fn settings(link: &Link) -> Map<String, Value> {
    let mut env: Map<String, Value> = variables(link).into_iter().map(|(name, value)| (name.into(), value.into())).collect();
    // An API key from somewhere else must not reach the server.
    env.insert("ANTHROPIC_API_KEY".into(), "".into());
    let mut settings = Map::new();
    settings.insert("model".into(), link.model.clone().into());
    settings.insert("env".into(), env.into());
    // Web search runs on Anthropic's servers, and auto mode relies on Anthropic's models to judge commands.
    let mut deny = vec!["WebSearch".to_string()];
    if !link.images {
        // llama.cpp rejects an image the model can't see, and every later request would carry it again.
        deny.extend(["png", "jpg", "jpeg", "gif", "webp", "pdf"].map(|kind| format!("Read(//**/*.{kind})")));
    }
    settings.insert("permissions".into(), json!({ "deny": deny }));
    settings.insert("disableAutoMode".into(), "disable".into());
    settings.insert("skipWebFetchPreflight".into(), true.into());
    settings
}

fn pretty(settings: Map<String, Value>) -> String {
    serde_json::to_string_pretty(&settings).expect("JSON with text keys")
}

fn launch(link: &Link, folder: &Path) -> Launch {
    const SETTINGS: &str = "mserver-settings.json";
    let mut env: Vec<(String, String)> = variables(link).into_iter().map(|(name, value)| (name.into(), value)).collect();
    // A folder of its own: the user's login, model, plugins and hooks stay out, and their files stay as they are.
    env.push(("CLAUDE_CONFIG_DIR".into(), folder.display().to_string()));
    env.push(("ANTHROPIC_AUTH_TOKEN".into(), link.key.clone()));
    Launch {
        args: vec!["--settings".into(), folder.join(SETTINGS).display().to_string(), "--model".into(), link.model.clone()],
        env,
        unset: UNSET.to_vec(),
        files: vec![(SETTINGS, pretty(settings(link)))],
    }
}

fn manual(link: &Link) -> Vec<Step> {
    let mut settings = settings(link);
    settings["env"]["ANTHROPIC_AUTH_TOKEN"] = KEY_PLACEHOLDER.into();
    vec![
        Step {
            text: format!("Create this file and put your server's key in place of {KEY_PLACEHOLDER}."),
            file: r"%USERPROFILE%\.claude\mserver.json".into(),
            code: pretty(settings),
        },
        Step {
            text: "In PowerShell, go to your project folder and start Claude Code with that file. \
                   Start it with just `claude` to use your normal setup again."
                .into(),
            file: String::new(),
            code: r#"claude --settings "$HOME\.claude\mserver.json""#.into(),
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
        let settings: Value = serde_json::from_str(&launch.files[0].1).unwrap();
        for name in ["ANTHROPIC_MODEL", "ANTHROPIC_DEFAULT_HAIKU_MODEL", "CLAUDE_CODE_SUBAGENT_MODEL"] {
            assert_eq!(settings["env"][name], "qwen3.8-27b");
        }
        assert_eq!(settings["env"]["ANTHROPIC_BASE_URL"], link().url);
        assert_eq!(settings["env"]["CLAUDE_CODE_MAX_OUTPUT_TOKENS"], "32000");
        assert!(launch.env.contains(&("ANTHROPIC_AUTH_TOKEN".into(), "wk-1.ws-2".into())));
        assert!(launch.env.iter().any(|(name, value)| name == "CLAUDE_CONFIG_DIR" && value == "C:/private folder"));
        assert!(launch.unset.contains(&"ANTHROPIC_API_KEY"));
    }

    #[test]
    fn the_manual_asks_for_the_key() {
        let steps = manual(&link());
        let settings: Value = serde_json::from_str(&steps[0].code).unwrap();
        assert_eq!(settings["env"]["ANTHROPIC_AUTH_TOKEN"], KEY_PLACEHOLDER);
    }
}
