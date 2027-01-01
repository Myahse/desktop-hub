//! Moving by balance instead of by film: nothing here is a recorded or posed move.
//! He is a tall weight on small feet. Every instant it is worked out where he is about to fall, and the
//! next foot goes where it catches him and leaves him going as fast as he wants to. A push, a turn, a
//! sudden stop are all the same thing: another place to step. Hips, chest, arms, head and ears are
//! springs that this pulls along, so none of it comes twice the same.
//! (What looks natural was measured on real animators' walks and runs: how far the hips drop, when the
//! heel leaves, how much the chest turns against the hips.)

use crate::body::{add, along, bend, len, sub, Rig};
use crate::figure::{Joint, Turn, FEET};
use std::f32::consts::{FRAC_PI_2, PI};

#[path = "live_walk.rs"]
mod walk;
#[path = "live_fall.rs"]
mod fall;
#[path = "live_app.rs"]
mod app;
#[path = "live_act.rs"]
mod act;
#[path = "live_feel.rs"]
mod feel;
#[path = "live_gait.rs"]
mod gait;
pub use gait::Mood;
use gait::{Gait, Habit};
pub use act::{heave, Act, Wall, DANGLE, HIGH};
use act::Hands;
use app::Carried;
use feel::{Dangle, Feel};
use fall::Down;
use walk::Walk;

type V2 = [f32; 2];

/// how fast a weight this high tips over (1/s)
const TIP: f32 = 3.3;
const G: f32 = 14.0;
/// half the way between his feet
const WIDE: f32 = 0.37;
/// the same while he walks
const LINE: f32 = 0.22;
/// from the ankle to the toes he rolls over, and to the heel
const TOE: f32 = 0.40;
const HEEL: f32 = 0.22;
pub const WALK: f32 = 2.35;
/// a step of a walk takes this long
const STEP: f32 = 0.35;
pub const RUN: f32 = 3.6;
/// a step on the run: on the foot, and in the air
const ON: f32 = 0.20;
const OFF: f32 = 0.22;

fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(2.0 * PI) - PI
}
/// ahead and to his left, for one who looks this way (x on the screen, z towards you)
fn ways(yaw: f32) -> (V2, V2) {
    let (s, c) = yaw.sin_cos();
    ([s, c], [c, -s])
}
fn dot(a: V2, b: V2) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}
fn plus(a: V2, b: V2, k: f32) -> V2 {
    [a[0] + b[0] * k, a[1] + b[1] * k]
}

#[derive(Clone, Copy, Default)]
struct Spring {
    x: f32,
    v: f32,
}
impl Spring {
    /// `hz`: how quick, `soft`: 1 arrives without going past
    fn to(&mut self, goal: f32, hz: f32, soft: f32, dt: f32) {
        let w = 2.0 * PI * hz;
        self.v += (w * w * (goal - self.x) - 2.0 * soft * w * self.v) * dt;
        self.x += self.v * dt;
    }
}

/// What he wants now.
#[derive(Clone, Copy, Default)]
pub struct Ask {
    /// go there (x)
    pub to: Option<f32>,
    pub run: bool,
    /// look at this (x, and y above the ground)
    pub look: Option<V2>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum On {
    Both,
    One(usize),
    /// between two steps of a run; that foot comes next
    Air(usize),
    /// a jump: getting low, pushing off, up in the air
    Low,
    Push,
    Up,
}

#[derive(Clone, Copy, Default)]
struct Foot {
    at: V2,
    v: V2,
    high: f32,
    yaw: f32,
    pitch: f32,
    down: bool,
    /// on its way: how long already, and for how long in all
    gone: f32,
    whole: f32,
    /// its pitch as it left, and how long ago it came down
    left: f32,
    since: f32,
}

pub struct Live {
    /// his weight: place, speed (x, z), height over standing
    pub at: V2,
    pub v: V2,
    pub y: f32,
    vy: f32,
    want: V2,
    on: On,
    /// how long like this, and this step
    t: f32,
    step: f32,
    next: usize,
    /// about to lift that foot: his weight goes over to the other one first
    lead: Option<(usize, f32)>,
    there: bool,
    /// runs (only once he is quick enough for it: before that he takes quick steps)
    runs: bool,
    /// running out a push, for this long still; and how this step differs from the last
    save: f32,
    quirk: f32,
    caught: u32,
    /// how often he has just put his feet right: each time he minds it less
    fuss: f32,
    foot: [Foot; 2],
    /// the way his body goes
    yaw: Spring,
    away: f32,
    slow: V2,
    was: V2,
    pull: V2,
    // his upper body, against the way he goes: nod, tilt, turn
    hips: [Spring; 3],
    chest: [Spring; 3],
    head: [Spring; 3],
    eyes: [Spring; 2],
    /// forward, out, elbow
    arm: [[Spring; 3]; 2],
    ear: [[Spring; 2]; 2],
    cord: [Spring; 2],
    scare: Spring,
    /// where his weight rests while he stands, and until when
    rest: (f32, f32),
    glance: (V2, f32),
    blink: f32,
    pub clock: f32,
    rng: u32,
    jump: Option<f32>,
    /// he fell
    down: Option<Down>,
    /// 1 as long as he lies, in between when he gets up
    lie: Spring,
    /// just up again: shakes it off, for this long still
    shake: f32,
    /// turned to you a little while he goes his way
    open: Spring,
    /// how much his hips come down to let his legs reach (not while he lies)
    reach: Spring,
    /// his hips come down this far, so that his legs reach
    drop: Spring,
    /// how much his body gives with the bounce, a little late
    give: Spring,
    /// the way his body was turned an instant ago
    round: f32,
    /// his walk, and how long he still catches himself after a push before he goes back to it
    walk: Walk,
    /// how he feels, what that makes of his walk, and what he does when nothing is going on (live_gait.rs)
    mood: Mood,
    gait: Gait,
    habit: Habit,
    free: bool,
    shoved: f32,
    turns: bool,
    /// moved by the desktop: how, and how far his own height is above where he is drawn
    carried: Carried,
    lift: f32,
    /// what his hands are at (live_act.rs)
    hands: Hands,
    /// what has hold of all of him (live_feel.rs), and how he hangs in your hand
    feel: Feel,
    dangle: Dangle,
    /// he stays between these
    pub floor: V2,
}

impl Live {
    pub fn new(x: f32, seed: u32) -> Live {
        let foot = [-1.0f32, 1.0].map(|s| Foot { at: [x + s * WIDE, 0.0], down: true, since: 9.0, ..Default::default() });
        Live {
            at: [x, 0.0],
            v: [0.0; 2],
            y: 0.0,
            vy: 0.0,
            want: [0.0; 2],
            on: On::Both,
            t: 1.0,
            step: 0.4,
            next: 0,
            lead: None,
            there: true,
            runs: false,
            save: 0.0,
            quirk: 0.0,
            caught: 0,
            fuss: 0.0,
            foot,
            yaw: Spring::default(),
            away: 0.0,
            slow: [0.0; 2],
            was: [0.0; 2],
            pull: [0.0; 2],
            hips: Default::default(),
            chest: Default::default(),
            head: Default::default(),
            eyes: Default::default(),
            arm: Default::default(),
            ear: Default::default(),
            cord: Default::default(),
            scare: Spring::default(),
            rest: (0.3, 2.0),
            glance: ([0.0; 2], 1.0),
            blink: 1.0,
            clock: 0.0,
            rng: seed | 1,
            jump: None,
            down: None,
            lie: Spring::default(),
            shake: 0.0,
            open: Spring::default(),
            reach: Spring { x: 1.0, v: 0.0 },
            drop: Spring::default(),
            give: Spring::default(),
            round: 0.0,
            walk: Walk::default(),
            mood: Mood::Plain,
            gait: Gait::default(),
            habit: Habit::default(),
            free: false,
            shoved: 0.0,
            turns: false,
            carried: Carried::No,
            lift: 0.0,
            hands: Hands::default(),
            feel: Feel::default(),
            dangle: Dangle::default(),
            floor: [-1e6, 1e6],
        }
    }

    fn rand(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng >> 8) as f32 / (1u32 << 24) as f32
    }

    /// Something hits him: how much faster he goes for it (x, z). High up it bends him over, too.
    /// Too hard, and he falls.
    pub fn push(&mut self, by: V2, high: f32) {
        let hard = len([by[0], by[1], 0.0]);
        if self.down.is_some() {
            // (he lies already: it only shoves him)
            self.v = plus(self.v, by, 0.35);
            self.scare.v += hard * 3.0;
            return;
        }
        self.v = plus(self.v, by, 1.0);
        self.shoved = 0.5 + 0.5 * hard;
        let (f, l) = ways(self.yaw.x);
        let (a, b) = (dot(by, f), dot(by, l));
        for (part, k) in [(&mut self.hips, 0.5), (&mut self.chest, 1.8), (&mut self.head, -1.6)] {
            part[0].v += a * k * high;
            part[1].v -= b * k * high;
        }
        self.scare.v += len([by[0], by[1], 0.0]) * 7.0;
        for (k, s) in [(0, -1.0), (1, 1.0)] {
            self.arm[k][0].v += a * -2.5;
            self.arm[k][1].v += b * s * -2.5 + 2.0;
        }
        self.vy -= 0.25 * hard;
        if hard > 2.8 {
            self.fall(by);
        }
    }

    /// Jump, this high.
    pub fn jump(&mut self, high: f32) {
        self.jump = Some(high);
    }

    /// the way he is turned (0 to you, to his left up)
    pub fn facing(&self) -> f32 {
        self.yaw.x
    }
    pub fn in_air(&self) -> bool {
        matches!(self.on, On::Up | On::Air(_))
    }
    /// how much he struggles to stay up, 0 to 1 and more
    pub fn scared(&self) -> f32 {
        self.scare.x.max(0.0)
    }

    pub fn update(&mut self, dt: f32, ask: &Ask) {
        let n = (dt / 0.004).ceil().clamp(1.0, 25.0);
        let h = (dt / n).min(0.004);
        for _ in 0..n as usize {
            self.tick(h, ask);
        }
    }

    /// where he would tip over to, left alone
    fn falls(&self) -> V2 {
        plus(self.at, self.v, 1.0 / TIP)
    }

    /// how far outside the ground he stands on he would fall: ahead and to his left (0 between his feet)
    fn outside(&self) -> V2 {
        let (fw, lf) = ways(self.yaw.x);
        let (a, b) = (self.foot[0].at, self.foot[1].at);
        let (c, ab) = (self.falls(), plus(b, a, -1.0));
        let q = (dot(plus(c, a, -1.0), ab) / dot(ab, ab).max(0.01)).clamp(0.0, 1.0);
        let off = plus(c, plus(a, ab, q), -1.0);
        [dot(off, fw), dot(off, lf)]
    }

    fn tick(&mut self, dt: f32, ask: &Ask) {
        self.clock += dt;
        self.t += dt;
        self.save -= dt;
        self.shoved -= dt;
        self.fuss = (self.fuss - 0.12 * dt).max(0.0);
        self.shake = (self.shake - dt).max(0.0);
        self.gaits(dt);
        if self.carry_on(dt, ask) {
            self.feel = Feel::default();
            return;
        }
        if self.down.is_some() {
            self.feel = Feel::default();
            self.tumble(dt, ask);
            return;
        }
        if self.feels(dt, ask) || self.jig(dt, ask) {
            return;
        }
        self.lie.to(0.0, 2.6, 1.0, dt);
        self.reach.to(1.0, 3.0, 1.0, dt);
        // ---- how fast he wants to go: as fast as he can still stop
        // (measured from where he would come to rest if he braked now)
        let far = ask.to.map_or(0.0, |x| x.clamp(self.floor[0] + 0.5, self.floor[1] - 0.5) - self.at[0] - self.v[0] * 0.5 / TIP);
        // there is there: he doesn't turn back for a step too many
        self.there = if self.there { far.abs() < 0.8 } else { far.abs() < 0.12 || far * self.want[0] < -0.02 && far.abs() < 0.5 };
        let top = if ask.run { RUN } else { WALK };
        let brake = if ask.run { 2.3 } else { 1.9 };
        let go = if self.there { 0.0 } else { far.signum() * top.min((2.0 * brake * (far.abs() - 0.06).max(0.0)).sqrt()) };
        // still carried the other way: he brakes first, facing that way, and turns when he has nearly stopped
        let against = go != 0.0 && self.v[0] * go.signum() < -0.75;
        let go = if against { 0.0 } else { go };
        // (turned the wrong way he first comes round, nearly on the spot)
        let faces = (self.yaw.x * go.signum() - 0.15).sin().max(0.0);
        let go = if go == 0.0 { 0.0 } else { go.signum() * go.abs().min(0.30 + 4.0 * faces) };
        let most = if go.abs() > self.want[0].abs() { if ask.run { 5.5 } else { 3.6 } } else if against { 7.4 } else if ask.run { 9.0 } else { 5.0 } * dt;
        self.want[0] += (go - self.want[0]).clamp(-most, most);
        let going = self.want[0].abs() > 0.14;
        // (on the way he drifts back to his line, he doesn't dart there)
        let most = if going { 0.18 + 0.6 * (self.at[1].abs() - 0.4).clamp(0.0, 1.0) } else { 0.4 };
        self.want[1] = (-1.1 * self.at[1]).clamp(-most, most);
        let quick = self.v[0] * self.want[0].signum();
        if !matches!(self.on, On::Air(_)) {
            self.runs = self.want[0].abs() > if self.runs { 1.9 } else { 2.6 } && quick > if self.runs { 1.4 } else { 2.0 };
        }
        let running = self.runs;
        self.turns = against;
        let strolls = self.strolls(going);
        self.walk.on &= strolls;

        // ---- the way he turns to: where he goes, or to what is too far aside to look at
        let gaze = self.gaze(ask);
        let to = if strolls && self.walk.halt.is_some() {
            // (the last two steps bring him round to you)
            gaze[0].clamp(-0.45, 0.45)
        } else if against {
            self.away
        } else if going && go != 0.0 {
            go.signum() * (FRAC_PI_2 - 0.06)
        } else if self.on == On::Up {
            self.away * (1.0 - 5.0 * dt)
        } else if self.on != On::Both || self.t < 0.25 || self.save > 0.0 {
            // (first he stands, then he turns)
            self.away
        } else {
            let off = wrap(gaze[0] - self.away);
            if off.abs() > 0.75 {
                gaze[0] * 0.75
            } else if self.away.abs() > 1.2 {
                self.away * 0.3
            } else {
                self.away
            }
        };
        self.away = to;
        // standing, he turns only as far as his feet let him, then puts one round
        let to = if going || strolls || self.save > 0.0 || self.in_air() {
            to
        } else {
            let (a, b) = match self.on {
                On::One(k) => (self.foot[k].yaw, 0.95),
                _ => ((self.foot[0].yaw + self.foot[1].yaw) * 0.5, 0.62),
            };
            a + (to - a).clamp(-b, b)
        };
        self.yaw.to(to, if self.save > 0.0 { 2.4 } else if running { 1.25 } else if strolls { 1.15 } else { 0.95 }, 1.0, dt);
        if strolls {
            self.stroll(dt, ask, go, gaze);
            return;
        }
        let (fw, lf) = ways(self.yaw.x);

        // ---- the ground under him pushes his weight about
        let c = self.falls();
        let mid = [(self.foot[0].at[0] + self.foot[1].at[0]) * 0.5, (self.foot[0].at[1] + self.foot[1].at[1]) * 0.5];
        let mut under = None;
        match self.on {
            On::Both | On::Low | On::Push => {
                // (stands more on one leg, changes over now and then, and is never quite still)
                if self.clock > self.rest.1 {
                    let r = self.rand();
                    self.rest = (-self.rest.0.signum() * (0.15 + 0.5 * r), self.clock + 2.5 + 5.0 * self.rand());
                }
                let calm = if self.on == On::Both && !going { ease(self.t / 1.2) } else { 0.0 };
                let sway = 0.035 * (self.clock * 0.83).sin() + 0.022 * (self.clock * 1.37 + 1.0).sin();
                let a = plus(plus(mid, lf, calm * (self.rest.0 * WIDE + sway)), fw, 0.05 + 0.02 * (self.clock * 0.61).sin());
                // steers with the soles, as far as they reach
                let q = plus(plus(c, c, 0.55), a, -0.55);
                let q = match self.lead {
                    // (over the other foot altogether, when he only wants to put this one elsewhere)
                    Some((k, _)) if !going => {
                        let a = plus(self.foot[1 - k].at, lf, if k == 0 { -0.05 } else { 0.05 });
                        let a = plus(a, fw, 0.04);
                        plus(plus(c, c, 1.1), a, -1.1)
                    }
                    Some((k, _)) if self.on == On::Both => plus(plus(mid, lf, if k == 0 { -0.5 } else { 0.5 }), fw, -0.05),
                    _ => q,
                };
                let d = plus(q, mid, -1.0);
                let half = (dot(plus(self.foot[1].at, self.foot[0].at, -1.0), lf) * 0.5).abs() + 0.14;
                let deep = (dot(plus(self.foot[1].at, self.foot[0].at, -1.0), fw) * 0.5).abs();
                let q = plus(plus(mid, lf, dot(d, lf).clamp(-half, half)), fw, dot(d, fw).clamp(-HEEL - deep, TOE - 0.06 + deep));
                under = Some(q);
            }
            On::One(k) => {
                let f = &self.foot[k];
                let (a, _) = ways(f.yaw);
                // (rolls from heel to toe while he goes over it)
                let over = (dot(plus(self.at, f.at, -1.0), a) * 0.25).clamp(-0.10, 0.16);
                under = Some(if going {
                    plus(f.at, a, over)
                } else {
                    // (stands on it, as long as its sole can hold him)
                    let d = plus(c, plus(f.at, a, 0.04), -1.0);
                    let l = [a[1], -a[0]];
                    plus(plus(f.at, a, (0.04 + 1.6 * dot(d, a)).clamp(-HEEL + 0.03, TOE - 0.06)), l, (1.6 * dot(d, l)).clamp(-0.11, 0.11))
                });
            }
            On::Air(_) | On::Up => {}
        }
        if let Some(p) = under {
            for i in 0..2 {
                self.v[i] += TIP * TIP * (self.at[i] - p[i]) * dt;
            }
        }
        if !going && !self.in_air() {
            // (what his arms and back take up)
            // (the more so the longer he fidgets: he braces himself)
            let k = 1.3 + 2.2 * self.fuss;
            self.v = self.v.map(|v| v * (1.0 - k * dt));
        }
        // nobody falls further than he can step: what is too much his whole body takes up
        if !self.in_air() {
            let c = self.falls();
            let near = |k: usize| len([c[0] - self.foot[k].at[0], c[1] - self.foot[k].at[1], 0.0]);
            let k = match self.on {
                On::One(k) => k,
                _ => usize::from(near(1) < near(0)),
            };
            let most = if going { 0.95 + 0.42 * self.v[0].abs().min(3.9) } else { 1.10 };
            if near(k) > most + 0.75 {
                self.fall(self.v);
                return;
            }
            if near(k) > most {
                let q = plus(self.foot[k].at, plus(c, self.foot[k].at, -1.0), most / near(k));
                let v = plus([0.0; 2], plus(q, self.at, -1.0), TIP);
                let d = plus(v, self.v, -1.0);
                self.v = plus(self.v, d, (22.0 * dt).min(32.0 * dt / len([d[0], d[1], 0.0]).max(0.01)));
                self.caught += 1;
            }
        }
        // (at the edge he throws himself back)
        for (e, w) in [(self.floor[0], -1.0), (self.floor[1], 1.0)] {
            let over = (self.at[0] + self.v[0] * 0.12 - e) * w + 0.42;
            if over > 0.0 && self.v[0] * w > 0.0 {
                self.v[0] *= 1.0 - (over * 40.0 * dt).min(0.09);
                self.scare.v += 6.0 * dt;
            }
        }
        self.at = plus(self.at, self.v, dt);
        // (nor does he wander off towards you or into the screen)
        let over = self.at[1].abs() - 0.9;
        if over > 0.0 && self.at[1] * self.v[1] > 0.0 {
            self.v[1] *= 1.0 - (over * 8.0 * dt).min(0.05);
        }
        let x = self.at[0].clamp(self.floor[0] + 0.12, self.floor[1] - 0.12);
        if x != self.at[0] {
            self.at[0] = x;
            self.v[0] *= 1.0 - 20.0 * dt;
        }

        // ---- up and down: legs are springs
        let speed = len([self.v[0], self.v[1], 0.0]);
        match self.on {
            // (the toes finish the push in the first instants)
            On::Air(_) if self.t < 0.06 && self.vy < G * (OFF * 0.5 - self.t) => {
                self.vy += (G * (OFF * 0.5 - self.t) - self.vy) * dt / (0.07 - self.t);
            }
            On::Air(_) | On::Up => self.vy -= G * dt,
            On::Push => self.vy += (self.jump_speed().powi(2) / (2.0 * 0.50)) * dt,
            On::Low => {
                let w = 2.0 * PI * 1.9;
                self.vy += (w * w * (-0.50 - self.y) - 2.0 * 0.9 * w * self.vy) * dt;
            }
            On::One(k) if going && !running => {
                // low when he has just come down on it, high as he goes over it
                let o = &self.foot[1 - k];
                let q = (o.gone / o.whole.max(0.05)).min(1.2);
                let far = (speed / WALK).min(1.0);
                let goal = -0.01 - 0.105 * far * (2.0 * PI * (q - 0.16)).cos() - 0.03 * (1.0 - far);
                let w = 2.0 * PI * 4.2;
                self.vy += (w * w * (goal - self.y) - 1.7 * w * self.vy) * dt;
            }
            On::One(_) if running && self.t > 0.55 * ON => {
                // the leg pushes him off, a little more in every instant until he flies
                self.vy += (G * OFF * 0.5 - self.vy) * dt / (ON - self.t).max(0.035);
            }
            On::One(_) if running && self.vy.abs() + self.y.abs() > 0.02 => {
                let w = PI / ON;
                self.vy += -w * w * self.y * dt;
            }
            _ => {
                let (w, z) = if self.y < -0.12 { (2.0 * PI * 1.7, 0.62) } else { (2.0 * PI * 2.4, 0.42) };
                let low = -0.03 - 0.05 * self.scare.x.clamp(0.0, 1.5) - 0.02 * speed.min(2.0);
                self.walk.rests -= dt;
                self.walk.dip.to(if self.walk.rests > 0.0 { -0.11 } else { 0.0 }, 3.0, 0.8, dt);
                let low = low + self.walk.dip.x;
                self.vy += (w * w * (low - self.y) - 2.0 * z * w * self.vy) * dt;
            }
        }
        self.y += self.vy * dt;
        if !self.in_air() {
            if self.y < -0.62 {
                self.y = -0.62;
                self.vy = self.vy.max(0.0);
            }
            // (his legs are no longer than that)
            if self.y > 0.10 {
                self.vy -= (self.y - 0.10) * 900.0 * dt + self.vy.max(0.0) * 14.0 * dt;
            }
        }

        if let (On::One(o), true) = (self.on, !going || !running) {
            // still falling after that step: he goes on running it out, facing the way he falls
            let d = plus(self.falls(), self.foot[o].at, -1.0);
            if len([d[0], d[1], 0.0]) > if going { 0.72 } else { 0.55 } && len([self.v[0], self.v[1], 0.0]) > 1.05 {
                self.save = self.save.max(0.35);
                let to = self.v[0].atan2(self.v[1]);
                let turn = wrap(to - self.yaw.x);
                // (nearly straight back: he backs up instead)
                if turn.abs() < 2.4 && !going {
                    self.away = (self.yaw.x + turn.clamp(-1.5, 1.5)).clamp(-1.7, 1.7);
                }
            }
        }
        // ---- a step ends when he tips over to the other side as fast as he should, not by the clock
        if let (On::One(o), false) = (self.on, running) {
            let k = 1 - o;
            if !self.foot[k].down {
                let s = if k == 0 { -1.0 } else { 1.0 };
                let (d, u) = (dot(plus(self.at, self.foot[o].at, -1.0), lf) * s, dot(self.v, lf) * s / TIP);
                let v = (LINE * (TIP * STEP * 0.5).tanh() * 1.05 + if going { s * dot(self.want, lf) / TIP } else { 0.0 }).max(0.05);
                let (a, b) = ((d + u) * 0.5, (d - u) * 0.5);
                let f_gone = self.foot[k].gone;
                let r = if a < 0.004 {
                    (0.30 - f_gone).max(0.0)
                } else if u >= v {
                    0.0
                } else {
                    let y = (v + (v * v + 4.0 * a * b).max(0.0).sqrt()) / (2.0 * a);
                    y.max(1.0).ln() / TIP
                };
                let f = &mut self.foot[k];
                let whole = (f.gone + r).clamp(if self.save > 0.0 { 0.19 } else { 0.24 }, 0.62).max(f.gone);
                f.whole += (whole - f.whole).clamp(-3.0 * dt, 3.0 * dt);
            }
        }
        // ---- the next thing his feet do
        let c = self.falls();
        match self.on {
            On::Both => {
                let d = plus(c, mid, -1.0);
                let half = (dot(plus(self.foot[1].at, self.foot[0].at, -1.0), lf) * 0.5).abs();
                let out = self.outside();
                let falling = out[1].abs() > 0.08 || out[0] > TOE - 0.05 || out[0] < -HEEL + 0.02;
                // (after a few of those he leaves them where they are for a while)
                let (fine, tired) = (1.0 + self.fuss, self.fuss > 0.4);
                let askew = (0..2).any(|k| wrap(self.foot[k].yaw - self.yaw.x).abs() > if tired { 1.2 } else { 0.42 * fine }) || (half - WIDE).abs() > if tired { 0.34 } else { (0.16 * fine).min(0.25) } || dot(plus(self.foot[1].at, self.foot[0].at, -1.0), fw).abs() > if tired { 0.80 } else { (0.34 * fine).min(0.55) };
                if let (Some(_), true) = (self.jump, !falling && speed < 0.5) {
                    self.on = On::Low;
                    self.t = 0.0;
                } else if falling || self.t > 0.10 && (going || askew && self.t > if (to - self.yaw.x).abs() > 0.3 { 0.18 } else { 0.25 }) {
                    // the foot he falls towards; else the one that is behind, or most askew
                    let aside = dot(d, lf);
                    let k = if falling && aside.abs() > half {
                        // hit from the side: stands on the outer foot, turns that way and brings the other one round
                        if !going && len([self.v[0], self.v[1], 0.0]) > 0.9 {
                            self.save = 0.9;
                            let to = (d[0] + 0.3 * self.v[0]).atan2(d[1] + 0.3 * self.v[1]);
                            self.away = (self.yaw.x + wrap(to - self.yaw.x).clamp(-1.5, 1.5)).clamp(-1.7, 1.7);
                        }
                        usize::from(aside < 0.0)
                    } else if falling && aside.abs() > 0.22 {
                        usize::from(aside > 0.0)
                    } else if going {
                        let ahead = |k: usize| dot(self.foot[k].at, fw);
                        if (ahead(0) - ahead(1)).abs() > 0.08 { usize::from(ahead(1) < ahead(0)) } else { usize::from(self.want[0] * lf[0] > 0.0) }
                    } else {
                        let off = |k: usize| wrap(self.foot[k].yaw - self.yaw.x).abs();
                        if (off(0) - off(1)).abs() > 0.05 { usize::from(off(1) > off(0)) } else { self.next }
                    };
                    // (no time to get ready when he falls)
                    let (k, since) = if falling { (k, 9.0) } else { let l = self.lead.unwrap_or((k, 0.0)); (l.0, l.1 + dt) };
                    self.lead = Some((k, since));
                    let s = if k == 0 { -1.0 } else { 1.0 };
                    let over = dot(plus(self.foot[1 - k].at, c, -1.0), lf) * -s;
                    let there = if going { over < 0.17 } else { over < 0.13 && dot(plus(self.foot[1 - k].at, c, -1.0), fw).abs() < 0.16 };
                    if falling || there || since > 0.9 {
                        self.lead = None;
                        if !going {
                            self.fuss = (self.fuss + if falling { 0.15 } else { 0.30 }).min(1.0);
                        }
                        self.lift(k, if falling { 0.25 } else if going { STEP } else { 0.38 });
                        self.on = On::One(1 - k);
                        self.t = 0.0;
                    }
                } else {
                    self.lead = None;
                }
            }
            On::One(k) => {
                if running && self.t >= ON {
                    let o = 1 - k;
                    self.lift(k, OFF * 2.0 + ON);
                    let f = &mut self.foot[o];
                    f.whole = f.gone + OFF;
                    self.on = On::Air(o);
                    self.t = 0.0;
                } else if !self.foot[1 - k].down && self.foot[1 - k].gone >= self.foot[1 - k].whole {
                    self.land(1 - k, going, k);
                }
            }
            On::Air(k) => {
                if self.t > 0.06 && self.y <= 0.0 && self.vy < 0.0 {
                    self.land(k, going, 1 - k);
                }
            }
            On::Low => {
                if self.t > 0.34 {
                    self.on = On::Push;
                    self.t = 0.0;
                    self.vy = 0.0;
                }
            }
            On::Push => {
                // (off to where he was going)
                self.v[0] += self.want[0].clamp(-1.5, 1.5) * 9.0 * dt;
                if self.y >= 0.05 {
                    self.vy = self.jump_speed();
                    self.on = On::Up;
                    self.t = 0.0;
                    self.jump = None;
                    for f in &mut self.foot {
                        f.down = false;
                        f.left = 0.75;
                        f.gone = 0.0;
                    }
                }
            }
            On::Up => {
                if self.y <= 0.0 && self.vy < 0.0 {
                    self.on = On::Both;
                    self.t = 0.0;
                    for f in &mut self.foot {
                        f.down = true;
                        f.high = 0.0;
                        f.since = 0.0;
                        f.v = [0.0; 2];
                    }
                }
            }
        }
        self.feet(dt, going, running);
        self.reaches(dt);
        self.upper(dt, gaze, running);
    }

    fn jump_speed(&self) -> f32 {
        (2.0 * G * self.jump.unwrap_or(1.0)).sqrt()
    }

    fn lift(&mut self, k: usize, whole: f32) {
        // (no step is quite like the last)
        let r = 0.96 + 0.08 * self.rand();
        self.quirk = self.rand() * 2.0 - 1.0;
        let f = &mut self.foot[k];
        f.down = false;
        f.gone = 0.0;
        f.whole = whole * r;
        f.left = f.pitch;
        f.v = [0.0; 2];
        self.next = 1 - k;
    }

    fn land(&mut self, k: usize, going: bool, other: usize) {
        let speed = len([self.v[0], self.v[1], 0.0]);
        let running = self.runs;
        let f = &mut self.foot[k];
        f.down = true;
        f.v = [0.0; 2];
        f.high = 0.0;
        f.since = 0.0;
        if !matches!(self.on, On::Air(_)) {
            self.vy -= if going { 0.10 } else { 0.25 + 0.30 * speed.min(1.6) };
        }
        self.t = 0.0;
        let out = self.outside();
        let still = !going && self.foot[other].down | (speed < 0.9) && out[0] < TOE - 0.08 && out[0] > -HEEL + 0.04 && out[1].abs() < 0.07;
        if still && !matches!(self.on, On::Air(_)) {
            self.on = On::Both;
            return;
        }
        let quick = ((speed - WALK) * 0.08).clamp(0.0, 0.08) + 0.05 * self.scare.x.clamp(0.0, 1.5);
        self.on = On::One(k);
        if self.foot[other].down {
            self.lift(other, if running { ON + OFF } else if going { STEP - quick } else { 0.38 - quick });
        } else if !running {
            // out of a run: the other comes down next
            let f = &mut self.foot[other];
            f.whole = f.gone + 0.26;
        }
    }

    /// Where a foot has to come down, `r` from now, so that the step after it leaves him with the speed he wants.
    fn place(&self, k: usize, r: f32, running: bool) -> V2 {
        let s = if k == 0 { -1.0 } else { 1.0 };
        let (fw, lf) = ways(self.yaw.x);
        let (mut c, mut v) = (self.at, self.v);
        let mut r = r;
        if let On::One(o) = self.on {
            let on = if running { (ON - self.t).max(0.0).min(r) } else { r };
            let p = self.foot[o].at;
            let (ch, sh) = ((TIP * on).cosh(), (TIP * on).sinh());
            for i in 0..2 {
                let d = c[i] - p[i];
                c[i] = p[i] + d * ch + v[i] / TIP * sh;
                v[i] = d * TIP * sh + v[i] * ch;
            }
            r -= on;
        }
        c = plus(c, v, r);
        let going = self.want[0].abs() > 0.14;
        let next = if running { ON } else if going { STEP + 0.07 } else { 0.38 };
        let (ch, sh) = ((TIP * next).cosh(), (TIP * next).sinh());
        let wide = if running { WIDE * 0.5 } else { LINE };
        // (going, his weight swings from foot to foot; coming to rest it does not)
        let swing = if going { TIP * wide * (TIP * next * 0.5).tanh() } else { 0.0 };
        // (walking he gets quicker step by step)
        let ahead = if running { self.want[0] } else { self.want[0].clamp(v[0] - if v[0] > 0.0 { 1.7 } else { 0.9 }, v[0] + if v[0] < 0.0 { 1.7 } else { 0.9 }).clamp(-2.7, 2.7) };
        let mut want = plus([ahead, self.want[1]], lf, -s * swing);
        if !going {
            want = plus([0.0; 2], self.want, 0.5);
        }
        let mut p: V2 = std::array::from_fn(|i| c[i] + (v[i] * ch - want[i]) / (TIP * sh));
        if !going {
            // to rest: so that what he falls to lies between his feet
            let q = plus(c, v, 1.0 / TIP);
            let o = self.foot[1 - k].at;
            let d = plus(q, o, -1.0);
            if let On::One(o) = self.on {
                let a = plus(self.falls(), self.foot[o].at, -1.0);
                if dot(a, lf).abs() < 0.17 && dot(a, fw) < TOE - 0.08 && dot(a, fw) > -HEEL + 0.03 {
                    return plus(self.foot[o].at, lf, s * 2.0 * WIDE);
                }
            }
            p = plus(plus(q, fw, dot(d, fw).clamp(-0.28, 0.28)), lf, s * (dot(d, lf) * s).clamp(0.22, 0.40));
        }
        // his legs are short, and don't cross
        let o = self.foot[1 - k].at;
        let from = if self.foot[1 - k].down { o } else { plus(c, lf, -s * wide) };
        let side = (dot(plus(p, from, -1.0), lf) * s).clamp(if self.save > 0.0 { -0.25 } else if going { 0.20 } else { 0.62 }, 1.4) + 0.025 * self.quirk;
        let hip = plus(c, lf, 0.0);
        let along = dot(plus(p, hip, -1.0), fw).clamp(if going && self.save <= 0.0 { -0.72 } else { -0.85 }, if running || !going || self.save > 0.0 || dot(self.v, fw) > dot(self.want, fw) + 0.5 { 0.95 } else { 0.86 }) + if going { 0.05 * self.quirk } else { 0.0 };
        let q = plus(plus([0.0; 2], fw, dot(hip, fw) + along), lf, dot(from, lf) + s * side);
        [q[0].clamp(self.floor[0] + 0.30, self.floor[1] - 0.30), q[1]]
    }

    fn feet(&mut self, dt: f32, going: bool, running: bool) {
        let (fw, lf) = ways(self.yaw.x);
        let speed = dot(self.v, fw);
        let brisk = (speed.abs() / RUN).clamp(0.0, 1.0);
        for k in 0..2 {
            let s = if k == 0 { -1.0 } else { 1.0 };
            let mut f = self.foot[k];
            if f.down {
                f.since += dt;
                // comes down on the heel, and rolls off over the toes once he is past it
                let past = dot(plus(self.at, f.at, -1.0), ways(f.yaw).0);
                let roll = if going || self.scare.x > 0.3 { ((past - 0.10) * 1.7).clamp(0.0, 0.85) } else { 0.0 };
                let low = if self.on == On::Push { ((self.y + 0.22) * 2.2).clamp(0.0, 0.6) } else { 0.0 };
                let want = roll.max(low);
                f.pitch += (want - f.pitch) * (1.0 - (-dt / if f.pitch < 0.0 { 0.035 } else { 0.03 }).exp());
            } else if self.on == On::Up {
                // in the air his legs hang after him, come up, and reach for the ground
                f.gone += dt;
                let up = ((self.vy.abs() / 3.5).min(1.0) - 1.0).abs();
                let hang = if self.vy > 0.0 { -0.10 } else { -0.04 };
                let land = plus(plus(self.at, self.v, 1.0 / TIP * ease(1.0 - self.y)), lf, s * (WIDE + 0.05));
                let way = plus(land, fw, (if k == 0 { 0.30 } else { -0.22 }) * up);
                f.at = plus(f.at, plus(way, f.at, -1.0), 1.0 - (-dt / 0.06).exp());
                let h = (self.y + hang + 0.40 * up + if k == 0 { 0.16 * up } else { 0.0 }).max(0.0);
                f.high += (h - f.high) * (1.0 - (-dt / 0.025).exp());
                let p = if self.vy > 0.0 { 0.65 } else { 0.30 * up - 0.10 * (1.0 - up) };
                f.pitch += (p - f.pitch) * (1.0 - (-dt / 0.07).exp());
                f.yaw += wrap(self.yaw.x + s * 0.08 - f.yaw) * (1.0 - (-dt / 0.1).exp());
            } else {
                f.gone += dt;
                let r = (f.whole - f.gone).max(0.0);
                let goal = self.place(k, r, running);
                // the smoothest way there from how it moves now, thought out again each time
                let r = r.max(0.03);
                for i in 0..2 {
                    let d = goal[i] - f.at[i];
                    let a = 6.0 * d / (r * r) - 4.0 * f.v[i] / r;
                    f.v[i] += a.clamp(-260.0, 260.0) * dt;
                    f.at[i] += f.v[i] * dt;
                }
                f.at[0] = f.at[0].clamp(self.floor[0] + 0.28, self.floor[1] - 0.28);
                let q = (f.gone / f.whole.max(0.05)).clamp(0.0, 1.0);
                f.yaw += wrap(self.yaw.x + s * 0.09 - f.yaw) * (1.0 - (-dt / (0.35 * f.whole)).exp());
                // clears the ground by what the speed needs; heel up first, toes up before it lands
                let lift = 0.13 + 0.10 * brisk + 0.46 * brisk * brisk + 0.05 * self.scare.x.clamp(0.0, 1.0);
                let h = lift * (1.0 + 0.12 * self.quirk) * (PI * q.powf(0.8 - 0.22 * brisk)).sin().max(0.0) + if self.in_air() { self.y.max(0.0) } else { 0.0 };
                f.high += (h - f.high) * (1.0 - (-dt / 0.012).exp());
                let kick = 0.62 + 1.05 * brisk;
                let toes = -(0.10 + 0.28 * (speed / 1.2).clamp(0.0, 1.0));
                let p = if q < 0.30 { f.left + (kick - f.left) * ease(q / 0.30) } else { kick + (toes - kick) * ease((q - 0.30) / 0.60) };
                f.pitch = if speed < -0.15 { p * 0.4 } else { p };
            }
            self.foot[k] = f;
        }
    }

    /// The way to what he looks at: turned to the side, and up.
    fn gaze(&mut self, ask: &Ask) -> V2 {
        let look = |p: V2| {
            let (x, y) = (p[0] - self.at[0], p[1] - 2.9 - self.y);
            [(x / 2.6).atan(), (y / (2.6f32.powi(2) + x * x).sqrt()).atan()]
        };
        if let Some(p) = ask.look {
            let g = look(p);
            // (on the way he looks where he goes, and over to you now and then)
            // (and doesn't walk along staring at the floor)
            return [g[0].clamp(-1.35, 1.35), if self.want[0].abs() > 0.14 { (g[1] * 0.45).max(-0.14) } else { g[1].clamp(-0.45, 0.75) }];
        }
        if self.clock > self.glance.1 {
            let (a, b, c) = (self.rand(), self.rand(), self.rand());
            self.glance = (if a < 0.45 { [0.0, 0.05] } else { [(b - 0.5) * 1.3, (c - 0.5) * 0.45] }, self.clock + 0.8 + 2.6 * self.rand());
        }
        self.glance.0
    }

    /// His hips come down as far as his short legs need it, and begin to before the foot lands.
    fn reaches(&mut self, dt: f32) {
        let lf = ways(self.yaw.x + self.open.x).1;
        let need = (0..2).map(|k| {
            let f = &self.foot[k];
            let when = if f.down { 1.0 } else if self.in_air() { 0.0 } else { ease((f.gone / f.whole.max(0.05) - 0.15) / 0.85) };
            let hip = plus(self.at, lf, [-0.32, 0.32][k]);
            let d = plus(f.at, hip, -1.0);
            let (far, leg) = (len([d[0], d[1], 0.0]) - 0.30 * f.pitch.clamp(0.0, 0.8), 0.72f32);
            let high = 0.58 + self.y - 0.05 - 0.25 * f.pitch.clamp(0.0, 0.9);
            (high - (leg * leg - far * far).max(0.0).sqrt()).clamp(0.0, 0.22) * when
        }).fold(0.0, f32::max);
        self.drop.to(need.max(self.hands.lean.low), 3.2, 1.0, dt);
    }

    /// Hips lead, the rest follows late, and swings on.
    fn upper(&mut self, dt: f32, gaze: V2, running: bool) {
        let (fw, lf) = ways(self.yaw.x);
        self.slow = plus(self.slow, plus(self.v, self.slow, -1.0), 1.0 - (-dt / 0.16).exp());
        let a = [(self.slow[0] - self.was[0]) / dt, (self.slow[1] - self.was[1]) / dt];
        self.was = self.slow;
        self.pull = plus(self.pull, plus(a, self.pull, -1.0), 1.0 - (-dt / 0.05).exp());
        let (af, al) = (dot(self.pull, fw), dot(self.pull, lf));
        let (vf, vl) = (dot(self.slow, fw), dot(self.slow, lf));
        let brisk = (vf / RUN).clamp(0.0, 1.0);
        let mid = plus(self.foot[0].at, self.foot[1].at, 1.0).map(|x| x * 0.5);
        let c = plus(self.falls(), mid, -1.0);
        let stands = self.on == On::Both;
        // how near he is to falling
        let edge = if self.in_air() && !running { 0.35 } else { ((len([dot(c, lf), dot(c, fw) * 0.8, 0.0]) - 0.45 - 0.25 * brisk * 4.0) * 1.2).clamp(0.0, 1.0) * if self.want[0].abs() > 0.3 { 0.18 } else { 1.0 } };
        self.scare.to(edge, 1.3, 0.75, dt);
        let sc = self.scare.x.clamp(0.0, 1.6);

        // which leg carries him, and how far they are apart
        let load = match self.on {
            On::One(k) => [-1.0, 1.0][k],
            On::Both => (dot(plus(self.at, mid, -1.0), lf) / WIDE).clamp(-1.0, 1.0),
            _ => 0.0,
        };
        let strolls = self.walk.on;
        // walking, his weight goes over from leg to leg without a jump, and everything gives with his bounce
        let load = if strolls { load * (1.0 - self.walk.much) + self.walk.load } else { load };
        let bob = if strolls { self.walk.bob } else { 0.0 };
        self.give.to(bob, 4.5, 0.8, dt);
        let apart = if strolls { 0.90 * self.walk.swing } else { dot(plus(self.foot[1].at, self.foot[0].at, -1.0), fw).clamp(-1.3, 1.3) };
        let g = if strolls { self.gait } else { Gait::default() };
        let walks = ((vf.abs() / g.speed - 0.3) / 1.4).clamp(0.0, 1.0) * f32::from(u8::from(!self.in_air() || running));
        let carry = if stands { 0.19 } else { 0.055 + if strolls { 0.115 } else { 0.075 } * walks };
        let breath = (self.clock * 1.75).sin();

        let more = self.hands.lean;
        let low = (-self.y).max(0.0);
        // (a tired one falls together as he comes down on a leg, and straightens up over it)
        let sink = g.sink * (-bob).max(0.0) * walks;
        let bow = 0.055 * vf + 0.22 * brisk * brisk + 0.045 * af + 0.55 * low + (g.bow + 0.26 * sink) * walks;
        self.hips[0].to(bow.clamp(-0.35, 0.60) * 0.55 + more.hips[0], 2.6, 0.75, dt);
        self.hips[1].to(load * carry * g.sway - 0.03 * al - 0.02 * vl + more.hips[1], 2.6, 0.7, dt);
        self.hips[2].to(if strolls { -0.27 } else { -0.21 } * apart + more.hips[2], 3.2, 0.8, dt);
        let up = (self.vy * 0.03).clamp(-0.12, 0.12);
        self.chest[0].to((bow + 0.05 * sc).clamp(-0.40, 0.75) + 0.024 * breath - up - 0.06 * bob + more.chest[0], 2.1, 0.55, dt);
        self.chest[1].to(-self.hips[1].x * if strolls { 0.95 } else if stands { 1.25 } else { 0.75 } - 0.05 * al + more.chest[1], 2.0, 0.55, dt);
        let shows = -self.yaw.x.sin() * (vf * 1.2).clamp(0.0, 1.0) * (1.0 - 0.4 * brisk);
        self.open(dt, 0.50 - 0.10 * brisk);
        self.chest[2].to(0.10 * shows + (0.22 + 0.10 * brisk) * apart + more.chest[2], 2.8 + 0.8 * brisk, 0.65, dt);

        // eyes jump there, the head comes after and dips on its way, the body last (tick)
        let rel = wrap(gaze[0] - self.yaw.x).clamp(-1.25, 1.25);
        let far = rel - self.head[2].x;
        let no = if self.shake > 0.0 { 0.42 * (self.clock * 21.0).sin() * (self.shake * 3.0).min(1.0) } else { 0.0 };
        let round = self.carry_head();
        let most = if strolls { 1.25 - 0.65 * walks } else { 1.25 };
        // (never so far round that you see the back of his head)
        let turn = (round + rel * 0.80 * (1.0 - 0.45 * walks) + 0.42 * shows).clamp(-most, most) - round;
        self.head[2].to(turn.clamp(-1.1, 1.1) + no, if self.shake > 0.0 { 4.0 } else { 1.45 }, 0.72, dt);
        self.head[0].to(-gaze[1] * if gaze[1] < 0.0 { 0.50 } else { 0.75 } + 0.07 * self.head[2].v.abs().min(3.0) + self.chest[0].x * 0.16 + 0.020 * breath - 0.10 * self.give.x + (g.nod + 0.30 * sink) * walks + more.head[0], 1.9, 0.62, dt);
        self.head[1].to(self.chest[1].x * 0.35 - 0.10 * far.clamp(-0.6, 0.6) * (1.0 - walks) - 0.05 * al + walks * (0.19 * g.sway * load - 0.10 * shows) + more.head[1], 1.7, 0.5, dt);
        for (e, g) in self.eyes.iter_mut().zip([far.clamp(-0.55, 0.55), (gaze[1] + self.head[0].x).clamp(-0.4, 0.4)]) {
            e.to(g, 7.0, 0.8, dt);
        }

        // arms hang from the chest: they swing against the legs, fly out when he loses his balance
        for (k, s) in [(0, -1.0), (1, 1.0)] {
            let step = -s * apart;
            let still = if stands { 0.035 * (self.clock * 0.9 + k as f32 * 1.9).sin() } else { 0.0 };
            let air = if self.on == On::Up { 1.0 } else { 0.0 };
            let back = if matches!(self.on, On::Low) { 0.9 } else { 0.0 };
            let fwd = 0.10 + (0.95 + 0.25 * walks * (1.0 - 0.5 * brisk)) * g.swing * step + 0.34 * sink - 0.035 * af - back + 1.0 * air + 0.20 * brisk + still;
            let wave = sc * 0.55 * (self.clock * 15.0 + k as f32 * 2.3).sin();
            let out = 0.02 + g.out * walks + if strolls { 0.42 * g.swing.min(1.0) } else { 0.30 } * walks * (1.0 - 0.5 * brisk) + 0.95 * sc.min(1.0) + 0.95 * air + 0.05 * s * al + 0.05 * self.vy.abs().min(4.0) * (1.0 - air) - s * self.chest[1].x * 0.8;
            self.arm[k][0].to(fwd + wave * 0.6, 2.3 + 1.2 * brisk, 0.52, dt);
            self.arm[k][1].to(out.clamp(-0.12, 1.25) + wave * 0.35, 2.3, 0.5, dt);
            // (the forearm is late: it trails behind the way the arm swings)
            let late = if strolls { 0.16 * walks - (0.050 * self.arm[k][0].v).clamp(-0.35, 0.35) } else { 0.0 };
            self.arm[k][2].to(0.22 + 1.45 * brisk + 0.45 * (self.arm[k][0].x.max(0.0)) + 0.30 * sc + late, 2.6, 0.6, dt);
        }
        self.hands(dt);
        self.light(dt, af, al, vf);
    }

    /// His head is heavy: the body turns under it, and it comes after. Gives the way the body is turned.
    fn carry_head(&mut self) -> f32 {
        let round = self.yaw.x + self.open.x;
        self.head[2].x = (self.head[2].x - 0.85 * (round - self.round)).clamp(-1.35, 1.35);
        self.round = round;
        round
    }

    /// going one way he is turned towards you by this much, as far as one can see
    fn open(&mut self, dt: f32, much: f32) {
        let going = if self.down.is_some() { 1.0 } else { ((self.slow[0].abs() - 0.2) / 1.2).clamp(0.0, 1.0) };
        self.open.to(-self.yaw.x.sin() * much * going, 1.1, 0.9, dt);
    }

    fn light(&mut self, dt: f32, af: f32, al: f32, vf: f32) {
        let sc = self.scare.x.clamp(0.0, 1.6);
        // ears and strings: light, thrown by everything
        let (hx, hy) = (self.head[1].v + 0.10 * al, self.head[0].v * 0.35 + self.vy * 0.10 + 0.12 * af);
        for (k, s) in [(0, -1.0), (1, 1.0)] {
            self.ear[k][0].to((-0.10 * hx - s * 0.055 * self.vy - s * 0.12 * sc).clamp(-0.5, 0.5), 3.1 + 0.3 * s, 0.22, dt);
            self.ear[k][1].to((-0.16 * hy - 0.05 * vf).clamp(-0.5, 0.5), 2.9 + 0.2 * s, 0.24, dt);
        }
        self.cord[0].to((-0.05 * af - 0.03 * vf - self.chest[0].x * 0.8 - 0.05 * self.vy).clamp(-0.9, 0.1), 2.1, 0.2, dt);
        self.cord[1].to((-0.08 * al - self.chest[1].x).clamp(-0.5, 0.5), 2.0, 0.2, dt);
        self.blink -= dt;
        if self.blink < -0.17 {
            let r = self.rand();
            self.blink = if r < 0.15 { 0.25 } else { 1.6 + 3.4 * self.rand() };
        }
    }

    /// His body for this instant, about where he is (`at[0]`).
    pub fn pose(&self, rig: &Rig, out: &mut [Turn]) {
        out.fill(Turn::NONE);
        let at = |i: usize| rig.at[i];
        let yaw = self.yaw.x;
        let show = yaw + self.open.x;
        let rot = |j: &[Spring; 3]| [j[0].x, show + j[2].x, j[1].x];
        let (h, c) = (rot(&self.hips), rot(&self.chest));
        let (fw, lf) = ways(yaw);
        // leaning turns him about his middle: his hips go the other way
        let p = at(rig.hips);
        let z = self.at[1];
        let lean = [-0.50 * self.chest[0].x * (1.0 - self.lie.x), 0.42 * self.chest[1].x + 0.25 * self.hips[1].x];
        let off = plus(plus([0.0, z], fw, lean[0]), lf, lean[1]);
        let foot: [Turn; 2] = std::array::from_fn(|k| {
            let f = &self.foot[k];
            let a = at(rig.leg[k][2]);
            let turn = Turn::of(&Joint { rot: [0.0, f.yaw + self.open.x * 0.75, 0.0], loc: [f.at[0] - self.at[0] - a[0], f.high - self.lift, f.at[1] - a[2]], ..Default::default() }, [a[0], FEET, a[2]]);
            turn.then(&Turn::of(&Joint { rot: [f.pitch, 0.0, 0.0], ..Default::default() }, [a[0], FEET, a[2] + if f.pitch > 0.0 { TOE } else { -HEEL }]))
        });
        let hips = |drop: f32| Turn::of(&Joint { rot: h, loc: [off[0] - p[0], self.y - self.lift - drop, off[1] - p[2]], ..Default::default() }, p);
        let hips = hips(0.05 + self.drop.x.max(0.0) * self.reach.x.clamp(0.0, 1.0));
        out[rig.hips] = hips;
        // squeezed when he gets low, longer when he shoots up
        let q = (1.0 + (self.y.min(0.0) * 0.26) + if self.in_air() { self.vy.abs() * 0.012 } else { 0.0 } + 0.022 * self.give.x).clamp(0.82, 1.09);
        let part = |k: f32| Joint { rot: [(c[0] - h[0]) * k, (c[1] - h[1]) * k, (c[2] - h[2]) * k], ..Default::default() };
        out[rig.spine] = Turn::of(&Joint { size: [1.0 / q.sqrt(), q, 1.0 / q.sqrt()], ..part(0.45) }, at(rig.spine));
        out[rig.chest] = Turn::of(&part(0.55), at(rig.chest));
        let chest = hips.then(&out[rig.spine]).then(&out[rig.chest]);
        let hd = at(rig.head);
        let head = Turn::of(&Joint { rot: rot(&self.head), loc: sub(chest.at(hd), hd), ..Default::default() }, hd);
        out[rig.head] = chest.back().then(&head);
        for (k, s) in [(0, -1.0), (1, 1.0)] {
            out[rig.ear[k]] = Turn::of(&Joint { rot: [self.ear[k][1].x, 0.0, self.ear[k][0].x], ..Default::default() }, at(rig.ear[k]));
            out[rig.cord[k]] = Turn::of(&Joint { rot: [self.cord[0].x.clamp(-0.6, 0.08), 0.0, self.cord[1].x], ..Default::default() }, at(rig.cord[k]));
            let [ua, fa, _] = rig.arm[k];
            let [f, o, e] = self.arm[k].map(|a| a.x);
            out[ua] = Turn::of(&Joint { rot: [-f.clamp(-1.3, 2.3), 0.0, s * o.clamp(-0.15, 1.35)], ..Default::default() }, at(ua));
            out[fa] = Turn::of(&Joint { rot: [-e.clamp(0.0, 1.9), 0.0, -s * 0.15 * e], ..Default::default() }, at(fa));
            // (his hand is somewhere: the elbow finds its way, from how the arm hangs)
            let h = &self.hands.hand[k];
            if h.much.x > 0.004 {
                let q = h.much.x.clamp(0.0, 1.0);
                let (up, wr) = (at(ua), at(rig.arm[k][2]));
                let free = chest.then(&out[ua]);
                let (from, elbow, hang) = (chest.at(up), free.at(at(fa)), free.then(&out[fa]).at(wr));
                let goal = [h.at[0].x, h.at[1].x + FEET, h.at[2].x];
                let to = add(hang, sub(goal, hang), q);
                let bow = sub(elbow, add(from, sub(hang, from), 0.5));
                let pole = add(bow.map(|x| x * (1.0 - q)), [s * lf[0] * 0.75, -0.75, s * lf[1] * 0.75 - 0.15], q);
                let (n, got) = bend(from, to, len(sub(at(fa), up)), len(sub(wr, at(fa))), pole, 1.0 + 0.38 * q);
                let (upper, fore) = (along(up, at(fa), from, n), along(at(fa), wr, n, got));
                out[ua] = chest.back().then(&upper);
                out[fa] = upper.back().then(&fore);
            }
            let [th, sn, ft] = rig.leg[k];
            let (hip, knee, ankle) = (at(th), at(sn), at(ft));
            let (from, to) = (hips.at(hip), foot[k].at(ankle));
            let (l1, l2) = (len(sub(knee, hip)), len(sub(ankle, knee)));
            let a = ways(self.foot[k].yaw * 0.5 + yaw * 0.5 + self.open.x).0;
            let pole = [a[0] + s * 0.22 * lf[0], 0.1, a[1] + s * 0.22 * lf[1]];
            let (n, got) = bend(from, to, l1, l2, pole, 1.35);
            let (thigh, shin) = (along(hip, knee, from, n), along(knee, ankle, n, got));
            let mut sole = foot[k];
            sole.t = add(sole.t, sub(got, to), 1.0);
            out[th] = hips.back().then(&thigh);
            out[sn] = thigh.back().then(&shin);
            out[ft] = shin.back().then(&sole);
        }
        let shut = if self.blink < 0.0 { ease(1.0 - ((-self.blink - 0.07).abs() / 0.08)) } else { 0.0 };
        let feels = self.feel.much;
        let big = 1.0 + 0.22 * self.scare.x.clamp(0.0, 1.0) + self.feel.wide.max(0.0) * feels;
        let shut = 1.0 - (1.0 - shut) * (1.0 + self.feel.wide.min(0.0) * feels);
        let l = (self.eyes[0].x * 0.42, self.eyes[1].x * 0.42);
        let (shut, turn) = match self.face() {
            3 => (0.0, -self.clock * 6.0),
            2 => (0.0, 0.0),
            _ => (shut, 0.0),
        };
        rig.eyes([l; 2], [(big, (big * (1.0 - shut)).max(0.09)); 2], turn, out);
    }
}

#[cfg(test)]
#[path = "live_tests.rs"]
mod tests;
