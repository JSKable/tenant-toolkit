//! Intune managed devices: search, details (compliance, configuration,
//! BitLocker, LAPS), remote actions and primary user. Every action and every
//! secret that is revealed (recovery key, local admin password) is audited.

use crate::audit;
use crate::commands::{is_guid, s, Res};
use crate::graph::{self, seg, CLIENT_HEADERS};
use crate::state::AppState;
use base64::Engine;
use reqwest::Method;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashSet;
use tauri::{AppHandle, State};

pub(crate) const BETA: &str = "https://graph.microsoft.com/beta";
pub(crate) const DEVICES: &str = "/deviceManagement/managedDevices";
pub(crate) const SELECT: &str = "id,deviceName,operatingSystem,osVersion,complianceState,lastSyncDateTime,userPrincipalName,userDisplayName,\
userId,managedDeviceOwnerType,model,manufacturer,serialNumber,azureADDeviceId,enrolledDateTime,isEncrypted";

pub(crate) fn hint(e: String) -> String {
    let l = e.to_lowercase();
    if l.contains("forbidden") || l.contains("authoriz") || l.contains("denied") || l.contains("permission") || l.contains("privilege") {
        format!("{e} This needs an Intune role such as Intune Administrator or Help Desk Operator.")
    } else if l.contains("license") || l.contains("not been provisioned") || (l.contains("tenant") && l.contains("intune")) {
        format!("{e} Is Intune licensed and set up in this tenant?")
    } else {
        e
    }
}

pub(crate) fn filter(f: &str) -> String {
    urlencoding::encode(f).into_owned()
}

pub(crate) fn quote(v: &str) -> String {
    v.replace('\'', "''")
}

async fn list(state: &AppState, f: &str, top: usize) -> Res<Vec<Value>> {
    graph::get_all(state, &format!("{DEVICES}?$filter={}&$select={SELECT}&$top={top}", filter(f)), false, top).await
}

/// Searches by device name prefix, exact serial number, user (UPN or name).
/// An empty query lists non-compliant devices.
#[tauri::command]
pub async fn search_devices(state: State<'_, AppState>, query: String) -> Res<Vec<Value>> {
    let st: &AppState = &state;
    let q = query.trim();
    if q.is_empty() {
        let mut v = list(st, "complianceState eq 'noncompliant'", 200).await.map_err(hint)?;
        v.sort_by_key(|a| s(a, "deviceName").to_lowercase());
        return Ok(v);
    }
    let qq = quote(q);
    let f_name = format!("startswith(deviceName,'{qq}')");
    let f_serial = format!("serialNumber eq '{qq}'");
    let f_upn = format!("userPrincipalName eq '{}'", quote(&q.to_lowercase()));
    let p_users = format!(
        "/users?$filter={}&$select=id&$top=5",
        filter(&format!("startswith(displayName,'{qq}') or startswith(userPrincipalName,'{qq}')"))
    );
    let by_upn = async {
        if q.contains('@') { list(st, &f_upn, 50).await } else { Ok(vec![]) }
    };
    let (by_name, by_serial, by_upn, users) =
        tokio::join!(list(st, &f_name, 50), list(st, &f_serial, 10), by_upn, graph::get(st, &p_users));
    // Device-name search is the main one; the others just add matches.
    let mut out = by_name.map_err(hint)?;
    out.extend(by_serial.unwrap_or_default());
    out.extend(by_upn.unwrap_or_default());
    if let Ok(u) = users {
        for user in u["value"].as_array().cloned().unwrap_or_default() {
            let p = format!("/users/{}/managedDevices?$select={SELECT}", seg(&s(&user, "id")));
            if let Ok(d) = graph::get(st, &p).await {
                out.extend(d["value"].as_array().cloned().unwrap_or_default());
            }
        }
    }
    let mut seen = HashSet::new();
    out.retain(|d| seen.insert(s(d, "id")));
    out.truncate(100);
    Ok(out)
}

#[tauri::command]
pub async fn user_devices(state: State<'_, AppState>, id: String) -> Res<Vec<Value>> {
    let v = graph::get(&state, &format!("/users/{}/managedDevices?$select={SELECT}", seg(&id))).await.map_err(hint)?;
    Ok(v["value"].as_array().cloned().unwrap_or_default())
}

fn policy_states(v: Result<Value, String>) -> (Value, Value) {
    match v {
        Ok(v) => {
            let items: Vec<Value> = v["value"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .map(|p| {
                            let bad: Vec<Value> = p["settingStates"]
                                .as_array()
                                .map(|ss| {
                                    ss.iter()
                                        .filter(|x| !matches!(s(x, "state").as_str(), "compliant" | "notApplicable" | "unknown" | ""))
                                        .map(|x| json!({
                                            "setting": if s(x, "settingName").is_empty() { s(x, "setting") } else { s(x, "settingName") },
                                            "state": s(x, "state"),
                                            "error": s(x, "errorDescription"),
                                            "current": x["currentValue"],
                                        }))
                                        .collect()
                                })
                                .unwrap_or_default();
                            json!({ "name": s(p, "displayName"), "state": s(p, "state"), "settings": bad })
                        })
                        .collect()
                })
                .unwrap_or_default();
            (Value::Array(items), Value::Null)
        }
        Err(e) => (Value::Null, Value::String(e)),
    }
}

/// Everything shown on the device page. Secrets are fetched separately.
#[tauri::command]
pub async fn get_device(state: State<'_, AppState>, id: String) -> Res<Value> {
    let st: &AppState = &state;
    let did = seg(&id);
    let p_dev = format!("{DEVICES}/{did}");
    let p_comp = format!("{DEVICES}/{did}/deviceCompliancePolicyStates");
    let p_conf = format!("{DEVICES}/{did}/deviceConfigurationStates");
    let (dev, comp, conf) = tokio::join!(graph::get(st, &p_dev), graph::get(st, &p_comp), graph::get(st, &p_conf));
    let dev = dev.map_err(hint)?;
    // Intune leaves the per-setting results on these states empty, so the checks are worked out separately.
    let checks = match &comp {
        Ok(v) => crate::reports::device_checks(st, &dev, v["value"].as_array().map(|a| a.as_slice()).unwrap_or_default()).await,
        Err(_) => Value::Null,
    };
    let (compliance, compliance_note) = policy_states(comp);
    let (configuration, configuration_note) = policy_states(conf);

    // BitLocker key IDs and LAPS availability (metadata only, no secrets).
    let aad = s(&dev, "azureADDeviceId");
    let (bitlocker, bitlocker_note, laps) = if is_guid(&aad) && aad != "00000000-0000-0000-0000-000000000000" {
        let p_bl = format!("/informationProtection/bitlocker/recoveryKeys?$filter={}", filter(&format!("deviceId eq '{aad}'")));
        let p_laps = format!("/directory/deviceLocalCredentials/{aad}");
        let (bl, laps) = tokio::join!(
            graph::request_with(st, Method::GET, &p_bl, None, false, &CLIENT_HEADERS),
            graph::request_with(st, Method::GET, &p_laps, None, false, &CLIENT_HEADERS)
        );
        let (bl, bl_note) = match bl {
            Ok(v) => (
                Value::Array(
                    v["value"]
                        .as_array()
                        .map(|a| a.iter().map(|k| json!({ "id": s(k, "id"), "created": k["createdDateTime"], "volumeType": s(k, "volumeType") })).collect())
                        .unwrap_or_default(),
                ),
                Value::Null,
            ),
            Err(e) => (Value::Null, Value::String(e)),
        };
        let laps = match laps {
            Ok(v) => json!({ "available": true, "lastBackup": v["lastBackupDateTime"], "nextRotation": v["refreshDateTime"] }),
            Err(e) if e.to_lowercase().contains("not found") || e.to_lowercase().contains("does not exist") => json!({ "available": false }),
            Err(e) => json!({ "available": false, "note": e }),
        };
        (bl, bl_note, laps)
    } else {
        (Value::Array(vec![]), Value::Null, json!({ "available": false }))
    };

    Ok(json!({
        "device": dev,
        "compliance": compliance,
        "complianceNote": compliance_note,
        "checks": checks,
        "configuration": configuration,
        "configurationNote": configuration_note,
        "bitlocker": bitlocker,
        "bitlockerNote": bitlocker_note,
        "laps": laps,
    }))
}

pub(crate) async fn device_label(state: &AppState, id: &str) -> String {
    graph::get(state, &format!("{DEVICES}/{}?$select=deviceName,userPrincipalName", seg(id)))
        .await
        .map(|d| {
            let upn = s(&d, "userPrincipalName");
            if upn.is_empty() { s(&d, "deviceName") } else { format!("{} ({upn})", s(&d, "deviceName")) }
        })
        .unwrap_or_else(|_| id.to_string())
}

#[tauri::command]
pub async fn get_bitlocker_key(app: AppHandle, state: State<'_, AppState>, device_id: String, key_id: String) -> Res<String> {
    let who = state.who().await;
    let label = device_label(&state, &device_id).await;
    let r = graph::request_with(
        &state,
        Method::GET,
        &format!("/informationProtection/bitlocker/recoveryKeys/{}?$select=key", seg(&key_id)),
        None,
        false,
        &CLIENT_HEADERS,
    )
    .await
    .map(|v| s(&v, "key"))
    .map_err(|e| format!("{e} Reading recovery keys needs a role such as Cloud Device Administrator, Helpdesk Administrator or Intune Administrator."));
    audit::record(&app, &who, "View BitLocker recovery key", &label, r.is_ok(), r.as_ref().err().map(|e| e.as_str()).unwrap_or(&format!("Key ID {key_id}")));
    r
}

#[tauri::command]
pub async fn get_laps_password(app: AppHandle, state: State<'_, AppState>, device_id: String, aad_device_id: String) -> Res<Value> {
    if !is_guid(&aad_device_id) {
        return Err("This device isn't registered in Entra ID".into());
    }
    let who = state.who().await;
    let label = device_label(&state, &device_id).await;
    let r = async {
        let v = graph::request_with(
            &state,
            Method::GET,
            &format!("/directory/deviceLocalCredentials/{aad_device_id}?$select=credentials,deviceName,lastBackupDateTime,refreshDateTime"),
            None,
            false,
            &CLIENT_HEADERS,
        )
        .await
        .map_err(|e| format!("{e} Reading LAPS passwords needs a role such as Cloud Device Administrator or Intune Administrator."))?;
        let mut creds = v["credentials"].as_array().cloned().unwrap_or_default();
        creds.sort_by_key(|c| std::cmp::Reverse(s(c, "backupDateTime")));
        let c = creds.first().ok_or("No password has been backed up for this device yet")?;
        let raw = base64::engine::general_purpose::STANDARD
            .decode(s(c, "passwordBase64"))
            .map_err(|_| "Couldn't decode the password".to_string())?;
        Ok::<Value, String>(json!({
            "account": s(c, "accountName"),
            "password": String::from_utf8_lossy(&raw),
            "backup": c["backupDateTime"],
            "nextRotation": v["refreshDateTime"],
        }))
    }
    .await;
    audit::record(&app, &who, "View LAPS password", &label, r.is_ok(), r.as_ref().err().map(|e| e.as_str()).unwrap_or(""));
    r
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ActionOptions {
    keep_enrollment_data: bool,
    keep_user_data: bool,
}

pub(crate) async fn run_action(state: &AppState, did: &str, action: &str, o: &ActionOptions) -> Res<&'static str> {
    let p = |a: &str| format!("{DEVICES}/{did}/{a}");
    let b = |a: &str| format!("{BETA}{DEVICES}/{did}/{a}");
    let (path, body, done) = match action {
        "sync" => (p("syncDevice"), json!({}), "Sync requested. The device checks in next time it's online."),
        "reboot" => (p("rebootNow"), json!({}), "Restart sent."),
        "lock" => (p("remoteLock"), json!({}), "Remote lock sent."),
        "defenderQuick" => (p("windowsDefenderScan"), json!({ "quickScan": true }), "Quick antivirus scan started."),
        "defenderFull" => (p("windowsDefenderScan"), json!({ "quickScan": false }), "Full antivirus scan started."),
        "defenderSignatures" => (p("windowsDefenderUpdateSignatures"), json!({}), "Antivirus update requested."),
        "rotateLaps" => (b("rotateLocalAdminPassword"), json!({}), "Local admin password rotation requested. The new password appears after the device checks in."),
        "rotateBitlocker" => (b("rotateBitLockerKeys"), json!({}), "BitLocker key rotation requested."),
        "freshStart" => (p("cleanWindowsDevice"), json!({ "keepUserData": o.keep_user_data }), "Fresh Start sent. Windows is reinstalled and apps from the manufacturer are removed."),
        "retire" => (p("retire"), json!({}), "Retire sent. Company data, apps and settings are removed next time the device checks in."),
        "wipe" => (
            p("wipe"),
            json!({ "keepEnrollmentData": o.keep_enrollment_data, "keepUserData": o.keep_user_data }),
            "Wipe sent. The device is reset to factory settings next time it checks in.",
        ),
        "delete" => {
            graph::request(state, Method::DELETE, &format!("{DEVICES}/{did}"), None, false).await.map_err(hint)?;
            return Ok("Device record deleted from Intune. If the device is still enrolled it will reappear when it checks in.");
        }
        other => return Err(format!("Unknown action '{other}'")),
    };
    graph::post(state, &path, &body).await.map_err(hint)?;
    Ok(done)
}

pub(crate) const ACTION_LABEL: [(&str, &str); 12] = [
    ("sync", "Device: sync"),
    ("reboot", "Device: restart"),
    ("lock", "Device: remote lock"),
    ("defenderQuick", "Device: quick scan"),
    ("defenderFull", "Device: full scan"),
    ("defenderSignatures", "Device: update antivirus"),
    ("rotateLaps", "Device: rotate local admin password"),
    ("rotateBitlocker", "Device: rotate BitLocker keys"),
    ("freshStart", "Device: Fresh Start"),
    ("retire", "Device: retire"),
    ("wipe", "Device: wipe"),
    ("delete", "Device: delete record"),
];

#[tauri::command]
pub async fn device_action(app: AppHandle, state: State<'_, AppState>, id: String, action: String, options: Option<ActionOptions>) -> Res<String> {
    let who = state.who().await;
    let label = device_label(&state, &id).await;
    let o = options.unwrap_or_default();
    let r = run_action(&state, &seg(&id), &action, &o).await.map(|m| m.to_string());
    let name = ACTION_LABEL.iter().find(|(k, _)| *k == action).map(|(_, v)| *v).unwrap_or("Device action");
    let detail = match &r {
        Ok(m) if action == "wipe" => format!("{m} Keep enrolment data: {}, keep user data: {}", o.keep_enrollment_data, o.keep_user_data),
        Ok(m) => m.clone(),
        Err(e) => e.clone(),
    };
    audit::record(&app, &who, name, &label, r.is_ok(), &detail);
    r
}

/// Changes the device's primary user (Intune beta API).
#[tauri::command]
pub async fn set_primary_user(app: AppHandle, state: State<'_, AppState>, id: String, user_id: String) -> Res<()> {
    if !is_guid(&user_id) {
        return Err("Pick a user from the list".into());
    }
    let who = state.who().await;
    let label = device_label(&state, &id).await;
    let upn = crate::users::upn_of(&state, &user_id).await;
    let r = graph::post(
        &state,
        &format!("{BETA}{DEVICES}/{}/users/$ref", seg(&id)),
        &json!({ "@odata.id": format!("{BETA}/users/{user_id}") }),
    )
    .await
    .map(|_| ())
    .map_err(hint);
    audit::record(&app, &who, "Device: change primary user", &label, r.is_ok(), r.as_ref().err().map(|e| e.as_str()).unwrap_or(&format!("New primary user {upn}")));
    r
}

/// Offboarding step: retire the user's personal (BYOD) devices. Company-owned
/// devices are listed but left alone.
pub async fn retire_personal(state: &AppState, uid: &str) -> Res<String> {
    let v = graph::get(state, &format!("/users/{uid}/managedDevices?$select=id,deviceName,managedDeviceOwnerType")).await.map_err(hint)?;
    let devices = v["value"].as_array().cloned().unwrap_or_default();
    if devices.is_empty() {
        return Ok("No Intune devices".into());
    }
    let (personal, company): (Vec<&Value>, Vec<&Value>) = devices.iter().partition(|d| s(d, "managedDeviceOwnerType") == "personal");
    let mut retired = Vec::new();
    let mut failed = Vec::new();
    for d in &personal {
        match graph::post(state, &format!("{DEVICES}/{}/retire", seg(&s(d, "id"))), &json!({})).await {
            Ok(_) => retired.push(s(d, "deviceName")),
            Err(e) => failed.push(format!("{} ({e})", s(d, "deviceName"))),
        }
    }
    let mut msg = if retired.is_empty() { "No personal devices to retire".to_string() } else { format!("Retired {}", retired.join(", ")) };
    if !company.is_empty() {
        msg.push_str(&format!(
            "; company devices left for you to reassign or wipe: {}",
            company.iter().map(|d| s(d, "deviceName")).collect::<Vec<_>>().join(", ")
        ));
    }
    if failed.is_empty() {
        Ok(msg)
    } else {
        Err(format!("{msg}; failed: {}", failed.join(", ")))
    }
}
