//! Momo's friend: a second one like him, in clothes and with a character of his own, who lives on the
//! same desktop. They do things together: greet, dance, read, tell each other what they read about, play
//! tag, and hide and seek with each other. While they practise (school.rs) they play the practice games
//! side by side and learn from each other's.
//!
//! Light by design: one program, one look around the desktop for both, 30 pictures a second at most.
//! He never talks to you, opens nothing and reads nothing: that is Momo's.

use crate::acting::{Actor, Now};
use crate::anim::{Anim, View};
use crate::draw::Canvas;
use crate::figure::{FEET, TOP};
use crate::fx::{self, Fx};
use crate::hands::plain;
use crate::outfit::Outfit;
use crate::pet::{Pet, Soul, World};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::*;

#[path = "friend_play.rs"]
pub mod play;

// ---------------------------------------------------------------- who he is

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Home {
    /// he lives here
    pub here: bool,
    pub name: String,
    pub soul: Soul,
    /// what Momo has told him about
    pub knows: Vec<String>,
    /// games they played, and how many of them he won
    pub played: u32,
    pub won: u32,
}

impl Default for Home {
    fn default() -> Self {
        // (bolder than Momo, small, mint green with an orange trim)
        let outfit = Outfit { fur: 6, cloth: 1, eyes: 6, head: 5, size: 2, ..Default::default() };
        let soul = Soul { curious: 0.8, playful: 0.85, shy: 0.25, lazy: 0.25, cuddly: 0.5, opens_folders: false, outfit, ..Default::default() };
        Home { here: true, name: "Kiko".into(), soul, knows: vec![], played: 0, won: 0 }
    }
}

fn path() -> Option<std::path::PathBuf> {
    std::env::var_os("APPDATA").map(|a| std::path::PathBuf::from(a).join("MomoPet").join("friend.json"))
}

fn load() -> Home {
    path().filter(|_| !cfg!(test)).and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn save(h: &Home) {
    let (Some(p), Ok(t)) = (path().filter(|_| !cfg!(test)), serde_json::to_string_pretty(h)) else { return };
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(p, t);
}

static HERE: AtomicBool = AtomicBool::new(false);
static NAME: Mutex<String> = Mutex::new(String::new());
static WANT: Mutex<Vec<Want>> = Mutex::new(Vec::new());

/// Is he at home?
pub fn home() -> bool {
    HERE.load(Ordering::Relaxed)
}

fn name() -> String {
    let n = NAME.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if n.is_empty() { "Kiko".into() } else { n }
}

#[derive(Clone, PartialEq, Debug)]
pub enum Want {
    Here(bool),
    Name(String),
    Look,
    Play(Option<What>),
}

pub fn want(w: Want) {
    WANT.lock().unwrap_or_else(|e| e.into_inner()).push(w);
}

/// What you said to Momo, when it is about his friend.
pub fn asked(text: &str, fr: bool) -> Option<String> {
    let low = plain(text);
    let low = low.trim().trim_start_matches("momo ").trim_end_matches(" momo").trim_end_matches(" please").trim();
    let name = name();
    let his = plain(&name);
    // (his name, or "your friend")
    let low = format!(" {low} ").replace(&format!(" {his} "), " your friend ").replace(" ton ami ", " your friend ").replace(" ton copain ", " your friend ");
    let low = low.trim();
    let t = |en: String, f: String| Some(if fr { f } else { en });
    let is = |v: &[&str]| v.contains(&low);
    for s in ["call your friend ", "name your friend ", "your friend s name is ", "your friend is called ", "appelle your friend ", "your friend s appelle "] {
        if let Some(n) = low.strip_prefix(s).filter(|n| !n.is_empty() && n.len() <= 16 && n.split(' ').count() <= 2) {
            let n: String = n.split(' ').map(|w| w[..1].to_uppercase() + &w[1..]).collect::<Vec<_>>().join(" ");
            *NAME.lock().unwrap_or_else(|e| e.into_inner()) = n.clone();
            want(Want::Name(n.clone()));
            return t(format!("{n}! That's a good name for my friend."), format!("{n} ! C'est un beau nom pour mon ami."));
        }
    }
    if is(&["bring your friend", "call your friend", "invite your friend", "where is your friend", "where s your friend", "your friend come back", "come back your friend", "appelle your friend", "invite your friend", "ou est your friend", "fais venir your friend"]) {
        if home() {
            return t(format!("{name} is right here on the desktop!"), format!("{name} est là, sur le bureau !"));
        }
        want(Want::Here(true));
        return t(format!("Yay, {name} is coming!"), format!("Youpi, {name} arrive !"));
    }
    if is(&["send your friend home", "your friend go home", "send your friend away", "no friend", "hide your friend", "renvoie your friend", "your friend rentre chez toi", "renvoie your friend chez lui", "cache your friend"]) {
        want(Want::Here(false));
        return t(format!("Okay, {name} goes home. Say \"bring your friend\" when you want us both."), format!("D'accord, {name} rentre. Dis « appelle ton ami » quand tu nous veux tous les deux."));
    }
    let play = |w: Option<What>| {
        if !home() {
            want(Want::Here(true));
        }
        want(Want::Play(w));
    };
    if is(&["play with your friend", "play together", "play with each other", "go play with your friend", "joue avec your friend", "jouez ensemble"]) {
        play(None);
        return t(format!("Yes! {name}, let's play!"), format!("Oui ! {name}, on joue !"));
    }
    if is(&["play tag", "play tag with your friend", "chase your friend", "catch your friend", "joue a chat", "jouez a chat", "attrape your friend", "joue a chat avec your friend"]) {
        play(Some(What::Tag));
        return t(format!("Tag! {name}, run!"), format!("Chat ! {name}, cours !"));
    }
    if is(&["play hide and seek with your friend", "play hide and seek together", "joue a cache cache avec your friend", "jouez a cache cache"]) {
        play(Some(What::Hide));
        return t(format!("I'll count, {name} hides!"), format!("Je compte, {name} se cache !"));
    }
    if is(&["dance with your friend", "dance together", "danse avec your friend", "dansez ensemble"]) {
        play(Some(What::Dance));
        return t(format!("{name}, let's dance!"), format!("{name}, on danse !"));
    }
    if is(&["play ball", "play ball with your friend", "play catch", "play catch with your friend", "throw the ball", "jouez au ballon", "joue au ballon", "jouez a la balle", "joue au ballon avec your friend", "joue a la balle avec your friend"]) {
        play(Some(What::Ball));
        return t(format!("{name}, catch!"), format!("{name}, attrape !"));
    }
    if is(&["hug your friend", "give your friend a hug", "cuddle your friend", "fais un calin a your friend", "calin a your friend"]) {
        play(Some(What::Hug));
        return t(format!("Come here, {name}!"), format!("Viens là, {name} !"));
    }
    if is(&["take care of your friend", "look after your friend", "pat your friend", "comfort your friend", "occupe toi de your friend", "prends soin de your friend", "console your friend"]) {
        play(Some(What::Pat));
        return t(format!("Always. {name} is my little one."), format!("Toujours. {name}, c'est mon petit."));
    }
    if is(&["carry your friend", "take your friend on your head", "give your friend a ride", "porte your friend", "promene your friend"]) {
        play(Some(What::Ride));
        return t(format!("Hop on, {name}!"), format!("Monte, {name} !"));
    }
    if is(&["climb with your friend", "climb together", "help your friend up", "grimpe avec your friend", "grimpez ensemble", "aide your friend a grimper"]) {
        play(Some(What::Up));
        return t(format!("Up we go, {name}!"), format!("On grimpe, {name} !"));
    }
    if is(&["play with the icons", "play with an icon", "play with my icons", "play with the desktop", "joue avec les icones", "jouez avec les icones", "joue avec mes icones", "joue avec le bureau"]) {
        play(Some(What::Icon));
        return t("We only borrow one, it goes right back!".into(), "On en emprunte une, on la remet tout de suite !".into());
    }
    if is(&["learn with your friend", "learn together", "study together", "practise together", "practice together", "practise with your friend", "practice with your friend", "apprends avec your friend", "apprenez ensemble", "entrainez vous", "entrainez vous ensemble"]) {
        if !home() {
            want(Want::Here(true));
        }
        crate::school::train(true);
        return t(format!("Okay! {name} and I practise for half an hour, quietly. What one of us sees, we both learn from. Say \"stop learning\" to stop us."), format!("D'accord ! {name} et moi, on s'entraîne une demi-heure, sans te gêner. Ce que l'un voit, les deux l'apprennent. Dis « arrête d'apprendre » pour nous arrêter."));
    }
    None
}

// ---------------------------------------------------------------- what they do together

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum What {
    Hello,
    Dance,
    Read,
    Guitar,
    /// one tells the other what he read about
    Tell,
    /// they practise (school.rs), side by side
    Learn,
    Tag,
    Hide,
    // (friend_play.rs)
    /// he has fallen, and Momo comes
    Help,
    Pat,
    Hug,
    /// on Momo's head
    Ride,
    /// up a window, the last bit with a hand
    Up,
    Ball,
    /// an icon off the desktop, tossed about and put back
    Icon,
}

impl What {
    fn is_play(self) -> bool {
        matches!(self, What::Help | What::Pat | What::Hug | What::Ride | What::Up | What::Ball | What::Icon)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Stage {
    /// each does as he likes
    Apart,
    /// they go to each other
    Meet(What),
    /// and do it
    Act(What),
    /// `it` runs after the other one; `caught`: just now, he gets a head start
    Tag { it: usize, caught: bool },
    /// `seeker` counts, then looks for the other one
    Count { seeker: usize },
    Seek { seeker: usize },
    Found { seeker: usize },
}

/// Something one of them says or shows: who (0 Momo, 1 his friend).
#[derive(Clone, PartialEq, Debug)]
pub enum Shows {
    Sign(usize, String, f32),
    Stars(usize),
    Hearts(usize),
    /// something came loose or clicked into place there
    Pop((f32, f32)),
    /// Momo told him about this
    Told(String),
    /// a game is over, and he won it
    Won(usize),
}

pub struct Duo {
    stage: Stage,
    /// how long this has been going on
    since: f32,
    /// when they next do something, in seconds
    next: f32,
    last: What,
    ask: Option<Option<What>>,
    n: u32,
    tag: String,
    been: Vec<(isize, i32)>,
    /// how long the one who runs away keeps it up
    breath: f32,
    /// who comes from the left
    left: usize,
    rng: u32,
    pub play: play::Play,
}

/// what the two of them see of the day
pub struct Mood {
    /// nothing else is going on for Momo
    pub may: bool,
    /// you are not writing just now
    pub calm: bool,
    pub learning: bool,
    pub fr: bool,
}

impl Duo {
    pub fn new(seed: u32) -> Duo {
        Duo { stage: Stage::Apart, since: 0.0, next: 9.0, last: What::Guitar, ask: None, n: 0, tag: String::new(), been: vec![], breath: 5.0, left: 0, rng: seed | 1, play: play::Play::new() }
    }

    pub fn on(&self) -> bool {
        self.stage != Stage::Apart
    }

    fn luck(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng >> 8) as f32 / (1u32 << 24) as f32
    }

    fn to(&mut self, s: Stage) {
        self.stage = s;
        self.since = 0.0;
        self.n = 0;
    }

    /// Each goes his own way again. `may`: Momo has nothing else to do already.
    pub fn stop(&mut self, momo: &mut Pet, friend: &mut Pet, may: bool) {
        if !self.on() {
            return;
        }
        if may {
            momo.game_end();
        }
        momo.game_off();
        friend.game_end();
        friend.game_off();
        self.play.end(momo, friend);
        self.next = 45.0 + 75.0 * self.luck();
        self.to(Stage::Apart);
    }

    pub fn ask(&mut self, w: Option<What>) {
        self.ask = Some(w);
    }

    /// Every sixtieth of a second. `body`: how tall Momo stands, in screen pixels.
    pub fn tick(&mut self, momo: &mut Pet, friend: &mut Pet, w: &World, body: f32, m: &Mood, dt: f32) -> Vec<Shows> {
        self.since += dt;
        let mut out = vec![];
        if !m.may || momo.is_held() || friend.is_held() {
            self.stop(momo, friend, m.may && !momo.is_held());
            self.play.needs_help(friend, dt);
            return out;
        }
        // he fell on his nose: whatever else, Momo comes
        if self.play.needs_help(friend, dt) && !self.on() && momo.can_play() && !m.learning {
            momo.game_start();
            friend.game_start();
            self.last = What::Help;
            self.play_begin(What::Help, momo, friend, w, body, m, &mut out);
            return out;
        }
        let say = |en: &str, f: &str| if m.fr { f.to_string() } else { en.to_string() };
        let near = (momo.x - friend.x).hypot(momo.y - friend.y);
        // (each knows where the other one is)
        if self.on() && !matches!(self.stage, Stage::Count { .. } | Stage::Seek { .. }) || near < body * 3.0 && !self.on() && momo.idle() && friend.idle() {
            let (a, b) = ((momo.x, momo.y - body * 0.7), (friend.x, friend.y - body * 0.55));
            if self.on() || (self.since * 0.13).fract() < 0.4 {
                momo.looks_at(b.0, b.1);
                friend.looks_at(a.0, a.1);
            }
        }
        match self.stage {
            Stage::Apart => {
                // never one inside the other
                if near < body * 0.45 && momo.idle() && friend.idle() {
                    let way = if friend.x > momo.x { 1.0 } else { -1.0 };
                    let to = momo.x + way * body * 1.1;
                    let to = if to < w.floor.x0 + body || to > w.floor.x1 - body { momo.x - way * body * 1.1 } else { to };
                    friend.command("walk_to", Some(to));
                }
                let ready = momo.can_play() && friend.can_play();
                let learn = m.learning && w.user_idle < 90.0;
                let told = self.ask.is_some();
                if !ready || !told && !learn && (self.since < self.next || !m.calm || !momo.idle() || !friend.idle() || w.user_idle > 80.0) {
                    return out;
                }
                let what = if let Some(Some(a)) = self.ask {
                    a
                } else if learn {
                    What::Learn
                } else if w.music > 0.3 && !w.video {
                    What::Dance
                } else {
                    let all = if told { &[What::Tag, What::Hide, What::Ball, What::Ride, What::Up, What::Icon][..] } else { &[What::Hello, What::Read, What::Guitar, What::Tell, What::Tag, What::Tag, What::Hide, What::Pat, What::Hug, What::Ride, What::Ride, What::Up, What::Up, What::Ball, What::Ball, What::Icon, What::Icon][..] };
                    let mut a = all[(self.luck() * all.len() as f32) as usize % all.len()];
                    if a == self.last || !self.possible(a, w, body, momo.x) {
                        a = all[(self.luck() * all.len() as f32) as usize % all.len()];
                    }
                    a
                };
                let what = if self.possible(what, w, body, momo.x) { what } else { What::Ball };
                self.ask = None;
                self.last = what;
                momo.game_start();
                friend.game_start();
                self.left = usize::from(friend.x < momo.x);
                self.to(Stage::Meet(what));
            }
            Stage::Meet(what) => {
                let floor = w.floor;
                let both = momo.can_play() && friend.can_play();
                if self.n == 0 && self.since > 1.2 && both {
                    self.n = 1;
                    // on what they both stand on, or down on the taskbar
                    let same = momo.on_what() == friend.on_what() && momo.on_what().is_some_and(|i| i > 0) && !matches!(what, What::Tag | What::Hide | What::Icon | What::Up);
                    let g = momo.on_what().filter(|_| same).and_then(|i| w.ground(i, momo.x)).filter(|g| g.x1 - g.x0 > body * 3.0).unwrap_or(floor);
                    let half = body * 0.5;
                    let mid = ((momo.x + friend.x) / 2.0).clamp(g.x0 + body * 1.3, (g.x1 - body * 1.3).max(g.x0 + body * 1.3));
                    let side = if self.left == 0 { -1.0 } else { 1.0 };
                    momo.errand_go(g.id, mid + side * half);
                    friend.errand_go(g.id, mid - side * half);
                }
                let there = self.n == 1 && both && !momo.on_his_way() && !friend.on_his_way();
                if there && (momo.x - friend.x).abs() < body * 2.2 && (momo.y - friend.y).abs() < body * 0.5 {
                    if what.is_play() {
                        self.play_begin(what, momo, friend, w, body, m, &mut out);
                    } else {
                        self.begin(what, momo, friend, m, &mut out);
                    }
                } else if self.since > 25.0 {
                    self.stop(momo, friend, true); // (no way to each other)
                }
            }
            Stage::Act(what) if what.is_play() => {
                if self.play_on(what, momo, friend, w, body, m, dt, &mut out) {
                    self.stop(momo, friend, true);
                }
            }
            Stage::Act(what) => {
                if what == What::Learn && m.learning && self.since < 1800.0 {
                    for p in [momo, friend] {
                        if p.errand_did() && p.can_play() {
                            p.game_steps(&[("type", 12.0), ("think", 0.0), ("type", 9.0)]);
                        }
                    }
                } else if what == What::Learn && self.n == 0 {
                    self.n = 1;
                    momo.game_steps(&[("cheer", 0.0)]);
                    friend.game_steps(&[("cheer", 0.0)]);
                    out.push(Shows::Stars(0));
                } else if what == What::Tell && self.n == 0 && self.since > 2.6 {
                    self.n = 1;
                    out.push(Shows::Sign(1, self.tag.clone(), 3.0));
                } else if momo.errand_did() && friend.errand_did() || self.since > 45.0 && what != What::Learn {
                    self.stop(momo, friend, true);
                }
            }
            Stage::Tag { it, caught } => {
                let d = friend.x - momo.x;
                let (gap, body) = (d.abs(), body);
                let (hunter, runner, way) = if it == 0 { (momo, friend, d.signum()) } else { (friend, momo, -d.signum()) };
                if caught {
                    if self.since > 1.5 && hunter.errand_did() && runner.errand_did() || self.since > 6.0 {
                        if self.n >= 4 {
                            // (whoever was caught last has lost)
                            let won = 1 - it;
                            hunter.game_do(&["laugh"]);
                            runner.game_do(&["cheer"]);
                            out.push(Shows::Won(won));
                            out.push(Shows::Stars(won));
                            self.to(Stage::Act(What::Tag));
                        } else {
                            self.breath = 2.0 + 4.0 * self.luck();
                            (self.stage, self.since) = (Stage::Tag { it, caught: false }, 0.0);
                        }
                    } else if self.since > 0.7 {
                        // (away, before he comes)
                        run_off(runner, way, w, body, true);
                    }
                    return out;
                }
                let level = (hunter.y - runner.y).abs() < body * 0.45;
                if gap < body * 0.5 && level && self.since > 0.4 && hunter.can_play() && runner.can_play() {
                    // tag! now it's the other one's turn
                    out.push(Shows::Sign(it, say("Got you!", "Touché !"), 1.6));
                    out.push(Shows::Stars(1 - it));
                    hunter.game_steps(&[("giggle", 0.0)]);
                    runner.game_steps(&[("surprised", 0.0)]);
                    (self.stage, self.since, self.n) = (Stage::Tag { it: 1 - it, caught: true }, 0.0, self.n + 1);
                    return out;
                }
                if self.since > 20.0 {
                    // too quick for him
                    out.push(Shows::Sign(1 - it, say("Too slow!", "Trop lent !"), 2.0));
                    out.push(Shows::Won(1 - it));
                    runner.game_steps(&[("laugh", 0.0)]);
                    hunter.game_steps(&[("shrug", 0.0)]);
                    self.to(Stage::Act(What::Tag));
                    return out;
                }
                // (right through him: he doesn't slow down before he gets there)
                hunter.game_run((runner.x + way * body).clamp(w.floor.x0 + 20.0, w.floor.x1 - 20.0), true);
                // he waits until it gets close; in a corner he jumps over
                let room = if way > 0.0 { w.floor.x1 - runner.x } else { runner.x - w.floor.x0 };
                if room < body * 1.4 && gap < body * 1.5 && gap > body * 0.6 && self.since > 1.0 {
                    if self.luck() < 0.06 {
                        runner.game_leap(-way);
                    }
                } else if gap < body * 1.5 || runner.on_his_way() && gap < body * 3.2 {
                    // (after a while he is out of breath)
                    if self.since < self.breath {
                        run_off(runner, way, w, body, true);
                    } else if runner.on_his_way() {
                        runner.game_run(runner.x + way * body * 0.2, false);
                    }
                }
            }
            Stage::Count { seeker } => {
                let (s, h) = if seeker == 0 { (momo, friend) } else { (friend, momo) };
                if s.can_play() && !s.on_his_way() {
                    s.game_keep("count");
                }
                let tries = (self.since / 4.0) as u32 + 1;
                if h.waits() && tries > self.n {
                    self.n = tries;
                    h.game_hide(w, tries > 2);
                }
                if h.hidden() && self.since > 5.0 {
                    out.push(Shows::Sign(seeker, say("Here I come!", "J'arrive !"), 1.6));
                    h.game_pace(1.4);
                    s.game_steps(&[("surprised", 0.0)]);
                    self.been.clear();
                    self.to(Stage::Seek { seeker });
                } else if self.since > 40.0 {
                    // (nowhere to hide: another time)
                    if seeker == 0 { self.stop(s, h, true) } else { self.stop(h, s, true) }
                }
            }
            Stage::Seek { seeker } => {
                let (s, h) = if seeker == 0 { (momo, friend) } else { (friend, momo) };
                let close = (s.x - h.x).abs() < body * 1.1 && (s.y - h.y).abs() < body * 1.2;
                let found = close && s.can_play() && self.since > 1.0;
                if found || !h.hidden() || self.since > 50.0 {
                    let won = if found { seeker } else { 1 - seeker };
                    out.push(Shows::Won(won));
                    out.push(Shows::Stars(won));
                    out.push(if found { Shows::Sign(seeker, say("Found you!", "Trouvé !"), 1.8) } else { Shows::Sign(1 - seeker, say("Here I am!", "Je suis là !"), 1.8) });
                    h.game_out();
                    s.game_steps(&[(if found { "point" } else { "shrug" }, 0.0), (if found { "laugh" } else { "clap" }, 0.0)]);
                    self.to(Stage::Found { seeker });
                    return out;
                }
                if s.can_play() && !s.on_his_way() {
                    if s.game_there() {
                        s.game_do(&["seek"]);
                    } else if s.errand_did() {
                        s.game_go(w, None, &mut self.been);
                    }
                }
            }
            Stage::Found { seeker } => {
                let (s, h) = if seeker == 0 { (momo, friend) } else { (friend, momo) };
                if self.n == 0 && h.can_play() {
                    self.n = 1;
                    h.game_steps(&[("giggle", 0.0)]);
                }
                if self.n == 1 && s.errand_did() && h.errand_did() || self.since > 9.0 {
                    if seeker == 0 { self.stop(s, h, true) } else { self.stop(h, s, true) }
                }
            }
        }
        out
    }

    /// They stand before each other.
    fn begin(&mut self, what: What, momo: &mut Pet, friend: &mut Pet, m: &Mood, out: &mut Vec<Shows>) {
        let say = |en: &str, f: &str| if m.fr { f.to_string() } else { en.to_string() };
        let first = usize::from(self.luck() < 0.5);
        self.to(Stage::Act(what));
        let (one, two) = if first == 0 { (momo, friend) } else { (friend, momo) };
        match what {
            What::Hello => {
                one.game_steps(&[("wave", 0.0), ("giggle", 0.0)]);
                two.game_steps(&[("idle", 0.7), ("wave", 0.0), (["bow", "happy", "spin"][(self.luck() * 2.99) as usize], 0.0)]);
            }
            What::Dance => {
                let d = ["dance", "twist", "robot"][(self.luck() * 2.99) as usize];
                one.game_steps(&[(d, 5.0), ("dance", 5.0), ("spin", 0.0)]);
                two.game_steps(&[(d, 5.0), ("dance", 5.0), ("cheer", 0.0)]);
            }
            What::Read => {
                one.game_steps(&[("sit_down", 0.0), ("read", 14.0), ("stand_up", 0.0)]);
                two.game_steps(&[("sit_down", 0.0), ("read", 8.0), ("think", 0.0), ("read", 4.0), ("stand_up", 0.0)]);
            }
            What::Guitar => {
                one.game_steps(&[("sit_down", 0.0), ("guitar", 11.0), ("stand_up", 0.0), ("bow", 0.0)]);
                two.game_steps(&[("sit_down", 0.0), ("bop", 11.0), ("stand_up", 0.0), ("clap", 0.0)]);
            }
            What::Tell => {
                // (always Momo: he is the one who reads)
                let (momo, friend) = if first == 0 { (one, two) } else { (two, one) };
                match crate::library::one(self.luck()).filter(|t| !t.is_empty()) {
                    Some(t) => {
                        let short: String = t.chars().take(20).collect();
                        out.push(Shows::Sign(0, format!("{short}?"), 2.6));
                        out.push(Shows::Told(t));
                        self.tag = say("Tell me more!", "Raconte !");
                    }
                    None => {
                        out.push(Shows::Sign(0, say("Guess what!", "Devine quoi !"), 2.4));
                        self.tag = say("What? What?", "Quoi ? Quoi ?");
                    }
                }
                momo.game_steps(&[("point", 0.0), ("nod", 0.0), ("giggle", 0.0)]);
                friend.game_steps(&[("think", 0.0), ("surprised", 0.0), ("clap", 0.0)]);
            }
            What::Learn => {
                one.game_steps(&[("sit_down", 0.0)]);
                two.game_steps(&[("sit_down", 0.0)]);
                out.push(Shows::Sign(0, say("Let's practise!", "On s'entraîne !"), 2.5));
            }
            What::Tag => {
                one.game_steps(&[("point", 0.0)]);
                two.game_steps(&[("giggle", 0.0)]);
                out.push(Shows::Sign(first, say("Tag!", "Chat !"), 1.6));
                self.stage = Stage::Tag { it: first, caught: true };
            }
            What::Hide => {
                one.game_do(&["count"]);
                out.push(Shows::Sign(first, say("I count!", "Je compte !"), 2.0));
                self.stage = Stage::Count { seeker: first };
            }
            // (friend_play.rs)
            What::Help | What::Pat | What::Hug | What::Ride | What::Up | What::Ball | What::Icon => {}
        }
    }
}

/// Away from the other one, as far as there is room.
fn run_off(p: &mut Pet, way: f32, w: &World, body: f32, fast: bool) {
    let to = if way > 0.0 { w.floor.x1 - body * 0.8 } else { w.floor.x0 + body * 0.8 };
    p.game_run(to, fast);
}

// ---------------------------------------------------------------- his window

enum Input {
    Down,
    Up,
    Menu,
}

thread_local! {
    static INPUT: RefCell<Vec<Input>> = const { RefCell::new(Vec::new()) };
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let push = |i| INPUT.with(|q| q.borrow_mut().push(i));
    match msg {
        WM_LBUTTONDOWN => {
            let _ = SetCapture(hwnd);
            push(Input::Down);
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
            push(Input::Up);
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            push(Input::Menu);
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// How big he is, and the canvas he is drawn on (as Momo's in main.rs).
#[derive(Clone, Copy)]
pub struct Size {
    pub height: f32,
    pub tall: f32,
    pub zoom: f32,
    pub cw: usize,
    pub ch: usize,
    pub feet: (f32, f32),
}

/// He, while he is here.
struct Body {
    hwnd: HWND,
    screen: HDC,
    mem: HDC,
    dib: HBITMAP,
    bits: *mut u32,
    pet: Pet,
    actor: Actor,
    fx: Fx,
    spot: fx::Spot,
    canvas: Canvas,
    worn: Outfit,
    was_at: (f32, f32),
    was_in: (f32, f32, f32, f32),
    was_origin: (f32, f32),
    drawn: u32,
    down: Option<(f32, f32)>,
    tucked: Option<isize>,
    top_at: Instant,
    seen: bool,
}

impl Body {
    unsafe fn new(anims: &[Anim], s: Size, at: (f32, f32), soul: Soul) -> Option<Body> {
        let hinst: HINSTANCE = GetModuleHandleW(None).ok()?.into();
        let class = w!("MomoFriend");
        let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: hinst, lpszClassName: class, hCursor: LoadCursorW(None, IDC_HAND).unwrap_or_default(), ..Default::default() };
        RegisterClassW(&wc);
        // (without a title: what looks at windows takes him for see-through, as he is)
        let hwnd = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class, w!(""), WS_POPUP, 0, 0, s.cw as i32, s.ch as i32, None, None, Some(hinst), None).ok()?;
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: s.cw as i32, biHeight: -(s.ch as i32), biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let dib = match CreateDIBSection(Some(mem), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(d) if !bits.is_null() => d,
            _ => {
                let _ = DeleteDC(mem);
                ReleaseDC(None, screen);
                let _ = DestroyWindow(hwnd);
                return None;
            }
        };
        SelectObject(mem, dib.into());
        let mut actor = Actor::new();
        let worn = soul.outfit;
        actor.wear(worn);
        Some(Body {
            hwnd,
            screen,
            mem,
            dib,
            bits: bits as *mut u32,
            pet: Pet::new(anims, s.height, s.zoom, at.0, at.1, soul),
            actor,
            fx: Fx::new(s.zoom),
            spot: fx::Spot { feet: at, head: at, side: 1.0, body: s.height },
            canvas: Canvas::new(s.cw, s.ch),
            worn,
            was_at: at,
            was_in: (0.0, 0.0, 0.0, 0.0),
            was_origin: (0.0, 0.0),
            drawn: 999,
            down: None,
            tucked: None,
            top_at: Instant::now(),
            seen: false,
        })
    }

    /// One moment of him: drawn when he has visibly moved, else only his window goes along.
    unsafe fn draw(&mut self, anims: &[Anim], w: &World, s: Size, dressed: bool, dt: f32) {
        let look = self.pet.look(anims, w);
        let a = &anims[look.anim];
        let tall = s.tall * self.worn.scale();
        let px = tall / (TOP - FEET);
        let v = ((look.at.0 - self.was_at.0) / px / dt.max(0.004), (self.was_at.1 - look.at.1) / px / dt.max(0.004));
        self.was_at = look.at;
        let jumped = v.0.abs() > 160.0 || v.1.abs() > 160.0;
        let eyes = (look.at.0, look.at.1 - tall * 0.72);
        self.actor.update(dt, &Now {
            name: &a.name,
            t: look.t,
            secs: a.duration(),
            side: a.view == View::Side,
            facing: self.pet.facing(),
            speed: if jumped { (0.0, 0.0) } else { v },
            pointer: ((w.cursor.0 - eyes.0) / px, (eyes.1 - w.cursor.1) / px),
            rested: w.user_idle,
            beat: w.beat && w.music > 0.3,
            landed: self.pet.landed,
            wall: look.wall,
            edge: look.edge.map(|e| FEET + e / px),
            dressed,
            mood: 0.4,
            live: self.pet.live(),
            ..Default::default()
        });
        self.fx.mood(&a.name, look.t, dt, &self.spot);
        self.fx.tick(dt, &self.spot, self.pet.running(), self.pet.landed, false);
        self.drawn += 1;
        let origin = ((self.pet.x - s.feet.0).round(), (self.pet.y - s.feet.1).round());
        let within = (look.at.0 - origin.0, look.at.1 - origin.1, look.rot, look.shadow);
        let b = self.was_in;
        let shift = (within.0 - b.0).abs().max((within.1 - b.1).abs()).max((within.2 - b.2).abs() * tall).max((within.3 - b.3).abs() * 20.0);
        let far = self.actor.far(px);
        let around = self.fx.showing() || self.pet.below().is_some();
        let gap = match self.pet.live().filter(|_| !self.pet.asleep()) {
            _ if self.pet.asleep() => 5,
            Some(l) => l.gap(far),
            None if self.pet.idle() && !self.fx.showing() || matches!(a.name.as_str(), "read" | "sit" | "think" | "type" | "yawn") => 3,
            None => 2,
        };
        if !(far > 0.6 || shift > 0.8 || around || self.drawn > 240) || self.drawn < gap {
            let steps = self.pet.live().is_some_and(|l| l.steps());
            if origin != self.was_origin && !(steps && self.drawn < gap) {
                self.was_origin = origin;
                let _ = SetWindowPos(self.hwnd, None, origin.0 as i32, origin.1 as i32, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            }
            return;
        }
        (self.drawn, self.was_in, self.was_origin) = (0, within, origin);
        self.canvas.clear();
        let sw = 46.0 * (s.height / 150.0) * self.worn.scale() * (0.5 + 0.5 * look.shadow);
        self.canvas.shadow(self.pet.x - origin.0, look.shadow_y - origin.1 - 2.0, sw, sw * 0.22, look.shadow * 0.9);
        self.actor.draw(&mut self.canvas, (look.at.0 - origin.0, look.at.1 - origin.1), tall, self.pet.is_held(), look.rot);
        self.spot = fx::Spot { feet: look.at, head: (self.actor.head.0 + origin.0, self.actor.head.1 + origin.1), side: self.pet.side(&look), body: s.height };
        if let Some(y) = self.pet.below() {
            self.canvas.cut(y - origin.1);
        } else if self.pet.behind().is_none() {
            self.fx.draw(&mut self.canvas, &self.spot, origin);
        }
        std::ptr::copy_nonoverlapping(self.canvas.px.as_ptr(), self.bits, s.cw * s.ch);
        let (pos, size, src) = (POINT { x: origin.0 as i32, y: origin.1 as i32 }, SIZE { cx: s.cw as i32, cy: s.ch as i32 }, POINT::default());
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        let _ = UpdateLayeredWindow(self.hwnd, Some(self.screen), Some(&pos), Some(&size), Some(self.mem), Some(&src), COLORREF(0), Some(&blend), ULW_ALPHA);
        if !self.seen && std::env::var_os("MOMO_UNSEEN").is_none() {
            self.seen = true;
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        }
        // tucked in just behind a window, else above everything
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        match self.pet.behind() {
            Some(id) if self.tucked != Some(id) || self.top_at.elapsed() > Duration::from_secs(1) => {
                if self.tucked.is_none() {
                    let _ = SetWindowPos(self.hwnd, Some(HWND_NOTOPMOST), 0, 0, 0, 0, flags);
                }
                (self.tucked, self.top_at) = (Some(id), Instant::now());
                let _ = SetWindowPos(self.hwnd, Some(HWND(id as *mut _)), 0, 0, 0, 0, flags);
            }
            None if self.tucked.is_some() || self.top_at.elapsed() > Duration::from_secs(2) => {
                (self.tucked, self.top_at) = (None, Instant::now());
                let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, flags);
            }
            _ => {}
        }
    }
}

impl Drop for Body {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
            let _ = DeleteDC(self.mem);
            let _ = DeleteObject(self.dib.into());
            ReleaseDC(None, self.screen);
        }
    }
}

pub struct Friend {
    home: Home,
    body: Option<Body>,
    duo: Duo,
    size: Size,
    saved: Instant,
    /// what they play with, in a window of its own
    prop: Option<(bool, fx::Flyer)>,
    looked: Instant,
    momo: HWND,
}

impl Friend {
    pub fn new(size: Size, momo: HWND) -> Friend {
        let home = load();
        *NAME.lock().unwrap_or_else(|e| e.into_inner()) = home.name.clone();
        HERE.store(home.here, Ordering::Relaxed);
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_nanos() as u32);
        Friend { home, body: None, duo: Duo::new(seed), size, saved: Instant::now(), prop: None, looked: Instant::now(), momo }
    }

    /// They are at something together.
    pub fn at_it(&self) -> bool {
        self.duo.on()
    }

    /// Momo is wanted elsewhere: now.
    pub fn stop(&mut self, momo: &mut Pet) {
        if let Some(b) = &mut self.body {
            self.duo.stop(momo, &mut b.pet, true);
        }
        self.icons();
        self.prop = None;
    }

    /// Desktop Hub stops drawing the icon they have, and draws it again.
    fn icons(&mut self) {
        for (id, on) in self.duo.play.lifts.drain(..) {
            crate::ws::to_hub(serde_json::json!({ "do": "icon", "name": id, "on": on }));
        }
    }

    pub fn save(&mut self) {
        if let Some(b) = &self.body {
            self.home.soul = b.pet.soul.clone();
        }
        save(&self.home);
    }

    unsafe fn menu(&self, hwnd: HWND) -> u32 {
        let Ok(m) = CreatePopupMenu() else { return 0 };
        let wide = |s: String| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let items = [(1, format!("{} and Momo: play tag", self.home.name)), (2, "Play hide and seek together".into()), (3, "Dance together".into()), (4, "Practise together".into()), (7, "Play ball".into()), (8, "Ride on Momo's head".into()), (9, "Climb a window together".into()), (10, "Play with a desktop icon".into()), (5, "Another look".into()), (6, "Go home for now".to_string())];
        for (i, t) in items {
            let t = wide(t);
            let _ = AppendMenuW(m, MF_STRING, i, PCWSTR(t.as_ptr()));
        }
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let _ = SetForegroundWindow(hwnd);
        let c = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY, p.x, p.y, Some(0), hwnd, None);
        let _ = DestroyMenu(m);
        c.0 as u32
    }

    /// Every turn of the loop in main.rs. `away`: a game is on, he keeps out of the way.
    #[allow(clippy::too_many_arguments)]
    pub fn tick(&mut self, anims: &[Anim], w: &World, momo: &mut Pet, momo_fx: &mut Fx, m: &Mood, dressed: bool, away: bool, dt: f32) {
        for want in std::mem::take(&mut *WANT.lock().unwrap_or_else(|e| e.into_inner())) {
            match want {
                Want::Here(on) => {
                    self.home.here = on;
                    HERE.store(on, Ordering::Relaxed);
                }
                Want::Name(n) => self.home.name = n,
                Want::Look => {
                    if let Some(b) = &mut self.body {
                        let mut luck = {
                            let d = &mut self.duo;
                            move || d.luck()
                        };
                        b.worn.surprise(&mut luck);
                        b.pet.soul.outfit = b.worn;
                        b.actor.wear(b.worn);
                        b.drawn = 999;
                        b.fx.burst(&["star", "spark"], (b.pet.x, b.pet.y - self.size.height * 0.5), 12);
                    }
                }
                Want::Play(p) => self.duo.ask(p),
            }
            self.save();
        }
        if away || !self.home.here {
            if self.body.is_some() {
                self.save();
                self.stop(momo);
                self.body = None;
            }
            return;
        }
        let s = self.size;
        if self.body.is_none() {
            // he drops in, not on Momo's head
            let mid = (w.floor.x0 + w.floor.x1) / 2.0;
            let x = momo.x + if momo.x > mid { -3.0 } else { 3.0 } * s.height;
            self.body = unsafe { Body::new(anims, s, (x, w.floor.y - s.height * 6.0), self.home.soul.clone()) };
            if self.body.is_none() {
                // (no room for him: not again and again)
                self.home.here = false;
                HERE.store(false, Ordering::Relaxed);
            }
            return;
        }
        let Some(b) = &mut self.body else { return };

        // what comes from outside is Momo's: messages, what you write, the line you write on
        let mut his = w.clone();
        (his.caret, his.perching, his.perch_new, his.message, his.sent, his.music_app) = (None, false, false, None, false, None);
        (his.typing, his.typing_in) = (0.0, None);

        let cur = w.cursor;
        let mut menu = false;
        for i in INPUT.with(|q| std::mem::take(&mut *q.borrow_mut())) {
            match i {
                Input::Down => b.down = Some(cur),
                Input::Up => {
                    if b.pet.is_held() {
                        b.pet.release();
                    } else if b.down.is_some() {
                        self.duo.stop(momo, &mut b.pet, m.may);
                        b.pet.poke();
                        b.fx.sign(&if m.fr { format!("Moi, c'est {} !", self.home.name) } else { format!("I'm {}!", self.home.name) }, 2.2);
                    }
                    b.down = None;
                }
                Input::Menu => menu = true,
            }
        }
        if let Some(p) = b.down {
            if !b.pet.is_held() && ((cur.0 - p.0).abs() > 5.0 || (cur.1 - p.1).abs() > 5.0) {
                self.duo.stop(momo, &mut b.pet, m.may);
                b.pet.pick_up(anims, p);
            }
            if b.pet.is_held() {
                b.pet.drag(anims, cur);
            }
        }

        b.pet.scale = b.worn.scale();
        b.pet.update(anims, &his, dt);
        // (Momo went to another screen: he comes along)
        if !b.pet.is_held() && (b.pet.x < w.floor.x0 - 60.0 || b.pet.x > w.floor.x1 + 60.0 || b.pet.y > w.floor.y + 60.0) {
            self.duo.stop(momo, &mut b.pet, m.may);
            let x = (momo.x + 2.0 * s.height).clamp(w.floor.x0 + s.height, w.floor.x1 - s.height);
            b.pet.come(x, w.floor.y - s.height * 5.0);
        }
        // (is an icon free to play with?)
        if !self.duo.on() && self.looked.elapsed() > Duration::from_secs(4) {
            self.looked = Instant::now();
            let luck = self.duo.luck();
            self.duo.play.spare = play::free_icon(luck);
        }
        for shows in self.duo.tick(momo, &mut b.pet, &his, s.height, m, dt) {
            match shows {
                Shows::Sign(0, t, secs) => momo_fx.sign(&t, secs),
                Shows::Sign(_, t, secs) => b.fx.sign(&t, secs),
                Shows::Stars(i) => {
                    let (f, p) = if i == 0 { (&mut *momo_fx, &*momo) } else { (&mut b.fx, &b.pet) };
                    f.burst(&["star", "spark"], (p.x, p.y - s.height * 0.7), 9);
                }
                Shows::Hearts(i) => {
                    let (f, p) = if i == 0 { (&mut *momo_fx, &*momo) } else { (&mut b.fx, &b.pet) };
                    let at = p.head_at();
                    f.burst(&["heart"], (at.0, at.1 + 6.0), 6);
                }
                Shows::Pop(at) => momo_fx.pop(at),
                Shows::Told(t) => {
                    if !self.home.knows.contains(&t) {
                        self.home.knows.push(t);
                        let n = self.home.knows.len().saturating_sub(60);
                        self.home.knows.drain(..n);
                    }
                }
                Shows::Won(i) => {
                    self.home.played += 1;
                    self.home.won += i as u32;
                }
            }
        }
        // up on Momo's head he is right behind him: his face stays free
        if b.pet.rides() && b.top_at.elapsed() > Duration::from_millis(150) {
            b.top_at = Instant::now();
            unsafe {
                let _ = SetWindowPos(b.hwnd, Some(self.momo), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
        unsafe { b.draw(anims, &his, s, dressed, dt) };
        let hwnd = b.hwnd;
        // the ball, or the icon
        match self.duo.play.prop {
            Some(p) => {
                if self.prop.as_ref().is_none_or(|q| q.0 != p.icon) {
                    let pic = if p.icon { self.duo.play.taken().and_then(play::picture) } else { Some(play::ball((s.height * 0.23) as usize)) };
                    self.prop = pic.and_then(fx::Flyer::still).map(|f| (p.icon, f));
                }
                if let Some((_, f)) = &mut self.prop {
                    f.put(p.at, p.rot);
                }
            }
            None => self.prop = None,
        }
        self.icons();
        if menu {
            match unsafe { self.menu(hwnd) } {
                1 => want(Want::Play(Some(What::Tag))),
                2 => want(Want::Play(Some(What::Hide))),
                3 => want(Want::Play(Some(What::Dance))),
                7 => want(Want::Play(Some(What::Ball))),
                8 => want(Want::Play(Some(What::Ride))),
                9 => want(Want::Play(Some(What::Up))),
                10 => want(Want::Play(Some(What::Icon))),
                4 => crate::school::train(true),
                5 => want(Want::Look),
                6 => want(Want::Here(false)),
                _ => {}
            }
        }
        if self.saved.elapsed() > Duration::from_secs(60) {
            self.saved = Instant::now();
            self.save();
        }
    }
}

#[cfg(test)]
#[path = "friend_tests.rs"]
mod tests;
