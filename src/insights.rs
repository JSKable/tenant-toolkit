//! Tenant-wide checks that become client reports:
//! - external forwarding: mailbox forwarding and inbox rules that send mail outside the
//!   organisation, and whether the outbound policy lets it through at all;
//! - device lifecycle: Windows and macOS versions against their support dates, Intel Macs
//!   that can't take the next macOS, and hardware age from the enrolment date;
//! - storage: mailboxes and OneDrives filling up, from Microsoft 365's usage reports.

use crate::commands::{s, verified_domains, Res};
use crate::devices::{hint, BETA, DEVICES};
use crate::exchange::{address_of, describe_rule, is_external, rows, txt};
use crate::exo;
use crate::graph;
use crate::reports::{is_computer, os_name, Run};
use crate::state::AppState;
use chrono::{DateTime, NaiveDate, Utc};
use futures_util::stream::{self, StreamExt};
use serde_json::{json, Value};
use std::collections::HashMap;
use tauri::{AppHandle, State};

// ---------------------------------------------------------------- external forwarding

/// Whether the outbound spam policies let automatic forwarding leave the organisation.
/// "Automatic" means off (Microsoft's default); "On" allows it.
fn forwarding_policy(policies: &[Value], remote: &[Value]) -> (bool, Vec<String>) {
    let mut notes = Vec::new();
    let default = policies.iter().find(|p| p["IsDefault"] == true);
    let mode = default.map(|p| txt(p, "AutoForwardingMode")).unwrap_or_default();
    let mut allowed = mode.eq_ignore_ascii_case("on");
    let custom_on: Vec<String> = policies.iter().filter(|p| p["IsDefault"] != true && txt(p, "AutoForwardingMode").eq_ignore_ascii_case("on")).map(|p| txt(p, "Name")).collect();
    if !custom_on.is_empty() {
        allowed = true;
        notes.push(format!("Outbound spam policies that allow external forwarding for some people: {}.", custom_on.join(", ")));
    }
    let remote_off = remote.iter().any(|d| txt(d, "DomainName") == "*" && d["AutoForwardEnabled"] == false);
    if remote_off {
        allowed = false;
        notes.push("The default remote domain has automatic forwarding turned off, so forwarded mail is dropped.".into());
    }
    if mode.is_empty() && policies.is_empty() {
        notes.push("Couldn't read the outbound spam policy (needs Security Administrator or Exchange Administrator).".into());
    }
    (allowed, notes)
}

/// Mailboxes (user and shared) that forward mail, and optionally inbox rules that forward,
/// redirect or hide mail. `internal`: also list forwarding inside the organisation.
#[tauri::command]
pub async fn forwarding_report(app: AppHandle, state: State<'_, AppState>, rules: bool, internal: bool) -> Res<Value> {
    let run = Run::new(&app, "forwarding");
    run.progress("Reading mailboxes…");
    let (mailboxes, domains, policies, remote) = tokio::join!(
        exo::invoke_all(&app, &state, "Get-Mailbox", json!({ "RecipientTypeDetails": ["UserMailbox", "SharedMailbox"], "ResultSize": "Unlimited" })),
        verified_domains(&state),
        exo::invoke(&app, &state, "Get-HostedOutboundSpamFilterPolicy", json!({})),
        exo::invoke(&app, &state, "Get-RemoteDomain", json!({}))
    );
    let mailboxes = mailboxes?;
    let domains: Vec<String> = domains.unwrap_or_default().into_iter().map(|d| d.to_lowercase()).collect();
    let (allowed, mut notes) = forwarding_policy(&policies.map(rows).unwrap_or_default(), &remote.map(rows).unwrap_or_default());
    run.check()?;

    // ForwardingAddress names a recipient in the directory, often a mail contact for an outside address.
    let mut recipients: HashMap<String, (String, bool)> = HashMap::new();
    for m in &mailboxes {
        let fa = txt(m, "ForwardingAddress");
        if fa.is_empty() || recipients.contains_key(&fa) {
            continue;
        }
        let r = exo::invoke(&app, &state, "Get-Recipient", json!({ "Identity": fa })).await.ok().map(rows).unwrap_or_default();
        let resolved = r.first().map(|r| {
            let ext = address_of(&txt(r, "ExternalEmailAddress"));
            let addr = if ext.is_empty() { txt(r, "PrimarySmtpAddress") } else { ext };
            let external = is_external(&addr, &domains);
            (addr, external)
        });
        recipients.insert(fa.clone(), resolved.unwrap_or((fa, false)));
    }

    let kind = |m: &Value| if txt(m, "RecipientTypeDetails") == "SharedMailbox" { "Shared" } else { "User" };
    let mut out: Vec<Value> = Vec::new();
    for m in &mailboxes {
        let smtp = txt(m, "ForwardingSmtpAddress");
        let fa = txt(m, "ForwardingAddress");
        let (to, external) = if !smtp.is_empty() {
            let a = address_of(&smtp);
            let ext = is_external(&a, &domains);
            (a, ext)
        } else if !fa.is_empty() {
            recipients.get(&fa).cloned().unwrap_or((fa, false))
        } else {
            continue;
        };
        if !external && !internal {
            continue;
        }
        out.push(json!({
            "mailbox": txt(m, "DisplayName"), "upn": txt(m, "UserPrincipalName"), "address": txt(m, "PrimarySmtpAddress"), "type": kind(m),
            "kind": "Mailbox forwarding", "rule": "", "ruleId": "", "enabled": true, "to": to, "external": external,
            "keepCopy": m["DeliverToMailboxAndForward"] == true, "flags": [],
        }));
    }

    let mut failed = 0;
    if rules {
        let total = mailboxes.len();
        let mut done = 0;
        // Owned ids keep the futures free of borrowed closures (and so Send).
        let ids: Vec<(usize, String)> = mailboxes.iter().enumerate().map(|(i, m)| (i, txt(m, "UserPrincipalName"))).collect();
        let (app_ref, state_ref) = (&app, &*state);
        let mut results = stream::iter(ids)
            .map(|(i, id)| async move { (i, exo::invoke(app_ref, state_ref, "Get-InboxRule", json!({ "Mailbox": id })).await) })
            .buffer_unordered(6);
        while let Some((i, r)) = results.next().await {
            let m = &mailboxes[i];
            done += 1;
            if done % 10 == 0 || done == total {
                run.progress(format!("Checked inbox rules for {done} of {total} mailboxes…"));
            }
            run.check()?;
            let Ok(r) = r else {
                failed += 1;
                continue;
            };
            for rule in rows(r) {
                let d = describe_rule(&rule, &domains);
                let forward: Vec<String> = d["forward"].as_array().cloned().unwrap_or_default().iter().filter_map(|v| v.as_str().map(address_of)).collect();
                let external = forward.iter().any(|a| is_external(a, &domains));
                let interesting = external || d["suspicious"] == true || (internal && !forward.is_empty());
                if !interesting {
                    continue;
                }
                out.push(json!({
                    "mailbox": txt(m, "DisplayName"), "upn": txt(m, "UserPrincipalName"), "address": txt(m, "PrimarySmtpAddress"), "type": kind(m),
                    "kind": "Inbox rule", "rule": d["name"], "ruleId": d["id"], "enabled": d["enabled"] != false, "to": forward.join(", "),
                    "external": external, "keepCopy": Value::Null, "flags": d["flags"],
                }));
            }
        }
        if failed > 0 {
            notes.push(format!("Couldn't read inbox rules for {failed} mailbox(es)."));
        }
    }
    // External first, then suspicious rules, then the rest.
    out.sort_by_key(|r| (r["external"] != true, r["flags"].as_array().map(|f| f.is_empty()).unwrap_or(true), s(r, "mailbox").to_lowercase()));
    let who = state.who().await;
    crate::audit::record(&app, &who, "External forwarding report", &who.tenant_name, true, &format!("{} findings in {} mailboxes", out.len(), mailboxes.len()));
    Ok(json!({ "rows": out, "mailboxes": mailboxes.len(), "externalAllowed": allowed, "notes": notes, "rulesChecked": rules }))
}

// ---------------------------------------------------------------- device lifecycle

/// Windows 11 feature updates by build: (version, Home/Pro end, Enterprise/Education end).
/// From Microsoft's lifecycle pages; Home and Pro get 24 months, Enterprise and Education 36.
const WIN11: [(u32, &str, &str, &str); 6] = [
    (22000, "21H2", "2023-10-10", "2024-10-08"),
    (22621, "22H2", "2024-10-08", "2025-10-14"),
    (22631, "23H2", "2025-11-11", "2026-11-10"),
    (26100, "24H2", "2026-10-13", "2027-10-12"),
    (26200, "25H2", "2027-10-12", "2028-10-10"),
    (28000, "26H1", "2028-03-14", "2029-03-13"),
];
const WIN10_END: &str = "2025-10-14";
const LATEST_WIN11: &str = "25H2";
/// The newest macOS, and the last one Intel Macs can run.
const LATEST_MACOS: u32 = 27;
const LAST_INTEL_MACOS: u32 = 26;
/// Intel Macs that can run macOS 26 (the 2019 16-inch MacBook Pro, the 2020 13-inch MacBook
/// Pro with four Thunderbolt ports, the 2020 iMac and the 2019 Mac Pro).
/// macOS major versions in order (the numbering jumped from 15 to 26).
const MACOS: [u32; 9] = [10, 11, 12, 13, 14, 15, 26, 27, 28];
/// How many releases behind the newest a macOS major is (0 = the newest).
fn macos_behind(major: u32) -> u32 {
    let pos = |v: u32| MACOS.iter().position(|x| *x >= v).unwrap_or(MACOS.len() - 1) as u32;
    pos(LATEST_MACOS).saturating_sub(pos(major))
}
const INTEL_ON_26: [&str; 5] = ["macbookpro16,1", "macbookpro16,4", "macbookpro16,2", "imac20,", "macpro7,1"];

fn day(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap_or_default()
}
fn long_date(d: NaiveDate) -> String {
    d.format("%-d %b %Y").to_string()
}

/// The support verdict for one computer: (status, detail, action, support end).
/// Status is one of Supported, Ends soon, Update needed, Not supported, Unknown.
fn os_support(os: &str, version: &str, edition: &str, arch: &str, model: &str, today: NaiveDate) -> (String, String, String, String) {
    let lo = os.to_lowercase();
    if lo.contains("windows") {
        let build: u32 = version.split('.').nth(2).and_then(|b| b.parse().ok()).unwrap_or(0);
        if build == 0 {
            return ("Unknown".into(), "Intune hasn't reported the Windows version".into(), String::new(), String::new());
        }
        if build < 22000 {
            return (
                "Not supported".into(),
                format!("Windows 10: support ended {} (only paid Extended Security Updates still get fixes)", long_date(day(WIN10_END))),
                "Upgrade to Windows 11 if the hardware allows it, otherwise replace".into(),
                long_date(day(WIN10_END)),
            );
        }
        let ent = ["enterprise", "education"].iter().any(|e| edition.to_lowercase().contains(e));
        let Some((_, name, home, enterprise)) = WIN11.iter().rev().find(|(b, ..)| build >= *b) else {
            return ("Unknown".into(), String::new(), String::new(), String::new());
        };
        let end = day(if ent { enterprise } else { home });
        let left = (end - today).num_days();
        let which = if ent { "" } else if edition.is_empty() { " (Home/Pro dates; Enterprise and Education get a year longer)" } else { "" };
        let update = if *name != LATEST_WIN11 && *name != "26H1" { format!("Update to Windows 11 {LATEST_WIN11}") } else { String::new() };
        return if left < 0 {
            ("Not supported".into(), format!("Windows 11 {name}: support ended {}{which}", long_date(end)), format!("Update to Windows 11 {LATEST_WIN11}"), long_date(end))
        } else if left <= 180 {
            ("Ends soon".into(), format!("Windows 11 {name}: supported until {}{which}", long_date(end)), update, long_date(end))
        } else {
            ("Supported".into(), format!("Windows 11 {name}: supported until {}{which}", long_date(end)), update, long_date(end))
        };
    }
    if lo.contains("mac") {
        let major: u32 = version.split('.').next().and_then(|v| v.trim().parse().ok()).unwrap_or(0);
        if major == 0 {
            return ("Unknown".into(), "Intune hasn't reported the macOS version".into(), String::new(), String::new());
        }
        let m = model.to_lowercase().replace(' ', "");
        let intel = match arch.to_lowercase().as_str() {
            "x64" | "x86" => Some(true),
            "arm64" | "arm" => Some(false),
            _ => mac_is_intel(&m),
        };
        if intel == Some(true) {
            let can_26 = INTEL_ON_26.iter().any(|x| m.starts_with(x));
            return if major >= LAST_INTEL_MACOS {
                ("Ends soon".into(), format!("Intel Mac on macOS {major}: it can't run macOS {LATEST_MACOS}, and security updates for macOS {LAST_INTEL_MACOS} are expected for about two more years"), "Plan to replace it with an Apple silicon Mac".into(), String::new())
            } else if can_26 {
                ("Update needed".into(), format!("Intel Mac on macOS {major}: it can run macOS {LAST_INTEL_MACOS}, its last version"), format!("Update to macOS {LAST_INTEL_MACOS}, and plan a replacement"), String::new())
            } else if macos_behind(major) <= 2 {
                ("Ends soon".into(), format!("Intel Mac on macOS {major}: it can't update any further"), "Replace it".into(), String::new())
            } else {
                ("Not supported".into(), format!("Intel Mac on macOS {major}: it can't update any further and no longer gets security updates"), "Replace it".into(), String::new())
            };
        }
        // Apple supports the current macOS and, with security updates, the two before it.
        return if major >= LATEST_MACOS {
            ("Supported".into(), format!("macOS {major}, the latest"), String::new(), String::new())
        } else if macos_behind(major) <= 2 {
            ("Update needed".into(), format!("macOS {major}: still gets security updates, but isn't the latest"), format!("Update to macOS {LATEST_MACOS}"), String::new())
        } else {
            ("Not supported".into(), format!("macOS {major}: no longer gets security updates"), format!("Update to macOS {LATEST_MACOS}"), String::new())
        };
    }
    ("Unknown".into(), String::new(), String::new(), String::new())
}

/// Intel or Apple silicon from a Mac model identifier such as "MacBookPro16,1" or "Mac14,2".
fn mac_is_intel(model: &str) -> Option<bool> {
    let (name, rest) = model.split_at(model.find(|c: char| c.is_ascii_digit())?);
    let gen: u32 = rest.split(',').next()?.parse().ok()?;
    // First Apple silicon generation for each family.
    let first_arm = match name {
        "macbookair" => 10,
        "macbookpro" => 17,
        "imac" => 21,
        "macmini" => 9,
        "mac" => 13,
        "macpro" => 8,
        "macbook" => return Some(true),
        _ => return None,
    };
    Some(gen < first_arm)
}

/// Age from the enrolment date: (years, status). Enrolment is usually close to purchase
/// for company devices, but a re-enrolled device looks younger than it is.
fn age(enrolled: &str, today: NaiveDate) -> (Option<f64>, &'static str) {
    let Ok(d) = enrolled.parse::<DateTime<Utc>>() else { return (None, "") };
    if d.date_naive().year_ce().1 < 2000 {
        return (None, "");
    }
    let years = (today - d.date_naive()).num_days() as f64 / 365.25;
    let status = if years >= 5.0 { "Replace" } else if years >= 4.0 { "Plan replacement" } else { "OK" };
    (Some((years * 10.0).round() / 10.0), status)
}
use chrono::Datelike;

#[tauri::command]
pub async fn device_lifecycle_report(app: AppHandle, state: State<'_, AppState>) -> Res<Value> {
    let base = "id,deviceName,userDisplayName,userPrincipalName,serialNumber,operatingSystem,osVersion,enrolledDateTime,lastSyncDateTime,manufacturer,model,managedDeviceOwnerType";
    // skuFamily and processorArchitecture are beta-only; fall back without them.
    let devices = match graph::get_all(&state, &format!("{BETA}{DEVICES}?$select={base},skuFamily,processorArchitecture&$top=1000"), false, 50_000).await {
        Ok(v) => v,
        Err(_) => graph::get_all(&state, &format!("{BETA}{DEVICES}?$select={base}&$top=1000"), false, 50_000).await.map_err(hint)?,
    };
    let today = Utc::now().date_naive();
    let mut rows: Vec<Value> = devices
        .iter()
        .filter(|d| is_computer(d))
        .map(|d| {
            let (status, detail, action, end) =
                os_support(&s(d, "operatingSystem"), &s(d, "osVersion"), &s(d, "skuFamily"), &s(d, "processorArchitecture"), &s(d, "model"), today);
            let (years, age_status) = age(&s(d, "enrolledDateTime"), today);
            json!({
                "deviceName": s(d, "deviceName"), "primaryUser": s(d, "userDisplayName"), "primaryUserUpn": s(d, "userPrincipalName"),
                "serialNumber": s(d, "serialNumber"), "manufacturer": s(d, "manufacturer"), "model": s(d, "model"),
                "os": os_name(&s(d, "operatingSystem"), &s(d, "osVersion")), "osVersion": s(d, "osVersion"), "edition": s(d, "skuFamily"),
                "support": status, "detail": detail, "action": action, "supportEnds": end,
                "enrolled": d["enrolledDateTime"], "ageYears": years, "age": age_status, "lastCheckIn": d["lastSyncDateTime"],
                "ownership": match s(d, "managedDeviceOwnerType").as_str() { "company" => "Corporate", "personal" => "Personal", _ => "Unknown" },
            })
        })
        .collect();
    let rank = |r: &Value| match s(r, "support").as_str() { "Not supported" => 0, "Ends soon" => 1, "Update needed" => 2, "Unknown" => 3, _ => 4 };
    rows.sort_by_key(|r| (rank(r), s(r, "deviceName").to_lowercase()));
    let who = state.who().await;
    crate::audit::record(&app, &who, "Device lifecycle report", &who.tenant_name, true, &format!("{} computers", rows.len()));
    Ok(json!({ "rows": rows, "total": devices.len(), "latestWindows": LATEST_WIN11, "latestMacos": LATEST_MACOS }))
}

// ---------------------------------------------------------------- storage

fn num(v: &Value, k: &str) -> f64 {
    match &v[k] {
        Value::Number(n) => n.as_f64().unwrap_or(0.0),
        Value::String(t) => t.parse().unwrap_or(0.0),
        _ => 0.0,
    }
}

/// Fill level as a status: Nearly full (90%+), Filling up (75%+) or OK.
fn fill(used: f64, limit: f64) -> (Option<f64>, &'static str) {
    if limit <= 0.0 {
        return (None, "OK");
    }
    let pct = (used / limit * 1000.0).round() / 10.0;
    (Some(pct), if pct >= 90.0 { "Nearly full" } else if pct >= 75.0 { "Filling up" } else { "OK" })
}

/// Usage reports show hashed names when the tenant hides user details in reports.
fn concealed(upn: &str) -> bool {
    upn.len() >= 32 && !upn.contains('@') && upn.chars().all(|c| c.is_ascii_hexdigit())
}

#[tauri::command]
pub async fn storage_report(app: AppHandle, state: State<'_, AppState>) -> Res<Value> {
    let mbx_path = format!("{BETA}/reports/getMailboxUsageDetail(period='D7')?$format=application/json");
    let od_path = format!("{BETA}/reports/getOneDriveUsageAccountDetail(period='D7')?$format=application/json");
    let (mbx, od) = tokio::join!(graph::get_all(&state, &mbx_path, false, 100_000), graph::get_all(&state, &od_path, false, 100_000));
    let perm = |e: &String| crate::session::missing_permission(e);
    if matches!(&mbx, Err(e) if perm(e)) && matches!(&od, Err(e) if perm(e)) {
        return Err("NEEDS_PERMISSION:Reports.Read.All".into());
    }
    let mut notes = Vec::new();
    let mailboxes: Vec<Value> = match mbx {
        Ok(v) => v
            .iter()
            .filter(|m| m["isDeleted"] != true)
            .map(|m| {
                let used = num(m, "storageUsedInBytes");
                let quota = num(m, "prohibitSendQuotaInBytes");
                let (pct, status) = fill(used, quota);
                let archive = m["hasArchive"] == true;
                let advice = if !archive && pct.unwrap_or(0.0) >= 50.0 {
                    "Turn on the online archive"
                } else if archive && pct.unwrap_or(0.0) >= 75.0 {
                    "Check the retention policy moves older mail to the archive"
                } else {
                    ""
                };
                json!({
                    "name": s(m, "displayName"), "upn": s(m, "userPrincipalName"), "type": s(m, "recipientType"),
                    "usedBytes": used, "quotaBytes": quota, "percent": pct, "status": status, "items": num(m, "itemCount"),
                    "hasArchive": archive, "lastActivity": s(m, "lastActivityDate"), "advice": advice,
                })
            })
            .collect(),
        Err(e) => {
            notes.push(format!("Mailbox usage couldn't be read: {e}"));
            vec![]
        }
    };
    let onedrives: Vec<Value> = match od {
        Ok(v) => v
            .iter()
            .filter(|d| d["isDeleted"] != true)
            .map(|d| {
                let used = num(d, "storageUsedInBytes");
                let alloc = num(d, "storageAllocatedInBytes");
                let (pct, status) = fill(used, alloc);
                json!({
                    "name": s(d, "ownerDisplayName"), "upn": s(d, "ownerPrincipalName"), "usedBytes": used, "allocatedBytes": alloc,
                    "percent": pct, "status": status, "files": num(d, "fileCount"), "lastActivity": s(d, "lastActivityDate"), "url": s(d, "siteUrl"),
                })
            })
            .collect(),
        Err(e) => {
            notes.push(format!("OneDrive usage couldn't be read: {e}"));
            vec![]
        }
    };
    if mailboxes.iter().chain(onedrives.iter()).any(|r| concealed(&s(r, "upn"))) {
        notes.push("Names are hidden in this tenant's usage reports. To show them, in the Microsoft 365 admin center go to Settings → Org settings → Reports and untick \"Display concealed user, group, and site names in all reports\".".into());
    }
    notes.push("Microsoft's usage reports are one to two days behind.".into());
    let sort = |mut v: Vec<Value>| {
        v.sort_by(|a, b| b["percent"].as_f64().unwrap_or(-1.0).total_cmp(&a["percent"].as_f64().unwrap_or(-1.0)).then(b["usedBytes"].as_f64().unwrap_or(0.0).total_cmp(&a["usedBytes"].as_f64().unwrap_or(0.0))));
        v
    };
    let who = state.who().await;
    crate::audit::record(&app, &who, "Storage report", &who.tenant_name, true, &format!("{} mailboxes, {} OneDrives", mailboxes.len(), onedrives.len()));
    Ok(json!({ "mailboxes": sort(mailboxes), "onedrives": sort(onedrives), "notes": notes }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_support_by_build_and_edition() {
        let today = day("2026-12-21");
        assert_eq!(os_support("Windows", "10.0.19045.5000", "", "", "", today).0, "Not supported");
        let (st, detail, action, _) = os_support("Windows", "10.0.26100.2314", "Pro", "", "", today);
        assert_eq!(st, "Not supported");
        assert!(detail.contains("24H2") && action.contains("25H2"));
        assert_eq!(os_support("Windows", "10.0.26100.2314", "Enterprise", "", "", today).0, "Supported");
        assert_eq!(os_support("Windows", "10.0.26200.100", "Pro", "", "", today).0, "Supported");
        assert_eq!(os_support("Windows", "10.0.26200.100", "Pro", "", "", day("2027-06-01")).0, "Ends soon");
        assert_eq!(os_support("Windows", "10.0.22631.1", "Enterprise", "", "", today).0, "Not supported");
    }

    #[test]
    fn macos_support_and_intel_macs() {
        let today = day("2026-12-21");
        assert_eq!(os_support("macOS", "27.1", "", "arm64", "", today).0, "Supported");
        assert_eq!(os_support("macOS", "26.2", "", "", "MacBookAir10,1", today).0, "Update needed");
        assert_eq!(os_support("macOS", "14.6", "", "", "", today).0, "Not supported");
        // Intel Mac on its last macOS
        assert_eq!(os_support("macOS", "26.1", "", "", "MacBookPro16,1", today).0, "Ends soon");
        // Intel Mac that can still go to 26
        assert_eq!(os_support("macOS", "15.5", "", "x64", "MacBookPro16,2", today).0, "Update needed");
        // Intel Mac that's stuck on 15
        assert_eq!(os_support("macOS", "15.5", "", "", "MacBookAir9,1", today).0, "Ends soon");
        assert_eq!(os_support("macOS", "13.6", "", "", "MacBookAir9,1", today).0, "Not supported");
        assert_eq!(macos_behind(15), 2);
        assert_eq!(macos_behind(27), 0);
        assert_eq!(mac_is_intel("macbookpro18,3"), Some(false));
        assert_eq!(mac_is_intel("mac14,2"), Some(false));
        assert_eq!(mac_is_intel("imac20,1"), Some(true));
        assert_eq!(mac_is_intel("macbook air"), None);
    }

    #[test]
    fn hardware_age_and_fill_levels() {
        let today = day("2026-12-21");
        assert_eq!(age("2021-06-01T00:00:00Z", today).1, "Replace");
        assert_eq!(age("2022-06-01T00:00:00Z", today).1, "Plan replacement");
        assert_eq!(age("2025-06-01T00:00:00Z", today).1, "OK");
        assert_eq!(age("0001-01-01T00:00:00Z", today).0, None);
        assert_eq!(fill(46.0, 50.0), (Some(92.0), "Nearly full"));
        assert_eq!(fill(40.0, 50.0).1, "Filling up");
        assert_eq!(fill(1.0, 0.0), (None, "OK"));
        assert!(concealed("A1B2C3D4E5F60718293A4B5C6D7E8F90"));
        assert!(!concealed("jane@contoso.com"));
    }

    #[test]
    fn forwarding_policy_reads_default_and_custom() {
        let p = |name: &str, default: bool, mode: &str| json!({ "Name": name, "IsDefault": default, "AutoForwardingMode": mode });
        assert!(!forwarding_policy(&[p("Default", true, "Automatic")], &[]).0);
        assert!(forwarding_policy(&[p("Default", true, "On")], &[]).0);
        let (allowed, notes) = forwarding_policy(&[p("Default", true, "Off"), p("Execs", false, "On")], &[]);
        assert!(allowed && notes[0].contains("Execs"));
        assert!(!forwarding_policy(&[p("Default", true, "On")], &[json!({ "DomainName": "*", "AutoForwardEnabled": false })]).0);
    }
}
