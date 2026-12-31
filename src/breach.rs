//! Supplier breach check: the incident's published details and every decision the report
//! makes. Nothing here talks to a tenant (see `breach_collect`), so all of it is tested with
//! made-up data. The report never says a tenant is clean: a check that failed or was cut off
//! always shows as such.

use crate::commands::s;
use chrono::{DateTime, Duration as CDuration, Utc};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};

// ------------------------------------------------------------------ the incident

/// A supplier incident. For another one, add a second block and point `INCIDENT` at it.
pub(crate) struct Incident {
    pub supplier: &'static str,
    pub short: &'static str,
    /// The supplier's own tenant.
    pub tenant_id: &'static str,
    /// Not proof of misuse on their own: the supplier's normal automation uses them too.
    pub app_ids: &'static [&'static str],
    /// A user agent holding all of these is the attacker's.
    pub bad_agent: &'static [&'static str],
    /// The supplier's normal automation starts with this.
    pub automation_agent: &'static str,
    pub automation_label: &'static str,
    /// Where the successful sign-ins came from. The supplier's automation uses it too.
    pub shared_range: &'static str,
    pub failed_ips: &'static [&'static str],
    /// Sign-ins and audit events are read from here, Azure activity from `azure_start`.
    pub start: &'static str,
    pub azure_start: &'static str,
    /// When sign-in logs start expiring on Entra ID Free.
    pub free_expiry: &'static str,
    /// Local time for the report.
    pub zone: &'static str,
    pub zone_hours: i64,
    pub source: &'static str,
}

pub(crate) const INCIDENT: Incident = Incident {
    supplier: "Synnex Australia",
    short: "Synnex",
    tenant_id: "28e03550-b9f0-4a7d-9d97-2ff4febb2f61",
    app_ids: &["897beb0f-6dd1-4d1c-94c9-7aee9e4d2b18", "0643cdef-2225-439b-a96c-93cb955d550b"],
    bad_agent: &["Windows NT 10.0; Win64; x64", "Chrome/124.0"],
    automation_agent: "Apache-HttpClient",
    automation_label: "Likely Synnex automation",
    shared_range: "52.147.33.",
    failed_ips: &[
        "160.20.47.54", "160.20.47.94", "160.20.47.154", "160.20.47.226", "222.167.73.185", "222.167.73.219", "61.15.37.116", "61.15.44.18",
        "61.15.51.24", "43.246.128.114", "43.246.128.125", "43.246.128.187", "101.0.21.56", "103.246.253.9", "131.143.162.132", "23.159.116.229",
    ],
    start: "2026-12-27T00:00:00Z",
    azure_start: "2026-12-27T05:45:00Z",
    free_expiry: "2027-01-03T05:45:00Z",
    zone: "AEDT",
    zone_hours: 11,
    source: "https://support.huntress.io/hc/en-us/articles/59012511408787-2026-December-Synnex-Vulnerability",
};

/// Azure Key Vault's own app ID, as it appears as a sign-in's resource.
const KEY_VAULT: &str = "cfa8b339-82a2-471a-a3c9-0fc0be7a4093";

pub(crate) fn time(v: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(v).ok().map(|d| d.with_timezone(&Utc))
}

fn since(v: &str, start: &str) -> bool {
    matches!((time(v), time(start)), (Some(a), Some(b)) if a >= b)
}

/// "28 Dec 2026 17:05" in the incident's local time.
pub(crate) fn local(v: &str, inc: &Incident) -> String {
    time(v).map(|t| (t + CDuration::hours(inc.zone_hours)).format("%-d %b %Y %H:%M:%S").to_string()).unwrap_or_default()
}

pub(crate) fn utc(v: &str) -> String {
    time(v).map(|t| t.format("%Y-%m-%d %H:%M:%S").to_string()).unwrap_or_default()
}

fn deadline(inc: &Incident) -> String {
    let t = time(inc.free_expiry).map(|t| t + CDuration::hours(inc.zone_hours));
    format!("{} {} ({} UTC)", t.map(|t| t.format("%-d %b %Y %-I:%M %P").to_string()).unwrap_or_default(), inc.zone, utc(inc.free_expiry))
}

// ------------------------------------------------------------------ checks

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Status {
    Checked,
    Partly,
    Couldnt,
}

impl Status {
    pub(crate) fn text(self) -> &'static str {
        match self {
            Status::Checked => "Checked",
            Status::Partly => "Partly checked",
            Status::Couldnt => "Couldn't check",
        }
    }
}

/// What a check is about. Each step of the result depends on some of these.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Area {
    Licence,
    Access,
    Policies,
    SignIns,
    Audit,
    Admins,
    Apps,
    Mfa,
    AzureList,
    AzureRoles,
    AzureActivity,
    KeyVault,
    AzureResources,
}

#[derive(Clone, Debug)]
pub(crate) struct Check {
    pub area: Area,
    pub name: String,
    pub status: Status,
    pub reason: String,
    pub records: usize,
    pub oldest: String,
    pub newest: String,
    /// How to check by hand when the app couldn't.
    pub manual: String,
}

impl Check {
    fn json(&self) -> Value {
        json!({ "name": self.name, "status": self.status.text(), "reason": self.reason, "records": self.records,
            "oldest": utc(&self.oldest), "newest": utc(&self.newest), "manual": if self.status == Status::Checked { "" } else { &self.manual } })
    }
}

/// The status of everything checked in an area: only "Checked" when all of it was.
/// An area with nothing recorded wasn't checked.
pub(crate) fn area_status(checks: &[Check], area: Area) -> Status {
    let list: Vec<Status> = checks.iter().filter(|c| c.area == area).map(|c| c.status).collect();
    if list.is_empty() || list.iter().all(|x| *x == Status::Couldnt) {
        Status::Couldnt
    } else if list.iter().all(|x| *x == Status::Checked) {
        Status::Checked
    } else {
        Status::Partly
    }
}

/// How much of the period a log can still hold. `days` is how long the tenant keeps it.
/// `None` = all of it.
pub(crate) fn expired(start: &str, days: i64, now: DateTime<Utc>) -> Option<String> {
    let kept = now - CDuration::days(days);
    let start = time(start)?;
    (kept > start).then(|| format!("Microsoft keeps this log for {days} days, so records before {} UTC have expired.", kept.format("%Y-%m-%d %H:%M")))
}

// ------------------------------------------------------------------ licence

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Tier {
    Free,
    P1,
    P2,
    Unknown,
}

impl Tier {
    pub(crate) fn text(self) -> &'static str {
        match self {
            Tier::Free => "Entra ID Free",
            Tier::P1 => "Entra ID P1",
            Tier::P2 => "Entra ID P2",
            Tier::Unknown => "Couldn't check",
        }
    }
    pub(crate) fn premium(self) -> bool {
        matches!(self, Tier::P1 | Tier::P2)
    }
    /// Days the sign-in and audit logs are kept. The shorter time when it isn't known.
    pub(crate) fn days(self) -> i64 {
        if self.premium() { 30 } else { 7 }
    }
}

/// The Entra ID edition, from the service plans in `/subscribedSkus`.
pub(crate) fn tier(skus: &[Value]) -> Tier {
    let mut best = Tier::Free;
    for k in skus {
        // Expired and suspended products don't give the features.
        if !matches!(s(k, "capabilityStatus").as_str(), "Enabled" | "Warning") {
            continue;
        }
        for p in k["servicePlans"].as_array().into_iter().flatten().filter(|p| s(p, "provisioningStatus") != "Disabled") {
            match (s(p, "servicePlanId").to_lowercase().as_str(), s(p, "servicePlanName").as_str()) {
                ("eec0eb4f-6444-4f95-aba0-50c24d67f998", _) | (_, "AAD_PREMIUM_P2") => return Tier::P2,
                ("41781fb2-bc02-4b7c-bd55-b576c07bb09d", _) | (_, "AAD_PREMIUM") => best = Tier::P1,
                _ => {}
            }
        }
    }
    best
}

// ------------------------------------------------------------------ is the supplier blocked?

#[derive(Clone, Default, Debug, PartialEq)]
pub(crate) struct Block {
    /// The policy that blocks the supplier.
    pub policy: Option<String>,
    /// It covers every service provider, so your own partner access too.
    pub everyone: bool,
    /// Accounts or groups are excluded. Partner accounts aren't in the tenant's directory, so
    /// this doesn't let them through, but it's worth a look.
    pub excludes_people: bool,
    /// Policies aimed at service providers that don't count, and why.
    pub near: Vec<(String, Vec<String>)>,
    /// The first of those that would block just the supplier if it were on, for all resources.
    pub fix: Option<(String, String)>,
}

/// The change that turns a policy that's nearly a block into one.
pub(crate) fn block_fix() -> Value {
    json!({ "state": "enabled", "conditions": { "applications": { "includeApplications": ["All"], "excludeApplications": [] } } })
}

/// Whether `block_fix` would make this policy block the supplier and nobody else.
fn fixable(p: &Value, inc: &Incident) -> bool {
    let users = &p["conditions"]["users"];
    let members = list(&users["includeGuestsOrExternalUsers"]["externalTenants"]["members"]);
    let others = ["includeUsers", "includeGroups", "includeRoles"].iter().any(|k| list(&users[*k]).iter().any(|x| x != "None"));
    let mut fixed = p.clone();
    fixed["state"] = json!("enabled");
    fixed["conditions"]["applications"]["includeApplications"] = json!(["All"]);
    fixed["conditions"]["applications"]["excludeApplications"] = json!([]);
    !others && members.len() == 1 && list(&p["grantControls"]["builtInControls"]) == ["block"] && block_gaps(&fixed, inc).is_empty()
}

/// A new policy that blocks the supplier's accounts from everything, and nobody else.
pub(crate) fn block_policy(inc: &Incident) -> Value {
    json!({
        "displayName": format!("Block {}", inc.supplier),
        "state": "enabled",
        "conditions": {
            "clientAppTypes": ["all"],
            "applications": { "includeApplications": ["All"] },
            "users": { "includeGuestsOrExternalUsers": {
                "guestOrExternalUserTypes": "serviceProvider",
                "externalTenants": { "@odata.type": "#microsoft.graph.conditionalAccessEnumeratedExternalTenants", "membershipKind": "enumerated", "members": [inc.tenant_id] },
            } },
        },
        "grantControls": { "operator": "OR", "builtInControls": ["block"] },
    })
}

pub(crate) fn list(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect()
}

fn covers_provider(v: &Value) -> bool {
    s(v, "guestOrExternalUserTypes").split(',').any(|t| t.trim().eq_ignore_ascii_case("serviceProvider"))
}

/// Which tenants a guest or external user condition covers.
#[derive(PartialEq)]
enum Tenants {
    All,
    Listed(bool),
    Unclear,
}

fn tenants_of(v: &Value, tenant: &str) -> Tenants {
    let t = &v["externalTenants"];
    let kind = s(t, "membershipKind").to_lowercase();
    let odata = s(t, "@odata.type").to_lowercase();
    if kind == "all" || odata.contains("allexternaltenants") {
        Tenants::All
    } else if kind == "enumerated" || odata.contains("enumeratedexternaltenants") || t["members"].is_array() {
        Tenants::Listed(list(&t["members"]).iter().any(|m| m.eq_ignore_ascii_case(tenant)))
    } else {
        Tenants::Unclear
    }
}

pub(crate) fn is_set(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Array(a) => !a.is_empty(),
        Value::String(t) => !t.is_empty() && t != "none",
        Value::Object(o) => o.iter().any(|(k, x)| !k.starts_with("@odata") && is_set(x)),
        Value::Bool(b) => *b,
        Value::Number(_) => true,
    }
}

/// Why a policy aimed at service providers doesn't block the supplier. Empty = it does.
fn block_gaps(p: &Value, inc: &Incident) -> Vec<String> {
    let c = &p["conditions"];
    let (users, apps) = (&c["users"], &c["applications"]);
    let mut out: Vec<String> = Vec::new();
    match s(p, "state").as_str() {
        "enabled" => {}
        "enabledForReportingButNotEnforced" => out.push("It's report-only, so it doesn't block anything".into()),
        _ => out.push("It's turned off".into()),
    }
    match tenants_of(&users["includeGuestsOrExternalUsers"], inc.tenant_id) {
        Tenants::All | Tenants::Listed(true) => {}
        Tenants::Listed(false) => out.push(format!("It's for other tenants, not {}", inc.supplier)),
        Tenants::Unclear => out.push("Which tenants it covers couldn't be read".into()),
    }
    if !list(&p["grantControls"]["builtInControls"]).iter().any(|g| g == "block") {
        out.push("It doesn't block access".into());
    }
    if !list(&apps["includeApplications"]).iter().any(|a| a == "All") {
        out.push("It doesn't cover all resources".into());
    }
    if is_set(&apps["excludeApplications"]) || is_set(&apps["applicationFilter"]) {
        out.push("Some resources are excluded".into());
    }
    let ex = &users["excludeGuestsOrExternalUsers"];
    if covers_provider(ex) && tenants_of(ex, inc.tenant_id) != Tenants::Listed(false) {
        out.push(format!("{} is excluded from it", inc.supplier));
    }
    if list(&users["excludeUsers"]).iter().any(|u| u.eq_ignore_ascii_case("GuestsOrExternalUsers")) {
        out.push("Guests and external users are excluded from it".into());
    }
    if is_set(&users["excludeRoles"]) {
        out.push("Some admin roles are excluded, which can include the roles a partner holds".into());
    }
    let client = list(&c["clientAppTypes"]);
    if !client.is_empty() && !client.iter().any(|x| x == "all") {
        out.push("It only covers some client apps".into());
    }
    for (key, all, words) in [("locations", "All", "locations"), ("platforms", "all", "device platforms")] {
        let (inc_key, exc_key) = if key == "locations" { ("includeLocations", "excludeLocations") } else { ("includePlatforms", "excludePlatforms") };
        let v = &c[key];
        if is_set(v) && (!list(&v[inc_key]).iter().any(|x| x.eq_ignore_ascii_case(all)) || is_set(&v[exc_key])) {
            out.push(format!("It only covers some {words}"));
        }
    }
    // Anything else set narrows the policy, including conditions Microsoft adds later.
    for (k, v) in c.as_object().into_iter().flatten() {
        if !["users", "applications", "clientAppTypes", "locations", "platforms"].contains(&k.as_str()) && !k.starts_with('@') && is_set(v) {
            out.push(format!("It has another condition that narrows it ({k})"));
        }
    }
    out
}

pub(crate) fn find_block(policies: &[Value], inc: &Incident) -> Block {
    let mut out = Block::default();
    for p in policies {
        let users = &p["conditions"]["users"];
        let who = &users["includeGuestsOrExternalUsers"];
        if !covers_provider(who) {
            continue;
        }
        let gaps = block_gaps(p, inc);
        let name = s(p, "displayName");
        if !gaps.is_empty() {
            if out.fix.is_none() && fixable(p, inc) {
                out.fix = Some((s(p, "id"), name.clone()));
            }
            out.near.push((name, gaps));
            continue;
        }
        let everyone = tenants_of(who, inc.tenant_id) == Tenants::All;
        // A policy for just the supplier is the better one to name.
        if out.policy.is_none() || (out.everyone && !everyone) {
            out.policy = Some(name);
            out.excludes_people = is_set(&users["excludeUsers"]) || is_set(&users["excludeGroups"]);
        }
        out.everyone |= everyone;
    }
    out
}

// ------------------------------------------------------------------ sign-ins

pub(crate) const SUSPICIOUS: &str = "Suspicious";
pub(crate) const REVIEW: &str = "Review";
pub(crate) const FAILED: &str = "Failed attempt";

pub(crate) fn failed_ip(ip: &str, inc: &Incident) -> bool {
    inc.failed_ips.contains(&ip.trim())
}

/// Microsoft masks the last part of some addresses ("160.20.47.x" or "160.20.47.0").
fn maybe_failed_ip(ip: &str, inc: &Incident) -> bool {
    failed_ip(ip, inc)
        || ip.trim().rsplit_once('.').is_some_and(|(net, last)| matches!(last, "x" | "xxx" | "0" | "*") && inc.failed_ips.iter().any(|f| f.rsplit_once('.').is_some_and(|(n, _)| n == net)))
}

fn known_app(id: &str, inc: &Incident) -> bool {
    inc.app_ids.iter().any(|a| a.eq_ignore_ascii_case(id))
}

/// Whether a sign-in belongs in the report: from the supplier's tenant, with one of its apps,
/// or from an address used in the failed attempts.
pub(crate) fn signin_matches(v: &Value, inc: &Incident) -> bool {
    s(v, "homeTenantId").eq_ignore_ascii_case(inc.tenant_id) || known_app(&s(v, "appId"), inc) || maybe_failed_ip(&s(v, "ipAddress"), inc)
}

pub(crate) fn is_key_vault(v: &Value) -> bool {
    s(v, "resourceId").eq_ignore_ascii_case(KEY_VAULT) || s(v, "resourceDisplayName").to_lowercase().contains("key vault")
}

/// A sign-in's label, and why.
pub(crate) fn label_signin(v: &Value, inc: &Incident) -> (&'static str, String) {
    let code = v["status"]["errorCode"].as_i64();
    if let Some(c) = code.filter(|c| *c != 0) {
        return (FAILED, format!("Error {c}. A failed attempt on its own doesn't mean anyone got in."));
    }
    let home = s(v, "homeTenantId").eq_ignore_ascii_case(inc.tenant_id);
    let app = known_app(&s(v, "appId"), inc);
    // Service principal sign-ins carry no home tenant, so the app stands in for it.
    let theirs = home || (app && s(v, "homeTenantId").is_empty());
    let agent = s(v, "userAgent");
    let vault = is_key_vault(v);
    let attacker_agent = inc.bad_agent.iter().all(|a| agent.contains(a));
    let whose = if home { format!("from {}'s tenant", inc.supplier) } else { format!("by {}'s app", inc.supplier) };
    if theirs && (vault || attacker_agent) {
        let why = match (vault, attacker_agent) {
            (true, true) => "It asked for Key Vault, with the attacker's browser user agent",
            (true, false) => "It asked for Key Vault, which the normal automation never does",
            _ => "It has the attacker's browser user agent",
        };
        return (SUSPICIOUS, format!("Successful sign-in {whose}. {why}."));
    }
    if theirs && failed_ip(&s(v, "ipAddress"), inc) {
        return (SUSPICIOUS, format!("Successful sign-in {whose}, from an address used in the attack."));
    }
    if code.is_none() {
        return (REVIEW, "The log doesn't say whether this worked.".into());
    }
    if theirs && agent.starts_with(inc.automation_agent) {
        return (inc.automation_label, format!("{} is what {}'s normal automation uses.", inc.automation_agent, inc.short));
    }
    if theirs {
        let range = if s(v, "ipAddress").starts_with(inc.shared_range) { format!(" The {}x range was used in the attack and by the normal automation, so it doesn't settle it.", inc.shared_range) } else { String::new() };
        return (REVIEW, format!("Successful sign-in {whose} that isn't its normal automation.{range}"));
    }
    if app {
        return (REVIEW, format!("Successful sign-in with {}'s app, by an account from another tenant.", inc.short));
    }
    (REVIEW, "Successful sign-in from an address used in the attack, by an account that isn't the supplier's.".into())
}

pub(crate) fn signin_row(v: &Value, kind: &str, inc: &Incident) -> Value {
    let (label, why) = label_signin(v, inc);
    let at = s(v, "createdDateTime");
    let code = v["status"]["errorCode"].as_i64();
    let loc = &v["location"];
    let place = [s(loc, "city"), s(loc, "state"), s(loc, "countryOrRegion")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ");
    let user = [s(v, "userPrincipalName"), s(v, "userDisplayName"), s(v, "servicePrincipalName")].into_iter().find(|x| !x.is_empty()).unwrap_or_default();
    let reason = s(&v["status"], "failureReason");
    json!({
        "id": s(v, "id"), "at": at, "local": local(&at, inc), "utc": utc(&at), "kind": kind,
        "user": user, "userId": s(v, "userId"), "app": s(v, "appDisplayName"), "appId": s(v, "appId"),
        "resource": s(v, "resourceDisplayName"), "ip": s(v, "ipAddress"), "location": place, "agent": s(v, "userAgent"),
        "result": match code { Some(0) => "Success", Some(_) => "Failed", None => "Unknown" }, "code": code,
        "error": if code == Some(0) || reason == "Other." { String::new() } else { reason },
        "vault": is_key_vault(v), "home": s(v, "homeTenantId").eq_ignore_ascii_case(inc.tenant_id),
        "label": label, "why": why,
    })
}

// ------------------------------------------------------------------ audit log

/// The parts of an audit event the report needs.
#[derive(Clone, Default, Debug)]
pub(crate) struct Event {
    pub at: String,
    pub activity: String,
    pub category: String,
    pub service: String,
    pub by: String,
    pub by_id: String,
    pub by_name: String,
    pub by_home: String,
    pub by_app: String,
    pub ip: String,
    pub target: String,
    pub target_ids: Vec<String>,
    /// The first group among the targets.
    pub target_group: String,
    pub result: String,
    /// The change touched MFA methods, or made a group able to hold roles.
    pub mfa: bool,
    pub role_group: bool,
}

pub(crate) fn event(v: &Value) -> Event {
    let (u, a) = (&v["initiatedBy"]["user"], &v["initiatedBy"]["app"]);
    let first = |list: [String; 3]| list.into_iter().find(|x| !x.is_empty()).unwrap_or_default();
    let targets = v["targetResources"].as_array().cloned().unwrap_or_default();
    let changed: Vec<(String, String)> = targets
        .iter()
        .flat_map(|t| t["modifiedProperties"].as_array().cloned().unwrap_or_default())
        .map(|m| (s(&m, "displayName").to_lowercase(), s(&m, "newValue").to_lowercase()))
        .collect();
    let result = s(v, "result");
    Event {
        at: s(v, "activityDateTime"),
        activity: s(v, "activityDisplayName"),
        category: s(v, "category"),
        service: s(v, "loggedByService"),
        by: first([s(u, "userPrincipalName"), s(u, "displayName"), s(a, "displayName")]),
        by_id: first([s(u, "id"), s(a, "servicePrincipalId"), String::new()]),
        by_name: s(u, "displayName"),
        by_home: s(u, "homeTenantId"),
        by_app: s(a, "appId"),
        ip: s(u, "ipAddress"),
        target: targets.iter().map(|t| first([s(t, "userPrincipalName"), s(t, "displayName"), s(t, "id")])).filter(|x| !x.is_empty()).collect::<Vec<_>>().join("; "),
        target_ids: targets.iter().map(|t| s(t, "id")).collect(),
        target_group: targets.iter().find(|t| s(t, "type") == "Group").map(|t| s(t, "id").to_lowercase()).unwrap_or_default(),
        result: if result == "success" { "Success".into() } else if result.is_empty() { "Unknown".into() } else { format!("{}{}", result[..1].to_uppercase(), &result[1..]) },
        mfa: changed.iter().any(|(k, _)| k.contains("strongauthentication")),
        role_group: changed.iter().any(|(k, n)| k.contains("isassignabletorole") && n.contains("true")),
    }
}

pub(crate) const USERS: &str = "Users";
pub(crate) const ROLES: &str = "Roles";
pub(crate) const CREDENTIALS: &str = "Passwords and MFA";
pub(crate) const APPS: &str = "Apps and secrets";
pub(crate) const POLICIES: &str = "Policies, partners and domains";

/// What kind of change an audit event is, or None if the report doesn't list it.
/// `role_groups` are the groups that can hold admin roles: joining one gives the role.
pub(crate) fn change_kind(e: &Event, role_groups: &HashSet<String>) -> Option<&'static str> {
    // Microsoft uses different dashes in some names.
    let a = e.activity.to_lowercase().replace(['\u{2013}', '\u{2014}'], "-");
    let has = |list: &[&str]| list.iter().any(|x| a.contains(x));
    let starts = |list: &[&str]| list.iter().any(|x| a.starts_with(x));
    let on_role_group = e.role_group || (a.contains("group") && e.target_ids.iter().any(|t| role_groups.contains(t)));
    if e.category.eq_ignore_ascii_case("RoleManagement") || on_role_group || has(&["member to role", "member from role", "member in role", "role assignment to", "role definition", "elevated their access", "pim "])
        && !a.contains("app role") {
        Some(ROLES)
    } else if e.mfa || e.service.eq_ignore_ascii_case("Authentication Methods") || has(&["password", "security info", "temporary access pass", "strong authentication", "authentication method", "passkey", "fido"])
        && !has(&["password policy", "service principal", "application -"]) {
        Some(CREDENTIALS)
    } else if starts(&["add user", "create user", "delete user", "hard delete user", "restore user", "undo delete user", "invite external user", "redeem external user", "bulk create", "bulk invite", "bulk delete", "bulk restore"]) {
        Some(USERS)
    } else if has(&["conditional access", "security default", "cross-tenant", "cross tenant", "partner", "domain", "federation", "authorization policy", "named location", "password policy", "delegated admin"])
        || e.category.eq_ignore_ascii_case("Policy") {
        Some(POLICIES)
    } else if has(&["application", "service principal", "consent", "delegated permission grant", "oauth2permissiongrant", "credential"]) && !has(&["app role assignment grant to user", "app role assignment to group"]) {
        Some(APPS)
    } else {
        None
    }
}

/// Whether an audit event was made by the supplier. `ids` are the accounts seen in its sign-ins.
pub(crate) fn by_supplier(e: &Event, ids: &HashSet<String>, inc: &Incident) -> bool {
    e.by_home.eq_ignore_ascii_case(inc.tenant_id)
        || known_app(&e.by_app, inc)
        || ids.contains(&e.by_id)
        || ids.contains(&e.by)
        || [&e.by_name, &e.by].iter().any(|n| n.to_lowercase().starts_with(&inc.supplier.to_lowercase()))
}

pub(crate) fn change_row(e: &Event, ids: &HashSet<String>, role_groups: &HashSet<String>, inc: &Incident) -> Option<Value> {
    let theirs = by_supplier(e, ids, inc);
    let attacker = failed_ip(&e.ip, inc);
    let kind = change_kind(e, role_groups).or((theirs || attacker).then_some("Other"))?;
    let (label, why) = if theirs {
        (SUSPICIOUS, format!("Made by a {} account or app.", inc.short))
    } else if attacker {
        (SUSPICIOUS, "Made from an address used in the attack.".to_string())
    } else {
        (REVIEW, "Check that someone you know made this change.".to_string())
    };
    Some(json!({ "at": e.at, "local": local(&e.at, inc), "utc": utc(&e.at), "kind": kind, "activity": e.activity, "by": e.by, "ip": e.ip,
        "target": e.target, "result": e.result, "label": label, "why": why }))
}

// ------------------------------------------------------------------ Azure

/// Azure operations the report lists, in words.
pub(crate) fn azure_operation(op: &str) -> Option<&'static str> {
    let o = op.to_lowercase();
    let is = |p: &str| o == p;
    Some(if is("microsoft.authorization/roleassignments/write") {
        "Role assigned"
    } else if is("microsoft.authorization/roleassignments/delete") {
        "Role removed"
    } else if is("microsoft.authorization/elevateaccess/action") {
        "Global Administrator took access to all of Azure"
    } else if o.starts_with("microsoft.managedservices/") && o.ends_with("/write") {
        "Azure Lighthouse access given"
    } else if o.ends_with("/register/action") {
        "Resource provider registered"
    } else if o.starts_with("microsoft.compute/virtualmachine") && o.contains("runcommand") {
        "Run Command on a VM"
    } else if o.starts_with("microsoft.compute/virtualmachine") && o.contains("/extensions/") && o.ends_with("/write") {
        "VM extension added or changed"
    } else if is("microsoft.compute/virtualmachines/write") || is("microsoft.compute/virtualmachinescalesets/write") {
        "VM created or changed"
    } else if o.starts_with("microsoft.storage/storageaccounts/") && (o.contains("listkeys") || o.contains("sas/action") || o.contains("regeneratekey")) {
        "Storage account keys read or changed"
    } else if o.starts_with("microsoft.keyvault/") && (o.ends_with("/write") || o.ends_with("/action") || o.ends_with("/delete")) {
        "Key Vault or its access changed"
    } else if o.starts_with("microsoft.resources/deployments/") && o.ends_with("/write") {
        "Deployment"
    } else if o.starts_with("microsoft.automation/") && (o.ends_with("/write") || o.ends_with("/action")) {
        "Automation account or runbook"
    } else {
        return None;
    })
}

/// Whether an activity log event was made by the supplier.
pub(crate) fn azure_by_supplier(e: &Value, ids: &HashSet<String>, inc: &Incident) -> bool {
    let claims = e["claims"].to_string().to_lowercase();
    e["supplier"] == true
        || claims.contains(inc.tenant_id)
        || inc.app_ids.iter().any(|a| claims.contains(a))
        || claims.contains(&inc.supplier.to_lowercase())
        || ids.contains(&s(e, "caller"))
        || e["claims"].as_object().into_iter().flatten().any(|(k, v)| k.ends_with("objectidentifier") && v.as_str().is_some_and(|x| ids.contains(x)))
}

/// Activity log rows. Azure logs each operation several times (started, accepted, succeeded),
/// so those are joined into one row.
pub(crate) fn activity_rows(events: &[Value], sub: &str, ids: &HashSet<String>, inc: &Incident) -> Vec<Value> {
    let mut rows: BTreeMap<(String, String, String), Value> = BTreeMap::new();
    for e in events {
        let op = [s(&e["operationName"], "value"), s(&e["authorization"], "action")].into_iter().find(|x| !x.is_empty()).unwrap_or_default();
        let theirs = azure_by_supplier(e, ids, inc);
        let ip = s(&e["httpRequest"], "clientIpAddress");
        let attacker = failed_ip(&ip, inc);
        let Some(what) = azure_operation(&op).or((theirs || attacker).then_some("Other")) else { continue };
        let (at, target, status) = (s(e, "eventTimestamp"), s(e, "resourceId"), s(&e["status"], "value"));
        let done = matches!(status.as_str(), "Succeeded" | "Failed");
        let row = rows.entry((s(e, "correlationId"), op.to_lowercase(), target.to_lowercase())).or_insert_with(|| {
            json!({ "section": "Activity", "subscription": sub, "at": at, "what": what, "detail": op, "who": s(e, "caller"), "target": target, "ip": ip, "result": status, "label": REVIEW,
                "why": "Check that someone you know did this." })
        });
        if time(&at) < time(&s(row, "at")) {
            row["at"] = json!(at);
        }
        if done {
            row["result"] = json!(status);
        }
        if s(row, "ip").is_empty() {
            row["ip"] = json!(ip);
        }
        if theirs || attacker {
            row["label"] = json!(SUSPICIOUS);
            row["why"] = json!(if theirs { format!("Done by a {} account or app.", inc.short) } else { "Done from an address used in the attack.".into() });
        }
    }
    let mut out: Vec<Value> = rows.into_values().collect();
    for r in &mut out {
        let at = s(r, "at");
        r["local"] = json!(local(&at, inc));
        r["utc"] = json!(utc(&at));
    }
    out
}

/// A role assignment as a row. `known`: the principals that could be looked up in the tenant,
/// or None if the lookup failed.
pub(crate) fn assignment_row(a: &Value, sub: &str, role: &str, known: Option<&BTreeMap<String, String>>, ids: &HashSet<String>, inc: &Incident) -> Value {
    let p = &a["properties"];
    let (id, kind, at) = (s(p, "principalId"), s(p, "principalType"), s(p, "createdOn"));
    let foreign = kind.eq_ignore_ascii_case("ForeignGroup");
    let found = known.and_then(|k| k.get(&id.to_lowercase()));
    let new = since(&at, inc.start);
    let mut why: Vec<String> = Vec::new();
    let mut label = "";
    if ids.contains(&id) || ids.contains(&s(p, "createdBy")) {
        label = SUSPICIOUS;
        why.push(format!("Given to or by an account seen in {}'s sign-ins.", inc.short));
    }
    if foreign {
        why.push(format!("Belongs to a group in another tenant, normally a partner's. Check whether it's {}'s or your own.", inc.short));
    } else if known.is_some() && found.is_none() {
        why.push("The account, group or app no longer exists in this tenant, or belongs to another one.".into());
    }
    if new {
        why.push("Created since the incident.".into());
    }
    if label.is_empty() && !why.is_empty() {
        label = REVIEW;
    }
    json!({ "section": "Role assignment", "id": s(a, "id"), "principal": s(p, "principalId"), "subscription": sub, "at": at, "local": local(&at, inc), "utc": utc(&at), "what": role, "detail": kind,
        "who": found.cloned().unwrap_or(id), "target": s(p, "scope"), "ip": "", "result": "", "foreign": foreign, "new": new, "label": label, "why": why.join(" ") })
}

/// The supplier's own groups, from the sign-in tokens its accounts used in Azure.
pub(crate) fn supplier_groups(e: &Value) -> Vec<String> {
    s(&e["claims"], "groups").split(',').map(|g| g.trim().to_lowercase()).filter(|g| crate::commands::is_guid(g)).collect()
}

/// Role assignments made by the supplier or from an address used in the attack.
pub(crate) fn roles_made(events: &[Value], ids: &HashSet<String>, inc: &Incident) -> HashSet<String> {
    events
        .iter()
        .filter(|e| azure_by_supplier(e, ids, inc) || failed_ip(&s(&e["httpRequest"], "clientIpAddress"), inc))
        .filter(|e| s(&e["operationName"], "value").eq_ignore_ascii_case("Microsoft.Authorization/roleAssignments/write"))
        .map(|e| s(e, "resourceId").to_lowercase())
        .collect()
}

/// Marks the role assignments known to be the supplier's: held by one of its groups, or made
/// by its accounts.
pub(crate) fn mark_supplier_roles(rows: &mut [Value], groups: &HashSet<String>, made: &HashSet<String>, inc: &Incident) {
    for r in rows.iter_mut().filter(|r| s(r, "section") == "Role assignment") {
        // Only a group from another tenant: a guest's token would list this tenant's own groups.
        let theirs = r["foreign"] == true && groups.contains(&s(r, "principal").to_lowercase());
        let by_them = made.contains(&s(r, "id").to_lowercase());
        if !theirs && !by_them {
            continue;
        }
        let mut why = Vec::new();
        if by_them {
            why.push(format!("Created by a {} account or from an address used in the attack.", inc.short));
        }
        if theirs {
            why.push(format!("Held by one of {}'s own groups. Removing GDAP doesn't remove it.", inc.supplier));
        }
        if r["new"] == true {
            why.push("Created since the incident.".into());
        }
        r["supplier"] = json!(true);
        r["label"] = json!(if by_them || r["new"] == true || s(r, "label") == SUSPICIOUS { SUSPICIOUS } else { REVIEW });
        r["why"] = json!(why.join(" "));
    }
}

/// Partner groups that lost their delegated admin (GDAP) roles, from the audit log. Microsoft's
/// own service removes the roles when a relationship ends.
pub(crate) fn delegation_ended(events: &[Event], admins: &[Value]) -> Vec<Value> {
    let mut out: BTreeMap<String, (usize, String)> = BTreeMap::new();
    for e in events.iter().filter(|e| e.by == "Partner Customer Delegated Admin Offline Processor" && e.result == "Success" && e.activity.eq_ignore_ascii_case("Remove member from role") && !e.target_group.is_empty()) {
        let x = out.entry(e.target_group.clone()).or_default();
        x.0 += 1;
        if time(&e.at) > time(&x.1) {
            x.1 = e.at.clone();
        }
    }
    out.into_iter()
        .map(|(group, (roles, at))| json!({ "group": group, "roles": roles, "at": at, "left": admins.iter().filter(|a| s(a, "id").eq_ignore_ascii_case(&group)).count() }))
        .collect()
}

/// An Azure Lighthouse registration as a row.
pub(crate) fn lighthouse_row(a: &Value, sub: &str, scope: &str, inc: &Incident) -> Value {
    let d = &a["properties"]["registrationDefinition"]["properties"];
    let tenant = [s(d, "managedByTenantId"), s(d, "manageeTenantId")].into_iter().next().unwrap_or_default();
    let theirs = tenant.eq_ignore_ascii_case(inc.tenant_id);
    let name = s(d, "managedByTenantName");
    let who = if theirs { inc.supplier.to_string() } else if name.is_empty() { format!("tenant {tenant}") } else { name };
    let auth: Vec<String> = d["authorizations"].as_array().into_iter().flatten().map(|x| s(x, "principalIdDisplayName")).filter(|x| !x.is_empty()).collect();
    let why = if theirs {
        format!("{} can manage this through Azure Lighthouse. Removing GDAP doesn't remove it.", inc.supplier)
    } else if tenant.is_empty() {
        "Which tenant this is for couldn't be read.".into()
    } else {
        "Another company can manage this through Azure Lighthouse. Check that it's one you know.".into()
    };
    json!({ "section": "Azure Lighthouse", "subscription": sub, "at": "", "local": "", "utc": "", "what": s(d, "registrationDefinitionName"), "detail": auth.join(", "),
        "who": who, "target": scope, "ip": "", "result": s(&a["properties"], "provisioningState"), "supplier": theirs, "label": REVIEW, "why": why })
}

/// Whether a vault's diagnostic settings record who reads its secrets.
pub(crate) fn vault_logging(settings: &[Value]) -> bool {
    settings.iter().flat_map(|d| d["properties"]["logs"].as_array().into_iter().flatten()).any(|l| {
        l["enabled"] == true && (s(l, "category").eq_ignore_ascii_case("AuditEvent") || ["audit", "alllogs"].contains(&s(l, "categoryGroup").to_lowercase().as_str()))
    })
}

/// Whether the account can read everything in Azure: a role at the root, which every
/// subscription inherits. Without it there may be subscriptions it can't see.
pub(crate) fn sees_all_azure(assignments: &[Value], me: &str, tenant: &str) -> bool {
    const READS_ALL: [&str; 4] = ["8e3af657-a8ff-443c-a75c-2fe8c4bcb635", "b24988ac-6180-42a0-ab88-20f7382dd24c", "acdd72a7-3385-48ef-bd42-f606fba81ae7", "18d7d88d-d35e-4fb5-a5c3-7773c20a72d9"];
    let root = format!("/providers/microsoft.management/managementgroups/{}", tenant.to_lowercase());
    !me.is_empty()
        && assignments.iter().any(|a| {
            let p = &a["properties"];
            let (scope, role) = (s(p, "scope").to_lowercase(), s(p, "roleDefinitionId").to_lowercase());
            (scope == "/" || scope == root) && s(p, "principalId").eq_ignore_ascii_case(me) && READS_ALL.iter().any(|r| role.ends_with(r))
        })
}

// ------------------------------------------------------------------ keys to rotate

/// Azure resources with keys or passwords that someone managing the subscription can read or
/// reset, and what to rotate. Key Vaults are handled on their own.
const KEYED: &[(&str, &str, &str)] = &[
    ("microsoft.storage/storageaccounts", "Storage account", "Both access keys. This also ends SAS links signed with them."),
    ("microsoft.compute/virtualmachines", "Virtual machine", "Local admin passwords, SSH keys and any secrets saved on it. Look for new accounts, extensions and scheduled tasks."),
    ("microsoft.compute/virtualmachinescalesets", "VM scale set", "Local admin passwords, SSH keys and any secrets saved on it."),
    ("microsoft.hybridcompute/machines", "Azure Arc server", "Local admin passwords and any secrets saved on it. Look for new accounts, extensions and scheduled tasks."),
    ("microsoft.sql/servers", "SQL server", "The server admin password and SQL logins. Check the Entra admin and firewall rules."),
    ("microsoft.sql/managedinstances", "SQL managed instance", "The admin password and SQL logins. Check the Entra admin."),
    ("microsoft.dbforpostgresql/flexibleservers", "PostgreSQL server", "The admin password. Check the firewall rules."),
    ("microsoft.dbforpostgresql/servers", "PostgreSQL server", "The admin password. Check the firewall rules."),
    ("microsoft.dbformysql/flexibleservers", "MySQL server", "The admin password. Check the firewall rules."),
    ("microsoft.dbformysql/servers", "MySQL server", "The admin password. Check the firewall rules."),
    ("microsoft.documentdb/databaseaccounts", "Cosmos DB account", "All primary and secondary keys, including the read-only ones."),
    ("microsoft.documentdb/mongoclusters", "Cosmos DB for MongoDB cluster", "The admin password."),
    ("microsoft.cache/redis", "Redis cache", "Both access keys."),
    ("microsoft.cache/redisenterprise", "Redis Enterprise", "Both access keys of each database."),
    ("microsoft.web/sites", "Web or function app", "Every secret in its settings and connection strings, the publish profile, and function keys."),
    ("microsoft.web/sites/slots", "App deployment slot", "Every secret in its settings and connection strings, and the publish profile."),
    ("microsoft.web/staticsites", "Static web app", "The deployment token and any secrets in its settings."),
    ("microsoft.web/connections", "Logic app connection", "The account or key it signs in with."),
    ("microsoft.logic/workflows", "Logic app", "The access keys behind its trigger URLs, and any secrets in its steps."),
    ("microsoft.app/containerapps", "Container app", "Its secrets."),
    ("microsoft.containerinstance/containergroups", "Container instance", "Any secrets in its settings."),
    ("microsoft.containerregistry/registries", "Container registry", "Admin passwords and tokens. Check for images nobody recognises."),
    ("microsoft.containerservice/managedclusters", "Kubernetes cluster", "The cluster certificates and the secrets stored in it."),
    ("microsoft.automation/automationaccounts", "Automation account", "Saved credentials, registration keys and webhooks. Check the runbooks and schedules."),
    ("microsoft.servicebus/namespaces", "Service Bus", "The keys of each shared access policy."),
    ("microsoft.eventhub/namespaces", "Event Hubs", "The keys of each shared access policy."),
    ("microsoft.relay/namespaces", "Azure Relay", "The keys of each shared access policy."),
    ("microsoft.notificationhubs/namespaces", "Notification Hubs", "The keys of each access policy."),
    ("microsoft.eventgrid/topics", "Event Grid topic", "Both access keys."),
    ("microsoft.eventgrid/domains", "Event Grid domain", "Both access keys."),
    ("microsoft.signalrservice/signalr", "SignalR", "Both access keys."),
    ("microsoft.signalrservice/webpubsub", "Web PubSub", "Both access keys."),
    ("microsoft.cognitiveservices/accounts", "Azure AI service", "Both keys."),
    ("microsoft.search/searchservices", "AI Search", "The admin and query keys."),
    ("microsoft.machinelearningservices/workspaces", "Machine Learning workspace", "The endpoint keys and saved connections."),
    ("microsoft.communication/communicationservices", "Communication Services", "Both keys."),
    ("microsoft.maps/accounts", "Azure Maps", "Both keys."),
    ("microsoft.devices/iothubs", "IoT Hub", "The keys of each shared access policy, and device keys."),
    ("microsoft.devices/provisioningservices", "IoT device provisioning", "The keys of each shared access policy, and enrolment keys."),
    ("microsoft.appconfiguration/configurationstores", "App Configuration", "All access keys, and any secrets stored as values."),
    ("microsoft.apimanagement/service", "API Management", "Subscription keys and named values that hold secrets."),
    ("microsoft.batch/batchaccounts", "Batch account", "Both keys."),
    ("microsoft.datafactory/factories", "Data factory", "The accounts and keys in its linked services, and the runtime keys."),
    ("microsoft.synapse/workspaces", "Synapse workspace", "The SQL admin password, and the accounts and keys in its linked services."),
    ("microsoft.databricks/workspaces", "Databricks workspace", "Access tokens and secret scopes."),
    ("microsoft.operationalinsights/workspaces", "Log Analytics workspace", "Both workspace keys, if agents or apps use them."),
    ("microsoft.network/connections", "VPN connection", "The shared key, at both ends."),
    ("microsoft.managedidentity/userassignedidentities", "Managed identity", "Nothing to rotate. Look for federated credentials nobody recognises."),
];

pub(crate) const KEYS: &str = "Keys to rotate";

/// A row for a resource that holds keys or passwords. None for any other kind.
pub(crate) fn key_row(r: &Value, sub: &str) -> Option<Value> {
    let kind = s(r, "type").to_lowercase();
    let (_, what, rotate) = KEYED.iter().find(|k| k.0 == kind)?;
    Some(json!({ "section": KEYS, "subscription": sub, "at": "", "local": "", "utc": "", "what": s(r, "name"), "detail": what, "who": "", "target": s(r, "id"), "ip": "", "result": "", "rotate": rotate, "label": "", "why": rotate }))
}

/// Whether a role on `scope` also applies to the resource.
fn covers(scope: &str, resource: &str) -> bool {
    let (a, b) = (scope.trim_end_matches('/').to_lowercase(), resource.to_lowercase());
    // Roles on the root or a management group are taken to cover everything in the tenant.
    a.is_empty() || a.starts_with("/providers/microsoft.management/managementgroups/") || b == a || b.starts_with(&format!("{a}/"))
}

/// Where the supplier can manage Azure resources now: (scope, role).
pub(crate) fn supplier_reach(rows: &[Value]) -> Vec<(String, String)> {
    rows.iter()
        .filter(|r| r["supplier"] == true && s(r, "target").starts_with('/'))
        .filter_map(|r| match s(r, "section").as_str() {
            "Role assignment" => Some((s(r, "target"), s(r, "what"))),
            "Azure Lighthouse" => Some((s(r, "target"), "Azure Lighthouse access".into())),
            _ => None,
        })
        // These don't open other resources' keys.
        .filter(|(_, role)| role != "Reader" && !role.starts_with("Key Vault "))
        .collect()
}

/// Marks the resources the supplier could manage, from its roles now and those removed earlier.
pub(crate) fn mark_reach(rows: &mut [Value], past: &[(String, String)], inc: &Incident) {
    let mut all = supplier_reach(rows);
    all.extend(past.iter().cloned());
    for r in rows.iter_mut().filter(|r| s(r, "section") == KEYS) {
        let mut roles: Vec<&str> = all.iter().filter(|(scope, _)| covers(scope, &s(r, "target"))).map(|x| x.1.as_str()).collect();
        roles.sort();
        roles.dedup();
        let (rotate, held) = (s(r, "rotate"), roles.join(", "));
        r["reach"] = json!(!held.is_empty());
        r["label"] = json!(if held.is_empty() { "" } else { REVIEW });
        r["why"] = json!(if held.is_empty() { rotate } else { format!("{rotate} {} has or had {held} here, which can be enough to get these.", inc.short) });
    }
}

// ------------------------------------------------------------------ the result

/// Everything read from one tenant, ready to be judged.
#[derive(Clone)]
pub(crate) struct Facts {
    pub tenant: String,
    pub tenant_id: String,
    pub collected: String,
    /// Your company's name from Settings, for "keep your own access".
    pub brand: String,
    pub tier: Tier,
    pub checks: Vec<Check>,
    pub block: Block,
    pub defaults_on: Option<bool>,
    pub partners: Vec<Value>,
    pub signins: Vec<Value>,
    pub changes: Vec<Value>,
    pub admins: Vec<Value>,
    pub accounts: Vec<Value>,
    pub apps: Vec<Value>,
    pub posture: Vec<Value>,
    pub policies: Vec<Value>,
    pub azure: Vec<Value>,
    pub notes: Vec<String>,
    /// Permissions that would let more checks run.
    pub needs: Vec<String>,
    /// The raw responses were saved to a folder.
    pub saved: bool,
    /// Partner groups whose delegated admin roles were removed (see `delegation_ended`).
    pub ended: Vec<Value>,
    /// The supplier's own groups, as far as they're known.
    pub groups: HashSet<String>,
}

pub(crate) struct Step {
    pub name: String,
    pub status: &'static str,
    pub why: String,
}

struct Action {
    priority: &'static str,
    step: usize,
    what: String,
    why: String,
    place: String,
}

pub(crate) struct Result_ {
    pub evidence: &'static str,
    /// What stopped "None found", when the evidence is "Not checked".
    pub missing: Vec<String>,
    pub steps: Vec<Step>,
    actions: Vec<Action>,
}

const TODO: &str = "To do";
const DONE: &str = "Done";
const COULDNT: &str = "Couldn't check";

fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// A step's status when nothing in it needs doing for certain.
fn review_step(items: usize, areas: &[Status]) -> &'static str {
    if areas.contains(&Status::Couldnt) {
        COULDNT
    } else if items > 0 || areas.contains(&Status::Partly) {
        REVIEW
    } else {
        DONE
    }
}

/// Evidence of access, the status of each step and what to do.
pub(crate) fn assess(f: &Facts, inc: &Incident, now: DateTime<Utc>) -> Result_ {
    let st = |a: Area| area_status(&f.checks, a);
    let labelled = |rows: &[Value], l: &str| rows.iter().filter(|r| s(r, "label") == l).count();
    let bad_signins = labelled(&f.signins, SUSPICIOUS);
    let vault_signins = f.signins.iter().filter(|r| r["vault"] == true && s(r, "label") == SUSPICIOUS).count();
    let review_signins = labelled(&f.signins, REVIEW);
    let bad_changes = labelled(&f.changes, SUSPICIOUS);
    let bad_azure = labelled(&f.azure, SUSPICIOUS);

    // Evidence. "Confirmed" is never set here: that's a person's decision.
    let must = [Area::SignIns, Area::Audit, Area::AzureList, Area::AzureRoles, Area::AzureActivity, Area::KeyVault];
    let mut missing: Vec<String> = Vec::new();
    for a in must {
        let mut any = false;
        for c in f.checks.iter().filter(|c| c.area == a) {
            any = true;
            if c.status != Status::Checked {
                missing.push(format!("{}: {}. {}", c.name, c.status.text().to_lowercase(), c.reason).trim().to_string());
            }
        }
        if !any {
            missing.push(format!("{}: couldn't check.", match a {
                Area::SignIns => "Sign-ins",
                Area::Audit => "Audit log",
                Area::AzureRoles => "Azure roles",
                Area::AzureActivity => "Azure activity",
                Area::KeyVault => "Key Vaults",
                _ => "Azure subscriptions",
            }));
        }
    }
    let evidence = if bad_signins + bad_changes + bad_azure > 0 {
        SUSPICIOUS
    } else if missing.is_empty() {
        "None found"
    } else {
        "Not checked"
    };

    let own = if f.brand.trim().is_empty() { "your own company's".to_string() } else { format!("{}'s own", f.brand.trim()) };
    let keep = format!("Keep {own} access.");
    let m365 = format!("Microsoft 365 admin center > Settings > Partner relationships > {}", inc.supplier);
    let mut actions: Vec<Action> = Vec::new();
    let mut steps: Vec<Step> = Vec::new();
    let mut act = |priority, step, what: String, why: String, place: &str| actions.push(Action { priority, step, what, why, place: place.to_string() });
    let manual = |a: &[Area]| {
        let mut how: Vec<String> = f.checks.iter().filter(|c| a.contains(&c.area) && c.status != Status::Checked && !c.manual.is_empty()).map(|c| c.manual.clone()).collect();
        let mut seen = HashSet::new();
        how.retain(|h| seen.insert(h.clone()));
        how
    };
    let gaps = |a: &[Area]| f.checks.iter().filter(|c| a.contains(&c.area) && c.status != Status::Checked).map(|c| format!("{}: {}", c.name, c.reason)).collect::<Vec<_>>().join(" ");

    // 1. Block the supplier
    let partner = f.partners.iter().any(|p| p["supplier"] == true);
    let successful = f.signins.iter().filter(|r| r["home"] == true && s(r, "result") == "Success").count();
    let removed = f.changes.iter().filter(|c| s(c, "kind") == POLICIES && { let a = s(c, "activity").to_lowercase(); a.contains("partner") && (a.contains("remove") || a.contains("delete")) }).count();
    let policies = st(Area::Policies);
    let mut sign: Vec<String> = Vec::new();
    if partner {
        sign.push(format!("{} is in this tenant's partner or licence records", inc.short));
    }
    if successful > 0 {
        sign.push(format!("{} from its tenant", count(successful, "successful sign-in", "successful sign-ins")));
    }
    // Delegated admin roles that have since been removed
    let ended: Vec<String> = f.ended.iter().map(|e| {
        let theirs = f.groups.contains(&s(e, "group"));
        let (n, left) = (e["roles"].as_u64().unwrap_or(0) as usize, e["left"].as_u64().unwrap_or(0) as usize);
        format!("{} lost {} on {} {}{}.", if theirs { format!("{}'s group", inc.short) } else { format!("A partner's group ({})", s(e, "group")) }, count(n, "delegated admin role", "delegated admin roles"), local(&s(e, "at"), inc), inc.zone,
            if left > 0 { format!(", but still holds {left}") } else if theirs { " and holds none now".into() } else { format!(" and holds none now. Check whether that was {}", inc.short) })
    }).collect();
    let gdap_gone = f.ended.iter().any(|e| f.groups.contains(&s(e, "group")) && e["left"] == 0);
    let azure_left = f.azure.iter().filter(|r| r["supplier"] == true).count();
    let signs = if sign.is_empty() { format!("No sign of {} was found, but that doesn't prove it has no access.", inc.short) } else { format!("{}.", sign.join(", and ")) };
    let (status, why) = if let Some(p) = &f.block.policy {
        (DONE, format!("The Conditional Access policy \"{p}\" blocks it."))
    } else if policies != Status::Checked {
        (COULDNT, gaps(&[Area::Policies]))
    } else if gdap_gone && azure_left == 0 {
        (REVIEW, format!("No policy blocks it. {}", ended.join(" ")))
    } else if removed > 0 {
        (REVIEW, "The audit log shows a partner being removed. The app can't tell which roles are left, so check Partner relationships.".into())
    } else if sign.is_empty() {
        (REVIEW, format!("No policy blocks it. {signs}"))
    } else {
        (TODO, format!("No policy blocks it. {signs}"))
    };
    let why = if ended.is_empty() || why.contains(&ended[0]) { why } else { format!("{why} {}", ended.join(" ")) };
    steps.push(Step { name: format!("Block {}", inc.short), status, why: why.clone() });
    let mfa_note = "MFA alone doesn't stop this, because the stolen session had already passed MFA.";
    if status != DONE {
        let near = f.block.near.iter().map(|(n, g)| format!(" \"{n}\" doesn't count: {}.", g.join("; "))).collect::<String>();
        let remove = format!("Remove {}'s roles. {keep} Removing GDAP doesn't remove Azure roles, so check those too. If you've already done this, treat the step as Review: the app can't see it.", inc.supplier);
        if f.tier.premium() && f.defaults_on != Some(true) {
            act("Urgent", 0, format!("Block {} with a Conditional Access policy. Users: Guest or external users > Service provider users > select tenant {}. Resources: All. Grant: Block. State: On. {keep} So select only this tenant, not all service providers.", inc.supplier, inc.tenant_id),
                format!("{why}{near} {mfa_note}"), "Entra admin center > Entra ID > Conditional Access > Policies > New policy");
            act("High", 0, remove, format!("The policy stops new sign-ins but leaves the roles in place. {signs}"), &m365);
        } else {
            let cant = if f.defaults_on == Some(true) && f.tier.premium() {
                "Security defaults are on, so this tenant can't use a Conditional Access policy without turning them off."
            } else if f.tier == Tier::Unknown {
                "The licence couldn't be read. If this tenant has Entra ID P1 or P2, block it with Conditional Access as well."
            } else {
                "This tenant doesn't have Entra ID P1, so it can't use Conditional Access to block it."
            };
            act(if gdap_gone { "High" } else { "Urgent" }, 0, remove, format!("{cant} {why}{near} {mfa_note}"), &m365);
        }
    } else {
        act("High", 0, format!("Look at {}'s roles and remove any that aren't needed. {keep} Removing GDAP doesn't remove Azure roles.", inc.supplier),
            "The policy blocks new sign-ins but doesn't undo anything done before it was added, and tokens already issued work until they expire.".into(), &m365);
        if f.block.everyone {
            act("High", 0, format!("Check that {own} partner access still works. If it's blocked, change the policy to list only tenant {}.", inc.tenant_id),
                format!("\"{}\" or another policy covers all service providers, so it may also block {own} GDAP access.", f.block.policy.clone().unwrap_or_default()), "Entra admin center > Entra ID > Conditional Access > Policies");
        }
        if f.block.excludes_people {
            act("Normal", 0, "Check the users and groups excluded from the block policy.".into(),
                "Partner accounts aren't in this tenant's directory, so this shouldn't let them through, but make sure nothing unexpected is excluded.".into(), "Entra admin center > Entra ID > Conditional Access > Policies");
        }
    }
    act("Normal", 0, "Check which partners have access, with their roles and expiry dates.".into(),
        "There's no way for the app to read this from the customer's side. A partner entry isn't proof of current access, and no entry isn't proof of none.".into(), "Microsoft 365 admin center > Settings > Partner relationships");

    // 2. Export logs
    let (signins, audit) = (st(Area::SignIns), st(Area::Audit));
    let logs_read = signins == Status::Checked && audit == Status::Checked;
    let past = time(inc.free_expiry).is_some_and(|t| now >= t);
    let (status, why) = if logs_read && f.saved {
        (DONE, "The sign-in and audit logs were read in full and saved as evidence.".to_string())
    } else if logs_read {
        (TODO, "The logs were read but not saved. Use Save evidence.".into())
    } else {
        (TODO, format!("The app couldn't read all of the logs. {}", gaps(&[Area::SignIns, Area::Audit])))
    };
    steps.push(Step { name: "Export logs".into(), status, why });
    if signins != Status::Checked {
        let by_hand = format!("Export the sign-in logs by hand: User sign-ins (interactive), User sign-ins (non-interactive) and Service principal sign-ins. Add the filter Date from {} {} and download each as JSON. Then look for home tenant ID {}, the user \"{} Pty Ltd technician\", and any Key Vault resource.",
            local(inc.azure_start, inc), inc.zone, inc.tenant_id, inc.supplier);
        let when = if f.tier.premium() {
            "Microsoft keeps them for 30 days with P1 or P2.".to_string()
        } else if past {
            format!("On Entra ID Free they started expiring at {}, so export what's left now.", deadline(inc))
        } else {
            format!("Deadline: on Entra ID Free they start expiring at {}.", deadline(inc))
        };
        let free = if f.tier == Tier::Free { " The app can't read sign-in logs without P1 or P2. Free tenants also only start collecting logs once someone opens Entra ID, so an empty log proves nothing." } else { "" };
        act("Urgent", 1, by_hand, format!("{when}{free}"), "Entra admin center > Entra ID > Monitoring & health > Sign-in logs > Download");
    }
    if audit != Status::Checked {
        act(if f.tier.premium() { "High" } else { "Urgent" }, 1, "Export the audit log by hand and look for new users, roles, apps, secrets and password or MFA resets.".into(), gaps(&[Area::Audit]), "Entra admin center > Entra ID > Monitoring & health > Audit logs > Download");
    }
    if !f.saved {
        act("High", 1, "Save evidence, and keep the folder somewhere safe.".into(), format!("The logs expire: this tenant keeps them for {} days.", f.tier.days()), "This page > Save evidence");
    }

    // 3. Azure roles
    let roles: Vec<&Value> = f.azure.iter().filter(|r| ["Role assignment", "Azure Lighthouse"].contains(&s(r, "section").as_str()) && !s(r, "label").is_empty()).collect();
    let foreign = roles.iter().filter(|r| r["foreign"] == true).count();
    let delegated = roles.iter().filter(|r| r["supplier"] == true && s(r, "section") == "Azure Lighthouse").count();
    let bad_roles = roles.iter().filter(|r| s(r, "section") == "Role assignment" && (r["supplier"] == true || s(r, "label") == SUSPICIOUS)).count();
    let role_areas = [st(Area::AzureList), st(Area::AzureRoles)];
    let exposed = f.azure.iter().filter(|r| r["reach"] == true).count();
    let status = if delegated + bad_roles > 0 { TODO } else { review_step(roles.len() + exposed, &role_areas) };
    steps.push(Step { name: "Azure roles".into(), status, why: match (delegated + bad_roles, roles.len()) {
        (0, 0) if status == DONE => "Nothing flagged in the subscriptions this account can see.".into(),
        (0, 0) => format!("{}{}", if exposed > 0 { format!("{} had access to {} that can hold keys or passwords. ", inc.short, count(exposed, "resource", "resources")) } else { String::new() }, gaps(&[Area::AzureList, Area::AzureRoles])).trim().to_string(),
        (0, n) => format!("{} to look at. {}", count(n, "entry", "entries"), gaps(&[Area::AzureList, Area::AzureRoles])).trim().to_string(),
        _ => format!("{} linked to {}.", count(delegated + bad_roles, "entry is", "entries are"), inc.short),
    } });
    if delegated > 0 {
        act("Urgent", 2, format!("Remove {}'s Azure Lighthouse access.", inc.supplier), format!("{} for {}'s tenant. Removing GDAP doesn't remove this.", count(delegated, "delegation is", "delegations are"), inc.short), "Azure portal > Service providers > Service provider offers and Delegations");
    }
    if bad_roles > 0 {
        act("Urgent", 2, format!("Remove the role assignments given to or by {} accounts and groups.", inc.short), format!("{}: see the Azure sheet.", count(bad_roles, "assignment", "assignments")), "Azure portal > Subscriptions > (subscription) > Access control (IAM) > Role assignments");
    }
    if exposed > 0 {
        act(if evidence == SUSPICIOUS { "Urgent" } else { "High" }, 2, format!("Rotate the keys and passwords on the Azure resources {} could manage.", inc.short),
            format!("{} on the Azure sheet, marked \"{KEYS}\". Remove {}'s access first, or it can get the new ones.", count(exposed, "resource", "resources"), inc.short), "Azure portal > All resources");
    }
    if roles.len() > delegated + bad_roles {
        act("High", 2, format!("Check the flagged Azure roles and remove any that are {}'s or that nobody recognises. {keep}", inc.short),
            format!("{} flagged, {foreign} of them for a group in another tenant (\"Foreign Principal\" in the portal).", count(roles.len() - delegated - bad_roles, "entry is", "entries are")), "Azure portal > Subscriptions > (subscription) > Access control (IAM) > Role assignments");
    }
    for how in manual(&[Area::AzureList, Area::AzureRoles]) {
        act("High", 2, how, gaps(&[Area::AzureList, Area::AzureRoles]), "Azure portal > Subscriptions");
    }

    // 4. Azure activity
    let activity: Vec<&Value> = f.azure.iter().filter(|r| s(r, "section") == "Activity").collect();
    let bad_activity = activity.iter().filter(|r| s(r, "label") == SUSPICIOUS).count();
    let status = if bad_activity > 0 { TODO } else { review_step(activity.len(), &[st(Area::AzureList), st(Area::AzureActivity)]) };
    steps.push(Step { name: "Azure activity".into(), status, why: if activity.is_empty() && status == DONE { "None of the listed operations since the incident, in the subscriptions this account can see.".into() }
        else { format!("{}{}", if activity.is_empty() { String::new() } else { format!("{} since the incident, {bad_activity} suspicious. ", count(activity.len(), "operation", "operations")) }, gaps(&[Area::AzureList, Area::AzureActivity])).trim().to_string() } });
    if bad_activity > 0 {
        act("Urgent", 3, "Go through the suspicious Azure operations and undo what they changed.".into(), format!("{} by {} or from an address used in the attack.", count(bad_activity, "operation was", "operations were"), inc.short), "Azure portal > Monitor > Activity log");
    }
    if activity.len() > bad_activity {
        let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
        for r in &activity {
            *kinds.entry(s(r, "what")).or_default() += 1;
        }
        act("High", 3, "Check that someone you know did each Azure operation on the Azure sheet.".into(), kinds.iter().map(|(k, n)| format!("{k}: {n}")).collect::<Vec<_>>().join("; "), "Azure portal > Monitor > Activity log");
    }
    for how in manual(&[Area::AzureActivity]) {
        act("High", 3, how, gaps(&[Area::AzureActivity]), "Azure portal > Monitor > Activity log");
    }

    // 5. Key Vault
    let vaults: Vec<&Value> = f.azure.iter().filter(|r| s(r, "section") == "Key Vault").collect();
    let unlogged = vaults.iter().filter(|r| s(r, "result") != "Logging on").count();
    let vault_areas = [st(Area::AzureList), st(Area::KeyVault)];
    let status = if vault_signins > 0 {
        TODO
    } else if vault_areas.contains(&Status::Couldnt) {
        COULDNT
    } else if vault_areas == [Status::Checked; 2] && (vaults.is_empty() || (signins == Status::Checked && unlogged == 0 && evidence == "None found")) {
        DONE
    } else {
        REVIEW
    };
    steps.push(Step { name: "Key Vault".into(), status, why: if vault_signins > 0 { format!("{} asked for Key Vault.", count(vault_signins, "sign-in", "sign-ins")) }
        else if status == DONE && vaults.is_empty() { "No Key Vaults in the subscriptions this account can see.".into() }
        else if status == DONE { "Logging is on for every vault, and no supplier sign-in asked for Key Vault.".into() }
        else { format!("{}{}", if vaults.is_empty() { String::new() } else { format!("{}, {unlogged} without confirmed logging. ", count(vaults.len(), "vault", "vaults")) }, gaps(&[Area::AzureList, Area::KeyVault])).trim().to_string() } });
    if vault_signins > 0 {
        act("Urgent", 4, "Review the Key Vault logs for SecretList and SecretGet, and rotate every secret, key and certificate in every vault.".into(),
            format!("{} from {} asked for Key Vault. If logging wasn't already on, there's no record of what was read, so rotate everything.", count(vault_signins, "sign-in", "sign-ins"), inc.short), "Azure portal > Key vaults > (vault) > Monitoring > Logs, then Objects > Secrets, Keys and Certificates");
    } else if !vaults.is_empty() && status != DONE {
        act("High", 4, "Review the Key Vault logs since the incident for SecretList and SecretGet. If you can't rule out access, rotate what's in the vault.".into(),
            format!("{}, {unlogged} without confirmed logging.", count(vaults.len(), "vault", "vaults")), "Azure portal > Key vaults > (vault) > Monitoring > Logs");
    }
    if unlogged > 0 {
        act("Normal", 4, "Turn on diagnostic logging (category group \"audit\") for each Key Vault without it.".into(), format!("{} no confirmed logging, so reads aren't recorded.", count(unlogged, "vault has", "vaults have")), "Azure portal > Key vaults > (vault) > Monitoring > Diagnostic settings");
    }
    for how in manual(&[Area::KeyVault]) {
        act("High", 4, how, gaps(&[Area::KeyVault]), "Azure portal > Key vaults");
    }

    // 6 and 7. Users and roles, apps and secrets
    let of = |kinds: &[&str], l: &str| f.changes.iter().filter(|c| kinds.contains(&s(c, "kind").as_str()) && (l.is_empty() || s(c, "label") == l)).count();
    let flagged = |rows: &[Value]| rows.iter().filter(|r| !s(r, "label").is_empty()).count();
    // Changes by the supplier outside the listed kinds go with users and roles.
    let people = [USERS, ROLES, CREDENTIALS, "Other"];
    for (i, name, kinds, now_rows, area, place, what) in [
        (5, "Users and roles", &people[..], flagged(&f.admins) + f.accounts.len(), Area::Admins, "Entra admin center > Entra ID > Users, and Roles & admins", "new or restored accounts, role changes and password or MFA resets"),
        (6, "Apps and secrets", &[APPS][..], flagged(&f.apps), Area::Apps, "Entra admin center > Entra ID > App registrations, and Enterprise apps", "new apps, consents, and added secrets, certificates or owners"),
    ] {
        let (bad, all) = (of(kinds, SUSPICIOUS), of(kinds, ""));
        let status = if bad > 0 { TODO } else { review_step(all + now_rows, &[audit, st(area)]) };
        steps.push(Step { name: name.into(), status, why: if status == DONE { format!("No {what} since the incident.") }
            else { format!("{} since the incident, {bad} by {}; {now_rows} flagged in what's there now. {}", count(all, "change", "changes"), inc.short, gaps(&[Area::Audit, area])).trim().to_string() } });
        if bad > 0 {
            act("Urgent", i, format!("Undo what {} changed, or confirm it was asked for.", inc.short), format!("{} made by {} or from an address used in the attack: see the Changes sheet.", count(bad, "change was", "changes were"), inc.short), place);
        }
        if all - bad + now_rows > 0 {
            act("High", i, format!("Confirm that someone you know made these: {what}."), format!("{} to look at on the Changes sheet, and {now_rows} on the Admins and apps sheet.", count(all - bad, "change", "changes")), place);
        }
        for how in manual(&[area]) {
            act("Normal", i, how, gaps(&[area]), place);
        }
    }

    // 8. MFA and policies
    let (bad, all) = (of(&[POLICIES], SUSPICIOUS), of(&[POLICIES], ""));
    let weak: Vec<&Value> = f.posture.iter().filter(|p| s(p, "status") != "Good").collect();
    let at_risk = weak.iter().any(|p| s(p, "status") == "At risk");
    let status = if bad > 0 || at_risk { TODO } else { review_step(all + weak.len(), &[audit, policies, st(Area::Mfa)]) };
    let weak_text = weak.iter().map(|p| format!("{}: {}.", s(p, "area"), s(p, "detail").trim_end_matches('.'))).collect::<Vec<_>>().join(" ");
    steps.push(Step { name: "MFA and policies".into(), status, why: if status == DONE { "MFA is required and registered, and no policy, partner or domain changes since the incident.".into() }
        else { format!("{} to policies, partners or domains since the incident. {weak_text} {}", count(all, "change", "changes"), gaps(&[Area::Audit, Area::Policies, Area::Mfa])).trim().to_string() } });
    if bad > 0 {
        act("Urgent", 7, format!("Undo the policy, partner or domain changes {} made.", inc.short), format!("{}: see the Changes sheet.", count(bad, "change", "changes")), "Entra admin center > Entra ID > Conditional Access, Domain names, and External Identities > Cross-tenant access settings");
    }
    if all > bad {
        act("High", 7, "Confirm that someone you know made the policy, partner and domain changes.".into(), format!("{}: see the Changes sheet.", count(all - bad, "change", "changes")), "Entra admin center > Entra ID > Conditional Access, Domain names, and External Identities > Cross-tenant access settings");
    }
    let weak_known: Vec<&&Value> = weak.iter().filter(|p| s(p, "status") != COULDNT).collect();
    if !weak_known.is_empty() {
        act(if at_risk { "High" } else { "Normal" }, 7, "Require MFA for everyone and get the rest registered. This is good practice, not a fix for this incident.".into(),
            format!("{} {mfa_note}", weak_known.iter().map(|p| format!("{}: {}.", s(p, "area"), s(p, "detail").trim_end_matches('.'))).collect::<Vec<_>>().join(" ")), "Entra admin center > Entra ID > Conditional Access, and Authentication methods > User registration details");
    }
    for how in manual(&[Area::Policies, Area::Mfa]) {
        act("High", 7, how, gaps(&[Area::Policies, Area::Mfa]), "Entra admin center > Entra ID > Conditional Access");
    }

    if bad_signins > 0 {
        let first = f.signins.iter().filter(|r| s(r, "label") == SUSPICIOUS).map(|r| s(r, "at")).min_by_key(|t| time(t)).unwrap_or_default();
        act("Urgent", 3, format!("Go through everything {}'s accounts did from {} {} on, in Azure and in the audit log.", inc.short, local(&first, inc), inc.zone),
            format!("{}: see the {} sign-ins sheet.", count(bad_signins, "suspicious sign-in", "suspicious sign-ins"), inc.short), "Azure portal > Monitor > Activity log, and Entra admin center > Entra ID > Monitoring & health > Audit logs");
    }
    if review_signins > 0 && bad_signins == 0 {
        act("High", 0, format!("Ask {} what the sign-ins marked Review were for.", inc.supplier), format!("{} that isn't a failure or its normal automation.", count(review_signins, "sign-in", "sign-ins")), "Entra admin center > Entra ID > Monitoring & health > Sign-in logs");
    }
    act("Normal", 0, format!("Ask {} whether this customer was affected, and when its sessions were revoked. Keep the block until it confirms.", inc.supplier), "Only the supplier can see what its own accounts did.".into(), "Contact the supplier");

    let rank = |p: &str| ["Urgent", "High", "Normal"].iter().position(|x| *x == p);
    actions.sort_by_key(|a| (rank(a.priority), a.step));
    Result_ { evidence, missing, steps, actions }
}

/// The whole report for the UI and the workbook.
pub(crate) fn view(f: &Facts, inc: &Incident, now: DateTime<Utc>) -> Value {
    let r = assess(f, inc, now);
    let blocked = match (&f.block.policy, area_status(&f.checks, Area::Policies)) {
        (Some(p), _) => json!({ "text": format!("Yes, by the policy \"{p}\""), "tone": "good" }),
        (None, Status::Checked) => json!({ "text": "Not blocked by a policy", "tone": "bad" }),
        (None, _) => json!({ "text": COULDNT, "tone": "warn" }),
    };
    let names: Vec<&String> = r.steps.iter().map(|x| &x.name).collect();
    let meaning = match r.evidence {
        SUSPICIOUS => "At least one item is marked Suspicious. Whether access is confirmed is your decision.".to_string(),
        "None found" => "Nothing suspicious in the logs that were read. This isn't proof that nothing happened.".to_string(),
        _ => format!("Not enough could be read to say. {}", r.missing.join(" ")),
    };
    let mut v = json!({
        "ok": true, "tenant": f.tenant, "tenantId": f.tenant_id, "collected": f.collected, "collectedUtc": utc(&f.collected), "collectedLocal": local(&f.collected, inc),
        "supplier": inc.supplier, "short": inc.short, "supplierTenant": inc.tenant_id, "zone": inc.zone, "source": inc.source, "startUtc": utc(inc.start), "azureStartUtc": utc(inc.azure_start),
        "evidence": r.evidence, "evidenceWhy": meaning, "missing": r.missing, "blocked": blocked, "blockEveryone": f.block.everyone,
        "nearPolicies": f.block.near.iter().map(|(n, g)| json!({ "name": n, "why": g.join("; ") })).collect::<Vec<_>>(),
        "tier": f.tier.text(), "securityDefaults": f.defaults_on, "saved": f.saved,
        "steps": r.steps.iter().map(|x| json!({ "name": x.name, "status": x.status, "why": x.why })).collect::<Vec<_>>(),
        "actions": r.actions.iter().map(|a| json!({ "priority": a.priority, "what": a.what, "why": a.why.trim(), "where": a.place, "step": names[a.step] })).collect::<Vec<_>>(),
        "checks": f.checks.iter().map(Check::json).collect::<Vec<_>>(),
        "uncheckedCount": f.checks.iter().filter(|c| c.status == Status::Couldnt).count(), "partlyCount": f.checks.iter().filter(|c| c.status == Status::Partly).count(),
        "signins": f.signins, "signinsStatus": area_status(&f.checks, Area::SignIns).text(), "changes": f.changes, "changesStatus": area_status(&f.checks, Area::Audit).text(),
        "partners": f.partners, "admins": f.admins, "accounts": f.accounts, "apps": f.apps, "posture": f.posture, "policies": f.policies, "azure": f.azure, "notes": f.notes, "needs": f.needs,
    });
    v["blockFix"] = f.block.fix.as_ref().map(|(id, name)| json!({ "id": id, "name": name })).unwrap_or(Value::Null);
    v["canBlock"] = json!(f.tier.premium() && f.defaults_on == Some(false));
    v["ended"] = f
        .ended
        .iter()
        .map(|e| {
            let mut e = e.clone();
            e["supplier"] = json!(f.groups.contains(&s(&e, "group")));
            e["local"] = json!(local(&s(&e, "at"), inc));
            e
        })
        .collect();
    v
}

/// A result with nothing in it, for tests in other modules.
#[cfg(test)]
pub(crate) fn blank_facts() -> Facts {
    Facts {
        tenant: "Contoso".into(), tenant_id: "t".into(), collected: String::new(), brand: String::new(), tier: Tier::P1, checks: vec![], block: Block::default(), defaults_on: Some(false),
        partners: vec![], signins: vec![], changes: vec![], admins: vec![], accounts: vec![], apps: vec![], posture: vec![], policies: vec![], azure: vec![], notes: vec![], needs: vec![],
        saved: false, ended: vec![], groups: HashSet::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OTHER: &str = "11111111-2222-3333-4444-555555555555";

    fn now() -> DateTime<Utc> {
        time("2026-12-29T00:00:00Z").unwrap()
    }

    fn policy(state: &str, types: &str, tenants: Value) -> Value {
        json!({ "displayName": "Block supplier", "state": state, "grantControls": { "operator": "OR", "builtInControls": ["block"] },
            "conditions": { "clientAppTypes": ["all"], "applications": { "includeApplications": ["All"], "excludeApplications": [], "includeUserActions": [] },
                "users": { "includeUsers": [], "excludeUsers": [], "excludeGroups": [], "excludeRoles": [], "includeGuestsOrExternalUsers": { "guestOrExternalUserTypes": types, "externalTenants": tenants } },
                "locations": null, "platforms": null, "devices": null, "signInRiskLevels": [], "userRiskLevels": [] } })
    }
    fn members(id: &str) -> Value {
        json!({ "@odata.type": "#microsoft.graph.conditionalAccessEnumeratedExternalTenants", "membershipKind": "enumerated", "members": [id] })
    }
    fn blocks(p: Value) -> bool {
        find_block(&[p], &INCIDENT).policy.is_some()
    }

    #[test]
    fn resources_the_supplier_managed_need_their_keys_rotated() {
        let sub = "/subscriptions/aaaa";
        let res = |id: &str, t: &str| key_row(&json!({ "id": format!("{sub}/resourceGroups/rg/providers/{id}"), "name": "x", "type": t }), "Sub");
        assert!(res("n", "Microsoft.Network/networkInterfaces").is_none());
        let store = || res("Microsoft.Storage/storageAccounts/x", "Microsoft.Storage/storageAccounts").unwrap();
        let role = |scope: &str, what: &str, supplier: bool| json!({ "section": "Role assignment", "target": scope, "what": what, "supplier": supplier });
        let reached = |r: Value, past: &[(String, String)]| {
            let mut rows = vec![store(), r];
            mark_reach(&mut rows, past, &INCIDENT);
            rows[0]["reach"] == true && rows[0]["label"] == REVIEW
        };
        assert!(reached(role("/SUBSCRIPTIONS/aaaa", "Owner", true), &[]));
        assert!(reached(role("/", "Owner", true), &[]));
        assert!(reached(role("/subscriptions/aaaa/resourceGroups/rg", "Contributor", true), &[]));
        // Another subscription whose ID starts the same, another group, and roles that don't open keys.
        assert!(!reached(role("/subscriptions/aaa", "Owner", true), &[]));
        assert!(!reached(role(sub, "Owner", false), &[]));
        assert!(!reached(role(sub, "Reader", true), &[]));
        assert!(!reached(role(sub, "Key Vault Secrets Officer", true), &[]));
        // Removing the role doesn't make the keys safe.
        assert!(reached(role(sub, "Reader", true), &[(sub.into(), "Owner".into())]));
    }

    #[test]
    fn only_an_enforced_block_for_the_supplier_counts() {
        let good = policy("enabled", "serviceProvider", members(INCIDENT.tenant_id));
        let b = find_block(std::slice::from_ref(&good), &INCIDENT);
        assert_eq!((b.policy.as_deref(), b.everyone, b.near.len()), (Some("Block supplier"), false, 0));
        // Report-only and off aren't blocks.
        assert!(!blocks(policy("enabledForReportingButNotEnforced", "serviceProvider", members(INCIDENT.tenant_id))));
        assert!(!blocks(policy("disabled", "serviceProvider", members(INCIDENT.tenant_id))));
        // Nor is a policy for another tenant, or for other kinds of guest.
        assert!(!blocks(policy("enabled", "serviceProvider", members(OTHER))));
        assert!(!blocks(policy("enabled", "b2bCollaborationGuest,internalGuest", members(INCIDENT.tenant_id))));
        assert!(!blocks(policy("enabled", "serviceProvider", Value::Null)));
        // The types are one comma-separated string.
        assert!(blocks(policy("enabled", "internalGuest,b2bCollaborationGuest, serviceProvider", members(&INCIDENT.tenant_id.to_uppercase()))));
        let all = find_block(&[policy("enabled", "serviceProvider", json!({ "membershipKind": "all" }))], &INCIDENT);
        assert!(all.policy.is_some() && all.everyone);
    }

    #[test]
    fn a_narrowed_policy_is_not_a_block() {
        let with = |path: &str, v: Value| {
            let mut p = policy("enabled", "serviceProvider", json!({ "membershipKind": "all" }));
            *p.pointer_mut(path).unwrap() = v;
            p
        };
        assert!(!blocks(with("/grantControls/builtInControls", json!(["mfa"]))));
        assert!(!blocks(with("/conditions/applications/includeApplications", json!([OTHER]))));
        assert!(!blocks(with("/conditions/applications/excludeApplications", json!([OTHER]))));
        assert!(!blocks(with("/conditions/clientAppTypes", json!(["browser"]))));
        assert!(!blocks(with("/conditions/locations", json!({ "includeLocations": ["All"], "excludeLocations": [OTHER] }))));
        assert!(!blocks(with("/conditions/signInRiskLevels", json!(["high"]))));
        assert!(!blocks(with("/conditions/devices", json!({ "deviceFilter": { "mode": "include", "rule": "x" } }))));
        assert!(!blocks(with("/conditions/users/excludeRoles", json!([OTHER]))));
        assert!(blocks(with("/conditions/locations", json!({ "includeLocations": ["All"], "excludeLocations": [] }))));
        // Excluding your own tenant is fine; excluding the supplier's isn't.
        let excluding = |id: &str| {
            let mut p = policy("enabled", "serviceProvider", json!({ "membershipKind": "all" }));
            p["conditions"]["users"]["excludeGuestsOrExternalUsers"] = json!({ "guestOrExternalUserTypes": "serviceProvider", "externalTenants": members(id) });
            p
        };
        assert!(blocks(excluding(OTHER)));
        assert!(!blocks(excluding(INCIDENT.tenant_id)));
        // A condition added by Microsoft later isn't ignored.
        let mut p = policy("enabled", "serviceProvider", members(INCIDENT.tenant_id));
        p["conditions"]["somethingNew"] = json!({ "mode": "x" });
        assert!(!blocks(p));
    }

    const CHROME: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36";

    fn signin(agent: &str, resource: &str, code: i64) -> Value {
        json!({ "id": "a", "createdDateTime": "2026-12-27T06:30:00Z", "homeTenantId": INCIDENT.tenant_id, "appId": INCIDENT.app_ids[0], "ipAddress": "52.147.33.x",
            "userAgent": agent, "resourceDisplayName": resource, "status": { "errorCode": code } })
    }
    fn label(v: &Value) -> &'static str {
        label_signin(v, &INCIDENT).0
    }

    #[test]
    fn sign_ins_are_labelled() {
        let arm = "Windows Azure Service Management API";
        assert_eq!(label(&signin(CHROME, arm, 0)), "Suspicious");
        assert_eq!(label(&signin("Apache-HttpClient/4.5", arm, 0)), "Likely Synnex automation");
        assert_eq!(label(&signin("Apache-HttpClient/4.5", "Azure Key Vault", 0)), "Suspicious");
        assert_eq!(label(&signin("", "Azure Key Vault", 0)), "Suspicious");
        assert_eq!(label(&signin("Mozilla/5.0 Firefox/130", arm, 0)), "Review");
        // Any error is a failed attempt.
        assert_eq!(label(&signin(CHROME, arm, 7000229)), "Failed attempt");
        assert_eq!(label(&signin(CHROME, "Azure Key Vault", 53003)), "Failed attempt");
        // The app and the address range aren't proof on their own.
        let mut mine = signin("Mozilla/5.0 Firefox/130", arm, 0);
        mine["homeTenantId"] = json!(OTHER);
        assert_eq!(label(&mine), "Review");
        // No result in the log isn't a success or a failure.
        let mut unknown = signin("Apache-HttpClient/4.5", arm, 0);
        unknown["status"] = json!({});
        assert_eq!(label(&unknown), "Review");
    }

    #[test]
    fn service_principals_match_on_app_and_address() {
        let sp = |app: &str, ip: &str| json!({ "appId": app, "ipAddress": ip, "homeTenantId": null, "status": { "errorCode": 0 } });
        assert!(signin_matches(&sp(INCIDENT.app_ids[1], "10.0.0.1"), &INCIDENT));
        assert!(signin_matches(&sp(OTHER, "160.20.47.54"), &INCIDENT));
        assert!(signin_matches(&sp(OTHER, "160.20.47.x"), &INCIDENT));
        assert!(!signin_matches(&sp(OTHER, "160.20.47.55"), &INCIDENT));
        // The shared range alone isn't a match for someone else's app.
        assert!(!signin_matches(&sp(OTHER, "52.147.33.7"), &INCIDENT));
        assert_eq!(label(&sp(INCIDENT.app_ids[1], "160.20.47.54")), "Suspicious");
        assert_eq!(label(&sp(OTHER, "160.20.47.54")), "Review");
    }

    #[test]
    fn audit_events_are_sorted_into_kinds() {
        let kind = |activity: &str, category: &str| change_kind(&Event { activity: activity.into(), category: category.into(), ..Default::default() }, &HashSet::new());
        for (a, k) in [
            ("Add user", USERS), ("Hard Delete user", USERS), ("Restore user", USERS), ("Invite external user", USERS),
            ("Add eligible member to role in PIM completed (permanent)", ROLES), ("Remove member from role", ROLES),
            ("Reset password (by admin)", CREDENTIALS), ("User registered security info", CREDENTIALS), ("Admin registered temporary access pass", CREDENTIALS),
            ("Update application \u{2013} Certificates and secrets management", APPS), ("Add service principal credentials", APPS), ("Consent to application", APPS), ("Add owner to application", APPS),
            ("Update conditional access policy", POLICIES), ("Add a partner to cross-tenant access setting", POLICIES), ("Set federation settings on domain", POLICIES), ("Add partner to company", POLICIES),
        ] {
            assert_eq!(kind(a, ""), Some(k), "{a}");
        }
        assert_eq!(kind("Add member to group", "GroupManagement"), None);
        assert_eq!(kind("Change user license", "UserManagement"), None);
        // Joining a group that holds admin roles is a role change.
        let e = Event { activity: "Add member to group".into(), target_ids: vec!["g1".into()], ..Default::default() };
        assert_eq!(change_kind(&e, &HashSet::from(["g1".to_string()])), Some(ROLES));
    }

    #[test]
    fn only_the_suppliers_changes_are_suspicious() {
        let ev = |home: &str| event(&json!({ "activityDateTime": "2026-12-28T00:00:00Z", "activityDisplayName": "Add user", "result": "success",
            "initiatedBy": { "user": { "id": "u1", "userPrincipalName": "admin@contoso.com", "homeTenantId": home, "ipAddress": "10.0.0.1" } }, "targetResources": [{ "id": "t", "userPrincipalName": "new@contoso.com" }] }));
        let none = HashSet::new();
        let row = |e: &Event, ids: &HashSet<String>| change_row(e, ids, &none, &INCIDENT).unwrap();
        assert_eq!(row(&ev(INCIDENT.tenant_id), &none)["label"], "Suspicious");
        assert_eq!(row(&ev(OTHER), &none)["label"], "Review");
        assert_eq!(row(&ev(OTHER), &HashSet::from(["u1".to_string()]))["label"], "Suspicious");
        // Anything the supplier did is listed, even a kind the report normally leaves out.
        let mut e = ev(INCIDENT.tenant_id);
        e.activity = "Change user license".into();
        assert_eq!(row(&e, &none)["kind"], "Other");
        e.by_home.clear();
        assert!(change_row(&e, &none, &none, &INCIDENT).is_none());
    }

    #[test]
    fn licences_give_the_edition() {
        let sku = |status: &str, plan: &str| json!({ "capabilityStatus": status, "servicePlans": [{ "servicePlanName": plan, "provisioningStatus": "Success" }] });
        assert_eq!(tier(&[]), Tier::Free);
        assert_eq!(tier(&[sku("Enabled", "EXCHANGE_S_STANDARD")]), Tier::Free);
        assert_eq!(tier(&[sku("Enabled", "AAD_PREMIUM")]), Tier::P1);
        assert_eq!(tier(&[sku("Enabled", "AAD_PREMIUM"), sku("Enabled", "AAD_PREMIUM_P2")]), Tier::P2);
        assert_eq!(tier(&[sku("Suspended", "AAD_PREMIUM")]), Tier::Free);
    }

    #[test]
    fn azure_operations_and_owners() {
        assert_eq!(azure_operation("Microsoft.Authorization/roleAssignments/write"), Some("Role assigned"));
        assert_eq!(azure_operation("Microsoft.Storage/storageAccounts/listKeys/action"), Some("Storage account keys read or changed"));
        assert_eq!(azure_operation("Microsoft.Compute/virtualMachines/runCommand/action"), Some("Run Command on a VM"));
        assert_eq!(azure_operation("Microsoft.Network/register/action"), Some("Resource provider registered"));
        assert_eq!(azure_operation("Microsoft.Compute/virtualMachines/start/action"), None);
        let e = |status: &str, at: &str, claims: Value| json!({ "correlationId": "c", "operationName": { "value": "Microsoft.Resources/deployments/write" }, "resourceId": "/subscriptions/x", "status": { "value": status }, "eventTimestamp": at, "caller": "a@contoso.com", "claims": claims });
        let rows = activity_rows(&[e("Succeeded", "2026-12-28T00:00:05Z", json!({})), e("Started", "2026-12-28T00:00:01Z", json!({}))], "Sub", &HashSet::new(), &INCIDENT);
        assert_eq!((rows.len(), s(&rows[0], "result"), s(&rows[0], "utc"), s(&rows[0], "label")), (1, "Succeeded".into(), "2026-12-28 00:00:01".into(), "Review".into()));
        let theirs = json!({ "http://schemas.microsoft.com/identity/claims/identityprovider": format!("https://sts.windows.net/{}/", INCIDENT.tenant_id) });
        assert_eq!(activity_rows(&[e("Succeeded", "2026-12-28T00:00:05Z", theirs)], "Sub", &HashSet::new(), &INCIDENT)[0]["label"], "Suspicious");
        // Role assignments
        let a = |kind: &str, at: &str| json!({ "properties": { "principalId": "P1", "principalType": kind, "createdOn": at, "scope": "/" } });
        let known = BTreeMap::from([("p1".to_string(), "Jo".to_string())]);
        let label = |a: Value, known: Option<&BTreeMap<String, String>>| s(&assignment_row(&a, "Sub", "Reader", known, &HashSet::new(), &INCIDENT), "label");
        assert_eq!(label(a("User", "2025-01-01T00:00:00Z"), Some(&known)), "");
        assert_eq!(label(a("User", "2026-12-28T00:00:00Z"), Some(&known)), "Review");
        assert_eq!(label(a("ForeignGroup", "2025-01-01T00:00:00Z"), Some(&known)), "Review");
        assert_eq!(label(a("User", "2025-01-01T00:00:00Z"), Some(&BTreeMap::new())), "Review");
        // A failed lookup doesn't make everyone look deleted.
        assert_eq!(label(a("User", "2025-01-01T00:00:00Z"), None), "");
    }

    #[test]
    fn root_access_is_needed_to_see_all_of_azure() {
        let a = |scope: &str, role: &str| json!({ "properties": { "scope": scope, "principalId": "me", "roleDefinitionId": format!("/providers/Microsoft.Authorization/roleDefinitions/{role}") } });
        let reader = "acdd72a7-3385-48ef-bd42-f606fba81ae7";
        assert!(sees_all_azure(&[a("/", reader)], "me", OTHER));
        assert!(!sees_all_azure(&[a("/subscriptions/x", reader)], "me", OTHER));
        assert!(!sees_all_azure(&[a("/", "other")], "me", OTHER));
        assert!(!sees_all_azure(&[a("/", reader)], "", OTHER));
    }

    #[test]
    fn the_policy_it_creates_is_a_block_and_a_nearly_right_one_can_be_fixed() {
        let b = find_block(&[block_policy(&INCIDENT)], &INCIDENT);
        assert!(b.policy.is_some() && !b.everyone && b.near.is_empty());
        // Resources left at "None", which blocks nothing.
        let mut p = policy("enabled", "serviceProvider", members(INCIDENT.tenant_id));
        p["id"] = json!("p1");
        p["conditions"]["applications"]["includeApplications"] = json!(["None"]);
        let fix = |p: &Value| find_block(std::slice::from_ref(p), &INCIDENT).fix.is_some();
        assert!(fix(&p));
        // Not for one that would also block other people, or that needs more than that.
        let with = |path: &str, v: Value| { let mut q = p.clone(); *q.pointer_mut(path).unwrap() = v; q };
        assert!(!fix(&with("/conditions/users/includeUsers", json!(["All"]))));
        assert!(!fix(&with("/conditions/users/includeGuestsOrExternalUsers/externalTenants", json!({ "membershipKind": "all" }))));
        assert!(!fix(&with("/conditions/users/includeGuestsOrExternalUsers/externalTenants/members", json!([INCIDENT.tenant_id, OTHER]))));
        assert!(!fix(&with("/grantControls/builtInControls", json!(["mfa"]))));
        assert!(!fix(&with("/conditions/locations", json!({ "includeLocations": [OTHER] }))));
    }

    #[test]
    fn roles_held_or_made_by_the_supplier_are_marked() {
        let row = |id: &str, who: &str, at: &str| assignment_row(&json!({ "id": id, "properties": { "principalId": who, "principalType": "ForeignGroup", "createdOn": at, "scope": "/x" } }), "Sub", "Owner", None, &HashSet::new(), &INCIDENT);
        let (old, new) = ("2025-01-01T00:00:00Z", "2026-12-27T08:00:00Z");
        let mut rows = [row("/a/1", OTHER, old), row("/a/2", OTHER, new), row("/a/3", "else", old), row("/a/4", "else", new)];
        let event = json!({ "operationName": { "value": "Microsoft.Authorization/roleAssignments/write" }, "resourceId": "/A/4", "httpRequest": { "clientIpAddress": INCIDENT.failed_ips[0] }, "claims": { "groups": format!("{OTHER},junk") } });
        assert_eq!(supplier_groups(&event), [OTHER]);
        mark_supplier_roles(&mut rows, &HashSet::from([OTHER.to_string()]), &roles_made(&[event], &HashSet::new(), &INCIDENT), &INCIDENT);
        assert_eq!(rows.each_ref().map(|r| (s(r, "label"), r["supplier"] == true)), [(REVIEW.into(), true), (SUSPICIOUS.into(), true), (REVIEW.into(), false), (SUSPICIOUS.into(), true)]);
    }

    #[test]
    fn ended_delegation_counts_only_when_the_group_is_known_to_be_theirs() {
        let e = Event { at: "2026-12-28T16:00:00Z".into(), activity: "Remove member from role".into(), by: "Partner Customer Delegated Admin Offline Processor".into(), target_group: OTHER.into(), result: "Success".into(), ..Default::default() };
        let mut f = facts(Tier::Free);
        f.partners = vec![json!({ "supplier": true })];
        f.ended = delegation_ended(&[e.clone(), e], &[]);
        assert_eq!((f.ended.len(), f.ended[0]["roles"].as_u64(), f.ended[0]["left"].as_u64()), (1, Some(2), Some(0)));
        let run = |f: &Facts| assess(f, &INCIDENT, now()).steps.remove(0);
        assert_eq!(run(&f).status, TODO);
        f.groups.insert(OTHER.into());
        assert_eq!(run(&f).status, REVIEW);
        // It still holds an Azure role.
        f.azure = vec![json!({ "section": "Role assignment", "supplier": true, "label": REVIEW })];
        assert_eq!(run(&f).status, TODO);
    }

    #[test]
    fn vault_logging_needs_the_audit_log() {
        let d = |log: Value| [json!({ "properties": { "logs": [log] } })];
        assert!(vault_logging(&d(json!({ "category": "AuditEvent", "enabled": true }))));
        assert!(vault_logging(&d(json!({ "categoryGroup": "allLogs", "enabled": true }))));
        assert!(!vault_logging(&d(json!({ "category": "AuditEvent", "enabled": false }))));
        assert!(!vault_logging(&[]));
    }

    const AREAS: [Area; 12] = [Area::Licence, Area::Access, Area::Policies, Area::SignIns, Area::Audit, Area::Admins, Area::Apps, Area::Mfa, Area::AzureList, Area::AzureRoles, Area::AzureActivity, Area::KeyVault];

    fn check(area: Area, status: Status) -> Check {
        Check { area, name: format!("{area:?}"), status, reason: if status == Status::Checked { String::new() } else { "It was cut off.".into() }, records: 1, oldest: String::new(), newest: String::new(), manual: String::new() }
    }
    fn facts(tier: Tier) -> Facts {
        Facts {
            tenant: "Contoso".into(), tenant_id: OTHER.into(), collected: "2026-12-29T00:00:00Z".into(), brand: "Fabrikam".into(), tier, checks: AREAS.map(|a| check(a, Status::Checked)).to_vec(),
            block: Block::default(), defaults_on: Some(false), partners: vec![], signins: vec![], changes: vec![], admins: vec![], accounts: vec![], apps: vec![],
            posture: vec![json!({ "area": "MFA enforcement", "status": "Good", "detail": "" })], policies: vec![], azure: vec![], notes: vec![], needs: vec![], saved: false, ended: vec![], groups: HashSet::new(),
        }
    }
    fn step<'a>(r: &'a Result_, name: &str) -> &'a str {
        r.steps.iter().find(|x| x.name == name).unwrap().status
    }

    #[test]
    fn a_failed_or_cut_off_check_never_gives_none_found() {
        assert_eq!(assess(&facts(Tier::P1), &INCIDENT, now()).evidence, "None found");
        for area in [Area::SignIns, Area::Audit, Area::AzureList, Area::AzureRoles, Area::AzureActivity, Area::KeyVault] {
            for status in [Some(Status::Partly), Some(Status::Couldnt), None] {
                let mut f = facts(Tier::P1);
                f.checks.retain(|c| c.area != area);
                // One good check beside it doesn't hide it.
                if let Some(st) = status {
                    f.checks.push(check(area, Status::Checked));
                    f.checks.push(check(area, st));
                }
                let r = assess(&f, &INCIDENT, now());
                assert_eq!(r.evidence, "Not checked", "{area:?} {status:?}");
                assert_eq!(r.missing.len(), 1);
            }
        }
        // Something suspicious counts whatever else is missing.
        let mut f = facts(Tier::P1);
        f.checks.clear();
        f.signins = vec![signin_row(&signin(CHROME, "Azure", 0), "Non-interactive", &INCIDENT)];
        assert_eq!(assess(&f, &INCIDENT, now()).evidence, "Suspicious");
    }

    #[test]
    fn steps_use_the_tracking_sheet_names() {
        let r = assess(&facts(Tier::P1), &INCIDENT, now());
        let names: Vec<&str> = r.steps.iter().map(|x| x.name.as_str()).collect();
        assert_eq!(names, ["Block Synnex", "Export logs", "Azure roles", "Azure activity", "Key Vault", "Users and roles", "Apps and secrets", "MFA and policies"]);
        // Nothing checked: nothing is Done.
        let mut f = facts(Tier::Unknown);
        f.checks.clear();
        f.posture.clear();
        f.defaults_on = None;
        for x in assess(&f, &INCIDENT, now()).steps {
            assert_ne!(x.status, "Done", "{}", x.name);
        }
    }

    #[test]
    fn block_step_is_done_only_with_the_policy() {
        let mut f = facts(Tier::P1);
        assert_eq!(step(&assess(&f, &INCIDENT, now()), "Block Synnex"), "Review");
        f.partners = vec![json!({ "supplier": true })];
        let r = assess(&f, &INCIDENT, now());
        assert_eq!(step(&r, "Block Synnex"), "To do");
        assert!(r.actions[0].priority == "Urgent" && r.actions[0].what.contains("Conditional Access") && r.actions[0].what.contains("Keep Fabrikam's own access"));
        assert!(r.actions[0].why.contains("MFA alone doesn't stop this"));
        f.block.policy = Some("P".into());
        assert_eq!(step(&assess(&f, &INCIDENT, now()), "Block Synnex"), "Done");
        // Covering every provider can lock you out too.
        f.block.everyone = true;
        assert!(assess(&f, &INCIDENT, now()).actions.iter().any(|a| a.why.contains("Fabrikam's own GDAP access")));
        // Roles removed instead: can't be proven.
        f.block = Block::default();
        f.changes = vec![json!({ "kind": POLICIES, "activity": "Remove partner from company", "label": "Review" })];
        assert_eq!(step(&assess(&f, &INCIDENT, now()), "Block Synnex"), "Review");
        // Security defaults rule Conditional Access out.
        f.changes.clear();
        f.defaults_on = Some(true);
        assert!(assess(&f, &INCIDENT, now()).actions[0].what.starts_with("Remove Synnex Australia's roles"));
    }

    #[test]
    fn free_tenant_exports_logs_by_hand_before_the_deadline() {
        let mut f = facts(Tier::Free);
        f.checks.retain(|c| c.area != Area::SignIns);
        f.checks.push(check(Area::SignIns, Status::Couldnt));
        let r = assess(&f, &INCIDENT, now());
        assert_eq!((r.evidence, step(&r, "Export logs")), ("Not checked", "To do"));
        let a = r.actions.iter().find(|a| a.what.starts_with("Export the sign-in logs by hand")).unwrap();
        assert_eq!((a.priority, r.steps[a.step].name.as_str()), ("Urgent", "Export logs"));
        assert!(a.why.contains("3 Jan 2027 4:45 pm AEDT"), "{}", a.why);
        assert!(r.actions[0].what.contains("Remove Synnex Australia's roles") && r.actions[0].what.contains("doesn't remove Azure roles"));
        // Saving what was read doesn't finish the step while the sign-ins are missing.
        f.saved = true;
        assert_eq!(step(&assess(&f, &INCIDENT, now()), "Export logs"), "To do");
        let mut p1 = facts(Tier::P1);
        assert_eq!(step(&assess(&p1, &INCIDENT, now()), "Export logs"), "To do");
        p1.saved = true;
        assert_eq!(step(&assess(&p1, &INCIDENT, now()), "Export logs"), "Done");
    }

    #[test]
    fn key_vault_sign_in_means_rotate_everything() {
        let mut f = facts(Tier::P1);
        assert_eq!(step(&assess(&f, &INCIDENT, now()), "Key Vault"), "Done");
        f.signins = vec![signin_row(&signin("Apache-HttpClient/4.5", "Azure Key Vault", 0), "Non-interactive", &INCIDENT)];
        let r = assess(&f, &INCIDENT, now());
        assert_eq!(step(&r, "Key Vault"), "To do");
        assert!(r.actions.iter().any(|a| a.priority == "Urgent" && a.what.contains("rotate every secret, key and certificate")));
    }

    #[test]
    fn never_says_clean_or_confirmed() {
        for tier in [Tier::Free, Tier::P1, Tier::Unknown] {
            let text = view(&facts(tier), &INCIDENT, now()).to_string().to_lowercase();
            for word in ["\"clean", " is clean", "is safe", "not affected", "\"confirmed"] {
                assert!(!text.contains(word), "{word}");
            }
        }
    }

    #[test]
    fn logs_older_than_retention_are_reported() {
        assert_eq!(expired(INCIDENT.start, 7, now()), None);
        assert!(expired(INCIDENT.start, 7, time("2027-01-04T00:00:00Z").unwrap()).unwrap().contains("7 days"));
        assert_eq!(expired(INCIDENT.start, 30, time("2027-01-04T00:00:00Z").unwrap()), None);
        assert_eq!(local("2026-12-27T05:45:00Z", &INCIDENT), "27 Dec 2026 16:45:00");
    }
}
