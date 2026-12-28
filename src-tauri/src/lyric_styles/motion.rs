//! Four more looks: words on a turning ball, a page with a marker on it, drifting dots with
//! boxed words, and a keyboard that types what is sung.

use super::*;
use super::more::{stand, trimmed};
use windows::Win32::UI::Input::KeyboardAndMouse::{MapVirtualKeyW, MAPVK_VSC_TO_VK};

const WHITE: Rgb = (1.0, 1.0, 1.0);
const BLACK: Rgb = (0.0, 0.0, 0.0);
const HALF: f32 = std::f32::consts::FRAC_PI_2;

/// A place on a ball of radius 1, by its angles: across, down, and how much it faces you.
fn on_ball(side: f32, down: f32) -> Point3 {
    // (what is behind stays on the edge)
    let s = side.clamp(-HALF, HALF);
    (down.cos() * s.sin(), down.sin(), down.cos() * s.cos())
}

/// The key that writes a letter: "É" is on "E".
fn key_of(c: char) -> char {
    match c.to_uppercase().next().unwrap_or(c) {
        'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' | 'Æ' => 'A',
        'Ç' => 'C',
        'È' | 'É' | 'Ê' | 'Ë' => 'E',
        'Ì' | 'Í' | 'Î' | 'Ï' => 'I',
        'Ñ' => 'N',
        'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ø' | 'Œ' => 'O',
        'Ù' | 'Ú' | 'Û' | 'Ü' => 'U',
        'Ý' | 'Ÿ' => 'Y',
        c => c,
    }
}

/// The letters of this PC's keyboard, row by row, as they lie on it.
fn keys() -> &'static [Vec<char>; 3] {
    static KEYS: std::sync::OnceLock<[Vec<char>; 3]> = std::sync::OnceLock::new();
    KEYS.get_or_init(|| {
        let row = |from: u32, n: u32, plain: &str| -> Vec<char> {
            let v: Vec<char> = (from..from + n).filter_map(|s| char::from_u32(unsafe { MapVirtualKeyW(s, MAPVK_VSC_TO_VK) })).filter(|c| c.is_ascii_uppercase()).collect();
            if v.len() < 6 { plain.chars().collect() } else { v }
        };
        [row(0x10, 10, "QWERTYUIOP"), row(0x1E, 10, "ASDFGHJKL"), row(0x2C, 8, "ZXCVBNM")]
    })
}

/// How long a letter takes to be typed.
fn stroke_ms(n: usize) -> f32 {
    (420.0 / n.max(1) as f32).min(75.0)
}

impl Pen<'_> {
    // ——— 12: a ball ———

    /// The words go round a glossy ball: new ones turn in from the side as the last leave, and
    /// the whole line circles it like a ring.
    pub(super) fn ball(&mut self, words: &[Sung], now: usize) {
        let (w, h) = (self.w, self.h);
        let r = (h * 0.405).min(w * 0.235) * (1.0 + 0.022 * self.kick);
        let (x0, y0) = (self.cx, self.cy);
        let dark = mix(hsl(self.c.h[0] - 14.0, self.c.s * 0.8, 0.10), BLACK, 0.25);
        // (dark enough for white letters, whatever its colour)
        let body = (0..32).map(|k| hsl(self.c.h[0], (self.c.s + 0.1).min(1.0), 0.40 - 0.01 * k as f32)).find(|c| contrast(*c, WHITE) >= 6.0).unwrap_or(dark);
        let rim = hsl(self.c.h[2], (self.c.s + 0.2).min(1.0), 0.60);
        self.far(|p| {
            if let Some(b) = p.brush(dark, 1.0) {
                p.fill(p.a, &b);
            }
            p.blob(x0 + w * 0.20 * (p.flow * 0.11).sin(), y0 + h * 0.1, w * 0.52, h * 0.85, hsl(p.c.h[1], p.c.s, 0.40), 0.55);
            p.blob(x0, y0, r * (1.75 + 0.15 * p.kick), r * (1.75 + 0.15 * p.kick), rim, 0.45);
        });
        self.specks(10, self.c.pale(1));
        let line: Vec<&Sung> = words.iter().filter(|x| x.line == words[now].line).collect();
        let round = line.iter().map(|x| trimmed(x)).collect::<Vec<_>>().join(" ").chars().take(100).collect::<String>();
        self.ring(&round, r, false);
        // the ball: dark at its edge, lit from above, its far edge glowing
        let k = |c: Rgb| col(c, 1.0);
        if let Some(b) = self.gfx.radial((x0 - r * 0.28, y0 - r * 0.40), r * 1.45, r * 1.45, &[(0.0, k(mix(body, WHITE, 0.16))), (0.38, k(body)), (0.80, k(mix(body, dark, 0.72))), (1.0, k(mix(body, dark, 0.92)))]) {
            unsafe { self.dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: x0, Y: y0 }, radiusX: r, radiusY: r }, &b) };
        }
        // its shine
        self.blob(x0 - r * 0.34, y0 - r * 0.72, r * 0.42, r * 0.18, WHITE, 0.30);
        // lines round it show that it turns
        for i in 0..7usize {
            let a = (i as f32 / 7.0 * std::f32::consts::PI + self.flow * 0.22).rem_euclid(std::f32::consts::PI) - HALF;
            let pts: Vec<Point> = (0..=24).map(|j| on_ball(a, (j as f32 / 24.0 - 0.5) * std::f32::consts::PI)).map(|p| (x0 + p.0 * r, y0 + p.1 * r)).collect();
            self.stroke(&pts, WHITE, 0.09 * a.cos(), (h * 0.0016).max(0.8), false);
        }
        // the words that are sung, and those that leave
        let g = words[now].group;
        let from = words.iter().find(|x| x.group == g).map_or(0, |x| x.at);
        let into = ease((self.pos - from) as f32 / 480.0);
        if g > 0 && into < 1.0 {
            self.on_it(words, g - 1, r, -into * 2.6);
        }
        self.on_it(words, g, r, (1.0 - into) * 2.4 - 0.10 * since(self.pos, from, 4000.0));
        let arc = |a: f32, b: f32, k: f32| -> Vec<Point> { (0..=20).map(|i| a + (b - a) * i as f32 / 20.0).map(|t| (x0 + t.cos() * r * k, y0 + t.sin() * r * k)).collect() };
        self.stroke(&arc(0.15, 1.35, 0.985), mix(rim, WHITE, 0.35), 0.80, h * 0.006, false);
        self.stroke(&arc(3.5, 4.3, 0.985), WHITE, 0.45, h * 0.003, false);
        self.ring(&round, r, true);
        self.grain(0.05);
    }

    /// One group of words on the ball, a row for each, turned aside by `turn`.
    fn on_it(&mut self, words: &[Sung], group: usize, r: f32, turn: f32) {
        let of: Vec<&Sung> = words.iter().filter(|x| x.group == group).collect();
        let n = of.len();
        if n == 0 {
            return;
        }
        // (how much of the ball the rows take, from above to below)
        let texts: Vec<Word> = of.iter().map(|x| self.faces.word(self.gfx, Face::Heavy, &trimmed(x).to_uppercase())).collect();
        let sizes: Vec<f32> = texts.iter().map(|t| (2.05 / t.wide).min(1.05 / n as f32 + 0.22).min(1.05)).collect();
        let gap = 0.12;
        let tall: f32 = sizes.iter().zip(&texts).map(|(s, t)| s * t.cap).sum::<f32>() + gap * (n - 1) as f32;
        // (the ring passes below them)
        let fit = (1.22 / tall).min(1.0);
        let mut y = -0.17 - tall * fit / 2.0;
        for (i, t) in texts.iter().enumerate() {
            let s = sizes[i] * fit;
            let mid = y + s * t.cap / 2.0;
            y += s * t.cap + gap * fit;
            if of[i].at > self.pos {
                continue;
            }
            let late = 1.0 - ease((self.pos - of[i].at) as f32 / 420.0);
            let turn = turn + if i % 2 == 0 { late * 1.7 } else { -late * 1.7 };
            let my = -t.cap / 2.0;
            let grow = 1.0 + 0.05 * self.kick;
            // (a row higher up goes round a smaller circle)
            let (x0, y0) = (self.cx, self.cy);
            let map = |u: f32, v: f32| {
                let p = on_ball((u - t.wide / 2.0) * s * grow + turn, mid + (v - my) * s * grow);
                (x0 + p.0 * r, y0 + p.1 * r)
            };
            if (turn.abs() - t.wide * s / 2.0) > HALF {
                continue;
            }
            let Some(shape) = self.outline(t, map, |_| 1.0, true) else { continue };
            let sung = std::ptr::eq(of[i], of.iter().rev().find(|x| x.at <= self.pos).copied().unwrap_or(of[i]));
            let c = if sung { mix(self.c.pale(1), WHITE, 0.72) } else { mix(self.c.pale(1), WHITE, 0.30) };
            if let Some(b) = self.brush(mix(self.c.deep(0), BLACK, 0.4), 0.55) {
                self.put(&shape, &b, r * 0.010, r * 0.018);
            }
            if let Some(b) = self.brush(c, 1.0) {
                self.put(&shape, &b, 0.0, 0.0);
            }
        }
    }

    /// The whole line, round the ball: the half behind it, or the one in front.
    fn ring(&mut self, text: &str, r: f32, front: bool) {
        let word = self.faces.word(self.gfx, Face::Heavy, text);
        if word.letters.is_empty() {
            return;
        }
        let (rx, ry, size) = (r * 1.95, r * 0.74, r * 0.135);
        let around = std::f32::consts::TAU * rx / size;
        // (as often as it goes in, whole)
        let times = (around / (word.wide + 1.6)).floor().clamp(1.0, 6.0);
        let each = around / times;
        let tilt: f32 = -0.11;
        let (sn, cs) = tilt.sin_cos();
        let (x0, y0) = (self.cx, self.cy);
        let place = |t: f32, up: f32| {
            let z = 1.0 + 0.24 * t.sin();
            let (x, y) = (t.cos() * rx, t.sin() * ry - up * size * z);
            (x0 + x * cs - y * sn, y0 + x * sn + y * cs)
        };
        let half: Vec<Point> = (0..=40).map(|i| i as f32 / 40.0 * std::f32::consts::PI + if front { 0.0 } else { std::f32::consts::PI }).map(|t| place(t, -0.45)).collect();
        self.stroke(&half, self.c.pale(2), if front { 0.55 } else { 0.22 }, (self.h * 0.0018).max(0.9), false);
        let mut shown = Word { letters: Vec::new(), wide: word.wide, cap: word.cap };
        for n in 0..times as usize {
            for (x, l) in &word.letters {
                let at = n as f32 * each + x + l.wide / 2.0;
                let t = (-at / around * std::f32::consts::TAU + self.flow * 0.16).rem_euclid(std::f32::consts::TAU);
                if (t < std::f32::consts::PI) == front {
                    shown.letters.push((n as f32 * each + x, l.clone()));
                }
            }
        }
        // (against the clock, so it reads from left to right in front)
        let flow = self.flow * 0.16;
        let g = self.outline(&shown, |u, v| place(-u / around * std::f32::consts::TAU + flow, -v), |_| 1.0, false);
        if let (Some(g), Some(b)) = (g, self.brush(mix(self.c.pale(2), WHITE, 0.3), if front { 1.0 } else { 0.38 })) {
            self.put(&g, &b, 0.0, 0.0);
        }
    }

    // ——— 13: a page and a marker ———

    /// The lyrics as a printed page: a marker goes over the words as they are sung, and the one
    /// of now is boxed. The lines around are out of focus.
    pub(super) fn marker(&mut self, words: &[Sung], now: usize) {
        let (w, h) = (self.w, self.h);
        let paper = mix(hsl(self.c.h[0], self.c.s * 0.5, 0.93), WHITE, 0.35);
        let ink = (0.075, 0.07, 0.09);
        let c = self.c;
        let pen = |i: usize| (0..45).map(|k| hsl([c.h[1], c.h[2]][i % 2], 1.0, 0.55 + 0.01 * k as f32)).find(|p| contrast(*p, ink) >= 9.0).unwrap_or(c.pale(1));
        let hot = readable(hsl(self.c.h[0], 1.0, 0.46), &[WHITE], 4.6);
        self.far(|p| {
            if let Some(b) = p.brush(paper, 1.0) {
                p.fill(p.a, &b);
            }
            let t = p.flow * 0.16;
            p.blob(p.a.left + w * (0.12 + 0.08 * t.sin()), p.a.top + h * 0.95, w * 0.5, h * 0.8, p.c.pale(0), 0.60);
            p.blob(p.a.left + w * (0.92 + 0.06 * (t * 0.8).cos()), p.a.top + h * 0.10, w * 0.42, h * 0.75, p.c.pale(1), 0.50);
        });
        let cur = words[now].line;
        let of = |l: usize| -> Vec<&Sung> { words.iter().filter(|x| x.line == l).collect() };
        // the page moves up when a line begins
        let line = of(cur);
        let come = ease((self.pos + 120 - line[0].at) as f32 / 520.0);
        let texts: Vec<String> = line.iter().map(|x| x.text.clone()).collect();
        let wide: Vec<f32> = texts.iter().map(|x| self.wide(Face::Serif, x)).collect();
        let (size, at) = stand(&wide, w * 0.80, h * 0.44, 3, 1.22);
        let size = size.min(h * 0.20);
        let rows = at.iter().map(|s| s.row).max().unwrap_or(0) as f32 + 1.0;
        let half = rows * size * 1.22 / 2.0;
        // the lines before and after, smaller and softer the further they are
        let small = h * 0.056;
        for d in [-3i64, -2, -1, 1, 2, 3] {
            let l = cur as i64 + d;
            if l < 0 {
                continue;
            }
            let there = of(l as usize);
            if there.is_empty() {
                continue;
            }
            let text = there.iter().map(|x| x.text.as_str()).collect::<Vec<_>>().join(" ");
            let y = self.cy + d.signum() as f32 * (half + h * 0.035) + (d as f32 - 0.5 * d.signum() as f32) * small * 1.65 + (1.0 - come) * small * 1.65;
            // (the hour is in the corner up there)
            let room = if y < self.a.top + h * 0.15 { 0.58 } else { 0.84 };
            let z = small.min(w * room / self.wide(Face::Serif, &text));
            let (cx, far) = (self.cx, (d.abs() - 1) as f32);
            // (some of those sung were marked too)
            if d < 0 && l % 2 == 0 {
                let long = self.wide(Face::Serif, &text) * z;
                self.swipe(cx - long / 2.0, y, long, z * 0.95, 1.0, l as usize, pen(l as usize), 0.55);
            }
            self.soft(h * (0.0016 + 0.0022 * far), None, |p| p.flat(Face::Serif, &text, cx, y, z, 0.0, 0.0, ink, 0.62 - 0.14 * far, |_| 1.0));
        }
        let up = (1.0 - come) * (half + small);
        let place = |s: &super::more::Stand| (self.cx + s.x * size, self.cy + s.y * size + up);
        // the marker, a row at a time behind the words
        let spots: Vec<(Point, f32)> = at.iter().map(|s| (place(s), s.wide * size)).collect();
        for row in 0..=at.last().map_or(0, |s| s.row) {
            let mut on = (0..at.len()).filter(|k| at[*k].row == row).peekable();
            let Some(first) = on.peek().copied() else { continue };
            let left = spots[first].0 .0 - spots[first].1 / 2.0;
            // (as far as the last word that was sung)
            let end = on.filter(|k| line[*k].at < self.pos).fold(left, |from, k| from + (spots[k].0 .0 + spots[k].1 / 2.0 - from) * ease(since(self.pos, line[k].at, 300.0)));
            if end > left {
                self.swipe(left, spots[first].0 .1, end - left, size * 0.92, 1.0, cur * 7 + row, pen(cur), 1.0);
            }
        }
        for (k, _) in at.iter().enumerate() {
            let ((x, y), wd) = spots[k];
            let boxed = std::ptr::eq(line[k], &words[now]) && line[k].at <= self.pos;
            if !boxed {
                let a = if line[k].at <= self.pos { 1.0 } else { 0.40 };
                self.flat(Face::Serif, &texts[k], x, y, size, 0.0, 0.0, ink, a, |_| 1.0);
                continue;
            }
            // the word of now: boxed, a little larger, a little turned
            let e = spring(since(self.pos, line[k].at, 260.0)) * (1.0 + 0.03 * self.kick);
            let turn = (dice(now, 121) - 0.5) * 0.09;
            let (sn, cs) = turn.sin_cos();
            let (bw, bh) = ((wd / 2.0 + size * 0.13) * e, size * 0.60 * e);
            let corner = |sx: f32, sy: f32| (x + sx * bw * cs - sy * bh * sn, y + sx * bw * sn + sy * bh * cs);
            self.polygon(&[corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)], hot, 1.0);
            self.flat(Face::Serif, &texts[k], x, y, size * e, turn, 0.0, WHITE, 1.0, |_| 1.0);
        }
        self.grain(0.06);
    }

    /// A stroke of a marker from (x, y) to the right, `tall` high, gone `q` of its way.
    #[allow(clippy::too_many_arguments)]
    fn swipe(&self, x: f32, y: f32, long: f32, tall: f32, q: f32, seed: usize, c: Rgb, a: f32) {
        // (over a little at both ends, its edges not quite straight)
        let (x, long) = (x - tall * 0.12, long + tall * 0.24);
        let n = 8;
        let edge = |k: usize, i: usize| (dice(seed + i, 131 + k) - 0.5) * tall * 0.07;
        let mut pts: Vec<Point> = (0..=n).map(|i| (x + long * q * i as f32 / n as f32, y - tall / 2.0 + edge(0, i))).collect();
        pts.push((x + long * q + tall * 0.10, y));
        pts.extend((0..=n).rev().map(|i| (x + long * q * i as f32 / n as f32, y + tall / 2.0 + edge(1, i))));
        self.polygon(&pts, c, a);
    }

    // ——— 14: dots ———

    /// Waves of printed dots drift by, swelling with the beat; one word at a time in the middle,
    /// strong ones in a box, with the one before above and the next below.
    pub(super) fn dots(&mut self, words: &[Sung], now: usize) {
        let (w, h) = (self.w, self.h);
        let back = hsl(self.c.h[0], (self.c.s + 0.1).min(1.0), 0.27);
        let top = hsl(self.c.h[0] + 10.0, self.c.s, 0.66);
        if let Some(b) = self.gfx.gradient((self.a.left, self.a.top), (self.a.right, self.a.bottom), &[(0.0, col(mix(back, BLACK, 0.25), 1.0)), (0.6, col(back, 1.0)), (1.0, col(hsl(self.c.h[2], self.c.s, 0.32), 1.0))]) {
            self.fill(self.a, &b.into());
        }
        const ROWS: usize = 40;
        let cell = h / ROWS as f32;
        let t = self.flow * 0.34;
        // calm where the words stand
        let hush = |x: f32, y: f32, rx: f32, ry: f32| (-((x / rx).powi(4) + (y / ry).powi(4))).exp();
        let calm = |x: f32, y: f32| 1.0 - 0.92 * hush(x, y, w * 0.45, h * 0.20).max(hush(x, y, w * 0.23, h * 0.54));
        if let Some(b) = self.brush(top, 0.85) {
            for j in 0..=ROWS {
                for i in 0..=(w / cell) as usize {
                    // (every other row moved half a step)
                    let x = self.a.left + (i as f32 + if j % 2 == 0 { 0.25 } else { 0.75 }) * cell;
                    let y = self.a.top + (j as f32 + 0.5) * cell;
                    let (u, v) = (x / h * 3.4, y / h * 3.4);
                    let f = (u + (v * 1.3 + t).sin() * 0.9 + t * 0.6).sin() + (v * 1.5 - t * 0.8 + (u * 0.8 - t * 0.5).cos() * 1.1).sin();
                    let r = ((f * 0.5 + 0.02 + 0.16 * self.kick) * calm(x - self.cx, y - self.cy)).clamp(0.0, 0.62) * cell * 0.92;
                    if r > cell * 0.07 {
                        unsafe { self.dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: x, Y: y }, radiusX: r, radiusY: r }, &b) };
                    }
                }
            }
        }
        let shade = mix(back, BLACK, 0.55);
        self.blob(self.cx, self.cy, w * 0.46, h * 0.50, shade, 0.60);
        // the column: it moves up by one with every word
        let step = ease((self.pos - words[now].at) as f32 / 300.0);
        let same = |k: usize| words.get(k).filter(|x| x.line == words[now].line);
        // (closer together on a tall screen)
        let tall = h.min(w * 0.62);
        let near = tall * 0.105;
        let room = tall * 0.262;
        for d in [-2i64, -1, 1, 2] {
            let Some(x) = usize::try_from(now as i64 + d).ok().and_then(same) else { continue };
            let text = trimmed(x);
            let at = d as f32 + (1.0 - step);
            let z = near.min(w * 0.6 / self.wide(Face::Heavy, &text)) * (1.0 - 0.22 * (at.abs() - 1.0).max(0.0));
            let y = self.cy + at.signum() * (room + (at.abs() - 1.0) * tall * 0.125);
            let a = (1.0 - (at.abs() - 1.0).max(0.0) * 0.55) * if d == 2 { step } else { 1.0 };
            let c = if d < 0 { hsl(self.c.h[1], (self.c.s + 0.1).min(1.0), 0.80) } else { WHITE };
            let cx = self.cx;
            self.flat(Face::Heavy, &text, cx, y, z, 0.0, 0.0, c, a * if d < 0 { 0.95 } else { 0.70 }, |_| 1.0);
        }
        // the word
        let text = trimmed(&words[now]);
        let big = hero(&words.iter().filter(|x| x.group == words[now].group).cloned().collect::<Vec<_>>());
        let first = words.iter().position(|x| x.group == words[now].group).unwrap_or(now);
        let e = spring(since(self.pos, words[now].at, 300.0)) * (1.0 + 0.05 * self.kick);
        let wide = self.wide(Face::Heavy, &text);
        let z = (tall * 0.32).min(w * 0.80 / wide) * e;
        let (cx, cy) = (self.cx, self.cy);
        if first + big == now {
            let paint = (0..45).map(|k| hsl(self.c.h[2], 1.0, 0.52 + 0.01 * k as f32)).find(|c| light(*c) > 0.36).unwrap_or(self.c.pale(2));
            let ink = readable(self.c.deep(0), &[paint], 7.0);
            // (the box opens from the left)
            let q = ease((self.pos - words[now].at) as f32 / 220.0);
            let (bw, bh) = (wide * z + z * 0.34, z * 1.02);
            if let Some(b) = self.brush(paint, 1.0) {
                self.fill(rect(cx - bw / 2.0, cy - bh / 2.0, bw * q, bh), &b);
            }
            unsafe { self.dc.PushAxisAlignedClip(&rect(cx - bw / 2.0, cy - bh / 2.0, bw * q, bh), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
            self.flat(Face::Heavy, &text, cx, cy, z, 0.0, 0.0, ink, 1.0, |_| 1.0);
            unsafe { self.dc.PopAxisAlignedClip() };
        } else {
            self.flat(Face::Heavy, &text, cx + h * 0.006, cy + h * 0.010, z, 0.0, 0.0, shade, 0.8, |_| 1.0);
            self.flat(Face::Heavy, &text, cx, cy, z, 0.0, 0.0, WHITE, 1.0, |_| 1.0);
        }
        self.grain(0.05);
    }

    // ——— 15: a keyboard ———

    /// A keyboard in the dark types what is sung: its keys go down and light up, letter by
    /// letter, and the words stand above it.
    pub(super) fn keyboard(&mut self, words: &[Sung], now: usize) {
        let (w, h) = (self.w, self.h);
        let night = mix(hsl(self.c.h[0] - 10.0, self.c.s * 0.7, 0.07), BLACK, 0.3);
        let lamp = |i: usize, c: &Palette| hsl(c.h[i % 3], (c.s + 0.25).min(1.0), 0.62);
        let of: Vec<&Sung> = words.iter().filter(|x| x.group == words[now].group).collect();
        // what has been typed, and how long ago
        let mut hit: Vec<(char, f32, usize)> = Vec::new();
        for (k, x) in of.iter().enumerate() {
            let text = trimmed(x);
            let n = text.chars().count();
            hit.extend(text.chars().enumerate().map(|(i, c)| (key_of(c), (self.pos - x.at) as f32 - i as f32 * stroke_ms(n), k)));
        }
        let glow = |c: char| hit.iter().filter(|x| x.0 == c && x.1 >= 0.0).map(|x| ((-x.1 / 520.0).exp(), (-x.1 / 90.0).exp(), x.2)).max_by(|a, b| a.0.total_cmp(&b.0));
        let sky = self.a.top + h * 0.56;
        let (level, kick) = (self.level, self.kick);
        self.far(|p| {
            if let Some(b) = p.brush(night, 1.0) {
                p.fill(p.a, &b);
            }
            p.blob(p.cx, sky, w * 0.62, h * 0.50, lamp(0, &p.c), 0.34 + 0.18 * level + 0.12 * kick);
            p.blob(p.a.left + w * 0.10, p.a.top + h * 0.95, w * 0.40, h * 0.50, lamp(1, &p.c), 0.30);
            p.blob(p.a.right - w * 0.10, p.a.top + h * 0.95, w * 0.40, h * 0.50, lamp(2, &p.c), 0.30);
        });
        // the board, seen from where you would sit
        let board = Quad::new([(self.cx - w * 0.335, sky), (self.cx + w * 0.335, sky), (self.cx + w * 0.60, self.a.bottom + h * 0.02), (self.cx - w * 0.60, self.a.bottom + h * 0.02)]);
        let four = |q: [f32; 4], down: f32| -> [Point; 4] { [board.at(q[0], q[1]), board.at(q[2], q[1]), board.at(q[2], q[3]), board.at(q[0], q[3])].map(|p| (p.0, p.1 + down)) };
        self.polygon(&four([-0.02, -0.05, 1.02, 1.10], 0.0), mix(night, BLACK, 0.55), 1.0);
        const ACROSS: f32 = 11.6;
        const DOWN: f32 = 4.15;
        for (row, letters) in keys().iter().enumerate() {
            let start = [0.55, 0.85, 1.35][row];
            // (keys without a letter fill the row)
            let cells = (0..12usize).map(|i| (start + i as f32 - 1.0, i.checked_sub(1).and_then(|i| letters.get(i)).copied()));
            for (x, c) in cells {
                self.key(&board, [x.max(0.05) / ACROSS, row as f32 / DOWN, (x + 0.90).min(ACROSS - 0.05) / ACROSS, (row as f32 + 0.88) / DOWN], c, c.and_then(glow), lamp, night);
            }
        }
        // the long one goes down between two words
        let gap = of.iter().skip(1).filter(|x| x.at <= self.pos).map(|x| (self.pos - x.at) as f32).fold(f32::MAX, f32::min);
        let bar = (gap < 3000.0).then(|| ((-gap / 420.0).exp(), (-gap / 90.0).exp(), 0));
        for (x0, x1, on) in [(0.05, 1.75, None), (1.85, 2.95, None), (3.05, 8.35, bar), (8.45, 9.55, None), (9.65, 11.55, None)] {
            self.key(&board, [x0 / ACROSS, 3.0 / DOWN, x1 / ACROSS, 3.88 / DOWN], None, on, lamp, night);
        }
        // the words, standing over it, as far as they are typed
        let texts: Vec<String> = of.iter().map(|x| trimmed(x)).collect();
        let wide: Vec<f32> = texts.iter().map(|x| self.wide(Face::Heavy, x)).collect();
        let (size, at) = stand(&wide, w * 0.84, h * 0.36, 2, 1.0);
        let size = size.min(h * 0.27);
        let cy = self.a.top + h * 0.315;
        let mut caret: Option<Point> = None;
        let Some((list, dc)) = self.gfx.record() else { return };
        {
            let mut p = Pen { gfx: &mut *self.gfx, dc: &dc, faces: &mut *self.faces, base: Matrix3x2::identity(), ..*self };
            for (k, s) in at.iter().enumerate() {
                let ms = (p.pos - of[k].at) as f32;
                if ms < 0.0 {
                    continue;
                }
                let step = stroke_ms(texts[k].chars().count());
                let (x, y) = (p.cx + s.x * size, cy + s.y * size);
                let word = p.faces.word(p.gfx, Face::Heavy, &texts[k]);
                let shown = |i: usize| if ms >= i as f32 * step { ease((ms - i as f32 * step) / 110.0).max(0.4) } else { 0.0 };
                let typed = ((ms / step) as usize + 1).min(word.letters.len());
                if let Some((lx, l)) = typed.checked_sub(1).and_then(|i| word.letters.get(i)) {
                    caret = Some((x + (lx + l.wide - word.wide / 2.0) * size + size * 0.07, y));
                }
                if let Some(g) = p.shaped(Face::Heavy, &texts[k], x, y, size, shown) {
                    let c = if k + 1 == at.len() || of[k + 1].at > p.pos { mix(lamp(k, &p.c), WHITE, 0.80) } else { mix(lamp(k, &p.c), WHITE, 0.35) };
                    if let Some(b) = p.brush(c, 1.0) {
                        p.put(&g, &b, 0.0, 0.0);
                    }
                }
            }
        }
        if Gfx::recorded(&list, &dc) {
            unsafe {
                let faded = Gfx::push_opacity(self.dc, self.a, 0.55);
                self.gfx.draw_blurred(self.dc, &list, h * (0.022 + 0.010 * self.kick), None);
                if faded {
                    Gfx::pop_clip(self.dc);
                }
                self.dc.DrawImage(&list, None, None, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_COMPOSITE_MODE_SOURCE_OVER);
            }
        }
        if let (Some((x, y)), true) = (caret, (self.t * 2.2).fract() < 0.6) {
            if let Some(b) = self.brush(lamp(1, &self.c), 1.0) {
                self.fill(rect(x, y - size * 0.40, (size * 0.055).max(2.0), size * 0.80), &b);
            }
        }
        self.grain(0.05);
    }

    /// One key of the board: how lit it is, how far down.
    #[allow(clippy::too_many_arguments)]
    fn key(&mut self, board: &Quad, q: [f32; 4], c: Option<char>, on: Option<(f32, f32, usize)>, lamp: impl Fn(usize, &Palette) -> Rgb, night: Rgb) {
        let h = self.h;
        let (lit, down, which) = on.unwrap_or((0.0, 0.0, 0));
        // (keys nearer to you are taller)
        let tall = h * (0.012 + 0.016 * q[3]);
        let sink = tall * 0.8 * down;
        // a light runs over the dark ones with the beat
        let wave = (0.5 + 0.5 * ((q[0] * 7.0 - q[1] * 2.0) - self.flow * 1.3).sin()).powi(3);
        let glow = lamp(which, &self.c);
        let side = lamp(if q[0] < 0.33 { 1 } else if q[0] < 0.66 { 0 } else { 2 }, &self.c);
        let face = mix(mix(night, side, 0.10 + 0.14 * wave * (0.4 + self.level)), glow, lit * 0.92);
        // rounded corners: each cut twice
        let (cx, cy) = ((q[2] - q[0]).min(0.09) * 0.14, (q[3] - q[1]) * 0.14);
        let shape = |up: f32| -> Vec<Point> {
            let k = 0.29;
            [
                (q[0] + cx, q[1]), (q[2] - cx, q[1]), (q[2] - cx * k, q[1] + cy * k), (q[2], q[1] + cy),
                (q[2], q[3] - cy), (q[2] - cx * k, q[3] - cy * k), (q[2] - cx, q[3]), (q[0] + cx, q[3]),
                (q[0] + cx * k, q[3] - cy * k), (q[0], q[3] - cy), (q[0], q[1] + cy), (q[0] + cx * k, q[1] + cy * k),
            ]
            .iter()
            .map(|p| board.at(p.0, p.1))
            .map(|p| (p.0, p.1 - up))
            .collect()
        };
        // its light on the board around it, its body, its face
        if lit > 0.05 {
            let m = board.at((q[0] + q[2]) / 2.0, (q[1] + q[3]) / 2.0);
            let r = h * 0.17;
            let k = |a: f32| D2D1_COLOR_F { r: glow.0, g: glow.1, b: glow.2, a };
            if let Some(b) = self.gfx.radial(m, r * 1.3, r, &[(0.0, k(0.75 * lit)), (0.5, k(0.28 * lit)), (1.0, k(0.0))]) {
                self.fill(rect(m.0 - r * 1.3, m.1 - r, r * 2.6, r * 2.0), &b.into());
            }
        }
        self.polygon(&shape(0.0), mix(mix(face, BLACK, 0.62), side, 0.12), 1.0);
        self.polygon(&shape(tall - sink), face, 1.0);
        self.stroke(&shape(tall - sink), mix(face, WHITE, 0.30), 0.5, (h * 0.0014).max(0.7), true);
        let Some(c) = c else { return };
        let word = self.faces.word(self.gfx, Face::Heavy, &c.to_string());
        let (mu, mv) = ((q[0] + q[2]) / 2.0, (q[1] + q[3]) / 2.0);
        // (as wide as it is tall, though the board is not)
        let (su, sv) = ((q[2] - q[0]) * 0.46, (q[3] - q[1]) * 0.52);
        let up = tall - sink;
        let g = self.outline(&word, |u, v| {
            let p = board.at(mu + (u - word.wide / 2.0) * su, mv + (v + word.cap / 2.0) * sv);
            (p.0, p.1 - up)
        }, |_| 1.0, false);
        let ink = mix(mix(side, WHITE, 0.35), readable(self.c.deep(0), &[mix(night, glow, 0.92)], 4.5), if lit > 0.35 { 1.0 } else { 0.0 });
        if let (Some(g), Some(b)) = (g, self.brush(ink, if lit > 0.35 { 1.0 } else { 0.62 })) {
            self.put(&g, &b, 0.0, 0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ball_is_round() {
        for (a, b) in [(0.0, 0.0), (0.7, -0.4), (1.2, 0.9)] {
            let p = on_ball(a, b);
            assert!((p.0 * p.0 + p.1 * p.1 + p.2 * p.2 - 1.0).abs() < 1e-5);
        }
        assert!((on_ball(3.0, 0.0).0 - 1.0).abs() < 1e-5);
    }

    #[test]
    fn every_letter_has_its_key() {
        let all: Vec<char> = keys().iter().flatten().copied().collect();
        assert!(all.len() >= 24, "{all:?}");
        assert!(all.contains(&key_of('é')) && all.contains(&key_of('ç')) && all.contains(&key_of('t')));
    }
}
