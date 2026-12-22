//! Intune app deployment: approve Android apps in Managed Google Play, assign apps
//! to groups, create security groups, put devices in them and check install status.
//! The everyday flow this serves: add an app from the Play Store, make a group,
//! assign the app to it as Required, add the phones, sync, and watch it install.

use crate::apps::{load_apps, pick, report_rows};
use crate::audit;
use crate::commands::{annotate_group, is_guid, s, Res};
use crate::graph::{self, seg};
use crate::session::{has_scope, missing_permission};
use crate::state::AppState;
use reqwest::Method;
use serde_json::{json, Value};
use tauri::{AppHandle, State};

const BETA: &str = "https://graph.microsoft.com/beta";
const PLAY: &str = "https://graph.microsoft.com/beta/deviceManagement/androidManagedStoreAccountEnterpriseSettings";
const APPS_WRITE: &str = "DeviceManagementApps.ReadWrite.All";
const CONFIG_WRITE: &str = "DeviceManagementConfiguration.ReadWrite.All";

/// A permission error becomes NEEDS_PERMISSION (the UI asks for it) only if the token
/// really lacks the permission; otherwise it's the admin's role, so say that.
async fn explain(state: &AppState, e: String, perm: &str) -> String {
    if !missing_permission(&e) {
        return e;
    }
    if !has_scope(state, perm).await {
        return format!("NEEDS_PERMISSION:{perm}");
    }
    format!("{e}. Your account needs the Intune Administrator role (or a custom Intune role that can manage apps).")
}

/// "com.example.app" from a package name or a Play Store link.
fn package_of(input: &str) -> Option<String> {
    let t = input.trim();
    let id = if t.contains("://") || t.contains("play.google.com") {
        t.split(['?', '&']).find_map(|p| p.strip_prefix("id="))?.to_string()
    } else {
        t.to_string()
    };
    let id = id.trim().trim_end_matches('/').to_string();
    let parts: Vec<&str> = id.split('.').collect();
    let ok = parts.len() >= 2
        && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
        && parts[0].chars().next().is_some_and(|c| c.is_ascii_alphabetic());
    ok.then_some(id)
}

/// Every Intune app (assigned or not), with its assignments.
#[tauri::command]
pub async fn all_intune_apps(state: State<'_, AppState>) -> Res<Vec<Value>> {
    load_apps(&state, false).await
}

/// Whether the tenant is connected to Managed Google Play.
#[tauri::command]
pub async fn managed_play_status(state: State<'_, AppState>) -> Res<Value> {
    let v = graph::get(&state, PLAY).await?;
    let bound = matches!(s(&v, "bindStatus").as_str(), "bound" | "boundAndValidated");
    Ok(json!({
        "bound": bound,
        "status": s(&v, "bindStatus"),
        "owner": s(&v, "ownerUserPrincipalName"),
        "lastSync": s(&v, "lastAppSyncDateTime"),
        "lastSyncStatus": s(&v, "lastAppSyncStatus"),
    }))
}

/// The Intune app for a Managed Google Play package, once it has synced.
async fn play_app(state: &AppState, package: &str) -> Res<Option<Value>> {
    let filtered = graph::get_all(
        state,
        &format!("{BETA}/deviceAppManagement/mobileApps?$filter={}&$top=999", urlencoding::encode("isof('microsoft.graph.androidManagedStoreApp')")),
        false,
        5000,
    )
    .await;
    let list = match filtered {
        Ok(l) => l,
        Err(_) => graph::get_all(state, &format!("{BETA}/deviceAppManagement/mobileApps?$top=999"), false, 5000).await?,
    };
    Ok(list
        .into_iter()
        .find(|a| {
            a["@odata.type"].as_str().unwrap_or("").contains("androidManagedStore")
                && [s(a, "packageId"), s(a, "appIdentifier")].iter().any(|p| p.eq_ignore_ascii_case(package))
        })
        .map(|a| json!({ "id": s(&a, "id"), "name": s(&a, "displayName"), "publisher": s(&a, "publisher"), "packageId": package })))
}

/// Looks for an approved Managed Google Play app by package name or Play Store link.
#[tauri::command]
pub async fn find_play_app(state: State<'_, AppState>, package: String) -> Res<Value> {
    let pkg = package_of(&package).ok_or("Enter a Play Store link or a package name like com.example.app")?;
    Ok(play_app(&state, &pkg).await?.unwrap_or(Value::Null))
}

/// Approves an app in Managed Google Play (accepting its permissions) and syncs the
/// approved apps into Intune. Returns the Intune app if it has already appeared.
#[tauri::command]
pub async fn managed_play_add(app: AppHandle, state: State<'_, AppState>, package: String) -> Res<Value> {
    let pkg = package_of(&package).ok_or("Enter a Play Store link (play.google.com/store/apps/details?id=…) or a package name like com.example.app")?;
    if let Some(existing) = play_app(&state, &pkg).await? {
        return Ok(json!({ "app": existing, "package": pkg, "already": true }));
    }
    let bind = graph::get(&state, PLAY).await.map_err(|e| format!("Couldn't check Managed Google Play: {e}"))?;
    if !matches!(s(&bind, "bindStatus").as_str(), "bound" | "boundAndValidated") {
        return Err("This tenant isn't connected to Managed Google Play. Connect it in the Intune admin center: Devices, Android, Android enrollment, Managed Google Play.".into());
    }
    let approve = |id: String| {
        let st: &AppState = &state;
        async move { graph::post(st, &format!("{PLAY}/approveApps"), &json!({ "packageIds": [id], "approveAllPermissions": true })).await }
    };
    // Intune's portal sends "app:<package>"; accept the bare name if that's refused.
    let r = match approve(format!("app:{pkg}")).await {
        Ok(v) => Ok(v),
        Err(e) if !missing_permission(&e) => approve(pkg.clone()).await.map_err(|_| e),
        Err(e) => Err(e),
    };
    let who = state.who().await;
    if let Err(e) = r {
        let e = explain(&state, e, CONFIG_WRITE).await;
        if !e.starts_with("NEEDS_PERMISSION") {
            audit::record(&app, &who, "Approve Managed Google Play app", &pkg, false, &e);
        }
        return Err(if e.to_lowercase().contains("not found") { format!("Google Play has no app called {pkg}. Check the package name.") } else { e });
    }
    let sync = graph::post(&state, &format!("{PLAY}/syncApps"), &json!({})).await;
    let note = match sync {
        Ok(_) => String::new(),
        Err(e) => format!("Approved, but starting the sync failed ({e}); Intune syncs approved apps on its own within a few hours."),
    };
    audit::record(&app, &who, "Approve Managed Google Play app", &pkg, true, "Approved with all permissions; synced to Intune");
    let found = play_app(&state, &pkg).await.ok().flatten();
    Ok(json!({ "app": found, "package": pkg, "already": false, "note": note }))
}

/// Assigns an app to a group (required, available or uninstall).
#[tauri::command]
pub async fn app_assign(app: AppHandle, state: State<'_, AppState>, app_id: String, app_name: String, group_id: String, group_name: String, intent: String) -> Res<String> {
    if !is_guid(&app_id) || !is_guid(&group_id) {
        return Err("Pick an app and a group".into());
    }
    if !["required", "available", "uninstall"].contains(&intent.as_str()) {
        return Err(format!("Unknown assignment type '{intent}'"));
    }
    let base = format!("{BETA}/deviceAppManagement/mobileApps/{}", seg(&app_id));
    let existing = graph::get_all(&state, &format!("{base}/assignments"), false, 500)
        .await
        // Never carry on without this list: /assign below replaces every assignment.
        .map_err(|e| format!("Couldn't read {app_name}'s current assignments, so nothing was changed: {e}"))?;
    if let Some(a) = existing.iter().find(|a| s(&a["target"], "groupId") == group_id && !a["target"]["@odata.type"].as_str().unwrap_or("").contains("exclusion")) {
        return if s(a, "intent") == intent {
            Ok(format!("{app_name} is already assigned to {group_name}"))
        } else {
            Err(format!("{app_name} is already assigned to {group_name} as {}. Remove that assignment first.", s(a, "intent")))
        };
    }
    let new = json!({
        "@odata.type": "#microsoft.graph.mobileAppAssignment",
        "intent": intent,
        "target": { "@odata.type": "#microsoft.graph.groupAssignmentTarget", "groupId": group_id },
    });
    let r = match graph::post(&state, &format!("{base}/assignments"), &new).await {
        Ok(_) => Ok(()),
        Err(e) if missing_permission(&e) => Err(e),
        // Some app types only take the full list through /assign.
        Err(_) => {
            let mut all: Vec<Value> = existing
                .iter()
                .map(|a| {
                    let mut x = json!({ "@odata.type": "#microsoft.graph.mobileAppAssignment", "intent": a["intent"], "target": a["target"] });
                    if !a["settings"].is_null() {
                        x["settings"] = a["settings"].clone();
                    }
                    x
                })
                .collect();
            all.push(new);
            graph::post(&state, &format!("{base}/assign"), &json!({ "mobileAppAssignments": all })).await.map(|_| ())
        }
    };
    let who = state.who().await;
    match r {
        Ok(()) => {
            audit::record(&app, &who, "Assign Intune app", &app_name, true, &format!("{intent} for {group_name}"));
            Ok(format!("{app_name} assigned to {group_name} as {intent}"))
        }
        Err(e) => {
            let e = explain(&state, e, APPS_WRITE).await;
            if !e.starts_with("NEEDS_PERMISSION") {
                audit::record(&app, &who, "Assign Intune app", &app_name, false, &format!("{group_name}: {e}"));
            }
            Err(e)
        }
    }
}

/// Removes one of an app's assignments.
#[tauri::command]
pub async fn app_unassign(app: AppHandle, state: State<'_, AppState>, app_id: String, app_name: String, assignment_id: String, group_name: String) -> Res<()> {
    let path = format!("{BETA}/deviceAppManagement/mobileApps/{}/assignments/{}", seg(&app_id), seg(&assignment_id));
    let r = graph::request(&state, Method::DELETE, &path, None, false).await.map(|_| ());
    let who = state.who().await;
    match r {
        Ok(()) => {
            audit::record(&app, &who, "Remove Intune app assignment", &app_name, true, &group_name);
            Ok(())
        }
        Err(e) => {
            let e = explain(&state, e, APPS_WRITE).await;
            if !e.starts_with("NEEDS_PERMISSION") {
                audit::record(&app, &who, "Remove Intune app assignment", &app_name, false, &format!("{group_name}: {e}"));
            }
            Err(e)
        }
    }
}

/// Columns of Intune's DeviceInstallStatusByApp report.
const STATUS_COLUMNS: [&str; 13] = [
    "DeviceId", "DeviceName", "UserPrincipalName", "UserName", "Platform", "AppVersion", "InstallState",
    "InstallStateDetail", "AppInstallState", "AppInstallStateDetails", "ErrorCode", "HexErrorCode", "LastModifiedDateTime",
];

/// Install status of one app on every device it's targeted at. (Microsoft removed the older
/// getDeviceInstallStatusReport action; this is its replacement.)
#[tauri::command]
pub async fn app_install_status(state: State<'_, AppState>, app_id: String) -> Res<Vec<Value>> {
    if !is_guid(&app_id) {
        return Err("Pick an app".into());
    }
    let url = format!("{BETA}/deviceManagement/reports/retrieveDeviceAppInstallationStatusReport");
    let filter = format!("(ApplicationId eq '{app_id}')");
    let mut out = Vec::new();
    let mut skip = 0;
    loop {
        let mut body = json!({ "select": STATUS_COLUMNS, "filter": filter, "skip": skip, "top": 500, "orderBy": [] });
        let v = match graph::post(&state, &url, &body).await {
            Ok(v) => v,
            Err(e) if missing_permission(&e) => return Err(e),
            // A column this report no longer has: take its default columns instead.
            Err(e) => {
                body["select"] = json!([]);
                graph::post(&state, &url, &body).await.map_err(|_| e)?
            }
        };
        let rows = report_rows(&v);
        let n = rows.len();
        out.extend(rows.iter().map(|r| {
            json!({
                "deviceId": pick(r, &["DeviceId"]),
                "device": pick(r, &["DeviceName"]),
                "user": pick(r, &["UserPrincipalName", "UserName"]),
                "platform": pick(r, &["Platform_loc", "Platform"]),
                "version": pick(r, &["AppVersion"]),
                "state": pick(r, &["InstallState_loc", "AppInstallState_loc", "InstallState", "AppInstallState"]),
                "detail": pick(r, &["InstallStateDetail_loc", "AppInstallStateDetails_loc", "InstallStateDetail", "AppInstallStateDetails"]),
                "error": pick(r, &["HexErrorCode", "ErrorCode"]),
                "updated": pick(r, &["LastModifiedDateTime"]),
            })
        }));
        if n < 500 || out.len() >= 10_000 {
            break;
        }
        skip += 500;
    }
    Ok(out)
}

/// A mail nickname from a group name: letters and digits only.
fn nickname(name: &str) -> String {
    let n: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').take(56).collect();
    if n.is_empty() { "group".into() } else { n }
}

/// Creates an assigned-membership security group (not mail-enabled).
#[tauri::command]
pub async fn create_security_group(app: AppHandle, state: State<'_, AppState>, name: String, description: Option<String>) -> Res<Value> {
    let name = name.trim().to_string();
    if name.is_empty() || name.len() > 256 {
        return Err("Give the group a name".into());
    }
    let f = urlencoding::encode(&format!("displayName eq '{}'", name.replace('\'', "''"))).into_owned();
    if let Ok(v) = graph::get(&state, &format!("/groups?$filter={f}&$select=id&$top=1")).await {
        if v["value"].as_array().is_some_and(|a| !a.is_empty()) {
            return Err(format!("A group called {name} already exists. Pick it under Use an existing group."));
        }
    }
    let mut body = json!({ "displayName": name, "mailEnabled": false, "mailNickname": nickname(&name), "securityEnabled": true });
    if let Some(d) = description.map(|d| d.trim().to_string()).filter(|d| !d.is_empty()) {
        body["description"] = json!(d);
    }
    let r = graph::post(&state, "/groups", &body).await;
    let who = state.who().await;
    audit::record(&app, &who, "Create security group", &name, r.is_ok(), &match &r { Ok(_) => "Assigned membership".into(), Err(e) => e.clone() });
    Ok(annotate_group(&r?))
}

/// Adds Intune devices (by Intune device ID) to a group, through their Entra device objects.
#[tauri::command]
pub async fn add_devices_to_group(app: AppHandle, state: State<'_, AppState>, group_id: String, device_ids: Vec<String>) -> Res<Vec<Value>> {
    let mut out = Vec::new();
    for id in device_ids {
        let r: Res<(String, String)> = async {
            let d = graph::get(&state, &format!("/deviceManagement/managedDevices/{}?$select=deviceName,azureADDeviceId", seg(&id))).await?;
            let name = s(&d, "deviceName");
            let aad = s(&d, "azureADDeviceId");
            if !is_guid(&aad) || aad.starts_with("00000000") {
                return Err(format!("{name} isn't registered in Entra ID yet, so it can't be added to groups. Wait for enrolment to finish."));
            }
            let f = urlencoding::encode(&format!("deviceId eq '{aad}'")).into_owned();
            let v = graph::get(&state, &format!("/devices?$filter={f}&$select=id")).await?;
            let oid = v["value"].get(0).map(|o| s(o, "id")).ok_or(format!("{name} wasn't found in Entra ID"))?;
            let msg = crate::groups::change_membership(&app, &state, &group_id, &oid, true).await?;
            Ok((name, msg))
        }
        .await;
        out.push(match r {
            Ok((name, msg)) => json!({ "id": id, "name": name, "ok": true, "message": msg }),
            Err(e) => json!({ "id": id, "ok": false, "message": e }),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_platforms() {
        use crate::apps::app_platform;
        for (t, p) in [
            ("androidManagedStoreApp", "android"),
            ("androidManagedStoreWebApp", "android"),
            ("iosiPadOSWebClip", "ios"),
            ("macOSPkgApp", "macos"),
            ("windowsWebApp", "windows"),
            ("winGetApp", "windows"),
            ("win32LobApp", "windows"),
            ("officeSuiteApp", "windows"),
            ("webApp", "web"),
            ("mobileApp", "other"),
        ] {
            assert_eq!(app_platform(&format!("#microsoft.graph.{t}")), p, "{t}");
        }
    }

    #[test]
    fn reads_package_names_and_play_links() {
        assert_eq!(package_of("com.microsoft.teams").as_deref(), Some("com.microsoft.teams"));
        assert_eq!(package_of("https://play.google.com/store/apps/details?id=com.whatsapp&hl=en_AU").as_deref(), Some("com.whatsapp"));
        assert_eq!(package_of("play.google.com/store/apps/details?hl=en&id=au.com.bank.app").as_deref(), Some("au.com.bank.app"));
        assert_eq!(package_of("Microsoft Teams"), None);
        assert_eq!(package_of("teams"), None);
        assert_eq!(package_of("https://example.com/app"), None);
        assert_eq!(nickname("Intune - Teams (Android)"), "Intune-TeamsAndroid");
    }
}
