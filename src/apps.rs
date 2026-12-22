//! Apps for a single user or device:
//! - Enterprise apps (single sign-on access): list, assign, remove a user's access.
//! - Intune apps: install status on a device, installed software inventory, and
//!   the groups each Intune app is assigned to (adding a user or device to one of
//!   those groups is how you get an app onto it).

use crate::audit;
use crate::commands::{is_guid, s, Res};
use crate::graph::{self, seg};
use crate::state::AppState;
use reqwest::Method;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use tauri::{AppHandle, State};

const BETA: &str = "https://graph.microsoft.com/beta";
const DEFAULT_ROLE: &str = "00000000-0000-0000-0000-000000000000";

fn hint(e: String) -> String {
    let l = e.to_lowercase();
    if l.contains("forbidden") || l.contains("authoriz") || l.contains("denied") || l.contains("privilege") {
        format!("{e} Managing app access needs a role such as Application Administrator or Cloud Application Administrator.")
    } else {
        e
    }
}

/// Roles a user can be given on an enterprise app; the built-in "Default access"
/// is offered when the app defines none.
fn user_roles(sp: &Value) -> Vec<Value> {
    let mut roles: Vec<Value> = sp["appRoles"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|r| r["isEnabled"] != false && r["allowedMemberTypes"].as_array().map(|t| t.iter().any(|x| x == "User")).unwrap_or(false))
                .map(|r| json!({ "id": s(r, "id"), "name": s(r, "displayName"), "description": s(r, "description") }))
                .collect()
        })
        .unwrap_or_default();
    if roles.is_empty() {
        roles.push(json!({ "id": DEFAULT_ROLE, "name": "Default access", "description": "" }));
    }
    roles
}

/// The user's direct enterprise app assignments (group-based ones aren't listed by Graph here).
#[tauri::command]
pub async fn user_app_assignments(state: State<'_, AppState>, id: String) -> Res<Vec<Value>> {
    let st: &AppState = &state;
    let list = graph::get_all(st, &format!("/users/{}/appRoleAssignments?$top=999", seg(&id)), false, 1000).await.map_err(hint)?;
    // Look up role names for each app.
    let apps: HashSet<String> = list.iter().map(|a| s(a, "resourceId")).collect();
    let mut role_names: HashMap<String, String> = HashMap::new();
    for app_id in apps {
        if let Ok(sp) = graph::get(st, &format!("/servicePrincipals/{}?$select=appRoles", seg(&app_id))).await {
            for r in sp["appRoles"].as_array().cloned().unwrap_or_default() {
                role_names.insert(s(&r, "id"), s(&r, "displayName"));
            }
        }
    }
    let mut out: Vec<Value> = list
        .iter()
        .map(|a| {
            let rid = s(a, "appRoleId");
            json!({
                "id": s(a, "id"),
                "appId": s(a, "resourceId"),
                "app": s(a, "resourceDisplayName"),
                "role": if rid == DEFAULT_ROLE { "Default access".to_string() } else { role_names.get(&rid).cloned().unwrap_or_default() },
                "created": a["createdDateTime"],
            })
        })
        .collect();
    out.sort_by_key(|a| a["app"].as_str().unwrap_or("").to_lowercase());
    Ok(out)
}

/// Enterprise apps whose name matches, with the roles a user can be given.
#[tauri::command]
pub async fn search_enterprise_apps(state: State<'_, AppState>, query: String) -> Res<Vec<Value>> {
    let q = query.trim().replace('"', "");
    if q.is_empty() {
        return Ok(vec![]);
    }
    let search = urlencoding::encode(&format!("\"displayName:{q}\"")).into_owned();
    let filter = urlencoding::encode("tags/any(t:t eq 'WindowsAzureActiveDirectoryIntegratedApp')").into_owned();
    let v = graph::get_eventual(
        &state,
        &format!("/servicePrincipals?$search={search}&$filter={filter}&$select=id,displayName,appId,appRoles,appRoleAssignmentRequired,homepage&$top=25&$count=true"),
    )
    .await
    .map_err(hint)?;
    Ok(v["value"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|sp| json!({
            "id": s(sp, "id"),
            "displayName": s(sp, "displayName"),
            "assignmentRequired": sp["appRoleAssignmentRequired"],
            "roles": user_roles(sp),
        }))
        .collect())
}

#[tauri::command]
pub async fn assign_app(app: AppHandle, state: State<'_, AppState>, id: String, resource_id: String, app_role_id: String) -> Res<()> {
    if !is_guid(&resource_id) || !is_guid(&app_role_id) {
        return Err("Pick an app from the list".into());
    }
    let who = state.who().await;
    let upn = crate::users::upn_of(&state, &id).await;
    let name = graph::get(&state, &format!("/servicePrincipals/{}?$select=displayName", seg(&resource_id)))
        .await
        .map(|v| s(&v, "displayName"))
        .unwrap_or_else(|_| resource_id.clone());
    let r = graph::post(
        &state,
        &format!("/users/{}/appRoleAssignments", seg(&id)),
        &json!({ "principalId": id, "resourceId": resource_id, "appRoleId": app_role_id }),
    )
    .await
    .map(|_| ())
    .or_else(|e| if e.to_lowercase().contains("already exist") { Ok(()) } else { Err(hint(e)) });
    audit::record(&app, &who, "Give app access", &upn, r.is_ok(), &match &r { Ok(()) => name.clone(), Err(e) => format!("{name}: {e}") });
    r
}

#[tauri::command]
pub async fn remove_app_assignment(app: AppHandle, state: State<'_, AppState>, id: String, assignment_id: String, app_name: String) -> Res<()> {
    let who = state.who().await;
    let upn = crate::users::upn_of(&state, &id).await;
    let r = graph::request(&state, Method::DELETE, &format!("/users/{}/appRoleAssignments/{}", seg(&id), seg(&assignment_id)), None, false)
        .await
        .map(|_| ())
        .map_err(hint);
    audit::record(&app, &who, "Remove app access", &upn, r.is_ok(), &match &r { Ok(()) => app_name.clone(), Err(e) => format!("{app_name}: {e}") });
    r
}

// ---------------------------------------------------------------- Intune apps

pub(crate) fn app_kind(t: &str) -> &'static str {
    let t = t.trim_start_matches("#microsoft.graph.");
    match t {
        "win32LobApp" | "win32CatalogApp" => "Windows app (Win32)",
        "winGetApp" => "Microsoft Store app",
        "windowsMicrosoftEdgeApp" => "Microsoft Edge",
        "officeSuiteApp" => "Microsoft 365 Apps",
        "windowsMobileMSI" => "Windows MSI",
        "windowsUniversalAppX" | "windowsAppX" | "windowsStoreApp" => "Windows Store app",
        "webApp" => "Web link",
        "iosVppApp" | "iosStoreApp" => "iOS app",
        "iosLobApp" => "iOS line-of-business app",
        "macOSLobApp" | "macOSDmgApp" | "macOSPkgApp" | "macOsVppApp" | "macOSMicrosoftEdgeApp" | "macOSOfficeSuiteApp" => "macOS app",
        "managedAndroidStoreApp" | "androidManagedStoreApp" | "androidForWorkApp" | "androidStoreApp" | "androidManagedStoreWebApp" => "Android app",
        "androidLobApp" | "managedAndroidLobApp" => "Android line-of-business app",
        "managedIOSStoreApp" | "managedIOSLobApp" => "iOS app (MAM)",
        _ => "App",
    }
}

/// Intune apps that are assigned to at least one group, with the groups.
#[tauri::command]
pub async fn intune_apps(state: State<'_, AppState>) -> Res<Vec<Value>> {
    load_apps(&state, true).await
}

/// Which platform an Intune app type is for.
pub(crate) fn app_platform(t: &str) -> &'static str {
    let l = t.to_lowercase();
    if l.contains("android") {
        "android"
    } else if l.contains("ios") {
        "ios"
    } else if l.contains("macos") {
        "macos"
    } else if l.ends_with(".webapp") {
        "web"
    } else if l.contains("win") || l.contains("officesuite") || l.contains("microsoftstoreforbusiness") {
        "windows"
    } else {
        "other"
    }
}

/// Intune apps with their assignments; `assigned_only` leaves out apps assigned to nobody.
/// Uses beta: v1.0 has no Managed Google Play, winget or macOS PKG app types and leaves them out.
pub(crate) async fn load_apps(st: &AppState, assigned_only: bool) -> Res<Vec<Value>> {
    let apps = if assigned_only {
        match graph::get_all(st, &format!("{BETA}/deviceAppManagement/mobileApps?$filter=isAssigned%20eq%20true&$expand=assignments&$top=999"), false, 3000).await {
            Ok(a) => a,
            Err(_) => graph::get_all(st, &format!("{BETA}/deviceAppManagement/mobileApps?$expand=assignments&$top=999"), false, 3000).await?,
        }
    } else {
        graph::get_all(st, &format!("{BETA}/deviceAppManagement/mobileApps?$expand=assignments&$top=999"), false, 5000).await?
    };
    // Resolve group names in one go.
    let mut gids: Vec<String> = apps
        .iter()
        .flat_map(|a| a["assignments"].as_array().cloned().unwrap_or_default())
        .map(|x| s(&x["target"], "groupId"))
        .filter(|g| !g.is_empty())
        .collect();
    gids.sort();
    gids.dedup();
    let mut names: HashMap<String, String> = HashMap::new();
    for chunk in gids.chunks(1000) {
        if let Ok(v) = graph::post(st, "/directoryObjects/getByIds", &json!({ "ids": chunk, "types": ["group"] })).await {
            for g in v["value"].as_array().cloned().unwrap_or_default() {
                names.insert(s(&g, "id"), s(&g, "displayName"));
            }
        }
    }
    let mut out: Vec<Value> = apps
        .iter()
        .filter(|a| !assigned_only || a["assignments"].as_array().map(|x| !x.is_empty()).unwrap_or(false))
        .map(|a| {
            let targets: Vec<Value> = a["assignments"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .iter()
                .map(|x| {
                    let t = &x["target"];
                    let tt = t["@odata.type"].as_str().unwrap_or("").trim_start_matches("#microsoft.graph.");
                    let gid = s(t, "groupId");
                    let (kind, name) = match tt {
                        "allLicensedUsersAssignmentTarget" => ("allUsers", "All users".to_string()),
                        "allDevicesAssignmentTarget" => ("allDevices", "All devices".to_string()),
                        "exclusionGroupAssignmentTarget" => ("exclude", names.get(&gid).cloned().unwrap_or(gid.clone())),
                        _ => ("group", names.get(&gid).cloned().unwrap_or(gid.clone())),
                    };
                    json!({ "id": s(x, "id"), "intent": s(x, "intent"), "kind": kind, "groupId": gid, "name": name })
                })
                .collect();
            json!({
                "id": s(a, "id"),
                "name": s(a, "displayName"),
                "publisher": s(a, "publisher"),
                "kind": app_kind(a["@odata.type"].as_str().unwrap_or("")),
                "platform": app_platform(a["@odata.type"].as_str().unwrap_or("")),
                "packageId": s(a, "packageId"),
                "created": s(a, "createdDateTime"),
                "targets": targets,
            })
        })
        .collect();
    out.sort_by_key(|a| a["name"].as_str().unwrap_or("").to_lowercase());
    Ok(out)
}

/// Turns an Intune report ({Schema:[{Column}], Values:[[..]]}) into objects.
pub(crate) fn report_rows(v: &Value) -> Vec<HashMap<String, Value>> {
    let cols: Vec<String> = v["Schema"].as_array().map(|a| a.iter().map(|c| s(c, "Column")).collect()).unwrap_or_default();
    v["Values"]
        .as_array()
        .map(|rows| {
            rows.iter()
                .map(|r| cols.iter().cloned().zip(r.as_array().cloned().unwrap_or_default()).collect())
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) fn pick(row: &HashMap<String, Value>, keys: &[&str]) -> String {
    for k in keys {
        if let Some(v) = row.get(*k) {
            let t = match v {
                Value::String(s) => s.clone(),
                Value::Null => String::new(),
                other => other.to_string(),
            };
            if !t.is_empty() {
                return t;
            }
        }
    }
    String::new()
}

/// Intune app install status on one device, plus the software it reports as installed.
#[tauri::command]
pub async fn device_apps(state: State<'_, AppState>, device_id: String, user_id: Option<String>) -> Res<Value> {
    let st: &AppState = &state;
    let mut filter = format!("(DeviceId eq '{}')", device_id.replace('\'', ""));
    if let Some(u) = user_id.filter(|u| is_guid(u)) {
        filter = format!("(UserId eq '{u}') and {filter}");
    }
    let body = json!({ "select": [], "filter": filter, "skip": 0, "top": 500, "orderBy": ["DisplayName"] });
    let p_detected = format!("/deviceManagement/managedDevices/{}/detectedApps?$top=999", seg(&device_id));
    let p_report = format!("{BETA}/deviceManagement/reports/retrieveDeviceAppInstallationStatusReport");
    let (report, detected) = tokio::join!(
        graph::post(st, &p_report, &body),
        graph::get_all(st, &p_detected, false, 3000)
    );
    let (managed, managed_note) = match report {
        Ok(v) => {
            let rows: Vec<Value> = report_rows(&v)
                .iter()
                .map(|r| json!({
                    "appId": pick(r, &["ApplicationId", "AppId"]),
                    "name": pick(r, &["DisplayName", "AppName", "ApplicationName"]),
                    "version": pick(r, &["AppVersion", "Version"]),
                    "platform": pick(r, &["Platform_loc", "Platform"]),
                    "state": pick(r, &["AppInstallState_loc", "InstallState_loc", "AppInstallState", "InstallState"]),
                    "detail": pick(r, &["AppInstallStateDetails_loc", "InstallStateDetail_loc", "AppInstallStateDetails", "InstallStateDetail"]),
                    "error": pick(r, &["HexErrorCode", "ErrorCode"]),
                    "intent": pick(r, &["AssignmentIntent_loc", "Intent_loc", "AssignmentIntent", "Intent"]),
                    "updated": pick(r, &["LastModifiedDateTime", "LastUpdatedDateTime"]),
                }))
                .collect();
            (Value::Array(rows), Value::Null)
        }
        Err(e) => (Value::Null, Value::String(e)),
    };
    let (installed, installed_note) = match detected {
        Ok(list) => {
            let mut v: Vec<Value> = list
                .iter()
                .map(|a| json!({ "name": s(a, "displayName"), "version": s(a, "version"), "publisher": s(a, "publisher"), "size": a["sizeInByte"] }))
                .collect();
            v.sort_by_key(|a| a["name"].as_str().unwrap_or("").to_lowercase());
            (Value::Array(v), Value::Null)
        }
        Err(e) => (Value::Null, Value::String(e)),
    };
    Ok(json!({ "managed": managed, "managedNote": managed_note, "installed": installed, "installedNote": installed_note }))
}
