//! Momo's live body: a 2D rig drawn with Direct2D every frame, instead of flipping
//! through fixed pictures.
//!
//! The Shimeji brain (sim.rs) still decides what he does and where his feet are; the
//! picture it would show only names a pose ("walk", "sit", "hang from the ceiling"...).
//! From that the rig builds a target pose and moves towards it with springs, so every
//! change of pose blends. On top of that:
//! - the gait is driven by how far he really moves, so his paws stay planted;
//! - his tail is a chain of springs that trails behind and swings with his moves;
//! - he breathes, blinks at random, leans into his speed and looks at your pointer;
//! - turning round squashes him through the middle instead of flipping like a mirror.
//!
//! Coordinates: "frame space" is the old 128 × 128 picture, Momo facing left, with the
//! pose's anchor (where his feet are) at the image anchor the config gives.

use std::f32::consts::PI;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D1_FILL_MODE_WINDING, D2D1_GRADIENT_STOP, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Factory, ID2D1RenderTarget, ID2D1StrokeStyle, D2D1_CAP_STYLE_ROUND, D2D1_DASH_STYLE_SOLID, D2D1_ELLIPSE,
    D2D1_EXTEND_MODE_CLAMP, D2D1_GAMMA_2_2, D2D1_LINE_JOIN_ROUND, D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES,
    D2D1_STROKE_STYLE_PROPERTIES,
};
use windows_numerics::{Matrix3x2, Vector2};

pub type V = (f32, f32);
type Col = (u8, u8, u8, f32);

const RUST: Col = (222, 100, 46, 1.0);
const RUST_LT: Col = (250, 152, 78, 1.0);
const RUST_EDGE: Col = (186, 70, 32, 1.0);
const RUST_HI: Col = (255, 190, 130, 0.45);
const RUST_DK: Col = (168, 64, 30, 1.0);
const TAIL_LT: Col = (246, 184, 128, 1.0);
const TAIL_TIP: Col = (118, 56, 36, 1.0);
const CREAM: Col = (255, 248, 238, 1.0);
const DARK: Col = (92, 50, 38, 1.0);
const DARK_LT: Col = (128, 74, 56, 1.0);
const DARK_FAR: Col = (70, 38, 30, 1.0);
const PAD: Col = (246, 160, 170, 1.0);
const LINE: Col = (84, 40, 26, 1.0);
const EYE: Col = (40, 22, 16, 1.0);
const IRIS: Col = (126, 66, 34, 1.0);
const IRIS_LT: Col = (196, 124, 66, 1.0);
const WHITE: Col = (255, 255, 255, 1.0);
const BLUSH: Col = (255, 130, 140, 0.5);
const YELLOW: Col = (255, 214, 72, 1.0);
const OL: f32 = 1.25;
/// Chubbier legs and a bigger head than the pose numbers say (the kawaii look).
const LEG_FAT: f32 = 1.35;
const HEAD_BIG: f32 = 1.08;

/// How big the window is around the 128 × 128 frame (room for springs and the tail).
pub const MARGIN: f32 = 40.0;
pub const CANVAS: f32 = 128.0 + 2.0 * MARGIN;

// ------------------------------------------------------------------ pose

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Expr {
    Normal,
    Happy,
    Sleep,
    Surprised,
    Strain,
    Dizzy,
    Yawn,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Belly {
    Low,
    Front,
    Back,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Paw {
    Floor,
    Ball,
    /// the sole towards us, with pink pads
    Sole,
    No,
}

#[derive(Clone, Copy, Debug)]
pub struct Limb {
    pub hip: V,
    pub foot: V,
    pub r1: f32,
    pub r2: f32,
    pub bend: f32,
    pub paw: Paw,
    pub far: bool,
}

impl Limb {
    fn new(hip: V, foot: V, r1: f32, r2: f32, paw: Paw, far: bool) -> Limb {
        Limb { hip, foot, r1, r2, bend: 0.0, paw, far }
    }
    fn knee(&self) -> V {
        let (dx, dy) = (self.foot.0 - self.hip.0, self.foot.1 - self.hip.1);
        let l = (dx * dx + dy * dy).sqrt().max(0.001);
        ((self.hip.0 + self.foot.0) / 2.0 + dy / l * self.bend, (self.hip.1 + self.foot.1) / 2.0 - dx / l * self.bend)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Head {
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub tilt: f32,
    pub yaw: f32,
    pub lx: f32,
    pub ly: f32,
    pub up: f32,
    pub sx: f32,
    pub sy: f32,
}

#[derive(Clone, Debug)]
pub struct Pose {
    /// cx, cy, rx, ry, rotation (degrees)
    pub body: [f32; 5],
    pub belly: Belly,
    pub head: Head,
    pub expr: Expr,
    /// near front, far front, near back, far back
    pub limbs: [Limb; 4],
    pub tail: [V; 4],
    pub tail_w: f32,
    pub tail_front: bool,
    /// the front paws go in front of the face (washing it)
    pub arms_front: bool,
    pub zzz: f32,
    pub stars: f32,
}

impl Pose {
    fn base() -> Pose {
        let l = Limb::new((0.0, 0.0), (0.0, 0.0), 4.6, 3.8, Paw::Floor, false);
        Pose {
            body: [64.0, 100.0, 20.0, 16.0, 0.0],
            belly: Belly::Low,
            head: Head { x: 44.0, y: 70.0, r: 22.0, tilt: 0.0, yaw: 25.0, lx: 0.0, ly: 0.0, up: 0.0, sx: 1.0, sy: 1.0 },
            expr: Expr::Normal,
            limbs: [l; 4],
            tail: [(90.0, 95.0); 4],
            tail_w: 8.5,
            tail_front: false,
            arms_front: false,
            zzz: 0.0,
            stars: 0.0,
        }
    }

    /// Every number of the pose, in a fixed order (for the springs).
    fn to_vec(&self) -> Vec<f32> {
        let mut v = Vec::with_capacity(64);
        v.extend_from_slice(&self.body);
        let h = &self.head;
        v.extend_from_slice(&[h.x, h.y, h.r, h.tilt, h.yaw, h.lx, h.ly, h.up, h.sx, h.sy]);
        for l in &self.limbs {
            v.extend_from_slice(&[l.hip.0, l.hip.1, l.foot.0, l.foot.1, l.r1, l.r2, l.bend]);
        }
        for p in &self.tail {
            v.extend_from_slice(&[p.0, p.1]);
        }
        v.extend_from_slice(&[self.tail_w, self.zzz, self.stars]);
        v
    }

    fn set_vec(&mut self, v: &[f32]) {
        self.body.copy_from_slice(&v[0..5]);
        let h = &mut self.head;
        (h.x, h.y, h.r, h.tilt, h.yaw, h.lx, h.ly, h.up, h.sx, h.sy) = (v[5], v[6], v[7], v[8], v[9], v[10], v[11], v[12], v[13], v[14]);
        let mut i = 15;
        for l in &mut self.limbs {
            l.hip = (v[i], v[i + 1]);
            l.foot = (v[i + 2], v[i + 3]);
            l.r1 = v[i + 4];
            l.r2 = v[i + 5];
            l.bend = v[i + 6];
            i += 7;
        }
        for p in &mut self.tail {
            *p = (v[i], v[i + 1]);
            i += 2;
        }
        self.tail_w = v[i];
        self.zzz = v[i + 1];
        self.stars = v[i + 2];
    }

    /// Which numbers are x and y positions (moved when the frame moves).
    fn pos_mask() -> Vec<u8> {
        // 0: not a position, 1: x, 2: y
        let mut m = vec![1, 2, 0, 0, 0];
        m.extend_from_slice(&[1, 2, 0, 0, 0, 0, 0, 0, 0, 0]);
        for _ in 0..4 {
            m.extend_from_slice(&[1, 2, 1, 2, 0, 0, 0]);
        }
        for _ in 0..4 {
            m.extend_from_slice(&[1, 2]);
        }
        m.extend_from_slice(&[0, 0, 0]);
        m
    }

    /// Rotates the whole pose by `deg` around `p` (held up by the scruff, swinging).
    fn rotate(&mut self, deg: f32, p: V) {
        let (s, c) = deg.to_radians().sin_cos();
        let rot = |q: V| -> V {
            let (x, y) = (q.0 - p.0, q.1 - p.1);
            (p.0 + x * c - y * s, p.1 + x * s + y * c)
        };
        let b = rot((self.body[0], self.body[1]));
        self.body[0] = b.0;
        self.body[1] = b.1;
        self.body[4] += deg;
        let h = rot((self.head.x, self.head.y));
        self.head.x = h.0;
        self.head.y = h.1;
        self.head.tilt += deg;
        for l in &mut self.limbs {
            l.hip = rot(l.hip);
            l.foot = rot(l.foot);
        }
        for t in &mut self.tail {
            *t = rot(*t);
        }
    }
}

fn lm(hip: V, foot: V, r1: f32, r2: f32, paw: Paw, far: bool) -> Limb {
    Limb::new(hip, foot, r1, r2, paw, far)
}

// ------------------------------------------------------------------ the pose library

/// On four paws. feet: (dx, lift) for near front, far front, near back, far back.
#[allow(clippy::too_many_arguments)]
fn quad(feet: [V; 4], bob: f32, breath: f32, sway: f32, rot: f32, tail_flat: bool, tilt: f32, expr: Expr) -> Pose {
    let (bx, by) = (72.0, 103.0 + bob);
    let fy = 124.0;
    let base = [bx - 17.0, bx - 11.0, bx + 13.0, bx + 19.0];
    let hips = [(bx - 16.0, by + 5.0), (bx - 11.0, by + 3.0), (bx + 14.0, by + 5.0), (bx + 19.0, by + 3.0)];
    let mut p = Pose::base();
    for i in 0..4 {
        let (dx, lift) = feet[i];
        let mut l = lm(hips[i], (base[i] + dx, fy - lift), 4.6, 3.8, Paw::Floor, i % 2 == 1);
        // a lifted paw bends at the knee (front legs forward, back legs back)
        l.bend = lift * if i < 2 { 0.5 } else { -0.5 };
        p.limbs[i] = l;
    }
    p.tail = if tail_flat {
        [(bx + 20.0, by - 3.0), (bx + 28.0, by - 6.0), (bx + 36.0, by - 8.0 + sway * 0.4), (bx + 44.0, by - 10.0 + sway)]
    } else {
        [(bx + 20.0, by - 4.0), (bx + 32.0 + sway * 0.3, by - 14.0), (bx + 36.0 + sway * 0.7, by - 30.0), (bx + 30.0 + sway, by - 43.0 + sway.abs() * 0.3)]
    };
    p.body = [bx, by - breath * 0.3, 24.0 + breath * 0.2, 17.0 + breath * 0.5, rot];
    p.head = Head { x: bx - 28.0, y: by - 28.0 - breath * 0.6, r: 22.0, tilt, yaw: 25.0, lx: 0.0, ly: 0.0, up: 0.0, sx: 1.0, sy: 1.0 };
    p.expr = expr;
    p
}

fn gait(th: f32, a: f32, lift: f32) -> [V; 4] {
    let mut f = [(0.0, 0.0); 4];
    for (legs, ph) in [([0usize, 3usize], th), ([1, 2], th + PI)] {
        let dx = a * ph.cos();
        let up = if ph.sin() > 0.0 { lift * ph.sin() } else { 0.0 };
        for k in legs {
            f[k] = (dx, up);
        }
    }
    f
}

fn sit(yaw: f32, tilt: f32, expr: Expr, up: f32, breath: f32, sway: f32) -> Pose {
    let back = yaw.abs() > 110.0;
    let mut p = Pose::base();
    p.tail = [(76.0, 118.0), (94.0, 122.0), (106.0 + sway * 0.5, 112.0), (108.0 + sway, 98.0 + sway.abs() * 0.3)];
    p.tail_w = 8.0;
    p.tail_front = back;
    p.body = [64.0, 104.0 - breath * 0.4, 19.0 + breath * 0.3, 19.0 + breath * 0.5, 0.0];
    p.belly = if back { Belly::Back } else { Belly::Front };
    let paw_r = if back { 0.0 } else { 1.0 };
    p.limbs = [
        lm((59.0, 108.0), (58.0, 122.0), 3.7 * paw_r, 3.3 * paw_r, if back { Paw::No } else { Paw::Ball }, false),
        lm((69.0, 108.0), (70.0, 122.0), 3.7 * paw_r, 3.3 * paw_r, if back { Paw::No } else { Paw::Ball }, false),
        lm((51.0, 117.0), (46.0, 121.0), 4.4, 4.0, Paw::Sole, false),
        lm((77.0, 117.0), (82.0, 121.0), 4.4, 4.0, Paw::Sole, false),
    ];
    p.head = Head { x: 63.0, y: 66.0 - breath * 0.8, r: 23.0, tilt, yaw, lx: 0.0, ly: 0.0, up, sx: 1.0, sy: 1.0 };
    p.expr = expr;
    p
}

fn lie(breath: f32, sleep: bool) -> Pose {
    let mut p = Pose::base();
    p.tail = [(102.0, 114.0), (109.0, 112.0), (115.0, 113.0), (121.0, 117.0)];
    p.tail_w = 7.0;
    p.body = [74.0, 116.0 - breath * 0.4, 30.0, 10.0 + breath * 0.7, 0.0];
    p.limbs = [
        lm((58.0, 120.0), (32.0, 125.0), 4.5, 3.6, Paw::Floor, false),
        lm((52.0, 120.0), (24.0, 124.0), 4.5, 3.6, Paw::Floor, false),
        lm((92.0, 120.0), (114.0, 125.0), 4.5, 3.6, Paw::Floor, false),
        lm((96.0, 118.0), (120.0, 123.0), 4.6, 3.8, Paw::Floor, true),
    ];
    p.head = Head { x: 40.0, y: 109.0 - breath * 0.3, r: 20.0, tilt: -12.0, yaw: 20.0, lx: 0.0, ly: 0.0, up: 0.0, sx: 1.0, sy: 1.0 };
    p.expr = if sleep { Expr::Sleep } else { Expr::Normal };
    p
}

fn creep(th: f32) -> Pose {
    let (c1, c2) = (th.cos(), (th + PI).cos());
    let mut p = Pose::base();
    p.tail = [(98.0, 108.0), (104.0, 107.0), (110.0, 106.0 + th.sin()), (120.0, 110.0 + th.sin() * 2.0)];
    p.tail_w = 7.5;
    p.body = [72.0 + c1, 112.0, 28.0, 11.0, 0.0];
    p.limbs = [
        lm((52.0, 116.0), (28.0 + 7.0 * c1, 124.0), 4.6, 3.8, Paw::Floor, false),
        lm((56.0, 114.0), (46.0 + 7.0 * c2, 124.0), 4.6, 3.8, Paw::Floor, true),
        lm((88.0, 116.0), (98.0 - 5.0 * c2, 124.0), 4.6, 3.8, Paw::Floor, false),
        lm((92.0, 114.0), (104.0 - 5.0 * c1, 124.0), 4.6, 3.8, Paw::Floor, true),
    ];
    p.head = Head { x: 40.0 + c1, y: 104.0, r: 21.0, tilt: 8.0, yaw: 30.0, lx: -1.0, ly: 0.0, up: 0.0, sx: 1.0, sy: 1.0 };
    p
}

fn held(swing: f32, kick: f32, t: f32, expr: Expr) -> Pose {
    let (l1, l2) = (kick * (t * 18.0).sin().max(0.0), kick * (t * 18.0 + PI).sin().max(0.0));
    let sway = swing * -0.15 + 2.0 * (t * 2.0).sin();
    let mut p = Pose::base();
    p.tail = [(66.0, 88.0), (68.0 + sway * 0.3, 100.0), (73.0 + sway * 0.7, 111.0), (81.0 + sway, 119.0)];
    p.tail_w = 7.5;
    p.body = [64.0, 70.0, 15.0, 21.0, 0.0];
    p.belly = Belly::Front;
    p.limbs = [
        lm((55.0, 62.0), (52.0 - l2 * 5.0, 80.0 - l2 * 7.0), 4.0, 3.4, Paw::Ball, false),
        lm((73.0, 62.0), (76.0 + l1 * 5.0, 80.0 - l1 * 7.0), 4.0, 3.4, Paw::Ball, false),
        lm((57.0, 84.0), (54.0 - l1 * 4.0, 102.0 - l1 * 8.0), 4.6, 3.8, Paw::Sole, true),
        lm((71.0, 84.0), (74.0 + l2 * 4.0, 102.0 - l2 * 8.0), 4.6, 3.8, Paw::Sole, true),
    ];
    p.head = Head { x: 64.0, y: 34.0, r: 21.0, tilt: 0.0, yaw: 10.0, lx: 0.0, ly: 0.0, up: 0.0, sx: 1.0, sy: 1.0 };
    p.expr = expr;
    p.rotate(swing, (64.0, 8.0));
    p
}

fn fall(w: f32) -> Pose {
    let mut p = Pose::base();
    p.tail = [(88.0, 84.0), (100.0, 76.0 + 2.0 * w), (110.0, 70.0 - 2.0 * w), (116.0, 62.0 + 2.0 * w)];
    p.body = [68.0, 88.0, 22.0, 16.0, -10.0];
    p.limbs = [
        lm((54.0, 94.0), (36.0 + 3.0 * w, 108.0 - 3.0 * w), 4.6, 3.8, Paw::Floor, false),
        lm((58.0, 92.0), (44.0 - 3.0 * w, 104.0 + 3.0 * w), 4.6, 3.8, Paw::Floor, true),
        lm((82.0, 96.0), (98.0 - 3.0 * w, 113.0 + 3.0 * w), 4.6, 3.8, Paw::Floor, false),
        lm((86.0, 92.0), (104.0 + 3.0 * w, 104.0 - 3.0 * w), 4.6, 3.8, Paw::Floor, true),
    ];
    p.head = Head { x: 44.0, y: 58.0, r: 22.0, tilt: -10.0 + 3.0 * w, yaw: 25.0, lx: 0.0, ly: 0.0, up: 0.0, sx: 1.0, sy: 1.0 };
    p.expr = Expr::Surprised;
    p
}

fn jump() -> Pose {
    let mut p = Pose::base();
    p.tail = [(88.0, 96.0), (102.0, 100.0), (113.0, 96.0), (119.0, 86.0)];
    p.body = [68.0, 88.0, 24.0, 14.0, -32.0];
    p.limbs = [
        lm((54.0, 80.0), (30.0, 70.0), 4.6, 3.8, Paw::Ball, false),
        lm((58.0, 76.0), (38.0, 62.0), 4.6, 3.8, Paw::Ball, true),
        lm((82.0, 100.0), (96.0, 122.0), 4.6, 3.8, Paw::Floor, false),
        lm((86.0, 96.0), (102.0, 116.0), 4.6, 3.8, Paw::Floor, true),
    ];
    p.head = Head { x: 42.0, y: 56.0, r: 21.0, tilt: -18.0, yaw: 25.0, lx: 0.0, ly: 0.0, up: 0.0, sx: 1.0, sy: 1.0 };
    p.expr = Expr::Happy;
    p
}

fn squash(sq: f32) -> Pose {
    let by = 99.0 + 12.0 * sq;
    let mut p = Pose::base();
    p.tail = [(92.0, by - 4.0), (104.0, by - 12.0 + 8.0 * sq), (108.0 + 4.0 * sq, by - 26.0 + 14.0 * sq), (102.0 + 10.0 * sq, by - 39.0 + 20.0 * sq)];
    p.body = [72.0, by, 24.0 + 4.0 * sq, 16.0 - 4.0 * sq, -4.0 + 4.0 * sq];
    p.limbs = [
        lm((56.0, by + 5.0), (54.0 - 4.0 * sq, 124.0), 4.6, 3.8, Paw::Floor, false),
        lm((61.0, by + 3.0), (60.0 - 3.0 * sq, 124.0), 4.6, 3.8, Paw::Floor, true),
        lm((86.0, by + 5.0), (86.0 + 4.0 * sq, 124.0), 4.6, 3.8, Paw::Floor, false),
        lm((91.0, by + 3.0), (92.0 + 3.0 * sq, 124.0), 4.6, 3.8, Paw::Floor, true),
    ];
    p.head = Head { x: 44.0 - 2.0 * sq, y: by - 26.0 + 4.0 * sq, r: 22.0, tilt: 0.0, yaw: 25.0, lx: 0.0, ly: 0.0, up: 0.0, sx: 1.0 + 0.06 * sq, sy: 1.0 - 0.1 * sq };
    p.expr = if sq > 0.5 { Expr::Strain } else { Expr::Normal };
    p
}

fn climb(th: f32, rest: bool) -> Pose {
    let (s1, s2) = (th.sin(), (th + PI).sin());
    let by = 100.0 + 1.2 * (2.0 * th).cos();
    let mut p = Pose::base();
    p.tail = [(92.0, by + 14.0), (103.0 + 2.0 * s1, by + 21.0), (112.0 + 3.0 * s1, by + 14.0), (114.0 + 4.0 * s1, by + 1.0)];
    p.tail_w = 7.5;
    p.body = [86.0, by, 14.0, 20.0, 0.0];
    p.limbs = [
        lm((80.0, by - 14.0), (66.0, 46.0 - 9.0 * s1), 4.3, 3.5, Paw::Ball, false),
        lm((84.0, by - 16.0), (67.0, 52.0 - 9.0 * s2), 4.3, 3.5, Paw::Ball, true),
        lm((78.0, by + 12.0), (67.0, 118.0 - 4.0 * s2.max(0.0)), 5.0, 4.0, Paw::Ball, false),
        lm((88.0, by + 14.0), (68.0, 121.0 - 4.0 * s1.max(0.0)), 5.0, 4.0, Paw::Ball, true),
    ];
    p.head = Head { x: 89.0, y: by - 30.0, r: 20.0, tilt: -14.0 - 3.0 * s1, yaw: 40.0, lx: -1.0, ly: -1.0, up: 0.0, sx: 1.0, sy: 1.0 };
    p.expr = if rest { Expr::Sleep } else { Expr::Normal };
    p
}

fn ceiling(th: f32) -> Pose {
    let s1 = th.sin();
    let (l, r) = (40.0 - 10.0 * s1, 86.0 - 10.0 * (th + PI).sin());
    let bx = 64.0 - 2.0 * s1;
    let sw = 3.0 * (th + 0.8).sin();
    let mut p = Pose::base();
    p.tail = [(bx + 8.0, 110.0), (bx + 14.0 + sw * 0.5, 112.0), (bx + 19.0 + sw, 115.0), (bx + 27.0 + sw * 1.5, 123.0)];
    p.tail_w = 6.5;
    p.body = [bx, 103.0, 15.0, 16.0, sw * 0.6];
    p.belly = Belly::Front;
    p.limbs = [
        lm((bx - 11.0, 92.0), (l, 50.0), 4.5, 3.6, Paw::Ball, true),
        lm((bx + 11.0, 92.0), (r, 50.0), 4.5, 3.6, Paw::Ball, true),
        lm((bx - 6.0, 112.0), (bx - 8.0 + sw, 124.0), 4.5, 3.8, Paw::Ball, false),
        lm((bx + 6.0, 112.0), (bx + 8.0 + sw, 124.0), 4.5, 3.8, Paw::Ball, false),
    ];
    p.head = Head { x: bx, y: 72.0, r: 21.0, tilt: -2.0 * s1, yaw: 12.0, lx: 0.0, ly: -1.0, up: 0.0, sx: 1.0, sy: 1.0 };
    p
}

/// Sitting on an edge (y = 112): 0 legs out, 1 legs down, 2 swinging (th).
fn edge(mode: u8, th: f32) -> Pose {
    let (a, b) = (th.sin(), (th + PI).sin());
    let (l1, l2) = match mode {
        0 => ((36.0, 108.0), (44.0, 111.0)),
        1 => ((55.0, 126.0), (73.0, 126.0)),
        _ => ((55.0 - 9.0 * a.max(0.0), 126.0 - 10.0 * a.max(0.0)), (73.0 - 9.0 * b.max(0.0), 126.0 - 10.0 * b.max(0.0))),
    };
    let mut p = Pose::base();
    p.tail = [(76.0, 108.0), (81.0, 112.0), (85.0 + a, 116.0), (88.0 + 2.0 * a, 126.0)];
    p.tail_w = 6.5;
    p.body = [64.0, 96.0, 17.0, 17.0, 0.0];
    p.belly = Belly::Front;
    p.limbs = [
        lm((57.0, 94.0), (55.0, 110.0), 4.5, 3.8, Paw::Ball, false),
        lm((71.0, 94.0), (73.0, 110.0), 4.5, 3.8, Paw::Ball, false),
        lm((56.0, 108.0), l1, 5.0, 4.0, Paw::Ball, false),
        lm((72.0, 108.0), l2, 5.0, 4.0, Paw::Ball, false),
    ];
    p.head = Head { x: 62.0, y: 60.0, r: 23.0, tilt: if mode == 2 { 3.0 * a } else { 0.0 }, yaw: 12.0, lx: 0.0, ly: 0.0, up: 0.0, sx: 1.0, sy: 1.0 };
    p.expr = if mode == 0 { Expr::Happy } else { Expr::Normal };
    p
}

fn upright(yaw: f32, rise: f32, breath: f32) -> Pose {
    let k = 1.0 - rise;
    let by = 96.0 + k * 10.0;
    let mut p = Pose::base();
    p.tail = [(70.0, 118.0), (88.0, 124.0), (104.0, 122.0), (114.0, 114.0)];
    p.tail_w = 8.0;
    p.body = [64.0 - k * 4.0, by - breath * 0.4, 15.0 + k * 4.0, 22.0 - k * 4.0 + breath * 0.5, -k * 40.0];
    p.belly = Belly::Front;
    p.limbs = [
        lm((57.0, by - 12.0), (55.0 - k * 6.0, by + 2.0 + k * 16.0), 3.8, 3.3, Paw::Ball, false),
        lm((70.0, by - 12.0), (72.0 - k * 6.0, by + 2.0 + k * 16.0), 3.8, 3.3, Paw::Ball, false),
        lm((58.0, 114.0), (55.0, 124.0), 5.0, 4.2, Paw::Floor, false),
        lm((71.0, 114.0), (75.0, 124.0), 5.0, 4.2, Paw::Floor, false),
    ];
    p.head = Head { x: 63.0 - k * 12.0, y: 58.0 + k * 16.0 - breath * 0.8, r: 22.0, tilt: 0.0, yaw, lx: 0.0, ly: 0.0, up: 0.0, sx: 1.0, sy: 1.0 };
    p
}

fn bow(yawn: bool) -> Pose {
    let mut p = Pose::base();
    p.tail = [(96.0, 88.0), (106.0, 76.0), (108.0, 62.0), (102.0, 51.0)];
    p.body = [74.0, 100.0, 26.0, 14.0, 16.0];
    p.limbs = [
        lm((52.0, 108.0), (26.0, 124.0), 4.6, 3.8, Paw::Floor, false),
        lm((56.0, 106.0), (36.0, 124.0), 4.6, 3.8, Paw::Floor, true),
        lm((88.0, 98.0), (88.0, 124.0), 4.6, 3.8, Paw::Floor, false),
        lm((92.0, 96.0), (94.0, 124.0), 4.6, 3.8, Paw::Floor, true),
    ];
    p.head = Head { x: 38.0, y: 99.0, r: 21.0, tilt: 10.0, yaw: 25.0, lx: 0.0, ly: 0.0, up: 0.0, sx: 1.0, sy: 1.0 };
    p.expr = if yawn { Expr::Yawn } else { Expr::Normal };
    p
}

// ------------------------------------------------------------------ what the brain shows

/// The pose a picture of the Shimeji config stands for.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Stand,
    Walk,
    Run,
    Sit,
    SitYawn,
    LookUp,
    Spin,
    Lie,
    Nap,
    Creep,
    Held,
    Kick,
    Fall,
    Jump,
    Land,
    Climb,
    WallHold,
    Ceil,
    CeilHold,
    EdgeOut,
    EdgeDown,
    Dangle,
    Upright,
    Scratch,
    Groom,
    Bow,
    BowYawn,
    Dizzy,
    Happy,
}

/// Names a picture file (shime12.png, momo_walk3.png...) as a pose.
pub fn kind_of(file: &str) -> Kind {
    let n = file.trim_end_matches(".png").trim_start_matches("momo_");
    let digits: String = n.chars().filter(|c| c.is_ascii_digit()).collect();
    let word: String = n.chars().filter(|c| !c.is_ascii_digit()).collect();
    let num: u32 = digits.parse().unwrap_or(0);
    use Kind::*;
    match word.as_str() {
        "shime" => match num {
            1 => Stand,
            2 | 3 => Walk,
            4 => Fall,
            5..=10 => Held,
            11 => Sit,
            12 | 14 => Climb,
            13 => WallHold,
            15..=17 => Spin,
            18 | 19 => Land,
            20 => Creep,
            21 => Lie,
            22 => Jump,
            23 => CeilHold,
            24 | 25 => Ceil,
            26..=29 => LookUp,
            30 => EdgeOut,
            31 => EdgeDown,
            32 | 33 => Dangle,
            34..=37 => Upright,
            38..=41 => Creep,
            42 | 44 | 45 => Land,
            _ => Happy,
        },
        "walk" => Walk,
        "run" => Run,
        "idle" | "idleblink" | "idlelook" => Stand,
        "sit" | "sitblink" | "tosit" => Sit,
        "sityawn" => SitYawn,
        "lookup" | "lookupblink" => LookUp,
        "spin" => Spin,
        "nap" => Nap,
        "creep" => Creep,
        "held" | "heldblink" | "heldsway" => Held,
        "kick" => Kick,
        "fall" => Fall,
        "land" => Land,
        "climb" => Climb,
        "wallhold" | "wallblink" => WallHold,
        "ceil" => Ceil,
        "ceilhold" | "ceilblink" => CeilHold,
        "dangle" => Dangle,
        "rise" | "upright" | "uprightblink" => Upright,
        "scratch" => Scratch,
        "groom" => Groom,
        "bow" => Bow,
        "bowyawn" => BowYawn,
        "dizzy" => Dizzy,
        _ => Stand,
    }
}

impl Kind {
    /// Stands still enough to look at things and breathe.
    fn calm(self) -> bool {
        matches!(self, Kind::Stand | Kind::Sit | Kind::LookUp | Kind::Upright | Kind::WallHold | Kind::CeilHold | Kind::EdgeDown | Kind::EdgeOut | Kind::Happy)
    }
}

// ------------------------------------------------------------------ the rig

const TN: usize = 9;

/// What the rig needs to know each frame.
pub struct Input {
    pub kind: Kind,
    /// Where his feet are on screen (DIPs), and where that is in the 128 frame.
    pub anchor: V,
    pub img_anchor: V,
    pub look_right: bool,
    pub cursor: V,
    pub dt: f32,
}

pub struct Rig {
    cur: Vec<f32>,
    vel: Vec<f32>,
    pub pose: Pose,
    tail: [V; TN],
    tail_v: [V; TN],
    t: f32,
    kind: Kind,
    kind_t: f32,
    phase: f32,
    last_anchor: Option<V>,
    last_img: V,
    speed: f32,
    /// 1 facing left .. -1 facing right (squashes through 0 when he turns)
    pub face: f32,
    face_v: f32,
    blink: f32,
    next_blink: f32,
    swing: f32,
    swing_v: f32,
    seed: u32,
    /// Two legs (the 3D design) instead of four.
    biped: bool,
}

fn smooth(pts: &[V; 4], n: usize) -> Vec<V> {
    // Catmull-Rom through the four points, n samples
    let p = [pts[0], pts[0], pts[1], pts[2], pts[3], pts[3]];
    let mut out = Vec::with_capacity(n);
    for k in 0..n {
        let u = k as f32 / (n - 1) as f32 * 3.0;
        let seg = (u.floor() as usize).min(2);
        let t = u - seg as f32;
        let (p0, p1, p2, p3) = (p[seg], p[seg + 1], p[seg + 2], p[seg + 3]);
        let f = |a: f32, b: f32, c: f32, d: f32| {
            0.5 * (2.0 * b + (-a + c) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (-a + 3.0 * b - 3.0 * c + d) * t * t * t)
        };
        out.push((f(p0.0, p1.0, p2.0, p3.0), f(p0.1, p1.1, p2.1, p3.1)));
    }
    out
}

fn wrap180(a: f32) -> f32 {
    (a + 180.0).rem_euclid(360.0) - 180.0
}

impl Rig {
    pub fn new() -> Rig {
        let pose = quad(gait(0.0, 0.0, 0.0), 0.0, 0.0, 0.0, -4.0, false, 0.0, Expr::Normal);
        let tl = smooth(&pose.tail, TN);
        let mut tail = [(0.0, 0.0); TN];
        tail.copy_from_slice(&tl);
        Rig {
            cur: pose.to_vec(),
            vel: vec![0.0; pose.to_vec().len()],
            pose,
            tail,
            tail_v: [(0.0, 0.0); TN],
            t: 0.0,
            kind: Kind::Stand,
            kind_t: 0.0,
            phase: 0.0,
            last_anchor: None,
            last_img: (64.0, 128.0),
            speed: 0.0,
            face: 1.0,
            face_v: 0.0,
            blink: 0.0,
            next_blink: 2.0,
            swing: 0.0,
            swing_v: 0.0,
            seed: 0x9e37_79b9,
            biped: false,
        }
    }

    /// Momo on two legs.
    pub fn new_biped() -> Rig {
        let mut r = Rig::new();
        r.biped = true;
        let pose = b_stand(0.0);
        let tl = smooth(&pose.tail, TN);
        r.tail.copy_from_slice(&tl);
        r.cur = pose.to_vec();
        r.pose = pose;
        r
    }

    fn rand(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed % 10000) as f32 / 10000.0
    }

    /// The pose he is aiming for right now.
    fn target(&self, inp: &Input, moved: V) -> Pose {
        let t = self.t;
        let kt = self.kind_t;
        let br = 0.5 + 0.5 * (t * 2.4).sin();
        let sway = 2.5 * (t * 1.3).sin();
        use Kind::*;
        let mut p = match self.kind {
            Stand | Happy => {
                let mut p = quad(gait(0.0, 0.0, 0.0), 0.0, br, sway, -4.0, false, 0.0, if self.kind == Happy { Expr::Happy } else { Expr::Normal });
                // shift weight now and then
                p.body[0] += 0.8 * (t * 0.7).sin();
                p
            }
            Walk => {
                let th = self.phase;
                let mut p = quad(gait(th, 9.0, 4.0), 0.7 * (2.0 * th).cos() - 0.4, 0.0, 3.0 * th.sin(), -4.0, false, 0.0, Expr::Normal);
                p.head.y += -0.5 * (2.0 * th).cos();
                p
            }
            Run => {
                let th = self.phase;
                quad(gait(th, 8.0, 6.0), -1.6 * th.sin().abs(), 0.0, 2.0 * th.sin(), -6.0 + 4.0 * th.sin(), true, -4.0, Expr::Normal)
            }
            Sit => sit(8.0, 0.0, Expr::Normal, 0.0, br, sway * 1.2),
            SitYawn => sit(8.0, -6.0, Expr::Yawn, 0.5, br, sway),
            LookUp => sit(5.0, 0.0, Expr::Normal, 1.0, br, sway),
            Spin => sit(kt * 300.0, 0.0, Expr::Normal, 0.4, br * 0.5, 0.0),
            Lie => lie(br, false),
            Nap => {
                let mut p = lie(0.5 + 0.5 * (t * 1.3).sin(), true);
                p.zzz = 1.0;
                p
            }
            Creep => creep(self.phase),
            Held | Kick => {
                let mut p = held(self.swing, if self.kind == Kick { 1.0 } else { 0.0 }, t, if self.kind == Kick { Expr::Strain } else { Expr::Normal });
                p.head.ly = 0.5;
                p
            }
            Fall => fall((t * 14.0).sin()),
            Jump => jump(),
            Land => squash((1.0 - kt * 5.0).max(0.0)),
            Climb => climb(self.phase, false),
            WallHold => climb(0.0, false),
            Ceil => ceiling(self.phase),
            CeilHold => {
                let mut p = ceiling(0.3 * (t * 1.1).sin());
                p.tail[3].0 += 2.0 * (t * 1.7).sin();
                p
            }
            EdgeOut => edge(0, 0.0),
            EdgeDown => edge(1, 0.0),
            Dangle => edge(2, t * 4.0),
            Upright => {
                let rise = (kt * 5.0).min(1.0);
                upright(25.0 * (t * 0.9).sin().signum() * ((t * 0.9).sin().abs()).sqrt(), rise, br)
            }
            Scratch => {
                let mut p = sit(20.0, -14.0, Expr::Happy, 0.0, 0.0, 0.0);
                let k = 0.5 + 0.5 * (t * 30.0).sin();
                p.limbs[2] = lm((52.0, 114.0), (41.0, 48.0 + 6.0 * k), 5.0, 3.8, Paw::Ball, false);
                p.limbs[2].bend = 12.0;
                p
            }
            Groom => {
                let k = (t * 9.0).sin();
                let mut p = sit(12.0, 5.0 * k, Expr::Sleep, 0.0, 0.0, 0.0);
                p.limbs[0] = lm((58.0, 98.0), (51.0 + 3.0 * k, 76.0 - 2.0 * k), 3.9, 3.4, Paw::Ball, false);
                p.limbs[1] = lm((70.0, 98.0), (68.0 - 3.0 * k, 79.0 + 2.0 * k), 3.9, 3.4, Paw::Ball, false);
                p.arms_front = true;
                p
            }
            Bow => bow(false),
            BowYawn => bow(true),
            Dizzy => {
                let w = (t * 6.0).sin();
                let mut p = sit(8.0, 12.0 * w, Expr::Dizzy, 0.0, 0.0, 0.0);
                p.head.x += 2.0 * w;
                p.stars = 1.0;
                p
            }
        };
        // lean into his speed (and a little stretch when running)
        if matches!(self.kind, Walk | Run | Creep) {
            p.body[4] += (-self.speed * 0.6).clamp(-6.0, 0.0);
        }
        // look at the pointer when he is calm and it is near
        if self.kind.calm() {
            let face = if inp.look_right { -1.0 } else { 1.0 };
            let hx = inp.anchor.0 + (p.head.x - inp.img_anchor.0) * face;
            let hy = inp.anchor.1 + (p.head.y - inp.img_anchor.1);
            let (dx, dy) = (inp.cursor.0 - hx, inp.cursor.1 - hy);
            let d = (dx * dx + dy * dy).sqrt();
            if d < 500.0 && d > 1.0 {
                let fwd = -dx * face; // > 0: in front of him
                p.head.lx = (-fwd / d).clamp(-1.0, 1.0) * if fwd > 0.0 { 1.0 } else { 0.4 };
                p.head.ly = (dy / d).clamp(-1.0, 1.0);
                p.head.up = (-dy / 300.0).clamp(0.0, 1.0);
                p.head.tilt += (dy / d * 10.0).clamp(-8.0, 8.0) * if fwd > 0.0 { -1.0 } else { 1.0 };
                if fwd < -40.0 {
                    // behind him: he turns his head round towards it
                    p.head.yaw = -20.0;
                }
            }
        }
        let _ = moved;
        p
    }

    /// Moves the rig on by `inp.dt` seconds.
    pub fn update(&mut self, inp: &Input) {
        let dt = inp.dt.clamp(0.001, 0.05);
        self.t += dt;
        if inp.kind != self.kind {
            self.kind = inp.kind;
            self.kind_t = 0.0;
        } else {
            self.kind_t += dt;
        }
        // the frame moved under him (another anchor in the picture): keep him in place on screen
        let shift = (inp.img_anchor.0 - self.last_img.0, inp.img_anchor.1 - self.last_img.1);
        if shift != (0.0, 0.0) {
            let mask = Pose::pos_mask();
            for (i, m) in mask.iter().enumerate() {
                match m {
                    1 => self.cur[i] += shift.0,
                    2 => self.cur[i] += shift.1,
                    _ => {}
                }
            }
            for p in &mut self.tail {
                p.0 += shift.0;
                p.1 += shift.1;
            }
            self.last_img = inp.img_anchor;
        }
        // how far he moved on screen since the last frame
        let moved = match self.last_anchor {
            Some(a) => (inp.anchor.0 - a.0, inp.anchor.1 - a.1),
            None => (0.0, 0.0),
        };
        self.last_anchor = Some(inp.anchor);
        let teleport = moved.0.abs() + moved.1.abs() > 80.0;
        let dist = if teleport { 0.0 } else { (moved.0 * moved.0 + moved.1 * moved.1).sqrt() };
        self.speed += ((dist / dt / 50.0) - self.speed) * (dt * 8.0).min(1.0);
        // the gait follows the ground he covers
        let stride = match self.kind {
            Kind::Walk => if self.biped { 30.0 } else { 36.0 },
            Kind::Run => if self.biped { 34.0 } else { 32.0 },
            Kind::Creep => 26.0,
            Kind::Climb | Kind::Ceil => 24.0,
            _ => 0.0,
        };
        if stride > 0.0 {
            self.phase += dist / stride * 2.0 * PI;
            if dist == 0.0 && matches!(self.kind, Kind::Walk | Kind::Run) {
                // waiting at a pause: ease the legs home
                self.phase += 0.0;
            }
        }
        // held: swings like a pendulum behind the pointer
        if matches!(self.kind, Kind::Held | Kind::Kick) {
            let push = if teleport { 0.0 } else { moved.0 * if inp.look_right { -1.0 } else { 1.0 } };
            self.swing_v += (-self.swing * 60.0 - self.swing_v * 5.0) * dt + push * 2.5;
            self.swing += self.swing_v * dt;
            self.swing = self.swing.clamp(-40.0, 40.0);
        } else {
            self.swing *= 0.8;
            self.swing_v = 0.0;
        }

        let mut target = if self.biped { self.target_biped(inp) } else { self.target(inp, moved) };
        // blink
        self.next_blink -= dt;
        if self.next_blink <= 0.0 {
            self.blink = 0.13;
            self.next_blink = 1.8 + self.rand() * 4.5;
        }
        if self.blink > 0.0 {
            self.blink -= dt;
            if matches!(target.expr, Expr::Normal | Expr::Surprised) {
                target.expr = Expr::Sleep;
            }
        }

        // springs towards the target
        let tv = target.to_vec();
        if self.cur.len() != tv.len() {
            self.cur = tv.clone();
            self.vel = vec![0.0; tv.len()];
        }
        // the head turns the short way round
        let yaw_i = 9;
        self.cur[yaw_i] = tv[yaw_i] + wrap180(self.cur[yaw_i] - tv[yaw_i]);
        let (w, z) = (if matches!(self.kind, Kind::Held | Kind::Kick) { 26.0 } else { 17.0 }, 0.72);
        for i in 0..tv.len() {
            let a = w * w * (tv[i] - self.cur[i]) - 2.0 * z * w * self.vel[i];
            self.vel[i] += a * dt;
            self.cur[i] += self.vel[i] * dt;
        }
        let mut pose = target.clone();
        pose.set_vec(&self.cur);
        self.pose = pose;

        // the tail: a chain of springs, stiff at the root and loose at the tip, that the
        // body drags along (it lags when he moves, swings when he stops)
        let goal = smooth(&self.pose.tail, TN);
        let drag = if teleport { (0.0, 0.0) } else { (moved.0 * if inp.look_right { -1.0 } else { 1.0 }, moved.1) };
        for i in 0..TN {
            let f = i as f32 / (TN - 1) as f32;
            let k = 900.0 * (1.0 - f) + 70.0 * f;
            let c = 2.0 * k.sqrt() * 0.55;
            let p = &mut self.tail[i];
            let v = &mut self.tail_v[i];
            if i == 0 {
                *p = goal[0];
                *v = (0.0, 0.0);
                continue;
            }
            // inertia: the body moved, the tail stays behind for a moment
            p.0 -= drag.0 * f;
            p.1 -= drag.1 * f * 0.6;
            v.0 += (k * (goal[i].0 - p.0) - c * v.0) * dt;
            v.1 += (k * (goal[i].1 - p.1) - c * v.1 + 30.0 * f) * dt;
            p.0 += v.0 * dt;
            p.1 += v.1 * dt;
        }
        // keep the links about their length (no stretching)
        for i in 1..TN {
            let (a, b) = (self.tail[i - 1], self.tail[i]);
            let want = ((goal[i].0 - goal[i - 1].0).powi(2) + (goal[i].1 - goal[i - 1].1).powi(2)).sqrt();
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let d = (dx * dx + dy * dy).sqrt().max(0.001);
            let s = (want / d).clamp(0.8, 1.2);
            self.tail[i] = (a.0 + dx * s, a.1 + dy * s);
        }

        // turning round: squash through the middle, quickly
        let face_goal = if inp.look_right { -1.0 } else { 1.0 };
        let (fw, fz) = (30.0, 0.9);
        self.face_v += (fw * fw * (face_goal - self.face) - 2.0 * fz * fw * self.face_v) * dt;
        self.face += self.face_v * dt;
        self.face = self.face.clamp(-1.0, 1.0);
        if self.face.abs() < 0.75 {
            // mid-turn: he is facing us
            self.pose.head.yaw *= self.face.abs() / 0.75;
        }
    }

    /// The pose the brain shows now.
    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// The tail as drawn this frame.
    pub fn tail(&self) -> &[V] {
        &self.tail
    }

    /// Is this frame-space point on him (for clicks)?
    pub fn hit(&self, q: V) -> bool {
        let p = &self.pose;
        let inside = |c: V, rx: f32, ry: f32| ((q.0 - c.0) / rx).powi(2) + ((q.1 - c.1) / ry).powi(2) <= 1.0;
        if inside((p.body[0], p.body[1]), p.body[2] + 2.0, p.body[3] + 2.0) || inside((p.head.x, p.head.y), p.head.r * 1.15, p.head.r * 1.05) {
            return true;
        }
        for l in &p.limbs {
            for k in 0..=6 {
                let f = k as f32 / 6.0;
                let c = (l.hip.0 + (l.foot.0 - l.hip.0) * f, l.hip.1 + (l.foot.1 - l.hip.1) * f);
                if l.r1 > 0.5 && inside(c, l.r1 + 1.5, l.r1 + 1.5) {
                    return true;
                }
            }
        }
        self.tail.iter().any(|c| inside(*c, p.tail_w, p.tail_w))
    }
}

// ------------------------------------------------------------------ drawing

/// Draws with Direct2D on any render target (the screen, or a picture in tests).
pub struct Paint<'a> {
    pub rt: &'a ID2D1RenderTarget,
    pub f: &'a ID2D1Factory,
    round: Option<ID2D1StrokeStyle>,
}

fn col(c: Col) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: c.0 as f32 / 255.0, g: c.1 as f32 / 255.0, b: c.2 as f32 / 255.0, a: c.3 }
}

fn ell_pts(c: V, rx: f32, ry: f32, rot: f32, n: usize) -> Vec<V> {
    let (s, co) = rot.to_radians().sin_cos();
    (0..n)
        .map(|i| {
            let a = 2.0 * PI * i as f32 / n as f32;
            let (x, y) = (rx * a.cos(), ry * a.sin());
            (c.0 + x * co - y * s, c.1 + x * s + y * co)
        })
        .collect()
}

fn area(p: &[V]) -> f32 {
    let mut a = 0.0;
    for i in 0..p.len() {
        let (x1, y1) = p[i];
        let (x2, y2) = p[(i + 1) % p.len()];
        a += x1 * y2 - x2 * y1;
    }
    a / 2.0
}

/// The part of `subject` inside the convex polygon `clip`.
fn clip(subject: &[V], clip: &[V]) -> Vec<V> {
    let sign = if area(clip) >= 0.0 { 1.0 } else { -1.0 };
    let mut out: Vec<V> = subject.to_vec();
    for i in 0..clip.len() {
        if out.is_empty() {
            break;
        }
        let (a, b) = (clip[i], clip[(i + 1) % clip.len()]);
        let side = |p: V| ((b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)) * sign;
        let input = std::mem::take(&mut out);
        for j in 0..input.len() {
            let (p, q) = (input[j], input[(j + 1) % input.len()]);
            let (sp, sq) = (side(p), side(q));
            if sp >= 0.0 {
                out.push(p);
            }
            if (sp >= 0.0) != (sq >= 0.0) {
                let t = sp / (sp - sq);
                out.push((p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t));
            }
        }
    }
    out
}

fn quad_line(a: V, b: V, w: f32) -> Vec<V> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l = (dx * dx + dy * dy).sqrt().max(0.001);
    let (nx, ny) = (-dy / l * w / 2.0, dx / l * w / 2.0);
    vec![(a.0 + nx, a.1 + ny), (b.0 + nx, b.1 + ny), (b.0 - nx, b.1 - ny), (a.0 - nx, a.1 - ny)]
}

impl<'a> Paint<'a> {
    pub fn new(rt: &'a ID2D1RenderTarget, f: &'a ID2D1Factory) -> Paint<'a> {
        let round = unsafe {
            f.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES {
                    startCap: D2D1_CAP_STYLE_ROUND,
                    endCap: D2D1_CAP_STYLE_ROUND,
                    dashCap: D2D1_CAP_STYLE_ROUND,
                    lineJoin: D2D1_LINE_JOIN_ROUND,
                    miterLimit: 10.0,
                    dashStyle: D2D1_DASH_STYLE_SOLID,
                    dashOffset: 0.0,
                },
                None,
            )
            .ok()
        };
        Paint { rt, f, round }
    }

    fn path(&self, pts: &[V], closed: bool) -> Option<windows::Win32::Graphics::Direct2D::ID2D1PathGeometry> {
        if pts.len() < 2 {
            return None;
        }
        unsafe {
            let path = self.f.CreatePathGeometry().ok()?;
            let sink = path.Open().ok()?;
            sink.SetFillMode(D2D1_FILL_MODE_WINDING);
            sink.BeginFigure(Vector2 { X: pts[0].0, Y: pts[0].1 }, if closed { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW });
            for p in &pts[1..] {
                sink.AddLine(Vector2 { X: p.0, Y: p.1 });
            }
            sink.EndFigure(if closed { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
            sink.Close().ok()?;
            Some(path)
        }
    }

    fn fill(&self, pts: &[V], c: Col) {
        if pts.len() < 3 {
            return;
        }
        unsafe {
            let (Some(g), Ok(b)) = (self.path(pts, true), self.rt.CreateSolidColorBrush(&col(c), None)) else { return };
            self.rt.FillGeometry(&g, &b, None);
        }
    }

    fn stroke(&self, pts: &[V], c: Col, w: f32, closed: bool) {
        unsafe {
            let (Some(g), Ok(b)) = (self.path(pts, closed), self.rt.CreateSolidColorBrush(&col(c), None)) else { return };
            self.rt.DrawGeometry(&g, &b, w, self.round.as_ref());
        }
    }

    /// Fills with a soft radial gradient: `inner` at `c` fading to `outer` at the edges.
    fn fill_grad(&self, pts: &[V], c: V, rx: f32, ry: f32, inner: Col, outer: Col) {
        if pts.len() < 3 {
            return;
        }
        unsafe {
            let stops = [
                D2D1_GRADIENT_STOP { position: 0.0, color: col(inner) },
                D2D1_GRADIENT_STOP { position: 1.0, color: col(outer) },
            ];
            let Ok(coll) = self.rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else { return };
            let Ok(b) = self.rt.CreateRadialGradientBrush(
                &D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES { center: Vector2 { X: c.0, Y: c.1 }, gradientOriginOffset: Vector2 { X: 0.0, Y: 0.0 }, radiusX: rx, radiusY: ry },
                None,
                &coll,
            ) else {
                return;
            };
            let Some(g) = self.path(pts, true) else { return };
            self.rt.FillGeometry(&g, &b, None);
        }
    }

    fn ellipse(&self, c: V, rx: f32, ry: f32, col_: Col) {
        unsafe {
            let Ok(b) = self.rt.CreateSolidColorBrush(&col(col_), None) else { return };
            self.rt.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: c.0, Y: c.1 }, radiusX: rx.max(0.01), radiusY: ry.max(0.01) }, &b);
        }
    }

    fn seg(&self, a: V, b: V, w: f32, c: Col) {
        unsafe {
            let Ok(br) = self.rt.CreateSolidColorBrush(&col(c), None) else { return };
            self.rt.DrawLine(Vector2 { X: a.0, Y: a.1 }, Vector2 { X: b.0, Y: b.1 }, &br, w, self.round.as_ref());
        }
    }

    /// An outlined shape: the outline first (wider), then the fill on top.
    fn blob(&self, pts: &[V], c: Col) {
        self.stroke(pts, LINE, OL * 2.0, true);
        self.fill(pts, c);
    }

    fn limb(&self, l: &Limb) {
        if l.r1 < 0.3 {
            return;
        }
        let (r1, r2) = (l.r1 * LEG_FAT, l.r2 * LEG_FAT);
        let k = l.knee();
        let c = if l.far { DARK_FAR } else { DARK };
        let paw = |p: &Self, extra: f32, cc: Col| match l.paw {
            Paw::Floor => p.ellipse((l.foot.0 - 1.6, l.foot.1 + 0.2), r2 + 1.6 + extra, r2 * 0.72 + extra, cc),
            Paw::Ball => p.ellipse(l.foot, r2 + 0.8 + extra, r2 + 0.8 + extra, cc),
            Paw::Sole => p.ellipse(l.foot, r2 + 1.6 + extra, r2 + 1.2 + extra, cc),
            Paw::No => {}
        };
        // outline pass
        self.seg(l.hip, k, (r1 + OL) * 2.0, LINE);
        self.seg(k, l.foot, (r2 + OL) * 2.0, LINE);
        paw(self, OL, LINE);
        // fill
        self.seg(l.hip, k, r1 * 2.0, c);
        self.seg(k, l.foot, r2 * 2.0, c);
        paw(self, 0.0, c);
        // a soft light down the front of the leg
        if !l.far {
            self.seg((l.hip.0 - r1 * 0.35, l.hip.1), (k.0 - r2 * 0.35, k.1), r1 * 0.55, (DARK_LT.0, DARK_LT.1, DARK_LT.2, 0.55));
        }
        // pink pads
        if l.paw == Paw::Sole && !l.far {
            let (fx, fy) = l.foot;
            self.ellipse((fx, fy + r2 * 0.25), r2 * 0.62, r2 * 0.5, PAD);
            for (dx, dy) in [(-0.75, -0.55), (0.0, -0.8), (0.75, -0.55)] {
                self.ellipse((fx + dx * r2, fy + dy * r2), r2 * 0.24, r2 * 0.24, PAD);
            }
        }
    }

    fn tail(&self, pts: &[V], w: f32) {
        // a smooth outline around the chain: one shape, striped in bands
        let mut dense: Vec<V> = Vec::new();
        for i in 0..pts.len() - 1 {
            for k in 0..5 {
                let f = k as f32 / 5.0;
                dense.push((pts[i].0 + (pts[i + 1].0 - pts[i].0) * f, pts[i].1 + (pts[i + 1].1 - pts[i].1) * f));
            }
        }
        dense.push(*pts.last().unwrap());
        let n = dense.len();
        let radius = |i: usize| {
            let t = i as f32 / (n - 1) as f32;
            w * 1.25 * (0.72 + 0.55 * (PI * (t * 1.05).min(1.0)).sin())
        };
        // normals along the chain
        let mut left = Vec::with_capacity(n);
        let mut right = Vec::with_capacity(n);
        for i in 0..n {
            let (a, b) = (dense[i.saturating_sub(1)], dense[(i + 1).min(n - 1)]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let l = (dx * dx + dy * dy).sqrt().max(0.001);
            let (nx, ny) = (-dy / l, dx / l);
            let r = radius(i);
            left.push((dense[i].0 + nx * r, dense[i].1 + ny * r));
            right.push((dense[i].0 - nx * r, dense[i].1 - ny * r));
        }
        let cap = |c: V, from: V, steps: usize| -> Vec<V> {
            // a half circle around c starting at `from`
            let (dx, dy) = (from.0 - c.0, from.1 - c.1);
            let r = (dx * dx + dy * dy).sqrt();
            let a0 = dy.atan2(dx);
            (1..steps).map(|k| {
                let a = a0 - PI * k as f32 / steps as f32;
                (c.0 + r * a.cos(), c.1 + r * a.sin())
            }).collect()
        };
        let mut outline: Vec<V> = left.clone();
        outline.extend(cap(dense[n - 1], left[n - 1], 10));
        outline.extend(right.iter().rev().cloned());
        outline.extend(cap(dense[0], right[0], 10));
        self.stroke(&outline, LINE, OL * 2.0, true);
        self.fill(&outline, RUST);
        // stripes: light bands, and the dark tip
        let lens: Vec<f32> = {
            let mut l = vec![0.0];
            for i in 1..n {
                l.push(l[i - 1] + ((dense[i].0 - dense[i - 1].0).powi(2) + (dense[i].1 - dense[i - 1].1).powi(2)).sqrt());
            }
            l
        };
        let total = lens[n - 1].max(1.0);
        let band = (total / 4.6).max(7.0);
        let strip = |from: usize, to: usize, with_cap: bool| -> Vec<V> {
            let mut s: Vec<V> = left[from..=to].to_vec();
            if with_cap {
                s.extend(cap(dense[to], left[to], 10));
            }
            s.extend(right[from..=to].iter().rev().cloned());
            s
        };
        let mut i = 0;
        while i < n - 1 {
            let k = (lens[i] / band) as i32;
            let mut j = i;
            while j < n - 1 && (lens[j + 1] / band) as i32 == k {
                j += 1;
            }
            let t = lens[i] / total;
            if k % 2 == 1 && t < 0.8 {
                self.fill(&strip(i, (j + 1).min(n - 1), false), TAIL_LT);
            }
            i = j + 1;
        }
        let tip = (0..n).find(|&i| lens[i] / total > 0.84).unwrap_or(n - 1);
        self.fill(&strip(tip, n - 1, true), TAIL_TIP);
    }

    fn body(&self, p: &Pose) {
        let [cx, cy, rx, ry, rot] = p.body;
        let shape = ell_pts((cx, cy), rx, ry, rot, 56);
        let (s, c) = rot.to_radians().sin_cos();
        self.stroke(&shape, LINE, OL * 2.0, true);
        self.fill_grad(&shape, (cx + s * ry * 0.4 - c * rx * 0.2, cy - c * ry * 0.4 - s * rx * 0.2), rx * 1.3, ry * 1.5, RUST_LT, RUST_EDGE);
        match p.belly {
            Belly::Low => {
                let bc = (cx - s * ry * 0.75, cy + c * ry * 0.75);
                let b = ell_pts(bc, rx * 0.95, ry * 0.55, rot, 48);
                self.fill_grad(&clip(&b, &shape), (bc.0, bc.1 - ry * 0.3), rx, ry * 0.8, DARK_LT, DARK);
            }
            Belly::Front => {
                let b = ell_pts((cx, cy + ry * 0.55), rx * 0.6, ry * 0.62, rot, 48);
                self.fill_grad(&clip(&b, &shape), (cx, cy + ry * 0.2), rx * 0.7, ry * 0.9, DARK_LT, DARK);
            }
            Belly::Back => {}
        }
        // soft light on the back
        let h = ell_pts((cx + s * ry * 0.45 - c * rx * 0.25, cy - c * ry * 0.45 - s * rx * 0.25), rx * 0.55, ry * 0.35, rot, 40);
        self.fill(&clip(&h, &shape), RUST_HI);
        // fur flicks along the back
        for k in 0..4 {
            let a = PI * (1.15 + 0.2 * k as f32);
            let (x, y) = (rx * a.cos(), ry * a.sin());
            let (px, py) = (cx + x * c - y * s, cy + x * s + y * c);
            self.seg((px, py), (px + 1.5 * (a - 0.4).cos(), py + 2.2), 0.9, (150, 56, 28, 0.5));
        }
    }

    fn head(&self, p: &Pose, blink_expr: Expr) {
        let h = &p.head;
        let yaw = wrap180(h.yaw);
        let a = yaw.to_radians();
        let (st, ct) = h.tilt.to_radians().sin_cos();
        let back = yaw.abs() > 110.0;
        let r = h.r * HEAD_BIG;
        let at = |u: f32, v: f32| -> V {
            let (u, v) = (u * r * h.sx, v * r * h.sy);
            (h.x + u * ct - v * st, h.y + u * st + v * ct)
        };
        let proj = |u0: f32, v: f32, d: f32| -> (f32, f32, f32) {
            let u = u0 * a.cos() - d * a.sin();
            let fz = (u0 * a.sin() + d * a.cos()) / (u0 * u0 + d * d).sqrt().max(0.3);
            (u, v - h.up * if v > -0.6 { 0.18 } else { 0.05 }, fz)
        };
        let shape = ell_pts((h.x, h.y), r * 1.08 * h.sx, r * 0.93 * h.sy, h.tilt, 64);
        // rounded ears with white fur inside
        let mut ears = Vec::new();
        for side in [-1.0f32, 1.0] {
            let eu = if back { side * 0.66 } else { side * 0.66 * a.cos() - 0.1 * a.sin() };
            let rot = h.tilt + side * 24.0;
            ears.push((
                ell_pts(at(eu, -0.8), r * 0.31 * h.sx, r * 0.36 * h.sy, rot, 32),
                ell_pts(at(eu + side * 0.02, -0.77), r * 0.2 * h.sx, r * 0.25 * h.sy, rot, 28),
                at(eu + side * 0.02, -0.72),
                rot,
            ));
        }
        // fluffy white cheek puffs sticking out at the sides
        let mut puffs: Vec<(V, f32)> = Vec::new();
        if !back {
            for side in [-1.0f32, 1.0] {
                let (_, _, fz) = proj(side * 0.8, 0.4, 0.5);
                if fz < -0.35 {
                    continue;
                }
                for (u, v, k) in [(0.86, 0.26, 0.2), (0.98, 0.44, 0.19), (0.84, 0.58, 0.2), (0.7, 0.66, 0.17)] {
                    puffs.push((at(side * u, v), r * k));
                }
            }
        }
        // outline pass: ears, head and puffs as one shape
        for e in &ears {
            self.stroke(&e.0, LINE, OL * 2.0, true);
        }
        self.stroke(&shape, LINE, OL * 2.0, true);
        for (c, rr) in &puffs {
            self.ellipse(*c, rr + OL, rr + OL, LINE);
        }
        // fills
        for e in &ears {
            self.fill_grad(&e.0, at(0.0, -0.9), r * 1.2, r * 1.0, RUST_LT, RUST_EDGE);
            self.fill(&e.1, if back { DARK } else { CREAM });
            if !back {
                self.fill(&ell_pts(e.2, r * 0.09, r * 0.13, e.3, 20), (232, 214, 200, 1.0));
            }
        }
        self.fill_grad(&shape, at(-0.2, -0.38), r * 1.5, r * 1.35, RUST_LT, RUST_EDGE);
        for (c, rr) in &puffs {
            self.ellipse(*c, *rr, *rr, CREAM);
        }
        // a soft sheen on top
        let hi = ell_pts(at(if back { 0.0 } else { -0.2 }, -0.5), r * 0.5 * h.sx, r * 0.24 * h.sy, h.tilt, 32);
        self.fill(&clip(&hi, &shape), RUST_HI);
        if back {
            let nape = ell_pts(at(0.0, 0.55), r * 0.6 * h.sx, r * 0.4 * h.sy, h.tilt, 32);
            self.fill(&clip(&nape, &shape), (168, 64, 30, 0.4));
            return;
        }
        // the white mask: cheeks, brows, tear marks, muzzle
        for side in [-1.0f32, 1.0] {
            let (u, v, fz) = proj(side * 0.6, 0.38, 0.7);
            if fz > 0.05 {
                self.fill(&clip(&ell_pts(at(u, v), r * 0.3 * h.sx * fz.max(0.5), r * 0.25 * h.sy, h.tilt, 28), &shape), CREAM);
            }
        }
        for side in [-1.0f32, 1.0] {
            let (u, v, fz) = proj(side * 0.36, -0.42, 0.88);
            if fz > 0.15 {
                self.fill(&clip(&ell_pts(at(u, v), r * 0.12 * h.sx * fz.max(0.4), r * 0.075 * h.sy, h.tilt, 20), &shape), CREAM);
            }
        }
        for side in [-1.0f32, 1.0] {
            let (u1, v1, fz) = proj(side * 0.42, 0.22, 0.86);
            let (u2, v2, _) = proj(side * 0.33, 0.5, 0.9);
            if fz > 0.15 {
                self.fill(&clip(&quad_line(at(u1, v1), at(u2, v2), r * 0.09 * fz.max(0.5)), &shape), (168, 64, 30, 0.55));
            }
        }
        let (mu, mv, mfz) = proj(0.0, 0.48, 0.97);
        self.fill(&clip(&ell_pts(at(mu, mv), r * 0.38 * h.sx * mfz.max(0.55), r * 0.27 * h.sy, h.tilt, 32), &shape), CREAM);

        // big shiny eyes
        let expr = blink_expr;
        for side in [-1.0f32, 1.0] {
            let (u, v, fz) = proj(side * 0.38, 0.06, 0.86);
            if fz < 0.15 {
                continue;
            }
            let (ex, ey) = at(u, v);
            let w = fz.max(0.45);
            match expr {
                Expr::Normal | Expr::Surprised => {
                    let big = if expr == Expr::Surprised { 1.1 } else { 1.0 };
                    let (rx, ry) = (r * 0.19 * w * big, r * 0.225 * big);
                    let (lx, ly) = (h.lx * r * 0.04, h.ly * r * 0.04);
                    let eye = ell_pts((ex, ey), rx, ry, h.tilt, 36);
                    self.fill(&eye, EYE);
                    let iris = ell_pts((ex + lx, ey + ly + ry * 0.06), rx * 0.8, ry * 0.82, h.tilt, 36);
                    let iris = clip(&iris, &eye);
                    self.fill_grad(&iris, (ex + lx, ey + ly + ry * 0.7), rx * 1.1, ry * 1.2, IRIS_LT, IRIS);
                    let pupil = if expr == Expr::Surprised { 0.3 } else { 0.46 };
                    self.ellipse((ex + lx * 1.2, ey + ly * 1.2), rx * pupil, ry * pupil * 1.05, EYE);
                    // the shine
                    self.ellipse((ex - rx * 0.32 + lx * 0.5, ey - ry * 0.38 + ly * 0.5), rx * 0.42, ry * 0.36, WHITE);
                    self.ellipse((ex + rx * 0.38 + lx * 0.5, ey + ry * 0.4 + ly * 0.5), rx * 0.18, rx * 0.18, (255, 255, 255, 0.9));
                    self.ellipse((ex + rx * 0.05, ey - ry * 0.62), rx * 0.09, rx * 0.09, (255, 255, 255, 0.8));
                    // upper lid line
                    let lid: Vec<V> = (0..9)
                        .map(|i| {
                            let t = PI * (1.1 + 0.8 * i as f32 / 8.0);
                            (ex + rx * 1.04 * t.cos(), ey + ry * 1.02 * t.sin())
                        })
                        .collect();
                    self.stroke(&lid, EYE, r * 0.05, false);
                }
                Expr::Happy => {
                    let k = r * 0.15 * w;
                    self.stroke(&[(ex - k, ey + 1.5), (ex - k * 0.5, ey - k * 0.55), (ex + k * 0.5, ey - k * 0.55), (ex + k, ey + 1.5)], EYE, r * 0.075, false);
                }
                Expr::Sleep | Expr::Yawn => {
                    let k = r * 0.15 * w;
                    self.stroke(&[(ex - k, ey), (ex - k * 0.5, ey + k * 0.45), (ex + k * 0.5, ey + k * 0.45), (ex + k, ey)], EYE, r * 0.07, false);
                }
                Expr::Strain => {
                    let k = r * 0.13 * w;
                    let sg = side * if yaw >= 0.0 { 1.0 } else { -1.0 };
                    self.stroke(&[(ex - k * sg, ey - k), (ex + k * sg, ey), (ex - k * sg, ey + k)], EYE, r * 0.07, false);
                }
                Expr::Dizzy => {
                    let k = r * 0.2 * w;
                    self.ellipse((ex, ey), k * 1.05, k * 1.1, WHITE);
                    let pts: Vec<V> = (0..17)
                        .map(|t| {
                            let t = t as f32;
                            (ex + (t * 0.55 + side).cos() * k * t / 16.0, ey + (t * 0.55 + side).sin() * k * t / 16.0 * 1.1)
                        })
                        .collect();
                    self.stroke(&pts, EYE, r * 0.06, false);
                }
            }
            let (bu, bv, _) = proj(side * 0.56, 0.34, 0.8);
            self.ellipse(at(bu, bv), r * 0.14 * w, r * 0.075, BLUSH);
        }
        // nose and mouth
        let (nu, nv, _) = proj(0.0, 0.36, 1.05);
        let (nx, ny) = at(nu, nv);
        self.ellipse((nx, ny), r * 0.09 * h.sx, r * 0.065, EYE);
        self.ellipse((nx - r * 0.025, ny - r * 0.022), r * 0.03, r * 0.018, (255, 255, 255, 0.6));
        let (mu, mv, _) = proj(0.0, 0.52, 1.0);
        let (mx, my) = at(mu, mv);
        match expr {
            Expr::Yawn => {
                self.ellipse((mx, my + r * 0.1), r * 0.13, r * 0.17, EYE);
                self.ellipse((mx, my + r * 0.17), r * 0.08, r * 0.07, (236, 110, 120, 1.0));
            }
            Expr::Surprised | Expr::Strain | Expr::Dizzy => {
                self.ellipse((mx, my + r * 0.04), r * 0.06, if expr == Expr::Surprised { r * 0.07 } else { r * 0.04 }, EYE);
            }
            _ => {
                let k = r * 0.075;
                self.stroke(&[(mx - k * 1.8, my - k * 0.3), (mx - k * 0.9, my + k * 0.6), (mx, my - k * 0.2)], EYE, r * 0.045, false);
                self.stroke(&[(mx, my - k * 0.2), (mx + k * 0.9, my + k * 0.6), (mx + k * 1.8, my - k * 0.3)], EYE, r * 0.045, false);
            }
        }
    }

    fn zzz(&self, p: &Pose, t: f32) {
        if p.zzz < 0.2 {
            return;
        }
        for i in 0..3 {
            let f = ((t * 0.5 + i as f32 / 3.0) % 1.0) as f32;
            let k = 1.8 + 2.2 * f;
            let (x, y) = (p.head.x - 8.0 - 10.0 * f, p.head.y - 22.0 - 26.0 * f);
            let a = (1.0 - f) * p.zzz;
            let z = [(x - k, y - k), (x + k, y - k), (x - k, y + k), (x + k, y + k)];
            self.stroke(&z, (46, 28, 24, a), k * 0.45 + 1.6, false);
            self.stroke(&z, (255, 255, 255, a), k * 0.45, false);
        }
    }

    fn stars(&self, p: &Pose, t: f32) {
        if p.stars < 0.2 {
            return;
        }
        for k in 0..3 {
            let a = t * 4.0 + k as f32 * 2.0 * PI / 3.0;
            let (x, y) = (p.head.x + a.cos() * 26.0, p.head.y - 26.0 + a.sin() * 7.0);
            let r = 3.2 + 0.8 * a.sin();
            let pts: Vec<V> = (0..10)
                .map(|i| {
                    let rr = if i % 2 == 0 { r } else { r * 0.45 };
                    let tt = -PI / 2.0 + i as f32 * PI / 5.0;
                    (x + tt.cos() * rr, y + tt.sin() * rr)
                })
                .collect();
            self.stroke(&pts, LINE, 2.0, true);
            self.fill(&pts, YELLOW);
        }
    }

    /// Draws Momo: `origin` is where the 128 frame's top-left goes, `face` mirrors him
    /// around his anchor (`ax`, in the frame).
    pub fn momo(&self, rig: &Rig, origin: V, ax: f32) {
        let p = &rig.pose;
        unsafe {
            let mut base = Matrix3x2::identity();
            self.rt.GetTransform(&mut base);
            let m = Matrix3x2::scale_around(rig.face, 1.0, Vector2 { X: ax, Y: 0.0 }) * Matrix3x2::translation(origin.0, origin.1) * base;
            self.rt.SetTransform(&m);
            let expr = p.expr;
            let draw_limbs = |far: bool| {
                for i in [3usize, 1, 2, 0] {
                    let l = &p.limbs[i];
                    if l.far == far && !(p.arms_front && i < 2) {
                        self.limb(l);
                    }
                }
            };
            draw_limbs(true);
            if !p.tail_front {
                self.tail(rig.tail(), p.tail_w);
            }
            self.body(p);
            draw_limbs(false);
            if p.tail_front {
                self.tail(rig.tail(), p.tail_w);
            }
            self.head(p, expr);
            if p.arms_front {
                self.limb(&p.limbs[1]);
                self.limb(&p.limbs[0]);
            }
            self.zzz(p, rig.t);
            self.stars(p, rig.t);
            self.rt.SetTransform(&base);
        }
    }
}

// ------------------------------------------------------------------ the artwork

/// Momo's painted body parts (parts/*.png), on the GPU of one render target.
pub struct Art {
    map: std::collections::HashMap<String, (windows::Win32::Graphics::Direct2D::ID2D1Bitmap, f32, f32)>,
}

/// A PNG as premultiplied BGRA (what Direct2D wants).
fn decode_png(path: &std::path::Path) -> Option<(u32, u32, Vec<u8>)> {
    let file = std::fs::File::open(path).ok()?;
    let mut dec = png::Decoder::new(std::io::BufReader::new(file));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width, info.height);
    let n = (w * h) as usize;
    let mut out = vec![0u8; n * 4];
    for i in 0..n {
        let (r, g, b, a) = match info.color_type {
            png::ColorType::Rgba => (buf[i * 4], buf[i * 4 + 1], buf[i * 4 + 2], buf[i * 4 + 3]),
            png::ColorType::Rgb => (buf[i * 3], buf[i * 3 + 1], buf[i * 3 + 2], 255),
            _ => return None,
        };
        let m = |c: u8| ((c as u32 * a as u32 + 127) / 255) as u8;
        out[i * 4] = m(b);
        out[i * 4 + 1] = m(g);
        out[i * 4 + 2] = m(r);
        out[i * 4 + 3] = a;
    }
    Some((w, h, out))
}

impl Art {
    /// Loads every picture in `dir` for drawing on `rt` (and anything sharing its device).
    pub fn load(rt: &ID2D1RenderTarget, dir: &std::path::Path) -> Option<Art> {
        use windows::Win32::Graphics::Direct2D::Common::{D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT, D2D_SIZE_U};
        use windows::Win32::Graphics::Direct2D::D2D1_BITMAP_PROPERTIES;
        use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
        let mut map = std::collections::HashMap::new();
        for e in std::fs::read_dir(dir).ok()?.flatten() {
            let p = e.path();
            if p.extension().is_none_or(|x| x != "png") {
                continue;
            }
            let Some((w, h, px)) = decode_png(&p) else { continue };
            let props = D2D1_BITMAP_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
            };
            let Ok(bmp) = (unsafe { rt.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(px.as_ptr() as *const _), w * 4, &props) }) else { continue };
            let name = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            map.insert(name, (bmp, w as f32, h as f32));
        }
        map.contains_key("head").then_some(Art { map })
    }
}

/// Which body the painted pose uses.
#[derive(Clone, Copy, PartialEq)]
enum Look {
    /// on four paws, seen from the side
    Side,
    /// sitting up, facing us
    Sitting,
    /// hanging or clinging (held, ceiling, wall)
    Hanging,
}

fn look_of(k: Kind) -> Look {
    use Kind::*;
    match k {
        Stand | Happy | Walk | Run | Creep | Lie | Nap | Fall | Jump | Land | Bow | BowYawn => Look::Side,
        Held | Kick | Ceil | CeilHold | Climb | WallHold => Look::Hanging,
        _ => Look::Sitting,
    }
}

impl<'a> Paint<'a> {
    /// Draws a picture: `pivot` (fraction of its size) goes to `at`, turned by `rot` degrees,
    /// `w` × `h` frame units big (negative `w` mirrors it).
    #[allow(clippy::too_many_arguments)]
    fn pic(&self, art: &Art, name: &str, pivot: V, at: V, rot: f32, w: f32, h: f32, src: Option<(f32, f32)>) {
        use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
        use windows::Win32::Graphics::Direct2D::D2D1_BITMAP_INTERPOLATION_MODE_LINEAR;
        let Some((bmp, iw, ih)) = art.map.get(name) else { return };
        // src: a vertical slice of the picture (x from, x to), in picture pixels
        let (x0, x1) = src.unwrap_or((0.0, *iw));
        unsafe {
            let mut base = Matrix3x2::identity();
            self.rt.GetTransform(&mut base);
            let m = Matrix3x2::translation(-pivot.0 * iw, -pivot.1 * ih)
                * Matrix3x2::scale(w / iw, h / ih)
                * Matrix3x2::rotation(rot)
                * Matrix3x2::translation(at.0, at.1)
                * base;
            self.rt.SetTransform(&m);
            let r = D2D_RECT_F { left: x0, top: 0.0, right: x1, bottom: *ih };
            self.rt.DrawBitmap(bmp, Some(&r), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, Some(&r));
            self.rt.SetTransform(&base);
        }
    }

    /// A leg or arm picture stretched from the hip to the paw.
    fn limb_pic(&self, art: &Art, name: &str, l: &Limb, width: f32, reach: f32) {
        if l.r1 < 0.3 {
            return;
        }
        let (dx, dy) = (l.foot.0 - l.hip.0, l.foot.1 - l.hip.1);
        let len = (dx * dx + dy * dy).sqrt();
        if len < 3.0 {
            return;
        }
        let rot = (-dx).atan2(dy).to_degrees();
        self.pic(art, name, (0.5, 0.1), l.hip, rot, width, len / reach, None);
    }

    /// The painted tail, bent along the chain strip by strip.
    fn tail_pic(&self, art: &Art, chain: &[V], thick: f32) {
        let Some((_, iw, _)) = art.map.get("tail") else { return };
        let iw = *iw;
        let mut lens = vec![0.0f32];
        for i in 1..chain.len() {
            let (a, b) = (chain[i - 1], chain[i]);
            lens.push(lens[i - 1] + ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt());
        }
        let total = lens[lens.len() - 1].max(1.0) * 1.12;
        let at = |s: f32| -> V {
            let s = s.min(lens[lens.len() - 1]);
            let i = lens.iter().position(|&l| l >= s).unwrap_or(lens.len() - 1).max(1);
            let f = ((s - lens[i - 1]) / (lens[i] - lens[i - 1]).max(0.001)).clamp(0.0, 1.0);
            (chain[i - 1].0 + (chain[i].0 - chain[i - 1].0) * f, chain[i - 1].1 + (chain[i].1 - chain[i - 1].1) * f)
        };
        let k = 12;
        let strip = iw / k as f32;
        for j in (0..k).rev() {
            let (s0, s1) = (total * j as f32 / k as f32, total * (j + 1) as f32 / k as f32);
            let (p0, p1) = (at(s0), at(s1.min(lens[lens.len() - 1])));
            let mut ang = (p1.1 - p0.1).atan2(p1.0 - p0.0).to_degrees();
            if (p1.0 - p0.0).abs() + (p1.1 - p0.1).abs() < 0.01 {
                // past the end of the chain: carry straight on
                let (q0, q1) = (chain[chain.len() - 2], chain[chain.len() - 1]);
                ang = (q1.1 - q0.1).atan2(q1.0 - q0.0).to_degrees();
            }
            let seg = total / k as f32;
            let x0 = strip * j as f32;
            let x1 = (x0 + strip * 1.45).min(iw);
            // this slice, `seg` long per strip width, laid along the chain from p0
            let start = if j as f32 * seg > lens[lens.len() - 1] {
                let (q0, q1) = (chain[chain.len() - 2], chain[chain.len() - 1]);
                let a = (q1.1 - q0.1).atan2(q1.0 - q0.0);
                let over = j as f32 * seg - lens[lens.len() - 1];
                (q1.0 + a.cos() * over, q1.1 + a.sin() * over)
            } else {
                p0
            };
            self.pic_slice(art, "tail", x0, x1, start, ang, seg / strip, thick);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn pic_slice(&self, art: &Art, name: &str, x0: f32, x1: f32, at: V, rot: f32, per_px: f32, thick: f32) {
        use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
        use windows::Win32::Graphics::Direct2D::D2D1_BITMAP_INTERPOLATION_MODE_LINEAR;
        let Some((bmp, _, ih)) = art.map.get(name) else { return };
        unsafe {
            let mut base = Matrix3x2::identity();
            self.rt.GetTransform(&mut base);
            let m = Matrix3x2::translation(-x0, -ih / 2.0) * Matrix3x2::scale(per_px, thick / ih) * Matrix3x2::rotation(rot) * Matrix3x2::translation(at.0, at.1) * base;
            self.rt.SetTransform(&m);
            let r = D2D_RECT_F { left: x0, top: 0.0, right: x1, bottom: *ih };
            self.rt.DrawBitmap(bmp, Some(&r), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, Some(&r));
            self.rt.SetTransform(&base);
        }
    }

    fn head_pic(&self, art: &Art, p: &Pose, expr: Expr) {
        let h = &p.head;
        let yaw = wrap180(h.yaw);
        let name = if yaw.abs() > 110.0 {
            "head_back"
        } else if matches!(expr, Expr::Normal | Expr::Surprised) {
            "head"
        } else {
            "head_happy"
        };
        let size = h.r * 2.7;
        // looking back over his shoulder: the face turns the other way
        let flip = yaw < -15.0 && yaw.abs() <= 110.0;
        let w = if flip { -size * h.sx } else { size * h.sx };
        self.pic(art, name, (0.52, 0.6), (h.x, h.y - h.up * 2.0), h.tilt - h.up * 6.0, w, size * h.sy, None);
    }

    /// Draws Momo with his painted parts.
    pub fn momo_art(&self, rig: &Rig, origin: V, ax: f32, art: &Art) {
        let p = &rig.pose;
        let look = look_of(rig.kind());
        unsafe {
            let mut base = Matrix3x2::identity();
            self.rt.GetTransform(&mut base);
            let m = Matrix3x2::scale_around(rig.face, 1.0, Vector2 { X: ax, Y: 0.0 }) * Matrix3x2::translation(origin.0, origin.1) * base;
            self.rt.SetTransform(&m);
            let expr = p.expr;
            let tail_thick = p.tail_w * 2.7;
            match look {
                Look::Side => {
                    self.limb_pic(art, "leg_front_far", &p.limbs[1], 13.0, 0.82);
                    self.limb_pic(art, "leg_back_far", &p.limbs[3], 13.5, 0.82);
                    self.tail_pic(art, rig.tail(), tail_thick);
                    let [cx, cy, rx, ry, rot] = p.body;
                    let body = if rig.kind() == Kind::Run { "body_run" } else { "body" };
                    self.pic(art, body, (0.5, 0.58), (cx, cy - 1.0), rot, rx * 2.0 * 1.3, ry * 2.0 * 1.2, None);
                    self.limb_pic(art, "leg_back", &p.limbs[2], 13.5, 0.82);
                    self.limb_pic(art, "leg_front", &p.limbs[0], 13.0, 0.82);
                    self.head_pic(art, p, expr);
                }
                Look::Sitting => {
                    let [cx, cy, rx, _, rot] = p.body;
                    if !p.tail_front {
                        self.tail_pic(art, rig.tail(), tail_thick);
                    }
                    // dangling or reaching legs go behind the sitting body
                    if matches!(rig.kind(), Kind::EdgeOut | Kind::EdgeDown | Kind::Dangle) {
                        self.limb_pic(art, "arm_far", &p.limbs[2], 11.0, 0.8);
                        self.limb_pic(art, "arm_far", &p.limbs[3], 11.0, 0.8);
                    }
                    let w = rx * 2.0 * 1.32;
                    self.pic(art, "torso_sit", (0.5, 0.6), (cx, cy + 3.0), rot, w, w * 1.03, None);
                    if p.tail_front {
                        self.tail_pic(art, rig.tail(), tail_thick);
                    }
                    if rig.kind() == Kind::Scratch {
                        self.limb_pic(art, "arm", &p.limbs[2], 11.5, 0.8);
                    }
                    self.head_pic(art, p, expr);
                    if p.arms_front {
                        self.limb_pic(art, "arm", &p.limbs[1], 10.5, 0.8);
                        self.limb_pic(art, "arm", &p.limbs[0], 10.5, 0.8);
                    }
                }
                Look::Hanging => {
                    for i in [3usize, 2, 1, 0] {
                        if p.limbs[i].far {
                            self.limb_pic(art, "arm_far", &p.limbs[i], 11.0, 0.8);
                        }
                    }
                    self.tail_pic(art, rig.tail(), tail_thick);
                    let [cx, cy, rx, ry, rot] = p.body;
                    let w = rx * 2.0 * 1.45;
                    self.pic(art, "torso_sit", (0.5, 0.55), (cx, cy), rot, w, (ry * 2.0 * 1.2).max(w), None);
                    for i in [3usize, 2, 1, 0] {
                        if !p.limbs[i].far {
                            self.limb_pic(art, "arm", &p.limbs[i], 11.0, 0.8);
                        }
                    }
                    self.head_pic(art, p, expr);
                }
            }
            self.zzz(p, rig.t);
            self.stars(p, rig.t);
            self.rt.SetTransform(&base);
        }
    }
}

// ------------------------------------------------------------------ Momo on two legs (the 3D design)
// limbs: 0 near arm, 1 far arm, 2 near leg, 3 far leg; body = the torso.

const HIPS: V = (64.0, 104.0);

fn rot_pt(q: V, deg: f32, c: V) -> V {
    let (s, co) = deg.to_radians().sin_cos();
    let (x, y) = (q.0 - c.0, q.1 - c.1);
    (c.0 + x * co - y * s, c.1 + x * s + y * co)
}

/// Bends everything above the hips by `deg` (leaning), the feet stay put.
fn lean(p: &mut Pose, deg: f32, c: V) {
    let b = rot_pt((p.body[0], p.body[1]), deg, c);
    p.body[0] = b.0;
    p.body[1] = b.1;
    p.body[4] += deg;
    let h = rot_pt((p.head.x, p.head.y), deg, c);
    p.head.x = h.0;
    p.head.y = h.1;
    p.head.tilt += deg;
    for i in 0..2 {
        p.limbs[i].hip = rot_pt(p.limbs[i].hip, deg, c);
        p.limbs[i].foot = rot_pt(p.limbs[i].foot, deg, c);
    }
    for i in 2..4 {
        p.limbs[i].hip = rot_pt(p.limbs[i].hip, deg, c);
    }
}

/// Moves the upper body (and the hips) up or down; the feet stay put.
fn bob(p: &mut Pose, dy: f32) {
    p.body[1] += dy;
    p.head.y += dy;
    for i in 0..2 {
        p.limbs[i].hip.1 += dy;
        p.limbs[i].foot.1 += dy;
    }
    for i in 2..4 {
        p.limbs[i].hip.1 += dy;
    }
    for t in &mut p.tail {
        t.1 += dy;
    }
}

fn b_stand(br: f32) -> Pose {
    let mut p = Pose::base();
    p.body = [64.0, 89.0 - br * 0.3, 15.0 + br * 0.2, 17.0 + br * 0.4, 0.0];
    p.head = Head { x: 61.0, y: 54.0 - br * 0.7, r: 22.0, tilt: 0.0, yaw: 25.0, lx: 0.0, ly: 0.0, up: 0.0, sx: 1.0, sy: 1.0 };
    p.limbs = [
        lm((55.0, 79.0 - br * 0.4), (51.0, 97.0 - br * 0.3), 4.0, 3.5, Paw::Ball, false),
        lm((73.0, 78.0 - br * 0.4), (77.0, 96.0 - br * 0.3), 4.0, 3.5, Paw::Ball, true),
        lm((59.0, 102.0), (57.0, 124.0), 5.0, 4.5, Paw::Floor, false),
        lm((69.0, 101.0), (71.0, 123.0), 5.0, 4.5, Paw::Floor, true),
    ];
    p.tail = [(74.0, 104.0), (86.0, 107.0), (97.0, 101.0), (103.0, 90.0)];
    p.tail_w = 7.0;
    p
}

fn b_walk(th: f32, a: f32, lift: f32, lean_deg: f32, swing: f32) -> Pose {
    let mut p = b_stand(0.0);
    let (c1, c2) = (th.cos(), (th + PI).cos());
    let (l1, l2) = (lift * th.sin().max(0.0), lift * (th + PI).sin().max(0.0));
    p.limbs[2].foot = (57.0 + a * c1, 124.0 - l1);
    p.limbs[3].foot = (71.0 + a * c2, 123.0 - l2);
    // arms swing against the legs
    p.limbs[0].foot = (51.0 - swing * c1, 97.0 - swing * 0.3 * c1.abs());
    p.limbs[1].foot = (77.0 - swing * c2, 96.0 - swing * 0.3 * c2.abs());
    bob(&mut p, -1.4 * (2.0 * th).cos().abs() + 0.6);
    lean(&mut p, -lean_deg, HIPS);
    p.tail[3].1 += 2.0 * (2.0 * th).sin();
    p
}

fn b_sit(br: f32) -> Pose {
    let mut p = b_stand(br);
    bob(&mut p, 9.0);
    p.limbs[2] = lm((60.0, 112.0), (44.0, 122.0), 5.0, 4.5, Paw::Floor, false);
    p.limbs[3] = lm((68.0, 112.0), (53.0, 121.0), 5.0, 4.5, Paw::Floor, true);
    p.limbs[0].foot = (50.0, 108.0);
    p.limbs[1].foot = (76.0, 107.0);
    p.tail = [(76.0, 116.0), (88.0, 120.0), (100.0, 118.0), (108.0, 109.0)];
    p
}

fn b_lie(br: f32, reach: f32) -> Pose {
    let mut p = Pose::base();
    p.body = [74.0, 111.0 - br * 0.3, 15.0, 17.0 + br * 0.4, -84.0];
    p.head = Head { x: 38.0, y: 104.0, r: 22.0, tilt: -14.0, yaw: 25.0, lx: 0.0, ly: 0.0, up: 0.0, sx: 1.0, sy: 1.0 };
    p.limbs = [
        lm((62.0, 112.0), (44.0 - 6.0 * reach, 121.0), 4.0, 3.5, Paw::Ball, false),
        lm((63.0, 106.0), (46.0 + 6.0 * reach, 118.0), 4.0, 3.5, Paw::Ball, true),
        lm((88.0, 114.0), (108.0, 121.0), 5.0, 4.5, Paw::Floor, false),
        lm((88.0, 110.0), (110.0, 116.0), 5.0, 4.5, Paw::Floor, true),
    ];
    p.tail = [(92.0, 108.0), (102.0, 104.0), (111.0, 106.0), (119.0, 112.0)];
    p.tail_w = 7.0;
    p
}

fn b_held(swing: f32, kick: f32, t: f32) -> Pose {
    let mut p = b_stand(0.0);
    bob(&mut p, -14.0);
    let (k1, k2) = (kick * (t * 16.0).sin().max(0.0), kick * (t * 16.0 + PI).sin().max(0.0));
    p.limbs[2].foot = (57.0 - 3.0 * k1, 110.0 - 7.0 * k1);
    p.limbs[3].foot = (71.0 + 3.0 * k2, 109.0 - 7.0 * k2);
    p.limbs[0].foot = (49.0 - 3.0 * k2, 82.0 + 2.0 * (t * 2.0).sin());
    p.limbs[1].foot = (79.0 + 3.0 * k1, 81.0);
    p.tail = [(72.0, 90.0), (76.0, 100.0), (80.0, 110.0), (86.0, 118.0)];
    p.rotate(swing, (64.0, 8.0));
    p
}

fn b_fall(w: f32) -> Pose {
    let mut p = b_stand(0.0);
    p.limbs[0].foot = (42.0, 66.0 + 4.0 * w);
    p.limbs[1].foot = (86.0, 64.0 - 4.0 * w);
    p.limbs[2].foot = (50.0, 118.0 + 2.0 * w);
    p.limbs[3].foot = (78.0, 116.0 - 2.0 * w);
    p.tail = [(74.0, 100.0), (86.0, 96.0), (96.0, 88.0), (100.0, 76.0)];
    p.expr = Expr::Surprised;
    p
}

fn b_jump() -> Pose {
    let mut p = b_stand(0.0);
    p.limbs[0].foot = (47.0, 60.0);
    p.limbs[1].foot = (81.0, 58.0);
    p.limbs[2].foot = (56.0, 114.0);
    p.limbs[3].foot = (72.0, 112.0);
    lean(&mut p, -8.0, HIPS);
    p.expr = Expr::Happy;
    p
}

fn b_squash(sq: f32) -> Pose {
    let mut p = b_stand(0.0);
    bob(&mut p, 7.0 * sq);
    p.body[2] += 3.0 * sq;
    p.body[3] -= 3.0 * sq;
    p.limbs[2].foot.0 -= 4.0 * sq;
    p.limbs[3].foot.0 += 4.0 * sq;
    p.limbs[0].foot = (47.0 - 4.0 * sq, 96.0 + 4.0 * sq);
    p.limbs[1].foot = (81.0 + 4.0 * sq, 95.0 + 4.0 * sq);
    p.head.sy = 1.0 - 0.06 * sq;
    p.expr = if sq > 0.5 { Expr::Strain } else { Expr::Normal };
    p
}

fn b_climb(th: f32, rest: bool) -> Pose {
    // wall on his left at x = 64
    let (s1, s2) = (th.sin(), (th + PI).sin());
    let mut p = b_stand(0.0);
    let dx = 30.0;
    p.body[0] += dx;
    p.head.x += dx + 2.0;
    p.head.y += 4.0;
    p.head.tilt = -10.0;
    p.head.yaw = 40.0;
    p.limbs[0] = lm((84.0, 80.0), (66.0, 58.0 - 7.0 * s1), 4.0, 3.5, Paw::Ball, false);
    p.limbs[1] = lm((100.0, 79.0), (67.0, 66.0 - 7.0 * s2), 4.0, 3.5, Paw::Ball, true);
    p.limbs[2] = lm((89.0, 102.0), (67.0, 118.0 - 4.0 * s2.max(0.0)), 5.0, 4.5, Paw::Floor, false);
    p.limbs[3] = lm((99.0, 101.0), (68.0, 123.0 - 4.0 * s1.max(0.0)), 5.0, 4.5, Paw::Floor, true);
    for t in &mut p.tail {
        t.0 += dx;
        t.1 += 6.0;
    }
    p.expr = if rest { Expr::Happy } else { Expr::Normal };
    p
}

fn b_ceiling(th: f32) -> Pose {
    // ceiling at y = 48, hanging by the hands
    let s1 = th.sin();
    let mut p = b_stand(0.0);
    bob(&mut p, 20.0);
    for i in 2..4 {
        p.limbs[i].foot.1 = p.limbs[i].hip.1 + 18.0;
        p.limbs[i].foot.0 += 2.0 * (th + 0.8).sin();
    }
    p.limbs[0] = lm((53.0, 96.0), (30.0 - 6.0 * s1, 50.0), 4.0, 3.5, Paw::Ball, false);
    p.limbs[1] = lm((75.0, 95.0), (97.0 - 6.0 * (th + PI).sin(), 50.0), 4.0, 3.5, Paw::Ball, true);
    p.head.y += 2.0;
    p.head.yaw = 12.0;
    p
}

fn b_edge(mode: u8, th: f32) -> Pose {
    // sitting on an edge at y = 112, legs over it
    let mut p = b_stand(0.0);
    bob(&mut p, 2.0);
    let (a, b) = (th.sin(), (th + PI).sin());
    let (f1, f2) = match mode {
        0 => ((44.0, 110.0), (52.0, 112.0)),
        1 => ((58.0, 127.0), (70.0, 127.0)),
        _ => ((58.0 - 8.0 * a.max(0.0), 127.0 - 8.0 * a.max(0.0)), (70.0 - 8.0 * b.max(0.0), 127.0 - 8.0 * b.max(0.0))),
    };
    p.limbs[2] = lm((60.0, 106.0), f1, 5.0, 4.5, Paw::Floor, false);
    p.limbs[3] = lm((68.0, 106.0), f2, 5.0, 4.5, Paw::Floor, true);
    p.limbs[0].foot = (49.0, 110.0);
    p.limbs[1].foot = (79.0, 110.0);
    p.tail = [(74.0, 108.0), (80.0, 113.0), (84.0, 119.0), (86.0, 127.0)];
    p.expr = if mode == 0 { Expr::Happy } else { Expr::Normal };
    p
}

impl Rig {
    /// The two-legged pose he aims for (Momo as in the 3D design).
    fn target_biped(&self, inp: &Input) -> Pose {
        let t = self.t;
        let kt = self.kind_t;
        let br = 0.5 + 0.5 * (t * 2.4).sin();
        use Kind::*;
        let mut p = match self.kind {
            Stand => b_stand(br),
            Happy => {
                let mut p = b_stand(br);
                p.limbs[0].foot = (46.0, 60.0 + 3.0 * (t * 8.0).sin());
                p.limbs[1].foot = (82.0, 58.0 - 3.0 * (t * 8.0).sin());
                p.expr = Expr::Yawn;
                p
            }
            Upright => {
                let mut p = b_stand(br);
                p.head.yaw = 25.0 + 30.0 * (t * 0.9).sin();
                p
            }
            Walk => b_walk(self.phase, 7.0, 4.0, 3.0, 5.0),
            Run => {
                let mut p = b_walk(self.phase, 10.0, 7.0, 10.0, 8.0);
                p.expr = Expr::Happy;
                p
            }
            Sit => b_sit(br),
            SitYawn => {
                let mut p = b_sit(br);
                p.expr = Expr::Yawn;
                p.limbs[0].foot = (48.0, 66.0);
                p
            }
            LookUp => {
                let mut p = b_sit(br);
                p.head.up = 1.0;
                p
            }
            Spin => {
                let mut p = b_sit(br * 0.5);
                p.head.yaw = kt * 300.0;
                p
            }
            Dizzy => {
                let w = (t * 6.0).sin();
                let mut p = b_sit(0.0);
                p.head.tilt = 12.0 * w;
                p.head.x += 2.0 * w;
                p.expr = Expr::Dizzy;
                p.stars = 1.0;
                p
            }
            Scratch => {
                let mut p = b_sit(0.0);
                let k = 0.5 + 0.5 * (t * 26.0).sin();
                p.limbs[0].foot = (36.0, 36.0 + 4.0 * k);
                p.head.tilt = -10.0;
                p.expr = Expr::Happy;
                p
            }
            Groom => {
                let k = (t * 9.0).sin();
                let mut p = b_sit(0.0);
                p.limbs[0].foot = (50.0 + 2.0 * k, 66.0 - 2.0 * k);
                p.limbs[1].foot = (66.0 - 2.0 * k, 68.0 + 2.0 * k);
                p.arms_front = true;
                p.expr = Expr::Sleep;
                p
            }
            Lie => b_lie(br, 0.0),
            Nap => {
                let mut p = b_lie(0.5 + 0.5 * (t * 1.3).sin(), 0.0);
                p.expr = Expr::Sleep;
                p.zzz = 1.0;
                p
            }
            Creep => b_lie(0.0, self.phase.sin()),
            Held | Kick => {
                let mut p = b_held(self.swing, if self.kind == Kick { 1.0 } else { 0.0 }, t);
                if self.kind == Kick {
                    p.expr = Expr::Strain;
                }
                p
            }
            Fall => b_fall((t * 14.0).sin()),
            Jump => b_jump(),
            Land => b_squash((1.0 - kt * 5.0).max(0.0)),
            Climb => b_climb(self.phase, false),
            WallHold => b_climb(0.0, false),
            Ceil => b_ceiling(self.phase),
            CeilHold => b_ceiling(0.3 * (t * 1.1).sin()),
            EdgeOut => b_edge(0, 0.0),
            EdgeDown => b_edge(1, 0.0),
            Dangle => b_edge(2, t * 4.0),
            Bow | BowYawn => {
                // a big stretch, arms up high
                let mut p = b_stand(0.0);
                p.limbs[0].foot = (50.0, 52.0);
                p.limbs[1].foot = (76.0, 50.0);
                lean(&mut p, 6.0, HIPS);
                p.expr = if self.kind == BowYawn { Expr::Yawn } else { Expr::Happy };
                p
            }
        };
        // look at the pointer when calm and near
        if matches!(self.kind, Stand | Sit | LookUp | Upright | WallHold | CeilHold | EdgeDown | EdgeOut) {
            let face = if inp.look_right { -1.0 } else { 1.0 };
            let hx = inp.anchor.0 + (p.head.x - inp.img_anchor.0) * face;
            let hy = inp.anchor.1 + (p.head.y - inp.img_anchor.1);
            let (dx, dy) = (inp.cursor.0 - hx, inp.cursor.1 - hy);
            let d = (dx * dx + dy * dy).sqrt();
            if d < 500.0 && d > 1.0 {
                let fwd = -dx * face;
                p.head.up = (p.head.up + (-dy / 300.0).clamp(0.0, 1.0)).min(1.0);
                p.head.tilt += (dy / d * 8.0).clamp(-8.0, 8.0) * if fwd > 0.0 { -1.0 } else { 1.0 };
                if fwd < -40.0 {
                    p.head.yaw = -25.0;
                }
            }
        }
        p
    }
}

impl<'a> Paint<'a> {
    fn toy_head(&self, art: &Art, p: &Pose, expr: Expr) {
        let h = &p.head;
        let yaw = wrap180(h.yaw);
        let name = if yaw.abs() > 110.0 {
            "head_back"
        } else {
            match expr {
                Expr::Normal => "head",
                Expr::Surprised | Expr::Yawn => "head_laugh",
                _ => "head_happy",
            }
        };
        let Some((_, iw, ih)) = art.map.get(name) else { return };
        let size = h.r * 2.95;
        let flip = yaw < -15.0 && yaw.abs() <= 110.0;
        let w = if flip { -size * h.sx } else { size * h.sx };
        self.pic(art, name, (0.5, 0.62), (h.x, h.y - h.up * 2.0), h.tilt - h.up * 8.0, w, size * h.sy * ih / iw, None);
    }

    /// Draws the two-legged Momo from his painted parts.
    pub fn momo_toy(&self, rig: &Rig, origin: V, ax: f32, art: &Art) {
        let p = &rig.pose;
        unsafe {
            let mut base = Matrix3x2::identity();
            self.rt.GetTransform(&mut base);
            let m = Matrix3x2::scale_around(rig.face, 1.0, Vector2 { X: ax, Y: 0.0 }) * Matrix3x2::translation(origin.0, origin.1) * base;
            self.rt.SetTransform(&m);
            let arm = |name: &str, l: &Limb| self.limb_pic(art, name, l, 9.5, 0.9);
            let leg = |name: &str, l: &Limb| self.limb_pic(art, name, l, 13.0, 0.92);
            if !p.tail_front {
                self.tail_pic(art, rig.tail(), p.tail_w * 2.5);
            }
            leg("leg_far", &p.limbs[3]);
            let far_up = p.limbs[1].foot.1 < p.limbs[1].hip.1 - 4.0 && !p.arms_front;
            if !far_up {
                arm("arm_far", &p.limbs[1]);
            }
            let [cx, cy, rx, ry, rot] = p.body;
            self.pic(art, "torso", (0.5, 0.5), (cx, cy), rot, rx * 2.0 * 1.25, ry * 2.0 * 1.25, None);
            leg("leg", &p.limbs[2]);
            // a raised arm goes in front of his (big) head
            let raised = |l: &Limb| l.foot.1 < l.hip.1 - 4.0;
            let front = p.arms_front || raised(&p.limbs[0]);
            if !front {
                arm("arm", &p.limbs[0]);
            }
            self.toy_head(art, p, p.expr);
            if far_up {
                arm("arm_far", &p.limbs[1]);
            }
            if p.arms_front {
                arm("arm", &p.limbs[1]);
            }
            if front {
                arm("arm", &p.limbs[0]);
            }
            self.zzz(p, rig.t);
            self.stars(p, rig.t);
            self.rt.SetTransform(&base);
        }
    }
}

impl Art {
    /// Parts of the two-legged design (head, torso, arm, leg, tail).
    pub fn biped(&self) -> bool {
        self.map.contains_key("torso")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::Interface;
    use windows::Win32::Graphics::Direct2D::Common::{D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT};
    use windows::Win32::Graphics::Direct2D::{
        D2D1CreateFactory, ID2D1Factory1, D2D1_FACTORY_OPTIONS, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_RENDER_TARGET_PROPERTIES,
        D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_RENDER_TARGET_USAGE_NONE, D2D1_FEATURE_LEVEL_DEFAULT,
    };
    use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
    use windows::Win32::Graphics::Imaging::{CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory, WICBitmapCacheOnLoad};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};

    /// Renders a sheet of poses (and a few moments of motion) to rig_sheet.png for a look.
    /// Run with: cargo test --lib rig_sheet -- --ignored
    #[test]
    #[ignore]
    fn rig_sheet() {
        let kinds = [
            Kind::Stand, Kind::Walk, Kind::Walk, Kind::Run, Kind::Sit, Kind::LookUp, Kind::Spin, Kind::Nap,
            Kind::Creep, Kind::Held, Kind::Kick, Kind::Fall, Kind::Jump, Kind::Land, Kind::Climb, Kind::WallHold,
            Kind::Ceil, Kind::CeilHold, Kind::Dangle, Kind::EdgeOut, Kind::Upright, Kind::Scratch, Kind::Groom, Kind::BowYawn,
            Kind::Dizzy, Kind::SitYawn, Kind::Happy, Kind::Lie,
        ];
        let anchors = |k: Kind| match k {
            Kind::Ceil | Kind::CeilHold => (64.0, 48.0),
            Kind::Dangle | Kind::EdgeOut | Kind::EdgeDown => (64.0, 112.0),
            _ => (64.0, 128.0),
        };
        let cell = 2.0 * CANVAS as f32;
        let cols = 7usize;
        let rows = kinds.len().div_ceil(cols);
        let (w, h) = ((cell * cols as f32) as u32, (cell * rows as f32) as u32);
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).unwrap();
            let bmp = wic.CreateBitmap(w, h, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad).unwrap();
            let f: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, Some(&D2D1_FACTORY_OPTIONS::default())).unwrap();
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
                usage: D2D1_RENDER_TARGET_USAGE_NONE,
                minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
            };
            let rt = f.CreateWicBitmapRenderTarget(&bmp, &props).unwrap();
            let base: ID2D1Factory = f.cast().unwrap();
            rt.BeginDraw();
            rt.Clear(Some(&col((226, 232, 240, 1.0))));
            let paint = Paint::new(&rt, &base);
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets/shimeji/pack/img/Momo/parts");
            let art = if std::env::var("RIG_VECTOR").is_ok() { None } else { Art::load(&rt, &dir) };
            for (i, k) in kinds.iter().enumerate() {
                let mut rig = if art.as_ref().is_some_and(|a| a.biped()) { Rig::new_biped() } else { Rig::new() };
                let ia = anchors(*k);
                let mut anchor = (500.0, 500.0);
                // run him a little so springs settle and the gait moves
                let frames = if i == 2 { 22 } else { 40 };
                for _ in 0..frames {
                    if matches!(k, Kind::Walk | Kind::Creep) {
                        anchor.0 -= 2.0 * 25.0 / 60.0;
                    }
                    if *k == Kind::Run {
                        anchor.0 -= 4.0 * 25.0 / 60.0;
                    }
                    if matches!(k, Kind::Climb) {
                        anchor.1 -= 25.0 / 60.0;
                    }
                    if matches!(k, Kind::Ceil) {
                        anchor.0 -= 25.0 / 60.0;
                    }
                    rig.update(&Input { kind: *k, anchor, img_anchor: ia, look_right: false, cursor: (480.0, 400.0), dt: 1.0 / 60.0 });
                }
                let (r, c) = (i / cols, i % cols);
                let mut m = Matrix3x2::identity();
                rt.GetTransform(&mut m);
                rt.SetTransform(&(Matrix3x2::scale(2.0, 2.0) * Matrix3x2::translation(c as f32 * cell, r as f32 * cell)));
                match &art {
                    Some(a) if a.biped() => paint.momo_toy(&rig, (MARGIN, MARGIN), ia.0, a),
                    Some(a) => paint.momo_art(&rig, (MARGIN, MARGIN), ia.0, a),
                    None => paint.momo(&rig, (MARGIN, MARGIN), ia.0),
                }
                rt.SetTransform(&m);
            }
            rt.EndDraw(None, None).unwrap();
            let mut px = vec![0u8; (w * h * 4) as usize];
            bmp.CopyPixels(std::ptr::null(), w * 4, &mut px).unwrap();
            // BGRA premultiplied → RGBA (the background is opaque)
            for p in px.chunks_exact_mut(4) {
                p.swap(0, 2);
            }
            let out = std::env::var("RIG_SHEET").unwrap_or_else(|_| "rig_sheet.png".into());
            let file = std::fs::File::create(&out).unwrap();
            let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header().unwrap().write_image_data(&px).unwrap();
            eprintln!("wrote {out}");
        }
    }
}
