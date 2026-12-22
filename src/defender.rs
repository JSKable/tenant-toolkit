//! Vulnerability report from Microsoft Defender for Endpoint / Defender for Business
//! (Defender Vulnerability Management core). Graph has no vulnerability data and
//! advanced hunting isn't part of Defender for Business, so this uses the Defender
//! for Endpoint API (`api.security.microsoft.com`) with a delegated token:
//! - the software vulnerabilities export: every open vulnerability on every onboarded
//!   device, with severity, CVSS, exploitability, first and last seen;
//! - the delta export: what was fixed or newly found (the API keeps 14 days of changes);
//! - the device list: onboarded devices and their exposure level.
//!
//! The signed-in admin needs a role that can see vulnerability data in the Defender
//! portal, such as Security Reader, Security Administrator or Global Reader.

use crate::auth::{self, AuthConfig, Tokens};
use crate::commands::Res;
use crate::state::AppState;
use chrono::{DateTime, Datelike, Duration as CDuration, Utc};
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tokio::sync::oneshot;

const API: &str = "https://api.security.microsoft.com";
/// The resource Defender for Endpoint tokens are issued for.
const RESOURCE: &str = "https://api.securitycenter.microsoft.com";

/// What to do when the built-in sign-in client can't get a Defender token.
const OWN_APP_HELP: &str = "Microsoft's built-in sign-in client isn't allowed to call the Defender API in this tenant. \
To use this report, sign in with your own app registration: in Entra ID, App registrations, New registration \
(Accounts in any organizational directory), add the redirect URI http://localhost under Mobile and desktop applications, \
then under API permissions add APIs my organization uses, WindowsDefenderATP, Delegated: Vulnerability.Read and Machine.Read, \
plus Microsoft Graph's delegated permissions, and grant admin consent. Then sign in to Tenant Toolkit with that app's \
client ID (Advanced on the sign-in screen).";

/// A friendlier message for a failed Defender sign-in.
fn sign_in_help(e: &str) -> String {
    let l = e.to_lowercase();
    if l.contains("aadsts500011") || l.contains("was not found in the tenant") {
        "Microsoft Defender for Endpoint or Defender for Business doesn't seem to be set up in this tenant (its API wasn't found). \
Check the tenant has Defender for Business and that devices have been onboarded."
            .into()
    } else if l.contains("aadsts65002") || l.contains("preauthoriz") || l.contains("aadsts650057") || l.contains("aadsts70011") {
        OWN_APP_HELP.into()
    } else if l.contains("cancelled") || l.contains("timed out") {
        e.to_string()
    } else {
        format!("Signing in to the Defender API failed: {e}")
    }
}

fn token_config(sess: &crate::state::Session) -> AuthConfig {
    // Your own app registration: ask for exactly what's needed (dynamic consent).
    // The built-in client: Microsoft Azure CLI, a first-party public client, with .default.
    let own = sess.cfg.client_id != auth::DEFAULT_CLIENT_ID;
    AuthConfig {
        tenant: sess.cfg.tenant.clone(),
        client_id: if own { sess.cfg.client_id.clone() } else { crate::spo::SPO_CLIENT_ID.to_string() },
        scopes: if own {
            format!("offline_access {RESOURCE}/Vulnerability.Read {RESOURCE}/Machine.Read")
        } else {
            format!("offline_access {RESOURCE}/.default")
        },
    }
}

/// An access token for the Defender API, signing in through the browser on first use.
async fn token(app: &AppHandle, state: &AppState) -> Res<String> {
    let (cfg, hint) = {
        let mut guard = state.session.lock().await;
        let sess = guard.as_mut().ok_or("Not signed in")?;
        let cfg = token_config(sess);
        if let Some(t) = &sess.mde {
            if t.expires_at > Instant::now() + Duration::from_secs(120) {
                return Ok(t.access_token.clone());
            }
            if let Some(rt) = t.refresh_token.clone() {
                if let Ok(t) = auth::refresh(&state.http, &cfg, &rt).await {
                    let at = t.access_token.clone();
                    sess.mde = Some(t);
                    return Ok(at);
                }
            }
        }
        (cfg, sess.info.user_principal_name.clone())
    };
    if state.quiet {
        return Err("The Defender API needs you to sign in".into());
    }
    let _ = app.emit("defender-auth", json!({ "pending": true }));
    let (tx, rx) = oneshot::channel();
    if let Some(old) = state.cancel_login.lock().unwrap().replace(tx) {
        let _ = old.send(());
    }
    let result = auth::interactive_login(&state.http, &cfg, &hint, rx).await;
    state.cancel_login.lock().unwrap().take();
    let _ = app.emit("defender-auth", json!({ "pending": false }));
    let t: Tokens = result.map_err(|e| sign_in_help(&e))?;
    let at = t.access_token.clone();
    if let Some(sess) = state.session.lock().await.as_mut() {
        sess.mde = Some(t);
    }
    Ok(at)
}

fn api_error(body: &Value, status: u16) -> String {
    let msg = body["error"]["message"].as_str().unwrap_or("").to_string();
    match status {
        401 | 403 => format!(
            "{}Your account can't read Defender vulnerability data. It needs a role such as Security Reader, Security Administrator or Global Reader.",
            if msg.is_empty() { String::new() } else { format!("{msg}. ") }
        ),
        404 => "Defender vulnerability data isn't available in this tenant (Defender for Business or Defender for Endpoint with vulnerability management is needed).".into(),
        _ if msg.is_empty() => format!("The Defender API returned HTTP {status}"),
        _ => msg,
    }
}

/// Every row of a paged Defender API result, following @odata.nextLink.
async fn get_all(app: &AppHandle, state: &AppState, url: &str, max: usize) -> Res<Vec<Value>> {
    let mut out = Vec::new();
    let mut next = Some(url.to_string());
    while let Some(u) = next.take() {
        let mut attempt = 0u32;
        let page = loop {
            let token = token(app, state).await?;
            let resp = state.http.get(&u).bearer_auth(token).send().await.map_err(|e| format!("Could not reach the Defender API: {e}"))?;
            let status = resp.status().as_u16();
            if matches!(status, 429 | 503) && attempt < 4 {
                attempt += 1;
                tokio::time::sleep(Duration::from_secs(5 * 2u64.pow(attempt))).await;
                continue;
            }
            let body: Value = serde_json::from_str(&resp.text().await.unwrap_or_default()).unwrap_or(Value::Null);
            if !(200..300).contains(&status) {
                return Err(api_error(&body, status));
            }
            break body;
        };
        out.extend(page["value"].as_array().cloned().unwrap_or_default());
        next = page["@odata.nextLink"].as_str().filter(|_| out.len() < max).map(String::from);
    }
    Ok(out)
}

/// A field in either camelCase or PascalCase (the export documents PascalCase, returns camelCase).
fn f(v: &Value, k: &str) -> String {
    let pascal = format!("{}{}", k[..1].to_uppercase(), &k[1..]);
    match v.get(k).or_else(|| v.get(&pascal)) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => String::new(),
        Some(o) => o.to_string(),
    }
}

fn exploit_label(e: &str) -> &'static str {
    match e {
        "ExploitIsVerified" => "Verified exploit",
        "ExploitIsInKit" => "Exploit kit available",
        "ExploitIsPublic" => "Public exploit",
        "NoExploit" | "" => "No known exploit",
        _ => "Unknown",
    }
}

/// "Google Chrome" from vendor "google" and name "chrome"; "Notepad++" from "notepad++" twice.
fn software_label(vendor: &str, name: &str) -> String {
    let (v, n) = (vendor.replace('_', " "), name.replace('_', " "));
    let joined = if v.is_empty() || n.to_lowercase().starts_with(&v.to_lowercase()) { n } else { format!("{v} {n}") };
    joined
        .split_whitespace()
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
        .replace("Mac Os", "macOS")
        .replace(".net", ".NET")
        .replace("Openssl", "OpenSSL")
        .replace("Nodejs", "Node.js")
        .replace("Edge Chromium-based", "Edge")
        .replace("Notepad Plus Plus Notepad++", "Notepad++")
        .replace("Git-scm Git", "Git")
        .replace("Usebruno Bruno", "Bruno")
        .replace("Jetbrains", "JetBrains")
        .replace("Postgresql", "PostgreSQL")
        .replace("Pgadmin", "pgAdmin")
        .replace("Psqlodbc", "psqlODBC")
        .replace("Vm Virtualbox", "VirtualBox")
        .replace("Acrobat Dc", "Acrobat DC")
}

/// Libraries that ship inside other apps, so there's nothing to update by that name.
fn is_component(software: &str) -> bool {
    let l = software.to_lowercase();
    let l = l.trim_end_matches(" for mac").trim_end_matches(" for linux");
    ["openssl", "axios", "next", "apache log4j", "langchain-core", "libwebp", "sqlite", "zlib", "lodash", "jquery", "apache struts", "libcurl"].contains(&l)
}

/// Defender's file locations for a finding (a list, or a string in some responses).
fn paths(v: &Value) -> String {
    match v.get("diskPaths").or_else(|| v.get("DiskPaths")) {
        Some(Value::Array(a)) => {
            let list: Vec<&str> = a.iter().filter_map(|p| p.as_str()).collect();
            let more = list.len().saturating_sub(3);
            let shown = list.iter().take(3).copied().collect::<Vec<_>>().join("; ");
            if more > 0 { format!("{shown}; and {more} more") } else { shown }
        }
        Some(Value::String(s)) => s.clone(),
        _ => String::new(),
    }
}

/// How a device stands. One that hasn't checked in lately and has no findings isn't clean: Defender has no recent data for it.
fn device_status(stale: bool, counts: &[usize; 5]) -> &'static str {
    match (stale, counts.iter().sum::<usize>()) {
        (true, 0) => "No recent data",
        (true, _) => "Out of date",
        (false, 0) => "None found",
        _ if counts[0] + counts[1] > 0 => "Needs action",
        _ => "Lower severity only",
    }
}

fn is_stale(last_seen: &str) -> bool {
    when(last_seen).is_some_and(|t| t < Utc::now() - CDuration::days(14))
}

fn severity_rank(s: &str) -> u8 {
    match s {
        "Critical" => 0,
        "High" => 1,
        "Medium" => 2,
        "Low" => 3,
        _ => 4,
    }
}

/// Defender's timestamps come as RFC 3339 ("2026-12-08T02:49:14Z") or, in the exports,
/// as "2026-12-08 02:49:14.8476880" with no zone (UTC).
fn when(s: &str) -> Option<DateTime<Utc>> {
    let s = s.trim();
    s.parse::<DateTime<Utc>>().ok().or_else(|| {
        let bare = s.trim_end_matches('Z');
        ["%Y-%m-%d %H:%M:%S%.f", "%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%d %H:%M:%S", "%Y-%m-%dT%H:%M:%S"]
            .iter()
            .find_map(|fmt| chrono::NaiveDateTime::parse_from_str(bare, fmt).ok())
            .map(|n| n.and_utc())
    })
}

/// A timestamp as RFC 3339, or as given if it can't be read.
fn iso(s: &str) -> String {
    when(s).map(|t| t.to_rfc3339()).unwrap_or_else(|| s.to_string())
}

/// One action for all of a product's vulnerabilities: newer updates include earlier fixes,
/// so the latest monthly update (Windows, Office, Edge) or the latest version is enough.
fn action_label(software: &str, fixes: &BTreeSet<String>, now: DateTime<Utc>) -> String {
    if software == "Microsoft Teams Classic" {
        return "Uninstall it: classic Teams is retired and replaced by the new Teams".into();
    }
    if is_component(software) {
        return "Part of other software: update the apps that include it (see File location on the Every finding sheet)".into();
    }
    const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    let monthly = fixes
        .iter()
        .filter_map(|f| {
            let mut w = f.split_whitespace();
            let first = w.next()?;
            let m = MONTHS.iter().position(|m| *m == first)?;
            let y: u32 = w.next()?.parse().ok()?;
            f.ends_with("Security Updates").then_some((y, m, f))
        })
        .max();
    match (monthly, fixes.len()) {
        // An old month means an outdated copy was left behind, so naming that month would mislead.
        (Some((y, m, _)), _) if (now.year() * 12 + now.month0() as i32) - (y as i32 * 12 + m as i32) > 6 => "Update to the latest version, or remove it if unused".into(),
        (Some((_, _, f)), _) => format!("Install the latest updates (includes {f})"),
        (None, 1) => fixes.iter().next().cloned().unwrap_or_default(),
        _ => "Update to the latest version".into(),
    }
}

/// What the client should do, in words, from Defender's recommended security update.
fn fix_label(update: &str, cve: &str, software: &str) -> String {
    let u = update.trim();
    let apple = software.contains("macOS") || software.starts_with("Apple") || software.contains("Safari");
    if u.is_empty() || u.eq_ignore_ascii_case(cve) {
        "Update to the latest version".into()
    } else if u.chars().all(|c| c.is_ascii_digit()) && apple {
        format!("Apple security update (support.apple.com/{u})")
    } else if u.to_lowercase().starts_with("mfsa") {
        format!("Mozilla security advisory {u}")
    } else if u.starts_with("https://chromereleases.googleblog.com") {
        "Update Chrome to the latest version".into()
    } else if u.chars().all(|c| c.is_ascii_digit()) {
        format!("KB{u}")
    } else {
        u.to_string()
    }
}

/// Open vulnerabilities per device and per CVE, what's new in the last `days` days,
/// and what was fixed in the last 14 days (as far back as the API keeps changes).
#[tauri::command]
pub async fn defender_vulnerability_report(app: AppHandle, state: tauri::State<'_, AppState>, days: Option<i64>) -> Res<Value> {
    let days = days.unwrap_or(90).clamp(7, 365);
    let since = Utc::now() - CDuration::days(days);
    let run = crate::reports::Run::new(&app, "defender");
    run.progress("Signing in to the Defender API…");
    token(&app, &state).await?;
    run.progress("Reading open vulnerabilities on every onboarded device…");
    let findings = get_all(&app, &state, &format!("{API}/api/machines/SoftwareVulnerabilitiesByMachine?pageSize=50000"), 1_000_000).await?;
    run.check()?;
    run.progress("Reading devices and recent changes…");
    let delta_since = (Utc::now() - CDuration::days(14)).format("%Y-%m-%dT%H:%M:%SZ");
    let (machines_url, changes_url) =
        (format!("{API}/api/machines?$top=10000"), format!("{API}/api/machines/SoftwareVulnerabilityChangesByMachine?pageSize=50000&sinceTime={delta_since}"));
    let (machines, changes) = tokio::join!(get_all(&app, &state, &machines_url, 100_000), get_all(&app, &state, &changes_url, 1_000_000));
    let mut notes = Vec::new();

    // Per device
    struct Dev {
        name: String,
        os: String,
        counts: [usize; 5],
        new: usize,
        exploitable: usize,
    }
    let mut devices: HashMap<String, Dev> = HashMap::new();
    // Per CVE
    struct Cve {
        severity: String,
        cvss: f64,
        exploit: &'static str,
        software: BTreeSet<String>,
        devices: BTreeSet<String>,
        first_seen: Option<DateTime<Utc>>,
        update: BTreeSet<String>,
    }
    let mut cves: HashMap<String, Cve> = HashMap::new();
    // Per fix: one action (an update to install) usually closes many vulnerabilities.
    struct Action {
        counts: [usize; 5],
        cves: BTreeSet<String>,
        devices: BTreeSet<String>,
        exploitable: BTreeSet<String>,
        cvss: f64,
        oldest: Option<DateTime<Utc>>,
        fixes: BTreeSet<String>,
    }
    let mut actions: HashMap<String, Action> = HashMap::new();
    let mut rows = Vec::with_capacity(findings.len());
    for v in &findings {
        let dev_id = f(v, "deviceId");
        let name = f(v, "deviceName");
        let sev = Some(f(v, "vulnerabilitySeverityLevel")).filter(|s| !s.is_empty()).unwrap_or_else(|| "Not rated".into());
        let cve_id = f(v, "cveId");
        let first = when(&f(v, "firstSeenTimestamp"));
        let is_new = first.map(|t| t >= since).unwrap_or(false);
        let exploit = exploit_label(&f(v, "exploitabilityLevel"));
        let software = software_label(&f(v, "softwareVendor"), &f(v, "softwareName"));
        let version = f(v, "softwareVersion");
        let update = fix_label(&f(v, "recommendedSecurityUpdate"), &cve_id, &software);
        let cvss: f64 = f(v, "cvssScore").parse().unwrap_or(0.0);
        let d = devices.entry(dev_id).or_insert_with(|| Dev { name: name.clone(), os: f(v, "osPlatform"), counts: [0; 5], new: 0, exploitable: 0 });
        d.counts[severity_rank(&sev) as usize] += 1;
        d.new += is_new as usize;
        d.exploitable += (exploit != "No known exploit" && exploit != "Unknown") as usize;
        let c = cves.entry(cve_id.clone()).or_insert_with(|| Cve {
            severity: sev.clone(),
            cvss,
            exploit,
            software: BTreeSet::new(),
            devices: BTreeSet::new(),
            first_seen: first,
            update: BTreeSet::new(),
        });
        let a = actions.entry(software.clone()).or_insert_with(|| Action {
            counts: [0; 5],
            cves: BTreeSet::new(),
            devices: BTreeSet::new(),
            exploitable: BTreeSet::new(),
            cvss: 0.0,
            oldest: None,
            fixes: BTreeSet::new(),
        });
        a.fixes.insert(update.clone());
        if a.cves.insert(cve_id.clone()) {
            a.counts[severity_rank(&sev) as usize] += 1;
        }
        a.devices.insert(name.clone());
        if exploit != "No known exploit" && exploit != "Unknown" {
            a.exploitable.insert(cve_id.clone());
        }
        a.cvss = a.cvss.max(cvss);
        if first.is_some() && (a.oldest.is_none() || first < a.oldest) {
            a.oldest = first;
        }
        c.software.insert(software.clone());
        c.devices.insert(name.clone());
        if !update.is_empty() {
            c.update.insert(update.clone());
        }
        if first.is_some() && (c.first_seen.is_none() || first < c.first_seen) {
            c.first_seen = first;
        }
        rows.push(json!({
            "device": name, "os": f(v, "osPlatform"), "cveId": cve_id, "severity": sev, "cvss": cvss, "exploit": exploit,
            "software": software, "version": version, "update": update, "firstSeen": iso(&f(v, "firstSeenTimestamp")),
            "lastSeen": iso(&f(v, "lastSeenTimestamp")), "new": is_new, "path": paths(v),
        }));
    }
    rows.sort_by_key(|r| (severity_rank(r["severity"].as_str().unwrap_or("")), r["device"].as_str().unwrap_or("").to_lowercase()));

    let mut cve_rows: Vec<Value> = cves
        .into_iter()
        .map(|(id, c)| {
            json!({
                "cveId": id, "severity": c.severity, "cvss": c.cvss, "exploit": c.exploit,
                "software": c.software.into_iter().collect::<Vec<_>>().join(", "),
                "deviceCount": c.devices.len(), "devices": c.devices.into_iter().collect::<Vec<_>>().join(", "),
                "firstSeen": c.first_seen.map(|t| t.to_rfc3339()), "new": c.first_seen.map(|t| t >= since).unwrap_or(false),
                "update": c.update.into_iter().collect::<Vec<_>>().join(", "),
            })
        })
        .collect();
    let mut action_rows: Vec<Value> = actions
        .into_iter()
        .map(|(software, a)| {
            json!({
                "fix": action_label(&software, &a.fixes, Utc::now()), "software": software, "cves": a.cves.len(),
                "critical": a.counts[0], "high": a.counts[1], "medium": a.counts[2], "low": a.counts[3],
                "exploitable": a.exploitable.len(), "cvss": a.cvss,
                "deviceCount": a.devices.len(), "devices": a.devices.into_iter().collect::<Vec<_>>().join(", "),
                "oldest": a.oldest.map(|t| t.to_rfc3339()), "old": a.oldest.map(|t| t < since).unwrap_or(false),
            })
        })
        .collect();
    let n = |v: &Value, k: &str| v[k].as_u64().unwrap_or(0);
    action_rows.sort_by(|a, b| {
        n(b, "critical")
            .cmp(&n(a, "critical"))
            .then(n(b, "high").cmp(&n(a, "high")))
            .then(n(b, "cves").cmp(&n(a, "cves")))
    });
    cve_rows.sort_by(|a, b| {
        severity_rank(a["severity"].as_str().unwrap_or(""))
            .cmp(&severity_rank(b["severity"].as_str().unwrap_or("")))
            .then(b["cvss"].as_f64().unwrap_or(0.0).total_cmp(&a["cvss"].as_f64().unwrap_or(0.0)))
            .then(b["deviceCount"].as_u64().cmp(&a["deviceCount"].as_u64()))
    });

    // Every onboarded device, so clean ones show too.
    let mut device_rows: Vec<Value> = Vec::new();
    match machines {
        Ok(ms) => {
            for m in &ms {
                if f(m, "onboardingStatus") != "Onboarded" && !f(m, "onboardingStatus").is_empty() {
                    continue;
                }
                let id = f(m, "id");
                let d = devices.remove(&id);
                let counts = d.as_ref().map(|d| d.counts).unwrap_or([0; 5]);
                device_rows.push(json!({
                    "device": f(m, "computerDnsName"), "os": format!("{} {}", f(m, "osPlatform"), f(m, "version")).trim().to_string(),
                    "status": device_status(is_stale(&f(m, "lastSeen")), &counts), "exposure": f(m, "exposureLevel"), "lastSeen": f(m, "lastSeen"), "health": f(m, "healthStatus"),
                    "critical": counts[0], "high": counts[1], "medium": counts[2], "low": counts[3],
                    "total": counts.iter().sum::<usize>(), "new": d.as_ref().map(|d| d.new).unwrap_or(0),
                    "exploitable": d.as_ref().map(|d| d.exploitable).unwrap_or(0),
                }));
            }
        }
        Err(e) => notes.push(format!("The device list couldn't be read, so devices with no findings aren't listed: {e}")),
    }
    // Devices with findings that weren't in the device list.
    for d in devices.into_values() {
        device_rows.push(json!({
            "device": d.name, "os": d.os, "status": device_status(false, &d.counts), "exposure": "", "lastSeen": "", "health": "",
            "critical": d.counts[0], "high": d.counts[1], "medium": d.counts[2], "low": d.counts[3],
            "total": d.counts.iter().sum::<usize>(), "new": d.new, "exploitable": d.exploitable,
        }));
    }
    device_rows.sort_by_key(|d| {
        (
            std::cmp::Reverse(d["critical"].as_u64().unwrap_or(0)),
            std::cmp::Reverse(d["high"].as_u64().unwrap_or(0)),
            std::cmp::Reverse(d["total"].as_u64().unwrap_or(0)),
            d["device"].as_str().unwrap_or("").to_lowercase(),
        )
    });

    // One row per device and vulnerability (the latest fix), leaving out ones that are open again.
    let open: std::collections::HashSet<(String, String)> = rows
        .iter()
        .map(|r| (r["device"].as_str().unwrap_or("").to_lowercase(), r["cveId"].as_str().unwrap_or("").to_string()))
        .collect();
    let fixed: Vec<Value> = match changes {
        Ok(cs) => {
            let mut latest: HashMap<(String, String), Value> = HashMap::new();
            for c in cs.iter().filter(|c| f(c, "status") == "Fixed") {
                let key = (f(c, "deviceName").to_lowercase(), f(c, "cveId"));
                if open.contains(&key) {
                    continue;
                }
                let at = iso(&f(c, "eventTimestamp"));
                if latest.get(&key).is_some_and(|v| v["fixed"].as_str().unwrap_or("") >= at.as_str()) {
                    continue;
                }
                latest.insert(
                    key,
                    json!({
                        "device": f(c, "deviceName"), "cveId": f(c, "cveId"),
                        "severity": Some(f(c, "vulnerabilitySeverityLevel")).filter(|s| !s.is_empty()).unwrap_or_else(|| "Not rated".into()),
                        "software": software_label(&f(c, "softwareVendor"), &f(c, "softwareName")), "fixed": at,
                    }),
                );
            }
            let mut v: Vec<Value> = latest.into_values().collect();
            v.sort_by_key(|r| (severity_rank(r["severity"].as_str().unwrap_or("")), r["device"].as_str().unwrap_or("").to_lowercase()));
            v
        }
        Err(e) => {
            notes.push(format!("Recent fixes couldn't be read: {e}"));
            vec![]
        }
    };
    let stale: Vec<String> = device_rows
        .iter()
        .filter(|d| is_stale(d["lastSeen"].as_str().unwrap_or("")))
        .map(|d| d["device"].as_str().unwrap_or("").to_string())
        .collect();
    if !stale.is_empty() {
        notes.push(format!(
            "{} checked in with Defender for over 14 days: {}. Their results may be out of date, and one with no findings can't be assumed to be clean.",
            if stale.len() == 1 { "One device hasn't".to_string() } else { format!("{} devices haven't", stale.len()) },
            stale.join(", ")
        ));
    }
    notes.push(format!(
        "This lists vulnerabilities that are open now. \"New\" means first seen in the last {}. First seen is when Defender first detected it on a device, \
so on devices added to Defender recently a vulnerability can be older than its date. Defender only keeps the last 14 days of fixes, \
so anything found and fixed before then isn't listed.",
        match days { 90 => "3 months".to_string(), 180 => "6 months".to_string(), d => format!("{d} days") }
    ));

    let who = state.who().await;
    crate::audit::record(&app, &who, "Defender vulnerability report", &who.tenant_name, true, &format!("{} findings, {} CVEs", rows.len(), cve_rows.len()));
    Ok(json!({ "days": days, "findings": rows, "cves": cve_rows, "actions": action_rows, "devices": device_rows, "fixed": fixed, "notes": notes }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_both_field_casings() {
        let v = json!({ "CveId": "CVE-2025-1", "cvssScore": 9.8, "deviceName": "PC1" });
        assert_eq!(f(&v, "cveId"), "CVE-2025-1");
        assert_eq!(f(&v, "cvssScore"), "9.8");
        assert_eq!(f(&v, "deviceName"), "PC1");
        assert_eq!(f(&v, "missing"), "");
    }

    #[test]
    fn explains_sign_in_failures() {
        assert!(sign_in_help("AADSTS65002: Consent between first party application ... preauthorization").contains("own app registration"));
        assert!(sign_in_help("AADSTS500011: The resource principal named https://api.securitycenter.microsoft.com was not found in the tenant").contains("doesn't seem to be set up"));
        assert_eq!(sign_in_help("Sign-in cancelled"), "Sign-in cancelled");
        let now = when("2026-12-23T00:00:00Z").unwrap();
        let action_label = |f: &BTreeSet<String>| super::action_label("Microsoft Windows 11", f, now);
        assert_eq!(exploit_label("ExploitIsVerified"), "Verified exploit");
        assert_eq!(software_label("google", "chrome"), "Google Chrome");
        assert_eq!(software_label("apple", "mac_os"), "Apple macOS");
        let set = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<BTreeSet<_>>();
        assert_eq!(
            action_label(&set(&["October 2026 Security Updates", "December 2026 Security Updates", "July 2026 Security Updates"])),
            "Install the latest updates (includes December 2026 Security Updates)"
        );
        assert_eq!(action_label(&set(&["Mozilla security advisory mfsa2026-1", "Mozilla security advisory mfsa2026-2"])), "Update to the latest version");
        assert_eq!(action_label(&set(&["KB5050001"])), "KB5050001");
        assert_eq!(fix_label("CVE-2026-1", "CVE-2026-1", "Python"), "Update to the latest version");
        assert_eq!(fix_label("149043", "CVE-2026-2", "Apple macOS"), "Apple security update (support.apple.com/149043)");
        assert_eq!(fix_label("mfsa2026-74", "CVE-2026-3", "Mozilla Firefox"), "Mozilla security advisory mfsa2026-74");
        assert_eq!(fix_label("December 2026 Security Updates", "CVE-2026-4", "Microsoft Windows 11"), "December 2026 Security Updates");
        let t = when("2026-12-08 02:49:14.8476880").unwrap();
        assert_eq!(t.to_rfc3339(), "2026-12-08T02:49:14.847688+00:00");
        assert!(when("2026-12-08T02:49:14Z").is_some());
        assert!(when("2026-12-08T02:49:14.1234567").is_some());
        assert_eq!(software_label("notepad++", "notepad++"), "Notepad++");
        assert_eq!(software_label("microsoft", "windows_11"), "Microsoft Windows 11");
        assert!(severity_rank("Critical") < severity_rank("Low"));
    }

    #[test]
    fn sensible_actions_and_device_status() {
        let now = when("2026-12-23T00:00:00Z").unwrap();
        let set = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<BTreeSet<_>>();
        assert!(action_label("OpenSSL", &set(&["a", "b"]), now).starts_with("Part of other software"));
        assert!(action_label("Next For Mac", &set(&["a"]), now).starts_with("Part of other software"));
        assert!(action_label("Microsoft Teams Classic", &set(&["September 2023 Security Updates"]), now).starts_with("Uninstall"));
        assert_eq!(action_label("Microsoft .NET", &set(&["October 2024 Security Updates"]), now), "Update to the latest version, or remove it if unused");
        assert_eq!(software_label("notepad_plus_plus", "notepad++"), "Notepad++");
        assert_eq!(device_status(true, &[0; 5]), "No recent data");
        assert_eq!(device_status(true, &[1, 0, 0, 0, 0]), "Out of date");
        assert_eq!(device_status(false, &[0; 5]), "None found");
        assert_eq!(device_status(false, &[0, 2, 0, 0, 0]), "Needs action");
        assert_eq!(device_status(false, &[0, 0, 2, 0, 0]), "Lower severity only");
        assert_eq!(paths(&json!({ "diskPaths": ["a", "b", "c", "d"] })), "a; b; c; and 1 more");
        assert_eq!(paths(&json!({})), "");
    }
}
