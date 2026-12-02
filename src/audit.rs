//! Local, append-only record of every change the app makes (JSON lines).
//! Passwords and tokens are never written.

use crate::state::SessionInfo;
use serde_json::{json, Value};
use std::io::Write;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

pub fn path(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_data_dir().ok().map(|d| d.join("audit.log"))
}

pub fn record(app: &AppHandle, who: &SessionInfo, action: &str, target: &str, ok: bool, detail: &str) {
    let line = json!({
        "time": chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        "tenant": who.tenant_name,
        "tenantId": who.tenant_id,
        "actor": who.user_principal_name,
        "action": action,
        "target": target,
        "outcome": if ok { "success" } else { "failed" },
        "detail": detail,
    });
    let Some(p) = path(app) else { return };
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
        let _ = writeln!(f, "{line}");
    }
}

/// Most recent entries first.
pub fn read(app: &AppHandle, limit: usize) -> Vec<Value> {
    let Some(p) = path(app) else { return vec![] };
    let Ok(text) = std::fs::read_to_string(p) else { return vec![] };
    text.lines()
        .rev()
        .filter_map(|l| serde_json::from_str(l).ok())
        .take(limit)
        .collect()
}
