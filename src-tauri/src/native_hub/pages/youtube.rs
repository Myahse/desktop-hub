//! YouTube: the channels you add (public uploads, no Google Cloud). Pick a video;
//! Play opens it in its own small player window.

use super::common::{empty, header, header_buttons, open_url};
use super::{Ctx, Slot};
use crate::connections::YoutubeVideo;
use crate::native_hub::ui::{th, Btn, Ui};
use crate::native_bar::gfx::rect;
use crate::youtube::YoutubeChannel;
use tauri::Manager;

type Loaded = Result<(Vec<YoutubeVideo>, Vec<YoutubeChannel>, Option<String>), String>;

pub struct YouTube {
    videos: Vec<YoutubeVideo>,
    channels: Vec<YoutubeChannel>,
    slot: Slot<Loaded>,
    loaded: bool,
    busy: bool,
    active: Option<String>,
    url: String,
    error: Option<String>,
}

fn read(app: &tauri::AppHandle) -> Result<(Vec<YoutubeVideo>, Vec<YoutubeChannel>), String> {
    let videos = tauri::async_runtime::block_on(crate::connections::get_youtube_feed(app.state(), Some(16)))?;
    Ok((videos, crate::youtube::list_youtube_channels(app.state())?))
}

impl YouTube {
    pub fn new() -> Self {
        Self { videos: Vec::new(), channels: Vec::new(), slot: Slot::new(), loaded: false, busy: false, active: None, url: String::new(), error: None }
    }

    fn run(&mut self, app: &tauri::AppHandle, f: impl FnOnce(&tauri::AppHandle) -> Option<String> + Send + 'static) {
        self.busy = true;
        let app = app.clone();
        self.slot.load(move || {
            let note = f(&app);
            let (v, c) = read(&app)?;
            Ok((v, c, note))
        });
    }

    pub fn paint(&mut self, ui: &mut Ui, ctx: &mut Ctx) {
        if let Some(r) = self.slot.take() {
            self.busy = false;
            match r {
                Ok((v, c, note)) => {
                    if self.active.as_ref().is_none_or(|a| !v.iter().any(|x| &x.id == a)) {
                        self.active = v.first().map(|x| x.id.clone());
                    }
                    self.videos = v;
                    self.channels = c;
                    self.error = note;
                }
                Err(e) => self.error = Some(e),
            }
        }
        if !self.loaded {
            self.loaded = true;
            self.run(ctx.app, |_| None);
        }
        let a = ctx.area;
        let mut y = header(ui, a, "YouTube", "Add the channels you watch — public uploads only, no Google Cloud");
        if header_buttons(ui, a, &[(if self.busy { "…" } else { "Refresh" }, Btn::Primary)]).is_some() && !self.busy {
            self.run(ctx.app, |_| None);
        }

        // Add channels (one link or several), then the channels as removable chips.
        let (_, entered) = ui.field("yt-url", rect(a.left, y, a.right - a.left - 150.0, 38.0), &mut self.url, "youtube.com/@one  youtube.com/@two");
        if (ui.button(rect(a.right - 140.0, y, 140.0, 38.0), if self.busy { "Adding…" } else { "Add channels" }, Btn::Primary) || entered) && !self.busy && !self.url.trim().is_empty() {
            let parts: Vec<String> = self.url.split(|c: char| c.is_whitespace() || c == ',' || c == ';').filter(|s| !s.is_empty()).map(str::to_string).collect();
            self.url.clear();
            self.run(ctx.app, move |app| {
                let failed: Vec<String> = parts
                    .into_iter()
                    .filter_map(|p| tauri::async_runtime::block_on(crate::youtube::add_youtube_channel(app.state(), p.clone())).err().map(|e| format!("{p}: {e}")))
                    .collect();
                (!failed.is_empty()).then(|| failed.join(" · "))
            });
        }
        y += 50.0;
        if !self.channels.is_empty() {
            let mut cx = a.left;
            for c in self.channels.clone() {
                let w = ui.width(&c.label, 12.0, 600) + 44.0;
                if cx + w > a.right {
                    break;
                }
                let r = rect(cx, y, w, 30.0);
                ui.fill(r, 15.0, (255, 255, 255, 0.08));
                ui.text(&c.label, rect(r.left + 12.0, r.top, w - 38.0, 30.0), 12.0, 600, th::SOFT);
                if ui.icon_button(rect(r.right - 28.0, r.top + 3.0, 24.0, 24.0), "close", th::MUTED) {
                    let id = c.id;
                    self.run(ctx.app, move |app| crate::youtube::delete_youtube_channel(app.state(), id).err());
                }
                cx += w + 8.0;
            }
            y += 42.0;
        }
        if let Some(e) = self.error.clone() {
            ui.text(&e, rect(a.left, y, a.right - a.left, 18.0), 12.0, 600, th::BAD);
            y += 24.0;
        }
        if self.videos.is_empty() {
            if !self.busy {
                empty(ui, rect(a.left, y, a.right - a.left, 200.0), "No channels yet", "Copy a channel address from the browser (youtube.com/@name) and paste it above.");
            }
            return;
        }

        // The chosen video, large, and the rail of others.
        let rail_w = 300.0;
        let main_w = a.right - a.left - rail_w - 20.0;
        let cur = self.videos.iter().find(|v| Some(&v.id) == self.active.as_ref()).cloned().unwrap_or_else(|| self.videos[0].clone());
        let thumb_h = (main_w * 9.0 / 16.0).min(a.bottom - y - 110.0).max(160.0);
        let thumb = rect(a.left, y, main_w, thumb_h);
        let (hover, _, clicked) = ui.hit(thumb);
        ui.fill(thumb, 18.0, (20, 20, 26, 1.0));
        if let Some(t) = cur.thumbnail.as_deref() {
            ui.image(t, thumb, 18.0);
        }
        ui.sheet(thumb, 18.0, (0, 0, 0, if hover { 0.12 } else { 0.28 }));
        // A play button in the middle.
        let (cx, cy) = (thumb.left + main_w / 2.0, thumb.top + thumb_h / 2.0);
        let pr = rect(cx - 36.0, cy - 26.0, 72.0, 52.0);
        ui.fill(pr, 16.0, if hover { (255, 0, 0, 1.0) } else { (230, 30, 30, 0.92) });
        let pts = [(cx - 9.0, cy - 12.0), (cx + 14.0, cy), (cx - 9.0, cy + 12.0)];
        if let Some(b) = ui.gfx.solid(crate::native_bar::gfx::rgba(255, 255, 255, 1.0)) {
            let brush: windows::Win32::Graphics::Direct2D::ID2D1Brush = b.into();
            ui.gfx.fill_polygon(ui.dc, &pts, &brush);
        }
        let my = thumb.bottom + 14.0;
        let th_ = ui.para_lines(&cur.title, a.left, my, main_w - 300.0, 17.0, 700, th::TEXT, 2);
        ui.text(&cur.channel, rect(a.left, my + th_ + 4.0, main_w - 300.0, 20.0), 12.5, 500, th::MUTED);
        let play = ui.button(rect(a.left + main_w - 280.0, my, 120.0, 38.0), "Play", Btn::Primary);
        if ui.button(rect(a.left + main_w - 152.0, my, 152.0, 38.0), "Open in YouTube", Btn::Ghost) {
            open_url(ctx.app, &cur.url);
        }
        if clicked || play {
            crate::native_hub::play_youtube(ctx.app, &cur.id, &cur.title);
        }

        let rail = rect(a.left + main_w + 20.0, y, rail_w, a.bottom - y);
        ui.begin_scroll("yt-rail", rail);
        let mut ry = rail.top;
        for v in self.videos.clone() {
            let r = rect(rail.left, ry, rail_w - 8.0, 76.0);
            let (hover, _, clicked) = ui.hit(r);
            let on = Some(&v.id) == self.active.as_ref();
            if on || hover {
                ui.fill(r, 12.0, (255, 255, 255, if on { 0.1 } else { 0.05 }));
            }
            let t = rect(r.left + 6.0, r.top + 6.0, 112.0, 64.0);
            ui.fill(t, 8.0, (30, 30, 36, 1.0));
            if let Some(url) = v.thumbnail.as_deref() {
                ui.image(url, t, 8.0);
            }
            if on {
                ui.stroke(t, 8.0, (255, 60, 60, 1.0), 2.0);
            }
            ui.para_lines(&v.title, t.right + 10.0, r.top + 8.0, r.right - t.right - 16.0, 12.0, 600, th::TEXT, 2);
            ui.text(&v.channel, rect(t.right + 10.0, r.top + 48.0, r.right - t.right - 16.0, 18.0), 11.0, 500, th::MUTED);
            if clicked {
                self.active = Some(v.id.clone());
            }
            ry += 82.0;
        }
        ui.end_scroll("yt-rail", ry - rail.top);
    }
}
