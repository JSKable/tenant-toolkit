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

const BUILDING: &str = "The newest version is still being built. Try again in a few minutes.";

/// The file that lists updates is added to a release last, so without it the release isn't ready.
fn still_building(error: &str) -> bool {
    let e = error.to_lowercase();
    e.contains("404") || e.contains("could not fetch") || e.contains("fallback platforms")
}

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
            let building = still_building(&msg);
            let offline = msg.to_lowercase().contains("error sending request");
            Ok(json!({ "current": current, "available": false, "error": if building { BUILDING.to_string() } else { msg }, "building": building, "quiet": offline, "releasesUrl": RELEASES_URL }))
        }
    }
}

/// Downloads the new version, checks its signature and installs it. On
/// Windows the installer takes over and restarts the app; elsewhere the app
/// restarts itself afterwards.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Res<()> {
    let updater = app.updater().map_err(|e| e.to_string())?;
    let update = updater.check().await.map_err(|e| if still_building(&e.to_string()) { BUILDING.to_string() } else { e.to_string() })?.ok_or("You're already on the latest version")?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unfinished_release_is_explained() {
        assert!(still_building("None of the fallback platforms `[\"windows-x86_64-nsis\", \"windows-x86_64\"]` were found in the response `platforms` object"));
        assert!(still_building("Could not fetch a valid release JSON from the remote"));
        assert!(!still_building("error sending request for url"));
        assert!(!still_building("The signature verification failed"));
    }
}
