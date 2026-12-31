//! What the two do with Desktop Hub's own things: they hop along the taskbar's icons like the keys of a
//! piano, pull one out and toss it, throw paper into the bin, play the ball against the island and bounce
//! on a widget. Each of them gives way under them, because Desktop Hub draws it so: nothing is opened,
//! moved, emptied or deleted, and what they take goes back to its place.

use super::play::{there, Icon, Prop};
use super::{Duo, Shows, What};
use crate::anim::Frame;
use crate::pet::{Ground, Pet, Spot, World};
use std::sync::Mutex;

/// Something on the taskbar, or the island: "app", "start", "bin", "music", "island".
#[derive(Clone, PartialEq, Debug)]
pub struct Thing {
    pub kind: String,
    pub id: String,
    /// its middle, and half its size
    pub at: (f32, f32),
    pub half: (f32, f32),
}

/// Something gives way: (what, which one, how hard to the right, how hard down).
pub type Push = (String, String, f32, f32);

/// The icons they hop along: a row of them, from left to right, not nearer to each other than a foot is wide.
fn keys(bar: &[Thing], w: &World, body: f32) -> Vec<Thing> {
    let mut v: Vec<Thing> = bar.iter().filter(|t| t.kind == "app" && (w.floor.x0 + body..w.floor.x1 - body).contains(&t.at.0)).cloned().collect();
    v.sort_by(|a, b| a.at.0.total_cmp(&b.at.0));
    let mut out: Vec<Thing> = vec![];
    for t in v {
        if out.last().is_none_or(|l| t.at.0 - l.at.0 > body * 0.3) {
            out.push(t);
        }
    }
    out.truncate(9);
    out
}

fn thing<'a>(bar: &'a [Thing], kind: &str) -> Option<&'a Thing> {
    bar.iter().find(|t| t.kind == kind)
}

/// He stands, not about to jump.
pub(super) fn stands(p: &Pet) -> bool {
    p.can_play() && !p.on_his_way() && !p.fell()
}

/// A widget wide enough for both.
fn widget(w: &World, body: f32, x: f32) -> Option<Ground> {
    let ok = |l: &&Ground| l.kind == Spot::Widget && l.x1 - l.x0 > body * 1.5 && l.y > body * 1.6;
    w.ledges.iter().filter(ok).min_by(|a, b| ((a.x0 + a.x1) * 0.5 - x).abs().total_cmp(&((b.x0 + b.x1) * 0.5 - x).abs())).copied()
}

impl Duo {
    pub(super) fn desk_can(&self, what: What, w: &World, body: f32, x: f32) -> bool {
        let bar = &self.play.bar;
        match what {
            What::Keys => keys(bar, w, body).len() >= 4,
            What::Wave => keys(bar, w, body).len() >= 5,
            What::Mole => keys(bar, w, body).len() >= 6,
            What::Tile | What::War | What::Sled => self.play.tile.is_some(),
            What::Tower => self.play.tiles.len() >= 3,
            What::Basket => thing(bar, "bin").is_some_and(|b| w.floor.x1 - w.floor.x0 > body * 6.0 && b.at.1 > w.floor.y - body * 0.3),
            What::Header => thing(bar, "island").is_some_and(|i| w.floor.y - i.at.1 > body * 3.0 && (w.floor.x0..w.floor.x1).contains(&i.at.0)),
            What::Bounce => widget(w, body, x).is_some(),
            _ => false,
        }
    }

    pub(super) fn push(&mut self, t: &Thing, down: f32) {
        self.play.pushes.push((t.kind.clone(), t.id.clone(), 0.0, down));
    }

    /// Whatever of Desktop Hub's one of them comes down on, or runs over, gives way. Every moment;
    /// `who`: 0 Momo, 1 his friend.
    pub fn tread(&mut self, who: usize, p: &Pet, w: &World) {
        let on = p.on_what();
        let size = if who == 0 { 1.0 } else { 0.7 };
        let (landed, runs) = (p.landed && p.can_play(), p.running() && p.can_play());
        let under = if on == Some(0) && (landed || runs) { self.play.bar.iter().position(|t| t.kind != "island" && (t.at.0 - p.x).abs() < t.half.0 + 2.0 && t.at.1 > w.floor.y - t.half.1) } else { None };
        if landed {
            if let Some(i) = under {
                let mut t = self.play.bar[i].clone();
                if t.kind == "bin" {
                    t.kind = "bin_rim".into(); // (only its rim: nothing falls in)
                }
                self.push(&t, 0.9 * size);
            } else if let Some(id) = on.filter(|i| *i <= -100) {
                // (its number in the list Desktop Hub sent: senses.rs)
                let across = w.ground(id, p.x).map_or(0.0, |g| (p.x - (g.x0 + g.x1) * 0.5) / (g.x1 - g.x0).max(1.0));
                self.play.pushes.push(("widget".into(), (-100 - id).to_string(), across * 0.6, 0.9 * size));
            }
        } else if let Some(i) = under.filter(|i| self.play.trod[who] != Some(*i) && self.play.bar[*i].kind != "bin") {
            let t = self.play.bar[i].clone();
            self.push(&t, 0.35 * size);
        }
        self.play.trod[who] = under;
    }

    pub(super) fn desk_begin(&mut self, what: What, momo: &mut Pet, friend: &mut Pet, w: &World, body: f32, say: &dyn Fn(&str, &str) -> String, out: &mut Vec<Shows>) {
        let f = w.floor;
        let on = |x: f32| x.clamp(f.x0 + body * 0.5, f.x1 - body * 0.5);
        self.play.wins = [0, 0];
        match what {
            What::Keys => {
                self.play.keys = keys(&self.play.bar, w, body);
                let (Some(a), Some(b)) = (self.play.keys.first(), self.play.keys.last()) else { return };
                momo.errand_go(f.id, on(a.at.0 - body * 0.6));
                friend.errand_go(f.id, on(b.at.0 + body * 0.6));
                out.push(Shows::Sign(0, say("Listen!", "Écoute !"), 2.0));
            }
            What::Wave | What::Mole | What::Tower => {
                self.play.keys = keys(&self.play.bar, w, body);
                self.more_begin(what, momo, friend, w, body, say, out);
            }
            What::Tile | What::War | What::Sled => {
                self.play.icon = self.play.tile.clone();
                let Some(i) = &self.play.icon else { return };
                let s = if i.at.0 < (f.x0 + f.x1) * 0.5 { 1.0 } else { -1.0 };
                momo.errand_go(f.id, on(i.at.0 - s * body * 0.27));
                friend.errand_go(f.id, on(i.at.0 + s * body * 0.75));
                out.push(Shows::Sign(1, say("That one!", "Celle-là !"), 2.0));
                self.n = 30;
            }
            What::Basket => {
                let Some(b) = thing(&self.play.bar, "bin").cloned() else { return };
                let s = if b.at.0 < (f.x0 + f.x1) * 0.5 { 1.0 } else { -1.0 };
                momo.errand_go(f.id, on(b.at.0 + s * body * 1.9));
                friend.errand_go(f.id, on(b.at.0 + s * body * 2.8));
                (self.play.by, self.play.left) = (0, 4);
                self.play.keys = vec![b];
                out.push(Shows::Sign(0, say("Bet I hit it!", "Pari que je marque !"), 2.2));
            }
            What::Header => {
                let Some(i) = thing(&self.play.bar, "island").cloned() else { return };
                let s = if momo.x < friend.x { -1.0 } else { 1.0 };
                momo.errand_go(f.id, on(i.at.0 + s * body * 1.4));
                friend.errand_go(f.id, on(i.at.0 - s * body * 1.4));
                (self.play.by, self.play.left) = (0, 4);
                self.play.keys = vec![i];
                out.push(Shows::Sign(0, say("Off the top!", "Contre le haut !"), 2.2));
            }
            _ => {
                let Some(g) = widget(w, body, momo.x) else { return };
                let mid = (g.x0 + g.x1) * 0.5;
                let s = if momo.x < friend.x { -1.0 } else { 1.0 };
                momo.errand_go(g.id, mid + s * body * 0.45);
                friend.errand_go(g.id, mid - s * body * 0.45);
                (self.play.by, self.play.left) = (0, 8);
                self.play.ledge = Some((g, s));
                out.push(Shows::Sign(1, say("Boing!", "Boing !"), 2.0));
            }
        }
    }

    /// Every moment of it. True: it is over.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn desk_on(&mut self, what: What, momo: &mut Pet, friend: &mut Pet, w: &World, body: f32, came: bool, dt: f32, out: &mut Vec<Shows>, say: &dyn Fn(&str, &str) -> String) -> bool {
        let t = self.play.t;
        let both = there(momo) && there(friend);
        // (the last bow, whatever it was)
        if self.n == 9 {
            return both && t > 0.5;
        }
        match what {
            What::Keys => {
                let n = self.play.keys.len();
                match self.n {
                    0 if both && t > 0.3 => {
                        self.play.left = 0;
                        self.step(1);
                    }
                    // he hops up the scale, and the little one down it
                    1 | 2 => {
                        let who = self.n as usize - 1;
                        let little = friend.x;
                        let p = if who == 0 { &mut *momo } else { &mut *friend };
                        let i = self.play.left as usize;
                        let key = |i: usize| if who == 0 { i } else { n - 1 - i };
                        if p.landed && i > 0 {
                            let at = self.play.keys[key(i - 1)].at;
                            out.push(Shows::Note((at.0, w.floor.y - body * 0.1)));
                        }
                        if stands(p) && t > 0.09 {
                            if i < n {
                                p.game_jump(self.play.keys[key(i)].at.0, w.floor.y);
                                self.play.left += 1;
                                self.step(self.n);
                            } else if who == 0 {
                                // (out of his way)
                                let far = little + body * 1.1;
                                p.errand_go(0, if far < w.floor.x1 - body * 0.5 { far } else { self.play.keys[0].at.0 - body * 0.6 });
                                self.play.left = 0;
                                out.push(Shows::Sign(1, say("My turn!", "À moi !"), 1.6));
                                self.step(2);
                            } else {
                                self.step(3);
                            }
                        } else if !stands(p) {
                            // (counted from when he stands)
                            self.play.t = 0.0;
                        }
                    }
                    // the last chord, both at once
                    3 if both => {
                        momo.game_jump(momo.x, w.floor.y);
                        friend.game_jump(friend.x, w.floor.y);
                        self.step(4);
                    }
                    4 if stands(momo) && stands(friend) && t > 0.3 => {
                        for t in self.play.keys.clone() {
                            self.push(&t, 0.8);
                            out.push(Shows::Note((t.at.0, w.floor.y - body * 0.1)));
                        }
                        momo.game_steps(&[("bow", 0.0)]);
                        friend.game_steps(&[("cheer", 0.0)]);
                        out.push(Shows::Stars(0));
                        self.step(9);
                    }
                    _ => {}
                }
            }
            What::Tile | What::War | What::Sled => return self.tug(what, momo, friend, w, body, came, dt, out, say),
            What::Wave => self.wave_on(momo, friend, w, body, out, say),
            What::Mole => self.mole_on(momo, friend, w, body, dt, out, say),
            What::Tower => return self.tower_on(momo, friend, w, body, came, dt, out, say),
            What::Basket => {
                let Some(bin) = self.play.keys.first().cloned() else { return true };
                let by = self.play.by;
                let (one, two) = if by == 0 { (&mut *momo, &mut *friend) } else { (&mut *friend, &mut *momo) };
                match self.n {
                    0 if both && t > 0.3 => {
                        self.play.prop = Some(Prop { at: one.holds_at(), rot: 0.0, icon: false, paper: true, flat: false });
                        one.carries = true;
                        one.looks_at(bin.at.0, bin.at.1);
                        one.game_steps(&[("carry", 0.7), ("throw", 0.0)]);
                        self.step(1);
                    }
                    1 => {
                        one.looks_at(bin.at.0, bin.at.1);
                        two.looks_at(bin.at.0, bin.at.1);
                        if one.carries && t > 1.01 {
                            one.carries = false;
                            let from = one.holds_at();
                            // (his friend's last one always goes in)
                            let hit = self.luck() < 0.55 || self.play.left == 1 && self.play.wins[1] == 0;
                            self.play.up_there = hit;
                            let rim = (from.0 - bin.at.0).signum() * bin.half.0 * 0.9;
                            let to = if hit { bin.at } else { (bin.at.0 + rim, bin.at.1 - bin.half.1) };
                            self.play.fly(from, to, 0.85, body * 0.95);
                        } else if came {
                            let mut b = bin.clone();
                            if self.play.up_there {
                                self.push(&b, 1.0);
                                self.play.prop = None;
                                self.play.wins[by] += 1;
                                out.push(Shows::Stars(by));
                                one.game_steps(&[("cheer", 0.0)]);
                                two.game_steps(&[("clap", 0.0)]);
                            } else {
                                b.kind = "bin_rim".into();
                                self.push(&b, 0.8);
                                self.play.speed = ((one.x - bin.at.0).signum() * body * 1.1, -body * 2.4);
                                one.game_steps(&[("facepalm", 0.0)]);
                                two.game_steps(&[("giggle", 0.0)]);
                            }
                            self.step(2);
                        } else if t > 5.0 {
                            return true;
                        }
                    }
                    2 => {
                        let still = self.play.prop.is_none() || self.bounce(w.floor.y - body * 0.06, body, dt);
                        if (still || t > 2.5) && both {
                            self.play.prop = None;
                            (self.play.left, self.play.by) = (self.play.left - 1, 1 - by);
                            if self.play.left > 0 {
                                self.step(0);
                                return false;
                            }
                            self.score(momo, friend, out);
                        }
                    }
                    _ => {}
                }
            }
            What::Header => {
                let Some(isl) = self.play.keys.first().cloned() else { return true };
                let by = self.play.by;
                let (one, two) = if by == 0 { (&mut *momo, &mut *friend) } else { (&mut *friend, &mut *momo) };
                let under = (isl.at.0, isl.at.1 + isl.half.1 + body * 0.10);
                match self.n {
                    0 if both && t > 0.2 => {
                        self.play.prop = Some(Prop { at: one.holds_at(), rot: 0.0, icon: false, paper: false, flat: false });
                        one.carries = true;
                        one.game_steps(&[("carry", 0.6), ("throw", 0.0)]);
                        self.step(1);
                    }
                    // up it goes
                    1 => {
                        one.looks_at(under.0, under.1);
                        two.looks_at(under.0, under.1);
                        if one.carries && t > 0.91 {
                            one.carries = false;
                            let from = one.holds_at();
                            let far = from.1 - under.1;
                            self.play.fly(from, under, (far / (body * 9.0)).clamp(0.4, 0.8), far * 0.14);
                        } else if came {
                            self.push(&isl, -1.0);
                            out.push(Shows::Pop(under));
                            let to = (two.x + (one.x - two.x).signum() * body * 0.12, two.holds_at().1 - body * 0.06);
                            let far = to.1 - under.1;
                            self.play.fly(under, to, (far / (body * 8.0)).clamp(0.5, 0.95), far * 0.2);
                            two.game_steps(&[("catch", 1.4)]);
                            self.step(2);
                        } else if t > 5.0 {
                            return true;
                        }
                    }
                    // and down to the other one
                    2 if came => {
                        self.play.left -= 1;
                        self.play.by = 1 - by;
                        if self.play.left > 0 {
                            two.carries = true;
                            two.game_steps(&[("carry", 0.7), ("throw", 0.0)]);
                            self.step(1);
                        } else {
                            self.play.prop = None;
                            momo.game_steps(&[("cheer", 0.0)]);
                            friend.game_steps(&[("clap", 0.0)]);
                            out.push(Shows::Stars(1 - by));
                            self.step(9);
                        }
                    }
                    _ => {}
                }
            }
            _ => {
                let Some(g) = self.play.ledge.and_then(|(g, _)| w.ground(g.id, momo.x)) else { return true };
                let up = |p: &Pet| p.on_what() == Some(g.id) && stands(p);
                match self.n {
                    0 if both && t > 0.3 => {
                        if !up(momo) || !up(friend) {
                            return t > 4.0;
                        }
                        momo.game_jump(momo.x, g.y - body * 0.25);
                        self.step(1);
                    }
                    // one comes down, and up goes the other one
                    1 => {
                        let (one, two) = if self.play.by == 0 { (&mut *momo, &mut *friend) } else { (&mut *friend, &mut *momo) };
                        if one.landed || t > 0.25 && up(one) {
                            if self.play.left == 0 {
                                momo.game_steps(&[("laugh", 0.0)]);
                                friend.game_steps(&[("cheer", 0.0)]);
                                out.push(Shows::Stars(1));
                                self.step(9);
                                return false;
                            }
                            // (higher every time)
                            let high = body * (0.25 + 0.06 * (8 - self.play.left) as f32);
                            two.game_jump(two.x, g.y - high);
                            self.play.left -= 1;
                            self.play.by = 1 - self.play.by;
                            self.step(1);
                        }
                    }
                    _ => {}
                }
            }
        }
        false
    }

    /// He pulls an icon out of the taskbar (and puts it back). In between they toss it: friend_play.rs.
    #[allow(clippy::too_many_arguments)]
    fn tug(&mut self, what: What, momo: &mut Pet, friend: &mut Pet, w: &World, body: f32, came: bool, dt: f32, out: &mut Vec<Shows>, say: &dyn Fn(&str, &str) -> String) -> bool {
        let t = self.play.t;
        let Some(i) = self.play.icon.clone() else { return true };
        let this = Thing { kind: "app".into(), id: i.id.trim_start_matches("bar:").into(), at: i.at, half: (i.half, i.half) };
        match self.n {
            30 if there(momo) && there(friend) && t > 0.2 => {
                momo.game_steps(&[("haul", 2.2)]);
                friend.game_steps(&[("point", 0.0), ("clap", 0.0)]);
                self.play.tries = 0;
                self.step(31);
            }
            // it sits fast: once, twice ...
            31 => {
                momo.hand_to(i.at.0, i.at.1 - i.half * 0.6);
                if self.play.tries < 2 && t > 0.6 + 0.5 * self.play.tries as f32 {
                    self.play.tries += 1;
                    self.push(&this, -1.0);
                } else if t > 1.7 {
                    self.play.lifts.push((i.id.clone(), true));
                    self.play.up = true;
                    self.play.prop = Some(Prop { at: i.at, rot: 0.0, icon: true, paper: false, flat: false });
                    self.play.fly(i.at, (momo.x, momo.y - body * 0.36), 0.42, body * 0.45);
                    out.push(Shows::Pop((i.at.0, w.floor.y)));
                    momo.game_steps(&[("catch", 0.6)]);
                    self.step(32);
                }
            }
            32 if came => {
                momo.carries = true;
                momo.game_steps(&[("carry", 0.5)]);
                out.push(Shows::Sign(0, say("Got it!", "Je l'ai !"), 1.6));
                (self.play.by, self.play.left, self.play.tries) = (0, 4, 0);
                match what {
                    What::War => self.step(40),
                    What::Sled => self.step(50),
                    _ => {
                        self.apart(momo, friend, w, body);
                        self.step(0);
                    }
                }
            }
            // back to its place with it
            33 => {
                let s = (momo.x - i.at.0).signum();
                momo.errand_go(w.floor.id, i.at.0 + s * body * 0.36);
                out.push(Shows::Sign(1, say("And back!", "Et on range !"), 1.8));
                self.step(34);
            }
            34 if there(momo) && t > 0.3 => {
                momo.carries = false;
                self.play.fly(momo.holds_at(), i.at, 0.4, body * 0.3);
                momo.game_steps(&[("give", 0.7)]);
                self.step(35);
            }
            35 => {
                momo.hand_to(i.at.0, w.floor.y);
                if came {
                    self.play.lifts.push((i.id, false));
                    (self.play.up, self.play.prop) = (false, None);
                    momo.game_steps(&[("nod", 0.0)]);
                    friend.game_steps(&[("cheer", 0.0)]);
                    self.step(9);
                }
            }
            0..=29 => {
                return self.toss(momo, friend, w, body, came, dt, out, say);
            }
            40.. => return self.share_on(momo, friend, w, body, came, dt, out, say),
            _ => {}
        }
        false
    }
}

// ---------------------------------------------------------------- what there is

struct Seen {
    things: Vec<Thing>,
    pid: u32,
    /// pictures of the icons (none: it has none)
    pics: Vec<(String, u32, Option<Frame>)>,
}

static BAR: Mutex<Seen> = Mutex::new(Seen { things: Vec::new(), pid: 0, pics: Vec::new() });

/// Desktop Hub says what is on its taskbar (ws.rs): `text` holds [[kind, id], ...].
pub fn set_bar(rects: &[[f32; 4]], text: &str, pid: u32) {
    let names: Vec<(String, String)> = serde_json::from_str(text).unwrap_or_default();
    let Ok(mut b) = BAR.lock() else { return };
    b.pid = pid;
    b.things = rects.iter().zip(names).take(60).map(|(r, (kind, id))| Thing { kind, id, at: ((r[0] + r[2]) * 0.5, (r[1] + r[3]) * 0.5), half: ((r[2] - r[0]) * 0.5, (r[3] - r[1]) * 0.5) }).collect();
}

/// All of it, as it is now (nothing while the taskbar is away or something else covers it).
pub fn bar() -> Vec<Thing> {
    let (v, pid) = match BAR.lock() {
        Ok(b) if !b.things.is_empty() => (b.things.clone(), b.pid),
        _ => return vec![],
    };
    let seen = v.iter().find(|t| t.kind == "start").is_none_or(|t| !super::play::covered(t.at, pid));
    if seen { v } else { vec![] }
}

/// Up to three of the taskbar's icons next to each other, with their pictures ready.
pub fn free_tiles(bar: &[Thing], luck: f32) -> Vec<Icon> {
    let mut apps: Vec<&Thing> = bar.iter().filter(|t| t.kind == "app" && t.half.1 > 6.0).collect();
    apps.sort_by(|a, b| a.at.0.total_cmp(&b.at.0));
    let from = (luck * apps.len().saturating_sub(2) as f32) as usize;
    let want: Vec<&Thing> = apps.into_iter().skip(from).take(3).collect();
    let Ok(mut b) = BAR.lock() else { return vec![] };
    // (only these are kept)
    b.pics.retain(|p| want.iter().any(|t| t.id == p.0 && (t.half.1 * 2.0) as u32 == p.1));
    let mut ask = vec![];
    let mut out = vec![];
    for t in want {
        let side = (t.half.1 * 2.0) as u32;
        match b.pics.iter().find(|p| p.0 == t.id) {
            Some(p) if p.2.is_some() => out.push(Icon { id: format!("bar:{}", t.id), at: t.at, half: t.half.1 }),
            Some(_) => {}
            None => {
                b.pics.push((t.id.clone(), side, None));
                ask.push((t.id.clone(), side));
            }
        }
    }
    drop(b);
    if !ask.is_empty() {
        let _ = std::thread::Builder::new().name("momo-tile".into()).spawn(move || {
            for (id, side) in ask {
                let Some(f) = crate::ws::ask_hub(serde_json::json!({ "do": "bar_picture", "name": id }), 6).and_then(|e| decode(e.text.as_deref()?, side as usize)) else { continue };
                if let Ok(mut b) = BAR.lock() {
                    b.pics.iter_mut().filter(|p| p.0 == id && p.1 == side).for_each(|p| p.2 = Some(crate::fx::twin(&f)));
                }
            }
        });
    }
    out
}

pub fn picture(id: &str) -> Option<Frame> {
    BAR.lock().ok()?.pics.iter().find(|p| p.0 == id)?.2.as_ref().map(crate::fx::twin)
}

/// A PNG written as text ("data:image/png;base64,..."), this big.
fn decode(uri: &str, side: usize) -> Option<Frame> {
    let text = uri.split_once("base64,")?.1;
    let (mut bytes, mut acc, mut bits) = (Vec::with_capacity(text.len() * 3 / 4), 0u32, 0);
    for c in text.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        (acc, bits) = (acc << 6 | v as u32, bits + 6);
        if bits >= 8 {
            bits -= 8;
            bytes.push((acc >> bits) as u8);
        }
    }
    let p = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png).ok()?;
    let p = p.resize(side as u32, side as u32, image::imageops::FilterType::Triangle).to_rgba8();
    let px = p.pixels().map(|q| {
        let [r, g, b, a] = q.0.map(u32::from);
        a << 24 | (r * a / 255) << 16 | (g * a / 255) << 8 | b * a / 255
    });
    Some(Frame { w: p.width() as usize, h: p.height() as usize, px: px.collect() })
}

/// A sheet of paper, crumpled into a ball.
pub fn paper(side: usize) -> Frame {
    let r = side as f32 * 0.5;
    let px = (0..side * side).map(|i| {
        let (x, y) = (((i % side) as f32 + 0.5 - r) / r, ((i / side) as f32 + 0.5 - r) / r);
        let (d, a) = (x.hypot(y), y.atan2(x));
        // (corners and creases)
        let edge = 0.90 + 0.06 * (a * 5.0).sin() + 0.04 * (a * 9.0 + 1.0).sin();
        let cover = ((edge - d) * r).clamp(0.0, 1.0);
        let fold = ((x * 5.0 + y * 2.0).sin() + (y * 6.0 - x * 3.0 + 1.3).sin()) * 0.5;
        let light = 0.88 + 0.10 * fold.signum() * fold.abs().sqrt() - 0.10 * (x * 0.5 + y * 0.7);
        let v = |c: f32| ((c * light).clamp(0.0, 255.0) * cover) as u32;
        ((cover * 255.0) as u32) << 24 | v(252.0) << 16 | v(250.0) << 8 | v(244.0)
    });
    Frame { w: side, h: side, px: px.collect() }
}
