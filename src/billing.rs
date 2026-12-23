//! Billing snapshot: everything Microsoft will tell the signed-in admin about what a
//! tenant buys, who is billed for it and how it's paid. Read only.
//! - Microsoft 365 subscriptions and licence use come from Graph.
//! - Azure subscriptions, billing accounts, billing profiles, payment methods, Azure
//!   credits and invoices come from Azure Resource Manager (`management.azure.com`)
//!   with a separate delegated token.
//!
//! How much Azure returns depends on the agreement: payment methods and credits are only
//! available for a Microsoft Customer Agreement, and a client that buys through a partner
//! has no billing account of its own. Anything missing is listed with the reason.

use crate::auth::{self, AuthConfig, Tokens};
use crate::commands::{s, Res};
use crate::graph;
use crate::state::AppState;
use chrono::{DateTime, Duration as CDuration, Utc};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, State};
use tokio::sync::oneshot;

const ARM: &str = "https://management.azure.com";
const BILLING: &str = "api-version=2024-04-01";
/// Renewals and expiries this close are called out.
const SOON_DAYS: i64 = 60;

const MCA: &str = "MicrosoftCustomerAgreement";
const MPA: &str = "MicrosoftPartnerAgreement";

/// An access token for Azure Resource Manager, signing in through the browser on first use.
async fn token(app: &AppHandle, state: &AppState) -> Res<String> {
    let (cfg, hint) = {
        let mut guard = state.session.lock().await;
        let sess = guard.as_mut().ok_or("Not signed in")?;
        // The built-in client is the Azure CLI, which is pre-authorised for Azure.
        let own = sess.cfg.client_id != auth::DEFAULT_CLIENT_ID;
        let cfg = AuthConfig {
            tenant: sess.cfg.tenant.clone(),
            client_id: if own { sess.cfg.client_id.clone() } else { crate::spo::SPO_CLIENT_ID.to_string() },
            scopes: format!("offline_access {ARM}/{}", if own { "user_impersonation" } else { ".default" }),
        };
        if let Some(t) = &sess.arm {
            if t.expires_at > Instant::now() + Duration::from_secs(120) {
                return Ok(t.access_token.clone());
            }
            if let Some(rt) = t.refresh_token.clone() {
                if let Ok(t) = auth::refresh(&state.http, &cfg, &rt).await {
                    let at = t.access_token.clone();
                    sess.arm = Some(t);
                    return Ok(at);
                }
            }
        }
        (cfg, sess.info.user_principal_name.clone())
    };
    if state.quiet {
        return Err("Azure needs you to sign in".into());
    }
    let _ = app.emit("azure-auth", json!({ "pending": true }));
    let (tx, rx) = oneshot::channel();
    if let Some(old) = state.cancel_login.lock().unwrap().replace(tx) {
        let _ = old.send(());
    }
    let result = auth::interactive_login(&state.http, &cfg, &hint, rx).await;
    state.cancel_login.lock().unwrap().take();
    let _ = app.emit("azure-auth", json!({ "pending": false }));
    let t: Tokens = result?;
    let at = t.access_token.clone();
    if let Some(sess) = state.session.lock().await.as_mut() {
        sess.arm = Some(t);
    }
    Ok(at)
}

/// A failed Azure request: the HTTP status (0 if there was no answer) and Azure's message.
#[derive(Debug, Clone)]
struct ArmError(u16, String);

impl ArmError {
    /// Why something is missing, for the report.
    fn reason(&self, needs: &str) -> String {
        match self.0 {
            401 | 403 => format!("Your account isn't allowed to see this. It needs {needs}."),
            429 => "Azure limited the app's requests. Run the report again in a few minutes.".into(),
            _ if self.1.is_empty() => format!("Azure returned error {}.", self.0),
            _ => format!("Azure said: {}", self.1),
        }
    }
}

/// Follow-up links are only followed on Azure's own host, as the token goes with them.
fn is_arm_url(url: &str) -> bool {
    url.starts_with("https://management.azure.com/")
}

async fn arm_get(app: &AppHandle, state: &AppState, url: &str) -> Result<Value, ArmError> {
    let mut attempt = 0u32;
    loop {
        let token = token(app, state).await.map_err(|e| ArmError(0, e))?;
        let resp = state.http.get(url).bearer_auth(token).send().await.map_err(|e| ArmError(0, format!("Could not reach Azure: {e}")))?;
        let status = resp.status().as_u16();
        if matches!(status, 429 | 502 | 503 | 504) && attempt < 3 {
            attempt += 1;
            let asked = resp.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok());
            tokio::time::sleep(Duration::from_secs(asked.unwrap_or(3 * 2u64.pow(attempt)).clamp(1, 60))).await;
            continue;
        }
        let body: Value = serde_json::from_str(&resp.text().await.unwrap_or_default()).unwrap_or(Value::Null);
        if !(200..300).contains(&status) {
            let message = body["error"]["message"].as_str().or(body["message"].as_str()).unwrap_or("");
            return Err(ArmError(status, message.trim().chars().take(300).collect()));
        }
        return Ok(body);
    }
}

/// Rows of a paged Azure list, up to `max`, and whether there were more.
async fn arm_list(app: &AppHandle, state: &AppState, path: &str, max: usize) -> Result<(Vec<Value>, bool), ArmError> {
    let mut out = Vec::new();
    let mut next = Some(format!("{ARM}{path}"));
    // Azure can answer with an empty page and a link to the next one.
    for _ in 0..200 {
        let Some(url) = next.take() else { break };
        let page = arm_get(app, state, &url).await?;
        out.extend(page["value"].as_array().cloned().unwrap_or_default());
        next = page["nextLink"].as_str().filter(|u| is_arm_url(u)).map(String::from);
        if out.len() >= max {
            break;
        }
    }
    Ok((out, next.is_some()))
}

/// The first value that isn't blank.
fn first<const N: usize>(values: [String; N]) -> String {
    values.into_iter().find(|v| !v.is_empty()).unwrap_or_default()
}

fn agreement_name(kind: &str) -> &str {
    match kind {
        MCA => "Microsoft Customer Agreement",
        MPA => "Microsoft Partner Agreement",
        "EnterpriseAgreement" => "Enterprise Agreement",
        "MicrosoftOnlineServicesProgram" => "Microsoft Online Services Program (older pay-as-you-go agreement)",
        "" => "Unknown",
        other => other,
    }
}

fn within_days(date: &str, days: i64, now: DateTime<Utc>) -> bool {
    DateTime::parse_from_rfc3339(date).is_ok_and(|d| {
        let d = d.with_timezone(&Utc);
        d >= now && d <= now + CDuration::days(days)
    })
}

fn is_past(date: &str, now: DateTime<Utc>) -> bool {
    DateTime::parse_from_rfc3339(date).is_ok_and(|d| d.with_timezone(&Utc) < now)
}

/// "P1M" and similar as words.
fn term(t: &str) -> String {
    match t {
        "P1M" => "Monthly".into(),
        "P3M" => "3 months".into(),
        "P6M" => "6 months".into(),
        "P1Y" | "P12M" => "1 year".into(),
        "P3Y" | "P36M" => "3 years".into(),
        other => other.to_string(),
    }
}

/// Products that cost nothing, where unassigned licences don't matter.
fn is_free(part: &str, owned: i64) -> bool {
    let p = part.to_uppercase();
    owned >= 10_000
        || ["FREE", "VIRAL", "ADHOC", "EXPLORATORY"].iter().any(|w| p.contains(w))
        || matches!(p.as_str(), "POWER_BI_STANDARD" | "WINDOWS_STORE" | "STREAM" | "POWERAPPS_DEV")
}

/// Microsoft 365 subscriptions, with how many of the product's licences are assigned.
/// Licences are pooled by product, so use is per product and not per subscription.
fn m365_rows(subs: &[Value], skus: &[Value], billing: &[Value], tenant: &str, partners: &HashMap<String, String>, now: DateTime<Utc>) -> Vec<Value> {
    let by_sku: HashMap<String, &Value> = skus.iter().map(|k| (s(k, "skuId").to_lowercase(), k)).collect();
    let by_billing: HashMap<String, &Value> = billing.iter().map(|b| (s(b, "name").to_lowercase(), b)).collect();
    let mut out: Vec<Value> = subs
        .iter()
        .map(|x| {
            let sku = by_sku.get(&s(x, "skuId").to_lowercase());
            let owned = sku.and_then(|k| k["prepaidUnits"]["enabled"].as_i64()).unwrap_or(0);
            let used = sku.and_then(|k| k["consumedUnits"].as_i64());
            let part = s(x, "skuPartNumber");
            let status = match s(x, "status").as_str() {
                "Enabled" => "Active".to_string(),
                "Warning" => "Expired, in grace period".into(),
                "Suspended" => "Suspended".into(),
                "Deleted" => "Deleted".into(),
                "LockedOut" => "Locked out".into(),
                other => other.to_string(),
            };
            let active = matches!(s(x, "status").as_str(), "Enabled" | "Warning");
            let usage = match (sku, used) {
                _ if !active => "Not active".to_string(),
                (None, _) | (_, None) => "Unknown".into(),
                (Some(k), _) if s(k, "appliesTo") == "Company" => "Applies to the whole organisation".into(),
                (_, Some(_)) if is_free(&part, owned) => "Free product".into(),
                (_, Some(0)) => "Nothing assigned".into(),
                (_, Some(u)) if u < owned => format!("{} spare", owned - u),
                (_, Some(u)) if u > owned => format!("Over by {}", u - owned),
                _ => "All assigned".into(),
            };
            let owner = s(x, "ownerTenantId").to_lowercase();
            let partner = !owner.is_empty() && owner != tenant.to_lowercase();
            // Present only when the billing account lists the same subscription.
            let b = by_billing.get(&s(x, "commerceSubscriptionId").to_lowercase()).map(|b| &b["properties"]);
            let next = s(x, "nextLifecycleDateTime");
            json!({
                "sku": part, "status": status, "active": active, "trial": x["isTrial"] == true,
                "quantity": x["totalLicenses"], "assigned": used, "owned": owned, "usage": usage,
                "created": s(x, "createdDateTime"), "next": next, "soon": active && within_days(&next, SOON_DAYS, now),
                "autoRenew": b.map(|b| s(b, "autoRenew")).unwrap_or_default(),
                "term": b.map(|b| term(&s(b, "termDuration"))).unwrap_or_default(),
                "profile": b.map(|b| s(b, "billingProfileDisplayName")).unwrap_or_default(),
                "billedBy": if partner {
                    format!("Partner: {}", partners.get(&owner).cloned().unwrap_or_else(|| format!("tenant {owner}")))
                } else { "Microsoft (direct)".to_string() },
                "partner": partner, "id": s(x, "commerceSubscriptionId"),
            })
        })
        .collect();
    out.sort_by_key(|r| (r["active"] != true, s(r, "sku"), s(r, "next")));
    out
}

/// What an Azure subscription's quota ID says about how it was bought.
fn azure_offer(quota: &str) -> String {
    let q = quota.to_lowercase();
    let known = [
        ("csp", "Bought through a partner (CSP)"),
        ("freetrial", "Free trial (credit)"),
        ("sponsored", "Azure sponsorship (credit)"),
        ("azureforstudents", "Azure for Students (credit)"),
        ("msdn", "Visual Studio subscription (monthly credit)"),
        ("mpn", "Partner benefit (monthly credit)"),
        ("bizspark", "BizSpark (monthly credit)"),
        ("monetarycommitment", "Prepaid commitment"),
        ("payasyougo", "Pay-as-you-go"),
        ("enterpriseagreement", "Enterprise Agreement"),
        ("aad", "Entra ID only (no Azure resources)"),
    ];
    known.iter().find(|(k, _)| q.starts_with(k)).map(|(_, v)| v.to_string()).unwrap_or_else(|| quota.to_string())
}

/// Whether effective permissions let someone read everything at that scope, so that
/// "no resources" really means none.
fn can_read_all(permissions: &[Value]) -> bool {
    permissions.iter().any(|p| {
        let has = |key: &str| p[key].as_array().into_iter().flatten().filter_map(Value::as_str).any(|a| a == "*" || a.eq_ignore_ascii_case("*/read"));
        has("actions") && !has("notActions")
    })
}

/// What's in an Azure subscription, from its resource list and the caller's permissions.
fn azure_contents(resources: &Result<(Vec<Value>, bool), ArmError>, reads_all: bool) -> (Value, String) {
    match resources {
        Ok((r, more)) if !r.is_empty() => (json!(r.len()), if *more { format!("{}+ resources", r.len()) } else { format!("{} resource{}", r.len(), if r.len() == 1 { "" } else { "s" }) }),
        Ok(_) if reads_all => (json!(0), "Nothing in it".into()),
        Ok(_) => (Value::Null, "Couldn't check: your account can only see part of it".into()),
        Err(e) => (Value::Null, format!("Couldn't check: {}", e.reason("the Reader role on the subscription"))),
    }
}

fn address(a: &Value) -> String {
    ["addressLine1", "addressLine2", "addressLine3", "city", "region", "postalCode", "country"]
        .iter()
        .map(|k| s(a, k).trim().to_string())
        .filter(|v| !v.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

fn contact(a: &Value) -> String {
    let person = format!("{} {}", s(a, "firstName"), s(a, "lastName")).trim().to_string();
    let company = s(a, "companyName");
    if company.is_empty() { person } else { company }
}

fn method_name(family: &str, kind: &str) -> String {
    let card = match kind.to_lowercase().as_str() {
        "mc" | "mastercard" => "Mastercard".to_string(),
        "visa" => "Visa".into(),
        "amex" | "americanexpress" => "American Express".into(),
        "" => String::new(),
        _ => kind.to_string(),
    };
    match family {
        "CreditCard" if card.is_empty() => "Credit or debit card".into(),
        "CreditCard" => format!("{card} card"),
        "CheckWire" => "Cheque or bank transfer".into(),
        "DirectDebit" => "Direct debit".into(),
        "Credits" => "Credits".into(),
        "EWallet" => "Online wallet".into(),
        "TaskOrder" => "Task order".into(),
        "" | "None" | "Other" => card,
        other => other.to_string(),
    }
}

/// Card expiries come as "1/2035"; a card is good until the end of that month.
fn card_expired(expiration: &str, now: DateTime<Utc>) -> bool {
    use chrono::Datelike;
    let mut parts = expiration.split('/').map(|p| p.trim().parse::<i32>().ok());
    match (parts.next().flatten(), parts.next().flatten()) {
        (Some(m), Some(y)) if y > 99 => (y, m) < (now.year(), now.month() as i32),
        (Some(m), Some(y)) => (2000 + y, m) < (now.year(), now.month() as i32),
        _ => false,
    }
}

fn payment_row(link: &Value, account: &str, profile: &str, now: DateTime<Utc>) -> Value {
    let p = &link["properties"];
    let expiration = s(p, "expiration");
    let expired = card_expired(&expiration, now);
    json!({
        "account": account, "profile": profile, "method": method_name(&s(p, "family"), &s(p, "paymentMethodType")),
        "lastFour": s(p, "lastFourDigits"), "expiration": expiration, "holder": s(p, "accountHolderName"),
        "status": if expired { "Expired".to_string() } else if s(p, "status").eq_ignore_ascii_case("active") { "Active".into() } else { s(p, "status") },
        "expired": expired,
    })
}

fn credit_row(lot: &Value, account: &str, profile: &str, now: DateTime<Utc>) -> Value {
    let p = &lot["properties"];
    let expires = s(p, "expirationDate");
    let left = p["closedBalance"]["value"].as_f64().unwrap_or(0.0);
    let status = if is_past(&expires, now) || s(p, "status") == "Expired" {
        "Expired"
    } else if left <= 0.0 {
        "Used up"
    } else if s(p, "status") == "Inactive" {
        "Inactive"
    } else {
        "Active"
    };
    let currency = first([s(&p["closedBalance"], "currency"), s(p, "creditCurrency"), s(p, "billingCurrency")]);
    json!({
        "account": account, "profile": profile,
        "source": match s(p, "source").as_str() {
            "PurchasedCredit" => "Purchased".to_string(),
            "PromotionalCredit" => "Promotional".into(),
            "ConsumptionCommitment" => "Consumption commitment".into(),
            other => other.to_string(),
        },
        "currency": currency, "original": p["originalAmount"]["value"], "left": left,
        "starts": s(p, "startDate"), "expires": expires, "status": status,
        "soon": status == "Active" && within_days(&expires, SOON_DAYS, now),
    })
}

fn invoice_row(inv: &Value, account: &str) -> Value {
    let p = &inv["properties"];
    let amount = ["billedAmount", "totalAmount", "subTotal", "amountDue"].iter().map(|k| &p[*k]).find(|a| a["value"].is_number()).cloned().unwrap_or(Value::Null);
    let mut paid_by: Vec<String> = p["payments"].as_array().into_iter().flatten().map(|x| method_name(&s(x, "paymentMethodFamily"), &s(x, "paymentMethodType"))).filter(|m| !m.is_empty()).collect();
    paid_by.dedup();
    json!({
        "account": account, "profile": s(p, "billingProfileDisplayName"), "number": s(inv, "name"),
        "date": s(p, "invoiceDate"), "from": s(p, "invoicePeriodStartDate"), "to": s(p, "invoicePeriodEndDate"), "due": s(p, "dueDate"),
        "currency": s(&amount, "currency"), "amount": amount["value"], "owing": p["amountDue"]["value"],
        "credit": p["freeAzureCreditApplied"]["value"].as_f64().unwrap_or(0.0) + p["azurePrepaymentApplied"]["value"].as_f64().unwrap_or(0.0),
        "status": if s(p, "status") == "OverDue" { "Overdue".to_string() } else { s(p, "status") },
        "type": match s(p, "documentType").as_str() { "CreditNote" => "Credit note".to_string(), other => other.to_string() },
        "paidBy": paid_by.join(", "),
    })
}

/// Credit left per currency, counting only credit that can still be used.
fn credit_totals(credits: &[Value]) -> Vec<Value> {
    let mut totals: BTreeMap<String, f64> = BTreeMap::new();
    for c in credits.iter().filter(|c| c["status"] == "Active" && c["source"] != "Consumption commitment") {
        *totals.entry(s(c, "currency")).or_default() += c["left"].as_f64().unwrap_or(0.0);
    }
    totals.into_iter().map(|(currency, left)| json!({ "currency": currency, "left": (left * 100.0).round() / 100.0 })).collect()
}

fn gap(area: &str, what: impl Into<String>, reason: impl Into<String>) -> Value {
    json!({ "area": area, "what": what.into(), "reason": reason.into() })
}

/// A resource ID from Azure that's safe to build a billing URL from.
fn billing_id(v: &Value) -> Option<String> {
    Some(s(v, "id")).filter(|id| id.to_lowercase().starts_with("/providers/microsoft.billing/billingaccounts/") && !id.contains(['?', '#']) && !id.contains(".."))
}

#[derive(Default)]
struct Billed {
    accounts: Vec<Value>,
    profiles: Vec<Value>,
    payments: Vec<Value>,
    credits: Vec<Value>,
    invoices: Vec<Value>,
    subscriptions: Vec<Value>,
    gaps: Vec<Value>,
}

/// Everything readable on one billing account.
async fn read_account(app: &AppHandle, st: &AppState, acc: &Value, tenant: &str, out: &mut Billed, now: DateTime<Utc>) {
    const READER: &str = "a reader role on the billing account, or Global Administrator";
    let p = &acc["properties"];
    let name = first([s(p, "displayName"), s(acc, "name")]);
    let kind = s(p, "agreementType");
    let home = s(p, "primaryBillingTenantId");
    let elsewhere = !home.is_empty() && !home.eq_ignore_ascii_case(tenant);
    out.accounts.push(json!({
        "name": name, "id": s(acc, "name"), "agreement": agreement_name(&kind), "status": s(p, "accountStatus"), "type": s(p, "accountType"),
        "soldTo": contact(&p["soldTo"]), "address": address(&p["soldTo"]), "email": first([s(p, "notificationEmailAddress"), s(&p["soldTo"], "email")]),
        "elsewhere": elsewhere, "billingTenant": home,
    }));
    let Some(id) = billing_id(acc) else { return };

    let since = (now - CDuration::days(365)).format("%Y-%m-%d");
    let today = now.format("%Y-%m-%d");
    let subs_path = format!("{id}/billingSubscriptions?{BILLING}{}", if kind == "MicrosoftOnlineServicesProgram" { "&includeTenantSubscriptions=true" } else { "" });
    let invoices_path = format!("{id}/invoices?{BILLING}&periodStartDate={since}&periodEndDate={today}");
    let (subs, invoices) = tokio::join!(arm_list(app, st, &subs_path, 5000), arm_list(app, st, &invoices_path, 2000));
    match subs {
        Ok((rows, more)) => {
            if more {
                out.gaps.push(gap("Subscriptions", &name, format!("Only the first {} subscriptions on this billing account are listed.", rows.len())));
            }
            out.subscriptions.extend(rows.into_iter().map(|mut r| {
                r["account"] = json!(name);
                r
            }));
        }
        Err(e) => out.gaps.push(gap("Subscriptions on the billing account", &name, e.reason(READER))),
    }
    match invoices {
        Ok((rows, more)) => {
            if more {
                out.gaps.push(gap("Invoices", &name, format!("Only the first {} invoices are listed.", rows.len())));
            }
            out.invoices.extend(rows.iter().map(|i| invoice_row(i, &name)));
        }
        Err(e) => out.gaps.push(gap("Invoices", &name, e.reason(READER))),
    }

    if kind != MCA && kind != MPA {
        out.gaps.push(gap("Payment methods and Azure credits", &name, format!("Microsoft doesn't provide these for this agreement type: {}. Check the Azure portal or Microsoft 365 admin center.", agreement_name(&kind))));
        return;
    }
    let profiles = match arm_list(app, st, &format!("{id}/billingProfiles?{BILLING}"), 500).await {
        Ok((rows, _)) => rows,
        Err(e) => {
            out.gaps.push(gap("Billing profiles, payment methods and credits", &name, e.reason(READER)));
            return;
        }
    };
    for prof in &profiles {
        let pp = &prof["properties"];
        let pname = first([s(pp, "displayName"), s(prof, "name")]);
        out.profiles.push(json!({
            "account": name, "name": pname, "billTo": contact(&pp["billTo"]), "address": address(&pp["billTo"]), "email": s(&pp["billTo"], "email"),
            "currency": s(pp, "currency"), "invoiceDay": pp["invoiceDay"], "poNumber": s(pp, "poNumber"),
            "recipients": pp["invoiceRecipients"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(", "),
            "status": match s(pp, "statusReasonCode").as_str() { "PastDue" => "Past due".to_string(), _ => s(pp, "status") },
        }));
        if kind != MCA {
            continue;
        }
        let Some(pid) = billing_id(prof) else { continue };
        let label = format!("{name}: {pname}");
        let (pay_path, lots_path) = (format!("{pid}/paymentMethodLinks?{BILLING}"), format!("{pid}/providers/Microsoft.Consumption/lots?api-version=2024-08-01"));
        let (pay, lots) = tokio::join!(arm_list(app, st, &pay_path, 100), arm_list(app, st, &lots_path, 500));
        match pay {
            Ok((rows, _)) if rows.is_empty() => out.gaps.push(gap("Payment methods", &label, "No payment method is attached to this billing profile. It may be paid by bank transfer.")),
            Ok((rows, _)) => out.payments.extend(rows.iter().map(|r| payment_row(r, &name, &pname, now))),
            Err(e) => out.gaps.push(gap("Payment methods", &label, e.reason(READER))),
        }
        match lots {
            Ok((rows, _)) => out.credits.extend(rows.iter().map(|r| credit_row(r, &name, &pname, now))),
            // Azure answers 404 or 204 for a profile that never had credit.
            Err(ArmError(404, _)) => {}
            Err(e) => out.gaps.push(gap("Azure credits", &label, e.reason(READER))),
        }
    }
    if kind == MPA {
        out.gaps.push(gap("Payment methods and Azure credits", &name, "Microsoft doesn't provide these for partner billing accounts."));
    }
}

/// An item on a billing account that belongs to Azure rather than Microsoft 365.
fn azure_id(b: &Value) -> Option<String> {
    let uri = s(&b["properties"], "resourceUri").to_lowercase();
    uri.strip_prefix("/subscriptions/").map(|r| r.split('/').next().unwrap_or("").to_string()).filter(|x| !x.is_empty())
}

#[tauri::command]
pub async fn billing_snapshot(app: AppHandle, state: State<'_, AppState>) -> Res<Value> {
    let st: &AppState = &state;
    let run = crate::reports::Run::new(&app, "billing");
    let now = Utc::now();
    let tenant = st.session.lock().await.as_ref().map(|x| x.info.tenant_id.clone()).ok_or("Not signed in")?;
    let mut out = Billed::default();

    run.progress("Reading Microsoft 365 subscriptions…");
    let (subs, skus) = tokio::join!(graph::get_all(st, "/directory/subscriptions", false, 5000), graph::get_all(st, "/subscribedSkus", false, 5000));
    let subs = subs.unwrap_or_else(|e| {
        out.gaps.push(gap("Microsoft 365 subscriptions", "This tenant", e));
        vec![]
    });
    let skus = skus.unwrap_or_else(|e| {
        out.gaps.push(gap("Licence use", "This tenant", e));
        vec![]
    });
    let mut partners = HashMap::new();
    for x in &subs {
        let owner = s(x, "ownerTenantId").to_lowercase();
        let is_guid = owner.len() == 36 && owner.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
        if is_guid && !owner.eq_ignore_ascii_case(&tenant) && !partners.contains_key(&owner) {
            // Only a nicer name than the tenant ID, so failing is fine.
            let found = graph::get(st, &format!("/tenantRelationships/findTenantInformationByTenantId(tenantId='{owner}')")).await.ok();
            let name = found.map(|v| s(&v, "displayName")).filter(|n| !n.is_empty()).unwrap_or_else(|| format!("tenant {owner}"));
            partners.insert(owner, name);
        }
    }
    run.check()?;

    run.progress("Signing in to Azure…");
    let mut azure = vec![];
    match token(&app, st).await {
        Err(e) => {
            run.check()?;
            out.gaps.push(gap("Azure and billing accounts", "This tenant", format!("Signing in to Azure didn't work, so only Microsoft 365 subscriptions are listed. {e}")));
        }
        Ok(_) => {
            run.progress("Reading billing accounts…");
            match arm_list(&app, st, &format!("/providers/Microsoft.Billing/billingAccounts?{BILLING}"), 200).await {
                Ok((accounts, _)) => {
                    if accounts.is_empty() {
                        let why = if partners.is_empty() {
                            "Your account can't see a billing account. For a client that buys direct, sign in as a Global Administrator or Billing Administrator."
                        } else {
                            "Your account can't see a billing account. This tenant buys through a partner, who gets the bill from Microsoft."
                        };
                        out.gaps.push(gap("Billing accounts, invoices, payment methods and credits", "This tenant", why));
                    }
                    for (i, acc) in accounts.iter().enumerate() {
                        run.check()?;
                        run.progress(format!("Reading billing account {} of {}: subscriptions, invoices, payment methods and credits", i + 1, accounts.len()));
                        read_account(&app, st, acc, &tenant, &mut out, now).await;
                    }
                }
                Err(e) => out.gaps.push(gap("Billing accounts, invoices, payment methods and credits", "This tenant", e.reason("Global Administrator or Billing Administrator"))),
            }
            run.check()?;
            run.progress("Reading Azure subscriptions…");
            let list = arm_list(&app, st, "/subscriptions?api-version=2022-12-01", 2000).await.map(|x| x.0).unwrap_or_else(|e| {
                out.gaps.push(gap("Azure subscriptions", "This tenant", e.reason("a role on the Azure subscriptions")));
                vec![]
            });
            for (i, x) in list.iter().enumerate() {
                run.check()?;
                let id = s(x, "subscriptionId");
                run.progress(format!("Checking what's in Azure subscription {} of {}", i + 1, list.len()));
                let (property_url, resources_path) = (
                    format!("{ARM}/subscriptions/{id}/providers/Microsoft.Billing/billingProperty/default?{BILLING}"),
                    format!("/subscriptions/{id}/resources?$top=1000&api-version=2021-04-01"),
                );
                let (property, resources) = tokio::join!(arm_get(&app, st, &property_url), arm_list(&app, st, &resources_path, 1000));
                // An empty list also means "none you can see", so check before saying it's empty.
                let reads_all = matches!(&resources, Ok((r, _)) if r.is_empty())
                    && arm_list(&app, st, &format!("/subscriptions/{id}/providers/Microsoft.Authorization/permissions?api-version=2022-04-01"), 100)
                        .await
                        .is_ok_and(|(p, _)| can_read_all(&p));
                let (count, contents) = azure_contents(&resources, reads_all);
                let b = property.map(|v| v["properties"].clone()).unwrap_or(Value::Null);
                let billed = out.subscriptions.iter().find(|r| azure_id(r).as_deref() == Some(&id.to_lowercase()));
                let bp = billed.map(|r| r["properties"].clone()).unwrap_or(Value::Null);
                let policies = &x["subscriptionPolicies"];
                let quota = s(policies, "quotaId");
                azure.push(json!({
                    "name": s(x, "displayName"), "id": id, "status": match s(x, "state").as_str() { "Enabled" => "Active".to_string(), "PastDue" => "Past due".into(), o => o.to_string() },
                    "active": s(x, "state") != "Deleted" && s(x, "state") != "Disabled",
                    "offer": first([s(&b, "skuDescription"), azure_offer(&quota)]),
                    "partner": quota.to_lowercase().starts_with("csp") || s(&b, "billingAccountAgreementType") == MPA,
                    "spendingLimit": s(policies, "spendingLimit"), "resources": count, "contents": contents,
                    "account": first([s(&b, "billingAccountDisplayName"), billed.map(|r| s(r, "account")).unwrap_or_default()]),
                    "profile": first([s(&b, "billingProfileDisplayName"), s(&bp, "billingProfileDisplayName")]),
                    "agreement": match s(&b, "billingAccountAgreementType").as_str() { "" => "", k => agreement_name(k) },
                    "currency": s(&bp["lastMonthCharges"], "currency"), "lastMonth": bp["lastMonthCharges"]["value"], "monthToDate": bp["monthToDateCharges"]["value"],
                }));
            }
            // Billed Azure subscriptions the account has no role on.
            for r in &out.subscriptions {
                let Some(id) = azure_id(r) else { continue };
                if azure.iter().any(|a| s(a, "id").eq_ignore_ascii_case(&id)) {
                    continue;
                }
                let bp = &r["properties"];
                azure.push(json!({
                    "name": s(bp, "displayName"), "id": id, "status": s(bp, "status"), "active": matches!(s(bp, "status").as_str(), "Active" | "Warned" | "Expiring" | "AutoRenew"), "offer": s(bp, "skuDescription"), "partner": false,
                    "spendingLimit": "", "resources": null, "contents": "Couldn't check: your account has no role on this subscription",
                    "account": s(r, "account"), "profile": s(bp, "billingProfileDisplayName"), "agreement": "",
                    "currency": s(&bp["lastMonthCharges"], "currency"), "lastMonth": bp["lastMonthCharges"]["value"], "monthToDate": bp["monthToDateCharges"]["value"],
                }));
            }
        }
    }
    if azure.is_empty() && !out.gaps.iter().any(|g| s(g, "area").starts_with("Azure")) {
        out.gaps.push(gap("Azure subscriptions", "This tenant", "Your account can't see any. Azure only lists subscriptions you have a role on, so there may be none, or some you can't see."));
    }
    run.check()?;
    azure.sort_by_key(|a| (a["active"] != true, s(a, "name").to_lowercase()));

    let m365 = m365_rows(&subs, &skus, &out.subscriptions, &tenant, &partners, now);
    let billed: Vec<Value> = out
        .subscriptions
        .iter()
        .map(|r| {
            let p = &r["properties"];
            json!({
                "account": s(r, "account"), "profile": s(p, "billingProfileDisplayName"), "customer": s(p, "customerDisplayName"),
                "name": s(p, "displayName"), "product": first([s(p, "skuDescription"), s(p, "productType")]),
                "category": s(p, "productCategory"), "status": s(p, "status"), "quantity": p["quantity"], "term": term(&s(p, "termDuration")),
                "frequency": term(&s(p, "billingFrequency")), "autoRenew": s(p, "autoRenew"), "purchased": s(p, "purchaseDate"),
                "starts": s(p, "termStartDate"), "ends": s(p, "termEndDate"), "soon": within_days(&s(p, "termEndDate"), SOON_DAYS, now), "id": s(r, "name"),
            })
        })
        .collect();
    out.invoices.sort_by_key(|i| std::cmp::Reverse(s(i, "date")));

    let mut notes = vec![];
    if m365.iter().any(|r| r["partner"] == true) || azure.iter().any(|a| a["partner"] == true) {
        notes.push("Some subscriptions are bought through a partner. The partner sets the price and sends the invoices for those, so Microsoft's invoices and payment methods don't cover them.".to_string());
    }
    if out.accounts.iter().any(|a| a["elsewhere"] == true) {
        notes.push("At least one billing account was set up in another organisation's tenant. Check it belongs in this report before sharing it.".into());
    }
    if azure.iter().any(|a| s(a, "offer").contains("sponsorship")) {
        notes.push("Azure sponsorship credit isn't in Microsoft's billing data. Check the balance at microsoftazuresponsorships.com.".into());
    }
    if !out.credits.is_empty() {
        notes.push("Azure credit balances are as of the last closed invoice, so they don't include this month's use.".into());
    }
    if m365.iter().any(|r| s(r, "usage") == "Nothing assigned" || s(r, "usage").ends_with("spare")) {
        notes.push("Licences are pooled by product, so when a product has several subscriptions, assigned and spare licences are counted across all of them.".into());
    }
    Ok(json!({
        "m365": m365, "azure": azure, "accounts": out.accounts, "profiles": out.profiles, "payments": out.payments, "creditTotals": credit_totals(&out.credits),
        "credits": out.credits, "invoices": out.invoices, "billed": billed, "gaps": out.gaps, "notes": notes, "soonDays": SOON_DAYS,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> DateTime<Utc> {
        DateTime::parse_from_rfc3339("2026-12-24T00:00:00Z").unwrap().with_timezone(&Utc)
    }

    #[test]
    fn m365_subscriptions_show_unused_licences_and_partner() {
        let sub = |sku: &str, part: &str, status: &str, owner: &str| json!({ "skuId": sku, "skuPartNumber": part, "status": status, "ownerTenantId": owner, "totalLicenses": 10, "commerceSubscriptionId": format!("C-{sku}"), "nextLifecycleDateTime": "2027-01-10T00:00:00Z" });
        let sku = |id: &str, used: i64, owned: i64, to: &str| json!({ "skuId": id, "consumedUnits": used, "prepaidUnits": { "enabled": owned }, "appliesTo": to });
        let subs = [sub("a", "SPB", "Enabled", ""), sub("b", "VISIOCLIENT", "Enabled", "partner"), sub("c", "FLOW_FREE", "Enabled", ""), sub("d", "ORG", "Enabled", "TENANT"), sub("e", "SPE_E3", "Suspended", ""), sub("f", "SPE_E5", "Enabled", "")];
        let skus = [sku("A", 7, 10, "User"), sku("b", 0, 10, "User"), sku("c", 0, 10000, "User"), sku("d", 0, 1, "Company"), sku("e", 0, 0, "User"), sku("f", 12, 10, "User")];
        let billing = [json!({ "name": "c-a", "properties": { "autoRenew": "On", "termDuration": "P1Y" } })];
        let rows = m365_rows(&subs, &skus, &billing, "tenant", &HashMap::from([("partner".to_string(), "Fabrikam IT".to_string())]), now());
        let get = |p: &str| rows.iter().find(|r| r["sku"] == p).unwrap();
        assert_eq!(get("SPB")["usage"], "3 spare");
        assert_eq!((get("SPB")["autoRenew"].as_str(), get("SPB")["term"].as_str(), get("SPB")["soon"].as_bool()), (Some("On"), Some("1 year"), Some(true)));
        assert_eq!((get("VISIOCLIENT")["usage"].as_str(), get("VISIOCLIENT")["billedBy"].as_str()), (Some("Nothing assigned"), Some("Partner: Fabrikam IT")));
        assert_eq!(get("FLOW_FREE")["usage"], "Free product");
        assert_eq!((get("ORG")["usage"].as_str(), get("ORG")["partner"].as_bool()), (Some("Applies to the whole organisation"), Some(false)));
        assert_eq!((get("SPE_E3")["usage"].as_str(), get("SPE_E3")["soon"].as_bool()), (Some("Not active"), Some(false)));
        assert_eq!(get("SPE_E5")["usage"], "Over by 2");
        assert_eq!(rows.last().unwrap()["sku"], "SPE_E3");
    }

    #[test]
    fn azure_is_only_called_empty_when_everything_can_be_read() {
        let none = Ok((vec![], false));
        assert_eq!(azure_contents(&none, true), (json!(0), "Nothing in it".into()));
        assert!(azure_contents(&none, false).1.starts_with("Couldn't check"));
        assert!(azure_contents(&Err(ArmError(403, String::new())), false).1.contains("Reader role"));
        assert_eq!(azure_contents(&Ok((vec![json!({})], false)), false).1, "1 resource");
        assert_eq!(azure_contents(&Ok((vec![json!({}); 1000], true)), false).1, "1000+ resources");
        assert!(can_read_all(&[json!({ "actions": ["*/read"], "notActions": [] })]));
        assert!(can_read_all(&[json!({ "actions": ["*"], "notActions": ["Microsoft.Authorization/*/Write"] })]));
        assert!(!can_read_all(&[json!({ "actions": ["Microsoft.Billing/*/read"], "notActions": [] })]));
        assert_eq!(azure_offer("CSP_2015-05-01"), "Bought through a partner (CSP)");
        assert_eq!(azure_offer("Something_2030"), "Something_2030");
    }

    #[test]
    fn payment_methods_credits_and_invoices() {
        let card = json!({ "properties": { "family": "CreditCard", "paymentMethodType": "mc", "lastFourDigits": "1270", "expiration": "11/2026", "accountHolderName": "Jo", "status": "active" } });
        let r = payment_row(&card, "Contoso", "Main", now());
        assert_eq!((r["method"].as_str(), r["status"].as_str()), (Some("Mastercard card"), Some("Expired")));
        assert!(!card_expired("12/2026", now()) && !card_expired("1/27", now()) && !card_expired("", now()));

        let lot = |left: f64, expires: &str, source: &str| json!({ "properties": { "source": source, "closedBalance": { "currency": "AUD", "value": left }, "originalAmount": { "currency": "AUD", "value": 500 }, "expirationDate": expires } });
        let credits: Vec<Value> = [lot(100.25, "2027-01-31T00:00:00Z", "PromotionalCredit"), lot(50.0, "2027-12-31T00:00:00Z", "PurchasedCredit"), lot(80.0, "2026-01-01T00:00:00Z", "PromotionalCredit"), lot(0.0, "2027-12-31T00:00:00Z", "PurchasedCredit"), lot(9000.0, "2027-12-31T00:00:00Z", "ConsumptionCommitment")]
            .iter()
            .map(|l| credit_row(l, "Contoso", "Main", now()))
            .collect();
        assert_eq!(credits.iter().map(|c| c["status"].as_str().unwrap()).collect::<Vec<_>>(), ["Active", "Active", "Expired", "Used up", "Active"]);
        assert_eq!((credits[0]["soon"].as_bool(), credits[1]["soon"].as_bool()), (Some(true), Some(false)));
        assert_eq!(credit_totals(&credits), [json!({ "currency": "AUD", "left": 150.25 })]);

        // Older agreements use totalAmount, and show how an invoice was paid.
        let inv = invoice_row(&json!({ "name": "E1", "properties": { "status": "OverDue", "totalAmount": { "currency": "AUD", "value": 12.5 }, "payments": [{ "paymentMethodFamily": "CreditCard", "paymentMethodType": "visa" }] } }), "Contoso");
        assert_eq!((inv["amount"].as_f64(), inv["status"].as_str(), inv["paidBy"].as_str()), (Some(12.5), Some("Overdue"), Some("Visa card")));
    }

    #[test]
    fn tokens_only_go_to_azure() {
        assert!(is_arm_url("https://management.azure.com/subscriptions?x=1"));
        assert!(!is_arm_url("https://management.azure.com.evil.example/"));
        assert!(billing_id(&json!({ "id": "/providers/Microsoft.Billing/billingAccounts/a:b_2019-05-31" })).is_some());
        assert!(billing_id(&json!({ "id": "/subscriptions/x" })).is_none());
    }
}
