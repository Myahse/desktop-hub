//! Six more looks: a neon sign, a turning record, waves, a comic, a film, and a board of lights.
//! They stand on the same few strokes as the first five.

use super::*;
use windows::Win32::Graphics::Direct2D::{D2D1_ROUNDED_RECT, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR};

const WHITE: Rgb = (1.0, 1.0, 1.0);
const BLACK: Rgb = (0.0, 0.0, 0.0);
const SPACE: f32 = 0.3;

/// Where a word of a line stands: its middle, its row (0 the first), how wide it is. In ems,
/// around the middle of them all.
#[derive(Clone, Copy, Debug)]
pub(super) struct Stand {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) row: usize,
    pub(super) wide: f32,
}

/// Lays words out in one to `most` rows, so they are as large as they can be in `w` by `h`.
/// Rows are `apart` ems from each other. Their size, and where each stands.
pub(super) fn stand(wide: &[f32], w: f32, h: f32, most: usize, apart: f32) -> (f32, Vec<Stand>) {
    let total: f32 = wide.iter().sum::<f32>() + SPACE * wide.len().saturating_sub(1) as f32;
    let mut best: (f32, Vec<Stand>) = (0.0, Vec::new());
    for n in 1..=most.min(wide.len()).max(1) {
        // a new row where the last one has had its share
        let (mut rows, mut x) = (vec![Vec::new()], 0.0);
        for (i, v) in wide.iter().enumerate() {
            let done = rows.len() as f32 * total / n as f32;
            if x + v / 2.0 > done && rows.len() < n {
                rows.push(Vec::new());
            }
            rows.last_mut().unwrap().push(i);
            x += v + SPACE;
        }
        let long = |r: &Vec<usize>| r.iter().map(|i| wide[*i]).sum::<f32>() + SPACE * r.len().saturating_sub(1) as f32;
        let widest = rows.iter().map(long).fold(0.1, f32::max);
        let size = (w / widest).min(h / ((rows.len() - 1) as f32 * apart + 0.8));
        if size > best.0 * 1.12 {
            let mut all = Vec::new();
            for (k, r) in rows.iter().enumerate() {
                let mut at = -long(r) / 2.0;
                for i in r {
                    all.push(Stand { x: at + wide[*i] / 2.0, y: (k as f32 - (rows.len() - 1) as f32 / 2.0) * apart, row: k, wide: wide[*i] });
                    at += wide[*i] + SPACE;
                }
            }
            best = (size, all);
        }
    }
    best
}

pub(super) fn trimmed(w: &Sung) -> String {
    w.text.trim_matches(|c| matches!(c, '"' | '(' | ')' | ',' | '.' | ';')).to_string()
}

impl Pen<'_> {
    /// The words of the line that is sung, all of them.
    fn line_of<'s>(&self, words: &'s [Sung], now: usize) -> Vec<&'s Sung> {
        words.iter().filter(|w| w.line == words[now].line).collect()
    }

    fn dot(&self, x: f32, y: f32, r: f32, c: Rgb, a: f32) {
        if let Some(b) = self.brush(c, a) {
            unsafe { self.dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: x, Y: y }, radiusX: r, radiusY: r }, &b) };
        }
    }

    fn circle(&self, x: f32, y: f32, r: f32, c: Rgb, a: f32, width: f32) {
        if let Some(b) = self.brush(c, a) {
            unsafe { self.dc.DrawEllipse(&D2D1_ELLIPSE { point: Vector2 { X: x, Y: y }, radiusX: r, radiusY: r }, &b, width, None) };
        }
    }

    /// Only the edge of a shape.
    fn edge(&self, g: &ID2D1PathGeometry1, c: Rgb, a: f32, width: f32) {
        if let Some(b) = self.brush(c, a) {
            unsafe { self.dc.DrawGeometry(g, &b, width, self.gfx.round_stroke()) };
        }
    }

    /// A word standing at (x, y), as a shape.
    pub(super) fn shaped(&mut self, face: Face, text: &str, x: f32, y: f32, size: f32, show: impl Fn(usize) -> f32) -> Option<ID2D1PathGeometry1> {
        let w = self.faces.word(self.gfx, face, text);
        let my = -w.cap / 2.0;
        self.outline(&w, |u, v| (x + (u - w.wide / 2.0) * size, y + (v - my) * size), show, false)
    }

    // ——— 6: a neon sign ———

    /// Tubes on a brick wall at night: they are there from the start, and light up when their
    /// word is sung. The wet street below shows them again.
    pub(super) fn neon(&mut self, words: &[Sung], now: usize) {
        let night = hsl(self.c.h[0] - 12.0, self.c.s * 0.55, 0.075);
        if let Some(b) = self.brush(night, 1.0) {
            self.fill(self.a, &b);
        }
        let line = self.line_of(words, now);
        let floor = self.a.top + self.h * 0.80;
        let texts: Vec<String> = line.iter().map(|w| trimmed(w)).collect();
        // its longest word is written, the others are letters
        let big = hero(&line.iter().map(|w| (*w).clone()).collect::<Vec<_>>());
        let face = |k: usize| if k == big && texts.len() > 1 { Face::Script } else { Face::Heavy };
        // (written ones are small for their size)
        let more = |k: usize| if face(k) == Face::Script { 1.62 } else { 1.0 };
        let wide: Vec<f32> = (0..texts.len()).map(|k| self.wide(face(k), &texts[k]) * more(k)).collect();
        let (size, at) = stand(&wide, self.w * 0.80, self.h * 0.54, 3, 1.42);
        let size = size.min(self.h * 0.30);
        let cy = self.a.top + self.h * 0.41;
        let tube = |i: usize, c: &Palette| hsl(c.h[i % 3], (c.s + 0.25).min(1.0), 0.62);
        // how bright each one is: it stutters, then it stays
        let lit: Vec<f32> = line
            .iter()
            .enumerate()
            .map(|(k, w)| {
                let ms = self.pos - w.at;
                if ms < 0 {
                    0.0
                } else if ms < 380 {
                    if dice((ms / 42) as usize, k + w.at as usize % 977) > 0.42 { 1.0 } else { 0.12 }
                } else if dice((self.t * 14.0) as usize, k + 5) > 0.992 {
                    0.45
                } else {
                    0.86 + 0.14 * self.kick
                }
            })
            .collect();
        // the wall: bricks, that the signs shine on
        let glow: f32 = lit.iter().sum::<f32>() / lit.len().max(1) as f32;
        let (cx, h, w) = (self.cx, self.h, self.w);
        self.far(|p| {
            if let Some(b) = p.gfx.gradient((0.0, p.a.top), (0.0, floor), &[(0.0, col(night, 1.0)), (0.6, col(mix(night, tube(0, &p.c), 0.10), 1.0)), (1.0, col(mix(night, BLACK, 0.45), 1.0))]) {
                p.fill(p.a, &b.into());
            }
            for (k, s) in at.iter().enumerate() {
                if lit[k] > 0.0 {
                    p.blob(cx + s.x * size, cy + s.y * size, s.wide * size * 0.75 + h * 0.16, h * 0.30, tube(k + s.row, &p.c), 0.42 * lit[k]);
                }
            }
        });
        let (bh, bw) = (h * 0.052, h * 0.135);
        if let Some(b) = self.brush(BLACK, 0.30) {
            let gap = (h * 0.0045).max(1.0);
            let mut y = self.a.top;
            let mut row = 0;
            while y < floor {
                self.fill(rect(self.a.left, y, w, gap), &b);
                let mut x = self.a.left + if row % 2 == 0 { 0.0 } else { bw / 2.0 };
                while x < self.a.right {
                    self.fill(rect(x, y, gap, bh.min(floor - y)), &b);
                    x += bw;
                }
                y += bh;
                row += 1;
            }
        }
        // the street
        if let Some(b) = self.gfx.gradient((0.0, floor), (0.0, self.a.bottom), &[(0.0, col(mix(night, BLACK, 0.7), 1.0)), (1.0, col(mix(night, BLACK, 0.35), 1.0))]) {
            self.fill(rect(self.a.left, floor, w, self.a.bottom - floor), &b.into());
        }
        let Some((list, dc)) = self.gfx.record() else { return };
        {
            let mut p = Pen { gfx: &mut *self.gfx, dc: &dc, faces: &mut *self.faces, base: Matrix3x2::identity(), ..*self };
            for (k, s) in at.iter().enumerate() {
                let (x, y) = (cx + s.x * size, cy + s.y * size);
                let sz = size * more(k);
                let Some(g) = p.shaped(face(k), &texts[k], x, y, sz, |_| 1.0) else { continue };
                let c = tube(k + s.row, &p.c);
                let thick = (size * 0.034).max(1.6);
                if lit[k] <= 0.0 {
                    // (glass without light)
                    p.edge(&g, mix(night, c, 0.35), 0.75, thick * 0.8);
                    continue;
                }
                if face(k) == Face::Script {
                    p.edge(&g, c, lit[k], thick * 1.5);
                    if let Some(b) = p.brush(mix(c, WHITE, 0.86), lit[k]) {
                        p.put(&g, &b, 0.0, 0.0);
                    }
                } else {
                    p.edge(&g, c, lit[k], thick * 1.7);
                    p.edge(&g, mix(c, WHITE, 0.86), lit[k], thick * 0.62);
                }
            }
        }
        if Gfx::recorded(&list, &dc) {
            unsafe {
                // in the wet street, upside down and smeared
                let turned = Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: -0.52, M31: 0.0, M32: floor + 0.52 * (cy + h * 0.30) };
                self.dc.PushAxisAlignedClip(&rect(self.a.left, floor, w, self.a.bottom - floor), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                self.dc.SetTransform(&(turned * self.base));
                let faded = Gfx::push_opacity(self.dc, self.a, 0.55);
                self.gfx.draw_blurred(self.dc, &list, h * 0.013, Some(90.0));
                if faded {
                    Gfx::pop_clip(self.dc);
                }
                self.dc.SetTransform(&self.base);
                self.dc.PopAxisAlignedClip();
                // light around the tubes, wide and near
                self.gfx.draw_blurred(self.dc, &list, h * (0.030 + 0.012 * self.kick), None);
                self.gfx.draw_blurred(self.dc, &list, h * 0.008, None);
                self.dc.DrawImage(&list, None, None, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_COMPOSITE_MODE_SOURCE_OVER);
            }
        }
        // rain, thin, where there is light
        for i in 0..34usize {
            let run = (self.t * (0.9 + 0.5 * dice(i, 51)) + dice(i, 52)).fract();
            let (x, y) = (self.a.left + w * dice(i, 53) - run * h * 0.05, self.a.top + (floor - self.a.top) * run);
            let l = h * (0.02 + 0.03 * dice(i, 54));
            self.stroke(&[(x, y), (x - l * 0.06, y + l)], tube(i, &self.c), 0.10 + 0.16 * glow, (h * 0.0013).max(0.7), false);
        }
        self.grain(0.05);
    }

    // ——— 7: a record ———

    /// The words run round in the grooves of a record, the cover on its label; the one that is
    /// sung is on top. Lines before it turn on, further in.
    pub(super) fn record(&mut self, words: &[Sung], now: usize, art: Option<&ID2D1Bitmap1>) {
        // (on a tall screen, as large as its width allows)
        let h = self.h.min(self.w * 0.60);
        let (x0, y0) = (self.cx, self.cy + h * 0.60);
        let edge = h * 0.985 * (1.0 + 0.006 * self.kick);
        let black = mix(self.c.deep(0), BLACK, 0.62);
        // its shade on the table, then the disc
        self.far(|p| p.clouds(0));
        self.blob(x0, y0 + h * 0.03, edge * 1.12, edge * 1.12, BLACK, 0.55);
        self.dot(x0, y0, edge, black, 1.0);
        self.circle(x0, y0, edge - h * 0.004, mix(black, WHITE, 0.45), 0.55, (h * 0.0022).max(1.0));
        let mut r = h * 0.30;
        let mut i = 0usize;
        while r < edge - h * 0.012 {
            self.circle(x0, y0, r, if i % 7 == 6 { BLACK } else { WHITE }, if i % 7 == 6 { 0.5 } else { 0.035 + 0.03 * dice(i, 61) }, (h * 0.0013).max(0.7));
            r += h * 0.0105;
            i += 1;
        }
        // the light lies still on it while it turns
        for (a, wide, k) in [(-0.92f32, 0.34f32, 0.13f32), (-2.26, 0.30, 0.10)] {
            for j in 0..14 {
                let half = wide * (1.0 - j as f32 / 14.0);
                let p = |a: f32, r: f32| (x0 + a.cos() * r, y0 + a.sin() * r);
                let mut pts = vec![p(a - half, h * 0.27), p(a + half, h * 0.27)];
                pts.extend((0..=6).map(|n| p(a + half - half * 2.0 * n as f32 / 6.0, edge)));
                self.polygon(&pts, mix(self.c.pale(1), WHITE, 0.4), k / 14.0 * (1.0 + 0.5 * self.level));
            }
        }
        // the label: the cover, turning (33 times a minute would make you dizzy)
        let lab = h * 0.262;
        self.dot(x0, y0, lab * 1.045, mix(black, BLACK, 0.4), 1.0);
        unsafe {
            self.dc.SetTransform(&(Matrix3x2::rotation_around((self.t * 26.0) % 360.0, Vector2 { X: x0, Y: y0 }) * self.base));
            let drawn = art.is_some_and(|b| {
                let s = b.GetSize();
                let m = s.width.min(s.height);
                let round = D2D1_ROUNDED_RECT { rect: rect(x0 - lab, y0 - lab, lab * 2.0, lab * 2.0), radiusX: lab, radiusY: lab };
                Gfx::fill_bitmap(self.dc, b, &round, rect((s.width - m) / 2.0, (s.height - m) / 2.0, m, m))
            });
            if !drawn {
                self.dot(x0, y0, lab, self.c.vivid(0), 1.0);
                self.circle(x0, y0, lab * 0.72, self.c.pale(1), 0.9, lab * 0.05);
                self.dot(x0 + lab * 0.5, y0, lab * 0.09, self.c.pale(2), 1.0);
            }
            self.dc.SetTransform(&self.base);
        }
        self.dot(x0, y0, lab * 0.05, black, 1.0);
        // the arm, following slowly (the words go over it)
        let (px, py) = (self.a.right - h * 0.12, self.cy - h * 0.34);
        let (nx, ny) = (x0 + h * 0.66, y0 - h * 0.62 + h * 0.01 * (self.t * 1.3).sin());
        let elbow = (px + h * 0.015, py + (ny - py) * 0.72);
        for (d, c, a, w) in [(h * 0.014, BLACK, 0.35, 0.020), (0.0, mix(self.c.pale(0), (0.8, 0.8, 0.84), 0.75), 1.0, 0.013), (-h * 0.002, WHITE, 0.7, 0.003)] {
            self.stroke(&[(px + d, py + d), (elbow.0 + d, elbow.1 + d), (nx + d, ny + d)], c, a, h * w, false);
        }
        self.dot(px, py, h * 0.045, mix(black, WHITE, 0.25), 1.0);
        self.dot(px, py, h * 0.022, mix(black, WHITE, 0.7), 1.0);
        self.stroke(&[(nx, ny), (nx - h * 0.028, ny + h * 0.034)], self.c.vivid(2), 1.0, h * 0.030, false);
        // the lines: this one outside, those before it in the next grooves
        let cur = words[now].line;
        let turn_in = ease(since(self.pos, words.iter().find(|w| w.line == cur).map_or(0, |w| w.at), 520.0));
        for back in (0..3usize).rev() {
            let Some(l) = cur.checked_sub(back) else { continue };
            let of: Vec<&Sung> = words.iter().filter(|w| w.line == l).collect();
            if of.is_empty() {
                continue;
            }
            let depth = back as f32 + if back > 0 { turn_in - 1.0 } else { 0.0 };
            let size = h * 0.195 * (1.0 - 0.34 * depth.min(2.4)).max(0.12);
            let rad = h * (0.825 - 0.18 * depth);
            let texts: Vec<String> = of.iter().map(|w| trimmed(w)).collect();
            let wide: Vec<f32> = texts.iter().map(|t| self.wide(Face::Heavy, t)).collect();
            // (a very long word is smaller, or its ends would never be seen)
            let size = size.min(1.5 * rad / wide.iter().copied().fold(0.1, f32::max));
            let mut mids = Vec::new();
            let mut x = 0.0;
            for v in &wide {
                mids.push(x + v / 2.0);
                x += v + SPACE;
            }
            // which place of the line is on top: it runs from word to word
            let at = |pos: i64| -> f32 {
                let k = of.iter().rposition(|w| w.at <= pos).unwrap_or(0);
                let from = if k == 0 { mids[0] - 1.4 } else { mids[k - 1] };
                from + (mids[k] - from) * ease(since(pos, of[k].at, 420.0))
            };
            // (a line that is done turns until its middle is on top, and goes on slowly)
            let slow = if back > 0 { 0.10 * (self.t * 0.4 + l as f32 * 2.0).sin() } else { 0.0 };
            let top = at(self.pos);
            let top = top + (x / 2.0 - top) * depth.clamp(0.0, 1.0);
            for (k, t) in texts.iter().enumerate() {
                let a = (mids[k] - top) * size / rad - slow;
                if a.abs() > 1.35 {
                    continue;
                }
                let sung = of[k].at <= self.pos;
                let own = back == 0 && of[k].at == words[now].at;
                let word = self.faces.word(self.gfx, Face::Heavy, t);
                let my = -word.cap / 2.0;
                let grow = if own { 1.0 + 0.10 * (1.0 - since(self.pos, of[k].at, 420.0)) + 0.03 * self.kick } else { 1.0 };
                let map = |u: f32, v: f32| {
                    let q = a + (u - word.wide / 2.0) * size * grow / rad;
                    let r = rad - (v - my) * size * grow;
                    (x0 + q.sin() * r, y0 - q.cos() * r)
                };
                let Some(g) = self.outline(&word, map, |_| 1.0, true) else { continue };
                let (c, o) = if own { (mix(self.c.pale(1), WHITE, 0.72), 1.0) } else if sung { (mix(self.c.pale(0), WHITE, 0.3), 0.80 - 0.22 * depth) } else { (WHITE, 0.17) };
                if let Some(b) = self.brush(c, o.max(0.12)) {
                    self.put(&g, &b, 0.0, 0.0);
                }
            }
        }
        self.grain(0.05);
    }

    // ——— 8: waves ———

    /// The words swim: each row lies on a wave of its own, and the music makes the sea.
    pub(super) fn waves(&mut self, words: &[Sung], now: usize) {
        let (w, h) = (self.w, self.h);
        let (sky, low) = (hsl(self.c.h[0], self.c.s * 0.8, 0.20), hsl(self.c.h[2], self.c.s, 0.62));
        let t = self.flow * 0.55;
        let side = self.cut.side(24);
        let sun = (self.cx + side * w * 0.22, self.a.top + h * (0.30 - 0.03 * (t * 0.2).sin()));
        self.far(|p| {
            if let Some(b) = p.gfx.gradient((0.0, p.a.top), (0.0, p.a.top + h * 0.72), &[(0.0, col(sky, 1.0)), (0.55, col(mix(sky, low, 0.5), 1.0)), (1.0, col(mix(low, WHITE, 0.25), 1.0))]) {
                p.fill(p.a, &b.into());
            }
            p.blob(sun.0, sun.1, h * 0.62, h * 0.62, mix(low, WHITE, 0.25), 0.6);
        });
        let r = h * (0.135 + 0.012 * self.kick);
        self.dot(sun.0, sun.1, r, mix(hsl(self.c.h[2], 1.0, 0.60), WHITE, 0.12), 1.0);
        let line = self.line_of(words, now);
        let texts: Vec<String> = line.iter().map(|x| trimmed(x)).collect();
        let wide: Vec<f32> = texts.iter().map(|x| self.wide(Face::Heavy, x)).collect();
        let (size, at) = stand(&wide, w * 0.84, h * 0.56, 3, 1.25);
        let size = size.min(h * 0.26);
        let rows = at.iter().map(|s| s.row).max().unwrap_or(0) + 1;
        let swell = h.min(size * 5.0) * (0.016 + 0.030 * self.level + 0.012 * self.kick);
        let left = self.a.left;
        let wave = move |k: usize, x: f32| -> f32 {
            let u = (x - left) / h;
            let k = k as f32;
            swell * ((u * 3.1 + t * (1.1 + 0.18 * k) + k * 1.9).sin() + 0.55 * (u * 5.7 - t * (0.9 + 0.1 * k) + k * 3.1).sin() + 0.25 * (u * 11.0 + t * 2.2 + k).sin())
        };
        // from the far one to the near one; between them, a row of words
        let first = self.a.top + h * 0.50 - (rows - 1) as f32 * size * 0.42;
        let level = |k: usize| first + k as f32 * size * 1.22 * if rows == 1 { 0.9 } else { 1.0 };
        let seas = rows + 2;
        for k in 0..seas {
            // the words that lie on this one
            let mut wet: Vec<ID2D1PathGeometry1> = Vec::new();
            if k < rows {
                for (j, s) in at.iter().enumerate().filter(|(_, s)| s.row == k) {
                    let ms = self.pos - line[j].at;
                    if ms < 0 {
                        continue;
                    }
                    let up = spring(since(self.pos, line[j].at, 620.0));
                    let word = self.faces.word(self.gfx, Face::Heavy, &texts[j]);
                    let x = self.cx + s.x * size;
                    let base = level(k) + size * 0.015 + (1.0 - up) * size * 1.2;
                    let lean = (t * 1.3 + j as f32 * 1.7).sin() * 0.035;
                    let map = |u: f32, v: f32| {
                        let dx = (u - word.wide / 2.0) * size;
                        let px = x + dx - v * size * lean;
                        (px, base + v * size + wave(k, px) * 1.0 + dx * lean)
                    };
                    let Some(g) = self.outline(&word, map, |_| 1.0, true) else { continue };
                    let own = line[j].at == words[now].at;
                    let c = if own { mix(self.c.pale(1), WHITE, 0.85) } else { mix(self.c.pale(1), WHITE, 0.5) };
                    let dark = mix(hsl(self.c.h[0], self.c.s, 0.14), BLACK, 0.2);
                    if let (Some(d), Some(b)) = (self.brush(dark, 0.62), self.brush(c, 1.0)) {
                        self.put_fat(&g, &d, size * 0.012, size * 0.028, size * 0.05);
                        self.put(&g, &b, 0.0, 0.0);
                    }
                    wet.push(g);
                    // drops, as it comes up
                    if ms < 760 {
                        let q = ms as f32 / 760.0;
                        for i in 0..10usize {
                            let go = dice(i, j + 71) - 0.5;
                            let far = 0.5 + dice(i, j + 72);
                            let (dx, dy) = (x + go * s.wide * size * (0.7 + 0.8 * q), level(k) - size * (far * 1.5 * q - 1.9 * q * q));
                            self.dot(dx, dy, size * (0.012 + 0.024 * dice(i, 73)) * (1.0 - 0.5 * q), WHITE, 0.9 * (1.0 - q));
                        }
                    }
                }
            }
            let q = k as f32 / (seas - 1) as f32;
            let c = mix(hsl(self.c.h[1], self.c.s * 0.9, 0.50 - 0.16 * q), hsl(self.c.h[0], self.c.s, 0.28 - 0.17 * q), 0.25 + 0.65 * q);
            let y = level(k);
            let steps = 72;
            let mut pts: Vec<Point> = (0..=steps).map(|i| { let x = self.a.left + w * i as f32 / steps as f32; (x, y + wave(k, x)) }).collect();
            let crest = pts.clone();
            pts.push((self.a.right, self.a.bottom + 2.0));
            pts.push((self.a.left, self.a.bottom + 2.0));
            if let Some(b) = self.gfx.gradient((0.0, y - swell), (0.0, y + size * 1.3), &[(0.0, col(mix(c, WHITE, 0.16), 0.90)), (0.35, col(c, 0.96)), (1.0, col(mix(c, BLACK, 0.22), 1.0))]) {
                self.gfx.fill_polygon(self.dc, &pts, &b.into());
            }
            // (the tails of g and y show through the water)
            if let Some(b) = self.brush(mix(self.c.pale(1), WHITE, 0.4), 0.62) {
                wet.iter().for_each(|g| self.put(g, &b, 0.0, 0.0));
            }
            self.stroke(&crest, mix(self.c.pale(1), WHITE, 0.7), 0.55 - 0.3 * q, (h * 0.0028).max(1.0), false);
            // the sun on the water
            for i in 0..9usize {
                let v = (i as f32 + dice(i, k + 81)) / 9.0;
                let x = sun.0 + (dice(i, k + 82) - 0.5) * r * (1.6 + 2.0 * q) + h * 0.01 * (t * 2.0 + i as f32).sin();
                let l = h * (0.012 + 0.03 * dice(i, k + 83));
                let yy = y + size * (0.12 + 0.9 * v) + wave(k, x);
                self.stroke(&[(x - l, yy), (x + l, yy)], mix(self.c.pale(2), WHITE, 0.6), 0.32 * (0.5 + 0.5 * (t * 3.0 + i as f32 * 2.1).sin()), (h * 0.0032).max(1.0), false);
            }
        }
        self.grain(0.04);
    }

    // ——— 9: a comic ———

    /// Fat letters with a black edge on a burst, rays and printed dots; two or three words a
    /// picture, each picture another angle.
    pub(super) fn comic(&mut self, words: &[Sung], now: usize) {
        let (w, h) = (self.w, self.h);
        let [one, two, _] = self.c.flat();
        let g = words[now].group;
        let ink = (0.055, 0.045, 0.075);
        let hot = hsl(self.c.h[(g + 2) % 3], 1.0, 0.56);
        let from = words.iter().find(|x| x.group == g).map_or(0, |x| x.at);
        let new = since(self.pos, from, 260.0);
        // rays from somewhere behind the words
        let (rx, ry) = (self.cx + (dice(g, 91) - 0.5) * w * 0.2, self.cy + (dice(g, 92) - 0.3) * h * 0.2);
        if let Some(b) = self.brush(two, 1.0) {
            self.fill(self.a, &b);
        }
        let n = 22;
        for i in 0..n {
            let a = |k: f32| (i as f32 + k) / n as f32 * std::f32::consts::TAU + self.flow * 0.06 + g as f32;
            let far = w * 1.2;
            self.polygon(&[(rx, ry), (rx + a(0.0).cos() * far, ry + a(0.0).sin() * far), (rx + a(0.5).cos() * far, ry + a(0.5).sin() * far)], one, 1.0);
        }
        // printed dots, larger towards one corner
        let step = h * 0.034;
        let left = g % 2 == 0;
        if let Some(b) = self.brush(hot, 0.78) {
            let (nx, ny) = ((w * 0.46 / step) as i32, (h / step) as i32 + 1);
            for j in 0..=ny {
                for i in 0..=nx {
                    let u = i as f32 / nx as f32;
                    let v = j as f32 / ny as f32;
                    let r = step * 0.62 * (1.0 - u * 1.05 - (1.0 - v) * 0.55 + 0.10 * self.kick);
                    if r < step * 0.07 {
                        continue;
                    }
                    let x = (i as f32 + if j % 2 == 0 { 0.0 } else { 0.5 }) * step;
                    let x = if left { self.a.left + x } else { self.a.right - x };
                    unsafe { self.dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: x, Y: self.a.top + j as f32 * step }, radiusX: r, radiusY: r }, &b) };
                }
            }
        }
        let of: Vec<&Sung> = words.iter().filter(|x| x.group == g).collect();
        let texts: Vec<String> = of.iter().map(|x| trimmed(x).to_uppercase()).collect();
        let wide: Vec<f32> = texts.iter().map(|x| self.wide(Face::Heavy, x)).collect();
        let (size, at) = stand(&wide, w * 0.68, h * 0.48, 3, 0.98);
        let size = size.min(h * 0.36);
        let tilt = (dice(g, 93) - 0.5) * 0.16 - 0.05;
        // the burst behind them
        let pop = spring(new);
        let (tall, broad) = {
            let rows = at.iter().map(|s| s.row).max().unwrap_or(0) as f32;
            let far = at.iter().map(|s| s.x.abs() + s.wide / 2.0).fold(0.5, f32::max);
            (((rows * 0.98 + 1.0) * size * 0.5 + h * 0.09).min(h * 0.33), (far * size + h * 0.12).min(w * 0.43))
        };
        let spikes = 26;
        let star = |k: f32| -> Vec<Point> {
            (0..spikes * 2)
                .map(|i| {
                    let a = i as f32 / (spikes * 2) as f32 * std::f32::consts::TAU + tilt;
                    let r = if i % 2 == 0 { 1.12 + 0.24 * dice(i, g) + 0.05 * self.kick } else { 0.94 };
                    // (between round and square: the words are broad)
                    let f = |v: f32| v.signum() * v.abs().powf(0.75);
                    (self.cx + f(a.cos()) * broad * 1.05 * r * k * pop, self.cy + f(a.sin()) * tall * 1.12 * r * k * pop)
                })
                .collect()
        };
        let line = (h * 0.010).max(2.0);
        let off = h * 0.022;
        let shade: Vec<Point> = star(1.0).into_iter().map(|p| (p.0 + off, p.1 + off)).collect();
        self.polygon(&shade, ink, 1.0);
        self.polygon(&star(1.0), WHITE, 1.0);
        self.stroke(&star(1.0), ink, 1.0, line, true);
        // the words, one after the other
        let (sn, cs) = tilt.sin_cos();
        for (k, s) in at.iter().enumerate() {
            if of[k].at > self.pos {
                continue;
            }
            let word = self.faces.word(self.gfx, Face::Heavy, &texts[k]);
            let my = -word.cap / 2.0;
            let grow = spring(since(self.pos, of[k].at, 240.0)) * (1.0 + 0.04 * self.kick);
            let lean = 0.16;
            let bow = 0.10 * (dice(g, k + 94) - 0.35);
            let map = |u: f32, v: f32| {
                let q = (u - word.wide / 2.0) / word.wide;
                let (dx, dy) = ((u - word.wide / 2.0) * grow - (v - my) * lean, (v - my) * grow * (1.0 + 0.16 * q) + bow * (4.0 * q * q - 0.5) * word.wide.min(3.0) * 0.6);
                let (x, y) = ((s.x + dx) * size, (s.y + dy) * size);
                (self.cx + x * cs - y * sn, self.cy + x * sn + y * cs)
            };
            let Some(shape) = self.outline(&word, map, |_| 1.0, true) else { continue };
            let c = [hsl(self.c.h[g % 3], 1.0, 0.56), hsl(self.c.h[(g + 1) % 3], 1.0, 0.60), hsl(self.c.h[(g + 2) % 3], 1.0, 0.58)][k % 3];
            let c = mix(c, WHITE, if light(c) < 0.18 { 0.22 } else { 0.0 });
            let fat = size * 0.085;
            if let Some(b) = self.brush(ink, 1.0) {
                self.put_fat(&shape, &b, size * 0.035, size * 0.045, fat);
                self.put_fat(&shape, &b, 0.0, 0.0, fat);
            }
            let (top, foot) = (self.cy + (s.y - 0.4) * size, self.cy + (s.y + 0.4) * size);
            if let Some(b) = self.gfx.gradient((0.0, top), (0.0, foot), &[(0.0, col(mix(c, WHITE, 0.55), 1.0)), (0.48, col(c, 1.0)), (0.5, col(mix(c, ink, 0.10), 1.0)), (1.0, col(mix(c, ink, 0.18), 1.0))]) {
                self.put(&shape, &b.into(), 0.0, 0.0);
            }
        }
        // lines of speed, as it bursts out
        let q = since(self.pos, from, 420.0);
        if q < 1.0 {
            for i in 0..18usize {
                let a = (i as f32 + dice(i, g)) / 18.0 * std::f32::consts::TAU;
                let r = 1.45 + 0.5 * ease(q);
                let l = 0.30 * (1.0 - q);
                let p = |r: f32| (self.cx + a.cos() * broad * r, self.cy + a.sin() * tall * 1.2 * r);
                self.stroke(&[p(r), p(r + l)], ink, 1.0, line * 1.2, false);
            }
        }
        // the panel's frame
        let f = h * 0.022;
        if let (Some(p), Some(b)) = (self.brush(WHITE, 1.0), self.brush(ink, 1.0)) {
            for r in [rect(self.a.left, self.a.top, w, f), rect(self.a.left, self.a.bottom - f, w, f), rect(self.a.left, self.a.top, f, h), rect(self.a.right - f, self.a.top, f, h)] {
                self.fill(r, &p);
            }
            unsafe { self.dc.DrawRectangle(&rect(self.a.left + f, self.a.top + f, w - f * 2.0, h - f * 2.0), &b, line, None) };
        }
        self.grain(0.04);
    }

    // ——— 10: a film ———

    /// Slow and wide: the cover out of focus behind black bars, thin light passing, and the line
    /// as a film would write it.
    pub(super) fn film(&mut self, words: &[Sung], now: usize, art: Option<&ID2D1Bitmap1>) {
        let (w, h) = (self.w, self.h);
        let line = self.line_of(words, now);
        let begun = line[0].at;
        let slow = (self.pos - begun) as f32 / 9000.0;
        let cur = words[now].line;
        self.far(|p| {
            p.clouds(0);
            if let Some(b) = art {
                // (each line another part of it, passing slowly)
                let s = size_of(b);
                let z = 0.62 - 0.05 * slow.clamp(0.0, 1.0);
                let (sw, sh) = (s.0 * z, s.0 * z * h / w);
                let x = (s.0 - sw) * (0.15 + 0.7 * dice(cur, 101)) + s.0 * 0.03 * slow;
                let y = (s.1 - sh).max(0.0) * (0.2 + 0.6 * dice(cur, 102));
                let src = rect(x.clamp(0.0, s.0 - sw), y, sw, sh.min(s.1));
                // (laid over itself nine times, a little aside: out of focus, for next to nothing)
                for i in 0..9 {
                    let (dx, dy) = if i == 0 { (0.0, 0.0) } else { let a = i as f32 * 0.785; (a.cos() * h * if i % 2 == 0 { 0.030 } else { 0.016 }, a.sin() * h * if i % 2 == 0 { 0.030 } else { 0.016 }) };
                    Gfx::draw_bitmap(p.dc, b, rect(p.a.left - w * 0.05 + dx, p.a.top - h * 0.05 + dy, w * 1.1, h * 1.1), 1.0 / (i + 1) as f32, Some(src));
                }
                if let Some(b) = p.brush(p.c.deep(0), 0.55) {
                    p.fill(p.a, &b);
                }
            }
            // light that leaks in at the side
            let u = (p.t * 0.05 + dice(cur, 103)).fract();
            p.blob(p.a.left + w * (u * 1.6 - 0.3), p.a.top + h * 0.25, w * 0.26, h * 1.1, hsl(p.c.h[2], 1.0, 0.62), 0.34 + 0.2 * p.level);
            p.blob(p.cx, p.cy, w * 0.60, h * 0.40, BLACK, 0.40);
        });
        let glint = mix(self.c.pale(1), WHITE, 0.6);
        self.specks(9, glint);
        // the line, its letters apart
        const APART: f32 = 0.085;
        let texts: Vec<String> = line.iter().map(|x| x.text.trim_matches(|c| matches!(c, '"' | '(' | ')')).to_string()).collect();
        let wide: Vec<f32> = texts.iter().map(|x| self.wide(Face::Serif, x) + APART * x.chars().count() as f32).collect();
        let (size, at) = stand(&wide, w * 0.72, h * 0.40, 3, 1.18);
        let size = size.min(h * 0.155);
        let near = 1.0 + 0.045 * slow.clamp(0.0, 1.2);
        for (k, s) in at.iter().enumerate() {
            let q = since(self.pos, line[k].at, 700.0);
            if q <= 0.0 {
                continue;
            }
            let e = ease(q);
            let mut word = self.faces.word(self.gfx, Face::Serif, &texts[k]);
            word.letters.iter_mut().enumerate().for_each(|(i, l)| l.0 += APART * i as f32);
            let my = -word.cap / 2.0;
            let all = wide[k] - APART;
            let (x, y, z) = (self.cx + s.x * size * near, self.cy + s.y * size * near + (1.0 - e) * size * 0.10, size * near);
            let Some(g) = self.outline(&word, |u, v| (x + (u - all / 2.0) * z, y + (v - my) * z), |_| 1.0, false) else { continue };
            let c = mix(self.c.pale(1), (1.0, 0.985, 0.95), 0.82);
            // it comes into focus
            if e < 0.98 {
                self.soft(h * 0.016 * (1.0 - e) + 0.4, None, |p| {
                    if let Some(b) = p.brush(c, e) {
                        p.put(&g, &b, 0.0, 0.0);
                    }
                });
            } else {
                if let Some(b) = self.brush(BLACK, 0.45) {
                    self.put(&g, &b, h * 0.002, h * 0.004);
                }
                if let Some(b) = self.brush(c, 1.0) {
                    self.put(&g, &b, 0.0, 0.0);
                }
            }
        }
        // a flare across, on the beat
        let fy = self.a.top + h * (0.24 + 0.5 * dice(cur, 104));
        let a = 0.10 + 0.5 * self.kick;
        if let Some(b) = self.gfx.gradient((self.a.left, 0.0), (self.a.right, 0.0), &[(0.0, col(glint, 0.0)), (0.3 + 0.4 * dice(cur, 105), col(glint, a)), (1.0, col(glint, 0.0))]) {
            self.fill(rect(self.a.left, fy, w, (h * 0.0022).max(1.0)), &b.into());
        }
        // scratches and hairs, a few frames each
        let frame = (self.t * 12.0) as usize;
        for i in 0..3usize {
            if dice(frame / 3, i + 106) > 0.72 {
                let x = self.a.left + w * dice(frame / 3, i + 107);
                self.stroke(&[(x, self.a.top), (x + h * 0.004, self.a.bottom)], WHITE, 0.10, (h * 0.0012).max(0.6), false);
            }
        }
        self.grain(0.10);
        if let Some(b) = self.brush(BLACK, 1.0) {
            let bar = h * 0.115;
            self.fill(rect(self.a.left, self.a.top, w, bar), &b);
            self.fill(rect(self.a.left, self.a.bottom - bar, w, bar), &b);
        }
    }

    // ——— 11: a board of lights ———

    /// Everything is drawn very small, then shown as the lamps of a board: big letters, and the
    /// music as bars below them.
    pub(super) fn lights(&mut self, words: &[Sung], now: usize) {
        const TALL: f32 = 72.0;
        let (w, h) = (self.w, self.h);
        // (a tall screen has more lamps, not larger ones)
        let cell = (h / TALL).min(w / 96.0);
        let (nw, nh) = ((w / cell).ceil().max(8.0) as u32, (h / cell).ceil() as u32);
        let of: Vec<&Sung> = words.iter().filter(|x| x.group == words[now].group).collect();
        let texts: Vec<String> = of.iter().map(|x| trimmed(x).to_uppercase()).collect();
        let lamp = |i: usize, c: &Palette| hsl(c.h[i % 3], (c.s + 0.3).min(1.0), 0.60);
        let Some((pic, dc)) = self.gfx.aside(nw, nh, true) else { return };
        // (one lamp is one point there)
        let base = Matrix3x2::translation(-self.a.left, -self.a.top) * Matrix3x2 { M11: 1.0 / cell, M12: 0.0, M21: 0.0, M22: 1.0 / cell, M31: 0.0, M32: 0.0 };
        unsafe { dc.SetTransform(&base) };
        {
            let mut p = Pen { gfx: &mut *self.gfx, dc: &dc, faces: &mut *self.faces, base, ..*self };
            if let Some(b) = p.brush(mix(p.c.deep(0), BLACK, 0.55), 1.0) {
                p.fill(p.a, &b);
            }
            // a wave of light runs over the board with every beat
            for i in 0..nw as usize {
                let u = i as f32 / nw as f32;
                let up = 0.5 + 0.5 * (u * 9.0 + p.flow * 0.9).sin();
                let y = p.a.top + h * (0.06 + 0.10 * up);
                if let Some(b) = p.brush(lamp(1, &p.c), 0.20 + 0.4 * p.kick * up) {
                    p.fill(rect(p.a.left + i as f32 * cell, (y / cell).floor() * cell, cell, cell), &b);
                }
            }
            // the bars
            let bars = (nw as usize / 4).max(4);
            let heard = crate::spectrum::now();
            for i in 0..bars {
                let u = i as f32 / bars as f32;
                let mid = (u - 0.5).abs() * 2.0;
                let band = heard.map_or(p.level, |b| b[((mid * (b.len() - 1) as f32) as usize).min(b.len() - 1)]);
                let v = (band * (0.55 + 0.6 * (p.flow * 3.1 + i as f32 * 1.7).sin().abs()) + 0.05).clamp(0.05, 1.0);
                let lamps = (v * 16.0).round() as i32;
                for j in 0..lamps {
                    let c = mix(lamp(0, &p.c), lamp(2, &p.c), j as f32 / 15.0);
                    if let Some(b) = p.brush(c, 0.85) {
                        p.fill(rect(p.a.left + (i * 4) as f32 * cell, p.a.bottom - (j + 1) as f32 * cell, cell * 3.0, cell * if j % 2 == 0 { 1.0 } else { 0.0 }), &b);
                    }
                }
            }
            let wide: Vec<f32> = texts.iter().map(|x| p.wide(Face::Heavy, x)).collect();
            let (size, at) = stand(&wide, w * 0.90, h * 0.60, 2, 0.98);
            let size = size.min(h * 0.46);
            let cy = p.cy - h * 0.05;
            for (k, s) in at.iter().enumerate() {
                let ms = p.pos - of[k].at;
                if ms < 0 {
                    continue;
                }
                let c = mix(lamp(k + words[now].group, &p.c), WHITE, if of[k].at == words[now].at { 0.55 } else { 0.12 });
                // each comes its own way: falling, from the side, or lamp by lamp
                let q = ease(ms as f32 / 280.0);
                let (dx, dy) = match (words[now].group + k) % 3 {
                    0 => (0.0, -(1.0 - q) * h * 0.7),
                    1 => ((1.0 - q) * w * 0.8, 0.0),
                    _ => (0.0, 0.0),
                };
                let snap = |v: f32| (v / cell).round() * cell;
                let (x, y) = (p.cx + s.x * size + snap(dx), cy + s.y * size + snap(dy));
                let way = (words[now].group + k) % 3 == 2;
                let Some(g) = p.shaped(Face::Heavy, &texts[k], snap(x), snap(y), size, |i| if !way || ms as f32 > i as f32 * 45.0 { 1.0 } else { 0.0 }) else { continue };
                if let Some(b) = p.brush(c, 1.0) {
                    p.put(&g, &b, 0.0, 0.0);
                }
            }
        }
        Gfx::aside_done(&dc);
        let all = rect(self.a.left, self.a.top, nw as f32 * cell, nh as f32 * cell);
        unsafe {
            self.dc.DrawBitmap(&pic, Some(&all), 1.0, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None, None);
        }
        // between the lamps it is dark
        if let Some(b) = self.brush(mix(self.c.deep(0), BLACK, 0.7), 0.88) {
            let gap = (cell * 0.24).max(1.0);
            for i in 0..=nw {
                self.fill(rect(self.a.left + i as f32 * cell - gap / 2.0, self.a.top, gap, h), &b);
            }
            for j in 0..=nh {
                self.fill(rect(self.a.left, self.a.top + j as f32 * cell - gap / 2.0, w, gap), &b);
            }
        }
        // and their light spreads
        Gfx::draw_bitmap(self.dc, &pic, all, 0.22 + 0.10 * self.kick, None);
    }
}

fn size_of(b: &ID2D1Bitmap1) -> (f32, f32) {
    let s = unsafe { b.GetSize() };
    (s.width, s.height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_fill_the_room() {
        let (size, v) = stand(&[2.0, 2.0, 2.0, 2.0], 100.0, 100.0, 3, 1.2);
        assert!(v.iter().any(|s| s.row > 0) && size > 20.0);
        assert!(v.iter().all(|s| (s.x.abs() + s.wide / 2.0) * size <= 50.5));
        let (_, one) = stand(&[3.0], 100.0, 100.0, 3, 1.2);
        assert!(one.len() == 1 && one[0].row == 0 && one[0].x.abs() < 0.01);
    }
}
