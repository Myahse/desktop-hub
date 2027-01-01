//! Falling over and getting up again, with the same springs as the rest: what he does next depends on
//! how he lies, not on a clock alone.
//! (Backwards: feet stay, he sits down hard, his back and head follow, his legs fly up and drop. Up again:
//! sits, draws his feet in, nose over his toes, stands. Order and times are those of people who fall.)

use super::*;

/// his hips, this much lower than when he stands, lie on the ground
const SEAT: f32 = -0.50;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Part {
    /// on his way down
    Tip,
    /// hits the ground and rolls out
    Roll,
    Lie,
    /// sits up, or pushes himself up on his hands
    Sit,
    /// his weight goes over his feet
    Over,
    Up,
}

pub(super) struct Down {
    pub back: bool,
    pub part: Part,
    pub t: f32,
    wait: f32,
    /// how fast his feet go up
    rise: [f32; 2],
    from: [(V2, f32); 2],
}

impl Live {
    /// He falls, that way (x, z).
    pub fn fall(&mut self, way: V2) {
        if self.down.is_some() {
            return;
        }
        let l = len([way[0], way[1], 0.0]).max(1e-3);
        let d = way.map(|v| v / l);
        let back = dot(d, ways(self.yaw.x).0) < 0.35;
        let to = if back { (-d[0]).atan2(-d[1]) } else { d[0].atan2(d[1]) };
        self.away = self.yaw.x + wrap(to - self.yaw.x);
        self.vy = self.vy.clamp(-0.6, 0.8);
        self.scare.v += 6.0;
        let wait = 0.9 + 0.9 * self.rand();
        self.jump = None;
        self.lead = None;
        self.down = Some(Down { back, part: Part::Tip, t: 0.0, wait, rise: [0.0; 2], from: [([0.0; 2], 0.0); 2] });
    }

    pub fn is_down(&self) -> bool {
        self.down.is_some()
    }

    pub(super) fn tumble(&mut self, dt: f32, ask: &Ask) {
        let Some(mut d) = self.down.take() else { return };
        d.t += dt;
        let w = if d.back { -1.0 } else { 1.0 };
        self.yaw.to(self.away, 1.7, 1.0, dt);
        let (fw, lf) = ways(self.yaw.x);
        // (his belly is rounder than his back)
        let seat = if d.back { SEAT } else { SEAT + 0.19 };
        let mid = plus(self.foot[0].at, self.foot[1].at, 1.0).map(|x| x * 0.5);
        let next = |d: &mut Down, p: Part| {
            d.part = p;
            d.t = 0.0;
        };
        // nod of hips, chest and head; how quick and how soft; arms: forward, out, elbow
        let (nod, hz, soft, arm, ahz);
        let mut lies = 1.0;
        match d.part {
            Part::Tip => {
                lies = 0.0;
                let along = dot(self.v, fw) * w;
                self.v = plus(self.v, fw, w * ((1.7 - along) * 7.0 * dt).max(-3.0 * dt));
                self.vy -= G * 0.80 * dt;
                self.y += self.vy * dt;
                let q = ease(d.t / 0.30);
                for f in &mut self.foot {
                    f.high += (0.0 - f.high) * (1.0 - (-dt / 0.03).exp());
                    f.down = f.high < 0.02;
                    f.pitch += (if d.back { -0.55 } else { 0.85 } * q - f.pitch) * (1.0 - (-dt / 0.05).exp());
                }
                (nod, hz, soft) = if d.back { ([-0.42, 0.20, 0.10], 2.4, 0.8) } else { ([0.40, 0.62, 0.05], 2.4, 0.8) };
                (arm, ahz) = (if d.back { [1.5, 1.0, 0.35] } else { [1.5, 0.35, 0.25] }, 3.2);
                if self.y <= seat {
                    let hit = -self.vy;
                    self.y = seat;
                    self.vy = 0.34 * hit;
                    next(&mut d, Part::Roll);
                    let k = if d.back { -1.0 } else { 1.0 };
                    self.hips[0].v += 4.5 * k;
                    self.chest[0].v += 3.0 * k;
                    self.head[0].v -= 3.5 * k;
                    let r = self.rand();
                    d.rise = if d.back { [3.9 + 0.6 * r, 3.3] } else { [2.8, 3.3 + 0.5 * r] };
                    for f in &mut self.foot {
                        f.v = self.v;
                        f.down = false;
                    }
                }
            }
            Part::Roll | Part::Lie => {
                self.vy -= G * dt;
                self.y += self.vy * dt;
                if self.y < seat {
                    self.y = seat;
                    self.vy = if self.vy < -0.5 { -0.25 * self.vy } else { 0.0 };
                }
                self.v = self.v.map(|v| v * (1.0 - 4.5 * dt));
                let breath = 0.02 * (self.clock * 2.6).sin();
                nod = if d.back { [-1.32, -1.30 + breath, -1.02 + breath] } else {
                    // (flat on his face first, then his chin on the ground, looking up)
                    [1.40, 1.32 - breath, 0.92 - 0.62 * ease((d.t - 0.45) / 0.5 + if d.part == Part::Lie { 9.0 } else { 0.0 }) - breath]
                };
                (hz, soft) = (1.35, 0.50);
                let q = ease((d.t - 0.10) / 0.35);
                arm = if d.part == Part::Roll && q < 1.0 {
                    if d.back { [1.7 - 1.7 * q, 1.0 + 0.3 * q, 0.2] } else { [2.1 - 1.8 * q, 0.5 + 0.8 * q, 0.2] }
                } else if d.back {
                    [-0.10, 1.32, 0.15]
                } else {
                    [0.30, 1.30, 0.15]
                };
                ahz = 2.2;
                for k in 0..2 {
                    let s = [-1.0, 1.0][k];
                    d.rise[k] -= G * 0.78 * dt;
                    let f = &mut self.foot[k];
                    f.high += d.rise[k] * dt;
                    if f.high < 0.0 {
                        f.high = 0.0;
                        d.rise[k] = if d.rise[k] < -0.8 { -0.28 * d.rise[k] } else { 0.0 };
                    }
                    let goal = plus(plus(self.at, fw, -w * (0.86 - 0.18 * f.high)), lf, s * 0.40);
                    let o = 2.0 * PI * 2.0;
                    for i in 0..2 {
                        f.v[i] += (o * o * (goal[i] - f.at[i]) - 1.6 * o * (f.v[i] - self.v[i])) * dt;
                        f.at[i] += f.v[i] * dt;
                    }
                    let p = if d.back { -0.95 - 0.75 * f.high } else { 1.25 + 0.7 * f.high };
                    f.pitch += (p - f.pitch) * (1.0 - (-dt / 0.07).exp());
                    f.yaw += wrap(self.yaw.x + s * 0.22 - f.yaw) * (1.0 - (-dt / 0.12).exp());
                }
                if d.part == Part::Roll && d.t > 0.95 {
                    next(&mut d, Part::Lie);
                } else if d.part == Part::Lie && d.t > d.wait {
                    next(&mut d, Part::Sit);
                    d.from = self.foot.map(|f| (f.at, f.pitch));
                }
            }
            Part::Sit => {
                self.v = self.v.map(|v| v * (1.0 - 8.0 * dt));
                let low = if d.back { seat } else { seat + 0.10 * ease((d.t - 0.15) / 0.4) };
                let o = 2.0 * PI * 2.2;
                self.vy += (o * o * (low - self.y) - 1.8 * o * self.vy) * dt;
                self.y += self.vy * dt;
                // (a small swing back first, then up; the head goes ahead)
                let q = ease((d.t - 0.12) / 0.40);
                if d.back {
                    nod = [-1.36 + 0.96 * q, -1.40 + 1.42 * q, -0.98 + 1.20 * ease((d.t - 0.04) / 0.34)];
                    let b = ease((d.t - 0.48) / 0.25);
                    arm = [1.5 * ease(d.t / 0.25) * (1.0 - b) - 0.75 * b, 1.1 - 0.65 * q, 0.25];
                } else {
                    nod = [1.42 - 0.52 * q, 1.34 - 0.70 * q, 0.30 - 0.25 * ease((d.t - 0.04) / 0.34)];
                    arm = [0.3 + 0.75 * q, 1.2 - 0.75 * q, 0.7 - 0.5 * q];
                }
                (hz, soft, ahz) = (2.0, 0.72, 2.6);
                let mut set = 0;
                for k in 0..2 {
                    let s = [-1.0, 1.0][k];
                    let start = if d.back { 0.34 + 0.20 * k as f32 } else { 0.42 + 0.05 * k as f32 };
                    let q = ((d.t - start) / 0.34).clamp(0.0, 1.0);
                    let goal = plus(plus(self.at, fw, if d.back { 0.56 } else { 0.02 }), lf, s * WIDE);
                    let f = &mut self.foot[k];
                    if !f.down && q > 0.0 {
                        let e = ease(q);
                        f.at = plus(d.from[k].0, plus(goal, d.from[k].0, -1.0), e);
                        f.high = 0.20 * (PI * q).sin().max(0.0);
                        f.pitch = d.from[k].1 * (1.0 - ease(q * 1.15));
                        f.yaw += wrap(self.yaw.x + s * 0.12 - f.yaw) * (1.0 - (-dt / 0.08).exp());
                        if q >= 1.0 {
                            f.down = true;
                            f.high = 0.0;
                            f.pitch = 0.0;
                            f.v = [0.0; 2];
                            f.since = 0.0;
                        }
                    }
                    set += usize::from(f.down);
                }
                if set == 2 && d.t > if d.back { 0.98 } else { 0.86 } {
                    next(&mut d, Part::Over);
                }
            }
            Part::Over | Part::Up => {
                let up = d.part == Part::Up;
                lies = if up { 0.0 } else { 0.35 };
                // his weight comes to rest over his feet
                let goal = plus(mid, fw, 0.05);
                let o = 2.0 * PI * if up { 1.5 } else { 1.05 };
                for i in 0..2 {
                    self.v[i] += (o * o * (goal[i] - self.at[i]) - 1.9 * o * self.v[i]) * dt;
                }
                let (goal, o, z) = if up { (0.0, 2.0 * PI * 1.25, 0.62) } else { (seat + 0.12 * ease(d.t / 0.3), 2.0 * PI * 1.8, 0.9) };
                self.vy += (o * o * (goal - self.y) - 2.0 * z * o * self.vy) * dt;
                self.y = (self.y + self.vy * dt).min(0.12);
                let low = (-self.y / 0.45).clamp(0.0, 1.0);
                nod = if up { [0.50 * low, 0.80 * low - 0.06, 0.30 * low - 0.06] } else { [0.50, 0.85, 0.42] };
                (hz, soft) = (if up { 1.7 } else { 1.5 }, 0.66);
                (arm, ahz) = (if up { [0.10 - 0.55 * low, 0.10 + 0.25 * low, 0.3] } else { [0.95, 0.45, 0.35] }, 1.8);
                for f in &mut self.foot {
                    f.since += dt;
                    f.pitch += (0.0 - f.pitch) * (1.0 - (-dt / 0.05).exp());
                }
                if !up && d.t > 0.42 {
                    next(&mut d, Part::Up);
                } else if up && d.t > 0.62 && self.y.abs() < 0.10 {
                    // up again: the rest is standing
                    self.on = On::Both;
                    self.t = 0.0;
                    self.save = 0.0;
                    self.want = [0.0; 2];
                    self.there = true;
                    self.runs = false;
                    self.away = self.yaw.x;
                    self.rest = (self.rest.0 * 0.3, self.clock + 1.5);
                    self.shake = 1.0;
                }
            }
        }
        // (near the edge he scrabbles to a stop, in time)
        let w = self.v[0].signum();
        let room = if w > 0.0 { self.floor[1] - self.at[0] } else { self.at[0] - self.floor[0] } - 0.6;
        let safe = (2.0 * 26.0 * room.max(0.0)).sqrt();
        if self.v[0].abs() > safe {
            self.v[0] = w * safe.max(self.v[0].abs() - 40.0 * dt);
        }
        self.at = plus(self.at, self.v, dt);
        let x = self.at[0].clamp(self.floor[0] + 0.6, self.floor[1] - 0.6);
        if x != self.at[0] {
            self.at[0] = x;
            self.v[0] *= 1.0 - (20.0 * dt).min(1.0);
        }
        for f in &mut self.foot {
            f.at[0] = f.at[0].clamp(self.floor[0] + 0.28, self.floor[1] - 0.28);
        }
        self.lie.to(lies, 2.6, 1.0, dt);
        self.hips[0].to(nod[0], hz, soft, dt);
        self.chest[0].to(nod[1], hz * 0.92, soft, dt);
        self.head[0].to(nod[2], hz * 1.05, soft * 0.9, dt);
        // the ground stops him, and he bounces off it a little
        for (s, most) in [(&mut self.hips[0], 1.42), (&mut self.chest[0], 1.44), (&mut self.head[0], 1.16)] {
            if s.x * w > most && s.v * w > 0.0 {
                s.x = most * w;
                s.v *= -0.30;
            }
        }
        let gaze = if d.part == Part::Up { self.gaze(ask) } else { [self.yaw.x - 0.95 * self.yaw.x.sin() * if d.part == Part::Tip { 0.0 } else { 1.0 }, 0.0] };
        for s in self.hips[1..].iter_mut().chain(&mut self.chest[1..]) {
            s.to(0.0, 1.9, 0.6, dt);
        }
        // (dizzy: his head goes round)
        let giddy = if d.part == Part::Lie || d.part == Part::Sit && d.t < 0.8 { 0.09 } else { 0.0 };
        self.head[1].to(giddy * (self.clock * 5.0).sin(), 1.6, 0.6, dt);
        self.carry_head();
        self.head[2].to(0.6 * wrap(gaze[0] - self.yaw.x).clamp(-1.0, 1.0) + giddy * (self.clock * 5.0).cos(), 1.4, 0.7, dt);
        for e in &mut self.eyes {
            e.to(0.0, 5.0, 0.9, dt);
        }
        let flail = if d.part == Part::Tip { 0.30 } else { 0.0 };
        for k in 0..2 {
            let a = flail * (self.clock * 19.0 + k as f32 * 2.0).sin();
            self.arm[k][0].to(arm[0] + a, ahz, 0.55, dt);
            self.arm[k][1].to(arm[1] - a * 0.6, ahz, 0.55, dt);
            self.arm[k][2].to(arm[2], ahz, 0.65, dt);
        }
        self.scare.to(if d.part == Part::Tip { 1.0 } else { 0.0 }, 1.6, 0.9, dt);
        self.slow = self.v;
        self.was = self.v;
        self.pull = [0.0; 2];
        self.light(dt, 0.0, 0.0, 0.0);
        self.open(dt, if d.back { 0.60 } else { 0.75 });
        self.reach.to(0.0, 3.0, 1.0, dt);
        if self.shake < 1.0 || d.part != Part::Up {
            self.shake = 0.0;
            self.down = Some(d);
        }
    }

    /// his eyes for it: 0 as ever, 1 small with fright, 2 squeezed shut, 3 going round
    pub fn face(&self) -> u8 {
        match &self.down {
            Some(d) => match d.part {
                Part::Tip => 1,
                Part::Roll => 2,
                Part::Lie => 3,
                Part::Sit if d.t < 0.45 => 3,
                Part::Sit | Part::Over => 2,
                Part::Up => 0,
            },
            None if self.fed_up() => 4,
            None if self.shake > 0.25 => 2,
            None => u8::from(self.scared() > 0.45),
        }
    }
}
