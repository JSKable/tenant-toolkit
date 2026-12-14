//! Sign-in logs and a sign-in health check, for working out why someone can't
//! sign in. Error codes are explained in the front end (ui/app.js, SIGNIN_CODES).

use crate::audit;
use crate::commands::{is_guid, s, Res};
use crate::graph::{self, seg};
use crate::state::AppState;
use chrono::{DateTime, Duration as CDuration, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use tauri::{AppHandle, State};

const BETA: &str = "https://graph.microsoft.com/beta";
/// Entra's "never expires" value for passwordValidityPeriodInDays.
const NEVER_EXPIRES: i64 = 2_147_483_647;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignInQuery {
    user_id: Option<String>,
    days: u32,
    failures_only: bool,
    include_non_interactive: bool,
    limit: Option<usize>,
}

/// Adds a hint about licensing or roles to the errors Graph returns when the
/// tenant or the admin can't read sign-in logs.
fn friendly(e: String) -> String {
    let l = e.to_lowercase();
    if l.contains("premium") || l.contains("sku") {
        format!("{e} Sign-in logs need Entra ID P1 or P2.")
    } else if l.contains("forbidden") || l.contains("authoriz") || l.contains("permission") || l.contains("privilege") || l.contains("denied") {
        format!("{e} Reading sign-in logs needs a role such as Reports Reader, Security Reader or Global Reader.")
    } else {
        e
    }
}

fn filter(q: &SignInQuery, extra: Option<&str>) -> String {
    let since = (Utc::now() - CDuration::days(q.days.clamp(1, 30) as i64)).format("%Y-%m-%dT%H:%M:%SZ");
    let mut parts = vec![format!("createdDateTime ge {since}")];
    if let Some(id) = q.user_id.as_deref().filter(|x| !x.is_empty()) {
        parts.push(format!("userId eq '{id}'"));
    }
    if q.failures_only {
        parts.push("status/errorCode ne 0".into());
    }
    if let Some(x) = extra {
        parts.push(x.into());
    }
    urlencoding::encode(&parts.join(" and ")).into_owned()
}

fn normalize(v: &Value, interactive_default: bool) -> Value {
    let loc = &v["location"];
    let location = [s(loc, "city"), s(loc, "state"), s(loc, "countryOrRegion")]
        .into_iter()
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    let dev = &v["deviceDetail"];
    let policies: Vec<Value> = v["appliedConditionalAccessPolicies"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|p| {
                    json!({
                        "name": s(p, "displayName"),
                        "result": s(p, "result"),
                        "grant": p["enforcedGrantControls"],
                        "session": p["enforcedSessionControls"],
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let auth: Vec<Value> = v["authenticationDetails"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|d| {
                    json!({
                        "method": s(d, "authenticationMethod"),
                        "succeeded": d["succeeded"],
                        "detail": s(d, "authenticationStepResultDetail"),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    json!({
        "id": s(v, "id"),
        "time": s(v, "createdDateTime"),
        "user": s(v, "userDisplayName"),
        "upn": s(v, "userPrincipalName"),
        "userId": s(v, "userId"),
        "app": s(v, "appDisplayName"),
        "resource": s(v, "resourceDisplayName"),
        "ip": s(v, "ipAddress"),
        "clientApp": s(v, "clientAppUsed"),
        "interactive": v["isInteractive"].as_bool().unwrap_or(interactive_default),
        "errorCode": v["status"]["errorCode"].as_i64().unwrap_or(0),
        "failureReason": s(&v["status"], "failureReason"),
        "additionalDetails": s(&v["status"], "additionalDetails"),
        "ca": s(v, "conditionalAccessStatus"),
        "policies": policies,
        "location": location,
        "device": {
            "name": s(dev, "displayName"),
            "os": s(dev, "operatingSystem"),
            "browser": s(dev, "browser"),
            "compliant": dev["isCompliant"],
            "managed": dev["isManaged"],
            "trustType": s(dev, "trustType"),
        },
        "risk": {
            "level": s(v, "riskLevelDuringSignIn"),
            "state": s(v, "riskState"),
            "detail": s(v, "riskDetail"),
        },
        "authRequirement": s(v, "authenticationRequirement"),
        "authDetails": auth,
        "correlationId": s(v, "correlationId"),
        "raw": v,
    })
}

/// Sign-in events, newest first. Interactive events come from v1.0; the
/// non-interactive ones (apps refreshing tokens in the background) are only
/// exposed by the beta endpoint.
#[tauri::command]
pub async fn get_sign_ins(state: State<'_, AppState>, query: SignInQuery) -> Res<Value> {
    if let Some(id) = query.user_id.as_deref().filter(|x| !x.is_empty()) {
        if !is_guid(id) {
            return Err("Pick a user from the list".into());
        }
    }
    let st: &AppState = &state;
    let limit = query.limit.unwrap_or(300).clamp(1, 1000);
    let top = limit.min(500);
    let p_inter = format!("/auditLogs/signIns?$filter={}&$top={top}", filter(&query, None));

    let mut note = Value::Null;
    let mut records: Vec<Value>;
    if query.include_non_interactive {
        let p_non = format!(
            "{BETA}/auditLogs/signIns?$filter={}&$top={top}",
            filter(&query, Some("signInEventTypes/any(t: t eq 'nonInteractiveUser')"))
        );
        let (a, b) = tokio::join!(graph::get_all(st, &p_inter, false, limit), graph::get_all(st, &p_non, false, limit));
        let a = a.map_err(friendly)?;
        records = a.iter().map(|v| normalize(v, true)).collect();
        match b {
            Ok(b) => records.extend(b.iter().map(|v| normalize(v, false))),
            Err(e) => note = Value::String(format!("Non-interactive sign-ins couldn't be loaded: {e}")),
        }
        records.sort_by_key(|r| std::cmp::Reverse(s(r, "time")));
        records.truncate(limit);
    } else {
        records = graph::get_all(st, &p_inter, false, limit)
            .await
            .map_err(friendly)?
            .iter()
            .map(|v| normalize(v, true))
            .collect();
    }
    Ok(json!({ "records": records, "note": note, "limit": limit }))
}

fn day(dt: &DateTime<Utc>) -> String {
    dt.format("%-d %b %Y").to_string()
}

fn days_ago(dt: &DateTime<Utc>) -> String {
    match (Utc::now() - *dt).num_days() {
        0 => "today".into(),
        1 => "yesterday".into(),
        n => format!("{n} days ago"),
    }
}

fn parse(v: &Value) -> Option<DateTime<Utc>> {
    let t = v.as_str()?;
    DateTime::parse_from_rfc3339(t).ok().map(|d| d.with_timezone(&Utc)).filter(|d| d.timestamp() > 0)
}

fn check(level: &str, title: impl Into<String>, detail: impl Into<String>, action: Option<&str>) -> Value {
    json!({ "level": level, "title": title.into(), "detail": detail.into(), "action": action })
}

fn method_name(t: &str) -> &'static str {
    match t.trim_start_matches("#microsoft.graph.") {
        "passwordAuthenticationMethod" => "Password",
        "microsoftAuthenticatorAuthenticationMethod" => "Microsoft Authenticator",
        "phoneAuthenticationMethod" => "Phone",
        "fido2AuthenticationMethod" => "Passkey / security key",
        "windowsHelloForBusinessAuthenticationMethod" => "Windows Hello",
        "emailAuthenticationMethod" => "Email (password reset only)",
        "softwareOathAuthenticationMethod" => "Authenticator app (code)",
        "hardwareOathAuthenticationMethod" => "Hardware token",
        "temporaryAccessPassAuthenticationMethod" => "Temporary Access Pass",
        "platformCredentialAuthenticationMethod" => "Platform credential",
        "x509CertificateAuthenticationMethod" => "Certificate",
        _ => "Other",
    }
}

/// A checklist of the account settings that most often stop someone signing in.
#[tauri::command]
pub async fn sign_in_health(state: State<'_, AppState>, id: String) -> Res<Value> {
    let st: &AppState = &state;
    let uid = seg(&id);
    let p_user = format!(
        "/users/{uid}?$select=id,displayName,userPrincipalName,accountEnabled,onPremisesSyncEnabled,onPremisesLastSyncDateTime,\
lastPasswordChangeDateTime,passwordPolicies,userType,externalUserState,assignedLicenses,signInSessionsValidFromDateTime,createdDateTime"
    );
    let p_si = format!("/users/{uid}?$select=signInActivity");
    let p_risk = format!("/identityProtection/riskyUsers/{uid}");
    let p_methods = format!("/users/{uid}/authentication/methods");
    let (user, si, risk, methods) =
        tokio::join!(graph::get(st, &p_user), graph::get(st, &p_si), graph::get(st, &p_risk), graph::get(st, &p_methods));
    let u = user?;
    let now = Utc::now();
    let synced = u["onPremisesSyncEnabled"].as_bool().unwrap_or(false);
    let guest = s(&u, "userType") == "Guest";
    let mut checks = Vec::new();

    // Account enabled
    if u["accountEnabled"].as_bool().unwrap_or(true) {
        checks.push(check("ok", "Sign-in is allowed", "The account isn't blocked.", None));
    } else if synced {
        checks.push(check("bad", "Sign-in is blocked", "The account is disabled in on-premises Active Directory. Enable it there and wait for the next sync.", None));
    } else {
        checks.push(check("bad", "Sign-in is blocked", "Every sign-in fails with error 50057 until the account is unblocked.", Some("unblock")));
    }

    // Guest invitation
    if guest && s(&u, "externalUserState") == "PendingAcceptance" {
        checks.push(check("warn", "Invitation not accepted", "This guest hasn't redeemed their invitation yet. Resend it from Entra or send them the redemption link.", None));
    }

    // Password
    let changed = parse(&u["lastPasswordChangeDateTime"]);
    let changed_txt = changed.map(|d| format!("Last changed {}.", day(&d))).unwrap_or_default();
    let policies = s(&u, "passwordPolicies");
    if guest {
        // Guests sign in with their home account; nothing to check here.
    } else if synced {
        checks.push(check("info", "Password is managed in Active Directory", format!("{changed_txt} Resets and expiry follow your on-premises AD policy.").trim().to_string(), None));
    } else if policies.contains("DisablePasswordExpiration") {
        checks.push(check("ok", "Password never expires", changed_txt.clone(), Some("reset")));
    } else {
        let domain = s(&u, "userPrincipalName").rsplit('@').next().unwrap_or("").to_string();
        let validity = if domain.is_empty() {
            None
        } else {
            graph::get(st, &format!("/domains/{}?$select=passwordValidityPeriodInDays", seg(&domain)))
                .await
                .ok()
                .and_then(|d| d["passwordValidityPeriodInDays"].as_i64())
        };
        match (validity, changed) {
            (Some(days), Some(c)) if days > 0 && days < NEVER_EXPIRES => {
                let expires = c + CDuration::days(days);
                if expires <= now {
                    checks.push(check("bad", "Password has expired", format!("It expired on {} ({days}-day policy). Sign-ins fail with error 50055 until it's changed.", day(&expires)), Some("reset")));
                } else if expires - now < CDuration::days(14) {
                    checks.push(check("warn", "Password expires soon", format!("Expires on {}. {changed_txt}", day(&expires)), Some("reset")));
                } else {
                    checks.push(check("ok", "Password is current", format!("Expires on {}. {changed_txt}", day(&expires)), Some("reset")));
                }
            }
            _ => checks.push(check("ok", "Password doesn't expire", format!("Your tenant's policy doesn't expire passwords. {changed_txt}").trim().to_string(), Some("reset"))),
        }
    }

    // User risk (Identity Protection)
    match risk {
        Ok(r) => {
            let state_ = s(&r, "riskState");
            let level = s(&r, "riskLevel");
            if state_ == "atRisk" || state_ == "confirmedCompromised" {
                let detail = s(&r, "riskDetail");
                let when = parse(&r["riskLastUpdatedDateTime"]).map(|d| format!(" Last updated {}.", day(&d))).unwrap_or_default();
                checks.push(check(
                    "bad",
                    if state_ == "confirmedCompromised" { "Marked as compromised".to_string() } else { format!("Flagged as {level} risk") },
                    format!("Identity Protection flagged this account{}.{when} Risk-based Conditional Access can block sign-in or force a secure password change until the risk is cleared. Reset the password if you think the account was compromised, then dismiss the risk.",
                        if detail.is_empty() || detail == "none" { String::new() } else { format!(" ({detail})") }),
                    Some("dismissRisk"),
                ));
            } else {
                checks.push(check("ok", "No user risk", "Identity Protection hasn't flagged this account.", None));
            }
        }
        Err(e) if e.to_lowercase().contains("not found") || e.to_lowercase().contains("does not exist") => {
            checks.push(check("ok", "No user risk", "Identity Protection hasn't flagged this account.", None));
        }
        Err(e) => checks.push(check("unknown", "Couldn't check user risk", format!("{e} Needs Entra ID P2 for full detail and a role such as Security Reader."), None)),
    }

    // Authentication methods
    match methods {
        Ok(m) => {
            let names: Vec<&str> = m["value"]
                .as_array()
                .map(|a| a.iter().map(|x| method_name(x["@odata.type"].as_str().unwrap_or(""))).collect())
                .unwrap_or_default();
            let strong: Vec<&str> = names.iter().copied().filter(|n| *n != "Password" && !n.starts_with("Email")).collect();
            let mut unique: Vec<&str> = Vec::new();
            for n in &names {
                if !unique.contains(n) {
                    unique.push(n);
                }
            }
            if guest {
                checks.push(check("info", "MFA happens in their home tenant", "Guests usually register MFA with their own organisation.", None));
            } else if strong.is_empty() {
                checks.push(check("warn", "No MFA method registered", format!("Registered: {}. If MFA is required they'll be asked to set it up when they sign in, which fails if registration is restricted (error 53004). A Temporary Access Pass lets them register safely.", if unique.is_empty() { "nothing".into() } else { unique.join(", ") }), Some("tap")));
            } else {
                checks.push(check("ok", "MFA is registered", unique.join(", "), None));
            }
        }
        Err(e) => checks.push(check("unknown", "Couldn't read authentication methods", format!("{e} Needs a role such as Authentication Administrator."), None)),
    }

    // Licences
    if !guest && u["assignedLicenses"].as_array().map(|a| a.is_empty()).unwrap_or(true) {
        checks.push(check("warn", "No licences", "They can sign in, but Outlook, Teams and other Microsoft 365 apps won't work without a licence.", None));
    }

    // Sessions revoked recently
    if let (Some(valid_from), created) = (parse(&u["signInSessionsValidFromDateTime"]), parse(&u["createdDateTime"])) {
        let after_creation = created.map(|c| valid_from - c > CDuration::hours(1)).unwrap_or(true);
        if after_creation && now - valid_from < CDuration::days(7) {
            checks.push(check("info", "Sessions were revoked recently", format!("On {}. Apps and devices will ask them to sign in again, which can look like a sign-in problem.", day(&valid_from)), None));
        }
    }

    // Directory sync freshness
    if synced {
        if let Some(last) = parse(&u["onPremisesLastSyncDateTime"]) {
            let age = now - last;
            if age > CDuration::days(1) {
                checks.push(check("warn", "Directory sync looks stale", format!("Last synced {} ({}). Password and account changes made in AD may not have reached the cloud.", day(&last), days_ago(&last)), None));
            }
        }
    }

    // Last successful sign-in
    if let Ok(v) = si {
        let a = &v["signInActivity"];
        if let Some(d) = parse(&a["lastSuccessfulSignInDateTime"]).or_else(|| parse(&a["lastSignInDateTime"])) {
            checks.push(check("info", "Last successful sign-in", format!("{} ({}).", day(&d), days_ago(&d)), None));
        }
    }

    Ok(json!({
        "user": { "id": s(&u, "id"), "displayName": s(&u, "displayName"), "userPrincipalName": s(&u, "userPrincipalName"), "synced": synced, "guest": guest },
        "checks": checks,
    }))
}

#[tauri::command]
pub async fn dismiss_user_risk(app: AppHandle, state: State<'_, AppState>, id: String) -> Res<()> {
    let who = state.who().await;
    let upn = graph::get(&state, &format!("/users/{}?$select=userPrincipalName", seg(&id)))
        .await
        .map(|u| s(&u, "userPrincipalName"))
        .unwrap_or_else(|_| id.clone());
    let r = graph::post(&state, "/identityProtection/riskyUsers/dismiss", &json!({ "userIds": [id] })).await;
    audit::record(&app, &who, "Dismiss user risk", &upn, r.is_ok(), r.as_ref().err().map(|e| e.as_str()).unwrap_or(""));
    r.map(|_| ())
}
