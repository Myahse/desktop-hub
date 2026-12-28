//! Momo the assistant: he keeps notes and reminders, answers you in the chat bubble, and
//! (when you let him) looks every few minutes at what you are doing to pick out plans, dates,
//! to-dos and things to remember. All of it with his own small model, inside him (mind.rs).
//!
//! Light by design: one background thread at background priority, that only looks while you
//! are at the computer, never while a game, a video or anything full screen is in front, and
//! only asks the model when something new with a date or a plan in it showed up.

use crate::notes::{self, Note, Store};
use crate::{mind, talk};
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
    /// something to do with your files: off he goes (true: asked from the island)
    Job(crate::tasks::Job, bool),
    /// a short line for Desktop Hub's island: title, body, icon
    Island(String, String, String),
    /// a little scene of his (fx.rs)
    Scene(&'static str),
    /// his bubble goes away for a moment: he takes a picture of the screen
    Smile,
}

static STORE: OnceLock<Mutex<Store>> = OnceLock::new();
static TX: OnceLock<Mutex<Sender<Said>>> = OnceLock::new();
/// set by the window thread every frame
pub static BUSY: AtomicBool = AtomicBool::new(false);
pub static IDLE_SECS: AtomicU32 = AtomicU32::new(0);
pub static CHAT_OPEN: AtomicBool = AtomicBool::new(false);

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
        if !watching() || BUSY.load(Ordering::Relaxed) || !active {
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

/// Picks the plans out of this text: the lines that name a moment still to come and read like
/// an appointment, a deadline or something to do. At most 3.
pub fn extract(text: &str) {
    let screen = text.starts_with("[Screen");
    let source = if screen { "screen" } else { text.get(1..).and_then(|t| t.split(']').next()).unwrap_or("message") };
    let mut kept = 0;
    for line in text.lines().map(|l| l.trim().rsplit_once(']').map_or(l.trim(), |x| x.1.trim())) {
        let n = line.chars().count();
        if !(8..=160).contains(&n) || !crate::eyes::hinted(line) {
            continue;
        }
        let Some(r) = mind::read(line) else { continue };
        // (a screen is full of other things)
        if !matches!(&*r.want, "plan" | "remind") || r.sure < if screen { 0.9 } else { 0.75 } {
            continue;
        }
        let Some(when) = talk::when(&r) else { continue };
        if screen && !talk::personal(line) {
            continue;
        }
        let Some(n) = store().add(line, "event", Some(notes::fmt(when)), source) else { continue };
        say(Said::Noted(n));
        kept += 1;
        if kept == 3 {
            break;
        }
    }
}

/// You said something in the chat bubble: he answers (on a worker thread).
pub fn ask(history: Vec<(String, String)>, island: bool) {
    std::thread::spawn(move || {
        let asked = history.iter().rev().find(|(r, _)| r == "user").map(|(_, t)| t.clone()).unwrap_or_default();
        // his question about the apps in the background
        if let Some(t) = crate::care::quick(&asked) {
            return say(Said::Reply(t, island));
        }
        // "yes", "the second one", "stop", "undo": no need to think
        if let Some(h) = crate::tasks::quick(&asked) {
            return did(h, island);
        }
        // the sound, a timer, a picture of the screen...
        if let Some(d) = crate::deeds::read(&asked) {
            let r = crate::deeds::act(d, crate::tasks::in_french(&asked), &|| say(Said::Smile));
            if island {
                // the island shows only the start: a question he put there wasn't seen
                crate::care::forget();
            }
            say(Said::Reply(r.text, island));
            return say(Said::Scene(r.scene));
        }
        // his own model reads the sentence
        let fr = talk::french(&asked);
        let Some(r) = mind::read(&asked) else { return say(Said::Reply("\u{1F43E}".into(), island)) };
        let h = crate::tasks::plan(&asked, &r);
        if !matches!(h, crate::tasks::Heard::NotMine) {
            return did(h, island);
        }
        // the sound, a timer..., said another way
        if let Some(d) = crate::deeds::from(&r, &asked) {
            let d = crate::deeds::act(d, fr, &|| say(Said::Smile));
            if island {
                crate::care::forget();
            }
            say(Said::Reply(d.text, island));
            return say(Said::Scene(d.scene));
        }
        let (text, scene) = match &*r.want {
            // ("don't delete it", whatever he took it for)
            _ if talk::refuses(&crate::hands::plain(&asked)) => (talk::which("", &asked, fr), None),
            _ if r.sure < 0.5 => talk::chat("", &asked, fr).unwrap_or_else(|| (talk::unknown(fr), None)),
            "remind" | "note" => (talk::keep(&r, fr), None),
            w @ ("move" | "copy" | "zip" | "unzip" | "rename" | "delete" | "open" | "find" | "new_folder" | "tidy") => (talk::which(w, &asked, fr), None),
            // (an appointment without a moment is just talk)
            "plan" if talk::when(&r).is_some() => (talk::keep(&r, fr), None),
            "notes" => (talk::listing(&asked, fr), None),
            "note_done" => (talk::done(&r, fr), None),
            w => talk::chat(w, &asked, fr).unwrap_or_else(|| (talk::unknown(fr), None)),
        };
        say(Said::Reply(text, island));
        if let Some(s) = scene {
            say(Said::Scene(s));
        }
    });
}

/// What came of something he was asked to do.
fn did(h: crate::tasks::Heard, island: bool) {
    match h {
        crate::tasks::Heard::Say(t) => {
            let starts = |v: &[&str]| v.iter().any(|s| t.starts_with(s));
            let scene = if starts(&["\u{2713} Undone", "\u{2713} Annulé"]) {
                Some("magic")
            } else if starts(&["Opening ", "J'ouvre "]) {
                Some("launch")
            } else {
                None
            };
            say(Said::Reply(t, island));
            if let Some(s) = scene {
                say(Said::Scene(s));
            }
        }
        crate::tasks::Heard::Go(job, t) => {
            say(Said::Reply(t, island));
            say(Said::Job(job, island));
        }
        crate::tasks::Heard::NotMine => {}
    }
}

/// "note" from the island: one note out of a line like "call Sam tomorrow 6pm". Tells the
/// island what was kept.
pub fn quick_note(text: String) {
    std::thread::spawn(move || {
        let text = text.trim().to_string();
        if text.is_empty() {
            return;
        }
        let r = mind::read(&text);
        let when = r.as_ref().and_then(talk::when);
        let what = match &r {
            Some(r) if matches!(&*r.want, "remind" | "note") && !r.whole('X').is_empty() => r.whole('X'),
            Some(r) if when.is_some() && r.without('W').chars().count() > 2 => r.without('W'),
            _ => text.clone(),
        };
        let kind = if when.is_some() { "reminder" } else { "remember" };
        let added = store().add(&what, kind, when.map(notes::fmt), "island");
        match added {
            Some(n) => say(Said::Noted(n)),
            None => say(Said::Island("Momo".into(), format!("I already have that: {what}"), "note".into())),
        }
    });
}
