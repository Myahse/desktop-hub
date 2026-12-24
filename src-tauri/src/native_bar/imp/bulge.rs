//! The liquid glass bulge from the Lucent videos: under the pointer, the bar's glass
//! rises in a smooth bump about three icons wide. The bump glides along with the
//! pointer on a spring and wobbles a little as it rises and settles.
//!
//! The bar's window keeps some room above the glass for the bump (`HEAD`). A window
//! region leaves that room out, so it lets clicks through, except around an active
//! bump while the pointer is on the bar.

use super::*;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN};
use windows::Win32::Graphics::Direct2D::ID2D1PathGeometry1 as ID2D1PathGeometry;
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::{CombineRgn, CreatePolygonRgn, CreateRectRgn, DeleteObject, SetWindowRgn, RGN_OR, WINDING};
use windows_numerics::Vector2;

/// Room above the glass for the bump and the music wave, in DIPs.
pub(super) const HEAD: f32 = 68.0;
/// How high the bump rises at rest under the pointer, in DIPs.
const BULGE_H: f32 = 9.0;
/// The Christmas lights: their colours, and how far apart they hang (DIPs).
const LIGHTS: [(u8, u8, u8); 5] = [(255, 69, 58), (255, 200, 60), (52, 211, 100), (74, 158, 255), (255, 110, 199)];
const LIGHTS_APART: f32 = 26.0;

/// Every third light is out, another one at each step.
fn light_lit(i: usize, step: u32) -> bool {
    (i + step as usize) % 3 != 0
}

/// How far the string hangs down, `x` along it: held up between every two lights.
fn light_sag(x: f32) -> f32 {
    let u = (x / (2.0 * LIGHTS_APART)).fract();
    0.8 + 3.4 * (1.0 - (2.0 * u - 1.0).powi(2))
}
/// How high the music wave swells on a loud beat, in DIPs.
const WAVE_H: f32 = 34.0;

impl Bar {
    pub(super) fn head_px(&self) -> i32 {
        (HEAD * self.scale).round() as i32
    }

    /// Half the bump's width: about one and a half icon slots either side.
    fn bulge_half(&self) -> f32 {
        (self.m.slot + self.m.app_gap) * 1.6
    }

    /// Where the bump sits, kept on the straight part of the glass.
    fn bulge_cx(&self) -> f32 {
        let r = self.m.h / 2.0;
        let half = self.bulge_half();
        let (lo, hi) = (r + half * 0.8, self.rects.width - r - half * 0.8);
        if hi <= lo {
            self.rects.width / 2.0
        } else {
            self.bulge_x.clamp(lo, hi)
        }
    }

    /// Steps the bump's springs; true while it moves.
    pub(super) fn bulge_step(&mut self, dt: f32) -> bool {
        let over = self.visible && self.pointer.is_some();
        if let Some((x, _)) = self.pointer {
            if self.bulge_a.abs() < 0.02 && self.bulge_av.abs() < 0.05 {
                // Rising from flat: start under the pointer rather than sliding over.
                self.bulge_x = x;
                self.bulge_xv = 0.0;
            }
        }
        let target_a = if over { 1.0 } else { 0.0 };
        let target_x = self.pointer.map(|p| p.0).unwrap_or(self.bulge_x);
        let n = (dt / 0.004).ceil().max(1.0) as u32;
        let h = dt / n as f32;
        for _ in 0..n {
            // Rising overshoots and wobbles a little, like liquid; it follows the pointer smoothly.
            let (k, c) = if over { (210.0, 11.0) } else { (260.0, 20.0) };
            let acc = -k * (self.bulge_a - target_a) - c * self.bulge_av;
            self.bulge_av += acc * h;
            self.bulge_a += self.bulge_av * h;
            let acc = -320.0 * (self.bulge_x - target_x) - 34.0 * self.bulge_xv;
            self.bulge_xv += acc * h;
            self.bulge_x += self.bulge_xv * h;
        }
        let settled_a = (self.bulge_a - target_a).abs() < 0.002 && self.bulge_av.abs() < 0.02;
        if settled_a {
            self.bulge_a = target_a;
            self.bulge_av = 0.0;
        }
        let settled_x = (self.bulge_x - target_x).abs() < 0.2 && self.bulge_xv.abs() < 1.0;
        if settled_x {
            self.bulge_x = target_x;
            self.bulge_xv = 0.0;
        }
        let waving = self.wave_step(dt);
        // only the music moves (no bump under the pointer): it can run at half rate
        self.wave_only = waving && settled_a && settled_x;
        !(settled_a && settled_x) || waving
    }

    /// "It moves with the music": the glass around the music chip swells with the
    /// sound. Reuses the level the glow already reads, so it adds no audio work, and
    /// stops asking for frames once the music is quiet or paused.
    fn wave_step(&mut self, dt: f32) -> bool {
        let playing = self.visible && self.media.as_ref().is_some_and(|m| m.playing);
        // The raw level straight from the reader (not the glow's slow one), so the wave
        // jumps with each hit and drops in the gaps.
        // How loud the music really is (the same scale for every song): the five bands
        // when they're heard, else Windows' meter.
        let raw = if !(playing && LEVEL_ON.load(Ordering::SeqCst)) {
            0.0
        } else if BANDS_ON.load(Ordering::SeqCst) {
            let b: Vec<f32> = (0..5).map(|i| f32::from_bits(BANDS[i].load(Ordering::SeqCst))).collect();
            // the drums and bass carry the wave; the voices and cymbals add to it
            (0.32 * b[0] + 0.24 * b[1] + 0.2 * b[2] + 0.14 * b[3] + 0.1 * b[4]).min(1.0)
        } else {
            (f32::from_bits(LEVEL.load(Ordering::SeqCst)) / 0.45).min(1.0)
        };
        let on = self.glow.as_ref().map(|g| g.on).unwrap_or(0.0);
        let k = if raw > self.wave_level { 40.0 } else { 14.0 };
        self.wave_level += (raw - self.wave_level) * (1.0 - (-dt * k).exp());
        // on a fixed scale, so a calm song makes a calm wave and a loud one a tall one
        let norm = self.wave_level.clamp(0.0, 1.0);
        // contrast: the gaps go almost flat, the hits stand tall
        let level = norm.powf(1.4) * on;
        let target = level;
        let rate = if target > self.wave_a { 30.0 } else { 9.0 };
        self.wave_a += (target - self.wave_a) * (1.0 - (-dt * rate).exp());
        // the liquid flows faster when it's loud and nearly stops in the quiet
        self.wave_t = (self.wave_t + dt * (0.35 + 1.3 * norm)) % 600.0;
        let t = self.wave_t;

        // Beats: the level jumping above its own recent average. Each one sends a
        // ripple out from the music chip and lights the crest.
        self.wave_avg += (norm - self.wave_avg) * (1.0 - (-dt * 3.0).exp());
        let since = if self.wave_last_beat < 0.0 || t < self.wave_last_beat { 9.0 } else { t - self.wave_last_beat };
        if playing && norm > self.wave_avg * 1.18 + 0.08 && since > 0.14 {
            let strength = ((norm - self.wave_avg) * 2.5).clamp(0.3, 1.0);
            self.wave_beats.push((t, strength));
            if self.wave_beats.len() > 10 {
                self.wave_beats.remove(0);
            }
            self.wave_last_beat = t;
            // the lights change with the beat, but not so fast that they flicker
            if self.lights_at.elapsed().as_millis() > 330 {
                self.lights_step = self.lights_step.wrapping_add(1);
                self.lights_at = std::time::Instant::now();
            }
            self.wave_flash = self.wave_flash.max(strength);
        }
        self.wave_flash *= (-dt * 5.0).exp();
        self.wave_beats.retain(|(at, _)| {
            let age = if t >= *at { t - *at } else { 9.0 };
            age < 1.6
        });

        if self.wave_a < 0.004 && target == 0.0 && self.wave_beats.is_empty() {
            self.wave_a = 0.0;
            self.wave_flash = 0.0;
            return false;
        }
        true
    }

    /// A colour turned around the colour wheel by `deg` (keeps its brightness).
    fn hue_turn((r, g, b): (f32, f32, f32), deg: f32) -> (f32, f32, f32) {
        let a = deg.to_radians();
        let (cos, sin) = (a.cos(), a.sin());
        let k: f32 = 1.0 / 3.0;
        let sq = k.sqrt();
        let m = |x: f32, y: f32, z: f32| (x * (cos + (1.0 - cos) * k) + y * (k * (1.0 - cos) - sq * sin) + z * (k * (1.0 - cos) + sq * sin)).clamp(0.0, 1.0);
        (m(r, g, b), m(g, b, r), m(b, r, g))
    }

    /// The wave runs along the whole top of the bar (its middle and half-length); it
    /// ripples out from the music chip (`wave_origin`).
    fn wave_span(&self) -> Option<(f32, f32)> {
        let w = self.rects.width;
        Some((w / 2.0, (w - self.m.h) / 2.0))
    }

    fn wave_origin(&self) -> f32 {
        self.rects.music.map(|m| (m.left + m.right) / 2.0).unwrap_or(self.rects.width / 2.0)
    }

    /// The music wave in the cover's colour: the swell filled with it, a bright crest
    /// and a soft halo that grows with the beat.
    /// How far the bottom edge is raised at `x`: with the wave, a little less than the top.
    pub(super) fn low_lift(&self, x: f32) -> f32 {
        (self.wave_lift(x) * 0.62).min(self.m.h * 0.5)
    }

    pub(super) fn paint_wave_colour(&mut self, dc: &ID2D1DeviceContext) {
        if self.wave_a < 0.02 {
            return;
        }
        let Some((mx, half)) = self.wave_span() else { return };
        let base = self.glow.as_ref().map(|g| g.rgb).unwrap_or((0.55, 0.45, 1.0));
        let (r, g, b) = base;
        let c = |a: f32| rgba((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8, a.clamp(0.0, 1.0));
        let flash = self.wave_flash;
        let a = self.wave_a.max(0.35 * flash);
        // Along the bar the colour drifts either side of the cover's, slowly turning.
        let turn = 28.0 + 10.0 * (self.wave_t * 0.4).sin();
        let tone = |rgb: (f32, f32, f32), alpha: f32, lift: f32| {
            rgba(
                ((rgb.0 * (1.0 - lift) + lift) * 255.0) as u8,
                ((rgb.1 * (1.0 - lift) + lift) * 255.0) as u8,
                ((rgb.2 * (1.0 - lift) + lift) * 255.0) as u8,
                alpha.clamp(0.0, 1.0),
            )
        };
        let left_c = Self::hue_turn(base, -turn);
        let right_c = Self::hue_turn(base, turn);
        let top = 0.5;
        let steps = ((2.0 * half) / 10.0).ceil().max(2.0) as usize;
        let crest: Vec<(f32, f32)> = (0..=steps)
            .map(|i| {
                let x = mx - half + 2.0 * half * i as f32 / steps as f32;
                (x, top - self.wave_lift(x).min(HEAD - 1.0))
            })
            .collect();
        let mut fill = crest.clone();
        fill.push((mx + half, top + 7.0));
        fill.push((mx - half, top + 7.0));
        let gfx = &self.gfx;
        unsafe {
            // the swell, coloured: strongest at the crest, fading into the glass
            if let Some(br) = gfx.gradient((0.0, top - WAVE_H), (0.0, top + 7.0), &[
                (0.0, c(0.75 * a)),
                (0.55, c(0.35 * a)),
                (1.0, c(0.0)),
            ]) {
                let brush: ID2D1Brush = br.into();
                gfx.fill_polygon(dc, &fill, &brush);
            }
        }
        // a tint across the swell: the turned colours at the ends
        unsafe {
            if let Some(br) = gfx.gradient((mx - half, 0.0), (mx + half, 0.0), &[
                (0.0, tone(left_c, 0.45 * a, 0.0)),
                (0.5, tone(base, 0.0, 0.0)),
                (1.0, tone(right_c, 0.45 * a, 0.0)),
            ]) {
                let brush: ID2D1Brush = br.into();
                gfx.fill_polygon(dc, &fill, &brush);
            }
        }
        // an echo: a fainter line trailing just under the crest, a beat behind
        let echo: Vec<(f32, f32)> = crest
            .iter()
            .step_by(2)
            .map(|&(x, _)| (x, top + 1.5 - (self.wave_lift_at(x, self.wave_t - 0.12) * 0.82).min(HEAD - 1.0)))
            .collect();
        gfx.stroke_path(dc, &echo, tone(right_c, 0.35 * a, 0.35), 1.2, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN);
        // the halo (wider and brighter on a beat), then the crest, flashing white
        gfx.stroke_path(dc, &crest, c((0.16 + 0.22 * flash) * a), 7.0 + 6.0 * flash, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN);
        gfx.stroke_path(dc, &crest, tone(base, 0.95 * a, 0.45 + 0.4 * flash), 1.6 + 0.6 * flash, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN);
    }

    /// How far the wave lifts the glass's top edge at `x`.
    fn wave_lift(&self, x: f32) -> f32 {
        self.wave_lift_at(x, self.wave_t)
    }

    /// The wave at `x` at time `t`: a liquid swell (three layers drifting at their own
    /// speeds) plus every recent beat running outward from the music chip.
    fn wave_lift_at(&self, x: f32, t: f32) -> f32 {
        if self.wave_a <= 0.0 && self.wave_beats.is_empty() {
            return 0.0;
        }
        let Some((mx, half)) = self.wave_span() else { return 0.0 };
        let u = (x - mx) / half;
        if u.abs() >= 1.0 {
            return 0.0;
        }
        // the whole length, easing off just at the rounded ends
        let edge = ((1.0 - u.abs()) / 0.06).clamp(0.0, 1.0);
        let env = edge * edge * (3.0 - 2.0 * edge);
        let _ = mx;
        let d = (x - self.wave_origin()).abs();
        // the liquid: lobes rolling outward plus a slow swell drifting the other way
        let liquid = 0.5
            + 0.26 * (t * 7.5 - d / 15.0).sin()
            + 0.14 * (t * 4.1 - d / 33.0 + 1.3).sin()
            + 0.1 * (t * 1.7 + x / 61.0).sin();
        let mut lift = 0.8 * self.wave_a * liquid.max(0.0);
        // the beats: a crest racing outward, fading as it goes
        for &(at, strength) in &self.wave_beats {
            let age = t - at;
            if !(0.0..1.6).contains(&age) {
                continue;
            }
            let front = age * 540.0;
            let width = 26.0 + age * 40.0;
            let u = (d - front) / width;
            lift += strength * 0.75 * (-age * 2.4).exp() * (-u * u).exp();
        }
        WAVE_H * env * lift.min(1.15)
    }

    /// How far the glass's top edge is lifted at `x`, by the bump and the wave.
    pub(super) fn lift_at(&self, x: f32) -> f32 {
        let u = (x - self.bulge_cx()) / self.bulge_half();
        let k = if u.abs() < 1.0 { 0.5 + 0.5 * (std::f32::consts::PI * u).cos() } else { 0.0 };
        (self.bulge_a.max(0.0) * BULGE_H * k + self.wave_lift(x)).min(HEAD - 1.0)
    }

    fn lights_on(&self) -> bool {
        self.prefs.lights.unwrap_or_else(crate::native_desk::snow::by_default)
    }

    /// Twice a second: without music the lights change slowly by themselves.
    pub(super) fn lights_tick(&mut self) {
        if !self.visible || self.fullscreen || !self.lights_on() || self.lights_at.elapsed().as_millis() < 1400 || crate::native_desk::snow::still() {
            return;
        }
        self.lights_step = self.lights_step.wrapping_add(1);
        self.lights_at = std::time::Instant::now();
        // (what moves already draws them)
        if !self.moving {
            let before = std::mem::replace(&mut self.wave_only, true);
            self.render();
            self.wave_only = before;
        }
    }

    /// A string of little coloured lights along the top edge, behind the icons.
    pub(super) fn paint_lights(&self, dc: &ID2D1DeviceContext) {
        use windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE;
        use windows_numerics::Vector2;
        if !self.lights_on() {
            return;
        }
        let (w, rad) = (self.rects.width, self.m.h / 2.0);
        let (left, right) = (rad * 0.7, w - rad * 0.7);
        let Some(string) = self.gfx.solid(rgba(22, 60, 40, 0.95)) else { return };
        let y = |x: f32| crate::native_desk::snow::corner_drop(x, 0.0, w, rad) - self.lift_at(x) + light_sag(x - left);
        let dot = |x: f32, y: f32, rx: f32, ry: f32| D2D1_ELLIPSE { point: Vector2 { X: x, Y: y }, radiusX: rx, radiusY: ry };
        unsafe {
            let n = ((right - left) / 6.0).ceil().max(1.0) as usize;
            let at = |i: usize| left + (right - left) * i as f32 / n as f32;
            for i in 0..n {
                let (a, b) = (at(i), at(i + 1));
                dc.DrawLine(Vector2 { X: a, Y: y(a) }, Vector2 { X: b, Y: y(b) }, &string, 1.1, None);
            }
            let mut x = left + LIGHTS_APART / 2.0;
            let mut i = 0usize;
            while x < right {
                let (r, g, b) = LIGHTS[i % LIGHTS.len()];
                let top = y(x);
                let lit = light_lit(i, self.lights_step);
                if lit {
                    // its glow
                    for (size, a) in [(8.5, 0.10), (6.0, 0.20)] {
                        if let Some(c) = self.gfx.solid(rgba(r, g, b, a)) {
                            dc.FillEllipse(&dot(x, top + 4.6, size, size), &c);
                        }
                    }
                }
                dc.FillEllipse(&dot(x, top + 1.0, 1.7, 1.5), &string);
                if let Some(c) = self.gfx.solid(rgba(r, g, b, if lit { 1.0 } else { 0.38 })) {
                    dc.FillEllipse(&dot(x, top + 5.0, 2.6, 3.7), &c);
                }
                if lit {
                    if let Some(c) = self.gfx.solid(rgba(255, 255, 255, 0.75)) {
                        dc.FillEllipse(&dot(x - 0.7, top + 4.2, 0.8, 1.3), &c);
                    }
                }
                x += LIGHTS_APART;
                i += 1;
            }
        }
    }

    /// The snow lying along the top of the bar; it rides the wave and the bump.
    pub(super) fn paint_snow(&self, dc: &ID2D1DeviceContext) {
        use crate::native_desk::snow;
        let (w, rad) = (self.rects.width, self.m.h / 2.0);
        let inset = rad * 0.45;
        let mut r = windows::Win32::Foundation::RECT::default();
        if !snow::snowing() || unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowRect(self.hwnd, &mut r) }.is_err() {
            return;
        }
        let (s, x0) = (self.scale, r.left as f32);
        snow::lies_on(snow::On::Bar, "", x0 + inset * s, x0 + (w - inset) * s, r.top as f32 + HEAD * s, s);
        snow::draw_on(&self.gfx, dc, snow::On::Bar, "", (inset, w - inset), 1.0, 6.0, &|x| snow::corner_drop(x, 0.0, w, rad) - self.lift_at(x));
    }

    /// The glass's outline, `d` DIPs inside the tube, with the bump on its top edge.
    pub(super) fn tube_path(&self, d: f32) -> Option<ID2D1PathGeometry> {
        let (w, h) = (self.rects.width, self.m.h);
        let (l, t, r, b) = (d, d, w - d, h - d);
        let rad = (b - t) / 2.0;
        if r - l < 2.0 * rad {
            return None;
        }
        let (x0, x1) = (l + rad, r - rad);
        let mut pts: Vec<(f32, f32)> = Vec::with_capacity(220);
        // the bump and the wave are smooth: a point every 10 DIPs is plenty
        let steps = ((x1 - x0) / 10.0).ceil().max(1.0) as usize;
        for i in 0..=steps {
            let x = x0 + (x1 - x0) * i as f32 / steps as f32;
            pts.push((x, t - self.lift_at(x)));
        }
        let cy = t + rad;
        for i in 1..=24 {
            let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * i as f32 / 24.0;
            pts.push((x1 + rad * a.cos(), cy + rad * a.sin()));
        }
        // The bottom edge rides the music wave too (a little less than the top), so the
        // whole glass undulates like a ribbon rather than only its top.
        if self.wave_a > 0.0 || !self.wave_beats.is_empty() {
            for i in (0..=steps).rev() {
                let x = x0 + (x1 - x0) * i as f32 / steps as f32;
                let lift = self.low_lift(x);
                pts.push((x, b - lift));
            }
        } else {
            pts.push((x0, b));
        }
        for i in 1..24 {
            let a = std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * i as f32 / 24.0;
            pts.push((x0 + rad * a.cos(), cy + rad * a.sin()));
        }
        unsafe {
            let path = self.gfx.factory.CreatePathGeometry().ok()?;
            let sink = path.Open().ok()?;
            sink.BeginFigure(Vector2 { X: pts[0].0, Y: pts[0].1 }, D2D1_FIGURE_BEGIN_FILLED);
            for p in &pts[1..] {
                sink.AddLine(Vector2 { X: p.0, Y: p.1 });
            }
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            sink.Close().ok()?;
            Some(path)
        }
    }

    /// Lets clicks through the room above the glass, except around an active bump.
    pub(super) fn bulge_region(&mut self, w: i32, h: i32) {
        let head = self.head_px();
        let active = self.bulge_a > 0.02 || self.bulge_av.abs() > 0.05;
        let s = self.scale;
        let half = ((self.bulge_half() + 6.0) * s).ceil() as i32;
        let cx = (self.bulge_cx() * s).round() as i32;
        // the snow lying on the glass, as high as it stands at each place
        let inset = self.m.h / 2.0 * 0.45;
        let heaps = if crate::native_desk::snow::snowing() { crate::native_desk::snow::bar_heights() } else { Vec::new() };
        let snow_at = |x: f32| {
            let i = (x - inset) / crate::native_desk::snow::CELL;
            // (the neighbours too: it slopes)
            [i - 0.5, i + 0.5].iter().filter(|i| **i >= 0.0).filter_map(|i| heaps.get(*i as usize)).copied().fold(0.0f32, f32::max)
        };
        // While the music wave is up, the room above the glass shows just under the wave's
        // outline (so clicks still reach your windows everywhere else).
        let mut wave_pts: Vec<POINT> = Vec::new();
        let mut wave_key: i32 = 0;
        if self.wave_a > 0.0 {
            if let Some((mx, wh)) = self.wave_span() {
                let (a, b) = (mx - wh, mx + wh);
                wave_pts.push(POINT { x: (a * s).floor() as i32, y: head });
                let mut x = a;
                while x <= b {
                    // a little roomier than the wave, since this is only redone 20 times a second
                    let lift = (self.wave_lift(x) + 6.0 + snow_at(x)).min(HEAD - 1.0);
                    let y = head - ((lift + 5.0) * s).ceil() as i32;
                    let yq = (y / 6) * 6;
                    wave_pts.push(POINT { x: (x * s).round() as i32, y: yq.max(0) });
                    wave_key = wave_key.wrapping_mul(31).wrapping_add(yq);
                    x += 8.0;
                }
                wave_pts.push(POINT { x: (b * s).ceil() as i32, y: head });
            }
        }
        // (in steps, so it isn't redone for every flake)
        let steps: Vec<i32> = heaps.iter().map(|h| if *h < 0.15 { 0 } else { ((h + 1.5) * s / 5.0).ceil() as i32 * 5 }).collect();
        let snow_key = steps.iter().fold(0i32, |k, v| k.wrapping_mul(31).wrapping_add(*v));
        let key = (w, h ^ snow_key.wrapping_shl(9), head ^ wave_key.wrapping_shl(6), if active { cx / 2 } else { i32::MIN });
        if self.region_key == Some(key) {
            return;
        }
        // While the wave moves, its outline changes every frame: hand Windows a new one at
        // most 20 times a second (a new window region costs the whole desktop a redraw).
        if wave_pts.len() > 2 && self.region_at.is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(50)) {
            return;
        }
        self.region_at = Some(std::time::Instant::now());
        self.region_key = Some(key);
        unsafe {
            // The glass (a pixel of room for its soft edge) ...
            let rgn = CreateRectRgn(0, head - 1, w, h);
            if steps.iter().any(|v| *v > 0) {
                let cell = crate::native_desk::snow::CELL * s;
                let mut pts = vec![POINT { x: (inset * s) as i32, y: head }];
                for (i, v) in steps.iter().enumerate() {
                    let x = inset * s + i as f32 * cell;
                    let y = (head - v).max(0);
                    pts.push(POINT { x: x as i32, y });
                    pts.push(POINT { x: ((x + cell) as i32).min(w), y });
                }
                pts.push(POINT { x: pts[pts.len() - 1].x, y: head });
                let heap = CreatePolygonRgn(&pts, WINDING);
                CombineRgn(Some(rgn), Some(rgn), Some(heap), RGN_OR);
                let _ = DeleteObject(heap.into());
            }
            if active {
                // ... and the bump above it.
                let bump = CreateRectRgn(cx - half, 0, cx + half, head + 1);
                CombineRgn(Some(rgn), Some(rgn), Some(bump), RGN_OR);
                let _ = DeleteObject(bump.into());
            }
            if wave_pts.len() > 2 {
                // ... and the music wave, following its shape.
                let band = CreatePolygonRgn(&wave_pts, WINDING);
                CombineRgn(Some(rgn), Some(rgn), Some(band), RGN_OR);
                let _ = DeleteObject(band.into());
            }
            // The window owns the region from here on.
            SetWindowRgn(self.hwnd, Some(rgn), false);
        }
    }
}
