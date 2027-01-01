//! What the desktop does to him (pet.rs): it puts him somewhere, moves the ground under him, and
//! says when he jumps. How his body takes it is worked out here, with the same springs.

use super::*;

/// jumps on the screen are much quicker than a body this size would be: his limbs get this much of it
const SOFT: f32 = 0.22;

/// where the desktop has him
#[derive(Clone, Copy, PartialEq, Default)]
pub(super) enum Carried {
    #[default]
    No,
    /// gets low for a jump, until it comes
    Low,
    /// up there: this fast (x, up), soft already
    Air(V2),
    /// on a wall, or hanging from something (live_act.rs)
    Wall(super::act::Wall),
    Hang(f32),
    /// in your hand, moved this fast (live_feel.rs)
    Held(V2),
}

impl Live {
    /// He stands there, as if he had always been there.
    pub fn stand(&mut self, x: f32) {
        let (clock, rng, walk) = (self.clock, self.rng, self.floor);
        *self = Live::new(x, rng);
        (self.clock, self.floor) = (clock, walk);
        self.glance.1 = clock + 0.6;
        self.rest = (0.3, clock + 2.0);
    }

    /// He is taken along, all of him.
    pub fn shift(&mut self, dx: f32) {
        self.at[0] += dx;
        for f in &mut self.foot {
            f.at[0] += dx;
        }
        if let Some(x) = &mut self.walk.halt {
            *x += dx;
        }
    }

    pub fn crouch(&mut self) {
        if self.carried == Carried::No {
            self.carried = Carried::Low;
            self.walk = Walk::default();
            (self.on, self.t) = (On::Low, 0.0);
        }
    }

    /// In the air, this fast (his own sizes a second; up is up), turned that way (0: to you).
    pub fn fly(&mut self, v: V2, way: f32) {
        if !matches!(self.carried, Carried::Air(_)) {
            self.walk = Walk::default();
            self.down = None;
            // (as low as he was: he takes it with him)
            self.lift = 1.0;
            self.y += 1.0;
            (self.on, self.t, self.runs, self.save) = (On::Up, 0.0, false, 0.0);
            for f in &mut self.foot {
                f.high += 1.0;
                (f.down, f.gone, f.left) = (false, 0.0, 0.75);
            }
        }
        self.carried = Carried::Air(v.map(|v| v * SOFT));
        self.away = way * 1.15;
    }

    /// Down again. `hard`: too hard to stay on his feet.
    pub fn touch(&mut self, hard: bool) {
        if matches!(self.carried, Carried::Wall(_) | Carried::Hang(_) | Carried::Held(_)) {
            self.off_wall();
            return;
        }
        let Carried::Air(v) = self.carried else { return };
        self.carried = Carried::No;
        self.y -= self.lift;
        for f in &mut self.foot {
            f.high = 0.0;
            f.pitch *= 0.3;
            (f.down, f.since, f.v) = (true, 0.0, [0.0; 2]);
        }
        self.lift = 0.0;
        (self.on, self.t, self.there, self.want) = (On::Both, 0.0, true, [0.0; 2]);
        self.v = [(v[0] * 0.35).clamp(-0.5, 0.5), 0.0];
        self.y = self.y.clamp(-0.10, 0.05);
        self.vy = (v[1] * 0.75).clamp(-2.6, -0.8);
        if hard {
            let way = if v[0].abs() > 0.1 { v[0].signum() } else if self.rand() < 0.5 { -1.0 } else { 1.0 };
            self.v[0] = way * 1.1;
            self.fall([way, 0.0]);
        }
    }

    pub(super) fn carry_on(&mut self, dt: f32, ask: &Ask) -> bool {
        match self.carried {
            Carried::No => return false,
            Carried::Wall(w) => self.cling(dt, w, ask),
            Carried::Hang(s) => self.dangles(dt, s, ask),
            Carried::Held(v) => self.swings(dt, v, ask),
            Carried::Low => {
                let gaze = self.gaze(ask);
                self.v = self.v.map(|v| v * (1.0 - 8.0 * dt));
                self.at = plus(self.at, self.v, dt);
                let o = 2.0 * PI * 2.2;
                self.vy += (o * o * (-0.42 - self.y) - 1.8 * o * self.vy) * dt;
                self.y += self.vy * dt;
                for f in &mut self.foot {
                    f.high += (0.0 - f.high) * (1.0 - (-dt / 0.03).exp());
                    f.pitch += (0.0 - f.pitch) * (1.0 - (-dt / 0.05).exp());
                    f.down = f.high < 0.02;
                }
                self.reaches(dt);
                self.upper(dt, gaze, false);
            }
            Carried::Air(v) => {
                let gaze = self.gaze(ask);
                // (stretches out of his crouch as he leaves the ground)
                let o = 2.0 * PI * 3.2;
                let bend = self.y - 1.0;
                self.y += (-o * bend) * dt * 0.5;
                self.yaw.to(self.away, 2.2, 1.0, dt);
                (self.v, self.vy) = ([v[0], 0.0], v[1]);
                self.feet(dt, false, false);
                self.drop.to(0.0, 4.0, 1.0, dt);
                self.upper(dt, gaze, false);
            }
        }
        true
    }

    /// He has got where he was sent, and stands.
    pub fn arrived(&self) -> bool {
        self.there && self.on == On::Both && !self.walk.on && self.v[0].abs() < 0.5 && self.down.is_none()
    }

    /// He gets somewhere.
    pub fn quick(&self) -> bool {
        self.v[0].abs() > 0.25 || self.in_air() || self.scare.x > 0.3
    }

    /// He goes along on his own feet: between two pictures his window waits, so that the foot he stands on stays put.
    pub fn steps(&self) -> bool {
        !self.in_air() && self.down.is_none() && self.v[0].abs() < 9.0
    }

    /// So many sixtieths of a second between two pictures (two at least: 30 a second), when he has moved this many pixels
    /// since the last: he lies still or only looks around for a good part of the day.
    pub fn gap(&self, far: f32) -> u32 {
        if self.quick() || far > 1.2 {
            2
        } else {
            3
        }
    }

    #[cfg(test)]
    pub fn say(&self) -> String {
        format!("at {:.2?} v {:.2?} want {:.2} {:?} t {:.2} there {} strolls {} halt {:?} shoved {:.1} yaw {:.2} away {:.2} floor {:.1?} down {}", self.at, self.v, self.want[0], self.on, self.t, self.there, self.walk.on, self.walk.halt, self.shoved, self.yaw.x, self.away, self.floor, self.down.is_some())
    }
}
