//! The pet's body: a 3D figure (art/meshy, written by tools/to_app.py) drawn live into the window's pixels,
//! and his filmed moves.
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
    /// its own colour, and what that is for (0 stays, 1 hoodie, 4 eyes, 6 trim), so it can be painted anew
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
    /// where it lies in the file, and how many places and faces
    from: usize,
    many: (usize, usize),
    /// only there while it is worn or held (most of his wardrobe never is)
    v: Vec<Place>,
    f: Vec<[u16; 3]>,
}

const FILE: &[u8] = include_bytes!("../art/model/figure.bin");
/// bytes a place and a face take in the file
const PLACE: usize = 23;
const FACE: usize = 6;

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

/// A bone's turn, size and place, as from the bone it hangs on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Turn {
    pub m: [V; 3],
    pub t: V,
}

/// One filmed move: where it lies in the file.
struct Clip {
    name: String,
    from: usize,
    many: usize,
}

impl Turn {
    pub const NONE: Turn = Turn { m: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], t: [0.0; 3] };

    pub fn dir(&self, v: V) -> V {
        let m = &self.m;
        [m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2], m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2], m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2]]
    }

    pub fn at(&self, v: V) -> V {
        let d = self.dir(v);
        [d[0] + self.t[0], d[1] + self.t[1], d[2] + self.t[2]]
    }

    pub fn of(j: &Joint, pivot: V) -> Turn {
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

    pub fn then(&self, o: &Turn) -> Turn {
        let mut m = [[0.0; 3]; 3];
        for (i, row) in m.iter_mut().enumerate() {
            for (k, v) in row.iter_mut().enumerate() {
                *v = (0..3).map(|j| self.m[i][j] * o.m[j][k]).sum();
            }
        }
        Turn { m, t: self.at(o.t) }
    }

    /// What undoes it.
    pub fn back(&self) -> Turn {
        let m = &self.m;
        let c = |a: usize, b: usize, i: usize, j: usize| m[a][i] * m[b][j] - m[a][j] * m[b][i];
        let d = m[0][0] * c(1, 2, 1, 2) - m[0][1] * c(1, 2, 0, 2) + m[0][2] * c(1, 2, 0, 1);
        let k = if d.abs() < 1e-9 { 0.0 } else { 1.0 / d };
        let n = [
            [c(1, 2, 1, 2) * k, -c(0, 2, 1, 2) * k, c(0, 1, 1, 2) * k],
            [-c(1, 2, 0, 2) * k, c(0, 2, 0, 2) * k, -c(0, 1, 0, 2) * k],
            [c(1, 2, 0, 1) * k, -c(0, 2, 0, 1) * k, c(0, 1, 0, 1) * k],
        ];
        let b = Turn { m: n, t: [0.0; 3] };
        Turn { m: n, t: b.dir(self.t).map(|x| -x) }
    }

    /// On the way to another. (Its sizes are kept, so nothing gets thin halfway.)
    pub fn to(&self, o: &Turn, k: f32) -> Turn {
        let l = |a: f32, b: f32| a + (b - a) * k;
        let mut r = Turn { m: std::array::from_fn(|i| std::array::from_fn(|j| l(self.m[i][j], o.m[i][j]))), t: std::array::from_fn(|i| l(self.t[i], o.t[i])) };
        for j in 0..3 {
            let long = |m: &[V; 3]| (m[0][j] * m[0][j] + m[1][j] * m[1][j] + m[2][j] * m[2][j]).sqrt();
            let (want, is) = (l(long(&self.m), long(&o.m)), long(&r.m));
            if is > 0.05 {
                for row in &mut r.m {
                    row[j] *= want / is;
                }
            }
        }
        r
    }

    /// On the way to another, turning about this point: a joint stays in its socket.
    pub fn round(&self, o: &Turn, k: f32, p: V) -> Turn {
        let ((qa, sa), (qb, sb)) = (split(&self.m), split(&o.m));
        let near = if (0..4).map(|i| qa[i] * qb[i]).sum::<f32>() < 0.0 { -1.0 } else { 1.0 };
        // (the turn's halves, the shorter way round)
        let c = (0..4).map(|i| qa[i] * qb[i] * near).sum::<f32>().clamp(-1.0, 1.0);
        let w = c.acos();
        let (ka, kb) = if w < 1e-3 { (1.0 - k, k) } else { (((1.0 - k) * w).sin() / w.sin(), (k * w).sin() / w.sin()) };
        let q: [f32; 4] = std::array::from_fn(|i| qa[i] * ka + qb[i] * near * kb);
        let n = q.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
        let [w, x, y, z] = q.map(|v| v / n);
        let r = [
            [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - w * z), 2.0 * (x * z + w * y)],
            [2.0 * (x * y + w * z), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - w * x)],
            [2.0 * (x * z - w * y), 2.0 * (y * z + w * x), 1.0 - 2.0 * (x * x + y * y)],
        ];
        let s: [V; 3] = std::array::from_fn(|i| std::array::from_fn(|j| sa[i][j] + (sb[i][j] - sa[i][j]) * k));
        let t = Turn { m: std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|n| r[i][n] * s[n][j]).sum())), t: [0.0; 3] };
        let (a, b, d) = (self.at(p), o.at(p), t.dir(p));
        Turn { t: std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k - d[i]), ..t }
    }
}

/// A turn (w, x, y, z), and what is left of it: its sizes.
fn split(m: &[V; 3]) -> ([f32; 4], [V; 3]) {
    let col = |j: usize| [m[0][j], m[1][j], m[2][j]];
    let dot = |a: V, b: V| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let unit = |a: V| {
        let l = dot(a, a).sqrt();
        (l > 1e-5).then(|| a.map(|x| x / l))
    };
    let y = unit(col(1));
    let x = y.and_then(|y| {
        let (x, d) = (col(0), dot(col(0), y));
        unit([x[0] - y[0] * d, x[1] - y[1] * d, x[2] - y[2] * d])
    });
    let (Some(x), Some(y)) = (x, y) else { return ([1.0, 0.0, 0.0, 0.0], *m) };
    let z = [x[1] * y[2] - x[2] * y[1], x[2] * y[0] - x[0] * y[2], x[0] * y[1] - x[1] * y[0]];
    let q = [1.0 + x[0] + y[1] + z[2], 1.0 + x[0] - y[1] - z[2], 1.0 - x[0] + y[1] - z[2], 1.0 - x[0] - y[1] + z[2]].map(|v| v.max(0.0).sqrt() * 0.5);
    // (from the biggest part, so that nothing is lost)
    let i = (0..4).max_by(|a, b| q[*a].total_cmp(&q[*b])).unwrap_or(0);
    let d = 0.25 / q[i];
    let (a, b, c) = ((y[2] - z[1]) * d, (z[0] - x[2]) * d, (x[1] - y[0]) * d);
    let (e, f, g) = ((y[0] + x[1]) * d, (z[0] + x[2]) * d, (z[1] + y[2]) * d);
    let q = match i {
        0 => [q[0], a, b, c],
        1 => [a, q[1], e, f],
        2 => [b, e, q[2], g],
        _ => [c, f, g, q[3]],
    };
    (q, [x, y, z].map(|r| std::array::from_fn(|j| dot(r, col(j)))))
}

/// Where and how big it is drawn.
pub struct Shot<'a> {
    pub turns: &'a [Turn],
    /// the things worn or held now ("+hat")
    pub with: &'a [&'static str],
    /// the figure's point that lies at `at` on the canvas
    pub pivot: (f32, f32),
    pub at: (f32, f32),
    pub px: f32,
    /// turned on the screen, clockwise
    pub roll: f32,
}

pub const FEET: f32 = -2.2;
/// the top of the hood
pub const TOP: f32 = 1.72;
/// the filmed moves have this many pictures a second
const FILM: f32 = 30.0;
const FAR: f32 = 13.0;
/// how many screen pixels apart two points must be to stay two
const MELT: f32 = 1.25;

/// for each kind of colour what it was made in, and what it becomes
pub type Paint = [Option<(u32, u32)>; 7];

pub struct Figure {
    pub bones: Vec<Bone>,
    parts: Vec<Part>,
    clips: Vec<Clip>,
    /// each bone's fellow on the other side
    mate: Vec<usize>,
    paint: Paint,
    /// points closer than this are one (see `Part::melt`)
    cell: f32,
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

impl Part {
    /// Takes it out of the file.
    /// `cell`: points closer together than this become one (smaller than can be seen, at his size).
    fn fetch(&mut self, paint: &Paint, cell: f32) {
        let mut b = Bytes(&FILE[self.from..]);
        // (glasses were made for a rounder face: they sit on his screen, and stay there when he bends down)
        let near = if matches!(&*self.name, "+shades" | "+glasses") { 0.24 } else { 0.0 };
        self.v = (0..self.many.0)
            .map(|_| {
                let mut p = [0; 3].map(|_: i32| i16::from_le_bytes(b.take()) as f32 / 8192.0);
                p[2] -= near;
                let n = [0; 3].map(|_: i32| b.u8() as i8 as f32 / 127.0);
                let c = [0; 4].map(|_: i32| b.u8());
                Place { p, n, c: c.map(|x| x as f32 / 255.0), own: [c[0], c[1], c[2]], shine: b.u8() as f32 / 255.0, kind: b.u8(), b: b.take(), w: b.take::<4>().map(|w| w as f32 / 255.0) }
            })
            .collect();
        self.f = (0..self.many.1).map(|_| [b.u16(), b.u16(), b.u16()]).collect();
        if !self.flat && self.v.len() > 1500 && cell > 0.0 {
            self.melt(cell);
        }
        self.colour(paint);
    }

    fn melt(&mut self, cell: f32) {
        use std::collections::HashMap;
        // which points hang together: his hem lies on his shorts, but is not sewn to them
        fn top(up: &mut [usize], mut i: usize) -> usize {
            while up[i] != i {
                up[i] = up[up[i]];
                i = up[i];
            }
            i
        }
        let mut up: Vec<usize> = (0..self.v.len()).collect();
        let mut spot: HashMap<[u32; 3], usize> = HashMap::new();
        for (i, v) in self.v.iter().enumerate() {
            up[i] = *spot.entry(v.p.map(f32::to_bits)).or_insert(i);
        }
        for f in &self.f {
            let [a, b, c] = f.map(|i| top(&mut up, i as usize));
            up[b] = a;
            let c = top(&mut up, c);
            up[c] = a;
        }
        let sheet: Vec<usize> = (0..up.len()).map(|i| top(&mut up, i)).collect();
        // where the points of one little cube meet, so that no gap opens
        let cube = |p: V| p.map(|x| (x / cell).floor() as i32);
        let mut meet: HashMap<([i32; 3], usize), (V, f32)> = HashMap::new();
        for (v, sheet) in self.v.iter().zip(&sheet) {
            let m = meet.entry((cube(v.p), *sheet)).or_default();
            (0..3).for_each(|i| m.0[i] += v.p[i]);
            m.1 += 1.0;
        }
        // those that look the same way and are painted alike become one
        let mut one: HashMap<_, usize> = HashMap::new();
        let mut sum: Vec<(Place, [f32; 5])> = Vec::new();
        let to: Vec<u16> = self
            .v
            .iter()
            .zip(&sheet)
            .map(|(v, sheet)| {
                let c = (cube(v.p), *sheet);
                let hue = v.own.map(|x| x / 86);
                let big = (0..3).max_by(|a, b| v.n[*a].abs().total_cmp(&v.n[*b].abs())).unwrap_or(0);
                let at = *one.entry((c, big, v.n[big] > 0.0, v.kind, hue)).or_insert_with(|| {
                    let (p, n) = meet[&c];
                    sum.push((Place { p: p.map(|x| x / n), n: [0.0; 3], c: v.c, own: v.own, kind: v.kind, shine: v.shine, b: v.b, w: v.w }, [0.0; 5]));
                    sum.len() - 1
                });
                let (q, s) = &mut sum[at];
                for i in 0..3 {
                    q.n[i] += v.n[i];
                    s[i] += v.own[i] as f32;
                }
                s[3] += v.c[3];
                s[4] += 1.0;
                at as u16
            })
            .collect();
        self.v = sum
            .into_iter()
            .map(|(mut q, s)| {
                let l = q.n.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
                q.n = q.n.map(|x| x / l);
                q.own = [0, 1, 2].map(|i| (s[i] / s[4] + 0.5) as u8);
                q.c = [q.own[0] as f32 / 255.0, q.own[1] as f32 / 255.0, q.own[2] as f32 / 255.0, s[3] / s[4]];
                q
            })
            .collect();
        let v = &self.v;
        self.f = self.f.iter().map(|f| f.map(|i| to[i as usize])).filter(|[a, b, c]| {
            let p = |i: &u16| v[*i as usize].p;
            p(a) != p(b) && p(b) != p(c) && p(a) != p(c)
        }).collect();
    }

    /// Paints it anew, from the colours it was made in.
    fn colour(&mut self, to: &Paint) {
        let rgb = |c: u32| [c >> 16 & 255, c >> 8 & 255, c & 255].map(|v| v as f32 / 255.0);
        let light = |c: [f32; 3]| 0.30 * c[0] + 0.59 * c[1] + 0.11 * c[2];
        for v in &mut self.v {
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
}

impl Figure {
    pub fn load() -> Figure {
        let mut b = Bytes(&FILE[4..]);
        let bones: Vec<Bone> = (0..b.u8())
            .map(|_| {
                let parent = b.u8();
                let pivot = [b.f32(), b.f32(), b.f32()];
                Bone { parent: (parent != 255).then_some(parent as usize), pivot, name: b.name() }
            })
            .collect();
        let parts: Vec<Part> = (0..b.u8())
            .map(|_| {
                let (name, flat) = (b.name(), b.u8() != 0);
                let (nv, nf) = (b.u16(), u32::from_le_bytes(b.take()));
                let (from, many) = (FILE.len() - b.0.len(), (nv as usize, nf as usize));
                b.0 = &b.0[many.0 * PLACE + many.1 * FACE..];
                Part { name, flat, from, many, v: vec![], f: vec![] }
            })
            .chain(["+e.mouth", "+e.tongue"].map(|n| Part { name: n.into(), flat: true, from: 0, many: (0, 0), v: vec![], f: vec![] }))
            .collect();
        let clips = (0..b.u8())
            .map(|_| {
                let (name, many) = (b.name(), b.u16() as usize);
                let from = FILE.len() - b.0.len();
                b.0 = &b.0[many * (2 + bones.len() * 24)..];
                Clip { name, from, many }
            })
            .collect();
        let other = |n: &str| n.strip_suffix(".L").map(|s| format!("{s}.R")).or(n.strip_suffix(".R").map(|s| format!("{s}.L")));
        let mate = bones.iter().enumerate().map(|(i, b)| other(&b.name).and_then(|n| bones.iter().position(|b| b.name == n)).unwrap_or(i)).collect();
        Figure { turns: vec![Turn::NONE; bones.len()], bones, parts, clips, mate, paint: [None; 7], seen: vec![], cell: 0.0, col: vec![], depth: vec![] }
    }

    pub fn clip(&self, name: &str) -> Option<usize> {
        self.clips.iter().position(|c| c.name == name)
    }

    pub fn clip_secs(&self, clip: usize) -> f32 {
        (self.clips[clip].many - 1) as f32 / FILM
    }

    /// A moment of a filmed move: `at` in seconds, or (round and round) in 0..1. `turned`: the other way
    /// round, his left for his right. Gives the shapes on his screen, left and right on the picture.
    pub fn film(&self, clip: usize, at: f32, round: bool, turned: bool, out: &mut [Turn]) -> [u8; 2] {
        let c = &self.clips[clip];
        let one = 2 + self.bones.len() * 24;
        let p = if round { at.rem_euclid(1.0) * c.many as f32 } else { (at * FILM).clamp(0.0, (c.many - 1) as f32) };
        let (i, k) = (p as usize % c.many, p.fract());
        let j = if round { (i + 1) % c.many } else { (i + 1).min(c.many - 1) };
        let (a, b) = (&FILE[c.from + i * one..], &FILE[c.from + j * one..]);
        let read = |f: &[u8], b: usize| {
            let v = |n: usize| i16::from_le_bytes([f[2 + b * 24 + n * 2], f[3 + b * 24 + n * 2]]) as f32;
            Turn { m: std::array::from_fn(|r| std::array::from_fn(|c| v(r * 3 + c) / 8192.0)), t: std::array::from_fn(|r| v(9 + r) / 4096.0) }
        };
        for (n, mate) in self.mate.iter().enumerate() {
            let mut t = read(a, n).to(&read(b, n), k);
            if turned {
                for q in 1..3 {
                    t.m[0][q] = -t.m[0][q];
                    t.m[q][0] = -t.m[q][0];
                }
                t.t[0] = -t.t[0];
                out[*mate] = t;
            } else {
                out[n] = t;
            }
        }
        if turned { [a[1], a[0]] } else { [a[0], a[1]] }
    }

    #[cfg(test)]
    pub fn has(&self, part: &str) -> bool {
        self.parts.iter().any(|p| p.name == part)
    }

    /// Other colours. Light and shade stay where they are painted.
    pub fn paint(&mut self, to: &Paint) {
        self.paint = *to;
        for p in &mut self.parts {
            p.colour(to);
        }
    }

    /// His mouth as it is now (mouth.rs), on this bone.
    pub fn say(&mut self, lit: [crate::mouth::Lit; 2], bone: usize) {
        for (l, name) in lit.into_iter().zip(["+e.mouth", "+e.tongue"]) {
            let Some(p) = self.parts.iter_mut().find(|p| p.name == name) else { continue };
            let c = l.rgb.map(|c| c as f32 / 255.0);
            p.v = l.at.iter().map(|at| Place { p: *at, n: [0.0, 0.0, 1.0], c: [c[0], c[1], c[2], 1.0], own: l.rgb, kind: 4, shine: 0.0, b: [bone as u8, 0, 0, 0], w: [1.0, 0.0, 0.0, 0.0] }).collect();
            p.f = l.faces;
            p.colour(&self.paint);
        }
    }

    pub fn bone(&self, name: &str) -> usize {
        self.bones.iter().position(|b| b.name == name).unwrap_or_else(|| panic!("no bone {name}"))
    }

    /// The way a painted part looks, on the whole.
    pub fn looks(&self, part: &str) -> V {
        let Some(p) = self.parts.iter().find(|p| p.name == part) else { return [0.0, 0.0, 1.0] };
        let short = |i: usize| i16::from_le_bytes([FILE[i], FILE[i + 1]]);
        let place = |i: usize| -> V { std::array::from_fn(|k| short(p.from + i * PLACE + k * 2) as f32 / 8192.0) };
        let mut n = [0.0f32; 3];
        for i in 0..p.many.1 {
            let [a, b, c] = [0, 2, 4].map(|k| place(short(p.from + p.many.0 * PLACE + i * FACE + k) as u16 as usize));
            let (u, v): (V, V) = (std::array::from_fn(|k| b[k] - a[k]), std::array::from_fn(|k| c[k] - a[k]));
            let q = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
            // (whichever way round it was made: towards you)
            for (n, q) in n.iter_mut().zip(q.map(|x| x * q[2].signum())) {
                *n += q;
            }
        }
        let l = n.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-9);
        n.map(|x| x / l)
    }

    /// Where a point fixed to a bone was last drawn, on the canvas.
    /// Where a place on this bone is with these turns (each one only its own), drawn or not.
    pub fn place(&self, turns: &[Turn], bone: usize, p: V) -> V {
        let (mut p, mut at) = (turns[bone].at(p), self.bones[bone].parent);
        while let Some(b) = at {
            (p, at) = (turns[b].at(p), self.bones[b].parent);
        }
        p
    }

    /// The same as it is seen: to the right, and up from where he stands.
    pub fn seen(&self, turns: &[Turn], bone: usize, p: V) -> [f32; 2] {
        let s = Shot { turns, with: &[], pivot: (0.0, FEET), at: (0.0, 0.0), px: 1.0, roll: 0.0 };
        let q = project(self.place(turns, bone, p), &s);
        [q.0, -q.1]
    }

    pub fn spot(&self, bone: usize, p: V, s: &Shot) -> (f32, f32) {
        let q = project(self.turns[bone].at(p), s);
        (q.0, q.1)
    }

    pub fn draw(&mut self, s: &Shot, canvas: &mut Canvas) {
        for (i, b) in self.bones.iter().enumerate() {
            let own = s.turns[i];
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
        let mut parts = std::mem::take(&mut self.parts);
        // (big enough on the screen, every point counts)
        let cell = MELT / s.px;
        if (cell / self.cell.max(1e-6) - 1.0).abs() > 0.15 {
            self.cell = cell;
            parts.iter_mut().filter(|p| !p.flat).for_each(|p| (p.v, p.f) = (vec![], vec![]));
        }
        for part in &mut parts {
            if part.name.starts_with('+') && !s.with.contains(&part.name.as_str()) {
                if !part.v.is_empty() {
                    (part.v, part.f) = (vec![], vec![]);
                }
                continue;
            }
            if part.v.is_empty() {
                part.fetch(&self.paint, self.cell);
            }
            self.seen.clear();
            for v in &part.v {
                let p = v.p;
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

#[cfg(test)]
mod pace {
    use super::*;

    /// What one picture of him takes (`cargo test pace -- --ignored --nocapture`).
    #[test]
    #[ignore]
    fn pace() {
        let rig = crate::body::Rig::of(&Figure::load());
        let mut fig = Figure::load();
        let mut l = crate::live::Live::new(0.0, 3);
        let mut v = vec![Turn::NONE; rig.at.len()];
        let mut c = Canvas::new(373, 364);
        let mut best = f64::MAX;
        for _ in 0..12 {
            let t = std::time::Instant::now();
            for _ in 0..25 {
                l.update(1.0 / 60.0, &crate::live::Ask { to: Some(l.at[0] + 9.0), run: false, look: None });
                l.pose(&rig, &mut v);
                c.clear();
                fig.draw(&Shot { turns: &v, with: &[], pivot: (0.0, FEET), at: (186.0, 280.0), px: 139.0 / (TOP - FEET), roll: 0.0 }, &mut c);
            }
            best = best.min(t.elapsed().as_secs_f64() / 25.0 * 1000.0);
        }
        for p in fig.parts.iter().filter(|p| !p.v.is_empty()) {
            println!("{} {} places {} faces", p.name, p.v.len(), p.f.len());
        }
        println!("{best:.2} ms a picture");
        // PACE=file: him at his size on the desktop, from the front, on his way and lying
        if let Ok(out) = std::env::var("PACE") {
            let mut c = Canvas::new(960, 220);
            for i in 0..6 {
                let mut l = crate::live::Live::new(0.0, 3);
                for k in 0..110 + i * 7 {
                    if i > 3 && k == 40 {
                        l.fall([if i == 4 { 1.0 } else { -1.0 }, 0.3]);
                    }
                    l.update(1.0 / 60.0, &crate::live::Ask { to: (1..4).contains(&i).then_some(if i == 2 { -40.0 } else { 40.0 }), run: i == 3, look: None });
                }
                l.pose(&rig, &mut v);
                fig.draw(&Shot { turns: &v, with: &["+e.dot.R", "+e.dot.L"], pivot: (0.0, FEET), at: (80.0 + 160.0 * i as f32, 190.0), px: 139.0 / (TOP - FEET), roll: 0.0 }, &mut c);
            }
            let px: Vec<u8> = c.px.iter().flat_map(|q| [16, 8, 0].map(|s| ((q >> s & 255) + 130 * (255 - (q >> 24)) / 255) as u8)).collect();
            let _ = image::save_buffer(out, &px, 960, 220, image::ColorType::Rgb8);
        }
    }
}
