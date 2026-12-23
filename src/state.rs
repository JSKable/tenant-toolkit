use crate::auth::{AuthConfig, Tokens};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use tokio::sync::oneshot;

#[derive(Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SessionInfo {
    pub profile_id: String,
    pub display_name: String,
    pub user_principal_name: String,
    pub tenant_id: String,
    pub tenant_name: String,
    pub default_domain: String,
}

#[derive(Clone)]
pub struct Session {
    pub cfg: AuthConfig,
    pub tokens: Tokens,
    pub info: SessionInfo,
    /// Persist refresh tokens to the OS secret store.
    pub remember: bool,
    /// Exchange Online admin token, acquired on first use.
    pub exo: Option<Tokens>,
    /// SharePoint admin token (host, token), acquired on first use and kept for this run only.
    pub spo: Option<(String, Tokens)>,
    /// Defender for Endpoint API token, acquired on first use and kept for this run only.
    pub mde: Option<Tokens>,
    /// Azure Resource Manager token, acquired on first use and kept for this run only.
    pub arm: Option<Tokens>,
}

#[derive(Default)]
pub struct AppState {
    /// The tenant currently shown in the UI.
    pub session: tokio::sync::Mutex<Option<Session>>,
    /// Other signed-in tenants, kept warm for instant switching.
    /// Lock order: always `session` before `parked`.
    pub parked: tokio::sync::Mutex<HashMap<String, Session>>,
    pub cancel_login: std::sync::Mutex<Option<oneshot::Sender<()>>>,
    pub http: reqwest::Client,
    /// Set on private copies used for background work: never open a browser to sign in.
    pub quiet: bool,
    /// Serialises reads and writes of the Exchange follow-up queue file.
    pub queue: tokio::sync::Mutex<()>,
    /// Wakes the Exchange follow-up worker early.
    pub queue_kick: tokio::sync::Notify,
}

impl AppState {
    pub async fn who(&self) -> SessionInfo {
        self.session.lock().await.as_ref().map(|s| s.info.clone()).unwrap_or_default()
    }
}

/// A saved account + tenant. Contains no secrets.
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Profile {
    pub id: String,
    pub account: String,
    pub display_name: String,
    pub tenant_id: String,
    pub tenant_name: String,
    /// Empty = default client.
    pub client_id: String,
    pub remember: bool,
    pub last_used: String,
}

/// Non-secret preferences remembered between launches. Tokens are never written here.
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub last_account: String,
    pub tenant: String,
    pub client_id: String,
    pub theme: String,
    pub invite_redirect_url: String,
    pub profiles: Vec<Profile>,
    pub last_profile: String,
    /// No longer used (updates come from GitHub); kept so older settings files still load cleanly.
    pub update_folder: String,
    /// Your company's name on client reports ("Prepared by").
    pub brand_name: String,
    /// Tighter rows in lists and tables.
    pub compact: bool,
}

pub fn settings_path(dir: PathBuf) -> PathBuf {
    dir.join("settings.json")
}

pub fn load_settings(dir: Option<PathBuf>) -> Settings {
    dir.map(settings_path)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_settings(dir: Option<PathBuf>, s: &Settings) -> Result<(), String> {
    let dir = dir.ok_or("No config directory available")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let json = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
    std::fs::write(settings_path(dir), json).map_err(|e| e.to_string())
}
