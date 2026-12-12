//! Exchange Online Protection through the admin REST endpoint (see exo.rs):
//! quarantined messages (search, preview, release, delete) and the Tenant
//! Allow/Block List (senders, URLs, file hashes). Every change is audited.

use crate::audit;
use crate::commands::Res;
use crate::exchange::{date, list, rows, txt};
use crate::exo;
use crate::state::AppState;
use chrono::{Duration as CDuration, Utc};
use serde_json::{json, Value};
use tauri::{AppHandle, State};

fn hint(e: String) -> String {
    let l = e.to_lowercase();
    if (l.contains("access") && l.contains("denied")) || l.contains("not authorized") || l.contains("permission") {
        format!("{e} Quarantine and the allow/block list need a role such as Security Administrator, Security Operator or Exchange Administrator.")
    } else {
        e
    }
}

const TYPES: [&str; 7] = ["Spam", "Bulk", "Phish", "HighConfPhish", "Malware", "TransportRule", "SPOMalware"];

/// Searches quarantine. `days` is 1..30 back from now; `kind` is one of TYPES or empty.
/// `released`: "no" (default), "yes" or "any".
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn search_quarantine(
    app: AppHandle,
    state: State<'_, AppState>,
    recipient: String,
    sender: String,
    subject: String,
    days: u32,
    kind: String,
    released: String,
) -> Res<Vec<Value>> {
    let days = days.clamp(1, 30) as i64;
    let fmt = |d: chrono::DateTime<Utc>| d.format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let mut p = json!({
        "StartReceivedDate": fmt(Utc::now() - CDuration::days(days)),
        "EndReceivedDate": fmt(Utc::now() + CDuration::minutes(5)),
        "PageSize": 1000,
    });
    if !recipient.trim().is_empty() {
        p["RecipientAddress"] = json!([recipient.trim()]);
    }
    if !sender.trim().is_empty() {
        p["SenderAddress"] = json!([sender.trim()]);
    }
    if !subject.trim().is_empty() {
        p["Subject"] = json!(subject.trim());
    }
    if !kind.is_empty() {
        if !TYPES.contains(&kind.as_str()) {
            return Err("Unknown quarantine type".into());
        }
        p["QuarantineTypes"] = json!([kind]);
    }
    match released.as_str() {
        "yes" => p["ReleaseStatus"] = json!(["Released"]),
        "any" => {}
        _ => p["ReleaseStatus"] = json!(["NotReleased", "Requested", "Denied", "Error"]),
    }
    let res = exo::invoke(&app, &state, "Get-QuarantineMessage", p).await.map_err(hint)?;
    let mut out: Vec<Value> = rows(res)
        .iter()
        .map(|m| json!({
            "id": txt(m, "Identity"),
            "received": date(m, "ReceivedTime"),
            "sender": txt(m, "SenderAddress"),
            "recipients": list(m, "RecipientAddress"),
            "subject": txt(m, "Subject"),
            "type": txt(m, "QuarantineTypes").split(',').next().unwrap_or("").trim().to_string(),
            "typeLabel": txt(m, "Type"),
            "policy": txt(m, "PolicyName"),
            "policyType": txt(m, "PolicyType"),
            "expires": date(m, "Expires"),
            "releaseStatus": txt(m, "ReleaseStatus"),
            "releasedTo": list(m, "ReleasedUser"),
            "direction": txt(m, "Direction"),
            "messageId": txt(m, "MessageId"),
            "size": m["Size"],
        }))
        .collect();
    out.sort_by(|a, b| b["received"].as_str().cmp(&a["received"].as_str()));
    Ok(out)
}

/// Message text and headers, for deciding whether it's safe to release. The UI
/// shows the body as plain text only, never as HTML.
#[tauri::command]
pub async fn quarantine_preview(app: AppHandle, state: State<'_, AppState>, id: String) -> Res<Value> {
    let st: &AppState = &state;
    let (preview, header) = tokio::join!(
        exo::invoke(&app, st, "Preview-QuarantineMessage", json!({ "Identity": id })),
        exo::invoke(&app, st, "Get-QuarantineMessageHeader", json!({ "Identity": id })),
    );
    let p = rows(preview.map_err(hint)?).into_iter().next().unwrap_or(Value::Null);
    let header = header.ok().and_then(|h| rows(h).into_iter().next()).map(|h| txt(&h, "Header")).unwrap_or_default();
    let who = state.who().await;
    audit::record(&app, &who, "Preview quarantined message", &txt(&p, "Subject"), true, &id);
    Ok(json!({
        "subject": txt(&p, "Subject"),
        "from": txt(&p, "SenderAddress"),
        "to": list(&p, "ToRecipients"),
        "cc": list(&p, "Cc"),
        "received": date(&p, "ReceivedTime"),
        "isHtml": p["IsHtml"] == true,
        "body": txt(&p, "Body"),
        "attachments": list(&p, "Attachment"),
        "header": header,
    }))
}

/// action: release | delete. `allow_sender` (release only) stops future mail from
/// the sender being quarantined for the recipients; `report` sends it to Microsoft
/// as a false positive.
#[tauri::command]
pub async fn quarantine_action(
    app: AppHandle,
    state: State<'_, AppState>,
    ids: Vec<String>,
    action: String,
    allow_sender: bool,
    report: bool,
) -> Res<Vec<Value>> {
    if ids.is_empty() {
        return Err("Select at least one message".into());
    }
    if ids.len() > 200 {
        return Err("Select at most 200 messages at a time".into());
    }
    let who = state.who().await;
    let mut out = Vec::new();
    for (i, id) in ids.iter().enumerate() {
        crate::commands::emit_progress(&app, "quarantine", i, ids.len(), if action == "delete" { "Deleting" } else { "Releasing" });
        let r = match action.as_str() {
            "release" => {
                let mut p = json!({ "Identity": id, "ReleaseToAll": true });
                if allow_sender {
                    p["AllowSender"] = json!(true);
                }
                if report {
                    p["ReportFalsePositive"] = json!(true);
                }
                exo::invoke(&app, &state, "Release-QuarantineMessage", p).await.map(|_| "Released to all recipients".to_string())
            }
            "delete" => exo::invoke(&app, &state, "Delete-QuarantineMessage", json!({ "Identity": id, "Confirm": false }))
                .await
                .map(|_| "Deleted".to_string()),
            _ => return Err("Unknown action".into()),
        }
        .map_err(hint);
        audit::record(&app, &who, if action == "delete" { "Delete quarantined message" } else { "Release quarantined message" }, id, r.is_ok(),
            &match &r { Ok(m) if allow_sender => format!("{m}; sender allowed"), Ok(m) => m.clone(), Err(e) => e.clone() });
        out.push(match r {
            Ok(m) => json!({ "id": id, "ok": true, "message": m }),
            Err(e) => json!({ "id": id, "ok": false, "message": e }),
        });
    }
    crate::commands::emit_progress(&app, "quarantine", ids.len(), ids.len(), "Done");
    Ok(out)
}

// ---------------------------------------------------------------- tenant allow/block list

fn list_type(t: &str) -> Res<&'static str> {
    match t {
        "Sender" => Ok("Sender"),
        "Url" => Ok("Url"),
        "FileHash" => Ok("FileHash"),
        _ => Err("Unknown list type".into()),
    }
}

#[tauri::command]
pub async fn list_allow_block(app: AppHandle, state: State<'_, AppState>, kind: String) -> Res<Vec<Value>> {
    let lt = list_type(&kind)?;
    let res = exo::invoke(&app, &state, "Get-TenantAllowBlockListItems", json!({ "ListType": lt })).await.map_err(hint)?;
    let mut out: Vec<Value> = rows(res)
        .iter()
        .map(|e| json!({
            "id": txt(e, "Identity"),
            "value": txt(e, "Value"),
            "action": txt(e, "Action"),
            "notes": txt(e, "Notes"),
            "expires": date(e, "ExpirationDate"),
            "modified": date(e, "LastModifiedDateTime"),
            "lastUsed": date(e, "LastUsedDate"),
            "subType": txt(e, "ListSubType"),
        }))
        .collect();
    out.sort_by_key(|e| e["value"].as_str().unwrap_or("").to_lowercase());
    Ok(out)
}

/// action: Allow | Block. expiry: "never", "lastUsed45" (allow only: removed
/// 45 days after it was last needed) or a number of days.
#[tauri::command]
pub async fn add_allow_block(
    app: AppHandle,
    state: State<'_, AppState>,
    kind: String,
    entries: Vec<String>,
    action: String,
    expiry: String,
    notes: String,
) -> Res<String> {
    let who = state.who().await;
    let lt = list_type(&kind)?;
    let entries: Vec<String> = entries.iter().map(|e| e.trim().to_string()).filter(|e| !e.is_empty()).collect();
    let r: Res<String> = async {
        if entries.is_empty() {
            return Err("Enter at least one entry".to_string());
        }
        if entries.len() > 20 {
            return Err("Add at most 20 entries at a time".into());
        }
        let mut p = json!({ "ListType": lt, "Entries": entries });
        match action.as_str() {
            "Block" => p["Block"] = json!(true),
            "Allow" => p["Allow"] = json!(true),
            _ => return Err("Choose allow or block".into()),
        }
        match expiry.as_str() {
            "never" => p["NoExpiration"] = json!(true),
            "lastUsed45" if action == "Allow" => p["RemoveAfter"] = json!(45),
            d => {
                let days: i64 = d.parse().ok().filter(|n| (1..=365).contains(n)).ok_or("Choose when the entry expires")?;
                p["ExpirationDate"] = json!((Utc::now() + CDuration::days(days)).format("%Y-%m-%dT%H:%M:%SZ").to_string());
            }
        }
        if !notes.trim().is_empty() {
            p["Notes"] = json!(notes.trim());
        }
        exo::invoke(&app, &state, "New-TenantAllowBlockListItems", p).await.map_err(hint)?;
        Ok(format!("{} {} {}", if action == "Block" { "Blocked" } else { "Allowed" }, entries.len(), if entries.len() == 1 { "entry" } else { "entries" }))
    }
    .await;
    audit::record(&app, &who, &format!("Tenant {} list: add", if action == "Block" { "block" } else { "allow" }), &entries.join(", "), r.is_ok(),
        &match &r { Ok(m) => format!("{m} ({lt}, expiry {expiry})"), Err(e) => e.clone() });
    r
}

#[tauri::command]
pub async fn remove_allow_block(app: AppHandle, state: State<'_, AppState>, kind: String, ids: Vec<String>, values: Vec<String>) -> Res<String> {
    let who = state.who().await;
    let lt = list_type(&kind)?;
    let r = exo::invoke(&app, &state, "Remove-TenantAllowBlockListItems", json!({ "ListType": lt, "Ids": ids }))
        .await
        .map_err(hint)
        .map(|_| format!("Removed {} {}", ids.len(), if ids.len() == 1 { "entry" } else { "entries" }));
    audit::record(&app, &who, "Tenant allow/block list: remove", &values.join(", "), r.is_ok(), &match &r { Ok(m) => m.clone(), Err(e) => e.clone() });
    r
}
