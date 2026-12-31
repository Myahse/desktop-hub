//! Welcome: a short tour for someone who just installed Desktop Hub. Opens by itself the
//! first time, and stays in the Hub's list to come back to.

use super::common::header;
use super::Ctx;
use crate::native_bar::gfx::rect;
use crate::native_hub::ui::{th, Btn, Ui};
use tauri::Manager;

/// (icon, title, what it is, how to use it)
const STEPS: [(&str, &str, &str, &str); 6] = [
    (
        "desktop",
        "Welcome to Desktop Hub",
        "A Mac-style desktop for Windows: a floating taskbar, a dynamic island at the top, widgets, and Momo the little cat. Your wallpaper stays yours.",
        "Everything is native and light. This tour takes a minute; you can leave it any time and find it again in the Hub.",
    ),
    (
        "widgets",
        "The taskbar",
        "Your apps (hover for live previews), a Start menu with folders and search, music that makes the bar move, and live chips: weather, CPU, WhatsApp, Spotify and 100 more.",
        "Drag an app off the bar to put it on the desktop. Start → Taskbar settings changes the theme, the chips and the island's colour.",
    ),
    (
        "music",
        "The island",
        "The notch at the top shows what's playing, messages, calls (with Answer and Decline), timers, downloads, the weather, your next meeting and your earbuds' battery.",
        "Hover it to grow it, click it for the player. Swipe up on a notice to close it. The moon button turns on Focus.",
    ),
    (
        "search",
        "Spotlight and hot corners",
        "Alt+Space opens Spotlight: apps, windows, sums, the web, and commands like record, update or settings.",
        "Push the pointer into a corner: top-left shows all windows, top-right the desktop, bottom-left Start, bottom-right Spotlight.",
    ),
    (
        "widgets",
        "Widgets",
        "More than 200: clocks, calendars, system stats, notes, app widgets, Desktop stacks, Bluetooth batteries, anime and design tools.",
        "Start → Add widgets. Right-click a widget to move, resize or remove it; Work / Home / Gaming keep different sets.",
    ),
    (
        "sparkle",
        "Momo",
        "A little 3D cat in a white hoodie who walks on your windows, naps, dances to your music and reacts to what happens. Ask him to move files, set timers or remind you: he understands with a small brain of his own, all on this PC.",
        "Switch him on below. Click him to talk, right-click him for his menu, or press Ctrl+Alt+A to call him.",
    ),
];

pub struct Welcome {
    step: usize,
}

impl Welcome {
    pub fn new() -> Self {
        Self { step: 0 }
    }

    pub fn paint(&mut self, ui: &mut Ui, ctx: &mut Ctx) {
        let a = ctx.area;
        let y = header(ui, a, "Welcome", &format!("Step {} of {}", self.step + 1, STEPS.len()));
        let (icon, title, what, how) = STEPS[self.step];
        let card = rect(a.left, y, a.right - a.left, 300.0);
        ui.card(card, 22.0, false);
        let ic = rect(card.left + 32.0, card.top + 34.0, 72.0, 72.0);
        ui.fill(ic, 22.0, (96, 165, 255, 0.18));
        ui.icon(icon, ic.left + 18.0, ic.top + 18.0, 36.0, th::ACCENT);
        let tx = ic.right + 28.0;
        let tw = card.right - tx - 32.0;
        ui.text(title, rect(tx, card.top + 32.0, tw, 34.0), 24.0, 700, th::TEXT);
        let h = ui.para_lines(what, tx, card.top + 76.0, tw, 14.0, 500, th::SOFT, 4);
        ui.para_lines(how, tx, card.top + 76.0 + h + 14.0, tw, 13.0, 500, th::MUTED, 4);

        // the last step: the switches people want first
        if self.step == STEPS.len() - 1 {
            let db = ctx.app.try_state::<crate::db::DbState>();
            let momo = db.as_ref().and_then(|d| crate::db::get_setting(&d.lock(), "shimeji_enabled").ok()).as_deref() == Some("1");
            let startup = crate::autostart::is_on();
            let row = card.bottom - 64.0;
            ui.text("Momo on the desktop", rect(tx, row, 200.0, 24.0), 13.5, 600, th::TEXT);
            if ui.toggle(rect(tx + 200.0, row, 46.0, 24.0), momo, "welcome-momo") {
                let app = ctx.app.clone();
                std::thread::spawn(move || {
                    let _ = crate::pet::shijima_set_enabled(app, !momo);
                });
            }
            ui.text("Start with Windows", rect(tx + 290.0, row, 200.0, 24.0), 13.5, 600, th::TEXT);
            if ui.toggle(rect(tx + 490.0, row, 46.0, 24.0), startup, "welcome-startup") {
                crate::autostart::set(!startup);
            }
        }

        // dots and buttons
        let by = card.bottom + 22.0;
        for i in 0..STEPS.len() {
            let on = i == self.step;
            let x = a.left + i as f32 * 16.0 + if i > self.step { 14.0 } else { 0.0 };
            ui.fill(rect(x, by + 13.0, if on { 22.0 } else { 8.0 }, 8.0), 4.0, if on { th::ACCENT } else { (255, 255, 255, 0.25) });
        }
        let last = self.step == STEPS.len() - 1;
        if ui.button(rect(a.right - 130.0, by, 130.0, 34.0), if last { "Done" } else { "Next" }, Btn::Primary) {
            if last {
                ctx.goto = Some(super::Page::Settings);
                self.step = 0;
            } else {
                self.step += 1;
            }
        }
        if self.step > 0 && ui.button(rect(a.right - 270.0, by, 130.0, 34.0), "Back", Btn::Ghost) {
            self.step -= 1;
        }
    }
}
