//! Sign-in, saved accounts (profiles), remembered sign-in and tenant switching.

use crate::audit;
use crate::auth::{self, AuthConfig, Tokens};
use crate::commands::{config_dir, s, Res};
use crate::graph;
use crate::state::{load_settings, save_settings, AppState, Profile, Session, SessionInfo};
use crate::vault;
use serde_json::{json, Value};
use tauri::{AppHandle, State};
use tokio::sync::oneshot;

pub(crate) fn graph_cfg(tenant: &str, client_id: &str) -> AuthConfig {
    AuthConfig {
        tenant: tenant.to_string(),
        client_id: if client_id.trim().is_empty() { auth::DEFAULT_CLIENT_ID.to_string() } else { client_id.trim().to_string() },
        scopes: auth::GRAPH_SCOPES.into(),
    }
}

async fn interactive(state: &AppState, cfg: &AuthConfig, hint: &str) -> Res<Tokens> {
    let (tx, rx) = oneshot::channel();
    if let Some(old) = state.cancel_login.lock().unwrap().replace(tx) {
        let _ = old.send(());
    }
    let result = auth::interactive_login(&state.http, cfg, hint, rx).await;
    state.cancel_login.lock().unwrap().take();
    result
}

/// Extra Graph permissions asked for only when a feature first needs them, so a normal
/// sign-in doesn't ask for more than it uses.
const EXTRA_PERMISSIONS: [&str; 6] = [
    "Policy.Read.All",
    "Policy.ReadWrite.ConditionalAccess",
    "Directory.AccessAsUser.All",
    "Reports.Read.All",
    "DeviceManagementApps.ReadWrite.All",
    "DeviceManagementConfiguration.ReadWrite.All",
];

pub(crate) fn claims(token: &str) -> Value {
    use base64::Engine;
    token
        .split('.')
        .nth(1)
        .and_then(|p| base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(p.trim_end_matches('=')).ok())
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .unwrap_or(Value::Null)
}

fn token_has(token: &str, scope: &str) -> bool {
    s(&claims(token), "scp").split(' ').any(|x| x.eq_ignore_ascii_case(scope))
}

/// Whether the current Graph access token carries a permission (its `scp` claim).
pub(crate) async fn has_scope(state: &AppState, scope: &str) -> bool {
    state.session.lock().await.as_ref().is_some_and(|x| token_has(&x.tokens.access_token, scope))
}

fn with_permission(mut cfg: AuthConfig, permission: &str) -> AuthConfig {
    cfg.scopes = format!("{} https://graph.microsoft.com/{permission}", cfg.scopes);
    // Changing a policy also needs reading them.
    if permission == "Policy.ReadWrite.ConditionalAccess" {
        cfg.scopes.push_str(" https://graph.microsoft.com/Policy.Read.All");
    }
    cfg
}

/// Gets a token that carries a permission without opening a browser. Works when it was
/// approved for the tenant before; otherwise nothing changes and it returns false.
pub(crate) async fn quiet_permission(state: &AppState, permission: &str) -> bool {
    if has_scope(state, permission).await {
        return true;
    }
    let mut g = state.session.lock().await;
    let Some(x) = g.as_mut() else { return false };
    let Some(rt) = x.tokens.refresh_token.clone() else { return false };
    let Ok(t) = auth::refresh(&state.http, &with_permission(x.cfg.clone(), permission), &rt).await else { return false };
    if x.remember {
        if let Some(rt) = &t.refresh_token {
            let _ = vault::save(&vault::graph_key(&x.info.profile_id), rt);
        }
    }
    let ok = token_has(&t.access_token, permission);
    x.tokens = t;
    ok
}

/// Whether a token is for the account and tenant it was asked for: the browser lets
/// people choose another account.
fn token_matches(c: &Value, p: &Profile) -> bool {
    let name = [s(c, "upn"), s(c, "unique_name"), s(c, "preferred_username")].into_iter().find(|x| !x.is_empty()).unwrap_or_default();
    s(c, "tid").eq_ignore_ascii_case(&p.tenant_id) && (name.is_empty() || name.eq_ignore_ascii_case(&p.account))
}

/// Signs in to a saved tenant through the browser, asking for one more permission, without
/// changing the tenant on screen. The session is kept open beside the current one.
pub(crate) async fn grant_for(app: &AppHandle, state: &AppState, p: &Profile, permission: &str) -> Res<()> {
    let cfg = graph_cfg(&p.tenant_id, &p.client_id);
    let tokens = interactive(state, &with_permission(cfg.clone(), permission), &p.account).await?;
    if !token_matches(&claims(&tokens.access_token), p) {
        return Err(format!("You signed in with a different account. Use {}", p.account));
    }
    let ok = token_has(&tokens.access_token, permission);
    if p.remember {
        if let Some(rt) = &tokens.refresh_token {
            let _ = vault::save(&vault::graph_key(&p.id), rt);
        }
    }
    let info = SessionInfo {
        profile_id: p.id.clone(),
        display_name: p.display_name.clone(),
        user_principal_name: p.account.clone(),
        tenant_id: p.tenant_id.clone(),
        tenant_name: p.tenant_name.clone(),
        default_domain: String::new(),
    };
    {
        let mut cur = state.session.lock().await;
        let mut parked = state.parked.lock().await;
        if let Some(x) = cur.as_mut().filter(|x| x.info.profile_id == p.id) {
            x.tokens = tokens;
        } else if let Some(x) = parked.get_mut(&p.id) {
            x.tokens = tokens;
        } else {
            parked.insert(p.id.clone(), Session { cfg, tokens, info: info.clone(), remember: p.remember, exo: None, spo: None, mde: None, arm: None });
        }
    }
    audit::record(app, &info, "Grant Graph permission", &info.tenant_name, ok, permission);
    if ok { Ok(()) } else { Err(format!("Signed in, but {permission} wasn't approved")) }
}

/// Signs in again through the browser asking for one more Graph permission (the admin
/// approves it once for the tenant). Later tokens for this session include it.
#[tauri::command]
pub async fn grant_graph_permission(app: AppHandle, state: State<'_, AppState>, permission: String) -> Res<String> {
    if !EXTRA_PERMISSIONS.contains(&permission.as_str()) {
        return Err(format!("Unknown permission '{permission}'"));
    }
    let (cfg, hint) = {
        let g = state.session.lock().await;
        let s = g.as_ref().ok_or("Not signed in")?;
        (with_permission(s.cfg.clone(), &permission), s.info.user_principal_name.clone())
    };
    let tokens = interactive(&state, &cfg, &hint).await?;
    let who = state.who().await;
    {
        let mut g = state.session.lock().await;
        let s = g.as_mut().ok_or("Not signed in")?;
        if s.remember {
            if let Some(rt) = &tokens.refresh_token {
                let _ = vault::save(&vault::graph_key(&s.info.profile_id), rt);
            }
        }
        s.tokens = tokens;
    }
    audit::record(&app, &who, "Grant Graph permission", &who.tenant_name, true, &permission);
    Ok(format!("{permission} approved"))
}

/// Whether an error means the signed-in session lacks a Graph permission.
pub(crate) fn missing_permission(e: &str) -> bool {
    let l = e.to_lowercase();
    l.contains("insufficient privileges") || l.contains("authorization_requestdenied") || l.contains("required scopes are missing")
        || l.contains("forbidden") || l.contains("access is denied") || l.contains("accessdenied") || l.contains("missing scope")
}

/// Makes freshly acquired tokens the active session: parks the current tenant,
/// reads who/where we are, saves the profile and (optionally) the refresh token.
async fn activate(app: &AppHandle, state: &AppState, mut cfg: AuthConfig, tokens: Tokens, remember: bool) -> Res<SessionInfo> {
    {
        let mut cur = state.session.lock().await;
        if let Some(old) = cur.take() {
            state.parked.lock().await.insert(old.info.profile_id.clone(), old);
        }
        *cur = Some(Session { cfg: cfg.clone(), tokens, info: SessionInfo::default(), remember, exo: None, spo: None, mde: None, arm: None });
    }

    let me = match graph::get(state, "/me?$select=displayName,userPrincipalName").await {
        Ok(v) => v,
        Err(e) => {
            *state.session.lock().await = None;
            return Err(format!("Signed in, but Microsoft Graph refused the request: {e}"));
        }
    };
    let org = graph::get(state, "/organization?$select=id,displayName,verifiedDomains")
        .await
        .ok()
        .and_then(|v| v["value"].get(0).cloned())
        .unwrap_or(Value::Null);
    let default_domain = org["verifiedDomains"]
        .as_array()
        .and_then(|a| a.iter().find(|d| d["isDefault"].as_bool() == Some(true)))
        .map(|d| s(d, "name"))
        .unwrap_or_default();
    let mut info = SessionInfo {
        profile_id: String::new(),
        display_name: s(&me, "displayName"),
        user_principal_name: s(&me, "userPrincipalName"),
        tenant_id: s(&org, "id"),
        tenant_name: s(&org, "displayName"),
        default_domain,
    };
    info.profile_id = format!("{}:{}", info.tenant_id, info.user_principal_name).to_lowercase();

    let rt = {
        let mut cur = state.session.lock().await;
        let sess = cur.as_mut().ok_or("Session lost during sign-in")?;
        if !info.tenant_id.is_empty() {
            cfg.tenant = info.tenant_id.clone(); // pin refreshes to the real tenant
            sess.cfg = cfg.clone();
        }
        sess.info = info.clone();
        // Signing in again to a tenant that was parked replaces the old session.
        state.parked.lock().await.remove(&info.profile_id);
        sess.tokens.refresh_token.clone()
    };

    let mut remembered = false;
    if remember {
        if let Some(rt) = rt {
            remembered = vault::save(&vault::graph_key(&info.profile_id), &rt).is_ok();
        }
    } else {
        vault::delete(&vault::graph_key(&info.profile_id));
        vault::delete(&vault::exo_key(&info.profile_id));
    }

    let mut st = load_settings(config_dir(app));
    st.profiles.retain(|p| p.id != info.profile_id);
    st.profiles.push(Profile {
        id: info.profile_id.clone(),
        account: info.user_principal_name.clone(),
        display_name: info.display_name.clone(),
        tenant_id: info.tenant_id.clone(),
        tenant_name: info.tenant_name.clone(),
        client_id: if cfg.client_id == auth::DEFAULT_CLIENT_ID { String::new() } else { cfg.client_id.clone() },
        remember: remembered,
        last_used: chrono::Utc::now().to_rfc3339(),
    });
    st.last_profile = info.profile_id.clone();
    let _ = save_settings(config_dir(app), &st);
    audit::record(app, &info, "Sign in", &info.user_principal_name, true, if remembered { "Remembered on this device" } else { "" });
    Ok(info)
}

/// Sign in with a new account (browser).
#[tauri::command]
pub async fn login(
    app: AppHandle,
    state: State<'_, AppState>,
    account: String,
    tenant: String,
    client_id: String,
    remember: bool,
) -> Res<SessionInfo> {
    let account = account.trim().to_string();
    let tenant_input = tenant.trim().to_string();
    let tenant = if !tenant_input.is_empty() {
        tenant_input.clone()
    } else {
        account
            .split_once('@')
            .map(|(_, d)| d.to_string())
            .filter(|d| d.contains('.'))
            .unwrap_or_else(|| "organizations".to_string())
    };
    let cfg = graph_cfg(&tenant, &client_id);
    let tokens = interactive(&state, &cfg, &account).await?;
    let info = activate(&app, &state, cfg, tokens, remember).await?;

    let mut st = load_settings(config_dir(&app));
    st.last_account = info.user_principal_name.clone();
    st.tenant = tenant_input;
    st.client_id = client_id.trim().to_string();
    let _ = save_settings(config_dir(&app), &st);
    Ok(info)
}

/// Switches to a saved account. Uses, in order: a session already open in this
/// run, the remembered refresh token, then (if `interactive`) the browser.
#[tauri::command]
pub async fn switch_profile(
    app: AppHandle,
    state: State<'_, AppState>,
    profile_id: String,
    interactive_ok: bool,
) -> Res<SessionInfo> {
    {
        let mut cur = state.session.lock().await;
        if let Some(s) = cur.as_ref() {
            if s.info.profile_id == profile_id {
                return Ok(s.info.clone());
            }
        }
        let mut parked = state.parked.lock().await;
        if let Some(next) = parked.remove(&profile_id) {
            if let Some(old) = cur.take() {
                parked.insert(old.info.profile_id.clone(), old);
            }
            let info = next.info.clone();
            *cur = Some(next);
            drop(parked);
            drop(cur);
            let mut st = load_settings(config_dir(&app));
            st.last_profile = profile_id;
            let _ = save_settings(config_dir(&app), &st);
            return Ok(info);
        }
    }

    let st = load_settings(config_dir(&app));
    let p = st
        .profiles
        .iter()
        .find(|p| p.id == profile_id)
        .cloned()
        .ok_or("That saved account no longer exists")?;
    let cfg = graph_cfg(&p.tenant_id, &p.client_id);

    if p.remember {
        if let Some(rt) = vault::load(&vault::graph_key(&p.id)) {
            match auth::refresh(&state.http, &cfg, &rt).await {
                Ok(tokens) => return activate(&app, &state, cfg, tokens, true).await,
                Err(e) if !interactive_ok => return Err(format!("Saved sign-in has expired: {e}")),
                Err(_) => {}
            }
        }
    }
    if !interactive_ok {
        return Err("No saved sign-in for this account".into());
    }
    let tokens = interactive(&state, &cfg, &p.account).await?;
    activate(&app, &state, cfg, tokens, p.remember).await
}

#[tauri::command]
pub async fn current_session(state: State<'_, AppState>) -> Res<Option<SessionInfo>> {
    Ok(state.session.lock().await.as_ref().map(|s| s.info.clone()))
}

/// Saved accounts, most recently used first, with live connection state.
#[tauri::command]
pub async fn list_profiles(app: AppHandle, state: State<'_, AppState>) -> Res<Vec<Value>> {
    let active = state.session.lock().await.as_ref().map(|s| s.info.profile_id.clone()).unwrap_or_default();
    let parked: Vec<String> = state.parked.lock().await.keys().cloned().collect();
    let mut profiles = load_settings(config_dir(&app)).profiles;
    profiles.sort_by(|a, b| b.last_used.cmp(&a.last_used));
    Ok(profiles
        .into_iter()
        .map(|p| {
            let mut v = serde_json::to_value(&p).unwrap_or(Value::Null);
            v["active"] = json!(p.id == active);
            v["connected"] = json!(p.id == active || parked.contains(&p.id));
            v
        })
        .collect())
}

/// Forgets a saved account: removes its stored tokens and any open session for it.
#[tauri::command]
pub async fn remove_profile(app: AppHandle, state: State<'_, AppState>, profile_id: String) -> Res<()> {
    vault::delete(&vault::graph_key(&profile_id));
    vault::delete(&vault::exo_key(&profile_id));
    {
        let mut cur = state.session.lock().await;
        if cur.as_ref().map(|s| s.info.profile_id == profile_id).unwrap_or(false) {
            *cur = None;
        }
        state.parked.lock().await.remove(&profile_id);
    }
    let mut st = load_settings(config_dir(&app));
    st.profiles.retain(|p| p.id != profile_id);
    if st.last_profile == profile_id {
        st.last_profile.clear();
    }
    save_settings(config_dir(&app), &st)
}

/// Signs out of the current tenant and forgets its remembered sign-in.
/// Other open tenants stay signed in.
#[tauri::command]
pub async fn logout(app: AppHandle, state: State<'_, AppState>) -> Res<()> {
    let old = state.session.lock().await.take();
    if let Some(old) = old {
        vault::delete(&vault::graph_key(&old.info.profile_id));
        vault::delete(&vault::exo_key(&old.info.profile_id));
        audit::record(&app, &old.info, "Sign out", &old.info.user_principal_name, true, "");
        let mut st = load_settings(config_dir(&app));
        if let Some(p) = st.profiles.iter_mut().find(|p| p.id == old.info.profile_id) {
            p.remember = false;
        }
        st.last_profile.clear();
        let _ = save_settings(config_dir(&app), &st);
    }
    Ok(())
}

#[tauri::command]
pub fn cancel_login(state: State<'_, AppState>) {
    if let Some(tx) = state.cancel_login.lock().unwrap().take() {
        let _ = tx.send(());
    }
}

// ---------------------------------------------------------------- audit log

#[tauri::command]
pub fn read_audit(app: AppHandle, limit: usize) -> Vec<Value> {
    audit::read(&app, limit.clamp(1, 20_000))
}

#[tauri::command]
pub fn open_audit_folder(app: AppHandle) -> Res<()> {
    let p = audit::path(&app).ok_or("No data directory")?;
    let dir = p.parent().ok_or("No data directory")?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    open::that_detached(dir).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_for_another_account_or_tenant_is_refused() {
        let p = Profile { account: "Admin@contoso.com".into(), tenant_id: "t1".into(), ..Default::default() };
        assert!(token_matches(&json!({ "tid": "T1", "upn": "admin@contoso.com" }), &p));
        assert!(!token_matches(&json!({ "tid": "t2", "upn": "admin@contoso.com" }), &p));
        assert!(!token_matches(&json!({ "tid": "t1", "upn": "other@contoso.com" }), &p));
        assert!(!token_matches(&Value::Null, &p));
    }
}
