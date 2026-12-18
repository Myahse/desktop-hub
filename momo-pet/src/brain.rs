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
    /// his answer, and the notes it made; true: it was asked from the island (send it there)
    Reply(String, bool),
    /// a short line for Desktop Hub's island: title, body, icon
    Island(String, String, String),
    /// the brain setup says something in his bubble
    Setup(String),
    /// the brain setup's progress, under the bubble ("" when it's done)
    SetupHint(String),
}

pub fn say_setup(text: &str) {
    say(Said::Setup(text.to_string()));
}

pub fn setup_hint(text: &str) {
    say(Said::SetupHint(text.to_string()));
}

pub fn island(title: &str, body: &str, icon: &str) {
    say(Said::Island(title.into(), body.into(), icon.into()));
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

/// Where his answers go (the window thread), without the watcher (for --selftest).
pub fn connect(tx: Sender<Said>) {
    let _ = TX.set(Mutex::new(tx));
}

/// Starts the watcher thread.
pub fn start(tx: Sender<Said>) {
    connect(tx);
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
pub fn extract(text: &str) {
    let (model, known) = {
        let s = store();
        (s.model.clone(), s.listing(25))
    };
    let Ok(model) = ollama::pick(model.as_deref()) else { return };
    let system = format!(
        "You help the user by reading bits of their screen and their new chat and email messages, and picking out ONLY what is worth keeping: \
         plans, appointments, meetings, deadlines, events with a day or a time, things the user said they would do or was asked to do, \
         and facts they will clearly need later. Ignore menus, buttons, ads, news, code, prices, and anything vague or already done. \
         Never keep passwords, codes, card or bank numbers or other secrets.\n\
         Now it is {}. Calendar: {}. Use this calendar for day names; do not count days yourself. \
         Write \"when\" as \"YYYY-MM-DD HH:MM\" (local time, 24 h); a day without a time: 09:00; no day: empty.\n\
         Write each note as the user's own short to-do or agenda line, in the SAME language as the message, naming the person: \
         e.g. \"Dinner with Sam at Luigi's\", \"Appeler Maman\", \"Bring the slides to the project review (Anna)\". \
         Answer with JSON only: {{\"items\":[{{\"kind\":\"event|todo|remember\",\"text\":\"...\",\"when\":\"...\"}}]}}. \
         Most of the time there is nothing worth keeping: then answer {{\"items\":[]}}. At most 3 items. Do not repeat what is already noted.",
        notes::now_line(),
        notes::week()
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
pub fn ask(history: Vec<(String, String)>, island: bool) {
    std::thread::spawn(move || {
        let (chosen, listing) = {
            let s = store();
            (s.model.clone(), s.listing(30))
        };
        // his brain is installed but asleep: wake it quietly first
        if ollama::models().is_err() && crate::setup::installed() {
            setup_hint("waking up my brain\u{2026}");
            crate::setup::wake();
            setup_hint("");
        }
        let model = match ollama::pick(chosen.as_deref()) {
            Ok(m) => m,
            // no brain yet (or Ollama asleep): he offers to set it up himself
            Err(_) => return say(Said::Reply(crate::setup::offer(), island)),
        };
        let system = format!(
            "You are Momo, a small, warm, slightly playful red panda who lives on the user's Windows desktop and is their personal assistant. \
             Everything runs on their own PC. Answer briefly (one to three short sentences), in the user's language, kindly and plainly.\n\
             Now it is {}. Calendar: {}. Use this calendar for day names; do not count days yourself.\n\n\
             Your notes and reminders (id, kind, text, time):\n{}\n\n\
             Only when the user ASKS you to remember, note or remind something, end your answer with one line per new note:\n\
             NOTE: <the thing itself, short> | <YYYY-MM-DD HH:MM, or nothing when there is no time>\n\
             Only when the user says a note is done, cancelled or should be removed, end with: DONE: <its id>\n\
             Example: user \"remind me to call Sam tomorrow at 6pm\" -> \"Sure, I'll remind you!\" then NOTE: Call Sam | <tomorrow's date> 18:00\n\
             Example: user \"what's on tomorrow?\" -> just answer from your notes, no NOTE line.\n\
             Never invent notes; never put ids, kinds or the word Reminder in a NOTE.\n\
             The notes above are your memory: when the user asks about something already there, say you already have it (and when) instead of noting it again.",
            notes::now_line(),
            notes::week(),
            if listing.is_empty() { "(none yet)".into() } else { listing }
        );
        let mut msgs = vec![("system".to_string(), system)];
        let asked = history.iter().rev().find(|(r, _)| r == "user").map(|(_, t)| t.clone()).unwrap_or_default();
        let skip = history.len().saturating_sub(16);
        msgs.extend(history.into_iter().skip(skip));
        THINKING.store(true, Ordering::Relaxed);
        let r = ollama::chat(&model, &msgs, false, Duration::from_secs(180));
        THINKING.store(false, Ordering::Relaxed);
        let text = match r {
            Ok(t) => t,
            Err(e) => return say(Said::Reply(format!("Hmm, my brain hiccupped ({e}). Try again?"), island)),
        };
        // pull out the NOTE: / DONE: lines
        let mut said = Vec::new();
        let mut extra = Vec::new();
        // the model sometimes writes them at the end of a sentence: split them off wherever they are
        let mut parts: Vec<String> = Vec::new();
        for line in text.lines() {
            let mut rest = line.to_string();
            loop {
                let cut = [rest.find("NOTE:"), rest.find("DONE:")].into_iter().flatten().filter(|i| *i > 0).min();
                match cut {
                    Some(i) => {
                        let tail = rest.split_off(i);
                        parts.push(std::mem::replace(&mut rest, tail));
                    }
                    None => break,
                }
            }
            parts.push(rest);
        }
        for line in &parts {
            let line = line.as_str();
            let l = line.trim().trim_start_matches(['*', '-', ' ']);
            let upper = l.to_uppercase();
            if upper.starts_with("NOTE:") {
                let rest = l[5..].trim();
                let (t, when) = match rest.split_once('|') {
                    Some((t, w)) => (t.trim(), Some(w.trim().to_string()).filter(|w| !w.is_empty())),
                    None => (rest, None),
                };
                let kind = if when.is_some() { "reminder" } else { "remember" };
                let junk = t.contains('#') || ["reminder", "event", "note", "todo", "remember"].iter().any(|w| t.to_lowercase().starts_with(w) && t.split_whitespace().count() <= 3);
                if junk {
                    continue;
                }
                if let Some(n) = store().add(t, kind, when, "chat") {
                    extra.push(match &n.due {
                        Some(d) => format!("\u{2713} Noted: {} \u{2014} I'll remind you {}.", n.text, notes::nice(d)),
                        None => format!("\u{2713} Noted: {}", n.text),
                    });
                }
            } else if upper.starts_with("DONE:") {
                let id: String = l[5..].chars().take_while(|c| !c.is_alphabetic()).filter(|c| c.is_ascii_digit()).collect();
                if let Some(t) = id.parse().ok().and_then(|id| store().finish(id)) {
                    extra.push(format!("\u{2713} Done: {t}"));
                }
            } else {
                said.push(line.trim_end());
            }
        }
        let noted = !extra.is_empty();
        let mut out = said.join("\n").trim().to_string();
        for e in extra {
            out.push_str("\r\n");
            out.push_str(&e);
        }
        let mut out = out.trim().to_string();
        if out.is_empty() {
            out = "\u{1F43E}".into();
        }
        say(Said::Reply(out.clone(), island));
        // He said yes to keeping something but wrote no note: pull it out of the exchange,
        // so a "Sure, I'll remind you!" is never forgotten.
        if !noted && asks_to_keep(&asked) && agrees(&out) {
            extract(&format!("[Chat] The user asked Momo: {asked}\nMomo agreed: {out}\nKeep exactly what the user asked to be reminded of or to remember."));
        }
    });
}

/// The user asks him to remember, note or remind something.
fn asks_to_keep(text: &str) -> bool {
    const WORDS: [&str; 24] = [
        "remind", "remember", "don't forget", "dont forget", "note", "tell me when", "wake me", "alert me", "let me know", "keep in mind",
        "rappel", "souviens", "n'oublie", "noublie", "préviens", "previens", "dis-moi", "retiens",
        "recuérdame", "recuerdame", "erinner", "ذكرني", "تذكر", "لا تنس",
    ];
    let l = text.to_lowercase();
    WORDS.iter().any(|w| l.contains(w))
}

/// His answer says yes.
fn agrees(text: &str) -> bool {
    const WORDS: [&str; 22] = [
        "yes", "sure", "ok", "okay", "i'll", "i will", "got it", "of course", "noted", "will do", "consider it",
        "oui", "d'accord", "bien sûr", "je vais", "je te", "c'est noté", "sí", "claro", "ja", "نعم", "حسنا",
    ];
    let l = text.to_lowercase();
    WORDS.iter().any(|w| l.contains(w))
}

/// "note" from the island: one note out of a line like "call Sam tomorrow 6pm" (the model reads
/// the time); without a model the line is kept as it is. Tells the island what was kept.
pub fn quick_note(text: String) {
    std::thread::spawn(move || {
        let text = text.trim().to_string();
        if text.is_empty() {
            return;
        }
        let model = store().model.clone();
        let mut note = (text.clone(), None::<String>);
        if let Ok(model) = ollama::pick(model.as_deref()) {
            let system = format!(
                "Turn the user's line into one note for their agenda. Now it is {}. Calendar: {}. Use this calendar for day names. \
                 Answer with JSON only: {{\"text\":\"the thing itself, short, same language, without the time words\",\"when\":\"YYYY-MM-DD HH:MM (24 h, local) or empty when no day or time is given\"}}. \
                 A day without a time: 09:00. A time without a day: today, or tomorrow if that time has passed.",
                notes::now_line(),
                notes::week()
            );
            THINKING.store(true, Ordering::Relaxed);
            let r = ollama::chat(&model, &[("system".into(), system), ("user".into(), text.clone())], true, Duration::from_secs(120));
            THINKING.store(false, Ordering::Relaxed);
            if let Some(v) = r.ok().and_then(|r| serde_json::from_str::<serde_json::Value>(&r).ok()) {
                if let Some(t) = v["text"].as_str().filter(|t| t.trim().len() >= 2) {
                    note.0 = t.trim().to_string();
                }
                note.1 = v["when"].as_str().filter(|w| notes::parse(w).is_some()).map(String::from);
            }
        }
        let kind = if note.1.is_some() { "reminder" } else { "remember" };
        let added = store().add(&note.0, kind, note.1, "island");
        match added {
            Some(n) => say(Said::Noted(n)),
            None => say(Said::Island("Momo".into(), format!("I already have that: {}", note.0), "note".into())),
        }
    });
}
