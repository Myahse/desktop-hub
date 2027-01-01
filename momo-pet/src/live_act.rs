//! What his hands do, and what he does with all of him while he stands: waving, dancing, holding on.
//! A hand is told a place, and shoulder, elbow and wrist find their way there; let go, it falls back
//! into the swing of the arm. Nothing is recorded: the same wave never comes twice.
//! (Timings measured on videos: a wave starts at the elbow, half a second up; a climber's arms pull
//! one after the other and his body goes up in jerks; a dancer is lowest on the beat.)

use super::*;

/// What he does with his hands (or with all of him) just now.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum Act {
    #[default]
    No,
    Wave,
    Cheer,
    Dance,
    /// strokes what is there
    Pat,
    /// a hand held out to somebody, or holding his
    Give,
    /// both arms around something before him
    Carry,
    /// both hands up for something that comes flying
    Catch,
    Throw,
    /// against a wall with all his weight
    Shove,
    /// on the glass between you and him
    Knock,
    /// both arms around somebody
    Hug,
    /// both hands on something that doesn't want to come
    Haul,
    /// something slides along before him
    Push,
    /// tells you something
    Talk,
    /// listens to you
    Attend,
    /// shy of you, and blows you a kiss (from here on: live_feel.rs)
    Love,
    /// stamps his feet, his hands on his hips
    Angry,
    /// bangs his head to the music
    Bang,
    /// draws or writes: his hand has a pen, and goes where it goes
    Draw,
    /// looks closely at something, through a glass
    Inspect,
    /// looks round an edge
    Peek,
    /// stands on something that floats
    Surf,
}

/// where a hand should be: about him, up from the ground (x, up, towards you), and how firmly
pub(super) type Goal = Option<([f32; 3], f32)>;

#[derive(Clone, Copy, Default)]
pub(super) struct Hand {
    pub at: [Spring; 3],
    /// 0: hangs and swings, 1: is there
    pub much: Spring,
}

/// Something more than balance asks of hips, chest and head (nod, tilt, turn).
#[derive(Clone, Copy, Default)]
pub(super) struct Lean {
    pub hips: [f32; 3],
    pub chest: [f32; 3],
    pub head: [f32; 3],
    /// how far down his hips come
    pub low: f32,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Hands {
    pub hand: [Hand; 2],
    pub lean: Lean,
    pub act: Act,
    pub(super) aim: Option<V2>,
    t: f32,
    did: u8,
    /// dancing: which beat, how many a second, how much of it he is in, and where
    beat: f32,
    pace: f32,
    since: f32,
    much: f32,
    mid: f32,
    round: f32,
    pub talk: Telling,
}

/// How he talks with his hands: one pose for a phrase, held, with a beat of the hand on the big sounds.
/// (Measured on a video: a pose stays for about a second, and the next is there in a quarter of one.)
#[derive(Clone, Copy, Default)]
pub(super) struct Telling {
    /// what he says now
    pub say: Option<crate::mouth::Say>,
    pose: u8,
    /// with which hand
    side: f32,
    since: f32,
    hold: f32,
    hush: f32,
    beat: Spring,
    beaten: f32,
}

/// The wall he is on.
#[derive(Clone, Copy, PartialEq, Default)]
pub struct Wall {
    /// +1: to his right on the screen
    pub side: f32,
    /// how far from his middle
    pub off: f32,
    /// its top edge, above his feet
    pub edge: f32,
    /// how far he has climbed
    pub up: f32,
    /// 0 to 1: over the top
    pub over: f32,
    /// he only hangs there, and kicks
    pub hangs: bool,
}

/// one pull takes him this far up
const PULL: f32 = 0.62;
/// how high his hands get, over his feet
pub const HIGH: f32 = 2.5;
/// hanging by one hand: where that hand is, from between his feet
pub const DANGLE: V2 = [0.98, 2.72];

pub(super) fn on(t: f32, a: f32, b: f32) -> f32 {
    ease((t - a) / (b - a))
}

/// How much faster than on average he goes up just then: pull, and rest.
pub fn heave(up: f32) -> f32 {
    0.35 + 1.3 * (PI * up / PULL).sin().powi(2)
}

impl Live {
    /// Every picture: what he does now (`t` seconds into it), to what, and is there a beat.
    pub fn does(&mut self, act: Act, t: f32, aim: Option<V2>, beat: bool, dt: f32) {
        if act == Act::Talk {
            self.tells(act != self.hands.act, dt);
        }
        let h = &mut self.hands;
        if act != h.act || t < h.t {
            h.did = 0;
        }
        (h.act, h.t, h.aim) = (act, t, aim);
        h.since += dt;
        if beat && matches!(act, Act::Dance | Act::Bang) {
            // (falls in with it, and learns how fast it is)
            if (0.33..0.8).contains(&h.since) {
                h.pace += (1.0 / h.since - h.pace) * 0.3;
            }
            h.since = 0.0;
            h.beat += (h.beat.round() - h.beat) * 0.35;
        }
        if act == Act::Cheer && self.down.is_none() {
            let n = (t / 0.85) as u8 + 1;
            if h.did < n && t < 1.2 {
                h.did = n;
                self.jump = Some(0.16);
            }
        }
    }

    /// What he says now, for the way he talks.
    pub fn says(&mut self, say: Option<crate::mouth::Say>) {
        self.hands.talk.say = say;
    }

    /// The next pose with the next phrase.
    fn tells(&mut self, new: bool, dt: f32) {
        use crate::mouth::Say;
        let (a, b, c) = (self.rand(), self.rand(), self.rand());
        let k = &mut self.hands.talk;
        let say = k.say.unwrap_or(Say::Smile);
        let quiet = say == Say::Smile;
        k.since += dt;
        k.beaten += dt;
        let phrase = !quiet && k.hush > 0.09 && k.since > 0.55;
        k.hush = if quiet { k.hush + dt } else { 0.0 };
        if new || phrase || !quiet && k.since > k.hold {
            // (never the same twice running)
            k.pose = (k.pose + 1 + (a * 4.99) as u8) % 6;
            k.side = if b < 0.62 { 1.0 } else { -1.0 };
            (k.since, k.hold) = (0.0, 1.0 + 0.7 * c);
        }
        if matches!(say, Say::Wide | Say::Round) && k.beaten > 0.42 && k.since > 0.28 {
            k.beaten = 0.0;
            k.beat.v += 11.0;
        }
        k.beat.to(0.0, 2.6, 0.55, dt);
    }

    /// Between his hands, from where he stands (x, up): what he carries is there.
    pub fn holds(&self) -> V2 {
        let (a, b) = (&self.hands.hand[0].at, &self.hands.hand[1].at);
        [(a[0].x + b[0].x) * 0.5, (a[1].x + b[1].x) * 0.5]
    }
    /// The hand he uses on that side, from where he stands: what it holds is there.
    pub fn hand_on(&self, side: f32) -> V2 {
        let h = &self.hands.hand[usize::from(side > 0.0)].at;
        [h[0].x, h[1].x]
    }

    /// What he holds: from his paw to its tip (a pencil) or its middle (a glass), and how much of it is out.
    pub fn tool(&self) -> (V2, f32) {
        (self.feel.tool, self.feel.held * self.feel.much)
    }

    /// The shape of his eyes, as acting.rs numbers them; 0: as they are.
    pub fn mien(&self) -> u8 {
        if self.feel.much > 0.5 { self.feel.mien } else { self.mood_eyes() }
    }

    /// How far what he surfs on is tipped.
    pub fn tip(&self) -> f32 {
        self.feel.tip.x
    }

    /// The top of his head, from where he stands.
    pub fn top(&self) -> V2 {
        let c = &self.chest;
        [0.42 * self.chest[1].x - 1.2 * c[1].x - 1.4 * self.head[1].x + 1.3 * c[0].x * self.yaw.x.sin(), 3.72 + self.y - self.drop.x - 0.5 * c[0].x.abs()]
    }

    /// Where his hands should be now.
    fn goals(&mut self) -> [Goal; 2] {
        let h = self.hands;
        let (fw, lf) = ways(self.yaw.x);
        let from = |f: f32, l: f32, up: f32| [fw[0] * f + lf[0] * l, up + self.y, fw[1] * f + lf[1] * l];
        let t = h.t;
        let near = h.aim.map(|a| [a[0] - self.at[0], a[1]]);
        let mut to: [Goal; 2] = [None; 2];
        let mut lean = Lean::default();
        match h.act {
            Act::No => {}
            Act::Wave => {
                let k = usize::from(near.is_none_or(|a| a[0] > 0.0));
                let s = if k == 0 { -1.0 } else { 1.0 };
                // (a little dip of the hand first; the elbow leads, the hand comes late and goes past)
                if t < 0.13 {
                    to[k] = Some(([s * 0.86, 0.92, 0.45], 4.0));
                } else if t < 2.75 {
                    let far = if t < 1.7 { 0.17 } else { 0.27 };
                    let q = (t - 0.42).max(0.0) * if t < 1.7 { 2.9 } else { 2.3 };
                    let w = (2.0 * PI * q).sin();
                    to[k] = Some(([s * (1.46 + far * w), 2.40 - 0.12 * w * w + 0.10 * on(t, 1.6, 1.9), 0.42], 4.6));
                    let much = on(t, 0.1, 0.5) * (1.0 - on(t, 2.5, 2.9));
                    lean.chest[1] = s * much * (0.10 + 0.05 * w);
                    lean.hips[1] = -s * much * 0.06;
                    lean.head[1] = -s * much * (0.17 - 0.05 * w);
                    lean.chest[0] = -0.05 * much;
                }
            }
            Act::Cheer => {
                let w = (t * 13.0).sin();
                if t < 1.5 {
                    for (k, s) in [(0, -1.0), (1, 1.0)] {
                        to[k] = Some(([s * (1.42 + 0.10 * w), 2.45 + self.y, 0.35], 5.0));
                    }
                    lean.head[0] = -0.12;
                }
            }
            Act::Pat => {
                if let Some(a) = near {
                    let k = usize::from(a[0] > 0.0);
                    let s = if k == 0 { -1.0 } else { 1.0 };
                    let w = (2.0 * PI * 1.35 * (t - 0.45).max(0.0)).sin();
                    let up = 1.0 - on(t, 0.0, 0.4);
                    to[k] = Some(([a[0] + 0.17 * w, a[1] + 0.05 * w.abs() + 0.28 * up, 0.42], 4.2));
                    lean.chest = [0.10, -s * 0.13, s * 0.10];
                    lean.hips[1] = -s * 0.05;
                    lean.head = [0.08, -s * (0.12 + 0.03 * w), 0.0];
                }
            }
            Act::Give => {
                if let Some(a) = near {
                    let k = usize::from(a[0] > 0.0);
                    let s = if k == 0 { -1.0 } else { 1.0 };
                    to[k] = Some(([a[0], a[1], 0.38], 4.4));
                    // (bends down for it, the lower the more)
                    let low = ((1.9 - a[1]) * 0.45).clamp(0.0, 0.85);
                    lean.chest = [0.12 + 0.6 * low * self.yaw.x.sin().abs(), -s * (0.10 + 0.5 * low), s * 0.10];
                    lean.hips[1] = -s * 0.10;
                    lean.head = [0.10, -s * 0.10, 0.0];
                }
            }
            Act::Hug => {
                if let Some(a) = near {
                    let q = on(t, 0.15, 0.6);
                    let s = a[0].signum();
                    let w = 0.05 * (t * 3.1).sin();
                    to[0] = Some(([a[0] * q + w, a[1] + 0.15, 0.62], 3.6));
                    to[1] = Some(([a[0] * q + w, a[1] - 0.2, -0.3 + 0.75 * (1.0 - q)], 3.6));
                    lean.chest = [0.10 * q, (-s * 0.12 + w) * q, 0.0];
                    lean.head = [0.06, (-s * 0.20 + w) * q, 0.0];
                }
            }
            Act::Carry => {
                for (k, s) in [(0, -1.0), (1, 1.0)] {
                    to[k] = Some((from(0.70, s * 0.40, 1.28), 5.0));
                }
                // (it weighs something: he leans back from it)
                lean.chest[0] = -0.15;
                lean.hips[0] = -0.04;
            }
            Act::Catch => {
                let q = on(t, 0.0, 0.3);
                for (k, s) in [(0, -1.0), (1, 1.0)] {
                    to[k] = Some((from(0.72, s * 0.52, 1.45 + 0.75 * q), 4.6));
                }
                lean.chest[0] = -0.10;
                lean.head[0] = -0.10;
            }
            Act::Throw => {
                // down and back with it, and up and away
                let (a, b) = (on(t, 0.0, 0.20), on(t, 0.20, 0.36));
                let done = on(t, 0.6, 0.9);
                for (k, s) in [(0, -1.0), (1, 1.0)] {
                    if t < 0.85 {
                        to[k] = Some((from(0.70 - 0.28 * a + 0.50 * b, s * (0.40 + 0.18 * b), 1.28 - 0.35 * a + 1.40 * b), 6.5));
                    }
                }
                lean.chest[0] = (0.26 * a - 0.42 * b) * (1.0 - done);
                lean.hips[0] = (0.12 * a - 0.16 * b) * (1.0 - done);
            }
            Act::Shove => {
                if let Some(a) = near {
                    let s = a[0].signum();
                    // three goes at it
                    let w = (PI * (t / 0.8).fract()).sin().max(0.0) * f32::from(u8::from(t < 2.4));
                    for (k, up) in [(0, 1.62), (1, 1.42)] {
                        to[k] = Some(([a[0] - s * 0.10, up + 0.03 * (t * 24.0).sin() * w, [0.38, -0.30][k]], 6.0));
                    }
                    lean.chest[0] = 0.22 + 0.22 * w;
                    lean.hips[0] = 0.10 + 0.14 * w;
                    lean.head[0] = 0.10 + 0.15 * w;
                }
            }
            // (measured on videos: arms straight, hips back and low; he gathers himself, then throws his
            // weight back, about once a second)
            Act::Haul => {
                if let Some(a) = near {
                    let s = a[0].signum();
                    let q = (t / 0.95).fract();
                    let w = on(q, 0.15, 0.42) * (1.0 - on(q, 0.72, 1.0));
                    let much = on(t, 0.0, 0.3);
                    for (k, z) in [(0, 0.34), (1, -0.18)] {
                        to[k] = Some(([a[0] - s * 0.05, a[1] + 0.10 * z + 0.02 * (t * 27.0).sin() * w, z], 6.0));
                    }
                    // (low things: he bends to them; what is before his chest he leans away from)
                    let low = ((1.0 - a[1]) * 0.6).clamp(0.0, 0.7);
                    lean.chest = [(0.5 * low - 0.10 - 0.30 * w) * much, s * (0.10 + 0.22 * w) * much - s * 0.35 * low, 0.0];
                    lean.hips = [(-0.06 - 0.12 * w) * much, s * (0.05 + 0.10 * w) * much, 0.0];
                    lean.head = [0.10 * w, -s * 0.10 * w, 0.0];
                    lean.low = (0.10 + 0.12 * w) * much;
                }
            }
            // (chest far forward, arms nearly straight, head up to see where it goes)
            Act::Push => {
                let q = on(t, 0.0, 0.25);
                for (k, s) in [(0, -1.0), (1, 1.0)] {
                    to[k] = Some((from(1.12, s * 0.30, 1.52), 6.5));
                }
                lean.chest[0] = 0.30 * q;
                lean.hips[0] = 0.14 * q;
                lean.head[0] = -0.24 * q;
                lean.low = 0.04 * q;
            }
            Act::Knock => {
                // knock knock knock ... knock knock knock
                let q = t % 1.3;
                let w = if q < 0.75 { (PI * (q / 0.25).fract()).sin() } else { 0.0 };
                if t < 2.6 {
                    // (all of him knocks; then he listens: his head on one side, then the other)
                    let hark = on(q, 0.75, 0.92) * (1.0 - on(q, 1.18, 1.30)) * if t < 1.3 { 1.0 } else { -1.0 };
                    to[1] = Some(([0.78 - 0.10 * w, 1.98 + 0.24 * w, 0.95 - 0.10 * w], 8.0));
                    to[0] = Some(([-0.62, 1.52 + 0.05 * w, 0.80], 4.0));
                    lean.chest = [0.24 - 0.13 * w, 0.05 + 0.10 * hark, 0.10 * w];
                    lean.hips = [0.07, 0.0, 0.0];
                    lean.head = [0.10 - 0.10 * w, -0.06 + 0.34 * hark, 0.0];
                    lean.low = 0.07 - 0.07 * w;
                }
            }
            Act::Talk => {
                let k = h.talk;
                let (s, r) = (k.side, usize::from(k.side > 0.0));
                let l = 1 - r;
                let b = k.beat.x.clamp(-0.6, 1.0);
                // (a hand that waits: not hanging, not up)
                let waits = |s: f32| [s * 0.86, 1.10 - 0.04 * b, 0.55];
                let (one, two, tilt) = match k.pose {
                    // a palm held out
                    0 => ([s * 1.20, 1.62 - 0.17 * b, 0.70], None, 0.07),
                    // both open
                    1 => ([s * 1.24, 1.46 - 0.14 * b, 0.62], Some([-s * 1.24, 1.40 - 0.14 * b, 0.62]), -0.05),
                    // now listen: a hand up
                    2 => ([s * 1.05, 2.06 - 0.20 * b, 0.62], Some(waits(-s)), 0.10),
                    // me
                    3 => ([s * 0.42, 1.52 - 0.06 * b, 0.86], None, 0.12),
                    // both together before him
                    4 => ([s * 0.46, 1.36 - 0.16 * b, 0.95], Some([-s * 0.46, 1.36 - 0.16 * b, 0.95]), 0.04),
                    // you
                    _ => ([s * 0.72, 1.62 - 0.10 * b, 1.10], Some(waits(-s)), 0.08),
                };
                // (in a pause they sink a little)
                let down = 0.16 * on(k.hush, 0.2, 0.7);
                to[r] = Some(([one[0], one[1] - down, one[2]], 3.3));
                to[l] = two.map(|p| ([p[0], p[1] - down, p[2]], 2.9));
                let q = on(k.since, 0.0, 0.3);
                let front = if matches!(k.pose, 4 | 5) { 0.07 } else { 0.0 };
                lean.chest = [0.02 + front * q + 0.03 * b, s * tilt * 0.7 * q, s * 0.09 * q];
                lean.hips = [0.0, -s * 0.05 * q, 0.0];
                lean.head = [0.03 + 0.10 * b, -s * tilt * q, 0.0];
            }
            // (head to one side, and after a while to the other)
            Act::Attend => {
                let way = if (t / 5.0).fract() < 0.5 { 1.0 } else { -1.0 };
                let q = on((t / 5.0).fract() * 5.0 % 2.5, 0.0, 0.5);
                lean.head[1] = 0.11 * way * (2.0 * q - 1.0);
                lean.chest = [0.05, 0.02 * way, 0.0];
            }
            Act::Dance | Act::Love | Act::Angry | Act::Bang | Act::Draw | Act::Inspect | Act::Peek | Act::Surf => return [None; 2], // (jig, feels)
        }
        self.hands.lean = lean;
        to
    }

    /// His hands on their way (after his arms have swung, live.rs).
    pub(super) fn hands(&mut self, dt: f32) {
        let mut to = if self.hands.act == Act::Dance || super::feel::whole(self.hands.act) || !matches!(self.carried, Carried::No | Carried::Low) || self.down.is_some() { [None; 2] } else { self.goals() };
        if self.hands.act == Act::No {
            // (on his way: as he feels; standing: what comes into his head)
            let (a, x) = self.paws_on_the_way();
            let (b, y) = self.habits(dt);
            to = [a[0].or(b[0]), a[1].or(b[1])];
            self.hands.lean = if self.walk.on { x } else { y };
        }
        if !matches!(self.carried, Carried::Wall(_) | Carried::Hang(_) | Carried::Held(_)) && self.hands.much < 0.02 && self.feel.much < 0.02 {
            self.reach_for(dt, to);
        }
    }

    pub(super) fn reach_for(&mut self, dt: f32, to: [Goal; 2]) {
        for (h, g) in self.hands.hand.iter_mut().zip(to) {
            if let Some((p, hz)) = g {
                if h.much.x < 0.03 {
                    // (from where it hangs: not from where it was last time)
                    h.at = p.map(|x| Spring { x, v: 0.0 });
                }
                for (a, x) in h.at.iter_mut().zip(p) {
                    a.to(x, hz, 0.62, dt);
                }
                h.much.to(1.0, 3.0, 0.95, dt);
            } else {
                h.much.to(0.0, 2.2, 1.0, dt);
            }
        }
    }

    // ------------------------------------------------------------ dancing

    /// All of him dances, for this instant; false when he doesn't (or can't: he is going somewhere, or falling).
    pub(super) fn jig(&mut self, dt: f32, ask: &Ask) -> bool {
        let on_it = self.hands.act == Act::Dance && ask.to.is_none();
        let mut h = self.hands;
        if on_it && h.much == 0.0 {
            if self.on != On::Both || self.v[0].abs() > 0.6 {
                return false;
            }
            (h.mid, h.beat, h.round) = (self.at[0], 0.0, 0.0);
            h.pace = if h.pace == 0.0 { 2.0 } else { h.pace };
        }
        h.much = (h.much + if on_it { dt / 0.45 } else { -dt / 0.30 }).clamp(0.0, 1.0);
        let round = h.round;
        self.hands = h;
        if h.much == 0.0 {
            if round != 0.0 {
                self.hands.round = 0.0;
            }
            return false;
        }
        let much = ease(h.much);
        self.hands.beat += h.pace.clamp(1.3, 2.7) * dt;
        let p = self.hands.beat;
        // eight beats of each: from side to side, foot to foot, arms up, and once around
        let part = (p / 8.0) as usize % 4;
        let q = p.rem_euclid(8.0);
        let side = (PI * p).cos();
        let low = (2.0 * PI * p).cos();
        let swing = (PI * p).sin();
        let turns = part == 3;
        let (wide, hop) = match part {
            0 => (0.17, 0.0),
            1 => (0.10, 1.0),
            2 => (0.13, 0.35),
            _ => (0.07, 0.4),
        };
        // ---- his weight: over one foot, over the other, lowest on the beat
        let was = self.at;
        let goal = [h.mid + wide * side * much, 0.0];
        let k = 1.0 - (-dt / 0.05).exp();
        self.at = plus(self.at, plus(goal, self.at, -1.0), k);
        self.v = plus(self.v, plus([(self.at[0] - was[0]) / dt, 0.0], self.v, -1.0), 0.2);
        let y = (-0.10 - (0.075 + 0.045 * hop) * low) * much - 0.03;
        let o = 2.0 * PI * 6.0;
        self.vy += (o * o * (y - self.y) - 1.7 * o * self.vy) * dt;
        self.y += self.vy * dt;
        // ---- the way he is turned: to you, a little to and fro; then round, in six beats
        let spin = if turns { 2.0 * PI * ease((q - 0.5) / 6.0) } else { 0.0 };
        let face = 0.16 * swing + spin;
        // (a whole turn later he is where he was)
        if self.yaw.x > 2.0 * PI - 0.6 && !turns {
            self.yaw.x -= 2.0 * PI;
            self.round -= 2.0 * PI;
            self.foot.iter_mut().for_each(|f| f.yaw -= 2.0 * PI);
        }
        // (called away halfway round he goes on round, not back)
        if !on_it && self.yaw.x > PI {
            self.yaw.x -= 2.0 * PI;
            self.round -= 2.0 * PI;
            self.foot.iter_mut().for_each(|f| f.yaw -= 2.0 * PI);
        }
        self.away = 0.0;
        self.yaw.to(face * if on_it { much } else { 0.0 }, 2.6, 1.0, dt);
        // ---- his feet: the free one is up and comes down with the beat
        let (fw, lf) = ways(self.yaw.x);
        for (k, s) in [(0, -1.0f32), (1, 1.0)] {
            let free = (-side * s * lf[0].signum()).max(0.0);
            let f = &mut self.foot[k];
            let out = WIDE * 1.15 + if part == 0 { 0.10 * free } else { 0.0 };
            let ahead = if part == 1 { 0.24 * free } else if part == 2 { 0.10 * free } else { 0.0 };
            let to = plus(plus([h.mid, 0.0], lf, s * out), fw, ahead);
            let up = (0.05 + 0.17 * hop) * free * ease(free * 1.5) * much;
            // (only a foot that is up goes anywhere)
            let go = if free > 0.12 { 1.0 - (-dt / 0.045).exp() } else { 0.0 };
            f.at = plus(f.at, plus(to, f.at, -1.0), go);
            f.yaw += wrap(self.yaw.x + s * 0.24 - f.yaw) * go;
            f.high += (up - f.high) * (1.0 - (-dt / 0.025).exp());
            f.pitch += (0.30 * free * hop - f.pitch) * (1.0 - (-dt / 0.05).exp());
            (f.down, f.since, f.v) = (true, 1.0, [0.0; 2]);
        }
        (self.on, self.t, self.runs, self.save) = (On::Both, 1.0, false, 0.0);
        self.want = [0.0; 2];
        // ---- hips lead, everything else is late, and goes against them
        self.hands.lean = Lean { low: 0.0,
            hips: [0.05 + 0.05 * low, 0.17 * side, 0.20 * swing],
            chest: [0.06 + 0.06 * low, -0.10 * side, -0.24 * swing],
            head: [0.10 * low, 0.14 * (PI * (p - 0.22)).cos(), 0.0],
        }
        .times(much);
        let hand: [Goal; 2] = std::array::from_fn(|k| {
            let s = [-1.0f32, 1.0][k];
            let own = |f: f32, l: f32, up: f32| [fw[0] * f + lf[0] * l, up + self.y, fw[1] * f + lf[1] * l];
            // (the hand is late, too)
            let w = (PI * (p - 0.18)).cos() * s;
            Some((match part {
                0 => own(0.52 + 0.26 * w, s * (0.86 - 0.12 * w), 1.45 + 0.30 * w),
                1 => own(0.42 - 0.55 * w, s * 0.80, 1.42 - 0.34 * w),
                2 => own(0.32, s * 1.44 + 0.16 * (PI * (p - 0.18)).cos(), 2.30 + 0.18 * low),
                _ => own(0.10, s * 1.12, 1.72 + 0.12 * w),
            }, 3.6))
        });
        self.reach_for(dt, if on_it { hand } else { [None; 2] });
        let gaze = self.gaze(ask);
        self.drop.to(0.03, 3.0, 1.0, dt);
        // (he looks at you, not where his nose goes)
        self.upper(dt, if turns { [self.yaw.x, 0.0] } else { gaze }, false);
        true
    }

    // ------------------------------------------------------------ on a wall

    /// He is on a wall, there; every picture.
    pub fn wall(&mut self, w: Wall) {
        if !matches!(self.carried, Carried::Wall(_)) {
            self.walk = Walk::default();
            self.down = None;
            if let Carried::Air(_) = self.carried {
                self.y -= self.lift;
                self.foot.iter_mut().for_each(|f| f.high = (f.high - self.lift).max(0.0));
            }
            (self.lift, self.runs, self.save, self.jump) = (0.0, false, 0.0, None);
            (self.v, self.want, self.on, self.vy) = ([0.0; 2], [0.0; 2], On::Both, 0.0);
        }
        self.carried = Carried::Wall(w);
    }

    pub(super) fn cling(&mut self, dt: f32, w: Wall, ask: &Ask) {
        let s = w.side;
        let gaze = self.gaze(ask);
        self.away = s * 1.30;
        self.yaw.to(self.away * (1.0 - 0.5 * on(w.over, 0.8, 1.0)), 2.6, 1.0, dt);
        let (_, lf) = ways(self.yaw.x);
        let part = w.up / PULL;
        let (half, u) = (part.floor() as i64, part.rem_euclid(1.0));
        let over = w.over;
        // hangs with bent arms; over the top: sags, pulls, folds over the edge, and gets his feet under him
        let sag = on(over, 0.0, 0.10) - on(over, 0.10, 0.30);
        let low = 0.40 * on(over, 0.52, 0.72) * (1.0 - 0.3 * on(over, 0.9, 1.0));
        let y = -0.05 - 0.10 * sag - low + if over == 0.0 && !w.hangs { 0.05 * (PI * u).sin() } else { 0.0 };
        let o = 2.0 * PI * 4.0;
        self.vy += (o * o * (y - self.y) - 1.5 * o * self.vy) * dt;
        self.y += self.vy * dt;
        self.v = [0.0; 2];
        self.at[1] *= 1.0 - 4.0 * dt;
        // a hand and the other side's foot go up together, while the other two hold
        let mut hand: [Goal; 2] = [None; 2];
        let kick = (self.clock * 7.5).sin();
        for k in 0..2 {
            let z = [0.40, -0.32][usize::from((k == 1) == (s > 0.0))];
            let moves = (half + k as i64).rem_euclid(2) == 0;
            let q = ease(u);
            let (h, out) = if moves { (HIGH - PULL + PULL * q, 0.26 * (PI * u).sin()) } else { (HIGH - PULL * u, 0.0) };
            // (not above the edge: there he holds on, and leans on it once he is over)
            let holds = h > w.edge || over > 0.0 || w.hangs;
            let up = if holds { w.edge + 0.04 } else { h };
            let far = w.off - s * out * f32::from(u8::from(!holds)) + if holds { s * (0.10 + 0.25 * on(over, 0.3, 0.6)) } else { 0.0 };
            hand[k] = (over < 0.80).then_some(([far, up, z * 1.05], 7.0));
            // his feet: on the wall under him, and over the edge one after the other
            let m = !moves;
            let (fh, fo) = if m { (0.05 + 0.50 * q, 0.22 * (PI * u).sin()) } else { (0.55 - 0.50 * u, 0.0) };
            let first = (k == 0) == (s > 0.0);
            let (a, b) = if first { (0.34, 0.60) } else { (0.62, 0.88) };
            let top = on(over, a, b);
            let hang = w.hangs || over > 0.0;
            let dangle = [0.10 + 0.20 * if first { kick } else { -kick }, 0.32][usize::from(!w.hangs)];
            let (fh, fo) = if hang { (dangle.max(-0.1) + 0.45 * on(over, 0.10, a) , 0.12) } else { (fh, fo) };
            let f = &mut self.foot[k];
            let x = self.at[0] + w.off - s * (0.42 + fo);
            let land = self.at[0] + s * [0.18, -0.12][usize::from(!first)];
            let z = lf[1] * [-1.0, 1.0][k] * 0.34;
            let arc = 0.22 * (PI * top).sin();
            let (gx, gh) = (x + (land - x) * top, fh.min((w.edge - 0.35).max(0.0)) * (1.0 - top) + (w.edge.max(0.0) + arc) * top);
            let r = 1.0 - (-dt / 0.045).exp();
            f.at = plus(f.at, plus([gx, z], f.at, -1.0), r);
            f.high += (gh - f.high) * r;
            f.pitch += (-0.62 * (1.0 - top) + 0.35 * (PI * top).sin() - f.pitch) * r;
            f.yaw += wrap(self.yaw.x - f.yaw) * r;
            (f.down, f.since, f.v) = (true, 1.0, [0.0; 2]);
        }
        let pull = if over == 0.0 && !w.hangs { (PI * u).sin() } else { 0.0 };
        let way = if half.rem_euclid(2) == 0 { 1.0 } else { -1.0 };
        let fold = on(over, 0.32, 0.55) - on(over, 0.82, 1.0);
        self.hands.lean = Lean { low: 0.0,
            hips: [0.10 + 0.55 * fold, 0.10 * way * pull, 0.12 * way * pull],
            chest: [0.02 + 0.80 * fold + 0.05 * pull, -0.12 * way * pull, -0.16 * way * pull],
            head: [-0.20 * (1.0 - fold) * (1.0 - on(over, 0.7, 0.9)) + 0.25 * fold, 0.06 * way * pull, 0.0],
        };
        self.reach_for(dt, hand);
        self.drop.to(0.0, 4.0, 1.0, dt);
        self.upper(dt, gaze, false);
        self.open.x += (-s * 0.30 - self.open.x) * (1.0 - (-dt / 0.12).exp());
    }

    /// He hangs by one hand from something up there (`DANGLE`), swinging this fast.
    pub fn hang(&mut self, swing: f32) {
        if !matches!(self.carried, Carried::Hang(_)) {
            self.wall(Wall::default());
        }
        self.carried = Carried::Hang(swing);
    }

    pub(super) fn dangles(&mut self, dt: f32, swing: f32, ask: &Ask) {
        let gaze = self.gaze(ask);
        self.away = 0.0;
        self.yaw.to(0.22 * (self.clock * 1.1).sin(), 1.4, 1.0, dt);
        let o = 2.0 * PI * 2.4;
        self.vy += (o * o * (0.02 - self.y) - 0.8 * o * self.vy) * dt;
        self.y += self.vy * dt;
        self.v = [0.0; 2];
        for (k, s) in [(0, -1.0f32), (1, 1.0)] {
            // (his legs trail, and paddle a little)
            let w = (self.clock * 4.2 + k as f32 * 2.6).sin();
            let f = &mut self.foot[k];
            let r = 1.0 - (-dt / 0.09).exp();
            f.at = plus(f.at, plus([self.at[0] + s * 0.36 - 0.30 * swing, 0.16 * w], f.at, -1.0), r);
            f.high += (0.06 + 0.10 * w.max(0.0) - f.high) * r;
            f.pitch += (0.62 + 0.18 * w - f.pitch) * r;
            f.yaw += wrap(self.yaw.x + s * 0.15 - f.yaw) * r;
            (f.down, f.since, f.v) = (true, 1.0, [0.0; 2]);
        }
        let w = (self.clock * 2.3).sin();
        self.hands.lean = Lean { hips: [0.0, 0.10, 0.0], chest: [-0.06, 0.16 - 0.10 * swing, 0.0], head: [-0.05, 0.14, 0.0], ..Default::default() };
        self.reach_for(dt, [Some(([-0.98 - 0.15 * swing, 1.55 + 0.16 * w, 0.30], 2.4)), Some(([DANGLE[0], DANGLE[1], 0.28], 9.0))]);
        self.drop.to(0.0, 4.0, 1.0, dt);
        self.upper(dt, gaze, false);
    }

    /// Off the wall and on his feet, as he is.
    pub(super) fn off_wall(&mut self) {
        self.carried = Carried::No;
        self.hands.lean = Lean::default();
        for f in &mut self.foot {
            f.high = 0.0;
            (f.pitch, f.down, f.since) = (0.0, true, 0.0);
        }
        (self.on, self.t, self.there, self.want) = (On::Both, 0.0, true, [0.0; 2]);
        self.vy = 0.0;
        self.y = self.y.clamp(-0.55, 0.0);
    }
}

impl Hands {
    pub(super) fn dances(&self) -> bool {
        self.much > 0.0
    }
    pub(super) fn beat(&self) -> f32 {
        self.beat
    }
    /// On with the music, as fast as he has heard it is.
    pub(super) fn keep_time(&mut self, dt: f32) {
        if self.pace == 0.0 {
            self.pace = 2.0;
        }
        self.beat += self.pace.clamp(1.3, 2.7) * dt;
    }
}

impl Lean {
    pub(super) fn times(self, k: f32) -> Lean {
        Lean { low: self.low * k, hips: self.hips.map(|x| x * k), chest: self.chest.map(|x| x * k), head: self.head.map(|x| x * k) }
    }
}
