//! From what a move asks for (acting.rs: lean, hands here, feet there, eyes shut) to his real body:
//! hips lead, spine and chest share the bend, arms and legs reach by elbow and knee, his face is a screen.

use crate::figure::{Figure, Joint, Turn, FEET};

type V = [f32; 3];

pub(crate) fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub(crate) fn add(a: V, b: V, k: f32) -> V {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}
fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub(crate) fn len(a: V) -> f32 {
    dot(a, a).sqrt()
}
fn unit(a: V) -> V {
    let l = len(a).max(1e-6);
    a.map(|x| x / l)
}

/// Turns what lay from `a` to `b` so that it lies from `p` to `q`: the shortest way, longer or
/// shorter with it (and thinner or thicker).
pub(crate) fn along(a: V, b: V, p: V, q: V) -> Turn {
    let (l0, l1) = (len(sub(b, a)), len(sub(q, p)));
    let (u, v) = (unit(sub(b, a)), unit(sub(q, p)));
    let (x, c) = (cross(u, v), dot(u, v).max(-0.999));
    let k = 1.0 / (1.0 + c);
    let r = [
        [c + x[0] * x[0] * k, x[0] * x[1] * k - x[2], x[0] * x[2] * k + x[1]],
        [x[1] * x[0] * k + x[2], c + x[1] * x[1] * k, x[1] * x[2] * k - x[0]],
        [x[2] * x[0] * k - x[1], x[2] * x[1] * k + x[0], c + x[2] * x[2] * k],
    ];
    let long = l1 / l0.max(1e-6);
    let thin = 1.0 / long.max(0.3).sqrt();
    let mut m = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            // the turn, after a stretch along u
            m[i][j] = (0..3).map(|n| r[i][n] * ((if n == j { thin } else { 0.0 }) + (long - thin) * u[n] * u[j])).sum();
        }
    }
    let t = Turn { m, t: [0.0; 3] };
    Turn { m, t: sub(p, t.dir(a)) }
}

/// Where the elbow (or knee) goes, and how far the end really gets.
pub(crate) fn bend(from: V, to: V, l1: f32, l2: f32, pole: V, give: f32) -> (V, V) {
    let d = sub(to, from);
    let far = len(d).max(1e-4);
    let u = d.map(|x| x / far);
    let whole = l1 + l2;
    // (a little longer when he stretches for it, never further)
    let reach = far.min(whole * give);
    let to = add(from, u, reach);
    let grow = (reach / (whole * 0.995)).max(1.0);
    let (l1, l2) = (l1 * grow, l2 * grow);
    let reach = reach.max((l1 - l2).abs() + 1e-3);
    let a = ((l1 * l1 + reach * reach - l2 * l2) / (2.0 * reach)).clamp(-l1, l1);
    let h = (l1 * l1 - a * a).max(0.0).sqrt();
    let side = unit(add(pole, u, -dot(pole, u)));
    (add(add(from, u, a), side, h), to)
}

pub struct Rig {
    root: usize,
    pub(crate) hips: usize,
    pub(crate) spine: usize,
    pub(crate) chest: usize,
    pub(crate) head: usize,
    pub(crate) ear: [usize; 2],
    pub(crate) cord: [usize; 2],
    pub(crate) arm: [[usize; 3]; 2],
    pub(crate) leg: [[usize; 3]; 2],
    hold: [usize; 2],
    eye: [usize; 2],
    arc: [usize; 2],
    /// the way his round screen looks, there
    screen: [V; 2],
    bar: [[usize; 5]; 2],
    tear: [usize; 2],
    pub(crate) at: Vec<V>,
}

/// What a move wants of him.
pub struct Want {
    pub root: Joint,
    pub body: Joint,
    pub chest: Joint,
    pub head: Joint,
    pub ear: [Joint; 2],
    pub cord: [Joint; 2],
    /// from where they hang or stand
    pub hand: [Joint; 2],
    pub foot: [Joint; 2],
    pub sit: f32,
    /// he has something in his hands: they go right to it
    pub busy: bool,
}

/// The hands' places the moves are written from, and how those lie on this body.
pub const HAND: V = [0.62, -1.32, 0.98];
const HANG: V = [0.88, -1.18, 0.15];
const OVER: V = [0.0, 0.35, -0.22];

impl Rig {
    pub fn of(f: &Figure) -> Rig {
        let b = |n: &str| f.bone(n);
        // (0: on the left of the picture, his right)
        let two = |n: &str| [b(&format!("{n}.R")), b(&format!("{n}.L"))];
        let three = |x: &str, y: &str, z: &str| [[b(&format!("{x}.R")), b(&format!("{y}.R")), b(&format!("{z}.R"))], [b(&format!("{x}.L")), b(&format!("{y}.L")), b(&format!("{z}.L"))]];
        Rig {
            root: b("root"),
            hips: b("hips"),
            spine: b("spine"),
            chest: b("chest"),
            head: b("head"),
            ear: two("ear"),
            cord: two("cord"),
            arm: three("upper_arm", "forearm", "hand"),
            leg: three("thigh", "shin", "foot"),
            hold: two("hold"),
            eye: two("eye_open"),
            arc: two("eye"),
            screen: ["+e.spiral.R", "+e.spiral.L"].map(|p| f.looks(p)),
            bar: ["R", "L"].map(|k| [0, 1, 2, 3, 4].map(|i| b(&format!("bar{i}.{k}")))),
            tear: two("tear"),
            at: f.bones.iter().map(|b| b.pivot).collect(),
        }
    }

    pub fn root(&self) -> usize {
        self.root
    }
    pub fn head(&self) -> usize {
        self.head
    }
    /// Is it one of the shapes on his screen?
    pub fn on_screen(&self, i: usize) -> bool {
        self.eye.contains(&i) || self.arc.contains(&i) || self.tear.contains(&i) || self.bar.iter().flatten().any(|b| *b == i)
    }
    /// On the way from one pose to another (`out`, which it becomes). Every part turns in its own
    /// joint, and his feet go from where they are to where they will be, with a small step.
    pub fn between(&self, from: &[Turn], out: &mut [Turn], k: f32) {
        let feet = |v: &[Turn], leg: [usize; 3]| leg.iter().fold(v[self.root].then(&v[self.hips]), |a, i| a.then(&v[*i]));
        let was = self.leg.map(|l| feet(from, l));
        let next = self.leg.map(|l| feet(out, l));
        for (i, (o, l)) in out.iter_mut().zip(from).enumerate() {
            // (his screen changes at once)
            if !self.on_screen(i) {
                *o = l.round(o, k, self.at[i]);
            }
        }
        let hips = out[self.root].then(&out[self.hips]);
        for (n, [th, sn, ft]) in self.leg.into_iter().enumerate() {
            let (hip, knee, ankle) = (self.at[th], self.at[sn], self.at[ft]);
            let mut sole = was[n].round(&next[n], k, ankle);
            let far = len(sub(next[n].at(ankle), was[n].at(ankle)));
            sole.t[1] += (std::f32::consts::PI * k).sin() * (far * 0.25).min(0.14);
            let (a, b) = (hips.then(&out[th]), hips.then(&out[th]).then(&out[sn]));
            let (at, to) = (a.at(hip), sole.at(ankle));
            // (the knee stays on its side)
            let pole = add(sub(a.at(knee), add(at, sub(b.at(ankle), at), 0.5)), a.dir([0.0, 0.0, 1.0]), 0.25);
            let (mid, got) = bend(at, to, len(sub(knee, hip)), len(sub(ankle, knee)), pole, 1.35);
            let a = along(at, a.at(knee), at, mid).then(&a);
            let b = along(b.at(knee), b.at(ankle), mid, got).then(&b);
            sole.t = add(sole.t, sub(got, to), 1.0);
            out[th] = hips.back().then(&a);
            out[sn] = a.back().then(&b);
            out[ft] = b.back().then(&sole);
        }
    }
    /// how far from it what a bone turns reaches
    pub fn arm_of(&self, i: usize) -> f32 {
        if i == self.root || i == self.hips {
            2.8
        } else if i == self.spine || i == self.chest {
            2.2
        } else if i == self.head {
            1.5
        } else if self.on_screen(i) {
            0.2
        } else {
            0.6
        }
    }

    /// Every bone's turn, from the one it hangs on.
    pub fn pose(&self, w: &Want, out: &mut [Turn]) {
        let at = |i: usize| self.at[i];
        out.fill(Turn::NONE);
        // squat: half of it he gets rounder, half his knees do
        let low = 1.0 - w.root.size[1];
        let mut root = w.root;
        root.size = [1.0 + (w.root.size[0] - 1.0) * 0.6, 1.0 - low * 0.6, 1.0 + (w.root.size[2] - 1.0) * 0.6];
        out[self.root] = Turn::of(&root, [0.0, FEET, 0.0]);
        let (r, c) = (w.body.rot, w.chest.rot);
        let part = |k: f32, y: f32| [r[0] * k, r[1] * y, r[2] * k];
        let l = w.body.loc;
        let drop = 0.60 * w.sit + (low * 1.1).max(0.0);
        // (bowing sends the hips back, tilting sends them out: he stays over his feet)
        let hips = Joint { rot: part(0.36, 0.5), loc: [l[0] - r[2] * 0.45, l[1] - drop, l[2] - r[0].max(0.0) * 0.30], ..Default::default() };
        out[self.hips] = Turn::of(&hips, at(self.hips));
        out[self.spine] = Turn::of(&Joint { rot: part(0.34, 0.3), ..Default::default() }, at(self.spine));
        let p = part(0.30, 0.2);
        let chest = Joint { rot: [p[0] + c[0], p[1] + c[1], p[2] + c[2]], loc: w.chest.loc.map(|v| v * 0.7), size: w.chest.size };
        out[self.chest] = Turn::of(&chest, at(self.chest));
        out[self.head] = Turn::of(&w.head, at(self.head));
        for k in 0..2 {
            out[self.ear[k]] = Turn::of(&w.ear[k], at(self.ear[k]));
            out[self.cord[k]] = Turn::of(&w.cord[k], at(self.cord[k]));
            self.arm(k, w, out);
            self.leg(k, w, out);
        }
    }

    fn arm(&self, k: usize, w: &Want, out: &mut [Turn]) {
        let s = if k == 0 { -1.0 } else { 1.0 };
        let [ua, fa, ha] = self.arm[k];
        let (sh, el, wr) = (self.at[ua], self.at[fa], self.at[ha]);
        // the middle of the hand
        let palm = [s * HANG[0], HANG[1], HANG[2]];
        let d = w.hand[k].loc;
        let near = add(palm, d, 1.0);
        let there = add([s * HAND[0], HAND[1], HAND[2]], [d[0] + OVER[0], d[1] + OVER[1], d[2] + OVER[2]], 1.0);
        let a = if w.busy { 1.0 } else { ((len(d) - 0.10) / 0.45).clamp(0.0, 1.0) };
        let a = a * a * (3.0 - 2.0 * a);
        let mut to: V = std::array::from_fn(|i| near[i] + (there[i] - near[i]) * a);
        // never through his head, nor through his belly
        let head = |p: V| (p[0] / 1.38).powi(2) + ((p[1] - 0.58) / 1.12).powi(2) + (p[2] / 1.10).powi(2);
        let (l1, l2) = (len(sub(el, sh)), len(sub(palm, el)));
        for _ in 0..24 {
            let d = sub(to, sh);
            let far = len(d);
            let most = (l1 + l2) * 1.32;
            if far > most {
                to = add(sh, d, most / far);
            }
            if head(to) >= 1.0 {
                break;
            }
            // outwards, and down out of it
            to = [to[0] + s * 0.035, to[1] - 0.030, to[2] + 0.030 * to[2].signum()];
        }
        let belly = (to[0] / 0.78).powi(2) + (to[2] / 0.72).powi(2);
        if belly < 1.0 && to[1] < -0.35 {
            let q = 1.0 / belly.max(0.02).sqrt();
            to[2] = if to[2].abs() < 0.1 { 0.4 * (to[2].signum()) } else { to[2] } * q.min(4.0);
            to[2] = to[2].clamp(-0.85, 1.0);
        }
        let pole = [s * 0.75, -0.55, -0.45];
        let (e, h) = bend(sh, to, l1, l2, pole, 1.32);
        let up = along(sh, el, sh, e);
        let fore = along(el, palm, e, h);
        let r = Turn::of(&Joint { rot: w.hand[k].rot, ..Default::default() }, wr);
        out[ua] = up;
        out[fa] = up.back().then(&fore);
        out[ha] = r;
        // what he holds stays level, in the middle of the hand
        // (drawn at the resting hand on this side)
        let mut hold = Turn::of(&Joint { rot: w.hand[k].rot, ..Default::default() }, palm);
        let c = sub(h, palm);
        hold.t = add(hold.t, c, 1.0);
        out[self.hold[k]] = hold;
    }

    fn leg(&self, k: usize, w: &Want, out: &mut [Turn]) {
        let s = if k == 0 { -1.0 } else { 1.0 };
        let [th, sn, ft] = self.leg[k];
        let (hip, knee, ankle) = (self.at[th], self.at[sn], self.at[ft]);
        let body = out[self.hips];
        let from = body.at(hip);
        let (l, r) = (w.foot[k].loc, w.foot[k].rot);
        // heel up turns about the toes, toes up about the heel
        let about = [ankle[0], FEET, if r[0] > 0.0 { 0.42 } else { -0.24 }];
        let foot = Turn::of(&Joint { rot: r, loc: [l[0], l[1], l[2] * 1.15], ..Default::default() }, about);
        let to = foot.at(ankle);
        let (l1, l2) = (len(sub(knee, hip)), len(sub(ankle, knee)));
        let (e, h) = bend(from, to, l1, l2, [s * 0.25, 0.1, 1.0], 1.35);
        let thigh = along(hip, knee, from, e);
        let shin = along(knee, ankle, e, h);
        let mut foot = foot;
        foot.t = add(foot.t, sub(h, to), 1.0);
        out[th] = body.back().then(&thigh);
        out[sn] = thigh.back().then(&shin);
        out[ft] = shin.back().then(&foot);
    }

    /// The shapes on his screen: moved, sized (1: as drawn), turned.
    pub fn eyes(&self, loc: [(f32, f32); 2], size: [(f32, f32); 2], turn: f32, out: &mut [Turn]) {
        for k in 0..2 {
            // (the screen is round: what goes to its side goes back)
            let x = self.at[self.eye[k]][0] + loc[k].0;
            let j = Joint { loc: [loc[k].0, loc[k].1, -0.30 * (x * x - 0.18)], size: [size[k].0, size[k].1, 1.0], ..Default::default() };
            let at = self.at[self.eye[k]];
            out[self.eye[k]] = Turn::of(&j, at);
            if turn != 0.0 {
                // (round and round on the screen, which isn't flat towards you)
                let ([x, y, z], (s, c)) = (self.screen[k], turn.sin_cos());
                let o = 1.0 - c;
                let m = [[c + x * x * o, x * y * o - z * s, x * z * o + y * s], [y * x * o + z * s, c + y * y * o, y * z * o - x * s], [z * x * o - y * s, z * y * o + x * s, c + z * z * o]];
                let spin = Turn { m, t: [0.0; 3] };
                let d = spin.dir(at);
                out[self.eye[k]] = out[self.eye[k]].then(&Turn { m, t: std::array::from_fn(|i| at[i] - d[i]) });
            }
            out[self.arc[k]] = Turn::of(&j, self.at[self.arc[k]]);
        }
    }

    /// Five bars in each eye, going with the music.
    pub fn bars(&self, t: f32, much: f32, out: &mut [Turn]) {
        for k in 0..2 {
            for (i, b) in self.bar[k].iter().enumerate() {
                let i = i as f32;
                let v = 0.12 + (0.55 * (0.5 + 0.5 * (std::f32::consts::TAU * (t * 2.0 - i * 0.11)).cos()).powi(2) + 0.30 * (5.1 * t * (1.0 + 0.23 * i) + i * 1.7).sin().abs()) * much;
                out[*b] = Turn::of(&Joint { size: [1.0, v, 1.0], ..Default::default() }, self.at[*b]);
            }
        }
    }

    pub fn tears(&self, t: f32, out: &mut [Turn]) {
        for (k, b) in self.tear.iter().enumerate() {
            let q = (t / 0.9 + k as f32 * 0.45).fract();
            out[*b] = Turn::of(&Joint { loc: [0.0, -0.05 - 0.42 * q * q, 0.02], ..Default::default() }, self.at[*b]);
        }
    }
}
