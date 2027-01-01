//! Momo's brain and body. A little cat in a hoodie with a personality of his own (curious, playful,
//! shy, lazy, cuddly: rolled once, then remembered between runs), moods (energy, boredom,
//! affection) and goals (go somewhere, then do something there).
//!
//! What he notices (main.rs and senses.rs fill in the World every frame):
//! - the pointer: watches it, sniffs it, chases and pounces on it when it zooms by low, loves
//!   being "petted" (pointer resting on him), waves when it comes close;
//! - windows: every window top he can see is somewhere to go. He jumps up to the low ones,
//!   climbs up the side of the high ones, hops down, rides along when you drag a window, and
//!   falls with a fright when it closes. Folders are his hiding places: he slips in behind
//!   one and peeks out;
//! - sound: bops to the beat, goes to dance on top of the music app, sits and watches videos;
//! - typing: comes to sit on the line you are typing (or on the window), cheers on Enter;
//! - messages: a new unread count or a notification makes him rush over to it;
//! - switching apps / pages: comes to sniff the new window, looks around when the page changes;
//! - you: naps when you're away, wakes when you're back, sleepier at night.
//!
//! Knows nothing about Windows.

use crate::anim::{Anim, View};
use crate::figure::{FEET, TOP};
use crate::live::{heave, Act, Ask, Live, Wall, DANGLE, HIGH};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// What a place is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Spot {
    #[default]
    Floor,
    Window,
    Folder,
    Browser,
    Music,
    Video,
    Chat,
    Editor,
    Toast,
    Caret,
    /// one of Desktop Hub's desktop widgets
    Widget,
}

/// This many seconds without anybody, and he naps even with music on (it may be a game's).
const ALONE: f32 = 180.0;

/// Something he can stand on: the floor above the taskbar, a window top, the text line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ground {
    pub y: f32,
    pub x0: f32,
    pub x1: f32,
    /// 0 = the desktop floor, -1 = the line being typed, else the window's handle
    pub id: isize,
    pub kind: Spot,
    /// the window's bottom edge (where climbing starts)
    pub bottom: f32,
    /// the window's sides, when he can climb them
    pub wall_l: Option<f32>,
    pub wall_r: Option<f32>,
}

impl Ground {
    pub fn floor(y: f32, x0: f32, x1: f32) -> Ground {
        Ground { y, x0, x1, id: 0, kind: Spot::Floor, bottom: y, wall_l: None, wall_r: None }
    }
    fn mid(&self) -> f32 {
        (self.x0 + self.x1) * 0.5
    }
    fn has(&self, x: f32) -> bool {
        x >= self.x0 && x <= self.x1
    }
    fn same(&self, o: &Ground) -> bool {
        self.id == o.id && (self.y - o.y).abs() < 2.0 && self.x0 < o.x1 && o.x0 < self.x1
    }
}

#[derive(Clone)]
pub struct World {
    pub floor: Ground,
    /// every window top he could stand on
    pub ledges: Vec<Ground>,
    /// the line being typed, when the app shows its text cursor
    pub caret: Option<Ground>,
    pub cursor: (f32, f32),
    /// seconds since the user last touched the mouse or keyboard
    pub user_idle: f32,
    pub night: bool,
    /// music has been playing for a bit: 0..1
    pub music: f32,
    pub beat: bool,
    pub music_at: Option<isize>,
    pub video: bool,
    /// keys per second
    pub typing: f32,
    pub typing_in: Option<isize>,
    pub sent: bool,
    pub message: Option<isize>,
    pub fg: Option<isize>,
    pub fg_changed: bool,
    pub page_changed: bool,
    /// a music app (Spotify...) just opened
    pub music_app: Option<isize>,
    /// Desktop Hub's search field just opened (it is the caret ground meanwhile)
    pub perch_new: bool,
    /// Desktop Hub's search field is open
    pub perching: bool,
}

impl World {
    /// the place with this id, the piece of it nearest to x
    pub fn ground(&self, id: isize, x: f32) -> Option<Ground> {
        match id {
            0 => Some(self.floor),
            -1 => self.caret,
            _ => {
                let d = |g: &&Ground| if g.has(x) { 0.0 } else { (g.x0 - x).abs().min((g.x1 - x).abs()) };
                self.ledges.iter().filter(|g| g.id == id).min_by(|a, b| d(a).total_cmp(&d(b))).copied()
            }
        }
    }
    fn all(&self) -> impl Iterator<Item = &Ground> {
        self.ledges.iter().chain(self.caret.iter()).chain(std::iter::once(&self.floor))
    }
}

/// Who he is. Rolled once, then saved and loaded by main.rs.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Soul {
    pub curious: f32,
    pub playful: f32,
    pub shy: f32,
    pub lazy: f32,
    pub cuddly: f32,
    /// grows with petting and play, 0..1
    pub affection: f32,
    pub pets: u32,
    pub songs: u32,
    pub hides: u32,
    pub messages: u32,
    pub climbs: u32,
    /// may he open a folder by himself now and then (to hide in it)?
    pub opens_folders: bool,
    /// his Christmas clothes: on, off, or by themselves in the holidays (not chosen)
    pub clothes: Option<bool>,
    /// what he looks like, as you chose
    pub outfit: crate::outfit::Outfit,
}

impl Default for Soul {
    fn default() -> Self {
        Soul::roll(0x9E37_79B9_7F4A_7C15)
    }
}

impl Soul {
    pub fn roll(seed: u64) -> Soul {
        let mut r = seed | 1;
        let mut f = move || {
            r ^= r << 13;
            r ^= r >> 7;
            r ^= r << 17;
            0.15 + 0.8 * ((r >> 40) as f32 / (1u64 << 24) as f32)
        };
        Soul {
            curious: f(),
            playful: f(),
            shy: f(),
            lazy: f(),
            cuddly: f(),
            affection: 0.3,
            pets: 0,
            songs: 0,
            hides: 0,
            messages: 0,
            climbs: 0,
            opens_folders: true,
            clothes: None,
            outfit: Default::default(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode {
    /// playing the queue of little actions
    Seq,
    Walk { target: f32, run: bool, chase: bool },
    /// crouching before a hop: takes off with this speed when the crouch ends
    Crouch { vx: f32, vy: f32, leap: bool },
    Held,
    Fall,
    /// going up a window's side; side = +1 when the wall is on his right
    Climb { id: isize, side: f32, latched: bool },
    /// tucked in behind a window (a folder), peeking out now and then
    Hide { id: isize, until: f32 },
    /// hanging by one hand from your pointer
    Hang { until: f32 },
    /// on somebody's head: he is taken along
    Ride,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum FallKind {
    Air,
    Scared,
    Tumble,
    Leap,
}

/// why he is going somewhere: what he does when he gets there
#[derive(Clone, Copy, PartialEq, Debug)]
enum Why {
    Explore,
    Hide,
    Dance,
    Watch,
    Read,
    Message,
    Visit,
    Errand,
}

#[derive(Clone, Copy, Debug)]
struct Goal {
    id: isize,
    x: f32,
    why: Why,
    tries: u8,
    since: f32,
}

/// One action in his queue: an animation, for a while (looping ones) or once.
/// Special names: "watch" = look at the pointer, "hop_off" = hop down from a window edge,
/// "jump_to" / "climb" = the next leg of the way to his goal, "hide_in" = slip behind the window.
#[derive(Clone, Debug)]
struct Step {
    anim: &'static str,
    secs: Option<f32>,
}

/// how he leans, hanging by one hand
const TILT: f32 = -0.50;

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn once(anim: &'static str) -> Step {
    Step { anim, secs: None }
}
fn for_(anim: &'static str, secs: f32) -> Step {
    Step { anim, secs: Some(secs) }
}

/// A damped spring towards a target (only for the smooth, non-pixel style).
#[derive(Default, Clone, Copy)]
struct Spring {
    v: f32,
    vel: f32,
}

impl Spring {
    fn step(&mut self, target: f32, k: f32, damp: f32, dt: f32) {
        let a = -k * (self.v - target) - damp * self.vel;
        self.vel += a * dt;
        self.v += self.vel * dt;
    }
}

/// What to draw this frame.
pub struct Look {
    pub anim: usize,
    pub t: f32,
    pub sx: f32,
    pub sy: f32,
    pub rot: f32,
    pub pivot: (f32, f32),
    pub at: (f32, f32),
    pub shadow: f32,
    pub shadow_y: f32,
    /// climbing a wall
    pub wall: bool,
    /// peeking over an edge, this far above his feet
    pub edge: Option<f32>,
}

pub struct Pet {
    pub x: f32,
    pub y: f32,
    pub soul: Soul,
    vx: f32,
    vy: f32,
    /// -1 facing left, +1 facing right
    facing: f32,
    mode: Mode,
    fall: FallKind,
    anim: usize,
    t: f32,
    step_left: Option<f32>,
    queue: VecDeque<Step>,
    on: Option<Ground>,
    swing: Spring,
    squash: Spring,
    clock: f32,
    rng: u64,
    /// size unit for distances and speeds: 1.0 = a 150 px tall frame
    k: f32,
    /// how tall he stands, screen pixels
    body: f32,
    /// screen pixels per art pixel
    unit: f32,
    grab: (f32, f32),
    grab_at: (f32, f32),
    drag_hist: Vec<(f32, f32, f32)>,
    names: Vec<String>,
    views: Vec<View>,
    /// a walk that starts once he has got up ("rise")
    pending_walk: Option<(f32, bool, bool)>,
    // where he is going
    goal: Option<Goal>,
    jump: Option<(f32, f32)>,
    climb: Option<(isize, f32)>,
    /// a ground he jumps through (down off it) without landing on it
    pass_through: Option<isize>,
    // hiding
    sink: f32,
    sink_to: f32,
    pokes: u8,
    poked: f32,
    next_peek: f32,
    /// where he creeps to, inside (behind) the folder
    inside_x: f32,
    // mood and memory
    asleep: bool,
    energy: f32,
    boredom: f32,
    bob: f32,
    music_on: bool,
    reading: bool,
    want: Option<&'static str>,
    /// he wants a folder window opened (main.rs does it)
    open_req: bool,
    last_open: f32,
    /// a folder that was just opened for him: go and hide in it (id, since)
    pending_hide: Option<(isize, f32)>,
    /// he just came out of hiding behind this window
    left_hide: Option<isize>,
    last_wave: f32,
    last_happy: f32,
    last_chase: f32,
    last_msg: f32,
    last_sent: f32,
    last_read: f32,
    last_explore: f32,
    last_spotify: f32,
    last_page: f32,
    typing_secs: f32,
    hover: f32,
    cursor_prev: (f32, f32),
    cursor_speed: f32,
    fall_top: f32,
    bonked: bool,
    user_was_away: bool,
    /// on an errand (errand.rs says where to and what): no whims of his own
    busy: bool,
    /// he got where the errand sent him
    there: bool,
    /// he is doing / has done what it told him
    doing: bool,
    /// hide and seek (seek.rs): he hides anywhere, and stays; found?; how long he keeps under
    game: bool,
    caught: bool,
    pace: f32,
    /// in a little scene of his (fx.rs draws the rest of it)
    scene: bool,
    /// the last little thing he did
    fidgeted: &'static str,
    /// just touched the ground
    pub landed: bool,
    /// his body as it keeps its balance (live.rs): used while he stands, goes, jumps or falls over
    live: Live,
    lives: bool,
    /// the move it was last told about
    told: usize,
    /// how big his clothes make him, and is he talking (main.rs)
    pub scale: f32,
    pub say: Option<crate::mouth::Say>,
    /// how long he has said nothing, and has he begun
    hushed: f32,
    began: bool,
    /// something new over there: he looks, until then
    sees: ((f32, f32), f32),
    shoved: f32,
    pointer_was: f32,
    /// screen pixels to one of his own sizes (figure.rs)
    px: f32,
    /// what his hand goes to, until then
    aim: ((f32, f32), f32),
    /// he has something in his arms
    pub carries: bool,
    /// he pushes something along before him
    pub pushes: bool,
    /// climbing: how far up already, how near the wall he is, how far over the top (and from how deep), and is he
    /// to wait there for a hand
    climbed: f32,
    close: f32,
    over: f32,
    deep: f32,
    pub waits_for_hand: bool,
    waited: f32,
    /// he jumps for the pointer; when he last did
    grabs: bool,
    last_hang: f32,
    hang_was: f32,
    /// the wall he pushes against
    wall_at: (f32, f32),
}

impl Pet {
    pub fn new(anims: &[Anim], height: f32, unit: f32, x: f32, y: f32, soul: Soul) -> Pet {
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7);
        let mut p = Pet {
            x,
            y,
            soul,
            vx: 0.0,
            vy: 0.0,
            facing: -1.0,
            mode: Mode::Fall,
            fall: FallKind::Air,
            anim: 0,
            t: 0.0,
            step_left: None,
            queue: VecDeque::new(),
            on: None,
            swing: Spring::default(),
            squash: Spring::default(),
            clock: 0.0,
            rng: seed | 1,
            k: height / 150.0,
            body: height,
            unit,
            grab: (0.0, 0.0),
            grab_at: (0.0, 0.0),
            drag_hist: Vec::new(),
            names: anims.iter().map(|a| a.name.clone()).collect(),
            views: anims.iter().map(|a| a.view).collect(),
            pending_walk: None,
            goal: None,
            jump: None,
            climb: None,
            pass_through: None,
            sink: 0.0,
            sink_to: 0.0,
            pokes: 0,
            poked: -9.0,
            next_peek: 0.0,
            inside_x: x,
            asleep: false,
            energy: 0.9,
            boredom: 0.0,
            bob: 0.0,
            music_on: false,
            reading: false,
            want: None,
            open_req: false,
            last_open: -10_000.0,
            pending_hide: None,
            left_hide: None,
            last_wave: -100.0,
            last_happy: -100.0,
            last_chase: -100.0,
            last_msg: -100.0,
            last_sent: -100.0,
            last_read: -100.0,
            last_explore: -100.0,
            last_spotify: -100.0,
            last_page: -100.0,
            typing_secs: 0.0,
            hover: 0.0,
            cursor_prev: (x, y),
            cursor_speed: 0.0,
            fall_top: y,
            bonked: false,
            user_was_away: false,
            busy: false,
            there: false,
            doing: false,
            game: false,
            caught: false,
            pace: 1.0,
            scene: false,
            fidgeted: "",
            landed: false,
            live: Live::new(0.0, seed as u32),
            lives: false,
            told: usize::MAX,
            scale: 1.0,
            say: None,
            hushed: 9.0,
            began: false,
            sees: ((0.0, 0.0), 0.0),
            shoved: -9.0,
            pointer_was: x,
            px: (height * 0.86 / (TOP - FEET)).max(1.0),
            aim: ((0.0, 0.0), 0.0),
            carries: false,
            pushes: false,
            climbed: 0.0,
            close: 0.0,
            over: 0.0,
            deep: 0.0,
            waits_for_hand: false,
            waited: 0.0,
            grabs: false,
            last_hang: -120.0,
            hang_was: x,
            wall_at: (0.0, 0.0),
        };
        p.set_anim("air");
        p
    }

    /// the same dice every time
    #[cfg(test)]
    pub fn seed(&mut self, n: u64) {
        self.rng = n * 7919 + 1;
        self.live = Live::new(0.0, n as u32 * 577 + 1);
    }

    fn find(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|n| n == name)
    }

    pub fn rand(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 40) as f32 / (1u64 << 24) as f32
    }

    fn chance(&mut self, p: f32) -> bool {
        self.rand() < p
    }

    fn pick<T: Copy>(&mut self, v: &[T]) -> Option<T> {
        if v.is_empty() {
            return None;
        }
        let i = ((self.rand() * v.len() as f32) as usize).min(v.len() - 1);
        Some(v[i])
    }

    fn set_anim(&mut self, name: &str) {
        if let Some(i) = self.find(name).or(self.find("idle")) {
            if i != self.anim {
                self.t = 0.0;
            }
            self.anim = i;
        }
    }

    fn anim_name(&self) -> &str {
        &self.names[self.anim]
    }

    pub fn on_ground(&self) -> bool {
        self.on.is_some() && !matches!(self.mode, Mode::Held | Mode::Fall | Mode::Climb { .. } | Mode::Hang { .. } | Mode::Ride)
    }

    fn hiding(&self) -> bool {
        matches!(self.mode, Mode::Hide { .. })
    }

    /// free to react to things: standing around, not busy with something important
    fn free(&self) -> bool {
        self.on_ground() && matches!(self.mode, Mode::Seq | Mode::Walk { chase: false, .. }) && !self.asleep
    }

    /// replace whatever he is doing with these steps
    fn plan(&mut self, steps: Vec<Step>) {
        self.mode = Mode::Seq;
        self.scene = false;
        self.queue = steps.into();
        self.next_step();
    }

    /// Plays a little scene: (animation, seconds; 0: once). False when it isn't the moment.
    pub fn play(&mut self, steps: &[(&'static str, f32)]) -> bool {
        if self.busy || !self.on_ground() || self.hiding() || matches!(self.mode, Mode::Crouch { .. }) {
            return false;
        }
        let mut s = if self.asleep { vec![once("wake"), once("stand_up")] } else { vec![] };
        s.extend(steps.iter().map(|&(a, t)| if t > 0.0 { for_(a, t) } else { once(a) }));
        self.goal = None;
        self.boredom = 0.0;
        self.plan(s);
        self.scene = true;
        true
    }

    /// What you asked him to do, one after the other.
    pub fn tricks(&mut self, v: &[&'static str]) {
        if self.hiding() {
            self.come_out();
        } else {
            let steps: Vec<(&'static str, f32)> = v.iter().map(|&a| (a, if matches!(a, "float" | "robot" | "twist" | "drum" | "jacks" | "balloon" | "gamepad") { 4.0 } else { 0.0 })).collect();
            self.play(&steps);
        }
    }

    pub fn in_scene(&self) -> bool {
        self.scene && self.mode == Mode::Seq
    }

    /// Nothing on his mind: a good time for an idea of his own.
    pub fn idle(&self) -> bool {
        self.mode == Mode::Seq
            && self.on_ground()
            && !(self.busy || self.asleep || self.reading || self.scene)
            && self.goal.is_none()
            && matches!(self.anim_name(), "idle" | "sit" | "look_around" | "watch_l" | "watch_r" | "blink" | "bop" | "bop_cool" | "listen" | "guitar" | "guitar_cool")
    }

    pub fn asleep(&self) -> bool {
        self.asleep
    }

    pub fn facing(&self) -> f32 {
        self.facing
    }

    pub fn running(&self) -> bool {
        matches!(self.mode, Mode::Walk { run: true, .. })
    }

    /// +1: what he holds is on his right (his tail is on the other side)
    pub fn side(&self, look: &Look) -> f32 {
        let front = self.views[self.anim] == View::Front;
        if (look.sx > 0.0) == front { 1.0 } else { -1.0 }
    }

    fn next_step(&mut self) {
        let Some(s) = self.queue.pop_front() else {
            self.step_left = Some(0.0);
            return;
        };
        match s.anim {
            "hop_off" => {
                let d = self.facing;
                self.pass_through = self.on.map(|g| g.id).filter(|&id| id == -1);
                self.hop(d * 240.0 * self.k, -650.0 * self.k, false);
                return;
            }
            "jump_to" => {
                match self.jump.take() {
                    Some((tx, ty)) => self.jump_to(tx, ty),
                    None => self.next_step(),
                }
                return;
            }
            "climb" => {
                match self.climb.take() {
                    Some((id, side)) => {
                        self.asleep = false;
                        self.queue.clear();
                        self.mode = Mode::Climb { id, side, latched: false };
                        self.on = None;
                        self.vy = 0.0;
                        (self.climbed, self.close, self.over, self.waited) = (0.0, 0.0, 0.0, 0.0);
                        self.facing = side;
                        self.set_anim("crouch");
                        self.t = 0.0;
                    }
                    None => self.next_step(),
                }
                return;
            }
            "hide_in" => {
                if let Some(g) = self.on.filter(|g| g.id >= 0) {
                    let secs = if g.id == 0 { 9.0 + self.rand() * 12.0 } else { 12.0 + self.rand() * 25.0 + self.soul.shy * 15.0 };
                    let secs = if self.game { 100_000.0 } else { secs };
                    self.mode = Mode::Hide { id: g.id, until: self.clock + secs };
                    self.sink_to = self.body + 8.0 * self.unit;
                    self.next_peek = self.clock + 2.0 + self.rand() * 3.0;
                    self.inside_x = self.x;
                    self.soul.hides += 1;
                    self.set_anim("sit");
                } else {
                    self.next_step();
                }
                return;
            }
            "go" => {
                match self.pending_walk.take() {
                    Some((target, run, chase)) => {
                        let rest = std::mem::take(&mut self.queue);
                        self.start_walk(target, run, chase);
                        self.queue = rest;
                    }
                    None => self.next_step(),
                }
                return;
            }
            _ => {}
        }
        // coming out of a walk into a front (sitting) pose: settle down first, never snap
        let target_front = self.find(if s.anim == "watch" { "watch_l" } else { s.anim }).is_some_and(|i| self.views[i] == View::Front);
        if target_front && self.on.is_some() && matches!(self.anim_name(), "walk" | "run" | "teeter") {
            self.queue.push_front(s);
            self.step_left = None;
            self.set_anim("settle");
            self.t = 0.0;
            return;
        }
        self.asleep = s.anim == "sleep";
        self.step_left = s.secs;
        self.set_anim(if s.anim == "watch" { "watch_l" } else { s.anim });
        self.t = 0.0;
    }

    /// walk there; from a sitting (front) pose he gets up first ("rise")
    fn walk(&mut self, target: f32, run: bool, chase: bool) {
        let run = run || self.busy; // (you are waiting for him)
        let sitting = self.views[self.anim] == View::Front && self.on.is_some() && !matches!(self.mode, Mode::Walk { .. });
        if sitting && !self.asleep {
            self.facing = if target < self.x { -1.0 } else { 1.0 };
            self.pending_walk = Some((target, run, chase));
            self.mode = Mode::Seq;
            self.queue = vec![once("rise"), once("go")].into();
            self.next_step();
            return;
        }
        self.start_walk(target, run, chase);
    }

    /// How he goes this time: tired, after something, to the music, or as it suits him.
    fn feels_like(&mut self, chase: bool) -> crate::live::Mood {
        use crate::live::Mood;
        // (you are waiting, or he has his hands full)
        if self.busy || self.carries || self.pushes {
            return Mood::Plain;
        }
        if chase {
            return Mood::Sneaky;
        }
        if self.energy < 0.25 {
            return Mood::Tired;
        }
        if self.music_on {
            return if self.chance(0.75) { Mood::Happy } else { Mood::Proud };
        }
        let p = self.soul.playful;
        if self.chance(0.16 + 0.24 * p) {
            Mood::Happy
        } else if self.chance(0.18) {
            Mood::Proud
        } else if self.chance(0.38) {
            Mood::Easy
        } else {
            Mood::Plain
        }
    }

    fn start_walk(&mut self, target: f32, run: bool, chase: bool) {
        self.asleep = false;
        self.queue.clear();
        self.facing = if target < self.x { -1.0 } else { 1.0 };
        self.mode = Mode::Walk { target, run, chase };
        let m = self.feels_like(chase);
        self.live.feeling(m);
        self.set_anim(if run { "run" } else { "walk" });
    }

    fn hop(&mut self, vx: f32, vy: f32, leap: bool) {
        self.asleep = false;
        self.queue.clear();
        self.mode = Mode::Crouch { vx, vy, leap };
        self.set_anim(if leap { "pounce_ready" } else { "crouch" });
    }

    const G: f32 = 2600.0;

    /// a jump that lands at (tx, ty)
    fn jump_to(&mut self, tx: f32, ty: f32) {
        let k = self.k;
        let g = Self::G * k;
        let dx = tx - self.x;
        let up = (self.y - ty).max(0.0);
        let apex = up + 45.0 * k + 0.12 * dx.abs().min(300.0 * k);
        let vy = -(2.0 * g * apex).sqrt();
        let t_up = -vy / g;
        let down = apex - (self.y - ty); // from the top of the arc down to the target
        let t = t_up + (2.0 * down.max(1.0) / g).sqrt();
        let vx = (dx / t * 1.06).clamp(-1400.0 * k, 1400.0 * k);
        if dx.abs() > 2.0 {
            self.facing = dx.signum();
        }
        self.hop(vx, vy, false);
    }

    /// walk to x first (if needed), then do this step
    fn go_then(&mut self, x: f32, step: &'static str) {
        if (self.x - x).abs() > 12.0 * self.k {
            self.walk(x, (self.x - x).abs() > 450.0 * self.k && self.energy > 0.4, false);
            self.queue.extend([once(step)]);
        } else {
            self.plan(vec![once(step)]);
        }
    }

    fn set_goal(&mut self, id: isize, x: f32, why: Why) {
        self.goal = Some(Goal { id, x, why, tries: 0, since: self.clock });
        self.reading = false;
    }

    // ------------------------------------------------------------ going places

    /// the next leg of the way to his goal; false if there is none (or he gave up)
    fn pursue(&mut self, w: &World) -> bool {
        let Some(mut goal) = self.goal else { return false };
        let Some(g) = self.on else { return false };
        let k = self.k;
        let Some(t) = w.ground(goal.id, goal.x) else {
            self.goal = None;
            return false;
        };
        if self.clock - goal.since > 50.0 || goal.tries > 8 {
            self.goal = None;
            return false;
        }
        let m = 18.0 * k;
        let tx = if t.x1 - t.x0 > 2.0 * m { goal.x.clamp(t.x0 + m, t.x1 - m) } else { t.mid() };
        if g.same(&t) {
            if (self.x - tx).abs() > 30.0 * k {
                goal.tries += 1;
                self.goal = Some(goal);
                self.walk(tx, (self.x - tx).abs() > 450.0 * k && self.energy > 0.4, false);
                return true;
            }
            self.goal = None;
            self.arrive(goal.why, w);
            return true;
        }
        goal.tries += 1;
        self.goal = Some(goal);
        // the way there may go through other windows: take the first leg
        let Some(hop) = self.route(&g, &t, w) else {
            self.goal = None;
            return false;
        };
        let hx = if hop.same(&t) {
            tx
        } else if hop.x1 - hop.x0 > 2.0 * m {
            self.x.clamp(hop.x0 + m, hop.x1 - m)
        } else {
            hop.mid()
        };
        self.leg(g, hop, hx)
    }

    /// how he can get from a straight onto b, if he can: 1 = jump, 2 = climb, 3 = drop down
    fn way(&self, a: &Ground, b: &Ground) -> Option<u8> {
        let k = self.k;
        let reach = 2.6 * self.body;
        let up = a.y - b.y;
        if up > 6.0 {
            let apart = (b.x0 - a.x1).max(a.x0 - b.x1).max(0.0);
            if up <= reach && apart <= 320.0 * k {
                return Some(1);
            }
            let climbable = [(b.wall_l, 1.0), (b.wall_r, -1.0)]
                .iter()
                .any(|&(wall, side)| wall.is_some_and(|wx| a.has(wx - side * 3.0)) && a.y - b.bottom <= reach && b.bottom > b.y + 20.0);
            return climbable.then_some(2);
        }
        (a.id != 0).then_some(3)
    }

    /// the first place to go on the way from g to t (t itself when he can go straight there)
    fn route(&self, g: &Ground, t: &Ground, w: &World) -> Option<Ground> {
        if self.way(g, t).is_some() {
            return Some(*t);
        }
        let nodes: Vec<Ground> = w.all().copied().collect();
        let start = nodes.iter().position(|n| n.same(g))?;
        let goal = nodes.iter().position(|n| n.same(t))?;
        // breadth first: fewest legs
        let mut first: Vec<Option<usize>> = vec![None; nodes.len()];
        let mut seen = vec![false; nodes.len()];
        seen[start] = true;
        let mut queue = VecDeque::from([start]);
        while let Some(i) = queue.pop_front() {
            for j in 0..nodes.len() {
                if seen[j] || self.way(&nodes[i], &nodes[j]).is_none() {
                    continue;
                }
                seen[j] = true;
                first[j] = if i == start { Some(j) } else { first[i] };
                if j == goal {
                    return first[j].map(|f| nodes[f]);
                }
                queue.push_back(j);
            }
        }
        None
    }

    /// one leg of the way: from g onto t, landing near tx
    fn leg(&mut self, g: Ground, t: Ground, tx: f32) -> bool {
        let k = self.k;
        let m = 18.0 * k;
        let up = g.y - t.y;
        let reach = 2.6 * self.body;
        let gm = |x: f32| if g.x1 - g.x0 > 2.0 * m { x.clamp(g.x0 + m, g.x1 - m) } else { g.mid() };
        if up > 6.0 {
            if up <= reach {
                // aim at the goal, or at the nearest bit of that ledge if the goal is far along it
                let tm = |x: f32| if t.x1 - t.x0 > 2.0 * m { x.clamp(t.x0 + m, t.x1 - m) } else { t.mid() };
                let aim = if (gm(tx) - tx).abs() <= 320.0 * k { tx } else { tm(gm(tx)) };
                let spot = gm(aim);
                if (spot - aim).abs() <= 320.0 * k {
                    self.jump = Some((aim, t.y));
                    self.go_then(spot, "jump_to");
                    return true;
                }
            }
            // too high (or too far): climb up a side of that window
            let mut best: Option<(f32, f32)> = None;
            for (wall, side) in [(t.wall_l, 1.0), (t.wall_r, -1.0)] {
                let Some(wx) = wall else { continue };
                let foot = wx - side * 3.0;
                let gap = g.y - t.bottom;
                if g.has(foot) && gap <= reach && t.bottom > t.y + 20.0 && best.is_none_or(|b| (foot - self.x).abs() < (b.0 - self.x).abs()) {
                    best = Some((foot, side));
                }
            }
            if let Some((foot, side)) = best {
                self.climb = Some((t.id, side));
                self.go_then(foot, "climb");
                return true;
            }
            self.goal = None;
            return false;
        }
        // lower down (or level, elsewhere): go to the edge on that side and jump across / down
        if g.id == 0 {
            self.goal = None;
            return false;
        }
        if g.x1 - g.x0 < 2.0 * m || g.has(tx) {
            // it is underneath: jump off through this ledge
            self.pass_through = Some(g.id);
            self.jump = Some((tx, t.y));
            self.plan(vec![once("jump_to")]);
            return true;
        }
        let edge = if tx < g.x0 { g.x0 + m } else { g.x1 - m };
        self.jump = Some((tx, t.y));
        self.go_then(edge, "jump_to");
        true
    }

    /// got there: do what he came for
    fn arrive(&mut self, why: Why, w: &World) {
        self.boredom = (self.boredom - 0.5).max(0.0);
        let kind = self.on.map(|g| g.kind).unwrap_or_default();
        match why {
            Why::Hide if kind == Spot::Folder => self.plan(vec![once("sniff"), once("pounce_ready"), once("hide_in")]),
            // behind the taskbar
            Why::Hide if kind == Spot::Floor => self.plan(vec![once("look_around"), once("pounce_ready"), once("hide_in")]),
            Why::Hide if self.game && self.on.is_some_and(|g| g.id > 0) => self.plan(vec![once("shush"), once("hide_in")]),
            Why::Hide => self.plan(vec![once("look_around")]),
            Why::Dance => {
                self.plan(vec![once("happy"), once("dance"), once("play"), once("dance")]);
            }
            Why::Watch => {
                let secs = 15.0 + self.rand() * 30.0;
                self.plan(vec![once("sit_down"), for_("read", secs), once("stand_up")]);
            }
            Why::Read => {
                self.reading = true;
                self.last_read = self.clock;
                self.plan(vec![once("sit_down"), for_("read", 3.0)]);
            }
            Why::Message => self.plan(vec![once("sniff"), once("wave"), once("happy")]),
            Why::Errand => {
                self.there = true;
                self.plan(vec![for_("idle", 0.2)]);
            }
            Why::Visit => self.plan(vec![once("wave"), for_("watch", 2.5)]),
            Why::Explore => {
                let mut s = vec![once("sniff"), once("look_around")];
                match kind {
                    Spot::Browser | Spot::Editor | Spot::Chat => s.extend([once("sit_down"), for_("watch", 2.0), for_("sit", 3.0), once("stand_up")]),
                    Spot::Folder if self.chance(0.3 + self.soul.shy * 0.4) => s.extend([once("pounce_ready"), once("hide_in")]),
                    Spot::Toast => s.push(once("wave")),
                    // a widget: he plays with it a little, or sits and looks at it
                    Spot::Widget => {
                        if self.chance(0.5) {
                            s.extend([once("pounce_ready"), once("play"), once("happy")]);
                        } else {
                            s.extend([once("sit_down"), for_("watch", 3.0), once("stand_up")]);
                        }
                    }
                    _ => {
                        if self.chance(0.5) {
                            let secs = 2.0 + self.rand() * 4.0;
                            s.extend([once("sit_down"), for_("sit", secs), once("stand_up")]);
                        }
                    }
                }
                self.plan(s);
            }
        }
        let _ = w;
    }

    // ------------------------------------------------------------ what next?

    fn decide(&mut self, w: &World) {
        self.scene = false;
        let Some(g) = self.on else { return };
        let k = self.k;
        if self.pursue(w) {
            return;
        }
        if self.busy {
            self.doing = false;
            self.plan(vec![for_("idle", 0.2)]);
            return;
        }
        // on the typing line: stay while the typing goes on, else hop back down
        if self.reading {
            if w.perching && g.id == -1 {
                self.last_read = self.clock;
            }
            if w.typing > 0.3 || self.clock - self.last_read < 5.0 {
                if w.typing > 0.3 {
                    self.last_read = self.clock;
                }
                let r = self.rand();
                let s = if r < 0.15 { for_("watch", 2.0) } else if r < 0.4 { for_("coffee", 3.0) } else { for_("read", 2.0) };
                self.plan(vec![s]);
                return;
            }
            self.reading = false;
            if g.id == -1 {
                self.plan(vec![once("stand_up"), once("hop_off")]);
            } else {
                self.plan(vec![once("stand_up"), once("look_around")]);
            }
            return;
        }
        if g.id == -1 {
            self.plan(vec![once("hop_off")]);
            return;
        }
        // music: keep dancing (or keep watching the video), as long as somebody is there
        if self.music_on && self.energy > 0.12 && w.user_idle < ALONE {
            if w.video {
                if self.chance(0.8) {
                    let secs = 4.0 + self.rand() * 6.0;
                    let a = if self.chance(0.5) { "read" } else { "sit" };
                    self.plan(vec![for_(a, secs)]);
                    return;
                }
            } else {
                // playing along: the guitar (with shades when he feels cool), nodding, dancing
                let p = self.soul.playful;
                let r = self.rand();
                let secs = 6.0 + self.rand() * 8.0;
                let step = if r < 0.25 + 0.25 * p {
                    for_(if self.chance(0.4) { "guitar_cool" } else { "guitar" }, secs)
                } else if r < 0.5 {
                    for_("listen", secs * 0.8)
                } else if r < 0.68 {
                    for_(if self.chance(0.3) { "bop_cool" } else { "bop" }, secs * 0.7)
                } else if r < 0.9 {
                    once(self.dances())
                } else {
                    once("happy")
                };
                self.plan(vec![step]);
                return;
            }
        }
        // sleepy?
        let lazy = self.soul.lazy;
        let sleepy = (w.user_idle > 90.0 && !self.music_on)
            || w.user_idle > ALONE
            || self.energy < 0.12
            || (w.night && self.energy < 0.35 + 0.2 * lazy && self.chance(0.3));
        if sleepy {
            let mut s = vec![once("sit_down"), once("yawn")];
            if self.chance(0.5) {
                s.push(for_("sit", 1.5));
            }
            s.extend([once("lie_down"), for_("sleep", 40.0 + self.rand() * 120.0), once("wake"), once("stand_up")]);
            self.plan(s);
            return;
        }
        // the pointer is close: watch it, or come and sniff it
        let (cx, cy) = w.cursor;
        let near = (cx - self.x).abs() < 380.0 * k && cy > self.y - 420.0 * k && cy < self.y + 60.0 * k;
        if near && self.chance(0.3 + 0.25 * self.soul.cuddly) {
            if (cx - self.x).abs() > 90.0 * k && self.chance(0.35) {
                let t = cx + if cx > self.x { -40.0 * k } else { 40.0 * k };
                self.walk(t.clamp(g.x0 + 20.0 * k, g.x1 - 20.0 * k), false, false);
                self.queue.extend([once("sniff"), for_("watch", 2.0)]);
            } else {
                let secs = 2.0 + self.rand() * 3.0;
                self.plan(vec![for_("watch", secs)]);
            }
            return;
        }

        // your pointer rests up there, and nobody uses it: he jumps, and hangs from it
        let up = (self.y - cy) / self.px;
        if (2.5..45.0).contains(&w.user_idle)
            && !w.video
            && (3.4..11.0).contains(&up)
            && (cx - self.x).abs() < 420.0 * k
            && g.has(cx)
            && self.clock - self.last_hang > 200.0
            && self.chance(0.12 + 0.4 * self.soul.playful)
        {
            self.last_hang = self.clock;
            self.hang_on(cx, cy);
            return;
        }
        // you look at the screen and do nothing: he knocks on the glass
        if (6.0..60.0).contains(&w.user_idle) && !w.video && self.chance(0.02 + 0.05 * self.soul.cuddly) {
            self.plan(vec![once("knock"), once("wave")]);
            return;
        }
        // a window in his way: he tries to push it
        if self.chance(0.03 + 0.07 * self.soul.playful) && self.shove(w) {
            return;
        }

        // his own ideas, coloured by who he is and how bored he is
        let s = self.soul.clone();
        let bored = self.boredom;
        let folders: Vec<Ground> = w.ledges.iter().filter(|l| l.kind == Spot::Folder && l.x1 - l.x0 > 80.0 * k).copied().collect();
        let places: Vec<Ground> = w.ledges.iter().filter(|l| l.x1 - l.x0 > 90.0 * k && !l.same(&g)).copied().collect();
        let p_hide = if folders.is_empty() { 0.0 } else { 0.03 + 0.07 * s.shy + 0.12 * bored };
        let p_explore = if places.is_empty() { 0.0 } else { 0.06 + 0.12 * s.curious + 0.10 * bored };
        let p_visit = 0.02 + 0.06 * s.cuddly + 0.05 * s.affection;
        // bored, no folder to hide in, and you are taking a little break: he opens one himself
        if folders.is_empty()
            && s.opens_folders
            && bored > 0.45
            && w.user_idle > 15.0
            && w.user_idle < 80.0
            && w.typing < 0.2
            && self.clock - self.last_open > 900.0
            && self.chance(0.1 + 0.25 * s.curious + 0.15 * s.shy)
        {
            self.last_open = self.clock;
            self.open_req = true;
            self.plan(vec![once("look_around"), once("sniff"), for_("watch", 1.5)]);
            return;
        }
        // or down behind the taskbar, with only his ears showing
        if g.id == 0 && self.chance(0.015 + 0.04 * s.shy + 0.03 * s.playful) {
            self.arrive(Why::Hide, w);
            return;
        }
        let r = self.rand();
        if r < p_hide {
            if let Some(f) = self.pick(&folders) {
                let x = f.x0 + (f.x1 - f.x0) * (0.2 + 0.6 * self.rand());
                self.set_goal(f.id, x, Why::Hide);
                if self.pursue(w) {
                    return;
                }
            }
        } else if r < p_hide + p_explore {
            if let Some(p) = self.pick(&places) {
                let x = p.x0 + (p.x1 - p.x0) * self.rand();
                self.set_goal(p.id, x, Why::Explore);
                if self.pursue(w) {
                    return;
                }
            }
        } else if r < p_hide + p_explore + p_visit {
            // go and stand under the pointer
            let under = w.all().filter(|l| l.has(cx) && l.y >= cy - 20.0).min_by(|a, b| a.y.total_cmp(&b.y)).copied();
            if let Some(u) = under.filter(|u| !u.same(&g) || (cx - self.x).abs() > 150.0 * k) {
                self.set_goal(u.id, cx, Why::Visit);
                if self.pursue(w) {
                    return;
                }
            }
        }

        // one of his many little things to do, just because
        if self.chance(0.30) {
            self.fidget();
            return;
        }
        let r = self.rand();
        let margin = 40.0 * k;
        let sit_w = 0.14 + 0.12 * s.lazy;
        let play_w = 0.06 + 0.10 * s.playful;
        if r < 0.30 && g.x1 - g.x0 > 3.0 * margin {
            let reach = 520.0 * k;
            let mut target = self.x + (self.rand() * 2.0 - 1.0) * reach;
            if g.id == 0 {
                target = target.clamp(g.x0 + margin, g.x1 - margin);
            } // on a window he may walk right up to the edge (and teeter there)
            let run = self.energy > 0.55 && self.chance(0.1 + 0.2 * s.playful);
            self.walk(target, run, false);
            if self.chance(0.15 + 0.2 * s.curious) {
                self.queue.extend([once("sniff")]);
            }
        } else if r < 0.44 {
            let secs = 2.0 + self.rand() * 4.0;
            if self.chance(0.15 + 0.2 * s.curious) {
                self.plan(vec![for_("read", secs + 2.0)]); // glasses on, looking clever
            } else {
                self.plan(vec![for_("idle", secs)]);
            }
        } else if r < 0.485 {
            self.fidget();
        } else if r < 0.52 {
            let a = if self.chance(0.3 + 0.3 * s.curious) { "think" } else { "look_around" };
            self.plan(vec![once(a)]);
        } else if r < 0.56 + 0.06 * s.curious {
            self.plan(vec![once("sniff"), for_("idle", 1.0)]);
        } else if r < 0.62 + sit_w {
            let mut st = vec![once("sit_down"), for_("sit", 2.0 + self.rand() * (4.0 + 6.0 * s.lazy))];
            if self.chance(0.4) {
                st.push(once("scratch"));
            }
            let r2 = self.rand();
            if r2 < 0.25 + 0.15 * s.lazy {
                st.push(once("eat")); // a bamboo snack
            } else if r2 < 0.4 {
                let secs = 3.0 + self.rand() * 4.0;
                st.push(for_("coffee", secs));
            }
            if self.energy < 0.6 && self.chance(0.4) {
                st.push(once("yawn"));
            }
            st.push(for_("sit", 1.0 + self.rand() * 3.0));
            st.push(once("stand_up"));
            self.plan(st);
        } else if r < 0.62 + sit_w + play_w {
            let dir = if self.chance(0.5) { -1.0 } else { 1.0 };
            self.facing = dir;
            if self.chance(0.5) {
                self.plan(vec![once("play"), once("play")]);
            } else {
                self.hop(dir * 120.0 * k, -950.0 * k, false);
            }
        } else if r < 0.92 && self.energy > 0.4 && self.chance(s.playful) {
            if self.chance(0.4) {
                let secs = 4.0 + self.rand() * 5.0;
                self.plan(vec![once("sit_down"), for_("guitar", secs), once("stand_up")]); // a little practice
            } else {
                let a = self.dances();
                self.plan(vec![once(a)]);
            }
        } else if r < 0.96 {
            self.plan(vec![once("wave")]);
        } else {
            self.plan(vec![once("sit_down"), once("yawn"), once("stand_up")]);
        }
    }

    fn dances(&mut self) -> &'static str {
        self.pick(&["dance", "twist", "robot", "headbang", "wiggle", "spin", "dance"]).unwrap_or("dance")
    }

    /// What suits him just now: tired, full of energy, fond of you, bored. Not what he did last.
    fn fidget(&mut self) {
        let s = self.soul.clone();
        let mut v: Vec<(&'static str, f32)> = vec![("stretch", 0.8), ("sneeze", 0.25), ("tail_chase", 0.3 + 0.5 * s.playful), ("wiggle", 0.5), ("drum", 0.4), ("float", 0.35), ("shrug", 0.15), ("hero", 0.3 * s.playful), ("balloon", 0.35), ("type", 0.35), ("gamepad", 0.4 + 0.3 * s.playful)];
        if self.energy > 0.45 {
            v.extend([("flip", 0.6 * s.playful), ("cartwheel", 0.6 * s.playful), ("roll", 0.5 * s.playful), ("spin", 0.5), ("karate", 0.6 * s.playful), ("jacks", 0.4), ("cheer", 0.3)]);
        } else {
            v.extend([("doze", 1.5), ("stretch", 0.8)]);
        }
        v.extend([("wink", 0.5 * s.affection), ("kiss", 0.5 * s.affection * s.cuddly), ("hug", 0.5 * s.affection * s.cuddly), ("peekaboo", 0.4 * s.shy + 0.2)]);
        if self.boredom > 0.5 {
            v.extend([("facepalm", 0.4), ("doze", 0.6)]);
        }
        let last = self.fidgeted;
        v.retain(|x| x.0 != last);
        let mut r = self.rand() * v.iter().map(|x| x.1).sum::<f32>();
        let a = v.iter().find(|x| { r -= x.1; r <= 0.0 }).map_or("stretch", |x| x.0);
        self.fidgeted = a;
        let long = 6.0 + self.rand() * 8.0;
        self.plan(match a {
            "float" => vec![for_(a, 6.0)],
            "balloon" | "jacks" => vec![for_(a, 4.5), once("happy")],
            "type" | "gamepad" | "doze" | "drum" => {
                vec![once("sit_down"), for_(a, long), once("stand_up")]
            }
            "tail_chase" => vec![once(a), once("dizzy")],
            _ => vec![once(a)],
        });
    }

    /// things happening around him that he reacts to right away
    fn react(&mut self, w: &World, dt: f32) {
        let k = self.k;

        // asked from outside (menu / websocket) to do something that needs the world
        if let Some(want) = self.want.take() {
            if want == "hide" && self.on_ground() {
                let folders: Vec<Ground> = w.ledges.iter().filter(|l| l.kind == Spot::Folder).copied().collect();
                let taskbar = folders.is_empty() || self.chance(0.4);
                if let Some(f) = self.pick(&folders).filter(|_| !taskbar) {
                    self.set_goal(f.id, f.mid(), Why::Hide);
                    if !self.pursue(w) {
                        self.plan(vec![once("look_around")]);
                    }
                } else if self.on.is_some_and(|g| g.id == 0) {
                    self.goal = None;
                    self.arrive(Why::Hide, w);
                } else {
                    self.set_goal(0, self.x.clamp(w.floor.x0 + 40.0 * k, w.floor.x1 - 40.0 * k), Why::Hide);
                    if !self.pursue(w) {
                        self.plan(vec![once("look_around")]);
                    }
                }
            }
        }

        // the folder he opened has appeared: off to hide in it
        if let Some((id, since)) = self.pending_hide {
            if self.clock - since > 6.0 {
                self.pending_hide = None;
            } else if self.on_ground() && !self.hiding() {
                if let Some(t) = w.ground(id, self.x) {
                    self.pending_hide = None;
                    self.set_goal(id, t.mid(), Why::Hide);
                    self.plan(vec![once("happy")]);
                    return;
                }
            }
        }

        // you opened Spotify: music is coming! He gets excited and goes over to it
        if let Some(id) = w.music_app {
            if self.on_ground() && !self.hiding() && self.clock - self.last_spotify > 8.0 {
                self.last_spotify = self.clock;
                self.boredom = 0.0;
                let mut s = if self.asleep { vec![once("wake"), once("stand_up")] } else { vec![] };
                s.extend([once("surprised"), once("happy")]);
                match w.ground(id, self.x) {
                    Some(t) if !self.on.is_some_and(|g| g.same(&t)) => {
                        let x = t.x0 + (t.x1 - t.x0) * (0.3 + 0.4 * self.rand());
                        self.set_goal(id, x, Why::Dance);
                    }
                    _ => s.extend([once("dance"), for_("listen", 4.0)]),
                }
                self.plan(s);
                return;
            }
        }

        // a new message somewhere: rush over (it even wakes him)
        if let Some(id) = w.message {
            if self.clock - self.last_msg > 6.0 && self.on_ground() && !self.hiding() {
                self.last_msg = self.clock;
                self.soul.messages += 1;
                let mut s = if self.asleep { vec![once("wake")] } else { vec![] };
                s.push(once("surprised"));
                match w.ground(id, self.x) {
                    Some(t) if !self.on.is_some_and(|g| g.same(&t)) => {
                        self.set_goal(id, t.mid(), Why::Message);
                        s.push(once("look_around"));
                    }
                    Some(_) => s.extend([once("sniff"), once("wave")]),
                    None => s.extend([once("look_around"), once("wave")]),
                }
                self.plan(s);
                return;
            }
        }

        // Enter after typing: "sent!"
        if w.sent && self.reading && self.on_ground() && self.clock - self.last_sent > 2.0 {
            self.last_sent = self.clock;
            self.plan(vec![once("happy")]);
            return;
        }

        // music starts / stops
        if w.music > 0.6 && !self.music_on {
            self.music_on = true;
            self.soul.songs += 1;
            if self.free() {
                let at = w.music_at.and_then(|id| w.ground(id, self.x));
                if w.video {
                    if let Some(t) = at.filter(|_| self.chance(0.6)) {
                        self.set_goal(t.id, t.mid(), Why::Watch);
                    }
                    self.plan(vec![once("surprised"), once("look_around")]);
                } else {
                    if let Some(t) = at.filter(|_| self.chance(0.35 + 0.4 * self.soul.playful)) {
                        let x = t.x0 + (t.x1 - t.x0) * self.rand();
                        self.set_goal(t.id, x, Why::Dance);
                    }
                    let secs = 4.0 + self.rand() * 4.0;
                    self.plan(vec![once("surprised"), once("happy"), for_("bop", secs)]);
                }
                return;
            }
        } else if w.music < 0.15 && self.music_on {
            self.music_on = false;
            if self.free() && matches!(self.anim_name(), "dance" | "happy" | "play" | "bop" | "bop_cool" | "guitar" | "guitar_cool") {
                self.plan(vec![once("look_around"), for_("idle", 1.0)]); // where did it go?
                return;
            }
        }

        // Desktop Hub's search field opened: hop over and sit on it
        if w.perch_new && w.caret.is_some() && !self.asleep && self.on_ground() && matches!(self.mode, Mode::Seq | Mode::Walk { .. }) {
            if let Some(c) = w.caret {
                self.set_goal(c.id, c.mid(), Why::Read);
                self.plan(vec![once("look_around")]);
                return;
            }
        }

        // lots of typing: come and sit by it
        if w.typing > 1.5 {
            self.typing_secs += dt;
        } else {
            self.typing_secs = (self.typing_secs - dt * 2.0).max(0.0);
        }
        if self.typing_secs > 3.0
            && !self.reading
            && self.goal.is_none()
            && self.free()
            && self.clock - self.last_read > 70.0 - 30.0 * self.soul.curious
        {
            self.last_read = self.clock;
            if self.chance(0.6 + 0.25 * self.soul.curious + 0.15 * self.soul.cuddly) {
                let target = match (w.caret, w.typing_in) {
                    (Some(c), _) => Some((c.id, c.mid())),
                    // no text cursor to see: the window he types in, else the floor under the pointer
                    (None, id) => id.and_then(|id| w.ground(id, self.x)).map(|t| (t.id, t.mid())).or(Some((0, w.cursor.0))),
                };
                if let Some((id, x)) = target {
                    self.set_goal(id, x, Why::Read);
                    self.plan(vec![once("look_around")]);
                    return;
                }
            }
        }

        // you switched app: the curious ones come and sniff it
        if w.fg_changed && self.free() && self.goal.is_none() && self.clock - self.last_explore > 25.0 {
            self.last_explore = self.clock;
            if let Some(t) = w.fg.and_then(|id| w.ground(id, self.x)) {
                if !self.on.is_some_and(|g| g.same(&t)) && self.chance(0.12 + 0.35 * self.soul.curious) {
                    let x = t.x0 + (t.x1 - t.x0) * self.rand();
                    self.set_goal(t.id, x, Why::Explore);
                    self.plan(vec![once("look_around")]);
                    return;
                }
            }
        }

        // the page changed in the window he is on (new web page, new folder...)
        if w.page_changed && self.free() && self.clock - self.last_page > 6.0 {
            self.last_page = self.clock;
            if self.on.map(|g| g.id) == w.fg && w.fg.is_some() {
                let r = self.rand();
                let a = if r < 0.35 { "sniff" } else if r < 0.7 { "think" } else { "look_around" };
                self.plan(vec![once(a)]);
                return;
            }
        }
        let _ = k;
    }

    // ------------------------------------------------------------ from outside

    pub fn command(&mut self, ev: &str, x: Option<f32>) {
        if self.busy {
            return; // (he has work to do)
        }
        let grounded = self.on_ground();
        let wake: Vec<Step> = if self.asleep { vec![once("wake"), once("stand_up")] } else { vec![] };
        if self.hiding() {
            if ev != "hide" {
                self.come_out(); // found! he pops out instead
            }
            return;
        }
        match ev {
            "wave" | "hello" if grounded => {
                self.last_wave = self.clock;
                let mut s = wake;
                s.push(once("wave"));
                self.plan(s);
            }
            "notify" if grounded => {
                let mut s = wake;
                s.extend([once("surprised"), once("wave")]);
                self.plan(s);
            }
            "dance" if grounded => self.plan(vec![once("dance"), once("happy"), once("dance")]),
            "happy" if grounded => self.plan(vec![once("happy")]),
            "guitar" if grounded => {
                let mut s = wake;
                let g = if self.chance(0.5) { "guitar_cool" } else { "guitar" };
                s.extend([once("sit_down"), for_(g, 10.0), once("happy")]);
                self.plan(s);
            }
            "eat" if grounded => {
                let mut s = wake;
                s.extend([once("sit_down"), once("eat"), once("eat"), once("happy")]);
                self.plan(s);
            }
            "coffee" if grounded => {
                let mut s = wake;
                s.extend([once("sit_down"), for_("coffee", 8.0), once("stand_up")]);
                self.plan(s);
            }
            "music" if grounded => {
                let mut s = wake;
                s.extend([once("sit_down"), for_("listen", 8.0), once("dance")]);
                self.plan(s);
            }
            // from widget_desktop
            "usb" if grounded => {
                let mut s = wake;
                s.extend([once("surprised"), once("think"), once("sniff")]);
                self.plan(s);
            }
            "download_done" if grounded => {
                let mut s = wake;
                s.extend([once("happy"), once("love")]);
                self.plan(s);
            }
            "new_song" if grounded && !self.asleep => {
                let secs = 3.0 + self.rand() * 3.0;
                self.plan(vec![once("sit_down"), for_("listen", secs)]);
            }
            "game_over" if grounded => {
                self.plan(vec![once("wake"), once("stand_up"), once("wave"), once("happy")]);
            }
            "glasses" if grounded => {
                let mut s = wake;
                s.extend([once("sit_down"), for_("read", 8.0), once("stand_up")]);
                self.plan(s);
            }
            // the assistant (brain.rs): sits with his glasses on while you chat
            "chat" if grounded => {
                let mut s = wake;
                s.extend([once("sit_down"), for_("read", 600.0)]);
                self.plan(s);
            }
            "chat_end" if grounded => self.plan(if self.lives { vec![once("happy")] } else { vec![once("happy"), once("stand_up")] }),
            "think" if grounded => {
                let mut s = wake;
                s.extend([once("think"), for_("read", 600.0)]);
                self.plan(s);
            }
            // (he gets up to tell you, and stays up and listens)
            "answer" | "speak_chat" if grounded => {
                let mut s = wake;
                if matches!(self.anim_name(), "read" | "sit" | "sit_down") {
                    s.push(once("stand_up"));
                }
                s.extend([for_("speak", x.unwrap_or(3.0).clamp(1.0, 14.0)), for_("attend", 600.0)]);
                self.plan(s);
            }
            // talking out loud (voice.rs), with his hands
            "speak" if grounded => {
                let mut s = wake;
                if matches!(self.anim_name(), "read" | "sit" | "sit_down") {
                    s.push(once("stand_up"));
                }
                s.push(for_("speak", x.unwrap_or(3.0).clamp(1.0, 14.0)));
                self.plan(s);
            }
            "noted" if grounded && !self.asleep => self.plan(vec![once("think"), once("happy")]),
            "remind" if grounded => {
                let mut s = wake;
                s.extend([once("surprised"), once("wave"), once("wave")]);
                self.plan(s);
            }
            "jump" if grounded => self.hop(0.0, -1000.0 * self.k, false),
            "hide" => self.want = Some("hide"),
            "open_folder" if grounded && self.soul.opens_folders => {
                self.last_open = self.clock;
                self.open_req = true;
            }
            "sleep" if grounded => {
                self.plan(vec![once("sit_down"), once("yawn"), once("lie_down"), for_("sleep", 120.0), once("wake"), once("stand_up")])
            }
            "walk_to" if grounded => {
                if let Some(x) = x {
                    self.walk(x, (x - self.x).abs() > 500.0 * self.k, false);
                }
            }
            "drop" => {
                self.y -= 700.0 * self.k;
                self.start_fall(0.0, 0.0, FallKind::Scared);
            }
            _ => {}
        }
    }

    /// You call him from another screen: he drops in there.
    pub fn come(&mut self, x: f32, top: f32) {
        if self.busy || self.is_held() {
            return;
        }
        (self.x, self.y) = (x, top);
        self.goal = None;
        self.reading = false;
        self.sink = 0.0;
        self.sink_to = 0.0;
        self.start_fall(0.0, 0.0, FallKind::Air);
    }

    // ------------------------------------------------------------ errands (errand.rs)

    /// He has work to do: nothing else until `errand_end`.
    pub fn errand_start(&mut self) {
        self.busy = true;
        self.goal = None;
        self.pending_hide = None;
        self.want = None;
        self.open_req = false;
        self.reading = false;
        self.boredom = 0.0;
        if self.hiding() {
            self.come_out();
        } else if self.on_ground() {
            let mut s = if self.asleep { vec![once("wake"), once("stand_up")] } else { vec![] };
            s.push(once("happy"));
            self.plan(s);
        }
    }

    /// Go to that place, near `x`.
    pub fn errand_go(&mut self, id: isize, x: f32) {
        self.there = false;
        self.doing = false;
        self.set_goal(id, x, Why::Errand);
        // up from what he was doing, unless he is in the air or still coming out of hiding
        if self.on_ground() && !self.hiding() && !self.asleep {
            self.plan(vec![for_("idle", 0.05)]);
        }
    }

    /// What he stands on.
    pub fn on_what(&self) -> Option<isize> {
        self.on.map(|g| g.id)
    }

    pub fn errand_there(&self) -> bool {
        self.there
    }

    /// Still on his way, or still doing what he was told.
    pub fn errand_moving(&self) -> bool {
        self.goal.is_some() || self.doing || !self.on_ground() || self.hiding()
    }

    pub fn errand_do(&mut self, anims: &[&'static str]) {
        if self.on_ground() && !self.hiding() {
            self.doing = true;
            self.facing = -1.0; // (his tail to the left: what he works on lies on the right)
            self.plan(anims.iter().map(|a| once(a)).collect());
        }
    }

    pub fn errand_did(&self) -> bool {
        !self.doing && self.on_ground()
    }

    pub fn errand_end(&mut self, ok: bool) {
        self.busy = false;
        self.doing = false;
        self.goal = None;
        if self.on_ground() && !self.hiding() {
            self.plan(if ok { vec![once("happy"), once("wave")] } else { vec![once("think"), once("look_around")] });
        }
    }

    // ------------------------------------------------------------ hide and seek (seek.rs)

    pub fn game_start(&mut self) {
        self.game = true;
        self.caught = false;
        self.pace = 1.0;
        self.errand_start();
    }

    pub fn game_end(&mut self) {
        self.game = false;
        self.busy = false;
        self.doing = false;
        self.there = false;
        self.goal = None;
        self.come_out();
    }

    /// Off to a hiding place: behind a window he can get to, or the taskbar.
    pub fn game_hide(&mut self, w: &World, taskbar: bool) {
        let Some(g) = self.on else { return };
        let k = self.k;
        let mut all: Vec<Ground> = w.ledges.iter().filter(|l| l.id > 0 && !matches!(l.kind, Spot::Toast | Spot::Widget) && l.x1 - l.x0 > 120.0 * k && l.bottom - l.y > self.body * 0.8).copied().collect();
        all.retain(|l| g.same(l) || self.route(&g, l, w).is_some());
        // (the taskbar is a place like the others)
        let floor = w.floor;
        let to = if taskbar || self.chance(1.0 / (all.len() as f32 + 1.0)) { floor } else { self.pick(&all).unwrap_or(floor) };
        let x = to.x0 + (to.x1 - to.x0) * (0.12 + 0.76 * self.rand());
        self.set_goal(to.id, x, Why::Hide);
        self.plan(vec![once("giggle")]);
    }

    /// Off to look somewhere he hasn't been, or where he heard it.
    pub fn game_go(&mut self, w: &World, heard: Option<(f32, f32)>, been: &mut Vec<(isize, i32)>) {
        let k = self.k;
        let cell = |g: &Ground, x: f32| (g.id, (x / (350.0 * k)) as i32);
        if let Some((x, y)) = heard {
            // what lies under that noise
            let under = w.all().filter(|l| l.id >= 0 && l.has(x) && l.y >= y - 20.0).min_by(|a, b| a.y.total_cmp(&b.y)).copied().unwrap_or(w.floor);
            self.errand_go(under.id, x.clamp(under.x0, under.x1));
            return;
        }
        let mut spots: Vec<(Ground, f32)> = vec![];
        for g in w.all().filter(|g| g.id >= 0 && g.x1 - g.x0 > 60.0 * k) {
            let n = ((g.x1 - g.x0) / (350.0 * k)).ceil().max(1.0);
            spots.extend((0..n as usize).map(|i| (*g, g.x0 + (g.x1 - g.x0) * (i as f32 + 0.5) / n)));
        }
        let new: Vec<(Ground, f32)> = spots.iter().filter(|s| !been.contains(&cell(&s.0, s.1))).copied().collect();
        // (the near ones first, mostly)
        let mut pick = self.pick(if new.is_empty() { &spots } else { &new });
        for _ in 0..2 {
            let other = self.pick(if new.is_empty() { &spots } else { &new });
            if let (Some(a), Some(b)) = (pick, other) {
                let d = |s: &(Ground, f32)| (s.1 - self.x).abs() + (s.0.y - self.y).abs();
                pick = Some(if d(&b) < d(&a) { b } else { a });
            }
        }
        if let Some((g, x)) = pick {
            been.push(cell(&g, x));
            self.errand_go(g.id, x);
        }
    }

    pub fn game_do(&mut self, moves: &[&'static str]) {
        self.there = false;
        self.errand_do(moves);
    }

    /// He goes on with it: started again when it has run out.
    pub fn game_keep(&mut self, name: &'static str) {
        if self.on_ground() && !self.hiding() && self.queue.is_empty() && matches!(self.anim_name(), "idle" | "settle") && self.mode == Mode::Seq {
            self.plan(vec![for_(name, 3.0)]);
            self.t = 1.0; // (his hands stay where they are)
        }
    }

    /// The same with how long each takes (0: once).
    pub fn game_steps(&mut self, steps: &[(&'static str, f32)]) {
        self.there = false;
        self.goal = None;
        if self.on_ground() && !self.hiding() {
            self.doing = true;
            self.plan(steps.iter().map(|&(a, t)| if t > 0.0 { for_(a, t) } else { once(a) }).collect());
        }
    }

    /// He runs there (or only walks), wherever he was going to before.
    pub fn game_run(&mut self, x: f32, fast: bool) {
        if let Some(p) = &mut self.pending_walk {
            (p.0, p.1) = (x, fast);
        } else if let Mode::Walk { target, run, .. } = &mut self.mode {
            *target = x;
            let new = *run != fast;
            *run = fast;
            if new {
                self.set_anim(if fast { "run" } else { "walk" });
            }
        } else if self.mode == Mode::Seq && self.on_ground() && !(self.lives && self.live.is_down()) {
            self.walk(x, true, false);
        }
    }

    /// Over the one who runs after him.
    pub fn game_leap(&mut self, way: f32) {
        if self.on_ground() && matches!(self.mode, Mode::Walk { .. } | Mode::Seq) && !(self.lives && self.live.is_down()) {
            self.facing = way;
            self.pending_walk = None;
            self.hop(way * 640.0 * self.k, -1150.0 * self.k, true);
        }
    }

    /// He stands there with nothing left to do.
    pub fn waits(&self) -> bool {
        self.mode == Mode::Seq && self.on_ground() && self.goal.is_none() && self.queue.is_empty() && matches!(self.anim_name(), "idle" | "settle")
    }

    /// He looks over there for a moment.
    pub fn looks_at(&mut self, x: f32, y: f32) {
        self.sees = ((x, y), self.clock + 0.3);
        if self.mode == Mode::Seq && self.on_ground() && (x - self.x).abs() > 20.0 * self.k {
            self.facing = (x - self.x).signum();
        }
    }

    /// Out of his hiding place, found or not.
    pub fn game_out(&mut self) {
        self.come_out();
    }

    // ------------------------------------------------------------ with his hands (live_act.rs)

    fn act(&self) -> Act {
        if self.mode != Mode::Seq {
            return if self.mode == Mode::Ride && self.anim_name() == "surf" { Act::Surf } else { Act::No };
        }
        match self.anim_name() {
            "wave" => Act::Wave,
            "cheer" => Act::Cheer,
            "dance" => Act::Dance,
            "pat" => Act::Pat,
            "give" => Act::Give,
            "carry" => Act::Carry,
            "catch" => Act::Catch,
            "throw" => Act::Throw,
            "shove" => Act::Shove,
            "knock" => Act::Knock,
            "haul" => Act::Haul,
            "embrace" => Act::Hug,
            "love" => Act::Love,
            "angry" => Act::Angry,
            "headbang" => Act::Bang,
            "draw" => Act::Draw,
            "inspect" => Act::Inspect,
            "peek" => Act::Peek,
            "surf" => Act::Surf,
            "speak" => Act::Talk,
            "attend" | "idle" | "blink" | "watch_l" | "watch_r" | "look_around" if self.say.is_some() => Act::Talk,
            "attend" => Act::Attend,
            _ => Act::No,
        }
    }

    /// One of his own units, on the screen.
    pub fn unit(&self) -> f32 {
        self.px
    }

    /// What his hand goes to, for a moment.
    pub fn hand_to(&mut self, x: f32, y: f32) {
        self.aim = ((x, y), self.clock + 0.3);
    }

    /// The top of his head on the screen.
    pub fn head_at(&self) -> (f32, f32) {
        let t = if self.lives { self.live.top() } else { [0.0, if matches!(self.anim_name(), "sit" | "cry" | "read") { 3.3 } else { 3.72 }] };
        (self.x + t[0] * self.px, self.y - t[1] * self.px)
    }

    /// Between his hands: what he carries is there.
    pub fn holds_at(&self) -> (f32, f32) {
        let t = if self.lives { self.live.holds() } else { [0.0, 1.3] };
        (self.x + t[0] * self.px, self.y - t[1] * self.px)
    }

    /// Something pulls him along the ground: his feet have to follow.
    pub fn drift(&mut self, dx: f32) {
        if self.lives && self.on_ground() {
            self.live.at[0] += dx / self.px;
        }
    }

    /// Something gives way all of a sudden: he staggers.
    pub fn jolt(&mut self, way: f32) {
        if self.lives && self.on_ground() {
            self.live.push([way, 0.0], 1.0);
        }
    }

    /// He fell, and isn't up again.
    pub fn fell(&self) -> bool {
        self.lives && self.live.is_down()
    }

    /// Up a side of the window (`by`: +1 its left one, -1 its right one, 0 the nearest), from the ground it
    /// reaches down to. False: he can't.
    pub fn game_climb(&mut self, t: &Ground, by: f32, w: &World) -> bool {
        let Some(g) = self.on.filter(|_| self.on_ground() && !self.hiding()) else { return false };
        self.goal = Some(Goal { id: t.id, x: self.x, why: Why::Errand, tries: 8, since: self.clock });
        let t = w.ground(t.id, self.x).unwrap_or(*t);
        // (only by its side, however low it is)
        let side = [(t.wall_l, 1.0), (t.wall_r, -1.0)].into_iter().filter_map(|(x, s)| x.map(|x| (x - s * 3.0, s))).filter(|s| g.has(s.0) && (by == 0.0 || by == s.1) && g.y - t.bottom <= 2.6 * self.body).min_by(|a, b| (a.0 - self.x).abs().total_cmp(&(b.0 - self.x).abs()));
        let Some((foot, side)) = side else {
            self.goal = None;
            return false;
        };
        self.climb = Some((t.id, side));
        self.go_then(foot, "climb");
        true
    }

    /// Both hands on the edge, waiting for somebody's.
    pub fn at_the_edge(&self) -> bool {
        matches!(self.mode, Mode::Climb { latched: true, .. }) && (self.waited > 0.0 || self.over > 0.0)
    }

    pub fn climbs(&self) -> bool {
        matches!(self.mode, Mode::Climb { .. })
    }

    /// He jumps up there (somebody's head).
    pub fn game_jump(&mut self, x: f32, y: f32) {
        if self.on_ground() {
            self.goal = None;
            self.jump_to(x, y);
        }
    }

    /// On his way down onto something.
    pub fn drops(&self) -> bool {
        self.mode == Mode::Fall && self.vy > 0.0
    }

    /// He sits on it and goes where it goes; every picture.
    pub fn ride(&mut self, x: f32, y: f32) {
        if self.mode != Mode::Ride {
            self.queue.clear();
            self.goal = None;
            self.on = None;
            self.asleep = false;
            self.mode = Mode::Ride;
            self.set_anim("sit");
            self.t = 0.0;
        }
        (self.x, self.y) = (x, y);
    }

    /// He stands on something that moves; every picture.
    pub fn surf(&mut self, x: f32, y: f32, how: &'static str) {
        self.ride(x, y);
        if self.anim_name() != how {
            self.set_anim(how);
            self.t = 0.0;
        }
    }

    pub fn rides(&self) -> bool {
        self.mode == Mode::Ride
    }

    pub fn ride_end(&mut self, way: f32) {
        if self.mode == Mode::Ride {
            self.facing = way;
            self.start_fall(way * 260.0 * self.k, -520.0 * self.k, FallKind::Leap);
        }
    }

    /// He jumps for the pointer.
    pub fn hang_on(&mut self, x: f32, y: f32) {
        if !self.on_ground() {
            return;
        }
        let (tx, ty) = (x - DANGLE[0] * self.px, y + DANGLE[1] * self.px);
        if self.y - ty < 0.1 * self.px {
            return;
        }
        self.jump_to(tx, ty);
        self.grabs = true;
        // (not too far to the side: a hop from right under it)
        if (tx - self.x).abs() > 300.0 * self.k {
            let g = self.on.unwrap();
            self.grabs = false;
            self.walk(tx.clamp(g.x0 + 20.0 * self.k, g.x1.max(g.x0 + 21.0 * self.k) - 20.0 * self.k), false, false);
        }
    }

    pub fn hangs(&self) -> bool {
        matches!(self.mode, Mode::Hang { .. })
    }

    fn update_hang(&mut self, w: &World, dt: f32, until: f32) {
        let k = self.k;
        let (cx, cy) = w.cursor;
        // he swings after it, like anything that hangs
        self.swing.vel += ((cx - self.hang_was) / (230.0 * k)).clamp(-0.5, 0.5);
        self.hang_was = cx;
        self.swing.step(0.04 * (self.clock * 2.6).sin(), 30.0, 1.1, dt);
        self.swing.v = self.swing.v.clamp(-1.0, 1.0);
        let (s, c) = (self.swing.v + TILT).sin_cos();
        let (hx, hy) = (DANGLE[0] * self.px, -DANGLE[1] * self.px);
        self.x = cx - (hx * c - hy * s);
        self.y = cy + 7.0 * k - (hx * s + hy * c);
        // (you want it back: he lets go at once, and flies if you were quick)
        let until = if w.user_idle < 0.3 { until.min(self.clock + 0.9) } else { until };
        self.mode = Mode::Hang { until };
        let quick = self.cursor_speed > 1500.0 * k;
        if quick || self.clock > until || self.y > w.floor.y {
            let vx = if quick { (cx - self.cursor_prev.0 + self.swing.vel * -120.0 * k).clamp(-500.0 * k, 500.0 * k) } else { 0.0 };
            self.y = self.y.min(w.floor.y - 1.0);
            self.start_fall(vx, if quick { -260.0 * k } else { 0.0 }, FallKind::Air);
        }
    }

    /// Off to the side of a window that stands in his way down here, to push it. False: there is none.
    pub fn shove(&mut self, w: &World) -> bool {
        let Some(g) = self.on else { return false };
        let px = self.px;
        let at = w.ledges.iter().filter(|l| l.id > 0 && l.y < g.y - 2.4 * px && l.bottom > g.y - 1.2 * px).flat_map(|l| [(l.wall_l, 1.0), (l.wall_r, -1.0)]).filter_map(|(x, s)| x.map(|x| (x, s, x - s * 1.12 * px)));
        let Some((wall, _, x)) = at.filter(|a| a.2 > g.x0 + px && a.2 < g.x1 - px).min_by(|a, b| (a.2 - self.x).abs().total_cmp(&(b.2 - self.x).abs())).filter(|a| (a.2 - self.x).abs() < 700.0 * self.k) else { return false };
        let y = g.y - 1.5 * px;
        self.go_then(x, "shove");
        let then = if self.chance(0.5) { "shrug" } else { "facepalm" };
        self.queue.extend([once(then)]);
        self.wall_at = (wall, y);
        true
    }

    /// The game is over for him, but he has something else to do already.
    pub fn game_off(&mut self) {
        self.game = false;
        self.pace = 1.0;
    }

    pub fn game_pace(&mut self, p: f32) {
        self.pace = p;
    }

    pub fn game_there(&mut self) -> bool {
        std::mem::take(&mut self.there)
    }

    pub fn on_his_way(&self) -> bool {
        self.goal.is_some() || !matches!(self.mode, Mode::Seq)
    }

    pub fn can_play(&self) -> bool {
        self.on_ground() && !self.hiding()
    }

    pub fn hidden(&self) -> bool {
        self.hiding()
    }

    pub fn caught(&self) -> bool {
        self.caught
    }

    /// how far his body is over the edge already, 0 to 1
    fn across(&self) -> f32 {
        smooth((self.over - 0.42) / 0.38)
    }

    fn come_out(&mut self) {
        if let Mode::Hide { id, .. } = self.mode {
            self.mode = Mode::Hide { id, until: self.clock };
        }
    }

    /// Every click on him counts, whatever else it does. True: clicked again and again, enough!
    /// Off he goes, and sulks.
    pub fn fed_up(&mut self) -> bool {
        self.pokes = if self.clock - self.poked < 1.2 { self.pokes + 1 } else { 1 };
        self.poked = self.clock;
        if self.pokes < 5 || self.busy || !self.on.is_some_and(|g| g.id >= 0) {
            return false;
        }
        self.pokes = 0;
        self.plan(vec![once("surprised"), once("hide_in")]);
        true
    }

    /// a click without dragging: wakes him, finds him, tickles him, or he hops
    pub fn poke(&mut self) {
        if self.hiding() {
            self.soul.affection = (self.soul.affection + 0.01).min(1.0);
            self.caught = self.game;
            self.come_out();
            return;
        }
        if !self.on_ground() || self.busy {
            return;
        }
        if self.asleep {
            self.plan(vec![once("surprised"), once("stand_up")]);
        } else if self.chance(0.6) {
            self.last_happy = self.clock;
            if self.chance(self.soul.affection) {
                self.soul.affection = (self.soul.affection + 0.01).min(1.0);
                self.plan(vec![once("love")]);
                return;
            }
            self.soul.affection = (self.soul.affection + 0.01).min(1.0);
            self.plan(vec![once("happy")]);
        } else {
            self.hop(0.0, -950.0 * self.k, false);
        }
    }

    pub fn pick_up(&mut self, anims: &[Anim], cursor: (f32, f32)) {
        self.asleep = false;
        self.grabs = false;
        self.queue.clear();
        self.goal = None;
        self.reading = false;
        self.sink = 0.0;
        self.mode = Mode::Held;
        self.on = None;
        self.set_anim("held");
        self.grab = anims[self.anim].grab;
        self.grab_at = cursor;
        self.drag_hist.clear();
    }

    pub fn is_held(&self) -> bool {
        self.mode == Mode::Held
    }

    /// one line about what he is up to (for MOMO_DEBUG)
    pub fn status(&self) -> String {
        format!(
            "{:?} anim={} on={:?} goal={:?} energy={:.2} bored={:.2} music_on={} reading={} sink={:.0}",
            self.mode,
            self.anim_name(),
            self.on.map(|g| (g.id, g.kind)),
            self.goal.map(|g| (g.id, g.why)),
            self.energy,
            self.boredom,
            self.music_on,
            self.reading,
            self.sink
        )
    }

    /// he would like a folder opened (taken once)
    pub fn take_open_request(&mut self) -> bool {
        std::mem::take(&mut self.open_req)
    }

    /// a folder window was opened for him: he goes to hide in it
    pub fn hide_in(&mut self, id: isize) {
        self.pending_hide = Some((id, self.clock));
    }

    /// the window he just stopped hiding behind (taken once)
    pub fn take_left_hide(&mut self) -> Option<isize> {
        self.left_hide.take()
    }

    /// the window he is tucked in behind, if any
    pub fn behind(&self) -> Option<isize> {
        match self.mode {
            Mode::Hide { id, .. } if self.sink > 0.5 && id != 0 => Some(id),
            _ => None,
        }
    }

    /// behind the taskbar: what is under this line can't be seen
    pub fn below(&self) -> Option<f32> {
        self.on.filter(|g| g.id == 0 && self.hiding()).map(|g| g.y)
    }

    pub fn drag(&mut self, anims: &[Anim], cursor: (f32, f32)) {
        let h = &anims[self.anim];
        self.grab_at = cursor;
        self.x = cursor.0 + (h.anchor.0 - h.grab.0);
        self.y = cursor.1 + (h.anchor.1 - h.grab.1);
        self.drag_hist.push((self.clock, cursor.0, cursor.1));
        let now = self.clock;
        self.drag_hist.retain(|s| now - s.0 < 0.1);
    }

    pub fn release(&mut self) {
        let (mut vx, mut vy) = (0.0, 0.0);
        if let (Some(a), Some(b)) = (self.drag_hist.first(), self.drag_hist.last()) {
            let dt = (b.0 - a.0).max(0.016);
            vx = (b.1 - a.1) / dt;
            vy = (b.2 - a.2) / dt;
        }
        let max = 3200.0 * self.k;
        let (vx, vy) = (vx.clamp(-max, max), vy.clamp(-max, max));
        let kind = if vx.hypot(vy) > 1100.0 * self.k { FallKind::Tumble } else { FallKind::Air };
        if kind == FallKind::Tumble {
            self.soul.affection = (self.soul.affection - 0.02).max(0.0);
        }
        self.start_fall(vx, vy, kind);
    }

    fn start_fall(&mut self, vx: f32, vy: f32, kind: FallKind) {
        self.asleep = false;
        self.queue.clear();
        self.mode = Mode::Fall;
        self.fall = kind;
        self.on = None;
        self.sink = 0.0;
        self.vx = vx;
        self.vy = vy;
        self.fall_top = self.y;
        self.bonked = false;
        self.set_anim(match kind {
            FallKind::Air => "air",
            FallKind::Scared => "fall_scared",
            FallKind::Tumble => "tumble",
            FallKind::Leap => "leap",
        });
        if vx.abs() > 1.0 {
            self.facing = vx.signum();
        }
    }

    // ------------------------------------------------------------ every frame

    pub fn update(&mut self, anims: &[Anim], w: &World, dt: f32) {
        self.landed = false;
        self.clock += dt;
        self.t += dt;
        let k = self.k;
        let u = self.unit;
        self.px = (anims[self.anim].grab.1.abs() * self.scale / (TOP - FEET)).max(1.0);

        // how fast the pointer moves (smoothed)
        let (cx, cy) = w.cursor;
        let sp = (cx - self.cursor_prev.0).hypot(cy - self.cursor_prev.1) / dt.max(1e-3);
        self.cursor_speed += (sp - self.cursor_speed) * (dt * 8.0).min(1.0);
        self.cursor_prev = w.cursor;

        // energy: being awake costs, sleep restores. Boredom grows when nothing happens.
        if self.asleep {
            self.energy = (self.energy + dt / 60.0).min(1.0);
        } else {
            let cost = match self.mode {
                Mode::Walk { run: true, .. } | Mode::Climb { .. } => 1.0 / 120.0,
                _ if self.anim_name() == "dance" => 1.0 / 150.0,
                _ => 1.0 / 700.0,
            };
            self.energy = (self.energy - dt * cost).max(0.0);
        }
        if self.mode == Mode::Seq && matches!(self.anim_name(), "idle" | "sit" | "look_around" | "watch_l" | "watch_r") {
            self.boredom = (self.boredom + dt / 150.0).min(1.0);
        }

        // the user came back after a while: wake up
        if w.user_idle > 30.0 {
            self.user_was_away = true;
        } else if self.user_was_away && w.user_idle < 1.0 {
            self.user_was_away = false;
            if self.asleep && self.on_ground() {
                self.plan(vec![for_("sleep", 0.8), once("wake"), once("stand_up"), once("wave")]);
            }
        }

        // standing on something: ride along when it moves, fall when it goes away
        if let Some(g) = self.on {
            let now = w.ground(g.id, self.x).filter(|n| (n.y - g.y).abs() < 60.0 || g.id <= 0);
            match now {
                Some(n) if self.x >= n.x0 - 6.0 && self.x <= n.x1 + 6.0 || (g.id != 0 && n.x1 - n.x0 < 40.0) => {
                    if g.id != 0 {
                        let dx = (n.x0 - g.x0 + n.x1 - g.x1) * 0.5;
                        let dy = n.y - g.y;
                        self.x += dx;
                        if g.id == -1 {
                            if dx.abs() > 60.0 * k || dy.abs() > 3.0 {
                                self.x = n.mid(); // the caret jumped (new line): hop along
                                if self.mode == Mode::Seq {
                                    self.plan(vec![once("land"), for_("sit", 1.0)]);
                                }
                            }
                        } else if (dx.abs() > 2.0 || dy.abs() > 2.0) && self.mode == Mode::Seq && !self.asleep && self.anim_name() != "teeter" && !self.busy {
                            // (the ground goes one way, he the other)
                            if self.lives && !self.live.is_down() {
                                if self.clock - self.shoved > 0.5 {
                                    self.shoved = self.clock;
                                    self.live.push([(-dx / (6.0 * k)).clamp(-0.9, 0.9), 0.0], 1.0);
                                }
                            } else if !self.lives {
                                self.plan(vec![for_("teeter", 0.7)]); // wobbles while the window moves
                            }
                        }
                    }
                    self.y = n.y;
                    self.on = Some(n);
                }
                _ if !matches!(self.mode, Mode::Held | Mode::Fall | Mode::Climb { .. }) => {
                    let kind = if g.id > 0 { FallKind::Scared } else { FallKind::Air };
                    self.reading = false;
                    if self.hiding() {
                        self.left_hide = Some(g.id);
                    }
                    self.start_fall(0.0, 0.0, kind);
                }
                _ => {}
            }
        }

        // being petted: the pointer resting on him
        let over = (cx - self.x).abs() < 24.0 * u && cy < self.y && cy > self.y - 58.0 * u;
        if over && self.cursor_speed < 260.0 * k && self.on_ground() && !self.hiding() {
            self.hover += dt;
        } else {
            self.hover = 0.0;
        }
        if self.hover > 0.9 && !self.busy && self.clock - self.last_happy > 6.0 && self.mode == Mode::Seq {
            self.last_happy = self.clock;
            self.hover = 0.0;
            self.soul.pets += 1;
            self.soul.affection = (self.soul.affection + 0.03).min(1.0);
            self.boredom = 0.0;
            if self.asleep {
                self.plan(vec![once("wake"), once("stand_up"), once("love")]);
            } else {
                self.plan(vec![once("love"), for_("watch", 1.5)]);
            }
        }

        // the pointer zooms by close to the ground: a baby can't resist chasing it
        let low = cy > self.y - 160.0 * k && cy < self.y + 40.0 * k;
        if self.on_ground()
            && !self.busy
            && !self.asleep
            && !self.hiding()
            && !self.reading
            && self.goal.is_none()
            && low
            && self.cursor_speed > 900.0 * k
            && (cx - self.x).abs() < 600.0 * k
            && self.clock - self.last_chase > 7.0 - 4.0 * self.soul.playful
            && self.energy > 0.25
            && !matches!(self.mode, Mode::Walk { chase: true, .. } | Mode::Crouch { .. })
        {
            self.last_chase = self.clock;
            self.boredom = 0.0;
            let g = self.on.unwrap();
            if g.x1 - g.x0 > 60.0 * k {
                self.walk(cx.clamp(g.x0 + 10.0 * k, g.x1 - 10.0 * k), true, true);
            }
        }

        // a quick wave when the pointer arrives near him
        let close = (cx - self.x).abs() < 120.0 * k && cy > self.y - 260.0 * k && cy < self.y + 40.0 * k;
        if close
            && !self.busy
            && self.clock - self.last_wave > 50.0 - 25.0 * self.soul.cuddly
            && self.mode == Mode::Seq
            && !self.asleep
            && matches!(self.anim_name(), "idle" | "watch_l" | "watch_r" | "look_around")
        {
            self.last_wave = self.clock;
            self.plan(vec![once("wave"), for_("watch", 2.0)]);
        }

        if !self.busy && !matches!(self.mode, Mode::Hide { .. }) {
            self.react(w, dt);
        }

        // bop to the beat
        let nodding = matches!(self.anim_name(), "bop" | "bop_cool" | "guitar" | "guitar_cool" | "dance");
        if w.beat && w.music > 0.3 && self.on_ground() && !self.asleep && !nodding && matches!(self.mode, Mode::Seq | Mode::Walk { .. }) {
            self.bob = 1.0;
        }
        self.bob = (self.bob - dt * 7.0).max(0.0);

        // (he fell over: first he gets up)
        let lies = self.lives && self.live.is_down() && matches!(self.mode, Mode::Seq | Mode::Walk { .. } | Mode::Crouch { .. });
        if lies {
            self.t = 0.0;
        }
        match self.mode {
            _ if lies => {}
            Mode::Held => {
                let mut vx = 0.0;
                if let (Some(a), Some(b)) = (self.drag_hist.first(), self.drag_hist.last()) {
                    vx = (b.1 - a.1) / (b.0 - a.0).max(0.016);
                }
                let target = (-vx * 0.00045 / k).clamp(-0.7, 0.7);
                self.swing.step(target, 38.0, 3.2, dt);
            }
            Mode::Fall => self.update_fall(w, dt),
            Mode::Crouch { vx, vy, leap } => {
                if self.t >= anims[self.anim].duration() {
                    self.y -= 1.0;
                    self.start_fall(vx, vy, if leap { FallKind::Leap } else { FallKind::Air });
                }
            }
            Mode::Walk { target, run, chase } => self.update_walk(anims, w, dt, target, run, chase),
            Mode::Climb { id, side, latched } => self.update_climb(anims, w, dt, id, side, latched),
            Mode::Hide { id, until } => self.update_hide(w, dt, id, until),
            Mode::Hang { until } => self.update_hang(w, dt, until),
            Mode::Ride => {}
            Mode::Seq => {
                self.swing.step(0.0, 60.0, 9.0, dt);
                // "watch" = look at the pointer, on whichever side it is
                if self.anim_name().starts_with("watch") {
                    let right = cx > self.x; // watch frames are never mirrored
                    let t = self.t;
                    self.set_anim(if right { "watch_r" } else { "watch_l" });
                    self.t = t;
                }
                let dur = anims[self.anim].duration();
                // (he has said it: no hands without words. A voice may need a moment before the first one)
                if self.anim_name() == "speak" {
                    (self.began, self.hushed) = if self.say.is_some() { (true, 0.0) } else { (self.began, self.hushed + dt) };
                    if self.hushed > if self.began { 0.35 } else { 4.0 } {
                        self.step_left = Some(0.0);
                    }
                } else {
                    (self.began, self.hushed) = (false, 0.0);
                }
                let done = match self.step_left.as_mut() {
                    Some(left) => {
                        *left -= dt;
                        *left <= 0.0
                    }
                    None => self.t >= dur,
                };
                if done {
                    if self.queue.is_empty() {
                        self.step_left = Some(0.0);
                        self.decide(w);
                    } else {
                        self.next_step();
                    }
                }
            }
        }
        self.squash.step(0.0, 210.0, 11.0, dt);
        self.balance(anims, w, dt);
    }

    // ------------------------------------------------------------ his balance (live.rs)

    /// Does his body move by balance now? (Sitting, dancing, climbing and the like are played.)
    fn living(&self, music: f32) -> bool {
        match self.mode {
            Mode::Walk { .. } | Mode::Crouch { .. } | Mode::Climb { .. } | Mode::Hang { .. } => true,
            Mode::Fall => matches!(self.fall, FallKind::Air | FallKind::Leap),
            Mode::Held => true,
            Mode::Ride => self.anim_name() == "surf",
            Mode::Hide { .. } => false,
            Mode::Seq => match self.anim_name() {
                _ if self.lives && self.live.is_down() => true,
                "walk" => self.scene,
                "wave" | "cheer" | "dance" | "pat" | "give" | "carry" | "catch" | "throw" | "shove" | "knock" | "embrace" | "haul" | "speak" | "attend" | "love" | "angry" | "headbang" | "draw" | "inspect" | "peek" | "surf" => true,
                "rise" | "settle" | "land" | "land_hard" | "bump" | "trip" | "teeter" => true,
                // (to music and when he talks he moves with it)
                "idle" | "blink" | "watch_l" | "watch_r" | "look_around" => self.carries || self.say.is_some() || music < 0.3 || self.asleep,
                _ => false,
            },
        }
    }

    pub fn live(&self) -> Option<&Live> {
        self.lives.then_some(&self.live)
    }

    /// Moves his body on, and him with it where his feet take him.
    fn balance(&mut self, anims: &[Anim], w: &World, dt: f32) {
        if w.fg_changed || w.page_changed {
            if let Some(g) = w.fg.and_then(|id| w.ledges.iter().find(|g| g.id == id)) {
                self.sees = ((g.mid(), g.y), self.clock + 1.5);
            }
        }
        let on = self.living(w.music);
        let was = std::mem::replace(&mut self.lives, on);
        if !on {
            self.told = usize::MAX;
            return;
        }
        let px = self.px;
        let x = self.x / px;
        if !was {
            self.live.stand(x);
        }
        self.live.shift(x - self.live.at[0]);
        if let Some(g) = self.on {
            // (a narrow perch is as wide as he needs)
            let (mid, half) = (g.mid() / px, ((g.x1 - g.x0) * 0.5 / px).max(1.3));
            self.live.floor = [mid - half, mid + half];
        } else {
            self.live.floor = [-1e6, 1e6];
        }
        let new = self.told != self.anim;
        self.told = self.anim;
        let mut ask = Ask::default();
        let (cx, cy) = w.cursor;
        match self.mode {
            Mode::Walk { target, run, chase } => ask = Ask { to: Some(if chase { cx } else { target } / px), run, look: None },
            Mode::Crouch { .. } => self.live.crouch(),
            Mode::Climb { id, side, latched: true } => {
                let edge = w.ground(id, self.x).map_or(0.0, |t| self.y - t.y);
                let off = (side * 2.0 + side * self.body * 0.24 * self.close) * (1.0 - self.across()) - side * 26.0 * self.k * self.across();
                let hangs = self.waited > 0.0 && self.over == 0.0;
                self.live.wall(Wall { side, off: off / px, edge: edge / px, up: self.climbed, over: self.over, hangs });
            }
            Mode::Hang { .. } => self.live.hang(self.swing.v),
            Mode::Held => {
                let v = match (self.drag_hist.first(), self.drag_hist.last()) {
                    (Some(a), Some(b)) => [(b.1 - a.1) / (b.0 - a.0).max(0.016) / px, (a.2 - b.2) / (b.0 - a.0).max(0.016) / px],
                    _ => [0.0; 2],
                };
                self.live.held(v);
            }
            Mode::Climb { .. } if self.anim_name() == "crouch" => self.live.crouch(),
            Mode::Climb { side, .. } => self.live.fly([0.0, -self.vy / px], side),
            Mode::Fall => self.live.fly([self.vx / px, -self.vy / px], if self.vx.abs() > 60.0 * self.k { self.vx.signum() } else { 0.0 }),
            _ => {
                let hard = self.anim_name() == "land_hard";
                self.live.touch(hard);
                match self.anim_name() {
                    "land_hard" | "trip" if new && !self.live.is_down() => self.live.fall([self.facing, 0.0]),
                    "bump" if new => self.live.push([-1.0 * self.facing, 0.0], 1.0),
                    "teeter" if new => self.live.push([0.55 * self.facing, 0.0], 1.0),
                    // (sweeping: to and fro)
                    "walk" => {
                        if let Some(g) = self.on {
                            let m = 50.0 * self.k;
                            let to = if self.facing > 0.0 { g.x1 - m } else { g.x0 + m };
                            if (to - self.x) * self.facing < 30.0 * self.k {
                                self.facing = -self.facing;
                            }
                            ask.to = Some(to / px);
                        }
                    }
                    _ => {}
                }
            }
        }
        // what he looks at: something new, your pointer when it moves near him, or whatever he likes
        let at = |x: f32, y: f32| [x / px, (self.y - y) / px];
        let near = (cx - self.x).hypot(cy - self.y + self.body * 0.7) < 14.0 * px;
        ask.look = if matches!(self.act(), Act::Talk | Act::Attend) || self.mode == Mode::Held && self.t > 1.2 {
            // (at you, and off to the side for a moment now and then)
            let q = self.clock * 0.31;
            Some(if (q.fract()) < 0.86 { [x, 3.05] } else { [x + if q as i32 % 2 == 0 { 1.6 } else { -1.6 }, 3.7] })
        } else if self.mode == Mode::Held {
            // (first up at the hand that has him)
            Some([x, 5.2])
        } else if matches!(self.act(), Act::Love | Act::Angry) {
            Some([x, 3.0])
        } else if self.clock < self.sees.1 {
            Some(at(self.sees.0 .0, self.sees.0 .1))
        } else if self.anim_name() == "look_around" {
            // one way, the other way, and up
            let q = self.t * 0.75;
            Some([x + 4.0 * (q * std::f32::consts::TAU * 0.5).sin().clamp(-0.6, 0.6) / 0.6, 3.1 + 0.7 * (q * 2.1).sin()])
        } else if self.anim_name().starts_with("watch") || w.user_idle < 2.5 && near && !matches!(self.mode, Mode::Walk { .. }) {
            Some(at(cx, cy))
        } else {
            None
        };
        // the pointer runs into him: he feels it
        let hit = (cx - self.x).abs() < self.body * 0.30 && cy < self.y && cy > self.y - self.body * 0.8;
        if hit && self.cursor_speed > 2600.0 * self.k && self.mode == Mode::Seq && !self.busy && self.on.is_some_and(|g| g.id >= 0) && self.clock - self.shoved > 5.0 {
            self.shoved = self.clock;
            let way = (cx - self.pointer_was).signum();
            self.live.push([way * (0.7 + 0.7 * (self.cursor_speed / (9000.0 * self.k)).min(1.0)), 0.0], 1.0);
        }
        self.pointer_was = cx;
        let act = if self.pushes && matches!(self.mode, Mode::Walk { .. }) { Act::Push } else if self.carries && matches!(self.mode, Mode::Walk { .. } | Mode::Seq) && !matches!(self.anim_name(), "throw") { Act::Carry } else { self.act() };
        if act == Act::Shove {
            self.aim = (self.wall_at, self.clock + 0.1);
            self.sees = (self.wall_at, self.clock + 0.3);
        }
        if matches!(act, Act::Draw | Act::Inspect) && self.clock < self.aim.1 {
            self.sees = (self.aim.0, self.clock + 0.3);
        }
        let aim = if self.clock < self.aim.1 { Some(self.aim.0) } else { (act == Act::Wave && self.clock < self.sees.1).then_some(self.sees.0) };
        self.live.says(self.say);
        self.live.idles(self.mode == Mode::Seq && !self.busy && self.goal.is_none() && self.want.is_none() && self.say.is_none() && matches!(self.anim_name(), "idle" | "blink"));
        self.live.does(act, self.t, aim.map(|a| at(a.0, a.1)), w.beat && w.music > 0.3, dt);
        self.live.update(dt, &ask);
        if self.on.is_some() {
            self.x = self.live.at[0] * px;
        }
    }

    fn update_walk(&mut self, anims: &[Anim], w: &World, dt: f32, target: f32, run: bool, chase: bool) {
        let k = self.k;
        let (cx, _) = w.cursor;
        let target = if chase { cx } else { target };
        let dir = if target < self.x { -1.0 } else { 1.0 };
        if (target - self.x).abs() > 20.0 * k {
            self.facing = dir;
        }
        let dir = self.facing;
        let g = self.on.unwrap_or(w.floor);

        // clumsy baby: trips now and then (more when running)
        let trip_rate = if self.game { 0.015 } else if run { 0.05 } else { 0.01 };
        if self.goal.is_none() && self.chance(trip_rate * dt) {
            self.plan(vec![once("trip"), for_("idle", 0.6)]);
            return;
        }
        // (his body has come to a stop: there, or as near the edge as he dares. Never on his way for ever)
        let _ = anims;
        let rests = self.lives && self.t > 0.1 && self.live.arrived() || self.t > 30.0;
        let m = 45.0 * k;
        if rests && !chase && ((dir < 0.0 && self.x <= g.x0 + m && target < self.x - 12.0 * k) || (dir > 0.0 && self.x >= g.x1 - m && target > self.x + 12.0 * k)) {
            if !self.queue.is_empty() {
                self.mode = Mode::Seq; // going somewhere: this edge is where the next leg starts
                self.next_step();
            } else if g.id != 0 {
                // the edge of a window: teeter, then hop down or turn back
                let mut s = vec![for_("teeter", 1.2 + self.rand())];
                if self.chance(0.55) {
                    s.push(once("hop_off"));
                } else {
                    s.push(once("look_around"));
                    self.facing = -dir;
                }
                self.plan(s);
            } else {
                self.facing = -dir;
                self.plan(vec![once("look_around")]);
            }
            return;
        }
        if chase {
            if (cx - self.x).abs() < 70.0 * k {
                // close enough: pounce!
                let d = if cx < self.x { -1.0 } else { 1.0 };
                self.facing = d;
                self.hop(d * 380.0 * k, -820.0 * k, true);
            } else if self.cursor_speed < 150.0 * k && self.clock - self.last_chase > 4.0 {
                self.plan(vec![for_("watch", 1.5)]); // lost interest
            }
            return;
        }
        if rests {
            if self.queue.is_empty() {
                if self.goal.is_some() {
                    self.mode = Mode::Seq;
                    self.step_left = Some(0.0);
                    self.decide(w);
                } else {
                    let secs = 1.0 + self.rand() * 2.0;
                    self.plan(vec![for_("idle", secs)]);
                }
            } else {
                self.mode = Mode::Seq;
                self.next_step();
            }
        }
    }

    fn update_climb(&mut self, anims: &[Anim], w: &World, dt: f32, id: isize, side: f32, latched: bool) {
        let k = self.k;
        let wall = w.ground(id, self.x).and_then(|t| if side > 0.0 { t.wall_l } else { t.wall_r }.map(|wx| (t, wx)));
        let Some((t, wx)) = wall else {
            self.goal = None;
            self.start_fall(0.0, 0.0, FallKind::Scared); // the window went away under his paws
            return;
        };
        self.x += (wx - side * 2.0 - self.x) * if latched { 1.0 } else { 1.0 - (-dt / 0.05).exp() };
        self.facing = side;
        if !latched {
            // crouch, then spring up to where the window's side starts
            if self.anim_name() == "crouch" {
                if self.t < anims[self.anim].duration() {
                    return;
                }
                let gap = self.y - (t.bottom - 6.0 * k);
                if gap <= 4.0 {
                    self.mode = Mode::Climb { id, side, latched: true };
                    self.set_anim("walk");
                    return;
                }
                self.vy = -(2.0 * Self::G * k * gap).sqrt();
                self.set_anim("air");
            }
            self.vy += Self::G * k * dt;
            self.y += self.vy * dt;
            if self.vy >= 0.0 || self.y <= t.bottom - 6.0 * k {
                self.vy = 0.0;
                self.mode = Mode::Climb { id, side, latched: true };
                self.set_anim("walk");
            }
            return;
        }
        self.close += (1.0 - self.close) * (1.0 - (-dt / 0.07).exp());
        // up an app to the box you type in: a quick scramble, so he gets there while you type
        let hurry = if id == -1 { 3.5 } else { 1.0 };
        let left = (self.y - t.y) / self.px;
        if self.over == 0.0 {
            if left > HIGH * 0.96 {
                // (an arm pulls, he goes up, and rests an instant: not like a lift)
                let speed = anims[self.anim].speed.max(30.0 * k) * 1.25 * hurry * heave(self.climbed);
                self.y -= speed * dt;
                self.climbed += speed * dt / self.px;
                return;
            }
            // both hands on the edge. Somebody up there gives him a hand?
            if self.waits_for_hand && self.waited < 7.0 {
                self.waited += dt;
                return;
            }
            self.deep = left;
        }
        // over the top: he sags, pulls, folds over the edge, and gets his feet under him
        self.over += dt * hurry / 1.25;
        self.y = t.y + self.deep * self.px * (1.0 - smooth((self.over - 0.10) / 0.50));
        self.x = wx - side * 2.0 + side * (2.0 + 26.0 * k) * self.across();
        if self.over >= 1.0 {
            self.over = 0.0;
            self.waits_for_hand = false;
            self.y = t.y;
            self.x = (wx + side * 26.0 * k).clamp(t.x0 + 4.0, t.x1 - 4.0);
            self.on = Some(t);
            self.soul.climbs += 1;
            self.plan(vec![once("land")]);
        }
    }

    fn update_hide(&mut self, w: &World, dt: f32, id: isize, until: f32) {
        let k = self.k;
        let full = self.body + 8.0 * self.unit;
        let peek = self.body * if id == 0 { 0.34 } else { 0.42 };
        let (cx, cy) = w.cursor;
        let deep = self.sink > full - 1.0 && self.sink_to >= full;
        if self.clock >= until {
            // time to come out (or found!): over the top, or now and then out through the bottom
            if deep && self.sink_to >= full {
                if let Some(g) = self.on.filter(|g| g.bottom < w.floor.y - self.body * 0.5 && g.bottom - g.y > self.body) {
                    if self.chance(0.45) {
                        self.left_hide = Some(id);
                        self.sink = 0.0;
                        self.y = g.bottom + self.body * 0.9;
                        self.start_fall(0.0, 0.0, FallKind::Air); // drops out from under the window
                        self.pass_through = Some(g.id);
                        return;
                    }
                }
            }
            self.sink_to = 0.0;
            if self.sink <= 0.5 {
                self.sink = 0.0;
                self.mode = Mode::Seq;
                self.left_hide = Some(id);
                let a = if self.chance(0.6) { "happy" } else { "wave" };
                self.plan(vec![once(a), for_("watch", 1.0)]);
                return;
            }
        } else if self.clock >= self.next_peek {
            if self.sink_to > self.body * 0.8 {
                self.sink_to = peek; // peek out
                self.next_peek = self.clock + 1.5 + self.rand() * 2.5;
                self.set_anim("watch_l");
            } else {
                self.sink_to = full; // duck back in, and creep somewhere else inside
                self.next_peek = self.clock + (2.5 + self.rand() * 6.0) * if self.game { self.pace } else { 1.0 };
                self.set_anim("walk");
                if let Some(g) = self.on {
                    let m = 30.0 * k;
                    if g.x1 - g.x0 > 2.0 * m {
                        self.inside_x = g.x0 + m + (g.x1 - g.x0 - 2.0 * m) * self.rand();
                    }
                }
            }
        }
        // inside, out of sight: creep along to the next peeking spot
        if deep && (self.inside_x - self.x).abs() > 2.0 {
            let d = (self.inside_x - self.x).signum();
            self.facing = d;
            self.x += d * (70.0 * k * dt).min((self.inside_x - self.x).abs());
        } else if deep && self.anim_name() == "walk" {
            self.set_anim("sit");
        }
        if self.anim_name().starts_with("watch") {
            let t = self.t;
            self.set_anim(if cx > self.x { "watch_r" } else { "watch_l" });
            self.t = t;
        }
        // the pointer comes close while he peeks: the shy ones duck
        let near = (cx - self.x).abs() < 150.0 * k && cy > self.y - 300.0 * k && cy < self.y + 40.0 * k;
        if near && self.clock < until && self.sink_to < self.body * 0.8 && self.chance(self.soul.shy * dt * 2.5) {
            self.sink_to = full;
            self.next_peek = self.clock + 1.5 + self.rand() * 2.0;
            self.set_anim("sit");
        }
        let speed = if self.clock >= until { 700.0 } else { 320.0 } * k * dt;
        self.sink += (self.sink_to - self.sink).clamp(-speed, speed);
    }

    fn update_fall(&mut self, w: &World, dt: f32) {
        let k = self.k;
        self.vy += Self::G * k * dt;
        self.vx *= (1.0 - 0.3 * dt).max(0.0);
        if self.grabs {
            // got it?
            let (hx, hy) = (self.x + DANGLE[0] * self.px, self.y - DANGLE[1] * self.px);
            if (hx - w.cursor.0).hypot(hy - w.cursor.1) < self.body * 0.42 {
                (self.grabs, self.last_hang, self.hang_was) = (false, self.clock, w.cursor.0);
                self.queue.clear();
                self.swing = Spring { v: -TILT * 0.7, vel: (self.vx / (300.0 * k)).clamp(-3.0, 3.0) };
                self.mode = Mode::Hang { until: self.clock + 4.0 + 3.0 * self.soul.playful };
                return;
            }
        }
        let ny = self.y + self.vy * dt;
        let mut nx = self.x + self.vx * dt;
        self.fall_top = self.fall_top.min(self.y);
        let (l, r) = (w.floor.x0 + 24.0 * k, w.floor.x1 - 24.0 * k);
        if nx < l || nx > r {
            if self.vx.abs() > 700.0 * k {
                self.bonked = true;
            }
            self.vx = -self.vx * 0.45;
            nx = nx.clamp(l, r);
        }
        let mut landed = None;
        if self.vy > 0.0 {
            for g in w.all() {
                if Some(g.id) == self.pass_through && g.id != 0 {
                    continue;
                }
                if self.y <= g.y + 1.0 && ny >= g.y && nx >= g.x0 - 2.0 && nx <= g.x1 + 2.0 {
                    if landed.is_none_or(|l: Ground| g.y < l.y) {
                        landed = Some(*g);
                    }
                }
            }
            if landed.is_none() && ny > w.floor.y {
                landed = Some(w.floor);
            }
        }
        self.x = nx;
        let Some(g) = landed else {
            self.y = ny;
            let target = (self.vx * 0.00018 / k).clamp(-0.5, 0.5);
            self.swing.step(target, 30.0, 4.0, dt);
            return;
        };
        self.pass_through = None;
        self.grabs = false;
        self.landed = true;
        self.y = g.y;
        self.x = self.x.clamp(g.x0, g.x1.max(g.x0));
        self.on = Some(g);
        let height = g.y - self.fall_top;
        let hard = height > 420.0 * k || self.vy > 2100.0 * k || self.fall == FallKind::Tumble;
        self.squash.vel -= 2.5 + 9.0 * (self.vy / (2200.0 * k)).min(1.0);
        self.vx = 0.0;
        self.vy = 0.0;
        let going = self.goal.is_some();
        let mut s = if hard && !going {
            vec![once("land_hard"), for_("idle", 0.6)]
        } else {
            vec![once("land")]
        };
        if self.bonked && !hard {
            s.push(once("bump"));
        }
        if self.fall == FallKind::Scared && !hard {
            s.push(once("look_around"));
        }
        if self.fall == FallKind::Leap {
            s = vec![once("land"), once("happy")]; // caught it!
        }
        self.plan(s);
    }

    pub fn look(&self, anims: &[Anim], w: &World) -> Look {
        let a = &anims[self.anim];
        // (things he holds are on his right, except going left)
        let mirror = a.view == View::Side && self.facing > 0.0;
        let held = self.mode == Mode::Held;
        let rot = match self.mode {
            Mode::Hang { .. } => self.swing.v + TILT,
            _ if held || self.mode == Mode::Fall => self.swing.v,
            _ => 0.0,
        };
        // climbing: next to the wall, his hands on it
        let wall = match self.mode {
            Mode::Climb { side, latched: true, .. } => Some(side),
            _ => None,
        };
        let away = wall.map_or(0.0, |s| -s * self.body * 0.24 * self.close * (1.0 - self.across()));
        let (pivot, at) = if held { (a.grab, self.grab_at) } else { (a.anchor, (self.x + away, self.y + self.sink)) };
        let gy = match self.on {
            Some(g) => g.y,
            None => w.all().filter(|g| g.has(self.x) && g.y >= self.y - 1.0).map(|g| g.y).fold(w.floor.y, f32::min),
        };
        let height = (gy - self.y).max(0.0);
        let hidden = self.sink > 0.5 || matches!(self.mode, Mode::Climb { .. } | Mode::Ride);
        Look {
            anim: self.anim,
            t: self.t,
            sx: if mirror { -1.0 } else { 1.0 },
            sy: 1.0,
            rot,
            pivot,
            at,
            shadow: if hidden { 0.0 } else { (1.0 - height / (500.0 * self.k)).clamp(0.0, 1.0) },
            shadow_y: gy,
            wall: wall.is_some(),
            edge: (self.hiding() && self.sink > 0.5 && self.sink < self.body * 0.8).then_some(self.sink),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// how much of ten minutes he sleeps while music plays, with somebody there or not
    fn asleep(anims: &[Anim], alone: bool) -> f32 {
        let floor = Ground::floor(1000.0, 0.0, 1900.0);
        let mut p = Pet::new(anims, 150.0, 1.0, 900.0, 990.0, Soul::default());
        let (dt, mut naps, mut all) = (0.05, 0u32, 0u32);
        for i in 0..16_000u32 {
            let t = i as f32 * dt;
            let w = World {
                floor, ledges: vec![], caret: None, cursor: (100.0, 100.0),
                user_idle: if alone { t } else { 1.0 },
                night: false, music: 1.0, beat: i % 10 == 0, music_at: None, video: false,
                typing: 0.0, typing_in: None, sent: false, message: None, fg: None, fg_changed: false,
                page_changed: false, music_app: None, perch_new: false, perching: false,
            };
            p.update(anims, &w, dt);
            if t > 200.0 {
                all += 1;
                naps += p.asleep() as u32;
            }
        }
        naps as f32 / all as f32
    }

    #[test]
    fn he_naps_when_alone_even_with_music() {
        let anims = crate::anim::all(150.0);
        let (alone, with_you) = (asleep(&anims, true), asleep(&anims, false));
        println!("asleep: alone {alone:.2}, with somebody {with_you:.2}");
        assert!(alone > 0.7 && with_you < 0.5 && alone > with_you, "{alone} {with_you}");
    }

    /// Ten different days on a busy desktop: he gets where he goes, never jumps from one place to
    /// another, never hangs, and his place is always a number.
    #[test]
    fn his_feet_take_him_everywhere() {
        let anims = crate::anim::all(130.0);
        let (mut worst, mut long, mut why) = (0.0f32, 0.0f32, std::collections::BTreeMap::<String, u32>::new());
        let (mut walks, mut falls, mut on_window) = (0, 0, 0);
        for day in 0..10u64 {
            let mut p = Pet::new(&anims, 150.0, 1.0, 900.0, 990.0, Soul::roll(day * 977 + 3));
            p.seed(day);
            let (dt, mut going, mut down) = (1.0 / 60.0, 0.0f32, false);
            let mut win = 600.0f32;
            for i in 0..60 * 240u32 {
                let t = i as f32 * dt;
                if (i / 60) % 40 == 7 {
                    win += if (i / 2400) % 2 == 0 { 3.0 } else { -3.0 };
                }
                let g = |y: f32, x0: f32, x1: f32, id| Ground { y, x0, x1, id, kind: Spot::Window, bottom: y + 260.0, wall_l: Some(x0), wall_r: Some(x1) };
                let s = (t * 0.37 + day as f32).sin();
                let w = World {
                    floor: Ground::floor(1000.0, 0.0, 1900.0), ledges: vec![g(720.0, win, win + 420.0, 5), g(430.0, 1300.0, 1800.0, 6), g(860.0, 120.0, 150.0, 8)],
                    caret: None, cursor: (950.0 + 900.0 * s, 940.0), user_idle: 5.0, night: false, music: 0.0, beat: false, music_at: None, video: false,
                    typing: 0.0, typing_in: None, sent: false, message: (i % 3000 == 2999).then_some(6), fg: Some(5), fg_changed: i % 1700 == 0, page_changed: false, music_app: None, perch_new: false, perching: false,
                };
                if i % 1500 == 1400 { p.command(["walk_to", "jump", "wave", "drop"][(i / 1500) as usize % 4], Some(100.0 + 170.0 * day as f32)); }
                if i % 4000 == 3900 { p.pick_up(&anims, (p.x, p.y - 100.0)); }
                if p.is_held() {
                    let q = (i % 4000 - 3899) as f32;
                    p.drag(&anims, (p.grab_at.0 + if q > 30.0 { 24.0 } else { 0.0 }, p.grab_at.1 - 4.0));
                    if q > 38.0 { p.release(); }
                }
                let (x, mode, name) = (p.x, p.mode, p.anim_name().to_string());
                p.update(&anims, &w, dt);
                assert!(p.x.is_finite() && p.y.is_finite());
                let ground = p.on_ground() && p.lives && !p.landed && !matches!(mode, Mode::Climb { .. } | Mode::Held | Mode::Hide { .. });
                let d = (p.x - x).abs();
                if ground && d > 7.0 {
                    *why.entry(format!("{name} {mode:?}").chars().take(24).collect()).or_default() += 1;
                }
                if ground { worst = worst.max(d); }
                going = if matches!(p.mode, Mode::Walk { chase: false, .. }) { going + dt } else { 0.0 };
                long = long.max(going);
                walks += u32::from(matches!(p.mode, Mode::Walk { .. }) && !matches!(mode, Mode::Walk { .. }));
                falls += u32::from(p.live.is_down() && p.lives && !down);
                down = p.live.is_down() && p.lives;
                on_window += u32::from(p.on.is_some_and(|g| g.id > 0));
            }
        }
        println!("{walks} walks, the longest {long:.1} s, {falls} falls, {:.0} % on windows; {worst:.1} px at most in one picture {why:?}", on_window as f32 / 1440.0);
        assert!(walks > 60 && long < 29.0 && worst < 14.0 && falls > 3 && on_window > 3000);
    }
}
