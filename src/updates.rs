//! In-app updates from GitHub Releases (github.com/JSKable/tenant-toolkit).
//!
//! The release workflow publishes installers plus a signed `latest.json`; the
//! Tauri updater only installs a download whose signature matches the public
//! key in tauri.conf.json, so a tampered file is rejected.

use crate::commands::Res;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::UpdaterExt;

pub const RELEASES_URL: &str = "https://github.com/JSKable/tenant-toolkit/releases";

/// Asks GitHub whether a newer version has been released.
#[tauri::command]
pub async fn check_update(app: AppHandle) -> Res<Value> {
    let current = app.package_info().version.to_string();
    let updater = app.updater().map_err(|e| e.to_string())?;
    match updater.check().await {
        Ok(Some(u)) => Ok(json!({
            "current": current,
            "available": true,
            "version": u.version,
            "notes": u.body,
            "date": u.date.map(|d| d.to_string()),
            "releasesUrl": RELEASES_URL,
        })),
        Ok(None) => Ok(json!({ "current": current, "available": false, "releasesUrl": RELEASES_URL })),
        Err(e) => {
            let msg = e.to_string();
            // No release published yet, or offline: not worth alarming anyone about.
            let quiet = msg.contains("404") || msg.to_lowercase().contains("could not fetch") || msg.to_lowercase().contains("error sending request");
            Ok(json!({ "current": current, "available": false, "error": msg, "quiet": quiet, "releasesUrl": RELEASES_URL }))
        }
    }
}

/// Downloads the new version, checks its signature and installs it. On
/// Windows the installer takes over and restarts the app; elsewhere the app
/// restarts itself afterwards.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Res<()> {
    let updater = app.updater().map_err(|e| e.to_string())?;
    let update = updater.check().await.map_err(|e| e.to_string())?.ok_or("You're already on the latest version")?;
    let mut downloaded: u64 = 0;
    let progress = app.clone();
    update
        .download_and_install(
            move |chunk, total| {
                downloaded += chunk as u64;
                let _ = progress.emit("update-progress", json!({ "done": downloaded, "total": total }));
            },
            || {},
        )
        .await
        .map_err(|e| format!("The update couldn't be installed: {e}"))?;
    app.restart();
}
