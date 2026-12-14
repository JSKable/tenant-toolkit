//! Account creation helpers: finding a role (job title) to copy from, building
//! a template from what most people in that role have in common, and finishing
//! the Exchange Online steps (distribution lists, shared mailbox access) in the
//! background once Exchange has picked up a newly created account.

use crate::audit;
use crate::commands::{annotate_group, s, Res};
use crate::exo;
use crate::graph::{self, seg, BatchItem};
use crate::state::{AppState, SessionInfo};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};

fn quote(v: &str) -> String {
    v.replace('\'', "''")
}

fn users_where(filter: &str, select: &str) -> String {
    format!("/users?$filter={}&$select={select}&$top=999&$count=true", urlencoding::encode(filter))
}

// ---------------------------------------------------------------- roles

/// Job titles starting with `query`, or held by people in a department starting
/// with `query`, with how many enabled accounts have each. Most common first.
#[tauri::command]
pub async fn search_roles(state: State<'_, AppState>, query: String) -> Res<Vec<Value>> {
    let q = query.trim();
    if q.chars().count() < 2 {
        return Ok(vec![]);
    }
    let qq = quote(q);
    let sel = "id,jobTitle,department,accountEnabled";
    let p_title = users_where(&format!("startswith(jobTitle,'{qq}')"), sel);
    let p_dept = users_where(&format!("startswith(department,'{qq}')"), sel);
    let (by_title, by_dept) = tokio::join!(graph::get_eventual(&state, &p_title), graph::get_eventual(&state, &p_dept));
    let by_title = by_title?;
    // title -> (count, department -> count)
    let mut roles: HashMap<String, (String, usize, HashMap<String, usize>)> = HashMap::new();
    let mut seen = std::collections::HashSet::new();
    for v in [Some(by_title), by_dept.ok()].into_iter().flatten() {
        for u in v["value"].as_array().into_iter().flatten() {
            let title = s(u, "jobTitle").trim().to_string();
            if title.is_empty() || u["accountEnabled"] == false || !seen.insert(s(u, "id")) {
                continue;
            }
            let e = roles.entry(title.to_lowercase()).or_insert_with(|| (title.clone(), 0, HashMap::new()));
            e.1 += 1;
            let d = s(u, "department").trim().to_string();
            if !d.is_empty() {
                *e.2.entry(d).or_default() += 1;
            }
        }
    }
    let mut out: Vec<Value> = roles
        .into_values()
        .map(|(title, n, depts)| {
            let mut d: Vec<(String, usize)> = depts.into_iter().collect();
            d.sort_by_key(|x| std::cmp::Reverse(x.1));
            json!({ "jobTitle": title, "count": n, "departments": d.into_iter().take(3).map(|x| x.0).collect::<Vec<_>>() })
        })
        .collect();
    out.sort_by(|a, b| b["count"].as_u64().cmp(&a["count"].as_u64()).then_with(|| a["jobTitle"].as_str().cmp(&b["jobTitle"].as_str())));
    out.truncate(8);
    Ok(out)
}

/// Most common non-empty value and how many had it.
fn most_common<'a>(vals: impl Iterator<Item = &'a str>) -> Option<(String, usize)> {
    let mut m: HashMap<String, (String, usize)> = HashMap::new();
    for v in vals.map(str::trim).filter(|v| !v.is_empty()) {
        let e = m.entry(v.to_lowercase()).or_insert_with(|| (v.to_string(), 0));
        e.1 += 1;
    }
    m.into_values().max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
}

const TEMPLATE_SAMPLE: usize = 15;

/// What people with this exact job title have in common: the usual department,
/// office, location and manager, and every group and directly assigned licence
/// with how many of them have it. Uses up to 15 of the most recently created
/// enabled accounts, since newer accounts best reflect the current setup.
#[tauri::command]
pub async fn role_template(state: State<'_, AppState>, job_title: String) -> Res<Value> {
    let title = job_title.trim();
    if title.is_empty() {
        return Err("Choose a role".into());
    }
    let sel = "id,displayName,userPrincipalName,department,companyName,officeLocation,city,country,usageLocation,createdDateTime,licenseAssignmentStates";
    let path = users_where(&format!("jobTitle eq '{}' and accountEnabled eq true", quote(title)), sel);
    let mut users = graph::get_eventual(&state, &path).await?["value"].as_array().cloned().unwrap_or_default();
    if users.is_empty() {
        return Err(format!("Nobody with an enabled account has the job title '{title}'"));
    }
    let total = users.len();
    users.sort_by_key(|u| std::cmp::Reverse(s(u, "createdDateTime")));
    users.truncate(TEMPLATE_SAMPLE);
    let n = users.len();

    let mut items = Vec::new();
    for u in &users {
        let id = seg(&s(u, "id"));
        items.push(BatchItem::get(format!("/users/{id}/memberOf?$top=999")));
        items.push(BatchItem::get(format!("/users/{id}/manager?$select=id,displayName,userPrincipalName")));
    }
    let res = graph::batch(&state, items, |_| {}).await;

    let mut groups: HashMap<String, (Value, usize)> = HashMap::new();
    let mut managers: Vec<String> = Vec::new();
    let mut manager_names: HashMap<String, String> = HashMap::new();
    for pair in res.chunks(2) {
        if let Some(r) = pair.first().filter(|r| r.ok()) {
            for g in r.body["value"].as_array().into_iter().flatten().filter(|o| o["@odata.type"] == "#microsoft.graph.group") {
                let e = groups.entry(s(g, "id")).or_insert_with(|| (annotate_group(g), 0));
                e.1 += 1;
            }
        }
        if let Some(r) = pair.get(1).filter(|r| r.ok()) {
            let upn = s(&r.body, "userPrincipalName");
            if !upn.is_empty() {
                manager_names.insert(upn.to_lowercase(), s(&r.body, "displayName"));
                managers.push(upn);
            }
        }
    }

    // Directly assigned licences (group-based ones follow the group memberships).
    let mut lic: HashMap<String, usize> = HashMap::new();
    for u in &users {
        for st in u["licenseAssignmentStates"].as_array().into_iter().flatten() {
            if st["assignedByGroup"].is_null() && s(st, "state") != "Error" {
                *lic.entry(s(st, "skuId")).or_default() += 1;
            }
        }
    }

    let field = |k: &str| most_common(users.iter().map(|u| u[k].as_str().unwrap_or(""))).map(|(v, c)| json!({ "value": v, "count": c }));
    let manager = most_common(managers.iter().map(String::as_str)).map(|(v, c)| {
        json!({ "value": v, "count": c, "name": manager_names.get(&v.to_lowercase()).cloned().unwrap_or_default() })
    });
    let mut groups: Vec<Value> = groups
        .into_values()
        .map(|(mut g, c)| {
            g["count"] = json!(c);
            g
        })
        .collect();
    groups.sort_by(|a, b| b["count"].as_u64().cmp(&a["count"].as_u64()).then_with(|| a["displayName"].as_str().cmp(&b["displayName"].as_str())));
    let mut licences: Vec<Value> = lic.into_iter().filter(|(k, _)| !k.is_empty()).map(|(k, c)| json!({ "skuId": k, "count": c })).collect();
    licences.sort_by(|a, b| b["count"].as_u64().cmp(&a["count"].as_u64()));

    Ok(json!({
        "jobTitle": title,
        "total": total,
        "sample": n,
        "people": users.iter().map(|u| json!({ "id": s(u, "id"), "displayName": s(u, "displayName") })).collect::<Vec<_>>(),
        "fields": {
            "department": field("department"),
            "companyName": field("companyName"),
            "officeLocation": field("officeLocation"),
            "city": field("city"),
            "country": field("country"),
            "usageLocation": field("usageLocation"),
            "manager": manager,
        },
        "groups": groups,
        "licences": licences,
    }))
}

// ---------------------------------------------------------------- Exchange follow-up

#[derive(Deserialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct SharedAccess {
    pub address: String,
    pub send_as: bool,
}

#[derive(Clone, Debug)]
enum Step {
    DistributionList { id: String, name: String },
    FullAccess { mailbox: String },
    SendAs { mailbox: String },
}

impl Step {
    fn label(&self) -> String {
        match self {
            Step::DistributionList { name, .. } => format!("distribution list {name}"),
            Step::FullAccess { mailbox } => format!("Full Access to {mailbox}"),
            Step::SendAs { mailbox } => format!("Send As on {mailbox}"),
        }
    }
    fn audit_action(&self) -> &'static str {
        match self {
            Step::DistributionList { .. } => "Add to distribution list",
            Step::FullAccess { .. } => "Mailbox permission: add Full Access",
            Step::SendAs { .. } => "Mailbox permission: add Send As",
        }
    }
    async fn run(&self, app: &AppHandle, state: &AppState, upn: &str) -> Result<(), String> {
        let r = match self {
            Step::DistributionList { id, .. } => {
                exo::invoke(app, state, "Add-DistributionGroupMember", json!({ "Identity": id, "Member": upn, "BypassSecurityGroupManagerCheck": true })).await
            }
            Step::FullAccess { mailbox } => {
                exo::invoke(app, state, "Add-MailboxPermission", json!({
                    "Identity": mailbox, "User": upn, "AccessRights": ["FullAccess"], "InheritanceType": "All", "AutoMapping": true,
                }))
                .await
            }
            Step::SendAs { mailbox } => {
                exo::invoke(app, state, "Add-RecipientPermission", json!({ "Identity": mailbox, "Trustee": upn, "AccessRights": ["SendAs"], "Confirm": false })).await
            }
        };
        match r {
            Ok(_) => Ok(()),
            Err(e) if e.to_lowercase().contains("already") => Ok(()),
            Err(e) => Err(e),
        }
    }
}

/// Errors Exchange gives while a new account hasn't reached it yet.
fn not_there_yet(e: &str) -> bool {
    let l = e.to_lowercase();
    ["couldn't be found", "could not be found", "couldn't find", "not found", "doesn't exist", "does not exist", "isn't a valid", "is not a valid", "no mailbox", "isn't a mailbox", "not a mail"]
        .iter()
        .any(|p| l.contains(p))
}

const FOLLOWUP_ROUNDS: u32 = 20;
const FOLLOWUP_GAP: Duration = Duration::from_secs(30);

/// Builds the steps for one new user: distribution lists, then Full Access and
/// Send As on shared mailboxes.
fn steps_for(dls: &[(String, String)], shared: &[SharedAccess]) -> Vec<Step> {
    let mut steps: Vec<Step> = dls.iter().map(|(id, name)| Step::DistributionList { id: id.clone(), name: name.clone() }).collect();
    for m in shared {
        steps.push(Step::FullAccess { mailbox: m.address.clone() });
        if m.send_as {
            steps.push(Step::SendAs { mailbox: m.address.clone() });
        }
    }
    steps
}

/// Display names for distribution list IDs (falls back to the ID).
pub async fn list_names(state: &AppState, ids: &[String]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for id in ids {
        let name = graph::get(state, &format!("/groups/{}?$select=displayName", seg(id))).await.map(|g| s(&g, "displayName")).unwrap_or_default();
        out.push((id.clone(), if name.is_empty() { id.clone() } else { name }));
    }
    out
}

/// Runs the Exchange steps for newly created users in the background. Exchange
/// usually sees a new account within a few minutes, so steps that fail because
/// the account isn't there yet are retried every 30 seconds for up to 10 minutes.
/// Stops if you switch to another tenant. Emits `exchange-followup` per user when
/// finished, and audits every step.
pub fn spawn_followup(app: AppHandle, who: SessionInfo, upns: Vec<String>, dls: Vec<(String, String)>, shared: Vec<SharedAccess>) {
    let steps = steps_for(&dls, &shared);
    if steps.is_empty() || upns.is_empty() {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        // (user, step, last error)
        let mut pending: Vec<(String, Step, String)> = upns.iter().flat_map(|u| steps.iter().map(move |st| (u.clone(), st.clone(), String::new()))).collect();
        let mut done: HashMap<String, Vec<String>> = HashMap::new();
        let mut failed: HashMap<String, Vec<String>> = HashMap::new();
        let mut stopped = false;
        tokio::time::sleep(Duration::from_secs(20)).await;
        for round in 0..FOLLOWUP_ROUNDS {
            if state.who().await.tenant_id != who.tenant_id {
                stopped = true;
                break;
            }
            let mut next = Vec::new();
            for (upn, step, _) in pending {
                match step.run(&app, &state, &upn).await {
                    Ok(()) => {
                        audit::record(&app, &who, step.audit_action(), &upn, true, &format!("{} (new account)", step.label()));
                        done.entry(upn).or_default().push(step.label());
                    }
                    Err(e) if not_there_yet(&e) && round + 1 < FOLLOWUP_ROUNDS => next.push((upn, step, e)),
                    Err(e) => {
                        audit::record(&app, &who, step.audit_action(), &upn, false, &format!("{}: {e}", step.label()));
                        failed.entry(upn).or_default().push(format!("{}: {e}", step.label()));
                    }
                }
            }
            pending = next;
            if pending.is_empty() {
                break;
            }
            tokio::time::sleep(FOLLOWUP_GAP).await;
        }
        for (upn, step, e) in pending {
            let why = if stopped {
                "stopped because you switched tenant; add it from their lookup page".to_string()
            } else {
                format!("Exchange still didn't have the account after 10 minutes ({e}). Does it have an Exchange Online licence?")
            };
            audit::record(&app, &who, step.audit_action(), &upn, false, &format!("{}: {why}", step.label()));
            failed.entry(upn).or_default().push(format!("{}: {why}", step.label()));
        }
        for upn in &upns {
            let _ = app.emit("exchange-followup", json!({
                "user": upn,
                "tenant": who.tenant_name,
                "done": done.get(upn).cloned().unwrap_or_default(),
                "failed": failed.get(upn).cloned().unwrap_or_default(),
            }));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn most_common_value() {
        let v = ["Sales", "sales", "", "Marketing", "Sales "];
        assert_eq!(most_common(v.iter().copied()), Some(("Sales".to_string(), 3)));
        assert_eq!(most_common(["", " "].iter().copied()), None);
    }

    #[test]
    fn followup_steps() {
        let st = steps_for(
            &[("g1".into(), "All staff".into())],
            &[SharedAccess { address: "sales@contoso.com".into(), send_as: true }, SharedAccess { address: "hr@contoso.com".into(), send_as: false }],
        );
        let labels: Vec<String> = st.iter().map(Step::label).collect();
        assert_eq!(labels, ["distribution list All staff", "Full Access to sales@contoso.com", "Send As on sales@contoso.com", "Full Access to hr@contoso.com"]);
    }

    #[test]
    fn retryable_errors() {
        assert!(not_there_yet("Couldn't find object \"jo@contoso.com\". Please make sure that it was spelled correctly"));
        assert!(not_there_yet("The operation couldn't be performed because object 'jo' couldn't be found"));
        assert!(!not_there_yet("Access is denied"));
    }
}
