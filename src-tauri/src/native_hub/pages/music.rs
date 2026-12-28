//! Music, as an app of its own: the cover's colours behind everything, a tall clock with the
//! song's words under it, what comes next at the left, covers you can leaf through, and the
//! player at the bottom. It plays nothing itself: it drives whatever plays on this PC (your
//! own files go through `local_music`, which any player's buttons control too).

use super::common::{open_url, section, slider};
use super::{Ctx, Slot};
use crate::audio_out::Output;
use crate::bar_native::AppVolume;
use crate::db::{get_setting, set_setting, DbState};
use crate::lyrics::Lyrics;
use crate::models::MusicTrack;
use crate::native_bar::gfx::{rect, rgba, rounded, Gfx};
use crate::native_hub::ui::{col, fade, inside, th, Ui, C};
use crate::song_search::{enc, Cover};
use crate::system_control::MediaSessionInfo;
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows_numerics::{Matrix3x2, Matrix4x4};

// ——— where music comes from ———

struct Source {
    name: &'static str,
    /// Its colour (on its button).
    tone: (u8, u8, u8),
    /// In the id of the app that plays it ("" when it plays in a browser).
    app: &'static str,
    /// Where a search opens ("" for none), followed by the words.
    find: &'static str,
}

const AUTO: usize = 0;
const SPOTIFY: usize = 1;
const FILES: usize = 7;
const SOURCES: [Source; 8] = [
    Source { name: "Automatic", tone: (120, 120, 132), app: "", find: "" },
    Source { name: "Spotify", tone: (30, 215, 96), app: "spotify", find: "spotify:search:" },
    Source { name: "YouTube Music", tone: (255, 40, 60), app: "", find: "https://music.youtube.com/search?q=" },
    Source { name: "SoundCloud", tone: (255, 98, 20), app: "", find: "https://soundcloud.com/search?q=" },
    Source { name: "Apple Music", tone: (250, 45, 85), app: "applemusic", find: "https://music.apple.com/search?term=" },
    Source { name: "Amazon Music", tone: (37, 209, 218), app: "amazonmusic", find: "https://music.amazon.com/search/" },
    Source { name: "Deezer", tone: (162, 56, 255), app: "deezer", find: "https://www.deezer.com/search/" },
    Source { name: "My files", tone: (96, 165, 255), app: "", find: "" },
];

/// The source a player belongs to.
fn source_of(app: &str) -> Option<usize> {
    let app = app.to_lowercase().replace([' ', '.'], "");
    SOURCES.iter().position(|s| !s.app.is_empty() && app.contains(s.app))
}

/// A player's name out of the id Windows gives it ("Spotify.exe", "Maker.App_x1!App").
pub fn player_name(id: &str) -> String {
    let name = match id.split_once('!') {
        Some((package, "App" | "app" | "")) => package.split('_').next().unwrap_or(package).rsplit('.').next().unwrap_or(package),
        Some((_, app)) => app.rsplit('.').next().unwrap_or(app),
        None => id.rsplit(['\\', '/']).next().unwrap_or(id),
    };
    crate::seethrough::pretty(name)
}

fn clock(ms: i64) -> String {
    let s = ms.max(0) / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s % 3600 / 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

// ——— what it knows ———

#[derive(Default)]
struct Now {
    media: Option<MediaSessionInfo>,
    /// It plays on another device: Spotify's own service controls it, not Windows.
    remote: bool,
    volume: f32,
    muted: bool,
}

struct Sound {
    apps: Vec<(String, AppVolume)>,
    outputs: Vec<Output>,
}

#[derive(Clone, Default)]
struct Item {
    title: String,
    artist: String,
    art: Option<String>,
    /// A file of yours.
    path: Option<String>,
    /// The app it was heard in.
    app: String,
}

#[derive(Default)]
struct List {
    title: &'static str,
    items: Vec<Item>,
    folder: String,
}

/// A source and the address that shows the song there.
type Offer = (usize, String);

/// How the page is laid out: it follows the window's size.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Shape {
    /// One line: cover, song, buttons.
    Strip,
    /// A small card: a big cover over the song and its buttons.
    Card,
    /// The words or the covers, and the player.
    Page,
    /// The same with the songs at the left.
    Wide,
}

pub fn shape(w: f32, h: f32) -> Shape {
    match (w, h) {
        (_, h) if h < 190.0 => Shape::Strip,
        (w, h) if w < 460.0 || h < 330.0 => Shape::Card,
        (w, h) if w < 780.0 || h < 420.0 => Shape::Page,
        _ => Shape::Wide,
    }
}

/// What fits on the player `w` wide: (the volume's slider, the moon and the sound button).
fn fits(w: f32) -> (bool, bool) {
    (w >= 620.0, w >= 470.0)
}

#[derive(Clone, Copy, PartialEq)]
enum View {
    Words,
    Covers,
}

#[derive(Clone, Copy, PartialEq)]
enum Panel {
    None,
    Sources,
    Sound,
}

pub struct Music {
    source: Option<usize>,
    now: Now,
    now_known: bool,
    now_slot: Slot<Now>,
    now_asked: Option<Instant>,
    now_at: Instant,
    sound: Option<Sound>,
    sound_slot: Slot<Sound>,
    sound_asked: Option<Instant>,
    /// A slider was just moved: what is read meanwhile is older than it.
    touched: Option<Instant>,
    lyrics_key: String,
    lyrics: Option<Option<Lyrics>>,
    lyrics_slot: Slot<(String, Option<Lyrics>)>,
    /// The cover found for the song when its player gives none.
    art: Option<String>,
    art_slot: Slot<(String, Option<String>)>,
    list: List,
    list_slot: Slot<List>,
    list_for: Option<(usize, String, Instant)>,
    list_off: f32,
    show_list: bool,
    view: View,
    panel: Panel,
    // covers
    query: String,
    typed: Option<Instant>,
    searching: bool,
    covers: Vec<Cover>,
    /// What the covers are of ("a:artist", "s:words").
    covers_for: String,
    covers_slot: Slot<(String, Vec<Cover>)>,
    /// The card in front (counted on round the ring), and where the row stands on its way there.
    pick: i64,
    at: f32,
    cards: HashMap<String, ID2D1Bitmap1>,
    back: Option<(String, ID2D1Bitmap1)>,
    note: Option<(String, Instant)>,
    note_slot: Slot<(String, Option<Offer>)>,
    /// Where the last song can be opened, only if its button is clicked.
    offer: Option<(Offer, Instant)>,
    pulse: Pulse,
    /// The words, in one of five styles.
    words: crate::lyric_styles::Stage,
    born: Instant,
    /// LUCENT_PROBE_MUSIC (testing): what to open with: covers, sources, sound, full, demo.
    probe: String,
}

#[derive(Clone, Copy, PartialEq)]
enum Glyph {
    Prev,
    Play,
    Pause,
    Next,
}

/// A plain white player sign centred on (cx, cy).
fn glyph(ui: &mut Ui, cx: f32, cy: f32, g: Glyph) -> bool {
    let (hover, pressed, clicked) = ui.hit(rect(cx - 18.0, cy - 18.0, 36.0, 36.0));
    if hover {
        ui.fill(rect(cx - 18.0, cy - 18.0, 36.0, 36.0), 18.0, (255, 255, 255, if pressed { 0.2 } else { 0.1 }));
    }
    let ink: C = (255, 255, 255, 0.96);
    let triangle = |x: f32, dir: f32, r: f32| {
        if let Some(b) = ui.gfx.solid(col(ink)) {
            ui.gfx.fill_polygon(ui.dc, &[(x - r * 0.8 * dir, cy - r), (x + r * 0.9 * dir, cy), (x - r * 0.8 * dir, cy + r)], &b.into());
        }
    };
    match g {
        Glyph::Play => triangle(cx + 1.0, 1.0, 8.5),
        Glyph::Next | Glyph::Prev => {
            let d = if g == Glyph::Next { 1.0 } else { -1.0 };
            triangle(cx - 5.0 * d, d, 6.0);
            triangle(cx + 5.0 * d, d, 6.0);
        }
        Glyph::Pause => {
            ui.fill(rect(cx - 6.5, cy - 8.0, 4.5, 16.0), 1.4, ink);
            ui.fill(rect(cx + 2.0, cy - 8.0, 4.5, 16.0), 1.4, ink);
        }
    }
    clicked
}

/// A dark glass panel.
fn glass(ui: &mut Ui, r: D2D_RECT_F, radius: f32) {
    ui.fill(r, radius, (26, 26, 30, 0.98));
    ui.stroke(rect(r.left + 0.5, r.top + 0.5, r.right - r.left - 1.0, r.bottom - r.top - 1.0), radius, (255, 255, 255, 0.14), 1.0);
}

/// Where a card `w`×`h` turned by `angle` stands: `cx, cy` its middle, `far` the eye's distance.
pub fn turned(cx: f32, cy: f32, angle: f32, far: f32) -> Matrix4x4 {
    let (s, c) = (angle.sin() / far, angle.cos());
    Matrix4x4 {
        M11: c + cx * s, M12: cy * s, M13: 0.0, M14: s,
        M21: 0.0, M22: 1.0, M23: 0.0, M24: 0.0,
        M31: 0.0, M32: 0.0, M33: 1.0, M34: 0.0,
        M41: cx, M42: cy, M43: 0.0, M44: 1.0,
    }
}

/// How far card `i` of `n` stands from the front when the row is at `at` (to the left: less than 0).
pub fn ring_place(i: usize, at: f32, n: usize, ring: bool) -> f32 {
    let d = i as f32 - at;
    if ring { (d + n as f32 / 2.0).rem_euclid(n as f32) - n as f32 / 2.0 } else { d }
}

/// How bright a card is whose outer edge stands `out` from the middle of a row `half` wide each way:
/// whole until `soft` before the end, gone at the end.
fn edge_light(out: f32, half: f32, soft: f32) -> f32 {
    ((half - out) / soft.max(1.0)).clamp(0.0, 1.0)
}

/// The time between two pictures: the window you use moves smoothly, others cost less.
fn smooth() -> u32 {
    if crate::native_hub::own_window::MUSIC.in_front() { 16 } else { 33 }
}

/// The music as a movement: it rises fast, falls softly, and remembers the last beats.
struct Pulse {
    at: Instant,
    /// Its own time: it flows faster when the music is loud.
    t: f32,
    /// Seconds, for the beats.
    now: f32,
    level: f32,
    avg: f32,
    /// How high the liquid stands (0..1).
    a: f32,
    flash: f32,
    /// (when, how strong)
    beats: Vec<(f32, f32)>,
}

impl Default for Pulse {
    fn default() -> Self {
        Self { at: Instant::now(), t: 0.0, now: 0.0, level: 0.0, avg: 0.0, a: 0.0, flash: 0.0, beats: Vec::new() }
    }
}

impl Pulse {
    fn hear(&mut self, bands: Option<[f32; 5]>, playing: bool) {
        let dt = self.at.elapsed().as_secs_f32().min(0.1);
        self.at = Instant::now();
        // drums and bass carry it; a calm swell when the sound can't be heard
        let raw = match bands {
            Some(b) => (0.34 * b[0] + 0.24 * b[1] + 0.2 * b[2] + 0.13 * b[3] + 0.09 * b[4]).min(1.0),
            None if playing => 0.3,
            None => 0.0,
        };
        self.step(raw, dt);
    }

    fn step(&mut self, raw: f32, dt: f32) {
        let near = |now: f32, to: f32, rate: f32| now + (to - now) * (1.0 - (-dt * rate).exp());
        self.level = near(self.level, raw, if raw > self.level { 32.0 } else { 9.0 });
        // it never lies flat while a song plays, and stands tall on the hits
        let to = if raw > 0.0 { 0.24 + 0.86 * self.level } else { 0.0 };
        self.a = near(self.a, to, if to > self.a { 18.0 } else { 3.2 });
        self.avg = near(self.avg, self.level, 3.0);
        self.now += dt;
        self.t += dt * (0.4 + 1.1 * self.level);
        self.flash *= (-dt * 5.0).exp();
        let since = self.beats.last().map_or(9.0, |b| self.now - b.0);
        if self.level > self.avg * 1.15 + 0.05 && since > 0.16 {
            let k = ((self.level - self.avg) * 2.6).clamp(0.25, 1.0);
            self.beats.push((self.now, k));
            self.flash = self.flash.max(k);
        }
        let now = self.now;
        self.beats.retain(|b| now - b.0 < 1.8);
    }

    /// The height (0..1) at `x` from the middle of an edge `half` long each way, `ago` seconds ago.
    fn lift(&self, x: f32, half: f32, ago: f32) -> f32 {
        let t = self.t - ago;
        // from the middle outward, round at the middle itself
        let d = (x * x + 3600.0).sqrt() - 60.0;
        let swell = 0.5 + 0.24 * (t * 5.0 - d / 46.0).sin() + 0.15 * (t * 2.9 + x / 83.0 + 1.3).sin() + 0.11 * (t * 1.6 - x / 131.0).sin();
        let mut y = 0.95 * self.a * swell.max(0.05);
        for (at, k) in &self.beats {
            let age = self.now - ago - at;
            if age > 0.0 {
                let u = (d - age * half * 0.95) / (28.0 + half * 0.09 + age * 40.0);
                y += k * 0.75 * (-age * 2.0).exp() * (-u * u).exp();
            }
        }
        // softly full: never cut flat at the top
        1.0 - (-1.35 * y).exp()
    }
}

impl Music {
    pub fn new() -> Self {
        let probe = std::env::var("LUCENT_PROBE_MUSIC").unwrap_or_default();
        Self {
            source: None,
            now: Now::default(),
            now_known: false,
            now_slot: Slot::new(),
            now_asked: None,
            now_at: Instant::now(),
            sound: None,
            sound_slot: Slot::new(),
            sound_asked: None,
            touched: None,
            lyrics_key: String::new(),
            lyrics: None,
            lyrics_slot: Slot::new(),
            art: None,
            art_slot: Slot::new(),
            list: List::default(),
            list_slot: Slot::new(),
            list_for: None,
            list_off: 0.0,
            show_list: true,
            view: if probe.contains("covers") { View::Covers } else { View::Words },
            panel: match probe.as_str() {
                p if p.contains("sources") => Panel::Sources,
                p if p.contains("sound") => Panel::Sound,
                _ => Panel::None,
            },
            query: probe.split_once("find:").map(|(_, w)| w.to_string()).unwrap_or_default(),
            typed: None,
            searching: false,
            covers: Vec::new(),
            covers_for: String::new(),
            covers_slot: Slot::new(),
            pick: 0,
            at: 0.0,
            cards: HashMap::new(),
            back: None,
            note: None,
            note_slot: Slot::new(),
            offer: None,
            pulse: Pulse::default(),
            words: Default::default(),
            born: Instant::now(),
            probe,
        }
    }

    /// A panel is open: a click anywhere closes it, so it mustn't move the window.
    pub fn wants_clicks(&self) -> bool {
        self.panel != Panel::None
    }

    // ——— reading ———

    fn read(&mut self, app: &AppHandle) {
        let source = *self.source.get_or_insert_with(|| {
            app.try_state::<DbState>().and_then(|db| get_setting(&db.lock(), "music_source").ok()).and_then(|s| SOURCES.iter().position(|x| x.name == s)).unwrap_or(AUTO)
        });
        let still = self.touched.is_none_or(|t| t.elapsed() > Duration::from_millis(1500));
        if let Some(mut n) = self.now_slot.take() {
            if !still {
                (n.volume, n.muted) = (self.now.volume, self.now.muted);
            }
            self.now = n;
            self.now_known = true;
            self.now_at = Instant::now();
        }
        if let Some(s) = self.sound_slot.take() {
            if still || self.sound.is_none() {
                self.sound = Some(s);
            }
        }
        if let Some((key, l)) = self.lyrics_slot.take() {
            if key == self.lyrics_key {
                self.lyrics = Some(l);
            }
        }
        if let Some((key, a)) = self.art_slot.take() {
            if key == self.lyrics_key {
                self.art = a;
            }
        }
        if let Some(mut l) = self.list_slot.take() {
            // covers already found stay while they are looked for again
            for i in l.items.iter_mut().filter(|i| i.art.is_none()) {
                i.art = self.list.items.iter().find(|o| o.title == i.title && o.artist == i.artist).and_then(|o| o.art.clone());
            }
            self.list = l;
        }
        if let Some((key, c)) = self.covers_slot.take() {
            if key == self.covers_for {
                self.covers = c;
                self.searching = false;
                self.pick = 0;
                self.at = 0.0;
                self.cards.clear();
            }
        }
        if let Some((n, offer)) = self.note_slot.take() {
            self.note = Some((n, Instant::now()));
            self.offer = offer.map(|o| (o, Instant::now()));
            self.now_asked = None;
        }
        if self.now_asked.is_none_or(|t| t.elapsed() > Duration::from_millis(1000)) {
            self.now_asked = Some(Instant::now());
            let app = app.clone();
            self.now_slot.load(move || read_now(&app, source, Duration::from_millis(900)));
        }
        if self.panel == Panel::Sound && self.sound_asked.is_none_or(|t| t.elapsed() > Duration::from_secs(4)) {
            self.sound_asked = Some(Instant::now());
            self.sound_slot.load(|| Sound { apps: crate::bar_native::mixer(), outputs: crate::audio_out::outputs() });
        }
        // a new song: its words, its cover, and what comes next
        let song = self.now.media.as_ref().map(|m| (m.title.clone(), m.artist.clone().unwrap_or_default(), m.duration_ms, m.artwork.as_deref().is_some_and(|a| !a.is_empty())));
        let key = song.as_ref().map(|(t, a, ..)| format!("{t}\u{1}{a}")).unwrap_or_default();
        if key != self.lyrics_key {
            self.lyrics_key = key.clone();
            (self.lyrics, self.art) = (None, None);
            if let Some((title, artist, len, has_art)) = song {
                if !has_art && !artist.is_empty() {
                    let (k, t, a) = (key.clone(), title.clone(), artist.clone());
                    self.art_slot.load(move || (k, crate::song_search::cover_of(&t, &a)));
                }
                let k = key.clone();
                self.lyrics_slot.load(move || (k, crate::lyrics::lookup(&title, &artist, len.map(|d| d.max(0) as u64))));
            }
        }
        if self.list_for.as_ref().is_none_or(|(s, k, at)| *s != source || *k != key || at.elapsed() > Duration::from_secs(120)) {
            self.list_for = Some((source, key, Instant::now()));
            let app = app.clone();
            let slot = self.list_slot.clone();
            self.list_slot.load(move || read_list(&app, source, &slot));
        }
    }

    fn position(&self, m: &MediaSessionInfo) -> i64 {
        let run = if m.playing { self.now_at.elapsed().as_millis() as i64 } else { 0 };
        (m.position_ms.unwrap_or(0) + run).clamp(0, m.duration_ms.unwrap_or(i64::MAX).max(0))
    }

    // ——— doing ———

    fn act(&mut self, app: &AppHandle, action: &'static str) {
        self.now_asked = Some(Instant::now());
        let (app, source, remote) = (app.clone(), self.source.unwrap_or(AUTO), self.now.remote);
        self.now_slot.load(move || {
            if remote {
                let _ = crate::connections::spotify_playback_control(app.state(), action.into());
            } else if SOURCES[source].app.is_empty() || crate::local_music::sampling() {
                let _ = crate::media_native::transport(action);
            } else {
                let _ = crate::media_native::transport_for(SOURCES[source].app, action);
            }
            std::thread::sleep(Duration::from_millis(350));
            crate::system_control::media_forget();
            read_now(&app, source, Duration::ZERO)
        });
    }

    fn jump(&mut self, ms: i64) {
        crate::media_native::seek(ms);
        if let Some(m) = self.now.media.as_mut() {
            m.position_ms = Some(ms);
        }
        self.now_at = Instant::now();
        // the player needs a moment to say where it is now
        self.now_asked = Some(Instant::now());
    }

    /// Plays a song or an album without leaving this window: a file here, Spotify in the
    /// background when it is connected, else a short sample. Other apps open only by the
    /// button this offers.
    fn start(&mut self, app: &AppHandle, title: &str, artist: &str, album: bool, path: Option<String>, heard_in: &str) {
        if let Some(p) = path {
            let app = app.clone();
            self.note_slot.load(move || match crate::local_music::play(&p) {
                Ok(()) => {
                    let _ = crate::commands::set_last_music_track(app.state(), p);
                    (String::new(), None)
                }
                Err(_) => ("Windows can't play this file".into(), None),
            });
            self.now_asked = None;
            return;
        }
        let playing = self.now.media.as_ref().and_then(|m| m.app.as_deref()).and_then(source_of);
        let to = match self.source.unwrap_or(AUTO) {
            // whole songs, without an account to link
            AUTO | FILES if crate::spotify_here::installed() => SPOTIFY,
            AUTO | FILES => source_of(heard_in).or(playing).unwrap_or(2),
            s => s,
        };
        let words = format!("{title} {artist}");
        let (title, artist) = (title.to_string(), artist.to_string());
        let other = self.now.media.as_ref().filter(|m| m.playing && !self.now.remote && !crate::local_music::sampling()).and_then(|m| m.app.clone());
        self.note = Some(("Starting…".into(), Instant::now()));
        self.offer = None;
        let app = app.clone();
        self.note_slot.load(move || {
            if to == SPOTIFY && crate::connections::spotify_play(&app.state::<DbState>(), &words, album).is_ok() {
                std::thread::sleep(Duration::from_millis(400));
                crate::system_control::media_forget();
                return (String::new(), None);
            }
            let offer = Some((to, format!("{}{}", SOURCES[to].find, enc(&words))));
            if to == SPOTIFY && crate::spotify_here::installed() {
                // the whole song, in the Spotify app, which stays out of sight
                return match crate::spotify_here::play_song(&title, &artist) {
                    Ok(()) => {
                        // one at a time
                        if let Some(o) = other.filter(|o| source_of(o) != Some(SPOTIFY)) {
                            let _ = crate::media_native::transport_for(&o, "pause");
                        }
                        crate::system_control::media_forget();
                        (String::new(), None)
                    }
                    Err(e) => (e, offer),
                };
            }
            let Some((url, title, artist)) = crate::song_search::sample(&title, &artist) else {
                return ("No sample of this one".into(), offer);
            };
            // one at a time: what plays now waits, and goes on afterwards
            if let Some(o) = &other {
                let _ = crate::media_native::transport_for(o, "pause");
            }
            let ok = crate::local_music::play_sample(&url, &title, &artist, other.clone());
            crate::system_control::media_forget();
            match ok {
                Ok(()) => ("30-second sample".into(), offer),
                Err(_) => {
                    if let Some(o) = &other {
                        let _ = crate::media_native::transport_for(o, "play");
                    }
                    ("The sample didn't start".into(), offer)
                }
            }
        });
    }

    fn set_source(&mut self, app: &AppHandle, i: usize) {
        self.source = Some(i);
        self.now_asked = None;
        self.list_off = 0.0;
        let app = app.clone();
        std::thread::spawn(move || {
            let _ = set_setting(&app.state::<DbState>().lock(), "music_source", SOURCES[i].name);
        });
    }

    fn load_covers(&mut self, key: String) {
        if key == self.covers_for {
            return;
        }
        self.covers_for = key.clone();
        self.searching = true;
        self.covers_slot.load(move || {
            let found = match key.split_once(':') {
                Some(("a", artist)) => crate::song_search::albums(artist),
                Some((_, words)) => crate::song_search::songs(words),
                None => Vec::new(),
            };
            (key, found)
        });
    }

    // ——— drawing ———

    pub fn paint(&mut self, ui: &mut Ui, ctx: &mut Ctx) {
        self.read(ctx.app);
        let a = ctx.area;
        let (w, h) = (a.right - a.left, a.bottom - a.top);
        let full = crate::native_hub::own_window::MUSIC.is_full();
        let media = self.now.media.clone();
        let demo = self.probe.contains("demo");
        let playing = demo || media.as_ref().is_some_and(|m| m.playing);
        // LUCENT_PROBE_MUSIC=play:title|artist (testing): as if that song was clicked
        if self.now_known && self.probe.contains("play:") {
            let what = self.probe.split("play:").nth(1).and_then(|p| p.split(',').next()).unwrap_or("").to_string();
            self.probe = String::new();
            if let Some((t, by)) = what.split_once('|') {
                self.start(ctx.app, t, by, false, None, "");
            }
        }
        if self.probe.contains("full") {
            self.probe = self.probe.replace("full", "");
            crate::native_hub::own_window::MUSIC.set_full(true);
        }
        let art = media.as_ref().and_then(|m| m.artwork.clone()).filter(|s| !s.is_empty()).or_else(|| self.art.clone());

        let shape = shape(w, h);
        if matches!(shape, Shape::Strip | Shape::Card) {
            (self.panel, ui.cover) = (Panel::None, None);
            ui.st.focus = None;
            self.backdrop(ui, a, art.as_deref());
            self.waves(ui, a, playing, if shape == Shape::Strip { 14.0 } else { 26.0 }, false);
            self.small(ui, ctx.app, a, shape, media.as_ref(), art.as_deref());
            ui.wake_in(if playing { smooth() } else { 500 });
            return;
        }

        // the open panel's place, so what is under it doesn't take its clicks
        let pw = (w - 48.0).min(820.0);
        let pill = rect(a.left + (w - pw) / 2.0, a.bottom - 58.0 - if full { 40.0 } else { 26.0 }, pw, 58.0);
        let panel = match self.panel {
            Panel::None => None,
            Panel::Sources => {
                let ph = (SOURCES.len() as f32 * 38.0 + 25.0).min(pill.top - a.top - 20.0);
                Some(rect(pill.left, pill.top - ph - 10.0, 230.0, ph))
            }
            Panel::Sound => {
                let ph = (pill.top - a.top - 24.0).min(440.0);
                let pw = (pill.right - pill.left).min(380.0);
                Some(rect(pill.right - pw, pill.top - ph - 10.0, pw, ph))
            }
        };
        ui.cover = panel;

        self.backdrop(ui, a, art.as_deref());
        self.waves(ui, a, playing, if full { 74.0 } else { (h * 0.09).clamp(30.0, 54.0) }, full);

        // the list at the left; the rest keeps to the middle of the screen when there is room
        let list_w = 236.0;
        let shown = shape == Shape::Wide && self.show_list && !self.list.items.is_empty();
        let left = if shown { a.left + 28.0 + list_w } else { a.left };
        let stage = if w > 1300.0 { rect(a.left + 28.0 + list_w, a.top, w - 2.0 * (28.0 + list_w), h) } else { rect(left, a.top, a.right - left, h) };
        let top = a.top + if full { h * 0.05 } else { 14.0 };
        let stage = rect(stage.left + 12.0, top, stage.right - stage.left - 24.0, pill.top - 52.0 - top);
        if shown {
            self.paint_list(ui, ctx.app, rect(a.left + 28.0, a.top + (h * 0.14).max(40.0), list_w, pill.top - a.top - (h * 0.14).max(40.0) - 40.0), media.as_ref(), art.as_deref());
        }
        match self.view {
            View::Words => match &media {
                Some(m) => {
                    let lyrics = self.lyrics.as_ref().and_then(|l| l.as_ref());
                    let pos = if demo {
                        self.words.song("Paper Houses", "The Demo Band", Some(&crate::lyric_styles::demo()));
                        self.born.elapsed().as_millis() as i64 % 36_000
                    } else {
                        self.words.song(&m.title, m.artist.as_deref().unwrap_or(""), lyrics);
                        self.position(m)
                    };
                    let name = art.as_deref().unwrap_or_default();
                    if !self.words.has_cover(name) {
                        let url = art.as_deref().map(|u| format!("640|{u}"));
                        let got = url.as_ref().and_then(|u| ui.images.get(u));
                        if got.is_some() || url.is_none() {
                            self.words.cover(ui.gfx, name, got);
                            // (the stage keeps it)
                            url.iter().for_each(|u| ui.images.forget(u));
                        } else {
                            self.words.wait_for(name);
                        }
                    }
                    if playing {
                        crate::native_bar::hear();
                    }
                    let clip = windows::Win32::Graphics::Direct2D::D2D1_ROUNDED_RECT { rect: stage, radiusX: 22.0, radiusY: 22.0 };
                    if ui.gfx.push_rounded_clip(ui.dc, clip) {
                        if self.words.paint(ui.gfx, ui.dc, stage, pos, playing, crate::lyric_styles::choice()) {
                            // 30 a second, like a film: all of the window is drawn with them
                            ui.wake_in(30);
                        }
                        Gfx::pop_clip(ui.dc);
                    }
                }
                None => {
                    let y = crate::lyric_screen::draw_clock(ui.gfx, ui.dc, stage, 1.0);
                    let r = rect(stage.left, y, stage.right - stage.left, stage.bottom - y);
                    let mid = (r.top + r.bottom) / 2.0;
                    let name = SOURCES[self.source.unwrap_or(AUTO)].name;
                    let (t, s) = if !self.now_known {
                        ("Looking for music…".to_string(), "")
                    } else if self.source.unwrap_or(AUTO) == AUTO {
                        ("Nothing playing".to_string(), "Play a song in any app, or look for one below")
                    } else {
                        (format!("Nothing playing in {name}"), "Look for a song below, or pick another source")
                    };
                    ui.text_center(&t, rect(r.left, mid - 26.0, r.right - r.left, 30.0), 22.0, 700, th::TEXT);
                    ui.text_center(s, rect(r.left, mid + 6.0, r.right - r.left, 22.0), 13.0, 500, th::SOFT);
                }
            },
            View::Covers => {
                let y = if h < 480.0 { stage.top } else { crate::lyric_screen::draw_clock(ui.gfx, ui.dc, stage, 0.9) };
                self.carousel(ui, ctx.app, rect(stage.left, y, stage.right - stage.left, stage.bottom - y), media.as_ref());
            }
        }

        self.tools(ui, ctx.app, pill, full, shape);
        self.player(ui, ctx.app, pill, media.as_ref(), art.as_deref());

        // the panel, over everything
        ui.cover = None;
        if let Some(r) = panel {
            glass(ui, r, 18.0);
            match self.panel {
                Panel::Sources => {
                    ui.begin_scroll("music-sources", rect(r.left, r.top + 4.0, r.right - r.left, r.bottom - r.top - 8.0));
                    self.sources(ui, ctx.app, r);
                    ui.end_scroll("music-sources", SOURCES.len() as f32 * 38.0 + 17.0);
                }
                _ => {
                    ui.begin_scroll("music-sound", rect(r.left + 14.0, r.top + 12.0, r.right - r.left - 20.0, r.bottom - r.top - 24.0));
                    let end = self.sound_column(ui, r.left + 16.0, r.top + 14.0, r.right - r.left - 36.0);
                    ui.end_scroll("music-sound", end - r.top);
                }
            }
            let away = ui.input.click.is_some_and(|(x, y)| !inside(&r, x, y) && !inside(&pill, x, y));
            if away || ui.input.keys.contains(&0x1B) {
                self.panel = Panel::None;
            }
        } else if full && ui.input.keys.contains(&0x1B) && ui.st.focus.is_none() {
            crate::native_hub::own_window::MUSIC.set_full(false);
        }
        // smooth while it plays (the words 30 a second, as on the desktop), idle otherwise
        ui.wake_in(match self.view {
            _ if !playing && !demo => 500,
            View::Words => 30,
            View::Covers => smooth(),
        });
    }

    /// Lets go of what can be drawn again (the window is put away).
    pub fn put_away(&mut self) {
        self.cards.clear();
        self.back = None;
        self.words.rest();
    }

    /// The cover, blurred and dark, behind everything.
    fn backdrop(&mut self, ui: &mut Ui, a: D2D_RECT_F, art: Option<&str>) {
        let clear = crate::native_hub::ui::glass();
        ui.ground_dark(a, (6, 6, 9, 1.0));
        if let Some(url) = art {
            if self.back.as_ref().is_none_or(|(k, _)| k != url) {
                if let Some(b) = ui.images.get(&format!("256|{url}")).and_then(|b| ui.gfx.blurred(&b, 256.0, 160.0, 9.0)) {
                    ui.images.forget(&format!("256|{url}"));
                    self.back = Some((url.to_string(), b));
                }
            }
        } else {
            self.back = None;
        }
        let (w, h) = (a.right - a.left, a.bottom - a.top);
        if let Some((_, b)) = &self.back {
            // it drifts slowly
            let t = self.born.elapsed().as_secs_f32() * 0.07;
            let k = (w / 256.0).max(h / 160.0);
            let (sw, sh) = (w / k * 0.86, h / k * 0.86);
            let (sx, sy) = ((256.0 - sw) * (0.5 + 0.5 * t.sin()), (160.0 - sh) * (0.5 + 0.5 * (t * 0.8).cos()));
            Gfx::draw_bitmap(ui.dc, b, a, if clear { 0.26 } else { 0.75 }, Some(rect(sx, sy, sw, sh)));
        }
        let k = if clear { 0.38 } else { 1.0 };
        if let Some(b) = ui.gfx.gradient((0.0, a.top), (0.0, a.bottom), &[(0.0, rgba(0, 0, 0, 0.42 * k)), (0.5, rgba(0, 0, 0, 0.5 * k)), (1.0, rgba(0, 0, 0, 0.78 * k))]) {
            unsafe { ui.dc.FillRectangle(&a, &b) };
        }
    }

    /// Light along the edges: a liquid that swells with the music, and a ripple running out
    /// from the middle on every beat.
    fn waves(&mut self, ui: &mut Ui, a: D2D_RECT_F, playing: bool, tall: f32, both: bool) {
        let mut heard = if playing { crate::spectrum::now() } else { None };
        if heard.is_none() && self.probe.contains("demo") {
            // a made-up drum, twice a second
            let k = (-(self.born.elapsed().as_secs_f32() * 2.0).fract() * 4.0).exp();
            heard = Some([0.25 + 0.7 * k, 0.3 + 0.4 * k, 0.4, 0.35, 0.3]);
        }
        self.pulse.hear(heard, playing);
        let p = &self.pulse;
        if p.a < 0.01 && p.beats.is_empty() {
            return;
        }
        ui.busy |= !playing && !self.probe.contains("demo");
        let (w, cx) = (a.right - a.left, (a.left + a.right) / 2.0);
        let n = (w / 5.0).ceil().max(8.0) as usize;
        let blue = |k: f32| rgba(30, 120, 255, k.min(1.0));
        let teal = |k: f32| rgba(60, 235, 220, k.min(1.0));
        for (edge, dir) in [(a.bottom, -1.0f32), (a.top, 1.0)].into_iter().take(if both { 2 } else { 1 }) {
            let crest = |ago: f32, k: f32| -> Vec<(f32, f32)> {
                (0..=n)
                    .map(|i| {
                        let x = a.left + w * i as f32 / n as f32;
                        (x, edge + dir * tall * k * p.lift(x - cx, w / 2.0, ago))
                    })
                    .collect()
            };
            let filled = |line: &[(f32, f32)]| {
                let mut f = line.to_vec();
                f.extend([(a.right, edge - dir * 2.0), (a.left, edge - dir * 2.0)]);
                f
            };
            // behind: slower and higher, just a mist
            let far = crest(0.35, 1.3);
            if let Some(b) = ui.gfx.gradient((0.0, edge), (0.0, edge + dir * tall * 1.3), &[(0.0, blue(0.42)), (1.0, blue(0.03))]) {
                ui.gfx.fill_polygon(ui.dc, &filled(&far), &b.into());
            }
            let line = crest(0.0, 1.0);
            if let Some(b) = ui.gfx.gradient((0.0, edge), (0.0, edge + dir * tall), &[(0.0, teal(0.8)), (0.35, blue(0.6)), (1.0, blue(0.16))]) {
                ui.gfx.fill_polygon(ui.dc, &filled(&line), &b.into());
            }
            // a halo that opens on the beat, then the bright edge
            let k = p.a.max(0.4 * p.flash).sqrt();
            for (color, width) in [(blue((0.12 + 0.2 * p.flash) * k), 12.0 + 8.0 * p.flash), (teal((0.2 + 0.25 * p.flash) * k), 5.0 + 3.0 * p.flash), (rgba(200, 255, 250, (0.75 + 0.25 * p.flash) * k), 1.5)] {
                ui.gfx.stroke_path(ui.dc, &line, color, width, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN);
            }
        }
    }

    /// What plays and what comes next, leaning into the screen.
    fn paint_list(&mut self, ui: &mut Ui, app: &AppHandle, r: D2D_RECT_F, media: Option<&MediaSessionInfo>, art: Option<&str>) {
        const ROW: f32 = 44.0;
        let w = r.right - r.left;
        let eye = r.top + (r.bottom - r.top) * 0.45;
        // rows above the eye lean down, those below lean up: one plane seen from the side
        let lean = |y: f32| Matrix3x2::translation(-r.left, -y) * Matrix3x2 { M11: 0.97, M12: (eye - y) * 0.00042, M21: 0.0, M22: 1.0, M31: r.left, M32: y };
        let place = |y: f32, h: f32| rect(r.left, y + (eye - y) * 0.00042 * w * 0.5, w, h);

        let mut y = r.top;
        let title = self.list.title;
        let sub = match (self.list.folder.as_str(), media) {
            ("", _) if title == "Heard lately" => "The songs you played last".to_string(),
            ("", Some(m)) => format!("After {}", m.title),
            ("", None) => String::new(),
            (f, _) => f.rsplit(['\\', '/']).next().unwrap_or(f).to_string(),
        };
        ui.moved(&lean(y), |ui| {
            ui.text(title, rect(r.left + 10.0, y, w - 20.0, 20.0), 14.0, 800, th::TEXT);
            ui.text(&sub, rect(r.left + 10.0, y + 18.0, w - 20.0, 16.0), 11.0, 500, th::SOFT);
        });
        y += 42.0;
        let mut go: Option<Item> = None;
        if let Some(m) = media {
            let m2 = lean(y);
            let on = rect(r.left, y, w, ROW + 4.0);
            let t = self.born.elapsed().as_secs_f32();
            let bars = crate::spectrum::spread(4);
            ui.moved(&m2, |ui| {
                ui.fill(on, 10.0, (255, 255, 255, 0.2));
                ui.stroke(on, 10.0, (255, 255, 255, 0.45), 1.0);
                match art {
                    Some(u) => drop(ui.image(u, rect(on.left + 8.0, y + 8.0, 32.0, 32.0), 6.0)),
                    None => ui.icon("music", on.left + 14.0, y + 14.0, 20.0, th::SOFT),
                }
                ui.text(&m.title, rect(on.left + 48.0, y + 5.0, w - 84.0, 20.0), 13.0, 700, th::TEXT);
                ui.text(m.artist.as_deref().unwrap_or(""), rect(on.left + 48.0, y + 24.0, w - 84.0, 17.0), 11.0, 500, th::SOFT);
                for i in 0..4 {
                    let k = if m.playing { bars.as_ref().map_or(0.35 + 0.25 * (t * 5.0 + i as f32 * 1.7).sin(), |b| b[i]) } else { 0.1 };
                    let bh = 3.0 + 13.0 * k.clamp(0.0, 1.0);
                    ui.fill(rect(on.right - 28.0 + i as f32 * 4.5, y + 32.0 - bh, 3.0, bh), 1.0, th::TEXT);
                }
            });
            y += ROW + 10.0;
        }
        let here = media.map(|m| m.title.as_str()).unwrap_or("");
        let items: Vec<&Item> = self.list.items.iter().filter(|i| i.title != here).collect();
        let rows = ((r.bottom - y) / ROW).floor().max(0.0);
        if ui.hovered(r) && ui.input.wheel != 0.0 {
            self.list_off -= ui.input.wheel / 60.0;
        }
        self.list_off = self.list_off.clamp(0.0, (items.len() as f32 - rows).max(0.0));
        for (n, item) in items.iter().skip(self.list_off.round() as usize).take(rows as usize).enumerate() {
            let (hover, _, clicked) = ui.hit(place(y, ROW));
            // further down is dimmer
            let light = if hover { 1.0 } else { 1.0 - if crate::native_hub::ui::glass() { 0.3 } else { 0.6 } * n as f32 / rows.max(1.0) };
            let row = rect(r.left, y, w, ROW - 4.0);
            ui.moved(&lean(y), |ui| {
                if hover {
                    ui.fill(row, 10.0, (255, 255, 255, 0.1));
                }
                match item.art.as_deref().filter(|u| !u.is_empty()) {
                    Some(u) => drop(ui.image(&format!("96|{u}"), rect(row.left + 10.0, y + 5.0, 30.0, 30.0), 6.0)),
                    None => {
                        ui.fill(rect(row.left + 10.0, y + 5.0, 30.0, 30.0), 6.0, (255, 255, 255, 0.08));
                        ui.icon("music", row.left + 17.0, y + 12.0, 16.0, fade(th::SOFT, light));
                    }
                }
                let ty = if item.artist.is_empty() { y + 10.0 } else { y + 2.0 };
                ui.text(&item.title, rect(row.left + 48.0, ty, w - 58.0, 20.0), 12.5, 650, fade(th::TEXT, light));
                ui.text(&item.artist, rect(row.left + 48.0, y + 20.0, w - 58.0, 16.0), 10.5, 500, fade(th::SOFT, light));
            });
            if clicked {
                go = Some((*item).clone());
            }
            y += ROW;
        }
        if let Some(i) = go {
            self.start(app, &i.title, &i.artist, false, i.path, &i.app);
        }
    }

    /// The covers, standing in a row that turns.
    fn carousel(&mut self, ui: &mut Ui, app: &AppHandle, r: D2D_RECT_F, media: Option<&MediaSessionInfo>) {
        // what is typed wins; else the artist's albums
        let words = self.query.trim().to_string();
        if words.is_empty() {
            let artist = media.and_then(|m| m.artist.clone()).unwrap_or_default();
            if !artist.is_empty() {
                self.load_covers(format!("a:{artist}"));
            } else if !self.covers_for.is_empty() {
                (self.covers_for, self.searching) = (String::new(), false);
                self.covers.clear();
            }
        } else if self.typed.is_none_or(|t| t.elapsed() > Duration::from_millis(450)) {
            self.load_covers(format!("s:{words}"));
        }
        let n = self.covers.len();
        let (cx, mid) = ((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0);
        if n == 0 {
            let t = match (self.searching, words.is_empty()) {
                (true, _) => "Looking…",
                (_, true) if self.covers_for.is_empty() => "Look for a song below",
                (_, true) => "No albums found. Look for a song below",
                _ => "Nothing found",
            };
            ui.text_center(t, rect(r.left, mid - 14.0, r.right - r.left, 28.0), 16.0, 600, th::SOFT);
            return;
        }
        let typing = ui.st.focus.is_some();
        for k in &ui.input.keys {
            match k {
                0x25 if !typing => self.pick -= 1,
                0x27 if !typing => self.pick += 1,
                _ => {}
            }
        }
        if ui.hovered(r) && ui.input.wheel != 0.0 {
            self.pick += if ui.input.wheel < 0.0 { 1 } else { -1 };
        }
        // enough covers go round; a few stand in a line
        let ring = n >= 5;
        if !ring {
            self.pick = self.pick.clamp(0, n as i64 - 1);
        }
        let front = self.pick.rem_euclid(n as i64) as usize;
        let from = move |i: usize, at: f32| ring_place(i, at, n, ring);
        self.at += (self.pick as f32 - self.at) * 0.16;
        if (self.at - self.pick as f32).abs() < 0.002 {
            self.at = self.pick as f32;
        } else {
            ui.busy = true;
        }

        let ch = (r.bottom - r.top - 58.0).clamp(70.0, 440.0);
        let cw = ch * 0.8;
        // the furthest first, the middle one last
        let mut order: Vec<usize> = (0..n).filter(|i| from(*i, self.at).abs() < 3.6).collect();
        order.sort_by(|a, b| from(*b, self.at).abs().total_cmp(&from(*a, self.at).abs()));
        let cy = r.top + 30.0 + (r.bottom - r.top - 56.0) / 2.0;
        // which card is pointed at: the nearest one wins
        let spot = |i: usize, at: f32| {
            let d = from(i, at);
            let side = d.clamp(-1.0, 1.0);
            let x = cx + side * cw * 0.7 + (d - side) * cw * 0.5;
            let size = 1.0 - 0.14 * d.abs().min(1.0) - 0.05 * (d.abs() - 1.0).max(0.0);
            (d, side, x, size)
        };
        // the row fades out at its ends, before it reaches the list
        let half = (r.right - r.left) / 2.0;
        let room = |side: f32, x: f32, size: f32| edge_light((x - cx).abs() + cw * size * (1.0 - 0.35 * side.abs()) / 2.0, half, cw * 0.35);
        let mut hit = None;
        for i in order.iter().rev() {
            let (_, side, x, size) = spot(*i, self.at);
            if room(side, x, size) < 0.2 {
                continue;
            }
            let (hw, hh) = (cw * size * (1.0 - 0.35 * side.abs()) / 2.0, ch * size / 2.0);
            let (hover, _, clicked) = ui.hit(rect(x - hw, cy - hh, hw * 2.0, hh * 2.0));
            if hover {
                hit = Some((*i, clicked));
                break;
            }
        }
        for i in order {
            let c = self.covers[i].clone();
            let (d, side, x, size) = spot(i, self.at);
            let light = (1.0 - (d.abs() - 1.6).max(0.0) * 0.5).clamp(0.0, 1.0) * if i == front { 1.0 } else { room(side, x, size) };
            if light <= 0.01 {
                continue;
            }
            let Some(card) = self.card(ui, &c) else { continue };
            let lift = if hit.is_some_and(|(h, _)| h == i) { 1.03 } else { 1.0 };
            let (dw, dh) = (cw * size * lift, ch * size * lift);
            // the sides turn towards the middle
            Gfx::draw_bitmap_3d(ui.dc, &card, rect(-dw / 2.0, -dh / 2.0, dw, dh), light, &turned(x, cy, -side * 0.85, cw * 3.2));
        }
        for i in 0..n {
            let on = i == front;
            let s = if on { 6.0 } else { 4.5 };
            ui.fill(rect(cx + (i as f32 - (n - 1) as f32 / 2.0) * 13.0 - s / 2.0, r.bottom - 10.0 - s / 2.0, s, s), s / 2.0, (255, 255, 255, if on { 0.95 } else { 0.4 }));
        }
        if let Some((i, true)) = hit {
            if i == front {
                let c = self.covers[i].clone();
                self.start(app, &c.title, &c.artist, c.album, None, "");
            } else {
                self.pick += from(i, self.pick as f32).round() as i64;
            }
        }
    }

    /// A cover with its name, drawn once.
    fn card(&mut self, ui: &mut Ui, c: &Cover) -> Option<ID2D1Bitmap1> {
        let key = format!("{}\u{1}{}", c.art, c.title);
        if let Some(b) = self.cards.get(&key) {
            return Some(b.clone());
        }
        let art = ui.images.get(&c.art);
        let ready = art.is_some();
        let (title, sub) = (c.title.clone(), c.artist.clone());
        let made = ui.gfx.picture(384, 480, move |g, dc| {
            // a hair of space around, so the edges stay smooth when it turns
            let all = rect(2.0, 2.0, 380.0, 476.0);
            if !g.push_rounded_clip(dc, rounded(all, 26.0)) {
                return;
            }
            if let Some(b) = g.solid(rgba(26, 28, 38, 1.0)) {
                unsafe { dc.FillRectangle(&all, &b) };
            }
            if let Some(a) = &art {
                Gfx::draw_bitmap(dc, a, rect(2.0, 2.0, 380.0, 380.0), 1.0, None);
            }
            if let (Some(t), Some(s)) = (g.solid(rgba(255, 255, 255, 0.96)), g.solid(rgba(255, 255, 255, 0.6))) {
                g.draw_text(dc, &title, rect(20.0, 392.0, 344.0, 40.0), 26.0, 700, true, &t.into());
                g.draw_text(dc, &sub, rect(20.0, 430.0, 344.0, 32.0), 20.0, 500, true, &s.into());
            }
            Gfx::pop_clip(dc);
            if let Some(b) = g.solid(rgba(255, 255, 255, 0.28)) {
                unsafe { dc.DrawRoundedRectangle(&rounded(rect(3.0, 3.0, 378.0, 474.0), 25.0), &b, 2.0, None) };
            }
        })?;
        if ready {
            self.cards.insert(key, made.clone());
            // it is on its card now
            ui.images.forget(&c.art);
        }
        Some(made)
    }

    /// Above the player: the list's switch, the search field, covers and full screen.
    /// The song and its buttons, when the window is small.
    fn small(&mut self, ui: &mut Ui, app: &AppHandle, a: D2D_RECT_F, shape: Shape, media: Option<&MediaSessionInfo>, art: Option<&str>) {
        let (w, h) = (a.right - a.left, a.bottom - a.top);
        let (title, by) = media.map_or(("Not playing".to_string(), String::new()), |m| (m.title.clone(), m.artist.clone().unwrap_or_default()));
        let by = match self.note.as_ref().filter(|(n, at)| !n.is_empty() && at.elapsed() < Duration::from_secs(4)) {
            Some((n, _)) => n.clone(),
            None => match media.and_then(|m| m.duration_ms.filter(|d| *d > 0).map(|d| format!("{} / {}", clock(self.position(m)), clock(d)))) {
                Some(t) if by.is_empty() => t,
                Some(t) => format!("{t}  ·  {by}"),
                None => by,
            },
        };
        let playing = media.is_some_and(|m| m.playing);
        let k = media.and_then(|m| m.duration_ms.filter(|d| *d > 0).map(|d| (self.position(m) as f32 / d as f32).clamp(0.0, 1.0)));
        let picture = |ui: &mut Ui, r: D2D_RECT_F, radius: f32| match art {
            Some(u) => drop(ui.image(u, r, radius)),
            None => {
                let s = (r.bottom - r.top) * 0.4;
                ui.fill(r, radius, (255, 255, 255, 0.08));
                ui.icon("music", (r.left + r.right - s) / 2.0, (r.top + r.bottom - s) / 2.0, s, th::MUTED);
            }
        };
        let (bar, buttons) = if shape == Shape::Strip {
            let s = (h - 24.0).min(w * 0.3);
            picture(ui, rect(a.left + 12.0, a.top + (h - s) / 2.0, s, s), 10.0);
            // the window's own buttons stand at the right end
            let (x, end) = (a.left + 24.0 + s, a.right - 72.0);
            let cy = a.top + h / 2.0 - 4.0;
            let tw = (end - 118.0 - x).max(30.0);
            ui.text(&title, rect(x, cy - 20.0, tw, 20.0), 13.5, 700, th::TEXT);
            ui.text(&by, rect(x, cy, tw, 17.0), 11.5, 500, th::SOFT);
            (rect(x, a.bottom - 16.0, end - x, 3.0), (end - 54.0, cy, 38.0))
        } else {
            let s = (w - 48.0).min(h - 132.0).max(60.0);
            picture(ui, rect(a.left + (w - s) / 2.0, a.top + 20.0, s, s), 14.0);
            let y = a.top + 20.0 + s + (h - 132.0 - s).max(0.0) / 2.0;
            ui.text_center(&title, rect(a.left + 18.0, y + 8.0, w - 36.0, 22.0), 15.0, 750, th::TEXT);
            ui.text_center(&by, rect(a.left + 18.0, y + 30.0, w - 36.0, 18.0), 12.0, 500, th::SOFT);
            let bw = (w - 48.0).min(360.0);
            (rect(a.left + (w - bw) / 2.0, y + 58.0, bw, 3.0), (a.left + w / 2.0, y + 84.0, 52.0))
        };
        if let Some(k) = k {
            ui.fill(bar, 1.5, (255, 255, 255, 0.18));
            ui.fill(rect(bar.left, bar.top, (bar.right - bar.left) * k, 3.0), 1.5, (255, 255, 255, 0.92));
        }
        let (cx, cy, gap) = buttons;
        if glyph(ui, cx - gap, cy, Glyph::Prev) {
            self.act(app, "previous");
        }
        if glyph(ui, cx, cy, if playing { Glyph::Pause } else { Glyph::Play }) {
            self.act(app, if playing { "pause" } else { "play" });
        }
        if glyph(ui, cx + gap, cy, Glyph::Next) {
            self.act(app, "next");
        }
    }

    fn tools(&mut self, ui: &mut Ui, app: &AppHandle, pill: D2D_RECT_F, full: bool, shape: Shape) {
        let y = pill.top - 42.0;
        if shape == Shape::Wide && ui.icon_button(rect(pill.left + 6.0, y, 32.0, 32.0), if self.show_list { "eye-off" } else { "sidebar" }, th::SOFT) {
            self.show_list = !self.show_list;
        }
        let covers = self.view == View::Covers;
        let field_w = if covers { (pill.right - pill.left - 196.0).clamp(120.0, 260.0) } else { 0.0 };
        // what just happened, and where the whole song is
        let mut nx = pill.left + if shape == Shape::Wide { 48.0 } else { 10.0 };
        let ny = if covers && pill.right - 158.0 - field_w - nx < 250.0 { y - 26.0 } else { y };
        let offer = self.offer.clone().filter(|(_, at)| at.elapsed() < Duration::from_secs(32));
        let last = Duration::from_secs(if offer.is_some() { 32 } else { 4 });
        if let Some((n, _)) = self.note.clone().filter(|(n, at)| !n.is_empty() && at.elapsed() < last) {
            let nw = ui.width(&n, 12.0, 600) + 4.0;
            ui.text(&n, rect(nx, ny, nw, 32.0), 12.0, 600, th::SOFT);
            nx += nw + 8.0;
        }
        if let Some(((to, url), _)) = offer {
            let label = format!("Open in {}", SOURCES[to].name);
            let r = rect(nx, ny, ui.width(&label, 12.0, 700) + 6.0, 32.0);
            let (hover, _, clicked) = ui.hit(r);
            ui.text(&label, r, 12.0, 700, if hover { th::TEXT } else { th::ACCENT });
            if clicked {
                open_url(app, &url);
                (self.offer, self.note) = (None, None);
            }
        }
        let mut x = pill.right - 38.0;
        if ui.icon_button(rect(x, y, 32.0, 32.0), if full { "restore" } else { "max" }, th::TEXT) {
            crate::native_hub::own_window::MUSIC.set_full(!full);
        }
        x -= 36.0;
        if ui.icon_button(rect(x, y, 32.0, 32.0), "detach", th::TEXT) {
            crate::native_hub::own_window::MUSIC.toggle_small();
        }
        x -= 36.0;
        if ui.icon_button(rect(x, y, 32.0, 32.0), "pin", if crate::native_hub::own_window::MUSIC.is_pinned() { th::ACCENT } else { th::TEXT }) {
            crate::native_hub::own_window::MUSIC.toggle_pin();
        }
        x -= 36.0;
        if ui.icon_button(rect(x, y, 32.0, 32.0), if covers { "note" } else { "search" }, th::TEXT) {
            self.view = if covers { View::Words } else { View::Covers };
            ui.st.focus = (!covers).then(|| crate::native_hub::ui::id("music-search"));
            if covers {
                self.cards.clear();
            }
        }
        if !covers {
            x -= 36.0;
            let locked = crate::lyric_styles::choice();
            if ui.icon_button(rect(x, y, 32.0, 32.0), "palette", if locked > 0 { th::ACCENT } else { th::TEXT }) {
                let next = (locked + 1) % crate::lyric_styles::NAMES.len();
                crate::lyric_styles::save(app, next);
                self.offer = None;
                self.note = Some((if next == 0 { "Lyrics: the style changes by itself".into() } else { format!("Lyrics: {}", crate::lyric_styles::NAMES[next]) }, Instant::now()));
            }
        }
        if covers {
            let r = rect(x - field_w - 8.0, y, field_w, 32.0);
            let (changed, enter) = ui.field("music-search", r, &mut self.query, "Songs, artists…");
            if changed {
                self.typed = Some(Instant::now());
            }
            if enter {
                self.typed = None;
            }
        }
    }

    fn player(&mut self, ui: &mut Ui, app: &AppHandle, r: D2D_RECT_F, media: Option<&MediaSessionInfo>, art: Option<&str>) {
        if crate::native_hub::ui::glass() {
            ui.card(r, 29.0, false);
        } else {
            glass(ui, r, 29.0);
        }
        let cy = (r.top + r.bottom) / 2.0;
        // where it comes from
        let source = self.source.unwrap_or(AUTO);
        let shown = if source == AUTO { media.and_then(|m| m.app.as_deref()).and_then(source_of).unwrap_or(AUTO) } else { source };
        let b = rect(r.left + 13.0, cy - 16.0, 32.0, 32.0);
        let (hover, _, clicked) = ui.hit(b);
        let t = SOURCES[shown].tone;
        ui.fill(b, 16.0, (t.0, t.1, t.2, if hover { 1.0 } else { 0.88 }));
        ui.icon(if shown == FILES { "folder" } else { "music" }, b.left + 7.0, b.top + 7.0, 18.0, (255, 255, 255, 1.0));
        if clicked {
            self.panel = if self.panel == Panel::Sources { Panel::None } else { Panel::Sources };
        }
        let playing = media.is_some_and(|m| m.playing);
        if glyph(ui, r.left + 74.0, cy, Glyph::Prev) {
            self.act(app, "previous");
        }
        if glyph(ui, r.left + 114.0, cy, if playing { Glyph::Pause } else { Glyph::Play }) {
            self.act(app, if playing { "pause" } else { "play" });
        }
        if glyph(ui, r.left + 154.0, cy, Glyph::Next) {
            self.act(app, "next");
        }

        // from the right: volume, sound, sleep screen
        let (has_slider, has_tools) = fits(r.right - r.left);
        let vol = rect(r.right - if has_slider { 112.0 } else { 6.0 }, cy - 12.0, 90.0, 24.0);
        if let Some(v) = if has_slider { slider(ui, vol, if self.now.muted { 0.0 } else { self.now.volume }, true) } else { None }.filter(|v| (v - self.now.volume).abs() > 0.004) {
            self.now.volume = v;
            self.touched = Some(Instant::now());
            std::thread::spawn(move || crate::system_control::set_master_volume(v));
        }
        if has_tools && ui.icon_button(rect(vol.left - 44.0, cy - 16.0, 32.0, 32.0), if self.now.muted { "mute" } else { "volume" }, if self.panel == Panel::Sound { th::ACCENT } else { th::TEXT }) {
            self.panel = if self.panel == Panel::Sound { Panel::None } else { Panel::Sound };
        }
        if has_tools && ui.icon_button(rect(vol.left - 78.0, cy - 16.0, 32.0, 32.0), "moon", th::TEXT) {
            crate::lyric_screen::open();
        }

        // the song, with its place under it
        let x = r.left + 184.0;
        let w = vol.left - if has_tools { 90.0 } else { 16.0 } - x;
        let pic = rect(x, cy - 18.0, 36.0, 36.0);
        match art {
            Some(u) => drop(ui.image(u, pic, 7.0)),
            None => {
                ui.fill(pic, 7.0, (255, 255, 255, 0.08));
                ui.icon("music", pic.left + 9.0, pic.top + 9.0, 18.0, th::MUTED);
            }
        }
        let (tx, tw) = (x + 46.0, (w - 46.0).max(40.0));
        let Some(m) = media else {
            ui.text("Not playing", rect(tx, cy - 18.0, tw, 18.0), 13.0, 700, th::TEXT);
            ui.text("Pick a source or look for a song", rect(tx, cy, tw, 16.0), 11.0, 500, th::MUTED);
            return;
        };
        let by = [m.artist.clone().unwrap_or_default(), m.app.as_deref().filter(|a| !a.is_empty()).map(player_name).unwrap_or_default()];
        let len = m.duration_ms.unwrap_or(0);
        let pos = self.position(m);
        let time = if len > 0 && tw > 170.0 { format!("{} / {}", clock(pos), clock(len)) } else { String::new() };
        let time_w = ui.width(&time, 10.5, 600) + 8.0;
        ui.text(&m.title, rect(tx, cy - 21.0, tw, 18.0), 13.0, 700, th::TEXT);
        ui.text(&by.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" — "), rect(tx, cy - 4.0, (tw - time_w).max(20.0), 16.0), 11.0, 500, th::SOFT);
        ui.text_right(&time, tx + tw, cy - 4.0, 16.0, 10.5, 600, th::MUTED);
        if len > 0 {
            let line = rect(tx, cy + 12.0, tw, 14.0);
            // only the player Windows follows can be moved
            let can = !self.now.remote && (source == AUTO || SOURCES[source].app.is_empty() || m.artwork.is_some());
            let (over, _, clicked) = if can { ui.hit(line) } else { (false, false, false) };
            let k = (pos as f32 / len as f32).clamp(0.0, 1.0);
            let t = if over { 4.0 } else { 2.5 };
            ui.fill(rect(tx, cy + 19.0 - t / 2.0, tw, t), t / 2.0, (255, 255, 255, 0.16));
            ui.fill(rect(tx, cy + 19.0 - t / 2.0, tw * k, t), t / 2.0, (255, 255, 255, 0.92));
            if clicked {
                let to = ((ui.input.mouse.0 - tx) / tw).clamp(0.0, 1.0);
                self.jump((to as f64 * len as f64) as i64);
            }
        }
    }

    fn sources(&mut self, ui: &mut Ui, app: &AppHandle, r: D2D_RECT_F) {
        let mut y = r.top + 8.0;
        // Automatic comes last, under a line
        for i in (1..SOURCES.len()).chain([AUTO]) {
            if i == AUTO {
                ui.fill(rect(r.left + 14.0, y + 4.0, r.right - r.left - 28.0, 1.0), 0.0, th::EDGE);
                y += 9.0;
            }
            let row = rect(r.left + 6.0, y, r.right - r.left - 12.0, 36.0);
            let (hover, _, clicked) = ui.hit(row);
            let on = self.source == Some(i);
            if hover || on {
                ui.fill(row, 10.0, (255, 255, 255, if hover { 0.14 } else { 0.09 }));
            }
            let s = &SOURCES[i];
            ui.fill(rect(row.left + 9.0, y + 7.0, 22.0, 22.0), 6.0, (s.tone.0, s.tone.1, s.tone.2, 1.0));
            let icon = match i {
                AUTO => "sparkle",
                FILES => "folder",
                _ => "music",
            };
            ui.icon(icon, row.left + 13.0, y + 11.0, 14.0, (255, 255, 255, 1.0));
            ui.text(s.name, rect(row.left + 42.0, y, 150.0, 36.0), 13.0, if on { 700 } else { 550 }, th::TEXT);
            // a folder can be changed by picking it again
            if i == FILES && on {
                ui.text_right("Folder…", row.right - 10.0, y, 36.0, 11.5, 600, th::ACCENT);
            } else if on {
                ui.icon("check", row.right - 26.0, y + 10.0, 16.0, th::TEXT);
            }
            if clicked {
                if i == FILES && (on || self.no_folder(app)) {
                    self.pick_folder(app);
                }
                self.set_source(app, i);
                self.panel = Panel::None;
            }
            y += 38.0;
        }
    }

    fn no_folder(&self, app: &AppHandle) -> bool {
        get_setting(&app.state::<DbState>().lock(), "music_folder").unwrap_or_default().trim().is_empty()
    }

    fn pick_folder(&mut self, app: &AppHandle) {
        let app = app.clone();
        let slot = self.list_slot.clone();
        std::thread::spawn(move || {
            use tauri_plugin_dialog::DialogExt;
            if let Some(folder) = app.dialog().file().blocking_pick_folder() {
                let _ = crate::commands::set_music_folder(app.state(), folder.to_string());
                let s = slot.clone();
                slot.load(move || read_list(&app, FILES, &s));
            }
        });
    }

    fn sound_column(&mut self, ui: &mut Ui, x: f32, mut y: f32, w: f32) -> f32 {
        section(ui, x, y, w, "Volume", None);
        y += 30.0;
        let r = rect(x, y, w, 44.0);
        ui.card(r, 12.0, false);
        if ui.icon_button(rect(x + 8.0, y + 8.0, 28.0, 28.0), if self.now.muted { "mute" } else { "volume" }, if self.now.muted { th::BAD } else { th::SOFT }) {
            self.now.muted = !self.now.muted;
            self.touched = Some(Instant::now());
            let muted = self.now.muted;
            std::thread::spawn(move || crate::system_control::set_mute(muted));
        }
        ui.text("Everything", rect(x + 44.0, y, 90.0, 44.0), 13.0, 600, th::TEXT);
        if let Some(v) = slider(ui, rect(x + 140.0, y, w - 140.0 - 58.0, 44.0), self.now.volume, true).filter(|v| (v - self.now.volume).abs() > 0.004) {
            self.now.volume = v;
            self.touched = Some(Instant::now());
            std::thread::spawn(move || crate::system_control::set_master_volume(v));
        }
        ui.text_right(&format!("{}%", (self.now.volume * 100.0).round() as i32), x + w - 12.0, y, 44.0, 12.0, 600, th::MUTED);
        y += 50.0;
        let Some(s) = &mut self.sound else { return y };
        for (app, v) in &mut s.apps {
            ui.card(rect(x, y, w, 44.0), 12.0, false);
            ui.text(&crate::seethrough::pretty(app), rect(x + 14.0, y, 120.0, 44.0), 13.0, 500, if v.muted { th::MUTED } else { th::SOFT });
            if let Some(to) = slider(ui, rect(x + 140.0, y, w - 140.0 - 58.0, 44.0), v.level, true).filter(|t| (t - v.level).abs() > 0.004) {
                // changes add up, so it doesn't matter which one lands first
                let (delta, app) = (to - v.level, app.clone());
                v.level = to;
                self.touched = Some(Instant::now());
                std::thread::spawn(move || crate::bar_native::adjust_volume_now(&app, delta));
            }
            ui.text_right(&format!("{}%", (v.level * 100.0).round() as i32), x + w - 12.0, y, 44.0, 12.0, 600, th::MUTED);
            y += 50.0;
        }
        if s.apps.is_empty() {
            ui.text("Apps show up here when they play sound.", rect(x, y, w, 20.0), 12.0, 500, th::MUTED);
            y += 26.0;
        }

        y += 14.0;
        section(ui, x, y, w, "Play on", None);
        y += 30.0;
        for o in &s.outputs {
            let r = rect(x, y, w, 44.0);
            let (hover, _, clicked) = ui.hit(r);
            ui.card(r, 12.0, hover || o.default);
            ui.icon(if o.bluetooth { "headphones" } else { "volume" }, x + 14.0, y + 13.0, 18.0, if o.default { th::ACCENT } else { th::MUTED });
            ui.text(&o.name, rect(x + 44.0, y, w - 160.0, 44.0), 13.0, if o.default { 700 } else { 500 }, if o.active { th::TEXT } else { th::MUTED });
            let state = match (o.default, o.active) {
                (true, _) => "Playing here".to_string(),
                (_, true) => String::new(),
                _ => "Connect".to_string(),
            };
            let battery = o.battery.map(|b| format!("{b}%  ")).unwrap_or_default();
            ui.text_right(&format!("{battery}{state}"), x + w - 14.0, y, 44.0, 11.5, 600, th::MUTED);
            if clicked && !o.default {
                let o = o.clone();
                // read again once it has switched
                self.sound_asked = None;
                self.sound_slot.load(move || {
                    let ok = if o.active { crate::audio_out::set_default(&o.id) } else { crate::audio_out::bt_connect(&o.id, true) };
                    if !ok {
                        crate::native_bar::notch_toast("Couldn't do that", &format!("{} didn't answer", o.name), "volume");
                    }
                    std::thread::sleep(Duration::from_millis(500));
                    Sound { apps: crate::bar_native::mixer(), outputs: crate::audio_out::outputs() }
                });
            }
            y += 50.0;
        }
        y
    }
}

/// What plays, from the chosen source (off the UI thread).
fn read_now(app: &AppHandle, source: usize, max_age: Duration) -> Now {
    let (volume, muted) = crate::island_extras::volume().unwrap_or((0.0, false));
    // a sample plays here, whatever the source
    let needle = if crate::local_music::sampling() { "" } else { SOURCES[source].app };
    let mut media = crate::system_control::media_cached(max_age);
    if !needle.is_empty() && !media.as_ref().and_then(|m| m.app.as_deref()).is_some_and(|a| source_of(a) == Some(source)) {
        media = crate::media_native::fetch_for(needle);
    }
    let mut remote = false;
    if media.is_none() && matches!(source, AUTO | SPOTIFY) {
        // nothing here: maybe Spotify plays on another device
        if let Ok(Some(p)) = crate::connections::get_spotify_playback(app.state()) {
            remote = true;
            media = Some(MediaSessionInfo {
                title: p.track_name,
                artist: Some(p.artists),
                playing: p.is_playing,
                app: Some("Spotify".into()),
                artwork: p.image_url,
                position_ms: Some(p.progress_ms),
                duration_ms: Some(p.duration_ms),
            });
        }
    }
    Now { media, remote, volume, muted }
}

/// What to play next: your files, Spotify's queue, or the songs heard lately. The list comes
/// first and its covers after, through `slot`.
fn read_list(app: &AppHandle, source: usize, slot: &Slot<List>) -> List {
    if source == FILES {
        let folder = get_setting(&app.state::<DbState>().lock(), "music_folder").unwrap_or_default();
        let tracks: Vec<MusicTrack> = crate::commands::list_music_tracks(app.state()).unwrap_or_default();
        crate::local_music::set_tracks(tracks.clone());
        let items = tracks
            .into_iter()
            .map(|t| {
                let (title, artist) = crate::local_music::names(t.path.rsplit(['\\', '/']).next().unwrap_or(&t.name));
                Item { title, artist, path: Some(t.path), ..Default::default() }
            })
            .collect();
        return List { title: "My files", items, folder };
    }
    if matches!(source, AUTO | SPOTIFY) {
        if let Ok(q) = crate::connections::spotify_queue(&app.state::<DbState>()) {
            if !q.is_empty() {
                let items = q.into_iter().map(|(title, artist, art)| Item { title, artist, art: Some(art), app: "spotify".into(), ..Default::default() }).collect();
                return List { title: "Up next", items, folder: String::new() };
            }
        }
    }
    let mut items: Vec<Item> = crate::recent::songs(app).into_iter().take(12).map(|s| Item { title: s.title, artist: s.artist, app: s.app, ..Default::default() }).collect();
    let list = |items: &Vec<Item>| List { title: "Heard lately", items: items.clone(), folder: String::new() };
    let first = list(&items);
    slot.load(move || first);
    for i in &mut items {
        i.art = crate::song_search::cover_of(&i.title, &i.artist);
    }
    list(&items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_players_and_sources() {
        assert_eq!(player_name("Spotify.exe"), "Spotify");
        assert_eq!(player_name("SpotifyAB.SpotifyMusic_zpdn!Spotify"), "Spotify");
        assert_eq!(player_name("Maker.ZuneMusic_8wek!App"), "ZuneMusic");
        assert_eq!(source_of("SpotifyAB.SpotifyMusic_zpdn!Spotify"), Some(SPOTIFY));
        assert_eq!(source_of("AppleInc.AppleMusicWin_x!App"), Some(4));
        assert_eq!(source_of("Brave"), None);
        assert_eq!((SOURCES[SPOTIFY].name, SOURCES[FILES].name), ("Spotify", "My files"));
        assert_eq!((clock(65_000), clock(3_725_000)), ("1:05".into(), "1:02:05".into()));
    }

    #[test]
    fn the_wave_follows_the_music() {
        let mut p = Pulse::default();
        for _ in 0..60 {
            p.step(0.2, 0.016);
        }
        let calm = p.a;
        // a beat: it jumps, lights up and starts a ripple
        for _ in 0..6 {
            p.step(0.9, 0.016);
        }
        assert!(p.a > calm * 1.3 && p.flash > 0.2 && !p.beats.is_empty());
        for x in -400..400 {
            let (y, next) = (p.lift(x as f32, 400.0, 0.0), p.lift(x as f32 + 1.0, 400.0, 0.0));
            assert!((0.0..1.0).contains(&y) && (y - next).abs() < 0.04);
        }
        // and it settles in the quiet
        for _ in 0..300 {
            p.step(0.0, 0.016);
        }
        assert!(p.a < 0.01 && p.beats.is_empty());
    }

    #[test]
    fn the_page_follows_the_window() {
        assert_eq!(shape(400.0, 100.0), Shape::Strip);
        assert_eq!(shape(1400.0, 150.0), Shape::Strip);
        assert_eq!(shape(320.0, 420.0), Shape::Card);
        assert_eq!(shape(600.0, 420.0), Shape::Page);
        assert_eq!(shape(1120.0, 700.0), Shape::Wide);
        assert_eq!((fits(412.0), fits(520.0), fits(820.0)), ((false, false), (false, true), (true, true)));
    }

    #[test]
    fn covers_fade_before_the_list() {
        assert_eq!(edge_light(100.0, 300.0, 80.0), 1.0);
        assert_eq!(edge_light(260.0, 300.0, 80.0), 0.5);
        assert_eq!(edge_light(300.0, 300.0, 80.0), 0.0);
        assert_eq!(edge_light(400.0, 300.0, 80.0), 0.0);
    }

    #[test]
    fn the_covers_go_round() {
        assert_eq!(ring_place(11, 0.0, 12, true), -1.0);
        assert_eq!(ring_place(0, 12.0, 12, true), 0.0);
        assert_eq!(ring_place(1, -1.0, 12, true), 2.0);
        assert_eq!(ring_place(3, 0.0, 4, false), 3.0);
    }

    #[test]
    fn a_turned_card_stays_in_place() {
        let m = turned(300.0, 200.0, 0.8, 600.0);
        let to = |u: f32, v: f32| {
            let w = u * m.M14 + v * m.M24 + m.M44;
            ((u * m.M11 + v * m.M21 + m.M41) / w, (u * m.M12 + v * m.M22 + m.M42) / w)
        };
        assert_eq!(to(0.0, 0.0), (300.0, 200.0));
        let (near, far) = (to(-100.0, 80.0), to(100.0, 80.0));
        assert!(near.0 < 300.0 && far.0 > 300.0);
        // the far edge looks shorter
        assert!(near.1 - 200.0 > 80.0 && far.1 - 200.0 < 80.0);
    }
}
