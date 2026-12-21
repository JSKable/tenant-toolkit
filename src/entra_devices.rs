//! Stale Entra ID device records: devices that haven't signed in for a while, with
//! bulk disable, enable and delete. Records that are synced from AD, registered for
//! Autopilot or managed by Intune are left alone, because changing them here breaks
//! something elsewhere (they come back, re-imaging fails, or Intune loses the device).

use crate::audit;
use crate::commands::{s, Res};
use crate::graph::{self, seg, BatchItem};
use crate::state::AppState;
use chrono::{DateTime, Utc};
use serde_json::{json, Value};
use tauri::{AppHandle, State};

const SELECT: &str = "id,deviceId,displayName,operatingSystem,operatingSystemVersion,approximateLastSignInDateTime,accountEnabled,\
trustType,isManaged,isCompliant,registrationDateTime,onPremisesSyncEnabled,physicalIds,managementType,profileType";

/// Marker the UI looks for to offer approving the permission these changes need.
pub const NEEDS_PERMISSION: &str = "NEEDS_PERMISSION:Directory.AccessAsUser.All";

/// Why a record shouldn't be changed from here, if it shouldn't.
fn protected(d: &Value) -> Option<&'static str> {
    if d["onPremisesSyncEnabled"] == true {
        Some("Synced from on-premises AD: disable or delete it in Active Directory, or it comes back")
    } else if d["physicalIds"].as_array().is_some_and(|a| a.iter().any(|x| x.as_str().is_some_and(|p| p.starts_with("[ZTDID]")))) {
        Some("Registered for Autopilot: remove the Autopilot registration first, or the device can't be set up again")
    } else if d["isManaged"] == true {
        Some("Managed by Intune: retire or delete it in Intune (Devices) instead")
    } else {
        None
    }
}

fn join_type(t: &str) -> &'static str {
    match t {
        "AzureAd" => "Entra joined",
        "ServerAd" => "Hybrid joined",
        "Workplace" => "Entra registered",
        _ => "Unknown",
    }
}

fn days_since(when: &str, now: DateTime<Utc>) -> Option<i64> {
    DateTime::parse_from_rfc3339(when).ok().map(|d| (now - d.with_timezone(&Utc)).num_days())
}

fn row(d: &Value, now: DateTime<Utc>) -> Value {
    let last = s(d, "approximateLastSignInDateTime");
    let idle = days_since(&last, now).or_else(|| days_since(&s(d, "registrationDateTime"), now));
    json!({
        "id": s(d, "id"), "deviceId": s(d, "deviceId"), "displayName": s(d, "displayName"),
        "os": format!("{} {}", s(d, "operatingSystem"), s(d, "operatingSystemVersion")).trim().to_string(),
        "lastSignIn": last, "registered": s(d, "registrationDateTime"), "idleDays": idle,
        "enabled": d["accountEnabled"] != false, "join": join_type(&s(d, "trustType")),
        "managed": d["isManaged"] == true, "compliant": d["isCompliant"],
        "protected": protected(d),
    })
}

/// Entra device records that haven't signed in for `days` days or more (or never, and
/// were registered that long ago), oldest first.
#[tauri::command]
pub async fn stale_entra_devices(state: State<'_, AppState>, days: i64) -> Res<Value> {
    let all = graph::get_all(&state, &format!("/devices?$select={SELECT}&$top=999"), false, 200_000).await?;
    let now = Utc::now();
    let mut rows: Vec<Value> = all.iter().map(|d| row(d, now)).filter(|r| r["idleDays"].as_i64().is_some_and(|n| n >= days)).collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r["idleDays"].as_i64().unwrap_or(0)));
    Ok(json!({ "rows": rows, "total": all.len() }))
}

/// Disables, enables or deletes device records (by object id). Each record is read again
/// first, and protected ones are skipped. Returns one result per id.
#[tauri::command]
pub async fn entra_device_action(app: AppHandle, state: State<'_, AppState>, ids: Vec<String>, action: String) -> Res<Vec<Value>> {
    if !matches!(action.as_str(), "disable" | "enable" | "delete") {
        return Err(format!("Unknown action '{action}'"));
    }
    let st: &AppState = &state;
    let who = st.who().await;
    let reads = graph::batch(st, ids.iter().map(|id| BatchItem::get(format!("/devices/{}?$select={SELECT}", seg(id)))).collect(), |_| {}).await;
    let mut out: Vec<Value> = Vec::new();
    let mut todo: Vec<(String, String)> = Vec::new();
    for (id, r) in ids.iter().zip(reads) {
        if !r.ok() {
            out.push(json!({ "id": id, "name": "", "ok": false, "message": if r.status == 404 { "Already gone".to_string() } else { r.error() } }));
            continue;
        }
        let name = s(&r.body, "displayName");
        if let Some(why) = protected(&r.body) {
            out.push(json!({ "id": id, "name": name, "ok": false, "skipped": true, "message": format!("Skipped: {why}") }));
            continue;
        }
        todo.push((id.clone(), name));
    }
    let items = todo
        .iter()
        .map(|(id, _)| match action.as_str() {
            "delete" => BatchItem::delete(format!("/devices/{}", seg(id))),
            other => BatchItem::patch(format!("/devices/{}", seg(id)), json!({ "accountEnabled": other == "enable" })),
        })
        .collect();
    let results = graph::batch(st, items, |_| {}).await;
    if !results.is_empty() && results.iter().all(|r| !r.ok() && crate::session::missing_permission(&r.error())) {
        return Err(NEEDS_PERMISSION.into());
    }
    let label = match action.as_str() {
        "delete" => "Delete Entra device",
        "disable" => "Disable Entra device",
        _ => "Enable Entra device",
    };
    for ((id, name), r) in todo.iter().zip(results) {
        let ok = r.ok() || (action == "delete" && r.status == 404);
        let message = if ok {
            match action.as_str() {
                "delete" => "Deleted",
                "disable" => "Disabled",
                _ => "Enabled",
            }
            .to_string()
        } else {
            r.error()
        };
        audit::record(&app, &who, label, name, ok, &message);
        out.push(json!({ "id": id, "name": name, "ok": ok, "message": message }));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protects_synced_autopilot_and_intune_records() {
        assert!(protected(&json!({ "onPremisesSyncEnabled": true })).unwrap().contains("Active Directory"));
        assert!(protected(&json!({ "physicalIds": ["[USER-GID]:x", "[ZTDID]:abc"] })).unwrap().contains("Autopilot"));
        assert!(protected(&json!({ "isManaged": true })).unwrap().contains("Intune"));
        assert!(protected(&json!({ "isManaged": false, "physicalIds": ["[GID]:x"] })).is_none());
    }

    #[test]
    fn idle_days_fall_back_to_registration() {
        let now = DateTime::parse_from_rfc3339("2026-12-21T00:00:00Z").unwrap().with_timezone(&Utc);
        let r = row(&json!({ "approximateLastSignInDateTime": "2026-09-01T00:00:00Z", "trustType": "Workplace" }), now);
        assert_eq!(r["idleDays"], 111);
        assert_eq!(r["join"], "Entra registered");
        let r = row(&json!({ "registrationDateTime": "2026-12-01T00:00:00Z" }), now);
        assert_eq!(r["idleDays"], 20);
    }
}
