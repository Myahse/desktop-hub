//! Music: Spotify remote control, or local files played natively (Windows' own media
//! player, so the track also shows on the island and the bar like any other player).

use super::common::{chip, empty, header, header_buttons, segmented};
use super::{Ctx, Slot};
use crate::connections::SpotifyPlayback;
use crate::models::MusicTrack;
use crate::native_hub::ui::{th, Btn, Ui};
use crate::native_bar::gfx::rect;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;
use tauri::Manager;
use windows::core::HSTRING;
use windows::Foundation::{TypedEventHandler, Uri};
use windows::Media::Core::MediaSource;
use windows::Media::Playback::MediaPlayer;

/// The local player reached the end of a track.
static ENDED: AtomicBool = AtomicBool::new(false);

pub struct Music {
    spotify_mode: bool,
    // Spotify.
    playback: Option<Result<Option<SpotifyPlayback>, String>>,
    sp_slot: Slot<Result<Option<SpotifyPlayback>, String>>,
    sp_at: Option<Instant>,
    sp_busy: bool,
    // Local files.
    tracks: Vec<MusicTrack>,
    folder: String,
    local_slot: Slot<(String, String, Vec<MusicTrack>)>,
    local_loaded: bool,
    current: Option<String>,
    playing: bool,
    volume: f32,
    player: Option<MediaPlayer>,
}

fn file_uri(path: &str) -> String {
    let p = path.replace('\\', "/");
    let enc: String = p
        .chars()
        .map(|c| match c {
            ' ' => "%20".to_string(),
            '#' => "%23".to_string(),
            '%' => "%25".to_string(),
            c => c.to_string(),
        })
        .collect();
    format!("file:///{}", enc.trim_start_matches('/'))
}

impl Music {
    pub fn new() -> Self {
        Self {
            spotify_mode: true,
            playback: None,
            sp_slot: Slot::new(),
            sp_at: None,
            sp_busy: false,
            tracks: Vec::new(),
            folder: String::new(),
            local_slot: Slot::new(),
            local_loaded: false,
            current: None,
            playing: false,
            volume: 0.8,
            player: None,
        }
    }

    fn load_spotify(&mut self, app: &tauri::AppHandle, action: Option<&'static str>) {
        self.sp_busy = true;
        self.sp_at = Some(Instant::now());
        let app = app.clone();
        self.sp_slot.load(move || {
            if let Some(a) = action {
                crate::connections::spotify_playback_control(app.state(), a.into())?;
                std::thread::sleep(std::time::Duration::from_millis(350));
            }
            crate::connections::get_spotify_playback(app.state())
        });
    }

    fn load_local(&mut self, app: &tauri::AppHandle) {
        self.local_loaded = true;
        let app = app.clone();
        self.local_slot.load(move || {
            let s = crate::commands::get_settings(app.state()).ok();
            let tracks = crate::commands::list_music_tracks(app.state()).unwrap_or_default();
            (s.as_ref().map(|s| s.music_folder.clone()).unwrap_or_default(), s.map(|s| s.last_music_track).unwrap_or_default(), tracks)
        });
    }

    fn player(&mut self) -> Option<&MediaPlayer> {
        if self.player.is_none() {
            let p = MediaPlayer::new().ok()?;
            let _ = p.MediaEnded(&TypedEventHandler::new(|_, _| {
                ENDED.store(true, Ordering::SeqCst);
                crate::native_hub::imp_wake();
                Ok(())
            }));
            let _ = p.SetVolume(self.volume as f64);
            self.player = Some(p);
        }
        self.player.as_ref()
    }

    fn play(&mut self, app: &tauri::AppHandle, path: String) {
        let uri = file_uri(&path);
        if let Some(p) = self.player() {
            if let Ok(u) = Uri::CreateUri(&HSTRING::from(uri)) {
                if let Ok(src) = MediaSource::CreateFromUri(&u) {
                    let _ = p.SetSource(&src);
                    let _ = p.Play();
                }
            }
        }
        self.playing = true;
        self.current = Some(path.clone());
        let app = app.clone();
        std::thread::spawn(move || {
            let _ = crate::commands::set_last_music_track(app.state(), path);
        });
    }

    fn step(&mut self, app: &tauri::AppHandle, delta: i64) {
        if self.tracks.is_empty() {
            return;
        }
        let n = self.tracks.len() as i64;
        let i = self.current.as_ref().and_then(|c| self.tracks.iter().position(|t| &t.path == c)).map(|i| i as i64).unwrap_or(-1);
        let next = ((i + delta) % n + n) % n;
        let path = self.tracks[next as usize].path.clone();
        self.play(app, path);
    }

    pub fn paint(&mut self, ui: &mut Ui, ctx: &mut Ctx) {
        if let Some(p) = self.sp_slot.take() {
            self.playback = Some(p);
            self.sp_busy = false;
        }
        if let Some((folder, last, tracks)) = self.local_slot.take() {
            self.folder = folder;
            if self.current.is_none() && !last.is_empty() {
                self.current = Some(last);
            }
            self.tracks = tracks;
        }
        if ENDED.swap(false, Ordering::SeqCst) {
            self.step(ctx.app, 1);
        }
        if !self.local_loaded {
            self.load_local(ctx.app);
        }
        let a = ctx.area;
        let y = header(ui, a, "Music", "Spotify remote control or local files");
        // Spotify | Local, then the action for the mode.
        let action = if self.spotify_mode { "Refresh" } else { "Folder" };
        let aw = ui.width(action, 13.0, 600) + 32.0;
        let sw = ui.width("Spotify", 12.0, 600) + ui.width("Local", 12.0, 600) + 56.0;
        let (pick, _) = segmented(ui, a.right - aw - 12.0 - sw, a.top + 4.0, &["Spotify", "Local"], if self.spotify_mode { 0 } else { 1 });
        if let Some(i) = pick {
            self.spotify_mode = i == 0;
        }
        if header_buttons(ui, a, &[(action, Btn::Primary)]).is_some() {
            if self.spotify_mode {
                self.load_spotify(ctx.app, None);
            } else {
                let app = ctx.app.clone();
                let slot = self.local_slot.clone();
                std::thread::spawn(move || {
                    use tauri_plugin_dialog::DialogExt;
                    if let Some(folder) = app.dialog().file().blocking_pick_folder() {
                        let _ = crate::commands::set_music_folder(app.state(), folder.to_string());
                        let tracks = crate::commands::list_music_tracks(app.state()).unwrap_or_default();
                        slot.load(move || (folder.to_string(), String::new(), tracks));
                    }
                });
            }
        }

        if self.spotify_mode {
            // Read what plays now, again every 5 s while this page shows.
            if self.sp_at.is_none_or(|t| t.elapsed().as_secs() >= 5) && !self.sp_busy {
                self.load_spotify(ctx.app, None);
            }
            ui.wake_in(1000);
            let body = rect(a.left, y, a.right - a.left, a.bottom - y);
            match self.playback.clone() {
                None => ui.text("Checking Spotify…", rect(a.left, y, 300.0, 20.0), 13.0, 500, th::MUTED),
                Some(Err(e)) => empty(
                    ui,
                    rect(body.left, body.top, body.right - body.left, 200.0),
                    "Spotify not connected",
                    &format!("{e} — open Connect, add the Spotify app key, then sign in."),
                ),
                Some(Ok(None)) => empty(ui, rect(body.left, body.top, body.right - body.left, 200.0), "Nothing playing", "Start a song in Spotify on any device, then refresh."),
                Some(Ok(Some(p))) => {
                    let card = rect(body.left, body.top, body.right - body.left, 300.0);
                    ui.card(card, 22.0, false);
                    let art = rect(card.left + 24.0, card.top + 24.0, 252.0, 252.0);
                    ui.fill(art, 16.0, (40, 40, 48, 1.0));
                    if let Some(url) = p.image_url.as_deref() {
                        ui.image(url, art, 16.0);
                    }
                    let tx = art.right + 30.0;
                    let tw = card.right - tx - 24.0;
                    chip(ui, tx, card.top + 30.0, if p.is_playing { "NOW PLAYING" } else { "PAUSED" }, if p.is_playing { th::GOOD } else { th::MUTED });
                    let h = ui.para_lines(&p.track_name, tx, card.top + 62.0, tw, 24.0, 700, th::TEXT, 2);
                    ui.text(&p.artists, rect(tx, card.top + 70.0 + h, tw, 22.0), 15.0, 600, th::SOFT);
                    ui.text(&p.album_name, rect(tx, card.top + 94.0 + h, tw, 20.0), 12.5, 500, th::MUTED);
                    // Progress.
                    if p.duration_ms > 0 {
                        let bar = rect(tx, card.bottom - 92.0, tw, 4.0);
                        ui.fill(bar, 2.0, (255, 255, 255, 0.14));
                        let k = (p.progress_ms as f32 / p.duration_ms as f32).clamp(0.0, 1.0);
                        ui.fill(rect(bar.left, bar.top, tw * k, 4.0), 2.0, th::ACCENT);
                    }
                    let by = card.bottom - 70.0;
                    let mut bx = tx;
                    for (label, act, kind) in [("Prev", "previous", Btn::Ghost), (if p.is_playing { "Pause" } else { "Play" }, if p.is_playing { "pause" } else { "play" }, Btn::Primary), ("Next", "next", Btn::Ghost)] {
                        if ui.button(rect(bx, by, 92.0, 40.0), label, kind) && !self.sp_busy {
                            self.load_spotify(ctx.app, Some(act));
                        }
                        bx += 100.0;
                    }
                }
            }
            return;
        }

        // —— Local files ——
        let player = rect(a.left, y, a.right - a.left, 124.0);
        ui.card(player, 20.0, false);
        let name = self
            .current
            .as_ref()
            .and_then(|c| self.tracks.iter().find(|t| &t.path == c))
            .map(|t| t.name.clone())
            .unwrap_or_else(|| "No track selected".into());
        ui.text(&name, rect(player.left + 22.0, player.top + 16.0, player.right - player.left - 44.0, 26.0), 18.0, 700, th::TEXT);
        let folder = if self.folder.is_empty() { "No folder selected".to_string() } else { self.folder.clone() };
        ui.text(&folder, rect(player.left + 22.0, player.top + 42.0, player.right - player.left - 44.0, 20.0), 12.0, 500, th::MUTED);
        let by = player.top + 72.0;
        if ui.button(rect(player.left + 22.0, by, 84.0, 36.0), "Prev", Btn::Ghost) {
            self.step(ctx.app, -1);
        }
        if ui.button(rect(player.left + 114.0, by, 92.0, 36.0), if self.playing { "Pause" } else { "Play" }, Btn::Primary) {
            if self.playing {
                if let Some(p) = &self.player {
                    let _ = p.Pause();
                }
                self.playing = false;
            } else if self.player.is_some() && self.current.is_some() {
                if let Some(p) = &self.player {
                    let _ = p.Play();
                }
                self.playing = true;
            } else if let Some(path) = self.current.clone().or_else(|| self.tracks.first().map(|t| t.path.clone())) {
                self.play(ctx.app, path);
            }
        }
        if ui.button(rect(player.left + 214.0, by, 84.0, 36.0), "Next", Btn::Ghost) {
            self.step(ctx.app, 1);
        }
        // Volume: a slider.
        let track = rect(player.left + 330.0 + 70.0, by + 16.0, (player.right - player.left - 330.0 - 70.0 - 44.0).max(80.0), 4.0);
        ui.text("Volume", rect(player.left + 330.0, by, 70.0, 36.0), 12.5, 600, th::SOFT);
        let grab = rect(track.left - 8.0, by, track.right - track.left + 16.0, 36.0);
        let (_, pressed, _) = ui.hit(grab);
        if pressed {
            let v = ((ui.input.mouse.0 - track.left) / (track.right - track.left)).clamp(0.0, 1.0);
            self.volume = v;
            if let Some(p) = &self.player {
                let _ = p.SetVolume(v as f64);
            }
        }
        ui.fill(track, 2.0, (255, 255, 255, 0.14));
        let kx = track.left + (track.right - track.left) * self.volume;
        ui.fill(rect(track.left, track.top, kx - track.left, 4.0), 2.0, th::ACCENT);
        ui.fill(rect(kx - 8.0, track.top - 6.0, 16.0, 16.0), 8.0, (255, 255, 255, 1.0));

        let list = rect(a.left, player.bottom + 16.0, a.right - a.left, a.bottom - player.bottom - 16.0);
        if self.tracks.is_empty() {
            empty(ui, rect(list.left, list.top, list.right - list.left, 160.0), "No tracks", "Pick a folder with mp3, wav, flac, ogg, or m4a files.");
            return;
        }
        ui.begin_scroll("music-list", list);
        let mut ly = list.top;
        for t in self.tracks.clone() {
            let r = rect(list.left, ly, list.right - list.left - 8.0, 44.0);
            let (hover, _, clicked) = ui.hit(r);
            let on = self.current.as_deref() == Some(t.path.as_str());
            ui.card(r, 12.0, hover || on);
            ui.icon("music", r.left + 14.0, r.top + 13.0, 18.0, if on { th::ACCENT } else { th::MUTED });
            ui.text(&t.name, rect(r.left + 44.0, r.top, r.right - r.left - 60.0, 44.0), 13.0, if on { 700 } else { 500 }, th::TEXT);
            if clicked {
                self.play(ctx.app, t.path.clone());
            }
            ly += 50.0;
        }
        ui.end_scroll("music-list", ly - list.top);
    }
}
