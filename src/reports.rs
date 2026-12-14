//! Client-ready reports: which apps sign in with Entra ID and who can use them,
//! and an Intune device report in plain language.

use crate::commands::{s, Res};
use crate::devices::{hint, BETA, DEVICES};
use crate::graph::{self, seg};
use crate::state::AppState;
use chrono::{Duration as CDuration, Utc};
use serde_json::{json, Value};
use std::collections::HashMap;
use tauri::{AppHandle, State};

// ---------------------------------------------------------------- apps that sign in with Entra ID

/// Microsoft's own tenants: their apps (Teams, SharePoint…) aren't what a client means by "our systems".
const MICROSOFT_TENANTS: [&str; 2] = ["f8cdef31-a31e-4b4a-93e4-5f571e91255a", "72f988bf-86f1-41af-91ab-2d7cd011db47"];
const DEFAULT_ACCESS: &str = "00000000-0000-0000-0000-000000000000";

fn sso_label(mode: &str) -> &'static str {
    match mode {
        "saml" => "SAML",
        "oidc" => "OpenID Connect",
        "password" => "Password-based",
        "linked" => "Linked",
        "notSupported" => "Not supported",
        "" => "OpenID Connect / OAuth",
        _ => "Other",
    }
}

/// The tenant's enterprise apps (the ones Entra lists under Enterprise applications),
/// third-party ones first.
#[tauri::command]
pub async fn list_entra_apps(state: State<'_, AppState>) -> Res<Vec<Value>> {
    let path = format!(
        "/servicePrincipals?$filter={}&$select=id,appId,displayName,appRoleAssignmentRequired,accountEnabled,appOwnerOrganizationId,preferredSingleSignOnMode,homepage&$count=true&$top=999",
        urlencoding::encode("tags/any(t:t eq 'WindowsAzureActiveDirectoryIntegratedApp')")
    );
    let sps = graph::get_all(&state, &path, true, 5000).await?;
    let mut out: Vec<Value> = sps
        .iter()
        .map(|sp| {
            let microsoft = MICROSOFT_TENANTS.contains(&s(sp, "appOwnerOrganizationId").to_lowercase().as_str());
            json!({
                "id": s(sp, "id"), "appId": s(sp, "appId"), "displayName": s(sp, "displayName"),
                "assignmentRequired": sp["appRoleAssignmentRequired"].as_bool().unwrap_or(false),
                "enabled": sp["accountEnabled"].as_bool().unwrap_or(true),
                "sso": sso_label(&s(sp, "preferredSingleSignOnMode")), "microsoft": microsoft,
            })
        })
        .collect();
    out.sort_by_key(|a| (a["microsoft"] == true, s(a, "displayName").to_lowercase()));
    Ok(out)
}

/// Latest sign-in per user for one app over `days`, from the sign-in logs (needs P1).
async fn app_sign_ins(st: &AppState, app_id: &str, days: i64) -> Result<HashMap<String, (String, String)>, String> {
    let since = (Utc::now() - CDuration::days(days)).format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let filter = format!("appId eq '{app_id}' and createdDateTime ge {since}");
    let path = format!(
        "/auditLogs/signIns?$filter={}&$select=userId,userPrincipalName,userDisplayName,createdDateTime,status&$top=999",
        urlencoding::encode(&filter)
    );
    let rows = graph::get_all(st, &path, false, 20_000).await?;
    let mut latest: HashMap<String, (String, String)> = HashMap::new(); // upn -> (time, name)
    for r in rows.iter().filter(|r| r["status"]["errorCode"].as_i64().unwrap_or(0) == 0) {
        let upn = s(r, "userPrincipalName").to_lowercase();
        let t = s(r, "createdDateTime");
        if upn.is_empty() {
            continue;
        }
        let e = latest.entry(upn).or_insert_with(|| (String::new(), s(r, "userDisplayName")));
        if t > e.0 {
            e.0 = t;
        }
    }
    Ok(latest)
}

/// Who can use each chosen app: people and groups assigned to it (groups optionally
/// expanded to their members), and optionally who actually signed in to it recently.
/// One row per app and person (or group, when not expanded).
#[tauri::command]
pub async fn app_access_report(
    app: AppHandle,
    state: State<'_, AppState>,
    app_ids: Vec<String>,
    expand_groups: bool,
    sign_in_days: Option<i64>,
) -> Res<Value> {
    let st: &AppState = &state;
    if app_ids.is_empty() {
        return Err("Choose at least one app".into());
    }
    let mut rows: Vec<Value> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let mut group_cache: HashMap<String, Result<Vec<Value>, String>> = HashMap::new();

    for id in &app_ids {
        let sp = graph::get(st, &format!("/servicePrincipals/{}?$select=id,appId,displayName,appRoleAssignmentRequired,appRoles,preferredSingleSignOnMode", seg(id))).await?;
        let name = s(&sp, "displayName");
        let required = sp["appRoleAssignmentRequired"].as_bool().unwrap_or(false);
        let roles: HashMap<String, String> = sp["appRoles"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|r| (s(r, "id"), s(r, "displayName")))
            .collect();
        let role_name = |rid: &str| if rid == DEFAULT_ACCESS || rid.is_empty() { "Default access".to_string() } else { roles.get(rid).cloned().unwrap_or_else(|| rid.to_string()) };
        let assigned = graph::get_all(st, &format!("/servicePrincipals/{}/appRoleAssignedTo?$top=999", seg(id)), false, 20_000).await?;
        let signins = match sign_in_days {
            Some(days) => match app_sign_ins(st, &s(&sp, "appId"), days).await {
                Ok(m) => Some(m),
                Err(e) => {
                    notes.push(format!("{name}: sign-ins not included ({e}). Sign-in logs need Entra ID P1 or P2."));
                    None
                }
            },
            None => None,
        };
        let base = |via: &str, who: &str, upn: &str, kind: &str, role: &str| {
            let last = signins.as_ref().and_then(|m| m.get(&upn.to_lowercase())).map(|(t, _)| t.clone()).unwrap_or_default();
            json!({
                "app": name, "assignmentRequired": required, "sso": sso_label(&s(&sp, "preferredSingleSignOnMode")),
                "kind": kind, "name": who, "userPrincipalName": upn, "access": via, "role": role, "lastSignIn": last,
            })
        };
        let mut seen_users: std::collections::HashSet<String> = std::collections::HashSet::new();
        for a in &assigned {
            let ptype = s(a, "principalType");
            let role = role_name(&s(a, "appRoleId"));
            match ptype.as_str() {
                "User" => {
                    let u = graph::get(st, &format!("/users/{}?$select=displayName,userPrincipalName", seg(&s(a, "principalId")))).await.unwrap_or(Value::Null);
                    let upn = s(&u, "userPrincipalName");
                    seen_users.insert(upn.to_lowercase());
                    rows.push(base("Assigned directly", &s(a, "principalDisplayName"), &upn, "User", &role));
                }
                "Group" if expand_groups => {
                    let gid = s(a, "principalId");
                    if !group_cache.contains_key(&gid) {
                        let path = format!("/groups/{}/transitiveMembers/microsoft.graph.user?$select=displayName,userPrincipalName&$count=true&$top=999", seg(&gid));
                        group_cache.insert(gid.clone(), graph::get_all(st, &path, true, 20_000).await);
                    }
                    let gname = s(a, "principalDisplayName");
                    match &group_cache[&gid] {
                        Ok(members) => {
                            for m in members {
                                let upn = s(m, "userPrincipalName");
                                seen_users.insert(upn.to_lowercase());
                                rows.push(base(&format!("Through group {gname}"), &s(m, "displayName"), &upn, "User", &role));
                            }
                        }
                        Err(e) => notes.push(format!("{name}: couldn't list members of {gname} ({e})")),
                    }
                }
                "Group" => rows.push(base("Assigned group", &s(a, "principalDisplayName"), "", "Group", &role)),
                _ => rows.push(base("Assigned", &s(a, "principalDisplayName"), "", &ptype, &role)),
            }
        }
        // People who signed in without being assigned: possible when assignment isn't required.
        if let Some(m) = &signins {
            let mut extra: Vec<(&String, &(String, String))> = m.iter().filter(|(upn, _)| !seen_users.contains(*upn)).collect();
            extra.sort_by_key(|(upn, _)| (*upn).clone());
            for (upn, (_, display)) in extra {
                rows.push(base(if required { "Signed in (not assigned)" } else { "Signed in (assignment not required)" }, display, upn, "User", ""));
            }
        }
        if !required && signins.is_none() {
            notes.push(format!("{name} doesn't require assignment, so anyone in the tenant can sign in to it. Include sign-ins to see who actually uses it."));
        }
    }
    let who = state.who().await;
    crate::audit::record(&app, &who, "Export app access report", &who.tenant_name, true, &format!("{} apps, {} rows", app_ids.len(), rows.len()));
    Ok(json!({ "rows": rows, "notes": notes }))
}

// ---------------------------------------------------------------- Intune device report

/// "Windows 11 24H2" from "10.0.26100.2314"; macOS and others as they come.
fn os_name(os: &str, version: &str) -> String {
    if os.to_lowercase().contains("windows") {
        let build: u32 = version.split('.').nth(2).and_then(|b| b.parse().ok()).unwrap_or(0);
        let name = match build {
            26200 => "Windows 11 25H2",
            26100 => "Windows 11 24H2",
            22631 => "Windows 11 23H2",
            22621 => "Windows 11 22H2",
            22000 => "Windows 11 21H2",
            19045 => "Windows 10 22H2",
            19044 => "Windows 10 21H2",
            19043 => "Windows 10 21H1",
            19042 => "Windows 10 20H2",
            b if b >= 22000 => "Windows 11",
            b if b > 0 => "Windows 10",
            _ => "Windows",
        };
        return name.to_string();
    }
    if os.to_lowercase().contains("mac") {
        return format!("macOS {version}").trim().to_string();
    }
    format!("{os} {version}").trim().to_string()
}

fn enrolment_label(t: &str) -> &'static str {
    match t {
        "windowsAzureADJoin" => "Entra join",
        "windowsAutoEnrollment" => "Automatic enrolment (Entra join or Group Policy)",
        "windowsAzureADJoinUsingDeviceAuth" => "Autopilot self-deploying / pre-provisioned",
        "windowsBulkUserless" | "windowsBulkAzureDomainJoin" => "Provisioning package",
        "windowsCoManagement" => "Co-management (Configuration Manager)",
        "userEnrollment" => "User enrolment (Company Portal / Settings)",
        "deviceEnrollmentManager" => "Device enrolment manager",
        "appleBulkWithUser" | "appleBulkWithoutUser" => "Apple Automated Device Enrolment",
        "appleUserEnrollment" | "appleUserEnrollmentWithServiceAccount" => "Apple User Enrolment (BYOD)",
        "" | "unknown" => "Unknown",
        _ => "Other",
    }
}

fn join_label(t: &str) -> &'static str {
    match t {
        "azureADJoined" => "Entra joined",
        "hybridAzureADJoined" => "Hybrid joined",
        "azureADRegistered" => "Entra registered",
        _ => "",
    }
}

/// "Fully managed" (company-owned and joined, or Apple Automated Device Enrolment)
/// or "Partially managed" (personal, registered only, or BYOD user enrolment).
fn management(d: &Value) -> &'static str {
    let owner = s(d, "managedDeviceOwnerType");
    let join = s(d, "joinType");
    let enrol = s(d, "deviceEnrollmentType");
    let byod_enrol = matches!(enrol.as_str(), "appleUserEnrollment" | "appleUserEnrollmentWithServiceAccount");
    if owner == "personal" || join == "azureADRegistered" || byod_enrol {
        return "Partially managed";
    }
    let joined = matches!(join.as_str(), "azureADJoined" | "hybridAzureADJoined");
    let corporate_enrol = matches!(
        enrol.as_str(),
        "windowsAzureADJoin" | "windowsAutoEnrollment" | "windowsAzureADJoinUsingDeviceAuth" | "windowsBulkUserless" | "windowsBulkAzureDomainJoin"
            | "windowsCoManagement" | "appleBulkWithUser" | "appleBulkWithoutUser" | "deviceEnrollmentManager"
    );
    if owner == "company" && (joined || corporate_enrol || d["autopilotEnrolled"] == true) {
        return "Fully managed";
    }
    if owner == "company" {
        return "Fully managed (company-owned)";
    }
    "Unknown"
}

fn compliance_label(c: &str) -> &'static str {
    match c {
        "compliant" => "Compliant",
        "noncompliant" => "Not compliant",
        "inGracePeriod" => "In grace period",
        "conflict" => "Conflict",
        "error" => "Error",
        "configManager" => "Managed by Configuration Manager",
        _ => "Not evaluated",
    }
}

fn is_computer(d: &Value) -> bool {
    let os = s(d, "operatingSystem").to_lowercase();
    (os.contains("windows") && !os.contains("mobile") && !os.contains("holographic")) || os.contains("mac")
}

/// Intune devices in plain language for a client: one row per device.
/// `scope`: "computers" (Windows and Mac), "laptops" (where Intune knows the
/// chassis is a laptop) or "all".
#[tauri::command]
pub async fn device_report(app: AppHandle, state: State<'_, AppState>, scope: String) -> Res<Value> {
    let sel = "id,deviceName,userPrincipalName,userDisplayName,serialNumber,operatingSystem,osVersion,complianceState,isEncrypted,\
enrolledDateTime,lastSyncDateTime,managedDeviceOwnerType,deviceEnrollmentType,joinType,managementAgent,autopilotEnrolled,chassisType,manufacturer,model";
    let devices = graph::get_all(&state, &format!("{BETA}{DEVICES}?$select={sel}&$top=1000"), false, 50_000).await.map_err(hint)?;
    let total = devices.len();
    let chassis_known = devices.iter().filter(|d| is_computer(d) && !matches!(s(d, "chassisType").as_str(), "" | "unknown")).count();
    let mut rows: Vec<Value> = devices
        .iter()
        .filter(|d| match scope.as_str() {
            "all" => true,
            "laptops" => is_computer(d) && s(d, "chassisType") == "laptop",
            _ => is_computer(d),
        })
        .map(|d| {
            let agent = s(d, "managementAgent");
            json!({
                "deviceName": s(d, "deviceName"),
                "primaryUser": s(d, "userDisplayName"),
                "primaryUserUpn": s(d, "userPrincipalName"),
                "serialNumber": s(d, "serialNumber"),
                "os": os_name(&s(d, "operatingSystem"), &s(d, "osVersion")),
                "osVersion": s(d, "osVersion"),
                "compliance": compliance_label(&s(d, "complianceState")),
                "encryption": match d["isEncrypted"].as_bool() { Some(true) => "Encrypted", Some(false) => "Not encrypted", None => "Unknown" },
                "enrolled": d["enrolledDateTime"],
                "lastCheckIn": d["lastSyncDateTime"],
                "management": management(d),
                "ownership": match s(d, "managedDeviceOwnerType").as_str() { "company" => "Corporate", "personal" => "Personal", _ => "Unknown" },
                "joinType": join_label(&s(d, "joinType")),
                "enrolmentMethod": enrolment_label(&s(d, "deviceEnrollmentType")),
                "autopilot": d["autopilotEnrolled"] == true,
                "coManaged": agent.contains("configurationManager"),
                "chassis": s(d, "chassisType"),
                "manufacturer": s(d, "manufacturer"),
                "model": s(d, "model"),
            })
        })
        .collect();
    rows.sort_by_key(|r| s(r, "deviceName").to_lowercase());
    let who = state.who().await;
    crate::audit::record(&app, &who, "Export device report", &who.tenant_name, true, &format!("{} of {total} devices ({scope})", rows.len()));
    Ok(json!({ "rows": rows, "total": total, "computersWithChassis": chassis_known }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_versions_by_build() {
        assert_eq!(os_name("Windows", "10.0.26100.2314"), "Windows 11 24H2");
        assert_eq!(os_name("Windows", "10.0.19045.5011"), "Windows 10 22H2");
        assert_eq!(os_name("Windows", "10.0.27000.1"), "Windows 11");
        assert_eq!(os_name("macOS", "15.1"), "macOS 15.1");
    }

    #[test]
    fn fully_or_partially_managed() {
        let d = |owner: &str, join: &str, enrol: &str| json!({ "managedDeviceOwnerType": owner, "joinType": join, "deviceEnrollmentType": enrol });
        assert_eq!(management(&d("company", "azureADJoined", "windowsAzureADJoin")), "Fully managed");
        assert_eq!(management(&d("company", "hybridAzureADJoined", "windowsCoManagement")), "Fully managed");
        assert_eq!(management(&d("company", "", "appleBulkWithUser")), "Fully managed");
        assert_eq!(management(&d("personal", "azureADRegistered", "userEnrollment")), "Partially managed");
        assert_eq!(management(&d("company", "azureADRegistered", "userEnrollment")), "Partially managed");
        assert_eq!(management(&d("company", "", "userEnrollment")), "Fully managed (company-owned)");
        assert_eq!(management(&d("", "", "")), "Unknown");
    }

    #[test]
    fn computers_only() {
        assert!(is_computer(&json!({ "operatingSystem": "Windows" })));
        assert!(is_computer(&json!({ "operatingSystem": "macOS" })));
        assert!(!is_computer(&json!({ "operatingSystem": "iOS" })));
        assert!(!is_computer(&json!({ "operatingSystem": "Windows Holographic" })));
    }
}
