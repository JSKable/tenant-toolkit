use crate::audit;
use crate::commands::{audit_rows, dedupe, emit_progress, resolve_users, s, Res, RowResult};
use crate::graph::{self, seg, BatchItem};
use crate::state::AppState;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use tauri::{AppHandle, State};

/// Licences the tenant owns, with seat counts.
#[tauri::command]
pub async fn list_skus(state: State<'_, AppState>) -> Res<Vec<Value>> {
    let v = graph::get(&state, "/subscribedSkus?$select=skuId,skuPartNumber,prepaidUnits,consumedUnits,capabilityStatus,appliesTo").await?;
    let mut out: Vec<Value> = v["value"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter(|k| s(k, "appliesTo") == "User" && s(k, "capabilityStatus") != "Deleted")
        .map(|k| {
            let enabled = k["prepaidUnits"]["enabled"].as_i64().unwrap_or(0);
            let consumed = k["consumedUnits"].as_i64().unwrap_or(0);
            json!({
                "skuId": k["skuId"], "skuPartNumber": k["skuPartNumber"], "status": k["capabilityStatus"],
                "enabled": enabled, "consumed": consumed, "available": (enabled - consumed).max(0),
            })
        })
        .collect();
    out.sort_by_key(|k| s(k, "skuPartNumber"));
    Ok(out)
}

pub(crate) async fn sku_names(state: &AppState) -> HashMap<String, String> {
    graph::get(state, "/subscribedSkus?$select=skuId,skuPartNumber")
        .await
        .ok()
        .and_then(|v| v["value"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .map(|k| (s(k, "skuId").to_lowercase(), s(k, "skuPartNumber")))
        .collect()
}

fn names(ids: &[String], map: &HashMap<String, String>) -> String {
    ids.iter()
        .map(|i| map.get(&i.to_lowercase()).cloned().unwrap_or_else(|| i.clone()))
        .collect::<Vec<_>>()
        .join(", ")
}

fn assign_body(add: &[String], remove: &[String]) -> Value {
    json!({
        "addLicenses": add.iter().map(|id| json!({ "skuId": id, "disabledPlans": [] })).collect::<Vec<_>>(),
        "removeLicenses": remove,
    })
}

/// Adds/removes licences for one user (used by the lookup page).
#[tauri::command]
pub async fn set_user_licenses(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    add: Vec<String>,
    remove: Vec<String>,
) -> Res<()> {
    if add.is_empty() && remove.is_empty() {
        return Ok(());
    }
    let who = state.who().await;
    let map = sku_names(&state).await;
    let user = graph::get(&state, &format!("/users/{}?$select=userPrincipalName,usageLocation", seg(&id))).await?;
    let upn = s(&user, "userPrincipalName");
    if !add.is_empty() && s(&user, "usageLocation").is_empty() {
        return Err("Set a usage location on this user before assigning licences".into());
    }
    let detail = format!("Added: {} | Removed: {}", names(&add, &map), names(&remove, &map));
    let r = graph::post(&state, &format!("/users/{}/assignLicense", seg(&id)), &assign_body(&add, &remove)).await;
    audit::record(&app, &who, "Change licences", &upn, r.is_ok(), &match &r {
        Ok(_) => detail,
        Err(e) => format!("{detail} | {e}"),
    });
    r.map(|_| ())
}

#[tauri::command]
pub async fn bulk_licenses(
    app: AppHandle,
    state: State<'_, AppState>,
    users: Vec<String>,
    add: Vec<String>,
    remove: Vec<String>,
    dry_run: bool,
) -> Res<Vec<RowResult>> {
    let op = "license";
    let inputs = dedupe(users);
    if inputs.is_empty() {
        return Err("Add at least one user".into());
    }
    if add.is_empty() && remove.is_empty() {
        return Err("Choose at least one licence".into());
    }
    let map = sku_names(&state).await;
    let resolved = resolve_users(&app, &state, op, &inputs).await;

    let mut results = Vec::with_capacity(inputs.len());
    let mut work: Vec<(usize, Vec<String>, Vec<String>)> = Vec::new();
    let mut seen = HashSet::new();
    for (i, r) in resolved.into_iter().enumerate() {
        let mut row = RowResult::new(&inputs[i]);
        match r {
            Err(e) => row.set("failed", e),
            Ok(u) => {
                row.fill_user(&u);
                let has: HashSet<String> = u["assignedLicenses"]
                    .as_array()
                    .map(|a| a.iter().map(|l| s(l, "skuId").to_lowercase()).collect())
                    .unwrap_or_default();
                let to_add: Vec<String> = add.iter().filter(|x| !has.contains(&x.to_lowercase())).cloned().collect();
                let to_remove: Vec<String> = remove.iter().filter(|x| has.contains(&x.to_lowercase())).cloned().collect();
                if !seen.insert(row.object_id.clone()) {
                    row.set("skipped", "Same user as another row");
                } else if to_add.is_empty() && to_remove.is_empty() {
                    row.set("skipped", "Nothing to change");
                } else if !to_add.is_empty() && s(&u, "usageLocation").is_empty() {
                    row.set("failed", "No usage location set on this user");
                } else {
                    let mut parts = Vec::new();
                    if !to_add.is_empty() {
                        parts.push(format!("add {}", names(&to_add, &map)));
                    }
                    if !to_remove.is_empty() {
                        parts.push(format!("remove {}", names(&to_remove, &map)));
                    }
                    let summary = parts.join("; ");
                    if dry_run {
                        row.set("ready", format!("Will {summary}"));
                    } else {
                        row.message = summary;
                        work.push((i, to_add, to_remove));
                    }
                }
            }
        }
        results.push(row);
    }

    if !work.is_empty() {
        let total = work.len();
        let items = work
            .iter()
            .map(|(i, a, r)| BatchItem::post(format!("/users/{}/assignLicense", results[*i].object_id), assign_body(a, r)))
            .collect();
        let res = graph::batch(&state, items, |d| emit_progress(&app, op, d, total, "Updating licences")).await;
        for (k, r) in res.into_iter().enumerate() {
            let row = &mut results[work[k].0];
            let summary = row.message.clone();
            if r.ok() {
                row.set("success", format!("Done: {summary}"));
            } else {
                row.set("failed", r.error());
            }
        }
        let who = state.who().await;
        audit_rows(&app, &who, "Change licences", &results);
    }
    Ok(results)
}
