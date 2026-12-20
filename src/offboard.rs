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
        "delegateOneDrive" => ("Offboard: delegate OneDrive access", delegate_onedrive(&app, &state, &uid, &upn, &options).await),
        "removeGroups" => ("Offboard: remove group memberships", remove_groups(&app, &state, &uid, &upn).await),
        "removeLicenses" => ("Offboard: remove licences", remove_licenses(&state, &uid).await),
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
    Ok((s(&d, "userPrincipalName"), s(&d, "displayName")))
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

async fn remove_licenses(state: &AppState, uid: &str) -> Res<String> {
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
    if !direct.is_empty() {
        graph::post(state, &format!("/users/{uid}/assignLicense"), &json!({ "addLicenses": [], "removeLicenses": direct })).await?;
    }
    let names = crate::licensing::sku_names(state).await;
    let named: Vec<String> = direct.iter().map(|id| names.get(&id.to_lowercase()).cloned().unwrap_or_else(|| id.clone())).collect();
    let mut msg = format!("Removed {} directly assigned licence(s)", direct.len());
    if !named.is_empty() {
        msg.push_str(&format!(": {}", named.join(", ")));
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
