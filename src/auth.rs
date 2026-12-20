//! Interactive Microsoft identity platform sign-in using the authorization code
//! flow with PKCE and a loopback (http://localhost:<port>) redirect.
//! Works on Windows and Linux: the system browser handles the actual sign-in,
//! including MFA, passkeys and Conditional Access.

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use rand::RngCore;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;

/// Microsoft Graph Command Line Tools: a Microsoft first-party public client that
/// is available in every tenant and allows http://localhost redirects.
/// Organisations can swap in their own app registration in the login screen.
pub const DEFAULT_CLIENT_ID: &str = "14d82eec-204b-4c2f-b7e8-296a70dab67e";

pub const GRAPH_SCOPES: &str = "offline_access openid profile \
https://graph.microsoft.com/User.ReadWrite.All \
https://graph.microsoft.com/User-PasswordProfile.ReadWrite.All \
https://graph.microsoft.com/GroupMember.ReadWrite.All \
https://graph.microsoft.com/User.Invite.All \
https://graph.microsoft.com/Directory.Read.All \
https://graph.microsoft.com/AuditLog.Read.All \
https://graph.microsoft.com/UserAuthenticationMethod.ReadWrite.All \
https://graph.microsoft.com/Policy.ReadWrite.AuthenticationMethod \
https://graph.microsoft.com/IdentityRiskyUser.ReadWrite.All \
https://graph.microsoft.com/DeviceManagementManagedDevices.ReadWrite.All \
https://graph.microsoft.com/DeviceManagementManagedDevices.PrivilegedOperations.All \
https://graph.microsoft.com/DeviceManagementConfiguration.Read.All \
https://graph.microsoft.com/BitLockerKey.Read.All \
https://graph.microsoft.com/DeviceLocalCredential.Read.All \
https://graph.microsoft.com/Group.ReadWrite.All \
https://graph.microsoft.com/AppRoleAssignment.ReadWrite.All \
https://graph.microsoft.com/Application.Read.All \
https://graph.microsoft.com/DeviceManagementApps.Read.All \
https://graph.microsoft.com/DeviceManagementServiceConfig.ReadWrite.All \
https://graph.microsoft.com/ServiceHealth.Read.All \
https://graph.microsoft.com/ServiceMessage.Read.All \
https://graph.microsoft.com/SecurityEvents.Read.All";

/// Microsoft Exchange REST API Based PowerShell (the public client used by the
/// ExchangeOnlineManagement v3 module). Used for mailbox actions Graph can't do.
pub const EXO_CLIENT_ID: &str = "fb78d390-0c51-40cd-8e17-fdbfab77341b";
pub const EXO_SCOPES: &str = "offline_access https://outlook.office365.com/.default";

const LOGIN_TIMEOUT: Duration = Duration::from_secs(300);

#[derive(Clone, Debug)]
pub struct AuthConfig {
    pub tenant: String,
    pub client_id: String,
    pub scopes: String,
}

#[derive(Clone)]
pub struct Tokens {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at: Instant,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: Option<String>,
    refresh_token: Option<String>,
    expires_in: Option<u64>,
    error: Option<String>,
    error_description: Option<String>,
}

fn random_b64(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    rand::thread_rng().fill_bytes(&mut buf);
    URL_SAFE_NO_PAD.encode(buf)
}

fn authority(cfg: &AuthConfig) -> String {
    format!("https://login.microsoftonline.com/{}/oauth2/v2.0", urlencoding::encode(&cfg.tenant))
}

fn form_body(pairs: &[(&str, &str)]) -> String {
    let mut s = url::form_urlencoded::Serializer::new(String::new());
    for (k, v) in pairs {
        s.append_pair(k, v);
    }
    s.finish()
}

async fn post_token(http: &reqwest::Client, cfg: &AuthConfig, pairs: &[(&str, &str)]) -> Result<Tokens, String> {
    let resp = http
        .post(format!("{}/token", authority(cfg)))
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(form_body(pairs))
        .send()
        .await
        .map_err(|e| format!("Could not reach Microsoft sign-in: {e}"))?;
    let body: TokenResponse = resp
        .json()
        .await
        .map_err(|e| format!("Unexpected token response: {e}"))?;
    if let Some(err) = body.error {
        let desc = body.error_description.unwrap_or_default();
        let first_line = desc.lines().next().unwrap_or("").to_string();
        return Err(format!("{err}: {first_line}"));
    }
    let access_token = body.access_token.ok_or("No access token returned")?;
    Ok(Tokens {
        access_token,
        refresh_token: body.refresh_token,
        expires_at: Instant::now() + Duration::from_secs(body.expires_in.unwrap_or(3600)),
    })
}

pub async fn refresh(http: &reqwest::Client, cfg: &AuthConfig, refresh_token: &str) -> Result<Tokens, String> {
    let mut t = post_token(
        http,
        cfg,
        &[
            ("client_id", &cfg.client_id),
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
            ("scope", cfg.scopes.as_str()),
        ],
    )
    .await?;
    if t.refresh_token.is_none() {
        t.refresh_token = Some(refresh_token.to_string());
    }
    Ok(t)
}

struct Callback {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
}

/// Reads a single HTTP request from the browser and returns the query parameters
/// if it is the OAuth redirect. Returns None for unrelated requests (favicon etc).
async fn read_callback(stream: &mut TcpStream) -> Option<Callback> {
    let mut buf = Vec::with_capacity(4096);
    let mut chunk = [0u8; 2048];
    loop {
        let n = tokio::time::timeout(Duration::from_secs(10), stream.read(&mut chunk)).await.ok()?.ok()?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
        if buf.windows(2).any(|w| w == b"\r\n") || buf.len() > 16_384 {
            break;
        }
    }
    let text = String::from_utf8_lossy(&buf);
    let line = text.lines().next()?;
    let mut parts = line.split_whitespace();
    if parts.next()? != "GET" {
        return None;
    }
    let target = parts.next()?;
    let url = url::Url::parse(&format!("http://localhost{target}")).ok()?;
    if url.path() != "/" {
        return None;
    }
    let mut cb = Callback { code: None, state: None, error: None };
    for (k, v) in url.query_pairs() {
        match k.as_ref() {
            "code" => cb.code = Some(v.into_owned()),
            "state" => cb.state = Some(v.into_owned()),
            "error_description" => cb.error = Some(v.lines().next().unwrap_or("").to_string()),
            "error" if cb.error.is_none() => cb.error = Some(v.into_owned()),
            _ => {}
        }
    }
    if cb.code.is_none() && cb.error.is_none() {
        return None;
    }
    Some(cb)
}

async fn respond(stream: &mut TcpStream, ok: bool, detail: &str) {
    let (title, msg, color) = if ok {
        ("Signed in", "You're signed in. You can close this tab and return to Tenant Toolkit.", "#22d3ee")
    } else {
        ("Sign-in failed", detail, "#f87171")
    };
    let safe = msg.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let html = format!(
        "<!doctype html><html><head><meta charset=utf-8><title>{title}</title>\
<style>body{{margin:0;height:100vh;display:grid;place-items:center;background:#0b0d14;color:#e6e8f0;\
font-family:'Segoe UI Variable','Segoe UI',system-ui,sans-serif}}.c{{padding:40px 48px;border-radius:20px;\
background:#141826;border:1px solid #262b3d;text-align:center;max-width:460px}}h1{{margin:0 0 8px;font-size:22px;color:{color}}}\
p{{margin:0;color:#9aa3b8;line-height:1.5}}</style></head><body><div class=c><h1>{title}</h1><p>{safe}</p></div></body></html>"
    );
    let resp = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        html.len(),
        html
    );
    let _ = stream.write_all(resp.as_bytes()).await;
    let _ = stream.shutdown().await;
}

async fn accept_any(v4: &TcpListener, v6: Option<&TcpListener>) -> std::io::Result<TcpStream> {
    match v6 {
        Some(v6) => tokio::select! {
            r = v4.accept() => r.map(|(s, _)| s),
            r = v6.accept() => r.map(|(s, _)| s),
        },
        None => v4.accept().await.map(|(s, _)| s),
    }
}

pub async fn interactive_login(
    http: &reqwest::Client,
    cfg: &AuthConfig,
    login_hint: &str,
    mut cancel: oneshot::Receiver<()>,
) -> Result<Tokens, String> {
    let v4 = TcpListener::bind("127.0.0.1:0").await.map_err(|e| format!("Could not open local port: {e}"))?;
    let port = v4.local_addr().map_err(|e| e.to_string())?.port();
    // Browsers may resolve "localhost" to ::1 first, so listen there too when possible.
    let v6 = TcpListener::bind(format!("[::1]:{port}")).await.ok();
    let redirect_uri = format!("http://localhost:{port}");

    let verifier = random_b64(48);
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let state = random_b64(16);

    let mut auth_url = url::Url::parse(&format!("{}/authorize", authority(cfg))).map_err(|e| e.to_string())?;
    {
        let mut q = auth_url.query_pairs_mut();
        q.append_pair("client_id", &cfg.client_id)
            .append_pair("response_type", "code")
            .append_pair("redirect_uri", &redirect_uri)
            .append_pair("response_mode", "query")
            .append_pair("scope", cfg.scopes.as_str())
            .append_pair("state", &state)
            .append_pair("code_challenge", &challenge)
            .append_pair("code_challenge_method", "S256");
        if login_hint.trim().is_empty() {
            q.append_pair("prompt", "select_account");
        } else {
            q.append_pair("login_hint", login_hint.trim());
        }
    }

    open::that_detached(auth_url.as_str()).map_err(|e| format!("Could not open the browser: {e}"))?;

    let deadline = tokio::time::sleep(LOGIN_TIMEOUT);
    tokio::pin!(deadline);

    let (mut stream, cb) = loop {
        let mut stream = tokio::select! {
            _ = &mut cancel => return Err("Sign-in cancelled".into()),
            _ = &mut deadline => return Err("Sign-in timed out after 5 minutes".into()),
            r = accept_any(&v4, v6.as_ref()) => r.map_err(|e| e.to_string())?,
        };
        match read_callback(&mut stream).await {
            Some(cb) => break (stream, cb),
            None => {
                let _ = stream
                    .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                    .await;
            }
        }
    };

    if let Some(err) = cb.error {
        respond(&mut stream, false, &err).await;
        return Err(err);
    }
    if cb.state.as_deref() != Some(state.as_str()) {
        respond(&mut stream, false, "State mismatch, please try again.").await;
        return Err("State mismatch in sign-in response".into());
    }
    let code = cb.code.unwrap_or_default();

    let result = post_token(
        http,
        cfg,
        &[
            ("client_id", &cfg.client_id),
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("redirect_uri", &redirect_uri),
            ("code_verifier", &verifier),
            ("scope", cfg.scopes.as_str()),
        ],
    )
    .await;
    match &result {
        Ok(_) => respond(&mut stream, true, "").await,
        Err(e) => respond(&mut stream, false, e).await,
    }
    result
}
