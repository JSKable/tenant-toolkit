//! Searches the tenant's Entra ID audit log ("who removed Bob from that group?").
//! Entra keeps these for 7 days on free tenants and 30 days with P1/P2.

use crate::commands::{is_guid, s, Res};
use crate::graph;
use crate::state::AppState;
use chrono::{Duration as CDuration, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use tauri::State;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditQuery {
    days: u32,
    /// Object the change was made to (user, group, device, app…).
    target_id: Option<String>,
    /// The person who made the change.
    initiator_id: Option<String>,
    /// Exact activity name, e.g. "Remove member from group".
    activity: Option<String>,
    category: Option<String>,
}

fn initiator(v: &Value) -> Value {
    let u = &v["initiatedBy"]["user"];
    let a = &v["initiatedBy"]["app"];
    if !u.is_null() && (!s(u, "userPrincipalName").is_empty() || !s(u, "displayName").is_empty()) {
        json!({ "kind": "user", "id": s(u, "id"), "name": if s(u, "userPrincipalName").is_empty() { s(u, "displayName") } else { s(u, "userPrincipalName") }, "ip": s(u, "ipAddress") })
    } else if !a.is_null() {
        json!({ "kind": "app", "id": s(a, "servicePrincipalId"), "name": s(a, "displayName"), "ip": "" })
    } else {
        json!({ "kind": "unknown", "id": "", "name": "", "ip": "" })
    }
}

#[tauri::command]
pub async fn search_directory_audit(state: State<'_, AppState>, query: AuditQuery) -> Res<Vec<Value>> {
    let since = (Utc::now() - CDuration::days(query.days.clamp(1, 30) as i64)).format("%Y-%m-%dT%H:%M:%SZ");
    let mut parts = vec![format!("activityDateTime ge {since}")];
    if let Some(t) = query.target_id.as_deref().filter(|t| !t.is_empty()) {
        if !is_guid(t) {
            return Err("Pick the user, group or device from the list".into());
        }
        parts.push(format!("targetResources/any(t:t/id eq '{t}')"));
    }
    if let Some(i) = query.initiator_id.as_deref().filter(|i| !i.is_empty()) {
        if !is_guid(i) {
            return Err("Pick who made the change from the list".into());
        }
        parts.push(format!("initiatedBy/user/id eq '{i}'"));
    }
    if let Some(a) = query.activity.as_deref().map(str::trim).filter(|a| !a.is_empty()) {
        parts.push(format!("activityDisplayName eq '{}'", a.replace('\'', "''")));
    }
    if let Some(c) = query.category.as_deref().filter(|c| !c.is_empty()) {
        parts.push(format!("category eq '{}'", c.replace('\'', "''")));
    }
    let path = format!("/auditLogs/directoryAudits?$filter={}&$top=500", urlencoding::encode(&parts.join(" and ")));
    let list = graph::get_all(&state, &path, false, 2000).await.map_err(|e| {
        let l = e.to_lowercase();
        if l.contains("forbidden") || l.contains("authoriz") || l.contains("denied") {
            format!("{e} Reading the audit log needs a role such as Reports Reader, Security Reader or Global Reader.")
        } else {
            e
        }
    })?;
    let mut out: Vec<Value> = list
        .iter()
        .map(|v| {
            let targets: Vec<Value> = v["targetResources"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .iter()
                .map(|t| {
                    let modified: Vec<Value> = t["modifiedProperties"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default()
                        .iter()
                        .map(|m| json!({ "name": s(m, "displayName"), "old": s(m, "oldValue"), "new": s(m, "newValue") }))
                        .collect();
                    let name = if s(t, "userPrincipalName").is_empty() { s(t, "displayName") } else { s(t, "userPrincipalName") };
                    json!({ "id": s(t, "id"), "type": s(t, "type"), "name": name, "modified": modified })
                })
                .collect();
            let details: Vec<Value> = v["additionalDetails"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .iter()
                .map(|d| json!({ "key": s(d, "key"), "value": s(d, "value") }))
                .collect();
            json!({
                "id": s(v, "id"),
                "time": s(v, "activityDateTime"),
                "activity": s(v, "activityDisplayName"),
                "category": s(v, "category"),
                "result": s(v, "result"),
                "reason": s(v, "resultReason"),
                "service": s(v, "loggedByService"),
                "correlationId": s(v, "correlationId"),
                "by": initiator(v),
                "targets": targets,
                "details": details,
            })
        })
        .collect();
    out.sort_by_key(|r| std::cmp::Reverse(s(r, "time")));
    Ok(out)
}
