//! MServer: run Hugging Face GGUF models with llama.cpp on Modal.
//!
//! This file is the bridge to the UI: every `#[tauri::command]` is a function the frontend calls
//! (see src/lib/api.js). The work happens in the other modules.

mod chat;
mod config;
mod gguf;
mod harness;
mod hf;
mod llama;
mod modal;
mod script;
mod store;

use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use reqwest::Client;
use serde::Serialize;
use serde_json::{Value, json};
use tauri::async_runtime::JoinHandle;
use tauri::ipc::Channel;
use tauri::{Manager, RunEvent, State};

use config::{Config, Fit, Memory, Problem};
use gguf::GgufInfo;
use store::{Server, Store};

type Result<T> = std::result::Result<T, String>;

struct App {
    store: Mutex<Store>,
    client: Client,
    /// Process IDs of the running `modal deploy` and `modal app logs`.
    deploy: Mutex<Option<u32>>,
    logs: Mutex<Option<u32>>,
    /// Process ID of the running installation of an agent.
    install: Mutex<Option<u32>>,
    chat: Mutex<Option<JoinHandle<()>>>,
}

impl App {
    /// The Modal profile in use, by name.
    fn profile(&self) -> String {
        self.store.lock().unwrap().state.profile.clone()
    }

    fn update(&self, change: impl FnOnce(&mut store::State)) -> Result<()> {
        let mut store = self.store.lock().unwrap();
        change(&mut store.state);
        store.save()
    }
}

fn hf_token() -> Option<String> {
    store::secret(store::HF_TOKEN).or_else(modal::system_hf_token)
}

/// The proxy token for a server, which only ever goes to Modal.
fn proxy_token(app: &App, url: &str) -> Option<String> {
    let url = reqwest::Url::parse(url).ok()?;
    let host = url.host_str()?;
    if url.scheme() != "https" || !(host.ends_with(".modal.direct") || host.ends_with(".modal.run")) {
        return None;
    }
    let deployed_with = {
        let store = app.store.lock().unwrap();
        store.state.servers.iter().find(|s| s.url == url.as_str().trim_end_matches('/')).map(|s| s.profile.clone())
    };
    store::secret(&store::proxy_token(&deployed_with.unwrap_or_else(|| app.profile())))
}

#[tauri::command]
fn load(app: State<App>) -> Value {
    let state = app.store.lock().unwrap().state.clone();
    json!({
        "config": state.config,
        "servers": state.servers,
        "project": state.project,
        "defaults": Config::default(),
        "gpus": config::GPUS,
        "regions": config::REGIONS,
        "cache_types": config::CACHE_TYPES.map(|(name, _)| name),
    })
}

#[tauri::command]
fn save_config(app: State<App>, config: Config) -> Result<()> {
    app.update(|s| s.config = config)
}

#[derive(Serialize)]
struct Plan {
    command: Vec<String>,
    memory: Memory,
    gpus: Vec<Fit>,
    problems: Vec<Problem>,
}

/// Everything that follows from the settings, for the UI to show while they change.
#[tauri::command]
fn plan(config: Config, info: Option<GgufInfo>) -> Plan {
    Plan {
        command: config.llama_args(),
        memory: config::estimate_memory(&config, info.as_ref()),
        gpus: config::compare_gpus(&config, info.as_ref()),
        problems: config.problems(info.as_ref()),
    }
}

#[tauri::command]
async fn render_script(app: State<'_, App>, config: Config) -> Result<String> {
    script::render(&config, &llama::newest(&app.client, &config.gpu).await?)
}

#[tauri::command]
fn slug(repo: &str) -> String {
    config::slug(repo)
}

#[tauri::command]
async fn hf_search(app: State<'_, App>, text: String, sort: String) -> Result<Vec<hf::Model>> {
    hf::search(&app.client, hf_token().as_deref(), text.trim(), &sort).await
}

#[tauri::command]
async fn hf_repo(app: State<'_, App>, id: String) -> Result<hf::Repo> {
    hf::repo(&app.client, hf_token().as_deref(), &id).await
}

#[tauri::command]
async fn hf_header(app: State<'_, App>, repo: String, file: String) -> Result<GgufInfo> {
    hf::header(&app.client, hf_token().as_deref(), &repo, &file).await
}

/// The Modal account and which tokens are set. Never the tokens themselves.
#[tauri::command]
async fn account(app: State<'_, App>) -> Result<Value> {
    let status = modal::status().await;
    let mut profile = app.profile();
    if !status.profiles.iter().any(|p| p.name == profile) {
        let active = status.profiles.iter().find(|p| p.active).or(status.profiles.first());
        profile = active.map(|p| p.name.clone()).unwrap_or_default();
        app.update(|s| s.profile = profile.clone())?;
    }
    Ok(json!({
        "version": status.version,
        "profiles": status.profiles.iter().map(|p| &p.name).collect::<Vec<_>>(),
        "profile": profile,
        "proxy_token": store::secret(&store::proxy_token(&profile)).is_some(),
        "hf_token": if store::secret(store::HF_TOKEN).is_some() { "saved" }
                    else if modal::system_hf_token().is_some() { "system" } else { "none" },
    }))
}

#[tauri::command]
fn set_profile(app: State<App>, profile: String) -> Result<()> {
    app.update(|s| s.profile = profile)
}

/// Opens Modal's sign-in page in the browser and waits for it.
#[tauri::command]
async fn sign_in() -> Result<()> {
    let mut child = modal::start(&mut modal::command("", &["token", "new"]))?;
    let mut lines = modal::lines(&mut child);
    let pid = child.id();
    let wait = async {
        while lines.recv().await.is_some() {}
        child.wait().await
    };
    match tokio::time::timeout(std::time::Duration::from_secs(300), wait).await {
        Ok(Ok(status)) if status.success() => Ok(()),
        Ok(_) => Err("Modal sign-in didn't finish. Try again.".into()),
        Err(_) => {
            pid.map(modal::kill_tree);
            Err("Modal sign-in timed out. Try again.".into())
        }
    }
}

#[tauri::command]
fn set_hf_token(token: String) -> Result<()> {
    store::set_secret(store::HF_TOKEN, token.trim())
}

/// `token` is "wk-….ws-…", or "" to forget it.
#[tauri::command]
fn set_proxy_token(app: State<App>, token: String) -> Result<()> {
    let token = token.trim().trim_start_matches("Bearer ").trim();
    let valid = token.split_once('.').is_some_and(|(id, secret)| id.starts_with("wk-") && secret.starts_with("ws-"));
    if !token.is_empty() && !valid {
        return Err("A proxy token looks like wk-….ws-…: the key, a dot, then the secret.".into());
    }
    store::set_secret(&store::proxy_token(&app.profile()), token)
}

#[tauri::command]
async fn create_proxy_token(app: State<'_, App>) -> Result<()> {
    let profile = app.profile();
    let text = modal::output(&profile, &["workspace", "proxy-tokens", "create", "--name", "mserver", "--json"]).await?;
    let token: Value = serde_json::from_str(&text).map_err(|_| "Modal sent a token this app can't read.")?;
    match (token["Modal-Key"].as_str(), token["Modal-Secret"].as_str()) {
        (Some(id), Some(secret)) => {
            store::set_secret(&store::proxy_token(&profile), &format!("{id}.{secret}"))?;
            modal::allow_proxy_token(&profile, id).await
        }
        _ => Err("Modal sent a token this app can't read.".into()),
    }
}

/// Deploys the settings, sending Modal's output line by line. Returns the server.
#[tauri::command]
async fn deploy(app: State<'_, App>, config: Config, lines: Channel<String>) -> Result<Server> {
    if let Some(problem) = config.problems(None).into_iter().find(|p| p.error) {
        return Err(problem.message);
    }
    let release = llama::newest(&app.client, &config.gpu).await?;
    let folder = tempfile::Builder::new().prefix("mserver-").tempdir().map_err(|e| e.to_string())?;
    std::fs::write(folder.path().join(script::FILE_NAME), script::render(&config, &release)?).map_err(|e| e.to_string())?;

    let profile = app.profile();
    let mut command = modal::command(&profile, &["deploy", script::FILE_NAME]);
    command.current_dir(folder.path());
    if let Some(token) = hf_token() {
        command.env("HF_TOKEN", token);
    }
    let mut child = {
        let mut running = app.deploy.lock().unwrap();
        if running.is_some() {
            return Err("Another deploy is still running.".into());
        }
        let child = modal::start(&mut command)?;
        *running = child.id();
        child
    };
    let mut received = modal::lines(&mut child);
    let mut output = String::new();
    while let Some(line) = received.recv().await {
        output.push_str(&line);
        output.push('\n');
        let _ = lines.send(line);
    }
    let status = child.wait().await;
    let cancelled = app.deploy.lock().unwrap().take().is_none();
    if cancelled {
        return Err("Cancelled.".into());
    }
    if !status.is_ok_and(|s| s.success()) {
        return Err(modal::deploy_error(&output));
    }
    let (url, dashboard) = modal::deployed_urls(&output);
    let server = Server {
        name: config.app_name.clone(),
        url: url.ok_or("Modal finished, but its output has no server URL. Check the Modal dashboard.")?,
        dashboard: dashboard.unwrap_or_default(),
        profile,
        external: false,
        public: config.public,
        alias: config.alias.clone(),
        deployed_at: SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()),
        llama: release,
        config: Some(config),
    };
    app.update(|s| {
        s.servers.retain(|other| other.external || other.name != server.name || other.profile != server.profile);
        s.servers.insert(0, server.clone());
    })?;
    Ok(server)
}

#[tauri::command]
fn cancel_deploy(app: State<App>) {
    let pid = app.deploy.lock().unwrap().take();
    pid.map(modal::kill_tree);
}

#[tauri::command]
fn servers(app: State<App>) -> Vec<Server> {
    app.store.lock().unwrap().state.servers.clone()
}

/// Apps on Modal. Unlike a health check, this doesn't wake sleeping servers.
#[tauri::command]
async fn apps(app: State<'_, App>) -> Result<Vec<modal::App>> {
    modal::apps(&app.profile()).await
}

#[tauri::command]
async fn stop_server(app: State<'_, App>, name: String) -> Result<()> {
    let profile = app.profile();
    modal::output(&profile, &["app", "stop", "--yes", &name]).await?;
    app.update(|s| s.servers.retain(|other| other.external || other.name != name || other.profile != profile))
}

#[tauri::command]
fn add_server(app: State<App>, name: String, url: String) -> Result<Server> {
    let parsed = reqwest::Url::parse(url.trim()).ok().filter(|u| matches!(u.scheme(), "http" | "https") && u.has_host());
    let url = parsed.ok_or("Use a full URL, such as http://127.0.0.1:8080.")?;
    let url = url.as_str().trim_end_matches('/').trim_end_matches("/v1").to_string();
    let name = if name.trim().is_empty() { url.split("://").last().unwrap_or(&url).to_string() } else { name.trim().to_string() };
    let server = Server {
        name,
        url,
        dashboard: String::new(),
        profile: app.profile(),
        external: true,
        public: true,
        alias: String::new(),
        deployed_at: 0,
        llama: String::new(),
        config: None,
    };
    app.update(|s| {
        s.servers.retain(|other| other.url != server.url);
        s.servers.insert(0, server.clone());
    })?;
    Ok(server)
}

/// Removes it from the list only.
#[tauri::command]
fn forget_server(app: State<App>, url: String) -> Result<()> {
    app.update(|s| s.servers.retain(|other| other.url != url))
}

/// Follows a server's log until `stop_logs` or the next call.
#[tauri::command]
async fn follow_logs(app: State<'_, App>, name: String, lines: Channel<String>) -> Result<()> {
    stop_logs(app.clone());
    // Recent lines first; --follow alone only shows new ones.
    if let Ok(recent) = modal::output(&app.profile(), &["app", "logs", &name, "--tail", "200"]).await {
        for line in recent.lines() {
            let _ = lines.send(line.to_string());
        }
    }
    let mut child = modal::start(&mut modal::command(&app.profile(), &["app", "logs", &name, "--follow"]))?;
    let pid = child.id();
    let previous = std::mem::replace(&mut *app.logs.lock().unwrap(), pid);
    previous.map(modal::kill_tree);
    let mut received = modal::lines(&mut child);
    while let Some(line) = received.recv().await {
        let _ = lines.send(line);
    }
    let _ = child.wait().await;
    let mut current = app.logs.lock().unwrap();
    if *current == pid {
        *current = None;
    }
    Ok(())
}

#[tauri::command]
fn stop_logs(app: State<App>) {
    let pid = app.logs.lock().unwrap().take();
    pid.map(modal::kill_tree);
}

#[tauri::command]
async fn health(app: State<'_, App>, url: String) -> Result<chat::Health> {
    let token = proxy_token(&app, &url);
    chat::health(&app.client, &url, token.as_deref()).await
}

/// Sends a chat request. The answer arrives through `events`; a new request replaces the running one.
#[tauri::command]
fn send_chat(app: State<App>, url: String, body: Value, events: Channel<chat::Event>) {
    stop_chat(app.clone());
    let token = proxy_token(&app, &url);
    let client = app.client.clone();
    let task = tauri::async_runtime::spawn(async move {
        chat::stream(&client, &url, token.as_deref(), &body, &events).await;
    });
    *app.chat.lock().unwrap() = Some(task);
}

#[tauri::command]
fn stop_chat(app: State<App>) {
    if let Some(task) = app.chat.lock().unwrap().take() {
        task.abort(); // dropping the request closes the connection, which stops llama.cpp
    }
}

/// The server as a harness needs to know it.
async fn link(app: &App, url: &str) -> Result<harness::Link> {
    let server = app.store.lock().unwrap().state.servers.iter().find(|s| s.url == url).cloned();
    let server = server.ok_or("This server is no longer in the list.")?;
    let key = proxy_token(app, url).filter(|_| !server.public);
    let mut link = harness::Link {
        url: server.url,
        key: key.clone().unwrap_or_else(|| "none".into()),
        model: if server.alias.is_empty() { "default".into() } else { server.alias },
        context: 32768,
        images: false,
    };
    match server.config {
        Some(config) => {
            link.context = config.ctx;
            link.images = config.mmproj != "none" && config.mmproj_size > 0;
        }
        // A server added by URL. If it is llama.cpp, it can tell.
        None => {
            if let Some(props) = chat::props(&app.client, url, key.as_deref()).await {
                link.context = props["default_generation_settings"]["n_ctx"].as_u64().map_or(link.context, |n| n as u32);
                link.images = props["modalities"]["vision"] == true;
                // Claude Code takes "default" for one of its own models.
                if let (true, Some(name)) = (link.model == "default", props["model_alias"].as_str().filter(|n| !n.is_empty())) {
                    link.model = name.into();
                }
            }
        }
    }
    Ok(link)
}

/// The coding agents MServer can install and open.
#[tauri::command]
async fn harnesses() -> Vec<harness::Installed> {
    harness::list().await
}

#[tauri::command]
async fn newest_harness(app: State<'_, App>, id: String) -> Result<Option<String>> {
    Ok(harness::newest(&app.client, harness::get(&id)?).await)
}

/// Installs an agent, or updates it if it is there, sending the output line by line.
#[tauri::command]
async fn install_harness(app: State<'_, App>, id: String, lines: Channel<String>) -> Result<()> {
    let harness = harness::get(&id)?;
    let mut command = harness::install_command(harness)?;
    let mut child = {
        let mut running = app.install.lock().unwrap();
        if running.is_some() {
            return Err("Another installation is still running.".into());
        }
        let child = command.spawn().map_err(|e| format!("Can't start the installation: {e}"))?;
        *running = child.id();
        child
    };
    let mut received = modal::lines(&mut child);
    while let Some(line) = received.recv().await {
        let _ = lines.send(line);
    }
    let status = child.wait().await;
    if app.install.lock().unwrap().take().is_none() {
        return Err("Cancelled.".into());
    }
    if status.is_ok_and(|s| s.success()) {
        Ok(())
    } else {
        Err(format!("{} couldn't be installed. The log says why.", harness.name))
    }
}

#[tauri::command]
fn cancel_install(app: State<App>) {
    let pid = app.install.lock().unwrap().take();
    pid.map(modal::kill_tree);
}

/// How to connect an agent to a server by hand.
#[tauri::command]
async fn harness_manual(app: State<'_, App>, id: String, url: String) -> Result<Vec<harness::Step>> {
    let harness = harness::get(&id)?;
    Ok((harness.manual)(&link(&app, &url).await?))
}

/// Opens an agent in a terminal, with this server as its model. The server has to be awake.
#[tauri::command]
async fn open_harness(app: State<'_, App>, handle: tauri::AppHandle, id: String, url: String, project: String) -> Result<()> {
    let harness = harness::get(&id)?;
    let link = link(&app, &url).await?;
    let private = handle.path().app_data_dir().map_err(|e| e.to_string())?.join("agents").join(harness.id);
    harness::open(harness, &link, std::path::Path::new(&project), &private)?;
    app.update(|s| s.project = project)
}

/// Lets the user choose a folder. None if they cancel.
#[tauri::command]
async fn pick_project(app: State<'_, App>, handle: tauri::AppHandle) -> Result<Option<String>> {
    use tauri_plugin_dialog::DialogExt;
    let start = app.store.lock().unwrap().state.project.clone();
    let (sender, receiver) = tokio::sync::oneshot::channel();
    let mut dialog = handle.dialog().file().set_title("Choose the project folder");
    if !start.is_empty() {
        dialog = dialog.set_directory(start);
    }
    dialog.pick_folder(move |folder| {
        let _ = sender.send(folder);
    });
    let Some(folder) = receiver.await.ok().flatten() else { return Ok(None) };
    let folder = folder.into_path().map_err(|e| e.to_string())?.to_string_lossy().into_owned();
    app.update(|s| s.project = folder.clone())?;
    Ok(Some(folder))
}

/// The key other programs need for a server, for the user to copy. None if it needs none.
#[tauri::command]
fn server_key(app: State<App>, url: String) -> Option<String> {
    let public = app.store.lock().unwrap().state.servers.iter().any(|s| s.url == url && s.public);
    if public { None } else { proxy_token(&app, &url) }
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|handle| {
            let client = Client::builder()
                .user_agent("mserver")
                .connect_timeout(std::time::Duration::from_secs(15))
                .build()?;
            handle.manage(App {
                store: Mutex::new(Store::open(handle.path().app_data_dir()?)),
                client,
                deploy: Mutex::default(),
                logs: Mutex::default(),
                install: Mutex::default(),
                chat: Mutex::default(),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            load, save_config, plan, render_script, slug, hf_search, hf_repo, hf_header, account, set_profile, sign_in,
            set_hf_token, set_proxy_token, create_proxy_token, deploy, cancel_deploy,  servers, apps, stop_server,
            add_server, forget_server, follow_logs, stop_logs, health, send_chat, stop_chat, harnesses,
            newest_harness, install_harness, cancel_install, harness_manual, open_harness, pick_project, server_key
        ])
        .build(tauri::generate_context!())
        .expect("the window could not be created")
        .run(|handle, event| {
            if let RunEvent::Exit = event {
                let app = handle.state::<App>();
                cancel_deploy(app.clone());
                stop_logs(app.clone());
                cancel_install(app);
            }
        });
}
