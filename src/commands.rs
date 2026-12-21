use crate::audit;
use crate::auth;
use crate::graph::{self, seg, BatchItem};
use crate::state::{load_settings, save_settings, AppState, SessionInfo, Settings};
use crate::exqueue::{list_names, steps_for};
use crate::onboarding::SharedAccess;
use rand::seq::SliceRandom;
use rand::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, Manager, State};

pub(crate) type Res<T> = Result<T, String>;

// ---------------------------------------------------------------- helpers

pub(crate) fn config_dir(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok()
}

pub(crate) fn emit_progress(app: &AppHandle, op: &str, done: usize, total: usize, phase: &str) {
    let _ = app.emit("progress", json!({ "op": op, "done": done, "total": total, "phase": phase }));
}

/// Writes an audit entry for each row that was actually attempted.
pub(crate) fn audit_rows(app: &AppHandle, who: &SessionInfo, action: &str, rows: &[RowResult]) {
    for r in rows.iter().filter(|r| r.status == "success" || r.status == "failed") {
        let target = if r.user_principal_name.is_empty() { &r.input } else { &r.user_principal_name };
        audit::record(app, who, action, target, r.status == "success", &r.message);
    }
}

pub(crate) fn is_guid(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 36
        && b.iter().enumerate().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => *c == b'-',
            _ => c.is_ascii_hexdigit(),
        })
}

pub(crate) fn looks_like_email(s: &str) -> bool {
    let Some((local, domain)) = s.split_once('@') else { return false };
    !local.is_empty()
        && !domain.contains('@')
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !s.chars().any(|c| c.is_whitespace() || c == ',' || c == ';' || c == '<' || c == '>')
}

/// `$filter=<prop> eq '<value>'`, quoted and URL-encoded.
pub(crate) fn filter_eq(prop: &str, value: &str) -> String {
    urlencoding::encode(&format!("{prop} eq '{}'", value.replace('\'', "''"))).into_owned()
}

pub(crate) fn dedupe(items: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    items
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && seen.insert(s.to_lowercase()))
        .collect()
}

pub(crate) fn s(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or("").to_string()
}

pub fn generate_password_inner() -> String {
    const UP: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";
    const LO: &[u8] = b"abcdefghijkmnopqrstuvwxyz";
    const DI: &[u8] = b"23456789";
    const SY: &[u8] = b"!@#$%^&*-_=+?";
    let mut rng = rand::thread_rng();
    let all: Vec<u8> = [UP, LO, DI, SY].concat();
    let mut chars: Vec<u8> = [UP, LO, DI, SY].iter().map(|set| set[rng.gen_range(0..set.len())]).collect();
    while chars.len() < 16 {
        chars.push(all[rng.gen_range(0..all.len())]);
    }
    chars.shuffle(&mut rng);
    // Start with a letter so the password is never read as a spreadsheet formula.
    if !chars[0].is_ascii_alphabetic() {
        if let Some(pos) = chars.iter().position(|c| c.is_ascii_alphabetic()) {
            chars.swap(0, pos);
        }
    }
    String::from_utf8(chars).unwrap_or_default()
}

pub(crate) fn password_ok(p: &str) -> Result<(), String> {
    if p.chars().count() < 8 || p.chars().count() > 256 {
        return Err("Password must be 8–256 characters".into());
    }
    let cats = [
        p.chars().any(|c| c.is_ascii_uppercase()),
        p.chars().any(|c| c.is_ascii_lowercase()),
        p.chars().any(|c| c.is_ascii_digit()),
        p.chars().any(|c| !c.is_ascii_alphanumeric()),
    ]
    .iter()
    .filter(|b| **b)
    .count();
    if cats < 3 {
        return Err("Password needs 3 of: uppercase, lowercase, number, symbol".into());
    }
    Ok(())
}

#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct RowResult {
    pub input: String,
    /// success | skipped | failed | ready (validation only)
    pub status: String,
    pub display_name: String,
    pub user_principal_name: String,
    pub object_id: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub redeem_url: Option<String>,
}

impl RowResult {
    pub(crate) fn new(input: &str) -> Self {
        Self { input: input.to_string(), ..Default::default() }
    }
    pub(crate) fn set(&mut self, status: &str, message: impl Into<String>) {
        self.status = status.to_string();
        self.message = message.into();
    }
    pub(crate) fn fill_user(&mut self, u: &Value) {
        self.display_name = s(u, "displayName");
        self.user_principal_name = s(u, "userPrincipalName");
        self.object_id = s(u, "id");
    }
}

pub(crate) fn pick_single(body: &Value) -> Res<Value> {
    match body["value"].as_array() {
        Some(a) if a.len() == 1 => Ok(a[0].clone()),
        Some(a) if a.len() > 1 => Err("More than one user matches".into()),
        _ => Err("User not found".into()),
    }
}

/// Resolves UPNs, email addresses, object IDs or mail nicknames to user objects.
pub(crate) async fn resolve_users(app: &AppHandle, state: &AppState, op: &str, inputs: &[String]) -> Vec<Res<Value>> {
    let sel = "$select=id,displayName,userPrincipalName,mail,userType,usageLocation,assignedLicenses,accountEnabled,onPremisesSyncEnabled,jobTitle";
    let total = inputs.len();
    let items: Vec<BatchItem> = inputs
        .iter()
        .map(|x| {
            if x.contains('@') || is_guid(x) {
                BatchItem::get(format!("/users/{}?{sel}", seg(x)))
            } else {
                BatchItem::get(format!("/users?$filter={}&{sel}", filter_eq("mailNickname", x)))
            }
        })
        .collect();
    let first = graph::batch(state, items, |d| emit_progress(app, op, d, total, "Resolving users")).await;

    let mut out = Vec::with_capacity(total);
    let mut fallback = Vec::new();
    for (i, r) in first.iter().enumerate() {
        let x = &inputs[i];
        out.push(if r.ok() {
            if r.body.get("value").is_some() { pick_single(&r.body) } else { Ok(r.body.clone()) }
        } else if r.status == 404 && x.contains('@') {
            fallback.push(i);
            Err("User not found".into())
        } else if r.status == 404 {
            Err("User not found".into())
        } else {
            Err(r.error())
        });
    }

    // Email addresses that are not UPNs (e.g. guests, alias addresses): match on mail.
    if !fallback.is_empty() {
        let items = fallback
            .iter()
            .map(|&i| BatchItem::get(format!("/users?$filter={}&{sel}", filter_eq("mail", &inputs[i]))))
            .collect();
        let res = graph::batch(state, items, |_| {}).await;
        for (k, r) in res.into_iter().enumerate() {
            out[fallback[k]] = if r.ok() { pick_single(&r.body) } else { Err(r.error()) };
        }
    }
    out
}

/// Adds directory objects to a group via $batch. Returns per-object outcome.
pub(crate) async fn add_members(
    app: &AppHandle,
    state: &AppState,
    op: &str,
    group_id: &str,
    object_ids: &[String],
) -> Vec<(bool, String)> {
    let total = object_ids.len();
    let items = object_ids
        .iter()
        .map(|id| {
            BatchItem::post(
                format!("/groups/{}/members/$ref", seg(group_id)),
                json!({ "@odata.id": format!("{}/directoryObjects/{}", graph::GRAPH, id) }),
            )
        })
        .collect();
    graph::batch(state, items, |d| emit_progress(app, op, d, total, "Adding to group"))
        .await
        .into_iter()
        .map(|r| {
            if r.ok() {
                (true, "Added".to_string())
            } else {
                let e = r.error();
                if e.to_lowercase().contains("already exist") {
                    (true, "Already a member".to_string())
                } else {
                    (false, e)
                }
            }
        })
        .collect()
}

pub(crate) fn annotate_group(g: &Value) -> Value {
    let types: Vec<&str> = g["groupTypes"]
        .as_array()
        .map(|a| a.iter().filter_map(|x| x.as_str()).collect())
        .unwrap_or_default();
    let unified = types.contains(&"Unified");
    let dynamic = types.contains(&"DynamicMembership");
    let sec = g["securityEnabled"].as_bool().unwrap_or(false);
    let mail = g["mailEnabled"].as_bool().unwrap_or(false);
    let synced = g["onPremisesSyncEnabled"].as_bool().unwrap_or(false);
    let kind = if unified {
        "Microsoft 365"
    } else if sec && mail {
        "Mail-enabled security"
    } else if sec {
        "Security"
    } else if mail {
        "Distribution list"
    } else {
        "Group"
    };
    let reason = if dynamic {
        Some("Dynamic membership: members are assigned by rule")
    } else if synced {
        Some("Synced from on-premises AD: manage it in Active Directory")
    } else if !unified && mail {
        Some("Mail-enabled group: manage it in Exchange Online")
    } else {
        None
    };
    json!({
        "id": g["id"], "displayName": g["displayName"], "mail": g["mail"], "description": g["description"],
        "kind": kind, "dynamic": dynamic, "synced": synced,
        "manageable": reason.is_none(), "reason": reason,
    })
}

// ---------------------------------------------------------------- settings & session

#[tauri::command]
pub fn get_settings(app: AppHandle) -> Settings {
    load_settings(config_dir(&app))
}

#[tauri::command]
pub fn set_theme(app: AppHandle, theme: String) -> Res<()> {
    let mut st = load_settings(config_dir(&app));
    st.theme = theme;
    save_settings(config_dir(&app), &st)
}

/// Display preferences and report branding. Only the values given are changed.
#[tauri::command]
pub fn set_preferences(app: AppHandle, compact: Option<bool>, brand_name: Option<String>) -> Res<()> {
    let mut st = load_settings(config_dir(&app));
    if let Some(c) = compact {
        st.compact = c;
    }
    if let Some(n) = brand_name {
        st.brand_name = n.trim().chars().take(80).collect();
    }
    save_settings(config_dir(&app), &st)
}

const LOGO_FILE: &str = "report-logo";

/// Kind of image from its first bytes: only PNG and JPEG are accepted for the report logo.
pub(crate) fn logo_kind(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(&[0x89, b'P', b'N', b'G']) {
        Some("png")
    } else if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpeg")
    } else {
        None
    }
}

/// The saved report logo, if any.
pub(crate) fn report_logo(app: &AppHandle) -> Option<Vec<u8>> {
    let b = std::fs::read(config_dir(app)?.join(LOGO_FILE)).ok()?;
    logo_kind(&b).map(|_| b)
}

/// Sets (base64 PNG or JPEG, at most 1 MB) or clears the logo shown on Excel reports.
#[tauri::command]
pub fn set_report_logo(app: AppHandle, data: Option<String>) -> Res<()> {
    use base64::Engine;
    let dir = config_dir(&app).ok_or("No config directory available")?;
    let path = dir.join(LOGO_FILE);
    let Some(data) = data else {
        let _ = std::fs::remove_file(path);
        return Ok(());
    };
    let b64 = data.split_once("base64,").map(|(_, d)| d).unwrap_or(&data);
    let bytes = base64::engine::general_purpose::STANDARD.decode(b64.trim()).map_err(|_| "That file couldn't be read".to_string())?;
    if bytes.len() > 1024 * 1024 {
        return Err("Choose a logo under 1 MB".into());
    }
    if logo_kind(&bytes).is_none() {
        return Err("Choose a PNG or JPEG image".into());
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::write(path, bytes).map_err(|e| e.to_string())
}

/// The report logo as a data URL for the settings preview.
#[tauri::command]
pub fn get_report_logo(app: AppHandle) -> Option<String> {
    use base64::Engine;
    let b = report_logo(&app)?;
    Some(format!("data:image/{};base64,{}", logo_kind(&b)?, base64::engine::general_purpose::STANDARD.encode(b)))
}

/// Files saved through the save dialog this session: only these can be opened or shown.
static SAVED: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());
pub(crate) fn remember_saved(p: &std::path::Path) {
    if let Ok(mut v) = SAVED.lock() {
        v.push(p.to_path_buf());
    }
}

/// Opens a file saved this session, or (`reveal`) the folder it's in.
#[tauri::command]
pub fn open_saved(path: String, reveal: bool) -> Res<()> {
    let p = PathBuf::from(&path);
    let known = SAVED.lock().map(|v| v.contains(&p)).unwrap_or(false);
    if !known {
        return Err("Only files saved by Tenant Toolkit can be opened from here".into());
    }
    let target = if reveal { p.parent().map(|d| d.to_path_buf()).ok_or("No folder")? } else { p };
    open::that_detached(&target).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn default_client_id() -> String {
    auth::DEFAULT_CLIENT_ID.to_string()
}

#[tauri::command]
pub fn app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[tauri::command]
pub fn generate_password() -> String {
    generate_password_inner()
}


#[tauri::command]
pub async fn list_domains(state: State<'_, AppState>) -> Res<Vec<String>> {
    verified_domains(&state).await
}

pub(crate) async fn verified_domains(state: &AppState) -> Res<Vec<String>> {
    let v = graph::get(state, "/domains?$select=id,isVerified,isDefault").await?;
    let mut domains: Vec<(bool, String)> = v["value"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter(|d| d["isVerified"].as_bool() == Some(true))
        .map(|d| (d["isDefault"].as_bool() == Some(true), s(d, "id")))
        .filter(|(_, id)| !id.ends_with(".mail.onmicrosoft.com"))
        .collect();
    domains.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    Ok(domains.into_iter().map(|(_, d)| d).collect())
}

// ---------------------------------------------------------------- user lookup

const USER_LIST_SELECT: &str = "id,displayName,userPrincipalName,mail,jobTitle,department,accountEnabled,userType";
const USER_DETAIL_SELECT: &str = "id,displayName,givenName,surname,userPrincipalName,mail,otherMails,proxyAddresses,\
jobTitle,department,companyName,officeLocation,employeeId,employeeType,mobilePhone,businessPhones,streetAddress,city,state,\
postalCode,country,usageLocation,preferredLanguage,accountEnabled,userType,createdDateTime,lastPasswordChangeDateTime,\
onPremisesSyncEnabled,onPremisesSamAccountName,onPremisesLastSyncDateTime,externalUserState,externalUserStateChangeDateTime,\
mailNickname,ageGroup,licenseAssignmentStates";

#[tauri::command]
pub async fn search_users(state: State<'_, AppState>, query: String) -> Res<Vec<Value>> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(vec![]);
    }
    if is_guid(q) || (q.contains('@') && !q.contains(' ')) {
        if let Ok(u) = graph::get(&state, &format!("/users/{}?$select={USER_LIST_SELECT}", seg(q))).await {
            return Ok(vec![u]);
        }
    }
    let clean = q.replace('"', "");
    let search = format!("\"displayName:{clean}\" OR \"userPrincipalName:{clean}\" OR \"mail:{clean}\"");
    let path = format!(
        "/users?$search={}&$select={USER_LIST_SELECT}&$top=50&$count=true&$orderby=displayName",
        urlencoding::encode(&search)
    );
    let v = graph::get_eventual(&state, &path).await?;
    Ok(v["value"].as_array().cloned().unwrap_or_default())
}

/// Every user in the tenant (members and guests), sorted by display name, for browsing.
#[tauri::command]
pub async fn list_users(state: State<'_, AppState>) -> Res<Vec<Value>> {
    let mut users = graph::get_all(&state, &format!("/users?$select={USER_LIST_SELECT}&$top=999"), false, 100_000).await?;
    users.sort_by_cached_key(|u| s(u, "displayName").to_lowercase());
    Ok(users)
}

#[tauri::command]
pub async fn get_user_details(state: State<'_, AppState>, id: String) -> Res<Value> {
    let id = seg(&id);
    let st: &AppState = &state;
    let p_user = format!("/users/{id}?$select={USER_DETAIL_SELECT}");
    let p_mgr = format!("/users/{id}/manager?$select=id,displayName,userPrincipalName,jobTitle");
    let p_member = format!("/users/{id}/memberOf?$top=999");
    let p_lic = format!("/users/{id}/licenseDetails?$select=skuPartNumber,skuId");
    let p_signin = format!("/users/{id}?$select=signInActivity");
    let p_reports = format!("/users/{id}/directReports?$select=id,displayName,userPrincipalName&$top=100");
    let (user, manager, member_of, licenses, signin, reports) = tokio::join!(
        graph::get(st, &p_user),
        graph::get(st, &p_mgr),
        graph::get_all(st, &p_member, false, 2000),
        graph::get(st, &p_lic),
        graph::get(st, &p_signin),
        graph::get(st, &p_reports),
    );
    let user = user?;
    let member_of = member_of.unwrap_or_default();
    let mut groups: Vec<Value> = member_of
        .iter()
        .filter(|o| o["@odata.type"] == "#microsoft.graph.group")
        .map(annotate_group)
        .collect();
    groups.sort_by_key(|g| g["displayName"].as_str().unwrap_or("").to_lowercase());
    let roles: Vec<Value> = member_of
        .iter()
        .filter(|o| o["@odata.type"] == "#microsoft.graph.directoryRole")
        .map(|r| r["displayName"].clone())
        .collect();
    // A licence can be assigned directly, via group(s), or both.
    let states = user["licenseAssignmentStates"].as_array().cloned().unwrap_or_default();
    let licenses: Vec<Value> = licenses
        .ok()
        .and_then(|v| v["value"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .map(|l| {
            let sku = s(l, "skuId");
            let mine: Vec<&Value> = states.iter().filter(|st| s(st, "skuId") == sku).collect();
            let direct = mine.iter().any(|st| st["assignedByGroup"].is_null());
            let via_group = mine.iter().any(|st| !st["assignedByGroup"].is_null());
            json!({ "skuId": sku, "skuPartNumber": l["skuPartNumber"], "direct": direct || mine.is_empty(), "viaGroup": via_group })
        })
        .collect();
    let (signin, signin_note) = match signin {
        Ok(v) => (v["signInActivity"].clone(), Value::Null),
        Err(e) => (Value::Null, Value::String(e)),
    };
    Ok(json!({
        "user": user,
        "manager": manager.ok(),
        "directReports": reports.ok().and_then(|v| v["value"].as_array().cloned()).unwrap_or_default(),
        "groups": groups,
        "roles": roles,
        "licenses": licenses,
        "signInActivity": signin,
        "signInNote": signin_note,
    }))
}

// ---------------------------------------------------------------- groups

#[tauri::command]
pub async fn search_groups(state: State<'_, AppState>, query: String) -> Res<Vec<Value>> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(vec![]);
    }
    let sel = "id,displayName,mail,description,groupTypes,securityEnabled,mailEnabled,onPremisesSyncEnabled";
    if is_guid(q) {
        if let Ok(g) = graph::get(&state, &format!("/groups/{q}?$select={sel}")).await {
            return Ok(vec![annotate_group(&g)]);
        }
    }
    let clean = q.replace('"', "");
    let search = format!("\"displayName:{clean}\" OR \"mail:{clean}\"");
    let path = format!(
        "/groups?$search={}&$select={sel}&$top=30&$count=true&$orderby=displayName",
        urlencoding::encode(&search)
    );
    let v = graph::get_eventual(&state, &path).await?;
    Ok(v["value"].as_array().cloned().unwrap_or_default().iter().map(annotate_group).collect())
}

#[tauri::command]
pub async fn bulk_add_to_group(
    app: AppHandle,
    state: State<'_, AppState>,
    group_id: String,
    users: Vec<String>,
    dry_run: bool,
) -> Res<Vec<RowResult>> {
    let op = "group";
    let inputs = dedupe(users);
    if inputs.is_empty() {
        return Err("Add at least one user".into());
    }
    emit_progress(&app, op, 0, inputs.len(), "Loading current members");
    let members = graph::get_all(&state, &format!("/groups/{}/members?$select=id&$top=999", seg(&group_id)), false, 200_000).await?;
    let existing: HashSet<String> = members.iter().filter_map(|m| m["id"].as_str().map(|s| s.to_lowercase())).collect();

    let resolved = resolve_users(&app, &state, op, &inputs).await;
    let mut results = Vec::with_capacity(inputs.len());
    let mut to_add = Vec::new();
    let mut seen = HashSet::new();
    for (i, r) in resolved.into_iter().enumerate() {
        let mut row = RowResult::new(&inputs[i]);
        match r {
            Ok(u) => {
                row.fill_user(&u);
                let id = row.object_id.to_lowercase();
                if existing.contains(&id) {
                    row.set("skipped", "Already a member");
                } else if !seen.insert(id) {
                    row.set("skipped", "Same user as another row");
                } else if dry_run {
                    row.set("ready", "Will be added");
                } else {
                    to_add.push(i);
                }
            }
            Err(e) => row.set("failed", e),
        }
        results.push(row);
    }

    if !to_add.is_empty() {
        let ids: Vec<String> = to_add.iter().map(|&i| results[i].object_id.clone()).collect();
        let outcome = add_members(&app, &state, op, &group_id, &ids).await;
        for (k, (ok, msg)) in outcome.into_iter().enumerate() {
            let row = &mut results[to_add[k]];
            let status = if !ok { "failed" } else if msg == "Added" { "success" } else { "skipped" };
            row.set(status, msg);
        }
        let who = state.who().await;
        let group_name = graph::get(&state, &format!("/groups/{}?$select=displayName", seg(&group_id)))
            .await
            .map(|g| s(&g, "displayName"))
            .unwrap_or_else(|_| group_id.clone());
        audit_rows(&app, &who, &format!("Add to group '{group_name}'"), &results);
    }
    Ok(results)
}

#[tauri::command]
pub async fn bulk_remove_from_group(
    app: AppHandle,
    state: State<'_, AppState>,
    group_id: String,
    users: Vec<String>,
    dry_run: bool,
) -> Res<Vec<RowResult>> {
    let op = "group";
    let inputs = dedupe(users);
    if inputs.is_empty() {
        return Err("Add at least one user".into());
    }
    emit_progress(&app, op, 0, inputs.len(), "Loading current members");
    let members = graph::get_all(&state, &format!("/groups/{}/members?$select=id&$top=999", seg(&group_id)), false, 200_000).await?;
    let existing: HashSet<String> = members.iter().filter_map(|m| m["id"].as_str().map(|s| s.to_lowercase())).collect();

    let resolved = resolve_users(&app, &state, op, &inputs).await;
    let mut results = Vec::with_capacity(inputs.len());
    let mut to_remove = Vec::new();
    let mut seen = HashSet::new();
    for (i, r) in resolved.into_iter().enumerate() {
        let mut row = RowResult::new(&inputs[i]);
        match r {
            Ok(u) => {
                row.fill_user(&u);
                let id = row.object_id.to_lowercase();
                if !existing.contains(&id) {
                    row.set("skipped", "Not a member");
                } else if !seen.insert(id) {
                    row.set("skipped", "Same user as another row");
                } else if dry_run {
                    row.set("ready", "Will be removed");
                } else {
                    to_remove.push(i);
                }
            }
            Err(e) => row.set("failed", e),
        }
        results.push(row);
    }

    if !to_remove.is_empty() {
        let total = to_remove.len();
        let items = to_remove
            .iter()
            .map(|&i| BatchItem::delete(format!("/groups/{}/members/{}/$ref", seg(&group_id), results[i].object_id)))
            .collect();
        let res = graph::batch(&state, items, |d| emit_progress(&app, op, d, total, "Removing from group")).await;
        for (k, r) in res.into_iter().enumerate() {
            let row = &mut results[to_remove[k]];
            if r.ok() {
                row.set("success", "Removed");
            } else if r.status == 404 {
                row.set("skipped", "Not a member");
            } else {
                row.set("failed", r.error());
            }
        }
        let who = state.who().await;
        let group_name = graph::get(&state, &format!("/groups/{}?$select=displayName", seg(&group_id)))
            .await
            .map(|g| s(&g, "displayName"))
            .unwrap_or_else(|_| group_id.clone());
        audit_rows(&app, &who, &format!("Remove from group '{group_name}'"), &results);
    }
    Ok(results)
}

// ---------------------------------------------------------------- guest invitations

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InviteRow {
    pub email: String,
    #[serde(default)]
    pub display_name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InviteOptions {
    pub redirect_url: String,
    pub send_email: bool,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub group_id: Option<String>,
    #[serde(default)]
    pub skip_existing: bool,
    #[serde(default)]
    pub dry_run: bool,
}

#[tauri::command]
pub async fn bulk_invite(
    app: AppHandle,
    state: State<'_, AppState>,
    rows: Vec<InviteRow>,
    options: InviteOptions,
) -> Res<Vec<RowResult>> {
    let op = "invite";
    let redirect = if options.redirect_url.trim().is_empty() {
        "https://myapplications.microsoft.com".to_string()
    } else {
        options.redirect_url.trim().to_string()
    };
    if !redirect.starts_with("https://") && !redirect.starts_with("http://") {
        return Err("Redirect URL must start with https://".into());
    }

    let mut seen = HashSet::new();
    let rows: Vec<InviteRow> = rows
        .into_iter()
        .map(|r| InviteRow { email: r.email.trim().to_string(), display_name: r.display_name.trim().to_string() })
        .filter(|r| !r.email.is_empty() && seen.insert(r.email.to_lowercase()))
        .collect();
    if rows.is_empty() {
        return Err("Add at least one email address".into());
    }

    let mut results: Vec<RowResult> = rows
        .iter()
        .map(|r| {
            let mut row = RowResult::new(&r.email);
            row.display_name = r.display_name.clone();
            if !looks_like_email(&r.email) {
                row.set("failed", "Not a valid email address");
            }
            row
        })
        .collect();

    // Who already exists in the tenant with this address?
    let check: Vec<usize> = (0..rows.len()).filter(|&i| results[i].status.is_empty()).collect();
    let total = check.len();
    let items = check
        .iter()
        .map(|&i| {
            let e = &rows[i].email;
            let f = urlencoding::encode(&format!("mail eq '{0}' or userPrincipalName eq '{0}'", e.replace('\'', "''"))).into_owned();
            BatchItem::get(format!("/users?$filter={f}&$select=id,displayName,userPrincipalName,userType,externalUserState"))
        })
        .collect();
    let found = graph::batch(&state, items, |d| emit_progress(&app, op, d, total, "Checking existing accounts")).await;
    let mut existing_ids: HashMap<usize, String> = HashMap::new();
    for (k, r) in found.into_iter().enumerate() {
        let i = check[k];
        if let Some(u) = r.body["value"].as_array().and_then(|a| a.first()) {
            let kind = if s(u, "userType") == "Guest" { "guest" } else { "member" };
            existing_ids.insert(i, s(u, "id"));
            results[i].fill_user(u);
            if kind == "member" {
                results[i].set("skipped", "A member account already uses this address");
            } else if options.skip_existing {
                let st = s(u, "externalUserState");
                results[i].set("skipped", format!("Guest already exists{}", if st.is_empty() { String::new() } else { format!(" ({st})") }));
            }
        }
    }

    let to_invite: Vec<usize> = (0..rows.len()).filter(|&i| results[i].status.is_empty()).collect();
    if options.dry_run {
        for &i in &to_invite {
            let msg = if existing_ids.contains_key(&i) { "Guest exists: invitation will be re-sent" } else { "Will be invited" };
            results[i].set("ready", msg);
        }
        return Ok(results);
    }

    let total = to_invite.len();
    let items = to_invite
        .iter()
        .map(|&i| {
            let r = &rows[i];
            let mut body = json!({
                "invitedUserEmailAddress": r.email,
                "inviteRedirectUrl": redirect,
                "sendInvitationMessage": options.send_email,
                "invitedUserType": "Guest",
            });
            if !r.display_name.is_empty() {
                body["invitedUserDisplayName"] = json!(r.display_name);
            }
            if options.send_email && !options.message.trim().is_empty() {
                body["invitedUserMessageInfo"] = json!({ "customizedMessageBody": options.message.trim() });
            }
            BatchItem::post("/invitations", body)
        })
        .collect();
    let res = graph::batch(&state, items, |d| emit_progress(&app, op, d, total, "Sending invitations")).await;
    for (k, r) in res.into_iter().enumerate() {
        let row = &mut results[to_invite[k]];
        if r.ok() {
            row.object_id = s(&r.body["invitedUser"], "id");
            row.redeem_url = r.body["inviteRedeemUrl"].as_str().map(|x| x.to_string());
            row.set("success", if options.send_email { "Invitation sent" } else { "Invited (no email sent)" });
        } else {
            row.set("failed", r.error());
        }
    }

    if let Some(gid) = options.group_id.as_deref().filter(|g| !g.is_empty()) {
        // Invited guests plus guests that already existed.
        let targets: Vec<usize> = (0..rows.len())
            .filter(|&i| {
                !results[i].object_id.is_empty()
                    && (results[i].status == "success" || existing_ids.contains_key(&i) && results[i].message.starts_with("Guest"))
            })
            .collect();
        if !targets.is_empty() {
            let ids: Vec<String> = targets.iter().map(|&i| results[i].object_id.clone()).collect();
            // Newly created guest objects can take a moment to replicate.
            tokio::time::sleep(std::time::Duration::from_secs(3)).await;
            let outcome = add_members(&app, &state, op, gid, &ids).await;
            for (k, (ok, msg)) in outcome.into_iter().enumerate() {
                let row = &mut results[targets[k]];
                row.message = if ok {
                    format!("{} · {}", row.message, if msg == "Added" { "added to group" } else { "already in group" })
                } else {
                    format!("{} · group add failed: {msg}", row.message)
                };
            }
        }
    }

    let mut st = load_settings(config_dir(&app));
    st.invite_redirect_url = redirect;
    let _ = save_settings(config_dir(&app), &st);
    let who = state.who().await;
    audit_rows(&app, &who, "Invite guest", &results);
    Ok(results)
}

// ---------------------------------------------------------------- account creation

#[derive(Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct NewUser {
    pub display_name: String,
    pub given_name: String,
    pub surname: String,
    pub user_principal_name: String,
    pub mail_nickname: String,
    pub password: String,
    pub force_change_password: Option<bool>,
    pub account_enabled: Option<bool>,
    pub usage_location: String,
    pub job_title: String,
    pub department: String,
    pub office_location: String,
    pub company_name: String,
    pub mobile_phone: String,
    pub employee_id: String,
    pub city: String,
    pub country: String,
    pub manager: String,
    /// Bulk CSV: this person's own groups and distribution lists (names, emails or IDs, `;`-separated).
    pub groups: String,
    /// Bulk CSV: shared mailboxes to get Full Access to (`;`-separated).
    pub shared_mailboxes: String,
    /// Bulk CSV: shared mailboxes to get Full Access and Send As on (`;`-separated).
    pub send_as: String,
}

/// Splits a `;`-separated CSV cell (new lines work too), trimming blanks.
pub(crate) fn split_list(v: &str) -> Vec<String> {
    v.split([';', '\n']).map(str::trim).filter(|x| !x.is_empty()).map(String::from).collect()
}

/// Resolves group IDs, email addresses or exact display names to annotated groups.
pub(crate) async fn resolve_groups(app: &AppHandle, state: &AppState, op: &str, inputs: &[String]) -> Vec<Res<Value>> {
    let sel = "$select=id,displayName,mail,description,groupTypes,securityEnabled,mailEnabled,onPremisesSyncEnabled";
    let total = inputs.len();
    let items: Vec<BatchItem> = inputs
        .iter()
        .map(|x| {
            if is_guid(x) {
                BatchItem::get(format!("/groups/{}?{sel}", seg(x)))
            } else {
                let prop = if x.contains('@') { "mail" } else { "displayName" };
                BatchItem::get(format!("/groups?$filter={}&{sel}", filter_eq(prop, x)))
            }
        })
        .collect();
    graph::batch(state, items, |d| emit_progress(app, op, d, total, "Finding groups"))
        .await
        .into_iter()
        .zip(inputs)
        .map(|(r, x)| {
            if !r.ok() {
                return Err(if r.status == 404 { "Group not found".into() } else { r.error() });
            }
            match r.body.get("value").and_then(Value::as_array) {
                None => Ok(annotate_group(&r.body)),
                Some(a) if a.len() == 1 => Ok(annotate_group(&a[0])),
                Some(a) if a.len() > 1 => Err(format!("{} groups are called '{x}': use its email address or ID", a.len())),
                Some(_) => Err("Group not found".into()),
            }
        })
        .collect()
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CreateOptions {
    pub group_id: Option<String>,
    /// Extra groups copied from another user (Graph-manageable groups).
    pub extra_group_ids: Vec<String>,
    /// Distribution lists / mail-enabled security groups copied from another user (via Exchange).
    pub distribution_list_ids: Vec<String>,
    pub license_sku_ids: Vec<String>,
    /// Shared mailboxes to give every new account Full Access (and optionally Send As) to.
    pub shared_mailboxes: Vec<SharedAccess>,
    pub dry_run: bool,
}

#[tauri::command]
pub async fn create_users(
    app: AppHandle,
    state: State<'_, AppState>,
    rows: Vec<NewUser>,
    options: CreateOptions,
) -> Res<Vec<RowResult>> {
    let op = "create";
    if rows.is_empty() {
        return Err("Add at least one user".into());
    }
    let domains: HashSet<String> = verified_domains(&state).await?.into_iter().map(|d| d.to_lowercase()).collect();

    let mut rows = rows;
    let mut results = Vec::with_capacity(rows.len());
    let mut seen = HashSet::new();
    for u in rows.iter_mut() {
        u.user_principal_name = u.user_principal_name.trim().to_string();
        u.given_name = u.given_name.trim().to_string();
        u.surname = u.surname.trim().to_string();
        u.display_name = u.display_name.trim().to_string();
        if u.display_name.is_empty() {
            u.display_name = format!("{} {}", u.given_name, u.surname).trim().to_string();
        }
        let mut row = RowResult::new(&u.user_principal_name);
        row.display_name = u.display_name.clone();
        row.user_principal_name = u.user_principal_name.clone();

        let mut errors: Vec<String> = Vec::new();
        if u.display_name.is_empty() {
            errors.push("Display name (or first + last name) is required".into());
        }
        match u.user_principal_name.split_once('@') {
            Some((local, domain)) if !local.is_empty() => {
                if !domains.contains(&domain.to_lowercase()) {
                    errors.push(format!("'{domain}' is not a verified domain in this tenant"));
                }
                if local.starts_with('.') || local.ends_with('.') || local.len() > 64
                    || !local.chars().all(|c| c.is_ascii_alphanumeric() || "._-'!#^~".contains(c))
                {
                    errors.push("Username contains characters that aren't allowed".into());
                }
                if u.mail_nickname.trim().is_empty() {
                    u.mail_nickname = local.chars().filter(|c| c.is_ascii_alphanumeric() || "._-".contains(*c)).collect();
                }
            }
            _ => errors.push("User principal name must look like name@domain".into()),
        }
        if !seen.insert(u.user_principal_name.to_lowercase()) {
            errors.push("Duplicate UPN in this list".into());
        }
        if u.password.is_empty() {
            u.password = generate_password_inner();
        } else if let Err(e) = password_ok(&u.password) {
            errors.push(e);
        }
        let ul = u.usage_location.trim().to_uppercase();
        if !ul.is_empty() && (ul.len() != 2 || !ul.chars().all(|c| c.is_ascii_alphabetic())) {
            errors.push("Usage location must be a 2-letter country code (e.g. AU)".into());
        }
        if !options.license_sku_ids.is_empty() && ul.is_empty() {
            errors.push("Usage location is required to assign licences".into());
        }
        u.usage_location = ul;
        if !errors.is_empty() {
            row.set("failed", errors.join("; "));
        }
        results.push(row);
    }

    // UPN already taken?
    let check: Vec<usize> = (0..rows.len()).filter(|&i| results[i].status.is_empty()).collect();
    let total = check.len();
    let items = check.iter().map(|&i| BatchItem::get(format!("/users/{}?$select=id", seg(&rows[i].user_principal_name)))).collect();
    let res = graph::batch(&state, items, |d| emit_progress(&app, op, d, total, "Checking usernames")).await;
    for (k, r) in res.into_iter().enumerate() {
        let i = check[k];
        if r.ok() {
            results[i].object_id = s(&r.body, "id");
            results[i].set("failed", "A user with this UPN already exists");
        } else if r.status != 404 {
            results[i].set("failed", r.error());
        }
    }

    // Managers
    let manager_inputs = dedupe(
        (0..rows.len())
            .filter(|&i| results[i].status.is_empty())
            .map(|i| rows[i].manager.clone())
            .collect(),
    );
    let mut managers: HashMap<String, Res<String>> = HashMap::new();
    if !manager_inputs.is_empty() {
        let resolved = resolve_users(&app, &state, op, &manager_inputs).await;
        for (k, r) in resolved.into_iter().enumerate() {
            managers.insert(manager_inputs[k].to_lowercase(), r.map(|u| s(&u, "id")));
        }
        for i in 0..rows.len() {
            let m = rows[i].manager.trim().to_lowercase();
            if results[i].status.is_empty() && !m.is_empty() {
                if let Some(Err(e)) = managers.get(&m) {
                    results[i].set("failed", format!("Manager '{}': {e}", rows[i].manager.trim()));
                }
            }
        }
    }

    let mut options = options;
    options.shared_mailboxes.retain(|m| !m.address.trim().is_empty());
    for m in options.shared_mailboxes.iter_mut() {
        m.address = m.address.trim().to_lowercase();
    }
    if let Some(bad) = options.shared_mailboxes.iter().find(|m| !looks_like_email(&m.address)) {
        return Err(format!("'{}' isn't a valid shared mailbox address", bad.address));
    }

    // Each row's own groups and shared mailboxes (bulk CSV columns).
    let live = |results: &[RowResult]| -> Vec<usize> { (0..rows.len()).filter(|&i| results[i].status.is_empty()).collect() };
    let mut row_groups: Vec<Vec<Value>> = vec![Vec::new(); rows.len()];
    let mut row_shared: Vec<Vec<SharedAccess>> = vec![Vec::new(); rows.len()];
    let tokens = dedupe(live(&results).iter().flat_map(|&i| split_list(&rows[i].groups)).collect());
    let found: HashMap<String, Res<Value>> = if tokens.is_empty() {
        HashMap::new()
    } else {
        tokens.iter().map(|x| x.to_lowercase()).zip(resolve_groups(&app, &state, op, &tokens).await).collect()
    };
    for i in live(&results) {
        let mut errors = Vec::new();
        for x in split_list(&rows[i].groups) {
            match found.get(&x.to_lowercase()) {
                Some(Ok(g)) if g["dynamic"] == true || g["synced"] == true => errors.push(format!("Group '{x}': {}", s(g, "reason"))),
                Some(Ok(g)) => {
                    if !row_groups[i].iter().any(|h| h["id"] == g["id"]) {
                        row_groups[i].push(g.clone());
                    }
                }
                Some(Err(e)) => errors.push(format!("Group '{x}': {e}")),
                None => errors.push(format!("Group '{x}': not found")),
            }
        }
        for (cell, send_as) in [(&rows[i].shared_mailboxes, false), (&rows[i].send_as, true)] {
            for a in split_list(cell) {
                let address = a.to_lowercase();
                if !looks_like_email(&address) {
                    errors.push(format!("'{a}' isn't a valid shared mailbox address"));
                } else {
                    row_shared[i].push(SharedAccess { address, send_as });
                }
            }
        }
        if !errors.is_empty() {
            results[i].set("failed", errors.join("; "));
        }
    }
    let common_exchange = !options.distribution_list_ids.is_empty() || !options.shared_mailboxes.is_empty();
    let exchange_steps = |i: usize| common_exchange || !row_shared[i].is_empty() || row_groups[i].iter().any(|g| g["manageable"] != true);

    let to_create: Vec<usize> = (0..rows.len()).filter(|&i| results[i].status.is_empty()).collect();
    if options.dry_run {
        for &i in &to_create {
            let mut extras = Vec::new();
            if !row_groups[i].is_empty() {
                let names: Vec<String> = row_groups[i].iter().map(|g| s(g, "displayName")).collect();
                extras.push(format!("groups: {}", names.join(", ")));
            }
            if !row_shared[i].is_empty() {
                let names: Vec<String> = row_shared[i].iter().map(|m| if m.send_as { format!("{} (Send As)", m.address) } else { m.address.clone() }).collect();
                extras.push(format!("shared mailboxes: {}", names.join(", ")));
            }
            let mut note = "Valid: will be created".to_string();
            if !extras.is_empty() {
                note.push_str(&format!(" · {}", extras.join(" · ")));
            }
            if exchange_steps(i) && options.license_sku_ids.is_empty() {
                note.push_str(". Distribution lists and shared mailboxes need Exchange to see the account; make sure it gets an Exchange Online licence (directly or through a group).");
            }
            results[i].set("ready", note);
        }
        return Ok(results);
    }

    let total = to_create.len();
    let items = to_create
        .iter()
        .map(|&i| {
            let u = &rows[i];
            let mut body = json!({
                "accountEnabled": u.account_enabled.unwrap_or(true),
                "displayName": u.display_name,
                "mailNickname": u.mail_nickname,
                "userPrincipalName": u.user_principal_name,
                "passwordProfile": {
                    "password": u.password,
                    "forceChangePasswordNextSignIn": u.force_change_password.unwrap_or(true),
                },
            });
            for (k, v) in [
                ("givenName", &u.given_name),
                ("surname", &u.surname),
                ("usageLocation", &u.usage_location),
                ("jobTitle", &u.job_title),
                ("department", &u.department),
                ("officeLocation", &u.office_location),
                ("companyName", &u.company_name),
                ("mobilePhone", &u.mobile_phone),
                ("employeeId", &u.employee_id),
                ("city", &u.city),
                ("country", &u.country),
            ] {
                if !v.trim().is_empty() {
                    body[k] = json!(v.trim());
                }
            }
            BatchItem::post("/users", body)
        })
        .collect();
    let res = graph::batch(&state, items, |d| emit_progress(&app, op, d, total, "Creating accounts")).await;
    let mut created = Vec::new();
    for (k, r) in res.into_iter().enumerate() {
        let i = to_create[k];
        if r.ok() {
            results[i].fill_user(&r.body);
            results[i].password = Some(rows[i].password.clone());
            results[i].set("success", "Created");
            created.push(i);
        } else {
            results[i].set("failed", r.error());
        }
    }

    // Manager assignment
    let with_mgr: Vec<(usize, String)> = created
        .iter()
        .filter_map(|&i| match managers.get(&rows[i].manager.trim().to_lowercase()) {
            Some(Ok(mid)) => Some((i, mid.clone())),
            _ => None,
        })
        .collect();
    if !with_mgr.is_empty() {
        let total = with_mgr.len();
        let items = with_mgr
            .iter()
            .map(|(i, mid)| {
                BatchItem::put(
                    format!("/users/{}/manager/$ref", results[*i].object_id),
                    json!({ "@odata.id": format!("{}/users/{}", graph::GRAPH, mid) }),
                )
            })
            .collect();
        let res = graph::batch(&state, items, |d| emit_progress(&app, op, d, total, "Assigning managers")).await;
        for (k, r) in res.into_iter().enumerate() {
            let row = &mut results[with_mgr[k].0];
            if r.ok() {
                row.message.push_str(" · manager set");
            } else {
                row.message.push_str(&format!(" · manager not set: {}", r.error()));
            }
        }
    }

    // Groups Graph can change: the ones picked for everyone plus each row's own.
    let common: Vec<String> = dedupe(options.group_id.iter().chain(&options.extra_group_ids).cloned().collect())
        .into_iter()
        .filter(|g| !g.is_empty())
        .collect();
    let mut wants: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for &i in &created {
        let own = row_groups[i].iter().filter(|g| g["manageable"] == true).map(|g| s(g, "id"));
        for gid in dedupe(common.iter().cloned().chain(own).collect()) {
            wants.entry(gid).or_default().push(i);
        }
    }
    let mut added: HashMap<usize, usize> = HashMap::new();
    let mut group_errors: HashMap<usize, Vec<String>> = HashMap::new();
    for (gid, idx) in &wants {
        let ids: Vec<String> = idx.iter().map(|&i| results[i].object_id.clone()).collect();
        for (k, (ok, msg)) in add_members(&app, &state, op, gid, &ids).await.into_iter().enumerate() {
            if ok {
                *added.entry(idx[k]).or_default() += 1;
            } else {
                group_errors.entry(idx[k]).or_default().push(msg);
            }
        }
    }
    for &i in &created {
        let n = added.get(&i).copied().unwrap_or(0);
        let failed = group_errors.remove(&i).unwrap_or_default();
        if n == 0 && failed.is_empty() {
            continue;
        }
        let row = &mut results[i];
        row.message.push_str(&format!(" · added to {n} group{}", if n == 1 { "" } else { "s" }));
        if !failed.is_empty() {
            row.message.push_str(&format!(" ({} failed: {})", failed.len(), failed.join("; ")));
        }
    }

    // Distribution lists and shared mailboxes go through Exchange, which takes a few
    // minutes to see a new account. They're queued and finish in the background,
    // even if the app is closed and opened again.
    if created.iter().any(|&i| exchange_steps(i)) {
        let common_dls = list_names(&state, &dedupe(options.distribution_list_ids.clone())).await;
        let mut work = Vec::new();
        let mut queued_rows = Vec::new();
        for &i in &created {
            let mut dls = common_dls.clone();
            for g in row_groups[i].iter().filter(|g| g["manageable"] != true) {
                if !dls.iter().any(|(id, _)| *id == s(g, "id")) {
                    dls.push((s(g, "id"), s(g, "displayName")));
                }
            }
            let shared: Vec<SharedAccess> = options.shared_mailboxes.iter().chain(&row_shared[i]).cloned().collect();
            let steps = steps_for(&dls, &shared);
            if !steps.is_empty() {
                queued_rows.push((i, steps.len()));
                work.push((results[i].user_principal_name.clone(), steps));
            }
        }
        // Sign in to Exchange now, while you're here, so the queue can run on its own.
        let signin = crate::exo::ensure_signed_in(&app, &state).await.err();
        let queued = crate::exqueue::enqueue(&app, &state, work).await;
        for (i, n) in queued_rows {
            let row = &mut results[i];
            match &queued {
                Ok(_) => row.message.push_str(&format!(
                    " · {n} Exchange change{} queued: {} once Exchange sees the account (usually a few minutes), even if you close the app",
                    if n == 1 { "" } else { "s" },
                    if n == 1 { "it finishes" } else { "they finish" }
                )),
                Err(e) => row.message.push_str(&format!(" · Exchange changes couldn't be queued: {e}")),
            }
            if let Some(e) = &signin {
                row.message.push_str(&format!(" (Exchange sign-in didn't finish: {e}. Press Retry under Exchange steps once signed in.)"));
            }
        }
    }

    if !options.license_sku_ids.is_empty() && !created.is_empty() {
        let total = created.len();
        let add: Vec<Value> = options.license_sku_ids.iter().map(|id| json!({ "skuId": id, "disabledPlans": [] })).collect();
        let items = created
            .iter()
            .map(|&i| {
                BatchItem::post(
                    format!("/users/{}/assignLicense", results[i].object_id),
                    json!({ "addLicenses": add, "removeLicenses": [] }),
                )
            })
            .collect();
        let res = graph::batch(&state, items, |d| emit_progress(&app, op, d, total, "Assigning licences")).await;
        for (k, r) in res.into_iter().enumerate() {
            let row = &mut results[created[k]];
            if r.ok() {
                row.message.push_str(" · licences assigned");
            } else {
                row.message.push_str(&format!(" · licences not assigned: {}", r.error()));
            }
        }
    }

    let who = state.who().await;
    audit_rows(&app, &who, "Create user", &results);
    Ok(results)
}

// ---------------------------------------------------------------- misc

#[tauri::command]
pub async fn save_text_file(app: AppHandle, file_name: String, content: String) -> Res<Option<String>> {
    use tauri_plugin_dialog::DialogExt;
    let (label, ext) = if file_name.ends_with(".json") { ("JSON file", "json") } else { ("CSV file", "csv") };
    let picked = app
        .dialog()
        .file()
        .set_file_name(&file_name)
        .add_filter(label, &[ext])
        .blocking_save_file();
    let Some(fp) = picked else { return Ok(None) };
    let path = fp.into_path().map_err(|e| e.to_string())?;
    std::fs::write(&path, content.as_bytes()).map_err(|e| format!("Could not save file: {e}"))?;
    remember_saved(&path);
    Ok(Some(path.display().to_string()))
}

#[tauri::command]
pub fn open_url(url: String) -> Res<()> {
    if !url.starts_with("https://") {
        return Err("Only https links can be opened".into());
    }
    open::that_detached(&url).map_err(|e| e.to_string())
}
