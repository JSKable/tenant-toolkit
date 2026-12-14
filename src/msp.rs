//! Reports across every saved tenant at once: unused licences, licensed accounts
//! that are blocked, people without MFA, Global Administrators, inactive licensed
//! accounts, stale and non-compliant devices, and Secure Score.
//!
//! Each tenant runs on a private copy of its session (see `tenants`), so the
//! tenant shown in the UI doesn't change. Tenants that need an interactive
//! sign-in are listed with the reason instead. Some checks need Entra ID P1/P2 or
//! Intune; when a tenant doesn't have them, that check carries a note.

use crate::commands::{config_dir, s, Res};
use crate::graph;
use crate::state::{load_settings, AppState, Profile};
use crate::tenants;
use chrono::{Duration as CDuration, Utc};
use serde_json::{json, Value};
use std::collections::HashMap;
use tauri::{AppHandle, Emitter, State};
use tokio::task::JoinSet;

const GLOBAL_ADMIN: &str = "62e90394-69f5-4237-9190-012177145e10";
const LIST_MAX: usize = 50;
const STALE_DAYS: i64 = 30;
const INACTIVE_DAYS: i64 = 90;

/// Free, trial and self-service SKUs whose "unused" seats aren't paid for.
const FREE_SKUS: &[&str] = &[
    "FLOW_FREE", "POWER_BI_STANDARD", "TEAMS_EXPLORATORY", "WINDOWS_STORE", "MICROSOFT_BUSINESS_CENTER", "POWERAPPS_VIRAL",
    "POWERAPPS_DEV", "CCIBOTS_PRIVPREV_VIRAL", "STREAM", "RIGHTSMANAGEMENT_ADHOC", "MCOPSTNC", "PHONESYSTEM_VIRTUALUSER",
    "POWER_PAGES_VTRIAL_FOR_MAKERS", "DEVELOPERPACK_E5", "Microsoft_Teams_Exploratory_Dept", "FORMS_PRO", "PROJECT_MADEIRA_PREVIEW_IW_SKU",
];

/// Paid seats that aren't assigned to anyone.
fn unused_licences(skus: &Value) -> Vec<Value> {
    let mut out: Vec<Value> = skus["value"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|k| s(k, "appliesTo") == "User" && s(k, "capabilityStatus") == "Enabled")
        .filter(|k| !FREE_SKUS.iter().any(|f| f.eq_ignore_ascii_case(&s(k, "skuPartNumber"))))
        .filter_map(|k| {
            let enabled = k["prepaidUnits"]["enabled"].as_i64().unwrap_or(0);
            let consumed = k["consumedUnits"].as_i64().unwrap_or(0);
            // Very large pools are free or viral offers, not seats someone pays for.
            (enabled < 10_000 && enabled > consumed).then(|| json!({ "sku": s(k, "skuPartNumber"), "unused": enabled - consumed, "enabled": enabled }))
        })
        .collect();
    out.sort_by(|a, b| b["unused"].as_i64().cmp(&a["unused"].as_i64()));
    out
}

fn person(u: &Value) -> Value {
    let upn = s(u, "userPrincipalName");
    let name = [s(u, "displayName"), s(u, "userDisplayName")].into_iter().find(|n| !n.is_empty()).unwrap_or_default();
    json!({ "displayName": name, "userPrincipalName": upn })
}

fn people(list: &[Value]) -> Value {
    json!({ "count": list.len(), "items": list.iter().take(LIST_MAX).map(person).collect::<Vec<_>>() })
}

/// Devices that haven't checked in for `STALE_DAYS`, and non-compliant ones.
fn device_summary(devices: &[Value], now: chrono::DateTime<Utc>) -> Value {
    let cutoff = (now - CDuration::days(STALE_DAYS)).format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let mut stale: Vec<&Value> = devices.iter().filter(|d| { let t = s(d, "lastSyncDateTime"); !t.is_empty() && t < cutoff }).collect();
    stale.sort_by_key(|d| s(d, "lastSyncDateTime"));
    let noncompliant = devices.iter().filter(|d| s(d, "complianceState") == "noncompliant").count();
    json!({
        "total": devices.len(),
        "stale": stale.len(),
        "noncompliant": noncompliant,
        "staleItems": stale.iter().take(LIST_MAX).map(|d| json!({
            "deviceName": s(d, "deviceName"), "userPrincipalName": s(d, "userPrincipalName"), "lastSync": s(d, "lastSyncDateTime"),
        })).collect::<Vec<_>>(),
    })
}

async fn tenant_report(st: &AppState, p: &Profile) -> Value {
    let now = Utc::now();
    let inactive_cutoff = (now - CDuration::days(INACTIVE_DAYS)).format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let p_blocked = format!(
        "/users?$filter={}&$count=true&$select=id,displayName,userPrincipalName&$top=999",
        urlencoding::encode("accountEnabled eq false and assignedLicenses/$count ne 0")
    );
    let p_mfa = format!(
        "/reports/authenticationMethods/userRegistrationDetails?$filter={}&$select=userPrincipalName,userDisplayName,isAdmin&$top=999",
        urlencoding::encode("isMfaRegistered eq false and userType eq 'member'")
    );
    let p_inactive = format!(
        "/users?$filter={}&$select=id,displayName,userPrincipalName,accountEnabled,assignedLicenses,signInActivity&$top=999",
        urlencoding::encode(&format!("signInActivity/lastSignInDateTime le {inactive_cutoff}"))
    );
    let p_admins = format!("/directoryRoles(roleTemplateId='{GLOBAL_ADMIN}')/members?$select=id,displayName,userPrincipalName");
    let (skus, blocked, mfa, admins, inactive, devices, score) = tokio::join!(
        graph::get(st, "/subscribedSkus"),
        graph::get_all(st, &p_blocked, true, 5000),
        graph::get_all(st, &p_mfa, false, 20000),
        graph::get(st, &p_admins),
        graph::get_all(st, &p_inactive, false, 5000),
        graph::get_all(st, "/deviceManagement/managedDevices?$select=id,deviceName,userPrincipalName,lastSyncDateTime,complianceState&$top=999", false, 20000),
        graph::get(st, "/security/secureScores?$top=1"),
    );

    let mut notes = serde_json::Map::new();
    let mut note = |k: &str, e: &str| {
        notes.insert(k.into(), json!(friendly(e)));
    };

    let licences = match skus {
        Ok(v) => unused_licences(&v),
        Err(e) => { note("licences", &e); vec![] }
    };
    let blocked = blocked.map(|v| people(&v)).unwrap_or_else(|e| { note("blocked", &e); Value::Null });
    let no_mfa = match mfa {
        Ok(v) => {
            let admins: Vec<Value> = v.iter().filter(|u| u["isAdmin"] == true).cloned().collect();
            let mut out = people(&v);
            out["admins"] = people(&admins);
            out
        }
        Err(e) => { note("noMfa", &e); Value::Null }
    };
    let admins = admins
        .map(|v| people(&v["value"].as_array().cloned().unwrap_or_default()))
        .unwrap_or_else(|e| { note("globalAdmins", &e); Value::Null });
    let inactive = match inactive {
        Ok(v) => {
            let licensed: Vec<Value> = v
                .into_iter()
                .filter(|u| u["accountEnabled"] == true && u["assignedLicenses"].as_array().map(|a| !a.is_empty()).unwrap_or(false))
                .collect();
            people(&licensed)
        }
        Err(e) => { note("inactive", &e); Value::Null }
    };
    let devices = devices.map(|v| device_summary(&v, now)).unwrap_or_else(|e| { note("devices", &e); Value::Null });
    let score = score
        .ok()
        .and_then(|v| v["value"].get(0).cloned())
        .map(|sc| json!({ "current": sc["currentScore"], "max": sc["maxScore"] }))
        .unwrap_or(Value::Null);

    json!({
        "profileId": p.id, "tenantId": p.tenant_id, "tenantName": p.tenant_name, "account": p.account, "ok": true,
        "unusedLicences": licences.iter().map(|l| l["unused"].as_i64().unwrap_or(0)).sum::<i64>(),
        "licences": licences, "blocked": blocked, "noMfa": no_mfa, "globalAdmins": admins,
        "inactive": inactive, "devices": devices, "secureScore": score, "notes": notes,
    })
}

/// Shortens the errors a tenant without the right licence gives.
fn friendly(e: &str) -> String {
    let l = e.to_lowercase();
    if l.contains("premium") || l.contains("p1") || l.contains("aad_premium") || l.contains("license") || l.contains("licence") {
        "Needs Entra ID P1 or P2".into()
    } else if l.contains("intune") || l.contains("not supported for this tenant") {
        "No Intune in this tenant".into()
    } else if l.contains("forbidden") || l.contains("authorization") || l.contains("insufficient privileges") || l.contains("access is denied") {
        "Your account isn't allowed to read this here".into()
    } else {
        e.to_string()
    }
}

fn not_included(p: &Profile, why: &str) -> Value {
    json!({ "profileId": p.id, "tenantId": p.tenant_id, "tenantName": p.tenant_name, "account": p.account, "ok": false, "error": why })
}

/// Runs the report for every saved tenant (one account per tenant), emitting
/// `msp-tenant` with each tenant's result as it finishes.
#[tauri::command]
pub async fn all_tenants_report(app: AppHandle, state: State<'_, AppState>) -> Res<Vec<Value>> {
    let mut profiles = load_settings(config_dir(&app)).profiles;
    if profiles.is_empty() {
        return Err("Add a tenant first".into());
    }
    // One account per tenant: the one you're using now, then the most recently used.
    let current = state.who().await.profile_id;
    profiles.sort_by_key(|p| (p.id != current, std::cmp::Reverse(p.last_used.clone())));
    let mut by_tenant: HashMap<String, Vec<Profile>> = HashMap::new();
    let mut order = Vec::new();
    for p in profiles {
        let key = p.tenant_id.to_lowercase();
        if !by_tenant.contains_key(&key) {
            order.push(key.clone());
        }
        by_tenant.entry(key).or_default().push(p);
    }

    let mut out = Vec::new();
    let mut jobs = JoinSet::new();
    for key in order {
        let candidates = by_tenant.remove(&key).unwrap_or_default();
        let mut last_err = String::new();
        let mut opened = None;
        for p in &candidates {
            match tenants::open(&state, p).await {
                Ok(sc) => {
                    opened = Some((sc, p.clone()));
                    break;
                }
                Err(e) => last_err = e,
            }
        }
        match opened {
            Some((sc, p)) => {
                jobs.spawn(async move {
                    let v = tenant_report(&sc, &p).await;
                    (sc, v)
                });
            }
            None => {
                let v = not_included(&candidates[0], &format!("Sign in to include this tenant ({last_err})"));
                let _ = app.emit("msp-tenant", &v);
                out.push(v);
            }
        }
    }
    while let Some(done) = jobs.join_next().await {
        if let Ok((sc, v)) = done {
            let _ = app.emit("msp-tenant", &v);
            tenants::give_back(&state, sc).await;
            out.push(v);
        }
    }
    out.sort_by_key(|v| s(v, "tenantName").to_lowercase());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unused_paid_seats_only() {
        let skus = json!({ "value": [
            { "skuPartNumber": "SPE_E3", "appliesTo": "User", "capabilityStatus": "Enabled", "prepaidUnits": { "enabled": 10 }, "consumedUnits": 7 },
            { "skuPartNumber": "O365_BUSINESS_PREMIUM", "appliesTo": "User", "capabilityStatus": "Enabled", "prepaidUnits": { "enabled": 5 }, "consumedUnits": 5 },
            { "skuPartNumber": "FLOW_FREE", "appliesTo": "User", "capabilityStatus": "Enabled", "prepaidUnits": { "enabled": 10000 }, "consumedUnits": 3 },
            { "skuPartNumber": "POWER_BI_STANDARD", "appliesTo": "User", "capabilityStatus": "Enabled", "prepaidUnits": { "enabled": 50 }, "consumedUnits": 3 },
            { "skuPartNumber": "VISIO", "appliesTo": "User", "capabilityStatus": "Suspended", "prepaidUnits": { "enabled": 5 }, "consumedUnits": 0 },
            { "skuPartNumber": "INTUNE_A_D", "appliesTo": "Company", "capabilityStatus": "Enabled", "prepaidUnits": { "enabled": 5 }, "consumedUnits": 0 },
        ]});
        assert_eq!(unused_licences(&skus), [json!({ "sku": "SPE_E3", "unused": 3, "enabled": 10 })]);
    }

    #[test]
    fn stale_and_noncompliant_devices() {
        let now = chrono::DateTime::parse_from_rfc3339("2026-12-14T00:00:00Z").unwrap().with_timezone(&Utc);
        let d = |name: &str, sync: &str, c: &str| json!({ "deviceName": name, "lastSyncDateTime": sync, "complianceState": c });
        let v = device_summary(&[d("A", "2026-12-13T00:00:00Z", "compliant"), d("B", "2026-10-01T00:00:00Z", "noncompliant"), d("C", "", "noncompliant")], now);
        assert_eq!((v["total"].as_u64(), v["stale"].as_u64(), v["noncompliant"].as_u64()), (Some(3), Some(1), Some(2)));
        assert_eq!(v["staleItems"][0]["deviceName"], "B");
    }

    #[test]
    fn licence_errors_read_plainly() {
        assert_eq!(friendly("Tenant does not have a SKU required for this call: AAD_PREMIUM"), "Needs Entra ID P1 or P2");
        assert_eq!(friendly("Something else"), "Something else");
    }
}
