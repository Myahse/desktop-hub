//! What he draws and writes: lines, one after the other, as a hand makes them. Here is where the pen goes;
//! his hand goes after it (live_feel.rs), and the line is where his hand really was: never twice the same.
//! Everything is in his own units: x to the right, y up from the ground he stands on.
//! (Measured on a video of somebody writing on a board: about two thirds of a second for a letter, slower
//! round the corners, the hand lifted between the strokes; now and then back to a letter that isn't right.)

use crate::draw::Canvas;

type P = [f32; 2];

/// Handwriting: column and row of each point (row 2 is the line, 5 a small letter, 8 a tall one), twice the
/// same for a corner; "/" lifts the pen.
const LETTERS: &[(char, &str)] = &[
    ('a', "35 15 04 03 12 22 33 35 33 42"), ('b', "08 03 03 04 15 25 34 33 22 12 03"), ('c', "34 25 15 04 03 12 22 33"),
    ('d', "35 15 04 03 12 22 33 38 38 33 42"), ('e', "04 34 25 15 04 03 12 22 33"), ('f', "38 28 17 12 / 05 25"),
    ('g', "35 15 04 03 12 22 33 35 35 31 20 10 01"), ('h', "08 02 / 04 15 25 34 32"), ('i', "05 02 / 07 07"), ('j', "15 11 00 / 17 17"),
    ('k', "08 02 / 35 03 03 32"), ('l', "08 03 12"), ('m', "05 02 / 04 15 24 22 / 24 35 44 42"), ('n', "05 02 / 04 15 25 34 32"),
    ('o', "25 15 04 03 12 22 33 34 25"), ('p', "05 00 / 04 15 25 34 33 22 12 03"), ('q', "35 15 04 03 12 22 33 35 35 30"), ('r', "05 02 / 04 15 25"),
    ('s', "35 15 04 24 33 22 02"), ('t', "17 13 22 32 / 05 25"), ('u', "05 03 12 22 33 35 35 32"), ('v', "05 12 12 25"), ('w', "05 12 12 25 25 32 32 45"),
    ('x', "05 32 / 35 02"), ('y', "05 03 12 22 33 35 35 31 20 00"), ('z', "05 35 35 02 02 32"),
    ('A', "02 28 28 42 / 14 34"), ('B', "08 02 / 08 18 27 26 15 05 / 15 25 34 33 22 02"), ('C', "37 28 18 06 04 12 22 33"), ('D', "08 02 / 08 18 36 34 12 02"),
    ('E', "38 08 08 02 02 32 / 05 25"), ('F', "38 08 08 02 / 05 25"), ('G', "37 28 18 06 04 12 22 33 35 35 25"), ('H', "08 02 / 38 32 / 05 35"), ('I', "08 02"),
    ('J', "38 33 22 12 03"), ('K', "08 02 / 38 05 05 32"), ('L', "08 02 02 32"), ('M', "02 08 08 25 25 48 48 42"), ('N', "02 08 08 32 32 38"),
    ('O', "28 18 06 04 12 22 34 36 28"), ('P', "08 02 / 08 18 37 36 25 05"), ('R', "08 02 / 08 18 37 36 25 05 05 32"), ('S', "37 28 18 07 16 24 33 22 12 03"),
    ('T', "08 48 / 28 22"), ('U', "08 04 12 22 34 38"), ('V', "08 22 22 48"), ('W', "08 12 12 26 26 32 32 48"), ('Y', "08 25 25 48 / 25 22"), ('Z', "08 38 38 02 02 32"),
    ('0', "18 06 04 12 22 34 36 28 18"), ('1', "06 18 18 12"), ('2', "07 18 28 37 26 02 02 32"), ('3', "07 18 28 37 25 25 34 33 22 12 03"),
    ('4', "28 04 04 34 / 26 22"), ('5', "38 08 08 05 25 34 33 22 02"), ('6', "28 16 04 03 12 22 33 34 25 15 04"), ('7', "08 38 38 12"),
    ('8', "25 16 17 28 37 36 25 14 13 22 33 34 25"), ('9', "36 25 15 06 07 18 28 37 36 36 12"),
    ('!', "08 04 / 02 02"), ('?', "07 18 28 37 26 14 / 12 12"), ('.', "02 02"), (',', "12 01"), ('\'', "08 07"), (':', "05 05 / 02 02"), ('-', "04 24"), ('+', "04 24 / 15 13"), ('=', "05 25 / 03 23"),
];

/// Small things he can draw: the same way, on a field of twenty by twenty ("x,y").
const THINGS: &[(&str, &str)] = &[
    ("heart", "10,3 4,9 2,13 4,17 8,17 10,13 10,13 12,17 16,17 18,13 16,9 10,3"),
    ("star", "4,2 4,2 10,19 10,19 16,2 16,2 1,13 1,13 19,13 19,13 4,2"),
    ("flower", "10,10 7,12 8,16 12,16 13,12 10,10 / 10,10 13,12 17,11 17,7 13,7 10,10 / 10,10 12,6 9,3 6,5 7,9 10,10 / 10,10 7,8 3,8 3,12 7,12 10,10 / 9,3 9,0 10,-4"),
    ("sun", "10,15 6,13 5,10 7,6 11,5 15,8 15,12 13,15 10,15 / 10,17 10,20 / 16,15 18,17 / 17,10 20,10 / 15,5 17,3 / 10,3 10,0 / 5,5 3,3 / 3,10 0,10 / 4,15 2,17"),
    ("house", "3,2 3,2 3,11 3,11 17,11 17,11 17,2 17,2 3,2 / 1,10 10,19 10,19 19,10 / 8,2 8,7 8,7 12,7 12,7 12,2"),
    ("cat", "4,12 4,12 3,18 3,18 7,15 10,15 13,15 17,18 17,18 16,12 17,8 14,4 10,3 6,4 3,8 4,12 / 7,10 7,9 / 13,10 13,9 / 9,8 10,7 11,8 / 8,6 9,5 10,6 11,5 12,6 / 0,9 4,8 / 0,5 4,6 / 16,8 20,9 / 16,6 20,5"),
    ("rocket", "6,5 5,10 7,15 10,19 10,19 13,15 15,10 14,5 14,5 6,5 / 10,13 8,11 10,9 12,11 10,13 / 6,7 2,3 2,3 7,4 / 14,7 18,3 18,3 13,4 / 8,4 9,0 9,0 10,3 10,3 12,0 12,0 12,4"),
    ("fish", "2,10 6,15 11,15 16,10 16,10 20,14 20,14 20,6 20,6 16,10 11,5 6,5 2,10 / 6,11 6,12"),
];

pub const DRAWS: [&str; 8] = ["heart", "star", "flower", "sun", "house", "cat", "rocket", "fish"];

/// A line through these points as a hand would take it: round, but sharp where a point comes twice.
fn round(p: &[P]) -> Vec<P> {
    if p.len() < 3 || p[0] == p[1] && p.len() == 2 {
        return p.to_vec();
    }
    let mut out = vec![p[0]];
    for i in 0..p.len() - 1 {
        let (b, c) = (p[i], p[i + 1]);
        if b == c {
            continue;
        }
        let a = if i > 0 { p[i - 1] } else { b };
        let d = p.get(i + 2).copied().unwrap_or(c);
        for k in 1..=8 {
            let t = k as f32 / 8.0;
            let f = |j: usize| 0.5 * (2.0 * b[j] + (c[j] - a[j]) * t + (2.0 * a[j] - 5.0 * b[j] + 4.0 * c[j] - d[j]) * t * t + (3.0 * b[j] - a[j] - 3.0 * c[j] + d[j]) * t * t * t);
            out.push([f(0), f(1)]);
        }
    }
    out
}

/// A thing, this wide, its lower left corner there.
pub fn thing(name: &str, at: P, size: f32) -> Vec<Vec<P>> {
    let Some(t) = THINGS.iter().find(|t| t.0 == name) else { return vec![] };
    t.1.split('/').map(|s| round(&s.split_whitespace().filter_map(|p| p.split_once(',').and_then(|(x, y)| Some([at[0] + x.parse::<f32>().ok()? * size / 20.0, at[1] + y.parse::<f32>().ok()? * size / 20.0]))).collect::<Vec<_>>())).collect()
}

fn letter(c: char) -> Option<(&'static str, Option<char>)> {
    let (c, mark) = match c {
        'é' => ('e', Some('/')), 'è' => ('e', Some('\\')), 'ê' => ('e', Some('^')), 'ë' => ('e', Some('"')),
        'à' => ('a', Some('\\')), 'â' => ('a', Some('^')), 'ù' => ('u', Some('\\')), 'û' => ('u', Some('^')),
        'î' => ('i', Some('^')), 'ï' => ('i', Some('"')), 'ô' => ('o', Some('^')), 'ç' => ('c', Some(',')),
        '\u{2019}' => ('\'', None), 'Q' => ('O', Some('_')), 'X' => ('x', None),
        'É' | 'È' | 'Ê' => ('E', None), 'À' | 'Â' => ('A', None), 'Ç' => ('C', Some(',')),
        c => (c, None),
    };
    LETTERS.iter().find(|l| l.0 == c).map(|l| (l.1, mark))
}

/// Can he write all of it?
pub fn writes(text: &str) -> bool {
    text.chars().all(|c| c == ' ' || letter(c).is_some())
}

/// How wide this line is, for letters that tall.
pub fn wide(text: &str, tall: f32) -> f32 {
    line(text, [0.0; 2], tall).iter().flatten().map(|p| p[0]).fold(0.0, f32::max)
}

/// One line of writing, starting there; `tall`: a tall letter.
pub fn line(text: &str, at: P, tall: f32) -> Vec<Vec<P>> {
    let u = tall / 6.0;
    let (mut out, mut x) = (vec![], at[0]);
    for c in text.chars() {
        let Some((l, mark)) = letter(c).filter(|_| c != ' ') else {
            x += 2.6 * u;
            continue;
        };
        let to = |p: P| [x + p[0] * u * 0.92, at[1] + (p[1] - 2.0) * u];
        let mut most = 0.0f32;
        for s in l.split('/') {
            let p: Vec<P> = s.split_whitespace().map(|p| { let b = p.as_bytes(); [f32::from(b[0] - b'0'), f32::from(b[1] - b'0')] }).collect();
            most = p.iter().map(|p| p[0]).fold(most, f32::max);
            out.push(round(&p.into_iter().map(to).collect::<Vec<_>>()));
        }
        let m: &[[f32; 4]] = match mark {
            Some('/') => &[[1.2, 6.2, 2.4, 7.4]], Some('\\') => &[[1.0, 7.4, 2.2, 6.2]], Some('^') => &[[0.8, 6.2, 1.7, 7.4], [1.7, 7.4, 2.6, 6.2]],
            Some('"') => &[[1.0, 6.8, 1.0, 6.8], [2.4, 6.8, 2.4, 6.8]], Some(',') => &[[1.7, 1.8, 1.3, 0.8]], Some('_') => &[[2.2, 3.6, 3.6, 1.6]], _ => &[],
        };
        out.extend(m.iter().map(|m| vec![to([m[0], m[1]]), to([m[2], m[3]])]));
        x += (most * 0.92 + 1.25) * u;
    }
    out
}

/// The pen on its way over a drawing.
#[derive(Clone, Default)]
pub struct Sketch {
    plan: Vec<Vec<P>>,
    stroke: usize,
    /// how far along it
    far: f32,
    down: bool,
    /// lifted since, or waiting at the start of the next
    wait: f32,
    /// his hand is always a bit beside it: he makes up for that
    fix: P,
    /// what is on the glass
    pub ink: Vec<Vec<P>>,
}

fn along(p: &[P], far: f32) -> (P, f32, bool) {
    let mut left = far;
    for w in p.windows(2) {
        let d = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        if d > left {
            let q = left / d.max(1e-6);
            return ([w[0][0] + (w[1][0] - w[0][0]) * q, w[0][1] + (w[1][1] - w[0][1]) * q], d, false);
        }
        left -= d;
    }
    (*p.last().unwrap_or(&[0.0; 2]), 0.0, true)
}

impl Sketch {
    pub fn new(plan: Vec<Vec<P>>) -> Sketch {
        Sketch { plan: plan.into_iter().filter(|s| !s.is_empty()).collect(), ..Default::default() }
    }

    pub fn done(&self) -> bool {
        self.stroke >= self.plan.len()
    }

    /// Where the pen wants to be now.
    pub fn wants(&self) -> Option<P> {
        self.plan.get(self.stroke).map(|s| along(s, self.far).0).map(|p| [p[0] + self.fix[0], p[1] + self.fix[1]])
    }

    /// Every picture: `tip` is where his hand has the pen. `pace`: units a second.
    pub fn go(&mut self, tip: P, pace: f32, dt: f32) {
        let Some(s) = self.plan.get(self.stroke) else { return };
        let (to, _, _) = along(s, self.far);
        let off = (to[0] - tip[0]).hypot(to[1] - tip[1]);
        self.wait += dt;
        for k in 0..2 {
            self.fix[k] = (self.fix[k] + (to[k] - tip[k]) * 5.0 * dt).clamp(-0.7, 0.7);
        }
        if !self.down {
            if off < 0.035 && self.wait > 0.07 || self.wait > 3.0 {
                (self.down, self.wait) = (true, 0.0);
                self.ink.push(vec![tip]);
            }
            return;
        }
        // (slower round a corner; and the pen never runs away from the hand)
        let (a, b) = (along(s, (self.far - 0.05).max(0.0)).0, along(s, self.far + 0.05).0);
        let bend = ((to[0] * 2.0 - a[0] - b[0]).hypot(to[1] * 2.0 - a[1] - b[1]) / 0.1).min(1.0);
        self.far += pace * dt * (1.0 - 0.65 * bend) * (1.0 - off / 0.12).clamp(if self.wait > 1.2 { 0.4 } else { 0.0 }, 1.0);
        // (where his arm can't go he doesn't stay for ever)
        if off < 0.10 {
            self.wait = 0.0;
        }
        if let Some(l) = self.ink.last_mut() {
            if l.last().is_none_or(|p| (p[0] - tip[0]).hypot(p[1] - tip[1]) > 0.008) {
                l.push(tip);
            }
        }
        if along(s, self.far).2 && (off < 0.03 || self.wait > 2.0) {
            (self.stroke, self.far, self.down, self.wait) = (self.stroke + 1, 0.0, false, 0.0);
        }
    }

    pub fn presses(&self) -> bool {
        self.down
    }
}

/// A line on a picture: round ends, soft edges.
pub fn ink(c: &mut Canvas, p: &[(f32, f32)], r: f32, rgb: [f32; 3], alpha: f32) {
    let Some(first) = p.first() else { return };
    let e = r + 1.5;
    let x0 = (p.iter().map(|p| p.0).fold(f32::MAX, f32::min) - e).max(0.0) as usize;
    let x1 = (p.iter().map(|p| p.0).fold(f32::MIN, f32::max) + e).clamp(0.0, c.w as f32) as usize;
    let y0 = (p.iter().map(|p| p.1).fold(f32::MAX, f32::min) - e).max(0.0) as usize;
    let y1 = (p.iter().map(|p| p.1).fold(f32::MIN, f32::max) + e).clamp(0.0, c.h as f32) as usize;
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let w = x1 - x0;
    let mut near = vec![f32::MAX; w * (y1 - y0)];
    let mut piece = |a: (f32, f32), b: (f32, f32)| {
        let d = (b.0 - a.0, b.1 - a.1);
        let l = (d.0 * d.0 + d.1 * d.1).max(1e-6);
        for y in ((a.1.min(b.1) - e).max(y0 as f32) as usize)..((a.1.max(b.1) + e).clamp(0.0, y1 as f32) as usize) {
            for x in ((a.0.min(b.0) - e).max(x0 as f32) as usize)..((a.0.max(b.0) + e).clamp(0.0, x1 as f32) as usize) {
                let q = (x as f32 + 0.5 - a.0, y as f32 + 0.5 - a.1);
                let t = ((q.0 * d.0 + q.1 * d.1) / l).clamp(0.0, 1.0);
                let n = &mut near[(y - y0) * w + x - x0];
                *n = n.min((q.0 - d.0 * t).hypot(q.1 - d.1 * t));
            }
        }
    };
    if p.len() == 1 {
        piece(*first, *first);
    }
    p.windows(2).for_each(|s| piece(s[0], s[1]));
    for (i, d) in near.iter().enumerate() {
        let a = (r + 0.5 - d).clamp(0.0, 1.0) * alpha;
        if a > 0.0 {
            let k = |v: f32| (v * a) as u32;
            let q = &mut c.px[(y0 + i / w) * c.w + x0 + i % w];
            *q = crate::draw::over(k(255.0) << 24 | k(rgb[0]) << 16 | k(rgb[1]) << 8 | k(rgb[2]), *q);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_letter_and_thing_can_be_drawn() {
        for (c, l) in LETTERS {
            assert!(l.split('/').all(|s| s.split_whitespace().all(|p| p.len() == 2 && p.bytes().all(|b| b.is_ascii_digit())) && !s.trim().is_empty()), "{c}");
        }
        for d in DRAWS {
            let t = thing(d, [0.0; 2], 1.0);
            assert!(!t.is_empty() && t.iter().flatten().all(|p| (-0.1..1.1).contains(&p[0]) && (-0.25..1.1).contains(&p[1])), "{d}");
        }
        assert!(writes("Hi! I'm Momo, 2027") && writes("Ça va ? Très bien, l'été") && !writes("日本"));
        assert!(wide("momo", 0.5) > wide("mo", 0.5) * 1.7);
    }

    /// A hand that comes late still draws all of it, close to where it should be.
    #[test]
    fn the_line_follows_the_hand() {
        for d in DRAWS {
            let mut s = Sketch::new(thing(d, [0.5, 1.0], 1.2));
            let (mut tip, mut n) = ([0.3f32, 1.0f32], 0);
            while let Some(w) = s.wants() {
                for k in 0..2 {
                    tip[k] += (w[k] - tip[k]) * 0.35;
                }
                s.go(tip, 2.0, 1.0 / 60.0);
                n += 1;
                assert!(n < 60 * 40, "{d} never ends");
            }
            assert_eq!(s.ink.len(), s.plan.len());
            for (i, l) in s.ink.iter().enumerate() {
                for p in l {
                    let off = s.plan[i].windows(2).map(|w| { let d = [w[1][0] - w[0][0], w[1][1] - w[0][1]]; let t = (((p[0] - w[0][0]) * d[0] + (p[1] - w[0][1]) * d[1]) / (d[0] * d[0] + d[1] * d[1]).max(1e-6)).clamp(0.0, 1.0); (p[0] - w[0][0] - d[0] * t).hypot(p[1] - w[0][1] - d[1] * t) }).fold(f32::MAX, f32::min);
                    assert!(off < 0.08, "{d}: {off}");
                }
            }
        }
    }
}
