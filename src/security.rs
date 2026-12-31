//! Security posture report: MFA registration, admins without MFA, how MFA is enforced
//! (security defaults or Conditional Access), legacy authentication, global admin count,
//! inactive guests and Secure Score, each with a plain Good / Review / At risk result.

use crate::commands::{s, Res};
use crate::graph;
use crate::session::missing_permission;
use crate::state::AppState;
use chrono::{Duration as CDuration, Utc};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use tauri::{AppHandle, State};

/// People who haven't registered MFA, out of enabled, licensed members, and the finding for it.
pub(crate) fn registration_finding(members: &[&Value], reg_by_id: &HashMap<String, &Value>) -> (Value, Vec<Value>) {
    let licensed: Vec<&&Value> = members.iter().filter(|u| u["assignedLicenses"].as_array().is_some_and(|a| !a.is_empty())).collect();
    let not_registered: Vec<Value> = licensed
        .iter()
        .filter(|u| reg_by_id.get(&s(u, "id")).is_some_and(|r| r["isMfaRegistered"] != true))
        .map(|u| {
            json!({ "displayName": s(u, "displayName"), "userPrincipalName": s(u, "userPrincipalName"),
                "methods": reg_by_id.get(&s(u, "id")).map(|r| r["methodsRegistered"].as_array().into_iter().flatten().filter_map(|m| m.as_str()).collect::<Vec<_>>().join(", ")).unwrap_or_default(),
                "lastSignIn": u["signInActivity"]["lastSignInDateTime"] })
        })
        .collect();
    let ok = licensed.len() - not_registered.len();
    let p = pct(ok, licensed.len());
    let f = finding(
        "MFA registration",
        if p >= 95.0 { "Good" } else if p >= 80.0 { "Review" } else { "At risk" },
        format!("{ok} of {} enabled, licensed users ({p:.0}%) have registered MFA", licensed.len()),
    );
    (f, not_registered)
}

/// How MFA is enforced, from security defaults and Conditional Access. `None` = couldn't be read.
pub(crate) fn enforcement_finding(defaults_on: Option<bool>, ca: Option<&[Value]>) -> Value {
    let mfa_ca = ca.into_iter().flatten().filter(|p| requires_mfa_for_all(p)).map(|p| s(p, "displayName")).collect::<Vec<_>>();
    if defaults_on.is_none() && ca.is_none() {
        finding("MFA enforcement", "Couldn't check", "Needs the Policy.Read.All permission")
    } else if !mfa_ca.is_empty() {
        finding("MFA enforcement", "Good", format!("Conditional Access requires MFA for all users: {}", mfa_ca.join(", ")))
    } else if defaults_on == Some(true) {
        finding("MFA enforcement", "Good", "Security defaults are on (MFA for everyone, legacy authentication blocked)")
    } else if ca.is_some_and(|c| c.iter().any(|p| s(p, "state") == "enabled")) {
        finding("MFA enforcement", "Review", "Conditional Access is on, but no policy requires MFA for all users and all apps. Check the policies cover everyone")
    } else {
        finding("MFA enforcement", "At risk", "Neither security defaults nor a Conditional Access policy requires MFA")
    }
}

/// Conditional Access policies with their state and what they do, in words.
pub(crate) fn ca_rows(policies: &[Value]) -> Vec<Value> {
    policies
        .iter()
        .map(|p| json!({ "name": s(p, "displayName"), "state": match s(p, "state").as_str() {
            "enabled" => "On", "disabled" => "Off", "enabledForReportingButNotEnforced" => "Report-only", x => x }.to_string(),
            "summary": ca_summary(p), "requiresMfaForAll": requires_mfa_for_all(p), "blocksLegacy": blocks_legacy(p) }))
        .collect()
}

const GLOBAL_ADMIN: &str = "62e90394-69f5-4237-9190-012177145e10";

/// Client apps that use legacy (basic) authentication, as sign-in logs name them.
pub(crate) const LEGACY_CLIENTS: [&str; 12] = [
    "Authenticated SMTP", "AutoDiscover", "Exchange ActiveSync", "Exchange Online PowerShell", "Exchange Web Services", "IMAP4",
    "MAPI Over HTTP", "Offline Address Book", "Other clients", "Outlook Anywhere (RPC over HTTP)", "POP3", "Reporting Web Services",
];

fn finding(area: &str, status: &str, detail: impl Into<String>) -> Value {
    json!({ "area": area, "status": status, "detail": detail.into() })
}

fn pct(n: usize, of: usize) -> f64 {
    if of == 0 { 100.0 } else { n as f64 * 100.0 / of as f64 }
}

/// A Conditional Access policy that requires MFA (or an authentication strength) for all users.
fn requires_mfa_for_all(p: &Value) -> bool {
    let users = &p["conditions"]["users"]["includeUsers"];
    let all_users = users.as_array().is_some_and(|a| a.iter().any(|u| u == "All"));
    let all_apps = p["conditions"]["applications"]["includeApplications"].as_array().is_some_and(|a| a.iter().any(|x| x == "All"));
    let mfa = p["grantControls"]["builtInControls"].as_array().is_some_and(|a| a.iter().any(|c| c == "mfa"))
        || !p["grantControls"]["authenticationStrength"].is_null();
    s(p, "state") == "enabled" && all_users && all_apps && mfa
}

/// A Conditional Access policy that blocks legacy authentication clients.
fn blocks_legacy(p: &Value) -> bool {
    let types: Vec<String> = p["conditions"]["clientAppTypes"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect();
    let block = p["grantControls"]["builtInControls"].as_array().is_some_and(|a| a.iter().any(|c| c == "block"));
    s(p, "state") == "enabled" && block && (types.iter().any(|t| t == "exchangeActiveSync") || types.iter().any(|t| t == "other"))
}

fn ca_summary(p: &Value) -> String {
    let list = |v: &Value| v.as_array().into_iter().flatten().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", ");
    let grants = list(&p["grantControls"]["builtInControls"]);
    let users = list(&p["conditions"]["users"]["includeUsers"]);
    let groups = p["conditions"]["users"]["includeGroups"].as_array().map(|a| a.len()).unwrap_or(0);
    let roles = p["conditions"]["users"]["includeRoles"].as_array().map(|a| a.len()).unwrap_or(0);
    let mut who = Vec::new();
    if !users.is_empty() {
        who.push(format!("users: {users}"));
    }
    if groups > 0 {
        who.push(format!("{groups} group(s)"));
    }
    if roles > 0 {
        who.push(format!("{roles} admin role(s)"));
    }
    let strength = if p["grantControls"]["authenticationStrength"].is_null() { String::new() } else { " (authentication strength)".into() };
    format!("Applies to {}; grant: {}{strength}", if who.is_empty() { "nobody".into() } else { who.join(", ") }, if grants.is_empty() { "session controls only".into() } else { grants })
}

#[tauri::command]
pub async fn security_report(app: AppHandle, state: State<'_, AppState>) -> Res<Value> {
    let st: &AppState = &state;
    let since = (Utc::now() - CDuration::days(30)).format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let base = "id,displayName,userPrincipalName,accountEnabled,userType,createdDateTime,assignedLicenses";
    let users_path = format!("/users?$select={base},signInActivity&$top=999");
    let (users_si, reg, roles, defaults, ca, score) = tokio::join!(
        graph::get_all(st, &users_path, false, 100_000),
        graph::get_all(st, "/reports/authenticationMethods/userRegistrationDetails?$top=999", false, 100_000),
        graph::get(st, "/directoryRoles?$expand=members($select=id,displayName,userPrincipalName)"),
        graph::get(st, "/policies/identitySecurityDefaultsEnforcementPolicy"),
        graph::get_all(st, "/identity/conditionalAccess/policies", false, 500),
        graph::get(st, "/security/secureScores?$top=1"),
    );
    let mut notes: Vec<String> = Vec::new();
    let mut needs: HashSet<&str> = HashSet::new();
    let (users, have_signins) = match users_si {
        Ok(u) => (u, true),
        Err(_) => {
            notes.push("Last sign-in dates need Entra ID P1 or P2, so inactive accounts aren't checked.".into());
            (graph::get_all(st, &format!("/users?$select={base}&$top=999"), false, 100_000).await?, false)
        }
    };
    let members: Vec<&Value> = users.iter().filter(|u| s(u, "userType") != "Guest" && u["accountEnabled"] == true).collect();
    let mut findings = Vec::new();

    // MFA registration
    let reg = match reg {
        Ok(r) => Some(r),
        Err(e) => {
            notes.push(format!("Couldn't read MFA registration ({e}). It needs Entra ID P1 or P2 and the Reports Reader, Security Reader or Global Reader role."));
            findings.push(finding("MFA registration", "Couldn't check", "Needs Entra ID P1 or P2"));
            None
        }
    };
    let reg_by_id: HashMap<String, &Value> = reg.iter().flatten().map(|r| (s(r, "id"), r)).collect();
    let registered = |id: &str| reg_by_id.get(id).map(|r| r["isMfaRegistered"] == true);
    let mut not_registered: Vec<Value> = Vec::new();
    if reg.is_some() {
        let (f, list) = registration_finding(&members, &reg_by_id);
        not_registered = list;
        findings.push(f);
    }

    // Admins
    let mut admins: HashMap<String, (Value, Vec<String>)> = HashMap::new();
    let mut global = Vec::new();
    match &roles {
        Ok(r) => {
            for role in r["value"].as_array().into_iter().flatten() {
                for m in role["members"].as_array().into_iter().flatten().filter(|m| m["@odata.type"] == "#microsoft.graph.user") {
                    let e = admins.entry(s(m, "id")).or_insert_with(|| (m.clone(), vec![]));
                    e.1.push(s(role, "displayName"));
                    if s(role, "roleTemplateId") == GLOBAL_ADMIN {
                        global.push(s(m, "userPrincipalName"));
                    }
                }
            }
        }
        Err(e) => notes.push(format!("Couldn't read admin roles: {e}")),
    }
    let mut admin_rows: Vec<Value> = admins
        .iter()
        .map(|(id, (m, roles))| {
            let mfa = match registered(id) {
                Some(true) => "Registered",
                Some(false) => "Not registered",
                None => if reg.is_some() { "Unknown" } else { "Couldn't check" },
            };
            let enabled = users.iter().find(|u| s(u, "id") == *id).map(|u| u["accountEnabled"] == true).unwrap_or(true);
            json!({ "displayName": s(m, "displayName"), "userPrincipalName": s(m, "userPrincipalName"), "roles": roles.join(", "), "mfa": mfa, "enabled": enabled })
        })
        .collect();
    admin_rows.sort_by_key(|a| (a["mfa"] == "Registered", s(a, "displayName").to_lowercase()));
    if roles.is_ok() {
        let without: Vec<String> = admin_rows.iter().filter(|a| a["mfa"] == "Not registered" && a["enabled"] == true).map(|a| s(a, "userPrincipalName")).collect();
        if reg.is_some() {
            findings.push(if without.is_empty() {
                finding("Admins without MFA", "Good", format!("All {} admins have registered MFA", admin_rows.len()))
            } else {
                finding("Admins without MFA", "At risk", format!("{} admin(s) haven't registered MFA: {}", without.len(), without.join(", ")))
            });
        }
        let n = global.len();
        findings.push(finding(
            "Global administrators",
            if (2..=4).contains(&n) { "Good" } else { "Review" },
            match n {
                0 => "No global administrators found".to_string(),
                1 => format!("Only one global administrator ({}). Keep a second, break-glass account", global[0]),
                2..=4 => format!("{n} global administrators"),
                _ => format!("{n} global administrators. Microsoft recommends fewer than five; use narrower roles where possible"),
            },
        ));
    }

    // How MFA is enforced
    let defaults_on = match &defaults {
        Ok(d) => Some(d["isEnabled"] == true),
        Err(e) => {
            if missing_permission(e) {
                needs.insert("Policy.Read.All");
            }
            None
        }
    };
    let ca = match ca {
        Ok(p) => Some(p),
        Err(e) => {
            if missing_permission(&e) {
                needs.insert("Policy.Read.All");
            } else {
                notes.push(format!("Couldn't read Conditional Access policies: {e}"));
            }
            None
        }
    };
    let ca_rows = ca_rows(ca.as_deref().unwrap_or_default());
    let legacy_ca = ca.iter().flatten().filter(|p| blocks_legacy(p)).map(|p| s(p, "displayName")).collect::<Vec<_>>();
    findings.push(enforcement_finding(defaults_on, ca.as_deref()));

    // Legacy authentication
    let mut legacy: HashMap<(String, String), (usize, usize, String)> = HashMap::new();
    let mut legacy_err = None;
    for client in LEGACY_CLIENTS {
        let filter = format!("createdDateTime ge {since} and clientAppUsed eq '{client}'");
        let path = format!("/auditLogs/signIns?$filter={}&$select=userPrincipalName,clientAppUsed,createdDateTime,status&$top=999", urlencoding::encode(&filter));
        match graph::get_all(st, &path, false, 2000).await {
            Ok(rows) => {
                for r in rows {
                    let e = legacy.entry((s(&r, "userPrincipalName"), s(&r, "clientAppUsed"))).or_insert((0, 0, String::new()));
                    if r["status"]["errorCode"].as_i64() == Some(0) {
                        e.0 += 1;
                    } else {
                        e.1 += 1;
                    }
                    let when = s(&r, "createdDateTime");
                    if when > e.2 {
                        e.2 = when;
                    }
                }
            }
            Err(e) => {
                legacy_err = Some(e);
                break;
            }
        }
    }
    let mut legacy_rows: Vec<Value> = legacy
        .iter()
        .map(|((upn, client), (ok, failed, last))| json!({ "userPrincipalName": upn, "client": client, "succeeded": ok, "failed": failed, "lastSeen": last }))
        .collect();
    legacy_rows.sort_by_key(|r| (std::cmp::Reverse(r["succeeded"].as_u64().unwrap_or(0)), s(r, "userPrincipalName")));
    let blocked = defaults_on == Some(true) || !legacy_ca.is_empty();
    let succeeded: usize = legacy.values().map(|v| v.0).sum();
    let users_ok: HashSet<&String> = legacy.iter().filter(|(_, v)| v.0 > 0).map(|((u, _), _)| u).collect();
    findings.push(match (&legacy_err, succeeded) {
        (Some(e), _) => finding("Legacy authentication", if blocked { "Good" } else { "Couldn't check" },
            format!("{}Couldn't read sign-in logs ({e}); they need Entra ID P1 or P2", if blocked { "Blocked by policy. " } else { "" })),
        (None, 0) if blocked => finding("Legacy authentication", "Good", format!("Blocked ({}) and no successful legacy sign-ins in the last 30 days",
            if !legacy_ca.is_empty() { format!("Conditional Access: {}", legacy_ca.join(", ")) } else { "security defaults".into() })),
        (None, 0) => finding("Legacy authentication", "Review", "No successful legacy sign-ins in the last 30 days, but nothing blocks them. Block legacy authentication with Conditional Access"),
        (None, n) => finding("Legacy authentication", "At risk", format!("{n} successful legacy sign-ins by {} account(s) in the last 30 days{}", users_ok.len(),
            if blocked { "" } else { ", and nothing blocks legacy authentication" })),
    });

    // Inactive accounts
    let cutoff = (Utc::now() - CDuration::days(90)).to_rfc3339();
    let last = |u: &Value| {
        let si = &u["signInActivity"];
        [s(si, "lastSignInDateTime"), s(si, "lastNonInteractiveSignInDateTime")].into_iter().max().unwrap_or_default()
    };
    let stale = |u: &Value| u["accountEnabled"] == true && s(u, "createdDateTime") < cutoff && last(u) < cutoff;
    let inactive_guests: Vec<Value> = if have_signins {
        users.iter().filter(|u| s(u, "userType") == "Guest").filter(|u| stale(u))
            .map(|u| json!({ "displayName": s(u, "displayName"), "userPrincipalName": s(u, "userPrincipalName"), "lastSignIn": last(u), "created": s(u, "createdDateTime") }))
            .collect()
    } else {
        vec![]
    };
    let inactive_members: Vec<Value> = if have_signins {
        members.iter().filter(|u| u["assignedLicenses"].as_array().is_some_and(|a| !a.is_empty())).filter(|u| stale(u))
            .map(|u| json!({ "displayName": s(u, "displayName"), "userPrincipalName": s(u, "userPrincipalName"), "lastSignIn": last(u), "created": s(u, "createdDateTime") }))
            .collect()
    } else {
        vec![]
    };
    if have_signins {
        let guests = users.iter().filter(|u| s(u, "userType") == "Guest").count();
        findings.push(finding("Inactive guests", if inactive_guests.is_empty() { "Good" } else { "Review" },
            format!("{} of {guests} guests haven't signed in for 90+ days", inactive_guests.len())));
        findings.push(finding("Inactive licensed users", if inactive_members.is_empty() { "Good" } else { "Review" },
            format!("{} enabled, licensed users haven't signed in for 90+ days", inactive_members.len())));
    }

    // Secure Score
    let score = score.ok().and_then(|v| v["value"].get(0).cloned());
    let score_json = score.as_ref().map(|sc| {
        let cur = sc["currentScore"].as_f64().unwrap_or(0.0);
        let max = sc["maxScore"].as_f64().unwrap_or(0.0);
        let avg = sc["averageComparativeScores"].as_array().and_then(|a| a.iter().find(|x| s(x, "basis") == "AllTenants")).and_then(|x| x["averageScore"].as_f64());
        let p = if max > 0.0 { cur * 100.0 / max } else { 0.0 };
        findings.push(finding("Microsoft Secure Score", if p >= 60.0 { "Good" } else if p >= 40.0 { "Review" } else { "At risk" },
            format!("{cur:.0} of {max:.0} ({p:.0}%){}", avg.map(|a| format!("; Microsoft 365 average {:.0}%", if max > 0.0 { a * 100.0 / max } else { 0.0 })).unwrap_or_default())));
        json!({ "current": cur, "max": max, "percent": p, "average": avg })
    });

    if !needs.is_empty() {
        notes.push("Security defaults and Conditional Access need the Policy.Read.All permission. Approve it to include them.".into());
    }
    let who = state.who().await;
    crate::audit::record(&app, &who, "Security posture report", &who.tenant_name, true, &format!("{} findings", findings.len()));
    Ok(json!({
        "findings": findings, "notes": notes, "needs": needs.into_iter().collect::<Vec<_>>(),
        "admins": admin_rows, "notRegistered": not_registered, "legacy": legacy_rows,
        "inactiveGuests": inactive_guests, "inactiveMembers": inactive_members,
        "conditionalAccess": ca_rows, "securityDefaults": defaults_on, "secureScore": score_json,
        "globalAdmins": global.len(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_mfa_and_legacy_policies() {
        let mfa = json!({ "state": "enabled", "conditions": { "users": { "includeUsers": ["All"] }, "applications": { "includeApplications": ["All"] } },
            "grantControls": { "builtInControls": ["mfa"] } });
        assert!(requires_mfa_for_all(&mfa));
        let report_only = json!({ "state": "enabledForReportingButNotEnforced", "conditions": mfa["conditions"], "grantControls": mfa["grantControls"] });
        assert!(!requires_mfa_for_all(&report_only));
        let legacy = json!({ "state": "enabled", "conditions": { "clientAppTypes": ["exchangeActiveSync", "other"] }, "grantControls": { "builtInControls": ["block"] } });
        assert!(blocks_legacy(&legacy));
        assert!(!blocks_legacy(&mfa));
        assert!(ca_summary(&mfa).contains("users: All"));
    }
}
