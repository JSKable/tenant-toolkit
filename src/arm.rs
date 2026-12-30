//! Azure Resource Manager (`management.azure.com`): a delegated token with its own browser
//! sign-in, requests with throttling retries, and paging. Only `respond` changes anything.

use crate::auth::{self, AuthConfig, Tokens};
use crate::commands::Res;
use crate::state::AppState;
use reqwest::Method;
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tokio::sync::oneshot;

pub(crate) const ARM: &str = "https://management.azure.com";

/// An access token for Azure Resource Manager, signing in through the browser on first use.
pub(crate) async fn token(app: &AppHandle, state: &AppState) -> Res<String> {
    let (cfg, hint, profile) = {
        let mut guard = state.session.lock().await;
        let sess = guard.as_mut().ok_or("Not signed in")?;
        // The built-in client is the Azure CLI, which is pre-authorised for Azure.
        let own = sess.cfg.client_id != auth::DEFAULT_CLIENT_ID;
        let cfg = AuthConfig {
            tenant: sess.cfg.tenant.clone(),
            client_id: if own { sess.cfg.client_id.clone() } else { crate::spo::SPO_CLIENT_ID.to_string() },
            scopes: format!("offline_access {ARM}/{}", if own { "user_impersonation" } else { ".default" }),
        };
        if let Some(t) = &sess.arm {
            if t.expires_at > Instant::now() + Duration::from_secs(120) {
                return Ok(t.access_token.clone());
            }
            if let Some(rt) = t.refresh_token.clone() {
                if let Ok(t) = auth::refresh(&state.http, &cfg, &rt).await {
                    let at = t.access_token.clone();
                    sess.arm = Some(t);
                    return Ok(at);
                }
            }
        }
        (cfg, sess.info.user_principal_name.clone(), sess.info.profile_id.clone())
    };
    if state.quiet {
        return Err("Azure needs you to sign in".into());
    }
    let _ = app.emit("azure-auth", json!({ "pending": true }));
    let (tx, rx) = oneshot::channel();
    if let Some(old) = state.cancel_login.lock().unwrap().replace(tx) {
        let _ = old.send(());
    }
    let result = auth::interactive_login(&state.http, &cfg, &hint, rx).await;
    state.cancel_login.lock().unwrap().take();
    let _ = app.emit("azure-auth", json!({ "pending": false }));
    let t: Tokens = result?;
    let at = t.access_token.clone();
    // The tenant on screen may have changed while the browser was open: the token stays
    // with the tenant it was issued for.
    let mut cur = state.session.lock().await;
    if let Some(sess) = cur.as_mut().filter(|x| x.info.profile_id == profile) {
        sess.arm = Some(t);
    } else if let Some(sess) = state.parked.lock().await.get_mut(&profile) {
        sess.arm = Some(t);
    }
    Ok(at)
}

/// A failed Azure request: the HTTP status (0 if there was no answer) and Azure's message.
#[derive(Debug, Clone)]
pub(crate) struct ArmError(pub u16, pub String);

impl ArmError {
    /// Why something is missing, for the report.
    pub(crate) fn reason(&self, needs: &str) -> String {
        match self.0 {
            401 | 403 => format!("Your account isn't allowed to see this. It needs {needs}."),
            429 => "Azure limited the app's requests. Run the report again in a few minutes.".into(),
            _ if self.1.is_empty() => format!("Azure returned error {}.", self.0),
            _ => format!("Azure said: {}", self.1),
        }
    }
}

/// Follow-up links are only followed on Azure's own host, as the token goes with them.
pub(crate) fn is_arm_url(url: &str) -> bool {
    url.starts_with("https://management.azure.com/")
}

pub(crate) async fn arm_get(app: &AppHandle, state: &AppState, url: &str) -> Result<Value, ArmError> {
    arm_raw(app, state, url).await.map(|t| serde_json::from_str(&t).unwrap_or(Value::Null))
}

/// The body of a successful answer exactly as Azure sent it.
pub(crate) async fn arm_raw(app: &AppHandle, state: &AppState, url: &str) -> Result<String, ArmError> {
    arm_send(app, state, Method::GET, url, None).await
}

/// Any request. Only used for things that are safe to repeat, because it retries.
pub(crate) async fn arm_send(app: &AppHandle, state: &AppState, method: Method, url: &str, body: Option<&Value>) -> Result<String, ArmError> {
    let mut attempt = 0u32;
    loop {
        let token = token(app, state).await.map_err(|e| ArmError(0, e))?;
        let mut rb = state.http.request(method.clone(), url).bearer_auth(token);
        rb = match body {
            Some(b) => rb.json(b),
            // Azure refuses a POST that doesn't say its body is empty.
            None if method == Method::POST => rb.body(""),
            None => rb,
        };
        let resp = rb.send().await.map_err(|e| ArmError(0, format!("Could not reach Azure: {e}")))?;
        let status = resp.status().as_u16();
        if matches!(status, 429 | 502 | 503 | 504) && attempt < 3 {
            attempt += 1;
            let asked = resp.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok());
            tokio::time::sleep(Duration::from_secs(asked.unwrap_or(3 * 2u64.pow(attempt)).clamp(1, 60))).await;
            continue;
        }
        let text = resp.text().await.map_err(|e| ArmError(0, format!("The answer from Azure was cut off: {e}")))?;
        if !(200..300).contains(&status) {
            let body: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
            let message = body["error"]["message"].as_str().or(body["message"].as_str()).unwrap_or("");
            return Err(ArmError(status, message.trim().chars().take(300).collect()));
        }
        return Ok(text);
    }
}

/// Rows of a paged Azure list, up to `max`, and whether there were more.
pub(crate) async fn arm_list(app: &AppHandle, state: &AppState, path: &str, max: usize) -> Result<(Vec<Value>, bool), ArmError> {
    let mut out = Vec::new();
    let mut next = Some(format!("{ARM}{path}"));
    // Azure can answer with an empty page and a link to the next one.
    for _ in 0..200 {
        let Some(url) = next.take() else { break };
        let page = arm_get(app, state, &url).await?;
        out.extend(page["value"].as_array().cloned().unwrap_or_default());
        next = page["nextLink"].as_str().filter(|u| is_arm_url(u)).map(String::from);
        if out.len() >= max {
            break;
        }
    }
    Ok((out, next.is_some()))
}

/// Whether effective permissions let someone read everything at that scope, so that
/// "no resources" really means none.
pub(crate) fn can_read_all(permissions: &[Value]) -> bool {
    permissions.iter().any(|p| {
        let has = |key: &str| p[key].as_array().into_iter().flatten().filter_map(Value::as_str).any(|a| a == "*" || a.eq_ignore_ascii_case("*/read"));
        has("actions") && !has("notActions")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_only_go_to_azure() {
        assert!(is_arm_url("https://management.azure.com/subscriptions?x=1"));
        assert!(!is_arm_url("https://management.azure.com.evil.example/"));
    }
}
