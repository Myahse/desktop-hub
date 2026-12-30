//! How Momo plays Zuma: from the balls he sees (where, which colour, how fast), which way to shoot.
//! Nothing here looks at the screen or moves the mouse.

type P = (f32, f32);

/// how wide a ball is in the game's own 640 x 480 picture
pub const WIDE: f32 = 32.0;

/// What a special ball does when it goes: a bomb, everything rolls slower for a while, or backwards; a steadier aim.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gift {
    Bomb,
    Slow,
    Back,
    Aim,
}

#[derive(Clone, Copy, Debug)]
pub struct Ball {
    pub at: P,
    pub colour: u8,
    /// pixels a second
    pub speed: P,
    /// there is a gap behind it: nothing pushes it, it stands (speed alone can't tell near the hole)
    pub stands: bool,
    /// which path it rolls on, how far along, and how far it still has to the hole
    pub lane: usize,
    pub s: f32,
    pub left: f32,
    pub gift: Option<Gift>,
    /// it is there only so many seconds from now: a ball in the air puts it there
    pub after: f32,
}

/// A shot in the air: what it is about to change.
#[derive(Clone, Copy, Debug)]
pub struct Coming {
    pub colour: u8,
    pub lane: usize,
    /// where the ball it touches is now, and whether it goes in ahead of it
    pub by: f32,
    pub ahead: bool,
    /// seconds until it is there
    pub lands: f32,
}

/// The balls as they will be once the shots in the air have landed. `at`: a place along a lane.
/// Only for shots that build, or make one group go; a domino is not worked out.
pub fn settle(balls: &mut Vec<Ball>, coming: &[Coming], at: impl Fn(usize, f32) -> P) {
    for c in coming {
        let near = |b: &Ball| (b.s - c.by).abs();
        let Some(hit) = balls.iter().filter(|b| b.lane == c.lane && near(b) < WIDE).min_by(|a, b| near(a).total_cmp(&near(b))).copied() else { continue };
        // the ones ahead make room
        let mut line: Vec<usize> = (0..balls.len()).filter(|&i| balls[i].lane == c.lane && (balls[i].s > hit.s || balls[i].s == hit.s && !c.ahead)).collect();
        line.sort_by(|&a, &b| balls[a].s.total_cmp(&balls[b].s));
        let new = if c.ahead { hit.s + WIDE } else { hit.s };
        let mut last = new;
        for i in line {
            let b = &mut balls[i];
            if b.s >= last + WIDE {
                break;
            }
            let on = last + WIDE - b.s;
            (b.s, b.left, b.after) = (b.s + on, b.left - on, c.lands);
            b.at = at(b.lane, b.s);
            last = b.s;
        }
        balls.push(Ball { at: at(c.lane, new), colour: c.colour, s: new, left: hit.left + hit.s - new, gift: None, after: c.lands, ..hit });
        // three of a colour go, and what was ahead of them stops
        let me = balls.len() - 1;
        let lines = chains(balls);
        let Some((line, k)) = lines.iter().find_map(|l| l.iter().position(|&i| i == me).map(|k| (l, k))) else { continue };
        let same = |k: &usize| balls[line[*k]].colour == c.colour;
        let a = (0..=k).rev().take_while(same).last().unwrap_or(k);
        let b = (k..line.len()).take_while(same).last().unwrap_or(k);
        if b - a >= 2 {
            for &i in &line[..a] {
                let b = &mut balls[i];
                b.at = (b.at.0 + b.speed.0 * c.lands, b.at.1 + b.speed.1 * c.lands);
                (b.speed, b.after, b.stands) = ((0.0, 0.0), c.lands, true);
            }
            let mut gone: Vec<usize> = line[a..=b].to_vec();
            gone.sort_unstable_by(|a, b| b.cmp(a));
            for i in gone {
                balls.swap_remove(i);
            }
        }
    }
}

/// how many seconds a ball he adds counts for
const PUSH: f32 = 1.5;

pub struct Table {
    /// part of the way is hidden: what he builds rolls out of sight, so he doesn't
    pub tunnels: bool,
    pub frog: P,
    /// the ball in his mouth, and the one on his back
    pub now: u8,
    pub next: u8,
    pub balls: Vec<Ball>,
    /// how fast a shot flies, pixels a second
    pub shot: f32,
    /// where shots still in the air are about to change things: leave it alone for now
    pub busy: Vec<Zone>,
    /// how fast the chain rolls on this level when nothing holds it up
    pub pace: f32,
    /// how far its front may still have to the hole, tunnels counted (nothing known: a big number)
    pub front: f32,
}

/// a piece of a lane, from - to
pub type Zone = (usize, f32, f32);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub aim: P,
    /// change the two balls over first
    pub swap: bool,
    pub worth: f32,
    /// what it will change
    pub zone: Zone,
    /// how far it flies before it touches
    pub flies: f32,
    /// how many groups go, one after the other
    pub times: usize,
    /// the ball it touches (how far along), and whether it goes in ahead of it
    pub by: f32,
    pub ahead: bool,
}

fn far(a: P, b: P) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// The balls as they stand in line: pieces of the chain, each from its front (nearest the hole) back.
pub fn chains(balls: &[Ball]) -> Vec<Vec<usize>> {
    let mut all: Vec<usize> = (0..balls.len()).collect();
    all.sort_by(|&a, &b| balls[a].lane.cmp(&balls[b].lane).then(balls[b].s.total_cmp(&balls[a].s)));
    let mut out: Vec<Vec<usize>> = vec![];
    for i in all {
        match out.last_mut() {
            Some(l) if l.last().is_some_and(|&j| balls[j].lane == balls[i].lane && balls[j].s - balls[i].s < WIDE * 1.25) => l.push(i),
            _ => out.push(vec![i]),
        }
    }
    out
}

/// a ball in a line, as the plan needs it
#[derive(Clone, Copy)]
struct Bead {
    colour: u8,
    /// what its gift is worth
    gift: f32,
    /// the frog can hit it from where it sits
    open: bool,
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Gain {
    gone: usize,
    /// how many times over
    times: usize,
    /// how many of its colour it meets
    met: usize,
    gifts: f32,
    /// the first of the line to go
    from: usize,
}

/// What a ball of this colour does at place `k` of a line; the line becomes what is left of it.
fn put(l: &mut Vec<Bead>, k: usize, colour: u8) -> Gain {
    l.insert(k, Bead { colour, gift: 0.0, open: true });
    let (mut at, mut c, mut g) = (k, colour, Gain::default());
    loop {
        let mut a = at;
        while a > 0 && l[a - 1].colour == c {
            a -= 1;
        }
        let mut b = at;
        while b + 1 < l.len() && l[b + 1].colour == c {
            b += 1;
        }
        let n = b + 1 - a;
        if g.times == 0 {
            g.met = n - 1;
        }
        if n < 3 {
            break;
        }
        g.gone += n;
        g.from = a;
        g.times += 1;
        g.gifts += l[a..=b].iter().map(|b| b.gift).sum::<f32>();
        l.drain(a..=b);
        // the two sides close up: once more if they match
        if a == 0 || a >= l.len() || l[a - 1].colour != l[a].colour {
            break;
        }
        (at, c) = (a, l[a].colour);
    }
    g
}

fn good(g: Gain) -> f32 {
    if g.gone == 0 { 0.0 } else { 6.0 + 2.0 * g.gone as f32 + 9.0 * (g.times - 1) as f32 + g.gifts }
}

/// What a domino is worth: its balls, and far more for every group that falls after the first (the game's own
/// points, in tens). Past the goal, more is not worth the wait.
fn prize(g: Gain, k: &Knobs) -> f32 {
    let t = g.times.min(k.goal as usize) as f32;
    if g.gone == 0 { 0.0 } else { g.gone as f32 + 5.0 * t * (t - 1.0) + g.gifts }
}

/// a run of one colour: (colour, how many, gifts, can be hit)
type Run = (u8, usize, f32, bool);

/// The best domino this line can become: one ball sets off a group, the two sides close up on each other,
/// go as well, and so on outwards. Every ball still to be added first costs time.
fn domino(l: &[Bead], k: &Knobs) -> f32 {
    let mut runs: Vec<Run> = vec![];
    for b in l {
        match runs.last_mut() {
            Some(r) if r.0 == b.colour => (r.1, r.2, r.3) = (r.1 + 1, r.2 + b.gift, r.3 || b.open),
            _ => runs.push((b.colour, 1, b.gift, b.open)),
        }
    }
    let mut best = 0.0f32;
    for (i, r) in runs.iter().enumerate().filter(|(_, r)| r.3) {
        let miss = 2usize.saturating_sub(r.1);
        out(&runs, i as i32 - 1, i + 1, Gain { gone: r.1.max(2) + 1, times: 1, gifts: r.2, ..Default::default() }, miss, k, &mut best);
    }
    best
}

fn out(runs: &[Run], a: i32, b: usize, g: Gain, cost: usize, k: &Knobs, best: &mut f32) {
    *best = best.max(prize(g, k) * 0.95f32.powi(cost as i32) - cost as f32 * k.cost);
    if g.times as f32 >= k.goal || cost > 9 {
        return;
    }
    let (l, r) = ((a >= 0).then(|| runs[a as usize]), runs.get(b).copied());
    let mut on = |a: i32, b: usize, have: usize, add: usize, gifts: f32| {
        let g = Gain { gone: g.gone + have + add, times: g.times + 1, gifts: g.gifts + gifts, ..Default::default() };
        out(runs, a, b, g, cost + add, k, best);
    };
    match (l, r) {
        (Some(l), Some(r)) if l.0 == r.0 => {
            let n = l.1 + r.1;
            if n >= 3 || l.3 || r.3 {
                on(a - 1, b + 1, n, 3usize.saturating_sub(n), l.2 + r.2);
            }
        }
        // two colours: some of the one put on the side of the other
        (l, r) => {
            let near = |x: Option<Run>| x.is_none_or(|x| x.3);
            if let Some(l) = l.filter(|_| near(r)) {
                on(a - 1, b, l.1, 3usize.saturating_sub(l.1).max(1), l.2);
            }
            if let Some(r) = r.filter(|_| near(l)) {
                on(a, b + 1, r.1, 3usize.saturating_sub(r.1).max(1), r.2);
            }
        }
    }
}

/// Near the hole the chain slows down, to less than a third of its speed (levels.xml: slowfactor; from where
/// to where: measured).
const SLOWS: (f32, f32) = (850.0, 650.0);
const SLOWEST: f32 = 0.28;

/// how fast it still goes this far from the hole
pub fn drag(left: f32) -> f32 {
    1.0 - (1.0 - SLOWEST) * ((SLOWS.0 - left) / (SLOWS.0 - SLOWS.1)).clamp(0.0, 1.0)
}

/// Seconds until the hole, from this far.
fn secs_to_hole(left: f32, pace: f32) -> f32 {
    let k = (1.0 - SLOWEST) / (SLOWS.0 - SLOWS.1);
    let ramp = left.clamp(SLOWS.1, SLOWS.0) - SLOWS.1;
    ((left - SLOWS.0).max(0.0) + ((SLOWEST + k * ramp) / SLOWEST).ln() / k + left.clamp(0.0, SLOWS.1) / SLOWEST) / pace
}

/// How far the chain can still roll before a ball is in the hole. A piece with a gap behind it stands still
/// until the rest comes up to it: it only takes up room.
fn room(t: &Table) -> f32 {
    let rolls = |b: &&Ball| !b.stands;
    let nearest = t.balls.iter().map(|b| b.left).fold(f32::MAX, f32::min);
    let mut lanes: Vec<usize> = t.balls.iter().map(|b| b.lane).collect();
    lanes.sort_unstable();
    lanes.dedup();
    lanes.iter().map(|&n| {
        let lane = || t.balls.iter().filter(move |b| b.lane == n);
        let all = lane().map(|b| b.left).fold(f32::MAX, f32::min);
        // (nothing seems to roll: the nearest one, to be safe)
        let head = lane().filter(rolls).map(|b| b.left).fold(f32::MAX, f32::min);
        if head == f32::MAX {
            return all;
        }
        // (the front of everything may be in a tunnel)
        let head = if head == nearest { head.min(t.front) } else { head };
        head - WIDE * lane().filter(|b| b.left < head && !rolls(b)).count() as f32
    }).fold(t.balls.is_empty().then_some(t.front).unwrap_or(f32::MAX), f32::min).max(0.0)
}

/// what throwing a ball away is worth: a little time lost
const AWAY: f32 = -0.5;
/// so many shots he thinks further about
const FEW: usize = 5;

/// How he weighs things.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Knobs {
    /// how much the ball after this one counts
    ahead: f32,
    /// how much a domino in the making counts
    plan: f32,
    /// what a ball spent on it costs
    cost: f32,
    /// how many groups he wants to fall in one go
    goal: f32,
    /// how many seconds before the front of the chain is in the hole he starts to hurry
    near: f32,
    /// how many seconds the whole way must last before he builds at all
    slow: f32,
    /// what a gift that gives time is worth
    time: f32,
    /// how many seconds of the whole way he counts for each group of a domino
    each: f32,
    /// how often a ball goes in on the other side than he meant: every shot is worth what both come to
    #[serde(default = "none")]
    miss: f32,
    /// how much counts what the ball after this one could then build
    #[serde(default = "none")]
    deep: f32,
    /// the rules he made up himself (rules.rs)
    #[serde(default)]
    pub rules: crate::rules::Rules,
}

fn none() -> f32 {
    0.0
}

impl Knobs {
    /// as he plays now: what he found out by practising (school.rs), else as he came
    pub fn now() -> Knobs {
        #[cfg(test)]
        if let Ok(v) = std::env::var("KNOBS") {
            if let Some(p) = v.strip_prefix('@') {
                return serde_json::from_str::<Knobs>(&std::fs::read_to_string(p).unwrap()).unwrap().sane();
            }
            return Knobs::of(&v);
        }
        (*MINE.lock().unwrap_or_else(|e| e.into_inner())).unwrap_or(KNOBS)
    }

    #[cfg(test)]
    pub fn of(v: &str) -> Knobs {
        let e: Vec<f32> = v.split(',').map(|v| v.parse().unwrap()).collect();
        Knobs { ahead: e[0], plan: e[1], cost: e[2], goal: e[3], near: e[4], slow: e[5], time: e[6], each: e[7], miss: e.get(8).copied().unwrap_or(0.0), deep: e.get(9).copied().unwrap_or(0.0), rules: Default::default() }
    }

    /// Plays like this from now on (never far from what makes sense).
    pub fn keep(self) {
        *MINE.lock().unwrap_or_else(|e| e.into_inner()) = Some(self.sane());
    }

    /// As he was made.
    pub fn made() -> Knobs {
        KNOBS
    }

    pub fn plain() {
        *MINE.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    #[cfg(test)]
    pub fn with_rules(self, rules: crate::rules::Rules) -> Knobs {
        Knobs { rules, ..self }
    }

    fn all(&mut self) -> [(&mut f32, f32, f32); 10] {
        [(&mut self.ahead, 0.0, 1.2), (&mut self.plan, 0.4, 1.0), (&mut self.cost, 1.0, 20.0), (&mut self.goal, 4.0, 14.0), (&mut self.near, 20.0, 90.0), (&mut self.slow, 5.0, 40.0), (&mut self.time, 4.0, 60.0), (&mut self.each, 2.0, 8.0), (&mut self.miss, 0.0, 0.5), (&mut self.deep, 0.0, 1.5)]
    }

    pub fn sane(mut self) -> Knobs {
        let was = KNOBS;
        for ((v, lo, hi), (d, ..)) in self.all().into_iter().zip({ was }.all()) {
            *v = if v.is_finite() { v.clamp(lo, hi) } else { *d };
        }
        self.rules = self.rules.sane();
        self
    }

    /// One of the eight settings, so much more or less.
    pub fn turned(mut self, i: usize, by: f32) -> Knobs {
        if let Some((v, ..)) = self.all().get_mut(i) {
            **v *= by;
        }
        self.sane()
    }
}

static MINE: std::sync::Mutex<Option<Knobs>> = std::sync::Mutex::new(None);

const KNOBS: Knobs = Knobs { ahead: 0.3, plan: 0.7, cost: 8.0, goal: 7.0, near: 50.0, slow: 25.0, time: 16.0, each: 5.0, miss: 0.4, deep: 0.5, rules: crate::rules::Rules::NONE };

/// The best the ball after this one can do.
fn after(lines: &[Vec<Bead>], but: usize, own: &[Bead], colour: u8) -> f32 {
    let mut best = 0.0f32;
    for (n, l) in lines.iter().enumerate() {
        let l = if n == but { own } else { l };
        for k in 0..l.len() {
            // (next to one of its colour, or it clears nothing)
            if l[k].open && l[k].colour == colour && (k > 0 && l[k - 1].colour == colour || k + 1 < l.len() && l[k + 1].colour == colour) {
                best = best.max(good(put(&mut l.to_vec(), k, colour)));
            }
        }
    }
    best
}

/// What the ball after this one can build at best on this line: what it sets off, and the plan it leaves.
fn builds(l: &[Bead], colour: u8, k: &Knobs) -> f32 {
    let mut best = 0.0f32;
    for i in 0..=l.len() {
        // (anywhere in a run comes to the same)
        let twin = i > 0 && i < l.len() && l[i - 1].colour == l[i].colour && (l[i].colour != colour || l[i - 1].open);
        if twin || !(i > 0 && l[i - 1].open || i < l.len() && l[i].open) {
            continue;
        }
        let mut own = l.to_vec();
        let g = put(&mut own, i, colour);
        best = best.max(prize(g, k) + k.plan * domino(&own, k));
    }
    best
}

pub fn choose(t: &Table) -> Option<Shot> {
    choose_as(t, Knobs::now())
}

pub fn choose_as(t: &Table, mut k_: Knobs) -> Option<Shot> {
    // (no bigger plan than the level leaves time for)
    let whole = t.balls.iter().map(|b| b.s + b.left).fold(f32::MAX, f32::min);
    let whole = secs_to_hole(whole, t.pace.max(20.0));
    k_.goal = k_.goal.min((whole / k_.each).floor()).max(3.0);
    let lines = chains(&t.balls);
    let mut home = vec![(0, 0); t.balls.len()];
    for (l, line) in lines.iter().enumerate() {
        for (k, &i) in line.iter().enumerate() {
            home[i] = (l, k);
        }
    }
    let open = |i: usize| {
        let b = t.balls[i].at;
        let n = far(t.frog, b).max(1.0);
        let w = ((b.0 - t.frog.0) / n, (b.1 - t.frog.1) / n);
        !t.balls.iter().enumerate().any(|(j, o)| {
            let v = (o.at.0 - t.frog.0, o.at.1 - t.frog.1);
            let along = v.0 * w.0 + v.1 * w.1;
            j != i && along > 0.0 && along < n - 8.0 && (v.0 * w.1 - v.1 * w.0).abs() < WIDE * 0.8
        })
    };
    let beads: Vec<Vec<Bead>> = lines.iter().map(|l| l.iter().map(|&i| Bead { colour: t.balls[i].colour, gift: t.balls[i].gift.map_or(0.0, |g| match g { Gift::Slow | Gift::Back => k_.time, Gift::Bomb => 5.0, Gift::Aim => 2.0 }), open: open(i) }).collect()).collect();
    // what a ball does in a place, and what that leaves for the next one: worked out once
    let mut known = std::collections::HashMap::new();
    let mut plan = |l: usize, place: usize, swap: bool| {
        *known.entry((l, place, swap)).or_insert_with(|| {
            let (c, then) = if swap { (t.next, t.now) } else { (t.now, t.next) };
            let mut own = beads[l].clone();
            let g = put(&mut own, place, c);
            // (the balls left standing after a gap are still one line: they close up, or he waits)
            (g, k_.ahead * after(&beads, l, &own, then), domino(&own, &k_))
        })
    };
    let stands: Vec<f32> = beads.iter().map(|l| domino(l, &k_)).collect();
    // the best of all lines, when this one becomes worth so much
    let top = |l: usize, v: f32| stands.iter().enumerate().map(|(n, s)| if n == l { v } else { *s }).fold(0.0, f32::max);
    let now = top(usize::MAX, 0.0);
    // how close the nearest ball is to the hole: then clearing the front matters most
    let danger = t.balls.iter().map(|b| (1.0 - b.left / 350.0).max(0.0)).fold(0.0, f32::max);
    // there is time to build, or there isn't
    let pace = t.pace.max(20.0);
    // (every ball he adds takes room too: as much as a second or two of rolling)
    let secs_left = secs_to_hole(room(t), pace).min(room(t) / WIDE * PUSH);
    // (a whole way of less than about forty seconds is a quick level: no building there)
    let way_secs = whole;
    let calm = if t.tunnels { 0.0 } else { 1.0 } * (2.0 * secs_left / k_.near - 1.0).clamp(0.0, 1.0) * ((way_secs - k_.slow) / 6.0).clamp(0.0, 1.0);
    let mut best: Option<Shot> = None;
    // (the best few, to think further about: their line, place, swapped or not)
    let mut few: Vec<(Shot, usize, usize, bool)> = vec![];
    let own_rules = !k_.rules.none();
    for b in &t.balls {
        // where it will be when the shot gets there
        let mut secs = far(t.frog, b.at) / t.shot;
        for _ in 0..3 {
            secs = (far(t.frog, (b.at.0 + b.speed.0 * secs, b.at.1 + b.speed.1 * secs)) - WIDE).max(0.0) / t.shot;
        }
        let to = (b.at.0 + b.speed.0 * secs, b.at.1 + b.speed.1 * secs);
        let d = far(t.frog, to).max(1.0);
        let way = ((to.0 - t.frog.0) / d, (to.1 - t.frog.1) / d);
        for off in [0.0, -0.45, 0.45] {
            let aim = (to.0 - way.1 * off * WIDE, to.1 + way.0 * off * WIDE);
            let n = far(t.frog, aim).max(1.0);
            let w = ((aim.0 - t.frog.0) / n, (aim.1 - t.frog.1) / n);
            // the first ball in the way
            let mut hit: Option<(f32, usize, P)> = None;
            let mut close = f32::MAX;
            for (i, o) in t.balls.iter().enumerate() {
                let at = (o.at.0 + o.speed.0 * secs, o.at.1 + o.speed.1 * secs);
                let v = (at.0 - t.frog.0, at.1 - t.frog.1);
                let (along, side) = (v.0 * w.0 + v.1 * w.1, (v.0 * w.1 - v.1 * w.0).abs());
                if along <= 0.0 || side >= WIDE {
                    if along > 0.0 && along < n {
                        close = close.min(side - WIDE);
                    }
                    continue;
                }
                let s = along - (WIDE * WIDE - side * side).sqrt();
                if hit.is_none_or(|h| s < h.0) {
                    hit = Some((s, i, at));
                }
            }
            let Some((s, i, at)) = hit else { continue };
            if s / t.shot < t.balls[i].after {
                continue;
            }
            let touch = (t.frog.0 + w.0 * s, t.frog.1 + w.1 * s);
            if t.busy.iter().any(|z| z.0 == t.balls[i].lane && t.balls[i].s > z.1 - WIDE * 1.2 && t.balls[i].s < z.2 + WIDE * 1.2) {
                continue;
            }
            let (l, k) = home[i];
            // in front of it or behind: on the side of the neighbour it touches nearer
            let step = |j: Option<&usize>| j.map(|&j| (t.balls[j].at.0 - t.balls[i].at.0, t.balls[j].at.1 - t.balls[i].at.1));
            let front = step(k.checked_sub(1).and_then(|j| lines[l].get(j))).or_else(|| step(lines[l].get(k + 1)).map(|v| (-v.0, -v.1))).unwrap_or(t.balls[i].speed);
            let len = front.0.hypot(front.1).max(0.01);
            let lean = ((touch.0 - at.0) * front.0 + (touch.1 - at.1) * front.1) / len / WIDE;
            let place = if lean > 0.0 { k } else { k + 1 };
            let pressing = 1.0 + 1.5 * (1.0 - t.balls[i].left / 700.0).max(0.0) * danger.max(0.3);
            // (too near to call, or brushing past another: less sure)
            let sure = (0.55 + lean.abs() * 1.8).min(1.0) * if close < 4.0 { 0.8 } else { 1.0 };
            for swap in [false, true] {
                if swap && t.next == t.now {
                    continue;
                }
                let line = &beads[l];
                let (g, then, grown) = plan(l, place, swap);
                // the same, had it gone in on the other side
                let (g2, then2, grown2) = plan(l, if place == k { k + 1 } else { k }, swap);
                let fast = |g: Gain, g2: Gain, place: usize| if g.gone > 0 {
                    good(g) * pressing * if g2.gone > 0 || k_.miss > 0.0 { 1.0 } else { sure }
                } else {
                    // next to its own colour is a start; between two others it gets in the way
                    let splits = place > 0 && place < line.len() && line[place - 1].colour == line[place].colour;
                    g.met as f32 * 3.0 - if splits { 3.0 } else { 0.0 } - 1.0
                };
                let mut quick = fast(g, g2, place) + then;
                // (it may go in on the other side: then it is worth what that comes to)
                let astray = k_.miss + (1.0 - sure) * (0.5 - k_.miss);
                if k_.miss > 0.0 {
                    quick += astray * (fast(g2, g, if place == k { k + 1 } else { k }) + then2 - quick);
                }
                let sure = if k_.miss > 0.0 { 1.0 - astray } else { sure };
                let slow = |g: Gain, grown: f32| prize(g, &k_) + k_.plan * (top(l, grown) - now) - 1.0;
                let worth = if calm > 0.0 { calm * (sure * slow(g, grown) + (1.0 - sure) * slow(g2, grown2)) } else { 0.0 } + (1.0 - calm) * quick - if swap { 0.4 } else { 0.0 } - s / 2000.0;
                // (and what he found out himself)
                let worth = if own_rules {
                    let splits = place > 0 && place < line.len() && line[place - 1].colour == line[place].colour && g.gone == 0;
                    let part = |v: f32, of: f32| (v / of).clamp(-1.0, 1.0);
                    worth + k_.rules.lean(&[part(g.gone as f32, 8.0), part(g.times as f32 - 1.0, 4.0).max(0.0), part(g.met as f32, 3.0), danger, part(secs_left, 60.0), calm, part(s, 400.0), swap as u8 as f32, part(t.balls[i].left, 2000.0), part(line.len() as f32, 30.0), part(t.balls.len() as f32, 60.0), part(then, 10.0), splits as u8 as f32, sure, part(top(l, grown) - now, 40.0), part(g2.gone as f32, 6.0), part(g.gifts, 16.0)])
                } else {
                    worth
                };
                let top_few = k_.deep > 0.0 && calm > 0.0;
                if top_few || best.is_none_or(|b| worth > b.worth) {
                    let own = t.balls[i].s;
                    let (lo, hi) = if g.gone > 1 {
                        let l = &lines[l];
                        (t.balls[l[(g.from + g.gone - 2).min(l.len() - 1)]].s, t.balls[l[g.from]].s)
                    } else {
                        (own, own)
                    };
                    best = Some(Shot { aim, swap, worth, zone: (t.balls[i].lane, lo, hi), flies: s, times: g.times, by: t.balls[i].s, ahead: place == k });
                    if top_few {
                        // (the same place aimed at a little differently is the same idea: the better aim stays)
                        let me = (best.unwrap(), l, place, swap);
                        match few.iter_mut().find(|f| (f.1, f.2, f.3) == (l, place, swap)) {
                            Some(f) if f.0.worth < worth => *f = me,
                            Some(_) => {}
                            None => few.push(me),
                        }
                    }
                }
            }
        }
    }
    if !few.is_empty() {
        few.sort_by(|a, b| b.0.worth.total_cmp(&a.0.worth));
        few.truncate(FEW);
        for (s, l, place, swap) in &mut few {
            let (c, then) = if *swap { (t.next, t.now) } else { (t.now, t.next) };
            let mut own = beads[*l].clone();
            put(&mut own, *place, c);
            let there = builds(&own, then, &k_);
            s.worth += k_.deep * calm * (there - k_.plan * now);
        }
        best = few.iter().map(|f| f.0).max_by(|a, b| a.worth.total_cmp(&b.worth));
    }
    #[cfg(test)]
    if std::env::var_os("TRACE").is_some() {
        let b = best.unwrap_or(Shot { aim: (0.0, 0.0), swap: false, worth: -99.0, zone: (0, 0.0, 0.0), flies: 0.0, times: 0, by: 0.0, ahead: false });
        println!("T calm {calm:.2} secs {secs_left:.1} way {way_secs:.0} goal {} stands {now:.0} lines {:?} balls {} busy {} worth {:.1} times {} swap {}", k_.goal, lines.iter().map(|l| l.len()).collect::<Vec<_>>(), t.balls.len(), t.busy.len(), b.worth, b.times, b.swap);
    }
    // a ball that would only be in the way: out of the picture with it, where nothing stops it
    if calm > 0.0 && best.is_some_and(|b| b.worth < AWAY) {
        let free = (0..48).map(|i| (i as f32 * std::f32::consts::TAU / 48.0).sin_cos()).find(|w| {
            t.balls.iter().all(|b| {
                let v = (b.at.0 - t.frog.0, b.at.1 - t.frog.1);
                v.0 * w.0 + v.1 * w.1 < 0.0 || (v.0 * w.1 - v.1 * w.0).abs() > WIDE * 1.6
            })
        });
        if let Some(w) = free {
            return Some(Shot { aim: (t.frog.0 + w.0 * 90.0, t.frog.1 + w.1 * 90.0), swap: false, worth: AWAY, zone: (usize::MAX, 0.0, 0.0), flies: 0.0, times: 0, by: 0.0, ahead: false });
        }
    }
    best
}

pub mod practice {
    //! A practice Zuma: a spiral, a chain pushed from behind, gaps that close, three of a colour go.
    use super::*;

    fn fast() -> bool {
        !cfg!(test) || std::env::var_os("SLOW").is_none()
    }

    struct Game {
        /// (how far along, colour), the front first
        line: Vec<(f32, u8)>,
        path: Vec<P>,
        frog: P,
        to_come: usize,
        colours: u8,
        rng: u32,
        roll: f32,
        shot: f32,
        /// shots, seconds, balls cleared two or more times over in one go
        tally: (u32, f32, u32),
        run: u32,
        points: u32,
        won: bool,
        longest: u32,
        /// points until no more balls come (0: `to_come` counts)
        gauge: u32,
        /// seconds from one special ball to the next (0: none), and what they do now: slower, backwards until
        gifts: f32,
        /// balls that rush in when a level starts
        rush: usize,
        slow: f32,
        back: f32,
        pace: f32,
        /// a real level: then he sees only pictures of it, drawn with the game's own balls
        real: Option<(crate::zuma_eyes::Level, Vec<Vec<u32>>)>,
        /// the second way, on levels with two
        twin: Option<Box<Game>>,
        /// somebody watches (room.rs): called at every step; false: stop
        watch: Option<Watch>,
        /// as in the real game: seconds from one shot to the next, how many in a hundred go in on the other side
        /// than he meant, and whether the ball after this one shows only every other time
        real_hands: (f32, u32, bool),
    }

    /// what his diary of a lost game showed (91 shots in 50 seconds, building that never came to anything)
    const HANDS: (f32, u32, bool) = (0.45, 40, true);

    /// Called at every step with a way to look at the table; false: stop.
    type Watch = Box<dyn FnMut(&dyn Fn() -> View) -> bool + Send>;

    /// The table at one moment, for looking at.
    #[derive(Default)]
    pub struct View {
        pub path: std::sync::Arc<Vec<P>>,
        pub frog: P,
        /// where he aims (a direction)
        pub aim: P,
        pub now: u8,
        pub next: u8,
        /// place, colour, whether it is a special one
        pub balls: Vec<(P, u8, bool)>,
        /// another game: Broforce, as his player there sees it
        pub level: Option<crate::broforce::Seen>,
        /// Mini Ninjas: what he sees there
        pub photo: Option<std::sync::Arc<crate::anim::Frame>>,
    }

    impl Game {
        fn drawn(&self, lines: [&[(f32, u8)]; 2]) -> Vec<u32> {
            let (l, art) = self.real.as_ref().unwrap();
            let mut pic = l.back.clone();
            for (n, &(s, c)) in lines.iter().enumerate().flat_map(|(n, l)| l.iter().map(move |b| (n, b))) {
                let path = if n == 0 { &self.path } else { &self.twin.as_ref().unwrap().path };
                let i = s.max(0.0) as usize;
                if s < 0.0 || i >= path.len() || l.lanes[n].hidden[i] {
                    continue;
                }
                let (x, y) = (path[i].0.round() as i32 - 16, path[i].1.round() as i32 - 16);
                let turn = i % (art[(c & 15) as usize].len() / 1024) * 1024;
                for q in 0..1024i32 {
                    let (dx, dy) = (q % 32, q / 32);
                    let (px, py) = (x + dx, y + dy);
                    let (ux, uy) = (dx as f32 - 15.5, dy as f32 - 15.5);
                    if ux * ux + uy * uy < 248.0 && (0..640).contains(&px) && (0..480).contains(&py) {
                        pic[(py * 640 + px) as usize] = art[(c & 15) as usize][turn + q as usize];
                    }
                }
            }
            pic
        }
        fn new(seed: u32, colours: u8, balls: usize, roll: f32) -> Game {
            // a spiral inwards, a point every pixel
            let (mut path, mut a) = (vec![], 0.0f32);
            while a < 15.0 {
                let r = 225.0 - a * 9.5;
                path.push((320.0 + a.cos() * r * 1.28, 240.0 + a.sin() * r));
                a += 1.0 / (r * 1.14);
            }
            Game { line: vec![], path, frog: (320.0, 240.0), to_come: balls, colours, rng: seed * 7919 + 1, roll, shot: 420.0, tally: (0, 0.0, 0), run: 0, points: 0, won: false, longest: 0, gauge: 0, gifts: 0.0, rush: 0, slow: 0.0, back: 0.0, pace: roll, real: None, twin: None, watch: None, real_hands: (0.19, 0, false) }
        }
        fn rand(&mut self, n: u32) -> u32 {
            self.rng ^= self.rng << 13;
            self.rng ^= self.rng >> 17;
            self.rng ^= self.rng << 5;
            (self.rng >> 5) % n
        }
        fn at(&self, s: f32) -> P {
            self.path[(s.max(0.0) as usize).min(self.path.len() - 1)]
        }
        /// one of the two ways
        fn way(&mut self, n: usize) -> &mut Game {
            if n == 0 { self } else { self.twin.as_mut().unwrap() }
        }
        /// a colour still on the table
        fn load(&mut self) -> u8 {
            let all: Vec<u8> = self.line.iter().chain(self.twin.iter().flat_map(|t| &t.line)).map(|b| b.1 & 15).collect();
            if all.is_empty() {
                return self.rand(self.colours as u32) as u8;
            }
            all[self.rand(all.len() as u32) as usize]
        }
        fn clear(&mut self, k: usize, by_itself: bool) -> bool {
            let c = self.line[k].1 & 15;
            let touch = |a: f32, b: f32| a - b < WIDE + 1.5;
            let (mut a, mut b) = (k, k);
            while a > 0 && self.line[a - 1].1 & 15 == c && touch(self.line[a - 1].0, self.line[a].0) {
                a -= 1;
            }
            while b + 1 < self.line.len() && self.line[b + 1].1 & 15 == c && touch(self.line[b].0, self.line[b + 1].0) {
                b += 1;
            }
            if b - a < 2 {
                return false;
            }
            for (s, c) in self.line.drain(a..=b).collect::<Vec<_>>() {
                match c >> 4 {
                    1 => self.line.retain(|b| (b.0 - s).abs() > 90.0),
                    2 => self.slow = self.tally.1 + 8.0,
                    3 => self.back = self.tally.1 + 3.0,
                    _ => {}
                }
            }
            self.run = if by_itself { self.run + 1 } else { 1 };
            self.longest = self.longest.max(self.run);
            self.points += (b + 1 - a) as u32 * 10 + (self.run - 1) * 100;
            if self.gauge > 0 && self.points >= self.gauge {
                self.to_come = 0;
            }
            self.tally.2 += (self.run > 1) as u32;
            true
        }
        fn step(&mut self, dt: f32) {
            // new ones push from behind
            while self.to_come > 0 && self.line.last().is_none_or(|b| b.0 >= 0.0) {
                let s = self.line.last().map_or(0.0, |b| b.0) - WIDE;
                // (they come in little runs, as in the game)
                let c = if !self.line.is_empty() && self.rand(100) < 35 { self.line.last().unwrap().1 & 15 } else { self.rand(self.colours as u32) as u8 };
                self.line.push((s, c));
                self.to_come -= 1;
                self.rush = self.rush.saturating_sub(1);
            }
            // a special ball now and then, for a while
            if self.gifts > 0.0 && !self.line.is_empty() && self.rand(10_000) < (dt / self.gifts * 10_000.0) as u32 {
                let (i, kind) = (self.rand(self.line.len() as u32) as usize, self.rand(4) as u8 + 1);
                if self.line[i].0 > 0.0 {
                    self.line[i].1 = self.line[i].1 & 15 | kind << 4;
                }
            }
            if self.rand(10_000) < (dt / 12.0 * 10_000.0) as u32 {
                if let Some(b) = self.line.iter_mut().find(|b| b.1 > 15) {
                    b.1 &= 15;
                }
            }
            let (now, len) = (self.tally.1, self.path.len() as f32);
            // (the front of what is pushed sets the pace)
            let mut head = self.line.len().saturating_sub(1);
            while head > 0 && self.line[head - 1].0 - self.line[head].0 < WIDE + 1.5 {
                head -= 1;
            }
            let left = self.line.get(head).map_or(len, |b| len - b.0);
            if left < 900.0 {
                self.rush = 0;
            }
            let roll = if self.rush > 0 { 700.0 } else { self.roll * drag(left) };
            let speed = if now < self.back { -roll * 0.7 } else if now < self.slow { roll * 0.35 } else { roll };
            self.pace += (speed.clamp(0.0, 150.0) - self.pace) * (dt * 1.2).min(1.0);
            if speed < 0.0 {
                // (backwards: the whole last piece goes back)
                let mut i = self.line.len();
                while i > 0 && (i == self.line.len() || self.line[i - 1].0 - self.line[i].0 < WIDE + 1.5) {
                    i -= 1;
                    self.line[i].0 += speed * dt;
                }
            } else if let Some(b) = self.line.last_mut() {
                b.0 += speed * dt;
            }
            for i in (0..self.line.len().saturating_sub(1)).rev() {
                let gap = self.line[i].0 - self.line[i + 1].0 - WIDE;
                if gap < 0.0 {
                    self.line[i].0 -= gap;
                } else if gap > 1.5 && self.line[i].1 & 15 == self.line[i + 1].1 & 15 {
                    // the same colour on both sides: the front part is pulled back
                    // (all the way once it is near: left a pixel apart, the next push would join them unseen)
                    let back = if gap - 260.0 * dt < 4.0 { gap } else { 260.0 * dt };
                    for b in &mut self.line[..=i] {
                        b.0 -= back;
                    }
                    if back == gap && self.clear(i, true) {
                        return;
                    }
                }
            }
        }
        /// one whole game; true: won
        fn play(&mut self, mut pick: impl FnMut(&Table) -> Option<Shot>) -> bool {
            let (frog, dt) = (self.frog, 1.0 / 60.0);
            let (mut now, mut next) = (0, 1);
            let mut air: Vec<(P, P, u8)> = vec![];
            // what each of them will do, and when (None: too much to work out)
            let mut coming: Vec<Option<(f32, Coming)>> = vec![];
            let mut busy: Vec<(f32, Zone)> = vec![];
            let mut wait = 0.0;
            let mut fallen = 0.0f32;
            let mut before = std::collections::VecDeque::new();
            let way = self.watch.is_some().then(|| std::sync::Arc::new(self.path.clone()));
            let mut aim = (0.0, -1.0);
            for _ in 0..60 * 60 * 8 {
                let both = 1 + self.twin.is_some() as usize;
                let was: Vec<Vec<f32>> = (0..both).map(|n| self.way(n).line.iter().map(|b| b.0).collect()).collect();
                for n in 0..both {
                    let g = self.way(n);
                    g.step(dt);
                    g.tally.1 += dt;
                }
                // (one gauge, and gifts work on both)
                if let Some(t) = &mut self.twin {
                    let full = self.gauge > 0 && self.points + t.points >= self.gauge;
                    if full {
                        (self.to_come, t.to_come) = (0, 0);
                    }
                    self.slow = self.slow.max(t.slow);
                    self.back = self.back.max(t.back);
                    (t.slow, t.back) = (self.slow, self.back);
                    self.longest = self.longest.max(t.longest);
                }
                before.push_back((self.line.clone(), self.twin.as_ref().map_or(vec![], |t| t.line.clone())));
                if before.len() > 7 {
                    before.pop_front();
                }
                if (0..both).any(|n| { let g = self.way(n); g.line.first().is_some_and(|b| b.0 >= g.path.len() as f32 - 1.0) }) {
                    return false;
                }
                if (0..both).all(|n| { let g = self.way(n); g.line.is_empty() && g.to_come == 0 }) {
                    return true;
                }
                if let Some(mut w) = self.watch.take() {
                    let balls = self.line.iter().filter(|b| b.0 > 0.0).map(|b| (self.at(b.0), b.1 & 15, b.1 > 15)).chain(air.iter().map(|a| (a.0, a.2, false))).collect::<Vec<_>>();
                    let go = w(&|| View { path: way.clone().unwrap_or_default(), frog, aim, now, next, balls: balls.clone(), level: None, photo: None });
                    if !go {
                        return false;
                    }
                    self.watch = Some(w);
                }
                wait -= dt;
                busy.retain(|b| b.0 > self.tally.1);
                let mut f = 0;
                while f < air.len() {
                    let (p, v, c) = &mut air[f];
                    (p.0, p.1) = (p.0 + v.0 * dt, p.1 + v.1 * dt);
                    let (p, c) = (*p, *c);
                    f += 1;
                    let hit = (0..both).flat_map(|n| { let g = &*self.way(n); (0..g.line.len()).filter(|&i| g.line[i].0 > 0.0).map(|i| (n, i, far(g.at(g.line[i].0), p))).filter(|h| h.2 < WIDE).collect::<Vec<_>>() }).min_by(|a, b| a.2.total_cmp(&b.2));
                    if let Some((n, i, _)) = hit {
                        f -= 1;
                        air.remove(f);
                        coming.remove(f);
                        wait = wait.max(0.1);
                        let other = self.real_hands.1 > 0 && self.rand(100) < self.real_hands.1;
                        let g = self.way(n);
                        let s = g.line[i].0;
                        let k = if far(g.at(s + WIDE / 2.0), p) < far(g.at(s - WIDE / 2.0), p) { i } else { i + 1 };
                        // (sometimes it goes in on the other side of the one it touches)
                        let k = if other { 2 * i + 1 - k } else { k };
                        // the ones ahead make room
                        let at = if k == i { s + WIDE } else { s };
                        if k == i + 1 {
                            g.line[i].0 += WIDE;
                        }
                        g.line.insert(k, (at, c));
                        for j in (0..k).rev() {
                            let least = g.line[j + 1].0 + WIDE;
                            g.line[j].0 = g.line[j].0.max(least);
                        }
                        g.clear(k, false);
                    } else if !(0.0..640.0).contains(&p.0) || !(0.0..480.0).contains(&p.1) {
                        f -= 1;
                        air.remove(f);
                        coming.remove(f);
                    }
                }
                if wait <= 0.0 && (fast() || air.is_empty()) {
                    // what he sees: places and colours, a little unsure, in no order
                    let mut balls = vec![];
                    for n in 0..both {
                    let g = self.way(n);
                    let mut head = g.line.len().saturating_sub(1);
                    while head > 0 && g.line[head - 1].0 - g.line[head].0 < WIDE + 1.5 {
                        head -= 1;
                    }
                    for i in 0..g.line.len() {
                        let (s, c) = g.line[i];
                        let (colour, gift) = (c & 15, [None, Some(Gift::Bomb), Some(Gift::Slow), Some(Gift::Back), Some(Gift::Aim)][(c >> 4) as usize]);
                        if s < 0.0 {
                            continue;
                        }
                        let rolls = was[n].len() == g.line.len() && s - was[n][i] > 0.01;
                        let (p, q) = (g.at(s), g.at(s + 6.0));
                        let k = if rolls { g.pace / 6.0 } else { 0.0 };
                        let mut off = || g.rand(100) as f32 / 50.0 - 1.0;
                        balls.push(Ball { at: (p.0 + off(), p.1 + off()), colour, speed: ((q.0 - p.0) * k, (q.1 - p.1) * k), stands: i < head, lane: n, s, left: g.path.len() as f32 - s, gift, after: 0.0 });
                    }
                    }
                    for i in (1..balls.len()).rev() {
                        let j = self.rand(i as u32 + 1) as usize;
                        balls.swap(i, j);
                    }
                    if let Some((l, _)) = &self.real {
                        let see = |a: &[(f32, u8)], b: &[(f32, u8)]| crate::zuma_eyes::balls(l, &self.drawn([a, b]));
                        balls = crate::zuma_eyes::moving(l, &see(&self.line, self.twin.as_ref().map_or(&[], |t| &t.line)), &see(&before[0].0, &before[0].1), (before.len() - 1) as f32 * dt);
                    }
                    let known: Vec<Coming> = coming.iter().flatten().map(|(at, c)| Coming { lands: at - self.tally.1 + 0.03, by: c.by + self.pace * (self.tally.1 - at + c.lands), ..*c }).collect();
                    settle(&mut balls, &known, |n, s| if n == 0 { self.at(s) } else { self.twin.as_ref().unwrap().at(s) });
                    let front = self.real.as_ref().map_or(f32::MAX, |r| crate::zuma_eyes::front(&r.0, &balls));
                    let tunnels = self.real.as_ref().is_some_and(|r| r.0.tunnels());
                    // (every other time the ball after this one doesn't show yet)
                    let shown = if self.real_hands.2 && self.tally.0 % 2 == 1 { now } else { next };
                    let t = Table { front, tunnels, frog, now, next: shown, balls, shot: self.shot, busy: busy.iter().map(|b| b.1).collect(), pace: self.roll };
                    #[cfg(test)]
                    if std::env::var_os("TRACE").is_some() {
                        let real = self.path.len() as f32 - self.line.first().map_or(0.0, |b| b.0);
                        println!("R {:.1} really {real:.0} of {} to come {} room {:.0} front {:.0} shots {}", self.tally.1, self.line.len(), self.to_come, room(&t), t.front, self.tally.0);
                    }
                    if let Some(s) = pick(&t).filter(|s| coming.iter().all(|c| c.is_some()) || s.worth > 9.0) {
                        self.tally.0 += 1;
                        if s.swap {
                            std::mem::swap(&mut now, &mut next);
                        }
                        let d = far(frog, s.aim).max(1.0);
                        aim = ((s.aim.0 - frog.0) / d, (s.aim.1 - frog.1) / d);
                        let secs = s.flies / self.shot;
                        coming.push((s.times < 2).then_some((self.tally.1 + secs, Coming { colour: now, lane: s.zone.0, by: s.by, ahead: s.ahead, lands: secs })));
                        if s.times > 1 { busy.push((self.tally.1 + s.flies / self.shot + 0.05 + 0.45 * s.times.saturating_sub(1) as f32, s.zone)); }
                        air.push((frog, ((s.aim.0 - frog.0) / d * self.shot, (s.aim.1 - frog.1) / d * self.shot), now));
                        now = next;
                        next = self.load();
                        fallen = if s.times > 2 { s.flies / self.shot + 0.45 * s.times as f32 } else { 0.0 };
                    }
                    // (he takes his time to look and turn)
                    wait = std::mem::take(&mut fallen).max(if fast() { self.real_hands.0 } else { 0.35 });
                }
            }
            false
        }
    }

    /// A way of the game: its path, and where the frog sits.
    pub type Track = (Vec<P>, P);

    /// The ways of the user's own Zuma (one lane, nothing hidden); none: a spiral of his own.
    pub fn tracks(game: Option<&std::path::Path>) -> Vec<Track> {
        let mut v: Vec<Track> = game.map(crate::zuma_eyes::levels).unwrap_or_default().into_iter().filter(|l| !l.space && l.lanes.len() == 1 && !l.tunnels()).map(|mut l| (std::mem::take(&mut l.lanes[0].at), l.frog)).collect();
        if v.is_empty() {
            v = made_up(0..MADE);
        }
        v
    }

    /// so many of the ways he makes up are for practising
    pub const MADE: u32 = 12;

    /// Ways he makes up, each another shape: spirals round the frog, in or out, dented; rows going to and fro.
    pub fn made_up(which: std::ops::Range<u32>) -> Vec<Track> {
        which.map(|n| {
            let f = |k: u32| (n.wrapping_mul(2_654_435_761).wrapping_add(k.wrapping_mul(0x9e37_79b9)).rotate_left(k * 5 + 3).wrapping_mul(0x85eb_ca6b) >> 12) as f32 / (1 << 20) as f32;
            let (mut raw, frog): (Vec<P>, P) = if n % 3 < 2 {
                let (dents, deep, from, turns) = (2.0 + (f(1) * 4.0).floor(), f(2) * 0.09, f(3) * std::f32::consts::TAU, 1.7 + f(4) * 0.8);
                let end = turns * std::f32::consts::TAU;
                let v = (0..=6000).map(|i| {
                    let a = i as f32 / 6000.0 * end;
                    let r = (208.0 - a * 9.8) * (1.0 + deep * (dents * (a + from)).sin());
                    (320.0 + (a + from).cos() * r * 1.28, 240.0 + (a + from).sin() * r)
                });
                (v.collect(), (320.0, 240.0))
            } else {
                // (rows above him, or below)
                let (rows, tall, wave) = (4 + (f(1) * 2.0) as i32, 62.0 + f(2) * 8.0, f(3) * 9.0);
                let v = (0..rows * 1000).map(|i| {
                    let (row, t) = (i / 1000, (i % 1000) as f32 / 1000.0);
                    // a row, then half a circle down to the next
                    let (y, side) = (45.0 + row as f32 * tall, if row % 2 == 0 { 1.0 } else { -1.0 });
                    if t < 0.8 {
                        (320.0 + side * (t / 0.8 * 480.0 - 240.0), y + wave * (t / 0.8 * std::f32::consts::TAU * 2.0).sin())
                    } else {
                        let a = (t - 0.8) / 0.2 * std::f32::consts::PI;
                        (320.0 + side * (240.0 + a.sin() * tall / 2.0), y + (1.0 - a.cos()) * tall / 2.0)
                    }
                });
                (v.collect(), (320.0, 420.0))
            };
            if f(6) < 0.5 {
                raw.iter_mut().for_each(|p| p.0 = 640.0 - p.0);
            }
            if n % 3 == 1 && f(7) < 0.5 {
                raw.reverse();
            }
            // a point every pixel
            let (mut path, mut over) = (vec![raw[0]], 0.0);
            for w in raw.windows(2) {
                let d = far(w[0], w[1]);
                let mut at = 1.0 - over;
                while at <= d {
                    path.push((w[0].0 + (w[1].0 - w[0].0) * at / d, w[0].1 + (w[1].1 - w[0].1) * at / d));
                    at += 1.0;
                }
                over = (over + d) % 1.0;
            }
            (path, frog)
        }).collect()
    }

    /// One practice game, as fast as he can think: did he win, and his longest domino.
    pub fn game(track: &Track, seed: u32, k: Knobs) -> (bool, u32) {
        let mut g = table(track, seed);
        let won = g.play(|t| choose_as(t, k));
        (won, g.longest)
    }

    /// The same, with somebody watching: `see` is called at every step (sixty a second) and may stop it.
    pub fn watched(track: &Track, seed: u32, k: Knobs, see: impl FnMut(&dyn Fn() -> View) -> bool + Send + 'static) -> bool {
        let mut g = table(track, seed);
        g.watch = Some(Box::new(see));
        g.play(|t| choose_as(t, k))
    }

    fn table(track: &Track, seed: u32) -> Game {
        const KINDS: [(u8, f32, u32); 4] = [(4, 55.0, 1500), (4, 75.0, 3000), (4, 90.0, 4000), (5, 95.0, 5000)];
        let (colours, roll, gauge) = KINDS[seed as usize % KINDS.len()];
        let mut g = Game::new(seed % 500_000 + 1, colours, 100_000, roll);
        (g.path, g.frog, g.shot, g.gauge) = (track.0.clone(), track.1, 600.0, gauge);
        (g.rush, g.gifts, g.real_hands) = ((roll * 0.7) as usize, 8.0, HANDS);
        // (WRONG=0: every ball goes in where he meant it to)
        #[cfg(test)]
        if let Ok(v) = std::env::var("WRONG") {
            g.real_hands.1 = v.parse().unwrap();
        }
        g
    }

    #[cfg(test)]
    mod tests {
    use super::*;

    /// The ways he makes up can be played: inside the picture, not across themselves, clear of the frog.
    #[test]
    fn made_up_ways_are_fine() {
        for (n, (path, frog)) in made_up(0..MADE + 60).iter().enumerate() {
            assert!((1300..4200).contains(&path.len()), "{n}: {} long", path.len());
            assert!(path.windows(2).all(|w| far(w[0], w[1]) < 1.05), "{n}: jumps");
            assert!(path.iter().all(|p| (8.0..632.0).contains(&p.0) && (8.0..472.0).contains(&p.1) && far(*p, *frog) > 45.0), "{n}: out of the picture or over him");
            let near = (0..path.len()).step_by(8).flat_map(|i| (i + 120..path.len()).step_by(8).map(move |j| (i, j))).map(|(i, j)| far(path[i], path[j])).fold(f32::MAX, f32::min);
            assert!(near > 36.0, "{n}: {near} from itself");
        }
    }

    /// How long he thinks about a shot, at worst (a full table).
    #[test]
    #[ignore]
    fn how_long_he_thinks() {
        for (name, k) in [("as made", Knobs::made()), ("without looking ahead", Knobs { deep: 0.0, ..Knobs::made() })] {
            for (balls, colours) in [(40, 4), (80, 4), (120, 6)] {
                let (mut all, mut worst, mut n) = (0.0f32, 0.0f32, 0);
                for seed in 1..=3 {
                    Game::new(seed, colours, balls, 22.0).play(|t| {
                        let t0 = std::time::Instant::now();
                        let s = choose_as(t, k);
                        let ms = t0.elapsed().as_secs_f32() * 1000.0;
                        (all, worst, n) = (all + ms, worst.max(ms), n + 1);
                        s
                    });
                }
                println!("THINKS {name}, {balls} balls: {:.2} ms, at worst {worst:.1}", all / n as f32);
            }
        }
    }

    #[test]
    fn wins_at_practice() {
        let wins = |colours, balls, roll| (1..=20).filter(|&s| Game::new(s, colours, balls, roll).play(choose)).count();
        let (easy, hard) = (wins(4, 80, 22.0), wins(6, 120, 26.0));
        // the same games, shooting anywhere
        let blind = (1..=20)
            .filter(|&s| {
                let mut r = s;
                Game::new(s, 4, 80, 22.0).play(|_| {
                    r = r.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                    let a = (r >> 8) as f32 / 1000.0;
                    Some(Shot { aim: (320.0 + a.cos() * 200.0, 240.0 + a.sin() * 200.0), swap: false, worth: 0.0, zone: (9, 0.0, 0.0), flies: 200.0, times: 0, by: 0.0, ahead: false })
                })
            })
            .count();
        println!("won: easy {easy}/20, hard {hard}/20, blind {blind}/20");
        assert!(easy >= 18 && hard >= 12 && blind <= 5, "easy {easy}, hard {hard}, blind {blind}");
    }

    /// With the real game on this PC (ZUMA: its folder): its levels, its pace, and only pictures to go by.
    #[test]
    #[ignore]
    fn plays_the_real_levels() {
        let dir = std::env::var("ZUMA").unwrap();
        let art: Vec<Vec<u32>> = ["Blue", "Yellow", "Red", "Green", "Purple", "White"].iter().map(|n| {
            crate::crafts::thumb(&std::path::Path::new(&dir).join("images").join(format!("baBall{n}.gif")), 4000).unwrap().px.iter().map(|p| p & 0xff_ffff).collect()
        }).collect();
        let games: Vec<_> = crate::zuma_eyes::levels(std::path::Path::new(&dir)).into_iter().filter(|l| !l.space && l.lanes.len() == 1 && std::env::var("ONLY").is_ok_and(|o| l.name.contains(&o)) | std::env::var_os("ONLY").is_none()).map(|mut l| {
            let art = art.clone();
            std::thread::spawn(move || {
                l.open();
                let name = l.name.clone();
                // (PACE=75: the game's own pace, gauge and rush of its fourth stage)
                let pace = std::env::var("PACE").map_or(0.0, |s| s.parse::<f32>().unwrap());
                let mut g = Game::new(std::env::var("SEED").map_or(7, |s| s.parse().unwrap()), 4, if pace > 0.0 { 100_000 } else { 90 }, if pace > 0.0 { pace } else { 40.0 });
                (g.path, g.frog, g.shot) = (l.lanes[0].at.clone(), l.frog, 600.0);
                if pace > 0.0 {
                    (g.gauge, g.rush, g.gifts) = (3000, 52, 8.0);
                }
                g.real = Some((l, art));
                (name, g.play(choose))
            })
        }).collect();
        let games: Vec<_> = games.into_iter().map(|g| g.join().unwrap()).collect();
        let won = games.iter().filter(|g| g.1).count();
        println!("tunnels {:?}", crate::zuma_eyes::levels(std::path::Path::new(&dir)).iter().filter(|l| l.tunnels()).map(|l| l.name.clone()).collect::<Vec<_>>());
        println!("won {won} of {}; lost {:?}", games.len(), games.iter().filter(|g| !g.1).map(|g| &g.0).collect::<Vec<_>>());
        assert!(won * 10 >= games.len() * 8);
    }

    /// The game's fourth stage as it is, on every one-way track, with his real hands (EXACT=1: perfect ones)
    #[test]
    #[ignore]
    fn fourth_stage() {
        let tracks = tracks(Some(std::path::Path::new(&std::env::var("ZUMA").unwrap())));
        let k = Knobs::now();
        for (colours, roll, gauge, rush) in [(4, 70.0, 2000, 45), (5, 70.0, 2000, 45), (5, 75.0, 3000, 55), (5, 90.0, 4000, 65)] {
            let all: Vec<Game> = std::thread::scope(|s| {
                let runs: Vec<_> = tracks.iter().map(|(path, frog)| s.spawn(move || (1..=12).map(|seed| {
                    let mut g = Game::new(seed, colours, 100_000, roll);
                    (g.path, g.frog, g.shot, g.gauge, g.rush, g.gifts) = (path.clone(), *frog, 600.0, gauge, rush, 8.0);
                    if std::env::var_os("EXACT").is_none() { g.real_hands = HANDS; }
                    g.won = g.play(|t| choose_as(t, k));
                    g
                }).collect::<Vec<_>>())).collect();
                runs.into_iter().flat_map(|r| r.join().unwrap()).collect()
            });
            let n = |f: &dyn Fn(&Game) -> f32| all.iter().map(f).sum::<f32>() / all.len() as f32;
            println!("FOUR {colours} colours, {roll}: won {} of {}, {:.2} shots a second, longest {:.1}", all.iter().filter(|g| g.won).count(), all.len(), n(&|g| g.tally.0 as f32 / g.tally.1), n(&|g| g.longest as f32));
        }
    }

    /// Levels with two ways at once, at the paces the game gives them (stage 1, 2, 3, 4, 5, 6 and 8); EYES=1: from pictures
    #[test]
    #[ignore]
    fn two_ways() {
        let dir = std::env::var("ZUMA").unwrap();
        let art: Vec<Vec<u32>> = ["Blue", "Yellow", "Red", "Green", "Purple", "White"].iter().map(|n| {
            crate::crafts::thumb(&std::path::Path::new(&dir).join("images").join(format!("baBall{n}.gif")), 4000).unwrap().px.iter().map(|p| p & 0xff_ffff).collect()
        }).collect();
        let eyes = std::env::var_os("EYES").is_some();
        let games = std::env::var("GAMES").map_or(24, |g| g.parse().unwrap());
        for (stage, level, roll, gauge, rush) in [(1, "Dark", 50.0, 3500, 35), (2, "Snake", 55.0, 3000, 30), (3, "Mirror", 60.0, 4500, 45), (4, "Dark", 55.0, 3500, 35), (5, "Snake", 65.0, 4000, 40), (6, "Mirror", 65.0, 4000, 45), (8, "Snake", 60.0, 4000, 45)] {
            let all: Vec<Game> = std::thread::scope(|s| {
                let runs: Vec<_> = (0..8u32).map(|w| { let (dir, art) = (&dir, &art); s.spawn(move || (1..=games).filter(|s| s % 8 == w).map(|seed| {
                    let mut l = crate::zuma_eyes::levels(std::path::Path::new(dir)).into_iter().find(|l| l.name.contains(level)).unwrap();
                    let ways: Vec<Game> = l.lanes.iter().enumerate().map(|(n, w)| {
                        let mut g = Game::new(seed + n as u32 * 1000, if stage > 5 { 5 } else { 4 }, 100_000, roll);
                        (g.path, g.frog, g.shot, g.gauge, g.rush, g.gifts) = (w.at.clone(), l.frog, 600.0, gauge, rush, 8.0);
                        g
                    }).collect();
                    let mut ways = ways.into_iter();
                    let mut g = ways.next().unwrap();
                    g.twin = ways.next().map(Box::new);
                    if eyes { l.open(); g.real = Some((l, art.clone())); }
                    g.won = g.play(choose);
                    g
                }).collect::<Vec<_>>()) }).collect();
                runs.into_iter().flat_map(|r| r.join().unwrap()).collect()
            });
            println!("TWO stage {stage} {level}: won {} of {}, longest {}, lost after {:?}", all.iter().filter(|g| g.won).count(), all.len(), all.iter().map(|g| g.longest).max().unwrap(), all.iter().filter(|g| !g.won).map(|g| g.tally.1 as i32).collect::<Vec<_>>());
        }
    }

    /// How strong he is, on the real tracks, faster and with more colours than the game's first stages.
    #[test]
    #[ignore]
    fn how_strong() {
        let dir = std::env::var("ZUMA").unwrap();
        let levels: Vec<_> = crate::zuma_eyes::levels(std::path::Path::new(&dir)).into_iter().filter(|l| !l.space && l.lanes.len() == 1).map(|mut l| (std::mem::take(&mut l.lanes[0].at), l.frog)).collect();
        // (the game's own pace and gauges: its first level, its seventh, its eleventh, and past them)
        for (colours, roll, gauge) in [(4, 50.0, 1000), (4, 75.0, 3000), (5, 95.0, 5000), (6, 110.0, 5000)] {
            let all: Vec<Game> = std::thread::scope(|s| {
                let runs: Vec<_> = levels.iter().map(|(path, frog)| s.spawn(move || (1..=8).map(|seed| {
                    let mut g = Game::new(seed, colours, 100_000, roll);
                    (g.path, g.frog, g.shot, g.gauge) = (path.clone(), *frog, 600.0, gauge);
                    g.rush = (roll * 0.7) as usize;
                    g.gifts = std::env::var("GIFTS").map_or(8.0, |g| g.parse().unwrap());
                    g.won = g.play(choose);
                    g
                }).collect::<Vec<_>>())).collect();
                runs.into_iter().flat_map(|r| r.join().unwrap()).collect()
            });
            let won: Vec<_> = all.iter().filter(|g| g.won).collect();
            let mean = |f: &dyn Fn(&Game) -> f32| won.iter().map(|g| f(g)).sum::<f32>() / won.len().max(1) as f32;
            println!("STRONG {roll:>3} a second: won {:>3} of {}, {:>4.0} shots, {:>4.0} s, {:>5.0} points, longest domino {:.1} (best {})", won.len(), all.len(), mean(&|g| g.tally.0 as f32), mean(&|g| g.tally.1), mean(&|g| g.points as f32), mean(&|g| g.longest as f32), all.iter().map(|g| g.longest).max().unwrap());
        }
    }

    /// what he would do in pictures of the real game (PICS: a folder; with TRACE=1)
    #[test]
    #[ignore]
    fn in_pictures() {
        use crate::zuma_eyes as eyes;
        let dir = std::env::var("ZUMA").unwrap();
        let mut all = eyes::levels(std::path::Path::new(&dir));
        let frog = eyes::Frog::new(std::path::Path::new(&dir)).unwrap();
        let mut pics: Vec<_> = std::fs::read_dir(std::env::var("PICS").unwrap()).unwrap().flatten().map(|f| f.path()).collect();
        pics.sort();
        for p in pics {
            let Some(f) = crate::crafts::thumb(&p, 640) else { continue };
            let pic: Vec<u32> = f.px.iter().map(|p| p & 0xff_ffff).collect();
            let Some(l) = eyes::which(&all, &pic) else {
                println!("P {} is no level he knows: {:?}", p.display(), eyes::nearest(&all, &pic));
                continue;
            };
            println!("level {} looks {:?}", all[l].name, frog.looks(&all[l], &pic));
            all[l].open();
            let l = &all[l];
            let found = eyes::balls(l, &pic);
            let Some((Some(now), next)) = frog.looks(l, &pic).map(|k| eyes::mouth(l, &pic, k)) else { continue };
            let mut was = eyes::balls(l, &pic);
            was.iter_mut().for_each(|f| f.s -= 7.5);
            let balls = eyes::moving(l, &found, &was, 0.1);
            println!("P {} now {now} next {next:?} s {:?}", p.file_name().unwrap().to_string_lossy(), chains(&balls).iter().map(|c| c.iter().map(|&i| balls[i].colour.to_string()).collect::<String>()).collect::<Vec<_>>());
            choose(&Table { tunnels: l.tunnels(), front: eyes::front(l, &balls), frog: l.frog, now, next: next.unwrap_or(now), balls, shot: 600.0, busy: vec![], pace: 75.0 });
        }
    }

    /// one game, shot by shot (TRACE=1 ROLL= RUSH= LEVEL= SEED=)
    #[test]
    #[ignore]
    fn one_game() {
        let get = |k: &str, d: f32| std::env::var(k).map_or(d, |v| v.parse().unwrap());
        let mut l: Vec<_> = crate::zuma_eyes::levels(std::path::Path::new(&std::env::var("ZUMA").unwrap())).into_iter().filter(|l| !l.space && l.lanes.len() == 1).collect();
        let l = l.swap_remove(get("LEVEL", 0.0) as usize);
        let roll = get("ROLL", 75.0);
        let mut g = Game::new(get("SEED", 1.0) as u32, 4, 100_000, roll);
        (g.path, g.frog, g.shot, g.gauge) = (l.lanes[0].at.clone(), l.frog, 600.0, 3000);
        g.rush = get("RUSH", roll * 0.7) as usize;
        let won = g.play(choose);
        println!("{} long {} won {won} secs {:.0} longest {}", l.name, g.path.len(), g.tally.1, g.longest);
    }

    #[test]
    fn sees_the_double() {
        // taking the three 2s out brings three 1s together
        let line = |c: &[u8]| c.iter().map(|&colour| Bead { colour, gift: 0.0, open: true }).collect::<Vec<_>>();
        assert_eq!(put(&mut line(&[1, 1, 2, 2, 1]), 2, 2), Gain { gone: 6, times: 2, met: 2, gifts: 0.0, from: 0 });
        assert_eq!(put(&mut line(&[1, 2, 1]), 1, 3), Gain::default());
    }
}
}
