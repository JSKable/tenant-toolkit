//! Single-user actions from the lookup page.

use crate::audit;
use crate::commands::{generate_password_inner, password_ok, s, Res};
use crate::graph::{self, seg};
use crate::state::AppState;
use serde_json::json;
use tauri::{AppHandle, State};

pub(crate) async fn upn_of(state: &AppState, id: &str) -> String {
    graph::get(state, &format!("/users/{}?$select=userPrincipalName", seg(id)))
        .await
        .map(|u| s(&u, "userPrincipalName"))
        .unwrap_or_else(|_| id.to_string())
}

#[tauri::command]
pub async fn set_account_enabled(app: AppHandle, state: State<'_, AppState>, id: String, enabled: bool) -> Res<()> {
    let who = state.who().await;
    let upn = upn_of(&state, &id).await;
    let r = graph::patch(&state, &format!("/users/{}", seg(&id)), &json!({ "accountEnabled": enabled })).await;
    let action = if enabled { "Unblock sign-in" } else { "Block sign-in" };
    audit::record(&app, &who, action, &upn, r.is_ok(), r.as_ref().err().map(|e| e.as_str()).unwrap_or(""));
    r.map(|_| ())
}

/// Returns the password that was set (generated if `password` is empty).
#[tauri::command]
pub async fn reset_password(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    password: String,
    force_change: bool,
) -> Res<String> {
    let password = if password.is_empty() { generate_password_inner() } else { password };
    password_ok(&password)?;
    let who = state.who().await;
    let upn = upn_of(&state, &id).await;
    let body = json!({ "passwordProfile": { "password": password, "forceChangePasswordNextSignIn": force_change } });
    let r = graph::patch(&state, &format!("/users/{}", seg(&id)), &body).await;
    let detail = match &r {
        Ok(_) => format!("Must change at next sign-in: {}", if force_change { "yes" } else { "no" }),
        Err(e) => e.clone(),
    };
    audit::record(&app, &who, "Reset password", &upn, r.is_ok(), &detail);
    r.map(|_| password)
}

/// Profile fields the edit form may change. Values are strings ("" clears them),
/// except businessPhones which is sent as a one-item list.
const EDITABLE: [&str; 14] = [
    "displayName", "givenName", "surname", "jobTitle", "department", "companyName", "officeLocation", "employeeId",
    "mobilePhone", "businessPhones", "streetAddress", "city", "state", "country",
];

#[derive(serde::Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ManagerChange {
    /// None = leave alone, Some("") = remove, Some(id) = set.
    pub manager_id: Option<String>,
}

#[tauri::command]
pub async fn update_user(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    changes: serde_json::Map<String, serde_json::Value>,
    usage_location: Option<String>,
    manager: ManagerChange,
) -> Res<()> {
    let who = state.who().await;
    let upn = upn_of(&state, &id).await;
    let uid = seg(&id);
    let mut body = serde_json::Map::new();
    let mut changed: Vec<String> = Vec::new();
    for (k, v) in changes {
        if !EDITABLE.contains(&k.as_str()) {
            return Err(format!("'{k}' can't be edited here"));
        }
        let text = v.as_str().unwrap_or("").trim().to_string();
        if k == "displayName" && text.is_empty() {
            return Err("Display name can't be empty".into());
        }
        let value = if k == "businessPhones" {
            if text.is_empty() { json!([]) } else { json!([text]) }
        } else if text.is_empty() {
            serde_json::Value::Null
        } else {
            json!(text)
        };
        changed.push(k.clone());
        body.insert(k, value);
    }
    if let Some(ul) = usage_location.map(|u| u.trim().to_uppercase()) {
        if !ul.is_empty() && (ul.len() != 2 || !ul.chars().all(|c| c.is_ascii_alphabetic())) {
            return Err("Usage location must be a 2-letter country code, for example AU".into());
        }
        body.insert("usageLocation".into(), if ul.is_empty() { serde_json::Value::Null } else { json!(ul) });
        changed.push("usageLocation".into());
    }
    let mut result: Res<()> = Ok(());
    if !body.is_empty() {
        result = graph::patch(&state, &format!("/users/{uid}"), &serde_json::Value::Object(body)).await.map(|_| ());
    }
    if result.is_ok() {
        match manager.manager_id.as_deref() {
            Some("") => {
                result = graph::request(&state, reqwest::Method::DELETE, &format!("/users/{uid}/manager/$ref"), None, false)
                    .await
                    .map(|_| ())
                    .or_else(|e| if e.to_lowercase().contains("not found") || e.to_lowercase().contains("does not exist") { Ok(()) } else { Err(e) });
                changed.push("manager (removed)".into());
            }
            Some(mid) => {
                result = graph::request(
                    &state,
                    reqwest::Method::PUT,
                    &format!("/users/{uid}/manager/$ref"),
                    Some(&json!({ "@odata.id": format!("{}/users/{}", graph::GRAPH, mid) })),
                    false,
                )
                .await
                .map(|_| ());
                changed.push("manager".into());
            }
            None => {}
        }
    }
    let detail = match &result {
        Ok(()) => format!("Changed: {}", changed.join(", ")),
        Err(e) => {
            if e.to_lowercase().contains("synchroniz") || e.to_lowercase().contains("on-premises") {
                format!("{e} This account is synced from Active Directory, so most details must be changed there.")
            } else {
                e.clone()
            }
        }
    };
    audit::record(&app, &who, "Edit user details", &upn, result.is_ok(), &detail);
    result.map_err(|_| detail)
}

/// Changes the sign-in name and, optionally, the primary email address
/// (keeping the old one as an alias so mail to it still arrives).
#[tauri::command]
pub async fn rename_user(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    new_upn: String,
    update_email: bool,
    keep_old_alias: bool,
) -> Res<String> {
    let who = state.who().await;
    let new_upn = new_upn.trim().to_lowercase();
    let (local, domain) = new_upn.split_once('@').ok_or("The new username must look like name@domain")?;
    if local.is_empty() || !local.chars().all(|c| c.is_ascii_alphanumeric() || "._-'".contains(c)) {
        return Err("The new username contains characters that aren't allowed".into());
    }
    let domains = crate::commands::verified_domains(&state).await?;
    if !domains.iter().any(|d| d.eq_ignore_ascii_case(domain)) {
        return Err(format!("'{domain}' isn't a verified domain in this tenant"));
    }
    let old = upn_of(&state, &id).await;
    if old.eq_ignore_ascii_case(&new_upn) {
        return Err("That's already their username".into());
    }
    let uid = seg(&id);
    let r = graph::patch(&state, &format!("/users/{uid}"), &json!({ "userPrincipalName": new_upn })).await;
    if let Err(e) = r {
        let msg = if e.to_lowercase().contains("synchroniz") || e.to_lowercase().contains("on-premises") {
            format!("{e} This account is synced from Active Directory; rename it there.")
        } else {
            e
        };
        audit::record(&app, &who, "Rename user", &old, false, &msg);
        return Err(msg);
    }
    let mut detail = format!("Username {old} → {new_upn}");
    if update_email {
        match set_primary_smtp(&app, &state, &id, &old, &new_upn, keep_old_alias).await {
            Ok(m) => detail.push_str(&format!("; {m}")),
            Err(e) => detail.push_str(&format!("; email address not changed: {e}")),
        }
    }
    let ok = !detail.contains("not changed");
    audit::record(&app, &who, "Rename user", &new_upn, ok, &detail);
    Ok(detail)
}

async fn set_primary_smtp(app: &AppHandle, state: &AppState, id: &str, old: &str, new: &str, keep_old: bool) -> Res<String> {
    let v = crate::exo::invoke(app, state, "Get-Mailbox", json!({ "Identity": id })).await?;
    let mbx = if v["value"].is_array() { v["value"][0].clone() } else { v };
    let mut addrs: Vec<String> = mbx["EmailAddresses"]
        .as_array()
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
        .unwrap_or_default();
    if addrs.is_empty() {
        return Err("No mailbox found for this user".into());
    }
    let old_primary = addrs
        .iter()
        .find(|a| a.starts_with("SMTP:"))
        .map(|a| a[5..].to_string())
        .unwrap_or_else(|| old.to_string());
    addrs = addrs
        .into_iter()
        .map(|a| match a.strip_prefix("SMTP:") { Some(rest) => format!("smtp:{rest}"), None => a })
        .filter(|a| !a.eq_ignore_ascii_case(&format!("smtp:{new}")))
        .filter(|a| keep_old || !a.eq_ignore_ascii_case(&format!("smtp:{old_primary}")))
        .collect();
    addrs.insert(0, format!("SMTP:{new}"));
    crate::exo::invoke(app, state, "Set-Mailbox", json!({ "Identity": id, "EmailAddresses": addrs })).await?;
    Ok(if keep_old {
        format!("primary email {new}, {old_primary} kept as an alias")
    } else {
        format!("primary email {new}, {old_primary} removed")
    })
}

#[tauri::command]
pub async fn revoke_sessions(app: AppHandle, state: State<'_, AppState>, id: String) -> Res<()> {
    let who = state.who().await;
    let upn = upn_of(&state, &id).await;
    let r = graph::post(&state, &format!("/users/{}/revokeSignInSessions", seg(&id)), &json!({})).await;
    audit::record(&app, &who, "Revoke sessions", &upn, r.is_ok(), r.as_ref().err().map(|e| e.as_str()).unwrap_or(""));
    r.map(|_| ())
}
