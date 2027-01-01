//! How the pet moves its body: every move the brain (pet.rs) asks for by name is a pose worked out
//! afresh each frame, and on top of it what makes it look alive: breathing, blinking, looking at your
//! pointer, and ears, hair, hem and tail that lag behind and settle by themselves.

use crate::body::{Rig, Want, HAND};
use crate::draw::Canvas;
use crate::figure::{Figure, Joint, Shot, Turn, FEET, TOP};
use crate::outfit::{self, Outfit};
use std::f32::consts::{PI, TAU};

/// What goes on around the body this frame.
#[derive(Clone, Copy, Default)]
pub struct Now<'a> {
    /// the move, how long it has been going and how long it takes
    pub name: &'a str,
    pub t: f32,
    pub secs: f32,
    /// seen from the side, going this way (+1 right)
    pub side: bool,
    pub facing: f32,
    /// where it is on the screen, and how fast it really moves (body units a second)
    pub speed: (f32, f32),
    /// the pointer, from its eyes (body units, y up), and how long you left the mouse alone
    pub pointer: (f32, f32),
    pub rested: f32,
    pub beat: bool,
    /// he talks: what his mouth looks like
    pub talking: Option<crate::mouth::Say>,
    pub landed: bool,
    /// climbing a wall
    pub wall: bool,
    /// peeking over an edge this high up its body: its hands lie on it
    pub edge: Option<f32>,
    pub dressed: bool,
    /// something new over there (from its eyes, body units): it wants to see
    pub notice: Option<(f32, f32)>,
    /// how it feels: tired and low (-1) .. lively (+1)
    pub mood: f32,
    /// he stands or goes by balance (live.rs): this is how
    pub live: Option<&'a crate::live::Live>,
}

#[derive(Clone, Copy)]
struct Bones {
    root: usize,
    body: usize,
    chest: usize,
    hem: usize,
    head: usize,
    ear: [usize; 2],
    lock: [usize; 2],
    hand: [usize; 2],
    foot: [usize; 2],
    fringe: usize,
    eye: [usize; 2],
    lash: [usize; 2],
    arc: [usize; 2],
    brow: [usize; 2],
    blush: [usize; 2],
    smile: usize,
    mouth: usize,
    line: usize,
    tail: [usize; 4],
    /// how far he sits (its height)
    sit: usize,
}

/// What the moves are written for. (His real bones: body.rs)
const B: Bones = Bones {
    root: 0,
    body: 1,
    chest: 2,
    hem: 3,
    head: 4,
    ear: [5, 6],
    lock: [7, 8],
    hand: [9, 10],
    foot: [11, 12],
    fringe: 13,
    eye: [14, 15],
    lash: [16, 17],
    arc: [18, 19],
    brow: [20, 21],
    blush: [22, 23],
    smile: 24,
    mouth: 25,
    line: 26,
    tail: [27, 28, 29, 30],
    sit: 31,
};
const BONES: usize = 32;

/// the shapes his screen can show, as numbered in the filmed moves: left and right on the picture
const SHAPE: [[&str; 2]; 12] = [
    ["+e.open.R", "+e.open.L"],
    ["+e.arc.R", "+e.arc.L"],
    ["+e.angry.R", "+e.angry.L"],
    ["+e.heart.R", "+e.heart.L"],
    ["+e.star.R", "+e.star.L"],
    ["+e.squint.R", "+e.squint.L"],
    ["+e.madsquint.R", "+e.madsquint.L"],
    ["+e.spiral.R", "+e.spiral.L"],
    ["+e.line.R", "+e.line.L"],
    ["+e.sleep.R", "+e.sleep.L"],
    ["+e.dot.R", "+e.dot.L"],
    ["+e.bars.R", "+e.bars.L"],
];
const OPEN: u8 = 0;
const ARC: u8 = 1;
const ANGRY: u8 = 2;
const HEART: u8 = 3;
const STAR: u8 = 4;
const SQUINT: u8 = 5;
const SPIRAL: u8 = 7;
const LINE: u8 = 8;
const SLEEP: u8 = 9;
const DOT: u8 = 10;
const BARS: u8 = 11;

/// The moves that were filmed (art/meshy): which film.
fn film_of(name: &str) -> Option<&'static str> {
    Some(match name {
        "walk" => "walk",
        "spin" => "jump",
        "doze" => "sleepy",
        "mantle" => "mantle",
        _ => return None,
    })
}
/// how far one round of the filmed walk takes him, in the figure's units: his feet stay where they stand
const STEP: f32 = 1.84;

#[derive(Clone)]
struct Pose {
    j: Vec<Joint>,
    lids: [f32; 2],
    /// how much of its own will it has here: looking about, breathing
    calm: f32,
    look: f32,
}

/// follows with a lag, overshoots a little, settles
#[derive(Clone, Copy, Default)]
struct Spring {
    x: f32,
    v: f32,
}

impl Spring {
    fn step(&mut self, to: f32, k: f32, damp: f32, dt: f32) -> f32 {
        let n = (dt / 0.006).ceil().max(1.0);
        for _ in 0..n as usize {
            self.v += (k * (to - self.x) - damp * self.v) * dt / n;
            self.x += self.v * dt / n;
        }
        self.x
    }
}

/// What is left of the last move while the next one has begun: how far each joint still is from where
/// it should be, and how fast it was going. It dies away like a soft spring, so nothing stops dead and
/// what comes last (head, hands) arrives last.
#[derive(Clone, Copy, Default)]
struct Rest {
    off: [f32; 9],
    vel: [f32; 9],
}

fn nine(j: &Joint) -> [f32; 9] {
    let (r, l, s) = (j.rot, j.loc, j.size);
    [r[0], r[1], r[2], l[0], l[1], l[2], s[0], s[1], s[2]]
}
fn joint(v: [f32; 9]) -> Joint {
    Joint { rot: [v[0], v[1], v[2]], loc: [v[3], v[4], v[5]], size: [v[6], v[7], v[8]] }
}
/// the short way round
fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

/// A small thing it does while it just stands there.
#[derive(Clone, Copy, PartialEq)]
enum Fidget {
    None,
    /// up on its toes and back
    Toes,
    /// hands behind its back, rocking
    Rock,
    /// hands together before its belly
    Clasp,
    /// looks down at itself, straightens its clothes
    Tidy,
    /// taps a foot
    Tap,
    /// a deep breath, shoulders up and down
    Sigh,
}

pub struct Actor {
    fig: Figure,
    rig: Rig,
    mouth: crate::mouth::Mouth,
    /// every bone now, before the last change of film, and how far that has gone
    body: Vec<Turn>,
    left: Vec<Turn>,
    fade: f32,
    film: Option<(usize, bool)>,
    lived: bool,
    /// what his screen shows, what it wants to, and the wink between them
    shape: [u8; 2],
    wink: f32,
    shut: f32,
    b: Bones,
    now: Pose,
    /// the move alone, before what the springs add to it
    base: Pose,
    was_base: Pose,
    rest: Vec<Rest>,
    /// how quickly what is left of the last move dies away
    snap: f32,
    from: Pose,
    name: String,
    blend: f32,
    // how it stands, and what it feels like doing
    weight: Spring,
    weight_to: f32,
    weight_at: f32,
    fidget: (Fidget, f32, f32),
    fidget_at: f32,
    /// (dropped halfway, it fades)
    fidget_on: f32,
    // what happens to it
    seen: (f32, f32),
    shy: Spring,
    perk: Spring,
    scare_at: f32,
    notice: ((f32, f32), f32),
    groove: Spring,
    groove_way: f32,
    lean: Spring,
    drag: [Spring; 2],
    stretch: Spring,
    own: [f32; 4],
    own_was: [f32; 4],
    speech: Spring,
    says: f32,
    yaw: Spring,
    look: [Spring; 2],
    glance: (f32, f32),
    glance_at: f32,
    blink: f32,
    blink_at: f32,
    twitch_at: f32,
    clock: f32,
    stride: f32,
    // what follows the body
    was: (f32, f32),
    push: (f32, f32),
    ears: [Spring; 2],
    locks: [Spring; 2],
    nod: [Spring; 2],
    hem: [Spring; 2],
    tail: [[Spring; 2]; 4],
    squash: Spring,
    bob: Spring,
    rng: u32,
    with: Vec<&'static str>,
    outfit: Outfit,
    /// the pose of the last picture
    drawn: Option<(Vec<Turn>, Vec<&'static str>)>,
    /// the middle of the head on the canvas, as last drawn
    pub head: (f32, f32),
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// up over `a` seconds, down over the last `z`
fn env(t: f32, d: f32, a: f32, z: f32) -> f32 {
    ease(t / a) * ease((d - t) / z)
}
/// never repeats itself, about -1..1
fn drift(t: f32, s: f32) -> f32 {
    ((t * 0.31 + s).sin() + 0.6 * (t * 0.73 + s * 2.1).sin() + 0.35 * (t * 1.37 + s * 3.7).sin()) / 1.95
}
fn hop(p: f32) -> f32 {
    (p.fract() * PI).sin().abs()
}

struct Draft<'a> {
    p: Pose,
    b: &'a Bones,
}

impl Draft<'_> {
    fn new<'a>(b: &'a Bones, n: usize) -> Draft<'a> {
        let mut d = Draft { p: Pose { j: vec![Joint::default(); n], lids: [0.0; 2], calm: 1.0, look: 1.0 }, b };
        d.face(0.0, 1.0, 0.0, 0.0);
        d.blush(0.55);
        d
    }
    fn rot(&mut self, b: usize, x: f32, y: f32, z: f32) {
        let r = &mut self.p.j[b].rot;
        *r = [r[0] + x, r[1] + y, r[2] + z];
    }
    fn mov(&mut self, b: usize, x: f32, y: f32, z: f32) {
        let r = &mut self.p.j[b].loc;
        *r = [r[0] + x, r[1] + y, r[2] + z];
    }
    fn size(&mut self, b: usize, x: f32, y: f32, z: f32) {
        self.p.j[b].size = [x, y, z];
    }
    /// a hand (0 left, 1 right on the picture) somewhere: x outwards
    fn hand(&mut self, k: usize, x: f32, y: f32, z: f32) {
        let s = if k == 0 { -1.0 } else { 1.0 };
        self.p.j[self.b.hand[k]].loc = [s * (x - HAND[0]), y - HAND[1], z - HAND[2]];
    }
    fn hands(&mut self, x: f32, y: f32, z: f32) {
        self.hand(0, x, y, z);
        self.hand(1, x, y, z);
    }
    /// closed in a smile (0..1), the cat's mouth, a flat mouth, an open one
    fn face(&mut self, glad: f32, cat: f32, flat: f32, open: f32) {
        let b = *self.b;
        for k in 0..2 {
            let e = 1.0 - glad;
            self.size(b.eye[k], e, e, 1.0);
            self.size(b.lash[k], e, e, 1.0);
            self.size(b.arc[k], glad, glad, 1.0);
        }
        self.size(b.smile, cat, cat, 1.0);
        self.size(b.line, flat, flat, 1.0);
        self.size(b.mouth, if open > 0.0 { 0.55 + open * 0.45 } else { 0.0 }, open, 1.0);
    }
    fn lids(&mut self, l: f32, r: f32) {
        self.p.lids = [l, r];
    }
    /// up (+) or down, and frowning (+) or sad
    fn brows(&mut self, up: f32, frown: f32) {
        for (k, s) in [(0, -1.0), (1, 1.0)] {
            self.p.j[self.b.brow[k]].loc[1] = up;
            self.p.j[self.b.brow[k]].rot[2] = s * frown;
        }
    }
    fn blush(&mut self, v: f32) {
        for k in 0..2 {
            self.size(self.b.blush[k], v, v, 1.0);
        }
    }
    fn ears(&mut self, v: f32) {
        // up and forward (+), hanging (-)
        self.rot(self.b.ear[0], 0.0, 0.0, -v * 0.3);
        self.rot(self.b.ear[1], 0.0, 0.0, v * 0.3);
    }
    /// the whole of it wider and lower (+), or stretched
    fn squat(&mut self, v: f32) {
        self.size(self.b.root, 1.0 + v * 0.5, 1.0 - v, 1.0 + v * 0.5);
    }
    fn sit(&mut self, v: f32) {
        self.p.j[self.b.sit].loc[1] = self.p.j[self.b.sit].loc[1].max(v);
        for (k, s) in [(0, -1.0), (1, 1.0)] {
            // (on the edge of the taskbar or of a window: his legs hang down in front of it)
            self.mov(self.b.foot[k], s * 0.05 * v, -0.50 * v, 0.46 * v);
            self.rot(self.b.foot[k], 0.14 * v, s * 0.16 * v, 0.0);
        }
    }
    fn wag(&mut self, t: f32, much: f32) {
        for (i, b) in self.b.tail.iter().enumerate() {
            let a = (t - i as f32 * 0.55).sin() * much;
            self.p.j[*b].rot[2] += a;
            self.p.j[*b].rot[1] += a * 0.5;
        }
    }
}

/// The pose of a move, `t` seconds into it.
fn act(b: &Bones, bones: usize, n: &Now, stride: f32) -> (Pose, Vec<&'static str>) {
    let (t, d) = (n.t, n.secs.max(0.1));
    let mut p = Draft::new(b, bones);
    // (what he holds or puts on for this move only)
    let mut with: Vec<&'static str> = vec![];
    let beat = t * TAU * 0.5 * 2.0;
    match n.name {
        "walk" | "run" | "teeter" if n.name != "teeter" => {
            let run = n.name == "run";
            // one stride: a step of each foot. The body rolls over the foot that stands.
            let c = stride * TAU;
            let (roll, up, reach) = if run { (0.07, 0.24, 0.42) } else { (0.115, 0.09, 0.27) };
            p.mov(b.root, 0.0, hop(stride * 2.0) * up, 0.0);
            p.rot(b.body, if run { 0.24 } else { 0.05 }, c.sin() * 0.10, -c.sin() * roll);
            p.rot(b.head, if run { -0.16 } else { 0.0 }, -c.sin() * 0.06, c.sin() * roll * 0.7);
            for (k, s) in [(0, 0.0), (1, PI)] {
                let a = c + s;
                p.mov(b.foot[k], 0.0, a.sin().max(0.0) * if run { 0.30 } else { 0.17 }, -a.cos() * reach);
                p.rot(b.foot[k], a.cos() * 0.35, 0.0, 0.0);
                let w = -a.cos();
                if run {
                    p.hand(k, 0.86, -1.15 - w * 0.12, 0.45 - w * 0.55);
                } else {
                    p.hand(k, 0.78, -1.42 + w.abs() * 0.05, 0.62 - w * 0.34);
                }
            }
            if run {
                p.face(0.0, 0.0, 0.0, 0.5);
                p.brows(0.03, 0.0);
                p.ears(-0.7);
                p.wag(c, 0.10);
            }
            if n.wall {
                for k in 0..2 {
                    let a = (c + k as f32 * PI).sin();
                    p.hand(k, 0.45, -0.75 + a * 0.45, 1.25);
                }
                p.rot(b.head, -0.25, 0.0, 0.0);
            }
            p.p.look = 0.35;
        }
        "teeter" => {
            let w = (t * 9.0).sin();
            p.rot(b.body, 0.16 + 0.07 * (t * 6.3).sin(), 0.0, w * 0.12);
            p.hand(0, 1.30, -0.75 + w * 0.40, 0.35);
            p.hand(1, 1.30, -0.75 - w * 0.40, 0.35);
            p.face(0.0, 0.0, 0.0, 0.75);
            p.brows(0.08, -0.25);
            p.ears(0.6);
            p.p.look = 0.2;
        }
        "air" | "leap" => {
            // up: long and thin; on the way down it opens up
            let down = (-n.speed.1 / 9.0).clamp(-1.0, 1.0);
            p.squat(-0.08);
            p.rot(b.body, -0.12 * down + if n.name == "leap" { 0.35 } else { 0.0 }, 0.0, 0.0);
            p.hands(1.12, -0.95 + 0.55 * down.max(0.0), if n.name == "leap" { 1.0 } else { 0.35 });
            for k in 0..2 {
                p.mov(b.foot[k], 0.0, 0.05, 0.12);
                p.rot(b.foot[k], 0.35, 0.0, 0.0);
            }
            p.face(0.0, 0.0, 0.0, 0.55);
            p.brows(0.06, 0.0);
            p.ears(-0.3 + 0.8 * down);
        }
        "fall_scared" | "tumble" => {
            let w = t * 19.0;
            p.hand(0, 1.20 + 0.10 * w.cos(), 0.10 + 0.35 * w.sin(), 0.45);
            p.hand(1, 1.20 - 0.10 * w.cos(), 0.10 - 0.35 * w.sin(), 0.45);
            for k in 0..2 {
                p.mov(b.foot[k], 0.0, 0.10 * (w + k as f32 * PI).sin(), 0.2);
            }
            p.face(0.0, 0.0, 0.0, 1.1);
            p.brows(0.12, -0.4);
            p.ears(1.0);
            p.blush(0.2);
            p.p.look = 0.0;
        }
        "held" => {
            // dangling: hands and feet hang and paddle a little
            let w = (t * 3.1).sin();
            p.hand(0, 0.80, -1.55 + 0.08 * w, 0.72);
            p.hand(1, 0.80, -1.55 - 0.08 * w, 0.72);
            for (k, s) in [(0, 1.0), (1, -1.0)] {
                p.mov(b.foot[k], 0.0, -0.10 + 0.04 * w * s, -0.05 + 0.10 * w * s);
                p.rot(b.foot[k], 0.45 + 0.2 * w * s, 0.0, 0.0);
            }
            p.squat(-0.07);
            p.face(0.0, 0.0, 0.0, 0.42);
            p.brows(0.08, -0.15);
            p.ears(0.8);
        }
        "crouch" | "pounce_ready" => {
            let e = ease(t / 0.12);
            p.squat(0.22 * e);
            p.rot(b.body, 0.22 * e, 0.0, if n.name == "crouch" { 0.0 } else { (t * 22.0).sin() * 0.04 });
            p.rot(b.head, -0.20 * e, 0.0, 0.0);
            p.hands(0.85, -1.55, 0.55);
            p.face(0.0, 0.5, 0.0, 0.0);
            p.brows(-0.02, 0.18);
            p.wag(t * 16.0, 0.12);
        }
        "land" | "settle" | "rise" => {
            let e = (1.0 - t / d).clamp(0.0, 1.0);
            p.squat(if n.name == "land" { 0.16 * e * e } else { 0.05 * (PI * t / d).sin() });
            p.hands(HAND[0] + 0.30 * e, HAND[1] - 0.12 * e, HAND[2] - 0.25 * e);
            p.lids(0.35 * e, 0.35 * e);
        }
        "land_hard" | "hurt" | "bump" | "trip" => {
            let e = env(t, d + 0.4, 0.06, 0.4);
            p.squat(0.24 * e);
            p.rot(b.body, if n.name == "trip" { 0.42 * e } else { -0.10 * e }, 0.0, 0.10 * e);
            p.rot(b.head, 0.16 * e, 0.0, (t * 26.0).sin() * 0.05 * e);
            if n.name == "trip" {
                p.hands(0.95, -1.75, 1.15);
            } else {
                p.hands(0.62, 0.62, 1.20);
            }
            p.face(1.0, 0.0, 0.0, 0.45);
            for k in 0..2 {
                p.p.j[b.arc[k]].size[1] = -0.8; // > <
            }
            p.brows(-0.03, -0.35);
            p.ears(-1.4);
        }
        "dizzy" => {
            let w = t * 5.0;
            p.rot(b.body, 0.06 * w.cos(), 0.0, 0.13 * w.sin());
            p.rot(b.head, 0.10 * (w + 0.8).cos(), 0.0, 0.16 * (w + 0.8).sin());
            p.lids(0.55, 0.35);
            p.face(0.0, 0.0, 1.3, 0.0);
            p.brows(0.02, -0.35);
            p.ears(-0.8);
            p.p.look = 0.0;
        }
        "bop" | "bop_cool" | "listen" => {
            let h = hop(t);
            p.sit(0.6);
            p.rot(b.body, 0.0, 0.0, 0.07 * (beat * 0.5).sin());
            p.rot(b.head, 0.09 * (1.0 - h), 0.10 * (beat * 0.25).sin(), 0.11 * (beat * 0.5).sin());
            p.mov(b.chest, 0.0, 0.05 * h, 0.0);
            p.hand(0, 0.72, -1.25 + 0.14 * h, 0.95);
            p.hand(1, 0.72, -1.25 + 0.14 * (1.0 - h), 0.95);
            p.face(if n.name == "bop" { 0.0 } else { 1.0 }, 1.0, 0.0, 0.0);
            p.wag(beat * 0.5, 0.11);
            if n.name == "listen" {
                with.push("+headphones");
            }
            if n.name == "bop_cool" {
                with.push("+shades");
            }
            p.p.look = 0.3;
        }
        "guitar" | "guitar_cool" => {
            let h = hop(t * 0.75);
            p.sit(0.6);
            p.rot(b.body, 0.0, -0.10, 0.05 * (beat * 0.375).sin());
            p.rot(b.head, 0.16 - 0.10 * h, -0.18, 0.09 * (beat * 0.375).sin() + 0.06);
            p.hand(0, 0.80 + 0.06 * (t * 2.3).sin(), -1.02, 1.36);
            p.hand(1, 0.30, -1.52 + 0.16 * (t * 15.0).sin() * (0.6 + 0.4 * (t * 2.0).sin()), 1.42);
            p.face(1.0, 1.0, 0.0, 0.0);
            p.wag(beat * 0.375, 0.10);
            with.push("+guitar");
            if n.name == "guitar_cool" {
                with.push("+shades");
                p.face(0.0, 1.0, 0.0, 0.0);
            }
            p.p.look = 0.1;
        }
        "dance" => {
            let c = t * TAU * 1.05;
            let on = env(t, d, 0.2, 0.25);
            p.mov(b.root, 0.16 * (c * 0.5).sin() * on, 0.20 * hop(c / TAU * 1.0) * on, 0.0);
            p.rot(b.body, 0.0, 0.45 * (c * 0.5).sin() * on, -0.14 * (c * 0.5).sin() * on);
            p.rot(b.head, 0.0, -0.30 * (c * 0.5).sin() * on, 0.16 * (c * 0.5).sin() * on);
            let up = (c * 0.5).sin() * on;
            p.hand(0, 1.12, -0.55 + 0.75 * up, 0.62);
            p.hand(1, 1.12, -0.55 - 0.75 * up, 0.62);
            for k in 0..2 {
                p.mov(b.foot[k], 0.0, 0.16 * (c * 0.5 + k as f32 * PI).sin().max(0.0) * on, 0.0);
            }
            p.face(1.0, 0.0, 0.0, 0.55);
            p.blush(0.9);
            p.wag(c * 0.5, 0.20);
        }
        "happy" | "happy_sheet" => {
            let on = env(t, d, 0.12, 0.25);
            p.mov(b.root, 0.0, 0.26 * hop(t * 2.3) * on, 0.0);
            p.squat(0.07 * (1.0 - 2.0 * hop(t * 2.3)) * on);
            p.hands(HAND[0] + 0.42 * on, HAND[1] + 1.05 * on + 0.10 * (t * 17.0).sin() * on, HAND[2] - 0.2 * on);
            p.rot(b.head, -0.10 * on, 0.0, 0.07 * (t * 9.0).sin() * on);
            p.face(1.0, 0.0, 0.0, 0.62);
            p.blush(1.0);
            p.ears(0.5);
            p.wag(t * 15.0, 0.16);
        }
        "love" => {
            let on = env(t, d, 0.3, 0.35);
            let s = (t * 4.2).sin();
            p.rot(b.body, 0.0, 0.0, 0.09 * s * on);
            p.rot(b.head, 0.06 * on, 0.0, 0.16 * s * on);
            p.hands(HAND[0] - 0.10 * on, HAND[1] + 0.88 * on, HAND[2] + 0.18 * on); // to its cheeks
            p.face(1.0, 1.0, 0.0, 0.0);
            p.blush(0.55 + 0.75 * on);
            p.ears(-0.5 * on);
            p.wag(t * 8.0, 0.18);
        }
        "wave" => {
            let on = env(t, d, 0.22, 0.25);
            p.hand(1, HAND[0] + 0.58 * on + 0.20 * (t * 12.5).sin() * on, HAND[1] + 1.45 * on, HAND[2] - 0.10 * on);
            p.rot(b.hand[1], 0.0, 0.0, -0.45 * (t * 12.5).sin() * on);
            p.rot(b.head, 0.0, 0.0, 0.13 * on);
            p.rot(b.body, 0.0, 0.0, 0.05 * on);
            p.face(1.0, 0.0, 0.0, 0.50);
            p.blush(0.8);
            p.wag(t * 9.0, 0.12);
        }
        "surprised" => {
            let on = env(t, d, 0.07, 0.3);
            p.mov(b.root, 0.0, 0.30 * (PI * (t / 0.32).min(1.0)).sin(), 0.0);
            p.squat(-0.09 * on);
            p.hands(HAND[0] + 0.20 * on, HAND[1] + 0.55 * on, HAND[2]);
            p.face(0.0, 0.0, 0.0, 0.95);
            for k in 0..2 {
                p.size(b.eye[k], 1.0 + 0.10 * on, 1.0 + 0.10 * on, 1.0);
            }
            p.brows(0.13 * on, -0.10);
            p.ears(1.2 * on);
        }
        "think" => {
            let on = env(t, d.max(1.0) + 1.0, 0.3, 0.3);
            p.hand(1, HAND[0] - 0.30 * on, HAND[1] + 0.60 * on + 0.03 * (t * 5.0).sin(), HAND[2] + 0.22 * on);
            p.hand(0, HAND[0] - 0.28 * on, HAND[1] - 0.05, HAND[2] + 0.06);
            p.rot(b.head, -0.10 * on, 0.22 * on, -0.14 * on);
            for k in 0..2 {
                p.mov(b.eye[k], 0.045 * on, 0.045 * on, 0.0);
            }
            p.face(0.0, 0.0, 1.0, 0.0);
            p.brows(0.05, 0.0);
            p.p.j[b.brow[1]].loc[1] += 0.07 * on;
            p.wag(t * 2.6, 0.09);
            p.p.look = 0.0;
        }
        "read" => {
            p.sit(1.0);
            let line = (t * 0.42).fract();
            p.rot(b.head, 0.20, -0.16 + 0.32 * line, 0.0);
            for k in 0..2 {
                p.mov(b.eye[k], -0.05 + 0.10 * line, -0.03, 0.0);
            }
            p.lids(0.22, 0.22);
            p.hands(0.42, -1.40, 1.15);
            p.face(0.0, 0.0, 1.0, 0.0);
            with.extend(["+glasses", "+book"]);
            p.p.look = 0.0;
        }
        "eat" => {
            let bite = env(t.rem_euclid(0.9), 0.9, 0.25, 0.3);
            p.sit(1.0);
            p.hand(1, 0.30 + 0.16 * (1.0 - bite), -1.05 + 0.24 * bite, 1.12);
            p.rot(b.hand[1], 0.0, 0.0, -0.75);
            p.hand(0, 0.42, -1.30, 1.10);
            p.rot(b.head, 0.10 * bite, 0.0, 0.04 * (t * 11.0).sin());
            p.face(if t.rem_euclid(3.6) > 1.8 { 1.0 } else { 0.0 }, 0.0, 0.0, 0.18 + 0.30 * (t * 13.0).sin().abs());
            p.blush(0.9);
            with.push("+bamboo");
            p.p.look = 0.2;
        }
        "coffee" => {
            let sip = env(t.rem_euclid(3.4) - 0.9, 1.7, 0.5, 0.5);
            p.sit(1.0);
            p.hand(1, 0.16, -1.18 + 0.50 * sip, 1.14 + 0.02 * sip);
            p.rot(b.hand[1], -0.45 * sip, 0.0, 0.0);
            p.hand(0, 0.24, -1.20 + 0.50 * sip, 1.10);
            p.rot(b.head, -0.10 * sip, 0.0, 0.0);
            p.face(sip, 1.0 - sip, 0.0, 0.0);
            p.blush(0.55 + 0.4 * sip);
            with.push("+cup");
        }
        "play" | "scratch" => {
            let s = (t * 15.0).sin();
            if n.name == "play" {
                p.hand(0, 0.55, -0.95 + 0.30 * s, 1.35);
                p.hand(1, 0.55, -0.95 - 0.30 * s, 1.35);
                p.rot(b.body, 0.12, 0.0, 0.05 * s);
                p.face(0.0, 1.0, 0.0, 0.0);
            } else {
                p.hand(1, 1.02 + 0.07 * s, 0.72 + 0.06 * s, 0.72);
                p.rot(b.head, 0.06, 0.0, -0.17);
                p.lids(0.45, 0.45);
                p.face(0.0, 0.0, 1.0, 0.0);
            }
            p.wag(t * 9.0, 0.12);
        }
        "sit" | "sit_down" => {
            p.sit(if n.name == "sit" { 1.0 } else { ease(t / 0.35) });
            p.hands(0.46, -1.50, 1.04);
            p.wag(t * 1.4, 0.05);
            // his feet swing a little, one after the other
            if n.name == "sit" {
                for (k, s) in [(0, 0.0), (1, 1.9)] {
                    let w = (t * 1.7 + s).sin() * ease(t / 0.8);
                    p.mov(b.foot[k], 0.0, 0.015 * w, 0.075 * w);
                    p.rot(b.foot[k], -0.16 * w, 0.0, 0.0);
                }
            }
        }
        "stand_up" => {
            p.sit(1.0 - ease(t / d));
            p.squat(-0.05 * (PI * t / d).sin());
        }
        "lie_down" | "sleep" | "wake" => {
            let e = match n.name {
                "lie_down" => ease(t / d),
                "sleep" => 1.0,
                _ => 1.0 - ease((t - 0.25) / (d - 0.25)),
            };
            let br = (t * 1.55).sin();
            p.sit(e);
            p.squat(e * (0.13 - 0.022 * br));
            p.rot(b.body, 0.10 * e, 0.0, -0.13 * e);
            p.rot(b.head, (0.24 + 0.025 * br) * e, 0.0, -0.20 * e);
            p.hands(0.62 - 0.30 * e, -1.32 - 0.14 * e, 0.98 + 0.14 * e);
            p.lids(e, e);
            p.face(0.0, 1.0 - e, 0.0, if n.name == "sleep" { 0.16 + 0.05 * br } else { 0.0 });
            p.brows(-0.02 * e, -0.12 * e);
            p.ears(-0.8 * e);
            // the tail comes round like a blanket
            for (i, k) in b.tail.iter().enumerate() {
                p.rot(*k, 0.0, [-0.30, -0.45, -0.40, -0.25][i] * e, [-0.10, -0.12, -0.10, 0.0][i] * e);
            }
            p.p.look = 1.0 - e;
            p.p.calm = 1.0 - e;
        }
        "yawn" => {
            let e = env(t.rem_euclid(d.max(2.0)), d.max(2.0), 0.7, 0.5);
            p.rot(b.head, -0.24 * e, 0.0, 0.05 * e);
            p.squat(-0.06 * e);
            p.hand(1, HAND[0] - 0.38 * e, HAND[1] + 0.55 * e, HAND[2] + 0.26 * e);
            p.hand(0, HAND[0] + 0.62 * e, HAND[1] + 1.15 * e, HAND[2] - 0.45 * e);
            p.lids(0.30 + 0.70 * e, 0.30 + 0.70 * e);
            p.face(0.0, 0.0, 1.0 - e, 1.25 * e);
            p.brows(0.05 * e, -0.25);
            p.ears(-0.6);
            p.p.look = 0.0;
        }
        "sniff" => {
            let s = (t * 17.0).sin();
            p.rot(b.body, 0.10, 0.0, 0.0);
            p.rot(b.head, 0.10 + 0.035 * s, 0.30 * (t * 1.9).sin(), 0.0);
            p.lids(0.30, 0.30);
            p.p.look = 0.2;
        }
        "look_around" => {
            let a = (t * 1.35).sin();
            p.rot(b.head, 0.0, 0.62 * a, 0.05 * a);
            p.rot(b.body, 0.0, 0.18 * a, 0.0);
            for k in 0..2 {
                p.mov(b.eye[k], 0.05 * a, 0.0, 0.0);
            }
            p.p.look = 0.0;
        }
        "stretch" => {
            let e = env(t, d, 0.8, 0.5);
            let s = (t * 2.2).sin() * e;
            p.squat(-0.11 * e);
            p.rot(b.body, -0.08 * e, 0.0, 0.10 * s);
            p.rot(b.head, -0.20 * e, 0.0, 0.10 * s);
            p.hands(HAND[0] + 0.20 * e, HAND[1] + 1.95 * e, HAND[2] - 0.75 * e);
            p.lids(e, e);
            p.face(0.0, 1.0 - e, 0.0, 0.35 * e);
            p.ears(-0.6 * e);
        }
        "clap" => {
            let on = env(t, d, 0.15, 0.2);
            let c = (t * 21.0).sin() * 0.5 + 0.5;
            p.hands(HAND[0] - (0.42 - 0.40 * c) * on, HAND[1] + 0.42 * on, HAND[2] + 0.22 * on);
            p.mov(b.root, 0.0, 0.05 * hop(t * 3.3) * on, 0.0);
            p.rot(b.head, -0.05, 0.0, 0.07 * (t * 10.0).sin() * on);
            p.face(1.0, 0.0, 0.0, 0.6);
            p.blush(0.9);
            p.wag(t * 14.0, 0.14);
        }
        "giggle" => {
            let on = env(t, d, 0.12, 0.3);
            let s = (t * 30.0).sin();
            p.hand(1, HAND[0] - 0.42 * on, HAND[1] + 0.70 * on, HAND[2] + 0.28 * on);
            p.hand(0, HAND[0] - 0.22 * on, HAND[1] + 0.05, HAND[2] + 0.10 * on);
            p.mov(b.chest, 0.0, 0.035 * s * on, 0.0);
            p.rot(b.body, 0.12 * on, 0.0, 0.05 * (t * 5.0).sin() * on);
            p.rot(b.head, 0.10 * on + 0.03 * s * on, 0.0, -0.10 * on);
            p.face(1.0, 0.0, 0.0, 0.35 + 0.12 * s.abs());
            p.blush(1.2);
            p.p.look = 0.0;
        }
        "laugh" => {
            // down he sits, holding his belly, his feet going
            let on = env(t, d, 0.35, 0.4);
            let s = (t * 24.0).sin();
            p.sit(on);
            p.rot(b.body, -0.10 * on, 0.0, 0.11 * (t * 6.0).sin() * on);
            p.mov(b.chest, 0.0, 0.03 * s * on, 0.0);
            for (k, q) in [(0, 0.0), (1, PI)] {
                p.mov(b.foot[k], 0.0, 0.10 * (t * 15.0 + q).sin().max(0.0) * on, 0.0);
            }
            p.hands(HAND[0] - 0.25 * on, HAND[1] + 0.02 + 0.03 * s * on, HAND[2] + 0.08);
            p.rot(b.head, -0.20 * on, 0.0, 0.05 * s * on);
            p.face(1.0, 0.0, 0.0, 0.85);
            p.blush(1.2);
            p.p.look = 0.0;
        }
        "cry" => {
            let s = (t * 9.0).sin();
            p.sit(1.0);
            p.hand(0, 0.42 + 0.03 * s, 0.02, 1.16);
            p.hand(1, 0.42 - 0.03 * s, 0.02, 1.16);
            p.mov(b.chest, 0.0, 0.03 * s, 0.0);
            p.rot(b.head, 0.16, 0.0, 0.05 * (t * 3.0).sin());
            p.face(1.0, 0.0, 0.0, 0.55 + 0.1 * s);
            for k in 0..2 {
                p.p.j[b.arc[k]].size[1] = -0.8;
            }
            p.brows(0.04, -0.5);
            p.ears(-1.5);
            p.p.look = 0.0;
        }
        "angry" => {
            let on = env(t, d, 0.12, 0.25);
            let step = (t * 2.6).fract();
            let k = (t * 2.6) as usize % 2;
            p.mov(b.foot[k], 0.0, 0.26 * (PI * step).sin() * on, 0.0);
            p.squat(0.05 * (1.0 - step) * on);
            p.rot(b.body, 0.08 * on, 0.0, if k == 0 { 0.06 } else { -0.06 } * on);
            p.hands(HAND[0] + 0.24 * on, HAND[1] - 0.22 * on, HAND[2] - 0.30 * on);
            p.face(0.0, 0.0, 1.25, 0.0);
            p.lids(0.22 * on, 0.22 * on);
            p.brows(-0.12 * on, 0.55 * on);
            p.blush(0.55 + 0.7 * on);
            p.ears(-1.2 * on);
            p.wag(t * 11.0, 0.10);
        }
        "shrug" => {
            let on = env(t, d, 0.22, 0.3);
            p.hands(HAND[0] + 0.62 * on, HAND[1] + 0.42 * on, HAND[2] - 0.15 * on);
            p.rot(b.hand[0], -0.7 * on, 0.0, 0.5 * on);
            p.rot(b.hand[1], -0.7 * on, 0.0, -0.5 * on);
            p.mov(b.chest, 0.0, 0.07 * on, 0.0);
            p.rot(b.head, 0.0, 0.0, 0.20 * on);
            p.face(0.0, 0.0, 1.2, 0.0);
            p.brows(0.11 * on, -0.18 * on);
        }
        "nod" => {
            let on = env(t, d, 0.1, 0.2);
            p.rot(b.head, 0.22 * (t * 12.0).sin() * on, 0.0, 0.0);
            p.face(1.0, 1.0, 0.0, 0.0);
            p.ears(0.4 * on);
            p.p.look = 0.2;
        }
        "no" => {
            let on = env(t, d, 0.1, 0.2);
            p.rot(b.head, 0.05 * on, 0.36 * (t * 13.0).sin() * on, 0.0);
            p.lids(0.9 * on, 0.9 * on);
            p.face(0.0, 0.0, 1.1, 0.0);
            p.brows(0.0, 0.15);
            p.p.look = 0.0;
        }
        "bow" => {
            let on = env(t, d, 0.35, 0.45);
            p.rot(b.body, 0.52 * on, 0.0, 0.0);
            p.rot(b.head, 0.16 * on, 0.0, 0.0);
            p.hand(1, HAND[0] - 0.40 * on, HAND[1] + 0.12 * on, HAND[2] + 0.12 * on);
            p.hand(0, HAND[0] + 0.62 * on, HAND[1] + 0.25 * on, HAND[2] - 0.55 * on);
            p.lids(on, on);
            p.face(0.0, 1.0, 0.0, 0.0);
            p.p.look = 1.0 - on;
        }
        "point" => {
            let on = env(t, d, 0.15, 0.25);
            let j = 0.05 * (t * 9.0).sin() * on;
            p.hand(1, HAND[0] + 0.85 * on + j, HAND[1] + 0.62 * on, HAND[2] - 0.05 * on);
            p.hand(0, HAND[0] + 0.12 * on, HAND[1] - 0.10 * on, HAND[2] - 0.25 * on);
            p.rot(b.body, 0.0, 0.16 * on, -0.07 * on);
            p.rot(b.head, 0.0, 0.36 * on, 0.0);
            p.face(0.0, 0.0, 0.0, 0.55);
            p.brows(0.08 * on, 0.0);
            p.ears(0.8 * on);
            p.p.look = 0.1;
        }
        "facepalm" => {
            let on = env(t, d, 0.28, 0.35);
            p.hand(1, HAND[0] - 0.46 * on, HAND[1] + 1.36 * on, HAND[2] + 0.30 * on);
            p.rot(b.head, 0.24 * on, 0.0, -0.05 * on + 0.03 * (t * 7.0).sin() * on);
            p.rot(b.body, 0.08 * on, 0.0, 0.0);
            p.lids(on, on);
            p.face(0.0, 0.0, 1.2, 0.0);
            p.ears(-1.0 * on);
            p.p.look = 0.0;
        }
        "shiver" => {
            let s = (t * 48.0).sin();
            p.mov(b.root, 0.018 * s, 0.0, 0.0);
            p.hand(0, 0.36, -1.12 + 0.02 * s, 1.10);
            p.hand(1, 0.36, -1.20 - 0.02 * s, 1.12);
            p.squat(0.05);
            p.face(1.0, 0.0, 0.0, 0.0);
            p.size(b.line, 1.5, 1.0 + 0.5 * s, 1.0);
            p.brows(0.03, -0.35);
            p.ears(-1.0);
            p.blush(1.0);
        }
        "sneeze" => {
            // ah... ah... tchoo!
            let up = if t < 1.15 { ease(t / 1.1) } else { 0.0 };
            let out = if t < 1.15 { 0.0 } else { (1.0 - (t - 1.15) / 0.6).clamp(0.0, 1.0) };
            p.rot(b.head, -0.32 * up + 0.42 * out, 0.0, 0.0);
            p.rot(b.body, -0.10 * up + 0.28 * out, 0.0, 0.0);
            p.squat(-0.05 * up + 0.10 * out);
            p.hands(HAND[0] - 0.30 * out, HAND[1] + 0.20 * up + 0.52 * out, HAND[2] + 0.22 * out);
            p.lids((0.55 * up + out).min(1.0), (0.55 * up + out).min(1.0));
            p.face(0.0, 0.0, 1.0 - (up + out).min(1.0), 0.50 * up + 0.30 * out);
            p.brows(0.10 * up, -0.30);
            p.ears(0.8 * up - 1.8 * out);
            p.p.look = 0.0;
        }
        "spin" => {
            let e = ease(t / d);
            let up = (PI * t / d).sin();
            p.rot(b.root, 0.0, TAU * e * if d > 1.6 { 3.0 } else { 1.0 }, 0.0);
            p.mov(b.root, 0.0, 0.14 * up, 0.0);
            p.hands(HAND[0] + 0.55 * up, HAND[1] + 0.30 * up, HAND[2] - 0.55 * up);
            p.size(b.hem, 1.0 + 0.10 * up, 1.0, 1.0 + 0.10 * up);
            p.face(1.0, 0.0, 0.0, 0.5);
            p.p.look = 0.0;
        }
        "tail_chase" => {
            let on = env(t, d, 0.25, 0.35);
            p.rot(b.root, 0.0, -t * 8.5 * ease(t / 0.4), 0.0);
            p.rot(b.body, 0.18 * on, 0.0, 0.14 * on);
            p.rot(b.head, 0.10, 0.45 * on, 0.0);
            p.hand(1, HAND[0] + 0.45 * on, HAND[1] - 0.05, HAND[2] - 0.45 * on);
            for k in 0..2 {
                p.mov(b.foot[k], 0.0, 0.12 * (t * 22.0 + k as f32 * PI).sin().max(0.0) * on, 0.0);
            }
            p.face(0.0, 0.0, 0.0, 0.6);
            p.p.look = 0.0;
        }
        "flip" | "cartwheel" | "roll" => {
            // over he goes, about his own middle
            let e = ease((t - 0.14) / (d - 0.30));
            let up = (PI * ((t - 0.10) / (d - 0.24)).clamp(0.0, 1.0)).sin();
            let (way, mid, high) = match n.name {
                "flip" => (-1.0, 1.75, 0.95),
                "roll" => (1.0, 1.45, 0.98),
                _ => (1.0, 1.75, 0.42),
            };
            let a = TAU * e * way;
            p.rot(b.root, 0.0, 0.0, -a);
            p.mov(b.root, -mid * a.sin() + 0.5 * way * (t / d - 0.5) * up, mid * (1.0 - a.cos()) + high * up, 0.0);
            if n.name != "cartwheel" {
                p.sit(0.8 * up);
                p.squat(if n.name == "roll" { 0.12 * up } else { 0.0 });
            }
            p.squat(0.14 * (1.0 - (t / 0.14).min(1.0)) * (t / 0.05).min(1.0));
            if n.name == "cartwheel" {
                p.hands(HAND[0] + 0.55 * up, HAND[1] + 1.35 * up, HAND[2] - 0.75 * up);
                for (k, s) in [(0, -1.0), (1, 1.0)] {
                    p.mov(b.foot[k], s * 0.25 * up, 0.0, 0.0);
                }
            } else {
                p.hands(HAND[0] - 0.10 * up, HAND[1] - 0.15 * up, HAND[2] + 0.10 * up);
            }
            p.face(1.0, 0.0, 0.0, 0.55);
            p.p.look = 0.0;
        }
        "peekaboo" | "count" => {
            // hands before his eyes (counting: they stay there)
            let shut = if n.name == "count" { ease(t / 0.3) } else { env(t, d * 0.62, 0.25, 0.14) };
            let boo = if n.name == "count" { 0.0 } else { ease((t - d * 0.60) / 0.10) * ease((d - t) / 0.2) };
            p.hands(HAND[0] - 0.24 * shut + 0.55 * boo, HAND[1] + 1.34 * shut + 1.25 * boo, HAND[2] + 0.24 * shut - 0.2 * boo);
            p.rot(b.head, 0.10 * shut - 0.10 * boo, 0.0, 0.05 * (t * 3.2).sin() * shut);
            p.lids(shut, shut);
            p.face(boo, (1.0 - shut - boo).max(0.0), 0.0, if n.name == "count" { 0.12 + 0.30 * (t * TAU * 0.5).sin().abs() } else { 0.75 * boo });
            p.squat(0.06 * shut - 0.06 * boo);
            p.wag(t * 5.0, 0.10);
            p.p.look = 0.0;
        }
        "salute" => {
            let on = env(t, d, 0.16, 0.2);
            p.hand(1, HAND[0] + 0.44 * on, HAND[1] + 2.02 * on, HAND[2] - 0.30 * on);
            p.rot(b.hand[1], 0.0, 0.0, 0.9 * on);
            p.hand(0, HAND[0] + 0.08, HAND[1] - 0.28 * on, HAND[2] - 0.40 * on);
            p.squat(-0.05 * on);
            p.face(0.0, 0.0, 1.0, 0.0);
            p.brows(0.0, 0.25 * on);
            p.p.look = 0.4;
        }
        "cheer" => {
            let on = env(t, d, 0.12, 0.2);
            let h = hop(t * 2.0);
            p.mov(b.root, 0.0, 0.22 * h * on, 0.0);
            p.hand(1, HAND[0] + 0.50 * on, HAND[1] + (1.45 + 0.55 * h) * on, HAND[2] - 0.45 * on);
            p.hand(0, HAND[0] + 0.05, HAND[1] + 0.35 * on, HAND[2]);
            p.rot(b.body, 0.0, -0.12 * on, 0.06 * on);
            p.face(1.0, 0.0, 0.0, 0.85);
            p.blush(0.9);
            p.wag(t * 13.0, 0.16);
        }
        "kiss" => {
            let near = env(t, 1.0, 0.25, 0.22);
            let away = ease((t - 0.85) / 0.2) * ease((d - t) / 0.3);
            p.hand(1, HAND[0] - 0.44 * near + 0.55 * away, HAND[1] + 0.82 * near + 0.75 * away, HAND[2] + 0.30 * near + 0.05 * away);
            p.rot(b.head, 0.06 * near - 0.06 * away, 0.0, 0.14 * away);
            p.lids(near, near);
            p.p.lids[1] = near.max(away);
            p.face(0.0, away, 0.0, 0.22 * near);
            p.blush(1.2);
            p.wag(t * 8.0, 0.14);
        }
        "wink" => {
            let on = env(t, d, 0.12, 0.2);
            p.lids(0.0, on);
            p.rot(b.head, 0.0, -0.08 * on, 0.17 * on);
            p.hand(1, HAND[0] + 0.18 * on, HAND[1] + 0.85 * on, HAND[2]);
            p.face(0.0, 1.0, 0.0, 0.0);
            p.brows(0.05 * on, 0.0);
            p.blush(0.9);
        }
        "jacks" => {
            let h = (t * TAU * 1.15).sin() * 0.5 + 0.5;
            p.mov(b.root, 0.0, 0.16 * hop(t * 2.3), 0.0);
            p.hands(HAND[0] + 0.55 * (PI * h).sin() + 0.05, HAND[1] + 1.95 * h - 0.15, HAND[2] - 0.70 * h);
            for (k, s) in [(0, -1.0), (1, 1.0)] {
                p.mov(b.foot[k], s * 0.26 * h, 0.0, 0.0);
            }
            p.face(1.0, 0.0, 0.0, 0.35 + 0.2 * h);
            p.blush(1.0);
        }
        "float" => {
            // legs crossed, a hand's breadth above the floor
            let on = env(t, d.max(2.0) + 1.0, 0.8, 0.5);
            p.mov(b.root, 0.0, (0.42 + 0.07 * (t * 1.7).sin()) * on, 0.0);
            for (k, s) in [(0, -1.0), (1, 1.0)] {
                p.mov(b.foot[k], -s * 0.10 * on, 0.16 * on, 0.36 * on);
                p.rot(b.foot[k], -0.5 * on, -s * 0.9 * on, 0.0);
            }
            p.hands(HAND[0] + 0.20 * on, HAND[1] - 0.18 * on, HAND[2]);
            p.lids(on, on);
            p.face(0.0, 1.0, 0.0, 0.0);
            p.rot(b.head, 0.04, 0.0, 0.03 * (t * 1.1).sin());
            p.wag(t * 1.8, 0.09);
            p.p.look = 1.0 - on;
        }
        "karate" => {
            let q = t * 2.2;
            let (k, hit) = (q as usize % 2, ease((q.fract() - 0.35) / 0.12) * ease((1.0 - q.fract()) / 0.25));
            let on = env(t, d, 0.15, 0.2);
            p.hands(HAND[0] - 0.05, HAND[1] + 0.22 * on, HAND[2] + 0.05);
            p.hand(k, HAND[0] - 0.22 * hit * on, HAND[1] + (0.22 + 0.42 * hit) * on, HAND[2] + 0.62 * hit * on);
            p.rot(b.body, 0.06 * hit, if k == 0 { 0.40 } else { -0.40 } * hit * on, 0.0);
            p.rot(b.head, 0.0, if k == 0 { -0.30 } else { 0.30 } * hit * on, 0.0);
            for (k, s) in [(0, -1.0), (1, 1.0)] {
                p.mov(b.foot[k], s * 0.12 * on, 0.0, -s * 0.12 * on);
            }
            p.squat(0.06 * on);
            p.face(0.0, 0.0, 1.0 - hit, 0.65 * hit);
            p.brows(-0.06 * on, 0.42 * on);
            p.p.look = 0.0;
        }
        "robot" => {
            // from pose to pose, with a small jolt
            let q = t * 2.4;
            let (i, f) = (q as usize, ease(q.fract() / 0.22));
            let pose = |i: usize| [(0.9, 0.2, 0.0f32), (0.2, 0.9, 0.35), (0.9, 0.9, -0.35), (0.1, 0.1, 0.0)][i % 4];
            let (a, z) = (pose(i), pose(i + 1));
            let l = |x: f32, y: f32| x + (y - x) * f;
            let on = env(t, d, 0.2, 0.2);
            p.hand(0, HAND[0] + 0.42 * on, HAND[1] + 1.1 * l(a.0, z.0) * on, HAND[2] - 0.25 * on);
            p.hand(1, HAND[0] + 0.42 * on, HAND[1] + 1.1 * l(a.1, z.1) * on, HAND[2] - 0.25 * on);
            p.rot(b.head, 0.0, l(a.2, z.2) * on, 0.0);
            p.rot(b.body, 0.0, -0.5 * l(a.2, z.2) * on, 0.0);
            p.squat(0.03 * (1.0 - f) * on);
            p.face(0.0, 0.0, 1.0, 0.0);
            (p.p.look, p.p.calm) = (0.0, 0.0);
        }
        "twist" => {
            let on = env(t, d, 0.2, 0.25);
            let s = (t * 9.4).sin() * on;
            p.squat(0.06 * (1.0 + (t * 2.4).sin()) * on);
            p.rot(b.body, 0.0, 0.42 * s, 0.0);
            p.rot(b.chest, 0.0, -0.72 * s, 0.0);
            p.rot(b.head, 0.0, 0.30 * s, 0.08 * (t * 4.7).sin() * on);
            p.hand(0, 0.72, -1.05 + 0.25 * s, 0.85 + 0.25 * s);
            p.hand(1, 0.72, -1.05 - 0.25 * s, 0.85 - 0.25 * s);
            for k in 0..2 {
                p.rot(b.foot[k], 0.0, 0.5 * s, 0.0);
            }
            p.face(1.0, 0.0, 0.0, 0.5);
            p.wag(t * 9.4, 0.14);
        }
        "headbang" => {
            let on = env(t, d, 0.2, 0.3);
            let h = (t * 12.5).sin();
            p.rot(b.head, (0.20 + 0.36 * h) * on, 0.0, 0.08 * (t * 3.0).sin() * on);
            p.rot(b.body, 0.10 * (1.0 + h) * on, 0.0, 0.0);
            p.hand(1, HAND[0] + 0.30 * on, HAND[1] + (1.30 + 0.15 * h) * on, HAND[2] - 0.2 * on);
            p.hand(0, HAND[0] - 0.2, HAND[1] + 0.12 * h * on, HAND[2] + 0.1);
            p.lids(on, on);
            p.face(0.0, 0.0, 0.0, 0.5);
            with.push("+shades");
            p.p.look = 0.0;
        }
        "hero" => {
            let on = env(t, d, 0.25, 0.3);
            p.squat(-0.05 * on);
            p.hands(HAND[0] + 0.22 * on, HAND[1] - 0.12 * on, HAND[2] - 0.42 * on);
            p.rot(b.head, -0.12 * on, 0.30 * on, 0.0);
            p.rot(b.hem, 0.06 * (t * 7.0).sin() * on, 0.0, 0.05 * (t * 5.0).sin() * on);
            for (k, s) in [(0, -1.0), (1, 1.0)] {
                p.mov(b.foot[k], s * 0.12 * on, 0.0, 0.0);
            }
            p.face(0.0, 1.0, 0.0, 0.0);
            p.brows(-0.03, 0.30 * on);
            with.push("+cape");
            p.p.look = 0.0;
        }
        "seek" => {
            // a glass before his eye, this way, that way, and low
            let a = (t * 1.5).sin();
            p.hand(1, 0.66 + 0.10 * a, -0.72, 1.12);
            p.hand(0, 0.80, -1.45, 0.62);
            p.rot(b.body, 0.12 + 0.08 * (t * 0.9).sin(), 0.30 * a, -0.06 * a);
            p.rot(b.head, 0.04, 0.40 * a, 0.05);
            p.lids(0.0, 0.35);
            p.face(0.0, 0.0, 1.0, 0.0);
            p.brows(0.05, 0.0);
            p.ears(0.8);
            with.push("+lens");
            p.p.look = 0.0;
        }
        "hug" => {
            let on = env(t, d, 0.3, 0.35);
            let s = (t * 3.2).sin();
            p.hands(HAND[0] - 0.36 * on, HAND[1] + 0.18 * on, HAND[2] + 0.16 * on);
            p.rot(b.body, 0.05, 0.0, 0.10 * s * on);
            p.rot(b.head, 0.12 * on, 0.0, 0.12 * s * on);
            p.face(1.0, 1.0, 0.0, 0.0);
            p.blush(1.3);
            p.wag(t * 7.0, 0.16);
            with.push("+heart");
        }
        "type" => {
            p.sit(1.0);
            p.hand(0, 0.36, -1.48 + 0.05 * (t * 23.0).sin(), 1.16);
            p.hand(1, 0.36, -1.48 + 0.05 * (t * 19.0 + 1.0).sin(), 1.16);
            p.rot(b.head, 0.18, 0.10 * (t * 0.8).sin(), 0.0);
            p.lids(0.18, 0.18);
            p.face(0.0, 0.0, 1.0, 0.0);
            p.brows(-0.02, 0.12);
            with.extend(["+laptop", "+glasses"]);
            p.p.look = 0.0;
        }
        "gamepad" => {
            let tense = (t * 0.9).sin().max(0.0);
            p.sit(1.0);
            p.hand(0, 0.33, -1.20 + 0.02 * (t * 17.0).sin(), 1.16);
            p.hand(1, 0.33, -1.20 + 0.02 * (t * 21.0).sin(), 1.16);
            p.rot(b.body, 0.10, 0.0, 0.14 * (t * 1.9).sin() * tense);
            p.rot(b.head, 0.10, 0.0, 0.14 * (t * 1.9).sin() * tense);
            p.face(0.0, 1.0 - tense, tense, 0.0);
            p.brows(-0.05 * tense, 0.3 * tense);
            p.wag(t * 6.0, 0.10);
            with.push("+pad");
            p.p.look = 0.0;
        }
        "balloon" => {
            let on = env(t, d.max(2.0) + 1.0, 0.3, 0.5);
            let up = (t * 1.6).sin() * 0.5 + 0.5;
            p.hand(1, HAND[0] - 0.05, HAND[1] + (0.42 + 0.16 * up) * on, HAND[2]);
            p.mov(b.root, 0.0, 0.10 * up * on, 0.0);
            p.rot(b.head, -0.20 * on, 0.16 * on, 0.06 * (t * 1.2).sin());
            p.face(1.0, 0.0, 0.0, 0.35);
            p.wag(t * 5.0, 0.10);
            with.push("+balloon");
            p.p.look = 0.0;
        }
        "doze" => {
            // his head sinks, and up it jerks
            let c = (t / 3.2).fract();
            let down = if c < 0.82 { ease(c / 0.82) } else { (1.0 - (c - 0.82) / 0.06).max(0.0) };
            p.sit(1.0);
            p.hands(0.46, -1.50, 1.04);
            p.rot(b.head, 0.38 * down, 0.0, 0.14 * down);
            p.lids(0.35 + 0.65 * down, 0.35 + 0.65 * down);
            p.face(0.0, 0.0, 1.0 - down, 0.15 * down);
            p.brows(0.04 * (1.0 - down), -0.2);
            p.ears(-0.8 * down);
            p.p.look = 0.0;
        }
        "drum" => {
            let (l, r) = ((t * 13.0).sin().max(0.0), (t * 13.0 + PI).sin().max(0.0));
            p.sit(0.8);
            p.hand(0, 0.30, -1.22 - 0.10 * l, 1.22 - 0.16 * l);
            p.hand(1, 0.30, -1.22 - 0.10 * r, 1.22 - 0.16 * r);
            p.rot(b.head, -0.06, 0.0, 0.10 * (t * 6.5).sin());
            p.face(1.0, 1.0, 0.0, 0.0);
            p.wag(t * 6.5, 0.12);
        }
        "tada" | "trophy" => {
            let on = env(t, d, 0.18, 0.3);
            if n.name == "tada" {
                p.hands(HAND[0] + 0.60 * on, HAND[1] + 0.95 * on, HAND[2] - 0.10 * on);
                p.rot(b.hand[0], 0.0, 0.0, 0.5 * on);
                p.rot(b.hand[1], 0.0, 0.0, -0.5 * on);
            } else {
                p.hands(HAND[0] - 0.24 * on, HAND[1] + (0.10 + 0.10 * hop(t * 1.6)) * on, HAND[2] + 0.16 * on);
                p.mov(b.root, 0.0, 0.12 * hop(t * 1.6) * on, 0.0);
                with.push("+trophy");
            }
            p.rot(b.body, -0.06 * on, 0.0, 0.0);
            p.face(1.0, 0.0, 0.0, 0.75);
            p.blush(1.0);
            p.ears(0.6 * on);
            p.wag(t * 10.0, 0.16);
        }
        "shush" => {
            let on = env(t, d, 0.25, 0.3);
            p.hand(1, HAND[0] - 0.52 * on, HAND[1] + 0.84 * on, HAND[2] + 0.30 * on);
            p.rot(b.body, 0.10 * on, 0.0, 0.0);
            p.rot(b.head, 0.04, 0.22 * (t * 2.4).sin() * on, 0.06 * on);
            p.lids(0.30 * on, 0.30 * on);
            p.face(0.0, 0.0, 0.6, 0.0);
            p.brows(0.06, 0.0);
            p.ears(0.9 * on);
            p.p.look = 0.1;
        }
        "wiggle" => {
            let on = env(t, d, 0.15, 0.2);
            let s = (t * 13.0).sin() * on;
            p.rot(b.body, 0.10 * on, 0.18 * s, 0.13 * s);
            p.rot(b.head, 0.0, -0.10 * s, -0.12 * s);
            p.hands(HAND[0] + 0.30 * on, HAND[1] - 0.05, HAND[2] - 0.30 * on);
            p.face(1.0, 1.0, 0.0, 0.0);
            p.wag(t * 13.0, 0.28);
        }
        _ => {}
    }
    if let Some(e) = n.edge {
        p.hands(0.95, e + 0.14, 1.25);
        p.p.look = p.p.look.max(0.8);
    }
    (p.p, with)
}

/// The lids, and how free it is, on the way from one move to the next (the joints: `Rest`).
fn mix(a: &Pose, b: &Pose, t: f32) -> Pose {
    let l = |x: f32, y: f32| x + (y - x) * t;
    Pose {
        j: b.j.clone(),
        lids: [l(a.lids[0], b.lids[0]), l(a.lids[1], b.lids[1])],
        calm: l(a.calm, b.calm),
        look: l(a.look, b.look),
    }
}

impl Actor {
    pub fn new() -> Actor {
        let fig = Figure::load();
        let (rig, b) = (Rig::of(&fig), B);
        let rest = Draft::new(&b, BONES).p;
        let none = vec![Turn::NONE; fig.bones.len()];
        Actor {
            fig,
            rig,
            body: none.clone(),
            left: none,
            fade: 1.0,
            film: None,
            lived: false,
            shape: [OPEN; 2],
            wink: 1.0,
            shut: 0.0,
            b,
            from: rest.clone(),
            base: rest.clone(),
            was_base: rest.clone(),
            rest: vec![Rest::default(); rest.j.len()],
            snap: 20.0,
            now: rest,
            name: String::new(),
            blend: 1.0,
            weight: Spring::default(),
            weight_to: 0.0,
            weight_at: 1.0,
            fidget: (Fidget::None, 0.0, 1.0),
            fidget_at: 4.0,
            fidget_on: 0.0,
            says: 0.0,
            seen: (99.0, 99.0),
            shy: Spring::default(),
            perk: Spring::default(),
            scare_at: 0.0,
            notice: ((0.0, 0.0), 0.0),
            groove: Spring::default(),
            groove_way: 1.0,
            lean: Spring::default(),
            drag: Default::default(),
            stretch: Spring::default(),
            own: [0.0; 4],
            own_was: [0.0; 4],
            speech: Spring::default(),
            yaw: Spring::default(),
            look: Default::default(),
            glance: (0.0, 0.0),
            glance_at: 0.0,
            blink: -1.0,
            blink_at: 1.5,
            twitch_at: 3.0,
            clock: 0.0,
            stride: 0.0,
            was: (0.0, 0.0),
            push: (0.0, 0.0),
            ears: Default::default(),
            locks: Default::default(),
            nod: Default::default(),
            hem: Default::default(),
            tail: Default::default(),
            squash: Spring::default(),
            bob: Spring::default(),
            mouth: crate::mouth::Mouth::new(),
            rng: 0x2545_F491,
            with: vec![],
            outfit: Outfit::default(),
            drawn: None,
            head: (0.0, 0.0),
        }
    }

    /// New clothes, new colours.
    pub fn wear(&mut self, o: Outfit) {
        if o.paint() != self.outfit.paint() {
            self.fig.paint(&o.paint());
            self.drawn = None;
        }
        self.outfit = o;
    }

    fn rand(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng >> 8) as f32 / (1u32 << 24) as f32
    }

    pub fn update(&mut self, dt: f32, n: &Now) {
        self.clock += dt;
        let t = self.clock;
        let b = self.b;
        // a new move: from how it stands now, and how it was moving, into it
        let mut fresh = false;
        if self.name != n.name {
            // (the pointer crossed over: still the same move)
            if !(self.name.starts_with("watch") && n.name.starts_with("watch")) {
                self.from = self.base.clone();
                self.blend = 0.0;
                fresh = true;
                // a breath before the big ones: down first, then off
                if matches!(n.name, "happy" | "cheer" | "jacks" | "dance" | "tada" | "trophy" | "clap" | "wave" | "spin" | "karate" | "twist" | "hero" | "salute") {
                    self.squash.v += 2.0;
                }
            }
            self.name = n.name.to_string();
        }
        let secs = match n.name {
            "surprised" | "crouch" | "land" | "land_hard" | "bump" | "trip" | "air" | "leap" | "fall_scared" | "tumble" | "hurt" => 0.10,
            "sleep" | "sit" | "idle" => 0.40,
            _ => 0.24,
        };
        self.blend = (self.blend + dt / secs).min(1.0);
        let pace = if n.wall { n.speed.1.abs() } else { n.speed.0.abs() };
        self.stride += dt * match n.name {
            "run" => (pace / 1.9).clamp(1.4, 3.6),
            "walk" if !n.wall => (pace / STEP).clamp(0.3, 2.6),
            "walk" => (pace / 1.15).clamp(0.7, 3.0),
            _ => 0.0,
        };
        let (goal, with) = act(&b, BONES, n, self.stride);
        // (one thing on his head, one on his nose)
        let worn = |list: &[outfit::Item], p: &str| list.iter().any(|i| i.part == p);
        let (nose, top) = (with.iter().any(|p| worn(outfit::FACE, p)), with.iter().any(|p| worn(outfit::HEAD, p)));
        self.with = self.outfit.parts(n.dressed).into_iter().filter(|p| !(nose && worn(outfit::FACE, p) || top && worn(outfit::HEAD, p))).chain(with).collect();
        let mut base = mix(&self.from, &goal, ease(self.blend));
        self.carry(dt, &goal, fresh.then_some(secs), n);
        for (j, r) in base.j.iter_mut().zip(&self.rest) {
            let mut v = nine(j);
            for (a, b) in v.iter_mut().zip(r.off) {
                *a += b;
            }
            // (never inside out, but > < are drawn upside down on purpose)
            for k in 6..9 {
                if j.size[k - 6] >= 0.0 {
                    v[k] = v[k].max(0.0);
                }
            }
            *j = joint(v);
        }
        self.was_base = std::mem::replace(&mut self.base, base);
        self.now = self.base.clone();
        self.live(dt, n);

        // where it looks: at your pointer when it moves near, else about
        if t > self.glance_at {
            self.glance = if self.rand() < 0.45 { (0.0, 0.0) } else { (self.rand() * 1.5 - 0.75, self.rand() * 0.5 - 0.2) };
            self.glance_at = t + 1.1 + self.rand() * 2.8;
        }
        let far = n.pointer.0.hypot(n.pointer.1);
        let watching = n.name.starts_with("watch") || n.edge.is_some();
        let to = if t < self.notice.1 { ((self.notice.0 .0 / 6.0).clamp(-1.0, 1.0), (self.notice.0 .1 / 6.0).clamp(-1.0, 1.0)) } else if watching || (n.rested < 2.5 && far < 14.0) { ((n.pointer.0 / 6.0).clamp(-1.0, 1.0), (n.pointer.1 / 6.0).clamp(-1.0, 1.0)) } else { self.glance };
        let lx = self.look[0].step(to.0, 60.0, 13.0, dt);
        let ly = self.look[1].step(to.1, 60.0, 13.0, dt);

        // turning round goes through the front, a little too far, and back
        let yaw = self.yaw.step(if n.side && !n.wall { n.facing * 0.86 } else if n.wall { n.facing * 1.15 } else { 0.0 }, 90.0, 14.0, dt);

        // what the body does pushes what hangs on it
        let lp = 1.0 - (-dt / 0.05f32).exp();
        let hurry = |a: f32| (a / dt.max(0.004)).clamp(-90.0, 90.0);
        let f = (hurry(n.speed.0 - self.was.0), hurry(n.speed.1 - self.was.1));
        self.was = n.speed;
        // (its own hops and turns as much as where it goes)
        let own = [0, 1, 2, 3].map(|i| hurry(self.own[i] - self.own_was[i]) * 0.55);
        self.push.0 += (f.0 + own[0] - self.push.0) * lp;
        self.push.1 += (f.1 + own[1] - self.push.1) * lp;
        if n.landed {
            self.squash.v += 2.6;
        }
        if n.beat && !n.side {
            self.bob.v += 0.9;
        }
        let q = self.squash.step(0.0, 260.0, 15.0, dt).clamp(-0.25, 0.28);
        let bob = self.bob.step(0.0, 170.0, 15.0, dt);

        let b = self.b;
        let (calm, look) = (self.now.calm, self.now.look);
        let j = &mut self.now.j;
        let br = (t * 1.9 - 0.35 * (t * 1.9).sin()).sin();
        for (i, k) in [1.0 + 0.5 * q, 1.0 - q, 1.0 + 0.5 * q].iter().enumerate() {
            j[b.root].size[i] *= k;
        }
        j[b.root].rot[1] += yaw;
        j[b.root].loc[1] += bob.max(-0.02);
        j[b.chest].loc[1] += 0.012 * br;
        j[b.chest].size = [1.0 + 0.012 * br, 1.0, 1.0 + 0.018 * br];
        // (only the chest breathes, not the head on it)
        j[b.head].size = [1.0 / (1.0 + 0.012 * br), 1.0, 1.0 / (1.0 + 0.018 * br)];
        j[b.body].rot[2] += drift(t * 1.1, 1.0) * 0.022 * calm - n.speed.0.clamp(-6.0, 6.0) * 0.012;
        j[b.body].rot[1] += lx * 0.10 * look;
        let h = &mut j[b.head];
        h.rot[0] += -ly * 0.26 * look + drift(t * 1.3, 5.0) * 0.03 * calm - 0.010 * br;
        h.rot[1] += lx * 0.52 * look + drift(t, 6.0) * 0.04 * calm;
        // (never so far round that you lose the face)
        h.rot[1] = h.rot[1].clamp(-0.95 - yaw.min(0.0), 0.95 - yaw.max(0.0));
        h.rot[2] += drift(t * 1.5, 4.0) * 0.045 * calm - lx * 0.05 * look;
        for k in 0..2 {
            // the eyes go first and further
            j[b.eye[k]].loc[0] += (lx * 0.055 + self.look[0].v * 0.004).clamp(-0.075, 0.075) * look;
            j[b.eye[k]].loc[1] += ly * 0.045 * look;
            j[b.hand[k]].loc[1] += 0.022 * (t * 1.9 - 0.7 + k as f32 * 0.4).sin() * calm;
            j[b.brow[k]].loc[1] += ly.max(0.0) * 0.03 * look;
        }

        // talking (the mouth itself: mouth.rs)
        self.mouth.step(dt, n.talking.is_some(), n.talking.unwrap_or(crate::mouth::Say::Smile));
        j[b.head].rot[0] -= 0.04 * self.mouth.open();

        // ears, hair, hem and tail: each a spring, pushed by how the body speeds up and turns
        if t > self.twitch_at {
            let (k, v) = ((self.rand() < 0.5) as usize, 3.0 + 3.0 * self.rand());
            self.ears[k].v += if self.rand() < 0.5 { v } else { -v };
            self.tail[0][0].v += (self.rand() - 0.5) * 3.5;
            self.twitch_at = t + 2.2 + self.rand() * 5.0;
        }
        let j = &mut self.now.j;
        let turn = self.yaw.v + self.look[0].v * 0.5 + self.own[2];
        let (px, py) = (self.push.0, self.push.1);
        // seen from the side, going on is forward for the body
        let (across, along) = (px * yaw.cos() + turn * 3.0, px * yaw.sin());
        let vy = (n.speed.1 + self.own[1] * 0.8).clamp(-14.0, 14.0);
        let across = across - self.own[3] * 3.5;
        let step = if n.side && !n.wall { (self.stride * TAU * 2.0).sin() } else { 0.0 };
        for (k, s) in [(0, -1.0), (1, 1.0)] {
            let e = self.ears[k].step((across * 0.008 - s * (py * 0.006 + vy * 0.022 + step * 0.05)).clamp(-0.7, 0.7), 130.0, 9.0, dt);
            j[b.ear[k]].rot[2] += e;
            let l = self.locks[k].step((across * 0.010 + s * vy * -0.02 + step * 0.03).clamp(-0.6, 0.6), 70.0, 7.0, dt);
            j[b.lock[k]].rot[2] += l;
            j[b.lock[k]].rot[0] += (along * 0.006 + vy * 0.03).clamp(-0.4, 0.5) + step * 0.05;
        }
        let nx = self.nod[0].step((across * 0.006).clamp(-0.3, 0.3), 90.0, 8.0, dt);
        let ny = self.nod[1].step((py * 0.004 + vy * 0.012 + step * 0.03).clamp(-0.25, 0.25), 90.0, 8.0, dt);
        j[b.fringe].rot[2] += nx;
        j[b.fringe].rot[0] += ny;
        let hx = self.hem[0].step((across * 0.007 + step * 0.04).clamp(-0.35, 0.35), 80.0, 7.5, dt);
        let hz = self.hem[1].step((along * 0.006 + n.speed.0 * yaw.sin() * 0.03).clamp(-0.3, 0.3), 80.0, 7.5, dt);
        j[b.hem].rot[2] -= hx;
        j[b.hem].rot[0] += hz;
        let wide = 1.0 - vy.min(0.0) * 0.022;
        j[b.hem].size = [wide, 1.0, wide];
        let mut a = (-across * 0.007 + drift(t * 1.7, 7.0) * 0.16 * calm).clamp(-0.6, 0.6);
        let mut c = (vy * -0.035 - py * 0.004 + step * 0.07).clamp(-0.6, 0.6);
        for i in 0..4 {
            let k = 52.0 - 8.0 * i as f32;
            let x = self.tail[i][0].step(a, k, 5.6, dt);
            let y = self.tail[i][1].step(c, k, 5.6, dt);
            let w = 0.30 + 0.13 * i as f32;
            let r = &mut j[b.tail[i]].rot;
            r[1] += (x * w * 1.3).clamp(-0.5, 0.5);
            r[2] += ((x * 0.5 + y) * w).clamp(-0.5, 0.5);
            (a, c) = (x, y);
        }

        // blinking
        if t > self.blink_at && self.blink < 0.0 {
            self.blink = 0.0;
            let r = self.rand();
            self.blink_at = t + if r < 0.16 { 0.32 } else { 2.0 + 3.6 * self.rand() };
        }
        if self.blink >= 0.0 {
            self.blink += dt;
            let p = self.blink;
            let shut = if p < 0.06 { p / 0.06 } else { 1.0 - (p - 0.09).max(0.0) / 0.11 };
            if p > 0.20 {
                self.blink = -1.0;
            }
            self.shut = shut.clamp(0.0, 1.0);
        } else {
            self.shut = 0.0;
        }
        self.dress(dt, n);
    }

    /// What his screen shows for this move, on the left and on the right.
    fn screen(&self, n: &Now) -> [u8; 2] {
        let j = &self.base.j;
        let shut = |k: usize| self.base.lids[k] > 0.72;
        // > <: written as a smile upside down
        let ouch = j[self.b.arc[0]].size[1] < -0.2;
        let glad = j[self.b.arc[0]].size[1] > 0.5;
        let one = match n.name {
            "love" | "hug" | "kiss" => HEART,
            "dizzy" | "tail_chase" => SPIRAL,
            "tada" | "trophy" | "hero" | "balloon" | "cheer" => STAR,
            "bop" | "bop_cool" | "listen" | "guitar" | "guitar_cool" | "drum" | "robot" | "twist" => BARS,
            "fall_scared" | "tumble" => DOT,
            "karate" => ANGRY,
            "sneeze" | "shiver" | "laugh" => SQUINT,
            "wink" => return if shut(1) { [OPEN, ARC] } else { [OPEN; 2] },
            "sleep" | "lie_down" | "wake" if shut(0) => SLEEP,
            _ if ouch => SQUINT,
            _ if shut(0) => LINE,
            _ if glad => ARC,
            _ => OPEN,
        };
        [one; 2]
    }

    /// All of it on his real body: filmed moves as they were filmed, the others worked out.
    fn dress(&mut self, dt: f32, n: &Now) {
        let b = self.b;
        let t = self.clock;
        let film = film_of(n.name).filter(|_| !(n.wall || n.edge.is_some() || n.live.is_some())).and_then(|f| self.fig.clip(f)).map(|c| (c, n.facing < 0.0 && matches!(n.name, "walk" | "mantle")));
        if film != self.film || self.lived != n.live.is_some() {
            self.lived = n.live.is_some();
            self.left.clone_from(&self.body);
            self.fade = 0.0;
            self.film = film;
            if n.name == "mantle" {
                // (his place jumps to where he will stand: the film knows how far from it he starts)
                if let Some((c, m)) = film {
                    let mut at = self.body.clone();
                    self.fig.film(c, 0.0, false, m, &mut at);
                    self.left[self.rig.root()] = at[self.rig.root()];
                }
            }
        }
        self.fade = (self.fade + dt / 0.26).min(1.0);
        self.with.retain(|p| !p.starts_with("+e."));
        let mut out = std::mem::take(&mut self.body);
        if let Some(l) = n.live {
            l.pose(&self.rig, &mut out);
            let own = match n.name {
                "love" => HEART,
                "angry" => ANGRY,
                "headbang" => SQUINT,
                _ if l.mien() > 0 => l.mien(),
                _ if self.mouth.done() => ARC,
                _ => OPEN,
            };
            self.shape = [[own, DOT, SQUINT, SPIRAL, LINE][l.face() as usize]; 2];
            if self.shape[0] == HEART {
                let beat = 1.0 + 0.16 * (-(t * 1.5).fract() * 5.0).exp();
                self.rig.eyes([(0.0, 0.0); 2], [(beat, beat); 2], 0.0, &mut out);
            }
            self.wink = 1.0;
        } else if let Some((c, turned)) = film {
            let round = n.name == "walk";
            self.shape = self.fig.film(c, if round { self.stride } else { n.t }, round, turned, &mut out);
            if round {
                let r = self.rig.root();
                out[r] = Turn::of(&Joint { rot: [0.0, self.now.j[b.root].rot[1] / 0.86 * 1.03, 0.0], ..Default::default() }, [0.0, FEET, 0.0]);
                // (a wink every now and then, also on the way)
                if self.shut > 0.5 {
                    self.shape = [LINE; 2];
                }
            }
            self.wink = 1.0;
            if self.shape[0] == BARS {
                self.rig.bars(t, 1.0, &mut out);
            }
        } else {
            let j = &self.now.j;
            let turned = |v: usize| Joint { rot: j[v].rot, ..Default::default() };
            // (a hood's strings only hang: less than hair would swing)
            let cord = |v: usize| Joint { rot: [(-j[v].rot[0] * 0.8).clamp(-0.5, 0.1), 0.0, (j[v].rot[2] * 0.8).clamp(-0.4, 0.4)], ..Default::default() };
            let ear = |v: usize| Joint { rot: j[v].rot.map(|r| r.clamp(-0.55, 0.55)), ..Default::default() };
            let want = Want {
                root: j[b.root],
                body: j[b.body],
                chest: j[b.chest],
                head: j[b.head],
                ear: b.ear.map(ear),
                cord: b.lock.map(cord),
                hand: b.hand.map(|h| Joint { loc: j[h].loc, ..turned(h) }),
                foot: b.foot.map(|f| Joint { loc: j[f].loc, ..turned(f) }),
                sit: j[b.sit].loc[1],
                busy: self.with.iter().any(|p| matches!(*p, "+guitar" | "+book" | "+laptop" | "+pad" | "+heart" | "+trophy" | "+cup" | "+bamboo" | "+lens")) || n.edge.is_some(),
            };
            self.rig.pose(&want, &mut out);
            // his screen: a new shape comes with a wink
            let shape = self.screen(n);
            if shape != self.shape && self.wink >= 1.0 {
                self.wink = 0.0;
            }
            if self.wink < 1.0 {
                let was = self.wink;
                self.wink += dt / 0.24;
                if was < 0.3 && self.wink >= 0.3 {
                    self.shape = shape;
                }
            }
            let w = self.wink.min(1.0);
            let wink = if w < 0.3 { 1.0 - w / 0.3 } else { let u = (w - 0.3) / 0.7; ease(u * 1.6) * (1.0 + 0.22 * (PI * u).sin()) };
            // (he has a mouth only while he talks: else his eyes say it)
            let say = j[b.mouth].size[1].clamp(0.0, 1.25).max(0.3 * self.mouth.open());
            let (mut loc, mut size) = ([(0.0, 0.0); 2], [(1.0, 1.0); 2]);
            for k in 0..2 {
                let e = &j[b.eye[k]];
                let up = j[b.brow[k]].loc[1];
                loc[k] = (e.loc[0] * 1.7, e.loc[1] * 1.6 + up * 0.35);
                let lid = if self.shape[k] == OPEN { self.now.lids[k].max(self.shut) } else { self.shut };
                let big = 1.0 + 0.16 * say + 0.5 * up.clamp(-0.1, 0.14);
                let tall = big * (1.0 - lid) * wink;
                size[k] = (big.sqrt() * (1.0 + 0.16 * lid), tall.max(0.09));
            }
            let turn = match self.shape[0] {
                SPIRAL => -t * 6.0,
                STAR => 0.16 * (t * 3.0).sin(),
                _ => 0.0,
            };
            let beat = if self.shape[0] == HEART { 0.16 * (-(t * 1.5).fract() * 5.0).exp() } else { 0.0 };
            let size = size.map(|s| (s.0 * (1.0 + beat), s.1 * (1.0 + beat)));
            self.rig.eyes(loc, size, turn, &mut out);
            if self.shape[0] == BARS {
                self.rig.bars(t, 1.0, &mut out);
            }
            if n.name == "cry" {
                self.rig.tears(n.t, &mut out);
                self.with.extend(["+e.tear.R", "+e.tear.L"]);
            }
        }
        if self.fade < 1.0 {
            let k = ease(self.fade);
            self.rig.between(&self.left, &mut out, k);
        }
        self.body = out;
        self.with.extend([SHAPE[self.shape[0] as usize][0], SHAPE[self.shape[1] as usize][1]]);
        if self.mouth.there() {
            self.fig.say(self.mouth.lit(), self.rig.head());
            self.with.push("+e.mouth");
            if self.mouth.tongue() {
                self.with.push("+e.tongue");
            }
        }
    }

    /// Going fast enough that every picture counts?
    pub fn quick(&self) -> bool {
        self.blend < 1.0 && !matches!(self.name.as_str(), "idle" | "sit" | "sleep") || self.own[0].hypot(self.own[1]) > 1.2 || self.own[2].abs() > 2.5
    }

    /// What is left of the last move, a moment later. `fresh`: a new move has just begun, and how
    /// quickly it wants to be there.
    fn carry(&mut self, dt: f32, goal: &Pose, fresh: Option<f32>, n: &Now) {
        let b = self.b;
        if let Some(secs) = fresh {
            self.snap = 4.6 / secs;
            // how fast the new move itself starts
            let soon = act(&b, BONES, &Now { t: n.t + 0.016, ..*n }, self.stride).0;
            let h = dt.max(0.004);
            for (i, r) in self.rest.iter_mut().enumerate() {
                let (is, was, to, next) = (nine(&self.base.j[i]), nine(&self.was_base.j[i]), nine(&goal.j[i]), nine(&soon.j[i]));
                for k in 0..9 {
                    let turn = |a: f32| if k < 3 { wrap(a) } else { a };
                    let most = if k < 3 { 9.0 } else { 6.0 };
                    r.off[k] = turn(is[k] - to[k]);
                    r.vel[k] = (turn(is[k] - was[k]) / h - (next[k] - to[k]) / 0.016).clamp(-most, most);
                }
            }
        }
        for (i, r) in self.rest.iter_mut().enumerate() {
            // the hips lead, the head follows, the hands come last and swing a little past
            let (pace, soft) = if i == b.root || i == b.body || b.foot.contains(&i) {
                (1.15, 0.92)
            } else if i == b.chest {
                (1.0, 0.82)
            } else if i == b.head {
                (0.86, 0.70)
            } else if b.hand.contains(&i) {
                (0.80, 0.62)
            } else if b.tail.contains(&i) || b.ear.contains(&i) {
                (0.60, 0.55)
            } else {
                (1.3, 1.0)
            };
            let w = self.snap * pace;
            let steps = (dt * w / 0.25).ceil().max(1.0);
            let h = dt / steps;
            for k in 0..9 {
                if r.off[k].abs() + r.vel[k].abs() < 1e-4 {
                    (r.off[k], r.vel[k]) = (0.0, 0.0);
                    continue;
                }
                // (sizes don't bounce: a mouth or an eye would flicker)
                let c = if k < 6 { soft } else { 1.0 };
                for _ in 0..steps as usize {
                    r.vel[k] += (-w * w * r.off[k] - 2.0 * c * w * r.vel[k]) * h;
                    r.off[k] += r.vel[k] * h;
                }
            }
        }
    }

    /// What it does without being told: how it stands, what startles or draws it, the music in its hips.
    fn live(&mut self, dt: f32, n: &Now) {
        let (t, b) = (self.clock, self.b);
        // how its own body moves, on top of where it goes: hops, sways, turns, tilts
        let of = |p: &Pose| {
            let (r, y) = (&p.j[b.root], &p.j[b.body]);
            [r.loc[0] + y.loc[0], r.loc[1] + y.loc[1], r.rot[1] + y.rot[1], y.rot[2] + p.j[b.chest].rot[2] + p.j[b.head].rot[2] * 0.5]
        };
        let (is, was) = (of(&self.base), of(&self.was_base));
        self.own_was = self.own;
        let k = 1.0 - (-dt / 0.03f32).exp();
        for i in 0..4 {
            let d = if i >= 2 { wrap(is[i] - was[i]) } else { is[i] - was[i] };
            let most = [6.0, 6.0, 9.0, 6.0][i];
            self.own[i] += ((d / dt.max(0.004)).clamp(-most, most) - self.own[i]) * k;
        }

        let standing = matches!(n.name, "idle" | "watch_l" | "watch_r" | "blink") && n.edge.is_none() && !n.wall;
        let free = self.now.calm.min(1.0) * if standing { 1.0 } else { 0.0 };

        // the weight on one leg, then the other
        if t > self.weight_at {
            let r = self.rand();
            self.weight_to = if r < 0.25 { 0.0 } else { (0.6 + 0.4 * self.rand()) * if self.weight_to > 0.0 || r < 0.4 { -1.0 } else { 1.0 } };
            self.weight_at = t + 2.4 + self.rand() * 4.5;
        }
        let w = self.weight.step(self.weight_to * free, 26.0, 7.0, dt);

        // the small things
        if t > self.fidget_at {
            self.fidget_at = t + 5.0 + self.rand() * 9.0 * (1.4 - n.mood.clamp(-1.0, 1.0) * 0.6);
            if standing && n.talking.is_none() {
                let all: &[Fidget] = if n.mood < -0.3 { &[Fidget::Sigh, Fidget::Clasp, Fidget::Rock] } else { &[Fidget::Toes, Fidget::Rock, Fidget::Clasp, Fidget::Tidy, Fidget::Tap, Fidget::Sigh] };
                let f = all[((self.rand() * all.len() as f32) as usize).min(all.len() - 1)];
                self.fidget = (f, t, match f {
                    Fidget::Toes => 1.1,
                    Fidget::Sigh => 2.2,
                    Fidget::Tidy => 2.4,
                    _ => 3.4,
                });
            }
        }

        // the pointer: rushing at it, or coming gently near
        let far = n.pointer.0.hypot(n.pointer.1);
        let d = (n.pointer.0 - self.seen.0, n.pointer.1 - self.seen.1);
        let rush = (d.0.hypot(d.1) / dt.max(0.004)).min(200.0);
        let nearer = far < self.seen.0.hypot(self.seen.1);
        self.seen = n.pointer;
        let awake = self.now.look > 0.3 && !matches!(n.name, "held" | "air" | "leap" | "tumble" | "fall_scared");
        if awake && nearer && far < 3.4 && rush > 38.0 && n.rested < 0.5 && t > self.scare_at {
            // off, away from it
            self.shy.v += if n.pointer.0 >= 0.0 { -5.5 } else { 5.5 };
            self.perk.v += 9.0;
            self.squash.v -= 1.3;
            self.scare_at = t + 6.0;
        }
        let friend = awake && far < 3.2 && rush < 14.0 && n.rested < 4.0;
        let shy = self.shy.step(0.0, 60.0, 9.0, dt).clamp(-0.5, 0.5);
        if let Some(at) = n.notice {
            self.notice = (at, t + 1.5);
            self.perk.v += 5.0;
        }
        let perk = self.perk.step(if friend { 0.55 } else if t < self.notice.1 { 0.35 } else { 0.0 }, 70.0, 10.0, dt).clamp(-0.3, 1.0) * self.now.look.min(1.0);

        // the music goes through all of it, a side to each beat
        if n.beat {
            self.groove_way = -self.groove_way;
        }
        let dancing = n.beat || self.groove.v.abs() > 0.2;
        let g = self.groove.step(if dancing && standing { self.groove_way } else { 0.0 }, 48.0, 8.5, dt);

        // off it goes: it leans in; it stops: it tips on, and back
        let ahead = if n.side && !n.wall { n.speed.0 * n.facing } else { 0.0 };
        let lean = self.lean.step((ahead * 0.035).clamp(-0.15, 0.26), 85.0, 8.0, dt);

        // hands and feet trail behind when it is swung about or falls
        let loose = matches!(n.name, "held" | "air" | "leap" | "tumble" | "fall_scared") as u8 as f32;
        let dx = self.drag[0].step((-n.speed.0 * 0.045 * loose).clamp(-0.55, 0.55), 75.0, 6.5, dt);
        let dy = self.drag[1].step((-n.speed.1 * 0.035 * loose).clamp(-0.45, 0.45), 75.0, 6.5, dt);

        // long when it goes up or down fast, short when it comes to a stop
        let long = self.stretch.step((self.own[1].abs() * 0.028).min(0.10), 180.0, 14.0, dt).clamp(-0.08, 0.12);

        // speaking with the hands
        let word = if n.talking.is_some() { (t * 3.1).sin() * (t * 1.27 + 1.0).sin() + 0.35 * (t * 5.3).sin() } else { 0.0 };
        let s = self.speech.step(word, 60.0, 11.0, dt);
        let to = if n.talking.is_none() { 0.0 } else if standing { 1.0 } else { 0.35 };
        self.says += (to - self.says) * (1.0 - (-dt * 7.0f32).exp());
        let says = self.says;

        let low = (-n.mood).clamp(0.0, 1.0) * free;
        let j = &mut self.now.j;
        let mut hand = [[0.0f32; 3]; 2]; // outwards, up, forward

        let r = &mut j[b.root];
        r.size = [r.size[0] * (1.0 - long * 0.5), r.size[1] * (1.0 + long), r.size[2] * (1.0 - long * 0.5)];
        // hips over the leg that stands, shoulders and head against it
        let y = &mut j[b.body];
        y.loc[0] += 0.085 * w + 0.075 * g + shy * 0.5;
        y.loc[1] -= 0.012 * w.abs() + 0.05 * low;
        y.rot[2] += 0.050 * w + 0.055 * g - shy * 0.30;
        y.rot[1] += 0.10 * w;
        y.rot[0] += lean + 0.05 * low;
        j[b.chest].rot[2] -= 0.075 * w + 0.03 * g;
        j[b.chest].loc[1] += 0.035 * perk;
        let h = &mut j[b.head];
        h.rot[2] += 0.045 * w - 0.10 * g - shy * 0.10;
        h.rot[0] += -lean * 0.7 + 0.13 * low - 0.05 * perk + 0.05 * s * says;
        h.rot[1] += 0.06 * s * says;
        h.loc[2] += 0.04 * perk;
        // the free foot: heel up, turned out
        for (k, q) in [(0, -1.0f32), (1, 1.0)] {
            let up = (-q * w).max(0.0);
            j[b.foot[k]].rot[0] += 0.16 * up;
            j[b.foot[k]].rot[1] += q * 0.20 * up;
            j[b.foot[k]].loc[1] += 0.035 * up + 0.05 * (-q * g).max(0.0);
            j[b.foot[k]].loc[0] += dx * 0.5;
            j[b.foot[k]].loc[1] += dy * 0.4;
            j[b.ear[k]].rot[2] += q * 0.3 * (0.8 * perk - 0.6 * low);
            j[b.brow[k]].loc[1] += 0.07 * perk + 0.03 * s.max(0.0) * says;
            let e = 1.0 + 0.10 * perk.max(0.0);
            j[b.eye[k]].size[0] *= e;
            j[b.eye[k]].size[1] *= e;
            hand[k][1] += -0.06 * q * w - 0.10 * q * g;
            hand[k][0] += 0.05 * (q * w).max(0.0);
            // one hand, then the other
            let m = (s * q).max(0.0) * says;
            hand[k][0] += 0.22 * m + 0.05 * says;
            hand[k][1] += 0.42 * m + 0.10 * says;
            hand[k][2] += 0.10 * m;
        }
        for k in b.blush {
            j[k].size[0] *= 1.0 + 0.35 * perk.max(0.0);
            j[k].size[1] *= 1.0 + 0.35 * perk.max(0.0);
        }

        let (f, from, secs) = self.fidget;
        let p = t - from;
        self.fidget_on = (self.fidget_on + if standing && n.talking.is_none() { dt / 0.2 } else { -dt / 0.2 }).clamp(0.0, 1.0);
        if p > secs || self.fidget_on <= 0.0 {
            self.fidget.0 = Fidget::None;
        } else if f != Fidget::None {
            let on = ease(self.fidget_on);
            let e = env(p, secs, 0.35, 0.40) * on;
            match f {
                Fidget::Toes => {
                    j[b.root].loc[1] += 0.07 * e;
                    for k in 0..2 {
                        j[b.foot[k]].rot[0] += 0.30 * e;
                        hand[k][0] += 0.10 * e;
                        hand[k][2] -= 0.12 * e;
                    }
                    j[b.head].rot[0] -= 0.08 * e;
                }
                Fidget::Rock => {
                    let s = (p * 3.4).sin() * e;
                    j[b.body].rot[0] += 0.07 * s;
                    j[b.head].rot[0] -= 0.05 * s;
                    j[b.head].rot[2] += 0.07 * e;
                    for k in 0..2 {
                        hand[k][0] += 0.02 * e;
                        hand[k][1] -= 0.10 * e;
                        hand[k][2] -= 0.75 * e;
                        j[b.foot[k]].rot[0] += 0.14 * s;
                    }
                }
                Fidget::Clasp => {
                    for h in &mut hand {
                        h[0] -= 0.34 * e;
                        h[1] += (0.08 + 0.02 * (p * 5.0).sin()) * e;
                        h[2] += 0.12 * e;
                    }
                    j[b.head].rot[2] -= 0.08 * e;
                }
                Fidget::Tidy => {
                    let s = (p * 9.0).sin() * e;
                    j[b.head].rot[0] += 0.24 * e;
                    j[b.body].rot[0] += 0.05 * e;
                    for (k, h) in hand.iter_mut().enumerate() {
                        h[0] += -0.10 * e;
                        h[1] += (0.05 + if k == 0 { 0.07 } else { -0.07 } * s) * e;
                        h[2] += 0.06 * e;
                    }
                }
                Fidget::Tap => {
                    j[b.foot[1]].rot[0] -= 0.30 * (p * 9.0).sin().max(0.0) * e;
                    j[b.head].rot[2] += 0.05 * (p * 4.5).sin() * e;
                }
                Fidget::Sigh => {
                    let up = env(p, 1.2, 0.7, 0.45) * on;
                    let down = env(p - 0.9, 1.3, 0.35, 0.7) * on;
                    j[b.chest].loc[1] += 0.055 * up - 0.03 * down;
                    j[b.head].rot[0] += -0.09 * up + 0.12 * down;
                    for h in &mut hand {
                        h[1] += 0.10 * up - 0.06 * down;
                        h[0] += 0.05 * up;
                    }
                }
                Fidget::None => {}
            }
        }
        for (k, q) in [(0, -1.0), (1, 1.0)] {
            let l = &mut j[b.hand[k]].loc;
            *l = [l[0] + q * hand[k][0] + dx, l[1] + hand[k][1] + dy, l[2] + hand[k][2]];
        }
    }

    /// Has it moved enough since the last picture to be seen? `px`: screen pixels to a body unit.
    pub fn moved(&self, px: f32) -> bool {
        self.far(px) > 0.6
    }

    /// How many screen pixels the part of it that moved most has moved since the last picture.
    pub fn far(&self, px: f32) -> f32 {
        let Some((was, with)) = &self.drawn else { return f32::MAX };
        if *with != self.with {
            return f32::MAX;
        }
        self.body.iter().zip(was).enumerate().map(|(i, (a, b))| {
            // (turning the whole body moves the ears far; how far a bone's own places move)
            let (arm, at) = (self.rig.arm_of(i), self.fig.bones[i].pivot);
            let (p, q) = (a.at(at), b.at(at));
            let place = (0..3).map(|k| (p[k] - q[k]).abs()).fold(0.0, f32::max);
            let turn = (0..3).flat_map(|r| (0..3).map(move |c| (r, c))).map(|(r, c)| (a.m[r][c] - b.m[r][c]).abs()).fold(0.0, f32::max);
            place.max(turn * arm) * px
        }).fold(if self.mouth.there() { self.mouth.moved() * px * 1.6 } else { 0.0 }, f32::max)
    }

    /// Where his paws are, from where he stands, in his own units: what he holds is there.
    pub fn paws(&self) -> [[f32; 2]; 2] {
        self.rig.arm.map(|[_, fa, hand]| {
            let (e, w) = (self.rig.at[fa], self.rig.at[hand]);
            self.fig.seen(&self.body, fa, [0, 1, 2].map(|i| w[i] + (w[i] - e[i]) * 0.35))
        })
    }

    #[cfg(test)]
    pub fn rig(&self) -> &Rig {
        &self.rig
    }

    /// Drawn as he moves by balance (live.rs).
    pub fn balanced(&mut self, l: &crate::live::Live, canvas: &mut Canvas, at: (f32, f32), tall: f32) {
        let mut body = std::mem::take(&mut self.body);
        l.pose(&self.rig, &mut body);
        self.body = body;
        let own = if l.mien() > 0 { l.mien() } else { OPEN };
        let shape = SHAPE[[own, DOT, SQUINT, SPIRAL, LINE][l.face() as usize] as usize];
        self.with.clear();
        self.with.extend(shape);
        self.draw(canvas, at, tall, false, 0.0);
    }

    /// `at`: where its feet are on the canvas, or (held) the top of its head. `tall`: feet to hood.
    pub fn draw(&mut self, canvas: &mut Canvas, at: (f32, f32), tall: f32, held: bool, roll: f32) {
        let s = Shot {
            turns: &self.body,
            with: &self.with,
            pivot: (0.0, if held { TOP } else { FEET }),
            at,
            px: tall / (TOP - FEET),
            roll,
        };
        self.fig.draw(&s, canvas);
        self.drawn = Some((self.body.clone(), self.with.clone()));
        self.mouth.drawn();
        self.head = self.fig.spot(self.rig.head(), [0.0, TOP, 0.0], &s);
    }
}
