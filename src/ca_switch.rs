//! Moves a tenant from security defaults to Conditional Access. The policies are created turned
//! off, then switched on straight after security defaults go off. If any of that fails, it's
//! all put back. Works on a private copy of the session, like the breach response page.

use crate::breach::{self, INCIDENT};
use crate::breach_collect::POLICY_READ;
use crate::commands::{is_guid, s, Res};
use crate::respond::{copy_of, same_tenant, set_staff_pending};
use crate::session::{claims, missing_permission, quiet_permission};
use crate::state::{AppState, SessionInfo};
use crate::{audit, graph, tenants};
use chrono::{Duration as CDuration, Utc};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Duration;
use tauri::{AppHandle, State};

const POLICY_WRITE: &str = "Policy.ReadWrite.ConditionalAccess";
const DEFAULTS: &str = "/policies/identitySecurityDefaultsEnforcementPolicy";
const POLICIES: &str = "/identity/conditionalAccess/policies";
const GLOBAL_ADMIN: &str = "62e90394-69f5-4237-9190-012177145e10";
/// Microsoft leaves the directory sync accounts out of security defaults too.
const SYNC_ACCOUNTS: &str = "d29b2b05-8046-44ba-8758-1e26182fcf32";
/// "Windows Azure Service Management API": the Azure portal, PowerShell and CLI.
const AZURE: &str = "797f4846-ba00-4fd7-ba43-dac1f8f63013";
/// The roles security defaults always ask for MFA.
const ADMIN_ROLES: [&str; 16] = [
    GLOBAL_ADMIN, "9b895d92-2cd3-44c7-9d02-a6ac2d5ea5c3", "c4e39bd9-1100-46d3-8c65-fb160da0071f", "b0f54661-2d74-4c50-afa3-1ec803f12efe",
    "158c047a-c907-4556-b7ef-446551a6b5f7", "b1be1c3e-b65d-4f19-8427-f6fa0d97feb9", "29232cdf-9323-42fd-ade2-1d097af3e4de", "729827e3-9c14-49f7-bb1b-9608f156bbb8",
    "966707d0-3269-4727-9be2-8c3a10f19b9d", "7be44c8a-adaf-4e2a-84d6-ab2649e08a13", "e8611ab8-c189-46e8-94e1-60213ab1f814", "194ae4cb-b126-40b2-bd5b-6091b380977d",
    "f28a1f50-f6e7-4571-818b-6a12f2af6b6c", "fe930be7-5e62-47db-91af-98c3a49a38b1", "0526716b-113d-4c15-b2c8-68e3c22b9f80", "45d8d3c5-c802-45c6-b32a-1d70b5e1e86e",
];

// ------------------------------------------------------------------ the policies

struct Kind {
    key: &'static str,
    /// Also how the app finds its policy again.
    name: &'static str,
    what: &'static str,
    optional: bool,
}

const SUPPLIER: &str = "supplier";
/// Version 0.4.16 put this in front of the names.
const OLD_PREFIX: &str = "Tenant Toolkit: ";
const KINDS: [Kind; 6] = [
    Kind { key: "all", name: "Require MFA for all users", what: "Everyone needs MFA for every app. Security defaults only ask when Microsoft thinks it's needed.", optional: false },
    Kind { key: "admins", name: "Require MFA for admins", what: "The 16 admin roles that security defaults cover. Still protects admins if someone narrows the policy above.", optional: false },
    Kind { key: "legacy", name: "Block legacy authentication", what: "Blocks old sign-in methods that can't do MFA. Security defaults block these too.", optional: false },
    Kind { key: "azure", name: "Require MFA for Azure management", what: "Azure portal, PowerShell and command line.", optional: false },
    Kind { key: "device", name: "Block device code sign-in", what: "Attackers often abuse these codes. Leave it out if Teams Rooms, phones or tools here sign in with a code.", optional: true },
    Kind { key: SUPPLIER, name: "Block Synnex Australia", what: "Only Synnex Australia's partner accounts. Your own accounts and other partners aren't affected.", optional: true },
];

fn spec(key: &str, name: &str, keep_out: &[String]) -> Value {
    if key == SUPPLIER {
        let mut p = breach::block_policy(&INCIDENT);
        p["state"] = json!("disabled");
        return p;
    }
    let block = matches!(key, "legacy" | "device");
    let mut users = json!({ "includeUsers": ["All"], "excludeUsers": keep_out });
    if key == "admins" {
        users = json!({ "includeRoles": ADMIN_ROLES, "excludeUsers": keep_out });
    } else if !block {
        users["excludeRoles"] = json!([SYNC_ACCOUNTS]);
    }
    let mut p = json!({
        "displayName": name, "state": "disabled",
        "conditions": {
            "clientAppTypes": if key == "legacy" { json!(["exchangeActiveSync", "other"]) } else { json!(["all"]) },
            "applications": { "includeApplications": [if key == "azure" { AZURE } else { "All" }] },
            "users": users,
        },
        "grantControls": { "operator": "OR", "builtInControls": [if block { "block" } else { "mfa" }] },
    });
    if key == "device" {
        p["conditions"]["authenticationFlows"] = json!({ "transferMethods": "deviceCodeFlow" });
    }
    p
}

/// Whether a policy still does what the app made it for. Extra people left out are fine: that's
/// a choice someone can make in Entra. Anything else that narrows it isn't.
fn sound(key: &str, p: &Value) -> bool {
    let want = spec(key, "", &[]);
    let set = |v: &Value| breach::list(v).into_iter().map(|x| x.to_lowercase()).collect::<HashSet<_>>();
    let (c, w) = (&p["conditions"], &want["conditions"]);
    let same = |a: &str, b: &str| set(&c[a][b]) == set(&w[a][b]);
    let covers = |k: &str| set(&w["users"][k]).is_subset(&set(&c["users"][k]));
    let narrowed = c.as_object().into_iter().flatten().any(|(k, v)| {
        !["users", "applications", "clientAppTypes"].contains(&k.as_str()) && !k.starts_with('@') && breach::is_set(v) && !(k == "authenticationFlows" && key == "device")
    });
    let flows = s(&c["authenticationFlows"], "transferMethods");
    set(&p["grantControls"]["builtInControls"]) == set(&want["grantControls"]["builtInControls"])
        && same("applications", "includeApplications")
        && !breach::is_set(&c["applications"]["excludeApplications"])
        && !breach::is_set(&c["applications"]["applicationFilter"])
        && covers("includeUsers")
        && covers("includeRoles")
        && set(&c["clientAppTypes"]) == set(&w["clientAppTypes"])
        && (key != "device" || flows.split(',').any(|f| f.trim() == "deviceCodeFlow"))
        && !narrowed
}

#[derive(Clone, Debug, PartialEq)]
struct Found {
    key: &'static str,
    id: String,
    on: bool,
    sound: bool,
}

/// The policy for a kind. The names are ordinary ones a customer might have used too, so one
/// only counts when it does the whole job. A policy with the old prefix is always the app's.
fn mine<'a>(k: &Kind, policies: &'a [Value]) -> Option<&'a Value> {
    let named = |n: &str| policies.iter().filter(|p| s(p, "displayName").trim().eq_ignore_ascii_case(n)).collect::<Vec<_>>();
    let old = named(&format!("{OLD_PREFIX}{}", k.name));
    let whole = |p: &&Value| sound(k.key, p);
    named(k.name).into_iter().find(whole).or_else(|| old.iter().copied().find(whole)).or_else(|| old.first().copied())
}

/// The policies this tool made, and any policy that blocks the supplier.
fn find(policies: &[Value]) -> Vec<Found> {
    let mut out = Vec::new();
    for k in KINDS.iter().filter(|k| k.key != SUPPLIER) {
        if let Some(p) = mine(k, policies) {
            out.push(Found { key: k.key, id: s(p, "id"), on: s(p, "state") == "enabled", sound: sound(k.key, p) });
        }
    }
    let block = breach::find_block(policies, &INCIDENT);
    let id = match (&block.policy, &block.fix) {
        (Some(name), _) => policies.iter().find(|p| s(p, "displayName") == *name && s(p, "state") == "enabled").map(|p| s(p, "id")),
        (None, Some((id, _))) => Some(id.clone()),
        _ => None,
    };
    if let Some(id) = id {
        out.push(Found { key: SUPPLIER, id, on: block.policy.is_some(), sound: true });
    }
    out
}

/// Policies that are on and aren't this tool's. Microsoft won't turn security defaults on with them.
fn others_on(policies: &[Value], found: &[Found]) -> Vec<String> {
    policies.iter().filter(|p| s(p, "state") == "enabled" && !found.iter().any(|f| f.id == s(p, "id"))).map(|p| s(p, "displayName")).collect()
}

async fn read(st: &AppState) -> Res<(Vec<Value>, bool)> {
    let policies = graph::get_all(st, POLICIES, false, 1000).await?;
    let on = graph::get(st, DEFAULTS).await?["isEnabled"].as_bool().ok_or("Security defaults couldn't be read")?;
    Ok((policies, on))
}

// ------------------------------------------------------------------ the check

/// Names that usually belong to a device or a script, not a person.
fn looks_automatic(u: &str) -> bool {
    let name = u.split('@').next().unwrap_or("").to_lowercase();
    ["scan", "print", "copier", "svc", "service", "smtp", "noreply", "no-reply", "backup", "relay", "alert", "kiosk", "room", "sync", "robot", "automation", "api"].iter().any(|w| name.contains(w))
}

fn has_p1(u: &Value) -> bool {
    u["assignedPlans"].as_array().into_iter().flatten().any(|p| {
        s(p, "capabilityStatus") != "Deleted" && ["41781fb2-bc02-4b7c-bd55-b576c07bb09d", "eec0eb4f-6444-4f95-aba0-50c24d67f998"].contains(&s(p, "servicePlanId").to_lowercase().as_str())
    })
}

/// Successful sign-ins in the last 7 days that blocking legacy authentication would stop.
async fn legacy(st: &AppState) -> Res<Value> {
    let since = (Utc::now() - CDuration::days(7)).format("%Y-%m-%dT%H:%M:%SZ");
    let clients = crate::security::LEGACY_CLIENTS.iter().map(|c| format!("clientAppUsed eq '{c}'")).collect::<Vec<_>>().join(" or ");
    let filter = format!("createdDateTime ge {since} and signInEventTypes/any(t: t eq 'interactiveUser' or t eq 'nonInteractiveUser') and status/errorCode eq 0 and ({clients})");
    sign_ins(st, &filter, |r| crate::security::LEGACY_CLIENTS.contains(&s(r, "clientAppUsed").as_str()), "clientAppUsed").await
}

/// Successful sign-ins that used one protocol in the last 7 days, by person and app.
async fn protocol(st: &AppState, name: &str) -> Res<Value> {
    let since = (Utc::now() - CDuration::days(7)).format("%Y-%m-%dT%H:%M:%SZ");
    let filter = format!("createdDateTime ge {since} and signInEventTypes/any(t: t eq 'interactiveUser' or t eq 'nonInteractiveUser') and authenticationProtocol eq '{name}'");
    sign_ins(st, &filter, |r| s(r, "authenticationProtocol") == name, "appDisplayName").await
}

/// Successful sign-ins, counted by person and by `field`.
async fn sign_ins(st: &AppState, filter: &str, wanted: impl Fn(&Value) -> bool, field: &str) -> Res<Value> {
    let rows = graph::get_all(st, &format!("https://graph.microsoft.com/beta/auditLogs/signIns?$filter={}&$top=500", urlencoding::encode(filter)), false, 5000).await?;
    let mut by: BTreeMap<(String, String), (usize, String)> = BTreeMap::new();
    // Checked again here, in case Microsoft ignores that part of the filter.
    for r in rows.iter().filter(|r| r["status"]["errorCode"] == 0 && wanted(r)) {
        let e = by.entry((s(r, "userPrincipalName"), s(r, field))).or_default();
        e.0 += 1;
        e.1 = e.1.clone().max(s(r, "createdDateTime"));
    }
    Ok(by.into_iter().map(|((user, app), (n, last))| json!({ "user": user, "app": app, "count": n, "last": last })).collect())
}

async fn check(st: &AppState, who: &SessionInfo) -> Res<Value> {
    let (state, skus, users, reg, admins, ropc, device) = tokio::join!(
        read(st),
        graph::get_all(st, "/subscribedSkus", false, 1000),
        graph::get_all(st, "/users?$select=id,displayName,userPrincipalName,accountEnabled,userType,assignedPlans&$top=999", false, 100_000),
        graph::get_all(st, "/reports/authenticationMethods/userRegistrationDetails?$top=999", false, 100_000),
        admins(st),
        protocol(st, "ropc"),
        protocol(st, "deviceCode"),
    );
    let (policies, defaults_on) = state?;
    let mut notes: Vec<String> = Vec::new();
    let tier = skus.map(|k| breach::tier(&k)).unwrap_or(breach::Tier::Unknown);
    let users = users.map_err(|e| notes.push(format!("Accounts couldn't be read, so licences and MFA registration weren't compared: {e}"))).unwrap_or_default();
    let reg = reg.map_err(|e| notes.push(format!("MFA registration couldn't be read. Check it in Entra > Authentication methods > User registration details: {e}"))).ok();
    let is_admin: HashSet<String> = reg.iter().flatten().filter(|r| r["isAdmin"] == true).map(|r| s(r, "userPrincipalName").to_lowercase()).collect();
    let registered: HashMap<String, bool> = reg.iter().flatten().map(|r| (s(r, "id"), r["isMfaRegistered"] == true)).collect();
    let mfa = |id: &str| registered.get(id).copied();
    let people: Vec<&Value> = users.iter().filter(|u| u["accountEnabled"] == true && s(u, "userType") != "Guest").collect();
    let brief = |u: &Value| json!({ "id": s(u, "id"), "name": s(u, "displayName"), "upn": s(u, "userPrincipalName"), "auto": looks_automatic(&s(u, "userPrincipalName")), "admin": is_admin.contains(&s(u, "userPrincipalName").to_lowercase()) });
    let no_licence: Vec<Value> = people.iter().filter(|u| !has_p1(u)).map(|u| brief(u)).collect();
    let mut no_mfa: Vec<Value> = if reg.is_some() { people.iter().filter(|u| mfa(&s(u, "id")) != Some(true)).map(|u| brief(u)).collect() } else { vec![] };
    no_mfa.sort_by_key(|u| (u["auto"] != true, s(u, "upn").to_lowercase()));
    let admins: Vec<Value> = admins
        .map_err(|e| notes.push(format!("Global Administrators couldn't be read: {e}")))
        .unwrap_or_default()
        .iter()
        .map(|a| json!({ "id": s(a, "id"), "name": s(a, "displayName"), "upn": s(a, "userPrincipalName"), "mfa": mfa(&s(a, "id")), "me": s(a, "userPrincipalName").eq_ignore_ascii_case(&who.user_principal_name) }))
        .collect();
    let mut logs = |r: Res<Value>, what: &str| r.map_err(|e| notes.push(format!("{what} couldn't be read from the sign-in log. A tenant that only just got Entra ID P1 may have to wait: {e}"))).unwrap_or(Value::Null);
    // Security defaults already block these, so they only matter when those are off.
    let legacy = if defaults_on { Value::Null } else { logs(legacy(st).await, "Old sign-in methods") };
    let (mut ropc, device) = (logs(ropc, "Sign-ins with just a password"), logs(device, "Device code sign-ins"));
    for r in ropc.as_array_mut().into_iter().flatten() {
        r["admin"] = json!(is_admin.contains(&s(r, "user").to_lowercase()));
    }
    let found = find(&policies);
    let others = others_on(&policies, &found);
    let excluded = KINDS.iter().filter(|k| k.key != SUPPLIER).find_map(|k| mine(k, &policies)).map(|p| breach::list(&p["conditions"]["users"]["excludeUsers"]));
    Ok(json!({
        "tenantId": who.tenant_id, "tenant": who.tenant_name, "at": Utc::now().to_rfc3339(), "tier": tier.text(), "premium": tier.premium(), "defaultsOn": defaults_on,
        "policies": KINDS.iter().map(|k| {
            let f = found.iter().find(|f| f.key == k.key);
            json!({ "key": k.key, "name": k.name, "what": k.what, "optional": k.optional, "exists": f.is_some(), "on": f.is_some_and(|f| f.on), "sound": f.map(|f| f.sound).unwrap_or(true) })
        }).collect::<Vec<_>>(),
        "others": others, "excluded": excluded, "admins": admins, "people": people.len(), "noLicence": no_licence, "noMfa": no_mfa, "mfaRead": reg.is_some(), "usersRead": !users.is_empty(),
        "ropc": ropc, "device": device, "legacy": legacy, "notes": notes,
    }))
}

/// Accounts that are Global Administrators all the time and can sign in.
async fn admins(st: &AppState) -> Res<Vec<Value>> {
    let rows = graph::get_all(st, &format!("/directoryRoles(roleTemplateId='{GLOBAL_ADMIN}')/members?$select=id,displayName,userPrincipalName,accountEnabled"), false, 1000).await?;
    Ok(rows.into_iter().filter(|a| a["accountEnabled"] == true && !s(a, "userPrincipalName").is_empty()).collect())
}

/// Keeps a reminder while admins are covered and staff aren't. It goes when a check finds that
/// everyone is, however that was done.
fn remember(app: &AppHandle, who: &SessionInfo, v: &Value) {
    let on = |key: &str| v["policies"].as_array().into_iter().flatten().any(|p| p["key"] == key && p["on"] == true);
    set_staff_pending(app, who, on("admins") && !on("all") && v["defaultsOn"] == false);
}

#[tauri::command]
pub async fn ca_switch_check(app: AppHandle, state: State<'_, AppState>) -> Res<Value> {
    let who = state.who().await;
    let copy = copy_of(&app, &state, &who, false).await?;
    let out = if quiet_permission(&copy, POLICY_READ).await { check(&copy, &who).await.inspect(|v| remember(&app, &who, v)) } else { Err(format!("NEEDS_PERMISSION:{POLICY_READ}")) };
    tenants::give_back(&state, copy).await;
    out
}

// ------------------------------------------------------------------ the changes

fn explain(e: String) -> String {
    if missing_permission(&e) { format!("Your account isn't allowed to do this. It needs the Conditional Access Administrator role. Microsoft said: {e}") } else { e }
}

async fn set_state(st: &AppState, f: &Found, on: bool) -> Res<()> {
    let body = if on && f.key == SUPPLIER { breach::block_fix() } else { json!({ "state": if on { "enabled" } else { "disabled" } }) };
    graph::patch(st, &format!("{POLICIES}/{}", graph::seg(&f.id)), &body).await.map(|_| ())
}

async fn pause(secs: u64) {
    tokio::time::sleep(if cfg!(test) { Duration::from_millis(1) } else { Duration::from_secs(secs) }).await;
}

/// Microsoft can take a while to notice that security defaults, or the policies, are off.
async fn insist<F, Fut>(waits: &[u64], mut f: F) -> Res<()>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Res<()>>,
{
    let mut last = f().await;
    for w in waits {
        if last.is_ok() {
            break;
        }
        pause(*w).await;
        last = f().await;
    }
    last
}

async fn set_defaults(st: &AppState, on: bool) -> Res<()> {
    graph::patch(st, DEFAULTS, &json!({ "isEnabled": on })).await?;
    // Read back: this must be known before the next step.
    for wait in [1, 2, 4] {
        if graph::get(st, DEFAULTS).await.is_ok_and(|d| d["isEnabled"] == on) {
            return Ok(());
        }
        pause(wait).await;
    }
    Err(format!("Security defaults still show as {}.", if on { "off" } else { "on" }))
}

/// Runs one change on a copy of the session, then checks the tenant again.
async fn act(app: &AppHandle, state: &AppState, tenant_id: &str, job: Job) -> Res<Value> {
    let who = same_tenant(state, tenant_id).await?;
    let copy = copy_of(app, state, &who, false).await?;
    let out = async {
        if !quiet_permission(&copy, POLICY_WRITE).await || !quiet_permission(&copy, POLICY_READ).await {
            return Err(format!("NEEDS_PERMISSION:{POLICY_WRITE}"));
        }
        let (name, done) = match job {
            Job::Create { keep_out, optional, scope } => ("Create Conditional Access policies (off)", create(&copy, keep_out, optional, scope).await),
            Job::Switch(scope) => ("Move from security defaults to Conditional Access", switch(&copy, scope).await),
            Job::Off => ("Turn off Conditional Access policies", turn_off(&copy).await),
            Job::Undo => ("Go back to security defaults", undo(&copy).await),
        };
        match &done {
            Ok(d) => audit::record(app, &who, name, &who.tenant_name, true, d),
            Err(e) => audit::record(app, &who, name, &who.tenant_name, false, e),
        }
        done?;
        check(&copy, &who).await.inspect(|v| remember(app, &who, v)).map_err(|e| format!("It was done and read back, but the page couldn't be refreshed: {e}"))
    }
    .await;
    tenants::give_back(state, copy).await;
    out
}

/// Who the policies are for. Admins only is for a tenant that has nothing yet: it can't be
/// used in place of security defaults, which cover everyone.
#[derive(Clone, Copy, PartialEq)]
enum Scope {
    Everyone,
    Admins,
}

impl Scope {
    fn from(admins_only: bool) -> Self {
        if admins_only { Scope::Admins } else { Scope::Everyone }
    }
    fn has(self, key: &str) -> bool {
        self == Scope::Everyone || key != "all"
    }
}

const NOT_WITH_DEFAULTS: &str = "Security defaults are on, and they protect everyone. Covering only admins would leave staff with less than they have now, so nothing was changed.";

enum Job {
    Create { keep_out: Vec<String>, optional: Vec<String>, scope: Scope },
    Switch(Scope),
    /// Turns the admins-only policies off again, leaving security defaults off as they were.
    Off,
    Undo,
}

#[tauri::command]
pub async fn ca_switch_create(app: AppHandle, state: State<'_, AppState>, tenant_id: String, keep_out: Vec<String>, optional: Vec<String>, admins_only: bool) -> Res<Value> {
    act(&app, &state, &tenant_id, Job::Create { keep_out, optional, scope: Scope::from(admins_only) }).await
}

#[tauri::command]
pub async fn ca_switch_on(app: AppHandle, state: State<'_, AppState>, tenant_id: String, admins_only: bool) -> Res<Value> {
    act(&app, &state, &tenant_id, Job::Switch(Scope::from(admins_only))).await
}

#[tauri::command]
pub async fn ca_switch_off(app: AppHandle, state: State<'_, AppState>, tenant_id: String) -> Res<Value> {
    act(&app, &state, &tenant_id, Job::Off).await
}

#[tauri::command]
pub async fn ca_switch_undo(app: AppHandle, state: State<'_, AppState>, tenant_id: String) -> Res<Value> {
    act(&app, &state, &tenant_id, Job::Undo).await
}

/// Only standing Global Administrators can be the emergency account.
fn emergency(chosen: &[String], admins: &[Value]) -> bool {
    !chosen.is_empty() && chosen.iter().all(|c| is_guid(c) && admins.iter().any(|a| s(a, "id").eq_ignore_ascii_case(c)))
}

async fn create(st: &AppState, keep_out: Vec<String>, optional: Vec<String>, scope: Scope) -> Res<String> {
    let skus = graph::get_all(st, "/subscribedSkus", false, 1000).await?;
    if !breach::tier(&skus).premium() {
        return Err("This tenant doesn't have Entra ID P1 or P2, so it can't use Conditional Access. Keep security defaults on.".into());
    }
    if !emergency(&keep_out, &admins(st).await?) {
        return Err("Choose at least one emergency account. It has to be a Global Administrator that can sign in.".into());
    }
    let (policies, defaults_on) = read(st).await?;
    if defaults_on && scope == Scope::Admins {
        return Err(NOT_WITH_DEFAULTS.into());
    }
    let found = find(&policies);
    let mut made = Vec::new();
    for k in KINDS.iter().filter(|k| scope.has(k.key)).filter(|k| !k.optional || optional.iter().any(|o| o == k.key)).filter(|k| !found.iter().any(|f| f.key == k.key)) {
        if let Err(e) = graph::post(st, POLICIES, &spec(k.key, k.name, &keep_out)).await {
            let before = if made.is_empty() { "Nothing was created.".to_string() } else { format!("These were created and are off: {}.", made.join(", ")) };
            return Err(format!("\"{}\" couldn't be created. {before} {}", k.name, explain(e)));
        }
        made.push(k.name);
    }
    for wait in [1, 3, 5, 8] {
        pause(wait).await;
        if let Ok((p, _)) = read(st).await {
            let now = find(&p);
            if KINDS.iter().filter(|k| made.contains(&k.name)).all(|k| now.iter().any(|f| f.key == k.key)) {
                return Ok(format!("Created, turned off: {}. Emergency accounts: {}", made.join(", "), keep_out.join(", ")));
            }
        }
    }
    Err("The policies were sent, but Microsoft doesn't show them all yet. Check again in a minute.".into())
}

/// Why the switch can't start. Nothing has been changed at this point.
fn not_ready(policies: &[Value], found: &[Found], admins: &[Value], scope: Scope) -> Option<String> {
    let missing: Vec<&str> = KINDS.iter().filter(|k| !k.optional && scope.has(k.key) && !found.iter().any(|f| f.key == k.key)).map(|k| k.name).collect();
    if !missing.is_empty() {
        return Some(format!("Create the policies first. Missing: {}.", missing.join(", ")));
    }
    let changed: Vec<&str> = KINDS.iter().filter(|k| found.iter().any(|f| f.key == k.key && !f.sound)).map(|k| k.name).collect();
    if !changed.is_empty() {
        return Some(format!("These were changed in Entra and no longer do what security defaults did: {}. Delete them there, then create them again here.", changed.join(", ")));
    }
    // The same account has to be left out of every policy that could lock people out.
    let safe = admins.iter().any(|a| {
        found.iter().filter(|f| f.key != SUPPLIER).all(|f| {
            policies.iter().find(|p| s(p, "id") == f.id).is_some_and(|p| breach::list(&p["conditions"]["users"]["excludeUsers"]).iter().any(|x| x.eq_ignore_ascii_case(&s(a, "id"))))
        })
    });
    (!safe).then(|| "No working Global Administrator is left out of all the policies, so a mistake could lock everyone out. Exclude the same emergency account from each one in Entra.".into())
}

async fn switch(st: &AppState, scope: Scope) -> Res<String> {
    // A new token now, so it can't run out part-way, and proof that this sign-in will pass MFA.
    if let Some(x) = st.session.lock().await.as_mut() {
        x.tokens.expires_at = std::time::Instant::now();
    }
    let token = graph::access_token(st).await?;
    if !quiet_permission(st, POLICY_WRITE).await || !quiet_permission(st, POLICY_READ).await {
        return Err(format!("NEEDS_PERMISSION:{POLICY_WRITE}"));
    }
    // Without security defaults nothing may have asked for MFA yet, so being registered is enough.
    let me = claims(&token);
    if me["amr"].as_array().is_some_and(|a| !a.iter().any(|x| x == "mfa")) {
        let mine = graph::get(st, &format!("/reports/authenticationMethods/userRegistrationDetails/{}", graph::seg(&s(&me, "oid")))).await;
        if !mine.is_ok_and(|r| r["isMfaRegistered"] == true) {
            return Err("Your own account doesn't show as registered for MFA, so the new policies could lock you out. Nothing was changed. Register at https://aka.ms/mfasetup, sign out of this tenant in the app and sign in again, then try again.".into());
        }
    }
    switch_over(st, scope).await
}

async fn switch_over(st: &AppState, scope: Scope) -> Res<String> {
    let (policies, was_on) = read(st).await?;
    if was_on && scope == Scope::Admins {
        return Err(NOT_WITH_DEFAULTS.into());
    }
    let found: Vec<Found> = find(&policies).into_iter().filter(|f| scope.has(f.key)).collect();
    if let Some(why) = not_ready(&policies, &found, &admins(st).await?, scope) {
        return Err(format!("{why} Nothing was changed."));
    }
    let todo: Vec<&Found> = found.iter().filter(|f| !f.on).collect();
    if todo.is_empty() && !was_on {
        return Ok("Already done.".into());
    }
    let failed = async {
        if was_on {
            set_defaults(st, false).await.map_err(|e| format!("Security defaults couldn't be turned off. {}", explain(e)))?;
        }
        for f in &todo {
            let name = KINDS.iter().find(|k| k.key == f.key).map(|k| k.name).unwrap_or_default();
            insist(&[2, 4, 8, 15], || set_state(st, f, true)).await.map_err(|e| format!("\"{name}\" couldn't be turned on. {}", explain(e)))?;
        }
        // Everything has to read back as on.
        let mut seen = String::from("The policies don't show as on.");
        for wait in [1, 3, 6, 10] {
            pause(wait).await;
            match read(st).await {
                Ok((p, on)) => {
                    let now = find(&p);
                    if !on && found.iter().all(|f| now.iter().any(|n| n.id == f.id && n.on && n.sound)) {
                        return Ok(());
                    }
                }
                Err(e) => seen = format!("The result couldn't be read back. {e}"),
            }
        }
        Err(seen)
    }
    .await;
    match failed {
        Ok(()) => Ok(format!("{} Turned on: {}", if was_on { "Security defaults are off." } else { "" }, names(&todo)).trim().to_string()),
        Err(why) => Err(format!("{why} {}", put_back(st, &todo, was_on).await)),
    }
}

fn names(list: &[&Found]) -> String {
    list.iter().filter_map(|f| KINDS.iter().find(|k| k.key == f.key)).map(|k| k.name).collect::<Vec<_>>().join(", ")
}

/// Undoes a switch that failed, and says exactly how it was left.
async fn put_back(st: &AppState, changed: &[&Found], defaults: bool) -> String {
    let mut stuck = Vec::new();
    for f in changed {
        if insist(&[2, 5], || set_state(st, f, false)).await.is_err() {
            stuck.push(*f);
        }
    }
    let back = if defaults { insist(&[3, 6, 12, 20], || set_defaults(st, true)).await } else { Ok(()) };
    match (back, stuck.is_empty()) {
        (Ok(()), true) if defaults => "Everything was put back: security defaults are on and the new policies are off.".into(),
        (Ok(()), true) => "The new policies were turned off again.".into(),
        (Ok(()), false) => format!("These policies couldn't be turned off again: {}. Check them in Entra.", names(&stuck)),
        (Err(e), _) => format!("SECURITY DEFAULTS COULDN'T BE TURNED BACK ON, so this tenant may have no MFA protection. Turn them on now: Entra admin center > Entra ID > Overview > Properties > Manage security defaults. {e}"),
    }
}

/// Only for the admins-only policies. The supplier stays blocked.
async fn turn_off(st: &AppState) -> Res<String> {
    let (policies, defaults_on) = read(st).await?;
    let found = find(&policies);
    if defaults_on || found.iter().any(|f| f.key == "all" && f.on) {
        return Err("Everyone is covered here, so use Undo instead. Nothing was changed.".into());
    }
    let ours: Vec<&Found> = found.iter().filter(|f| f.on && f.key != SUPPLIER).collect();
    for f in &ours {
        insist(&[2, 5], || set_state(st, f, false)).await.map_err(|e| format!("Not every policy could be turned off. Check them in Entra. {}", explain(e)))?;
    }
    for wait in [1, 3, 6, 10] {
        pause(wait).await;
        if read(st).await.is_ok_and(|(p, _)| find(&p).iter().all(|f| !f.on || f.key == SUPPLIER)) {
            return Ok(format!("Turned off: {}", names(&ours)));
        }
    }
    Err("The policies were turned off, but Microsoft doesn't show it yet. Check again in a minute.".into())
}

async fn undo(st: &AppState) -> Res<String> {
    let (policies, on) = read(st).await?;
    let found = find(&policies);
    if on {
        return Ok("Security defaults were already on.".into());
    }
    let others = others_on(&policies, &found);
    if !others.is_empty() {
        return Err(format!("Microsoft won't turn security defaults on while other policies are on: {}. Nothing was changed.", others.join(", ")));
    }
    let ours: Vec<&Found> = found.iter().filter(|f| f.on).collect();
    let done = async {
        for f in &ours {
            insist(&[2, 5], || set_state(st, f, false)).await.map_err(|e| format!("A policy couldn't be turned off. {}", explain(e)))?;
        }
        insist(&[3, 6, 12, 20], || set_defaults(st, true)).await.map_err(|e| format!("Security defaults couldn't be turned on. {}", explain(e)))
    }
    .await;
    if let Err(why) = done {
        // Better the policies than nothing. They can't be on while security defaults are.
        let _ = insist(&[2, 5], || set_defaults(st, false)).await;
        let mut stuck = Vec::new();
        for f in &ours {
            if insist(&[2, 4, 8], || set_state(st, f, true)).await.is_err() {
                stuck.push(*f);
            }
        }
        return Err(if stuck.is_empty() {
            format!("{why} The policies were turned back on, so nothing has changed.")
        } else {
            format!("{why} THESE POLICIES ARE STILL OFF: {}. Turn them on in Entra now.", names(&stuck))
        });
    }
    Ok(format!("Security defaults are on. Turned off: {}", names(&ours)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ADMIN: &str = "11111111-2222-3333-4444-555555555555";

    fn made() -> Vec<Value> {
        KINDS
            .iter()
            .map(|k| {
                let mut p = spec(k.key, k.name, &[ADMIN.to_string()]);
                p["id"] = json!(k.key);
                p
            })
            .collect()
    }

    #[test]
    fn new_policies_are_off_and_found_again() {
        let p = made();
        assert!(p.iter().all(|x| x["state"] == "disabled"));
        let f = find(&p);
        assert_eq!(f.len(), KINDS.len());
        assert!(f.iter().all(|x| !x.on && x.sound));
        assert!(others_on(&p, &f).is_empty());
        assert_eq!(not_ready(&p, &f, &[json!({ "id": ADMIN })], Scope::Everyone), None);
    }

    #[test]
    fn names_are_plain_and_the_old_ones_still_work() {
        let mut p = made();
        assert!(p.iter().all(|x| !s(x, "displayName").contains("Toolkit")));
        for x in p.iter_mut().take(5) {
            x["displayName"] = json!(format!("{OLD_PREFIX}{}", s(x, "displayName")));
        }
        assert_eq!(find(&p).len(), KINDS.len());
        // A customer's own policy that happens to share a name is left alone.
        let theirs = json!({ "id": "theirs", "displayName": KINDS[0].name, "state": "enabled", "conditions": { "users": { "includeGroups": ["g"] } }, "grantControls": { "builtInControls": ["mfa"] } });
        p.push(theirs);
        let f = find(&p);
        assert_eq!((f.len(), f[0].id.as_str(), others_on(&p, &f).len()), (KINDS.len(), "all", 1));
    }

    #[test]
    fn microsofts_extra_fields_dont_count_as_changes() {
        let mut p = made();
        for x in &mut p {
            let c = &mut x["conditions"];
            c["locations"] = Value::Null;
            c["userRiskLevels"] = json!([]);
            c["insiderRiskLevels"] = Value::Null;
            c["applications"]["excludeApplications"] = json!([]);
            c["users"]["excludeGroups"] = json!(["someone"]);
        }
        assert!(find(&p).iter().all(|x| x.sound));
    }

    #[test]
    fn a_weakened_policy_stops_the_switch() {
        let changes: [(usize, &str, Value); 5] = [
            (0, "/conditions/applications/includeApplications", json!(["Office365"])),
            (0, "/grantControls/builtInControls", json!(["compliantDevice"])),
            (1, "/conditions/users/includeRoles", json!([GLOBAL_ADMIN])),
            (2, "/conditions/clientAppTypes", json!(["other"])),
            (4, "/conditions/authenticationFlows", json!({ "transferMethods": "authenticationTransfer" })),
        ];
        for (i, path, v) in changes {
            let mut p = made();
            *p[i].pointer_mut(path).unwrap() = v;
            assert!(not_ready(&p, &find(&p), &[json!({ "id": ADMIN })], Scope::Everyone).is_some_and(|w| w.contains("Missing")) || i == 4, "{path}");
            // One made by 0.4.16 is known to be the app's, so it's called out.
            p[i]["displayName"] = json!(format!("{OLD_PREFIX}{}", KINDS[i].name));
            assert!(not_ready(&p, &find(&p), &[json!({ "id": ADMIN })], Scope::Everyone).is_some_and(|w| w.contains("changed in Entra")), "{path}");
        }
        let mut p = made();
        p[0]["conditions"]["locations"] = json!({ "includeLocations": ["All"], "excludeLocations": ["AllTrusted"] });
        assert!(find(&p).iter().all(|f| f.key != "all"));
    }

    #[test]
    fn someone_must_always_be_able_to_get_in() {
        let admin = [json!({ "id": ADMIN })];
        let mut p = made();
        p[1]["conditions"]["users"]["excludeUsers"] = json!([]);
        assert!(not_ready(&p, &find(&p), &admin, Scope::Everyone).unwrap().contains("lock everyone out"));
        // A deleted or disabled admin doesn't count.
        assert!(not_ready(&made(), &find(&made()), &[], Scope::Everyone).is_some());
        assert!(emergency(&[ADMIN.into()], &admin));
        assert!(!emergency(&[], &admin));
        assert!(!emergency(&["99999999-2222-3333-4444-555555555555".into()], &admin));
        // Every policy but the optional ones is needed.
        assert!(not_ready(&made()[1..], &find(&made()[1..]), &admin, Scope::Everyone).unwrap().contains("Missing"));
        assert_eq!(not_ready(&made()[..4], &find(&made()[..4]), &admin, Scope::Everyone), None);
    }

    #[test]
    fn other_policies_that_are_on_are_listed() {
        let mut p = made();
        p[0]["state"] = json!("enabled");
        p.push(json!({ "id": "x", "displayName": "Trusted devices", "state": "enabled" }));
        p.push(json!({ "id": "y", "displayName": "Trial", "state": "enabledForReportingButNotEnforced" }));
        assert_eq!(others_on(&p, &find(&p)), ["Trusted devices"]);
    }

    /// A pretend tenant that enforces Microsoft's rule: security defaults and policies that
    /// are on can't exist together. `faults` are (what to refuse, how many times).
    #[derive(Default)]
    struct Fake {
        policies: Vec<Value>,
        defaults: bool,
        faults: Vec<(String, usize)>,
        log: Vec<String>,
    }

    impl Fake {
        fn answer(&mut self, method: &str, path: &str, body: &Value) -> (u16, Value) {
            let refuse = |m: &str| (400, json!({ "error": { "message": m } }));
            if method == "GET" {
                return (200, if path.starts_with(DEFAULTS) { json!({ "isEnabled": self.defaults }) } else if path.starts_with(POLICIES) { json!({ "value": self.policies }) } else { json!({ "value": [{ "id": ADMIN, "userPrincipalName": "a@contoso.com", "accountEnabled": true }] }) });
            }
            let id = path.rsplit('/').next().unwrap_or("").to_string();
            let what = if path == DEFAULTS { format!("defaults {}", body["isEnabled"]) } else { format!("{id} {}", s(body, "state")) };
            if let Some(f) = self.faults.iter_mut().find(|f| f.0 == what && f.1 > 0) {
                f.1 -= 1;
                return refuse("Broken for the test");
            }
            if path == DEFAULTS {
                if body["isEnabled"] == true && self.policies.iter().any(|p| p["state"] == "enabled") {
                    return refuse("Conditional Access policies are enabled");
                }
                self.defaults = body["isEnabled"] == true;
            } else {
                if body["state"] == "enabled" && self.defaults {
                    return refuse("Security Defaults is enabled in the tenant");
                }
                let Some(p) = self.policies.iter_mut().find(|p| s(p, "id") == id) else { return (404, json!({})) };
                p["state"] = body["state"].clone();
            }
            self.log.push(what);
            (204, Value::Null)
        }
        fn on(&self) -> usize {
            self.policies.iter().filter(|p| p["state"] == "enabled").count()
        }
    }

    type Shared = std::sync::Arc<std::sync::Mutex<Fake>>;

    async fn tenant(fake: Fake) -> (AppState, Shared) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let shared: Shared = std::sync::Arc::new(std::sync::Mutex::new(fake));
        let server = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        graph::TEST_BASE.with(|b| *b.borrow_mut() = format!("http://{}", server.local_addr().unwrap()));
        let mine = shared.clone();
        tokio::spawn(async move {
            while let Ok((mut c, _)) = server.accept().await {
                let (mut got, mut buf) = (Vec::new(), [0u8; 4096]);
                let (head, body) = loop {
                    let n = c.read(&mut buf).await.unwrap_or(0);
                    got.extend_from_slice(&buf[..n]);
                    let text = String::from_utf8_lossy(&got).to_string();
                    let Some((h, b)) = text.split_once("\r\n\r\n") else { if n == 0 { break (text, String::new()) } else { continue } };
                    let len = h.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:").and_then(|v| v.trim().parse::<usize>().ok())).unwrap_or(0);
                    if b.len() >= len || n == 0 {
                        break (h.to_string(), b.to_string());
                    }
                };
                let mut first = head.split(' ');
                let (method, path) = (first.next().unwrap_or(""), first.next().unwrap_or(""));
                let (code, out) = mine.lock().unwrap().answer(method, path, &serde_json::from_str(&body).unwrap_or(Value::Null));
                let out = if code == 204 { String::new() } else { out.to_string() };
                let _ = c.write_all(format!("HTTP/1.1 {code} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{out}", out.len()).as_bytes()).await;
            }
        });
        let tokens = crate::auth::Tokens { access_token: "x".into(), refresh_token: None, expires_at: std::time::Instant::now() + Duration::from_secs(3600) };
        let cfg = crate::auth::AuthConfig { tenant: String::new(), client_id: String::new(), scopes: String::new() };
        let session = crate::state::Session { cfg, tokens, info: SessionInfo::default(), remember: false, exo: None, spo: None, mde: None, arm: None };
        let st = AppState { session: tokio::sync::Mutex::new(Some(session)), http: reqwest::Client::builder().no_proxy().build().unwrap(), quiet: true, ..Default::default() };
        (st, shared)
    }

    fn fake(faults: &[(&str, usize)]) -> Fake {
        Fake { policies: made(), defaults: true, faults: faults.iter().map(|f| (f.0.to_string(), f.1)).collect(), log: vec![] }
    }

    #[tokio::test]
    async fn the_switch_works_and_can_be_undone() {
        let (st, t) = tenant(fake(&[])).await;
        switch_over(&st, Scope::Everyone).await.unwrap();
        {
            let t = t.lock().unwrap();
            assert_eq!((t.defaults, t.on()), (false, KINDS.len()));
            // The gap is as short as it can be, and MFA for everyone comes first.
            assert_eq!(t.log[..2], ["defaults false".to_string(), "all enabled".to_string()]);
        }
        assert_eq!(switch_over(&st, Scope::Everyone).await.unwrap(), "Already done.");
        undo(&st).await.unwrap();
        let t = t.lock().unwrap();
        assert_eq!((t.defaults, t.on()), (true, 0));
    }

    #[tokio::test]
    async fn a_slow_answer_is_tried_again() {
        let (st, t) = tenant(fake(&[("all enabled", 3), ("legacy enabled", 1)])).await;
        switch_over(&st, Scope::Everyone).await.unwrap();
        assert_eq!(t.lock().unwrap().on(), KINDS.len());
    }

    #[tokio::test]
    async fn a_failed_switch_is_put_back() {
        for broken in ["defaults false", "all enabled", "azure enabled", "supplier enabled"] {
            let (st, t) = tenant(fake(&[(broken, 99)])).await;
            let e = switch_over(&st, Scope::Everyone).await.unwrap_err();
            assert!(e.contains("Everything was put back"), "{broken}: {e}");
            let t = t.lock().unwrap();
            assert_eq!((t.defaults, t.on()), (true, 0), "{broken}");
        }
    }

    #[tokio::test]
    async fn being_left_unprotected_is_said_plainly() {
        let (st, t) = tenant(fake(&[("azure enabled", 99), ("defaults true", 99)])).await;
        assert!(switch_over(&st, Scope::Everyone).await.unwrap_err().contains("COULDN'T BE TURNED BACK ON"));
        assert!(!t.lock().unwrap().defaults);
    }

    #[tokio::test]
    async fn a_failed_undo_keeps_the_policies_on() {
        let (st, t) = tenant(fake(&[("defaults true", 99)])).await;
        switch_over(&st, Scope::Everyone).await.unwrap();
        assert!(undo(&st).await.unwrap_err().contains("turned back on"));
        assert_eq!(t.lock().unwrap().on(), KINDS.len());
        // Someone else's policy: nothing is touched.
        t.lock().unwrap().policies.push(json!({ "id": "x", "displayName": "Trusted devices", "state": "enabled" }));
        assert!(undo(&st).await.unwrap_err().contains("Trusted devices"));
        assert_eq!(t.lock().unwrap().on(), KINDS.len() + 1);
    }

    /// How many policies are on, and whether security defaults are.
    fn state(t: &Shared) -> (usize, bool) {
        let t = t.lock().unwrap();
        (t.on(), t.defaults)
    }

    #[tokio::test]
    async fn admins_only_never_replaces_security_defaults() {
        // Refused while security defaults are on, for creating and for turning on.
        let (st, t) = tenant(fake(&[])).await;
        assert_eq!(switch_over(&st, Scope::Admins).await.unwrap_err(), NOT_WITH_DEFAULTS);
        assert!(t.lock().unwrap().log.is_empty());

        // With nothing in place: everything but the staff policy goes on, and off again.
        let mut f = fake(&[]);
        f.defaults = false;
        f.policies.remove(0);
        let (st, t) = tenant(f).await;
        assert!(switch_over(&st, Scope::Everyone).await.unwrap_err().contains("Missing"));
        switch_over(&st, Scope::Admins).await.unwrap();
        assert_eq!(state(&t), (KINDS.len() - 1, false));
        turn_off(&st).await.unwrap();
        {
            let t = t.lock().unwrap();
            assert_eq!((t.on(), t.defaults), (1, false));
            assert!(t.policies.iter().any(|p| p["id"] == SUPPLIER && p["state"] == "enabled"));
        }

        // Staff added later.
        t.lock().unwrap().policies.push(made().remove(0));
        switch_over(&st, Scope::Everyone).await.unwrap();
        assert_eq!(t.lock().unwrap().on(), KINDS.len());
        assert!(turn_off(&st).await.is_err());
        assert_eq!(t.lock().unwrap().on(), KINDS.len());
    }

    #[tokio::test]
    async fn a_staff_policy_that_exists_stays_off_with_admins_only() {
        let mut f = fake(&[("azure enabled", 99)]);
        f.defaults = false;
        let (st, t) = tenant(f).await;
        assert!(switch_over(&st, Scope::Admins).await.unwrap_err().contains("turned off again"));
        assert_eq!(state(&t), (0, false));
        t.lock().unwrap().faults.clear();
        switch_over(&st, Scope::Admins).await.unwrap();
        assert_eq!(t.lock().unwrap().policies[0]["state"], "disabled");
    }

    #[tokio::test]
    async fn nothing_changes_when_its_not_ready() {
        let mut f = fake(&[]);
        f.policies[0]["conditions"]["users"]["excludeUsers"] = json!([]);
        let (st, t) = tenant(f).await;
        assert!(switch_over(&st, Scope::Everyone).await.unwrap_err().contains("Nothing was changed"));
        assert!(t.lock().unwrap().log.is_empty());
    }
}
