//! His mind for a 3D game he does not know. Nothing here knows a level: he sees which kinds of things there are and
//! where (ninja_hands.rs), chooses, tries, and keeps what happened: a map of his own (ways he walked, walls, edges he
//! fell over, ground he is trapped in and the way out), what each kind of thing was good for, which buttons got an
//! answer, which moves beat somebody. It all lies in mind.json, on this PC.

use crate::ninja_hands::{Hands, Pic, A, B, DOWN, RB, START, UP, X, Y};
use serde_json::{json, Value};
use std::collections::{BinaryHeap, HashMap, HashSet};
use std::path::Path;
use std::time::{Duration, Instant};

const CELL: f32 = 150.0;
type Cell = (i32, i32);
/// one step on his map: height layer, from, to
type Step = (i32, Cell, Cell);
type P = [f32; 3];

const DIRS: [Cell; 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];
/// an edge he fell over: never forgotten
const EDGE: u8 = 9;

fn cell(x: f32, z: f32) -> Cell {
    ((x / CELL).round() as i32, (z / CELL).round() as i32)
}
fn layer(y: f32) -> i32 {
    (y / 300.0).floor() as i32
}
fn toward(c: Cell, a: f32) -> Cell {
    (c.0 + a.cos().round() as i32, c.1 + a.sin().round() as i32)
}
fn flat(a: P, b: P) -> f32 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}
fn far(a: P, b: P) -> f32 {
    flat(a, b).hypot(a[1] - b[1])
}
fn secs(s: f32) -> Duration {
    Duration::from_secs_f32(s.max(0.0))
}

/// What he knows of one level.
#[derive(Clone, Default)]
pub struct Map {
    pub walls: HashMap<Step, u8>,
    pub ways: HashSet<Step>,
    done: HashMap<String, u32>,
    /// ground he does not get off by himself, by its height, and the ways out: from where, in which direction
    traps: HashMap<i32, Vec<[f32; 3]>>,
}

#[derive(Clone, Default)]
pub struct Mind {
    /// visits to this kind of thing, and what they brought
    kinds: HashMap<String, (u32, f32)>,
    buttons: HashMap<String, (u32, u32)>,
    pub moves: HashMap<String, (u32, u32)>,
    pub maps: HashMap<String, Map>,
    pub minutes: f32,
    pub goals: u32,
}

const MOVES: [&str; 6] = ["x", "xxx", "yx", "yxx", "ax", "ayx"];

fn step_text(s: &Step) -> String {
    format!("{}:{},{}>{},{}", s.0, s.1 .0, s.1 .1, s.2 .0, s.2 .1)
}
fn read_step(s: &str) -> Option<Step> {
    let n: Vec<i32> = s.split([':', ',', '>']).map(|x| x.parse().ok()).collect::<Option<_>>()?;
    let [l, a, b, c, d] = n[..] else { return None };
    ((c - a).abs() <= 1 && (d - b).abs() <= 1).then_some((l, (a, b), (c, d)))
}

fn read_map(v: &Value) -> Map {
    let mut m = Map::default();
    for (k, n) in v["walls"].as_object().into_iter().flatten() {
        if let Some(s) = read_step(k) {
            m.walls.insert(s, n.as_u64().unwrap_or(1).min(9) as u8);
        }
    }
    m.ways = match &v["ways"] {
        Value::Object(o) => o.keys().filter_map(|k| read_step(k)).collect(),
        Value::Array(a) => a.iter().filter_map(|k| read_step(k.as_str()?)).collect(),
        _ => Default::default(),
    };
    m.done = v["done"].as_object().into_iter().flatten().map(|(k, n)| (k.clone(), n.as_u64().unwrap_or(1) as u32)).collect();
    for (k, l) in v["traps"].as_object().into_iter().flatten() {
        if let Ok(y) = k.parse::<f32>() {
            m.traps.insert(y as i32, l.as_array().into_iter().flatten().filter_map(|t| Some([t[0].as_f64()? as f32, t[1].as_f64()? as f32, t[2].as_f64()? as f32])).collect());
        }
    }
    m
}

impl Mind {
    /// `level`: his first notes had one level only and did not say which; they belong to the one he is in.
    pub fn read(text: &str, level: &str) -> Mind {
        let v: Value = serde_json::from_str(text).unwrap_or_default();
        let pair = |k: &str| v[k].as_object().into_iter().flatten().filter_map(|(k, t)| Some((k.clone(), (t[0].as_u64()? as u32, t[1].as_f64()? as f32)))).collect::<HashMap<_, _>>();
        let whole = |k: &str| pair(k).into_iter().map(|(k, v)| (k, (v.0, v.1 as u32))).collect();
        let mut maps: HashMap<String, Map> = v["maps"].as_object().into_iter().flatten().map(|(k, m)| (k.clone(), read_map(m))).collect();
        if v.get("maps").is_none() && v.get("ways").is_some() {
            maps.insert(level.into(), read_map(&v));
        }
        Mind { kinds: pair("kinds"), buttons: whole("buttons"), moves: whole("moves"), maps, minutes: v["minutes"].as_f64().unwrap_or(0.0) as f32, goals: v["goals"].as_u64().unwrap_or(0) as u32 }
    }

    pub fn text(&self) -> String {
        let maps: serde_json::Map<String, Value> = self
            .maps
            .iter()
            .map(|(k, m)| {
                let walls: serde_json::Map<_, _> = m.walls.iter().map(|(s, n)| (step_text(s), json!(n))).collect();
                let traps: serde_json::Map<_, _> = m.traps.iter().map(|(y, l)| (y.to_string(), json!(l))).collect();
                (k.clone(), json!({ "walls": walls, "ways": m.ways.iter().map(step_text).collect::<Vec<_>>(), "done": m.done, "traps": traps }))
            })
            .collect();
        json!({ "v": 3, "kinds": self.kinds, "buttons": self.buttons, "moves": self.moves, "maps": maps, "minutes": self.minutes, "goals": self.goals }).to_string()
    }

    /// What a visit brought so far; an unknown kind is worth a try.
    fn worth(&self, k: &str) -> f32 {
        let (t, r) = self.kinds.get(k).copied().unwrap_or_default();
        (r + 1.0) / (t as f32 + 1.0)
    }

    fn learn(&mut self, k: &str, r: f32) {
        let e = self.kinds.entry(k.into()).or_default();
        *e = (e.0 + 1, e.1 + r);
    }
}

/// Over his own map: ways he has walked are cheap, unknown ground costs more, walls he ran into cost most.
fn route(m: &Map, a: Cell, b: Cell, l: i32) -> Vec<Cell> {
    let h = |c: Cell| (c.0 - b.0).abs().max((c.1 - b.1).abs()) * 100;
    let mut q = BinaryHeap::from([(std::cmp::Reverse(h(a)), 0, a, a)]);
    let mut seen: HashMap<Cell, Cell> = HashMap::new();
    while let Some((_, g, c, from)) = q.pop() {
        if seen.contains_key(&c) {
            continue;
        }
        seen.insert(c, from);
        if c == b {
            let mut r = vec![b];
            while *r.last().unwrap() != a {
                r.push(seen[r.last().unwrap()]);
            }
            r.reverse();
            return r;
        }
        if seen.len() > 30_000 {
            break;
        }
        for d in DIRS {
            let e = (c.0 + d.0, c.1 + d.1);
            if seen.contains_key(&e) {
                continue;
            }
            let k = (l, c, e);
            let w = if m.ways.contains(&k) { 100 } else { 150 } * if d.0 != 0 && d.1 != 0 { 1414 } else { 1000 } / 1000 + m.walls.get(&k).map_or(0, |n| *n as i32 * 400);
            q.push((std::cmp::Reverse(g + w + h(e)), g + w, e, c));
        }
    }
    vec![]
}

/// The words of a name that say something: "Objective_02_Find_Futo" -> futo.
fn words(name: &str) -> HashSet<String> {
    const PLAIN: &str = " objective find finish return start complete your with from extras special quest training prepare that have this into back before learn unlock ";
    let mut s = String::new();
    let mut small = false;
    for c in name.chars() {
        if small && c.is_ascii_uppercase() {
            s.push(' ');
        }
        small = c.is_ascii_lowercase();
        s.push(if c.is_ascii_alphabetic() { c.to_ascii_lowercase() } else { ' ' });
    }
    s.split_whitespace().filter(|w| w.len() >= 4 && !PLAIN.contains(&format!(" {w} "))).map(|w| w[..w.len().min(5)].to_string()).collect()
}

/// The paper strip at the top of the picture and the buttons drawn on it, by colour, from left to right:
/// blue x, green a, red b, yellow y; "?" when there is a strip without one he knows.
pub fn banner(p: &Pic) -> Option<String> {
    let at = |x: usize, y: usize| {
        let v = p.px[y * p.w + x];
        [(v >> 16 & 255) as i32, (v >> 8 & 255) as i32, (v & 255) as i32]
    };
    let (mut n, mut x0, mut x1) = (0, usize::MAX, 0);
    for y in 20..48 {
        for x in 230..412 {
            let [r, g, b] = at(x, y);
            if r > 150 && r - b > 0 && r - b < 110 && r >= g && g > b {
                (n, x0, x1) = (n + 1, x0.min(x), x1.max(x));
            }
        }
    }
    if n < 450 {
        return None;
    }
    let (mut out, mut run, mut last, mut gap) = (String::new(), 0, ' ', 9);
    for x in x0 + 6..x1.saturating_sub(6) + 4 {
        let mut c = [0; 4];
        if x + 6 < x1 {
            for y in 28..42 {
                let [r, g, b] = at(x, y);
                if b > r + 45 && b > 90 {
                    c[0] += 1
                } else if g > r + 40 && g > b + 30 {
                    c[1] += 1
                } else if r > 200 && r > g + 95 && r > b + 95 && g < 100 {
                    c[2] += 1
                } else if r > 185 && g > 100 && g < r - 25 && b < 75 {
                    c[3] += 1
                }
            }
        }
        let most = (0..4).rev().max_by_key(|i| c[*i]).unwrap();
        // (a button is a few columns of one colour)
        if c[most] >= 2 {
            let k = ['x', 'a', 'b', 'y'][most];
            run = if k == last { run + 1 } else { 1 };
            (last, gap) = (k, 0);
        } else {
            gap += 1;
        }
        if run == 4 && gap == 0 {
            out.push(last);
        }
        if gap > 2 {
            (last, run) = (' ', 0);
        }
    }
    Some(if out.is_empty() { "?".into() } else { out })
}

/// A story film has black bars above and below.
pub fn film(p: &Pic) -> bool {
    p.dark(0, 28) && p.dark(372, 400)
}

fn button(c: char) -> u16 {
    match c {
        'x' => X,
        'a' => A,
        'b' => B,
        _ => Y,
    }
}

#[derive(PartialEq, Debug, Clone, Copy)]
enum Went {
    There,
    GaveUp,
    Elsewhere,
    Time,
}

pub struct Play<'a> {
    pub h: &'a mut Hands,
    pub mind: &'a mut Mind,
    map: Map,
    level: String,
    /// things worth a visit: kind, place
    what: Vec<(String, P)>,
    named: Vec<(String, P)>,
    goals: HashMap<u32, Vec<u8>>,
    high: f32,
    dry: Option<(Cell, Cell, i32)>,
    failed: Option<f32>,
    nag: HashMap<String, u32>,
    seen: HashMap<u32, P>,
    dull: HashMap<u32, f32>,
    hit: HashSet<u32>,
    last_win: Option<Instant>,
    been: HashMap<Cell, u32>,
    dice: u32,
    pub log: Vec<String>,
}

impl<'a> Play<'a> {
    pub fn new(h: &'a mut Hands, file: &Path, mind: &'a mut Option<Mind>) -> Option<Play<'a>> {
        let goals: HashMap<u32, Vec<u8>> = h.kind("ZObjective").into_iter().map(|a| (a, h.m.rd(a, 0x50))).filter(|g| g.1.len() == 0x50).collect();
        let first = *goals.keys().next()?;
        // (which level this is: the names of its goals)
        let mut names: Vec<String> = goals.keys().filter_map(|a| h.name(*a)).collect();
        names.sort();
        let level = format!("{:08x}", names.join("\n").bytes().fold(0x811c9dc5u32, |a, b| (a ^ b as u32).wrapping_mul(0x01000193)));
        let mind = mind.get_or_insert_with(|| Mind::read(&std::fs::read_to_string(file).unwrap_or_default(), &level));
        for k in MOVES {
            mind.moves.entry(k.into()).or_default();
        }
        let mut map = mind.maps.get(&level).cloned().unwrap_or_default();
        let named = h.atlas(first);
        let mut what = h.things();
        let mut at = HashSet::new();
        what.retain(|(k, q)| q[0].abs() + q[2].abs() > 1500.0 && (k == "ZFFActor" || at.insert((k.clone(), cell(q[0], q[2])))));
        let mut log = vec![];
        // no goal set yet: a new game. He keeps his map and his skills, but every place counts as unvisited
        if !map.done.is_empty() && goals.values().all(|g| g[0x48] == 0 && g[0x49] == 0) {
            map.done.clear();
            log.push("a new game".into());
        }
        Some(Play { h, mind, map, level, what, named, goals, high: -1e9, dry: None, failed: None, nag: Default::default(), seen: Default::default(), dull: Default::default(), hit: Default::default(), last_win: None, been: Default::default(), dice: 7 ^ std::process::id(), log })
    }

    /// Nothing new for long: every place counts as unvisited again.
    pub fn again(&mut self) {
        self.map.done.clear();
        self.doubt();
        self.keep();
    }

    /// Puts what he learned back into his mind.
    pub fn keep(&mut self) {
        self.mind.maps.insert(self.level.clone(), self.map.clone());
    }

    fn roll(&mut self) -> f32 {
        self.dice = self.dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.dice >> 16) as f32 / 65536.0
    }

    fn over(&self, end: Instant) -> bool {
        Instant::now() >= end || self.h.gone()
    }

    fn me(&self) -> P {
        self.h.me().unwrap_or([0.0; 3])
    }

    fn stick(&mut self, a: f32, how: f32, t: f32) {
        self.h.stick(a, how, t, 0);
    }

    fn visited(&self, k: &str, q: P) -> u32 {
        let c = cell(q[0], q[2]);
        self.map.done.get(&format!("{k}@{},{}", c.0, c.1)).copied().unwrap_or(0)
    }

    fn wall(&mut self, s: Step, more: u8) {
        let w = self.map.walls.entry(s).or_default();
        if *w < EDGE {
            *w = (*w + more).min(8);
        }
    }

    /// What the game asks for now, in its own words.
    pub fn goal(&self) -> Option<String> {
        let a = *self.goals.keys().filter(|a| self.h.m.rd(**a + 0x48, 2) == [1, 0]).max()?;
        let t = self.h.m.text(self.h.m.u(a + 0x3c), 90)?;
        t.lines().next().map(|l| l.trim().to_string()).filter(|l| l.len() > 2)
    }

    /// The named places that carry the words of the goals he has now.
    fn aims(&self) -> Vec<(f32, String, P)> {
        let mut r = vec![];
        for a in self.goals.keys().filter(|a| self.h.m.rd(**a + 0x48, 2) == [1, 0]) {
            let Some(w) = self.h.name(*a).map(|n| words(n.rsplit('!').next().unwrap_or(""))) else { continue };
            let mut l: HashMap<Cell, (f32, String, P)> = HashMap::new();
            for (n, q) in self.named.iter().filter(|n| n.1[0].hypot(n.1[2]) > 1500.0) {
                let same = words(n).intersection(&w).count();
                if same > 0 {
                    l.entry(cell(q[0] / 8.0, q[2] / 8.0)).or_insert((0.0, n.clone(), *q)).0 += same as f32;
                }
            }
            r.extend(l.into_values());
        }
        r.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        r.truncate(6);
        r
    }

    /// Did the world answer? A film, or a goal of the game that changed.
    fn happened(&mut self) -> f32 {
        let mut r = 0.0;
        if self.h.look().is_some_and(|p| film(&p)) {
            self.h.skip(25.0);
            r += 3.0;
            self.log.push("film".into());
            self.h.rest(1.5);
        }
        for a in self.goals.keys().copied().collect::<Vec<_>>() {
            let now = self.h.m.rd(a, 0x50);
            let was = &self.goals[&a];
            if now.len() == 0x50 && now != *was {
                let done = now[0x49] == 1 && was[0x49] == 0;
                if now[0x48..0x4a] != was[0x48..0x4a] {
                    r += 5.0;
                    self.mind.goals += done as u32;
                    self.log.push(format!("goal {}: {}", if done { "done" } else { "changed" }, self.h.name(a).unwrap_or_default()));
                }
                self.goals.insert(a, now);
            }
        }
        r
    }

    /// Not a hair of movement whatever he does: some menu or page is open.
    fn frozen(&mut self, a: f32) -> bool {
        let h = self.me();
        self.stick(a + std::f32::consts::PI, 1.0, 0.3);
        if self.me() != h {
            return false;
        }
        for b in [A, A, B, A, START, B] {
            self.h.press(b);
            self.h.rest(0.8);
            self.stick(a + std::f32::consts::PI, 1.0, 0.3);
            if self.me() != h || self.h.gone() {
                self.log.push("closed a page".into());
                return true;
            }
        }
        false
    }

    /// His map near here did not help: bumps lose weight (edges stay).
    fn doubt(&mut self) {
        let h = self.me();
        let (c, l) = (cell(h[0], h[2]), layer(h[1]));
        self.map.walls.retain(|s, w| {
            if s.0 == l && (s.1 .0 - c.0).abs() < 8 && (s.1 .1 - c.1).abs() < 8 && *w < EDGE {
                *w /= 2;
            }
            *w > 0
        });
    }

    fn trap(&self, h: P) -> Option<i32> {
        self.map.traps.keys().copied().find(|y| (*y as f32 - h[1]).abs() < 30.0)
    }

    /// Not over this edge again, nor right beside it.
    fn edge(&mut self, c: Cell, e: Cell, l: i32) {
        let (dx, dz) = (e.0 - c.0, e.1 - c.1);
        for s in -1..=1 {
            let o = (c.0 - dz * s, c.1 + dx * s);
            for q in [(dx, dz), ((dx - dz).clamp(-1, 1), (dz + dx).clamp(-1, 1)), ((dx + dz).clamp(-1, 1), (dz - dx).clamp(-1, 1))] {
                self.map.walls.insert((l, o, (o.0 + q.0, o.1 + q.1)), EDGE);
            }
        }
    }

    /// The way out he knows: there, and on until well away from the edge.
    fn out(&mut self, k: i32, end: Instant) -> bool {
        let h = self.me();
        let Some([x, z, a]) = self.map.traps[&k].iter().copied().min_by(|a, b| (a[0] - h[0]).hypot(a[1] - h[2]).total_cmp(&(b[0] - h[0]).hypot(b[1] - h[2]))) else { return false };
        self.travel(x, z, end.min(Instant::now() + secs(14.0)), 90.0, 6.0, true);
        for _ in 0..8 {
            self.stick(a, 1.0, 0.2);
        }
        let ok = self.trap(self.me()).is_none();
        self.log.push(format!("known way out {}", if ok { "worked" } else { "did not work" }));
        ok
    }

    /// Trapped: leaves the goal for a while and goes where he has been least, straight on as long as it works; higher
    /// ground counts as a way out.
    fn search(&mut self, end: Instant) -> bool {
        let end = end.min(Instant::now() + secs(22.0));
        let mut last = self.me();
        let y0 = last[1];
        let mut dir: Option<f32> = None;
        while !self.over(end) {
            let h = self.me();
            let c = cell(h[0], h[2]);
            *self.been.entry(c).or_default() += 1;
            if h[1] > y0 + 130.0 {
                let b = (h[2] - last[2]).atan2(h[0] - last[0]);
                let k = self.trap([0.0, y0, 0.0]).unwrap_or(y0 as i32);
                self.map.traps.entry(k).or_default().push([last[0], last[2], b]);
                self.log.push(format!("found a way up at {:.0},{:.0}", h[0], h[2]));
                self.stick(b, 1.0, 1.25);
                return true;
            }
            if h[1] < y0 + 25.0 {
                last = h;
            }
            let a = dir.unwrap_or_else(|| {
                let mut best = (f32::MAX, 0.0);
                for i in 0..8 {
                    let q = i as f32 * std::f32::consts::FRAC_PI_4;
                    let trod: f32 = (1..5).map(|r| *self.been.get(&(c.0 + (q.cos() * r as f32).round() as i32, c.1 + (q.sin() * r as f32).round() as i32)).unwrap_or(&0) as f32 / r as f32).sum();
                    let v = trod + *self.map.walls.get(&(layer(h[1]), c, toward(c, q))).unwrap_or(&0) as f32 + self.roll() * 0.35;
                    if v < best.0 {
                        best = (v, q);
                    }
                }
                best.1
            });
            dir = Some(a);
            self.stick(a, 1.0, 0.3);
            let g = self.me();
            if flat(g, h) < 45.0 {
                for t in [0.5, 0.4] {
                    self.h.stick(a, 1.0, 0.12, A);
                    self.stick(a, 1.0, t);
                }
                let g2 = self.me();
                if g2[1] < g[1] + 60.0 && flat(g2, g) < 90.0 {
                    self.wall((layer(h[1]), c, toward(c, a)), 2);
                    dir = None;
                }
            }
        }
        false
    }

    fn travel(&mut self, x: f32, z: f32, end: Instant, near: f32, patience: f32, wet: bool) -> (Went, f32) {
        let (mut best, mut gain, mut got) = (1e9f32, Instant::now(), 0.0);
        let mut look: Option<Instant> = None;
        while !self.over(end) {
            let Some(mut h) = self.h.me() else {
                // (another level is loading)
                self.h.rest(0.2);
                if gain.elapsed() > secs(patience) {
                    return (Went::Elsewhere, got);
                }
                continue;
            };
            let dist = (x - h[0]).hypot(z - h[2]);
            if dist < near {
                return (Went::There, got);
            }
            if look.is_none_or(|l| l.elapsed() > secs(1.5)) {
                let r = self.happened();
                look = Some(Instant::now());
                if r > 0.0 {
                    got += r;
                    h = self.me();
                    gain = Instant::now();
                }
            }
            if let Some(k) = self.trap(h).filter(|_| !wet) {
                if let Some((c0, c1, l0)) = self.dry.take() {
                    let c = cell(h[0], h[2]);
                    self.edge(c0, if c != c0 { c } else { c1 }, l0);
                }
                if !self.out(k, end) {
                    self.search(end);
                }
                (gain, best) = (Instant::now(), 1e9);
                continue;
            }
            let (c, l) = (cell(h[0], h[2]), layer(h[1]));
            let w = route(&self.map, c, cell(x, z), l);
            let (tx, tz) = if w.len() > 3 { (w[2].0 as f32 * CELL, w[2].1 as f32 * CELL) } else { (x, z) };
            let a = (tz - h[2]).atan2(tx - h[0]);
            self.stick(a, 1.0, 0.22);
            let g = self.h.me().unwrap_or(h);
            let (m1, e) = (flat(g, h), cell(g[0], g[2]));
            if m1 > 1200.0 {
                return (Went::Elsewhere, got);
            }
            if e != c && (e.0 - c.0).abs().max((e.1 - c.1).abs()) == 1 {
                // (fell: not there again, seen from above)
                if g[1] < h[1] - 90.0 || self.high - g[1] > 420.0 {
                    self.map.walls.insert((l, c, e), EDGE);
                    self.high = g[1];
                } else {
                    self.map.ways.insert((l, c, e));
                    self.map.walls.remove(&(l, c, e));
                }
            }
            self.high = g[1].max(self.high - 12.0);
            if !wet && e != c && self.trap(g).is_none() {
                self.dry = Some((c, e, l));
            }
            // blocked: hop at it first; if that fails too, it is a wall on his map
            if m1 < 28.0 {
                if m1 == 0.0 && self.frozen(a) {
                    // somebody he bumped into wanted to talk: around them now, not the same hop again
                    let o = toward(c, a);
                    for d in DIRS {
                        self.wall((l, o, (o.0 + d.0, o.1 + d.1)), 6);
                    }
                    self.wall((l, c, o), 8);
                    self.stick(a + std::f32::consts::PI, 1.0, 0.35);
                    let side = if self.roll() < 0.5 { 1.7 } else { -1.7 };
                    self.stick(a + side, 1.0, 0.8);
                    gain = Instant::now();
                    continue;
                }
                self.h.stick(a, 1.0, 0.12, A);
                self.stick(a, 1.0, 0.45);
                if flat(self.me(), g) < 60.0 {
                    self.wall((l, c, w.get(1).copied().unwrap_or(toward(c, a))), 1);
                }
            }
            if dist < best - 40.0 {
                (best, gain) = (dist, Instant::now());
            }
            if gain.elapsed() > secs(patience) {
                self.doubt();
                return (Went::GaveUp, got);
            }
        }
        (Went::Time, got)
    }

    /// Somebody or something to use: which button gets an answer? The one that did most often goes first.
    fn ask(&mut self, k: &str, q: P) -> f32 {
        let h = self.me();
        self.stick((q[2] - h[2]).atan2(q[0] - h[0]), 0.6, 0.35);
        let mut order: Vec<(&str, u16, f32)> = [("x", X), ("y", Y), ("b", B), ("rb", RB)]
            .into_iter()
            .map(|(n, b)| {
                let (t, r) = self.mind.buttons.get(n).copied().unwrap_or_default();
                (n, b, (r as f32 + 0.5) / (t as f32 + 1.0))
            })
            .collect();
        order.sort_by(|a, b| b.2.total_cmp(&a.2));
        let mut got = 0.0;
        for (n, b, _) in order.into_iter().take(3) {
            self.h.press(b);
            self.h.rest(1.9);
            let r = self.happened();
            let h = self.me();
            self.stick(0.0, 0.3, 0.12);
            let still = self.me() == h;
            let t = self.mind.buttons.entry(n.into()).or_default();
            t.0 += 1;
            if r > 0.0 || still {
                t.1 += 1;
                got += r + 1.0;
                self.log.push(format!("{k} answered to {n}"));
                // reads on until he can move again
                for _ in 0..6 {
                    let h = self.me();
                    self.stick(0.0, 0.3, 0.15);
                    if self.me() != h || self.h.gone() {
                        break;
                    }
                    self.h.press(A);
                    self.h.rest(0.7);
                }
                got += self.happened();
                break;
            }
        }
        got
    }

    /// Who is really there: only the living change from moment to moment.
    fn alive(&mut self, near: f32) -> Vec<(u32, P)> {
        let h = self.me();
        let all: Vec<(u32, P)> = self.h.actors().into_iter().filter(|(_, q)| (1.0..near).contains(&far(*q, h)) && (q[1] - h[1]).abs() < 250.0).collect();
        let was: Vec<Vec<u8>> = all.iter().map(|a| self.h.m.rd(a.0, 0x600)).collect();
        self.h.rest(0.25);
        all.into_iter().zip(was).filter(|(a, w)| self.h.m.rd(a.0, 0x600) != *w).map(|(a, _)| (a.0, self.h.actor(a.0).unwrap_or(a.1))).collect()
    }

    /// Up to them, turned to them: near enough to strike?
    fn close_to(&mut self, a: u32, near: f32) -> bool {
        let h = self.me();
        let Some(q) = self.h.actor(a) else { return false };
        let g = (q[2] - h[2]).atan2(q[0] - h[0]);
        if flat(q, h) > near {
            self.stick(g, 1.0, 0.1);
            return false;
        }
        self.stick(g, 0.7, 0.07);
        true
    }

    /// The game says which buttons, somebody is there to try them on.
    fn lesson(&mut self, old: &str, end: Instant) -> f32 {
        let all = self.alive(1800.0);
        let end = end.min(Instant::now() + secs(30.0));
        let mut tried: HashMap<u32, u32> = HashMap::new();
        while !self.over(end) {
            let h = self.me();
            let Some(a) = all.iter().map(|a| a.0).min_by_key(|a| (tried.get(a).copied().unwrap_or(0), self.h.actor(*a).map_or(i32::MAX, |q| far(q, h) as i32))) else { break };
            *tried.entry(a).or_default() += 1;
            let (until, mut n) = (end.min(Instant::now() + secs(7.0)), 0);
            while !self.over(until) && n < 4 {
                if !self.close_to(a, 115.0) {
                    continue;
                }
                n += 1;
                for b in old.chars() {
                    self.h.press(button(b));
                    self.h.rest(if b == 'y' { 0.42 } else { 0.25 });
                }
                if old.ends_with('x') {
                    for _ in 0..2 {
                        self.h.press(X);
                        self.h.rest(0.2);
                    }
                }
            }
            let now = self.h.look().and_then(|p| banner(&p));
            let r = self.happened();
            if r > 0.0 || now.as_deref() != Some(old) {
                self.log.push(format!("lesson {old} done"));
                return r + 2.0;
            }
        }
        0.0
    }

    /// Alive, near, and coming closer (or he is already at them), and striking them has not been pointless.
    fn foes(&mut self) -> Vec<u32> {
        let h = self.me();
        let hot = self.last_win.is_some_and(|w| w.elapsed() < secs(25.0));
        let mut r = vec![];
        for (a, q) in self.alive(900.0) {
            let was = self.seen.insert(a, q);
            if self.dull.get(&a).is_none_or(|d| *d < 4.0) && (self.hit.contains(&a) || hot || was.is_some_and(|w| far(q, w) > 25.0)) {
                r.push((far(q, h), a));
            }
        }
        r.sort_by(|a, b| a.0.total_cmp(&b.0));
        r.into_iter().map(|a| a.1).collect()
    }

    /// Which moves finish somebody off? Those that did are used more.
    fn fight(&mut self, mut foes: Vec<u32>, end: Instant) -> f32 {
        let end = end.min(Instant::now() + secs(25.0));
        let mut won = 0.0;
        while let Some(a) = foes.first().copied().filter(|_| !self.over(end)) {
            let mut mv = (f32::MIN, MOVES[0]);
            for k in MOVES {
                let (t, w) = self.mind.moves[k];
                let v = (w as f32 + 1.0) / (t as f32 + 1.5) + 0.25 * self.roll();
                if v > mv.0 {
                    mv = (v, k);
                }
            }
            let mv = mv.1;
            let (until, mut hits) = (end.min(Instant::now() + secs(3.0)), 0);
            while !self.over(until) && hits < 2 {
                if !self.close_to(a, 120.0) {
                    if self.h.actor(a).is_none() {
                        break;
                    }
                    continue;
                }
                hits += 1;
                for b in mv.chars() {
                    self.h.press(button(b));
                    self.h.rest(if b == 'y' { 0.4 } else { 0.22 });
                }
            }
            self.hit.insert(a);
            let there = self.alive(1500.0).iter().any(|b| b.0 == a);
            // (out of reach, he did not even strike: that says nothing about the move)
            if hits > 0 {
                let m = self.mind.moves.get_mut(mv).unwrap();
                m.0 += 1;
                m.1 += !there as u32;
            }
            if !there && hits > 0 {
                won += 1.0;
                self.last_win = Some(Instant::now());
                self.dull.remove(&a);
                self.log.push(format!("beat one with {mv}"));
            } else {
                *self.dull.entry(a).or_default() += if hits > 0 { 0.5 } else { 0.2 };
            }
            if self.happened() > 0.0 {
                break;
            }
            foes = self.foes();
        }
        won
    }

    /// Some seconds of play by his own choice.
    pub fn play(&mut self, for_secs: f32) -> f32 {
        let began = Instant::now();
        let end = began + secs(for_secs);
        let mut all = self.happened();
        while !self.over(end) {
            let strip = self.h.look().and_then(|p| banner(&p)).unwrap_or_default();
            // a button he cannot read by its colour: the direction pad is the grey one
            if strip == "?" && self.nag.insert("?".into(), 1).is_none() {
                for b in [UP, DOWN] {
                    self.h.press(b);
                    self.h.rest(1.0);
                }
            }
            if !strip.is_empty() && strip != "?" && self.nag.get(&strip).is_none_or(|n| *n < 3) && !self.alive(1800.0).is_empty() {
                let r = self.lesson(&strip, end);
                all += r;
                let n = self.nag.entry(strip).or_default();
                *n = if r > 0.0 { 0 } else { *n + 1 };
                continue;
            }
            let h = self.me();
            self.stick(0.0, 0.4, 0.15);
            if self.me() == h {
                self.frozen(0.0);
            }
            let foes = self.foes();
            if !foes.is_empty() {
                let w = self.fight(foes, end);
                all += w;
                if w > 0.0 {
                    continue;
                }
            }
            let Some((k, q)) = self.choose() else {
                self.h.rest(1.0);
                continue;
            };
            let (went, mut r) = self.travel(q[0], q[2], end, 170.0, if k.starts_with("goal:") { 12.0 } else { 9.0 }, false);
            match went {
                Went::Time => {
                    all += r;
                    break;
                }
                Went::Elsewhere => return all + r,
                Went::GaveUp => {
                    let y = self.me()[1];
                    if self.failed.replace(y).is_some_and(|f| (f - y).abs() < 30.0) {
                        self.search(end);
                    }
                }
                Went::There => {
                    self.failed = None;
                    if ["Talk", "Action", "Actor", "Shrine"].iter().any(|w| k.contains(w)) {
                        r += self.ask(&k, q);
                    }
                }
            }
            r += self.happened();
            all += r;
            let c = cell(q[0], q[2]);
            *self.map.done.entry(format!("{k}@{},{}", c.0, c.1)).or_default() += 1;
            self.mind.learn(k.split(':').next().unwrap_or(""), r);
        }
        self.mind.minutes += began.elapsed().as_secs_f32() / 60.0;
        all
    }

    /// Where to now: what the game asks for first, else what was good for something so far, near rather than far.
    fn choose(&self) -> Option<(String, P)> {
        let h = self.me();
        let aims = self.aims();
        let mut c: Vec<(f32, String, P)> = vec![];
        // he has been where the goal is and nothing happened: the people and things to use there
        let near: Vec<P> = aims.iter().take(4).filter(|a| self.visited(&format!("goal:{}", a.1), a.2) > 0).map(|a| a.2).collect();
        for (k, q) in &self.what {
            let (dn, s) = (self.visited(k, *q) as f32, flat(*q, h) + (q[1] - h[1]).abs() * 1.5);
            let there = ["Talk", "Action", "Actor"].iter().any(|w| k.contains(w)) && near.iter().any(|g| far(*g, *q) < 1900.0);
            let v = if there { 60.0 / (1.0 + dn).powi(3) } else { self.mind.worth(k) / (1.0 + dn * 3.0) };
            c.push((v / (1.0 + s / 2500.0), k.clone(), *q));
        }
        for (i, (v, n, q)) in aims.into_iter().enumerate() {
            let k = format!("goal:{n}");
            let dn = self.visited(&k, q) as f32;
            c.push((9.0 * v / (1.0 + dn).powi(3) / (1.0 + i as f32), k, q));
        }
        c.into_iter().max_by(|a, b| a.0.total_cmp(&b.0)).map(|c| (c.1, c.2))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_what_he_learned() {
        // his first notes: one level, not named
        let old = r#"{"v":2,"walls":{"-6:29,126>30,126":9,"bad":1},"ways":{"-6:1,1>1,2":1},"done":{"ZReward@3,4":2},"traps":{"-1866":[[4211,18968,3.14]]},"kinds":{"ZReward":[4,10.0]},"buttons":{"y":[23,4]},"moves":{"xxx":[6,2]}}"#;
        let m = Mind::read(old, "here");
        let again = Mind::read(&m.text(), "elsewhere");
        for m in [&m, &again] {
            let l = &m.maps["here"];
            assert_eq!((l.walls.len(), l.ways.len(), l.done["ZReward@3,4"], l.traps[&-1866].len()), (1, 1, 2, 1));
            assert_eq!((m.moves["xxx"], m.buttons["y"], m.kinds["ZReward"]), ((6, 2), (23, 4), (4, 10.0)));
        }
        assert_eq!(again.maps.len(), 1);
        assert!(m.worth("ZReward") > 1.0 && m.worth("new") == 1.0);
        assert!(Mind::read("{half writ", "x").maps.is_empty());
    }

    #[test]
    fn walks_around_what_stopped_him() {
        let mut m = Map::default();
        assert_eq!(route(&m, (0, 0), (4, 0), 0).len(), 5);
        // a wall between x = 1 and 2, three cells high
        for z in -1..=1 {
            for d in -1..=1 {
                m.walls.insert((0, (1, z), (2, z + d)), 8);
            }
        }
        let r = route(&m, (0, 0), (4, 0), 0);
        assert!(r.windows(2).all(|s| !m.walls.contains_key(&(0, s[0], s[1]))), "{r:?}");
        // (on another height it is not there)
        assert_eq!(route(&m, (0, 0), (4, 0), 1).len(), 5);
    }

    #[test]
    fn reads_goals_and_hints() {
        assert_eq!(words("Objective_01_Find_Dojo"), HashSet::from(["dojo".to_string()]));
        assert!(words("PC04_C01_DojoSlidingDoors_07").contains("dojo"));
        // a strip with a yellow and then a blue button on it
        let mut p = Pic { w: 640, h: 400, px: vec![0xff202020; 640 * 400] };
        assert_eq!(banner(&p), None);
        assert!(!film(&p));
        for y in 24..44 {
            for x in 240..400 {
                p.px[y * 640 + x] = 0xffd8c8a0;
            }
        }
        assert_eq!(banner(&p).as_deref(), Some("?"));
        for (x0, ink) in [(270, 0xffe8a020), (330, 0xff3050d0)] {
            for y in 30..40 {
                for x in x0..x0 + 8 {
                    p.px[y * 640 + x] = ink;
                }
            }
        }
        assert_eq!(banner(&p).as_deref(), Some("yx"));
        p.px.fill(0xff000000);
        assert!(film(&p));
    }
}
