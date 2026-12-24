//! What the app remembers. Tokens go to the system's credential store, everything else to a JSON file.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::config::Config;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Server {
    pub name: String,
    pub url: String,
    pub dashboard: String,
    /// Modal profile it was deployed with.
    pub profile: String,
    /// Added by URL instead of deployed here.
    pub external: bool,
    pub public: bool,
    pub alias: String,
    /// Seconds since 1970.
    pub deployed_at: u64,
    /// Its llama.cpp release.
    #[serde(default)]
    pub llama: String,
    pub config: Option<Config>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct State {
    pub config: Config,
    pub servers: Vec<Server>,
    /// Modal profile to use; "" = the CLI's active one.
    pub profile: String,
    /// The project folder agents were last opened in.
    pub project: String,
}

pub struct Store {
    path: PathBuf,
    pub state: State,
}

impl Store {
    pub fn open(folder: PathBuf) -> Store {
        let path = folder.join("state.json");
        let state = match std::fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|_| {
                // Keep the unreadable file: the next save would overwrite it.
                let _ = std::fs::rename(&path, path.with_extension("broken.json"));
                State::default()
            }),
            Err(_) => State::default(),
        };
        Store { path, state }
    }

    pub fn save(&self) -> Result<(), String> {
        let write = || -> std::io::Result<()> {
            std::fs::create_dir_all(self.path.parent().unwrap())?;
            let temporary = self.path.with_extension("tmp");
            std::fs::write(&temporary, serde_json::to_vec_pretty(&self.state)?)?;
            std::fs::rename(temporary, &self.path)
        };
        write().map_err(|e| format!("Can't save settings: {e}"))
    }
}

const SERVICE: &str = "MServer";
pub const HF_TOKEN: &str = "hugging-face";

/// The credential name of a Modal profile's proxy token.
pub fn proxy_token(profile: &str) -> String {
    format!("modal-proxy:{profile}")
}

pub fn secret(name: &str) -> Option<String> {
    keyring::Entry::new(SERVICE, name).ok()?.get_password().ok()
}

/// "" deletes it.
pub fn set_secret(name: &str, value: &str) -> Result<(), String> {
    let entry = keyring::Entry::new(SERVICE, name).map_err(|e| e.to_string())?;
    let result = if value.is_empty() { entry.delete_credential() } else { entry.set_password(value) };
    match result {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(format!("Can't use the system's credential store: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_survives_a_restart_and_a_broken_file() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(dir.path().into());
        store.state.config.repo = "a/b".into();
        store.save().unwrap();
        assert_eq!(Store::open(dir.path().into()).state.config.repo, "a/b");

        // A file from another version: missing fields get defaults.
        std::fs::write(dir.path().join("state.json"), r#"{"config": {"repo": "c/d"}}"#).unwrap();
        let state = Store::open(dir.path().into()).state;
        assert_eq!((state.config.repo.as_str(), state.config.gpus), ("c/d", 1));

        std::fs::write(dir.path().join("state.json"), "{").unwrap();
        assert_eq!(Store::open(dir.path().into()).state.config.repo, "");
        assert!(dir.path().join("state.broken.json").exists());
    }
}
