//! Local WebSocket so other apps (widget_desktop first) can talk to Momo.
//!
//! Listens on ws://127.0.0.1:47321 only (never the network). Each text message is one JSON
//! object: {"event": "wave"} ... see README.md for the list. Momo answers {"ok": true}
//! or {"ok": false, "error": "..."}.

use serde::Deserialize;
use std::net::TcpListener;
use std::sync::mpsc::Sender;
use tungstenite::{accept, Message};

pub const PORT: u16 = 47321;

#[derive(Deserialize, Debug, Clone)]
pub struct Event {
    pub event: String,
    /// screen x for "walk_to"
    #[serde(default)]
    pub x: Option<f32>,
}

pub const KNOWN: &[&str] = &["ping", "wave", "hello", "notify", "happy", "jump", "dance", "sleep", "hide", "open_folder", "guitar", "glasses", "music", "eat", "coffee", "walk_to", "game_start", "game_over", "usb", "download_done", "new_song", "drop", "quit"];

pub fn start(tx: Sender<Event>) {
    std::thread::spawn(move || {
        let listener = match TcpListener::bind(("127.0.0.1", PORT)) {
            Ok(l) => l,
            Err(e) => {
                eprintln!("momo-pet: websocket port {PORT} busy: {e}");
                return;
            }
        };
        for stream in listener.incoming().flatten() {
            let tx = tx.clone();
            std::thread::spawn(move || {
                let Ok(mut ws) = accept(stream) else { return };
                while let Ok(msg) = ws.read() {
                    let reply = match msg {
                        Message::Text(t) => match serde_json::from_str::<Event>(&t) {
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
