//! Client-ready reports: which apps sign in with Entra ID and who can use them,
//! and an Intune device report in plain language.

use crate::commands::{s, Res};
use crate::devices::{hint, BETA, DEVICES};
use crate::graph::{self, seg, BatchItem};
use crate::state::AppState;
use chrono::{Duration as CDuration, Utc};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use tauri::{AppHandle, Emitter, State};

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

// ---------------------------------------------------------------- progress and cancel for long reports

/// Bumped by `cancel_report`; a running report stops when it no longer matches the value it started with.
static REPORT_GEN: AtomicU64 = AtomicU64::new(0);

#[tauri::command]
pub fn cancel_report() {
    REPORT_GEN.fetch_add(1, Ordering::SeqCst);
}

struct Run<'a> {
    app: &'a AppHandle,
    report: &'static str,
    gen: u64,
}

impl Run<'_> {
    fn new<'a>(app: &'a AppHandle, report: &'static str) -> Run<'a> {
        Run { app, report, gen: REPORT_GEN.load(Ordering::SeqCst) }
    }
    fn progress(&self, text: impl Into<String>) {
        let _ = self.app.emit("report-progress", json!({ "report": self.report, "text": text.into() }));
    }
    fn check(&self) -> Res<()> {
        if REPORT_GEN.load(Ordering::SeqCst) != self.gen { Err("Cancelled".into()) } else { Ok(()) }
    }
}

/// UPN for each user id, looked up 20 at a time.
async fn upns_for(st: &AppState, run: &Run<'_>, ids: &[String]) -> Res<HashMap<String, String>> {
    let mut out = HashMap::new();
    for chunk in ids.chunks(200) {
        run.check()?;
        let items: Vec<BatchItem> = chunk.iter().map(|id| BatchItem::get(format!("/users/{}?$select=id,userPrincipalName", seg(id)))).collect();
        for (id, r) in chunk.iter().zip(graph::batch(st, items, |_| {}).await) {
            if r.ok() {
                out.insert(id.clone(), s(&r.body, "userPrincipalName"));
            }
        }
    }
    Ok(out)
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
    let run = Run::new(&app, "app-access");
    let mut rows: Vec<Value> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let mut group_cache: HashMap<String, Result<Vec<Value>, String>> = HashMap::new();
    let total = app_ids.len();

    for (n, id) in app_ids.iter().enumerate() {
        run.check()?;
        let sp = graph::get(st, &format!("/servicePrincipals/{}?$select=id,appId,displayName,appRoleAssignmentRequired,appRoles,preferredSingleSignOnMode", seg(id))).await?;
        let name = s(&sp, "displayName");
        let step = |what: &str| format!("{name}: {what} (app {} of {total})", n + 1);
        run.progress(step(if sign_in_days.is_some() { "reading assignments and sign-ins" } else { "reading assignments" }));
        let required = sp["appRoleAssignmentRequired"].as_bool().unwrap_or(false);
        let roles: HashMap<String, String> = sp["appRoles"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|r| (s(r, "id"), s(r, "displayName")))
            .collect();
        let role_name = |rid: &str| if rid == DEFAULT_ACCESS || rid.is_empty() { "Default access".to_string() } else { roles.get(rid).cloned().unwrap_or_else(|| rid.to_string()) };

        // Assignments and sign-ins at the same time: the sign-in log is the slow part.
        let assigned_path = format!("/servicePrincipals/{}/appRoleAssignedTo?$select=principalId,principalType,principalDisplayName,appRoleId&$top=999", seg(id));
        let app_id = s(&sp, "appId");
        let (assigned, signins) = tokio::join!(graph::get_all(st, &assigned_path, false, 20_000), async {
            match sign_in_days {
                Some(days) => Some(app_sign_ins(st, &app_id, days).await),
                None => None,
            }
        });
        let assigned = assigned?;
        run.check()?;
        let signins = match signins {
            Some(Ok(m)) => Some(m),
            Some(Err(e)) => {
                notes.push(format!("{name}: sign-ins not included ({e}). Sign-in logs need Entra ID P1 or P2."));
                None
            }
            None => None,
        };

        let user_ids: Vec<String> = assigned.iter().filter(|a| s(a, "principalType") == "User").map(|a| s(a, "principalId")).collect();
        if !user_ids.is_empty() {
            run.progress(step(&format!("looking up {} assigned people", user_ids.len())));
        }
        let upns = upns_for(st, &run, &user_ids).await?;

        let base = |via: &str, who: &str, upn: &str, kind: &str, role: &str| {
            let last = signins.as_ref().and_then(|m| m.get(&upn.to_lowercase())).map(|(t, _)| t.clone()).unwrap_or_default();
            json!({
                "app": name, "assignmentRequired": required, "sso": sso_label(&s(&sp, "preferredSingleSignOnMode")),
                "kind": kind, "name": who, "userPrincipalName": upn, "access": via, "role": role, "lastSignIn": last,
            })
        };
        let mut seen_users: HashSet<String> = HashSet::new();
        for a in &assigned {
            let ptype = s(a, "principalType");
            let role = role_name(&s(a, "appRoleId"));
            match ptype.as_str() {
                "User" => {
                    let upn = upns.get(&s(a, "principalId")).cloned().unwrap_or_default();
                    seen_users.insert(upn.to_lowercase());
                    rows.push(base("Assigned directly", &s(a, "principalDisplayName"), &upn, "User", &role));
                }
                "Group" if expand_groups => {
                    run.check()?;
                    let gid = s(a, "principalId");
                    let gname = s(a, "principalDisplayName");
                    if !group_cache.contains_key(&gid) {
                        run.progress(step(&format!("listing members of {gname}")));
                        let path = format!("/groups/{}/transitiveMembers/microsoft.graph.user?$select=displayName,userPrincipalName&$count=true&$top=999", seg(&gid));
                        group_cache.insert(gid.clone(), graph::get_all(st, &path, true, 20_000).await);
                    }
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

// ---------------------------------------------------------------- compliance by check (e.g. BYOD laptops)

/// The checks a client usually asks about, and the compliance policy settings behind each.
const CHECKS: [(&str, &str, &[&str]); 5] = [
    ("updates", "OS updates", &["osminimumversion", "osminimumbuildversion", "osmaximumversion", "osmaximumbuildversion", "validoperatingsystembuildranges"]),
    ("encryption", "Encryption (BitLocker / FileVault)", &["bitlockerenabled", "storagerequireencryption", "requireencryption"]),
    ("protection", "Endpoint protection", &[
        "defenderenabled", "antivirusrequired", "antispywarerequired", "rtpenabled", "signatureoutofdate", "defenderversion",
        "devicethreatprotectionenabled", "devicethreatprotectionrequiredsecuritylevel", "activefirewallrequired", "firewallenabled",
    ]),
    ("password", "Password complexity", &[
        "passwordrequired", "passwordminimumlength", "passwordrequiredtype", "passwordminimumcharactersetcount", "passwordblocksimple",
        "passwordexpirationdays", "passwordpreviouspasswordblockcount",
    ]),
    ("screenlock", "Screen lock after inactivity", &["passwordminutesofinactivitybeforelock", "passwordrequiredtounlockfromidle"]),
];

/// "Windows10CompliancePolicy.BitLockerEnabled" -> "bitlockerenabled".
fn setting_key(v: &Value) -> String {
    let raw = s(v, "setting");
    let raw = if raw.is_empty() { s(v, "settingName") } else { raw };
    raw.rsplit('.').next().unwrap_or("").to_lowercase()
}

fn setting_label(key: &str) -> String {
    match key {
        "osminimumversion" | "osminimumbuildversion" => "OS version below the minimum".into(),
        "osmaximumversion" | "osmaximumbuildversion" => "OS version above the maximum".into(),
        "validoperatingsystembuildranges" => "OS build not in an allowed range".into(),
        "bitlockerenabled" => "BitLocker off".into(),
        "storagerequireencryption" | "requireencryption" => "Storage not encrypted".into(),
        "securebootenabled" => "Secure Boot off".into(),
        "codeintegrityenabled" => "Code integrity off".into(),
        "defenderenabled" => "Microsoft Defender off".into(),
        "antivirusrequired" => "No antivirus".into(),
        "antispywarerequired" => "No antispyware".into(),
        "rtpenabled" => "Real-time protection off".into(),
        "signatureoutofdate" => "Antivirus definitions out of date".into(),
        "defenderversion" => "Defender out of date".into(),
        "devicethreatprotectionenabled" | "devicethreatprotectionrequiredsecuritylevel" => "Defender for Endpoint risk too high".into(),
        "activefirewallrequired" | "firewallenabled" => "Firewall off".into(),
        "passwordrequired" => "No password required".into(),
        "passwordminimumlength" => "Password too short".into(),
        "passwordrequiredtype" | "passwordminimumcharactersetcount" => "Password not complex enough".into(),
        "passwordblocksimple" => "Simple passwords allowed".into(),
        "passwordexpirationdays" => "Password expiry not met".into(),
        "passwordpreviouspasswordblockcount" => "Password reuse not blocked".into(),
        "passwordminutesofinactivitybeforelock" => "Screen lock timeout too long".into(),
        "passwordrequiredtounlockfromidle" => "No password after idle".into(),
        "requireremaincontact" => "Hasn't checked in for too long".into(),
        "requiredeviceinventory" | "hascompliancepolicy" => "No compliance policy assigned".into(),
        "requireuserexistence" => "Enrolled user no longer exists".into(),
        other => other.to_string(),
    }
}

fn bad_state(state: &str) -> bool {
    matches!(state, "nonCompliant" | "error" | "conflict")
}

/// One result per check from a device's compliance policy states: "Compliant",
/// "Not compliant: <why>", "Not evaluated yet", or "Not checked by policy".
/// Also every failing setting (including ones outside the five checks).
fn check_results(policies: &[Value]) -> (HashMap<&'static str, String>, Vec<String>) {
    let settings: Vec<(String, String)> = policies
        .iter()
        .flat_map(|p| p["settingStates"].as_array().cloned().unwrap_or_default())
        .map(|x| (setting_key(&x), s(&x, "state")))
        .collect();
    let mut out = HashMap::new();
    for (id, _, keys) in CHECKS {
        let mine: Vec<&(String, String)> = settings.iter().filter(|(k, _)| keys.contains(&k.as_str())).collect();
        let failing: Vec<String> = mine.iter().filter(|(_, st)| bad_state(st)).map(|(k, _)| setting_label(k)).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        let result = if !failing.is_empty() {
            format!("Not compliant: {}", failing.join("; "))
        } else if mine.iter().any(|(_, st)| matches!(st.as_str(), "compliant" | "remediated")) {
            "Compliant".to_string()
        } else if mine.iter().any(|(_, st)| matches!(st.as_str(), "unknown" | "")) {
            "Not evaluated yet".to_string()
        } else {
            "Not checked by policy".to_string()
        };
        out.insert(id, result);
    }
    let issues: Vec<String> = settings
        .iter()
        .filter(|(_, st)| bad_state(st))
        .map(|(k, _)| setting_label(k))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    (out, issues)
}

/// Compliance per check for each device in scope, from the settings the device's
/// compliance policies evaluate. `scope`: "byod" (personal Windows and Mac computers),
/// "personal" (every personal device) or "computers" (every Windows and Mac computer).
#[tauri::command]
pub async fn compliance_checks_report(app: AppHandle, state: State<'_, AppState>, scope: String) -> Res<Value> {
    let st: &AppState = &state;
    let run = Run::new(&app, "checks");
    run.progress("Reading devices…");
    let sel = "id,deviceName,userPrincipalName,userDisplayName,serialNumber,operatingSystem,osVersion,complianceState,isEncrypted,lastSyncDateTime,managedDeviceOwnerType,joinType,model,manufacturer";
    let devices = graph::get_all(st, &format!("{BETA}{DEVICES}?$select={sel}&$top=1000"), false, 50_000).await.map_err(hint)?;
    let total = devices.len();
    let personal = |d: &Value| s(d, "managedDeviceOwnerType") == "personal";
    let mut chosen: Vec<&Value> = devices
        .iter()
        .filter(|d| match scope.as_str() {
            "personal" => personal(d),
            "computers" => is_computer(d),
            _ => personal(d) && is_computer(d),
        })
        .collect();
    chosen.sort_by_key(|d| s(d, "deviceName").to_lowercase());

    let mut states: Vec<Option<Vec<Value>>> = Vec::with_capacity(chosen.len());
    let mut failed = 0;
    for (i, chunk) in chosen.chunks(100).enumerate() {
        run.check()?;
        run.progress(format!("Reading compliance settings: {} of {} devices", (i * 100).min(chosen.len()), chosen.len()));
        let items: Vec<BatchItem> = chunk.iter().map(|d| BatchItem::get(format!("{DEVICES}/{}/deviceCompliancePolicyStates", seg(&s(d, "id"))))).collect();
        for r in graph::batch(st, items, |_| {}).await {
            if r.ok() {
                states.push(Some(r.body["value"].as_array().cloned().unwrap_or_default()));
            } else {
                failed += 1;
                states.push(None);
            }
        }
    }
    run.check()?;

    let mut not_checked: HashMap<&str, usize> = HashMap::new();
    let rows: Vec<Value> = chosen
        .iter()
        .zip(states.iter())
        .map(|(d, pol)| {
            let (checks, issues) = match pol {
                Some(p) => check_results(p),
                None => (CHECKS.iter().map(|(id, _, _)| (*id, "Couldn't read".to_string())).collect(), vec![]),
            };
            for (id, v) in &checks {
                if v == "Not checked by policy" {
                    *not_checked.entry(id).or_default() += 1;
                }
            }
            let policies: Vec<String> = pol.as_ref().map(|p| p.iter().map(|x| s(x, "displayName")).filter(|n| !n.is_empty()).collect()).unwrap_or_default();
            json!({
                "deviceName": s(d, "deviceName"), "primaryUser": s(d, "userDisplayName"), "primaryUserUpn": s(d, "userPrincipalName"),
                "serialNumber": s(d, "serialNumber"), "os": os_name(&s(d, "operatingSystem"), &s(d, "osVersion")), "osVersion": s(d, "osVersion"),
                "ownership": match s(d, "managedDeviceOwnerType").as_str() { "company" => "Corporate", "personal" => "Personal (BYOD)", _ => "Unknown" },
                "compliance": compliance_label(&s(d, "complianceState")),
                "updates": checks["updates"], "encryption": checks["encryption"], "protection": checks["protection"],
                "password": checks["password"], "screenlock": checks["screenlock"],
                "encryptedNow": match d["isEncrypted"].as_bool() { Some(true) => "Encrypted", Some(false) => "Not encrypted", None => "Unknown" },
                "issues": issues.join("; "),
                "policies": policies.join("; "),
                "lastCheckIn": d["lastSyncDateTime"],
            })
        })
        .collect();

    let mut notes: Vec<String> = Vec::new();
    if failed > 0 {
        notes.push(format!("Couldn't read the compliance settings of {failed} devices."));
    }
    for (id, label, _) in CHECKS {
        let n = not_checked.get(id).copied().unwrap_or(0);
        if n > 0 && n == rows.len() {
            notes.push(format!("{label} isn't checked by any compliance policy assigned to these devices, so Intune can't report on it. Add it to the compliance policy to include it."));
        } else if n > 0 {
            notes.push(format!("{label} isn't checked for {n} of {} devices (their compliance policy doesn't include it).", rows.len()));
        }
    }
    let who = state.who().await;
    crate::audit::record(&app, &who, "Export compliance checks report", &who.tenant_name, true, &format!("{} of {total} devices ({scope})", rows.len()));
    Ok(json!({ "rows": rows, "total": total, "notes": notes }))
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

    #[test]
    fn checks_from_policy_settings() {
        let pol = json!([
            { "displayName": "BYOD Windows", "settingStates": [
                { "setting": "Windows10CompliancePolicy.BitLockerEnabled", "state": "nonCompliant" },
                { "setting": "Windows10CompliancePolicy.OsMinimumVersion", "state": "compliant" },
                { "setting": "Windows10CompliancePolicy.DefenderEnabled", "state": "compliant" },
                { "setting": "Windows10CompliancePolicy.PasswordMinimumLength", "state": "unknown" },
            ] },
            { "displayName": "Default Device Compliance Policy", "settingStates": [
                { "setting": "DefaultDeviceCompliancePolicy.RequireRemainContact", "state": "nonCompliant" },
            ] },
        ]);
        let (c, issues) = check_results(pol.as_array().unwrap());
        assert_eq!(c["encryption"], "Not compliant: BitLocker off");
        assert_eq!(c["updates"], "Compliant");
        assert_eq!(c["protection"], "Compliant");
        assert_eq!(c["password"], "Not evaluated yet");
        assert_eq!(c["screenlock"], "Not checked by policy");
        assert_eq!(issues, vec!["BitLocker off".to_string(), "Hasn't checked in for too long".to_string()]);
    }
}
