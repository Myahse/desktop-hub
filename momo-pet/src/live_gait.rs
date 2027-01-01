//! How he goes, by how he feels, and what he does with himself when he stands about.
//! (Measured on a sheet of fifteen walks: a proud one throws its arms out to the height of its shoulders; a
//! happy one holds its paws up at its chest, lifts its knees and drops on every step; an easy one has them
//! behind its back; a tired one falls together with each step and straightens up again, in a second and a
//! half; a sneaky one is on its toes, slow and far, its arms out before it.)

use super::act::{on, Act, Goal, Lean};
use super::*;

/// How he feels on his way.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum Mood {
    #[default]
    Plain,
    Happy,
    Proud,
    Easy,
    Tired,
    Sneaky,
}

/// What that makes of his walk; all but the last are 1 (or 0) when he just goes.
#[derive(Clone, Copy)]
pub(super) struct Gait {
    /// how fast, how long a step takes, how much he bounces, how high his knees go
    pub speed: f32,
    pub beat: f32,
    pub bounce: f32,
    pub knee: f32,
    /// how far his arms swing, and how far out
    pub swing: f32,
    pub out: f32,
    /// bent ahead (or back), his head down (or up)
    pub bow: f32,
    pub nod: f32,
    /// hips and head from side to side
    pub sway: f32,
    /// falls together on every step
    pub sink: f32,
    /// on his toes, and how low he keeps
    pub tip: f32,
    pub low: f32,
}

const PLAIN: Gait = Gait { speed: 1.0, beat: 1.0, bounce: 1.0, knee: 1.0, swing: 1.0, out: 0.0, bow: 0.0, nod: 0.0, sway: 1.0, sink: 0.0, tip: 0.0, low: 0.0 };

impl Default for Gait {
    fn default() -> Gait {
        PLAIN
    }
}

impl Mood {
    fn gait(self) -> Gait {
        match self {
            Mood::Plain => PLAIN,
            Mood::Happy => Gait { speed: 0.88, beat: 0.96, bounce: 1.75, knee: 1.75, bow: -0.07, nod: -0.12, sway: 1.5, ..PLAIN },
            Mood::Proud => Gait { speed: 0.86, beat: 1.16, bounce: 1.25, knee: 1.25, swing: 1.45, out: 0.34, bow: -0.15, nod: -0.13, sway: 1.35, ..PLAIN },
            Mood::Easy => Gait { speed: 0.64, beat: 1.24, bounce: 0.75, knee: 0.75, swing: 0.5, bow: -0.09, nod: -0.02, sway: 1.5, ..PLAIN },
            Mood::Tired => Gait { speed: 0.42, beat: 1.60, bounce: 0.8, knee: 0.45, swing: 0.45, bow: 0.20, nod: 0.18, sway: 1.5, sink: 1.0, ..PLAIN },
            Mood::Sneaky => Gait { speed: 0.46, beat: 1.60, bounce: 1.1, knee: 2.3, swing: 0.3, bow: 0.34, nod: -0.22, sway: 1.0, tip: 1.0, low: 0.17, ..PLAIN },
        }
    }
}

/// Something he does while nothing is going on.
#[derive(Clone, Copy, Default)]
pub(super) struct Habit {
    pub kind: u8,
    t: f32,
    /// how long this one takes, and when the next may come
    secs: f32,
    next: f32,
    side: f32,
    dice: f32,
}

const HABITS: u8 = 8;
/// yawning (only when he is tired)
const YAWN: u8 = 8;

impl Live {
    /// How he feels, for his next steps.
    pub fn feeling(&mut self, m: Mood) {
        self.mood = m;
    }

    /// Nothing is going on: he may do with himself what he likes.
    pub fn idles(&mut self, free: bool) {
        self.free = free;
    }

    /// Nobody changes his walk from one step to the next.
    pub(super) fn gaits(&mut self, dt: f32) {
        let (to, k) = (self.mood.gait(), 1.0 - (-dt / 0.28).exp());
        let g = &mut self.gait;
        for (a, b) in [(&mut g.speed, to.speed), (&mut g.beat, to.beat), (&mut g.bounce, to.bounce), (&mut g.knee, to.knee), (&mut g.swing, to.swing), (&mut g.out, to.out),
            (&mut g.bow, to.bow), (&mut g.nod, to.nod), (&mut g.sway, to.sway), (&mut g.sink, to.sink), (&mut g.tip, to.tip), (&mut g.low, to.low)] {
            *a += (b - *a) * k;
        }
    }

    /// Where his paws are on the way, when they don't just swing.
    pub(super) fn paws_on_the_way(&self) -> ([Goal; 2], Lean) {
        let w = &self.walk;
        let mut to: [Goal; 2] = [None; 2];
        let mut lean = Lean::default();
        if !w.on || w.much < 0.45 || w.halt.is_some() {
            return (to, lean);
        }
        let (fw, lf) = ways(self.yaw.x);
        let from = |f: f32, l: f32, up: f32| [fw[0] * f + lf[0] * l, up + self.y, fw[1] * f + lf[1] * l];
        for (k, s) in [(0, -1.0), (1, 1.0)] {
            to[k] = match self.mood {
                // (they bob along, a little after the rest of him)
                Mood::Happy => Some((from(0.66 + 0.10 * s * w.swing, s * 0.34, 1.68 + 0.11 * self.give.x), 4.2)),
                Mood::Easy => Some((from(-0.56, s * 0.13, 1.06 + 0.03 * self.give.x), 3.0)),
                Mood::Sneaky => Some((from(0.92 - 0.26 * s * w.swing, s * 0.62, 1.66 + 0.26 * s * w.swing), 3.0)),
                _ => None,
            };
        }
        if self.mood == Mood::Happy {
            lean.head[1] = 0.10 * w.load;
        }
        (to, lean)
    }

    /// He stands about: what he does with himself.
    pub(super) fn habits(&mut self, dt: f32) -> ([Goal; 2], Lean) {
        let mut to: [Goal; 2] = [None; 2];
        let mut lean = Lean::default();
        let mut h = self.habit;
        if !self.free || self.on != On::Both || self.walk.on || self.want[0].abs() > 0.1 || self.save > 0.0 || self.scare.x > 0.4 {
            self.habit = Habit { kind: 0, t: 0.0, next: self.clock + 1.0 + 1.4 * h.dice, ..h };
            return (to, lean);
        }
        if h.kind == 0 {
            if self.clock < h.next {
                return (to, lean);
            }
            let (a, b, c, d) = (self.rand(), self.rand(), self.rand(), self.rand());
            // (never the same one twice running)
            let mut kind = 1 + ((a * (HABITS - 1) as f32) as u8).min(HABITS - 2);
            if kind == h.secs as u8 {
                kind = 1 + kind % (HABITS - 1);
            }
            if self.mood == Mood::Tired && b < 0.5 {
                kind = YAWN;
            }
            h = Habit { kind, t: 0.0, secs: [0.0, 4.4, 2.3, 2.7, 2.6, 3.2, 3.4, 2.2, 2.8][kind as usize] * (0.9 + 0.3 * c), side: if b < 0.5 { -1.0 } else { 1.0 }, dice: d, ..h };
        }
        h.t += dt;
        let (t, s, z) = (h.t, h.side, h.secs);
        let r = usize::from(s > 0.0);
        let much = on(t, 0.0, 0.35) * (1.0 - on(t, z - 0.4, z));
        let busy = t < z - 0.35;
        let (fw, lf) = ways(self.yaw.x);
        let y = self.y;
        let from = |f: f32, l: f32, up: f32| [fw[0] * f + lf[0] * l, up + y, fw[1] * f + lf[1] * l];
        match h.kind {
            // paws behind his back he rocks from side to side, and looks about
            1 => {
                let q = (2.0 * PI * t / 1.9).sin();
                to = [Some((from(-0.54, -0.14, 1.06), 2.8)), Some((from(-0.56, 0.14, 1.12), 2.8))];
                lean.hips = [-0.03, 0.10 * q, 0.0];
                lean.chest = [-0.05, 0.08 * q, 0.12 * (2.0 * PI * t / 1.9 - 0.6).sin()];
                lean.head = [-0.05, 0.10 * (2.0 * PI * t / 1.9 - 1.0).sin(), 0.0];
            }
            // something itches behind his ear
            2 => {
                let w = (t * 26.0).sin() * on(t, 0.35, 0.5) * (1.0 - on(t, z - 0.6, z - 0.45));
                to[r] = Some((from(0.22 + 0.04 * w, s * (1.10 + 0.05 * w), 2.44 + 0.07 * w), 5.0));
                lean.head = [0.07, -s * 0.24 + 0.02 * w, 0.0];
                lean.chest = [0.03, -s * 0.10, 0.0];
                lean.low = 0.03;
            }
            // his paw: front, and back
            3 => {
                let q = on(t, 0.9, 1.2) * (1.0 - on(t, 1.8, 2.1));
                to[r] = Some((from(0.94, s * (0.32 - 0.14 * q), 1.66 + 0.12 * q), 3.4));
                lean.head = [0.24, s * (0.16 - 0.30 * q), -s * 0.12];
                lean.chest = [0.07, s * 0.03, 0.0];
            }
            // pulls the strings of his hood straight
            4 => {
                let q = (2.0 * PI * t / 0.62).sin() * on(t, 0.4, 0.6);
                to = [Some((from(0.72, -0.20, 1.52 + 0.10 * q), 5.0)), Some((from(0.72, 0.20, 1.52 - 0.10 * q), 5.0))];
                lean.head = [0.20, 0.03 * q, 0.0];
                lean.chest = [0.03, 0.04 * q, 0.0];
            }
            // stretches: small first, then as long as he gets, and lets go of it all
            5 => {
                let (up, off) = (on(t, 0.25, 0.95), on(t, 1.9, 2.15));
                let q = up * (1.0 - off);
                let w = 0.03 * (t * 17.0).sin() * on(t, 1.1, 1.3) * (1.0 - off);
                if off < 0.5 {
                    for (k, e) in [(0, -1.0), (1, 1.0)] {
                        to[k] = Some((from(0.30, e * (0.72 + 0.45 * up + w), 1.30 + 1.20 * up + w), 3.2));
                    }
                }
                lean.low = 0.12 * on(t, 0.0, 0.2) * (1.0 - up) + 0.10 * off * (1.0 - on(t, 2.2, 2.9));
                lean.chest = [-0.24 * q + 0.14 * off, s * 0.10 * q, 0.0];
                lean.hips = [-0.06 * q, -s * 0.07 * q, 0.0];
                lean.head = [-0.18 * q + 0.14 * off, s * 0.10 * q, 0.0];
            }
            // a paw at his chin: he thinks, looks up for it, and has it
            6 => {
                let q = (on(t, 0.5, 1.2) - on(t, 1.5, 2.4)) * 2.0 - 1.0 + 2.0 * on(t, 2.7, 3.3);
                let tap = 0.04 * (t * 15.0).sin().max(0.0) * on(t, 0.8, 0.9);
                to[r] = Some((from(0.98, s * 0.20, 1.86 + tap), 4.0));
                to[1 - r] = Some((from(0.62, s * 0.10, 1.22), 3.2));
                lean.head = [-0.16, s * 0.15 * q, -0.34 * s * q];
                lean.chest = [-0.06, 0.05 * s * q, -0.10 * s * q];
                lean.hips = [0.0, -0.08 * s * q, 0.0];
            }
            // dusts himself off, one side and the other
            7 => {
                let (a, b) = ((2.0 * PI * t / 0.36).sin(), on(t, z * 0.48, z * 0.56));
                let e = if b < 0.5 { s } else { -s };
                to[usize::from(e > 0.0)] = Some((from(0.56 + 0.07 * a, e * 0.44, 1.14 - 0.10 * a), 6.0));
                lean.chest = [0.17, e * 0.12, e * 0.10];
                lean.head = [0.24, e * 0.15, 0.0];
            }
            _ => {
                // he yawns: in, in, and out
                let q = on(t, 0.3, 1.1) * (1.0 - on(t, 1.7, 2.1));
                to[r] = Some((from(1.20, s * 0.10, 2.02), 3.2));
                lean.head = [-0.26 * q + 0.10 * on(t, 1.8, 2.2), s * 0.06, 0.0];
                lean.chest = [-0.16 * q + 0.10 * on(t, 1.8, 2.2), 0.0, 0.0];
                lean.low = 0.06 * on(t, 1.8, 2.3);
            }
        }
        if !busy {
            to = [None; 2];
        }
        self.habit = if t >= z { Habit { kind: 0, t: 0.0, secs: h.kind as f32, next: self.clock + 0.9 + 2.6 * h.dice, ..h } } else { h };
        (to, lean.times(much))
    }

    /// What his eyes make of it (as acting.rs numbers them; 0: nothing).
    pub(super) fn mood_eyes(&self) -> u8 {
        let happy = self.walk.on && self.mood == Mood::Happy && self.walk.much > 0.6 && (self.clock * 0.27).fract() < 0.6;
        let yawns = self.habit.kind == YAWN && (0.5..2.0).contains(&self.habit.t) && self.hands.act == Act::No;
        if happy { 1 } else if yawns { 8 } else { 0 }
    }
}
