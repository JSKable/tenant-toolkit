//! Exchange Online admin operations (shared mailbox conversion, automatic
//! replies, GAL visibility, distribution list membership). Graph can't do these
//! for other users' mailboxes, so this calls the Exchange Online admin REST
//! endpoint that the ExchangeOnlineManagement v3 PowerShell module uses.
//! The signed-in admin needs an Exchange admin role.

use crate::auth::{self, AuthConfig, Tokens};
use crate::state::{AppState, Session};
use crate::vault;
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tokio::sync::oneshot;

fn exo_cfg(s: &Session) -> AuthConfig {
    let client_id = if s.cfg.client_id == auth::DEFAULT_CLIENT_ID {
        auth::EXO_CLIENT_ID.to_string()
    } else {
        s.cfg.client_id.clone()
    };
    AuthConfig { tenant: s.cfg.tenant.clone(), client_id, scopes: auth::EXO_SCOPES.into() }
}

fn store(s: &Session, t: &Tokens) {
    if s.remember {
        if let Some(rt) = &t.refresh_token {
            let _ = vault::save(&vault::exo_key(&s.info.profile_id), rt);
        }
    }
}

/// Returns (access token, tenant id, admin UPN), signing in to Exchange on first use.
async fn token(app: &AppHandle, state: &AppState) -> Result<(String, String, String), String> {
    let (cfg, hint) = {
        let mut guard = state.session.lock().await;
        let s = guard.as_mut().ok_or("Not signed in")?;
        let cfg = exo_cfg(s);
        let ids = (s.info.tenant_id.clone(), s.info.user_principal_name.clone());

        if let Some(t) = &s.exo {
            if t.expires_at > Instant::now() + Duration::from_secs(120) {
                return Ok((t.access_token.clone(), ids.0, ids.1));
            }
        }
        let rt = s
            .exo
            .as_ref()
            .and_then(|t| t.refresh_token.clone())
            .or_else(|| if s.remember { vault::load(&vault::exo_key(&s.info.profile_id)) } else { None });
        if let Some(rt) = rt {
            if let Ok(t) = auth::refresh(&state.http, &cfg, &rt).await {
                store(s, &t);
                let at = t.access_token.clone();
                s.exo = Some(t);
                return Ok((at, ids.0, ids.1));
            }
        }
        (cfg, ids.1)
    };

    if state.quiet {
        return Err(SIGN_IN_NEEDED.into());
    }
    // Interactive sign-in for the Exchange resource. The browser normally completes
    // it straight away because the user already has a session there.
    let _ = app.emit("exchange-auth", json!({ "pending": true }));
    let (tx, rx) = oneshot::channel();
    if let Some(old) = state.cancel_login.lock().unwrap().replace(tx) {
        let _ = old.send(());
    }
    let result = auth::interactive_login(&state.http, &cfg, &hint, rx).await;
    state.cancel_login.lock().unwrap().take();
    let _ = app.emit("exchange-auth", json!({ "pending": false }));
    let t = result.map_err(|e| format!("Exchange Online sign-in failed: {e}"))?;

    let mut guard = state.session.lock().await;
    let s = guard.as_mut().ok_or("Not signed in")?;
    store(s, &t);
    let at = t.access_token.clone();
    s.exo = Some(t);
    Ok((at, s.info.tenant_id.clone(), s.info.user_principal_name.clone()))
}

/// What background work gets when Exchange needs an interactive sign-in.
pub const SIGN_IN_NEEDED: &str = "Exchange Online needs you to sign in again";

/// Makes sure there's an Exchange Online token for the current tenant, signing in
/// through the browser if needed, so later background work can run quietly.
pub async fn ensure_signed_in(app: &AppHandle, state: &AppState) -> Result<(), String> {
    token(app, state).await.map(|_| ())
}

/// Whether Exchange Online can be used without a browser sign-in: there's a token
/// from this run, or a remembered one.
#[tauri::command]
pub async fn exchange_signed_in(state: tauri::State<'_, AppState>) -> Result<bool, String> {
    let (has, remembered) = {
        let g = state.session.lock().await;
        match g.as_ref() {
            Some(s) => (s.exo.is_some(), s.remember.then(|| s.info.profile_id.clone())),
            None => return Ok(false),
        }
    };
    Ok(has || remembered.is_some_and(|id| vault::load(&vault::exo_key(&id)).is_some()))
}

fn exo_error(body: &Value, status: u16) -> String {
    let detail = body["error"]["details"][0]["message"].as_str().unwrap_or("");
    let msg = body["error"]["message"].as_str().unwrap_or("");
    let text = if !detail.is_empty() { detail } else if !msg.is_empty() { msg } else { "" };
    if text.is_empty() {
        format!("Exchange Online returned HTTP {status}")
    } else {
        // Exchange prefixes errors with "|Microsoft.Exchange...Exception|"; keep the readable part.
        text.rsplit('|').next().unwrap_or(text).trim().to_string()
    }
}

/// Like `invoke`, but follows `@odata.nextLink` so large results (every mailbox
/// in a tenant) aren't cut off at the first page. Returns all rows.
pub async fn invoke_all(app: &AppHandle, state: &AppState, cmdlet: &str, params: Value) -> Result<Vec<Value>, String> {
    let first = invoke(app, state, cmdlet, params).await?;
    let take = |v: &Value| v["value"].as_array().cloned().unwrap_or_default();
    let mut rows = take(&first);
    let mut next = first["@odata.nextLink"].as_str().map(String::from);
    let mut pages = 0;
    while let Some(url) = next.take() {
        pages += 1;
        if pages > 500 {
            return Err("Exchange Online returned too many pages".into());
        }
        let mut attempt = 0u32;
        let page: Value = loop {
            let (token, _, upn) = token(app, state).await?;
            let resp = state
                .http
                .get(&url)
                .bearer_auth(token)
                .header("X-ResponseFormat", "json")
                .header("X-AnchorMailbox", format!("UPN:{upn}"))
                .header("X-ClientApplication", "TenantToolkit")
                .send()
                .await
                .map_err(|e| format!("Could not reach Exchange Online: {e}"))?;
            let status = resp.status().as_u16();
            if matches!(status, 429 | 503) && attempt < 4 {
                attempt += 1;
                tokio::time::sleep(Duration::from_secs(2u64.pow(attempt))).await;
                continue;
            }
            let text = resp.text().await.unwrap_or_default();
            let parsed: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
            if !(200..300).contains(&status) {
                return Err(format!("Exchange Online stopped part-way through the results: {}", exo_error(&parsed, status)));
            }
            break parsed;
        };
        rows.extend(take(&page));
        next = page["@odata.nextLink"].as_str().map(String::from);
    }
    Ok(rows)
}

/// Runs one Exchange Online cmdlet, e.g. `invoke(app, state, "Set-Mailbox", json!({"Identity": upn, "Type": "Shared"}))`.
pub async fn invoke(app: &AppHandle, state: &AppState, cmdlet: &str, params: Value) -> Result<Value, String> {
    let body = json!({ "CmdletInput": { "CmdletName": cmdlet, "Parameters": params } });
    for attempt in 0..4u32 {
        let (token, tenant_id, upn) = token(app, state).await?;
        let resp = state
            .http
            .post(format!("https://outlook.office365.com/adminapi/beta/{tenant_id}/InvokeCommand"))
            .bearer_auth(token)
            .header("X-ResponseFormat", "json")
            .header("X-AnchorMailbox", format!("UPN:{upn}"))
            .header("X-ClientApplication", "TenantToolkit")
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("Could not reach Exchange Online: {e}"))?;
        let status = resp.status().as_u16();
        if matches!(status, 429 | 503) {
            tokio::time::sleep(Duration::from_secs(2u64.pow(attempt + 1))).await;
            continue;
        }
        let text = resp.text().await.unwrap_or_default();
        let parsed: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        if (200..300).contains(&status) {
            return Ok(parsed);
        }
        if status == 401 || status == 403 {
            return Err(format!(
                "{} (you need an Exchange admin role such as Exchange Administrator)",
                exo_error(&parsed, status)
            ));
        }
        return Err(exo_error(&parsed, status));
    }
    Err("Exchange Online is throttling requests. Try again shortly.".into())
}
