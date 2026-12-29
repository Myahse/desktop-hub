//! What Momo sees of Zuma Deluxe: the level (from the game's own files: background, the paths the balls
//! roll on, where the frog sits) and, in a picture of the game, every ball: place and colour.

use crate::zuma::{Ball, Gift, WIDE};
use std::path::Path;

pub const W: usize = 640;
pub const H: usize = 480;
type P = (f32, f32);

pub struct Lane {
    /// a point every pixel along the way
    pub at: Vec<P>,
    /// in a tunnel there
    pub hidden: Vec<bool>,
}

pub struct Level {
    pub name: String,
    pub frog: P,
    pub lanes: Vec<Lane>,
    /// 640 x 480, 0xRRGGBB; empty until `open`
    pub back: Vec<u32>,
    /// a few of its pixels, to know it by
    pub few: Vec<u32>,
    pub file: std::path::PathBuf,
    /// the very last one: no picture of it, only stars and a dark purple mist that move
    pub space: bool,
}

impl Level {
    /// Balls go out of sight on the way (not just where they come in, or fall in the hole).
    pub fn tunnels(&self) -> bool {
        self.lanes.iter().any(|l| {
            let n = l.hidden.len();
            n > 400 && l.hidden[200..n - 100].iter().filter(|h| **h).count() > 60
        })
    }

    pub fn open(&mut self) {
        if self.back.is_empty() {
            self.back = if self.space { vec![0; W * H] } else { picture(&self.file).unwrap_or_default() };
        }
    }
}

fn picture(p: &Path) -> Option<Vec<u32>> {
    let f = crate::crafts::thumb(p, W as u32)?;
    (f.w == W && f.h == H).then(|| f.px.iter().map(|p| p & 0xff_ffff).collect())
}

fn few() -> impl Iterator<Item = usize> {
    (0..W * H).step_by(331).filter(|i| i / W > 40)
}

/// a ball that was found: which lane, how far along, which colour
#[derive(Clone, Copy, Debug)]
pub struct Found {
    pub lane: usize,
    pub s: f32,
    pub colour: u8,
    pub gift: Option<Gift>,
}

fn rgb(p: u32) -> [f32; 3] {
    [(p >> 16 & 255) as f32, (p >> 8 & 255) as f32, (p & 255) as f32]
}

fn lane(d: &[u8]) -> Option<Lane> {
    // "CURV", version, one unknown number, notes of the level editor, how many points, the first one, then steps
    let u32_at = |i: usize| Some(u32::from_le_bytes(d.get(i..i + 4)?.try_into().ok()?));
    if d.get(..4)? != b"CURV" {
        return None;
    }
    let b = 16 + u32_at(12)? as usize;
    let (n, mut x, mut y) = (u32_at(b)? as usize, f32::from_bits(u32_at(b + 4)?), f32::from_bits(u32_at(b + 8)?));
    let mut l = Lane { at: vec![(x, y)], hidden: vec![*d.get(b + 12)? != 0] };
    for q in d.get(b + 14..)?.chunks_exact(4).take(n) {
        x += q[0] as i8 as f32 / 100.0;
        y += q[1] as i8 as f32 / 100.0;
        l.at.push((x, y));
        l.hidden.push(q[2] != 0);
    }
    (l.at.len() > 200).then_some(l)
}

/// Every level of the game in this folder.
pub fn levels(game: &Path) -> Vec<Level> {
    // (Windows' picture reader wants its own kind of slash)
    let game = std::path::PathBuf::from(game.to_string_lossy().replace('/', "\\"));
    let Ok(text) = std::fs::read(game.join("levels").join("levels.xml")) else { return vec![] };
    let text = String::from_utf8_lossy(&text);
    let mut out = vec![];
    for g in text.split("<Graphics ").skip(1) {
        let head = g.split('>').next().unwrap_or("");
        let get = |k: &str| {
            let k = format!("{k}=\"");
            let i = if head.starts_with(&k) { 0 } else { head.find(&format!(" {k}"))? + 1 } + k.len();
            head[i..].split('"').next()
        };
        let one = || {
            let id = get("id")?;
            // (only plain names: nothing leads out of the game's folder)
            let plain = |s: &str| s.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c));
            let dir = game.join("levels").join(Some(id).filter(|s| plain(s))?);
            let lanes: Vec<Lane> = ["curve", "curve2"].iter().filter_map(|k| get(k)).filter(|s| plain(s)).filter_map(|c| lane(&std::fs::read(dir.join(format!("{c}.dat"))).ok()?)).collect();
            (!lanes.is_empty()).then_some(())?;
            let space = get("space") == Some("true");
            let file = if space { Default::default() } else { dir.join(format!("{}.jpg", get("image").filter(|s| plain(s))?)) };
            let back = if space { vec![] } else { picture(&file)? };
            Some(Level { name: get("dispname").unwrap_or(id).into(), frog: (get("gx")?.parse().ok()?, get("gy")?.parse().ok()?), lanes, back: vec![], few: few().filter_map(|i| back.get(i).copied()).collect(), file, space })
        };
        out.extend(one());
    }
    out
}

/// Which level this is a picture of.
pub fn which(all: &[Level], pic: &[u32]) -> Option<usize> {
    let score = |l: &Level| {
        let mut d: Vec<u32> = few().zip(&l.few).map(|(i, b)| rgb(*b).iter().zip(rgb(pic[i])).map(|(a, b)| (a - b).abs() as u32).sum()).collect();
        let k = d.len() * 45 / 100;
        *d.select_nth_unstable(k).1
    };
    let (d, i) = all.iter().enumerate().filter(|x| !x.1.space).map(|(i, l)| (score(l), i)).min()?;
    (d < 40).then_some(i)
}

/// The same, with the last level too: that one is known by the frog sitting in its place.
pub fn level(all: &[Level], pic: &[u32], frog: &Frog) -> Option<usize> {
    which(all, pic).or_else(|| all.iter().position(|l| l.space && frog.looks(l, pic).is_some()))
}

/// Not the space behind the balls: brighter than its mist, or of another colour (that is dark and purple).
fn stands_out(p: u32) -> bool {
    let [r, g, b] = rgb(p);
    let hi = r.max(g).max(b);
    let mist = b >= r && r >= g && r > b * 0.2 && g < b * 0.55;
    hi > 118.0 || hi > 50.0 && !mist
}

/// (testing) The three levels most like it, and how far off each is.
#[cfg(test)]
pub fn nearest(all: &[Level], pic: &[u32]) -> Vec<(u32, u32, u32, String)> {
    let mut v: Vec<_> = all.iter().filter(|l| !l.space).map(|l| {
        let mut d: Vec<u32> = few().zip(&l.few).map(|(i, b)| rgb(*b).iter().zip(rgb(pic[i])).map(|(a, b)| (a - b).abs() as u32).sum()).collect();
        d.sort();
        (d[d.len() * 25 / 100], d[d.len() * 35 / 100], d[d.len() * 45 / 100], l.name.clone())
    }).collect();
    v.sort();
    v.truncate(4);
    v
}

/// The colour of a pixel, if it is one a ball could have: blue, yellow, red, green, purple, white.
fn colour(p: u32) -> Option<u8> {
    let [r, g, b] = rgb(p);
    let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
    if hi < 60.0 {
        return None;
    }
    let sat = (hi - lo) / hi;
    if sat < 0.30 {
        return (hi > 120.0).then_some(5);
    }
    if sat < 0.42 {
        return None;
    }
    let h = if hi == r { (g - b) / (hi - lo) } else if hi == g { 2.0 + (b - r) / (hi - lo) } else { 4.0 + (r - g) / (hi - lo) }.rem_euclid(6.0) * 60.0;
    Some(match h {
        h if h < 25.0 || h >= 335.0 => 2,
        h if h < 75.0 => 1,
        h if h < 170.0 => 3,
        h if h < 255.0 => 0,
        _ => 4,
    })
}

/// A white ball, or only what is left in the air where some have just burst: pink puffs, dust, the points.
/// (measured: a white ball is bright and grey, a white bomb black in the middle; puffs are pink and dust is dark)
fn white(votes: u32, px: impl Iterator<Item = u32>) -> bool {
    let (mut n, mut sum, mut sq, mut sat, mut bright) = (0.0f32, 0.0, 0.0, 0.0, 0.0);
    for p in px {
        let [r, g, b] = rgb(p);
        let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
        n += 1.0;
        sum += hi;
        sq += hi * hi;
        sat += (hi - lo) / hi.max(1.0);
        bright += (hi > 200.0) as u8 as f32;
    }
    let n = n.max(1.0);
    let (mean, sat, bright) = (sum / n, sat / n, bright / n);
    let spread = (sq / n - mean * mean).max(0.0).sqrt();
    votes as f32 >= n * 0.46 && (sat <= 0.25 && bright >= 0.12 && spread > 5.0 || spread >= 60.0 || bright >= 0.8 && spread > 15.0)
}

fn most(votes: &[u32; 6]) -> Option<(u8, f32)> {
    let sum: u32 = votes.iter().sum();
    // (white is what is left when no real colour shows: grooves and gleams have it too)
    let best = (0..5).max_by_key(|&i| votes[i])?;
    if votes[best] * 100 >= sum * 28 {
        return Some((best as u8, votes[best] as f32));
    }
    (votes[5] * 2 > sum).then_some((5, votes[5] as f32))
}

/// Every ball that shows, along the lanes.
pub fn balls(l: &Level, pic: &[u32]) -> Vec<Found> {
    // what is not background (a shadow only makes it darker, in its own colour)
    let new: Vec<bool> = if l.space { pic.iter().map(|p| stands_out(*p)).collect() } else { pic.iter().zip(&l.back).map(|(p, b)| {
        let (p, b) = (rgb(*p), rgb(*b));
        let k = (p[0] * b[0] + p[1] * b[1] + p[2] * b[2]) / (b[0] * b[0] + b[1] * b[1] + b[2] * b[2]).max(1.0);
        let off: f32 = p.iter().zip(b).map(|(p, b)| (p - k * b).abs()).sum();
        let gap: f32 = p.iter().zip(b).map(|(p, b)| (p - b).abs()).sum();
        off > 34.0 || k > 1.25 && gap > 60.0
    }).collect() };
    let is = |x: f32, y: f32| {
        let (x, y) = (x.round() as i32, y.round() as i32);
        x >= 0 && y >= 0 && x < W as i32 && y < H as i32 && new[y as usize * W + x as usize]
    };
    let disc: Vec<P> = (-12..=12).flat_map(|y| (-12..=12).map(move |x| (x as f32, y as f32))).filter(|p| p.0 * p.0 + p.1 * p.1 <= 150.0).collect();
    let mut out = vec![];
    for (n, lane) in l.lanes.iter().enumerate() {
        let len = lane.at.len();
        let way = |s: usize| {
            let (a, b) = (lane.at[s.saturating_sub(4)], lane.at[(s + 4).min(len - 1)]);
            let d = (b.0 - a.0).hypot(b.1 - a.1).max(0.01);
            ((b.0 - a.0) / d, (b.1 - a.1) / d)
        };
        // how much like the middle of a ball each place is: full there, empty in the corners between two
        let like: Vec<f32> = (0..len).map(|s| {
            let (x, y) = lane.at[s];
            // (the golden skull sits on the end of the way; in space the game's frame would count as balls)
            if lane.hidden[s] || l.space && y < 22.0 || s + 42 > len || x < 2.0 || y < 2.0 || x > W as f32 - 3.0 || y > H as f32 - 3.0 {
                return 0.0;
            }
            let on = disc.iter().step_by(3).filter(|d| (x + d.0) >= 0.0 && is(x + d.0, y + d.1)).count() as f32 / (disc.len() as f32 / 3.0);
            if on < 0.45 {
                return 0.0;
            }
            let mut corners = 0.0;
            for e in [-16i32, 16] {
                let q = (s as i32 + e).clamp(0, len as i32 - 1) as usize;
                let ((cx, cy), w) = (lane.at[q], way(q));
                for side in [-1.0, 1.0] {
                    for far in [11.0, 13.0, 15.0] {
                        corners += is(cx - w.1 * far * side, cy + w.0 * far * side) as u8 as f32 / 12.0;
                    }
                }
            }
            (on - 0.75 * corners - 0.30).max(0.0)
        }).collect();
        // the best row of balls that do not lie on each other
        let apart = WIDE as usize - 3;
        let mut best = vec![(0.0f32, false); len + 1];
        for s in 0..len {
            let take = like[s] + if s + 1 >= apart { best[s + 1 - apart].0 } else { 0.0 };
            best[s + 1] = if like[s] > 0.08 && take > best[s].0 { (take, true) } else { (best[s].0, false) };
        }
        let mut s = len;
        while s > 0 {
            if !best[s].1 {
                s -= 1;
                continue;
            }
            let (x, y) = lane.at[s - 1];
            let mut votes = [0u32; 6];
            for d in &disc {
                if is(x + d.0, y + d.1) {
                    if let Some(c) = colour(pic[(y + d.1).round() as usize * W + (x + d.0).round() as usize]) {
                        votes[c as usize] += 1;
                    }
                }
            }
            if let Some((c, _)) = most(&votes).filter(|v| v.1 > 40.0 && (v.0 != 5 || white(votes[5], disc.iter().filter(|d| is(x + d.0, y + d.1)).map(|d| pic[(y + d.1).round() as usize * W + (x + d.0).round() as usize])))) {
                out.push(Found { lane: n, s: (s - 1) as f32, colour: c, gift: None });
            }
            s = (s + 1).saturating_sub(apart).min(s - 1);
        }
    }
    out
}

/// The results after a level won, with their OK button: where to press it.
pub fn results(pic: &[u32]) -> Option<P> {
    const LOOK: [(usize, usize, u32); 16] = [(170, 386, 0x6dac4d), (230, 386, 0x6dac4b), (420, 386, 0x6dac4b), (480, 386, 0x6eae4f), (170, 415, 0x2b3e29), (320, 415, 0x30412c), (470, 415, 0x2e402d), (320, 75, 0x7f7867), (290, 60, 0x8e8e7d), (350, 60, 0xc9c6c0), (112, 250, 0x98987e), (536, 250, 0x8d8c73), (112, 110, 0x999477), (536, 110, 0x9a997e), (150, 180, 0x4e694a), (490, 180, 0x4a6546)];
    LOOK.iter().all(|&(x, y, c)| rgb(pic[y * W + x]).iter().zip(rgb(c)).all(|(a, b)| (a - b).abs() < 36.0)).then_some((320.0, 387.0))
}

/// The frog's own picture (it looks down in it): to see which way it looks.
pub struct Frog(Vec<(P, [f32; 3])>);

impl Frog {
    pub fn new(game: &Path) -> Option<Frog> {
        let file = std::path::PathBuf::from(game.to_string_lossy().replace('/', "\\")).join("images").join("SMALLFROGonPAD.gif");
        let f = crate::crafts::thumb(&file, 512)?;
        let (cx, cy) = (f.w as f32 / 2.0, f.h as f32 / 2.0);
        let mut out = vec![];
        for y in (0..f.h).step_by(3) {
            for x in (0..f.w).step_by(3) {
                let (u, v) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                let r = u.hypot(v);
                // (not the ball in its mouth, nor the one on its back)
                if (10.0..46.0).contains(&r) && !(v > 12.0 && u.abs() < 19.0) && !(v < -17.0 && u.abs() < 9.0) {
                    out.push(((u, v), rgb(f.px[y * f.w + x])));
                }
            }
        }
        Some(Frog(out))
    }

    /// Where it looks (one step from its middle); None: it can't be seen there (a menu in front of it).
    pub fn looks(&self, l: &Level, pic: &[u32]) -> Option<P> {
        // (dx, dy: some levels say it sits a pixel or two beside where it is drawn)
        let off = |a: f32, dx: f32, dy: f32| {
            let (s, c) = a.sin_cos();
            let mut sum = 0.0;
            for &((u, v), was) in &self.0 {
                // (looking down is the way (0, 1))
                let (x, y) = (l.frog.0 + dx + u * s + v * c, l.frog.1 + dy - u * c + v * s);
                let at = y as usize * W + x as usize;
                sum += pic.get(at).map_or(300.0, |p| rgb(*p).iter().zip(was).map(|(a, b)| (a - b).abs()).sum::<f32>());
            }
            sum / self.0.len() as f32
        };
        let best = |v: &mut dyn Iterator<Item = f32>, dx: f32, dy: f32| v.map(|a| (off(a, dx, dy), a)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
        let (_, first) = best(&mut (0..72).map(|i| i as f32 * std::f32::consts::TAU / 72.0), 0.0, 0.0);
        let near = |dx, dy| best(&mut (-4..=4).map(|i| first + i as f32 * 0.0218), dx, dy);
        let (mut d, mut a) = near(0.0, 0.0);
        if d >= 80.0 {
            for i in 0..15 {
                let v = near((i % 5 - 2) as f32, (i / 5 - 1) as f32);
                if v.0 < d {
                    (d, a) = v;
                }
            }
        }
        (d < 100.0).then(|| (a.cos(), a.sin()))
    }
}

/// The ball in the frog's mouth and the one on its back, when it looks that way.
pub fn mouth(l: &Level, pic: &[u32], w: P) -> (Option<u8>, Option<u8>) {
    let look = |far: f32, r: i32, least: u32| {
        let (cx, cy) = (l.frog.0 + w.0 * far, l.frog.1 + w.1 * far);
        let mut votes = [0u32; 6];
        for y in -r..=r {
            for x in -r..=r {
                let (px, py) = ((cx.round() as i32 + x) as usize, (cy.round() as i32 + y) as usize);
                if x * x + y * y <= r * r && px < W && py < H {
                    if let Some(c) = colour(pic[py * W + px]) {
                        votes[c as usize] += 1;
                    }
                }
            }
        }
        // (its tongue is pale too)
        most(&votes).filter(|v| v.1 >= least as f32 * if v.0 == 5 { 2.5 } else { 1.0 }).map(|v| v.0)
    };
    (look(MOUTH, 9, 60), look(BACK, 5, 20))
}

/// where the two balls are, from the middle of the frog towards where it looks
const MOUTH: f32 = 30.0;
const BACK: f32 = -27.0;

/// The game's own balls, the special ones too (a bomb, slower, backwards, a steadier aim): to tell them apart.
pub struct Marks {
    spots: Vec<P>,
    /// to each colour: what it carries, and how light each spot is
    looks: [Vec<(Option<Gift>, Vec<f32>)>; 6],
}

/// how much more a ball must be like a special one than like a plain one
const SURER: f32 = 0.06;

impl Marks {
    pub fn new(game: &Path) -> Option<Marks> {
        let dir = std::path::PathBuf::from(game.to_string_lossy().replace('/', "\\")).join("images");
        let spots: Vec<P> = (-12..=12).step_by(2).flat_map(|y| (-12..=12).step_by(2).map(move |x| (x as f32, y as f32))).filter(|p| p.0.hypot(p.1) < 12.5).collect();
        let mut looks: [Vec<(Option<Gift>, Vec<f32>)>; 6] = Default::default();
        for (looks, colour) in looks.iter_mut().zip(["Blue", "Yellow", "Red", "Green", "Purple", "White"]) {
            for (gift, name) in [(None, "Ball"), (Some(Gift::Bomb), "Bomb"), (Some(Gift::Slow), "Slow"), (Some(Gift::Back), "Backwards"), (Some(Gift::Aim), "Accuracy")] {
                // (a plain ball rolls: a strip of pictures, one under the other)
                let f = crate::crafts::thumb(&dir.join(format!("ba{name}{colour}.gif")), 4000)?;
                for t in (0..f.h / f.w).step_by(2) {
                    let mid = f.w as f32 / 2.0 - 0.5;
                    let one = &f.px[t * f.w * f.w..(t + 1) * f.w * f.w];
                    looks.push((gift, even(spots.iter().map(|p| light(one, f.w, f.w, mid + p.0, mid + p.1)).collect())));
                }
            }
        }
        Some(Marks { spots, looks })
    }

    /// What this ball carries, and how much surer that is than nothing.
    pub fn on(&self, l: &Level, pic: &[u32], f: &Found) -> (Option<Gift>, f32) {
        let at = &l.lanes[f.lane].at;
        let (mut plain, mut best) = (0.0f32, (None, 0.0f32));
        let (x, y) = at[(f.s.max(0.0) as usize).min(at.len() - 1)];
        // (the game draws them all upright, wherever they roll)
        for (dx, dy) in (0..25).map(|i| ((i % 5) as f32 * 1.5 - 3.0, (i / 5) as f32 * 1.5 - 3.0)) {
            let seen = even(self.spots.iter().map(|&(u, v)| light(pic, W, H, x + dx + u, y + dy + v)).collect());
            for (gift, look) in &self.looks[f.colour as usize] {
                let like: f32 = seen.iter().zip(look).map(|(a, b)| a * b).sum();
                if gift.is_none() {
                    plain = plain.max(like);
                } else if like > best.1 {
                    best = (*gift, like);
                }
            }
        }
        let surer = best.1 - plain;
        (best.0.filter(|_| surer > SURER && best.1 > 0.5), surer.max(0.0))
    }
}

/// how light a picture is at a place between its pixels
fn light(px: &[u32], w: usize, h: usize, x: f32, y: f32) -> f32 {
    let (x, y) = (x.clamp(0.0, w as f32 - 1.01), y.clamp(0.0, h as f32 - 1.01));
    let (i, j, u, v) = (x as usize, y as usize, x.fract(), y.fract());
    let l = |i: usize, j: usize| { let c = rgb(px[j * w + i]); c[0] * 0.3 + c[1] * 0.6 + c[2] * 0.1 };
    (l(i, j) * (1.0 - u) + l(i + 1, j) * u) * (1.0 - v) + (l(i, j + 1) * (1.0 - u) + l(i + 1, j + 1) * u) * v
}

/// the same, whatever the light: middle at 0, length 1
fn even(mut v: Vec<f32>) -> Vec<f32> {
    let mid = v.iter().sum::<f32>() / v.len() as f32;
    v.iter_mut().for_each(|x| *x -= mid);
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(0.01);
    v.iter_mut().for_each(|x| *x /= n);
    v
}

/// The steadier aim is on: a blue-green ray from his mouth to where he looks.
pub fn ray(l: &Level, pic: &[u32], w: P) -> bool {
    let on = (46..=70).step_by(4).filter(|&r| {
        let (x, y) = ((l.frog.0 + w.0 * r as f32) as usize, (l.frog.1 + w.1 * r as f32) as usize);
        x < W && y < H && {
            let c = rgb(pic[y * W + x]);
            c[1] - c[0] > 35.0 && c[2] - c[0] > 35.0 && (c[1] - c[2]).abs() < 45.0
        }
    }).count();
    on >= 5
}

/// How far the front of the chain may still have to the hole: just before a tunnel, it may be in it already.
pub fn front(l: &Level, balls: &[Ball]) -> f32 {
    l.lanes.iter().enumerate().filter_map(|(n, lane)| {
        let mut s = balls.iter().filter(|b| b.lane == n).map(|b| b.s as usize).max()?;
        if let Some(i) = (s..(s + 60).min(lane.hidden.len())).find(|&i| lane.hidden[i]) {
            s = (i..lane.hidden.len()).find(|&i| !lane.hidden[i]).unwrap_or(lane.hidden.len());
        }
        Some((lane.at.len() - s.min(lane.at.len())) as f32)
    }).fold(f32::MAX, f32::min)
}

/// The same balls, with where they are and how fast, for the shooter. `was`: what was seen `dt` seconds before.
pub fn moving(l: &Level, now: &[Found], was: &[Found], dt: f32) -> Vec<Ball> {
    let near = |f: &Found| was.iter().filter(|w| w.lane == f.lane && w.colour == f.colour).map(|w| f.s - w.s).filter(|d| (-20.0..26.0).contains(d)).min_by(|a, b| a.abs().total_cmp(&b.abs()));
    // from where on each lane's balls have a gap behind them (three gone at least: one he missed is no gap)
    let loose: Vec<f32> = l.lanes.iter().enumerate().map(|(n, lane)| {
        let mut s: Vec<f32> = now.iter().filter(|f| f.lane == n).map(|f| f.s).collect();
        s.sort_by(f32::total_cmp);
        s.windows(2).find(|w| w[1] - w[0] > WIDE * 2.6 && !lane.hidden[w[0] as usize..w[1] as usize].iter().any(|h| *h)).map_or(f32::MAX, |w| w[1])
    }).collect();
    now.iter().map(|f| {
        // (its neighbours roll as it does: the middle of them is surer than one alone)
        let mut d: Vec<f32> = now.iter().filter(|o| o.lane == f.lane && (o.s - f.s).abs() < 100.0).filter_map(near).collect();
        d.sort_by(f32::total_cmp);
        let v = if d.is_empty() || dt <= 0.0 { 0.0 } else { d[d.len() / 2] / dt };
        // (nothing pushes it any more: it stands still, or is pulled back)
        let v = if f.s >= loose[f.lane] { v.min(0.0) } else { v };
        let at = &l.lanes[f.lane].at;
        let s = f.s as usize;
        let (a, b) = (at[s.saturating_sub(3)], at[(s + 3).min(at.len() - 1)]);
        let n = (b.0 - a.0).hypot(b.1 - a.1).max(0.01);
        Ball { at: at[s], colour: f.colour, speed: ((b.0 - a.0) / n * v, (b.1 - a.1) / n * v), stands: f.s >= loose[f.lane], lane: f.lane, s: f.s, left: at.len() as f32 - f.s, gift: f.gift, after: 0.0 }
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn balls_stand_out_in_space() {
        // the mist and the dark, then a ball of each colour
        for p in [0x000000, 0x201040, 0x3a1a6c, 0x4a1458] {
            assert!(!stands_out(p), "{p:06x}");
        }
        for p in [0x2f80f0, 0xf0d030, 0xd02020, 0x20a040, 0xb040d0, 0xd0d0d0, 0x702010] {
            assert!(stands_out(p), "{p:06x}");
        }
    }

    #[test]
    fn white_balls_at_the_edges() {
        // a way right along each edge of the picture, with pale balls (or puffs) on it
        let ways: [Vec<P>; 4] = [
            (0..600).map(|i| (20.0 + i as f32, 476.0)).collect(),
            (0..600).map(|i| (20.0 + i as f32, 3.0)).collect(),
            (0..440).map(|i| (3.0, 20.0 + i as f32)).collect(),
            (0..440).map(|i| (636.0, 20.0 + i as f32)).collect(),
        ];
        for at in ways {
            let hidden = vec![false; at.len()];
            let l = Level { name: "x".into(), frog: (320.0, 240.0), lanes: vec![Lane { at, hidden }], back: vec![0; W * H], few: vec![], file: Default::default(), space: false };
            for pale in [0xe0e0e0, 0xa0a0a0, 0xffc0c0] {
                let mut pic = vec![0u32; W * H];
                for (x, y) in l.lanes[0].at.iter().skip(40).step_by(32) {
                    for (i, p) in pic.iter_mut().enumerate() {
                        let (u, v) = ((i % W) as f32 - x, (i / W) as f32 - y);
                        if u.hypot(v) < 15.0 {
                            *p = if (u + v) as i32 % 5 == 0 { 0x606060 } else { pale };
                        }
                    }
                }
                balls(&l, &pic);
            }
        }
    }
}
