//! "Music colours": while something plays, the bar glows in the cover's colour and
//! the glow moves with the sound, as in the Lucent videos. The glass takes the
//! colour too.
//!
//! The halo lives in its own window behind the bar, larger than it, that lets every
//! click through, so the glow never blocks the windows above the bar.

use super::*;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::Graphics::Direct2D::ID2D1PathGeometry1 as ID2D1PathGeometry;
use windows::Win32::UI::WindowsAndMessaging::{HTTRANSPARENT, SET_WINDOW_POS_FLAGS, WM_NCHITTEST, WS_EX_TRANSPARENT};
use windows_numerics::Vector2;

/// Room around the bar for the halo, in DIPs.
const SPREAD: f32 = 52.0;

pub(super) struct Glow {
    hwnd: HWND,
    layer: Layer,
    shown: bool,
    placed: Option<(i32, i32, i32, i32)>,
    /// How much of the glow shows (fades in and out).
    pub on: f32,
    /// Smoothed sound level.
    pub(super) level: f32,
    /// The cover's colour (0..1 each), shared with the bar's music wave.
    pub(super) rgb: (f32, f32, f32),
    to: (f32, f32, f32),
    cover_key: u64,
    /// What the bar's glass was last painted with: (on, colour).
    painted: (f32, (f32, f32, f32)),
    born: Instant,
    last: Instant,
    pub busy: bool,
    /// Frames since it was last drawn (while only the music moves it's drawn every other).
    skipped: u8,
}

impl Glow {
    pub(super) fn create(gfx: &Gfx) -> Option<Glow> {
        unsafe {
            let hinstance = GetModuleHandleW(None).ok()?;
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW
                    | WS_EX_TOPMOST
                    | WS_EX_NOACTIVATE
                    | WS_EX_NOREDIRECTIONBITMAP
                    | WS_EX_LAYERED
                    | WS_EX_TRANSPARENT,
                w!("DesktopHubNativeBarGlow"),
                w!("Desktop Hub taskbar glow"),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                Some(hinstance.into()),
                None,
            )
            .ok()?;
            // Layered + transparent: the pointer passes straight through.
            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
            let Ok(layer) = Layer::new(gfx, hwnd) else {
                let _ = DestroyWindow(hwnd);
                return None;
            };
            let now = Instant::now();
            Some(Glow {
                hwnd,
                layer,
                shown: false,
                placed: None,
                on: 0.0,
                level: 0.0,
                rgb: (1.0, 1.0, 1.0),
                to: (1.0, 1.0, 1.0),
                cover_key: u64::MAX,
                painted: (0.0, (1.0, 1.0, 1.0)),
                born: now,
                last: now,
                busy: true,
                skipped: 0,
            })
        }
    }

    pub(super) fn destroy(&self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }

    fn color(&self, a: f32) -> D2D1_COLOR_F {
        let c = self.rgb;
        rgba((c.0 * 255.0) as u8, (c.1 * 255.0) as u8, (c.2 * 255.0) as u8, a.clamp(0.0, 1.0))
    }

    /// The colour as light: a little lighter and at full brightness, so the halo
    /// reads as glow and not as a dark stain.
    fn light(&self, a: f32) -> D2D1_COLOR_F {
        let c = self.rgb;
        let (r, g, b) = (c.0 * 0.78 + 0.22, c.1 * 0.78 + 0.22, c.2 * 0.78 + 0.22);
        let max = r.max(g).max(b).max(0.001);
        rgba((r / max * 255.0) as u8, (g / max * 255.0) as u8, (b / max * 255.0) as u8, a.clamp(0.0, 1.0))
    }
}

impl Bar {
    /// Music is playing, the bar shows and "Music colours" is on.
    fn glow_wanted(&self) -> bool {
        self.prefs.ambient
            && self.visible
            && !self.fullscreen
            && !SUSPEND.load(Ordering::SeqCst)
            && self.media.as_ref().is_some_and(|m| m.playing)
    }

    pub(super) fn glow_wants_level(&self) -> bool {
        self.glow_wanted() || self.glow.as_ref().is_some_and(|g| g.on > 0.01)
    }

    /// Steps, places and draws the halo.
    pub(super) fn glow_frame(&mut self) {
        let Some(mut g) = self.glow.take() else { return };
        g.busy = self.glow_step(&mut g);
        self.glow_place(&mut g);
        // a soft halo: while only the music moves, every other frame is plenty
        let calm = self.wave_only && (g.on - 1.0).abs() < 0.01;
        if g.shown && (!calm || g.skipped >= 1) {
            g.skipped = 0;
            self.glow_render(&mut g);
        } else if g.shown {
            g.skipped += 1;
        }
        self.glow = Some(g);
    }

    fn glow_step(&mut self, g: &mut Glow) -> bool {
        let now = Instant::now();
        let dt = now.duration_since(g.last).as_secs_f32().min(0.05);
        g.last = now;
        let wanted = self.glow_wanted();

        // The cover's colour (or the theme's, for a track without one).
        let key = self.media.as_ref().and_then(|m| m.artwork.as_deref()).map(hash).unwrap_or(0);
        if key != g.cover_key {
            g.cover_key = key;
            let accent = self
                .media
                .as_ref()
                .and_then(|m| m.artwork.as_deref())
                .and_then(data_uri_bytes)
                .and_then(|bytes| self.gfx.accent_of(&bytes));
            let c = accent.unwrap_or((self.th.accent.0, self.th.accent.1, self.th.accent.2));
            g.to = (c.0 as f32 / 255.0, c.1 as f32 / 255.0, c.2 as f32 / 255.0);
            if g.on < 0.01 {
                g.rgb = g.to;
            }
        }
        let k = 1.0 - (-dt * 3.0).exp();
        g.rgb = (g.rgb.0 + (g.to.0 - g.rgb.0) * k, g.rgb.1 + (g.to.1 - g.rgb.1) * k, g.rgb.2 + (g.to.2 - g.rgb.2) * k);

        let target = if wanted { 1.0 } else { 0.0 };
        let rate = if wanted { 3.5 } else { 5.0 };
        g.on += (target - g.on) * (1.0 - (-dt * rate).exp());
        if (g.on - target).abs() < 0.003 {
            g.on = target;
        }

        if wanted {
            spawn_level_thread();
        }
        let level = if wanted && LEVEL_ON.load(Ordering::SeqCst) { f32::from_bits(LEVEL.load(Ordering::SeqCst)) } else { 0.0 };
        let attack = if level > g.level { 22.0 } else { 4.5 };
        g.level += (level - g.level) * (1.0 - (-dt * attack).exp());

        // The bar's glass carries the colour: repaint it while that changes.
        let (pon, prgb) = g.painted;
        let drift = (prgb.0 - g.rgb.0).abs() + (prgb.1 - g.rgb.1).abs() + (prgb.2 - g.rgb.2).abs();
        if (pon - g.on).abs() > 0.03 || (g.on > 0.01 && drift > 0.04) {
            self.moving = true;
        }
        g.on > 0.0 || target > 0.0
    }

    fn glow_place(&mut self, g: &mut Glow) {
        let Some((l, t, w, h)) = self.placed.filter(|_| self.visible && g.on > 0.004) else {
            if g.shown {
                unsafe {
                    let _ = ShowWindow(g.hwnd, SW_HIDE);
                }
                g.shown = false;
                g.placed = None;
            }
            return;
        };
        let m = (SPREAD * self.scale).ceil() as i32;
        let place = (l - m, t - m, w + 2 * m, h + 2 * m);
        if g.placed != Some(place) || !g.shown {
            let flags = SWP_NOACTIVATE | if g.shown { SET_WINDOW_POS_FLAGS(0) } else { SWP_SHOWWINDOW };
            unsafe {
                // Just under the bar.
                let _ = SetWindowPos(g.hwnd, Some(self.hwnd), place.0, place.1, place.2, place.3, flags);
            }
            g.placed = Some(place);
            g.shown = true;
        }
        g.layer.set_opacity((self.reveal * 1.4).min(1.0));
    }

    fn glow_render(&mut self, g: &mut Glow) {
        let Some((_, _, pw, ph)) = g.placed else { return };
        // drawn at half resolution and shown twice as big: it's all soft light, so it looks
        // the same, at a quarter of the pixels to fill and of the memory
        let s = self.scale / 2.0;
        let Ok(dc) = g.layer.begin(&self.gfx, (pw as u32).div_ceil(2), (ph as u32).div_ceil(2), s) else { return };
        unsafe {
            let _ = g.layer.root.SetTransform2(&windows_numerics::Matrix3x2 { M11: 2.0, M12: 0.0, M21: 0.0, M22: 2.0, M31: 0.0, M32: 0.0 });
        }
        let (bw, bh) = (self.rects.width, self.m.h);
        let (x0, y0) = (SPREAD, SPREAD);
        let on = g.on;
        // the beat (from the wave's beat finder): the halo breathes out on each one
        let flash = self.wave_flash;
        let lv = (g.level * 1.6 + 0.5 * flash).min(1.0);
        let tube = |e: f32| rounded(rect(x0 - e, y0 - e, bw + 2.0 * e, bh + 2.0 * e), bh / 2.0 + e);
        let halo = self.prefs.ambient;
        unsafe {
            if !halo {
                // skip straight to the pulse
            } else {
            // A soft halo hugging the bar, swelling a little with the sound.
            for i in 1..=12 {
                let f = i as f32 / 13.0;
                let e = (i as f32 * 3.3 * (1.0 + 0.35 * lv + 0.25 * flash)).min(SPREAD - 2.0);
                let a = on * (0.2 + 0.12 * lv + 0.14 * flash) * (1.0 - f).powf(1.2);
                if let Some(b) = self.gfx.solid(g.light(a)) {
                    dc.FillRoundedRectangle(&tube(e), &b);
                }
            }
            // A luminous edge hugging the glass.
            if let Some(b) = self.gfx.solid(g.light(on * (0.55 + 0.35 * lv))) {
                dc.DrawRoundedRectangle(&tube(1.5), &b, 3.0, None);
            }
            // The liquid edge: soft blobs along the bar, each breathing on its own
            // beat and swelling with the music, most around the music chip.
            let n = ((bw / 64.0).round() as usize).clamp(6, 24);
            let t = g.born.elapsed().as_secs_f32();
            let cy = y0 + bh / 2.0;
            let music = self.rects.music;
            if let Some(brush) = self.gfx.radial((0.0, 0.0), 1.0, 1.0, &[
                (0.0, g.light(on * (0.55 + 0.3 * lv))),
                (0.5, g.light(on * (0.26 + 0.18 * lv))),
                (1.0, g.light(0.0)),
            ]) {
                let bands = crate::spectrum::spread(n);
                for i in 0..n {
                    let cx = x0 + (i as f32 + 0.5) * bw / n as f32;
                    // each blob follows its part of the music (bass on the left) when it's
                    // heard; otherwise a slow breath
                    let wob = match &bands {
                        Some(b) => b[i] / lv.max(0.25),
                        None => 0.5 + 0.5 * (t * (1.1 + (i % 4) as f32 * 0.45) + i as f32 * 1.7).sin(),
                    }
                    .min(1.6);
                    let near = music.is_some_and(|m| cx - x0 >= m.left - 30.0 && cx - x0 <= m.right + 30.0);
                    let swell = if near { 1.5 } else { 1.0 };
                    let rx = bw / n as f32 * 0.95 + 14.0;
                    let ry = bh / 2.0 + 10.0 + (8.0 * wob + 34.0 * lv * wob) * swell;
                    brush.SetCenter(Vector2 { X: cx, Y: cy });
                    brush.SetRadiusX(rx);
                    brush.SetRadiusY(ry);
                    let e = D2D1_ELLIPSE { point: Vector2 { X: cx, Y: cy }, radiusX: rx, radiusY: ry };
                    dc.FillEllipse(&e, &brush);
                }
            }
            // A bloom of light rising from the music chip (or the bar's middle) on a beat.
            if flash > 0.04 {
                let mx = music.map(|m| x0 + (m.left + m.right) / 2.0).unwrap_or(x0 + bw / 2.0);
                let rx = 90.0 + 80.0 * flash;
                let ry = (SPREAD + bh * 0.4) * (0.6 + 0.4 * flash);
                if let Some(brush) = self.gfx.radial((mx, y0 + 2.0), rx, ry, &[
                    (0.0, rgba(255, 255, 255, (0.55 * flash * on).min(1.0))),
                    (0.25, g.light(0.5 * flash * on)),
                    (1.0, g.light(0.0)),
                ]) {
                    let e = D2D1_ELLIPSE { point: Vector2 { X: mx, Y: y0 + 2.0 }, radiusX: rx, radiusY: ry };
                    dc.FillEllipse(&e, &brush);
                }
            }
            }
        }
        let _ = lv;
        let _ = g.layer.end(&self.gfx);
    }

    /// The bar's glass takes the cover's colour (drawn over the glass, under its contents).
    pub(super) fn paint_tint(
        &mut self,
        dc: &ID2D1DeviceContext,
        shape: &ID2D1PathGeometry,
        fill_r: Option<&windows::Win32::Graphics::Direct2D::ID2D1GeometryRealization>,
        edge_r: Option<&windows::Win32::Graphics::Direct2D::ID2D1GeometryRealization>,
    ) {
        let h = self.m.h;
        let ambient = self.prefs.ambient;
        let Some(g) = self.glow.as_mut() else { return };
        g.painted = (g.on, g.rgb);
        // the glass only takes the cover's colour with "Music colours" on
        if g.on < 0.01 || !ambient {
            return;
        }
        let (fill, rim_top, rim) = (g.color(0.4 * g.on), g.color(0.75 * g.on), g.color(0.45 * g.on));
        if let Some(b) = self.gfx.solid(fill) {
            match fill_r {
                Some(r) => Gfx::draw_realized(dc, r, &b.into()),
                None => unsafe { dc.FillGeometry(shape, &b, None) },
            }
        }
        if let Some(b) = self.gfx.gradient((0.0, -6.0), (0.0, h), &[(0.0, rim_top), (0.5, rim), (1.0, rim_top)]) {
            match edge_r {
                Some(r) => Gfx::draw_realized(dc, r, &b.into()),
                None => unsafe { dc.DrawGeometry(shape, &b, 1.2, None) },
            }
        }
    }
}

pub(super) extern "system" fn glow_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}
