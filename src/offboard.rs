//! Offboarding: the front end runs each selected step in order and shows the
//! outcome per step. Every step is written to the audit log.

use crate::audit;
use crate::commands::{annotate_group, generate_password_inner, s, Res};
use crate::exo;
use crate::graph::{self, seg, BatchItem};
use crate::state::AppState;
use serde::Deserialize;
use serde_json::{json, Value};
use tauri::{AppHandle, State};

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct OffboardOptions {
    pub internal_message: String,
    pub external_message: String,
    /// Who gets access to the mailbox and OneDrive: a UPN or object ID, or "manager"
    /// for the person's manager.
    pub delegate: String,
    /// Show the mailbox in the delegate's Outlook (Full Access automapping).
    pub delegate_automap: Option<bool>,
    /// Also let the delegate send as the mailbox.
    pub delegate_send_as: bool,
    /// When forwarding mail, keep a copy in the mailbox too.
    pub forward_keep_copy: Option<bool>,
}

#[tauri::command]
pub async fn offboard_step(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    step: String,
    options: OffboardOptions,
) -> Res<String> {
    let who = state.who().await;
    let user = graph::get(&state, &format!("/users/{}?$select=id,userPrincipalName,displayName,onPremisesSyncEnabled", seg(&id))).await?;
    let upn = s(&user, "userPrincipalName");
    let uid = s(&user, "id");

    let (label, result) = match step.as_str() {
        "block" => ("Offboard: block sign-in", block(&state, &uid).await),
        "revoke" => ("Offboard: revoke sessions", revoke(&state, &uid).await),
        "resetPassword" => ("Offboard: reset password", reset_password(&state, &uid).await),
        "retireDevices" => ("Offboard: retire personal devices", crate::devices::retire_personal(&state, &uid).await),
        "removeMfa" =>("Offboard: remove MFA methods", crate::mfa::remove_all(&state, &uid).await),
        "autoReply" => ("Offboard: automatic replies", auto_reply(&app, &state, &upn, &options).await),
        "convertShared" => ("Offboard: convert to shared mailbox", convert_shared(&app, &state, &upn).await),
        "hideGal" => ("Offboard: hide from address lists", hide_gal(&app, &state, &upn).await),
        "delegateMailbox" => ("Offboard: delegate mailbox access", delegate_mailbox(&app, &state, &uid, &upn, &options).await),
        "forwardMail" => ("Offboard: forward email", forward_mail(&app, &state, &uid, &upn, &options).await),
        "transferOwnership" => ("Offboard: hand over group ownership", transfer_ownership(&app, &state, &user, &options).await),
        "delegateOneDrive" => ("Offboard: delegate OneDrive access", delegate_onedrive(&app, &state, &uid, &upn, &options).await),
        "removeGroups" => ("Offboard: remove group memberships", remove_groups(&app, &state, &uid, &upn).await),
        "removeLicenses" => ("Offboard: remove licences", remove_licenses(&app, &state, &uid, &upn).await),
        other => return Err(format!("Unknown step '{other}'")),
    };
    match &result {
        Ok(msg) => audit::record(&app, &who, label, &upn, true, msg),
        Err(e) => audit::record(&app, &who, label, &upn, false, e),
    }
    result
}

async fn block(state: &AppState, uid: &str) -> Res<String> {
    graph::patch(state, &format!("/users/{uid}"), &json!({ "accountEnabled": false })).await?;
    Ok("Sign-in blocked".into())
}

async fn revoke(state: &AppState, uid: &str) -> Res<String> {
    graph::post(state, &format!("/users/{uid}/revokeSignInSessions"), &json!({})).await?;
    Ok("Refresh tokens and sessions revoked".into())
}

async fn reset_password(state: &AppState, uid: &str) -> Res<String> {
    let pw = generate_password_inner();
    let body = json!({ "passwordProfile": { "password": pw, "forceChangePasswordNextSignIn": true } });
    graph::patch(state, &format!("/users/{uid}"), &body).await?;
    Ok("Password reset to a random value that nobody knows".into())
}

async fn auto_reply(app: &AppHandle, state: &AppState, upn: &str, o: &OffboardOptions) -> Res<String> {
    let internal = o.internal_message.trim();
    if internal.is_empty() {
        return Err("Enter an automatic reply message".into());
    }
    let external = if o.external_message.trim().is_empty() { internal } else { o.external_message.trim() };
    // Exchange stores these as HTML.
    let html = crate::exchange::text_to_html;
    exo::invoke(app, state, "Set-MailboxAutoReplyConfiguration", json!({
        "Identity": upn,
        "AutoReplyState": "Enabled",
        "InternalMessage": html(internal),
        "ExternalMessage": html(external),
        "ExternalAudience": "All",
    }))
    .await?;
    Ok("Automatic replies switched on".into())
}

async fn convert_shared(app: &AppHandle, state: &AppState, upn: &str) -> Res<String> {
    exo::invoke(app, state, "Set-Mailbox", json!({ "Identity": upn, "Type": "Shared" })).await?;
    Ok("Mailbox converted to shared (no licence needed up to 50 GB)".into())
}

async fn hide_gal(app: &AppHandle, state: &AppState, upn: &str) -> Res<String> {
    exo::invoke(app, state, "Set-Mailbox", json!({ "Identity": upn, "HiddenFromAddressListsEnabled": true })).await?;
    Ok("Hidden from the global address list".into())
}

/// The delegate's UPN and display name.
async fn delegate_of(state: &AppState, uid: &str, o: &OffboardOptions) -> Res<(String, String)> {
    delegate_user(state, uid, o).await.map(|d| (s(&d, "userPrincipalName"), s(&d, "displayName")))
}

/// The delegate's user object (id, displayName, userPrincipalName).
async fn delegate_user(state: &AppState, uid: &str, o: &OffboardOptions) -> Res<Value> {
    let who = o.delegate.trim();
    if who.is_empty() {
        return Err("Choose who gets access".into());
    }
    let sel = "$select=id,displayName,userPrincipalName,accountEnabled";
    let d = if who.eq_ignore_ascii_case("manager") {
        graph::get(state, &format!("/users/{uid}/manager?{sel}"))
            .await
            .map_err(|_| "They don't have a manager set in Entra. Choose a person to give access to instead".to_string())?
    } else {
        graph::get(state, &format!("/users/{}?{sel}", seg(who))).await.map_err(|e| format!("Couldn't find {who}: {e}"))?
    };
    if s(&d, "id") == uid {
        return Err("The delegate can't be the person being offboarded".into());
    }
    if d["accountEnabled"] == false {
        return Err(format!("{} has sign-in blocked, so couldn't use the access", s(&d, "displayName")));
    }
    Ok(d)
}

async fn forward_mail(app: &AppHandle, state: &AppState, uid: &str, upn: &str, o: &OffboardOptions) -> Res<String> {
    let (dupn, dname) = delegate_of(state, uid, o).await?;
    let keep = o.forward_keep_copy.unwrap_or(true);
    exo::invoke(app, state, "Set-Mailbox", json!({
        "Identity": upn, "ForwardingAddress": dupn, "DeliverToMailboxAndForward": keep,
    }))
    .await?;
    Ok(format!(
        "New email is forwarded to {dname} ({dupn}){}",
        if keep { " and a copy is kept in the mailbox" } else { " and not kept in the mailbox" }
    ))
}

/// Makes the delegate an owner of every group, Team and distribution list the person
/// owns, then removes the person as an owner, so nothing is left without an owner.
async fn transfer_ownership(app: &AppHandle, state: &AppState, user: &Value, o: &OffboardOptions) -> Res<String> {
    let uid = s(user, "id");
    let d = delegate_user(state, &uid, o).await?;
    let (did, dupn, dname) = (s(&d, "id"), s(&d, "userPrincipalName"), s(&d, "displayName"));
    let owned = graph::get_all(
        state,
        &format!("/users/{uid}/ownedObjects/microsoft.graph.group?$select=id,displayName,groupTypes,securityEnabled,mailEnabled,onPremisesSyncEnabled,mail&$top=999"),
        false,
        5000,
    )
    .await?;
    if owned.is_empty() {
        return Ok("Doesn't own any groups, Teams or distribution lists".into());
    }
    let (mut moved, mut skipped, mut failed) = (Vec::new(), Vec::new(), Vec::new());
    for g in owned.iter().map(annotate_group) {
        let (gid, name) = (s(&g, "id"), s(&g, "displayName"));
        if g["synced"] == true {
            skipped.push(name);
            continue;
        }
        let in_exchange = matches!(s(&g, "kind").as_str(), "Distribution list" | "Mail-enabled security");
        let r: Res<()> = if in_exchange {
            hand_over_dl(app, state, &gid, user, &dupn).await
        } else {
            async {
                let add = graph::post(state, &format!("/groups/{gid}/owners/$ref"), &json!({ "@odata.id": format!("{}/directoryObjects/{did}", graph::GRAPH) })).await;
                if let Err(e) = add {
                    if !e.to_lowercase().contains("already exist") {
                        return Err(e);
                    }
                }
                graph::delete(state, &format!("/groups/{gid}/owners/{uid}/$ref")).await.map(|_| ())
            }
            .await
        };
        match r {
            Ok(()) => moved.push(name),
            Err(e) => failed.push(format!("{name} ({e})")),
        }
    }
    let mut msg = format!("{dname} ({dupn}) now owns {} of {}", moved.len(), owned.len());
    if !moved.is_empty() {
        msg.push_str(&format!(": {}", moved.join(", ")));
    }
    if !skipped.is_empty() {
        msg.push_str(&format!("; synced from AD, change the owner there: {}", skipped.join(", ")));
    }
    if !failed.is_empty() {
        msg.push_str(&format!("; failed: {}", failed.join(", ")));
        return Err(msg);
    }
    Ok(msg)
}

/// Distribution lists and mail-enabled security groups keep their owners in Exchange (ManagedBy).
async fn hand_over_dl(app: &AppHandle, state: &AppState, gid: &str, user: &Value, dupn: &str) -> Res<()> {
    let g = exo::invoke(app, state, "Get-DistributionGroup", json!({ "Identity": gid })).await?;
    let g = crate::exchange::rows(g).into_iter().next().ok_or("Not found in Exchange Online")?;
    let current = crate::exchange::list(&g, "ManagedBy");
    let upn = s(user, "userPrincipalName").to_lowercase();
    let alias = upn.split('@').next().unwrap_or("").to_string();
    let name = s(user, "displayName").to_lowercase();
    let is_leaver = |o: &String| {
        let o = o.to_lowercase();
        o == upn || o == alias || o == name || o == s(user, "id").to_lowercase()
    };
    let mut next: Vec<String> = current.iter().filter(|o| !is_leaver(o)).cloned().collect();
    if !current.iter().any(|o| o.eq_ignore_ascii_case(dupn)) {
        next.push(dupn.to_string());
    }
    exo::invoke(app, state, "Set-DistributionGroup", json!({ "Identity": gid, "ManagedBy": next, "BypassSecurityGroupManagerCheck": true })).await?;
    Ok(())
}

async fn delegate_mailbox(app: &AppHandle, state: &AppState, uid: &str, upn: &str, o: &OffboardOptions) -> Res<String> {
    let (dupn, dname) = delegate_of(state, uid, o).await?;
    let automap = o.delegate_automap.unwrap_or(true);
    exo::invoke(app, state, "Add-MailboxPermission", json!({
        "Identity": upn, "User": dupn, "AccessRights": ["FullAccess"], "InheritanceType": "All", "AutoMapping": automap,
    }))
    .await?;
    let mut msg = format!(
        "{dname} ({dupn}) has Full Access{}",
        if automap { "; the mailbox appears in their Outlook" } else { "; add the mailbox to Outlook manually" }
    );
    if o.delegate_send_as {
        match exo::invoke(app, state, "Add-RecipientPermission", json!({
            "Identity": upn, "Trustee": dupn, "AccessRights": ["SendAs"], "Confirm": false,
        }))
        .await
        {
            Ok(_) => msg.push_str(" and can Send As"),
            Err(e) => return Err(format!("{msg}, but Send As failed: {e}")),
        }
    }
    Ok(msg)
}

async fn delegate_onedrive(app: &AppHandle, state: &AppState, uid: &str, upn: &str, o: &OffboardOptions) -> Res<String> {
    let (dupn, dname) = delegate_of(state, uid, o).await?;
    let url = crate::spo::grant_onedrive(app, state, upn, &dupn).await.map_err(|e| {
        format!("{e}. You can also give access in the Microsoft 365 admin centre: Users > the user > OneDrive > Create link to files")
    })?;
    Ok(format!("{dname} ({dupn}) can open the OneDrive at {url}"))
}

async fn remove_groups(app: &AppHandle, state: &AppState, uid: &str, upn: &str) -> Res<String> {
    let member_of = graph::get_all(state, &format!("/users/{uid}/memberOf?$top=999"), false, 5000).await?;
    let groups: Vec<Value> = member_of
        .iter()
        .filter(|o| o["@odata.type"] == "#microsoft.graph.group")
        .map(annotate_group)
        .collect();
    if groups.is_empty() {
        return Ok("Not a member of any groups".into());
    }

    let mut removed: Vec<String> = Vec::new();
    let mut skipped: Vec<String> = Vec::new();
    let mut failed: Vec<String> = Vec::new();
    let mut via_graph: Vec<&Value> = Vec::new();
    let mut via_exchange: Vec<&Value> = Vec::new();
    for g in &groups {
        if g["manageable"] == true {
            via_graph.push(g);
        } else if g["dynamic"] == true || g["synced"] == true {
            skipped.push(s(g, "displayName"));
        } else {
            via_exchange.push(g); // mail-enabled security groups and distribution lists
        }
    }

    let items = via_graph
        .iter()
        .map(|g| BatchItem::delete(format!("/groups/{}/members/{uid}/$ref", s(g, "id"))))
        .collect();
    for (k, r) in graph::batch(state, items, |_| {}).await.into_iter().enumerate() {
        if r.ok() || r.status == 404 {
            removed.push(s(via_graph[k], "displayName"));
        } else {
            failed.push(format!("{} ({})", s(via_graph[k], "displayName"), r.error()));
        }
    }
    for g in via_exchange {
        let r = exo::invoke(app, state, "Remove-DistributionGroupMember", json!({
            "Identity": s(g, "id"),
            "Member": upn,
            "BypassSecurityGroupManagerCheck": true,
            "Confirm": false,
        }))
        .await;
        match r {
            Ok(_) => removed.push(s(g, "displayName")),
            Err(e) => failed.push(format!("{} ({e})", s(g, "displayName"))),
        }
    }

    let mut msg = format!("Removed from {} of {} groups", removed.len(), groups.len());
    if !removed.is_empty() {
        msg.push_str(&format!(": {}", removed.join(", ")));
    }
    if !skipped.is_empty() {
        msg.push_str(&format!("; skipped dynamic/synced: {}", skipped.join(", ")));
    }
    if !failed.is_empty() {
        msg.push_str(&format!("; failed: {}", failed.join(", ")));
        return Err(msg);
    }
    Ok(msg)
}

const SHARED_LIMIT: u64 = 50 * 1024 * 1024 * 1024;

/// Why a mailbox still needs an Exchange licence once it's shared: over 50 GB,
/// an online archive, or litigation hold.
fn licence_reasons(size: Option<u64>, archive: bool, hold: bool) -> Vec<String> {
    let mut r = Vec::new();
    if let Some(b) = size.filter(|b| *b > SHARED_LIMIT) {
        r.push(format!("the mailbox is {:.1} GB (shared mailboxes over 50 GB need a licence)", b as f64 / 1024f64.powi(3)));
    }
    if archive {
        r.push("it has an online archive".into());
    }
    if hold {
        r.push("it's on litigation hold".into());
    }
    r
}

/// Licences that include Exchange Online (mailbox, kiosk or archiving).
fn has_exchange(plans: &[String]) -> bool {
    plans.iter().any(|p| p.to_uppercase().starts_with("EXCHANGE_S_"))
}

/// None when there's no mailbox; otherwise the reasons it must stay licensed.
async fn mailbox_reasons(app: &AppHandle, state: &AppState, upn: &str) -> Res<Option<Vec<String>>> {
    use crate::exchange::{bytes, rows, txt};
    let mbx = match exo::invoke(app, state, "Get-Mailbox", json!({ "Identity": upn })).await {
        Ok(v) => rows(v).into_iter().next(),
        Err(e) if crate::exchange::no_mailbox(e.clone()) != e => None,
        Err(e) => return Err(e),
    };
    let Some(mbx) = mbx else { return Ok(None) };
    let stats = exo::invoke(app, state, "Get-MailboxStatistics", json!({ "Identity": upn })).await?;
    let size = rows(stats).into_iter().next().and_then(|s| bytes(&txt(&s, "TotalItemSize")));
    let guid = txt(&mbx, "ArchiveGuid");
    let archive = txt(&mbx, "ArchiveStatus").eq_ignore_ascii_case("Active") || (!guid.is_empty() && !guid.starts_with("00000000"));
    let hold = txt(&mbx, "LitigationHoldEnabled").eq_ignore_ascii_case("true");
    Ok(Some(licence_reasons(size, archive, hold)))
}

async fn remove_licenses(app: &AppHandle, state: &AppState, uid: &str, upn: &str) -> Res<String> {
    let u = graph::get(state, &format!("/users/{uid}?$select=assignedLicenses,licenseAssignmentStates")).await?;
    let states = u["licenseAssignmentStates"].as_array().cloned().unwrap_or_default();
    let mut direct: Vec<String> = states
        .iter()
        .filter(|st| st["assignedByGroup"].is_null())
        .map(|st| s(st, "skuId"))
        .collect();
    direct.sort();
    direct.dedup();
    let inherited = states.iter().filter(|st| !st["assignedByGroup"].is_null()).count();
    if direct.is_empty() && inherited == 0 {
        return Ok("No licences assigned".into());
    }

    // A mailbox that's too big, archived or on hold stops working without a licence,
    // so keep the licences that include Exchange in those cases.
    let mut kept: Vec<String> = Vec::new();
    let mut note = String::new();
    if !direct.is_empty() {
        match mailbox_reasons(app, state, upn).await {
            Ok(Some(reasons)) if !reasons.is_empty() => {
                let details = graph::get(state, &format!("/users/{uid}/licenseDetails?$select=skuId,servicePlans")).await?;
                let exchange: Vec<String> = details["value"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|l| {
                        let plans: Vec<String> = l["servicePlans"].as_array().into_iter().flatten().map(|p| s(p, "servicePlanName")).collect();
                        has_exchange(&plans)
                    })
                    .map(|l| s(l, "skuId").to_lowercase())
                    .collect();
                kept = direct.iter().filter(|id| exchange.contains(&id.to_lowercase())).cloned().collect();
                direct.retain(|id| !exchange.contains(&id.to_lowercase()));
                if !kept.is_empty() {
                    note = format!("Kept {{kept}} because {}", reasons.join(" and "));
                }
            }
            Ok(_) => {}
            Err(e) => note = format!("Couldn't check the mailbox size first ({e}); check it isn't over 50 GB or archived"),
        }
    }
    if !direct.is_empty() {
        graph::post(state, &format!("/users/{uid}/assignLicense"), &json!({ "addLicenses": [], "removeLicenses": direct })).await?;
    }
    let names = crate::licensing::sku_names(state).await;
    let name = |id: &String| names.get(&id.to_lowercase()).cloned().unwrap_or_else(|| id.clone());
    let named: Vec<String> = direct.iter().map(name).collect();
    let mut msg = format!("Removed {} directly assigned licence(s)", direct.len());
    if !named.is_empty() {
        msg.push_str(&format!(": {}", named.join(", ")));
    }
    if !note.is_empty() {
        let kept_names: Vec<String> = kept.iter().map(name).collect();
        msg.push_str(&format!("; {}", note.replace("{kept}", &kept_names.join(", "))));
    }
    if inherited > 0 {
        msg.push_str(&format!(
            "; {inherited} licence(s) come from group membership and drop off when the user leaves those groups"
        ));
    }
    Ok(msg)
}

/// Checks a pasted or imported list before bulk offboarding: who each entry is,
/// whether they're already blocked or synced from AD, and any admin roles they hold.
#[tauri::command]
pub async fn offboard_check(app: AppHandle, state: State<'_, AppState>, inputs: Vec<String>) -> Res<Vec<Value>> {
    let st: &AppState = &state;
    let resolved = crate::commands::resolve_users(&app, st, "offboard", &inputs).await;
    let ids: Vec<String> = resolved.iter().filter_map(|r| r.as_ref().ok().map(|u| s(u, "id"))).collect();
    let items = ids
        .iter()
        .map(|id| BatchItem::get(format!("/users/{}/memberOf/microsoft.graph.directoryRole?$select=displayName", seg(id))))
        .collect();
    let roles: std::collections::HashMap<String, Vec<String>> = ids
        .iter()
        .cloned()
        .zip(graph::batch(st, items, |_| {}).await)
        .map(|(id, r)| (id, r.body["value"].as_array().into_iter().flatten().map(|x| s(x, "displayName")).collect()))
        .collect();
    let mut seen = std::collections::HashSet::new();
    Ok(inputs
        .iter()
        .zip(resolved)
        .map(|(input, r)| match r {
            Ok(u) => {
                let id = s(&u, "id");
                json!({
                    "input": input, "found": true, "duplicate": !seen.insert(id.clone()),
                    "id": id.clone(), "displayName": s(&u, "displayName"), "userPrincipalName": s(&u, "userPrincipalName"),
                    "jobTitle": s(&u, "jobTitle"), "userType": s(&u, "userType"),
                    "enabled": u["accountEnabled"].as_bool().unwrap_or(true),
                    "synced": u["onPremisesSyncEnabled"].as_bool().unwrap_or(false),
                    "roles": roles.get(&id).cloned().unwrap_or_default(),
                })
            }
            Err(e) => json!({ "input": input, "found": false, "error": e }),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mailbox_licence_reasons() {
        assert!(licence_reasons(Some(10 * 1024 * 1024 * 1024), false, false).is_empty());
        let r = licence_reasons(Some(62 * 1024 * 1024 * 1024), true, false);
        assert_eq!(r.len(), 2);
        assert!(r[0].contains("62.0 GB"));
        assert!(licence_reasons(None, false, true)[0].contains("litigation hold"));
    }

    #[test]
    fn exchange_licences() {
        assert!(has_exchange(&["EXCHANGE_S_ENTERPRISE".into(), "TEAMS1".into()]));
        assert!(has_exchange(&["exchange_s_archive_addon".into()]));
        assert!(!has_exchange(&["TEAMS1".into(), "INTUNE_A".into()]));
    }
}
