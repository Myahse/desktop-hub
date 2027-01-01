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
    /// he looks at the text in the window in front
    Letter(crate::letter::Want),
    /// study mode, on or off
    Study(crate::study::Ask),
    /// these files into his paws, for that
    Paws(Vec<std::path::PathBuf>, crate::crafts::Craft),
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
    /// how he looks: something else, or the card
    Look(Vec<crate::outfit::Wish>),
    /// these moves, one after the other
    Tricks(Vec<&'static str>),
    /// his bubble goes away for a moment: he takes a picture of the screen
    Smile,
    /// you cut a piece out of the screen for him, and what he does with it
    Snip(Option<crate::crafts::Craft>),
}

static STORE: OnceLock<Mutex<Store>> = OnceLock::new();
static TX: OnceLock<Mutex<Sender<Said>>> = OnceLock::new();
/// set by the window thread every frame
pub static BUSY: AtomicBool = AtomicBool::new(false);
/// Desktop Hub says a game is on
pub static GAME: AtomicBool = AtomicBool::new(false);
pub static IDLE_SECS: AtomicU32 = AtomicU32::new(0);
pub static CHAT_OPEN: AtomicBool = AtomicBool::new(false);

pub fn store() -> std::sync::MutexGuard<'static, Store> {
    STORE.get_or_init(|| Mutex::new(Store::load())).lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn say(s: Said) {
    if matches!(s, Said::Reply(..)) {
        crate::whats::SAID.fetch_add(1, Ordering::SeqCst);
    }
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

/// What is left of a longer order is not done any more.
pub fn drop_rest() {
    rest().clear();
}

/// You said something in the chat pill: he answers (on a worker thread).
pub fn ask(history: Vec<(String, String)>, island: bool) {
    let turn = TURN.fetch_add(1, Ordering::SeqCst) + 1;
    std::thread::spawn(move || {
        crate::banter::hear(&history);
        let asked = history.iter().rev().find(|(r, _)| r == "user").map(|(_, t)| t.clone()).unwrap_or_default();
        let fr = crate::tasks::in_french(&asked) || talk::french(&asked);
        if let Some(t) = crate::banter::danger(&asked, fr).or_else(|| if crate::whats::read(&asked).is_some() || crate::mail::read(&asked).is_some() { None } else { crate::banter::loss(&asked, fr) }) {
            return say(Said::Reply(t, false));
        }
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
        if let Some(h) = crate::mail::asked(&asked, fr) {
            return did(h, island);
        }
        // "tell Sam I'm late": all of it is the message, whatever words are in it
        if let Some(h) = crate::whats::asked(&asked, fr, &|t| say(Said::Reply(t, island))) {
            return did(h, island);
        }
        // something he brought up by himself
        if let Some(t) = crate::helps::quick(&asked) {
            return say(Said::Reply(t, island));
        }
        if let Some(t) = crate::curious::quick(&asked) {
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
    // his friend
    if let Some(t) = crate::friend::asked(asked, talk::french(asked)).or_else(|| crate::friend::solo::asked(asked, talk::french(asked))) {
        crate::order::understood(asked, None);
        say(Said::Reply(t, island));
        return Step::Talk;
    }
    // what he asked or offered of his own accord, and his games with you
    if let Some(t) = crate::chatter::asked(asked, talk::french(asked)).or_else(|| crate::seek::asked(asked, talk::french(asked))) {
        crate::order::understood(asked, None);
        say(Said::Reply(t, island));
        return Step::Talk;
    }
    // his looks, his moves
    if let Some(w) = crate::outfit::asked(asked) {
        let fr = talk::french(asked);
        crate::order::understood(asked, None);
        let t = if w.contains(&crate::outfit::Wish::Card) { if fr { "Ma garde-robe ! Choisis, je l'enfile tout de suite." } else { "My wardrobe! Pick something, I'll put it on right away." } } else if fr { "Et voilà ! Ça me va bien ?" } else { "Ta-da! Does it suit me?" };
        say(Said::Reply(t.into(), island));
        say(Said::Look(w));
        return Step::Talk;
    }
    if let Some(v) = crate::tricks::asked(asked) {
        crate::order::understood(asked, None);
        say(Said::Reply(crate::tricks::says(&v, talk::french(asked)), island));
        say(Said::Tricks(v));
        return Step::Talk;
    }
    // he plays Zuma, or stops
    if let Some(t) = crate::zuma_hands::asked(asked, talk::french(asked)) {
        crate::order::understood(asked, None);
        say(Said::Reply(t, island));
        return Step::Talk;
    }
    // the same for Broforce
    if let Some(t) = crate::broforce::asked(asked, talk::french(asked)) {
        crate::order::understood(asked, None);
        say(Said::Reply(t, island));
        return Step::Talk;
    }
    // and for Mini Ninjas
    if let Some(t) = crate::ninja::asked(asked, talk::french(asked)) {
        crate::order::understood(asked, None);
        say(Said::Reply(t, island));
        return Step::Talk;
    }
    // "learn about volcanoes online": he reads Wikipedia, only when you ask
    if let Some(t) = crate::library::asked(asked, talk::french(asked), &|t| say(Said::Reply(t, island))) {
        crate::order::understood(asked, None);
        say(Said::Reply(t, island));
        return Step::Talk;
    }
    // what he learned by himself
    if let Some(t) = crate::school::asked(asked, talk::french(asked)) {
        crate::order::understood(asked, None);
        say(Said::Reply(t, island));
        return Step::Talk;
    }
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
    if let Some(t) = crate::banter::about_told(asked, fr).or_else(|| crate::curious::asked(asked, fr, island)).or_else(|| crate::banter::about_self(asked, fr)) {
        say(Said::Reply(t, island));
        return Step::Talk;
    }
    // what he is good at, what he likes: talk
    if crate::banter::about_him(asked) {
        if let Some(t) = crate::banter::how_good(asked, fr).or_else(|| crate::banter::answer(asked, fr, island)) {
            say(Said::Reply(t, island));
            return Step::Talk;
        }
    }
    // "draw me a heart", "go and hide"
    if let Some((t, scene)) = games(asked, fr) {
        say(Said::Reply(t, island));
        say(Said::Scene(scene));
        return Step::Talk;
    }
    // time to study
    if let Some(a) = crate::study::asked(asked) {
        crate::order::understood(asked, None);
        say(Said::Reply(match (a, fr) { (crate::study::Ask::Stop, false) => "Okay!", (crate::study::Ask::Stop, true) => "D'accord !", (crate::study::Ask::Break, _) => crate::study::may_rest(fr), (_, false) => "Let's do this!", (_, true) => "On s'y met !" }.into(), island));
        say(Said::Study(a));
        return Step::Talk;
    }
    // a piece of the screen
    if let Some(c) = crate::snip::asked(asked) {
        crate::order::understood(asked, None);
        say(Said::Reply(if fr { "Montre-moi !" } else { "Show me!" }.into(), island));
        say(Said::Snip(c));
        return Step::Talk;
    }
    // better words for what you write, what matters in what you read
    if let Some(w) = crate::letter::asked(asked) {
        // (a text in a picture you gave him is his paws' work)
        let held = if w == crate::letter::Want::See { crate::crafts::asked(asked).and_then(Result::ok) } else { None };
        if let Some((files, c)) = held {
            say(Said::Paws(files, c));
            return Step::Talk;
        }
        crate::order::understood(asked, None);
        match crate::letter::named(asked) {
            Err(app) => {
                say(Said::Reply(if fr { format!("{app} n'est pas ouvert. Ouvre ton texte et redemande-moi !") } else { format!("{app} isn't open. Open your text and ask me again!") }, island));
                return Step::Talk;
            }
            Ok(h) => crate::letter::ELSEWHERE.store(h.unwrap_or(0), Ordering::SeqCst),
        }
        crate::banter::next(if w == crate::letter::Want::See { if fr { "corrige mon texte" } else { "fix my writing" } } else { asked });
        say(Said::Reply(if fr { "Je regarde !" } else { "Let me look!" }.into(), island));
        say(Said::Letter(w));
        return Step::Talk;
    }
    // a picture, a film or a scan to work on
    if let Some(r) = crate::crafts::asked(asked) {
        crate::order::understood(asked, None);
        match r {
            Ok((files, c)) => {
                say(Said::Reply(if fr { "Donne-moi ça !" } else { "Give me that!" }.into(), island));
                say(Said::Paws(files, c));
            }
            Err(t) => say(Said::Reply(t, island)),
        }
        return Step::Talk;
    }
    // (a question with "bigger" or "difference" in it is no order)
    if !island && crate::banter::puzzle(asked) && crate::writer::strong() {
        if let Some(t) = crate::knows::answer(asked, fr).or_else(|| crate::banter::answer(asked, fr, island)) {
            say(Said::Reply(t, island));
            return Step::Talk;
        }
    }
    // an alarm, what comes back every day; what he knows, or works out by himself
    if let Some(t) = talk::rings(asked, fr).or_else(|| how(asked, fr)).or_else(|| crate::knows::answer(asked, fr)).or_else(|| crate::library::answer(asked, fr)) {
        crate::order::understood(asked, None);
        say(Said::Reply(t, island));
        return Step::Talk;
    }
    // the sound, a timer, a picture of the screen...
    if let Some(d) = crate::deeds::read(asked) {
        crate::order::understood(asked, None);
        return act(d, crate::tasks::in_french(asked));
    }
    // what you say to a question of his about what you do
    if !crate::curious::an_order(asked) {
        if let Some(t) = crate::curious::answered(asked).or_else(|| crate::curious::talking().then(|| crate::banter::answer(asked, fr, island)).flatten()) {
            say(Said::Reply(t, island));
            return Step::Talk;
        }
    }
    // his own model reads the sentence
    let Some(r) = mind::read(asked) else {
        say(Said::Reply("\u{1F43E}".into(), island));
        return Step::Talk;
    };
    // "my cat broke my cup" is a story, nobody asked to write it down
    let mut r = r;
    if r.want == "note" && crate::banter::story(asked) {
        r.want = "other".into();
    }
    // "remind me ..." is what it says, whatever else is in it
    let opens = crate::hands::plain(asked);
    if r.want != "remind" && ["remind me ", "rappelle moi "].iter().any(|s| opens.starts_with(s)) {
        (r.want, r.sure) = ("remind".into(), 0.9);
    }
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
    // not an order: just talk
    let small = matches!(&*r.want, "howareyou" | "love" | "insult" | "bored" | "sad" | "thanks" | "hello" | "bye" | "night" | "joke" | "who" | "can" | "time" | "date" | "weather" | "plan" | "none" | "");
    let refused = talk::refuses(&crate::hands::plain(asked));
    // something he can do, in words he doesn't know: his model picks it out, and he does it
    if !refused && (small || r.sure < 0.6) {
        if let Some(o) = crate::banter::wants(asked, fr) {
            crate::order::understood(asked, Some(&r));
            return one(&o, island);
        }
    }
    let mut step = Step::Talk;
    let lost = std::cell::Cell::new(false);
    let give_up = || {
        if let Some(t) = crate::banter::answer(asked, fr, island) {
            // (an order he didn't get may come again in other words)
            lost.set(!small && !crate::knows::question(asked));
            return (t, None);
        }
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
        // in the middle of a talk he goes on with it
        "howareyou" if r.sure > 0.8 && asked.split_whitespace().count() <= 5 && crate::banter::how_he_feels(fr).is_some() => (crate::banter::how_he_feels(fr).unwrap_or_default().into(), None),
        "howareyou" | "love" | "bored" if crate::banter::going() => give_up(),
        // ("I'm so stupid", "my boss is an idiot": that isn't about him)
        "insult" if !talk::at_him(asked) => give_up(),
        "insult" => {
            crate::banter::feels("cross");
            talk::chat("insult", asked, fr).unwrap_or_else(&give_up)
        }
        "sad" if crate::writer::ready() => give_up(),
        // ("my cat died" is no note, "tell me a story" no joke, "I'm moving soon" no goodbye)
        w if crate::writer::ready() && talk::rather_talk(w, asked) => give_up(),
        "hello" if !island => crate::banter::hello(asked, fr).map(|t| (t, None)).or_else(|| talk::chat("hello", asked, fr)).unwrap_or_else(&give_up),
        // ("what would you do?" isn't "what can you do?")
        "can" if crate::banter::going() && !crate::hands::plain(asked).split(' ').any(|w| matches!(w, "can" | "able" | "help" | "abilities" | "features" | "sais" | "peux" | "capable" | "aide" | "aider")) => give_up(),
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

/// Little games: he draws on the desktop, or hides behind the taskbar.
fn games(asked: &str, fr: bool) -> Option<(String, &'static str)> {
    let low = crate::hands::plain(asked);
    let w: Vec<&str> = low.split_whitespace().collect();
    let has = |v: &[&str]| v.iter().any(|x| w.contains(x));
    let is = |v: &[&str]| v.iter().any(|x| low.trim() == *x);
    if w.len() > 9 {
        return None;
    }
    if is(&["hide", "go hide", "go and hide", "hide yourself", "hide and seek", "let s play hide and seek", "play hide and seek", "cache toi", "va te cacher", "cache cache", "on joue a cache cache", "joue a cache cache"]) {
        return Some((if fr { "Tu ne me trouveras jamais !" } else { "You'll never find me!" }.into(), "hide"));
    }
    if has(&["draw", "doodle", "dessine", "dessiner"]) && !has(&["up", "attention", "conclusion"]) {
        let scene = [
            (&["heart", "hearts", "coeur", "coeurs"][..], "draw_heart"),
            (&["star", "stars", "etoile", "etoiles"], "draw_star"),
            (&["flower", "flowers", "fleur", "fleurs"], "draw_flower"),
            (&["sun", "soleil"], "draw_sun"),
            (&["house", "home", "maison"], "draw_house"),
            (&["cat", "kitty", "chat", "chaton"], "draw_cat"),
            (&["rocket", "fusee"], "draw_rocket"),
            (&["fish", "poisson"], "draw_fish"),
        ]
        .iter()
        .find(|s| has(s.0))
        .map(|s| s.1);
        let any = has(&["something", "anything", "doodle", "quelque"]) || w.len() == 1 || is(&["draw for me", "draw me", "draw me a picture", "draw a picture", "can you draw", "dessine moi un dessin", "tu sais dessiner"]);
        return Some(match scene.or(any.then_some("draw_any")) {
            Some(s) => (if fr { "Regarde ! \u{1F43E}" } else { "Watch! \u{1F43E}" }.into(), s),
            None => {
                crate::banter::next(if fr { "dessine moi un coeur" } else { "draw me a heart" });
                (if fr { "\u{c7}a, je ne sais pas le dessiner. Un c\u{153}ur, une \u{e9}toile, une fleur, un soleil, une maison, un chat, une fus\u{e9}e ou un poisson, oui ! Un c\u{153}ur ?" } else { "That one I can't draw. A heart, a star, a flower, a sun, a house, a cat, a rocket or a fish I can! A heart?" }.into(), "")
            }
        });
    }
    None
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
        crate::tasks::Heard::Paws(p, c, fr) => {
            say(Said::Reply(if fr { "Donne-moi ça ! \u{1F43E}" } else { "Give me that! \u{1F43E}" }.into(), island));
            say(Said::Paws(vec![p], c));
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
