//! Distribution lists and mail-enabled security groups through Exchange Online
//! (see exo.rs): list, create, members, owners, settings and delete. Graph can't
//! change these groups, so everything goes through Exchange. Every change is audited.

use crate::audit;
use crate::commands::{verified_domains, Res};
use crate::exchange::{list, rows, txt};
use crate::exo;
use crate::state::AppState;
use serde_json::{json, Value};
use tauri::{AppHandle, State};

fn summary(g: &Value) -> Value {
    json!({
        "id": txt(g, "Guid"),
        "objectId": txt(g, "ExternalDirectoryObjectId"),
        "displayName": txt(g, "DisplayName"),
        "primarySmtp": txt(g, "PrimarySmtpAddress"),
        "alias": txt(g, "Alias"),
        "security": txt(g, "RecipientTypeDetails") == "MailUniversalSecurityGroup",
        "roomList": txt(g, "RecipientTypeDetails") == "RoomList",
        "hidden": g["HiddenFromAddressListsEnabled"] == true,
        // RequireSenderAuthenticationEnabled = only people in the organisation can send to it.
        "external": g["RequireSenderAuthenticationEnabled"] == false,
        "synced": g["IsDirSynced"] == true,
        "owners": list(g, "ManagedBy"),
        "created": txt(g, "WhenCreated"),
    })
}

/// Turns the bare Exchange "couldn't find object" error into something actionable.
fn not_found(e: String) -> String {
    let l = e.to_lowercase();
    if l.contains("couldn't be found") || l.contains("could not be found") || l.contains("couldn't find") {
        format!("{e} Check the address, or pick the person from the list.")
    } else {
        e
    }
}

async fn get_group(app: &AppHandle, state: &AppState, identity: &str) -> Res<Value> {
    rows(exo::invoke(app, state, "Get-DistributionGroup", json!({ "Identity": identity })).await?)
        .into_iter()
        .next()
        .ok_or_else(|| "Distribution list not found".to_string())
}

async fn not_synced(app: &AppHandle, state: &AppState, identity: &str) -> Res<Value> {
    let g = get_group(app, state, identity).await?;
    if g["IsDirSynced"] == true {
        return Err(format!("{} is synced from on-premises Active Directory, so change it there", txt(&g, "DisplayName")));
    }
    Ok(g)
}

#[tauri::command]
pub async fn list_distribution_lists(app: AppHandle, state: State<'_, AppState>) -> Res<Vec<Value>> {
    let v = exo::invoke_all(&app, &state, "Get-DistributionGroup", json!({ "ResultSize": "Unlimited" })).await?;
    let mut out: Vec<Value> = v.iter().map(summary).collect();
    out.sort_by_key(|g| g["displayName"].as_str().unwrap_or("").to_lowercase());
    Ok(out)
}

/// Settings, owners (with addresses) and members.
#[tauri::command]
pub async fn distribution_list_detail(app: AppHandle, state: State<'_, AppState>, identity: String) -> Res<Value> {
    let g = get_group(&app, &state, &identity).await?;
    let members = exo::invoke_all(&app, &state, "Get-DistributionGroupMember", json!({ "Identity": identity, "ResultSize": "Unlimited" })).await?;
    let mut members: Vec<Value> = members
        .iter()
        .map(|m| json!({
            "name": txt(m, "DisplayName"),
            "address": txt(m, "PrimarySmtpAddress"),
            "type": txt(m, "RecipientTypeDetails"),
            "identity": if txt(m, "PrimarySmtpAddress").is_empty() { txt(m, "Identity") } else { txt(m, "PrimarySmtpAddress") },
        }))
        .collect();
    members.sort_by_key(|m| m["name"].as_str().unwrap_or("").to_lowercase());
    // ManagedBy holds Exchange identities (often an alias or GUID); look up readable names.
    let mut owners = Vec::new();
    for o in list(&g, "ManagedBy").into_iter().take(25) {
        let r = exo::invoke(&app, &state, "Get-Recipient", json!({ "Identity": o })).await.ok().and_then(|v| rows(v).into_iter().next());
        owners.push(match r {
            Some(r) => json!({ "identity": o, "name": txt(&r, "DisplayName"), "address": txt(&r, "PrimarySmtpAddress") }),
            None => json!({ "identity": o, "name": o, "address": "" }),
        });
    }
    let mut out = summary(&g);
    out["owners"] = json!(owners);
    out["members"] = json!(members);
    out["joinRestriction"] = json!(txt(&g, "MemberJoinRestriction"));
    out["notes"] = json!(txt(&g, "Notes"));
    Ok(out)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn create_distribution_list(
    app: AppHandle,
    state: State<'_, AppState>,
    display_name: String,
    address: String,
    owners: Vec<String>,
    members: Vec<String>,
    allow_external: bool,
    security: bool,
) -> Res<String> {
    let who = state.who().await;
    let display_name = display_name.trim().to_string();
    let address = address.trim().to_lowercase();
    if display_name.is_empty() {
        return Err("Enter a name".into());
    }
    let (alias, domain) = address.split_once('@').ok_or("Enter the address, like team@contoso.com")?;
    if alias.is_empty() || !alias.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)) {
        return Err("The address contains characters that aren't allowed".into());
    }
    if !verified_domains(&state).await?.iter().any(|d| d.eq_ignore_ascii_case(domain)) {
        return Err(format!("'{domain}' isn't a verified domain in this tenant"));
    }
    let clean = |v: Vec<String>| v.into_iter().map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect::<Vec<_>>();
    let (owners, members) = (clean(owners), clean(members));
    let mut p = json!({
        "Name": display_name, "DisplayName": display_name, "Alias": alias, "PrimarySmtpAddress": address,
        "Type": if security { "Security" } else { "Distribution" },
        "RequireSenderAuthenticationEnabled": !allow_external,
        "MemberJoinRestriction": "Closed",
    });
    if !owners.is_empty() {
        p["ManagedBy"] = json!(owners);
        p["CopyOwnerToMember"] = json!(false);
    }
    if !members.is_empty() {
        p["Members"] = json!(members);
    }
    let r = exo::invoke(&app, &state, "New-DistributionGroup", p).await.map_err(not_found).map(|_| {
        let mut m = format!("Created {address}");
        if !members.is_empty() {
            m.push_str(&format!(" with {} member{}", members.len(), if members.len() == 1 { "" } else { "s" }));
        }
        if allow_external {
            m.push_str("; people outside the organisation can email it");
        }
        m
    });
    audit::record(&app, &who, if security { "Create mail-enabled security group" } else { "Create distribution list" }, &address, r.is_ok(),
        &match &r { Ok(m) => m.clone(), Err(e) => e.clone() });
    r
}

/// Adds or removes one member: a user, contact or group, by address.
#[tauri::command]
pub async fn distribution_list_member(app: AppHandle, state: State<'_, AppState>, identity: String, member: String, add: bool) -> Res<String> {
    let who = state.who().await;
    let member = member.trim().to_string();
    let r: Res<String> = async {
        if member.is_empty() {
            return Err("Choose someone, or type their email address".to_string());
        }
        let g = not_synced(&app, &state, &identity).await?;
        let name = txt(&g, "DisplayName");
        let cmd = if add { "Add-DistributionGroupMember" } else { "Remove-DistributionGroupMember" };
        let mut p = json!({ "Identity": identity, "Member": member, "BypassSecurityGroupManagerCheck": true });
        if !add {
            p["Confirm"] = json!(false);
        }
        match exo::invoke(&app, &state, cmd, p).await {
            Ok(_) => Ok(format!("{} {name}", if add { format!("Added {member} to") } else { format!("Removed {member} from") })),
            Err(e) if add && e.to_lowercase().contains("already a member") => Ok(format!("{member} is already a member of {name}")),
            Err(e) => Err(not_found(e)),
        }
    }
    .await;
    audit::record(&app, &who, if add { "Add to distribution list" } else { "Remove from distribution list" }, &identity, r.is_ok(),
        &match &r { Ok(m) => m.clone(), Err(e) => format!("{member}: {e}") });
    r
}

/// Adds or removes an owner (ManagedBy). Owners can manage members in Outlook.
#[tauri::command]
pub async fn distribution_list_owner(app: AppHandle, state: State<'_, AppState>, identity: String, owner: String, add: bool) -> Res<String> {
    let who = state.who().await;
    let owner = owner.trim().to_string();
    let r: Res<String> = async {
        if owner.is_empty() {
            return Err("Choose someone".to_string());
        }
        let g = not_synced(&app, &state, &identity).await?;
        let current = list(&g, "ManagedBy");
        let next: Vec<String> = if add {
            if current.iter().any(|o| o.eq_ignore_ascii_case(&owner)) {
                return Ok(format!("{owner} is already an owner"));
            }
            current.into_iter().chain(std::iter::once(owner.clone())).collect()
        } else {
            let left: Vec<String> = current.iter().filter(|o| !o.eq_ignore_ascii_case(&owner)).cloned().collect();
            if left.len() == current.len() {
                return Err(format!("{owner} isn't an owner"));
            }
            if left.is_empty() {
                return Err("A distribution list needs at least one owner. Add the new owner first.".into());
            }
            left
        };
        exo::invoke(&app, &state, "Set-DistributionGroup", json!({ "Identity": identity, "ManagedBy": next, "BypassSecurityGroupManagerCheck": true }))
            .await
            .map_err(not_found)?;
        Ok(if add { format!("{owner} is now an owner") } else { format!("{owner} is no longer an owner") })
    }
    .await;
    audit::record(&app, &who, if add { "Add distribution list owner" } else { "Remove distribution list owner" }, &identity, r.is_ok(),
        &match &r { Ok(m) => m.clone(), Err(e) => format!("{owner}: {e}") });
    r
}

/// setting: external (bool, allow outside senders) | hidden (bool) | displayName (string)
#[tauri::command]
pub async fn set_distribution_list(app: AppHandle, state: State<'_, AppState>, identity: String, setting: String, value: Value) -> Res<String> {
    let who = state.who().await;
    let r: Res<String> = async {
        not_synced(&app, &state, &identity).await?;
        let mut p = json!({ "Identity": identity, "BypassSecurityGroupManagerCheck": true });
        let done = match (setting.as_str(), &value) {
            ("external", Value::Bool(b)) => {
                p["RequireSenderAuthenticationEnabled"] = json!(!b);
                if *b { "People outside the organisation can now email this list" } else { "Only people in the organisation can email this list" }.to_string()
            }
            ("hidden", Value::Bool(b)) => {
                p["HiddenFromAddressListsEnabled"] = json!(b);
                if *b { "Hidden from the address list" } else { "Shown in the address list" }.to_string()
            }
            ("displayName", Value::String(n)) if !n.trim().is_empty() => {
                p["DisplayName"] = json!(n.trim());
                format!("Renamed to {}", n.trim())
            }
            _ => return Err("Unknown setting".to_string()),
        };
        exo::invoke(&app, &state, "Set-DistributionGroup", p).await?;
        Ok(done)
    }
    .await;
    audit::record(&app, &who, "Change distribution list", &identity, r.is_ok(), &match &r { Ok(m) => m.clone(), Err(e) => e.clone() });
    r
}

#[tauri::command]
pub async fn delete_distribution_list(app: AppHandle, state: State<'_, AppState>, identity: String) -> Res<String> {
    let who = state.who().await;
    let r: Res<String> = async {
        let g = not_synced(&app, &state, &identity).await?;
        exo::invoke(&app, &state, "Remove-DistributionGroup", json!({ "Identity": identity, "BypassSecurityGroupManagerCheck": true, "Confirm": false })).await?;
        Ok(format!("Deleted {}", txt(&g, "DisplayName")))
    }
    .await;
    audit::record(&app, &who, "Delete distribution list", &identity, r.is_ok(), &match &r { Ok(m) => m.clone(), Err(e) => e.clone() });
    r
}

