//! Ambient: the Hub can wash the desktop wallpaper and drive keyboard RGB (through
//! OpenRGB) with colours from what is happening.

use super::common::{chip, header, header_buttons};
use super::{Ctx, Slot};
use crate::ambient::AmbientStatus;
use crate::native_hub::ui::{th, Btn, Ui};
use crate::native_bar::gfx::rect;
use tauri::Manager;

pub struct Ambient {
    status: Option<AmbientStatus>,
    slot: Slot<Result<AmbientStatus, String>>,
    loaded: bool,
    busy: bool,
    host: String,
    error: Option<String>,
}

impl Ambient {
    pub fn new() -> Self {
        Self { status: None, slot: Slot::new(), loaded: false, busy: false, host: "127.0.0.1:6742".into(), error: None }
    }

    /// Saves settings (changing one switch, or the host), then reads the status again.
    fn save(&mut self, app: &tauri::AppHandle, enabled: Option<bool>, keyboard: Option<bool>, wallpaper: Option<bool>, pulse: bool) {
        let Some(s) = self.status.as_ref().map(|s| s.settings.clone()) else { return };
        self.busy = true;
        let host = if self.host.trim().is_empty() { "127.0.0.1:6742".to_string() } else { self.host.trim().to_string() };
        let app = app.clone();
        self.slot.load(move || {
            crate::ambient::set_ambient_settings(
                app.state(),
                enabled.unwrap_or(s.enabled),
                keyboard.unwrap_or(s.keyboard),
                wallpaper.unwrap_or(s.wallpaper),
                host,
            )?;
            if pulse {
                crate::ambient::pulse_ambient(app.clone(), app.state(), "idle".into())?;
            }
            crate::ambient::get_ambient_status(app.clone(), app.state())
        });
    }

    pub fn paint(&mut self, ui: &mut Ui, ctx: &mut Ctx) {
        if let Some(r) = self.slot.take() {
            self.busy = false;
            match r {
                Ok(s) => {
                    self.host = s.settings.openrgb_host.clone();
                    self.status = Some(s);
                    self.error = None;
                }
                Err(e) => self.error = Some(e),
            }
        }
        if !self.loaded {
            self.loaded = true;
            let app = ctx.app.clone();
            self.slot.load(move || crate::ambient::get_ambient_status(app.clone(), app.state()));
        }
        let a = ctx.area;
        let y = header(ui, a, "Ambient", "Once activated, the Hub can change your desktop wallpaper and drive keyboard RGB");
        let on = self.status.as_ref().is_some_and(|s| s.settings.enabled);
        if header_buttons(ui, a, &[(if on { "Ambient ON" } else { "Activate" }, if on { Btn::Primary } else { Btn::Ghost })]).is_some() && !self.busy {
            self.save(ctx.app, Some(!on), None, None, !on);
        }
        if let Some(e) = self.error.clone() {
            ui.text(&e, rect(a.left, y - 16.0, a.right - a.left, 18.0), 12.0, 600, th::BAD);
        }
        let Some(s) = self.status.clone() else {
            ui.text("Checking…", rect(a.left, y, 300.0, 20.0), 13.0, 500, th::MUTED);
            return;
        };
        let st = &s.settings;

        // The hero: the last colour, glowing.
        let hero = rect(a.left, y, a.right - a.left, 130.0);
        ui.card(hero, 20.0, false);
        let (r, g, b) = (st.last_r, st.last_g, st.last_b);
        if let Some(br) = ui.gfx.radial((hero.left + 70.0, hero.top + 65.0), 120.0, 90.0, &[(0.0, crate::native_bar::gfx::rgba(r, g, b, 0.45)), (1.0, crate::native_bar::gfx::rgba(r, g, b, 0.0))]) {
            let brush: windows::Win32::Graphics::Direct2D::ID2D1Brush = br.into();
            unsafe { ui.dc.FillRoundedRectangle(&crate::native_bar::gfx::rounded(hero, 20.0), &brush) };
        }
        let sw = rect(hero.left + 30.0, hero.top + 25.0, 80.0, 80.0);
        ui.fill(sw, 40.0, (r, g, b, 1.0));
        ui.stroke(sw, 40.0, (255, 255, 255, 0.3), 1.5);
        let tx = sw.right + 24.0;
        chip(ui, tx, hero.top + 24.0, if st.enabled { "REACTING" } else { "STANDBY" }, if st.enabled { th::GOOD } else { th::MUTED });
        let last = if st.last_reason.is_empty() { "No pulse yet".to_string() } else { format!("Last pulse: {}", st.last_reason) };
        ui.text(&last, rect(tx, hero.top + 50.0, hero.right - tx - 20.0, 26.0), 18.0, 700, th::TEXT);
        ui.text(&s.openrgb.message, rect(tx, hero.top + 80.0, hero.right - tx - 20.0, 20.0), 12.5, 500, th::MUTED);

        // Settings and tests, side by side.
        let top = hero.bottom + 18.0;
        let half = (a.right - a.left - 18.0) / 2.0;
        let left = rect(a.left, top, half, 210.0);
        ui.card(left, 18.0, false);
        let (lx, mut ly) = (left.left + 18.0, left.top + 16.0);
        for (label, val, which) in [("Keyboard lighting (OpenRGB)", st.keyboard, 0), ("Desktop wallpaper wash", st.wallpaper, 1)] {
            ui.text(label, rect(lx, ly, half - 100.0, 30.0), 13.5, 600, th::TEXT);
            if ui.toggle(rect(left.right - 18.0 - 46.0, ly + 3.0, 46.0, 24.0), val, &format!("amb-{which}")) && !self.busy {
                if which == 0 {
                    self.save(ctx.app, None, Some(!val), None, false);
                } else {
                    self.save(ctx.app, None, None, Some(!val), false);
                }
            }
            ly += 40.0;
        }
        ui.text("OpenRGB host", rect(lx, ly, 200.0, 20.0), 12.0, 600, th::SOFT);
        ly += 22.0;
        let (_, entered) = ui.field("amb-host", rect(lx, ly, half - 36.0 - 84.0, 34.0), &mut self.host, "127.0.0.1:6742");
        if (ui.button(rect(left.right - 18.0 - 76.0, ly, 76.0, 34.0), "Save", Btn::Ghost) || entered) && !self.busy {
            self.save(ctx.app, None, None, None, false);
        }
        ly += 42.0;
        ui.para_lines("Install OpenRGB → Settings → Enable SDK Server (port 6742).", lx, ly, half - 36.0, 11.5, 500, th::MUTED, 2);

        let right = rect(a.left + half + 18.0, top, half, 210.0);
        ui.card(right, 18.0, false);
        let rx = right.left + 18.0;
        ui.text("Test reactions", rect(rx, right.top + 16.0, half - 36.0, 22.0), 14.5, 700, th::TEXT);
        let mut bx = rx;
        let mut by = right.top + 52.0;
        for kind in ["Music", "Mail", "Event", "News", "Alert"] {
            let w = ui.width(kind, 12.5, 600) + 30.0;
            if bx + w > right.right - 18.0 {
                bx = rx;
                by += 44.0;
            }
            if ui.button(rect(bx, by, w, 34.0), kind, Btn::Ghost) && !self.busy {
                self.busy = true;
                let (app, k) = (ctx.app.clone(), kind.to_lowercase());
                self.slot.load(move || crate::ambient::pulse_ambient(app.clone(), app.state(), k));
            }
            bx += w + 8.0;
        }
        ui.para_lines("While Ambient is on, Spotify art, unread mail, and reminders push colours automatically.", rx, right.bottom - 56.0, half - 36.0, 11.5, 500, th::MUTED, 2);
    }
}
