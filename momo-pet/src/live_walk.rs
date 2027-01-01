//! His walk: a stride with a rhythm of its own, as an animator would draw it. The feet stand where they
//! are put, half a step ahead of him, and everything else swings with them. Only when something
//! pushes him does he go back to catching himself step by step (live.rs).

use super::*;

/// how quickly he comes to a stop
const STOP: f32 = 3.3;

#[derive(Clone, Copy, Default)]
pub(super) struct Walk {
    /// he is at it
    pub on: bool,
    pace: Spring,
    /// comes to rest there
    pub halt: Option<f32>,
    /// steps of the halt that are done
    done: u8,
    /// left foot before the right one, -1 to 1, without a corner
    pub swing: f32,
    /// which leg carries him (his left +), growing and going again; how high he should be; how far into it he is
    pub load: f32,
    pub bob: f32,
    pub much: f32,
    /// before the first step he gets a little low, and leans the other way
    wait: f32,
    /// that dip, and the one when his weight settles after the last step
    pub dip: Spring,
    pub rests: f32,
}

const READY: f32 = 0.17;

/// The poses every walk is made of, and how high he is in each: his heel touches the ground, he sinks
/// onto that leg, goes over it, is at his highest, and drops onto the next.
const BOB: [(f32, f32); 5] = [(0.0, 0.10), (0.20, -1.0), (0.50, 0.15), (0.76, 1.0), (1.0, 0.10)];

/// Through all of them without a corner, round and round.
fn keys(k: &[(f32, f32)], q: f32) -> f32 {
    let n = k.len() - 1;
    let q = q.rem_euclid(1.0);
    let i = (0..n).rfind(|i| k[*i].0 <= q).unwrap_or(0);
    let at = |j: i32| {
        let m = j.rem_euclid(n as i32) as usize;
        (k[m].0 + (j as f32 / n as f32).floor(), k[m].1)
    };
    let (a, b, c, d) = (at(i as i32 - 1), at(i as i32), at(i as i32 + 1), at(i as i32 + 2));
    let h = c.0 - b.0;
    let (m, o) = ((c.1 - a.1) / (c.0 - a.0) * h, (d.1 - b.1) / (d.0 - b.0) * h);
    let t = (q - b.0) / h;
    let (t2, t3) = (t * t, t * t * t);
    b.1 * (2.0 * t3 - 3.0 * t2 + 1.0) + m * (t3 - 2.0 * t2 + t) + c.1 * (3.0 * t2 - 2.0 * t3) + o * (t3 - t2)
}

impl Live {
    /// Is this a time to walk like that?
    pub(super) fn strolls(&self, going: bool) -> bool {
        let c = self.at;
        let near = |k: usize| len([c[0] - self.foot[k].at[0], c[1] - self.foot[k].at[1], 0.0]);
        !self.runs
            && self.shoved <= 0.0
            && self.save <= 0.0
            && self.jump.is_none()
            && matches!(self.on, On::Both | On::One(_))
            && (going || self.walk.on)
            && (self.walk.on || near(0).min(near(1)) < 0.75)
    }

    /// One step takes this long, at this speed.
    fn beat(&self, v: f32) -> f32 {
        // (the last steps of a slow walk are not slower still)
        let slow = if self.walk.halt.is_some() { self.gait.beat.min(1.15) } else { self.gait.beat };
        let v = v.abs() / self.gait.speed;
        (0.44 - 0.03 * (v / WALK).min(1.0) - 0.05 * ((v - WALK) / 1.2).clamp(0.0, 1.0)) * slow
    }

    pub(super) fn stroll(&mut self, dt: f32, ask: &Ask, go: f32, gaze: V2) {
        let mut w = self.walk;
        if !w.on {
            w = Walk { on: true, pace: Spring { x: self.v[0], v: 0.0 }, swing: w.swing, dip: w.dip, ..Default::default() };
            if let On::One(k) = self.on {
                // (goes on with the step he is in)
                let f = &mut self.foot[1 - k];
                f.whole = f.whole.clamp(f.gone + 0.12, f.gone + 0.40);
            } else if self.v[0].abs() < 0.4 {
                w.wait = READY;
            }
        }
        let to = ask.to.map(|x| x.clamp(self.floor[0] + 0.5, self.floor[1] - 0.5));
        // ---- when it is time to stop, and where that will be
        let far = to.map_or(0.0, |x| x - self.at[0]);
        if let Some(x) = w.halt {
            if to.is_some_and(|t| (t - x).abs() > 0.5) && go != 0.0 {
                w.halt = None;
                w.pace = Spring { x: self.v[0], v: 0.0 };
            }
        } else if go == 0.0 && !self.turns || far * self.v[0] > 0.0 && far.abs() < self.v[0].abs() / STOP * 1.12 {
            let runs_out = self.at[0] + self.v[0] / STOP * 1.05;
            w.halt = Some(if far * self.v[0] > 0.0 && (far - self.v[0] / STOP).abs() < 0.45 { self.at[0] + far } else { runs_out });
            w.done = 0;
        }
        // ---- how fast
        if let Some(x) = w.halt {
            self.v[0] += (STOP * STOP * (x - self.at[0]) - 2.0 * STOP * self.v[0]) * dt;
            w.pace = Spring { x: self.v[0], v: 0.0 };
            self.want[0] = 0.0;
        } else {
            let top = if ask.run { RUN } else { WALK * self.gait.speed };
            w.wait = (w.wait - dt).max(0.0);
            w.pace.to(if self.turns { 0.0 } else if w.wait > 0.0 { -0.35 * go.signum() } else { go.signum() * top }, if ask.run { 0.95 } else { 0.85 }, 1.0, dt);
            self.v[0] = w.pace.x;
            self.want[0] = w.pace.x;
        }
        self.want[1] = 0.0;
        let v = self.v[0];
        let pace = (v.abs() / (WALK * self.gait.speed)).min(1.0);

        // ---- his feet, one after the other
        self.walk = w;
        let mut fresh = None;
        match self.on {
            On::Both => {
                if self.t > 0.05 && self.walk.wait <= 0.0 {
                    let lf = ways(self.yaw.x).1;
                    let (a, b) = (self.foot[0].at[0] * v.signum(), self.foot[1].at[0] * v.signum());
                    // (the one behind; side by side, the one on the side he goes to)
                    fresh = Some(if (a - b).abs() > 0.08 && self.yaw.x.sin().abs() > 0.5 { usize::from(b < a) } else { usize::from(go * lf[0] > 0.0) });
                }
            }
            On::One(k) => {
                let o = 1 - k;
                if self.foot[o].gone >= self.foot[o].whole {
                    let f = &mut self.foot[o];
                    (f.down, f.high, f.since, f.v) = (true, 0.0, 0.0, [0.0; 2]);
                    if self.walk.halt.is_some() {
                        self.walk.done += 1;
                    }
                    if self.walk.done >= 2 {
                        // there
                        self.on = On::Both;
                        self.t = 0.0;
                        // (and his weight settles)
                        self.walk.rests = 0.14;
                        self.there = true;
                        self.walk.on = false;
                        self.walk.halt = None;
                        self.want = [0.0; 2];
                        self.rest = (self.rest.0 * 0.4, self.clock + 1.5);
                        // (he stands; the rest of him goes on a little, and comes back)
                        self.vy -= 0.55;
                        self.chest[0].v += 1.1;
                        self.head[0].v += 1.3;
                    } else {
                        fresh = Some(k);
                    }
                }
            }
            _ => {}
        }
        if let Some(k) = fresh {
            // (off he goes with a quick little step, and falls into his stride)
            let first = self.on == On::Both;
            self.lift(k, 1.0);
            let whole = if first { 0.27 } else { self.beat(v).min((0.32 + 0.05 * v.abs() / self.gait.speed) * self.gait.beat) };
            self.foot[k].whole = whole * (1.0 + 0.02 * self.quirk);
            self.on = On::One(1 - k);
            self.t = 0.0;
        }

        // ---- his weight: over the foot that carries him, low as he comes down on it, high in passing
        let (q, side) = match self.on {
            On::One(k) => (((self.foot[1 - k].gone / self.foot[1 - k].whole.max(0.05)).min(1.0)), if k == 0 { 1.0 } else { -1.0 }),
            _ => (0.5, 0.0),
        };
        let over = if let On::One(k) = self.on { self.foot[k].at[1] * 0.50 } else { 0.0 };
        self.v[1] += (90.0 * (over - self.at[1]) - 15.0 * self.v[1]).clamp(-14.0, 14.0) * dt;
        // (looked up a little ahead, as his weight comes after)
        let whole = if let On::One(k) = self.on { self.foot[1 - k].whole.max(0.05) } else { 1.0 };
        let bob = if side == 0.0 { 0.0 } else { keys(&BOB, q + 0.036 / whole) };
        self.walk.dip.to(if self.walk.wait > 0.0 { -0.21 } else { 0.0 }, 3.2, 0.9, dt);
        let goal = -0.03 - self.gait.low * pace + (0.02 + 0.095 * pace * self.gait.bounce) * bob - 0.07 * self.gait.sink * pace * (-bob).max(0.0) + self.walk.dip.x;
        let o = 2.0 * PI * 7.0;
        // (gently, when he comes into it out of something else)
        self.vy += (o * o * (goal - self.y) - 1.6 * o * self.vy).clamp(-70.0, 70.0) * dt;
        self.y += self.vy * dt;
        self.at = plus(self.at, self.v, dt);
        self.walk.swing = -(PI * q).cos() * side * pace * v.signum() * self.yaw.x.sin().signum();
        self.walk.load = -side * (PI * q.powf(0.85)).sin() * pace;
        self.walk.bob = bob * pace + self.walk.dip.x * 6.0;
        self.walk.much = pace;

        // ---- the feet on their way
        let (fw, _) = ways(self.yaw.x);
        for k in 0..2 {
            let s = if k == 0 { -1.0 } else { 1.0 };
            let mut f = self.foot[k];
            if f.down {
                f.since += dt;
                // the heel first, then flat, and off over the toes
                let past = dot(plus(self.at, f.at, -1.0), ways(f.yaw).0);
                let roll = if self.on == On::Both { 0.0 } else { ((past - 0.06) * 1.9).clamp(0.0, 0.75).max(0.50 * self.gait.tip * pace) };
                f.pitch += (roll - f.pitch) * (1.0 - (-dt / if f.pitch < 0.0 { 0.028 } else { 0.035 }).exp());
            } else {
                f.gone += dt;
                let r = (f.whole - f.gone).max(0.0);
                let goal = if let Some(x) = self.walk.halt {
                    let lf = ways(self.away).1;
                    [x + lf[0] * s * WIDE, lf[1] * s * WIDE]
                } else {
                    let lf = ways(self.yaw.x).1;
                    let wide = WIDE + (LINE - WIDE) * self.yaw.x.sin().abs();
                    // half a step ahead of where he will be by then
                    let ahead = self.walk.pace.x + self.walk.pace.v * 0.5 * r;
                    // (the first step is a small one)
                    let ahead = ahead.clamp(self.v[0] - 0.8, self.v[0] + 0.8);
                    [self.at[0] + ahead * r + lf[0] * s * wide + (ahead * self.beat(ahead) * 0.56).clamp(-0.68, 0.68), lf[1] * s * wide]
                };
                let left = r.max(0.03);
                // it keeps its speed until the heel hits the ground: slowing down before looks weightless
                let hits = if self.walk.halt.is_some() { 0.0 } else { 1.75 * self.walk.pace.x };
                // (for a moment both feet are on the ground)
                let stays = f.gone < 0.12 * f.whole && self.walk.halt.is_none();
                for i in 0..if stays { 0 } else { 2 } {
                    let a = 6.0 * (goal[i] - f.at[i]) / (left * left) - (4.0 * f.v[i] + if i == 0 { 2.0 * hits } else { 0.0 }) / left;
                    f.v[i] += a.clamp(-260.0, 260.0) * dt;
                    f.at[i] += f.v[i] * dt;
                }
                f.at[0] = f.at[0].clamp(self.floor[0] + 0.28, self.floor[1] - 0.28);
                let q = (f.gone / f.whole.max(0.05)).clamp(0.0, 1.0);
                let yaw = if self.walk.halt.is_some() { self.away } else { self.yaw.x };
                f.yaw += wrap(yaw + s * 0.10 - f.yaw) * (1.0 - (-dt / (0.28 * f.whole)).exp());
                let h = (0.13 + 0.13 * pace) * (1.0 + 0.08 * self.quirk) * self.gait.knee * (PI * ((q - 0.08) / 0.92).max(0.0).powf(0.85)).sin().max(0.0);
                f.high += (h - f.high) * (1.0 - (-dt / 0.014).exp());
                let ahead = v * fw[0];
                let (kick, toes) = (0.25 + 0.75 * pace, (-0.12 - 0.48 * (ahead / (1.5 * self.gait.speed)).clamp(0.0, 1.0)) * (1.0 - self.gait.tip) + 0.45 * self.gait.tip);
                f.pitch = if q < 0.30 { f.left + (kick - f.left) * ease(q / 0.30) } else { kick + (toes - kick) * ease((q - 0.30) / 0.46) };
            }
            self.foot[k] = f;
        }
        self.reaches(dt);
        self.upper(dt, gaze, false);
    }
}
