//! Runs the Modal command line tool.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::LazyLock;
use std::time::Duration;

use regex::Regex;
use serde::Serialize;
use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::mpsc;

/// Long enough for a slow connection; none of the short commands should take this long.
const TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Serialize, Clone)]
pub struct Profile {
    pub name: String,
    pub active: bool,
}

#[derive(Serialize)]
pub struct Status {
    pub version: Option<String>,
    pub profiles: Vec<Profile>,
}

#[derive(Serialize)]
pub struct App {
    pub id: String,
    pub name: String,
    pub state: String,
    /// Running containers.
    pub containers: u32,
    pub created: String,
}

/// Modal from a virtual environment in or above the working directory, else the one on PATH, else Python's: some
/// Python installers don't add the folder with `modal` to PATH.
fn program() -> Command {
    let (python, package) = if cfg!(windows) {
        (".venv/Scripts/python.exe", ".venv/Lib/site-packages/modal")
    } else {
        (".venv/bin/python", ".venv/bin/modal")
    };
    let folder = std::env::current_dir().ok().and_then(|dir| {
        dir.ancestors().take(3).find(|d| d.join(python).is_file() && d.join(package).exists()).map(Path::to_path_buf)
    });
    // Not the venv's own modal.exe: that launcher breaks when the folder is moved.
    let python = match folder {
        Some(folder) => folder.join(python),
        None => match crate::harness::find("modal") {
            Some(modal) => return Command::new(modal),
            None => "python".into(),
        },
    };
    let mut command = Command::new(python);
    command.args(["-m", "modal"]);
    command
}

pub fn command(profile: &str, args: &[&str]) -> Command {
    let mut command = program();
    command
        .args(args)
        .env("PYTHONUTF8", "1") // the CLI prints characters Windows code pages lack
        .env("PYTHONUNBUFFERED", "1")
        .env("NO_COLOR", "1")
        .env("COLUMNS", "200")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    if !profile.is_empty() {
        command.env("MODAL_PROFILE", profile);
    }
    #[cfg(windows)]
    command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    command
}

pub fn start(command: &mut Command) -> Result<Child, String> {
    command.spawn().map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => "The Modal CLI isn't installed. Run: python -m pip install modal".into(),
        _ => format!("Can't start the Modal CLI: {e}"),
    })
}

/// Runs a short command and returns what it prints.
pub async fn output(profile: &str, args: &[&str]) -> Result<String, String> {
    let child = start(&mut command(profile, args))?;
    let pid = child.id();
    let out = match tokio::time::timeout(TIMEOUT, child.wait_with_output()).await {
        Ok(out) => out.map_err(|e| format!("Can't run the Modal CLI: {e}"))?,
        Err(_) => {
            pid.map(kill_tree);
            return Err("Modal took too long to answer. Check your connection and try again.".into());
        }
    };
    let stdout = clean(&String::from_utf8_lossy(&out.stdout));
    if out.status.success() {
        return Ok(stdout);
    }
    let stderr = clean(&String::from_utf8_lossy(&out.stderr));
    Err(error_text(if stderr.trim().is_empty() { &stdout } else { &stderr }))
}

/// The message inside the box the CLI draws around errors.
fn error_text(output: &str) -> String {
    let lines: Vec<&str> = output
        .lines()
        .map(|l| l.trim_matches(|c: char| c.is_whitespace() || "│╭╮╰╯─┌┐└┘|".contains(c)))
        .filter(|l| !l.is_empty() && *l != "Error" && !l.starts_with("Usage:"))
        .collect();
    if lines.is_empty() { "The Modal CLI failed without a message.".into() } else { lines.join(" ") }
}

/// Why `modal deploy` failed: the last error box in its output.
pub fn deploy_error(output: &str) -> String {
    match output.rfind("─ Error ") {
        Some(start) => error_text(&output[start..]),
        None => "Modal couldn't deploy the server. The log says why.".into(),
    }
}

/// A line without the right edge of the CLI's boxes, which wraps in a narrow log.
fn unboxed(line: &str) -> String {
    static EDGE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(─{3,}[╮┐╯┘]?|\s+│)\s*$").unwrap());
    EDGE.replace(line, "").into_owned()
}

/// Without terminal colors and cursor movements.
pub fn clean(text: &str) -> String {
    static ANSI: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\x1b(\[[0-9;?]*[A-Za-z]|\][^\x07\x1b]*(\x07|\x1b\\))").unwrap());
    ANSI.replace_all(text, "").replace('\r', "")
}

/// What a terminal would show of a line that is drawn again and again, like a spinner: its last state.
fn last_drawn(line: &str) -> String {
    static START: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\r|\x1b\[\d*[DG]").unwrap());
    START.split(line).map(clean).filter(|state| !state.trim().is_empty()).last().unwrap_or_default()
}

/// Sends each line of both outputs to the returned channel, which closes when the process ends them.
pub fn lines(child: &mut Child) -> mpsc::UnboundedReceiver<String> {
    fn forward(stream: Option<impl AsyncRead + Unpin + Send + 'static>, sender: mpsc::UnboundedSender<String>) {
        let Some(stream) = stream else { return };
        tauri::async_runtime::spawn(async move {
            let mut reader = BufReader::new(stream);
            let mut line = Vec::new();
            while matches!(reader.read_until(b'\n', &mut line).await, Ok(n) if n > 0) {
                let text = unboxed(last_drawn(&String::from_utf8_lossy(&line)).trim_end());
                line.clear();
                if sender.send(text).is_err() {
                    break;
                }
            }
        });
    }
    let (sender, receiver) = mpsc::unbounded_channel();
    forward(child.stdout.take(), sender.clone());
    forward(child.stderr.take(), sender);
    receiver
}

/// Ends a process and its children: on Windows `modal.exe` only launches Python.
pub fn kill_tree(pid: u32) {
    let mut command = if cfg!(windows) {
        let mut c = std::process::Command::new("taskkill");
        c.args(["/PID", &pid.to_string(), "/T", "/F"]);
        c
    } else {
        let mut c = std::process::Command::new("kill");
        c.arg(pid.to_string());
        c
    };
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
    let _ = command.stdout(Stdio::null()).stderr(Stdio::null()).status();
}

pub async fn status() -> Status {
    let version = output("", &["--version"]).await.ok();
    Status { version: version.and_then(|v| v.split_whitespace().last().map(Into::into)), profiles: profiles() }
}

fn home() -> PathBuf {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_default()
}

fn profiles() -> Vec<Profile> {
    let path = std::env::var_os("MODAL_CONFIG_PATH").map(PathBuf::from).unwrap_or_else(|| home().join(".modal.toml"));
    let mut found = parse_profiles(&std::fs::read_to_string(path).unwrap_or_default());
    if found.is_empty() && std::env::var_os("MODAL_TOKEN_ID").is_some() {
        found.push(Profile { name: String::new(), active: true });
    }
    found
}

/// Names only: the tokens in this file stay out of the app.
fn parse_profiles(toml: &str) -> Vec<Profile> {
    let mut out: Vec<Profile> = Vec::new();
    for line in toml.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            out.push(Profile { name: name.trim_matches('"').into(), active: false });
        } else if let (Some(profile), Some((key, value))) = (out.last_mut(), line.split_once('=')) {
            if key.trim() == "active" {
                profile.active = value.trim() == "true";
            }
        }
    }
    out
}

pub async fn apps(profile: &str) -> Result<Vec<App>, String> {
    let text = output(profile, &["app", "list", "--json"]).await?;
    let list: Vec<Value> = serde_json::from_str(&text).map_err(|_| "Modal sent a list this app can't read.")?;
    let text = |v: &Value| v.as_str().map_or_else(|| if v.is_null() { String::new() } else { v.to_string() }, Into::into);
    Ok(list
        .iter()
        .map(|a| App {
            id: text(&a["app_id"]),
            name: text(&a["description"]),
            state: text(&a["state"]),
            containers: text(&a["tasks"]).parse().unwrap_or(0),
            created: text(&a["created_at"]),
        })
        .collect())
}

/// Workspaces with role-based access give a new token no access: this lets it reach the environment servers are deployed to.
pub async fn allow_proxy_token(profile: &str, id: &str) -> Result<(), String> {
    let list = async |args: &[&str]| -> Result<Vec<Value>, String> {
        serde_json::from_str(&output(profile, args).await?).map_err(|_| "Modal sent a list this app can't read.".into())
    };
    let tokens = list(&["workspace", "proxy-tokens", "list", "--json"]).await?;
    if !tokens.iter().any(|t| t["token_id"] == id && t["scoped"] == true) {
        return Ok(());
    }
    let environments = list(&["environment", "list", "--json"]).await?;
    let active = |e: &&Value| e["active"] == true || e["active"] == "True";
    let name = environments.iter().find(active).and_then(|e| e["name"].as_str()).unwrap_or("main");
    output(profile, &["workspace", "proxy-tokens", "allow", id, name])
        .await
        .map(drop)
        .map_err(|e| format!("The token was created, but Modal didn't give it access to \"{name}\": {e}"))
}

/// (server URL, dashboard URL) in the output of `modal deploy`.
pub fn deployed_urls(output: &str) -> (Option<String>, Option<String>) {
    static SERVER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"https://[^\s'"/]+\.modal\.(?:direct|run)"#).unwrap());
    static DASHBOARD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"https://modal\.com/apps/[^\s'"]+"#).unwrap());
    let last = |r: &Regex| r.find_iter(output).last().map(|m| m.as_str().trim_end_matches(['.', ',']).to_string());
    (last(&SERVER), last(&DASHBOARD))
}

/// A Hugging Face token from the usual places outside this app.
pub fn system_hf_token() -> Option<String> {
    let from_file = |p: &Path| std::fs::read_to_string(p).ok();
    std::env::var("HF_TOKEN")
        .ok()
        .or_else(|| from_file(&home().join(".cache/huggingface/token")))
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_in_deploy_output() {
        let output = "✓ Created objects.\n├── 🔨 Created server Server.\n│   https://me--llama-qwen-server.us-east.modal.direct 🔑\n\
            View Deployment: https://modal.com/apps/me/main/deployed/llama-qwen\n";
        assert_eq!(
            deployed_urls(output),
            (
                Some("https://me--llama-qwen-server.us-east.modal.direct".into()),
                Some("https://modal.com/apps/me/main/deployed/llama-qwen".into())
            )
        );
        assert_eq!(deployed_urls("nothing here"), (None, None));
    }

    #[test]
    fn spinners_leave_one_line() {
        let spinner = "\x1b[?25l│\n◒  Upgrading\x1b[999D\x1b[J◐  Upgrading.\x1b[999D\x1b[J◇  Upgrade complete\r\n\n\x1b[32mdone\x1b[0m\n";
        let shown: Vec<_> = spinner.lines().map(last_drawn).collect();
        assert_eq!(shown, ["│", "◇  Upgrade complete", "", "done"]);
        assert_eq!(last_drawn("10%\r50%\r100%\r\n"), "100%");
    }

    #[test]
    fn profile_names() {
        let found = parse_profiles("[one]\ntoken_id = \"ak-1\"\n\n[two]\ntoken_id = \"ak-2\"\nactive = true\n");
        let found: Vec<_> = found.iter().map(|p| (p.name.as_str(), p.active)).collect();
        assert_eq!(found, [("one", false), ("two", true)]);
    }

    #[test]
    fn boxed_errors_become_text() {
        let output = "╭─ Error ─────╮\n│ Token is    │\n│ missing.    │\n╰─────────────╯\n";
        assert_eq!(error_text(&clean(output)), "Token is missing.");
    }

    #[test]
    fn failed_deploys_say_why() {
        let output = "Building image\n┌─ Error ─────┐\n│ Token is    │\n│ missing.    │\n└─────────────┘\n";
        let log: Vec<_> = output.lines().map(unboxed).collect();
        assert_eq!(log, ["Building image", "┌─ Error ", "│ Token is", "│ missing.", "└"]);
        assert_eq!(deploy_error(&log.join("\n")), "Token is missing.");
        assert_eq!(deploy_error("Killed"), "Modal couldn't deploy the server. The log says why.");
        assert_eq!(unboxed("├── Created server https://a.modal.direct"), "├── Created server https://a.modal.direct");
    }
}
