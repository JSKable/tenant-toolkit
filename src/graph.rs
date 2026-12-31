//! Thin Microsoft Graph client: token refresh, throttling retries, paging and
//! JSON batching ($batch, 20 requests per call).

use crate::auth;
use crate::state::AppState;
use reqwest::Method;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub const GRAPH: &str = "https://graph.microsoft.com/v1.0";

#[cfg(not(test))]
fn base() -> String {
    GRAPH.into()
}

// Tests can point this at a server of their own.
#[cfg(test)]
thread_local!(pub static TEST_BASE: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) });
#[cfg(test)]
fn base() -> String {
    TEST_BASE.with(|b| b.borrow().clone())
}

pub async fn access_token(state: &AppState) -> Result<String, String> {
    let mut guard = state.session.lock().await;
    let s = guard.as_mut().ok_or("Not signed in")?;
    if s.tokens.expires_at <= Instant::now() + Duration::from_secs(120) {
        let rt = s
            .tokens
            .refresh_token
            .clone()
            .ok_or("Your session expired. Please sign in again.")?;
        s.tokens = auth::refresh(&state.http, &s.cfg, &rt).await?;
        // Refresh tokens rotate; keep the stored copy current.
        if s.remember {
            if let Some(new_rt) = &s.tokens.refresh_token {
                let _ = crate::vault::save(&crate::vault::graph_key(&s.info.profile_id), new_rt);
            }
        }
    }
    Ok(s.tokens.access_token.clone())
}

pub fn error_message(body: &Value) -> String {
    let msg = body["error"]["message"].as_str().unwrap_or("");
    let code = body["error"]["code"].as_str().unwrap_or("");
    match (msg.is_empty(), code.is_empty()) {
        (false, _) => msg.to_string(),
        (true, false) => code.to_string(),
        _ => "Unknown error".to_string(),
    }
}

fn retry_after(headers: &reqwest::header::HeaderMap) -> Option<u64> {
    headers.get("Retry-After")?.to_str().ok()?.trim().parse().ok()
}

/// The longest one call waits in total for throttling to clear.
const MAX_WAIT: u64 = 150;
const THROTTLED: &str = "Microsoft Graph is throttling requests";
const BUSY: &str = "Microsoft Graph is too busy to answer";
const LONG_WAIT: &str = "Microsoft asks to wait about";

/// How long to wait before trying again, or None if Microsoft asks for longer than is left.
/// Asking again before the time it gives only extends the throttling.
fn throttle_wait(retry_after: Option<u64>, attempt: u32, waited: u64) -> Option<u64> {
    let wait = retry_after.unwrap_or(0).max(2u64.pow(attempt));
    (waited + wait <= MAX_WAIT).then_some(wait)
}

/// `status`: 429 is throttling; 503 and 504 mean the service behind Graph is busy or too slow.
fn throttled_message(retry_after: Option<u64>, status: u16) -> String {
    if status != 429 {
        return format!("{BUSY} (error {status}). Wait a few minutes and try again.");
    }
    match retry_after.filter(|s| *s > 60) {
        Some(s) => format!("{THROTTLED}. {LONG_WAIT} {} minutes before trying again.", s.div_ceil(60)),
        None => format!("{THROTTLED}. Wait a few minutes and try again."),
    }
}

pub fn is_throttled(error: &str) -> bool {
    error.contains(THROTTLED) || error.contains(BUSY)
}

/// Whether Microsoft named a wait too long to sit through.
pub fn is_long_wait(error: &str) -> bool {
    error.contains(LONG_WAIT)
}

pub async fn request(state: &AppState, method: Method, path: &str, body: Option<&Value>, eventual: bool) -> Result<Value, String> {
    request_with(state, method, path, body, eventual, &[]).await
}

/// BitLocker and LAPS APIs refuse requests that don't name the calling client.
pub const CLIENT_HEADERS: [(&str, &str); 2] = [("ocp-client-name", "Tenant Toolkit"), ("ocp-client-version", env!("CARGO_PKG_VERSION"))];

pub async fn request_with(
    state: &AppState,
    method: Method,
    path: &str,
    body: Option<&Value>,
    eventual: bool,
    headers: &[(&str, &str)],
) -> Result<Value, String> {
    let text = request_raw(state, method, path, body, eventual, headers).await?;
    Ok(if text.trim().is_empty() { Value::Null } else { serde_json::from_str(&text).unwrap_or(Value::Null) })
}

/// The body of a successful answer exactly as Graph sent it.
pub async fn request_raw(
    state: &AppState,
    method: Method,
    path: &str,
    body: Option<&Value>,
    eventual: bool,
    headers: &[(&str, &str)],
) -> Result<String, String> {
    let url = if path.starts_with("https://") { path.to_string() } else { format!("{}{path}", base()) };
    let (mut waited, mut asked, mut last_status) = (0, None, 429);
    for attempt in 0..5u32 {
        let token = access_token(state).await?;
        let mut rb = state.http.request(method.clone(), &url).bearer_auth(&token);
        if eventual {
            rb = rb.header("ConsistencyLevel", "eventual");
        }
        for (k, v) in headers {
            rb = rb.header(*k, *v);
        }
        if let Some(b) = body {
            rb = rb.json(b);
        }
        let resp = rb.send().await.map_err(|e| format!("Network error: {e}"))?;
        let status = resp.status().as_u16();
        if matches!(status, 429 | 503 | 504) {
            asked = retry_after(resp.headers());
            last_status = status;
            let Some(wait) = throttle_wait(asked, attempt, waited).filter(|_| attempt < 4) else { break };
            waited += wait;
            tokio::time::sleep(Duration::from_secs(wait)).await;
            continue;
        }
        let text = resp.text().await.map_err(|e| e.to_string())?;
        if (200..300).contains(&status) {
            return Ok(text);
        }
        return Err(error_message(&serde_json::from_str(&text).unwrap_or(Value::Null)));
    }
    Err(throttled_message(asked, last_status))
}

pub async fn get(state: &AppState, path: &str) -> Result<Value, String> {
    request(state, Method::GET, path, None, false).await
}

pub async fn get_eventual(state: &AppState, path: &str) -> Result<Value, String> {
    request(state, Method::GET, path, None, true).await
}

pub async fn post(state: &AppState, path: &str, body: &Value) -> Result<Value, String> {
    request(state, Method::POST, path, Some(body), false).await
}

pub async fn delete(state: &AppState, path: &str) -> Result<Value, String> {
    request(state, Method::DELETE, path, None, false).await
}

pub async fn patch(state: &AppState, path: &str, body: &Value) -> Result<Value, String> {
    request(state, Method::PATCH, path, Some(body), false).await
}

/// Follows @odata.nextLink until all pages (or `max_items`) are collected.
pub async fn get_all(state: &AppState, path: &str, eventual: bool, max_items: usize) -> Result<Vec<Value>, String> {
    let mut out = Vec::new();
    let mut next = Some(path.to_string());
    while let Some(p) = next.take() {
        let page = request(state, Method::GET, &p, None, eventual).await?;
        if let Some(items) = page["value"].as_array() {
            out.extend(items.iter().cloned());
        }
        if out.len() >= max_items {
            out.truncate(max_items);
            break;
        }
        next = page["@odata.nextLink"].as_str().map(|s| s.to_string());
    }
    Ok(out)
}

#[derive(Clone)]
pub struct BatchItem {
    pub method: &'static str,
    pub url: String,
    pub body: Option<Value>,
}

impl BatchItem {
    pub fn get(url: impl Into<String>) -> Self {
        Self { method: "GET", url: url.into(), body: None }
    }
    pub fn post(url: impl Into<String>, body: Value) -> Self {
        Self { method: "POST", url: url.into(), body: Some(body) }
    }
    pub fn put(url: impl Into<String>, body: Value) -> Self {
        Self { method: "PUT", url: url.into(), body: Some(body) }
    }
    pub fn delete(url: impl Into<String>) -> Self {
        Self { method: "DELETE", url: url.into(), body: None }
    }
    pub fn patch(url: impl Into<String>, body: Value) -> Self {
        Self { method: "PATCH", url: url.into(), body: Some(body) }
    }
}

#[derive(Clone, Debug)]
pub struct BatchResult {
    pub status: u16,
    pub body: Value,
}

impl BatchResult {
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }
    pub fn error(&self) -> String {
        if self.status == 0 {
            return self.body.as_str().unwrap_or("Request failed").to_string();
        }
        error_message(&self.body)
    }
}

/// Runs requests through Graph JSON batching. Results are returned in input order.
/// Individually throttled requests are retried. `progress` is called with the
/// number of completed requests after each chunk.
pub async fn batch<F: Fn(usize)>(state: &AppState, items: Vec<BatchItem>, progress: F) -> Vec<BatchResult> {
    batch_sized(state, items, 20, progress).await
}

/// `batch` with fewer requests at once (20 is Graph's maximum), for services that throttle bursts.
pub async fn batch_sized<F: Fn(usize)>(state: &AppState, items: Vec<BatchItem>, size: usize, progress: F) -> Vec<BatchResult> {
    let mut results: Vec<Option<BatchResult>> = vec![None; items.len()];

    for chunk_start in (0..items.len()).step_by(size) {
        let chunk_end = (chunk_start + size).min(items.len());
        let mut pending: Vec<usize> = (chunk_start..chunk_end).collect();

        let mut waited = 0u64;
        for round in 0..5u32 {
            if pending.is_empty() {
                break;
            }
            let requests: Vec<Value> = pending
                .iter()
                .map(|&i| {
                    let it = &items[i];
                    let mut r = json!({ "id": i.to_string(), "method": it.method, "url": it.url });
                    if let Some(b) = &it.body {
                        r["body"] = b.clone();
                        r["headers"] = json!({ "Content-Type": "application/json" });
                    }
                    r
                })
                .collect();

            let resp = post(state, "/$batch", &json!({ "requests": requests })).await;
            let resp = match resp {
                Ok(v) => v,
                Err(e) => {
                    for &i in &pending {
                        results[i] = Some(BatchResult { status: 0, body: Value::String(e.clone()) });
                    }
                    pending.clear();
                    break;
                }
            };

            let mut by_id: HashMap<usize, (u16, Value, u64)> = HashMap::new();
            if let Some(arr) = resp["responses"].as_array() {
                for r in arr {
                    let id: usize = r["id"].as_str().and_then(|s| s.parse().ok()).unwrap_or(usize::MAX);
                    let status = r["status"].as_u64().unwrap_or(0) as u16;
                    let ra = r["headers"]["Retry-After"]
                        .as_str()
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(0);
                    by_id.insert(id, (status, r["body"].clone(), ra));
                }
            }

            let mut retry = Vec::new();
            let mut wait = 0u64;
            for &i in &pending {
                match by_id.remove(&i) {
                    Some((status, _, ra)) if matches!(status, 429 | 503 | 504) && round < 4 => {
                        wait = wait.max(ra.max(2u64.pow(round + 1)));
                        retry.push(i);
                    }
                    Some((status, body, _)) => results[i] = Some(BatchResult { status, body }),
                    None => results[i] = Some(BatchResult { status: 0, body: Value::String("No response for request".into()) }),
                }
            }
            pending = retry;
            if !pending.is_empty() {
                if waited + wait > MAX_WAIT {
                    break;
                }
                waited += wait;
                tokio::time::sleep(Duration::from_secs(wait)).await;
            }
        }
        for &i in &pending {
            results[i] = Some(BatchResult { status: 429, body: json!({"error": {"message": throttled_message(None, 429)}}) });
        }
        progress(chunk_end);
    }
    results
        .into_iter()
        .map(|r| r.unwrap_or(BatchResult { status: 0, body: Value::String("Not executed".into()) }))
        .collect()
}

/// Encodes a path segment (UPN, object id).
pub fn seg(v: &str) -> String {
    urlencoding::encode(v).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_as_long_as_graph_asks() {
        assert_eq!(throttle_wait(Some(75), 0, 0), Some(75));
        assert_eq!(throttle_wait(None, 3, 10), Some(8));
        assert_eq!(throttle_wait(Some(100), 1, 75), None);
        assert_eq!(throttle_wait(Some(600), 0, 0), None);
        let long = throttled_message(Some(600), 429);
        assert!(long.contains("about 10 minutes") && is_long_wait(&long));
        let short = throttled_message(None, 429);
        assert!(is_throttled(&short) && !is_long_wait(&short));
        assert!(is_throttled(&throttled_message(None, 503)) && !throttled_message(None, 503).contains("throttling"));
    }
}
