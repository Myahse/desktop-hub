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

/// What came of one thing you said.
#[derive(PartialEq)]
enum Step {
    Done,
    /// an errand: it goes on by itself
    Off,
    /// only talk, or an answer to a question of his
    Talk,
    /// he didn't get it
    Lost,
}

/// Orders of the same sentence still to do, while he waits for an answer of yours.
static REST: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// Counts what you say: a new order ends an older list of them.
static TURN: AtomicU32 = AtomicU32::new(0);

fn rest() -> std::sync::MutexGuard<'static, Vec<String>> {
    REST.lock().unwrap_or_else(|e| e.into_inner())
}

/// You said something in the chat bubble: he answers (on a worker thread).
pub fn ask(history: Vec<(String, String)>, island: bool) {
    let turn = TURN.fetch_add(1, Ordering::SeqCst) + 1;
    std::thread::spawn(move || {
        let asked = history.iter().rev().find(|(r, _)| r == "user").map(|(_, t)| t.clone()).unwrap_or_default();
        let fr = crate::tasks::in_french(&asked) || talk::french(&asked);
        // an answer to his question comes first, then what is left of the sentence before it
        let left = std::mem::take(&mut *rest());
        if crate::care::waiting() || crate::tasks::waiting() {
            let had = !crate::care::waiting();
            if let Some(h) = crate::care::quick(&asked).map(crate::tasks::Heard::Say).or_else(|| crate::tasks::quick(&asked)) {
                let off = matches!(h, crate::tasks::Heard::Go(..));
                let no = crate::tasks::is_no(&crate::hands::plain(&asked));
                did(h, island);
                if had && !no {
                    run(left, turn, island, off);
                }
                return;
            }
        }
        // something he brought up by himself
        if let Some(t) = crate::helps::quick(&asked) {
            return say(Said::Reply(t, island));
        }
        if let Some(t) = crate::order::taught(&asked, fr) {
            return say(Said::Reply(t, island));
        }
        let meant = crate::order::meant(&asked);
        let v = crate::order::split(&meant);
        let known = v.len() > 1 || meant != asked;
        let last = run(v, turn, island, false);
        match last {
            Step::Lost => crate::order::missed(&asked),
            // you said it another way: shall he remember the first one?
            Step::Done | Step::Off if !known && !island && !crate::tasks::waiting() => {
                if let Some(old) = crate::order::same_as_missed(&asked) {
                    if last == Step::Off && !settled(turn) {
                        return;
                    }
                    say(Said::Reply(crate::tasks::asks_to_learn(old, asked, fr), island));
                }
            }
            _ => {}
        }
    });
}

/// Waits for his errand to end. False: it went wrong, or you said something else meanwhile.
fn settled(turn: u32) -> bool {
    for _ in 0..3000 {
        if TURN.load(Ordering::SeqCst) != turn {
            return false;
        }
        if !crate::tasks::BUSY.load(Ordering::SeqCst) {
            // (his "done" is said first)
            std::thread::sleep(std::time::Duration::from_millis(400));
            return crate::tasks::WELL.load(Ordering::SeqCst);
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    false
}

/// One order after the other; it ends at the first that fails, or waits at a question of his.
fn run(orders: Vec<String>, turn: u32, island: bool, mut off: bool) -> Step {
    let mut last = Step::Talk;
    let mut left = std::collections::VecDeque::from(orders);
    while let Some(o) = left.pop_front() {
        if off && !settled(turn) {
            break;
        }
        crate::tasks::WELL.store(true, Ordering::SeqCst);
        last = one(&o, island);
        off = last == Step::Off;
        // (what comes after it may need it)
        if last == Step::Lost || (!off && !crate::tasks::WELL.load(Ordering::SeqCst)) {
            break;
        }
        if crate::tasks::waiting() {
            if TURN.load(Ordering::SeqCst) == turn {
                *rest() = left.into();
            }
            break;
        }
    }
    last
}

/// One thing you said.
fn one(asked: &str, island: bool) -> Step {
    // his question about the apps in the background
    if let Some(t) = crate::care::quick(asked) {
        say(Said::Reply(t, island));
        return Step::Talk;
    }
    // "yes", "the second one", "stop", "undo": no need to think
    if let Some(h) = crate::tasks::quick(asked) {
        did(h, island);
        return Step::Talk;
    }
    let act = |d, fr| {
        let r = crate::deeds::act(d, fr, &|| say(Said::Smile));
        if island {
            // the island shows only the start: a question he put there wasn't seen
            crate::care::forget();
        }
        say(Said::Reply(r.text, island));
        say(Said::Scene(r.scene));
        Step::Done
    };
    let fr = talk::french(asked);
    // an alarm, what comes back every day; what he knows, or works out by himself
    if let Some(t) = talk::rings(asked, fr).or_else(|| how(asked, fr)).or_else(|| crate::knows::answer(asked, fr)) {
        crate::order::understood(asked, None);
        say(Said::Reply(t, island));
        return Step::Talk;
    }
    // the sound, a timer, a picture of the screen...
    if let Some(d) = crate::deeds::read(asked) {
        crate::order::understood(asked, None);
        return act(d, crate::tasks::in_french(asked));
    }
    // his own model reads the sentence
    let Some(r) = mind::read(asked) else {
        say(Said::Reply("\u{1F43E}".into(), island));
        return Step::Talk;
    };
    // not sure: maybe he knows it in other words
    let again = (r.sure < 0.6).then(|| talk::plainer(asked)).flatten().and_then(|p| mind::read(&p).map(|r| (p, r))).filter(|x| x.1.sure >= 0.6 && matches!(&*x.1.want, "remind" | "note"));
    let (asked, r) = match &again {
        Some((p, r)) => (p.as_str(), r.clone()),
        None => (asked, r),
    };
    let h = crate::tasks::plan(asked, &r);
    if !matches!(h, crate::tasks::Heard::NotMine) {
        crate::order::understood(asked, Some(&r));
        let off = matches!(h, crate::tasks::Heard::Go(..));
        did(h, island);
        return if off { Step::Off } else { Step::Done };
    }
    // the sound, a timer..., said another way
    if let Some(d) = crate::deeds::from(&r, asked) {
        crate::order::understood(asked, Some(&r));
        return act(d, fr);
    }
    // an app, the web, the PC itself
    if let Some(p) = crate::pc::from(&r, asked, fr) {
        crate::order::understood(asked, Some(&r));
        did(
            match p {
                crate::pc::Said::Now(t) => crate::tasks::Heard::Say(t),
                crate::pc::Said::Ask(p, q) => crate::tasks::asks(p, q, fr),
            },
            island,
        );
        return Step::Done;
    }
    let refused = talk::refuses(&crate::hands::plain(asked));
    let mut step = Step::Talk;
    let lost = std::cell::Cell::new(false);
    let give_up = || {
        lost.set(true);
        // a question about the world: the web knows, if you like
        let web = crate::knows::question(asked) && !crate::knows::yours(asked);
        match web.then(|| crate::tasks::asks(crate::pc::Pc::Web(asked.trim().trim_end_matches('?').trim().into(), false), if fr { "Ça, je ne le sais pas. Je cherche sur internet ?" } else { "That I don't know. Shall I look it up on the web?" }.into(), fr)) {
            Some(crate::tasks::Heard::Say(t)) => (t, None),
            _ => (talk::unknown(fr), None),
        }
    };
    let (text, scene) = match &*r.want {
        // ("don't delete it", whatever he took it for)
        _ if refused => (talk::which("", asked, fr), None),
        _ if r.sure < 0.5 => talk::chat("", asked, fr).unwrap_or_else(&give_up),
        "remind" | "note" => (talk::keep(&r, fr), None),
        w @ ("move" | "copy" | "zip" | "unzip" | "rename" | "delete" | "open" | "find" | "new_folder" | "tidy") => {
            // (you may say it another way next: he can learn it then)
            step = Step::Lost;
            (talk::which(w, asked, fr), None)
        }
        // (an appointment without a moment is just talk)
        "plan" if talk::when(&r).is_some() => (talk::keep(&r, fr), None),
        "notes" => {
            crate::knows::asked_notes();
            (talk::listing(asked, fr), None)
        }
        "note_done" => (talk::done(&r, fr), None),
        "change_note" => (talk::change(&r, fr), None),
        w => talk::chat(w, asked, fr).unwrap_or_else(&give_up),
    };
    say(Said::Reply(text, island));
    if let Some(s) = scene {
        say(Said::Scene(s));
    }
    if lost.get() { Step::Lost } else { step }
}

/// "How do I take a screenshot?": something he can do himself, then he offers.
fn how(asked: &str, fr: bool) -> Option<String> {
    let low = crate::hands::plain(asked);
    let start = [
        "how do i ", "how can i ", "how do you ", "how to ", "how would i ", "comment je fais pour ", "comment on fait pour ", "comment faire pour ", "comment je peux ", "comment on peut ", "comment puis je ", "comment ",
    ]
    .iter()
    .find(|s| low.starts_with(**s))?;
    let n = start.split_whitespace().count();
    let order = asked.split_whitespace().skip(n).collect::<Vec<_>>().join(" ");
    let order = order.trim_end_matches(['?', '!', '.', ' ']);
    // (only where it is plain, and about this PC)
    let can = crate::deeds::read(order).is_some() || mind::read(order).is_some_and(|r| r.sure > 0.85 && matches!(&*r.want, "shot" | "zip" | "unzip" | "mute" | "unmute" | "louder" | "softer" | "lock" | "tidy" | "empty_bin" | "dark" | "light" | "brighter" | "dimmer" | "new_folder" | "radio" | "off" | "restart" | "sleep" | "desktop"));
    (can && order.split(' ').count() <= 8).then(|| crate::tasks::offers(order.into(), fr))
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
        crate::tasks::Heard::Order(o) => {
            one(&o, island);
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
