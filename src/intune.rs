//! Tenant-wide Intune views and actions: the compliance dashboard (every managed
//! device), bulk remote actions, compliance policies and configuration profiles
//! with their assignments and status, and platform scripts / remediations with
//! per-device results and on-demand runs. Every change is audited.

use crate::audit;
use crate::commands::{emit_progress, is_guid, s, Res, RowResult};
use crate::devices::{device_label, filter, hint, quote, run_action, ActionOptions, ACTION_LABEL, BETA, DEVICES, SELECT};
use crate::graph::{self, seg, BatchItem};
use crate::state::AppState;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use tauri::{AppHandle, State};

// ---------------------------------------------------------------- dashboard

/// Every managed device (up to 20,000) for the compliance dashboard and CSV export.
#[tauri::command]
pub async fn intune_dashboard(state: State<'_, AppState>) -> Res<Vec<Value>> {
    let sel = format!("{SELECT},jailBroken,deviceEnrollmentType,managementAgent,totalStorageSpaceInBytes,freeStorageSpaceInBytes");
    let mut v = graph::get_all(&state, &format!("{DEVICES}?$select={sel}&$top=1000"), false, 20_000).await.map_err(hint)?;
    v.sort_by_key(|d| s(d, "deviceName").to_lowercase());
    Ok(v)
}

// ---------------------------------------------------------------- bulk actions

/// Actions that are safe to run on many devices at once. Wipe and Fresh Start
/// are left out on purpose: do those one device at a time.
const BULK_ACTIONS: [&str; 7] = ["sync", "reboot", "defenderQuick", "defenderSignatures", "rotateLaps", "retire", "delete"];

fn os_kind(d: &Value) -> &'static str {
    let o = s(d, "operatingSystem").to_lowercase();
    if o.contains("windows") {
        "windows"
    } else if o.contains("mac") {
        "macos"
    } else if o.contains("ios") || o.contains("ipad") {
        "ios"
    } else if o.contains("android") {
        "android"
    } else {
        "other"
    }
}

/// Why `action` can't run on this device, if it can't.
fn unsupported(action: &str, d: &Value) -> Option<&'static str> {
    let os = os_kind(d);
    match action {
        "defenderQuick" | "defenderSignatures" | "rotateLaps" if os != "windows" => Some("Only for Windows devices"),
        "reboot" if !matches!(os, "windows" | "macos" | "ios") => Some("Restart isn't supported on this platform"),
        _ => None,
    }
}

/// Finds one device by Intune ID, Entra device ID, exact name or serial number.
async fn resolve_device(state: &AppState, input: &str) -> Result<Value, String> {
    let by = |f: String| async move { graph::get_all(state, &format!("{DEVICES}?$filter={}&$select={SELECT}&$top=10", filter(&f)), false, 10).await };
    if is_guid(input) {
        if let Ok(d) = graph::get(state, &format!("{DEVICES}/{}?$select={SELECT}", seg(input))).await {
            return Ok(d);
        }
        let m = by(format!("azureADDeviceId eq '{input}'")).await.map_err(hint)?;
        return m.into_iter().next().ok_or_else(|| "No Intune device with this ID".to_string());
    }
    let q = quote(input);
    let mut m = by(format!("deviceName eq '{q}'")).await.map_err(hint)?;
    if m.is_empty() {
        m = by(format!("serialNumber eq '{q}'")).await.map_err(hint)?;
    }
    match m.len() {
        0 => Err("No Intune device with this name or serial number".into()),
        1 => Ok(m.remove(0)),
        n => Err(format!("{n} devices have this name; use the serial number instead")),
    }
}

/// Runs one remote action on many devices. `inputs` are device names, serial
/// numbers or IDs. With `dry_run` it only resolves the devices and checks the
/// action applies to them.
#[tauri::command]
pub async fn bulk_device_action(app: AppHandle, state: State<'_, AppState>, inputs: Vec<String>, action: String, dry_run: bool) -> Res<Vec<RowResult>> {
    if !BULK_ACTIONS.contains(&action.as_str()) {
        return Err("This action can't be run in bulk. Wipe and Fresh Start have to be done one device at a time.".into());
    }
    let inputs = crate::commands::dedupe(inputs.into_iter().map(|i| i.trim().to_string()).filter(|i| !i.is_empty()).collect());
    if inputs.is_empty() {
        return Err("Add at least one device".into());
    }
    if inputs.len() > 1000 {
        return Err("Run at most 1,000 devices at a time".into());
    }
    let who = state.who().await;
    let total = inputs.len();
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(total);
    let label = ACTION_LABEL.iter().find(|(k, _)| *k == action).map(|(_, v)| *v).unwrap_or("Device action");
    for (i, input) in inputs.iter().enumerate() {
        emit_progress(&app, "bulk-devices", i, total, if dry_run { "Checking devices" } else { "Sending actions" });
        let mut row = RowResult::new(input);
        match resolve_device(&state, input).await {
            Err(e) => row.set("failed", e),
            Ok(d) => {
                let id = s(&d, "id");
                row.display_name = s(&d, "deviceName");
                row.user_principal_name = s(&d, "userPrincipalName");
                row.object_id = id.clone();
                if !seen.insert(id.clone()) {
                    row.set("skipped", "Listed more than once");
                } else if let Some(why) = unsupported(&action, &d) {
                    row.set("skipped", why);
                } else if dry_run {
                    row.set("ready", format!("{} · {} · last check-in {}", s(&d, "operatingSystem"), s(&d, "complianceState"), s(&d, "lastSyncDateTime").get(..10).unwrap_or("never")));
                } else {
                    match run_action(&state, &seg(&id), &action, &ActionOptions::default()).await {
                        Ok(m) => row.set("success", m),
                        Err(e) => row.set("failed", e),
                    }
                    let target = if row.user_principal_name.is_empty() { row.display_name.clone() } else { format!("{} ({})", row.display_name, row.user_principal_name) };
                    audit::record(&app, &who, &format!("{label} (bulk)"), &target, row.status == "success", &row.message);
                }
            }
        }
        out.push(row);
    }
    emit_progress(&app, "bulk-devices", total, total, "Done");
    Ok(out)
}

// ---------------------------------------------------------------- policies and profiles

/// Readable names for assignment groups, via one getByIds call per 1,000.
async fn group_names(state: &AppState, ids: HashSet<String>) -> HashMap<String, String> {
    let ids: Vec<String> = ids.into_iter().filter(|i| is_guid(i)).collect();
    let mut out = HashMap::new();
    for chunk in ids.chunks(1000) {
        if let Ok(v) = graph::post(state, "/directoryObjects/getByIds", &json!({ "ids": chunk, "types": ["group"] })).await {
            for g in v["value"].as_array().cloned().unwrap_or_default() {
                out.insert(s(&g, "id"), s(&g, "displayName"));
            }
        }
    }
    out
}

fn assignment_view(a: &Value, names: &HashMap<String, String>) -> Value {
    let t = &a["target"];
    let gid = s(t, "groupId");
    let kind = match t["@odata.type"].as_str().unwrap_or("").trim_start_matches("#microsoft.graph.") {
        "allDevicesAssignmentTarget" => "allDevices",
        "allLicensedUsersAssignmentTarget" => "allUsers",
        "exclusionGroupAssignmentTarget" => "exclude",
        _ => "include",
    };
    json!({
        "kind": kind,
        "groupId": gid,
        "group": names.get(&gid).cloned().unwrap_or_else(|| if gid.is_empty() { String::new() } else { "(deleted group)".into() }),
        "filterType": s(t, "deviceAndAppManagementAssignmentFilterType"),
    })
}

fn overview_view(v: &Value) -> Value {
    let n = |k: &str| v[k].as_i64().unwrap_or(0);
    json!({
        "success": n("successCount"),
        "failed": n("failedCount") + n("errorCount"),
        "conflict": n("conflictCount"),
        "pending": n("pendingCount"),
        "notApplicable": n("notApplicableCount") + n("notApplicablePlatformCount"),
    })
}

/// Compliance policies, configuration profiles and settings catalog profiles,
/// with who they're assigned to and how many devices succeed or fail.
#[tauri::command]
pub async fn intune_policies(state: State<'_, AppState>) -> Res<Value> {
    let st: &AppState = &state;
    let p_cat = format!("{BETA}/deviceManagement/configurationPolicies?$expand=assignments&$top=100");
    let (comp, conf, cat) = tokio::join!(
        graph::get_all(st, "/deviceManagement/deviceCompliancePolicies?$expand=assignments", false, 2000),
        graph::get_all(st, "/deviceManagement/deviceConfigurations?$expand=assignments", false, 2000),
        graph::get_all(st, &p_cat, false, 2000),
    );
    if let (Err(e), Err(_), Err(_)) = (&comp, &conf, &cat) {
        return Err(hint(e.clone()));
    }
    let note = |r: &Result<Vec<Value>, String>| r.as_ref().err().cloned().map(hint);
    let notes = json!({ "compliance": note(&comp), "configuration": note(&conf), "settingsCatalog": note(&cat) });
    let (comp, conf, cat) = (comp.unwrap_or_default(), conf.unwrap_or_default(), cat.unwrap_or_default());

    let mut gids = HashSet::new();
    for p in comp.iter().chain(conf.iter()).chain(cat.iter()) {
        for a in p["assignments"].as_array().into_iter().flatten() {
            gids.insert(s(&a["target"], "groupId"));
        }
    }
    // Device status counts for compliance policies and classic profiles (one batch).
    let mut items: Vec<BatchItem> = comp.iter().map(|p| BatchItem::get(format!("/deviceManagement/deviceCompliancePolicies/{}/deviceStatusOverview", seg(&s(p, "id"))))).collect();
    items.extend(conf.iter().map(|p| BatchItem::get(format!("/deviceManagement/deviceConfigurations/{}/deviceStatusOverview", seg(&s(p, "id"))))));
    let (names, overviews) = tokio::join!(group_names(st, gids), graph::batch(st, items, |_| {}));

    let mut out = Vec::new();
    let mut ov = overviews.into_iter();
    for (kind, list) in [("compliance", &comp), ("configuration", &conf)] {
        for p in list {
            let status = ov.next().filter(|r| r.ok()).map(|r| overview_view(&r.body));
            out.push(json!({
                "kind": kind,
                "id": s(p, "id"),
                "name": s(p, "displayName"),
                "description": s(p, "description"),
                "type": p["@odata.type"].as_str().unwrap_or("").trim_start_matches("#microsoft.graph."),
                "modified": p["lastModifiedDateTime"],
                "assignments": p["assignments"].as_array().map(|a| a.iter().map(|x| assignment_view(x, &names)).collect::<Vec<_>>()).unwrap_or_default(),
                "status": status,
            }));
        }
    }
    for p in &cat {
        out.push(json!({
            "kind": "settingsCatalog",
            "id": s(p, "id"),
            "name": s(p, "name"),
            "description": s(p, "description"),
            "type": s(p, "platforms"),
            "settings": p["settingCount"],
            "modified": p["lastModifiedDateTime"],
            "assignments": p["assignments"].as_array().map(|a| a.iter().map(|x| assignment_view(x, &names)).collect::<Vec<_>>()).unwrap_or_default(),
            "status": Value::Null,
        }));
    }
    out.sort_by_key(|p| p["name"].as_str().unwrap_or("").to_lowercase());
    Ok(json!({ "policies": out, "notes": notes }))
}

/// Per-device results for one compliance policy or configuration profile.
#[tauri::command]
pub async fn policy_device_statuses(state: State<'_, AppState>, kind: String, id: String) -> Res<Vec<Value>> {
    let base = match kind.as_str() {
        "compliance" => "deviceCompliancePolicies",
        "configuration" => "deviceConfigurations",
        _ => return Err("Per-device results for settings catalog profiles are only shown in the Intune admin centre".into()),
    };
    let v = graph::get_all(&state, &format!("/deviceManagement/{base}/{}/deviceStatuses?$top=500", seg(&id)), false, 10_000).await.map_err(hint)?;
    let mut out: Vec<Value> = v
        .iter()
        .map(|d| json!({
            "device": s(d, "deviceDisplayName"),
            "user": if s(d, "userPrincipalName").is_empty() { s(d, "userName") } else { s(d, "userPrincipalName") },
            "status": s(d, "status"),
            "reported": d["lastReportedDateTime"],
            "model": s(d, "deviceModel"),
        }))
        .collect();
    // Problems first.
    let rank = |st: &str| match st { "error" | "nonCompliant" | "conflict" => 0, "pending" | "unknown" => 1, "compliant" | "remediated" => 2, _ => 3 };
    out.sort_by(|a, b| rank(a["status"].as_str().unwrap_or("")).cmp(&rank(b["status"].as_str().unwrap_or(""))).then_with(|| a["device"].as_str().cmp(&b["device"].as_str())));
    Ok(out)
}

// ---------------------------------------------------------------- scripts and remediations

fn script_base(kind: &str) -> Res<&'static str> {
    match kind {
        "script" => Ok("deviceManagementScripts"),
        "remediation" => Ok("deviceHealthScripts"),
        _ => Err("Unknown script type".into()),
    }
}

/// Lists scripts with their run summaries. Tries $expand=runSummary first and
/// falls back to one request per script if the tenant refuses the expand.
async fn scripts_with_summary(state: &AppState, base: &str) -> Res<Vec<Value>> {
    let expanded = graph::get_all(state, &format!("{BETA}/deviceManagement/{base}?$expand=runSummary"), false, 1000).await;
    match expanded {
        Ok(v) => Ok(v),
        Err(_) => {
            let mut v = graph::get_all(state, &format!("{BETA}/deviceManagement/{base}"), false, 1000).await?;
            for sc in v.iter_mut().take(100) {
                if let Ok(sum) = graph::get(state, &format!("{BETA}/deviceManagement/{base}/{}/runSummary", seg(&s(sc, "id")))).await {
                    sc["runSummary"] = sum;
                }
            }
            Ok(v)
        }
    }
}

#[tauri::command]
pub async fn intune_scripts(state: State<'_, AppState>) -> Res<Value> {
    let st: &AppState = &state;
    let (scripts, health) = tokio::join!(scripts_with_summary(st, "deviceManagementScripts"), scripts_with_summary(st, "deviceHealthScripts"));
    if let (Err(e), Err(_)) = (&scripts, &health) {
        return Err(hint(e.clone()));
    }
    let n = |v: &Value, k: &str| v["runSummary"][k].as_i64().unwrap_or(0);
    let scripts_note = scripts.as_ref().err().cloned().map(hint);
    let health_note = health.as_ref().err().cloned().map(hint);
    let mut out: Vec<Value> = scripts
        .unwrap_or_default()
        .iter()
        .map(|sc| json!({
            "kind": "script",
            "id": s(sc, "id"),
            "name": s(sc, "displayName"),
            "description": s(sc, "description"),
            "fileName": s(sc, "fileName"),
            "runAs": s(sc, "runAsAccount"),
            "modified": sc["lastModifiedDateTime"],
            "summary": { "success": n(sc, "successDeviceCount"), "failed": n(sc, "errorDeviceCount") },
        }))
        .collect();
    out.extend(health.unwrap_or_default().iter().map(|sc| json!({
        "kind": "remediation",
        "id": s(sc, "id"),
        "name": s(sc, "displayName"),
        "description": s(sc, "description"),
        "publisher": s(sc, "publisher"),
        "global": sc["isGlobalScript"] == true,
        "hasRemediation": !s(sc, "remediationScriptContent").is_empty() || sc["isGlobalScript"] == true,
        "runAs": s(sc, "runAsAccount"),
        "modified": sc["lastModifiedDateTime"],
        "summary": {
            "noIssue": n(sc, "noIssueDetectedDeviceCount"),
            "issue": n(sc, "issueDetectedDeviceCount"),
            "remediated": n(sc, "issueRemediatedDeviceCount"),
            "reoccurred": n(sc, "issueReoccurredDeviceCount"),
            "failed": n(sc, "detectionScriptErrorDeviceCount") + n(sc, "remediationScriptErrorDeviceCount"),
            "pending": n(sc, "detectionScriptPendingDeviceCount"),
            "lastRun": sc["runSummary"]["lastScriptRunDateTime"],
        },
    })));
    out.sort_by_key(|p| p["name"].as_str().unwrap_or("").to_lowercase());
    Ok(json!({ "scripts": out, "notes": { "script": scripts_note, "remediation": health_note } }))
}

/// Per-device results for one script or remediation, problems first.
#[tauri::command]
pub async fn script_device_states(state: State<'_, AppState>, kind: String, id: String) -> Res<Vec<Value>> {
    let base = script_base(&kind)?;
    let path = format!("{BETA}/deviceManagement/{base}/{}/deviceRunStates?$expand=managedDevice($select=id,deviceName,userPrincipalName,operatingSystem)", seg(&id));
    let v = graph::get_all(&state, &path, false, 5000).await.map_err(hint)?;
    let mut out: Vec<Value> = v
        .iter()
        .map(|r| {
            let d = &r["managedDevice"];
            let mut row = json!({
                "deviceId": s(d, "id"),
                "device": s(d, "deviceName"),
                "user": s(d, "userPrincipalName"),
                "updated": r["lastStateUpdateDateTime"],
            });
            if kind == "script" {
                let st = s(r, "runState");
                row["state"] = json!(st);
                row["problem"] = json!(matches!(st.as_str(), "fail" | "scriptError"));
                row["output"] = json!(s(r, "resultMessage"));
                row["error"] = json!(if s(r, "errorDescription").is_empty() { s(r, "errorCode") } else { s(r, "errorDescription") });
            } else {
                let det = s(r, "detectionState");
                let rem = s(r, "remediationState");
                row["state"] = json!(det);
                row["remediation"] = json!(rem);
                row["problem"] = json!((matches!(det.as_str(), "fail" | "scriptError") && rem != "success") || matches!(rem.as_str(), "remediationFailed" | "scriptError"));
                row["output"] = json!(if s(r, "postRemediationDetectionScriptOutput").is_empty() { s(r, "preRemediationDetectionScriptOutput") } else { s(r, "postRemediationDetectionScriptOutput") });
                row["error"] = json!([s(r, "preRemediationDetectionScriptError"), s(r, "remediationScriptError"), s(r, "postRemediationDetectionScriptError")]
                    .into_iter()
                    .filter(|e| !e.is_empty())
                    .collect::<Vec<_>>()
                    .join("\n"));
            }
            row
        })
        .collect();
    out.sort_by(|a, b| (b["problem"] == true).cmp(&(a["problem"] == true)).then_with(|| a["device"].as_str().cmp(&b["device"].as_str())));
    Ok(out)
}

/// Runs a remediation on one Windows device now (Intune beta API).
#[tauri::command]
pub async fn run_remediation(app: AppHandle, state: State<'_, AppState>, device_id: String, script_id: String, script_name: String) -> Res<String> {
    let who = state.who().await;
    let label = device_label(&state, &device_id).await;
    let r = graph::post(
        &state,
        &format!("{BETA}{DEVICES}/{}/initiateOnDemandProactiveRemediation", seg(&device_id)),
        &json!({ "scriptPolicyId": script_id }),
    )
    .await
    .map(|_| format!("{script_name} will run next time the device checks in (usually within a few minutes if it's online)."))
    .map_err(|e| {
        let e = hint(e);
        if e.to_lowercase().contains("licen") {
            format!("{e} Remediations need Windows Enterprise E3/E5 (included in Microsoft 365 E3/E5 and Business Premium) and a Windows device.")
        } else {
            e
        }
    });
    audit::record(&app, &who, "Device: run remediation", &label, r.is_ok(), &match &r { Ok(_) => script_name.clone(), Err(e) => format!("{script_name}: {e}") });
    r
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn bulk_platform_checks() {
        let win = json!({ "operatingSystem": "Windows" });
        let droid = json!({ "operatingSystem": "Android" });
        assert_eq!(super::unsupported("defenderQuick", &win), None);
        assert!(super::unsupported("defenderQuick", &droid).is_some());
        assert!(super::unsupported("reboot", &droid).is_some());
        assert_eq!(super::unsupported("retire", &droid), None);
    }

    #[test]
    fn overview_counts() {
        let v = super::overview_view(&json!({ "successCount": 5, "errorCount": 1, "failedCount": 2, "conflictCount": 1, "pendingCount": 3, "notApplicableCount": 4 }));
        assert_eq!(v["failed"], 3);
        assert_eq!(v["success"], 5);
        assert_eq!(v["notApplicable"], 4);
    }
}
