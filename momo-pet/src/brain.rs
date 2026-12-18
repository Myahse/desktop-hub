//! Momo the assistant: he keeps notes and reminders, answers you in the chat bubble, and
//! (when you let him) looks every few minutes at what you are doing to pick out plans, dates,
//! to-dos and things to remember. All of it with a model in Ollama on this PC.
//!
//! Light by design: one background thread at background priority, that only looks while you
//! are at the computer, never while a game, a video or anything full screen is in front, and
//! only asks the model when something new with a date or a plan in it showed up.

use crate::notes::{self, Note, Store};
use crate::ollama;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// What the brain tells the window thread.
pub enum Said {
    /// he wrote a note by himself (from the screen or a message)
    Noted(Note),
    /// his answer in the chat, and the notes it made
    Reply(String),
}

static STORE: OnceLock<Mutex<Store>> = OnceLock::new();
static TX: OnceLock<Mutex<Sender<Said>>> = OnceLock::new();
/// set by the window thread every frame
pub static BUSY: AtomicBool = AtomicBool::new(false);
pub static IDLE_SECS: AtomicU32 = AtomicU32::new(0);
pub static CHAT_OPEN: AtomicBool = AtomicBool::new(false);
static THINKING: AtomicBool = AtomicBool::new(false);

pub fn store() -> std::sync::MutexGuard<'static, Store> {
    STORE.get_or_init(|| Mutex::new(Store::load())).lock().unwrap_or_else(|e| e.into_inner())
}

fn say(s: Said) {
    if let Some(tx) = TX.get() {
        if let Ok(tx) = tx.lock() {
            let _ = tx.send(s);
        }
    }
}

pub fn watching() -> bool {
    store().watch
}

pub fn set_watching(on: bool) {
    let mut s = store();
    s.watch = on;
    s.save();
}

/// Starts the watcher thread.
pub fn start(tx: Sender<Said>) {
    let _ = TX.set(Mutex::new(tx));
    drop(store());
    let _ = std::thread::Builder::new().name("momo-eyes".into()).spawn(watch_loop);
}

fn watch_loop() {
    unsafe {
        use windows::Win32::System::Threading::*;
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN);
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    }
    let mut eyes = crate::eyes::Eyes::new();
    // first look a minute after he starts; messages every minute, the screen every 3 minutes
    let mut next_msgs = Instant::now() + Duration::from_secs(45);
    let mut next_screen = Instant::now() + Duration::from_secs(70);
    let mut pending: Vec<String> = Vec::new();
    loop {
        std::thread::sleep(Duration::from_secs(5));
        let active = IDLE_SECS.load(Ordering::Relaxed) < 90;
        if !watching() || BUSY.load(Ordering::Relaxed) || !active || THINKING.load(Ordering::Relaxed) {
            continue;
        }
        let now = Instant::now();
        if now >= next_msgs {
            next_msgs = now + Duration::from_secs(60);
            pending.extend(eyes.messages().into_iter().filter(|m| crate::eyes::hinted(m)));
        }
        if now >= next_screen && !CHAT_OPEN.load(Ordering::Relaxed) {
            next_screen = now + Duration::from_secs(180);
            if crate::eyes::fullscreen(unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() }) {
                continue;
            }
            if let Some((title, text)) = eyes.screen() {
                pending.push(format!("[Screen: {title}]\n{text}"));
            }
        }
        if pending.is_empty() {
            continue;
        }
        let batch = std::mem::take(&mut pending).join("\n\n");
        extract(&batch);
    }
}

/// Asks the model for the plans, dates, to-dos and facts worth keeping in this text.
fn extract(text: &str) {
    let (model, known) = {
        let s = store();
        (s.model.clone(), s.listing(25))
    };
    let Ok(model) = ollama::pick(model.as_deref()) else { return };
    let system = format!(
        "You help the user by reading bits of their screen and their new chat and email messages, and picking out ONLY what is worth keeping: \
         plans, appointments, meetings, deadlines, events with a day or a time, things the user said they would do or was asked to do, \
         and facts they will clearly need later. Ignore menus, buttons, ads, news, code, prices, and anything vague or already done. \
         Never keep passwords, codes, card or bank numbers or other secrets. \
         Now it is {}. Turn relative days and times (tomorrow, Friday, tonight, at 8) into \"YYYY-MM-DD HH:MM\" (local time); no time given: leave the time 09:00. \
         Answer with JSON only: {{\"items\":[{{\"kind\":\"event|todo|remember\",\"text\":\"a short note, max 14 words, in the language of the text, saying who/what\",\"when\":\"YYYY-MM-DD HH:MM or empty\"}}]}}. \
         Most of the time there is nothing worth keeping: then answer {{\"items\":[]}}. At most 3 items. Do not repeat what is already noted.",
        notes::now_line()
    );
    let user = format!("Already noted:\n{}\n\nNew text:\n{}", if known.is_empty() { "(nothing)".into() } else { known }, text);
    THINKING.store(true, Ordering::Relaxed);
    let r = ollama::chat(&model, &[("system".into(), system), ("user".into(), user)], true, Duration::from_secs(120));
    THINKING.store(false, Ordering::Relaxed);
    let Ok(r) = r else { return };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&r) else { return };
    let source = if text.starts_with("[Screen") { "screen" } else { text.get(1..).and_then(|t| t.split(']').next()).unwrap_or("message") };
    for it in v["items"].as_array().into_iter().flatten().take(3) {
        let Some(t) = it["text"].as_str() else { continue };
        let when = it["when"].as_str().filter(|w| !w.trim().is_empty()).map(String::from);
        // a date in the past is no plan
        if when.as_deref().and_then(notes::parse).is_some_and(|w| w < notes::now() - 60) {
            continue;
        }
        let kind = it["kind"].as_str().unwrap_or("remember");
        let added = store().add(t, kind, when, source);
        if let Some(n) = added {
            say(Said::Noted(n));
        }
    }
}

/// You said something in the chat bubble: he answers (on a worker thread).
pub fn ask(history: Vec<(String, String)>) {
    std::thread::spawn(move || {
        let (chosen, listing) = {
            let s = store();
            (s.model.clone(), s.listing(30))
        };
        let model = match ollama::pick(chosen.as_deref()) {
            Ok(m) => m,
            Err(e) if e.contains("not running") => {
                return say(Said::Reply("I can't reach my brain: Ollama isn't running. Start Ollama and talk to me again!".into()))
            }
            Err(_) => {
                return say(Said::Reply(
                    "I don't have a brain yet: no model is installed in Ollama. Once one is (for example `ollama pull qwen3:4b`), I can chat, take notes and remind you.".into(),
                ))
            }
        };
        let system = format!(
            "You are Momo, a small, warm, slightly playful red panda who lives on the user's Windows desktop and is their personal assistant. \
             Everything runs on their own PC. Answer briefly (one to three short sentences), in the user's language, kindly and plainly. \
             Now it is {}.\n\nYour notes and reminders (id, kind, text, time):\n{}\n\n\
             When the user asks you to remember something, to note something or to remind them, add one line at the very end: \
             NOTE: <short note> | <YYYY-MM-DD HH:MM, or empty when there is no time>. \
             When the user says a note is done or should be removed, add a line: DONE: <id>. \
             Only use these lines when asked; never invent notes. If asked what is planned, read from your notes.",
            notes::now_line(),
            if listing.is_empty() { "(none yet)".into() } else { listing }
        );
        let mut msgs = vec![("system".to_string(), system)];
        let skip = history.len().saturating_sub(12);
        msgs.extend(history.into_iter().skip(skip));
        THINKING.store(true, Ordering::Relaxed);
        let r = ollama::chat(&model, &msgs, false, Duration::from_secs(180));
        THINKING.store(false, Ordering::Relaxed);
        let text = match r {
            Ok(t) => t,
            Err(e) => return say(Said::Reply(format!("Hmm, my brain hiccupped ({e}). Try again?"))),
        };
        // pull out the NOTE: / DONE: lines
        let mut said = Vec::new();
        let mut extra = Vec::new();
        for line in text.lines() {
            let l = line.trim().trim_start_matches(['*', '-', ' ']);
            let upper = l.to_uppercase();
            if upper.starts_with("NOTE:") {
                let rest = l[5..].trim();
                let (t, when) = match rest.split_once('|') {
                    Some((t, w)) => (t.trim(), Some(w.trim().to_string()).filter(|w| !w.is_empty())),
                    None => (rest, None),
                };
                let kind = if when.is_some() { "reminder" } else { "remember" };
                if let Some(n) = store().add(t, kind, when, "chat") {
                    extra.push(match &n.due {
                        Some(d) => format!("\u{2713} Noted: {} \u{2014} I'll remind you {}.", n.text, notes::nice(d)),
                        None => format!("\u{2713} Noted: {}", n.text),
                    });
                }
            } else if upper.starts_with("DONE:") {
                let id: String = l[5..].chars().filter(|c| c.is_ascii_digit()).collect();
                if let Some(t) = id.parse().ok().and_then(|id| store().finish(id)) {
                    extra.push(format!("\u{2713} Done: {t}"));
                }
            } else {
                said.push(line);
            }
        }
        let mut out = said.join("\n").trim().to_string();
        for e in extra {
            out.push_str("\r\n");
            out.push_str(&e);
        }
        if out.is_empty() {
            out = "\u{1F43E}".into();
        }
        say(Said::Reply(out));
    });
}
