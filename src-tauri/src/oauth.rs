use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use rand::RngCore;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use url::Url;

pub const REDIRECT_URI: &str = "http://127.0.0.1:17843/callback";
pub const CALLBACK_PORT: u16 = 17843;

pub struct PkceAuth {
    pub verifier: String,
    pub state: String,
    pub auth_url: String,
}

pub fn random_url_safe(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    rand::thread_rng().fill_bytes(&mut buf);
    URL_SAFE_NO_PAD.encode(buf)
}

pub fn pkce_challenge(verifier: &str) -> String {
    let hash = Sha256::digest(verifier.as_bytes());
    URL_SAFE_NO_PAD.encode(hash)
}

pub fn build_auth_url(
    authorize_endpoint: &str,
    client_id: &str,
    scopes: &[&str],
    extra: &[(&str, &str)],
) -> PkceAuth {
    let verifier = random_url_safe(64);
    let challenge = pkce_challenge(&verifier);
    let state = random_url_safe(24);

    let mut url = Url::parse(authorize_endpoint).expect("valid authorize url");
    {
        let mut q = url.query_pairs_mut();
        q.append_pair("client_id", client_id);
        q.append_pair("response_type", "code");
        q.append_pair("redirect_uri", REDIRECT_URI);
        q.append_pair("scope", &scopes.join(" "));
        q.append_pair("state", &state);
        q.append_pair("code_challenge", &challenge);
        q.append_pair("code_challenge_method", "S256");
        for (k, v) in extra {
            q.append_pair(k, v);
        }
    }

    PkceAuth {
        verifier,
        state,
        auth_url: url.to_string(),
    }
}

/// Blocks until the browser hits the local redirect, then returns the auth code.
pub fn wait_for_callback(expected_state: &str) -> Result<String, String> {
    let listener = TcpListener::bind(("127.0.0.1", CALLBACK_PORT))
        .map_err(|e| format!("Could not start login listener on port {CALLBACK_PORT}: {e}"))?;

    let (mut stream, _) = listener
        .accept()
        .map_err(|e| format!("Login was cancelled or failed: {e}"))?;

    let mut buf = [0u8; 8192];
    let n = stream.read(&mut buf).map_err(|e| e.to_string())?;
    let req = String::from_utf8_lossy(&buf[..n]);
    let first_line = req.lines().next().unwrap_or("");
    let path = first_line.split_whitespace().nth(1).unwrap_or("/");
    let full = format!("http://127.0.0.1{path}");
    let parsed = Url::parse(&full).map_err(|e| e.to_string())?;
    let params: HashMap<_, _> = parsed.query_pairs().into_owned().collect();

    if params.get("state").map(|s| s.as_str()) != Some(expected_state) {
        let html = "<html><body style='font-family:sans-serif;background:#111;color:#eee;padding:40px'><h2>Invalid login state</h2></body></html>";
        write_html(&mut stream, "400 Bad Request", html);
        return Err("Invalid OAuth state".into());
    }

    if let Some(code) = params.get("code") {
        let html = "<html><body style='font-family:sans-serif;background:#111;color:#eee;padding:40px'>\
            <h2>Connected</h2><p>You can close this tab and return to Desktop Hub.</p></body></html>";
        write_html(&mut stream, "200 OK", html);
        return Ok(code.clone());
    }

    let msg = params
        .get("error_description")
        .or_else(|| params.get("error"))
        .cloned()
        .unwrap_or_else(|| "Missing authorization code".into());
    let html = "<html><body style='font-family:sans-serif;background:#111;color:#eee;padding:40px'><h2>Login failed</h2></body></html>";
    write_html(&mut stream, "400 Bad Request", html);
    Err(msg)
}

fn write_html(stream: &mut std::net::TcpStream, status: &str, html: &str) {
    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{html}",
        html.len()
    );
    let _ = stream.write_all(resp.as_bytes());
    let _ = stream.flush();
}

pub fn exchange_code(
    token_endpoint: &str,
    client_id: &str,
    client_secret: Option<&str>,
    code: &str,
    verifier: &str,
) -> Result<TokenResponse, String> {
    let client = reqwest::blocking::Client::new();
    let mut form: Vec<(&str, &str)> = vec![
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", REDIRECT_URI),
        ("client_id", client_id),
        ("code_verifier", verifier),
    ];
    if let Some(secret) = client_secret {
        if !secret.is_empty() {
            form.push(("client_secret", secret));
        }
    }

    let res = client
        .post(token_endpoint)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .form(&form)
        .send()
        .map_err(|e| e.to_string())?;

    let status = res.status();
    let text = res.text().map_err(|e| e.to_string())?;
    if !status.is_success() {
        return Err(format!("Token exchange failed ({status}): {text}"));
    }

    serde_json::from_str::<TokenResponse>(&text)
        .map_err(|e| format!("Bad token JSON: {e} / {text}"))
}

pub fn refresh_access_token(
    token_endpoint: &str,
    client_id: &str,
    client_secret: Option<&str>,
    refresh_token: &str,
) -> Result<TokenResponse, String> {
    let client = reqwest::blocking::Client::new();
    let mut form: Vec<(&str, &str)> = vec![
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh_token),
        ("client_id", client_id),
    ];
    if let Some(secret) = client_secret {
        if !secret.is_empty() {
            form.push(("client_secret", secret));
        }
    }

    let res = client
        .post(token_endpoint)
        .form(&form)
        .send()
        .map_err(|e| e.to_string())?;
    let status = res.status();
    let text = res.text().map_err(|e| e.to_string())?;
    if !status.is_success() {
        return Err(format!("Token refresh failed ({status}): {text}"));
    }
    serde_json::from_str::<TokenResponse>(&text)
        .map_err(|e| format!("Bad refresh JSON: {e} / {text}"))
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct TokenResponse {
    pub access_token: String,
    #[allow(dead_code)]
    pub token_type: Option<String>,
    pub expires_in: Option<i64>,
    pub refresh_token: Option<String>,
    #[allow(dead_code)]
    pub scope: Option<String>,
}
