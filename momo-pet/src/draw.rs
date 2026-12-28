//! Puts one frame onto the window's canvas, bent by the live layer: squash and stretch,
//! breathing, swinging when held, turning round. Plain CPU, premultiplied alpha.

use crate::anim::Frame;

pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u32>,
}

pub struct Place {
    /// point of the frame that stays put (feet, or where he is held), frame pixels
    pub pivot: (f32, f32),
    /// where that point goes on the canvas
    pub at: (f32, f32),
    /// horizontal / vertical scale; a negative sx mirrors him
    pub sx: f32,
    pub sy: f32,
    /// radians, clockwise on screen
    pub rot: f32,
    /// pixel art: take the nearest art pixel (stays crisp, even turned on its side)
    pub nearest: bool,
}

impl Canvas {
    /// Nothing is left from this row down.
    pub fn cut(&mut self, y: f32) {
        let from = (y.max(0.0) as usize).min(self.h) * self.w;
        self.px[from..].fill(0);
    }

    pub fn new(w: usize, h: usize) -> Self {
        Canvas { w, h, px: vec![0; w * h] }
    }

    pub fn clear(&mut self) {
        self.px.fill(0);
    }

    /// soft shadow on the ground under him
    /// `block` > 0: pixel-art shadow, hard edged, in blocks of that many screen pixels
    pub fn shadow(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, strength: f32, block: f32) {
        if strength <= 0.01 || rx < 1.0 {
            return;
        }
        let x0 = ((cx - rx).floor().max(0.0)) as usize;
        let x1 = ((cx + rx).ceil().min(self.w as f32 - 1.0)) as usize;
        let y0 = ((cy - ry).floor().max(0.0)) as usize;
        let y1 = ((cy + ry).ceil().min(self.h as f32 - 1.0)) as usize;
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (mut px, mut py) = (x as f32 + 0.5, y as f32 + 0.5);
                if block > 0.0 {
                    px = ((px - cx) / block).floor() * block + block * 0.5 + cx;
                    py = ((py - cy) / block).floor() * block + block * 0.5 + cy;
                }
                let dx = (px - cx) / rx;
                let dy = (py - cy) / ry;
                let d = dx * dx + dy * dy;
                if d >= 1.0 {
                    continue;
                }
                let a = if block > 0.0 {
                    (strength * 70.0) as u32
                } else {
                    ((1.0 - d) * (1.0 - d) * strength * 90.0) as u32
                };
                // shadow tint: a dark warm brown, premultiplied
                self.px[y * self.w + x] = a << 24 | (a * 30 / 255) << 16 | (a * 18 / 255) << 8 | (a * 20 / 255);
            }
        }
    }

    pub fn draw(&mut self, f: &Frame, p: &Place) {
        let (cs, sn) = (p.rot.cos(), p.rot.sin());
        // forward map of the frame's corners, to know which canvas pixels to visit
        let fwd = |x: f32, y: f32| {
            let (u, v) = ((x - p.pivot.0) * p.sx, (y - p.pivot.1) * p.sy);
            (p.at.0 + u * cs - v * sn, p.at.1 + u * sn + v * cs)
        };
        let corners = [fwd(0.0, 0.0), fwd(f.w as f32, 0.0), fwd(0.0, f.h as f32), fwd(f.w as f32, f.h as f32)];
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for (x, y) in corners {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
        let x0 = (x0.floor().max(0.0)) as usize;
        let y0 = (y0.floor().max(0.0)) as usize;
        let x1 = (x1.ceil().min(self.w as f32)) as usize;
        let y1 = (y1.ceil().min(self.h as f32)) as usize;
        if p.sx.abs() < 1e-3 || p.sy.abs() < 1e-3 {
            return;
        }
        let (isx, isy) = (1.0 / p.sx, 1.0 / p.sy);
        for y in y0..y1 {
            for x in x0..x1 {
                let (dx, dy) = (x as f32 + 0.5 - p.at.0, y as f32 + 0.5 - p.at.1);
                // inverse: un-rotate, un-scale
                let u = (dx * cs + dy * sn) * isx;
                let v = (-dx * sn + dy * cs) * isy;
                let s = if p.nearest {
                    texel(f, (p.pivot.0 + u).floor() as i32, (p.pivot.1 + v).floor() as i32)
                } else {
                    sample(f, p.pivot.0 + u - 0.5, p.pivot.1 + v - 0.5)
                };
                if s >> 24 == 0 {
                    continue;
                }
                let d = &mut self.px[y * self.w + x];
                *d = over(s, *d);
            }
        }
    }
}

#[inline]
fn texel(f: &Frame, x: i32, y: i32) -> u32 {
    if x < 0 || y < 0 || x >= f.w as i32 || y >= f.h as i32 {
        0
    } else {
        f.px[y as usize * f.w + x as usize]
    }
}

#[inline]
fn sample(f: &Frame, x: f32, y: f32) -> u32 {
    if x < -1.0 || y < -1.0 || x > f.w as f32 || y > f.h as f32 {
        return 0;
    }
    let (xf, yf) = (x.floor(), y.floor());
    let (tx, ty) = (x - xf, y - yf);
    let (xi, yi) = (xf as i32, yf as i32);
    let w = [(1.0 - tx) * (1.0 - ty), tx * (1.0 - ty), (1.0 - tx) * ty, tx * ty];
    let t = [texel(f, xi, yi), texel(f, xi + 1, yi), texel(f, xi, yi + 1), texel(f, xi + 1, yi + 1)];
    let mut out = 0u32;
    for sh in [0, 8, 16, 24] {
        let mut c = 0.0;
        for k in 0..4 {
            c += ((t[k] >> sh) & 255) as f32 * w[k];
        }
        out |= ((c + 0.5) as u32).min(255) << sh;
    }
    out
}

#[inline]
fn over(s: u32, d: u32) -> u32 {
    let ia = 255 - (s >> 24);
    if ia == 0 {
        return s;
    }
    let mut out = 0u32;
    for sh in [0, 8, 16, 24] {
        let c = ((s >> sh) & 255) + (((d >> sh) & 255) * ia + 127) / 255;
        out |= c.min(255) << sh;
    }
    out
}
