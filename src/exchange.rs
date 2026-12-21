//! Exchange Online helpdesk tasks through the admin REST endpoint (see exo.rs):
//! message trace, mailbox size/archive/quota, mailbox and calendar permissions,
//! forwarding and inbox rules, automatic replies, email addresses and mailbox
//! settings, and shared mailboxes. Every change is audited.

use crate::audit;
use crate::commands::{verified_domains, Res};
use crate::exo;
use crate::state::AppState;
use serde_json::{json, Value};
use std::time::Duration;
use tauri::{AppHandle, State};

/// Exchange returns either {"value": [...]} or a single object.
pub(crate) fn rows(v: Value) -> Vec<Value> {
    match v {
        Value::Null => vec![],
        Value::Array(a) => a,
        Value::Object(mut o) => {
            if o.contains_key("value") || o.contains_key("@odata.context") {
                match o.remove("value") {
                    Some(Value::Array(a)) => a,
                    Some(Value::Null) | None => vec![],
                    Some(x) => vec![x],
                }
            } else {
                vec![Value::Object(o)]
            }
        }
        other => vec![other],
    }
}

/// String value of a property; objects use DisplayName/Name, arrays are joined.
pub(crate) fn txt(v: &Value, k: &str) -> String {
    show(&v[k])
}

fn show(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::Array(a) => a.iter().map(show).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", "),
        Value::Object(o) => ["DisplayName", "Name", "PrimarySmtpAddress", "Identity"]
            .iter()
            .find_map(|k| o.get(*k).map(show).filter(|s| !s.is_empty()))
            .unwrap_or_default(),
    }
}

pub(crate) fn list(v: &Value, k: &str) -> Vec<String> {
    match &v[k] {
        Value::Array(a) => a.iter().map(show).filter(|s| !s.is_empty()).collect(),
        Value::Null => vec![],
        other => {
            let s = show(other);
            if s.is_empty() { vec![] } else { vec![s] }
        }
    }
}

/// Exchange dates arrive as ISO 8601, or as "/Date(1700000000000)/" from some
/// cmdlets. Returns ISO 8601 (UTC) either way; anything else is passed through.
pub(crate) fn date(v: &Value, k: &str) -> String {
    let raw = txt(v, k);
    let ms = raw.strip_prefix("/Date(").and_then(|r| r.split([')', '+', '-']).next()).and_then(|n| n.parse::<i64>().ok());
    match ms.and_then(chrono::DateTime::from_timestamp_millis) {
        Some(d) => d.format("%Y-%m-%dT%H:%M:%SZ").to_string(),
        None => raw,
    }
}

/// Plain text to the simple HTML Exchange stores automatic replies as.
pub(crate) fn text_to_html(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace("\r\n", "\n").replace('\n', "<br>")
}

/// "1.234 GB (1,325,000,000 bytes)" -> 1325000000; "Unlimited" -> None.
pub(crate) fn bytes(s: &str) -> Option<u64> {
    let inner = s.split('(').nth(1)?.split(' ').next()?;
    inner.replace(',', "").parse().ok()
}

async fn who(state: &AppState) -> crate::state::SessionInfo {
    state.who().await
}

pub(crate) fn missing_cmdlet(e: &str) -> bool {
    let l = e.to_lowercase();
    l.contains("not recognized") || l.contains("isn't recognized") || (l.contains("cmdlet") && l.contains("not found"))
}

// ---------------------------------------------------------------- message trace

/// Searches mail flow. Dates are ISO 8601 (UTC); Exchange keeps 90 days and
/// each search can cover up to 10 days.
#[tauri::command]
#[allow(clippy::too_many_arguments)] // a Tauri command takes each search field as its own argument
pub async fn message_trace(
    app: AppHandle,
    state: State<'_, AppState>,
    sender: String,
    recipient: String,
    start: String,
    end: String,
    status: Option<String>,
    subject: Option<String>,
) -> Res<Vec<Value>> {
    let mut p = json!({ "StartDate": start, "EndDate": end });
    if !sender.trim().is_empty() {
        p["SenderAddress"] = json!(sender.trim());
    }
    if !recipient.trim().is_empty() {
        p["RecipientAddress"] = json!(recipient.trim());
    }
    if let Some(s) = status.filter(|s| !s.is_empty()) {
        p["Status"] = json!(s);
    }
    let mut v2 = p.clone();
    v2["ResultSize"] = json!(5000);
    if let Some(s) = subject.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        v2["Subject"] = json!(s);
        v2["SubjectFilterType"] = json!("Contains");
    }
    let res = match exo::invoke(&app, &state, "Get-MessageTraceV2", v2).await {
        Err(e) if missing_cmdlet(&e) => {
            let mut v1 = p;
            v1["PageSize"] = json!(5000);
            exo::invoke(&app, &state, "Get-MessageTrace", v1).await?
        }
        other => other?,
    };
    let needle = subject.unwrap_or_default().trim().to_lowercase();
    let mut out: Vec<Value> = rows(res)
        .iter()
        .filter(|m| needle.is_empty() || txt(m, "Subject").to_lowercase().contains(&needle))
        .map(|m| json!({
            "received": txt(m, "Received"),
            "sender": txt(m, "SenderAddress"),
            "recipient": txt(m, "RecipientAddress"),
            "subject": txt(m, "Subject"),
            "status": txt(m, "Status"),
            "traceId": txt(m, "MessageTraceId"),
            "messageId": txt(m, "MessageId"),
            "fromIp": txt(m, "FromIP"),
            "size": m["Size"],
        }))
        .collect();
    out.sort_by(|a, b| b["received"].as_str().cmp(&a["received"].as_str()));
    Ok(out)
}

#[tauri::command]
pub async fn message_trace_detail(app: AppHandle, state: State<'_, AppState>, trace_id: String, recipient: String) -> Res<Vec<Value>> {
    let p = json!({ "MessageTraceId": trace_id, "RecipientAddress": recipient });
    let res = match exo::invoke(&app, &state, "Get-MessageTraceDetailV2", p.clone()).await {
        Err(e) if missing_cmdlet(&e) => exo::invoke(&app, &state, "Get-MessageTraceDetail", p).await?,
        other => other?,
    };
    let mut ev: Vec<Value> = rows(res)
        .iter()
        .map(|e| json!({ "date": txt(e, "Date"), "event": txt(e, "Event"), "action": txt(e, "Action"), "detail": txt(e, "Detail") }))
        .collect();
    ev.sort_by(|a, b| a["date"].as_str().cmp(&b["date"].as_str()));
    Ok(ev)
}

// ---------------------------------------------------------------- mailbox

pub(crate) fn no_mailbox(e: String) -> String {
    let l = e.to_lowercase();
    if l.contains("couldn't be found") || l.contains("could not be found") || l.contains("not found") {
        "No Exchange Online mailbox was found. The user may not have a mailbox licence, or it's still being created.".into()
    } else {
        e
    }
}

/// Size, archive, quotas, forwarding and basic settings.
#[tauri::command]
pub async fn get_mailbox(app: AppHandle, state: State<'_, AppState>, identity: String) -> Res<Value> {
    let mbx = rows(exo::invoke(&app, &state, "Get-Mailbox", json!({ "Identity": identity })).await.map_err(no_mailbox)?)
        .into_iter()
        .next()
        .ok_or("No mailbox found")?;
    let stats = exo::invoke(&app, &state, "Get-MailboxStatistics", json!({ "Identity": identity }))
        .await
        .ok()
        .and_then(|v| rows(v).into_iter().next());
    let archive_on = txt(&mbx, "ArchiveStatus").eq_ignore_ascii_case("Active")
        || (!txt(&mbx, "ArchiveGuid").is_empty() && !txt(&mbx, "ArchiveGuid").starts_with("00000000"));
    let archive_stats = if archive_on {
        exo::invoke(&app, &state, "Get-MailboxStatistics", json!({ "Identity": identity, "Archive": true }))
            .await
            .ok()
            .and_then(|v| rows(v).into_iter().next())
    } else {
        None
    };
    let quota = |k: &str| {
        let raw = txt(&mbx, k);
        json!({ "raw": raw, "bytes": bytes(&raw) })
    };
    let size_of = |s: &Option<Value>| {
        s.as_ref().map(|s| {
            let raw = txt(s, "TotalItemSize");
            json!({ "raw": raw, "bytes": bytes(&raw), "items": s["ItemCount"], "deleted": bytes(&txt(s, "TotalDeletedItemSize")),
                "lastLogon": txt(s, "LastLogonTime"), "lastAction": txt(s, "LastUserActionTime") })
        })
    };
    let fwd_smtp = txt(&mbx, "ForwardingSmtpAddress");
    Ok(json!({
        "identity": identity,
        "displayName": txt(&mbx, "DisplayName"),
        "primarySmtp": txt(&mbx, "PrimarySmtpAddress"),
        "type": txt(&mbx, "RecipientTypeDetails"),
        "aliases": list(&mbx, "EmailAddresses").into_iter().filter(|a| a.starts_with("smtp:")).map(|a| a[5..].to_string()).collect::<Vec<_>>(),
        "hidden": mbx["HiddenFromAddressListsEnabled"],
        "dirSynced": mbx["IsDirSynced"],
        "size": size_of(&stats),
        "archive": {
            "enabled": archive_on,
            "autoExpanding": mbx["AutoExpandingArchiveEnabled"],
            "size": size_of(&archive_stats),
            "quota": quota("ArchiveQuota"),
        },
        "quotas": {
            "warning": quota("IssueWarningQuota"),
            "prohibitSend": quota("ProhibitSendQuota"),
            "prohibitSendReceive": quota("ProhibitSendReceiveQuota"),
            "recoverable": quota("RecoverableItemsQuota"),
        },
        "retentionPolicy": txt(&mbx, "RetentionPolicy"),
        "litigationHold": mbx["LitigationHoldEnabled"],
        "forwarding": {
            "smtp": fwd_smtp.strip_prefix("smtp:").or_else(|| fwd_smtp.strip_prefix("SMTP:")).unwrap_or(&fwd_smtp),
            "address": txt(&mbx, "ForwardingAddress"),
            "keepCopy": mbx["DeliverToMailboxAndForward"],
        },
    }))
}

/// Full Access, Send As, Send on Behalf and calendar permissions.
#[tauri::command]
pub async fn mailbox_permissions(app: AppHandle, state: State<'_, AppState>, identity: String) -> Res<Value> {
    let st: &AppState = &state;
    let (full, send_as, mbx, folders) = tokio::join!(
        exo::invoke(&app, st, "Get-MailboxPermission", json!({ "Identity": identity })),
        exo::invoke(&app, st, "Get-RecipientPermission", json!({ "Identity": identity })),
        exo::invoke(&app, st, "Get-Mailbox", json!({ "Identity": identity })),
        exo::invoke(&app, st, "Get-MailboxFolderStatistics", json!({ "Identity": identity, "FolderScope": "Calendar" })),
    );
    let full_access: Vec<Value> = rows(full.map_err(no_mailbox)?)
        .iter()
        .filter(|p| p["IsInherited"] != true && p["Deny"] != true)
        .filter(|p| !txt(p, "User").starts_with("NT AUTHORITY") && !txt(p, "User").starts_with("S-1-"))
        .filter(|p| list(p, "AccessRights").iter().any(|r| r.contains("FullAccess")))
        .map(|p| json!({ "user": txt(p, "User") }))
        .collect();
    let send_as: Vec<Value> = rows(send_as.unwrap_or(Value::Null))
        .iter()
        .filter(|p| p["IsInherited"] != true && !txt(p, "Trustee").starts_with("NT AUTHORITY"))
        .filter(|p| list(p, "AccessRights").iter().any(|r| r.contains("SendAs")))
        .map(|p| json!({ "user": txt(p, "Trustee") }))
        .collect();
    let on_behalf: Vec<Value> = mbx
        .ok()
        .and_then(|v| rows(v).into_iter().next())
        .map(|m| list(&m, "GrantSendOnBehalfTo"))
        .unwrap_or_default()
        .into_iter()
        .map(|u| json!({ "user": u }))
        .collect();

    // The calendar folder's name depends on the mailbox language.
    let cal_name = folders
        .ok()
        .map(rows)
        .unwrap_or_default()
        .iter()
        .find(|f| txt(f, "FolderType") == "Calendar")
        .map(|f| txt(f, "Name"))
        .unwrap_or_else(|| "Calendar".into());
    let folder = format!("{identity}:\\{cal_name}");
    let (calendar, calendar_note) = match exo::invoke(&app, st, "Get-MailboxFolderPermission", json!({ "Identity": folder })).await {
        Ok(v) => (
            rows(v)
                .iter()
                .map(|p| json!({ "user": txt(p, "User"), "rights": list(p, "AccessRights").join(", "), "flags": list(p, "SharingPermissionFlags").join(", ") }))
                .collect::<Vec<_>>(),
            Value::Null,
        ),
        Err(e) => (vec![], Value::String(e)),
    };
    Ok(json!({
        "fullAccess": full_access, "sendAs": send_as, "sendOnBehalf": on_behalf,
        "calendarFolder": folder, "calendar": calendar, "calendarNote": calendar_note,
    }))
}

/// kind: fullAccess | sendAs | sendOnBehalf
#[tauri::command]
pub async fn set_mailbox_permission(
    app: AppHandle,
    state: State<'_, AppState>,
    identity: String,
    kind: String,
    user: String,
    add: bool,
    auto_mapping: Option<bool>,
) -> Res<String> {
    let who = who(&state).await;
    let user = user.trim().to_string();
    if user.is_empty() {
        return Err("Choose a user".into());
    }
    let r: Res<String> = match kind.as_str() {
        "fullAccess" => {
            let mut p = json!({ "Identity": identity, "User": user, "AccessRights": ["FullAccess"], "InheritanceType": "All" });
            if add {
                p["AutoMapping"] = json!(auto_mapping.unwrap_or(true));
                exo::invoke(&app, &state, "Add-MailboxPermission", p).await.map(|_| format!("{user} now has Full Access"))
            } else {
                p["Confirm"] = json!(false);
                exo::invoke(&app, &state, "Remove-MailboxPermission", p).await.map(|_| format!("Removed Full Access for {user}"))
            }
        }
        "sendAs" => {
            let p = json!({ "Identity": identity, "Trustee": user, "AccessRights": ["SendAs"], "Confirm": false });
            if add {
                exo::invoke(&app, &state, "Add-RecipientPermission", p).await.map(|_| format!("{user} can now Send As"))
            } else {
                exo::invoke(&app, &state, "Remove-RecipientPermission", p).await.map(|_| format!("Removed Send As for {user}"))
            }
        }
        "sendOnBehalf" => set_on_behalf(&app, &state, &identity, &user, add).await,
        _ => Err("Unknown permission".into()),
    };
    let label = match kind.as_str() { "fullAccess" => "Full Access", "sendAs" => "Send As", _ => "Send on Behalf" };
    audit::record(&app, &who, &format!("{} mailbox permission", if add { "Grant" } else { "Remove" }), &identity, r.is_ok(),
        &match &r { Ok(_) => format!("{label}: {user}"), Err(e) => format!("{label} for {user}: {e}") });
    r
}

/// GrantSendOnBehalfTo is a list; rebuild it with addresses that resolve uniquely.
async fn set_on_behalf(app: &AppHandle, state: &AppState, identity: &str, user: &str, add: bool) -> Res<String> {
    let mbx = rows(exo::invoke(app, state, "Get-Mailbox", json!({ "Identity": identity })).await?).into_iter().next().ok_or("No mailbox found")?;
    let mut current: Vec<String> = Vec::new();
    for entry in list(&mbx, "GrantSendOnBehalfTo") {
        let smtp = exo::invoke(app, state, "Get-Recipient", json!({ "Identity": entry }))
            .await
            .ok()
            .and_then(|v| rows(v).into_iter().next())
            .map(|r| txt(&r, "PrimarySmtpAddress"))
            .filter(|s| !s.is_empty())
            .unwrap_or(entry);
        current.push(smtp);
    }
    let target = exo::invoke(app, state, "Get-Recipient", json!({ "Identity": user }))
        .await
        .ok()
        .and_then(|v| rows(v).into_iter().next())
        .map(|r| txt(&r, "PrimarySmtpAddress"))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| user.to_string());
    let has = |l: &Vec<String>| l.iter().any(|x| x.eq_ignore_ascii_case(&target) || x.eq_ignore_ascii_case(user));
    if add {
        if has(&current) {
            return Ok(format!("{target} can already send on behalf"));
        }
        current.push(target.clone());
    } else {
        current.retain(|x| !x.eq_ignore_ascii_case(&target) && !x.eq_ignore_ascii_case(user));
    }
    let value = if current.is_empty() { Value::Null } else { json!(current) };
    exo::invoke(app, state, "Set-Mailbox", json!({ "Identity": identity, "GrantSendOnBehalfTo": value })).await?;
    Ok(if add { format!("{target} can now send on behalf") } else { format!("Removed Send on Behalf for {target}") })
}

/// Sets (or with `rights` = None, removes) one person's access to a calendar.
#[tauri::command]
pub async fn set_calendar_permission(
    app: AppHandle,
    state: State<'_, AppState>,
    folder: String,
    user: String,
    rights: Option<String>,
    delegate: Option<bool>,
) -> Res<String> {
    const RIGHTS: [&str; 11] = ["Owner", "PublishingEditor", "Editor", "PublishingAuthor", "Author", "NonEditingAuthor", "Reviewer", "Contributor", "AvailabilityOnly", "LimitedDetails", "None"];
    let who = who(&state).await;
    let r: Res<String> = async {
        match rights.as_deref() {
            None => {
                exo::invoke(&app, &state, "Remove-MailboxFolderPermission", json!({ "Identity": folder, "User": user, "Confirm": false })).await?;
                Ok(format!("Removed {user}'s calendar access"))
            }
            Some(rt) => {
                if !RIGHTS.contains(&rt) {
                    return Err("Unknown permission level".into());
                }
                let mut p = json!({ "Identity": folder, "User": user, "AccessRights": [rt] });
                if delegate == Some(true) && rt == "Editor" {
                    p["SharingPermissionFlags"] = json!("Delegate");
                }
                let special = user.eq_ignore_ascii_case("Default") || user.eq_ignore_ascii_case("Anonymous");
                let (first, second) = if special { ("Set-MailboxFolderPermission", "Add-MailboxFolderPermission") } else { ("Add-MailboxFolderPermission", "Set-MailboxFolderPermission") };
                match exo::invoke(&app, &state, first, p.clone()).await {
                    Ok(_) => {}
                    Err(e) => {
                        let l = e.to_lowercase();
                        if l.contains("existing permission") || l.contains("already") || l.contains("no existing") {
                            exo::invoke(&app, &state, second, p).await?;
                        } else {
                            return Err(e);
                        }
                    }
                }
                Ok(format!("{user} now has {rt} access to the calendar"))
            }
        }
    }
    .await;
    audit::record(&app, &who, "Calendar permission", &folder, r.is_ok(), &match &r { Ok(m) => m.clone(), Err(e) => format!("{user}: {e}") });
    r
}

// ---------------------------------------------------------------- inbox rules & forwarding

const WATCH_WORDS: [&str; 12] = ["invoice", "payment", "wire", "bank", "transfer", "remittance", "password", "urgent", "payroll", "ach", "swift", "account details"];
const HIDE_FOLDERS: [&str; 6] = ["rss", "archive", "conversation history", "junk", "deleted items", "notes"];

/// Inbox rules with warnings for patterns attackers use after taking over a mailbox.
#[tauri::command]
pub async fn inbox_rules(app: AppHandle, state: State<'_, AppState>, identity: String) -> Res<Vec<Value>> {
    let (rules, domains) = tokio::join!(
        exo::invoke(&app, &state, "Get-InboxRule", json!({ "Mailbox": identity })),
        verified_domains(&state)
    );
    let domains: Vec<String> = domains.unwrap_or_default().into_iter().map(|d| d.to_lowercase()).collect();
    Ok(rows(rules.map_err(no_mailbox)?).iter().map(|r| describe_rule(r, &domains)).collect())
}

/// The email address in a rule or forwarding value: '"Name" [SMTP:someone@example.com]', 'smtp:a@b.com' or 'a@b.com'.
pub(crate) fn address_of(value: &str) -> String {
    let a = value.to_lowercase();
    a.rsplit("smtp:").next().unwrap_or(&a).trim_end_matches(']').trim().trim_matches('"').to_string()
}

/// True when an address is outside the organisation's domains (lowercase).
pub(crate) fn is_external(value: &str, domains: &[String]) -> bool {
    match address_of(value).split_once('@') {
        Some((_, d)) => !domains.iter().any(|x| x == d),
        None => false,
    }
}

/// An inbox rule with warnings for patterns attackers use after taking over a mailbox.
pub(crate) fn describe_rule(r: &Value, domains: &[String]) -> Value {
    let forward: Vec<String> = [list(r, "ForwardTo"), list(r, "ForwardAsAttachmentTo"), list(r, "RedirectTo")].concat();
    let move_to = txt(r, "MoveToFolder");
    let words = [list(r, "SubjectContainsWords"), list(r, "BodyContainsWords"), list(r, "SubjectOrBodyContainsWords")].concat().join(" ").to_lowercase();
    let name = txt(r, "Name");
    let mut flags: Vec<&str> = Vec::new();
    if forward.iter().any(|a| is_external(a, domains)) {
        flags.push("Sends mail outside your organisation");
    } else if !forward.is_empty() {
        flags.push("Forwards or redirects mail");
    }
    if r["DeleteMessage"] == true || r["SoftDeleteMessage"] == true {
        flags.push("Deletes messages");
    }
    let lower_move = move_to.to_lowercase();
    if HIDE_FOLDERS.iter().any(|f| lower_move.contains(f)) {
        flags.push("Moves mail somewhere it won't be noticed");
    }
    if r["MarkAsRead"] == true && (!move_to.is_empty() || r["DeleteMessage"] == true) {
        flags.push("Marks mail as read and hides it");
    }
    if WATCH_WORDS.iter().any(|w| words.contains(w)) {
        flags.push("Watches for payment or security keywords");
    }
    if name.trim().chars().filter(|c| c.is_alphanumeric()).count() <= 2 {
        flags.push("Has a meaningless name");
    }
    let serious = flags.iter().any(|f| f.starts_with("Sends mail outside") || f.starts_with("Deletes") || f.starts_with("Marks mail")) || flags.len() >= 2;
    json!({
        "id": txt(r, "Identity"),
        "name": name,
        "enabled": r["Enabled"],
        "description": txt(r, "Description"),
        "forward": forward,
        "moveTo": move_to,
        "flags": flags,
        "suspicious": serious,
        "priority": r["Priority"],
    })
}

/// action: disable | enable | remove
#[tauri::command]
pub async fn inbox_rule_action(app: AppHandle, state: State<'_, AppState>, identity: String, rule_id: String, action: String, name: String) -> Res<()> {
    let who = who(&state).await;
    let cmd = match action.as_str() {
        "disable" => "Disable-InboxRule",
        "enable" => "Enable-InboxRule",
        "remove" => "Remove-InboxRule",
        _ => return Err("Unknown action".into()),
    };
    let r = exo::invoke(&app, &state, cmd, json!({ "Identity": rule_id, "Mailbox": identity, "Confirm": false })).await.map(|_| ());
    let verb = match action.as_str() { "disable" => "Disable", "enable" => "Enable", _ => "Remove" };
    audit::record(&app, &who, &format!("{verb} inbox rule"), &identity, r.is_ok(), &match &r { Ok(()) => name.clone(), Err(e) => format!("{name}: {e}") });
    r
}

/// Sets mailbox forwarding to an address, or clears it when `to` is empty.
#[tauri::command]
pub async fn set_forwarding(app: AppHandle, state: State<'_, AppState>, identity: String, to: String, keep_copy: bool) -> Res<String> {
    let who = who(&state).await;
    let to = to.trim().to_string();
    let p = if to.is_empty() {
        json!({ "Identity": identity, "ForwardingSmtpAddress": null, "ForwardingAddress": null, "DeliverToMailboxAndForward": false })
    } else {
        if !crate::commands::looks_like_email(&to) {
            return Err("Enter a valid email address".into());
        }
        json!({ "Identity": identity, "ForwardingAddress": null, "ForwardingSmtpAddress": format!("smtp:{to}"), "DeliverToMailboxAndForward": keep_copy })
    };
    let r = exo::invoke(&app, &state, "Set-Mailbox", p).await.map(|_| {
        if to.is_empty() { "Forwarding turned off".to_string() } else { format!("Forwarding to {to}{}", if keep_copy { " (keeping a copy)" } else { "" }) }
    });
    audit::record(&app, &who, "Mailbox forwarding", &identity, r.is_ok(), &match &r { Ok(m) => m.clone(), Err(e) => e.clone() });
    r
}

// ---------------------------------------------------------------- storage

/// action: enableArchive | autoExpand | processNow | setQuota (with quota_gb)
#[tauri::command]
pub async fn mailbox_storage_action(app: AppHandle, state: State<'_, AppState>, identity: String, action: String, quota_gb: Option<f64>) -> Res<String> {
    let who = who(&state).await;
    let r: Res<String> = match action.as_str() {
        "enableArchive" => exo::invoke(&app, &state, "Enable-Mailbox", json!({ "Identity": identity, "Archive": true }))
            .await
            .map(|_| "Online archive turned on. Your retention policy moves older mail into it over the next few days.".into()),
        "autoExpand" => exo::invoke(&app, &state, "Enable-Mailbox", json!({ "Identity": identity, "AutoExpandingArchive": true }))
            .await
            .map(|_| "Auto-expanding archive turned on (it can grow up to 1.5 TB). This can't be turned off again.".into()),
        "processNow" => exo::invoke(&app, &state, "Start-ManagedFolderAssistant", json!({ "Identity": identity }))
            .await
            .map(|_| "Asked Exchange to apply the retention policy now. Mail moves to the archive over the next few hours.".into()),
        "setQuota" => {
            let gb = quota_gb.filter(|g| *g >= 1.0 && *g <= 100.0).ok_or("Enter a quota between 1 and 100 GB")?;
            let mb = |f: f64| format!("{}MB", (gb * 1024.0 * f).round() as u64);
            exo::invoke(&app, &state, "Set-Mailbox", json!({
                "Identity": identity,
                "ProhibitSendReceiveQuota": mb(1.0),
                "ProhibitSendQuota": mb(0.99),
                "IssueWarningQuota": mb(0.98),
            }))
            .await
            .map(|_| format!("Quota set to {gb} GB"))
            .map_err(|e| format!("{e} The quota can't be higher than the mailbox's licence allows (usually 50 or 100 GB)."))
        }
        _ => Err("Unknown action".into()),
    };
    let label = match action.as_str() {
        "enableArchive" => "Enable archive",
        "autoExpand" => "Enable auto-expanding archive",
        "processNow" => "Run retention policy",
        _ => "Set mailbox quota",
    };
    audit::record(&app, &who, label, &identity, r.is_ok(), &match &r { Ok(m) => m.clone(), Err(e) => e.clone() });
    r
}

// ---------------------------------------------------------------- automatic replies

#[tauri::command]
pub async fn get_auto_reply(app: AppHandle, state: State<'_, AppState>, identity: String) -> Res<Value> {
    let v = rows(exo::invoke(&app, &state, "Get-MailboxAutoReplyConfiguration", json!({ "Identity": identity })).await.map_err(no_mailbox)?)
        .into_iter()
        .next()
        .ok_or("No mailbox found")?;
    Ok(json!({
        "state": txt(&v, "AutoReplyState"),
        "start": date(&v, "StartTime"),
        "end": date(&v, "EndTime"),
        "internal": txt(&v, "InternalMessage"),
        "external": txt(&v, "ExternalMessage"),
        "audience": txt(&v, "ExternalAudience"),
    }))
}

/// state: Disabled | Enabled | Scheduled (needs start and end, ISO 8601 UTC).
/// audience: None (no external replies) | Known (contacts only) | All.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn set_auto_reply(
    app: AppHandle,
    state: State<'_, AppState>,
    identity: String,
    reply_state: String,
    internal: String,
    external: String,
    audience: String,
    start: Option<String>,
    end: Option<String>,
) -> Res<String> {
    let who = who(&state).await;
    let r: Res<String> = async {
        let mut p = json!({ "Identity": identity, "AutoReplyState": reply_state });
        match reply_state.as_str() {
            "Disabled" => {}
            "Enabled" | "Scheduled" => {
                let internal = internal.trim();
                if internal.is_empty() {
                    return Err("Enter the reply message".to_string());
                }
                let external = if external.trim().is_empty() { internal } else { external.trim() };
                if !matches!(audience.as_str(), "None" | "Known" | "All") {
                    return Err("Choose who outside the organisation gets the reply".into());
                }
                p["InternalMessage"] = json!(text_to_html(internal));
                p["ExternalMessage"] = json!(text_to_html(external));
                p["ExternalAudience"] = json!(audience);
                if reply_state == "Scheduled" {
                    let (s, e) = match (start.as_deref().map(str::trim), end.as_deref().map(str::trim)) {
                        (Some(s), Some(e)) if !s.is_empty() && !e.is_empty() => (s, e),
                        _ => return Err("Choose when the automatic reply starts and ends".into()),
                    };
                    if e <= s {
                        return Err("The end time must be after the start time".into());
                    }
                    p["StartTime"] = json!(s);
                    p["EndTime"] = json!(e);
                }
            }
            _ => return Err("Unknown automatic reply state".into()),
        }
        exo::invoke(&app, &state, "Set-MailboxAutoReplyConfiguration", p).await.map_err(no_mailbox)?;
        Ok(match reply_state.as_str() {
            "Disabled" => "Automatic replies turned off".to_string(),
            "Scheduled" => "Automatic replies scheduled".to_string(),
            _ => "Automatic replies turned on".to_string(),
        })
    }
    .await;
    let detail = match &r {
        Ok(m) if reply_state == "Scheduled" => format!("{m} from {} to {} (UTC)", start.as_deref().unwrap_or(""), end.as_deref().unwrap_or("")),
        Ok(m) => m.clone(),
        Err(e) => e.clone(),
    };
    audit::record(&app, &who, "Automatic replies", &identity, r.is_ok(), &detail);
    r
}

// ---------------------------------------------------------------- addresses and mailbox settings

/// The mailbox's full EmailAddresses list (SMTP:primary, smtp:alias, x500:..., SIP:...).
async fn email_addresses(app: &AppHandle, state: &AppState, identity: &str) -> Res<(Vec<String>, bool)> {
    let mbx = rows(exo::invoke(app, state, "Get-Mailbox", json!({ "Identity": identity })).await.map_err(no_mailbox)?)
        .into_iter()
        .next()
        .ok_or("No mailbox found")?;
    Ok((list(&mbx, "EmailAddresses"), mbx["IsDirSynced"] == true))
}

/// Applies an alias change to an EmailAddresses list. action: add | remove | primary.
fn change_addresses(addrs: Vec<String>, action: &str, address: &str) -> Res<Vec<String>> {
    let is_smtp = |a: &str| a.len() > 5 && a[..5].eq_ignore_ascii_case("smtp:");
    let same = |a: &str| is_smtp(a) && a[5..].eq_ignore_ascii_case(address);
    let primary = addrs.iter().find_map(|a| a.strip_prefix("SMTP:")).unwrap_or_default().to_string();
    match action {
        "add" => {
            if addrs.iter().any(|a| same(a)) {
                return Err(format!("{address} is already on this mailbox"));
            }
            let mut out = addrs;
            out.push(format!("smtp:{address}"));
            Ok(out)
        }
        "remove" => {
            if primary.eq_ignore_ascii_case(address) {
                return Err("That's the primary address. Make another address primary first.".into());
            }
            if !addrs.iter().any(|a| same(a)) {
                return Err(format!("{address} isn't on this mailbox"));
            }
            Ok(addrs.into_iter().filter(|a| !same(a)).collect())
        }
        "primary" => {
            if primary.eq_ignore_ascii_case(address) {
                return Err(format!("{address} is already the primary address"));
            }
            // The old primary stays as an alias so mail sent to it still arrives.
            let mut out: Vec<String> = addrs
                .into_iter()
                .filter(|a| !same(a))
                .map(|a| match a.strip_prefix("SMTP:") { Some(rest) => format!("smtp:{rest}"), None => a })
                .collect();
            out.insert(0, format!("SMTP:{address}"));
            Ok(out)
        }
        _ => Err("Unknown action".into()),
    }
}

/// Adds or removes an email alias, or makes an address the primary one.
#[tauri::command]
pub async fn set_mailbox_address(app: AppHandle, state: State<'_, AppState>, identity: String, action: String, address: String) -> Res<String> {
    let who = who(&state).await;
    let address = address.trim().to_lowercase();
    let r: Res<String> = async {
        if !crate::commands::looks_like_email(&address) {
            return Err("Enter a valid email address".to_string());
        }
        if action != "remove" {
            let domain = address.split('@').nth(1).unwrap_or("");
            if !verified_domains(&state).await?.iter().any(|d| d.eq_ignore_ascii_case(domain)) {
                return Err(format!("'{domain}' isn't a verified domain in this tenant"));
            }
        }
        let (addrs, synced) = email_addresses(&app, &state, &identity).await?;
        if synced {
            return Err("This mailbox is synced from on-premises Active Directory, so change its addresses there (proxyAddresses).".into());
        }
        let new = change_addresses(addrs, &action, &address)?;
        exo::invoke(&app, &state, "Set-Mailbox", json!({ "Identity": identity, "EmailAddresses": new })).await?;
        Ok(match action.as_str() {
            "add" => format!("Added alias {address}"),
            "remove" => format!("Removed alias {address}"),
            _ => format!("Primary address is now {address}; the old one is kept as an alias"),
        })
    }
    .await;
    let label = match action.as_str() { "add" => "Add email alias", "remove" => "Remove email alias", _ => "Change primary email address" };
    audit::record(&app, &who, label, &identity, r.is_ok(), &match &r { Ok(m) => m.clone(), Err(e) => e.clone() });
    r
}

/// setting: type ("Regular" | "Shared") | hidden (bool) | litigationHold (bool)
#[tauri::command]
pub async fn mailbox_setting(app: AppHandle, state: State<'_, AppState>, identity: String, setting: String, value: Value) -> Res<String> {
    let who = who(&state).await;
    let on = value.as_bool();
    let (params, done, label) = match (setting.as_str(), &value) {
        ("type", Value::String(t)) if t == "Shared" || t == "Regular" => (
            json!({ "Identity": identity, "Type": t }),
            if t == "Shared" {
                "Converted to a shared mailbox. It doesn't need a licence up to 50 GB (unless it has an archive or litigation hold), so you can remove the user's Exchange licence.".to_string()
            } else {
                "Converted to a user mailbox. Make sure the account has an Exchange Online licence within 30 days, or the mailbox is disabled.".to_string()
            },
            "Convert mailbox",
        ),
        ("hidden", _) if on.is_some() => (
            json!({ "Identity": identity, "HiddenFromAddressListsEnabled": on }),
            if on == Some(true) { "Hidden from the address list".to_string() } else { "Shown in the address list".to_string() },
            "Address list visibility",
        ),
        ("litigationHold", _) if on.is_some() => (
            json!({ "Identity": identity, "LitigationHoldEnabled": on }),
            if on == Some(true) {
                "Litigation hold turned on. Nothing in the mailbox can be permanently deleted, including by the user.".to_string()
            } else {
                "Litigation hold turned off".to_string()
            },
            "Litigation hold",
        ),
        _ => return Err("Unknown mailbox setting".into()),
    };
    let r = exo::invoke(&app, &state, "Set-Mailbox", params).await.map(|_| done).map_err(|e| {
        if setting == "litigationHold" && e.to_lowercase().contains("licen") {
            format!("{e} Litigation hold needs Exchange Online Plan 2 (included in E3/E5) or the Archiving add-on.")
        } else {
            e
        }
    });
    audit::record(&app, &who, label, &identity, r.is_ok(), &match &r { Ok(m) => m.clone(), Err(e) => e.clone() });
    r
}

// ---------------------------------------------------------------- shared mailboxes

#[tauri::command]
pub async fn list_shared_mailboxes(app: AppHandle, state: State<'_, AppState>) -> Res<Vec<Value>> {
    let v = exo::invoke_all(&app, &state, "Get-Mailbox", json!({ "RecipientTypeDetails": "SharedMailbox", "ResultSize": "Unlimited" })).await?;
    let mut out: Vec<Value> = v
        .iter()
        .map(|m| json!({
            "displayName": txt(m, "DisplayName"),
            "primarySmtp": txt(m, "PrimarySmtpAddress"),
            "alias": txt(m, "Alias"),
            "id": txt(m, "ExternalDirectoryObjectId"),
            "hidden": m["HiddenFromAddressListsEnabled"],
            "created": txt(m, "WhenCreated"),
        }))
        .collect();
    out.sort_by_key(|m| m["displayName"].as_str().unwrap_or("").to_lowercase());
    Ok(out)
}

/// Creates a shared mailbox and gives the listed people Full Access (and optionally Send As).
#[tauri::command]
pub async fn create_shared_mailbox(
    app: AppHandle,
    state: State<'_, AppState>,
    display_name: String,
    address: String,
    members: Vec<String>,
    send_as: bool,
) -> Res<String> {
    let who = who(&state).await;
    let display_name = display_name.trim().to_string();
    let address = address.trim().to_lowercase();
    if display_name.is_empty() {
        return Err("Enter a name".into());
    }
    let (alias, domain) = address.split_once('@').ok_or("Enter the address, like sales@contoso.com")?;
    if alias.is_empty() || !alias.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)) {
        return Err("The address contains characters that aren't allowed".into());
    }
    if !verified_domains(&state).await?.iter().any(|d| d.eq_ignore_ascii_case(domain)) {
        return Err(format!("'{domain}' isn't a verified domain in this tenant"));
    }
    let created = exo::invoke(&app, &state, "New-Mailbox", json!({
        "Shared": true, "Name": display_name, "DisplayName": display_name, "Alias": alias, "PrimarySmtpAddress": address,
    }))
    .await;
    if let Err(e) = created {
        audit::record(&app, &who, "Create shared mailbox", &address, false, &e);
        return Err(e);
    }
    // Permissions can fail for a few seconds while the new mailbox replicates.
    let mut failed = Vec::new();
    for m in members.iter().map(|m| m.trim()).filter(|m| !m.is_empty()) {
        let mut ok = false;
        let mut last = String::new();
        for attempt in 0..4u64 {
            let full = exo::invoke(&app, &state, "Add-MailboxPermission", json!({
                "Identity": address, "User": m, "AccessRights": ["FullAccess"], "InheritanceType": "All", "AutoMapping": true,
            }))
            .await;
            let sa = if send_as && full.is_ok() {
                exo::invoke(&app, &state, "Add-RecipientPermission", json!({ "Identity": address, "Trustee": m, "AccessRights": ["SendAs"], "Confirm": false })).await.map(|_| Value::Null)
            } else {
                Ok(Value::Null)
            };
            match (full, sa) {
                (Ok(_), Ok(_)) => { ok = true; break; }
                (Err(e), _) | (_, Err(e)) => { last = e; tokio::time::sleep(Duration::from_secs(5 * (attempt + 1))).await; }
            }
        }
        if !ok {
            failed.push(format!("{m} ({last})"));
        }
    }
    let mut msg = format!("Created {address}");
    if !members.is_empty() {
        msg.push_str(&format!("; {} of {} people given access{}", members.len() - failed.len(), members.len(), if send_as { " with Send As" } else { "" }));
    }
    if !failed.is_empty() {
        msg.push_str(&format!("; couldn't add {} yet, try again from the mailbox in a minute", failed.join(", ")));
    }
    audit::record(&app, &who, "Create shared mailbox", &address, true, &msg);
    Ok(msg)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    fn v(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn alias_changes() {
        let base = v(&["SMTP:jo@contoso.com", "smtp:jo@contoso.onmicrosoft.com", "x500:/o=ExchangeLabs/cn=jo"]);
        let add = super::change_addresses(base.clone(), "add", "joanne@contoso.com").unwrap();
        assert_eq!(add.last().unwrap(), "smtp:joanne@contoso.com");
        assert!(super::change_addresses(base.clone(), "add", "JO@contoso.com").is_err());
        assert!(super::change_addresses(base.clone(), "remove", "jo@contoso.com").is_err());
        let rm = super::change_addresses(base.clone(), "remove", "jo@contoso.onmicrosoft.com").unwrap();
        assert_eq!(rm, v(&["SMTP:jo@contoso.com", "x500:/o=ExchangeLabs/cn=jo"]));
        let p = super::change_addresses(base, "primary", "jo@contoso.onmicrosoft.com").unwrap();
        assert_eq!(p, v(&["SMTP:jo@contoso.onmicrosoft.com", "smtp:jo@contoso.com", "x500:/o=ExchangeLabs/cn=jo"]));
    }

    #[test]
    fn exchange_dates() {
        assert_eq!(super::date(&json!({ "d": "/Date(1700000000000)/" }), "d"), "2023-11-14T22:13:20Z");
        assert_eq!(super::date(&json!({ "d": "2024-05-01T09:00:00Z" }), "d"), "2024-05-01T09:00:00Z");
        assert_eq!(super::text_to_html("a < b\nc"), "a &lt; b<br>c");
    }

    #[test]
    fn byte_sizes() {
        assert_eq!(super::bytes("1.234 GB (1,325,000,000 bytes)"), Some(1_325_000_000));
        assert_eq!(super::bytes("Unlimited"), None);
        assert_eq!(super::bytes("49.5 GB (53,150,220,288 bytes)"), Some(53_150_220_288));
    }
}
