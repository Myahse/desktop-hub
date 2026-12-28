//! The bar's sizes and themes, read from the same settings the web bar writes
//! (`dock_bar_prefs`), so both look the same and the settings panel drives both.

/// Geometry in DIPs for one of Lucent's size presets.
#[derive(Clone, Copy, Debug)]
pub struct Metrics {
    pub h: f32,
    pub pad: f32,
    pub padx: f32,
    pub gap: f32,
    pub tile: f32,
    pub icon: f32,
    pub slot: f32,
    pub app_gap: f32,
    pub start: f32,
    pub music_w: f32,
    pub shelf_w: f32,
    pub line_w: f32,
    pub offset: f32,
    pub tile_r: f32,
    pub font: f32,
    pub font_small: f32,
    /// Width of one tile unit (wide chips are two).
    pub unit: f32,
}

pub fn metrics(size: &str) -> Metrics {
    let (h, pad, padx, gap, icon, unit, font, font_small, tile_r) = match size {
        "small" => (40.0, 4.0, 8.0, 5.0, 24.0, 86.0, 12.0, 10.0, 14.0),
        "large" => (58.0, 6.0, 12.0, 7.0, 36.0, 116.0, 14.0, 12.0, 19.0),
        _ => (48.0, 5.0, 10.0, 6.0, 30.0, 100.0, 13.0, 11.0, 16.0),
    };
    let tile = h - 2.0 * pad;
    Metrics {
        h,
        pad,
        padx,
        gap,
        tile,
        icon,
        slot: icon + 12.0,
        app_gap: 2.0,
        start: tile - 2.0,
        music_w: unit * 2.4 + gap,
        shelf_w: unit * 1.7,
        line_w: 12.0,
        offset: 14.0,
        tile_r,
        font,
        font_small,
        unit,
    }
}

pub type Rgba = (u8, u8, u8, f32);

/// Colours for one theme, as barThemes.ts defines them.
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub light: bool,
    pub surface: Rgba,
    /// Popover background: always opaque.
    pub menu: Rgba,
    pub card: Rgba,
    pub card_hover: Rgba,
    pub text: Rgba,
    pub muted: Rgba,
    pub track: Rgba,
    pub edge: Rgba,
    pub accent: Rgba,
    #[allow(dead_code)]
    pub on_accent: Rgba,
    /// Clear glass: what is behind it shows as it is, bent along its edges (imp/clear.rs).
    pub glass: bool,
}

fn hex(s: &str) -> (u8, u8, u8) {
    let v = u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0);
    ((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

fn mix(a: (u8, u8, u8), b: (u8, u8, u8), t: f32) -> (u8, u8, u8) {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    (m(a.0, b.0), m(a.1, b.1), m(a.2, b.2))
}

pub fn theme(id: &str) -> Theme {
    const BLUE: &str = "#0a84ff";
    let (surface, light, accent) = match id {
        "black" => ("#000000", false, BLUE),
        "smoke" => ("#16161a", false, BLUE),
        "frost" => ("#e6e6e6", true, BLUE),
        "white" => ("#f7f7f8", true, BLUE),
        "sand" => ("#e8dfd0", true, "#b3562e"),
        "cobalt" => ("#233c96", false, "#ffffff"),
        "purple" => ("#451b71", false, "#e4b8ff"),
        "teal" => ("#2c6d6c", false, "#9ff5e8"),
        "rose" => ("#d35077", false, "#ffffff"),
        "orange" => ("#e46731", false, "#ffffff"),
        "cerulean" => ("#137fa8", false, "#ffffff"),
        "glass" => ("#101218", false, BLUE),
        _ => ("#0c0c0e", false, BLUE),
    };
    let s = hex(surface);
    let toward = if light { (0, 0, 0) } else { (255, 255, 255) };
    let card = mix(s, toward, if light { 0.05 } else { 0.08 });
    let card_hover = mix(s, toward, if light { 0.09 } else { 0.14 });
    let text = if light { (17, 17, 19) } else { (245, 245, 247) };
    let acc = hex(accent);
    let on_accent = if accent == BLUE || light { (255, 255, 255) } else { s };
    let surface_a = match id {
        "smoke" => 0.84,
        // clear glass: only a whisper of tint
        "glass" => 0.12,
        _ => 0.97,
    };
    Theme {
        light,
        surface: (s.0, s.1, s.2, surface_a),
        menu: (s.0, s.1, s.2, 0.985),
        card: (card.0, card.1, card.2, 1.0),
        card_hover: (card_hover.0, card_hover.1, card_hover.2, 1.0),
        text: (text.0, text.1, text.2, 1.0),
        muted: (text.0, text.1, text.2, 0.64),
        track: if light { (0, 0, 0, 0.1) } else { (255, 255, 255, 0.12) },
        edge: if light { (0, 0, 0, 0.14) } else { (255, 255, 255, 0.13) },
        accent: (acc.0, acc.1, acc.2, 1.0),
        on_accent: (on_accent.0, on_accent.1, on_accent.2, 1.0),
        glass: id == "glass",
    }
}

/// The Glass theme over this wallpaper: clear, dark writing over a bright one, white over a
/// dark one, and its chips only a sheen of light.
pub fn clear_glass(bright: bool) -> Theme {
    let mut th = theme("glass");
    let (sheet, hover) = if bright { (0.34, 0.6) } else { (0.1, 0.2) };
    th.card = (255, 255, 255, sheet);
    th.card_hover = (255, 255, 255, hover);
    if bright {
        let ink = (14, 20, 34);
        th.light = true;
        th.surface = (255, 255, 255, 0.12);
        th.menu = (255, 255, 255, 0.985);
        th.text = (ink.0, ink.1, ink.2, 1.0);
        th.muted = (ink.0, ink.1, ink.2, 0.74);
        th.track = (ink.0, ink.1, ink.2, 0.14);
        th.edge = (255, 255, 255, 0.6);
    }
    th
}

/// The Start button's square: (fill, ink), or None to follow the theme.
pub fn start_color(id: &str) -> Option<(Rgba, Rgba)> {
    let (fill, light) = match id {
        "cream" => ("#ece6dc", true),
        "orange" => ("#e4622c", false),
        "pink" => ("#d6457a", false),
        "purple" => ("#5b2a86", false),
        "blue" => ("#2f52d6", false),
        "cyan" => ("#1592b4", false),
        "teal" => ("#2c6d6c", false),
        "white" => ("#f4f4f5", true),
        _ => return None,
    };
    let f = hex(fill);
    let ink = if light { (28, 28, 31, 1.0) } else { (255, 255, 255, 1.0) };
    Some(((f.0, f.1, f.2, 1.0), ink))
}

/// The optional chips switched on in settings ("On the bar").
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chips {
    pub search: bool,
    pub calendar: bool,
    pub system: bool,
    pub volume: bool,
    pub tray: bool,
    pub keyboard: bool,
    /// Wi-Fi, sound and battery together, opening Quick settings.
    pub status: bool,
    /// The song playing (the island shows it too, so it can go).
    pub music: bool,
}

impl Default for Chips {
    fn default() -> Self {
        Self { search: false, calendar: false, system: false, volume: false, tray: true, keyboard: false, status: true, music: true }
    }
}

/// Everything the bar reads from settings.
#[derive(Clone, Debug)]
pub struct Prefs {
    pub auto_hide: bool,
    pub size: String,
    pub theme: String,
    pub start_color: String,
    pub clock: bool,
    pub chips: Chips,
    /// Live lyrics in the music player and the island.
    pub lyrics: bool,
    /// "Music colours": the bar glows in the cover's colours and moves with the sound.
    pub ambient: bool,
    /// The Music window opens by itself when a song starts.
    pub music_opens: bool,
    /// The Christmas lights along the bar; not chosen: for the holidays.
    pub lights: Option<bool>,
    /// Live chips, in order (ids from native_bar::live), and the city for weather chips.
    pub live: Vec<String>,
    pub live_city: String,
    /// The island's colour: "black", "cover", "theme", "glass" or a colour id (see ISLANDS).
    pub island: String,
    /// What each screen corner does (top-left, top-right, bottom-left, bottom-right):
    /// "off", "overview", "desktop", "start" or "search".
    pub corners: [String; 4],
    /// Which screen the taskbar is on: "main", "follow" (where the pointer is), or "1", "2"…
    pub screen: String,
    /// Island parts you can switch off (Hub → Settings).
    pub island_clip: bool,
    pub island_calls: bool,
    pub island_meetings: bool,
    pub island_weather: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            auto_hide: true,
            size: "medium".into(),
            theme: "obsidian".into(),
            start_color: "graphite".into(),
            clock: true,
            chips: Chips::default(),
            lyrics: true,
            ambient: true,
            music_opens: true,
            lights: None,
            live: Vec::new(),
            live_city: String::new(),
            island: "black".into(),
            corners: ["overview".into(), "desktop".into(), "start".into(), "search".into()],
            screen: "main".into(),
            island_clip: true,
            island_calls: true,
            island_meetings: true,
            island_weather: true,
        }
    }
}

pub fn parse_prefs(always: Option<String>, json: Option<String>) -> Prefs {
    let mut p = Prefs { auto_hide: always.map(|v| v != "1").unwrap_or(true), ..Prefs::default() };
    if let Some(v) = json.and_then(|j| serde_json::from_str::<serde_json::Value>(&j).ok()) {
        crate::lyric_styles::read(&v);
        let s = |k: &str| v.get(k).and_then(|x| x.as_str()).map(str::to_string);
        if let Some(size) = s("size") {
            p.size = size;
        }
        if let Some(theme) = s("theme") {
            p.theme = theme;
        }
        if let Some(c) = s("startColor") {
            p.start_color = c;
        }
        if let Some(c) = s("island") {
            p.island = c;
        }
        if let Some(c) = s("screen") {
            p.screen = c;
        }
        let flag = |k: &str| v.get(k).and_then(|x| x.as_bool()).unwrap_or(true);
        p.island_clip = flag("islandClip");
        p.island_calls = flag("islandCalls");
        p.island_meetings = flag("islandMeetings");
        p.island_weather = flag("islandWeather");
        if let Some(list) = v.get("corners").and_then(|x| x.as_array()) {
            for (i, c) in list.iter().take(4).enumerate() {
                if let Some(c) = c.as_str() {
                    p.corners[i] = c.to_string();
                }
            }
        }
        if let Some(l) = v.get("lyrics").and_then(|x| x.as_bool()) {
            p.lyrics = l;
        }
        if let Some(a) = v.get("ambient").and_then(|x| x.as_bool()) {
            p.ambient = a;
        }
        if let Some(o) = v.get("musicOpens").and_then(|x| x.as_bool()) {
            p.music_opens = o;
        }
        p.lights = v.get("lights").and_then(|x| x.as_bool());
        if let Some(list) = v.get("live").and_then(|x| x.as_array()) {
            p.live = list.iter().filter_map(|x| x.as_str().map(str::to_string)).take(24).collect();
        }
        if let Some(c) = s("liveCity") {
            p.live_city = c;
        }
        let chip = |k: &str, d: bool| v.get("chips").and_then(|c| c.get(k)).and_then(|x| x.as_bool()).unwrap_or(d);
        p.clock = chip("clock", true);
        let d = Chips::default();
        p.chips = Chips {
            search: chip("search", d.search),
            calendar: chip("calendar", d.calendar),
            system: chip("system", d.system),
            volume: chip("volume", d.volume),
            tray: chip("tray", d.tray),
            keyboard: chip("keyboard", d.keyboard),
            status: chip("status", d.status),
            music: chip("music", d.music),
        };
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_prefs_and_falls_back() {
        let p = parse_prefs(Some("1".into()), Some(r#"{"size":"large","theme":"teal","startColor":"orange","chips":{"clock":false}}"#.into()));
        assert!(!p.auto_hide);
        assert_eq!(p.size, "large");
        assert_eq!(p.theme, "teal");
        assert!(!p.clock);
        assert!(p.chips.tray && !p.chips.search);
        let q = parse_prefs(None, Some(r#"{"chips":{"search":true,"volume":true,"tray":false}}"#.into()));
        assert!(q.chips.search && q.chips.volume && !q.chips.tray && q.clock && q.chips.music);
        assert!(!parse_prefs(None, Some(r#"{"chips":{"music":false}}"#.into())).chips.music);
        let d = parse_prefs(None, Some("not json".into()));
        assert!(d.auto_hide && d.clock && d.size == "medium" && d.lyrics);
        assert!(!parse_prefs(None, Some(r#"{"lyrics":false}"#.into())).lyrics);
        assert!(d.ambient && !parse_prefs(None, Some(r#"{"ambient":false}"#.into())).ambient);
    }

    #[test]
    fn light_themes_use_dark_text() {
        assert!(theme("white").light);
        assert_eq!(theme("white").text.0, 17);
        assert_eq!(theme("obsidian").text.0, 245);
        assert_eq!(metrics("large").tile, 46.0);
    }
}
