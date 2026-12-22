//! Single-object group management: add or remove one user or device, group
//! members and owners. Distribution lists and mail-enabled security groups go
//! through Exchange Online because Graph can't change their membership.

use crate::audit;
use crate::commands::{annotate_group, is_guid, s, Res};
use crate::graph::{self, seg};
use crate::state::AppState;
use reqwest::Method;
use serde_json::{json, Value};
use tauri::{AppHandle, State};

const GROUP_SELECT: &str = "id,displayName,mail,description,groupTypes,securityEnabled,mailEnabled,onPremisesSyncEnabled,membershipRule,visibility,createdDateTime";

async fn group(state: &AppState, gid: &str) -> Res<Value> {
    graph::get(state, &format!("/groups/{}?$select={GROUP_SELECT}", seg(gid))).await
}

/// (display label, UPN if a user) for audit lines and Exchange calls.
async fn member_label(state: &AppState, member_id: &str) -> (String, String) {
    match graph::get(state, &format!("/directoryObjects/{}", seg(member_id))).await {
        Ok(o) => {
            let upn = s(&o, "userPrincipalName");
            let name = if !upn.is_empty() { upn.clone() } else { s(&o, "displayName") };
            (if name.is_empty() { member_id.to_string() } else { name }, upn)
        }
        Err(_) => (member_id.to_string(), String::new()),
    }
}

fn not_member(e: &str) -> bool {
    let l = e.to_lowercase();
    l.contains("not found") || l.contains("does not exist") || l.contains("isn't a member") || l.contains("not a member")
}

/// Adds or removes a user or device. `add` = true to add.
pub(crate) async fn change_membership(app: &AppHandle, state: &AppState, gid: &str, member_id: &str, add: bool) -> Res<String> {
    if !is_guid(member_id) {
        return Err("Pick a user or device from the list".into());
    }
    let g = annotate_group(&group(state, gid).await?);
    let gname = s(&g, "displayName");
    let (label, upn) = member_label(state, member_id).await;
    let r: Res<String> = if g["manageable"] == true {
        if add {
            match graph::post(
                state,
                &format!("/groups/{}/members/$ref", seg(gid)),
                &json!({ "@odata.id": format!("{}/directoryObjects/{member_id}", graph::GRAPH) }),
            )
            .await
            {
                Ok(_) => Ok(format!("Added to {gname}")),
                Err(e) if e.to_lowercase().contains("already exist") => Ok(format!("Already a member of {gname}")),
                Err(e) => Err(e),
            }
        } else {
            match graph::request(state, Method::DELETE, &format!("/groups/{}/members/{member_id}/$ref", seg(gid)), None, false).await {
                Ok(_) => Ok(format!("Removed from {gname}")),
                Err(e) if not_member(&e) => Ok(format!("Wasn't a member of {gname}")),
                Err(e) => Err(e),
            }
        }
    } else if g["dynamic"] == true {
        Err(format!("{gname} has dynamic membership, so members are set by its rule, not by hand"))
    } else if g["synced"] == true {
        Err(format!("{gname} is synced from Active Directory, so change its members there"))
    } else if upn.is_empty() {
        Err(format!("{gname} is a distribution list; only people can be members"))
    } else {
        // Distribution list or mail-enabled security group.
        let cmd = if add { "Add-DistributionGroupMember" } else { "Remove-DistributionGroupMember" };
        let mut params = json!({ "Identity": gid, "Member": upn, "BypassSecurityGroupManagerCheck": true });
        if !add {
            params["Confirm"] = json!(false);
        }
        match crate::exo::invoke(app, state, cmd, params).await {
            Ok(_) => Ok(format!("{} {gname}", if add { "Added to" } else { "Removed from" })),
            Err(e) if add && e.to_lowercase().contains("already a member") => Ok(format!("Already a member of {gname}")),
            Err(e) if !add && not_member(&e) => Ok(format!("Wasn't a member of {gname}")),
            Err(e) => Err(e),
        }
    };
    let who = state.who().await;
    audit::record(app, &who, if add { "Add to group" } else { "Remove from group" }, &label, r.is_ok(),
        &match &r { Ok(m) => m.clone(), Err(e) => format!("{gname}: {e}") });
    r
}

#[tauri::command]
pub async fn group_add_member(app: AppHandle, state: State<'_, AppState>, group_id: String, member_id: String) -> Res<String> {
    change_membership(&app, &state, &group_id, &member_id, true).await
}

#[tauri::command]
pub async fn group_remove_member(app: AppHandle, state: State<'_, AppState>, group_id: String, member_id: String) -> Res<String> {
    change_membership(&app, &state, &group_id, &member_id, false).await
}

fn member_view(o: &Value) -> Value {
    let t = o["@odata.type"].as_str().unwrap_or("").trim_start_matches("#microsoft.graph.");
    let kind = match t {
        "user" => "user",
        "device" => "device",
        "group" => "group",
        "servicePrincipal" => "app",
        "orgContact" => "contact",
        _ => "other",
    };
    let detail = [s(o, "userPrincipalName"), s(o, "mail"), s(o, "operatingSystem")].into_iter().find(|x| !x.is_empty()).unwrap_or_default();
    json!({
        "id": s(o, "id"),
        "kind": kind,
        "displayName": s(o, "displayName"),
        "detail": detail,
        "userType": s(o, "userType"),
        "accountEnabled": o["accountEnabled"],
    })
}

/// Group info, owners and members (first 2,000).
#[tauri::command]
pub async fn group_detail(state: State<'_, AppState>, group_id: String) -> Res<Value> {
    let st: &AppState = &state;
    let gid = seg(&group_id);
    let sel = "id,displayName,userPrincipalName,mail,operatingSystem,userType,accountEnabled";
    let p_owners = format!("/groups/{gid}/owners?$select={sel}&$top=100");
    let p_members = format!("/groups/{gid}/members?$select={sel}&$top=999");
    let (g, owners, members) = tokio::join!(group(st, &group_id), graph::get(st, &p_owners), graph::get_all(st, &p_members, false, 2000));
    let g = g?;
    let mut info = annotate_group(&g);
    info["membershipRule"] = g["membershipRule"].clone();
    info["visibility"] = g["visibility"].clone();
    info["createdDateTime"] = g["createdDateTime"].clone();
    let mut members: Vec<Value> = members.unwrap_or_default().iter().map(member_view).collect();
    members.sort_by_key(|m| m["displayName"].as_str().unwrap_or("").to_lowercase());
    let owners: Vec<Value> = owners.ok().and_then(|o| o["value"].as_array().cloned()).unwrap_or_default().iter().map(member_view).collect();
    Ok(json!({ "group": info, "owners": owners, "members": members, "truncated": members.len() >= 2000 }))
}

async fn change_owner(app: &AppHandle, state: &AppState, gid: &str, user_id: &str, add: bool) -> Res<()> {
    if !is_guid(user_id) {
        return Err("Pick a user from the list".into());
    }
    let gname = group(state, gid).await.map(|g| s(&g, "displayName")).unwrap_or_else(|_| gid.to_string());
    let (label, _) = member_label(state, user_id).await;
    let r = if add {
        graph::post(state, &format!("/groups/{}/owners/$ref", seg(gid)), &json!({ "@odata.id": format!("{}/users/{user_id}", graph::GRAPH) }))
            .await
            .map(|_| ())
            .or_else(|e| if e.to_lowercase().contains("already exist") { Ok(()) } else { Err(e) })
    } else {
        graph::request(state, Method::DELETE, &format!("/groups/{}/owners/{user_id}/$ref", seg(gid)), None, false).await.map(|_| ())
    };
    let r = r.map_err(|e| {
        if e.to_lowercase().contains("last owner") {
            format!("{e} Add another owner first.")
        } else {
            e
        }
    });
    let who = state.who().await;
    audit::record(app, &who, if add { "Add group owner" } else { "Remove group owner" }, &label, r.is_ok(),
        &match &r { Ok(()) => gname.clone(), Err(e) => format!("{gname}: {e}") });
    r
}

#[tauri::command]
pub async fn group_add_owner(app: AppHandle, state: State<'_, AppState>, group_id: String, user_id: String) -> Res<()> {
    change_owner(&app, &state, &group_id, &user_id, true).await
}

#[tauri::command]
pub async fn group_remove_owner(app: AppHandle, state: State<'_, AppState>, group_id: String, user_id: String) -> Res<()> {
    change_owner(&app, &state, &group_id, &user_id, false).await
}

/// The Entra device object behind an Intune device, and its groups.
#[tauri::command]
pub async fn device_groups(state: State<'_, AppState>, aad_device_id: String) -> Res<Value> {
    if !is_guid(&aad_device_id) || aad_device_id.starts_with("00000000") {
        return Err("This device isn't registered in Entra ID, so it can't be in groups".into());
    }
    let f = urlencoding::encode(&format!("deviceId eq '{aad_device_id}'")).into_owned();
    let v = graph::get(&state, &format!("/devices?$filter={f}&$select=id,displayName")).await?;
    let dev = v["value"].get(0).cloned().ok_or("No matching device was found in Entra ID")?;
    let oid = s(&dev, "id");
    let member_of = graph::get_all(&state, &format!("/devices/{oid}/memberOf?$top=999"), false, 2000).await?;
    let mut groups: Vec<Value> = member_of.iter().filter(|o| o["@odata.type"] == "#microsoft.graph.group").map(annotate_group).collect();
    groups.sort_by_key(|g| g["displayName"].as_str().unwrap_or("").to_lowercase());
    Ok(json!({ "objectId": oid, "groups": groups }))
}
