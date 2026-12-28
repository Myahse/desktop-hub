//! A picture made to look better: light and colours balanced, the dark parts opened a little,
//! the grain calmed in the flat parts, the edges crisper, a small one twice as big. Plain sums on
//! the pixels, no model: nothing is made up, a face stays that face. Nothing leaves the PC, and
//! your picture stays as it is: the better one is a new file.

use crate::crafts::{blur, err, load, next_to, open, pack, save, stretch, Pic};
use crate::hands::Hands;
use std::path::{Path, PathBuf};

fn grey(c: &[u8]) -> f32 {
    (c[0] as f32 * 0.114 + c[1] as f32 * 0.587 + c[2] as f32 * 0.299) / 255.0
}

/// How the light and the colours of it should move, read from a small copy.
struct Plan {
    /// blue, green, red: what is black, what to multiply by
    low: [f32; 3],
    gain: [f32; 3],
    gamma: f32,
    /// the light around every point of the small copy
    around: Vec<f32>,
    w: usize,
    h: usize,
}

fn plan(p: &Pic) -> Plan {
    let mut hist = [[0u32; 256]; 3];
    let mut n = 0u32;
    for c in p.px.chunks_exact(4).filter(|c| c[3] > 128) {
        (0..3).for_each(|k| hist[k][c[k] as usize] += 1);
        n += 1;
    }
    let n = n.max(1);
    let at = |k: usize, part: f32| {
        let (mut sum, goal) = (0, (n as f32 * part) as u32);
        hist[k].iter().position(|x| { sum += x; sum > goal }).unwrap_or(255) as f32 / 255.0
    };
    let lows: Vec<f32> = (0..3).map(|k| at(k, 0.004)).collect();
    let highs: Vec<f32> = (0..3).map(|k| at(k, 0.996)).collect();
    // the same step for all three, and a small one of their own: a sunset stays orange
    let (lo, hi) = (lows.iter().sum::<f32>() / 3.0, highs.iter().cloned().fold(0.0, f32::max));
    let (mut low, mut gain) = ([0f32; 3], [1f32; 3]);
    for k in 0..3 {
        low[k] = (lo * 0.75 + lows[k] * 0.25).min(0.14) * 0.85;
        let top = (hi * 0.75 + highs[k] * 0.25).max(0.45);
        gain[k] = (0.985 / (top - low[k])).clamp(1.0, 1.7);
    }
    let g: Vec<f32> = p.px.chunks_exact(4).map(|c| { let v = [0, 1, 2].map(|k| ((c[k] as f32 / 255.0 - low[k]) * gain[k]).clamp(0.0, 1.0)); v[0] * 0.114 + v[1] * 0.587 + v[2] * 0.299 }).collect();
    let mean = (g.iter().sum::<f32>() / g.len().max(1) as f32).clamp(0.02, 0.98);
    // too dark or too pale: towards the middle, never all the way (a night stays a night)
    let gamma = ((0.45f32).ln() / mean.ln()).clamp(0.4, 1.6).powf(0.5).clamp(0.72, 1.06);
    let (w, h) = (p.w as usize, p.h as usize);
    let g: Vec<f32> = g.iter().map(|v| v.powf(gamma)).collect();
    let around = blur(&blur(&g, w, h, (w.max(h) / 28).max(2)), w, h, (w.max(h) / 28).max(2));
    Plan { low, gain, gamma, around, w, h }
}

/// The grain of it: how much neighbours differ where nothing happens.
fn grain(l: &[u8], w: usize, h: usize) -> f32 {
    let mut v: Vec<u16> = vec![];
    let step = ((w * h) / 60_000).max(1);
    for i in (w + 1..(w * h).saturating_sub(w + 1)).step_by(step) {
        let m = (l[i - 1] as i32 + l[i + 1] as i32 + l[i - w] as i32 + l[i + w] as i32) as f32 / 4.0;
        v.push(((l[i] as f32 - m).abs() * 16.0) as u16);
    }
    v.sort_unstable();
    v.get(v.len() / 2).map_or(0.0, |x| *x as f32 / 16.0 / 255.0)
}

/// Twice as big, smoothly.
fn twice(p: &Pic) -> Pic {
    let (w, h) = (p.w as usize, p.h as usize);
    const K: [[f32; 4]; 2] = [[-0.0703125, 0.8671875, 0.2265625, -0.0234375], [-0.0234375, 0.2265625, 0.8671875, -0.0703125]];
    // (a new point lies a quarter before or after an old one)
    let place = |x: usize| (x as isize / 2 - if x % 2 == 0 { 2 } else { 1 }, K[(x + 1) % 2]);
    let mut wide = vec![0f32; w * 2 * h * 4];
    for y in 0..h {
        for x in 0..w * 2 {
            let (from, k) = place(x);
            for c in 0..4 {
                wide[(y * w * 2 + x) * 4 + c] = (0..4).map(|i| p.px[(y * w + (from + i as isize).clamp(0, w as isize - 1) as usize) * 4 + c] as f32 * k[i]).sum();
            }
        }
    }
    let mut px = vec![0u8; w * h * 16];
    for y in 0..h * 2 {
        let (from, k) = place(y);
        let r = [0, 1, 2, 3].map(|i| (from + i).clamp(0, h as isize - 1) as usize * w * 8);
        for x in 0..w * 8 {
            px[y * w * 8 + x] = (0..4).map(|i| wide[r[i] + x] * k[i]).sum::<f32>().round().clamp(0.0, 255.0) as u8;
        }
    }
    Pic { w: p.w * 2, h: p.h * 2, px }
}

/// The better one.
pub fn better(p: &Pic, small: &Pic) -> Pic {
    let plan = plan(small);
    let big = p.w.max(p.h) < 1400;
    let twin;
    let src = if big {
        twin = twice(p);
        &twin
    } else {
        p
    };
    let (w, h) = (src.w as usize, src.h as usize);
    let l: Vec<u8> = src.px.chunks_exact(4).map(|c| (grey(c) * 255.0).round() as u8).collect();
    let noise = grain(&l, w, h);
    let crisp = if big { 1.15 } else { 0.75 };
    let mut out = src.px.clone();
    let rows = h.div_ceil(std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 8));
    std::thread::scope(|s| {
        for (part, band) in out.chunks_mut(rows * w * 4).enumerate() {
            let (plan, l, src) = (&plan, &l, &src.px);
            s.spawn(move || {
                for (i, c) in band.chunks_exact_mut(4).enumerate() {
                    let (x, y) = (i % w, part * rows + i / w);
                    // what is finer than its neighbourhood: a wide cross and the corners
                    let g = |dx: isize, dy: isize| l[(y as isize + dy).clamp(0, h as isize - 1) as usize * w + (x as isize + dx).clamp(0, w as isize - 1) as usize] as f32;
                    let near = g(-1, 0) + g(1, 0) + g(0, -1) + g(0, 1);
                    let soft = (g(0, 0) * 4.0 + near * 2.0 + g(-1, -1) + g(1, -1) + g(-1, 1) + g(1, 1)) / 16.0;
                    let wide = (soft * 4.0 + g(-2, 0) + g(2, 0) + g(0, -2) + g(0, 2)) / 8.0;
                    let fine = (g(0, 0) - wide) / 255.0;
                    let edge = fine.abs();
                    // grain is calmed, edges get crisper, and none gets a halo
                    let floor = noise * 4.0;
                    let calm = if edge < floor && noise > 0.002 { ((1.0 - edge / floor) * 1.6).min(0.92) } else { 0.0 };
                    let add = if edge < floor { 0.0 } else { (fine * crisp * ((edge - floor) / (edge + 0.004)).min(1.0)).clamp(-0.10, 0.10) };
                    let own = |n: usize| src[(y * w + x) * 4 + n] as f32;
                    // (its colour too: the mean of the points around that are like it)
                    let mut c0 = [own(0), own(1), own(2)];
                    if calm > 0.0 {
                        let (mut sum, mut all, here, near) = (c0, 1.0, g(0, 0), (floor * 255.0 * 1.6).max(3.0));
                        for (dx, dy) in [(-1isize, 0isize), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1), (-3, 0), (3, 0), (0, -3), (0, 3), (-2, -2), (2, -2), (-2, 2), (2, 2)] {
                            let (qx, qy) = ((x as isize + dx).clamp(0, w as isize - 1) as usize, (y as isize + dy).clamp(0, h as isize - 1) as usize);
                            if (l[qy * w + qx] as f32 - here).abs() < near {
                                (0..3).for_each(|n| sum[n] += src[(qy * w + qx) * 4 + n] as f32);
                                all += 1.0;
                            }
                        }
                        (0..3).for_each(|n| c0[n] += (sum[n] / all - c0[n]) * calm);
                    }
                    let mut v = [0, 1, 2].map(|n| ((c0[n] / 255.0 + add - plan.low[n]) * plan.gain[n]).clamp(0.0, 1.0).powf(plan.gamma));
                    let now = v[0] * 0.114 + v[1] * 0.587 + v[2] * 0.299;
                    let a = stretch(&plan.around, plan.w, plan.h, (x as f32 + 0.5) * plan.w as f32 / w as f32 - 0.5, (y as f32 + 0.5) * plan.h as f32 / h as f32 - 0.5);
                    // dark corners open, bright ones hold; shapes stand out from what is around
                    let lift = (0.34 - a).max(0.0) * 0.42 * now.sqrt() - (a - 0.74).max(0.0) * 0.22 * now;
                    let to = (now + lift + (now - a) * 0.16 * (1.0 - (2.0 * now - 1.0).powi(2))).clamp(0.0, 1.0);
                    let r = if now > 0.004 { (to / now).min(2.2) } else { 1.0 };
                    v = v.map(|x| x * r);
                    // pale colours get more of a push than strong ones
                    let (lo, hi) = (v[0].min(v[1]).min(v[2]), v[0].max(v[1]).max(v[2]));
                    let sat = if hi > 0.0 { (hi - lo) / hi } else { 0.0 };
                    let push = 1.0 + 0.20 * (1.0 - sat) * sat.min(0.25) * 4.0;
                    for n in 0..3 {
                        c[n] = ((to + (v[n] - to) * push).clamp(0.0, 1.0) * 255.0).round() as u8;
                    }
                }
            });
        }
    });
    Pic { w: src.w, h: src.h, px: out }
}

pub fn picture(h: &Hands, p: &Path, fr: bool) -> Result<Option<PathBuf>, String> {
    let s = open(p).map_err(err)?;
    let full = load(&s, 8000).map_err(err)?;
    let small = load(&s, 900).map_err(err)?;
    let new = better(&full, &small);
    if crate::crafts::STOP.load(std::sync::atomic::Ordering::SeqCst) {
        return Err("stopped".into());
    }
    let clear = new.px.chunks_exact(4).any(|c| c[3] < 250);
    let png = clear || p.extension().is_some_and(|e| e.eq_ignore_ascii_case("png"));
    let b = pack(&new, (!png).then_some(0.94)).map_err(err)?;
    let to = next_to(h, p, if fr { "améliorée" } else { "enhanced" }, if png { "png" } else { "jpg" });
    save(&to, &b)?;
    Ok(Some(to))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pic(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 3]) -> Pic {
        let px = (0..w * h).flat_map(|i| { let c = f(i % w, i / w); [c[0], c[1], c[2], 255] }).collect();
        Pic { w, h, px }
    }

    #[test]
    fn brings_a_dull_picture_to_life() {
        // pale and dark: 40..120 of 255
        let p = pic(1500, 40, |x, _| [(40 + x * 80 / 1500) as u8; 3]);
        let b = better(&p, &p);
        let of = |p: &Pic| { let v: Vec<u8> = p.px.chunks_exact(4).map(|c| c[1]).collect(); (*v.iter().min().unwrap(), *v.iter().max().unwrap()) };
        assert!(of(&b).1 as i32 - of(&b).0 as i32 > 105, "{:?}", of(&b));
        assert_eq!((b.w, b.h), (1500, 40));
        // grey stays grey
        assert!(b.px.chunks_exact(4).all(|c| c[0].abs_diff(c[1]) < 3 && c[1].abs_diff(c[2]) < 3));
    }

    #[test]
    fn a_small_one_gets_twice_as_big() {
        let p = pic(60, 40, |x, _| if x < 30 { [20; 3] } else { [220; 3] });
        let t = twice(&p);
        assert_eq!((t.w, t.h, t.px.len()), (120, 80, 120 * 80 * 4));
        // the edge stays where it was, flat parts stay flat
        assert!(t.px[(40 * 120 + 50) * 4] < 24 && t.px[(40 * 120 + 70) * 4] > 216);
        assert_eq!(better(&p, &p).w, 120);
    }
}
