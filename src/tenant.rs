//! Tenant-level views: overview dashboard, Microsoft 365 service health and
//! message center, and the recycle bin (deleted users and groups).

use crate::audit;
use crate::commands::{s, Res};
use crate::graph::{self, seg};
use crate::state::AppState;
use chrono::{Duration as CDuration, Utc};
use reqwest::Method;
use serde_json::{json, Value};
use tauri::{AppHandle, State};

fn split<T>(r: Result<T, String>) -> (Option<T>, Value) {
    match r {
        Ok(v) => (Some(v), Value::Null),
        Err(e) => (None, Value::String(e)),
    }
}

/// Licences, admin roles, Secure Score, user counts and inactive accounts.
#[tauri::command]
pub async fn tenant_overview(state: State<'_, AppState>) -> Res<Value> {
    let st: &AppState = &state;
    let cutoff = (Utc::now() - CDuration::days(90)).format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let p_inactive = format!(
        "/users?$filter={}&$select=id,displayName,userPrincipalName,accountEnabled,userType,assignedLicenses,signInActivity,createdDateTime&$top=999",
        urlencoding::encode(&format!("signInActivity/lastSignInDateTime le {cutoff}"))
    );
    let (skus, roles, score, total, guests, inactive) = tokio::join!(
        graph::get(st, "/subscribedSkus"),
        graph::get(st, "/directoryRoles?$expand=members($select=id,displayName,userPrincipalName)"),
        graph::get(st, "/security/secureScores?$top=1"),
        graph::get_eventual(st, "/users/$count"),
        graph::get_eventual(st, "/users/$count?$filter=userType%20eq%20'Guest'"),
        graph::get_all(st, &p_inactive, false, 2000),
    );

    let (skus, skus_note) = split(skus);
    let licences: Vec<Value> = skus
        .and_then(|v| v["value"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter(|k| s(k, "appliesTo") == "User")
        .map(|k| {
            let enabled = k["prepaidUnits"]["enabled"].as_i64().unwrap_or(0);
            let consumed = k["consumedUnits"].as_i64().unwrap_or(0);
            json!({
                "skuId": s(k, "skuId"), "skuPartNumber": s(k, "skuPartNumber"), "status": s(k, "capabilityStatus"),
                "enabled": enabled, "consumed": consumed, "unused": (enabled - consumed).max(0),
                "suspended": k["prepaidUnits"]["suspended"], "warning": k["prepaidUnits"]["warning"],
            })
        })
        .collect();

    let (roles, roles_note) = split(roles);
    let mut roles: Vec<Value> = roles
        .and_then(|v| v["value"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .map(|r| {
            let members: Vec<Value> = r["members"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .iter()
                .map(|m| json!({ "id": s(m, "id"), "displayName": s(m, "displayName"), "userPrincipalName": s(m, "userPrincipalName") }))
                .collect();
            json!({ "name": s(r, "displayName"), "members": members })
        })
        .filter(|r| r["members"].as_array().map(|m| !m.is_empty()).unwrap_or(false))
        .collect();
    roles.sort_by_key(|r| (r["name"] != "Global Administrator", r["name"].as_str().unwrap_or("").to_string()));

    let (score, score_note) = split(score);
    let score = score.and_then(|v| v["value"].get(0).cloned()).map(|sc| {
        let avg = sc["averageComparativeScores"]
            .as_array()
            .and_then(|a| a.iter().find(|x| s(x, "basis") == "AllTenants"))
            .and_then(|x| x["averageScore"].as_f64());
        json!({ "current": sc["currentScore"], "max": sc["maxScore"], "date": sc["createdDateTime"], "average": avg })
    });

    let (inactive, inactive_note) = split(inactive);
    let mut inactive: Vec<Value> = inactive
        .unwrap_or_default()
        .iter()
        .map(|u| json!({
            "id": s(u, "id"), "displayName": s(u, "displayName"), "userPrincipalName": s(u, "userPrincipalName"),
            "enabled": u["accountEnabled"], "guest": s(u, "userType") == "Guest",
            "licences": u["assignedLicenses"].as_array().map(|a| a.len()).unwrap_or(0),
            "lastSignIn": u["signInActivity"]["lastSignInDateTime"],
        }))
        .collect();
    inactive.sort_by_key(|u| u["lastSignIn"].as_str().unwrap_or("").to_string());

    Ok(json!({
        "licences": licences, "licencesNote": skus_note,
        "roles": roles, "rolesNote": roles_note,
        "secureScore": score, "secureScoreNote": score_note,
        "users": total.ok(), "guests": guests.ok(),
        "inactive": inactive, "inactiveNote": inactive_note,
    }))
}

/// Every account in the tenant with last sign-in and mailbox type, for access
/// reviews. Sign-in data needs Entra ID P1/P2; mailbox type needs an Exchange
/// admin role. Either can be missing, in which case the result says why.
#[tauri::command]
pub async fn users_report(app: AppHandle, state: State<'_, AppState>, include_mailboxes: bool, include_deleted: Option<bool>) -> Res<Value> {
    use std::collections::HashMap;
    let st: &AppState = &state;
    const BASE: &str = "id,userPrincipalName,displayName,mail,accountEnabled,userType,createdDateTime,assignedLicenses,onPremisesSyncEnabled,onPremisesSamAccountName";
    let with_signin = format!("/users?$select={BASE},signInActivity&$top=999");
    let (users, signin_note) = match graph::get_all(st, &with_signin, false, 100_000).await {
        Ok(u) => (u, Value::Null),
        Err(e) => {
            // Without P1 (or the reports permission) signInActivity makes the whole query fail.
            let u = graph::get_all(st, &format!("/users?$select={BASE}&$top=999"), false, 100_000).await?;
            (u, Value::String(format!("Last sign-in isn't available: {e} (it needs Entra ID P1 or P2).")))
        }
    };

    let (mailboxes, mailbox_note): (HashMap<String, String>, Value) = if include_mailboxes {
        match crate::exo::invoke_all(&app, st, "Get-Mailbox", json!({ "ResultSize": "Unlimited" })).await {
            Ok(list) => (
                list.iter()
                    .filter_map(|m| {
                        let id = m["ExternalDirectoryObjectId"].as_str()?.to_lowercase();
                        Some((id, m["RecipientTypeDetails"].as_str().unwrap_or("").to_string()))
                    })
                    .collect(),
                Value::Null,
            ),
            Err(e) => (HashMap::new(), Value::String(format!("Mailbox type isn't available: {e}"))),
        }
    } else {
        (HashMap::new(), Value::Null)
    };
    let have_mbx = include_mailboxes && mailbox_note.is_null();

    let latest = |a: &Value, b: &Value| -> Value {
        match (a.as_str(), b.as_str()) {
            (Some(x), Some(y)) => Value::String(if x >= y { x } else { y }.to_string()),
            (Some(x), None) => Value::String(x.to_string()),
            (None, Some(y)) => Value::String(y.to_string()),
            _ => Value::Null,
        }
    };
    let mut rows: Vec<Value> = users
        .iter()
        .map(|u| {
            let si = &u["signInActivity"];
            let id = s(u, "id").to_lowercase();
            json!({
                "userPrincipalName": s(u, "userPrincipalName"),
                "displayName": s(u, "displayName"),
                "mail": s(u, "mail"),
                "status": user_status(u),
                "deleted": Value::Null,
                "enabled": u["accountEnabled"],
                "userType": s(u, "userType"),
                "created": u["createdDateTime"],
                "licensed": u["assignedLicenses"].as_array().map(|a| !a.is_empty()).unwrap_or(false),
                "synced": u["onPremisesSyncEnabled"].as_bool().unwrap_or(false),
                "samAccountName": s(u, "onPremisesSamAccountName"),
                "lastSignIn": si["lastSignInDateTime"],
                "lastNonInteractive": si["lastNonInteractiveSignInDateTime"],
                "lastAnySignIn": latest(&si["lastSignInDateTime"], &si["lastNonInteractiveSignInDateTime"]),
                "mailboxType": if have_mbx { mailboxes.get(&id).cloned().unwrap_or_else(|| "None".into()) } else { String::new() },
            })
        })
        .collect();

    // Offboarded accounts that were deleted are only in the recycle bin, for 30 days.
    let mut deleted_note = Value::Null;
    if include_deleted.unwrap_or(false) {
        let path = "/directory/deletedItems/microsoft.graph.user?$select=id,displayName,userPrincipalName,mail,userType,createdDateTime,deletedDateTime,onPremisesSyncEnabled,onPremisesSamAccountName&$top=999";
        match graph::get_all(st, path, false, 20_000).await {
            Ok(list) => rows.extend(list.iter().map(|u| {
                json!({
                    "userPrincipalName": clean_upn(&s(u, "id"), &s(u, "userPrincipalName")),
                    "displayName": s(u, "displayName"),
                    "mail": s(u, "mail"),
                    "status": "Deleted",
                    "deleted": u["deletedDateTime"],
                    "enabled": false,
                    "userType": s(u, "userType"),
                    "created": u["createdDateTime"],
                    "licensed": false,
                    "synced": u["onPremisesSyncEnabled"].as_bool().unwrap_or(false),
                    "samAccountName": s(u, "onPremisesSamAccountName"),
                    "lastSignIn": Value::Null, "lastNonInteractive": Value::Null, "lastAnySignIn": Value::Null,
                    "mailboxType": if have_mbx { "None" } else { "" },
                })
            })),
            Err(e) => deleted_note = Value::String(format!("Deleted users aren't included: {e}")),
        }
    }
    rows.sort_by_key(|r| r["userPrincipalName"].as_str().unwrap_or("").to_lowercase());
    let who = state.who().await;
    crate::audit::record(&app, &who, "Export users report", &who.tenant_name, true, &format!("{} accounts", rows.len()));
    Ok(json!({ "rows": rows, "signInNote": signin_note, "mailboxNote": mailbox_note, "deletedNote": deleted_note }))
}

/// "Active" or "Blocked" (sign-in disabled, the usual first offboarding step).
fn user_status(u: &Value) -> &'static str {
    if u["accountEnabled"].as_bool().unwrap_or(true) { "Active" } else { "Blocked" }
}

fn health_hint(e: String) -> String {
    let l = e.to_lowercase();
    if l.contains("forbidden") || l.contains("authoriz") || l.contains("denied") {
        format!("{e} Service health needs a role such as Service Support Administrator, Global Reader or Helpdesk Administrator.")
    } else {
        e
    }
}

/// Service status per workload, open incidents and advisories, and recent message center posts.
#[tauri::command]
pub async fn service_health(state: State<'_, AppState>) -> Res<Value> {
    let st: &AppState = &state;
    let (overview, issues, messages) = tokio::join!(
        graph::get(st, "/admin/serviceAnnouncement/healthOverviews?$select=id,service,status"),
        graph::get_all(st, "/admin/serviceAnnouncement/issues?$filter=isResolved%20eq%20false&$top=100", false, 300),
        graph::get(st, "/admin/serviceAnnouncement/messages?$top=30&$orderby=lastModifiedDateTime%20desc"),
    );
    let overview = overview.map_err(health_hint)?;
    let services: Vec<Value> = overview["value"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|o| json!({ "id": s(o, "id"), "service": s(o, "service"), "status": s(o, "status") }))
        .collect();
    let (issues, issues_note) = split(issues);
    let mut issues: Vec<Value> = issues
        .unwrap_or_default()
        .iter()
        .map(|i| json!({
            "id": s(i, "id"), "title": s(i, "title"), "service": s(i, "service"), "status": s(i, "status"),
            "classification": s(i, "classification"), "feature": s(i, "feature"), "impact": s(i, "impactDescription"),
            "start": i["startDateTime"], "updated": i["lastModifiedDateTime"],
        }))
        .collect();
    issues.sort_by_key(|i| std::cmp::Reverse(s(i, "updated")));
    let (messages, messages_note) = split(messages);
    let messages: Vec<Value> = messages
        .and_then(|v| v["value"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .map(|m| json!({
            "id": s(m, "id"), "title": s(m, "title"), "category": s(m, "category"), "severity": s(m, "severity"),
            "major": m["isMajorChange"], "services": m["services"], "start": m["startDateTime"],
            "actionBy": m["actionRequiredByDateTime"], "updated": m["lastModifiedDateTime"], "body": m["body"]["content"],
        }))
        .collect();
    Ok(json!({ "services": services, "issues": issues, "issuesNote": issues_note, "messages": messages, "messagesNote": messages_note }))
}

/// Full history of one incident or advisory.
#[tauri::command]
pub async fn service_issue(state: State<'_, AppState>, id: String) -> Res<Value> {
    let i = graph::get(&state, &format!("/admin/serviceAnnouncement/issues/{}", seg(&id))).await.map_err(health_hint)?;
    let mut posts: Vec<Value> = i["posts"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|p| json!({ "time": p["createdDateTime"], "type": s(p, "postType"), "content": p["description"]["content"] }))
        .collect();
    posts.sort_by_key(|p| std::cmp::Reverse(s(p, "time")));
    Ok(json!({
        "id": s(&i, "id"), "title": s(&i, "title"), "service": s(&i, "service"), "status": s(&i, "status"),
        "classification": s(&i, "classification"), "impact": s(&i, "impactDescription"), "start": i["startDateTime"],
        "end": i["endDateTime"], "posts": posts,
    }))
}

// ---------------------------------------------------------------- recycle bin

/// Deleted users get their object ID (without dashes) prefixed to the UPN.
fn clean_upn(id: &str, upn: &str) -> String {
    let prefix = id.replace('-', "");
    upn.strip_prefix(&prefix).unwrap_or(upn).to_string()
}

#[tauri::command]
pub async fn list_deleted(state: State<'_, AppState>) -> Res<Value> {
    let st: &AppState = &state;
    let (users, groups) = tokio::join!(
        graph::get_all(st, "/directory/deletedItems/microsoft.graph.user?$select=id,displayName,userPrincipalName,mail,jobTitle,deletedDateTime&$top=999", false, 5000),
        graph::get_all(st, "/directory/deletedItems/microsoft.graph.group?$select=id,displayName,mail,description,groupTypes,mailEnabled,securityEnabled,deletedDateTime&$top=999", false, 5000),
    );
    let users: Vec<Value> = users?
        .iter()
        .map(|u| {
            let id = s(u, "id");
            json!({ "id": id, "kind": "user", "displayName": s(u, "displayName"), "detail": clean_upn(&id, &s(u, "userPrincipalName")),
                "extra": s(u, "jobTitle"), "deleted": u["deletedDateTime"] })
        })
        .collect();
    let groups: Vec<Value> = groups
        .unwrap_or_default()
        .iter()
        .map(|g| {
            let unified = g["groupTypes"].as_array().map(|t| t.iter().any(|x| x == "Unified")).unwrap_or(false);
            json!({ "id": s(g, "id"), "kind": "group", "displayName": s(g, "displayName"), "detail": s(g, "mail"),
                "extra": if unified { "Microsoft 365 group" } else if g["securityEnabled"] == true { "Security group" } else { "Group" },
                "deleted": g["deletedDateTime"] })
        })
        .collect();
    Ok(json!({ "users": users, "groups": groups }))
}

#[tauri::command]
pub async fn restore_deleted(app: AppHandle, state: State<'_, AppState>, id: String, label: String) -> Res<String> {
    let who = state.who().await;
    let r = graph::post(&state, &format!("/directory/deletedItems/{}/restore", seg(&id)), &json!({}))
        .await
        .map(|v| {
            let upn = s(&v, "userPrincipalName");
            if upn.is_empty() { format!("Restored {}", s(&v, "displayName")) } else { format!("Restored as {upn}") }
        })
        .map_err(|e| {
            if e.to_lowercase().contains("proxy") || e.to_lowercase().contains("conflict") || e.to_lowercase().contains("already") {
                format!("{e} Another object is now using the same username or email address; rename or remove it first.")
            } else {
                e
            }
        });
    audit::record(&app, &who, "Restore deleted item", &label, r.is_ok(), &match &r { Ok(m) => m.clone(), Err(e) => e.clone() });
    r
}

#[tauri::command]
pub async fn purge_deleted(app: AppHandle, state: State<'_, AppState>, id: String, label: String) -> Res<()> {
    let who = state.who().await;
    let r = graph::request(&state, Method::DELETE, &format!("/directory/deletedItems/{}", seg(&id)), None, false).await.map(|_| ());
    audit::record(&app, &who, "Permanently delete", &label, r.is_ok(), r.as_ref().err().map(|e| e.as_str()).unwrap_or("Removed from the recycle bin"));
    r
}

// ---------------------------------------------------------------- Autopilot

const AUTOPILOT: &str = "/deviceManagement/windowsAutopilotDeviceIdentities";

#[tauri::command]
pub async fn list_autopilot(state: State<'_, AppState>) -> Res<Vec<Value>> {
    let list = graph::get_all(&state, &format!("{AUTOPILOT}?$top=500"), false, 10_000).await.map_err(|e| {
        if e.to_lowercase().contains("forbidden") || e.to_lowercase().contains("authoriz") {
            format!("{e} Autopilot needs the Intune Administrator role.")
        } else {
            e
        }
    })?;
    let mut out: Vec<Value> = list
        .iter()
        .map(|d| json!({
            "id": s(d, "id"), "serialNumber": s(d, "serialNumber"), "model": s(d, "model"), "manufacturer": s(d, "manufacturer"),
            "groupTag": s(d, "groupTag"), "orderId": s(d, "purchaseOrderIdentifier"), "enrollmentState": s(d, "enrollmentState"),
            "lastContacted": d["lastContactedDateTime"], "userPrincipalName": s(d, "userPrincipalName"),
            "displayName": s(d, "displayName"), "aadDeviceId": s(d, "azureActiveDirectoryDeviceId"), "managedDeviceId": s(d, "managedDeviceId"),
        }))
        .collect();
    out.sort_by_key(|d| d["serialNumber"].as_str().unwrap_or("").to_string());
    Ok(out)
}

#[tauri::command]
pub async fn update_autopilot(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    group_tag: String,
    user_principal_name: String,
    display_name: String,
) -> Res<()> {
    let who = state.who().await;
    let current = graph::get(&state, &format!("{AUTOPILOT}/{}", seg(&id))).await?;
    let serial = s(&current, "serialNumber");
    let upn = user_principal_name.trim().to_string();
    let r: Res<()> = async {
        graph::post(
            &state,
            &format!("{AUTOPILOT}/{}/updateDeviceProperties", seg(&id)),
            &json!({ "groupTag": group_tag.trim(), "displayName": display_name.trim(), "userPrincipalName": upn, "addressableUserName": "" }),
        )
        .await?;
        if upn.is_empty() && !s(&current, "userPrincipalName").is_empty() {
            graph::post(&state, &format!("{AUTOPILOT}/{}/unassignUserFromDevice", seg(&id)), &json!({})).await?;
        }
        Ok(())
    }
    .await;
    let detail = match &r {
        Ok(()) => format!("Group tag '{}', user '{}', name '{}'", group_tag.trim(), upn, display_name.trim()),
        Err(e) => e.clone(),
    };
    audit::record(&app, &who, "Update Autopilot device", &format!("Serial {serial}"), r.is_ok(), &detail);
    r
}

#[tauri::command]
pub async fn delete_autopilot(app: AppHandle, state: State<'_, AppState>, id: String, serial: String) -> Res<()> {
    let who = state.who().await;
    let r = graph::request(&state, Method::DELETE, &format!("{AUTOPILOT}/{}", seg(&id)), None, false).await.map(|_| ()).map_err(|e| {
        if e.to_lowercase().contains("enrolled") || e.to_lowercase().contains("managed") {
            format!("{e} Delete the device from Intune first.")
        } else {
            e
        }
    });
    audit::record(&app, &who, "Delete Autopilot device", &format!("Serial {serial}"), r.is_ok(), r.as_ref().err().map(|e| e.as_str()).unwrap_or("Removed from Autopilot"));
    r
}

#[cfg(test)]
mod tests {
    #[test]
    fn deleted_upn_prefix() {
        assert_eq!(
            super::clean_upn("1a2b3c4d-0000-1111-2222-333344445555", "1a2b3c4d000011112222333344445555megan@contoso.com"),
            "megan@contoso.com"
        );
        assert_eq!(super::clean_upn("x", "megan@contoso.com"), "megan@contoso.com");
    }

    #[test]
    fn status_from_sign_in_flag() {
        use serde_json::json;
        assert_eq!(super::user_status(&json!({ "accountEnabled": true })), "Active");
        assert_eq!(super::user_status(&json!({ "accountEnabled": false })), "Blocked");
    }
}
