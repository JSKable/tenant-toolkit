//! Exchange Online steps for new accounts (distribution lists, shared mailbox
//! access) that have to wait until Exchange has picked the account up.
//!
//! Steps are saved to a queue file, so they survive the app closing. A worker
//! retries them every 30 seconds at first, then every 5 minutes, for up to a day,
//! against whichever tenant each step belongs to, without switching the UI and
//! without opening a browser. It emits `exchange-followup` (per user, what was
//! done or failed) and `exchange-queue` (queue changed) events.

use crate::audit;
use crate::commands::{s, Res};
use crate::exo;
use crate::graph::{self, seg};
use crate::onboarding::SharedAccess;
use crate::state::{load_settings, AppState};
use crate::tenants;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Step {
    DistributionList { id: String, name: String },
    FullAccess { mailbox: String },
    SendAs { mailbox: String },
}

impl Step {
    pub fn label(&self) -> String {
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

/// Steps for one new user: distribution lists, then Full Access and Send As on shared mailboxes.
pub fn steps_for(dls: &[(String, String)], shared: &[SharedAccess]) -> Vec<Step> {
    let mut steps: Vec<Step> = dls.iter().map(|(id, name)| Step::DistributionList { id: id.clone(), name: name.clone() }).collect();
    for m in shared {
        let full = Step::FullAccess { mailbox: m.address.clone() };
        if !steps.contains(&full) {
            steps.push(full);
        }
        let send = Step::SendAs { mailbox: m.address.clone() };
        if m.send_as && !steps.contains(&send) {
            steps.push(send);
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

/// Errors Exchange gives while a new account hasn't reached it yet, or that are
/// worth trying again (network trouble).
fn retryable(e: &str) -> bool {
    let l = e.to_lowercase();
    [
        "couldn't be found", "could not be found", "couldn't find", "not found", "doesn't exist", "does not exist",
        "isn't a valid", "is not a valid", "no mailbox", "isn't a mailbox", "not a mail", "could not reach", "http 5",
    ]
    .iter()
    .any(|p| l.contains(p))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum JobState {
    Waiting,
    Failed,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: String,
    pub profile_id: String,
    pub tenant_id: String,
    pub tenant_name: String,
    pub user: String,
    pub step: Step,
    /// Unix seconds.
    pub created: i64,
    pub next_try: i64,
    pub attempts: u32,
    pub state: JobState,
    /// Why it failed, or why it's still waiting.
    #[serde(default)]
    pub note: String,
}

const FIRST_TRY: i64 = 20;
const FAST_TRIES: u32 = 20;
const FAST_GAP: i64 = 30;
const SLOW_GAP: i64 = 300;
const GIVE_UP_AFTER: i64 = 24 * 3600;
const NOT_CONNECTED_GAP: i64 = 120;
const TICK: Duration = Duration::from_secs(15);

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

/// What happens to a job after a failed attempt at `now`.
fn after_failure(mut j: Job, e: &str, now: i64) -> Job {
    if e == exo::SIGN_IN_NEEDED {
        // Not the step's fault: wait for a sign-in without using up attempts.
        j.note = format!("Waiting for an Exchange Online sign-in to {}: press Retry while signed in to it", j.tenant_name);
        j.next_try = now + SLOW_GAP;
        return j;
    }
    if !retryable(e) {
        j.state = JobState::Failed;
        j.note = e.to_string();
        return j;
    }
    j.attempts += 1;
    if now - j.created >= GIVE_UP_AFTER {
        j.state = JobState::Failed;
        j.note = format!("Exchange still didn't have the account after a day ({e}). Does it have an Exchange Online licence?");
        return j;
    }
    j.next_try = now + if j.attempts < FAST_TRIES { FAST_GAP } else { SLOW_GAP };
    j.note = if j.attempts >= FAST_TRIES {
        "Exchange hasn't picked up the account yet: still trying every 5 minutes. Check it has an Exchange Online licence.".into()
    } else {
        "Waiting for Exchange to pick up the new account".into()
    };
    j
}

fn queue_path(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_data_dir().ok().map(|d| d.join("exchange-queue.json"))
}

fn load(app: &AppHandle) -> Vec<Job> {
    queue_path(app)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save(app: &AppHandle, jobs: &[Job]) -> Res<()> {
    let p = queue_path(app).ok_or("No app data folder available")?;
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(jobs).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    std::fs::rename(tmp, p).map_err(|e| e.to_string())
}

/// Changes the queue file under the queue lock.
async fn update<T>(app: &AppHandle, state: &AppState, f: impl FnOnce(&mut Vec<Job>) -> T) -> Res<T> {
    let _g = state.queue.lock().await;
    let mut jobs = load(app);
    let out = f(&mut jobs);
    save(app, &jobs)?;
    let _ = app.emit("exchange-queue", json!({ "count": jobs.len() }));
    Ok(out)
}

fn new_id() -> String {
    format!("{:016x}", rand::random::<u64>())
}

/// Queues Exchange steps for new users in the current tenant and wakes the worker.
pub async fn enqueue(app: &AppHandle, state: &AppState, work: Vec<(String, Vec<Step>)>) -> Res<usize> {
    let who = state.who().await;
    let t = now();
    let jobs: Vec<Job> = work
        .into_iter()
        .flat_map(|(user, steps)| {
            let who = who.clone();
            steps.into_iter().map(move |step| Job {
                id: new_id(),
                profile_id: who.profile_id.clone(),
                tenant_id: who.tenant_id.clone(),
                tenant_name: who.tenant_name.clone(),
                user: user.clone(),
                step,
                created: t,
                next_try: t + FIRST_TRY,
                attempts: 0,
                state: JobState::Waiting,
                note: "Waiting for Exchange to pick up the new account".into(),
            })
        })
        .collect();
    let n = jobs.len();
    if n > 0 {
        update(app, state, |q| q.extend(jobs)).await?;
        state.queue_kick.notify_one();
    }
    Ok(n)
}

/// Runs every due job once. Network calls happen outside the queue lock, so the
/// UI can list, retry or dismiss jobs meanwhile; results are applied by job ID.
async fn process(app: &AppHandle, state: &AppState) {
    let t = now();
    let due: Vec<Job> = {
        let _g = state.queue.lock().await;
        load(app).into_iter().filter(|j| j.state == JobState::Waiting && j.next_try <= t).collect()
    };
    if due.is_empty() {
        return;
    }
    let profiles = load_settings(crate::commands::config_dir(app)).profiles;
    let mut by_profile: BTreeMap<String, Vec<Job>> = BTreeMap::new();
    for j in due {
        by_profile.entry(j.profile_id.clone()).or_default().push(j);
    }

    // job id -> None (done) or the updated job
    let mut results: Vec<(String, Option<Job>)> = Vec::new();
    // (tenant, user) -> (done, failed)
    let mut report: BTreeMap<(String, String), (Vec<String>, Vec<String>)> = BTreeMap::new();
    for (pid, jobs) in by_profile {
        let opened = match profiles.iter().find(|p| p.id == pid) {
            Some(p) => tenants::open(state, p).await,
            None => Err("That saved account was removed".into()),
        };
        let scratch = match opened {
            Ok(s) => s,
            Err(e) => {
                for mut j in jobs {
                    j.note = format!("Waiting for you to sign in to {} ({e})", j.tenant_name);
                    j.next_try = now() + NOT_CONNECTED_GAP;
                    results.push((j.id.clone(), Some(j)));
                }
                continue;
            }
        };
        let who = scratch.who().await;
        let mut need_sign_in = false;
        for j in jobs {
            if need_sign_in {
                results.push((j.id.clone(), Some(after_failure(j, exo::SIGN_IN_NEEDED, now()))));
                continue;
            }
            let label = j.step.label();
            let key = (j.tenant_name.clone(), j.user.clone());
            match j.step.run(app, &scratch, &j.user).await {
                Ok(()) => {
                    audit::record(app, &who, j.step.audit_action(), &j.user, true, &format!("{label} (new account)"));
                    report.entry(key).or_default().0.push(label);
                    results.push((j.id.clone(), None));
                }
                Err(e) => {
                    need_sign_in = e == exo::SIGN_IN_NEEDED;
                    let next = after_failure(j, &e, now());
                    if next.state == JobState::Failed {
                        audit::record(app, &who, next.step.audit_action(), &next.user, false, &format!("{label}: {}", next.note));
                        report.entry(key).or_default().1.push(format!("{label}: {}", next.note));
                    }
                    results.push((next.id.clone(), Some(next)));
                }
            }
        }
        tenants::give_back(state, scratch).await;
    }

    let _ = update(app, state, |q| {
        for (id, r) in results {
            if let Some(pos) = q.iter().position(|j| j.id == id) {
                match r {
                    // Keep a dismissal or manual retry that happened meanwhile.
                    Some(j) if q[pos].next_try <= t => q[pos] = j,
                    Some(_) => {}
                    None => {
                        q.remove(pos);
                    }
                }
            }
        }
    })
    .await;
    for ((tenant, user), (done, failed)) in report {
        let _ = app.emit("exchange-followup", json!({ "user": user, "tenant": tenant, "done": done, "failed": failed }));
    }
}

/// Starts the background worker. Call once at startup.
pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        loop {
            process(&app, &state).await;
            tokio::select! {
                _ = tokio::time::sleep(TICK) => {}
                _ = state.queue_kick.notified() => {}
            }
        }
    });
}

fn view(j: &Job) -> Value {
    json!({
        "id": j.id, "tenantName": j.tenant_name, "tenantId": j.tenant_id, "user": j.user, "label": j.step.label(),
        "created": j.created, "nextTry": j.next_try, "attempts": j.attempts,
        "failed": j.state == JobState::Failed, "note": j.note,
    })
}

#[tauri::command]
pub async fn list_exchange_queue(app: AppHandle, state: State<'_, AppState>) -> Res<Vec<Value>> {
    let _g = state.queue.lock().await;
    let mut jobs = load(&app);
    jobs.sort_by_key(|j| (j.state == JobState::Waiting, -j.created));
    Ok(jobs.iter().map(view).collect())
}

/// Tries jobs again now (all when `ids` is empty). With `connect`, first signs in
/// to Exchange Online for the current tenant, through the browser if needed.
#[tauri::command]
pub async fn retry_exchange_jobs(app: AppHandle, state: State<'_, AppState>, ids: Vec<String>, connect: bool) -> Res<usize> {
    if connect {
        exo::ensure_signed_in(&app, &state).await?;
    }
    let t = now();
    let n = update(&app, &state, |q| {
        let mut n = 0;
        for j in q.iter_mut().filter(|j| ids.is_empty() || ids.contains(&j.id)) {
            if j.state == JobState::Failed {
                // A fresh day of retries.
                j.created = t;
                j.attempts = 0;
            }
            j.state = JobState::Waiting;
            j.next_try = t;
            j.note = "Trying again…".into();
            n += 1;
        }
        n
    })
    .await?;
    state.queue_kick.notify_one();
    Ok(n)
}

#[tauri::command]
pub async fn dismiss_exchange_jobs(app: AppHandle, state: State<'_, AppState>, ids: Vec<String>) -> Res<usize> {
    update(&app, &state, |q| {
        let before = q.len();
        q.retain(|j| !ids.contains(&j.id));
        before - q.len()
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job() -> Job {
        Job {
            id: "1".into(), profile_id: "p".into(), tenant_id: "t".into(), tenant_name: "Contoso".into(), user: "jo@contoso.com".into(),
            step: Step::FullAccess { mailbox: "sales@contoso.com".into() }, created: 1000, next_try: 1020, attempts: 0,
            state: JobState::Waiting, note: String::new(),
        }
    }

    #[test]
    fn steps_dedupe_and_order() {
        let st = steps_for(
            &[("g1".into(), "All staff".into())],
            &[
                SharedAccess { address: "sales@contoso.com".into(), send_as: true },
                SharedAccess { address: "hr@contoso.com".into(), send_as: false },
                SharedAccess { address: "sales@contoso.com".into(), send_as: false },
            ],
        );
        let labels: Vec<String> = st.iter().map(Step::label).collect();
        assert_eq!(labels, ["distribution list All staff", "Full Access to sales@contoso.com", "Send As on sales@contoso.com", "Full Access to hr@contoso.com"]);
    }

    #[test]
    fn retryable_errors() {
        assert!(retryable("Couldn't find object \"jo@contoso.com\". Please make sure that it was spelled correctly"));
        assert!(retryable("The operation couldn't be performed because object 'jo' couldn't be found"));
        assert!(retryable("Could not reach Exchange Online: timed out"));
        assert!(!retryable("Access is denied"));
    }

    #[test]
    fn backoff_then_give_up() {
        let j = after_failure(job(), "couldn't be found", 1030);
        assert_eq!((j.attempts, j.next_try, j.state.clone()), (1, 1060, JobState::Waiting));
        let mut late = job();
        late.attempts = FAST_TRIES;
        let j = after_failure(late, "couldn't be found", 5000);
        assert_eq!(j.next_try, 5000 + SLOW_GAP);
        let j = after_failure(job(), "couldn't be found", 1000 + GIVE_UP_AFTER);
        assert_eq!(j.state, JobState::Failed);
    }

    #[test]
    fn hard_errors_fail_at_once_and_sign_in_waits() {
        let j = after_failure(job(), "Access is denied", 1030);
        assert_eq!((j.state, j.note.as_str()), (JobState::Failed, "Access is denied"));
        let j = after_failure(job(), exo::SIGN_IN_NEEDED, 1030);
        assert_eq!((j.state, j.attempts), (JobState::Waiting, 0));
    }

    #[test]
    fn job_file_round_trip() {
        let text = serde_json::to_string(&vec![job()]).unwrap();
        assert!(text.contains("\"kind\":\"fullAccess\""));
        let back: Vec<Job> = serde_json::from_str(&text).unwrap();
        assert_eq!(back[0].step, job().step);
    }
}
