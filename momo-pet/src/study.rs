//! Study mode: you pick for how long and what stays away; he sits on a red clock that counts
//! down, and closes the tab when you wander off to TikTok. All of it only while it runs: he
//! looks at which window is in front (and at a browser's address), and keeps none of it.

use crate::fx::CONFETTI;
use crate::glass::{Glass, Part};
use crate::hands::plain;
use crate::paws::Here;
use crate::pet::{Ground, Spot};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::{Interface, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_W;
use windows::Win32::UI::WindowsAndMessaging::*;

/// the top of the clock, as a place to sit on
const CLOCK: isize = -900;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Wish {
    min: u32,
    social: bool,
    video: bool,
    /// (many people study with it)
    youtube: bool,
    games: bool,
    /// you have seen the card once
    seen: bool,
    /// studied on this day, in minutes
    day: i64,
    total: u32,
}

impl Default for Wish {
    fn default() -> Self {
        Wish { min: 25, social: true, video: true, youtube: true, games: true, seen: false, day: 0, total: 0 }
    }
}

fn file() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join("MomoPet").join("study.json"))
}

fn load() -> Wish {
    file().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn save(w: &Wish) {
    if let (Some(p), Ok(s)) = (file(), serde_json::to_string(w)) {
        let _ = std::fs::create_dir_all(p.parent().unwrap());
        let _ = std::fs::write(p, s);
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ask {
    /// for so many minutes, if you said
    Start(Option<u32>),
    Stop,
    /// "can I take a break?"
    Break,
}

/// since when he watches over your work, and until when you have a break
static SINCE: Mutex<Option<Instant>> = Mutex::new(None);
static PAUSE: Mutex<Option<Instant>> = Mutex::new(None);
/// when you last asked for one
static BEGGED: Mutex<Option<Instant>> = Mutex::new(None);

const BREAK: Duration = Duration::from_secs(300);

/// What he says to "can I take a break?": you get one, but not before you have done something
/// (or you insist).
pub fn may_rest(fr: bool) -> &'static str {
    let get = |m: &Mutex<Option<Instant>>| *m.lock().unwrap_or_else(|e| e.into_inner());
    let set = |m: &Mutex<Option<Instant>>, v| *m.lock().unwrap_or_else(|e| e.into_inner()) = v;
    if get(&PAUSE).is_some() {
        return if fr { "Tu y es déjà !" } else { "You're on one!" };
    }
    let early = get(&SINCE).is_some_and(|t| t.elapsed() < Duration::from_secs(600));
    if early && !get(&BEGGED).is_some_and(|t| t.elapsed() < Duration::from_secs(120)) {
        set(&BEGGED, Some(Instant::now()));
        return if fr { "Une pause de quoi ?" } else { "From what?" };
    }
    set(&BEGGED, None);
    set(&PAUSE, Some(Instant::now() + BREAK));
    match (early, fr) {
        (true, false) => "Fine. Five minutes, not one more.",
        (true, true) => "Bon. Cinq minutes, pas une de plus.",
        (false, false) => "You earned it! Five minutes.",
        (false, true) => "Tu l'as méritée ! Cinq minutes.",
    }
}

/// "study for 25 minutes", "focus mode", "stop studying", "je révise 45 minutes".
pub fn asked(text: &str) -> Option<Ask> {
    let low = plain(text);
    let w: Vec<&str> = low.split(' ').filter(|w| !matches!(*w, "please" | "momo" | "hey" | "lets" | "let" | "s" | "now" | "i" | "want" | "to" | "help" | "me" | "stp" | "veux" | "je" | "maintenant" | "on" | "a")).collect();
    if w.is_empty() || w.len() > 7 {
        return None;
    }
    let has = |v: &[&str]| w.iter().any(|x| v.contains(x));
    if has(&["break", "pause", "rest"]) && !has(&["music", "musique", "song", "video", "why", "pourquoi", "long"]) && SINCE.lock().unwrap_or_else(|e| e.into_inner()).is_some() {
        return Some(Ask::Break);
    }
    if has(&["remind", "rappelle", "tomorrow", "demain", "tonight", "file", "folder", "dossier", "fichier", "notes", "find", "open", "ouvre", "yesterday", "hier", "why", "pourquoi", "should", "at", "timer", "minuteur"]) {
        return None;
    }
    let study = has(&["study", "studying", "focus", "focused", "revise", "revising", "etude", "etudes", "etudie", "etudier", "reviser", "revisions", "concentre", "concentration", "pomodoro"]);
    if !study {
        return None;
    }
    if has(&["stop", "end", "quit", "finish", "finished", "done", "exit", "cancel", "off", "arrete", "arreter", "fini", "termine", "annule", "quitte"]) {
        return Some(Ask::Stop);
    }
    let min = crate::deeds::span(&low).map(|s| (s / 60).clamp(1, 240));
    let mode = has(&["mode", "start", "session", "pomodoro", "lance", "commence", "time", "demarre"]);
    // ("I study maths" is just talk)
    (min.is_some() || mode || w.len() == 1).then_some(Ask::Start(min))
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Social,
    Video,
    Tube,
    Game,
}

/// What this address is, when it is one of those.
fn site(address: &str) -> Option<(Kind, &'static str)> {
    let a = address.trim().to_lowercase();
    let a = a.split("://").last()?;
    let (host, path) = a.split_once('/').unwrap_or((a, ""));
    let host = host.trim_start_matches("www.").trim_start_matches("m.");
    const S: [(&str, Kind, &str); 27] = [
        ("tiktok.com", Kind::Social, "TikTok"),
        ("instagram.com", Kind::Social, "Instagram"),
        ("facebook.com", Kind::Social, "Facebook"),
        ("x.com", Kind::Social, "X"),
        ("twitter.com", Kind::Social, "X"),
        ("threads.net", Kind::Social, "Threads"),
        ("threads.com", Kind::Social, "Threads"),
        ("snapchat.com", Kind::Social, "Snapchat"),
        ("reddit.com", Kind::Social, "Reddit"),
        ("pinterest.com", Kind::Social, "Pinterest"),
        ("tumblr.com", Kind::Social, "Tumblr"),
        ("9gag.com", Kind::Social, "9GAG"),
        ("bsky.app", Kind::Social, "Bluesky"),
        ("discord.com", Kind::Social, "Discord"),
        ("netflix.com", Kind::Video, "Netflix"),
        ("primevideo.com", Kind::Video, "Prime Video"),
        ("disneyplus.com", Kind::Video, "Disney+"),
        ("twitch.tv", Kind::Video, "Twitch"),
        ("kick.com", Kind::Video, "Kick"),
        ("crunchyroll.com", Kind::Video, "Crunchyroll"),
        ("dailymotion.com", Kind::Video, "Dailymotion"),
        ("hulu.com", Kind::Video, "Hulu"),
        ("max.com", Kind::Video, "Max"),
        ("youtube.com", Kind::Tube, "YouTube"),
        ("roblox.com", Kind::Game, "Roblox"),
        ("poki.com", Kind::Game, "Poki"),
        ("crazygames.com", Kind::Game, "CrazyGames"),
    ];
    // (music is always fine; so is the part of a site that is for work)
    if host == "music.youtube.com" || host.starts_with("developers.") || host.starts_with("help.") || host.starts_with("support.") {
        return None;
    }
    let (_, k, n) = S.iter().find(|(d, ..)| host == *d || host.strip_suffix(d).is_some_and(|r| r.ends_with('.')))?;
    // (short clips are not for studying)
    if *k == Kind::Tube && path.starts_with("shorts") {
        return Some((Kind::Social, "YouTube Shorts"));
    }
    Some((*k, n))
}

/// What this program is.
fn app(path: &str) -> Option<(Kind, String)> {
    let low = path.to_lowercase();
    let exe = low.rsplit('\\').next()?.trim_end_matches(".exe").to_string();
    let named = |k, n: &str| Some((k, n.to_string()));
    match exe.as_str() {
        "discord" => return named(Kind::Social, "Discord"),
        "snapchat" => return named(Kind::Social, "Snapchat"),
        "tiktok" => return named(Kind::Social, "TikTok"),
        "instagram" => return named(Kind::Social, "Instagram"),
        "netflix" => return named(Kind::Video, "Netflix"),
        "steam" | "steamwebhelper" => return named(Kind::Game, "Steam"),
        "epicgameslauncher" => return named(Kind::Game, "Epic Games"),
        "riotclientux" | "riotclientservices" | "leagueclientux" => return named(Kind::Game, "Riot"),
        "robloxplayerbeta" => return named(Kind::Game, "Roblox"),
        "minecraft" | "minecraftlauncher" | "minecraft.windows" => return named(Kind::Game, "Minecraft"),
        _ => {}
    }
    ["\\steamapps\\common\\", "\\epic games\\", "\\xboxgames\\", "\\riot games\\", "\\gog galaxy\\games\\", "\\gog games\\", "\\ea games\\", "\\ubisoft game launcher\\games\\"]
        .iter()
        .any(|d| low.contains(d))
        .then(|| (Kind::Game, path.rsplit('\\').next().unwrap_or("").trim_end_matches(".exe").to_string()))
}

fn path_of(h: HWND) -> Option<String> {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut b = [0u16; 520];
        let mut n = b.len() as u32;
        let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(p);
        ok.then(|| String::from_utf16_lossy(&b[..n as usize]))
    }
}

fn title(h: HWND) -> String {
    let mut b = [0u16; 300];
    let n = unsafe { GetWindowTextW(h, &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

fn is_browser(path: &str) -> bool {
    let low = path.to_lowercase();
    let exe = low.rsplit('\\').next().unwrap_or("").trim_end_matches(".exe");
    matches!(exe, "chrome" | "msedge" | "firefox" | "brave" | "opera" | "vivaldi" | "arc" | "librewolf" | "zen" | "waterfox")
}

/// The address the browser shows; None while you are writing in it.
unsafe fn address(ui: &IUIAutomation, h: HWND) -> Option<String> {
    let root = ui.ElementFromHandle(h).ok()?;
    let c = ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT_int(UIA_EditControlTypeId.0)).ok()?;
    let e = root.FindFirst(TreeScope_Descendants, &c).ok()?;
    // (a box inside the page is no address)
    let walk = ui.ControlViewWalker().ok()?;
    let mut up = e.clone();
    for _ in 0..14 {
        match walk.GetParentElement(&up) {
            Ok(p) => {
                if p.CurrentControlType().ok()? == UIA_DocumentControlTypeId {
                    return None;
                }
                up = p;
            }
            Err(_) => break,
        }
    }
    if e.CurrentHasKeyboardFocus().ok()?.as_bool() {
        return None;
    }
    let v: IUIAutomationValuePattern = e.GetCurrentPattern(UIA_ValuePatternId).ok()?.cast().ok()?;
    let s = v.CurrentValue().ok()?.to_string();
    (s.contains('.') && !s.trim().contains(' ')).then_some(s)
}

#[allow(non_snake_case)]
fn VARIANT_int(n: i32) -> windows::Win32::System::Variant::VARIANT {
    n.into()
}

struct Caught {
    name: String,
    /// closed a tab (else: put a window away)
    tab: bool,
}

/// Looks at what is in front, about once a second, until `on` is off.
fn guard(w: Wish, on: Arc<AtomicBool>, own: isize, tx: std::sync::mpsc::Sender<Caught>, now: Arc<Mutex<bool>>) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(ui) = CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) else { return };
        let bad = |k: Kind| match k {
            Kind::Social => w.social,
            Kind::Video => w.video,
            Kind::Tube => w.video && !w.youtube,
            Kind::Game => w.games,
        };
        let mut last: Option<(isize, String)> = None;
        while on.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(700));
            if *now.lock().unwrap_or_else(|e| e.into_inner()) {
                continue; // (paused: his card is open)
            }
            let h = GetForegroundWindow();
            if h.0.is_null() || h.0 as isize == own {
                continue;
            }
            let Some(p) = path_of(h) else { continue };
            let found = if is_browser(&p) {
                address(&ui, h).and_then(|a| site(&a)).filter(|x| bad(x.0)).map(|x| (x.1.to_string(), true))
            } else {
                app(&p).filter(|x| bad(x.0)).map(|x| (x.1, false))
            };
            let Some((name, tab)) = found else {
                last = None;
                continue;
            };
            // seen twice in a row: you are really there, not just passing by
            if last.as_ref() != Some(&(h.0 as isize, name.clone())) {
                last = Some((h.0 as isize, name));
                continue;
            }
            last = None;
            if !on.load(Ordering::SeqCst) || GetForegroundWindow() != h {
                continue;
            }
            if tab {
                // (once more, right before: it must still be that page)
                let t = title(h);
                let still = address(&ui, h).and_then(|a| site(&a)).is_some_and(|x| x.1 == name);
                if !still || GetForegroundWindow() != h || title(h) != t || !crate::paste::ctrl(VK_W) {
                    continue;
                }
            } else {
                let _ = ShowWindowAsync(h, SW_MINIMIZE);
            }
            let _ = tx.send(Caught { name, tab });
            std::thread::sleep(Duration::from_millis(900));
        }
    }
}

enum Step {
    Set,
    Run,
    /// time is up: again?
    Done(Instant),
    Over,
}

pub struct Study {
    w: Wish,
    step: Step,
    card: Option<Glass>,
    old: Vec<Glass>,
    clock: Option<Glass>,
    end: Instant,
    began: Instant,
    on: Arc<AtomicBool>,
    /// his question is open: nothing is closed meanwhile
    hold: Arc<Mutex<bool>>,
    caught: Option<Receiver<Caught>>,
    times: u32,
    shown: String,
    sent: bool,
    /// what he just said about a page he closed
    said: Option<Instant>,
    /// "Stop studying?" is on the screen since
    asked: Option<Instant>,
    /// that is what the card is: it goes by itself
    brief: bool,
    /// you have a break
    resting: bool,
}

impl Study {
    pub fn new(min: Option<u32>, here: &mut Here) -> Study {
        let mut w = load();
        if let Some(m) = min {
            w.min = m;
        }
        let mut s = Study { w, step: Step::Set, card: None, old: vec![], clock: None, end: Instant::now(), began: Instant::now(), on: Arc::new(AtomicBool::new(false)), hold: Default::default(), caught: None, times: 0, shown: String::new(), sent: false, said: None, asked: None, brief: false, resting: false };
        if min.is_some() && s.w.seen {
            s.start(here);
        } else {
            s.setup(here);
        }
        s
    }

    fn setup(&mut self, here: &Here) {
        let fr = here.fr;
        let t = |en: &str, f: &str| if fr { f } else { en }.to_string();
        let mut mins = vec![25, 45, 60];
        if !mins.contains(&self.w.min) {
            mins.push(self.w.min);
        }
        let at = mins.iter().position(|m| *m == self.w.min).unwrap_or(0);
        self.show(
            vec![
                Part::Title(t("Study time", "On révise ?")),
                Part::Pick("min", mins.iter().map(|m| format!("{m} min")).collect(), at),
                Part::Note(t("What stays away", "Ce qui reste fermé")),
                Part::Switch("social", t("Social media", "Réseaux sociaux"), self.w.social),
                Part::Switch("video", t("Videos and streaming", "Vidéos et streaming"), self.w.video),
                Part::Switch("youtube", t("but YouTube is fine", "mais YouTube, ça va"), self.w.youtube),
                Part::Switch("games", t("Games", "Jeux"), self.w.games),
                Part::Note(t("I close matching tabs and put games away. Music is always fine. Save your drafts first!", "Je ferme ces onglets et je range les jeux. La musique, c'est toujours oui. Enregistre d'abord tes brouillons !")),
                Part::Buttons(vec![("no", t("Not now", "Pas maintenant"), false), ("go", t("Start", "C'est parti"), true)]),
            ],
            here,
        );
    }

    fn show(&mut self, parts: Vec<Part>, here: &Here) {
        // (the same glass, saying something else)
        match &mut self.card {
            Some(g) => g.set(parts),
            None => self.card = Glass::card(parts, (here.spot.feet.0, here.spot.feet.1 - here.height * 1.32)),
        }
    }

    fn hide(&mut self) {
        if let Some(mut g) = self.card.take() {
            g.leave();
            self.old.push(g);
        }
    }

    fn start(&mut self, here: &mut Here) {
        self.w.seen = true;
        save(&self.w);
        self.hide();
        *SINCE.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
        *PAUSE.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.resting = false;
        self.began = Instant::now();
        self.end = Instant::now() + Duration::from_secs(self.w.min as u64 * 60);
        self.step = Step::Run;
        self.sent = false;
        self.times = 0;
        self.said = None;
        self.brief = false;
        self.clock = Glass::clock("00:00", here.spot.feet);
        self.on = Arc::new(AtomicBool::new(true));
        *self.hold.lock().unwrap_or_else(|e| e.into_inner()) = false;
        let (tx, rx) = channel();
        self.caught = Some(rx);
        let (w, on, hold) = (self.w.clone(), self.on.clone(), self.hold.clone());
        std::thread::spawn(move || guard(w, on, 0, tx, hold));
        here.fx.stop();
        here.momo.errand_start();
    }

    /// He lets you go. `ok`: the time was used up.
    pub fn stop(&mut self, here: &mut Here) {
        self.on.store(false, Ordering::SeqCst);
        self.hide();
        if let Some(mut c) = self.clock.take() {
            c.leave();
            self.old.push(c);
        }
        if matches!(self.step, Step::Run) {
            self.count();
            here.momo.errand_end(true);
        }
        self.step = Step::Over;
    }

    fn count(&mut self) {
        *SINCE.lock().unwrap_or_else(|e| e.into_inner()) = None;
        *PAUSE.lock().unwrap_or_else(|e| e.into_inner()) = None;
        let day = crate::notes::now() / 1440;
        if self.w.day != day {
            (self.w.day, self.w.total) = (day, 0);
        }
        self.w.total += (self.began.elapsed().as_secs() / 60) as u32;
        save(&self.w);
    }

    pub fn running(&self) -> bool {
        matches!(self.step, Step::Run)
    }

    pub fn over(&self) -> bool {
        matches!(self.step, Step::Over) && self.old.is_empty()
    }

    /// The clock he sits on.
    pub fn ground(&self) -> Option<Ground> {
        let (x, y, w, h) = self.clock.as_ref()?.rect();
        Some(Ground { y, x0: x + w * 0.2, x1: x + w * 0.8, id: CLOCK, kind: Spot::Window, bottom: y + h, wall_l: Some(x), wall_r: Some(x + w) })
    }

    /// Every frame. `game`: one is on in full screen; `free`: he has nothing else in his paws.
    pub fn tick(&mut self, here: &mut Here, game: bool, free: bool) -> Option<String> {
        self.old.retain_mut(|g| {
            g.tick();
            !g.gone()
        });
        let clicked = self.card.as_mut().and_then(|g| g.tick());
        let poked = self.clock.as_mut().and_then(|g| g.tick()).is_some();
        let fr = here.fr;
        let t = |en: &str, f: &str| if fr { f } else { en }.to_string();
        match self.step {
            Step::Set => {
                if let Some(g) = &self.card {
                    let mins: Vec<u32> = [25, 45, 60].into_iter().chain((![25, 45, 60].contains(&self.w.min)).then_some(self.w.min)).collect();
                    match clicked.as_deref() {
                        Some("go") => {
                            // (the choices are read before the numbers in them change)
                            let min = mins.get(g.value("min")).copied().unwrap_or(25);
                            (self.w.social, self.w.video, self.w.youtube, self.w.games) = (g.value("social") == 1, g.value("video") == 1, g.value("youtube") == 1, g.value("games") == 1);
                            self.w.min = min;
                            self.start(here);
                        }
                        Some("no") => self.stop(here),
                        None if self.began.elapsed() > Duration::from_secs(120) => self.stop(here),
                        _ => {}
                    }
                }
            }
            Step::Run => {
                // a break: the clock counts that, and nothing is closed
                let pause = *PAUSE.lock().unwrap_or_else(|e| e.into_inner());
                if pause.is_some() && !self.resting {
                    self.end += BREAK;
                    self.began += BREAK;
                    here.fx.burst(CONFETTI, here.spot.head, 8);
                }
                let over = pause.is_some_and(|t| Instant::now() >= t);
                if over {
                    *PAUSE.lock().unwrap_or_else(|e| e.into_inner()) = None;
                    *self.hold.lock().unwrap_or_else(|e| e.into_inner()) = false;
                    self.said = Some(Instant::now());
                    self.show(vec![Part::Title(t("Break's over!", "La pause est finie !"))], here);
                    self.brief = true;
                }
                self.resting = pause.is_some() && !over;
                if self.resting {
                    *self.hold.lock().unwrap_or_else(|e| e.into_inner()) = true;
                }
                let end = pause.filter(|_| self.resting).unwrap_or(self.end);
                let left = end.saturating_duration_since(Instant::now()).as_secs_f32().ceil() as u32;
                let s = if left >= 3600 { format!("{}:{:02}:{:02}", left / 3600, left / 60 % 60, left % 60) } else { format!("{:02}:{:02}", left / 60, left % 60) };
                if s != self.shown {
                    if let Some(c) = &mut self.clock {
                        c.digits(&s);
                    }
                    self.shown = s;
                }
                // up on the clock, and back up when something took him down
                if free && !here.momo.is_held() && !here.momo.errand_moving() {
                    if here.momo.on_what() != Some(CLOCK) {
                        if let Some(g) = self.ground() {
                            here.momo.errand_start();
                            here.momo.errand_go(CLOCK, (g.x0 + g.x1) / 2.0);
                        }
                    } else {
                        let r = here.fx.rand();
                        here.momo.errand_do(if r < 0.6 { &["read"] } else if r < 0.8 { &["look_around"] } else { &["bop"] });
                    }
                }
                if game && self.w.games && !self.resting && self.said.is_none_or(|t| t.elapsed() > Duration::from_secs(6)) {
                    unsafe {
                        let _ = ShowWindowAsync(GetForegroundWindow(), SW_MINIMIZE);
                    }
                    self.said = Some(Instant::now());
                    self.times += 1;
                    return Some(t("Not now! The game waits until we're done.", "Pas maintenant ! Le jeu attendra la fin."));
                }
                if let Some(c) = self.caught.as_ref().and_then(|r| r.try_iter().last()) {
                    self.times += 1;
                    self.said = Some(Instant::now());
                    here.fx.burst(&["star", "spark"], here.spot.head, 8);
                    if free {
                        here.momo.errand_do(if self.times == 1 { &["surprised", "happy"] } else { &["surprised", "pounce_ready", "look_around"] });
                    }
                    let m = left.div_ceil(60);
                    let what = if c.tab { t("Got it! I closed", "Attrapé ! J'ai fermé") } else { t("Got it! I put away", "Attrapé ! J'ai rangé") };
                    let (a, b) = match (self.times, fr) {
                        (1, false) => (format!("{what} {}.", c.name), format!("{m} min left.")),
                        (1, true) => (format!("{what} {}.", c.name), format!("Encore {m} min.")),
                        (2, false) => ("Hey!".into(), format!("No {}. {m} min left.", c.name)),
                        (2, true) => ("Hé !".into(), format!("Pas de {}. Encore {m} min.", c.name)),
                        (_, false) => (format!("{} again?", c.name), format!("{m} min left, you can do it!")),
                        (_, true) => (format!("Encore {} ?", c.name), format!("Plus que {m} min, tu peux le faire !")),
                    };
                    self.show(vec![Part::Title(a), Part::Note(b)], here);
                    self.brief = true;
                }
                if self.brief && self.said.is_some_and(|t| t.elapsed() > Duration::from_secs(4)) {
                    self.brief = false;
                    self.hide();
                }
                if poked && (self.card.is_none() || self.brief) {
                    self.brief = false;
                    *self.hold.lock().unwrap_or_else(|e| e.into_inner()) = true;
                    self.asked = Some(Instant::now());
                    self.show(vec![Part::Title(t("Stop studying?", "On arrête ?")), Part::Buttons(vec![("stop", t("Stop", "Arrêter"), false), ("on", t("Keep going", "On continue"), true)])], here);
                }
                match clicked.as_deref() {
                    Some("stop") => {
                        self.stop(here);
                        return None;
                    }
                    // (no answer: he keeps going, and keeps watch)
                    c if c.is_some() || self.asked.is_some_and(|t| t.elapsed() > Duration::from_secs(15)) => {
                        self.asked = None;
                        self.hide();
                        *self.hold.lock().unwrap_or_else(|e| e.into_inner()) = false;
                    }
                    _ => {}
                }
                if left == 0 && !self.resting && !over {
                    self.on.store(false, Ordering::SeqCst);
                    self.count();
                    if let Some(mut c) = self.clock.take() {
                        c.leave();
                        self.old.push(c);
                    }
                    here.momo.errand_end(true);
                    here.fx.burst(CONFETTI, here.spot.head, 24);
                    let total = self.w.total;
                    let long = if total >= 60 { format!("{} h {:02}", total / 60, total % 60) } else { format!("{total} min") };
                    self.show(
                        vec![
                            Part::Title(t("Time's up, well done!", "C'est fini, bravo !")),
                            Part::Note(t(&format!("{long} of studying today. Stretch a little, drink some water."), &format!("{long} de révisions aujourd'hui. Étire-toi, bois un peu d'eau."))),
                            Part::Buttons(vec![("no", t("That's it", "C'est bon"), false), ("go", t("Again", "Encore"), true)]),
                        ],
                        here,
                    );
                    self.step = Step::Done(Instant::now());
                    self.sent = true;
                }
            }
            Step::Done(since) => match clicked.as_deref() {
                Some("go") => self.start(here),
                Some(_) => self.stop(here),
                None if since.elapsed() > Duration::from_secs(90) => self.stop(here),
                None => {}
            },
            Step::Over => {}
        }
        None
    }

    /// The time has just run out (once): for the island and the bell.
    pub fn rang(&mut self) -> bool {
        std::mem::take(&mut self.sent)
    }
}

impl Drop for Study {
    fn drop(&mut self) {
        self.on.store(false, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_what_you_ask() {
        assert_eq!(asked("study for 25 minutes"), Some(Ask::Start(Some(25))));
        assert_eq!(asked("Focus mode"), Some(Ask::Start(None)));
        assert_eq!(asked("study mode please"), Some(Ask::Start(None)));
        assert_eq!(asked("je veux réviser 45 minutes"), Some(Ask::Start(Some(45))));
        assert_eq!(asked("mode étude"), Some(Ask::Start(None)));
        assert_eq!(asked("stop studying"), Some(Ask::Stop));
        assert_eq!(asked("arrête les révisions"), Some(Ask::Stop));
        for t in ["remind me to study tomorrow", "I have to study maths", "open my study folder", "how are you", "timer 25 minutes"] {
            assert_eq!(asked(t), None, "{t}");
        }
    }

    #[test]
    fn a_break_has_to_be_earned() {
        let since = |v| *SINCE.lock().unwrap() = v;
        since(None);
        assert_eq!(asked("can I take a break"), None, "not studying");
        since(Some(Instant::now()));
        assert_eq!(asked("Can I take a break?"), Some(Ask::Break));
        assert_eq!(asked("je peux faire une pause ?"), Some(Ask::Break));
        assert_eq!(asked("pause the music"), None);
        assert_eq!(may_rest(false), "From what?");
        assert!(PAUSE.lock().unwrap().is_none());
        assert_eq!(may_rest(false), "Fine. Five minutes, not one more.");
        assert_eq!(may_rest(false), "You're on one!");
        *PAUSE.lock().unwrap() = None;
        since(Instant::now().checked_sub(Duration::from_secs(700)));
        assert_eq!(may_rest(true), "Tu l'as méritée ! Cinq minutes.");
        *PAUSE.lock().unwrap() = None;
        since(None);
    }

    #[test]
    fn knows_the_places() {
        assert_eq!(site("https://www.tiktok.com/@someone"), Some((Kind::Social, "TikTok")));
        assert_eq!(site("youtube.com/watch?v=1"), Some((Kind::Tube, "YouTube")));
        assert_eq!(site("youtube.com/shorts/abc"), Some((Kind::Social, "YouTube Shorts")));
        assert_eq!(site("fr.pinterest.com"), Some((Kind::Social, "Pinterest")));
        for a in ["music.youtube.com", "netflix.com.example.org", "notx.com", "en.wikipedia.org/wiki/TikTok", "docs.google.com/x.com", "fax.com", "climax.com"] {
            assert_eq!(site(a), None, "{a}");
        }
        assert!(app(r"D:\SteamLibrary\steamapps\common\Hades\Hades.exe").is_some_and(|a| a.0 == Kind::Game));
        assert_eq!(app(r"C:\Program Files\Microsoft Office\winword.exe"), None);
    }
}
