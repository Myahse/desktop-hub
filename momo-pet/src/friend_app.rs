//! What the two do inside whatever app is in front: up its buttons and panels like a climbing wall, the
//! ball against its sides, down its edge like a slide, and the one button nobody may touch.
//!
//! Windows' accessibility says where an app's parts are. Only their places, sizes and kinds are asked for:
//! never a name, never a text, and nothing inside a page or a document. Nothing is clicked, typed or moved.

use super::desk::stands;
use super::play::{there, Prop};
use super::{Duo, Shows, What};
use crate::pet::{Ground, Pet, Spot, World};
use std::sync::Mutex;
use std::time::Instant;

/// The app in front: its window, and what there is to stand on in it.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Room {
    pub id: isize,
    /// left, top, right, bottom
    pub at: [f32; 4],
    /// the upper edges of its parts: left, right, how high, its lower edge
    pub shelves: Vec<[f32; 4]>,
    /// the button that closes it
    pub close: (f32, f32),
}

/// The numbers of the shelves among the things to stand on.
const FIRST: isize = -10;
const MOST: usize = 60;

impl Room {
    pub fn grounds(&self) -> impl Iterator<Item = Ground> + '_ {
        self.shelves.iter().take(MOST).enumerate().map(|(i, s)| Ground { y: s[2], x0: s[0], x1: s[1], id: FIRST - i as isize, kind: Spot::Window, bottom: s[3], wall_l: None, wall_r: None })
    }
}

#[cfg(test)]
pub fn is_shelf(id: isize) -> bool {
    id <= FIRST && id > FIRST - MOST as isize
}

/// Of all the parts of a window, those with room for a foot and for somebody to stand; not one on the other.
pub fn sort_out(parts: &[[f32; 4]], win: [f32; 4], top: f32, floor: f32, body: f32) -> Vec<[f32; 4]> {
    let mut v: Vec<[f32; 4]> = parts
        .iter()
        .map(|p| [p[0].max(win[0]) + 3.0, p[2].min(win[2]) - 3.0, p[1], p[3]])
        .filter(|s| s[1] - s[0] > body * 0.45 && s[2] > top + body * 0.9 && s[2] > win[1] + body * 0.12 && s[2] < floor - body * 0.45 && s[2] < win[3] - 8.0)
        .collect();
    // (the narrow ones first: a button is more fun than the panel it sits on)
    v.sort_by(|a, b| (a[1] - a[0]).total_cmp(&(b[1] - b[0])));
    let mut out: Vec<[f32; 4]> = vec![];
    for s in v {
        let clash = out.iter().any(|o| (o[2] - s[2]).abs() < body * 0.32 && s[0] < o[1] + body * 0.2 && o[0] < s[1] + body * 0.2);
        if !clash && out.len() < MOST {
            out.push(s);
        }
    }
    out
}

/// The longest way up: every step within a jump.
fn way(room: &Room, w: &World, body: f32) -> Vec<(isize, f32, f32)> {
    let f = w.floor;
    let mut g: Vec<Ground> = room.grounds().filter(|g| g.x0 > f.x0 && g.x1 < f.x1 + 4.0).collect();
    g.sort_by(|a, b| b.y.total_cmp(&a.y));
    let aim = |from: f32, g: &Ground| {
        let m = (body * 0.22).min((g.x1 - g.x0) * 0.5);
        // (on a long one he lands a bit further along)
        let on = (g.x0 + m, (g.x1 - m).max(g.x0 + m));
        let to = from.clamp(on.0, on.1);
        if (to - from).abs() < body * 0.3 && on.1 - on.0 > body * 1.2 { if to + body * 0.9 < on.1 { to + body * 0.9 } else { to - body * 0.9 } } else { to }
    };
    let mut best: Vec<(usize, Option<usize>, f32)> = vec![];
    for (i, a) in g.iter().enumerate() {
        let mut b = if f.y - a.y < body * 2.6 { (1, None, (a.x0 + a.x1) * 0.5) } else { (0, None, 0.0) };
        for j in 0..i {
            let (n, _, x) = best[j];
            let to = aim(x, a);
            if n > 0 && n + 1 > b.0 && (body * 0.3..body * 2.4).contains(&(g[j].y - a.y)) && (to - x).abs() < body * 3.4 {
                b = (n + 1, Some(j), to);
            }
        }
        best.push(b);
    }
    let Some(mut i) = (0..g.len()).max_by_key(|i| best[*i].0) else { return vec![] };
    let mut out = vec![];
    if best[i].0 > 0 {
        loop {
            out.push((g[i].id, best[i].2, g[i].y));
            let Some(j) = best[i].1 else { break };
            i = j;
        }
    }
    out.reverse();
    out.truncate(7);
    out
}

/// All there is to stand on at that window: its upper edge, and its parts.
fn places<'a>(room: &'a Room, w: &'a World) -> impl Iterator<Item = Ground> + 'a {
    w.ledges.iter().filter(|g| g.id == room.id).copied().chain(room.grounds())
}

/// Where they can sit down to slide: (what it is, where along it, the edge they go down).
fn chute(room: &Room, w: &World, body: f32) -> Option<(Ground, f32)> {
    let [_, _, r, _] = room.at;
    let edge = r.min(w.floor.x1) - body * 0.16;
    let all = places(room, w).filter(|g| g.x1 > edge - body * 1.3 && g.x1 - g.x0 > body * 0.5 && w.floor.y - g.y > body * 2.0);
    all.min_by(|a, b| a.y.total_cmp(&b.y)).map(|g| (g, edge))
}

/// Where Kiko can reach the red button from.
fn reach(room: &Room, w: &World, body: f32) -> Option<Ground> {
    let (x, y) = room.close;
    let all = places(room, w).filter(|g| g.x0 - body * 0.3 < x && g.x1 + body * 0.6 > x && g.x1 - g.x0 > body * 2.4 && (-body * 0.35..body * 1.05).contains(&(g.y - y)));
    all.min_by(|a, b| (a.y - y).abs().total_cmp(&(b.y - y).abs()))
}

/// The part of the window's sides they can play against: left, right, upper edge, lowest point.
fn court(room: &Room, w: &World, body: f32) -> Option<[f32; 4]> {
    let [l, t, r, b] = room.at;
    let c = [l.max(w.floor.x0), r.min(w.floor.x1), t.max(0.0), b.min(w.floor.y)];
    (c[1] - c[0] > body * 4.2 && c[3] - c[2] > body * 1.6 && w.floor.y - c[3] < body * 1.2).then_some(c)
}

impl Duo {
    pub(super) fn app_can(&self, what: What, w: &World, body: f32) -> bool {
        let Some(room) = &self.play.room else { return false };
        match what {
            What::Route => way(room, w, body).len() >= 3,
            What::Cross => reach(room, w, body).is_some(),
            What::Squash => court(room, w, body).is_some(),
            What::Slide => chute(room, w, body).is_some(),
            _ => false,
        }
    }

    pub(super) fn app_begin(&mut self, what: What, momo: &mut Pet, friend: &mut Pet, w: &World, body: f32, say: &dyn Fn(&str, &str) -> String, out: &mut Vec<Shows>) {
        let f = w.floor;
        let on = |x: f32| x.clamp(f.x0 + body * 0.5, f.x1 - body * 0.5);
        let Some(room) = self.play.room.clone() else { return };
        self.play.done = [0, 0];
        match what {
            What::Route => {
                self.play.way = way(&room, w, body);
                let Some(a) = self.play.way.first() else { return };
                let s = if a.1 < (f.x0 + f.x1) * 0.5 { 1.0 } else { -1.0 };
                momo.errand_go(f.id, on(a.1 + s * body * 0.5));
                friend.errand_go(f.id, on(a.1 + s * body * 1.4));
                out.push(Shows::Sign(0, say("Up there! Follow me!", "Là-haut ! Suis-moi !"), 2.2));
            }
            What::Cross => {
                let Some(g) = reach(&room, w, body) else { return };
                friend.errand_go(g.id, (room.close.0 - body * 0.34).clamp(g.x0 + body * 0.2, g.x1 - body * 0.2));
                momo.errand_go(g.id, (room.close.0 - body * 1.9).max(g.x0 + body * 0.25));
                self.play.ledge = Some((g, 1.0));
            }
            What::Squash => {
                let Some(c) = court(&room, w, body) else { return };
                let mid = (c[0] + c[1]) * 0.5;
                let s = if momo.x < friend.x { -1.0 } else { 1.0 };
                let half = ((c[1] - c[0]) * 0.22).clamp(body * 0.9, body * 1.8);
                momo.errand_go(f.id, on(mid + s * half));
                friend.errand_go(f.id, on(mid - s * half));
                (self.play.by, self.play.left) = (0, 6);
                out.push(Shows::Sign(0, say("Off the walls!", "Contre les murs !"), 2.2));
            }
            _ => {
                let Some((g, edge)) = chute(&room, w, body) else { return };
                self.play.ledge = Some((g, edge));
                friend.errand_go(g.id, g.x1.min(edge) - body * 0.2);
                momo.errand_go(g.id, (g.x1.min(edge) - body * 0.9).max(g.x0 + body * 0.2));
                self.play.by = 1;
                out.push(Shows::Sign(1, say("A slide!", "Un toboggan !"), 2.0));
            }
        }
    }

    /// Every moment of it. True: it is over.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn app_on(&mut self, what: What, momo: &mut Pet, friend: &mut Pet, w: &World, body: f32, came: bool, dt: f32, out: &mut Vec<Shows>, say: &dyn Fn(&str, &str) -> String) -> bool {
        let t = self.play.t;
        let both = there(momo) && there(friend);
        if self.n == 9 {
            return both && t > 0.5;
        }
        let Some(room) = self.play.room.clone() else { return true };
        match what {
            What::Route => {
                let way = self.play.way.clone();
                let n = way.len();
                match self.n {
                    0 if both && t > 0.2 || t > 14.0 => self.step(1),
                    1 => {
                        // (is there room for both up there?)
                        let top = w.ground(way[n - 1].0, way[n - 1].1);
                        let wide = top.is_some_and(|g| g.x1 - g.x0 > body * 1.3);
                        for (who, p) in [&mut *momo, &mut *friend].into_iter().enumerate() {
                            let i = self.play.done[who];
                            let end = if who == 1 && !wide { n - 1 } else { n };
                            if !stands(p) {
                                continue;
                            }
                            if i < n && p.on_what() == Some(way[i].0) {
                                self.play.done[who] += 1;
                                out.push(Shows::Pop((p.x, p.y)));
                                self.play.rest[who] = 0.0;
                                continue;
                            }
                            self.play.rest[who] += dt;
                            let ahead = who == 0 || self.play.done[0] > i + 1 || self.play.done[0] >= n;
                            if i >= end || !ahead || self.play.rest[who] < 0.14 {
                                continue;
                            }
                            // (missed it: from where he came down, on foot if need be)
                            self.play.tries += 1;
                            let to = way[i];
                            let from = if i > 0 { Some(way[i - 1].0) } else { Some(0) };
                            let side = if who == 1 && i == n - 1 { let g = top.unwrap(); if to.1 + body * 0.75 < g.x1 { body * 0.7 } else { -body * 0.7 } } else { 0.0 };
                            if p.on_what() == from {
                                p.game_jump(to.1 + side, to.2);
                            } else {
                                p.errand_go(to.0, to.1 + side);
                            }
                            self.play.rest[who] = 0.0;
                        }
                        let k = self.play.done;
                        if k[0] >= n && k[1] >= if wide { n } else { n - 1 } && stands(momo) && stands(friend) && self.play.rest[1] > 0.1 {
                            momo.game_steps(&[("hero", 1.4)]);
                            friend.game_steps(&[("cheer", 0.0)]);
                            out.push(Shows::Sign(0, say("What a view!", "Quelle vue !"), 2.0));
                            out.push(Shows::Stars(0));
                            out.push(Shows::Stars(1));
                            self.step(2);
                        } else if self.play.tries > 5 * n as u32 || t > 45.0 {
                            self.step(2);
                        }
                    }
                    // down in one jump
                    2 if both && t > 1.6 || t > 8.0 => {
                        out.push(Shows::Sign(1, say("Down we go!", "Et on saute !"), 1.6));
                        self.play.room = None;
                        self.step(9);
                    }
                    _ => {}
                }
            }
            What::Cross => {
                let Some((g, _)) = self.play.ledge else { return true };
                let x = room.close;
                match self.n {
                    0 if both && t > 0.3 => {
                        // (one of them didn't get there)
                        if friend.on_what() != Some(g.id) {
                            return true;
                        }
                        friend.game_steps(&[("point", 0.0), ("haul", 3.4)]);
                        out.push(Shows::Sign(1, say("What does this one do?", "Il fait quoi, celui-là ?"), 2.2));
                        self.step(1);
                    }
                    // nearer and nearer
                    1 => {
                        friend.looks_at(x.0, x.1);
                        let q = ((t - 0.8) / 1.6).clamp(0.0, 1.0);
                        let from = (friend.x + body * 0.2, friend.y - body * 0.45);
                        // (never quite there)
                        let q = q * 0.84;
                        friend.hand_to(from.0 + (x.0 - from.0) * q, from.1 + (x.1 - from.1) * q);
                        momo.looks_at(friend.x, friend.y - body * 0.5);
                        if t > 1.9 && self.play.done[0] == 0 {
                            self.play.done[0] = 1;
                            momo.game_steps(&[("surprised", 0.5)]);
                            out.push(Shows::Sign(0, say("NO! Not that one!", "NON ! Pas celui-là !"), 1.8));
                        }
                        if t > 2.5 && self.play.done[0] == 1 {
                            self.play.done[0] = 2;
                            if momo.on_what() == friend.on_what() {
                                momo.errand_go(g.id, friend.x - body * 0.80);
                            }
                        }
                        if self.play.done[0] == 2 && (there(momo) && t > 2.8 || t > 5.0) {
                            if momo.on_what() == friend.on_what() && (friend.x - momo.x).abs() < body * 1.0 {
                                momo.game_steps(&[("haul", 1.7)]);
                                friend.game_steps(&[("haul", 1.7)]);
                                self.step(2);
                            } else {
                                friend.game_steps(&[("shrug", 0.0)]);
                                self.step(3);
                            }
                        }
                    }
                    // away from there with him
                    2 => {
                        let far = if momo.x - body * 0.5 > g.x0 { body * 0.55 } else { 0.0 };
                        let v = -far * (t / 0.6).min(1.0) * ((1.6 - t) / 0.3).clamp(0.0, 1.0);
                        momo.drift(v * dt);
                        friend.drift(v * dt);
                        let s = (friend.x - momo.x).signum();
                        momo.hand_to(friend.x - s * body * 0.24, friend.y - body * 0.30);
                        momo.looks_at(friend.x, friend.y - body * 0.5);
                        friend.hand_to(friend.x + body * 0.30, friend.y - body * 0.34);
                        friend.looks_at(x.0, x.1);
                        if t > 1.6 {
                            friend.game_steps(&[("giggle", 0.0)]);
                            self.step(3);
                        }
                    }
                    3 if there(momo) && t > 0.2 => {
                        // (not one in the other)
                        if (friend.x - momo.x).abs() < body * 0.6 && self.play.done[1] == 0 {
                            self.play.done[1] = 1;
                            momo.errand_go(g.id, (friend.x - body * 0.95).max(g.x0 + body * 0.2));
                            return false;
                        }
                        momo.game_steps(&[("facepalm", 0.0)]);
                        out.push(Shows::Sign(0, say("That one closes everything!", "Celui-là ferme tout !"), 2.4));
                        self.step(4);
                    }
                    4 if both && t > 1.0 => {
                        friend.game_steps(&[("shrug", 0.0)]);
                        out.push(Shows::Sign(1, say("Oops.", "Oups."), 1.4));
                        self.step(9);
                    }
                    _ if t > 20.0 => return true,
                    _ => {}
                }
            }
            What::Squash => {
                let Some(c) = court(&room, w, body) else { return true };
                let by = self.play.by;
                let (one, two) = if by == 0 { (&mut *momo, &mut *friend) } else { (&mut *friend, &mut *momo) };
                let s = if two.x > one.x { 1.0 } else { -1.0 };
                let r = body * 0.115;
                match self.n {
                    0 if both && t > 0.2 => {
                        self.play.prop = Some(Prop { at: one.holds_at(), rot: 0.0, icon: false, paper: false, flat: false });
                        one.carries = true;
                        one.game_steps(&[("carry", 0.6), ("throw", 0.0)]);
                        self.step(1);
                    }
                    1 => {
                        two.looks_at(one.x, one.y - body * 0.5);
                        if one.carries && t > 0.91 {
                            one.carries = false;
                            // over the other one's head against the wall behind; later against both walls,
                            // and against the upper edge where it is low enough
                            let from = one.holds_at();
                            let high = (w.floor.y - body * 1.9 - body * 0.5 * self.luck()).max(c[2] + r + body * 0.2).min(c[3] - r);
                            let near = if s > 0.0 { c[1] - r } else { c[0] + r };
                            let other = if s > 0.0 { c[0] + r } else { c[1] - r };
                            let roof = c[2] + r;
                            let mut legs = vec![];
                            if self.play.left <= 4 && w.floor.y - roof < body * 6.0 && w.floor.y - roof > body * 1.8 {
                                legs.push(((two.x + near) * 0.5, roof));
                                legs.push((near, (roof + body * 0.7).min(c[3] - r)));
                            } else {
                                legs.push((near, high));
                            }
                            if self.play.left <= 2 {
                                legs.push((other, (high + body * 0.25).min(c[3] - r)));
                            }
                            self.play.legs = legs;
                            let to = self.play.legs[0];
                            self.play.fly(from, to, (to.0 - from.0).hypot(to.1 - from.1) / (body * 8.5), body * 0.05);
                            self.step(2);
                        } else if t > 5.0 {
                            return true;
                        }
                    }
                    2 => {
                        if let Some(p) = self.play.prop {
                            two.looks_at(p.at.0, p.at.1);
                            one.looks_at(p.at.0, p.at.1);
                        }
                        if came {
                            let at = self.play.legs.remove(0);
                            out.push(Shows::Pop(at));
                            if let Some(to) = self.play.legs.first().copied() {
                                self.play.fly(at, to, ((to.0 - at.0).hypot(to.1 - at.1) / (body * 8.5)).max(0.1), 0.0);
                            } else {
                                let to = (two.x + (at.0 - two.x).signum() * body * 0.12, two.holds_at().1 - body * 0.06);
                                self.play.fly(at, to, ((to.0 - at.0).hypot(to.1 - at.1) / (body * 7.0)).max(0.35), body * 0.12);
                                two.game_steps(&[("catch", 1.4)]);
                                self.step(3);
                            }
                        }
                    }
                    3 if came => {
                        self.play.left -= 1;
                        self.play.by = 1 - by;
                        if self.play.left > 0 {
                            two.carries = true;
                            two.game_steps(&[("carry", 0.7), ("throw", 0.0)]);
                            self.step(1);
                        } else {
                            self.play.prop = None;
                            two.game_steps(&[("cheer", 0.0)]);
                            one.game_steps(&[("clap", 0.0)]);
                            out.push(Shows::Stars(1 - by));
                            self.step(9);
                        }
                    }
                    _ => {}
                }
            }
            _ => {
                let Some((g, edge)) = self.play.ledge else { return true };
                let by = self.play.by;
                let p = if by == 0 { &mut *momo } else { &mut *friend };
                match self.n {
                    0 if there(p) && t > 0.4 => {
                        if p.on_what() != Some(g.id) {
                            return true;
                        }
                        p.looks_at(edge + body, g.y + body);
                        self.play.spot = (p.x, p.y);
                        self.play.speed = (0.0, 0.0);
                        out.push(Shows::Sign(by, say("Wheee!", "Youhou !"), 1.6));
                        self.step(1);
                    }
                    // he sits down over the edge, and off he goes
                    1 => {
                        let from = self.play.spot;
                        let q = (t / 0.35).min(1.0);
                        let q = q * q * (3.0 - 2.0 * q);
                        if q >= 1.0 {
                            self.play.speed.1 = (self.play.speed.1 + body * 6.5 * dt).min(body * 7.0);
                            self.play.speed.0 += self.play.speed.1 * dt;
                        }
                        let y = from.1 + self.play.speed.0;
                        let end = room.at[3].min(w.floor.y) - body * 0.10;
                        // (a little to and fro, like on a rope)
                        p.surf(from.0 + (edge - from.0) * q + body * 0.02 * (y * 0.05).sin() * q, y.min(end) - body * 0.10 * (q * std::f32::consts::PI).sin(), "cheer");
                        if y >= end {
                            p.ride_end(-1.0);
                            out.push(Shows::Stars(by));
                            self.step(2);
                        }
                    }
                    2 if t > 0.8 => {
                        if by == 1 {
                            self.play.by = 0;
                            // (out of the way, and there to clap)
                            friend.errand_go(w.floor.id, (edge - body * 2.4).max(w.floor.x0 + body * 0.5));
                            momo.errand_go(g.id, g.x1.min(edge) - body * 0.2);
                            self.step(0);
                        } else if both {
                            momo.game_steps(&[("laugh", 0.0)]);
                            friend.game_steps(&[("cheer", 0.0)]);
                            self.step(9);
                        }
                    }
                    _ if t > 25.0 => return true,
                    _ => {}
                }
            }
        }
        false
    }
}

// ---------------------------------------------------------------- the window in front

/// What was found last, and when; and whether somebody is looking.
static SEEN: Mutex<(Option<Room>, Option<Instant>, bool)> = Mutex::new((None, None, false));

/// Look at the app in front, on a thread of its own (a slow app never holds him up).
pub fn look(floor: Ground, body: f32) {
    let Ok(mut s) = SEEN.lock() else { return };
    if s.2 || s.1.is_some_and(|t| t.elapsed().as_secs_f32() < 1.0) {
        return;
    }
    s.2 = true;
    drop(s);
    let done = |r: Option<Room>| {
        if let Ok(mut s) = SEEN.lock() {
            *s = (r, Some(Instant::now()), false);
        }
    };
    if std::thread::Builder::new().name("momo-room".into()).spawn(move || done(unsafe { find(floor, body) })).is_err() {
        done(None);
    }
}

/// What is known of it, if somebody looked in the last few seconds.
pub fn seen() -> Option<Room> {
    let s = SEEN.lock().ok()?;
    s.1.filter(|t| t.elapsed().as_secs_f32() < 12.0).and(s.0.clone())
}

pub fn looking() -> bool {
    SEEN.lock().is_ok_and(|s| s.2)
}

#[cfg(windows)]
use windows::Win32::{
    Foundation::*,
    Graphics::Dwm::*,
    System::Com::*,
    UI::{Accessibility::*, WindowsAndMessaging::*},
};

unsafe fn frame(h: HWND) -> RECT {
    let mut r = RECT::default();
    if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as *mut _, std::mem::size_of::<RECT>() as u32).is_err() {
        let _ = GetWindowRect(h, &mut r);
    }
    r
}

/// The app window that lies on top, on their screen: not one of their own, no bar and no bubble.
unsafe fn front(floor: &Ground) -> Option<HWND> {
    let own = std::process::id();
    let mut h = GetTopWindow(None).ok()?;
    for _ in 0..2000 {
        let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
        let plain = IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() && ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0 | WS_EX_TRANSPARENT.0) == 0 && GetWindowTextLengthW(h) > 0;
        if plain {
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            let mut hid = 0u32;
            let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut hid as *mut _ as *mut _, 4);
            let mut c = [0u16; 40];
            let n = GetClassNameW(h, &mut c).max(0) as usize;
            let shell = matches!(String::from_utf16_lossy(&c[..n]).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd");
            let r = frame(h);
            let mid = (r.left + r.right) as f32 * 0.5;
            if pid != own && hid == 0 && !shell && r.right - r.left > 300 && r.bottom - r.top > 200 && mid > floor.x0 && mid < floor.x1 && (r.top as f32) < floor.y {
                return Some(h);
            }
        }
        h = GetWindow(h, GW_HWNDNEXT).ok()?;
    }
    None
}

unsafe fn find(floor: Ground, body: f32) -> Option<Room> {
    let h = front(&floor)?;
    let r = frame(h);
    let at = [r.left as f32, r.top as f32, r.right as f32, r.bottom as f32];
    // the three buttons in its corner (some apps draw their own: then where they usually are)
    let (mut b, mut whole) = (RECT::default(), RECT::default());
    let _ = GetWindowRect(h, &mut whole);
    let known = DwmGetWindowAttribute(h, DWMWA_CAPTION_BUTTON_BOUNDS, &mut b as *mut _ as *mut _, std::mem::size_of::<RECT>() as u32).is_ok() && b.right - b.left > 40 && b.bottom - b.top > 10;
    let close = if known { ((whole.left + b.right) as f32 - (b.right - b.left) as f32 / 6.0, (whole.top + b.bottom) as f32 - (b.bottom - b.top) as f32 * 0.5) } else { (at[2] - 24.0, at[1].max(0.0) + 17.0) };
    let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
    let parts = parts(h).unwrap_or_default();
    if hr.is_ok() {
        CoUninitialize();
    }
    Some(Room { id: h.0 as isize, at, shelves: sort_out(&parts, at, at[1].max(0.0), floor.y, body), close })
}

/// Where the parts of a window are. Level by level, a few hundred at most and not for long, and never into
/// a page or a document.
unsafe fn parts(h: HWND) -> Option<Vec<[f32; 4]>> {
    let ui: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).ok()?;
    if let Ok(u) = windows::core::Interface::cast::<IUIAutomation2>(&ui) {
        let _ = u.SetConnectionTimeout(700);
        let _ = u.SetTransactionTimeout(700);
    }
    let ask = ui.CreateCacheRequest().ok()?;
    for p in [UIA_BoundingRectanglePropertyId, UIA_ControlTypePropertyId, UIA_IsOffscreenPropertyId] {
        ask.AddProperty(p).ok()?;
    }
    let all = ui.ControlViewCondition().ok()?;
    let began = Instant::now();
    let mut next = std::collections::VecDeque::from([(ui.ElementFromHandle(h).ok()?, 0)]);
    let (mut out, mut asked) = (vec![], 0);
    while let Some((e, deep)) = next.pop_front() {
        if asked > 90 || out.len() > 400 || began.elapsed().as_millis() > 600 {
            break;
        }
        asked += 1;
        let Ok(list) = e.FindAllBuildCache(TreeScope_Children, &all, &ask) else { continue };
        for i in 0..list.Length().unwrap_or(0).min(80) {
            let Ok(c) = list.GetElement(i) else { continue };
            if c.CachedIsOffscreen().is_ok_and(|o| o.as_bool()) {
                continue;
            }
            let (Ok(r), Ok(kind)) = (c.CachedBoundingRectangle(), c.CachedControlType()) else { continue };
            if r.right - r.left < 24 || r.bottom - r.top < 12 {
                continue;
            }
            if kind != UIA_TextControlTypeId {
                out.push([r.left as f32, r.top as f32, r.right as f32, r.bottom as f32]);
            }
            let inner = ![UIA_DocumentControlTypeId, UIA_EditControlTypeId, UIA_TextControlTypeId, UIA_ButtonControlTypeId, UIA_ListItemControlTypeId, UIA_DataItemControlTypeId, UIA_TreeItemControlTypeId, UIA_TabItemControlTypeId, UIA_ImageControlTypeId].contains(&kind);
            if inner && deep < 9 {
                next.push_back((c, deep + 1));
            }
        }
    }
    Some(out)
}

/// The app window that lies on top: which, where, and whether it fills the whole screen (a film, a talk).
pub fn in_front(floor: &Ground) -> Option<(isize, [f32; 4], bool)> {
    unsafe {
        let h = front(floor)?;
        let r = frame(h);
        Some((h.0 as isize, [r.left as f32, r.top as f32, r.right as f32, r.bottom as f32], crate::eyes::fullscreen(h)))
    }
}

/// The window is still there, on top, and hasn't moved.
pub fn same(room: &Room, floor: &Ground) -> bool {
    unsafe {
        let Some(h) = front(floor) else { return false };
        let r = frame(h);
        h.0 as isize == room.id && [r.left as f32, r.top as f32, r.right as f32, r.bottom as f32].iter().zip(room.at).all(|(a, b)| (a - b).abs() < 3.0)
    }
}

/// (by hand: what it finds in the window in front, and how long it takes; places only)
#[test]
#[ignore]
fn what_is_there() {
    let _ = unsafe { windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let floor = Ground::floor(1020.0, 0.0, 1920.0);
    for _ in 0..2 {
        let t = Instant::now();
        let r = unsafe { find(floor, 150.0) };
        let secs = t.elapsed().as_secs_f32();
        let Some(r) = r else { println!("no window"); return };
        println!("{secs:.2} s: window {:?}, {} shelves, close at {:?}", r.at, r.shelves.len(), r.close);
        println!("{:?}", r.shelves);
        let w = World { floor, ledges: r.grounds().collect(), ..super::tests::world(1.0) };
        println!("way {:?}; slide {:?}; reach {:?}; court {:?}; still the same {}", way(&r, &w, 150.0), chute(&r, &w, 150.0).map(|c| c.1), reach(&r, &w, 150.0).map(|g| g.y), court(&r, &w, 150.0), same(&r, &floor));
    }
}
