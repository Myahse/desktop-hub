//! Four looks the music itself draws: a wall of cubes it pushes out, a city whose towers are its
//! bars, letters cut out of paper that hop on the beat, and one word echoing up and down the screen.

use super::*;
use super::more::{stand, trimmed};

const WHITE: Rgb = (1.0, 1.0, 1.0);
const BLACK: Rgb = (0.0, 0.0, 0.0);

/// The squares of a grid (`nw` by `nh`) that a word covers, standing around (cx, cy), `size`
/// squares to the em: a square counts when its middle is inside a letter.
fn squares(word: &Word, (cx, cy): Point, size: f32, (nw, nh): (usize, usize), mut on: impl FnMut(usize, usize)) {
    let (mx, my) = (word.wide / 2.0, -word.cap / 2.0);
    let mut cross: Vec<(f32, i32)> = Vec::new();
    for row in 0..nh {
        let v = (row as f32 + 0.5 - cy) / size + my;
        cross.clear();
        for (x, l) in &word.letters {
            for f in &l.lines {
                for i in 0..f.len() {
                    let (a, b) = (f[i], f[(i + 1) % f.len()]);
                    if (a.1 <= v) != (b.1 <= v) {
                        cross.push((x + a.0 + (b.0 - a.0) * (v - a.1) / (b.1 - a.1), if a.1 < b.1 { 1 } else { -1 }));
                    }
                }
            }
        }
        cross.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut wind = 0;
        for k in 0..cross.len().saturating_sub(1) {
            wind += cross[k].1;
            if wind != 0 {
                let to = |u: f32| (u - mx) * size + cx - 0.5;
                let (a, b) = (to(cross[k].0).ceil().max(0.0), to(cross[k + 1].0).ceil().min(nw as f32));
                (a as usize..b.max(0.0) as usize).for_each(|c| on(c, row));
            }
        }
    }
}

impl Pen<'_> {
    /// How loud the music is at `u` (0 the bass, 1 the treble), between its five bands.
    fn band(&self, u: f32) -> f32 {
        let x = u.clamp(0.0, 1.0) * 4.0;
        let k = (x as usize).min(3);
        self.bands[k] + (self.bands[k + 1] - self.bands[k]) * (x - k as f32)
    }

    /// Many four-cornered shapes in one go.
    fn quads(&self, all: &[[Point; 4]], c: Rgb, a: f32) {
        let Some(b) = self.brush(c, a).filter(|_| !all.is_empty()) else { return };
        unsafe {
            let Ok(path) = self.gfx.factory.CreatePathGeometry() else { return };
            let Ok(sink) = path.Open() else { return };
            sink.SetFillMode(D2D1_FILL_MODE_WINDING);
            for q in all {
                let v = q.map(|p| Vector2 { X: p.0, Y: p.1 });
                sink.BeginFigure(v[0], D2D1_FIGURE_BEGIN_FILLED);
                sink.AddLines(&v[1..]);
                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            }
            if sink.Close().is_ok() {
                self.put(&path, &b, 0.0, 0.0);
            }
        }
    }

    // ——— 16: a wall of cubes ———

    /// A wall of small cubes: every hit sends a ring over it, and the words are the cubes that
    /// are pushed out towards you.
    pub(super) fn cubes(&mut self, words: &[Sung], now: usize) {
        let (w, h) = (self.w, self.h);
        // (a tall screen has more of them, not larger ones)
        let cell = (h / 46.0).min(w / 74.0);
        let (nw, nh) = ((w / cell).ceil() as usize + 1, (h / cell).ceil() as usize + 1);
        let night = mix(hsl(self.c.h[0] - 12.0, self.c.s * 0.8, 0.09), BLACK, 0.35);
        let glow = hsl(self.c.h[0], (self.c.s + 0.15).min(1.0), 0.50);
        let far = hsl(self.c.h[2], (self.c.s + 0.15).min(1.0), 0.52);
        let (kick, level) = (self.kick, self.level);
        self.far(|p| {
            if let Some(b) = p.brush(night, 1.0) {
                p.fill(p.a, &b);
            }
            p.blob(p.cx, p.cy + h * 0.25, w * (0.52 + 0.10 * kick), h * (0.70 + 0.12 * kick), glow, 0.34 + 0.22 * level);
        });
        // which of them are a word, and how far out each stands
        let of: Vec<&Sung> = words.iter().filter(|x| x.group == words[now].group).collect();
        let texts: Vec<String> = of.iter().map(|x| trimmed(x).to_uppercase()).collect();
        let wide: Vec<f32> = texts.iter().map(|x| self.wide(Face::Heavy, x)).collect();
        let (size, at) = stand(&wide, nw as f32 * 0.88, nh as f32 * 0.66, 3, 1.0);
        let size = size.min(nh as f32 * 0.50);
        let mut out = vec![0.0f32; nw * nh];
        let mut whose = vec![0u8; nw * nh];
        for (k, s) in at.iter().enumerate() {
            let ms = (self.pos - of[k].at) as f32;
            if ms < 0.0 {
                continue;
            }
            let word = self.faces.word(self.gfx, Face::Heavy, &texts[k]);
            let mid = (nw as f32 / 2.0 + s.x * size, nh as f32 / 2.0 + s.y * size);
            let left = mid.0 - s.wide * size / 2.0;
            let last = of.get(k + 1).is_none_or(|n| n.at > self.pos);
            squares(&word, mid, size, (nw, nh), |x, y| {
                // (from the left, column after column)
                let q = spring((ms - (x as f32 - left).max(0.0) * 7.0) / 260.0).max(0.0);
                // (not sung yet: still a part of the wall)
                if q < 0.02 {
                    return;
                }
                out[y * nw + x] = q * if last { 1.0 + 0.55 * kick } else { 0.72 + 0.25 * kick };
                whose[y * nw + x] = if last { 2 } else { 1 };
            });
        }
        // it is seen from a place that wanders with the beat
        let eye = (self.cx + w * (0.16 * (self.flow * 0.21).sin() + 0.05 * self.sway), self.cy - h * (0.10 + 0.10 * (self.flow * 0.17).cos()));
        let place = |x: f32, y: f32, z: f32| {
            let k = 1.0 + z * 0.062;
            (eye.0 + (self.a.left + x * cell - eye.0) * k, eye.1 + (self.a.top + y * cell - eye.1) * k)
        };
        let gap = 0.09;
        let ring = self.beats.rem_euclid(1.0);
        let (mut shades, mut rows, mut cols): (Vec<Vec<D2D_RECT_F>>, [Vec<[Point; 4]>; 2], [Vec<[Point; 4]>; 2]) = (vec![Vec::new(); 9], Default::default(), Default::default());
        let mut fronts: [Vec<D2D_RECT_F>; 2] = Default::default();
        for y in 0..nh {
            for x in 0..nw {
                let i = y * nw + x;
                let (u, v) = ((x as f32 + 0.5) / nw as f32 - 0.5, (y as f32 + 0.5) / nh as f32 - 0.5);
                if whose[i] == 0 {
                    // the rest of the wall: bars from below, and the ring of the last hit
                    let bar = self.band(u.abs() * 2.0) * (0.75 + 0.35 * dice(x, 7)) * 0.95;
                    let up = (bar - (0.5 - v)).clamp(0.0, 0.16) / 0.16;
                    let r = ((u * w).powi(2) + (v * h).powi(2)).sqrt() / h;
                    let wave = (1.0 - ((r - ring * 1.25) / 0.10).abs()).max(0.0) * (1.0 - ring) * (0.35 + 0.65 * level);
                    let spark = if dice(i, (self.flow * 1.4) as usize) > 0.985 { 0.5 * self.snap + 0.10 } else { 0.0 };
                    let lit = (0.07 + 0.55 * up + 0.75 * wave + spark).min(1.0);
                    let (p, q) = (place(x as f32 + gap, y as f32 + gap, wave * 0.8), place(x as f32 + 1.0 - gap, y as f32 + 1.0 - gap, wave * 0.8));
                    shades[(lit * 8.0).round() as usize].push(D2D_RECT_F { left: p.0, top: p.1, right: q.0, bottom: q.1 });
                    continue;
                }
                let z = out[i];
                if z < 0.02 {
                    continue;
                }
                let k = whose[i] as usize - 1;
                let (x0, y0, x1, y1) = (x as f32 + gap * 0.5, y as f32 + gap * 0.5, x as f32 + 1.0 - gap * 0.5, y as f32 + 1.0 - gap * 0.5);
                let (p, q) = (place(x0, y0, z), place(x1, y1, z));
                fronts[k].push(D2D_RECT_F { left: p.0, top: p.1, right: q.0, bottom: q.1 });
                // (its sides, where no other cube hides them)
                let free = |dx: i32, dy: i32| {
                    let (a, b) = (x as i32 + dx, y as i32 + dy);
                    a < 0 || b < 0 || a >= nw as i32 || b >= nh as i32 || out[b as usize * nw + a as usize] < z * 0.8
                };
                let side = |a: Point, b: Point| [place(a.0, a.1, 0.0), place(b.0, b.1, 0.0), place(b.0, b.1, z), place(a.0, a.1, z)];
                let (mx, my) = (self.a.left + x as f32 * cell, self.a.top + y as f32 * cell);
                if my > eye.1 && free(0, -1) {
                    rows[k].push(side((x0, y0), (x1, y0)));
                } else if my <= eye.1 && free(0, 1) {
                    rows[k].push(side((x0, y1), (x1, y1)));
                }
                if mx > eye.0 && free(-1, 0) {
                    cols[k].push(side((x0, y0), (x0, y1)));
                } else if mx <= eye.0 && free(1, 0) {
                    cols[k].push(side((x1, y0), (x1, y1)));
                }
            }
        }
        for (k, all) in shades.iter().enumerate() {
            let q = k as f32 / 8.0;
            if let Some(b) = self.brush(mix(mix(night, glow, 0.16 + 0.84 * q), far, q * 0.35), 1.0) {
                all.iter().for_each(|r| self.fill(*r, &b));
            }
        }
        // behind the words it is a little darker: they are read first
        self.blob(self.cx, self.cy, w * 0.55, h * 0.48, night, 0.50);
        for k in 0..2 {
            let face = if k == 1 { mix(self.c.pale(1), WHITE, 0.66 + 0.25 * kick) } else { mix(self.c.pale(1), WHITE, 0.22) };
            self.quads(&rows[k], mix(face, glow, 0.62), 1.0);
            self.quads(&cols[k], mix(mix(face, glow, 0.70), night, 0.42), 1.0);
            if let Some(b) = self.brush(face, 1.0) {
                fronts[k].iter().for_each(|r| self.fill(*r, &b));
            }
        }
        self.grain(0.04);
    }

    // ——— 17: a city ———

    /// A city at night whose towers are the music's bars. The words rise behind the roofs, in
    /// front of a big moon that beats.
    pub(super) fn city(&mut self, words: &[Sung], now: usize) {
        let (w, h) = (self.w, self.h);
        let (top, low) = (mix(hsl(self.c.h[0] - 20.0, self.c.s * 0.9, 0.11), BLACK, 0.25), hsl(self.c.h[0] + 6.0, (self.c.s + 0.1).min(1.0), 0.40));
        let ground = self.a.bottom;
        let (kick, level) = (self.kick, self.level);
        let moon = (self.cx + w * 0.10 * (self.flow * 0.07).sin(), self.a.top + h * 0.44);
        let r = h.min(w * 0.7) * (0.335 + 0.030 * kick);
        self.far(|p| {
            if let Some(b) = p.gfx.gradient((0.0, p.a.top), (0.0, p.a.bottom), &[(0.0, col(top, 1.0)), (0.55, col(mix(top, low, 0.45), 1.0)), (1.0, col(low, 1.0))]) {
                p.fill(p.a, &b.into());
            }
            p.blob(moon.0, moon.1, r * (1.9 + 0.35 * kick), r * (1.9 + 0.35 * kick), hsl(p.c.h[1], p.c.s, 0.60), 0.42 + 0.20 * level);
        });
        // stars, brighter with the high notes
        for i in 0..46usize {
            let (x, y) = (self.a.left + w * dice(i, 201), self.a.top + h * 0.6 * dice(i, 202));
            let z = h * (0.0016 + 0.0022 * dice(i, 203));
            if let Some(b) = self.brush(WHITE, (0.20 + 0.25 * (self.t * 1.3 + i as f32).sin() + 0.8 * self.bands[4] * dice(i, 204)).clamp(0.05, 0.95)) {
                self.fill(rect(x - z, y - z, z * 2.0, z * 2.0), &b);
            }
        }
        let disc = hsl(self.c.h[1], self.c.s * 0.9, 0.46);
        if let Some(b) = self.gfx.gradient((0.0, moon.1 - r), (0.0, moon.1 + r), &[(0.0, col(mix(disc, WHITE, 0.20), 1.0)), (1.0, col(mix(disc, low, 0.55), 1.0))]) {
            unsafe { self.dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: moon.0, Y: moon.1 }, radiusX: r, radiusY: r }, &b) };
        }
        // three rows of towers, the nearest last; the words stand before the nearest
        for layer in 0..3usize {
            if layer == 2 {
                self.over_roofs(words, now);
            }
            let k = layer as f32 / 2.0;
            let n = [30usize, 22, 15][layer];
            let run = self.flow * [0.004, 0.009, 0.016][layer];
            let step = w * 1.16 / n as f32;
            let body = mix(mix(low, top, 0.35 + 0.35 * k), BLACK, 0.20 + 0.52 * k);
            let lamp = mix(hsl(self.c.h[2], (self.c.s + 0.2).min(1.0), 0.70), WHITE, 0.25);
            let (mut towers, mut on, mut off): (Vec<D2D_RECT_F>, Vec<D2D_RECT_F>, Vec<D2D_RECT_F>) = Default::default();
            for i in 0..n + 1 {
                // (they pass by slowly: a tower that leaves on the left is another one on the right)
                let go = i as f32 + run * n as f32;
                let id = go.floor() as usize;
                let x = self.a.left - w * 0.08 + (i as f32 - (run * n as f32).fract()) * step;
                let own = dice(id + layer * 97, 211);
                let mid = ((x + step / 2.0 - self.cx) / w).abs() * 2.0;
                let loud = self.band(mid * 0.9 + 0.2 * own - 0.1);
                let tall = h * ([0.30, 0.22, 0.11][layer] + [0.10, 0.10, 0.07][layer] * own + [0.26, 0.24, 0.16][layer] * loud);
                let r = rect(x, ground - tall, step * (0.80 + 0.17 * dice(id, 212)), tall + h * 0.05);
                towers.push(r);
                if own > 0.62 {
                    // an aerial
                    towers.push(rect((r.left + r.right) / 2.0 - h * 0.0015, r.top - h * 0.045 * own, h * 0.003, h * 0.05));
                }
                if layer == 0 {
                    continue;
                }
                // its windows: more are lit where it is loud
                let pane = h * [0.0, 0.0095, 0.0135][layer];
                let across = (((r.right - r.left) / (pane * 2.1)) as usize).max(1);
                let pad = ((r.right - r.left) - across as f32 * pane * 2.1 + pane * 1.1) / 2.0;
                for row in 0..((tall / (pane * 2.4)) as usize) {
                    let y = r.top + pane * (1.2 + row as f32 * 2.4);
                    for c in 0..across {
                        let z = dice(id * 131 + row * 17 + c, 213 + layer);
                        let q = rect(r.left + pad + c as f32 * pane * 2.1, y, pane, pane * 1.25);
                        if z < 0.16 + 0.45 * loud + 0.20 * self.snap { on.push(q) } else if z < 0.75 { off.push(q) }
                    }
                }
            }
            for (all, c) in [(&towers, body), (&off, mix(body, lamp, 0.13)), (&on, mix(body, lamp, 0.55 + 0.35 * k))] {
                if let Some(b) = self.brush(c, 1.0) {
                    all.iter().for_each(|r| self.fill(*r, &b));
                }
            }
        }
        self.grain(0.05);
    }

    /// The words over the city: each rises from behind the roofs.
    fn over_roofs(&mut self, words: &[Sung], now: usize) {
        let (w, h) = (self.w, self.h);
        let of: Vec<&Sung> = words.iter().filter(|x| x.group == words[now].group).collect();
        let texts: Vec<String> = of.iter().map(|x| trimmed(x).to_uppercase()).collect();
        let wide: Vec<f32> = texts.iter().map(|x| self.wide(Face::Heavy, x)).collect();
        let (size, at) = stand(&wide, w * 0.86, h * 0.52, 2, 0.96);
        let size = size.min(h * 0.36) * (1.0 + 0.030 * self.kick);
        let cy = self.a.top + h * 0.44;
        for (k, s) in at.iter().enumerate() {
            let ms = (self.pos - of[k].at) as f32;
            if ms < 0.0 {
                continue;
            }
            let last = of.get(k + 1).is_none_or(|n| n.at > self.pos);
            let word = self.faces.word(self.gfx, Face::Heavy, &texts[k]);
            let n = word.letters.len().max(1);
            let (x, y) = (self.cx + s.x * size, cy + s.y * size);
            // letter by letter, and each hops a little with its own part of the music
            let hop: Vec<f32> = (0..n)
                .map(|i| {
                    let come = 1.0 - spring((ms - i as f32 * (240.0 / n as f32).min(45.0)) / 340.0);
                    come * h.min(w * 0.7) * 0.55 - self.band(i as f32 / n as f32) * size * if last { 0.10 } else { 0.04 }
                })
                .collect();
            let my = -word.cap / 2.0;
            let mut all: Vec<ID2D1PathGeometry1> = Vec::new();
            for (i, (lx, l)) in word.letters.iter().enumerate() {
                let one = Word { letters: vec![(0.0, l.clone())], wide: l.wide, cap: word.cap };
                all.extend(self.outline(&one, |u, v| (x + (lx + u - word.wide / 2.0) * size, y + (v - my) * size + hop[i]), |_| 1.0, false));
            }
            let c = if last { mix(self.c.pale(1), WHITE, 0.80) } else { mix(self.c.pale(1), WHITE, 0.45) };
            let deep = self.c.deep(0);
            if let (Some(back), Some(b)) = (self.brush(mix(deep, BLACK, 0.45), 1.0), self.brush(c, 1.0)) {
                all.iter().for_each(|g| self.put_fat(g, &back, size * 0.014, size * 0.030, size * 0.05));
                all.iter().for_each(|g| self.put(g, &b, 0.0, 0.0));
            }
        }
    }

    // ——— 18: cut out of paper ———

    /// Every letter is cut out of coloured paper and glued on by hand: it moves in small jumps,
    /// as if filmed picture by picture, and hops with the beat.
    pub(super) fn cutout(&mut self, words: &[Sung], now: usize) {
        let (w, h) = (self.w, self.h);
        let paper = mix(hsl(self.c.h[0], self.c.s * 0.45, 0.90), WHITE, 0.25);
        if let Some(b) = self.brush(paper, 1.0) {
            self.fill(self.a, &b);
        }
        // (eight pictures a second)
        let shot = (self.t * 8.0) as usize;
        let colours = [self.c.vivid(0), self.c.vivid(1), self.c.vivid(2), self.c.deep(0), self.c.pale(1), WHITE];
        // torn sheets lie around, pushed by the music
        for i in 0..7usize {
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            let at = (self.cx + side * w * (0.36 + 0.14 * dice(i, 231)), self.a.top + h * (0.02 + 0.96 * (i as f32 + 0.5) / 7.0));
            let push = self.band(i as f32 / 6.0);
            let (rx, ry) = (w * (0.10 + 0.10 * dice(i, 232)) * (0.85 + 0.45 * push), h * (0.08 + 0.12 * dice(i, 233)) * (0.85 + 0.45 * push));
            let turn = (dice(i, 234) - 0.5) * 1.6 + 0.10 * side * self.sway;
            self.sheet(at, (rx, ry), turn, i * 31 + shot / 4, mix(colours[(i + self.cut.pick(21, 3)) % 3], paper, 0.30), 0.07);
        }
        let of: Vec<&Sung> = words.iter().filter(|x| x.group == words[now].group).collect();
        let texts: Vec<Vec<char>> = of.iter().map(|x| trimmed(x).chars().filter(|c| !c.is_whitespace()).collect()).collect();
        // (every letter has a square of its own)
        const EACH: f32 = 0.78;
        let wide: Vec<f32> = texts.iter().map(|x| x.len() as f32 * EACH).collect();
        let (size, at) = stand(&wide, w * 0.86, h * 0.74, 3, 1.16);
        let size = size.min(h * 0.40);
        for (k, s) in at.iter().enumerate() {
            let ms = (self.pos - of[k].at) as f32;
            let last = of.get(k + 1).is_none_or(|n| n.at > self.pos);
            let n = texts[k].len();
            for (i, c) in texts[k].iter().enumerate() {
                let q = (ms - i as f32 * (260.0 / n as f32).min(60.0)) / 200.0;
                if q <= 0.0 {
                    continue;
                }
                let id = (words[now].group * 53 + k * 17 + i) % 100_000;
                // (in jumps too)
                let q = ((q * 4.0).ceil() / 4.0).min(1.0);
                let hop = if (i + self.beats as usize) % 2 == 0 { self.kick } else { 0.35 * self.snap };
                let jig = |z: usize| dice(id + shot / 2, z) - 0.5;
                let (x, y) = (
                    self.cx + (s.x + (i as f32 + 0.5) * EACH - s.wide / 2.0) * size + jig(241) * size * 0.022,
                    self.cy + s.y * size + (dice(id, 242) - 0.5) * size * 0.14 - hop * size * if last { 0.16 } else { 0.07 } - (1.0 - q) * h.min(w) * 0.30,
                );
                let turn = (dice(id, 243) - 0.5) * 0.36 + jig(244) * 0.05 + (1.0 - q) * 0.8;
                let sheet = colours[(dice(id, 245) * 6.0) as usize % 6];
                let ink = if contrast(sheet, WHITE) > contrast(sheet, (0.06, 0.05, 0.08)) { WHITE } else { (0.06, 0.05, 0.08) };
                let half = size * (0.40 + 0.05 * dice(id, 246));
                self.sheet((x + size * 0.018, y + size * 0.030), (half, half * 1.16), turn, id, mix(paper, BLACK, 0.45), 0.10);
                self.sheet((x, y), (half, half * 1.16), turn, id, sheet, 0.10);
                let face = if dice(id, 247) < 0.62 { Face::Heavy } else { Face::Serif };
                let small = dice(id, 248) < 0.35;
                let text: String = if small { c.to_lowercase().collect() } else { c.to_uppercase().collect() };
                let z = (size * 0.86).min(half * 1.62 / self.wide(face, &text).max(0.3));
                self.flat(face, &text, x, y + if small { -z * 0.06 } else { 0.0 }, z, turn, 0.0, ink, 1.0, |_| 1.0);
            }
        }
        self.grain(0.09);
    }

    /// A piece of paper cut (or torn: `rough`) by hand.
    fn sheet(&self, (x, y): Point, (rx, ry): Point, turn: f32, seed: usize, c: Rgb, rough: f32) {
        let (sn, cs) = turn.sin_cos();
        let mut pts: Vec<Point> = Vec::with_capacity(16);
        for (k, (a, b)) in [((-1.0, -1.0), (1.0, -1.0)), ((1.0, -1.0), (1.0, 1.0)), ((1.0, 1.0), (-1.0, 1.0)), ((-1.0, 1.0), (-1.0, -1.0))].into_iter().enumerate() {
            for j in 0..3usize {
                let u = j as f32 / 3.0;
                let off = |z: usize| (dice(seed + k * 5 + j, 251 + z) - 0.5) * rough * 2.0;
                let (px, py) = ((a.0 + (b.0 - a.0) * u + off(0)) * rx, (a.1 + (b.1 - a.1) * u + off(1)) * ry);
                pts.push((x + px * cs - py * sn, y + px * sn + py * cs));
            }
        }
        self.polygon(&pts, c, 1.0);
    }

    // ——— 19: an echo ———

    /// One word at a time, as wide as the screen, again and again above and below: every row is
    /// as tall as its part of the music is loud.
    pub(super) fn echo(&mut self, words: &[Sung], now: usize) {
        let (w, h) = (self.w, self.h);
        let back = mix(hsl(self.c.h[0], (self.c.s + 0.1).min(1.0), 0.20), BLACK, 0.30);
        let other = hsl(self.c.h[2], (self.c.s + 0.1).min(1.0), 0.30);
        self.far(|p| {
            if let Some(b) = p.gfx.gradient((p.a.left, p.a.top), (p.a.right, p.a.bottom), &[(0.0, col(back, 1.0)), (1.0, col(mix(back, other, 0.75), 1.0))]) {
                p.fill(p.a, &b.into());
            }
            p.blob(p.cx, p.cy, w * 0.6, h * 0.6, hsl(p.c.h[0], p.c.s, 0.42), 0.35 + 0.30 * p.kick);
        });
        let text = trimmed(&words[now]).to_uppercase();
        let word = self.faces.word(self.gfx, Face::Heavy, &text);
        if word.letters.is_empty() {
            return;
        }
        let e = ease((self.pos - words[now].at) as f32 / 260.0);
        const ROWS: usize = 9;
        // the middle row is the word; the others share what is left
        let share: Vec<f32> = (0..ROWS)
            .map(|i| {
                let d = i.abs_diff(ROWS / 2);
                if d == 0 { 2.9 + 0.9 * self.kick } else { (0.16 + 1.25 * self.band((d - 1) as f32 / 3.0)) * (1.0 - 0.10 * d as f32) }
            })
            .collect();
        let gap = h * 0.012;
        let sum: f32 = share.iter().sum();
        // (short words are not pulled out of shape: they stand several times in a row)
        let mid_tall = share[ROWS / 2] / sum * (h * 0.94 - gap * (ROWS - 1) as f32);
        let natural = word.wide / word.cap * mid_tall;
        let times = ((w * 0.93 / (natural * 1.7)).floor() as usize).clamp(1, 3);
        let one = (w * 0.93 - (times - 1) as f32 * w * 0.03) / times as f32;
        let mut y = self.a.top + h * 0.03;
        for (i, part) in share.iter().enumerate() {
            let tall = part / sum * (h * 0.94 - gap * (ROWS - 1) as f32);
            let d = i.abs_diff(ROWS / 2) as f32;
            let above = if i < ROWS / 2 { -1.0 } else { 1.0 };
            // they come from the middle, one after the other, and slide against each other
            let come = ease((self.pos - words[now].at) as f32 / 260.0 - d * 0.22);
            let slide = if d > 0.0 { above * (self.sway * w * 0.010 * d + (1.0 - come) * w * 0.10) * if i % 2 == 0 { 1.0 } else { -1.0 } } else { 0.0 };
            let c = if d == 0.0 { mix(self.c.pale(1), WHITE, 0.85) } else { mix(hsl(self.c.h[(d as usize) % 3], (self.c.s + 0.2).min(1.0), 0.62), back, 0.12 * d) };
            for n in 0..times {
                let middle = n * 2 + 1 == times;
                let left = self.a.left + w * 0.035 + n as f32 * (one + w * 0.03) + slide;
                let grow = if d == 0.0 { 0.55 + 0.45 * spring(e) } else { come };
                if grow < 0.03 || tall < 0.8 {
                    continue;
                }
                let my = y + tall / 2.0;
                let g = self.outline(&word, |u, v| (left + u / word.wide * one, my + (v / word.cap + 0.5) * tall * grow), |_| 1.0, false);
                let Some(g) = g else { continue };
                // (next to the word itself, its copies are only an edge)
                if d == 0.0 && times > 1 && !middle && !(times == 2 && n == 0) {
                    if let Some(b) = self.brush(c, 0.75) {
                        unsafe { self.dc.DrawGeometry(&g, &b, (h * 0.004).max(1.2), self.gfx.round_stroke()) };
                    }
                } else if let Some(b) = self.brush(c, if d == 0.0 { 1.0 } else { (0.95 - 0.13 * d) * come }) {
                    self.put(&g, &b, 0.0, 0.0);
                }
            }
            y += tall + gap;
        }
        self.grain(0.05);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_letter_becomes_squares() {
        // a square with a hole, one em wide
        let ring = |a: f32, b: f32, back: bool| {
            let mut v = vec![(a, -b), (b, -b), (b, -a), (a, -a)];
            if back {
                v.reverse();
            }
            v
        };
        let word = Word { letters: vec![(0.0, Rc::new(Letter { lines: vec![ring(0.0, 1.0, false), ring(0.3, 0.7, true)], wide: 1.0 }))], wide: 1.0, cap: 1.0 };
        let mut on = std::collections::HashSet::new();
        squares(&word, (10.0, 10.0), 10.0, (20, 20), |x, y| {
            on.insert((x, y));
        });
        assert_eq!(on.len(), 100 - 16);
        assert!(on.contains(&(5, 5)) && on.contains(&(14, 14)) && !on.contains(&(10, 10)) && !on.contains(&(4, 5)));
    }
}
