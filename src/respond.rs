//! Response page for a supplier breach: acts on what the breach check found, one confirmed
//! step at a time, then reads the tenant again to verify it. Every action works on a private
//! copy of the tenant's session, so switching tenant part-way can't send it to another one.

use crate::arm::{self, ArmError, ARM};
use crate::breach::{self, Area, Block, Facts, Status, INCIDENT};
use crate::breach_collect::{last_run, FACTS, POLICY_READ};
use crate::commands::{config_dir, s, Res};
use crate::session::{missing_permission, quiet_permission};
use crate::state::{AppState, SessionInfo};
use crate::{audit, graph, tenants};
use chrono::Utc;
use reqwest::Method;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, State};

const POLICY_WRITE: &str = "Policy.ReadWrite.ConditionalAccess";
const ROLE_API: &str = "api-version=2022-04-01";
const LOG_API: &str = "api-version=2021-05-01-preview";
const SETTING: &str = "tenant-toolkit-audit";

// ------------------------------------------------------------------ what's been done

/// Guards the response file: what was done in each tenant, and the supplier's groups.
static FILE: Mutex<()> = Mutex::new(());

fn file(app: &AppHandle) -> Option<PathBuf> {
    config_dir(app).map(|d| d.join("breach-response.json"))
}

fn load(app: &AppHandle) -> Value {
    file(app).and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}))
}

fn change(app: &AppHandle, f: impl FnOnce(&mut Value)) -> Res<()> {
    let _guard = FILE.lock().map_err(|_| "The response record couldn't be opened")?;
    let mut v = load(app);
    f(&mut v);
    let path = file(app).ok_or("No config directory available")?;
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, serde_json::to_vec_pretty(&v).map_err(|e| e.to_string())?).map_err(|e| format!("The response record couldn't be saved: {e}"))
}

/// The supplier's own groups learned on this computer from tenants checked before.
pub(crate) fn known_groups(app: &AppHandle) -> HashSet<String> {
    load(app)["groups"][INCIDENT.tenant_id].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect()
}

pub(crate) fn learn_groups(app: &AppHandle, groups: &HashSet<String>) {
    if groups.is_subset(&known_groups(app)) {
        return;
    }
    let mut all: Vec<&String> = groups.iter().collect();
    all.sort();
    let _ = change(app, |v| v["groups"][INCIDENT.tenant_id] = json!(all));
}

fn note(app: &AppHandle, who: &SessionInfo, what: &str, result: &str, detail: &str) {
    let row = json!({ "at": Utc::now().to_rfc3339(), "by": who.user_principal_name, "what": what, "result": result, "detail": detail });
    let _ = change(app, |v| {
        let log = &mut v["tenants"][who.tenant_id.to_lowercase()]["log"];
        match log.as_array_mut() {
            Some(a) => a.push(row),
            None => *log = json!([row]),
        }
    });
    audit::record(app, who, &format!("Breach response: {what}"), &who.tenant_name, result != FAILED, detail);
}

const VERIFIED: &str = "Done and verified";
const UNVERIFIED: &str = "Sent, not verified yet";
const FAILED: &str = "Failed";

// ------------------------------------------------------------------ the page

fn facts_of(app: &AppHandle, tenant_id: &str) -> Option<Facts> {
    let mut f = FACTS.lock().ok()?.get(&tenant_id.to_lowercase()).cloned()?;
    // Groups learned from a tenant checked later also apply here.
    f.groups.extend(known_groups(app));
    breach::mark_supplier_roles(&mut f.azure, &f.groups, &HashSet::new(), &INCIDENT);
    Some(f)
}

fn state_of(app: &AppHandle, tenant_id: &str) -> Value {
    let mine = load(app)["tenants"][tenant_id.to_lowercase()].clone();
    let ids: Vec<String> = FACTS.lock().map(|a| a.keys().cloned().collect()).unwrap_or_default();
    let mut others: Vec<Value> = ids
        .iter()
        .filter_map(|id| facts_of(app, id))
        .map(|f| {
            let v = breach::view(&f, &INCIDENT, Utc::now());
            json!({ "tenantId": f.tenant_id, "tenant": f.tenant, "evidence": v["evidence"], "blocked": v["blocked"], "canBlock": v["canBlock"],
                "roles": f.azure.iter().filter(|r| r["supplier"] == true).count(), "azure": breach::area_status(&f.checks, Area::AzureRoles).text(), "collected": v["collectedLocal"], "zone": v["zone"] })
        })
        .collect();
    others.sort_by_key(|v| s(v, "tenant").to_lowercase());
    json!({
        "report": facts_of(app, tenant_id).map(|f| breach::view(&f, &INCIDENT, Utc::now())),
        "log": mine["log"].as_array().cloned().unwrap_or_default(), "marks": mine["marks"].as_object().cloned().unwrap_or_default(),
        "runId": last_run(tenant_id), "checked": others, "supplier": INCIDENT.supplier, "short": INCIDENT.short,
    })
}

/// What's known about the tenant on screen, what's been done, and the other tenants checked.
#[tauri::command]
pub async fn respond_state(app: AppHandle, state: State<'_, AppState>) -> Res<Value> {
    Ok(state_of(&app, &state.who().await.tenant_id))
}

/// Records that a person did (or undid) a step the app can't do or verify.
#[tauri::command]
pub async fn respond_mark(app: AppHandle, state: State<'_, AppState>, tenant_id: String, step: String, done: bool) -> Res<Value> {
    let who = same_tenant(&state, &tenant_id).await?;
    change(&app, |v| {
        let marks = &mut v["tenants"][who.tenant_id.to_lowercase()]["marks"];
        if done {
            marks[step.as_str()] = json!({ "at": Utc::now().to_rfc3339(), "by": who.user_principal_name });
        } else if let Some(m) = marks.as_object_mut() {
            m.remove(&step);
        }
    })?;
    note(&app, &who, if done { "Marked as done by hand" } else { "Marked as not done" }, "Not checked by the app", &step);
    Ok(state_of(&app, &who.tenant_id))
}

/// Refuses to act when the page was drawn for a different tenant.
async fn same_tenant(state: &AppState, tenant_id: &str) -> Res<SessionInfo> {
    let who = state.who().await;
    if who.tenant_id.is_empty() || !who.tenant_id.eq_ignore_ascii_case(tenant_id) {
        return Err("The tenant on screen has changed. Nothing was done.".into());
    }
    Ok(who)
}

/// A private copy of the session, signed in to Azure first when it's needed.
async fn copy_of(app: &AppHandle, state: &AppState, who: &SessionInfo, azure: bool) -> Res<AppState> {
    if azure {
        arm::token(app, state).await.map_err(|e| format!("Azure sign-in didn't finish: {e}"))?;
    }
    tenants::borrow(state, &who.profile_id).await.ok_or_else(|| "Sign in to this tenant again".into())
}

fn update(tenant_id: &str, f: impl FnOnce(&mut Facts)) {
    if let Some(x) = FACTS.lock().ok().as_mut().and_then(|a| a.get_mut(&tenant_id.to_lowercase())) {
        f(x);
    }
}

fn azure_error(e: &ArmError, needs: &str) -> String {
    match e.0 {
        401 | 403 => format!("Your account isn't allowed to do this. It needs {needs}. Nothing was changed."),
        _ => e.reason(needs),
    }
}

// ------------------------------------------------------------------ 1. block the supplier

async fn read_block(st: &AppState) -> Res<(Block, bool)> {
    let policies = graph::get_all(st, "/identity/conditionalAccess/policies", false, 1000).await?;
    let defaults = graph::get(st, "/policies/identitySecurityDefaultsEnforcementPolicy").await?;
    let on = defaults["isEnabled"].as_bool().ok_or("Security defaults couldn't be read")?;
    Ok((breach::find_block(&policies, &INCIDENT), on))
}

fn keep_block(tenant_id: &str, block: Block, defaults_on: bool) {
    update(tenant_id, |f| {
        f.block = block;
        f.defaults_on = Some(defaults_on);
        for c in f.checks.iter_mut().filter(|c| c.area == Area::Policies) {
            c.status = Status::Checked;
            c.reason.clear();
        }
        f.needs.retain(|n| n != POLICY_READ);
    });
}

/// Creates the policy that blocks the supplier, or turns a nearly right one into it.
#[tauri::command]
pub async fn respond_block(app: AppHandle, state: State<'_, AppState>, tenant_id: String) -> Res<Value> {
    let who = same_tenant(&state, &tenant_id).await?;
    let copy = copy_of(&app, &state, &who, false).await?;
    if !quiet_permission(&copy, POLICY_WRITE).await || !quiet_permission(&copy, POLICY_READ).await {
        tenants::give_back(&state, copy).await;
        return Err(format!("NEEDS_PERMISSION:{POLICY_WRITE}"));
    }
    let done = block(&app, &copy, &who).await;
    tenants::give_back(&state, copy).await;
    done?;
    Ok(state_of(&app, &who.tenant_id))
}

async fn block(app: &AppHandle, st: &AppState, who: &SessionInfo) -> Res<()> {
    let (now, defaults_on) = read_block(st).await?;
    if now.policy.is_some() {
        keep_block(&who.tenant_id, now, defaults_on);
        return Ok(());
    }
    if defaults_on {
        return Err("Security defaults are on, so Microsoft doesn't allow Conditional Access policies here. Nothing was changed.".into());
    }
    let (what, name, sent) = match &now.fix {
        Some((id, name)) => ("Fix the block policy", name.clone(), graph::patch(st, &format!("/identity/conditionalAccess/policies/{}", graph::seg(id)), &breach::block_fix()).await),
        None => ("Create the block policy", format!("Block {}", INCIDENT.supplier), graph::post(st, "/identity/conditionalAccess/policies", &breach::block_policy(&INCIDENT)).await),
    };
    if let Err(e) = sent {
        note(app, who, what, FAILED, &format!("{name}: {e}"));
        return Err(if missing_permission(&e) { format!("Your account isn't allowed to do this. It needs the Conditional Access Administrator role. Microsoft said: {e}") } else { e });
    }
    // Microsoft can take a few seconds to show a change.
    let mut verified = false;
    for wait in [1, 3, 5, 8] {
        tokio::time::sleep(Duration::from_secs(wait)).await;
        if let Ok((b, on)) = read_block(st).await {
            verified = b.policy.is_some();
            keep_block(&who.tenant_id, b, on);
        }
        if verified {
            break;
        }
    }
    note(app, who, what, if verified { VERIFIED } else { UNVERIFIED }, &name);
    Ok(())
}

// ------------------------------------------------------------------ 2. Azure roles

/// Only an assignment the check found, held by a group in another tenant or marked as the
/// supplier's, can be removed from here.
fn removable(f: &Facts, id: &str) -> Option<Value> {
    let path = id.to_lowercase();
    let (_, name) = path.rsplit_once("/providers/microsoft.authorization/roleassignments/")?;
    if !path.starts_with('/') || path.contains(['?', '#', '%']) || path.contains("..") || !crate::commands::is_guid(name) {
        return None;
    }
    f.azure.iter().find(|r| s(r, "section") == "Role assignment" && s(r, "id").eq_ignore_ascii_case(id) && (r["foreign"] == true || r["supplier"] == true || s(r, "label") == breach::SUSPICIOUS)).cloned()
}

/// Whether a role assignment is still there.
async fn role_exists(app: &AppHandle, st: &AppState, id: &str) -> Result<bool, ArmError> {
    match arm::arm_get(app, st, &format!("{ARM}{id}?{ROLE_API}")).await {
        Ok(_) => Ok(true),
        Err(e) if e.0 == 404 => Ok(false),
        Err(e) => Err(e),
    }
}

fn drop_role(tenant_id: &str, id: &str) {
    update(tenant_id, |f| f.azure.retain(|r| s(r, "section") != "Role assignment" || !s(r, "id").eq_ignore_ascii_case(id)));
}

#[tauri::command]
pub async fn respond_remove_role(app: AppHandle, state: State<'_, AppState>, tenant_id: String, id: String) -> Res<Value> {
    let who = same_tenant(&state, &tenant_id).await?;
    let row = facts_of(&app, &who.tenant_id).and_then(|f| removable(&f, &id)).ok_or("Run the check again: this role isn't one it found.")?;
    let copy = copy_of(&app, &state, &who, true).await?;
    // Enough to give the role back by hand.
    let detail = format!("{} for {} on {} ({id})", s(&row, "what"), s(&row, "principal"), s(&row, "target"));
    let sent = arm::arm_send(&app, &copy, Method::DELETE, &format!("{ARM}{id}?{ROLE_API}"), None).await;
    let out = match sent {
        Err(e) if e.0 != 404 => {
            let why = azure_error(&e, "Owner or User Access Administrator on the subscription");
            note(&app, &who, "Remove Azure role", FAILED, &format!("{detail}: {why}"));
            Err(why)
        }
        _ => {
            let mut gone = false;
            for wait in [1, 3, 5] {
                tokio::time::sleep(Duration::from_secs(wait)).await;
                gone = matches!(role_exists(&app, &copy, &id).await, Ok(false));
                if gone {
                    break;
                }
            }
            if gone {
                drop_role(&who.tenant_id, &id);
            }
            note(&app, &who, "Remove Azure role", if gone { VERIFIED } else { UNVERIFIED }, &detail);
            Ok(())
        }
    };
    tenants::give_back(&state, copy).await;
    out?;
    Ok(state_of(&app, &who.tenant_id))
}

// ------------------------------------------------------------------ 3. Key Vault logging

fn vault_id_ok(f: &Facts, id: &str) -> bool {
    f.azure.iter().any(|r| s(r, "section") == "Key Vault" && s(r, "target") == id) && id.starts_with("/subscriptions/") && !id.contains(['?', '#', '%']) && !id.contains("..")
}

/// Log Analytics workspaces the vault logs could go to, from every subscription in the tenant.
#[tauri::command]
pub async fn respond_workspaces(app: AppHandle, state: State<'_, AppState>, tenant_id: String) -> Res<Vec<Value>> {
    let who = same_tenant(&state, &tenant_id).await?;
    let copy = copy_of(&app, &state, &who, true).await?;
    let got = async {
        let (subs, _) = arm::arm_list(&app, &copy, "/subscriptions?api-version=2022-12-01", 500).await?;
        let mut out = Vec::new();
        for x in subs.iter().filter(|x| s(x, "tenantId").eq_ignore_ascii_case(&who.tenant_id)) {
            let path = format!("/subscriptions/{}/providers/Microsoft.OperationalInsights/workspaces?api-version=2022-10-01", s(x, "subscriptionId"));
            let (rows, _) = arm::arm_list(&app, &copy, &path, 500).await?;
            out.extend(rows.iter().map(|w| json!({ "id": s(w, "id"), "name": s(w, "name"), "location": s(w, "location"), "subscription": s(x, "displayName") })));
        }
        Ok::<_, ArmError>(out)
    }
    .await;
    tenants::give_back(&state, copy).await;
    got.map_err(|e| e.reason("Reader on the subscription"))
}

async fn vault_logs(app: &AppHandle, st: &AppState, id: &str) -> Result<bool, ArmError> {
    let (rows, _) = arm::arm_list(app, st, &format!("{id}/providers/Microsoft.Insights/diagnosticSettings?{LOG_API}"), 50).await?;
    Ok(breach::vault_logging(&rows))
}

fn keep_vault(tenant_id: &str, id: &str, on: bool) {
    update(tenant_id, |f| {
        for r in f.azure.iter_mut().filter(|r| s(r, "section") == "Key Vault" && s(r, "target") == id) {
            r["result"] = json!(if on { "Logging on" } else { "Logging off" });
            r["why"] = json!(if on { "Reads are recorded from when logging was turned on. Check when that was." } else { "Nothing records who read its secrets." });
        }
    });
}

/// Adds a diagnostic setting that records who reads the vault. Existing settings are kept.
#[tauri::command]
pub async fn respond_vault_logging(app: AppHandle, state: State<'_, AppState>, tenant_id: String, vault: String, workspace: String) -> Res<Value> {
    let who = same_tenant(&state, &tenant_id).await?;
    if !facts_of(&app, &who.tenant_id).is_some_and(|f| vault_id_ok(&f, &vault)) {
        return Err("Run the check again: this vault isn't one it found.".into());
    }
    if !workspace.to_lowercase().contains("/providers/microsoft.operationalinsights/workspaces/") {
        return Err("Choose a Log Analytics workspace".into());
    }
    let copy = copy_of(&app, &state, &who, true).await?;
    let body = json!({ "properties": { "workspaceId": workspace, "logs": [{ "categoryGroup": "audit", "enabled": true }] } });
    let url = format!("{ARM}{vault}/providers/Microsoft.Insights/diagnosticSettings/{SETTING}?{LOG_API}");
    let sent = arm::arm_send(&app, &copy, Method::PUT, &url, Some(&body)).await;
    let detail = format!("{vault} to {workspace}");
    let out = match sent {
        Err(e) => {
            let why = azure_error(&e, "Monitoring Contributor or Contributor on the vault, and access to the workspace");
            note(&app, &who, "Turn on Key Vault logging", FAILED, &format!("{detail}: {why}"));
            Err(why)
        }
        Ok(_) => {
            tokio::time::sleep(Duration::from_secs(1)).await;
            let on = matches!(vault_logs(&app, &copy, &vault).await, Ok(true));
            if on {
                keep_vault(&who.tenant_id, &vault, true);
            }
            note(&app, &who, "Turn on Key Vault logging", if on { VERIFIED } else { UNVERIFIED }, &detail);
            Ok(())
        }
    };
    tenants::give_back(&state, copy).await;
    out?;
    Ok(state_of(&app, &who.tenant_id))
}

// ------------------------------------------------------------------ verify

/// Reads the block policy, the flagged Azure roles and the vaults' logging again. It doesn't
/// look for anything new: that's the full check. `problems` says what couldn't be read.
#[tauri::command]
pub async fn respond_verify(app: AppHandle, state: State<'_, AppState>, tenant_id: String) -> Res<Value> {
    let who = same_tenant(&state, &tenant_id).await?;
    let f = facts_of(&app, &who.tenant_id).ok_or("Run the check for this tenant first")?;
    let flagged: Vec<Value> = f.azure.iter().filter(|r| ["Role assignment", "Key Vault"].contains(&s(r, "section").as_str()) && !s(r, "label").is_empty()).cloned().collect();
    let mut problems: Vec<String> = Vec::new();
    let copy = copy_of(&app, &state, &who, !flagged.is_empty()).await?;
    if quiet_permission(&copy, POLICY_READ).await {
        match read_block(&copy).await {
            Ok((b, on)) => keep_block(&who.tenant_id, b, on),
            Err(e) => problems.push(format!("Conditional Access policies: {e}")),
        }
    } else {
        problems.push(format!("Conditional Access policies: {POLICY_READ} isn't approved."));
    }
    for r in &flagged {
        let (id, target) = (s(r, "id"), s(r, "target"));
        if s(r, "section") == "Key Vault" {
            match vault_logs(&app, &copy, &target).await {
                Ok(on) => keep_vault(&who.tenant_id, &target, on),
                Err(e) => problems.push(format!("Key Vault {}: {}", s(r, "what"), e.reason("Reader on the subscription"))),
            }
        } else if removable(&f, &id).is_some() {
            match role_exists(&app, &copy, &id).await {
                Ok(true) => {}
                Ok(false) => {
                    drop_role(&who.tenant_id, &id);
                    note(&app, &who, "Azure role is gone", VERIFIED, &format!("{} for {} on {target}", s(r, "what"), s(r, "principal")));
                }
                Err(e) => problems.push(format!("Azure role {}: {}", s(r, "what"), e.reason("Reader on the subscription"))),
            }
        }
    }
    tenants::give_back(&state, copy).await;
    let mut v = state_of(&app, &who.tenant_id);
    v["verified"] = json!(Utc::now().to_rfc3339());
    v["problems"] = json!(problems);
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_flagged_assignments_from_the_check_can_be_removed() {
        let guid = "11111111-2222-3333-4444-555555555555";
        let id = |x: &str| format!("/subscriptions/{guid}/providers/Microsoft.Authorization/roleAssignments/{x}");
        let row = |id: String, foreign: bool, supplier: bool| json!({ "section": "Role assignment", "id": id, "foreign": foreign, "supplier": supplier, "label": "" });
        let own = guid.replace('1', "9");
        let mut f = breach::blank_facts();
        f.azure = vec![row(id(guid), true, false), row(id(&own), false, false), row(format!("{}?x", id(guid)), true, true)];
        assert!(removable(&f, &id(guid)).is_some());
        assert!(removable(&f, &id(&own)).is_none());
        assert!(removable(&f, &format!("{}?x", id(guid))).is_none());
        assert!(removable(&f, &id("22222222-2222-3333-4444-555555555555")).is_none());
    }
}
