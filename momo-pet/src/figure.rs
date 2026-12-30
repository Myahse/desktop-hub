//! The pet's body: a small 3D figure (art/model/character.py) drawn live into the window's pixels.
//! Plain CPU, no graphics card: a skeleton of pivots, four bones to a place, one soft light worked
//! out per place, twice the size and then halved for smooth edges.

use crate::draw::Canvas;

type V = [f32; 3];

pub struct Bone {
    pub name: String,
    parent: Option<usize>,
    pub pivot: V,
}

struct Place {
    p: V,
    n: V,
    c: [f32; 4],
    /// its own colour, and what that is for (character.py), so it can be painted anew
    own: [u8; 3],
    kind: u8,
    shine: f32,
    b: [u8; 4],
    w: [f32; 4],
}

struct Part {
    name: String,
    /// painted on: seen from both sides, may be see-through
    flat: bool,
    v: Vec<Place>,
    f: Vec<[u16; 3]>,
}

/// How a bone is turned (about its pivot: x nods, y turns, z tilts), moved and sized.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Joint {
    pub rot: V,
    pub loc: V,
    pub size: V,
}

impl Default for Joint {
    fn default() -> Self {
        Joint { rot: [0.0; 3], loc: [0.0; 3], size: [1.0; 3] }
    }
}

#[derive(Clone, Copy)]
struct Turn {
    m: [V; 3],
    t: V,
}

impl Turn {
    const NONE: Turn = Turn { m: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], t: [0.0; 3] };

    fn dir(&self, v: V) -> V {
        let m = &self.m;
        [m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2], m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2], m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2]]
    }

    fn at(&self, v: V) -> V {
        let d = self.dir(v);
        [d[0] + self.t[0], d[1] + self.t[1], d[2] + self.t[2]]
    }

    fn of(j: &Joint, pivot: V) -> Turn {
        let ((sx, cx), (sy, cy), (sz, cz)) = (j.rot[0].sin_cos(), j.rot[1].sin_cos(), j.rot[2].sin_cos());
        // y after x after z
        let r = [
            [cy * cz + sy * sx * sz, -cy * sz + sy * sx * cz, sy * cx],
            [cx * sz, cx * cz, -sx],
            [-sy * cz + cy * sx * sz, sy * sz + cy * sx * cz, cy * cx],
        ];
        let mut a = Turn { m: r, t: [0.0; 3] };
        for row in &mut a.m {
            for (v, s) in row.iter_mut().zip(j.size) {
                *v *= s;
            }
        }
        let d = a.dir(pivot);
        for i in 0..3 {
            a.t[i] = pivot[i] + j.loc[i] - d[i];
        }
        a
    }

    fn then(&self, o: &Turn) -> Turn {
        let mut m = [[0.0; 3]; 3];
        for (i, row) in m.iter_mut().enumerate() {
            for (k, v) in row.iter_mut().enumerate() {
                *v = (0..3).map(|j| self.m[i][j] * o.m[j][k]).sum();
            }
        }
        Turn { m, t: self.at(o.t) }
    }
}

/// Where and how big it is drawn.
pub struct Shot<'a> {
    pub joints: &'a [Joint],
    /// how far each eyelid is down, 0..1
    pub lids: [f32; 2],
    /// the things worn or held now ("+hat")
    pub with: &'a [&'static str],
    /// the figure's point that lies at `at` on the canvas
    pub pivot: (f32, f32),
    pub at: (f32, f32),
    pub px: f32,
    /// turned on the screen, clockwise
    pub roll: f32,
}

/// the eyes' middle and half height (as in character.py), for the lids that cut them
const EYE: (f32, f32) = (0.06, 0.225);
pub const FEET: f32 = -2.2;
/// the top of the hood
pub const TOP: f32 = 1.72;
const FAR: f32 = 13.0;

pub struct Figure {
    pub bones: Vec<Bone>,
    parts: Vec<Part>,
    eyes: [usize; 2],
    turns: Vec<Turn>,
    // one place on the picture: x, y, depth and its lit colour
    seen: Vec<[f32; 7]>,
    col: Vec<[f32; 4]>,
    depth: Vec<f32>,
}

struct Bytes<'a>(&'a [u8]);
impl Bytes<'_> {
    fn take<const N: usize>(&mut self) -> [u8; N] {
        let (a, b) = self.0.split_at(N);
        self.0 = b;
        a.try_into().unwrap()
    }
    fn u8(&mut self) -> u8 {
        self.take::<1>()[0]
    }
    fn f32(&mut self) -> f32 {
        f32::from_le_bytes(self.take())
    }
    fn u16(&mut self) -> u16 {
        u16::from_le_bytes(self.take())
    }
    fn name(&mut self) -> String {
        let n = self.u8() as usize;
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        String::from_utf8_lossy(a).into_owned()
    }
}

impl Figure {
    pub fn load() -> Figure {
        let mut b = Bytes(&include_bytes!("../art/model/figure.bin")[4..]);
        let bones: Vec<Bone> = (0..b.u8())
            .map(|_| {
                let parent = b.u8();
                let pivot = [b.f32(), b.f32(), b.f32()];
                let _tip = [b.f32(), b.f32(), b.f32()];
                Bone { parent: (parent != 255).then_some(parent as usize), pivot, name: b.name() }
            })
            .collect();
        let parts = (0..b.u8())
            .map(|_| {
                let (name, flat) = (b.name(), b.u8() != 0);
                let (nv, nf) = (b.u16(), u32::from_le_bytes(b.take()));
                let v = (0..nv)
                    .map(|_| {
                        let p = [0; 3].map(|_: i32| i16::from_le_bytes(b.take()) as f32 / 8192.0);
                        let n = [0; 3].map(|_: i32| b.u8() as i8 as f32 / 127.0);
                        let c = [0; 4].map(|_: i32| b.u8());
                        Place { p, n, c: c.map(|x| x as f32 / 255.0), own: [c[0], c[1], c[2]], shine: b.u8() as f32 / 255.0, kind: b.u8(), b: b.take(), w: b.take::<4>().map(|w| w as f32 / 255.0) }
                    })
                    .collect();
                Part { name, flat, v, f: (0..nf).map(|_| [b.u16(), b.u16(), b.u16()]).collect() }
            })
            .collect();
        let find = |n: &str| bones.iter().position(|b| b.name == n).unwrap_or(0);
        let eyes = [find("eye.L"), find("eye.R")];
        Figure { turns: vec![Turn::NONE; bones.len()], bones, parts, eyes, seen: vec![], col: vec![], depth: vec![] }
    }

    #[cfg(test)]
    pub fn has(&self, part: &str) -> bool {
        self.parts.iter().any(|p| p.name == part)
    }

    /// Other colours: for each kind of colour what it was made in, and what it becomes. Light and
    /// shade stay where they are painted.
    pub fn paint(&mut self, to: &[Option<(u32, u32)>; 7]) {
        let rgb = |c: u32| [c >> 16 & 255, c >> 8 & 255, c & 255].map(|v| v as f32 / 255.0);
        let light = |c: [f32; 3]| 0.30 * c[0] + 0.59 * c[1] + 0.11 * c[2];
        for v in self.parts.iter_mut().flat_map(|p| &mut p.v) {
            let own = v.own.map(|x| x as f32 / 255.0);
            let new = match to.get(v.kind as usize).copied().flatten() {
                None => own,
                Some((was, is)) => {
                    let (base, is) = (light(rgb(was)), rgb(is));
                    let l = light(own);
                    if l <= base {
                        is.map(|c| c * (l / base).powf(0.9))
                    } else {
                        let up = ((l - base) / (1.0 - base).max(0.05)).min(1.0);
                        is.map(|c| c + (1.0 - c) * up)
                    }
                }
            };
            v.c[..3].copy_from_slice(&new);
        }
    }

    pub fn bone(&self, name: &str) -> usize {
        self.bones.iter().position(|b| b.name == name).unwrap_or_else(|| panic!("no bone {name}"))
    }

    /// Where a point fixed to a bone was last drawn, on the canvas.
    pub fn spot(&self, bone: usize, p: V, s: &Shot) -> (f32, f32) {
        let q = project(self.turns[bone].at(p), s);
        (q.0, q.1)
    }

    pub fn draw(&mut self, s: &Shot, canvas: &mut Canvas) {
        for (i, b) in self.bones.iter().enumerate() {
            let own = Turn::of(&s.joints[i], b.pivot);
            self.turns[i] = match b.parent {
                Some(p) => self.turns[p].then(&own),
                None => own,
            };
        }
        // the part of the canvas it can reach, twice the size
        let reach = 3.6 * s.px;
        let mid = (s.at.0 + s.pivot.1 * s.px * -s.roll.sin(), s.at.1 + s.pivot.1 * s.px * s.roll.cos());
        let x0 = (mid.0 - reach).floor().clamp(0.0, canvas.w as f32) as usize;
        let x1 = (mid.0 + reach).ceil().clamp(0.0, canvas.w as f32) as usize;
        let y0 = (mid.1 - reach).floor().clamp(0.0, canvas.h as f32) as usize;
        let y1 = (mid.1 + reach).ceil().clamp(0.0, canvas.h as f32) as usize;
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let (w, h) = ((x1 - x0) * 2, (y1 - y0) * 2);
        self.depth.clear();
        self.depth.resize(w * h, f32::MIN);
        self.col.resize(w * h, [0.0; 4]);
        let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
        let parts = std::mem::take(&mut self.parts);
        for part in &parts {
            if part.name.starts_with('+') && !s.with.contains(&part.name.as_str()) {
                continue;
            }
            self.seen.clear();
            for v in &part.v {
                let mut p = v.p;
                if part.flat {
                    for k in 0..2 {
                        if v.b[0] as usize == self.eyes[k] {
                            p[1] = p[1].min(EYE.0 + EYE.1 - s.lids[k] * 2.0 * EYE.1 + 0.02);
                        }
                    }
                }
                let (mut q, mut n) = ([0.0; 3], [0.0; 3]);
                for (b, w) in v.b.iter().zip(v.w) {
                    if w > 0.0 {
                        let t = &self.turns[*b as usize];
                        let (a, d) = (t.at(p), t.dir(v.n));
                        for i in 0..3 {
                            q[i] += a[i] * w;
                            n[i] += d[i] * w;
                        }
                    }
                }
                let (x, y, z) = project(q, s);
                let mut c = lit(v, n);
                if part.flat {
                    // (the face keeps its own colours)
                    for i in 0..3 {
                        c[i] = c[i] * 0.2 + v.c[i] * 0.8;
                    }
                }
                low = [low[0].min(x), low[1].min(y)];
                high = [high[0].max(x), high[1].max(y)];
                self.seen.push([(x - x0 as f32) * 2.0, (y - y0 as f32) * 2.0, z, c[0], c[1], c[2], v.c[3]]);
            }
            for f in &part.f {
                let [a, b, c] = f.map(|i| &self.seen[i as usize]);
                let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
                // (the picture's y goes down: a face turned to you runs the other way round)
                if area < -1e-4 || part.flat && area > 1e-4 {
                    fill([a, b, c], area, part.flat, w, h, &mut self.depth, &mut self.col);
                }
            }
        }
        self.parts = parts;
        // (only as much of it as he takes)
        let from = [((low[0] - x0 as f32).max(0.0) as usize).min(w / 2), ((low[1] - y0 as f32).max(0.0) as usize).min(h / 2)];
        let to = [((high[0] - x0 as f32).max(0.0) as usize + 1).min(w / 2), ((high[1] - y0 as f32).max(0.0) as usize + 1).min(h / 2)];
        self.edges(w, h, from, to);
        for y in from[1]..to[1] {
            for x in from[0]..to[0] {
                let i = y * 2 * w + x * 2;
                let (mut c, mut n) = ([0.0f32; 3], 0u32);
                for k in [i, i + 1, i + w, i + w + 1] {
                    if self.depth[k] > f32::MIN {
                        n += 1;
                        for (a, b) in c.iter_mut().zip(self.col[k]) {
                            *a += b;
                        }
                    }
                }
                if n > 0 {
                    let a = n * 255 / 4;
                    let v = c.map(|c| ((c * 63.75 + 0.5).max(0.0) as u32).min(a));
                    let d = &mut canvas.px[(y + y0) * canvas.w + x + x0];
                    *d = crate::draw::over(a << 24 | v[0] << 16 | v[1] << 8 | v[2], *d);
                }
            }
        }

    }

    /// A thin darker line around it, and a fainter one where one part passes in front of another:
    /// it stays readable on any wallpaper.
    fn edges(&mut self, w: usize, h: usize, from: [usize; 2], to: [usize; 2]) {
        for y in (from[1] * 2).max(1)..(to[1] * 2).min(h - 1) {
            for x in (from[0] * 2).max(1)..(to[0] * 2).min(w - 1) {
                let i = y * w + x;
                let d = self.depth[i];
                if d == f32::MIN {
                    continue;
                }
                let near = [self.depth[i - 1], self.depth[i + 1], self.depth[i - w], self.depth[i + w]];
                let k = if near.contains(&f32::MIN) {
                    0.42
                } else if near.iter().any(|n| d - n > 0.16) {
                    0.72
                } else {
                    continue;
                };
                let c = &mut self.col[i];
                *c = [c[0] * k, c[1] * k * 0.94, c[2] * k, 1.0];
            }
        }
    }
}

fn project(p: V, s: &Shot) -> (f32, f32, f32) {
    // seen from a little above
    let (sn, cs) = 0.10f32.sin_cos();
    let (y, z) = (p[1] - FEET, p[2]);
    let (y, z) = (FEET + y * cs - z * sn, y * sn + z * cs);
    let k = FAR / (FAR - z) * s.px;
    let (x, y) = (p[0] * k - s.pivot.0 * s.px, -((y - 0.2) * k + (0.2 - s.pivot.1) * s.px));
    let (sn, cs) = s.roll.sin_cos();
    (s.at.0 + x * cs - y * sn, s.at.1 + x * sn + y * cs, z)
}

/// A warm light from the upper left, a plum shade on the other side, a cool glow along the edge.
fn lit(v: &Place, n: V) -> V {
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-6);
    let n = n.map(|a| a / len);
    let d = n[0] * -0.42 + n[1] * 0.62 + n[2] * 0.66;
    let t = ((d + 0.45) / 1.15).clamp(0.0, 1.0);
    let t = t * t * (3.0 - 2.0 * t);
    let rim = (1.0 - n[2].max(0.0)).powi(3) * (0.35 + 0.65 * n[1].max(0.0)) * 0.22;
    let hot = (n[0] * -0.25 + n[1] * 0.42 + n[2] * 0.87).max(0.0);
    let shine = hot.powi(24) * v.shine * 0.42;
    let (dark, light) = ([0.60, 0.50, 0.68], [1.10, 1.06, 1.01]);
    let glow = [0.80, 0.72, 1.0];
    let mut c = [0.0; 3];
    for i in 0..3 {
        c[i] = (v.c[i] * (dark[i] + (light[i] - dark[i]) * t) + glow[i] * rim + shine).min(1.0);
    }
    c
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn fill(t: [&[f32; 7]; 3], area: f32, flat: bool, w: usize, h: usize, depth: &mut [f32], col: &mut [[f32; 4]]) {
    let [a, b, c] = t;
    let lo = |i: usize| a[i].min(b[i]).min(c[i]);
    let hi = |i: usize| a[i].max(b[i]).max(c[i]);
    let (x0, x1) = ((lo(0) - 0.5).ceil().max(0.0) as usize, (hi(0) - 0.5).floor().min(w as f32 - 1.0));
    let (y0, y1) = ((lo(1) - 0.5).ceil().max(0.0) as usize, (hi(1) - 0.5).floor().min(h as f32 - 1.0));
    if x1 < x0 as f32 || y1 < y0 as f32 {
        return;
    }
    let k = 1.0 / area;
    let (dx1, dy1) = ((c[1] - a[1]) * k, -(c[0] - a[0]) * k);
    let (dx2, dy2) = (-(b[1] - a[1]) * k, (b[0] - a[0]) * k);
    let by = [dx1, dx2, -dx1 - dx2].map(|d| -1.0 / d);
    let lift = if flat { 0.07 } else { 0.0 }; // (what is painted on never sinks into the skin)
    let (ab, ac): ([f32; 3], [f32; 3]) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
    let dz = ab[2] * dx1 + ac[2] * dx2;
    let ink = |t: &[f32; 7]| [t[3], t[4], t[5], t[6]];
    let (ia, ib, ic) = (ink(a), ink(b), ink(c));
    let dc: [f32; 4] = std::array::from_fn(|j| (ib[j] - ia[j]) * dx1 + (ic[j] - ia[j]) * dx2);
    let px = 0.5 - a[0];
    for y in y0..=y1 as usize {
        let py = y as f32 + 0.5 - a[1];
        // u, v and 1 - u - v along this row; where all three are positive
        let (u, v) = (px * dx1 + py * dy1 + 1e-4, px * dx2 + py * dy2 + 1e-4);
        let (mut l, mut r) = (x0 as f32, x1);
        for (at, d, by) in [(u, dx1, by[0]), (v, dx2, by[1]), (1.0002 - u - v, -dx1 - dx2, by[2])] {
            if d > 0.0 {
                l = l.max(at * by);
            } else if d < 0.0 {
                r = r.min(at * by);
            } else if at < 0.0 {
                r = -1.0;
            }
        }
        if r < l {
            continue;
        }
        let first = l as usize + (l > l as usize as f32) as usize;
        let last = r as usize;
        if first > last {
            continue;
        }
        let (u, v) = (u + first as f32 * dx1, v + first as f32 * dx2);
        let mut z = a[2] + ab[2] * u + ac[2] * v + lift;
        let mut ink: [f32; 4] = std::array::from_fn(|j| ia[j] + (ib[j] - ia[j]) * u + (ic[j] - ia[j]) * v);
        let row = y * w;
        let (deep, paint) = (&mut depth[row + first..=row + last], &mut col[row + first..=row + last]);
        for (d, p) in deep.iter_mut().zip(paint) {
            if z > *d {
                if flat {
                    for j in 0..3 {
                        p[j] += (ink[j] - p[j]) * ink[3];
                    }
                } else {
                    *d = z;
                    *p = ink;
                }
            }
            z += dz;
            for j in 0..4 {
                ink[j] += dc[j];
            }
        }
    }
}
