//! Background work against any signed-in or remembered tenant without changing
//! what the UI shows. Work runs on a private copy of the tenant's session: tokens
//! refresh silently, and Exchange never opens a browser (see `AppState::quiet`).

use crate::auth;
use crate::session::graph_cfg;
use crate::state::{AppState, Profile, Session, SessionInfo};
use crate::vault;

fn scratch(state: &AppState, s: Session) -> AppState {
    AppState {
        session: tokio::sync::Mutex::new(Some(s)),
        http: state.http.clone(),
        quiet: true,
        ..Default::default()
    }
}

/// A copy of a session open in this run (the current tenant or a parked one).
pub async fn borrow(state: &AppState, profile_id: &str) -> Option<AppState> {
    let cur = state.session.lock().await;
    if let Some(s) = cur.as_ref().filter(|s| s.info.profile_id == profile_id) {
        return Some(scratch(state, s.clone()));
    }
    let parked = state.parked.lock().await;
    parked.get(profile_id).map(|s| scratch(state, s.clone()))
}

/// A copy of an open session, or failing that a session made from the profile's
/// remembered sign-in. Errors when the tenant needs an interactive sign-in.
pub async fn open(state: &AppState, p: &Profile) -> Result<AppState, String> {
    if let Some(s) = borrow(state, &p.id).await {
        return Ok(s);
    }
    if !p.remember {
        return Err("Not signed in, and this account isn't set to stay signed in".into());
    }
    let rt = vault::load(&vault::graph_key(&p.id)).ok_or("No saved sign-in for this account")?;
    let cfg = graph_cfg(&p.tenant_id, &p.client_id);
    let tokens = auth::refresh(&state.http, &cfg, &rt).await.map_err(|e| format!("Saved sign-in has expired: {e}"))?;
    if let Some(new_rt) = &tokens.refresh_token {
        let _ = vault::save(&vault::graph_key(&p.id), new_rt);
    }
    let info = SessionInfo {
        profile_id: p.id.clone(),
        display_name: p.display_name.clone(),
        user_principal_name: p.account.clone(),
        tenant_id: p.tenant_id.clone(),
        tenant_name: p.tenant_name.clone(),
        default_domain: String::new(),
    };
    Ok(scratch(state, Session { cfg, tokens, info, remember: true, exo: None, spo: None, mde: None, arm: None }))
}

/// Copies refreshed tokens from a private copy back to the open session, so the
/// next request doesn't refresh again with a token that has since rotated.
pub async fn give_back(state: &AppState, copy: AppState) {
    let Some(done) = copy.session.into_inner() else { return };
    let merge = |live: &mut Session| {
        if done.tokens.expires_at > live.tokens.expires_at {
            live.tokens = done.tokens.clone();
        }
        if let Some(t) = &done.arm {
            if live.arm.as_ref().map(|l| t.expires_at > l.expires_at).unwrap_or(true) {
                live.arm = Some(t.clone());
            }
        }
        if let Some(t) = &done.exo {
            if live.exo.as_ref().map(|l| t.expires_at > l.expires_at).unwrap_or(true) {
                live.exo = Some(t.clone());
            }
        }
    };
    let mut cur = state.session.lock().await;
    if let Some(live) = cur.as_mut().filter(|s| s.info.profile_id == done.info.profile_id) {
        merge(live);
        return;
    }
    if let Some(live) = state.parked.lock().await.get_mut(&done.info.profile_id) {
        merge(live);
    }
}
