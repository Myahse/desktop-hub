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

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::mpsc::{channel, Sender};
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
