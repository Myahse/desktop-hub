//! Talks to Momo, the desktop pet (a separate app: Projects - Unfinished/momo-pet).
//!
//! Momo listens on a local WebSocket, ws://127.0.0.1:47321 (this computer only). We send him
//! one small JSON message per event ({"event":"notify"} ...) so he can react: run over and wave
//! at a new notification, sniff a USB stick, cheer a finished download, nod to a new song, and
//! get out of the way while a game runs.
//!
//! `send` never blocks and never fails: a background thread does the talking, and when Momo is
//! not running the events are simply dropped (it tries to reach him again every few seconds).
//! A tiny hand-written WebSocket client (text frames only), so no new dependency.
//!
//! The other way round, `listen` keeps one connection open on which Momo sends his notes and
//! reminders ({"island":{"title","body","icon"}}); they are shown in the island.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::mpsc::{channel, Sender};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const ADDR: &str = "127.0.0.1:47321";

static TX: OnceLock<Mutex<Sender<String>>> = OnceLock::new();

/// Tells Momo something happened, e.g. `send("notify")`. See momo-pet's README for the list.
pub fn send(event: &str) {
    send_json(serde_json::json!({ "event": event }));
}

pub fn send_json(msg: serde_json::Value) {
    let tx = TX.get_or_init(|| {
        let (tx, rx) = channel::<String>();
        std::thread::Builder::new()
            .name("momo-link".into())
            .spawn(move || {
                let mut conn: Option<TcpStream> = None;
                let mut retry_at = Instant::now();
                while let Ok(text) = rx.recv() {
                    if conn.is_none() && Instant::now() >= retry_at {
                        conn = connect();
                        if conn.is_none() {
                            retry_at = Instant::now() + Duration::from_secs(5); // Momo is not running
                        }
                    }
                    let Some(s) = conn.as_mut() else { continue };
                    if write_text(s, &text).is_err() {
                        // he was restarted: try once more on a fresh connection
                        conn = connect();
                        if let Some(s) = conn.as_mut() {
                            if write_text(s, &text).is_err() {
                                conn = None;
                            }
                        }
                    }
                    if let Some(s) = conn.as_mut() {
                        drain(s);
                    }
                }
            })
            .ok();
        Mutex::new(tx)
    });
    if let Ok(tx) = tx.lock() {
        let _ = tx.send(msg.to_string());
    }
}

/// Where the desktop widgets are (screen pixels: left, top, right, bottom), so Momo can climb
/// onto them. Sent when they move, and again every half minute (Momo may have restarted).
pub fn widgets(rects: &[[i32; 4]]) {
    static LAST: Mutex<Option<(Vec<[i32; 4]>, Instant)>> = Mutex::new(None);
    let Ok(mut last) = LAST.lock() else { return };
    if last.as_ref().is_some_and(|(r, at)| r.as_slice() == rects && at.elapsed() < Duration::from_secs(30)) {
        return;
    }
    *last = Some((rects.to_vec(), Instant::now()));
    send_json(serde_json::json!({ "event": "widgets", "rects": rects }));
}

type Sent = (Vec<[i32; 4]>, Vec<(String, String)>, Instant);

/// Where the desktop's icons are, and what each opens (for its picture), so Momo and his friend can
/// play with one. It never leaves this computer.
pub fn icons(rects: &[[i32; 4]], what: &[(String, String)]) {
    static LAST: Mutex<Option<Sent>> = Mutex::new(None);
    places("icons", rects, what, &LAST);
}

/// What there is on the taskbar, while it shows: [what kind of thing, which one].
pub fn bar(rects: &[[i32; 4]], what: &[(String, String)]) {
    static LAST: Mutex<Option<Sent>> = Mutex::new(None);
    places("bar", rects, what, &LAST);
}

fn places(event: &str, rects: &[[i32; 4]], what: &[(String, String)], last: &Mutex<Option<Sent>>) {
    let Ok(mut last) = last.lock() else { return };
    if last.as_ref().is_some_and(|(r, w, at)| r.as_slice() == rects && w.as_slice() == what && at.elapsed() < Duration::from_secs(30)) {
        return;
    }
    *last = Some((rects.to_vec(), what.to_vec(), Instant::now()));
    let text = serde_json::to_string(what).unwrap_or_default();
    send_json(serde_json::json!({ "event": event, "rects": rects, "text": text, "id": std::process::id() }));
}

/// Where Desktop Hub's search field is while it is open (screen pixels), so Momo can come and
/// sit on it; `None` when it closes.
pub fn search_field(rect: Option<[i32; 4]>) {
    match rect {
        Some(r) => send_json(serde_json::json!({ "event": "perch", "rects": [r] })),
        None => send("perch_end"),
    }
}

fn connect() -> Option<TcpStream> {
    let addr: SocketAddr = ADDR.parse().ok()?;
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_millis(300)).ok()?;
    s.set_read_timeout(Some(Duration::from_millis(500))).ok()?;
    s.set_write_timeout(Some(Duration::from_millis(500))).ok()?;
    let req = format!(
        "GET / HTTP/1.1\r\nHost: {ADDR}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
         Sec-WebSocket-Key: bW9tby13aWRnZXQtZGVzaw==\r\nSec-WebSocket-Version: 13\r\n\r\n"
    );
    s.write_all(req.as_bytes()).ok()?;
    // read the reply headers
    let mut head = Vec::new();
    let mut b = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") && head.len() < 4096 {
        if s.read(&mut b).ok()? == 0 {
            return None;
        }
        head.push(b[0]);
    }
    if !head.starts_with(b"HTTP/1.1 101") {
        return None;
    }
    s.set_read_timeout(Some(Duration::from_millis(30))).ok()?;
    Some(s)
}

/// one masked text frame (clients must mask)
fn write_text(s: &mut TcpStream, text: &str) -> std::io::Result<()> {
    let data = text.as_bytes();
    let mut f = Vec::with_capacity(data.len() + 14);
    f.push(0x81);
    if data.len() < 126 {
        f.push(0x80 | data.len() as u8);
    } else {
        f.push(0x80 | 126);
        f.extend_from_slice(&(data.len().min(65535) as u16).to_be_bytes());
    }
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0x5eed);
    let mask = seed.to_le_bytes();
    f.extend_from_slice(&mask);
    f.extend(data.iter().take(65535).enumerate().map(|(i, c)| c ^ mask[i % 4]));
    s.write_all(&f)
}

/// throw away Momo's little {"ok":true} answers so they never pile up
fn drain(s: &mut TcpStream) {
    let mut buf = [0u8; 512];
    while let Ok(n) = s.read(&mut buf) {
        if n == 0 {
            break;
        }
    }
}

/// Listens for Momo's notes and reminders and shows them in the island (started once).
pub fn listen(app: &tauri::AppHandle) {
    static ON: AtomicBool = AtomicBool::new(false);
    if ON.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    let _ = std::thread::Builder::new().name("momo-notes".into()).spawn(move || loop {
        if let Some(mut s) = connect() {
            // Momo pings every 25 s: a minute of silence means he is gone
            let _ = s.set_read_timeout(Some(Duration::from_secs(60)));
            if write_text(&mut s, r#"{"event":"subscribe"}"#).is_ok() {
                while let Some(text) = read_text(&mut s) {
                    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { continue };
                    // you asked him how the PC is, or said yes to closing something
                    #[cfg(windows)]
                    if v["check"] == true || v["close"].is_array() {
                        let app = app.clone();
                        std::thread::spawn(move || crate::background::for_momo(&app, &v));
                        continue;
                    }
                    // you asked him for something the Hub knows how to do
                    #[cfg(windows)]
                    if v["do"].is_string() {
                        let app = app.clone();
                        std::thread::spawn(move || crate::momo_do::handle(&app, &v));
                        continue;
                    }
                    let Some(n) = v.get("island") else { continue };
                    let title = n["title"].as_str().unwrap_or("Momo");
                    let body = n["body"].as_str().unwrap_or("");
                    // Momo says it himself: he peeks out of the island
                    #[cfg(windows)]
                    crate::native_bar::momo_toast(title, body);
                }
            }
        }
        std::thread::sleep(Duration::from_secs(10));
    });
}

/// the next text message from Momo (pings skipped); None when the connection ends
fn read_text(s: &mut TcpStream) -> Option<String> {
    loop {
        let mut h = [0u8; 2];
        s.read_exact(&mut h).ok()?;
        let op = h[0] & 0x0f;
        let mut len = (h[1] & 0x7f) as u64;
        if len == 126 {
            let mut b = [0u8; 2];
            s.read_exact(&mut b).ok()?;
            len = u16::from_be_bytes(b) as u64;
        } else if len == 127 {
            let mut b = [0u8; 8];
            s.read_exact(&mut b).ok()?;
            len = u64::from_be_bytes(b);
        }
        if len > 1 << 20 {
            return None;
        }
        let mut mask = [0u8; 4];
        if h[1] & 0x80 != 0 {
            s.read_exact(&mut mask).ok()?;
        }
        let mut data = vec![0u8; len as usize];
        s.read_exact(&mut data).ok()?;
        if h[1] & 0x80 != 0 {
            data.iter_mut().enumerate().for_each(|(i, c)| *c ^= mask[i % 4]);
        }
        match op {
            0x1 => return String::from_utf8(data).ok(),
            0x8 => return None,
            _ => {} // ping, pong
        }
    }
}
