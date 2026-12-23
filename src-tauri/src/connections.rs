use crate::db::DbState;
use crate::oauth::{
    build_auth_url, exchange_code, refresh_access_token, wait_for_callback, TokenResponse,
};
use base64::Engine;
use chrono::{Duration, Utc};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::State;
use tauri_plugin_opener::OpenerExt;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectionInfo {
    pub provider: String,
    pub client_id: String,
    pub has_secret: bool,
    pub connected: bool,
    pub account_label: Option<String>,
    pub expires_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MailBody {
    pub body: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MailMessage {
    pub id: String,
    pub provider: String,
    pub subject: String,
    pub from: String,
    pub preview: String,
    pub received_at: String,
    pub is_unread: bool,
    pub web_link: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpotifyPlayback {
    pub is_playing: bool,
    pub track_name: String,
    pub artists: String,
    pub album_name: String,
    pub image_url: Option<String>,
    pub progress_ms: i64,
    pub duration_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YoutubeVideo {
    pub id: String,
    pub title: String,
    pub channel: String,
    pub thumbnail: Option<String>,
    pub published_at: Option<String>,
    pub url: String,
}

struct ProviderConfig {
    authorize: &'static str,
    token: &'static str,
    scopes: &'static [&'static str],
    extra: &'static [(&'static str, &'static str)],
}

fn provider_config(provider: &str) -> Result<ProviderConfig, String> {
    match provider {
        "spotify" => Ok(ProviderConfig {
            authorize: "https://accounts.spotify.com/authorize",
            token: "https://accounts.spotify.com/api/token",
            scopes: &[
                "user-read-currently-playing",
                "user-read-playback-state",
                "user-modify-playback-state",
                "user-read-email",
            ],
            extra: &[("show_dialog", "true")],
        }),
        "youtube" => Ok(ProviderConfig {
            authorize: "https://accounts.google.com/o/oauth2/v2/auth",
            token: "https://oauth2.googleapis.com/token",
            scopes: &[
                "https://www.googleapis.com/auth/youtube.readonly",
                "openid",
                "email",
                "profile",
            ],
            extra: &[
                ("access_type", "offline"),
                ("prompt", "consent"),
                ("include_granted_scopes", "true"),
            ],
        }),
        "gmail" => Ok(ProviderConfig {
            authorize: "https://accounts.google.com/o/oauth2/v2/auth",
            token: "https://oauth2.googleapis.com/token",
            scopes: &[
                "https://www.googleapis.com/auth/gmail.readonly",
                "openid",
                "email",
                "profile",
            ],
            extra: &[
                ("access_type", "offline"),
                ("prompt", "consent"),
                ("include_granted_scopes", "true"),
            ],
        }),
        "outlook" => Ok(ProviderConfig {
            authorize: "https://login.microsoftonline.com/common/oauth2/v2.0/authorize",
            token: "https://login.microsoftonline.com/common/oauth2/v2.0/token",
            scopes: &["Mail.Read", "User.Read", "offline_access", "openid", "profile"],
            extra: &[("response_mode", "query")],
        }),
        _ => Err(format!("Unknown provider: {provider}")),
    }
}

fn now() -> String {
    Utc::now().to_rfc3339()
}

fn ensure_row(db: &DbState, provider: &str) -> Result<(), String> {
    db.lock()
        .execute(
            "INSERT OR IGNORE INTO connections (provider, client_id, client_secret, connected, updated_at)
             VALUES (?1, '', '', 0, ?2)",
            params![provider, now()],
        )
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn load_row(
    db: &DbState,
    provider: &str,
) -> Result<
    (
        String,
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        bool,
    ),
    String,
> {
    ensure_row(db, provider)?;
    db.lock()
        .query_row(
            "SELECT client_id, client_secret, access_token, refresh_token, expires_at, account_label, connected
             FROM connections WHERE provider=?1",
            params![provider],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get::<_, i64>(6)? == 1,
                ))
            },
        )
        .map_err(|e| e.to_string())
}

fn save_tokens(
    db: &DbState,
    provider: &str,
    tokens: &TokenResponse,
    account_label: Option<&str>,
) -> Result<(), String> {
    let expires_at = tokens
        .expires_in
        .map(|secs| (Utc::now() + Duration::seconds(secs.saturating_sub(60))).to_rfc3339());
    let (client_id, client_secret, _, old_refresh, _, old_label, _) = load_row(db, provider)?;
    let refresh = tokens
        .refresh_token
        .clone()
        .or(old_refresh)
        .unwrap_or_default();
    let label = account_label
        .map(|s| s.to_string())
        .or(old_label)
        .unwrap_or_default();

    db.lock()
        .execute(
            "INSERT INTO connections
             (provider, client_id, client_secret, access_token, refresh_token, expires_at, account_label, connected, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, ?8)
             ON CONFLICT(provider) DO UPDATE SET
               access_token=excluded.access_token,
               refresh_token=excluded.refresh_token,
               expires_at=excluded.expires_at,
               account_label=excluded.account_label,
               connected=1,
               updated_at=excluded.updated_at",
            params![
                provider,
                client_id,
                client_secret,
                tokens.access_token,
                refresh,
                expires_at,
                label,
                now()
            ],
        )
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn valid_access_token(db: &DbState, provider: &str) -> Result<String, String> {
    let (client_id, client_secret, access, refresh, expires_at, _, connected) =
        load_row(db, provider)?;
    if !connected {
        return Err(format!("{provider} is not connected"));
    }
    let access = access.ok_or_else(|| format!("{provider} has no access token"))?;

    let expired = match expires_at.as_deref() {
        Some(exp) => chrono::DateTime::parse_from_rfc3339(exp)
            .map(|dt| dt < Utc::now())
            .unwrap_or(true),
        None => false,
    };

    if !expired {
        return Ok(access);
    }

    let refresh = refresh.ok_or_else(|| format!("{provider} session expired — reconnect"))?;
    let cfg = provider_config(provider)?;
    let secret = if client_secret.is_empty() {
        None
    } else {
        Some(client_secret.as_str())
    };
    let tokens = refresh_access_token(cfg.token, &client_id, secret, &refresh)?;
    save_tokens(db, provider, &tokens, None)?;
    Ok(tokens.access_token)
}

fn api_get(token: &str, url: &str) -> Result<Value, String> {
    let client = reqwest::blocking::Client::new();
    let res = client
        .get(url)
        .bearer_auth(token)
        .header("Accept", "application/json")
        .send()
        .map_err(|e| e.to_string())?;
    let status = res.status();
    let text = res.text().map_err(|e| e.to_string())?;
    if !status.is_success() {
        return Err(format!("API {status}: {text}"));
    }
    if text.trim().is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

fn api_put(token: &str, url: &str) -> Result<(), String> {
    let client = reqwest::blocking::Client::new();
    let res = client
        .put(url)
        .bearer_auth(token)
        .header("Content-Length", "0")
        .send()
        .map_err(|e| e.to_string())?;
    if !res.status().is_success() && res.status().as_u16() != 204 {
        return Err(format!("API {}: {}", res.status(), res.text().unwrap_or_default()));
    }
    Ok(())
}

fn fetch_account_label(provider: &str, token: &str) -> Option<String> {
    match provider {
        "spotify" => api_get(token, "https://api.spotify.com/v1/me")
            .ok()
            .and_then(|v| {
                v.get("display_name")
                    .and_then(|x| x.as_str())
                    .map(|s| s.to_string())
                    .or_else(|| {
                        v.get("email")
                            .and_then(|x| x.as_str())
                            .map(|s| s.to_string())
                    })
            }),
        "gmail" | "youtube" => api_get(token, "https://www.googleapis.com/oauth2/v2/userinfo")
            .ok()
            .and_then(|v| {
                v.get("email")
                    .and_then(|x| x.as_str())
                    .map(|s| s.to_string())
            }),
        "outlook" => api_get(token, "https://graph.microsoft.com/v1.0/me")
            .ok()
            .and_then(|v| {
                v.get("mail")
                    .or_else(|| v.get("userPrincipalName"))
                    .and_then(|x| x.as_str())
                    .map(|s| s.to_string())
            }),
        _ => None,
    }
}

#[tauri::command]
pub fn list_connections(db: State<DbState>) -> Result<Vec<ConnectionInfo>, String> {
    for p in ["spotify", "youtube", "gmail", "outlook"] {
        ensure_row(&db, p)?;
    }
    let conn = db.lock();
    let mut stmt = conn
        .prepare(
            "SELECT provider, client_id, client_secret, connected, account_label, expires_at
             FROM connections ORDER BY provider",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            let secret: String = r.get(2)?;
            Ok(ConnectionInfo {
                provider: r.get(0)?,
                client_id: r.get(1)?,
                has_secret: !secret.is_empty(),
                connected: r.get::<_, i64>(3)? == 1,
                account_label: r.get(4)?,
                expires_at: r.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

#[tauri::command]
pub fn save_connection_credentials(
    db: State<DbState>,
    provider: String,
    client_id: String,
    client_secret: String,
) -> Result<ConnectionInfo, String> {
    provider_config(&provider)?;
    ensure_row(&db, &provider)?;
    db.lock()
        .execute(
            "UPDATE connections SET client_id=?1, updated_at=?2 WHERE provider=?3",
            params![client_id.trim(), now(), provider],
        )
        .map_err(|e| e.to_string())?;
    if !client_secret.trim().is_empty() {
        db.lock()
            .execute(
                "UPDATE connections SET client_secret=?1, updated_at=?2 WHERE provider=?3",
                params![client_secret, now(), provider],
            )
            .map_err(|e| e.to_string())?;
    }

    list_connections(db)?
        .into_iter()
        .find(|c| c.provider == provider)
        .ok_or_else(|| "Provider missing after save".into())
}

#[tauri::command]
pub async fn connect_provider(
    app: tauri::AppHandle,
    db: State<'_, DbState>,
    provider: String,
) -> Result<ConnectionInfo, String> {
    let (client_id, client_secret, _, _, _, _, _) = load_row(&db, &provider)?;
    if client_id.trim().is_empty() {
        return Err(if provider == "gmail" {
            "Enter your Gmail address first".into()
        } else {
            "Paste the app key in Connections first".into()
        });
    }

    if provider == "gmail" && client_id.contains('@') {
        let email = client_id.clone();
        let password = client_secret.clone();
        if crate::gmail_imap::normalize_app_password(&password).len() < 8 {
            return Err(
                "Gmail needs an App password (16 characters) from myaccount.google.com/apppasswords. That is not your normal Gmail password, and you do not need Google Cloud."
                    .into(),
            );
        }
        tauri::async_runtime::spawn_blocking(move || crate::gmail_imap::test_login(&email, &password))
            .await
            .map_err(|e| e.to_string())??;
        db.lock()
            .execute(
                "UPDATE connections SET connected=1, account_label=?1, access_token=NULL, refresh_token=NULL, expires_at=NULL, updated_at=?2 WHERE provider='gmail'",
                params![client_id.trim(), now()],
            )
            .map_err(|e| e.to_string())?;
        return list_connections(db)?
            .into_iter()
            .find(|c| c.provider == "gmail")
            .ok_or_else(|| "Connected but could not load status".into());
    }

    let cfg = provider_config(&provider)?;

    let auth = build_auth_url(cfg.authorize, &client_id, cfg.scopes, cfg.extra);
    app.opener()
        .open_url(auth.auth_url, None::<&str>)
        .map_err(|e| format!("Could not open browser: {e}"))?;

    let state = auth.state.clone();
    let verifier = auth.verifier.clone();
    let code = tauri::async_runtime::spawn_blocking(move || wait_for_callback(&state))
        .await
        .map_err(|e| e.to_string())??;

    let secret = if client_secret.is_empty() {
        None
    } else {
        Some(client_secret.as_str())
    };
    let client_id_owned = client_id.clone();
    let token_url = cfg.token.to_string();
    let code_owned = code.clone();
    let verifier_owned = verifier.clone();
    let secret_owned = secret.map(|s| s.to_string());
    let tokens = tauri::async_runtime::spawn_blocking(move || {
        exchange_code(
            &token_url,
            &client_id_owned,
            secret_owned.as_deref(),
            &code_owned,
            &verifier_owned,
        )
    })
    .await
    .map_err(|e| e.to_string())??;

    let label = fetch_account_label(&provider, &tokens.access_token);
    save_tokens(&db, &provider, &tokens, label.as_deref())?;

    list_connections(db)?
        .into_iter()
        .find(|c| c.provider == provider)
        .ok_or_else(|| "Connected but could not load status".into())
}

#[tauri::command]
pub fn disconnect_provider(db: State<DbState>, provider: String) -> Result<(), String> {
    db.lock()
        .execute(
            "UPDATE connections SET access_token=NULL, refresh_token=NULL, expires_at=NULL,
             account_label=NULL, connected=0, updated_at=?1 WHERE provider=?2",
            params![now(), provider],
        )
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn get_mail_inbox(
    db: State<'_, DbState>,
    provider: String,
    limit: Option<i64>,
) -> Result<Vec<MailMessage>, String> {
    let lim = limit.unwrap_or(12).clamp(1, 30);
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || fetch_mail_inbox_sync(&db, provider, lim))
        .await
        .map_err(|e| e.to_string())?
}

fn fetch_mail_inbox_sync(
    db: &DbState,
    provider: String,
    lim: i64,
) -> Result<Vec<MailMessage>, String> {
    match provider.as_str() {
        "gmail" => fetch_gmail(db, lim),
        "outlook" => fetch_outlook(db, lim),
        "all" => {
            let mut all = Vec::new();
            if load_row(db, "gmail")?.6 {
                all.extend(fetch_gmail(db, lim).unwrap_or_default());
            }
            if load_row(db, "outlook")?.6 {
                all.extend(fetch_outlook(db, lim).unwrap_or_default());
            }
            all.sort_by(|a, b| b.received_at.cmp(&a.received_at));
            all.truncate(lim as usize);
            Ok(all)
        }
        _ => Err("Mail provider must be gmail, outlook, or all".into()),
    }
}

#[tauri::command]
pub async fn get_mail_body(
    db: State<'_, DbState>,
    provider: String,
    id: String,
) -> Result<MailBody, String> {
    match provider.as_str() {
        "gmail" => fetch_gmail_body(&db, id).await,
        "outlook" => fetch_outlook_body(&db, &id),
        _ => Err("Open a Gmail or Outlook message".into()),
    }
}

async fn fetch_gmail_body(db: &DbState, id: String) -> Result<MailBody, String> {
    let (email, secret, access, _, _, _, connected) = load_row(db, "gmail")?;
    if !connected {
        return Err("Gmail is not connected".into());
    }
    if email.contains('@') && !secret.is_empty() && access.as_deref().unwrap_or("").is_empty() {
        let text = tauri::async_runtime::spawn_blocking(move || {
            crate::gmail_imap::fetch_message(&email, &secret, &id)
        })
        .await
        .map_err(|e| e.to_string())??;
        return Ok(MailBody { body: text });
    }
    let token = valid_access_token(db, "gmail")?;
    let detail = api_get(
        &token,
        &format!("https://gmail.googleapis.com/gmail/v1/users/me/messages/{id}?format=full"),
    )?;
    let body = gmail_api_body(&detail).unwrap_or_default();
    if body.trim().is_empty() {
        Err("This message has no readable text".into())
    } else {
        Ok(MailBody { body })
    }
}

fn gmail_api_body(detail: &Value) -> Option<String> {
    let payload = detail.get("payload")?;
    let mut plain = Vec::new();
    let mut html = Vec::new();
    collect_gmail_parts(payload, &mut plain, &mut html);
    let raw = plain
        .into_iter()
        .find(|s| !s.trim().is_empty())
        .or_else(|| {
            html.into_iter()
                .find(|s| !s.trim().is_empty())
                .map(|h| crate::gmail_imap::html_to_readable(&h))
        })?;
    Some(crate::gmail_imap::clean_mail_text(&raw))
}

fn collect_gmail_parts(part: &Value, plain: &mut Vec<String>, html: &mut Vec<String>) {
    let mime = part
        .get("mimeType")
        .and_then(|m| m.as_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if let Some(data) = part.pointer("/body/data").and_then(|d| d.as_str()) {
        if let Ok(bytes) = decode_gmail_b64(data) {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            if mime == "text/plain" {
                plain.push(text);
            } else if mime == "text/html" {
                html.push(text);
            }
        }
    }
    if let Some(parts) = part.get("parts").and_then(|p| p.as_array()) {
        for child in parts {
            collect_gmail_parts(child, plain, html);
        }
    }
}

fn decode_gmail_b64(data: &str) -> Result<Vec<u8>, base64::DecodeError> {
    base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(data)
        .or_else(|_| base64::engine::general_purpose::URL_SAFE.decode(data))
}

fn fetch_outlook_body(db: &DbState, id: &str) -> Result<MailBody, String> {
    let token = valid_access_token(db, "outlook")?;
    let encoded = urlencoding::encode(id);
    let detail = api_get(
        &token,
        &format!(
            "https://graph.microsoft.com/v1.0/me/messages/{encoded}?$select=body"
        ),
    )?;
    let content_type = detail
        .pointer("/body/contentType")
        .and_then(|v| v.as_str())
        .unwrap_or("text");
    let content = detail
        .pointer("/body/content")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let body = crate::gmail_imap::clean_mail_text(&if content_type.eq_ignore_ascii_case("html") {
        crate::gmail_imap::html_to_readable(content)
    } else {
        content.to_string()
    });
    if body.trim().is_empty() {
        Err("This message has no readable text".into())
    } else {
        Ok(MailBody { body })
    }
}

fn fetch_gmail(db: &DbState, limit: i64) -> Result<Vec<MailMessage>, String> {
    let (email, secret, access, _, _, _, connected) = load_row(db, "gmail")?;
    if !connected {
        return Err("Gmail is not connected".into());
    }
    if email.contains('@') && !secret.is_empty() && access.as_deref().unwrap_or("").is_empty() {
        let items = crate::gmail_imap::fetch_inbox(&email, &secret, limit)?;
        return Ok(items
            .into_iter()
            .map(|m| MailMessage {
                id: m.id,
                provider: "gmail".into(),
                subject: m.subject,
                from: m.from,
                preview: m.preview,
                received_at: m.received_at,
                is_unread: m.is_unread,
                web_link: Some("https://mail.google.com/mail/u/0/#inbox".into()),
            })
            .collect());
    }
    let token = valid_access_token(db, "gmail")?;
    let list = api_get(
        &token,
        &format!(
            "https://gmail.googleapis.com/gmail/v1/users/me/messages?maxResults={limit}&q=in:inbox"
        ),
    )?;
    let mut out = Vec::new();
    if let Some(msgs) = list.get("messages").and_then(|m| m.as_array()) {
        for m in msgs.iter().take(limit as usize) {
            let id = m.get("id").and_then(|x| x.as_str()).unwrap_or_default();
            if id.is_empty() {
                continue;
            }
            let detail = api_get(
                &token,
                &format!(
                    "https://gmail.googleapis.com/gmail/v1/users/me/messages/{id}?format=metadata&metadataHeaders=From&metadataHeaders=Subject&metadataHeaders=Date"
                ),
            )?;
            let headers = detail
                .pointer("/payload/headers")
                .and_then(|h| h.as_array())
                .cloned()
                .unwrap_or_default();
            let header = |name: &str| -> String {
                headers
                    .iter()
                    .find(|h| {
                        h.get("name")
                            .and_then(|n| n.as_str())
                            .map(|n| n.eq_ignore_ascii_case(name))
                            .unwrap_or(false)
                    })
                    .and_then(|h| h.get("value"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string()
            };
            let label_ids = detail
                .get("labelIds")
                .and_then(|l| l.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str())
                        .any(|s| s == "UNREAD")
                })
                .unwrap_or(false);
            out.push(MailMessage {
                id: id.to_string(),
                provider: "gmail".into(),
                subject: header("Subject"),
                from: header("From"),
                preview: detail
                    .get("snippet")
                    .and_then(|s| s.as_str())
                    .unwrap_or("")
                    .to_string(),
                received_at: header("Date"),
                is_unread: label_ids,
                web_link: Some(format!("https://mail.google.com/mail/u/0/#inbox/{id}")),
            });
        }
    }
    Ok(out)
}

fn fetch_outlook(db: &DbState, limit: i64) -> Result<Vec<MailMessage>, String> {
    let token = valid_access_token(db, "outlook")?;
    let list = api_get(
        &token,
        &format!(
            "https://graph.microsoft.com/v1.0/me/mailFolders/inbox/messages?$top={limit}&$select=id,subject,from,bodyPreview,receivedDateTime,isRead,webLink&$orderby=receivedDateTime desc"
        ),
    )?;
    let mut out = Vec::new();
    if let Some(values) = list.get("value").and_then(|v| v.as_array()) {
        for m in values {
            let from = m
                .pointer("/from/emailAddress/name")
                .and_then(|x| x.as_str())
                .or_else(|| m.pointer("/from/emailAddress/address").and_then(|x| x.as_str()))
                .unwrap_or("Unknown")
                .to_string();
            out.push(MailMessage {
                id: m
                    .get("id")
                    .and_then(|x| x.as_str())
                    .unwrap_or_default()
                    .to_string(),
                provider: "outlook".into(),
                subject: m
                    .get("subject")
                    .and_then(|x| x.as_str())
                    .unwrap_or("(no subject)")
                    .to_string(),
                from,
                preview: m
                    .get("bodyPreview")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
                received_at: m
                    .get("receivedDateTime")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
                is_unread: !m.get("isRead").and_then(|x| x.as_bool()).unwrap_or(true),
                web_link: m
                    .get("webLink")
                    .and_then(|x| x.as_str())
                    .map(|s| s.to_string()),
            });
        }
    }
    Ok(out)
}

#[tauri::command]
pub fn get_spotify_playback(db: State<DbState>) -> Result<Option<SpotifyPlayback>, String> {
    let token = valid_access_token(&db, "spotify")?;
    let data = api_get(&token, "https://api.spotify.com/v1/me/player/currently-playing")?;
    if data.is_null() {
        return Ok(None);
    }
    let item = data.get("item").cloned().unwrap_or(Value::Null);
    if item.is_null() {
        return Ok(None);
    }
    let artists = item
        .get("artists")
        .and_then(|a| a.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.get("name").and_then(|n| n.as_str()))
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();
    let image = item
        .pointer("/album/images/0/url")
        .and_then(|x| x.as_str())
        .map(|s| s.to_string());
    Ok(Some(SpotifyPlayback {
        is_playing: data
            .get("is_playing")
            .and_then(|x| x.as_bool())
            .unwrap_or(false),
        track_name: item
            .get("name")
            .and_then(|x| x.as_str())
            .unwrap_or("Unknown")
            .to_string(),
        artists,
        album_name: item
            .pointer("/album/name")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string(),
        image_url: image,
        progress_ms: data
            .get("progress_ms")
            .and_then(|x| x.as_i64())
            .unwrap_or(0),
        duration_ms: item
            .get("duration_ms")
            .and_then(|x| x.as_i64())
            .unwrap_or(0),
    }))
}

/// What Spotify plays next: (title, artists, cover). Errors when it isn't connected.
pub fn spotify_queue(db: &DbState) -> Result<Vec<(String, String, String)>, String> {
    let token = valid_access_token(db, "spotify")?;
    let v = api_get(&token, "https://api.spotify.com/v1/me/player/queue")?;
    let text = |x: &Value, p: &str| x.pointer(p).and_then(|s| s.as_str()).unwrap_or("").to_string();
    let items = v.get("queue").and_then(|q| q.as_array()).cloned().unwrap_or_default();
    Ok(items
        .iter()
        .filter(|t| t.get("artists").is_some())
        .map(|t| {
            let by = t["artists"].as_array().into_iter().flatten().filter_map(|a| a["name"].as_str()).collect::<Vec<_>>().join(", ");
            (text(t, "/name"), by, text(t, "/album/images/1/url"))
        })
        .collect())
}

/// Finds a song or an album on Spotify and plays it (Premium accounts).
pub fn spotify_play(db: &DbState, words: &str, album: bool) -> Result<(), String> {
    let token = valid_access_token(db, "spotify")?;
    let kind = if album { "album" } else { "track" };
    let v = api_get(&token, &format!("https://api.spotify.com/v1/search?type={kind}&limit=1&q={}", crate::song_search::enc(words)))?;
    let uri = v.pointer(&format!("/{kind}s/items/0/uri")).and_then(|u| u.as_str()).ok_or("Spotify doesn't have it")?;
    let body = if album { serde_json::json!({ "context_uri": uri }) } else { serde_json::json!({ "uris": [uri] }) };
    // the player in use, else this PC's, else any: Spotify needs one that is open
    let list = api_get(&token, "https://api.spotify.com/v1/me/player/devices")?;
    let all = list.get("devices").and_then(|d| d.as_array()).cloned().unwrap_or_default();
    let on = all.iter().find(|d| d["is_active"] == true).or_else(|| all.iter().find(|d| d["type"] == "Computer")).or(all.first());
    let id = on.and_then(|d| d["id"].as_str()).ok_or("Spotify isn't open anywhere")?;
    let res = reqwest::blocking::Client::new()
        .put(format!("https://api.spotify.com/v1/me/player/play?device_id={}", crate::song_search::enc(id)))
        .bearer_auth(token)
        .header("Content-Type", "application/json")
        .body(body.to_string())
        .send()
        .map_err(|e| e.to_string())?;
    if res.status().is_success() { Ok(()) } else { Err(format!("Spotify {}", res.status())) }
}

#[tauri::command]
pub fn spotify_playback_control(db: State<DbState>, action: String) -> Result<(), String> {
    let token = valid_access_token(&db, "spotify")?;
    let url = match action.as_str() {
        "play" => "https://api.spotify.com/v1/me/player/play",
        "pause" => "https://api.spotify.com/v1/me/player/pause",
        "next" => "https://api.spotify.com/v1/me/player/next",
        "previous" => "https://api.spotify.com/v1/me/player/previous",
        _ => return Err("action must be play|pause|next|previous".into()),
    };
    if action == "next" || action == "previous" {
        let client = reqwest::blocking::Client::new();
        let res = client
            .post(url)
            .bearer_auth(token)
            .header("Content-Length", "0")
            .send()
            .map_err(|e| e.to_string())?;
        if !res.status().is_success() && res.status().as_u16() != 204 {
            return Err(format!("Spotify {}: {}", res.status(), res.text().unwrap_or_default()));
        }
        return Ok(());
    }
    api_put(&token, url)
}

#[tauri::command]
pub async fn get_youtube_feed(
    db: State<'_, DbState>,
    limit: Option<i64>,
) -> Result<Vec<YoutubeVideo>, String> {
    let lim = limit.unwrap_or(12).clamp(1, 25);
    let db_rss = db.inner().clone();
    let rss = tauri::async_runtime::spawn_blocking(move || crate::youtube::fetch_rss_videos(&db_rss, lim))
        .await
        .map_err(|e| e.to_string())??;
    if !rss.is_empty() {
        return Ok(rss);
    }
    let token = match valid_access_token(&db, "youtube") {
        Ok(t) => t,
        Err(_) => return Ok(Vec::new()),
    };
    // Liked videos first; fall back to most popular if empty
    let liked = api_get(
        &token,
        &format!(
            "https://www.googleapis.com/youtube/v3/videos?part=snippet&myRating=like&maxResults={lim}"
        ),
    );
    let data = match liked {
        Ok(v) if v.get("items").and_then(|i| i.as_array()).map(|a| !a.is_empty()).unwrap_or(false) => v,
        _ => api_get(
            &token,
            &format!(
                "https://www.googleapis.com/youtube/v3/videos?part=snippet&chart=mostPopular&regionCode=US&maxResults={lim}"
            ),
        )?,
    };

    let mut out = Vec::new();
    if let Some(items) = data.get("items").and_then(|i| i.as_array()) {
        for item in items {
            let id = item
                .get("id")
                .and_then(|x| {
                    if x.is_string() {
                        x.as_str().map(|s| s.to_string())
                    } else {
                        x.get("videoId")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string())
                    }
                })
                .unwrap_or_default();
            if id.is_empty() {
                continue;
            }
            let snip = item.get("snippet").cloned().unwrap_or(Value::Null);
            out.push(YoutubeVideo {
                id: id.clone(),
                title: snip
                    .get("title")
                    .and_then(|x| x.as_str())
                    .unwrap_or("Untitled")
                    .to_string(),
                channel: snip
                    .get("channelTitle")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
                thumbnail: snip
                    .pointer("/thumbnails/high/url")
                    .or_else(|| snip.pointer("/thumbnails/medium/url"))
                    .and_then(|x| x.as_str())
                    .map(|s| s.to_string()),
                published_at: snip
                    .get("publishedAt")
                    .and_then(|x| x.as_str())
                    .map(|s| s.to_string()),
                url: format!("https://www.youtube.com/watch?v={id}"),
            });
        }
    }
    Ok(out)
}

#[tauri::command]
pub fn oauth_redirect_uri() -> String {
    crate::oauth::REDIRECT_URI.to_string()
}
