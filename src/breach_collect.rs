//! Supplier breach check: reads one tenant (or several), keeps the raw responses so they can
//! be saved as evidence, and hands what it found to `breach` to be judged. Read only: every
//! request is a GET, apart from `directoryObjects/getByIds`, which is a lookup.
//!
//! Each tenant runs on a private copy of its session (see `tenants`), so switching tenant
//! while it runs can't mix two customers' data.

use crate::arm::{self, ArmError, ARM};
use crate::breach::{self, Area, Block, Check, Event, Facts, Incident, Status, Tier, INCIDENT};
use crate::commands::{config_dir, remember_saved, s, Res};
use crate::graph;
use crate::reports::Run;
use crate::security;
use crate::session::{grant_for, missing_permission, quiet_permission};
use crate::state::{load_settings, AppState, Profile};
use crate::{billing, tenants, xlsx};
use chrono::{DateTime, Duration as CDuration, SecondsFormat, Utc};
use flate2::{read::GzDecoder, write::GzEncoder, Compression};
use futures_util::{stream, StreamExt};
use reqwest::Method;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, State};
use tokio::task::JoinSet;

const BETA: &str = "https://graph.microsoft.com/beta";
pub(crate) const POLICY_READ: &str = "Policy.Read.All";
/// Pages read from one query before it's cut off and marked "Partly checked".
const MAX_PAGES: usize = 300;
/// Microsoft allows few sign-in log requests at once, so only this many run together.
const LOG_LANES: usize = 4;
const SKIPPED: &str = "Azure was skipped.";
const MULTI_AZURE: &str = "Open this tenant and run it on its own.";

const HOW_SUBS: &str = "A Global Administrator can check for every subscription. Turn on temporary access on the Synnex response page, or by hand: Entra admin center > Entra ID > Properties > Access management for Azure resources > Yes, then sign out and back in, and run this again. Set it back to No afterwards, with the same account.";
const HOW_ROLES: &str = "In each subscription, open Access control (IAM) > Role assignments and look for \"Foreign Principal\", the supplier's name and anything you don't recognise. Then open Service providers for Azure Lighthouse.";
const HOW_ACTIVITY: &str = "In each subscription, open Monitor > Activity log and look for role assignments, provider registrations, new VMs, Run Command, storage keys, Key Vault changes, deployments, automation accounts and runbooks.";
const HOW_VAULT: &str = "Open Key vaults, check Diagnostic settings on each vault, and look in its logs for SecretList and SecretGet.";
const HOW_RESOURCES: &str = "Open All resources in the Azure portal, and look for storage accounts, VMs, databases, web apps, automation accounts and anything else with keys or passwords.";
const HOW_POLICIES: &str = "Open Entra ID > Conditional Access > Policies and look for a policy that is On, for Service provider users, all resources, Block access.";

/// One raw response, compressed: a big tenant's sign-in log is hundreds of megabytes.
struct Page {
    name: String,
    query: String,
    at: DateTime<Utc>,
    records: usize,
    gz: Vec<u8>,
}

/// The last single-tenant run, kept so its evidence can be saved.
struct Kept {
    id: String,
    facts: Facts,
    pages: Vec<Page>,
}
static LAST: Mutex<Option<Kept>> = Mutex::new(None);
/// The latest result for each tenant checked since the app started, for the response page.
pub(crate) static FACTS: Mutex<BTreeMap<String, Facts>> = Mutex::new(BTreeMap::new());

/// The run whose evidence can still be saved, if it was for this tenant.
pub(crate) fn last_run(tenant_id: &str) -> Option<String> {
    LAST.lock().ok()?.as_ref().filter(|k| k.facts.tenant_id.eq_ignore_ascii_case(tenant_id)).map(|k| k.id.clone())
}

fn keep_facts(f: &Facts) {
    if let Ok(mut all) = FACTS.lock() {
        all.insert(f.tenant_id.to_lowercase(), f.clone());
    }
}

/// What one paged query gave: the rows wanted from it, and how far it got.
struct Got<T> {
    rows: Vec<T>,
    records: usize,
    oldest: String,
    newest: String,
    /// Why it stopped early, if it did.
    error: Option<String>,
    /// At least one page was read, so an error means "partly".
    some: bool,
}

impl<T> Got<T> {
    fn status(&self) -> Status {
        match (&self.error, self.some) {
            (None, _) => Status::Checked,
            (Some(_), true) => Status::Partly,
            (Some(_), false) => Status::Couldnt,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Api {
    Graph,
    Azure,
}

fn iso(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn earlier(a: &str, b: &str) -> bool {
    b.is_empty() || matches!((breach::time(a), breach::time(b)), (Some(x), Some(y)) if x < y)
}
fn later(a: &str, b: &str) -> bool {
    b.is_empty() || matches!((breach::time(a), breach::time(b)), (Some(x), Some(y)) if x > y)
}

/// Graph's errors in words. `needs` is the permission or role that allows the request.
fn reason(e: &str, needs: &str) -> String {
    let l = e.to_lowercase();
    if l.contains("premium") || l.contains("aad_premium") {
        "Microsoft only allows this with Entra ID P1 or P2.".into()
    } else if missing_permission(e) || l.contains("unauthorized") || l.contains("authorization") {
        format!("The app or your account isn't allowed to read this. It needs {needs}.")
    } else {
        format!("{}.", e.trim().trim_end_matches('.'))
    }
}

/// Paging cursors are dropped from the recorded query: they mean nothing afterwards.
fn clean_query(url: &str) -> String {
    let Some((base, query)) = url.split_once('?') else { return url.to_string() };
    let keep: Vec<&str> = query.split('&').filter(|p| !p.to_lowercase().trim_start_matches("%24").trim_start_matches('$').starts_with("skiptoken")).collect();
    if keep.is_empty() { base.to_string() } else { format!("{base}?{}", keep.join("&")) }
}

struct Reader<'a> {
    app: &'a AppHandle,
    st: &'a AppState,
    run: &'a Run<'a>,
    /// Shown before progress when several tenants run.
    prefix: String,
    pages: Mutex<Vec<Page>>,
}

impl Reader<'_> {
    fn say(&self, text: impl AsRef<str>) {
        self.run.progress(format!("{}{}", self.prefix, text.as_ref()));
    }

    fn keep(&self, name: &str, query: &str, text: &str, records: usize) {
        let mut z = GzEncoder::new(Vec::new(), Compression::fast());
        let gz = z.write_all(text.as_bytes()).and_then(|_| z.finish()).unwrap_or_default();
        if let Ok(mut p) = self.pages.lock() {
            p.push(Page { name: name.into(), query: clean_query(query), at: Utc::now(), records, gz });
        }
    }

    async fn raw(&self, api: Api, url: &str, needs: &str) -> Result<String, String> {
        for attempt in 0..3u64 {
            self.run.check()?;
            let got = match api {
                Api::Graph => graph::request_raw(self.st, Method::GET, url, None, false, &[]).await.map_err(|e| (e.starts_with("Network error"), reason(&e, needs))),
                Api::Azure => arm::arm_raw(self.app, self.st, url).await.map_err(|e: ArmError| (e.0 == 0 && !e.1.contains("sign"), e.reason(needs))),
            };
            match got {
                // A dropped connection is worth another go: this can be the only chance to read it.
                Err((true, _)) if attempt < 2 => tokio::time::sleep(Duration::from_secs(2 + attempt * 3)).await,
                Err((_, e)) => return Err(e),
                Ok(t) => return Ok(t),
            }
        }
        Err("The connection kept dropping.".into())
    }

    /// A single object.
    async fn one(&self, api: Api, name: &str, path: &str, needs: &str) -> Result<Value, String> {
        let url = full(api, path);
        let text = self.raw(api, &url, needs).await?;
        let v: Value = serde_json::from_str(&text).map_err(|_| "The answer couldn't be read.".to_string())?;
        self.keep(name, &url, &text, 1);
        Ok(v)
    }

    /// Every page of a list. `pick` chooses what to keep from each record; `when` is the
    /// record's date field, for the oldest and newest returned.
    async fn list<T>(&self, api: Api, name: &str, path: &str, when: &str, needs: &str, pick: impl Fn(&Value) -> Option<T>) -> Got<T> {
        let mut g = Got { rows: vec![], records: 0, oldest: String::new(), newest: String::new(), error: None, some: false };
        let mut url = full(api, path);
        for n in 1.. {
            let text = match self.raw(api, &url, needs).await {
                Ok(t) => t,
                Err(e) => {
                    g.error = Some(if g.some { format!("Stopped after {} records: {e}", g.records) } else { e });
                    break;
                }
            };
            // An answer without a list isn't an empty list.
            let page: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
            let Some(items) = page["value"].as_array() else {
                g.error = Some("The answer couldn't be read.".into());
                break;
            };
            self.keep(name, &url, &text, items.len());
            g.some = true;
            g.records += items.len();
            for x in items {
                let at = if when.is_empty() { String::new() } else { s(x, when) };
                if !at.is_empty() {
                    if earlier(&at, &g.oldest) {
                        g.oldest = at.clone();
                    }
                    if later(&at, &g.newest) {
                        g.newest = at;
                    }
                }
                g.rows.extend(pick(x));
            }
            let next = page[if api == Api::Graph { "@odata.nextLink" } else { "nextLink" }].as_str().unwrap_or("").to_string();
            if next.is_empty() {
                break;
            }
            let host_ok = if api == Api::Graph { next.starts_with("https://graph.microsoft.com/") } else { arm::is_arm_url(&next) };
            if n >= MAX_PAGES || !host_ok || next == url {
                g.error = Some(format!("Cut off after {} records: there were more.", g.records));
                break;
            }
            if n % 5 == 0 {
                self.say(format!("{name}: {} records so far…", g.records));
            }
            url = next;
        }
        g
    }

    async fn all(&self, name: &str, path: &str, needs: &str) -> Got<Value> {
        self.list(Api::Graph, name, path, "", needs, |v| Some(v.clone())).await
    }
}

fn full(api: Api, path: &str) -> String {
    match api {
        _ if path.starts_with("https://") => path.to_string(),
        Api::Graph => format!("{}{path}", graph::GRAPH),
        Api::Azure => format!("{ARM}{path}"),
    }
}

fn check(area: Area, name: &str, status: Status, reason: impl Into<String>, manual: &str) -> Check {
    Check { area, name: name.into(), status, reason: reason.into(), records: 0, oldest: String::new(), newest: String::new(), manual: manual.into() }
}

/// One check made of several queries: only "Checked" if every one of them was.
fn joined<T>(area: Area, name: &str, manual: &str, parts: &[&Got<T>]) -> Check {
    let all: Vec<Status> = parts.iter().map(|g| g.status()).collect();
    let status = if all.iter().all(|x| *x == Status::Checked) {
        Status::Checked
    } else if all.iter().all(|x| *x == Status::Couldnt) {
        Status::Couldnt
    } else {
        Status::Partly
    };
    let mut why: Vec<String> = parts.iter().filter_map(|g| g.error.clone()).collect();
    why.sort();
    why.dedup();
    let mut c = check(area, name, status, why.join(" "), manual);
    for g in parts {
        c.records += g.records;
        if !g.oldest.is_empty() && earlier(&g.oldest, &c.oldest) {
            c.oldest = g.oldest.clone();
        }
        if !g.newest.is_empty() && later(&g.newest, &c.newest) {
            c.newest = g.newest.clone();
        }
    }
    c
}

/// Marks a check as partial, keeping any reason it already has.
fn weaken(c: &mut Check, why: &str) {
    if c.status == Status::Checked {
        c.status = Status::Partly;
    }
    c.reason = format!("{} {why}", c.reason).trim().to_string();
}

// ------------------------------------------------------------------ sign-ins

const KINDS: [(&str, &str); 3] = [("interactiveUser", "Interactive"), ("nonInteractiveUser", "Non-interactive"), ("servicePrincipal", "Service principal")];

/// One day at a time, so a big tenant's log can be read in parallel and one failure only
/// loses a day. Starts no earlier than the log can go back.
fn days(start: DateTime<Utc>, now: DateTime<Utc>) -> Vec<(DateTime<Utc>, Option<DateTime<Utc>>)> {
    let mut out = Vec::new();
    let mut from = start.max(now - CDuration::days(31));
    while from + CDuration::days(1) < now {
        out.push((from, Some(from + CDuration::days(1))));
        from += CDuration::days(1);
    }
    out.push((from, None));
    out
}

async fn sign_ins(r: &Reader<'_>, inc: &Incident, now: DateTime<Utc>) -> (Vec<Value>, Vec<Check>) {
    let start = breach::time(inc.start).unwrap_or(now);
    let needs = "AuditLog.Read.All, a role such as Reports Reader, Security Reader or Global Reader, and Entra ID P1 or P2";
    // The known apps first: quick, and the most useful if the full pass is cut off.
    let mut queries: Vec<(usize, bool, String, String)> = Vec::new();
    for app in inc.app_ids {
        for (k, (kind, words)) in KINDS.iter().enumerate() {
            queries.push((k, false, format!("Sign-ins {} app {}", words.to_lowercase(), &app[..8]), format!("createdDateTime ge {} and signInEventTypes/any(t: t eq '{kind}') and appId eq '{app}'", iso(start))));
        }
    }
    for (from, to) in days(start, now) {
        for (k, (kind, words)) in KINDS.iter().enumerate() {
            let end = to.map(|t| format!(" and createdDateTime lt {}", iso(t))).unwrap_or_default();
            queries.push((k, true, format!("Sign-ins {} {}", words.to_lowercase(), from.format("%Y-%m-%d")), format!("createdDateTime ge {}{end} and signInEventTypes/any(t: t eq '{kind}')", iso(from))));
        }
    }
    let mut running = stream::iter(queries.into_iter().map(|(k, everything, name, filter)| async move {
        let path = format!("{BETA}/auditLogs/signIns?$filter={}&$top=999", urlencoding::encode(&filter));
        let g = r.list(Api::Graph, &name, &path, "createdDateTime", needs, |v| breach::signin_matches(v, inc).then(|| breach::signin_row(v, KINDS[k].1, inc))).await;
        (k, everything, g)
    }))
    .buffer_unordered(LOG_LANES);
    let mut done: Vec<(usize, bool, Got<Value>)> = Vec::new();
    while let Some(x) = running.next().await {
        done.push(x);
    }
    drop(running);

    let manual = "Open Entra ID > Monitoring & health > Sign-in logs, look at each user and service principal tab, and download them.";
    let mut checks: Vec<Check> = KINDS
        .iter()
        .enumerate()
        .map(|(k, (_, words))| {
            let mut c = joined(Area::SignIns, &format!("Sign-ins: {}", words.to_lowercase()), manual, &done.iter().filter(|d| d.0 == k).map(|d| &d.2).collect::<Vec<_>>());
            // Only the full pass counts towards the total: the app pass reads the same records again.
            c.records = done.iter().filter(|d| d.0 == k && d.1).map(|d| d.2.records).sum();
            c
        })
        .collect();
    gap_in_log(&mut checks, start);
    let mut seen = HashSet::new();
    let mut rows: Vec<Value> = done.into_iter().flat_map(|d| d.2.rows).filter(|x| s(x, "id").is_empty() || seen.insert(s(x, "id"))).collect();
    let rank = |v: &Value| [breach::SUSPICIOUS, breach::REVIEW].iter().position(|l| s(v, "label") == *l).unwrap_or(2);
    rows.sort_by_key(|x| (rank(x), breach::time(&s(x, "at"))));
    (rows, checks)
}

/// A log that came back empty, or that starts well after the incident, may not cover it.
fn gap_in_log(checks: &mut [Check], start: DateTime<Utc>) {
    if checks.iter().any(|c| c.status == Status::Couldnt) {
        return; // Already says why.
    }
    let oldest = checks.iter().filter_map(|c| breach::time(&c.oldest)).min();
    let why = match oldest {
        None => "The log came back empty, which doesn't show that nothing happened. Logging may not have been on.".to_string(),
        Some(t) if t > start + CDuration::days(1) => format!("The oldest record is from {} UTC, so the log may not go back to the incident.", t.format("%Y-%m-%d %H:%M")),
        _ => return,
    };
    for c in checks {
        weaken(c, &why);
    }
}

// ------------------------------------------------------------------ Azure

#[derive(Default)]
struct Azure {
    /// The supplier's own groups, seen in its accounts' tokens.
    groups: HashSet<String>,
    rows: Vec<Value>,
    checks: Vec<Check>,
}

fn azure_skipped(why: &str) -> Azure {
    let checks = [
        (Area::AzureList, "Azure subscriptions", HOW_SUBS),
        (Area::AzureRoles, "Azure role assignments and Lighthouse", HOW_ROLES),
        (Area::AzureActivity, "Azure activity log", HOW_ACTIVITY),
        (Area::KeyVault, "Key Vaults", HOW_VAULT),
        (Area::AzureResources, "Azure resources with keys", HOW_RESOURCES),
    ];
    Azure { groups: HashSet::new(), rows: vec![], checks: checks.map(|(a, n, how)| check(a, n, Status::Couldnt, why, how)).to_vec() }
}

/// What was read from one subscription, before accounts are matched to the sign-ins.
struct Sub {
    name: String,
    roles: Got<Value>,
    role_names: HashMap<String, String>,
    lighthouse: Vec<(String, Value)>,
    lighthouse_check: Check,
    activity: Got<Value>,
    vaults: Vec<Value>,
    vault_check: Check,
    keyed: Got<Value>,
}

async fn subscription(r: &Reader<'_>, sub: Value, inc: &Incident, now: DateTime<Utc>) -> Sub {
    let id = s(&sub, "subscriptionId");
    let name = [s(&sub, "displayName"), id.clone()].into_iter().find(|x| !x.is_empty()).unwrap_or_default();
    let base = format!("/subscriptions/{id}");
    let needs = "the Reader role on the subscription";
    r.say(format!("Azure subscription {name}…"));
    let every = |v: &Value| Some(v.clone());
    let range = format!("eventTimestamp ge '{}' and eventTimestamp le '{}'", inc.azure_start, iso(now));
    let (p_roles, p_defs) = (format!("{base}/providers/Microsoft.Authorization/roleAssignments?api-version=2022-04-01"), format!("{base}/providers/Microsoft.Authorization/roleDefinitions?api-version=2022-04-01"));
    let (p_activity, p_vaults) = (format!("{base}/providers/Microsoft.Insights/eventtypes/management/values?api-version=2015-04-01&$filter={}", urlencoding::encode(&range)), format!("{base}/providers/Microsoft.KeyVault/vaults?api-version=2024-11-01"));
    let p_groups = format!("{base}/resourcegroups?api-version=2021-04-01");
    let p_resources = format!("{base}/resources?api-version=2021-04-01");
    let n = |what: &str| format!("Azure {name} {what}");
    let n_resources = n("resources");
    let (n_roles, n_defs, n_activity, n_vaults, n_groups) = (n("role assignments"), n("role definitions"), n("activity log"), n("key vaults"), n("resource groups"));
    let (roles, defs, activity, vaults, groups, keyed) = tokio::join!(
        r.list(Api::Azure, &n_roles, &p_roles, "", needs, every),
        r.list(Api::Azure, &n_defs, &p_defs, "", needs, every),
        r.list(Api::Azure, &n_activity, &p_activity, "eventTimestamp", needs, |v| {
            // Routine events are kept too, but only who did them: the supplier's accounts
            // aren't known until the sign-ins have been read.
            let theirs = breach::azure_by_supplier(v, &HashSet::new(), inc);
            let op = json!({ "value": v["operationName"]["value"] });
            let oid = v["claims"].as_object().into_iter().flatten().find(|(k, _)| k.ends_with("objectidentifier")).map(|(k, x)| json!({ k.as_str(): x })).unwrap_or(Value::Null);
            Some(json!({ "correlationId": v["correlationId"], "operationName": op, "authorization": { "action": v["authorization"]["action"] }, "resourceId": v["resourceId"], "status": { "value": v["status"]["value"] },
                "eventTimestamp": v["eventTimestamp"], "caller": v["caller"], "httpRequest": { "clientIpAddress": v["httpRequest"]["clientIpAddress"] }, "claims": oid, "supplier": theirs, "groups": if theirs { breach::supplier_groups(v) } else { vec![] } }))
        }),
        r.list(Api::Azure, &n_vaults, &p_vaults, "", needs, every),
        r.list(Api::Azure, &n_groups, &p_groups, "", needs, every),
        r.list(Api::Azure, &n_resources, &p_resources, "", needs, |v| breach::key_row(v, &name)),
    );
    let role_names = defs.rows.iter().map(|d| (last_part(&s(d, "id")), s(&d["properties"], "roleName"))).collect();

    // Azure Lighthouse can be given on the subscription or on single resource groups.
    let mut scopes = vec![base.clone()];
    scopes.extend(groups.rows.iter().map(|g| s(g, "id")).filter(|x| x.starts_with("/subscriptions/")));
    let mut found = stream::iter(scopes.into_iter().map(|scope| {
        let name = format!("Azure Lighthouse {scope}");
        async move {
            let g = r.list(Api::Azure, &name, &format!("{scope}/providers/Microsoft.ManagedServices/registrationAssignments?$expandRegistrationDefinition=true&api-version=2022-10-01"), "", needs, |v| Some(v.clone())).await;
            (scope, g)
        }
    }))
    .buffer_unordered(4);
    let (mut lighthouse, mut parts) = (Vec::new(), Vec::new());
    let mut seen = HashSet::new();
    while let Some((scope, mut g)) = found.next().await {
        for a in std::mem::take(&mut g.rows) {
            if seen.insert(s(&a, "id").to_lowercase()) {
                lighthouse.push((scope.clone(), a));
            }
        }
        parts.push(g);
    }
    drop(found);
    let mut lighthouse_check = joined(Area::AzureRoles, &format!("Azure Lighthouse: {name}"), HOW_ROLES, &parts.iter().collect::<Vec<_>>());
    if let Some(e) = &groups.error {
        weaken(&mut lighthouse_check, &format!("Not every resource group could be listed: {e}"));
    }

    // Whether each vault records who reads its secrets
    let mut vault_check = joined(Area::KeyVault, &format!("Key Vaults: {name}"), HOW_VAULT, &[&vaults]);
    let mut logs = stream::iter(vaults.rows.clone().into_iter().map(|v| {
        let id = s(&v, "id");
        let label = format!("Azure Key Vault diagnostics {}", s(&v, "name"));
        async move {
            let g = r.list(Api::Azure, &label, &format!("{id}/providers/Microsoft.Insights/diagnosticSettings?api-version=2021-05-01-preview"), "", needs, |v| Some(v.clone())).await;
            (v, g)
        }
    }))
    .buffer_unordered(4);
    let mut vault_rows = Vec::new();
    while let Some((v, g)) = logs.next().await {
        let (result, why) = match &g.error {
            Some(e) => {
                weaken(&mut vault_check, &format!("Logging on {} couldn't be read: {e}", s(&v, "name")));
                (Status::Couldnt.text(), e.clone())
            }
            None if breach::vault_logging(&g.rows) => ("Logging on", "Review the vault's logs since the incident for SecretList and SecretGet.".to_string()),
            None => ("Logging off", "Nothing records who read its secrets.".to_string()),
        };
        vault_rows.push(json!({ "section": "Key Vault", "subscription": name, "at": "", "local": "", "utc": "", "what": s(&v, "name"), "detail": s(&v, "location"), "who": "", "target": s(&v, "id"), "ip": "", "result": result, "label": breach::REVIEW, "why": why }));
    }
    drop(logs);
    Sub { name, roles, role_names, lighthouse, lighthouse_check, activity, vaults: vault_rows, vault_check, keyed }
}

fn last_part(id: &str) -> String {
    id.rsplit('/').next().unwrap_or("").to_lowercase()
}

/// Names for principals still in the tenant. Err when the lookup failed.
async fn principals(r: &Reader<'_>, ids: Vec<String>) -> Result<BTreeMap<String, String>, String> {
    let mut out = BTreeMap::new();
    for chunk in ids.chunks(900) {
        r.run.check()?;
        let body = json!({ "ids": chunk });
        let text = graph::request_raw(r.st, Method::POST, "/directoryObjects/getByIds", Some(&body), false, &[]).await.map_err(|e| reason(&e, "Directory.Read.All"))?;
        let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        let list = v["value"].as_array().ok_or("The answer couldn't be read.")?;
        r.keep("Accounts holding Azure roles", "POST https://graph.microsoft.com/v1.0/directoryObjects/getByIds", &text, list.len());
        for o in list {
            let name = [s(o, "userPrincipalName"), s(o, "displayName"), s(o, "id")].into_iter().find(|x| !x.is_empty()).unwrap_or_default();
            out.insert(s(o, "id").to_lowercase(), name);
        }
    }
    Ok(out)
}

struct AzureRead {
    list: Check,
    subs: Vec<Sub>,
    known: Result<BTreeMap<String, String>, String>,
    managed: Vec<Value>,
}

/// Since when this account has had a role at the root of Azure, or None if it has none.
async fn root_access(r: &Reader<'_>, me: &str, tenant: &str) -> Option<DateTime<Utc>> {
    let path = format!("/providers/Microsoft.Authorization/roleAssignments?api-version=2022-04-01&$filter={}", urlencoding::encode(&format!("principalId eq '{me}'")));
    let g = r.list(Api::Azure, "Azure roles at the root", &path, "", "a role at the root of Azure", |v| Some(v.clone())).await;
    g.rows.iter().filter(|a| breach::sees_all_azure(std::slice::from_ref(a), me, tenant)).filter_map(|a| breach::time(&s(&a["properties"], "createdOn"))).min()
}

async fn azure_read(r: &Reader<'_>, me: &str, tenant: &str, inc: &Incident, now: DateTime<Utc>) -> Result<AzureRead, String> {
    let g = r.list(Api::Azure, "Azure subscriptions", "/subscriptions?api-version=2022-12-01", "", "a role on the subscriptions", |v| Some(v.clone())).await;
    let mut list = joined(Area::AzureList, "Azure subscriptions", HOW_SUBS, &[&g]);
    let seen = g.rows.len();
    // Subscriptions of other tenants that this one manages aren't this customer's.
    let rows: Vec<Value> = g.rows.into_iter().filter(|x| s(x, "tenantId").is_empty() || s(x, "tenantId").eq_ignore_ascii_case(tenant)).collect();
    if rows.is_empty() {
        if let Some(e) = g.error {
            return Err(e);
        }
        // An empty list only means there's no Azure when the account can see all of it.
        return match root_access(r, me, tenant).await {
            Some(since) if since < now - CDuration::minutes(10) => {
                list.reason = "This account can see all of Azure in this tenant, and there are no subscriptions.".into();
                Ok(AzureRead { list, subs: vec![], known: Ok(BTreeMap::new()), managed: vec![] })
            }
            Some(_) => Err("No subscriptions are visible yet, but access to all of Azure was only just turned on. Run this again in 10 minutes.".into()),
            None if seen > 0 => Err("Only subscriptions belonging to other tenants are visible to this account. That doesn't mean the tenant has no Azure.".into()),
            None => Err("None visible to this account. That doesn't mean the tenant has no Azure.".into()),
        };
    }
    let mut running = stream::iter(rows.clone().into_iter().map(|x| subscription(r, x, inc, now))).buffer_unordered(3);
    let mut subs = Vec::new();
    while let Some(x) = running.next().await {
        subs.push(x);
    }
    drop(running);
    subs.sort_by_key(|x| x.name.to_lowercase());
    if !subs.iter().any(|x| breach::sees_all_azure(&x.roles.rows, me, tenant)) {
        weaken(&mut list, &format!("{} visible, but this account has no role at the root of Azure, so there may be others it can't see.", if rows.len() == 1 { "1 subscription is".to_string() } else { format!("{} subscriptions are", rows.len()) }));
    }
    let ids: HashSet<String> = subs.iter().flat_map(|x| x.roles.rows.iter()).map(|a| s(&a["properties"], "principalId")).filter(|x| crate::commands::is_guid(x)).collect();
    let known = principals(r, ids.into_iter().collect()).await;
    let managed = rows
        .iter()
        .flat_map(|x| x["managedByTenants"].as_array().into_iter().flatten().map(move |t| (s(x, "displayName"), s(t, "tenantId"))))
        .filter(|(_, t)| t.eq_ignore_ascii_case(inc.tenant_id))
        .map(|(name, t)| (name, json!({ "id": "", "properties": { "registrationDefinition": { "properties": { "managedByTenantId": t, "registrationDefinitionName": "Listed on the subscription as a managing tenant" } } } })))
        .map(|(name, a)| breach::lighthouse_row(&a, &name, "", inc))
        .collect();
    Ok(AzureRead { list, subs, known, managed })
}

/// Turns what was read from Azure into rows, now that the supplier's accounts are known.
fn azure_rows(a: AzureRead, ids: &HashSet<String>, known_groups: &HashSet<String>, inc: &Incident) -> Azure {
    let mut out = Azure { rows: vec![], checks: vec![a.list], groups: HashSet::new() };
    if a.subs.is_empty() {
        // Only reached when the account can see all of Azure and there's nothing in it.
        for (area, name) in [(Area::AzureRoles, "Azure role assignments and Lighthouse"), (Area::AzureActivity, "Azure activity log"), (Area::KeyVault, "Key Vaults"), (Area::AzureResources, "Azure resources with keys")] {
            out.checks.push(check(area, name, Status::Checked, "There are no Azure subscriptions.", ""));
        }
    }
    let mut seen = HashSet::new();
    let mut made = HashSet::new();
    for x in &a.subs {
        out.groups.extend(x.activity.rows.iter().flat_map(|e| e["groups"].as_array().into_iter().flatten()).filter_map(|g| g.as_str().map(String::from)));
        made.extend(breach::roles_made(&x.activity.rows, ids, inc));
    }
    out.groups.extend(known_groups.iter().cloned());
    for x in a.subs {
        let mut c = joined(Area::AzureRoles, &format!("Azure role assignments: {}", x.name), HOW_ROLES, &[&x.roles]);
        if let Err(e) = &a.known {
            weaken(&mut c, &format!("The accounts holding the roles couldn't be looked up: {e}"));
        }
        out.checks.extend([c, x.lighthouse_check, joined(Area::AzureActivity, &format!("Azure activity log: {}", x.name), HOW_ACTIVITY, &[&x.activity]), x.vault_check, joined(Area::AzureResources, &format!("Azure resources with keys: {}", x.name), HOW_RESOURCES, &[&x.keyed])]);
        for r in &x.roles.rows {
            // Inherited roles come back with every subscription: one row is enough.
            if seen.insert(s(r, "id").to_lowercase()) {
                let id = last_part(&s(&r["properties"], "roleDefinitionId"));
                let role = x.role_names.get(&id).cloned().unwrap_or(id);
                out.rows.push(breach::assignment_row(r, &x.name, &role, a.known.as_ref().ok(), ids, inc));
            }
        }
        let theirs = x.lighthouse.iter().map(|(scope, l)| breach::lighthouse_row(l, &x.name, scope, inc)).collect::<Vec<_>>();
        // The subscription's own list of managing tenants backs up the Lighthouse one.
        if !theirs.iter().any(|t| t["supplier"] == true) {
            out.rows.extend(a.managed.iter().filter(|m| s(m, "subscription") == x.name).cloned());
        }
        out.rows.extend(theirs);
        out.rows.extend(breach::activity_rows(&x.activity.rows, &x.name, ids, inc));
        out.rows.extend(x.vaults);
        out.rows.extend(x.keyed.rows);
    }
    breach::mark_supplier_roles(&mut out.rows, &out.groups, &made, inc);
    let rank = |v: &Value| [breach::SUSPICIOUS, breach::REVIEW].iter().position(|l| s(v, "label") == *l).unwrap_or(2);
    out.rows.sort_by_key(|r| (rank(r), s(r, "section"), breach::time(&s(r, "at"))));
    out
}

// ------------------------------------------------------------------ one tenant

/// Secrets and certificates on an app that start after the incident did.
fn new_credentials(a: &Value, start: DateTime<Utc>) -> usize {
    ["passwordCredentials", "keyCredentials"].iter().flat_map(|k| a[*k].as_array().into_iter().flatten()).filter(|c| breach::time(&s(c, "startDateTime")).is_some_and(|t| t >= start)).count()
}

async fn collect(r: &Reader<'_>, brand: &str, azure: Result<(), String>) -> Res<Facts> {
    let inc = &INCIDENT;
    let now = Utc::now();
    let start = breach::time(inc.start).ok_or("The incident's start date can't be read")?;
    let who = r.st.who().await;
    let policy_scope = quiet_permission(r.st, POLICY_READ).await;
    let policy_needs = format!("the {POLICY_READ} permission and a role such as Security Reader or Global Reader");
    let directory = "Directory.Read.All and a role such as Global Reader";
    let every_event = |v: &Value| Some(breach::event(v));
    let audit_path = format!("/auditLogs/directoryAudits?$filter={}&$top=999", urlencoding::encode(&format!("activityDateTime ge {}", inc.start)));
    r.say("Reading sign-ins, the audit log, policies, roles, apps and Azure…");

    let entra = async {
        tokio::join!(
            r.all("Licences", "/subscribedSkus", directory),
            r.all("Cross-tenant partners", "/policies/crossTenantAccessPolicy/partners", &policy_needs),
            r.all("Subscriptions", "/directory/subscriptions", directory),
            r.all("Conditional Access policies", "/identity/conditionalAccess/policies", &policy_needs),
            r.one(Api::Graph, "Security defaults", "/policies/identitySecurityDefaultsEnforcementPolicy", &policy_needs),
            r.list(Api::Graph, "Audit log", &audit_path, "activityDateTime", "AuditLog.Read.All and a role such as Reports Reader, Security Reader or Global Reader", every_event),
            r.all("Role assignments", "/roleManagement/directory/roleAssignments?$expand=principal", directory),
            r.all("Role definitions", "/roleManagement/directory/roleDefinitions", directory),
            r.all("Role-assignable groups", "/groups?$filter=isAssignableToRole%20eq%20true&$select=id,displayName,createdDateTime&$top=999", directory),
            r.all("Users", "/users?$select=id,displayName,userPrincipalName,accountEnabled,userType,createdDateTime,assignedLicenses&$top=999", directory),
            r.all("App registrations", "/applications?$select=id,appId,displayName,createdDateTime,passwordCredentials,keyCredentials&$top=999", directory),
            r.all("Enterprise apps", "/servicePrincipals?$top=999", directory),
            r.all("MFA registration", "/reports/authenticationMethods/userRegistrationDetails?$top=999", "Entra ID P1 or P2 and a role such as Reports Reader or Global Reader"),
            r.one(Api::Graph, "Signed-in account", "/me?$select=id", directory),
            r.all("Eligible roles", "/roleManagement/directory/roleEligibilitySchedules?$expand=principal", "the RoleEligibilitySchedule.Read.Directory permission, which this app doesn't ask for"),
        )
    };
    let azure_part = async {
        match &azure {
            Err(why) => Err(why.clone()),
            Ok(()) => {
                let me = r.st.session.lock().await.as_ref().and_then(|x| x.arm.as_ref()).map(|t| oid(&t.access_token)).unwrap_or_default();
                azure_read(r, &me, &who.tenant_id, inc, now).await
            }
        }
    };
    // Boxed: this is a lot of work in one future.
    let (entra, (signins, signin_checks), azure_got) = tokio::join!(Box::pin(entra), Box::pin(sign_ins(r, inc, now)), Box::pin(azure_part));
    r.run.check()?;
    let (skus, partners, subs, policies, defaults, audit, roles, role_defs, role_groups, users, apps, sps, mfa, _me, eligible) = entra;

    let mut checks: Vec<Check> = Vec::new();
    let mut notes: Vec<String> = Vec::new();

    // Licence
    checks.push(joined(Area::Licence, "Licence (Entra ID edition)", "Open Entra ID > Overview and read the licence on the page.", &[&skus]));
    let found = breach::tier(&skus.rows);
    // Not finding P1 only means Free when every licence was read.
    let tier = if skus.error.is_none() || found == Tier::P2 { found } else { Tier::Unknown };

    // Sign-ins and audit log, against how long they're kept
    checks.extend(signin_checks);
    checks.push(joined(Area::Audit, "Audit log", "Open Entra ID > Monitoring & health > Audit logs and download them.", &[&audit]));
    let expired = breach::expired(inc.start, tier.days(), now);
    for c in checks.iter_mut().filter(|c| c.area == Area::SignIns || c.area == Area::Audit) {
        if let Some(e) = expired.as_deref().filter(|_| c.status != Status::Couldnt) {
            weaken(c, e);
        }
        if c.area == Area::Audit && c.records == 0 && c.status == Status::Checked {
            weaken(c, "The log came back empty, which doesn't show that nothing happened.");
        }
    }

    // Supplier access
    checks.push(joined(Area::Access, "Cross-tenant partner entries", "Open Entra ID > External Identities > Cross-tenant access settings > Organizational settings.", &[&partners]));
    checks.push(joined(Area::Access, "Licences bought through a partner", "Open Microsoft 365 admin center > Billing > Your products.", &[&subs]));
    checks.push(check(Area::Access, "GDAP partners, roles and expiry dates", Status::Couldnt, "Microsoft has no way for an app to read this from the customer's side.", "Open Microsoft 365 admin center > Settings > Partner relationships."));
    let mut partner_rows = Vec::new();
    let is_supplier = |id: &str| id.eq_ignore_ascii_case(inc.tenant_id);
    for p in partners.rows.iter().filter(|p| p["isServiceProvider"] == true || is_supplier(&s(p, "tenantId"))) {
        let id = s(p, "tenantId");
        let name = if is_supplier(&id) { inc.supplier.to_string() } else { billing::tenant_name(r.st, &id).await.unwrap_or_else(|| format!("tenant {id}")) };
        partner_rows.push(json!({ "source": "Cross-tenant access entry", "partner": name, "tenantId": id, "supplier": is_supplier(&id),
            "detail": format!("Service provider: {}. Trusts its MFA: {}.", if p["isServiceProvider"] == true { "yes" } else { "no" }, match p["inboundTrust"]["isMfaAccepted"].as_bool() { Some(true) => "yes", Some(false) => "no", None => "tenant default" }),
            "why": "Not proof of current access: check Partner relationships." }));
    }
    let sellers = billing::partner_names(r.st, &subs.rows, &who.tenant_id).await;
    for (id, name) in &sellers {
        let mine: Vec<&Value> = subs.rows.iter().filter(|x| s(x, "ownerTenantId").eq_ignore_ascii_case(id)).collect();
        let mut products: Vec<String> = mine.iter().map(|x| s(x, "skuPartNumber")).collect();
        products.sort();
        products.dedup();
        partner_rows.push(json!({ "source": "Licences bought through", "partner": if is_supplier(id) { inc.supplier.to_string() } else { name.clone() }, "tenantId": id, "supplier": is_supplier(id),
            "detail": format!("{} subscription{}: {}", mine.len(), if mine.len() == 1 { "" } else { "s" }, products.join(", ")), "why": "A licence reseller often has GDAP access too." }));
    }
    partner_rows.sort_by_key(|p| (p["supplier"] != true, s(p, "partner").to_lowercase()));

    // Is the supplier blocked?
    checks.push(joined(Area::Policies, "Conditional Access policies", HOW_POLICIES, &[&policies]));
    let block = if policies.some { breach::find_block(&policies.rows, inc) } else { Block::default() };
    let defaults_on = defaults.as_ref().ok().and_then(|d| d["isEnabled"].as_bool());
    let mut c = check(Area::Policies, "Security defaults", if defaults_on.is_some() { Status::Checked } else { Status::Couldnt }, defaults.as_ref().err().cloned().unwrap_or_default(), "Open Entra ID > Overview > Properties > Manage security defaults.");
    c.records = defaults_on.is_some() as usize;
    checks.push(c);

    // Changes
    let ids: HashSet<String> = signins.iter().filter(|x| x["home"] == true).flat_map(|x| [s(x, "userId"), s(x, "user")]).filter(|x| !x.is_empty()).collect();
    let group_ids: HashSet<String> = role_groups.rows.iter().map(|g| s(g, "id")).collect();
    let events: &Vec<Event> = &audit.rows;
    let mut changes: Vec<Value> = events.iter().filter_map(|e| breach::change_row(e, &ids, &group_ids, inc)).collect();
    changes.sort_by_key(|x| (s(x, "label") != breach::SUSPICIOUS, breach::time(&s(x, "at"))));

    // Admins
    let created = |v: &Value| breach::time(&s(v, "createdDateTime"));
    let is_new = |v: &Value| created(v).is_some_and(|t| t >= start);
    let new_ids: HashSet<String> = users.rows.iter().chain(&sps.rows).chain(&role_groups.rows).filter(|x| is_new(x)).map(|x| s(x, "id")).collect();
    let role_name: HashMap<String, String> = role_defs.rows.iter().map(|d| (s(d, "id"), s(d, "displayName"))).collect();
    checks.push(joined(Area::Admins, "Admin role holders", "Open Entra ID > Roles & admins and check who holds each role.", &[&roles, &role_defs]));
    checks.push(joined(Area::Admins, "Groups that can hold admin roles", "Open Entra ID > Groups and filter by \"Microsoft Entra roles can be assigned\".", &[&role_groups]));
    checks.push(joined(Area::Admins, "Accounts", "Open Entra ID > Users and sort by creation time.", &[&users]));
    let mut admins: Vec<Value> = Vec::new();
    let admin = |a: &Value, how: &str| {
        let p = &a["principal"];
        let id = s(a, "principalId");
        let kind = match s(p, "@odata.type").as_str() { "#microsoft.graph.user" => "User", "#microsoft.graph.group" => "Group", "#microsoft.graph.servicePrincipal" => "App", _ => "Unknown" };
        let mut why = Vec::new();
        if new_ids.contains(&id) {
            why.push("Created since the incident.");
        }
        if p.is_null() {
            why.push("The account behind this role couldn't be found.");
        }
        let label = if ids.contains(&id) { breach::SUSPICIOUS } else if why.is_empty() { "" } else { breach::REVIEW };
        let role = role_name.get(&s(a, "roleDefinitionId")).cloned().unwrap_or_else(|| s(a, "roleDefinitionId"));
        let scope = s(a, "directoryScopeId");
        let name = if s(p, "displayName").is_empty() { id.clone() } else { s(p, "displayName") };
        json!({ "name": name, "account": s(p, "userPrincipalName"), "kind": kind, "role": role, "how": how, "scope": if scope == "/" { String::new() } else { scope }, "id": id, "label": label, "why": why.join(" ") })
    };
    admins.extend(roles.rows.iter().map(|a| admin(a, "Assigned")));
    if tier == Tier::P2 || eligible.some {
        checks.push(joined(Area::Admins, "Eligible admins (PIM)", "Open Entra ID > Roles & admins, choose a role, and look at Eligible assignments.", &[&eligible]));
        admins.extend(eligible.rows.iter().map(|a| admin(a, "Eligible (PIM)")));
    }
    // People who hold a role through a group
    let holders: Vec<(String, String, String)> = {
        let mut seen = HashSet::new();
        admins.iter().filter(|a| s(a, "kind") == "Group").filter(|a| seen.insert((s(a, "id"), s(a, "role")))).map(|a| (s(a, "id"), s(a, "name"), s(a, "role"))).collect()
    };
    let groups: HashSet<String> = holders.iter().map(|h| h.0.clone()).collect();
    let mut members: HashMap<String, Got<Value>> = HashMap::new();
    for g in &groups {
        members.insert(g.clone(), r.all("Members of an admin group", &format!("/groups/{}/transitiveMembers?$select=id,displayName,userPrincipalName&$top=999", graph::seg(g)), directory).await);
    }
    if !members.is_empty() {
        checks.push(joined(Area::Admins, "Members of admin groups", "Open Entra ID > Groups and check the members of each group that holds a role.", &members.values().collect::<Vec<_>>()));
    }
    for (gid, gname, role) in &holders {
        for m in members.get(gid).map(|g| g.rows.as_slice()).unwrap_or_default() {
            let row = json!({ "principal": m, "principalId": s(m, "id"), "roleDefinitionId": role });
            admins.push(admin(&row, &format!("Through the group {gname}")));
        }
    }
    admins.sort_by_key(|a| (s(a, "label").is_empty(), s(a, "role"), s(a, "name").to_lowercase()));
    let accounts: Vec<Value> = users
        .rows
        .iter()
        .filter(|u| is_new(u))
        .map(|u| json!({ "name": s(u, "displayName"), "account": s(u, "userPrincipalName"), "kind": if s(u, "userType") == "Guest" { "Guest" } else { "Member" }, "enabled": u["accountEnabled"], "utc": breach::utc(&s(u, "createdDateTime")), "local": breach::local(&s(u, "createdDateTime"), inc),
            "admin": admins.iter().any(|a| s(a, "id") == s(u, "id")) }))
        .collect();

    // Apps
    checks.push(joined(Area::Apps, "App registrations", "Open Entra ID > App registrations > All applications, and check Certificates & secrets on new ones.", &[&apps]));
    let mut sp_check = joined(Area::Apps, "Enterprise apps", "Open Entra ID > Enterprise apps > All applications and sort by Created on.", &[&sps]);
    if sps.some && sps.rows.iter().any(|x| s(x, "createdDateTime").is_empty()) {
        weaken(&mut sp_check, "Microsoft didn't give a creation date for some apps. New ones still show in the audit log.");
    }
    checks.push(sp_check);
    let mut app_rows = Vec::new();
    for (kind, list) in [("App registration", &apps.rows), ("Enterprise app", &sps.rows)] {
        for a in list {
            let theirs = s(a, "appOwnerOrganizationId").eq_ignore_ascii_case(inc.tenant_id) || inc.app_ids.iter().any(|x| x.eq_ignore_ascii_case(&s(a, "appId")));
            let (new, creds) = (is_new(a), new_credentials(a, start));
            let mut why = Vec::new();
            if theirs {
                why.push(format!("Belongs to {}.", inc.supplier));
            }
            if new {
                why.push("Created since the incident.".into());
            }
            if creds > 0 {
                why.push(format!("{creds} secret{} or certificate{} added since the incident.", if creds == 1 { "" } else { "s" }, if creds == 1 { "" } else { "s" }));
            }
            if !why.is_empty() {
                app_rows.push(json!({ "kind": kind, "name": s(a, "displayName"), "appId": s(a, "appId"), "utc": breach::utc(&s(a, "createdDateTime")), "local": breach::local(&s(a, "createdDateTime"), inc), "label": breach::REVIEW, "why": why.join(" ") }));
            }
        }
    }
    notes.push("A secret's start date can be set by whoever adds it, so the audit log is the better record of when one was added.".into());

    r.run.check()?;
    // MFA, with the security report's own logic
    checks.push(joined(Area::Mfa, "MFA registration", "Open Entra ID > Authentication methods > User registration details.", &[&mfa]));
    let ca = policies.error.is_none().then_some(policies.rows.as_slice());
    let mut posture = vec![security::enforcement_finding(defaults_on, ca)];
    if mfa.error.is_none() && users.error.is_none() {
        let people: Vec<&Value> = users.rows.iter().filter(|u| s(u, "userType") != "Guest" && u["accountEnabled"] == true).collect();
        let by_id: HashMap<String, &Value> = mfa.rows.iter().map(|x| (s(x, "id"), x)).collect();
        posture.push(security::registration_finding(&people, &by_id).0);
    } else {
        posture.push(json!({ "area": "MFA registration", "status": "Couldn't check", "detail": mfa.error.clone().or(users.error.clone()).unwrap_or_default() }));
    }
    if let Some(on) = defaults_on {
        posture.push(json!({ "area": "Security defaults", "status": "Good", "detail": if on { "On" } else { "Off. That's normal when Conditional Access is used" } }));
    }

    // Azure
    let learned = crate::respond::known_groups(r.app);
    let mut azure = match azure_got {
        Ok(a) => azure_rows(a, &ids, &learned, inc),
        Err(why) => azure_skipped(&why),
    };
    azure.groups.extend(learned);
    crate::respond::learn_groups(r.app, &azure.groups);
    breach::mark_reach(&mut azure.rows, &crate::respond::past_reach(r.app, &who.tenant_id), inc);
    let ended = breach::delegation_ended(events, &admins);
    checks.extend(azure.checks);

    notes.push("Sign-ins by managed identities aren't read: they belong to this tenant's own Azure resources.".into());
    notes.push("The Key Vault logs themselves can't be read by the app.".into());
    let needs = if policy_scope && !policies.error.as_deref().is_some_and(|e| e.contains(POLICY_READ)) { vec![] } else { vec![POLICY_READ.to_string()] };
    Ok(Facts {
        tenant: who.tenant_name, tenant_id: who.tenant_id, collected: iso(now), brand: brand.into(), tier, checks, block, defaults_on, partners: partner_rows, signins, changes,
        admins, accounts, apps: app_rows, posture, policies: security::ca_rows(&policies.rows), azure: azure.rows, notes, needs, saved: false, ended, groups: azure.groups,
    })
}

/// The signed-in account's ID in this tenant, from its own Azure token.
pub(crate) fn oid(token: &str) -> String {
    use base64::Engine;
    let claims = token.split('.').nth(1).and_then(|p| base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(p.trim_end_matches('=')).ok()).and_then(|b| serde_json::from_slice::<Value>(&b).ok());
    claims.map(|c| s(&c, "oid")).unwrap_or_default()
}

// ------------------------------------------------------------------ evidence

fn file_part(name: &str) -> String {
    let t: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let t = t.split('-').filter(|x| !x.is_empty()).collect::<Vec<_>>().join("-");
    t.chars().take(60).collect::<String>().trim_matches('-').to_string()
}

/// Writes every raw response and a manifest to a new folder. Returns the manifest's path.
/// Responses never hold tokens: those are only in request headers, which aren't kept.
fn write_evidence(parent: &Path, facts: &Facts, pages: &[Page]) -> Res<std::path::PathBuf> {
    let fail = |e: std::io::Error| format!("Could not save the evidence: {e}");
    let dir = xlsx::free_path(parent, &format!("{}-evidence-{}", [file_part(&facts.tenant), facts.tenant_id.clone()].into_iter().find(|x| !x.is_empty()).unwrap_or_default(), Utc::now().format("%Y%m%d%H%M")));
    std::fs::create_dir_all(&dir).map_err(fail)?;
    let mut files = Vec::new();
    for (i, p) in pages.iter().enumerate() {
        let mut body = Vec::new();
        GzDecoder::new(p.gz.as_slice()).read_to_end(&mut body).map_err(fail)?;
        let file = format!("{:04}-{}.json", i + 1, file_part(&p.name));
        std::fs::write(dir.join(&file), &body).map_err(fail)?;
        let sha: String = Sha256::digest(&body).iter().map(|b| format!("{b:02x}")).collect();
        files.push(json!({ "file": file, "what": p.name, "query": p.query, "collectedUtc": iso(p.at), "records": p.records, "sha256": sha }));
    }
    let checks: Vec<Value> = facts.checks.iter().map(|c| json!({ "check": c.name, "status": c.status.text(), "reason": c.reason, "records": c.records, "oldest": c.oldest, "newest": c.newest })).collect();
    let manifest = json!({
        "report": "Supplier breach check", "supplier": INCIDENT.supplier, "tenant": facts.tenant, "tenantId": facts.tenant_id, "collectedUtc": facts.collected, "savedUtc": iso(Utc::now()),
        "app": format!("Tenant Toolkit {}", env!("CARGO_PKG_VERSION")), "note": "Raw responses as Microsoft sent them. Queries that failed have no file: see checks.", "checks": checks, "files": files,
    });
    let path = dir.join("manifest.json");
    std::fs::write(&path, serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?).map_err(fail)?;
    remember_saved(&path);
    Ok(path)
}

// ------------------------------------------------------------------ commands

/// Whether the extra permission is already there, so the page can ask before the first run.
#[tauri::command]
pub async fn breach_ready(state: State<'_, AppState>) -> Res<Value> {
    Ok(json!({ "policy": quiet_permission(&state, POLICY_READ).await, "permission": POLICY_READ, "supplier": INCIDENT.supplier, "source": INCIDENT.source }))
}

#[tauri::command]
pub async fn breach_report(app: AppHandle, state: State<'_, AppState>, skip_azure: bool) -> Res<Value> {
    let st: &AppState = &state;
    let run = Run::new(&app, "breach");
    let who = st.who().await;
    // Free the last run's evidence before reading more.
    if let Ok(mut l) = LAST.lock() {
        *l = None;
    }
    let azure = if skip_azure {
        Err(SKIPPED.to_string())
    } else {
        run.progress("Signing in to Azure…");
        arm::token(&app, st).await.map(|_| ()).map_err(|e| format!("Azure sign-in didn't finish: {}.", e.trim_end_matches('.')))
    };
    run.check()?;
    let copy = tenants::borrow(st, &who.profile_id).await.ok_or("Sign in to a tenant first")?;
    let brand = load_settings(config_dir(&app)).brand_name;
    let reader = Reader { app: &app, st: &copy, run: &run, prefix: String::new(), pages: Mutex::new(Vec::new()) };
    let got = collect(&reader, &brand, azure).await;
    let pages = reader.pages.into_inner().unwrap_or_default();
    tenants::give_back(st, copy).await;
    let facts = got?;
    keep_facts(&facts);
    let id = format!("{}-{}", facts.tenant_id, Utc::now().timestamp_millis());
    let mut v = breach::view(&facts, &INCIDENT, Utc::now());
    v["runId"] = json!(id);
    crate::audit::record(&app, &who, "Supplier breach check", &who.tenant_name, true, &format!("Evidence: {}", s(&v, "evidence")));
    if let Ok(mut l) = LAST.lock() {
        *l = Some(Kept { id, facts, pages });
    }
    Ok(v)
}

/// Saves the raw responses of a run to a folder chosen with `pick_folder`.
#[tauri::command]
pub async fn breach_save_evidence(run_id: String, folder: String) -> Res<Value> {
    let dir = xlsx::chosen_folder(&folder)?;
    let mut last = LAST.lock().map_err(|_| "Run the report again")?;
    let kept = last.as_mut().filter(|k| k.id == run_id).ok_or("The evidence for this run is no longer held. Run the report again.")?;
    let path = write_evidence(&dir, &kept.facts, &kept.pages)?;
    kept.facts.saved = true;
    if let Some(f) = FACTS.lock().ok().as_mut().and_then(|a| a.get_mut(&kept.facts.tenant_id.to_lowercase())) {
        f.saved = true;
    }
    let mut v = breach::view(&kept.facts, &INCIDENT, Utc::now());
    v["runId"] = json!(run_id);
    Ok(json!({ "path": path.display().to_string(), "files": kept.pages.len(), "report": v }))
}

/// The saved accounts for a tenant: the one in use first, then the most recently used.
async fn accounts_for(app: &AppHandle, state: &AppState, tenant_id: &str) -> Vec<Profile> {
    let current = state.who().await.profile_id;
    let mut list: Vec<Profile> = load_settings(config_dir(app)).profiles.into_iter().filter(|p| p.tenant_id.eq_ignore_ascii_case(tenant_id)).collect();
    list.sort_by_key(|p| (p.id != current, std::cmp::Reverse(p.last_used.clone())));
    list
}

/// Opens a tenant with the first saved account that works, and says which it was.
async fn open_any(state: &AppState, accounts: &[Profile]) -> Result<(AppState, Profile), String> {
    let mut last = "No saved account for this tenant".to_string();
    for p in accounts {
        match tenants::open(state, p).await {
            Ok(c) => return Ok((c, p.clone())),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// Which of these tenants need the browser before they can be checked in full: to sign in
/// again, or to approve the policy permission. Ones approved before are sorted out silently.
#[tauri::command]
pub async fn breach_needs_browser(app: AppHandle, state: State<'_, AppState>, tenant_ids: Vec<String>) -> Res<Vec<Value>> {
    let st: &AppState = &state;
    let app = &app;
    let found: Vec<Option<Value>> = stream::iter(tenant_ids.into_iter().map(|id| async move {
        let accounts = accounts_for(app, st, &id).await;
        let first = accounts.first()?.clone();
        let (p, why) = match open_any(st, &accounts).await {
            Ok((copy, p)) => {
                let ok = quiet_permission(&copy, POLICY_READ).await;
                tenants::give_back(st, copy).await;
                if ok {
                    return None;
                }
                (p, "permission")
            }
            Err(_) => (first, "sign-in"),
        };
        Some(json!({ "profileId": p.id, "tenantId": p.tenant_id, "tenant": p.tenant_name, "account": p.account, "why": why }))
    }))
    .buffered(4)
    .collect()
    .await;
    Ok(found.into_iter().flatten().collect())
}

/// Opens the browser to sign in to one saved account and approve the policy permission.
#[tauri::command]
pub async fn breach_approve(app: AppHandle, state: State<'_, AppState>, profile_id: String) -> Res<()> {
    let p = load_settings(config_dir(&app)).profiles.into_iter().find(|p| p.id == profile_id).ok_or("This account is no longer saved")?;
    grant_for(&app, &state, &p, POLICY_READ).await
}

/// Runs the check for the chosen tenants, emitting `breach-tenant` as each finishes. Azure
/// needs its own browser sign-in, so it's left for a run on that tenant.
#[tauri::command]
pub async fn breach_report_many(app: AppHandle, state: State<'_, AppState>, tenant_ids: Vec<String>, evidence_folder: Option<String>) -> Res<Vec<Value>> {
    let evidence = evidence_folder.as_deref().map(xlsx::chosen_folder).transpose()?;
    let settings = load_settings(config_dir(&app));
    let gen = Run::new(&app, "breach");
    let mut out = Vec::new();
    let mut jobs: JoinSet<(Option<AppState>, Value)> = JoinSet::new();
    let lanes = std::sync::Arc::new(tokio::sync::Semaphore::new(3));
    let mut wanted = HashSet::new();
    for id in tenant_ids.iter().filter(|t| wanted.insert(t.to_lowercase())) {
        let mine = accounts_for(&app, &state, id).await;
        gen.check()?;
        let Some(first) = mine.first() else {
            out.push(json!({ "ok": false, "tenant": id, "tenantId": id, "error": "This tenant is no longer in your saved tenants." }));
            continue;
        };
        let failed = |p: &Profile, e: &str| json!({ "ok": false, "tenant": p.tenant_name, "tenantId": p.tenant_id, "error": e });
        let (copy, profile) = match open_any(&state, &mine).await {
            Ok(x) => x,
            Err(e) => {
                let v = failed(first, &format!("Sign in to include this tenant ({e})"));
                let _ = app.emit("breach-tenant", &v);
                out.push(v);
                continue;
            }
        };
        let (app, lanes, brand, evidence) = (app.clone(), lanes.clone(), settings.brand_name.clone(), evidence.clone());
        jobs.spawn(async move {
            // Before waiting for a turn, so Stop also stops the tenants still queued.
            let run = Run::new(&app, "breach");
            let _lane = lanes.acquire_owned().await;
            let reader = Reader { app: &app, st: &copy, run: &run, prefix: format!("{}: ", profile.tenant_name), pages: Mutex::new(Vec::new()) };
            let got = collect(&reader, &brand, Err(MULTI_AZURE.into())).await;
            let pages = reader.pages.into_inner().unwrap_or_default();
            let v = match got {
                Err(e) => json!({ "ok": false, "tenant": profile.tenant_name, "tenantId": profile.tenant_id, "error": e }),
                Ok(mut facts) => {
                    let saved = evidence.as_deref().map(|dir| write_evidence(dir, &facts, &pages));
                    facts.saved = matches!(saved, Some(Ok(_)));
                    keep_facts(&facts);
                    let mut v = breach::view(&facts, &INCIDENT, Utc::now());
                    match saved {
                        Some(Ok(p)) => v["evidencePath"] = json!(p.display().to_string()),
                        Some(Err(e)) => v["evidenceError"] = json!(e),
                        None => {}
                    }
                    v
                }
            };
            (Some(copy), v)
        });
    }
    while let Some(done) = jobs.join_next().await {
        let Ok((copy, v)) = done else {
            out.push(json!({ "ok": false, "tenant": "A tenant", "tenantId": "", "error": "The check stopped unexpectedly. Run it again for the tenants missing from this list." }));
            continue;
        };
        if let Some(c) = copy {
            tenants::give_back(&state, c).await;
        }
        if gen.check().is_ok() {
            let _ = app.emit("breach-tenant", &v);
        }
        out.push(v);
    }
    gen.check()?;
    out.sort_by_key(|v| s(v, "tenant").to_lowercase());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn got(records: usize, error: Option<&str>, some: bool) -> Got<Value> {
        Got { rows: vec![], records, oldest: String::new(), newest: String::new(), error: error.map(String::from), some }
    }

    #[test]
    fn a_cut_off_query_is_partly_checked() {
        let j = |parts: &[&Got<Value>]| joined(Area::Audit, "Audit log", "", parts).status;
        assert_eq!(j(&[&got(3, None, true)]), Status::Checked);
        assert_eq!(j(&[&got(3, Some("Cut off"), true)]), Status::Partly);
        assert_eq!(j(&[&got(0, Some("No"), false)]), Status::Couldnt);
        assert_eq!(j(&[&got(3, None, true), &got(0, Some("No"), false)]), Status::Partly);
    }

    #[test]
    fn an_empty_or_late_log_is_not_full_coverage() {
        let start = breach::time(INCIDENT.start).unwrap();
        let run = |oldest: &str| {
            let mut c = vec![check(Area::SignIns, "a", Status::Checked, "", ""), check(Area::SignIns, "b", Status::Checked, "", "")];
            c[0].oldest = oldest.into();
            gap_in_log(&mut c, start);
            c.iter().map(|x| x.status).collect::<Vec<_>>()
        };
        assert_eq!(run("2026-12-27T00:10:00Z"), [Status::Checked; 2]);
        assert_eq!(run("2026-12-28T09:00:00Z"), [Status::Partly; 2]);
        assert_eq!(run(""), [Status::Partly; 2]);
    }

    #[test]
    fn the_log_is_read_a_day_at_a_time_without_gaps() {
        let t = |x: &str| breach::time(x).unwrap();
        let d = days(t("2026-12-27T00:00:00Z"), t("2026-12-29T06:00:00Z"));
        assert_eq!(d.len(), 3);
        assert!(d.windows(2).all(|w| w[0].1 == Some(w[1].0)));
        assert_eq!(d[2].1, None);
    }

    #[test]
    fn evidence_has_a_manifest_with_hashes_and_no_cursors() {
        assert_eq!(clean_query("https://graph.microsoft.com/v1.0/x?$filter=a&$skiptoken=SECRET"), "https://graph.microsoft.com/v1.0/x?$filter=a");
        assert_eq!(clean_query("https://management.azure.com/x?api-version=1&%24skipToken=SECRET"), "https://management.azure.com/x?api-version=1");
        let body = r#"{"value":[{"id":"1"}]}"#;
        let mut z = GzEncoder::new(Vec::new(), Compression::fast());
        z.write_all(body.as_bytes()).unwrap();
        let page = Page { name: "Audit log".into(), query: "q".into(), at: Utc::now(), records: 1, gz: z.finish().unwrap() };
        let facts = Facts {
            tenant: "Contoso Pty Ltd".into(), tenant_id: "t".into(), collected: "2026-12-29T00:00:00Z".into(), brand: String::new(), tier: Tier::P1, checks: vec![], block: Block::default(), defaults_on: None, partners: vec![], signins: vec![],
            changes: vec![], admins: vec![], accounts: vec![], apps: vec![], posture: vec![], policies: vec![], azure: vec![], notes: vec![], needs: vec![], saved: false, ended: vec![], groups: HashSet::new(),
        };
        let parent = std::env::temp_dir().join(format!("tt-breach-{}", std::process::id()));
        let path = write_evidence(&parent, &facts, &[page]).unwrap();
        let m: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        let f = &m["files"][0];
        assert_eq!((s(&m, "tenant"), s(f, "file"), f["records"].as_u64()), ("Contoso Pty Ltd".into(), "0001-audit-log.json".into(), Some(1)));
        let saved = std::fs::read(path.parent().unwrap().join("0001-audit-log.json")).unwrap();
        assert_eq!(saved, body.as_bytes());
        assert_eq!(s(f, "sha256"), Sha256::digest(&saved).iter().map(|b| format!("{b:02x}")).collect::<String>());
        // A second save never overwrites the first.
        assert_ne!(write_evidence(&parent, &facts, &[]).unwrap(), path);
        std::fs::remove_dir_all(&parent).unwrap();
    }

    #[test]
    fn errors_say_what_is_needed() {
        assert!(reason("Neither tenant is B2C or tenant doesn't have premium license", "x").contains("P1 or P2"));
        assert!(reason("Insufficient privileges to complete the operation.", "Policy.Read.All").contains("Policy.Read.All"));
        assert_eq!(reason("Something else.", "x"), "Something else.");
    }
}
