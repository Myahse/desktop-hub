//! What Momo and his little friend do with each other and with the desktop itself: he looks after him when
//! he has fallen, pats and hugs him, takes him on his head, gives him a hand over the edge of a window,
//! plays ball with him, and gets an icon off the desktop to toss about (Desktop Hub only stops drawing
//! it for that long, and it goes back to its place; nothing is moved, opened or deleted).

use super::{Duo, Mood, Shows, Stage, What};
use crate::pet::{Ground, Pet, Spot, World};

/// An icon on the desktop that lies free: the middle of its picture.
#[derive(Clone, PartialEq, Debug)]
pub struct Icon {
    pub id: String,
    pub at: (f32, f32),
    pub half: f32,
}

/// What they play with, where it is now.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Prop {
    pub at: (f32, f32),
    pub rot: f32,
    pub icon: bool,
    /// a crumpled sheet of paper (else, and no icon: their ball)
    pub paper: bool,
    /// the icon lies flat: a sled
    pub flat: bool,
}

struct Trip {
    from: (f32, f32),
    to: (f32, f32),
    t: f32,
    secs: f32,
    arc: f32,
}

#[derive(Default)]
pub struct Play {
    /// since this step of it began
    pub(super) t: f32,
    pub(super) dt: f32,
    /// who has it, and how often it still goes to and fro
    pub(super) by: usize,
    pub(super) left: u32,
    trip: Option<Trip>,
    pub prop: Option<Prop>,
    pub(super) speed: (f32, f32),
    pub(super) icon: Option<Icon>,
    /// an icon lies free (friend.rs looks now and then)
    pub spare: Option<Icon>,
    /// for Desktop Hub: this icon is taken (true), or back in its place
    pub lifts: Vec<(String, bool)>,
    pub(super) up: bool,
    pub(super) ledge: Option<(Ground, f32)>,
    pub(super) tries: u32,
    // (friend_desk.rs)
    /// what there is on the taskbar, and an icon of it that can be had
    pub bar: Vec<super::desk::Thing>,
    pub tile: Option<Icon>,
    /// up to three of them that can be had
    pub tiles: Vec<Icon>,
    /// what stands and lies about by itself (friend_more.rs), where they build it, and what has popped up
    pub more: Vec<super::more::Loose>,
    pub(super) spot: (f32, f32),
    pub(super) mole: Option<super::desk::Thing>,
    /// the app in front (friend_app.rs), their way up in it and how far each has come, and where the ball goes next
    pub room: Option<super::app::Room>,
    pub(super) way: Vec<(isize, f32, f32)>,
    pub(super) done: [usize; 2],
    pub(super) rest: [f32; 2],
    pub(super) legs: Vec<(f32, f32)>,
    /// for Desktop Hub: these give way
    pub pushes: Vec<super::desk::Push>,
    /// what they play with there; who has scored how often; whether this one goes in
    pub(super) keys: Vec<super::desk::Thing>,
    pub(super) wins: [u32; 2],
    pub(super) up_there: bool,
    /// what each of them runs over
    pub(super) trod: [Option<usize>; 2],
    /// he fell; when he was last helped
    hurt: bool,
    clock: f32,
    helped: f32,
}

impl Play {
    pub fn new() -> Play {
        Play { helped: -99.0, ..Default::default() }
    }

    /// All of it over: the icon back in its place.
    pub fn end(&mut self, momo: &mut Pet, friend: &mut Pet) {
        if let (true, Some(i)) = (self.up, &self.icon) {
            self.lifts.push((i.id.clone(), false));
        }
        self.lifts.extend(self.more.drain(..).map(|l| (l.icon.id, false)));
        (self.up, self.icon, self.prop, self.trip, self.ledge, self.hurt) = (false, None, None, None, None, false);
        for p in [momo, friend] {
            p.carries = false;
            p.pushes = false;
            p.waits_for_hand = false;
            p.ride_end(1.0);
        }
    }

    /// Whether he has just fallen badly and somebody should come. Every moment.
    pub fn needs_help(&mut self, friend: &Pet, dt: f32) -> bool {
        self.clock += dt;
        let hurt = friend.fell();
        let now = hurt && !self.hurt && self.clock - self.helped > 40.0;
        self.hurt = hurt;
        if now {
            self.helped = self.clock;
        }
        now
    }

    pub fn taken(&self) -> Option<&str> {
        self.icon.as_ref().map(|i| i.id.as_str())
    }

    pub(super) fn fly(&mut self, from: (f32, f32), to: (f32, f32), secs: f32, arc: f32) {
        self.trip = Some(Trip { from, to, t: 0.0, secs, arc });
    }
}

/// A window they can both climb by its side, and which side (+1: its left one, inwards to the right).
fn climbable(w: &World, body: f32, x: f32) -> Option<(Ground, f32)> {
    let f = w.floor;
    let all = w.ledges.iter().filter(|l| l.id > 0 && l.kind == Spot::Window && l.y > body * 1.2 && f.y - l.y > body * 1.2 && f.y - l.bottom < body * 1.6 && l.x1 - l.x0 > body * 2.2);
    all.flat_map(|l| [(l, l.wall_l, 1.0f32), (l, l.wall_r, -1.0)])
        .filter_map(|(l, x, s)| x.filter(|x| (f.x0 + body..f.x1 - body).contains(&(x - s * body))).map(|x| (*l, s, x)))
        .min_by(|a, b| (a.2 - x).abs().total_cmp(&(b.2 - x).abs()))
        .map(|(l, s, _)| (l, s))
}

pub(super) fn there(p: &Pet) -> bool {
    p.can_play() && !p.on_his_way() && p.errand_did()
}

impl Duo {
    /// Can they do this here and now?
    pub(super) fn possible(&self, what: What, w: &World, body: f32, x: f32) -> bool {
        match what {
            What::Icon => self.play.spare.is_some(),
            What::Up => climbable(w, body, x).is_some(),
            _ if what.is_desk() => self.desk_can(what, w, body, x),
            _ if what.is_app() => self.app_can(what, w, body),
            _ => true,
        }
    }

    pub(super) fn step(&mut self, n: u32) {
        self.n = n;
        self.play.t = 0.0;
    }

    /// They stand before each other; it begins.
    pub(super) fn play_begin(&mut self, what: What, momo: &mut Pet, friend: &mut Pet, w: &World, body: f32, m: &Mood, out: &mut Vec<Shows>) {
        let say = |en: &str, f: &str| if m.fr { f.to_string() } else { en.to_string() };
        self.to(Stage::Act(what));
        (self.play.t, self.play.tries, self.play.trip) = (0.0, 0, None);
        match what {
            _ if what.is_desk() => self.desk_begin(what, momo, friend, w, body, &say, out),
            _ if what.is_app() => self.app_begin(what, momo, friend, w, body, &say, out),
            What::Help => {
                // (on his way while the little one still lies there)
                out.push(Shows::Sign(0, format!("{}!", super::name()), 1.4));
                self.beside(momo, friend, body);
                self.n = 10;
            }
            What::Pat | What::Hug => self.beside(momo, friend, body),
            What::Ride => {
                out.push(Shows::Sign(0, say("Hop on!", "Monte !"), 2.2));
                momo.game_steps(&[("nod", 0.0)]);
            }
            What::Up => {
                self.play.ledge = climbable(w, body, momo.x);
                let went = self.play.ledge.is_some_and(|(g, s)| momo.game_climb(&g, s, w));
                if went {
                    out.push(Shows::Sign(0, say("Up there!", "Là-haut !"), 2.0));
                } else {
                    self.to(Stage::Act(What::Hug));
                    self.beside(momo, friend, body);
                }
            }
            What::Icon => {
                self.play.icon = self.play.spare.clone();
                let Some(i) = &self.play.icon else { return self.to(Stage::Act(What::Hello)) };
                let (f, s) = (w.floor, if i.at.0 < (w.floor.x0 + w.floor.x1) * 0.5 { 1.0 } else { -1.0 });
                let at = |far: f32| (i.at.0 + s * far * body).clamp(f.x0 + body * 0.6, f.x1 - body * 0.6);
                momo.errand_go(f.id, at(1.5));
                friend.errand_go(f.id, at(3.2));
                out.push(Shows::Sign(1, say("Get it! Get it!", "Attrape ! Attrape !"), 2.4));
                self.n = 20;
            }
            _ => {
                (self.play.by, self.play.left) = (0, 5);
                self.apart(momo, friend, w, body);
            }
        }
    }

    /// Momo goes right up to him.
    fn beside(&mut self, momo: &mut Pet, friend: &Pet, body: f32) {
        let s = if momo.x < friend.x { -1.0 } else { 1.0 };
        let Some(id) = friend.on_what() else { return };
        momo.errand_go(id, friend.x + s * body * 0.47);
    }

    /// Room between them, to throw.
    pub(super) fn apart(&mut self, momo: &mut Pet, friend: &mut Pet, w: &World, body: f32) {
        let Some(g) = momo.on_what().and_then(|i| w.ground(i, momo.x)) else { return };
        let (a, b) = (g.x0 + body * 0.5, g.x1 - body * 0.5);
        let half = (body * 1.15).min((b - a).max(0.0) * 0.5);
        let mid = ((momo.x + friend.x) * 0.5).clamp(a + half, (b - half).max(a + half));
        let s = if momo.x < friend.x { -1.0 } else { 1.0 };
        momo.errand_go(g.id, mid + s * half);
        friend.errand_go(g.id, mid - s * half);
    }

    /// Every moment of it. True: it is over.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn play_on(&mut self, what: What, momo: &mut Pet, friend: &mut Pet, w: &World, body: f32, m: &Mood, dt: f32, out: &mut Vec<Shows>) -> bool {
        let say = |en: &str, f: &str| if m.fr { f.to_string() } else { en.to_string() };
        self.play.t += dt;
        self.play.dt = dt;
        let t = self.play.t;
        // what they play with: in somebody's arms, or on its way
        let mut came = false;
        if let Some(trip) = &mut self.play.trip {
            trip.t += dt;
            let q = (trip.t / trip.secs).min(1.0);
            let on = |a: f32, b: f32| a + (b - a) * q;
            let at = (on(trip.from.0, trip.to.0), on(trip.from.1, trip.to.1) - trip.arc * 4.0 * q * (1.0 - q));
            let way = (trip.to.0 - trip.from.0).signum();
            if let Some(p) = &mut self.play.prop {
                p.at = at;
                p.flat = false;
                p.rot = way * trip.t * if p.icon { std::f32::consts::TAU / trip.secs } else { 9.0 };
            }
            if q >= 1.0 {
                came = true;
                self.play.trip = None;
            }
        } else if momo.carries || friend.carries {
            let holder = if momo.carries { &*momo } else { &*friend };
            if let Some(p) = &mut self.play.prop {
                (p.at, p.rot) = (holder.holds_at(), 0.0);
            }
        }
        let long = match what {
            What::Icon | What::Tile | What::War | What::Sled | What::Tower => 110.0,
            What::Keys | What::Basket | What::Header | What::Bounce | What::Wave | What::Mole | What::Route | What::Cross | What::Squash | What::Slide => 75.0,
            What::Ball | What::Up => 60.0,
            _ => 40.0,
        };
        if self.since > long {
            return true;
        }
        match what {
            _ if what.is_desk() => return self.desk_on(what, momo, friend, w, body, came, dt, out, &say),
            _ if what.is_app() => return self.app_on(what, momo, friend, w, body, came, dt, out, &say),
            What::Help | What::Pat | What::Hug => match self.n {
                10 => {
                    if friend.can_play() && !friend.fell() {
                        friend.game_steps(&[("sit_down", 0.0), ("cry", 25.0)]);
                        out.push(Shows::Sign(1, say("Ouch!", "Aïe !"), 2.0));
                        self.step(0);
                    }
                }
                0 => {
                    if there(momo) && t > if what == What::Help { 1.6 } else { 0.3 } {
                        if what == What::Hug {
                            self.step(2);
                        } else {
                            momo.game_steps(&[("pat", 0.0)]);
                            self.step(1);
                        }
                    }
                }
                1 => {
                    let (h, s) = (friend.head_at(), (momo.x - friend.x).signum());
                    momo.hand_to(h.0 + s * body * 0.05, h.1 + body * 0.05);
                    if (0.8..0.8 + dt).contains(&t) {
                        out.push(Shows::Hearts(1));
                        if what == What::Pat {
                            friend.game_steps(&[("happy", 0.0)]);
                        } else {
                            out.push(Shows::Sign(0, say("There, there.", "Ça va aller."), 2.0));
                        }
                    }
                    if momo.errand_did() && t > 0.5 {
                        if what == What::Help {
                            // up you get
                            momo.game_steps(&[("give", 1.5)]);
                            friend.game_steps(&[("stand_up", 0.0)]);
                            self.step(5);
                        } else {
                            self.step(2);
                        }
                    }
                }
                5 => {
                    let h = friend.holds_at();
                    momo.hand_to(h.0 + (momo.x - friend.x).signum() * body * 0.16, h.1);
                    if there(momo) && there(friend) && t > 0.5 {
                        self.step(2);
                    }
                }
                2 => {
                    if there(friend) || t > 4.0 {
                        momo.game_steps(&[("embrace", 0.0)]);
                        friend.game_steps(&[("embrace", 0.0)]);
                        self.step(3);
                    }
                }
                3 => {
                    momo.hand_to(friend.x, friend.y - body * 0.30);
                    friend.hand_to(momo.x, momo.y - body * 0.34);
                    if (1.0..1.0 + dt).contains(&t) {
                        out.push(Shows::Hearts(0));
                    }
                    if there(momo) && there(friend) && t > 0.5 {
                        momo.game_steps(&[("nod", 0.0)]);
                        friend.game_steps(&[("cheer", 0.0)]);
                        self.step(4);
                    }
                }
                _ => return there(momo) && there(friend) && t > 0.5,
            },
            What::Ride => {
                // (he sits behind Momo's ears)
                let head = momo.head_at();
                let head = (head.0, head.1 + body * 0.07);
                match self.n {
                    0 => {
                        if there(momo) && there(friend) {
                            self.play.tries += 1;
                            if self.play.tries > 3 {
                                return true;
                            }
                            let s = if friend.x < momo.x { -1.0 } else { 1.0 };
                            if (momo.x - friend.x).abs() > body * 1.6 {
                                friend.errand_go(momo.on_what().unwrap_or(0), momo.x + s * body * 0.9);
                                self.step(0);
                            } else {
                                friend.game_jump(head.0, head.1);
                                self.step(1);
                            }
                        }
                    }
                    1 => {
                        if friend.drops() && friend.y > head.1 - body * 0.12 && friend.y < head.1 + body * 0.30 && (friend.x - head.0).abs() < body * 0.35 {
                            friend.ride(head.0, head.1);
                            out.push(Shows::Sign(1, say("Giddy up!", "Hue !"), 2.0));
                            self.step(2);
                        } else if t > 2.5 && there(friend) {
                            self.step(0);
                        }
                    }
                    2..=4 => {
                        friend.ride(head.0, head.1);
                        let mid = (w.floor.x0 + w.floor.x1) * 0.5;
                        let g = momo.on_what().and_then(|i| w.ground(i, momo.x));
                        if t > 0.9 && there(momo) {
                            if self.n == 4 {
                                friend.ride_end(if momo.x < mid { 1.0 } else { -1.0 });
                                out.push(Shows::Stars(1));
                                self.step(5);
                            } else if let Some(g) = g {
                                // there at a walk, and back at a run
                                let s = if (momo.x < (g.x0 + g.x1) * 0.5) == (self.n == 2) { 1.0 } else { -1.0 };
                                let to = (momo.x + s * body * if self.n == 2 { 3.2 } else { 4.2 }).clamp(g.x0 + body * 0.5, (g.x1 - body * 0.5).max(g.x0 + body * 0.5));
                                momo.game_run(to, self.n == 3);
                                self.step(self.n + 1);
                            }
                        }
                    }
                    5 => {
                        if there(friend) && t > 0.6 {
                            friend.game_steps(&[("cheer", 0.0)]);
                            momo.game_steps(&[("giggle", 0.0)]);
                            self.step(6);
                        }
                    }
                    _ => return there(momo) && there(friend) && t > 0.5,
                }
            }
            What::Up => {
                let Some((g, s)) = self.play.ledge.and_then(|(g, s)| w.ground(g.id, momo.x).map(|n| (n, s)).or(Some((g, s)))) else { return true };
                let edge = if s > 0.0 { g.wall_l.unwrap_or(g.x0) } else { g.wall_r.unwrap_or(g.x1) };
                match self.n {
                    0 => {
                        if momo.on_what() == Some(g.id) && momo.can_play() && !momo.climbs() {
                            momo.errand_go(g.id, edge + s * body * 0.42);
                            friend.waits_for_hand = true;
                            if !friend.game_climb(&g, s, w) {
                                return true;
                            }
                            self.step(1);
                        }
                    }
                    1 => {
                        if friend.at_the_edge() && there(momo) {
                            momo.game_steps(&[("give", 2.1)]);
                            out.push(Shows::Sign(0, say("Take my hand!", "Prends ma main !"), 1.8));
                            self.step(2);
                        } else if friend.on_what() == Some(g.id) {
                            self.step(3);
                        }
                    }
                    2 => {
                        let h = friend.holds_at();
                        momo.hand_to(h.0, h.1);
                        friend.waits_for_hand = t < 0.9;
                        if there(momo) && t > 0.5 {
                            // back, to make room for him
                            momo.errand_go(g.id, edge + s * body * 1.15);
                            self.step(3);
                        }
                    }
                    3 => {
                        if there(momo) && friend.on_what() == Some(g.id) && friend.can_play() && !friend.climbs() {
                            momo.game_steps(&[("cheer", 0.0)]);
                            friend.game_steps(&[("cheer", 0.0)]);
                            out.push(Shows::Hearts(1));
                            self.step(4);
                        }
                    }
                    _ => return there(momo) && there(friend) && t > 0.5,
                }
            }
            _ => return self.toss(momo, friend, w, body, came, dt, out, &say),
        }
        false
    }

    /// Ball, or an icon got down from the desktop.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn toss(&mut self, momo: &mut Pet, friend: &mut Pet, w: &World, body: f32, came: bool, dt: f32, out: &mut Vec<Shows>, say: &dyn Fn(&str, &str) -> String) -> bool {
        let t = self.play.t;
        let icon = self.play.icon.clone();
        match self.n {
            // each in his place
            0 => {
                if there(momo) && there(friend) && t > 0.2 {
                    if self.play.prop.is_none() {
                        self.play.prop = Some(Prop { at: momo.holds_at(), rot: 0.0, icon: false, paper: false, flat: false });
                    }
                    let one = if self.play.by == 0 { momo } else { friend };
                    one.carries = true;
                    one.game_steps(&[("carry", 0.6)]);
                    self.step(1);
                }
            }
            // one has it
            1 => {
                let (one, two) = if self.play.by == 0 { (&mut *momo, &mut *friend) } else { (&mut *friend, &mut *momo) };
                if t > 0.55 && one.can_play() && two.can_play() {
                    if self.play.left == 0 {
                        if let Some(i) = &icon {
                            // (one of the taskbar's: friend_desk.rs)
                            self.step(if i.id.starts_with("bar:") { 33 } else { 25 });
                        } else {
                            one.carries = false;
                            self.play.prop = None;
                            out.push(Shows::Stars(self.play.by));
                            one.game_steps(&[("bow", 0.0)]);
                            two.game_steps(&[("clap", 0.0)]);
                            self.step(9);
                        }
                    } else {
                        one.game_steps(&[("throw", 0.0)]);
                        self.step(2);
                    }
                }
            }
            // and throws it to the other one, who puts out his hands
            2 => {
                let last = self.play.left == 1 && self.play.by == 0 && icon.is_none();
                let (one, two) = if self.play.by == 0 { (&mut *momo, &mut *friend) } else { (&mut *friend, &mut *momo) };
                if one.carries && t > 0.31 {
                    one.carries = false;
                    // (the last one goes on his nose)
                    let h = two.head_at();
                    let to = if last { (h.0, h.1 + body * 0.18) } else { (two.x + (one.x - two.x).signum() * body * 0.15, two.holds_at().1 - body * 0.06) };
                    self.play.fly(one.holds_at(), to, 0.72, body * 0.55);
                    two.game_steps(&[("catch", if last { 0.6 } else { 1.1 })]);
                }
                if came {
                    self.play.left -= 1;
                    if last {
                        out.push(Shows::Stars(1));
                        out.push(Shows::Sign(1, say("Oof!", "Ouf !"), 1.5));
                        self.play.speed = ((momo.x - friend.x).signum() * body * 0.9, -body * 2.2);
                        friend.game_steps(&[("surprised", 0.0), ("giggle", 0.0)]);
                        momo.game_steps(&[("laugh", 0.0)]);
                        self.step(8);
                    } else {
                        self.play.by = 1 - self.play.by;
                        two.carries = true;
                        two.game_steps(&[("carry", 0.6)]);
                        self.step(1);
                    }
                } else if t > 4.0 {
                    return true;
                }
            }
            // it bounces away and comes to rest
            8 => {
                let ground = momo.on_what().and_then(|i| w.ground(i, momo.x)).map_or(w.floor.y, |g| g.y);
                let still = self.bounce(ground, body, dt);
                if (still || t > 3.0) && there(momo) && there(friend) {
                    self.play.prop = None;
                    return true;
                }
            }
            9 => return there(momo) && there(friend) && t > 0.5,
            // under the icon: he throws the ball at it
            20 => {
                if there(momo) && there(friend) && t > 0.3 {
                    self.play.prop = Some(Prop { at: momo.holds_at(), rot: 0.0, icon: false, paper: false, flat: false });
                    momo.carries = true;
                    momo.game_steps(&[("carry", 0.7), ("throw", 0.0)]);
                    self.step(21);
                }
            }
            21 => {
                let Some(i) = icon else { return true };
                momo.looks_at(i.at.0, i.at.1);
                friend.looks_at(i.at.0, i.at.1);
                if momo.carries && t > 1.01 {
                    momo.carries = false;
                    let far = (i.at.0 - momo.x).hypot(i.at.1 - momo.y);
                    self.play.fly(momo.holds_at(), i.at, (far / (body * 9.0)).clamp(0.4, 0.9), body * 0.25);
                }
                if came {
                    // it comes loose and falls
                    self.play.lifts.push((i.id.clone(), true));
                    self.play.up = true;
                    self.play.prop = Some(Prop { at: i.at, rot: 0.0, icon: true, paper: false, flat: false });
                    self.play.speed = ((momo.x - i.at.0) * 0.32, -body * 1.2);
                    out.push(Shows::Pop(i.at));
                    momo.game_steps(&[("cheer", 0.0)]);
                    friend.game_steps(&[("surprised", 0.0), ("clap", 0.0)]);
                    self.step(22);
                }
            }
            22 => {
                let half = icon.map_or(30.0, |i| i.half);
                let still = self.bounce(w.floor.y - half + body * 0.06, body, dt);
                if (still || t > 5.0) && there(momo) {
                    if let Some(p) = self.play.prop {
                        momo.errand_go(w.floor.id, p.at.0 + (momo.x - p.at.0).signum() * body * 0.36);
                    }
                    self.step(23);
                }
            }
            // he bends down for it
            23 => {
                if there(momo) && t > 0.2 {
                    momo.game_steps(&[("give", 0.7)]);
                    self.step(24);
                }
            }
            24 => {
                let Some(p) = self.play.prop else { return true };
                momo.hand_to(p.at.0, p.at.1);
                if t > 0.6 {
                    momo.carries = true;
                    momo.game_steps(&[("carry", 0.5)]);
                    (self.play.by, self.play.left) = (0, 4);
                    self.apart(momo, friend, w, body);
                    self.step(0);
                }
            }
            // and back up with it
            25 => {
                let Some(i) = icon else { return true };
                if there(momo) {
                    momo.game_steps(&[("throw", 0.0)]);
                    out.push(Shows::Sign(1, say("And back!", "Et on range !"), 1.8));
                    self.step(26);
                }
                momo.looks_at(i.at.0, i.at.1);
            }
            26 => {
                let Some(i) = icon else { return true };
                if momo.carries && t > 0.31 {
                    momo.carries = false;
                    self.play.fly(momo.holds_at(), i.at, 0.85, body * 0.4);
                }
                if came {
                    self.play.lifts.push((i.id, false));
                    (self.play.up, self.play.prop) = (false, None);
                    out.push(Shows::Pop(i.at));
                    momo.game_steps(&[("cheer", 0.0)]);
                    friend.game_steps(&[("clap", 0.0)]);
                    self.step(9);
                }
            }
            _ => return true,
        }
        false
    }

    /// It falls, bounces and rolls. True: it lies still.
    pub(super) fn bounce(&mut self, ground: f32, body: f32, dt: f32) -> bool {
        let (p, v) = (&mut self.play.prop, &mut self.play.speed);
        let Some(p) = p else { return true };
        v.1 += body * 14.0 * dt;
        p.at.0 += v.0 * dt;
        p.at.1 += v.1 * dt;
        p.rot += v.0 / (body * 0.2) * dt;
        if p.at.1 >= ground {
            p.at.1 = ground;
            v.0 *= 0.72;
            v.1 = if v.1 > body * 1.2 { -0.42 * v.1 } else { 0.0 };
            if p.icon {
                // (it comes to lie on its base)
                p.rot *= if v.1 == 0.0 { (1.0 - 14.0 * dt).max(0.0) } else { 0.6 };
            }
        }
        if v.1 == 0.0 && p.at.1 == ground {
            v.0 *= (1.0 - 4.0 * dt).max(0.0);
            return v.0.abs() < body * 0.05;
        }
        false
    }
}

// ---------------------------------------------------------------- the icons on the desktop

use crate::anim::Frame;
use std::sync::Mutex;

struct Known {
    icon: Icon,
    launch: String,
    pic: Option<Frame>,
    asked: bool,
}

/// Desktop Hub's icons, and its process.
static ICONS: Mutex<(Vec<Known>, u32)> = Mutex::new((Vec::new(), 0));

/// Desktop Hub says where its icons are (ws.rs): `text` holds [[id, what it opens], ...].
pub fn set_icons(rects: &[[f32; 4]], text: &str, pid: u32) {
    let names: Vec<(String, String)> = serde_json::from_str(text).unwrap_or_default();
    let Ok(mut all) = ICONS.lock() else { return };
    let mut old = std::mem::take(&mut all.0);
    all.1 = pid;
    for (r, (id, launch)) in rects.iter().zip(names).take(40) {
        let icon = Icon { id: id.clone(), at: ((r[0] + r[2]) * 0.5, (r[1] + r[3]) * 0.5), half: (r[3] - r[1]) * 0.5 };
        let was = old.iter().position(|k| k.icon.id == id && k.launch == launch && k.icon.half == icon.half).map(|i| old.swap_remove(i));
        let (pic, asked) = was.map_or((None, false), |k| (k.pic, k.asked));
        all.0.push(Known { icon, launch, pic, asked });
    }
}

/// One that no window covers, with its picture ready.
pub fn free_icon(luck: f32) -> Option<Icon> {
    let (icon, launch, ready, asked, pid) = {
        let all = ICONS.lock().ok()?;
        let k = all.0.get((luck * all.0.len() as f32) as usize)?;
        (k.icon.clone(), k.launch.clone(), k.pic.is_some(), k.asked, all.1)
    };
    if ready {
        return (!covered(icon.at, pid)).then_some(icon);
    }
    if !asked && icon.half > 8.0 {
        if let Ok(mut all) = ICONS.lock() {
            all.0.iter_mut().filter(|k| k.icon.id == icon.id).for_each(|k| k.asked = true);
        }
        // (Windows can take its time over a picture)
        let _ = std::thread::Builder::new().name("momo-icon".into()).spawn(move || {
            let side = (icon.half * 2.0) as u32;
            let Some(f) = crate::errand::icon(std::path::Path::new(&launch), (side * 2 / 3).max(16)) else { return };
            let f = tile(&f, side as usize);
            if let Ok(mut all) = ICONS.lock() {
                all.0.iter_mut().filter(|k| k.icon.id == icon.id).for_each(|k| k.pic = Some(crate::fx::twin(&f)));
            }
        });
    }
    None
}

pub fn picture(id: &str) -> Option<Frame> {
    if let Some(id) = id.strip_prefix("bar:") {
        return super::desk::picture(id);
    }
    ICONS.lock().ok()?.0.iter().find(|k| k.icon.id == id)?.pic.as_ref().map(crate::fx::twin)
}

/// Is something else than the desktop there?
pub fn covered(at: (f32, f32), pid: u32) -> bool {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowThreadProcessId, WindowFromPoint};
    unsafe {
        let mut p = 0;
        GetWindowThreadProcessId(WindowFromPoint(POINT { x: at.0 as i32, y: at.1 as i32 }), Some(&mut p));
        p != pid
    }
}

/// The icon on its glass tile, as Desktop Hub draws it.
pub fn tile(icon: &Frame, side: usize) -> Frame {
    let mut f = Frame { w: side, h: side, px: vec![0; side * side] };
    let (half, r) = (side as f32 * 0.5, side as f32 * 0.26);
    for y in 0..side {
        for x in 0..side {
            let d = |v: usize| ((v as f32 + 0.5 - half).abs() - half + r).max(0.0);
            let edge = r - d(x).hypot(d(y));
            let a = edge.clamp(0.0, 1.0) * if edge < 1.6 { 0.62 } else { 0.42 - 0.16 * y as f32 / side as f32 };
            f.px[y * side + x] = ((a * 255.0) as u32) * 0x0101_0101;
        }
    }
    let (ox, oy) = ((side.saturating_sub(icon.w)) / 2, (side.saturating_sub(icon.h)) / 2);
    for y in 0..icon.h.min(side) {
        for x in 0..icon.w.min(side) {
            let s = icon.px[y * icon.w + x];
            let under = &mut f.px[(y + oy) * side + x + ox];
            let rest = 255 - (s >> 24);
            *under = [0, 8, 16, 24].iter().fold(0, |c, sh| c | ((s >> sh & 255) + (*under >> sh & 255) * rest / 255).min(255) << sh);
        }
    }
    f
}

/// Their ball: soft, in their two colours.
pub fn ball(side: usize) -> Frame {
    let r = side as f32 * 0.5;
    let px = (0..side * side).map(|i| {
        let (x, y) = (((i % side) as f32 + 0.5 - r) / r, ((i / side) as f32 + 0.5 - r) / r);
        let d = x.hypot(y);
        let a = ((1.0 - d) * r).clamp(0.0, 1.0);
        let slice = ((y.atan2(x) / std::f32::consts::TAU + 0.5) * 6.0) as usize;
        let c = if d < 0.20 { [250.0, 246.0, 255.0] } else { [[150.0, 96.0, 226.0], [250.0, 246.0, 255.0], [92.0, 214.0, 170.0]][slice % 3] };
        // (lit from the upper left)
        let light = 0.80 + 0.26 * (1.0 - (x + 0.35).hypot(y + 0.4)).max(-0.7);
        let v = |c: f32| ((c * light).min(255.0) * a) as u32;
        ((a * 255.0) as u32) << 24 | v(c[0]) << 16 | v(c[1]) << 8 | v(c[2])
    });
    Frame { w: side, h: side, px: px.collect() }
}
