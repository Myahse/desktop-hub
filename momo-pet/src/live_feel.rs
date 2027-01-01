//! What takes hold of all of him: he is fond of you, he is cross, he bangs his head to the music; and how he
//! hangs when you pick him up. His weight, his feet and his hands do it together, a little differently each time.
//! (Measured on videos: a hand is at the mouth after half a second, and flies off in half a second; somebody shy
//! twists from side to side with his hands behind his back, once in a second and a half; a cross one stamps twice
//! a second; a headbanger stands wide and bends from the hips; what is held up lets its paws hang bent before it,
//! and its legs, close together, come after.)

use super::act::{on, Act, Goal, Lean};
use super::*;

/// Is it more than something for his hands?
pub(super) fn whole(a: Act) -> bool {
    matches!(a, Act::Love | Act::Angry | Act::Bang | Act::Draw | Act::Inspect | Act::Peek | Act::Surf)
}

/// from his paw to the tip of his pencil (to the side it is on, and up): it points at you, he draws on the
/// glass between you and him
pub const PENCIL: V2 = [0.20, 0.27];
/// how far before him that glass is
const GLASS: f32 = 1.06;

#[derive(Clone, Copy, Default)]
pub(super) struct Feel {
    pub kind: Act,
    /// how much of it he is in, for how long, and where he stood
    pub much: f32,
    t: f32,
    mid: f32,
    /// what is different this time
    dice: [f32; 4],
    stamped: i32,
    /// the side it is on, and where his hand goes
    side: f32,
    aim: V2,
    /// a small step to the side: since when, from where, and where to
    step: f32,
    from: f32,
    dest: f32,
    /// what he stands on is tipped that far
    pub tip: Spring,
    /// what he holds, from his paw to its tip or its middle, and how much of it is out
    pub tool: V2,
    pub held: f32,
    /// his eyes: which shape (as numbered in acting.rs), and wider or narrower
    pub mien: u8,
    pub wide: f32,
    /// since he last went somewhere else with his hand, and since he was done
    hop: f32,
    done: f32,
    /// what has already happened, each once
    seen: u8,
}

/// Turned by this much.
fn spun(v: V2, a: f32) -> V2 {
    let (s, c) = a.sin_cos();
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c]
}

/// There a bit too far, and back: nothing alive stops dead.
fn pop(t: f32, a: f32, b: f32) -> f32 {
    let q = ((t - a) / (b - a)).clamp(0.0, 1.0);
    let u = q - 1.0;
    1.0 + 2.4 * u * u * u + 1.4 * u * u
}

/// Picked up.
#[derive(Clone, Copy, Default)]
pub(super) struct Dangle {
    /// his legs come after: to the side, and up
    trail: Spring,
    bounce: Spring,
    fright: f32,
    /// since when nothing has frightened him
    calm: f32,
}

/// one foot: how far out, ahead, and up it goes; on its toes; turned in or out
#[derive(Clone, Copy, Default)]
struct Sole {
    out: f32,
    ahead: f32,
    up: f32,
    pitch: f32,
    turn: f32,
    /// what is under it is higher there
    lift: f32,
}

/// up and down again between these two
fn arch(t: f32, a: f32, b: f32) -> f32 {
    (PI * ((t - a) / (b - a)).clamp(0.0, 1.0)).sin()
}

/// A stamp, once around: up without hurry, down at once.
fn stamp(q: f32) -> f32 {
    if q < 0.55 { ease(q / 0.55) } else { 1.0 - ((q - 0.55) / 0.13).clamp(0.0, 1.0).powi(2) }
}

impl Live {
    /// All of him is in it, for this instant; false when he isn't.
    pub(super) fn feels(&mut self, dt: f32, ask: &Ask) -> bool {
        let act = self.hands.act;
        let mut f = self.feel;
        let on_it = whole(act) && matches!(f.kind, k if k == act || k == Act::No) && ask.to.is_none();
        if self.shoved > 0.0 {
            // (somebody bumps into him: first he keeps his feet)
            self.feel = Feel::default();
            return false;
        }
        if f.kind == Act::No {
            if !on_it || self.hands.dances() || self.on != On::Both || self.v[0].abs() > 0.6 {
                return false;
            }
            f = Feel { kind: act, mid: self.at[0], dest: self.at[0], dice: std::array::from_fn(|_| self.rand()), stamped: -1, ..Default::default() };
        }
        f.t += dt;
        if let Some(a) = self.hands.aim {
            let to = [a[0] - self.at[0], a[1]];
            f.hop = if f.t > 0.2 && (to[0] - f.aim[0]).hypot(to[1] - f.aim[1]) > 0.22 { 0.0 } else { f.hop + dt };
            f.aim = to;
            if f.side == 0.0 || f.aim[0].abs() > 0.5 && act != Act::Draw {
                f.side = f.aim[0].signum();
            }
        }
        f.much = (f.much + if on_it { dt / 0.35 } else { -dt / 0.30 }).clamp(0.0, 1.0);
        self.feel = f;
        if f.much == 0.0 {
            self.feel = Feel::default();
            return false;
        }
        let (t, much, s) = (f.t, ease(f.much), if f.dice[0] < 0.5 { -1.0 } else { 1.0f32 });
        let (fw, lf) = ways(self.yaw.x);
        let y0 = self.y;
        let from = |f: f32, l: f32, up: f32| [fw[0] * f + lf[0] * l, up + y0, fw[1] * f + lf[1] * l];
        let mut sole = [Sole { out: WIDE, ..Default::default() }; 2];
        let mut hand: [Goal; 2] = [None; 2];
        let mut lean = Lean::default();
        // his weight to the side, how low he is, and the way he is turned
        let (mut aside, mut y, mut face) = (0.0, -0.04, 0.0);
        let mut look = None;
        match f.kind {
            Act::Love => {
                let shy_for = 2.35 + 0.8 * f.dice[1];
                let shy = on(t, 0.05, 0.45) * (1.0 - on(t, shy_for - 0.2, shy_for + 0.15));
                let q = 2.0 * PI * t / (1.42 + 0.25 * f.dice[2]);
                // (hips, then shoulders, then the head)
                let (a, b, c) = (s * q.sin(), s * (q - 0.45).sin(), s * (q - 0.95).sin());
                aside = 0.13 * a * shy;
                face = 0.40 * b * shy;
                y -= 0.03 * shy * a * a;
                lean.hips = [-0.05 * shy, 0.15 * a * shy, 0.10 * a * shy];
                lean.chest = [0.02, -0.10 * a * shy, 0.18 * b * shy];
                lean.head = [0.17 * shy, 0.20 * c * shy, -0.20 * b * shy];
                for (k, o) in sole.iter_mut().enumerate() {
                    // (the free foot is on its toes, turned in)
                    let free = (-a * [-1.0, 1.0][k]).max(0.0) * shy;
                    (o.pitch, o.turn, o.out) = (0.72 * free, -[-1.0, 1.0][k] * 0.35 * free, 0.33);
                }
                let r = usize::from(s > 0.0);
                if shy > 0.3 {
                    hand = [Some((from(-0.52, -0.16, 1.02), 3.0)), Some((from(-0.58, 0.16, 1.10), 3.0))];
                }
                // a kiss for you: to his mouth, and off it goes
                let k = t - shy_for;
                let stay = 1.0 + 0.3 * f.dice[3];
                let (blow, down) = (on(k, stay, stay + 0.30), on(k, stay + 1.0, stay + 1.4));
                let kiss = on(k, 0.0, 0.45) * (1.0 - blow);
                if k > 0.0 && down < 0.5 {
                    hand[r] = Some(if k < stay { (from(1.30, s * 0.16, 2.36), 3.4) } else { (from(1.20 - 0.25 * blow, s * (0.20 + 1.30 * blow), 2.36 + 0.10 * arch(k, stay, stay + 0.4) - 0.45 * on(k, stay + 0.35, stay + 1.0)), 4.6) });
                    hand[1 - r] = Some((from(0.66, -s * 0.24, 1.22), 2.6));
                }
                let wind = on(k, stay - 0.35, stay) * (1.0 - blow);
                let gone = blow * (1.0 - down);
                lean.chest[0] += 0.05 * kiss - 0.12 * wind + 0.17 * gone;
                lean.hips[0] += -0.05 * wind + 0.07 * gone;
                lean.head[0] += 0.06 * kiss - 0.10 * wind + 0.02 * gone;
                lean.head[1] += s * (0.10 * kiss - 0.20 * gone);
                face += s * 0.12 * gone;
                aside += s * 0.08 * gone;
                y -= 0.05 * wind;
                sole[1 - r].pitch += 0.55 * gone;
                // (glad of it)
                y += 0.05 * arch(k, stay + 0.55, stay + 0.80) + 0.05 * arch(k, stay + 0.80, stay + 1.05);
            }
            Act::Angry => {
                let beat = 0.47 + 0.07 * f.dice[2];
                // stamps, glares, stamps with one foot and the other, and turns away
                let n = 4 + (f.dice[1] * 1.99) as i32;
                let a = 0.40 + n as f32 * beat;
                let b = a + 1.25;
                let m = 4;
                let c = b + m as f32 * beat;
                let (i, q) = if t < 0.40 { (-1, 0.0) } else if t < a { (((t - 0.40) / beat) as i32, ((t - 0.40) / beat).fract()) } else if (b..c).contains(&t) { (n + ((t - b) / beat) as i32, ((t - b) / beat).fract()) } else { (-1, 0.0) };
                let r = usize::from((s > 0.0) != (i >= n && i % 2 == 1));
                let w = [-1.0, 1.0][r];
                let up = if i >= 0 { stamp(q) } else { 0.0 };
                if i >= 0 {
                    sole[r].up = 0.36 * up;
                    sole[r].ahead = 0.10 * up;
                    sole[r].pitch = -0.16 * up;
                    if q > 0.68 && self.feel.stamped != i {
                        // (it goes through all of him)
                        self.feel.stamped = i;
                        self.vy -= 1.15;
                        self.chest[0].v += 1.5;
                        self.head[0].v += 2.2;
                        self.hips[1].v += w * 0.9;
                    }
                }
                aside = if i >= 0 { -w * 0.16 } else { 0.0 };
                let glare = on(t, a, a + 0.25) * (1.0 - on(t, b - 0.2, b + 0.05));
                let off = on(t, c + 0.05, c + 0.45);
                y -= 0.03 + 0.05 * glare;
                lean.hips = [0.04, w * 0.05 * up, 0.0];
                lean.chest = [0.13 + 0.17 * glare - 0.20 * off, -w * 0.09 * up, 0.0];
                // (no, no, no)
                lean.head = [0.07 + 0.02 * glare - 0.26 * off, -w * 0.05 * up, 0.26 * (2.0 * PI * 2.1 * (t - a)).sin() * arch(t, a + 0.15, b - 0.1)];
                face = -s * 0.80 * off;
                // (and lets the air out)
                let huff = arch(t, c + 0.75, c + 1.35);
                lean.chest[0] -= 0.10 * huff;
                y += 0.05 * huff;
                let shrug = 0.05 * huff - 0.03 * up;
                hand = [-1.0f32, 1.0].map(|s| Some((from(0.16, s * 0.76, 1.08 + shrug), 4.0)));
                for (o, s) in sole.iter_mut().zip([-1.0, 1.0]) {
                    (o.out, o.turn) = (0.42, s * 0.14);
                }
                if off > 0.4 {
                    look = Some([self.yaw.x, 0.22]);
                }
            }
            Act::Draw => {
                let s = if f.side == 0.0 { s } else { f.side };
                let r = usize::from(s > 0.0);
                let works = self.hands.aim.is_some();
                const READY: f32 = 1.10;
                // his pencil comes out from behind his back, once around in his paw; then it points at you
                let twirl = if t < READY { -s * 2.0 * PI * on(t, 0.42, 0.98) } else { s * (0.30 * (f.aim[1] - 1.7)).clamp(-0.4, 0.4) + 0.10 * (t * 2.3).sin() };
                let flip = on(f.done, 2.35, 2.90);
                let long = 1.0 + 0.9 * (1.0 - on(t, 0.75, READY)) + 0.9 * on(f.done, 0.1, 0.5);
                let tool = spun([s * PENCIL[0] * long, PENCIL[1] * long], twirl - s * 2.0 * PI * flip);
                let quick = if t < READY || f.done > 2.0 { 0.02 } else { 0.12 };
                self.feel.tool = plus(f.tool, plus(tool, f.tool, -1.0), 1.0 - (-dt / quick).exp());
                self.feel.held = on(t, 0.26, 0.42) * (1.0 - on(f.done, 2.92, 3.10));
                let a = plus(f.aim, self.feel.tool, -1.0);
                // he stands behind what he draws, his arm a bit to the side; further off he goes along with it;
                // and when it is done, out of the way
                let want = if works { a[0] * s } else if f.done > 0.25 && f.done < 1.5 && f.seen < 2 { -0.20 } else { 0.50 };
                let most = if works { 0.62 } else { 0.5 };
                if f.step == 0.0 && t > READY - 0.2 && (want - 0.50).abs() > most {
                    (self.feel.step, self.feel.from) = (dt, f.mid);
                    self.feel.dest = f.mid + s * (want - 0.50).clamp(-0.72, 0.72);
                    self.feel.seen += u8::from(!works);
                } else if f.step > 0.0 {
                    let q = f.step / 0.46;
                    self.feel.mid = f.from + (f.dest - f.from) * ease(q);
                    self.feel.step = if q >= 1.0 { 0.0 } else { f.step + dt };
                    let first = usize::from(f.dest > f.from);
                    sole[first].up = 0.17 * arch(q, 0.0, 0.52);
                    sole[1 - first].up = 0.17 * arch(q, 0.46, 1.0);
                    y += 0.05 * arch(q, 0.0, 0.5) + 0.05 * arch(q, 0.5, 1.0);
                    lean.hips[1] = (f.dest - f.from).signum() * 0.08 * arch(q, 0.0, 1.0);
                }
                let out = (want - 0.50).clamp(-0.7, 0.7);
                let high = ((a[1] - 2.00) * 1.5).clamp(0.0, 1.0);
                let low = ((1.55 - a[1]) * 0.55).clamp(0.0, 0.45);
                for (o, k) in sole.iter_mut().zip([-1.0, 1.0]) {
                    (o.out, o.turn) = (0.42, k * 0.16);
                }
                // he winds up for it: down and away, then up with it high in the air
                let wind = on(t, 0.0, 0.22) * (1.0 - on(t, 0.30, 0.46));
                let up = on(t, 0.34, 0.52) * (1.0 - on(t, 0.80, 1.08));
                if t < READY {
                    face = s * (-0.42 * wind + 0.16 * up);
                    aside = s * (-0.10 * wind + 0.06 * up);
                    y += -0.20 * wind + 0.13 * up;
                    lean.hips = [0.10 * wind - 0.05 * up, 0.0, 0.0];
                    lean.chest = [0.16 * wind - 0.16 * up, s * (0.16 * wind - 0.10 * up), -s * 0.34 * wind];
                    lean.head = [-0.10 * up, s * (0.16 * up - 0.14 * wind), 0.0];
                    hand[r] = Some(if t < 0.30 { (from(-0.50, s * 0.42, 1.12), 6.0) } else if t < 0.80 { (from(0.62, s * 0.92, 2.55), 5.0) } else { ([a[0], a[1], GLASS], 5.0) });
                    hand[1 - r] = Some((from(0.20, -s * (0.84 + 0.34 * up), 1.05 + 0.42 * up), 3.6));
                    (self.feel.mien, self.feel.wide) = (if t > 0.36 { 1 } else { 0 }, 0.0);
                } else if works {
                    // a new line somewhere else: he bobs over to it
                    if f.hop == 0.0 && f.step == 0.0 {
                        self.vy += 1.0;
                        self.head[1].v -= s * 1.5;
                        self.chest[0].v -= 0.9;
                    }
                    face = s * 0.16 * out;
                    aside = s * 0.30 * out;
                    y += 0.17 * high - low + 0.014 * (t * 5.2).sin();
                    lean.hips[0] = 0.05 + 0.18 * low;
                    lean.hips[1] -= s * 0.10 * out;
                    lean.chest = [0.14 + 0.30 * low - 0.10 * high, -s * 0.16 * out, -s * 0.07];
                    // (his nose nearly on the glass; then back a bit, and his head on one side)
                    let close = 0.5 + 0.5 * (t * 1.25 + f.dice[1] * 6.0).sin();
                    lean.head = [0.10 * close - 0.06, s * (0.17 * (t * 0.9 + f.dice[2] * 6.0).sin() * (1.2 - close)), 0.0];
                    hand[r] = Some(([a[0], a[1], GLASS], 8.5));
                    for o in &mut sole {
                        o.pitch = 0.74 * high;
                    }
                    sole[1 - r].pitch += 0.50 * (out * 1.6).clamp(0.0, 1.0);
                    // his other paw flat on the glass, he leans on it; it comes along when he has moved on
                    let palm = [f.mid - self.at[0] - s * (0.74 + 0.10 * f.dice[3]), 1.66 - 0.55 * low + 0.35 * high];
                    hand[1 - r] = Some(if f.step > 0.0 { (from(0.70, -s * 0.90, 1.50), 4.0) } else { ([palm[0], palm[1], GLASS - 0.02], 4.0) });
                    (self.feel.mien, self.feel.wide) = (0, -0.26 + 0.20 * close);
                    // his eyes follow the tip; now and then they go to you
                    look = Some([(f.aim[0] / 1.9).atan(), ((f.aim[1] - 2.75) / 1.9).atan()]);
                    if t > 3.0 && (t + f.dice[3] * 2.0) % 4.6 > 3.95 {
                        look = Some([0.0, 0.04]);
                        self.feel.wide = 0.14;
                    }
                } else {
                    self.feel.done += dt;
                    // done: back from the glass and out of the way, a look at it from there; and there it is, for you!
                    let d = f.done;
                    let back = pop(d, 0.10, 0.55);
                    let chin = on(d, 1.15, 1.45) * (1.0 - on(d, 2.10, 2.30));
                    let glad = on(d, 2.20, 2.40);
                    let tilt = on(d, 1.20, 1.45) - 2.0 * on(d, 1.68, 1.92) * (1.0 - glad) - glad;
                    face = s * (0.50 * on(d, 0.4, 0.9) - 0.42 * glad);
                    aside = -s * 0.10 * back;
                    y += -0.10 * arch(d, 0.0, 0.3) + 0.08 * arch(d, 2.30, 2.60) + 0.05 * arch(d, 2.60, 2.86);
                    lean.hips[0] = -0.07 * back * (1.0 - glad);
                    lean.chest = [-0.14 * back, s * 0.08 * back * (1.0 - glad), 0.0];
                    lean.head = [-0.04 + 0.22 * (arch(d, 2.30, 2.52) + arch(d, 2.60, 2.82)), 0.20 * tilt, 0.0];
                    let shows = glad * (1.0 - on(d, 3.3, 3.5));
                    hand[r] = Some(if shows > 0.4 { (from(0.62, s * 1.34, 1.86), 4.4) } else { (from(0.55, s * 0.82, 1.24), 3.6) });
                    hand[1 - r] = Some(if chin > 0.4 { (from(1.02, -s * 0.16, 1.86), 4.0) } else { (from(0.14, -s * 0.80, 1.10), 3.2) });
                    if glad < 0.5 && d > 0.3 {
                        look = Some([s * 0.85, -0.10]);
                    }
                    (self.feel.mien, self.feel.wide) = (glad.round() as u8, -0.25 * chin * f32::from(u8::from(tilt < 0.0)));
                }
            }
            Act::Inspect => {
                let s = if f.side == 0.0 { s } else { f.side };
                let r = usize::from(s > 0.0);
                let a = f.aim;
                // looks here and there; there is something! And through the glass over to you; then back to it
                const ROUND: f32 = 8.4;
                // (sooner one time, later another)
                let u = (t * (0.96 + 0.08 * f.dice[0])) % ROUND;
                let wind = on(t, 0.0, 0.22) * (1.0 - on(t, 0.30, 0.48));
                let start = on(t, 0.30, 0.75);
                let oh = on(u, 3.90, 3.98) * (1.0 - on(u, 4.35, 4.60));
                let you = on(u, 4.45, 4.85) * (1.0 - on(u, 6.25, 6.60));
                let aha = on(u, 6.55, 6.80) * (1.0 - on(u, 8.0, 8.3));
                let seeks = start * (1.0 - you) * (1.0 - oh);
                let near = ((a[0] * s - 0.8) * 0.8).clamp(0.0, 1.0);
                let low = ((2.15 - a[1]) * 0.50).clamp(0.0, 0.52);
                let close = 0.5 + 0.5 * (2.0 * PI * t / 2.9 + f.dice[1] * 6.0).sin();
                if u < 1.0 {
                    self.feel.seen = 0;
                } else if u > 3.90 && f.seen == 0 {
                    // (it goes through all of him)
                    self.feel.seen = 1;
                    self.vy += 2.3;
                    self.chest[0].v -= 3.0;
                    self.head[0].v -= 3.2;
                }
                // (on to the next place: a small step, and his head first)
                if f.hop == 0.0 && seeks > 0.5 {
                    self.feel.stamped += 1;
                    self.head[2].v += s * 1.2;
                    self.vy -= 0.5;
                }
                let foot = f.stamped.rem_euclid(2) as usize;
                sole[foot].up = 0.13 * arch(f.hop, 0.05, 0.30) * seeks;
                sole[foot].ahead = 0.07 * arch(f.hop, 0.05, 0.30) * seeks;
                face = s * (-0.30 * wind + 0.62 * start * (1.0 - 0.92 * you));
                aside = s * ((0.08 + 0.20 * near) * seeks - 0.16 * oh + 0.05 * you);
                y -= 0.16 * wind + (low + 0.03 * close) * seeks + 0.05 * you;
                // (he found something: he bounces on his toes)
                y += 0.07 * aha * (t * 11.0).sin().abs();
                lean.hips = [(0.08 + 0.22 * low) * seeks, -s * 0.07 * near * seeks, 0.0];
                lean.chest = [0.14 * wind + (0.14 + 0.62 * low + 0.10 * close) * seeks - 0.22 * oh + 0.12 * you, -s * (0.05 + 0.20 * near) * seeks - s * 0.10 * you, -s * 0.25 * wind];
                let nods = 0.20 * (arch(u, 6.80, 7.05) + arch(u, 7.12, 7.36) + arch(u, 7.42, 7.62)) * aha;
                lean.head = [0.04 + (0.10 * close + 0.18 * low) * seeks - 0.14 * oh + nods, s * (0.20 * (2.0 * PI * t / 3.4).sin() * seeks + (0.06 + 0.05 * f.dice[1] + 0.08 * (2.0 * PI * (u - 4.8) / 1.5).sin()) * you), 0.0];
                hand[r] = Some(if t < 0.30 { (from(-0.50, s * 0.42, 1.12), 6.0) }
                    else if you > 0.4 { (from(1.24, s * 0.13, 2.05 + 0.03 * (t * 3.0).sin()), 4.4) }
                    else if oh > 0.5 { ([a[0] - s * 0.30, a[1] + 0.18, 0.70], 5.0) }
                    else { ([a[0], a[1], 0.80], 4.2) });
                // (behind his back while he looks; flung up when he finds it; on his hip when he is pleased)
                hand[1 - r] = Some(if oh > 0.4 { (from(0.45, -s * 1.10, 2.05), 5.5) } else if aha > 0.4 || you > 0.4 { (from(0.16, -s * 0.78, 1.10), 3.2) } else { (from(-0.42, -s * 0.26, 1.14), 2.6) });
                let tool = if you > 0.3 { [s * 0.20, 0.80] } else { [s * 0.77, 0.70] };
                self.feel.tool = plus(f.tool, plus(tool, f.tool, -1.0), 1.0 - (-dt / 0.09).exp());
                self.feel.held = on(t, 0.28, 0.44);
                sole[1 - r].pitch = 0.74 * (near + low).min(1.0) * seeks;
                sole[r].out = 0.46;
                self.feel.mien = u8::from(aha > 0.5);
                self.feel.wide = 0.42 * oh + 0.10 * you - 0.28 * close * seeks;
                if you > 0.3 {
                    look = Some([0.0, 0.05]);
                }
            }
            Act::Peek => {
                let s = if f.side == 0.0 { s } else { f.side };
                let r = usize::from(s > 0.0);
                let edge = f.aim[0];
                // a paw; one eye, and gone again; then bolder: this way, that way... you! He waves; and off
                let late = 0.5 * f.dice[1];
                let (b, c) = (2.15 + late, 5.35 + late);
                let hold = on(t, 0.0, 0.22) * (1.0 - on(t, c + 0.75, c + 0.95));
                let first = pop(t, 0.42, 0.72) * (1.0 - on(t, 1.28, 1.44));
                let bold = pop(t, b, b + 0.42) * (1.0 - on(t, c + 0.20, c + 0.42));
                // (before he goes he comes out a bit more)
                let more = on(t, c - 0.05, c + 0.17) * (1.0 - on(t, c + 0.20, c + 0.36));
                let out = 0.50 * first + bold + 0.16 * more;
                let you = on(t, b + 1.55, b + 1.70);
                let wave = you * (1.0 - on(t, c - 0.25, c)) * on(t, b + 1.80, b + 2.0);
                if t > b + 1.55 && f.seen == 0 {
                    self.feel.seen = 1;
                    self.vy += 1.5;
                    self.head[0].v -= 2.2;
                }
                aside = s * 0.84 * out;
                // (small while he sneaks)
                y -= 0.10 * on(t, 0.0, 0.3) * (1.0 - you) + 0.05 * bold;
                face = s * 0.12 * out;
                let seeks = bold * on(t, b + 0.45, b + 0.7) * (1.0 - you);
                let way = (2.0 * PI * (t - b - 0.45) / 1.15).sin();
                lean.hips = [0.05 * out, -s * 0.17 * out, 0.0];
                lean.chest = [0.07 * out, -s * 0.26 * out, 0.0];
                lean.head = [0.05 * (1.0 - you) - 0.03 * you, -s * (0.10 * first + 0.27 * bold * (1.0 - 1.35 * wave)) + wave * (0.05 * (t * 7.0).sin() + 0.12 * (f.dice[2] - 0.5)), 0.34 * way * seeks];
                if hold > 0.3 {
                    // (his fingers drum on the edge while he waits)
                    let drum = 0.05 * (t * 16.0).sin().max(0.0) * on(t, 1.55, 1.65) * (1.0 - on(t, b - 0.25, b - 0.1));
                    hand[1 - r] = Some(([edge + s * 0.04, 1.34 + drum, 0.32], 5.0));
                    hand[r] = Some(if wave > 0.3 { (from(0.42, s * (1.26 + 0.24 * (t * 11.0).sin()), 2.30), 6.0) } else { ([edge + s * 0.07, 1.78 + drum, 0.36], 6.5) });
                }
                sole[1 - r].pitch = 0.80 * out.min(1.1);
                look = Some([self.yaw.x * 0.3 + 0.45 * way * seeks + s * 0.35 * first, 0.0]);
                self.feel.mien = u8::from(wave > 0.2);
                self.feel.wide = 0.34 * first + 0.40 * arch(t, b + 1.5, b + 2.0);
            }
            Act::Surf => {
                // sideways on it, his knees bent, looking where it goes; the board noses up, and dives, and his
                // body stays over it: his hips go the other way, his arms against it
                let (d, v) = (f.dice, 2.0 * PI);
                let w = 0.25 * (v * t / 3.3 + d[1] * 6.0).sin() + 0.10 * (v * t / 1.9 + d[2] * 6.0).sin();
                let w = w * on(t, 0.5, 1.2);
                self.feel.tip.to(w, 2.2, 0.7, dt);
                let tip = self.feel.tip.x;
                let bob = (v * t / 1.15).sin();
                let q = on(t, 0.05, 0.55);
                // (on with a hop)
                y += 0.26 * arch(t, 0.10, 0.42) - 0.20 * arch(t, 0.42, 0.75);
                for (k, o) in sole.iter_mut().enumerate() {
                    let e = [-1.0f32, 1.0][k];
                    o.up = 0.26 * arch(t, 0.10, 0.44);
                    (o.out, o.turn) = (if t > 0.12 { 0.74 } else { WIDE }, -0.55 + e * 0.22);
                    o.lift = e * 0.74 * tip.sin();
                }
                face = 0.74 * q;
                aside = -0.62 * tip * q - 0.04 * q;
                // (down into it when it dives, tall when it climbs)
                y -= (0.27 + 0.04 * bob - 0.34 * tip) * q;
                lean.hips = [0.16 * q, 0.50 * tip, 0.0];
                lean.chest = [(0.16 - 0.25 * tip + 0.03 * bob) * q, -0.95 * tip, -0.34 * q];
                lean.head = [0.02 - 0.22 * tip, 0.35 * tip + 0.04 * bob, 0.28 * q];
                hand = [-1.0f32, 1.0].map(|e| Some(([e * (1.34 - 0.06 * bob), 1.78 - e * 1.5 * tip + 0.12 * (1.0 - e) + 0.07 * (v * t / 1.15 + e).sin(), 0.30 * e], 2.6)));
                look = Some([1.05 * q, 0.10 + 0.4 * tip]);
                // (whee)
                self.feel.mien = u8::from(tip > 0.14 || self.feel.mien == 1 && tip > -0.05);
                self.feel.wide = (-0.9 * tip).clamp(0.0, 0.22);
            }
            _ => {
                self.hands.keep_time(dt);
                let p = self.hands.beat();
                // eight beats bent double, every other one; eight with the head alone, and a hand up
                let deep = ((p / 8.0 + if f.dice[1] < 0.6 { 0.0 } else { 1.0 }) as i32) % 2 == 0;
                let u = if deep { p * 0.5 } else { p }.rem_euclid(1.0);
                // (down with all his weight, up again slower)
                let bow = if u > 0.62 { ease((u - 0.62) / 0.38) } else { 1.0 - ease(u / 0.60) };
                // (not every one as deep as the last)
                let n = if deep { (p * 0.5).floor() } else { p.floor() };
                let bow = bow * (0.86 + 0.14 * (n * 2.4 + f.dice[2] * 6.3).sin());
                let legs = on(t, 0.0, 0.5);
                for (k, o) in sole.iter_mut().enumerate() {
                    let a = 0.05 + 0.26 * if (k == 0) == (s < 0.0) { 0.0 } else { 1.0 };
                    o.up = 0.12 * arch(t, a, a + 0.26);
                    (o.out, o.turn) = (if t > a { 0.66 } else { WIDE }, [-1.0, 1.0][k] * 0.34);
                }
                let sway = (PI * p * 0.25 + f.dice[3] * 6.3).sin();
                aside = 0.10 * sway;
                face = 0.16 * sway;
                if deep {
                    y -= legs * (0.10 + 0.10 * bow);
                    lean.hips = [0.02 + 0.34 * bow, 0.05 * sway, 0.0];
                    lean.chest = [-0.10 + 1.02 * bow, 0.0, 0.10 * sway];
                    lean.head = [-0.06 + 0.42 * bow, 0.06 * sway, 0.0];
                    // (a guitar that isn't there)
                    let strum = (2.0 * PI * p).sin();
                    let (ahead, low) = (0.42 * bow, 0.42 * bow);
                    let r = usize::from(s > 0.0);
                    hand[r] = Some((from(0.72 + ahead, s * 0.20, 1.18 - low + 0.17 * strum), 5.0));
                    hand[1 - r] = Some((from(0.62 + ahead, -s * (0.92 + 0.05 * strum), 1.62 - low), 4.0));
                } else {
                    y -= legs * (0.08 + 0.05 * bow);
                    lean.hips = [0.10 * bow, 0.05 * sway, 0.0];
                    lean.chest = [0.02 + 0.26 * bow, 0.05 * sway, 0.0];
                    lean.head = [-0.16 + 0.66 * bow, 0.08 * sway, 0.0];
                    let r = usize::from(s > 0.0);
                    hand[r] = Some((from(0.45, s * 1.50, 2.52 - 0.24 * bow), 4.0));
                    hand[1 - r] = Some((from(0.46, -s * 0.74, 1.10 - 0.05 * bow), 3.0));
                }
                look = Some([self.yaw.x, 0.0]);
            }
        }
        // ---- his weight goes there, on springs
        let was = self.at;
        let goal = [f.mid + aside * much, 0.0];
        self.at = plus(self.at, plus(goal, self.at, -1.0), 1.0 - (-dt / 0.07).exp());
        self.v = plus(self.v, plus([(self.at[0] - was[0]) / dt, 0.0], self.v, -1.0), 0.2);
        let o = 2.0 * PI * 4.2;
        self.vy += (o * o * (y * much - self.y) - 1.35 * o * self.vy) * dt;
        self.y += self.vy * dt;
        self.away = 0.0;
        self.yaw.to(face * much, 1.9, 0.9, dt);
        // ---- his feet: only one that is up, or on its toes, goes anywhere
        let (fw, lf) = ways(self.yaw.x);
        for (k, s) in [(0, -1.0f32), (1, 1.0)] {
            let (q, f) = (sole[k], &mut self.foot[k]);
            let to = plus(plus([self.feel.dest, 0.0], [1.0, 0.0], s * q.out), fw, q.ahead);
            let go = if q.up > 0.03 && f.high > 0.025 { 1.0 - (-dt / 0.035).exp() } else { 0.0 };
            f.at = plus(f.at, plus(to, f.at, -1.0), go);
            let round = if q.up > 0.03 || q.pitch > 0.25 { 1.0 - (-dt / 0.08).exp() } else { 0.0 };
            f.yaw += wrap(self.yaw.x + s * 0.12 + q.turn - f.yaw) * round;
            f.high += ((q.up + q.lift) * much - f.high) * (1.0 - (-dt / 0.022).exp());
            f.pitch += (q.pitch * much - f.pitch) * (1.0 - (-dt / 0.06).exp());
            (f.down, f.since, f.v) = (true, 1.0, [0.0; 2]);
        }
        let _ = lf;
        (self.on, self.t, self.runs, self.save) = (On::Both, 1.0, false, 0.0);
        self.want = [0.0; 2];
        self.hands.lean = lean.times(much);
        self.reach_for(dt, if on_it { hand } else { [None; 2] });
        let gaze = self.gaze(ask);
        self.drop.to(0.03, 3.0, 1.0, dt);
        self.upper(dt, look.unwrap_or(gaze), false);
        if matches!(f.kind, Act::Draw | Act::Inspect | Act::Peek | Act::Surf) {
            // (he leans out because he wants to: no fright in it)
            self.scare = Spring::default();
        }
        true
    }

    // ------------------------------------------------------------ in your hand

    /// You hold him by his hood, and move him this fast (his own sizes a second; up is up).
    pub fn held(&mut self, v: V2) {
        if !matches!(self.carried, Carried::Held(_)) {
            self.wall(Wall::default());
            // (it startles him)
            self.dangle = Dangle { fright: 0.9, ..Default::default() };
        }
        self.carried = Carried::Held(v);
    }

    pub(super) fn swings(&mut self, dt: f32, v: V2, ask: &Ask) {
        let mut d = self.dangle;
        // ---- his legs are a second pendulum, under the first
        d.trail.to((-v[0] * 0.030).clamp(-0.62, 0.62) + 0.035 * (self.clock * 2.1).sin(), 1.15, 0.17, dt);
        d.trail.x = d.trail.x.clamp(-0.85, 0.85);
        d.bounce.to((-v[1] * 0.022).clamp(-0.07, 0.50), 1.7, 0.24, dt);
        d.bounce.x = d.bounce.x.clamp(-0.09, 0.62);
        // ---- he is frightened when he is swung about, and gets used to it
        let fast = ((v[0].hypot(v[1]) - 16.0) / 22.0).clamp(0.0, 1.0);
        d.fright = (d.fright - 0.55 * dt).max(fast).max(0.0);
        d.calm = if d.fright > 0.1 { 0.0 } else { d.calm + dt };
        self.dangle = d;
        let wild = ease(d.fright * 1.5);
        // (and after a while he has had enough)
        let fed_up = self.fed_up();
        let gaze = self.gaze(ask);
        self.away = 0.0;
        self.yaw.to(0.26 * (self.clock * 0.95).sin() - 0.25 * d.trail.x, 1.1, 0.8, dt);
        let o = 2.0 * PI * 2.6;
        self.vy += (o * o * (0.03 - self.y) - 0.7 * o * self.vy) * dt;
        self.y += self.vy * dt;
        self.v = [0.0; 2];
        let (fw, lf) = ways(self.yaw.x);
        for (k, s) in [(0, -1.0f32), (1, 1.0)] {
            // runs in the air at first; then they only hang, and swing a little against each other
            let run = (self.clock * 13.0 + k as f32 * PI).sin();
            let calm = (self.clock * 2.7 + k as f32 * 2.2).sin();
            let f = &mut self.foot[k];
            let to = plus(plus([self.at[0] + d.trail.x * (0.92 + 0.10 * s * d.trail.v.signum()), 0.0], lf, s * (0.25 + 0.05 * wild)), fw, 0.40 * run * wild + (0.07 * calm + 0.03) * (1.0 - wild));
            let r = 1.0 - (-dt / 0.05).exp();
            f.at = plus(f.at, plus(to, f.at, -1.0), r);
            let up = -0.05 + d.bounce.x + 0.24 * d.trail.x.abs() + 0.20 * run.max(0.0) * wild + 0.03 * calm.max(0.0);
            f.high += (up - f.high) * r;
            f.pitch += (0.62 + 0.35 * run * wild + 0.10 * calm - f.pitch) * r;
            f.yaw += wrap(self.yaw.x + s * 0.10 - f.yaw) * r;
            (f.down, f.since, f.v) = (true, 1.0, [0.0; 2]);
        }
        let l = d.trail.x;
        self.hands.lean = Lean { low: 0.0, hips: [0.05 + 0.10 * d.bounce.x, 0.34 * l, 0.0], chest: [-0.03, 0.20 * l, 0.0], head: [0.09 * (1.0 - wild), -0.10 * l, if fed_up { 0.30 } else { 0.0 }] };
        // his paws hang bent before him; frightened, his arms fly out; fed up, he folds them
        let from = |f: f32, l: f32, up: f32| [fw[0] * f + lf[0] * l, up, fw[1] * f + lf[1] * l];
        let hand: [Goal; 2] = std::array::from_fn(|k| {
            let s = [-1.0f32, 1.0][k];
            let w = (self.clock * 2.3 + k as f32 * 1.7).sin();
            if wild > 0.55 {
                let f = (self.clock * 14.0 + k as f32 * 2.4).sin();
                Some((from(0.25 + 0.15 * f, s * 1.22, 1.95 + 0.30 * f), 5.0))
            } else if fed_up {
                Some((from(0.84 + 0.10 * s, -s * 0.44, 1.56 + 0.08 * s), 2.4))
            } else {
                let p = from(0.70, s * 0.34, 1.50 + 0.03 * w + 0.4 * d.bounce.x);
                Some(([p[0] + 0.45 * l, p[1], p[2]], 1.7))
            }
        });
        self.reach_for(dt, hand);
        self.drop.to(0.0, 4.0, 1.0, dt);
        self.upper(dt, gaze, false);
        self.scare.x = self.scare.x.max(d.fright.min(1.0) * 0.9);
    }

    /// Held up for so long that he folds his arms.
    pub(super) fn fed_up(&self) -> bool {
        matches!(self.carried, Carried::Held(_)) && self.dangle.calm > 4.0
    }
}
