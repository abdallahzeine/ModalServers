//! Coding agents ("harnesses") that can work with a deployed model.
//!
//! MServer opens them with settings for one session only, so the user's own configuration of these programs
//! stays as it is. Each harness has a file here that knows its settings; this one finds, installs and opens them.

mod claude;
mod codex;
mod opencode;
mod pi;

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::LazyLock;
use std::time::Duration;

use regex::Regex;
use reqwest::Client;
use serde::Serialize;
use serde_json::Value;
use tokio::process::Command;

/// The environment variable harnesses read the server's key from.
pub const KEY_ENV: &str = "MSERVER_API_KEY";
/// Stands for the key in manuals. The UI can replace it.
pub const KEY_PLACEHOLDER: &str = "YOUR_KEY";

/// A server, as a harness needs to know it. llama.cpp offers the OpenAI chat (`/v1/chat/completions`), OpenAI
/// responses (`/v1/responses`) and Anthropic (`/v1/messages`) APIs, all with the key as a bearer token.
#[derive(Clone, Debug)]
pub struct Link {
    /// Without `/v1` or a slash at the end.
    pub url: String,
    /// "none" for servers without a key, because most harnesses insist on one.
    pub key: String,
    /// What requests call the model.
    pub model: String,
    /// Tokens one request can use, answer included.
    pub context: u32,
    /// Whether the model sees images.
    pub images: bool,
}

/// How to start a harness with a server.
#[derive(Default, Debug)]
pub struct Launch {
    /// Plain words and paths only. cmd.exe rewrites quotes, `%` and `&`, so put JSON in `env` or `files`.
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    /// Variables of the user that would get in the way.
    pub unset: Vec<&'static str>,
    /// Written before the start: name inside the private folder, content. Never the key.
    pub files: Vec<(&'static str, String)>,
}

/// One step of the instructions for connecting a harness by hand, for good.
#[derive(Serialize, Debug)]
pub struct Step {
    pub text: String,
    /// The file `code` belongs in, or "" for a command.
    pub file: String,
    pub code: String,
}

#[derive(Serialize)]
pub struct Harness {
    pub id: &'static str,
    pub name: &'static str,
    /// One sentence on what it is.
    pub about: &'static str,
    pub docs: &'static str,
    /// Its command.
    pub program: &'static str,
    /// On npm, where the newest version is looked up.
    pub package: &'static str,
    /// Command lines; the first word is found with `find`.
    pub install: &'static [&'static str],
    pub update: &'static [&'static str],
    /// The least context it is useful with: its own instructions and tools, plus room to work.
    pub min_context: u32,
    /// `folder` is private to the harness and exists.
    #[serde(skip)]
    pub launch: fn(link: &Link, folder: &Path) -> Launch,
    #[serde(skip)]
    pub manual: fn(link: &Link) -> Vec<Step>,
}

pub static HARNESSES: [&Harness; 4] = [&claude::HARNESS, &codex::HARNESS, &opencode::HARNESS, &pi::HARNESS];

pub fn get(id: &str) -> Result<&'static Harness, String> {
    HARNESSES.into_iter().find(|h| h.id == id).ok_or("MServer doesn't know this agent.".into())
}

#[derive(Serialize)]
pub struct Installed {
    #[serde(flatten)]
    pub harness: &'static Harness,
    /// None if it isn't installed.
    pub path: Option<PathBuf>,
    pub version: Option<String>,
}

/// Every harness, and whether it is installed.
pub async fn list() -> Vec<Installed> {
    let version = async |harness: &'static Harness| {
        let path = find(harness.program);
        let version = match &path {
            Some(path) => version(path).await,
            None => None,
        };
        Installed { harness, path, version }
    };
    futures_util::future::join_all(HARNESSES.into_iter().map(version)).await
}

/// A program's full path. Also looks where installers put programs: PATH only changes for programs started later.
pub fn find(program: &str) -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let home = var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default();
    let mut folders: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    folders.extend(var("APPDATA").map(|p| p.join("npm")));
    folders.extend(var("ProgramFiles").map(|p| p.join("nodejs")));
    folders.extend([".local/bin", ".bun/bin", ".opencode/bin"].map(|p| home.join(p)));
    folders.push("/usr/local/bin".into());
    folders.push("/opt/homebrew/bin".into());
    let names: &[&str] = if cfg!(windows) { &[".exe", ".cmd"] } else { &[""] };
    folders.iter().flat_map(|f| names.iter().map(move |n| f.join(format!("{program}{n}")))).find(|p| p.is_file())
}

fn hidden(program: &Path) -> Command {
    let mut command = Command::new(program);
    command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    command
}

fn first_version(text: &str) -> Option<String> {
    static VERSION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d+\.\d+\.\d+(-[\w.]+)?").unwrap());
    VERSION.find(text).map(|m| m.as_str().into())
}

async fn version(program: &Path) -> Option<String> {
    let output = hidden(program).arg("--version").output();
    let output = tokio::time::timeout(Duration::from_secs(15), output).await.ok()?.ok()?;
    first_version(&String::from_utf8_lossy(&output.stdout))
}

/// The newest version on npm.
pub async fn newest(client: &Client, harness: &Harness) -> Option<String> {
    let url = format!("https://registry.npmjs.org/{}/latest", harness.package);
    let answer: Value = client.get(url).timeout(Duration::from_secs(15)).send().await.ok()?.json().await.ok()?;
    answer["version"].as_str().map(Into::into)
}

/// The command that installs the harness, or updates it if it is there.
pub fn install_command(harness: &Harness) -> Result<Command, String> {
    let words = if find(harness.program).is_some() { harness.update } else { harness.install };
    let program = find(words[0]).ok_or_else(|| match words[0] {
        "npm" => "Node.js is needed first. Install it from https://nodejs.org, then try again.".to_string(),
        other => format!("Can't find {other} on this computer."),
    })?;
    let mut command = hidden(&program);
    command.args(&words[1..]).env("NO_COLOR", "1");
    Ok(command)
}

/// Opens the harness in a new terminal window, working in `project`. `private` is a folder for its settings.
pub fn open(harness: &Harness, link: &Link, project: &Path, private: &Path) -> Result<(), String> {
    let program = find(harness.program).ok_or_else(|| format!("{} isn't installed.", harness.name))?;
    if !project.is_dir() {
        return Err(format!("The folder {} doesn't exist.", project.display()));
    }
    std::fs::create_dir_all(private).map_err(|e| format!("Can't create {}: {e}", private.display()))?;
    let launch = (harness.launch)(link, private);
    for (name, content) in &launch.files {
        let path = private.join(name);
        let write = || -> std::io::Result<()> {
            std::fs::create_dir_all(path.parent().unwrap())?;
            std::fs::write(&path, content)
        };
        write().map_err(|e| format!("Can't write {}: {e}", path.display()))?;
    }
    let title: String = format!("{} - {}", harness.name, link.model);
    let mut command = terminal(&program, &launch.args, &title)?;
    for name in &launch.unset {
        command.env_remove(name);
    }
    command.env(KEY_ENV, &link.key).envs(launch.env).current_dir(project);
    command.spawn().map(drop).map_err(|e| format!("Can't open a terminal: {e}"))
}

/// A new console window that stays open when the program ends, so that its last words can be read.
#[cfg(windows)]
fn terminal(program: &Path, args: &[String], title: &str) -> Result<std::process::Command, String> {
    use std::os::windows::process::CommandExt;
    let mut command = std::process::Command::new("cmd.exe");
    command.raw_arg(command_line(program, args, title)?).creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    Ok(command)
}

#[cfg(not(windows))]
fn terminal(_: &Path, _: &[String], _: &str) -> Result<std::process::Command, String> {
    Err("Opening agents only works on Windows for now. Use the manual instead.".into())
}

/// Arguments for cmd.exe. `start` gives the window its own input and output; a child process would get ours.
/// `call` keeps the quotes of a program path that comes first.
#[cfg_attr(not(windows), allow(dead_code))]
fn command_line(program: &Path, args: &[String], title: &str) -> Result<String, String> {
    let title: String = title.chars().filter(|c| c.is_alphanumeric() || " .-_".contains(*c)).collect();
    let mut line = format!("/D /C start \"{title}\" cmd.exe /D /K call");
    for word in [&program.to_string_lossy().into_owned()].into_iter().chain(args) {
        if word.contains(['"', '%', '\r', '\n', '!', '^']) || word.ends_with('\\') {
            return Err(format!("This can't be passed to a terminal: {word}"));
        }
        line += &format!(" \"{word}\"");
    }
    Ok(line)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn link() -> Link {
        Link {
            url: "https://me--llama-qwen-server.us-east.modal.direct".into(),
            key: "wk-1.ws-2".into(),
            model: "qwen3.8-27b".into(),
            context: 131072,
            images: false,
        }
    }

    #[test]
    fn recipes_can_be_started_and_keep_the_key_out_of_files() {
        for harness in HARNESSES {
            let launch = (harness.launch)(&link(), Path::new("C:/private folder"));
            command_line(Path::new("C:/a b/x.cmd"), &launch.args, harness.name).unwrap();
            assert!(launch.args.iter().all(|a| !a.contains("ws-2")), "{}: the key is visible in the process list", harness.id);
            assert!(launch.files.iter().all(|(_, text)| !text.contains("ws-2")), "{}: the key is in a file", harness.id);
            let steps = (harness.manual)(&link());
            assert!(!steps.is_empty() && steps.iter().all(|s| !s.code.contains("ws-2") && !s.text.contains("ws-2")), "{}", harness.id);
        }
    }

    #[test]
    fn command_lines() {
        let line = command_line(Path::new(r"C:\a b\x.cmd"), &["--model".into(), "m 1".into()], "X & \"y\"").unwrap();
        assert_eq!(line, r#"/D /C start "X  y" cmd.exe /D /K call "C:\a b\x.cmd" "--model" "m 1""#);
        assert!(command_line(Path::new("x"), &["{\"a\": 1}".into()], "").is_err());
    }

    /// Shows a window for a moment: cargo test -- --ignored
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn terminals_are_real_and_get_everything() {
        let folder = tempfile::Builder::new().prefix("a & b (c) ").tempdir().unwrap();
        let program = folder.path().join("show.cmd");
        std::fs::write(&program, "@node \"%~dp0show.js\" %*\r\n@exit\r\n").unwrap();
        let script = "require('fs').writeFileSync(__dirname + '/out.json', JSON.stringify(\
            [process.stdout.isTTY, process.stdin.isTTY, process.env.MSERVER_TEST, process.cwd() === __dirname, process.argv.slice(2)]))";
        std::fs::write(folder.path().join("show.js"), script).unwrap();
        let args = ["--model".to_string(), r"C:\x & y\a.json".into()];
        terminal(&program, &args, "MServer test").unwrap().env("MSERVER_TEST", "a&b").current_dir(folder.path()).spawn().unwrap();
        let out = folder.path().join("out.json");
        for _ in 0..100 {
            std::thread::sleep(Duration::from_millis(100));
            if let Ok(text) = std::fs::read_to_string(&out) {
                assert_eq!(text, r#"[true,true,"a&b",true,["--model","C:\\x & y\\a.json"]]"#);
                std::thread::sleep(Duration::from_millis(500)); // until the window has closed
                return;
            }
        }
        panic!("the terminal didn't run the program");
    }

    #[test]
    fn versions() {
        assert_eq!(first_version("codex-cli 0.180.0\n").as_deref(), Some("0.180.0"));
        assert_eq!(first_version("2.1.358 (Claude Code)").as_deref(), Some("2.1.358"));
        assert_eq!(first_version("none"), None);
    }
}
