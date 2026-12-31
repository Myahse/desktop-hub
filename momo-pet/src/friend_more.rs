//! More with the taskbar's icons: a wave runs through them and throws the other one up, they pop up and
//! are jumped down again, two pull at one, one of them is a sled, and three make a tower that falls over.
//! (friend_desk.rs says how: Desktop Hub only draws them elsewhere for that long.)

use super::desk::{stands, Thing};
use super::play::{there, Icon, Prop};
use super::{Duo, Shows, What};
use crate::pet::{Pet, World};

/// An icon that stands or lies about by itself, and its place in the taskbar.
#[derive(Clone, Debug)]
pub struct Loose {
    pub icon: Icon,
    pub at: (f32, f32),
    pub rot: f32,
    v: (f32, f32),
    /// on its way home: since when, and from where
    home: Option<(f32, (f32, f32))>,
}

type Say<'a> = &'a dyn Fn(&str, &str) -> String;

fn app(i: &Icon) -> Thing {
    Thing { kind: "app".into(), id: i.id.trim_start_matches("bar:").into(), at: i.at, half: (i.half, i.half) }
}

impl Duo {
    pub(super) fn more_begin(&mut self, what: What, momo: &mut Pet, friend: &mut Pet, w: &World, body: f32, say: Say, out: &mut Vec<Shows>) {
        let f = w.floor;
        let on = |x: f32| x.clamp(f.x0 + body * 0.5, f.x1 - body * 0.5);
        let ends = self.play.keys.first().zip(self.play.keys.last()).map_or((0.0, 0.0), |(a, b)| (a.at.0, b.at.0));
        self.play.by = 0;
        match what {
            What::Wave => {
                momo.errand_go(f.id, on(ends.0 - body * 0.5));
                friend.errand_go(f.id, on(ends.1 + body * 0.5));
                self.play.left = 5;
                out.push(Shows::Sign(0, say("Hold on tight!", "Accroche-toi !"), 2.0));
            }
            What::Mole => {
                let third = (ends.1 - ends.0) / 4.0;
                momo.errand_go(f.id, on(ends.0 + third));
                friend.errand_go(f.id, on(ends.1 - third));
                self.play.left = 8;
                out.push(Shows::Sign(1, say("They pop up!", "Elles sortent !"), 2.0));
            }
            // (Tower)
            _ => {
                self.play.left = 0;
                self.play.more.clear();
                let mid = self.play.tiles.iter().map(|t| t.at.0).sum::<f32>() / self.play.tiles.len().max(1) as f32;
                let s = if mid < (f.x0 + f.x1) * 0.5 { 1.0 } else { -1.0 };
                self.play.spot = (on(mid + s * body * 1.5), s);
                friend.errand_go(f.id, on(mid + s * body * 2.4));
                out.push(Shows::Sign(0, say("Let's build a tower!", "On fait une tour !"), 2.4));
                self.n = 60;
            }
        }
    }

    /// Who has hit more often; then each bows out.
    pub(super) fn score(&mut self, momo: &mut Pet, friend: &mut Pet, out: &mut Vec<Shows>) {
        let [a, b] = self.play.wins;
        if a != b {
            out.push(Shows::Won(usize::from(b > a)));
        }
        out.push(Shows::Sign(usize::from(b >= a), format!("{} : {}", a.max(b), a.min(b)), 2.2));
        momo.game_steps(&[(if a >= b { "trophy" } else { "clap" }, 0.0)]);
        friend.game_steps(&[(if b >= a { "trophy" } else { "clap" }, 0.0)]);
        self.step(9);
    }

    pub(super) fn wave_on(&mut self, momo: &mut Pet, friend: &mut Pet, w: &World, body: f32, out: &mut Vec<Shows>, say: Say) {
        let t = self.play.t;
        let by = self.play.by;
        let (one, two) = if by == 0 { (&mut *momo, &mut *friend) } else { (&mut *friend, &mut *momo) };
        match self.n {
            0 if there(one) && there(two) && t > 0.3 => {
                one.game_jump(one.x, w.floor.y - body * 0.30);
                self.step(1);
            }
            // he comes down, and it runs through the icons
            1 if one.landed || t > 1.5 && stands(one) => {
                self.play.tries = 0;
                self.step(2);
            }
            2 => {
                let n = self.play.keys.len() as u32;
                let until = ((t * 17.0) as u32 + 1).min(n);
                while self.play.tries < until {
                    let i = self.play.tries as usize;
                    let k = self.play.keys[if by == 0 { i } else { n as usize - 1 - i }].clone();
                    self.push(&k, -0.75);
                    self.play.tries += 1;
                }
                if self.play.tries == n && stands(two) {
                    self.play.left -= 1;
                    self.play.by = 1 - by;
                    // up he goes, higher every time
                    let high = body * (0.40 + 0.10 * (5 - self.play.left) as f32);
                    two.game_jump(two.x, w.floor.y - high);
                    if self.play.left == 4 {
                        out.push(Shows::Sign(1, say("Whee!", "Ouiii !"), 1.4));
                    }
                    self.step(if self.play.left == 0 { 3 } else { 1 });
                } else if t > 6.0 {
                    self.step(3);
                }
            }
            3 if stands(one) && stands(two) && t > 0.5 => {
                one.game_steps(&[("laugh", 0.0)]);
                two.game_steps(&[("cheer", 0.0)]);
                out.push(Shows::Stars(0));
                out.push(Shows::Stars(1));
                self.step(9);
            }
            _ => {}
        }
    }

    pub(super) fn mole_on(&mut self, momo: &mut Pet, friend: &mut Pet, w: &World, body: f32, dt: f32, out: &mut Vec<Shows>, say: Say) {
        let t = self.play.t;
        let by = self.play.by;
        let luck = self.luck();
        let (one, two) = if by == 0 { (&mut *momo, &mut *friend) } else { (&mut *friend, &mut *momo) };
        match self.n {
            0 if stands(one) && stands(two) && (t > 0.25 && self.play.left < 8 || there(one) && there(two)) => {
                if self.play.left == 0 {
                    return self.score(momo, friend, out);
                }
                // one pops up not far from him, and not under the other one's feet
                let near = |k: &&Thing| (body * 0.35..body * 1.9).contains(&(k.at.0 - one.x).abs()) && (k.at.0 - two.x).abs() > body * 0.55;
                let all: Vec<Thing> = self.play.keys.iter().filter(near).cloned().collect();
                let Some(k) = all.get((luck * all.len() as f32) as usize).or(self.play.keys.first()).cloned() else { return };
                self.push(&k, -1.0);
                one.looks_at(k.at.0, w.floor.y);
                self.play.mole = Some(k);
                self.play.tries = 0;
                self.play.up_there = luck.fract() * 7.0 % 1.0 > 0.2;
                self.step(1);
            }
            // it looks about, until he comes down on it
            1 => {
                let Some(k) = self.play.mole.clone() else { return self.step(0) };
                let jumped = self.play.tries > 0;
                if (t / 0.2) as u32 != ((t - dt).max(0.0) / 0.2) as u32 && (!jumped || self.play.up_there) {
                    self.push(&k, -0.55);
                }
                // (they get quicker)
                if !jumped && t > 0.16 + 0.05 * self.play.left as f32 && stands(one) {
                    one.game_jump(k.at.0, w.floor.y);
                    self.play.tries = 1;
                } else if jumped && one.landed || t > 3.0 {
                    if self.play.up_there && t <= 3.0 {
                        self.push(&k, 1.0);
                        self.play.wins[by] += 1;
                        out.push(Shows::Pop((k.at.0, w.floor.y)));
                    } else {
                        out.push(Shows::Sign(by, say("Missed!", "Raté !"), 1.2));
                    }
                    (self.play.left, self.play.by) = (self.play.left - 1, 1 - by);
                    self.step(0);
                }
            }
            _ => {}
        }
    }

    /// Two at one icon (from 40 on), or on it (from 50 on); Momo has it in his arms.
    pub(super) fn share_on(&mut self, momo: &mut Pet, friend: &mut Pet, w: &World, body: f32, came: bool, dt: f32, out: &mut Vec<Shows>, say: Say) -> bool {
        let t = self.play.t;
        let f = w.floor;
        let Some(i) = self.play.icon.clone() else { return true };
        match self.n {
            40 => {
                let s = if friend.x < momo.x { -1.0 } else { 1.0 };
                friend.errand_go(f.id, momo.x + s * body * 0.74);
                out.push(Shows::Sign(1, say("Mine!", "À moi !"), 1.6));
                self.step(41);
            }
            41 if there(momo) && there(friend) && t > 0.3 => {
                momo.carries = false;
                momo.game_steps(&[("haul", 4.8)]);
                friend.game_steps(&[("haul", 4.8)]);
                self.play.up_there = self.luck() < 0.5;
                self.play.speed = (0.0, 0.0);
                self.step(42);
            }
            // to and fro, until one lets go
            42 => {
                let s = if friend.x < momo.x { -1.0 } else { 1.0 };
                let end = if self.play.up_there { s } else { -s };
                let v = body * (0.42 * (t * 2.9).cos() * (t / 0.8).min(1.0) + if t > 3.3 { 0.30 * end } else { 0.0 });
                momo.drift(v * dt);
                friend.drift(v * dt);
                let mid = (momo.x + friend.x) * 0.5 + s * body * 0.07;
                let y = f.y - body * 0.33 + 1.5 * (t * 31.0).sin();
                if let Some(p) = &mut self.play.prop {
                    let q = (t / 0.25).min(1.0);
                    p.at = (p.at.0 + (mid - p.at.0) * q, p.at.1 + (y - p.at.1) * q);
                    p.rot = 0.10 * (t * 2.9).sin();
                }
                let hold = i.half * 0.8;
                momo.hand_to(mid - s * hold, y);
                friend.hand_to(mid + s * hold, y);
                momo.looks_at(friend.x, friend.y - body * 0.5);
                friend.looks_at(momo.x, momo.y - body * 0.6);
                if t > 4.5 {
                    let won = usize::from(self.play.up_there);
                    let (one, two, way) = if won == 0 { (&mut *momo, &mut *friend, -s) } else { (&mut *friend, &mut *momo, s) };
                    one.carries = true;
                    one.jolt(way * 0.55);
                    one.game_steps(&[("carry", 1.3)]);
                    two.game_steps(&[("surprised", 0.0), ("laugh", 0.0)]);
                    out.push(Shows::Sign(won, say("Ha! Got it!", "Ha ! Je l'ai !"), 1.8));
                    out.push(Shows::Stars(won));
                    out.push(Shows::Won(won));
                    self.step(43);
                }
            }
            43 if there(momo) && there(friend) && t > 1.2 => {
                if self.play.up_there {
                    // (Kiko throws it back)
                    (self.play.by, self.play.left) = (1, 1);
                    self.apart(momo, friend, w, body);
                    self.step(0);
                } else {
                    self.step(33);
                }
            }
            // down with it: a sled, towards where there is more room
            50 => {
                let s = if momo.x < (f.x0 + f.x1) * 0.5 { 1.0 } else { -1.0 };
                self.play.spot = (momo.x + s * body * 0.70, s);
                momo.carries = false;
                let down = (self.play.spot.0, f.y - i.half * 0.36);
                self.play.fly(momo.holds_at(), down, 0.34, body * 0.12);
                momo.game_steps(&[("give", 0.5)]);
                friend.errand_go(f.id, self.play.spot.0 + s * body * 0.62);
                out.push(Shows::Sign(0, say("Get on!", "Monte dessus !"), 1.8));
                self.step(51);
            }
            51..=54 => {
                let (_, s) = self.play.spot;
                let top = f.y - i.half * 0.60;
                if came {
                    if let Some(p) = &mut self.play.prop {
                        (p.flat, p.rot) = (true, 0.0);
                    }
                }
                let Some(at) = self.play.prop.map(|p| p.at.0) else { return true };
                match self.n {
                    51 if there(friend) && there(momo) && t > 0.6 => {
                        self.play.tries += 1;
                        if self.play.tries > 5 {
                            self.step(55);
                            return false;
                        }
                        friend.game_jump(at, top - body * 0.05);
                        momo.errand_go(f.id, at - s * body * 0.54);
                        self.step(52);
                    }
                    52 => {
                        if friend.drops() && friend.y > top - body * 0.25 && (friend.x - at).abs() < body * 0.3 {
                            friend.surf(at, top, "idle");
                        } else if !friend.rides() && t > 2.0 && stands(friend) {
                            friend.errand_go(f.id, at + s * body * 0.62);
                            self.step(51);
                            return false;
                        }
                        if friend.rides() {
                            friend.surf(at, top, "idle");
                            if there(momo) && t > 0.9 {
                                momo.pushes = true;
                                momo.game_run(if s > 0.0 { f.x1 - body * 1.9 } else { f.x0 + body * 1.9 }, true);
                                out.push(Shows::Sign(1, say("Faster!", "Plus vite !"), 1.8));
                                self.play.speed = (0.0, 0.0);
                                self.step(53);
                            }
                        }
                    }
                    // he pushes, then lets it run
                    53 | 54 => {
                        let was = at;
                        let mut to = at;
                        if self.n == 53 {
                            let ahead = momo.x + s * body * 0.54;
                            to = if s > 0.0 { at.max(ahead) } else { at.min(ahead) };
                            self.play.speed.0 += ((to - was) / dt.max(0.004) - self.play.speed.0) * 0.1;
                            let far = (to - self.play.spot.0).abs();
                            if far > body * 4.0 || stands(momo) && t > 0.5 {
                                momo.pushes = false;
                                momo.game_steps(&[("cheer", 0.0)]);
                                self.play.speed.0 = s * body * 2.7;
                                self.step(54);
                            }
                        } else {
                            to += self.play.speed.0 * dt;
                            self.play.speed.0 *= (1.0 - 1.1 * dt).max(0.0);
                            let edge = if s > 0.0 { f.x1 - body * 1.3 } else { f.x0 + body * 1.3 };
                            if (edge - to) * s < 0.0 {
                                to = edge;
                                self.play.speed.0 = 0.0;
                            }
                            if self.play.speed.0.abs() < body * 0.25 {
                                friend.ride_end(s);
                                out.push(Shows::Stars(1));
                                self.step(55);
                            }
                        }
                        // (what it runs over goes down under it)
                        for k in self.play.bar.clone().iter().filter(|k| k.kind == "app" && k.id != app(&i).id && (k.at.0 - was) * (k.at.0 - to) < 0.0) {
                            self.push(k, 0.55);
                        }
                        let bump = if self.play.speed.0.abs() > body { 1.2 * (to * 0.21).sin() } else { 0.0 };
                        if let Some(p) = &mut self.play.prop {
                            (p.at, p.rot) = ((to, f.y - i.half * 0.36 + bump.min(0.0)), 0.02 * bump);
                        }
                        if self.n < 55 {
                            friend.surf(to, top + bump, "teeter");
                        }
                    }
                    _ => {}
                }
            }
            55 if stands(momo) && t > 0.5 => {
                let Some(p) = self.play.prop else { return true };
                momo.errand_go(f.id, p.at.0 + (momo.x - p.at.0).signum() * body * 0.36);
                self.step(56);
            }
            56 if there(momo) && t > 0.2 => {
                momo.game_steps(&[("give", 0.6)]);
                self.step(57);
            }
            57 => {
                let Some(p) = &mut self.play.prop else { return true };
                momo.hand_to(p.at.0, p.at.1);
                if t > 0.5 {
                    p.flat = false;
                    momo.carries = true;
                    if stands(friend) {
                        friend.game_steps(&[("cheer", 0.0)]);
                    }
                    self.step(33);
                }
            }
            _ => {}
        }
        false
    }

    pub(super) fn tower_on(&mut self, momo: &mut Pet, friend: &mut Pet, w: &World, body: f32, came: bool, dt: f32, out: &mut Vec<Shows>, say: Say) -> bool {
        let t = self.play.t;
        let f = w.floor;
        let (spot, s) = self.play.spot;
        let k = self.play.left as usize;
        // (in turns)
        let (one, two) = if k % 2 == 0 { (&mut *momo, &mut *friend) } else { (&mut *friend, &mut *momo) };
        // how the tower sways, more the higher
        let sway = |i: usize, much: f32, t: f32| much * i as f32 * (t * 4.3).sin();
        match self.n {
            60 if stands(one) && t > 0.15 => {
                let Some(i) = self.play.tiles.get(k).cloned() else { return true };
                one.errand_go(f.id, i.at.0 + s * body * 0.27);
                if two.waits() {
                    // (out of his way, and there to help)
                    two.errand_go(f.id, (spot + s * body * 0.85).clamp(f.x0 + body * 0.4, f.x1 - body * 0.4));
                }
                self.play.icon = Some(i);
                self.step(61);
            }
            61 if there(one) && t > 0.15 => {
                one.game_steps(&[("haul", 0.75)]);
                self.step(62);
            }
            62 => {
                let Some(i) = self.play.icon.clone() else { return true };
                one.hand_to(i.at.0, i.at.1 - i.half * 0.6);
                if t > 0.25 && t < 0.25 + dt * 1.5 {
                    self.push(&app(&i), -1.0);
                } else if t > 0.6 {
                    self.play.lifts.push((i.id.clone(), true));
                    self.play.up = true;
                    self.play.prop = Some(Prop { at: i.at, rot: 0.0, icon: true, paper: false, flat: false });
                    self.play.fly(i.at, (one.x, one.y - body * 0.33), 0.36, body * 0.35);
                    out.push(Shows::Pop((i.at.0, f.y)));
                    self.step(63);
                }
            }
            63 if came => {
                one.carries = true;
                one.errand_go(f.id, spot - s * body * 0.42);
                self.step(64);
            }
            64 if there(one) && t > 0.2 => {
                let half = self.play.icon.as_ref().map_or(20.0, |i| i.half);
                one.carries = false;
                one.game_steps(&[("throw", 0.0)]);
                let to = (spot + [0.0, 0.16, -0.12][k.min(2)] * half, f.y - half * (1.0 + 2.0 * k as f32));
                self.play.fly(one.holds_at(), to, 0.45, body * 0.30);
                self.step(65);
            }
            65 if came => {
                if let (Some(p), Some(icon)) = (self.play.prop.take(), self.play.icon.take()) {
                    self.play.more.push(Loose { icon, at: p.at, rot: 0.0, v: (0.0, 0.0), home: None });
                }
                self.play.up = false;
                self.play.left += 1;
                self.step(if self.play.left as usize == self.play.tiles.len().min(3) { 66 } else { 60 });
            }
            // and Kiko on top of it
            66 if there(momo) && there(friend) && t > 0.3 => {
                if (friend.x - spot).abs() > body * 1.1 || (friend.x - spot).abs() < body * 0.5 {
                    friend.errand_go(f.id, (spot + s * body * 0.8).clamp(f.x0 + body * 0.3, f.x1 - body * 0.3));
                    self.play.tries += 1;
                    if self.play.tries < 4 {
                        self.step(66);
                        return false;
                    }
                }
                momo.errand_go(f.id, spot - s * body * 0.95);
                let top = self.play.more.last().map_or(f.y, |l| l.at.1 - l.icon.half);
                friend.game_jump(spot, top - body * 0.06);
                self.step(67);
            }
            67 | 68 => {
                let much = body * 0.004 + if self.n == 68 { body * 0.022 * t } else { 0.0 };
                for (n, l) in self.play.more.iter_mut().enumerate() {
                    let home = spot + [0.0, 0.16, -0.12][n.min(2)] * l.icon.half;
                    l.at.0 = home + sway(n, much, t);
                    l.rot = sway(1, much, t) / body * 1.6;
                }
                let Some(l) = self.play.more.last() else { return true };
                let top = (l.at.0, l.at.1 - l.icon.half * 0.97);
                if friend.rides() {
                    friend.surf(top.0, top.1, if t > 1.3 && self.n == 68 { "teeter" } else if self.n == 68 { "hero" } else { "idle" });
                    if self.n == 67 {
                        out.push(Shows::Sign(1, say("I'm the king!", "C'est moi le roi !"), 2.2));
                        out.push(Shows::Stars(1));
                        if stands(momo) {
                            momo.game_steps(&[("clap", 0.0)]);
                        }
                        self.step(68);
                    } else if t > 2.7 {
                        // it goes over
                        friend.ride_end(s);
                        momo.game_steps(&[("surprised", 0.0), ("laugh", 0.0)]);
                        for (n, l) in self.play.more.iter_mut().enumerate() {
                            l.v = (s * body * (0.35 + 0.75 * n as f32), -body * (0.5 + 0.7 * n as f32));
                        }
                        self.step(69);
                    }
                } else if friend.drops() && friend.y > top.1 - body * 0.15 && (friend.x - top.0).abs() < body * 0.4 {
                    friend.surf(top.0, top.1, if t > 1.3 && self.n == 68 { "teeter" } else if self.n == 68 { "hero" } else { "idle" });
                } else if t > 3.0 {
                    self.step(69); // (he jumped past it)
                }
            }
            // they tumble down, and hop back to their places one after the other
            69 => {
                let mut back = vec![];
                for (n, l) in self.play.more.iter_mut().enumerate() {
                    if let Some((since, from)) = &mut l.home {
                        *since += dt;
                        let q = (*since / 0.55).min(1.0);
                        let to = l.icon.at;
                        l.at = (from.0 + (to.0 - from.0) * q, from.1 + (to.1 - from.1) * q - body * 0.8 * 4.0 * q * (1.0 - q));
                        l.rot = (to.0 - from.0).signum() * std::f32::consts::TAU * q;
                        if q >= 1.0 {
                            back.push(l.icon.id.clone());
                        }
                        continue;
                    }
                    l.v.1 += body * 14.0 * dt;
                    l.at = (l.at.0 + l.v.0 * dt, l.at.1 + l.v.1 * dt);
                    l.rot += l.v.0 / (body * 0.22) * dt;
                    let ground = f.y - l.icon.half;
                    if l.at.1 >= ground {
                        l.at.1 = ground;
                        l.v = (l.v.0 * 0.66, if l.v.1 > body * 1.2 { -0.38 * l.v.1 } else { 0.0 });
                        l.rot *= if l.v.1 == 0.0 { (1.0 - 14.0 * dt).max(0.0) } else { 0.6 };
                    }
                    if t > 1.7 + 0.35 * n as f32 {
                        l.home = Some((0.0, l.at));
                    }
                }
                self.play.more.retain(|l| !back.contains(&l.icon.id));
                self.play.lifts.extend(back.into_iter().map(|id| (id, false)));
                if self.play.more.is_empty() && stands(momo) && stands(friend) {
                    momo.game_steps(&[("cheer", 0.0)]);
                    friend.game_steps(&[("bow", 0.0)]);
                    self.step(9);
                }
            }
            _ => {}
        }
        false
    }
}

/// The icon lying flat, seen from the side: a board to sit on.
pub fn board(f: &crate::anim::Frame) -> crate::anim::Frame {
    let (w, thick) = (f.w, (f.h / 9).max(2));
    let flat = f.h * 26 / 100;
    let h = flat + thick;
    let mut px = vec![0u32; w * h];
    for y in 0..h {
        for x in 0..w {
            // (its lower edge once more below: how thick it is)
            let low = f.px[(((y.saturating_sub(thick)) * f.h / flat).min(f.h - 1)) * w + x];
            let top = if y < flat { f.px[(y * f.h / flat).min(f.h - 1) * w + x] } else { 0 };
            let dark = [0, 8, 16].iter().fold(low & 0xff00_0000, |c, sh| c | ((low >> sh & 255) * 6 / 10) << sh);
            px[y * w + x] = if top >> 24 > 120 { top } else { dark };
        }
    }
    crate::anim::Frame { w, h, px }
}
