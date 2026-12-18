//! Widgets for specific apps, by kind: Spotify (music), Claude Code / ChatGPT Codex usage and
//! AI quick-launch (AI), and WhatsApp, Telegram, Discord, Snapchat… (messaging).
//!
//! Only what Windows or the apps keep on this PC is shown — nothing is scraped or sent anywhere:
//! - Spotify: the Windows media session (only while Spotify is the session Windows reports).
//! - Claude: Claude Code's own logs (`~/.claude/projects/**/*.jsonl`), read on a low-priority
//!   thread, then only the new bytes once a minute. Plan limits are not stored locally.
//! - ChatGPT Codex: the last limit reading Codex wrote to `~/.codex/sessions`.
//! - Messaging: notifications waiting in Windows' notification centre (the same read the notch
//!   uses). Apps don't share their unread counts, so this counts notifications, not unread chats.

use crate::native_desk::kit::*;
use crate::system_notifications::{SystemNotificationBadge, SystemNotificationsSnapshot};
use serde_json::Value;
use std::collections::HashMap;
use std::io::{BufRead, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn home() -> PathBuf {
    std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default()
}

/// Low CPU and disk priority for the calling thread (log reading).
fn background_priority() {
    use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN};
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN);
    }
}

// ———————————————————————————— Apps: look and launch ————————————————————————————

struct App {
    key: &'static str,
    name: &'static str,
    color: Col,
    glyph: &'static str,
    /// Store app ids (package family!app), tried when the package is installed.
    pkgs: &'static [&'static str],
    /// (env var, path under it, args) of desktop installs.
    exes: &'static [(&'static str, &'static str, &'static [&'static str])],
    web: &'static str,
    /// Lower-case words that pick out its notifications (app name or app id).
    notif: &'static [&'static str],
}

const SPOTIFY: App = App {
    key: "spotify",
    name: "Spotify",
    color: (30, 215, 96, 1.0),
    glyph: "",
    pkgs: &["SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"],
    exes: &[("APPDATA", "Spotify\\Spotify.exe", &[])],
    web: "https://open.spotify.com",
    notif: &["spotify"],
};

const AI_APPS: &[App] = &[
    App { key: "claude", name: "Claude", color: (217, 119, 87, 1.0), glyph: "✳", pkgs: &["Claude_pzs8sxrjxfjjc!Claude"], exes: &[("LOCALAPPDATA", "AnthropicClaude\\claude.exe", &[])], web: "https://claude.ai", notif: &["claude"] },
    App { key: "chatgpt", name: "ChatGPT", color: (16, 163, 127, 1.0), glyph: "◎", pkgs: &["OpenAI.Codex_2p2nqsd0c76g0!App", "OpenAI.ChatGPT-Desktop_2p2nqsd0c76g0!ChatGPT"], exes: &[], web: "https://chatgpt.com", notif: &["chatgpt", "openai"] },
    App { key: "cursor", name: "Cursor", color: (60, 60, 66, 1.0), glyph: "▸", pkgs: &[], exes: &[("LOCALAPPDATA", "Programs\\cursor\\Cursor.exe", &[])], web: "https://cursor.com", notif: &["cursor"] },
    App { key: "copilot", name: "Copilot", color: (64, 120, 230, 1.0), glyph: "✦", pkgs: &["Microsoft.Copilot_8wekyb3d8bbwe!App"], exes: &[], web: "https://copilot.microsoft.com", notif: &["copilot"] },
    App { key: "gemini", name: "Gemini", color: (98, 120, 245, 1.0), glyph: "✧", pkgs: &[], exes: &[], web: "https://gemini.google.com", notif: &["gemini"] },
    App { key: "perplexity", name: "Perplexity", color: (32, 128, 141, 1.0), glyph: "✺", pkgs: &[], exes: &[], web: "https://www.perplexity.ai", notif: &["perplexity"] },
];

const CHAT_APPS: &[App] = &[
    App { key: "whatsapp", name: "WhatsApp", color: (37, 211, 102, 1.0), glyph: "W", pkgs: &["5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App"], exes: &[], web: "https://web.whatsapp.com", notif: &["whatsapp"] },
    App { key: "telegram", name: "Telegram", color: (42, 171, 238, 1.0), glyph: "T", pkgs: &["TelegramMessengerLLP.TelegramDesktop_t4vj0pshhgkwm!Telegram.TelegramDesktop.Store"], exes: &[("APPDATA", "Telegram Desktop\\Telegram.exe", &[])], web: "https://web.telegram.org", notif: &["telegram"] },
    App { key: "discord", name: "Discord", color: (88, 101, 242, 1.0), glyph: "D", pkgs: &[], exes: &[("LOCALAPPDATA", "Discord\\Update.exe", &["--processStart", "Discord.exe"])], web: "https://discord.com/app", notif: &["discord"] },
    App { key: "snapchat", name: "Snapchat", color: (255, 220, 0, 1.0), glyph: "S", pkgs: &["SnapInc.Snapchat_k1zn018256b8e!App"], exes: &[], web: "https://web.snapchat.com", notif: &["snapchat", "snapinc"] },
    App { key: "messenger", name: "Messenger", color: (0, 132, 255, 1.0), glyph: "M", pkgs: &["FACEBOOK.317180B0BB486_8xx8rvfyw5nnt!App"], exes: &[], web: "https://www.messenger.com", notif: &["messenger", "facebook.317180b0bb486"] },
    App { key: "instagram", name: "Instagram", color: (225, 48, 108, 1.0), glyph: "I", pkgs: &["Facebook.InstagramBeta_8xx8rvfyw5nnt!App"], exes: &[], web: "https://www.instagram.com/direct/inbox/", notif: &["instagram"] },
    App { key: "signal", name: "Signal", color: (58, 118, 240, 1.0), glyph: "S", pkgs: &[], exes: &[("LOCALAPPDATA", "Programs\\signal-desktop\\Signal.exe", &[])], web: "https://signal.org/download/", notif: &["signal"] },
    App { key: "slack", name: "Slack", color: (74, 21, 75, 1.0), glyph: "#", pkgs: &["91750D7E.Slack_8she8kybcnzg4!Slack"], exes: &[("LOCALAPPDATA", "slack\\slack.exe", &[])], web: "https://app.slack.com", notif: &["slack"] },
    App { key: "teams", name: "Teams", color: (80, 89, 201, 1.0), glyph: "T", pkgs: &["MSTeams_8wekyb3d8bbwe!MSTeams"], exes: &[], web: "https://teams.microsoft.com", notif: &["teams"] },
    App { key: "phone", name: "Phone Link", color: (0, 120, 212, 1.0), glyph: "☏", pkgs: &["Microsoft.YourPhone_8wekyb3d8bbwe!App"], exes: &[], web: "ms-windows-store://pdp/?productid=9NMPJ99VJBWV", notif: &["yourphone", "phone link"] },
];

fn chat_app(key: &str) -> &'static App {
    CHAT_APPS.iter().find(|a| a.key == key).unwrap_or(&CHAT_APPS[0])
}

enum Launch {
    Pkg(&'static str),
    Exe(PathBuf, &'static [&'static str]),
}

/// How the app is installed here (None: not installed, the web version opens instead).
fn installed(app: &'static App) -> Option<Launch> {
    static CACHE: Mutex<Option<HashMap<&'static str, (Instant, bool)>>> = Mutex::new(None);
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default();
    let find = || -> Option<Launch> {
        for p in app.pkgs {
            let fam = p.split('!').next().unwrap_or("");
            if !fam.is_empty() && local.join("Packages").join(fam).is_dir() {
                return Some(Launch::Pkg(p));
            }
        }
        for (var, rel, args) in app.exes {
            if let Some(base) = std::env::var_os(var) {
                let path = PathBuf::from(base).join(rel);
                if path.is_file() {
                    return Some(Launch::Exe(path, args));
                }
            }
        }
        None
    };
    // a few file checks; remembered for a minute so painting stays cheap
    let mut g = lock(&CACHE);
    let map = g.get_or_insert_with(HashMap::new);
    if let Some((at, false)) = map.get(app.key) {
        if at.elapsed() < Duration::from_secs(60) {
            return None;
        }
    }
    let l = find();
    map.insert(app.key, (Instant::now(), l.is_some()));
    l
}

fn launch(app: &'static App, act: &Act) {
    match installed(app) {
        Some(Launch::Pkg(id)) => {
            let _ = std::process::Command::new("explorer.exe").arg(format!("shell:AppsFolder\\{id}")).spawn();
        }
        Some(Launch::Exe(path, args)) => {
            let _ = std::process::Command::new(path).args(args).spawn();
        }
        None => act.open(app.web),
    }
}

/// The app's mark: its real icon when Windows gave us one, else its colour with a glyph.
fn mark(cx: &mut Cx, app: &App, x: f32, y: f32, s: f32) {
    if let Some(icon) = known_icon(app.key) {
        if let Some(bmp) = cx.image(&icon) {
            cx.draw_image(&bmp, r(x, y, s, s), s * 0.22);
            return;
        }
    }
    cx.fill(r(x, y, s, s), s * 0.26, app.color);
    if app.key == "spotify" {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><g fill="none" stroke="#000" stroke-width="2.1" stroke-linecap="round"><path d="M6.2 9.4c4-1.2 8.3-.8 11.8 1.2"/><path d="M7 12.9c3.3-.9 6.8-.5 9.6 1.1"/><path d="M7.8 16.2c2.5-.6 5.1-.3 7.2.9"/></g></svg>"##;
        cx.svg(svg, r(x, y, s, s));
        return;
    }
    let ink = if app.key == "snapchat" { (0, 0, 0, 0.9) } else { WHITE };
    cx.text(app.glyph, r(x, y, s, s), s * 0.52, 750, Al::Center, ink);
}

/// Icons Windows handed us with notifications, kept per app.
fn icons() -> &'static Mutex<HashMap<String, String>> {
    static M: std::sync::OnceLock<Mutex<HashMap<String, String>>> = std::sync::OnceLock::new();
    M.get_or_init(|| Mutex::new(HashMap::new()))
}
fn known_icon(key: &str) -> Option<String> {
    lock(icons()).get(key).cloned()
}

/// "1.2M", "48k", "312"
fn tok(n: u64) -> String {
    let f = n as f64;
    if f >= 1e9 {
        format!("{:.1}B", f / 1e9)
    } else if f >= 1e6 {
        format!("{:.1}M", f / 1e6)
    } else if f >= 1e4 {
        format!("{:.0}k", f / 1e3)
    } else if f >= 1e3 {
        format!("{:.1}k", f / 1e3)
    } else {
        format!("{n}")
    }
}

/// A subtle wash of the app's colour over the glass.
fn wash(cx: &Cx, col: Col) {
    cx.fill_v(r(-PADX, -PADY, cx.w + 2.0 * PADX, cx.h + 2.0 * PADY), 0.0, alpha(col, 0.20), alpha(col, 0.02));
}
const PADX: f32 = 16.0;
const PADY: f32 = 14.0;

// ———————————————————————————— Spotify ————————————————————————————

const OPEN: u32 = 1;
const PREV: u32 = 2;
const PLAY: u32 = 3;
const NEXT: u32 = 4;
const VOLUME: u32 = 6;
const APP_BASE: u32 = 100;

struct Spotify {
    optimistic: Option<(bool, Instant)>,
}

struct Song {
    title: String,
    artist: String,
    art: String,
    playing: bool,
    pos: f32,
    dur: f32,
}

impl Spotify {
    fn song(&mut self, cx: &Cx) -> Option<Song> {
        if cx.preview {
            return Some(Song { title: "Golden Hour Drive".into(), artist: "Neon Coast".into(), art: String::new(), playing: true, pos: 84_000.0, dur: 212_000.0 });
        }
        // Spotify's own session, even while something else is the one Windows shows
        let (m, pos) = spotify_now()?;
        let m = &m;
        if m.title.trim().is_empty() {
            return None;
        }
        let mut playing = m.playing;
        if let Some((p, until)) = self.optimistic {
            if Instant::now() > until || p == m.playing {
                self.optimistic = None;
            } else {
                playing = p;
            }
        }
        let dur = m.duration_ms.unwrap_or(0).max(0) as f32;
        let pos = if dur > 0.0 { pos.min(dur) } else { pos };
        // the cover comes with the main read, when that is Spotify too
        let art = cx.data.media.as_ref().filter(|x| x.title == m.title && x.app.as_deref().unwrap_or("").to_lowercase().contains("spotify")).and_then(|x| x.artwork.clone()).unwrap_or_default();
        Some(Song { title: m.title.trim().into(), artist: m.artist.clone().unwrap_or_default(), art, playing, pos, dur })
    }
}

/// Spotify's own media session: (when read, reading, (read at, info)). Re-read every 2 s while shown.
static SPOT: Mutex<(Option<Instant>, bool, Option<(Instant, crate::system_control::MediaSessionInfo)>)> = Mutex::new((None, false, None));

/// What Spotify itself is playing (None: Spotify isn't running or has no session), with
/// the position (ms) advanced since the read.
fn spotify_now() -> Option<(crate::system_control::MediaSessionInfo, f32)> {
    let mut g = lock(&SPOT);
    let stale = g.0.map(|t| t.elapsed() > Duration::from_secs(2)).unwrap_or(true);
    if stale && !g.1 {
        g.1 = true;
        std::thread::spawn(|| {
            let m = crate::media_native::fetch_for("spotify");
            let changed = lock(&SPOT).2.as_ref().map(|(_, o)| (o.title.clone(), o.playing)) != m.as_ref().map(|n| (n.title.clone(), n.playing));
            *lock(&SPOT) = (Some(Instant::now()), false, m.map(|m| (Instant::now(), m)));
            if changed {
                crate::native_desk::wake();
            }
        });
    }
    let (at, m) = g.2.as_ref()?;
    let mut pos = m.position_ms.unwrap_or(0).max(0) as f32;
    if m.playing {
        pos += at.elapsed().as_millis() as f32;
    }
    Some((m.clone(), pos))
}

fn cover(cx: &mut Cx, src: &str, area: D2D_RECT_F) {
    let radius = 8.0;
    if let Some(bmp) = cx.image(src) {
        cx.draw_image(&bmp, area, radius);
        return;
    }
    cx.fill_v(area, radius, (40, 160, 90, 1.0), (14, 60, 36, 1.0));
    let s = (area.right - area.left).min(area.bottom - area.top) * 0.5;
    let (mx, my) = ((area.left + area.right) / 2.0, (area.top + area.bottom) / 2.0);
    cx.icon("music", mx - s / 2.0, my - s / 2.0, s, (255, 255, 255, 0.85));
}

/// Play, pause, next and previous, centred on (x, y).
fn glyph(cx: &mut Cx, name: &str, x: f32, y: f32, size: f32, col: Col) {
    let two = "M3 6.6c0-.8.9-1.3 1.6-.8l7.4 5.4c.6.4.6 1.2 0 1.6l-7.4 5.4c-.7.5-1.6 0-1.6-.8z M12 6.6c0-.8.9-1.3 1.6-.8l7.4 5.4c.6.4.6 1.2 0 1.6l-7.4 5.4c-.7.5-1.6 0-1.6-.8z";
    let body = match name {
        "play" => r#"<path d="M7.5 4.8c0-.9 1-1.4 1.7-.9l10.3 6.9c.7.5.7 1.5 0 2l-10.3 6.9c-.7.5-1.7 0-1.7-.9z"/>"#.to_string(),
        "pause" => r#"<rect x="6" y="4.5" width="4.2" height="15" rx="1.3"/><rect x="13.8" y="4.5" width="4.2" height="15" rx="1.3"/>"#.to_string(),
        "next" => format!(r#"<path d="{two}"/>"#),
        _ => format!(r#"<g transform="translate(24 0) scale(-1 1)"><path d="{two}"/></g>"#),
    };
    let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><g fill="rgb({},{},{})" fill-opacity="{:.2}">{body}</g></svg>"#, col.0, col.1, col.2, col.3);
    cx.svg(&svg, r(x - size / 2.0, y - size / 2.0, size, size));
}

fn controls(cx: &mut Cx, playing: bool, cxm: f32, cy: f32, rad: f32) {
    let gap = rad * 2.6;
    for (id, name, x) in [(PREV, "prev", cxm - gap), (NEXT, "next", cxm + gap)] {
        let area = r(x - rad * 0.9, cy - rad * 0.9, rad * 1.8, rad * 1.8);
        if cx.hit(id, area) {
            cx.circle(x, cy, rad * 0.9, (255, 255, 255, 0.12));
        }
        glyph(cx, name, x, cy, rad * 0.95, WHITE);
    }
    let area = r(cxm - rad, cy - rad, rad * 2.0, rad * 2.0);
    let hover = cx.hit(PLAY, area);
    cx.circle(cxm, cy, rad * if cx.is_pressed(PLAY) { 0.92 } else { 1.0 }, if hover { (60, 230, 120, 1.0) } else { SPOTIFY.color });
    glyph(cx, if playing { "pause" } else { "play" }, cxm, cy, rad * 0.95, (0, 0, 0, 0.92));
}

impl Widget for Spotify {
    fn paint(&mut self, cx: &mut Cx) {
        wash(cx, SPOTIFY.color);
        let song = self.song(cx);
        let (w, h) = (cx.w, cx.h);
        let ms = 18.0;
        // the Spotify mark, top right, opens the app
        let hot = cx.hit(OPEN, r(w - ms - 4.0, -2.0, ms + 6.0, ms + 4.0));
        if hot {
            cx.fill(r(w - ms - 3.0, -2.0, ms + 4.0, ms + 4.0), 6.0, (255, 255, 255, 0.14));
        }
        mark(cx, &SPOTIFY, w - ms - 1.0, 0.0, ms);
        // scrolling anywhere over it changes the volume (registered after the buttons below)
        let Some(s) = song else {
            let small = cx.small();
            cx.text("SPOTIFY", r(0.0, 0.0, w - ms - 6.0, 16.0), 11.0, 650, Al::Left, alpha(WHITE, 0.7));
            let big = if small { 15.0 } else { 18.0 };
            cx.text("Not playing", r(0.0, 24.0, w, big * 1.4), big, 650, Al::Left, WHITE);
            let note = "Play something in Spotify";
            cx.text(note, r(0.0, 24.0 + big * 1.4, w, 16.0), 12.0, 450, Al::Left, DIM);
            let bw = if small { w } else { 130.0 };
            cx.button(OPEN, r(0.0, h - 28.0, bw, 28.0), "Open Spotify", false);
            return;
        };
        let progress = if s.dur > 0.0 { s.pos / s.dur } else { 0.0 };
        if cx.small() {
            let a = (h * 0.42).min(48.0);
            cover(cx, &s.art, r(0.0, 0.0, a, a));
            cx.text(&s.title, r(0.0, a + 4.0, w, 17.0), 13.0, 650, Al::Left, WHITE);
            cx.text(&s.artist, r(0.0, a + 20.0, w - 34.0, 15.0), 11.5, 450, Al::Left, DIM);
            let rad = 13.0;
            let area = r(w - rad * 2.0, h - rad * 2.0, rad * 2.0, rad * 2.0);
            let hover = cx.hit(PLAY, area);
            cx.circle(w - rad, h - rad, rad, if hover { (60, 230, 120, 1.0) } else { SPOTIFY.color });
            glyph(cx, if s.playing { "pause" } else { "play" }, w - rad, h - rad, 13.0, (0, 0, 0, 0.92));
            cx.bar(r(0.0, h - 3.0, w - rad * 2.0 - 8.0, 3.0), progress, WHITE, (255, 255, 255, 0.18));
            return;
        }
        let a = if cx.tall() { (h * 0.62).min(w * 0.45) } else { h };
        cover(cx, &s.art, r(0.0, 0.0, a, a));
        let x = a + 14.0;
        let tw = w - x;
        let ts = if cx.tall() { 19.0 } else { 16.0 };
        cx.text(&s.title, r(x, 18.0, tw, ts * 1.35), ts, 700, Al::Left, WHITE);
        cx.text(&s.artist, r(x, 18.0 + ts * 1.35, tw, 17.0), 12.5, 450, Al::Left, DIM);
        let by = if cx.tall() { a - 10.0 } else { h - 42.0 };
        cx.bar(r(x, by, tw, 4.0), progress, WHITE, (255, 255, 255, 0.18));
        if s.dur > 0.0 {
            cx.text(&mmss(s.pos), r(x, by + 5.0, 60.0, 13.0), 10.0, 500, Al::Left, FAINT);
            cx.text(&format!("-{}", mmss(s.dur - s.pos)), r(x, by + 5.0, tw, 13.0), 10.0, 500, Al::Right, FAINT);
        }
        let cy = if cx.tall() { a + (h - a) / 2.0 + 4.0 } else { h - 14.0 };
        let cxm = if cx.tall() { w * 0.38 } else { x + tw / 2.0 };
        controls(cx, s.playing, cxm, cy, 14.0);
        if cx.tall() {
            // the system volume, beside the controls
            if let Some((v, muted)) = cx.data.volume {
                let vx = w * 0.66;
                cx.icon(if muted { "mute" } else { "volume" }, vx, cy - 7.0, 14.0, DIM);
                cx.bar(r(vx + 20.0, cy - 2.0, w - vx - 20.0, 4.0), if muted { 0.0 } else { v }, WHITE, (255, 255, 255, 0.18));
            }
        }
        cx.hit(VOLUME, r(0.0, 0.0, w, h));
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        if let Ev::Wheel(_, d) = ev {
            std::thread::spawn(move || {
                let _ = crate::system_control::adjust_master_volume(if d > 0.0 { 0.04 } else { -0.04 });
                crate::native_desk::wake();
            });
            return;
        }
        let Ev::Click(id) = ev else { return };
        let action = match id {
            OPEN => return launch(&SPOTIFY, act),
            PREV => "prev",
            PLAY => {
                let playing = spotify_now().map(|(m, _)| m.playing).unwrap_or(false);
                self.optimistic = Some((!playing, Instant::now() + Duration::from_secs(3)));
                "toggle"
            }
            NEXT => "next",
            _ => return,
        };
        std::thread::spawn(move || {
            let _ = crate::media_native::transport_for("spotify", action);
            *lock(&SPOT) = (None, false, None); // read again right away
            crate::native_desk::wake();
        });
    }
    fn interval_ms(&self) -> u32 {
        1000
    }
}

// ———————————————————————————— Claude Code usage ————————————————————————————

#[derive(Clone, Copy, Default)]
struct Tot {
    inp: u64,
    out: u64,
    cache_read: u64,
    cache_write: u64,
    msgs: u32,
}
impl Tot {
    fn add(&mut self, u: &Use) {
        self.inp += u.inp;
        self.out += u.out;
        self.cache_read += u.cr;
        self.cache_write += u.cw;
        self.msgs += 1;
    }
    fn total(&self) -> u64 {
        self.inp + self.out + self.cache_read + self.cache_write
    }
}

#[derive(Clone, Copy)]
struct Use {
    ts: i64,
    inp: u64,
    out: u64,
    cr: u64,
    cw: u64,
    /// 0 Opus, 1 Sonnet, 2 Haiku, 3 other
    model: u8,
    /// Index into the project names (the folder Claude Code ran in).
    project: u16,
}

#[derive(Clone, Default)]
struct Summary {
    today: Tot,
    /// Oldest first; the last one is today.
    days: [Tot; 7],
    /// The 5-hour window the latest use falls in: (start, tokens) while it lasts.
    block: Option<(i64, Tot)>,
    /// Output tokens per model family over 7 days.
    models: [u64; 4],
    /// Claude Code sessions writing to their log in the last 2 minutes.
    active: u32,
    /// Today's tokens by project folder, most first.
    projects: Vec<(String, u64)>,
}

#[derive(Default)]
struct ClaudeState {
    /// Bytes read so far, per log file.
    files: HashMap<PathBuf, u64>,
    /// Message ids already counted (forked sessions copy earlier replies into new files).
    seen: std::collections::HashSet<u64>,
    /// Project folder names, indexed by `Use::project`.
    projects: Vec<String>,
    entries: Vec<Use>,
    summary: Option<Summary>,
    last: Option<Instant>,
    busy: bool,
}

static CLAUDE: Mutex<Option<ClaudeState>> = Mutex::new(None);

/// The usage summary (None until the first read is done). Starts a read if the last is old.
fn claude_summary() -> Option<Summary> {
    let mut g = lock(&CLAUDE);
    let st = g.get_or_insert_with(ClaudeState::default);
    let stale = st.last.map(|t| t.elapsed() > Duration::from_secs(60)).unwrap_or(true);
    if stale && !st.busy {
        st.busy = true;
        std::thread::spawn(|| {
            background_priority();
            // take the state out so painting never waits on the read
            let (mut files, mut seen, mut projects, mut entries) = {
                let mut g = lock(&CLAUDE);
                let st = g.get_or_insert_with(ClaudeState::default);
                (std::mem::take(&mut st.files), std::mem::take(&mut st.seen), std::mem::take(&mut st.projects), std::mem::take(&mut st.entries))
            };
            // After a restart, pick up where the last run stopped instead of reading
            // gigabytes of logs again.
            if files.is_empty() {
                load_usage_cache(&mut files, &mut seen, &mut projects, &mut entries);
            }
            let before: u64 = files.values().sum();
            let active = scan_claude(&mut files, &mut seen, &mut projects, &mut entries);
            if files.values().sum::<u64>() != before {
                save_usage_cache(&files, &seen, &projects, &entries);
            }
            let mut sum = summarize(&entries, &projects);
            sum.active = active;
            {
                let mut g = lock(&CLAUDE);
                let st = g.get_or_insert_with(ClaudeState::default);
                st.files = files;
                st.seen = seen;
                st.projects = projects;
                st.entries = entries;
                st.summary = Some(sum);
                st.last = Some(Instant::now());
                st.busy = false;
            }
            crate::native_desk::wake();
        });
    }
    st.summary.clone()
}

/// Where the usage reader keeps its place between runs.
fn usage_cache_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("com.widgetdesktop.app").join("claude_usage.bin"))
}

const USAGE_CACHE_V: u32 = 1;

fn save_usage_cache(files: &HashMap<PathBuf, u64>, seen: &std::collections::HashSet<u64>, projects: &[String], entries: &[Use]) {
    let Some(path) = usage_cache_path() else { return };
    let mut b: Vec<u8> = Vec::with_capacity(64 + entries.len() * 43 + seen.len() * 8);
    let w32 = |b: &mut Vec<u8>, v: u32| b.extend_from_slice(&v.to_le_bytes());
    let w64 = |b: &mut Vec<u8>, v: u64| b.extend_from_slice(&v.to_le_bytes());
    b.extend_from_slice(b"LCU1");
    w32(&mut b, USAGE_CACHE_V);
    w32(&mut b, files.len() as u32);
    for (p, off) in files {
        let s = p.to_string_lossy();
        w32(&mut b, s.len() as u32);
        b.extend_from_slice(s.as_bytes());
        w64(&mut b, *off);
    }
    w32(&mut b, seen.len() as u32);
    for k in seen {
        w64(&mut b, *k);
    }
    w32(&mut b, projects.len() as u32);
    for p in projects {
        w32(&mut b, p.len() as u32);
        b.extend_from_slice(p.as_bytes());
    }
    w32(&mut b, entries.len() as u32);
    for u in entries {
        w64(&mut b, u.ts as u64);
        w64(&mut b, u.inp);
        w64(&mut b, u.out);
        w64(&mut b, u.cr);
        w64(&mut b, u.cw);
        b.push(u.model);
        b.extend_from_slice(&u.project.to_le_bytes());
    }
    let tmp = path.with_extension("tmp");
    if std::fs::write(&tmp, &b).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

fn load_usage_cache(files: &mut HashMap<PathBuf, u64>, seen: &mut std::collections::HashSet<u64>, projects: &mut Vec<String>, entries: &mut Vec<Use>) {
    let Some(path) = usage_cache_path() else { return };
    let Ok(b) = std::fs::read(&path) else { return };
    struct R<'a>(&'a [u8], usize);
    impl R<'_> {
        fn take(&mut self, n: usize) -> Option<&[u8]> {
            let s = self.0.get(self.1..self.1 + n)?;
            self.1 += n;
            Some(s)
        }
        fn u32(&mut self) -> Option<u32> {
            Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
        }
        fn u64(&mut self) -> Option<u64> {
            Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
        }
        fn str(&mut self) -> Option<String> {
            let n = self.u32()? as usize;
            Some(String::from_utf8_lossy(self.take(n)?).into_owned())
        }
    }
    let read = || -> Option<(HashMap<PathBuf, u64>, std::collections::HashSet<u64>, Vec<String>, Vec<Use>)> {
        let mut r = R(&b, 0);
        if r.take(4)? != b"LCU1" || r.u32()? != USAGE_CACHE_V {
            return None;
        }
        let mut f = HashMap::new();
        for _ in 0..r.u32()? {
            let p = r.str()?;
            f.insert(PathBuf::from(p), r.u64()?);
        }
        let mut s = std::collections::HashSet::new();
        for _ in 0..r.u32()? {
            s.insert(r.u64()?);
        }
        let mut pr = Vec::new();
        for _ in 0..r.u32()? {
            pr.push(r.str()?);
        }
        let mut e = Vec::new();
        for _ in 0..r.u32()? {
            let ts = r.u64()? as i64;
            let (inp, out, cr, cw) = (r.u64()?, r.u64()?, r.u64()?, r.u64()?);
            let model = r.take(1)?[0];
            let project = u16::from_le_bytes(r.take(2)?.try_into().ok()?);
            e.push(Use { ts, inp, out, cr, cw, model, project });
        }
        Some((f, s, pr, e))
    };
    if let Some((f, s, pr, e)) = read() {
        *files = f;
        *seen = s;
        *projects = pr;
        *entries = e;
    }
}

/// Reads what's new in the logs; returns how many sessions are running (log written < 2 min ago).
fn scan_claude(files: &mut HashMap<PathBuf, u64>, seen: &mut std::collections::HashSet<u64>, projects: &mut Vec<String>, entries: &mut Vec<Use>) -> u32 {
    let root = home().join(".claude").join("projects");
    let since = std::time::SystemTime::now() - Duration::from_secs(8 * 86400);
    let mut list = Vec::new();
    collect_jsonl(&root, 0, since, &mut list);
    let mut buf = Vec::with_capacity(64 * 1024);
    let mut saved_at = Instant::now();
    let recent = std::time::SystemTime::now() - Duration::from_secs(120);
    let active = list.iter().filter(|(p, _, m)| *m >= recent && !p.components().any(|c| c.as_os_str() == "subagents")).count() as u32;
    // forget logs that aged out (or were deleted), so the saved place stays small
    {
        let listed: std::collections::HashSet<&PathBuf> = list.iter().map(|(p, _, _)| p).collect();
        files.retain(|p, _| listed.contains(p));
    }
    for (path, len, _) in list {
        let off = files.entry(path.clone()).or_insert(0);
        if len < *off {
            *off = 0;
        }
        if len == *off {
            continue;
        }
        let Ok(mut f) = std::fs::File::open(&path) else { continue };
        if f.seek(SeekFrom::Start(*off)).is_err() {
            continue;
        }
        let mut rd = std::io::BufReader::with_capacity(256 * 1024, f);
        loop {
            buf.clear();
            let n = match rd.read_until(b'\n', &mut buf) {
                Ok(n) => n,
                Err(_) => break,
            };
            if n == 0 || buf.last() != Some(&b'\n') {
                break; // the line still being written: read it next time
            }
            *off += n as u64;
            if let Some(u) = parse_use(&buf, seen, projects) {
                entries.push(u);
            }
        }
        if buf.capacity() > 4 * 1024 * 1024 {
            buf = Vec::with_capacity(64 * 1024);
        }
        // a long first read keeps its progress, so a restart never starts it over
        if saved_at.elapsed() > Duration::from_secs(20) {
            save_usage_cache(files, seen, projects, entries);
            saved_at = Instant::now();
        }
    }
    let cut = chrono::Utc::now().timestamp() - 8 * 86400;
    entries.retain(|u| u.ts >= cut);
    entries.sort_by_key(|u| u.ts);
    active
}

fn collect_jsonl(dir: &Path, depth: u32, since: std::time::SystemTime, out: &mut Vec<(PathBuf, u64, std::time::SystemTime)>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let Ok(meta) = e.metadata() else { continue };
        let p = e.path();
        if meta.is_dir() {
            if depth < 3 {
                collect_jsonl(&p, depth + 1, since, out);
            }
        } else if p.extension().is_some_and(|x| x == "jsonl") {
            if let Ok(m) = meta.modified() {
                if m >= since {
                    out.push((p, meta.len(), m));
                }
            }
        }
    }
}

/// One assistant reply's usage from a log line. Each reply is logged once per content block
/// with the same usage, and forked sessions copy old replies, so a message id counts once.
fn parse_use(line: &[u8], seen: &mut std::collections::HashSet<u64>, projects: &mut Vec<String>) -> Option<Use> {
    let s = std::str::from_utf8(line).ok()?;
    if !s.contains("\"output_tokens\"") || !s.contains("\"type\":\"assistant\"") {
        return None;
    }
    let id = between(s, "\"id\":\"msg_", "\"")?;
    let key = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        id.hash(&mut h);
        h.finish()
    };
    if !seen.insert(key) {
        return None;
    }
    let model = between(s, "\"model\":\"", "\"").unwrap_or("");
    if model.starts_with('<') {
        return None; // "<synthetic>"
    }
    let ts_at = s.rfind("\"timestamp\":\"")? + 13;
    let ts_str = &s[ts_at..ts_at + s[ts_at..].find('"')?];
    let ts = chrono::DateTime::parse_from_rfc3339(ts_str).ok()?.timestamp();
    let u_at = s.find("\"usage\":{")? + 8;
    let mut depth = 0;
    let mut end = None;
    for (i, ch) in s[u_at..].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    end = Some(u_at + i + 1);
                    break;
                }
            }
            _ => {}
        }
    }
    let v: Value = serde_json::from_str(&s[u_at..end?]).ok()?;
    let n = |k: &str| v.get(k).and_then(|x| x.as_u64()).unwrap_or(0);
    let m = model.to_lowercase();
    let fam = if m.contains("opus") { 0 } else if m.contains("sonnet") { 1 } else if m.contains("haiku") { 2 } else { 3 };
    // the folder it ran in ("C:\\Users\\…\\widget_desktop" in the JSON) → "widget_desktop"
    let cwd = between(s, "\"cwd\":\"", "\"").unwrap_or("");
    let name = cwd.rsplit(['\\', '/']).find(|p| !p.is_empty()).unwrap_or("Other");
    let project = match projects.iter().position(|p| p == name) {
        Some(i) => i,
        None => {
            projects.push(name.to_string());
            projects.len() - 1
        }
    }
    .min(u16::MAX as usize) as u16;
    Some(Use { ts, inp: n("input_tokens"), out: n("output_tokens"), cr: n("cache_read_input_tokens"), cw: n("cache_creation_input_tokens"), model: fam, project })
}

fn between<'a>(s: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let a = s.find(start)? + start.len();
    let b = s[a..].find(end)?;
    Some(&s[a..a + b])
}

fn summarize(entries: &[Use], projects: &[String]) -> Summary {
    use chrono::{Local, TimeZone};
    let mut sum = Summary::default();
    let today = Local::now().date_naive();
    let mut block: Option<(i64, Tot)> = None;
    for u in entries {
        let Some(dt) = Local.timestamp_opt(u.ts, 0).single() else { continue };
        let ago = (today - dt.date_naive()).num_days();
        if (0..7).contains(&ago) {
            sum.days[6 - ago as usize].add(u);
            sum.models[u.model as usize] += u.out;
        }
        if ago == 0 {
            let name = projects.get(u.project as usize).map(String::as_str).unwrap_or("Other");
            match sum.projects.iter_mut().find(|p| p.0 == name) {
                Some(p) => p.1 += u.inp + u.out + u.cr + u.cw,
                None => sum.projects.push((name.to_string(), u.inp + u.out + u.cr + u.cw)),
            }
        }
        match &mut block {
            Some((start, t)) if u.ts < *start + 5 * 3600 => t.add(u),
            _ => {
                let mut t = Tot::default();
                t.add(u);
                block = Some((u.ts, t));
            }
        }
    }
    sum.projects.sort_by(|a, b| b.1.cmp(&a.1));
    sum.today = sum.days[6];
    sum.block = block.filter(|(start, _)| chrono::Utc::now().timestamp() < start + 5 * 3600);
    sum
}

fn sample_summary() -> Summary {
    let mut s = Summary::default();
    let vals = [3.1, 5.4, 2.2, 6.8, 4.0, 7.5, 4.6];
    for (i, v) in vals.iter().enumerate() {
        let m = (*v * 1e6) as u64;
        s.days[i] = Tot { inp: m / 100, out: m / 40, cache_read: m * 8 / 10, cache_write: m / 7, msgs: (v * 60.0) as u32 };
    }
    s.today = s.days[6];
    s.block = Some((chrono::Utc::now().timestamp() - 2 * 3600 - 900, Tot { inp: 9_000, out: 41_000, cache_read: 1_900_000, cache_write: 260_000, msgs: 96 }));
    s.models = [680_000, 120_000, 30_000, 0];
    s.active = 2;
    s.projects = vec![("widget_desktop".into(), 3_100_000), ("portfolio-site".into(), 1_200_000), ("notes".into(), 300_000)];
    s
}

const CLAUDE_ORANGE: Col = (217, 119, 87, 1.0);

struct ClaudeUsage;

impl Widget for ClaudeUsage {
    fn paint(&mut self, cx: &mut Cx) {
        wash(cx, CLAUDE_ORANGE);
        let (w, h) = (cx.w, cx.h);
        let sum = if cx.preview { Some(sample_summary()) } else { claude_summary() };
        let ms = 18.0;
        if cx.hit(OPEN, r(-2.0, -2.0, ms + 4.0, ms + 4.0)) {
            cx.fill(r(-2.0, -2.0, ms + 4.0, ms + 4.0), 6.0, (255, 255, 255, 0.14));
        }
        mark(cx, &AI_APPS[0], 0.0, 0.0, ms);
        cx.text("CLAUDE CODE", r(ms + 7.0, 0.0, w, ms), 11.0, 650, Al::Left, alpha(WHITE, 0.75));
        let Some(s) = sum else {
            cx.text("Reading usage…", r(0.0, 30.0, w, 20.0), 14.0, 600, Al::Left, WHITE);
            cx.para("From Claude Code's logs on this PC. The first read takes a moment.", r(0.0, 54.0, w, h - 54.0), 11.0, 450, DIM);
            return;
        };
        if s.active > 0 {
            let label = format!("{} running", s.active);
            let lw = cx.text_w(&label, 11.0, 600);
            cx.circle(w - lw - 9.0, ms / 2.0, 3.5, GREEN);
            cx.text(&label, r(0.0, 0.0, w, ms), 11.0, 600, Al::Right, WHITE);
        } else if !cx.small() {
            cx.text("Today", r(0.0, 0.0, w, ms), 11.0, 500, Al::Right, DIM);
        }
        let big = if cx.small() { 26.0 } else { 30.0 };
        let y = 26.0;
        let t = s.today;
        cx.text(&tok(t.total()), r(0.0, y, w, big * 1.2), big, 700, Al::Left, WHITE);
        let tw = cx.text_w(&tok(t.total()), big, 700);
        cx.text("tokens", r(tw + 6.0, y + big * 0.42, 60.0, big * 0.7), 11.5, 500, Al::Left, DIM);
        let line2 = format!("{} out · {} replies", tok(t.out), t.msgs);
        cx.text(&line2, r(0.0, y + big * 1.2, w.min(220.0), 15.0), 11.5, 500, Al::Left, DIM);
        let block_line = match s.block {
            Some((start, bt)) => {
                let left = start + 5 * 3600 - chrono::Utc::now().timestamp();
                format!("5-h window: {} · resets in {}", tok(bt.total()), short_dur(left))
            }
            None => "5-h window: not started".to_string(),
        };
        if cx.small() {
            let short = match s.block {
                Some((start, _)) => format!("Window resets in {}", short_dur(start + 5 * 3600 - chrono::Utc::now().timestamp())),
                None => "No 5-h window open".into(),
            };
            cx.text(&short, r(0.0, h - 15.0, w, 15.0), 10.5, 500, Al::Left, FAINT);
            return;
        }
        // 7-day bars on the right
        let cw = (w * 0.42).min(170.0);
        let cx0 = w - cw;
        let ch_top = 26.0;
        let ch_bot = if cx.tall() { 96.0 } else { h - 20.0 };
        let max = s.days.iter().map(|d| d.total()).max().unwrap_or(1).max(1) as f32;
        let bw = cw / 7.0;
        for (i, d) in s.days.iter().enumerate() {
            let v = d.total() as f32 / max;
            let bh = ((ch_bot - ch_top) * v).max(2.0);
            let col = if i == 6 { CLAUDE_ORANGE } else { alpha(CLAUDE_ORANGE, 0.45) };
            cx.fill(r(cx0 + i as f32 * bw + bw * 0.18, ch_bot - bh, bw * 0.64, bh), 2.5, col);
            let day = (cx.now - chrono::Duration::days(6 - i as i64)).format("%a").to_string();
            cx.text(&day[..1], r(cx0 + i as f32 * bw, ch_bot + 2.0, bw, 13.0), 9.5, 500, Al::Center, FAINT);
        }
        let by = if cx.tall() { 92.0 } else { h - 15.0 };
        cx.text(&block_line, r(0.0, by, cx0 - 8.0, 15.0), 10.5, 500, Al::Left, FAINT);
        if !cx.tall() {
            return;
        }
        // large: today's projects, and output by model
        let mut y = 116.0;
        let top = s.projects.first().map(|p| p.1).unwrap_or(1).max(1) as f32;
        for (name, v) in s.projects.iter().take((((h - 34.0 - y) / 17.0) as usize).max(1)) {
            cx.bar(r(0.0, y + 13.0, w, 2.5), *v as f32 / top, alpha(CLAUDE_ORANGE, 0.8), (255, 255, 255, 0.08));
            cx.text(name, r(0.0, y, w - 60.0, 13.0), 11.0, 550, Al::Left, WHITE);
            cx.text(&tok(*v), r(0.0, y, w, 13.0), 10.5, 500, Al::Right, DIM);
            y += 17.0;
        }
        if s.projects.is_empty() {
            cx.text("No Claude Code work yet today", r(0.0, y, w, 14.0), 11.0, 500, Al::Left, DIM);
        }
        let mt = s.models.iter().sum::<u64>().max(1) as f32;
        let names = ["Opus", "Sonnet", "Haiku", "Other"];
        let mut parts = Vec::new();
        for (i, n) in names.iter().enumerate() {
            if s.models[i] > 0 {
                parts.push(format!("{n} {:.0}%", s.models[i] as f32 * 100.0 / mt));
            }
        }
        let foot = if parts.is_empty() { "Output by model: —".to_string() } else { format!("7-day output: {}", parts.join(" · ")) };
        cx.text(&foot, r(0.0, h - 30.0, w, 14.0), 10.5, 500, Al::Left, DIM);
        cx.text("Claude Code on this PC · claude.ai chats and plan limits aren't stored locally", r(0.0, h - 14.0, w, 14.0), 9.5, 450, Al::Left, FAINT);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        if let Ev::Click(OPEN) = ev {
            launch(&AI_APPS[0], act);
        }
    }
    fn interval_ms(&self) -> u32 {
        5000
    }
}

/// "2h 05m", "14m"
fn short_dur(secs: i64) -> String {
    let s = secs.max(0);
    let (d, h, m) = (s / 86400, (s % 86400) / 3600, (s % 3600) / 60);
    if d > 0 {
        format!("{d}d {h}h")
    } else if h > 0 {
        format!("{h}h {m:02}m")
    } else {
        format!("{m}m")
    }
}

// ———————————————————————————— ChatGPT Codex limits ————————————————————————————

#[derive(Clone)]
struct Limit {
    used: f32,
    window_min: u64,
    resets_at: i64,
}

#[derive(Clone)]
struct CodexInfo {
    primary: Option<Limit>,
    secondary: Option<Limit>,
    plan: String,
    /// When Codex wrote it.
    at: i64,
    /// Tokens and sessions today (from today's session files).
    today_tokens: u64,
    today_sessions: u32,
}

static CODEX: Mutex<(Option<Instant>, bool, Option<Option<CodexInfo>>)> = Mutex::new((None, false, None));

/// The last limit reading (Some(None): Codex has none on this PC). Re-read each minute.
fn codex_info() -> Option<Option<CodexInfo>> {
    let mut g = lock(&CODEX);
    let stale = g.0.map(|t| t.elapsed() > Duration::from_secs(60)).unwrap_or(true);
    if stale && !g.1 {
        g.1 = true;
        std::thread::spawn(|| {
            background_priority();
            let info = read_codex().map(|mut i| {
                let (t, n) = codex_today();
                i.today_tokens = t;
                i.today_sessions = n;
                i
            });
            let mut g = lock(&CODEX);
            *g = (Some(Instant::now()), false, Some(info));
            drop(g);
            crate::native_desk::wake();
        });
    }
    g.2.clone()
}

/// Sub-folders (or files) of `dir`, newest name first.
fn names_desc(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).map(|rd| rd.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    v.sort();
    v.reverse();
    v
}

fn read_codex() -> Option<CodexInfo> {
    let root = home().join(".codex").join("sessions");
    let mut checked = 0;
    for y in names_desc(&root) {
        for m in names_desc(&y) {
            for d in names_desc(&m) {
                let mut files: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(&d)
                    .map(|rd| rd.flatten().filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect())
                    .unwrap_or_default();
                files.sort_by(|a, b| b.0.cmp(&a.0));
                for (_, f) in files {
                    if let Some(info) = codex_from_file(&f) {
                        return Some(info);
                    }
                    checked += 1;
                    if checked >= 12 {
                        return None;
                    }
                }
            }
        }
    }
    None
}

/// The last MB of a file, as text.
fn tail_text(path: &Path) -> Option<String> {
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let tail = len.min(1024 * 1024);
    f.seek(SeekFrom::Start(len - tail)).ok()?;
    let mut buf = Vec::with_capacity(tail as usize);
    f.read_to_end(&mut buf).ok()?;
    Some(String::from_utf8_lossy(&buf).into_owned())
}

/// (tokens, sessions) in today's Codex session folder: each session's last running total.
fn codex_today() -> (u64, u32) {
    let d = chrono::Local::now();
    let dir = home().join(".codex").join("sessions").join(d.format("%Y").to_string()).join(d.format("%m").to_string()).join(d.format("%d").to_string());
    let (mut tokens, mut sessions) = (0, 0);
    for p in names_desc(&dir).into_iter().take(40) {
        let Some(text) = tail_text(&p) else { continue };
        sessions += 1;
        let total = text.lines().rev().filter(|l| l.contains("\"total_token_usage\"")).find_map(|l| {
            let v: Value = serde_json::from_str(l).ok()?;
            v.pointer("/payload/info/total_token_usage/total_tokens")?.as_u64()
        });
        tokens += total.unwrap_or(0);
    }
    (tokens, sessions)
}

fn codex_from_file(path: &Path) -> Option<CodexInfo> {
    let text = tail_text(path)?;
    for line in text.lines().rev() {
        if !line.contains("\"rate_limits\"") || !line.contains("\"token_count\"") {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        let rl = v.pointer("/payload/rate_limits")?;
        let lim = |k: &str| -> Option<Limit> {
            let l = rl.get(k)?;
            Some(Limit { used: l.get("used_percent")?.as_f64()? as f32, window_min: l.get("window_minutes").and_then(|x| x.as_u64()).unwrap_or(0), resets_at: l.get("resets_at").and_then(|x| x.as_i64()).unwrap_or(0) })
        };
        let at = v.get("timestamp").and_then(|t| t.as_str()).and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok()).map(|t| t.timestamp()).unwrap_or(0);
        let plan = rl.get("plan_type").and_then(|p| p.as_str()).unwrap_or("").to_string();
        return Some(CodexInfo { primary: lim("primary"), secondary: lim("secondary"), plan, at, today_tokens: 0, today_sessions: 0 });
    }
    None
}

fn window_name(min: u64) -> String {
    match min {
        300 => "5-hour".into(),
        10080 => "Weekly".into(),
        43200 => "Monthly".into(),
        0 => "Usage".into(),
        m if m % 1440 == 0 => format!("{}-day", m / 1440),
        m => format!("{}-hour", m / 60),
    }
}

struct CodexUsage;

impl Widget for CodexUsage {
    fn paint(&mut self, cx: &mut Cx) {
        let app = &AI_APPS[1];
        wash(cx, app.color);
        let (w, h) = (cx.w, cx.h);
        let now = chrono::Utc::now().timestamp();
        let info = if cx.preview {
            Some(Some(CodexInfo { primary: Some(Limit { used: 62.0, window_min: 300, resets_at: now + 2 * 3600 + 1200 }), secondary: Some(Limit { used: 31.0, window_min: 10080, resets_at: now + 3 * 86400 }), plan: "plus".into(), at: now - 600, today_tokens: 1_840_000, today_sessions: 3 }))
        } else {
            codex_info()
        };
        let ms = 18.0;
        if cx.hit(OPEN, r(-2.0, -2.0, ms + 4.0, ms + 4.0)) {
            cx.fill(r(-2.0, -2.0, ms + 4.0, ms + 4.0), 6.0, (255, 255, 255, 0.14));
        }
        mark(cx, app, 0.0, 0.0, ms);
        cx.text("CODEX LIMIT", r(ms + 7.0, 0.0, w, ms), 11.0, 650, Al::Left, alpha(WHITE, 0.75));
        let info = match info {
            None => {
                cx.text("Reading…", r(0.0, 30.0, w, 20.0), 14.0, 600, Al::Left, WHITE);
                return;
            }
            Some(None) => {
                cx.text("No Codex usage yet", r(0.0, 28.0, w, 20.0), 14.0, 650, Al::Left, WHITE);
                cx.para("Limits show after you use Codex in the ChatGPT app or CLI. ChatGPT chat usage isn't stored on this PC.", r(0.0, 50.0, w, h - 50.0), 11.0, 450, DIM);
                return;
            }
            Some(Some(i)) => i,
        };
        if !info.plan.is_empty() && !cx.small() {
            let mut p = info.plan.clone();
            if let Some(f) = p.get_mut(0..1) {
                f.make_ascii_uppercase();
            }
            cx.text(&format!("{p} plan"), r(0.0, 0.0, w, ms), 11.0, 500, Al::Right, DIM);
        }
        let rows: Vec<&Limit> = info.primary.iter().chain(info.secondary.iter()).collect();
        if rows.is_empty() {
            cx.text("No limit reported", r(0.0, 30.0, w, 20.0), 14.0, 600, Al::Left, WHITE);
            return;
        }
        let ago = short_dur(now - info.at);
        if cx.small() {
            let l = rows[0];
            let reset = l.resets_at > 0 && l.resets_at <= now;
            let used = if reset { 0.0 } else { l.used };
            let rad = (h - 34.0).min(w * 0.5) / 2.0 - 2.0;
            let (rx, ry) = (rad + 4.0, 26.0 + rad + 2.0);
            let col = if used >= 90.0 { RED } else if used >= 70.0 { ORANGE } else { app.color };
            cx.ring(rx, ry, rad, 6.0, used / 100.0, col, (255, 255, 255, 0.14));
            cx.text(&pct(used), r(rx - rad, ry - 9.0, rad * 2.0, 18.0), 14.0, 700, Al::Center, WHITE);
            let x = rx + rad + 10.0;
            cx.text(&window_name(l.window_min), r(x, ry - 18.0, w - x, 15.0), 12.0, 650, Al::Left, WHITE);
            let sub = if reset { "Reset".to_string() } else { format!("resets {}", short_dur(l.resets_at - now)) };
            cx.text(&sub, r(x, ry - 2.0, w - x, 14.0), 10.5, 500, Al::Left, DIM);
            cx.text(&format!("as of {ago} ago"), r(x, ry + 12.0, w - x, 14.0), 10.0, 450, Al::Left, FAINT);
            return;
        }
        let mut y = 28.0;
        let row_h = ((h - 46.0) / rows.len() as f32).min(40.0);
        for l in rows {
            let reset = l.resets_at > 0 && l.resets_at <= now;
            let used = if reset { 0.0 } else { l.used };
            let col = if used >= 90.0 { RED } else if used >= 70.0 { ORANGE } else { app.color };
            cx.text(&format!("{} · {} used", window_name(l.window_min), pct(used)), r(0.0, y, w, 16.0), 12.5, 650, Al::Left, WHITE);
            let sub = if reset { "reset since".to_string() } else if l.resets_at > 0 { format!("resets in {}", short_dur(l.resets_at - now)) } else { String::new() };
            cx.text(&sub, r(0.0, y, w, 16.0), 11.0, 500, Al::Right, DIM);
            cx.bar(r(0.0, y + 19.0, w, 6.0), used / 100.0, col, (255, 255, 255, 0.14));
            y += row_h;
        }
        let today = if info.today_sessions > 0 { format!("Today {} tokens in {} session{} · ", tok(info.today_tokens), info.today_sessions, if info.today_sessions == 1 { "" } else { "s" }) } else { String::new() };
        cx.text(&format!("{today}read {ago} ago"), r(0.0, h - 14.0, w, 14.0), 10.0, 450, Al::Left, FAINT);
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        if let Ev::Click(OPEN) = ev {
            launch(&AI_APPS[1], act);
        }
    }
    fn interval_ms(&self) -> u32 {
        5000
    }
}

// ———————————————————————————— AI apps (quick launch) ————————————————————————————

struct AiApps {
    /// The keys in the order drawn (installed apps first).
    order: Vec<&'static str>,
}

fn app_grid(cx: &mut Cx, apps: &[&'static App], counts: &dyn Fn(&App) -> u32) {
    let (w, h) = (cx.w, cx.h);
    let n = apps.len().max(1);
    let small = cx.small();
    let cols = if small { 2 } else { n.min(if cx.tall() { 4 } else { 6 }) };
    let rows = n.div_ceil(cols);
    let top = 0.0;
    let cw = w / cols as f32;
    let chh = (h - top) / rows as f32;
    let s = (chh - 18.0).min(cw - 14.0).clamp(18.0, 48.0);
    for (i, app) in apps.iter().enumerate() {
        let (col, row) = ((i % cols) as f32, (i / cols) as f32);
        let cell = r(col * cw, top + row * chh, cw, chh);
        let id = APP_BASE + i as u32;
        let hover = cx.hit(id, cell);
        if hover {
            cx.fill(cell, 10.0, (255, 255, 255, if cx.is_pressed(id) { 0.18 } else { 0.10 }));
        }
        let x = cell.left + (cw - s) / 2.0;
        let y = cell.top + (chh - s - 15.0) / 2.0;
        mark(cx, app, x, y, s);
        let c = counts(app);
        if c > 0 {
            let label = if c > 99 { "99+".to_string() } else { c.to_string() };
            let bw = cx.text_w(&label, 10.0, 700).max(8.0) + 8.0;
            cx.fill(r(x + s - bw * 0.6, y - 4.0, bw, 16.0), 8.0, RED);
            cx.text(&label, r(x + s - bw * 0.6, y - 4.0, bw, 16.0), 10.0, 700, Al::Center, WHITE);
        }
        cx.text(app.name, r(cell.left, y + s + 2.0, cw, 14.0), 10.5, 550, Al::Center, if installed_cached(app) { DIM } else { FAINT });
    }
}

fn installed_cached(app: &'static App) -> bool {
    installed(app).is_some()
}

impl Widget for AiApps {
    fn paint(&mut self, cx: &mut Cx) {
        let mut list: Vec<&'static App> = AI_APPS.iter().collect();
        if !cx.preview {
            list.sort_by_key(|a| installed(a).is_none());
        }
        list.truncate(if cx.small() { 4 } else { 6 });
        self.order = list.iter().map(|a| a.key).collect();
        let snap = if cx.preview { None } else { notifications() };
        app_grid(cx, &list, &|a| snap.as_ref().map(|s| app_msgs(s, a).count()).unwrap_or(0));
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        if let Ev::Click(id) = ev {
            let key = id.checked_sub(APP_BASE).and_then(|i| self.order.get(i as usize)).copied();
            if let Some(app) = key.and_then(|k| AI_APPS.iter().find(|a| a.key == k)) {
                launch(app, act);
            }
        }
    }
    fn interval_ms(&self) -> u32 {
        10_000
    }
}

// ———————————————————————————— Messaging (Windows notifications) ————————————————————————————

static NOTIF: Mutex<(Option<Instant>, bool, Option<SystemNotificationsSnapshot>)> = Mutex::new((None, false, None));

fn store_notifications(snap: SystemNotificationsSnapshot) {
    {
        let mut ic = lock(icons());
        for b in &snap.badges {
            if let Some(icon) = &b.icon {
                for app in CHAT_APPS.iter().chain(AI_APPS.iter()).chain(std::iter::once(&SPOTIFY)) {
                    if matches(app, b) {
                        ic.insert(app.key.to_string(), icon.clone());
                    }
                }
            }
        }
    }
    note_last_seen(&snap);
    offer_reply(&snap);
    *lock(&NOTIF) = (Some(Instant::now()), false, Some(snap));
    crate::native_desk::wake();
}

/// Chat chips the bar has drawn lately (they ask for their value every few seconds).
static IN_BAR: Mutex<Option<HashMap<&'static str, Instant>>> = Mutex::new(None);
/// The newest notification id seen per chat app (None until its first read).
static NEWEST: Mutex<Option<HashMap<&'static str, u32>>> = Mutex::new(None);

/// A chat app whose chip is in the bar got a message we hadn't seen: show the reply card.
fn offer_reply(snap: &SystemNotificationsSnapshot) {
    let in_bar: Vec<&'static str> = lock(&IN_BAR)
        .get_or_insert_with(HashMap::new)
        .iter()
        .filter(|(_, t)| t.elapsed() < Duration::from_secs(30))
        .map(|(k, _)| *k)
        .collect();
    let mut newest = lock(&NEWEST);
    // the first read only sets where we are; after it, an app with nothing before starts at 0
    let primed = newest.is_some();
    let newest = newest.get_or_insert_with(HashMap::new);
    let mut fresh: Option<(&'static App, Msg)> = None;
    for app in CHAT_APPS {
        let Some(m) = app_msgs(snap, app).msgs.into_iter().filter(|m| m.id != 0).max_by_key(|m| m.id) else { continue };
        let before = newest.get(app.key).copied().or(primed.then_some(0));
        newest.insert(app.key, m.id.max(before.unwrap_or(0)));
        let new = before.is_some_and(|b| m.id > b);
        if new {
            crate::boot_log::step(&format!("reply: {} new message {} (in bar: {})", app.key, m.id, in_bar.contains(&app.key)));
        }
        if new && in_bar.contains(&app.key) && fresh.as_ref().map_or(true, |(_, f)| m.id > f.id) {
            fresh = Some((app, m));
        }
    }
    if let Some((app, m)) = fresh {
        let who = if m.title.trim().is_empty() { app.name.to_string() } else { m.title.trim().to_string() };
        // Focus: messages wait (the island counts them)
        if crate::island_extras::focus_on() {
            return;
        }
        super::reply::show(super::reply::Note { key: app.key, app: app.name, color: (app.color.0, app.color.1, app.color.2), who, text: m.body, app_id: m.app_id, id: m.id });
    }
}

/// Due for a re-read: every 4 s (the read is a direct Windows call), every minute while
/// Windows hasn't allowed reading notifications.
fn notif_stale(g: &(Option<Instant>, bool, Option<SystemNotificationsSnapshot>)) -> bool {
    if g.1 {
        return false;
    }
    let every = if g.2.as_ref().is_some_and(|s| s.access != "Allowed") { 60 } else { 8 };
    g.0.map(|t| t.elapsed() > Duration::from_secs(every)).unwrap_or(true)
}

/// The last message seen per chat app (sender, unix time), kept after the notification
/// is gone and across restarts (in chat_last.json next to the database).
fn last_seen() -> &'static Mutex<HashMap<String, (String, i64)>> {
    static M: std::sync::OnceLock<Mutex<HashMap<String, (String, i64)>>> = std::sync::OnceLock::new();
    M.get_or_init(|| {
        let map = std::fs::read_to_string(last_seen_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        Mutex::new(map)
    })
}

fn last_seen_path() -> PathBuf {
    std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_default().join("com.widgetdesktop.app").join("chat_last.json")
}

fn note_last_seen(snap: &SystemNotificationsSnapshot) {
    let mut map = lock(last_seen());
    let mut changed = false;
    for app in CHAT_APPS {
        let am = app_msgs(snap, app);
        let Some(m) = am.msgs.first() else { continue };
        let who = if m.title.is_empty() { app.name.to_string() } else { m.title.clone() };
        let t = m.time.unwrap_or_else(|| chrono::Utc::now().timestamp());
        if map.get(app.key).map_or(true, |(w, old)| t > *old || (t == *old && *w != who)) {
            map.insert(app.key.to_string(), (who, t));
            changed = true;
        }
    }
    if changed {
        if let Ok(text) = serde_json::to_string(&*map) {
            let _ = std::fs::write(last_seen_path(), text);
        }
    }
}

/// The notifications waiting in Windows (None until first read). Re-read every few seconds while shown.
fn notifications() -> Option<SystemNotificationsSnapshot> {
    let mut g = lock(&NOTIF);
    if notif_stale(&g) {
        g.1 = true;
        std::thread::spawn(|| store_notifications(crate::system_notifications::notifications_cached(Duration::from_secs(7))));
    }
    g.2.clone()
}

/// Removes notifications from Windows' notification centre, then reads again.
fn clear_notifications(list: Vec<(String, Vec<u32>)>) {
    if list.is_empty() {
        return;
    }
    lock(&NOTIF).1 = true;
    std::thread::spawn(move || {
        for (app_id, ids) in list {
            let _ = crate::system_notifications::clear_system_app_notifications(app_id, ids);
        }
        store_notifications(crate::system_notifications::notifications_cached(Duration::ZERO));
    });
}

fn matches(app: &App, b: &SystemNotificationBadge) -> bool {
    let (n, id) = (b.app_name.to_lowercase(), b.app_id.to_lowercase());
    app.notif.iter().any(|k| n.contains(k) || id.contains(k))
}

#[derive(Clone)]
struct Msg {
    app_id: String,
    id: u32,
    title: String,
    body: String,
    time: Option<i64>,
}

#[derive(Default)]
struct AppMsgs {
    /// Notifications of the app's own (beyond the newest 12 we get the text of).
    extra: u32,
    /// Newest first: its own, plus ones a browser (its web version) or Phone Link showed for it.
    msgs: Vec<Msg>,
    /// What to remove to clear it: (app id, notification ids).
    clear: Vec<(String, Vec<u32>)>,
}

impl AppMsgs {
    fn count(&self) -> u32 {
        self.msgs.len() as u32 + self.extra
    }
}

fn app_msgs(snap: &SystemNotificationsSnapshot, app: &App) -> AppMsgs {
    let mut out = AppMsgs::default();
    for b in &snap.badges {
        let own = matches(app, b);
        let mut ids = Vec::new();
        if own {
            if b.recent.is_empty() {
                out.msgs.push(Msg { app_id: b.app_id.clone(), id: 0, title: b.latest_title.clone().unwrap_or_default(), body: b.latest_body.clone().unwrap_or_default(), time: None });
                out.extra += b.count.saturating_sub(1);
            } else {
                out.extra += b.count.saturating_sub(b.recent.len() as u32);
            }
            ids = b.notification_ids.clone();
        }
        for t in &b.recent {
            let attr = t.attr.as_deref().unwrap_or("").to_lowercase();
            if own || (!attr.is_empty() && app.notif.iter().any(|k| attr.contains(k))) {
                out.msgs.push(Msg { app_id: b.app_id.clone(), id: t.id, title: t.title.clone().unwrap_or_default(), body: t.body.clone().unwrap_or_default(), time: t.time });
                if !own {
                    ids.push(t.id);
                }
            }
        }
        if !ids.is_empty() {
            out.clear.push((b.app_id.clone(), ids));
        }
    }
    out.msgs.sort_by(|a, b| b.time.cmp(&a.time).then(b.id.cmp(&a.id)));
    out
}

/// "now", "5m", "2h", "3d"
fn ago(ts: Option<i64>) -> String {
    let Some(ts) = ts else { return String::new() };
    let s = (chrono::Utc::now().timestamp() - ts).max(0);
    if s < 60 {
        "now".into()
    } else if s < 3600 {
        format!("{}m", s / 60)
    } else if s < 86400 {
        format!("{}h", s / 3600)
    } else {
        format!("{}d", s / 86400)
    }
}

fn sample_snapshot() -> SystemNotificationsSnapshot {
    use crate::system_notifications::RecentToast;
    let now = chrono::Utc::now().timestamp();
    let b = |id: &str, name: &str, msgs: &[(&str, &str, i64)]| SystemNotificationBadge {
        app_id: id.into(),
        app_name: name.into(),
        count: msgs.len() as u32,
        icon: None,
        notification_ids: Vec::new(),
        latest_title: msgs.first().map(|m| m.0.into()),
        latest_body: msgs.first().map(|m| m.1.into()),
        recent: msgs.iter().enumerate().map(|(i, m)| RecentToast { id: 100 - i as u32, title: Some(m.0.into()), body: Some(m.1.into()), attr: None, time: Some(now - m.2) }).collect(),
    };
    SystemNotificationsSnapshot {
        access: "Allowed".into(),
        badges: vec![
            b("whatsapp", "WhatsApp", &[("Maya", "Are we still on for tonight?", 120), ("Family", "Mom: dinner at 8 🍝", 1500), ("Maya", "Sending the address now", 3000)]),
            b("telegram", "Telegram", &[("Study group", "Notes are up in the channel", 900)]),
            b("discord", "Discord", &[("#general", "sam: gg, rematch tomorrow?", 300), ("#clips", "ana posted a clip", 4000)]),
            b("snapchat", "Snapchat", &[("Leo", "sent you a Snap", 2400)]),
        ],
    }
}

fn access_note(snap: &Option<SystemNotificationsSnapshot>) -> Option<&'static str> {
    match snap {
        None => Some("Reading notifications…"),
        Some(s) if s.access != "Allowed" => Some("Windows hasn't allowed reading notifications"),
        _ => None,
    }
}

const CLEAR: u32 = 5;
/// Edit mode: show or hide the message text.
const PREVIEWS: u32 = SETTINGS_IDS + 1;

/// The "message text shown/hidden" switch, drawn while arranging.
fn previews_switch(cx: &mut Cx) -> bool {
    let on = cx.opt_b("previews", true);
    if cx.edit && !cx.preview {
        let label = if on { "Message text: shown" } else { "Message text: hidden" };
        let tw = cx.text_w(label, 11.0, 600) + 20.0;
        let area = r(cx.w - tw, cx.h - 24.0, tw, 24.0);
        cx.button(PREVIEWS, area, label, !on);
    }
    on
}

fn toggle_previews(act: &mut Act) {
    let on = act.opts.get("previews").and_then(|v| v.as_bool()).unwrap_or(true);
    act.set_opt("previews", Value::Bool(!on));
}

/// A small "Clear" pill; returns its width.
fn clear_pill(cx: &mut Cx, right: f32, top: f32) -> f32 {
    let label = "Clear";
    let w = cx.text_w(label, 11.0, 600) + 18.0;
    let area = r(right - w, top, w, 20.0);
    let hover = cx.hit(CLEAR, area);
    cx.fill(area, 10.0, (255, 255, 255, if hover { 0.26 } else { 0.14 }));
    cx.text(label, area, 11.0, 600, Al::Center, WHITE);
    w
}

fn count_badge(cx: &mut Cx, n: u32, x: f32, y: f32, size: f32) {
    let label = if n > 99 { "99+".to_string() } else { n.to_string() };
    let w = (cx.text_w(&label, size * 0.62, 750) + size * 0.5).max(size);
    cx.fill(r(x - w / 2.0, y - size / 2.0, w, size), size / 2.0, RED);
    cx.text(&label, r(x - w / 2.0, y - size / 2.0, w, size), size * 0.62, 750, Al::Center, WHITE);
}

struct ChatApp {
    /// The app picked in the gallery (remembered from painting, for clicks).
    key: &'static str,
    clear: Vec<(String, Vec<u32>)>,
}

impl Widget for ChatApp {
    fn paint(&mut self, cx: &mut Cx) {
        let app = chat_app(cx.style);
        self.key = app.key;
        wash(cx, app.color);
        let (w, h) = (cx.w, cx.h);
        let snap = if cx.preview { Some(sample_snapshot()) } else { notifications() };
        let show_text = previews_switch(cx);
        let am = snap.as_ref().map(|s| app_msgs(s, app)).unwrap_or_default();
        self.clear = am.clear.clone();
        let count = am.count();
        let ms = if cx.small() { 34.0 } else { 38.0 };
        if count > 0 && !cx.small() {
            clear_pill(cx, w, 2.0);
        }
        let hover = cx.hit(OPEN, r(-PADX, -PADY, w + 2.0 * PADX, h + 2.0 * PADY));
        if hover {
            cx.fill(r(-PADX, -PADY, w + 2.0 * PADX, h + 2.0 * PADY), 0.0, (255, 255, 255, 0.05));
        }
        mark(cx, app, 0.0, 0.0, ms);
        if count > 0 {
            count_badge(cx, count, ms - 2.0, 2.0, 18.0);
        }
        let status = if let Some(n) = access_note(&snap) {
            n.to_string()
        } else if count == 0 {
            "No new notifications".into()
        } else {
            format!("{count} new notification{}", if count == 1 { "" } else { "s" })
        };
        if cx.small() {
            cx.text(app.name, r(0.0, ms + 6.0, w, 17.0), 13.0, 650, Al::Left, WHITE);
            let line = match am.msgs.first() {
                Some(m) if !m.title.is_empty() => format!("{} · {}", m.title, ago(m.time)),
                _ => status,
            };
            cx.text(&line, r(0.0, ms + 23.0, w, 15.0), 11.0, 500, Al::Left, DIM);
            if installed(app).is_none() {
                cx.text("Opens the web version", r(0.0, h - 14.0, w, 14.0), 9.5, 450, Al::Left, FAINT);
            }
            return;
        }
        let x = ms + 12.0;
        cx.text(app.name, r(x, 0.0, w - x - 60.0, 20.0), 15.0, 700, Al::Left, WHITE);
        cx.text(&status, r(x, 20.0, w - x, 16.0), 11.5, 500, Al::Left, if count > 0 { shade(app.color, 1.15) } else { DIM });
        if am.msgs.is_empty() {
            let open = if installed(app).is_some() { format!("Click to open {}", app.name) } else { format!("Not installed — opens {}", app.web.trim_start_matches("https://").trim_end_matches('/')) };
            cx.text(&open, r(0.0, h - 16.0, w, 16.0), 11.0, 450, Al::Left, FAINT);
            return;
        }
        // the newest messages: one box on medium, a list on large
        let y0 = ms + 10.0;
        let row_h = if show_text { 38.0 } else { 22.0 };
        let rows = if cx.tall() { (((h - y0) / row_h) as usize).max(1) } else { 1 };
        let mut y = y0;
        for m in am.msgs.iter().take(rows) {
            let bh = if cx.tall() { row_h - 4.0 } else { h - y0 };
            cx.fill(r(0.0, y, w, bh), 9.0, (255, 255, 255, 0.08));
            let t = if m.title.is_empty() { "New message" } else { &m.title };
            cx.text(t, r(10.0, y + 3.0, w - 56.0, 17.0), 12.5, 650, Al::Left, WHITE);
            cx.text(&ago(m.time), r(10.0, y + 3.0, w - 20.0, 17.0), 10.5, 500, Al::Right, FAINT);
            if show_text {
                if cx.tall() {
                    cx.text(&m.body, r(10.0, y + 18.0, w - 20.0, 15.0), 11.0, 450, Al::Left, DIM);
                } else {
                    cx.para(&m.body, r(10.0, y + 21.0, w - 20.0, bh - 24.0), 11.5, 450, DIM);
                }
            }
            y += row_h;
        }
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        match ev {
            Ev::Click(OPEN) => open_chat(chat_app(self.key), act),
            Ev::Click(CLEAR) => clear_notifications(std::mem::take(&mut self.clear)),
            Ev::Click(PREVIEWS) => toggle_previews(act),
            _ => {}
        }
    }
    fn interval_ms(&self) -> u32 {
        3000
    }
}

struct Inbox {
    clear: Vec<(String, Vec<u32>)>,
}

impl Widget for Inbox {
    fn paint(&mut self, cx: &mut Cx) {
        let (w, h) = (cx.w, cx.h);
        let snap = if cx.preview { Some(sample_snapshot()) } else { notifications() };
        let show_text = previews_switch(cx);
        // each notification counts for the first app that claims it (Phone Link comes last)
        let mut claimed = std::collections::HashSet::new();
        let mut with: Vec<(usize, u32, Vec<Msg>)> = Vec::new();
        self.clear.clear();
        if let Some(s) = snap.as_ref() {
            for (i, a) in CHAT_APPS.iter().enumerate() {
                let am = app_msgs(s, a);
                let msgs: Vec<Msg> = am.msgs.into_iter().filter(|m| m.id == 0 || claimed.insert((m.app_id.clone(), m.id))).collect();
                let n = msgs.len() as u32 + am.extra;
                if n > 0 {
                    with.push((i, n, msgs));
                    self.clear.extend(am.clear);
                }
            }
        }
        let total: u32 = with.iter().map(|w| w.1).sum();
        cx.text("MESSAGES", r(0.0, 0.0, w, 16.0), 11.0, 650, Al::Left, alpha(WHITE, 0.7));
        if total > 0 {
            let pw = clear_pill(cx, w, -2.0);
            cx.text(&format!("{total} new"), r(0.0, 0.0, w - pw - 8.0, 16.0), 11.0, 500, Al::Right, DIM);
        }
        let y0 = 24.0;
        if let Some(n) = access_note(&snap) {
            cx.text(n, r(0.0, y0, w, 16.0), 11.5, 500, Al::Left, DIM);
        }
        let dock_h = if cx.small() { 0.0 } else { 30.0 };
        let mut y = y0 + if access_note(&snap).is_some() { 18.0 } else { 0.0 };
        let row = if cx.small() { 26.0 } else { 36.0 };
        for (i, c, msgs) in &with {
            if y + row > h - dock_h - 2.0 {
                break;
            }
            let app = &CHAT_APPS[*i];
            let id = APP_BASE + *i as u32;
            let area = r(-4.0, y, w + 8.0, row - 2.0);
            if cx.hit(id, area) {
                cx.fill(area, 8.0, (255, 255, 255, 0.08));
            }
            let s = row - 10.0;
            mark(cx, app, 0.0, y + 3.0, s);
            let x = s + 8.0;
            let latest = msgs.first();
            let label = if *c > 99 { "99+".to_string() } else { c.to_string() };
            let bw = cx.text_w(&label, 10.5, 700).max(9.0) + 10.0;
            if cx.small() {
                cx.text(app.name, r(x, y, w - x - bw - 4.0, row - 2.0), 11.5, 600, Al::Left, WHITE);
            } else {
                let who = latest.map(|m| m.title.as_str()).filter(|t| !t.is_empty()).unwrap_or("New message");
                cx.text(&format!("{} · {}", app.name, who), r(x, y + 1.0, w - x - bw - 40.0, 16.0), 12.0, 650, Al::Left, WHITE);
                cx.text(&latest.map(|m| ago(m.time)).unwrap_or_default(), r(x, y + 1.0, w - bw - 6.0 - x, 16.0), 10.5, 500, Al::Right, FAINT);
                let body = if show_text { latest.map(|m| m.body.clone()).unwrap_or_default() } else { format!("{c} new") };
                cx.text(&body, r(x, y + 16.0, w - x - bw - 6.0, 15.0), 11.0, 450, Al::Left, DIM);
            }
            cx.fill(r(w - bw, y + (row - 2.0) / 2.0 - 9.0, bw, 18.0), 9.0, alpha(app.color, 0.9));
            cx.text(&label, r(w - bw, y + (row - 2.0) / 2.0 - 9.0, bw, 18.0), 10.5, 700, Al::Center, if app.key == "snapchat" { (0, 0, 0, 0.9) } else { WHITE });
            y += row;
        }
        if with.is_empty() && access_note(&snap).is_none() {
            cx.text("All caught up", r(0.0, y0, w, 18.0), 14.0, 650, Al::Left, WHITE);
            cx.text("No message notifications waiting", r(0.0, y0 + 19.0, w, 15.0), 11.0, 450, Al::Left, DIM);
        }
        if dock_h > 0.0 && !(cx.edit && !cx.preview) {
            let n = CHAT_APPS.len();
            let s = 22.0;
            let gap = ((w - s * n as f32) / (n as f32 - 1.0)).clamp(2.0, 10.0);
            let s = s.min((w - gap * (n as f32 - 1.0)) / n as f32);
            let mut x = 0.0;
            for (i, app) in CHAT_APPS.iter().enumerate() {
                let id = APP_BASE + i as u32;
                let area = r(x - 3.0, h - s - 5.0, s + 6.0, s + 6.0);
                if cx.hit(id, area) {
                    cx.fill(area, 7.0, (255, 255, 255, 0.12));
                }
                mark(cx, app, x, h - s - 2.0, s);
                x += s + gap;
            }
        }
    }
    fn event(&mut self, ev: Ev, act: &mut Act) {
        match ev {
            Ev::Click(CLEAR) => clear_notifications(std::mem::take(&mut self.clear)),
            Ev::Click(PREVIEWS) => toggle_previews(act),
            Ev::Click(id) => {
                if let Some(app) = id.checked_sub(APP_BASE).and_then(|i| CHAT_APPS.get(i as usize)) {
                    open_chat(app, act);
                }
            }
            _ => {}
        }
    }
    fn interval_ms(&self) -> u32 {
        3000
    }
}

// ———————————————————————————— Taskbar chips ————————————————————————————
// The same readers, shown as live chips in the native bar (see native_bar/live.rs).

/// The notifications without copying them (and a re-read started if they are old).
fn with_notifications<R>(f: impl FnOnce(&SystemNotificationsSnapshot) -> R) -> Option<R> {
    let mut g = lock(&NOTIF);
    if notif_stale(&g) {
        g.1 = true;
        std::thread::spawn(|| store_notifications(crate::system_notifications::notifications_cached(Duration::from_secs(7))));
    }
    g.2.as_ref().map(f)
}

/// A chat app opens itself when its chip or widget is clicked.
fn open_chat(app: &'static App, act: &Act) {
    launch(app, act);
}

/// Icon names the bar draws as app icons ("app:<key>").
const CHIP_ICONS: &[&str] = &[
    "app:spotify", "app:claude", "app:chatgpt", "app:cursor", "app:copilot", "app:gemini", "app:perplexity",
    "app:whatsapp", "app:telegram", "app:discord", "app:snapchat", "app:messenger", "app:instagram", "app:signal", "app:slack", "app:teams", "app:phone",
];

fn chip_icon(key: &str) -> &'static str {
    CHIP_ICONS.iter().find(|i| i[4..] == *key).copied().unwrap_or("sparkle")
}

fn any_app(key: &str) -> Option<&'static App> {
    if key == "spotify" {
        return Some(&SPOTIFY);
    }
    AI_APPS.iter().chain(CHAT_APPS.iter()).find(|a| a.key == key)
}

/// The text of chip `app.<key>` (with its icon name), or None when it has nothing to show.
pub fn chip_value(key: &str, media: Option<&crate::system_control::MediaSessionInfo>) -> Option<(&'static str, String)> {
    let short = |s: &str, n: usize| if s.chars().count() > n { format!("{}…", s.chars().take(n - 1).collect::<String>()) } else { s.to_string() };
    Some(match key {
        "spotify" => {
            let _ = media;
            let text = match spotify_now() {
                Some((m, _)) if !m.title.trim().is_empty() => {
                    let t = short(m.title.trim(), 26);
                    if m.playing { t } else { format!("⏸ {t}") }
                }
                _ => "Spotify".into(),
            };
            ("app:spotify", text)
        }
        "claude" => {
            let text = match claude_summary() {
                None => "…".into(),
                Some(s) => match s.block {
                    Some((start, t)) => format!("{} · {} left", tok(t.total()), short_dur(start + 5 * 3600 - chrono::Utc::now().timestamp())),
                    None => "No 5h window".into(),
                },
            };
            ("app:claude", text)
        }
        "claude-today" => ("app:claude", claude_summary().map(|s| format!("{} today", tok(s.today.total()))).unwrap_or_else(|| "…".into())),
        "codex" => {
            let now = chrono::Utc::now().timestamp();
            let text = match codex_info() {
                None => "…".into(),
                Some(None) => "No data".into(),
                Some(Some(i)) => match i.primary {
                    Some(l) if l.resets_at > 0 && l.resets_at <= now => "Reset".into(),
                    Some(l) if l.resets_at > 0 => format!("{} · {}", pct(l.used), short_dur(l.resets_at - now)),
                    Some(l) => pct(l.used),
                    None => "—".into(),
                },
            };
            ("app:chatgpt", text)
        }
        "messages" => {
            let total = with_notifications(|s| {
                let mut seen = std::collections::HashSet::new();
                let mut n = 0;
                for a in CHAT_APPS {
                    let am = app_msgs(s, a);
                    n += am.extra + am.msgs.iter().filter(|m| m.id == 0 || seen.insert((m.app_id.clone(), m.id))).count() as u32;
                }
                n
            });
            // the number only when there is something new
            ("bell", total.filter(|n| *n > 0).map(|n| n.to_string()).unwrap_or_default())
        }
        _ => {
            let app = CHAT_APPS.iter().find(|a| a.key == key)?;
            lock(&IN_BAR).get_or_insert_with(HashMap::new).insert(app.key, Instant::now());
            let n = with_notifications(|s| app_msgs(s, app).count()).unwrap_or(0);
            let last = lock(last_seen()).get(app.key).cloned();
            let text = match (n, last) {
                // "3 · Maya": new notifications and who sent the latest
                (n, Some((who, _))) if n > 0 => format!("{n} · {}", short(&who, 14)),
                (n, None) if n > 0 => n.to_string(),
                // nothing new: who wrote last and when ("Maya · 5m"), or just the icon
                (_, Some((who, t))) => format!("{} · {}", short(&who, 14), ago(Some(t))),
                _ => String::new(),
            };
            (chip_icon(key), text)
        }
    })
}

/// A click on chip `app.<key>`: open the app (Messages opens Windows' notification centre).
pub fn chip_click(key: &str) {
    let app = match key {
        "messages" => {
            let _ = std::process::Command::new("explorer.exe").arg("ms-actioncenter:").spawn();
            return;
        }
        "claude" | "claude-today" => &AI_APPS[0],
        "codex" => &AI_APPS[1],
        k => match any_app(k) {
            Some(a) => a,
            None => return,
        },
    };
    match installed(app) {
        Some(Launch::Pkg(id)) => {
            let _ = std::process::Command::new("explorer.exe").arg(format!("shell:AppsFolder\\{id}")).spawn();
        }
        Some(Launch::Exe(path, args)) => {
            let _ = std::process::Command::new(path).args(args).spawn();
        }
        None => {
            let _ = std::process::Command::new("explorer.exe").arg(app.web).spawn();
        }
    }
}

/// The real icon of an app (a data URI) when Windows has one: from its notifications, its
/// notification registration, or its program file. Looked up again every 5 minutes if missing.
pub fn chip_icon_uri(key: &str) -> Option<String> {
    static CACHE: Mutex<Option<HashMap<String, (Instant, Option<String>)>>> = Mutex::new(None);
    {
        let mut g = lock(&CACHE);
        if let Some((at, v)) = g.get_or_insert_with(HashMap::new).get(key) {
            if v.is_some() || at.elapsed() < Duration::from_secs(300) {
                return v.clone();
            }
        }
    }
    let app = any_app(key)?;
    let extra: &[&str] = match key {
        "spotify" => &["Spotify"],
        "discord" => &["com.squirrel.Discord.Discord"],
        "cursor" => &["Anysphere.Cursor"],
        "telegram" => &["Telegram.TelegramDesktop"],
        "slack" => &["com.squirrel.slack.slack"],
        _ => &[],
    };
    // Store packages only when installed (a missing one is a slow shell miss)
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default();
    let pkgs = app.pkgs.iter().filter(|p| local.join("Packages").join(p.split('!').next().unwrap_or("")).is_dir());
    let mut found = pkgs.chain(extra.iter()).find_map(|id| crate::desktop_icons::aumid_icon_uri(id, 64));
    if found.is_none() {
        for (var, rel, _) in app.exes {
            if let Some(base) = std::env::var_os(var) {
                let p = PathBuf::from(base).join(rel);
                if p.is_file() {
                    found = crate::taskbar_apps::icon_for_exe_path(&p.to_string_lossy());
                    break;
                }
            }
        }
    }
    if found.is_none() {
        found = app.pkgs.iter().chain(extra.iter()).find_map(|id| crate::system_notifications::icon_for_app_id(id));
    }
    if found.is_none() {
        // the icon Windows sent with its notifications (not cached: it may come later)
        return known_icon(key);
    }
    lock(&CACHE).get_or_insert_with(HashMap::new).insert(key.to_string(), (Instant::now(), found.clone()));
    found
}

/// The fallback mark for an app chip: (colour, glyph, glyph colour, is Spotify).
pub fn chip_mark(key: &str) -> Option<((u8, u8, u8, f32), &'static str, (u8, u8, u8, f32), bool)> {
    let a = any_app(key)?;
    let ink = if a.key == "snapchat" { (0, 0, 0, 0.9) } else { WHITE };
    Some((a.color, a.glyph, ink, a.key == "spotify"))
}

/// The Spotify mark as SVG (for the bar).
pub const SPOTIFY_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><circle cx="12" cy="12" r="11" fill="#1ED760"/><g fill="none" stroke="#000" stroke-width="2.1" stroke-linecap="round"><path d="M6.2 9.4c4-1.2 8.3-.8 11.8 1.2"/><path d="M7 12.9c3.3-.9 6.8-.5 9.6 1.1"/><path d="M7.8 16.2c2.5-.6 5.1-.3 7.2.9"/></g></svg>"##;

// ———————————————————————————— Registry ————————————————————————————

pub fn defs() -> Vec<Def> {
    vec![
        Def {
            id: "media.spotify",
            label: "Spotify",
            blurb: "What Spotify is playing, with controls",
            icon: "🟢",
            category: "media",
            sizes: &["medium", "small", "large"],
            styles: &[],
            glass: true,
            make: |_| Box::new(Spotify { optimistic: None }),
        },
        Def {
            id: "ai.claude-usage",
            label: "Claude Code usage",
            blurb: "Tokens today, the 5-hour window and the week, from Claude Code's logs",
            icon: "✳️",
            category: "ai",
            sizes: &["medium", "small", "large"],
            styles: &[],
            glass: true,
            make: |_| Box::new(ClaudeUsage),
        },
        Def {
            id: "ai.codex-usage",
            label: "ChatGPT Codex limits",
            blurb: "How much of your Codex limit is used, and when it resets",
            icon: "🧠",
            category: "ai",
            sizes: &["medium", "small"],
            styles: &[],
            glass: true,
            make: |_| Box::new(CodexUsage),
        },
        Def {
            id: "ai.apps",
            label: "AI apps",
            blurb: "Claude, ChatGPT, Cursor, Copilot and more, one click away",
            icon: "🤖",
            category: "ai",
            sizes: &["medium", "small"],
            styles: &[],
            glass: true,
            make: |_| Box::new(AiApps { order: Vec::new() }),
        },
        Def {
            id: "social.inbox",
            label: "Messages",
            blurb: "New notifications from your chat apps, in one place",
            icon: "💬",
            category: "social",
            sizes: &["medium", "large", "small"],
            styles: &[],
            glass: true,
            make: |_| Box::new(Inbox { clear: Vec::new() }),
        },
        Def {
            id: "social.app",
            label: "Chat app",
            blurb: "One chat app: its new notifications and the latest message",
            icon: "📨",
            category: "social",
            sizes: &["small", "medium", "large"],
            styles: &[("whatsapp", "WhatsApp"), ("telegram", "Telegram"), ("discord", "Discord"), ("snapchat", "Snapchat"), ("messenger", "Messenger"), ("instagram", "Instagram"), ("signal", "Signal"), ("slack", "Slack"), ("teams", "Teams"), ("phone", "Phone Link")],
            glass: true,
            make: |_| Box::new(ChatApp { key: "whatsapp", clear: Vec::new() }),
        },
    ]
}
