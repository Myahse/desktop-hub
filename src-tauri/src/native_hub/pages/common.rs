//! Pieces the pages share: headers, section titles, empty states, chips, opening
//! links, and the TV stage that plays articles.

use super::super::ui::{th, Btn, Ui, C};
use crate::models::Article;
use crate::native_bar::gfx::{rect, rgba};
use std::time::Instant;
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::ID2D1Brush;

/// A page title with its line underneath; returns where content starts.
pub fn header(ui: &mut Ui, a: D2D_RECT_F, title: &str, sub: &str) -> f32 {
    ui.text(title, rect(a.left, a.top, a.right - a.left - 260.0, 32.0), 24.0, 700, th::TEXT);
    ui.text(sub, rect(a.left, a.top + 32.0, a.right - a.left - 260.0, 20.0), 12.5, 500, th::MUTED);
    a.top + 70.0
}

/// Buttons on the right of a page header, right to left; returns the index clicked.
pub fn header_buttons(ui: &mut Ui, a: D2D_RECT_F, buttons: &[(&str, Btn)]) -> Option<usize> {
    let mut x = a.right;
    let mut hit = None;
    for (i, (label, kind)) in buttons.iter().enumerate() {
        let w = ui.width(label, 13.0, 600) + 32.0;
        x -= w;
        if ui.button(rect(x, a.top + 4.0, w, 34.0), label, *kind) {
            hit = Some(i);
        }
        x -= 8.0;
    }
    hit
}

/// A section title with an optional link on the right; true when the link is clicked.
pub fn section(ui: &mut Ui, x: f32, y: f32, w: f32, title: &str, link: Option<&str>) -> bool {
    ui.text(title, rect(x, y, w - 90.0, 22.0), 14.5, 700, th::TEXT);
    let Some(link) = link else { return false };
    let lw = ui.width(link, 12.0, 600) + 4.0;
    let r = rect(x + w - lw, y + 1.0, lw, 20.0);
    let (hover, _, clicked) = ui.hit(r);
    ui.text(link, r, 12.0, 600, if hover { if crate::native_hub::ui::glass() { th::TEXT } else { (150, 200, 255, 1.0) } } else { th::ACCENT });
    clicked
}

pub fn chip(ui: &mut Ui, x: f32, y: f32, label: &str, c: C) -> f32 {
    let w = ui.width(label, 10.5, 700) + 16.0;
    let r = rect(x, y, w, 20.0);
    ui.fill(r, 10.0, (c.0, c.1, c.2, 0.18));
    ui.text_center(label, r, 10.5, 700, c);
    w
}

/// A soft message where a list would be.
pub fn empty(ui: &mut Ui, r: D2D_RECT_F, title: &str, hint: &str) {
    ui.card(r, 16.0, false);
    let cy = r.top + (r.bottom - r.top) / 2.0;
    ui.text_center(title, rect(r.left, cy - 24.0, r.right - r.left, 22.0), 15.0, 700, th::TEXT);
    ui.text_center(hint, rect(r.left + 20.0, cy + 2.0, r.right - r.left - 40.0, 20.0), 12.5, 500, th::MUTED);
}

pub fn open_url(app: &AppHandle, url: &str) {
    let (app, url) = (app.clone(), url.to_string());
    std::thread::spawn(move || {
        let _ = app.opener().open_url(url, None::<&str>);
    });
}

/// A colour from a word, for placeholders without a picture.
pub fn tone(seed: &str) -> (u8, u8, u8) {
    let mut h: u32 = 0;
    for b in seed.bytes() {
        h = h.wrapping_mul(31).wrapping_add(b as u32);
    }
    const TONES: [(u8, u8, u8); 6] = [(40, 74, 62), (82, 52, 30), (34, 62, 88), (88, 72, 32), (30, 78, 76), (86, 40, 32)];
    TONES[(h % 6) as usize]
}

// —— The TV stage: one story large, the next ones in a strip ——

pub struct Stage {
    pub index: usize,
    since: Instant,
    key: u64,
}

impl Stage {
    pub fn new() -> Self {
        Self { index: 0, since: Instant::now(), key: 0 }
    }

    /// Draws the stage in `r`; returns the article to open when the big story is clicked.
    pub fn paint(&mut self, ui: &mut Ui, r: D2D_RECT_F, articles: &[Article], autoplay_ms: u64) -> Option<Article> {
        // A new list starts from the top.
        let key = articles.iter().take(3).map(|a| a.id as u64).fold(articles.len() as u64, |k, id| k.wrapping_mul(131).wrapping_add(id));
        if key != self.key {
            self.key = key;
            self.index = 0;
            self.since = Instant::now();
        }
        if articles.is_empty() {
            empty(ui, r, "No stories on air", "New articles will play here.");
            return None;
        }
        if articles.len() > 1 && autoplay_ms > 0 && self.since.elapsed().as_millis() as u64 >= autoplay_ms {
            self.index = (self.index + 1) % articles.len();
            self.since = Instant::now();
        }
        self.index = self.index.min(articles.len() - 1);
        let cur = &articles[self.index];
        let w = r.right - r.left;
        let strip_h = 112.0;
        let hero = rect(r.left, r.top, w, (r.bottom - r.top - strip_h - 12.0).max(160.0));
        let mut open = None;

        // The big story: its picture (or a tone), a dark scrim, and the words on it.
        let (hover, _, clicked) = ui.hit(hero);
        let (tr, tg, tb) = tone(cur.source.as_deref().unwrap_or(&cur.title));
        ui.fill(hero, 18.0, (tr, tg, tb, 1.0));
        if let Some(img) = cur.image_url.as_deref().filter(|u| !u.is_empty()) {
            ui.image(img, hero, 18.0);
        }
        if let Some(b) = ui.gfx.gradient((0.0, hero.top + (hero.bottom - hero.top) * 0.25), (0.0, hero.bottom), &[(0.0, rgba(0, 0, 0, 0.0)), (1.0, rgba(0, 0, 0, 0.86))]) {
            let brush: ID2D1Brush = b.into();
            ui.gfx.push_rounded_clip(ui.dc, crate::native_bar::gfx::rounded(hero, 18.0));
            unsafe { ui.dc.FillRectangle(&hero, &brush) };
            crate::native_bar::gfx::Gfx::pop_clip(ui.dc);
        }
        if hover {
            ui.stroke(hero, 18.0, (255, 255, 255, 0.22), 1.5);
        }
        let ink = crate::native_hub::ui::on_picture();
        let mx = hero.left + 24.0;
        let mw = (w - 48.0).min(720.0);
        let summary = cur.summary.as_deref().unwrap_or("").trim().to_string();
        let title_h = ui.gfx.wrapped_height(&cur.title, 20.0, 700, mw).min(20.0 * 1.34 * 2.0 + 1.0);
        let sum_h = if summary.is_empty() { 0.0 } else { ui.gfx.wrapped_height(&summary, 13.0, 500, mw).min(13.0 * 1.34 * 2.0 + 1.0) };
        let mut y = hero.bottom - 30.0 - 18.0 - sum_h - 8.0 - title_h - 30.0;
        chip(ui, mx, y, &cur.source.clone().unwrap_or_else(|| "LIVE".into()).to_uppercase(), (120, 220, 140, 1.0));
        y += 30.0;
        ui.para_lines(&cur.title, mx, y, mw, 20.0, 700, th::TEXT, 2);
        y += title_h + 8.0;
        if !summary.is_empty() {
            ui.para_lines(&summary, mx, y, mw, 13.0, 500, th::SOFT, 2);
            y += sum_h;
        }
        ui.text("WATCH STORY", rect(mx, y + 6.0, 200.0, 18.0), 10.5, 700, (255, 200, 90, 1.0));
        // How long until the next story.
        if articles.len() > 1 && autoplay_ms > 0 {
            let p = (self.since.elapsed().as_millis() as f32 / autoplay_ms as f32).min(1.0);
            let bar = rect(hero.left + 18.0, hero.bottom - 8.0, w - 36.0, 3.0);
            ui.fill(bar, 1.5, (255, 255, 255, 0.14));
            ui.fill(rect(bar.left, bar.top, (bar.right - bar.left) * p, 3.0), 1.5, (255, 200, 90, 1.0));
            ui.wake_in(250);
        }
        crate::native_hub::ui::off_picture(ink);
        if clicked {
            open = Some(cur.clone());
        }

        // The strip of next stories.
        let tw = 150.0;
        let gap = 10.0;
        let n = (((w + gap) / (tw + gap)).floor() as usize).max(1).min(articles.len()).min(16);
        let start = if self.index >= n { self.index + 1 - n } else { 0 };
        let sy = hero.bottom + 12.0;
        for (slot, i) in (start..start + n).enumerate() {
            let a = &articles[i];
            let tr_ = rect(r.left + slot as f32 * (tw + gap), sy, tw, strip_h);
            let (hover, _, clicked) = ui.hit(tr_);
            let media = rect(tr_.left, tr_.top, tw, 76.0);
            let (cr, cg, cb) = tone(a.source.as_deref().unwrap_or(&a.title));
            ui.fill(media, 10.0, (cr, cg, cb, 1.0));
            match a.image_url.as_deref().filter(|u| !u.is_empty()) {
                Some(img) => {
                    ui.image(img, media, 10.0);
                }
                None => {
                    let letter = a.source.as_deref().unwrap_or(&a.title).chars().next().unwrap_or('•').to_uppercase().to_string();
                    ui.text_center(&letter, media, 22.0, 700, (255, 255, 255, 1.0));
                }
            }
            if i == self.index {
                ui.stroke(media, 10.0, (255, 200, 90, 1.0), 2.0);
            } else if hover {
                ui.stroke(media, 10.0, (255, 255, 255, 0.35), 1.5);
            } else if a.seen {
                ui.sheet(media, 10.0, (0, 0, 0, 0.35));
            }
            ui.para_lines(&a.title, tr_.left + 2.0, media.bottom + 6.0, tw - 4.0, 11.0, 500, if i == self.index { th::TEXT } else { th::SOFT }, 2);
            if clicked {
                self.index = i;
                self.since = Instant::now();
            }
        }
        open
    }
}

/// A slider filling `r` (its line in the middle). Returns the new value (0–1) while it is
/// held; `knob` shows the handle always, else only under the pointer.
pub fn slider(ui: &mut Ui, r: D2D_RECT_F, value: f32, knob: bool) -> Option<f32> {
    let grab = rect(r.left - 8.0, r.top, r.right - r.left + 16.0, r.bottom - r.top);
    let (hover, pressed, clicked) = ui.hit(grab);
    let w = (r.right - r.left).max(1.0);
    let to = (pressed || clicked).then(|| ((ui.input.mouse.0 - r.left) / w).clamp(0.0, 1.0));
    let v = to.unwrap_or(value).clamp(0.0, 1.0);
    let cy = (r.top + r.bottom) / 2.0;
    ui.fill(rect(r.left, cy - 2.0, w, 4.0), 2.0, (255, 255, 255, 0.14));
    ui.fill(rect(r.left, cy - 2.0, w * v, 4.0), 2.0, th::ACCENT);
    if knob || hover {
        ui.fill(rect(r.left + w * v - 7.0, cy - 7.0, 14.0, 14.0), 7.0, (255, 255, 255, 1.0));
    }
    to
}

/// "Seen today" style badge, right-aligned on a header.
pub fn header_chip(ui: &mut Ui, a: D2D_RECT_F, x_right: f32, label: &str) {
    let w = ui.width(label, 11.0, 700) + 22.0;
    let r = rect(x_right - w, a.top + 10.0, w, 24.0);
    ui.fill(r, 12.0, (255, 255, 255, 0.08));
    ui.text_center(label, r, 11.0, 700, th::SOFT);
}

/// A row of choices, one selected; returns the one clicked (and the row's width).
pub fn segmented(ui: &mut Ui, x: f32, y: f32, options: &[&str], selected: usize) -> (Option<usize>, f32) {
    let widths: Vec<f32> = options.iter().map(|o| ui.width(o, 12.0, 600) + 26.0).collect();
    let total = widths.iter().sum::<f32>() + 4.0;
    let seg = rect(x, y, total, 34.0);
    ui.fill(seg, 17.0, (0, 0, 0, 0.3));
    ui.stroke(seg, 17.0, th::EDGE, 1.0);
    let mut cx = x + 2.0;
    let mut hit = None;
    for (i, (o, w)) in options.iter().zip(&widths).enumerate() {
        let r = rect(cx, y + 2.0, *w, 30.0);
        let (hover, _, clicked) = ui.hit(r);
        if i == selected {
            ui.selected(r, 15.0, 0.16);
        } else if hover {
            ui.fill(r, 15.0, (255, 255, 255, 0.07));
        }
        ui.text_center(o, r, 12.0, 600, if i == selected { th::TEXT } else { th::SOFT });
        if clicked {
            hit = Some(i);
        }
        cx += w;
    }
    (hit, total)
}
