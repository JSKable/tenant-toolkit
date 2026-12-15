//! MFA and sign-in methods for a single user: list and remove methods, reset
//! MFA, Temporary Access Pass, phone numbers, preferred method and legacy
//! per-user MFA. Every change is written to the audit log.

use crate::audit;
use crate::commands::{s, Res};
use crate::graph::{self, seg};
use crate::state::AppState;
use crate::users::upn_of;
use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;
use tauri::{AppHandle, State};

const BETA: &str = "https://graph.microsoft.com/beta";

/// Fixed IDs Graph uses for the three phone slots.
const PHONE_IDS: [(&str, &str); 3] = [
    ("mobile", "3179e48a-750b-4051-897c-87b9720928f7"),
    ("alternateMobile", "b6332ec1-7057-4abe-9331-3d72feddfe41"),
    ("office", "e37fc753-ff3b-4958-9484-eaa9425c82bc"),
];

/// Adds the usual reason to errors from the authentication methods API.
fn hint(e: String) -> String {
    let l = e.to_lowercase();
    if l.contains("privilege") || l.contains("forbidden") || l.contains("authoriz") || l.contains("denied") || l.contains("permission") {
        format!("{e} Changing sign-in methods needs the Authentication Administrator role, or Privileged Authentication Administrator if the user is an admin.")
    } else {
        e
    }
}

/// (kind, friendly name, collection path segment, use beta) for an @odata.type.
fn kind_of(t: &str) -> (&'static str, &'static str, Option<&'static str>, bool) {
    match t.trim_start_matches("#microsoft.graph.") {
        "passwordAuthenticationMethod" => ("password", "Password", None, false),
        "microsoftAuthenticatorAuthenticationMethod" => ("authenticator", "Microsoft Authenticator", Some("microsoftAuthenticatorMethods"), false),
        "phoneAuthenticationMethod" => ("phone", "Phone", Some("phoneMethods"), false),
        "fido2AuthenticationMethod" => ("fido2", "Passkey / security key", Some("fido2Methods"), false),
        "windowsHelloForBusinessAuthenticationMethod" => ("whfb", "Windows Hello for Business", Some("windowsHelloForBusinessMethods"), false),
        "emailAuthenticationMethod" => ("email", "Email (password reset only)", Some("emailMethods"), false),
        "softwareOathAuthenticationMethod" => ("softwareOath", "Authenticator app (code)", Some("softwareOathMethods"), false),
        "hardwareOathAuthenticationMethod" => ("hardwareOath", "Hardware token", Some("hardwareOathMethods"), true),
        "temporaryAccessPassAuthenticationMethod" => ("tap", "Temporary Access Pass", Some("temporaryAccessPassMethods"), false),
        "platformCredentialAuthenticationMethod" => ("platform", "Platform credential (macOS)", Some("platformCredentialMethods"), true),
        "x509CertificateAuthenticationMethod" => ("certificate", "Certificate", None, false),
        _ => ("other", "Other method", None, false),
    }
}

fn kind_path(kind: &str) -> Option<(&'static str, bool)> {
    Some(match kind {
        "authenticator" => ("microsoftAuthenticatorMethods", false),
        "phone" => ("phoneMethods", false),
        "fido2" => ("fido2Methods", false),
        "whfb" => ("windowsHelloForBusinessMethods", false),
        "email" => ("emailMethods", false),
        "softwareOath" => ("softwareOathMethods", false),
        "hardwareOath" => ("hardwareOathMethods", true),
        "tap" => ("temporaryAccessPassMethods", false),
        "platform" => ("platformCredentialMethods", true),
        _ => return None,
    })
}

fn phone_label(t: &str) -> &'static str {
    match t {
        "mobile" => "Mobile phone",
        "alternateMobile" => "Alternate mobile",
        "office" => "Office phone",
        _ => "Phone",
    }
}

fn describe(v: &Value) -> Value {
    let (kind, name, _, _) = kind_of(v["@odata.type"].as_str().unwrap_or(""));
    let (name, detail) = match kind {
        "authenticator" => {
            let ver = s(v, "phoneAppVersion");
            let ver = if ver.is_empty() { ver } else { format!("app {ver}") };
            (name.to_string(), [s(v, "displayName"), s(v, "deviceTag"), ver]
                .into_iter().filter(|x| !x.is_empty() && x != "SoftwareTokenActivated").collect::<Vec<_>>().join(" · "))
        }
        "phone" => (phone_label(&s(v, "phoneType")).to_string(), format!("{}{}", s(v, "phoneNumber"), if s(v, "smsSignInState") == "ready" { " · text sign-in enabled" } else { "" })),
        "fido2" => (name.to_string(), [s(v, "displayName"), s(v, "model")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ")),
        "whfb" | "platform" => (name.to_string(), [s(v, "displayName"), s(v, "platform"), s(v, "keyStrength")].into_iter().filter(|x| !x.is_empty() && x != "unknown").collect::<Vec<_>>().join(" · ")),
        "email" => (name.to_string(), s(v, "emailAddress")),
        "tap" => {
            let usable = v["isUsable"].as_bool().unwrap_or(false);
            let mins = v["lifetimeInMinutes"].as_i64().unwrap_or(0);
            (name.to_string(), format!("{} · valid {} · {}",
                if usable { "Active" } else { "Not usable" },
                if mins >= 60 && mins % 60 == 0 { format!("{} h", mins / 60) } else { format!("{mins} min") },
                if v["isUsableOnce"].as_bool().unwrap_or(false) { "one-time" } else { "multi-use" }))
        }
        _ => (name.to_string(), String::new()),
    };
    json!({
        "id": s(v, "id"),
        "kind": kind,
        "name": name,
        "detail": detail,
        "phoneType": s(v, "phoneType"),
        "created": v["createdDateTime"],
        "removable": kind_path(kind).is_some(),
    })
}

async fn list_methods(state: &AppState, uid: &str) -> Res<Vec<Value>> {
    let v = graph::get(state, &format!("/users/{uid}/authentication/methods")).await.map_err(hint)?;
    Ok(v["value"].as_array().cloned().unwrap_or_default())
}

#[tauri::command]
pub async fn get_mfa(state: State<'_, AppState>, id: String) -> Res<Value> {
    let st: &AppState = &state;
    let uid = seg(&id);
    let p_methods = format!("/users/{uid}/authentication/methods");
    let p_prefs = format!("{BETA}/users/{uid}/authentication/signInPreferences");
    let p_req = format!("{BETA}/users/{uid}/authentication/requirements");
    let p_tap = "/policies/authenticationMethodsPolicy/authenticationMethodConfigurations/TemporaryAccessPass".to_string();
    let (methods, prefs, req, tap) =
        tokio::join!(graph::get(st, &p_methods), graph::get(st, &p_prefs), graph::get(st, &p_req), graph::get(st, &p_tap));
    let methods = methods.map_err(hint)?;
    let list: Vec<Value> = methods["value"].as_array().map(|a| a.iter().map(describe).collect()).unwrap_or_default();

    let (prefs, prefs_note) = match prefs {
        Ok(p) => (json!({
            "systemEnabled": p["isSystemPreferredAuthenticationMethodEnabled"],
            "systemMethod": p["systemPreferredAuthenticationMethod"],
            "userMethod": p["userPreferredMethodForSecondaryAuthentication"],
        }), Value::Null),
        Err(e) => (Value::Null, Value::String(e)),
    };
    let (per_user, per_user_note) = match req {
        Ok(r) => (r["perUserMfaState"].clone(), Value::Null),
        Err(e) => (Value::Null, Value::String(e)),
    };
    let tap_policy = tap.ok().map(|t| json!({
        "enabled": s(&t, "state") == "enabled",
        "defaultLifetime": t["defaultLifetimeInMinutes"],
        "minLifetime": t["minimumLifetimeInMinutes"],
        "maxLifetime": t["maximumLifetimeInMinutes"],
        "usableOnce": t["isUsableOnce"],
    }));
    Ok(json!({
        "methods": list,
        "preferences": prefs,
        "preferencesNote": prefs_note,
        "perUserMfa": per_user,
        "perUserMfaNote": per_user_note,
        "tapPolicy": tap_policy,
    }))
}

async fn delete_method(state: &AppState, uid: &str, kind: &str, method_id: &str) -> Res<()> {
    let (path, beta) = kind_path(kind).ok_or("This method can't be removed here. Use the Entra admin center.")?;
    let base = if beta { BETA } else { graph::GRAPH };
    match graph::request(state, Method::DELETE, &format!("{base}/users/{uid}/authentication/{path}/{}", seg(method_id)), None, false).await {
        Ok(_) => Ok(()),
        Err(e) if e.to_lowercase().contains("not found") => Ok(()),
        Err(e) => Err(hint(e)),
    }
}

#[tauri::command]
pub async fn remove_mfa_method(app: AppHandle, state: State<'_, AppState>, id: String, method_id: String, kind: String, label: String) -> Res<()> {
    let who = state.who().await;
    let upn = upn_of(&state, &id).await;
    let r = delete_method(&state, &seg(&id), &kind, &method_id).await;
    audit::record(&app, &who, "Remove sign-in method", &upn, r.is_ok(), r.as_ref().err().map(|e| e.as_str()).unwrap_or(&label));
    r
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MethodRef {
    id: String,
    kind: String,
    name: String,
}

#[derive(Serialize)]
pub struct StepResult {
    name: String,
    ok: bool,
    message: String,
}

/// Removes the chosen methods (phones last, mobile very last, because Entra
/// refuses to delete the default phone while others remain), then optionally
/// signs the user out everywhere.
#[tauri::command]
pub async fn reset_mfa(app: AppHandle, state: State<'_, AppState>, id: String, methods: Vec<MethodRef>, revoke: bool) -> Res<Vec<StepResult>> {
    let who = state.who().await;
    let upn = upn_of(&state, &id).await;
    let uid = seg(&id);
    let rank = |m: &MethodRef| match (m.kind.as_str(), m.id.as_str()) {
        ("phone", pid) if pid == PHONE_IDS[0].1 => 3,
        ("phone", _) => 2,
        ("authenticator", _) => 1,
        _ => 0,
    };
    let mut ordered: Vec<&MethodRef> = methods.iter().collect();
    ordered.sort_by_key(|m| rank(m));

    let mut out = Vec::new();
    let mut retry = Vec::new();
    for m in ordered {
        match delete_method(&state, &uid, &m.kind, &m.id).await {
            Ok(()) => out.push(StepResult { name: m.name.clone(), ok: true, message: "Removed".into() }),
            Err(e) => retry.push((m, e)),
        }
    }
    // One more pass: deleting the default method can fail until the others are gone.
    for (m, first) in retry {
        match delete_method(&state, &uid, &m.kind, &m.id).await {
            Ok(()) => out.push(StepResult { name: m.name.clone(), ok: true, message: "Removed".into() }),
            Err(_) => out.push(StepResult { name: m.name.clone(), ok: false, message: first }),
        }
    }
    if revoke {
        let r = graph::post(&state, &format!("/users/{uid}/revokeSignInSessions"), &json!({})).await;
        out.push(StepResult {
            name: "Sign out everywhere".into(),
            ok: r.is_ok(),
            message: r.err().unwrap_or_else(|| "Sessions revoked".into()),
        });
    }
    let removed = out.iter().filter(|r| r.ok && r.name != "Sign out everywhere").count();
    let failed: Vec<String> = out.iter().filter(|r| !r.ok).map(|r| format!("{}: {}", r.name, r.message)).collect();
    let detail = format!(
        "Removed {removed} of {} method(s){}{}",
        methods.len(),
        if revoke { ", sessions revoked" } else { "" },
        if failed.is_empty() { String::new() } else { format!("; failed: {}", failed.join("; ")) }
    );
    audit::record(&app, &who, "Reset MFA", &upn, failed.is_empty(), &detail);
    Ok(out)
}

/// Creates a Temporary Access Pass. A user can only have one, so an existing
/// pass is removed first when `replace` is set. Retries briefly for accounts
/// that were created a moment ago and haven't replicated yet.
#[tauri::command]
pub async fn create_tap(app: AppHandle, state: State<'_, AppState>, id: String, lifetime_minutes: u32, usable_once: bool, replace: bool) -> Res<Value> {
    let who = state.who().await;
    let uid = seg(&id);
    let r: Res<Value> = async {
        if replace {
            for m in list_methods(&state, &uid).await? {
                if kind_of(m["@odata.type"].as_str().unwrap_or("")).0 == "tap" {
                    delete_method(&state, &uid, "tap", &s(&m, "id")).await?;
                }
            }
        }
        let body = json!({ "lifetimeInMinutes": lifetime_minutes, "isUsableOnce": usable_once });
        let path = format!("/users/{uid}/authentication/temporaryAccessPassMethods");
        let mut last = String::new();
        for attempt in 0..4u64 {
            match graph::post(&state, &path, &body).await {
                Ok(v) => return Ok(v),
                Err(e) => {
                    let l = e.to_lowercase();
                    if (l.contains("not found") || l.contains("does not exist")) && attempt < 3 {
                        tokio::time::sleep(Duration::from_secs(3 * (attempt + 1))).await;
                        last = e;
                        continue;
                    }
                    let extra = if l.contains("policy") || l.contains("not enabled") || l.contains("disabled") {
                        " Check that Temporary Access Pass is turned on for this user in Entra → Protection → Authentication methods → Policies."
                    } else if l.contains("lifetime") {
                        " The lifetime is outside the range your Temporary Access Pass policy allows."
                    } else if l.contains("already") || l.contains("exist") {
                        " The user already has a Temporary Access Pass; replace it instead."
                    } else {
                        ""
                    };
                    return Err(format!("{}{extra}", hint(e)));
                }
            }
        }
        Err(last)
    }
    .await;
    let upn = upn_of(&state, &id).await;
    let detail = match &r {
        Ok(_) => format!("Valid for {lifetime_minutes} min, {}", if usable_once { "one-time use" } else { "multi-use" }),
        Err(e) => e.clone(),
    };
    audit::record(&app, &who, "Issue Temporary Access Pass", &upn, r.is_ok(), &detail);
    let v = r?;
    Ok(json!({
        "code": s(&v, "temporaryAccessPass"),
        "start": v["startDateTime"],
        "lifetimeMinutes": v["lifetimeInMinutes"],
        "usableOnce": v["isUsableOnce"],
    }))
}

/// Adds or changes one of the three phone slots. Graph wants "+<country> <number>".
#[tauri::command]
pub async fn set_phone_method(app: AppHandle, state: State<'_, AppState>, id: String, phone_type: String, number: String) -> Res<()> {
    let slot = PHONE_IDS.iter().find(|(t, _)| *t == phone_type).ok_or("Unknown phone type")?;
    let number = normalize_phone(&number)?;
    let who = state.who().await;
    let upn = upn_of(&state, &id).await;
    let uid = seg(&id);
    let exists = list_methods(&state, &uid).await?.iter().any(|m| s(m, "id") == slot.1);
    let body = json!({ "phoneNumber": number, "phoneType": phone_type });
    let r = if exists {
        graph::patch(&state, &format!("/users/{uid}/authentication/phoneMethods/{}", slot.1), &body).await
    } else {
        graph::post(&state, &format!("/users/{uid}/authentication/phoneMethods"), &body).await
    }
    .map(|_| ())
    .map_err(hint);
    let detail = match &r {
        Ok(()) => format!("{}: {number}", phone_label(&phone_type)),
        Err(e) => e.clone(),
    };
    audit::record(&app, &who, if exists { "Change phone method" } else { "Add phone method" }, &upn, r.is_ok(), &detail);
    r
}

/// "+61 412 345 678" / "+61-412345678" -> "+61 412345678".
fn normalize_phone(raw: &str) -> Res<String> {
    let t = raw.trim();
    if !t.starts_with('+') {
        return Err("Start the number with + and the country code, for example +61 412 345 678".into());
    }
    let body = &t[1..];
    let split = body.find([' ', '-', '(']).ok_or("Put a space after the country code, for example +61 412 345 678")?;
    let cc = &body[..split];
    let rest: String = body[split..].chars().filter(|c| c.is_ascii_digit() || *c == 'x').collect();
    if cc.is_empty() || cc.len() > 3 || !cc.chars().all(|c| c.is_ascii_digit()) || rest.len() < 4 {
        return Err("That doesn't look like a valid number. Use +<country code> <number>, for example +61 412 345 678".into());
    }
    Ok(format!("+{cc} {rest}"))
}

/// Sets the method the user is prompted with first. Only takes effect when
/// system-preferred MFA is off for them.
#[tauri::command]
pub async fn set_preferred_method(app: AppHandle, state: State<'_, AppState>, id: String, method: String) -> Res<()> {
    const ALLOWED: [&str; 6] = ["push", "oath", "sms", "voiceMobile", "voiceAlternateMobile", "voiceOffice"];
    if !ALLOWED.contains(&method.as_str()) {
        return Err("Unknown method".into());
    }
    let who = state.who().await;
    let upn = upn_of(&state, &id).await;
    let r = graph::patch(
        &state,
        &format!("{BETA}/users/{}/authentication/signInPreferences", seg(&id)),
        &json!({ "userPreferredMethodForSecondaryAuthentication": method }),
    )
    .await
    .map(|_| ())
    .map_err(hint);
    audit::record(&app, &who, "Set preferred MFA method", &upn, r.is_ok(), r.as_ref().err().map(|e| e.as_str()).unwrap_or(&method));
    r
}

/// Legacy per-user MFA (disabled / enabled / enforced).
#[tauri::command]
pub async fn set_per_user_mfa(app: AppHandle, state: State<'_, AppState>, id: String, mfa_state: String) -> Res<()> {
    if !["disabled", "enabled", "enforced"].contains(&mfa_state.as_str()) {
        return Err("Unknown state".into());
    }
    let who = state.who().await;
    let upn = upn_of(&state, &id).await;
    let r = graph::patch(
        &state,
        &format!("{BETA}/users/{}/authentication/requirements", seg(&id)),
        &json!({ "perUserMfaState": mfa_state }),
    )
    .await
    .map(|_| ())
    .map_err(hint);
    audit::record(&app, &who, "Set per-user MFA", &upn, r.is_ok(), r.as_ref().err().map(|e| e.as_str()).unwrap_or(&mfa_state));
    r
}

/// Offboarding step: remove every method except the password.
pub async fn remove_all(state: &AppState, uid: &str) -> Res<String> {
    let methods: Vec<Value> = list_methods(state, uid).await?.iter().map(describe).collect();
    let mut todo: Vec<&Value> = methods.iter().filter(|m| m["removable"] == true).collect();
    if todo.is_empty() {
        return Ok("No MFA methods registered".into());
    }
    todo.sort_by_key(|m| match (m["kind"].as_str(), m["id"].as_str()) {
        (Some("phone"), Some(pid)) if pid == PHONE_IDS[0].1 => 3,
        (Some("phone"), _) => 2,
        (Some("authenticator"), _) => 1,
        _ => 0,
    });
    let mut failed = Vec::new();
    let mut removed: Vec<String> = Vec::new();
    for pass in 0..2 {
        let mut again = Vec::new();
        for m in todo {
            match delete_method(state, uid, m["kind"].as_str().unwrap_or(""), m["id"].as_str().unwrap_or("")).await {
                Ok(()) => removed.push(s(m, "name")),
                Err(_) if pass == 0 => again.push(m),
                Err(e) => failed.push(format!("{} ({e})", s(m, "name"))),
            }
        }
        todo = again;
        if todo.is_empty() {
            break;
        }
    }
    let list = if removed.is_empty() { "none".to_string() } else { removed.join(", ") };
    if failed.is_empty() {
        Ok(format!("Removed {} MFA method(s): {list}", removed.len()))
    } else {
        Err(format!("Removed {} ({list}); failed: {}", removed.len(), failed.join(", ")))
    }
}

#[cfg(test)]
mod tests {
    use super::normalize_phone;

    #[test]
    fn phone_numbers() {
        assert_eq!(normalize_phone("+61 412 345 678").unwrap(), "+61 412345678");
        assert_eq!(normalize_phone("+1-206-555-0100").unwrap(), "+1 2065550100");
        assert_eq!(normalize_phone(" +44 (20) 7946 0958 ").unwrap(), "+44 2079460958");
        assert!(normalize_phone("0412 345 678").is_err());
        assert!(normalize_phone("+61412345678").is_err());
    }
}
