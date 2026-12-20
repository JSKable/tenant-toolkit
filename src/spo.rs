//! SharePoint Online admin calls, used to give someone access to a departing
//! user's OneDrive. Graph can't do this: an admin's delegated Graph token only
//! reaches OneDrives the admin already has access to. Instead this adds the
//! delegate as a site collection admin of the OneDrive through the SharePoint
//! admin centre's REST API (the same call as `Set-SPOUser -IsSiteCollectionAdmin`).
//! The signed-in admin needs the SharePoint Administrator or Global Administrator role.

use crate::auth::{self, AuthConfig, Tokens};
use crate::commands::{s, Res};
use crate::graph;
use crate::state::AppState;
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tokio::sync::oneshot;

/// Microsoft Azure CLI: a Microsoft first-party public client that is
/// pre-authorised for SharePoint Online and allows http://localhost redirects.
/// Organisations that signed in with their own app registration use that instead.
pub const SPO_CLIENT_ID: &str = "04b07795-8ddb-461a-bbee-02f9e1bf7b46";

/// The tenant's SharePoint admin host, e.g. `contoso-admin.sharepoint.com`, from
/// the tenant's initial `*.onmicrosoft.com` domain.
async fn admin_host(state: &AppState) -> Res<String> {
    let org = graph::get(state, "/organization?$select=verifiedDomains").await?;
    let initial = org["value"][0]["verifiedDomains"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|d| d["isInitial"] == true)
        .map(|d| s(d, "name"))
        .unwrap_or_default();
    admin_host_for(&initial).ok_or_else(|| "Couldn't work out the tenant's SharePoint address".into())
}

fn admin_host_for(initial_domain: &str) -> Option<String> {
    let prefix = initial_domain.strip_suffix(".onmicrosoft.com")?.to_lowercase();
    (!prefix.is_empty() && !prefix.contains('.')).then(|| format!("{prefix}-admin.sharepoint.com"))
}

/// An access token for the SharePoint admin host, signing in through the browser on first use.
async fn token(app: &AppHandle, state: &AppState, host: &str) -> Res<String> {
    let (cfg, hint) = {
        let mut guard = state.session.lock().await;
        let sess = guard.as_mut().ok_or("Not signed in")?;
        let client_id = if sess.cfg.client_id == auth::DEFAULT_CLIENT_ID { SPO_CLIENT_ID.to_string() } else { sess.cfg.client_id.clone() };
        let cfg = AuthConfig {
            tenant: sess.cfg.tenant.clone(),
            client_id,
            scopes: format!("offline_access https://{host}/.default"),
        };
        if let Some((h, t)) = &sess.spo {
            if h == host && t.expires_at > Instant::now() + Duration::from_secs(120) {
                return Ok(t.access_token.clone());
            }
            if let (true, Some(rt)) = (h == host, t.refresh_token.clone()) {
                if let Ok(t) = auth::refresh(&state.http, &cfg, &rt).await {
                    let at = t.access_token.clone();
                    sess.spo = Some((host.to_string(), t));
                    return Ok(at);
                }
            }
        }
        (cfg, sess.info.user_principal_name.clone())
    };
    if state.quiet {
        return Err("SharePoint Online needs you to sign in".into());
    }
    let _ = app.emit("sharepoint-auth", json!({ "pending": true }));
    let (tx, rx) = oneshot::channel();
    if let Some(old) = state.cancel_login.lock().unwrap().replace(tx) {
        let _ = old.send(());
    }
    let result = auth::interactive_login(&state.http, &cfg, &hint, rx).await;
    state.cancel_login.lock().unwrap().take();
    let _ = app.emit("sharepoint-auth", json!({ "pending": false }));
    let t: Tokens = result.map_err(|e| format!("SharePoint Online sign-in failed: {e}"))?;
    let at = t.access_token.clone();
    if let Some(sess) = state.session.lock().await.as_mut() {
        sess.spo = Some((host.to_string(), t));
    }
    Ok(at)
}

fn spo_error(body: &Value, status: u16) -> String {
    let msg = body["odata.error"]["message"]["value"]
        .as_str()
        .or_else(|| body["error"]["message"]["value"].as_str())
        .or_else(|| body["error"]["message"].as_str())
        .or_else(|| body["error_description"].as_str())
        .unwrap_or("");
    match (msg.is_empty(), status) {
        (_, 401 | 403) => format!(
            "{}You need the SharePoint Administrator or Global Administrator role",
            if msg.is_empty() { String::new() } else { format!("{msg}. ") }
        ),
        (true, _) => format!("SharePoint Online returned HTTP {status}"),
        (false, _) => msg.to_string(),
    }
}

async fn call(app: &AppHandle, state: &AppState, host: &str, path: &str, body: Option<Value>) -> Res<Value> {
    let url = format!("https://{host}{path}");
    for attempt in 0..4u32 {
        let token = token(app, state, host).await?;
        let req = match &body {
            Some(b) => state.http.post(&url).json(b),
            None => state.http.get(&url),
        };
        let resp = req
            .bearer_auth(token)
            .header("Accept", "application/json;odata=nometadata")
            .send()
            .await
            .map_err(|e| format!("Could not reach SharePoint Online: {e}"))?;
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
        return Err(spo_error(&parsed, status));
    }
    Err("SharePoint Online is throttling requests. Try again shortly.".into())
}

fn claim(upn: &str) -> String {
    format!("i:0#.f|membership|{}", upn.to_lowercase())
}

/// The address of someone's OneDrive, or an error if it was never set up.
async fn onedrive_url(app: &AppHandle, state: &AppState, host: &str, upn: &str) -> Res<String> {
    let account = urlencoding::encode(&claim(upn)).replace('\'', "''");
    let p = call(app, state, host, &format!("/_api/SP.UserProfiles.PeopleManager/GetPropertiesFor(accountName=@v)?@v='{account}'"), None).await?;
    let url = s(&p, "PersonalUrl");
    if url.is_empty() || !url.contains("/personal/") {
        return Err(format!("{upn} doesn't have a OneDrive (it was never opened, or it has already been deleted)"));
    }
    Ok(url.trim_end_matches('/').to_string())
}

/// Makes `delegate` a site collection admin of `owner`'s OneDrive. Returns the OneDrive address.
pub async fn grant_onedrive(app: &AppHandle, state: &AppState, owner: &str, delegate: &str) -> Res<String> {
    let host = admin_host(state).await?;
    let url = onedrive_url(app, state, &host, owner).await?;
    call(
        app,
        state,
        &host,
        "/_api/Microsoft.Online.SharePoint.TenantAdministration.Tenant/SetSiteAdmin",
        Some(json!({ "siteUrl": url, "loginName": claim(delegate), "isSiteAdmin": true })),
    )
    .await?;
    Ok(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admin_host_from_initial_domain() {
        assert_eq!(admin_host_for("Contoso.onmicrosoft.com").as_deref(), Some("contoso-admin.sharepoint.com"));
        assert_eq!(admin_host_for("contoso.com"), None);
        assert_eq!(admin_host_for(".onmicrosoft.com"), None);
    }

    #[test]
    fn reads_sharepoint_errors() {
        let b = json!({ "odata.error": { "message": { "value": "Site not found" } } });
        assert_eq!(spo_error(&b, 404), "Site not found");
        assert!(spo_error(&Value::Null, 403).contains("SharePoint Administrator"));
    }
}
