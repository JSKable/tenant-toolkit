//! Account creation helpers: finding a role (job title) to copy from, and building
//! a template from what most people in that role have in common. The Exchange
//! steps for new accounts live in `exqueue`.

use crate::commands::{annotate_group, s, Res};
use crate::graph::{self, seg, BatchItem};
use crate::state::AppState;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use tauri::State;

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

/// Every group across the people's `memberOf` results, annotated, with how many
/// of them are in it; most common first. Directory roles and admin units are skipped.
fn tally_groups(member_of: &[&Value]) -> Vec<Value> {
    let mut groups: HashMap<String, (Value, usize)> = HashMap::new();
    for body in member_of {
        for g in body["value"].as_array().into_iter().flatten().filter(|o| o["@odata.type"] == "#microsoft.graph.group") {
            groups.entry(s(g, "id")).or_insert_with(|| (annotate_group(g), 0)).1 += 1;
        }
    }
    let mut out: Vec<Value> = groups
        .into_values()
        .map(|(mut g, c)| {
            g["count"] = json!(c);
            g
        })
        .collect();
    out.sort_by(|a, b| b["count"].as_u64().cmp(&a["count"].as_u64()).then_with(|| a["displayName"].as_str().cmp(&b["displayName"].as_str())));
    out
}

/// Directly assigned licences and how many people have each; group-based ones
/// follow the group memberships and errored assignments don't count.
fn tally_licences(users: &[Value]) -> Vec<Value> {
    let mut lic: HashMap<String, usize> = HashMap::new();
    for u in users {
        for st in u["licenseAssignmentStates"].as_array().into_iter().flatten() {
            if st["assignedByGroup"].is_null() && s(st, "state") != "Error" {
                *lic.entry(s(st, "skuId")).or_default() += 1;
            }
        }
    }
    let mut out: Vec<Value> = lic.into_iter().filter(|(k, _)| !k.is_empty()).map(|(k, c)| json!({ "skuId": k, "count": c })).collect();
    out.sort_by(|a, b| b["count"].as_u64().cmp(&a["count"].as_u64()).then_with(|| a["skuId"].as_str().cmp(&b["skuId"].as_str())));
    out
}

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

    let mut member_of: Vec<&Value> = Vec::new();
    let mut managers: Vec<String> = Vec::new();
    let mut manager_names: HashMap<String, String> = HashMap::new();
    for pair in res.chunks(2) {
        if let Some(r) = pair.first().filter(|r| r.ok()) {
            member_of.push(&r.body);
        }
        if let Some(r) = pair.get(1).filter(|r| r.ok()) {
            let upn = s(&r.body, "userPrincipalName");
            if !upn.is_empty() {
                manager_names.insert(upn.to_lowercase(), s(&r.body, "displayName"));
                managers.push(upn);
            }
        }
    }

    let field = |k: &str| most_common(users.iter().map(|u| u[k].as_str().unwrap_or(""))).map(|(v, c)| json!({ "value": v, "count": c }));
    let manager = most_common(managers.iter().map(String::as_str)).map(|(v, c)| {
        json!({ "value": v, "count": c, "name": manager_names.get(&v.to_lowercase()).cloned().unwrap_or_default() })
    });
    let groups = tally_groups(&member_of);
    let licences = tally_licences(&users);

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
    fn group_tally() {
        let g = |id: &str, name: &str| json!({ "@odata.type": "#microsoft.graph.group", "id": id, "displayName": name, "groupTypes": [], "securityEnabled": true, "mailEnabled": false });
        let role = json!({ "@odata.type": "#microsoft.graph.directoryRole", "id": "r1", "displayName": "Global Administrator" });
        let a = json!({ "value": [g("1", "Sales"), g("2", "Sydney"), role] });
        let b = json!({ "value": [g("1", "Sales")] });
        let out = tally_groups(&[&a, &b]);
        let got: Vec<(String, u64)> = out.iter().map(|x| (s(x, "displayName"), x["count"].as_u64().unwrap())).collect();
        assert_eq!(got, [("Sales".to_string(), 2), ("Sydney".to_string(), 1)]);
        assert_eq!(out[0]["kind"], "Security");
    }

    #[test]
    fn licence_tally_counts_direct_only() {
        let u = |states: Value| json!({ "licenseAssignmentStates": states });
        let users = [
            u(json!([{ "skuId": "e3", "assignedByGroup": null, "state": "Active" }, { "skuId": "visio", "assignedByGroup": "g1", "state": "Active" }])),
            u(json!([{ "skuId": "e3", "assignedByGroup": null, "state": "Active" }])),
            u(json!([{ "skuId": "e5", "assignedByGroup": null, "state": "Error" }])),
        ];
        assert_eq!(tally_licences(&users), [json!({ "skuId": "e3", "count": 2 })]);
    }
}
