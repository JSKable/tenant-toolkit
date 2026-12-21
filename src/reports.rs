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

pub(crate) struct Run<'a> {
    app: &'a AppHandle,
    report: &'static str,
    gen: u64,
}

impl Run<'_> {
    pub(crate) fn new<'a>(app: &'a AppHandle, report: &'static str) -> Run<'a> {
        Run { app, report, gen: REPORT_GEN.load(Ordering::SeqCst) }
    }
    pub(crate) fn progress(&self, text: impl Into<String>) {
        let _ = self.app.emit("report-progress", json!({ "report": self.report, "text": text.into() }));
    }
    pub(crate) fn check(&self) -> Res<()> {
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
pub(crate) fn os_name(os: &str, version: &str) -> String {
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

pub(crate) fn is_computer(d: &Value) -> bool {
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
//
// Intune leaves the per-setting results empty on a device's own policy states, so a
// check's result is worked out from, in order: the tenant-wide per-setting compliance
// data, the policy's overall result for the device, and what the device itself reports
// (OS version against the policy's minimum, the encryption flag).

/// The checks a client usually asks about, and the compliance policy settings behind each.
const CHECKS: [(&str, &str, &[&str]); 5] = [
    ("updates", "OS updates", &["osminimumversion", "osminimumbuildversion", "osmaximumversion", "osmaximumbuildversion", "validoperatingsystembuildranges"]),
    ("encryption", "Encryption (BitLocker / FileVault)", &["bitlockerenabled", "storagerequireencryption", "requireencryption"]),
    ("protection", "Endpoint protection", &[
        "defenderenabled", "antivirusrequired", "antispywarerequired", "rtpenabled", "signatureoutofdate", "defenderversion",
        "devicethreatprotectionenabled", "devicethreatprotectionrequiredsecuritylevel", "activefirewallrequired", "firewallenabled",
        "gatekeeperallowedappsource", "systemintegrityprotectionenabled", "devicecompliancepolicyscript",
    ]),
    ("password", "Password complexity", &[
        "passwordrequired", "passwordminimumlength", "passwordrequiredtype", "passwordminimumcharactersetcount", "passwordblocksimple",
        "passwordexpirationdays", "passwordpreviouspasswordblockcount",
    ]),
    ("screenlock", "Screen lock after inactivity", &["passwordminutesofinactivitybeforelock", "passwordrequiredtounlockfromidle"]),
];

/// Settings of the built-in Default Device Compliance Policy, which fail a device for reasons outside the five checks.
const DEFAULT_POLICY_KEYS: [&str; 4] = ["requireremaincontact", "hascompliancepolicy", "requiredeviceinventory", "requireuserexistence"];

const NO_OWN_POLICY: &str = "Not evaluated: no Windows or macOS compliance policy reported for this device yet";

fn check_of(key: &str) -> Option<&'static str> {
    CHECKS.iter().find(|(_, _, keys)| keys.contains(&key)).map(|(id, _, _)| *id)
}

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
        "defenderenabled" => "Microsoft Defender off".into(),
        "antivirusrequired" => "No antivirus".into(),
        "antispywarerequired" => "No antispyware".into(),
        "rtpenabled" => "Real-time protection off".into(),
        "signatureoutofdate" => "Antivirus definitions out of date".into(),
        "defenderversion" => "Defender out of date".into(),
        "devicethreatprotectionenabled" | "devicethreatprotectionrequiredsecuritylevel" => "Defender for Endpoint risk too high".into(),
        "activefirewallrequired" | "firewallenabled" => "Firewall off".into(),
        "gatekeeperallowedappsource" => "Gatekeeper not set to the required app sources".into(),
        "devicecompliancepolicyscript" => "Custom compliance check failed (e.g. Defender health)".into(),
        "systemintegrityprotectionenabled" => "System Integrity Protection off".into(),
        "passwordrequired" => "No password required".into(),
        "passwordminimumlength" => "Password too short".into(),
        "passwordrequiredtype" | "passwordminimumcharactersetcount" => "Password not complex enough".into(),
        "passwordblocksimple" => "Simple passwords allowed".into(),
        "passwordexpirationdays" => "Password expiry not met".into(),
        "passwordpreviouspasswordblockcount" => "Password reuse not blocked".into(),
        "passwordminutesofinactivitybeforelock" => "Screen lock timeout too long".into(),
        "passwordrequiredtounlockfromidle" => "No password after idle".into(),
        "requireremaincontact" => "Hasn't checked in with Intune for too long".into(),
        "hascompliancepolicy" | "requiredeviceinventory" => "No compliance policy assigned".into(),
        "requireuserexistence" => "Enrolled user no longer exists".into(),
        other => other.to_string(),
    }
}

fn bad_state(state: &str) -> bool {
    matches!(state, "nonCompliant" | "error" | "conflict")
}

/// Whether a compliance policy property is switched on (as opposed to "not configured").
fn configured(key: &str, v: &Value) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().unwrap_or(0.0) > 0.0,
        Value::String(x) => !x.is_empty() && !matches!(x.as_str(), "deviceDefault" | "notConfigured" | "unavailable" | "notSet"),
        Value::Array(a) => key == "validoperatingsystembuildranges" && !a.is_empty(),
        // Custom compliance (a script and rules), e.g. Defender health on macOS.
        Value::Object(_) => key == "devicecompliancepolicyscript",
        _ => false,
    }
}

/// A compliance policy: its name and the check settings it turns on (key, value as set).
#[derive(Default, Debug)]
struct Policy {
    name: String,
    /// "windows", "macos" or "" (other platforms).
    platform: &'static str,
    settings: Vec<(String, Value)>,
}

fn platform_of_policy(odata_type: &str) -> &'static str {
    let t = odata_type.to_lowercase();
    if t.contains("windows10") {
        "windows"
    } else if t.contains("macos") {
        "macos"
    } else {
        ""
    }
}

fn platform_of_device(d: &Value) -> &'static str {
    let os = s(d, "operatingSystem").to_lowercase();
    if os.contains("windows") {
        "windows"
    } else if os.contains("mac") {
        "macos"
    } else {
        ""
    }
}

fn read_policy(p: &Value) -> Policy {
    let settings = p
        .as_object()
        .map(|o| {
            o.iter()
                .map(|(k, v)| (k.to_lowercase(), v))
                .filter(|(k, v)| check_of(k).is_some() && configured(k, v))
                .map(|(k, v)| (k, v.clone()))
                .collect()
        })
        .unwrap_or_default();
    Policy { name: s(p, "displayName"), platform: platform_of_policy(&s(p, "@odata.type")), settings }
}

/// "15.6.1 (24G90)" -> [15, 6, 1]; "10.0.26100.2314" -> [10, 0, 26100, 2314].
fn version_parts(v: &str) -> Vec<u64> {
    v.split_whitespace().next().unwrap_or("").split('.').map_while(|p| p.parse().ok()).collect()
}

fn version_below(device: &str, minimum: &str) -> Option<bool> {
    let (d, m) = (version_parts(device), version_parts(minimum));
    if d.is_empty() || m.is_empty() {
        return None;
    }
    Some(d < m)
}

fn policy_state_label(state: &str) -> &'static str {
    match state {
        "compliant" => "Compliant",
        "nonCompliant" => "Not compliant",
        "error" => "Error",
        "conflict" => "Conflict",
        "remediated" => "Remediated",
        "notApplicable" | "notAssigned" => "Not reported",
        _ => "Not evaluated yet",
    }
}

/// The result of each check for one device, every failing setting, and the policies
/// that apply to it with their result. `states` is the device's policy states;
/// `setting_states` the per-setting results Intune holds for this device (key -> states).
fn evaluate(
    device: &Value,
    states: &[Value],
    policies: &HashMap<String, Policy>,
    setting_states: Option<&HashMap<String, Vec<String>>>,
) -> (HashMap<&'static str, String>, Vec<String>, Vec<String>) {
    // Policies the device is evaluated against. Intune lists policies for other platforms as
    // not applicable; a policy for the device's own platform counts even when Intune
    // (sometimes, mid re-evaluation) reports it as not applicable.
    let platform = platform_of_device(device);
    let applied: Vec<(&Value, Option<&Policy>)> = states
        .iter()
        .map(|st| {
            let pol = policies.get(&s(st, "id")).or_else(|| policies.values().find(|p| p.name == s(st, "displayName")));
            (st, pol)
        })
        .filter(|(st, pol)| {
            !matches!(s(st, "state").as_str(), "notApplicable" | "notAssigned") || pol.is_some_and(|p| !platform.is_empty() && p.platform == platform)
        })
        .collect();
    // A device compliant overall passes all its policies, whatever Intune's per-policy result says so far.
    let device_ok = s(device, "complianceState") == "compliant";
    let policy_list: Vec<String> = applied
        .iter()
        .map(|(st, _)| {
            // An error or conflict is still shown: Intune hasn't actually evaluated that policy.
            let state = s(st, "state");
            let label = if device_ok && !matches!(state.as_str(), "error" | "conflict") { "Compliant" } else { policy_state_label(&state) };
            format!("{} ({label})", s(st, "displayName"))
        })
        .collect();

    let mut results = HashMap::new();
    let mut issues: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut explained_policies: HashSet<String> = HashSet::new();
    for (id, _, keys) in CHECKS {
        // The settings for this check in the policies that apply, with the policy's result.
        let mine: Vec<(&String, &Value, String, String)> = applied
            .iter()
            .filter_map(|(st, pol)| pol.map(|p| (st, p)))
            .flat_map(|(st, p)| {
                // An own-platform policy Intune reports as not applicable: its result is unknown.
                let state = match s(st, "state").as_str() {
                    "notApplicable" | "notAssigned" => "unknown".to_string(),
                    other => other.to_string(),
                };
                p.settings.iter().filter(|(k, _)| keys.contains(&k.as_str())).map(move |(k, v)| (k, v, state.clone(), p.name.clone()))
            })
            .collect();
        if mine.is_empty() {
            let own = applied.iter().any(|(_, pol)| pol.is_some_and(|p| !platform.is_empty() && p.platform == platform));
            let mut r = if applied.is_empty() {
                "No compliance policy applies".to_string()
            } else if !own && !platform.is_empty() {
                // Only the Default policy: Intune hasn't evaluated the device against a Windows or macOS policy.
                NO_OWN_POLICY.to_string()
            } else {
                "Not checked by policy".to_string()
            };
            // Say what the device reports, so the gap in the policy doesn't read as a failure.
            if id == "encryption" {
                match device["isEncrypted"].as_bool() {
                    Some(true) => r.push_str(" (device reports encrypted)"),
                    Some(false) => r.push_str(" (device reports not encrypted)"),
                    None => {}
                }
            }
            results.insert(id, r);
            continue;
        }

        // 1. Intune's own per-setting result.
        let per_setting: Vec<(&String, &String)> = setting_states
            .map(|m| mine.iter().filter_map(|(k, _, _, _)| m.get(*k).map(|v| v.iter().map(move |st| (*k, st)))).flatten().collect())
            .unwrap_or_default();
        let failing: std::collections::BTreeSet<String> =
            per_setting.iter().filter(|(_, st)| matches!(st.as_str(), "nonCompliant" | "conflict")).map(|(k, _)| setting_label(k)).collect();
        let errored: std::collections::BTreeSet<String> =
            per_setting.iter().filter(|(_, st)| st.as_str() == "error").map(|(k, _)| setting_label(k)).filter(|l| !failing.contains(l)).collect();
        if !failing.is_empty() || !errored.is_empty() {
            for (_, _, _, pname) in &mine {
                explained_policies.insert(pname.clone());
            }
            issues.extend(failing.iter().cloned());
            issues.extend(errored.iter().map(|l| format!("{l} (Intune reported an error checking this)")));
            let mut r = Vec::new();
            if !failing.is_empty() {
                r.push(format!("Not compliant: {}", failing.into_iter().collect::<Vec<_>>().join("; ")));
            }
            if !errored.is_empty() {
                r.push(format!("Error checking: {}", errored.into_iter().collect::<Vec<_>>().join("; ")));
            }
            results.insert(id, r.join("; "));
            continue;
        }
        if per_setting.iter().any(|(_, st)| matches!(st.as_str(), "compliant" | "remediated")) {
            results.insert(id, "Compliant".to_string());
            continue;
        }

        // 2. Every policy that checks this passes, or the device is compliant overall
        //    (which it can't be while a required setting fails): so does the check.
        if s(device, "complianceState") == "compliant" || mine.iter().all(|(_, _, st, _)| matches!(st.as_str(), "compliant" | "remediated")) {
            results.insert(id, "Compliant".to_string());
            continue;
        }

        // 3. What the device reports, for the checks it can answer.
        let derived = match id {
            "updates" => {
                let os = s(device, "osVersion");
                let below: Vec<String> = mine
                    .iter()
                    .filter(|(k, _, _, _)| matches!(k.as_str(), "osminimumversion" | "osminimumbuildversion"))
                    .filter_map(|(_, v, _, _)| v.as_str())
                    .filter(|min| version_below(&os, min) == Some(true))
                    .map(|min| format!("OS {} is below the minimum {min}", version_parts(&os).iter().map(|n| n.to_string()).collect::<Vec<_>>().join(".")))
                    .collect();
                let has_min = mine.iter().any(|(k, _, _, _)| matches!(k.as_str(), "osminimumversion" | "osminimumbuildversion"));
                if !below.is_empty() {
                    Some(format!("Not compliant: {}", below.join("; ")))
                } else if has_min && !version_parts(&os).is_empty() && mine.iter().all(|(k, _, _, _)| matches!(k.as_str(), "osminimumversion" | "osminimumbuildversion")) {
                    Some("Compliant".to_string())
                } else {
                    None
                }
            }
            "encryption" => match device["isEncrypted"].as_bool() {
                Some(true) => Some("Compliant".to_string()),
                Some(false) => Some("Not compliant: not encrypted".to_string()),
                None => None,
            },
            _ => None,
        };
        if let Some(r) = derived {
            if let Some(why) = r.strip_prefix("Not compliant: ") {
                issues.insert(why.to_string());
                for (_, _, _, pname) in &mine {
                    explained_policies.insert(pname.clone());
                }
            }
            results.insert(id, r);
            continue;
        }
        if mine.iter().any(|(_, _, st, _)| matches!(st.as_str(), "unknown" | "")) {
            results.insert(id, "Not evaluated yet".to_string());
            continue;
        }
        let failing: Vec<String> = mine
            .iter()
            .filter(|(_, _, st, _)| bad_state(st))
            .map(|(_, _, st, n)| if st == "nonCompliant" { format!("{n} is not compliant") } else { format!("{n} reported an error") })
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        results.insert(id, format!("Unknown: {}, but Intune doesn't say which setting", failing.join("; ")));
    }
    // Default Device Compliance Policy failures (not checked in, no policy, user gone).
    if let Some(m) = setting_states {
        for k in DEFAULT_POLICY_KEYS {
            if m.get(k).is_some_and(|v| v.iter().any(|st| bad_state(st))) {
                issues.insert(setting_label(k));
                explained_policies.insert("Default Device Compliance Policy".to_string());
            }
        }
    }
    // Policies that fail for a reason none of the checks explains (none, if the device is compliant).
    for (st, _) in &applied {
        let name = s(st, "displayName");
        if !device_ok && bad_state(&s(st, "state")) && !explained_policies.contains(&name) {
            issues.insert(if s(st, "state") == "nonCompliant" {
                format!("{name}: not compliant")
            } else {
                format!("{name}: Intune reported an error evaluating this policy")
            });
        }
    }
    if !device_ok && s(device, "complianceState") == "noncompliant" && issues.is_empty() {
        let own = applied.iter().any(|(_, pol)| pol.is_some_and(|p| !platform.is_empty() && p.platform == platform));
        issues.insert(if own || platform.is_empty() {
            "Intune hasn't reported which policy or setting failed".to_string()
        } else {
            "Intune hasn't evaluated this device against its Windows or macOS compliance policy yet: sync it and check again".to_string()
        });
    }
    (results, issues.into_iter().collect(), policy_list)
}

/// Per-setting results Intune keeps tenant-wide: device id -> setting key -> states.
/// Best effort: some tenants return nothing here.
async fn setting_states_by_device(st: &AppState, run: &Run<'_>) -> Result<HashMap<String, HashMap<String, Vec<String>>>, String> {
    let summaries = graph::get_all(st, "/deviceManagement/deviceCompliancePolicySettingStateSummaries?$top=999", false, 2000).await?;
    let mut out: HashMap<String, HashMap<String, Vec<String>>> = HashMap::new();
    let wanted: Vec<&Value> = summaries
        .iter()
        .filter(|x| {
            let k = setting_key(x);
            check_of(&k).is_some() || DEFAULT_POLICY_KEYS.contains(&k.as_str())
        })
        .collect();
    for (i, sum) in wanted.iter().enumerate() {
        run.check()?;
        run.progress(format!("Reading compliance settings: {} of {}", i + 1, wanted.len()));
        let key = setting_key(sum);
        let path = format!("/deviceManagement/deviceCompliancePolicySettingStateSummaries/{}/deviceComplianceSettingStates?$select=deviceId,state&$top=999", seg(&s(sum, "id")));
        for d in graph::get_all(st, &path, false, 50_000).await.unwrap_or_default() {
            out.entry(s(&d, "deviceId")).or_default().entry(key.clone()).or_default().push(s(&d, "state"));
        }
    }
    Ok(out)
}

/// Intune's compliance status enum (unknown, notApplicable, compliant, remediated,
/// nonCompliant, error, conflict, notAssigned), from a report's number or text.
fn report_status(v: &Value) -> String {
    let names = ["unknown", "notApplicable", "compliant", "remediated", "nonCompliant", "error", "conflict", "notAssigned"];
    if let Some(n) = v.as_u64().or_else(|| v.as_str().and_then(|t| t.trim().parse().ok())) {
        return names.get(n as usize).unwrap_or(&"unknown").to_string();
    }
    let t = v.as_str().unwrap_or("").to_lowercase().replace([' ', '-', '_'], "");
    match t.as_str() {
        x if x.starts_with("noncompliant") || x.starts_with("notcompliant") => "nonCompliant",
        x if x.starts_with("compliant") || x == "succeeded" || x == "success" => "compliant",
        x if x.starts_with("remediated") => "remediated",
        x if x.starts_with("error") || x.starts_with("failed") => "error",
        x if x.starts_with("conflict") => "conflict",
        x if x.starts_with("notapplicable") => "notApplicable",
        _ => "unknown",
    }
    .to_string()
}

/// Rows of an Intune report response ({ Schema: [{Column}], Values: [[...]] }) as objects.
fn report_rows(body: &Value) -> Vec<serde_json::Map<String, Value>> {
    let cols: Vec<String> = body["Schema"].as_array().into_iter().flatten().map(|c| s(c, "Column")).collect();
    body["Values"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| r.as_array())
        .map(|r| cols.iter().cloned().zip(r.iter().cloned()).collect())
        .collect()
}

/// Per-setting results from Intune's reporting API (what the Intune portal shows under a
/// device's compliance policy): setting key -> states, and the raw responses for diagnostics.
async fn report_settings(st: &AppState, device_id: &str, policy_ids: &[String]) -> (HashMap<String, Vec<String>>, Vec<Value>) {
    let mut per: HashMap<String, Vec<String>> = HashMap::new();
    let mut raw = Vec::new();
    for pid in policy_ids {
        let body = json!({
            "filter": format!("(DeviceId eq '{device_id}') and (PolicyId eq '{pid}')"),
            "select": [], "orderBy": [], "skip": 0, "top": 100,
        });
        match graph::post(st, &format!("{BETA}/deviceManagement/reports/getDevicePolicySettingsComplianceReport"), &body).await {
            Ok(v) => {
                for row in report_rows(&v) {
                    let name = row.get("SettingName").map(|x| json!({ "setting": x })).unwrap_or(Value::Null);
                    let key = setting_key(&name);
                    let status = row.get("SettingStatus_loc").filter(|x| x.as_str().is_some_and(|t| !t.is_empty())).or_else(|| row.get("SettingStatus"));
                    if !key.is_empty() {
                        per.entry(key).or_default().push(report_status(status.unwrap_or(&Value::Null)));
                    }
                }
                raw.push(json!({ "policyId": pid, "response": v }));
            }
            Err(e) => {
                raw.push(json!({ "policyId": pid, "error": e }));
                break;
            }
        }
    }
    (per, raw)
}

/// The own-platform policies that didn't pass, worth asking the reporting API about.
fn failing_policy_ids(device: &Value, states: &[Value], policies: &HashMap<String, Policy>) -> Vec<String> {
    if s(device, "complianceState") == "compliant" {
        return vec![];
    }
    let platform = platform_of_device(device);
    states
        .iter()
        .filter(|st| bad_state(&s(st, "state")))
        .filter(|st| policies.get(&s(st, "id")).is_some_and(|p| p.platform == platform))
        .map(|st| s(st, "id"))
        .collect()
}

/// The five checks for one device, for its device page: the same logic as the report,
/// with Intune's per-setting data read for just this device (best effort).
pub(crate) async fn device_checks(st: &AppState, device: &Value, states: &[Value]) -> Value {
    let policies_path = format!("{BETA}/deviceManagement/deviceCompliancePolicies?$top=999");
    let (policy_list, summaries) = tokio::join!(
        graph::get_all(st, &policies_path, false, 2000),
        graph::get_all(st, "/deviceManagement/deviceCompliancePolicySettingStateSummaries?$top=999", false, 2000),
    );
    let policies: HashMap<String, Policy> = match policy_list {
        Ok(list) => list.iter().map(|p| (s(p, "id"), read_policy(p))).collect(),
        Err(e) => return json!({ "note": format!("Couldn't read the compliance policies: {e}") }),
    };
    let id = s(device, "id");
    let wanted: Vec<(String, String)> = summaries
        .unwrap_or_default()
        .iter()
        .map(|x| (setting_key(x), s(x, "id")))
        .filter(|(k, _)| check_of(k).is_some() || DEFAULT_POLICY_KEYS.contains(&k.as_str()))
        .collect();
    let filter = urlencoding::encode(&format!("deviceId eq '{id}'")).into_owned();
    let items: Vec<BatchItem> = wanted
        .iter()
        .map(|(_, sid)| BatchItem::get(format!("/deviceManagement/deviceCompliancePolicySettingStateSummaries/{}/deviceComplianceSettingStates?$filter={filter}&$select=deviceId,state", seg(sid))))
        .collect();
    let mut per: HashMap<String, Vec<String>> = HashMap::new();
    for ((key, _), r) in wanted.iter().zip(graph::batch(st, items, |_| {}).await) {
        if r.ok() {
            for x in r.body["value"].as_array().into_iter().flatten().filter(|x| s(x, "deviceId") == id) {
                per.entry(key.clone()).or_default().push(s(x, "state"));
            }
        }
    }
    let ids = failing_policy_ids(device, states, &policies);
    if !ids.is_empty() {
        let (more, _) = report_settings(st, &id, &ids).await;
        for (k, v) in more {
            per.entry(k).or_default().extend(v);
        }
    }
    let (checks, issues, _) = evaluate(device, states, &policies, if per.is_empty() { None } else { Some(&per) });
    json!({
        "checks": CHECKS.iter().map(|(cid, label, _)| json!({ "id": cid, "label": label, "result": checks[cid] })).collect::<Vec<_>>(),
        "issues": issues,
    })
}

/// Compliance per check for each device in scope. `scope`: "byod" (personal Windows and
/// Mac computers), "personal" (every personal device) or "computers" (every Windows and Mac computer).
#[tauri::command]
pub async fn compliance_checks_report(app: AppHandle, state: State<'_, AppState>, scope: String) -> Res<Value> {
    let st: &AppState = &state;
    let run = Run::new(&app, "checks");
    run.progress("Reading devices and compliance policies…");
    let sel = "id,deviceName,userPrincipalName,userDisplayName,serialNumber,operatingSystem,osVersion,complianceState,isEncrypted,lastSyncDateTime,managedDeviceOwnerType,joinType,model,manufacturer";
    let devices_path = format!("{BETA}{DEVICES}?$select={sel}&$top=1000");
    // Beta: v1.0 leaves out the Defender, antivirus and firewall settings of Windows policies.
    let policies_path = format!("{BETA}/deviceManagement/deviceCompliancePolicies?$top=999");
    let (devices, policy_list) = tokio::join!(
        graph::get_all(st, &devices_path, false, 50_000),
        graph::get_all(st, &policies_path, false, 2000),
    );
    let devices = devices.map_err(hint)?;
    let mut notes: Vec<String> = Vec::new();
    let raw_policies = policy_list.as_ref().map(|l| Value::Array(l.clone())).unwrap_or_else(|e| Value::String(e.clone()));
    let policies: HashMap<String, Policy> = match policy_list {
        Ok(list) => list.iter().map(|p| (s(p, "id"), read_policy(p))).collect(),
        Err(e) => {
            notes.push(format!("Couldn't read the compliance policies ({e}), so checks can't be matched to policy settings."));
            HashMap::new()
        }
    };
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

    let per_setting = match setting_states_by_device(st, &run).await {
        Ok(m) => m,
        Err(e) if e == "Cancelled" => return Err(e),
        Err(_) => HashMap::new(),
    };

    let mut states: Vec<Option<Vec<Value>>> = Vec::with_capacity(chosen.len());
    let mut failed = 0;
    for (i, chunk) in chosen.chunks(100).enumerate() {
        run.check()?;
        run.progress(format!("Reading each device's policy results: {} of {} devices", (i * 100).min(chosen.len()), chosen.len()));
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

    // Ask Intune's reporting API which settings failed, for devices whose policy didn't pass.
    let mut per_setting = per_setting;
    let mut report_raw: HashMap<String, Vec<Value>> = HashMap::new();
    let todo: Vec<(String, Vec<String>)> = chosen
        .iter()
        .zip(states.iter())
        .filter_map(|(d, pol)| pol.as_ref().map(|p| (s(d, "id"), failing_policy_ids(d, p, &policies))))
        .filter(|(_, ids)| !ids.is_empty())
        .collect();
    for (i, (did, ids)) in todo.iter().enumerate() {
        run.check()?;
        run.progress(format!("Reading which settings failed: {} of {} devices", i + 1, todo.len()));
        let (more, raw) = report_settings(st, did, ids).await;
        let gave_up = raw.iter().any(|r| r.get("error").is_some()) && more.is_empty();
        for (k, v) in more {
            per_setting.entry(did.clone()).or_default().entry(k).or_default().extend(v);
        }
        report_raw.insert(did.clone(), raw);
        // If the API isn't available in this tenant, don't ask for every device.
        if gave_up && i == 0 {
            break;
        }
    }

    let mut not_checked: HashMap<&str, usize> = HashMap::new();
    let mut not_evaluated = 0usize;
    let rows: Vec<Value> = chosen
        .iter()
        .zip(states.iter())
        .map(|(d, pol)| {
            let (checks, issues, applied) = match pol {
                Some(p) => evaluate(d, p, &policies, per_setting.get(&s(d, "id"))),
                None => (CHECKS.iter().map(|(id, _, _)| (*id, "Couldn't read".to_string())).collect(), vec![], vec![]),
            };
            if checks.values().any(|v| v.starts_with(NO_OWN_POLICY)) {
                not_evaluated += 1;
            }
            for (id, v) in &checks {
                if v.starts_with("Not checked by policy") {
                    *not_checked.entry(id).or_default() += 1;
                }
            }
            json!({
                "deviceName": s(d, "deviceName"), "primaryUser": s(d, "userDisplayName"), "primaryUserUpn": s(d, "userPrincipalName"),
                "serialNumber": s(d, "serialNumber"), "os": os_name(&s(d, "operatingSystem"), &s(d, "osVersion")), "osVersion": s(d, "osVersion"),
                "ownership": match s(d, "managedDeviceOwnerType").as_str() { "company" => "Corporate", "personal" => "Personal (BYOD)", _ => "Unknown" },
                "compliance": compliance_label(&s(d, "complianceState")),
                "updates": checks["updates"], "encryption": checks["encryption"], "protection": checks["protection"],
                "password": checks["password"], "screenlock": checks["screenlock"],
                "encryptedNow": match d["isEncrypted"].as_bool() { Some(true) => "Encrypted", Some(false) => "Not encrypted", None => "Unknown" },
                "issues": issues.join("; "),
                "policies": applied.join("; "),
                "lastCheckIn": d["lastSyncDateTime"],
            })
        })
        .collect();

    if failed > 0 {
        notes.push(format!("Couldn't read the compliance results of {failed} devices."));
    }
    if not_evaluated > 0 {
        notes.push(format!(
            "{not_evaluated} {} been evaluated against a Windows or macOS compliance policy yet (Intune only lists the Default policy). Sync from Intune, wait for the check-in, and run the report again.",
            if not_evaluated == 1 { "device hasn't" } else { "devices haven't" }
        ));
    }
    for (id, label, _) in CHECKS {
        let n = not_checked.get(id).copied().unwrap_or(0);
        if n > 0 && n == rows.len() {
            notes.push(format!("{label} isn't checked by any compliance policy that applies to these devices, so Intune can't report on it. Add it to the compliance policy to include it."));
        } else if n > 0 {
            notes.push(format!("{label} isn't checked for {n} of {} devices (their compliance policy doesn't include it).", rows.len()));
        }
    }
    // Raw data behind the report, to work out a result that looks wrong. No user names or serials.
    let v1_policies = graph::get_all(st, "/deviceManagement/deviceCompliancePolicies?$top=999", false, 2000).await;
    let diagnostics = json!({
        "generated": Utc::now().to_rfc3339(),
        "version": env!("CARGO_PKG_VERSION"),
        "policiesBeta": raw_policies,
        "policiesV1": v1_policies.map(Value::Array).unwrap_or_else(Value::String),
        "readAs": policies.iter().map(|(id, p)| json!({ "id": id, "name": p.name, "platform": p.platform, "settings": p.settings.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>() })).collect::<Vec<_>>(),
        "devices": chosen.iter().zip(states.iter()).map(|(d, pol)| json!({
            "id": s(d, "id"), "deviceName": s(d, "deviceName"), "operatingSystem": s(d, "operatingSystem"), "osVersion": s(d, "osVersion"),
            "complianceState": s(d, "complianceState"), "isEncrypted": d["isEncrypted"], "lastSyncDateTime": d["lastSyncDateTime"],
            "policyStates": pol, "perSetting": per_setting.get(&s(d, "id")), "settingsReport": report_raw.get(&s(d, "id")),
        })).collect::<Vec<_>>(),
        "perSettingDevices": per_setting.len(),
    });
    let who = state.who().await;
    crate::audit::record(&app, &who, "Export compliance checks report", &who.tenant_name, true, &format!("{} of {total} devices ({scope})", rows.len()));
    Ok(json!({ "rows": rows, "total": total, "notes": notes, "diagnostics": diagnostics }))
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

    fn mac_policy() -> HashMap<String, Policy> {
        let p = json!({ "@odata.type": "#microsoft.graph.macOSCompliancePolicy", "id": "p-mac", "displayName": "CP-BYOD-macOS",
            "osMinimumVersion": "15.0", "storageRequireEncryption": true, "firewallEnabled": true, "passwordRequired": true,
            "passwordMinimumLength": 8, "passwordRequiredType": "deviceDefault", "passwordMinutesOfInactivityBeforeLock": null,
            "gatekeeperAllowedAppSource": "notConfigured", "systemIntegrityProtectionEnabled": false });
        HashMap::from([("p-mac".to_string(), read_policy(&p))])
    }
    fn states(mac: &str) -> Vec<Value> {
        vec![
            json!({ "id": "p-win", "displayName": "CP-BYOD-Windows10/11", "state": "notApplicable" }),
            json!({ "id": "p-mac", "displayName": "CP-BYOD-macOS", "state": mac }),
            json!({ "id": "p-def", "displayName": "Default Device Compliance Policy", "state": "compliant" }),
        ]
    }

    #[test]
    fn reads_configured_policy_settings() {
        let pols = mac_policy();
        let mut keys: Vec<&str> = pols["p-mac"].settings.iter().map(|(k, _)| k.as_str()).collect();
        keys.sort();
        assert_eq!(keys, ["firewallenabled", "osminimumversion", "passwordminimumlength", "passwordrequired", "storagerequireencryption"]);
    }

    #[test]
    fn compliant_policy_passes_its_checks() {
        let d = json!({ "osVersion": "15.6.1 (24G90)", "isEncrypted": true });
        let (c, issues, applied) = evaluate(&d, &states("compliant"), &mac_policy(), None);
        assert_eq!(c["updates"], "Compliant");
        assert_eq!(c["encryption"], "Compliant");
        assert_eq!(c["protection"], "Compliant");
        assert_eq!(c["password"], "Compliant");
        assert_eq!(c["screenlock"], "Not checked by policy");
        assert!(issues.is_empty());
        assert_eq!(applied, ["CP-BYOD-macOS (Compliant)", "Default Device Compliance Policy (Compliant)"]);
    }

    #[test]
    fn failing_policy_explained_by_device_or_per_setting_data() {
        let d = json!({ "osVersion": "14.6.1 (23G93)", "isEncrypted": true });
        let (c, issues, _) = evaluate(&d, &states("nonCompliant"), &mac_policy(), None);
        assert_eq!(c["updates"], "Not compliant: OS 14.6.1 is below the minimum 15.0");
        assert_eq!(c["encryption"], "Compliant");
        assert!(c["protection"].starts_with("Unknown: CP-BYOD-macOS is not compliant"));
        assert_eq!(issues, ["OS 14.6.1 is below the minimum 15.0"]);

        let per = HashMap::from([("firewallenabled".to_string(), vec!["nonCompliant".to_string()]), ("passwordrequired".to_string(), vec!["compliant".to_string()])]);
        let (c, issues, _) = evaluate(&d, &states("nonCompliant"), &mac_policy(), Some(&per));
        assert_eq!(c["protection"], "Not compliant: Firewall off");
        assert_eq!(c["password"], "Compliant");
        assert!(issues.contains(&"Firewall off".to_string()));
    }

    #[test]
    fn compliant_device_passes_checks_its_policy_includes() {
        // Intune's per-policy result can lag or read oddly; a device compliant overall passes every required setting.
        let d = json!({ "osVersion": "26.5.2 (25F84)", "isEncrypted": true, "complianceState": "compliant" });
        let (c, issues, applied) = evaluate(&d, &states("unknown"), &mac_policy(), None);
        assert_eq!(c["password"], "Compliant");
        assert_eq!(c["protection"], "Compliant");
        assert_eq!(c["screenlock"], "Not checked by policy");
        assert!(issues.is_empty());
        assert_eq!(applied, ["CP-BYOD-macOS (Compliant)", "Default Device Compliance Policy (Compliant)"]);
    }

    #[test]
    fn encryption_not_in_policy_says_what_the_device_reports() {
        let mut pols = mac_policy();
        pols.get_mut("p-mac").unwrap().settings.retain(|(k, _)| k != "storagerequireencryption");
        let d = json!({ "osVersion": "26.5.2", "isEncrypted": true, "complianceState": "compliant" });
        let (c, _, _) = evaluate(&d, &states("compliant"), &pols, None);
        assert_eq!(c["encryption"], "Not checked by policy (device reports encrypted)");
    }

    #[test]
    fn own_platform_policy_reported_not_applicable_still_counts() {
        // MacBook Air: compliant, but Intune listed its macOS policy as not applicable.
        let s_na = vec![
            json!({ "id": "p-mac", "displayName": "CP-BYOD-macOS", "state": "notApplicable" }),
            json!({ "id": "p-def", "displayName": "Default Device Compliance Policy", "state": "compliant" }),
        ];
        let ok = json!({ "operatingSystem": "macOS", "osVersion": "26.6.2", "isEncrypted": true, "complianceState": "compliant" });
        let (c, issues, applied) = evaluate(&ok, &s_na, &mac_policy(), None);
        assert_eq!(c["password"], "Compliant");
        assert_eq!(c["updates"], "Compliant");
        assert!(issues.is_empty());
        assert_eq!(applied[0], "CP-BYOD-macOS (Compliant)");
        // Same, but not compliant: nothing to go on except the device's own OS version.
        let bad = json!({ "operatingSystem": "macOS", "osVersion": "26.6.2", "isEncrypted": true, "complianceState": "noncompliant" });
        let (c, issues, applied) = evaluate(&bad, &s_na, &mac_policy(), None);
        assert_eq!(c["password"], "Not evaluated yet");
        assert_eq!(c["updates"], "Compliant");
        assert_eq!(issues, ["Intune hasn't reported which policy or setting failed"]);
        assert_eq!(applied[0], "CP-BYOD-macOS (Not reported)");
        // A Windows device never picks up the macOS policy.
        let win = json!({ "operatingSystem": "Windows", "osVersion": "10.0.26300.1", "complianceState": "compliant" });
        let (c, _, applied) = evaluate(&win, &s_na, &mac_policy(), None);
        assert_eq!(c["password"], NO_OWN_POLICY);
        assert_eq!(applied, ["Default Device Compliance Policy (Compliant)"]);
    }

    #[test]
    fn compliant_device_lists_no_failures() {
        // MMSUR-593857: compliant overall while Intune still has the policy as not compliant.
        let d = json!({ "operatingSystem": "macOS", "osVersion": "26.1", "isEncrypted": true, "complianceState": "compliant" });
        let (_, issues, list) = evaluate(&d, &states("nonCompliant"), &mac_policy(), None);
        assert!(issues.is_empty());
        assert!(list.iter().all(|p| p.ends_with("(Compliant)")));
        // A policy error is still shown in the list, without making the device fail.
        let (_, issues, list) = evaluate(&d, &states("error"), &mac_policy(), None);
        assert!(issues.is_empty());
        assert!(list.iter().any(|p| p.ends_with("(Error)")), "{list:?}");
    }

    #[test]
    fn unexplained_failure_is_listed() {
        let d = json!({ "osVersion": "15.6.1", "isEncrypted": true });
        let s = vec![json!({ "id": "p-def", "displayName": "Default Device Compliance Policy", "state": "nonCompliant" })];
        let (c, issues, _) = evaluate(&d, &s, &mac_policy(), None);
        assert_eq!(c["updates"], "Not checked by policy");
        assert_eq!(issues, ["Default Device Compliance Policy: not compliant"]);
        let per = HashMap::from([("requireremaincontact".to_string(), vec!["nonCompliant".to_string()])]);
        let (_, issues, _) = evaluate(&d, &s, &mac_policy(), Some(&per));
        assert_eq!(issues, ["Hasn't checked in with Intune for too long"]);
        let (c, _, _) = evaluate(&d, &[], &mac_policy(), None);
        assert_eq!(c["updates"], "No compliance policy applies");
    }

    #[test]
    fn versions() {
        assert_eq!(version_below("14.6.1 (23G93)", "15.0"), Some(true));
        assert_eq!(version_below("15.0", "15.0"), Some(false));
        assert_eq!(version_below("10.0.26100.2314", "10.0.22631.0"), Some(false));
        assert_eq!(version_below("", "15.0"), None);
    }

    #[test]
    fn reads_intune_report_rows() {
        let body = json!({ "Schema": [{ "Column": "SettingName" }, { "Column": "SettingStatus" }],
            "Values": [["Windows10CompliancePolicy.PasswordRequired", 4], ["Windows10CompliancePolicy.BitLockerEnabled", 2]] });
        let rows = report_rows(&body);
        assert_eq!(rows.len(), 2);
        assert_eq!(report_status(&rows[0]["SettingStatus"]), "nonCompliant");
        assert_eq!(report_status(&rows[1]["SettingStatus"]), "compliant");
        assert_eq!(report_status(&json!("Not compliant")), "nonCompliant");
        assert_eq!(report_status(&json!("Error")), "error");
        assert_eq!(setting_key(&json!({ "setting": rows[0]["SettingName"] })), "passwordrequired");
    }

    #[test]
    fn per_setting_errors_are_named() {
        let d = json!({ "operatingSystem": "macOS", "osVersion": "26.1", "isEncrypted": true, "complianceState": "noncompliant" });
        let per = HashMap::from([
            ("passwordrequired".to_string(), vec!["error".to_string()]),
            ("passwordminimumlength".to_string(), vec!["nonCompliant".to_string()]),
        ]);
        let (c, issues, _) = evaluate(&d, &states("error"), &mac_policy(), Some(&per));
        assert!(c["password"].starts_with("Not compliant: "), "{}", c["password"]);
        assert!(issues.iter().all(|i| !i.contains("reported an error evaluating this policy")), "{issues:?}");
    }
}
