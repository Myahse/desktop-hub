//! Local WebSocket so other apps (widget_desktop first) can talk to Momo.
//!
//! Listens on ws://127.0.0.1:47321 only (never the network). Each text message is one JSON
//! object: {"event": "wave"} ... see README.md for the list. Momo answers {"ok": true}
//! or {"ok": false, "error": "..."}.

use serde::Deserialize;
use std::net::TcpListener;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::Duration;
use tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tungstenite::{accept_hdr, Message};

/// Apps listening for Momo's island notes (widget_desktop sends {"event":"subscribe"}).
static SUBSCRIBERS: Mutex<Vec<Sender<String>>> = Mutex::new(Vec::new());

/// Sends a note to the apps that subscribed (widget_desktop shows it in its dynamic island):
/// {"island":{"title":"...","body":"...","icon":"note"}}. Dropped when nobody listens.
pub fn island(title: &str, body: &str, icon: &str) {
    let msg = serde_json::json!({ "island": { "title": title, "body": body, "icon": icon } }).to_string();
    if let Ok(mut subs) = SUBSCRIBERS.lock() {
        subs.retain(|s| s.send(msg.clone()).is_ok());
    }
}

/// Something for Desktop Hub to do ({"check":true}, {"close":[names]}); false when it isn't there.
pub fn to_hub(msg: serde_json::Value) -> bool {
    let Ok(mut subs) = SUBSCRIBERS.lock() else { return false };
    let msg = msg.to_string();
    subs.retain(|s| s.send(msg.clone()).is_ok());
    !subs.is_empty()
}

/// Desktop Hub's answers to `ask_hub`, by number.
static DID: Mutex<Vec<Event>> = Mutex::new(Vec::new());

/// Asks Desktop Hub to do something and waits for how it went (none: it isn't there, or is slow).
pub fn ask_hub(mut msg: serde_json::Value, secs: u64) -> Option<Event> {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    msg["id"] = id.into();
    if !to_hub(msg) {
        return None;
    }
    let t0 = std::time::Instant::now();
    while t0.elapsed() < Duration::from_secs(secs) {
        std::thread::sleep(Duration::from_millis(60));
        if let Ok(mut d) = DID.lock() {
            if let Some(i) = d.iter().position(|e| e.id == Some(id)) {
                return Some(d.remove(i));
            }
        }
    }
    None
}

pub const PORT: u16 = 47321;

#[derive(Deserialize, Debug, Clone)]
pub struct Event {
    pub event: String,
    /// screen x for "walk_to"
    #[serde(default)]
    pub x: Option<f32>,
    /// for "say" / "ask" / "note": a line for Momo (his chat, a question from the island, a note)
    #[serde(default)]
    pub text: Option<String>,
    /// for "widgets" / "perch": screen rectangles [left, top, right, bottom]
    #[serde(default)]
    pub rects: Option<Vec<[f32; 4]>>,
    /// for "clothes": his Christmas clothes on or off
    #[serde(default)]
    pub on: Option<bool>,
    /// for "pc" / "closed": the apps in the background nobody uses, and what works hard there
    #[serde(default)]
    pub apps: Option<Vec<crate::care::Spare>>,
    #[serde(default)]
    pub heavy: Option<Vec<crate::care::Heavy>>,
    /// for "did": which question it answers, and in a word what came of it ("game", "no_song")
    #[serde(default)]
    pub id: Option<u64>,
    #[serde(default)]
    pub how: Option<String>,
}

pub const KNOWN: &[&str] = &["ping", "wave", "hello", "notify", "happy", "jump", "dance", "sleep", "hide", "open_folder", "guitar", "glasses", "music", "eat", "coffee", "walk_to", "game_start", "game_over", "usb", "download_done", "new_song", "drop", "quit", "subscribe", "say", "ask", "note", "memory", "room", "widgets", "perch", "perch_end", "icons", "bar", "clothes", "scene", "pc", "closed", "call", "code", "snip"];

/// Apps on this PC may talk to him, web pages may not: a browser always says which page is
/// asking ("Origin"), an app doesn't. (He can move files: no website gets to ask for that.)
fn no_web_pages(req: &Request, ok: Response) -> Result<Response, ErrorResponse> {
    if req.headers().contains_key("origin") {
        let mut no = ErrorResponse::new(None);
        *no.status_mut() = tungstenite::http::StatusCode::FORBIDDEN;
        return Err(no);
    }
    Ok(ok)
}

pub fn start(tx: Sender<Event>) {
    std::thread::spawn(move || {
        // MOMO_PORT: another port, for testing next to a running Momo
        let port = std::env::var("MOMO_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(PORT);
        let listener = match TcpListener::bind(("127.0.0.1", port)) {
            Ok(l) => l,
            Err(e) => {
                eprintln!("momo-pet: websocket port {port} busy: {e}");
                return;
            }
        };
        for stream in listener.incoming().flatten() {
            let tx = tx.clone();
            std::thread::spawn(move || {
                let Ok(mut ws) = accept_hdr(stream, no_web_pages) else { return };
                while let Ok(msg) = ws.read() {
                    let reply = match msg {
                        Message::Text(t) => match serde_json::from_str::<Event>(&t) {
                            Ok(ev) if ev.event == "subscribe" => {
                                // from now on this connection only carries Momo's notes out
                                if ws.send(Message::text(r#"{"ok":true}"#)).is_err() {
                                    break;
                                }
                                let (stx, srx) = channel::<String>();
                                if let Ok(mut subs) = SUBSCRIBERS.lock() {
                                    subs.push(stx);
                                }
                                loop {
                                    let out = match srx.recv_timeout(Duration::from_secs(25)) {
                                        Ok(t) => Message::text(t),
                                        // still there? (a dead connection fails this write)
                                        Err(RecvTimeoutError::Timeout) => Message::Ping(Default::default()),
                                        Err(RecvTimeoutError::Disconnected) => break,
                                    };
                                    if ws.send(out).is_err() {
                                        break;
                                    }
                                }
                                break;
                            }
                            // where Desktop Hub's widgets and search field are: kept for his senses
                            Ok(ev) if matches!(ev.event.as_str(), "widgets" | "perch" | "perch_end") => {
                                let rects = ev.rects.unwrap_or_default();
                                match ev.event.as_str() {
                                    "widgets" => crate::senses::set_widgets(rects),
                                    "perch" => crate::senses::set_perch(rects.first().copied()),
                                    _ => crate::senses::set_perch(None),
                                }
                                r#"{"ok":true}"#.to_string()
                            }
                            // and its icons
                            Ok(ev) if ev.event == "bar" => {
                                crate::friend::desk::set_bar(&ev.rects.unwrap_or_default(), ev.text.as_deref().unwrap_or(""), ev.id.unwrap_or(0) as u32);
                                r#"{"ok":true}"#.to_string()
                            }
                            Ok(ev) if ev.event == "icons" => {
                                crate::friend::play::set_icons(&ev.rects.unwrap_or_default(), ev.text.as_deref().unwrap_or(""), ev.id.unwrap_or(0) as u32);
                                r#"{"ok":true}"#.to_string()
                            }
                            Ok(ev) if ev.event == "pc" => {
                                crate::care::got(&ev);
                                crate::helps::heard_usual(ev.text.as_deref());
                                let _ = tx.send(ev);
                                r#"{"ok":true}"#.to_string()
                            }
                            Ok(ev) if ev.event == "did" => {
                                if let Ok(mut d) = DID.lock() {
                                    // (answers nobody waits for any more)
                                    let extra = d.len().saturating_sub(7);
                                    d.drain(..extra);
                                    d.push(ev);
                                }
                                r#"{"ok":true}"#.to_string()
                            }
                            Ok(ev) if KNOWN.contains(&ev.event.as_str()) => {
                                let ping = ev.event == "ping";
                                let _ = tx.send(ev);
                                if ping {
                                    r#"{"ok":true,"pet":"momo"}"#.to_string()
                                } else {
                                    r#"{"ok":true}"#.to_string()
                                }
                            }
                            Ok(ev) => format!(r#"{{"ok":false,"error":"unknown event {}"}}"#, ev.event.replace('"', "")),
                            Err(e) => format!(r#"{{"ok":false,"error":"{}"}}"#, e.to_string().replace('"', "'")),
                        },
                        Message::Close(_) => break,
                        _ => continue,
                    };
                    if ws.send(Message::text(reply)).is_err() {
                        break;
                    }
                }
            });
        }
    });
}
