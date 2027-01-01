//! The island: the pill at the top centre of the screen, drawn natively like the bar
//! (its own window, DirectComposition + Direct2D, no WebView).
//!
//! - At rest it shows the time and battery or, while something plays, the cover, the
//!   title and a meter that moves with the sound, in the cover's colour.
//! - Hovering grows it: the player (cover, title, artist, controls and the current
//!   lyric line), or the long date, battery and next event.
//! - A click opens the player into a large card over the blurred cover, with progress,
//!   big controls and two lyric lines; a click anywhere else closes it.
//!
//! - Downloads take the pill over with a progress ring (details on hover); new
//!   notifications and plugged or unplugged devices grow it into a short toast.
//!
//! Shapes move on springs (with a little overshoot when they grow); contents fade
//! and rise into place while the shape opens around them.

use super::*;
use windows::core::Interface;
use windows::Win32::UI::WindowsAndMessaging::SET_WINDOW_POS_FLAGS;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Geometry, D2D1_ANTIALIAS_MODE_ALIASED, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_LAYER_OPTIONS1_NONE,
    D2D1_LAYER_PARAMETERS1, D2D1_ROUNDED_RECT,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows_numerics::{Matrix3x2, Vector2};

/// Gap between the top of the screen and the island: none, it's a notch fused to the edge.
const TOP: f32 = 0.0;
/// The notch's little curved "ears" where it meets the top edge.
const EAR: f32 = 7.0;
/// Room around a grown island for its shadow and glow.
const MARGIN: f32 = 30.0;
const COMPACT_H: f32 = 26.0;
/// Corner radii, as in the video's glass: chips, the player, cards.
const R_CHIP: f32 = 10.0;
const R_PLAYER: f32 = 22.0;
const R_CARD: f32 = 28.0;
/// Where text starts in the compact chip: after the little cover (drawn 9 DIPs in,
/// `COMPACT_H - 8` square) or after the note glyph.
fn compact_text_left(has_cover: bool) -> f32 {
    if has_cover {
        9.0 + (COMPACT_H - 8.0) + 8.0
    } else {
        29.0
    }
}

/// The player's own height; lyrics hang below it.
const PLAYER_H: f32 = 66.0;
/// Hover this long before the island grows; leave this long before it shrinks.
const HOVER_GROW: Duration = Duration::from_millis(140);
const LEAVE_SHRINK: Duration = Duration::from_millis(320);
/// An opened player closes by itself this long after the pointer left it.
const OPEN_IDLE: Duration = Duration::from_secs(8);
/// The old contents fade out over this; the new ones wait a moment, then rise in.
const FADE_OUT: f32 = 0.11;
const FADE_IN_DELAY: f32 = 0.05;
const FADE_IN: f32 = 0.26;
/// A new lyric line slides in over this.
const LINE_MOVE: f32 = 0.32;
/// Desktop mode's first moments: "hello" writes itself in a few languages, like a new
/// MacBook, then the notch settles. The bar waits for it (see `intro_over`).
const HELLO_WORDS: [&str; 3] = ["hello", "bonjour", "hola"];
const HELLO_DELAY: f32 = 0.45;
const HELLO_WORD: f32 = 1.45;
pub(super) const HELLO_TOTAL: f32 = HELLO_DELAY + HELLO_WORD * 3.0 + 0.1;

/// Lyrics found on a worker thread: (track key, lyrics).
static LYRICS_IN: Mutex<Option<(String, Option<crate::lyrics::Lyrics>)>> = Mutex::new(None);

/// New island data from other threads.
pub(super) const WM_APP_ISLAND: u32 = WM_APP + 45;
/// The island is switched on (the top bar is the island, not the minimal bar).
static ISLAND_ON: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
struct Incoming {
    /// Short notes from elsewhere in the app (the notch panel's tools): title, body, icon.
    notes: Vec<(String, String, &'static str)>,
    /// Notes that do something when clicked: title, body, icon, action ("update").
    actions: Vec<(String, String, &'static str, &'static str)>,
    download: Option<Option<crate::island_signals::IslandDownloadProgress>>,
    hardware: Vec<crate::island_signals::IslandHardwareEvent>,
    badges: Option<Vec<crate::system_notifications::SystemNotificationBadge>>,
    /// A call started ringing (Some) or stopped (None).
    call: Option<Option<crate::calls::Call>>,
    /// The volume changed: (level, muted).
    volume: Option<(f32, bool)>,
    brightness: Option<u32>,
    /// Apps using the microphone, camera or screen now.
    privacy: Option<Vec<(crate::island_extras::Sense, String)>>,
    /// The next meeting (or none).
    meeting: Option<Option<crate::island_extras::Meeting>>,
    /// Something new was copied.
    clip: Option<String>,
    /// The power plug went in or out.
    power: bool,
    /// (testing) show the charging card as if just plugged in
    probe_charge: bool,
    /// Earbuds (or another audio device) came on: name, battery.
    earbuds: Vec<(String, Option<u8>)>,
    /// A device came on: its card, with its picture.
    arrived: Vec<crate::bluetooth::BtDevice>,
    /// Momo says something (a reminder, a note, a nudge).
    momo: Vec<(String, String)>,
}

/// The brightness changed (from the taskbar window's power event): 0–100.
pub(in crate::native_bar) fn brightness_changed(level: u32) {
    incoming(move |inc| inc.brightness = Some(level));
}

static INCOMING: Mutex<Option<Incoming>> = Mutex::new(None);

/// The power plug went in or out (from the taskbar's power event).
pub(in crate::native_bar) fn power_changed() {
    incoming(|inc| inc.power = true);
}

/// Momo pops his head out of the island to say this (from any thread).
pub fn momo_toast(title: &str, body: &str) {
    let (title, body) = (title.to_string(), body.to_string());
    incoming(move |inc| inc.momo.push((title, body)));
}

/// Momo's picture, as a data URI (once).
fn momo_uri() -> &'static str {
    static URI: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    URI.get_or_init(|| {
        use base64::Engine;
        format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(include_bytes!("../../../../public/shijima/momo.png")))
    })
}

/// A wireless device came on: a card with its picture and batteries (from any thread).
pub fn device_card(d: crate::bluetooth::BtDevice) {
    incoming(move |inc| inc.arrived.push(d));
}

/// Shows a short note grown out of the notch (from any thread).
pub fn notch_toast(title: &str, body: &str, svg: &'static str) {
    let (title, body) = (title.to_string(), body.to_string());
    incoming(move |inc| inc.notes.push((title, body, svg)));
}

/// A note that does something when clicked (from any thread): "update" installs the update.
pub fn notch_toast_action(title: &str, body: &str, svg: &'static str, action: &'static str) {
    let (title, body) = (title.to_string(), body.to_string());
    incoming(move |inc| inc.actions.push((title, body, svg, action)));
}

fn incoming(f: impl FnOnce(&mut Incoming)) {
    if let Ok(mut slot) = INCOMING.lock() {
        f(slot.get_or_insert_with(Incoming::default));
    }
    post(WM_APP_ISLAND);
}

/// Starts the island's feeds: downloads and device events from the signals broadcast
/// (the same one the web shell hears, so neither takes events from the other), and
/// notification badges every few seconds (sharing the web shell's reads).
pub(super) fn start_feeds(app: &AppHandle) -> tauri::EventId {
    use tauri::Listener;
    if let Some(signals) = app.try_state::<crate::island_signals::IslandSignals>() {
        signals.register_listener();
    }
    crate::momo_link::listen(app); // Momo's notes and reminders
    let id = app.listen_any("island-signals", |event| {
        let Ok(snap) = serde_json::from_str::<crate::island_signals::IslandSignalsSnapshot>(event.payload()) else { return };
        if !ISLAND_ON.load(Ordering::SeqCst) {
            return;
        }
        incoming(|inc| {
            inc.download = Some(snap.download);
            inc.hardware.extend(snap.hardware_events);
        });
    });
    let _ = std::thread::Builder::new().name("island-notifs".into()).spawn(|| {
        std::thread::sleep(Duration::from_secs(4));
        while RUNNING.load(Ordering::SeqCst) {
            if ISLAND_ON.load(Ordering::SeqCst) {
                // read again only when a notification came or went (a file check), or each minute
                let snap = crate::system_notifications::notifications_if_changed(Duration::from_secs(60));
                incoming(|inc| inc.badges = Some(snap.badges));
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    });
    // The volume as it changes (a cheap read, kept between calls), and every few seconds
    // which apps use the microphone, camera or screen.
    let _ = std::thread::Builder::new().name("island-senses".into()).spawn(|| {
        std::thread::sleep(Duration::from_secs(3));
        let mut last_vol: Option<(f32, bool)> = None;
        let mut last_use: Vec<(crate::island_extras::Sense, String)> = Vec::new();
        let mut tick = 0u32;
        while RUNNING.load(Ordering::SeqCst) {
            if ISLAND_ON.load(Ordering::SeqCst) {
                if let Some(v) = crate::island_extras::volume() {
                    let changed = last_vol.is_some_and(|(l, m)| (l - v.0).abs() > 0.004 || m != v.1);
                    if changed {
                        incoming(|inc| inc.volume = Some(v));
                    }
                    last_vol = Some(v);
                }
                if tick % 14 == 0 {
                    let now = crate::island_extras::in_use();
                    if now != last_use {
                        last_use = now.clone();
                        incoming(|inc| inc.privacy = Some(now));
                    }
                }
                tick = tick.wrapping_add(1);
            }
            std::thread::sleep(Duration::from_millis(150));
        }
    });
    // What you copy: a glance in the island (the notch panel keeps the history).
    crate::notch_panel::start_clipboard_watch();
    let _ = std::thread::Builder::new().name("island-clip".into()).spawn(|| {
        let mut last = unsafe { windows::Win32::System::DataExchange::GetClipboardSequenceNumber() };
        while RUNNING.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(600));
            let seq = unsafe { windows::Win32::System::DataExchange::GetClipboardSequenceNumber() };
            if seq == last {
                continue;
            }
            last = seq;
            if !ISLAND_ON.load(Ordering::SeqCst) || clip_private() {
                continue;
            }
            if let Some(text) = crate::shelf::clipboard_text().map(|t| t.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|t| !t.is_empty()) {
                incoming(|inc| inc.clip = Some(text));
            }
        }
    });
    // LUCENT_PROBE_EDIT=1: widget editing on, shortly after start (to test widget settings)
    if std::env::var("LUCENT_PROBE_EDIT").is_ok_and(|v| v == "1") {
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_secs(10));
            crate::native_desk::edit(true);
        });
    }
    if std::env::var("LUCENT_PROBE_LOOK").is_ok_and(|v| v == "1") {
        crate::looks::probe(app);
    }
    // LUCENT_PROBE_ISLAND=1: shows each kind of card once, for testing and screenshots
    // LUCENT_PROBE_BT=1: a real "earbuds connected" event for the first connected audio
    // device (through the real battery lookup), and a 95% low-battery limit
    if std::env::var("LUCENT_PROBE_BT").is_ok_and(|v| v == "1") {
        let _ = std::thread::spawn(|| {
            std::thread::sleep(Duration::from_secs(16));
            if let Some(d) = crate::bluetooth::audio_now() {
                let e = crate::island_signals::IslandHardwareEvent { event: "connected".into(), device: format!("Casque ({})", d.name), kind: "AudioEndpoint".into() };
                incoming(|inc| inc.hardware.push(e));
            }
        });
    }
    // LUCENT_PROBE_DEVICES=1: the cards of made-up devices, one after the other
    if std::env::var("LUCENT_PROBE_DEVICES").is_ok_and(|v| v == "1") {
        std::thread::spawn(|| {
            use crate::bluetooth::{BtDevice, Pods};
            std::thread::sleep(Duration::from_secs(12));
            for (name, battery, kind) in [("Test AirPods Pro", None, "audio"), ("Test SpaceBuds 2", Some(80), "audio"), ("Test DualSense", Some(60), "input"), ("Test Xbox Controller", Some(25), "input"), ("Test BoomPop Pro", Some(90), "audio")] {
                let pods = name.contains("AirPods").then_some(Pods { left: Some(80), right: Some(70), case: Some(50), charging: (false, false, true), model: "AirPods Pro" });
                device_card(BtDevice { name: name.into(), battery, charging: name.contains("DualSense"), kind, pods, look: crate::device_art::look(name, ""), apple: None });
                std::thread::sleep(Duration::from_secs(10));
            }
        });
    }
    // LUCENT_PROBE_NOTIF=1: opens the notification centre (with made-up notifications)
    if std::env::var("LUCENT_PROBE_NOTIF").is_ok_and(|v| v == "1") {
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_secs(8));
            let h = super::BAR_HWND.load(Ordering::SeqCst);
            if h != 0 {
                unsafe {
                    let _ = PostMessageW(Some(HWND(h as *mut _)), super::WM_APP_CORNER_PUB, WPARAM(3), LPARAM(0));
                }
            }
        });
    }
    // LUCENT_PROBE_REC=1: records the screen for 6 seconds (testing)
    if std::env::var("LUCENT_PROBE_REC").is_ok_and(|v| v == "1") {
        let _ = std::thread::spawn(|| {
            std::thread::sleep(Duration::from_secs(18));
            crate::screen_rec::toggle();
            std::thread::sleep(Duration::from_secs(15));
            crate::screen_rec::toggle();
        });
    }
    if std::env::var("LUCENT_PROBE_ISLAND").is_ok_and(|v| v == "1") {
        let _ = std::thread::spawn(|| {
            std::thread::sleep(Duration::from_secs(14));
            momo_toast("Momo reminds you", "Stretch your legs");
            std::thread::sleep(Duration::from_secs(9));
            incoming(|inc| inc.earbuds.push(("Galaxy Buds2 (test)".into(), Some(80))));
            std::thread::sleep(Duration::from_secs(15));
            incoming(|inc| inc.probe_charge = true);
        });
    }
    // Bluetooth devices: a word when one runs low (20%, then 10%).
    crate::bluetooth::start();
    let _ = std::thread::Builder::new().name("island-bt-low".into()).spawn(|| {
        let mut warned: HashMap<String, u8> = HashMap::new();
        while RUNNING.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_secs(30));
            if !ISLAND_ON.load(Ordering::SeqCst) {
                continue;
            }
            for d in crate::bluetooth::devices() {
                let Some(level) = d.level() else { continue };
                let probe = std::env::var("LUCENT_PROBE_BT").is_ok_and(|v| v == "1");
                let step = if d.charging { 0 } else if level <= 10 { 10 } else if level <= 20 || (probe && level <= 95) { 20 } else { 0 };
                let was = warned.get(&d.name).copied().unwrap_or(100);
                if step == 0 {
                    warned.remove(&d.name);
                } else if step < was {
                    warned.insert(d.name.clone(), step);
                    use crate::device_art::Look;
                    let icon = match d.look() {
                        Look::Keyboard | Look::KnobKeyboard => "keyboard",
                        Look::Mouse => "mouse",
                        l if l.is_pad() => "gamepad",
                        _ if d.kind == "audio" => "headphones",
                        _ => "bluetooth",
                    };
                    notch_toast(&format!("{} battery low", d.name), &format!("{level}% left"), icon);
                }
            }
        }
    });
    // Momo's nudge after a long stretch of work (only when he's out).
    let _ = std::thread::Builder::new().name("island-stretch".into()).spawn(|| {
        let mut since = Instant::now();
        while RUNNING.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_secs(60));
            // five minutes away from the keyboard is a break
            if crate::island_extras::idle_ms() > 5 * 60 * 1000 {
                since = Instant::now();
                continue;
            }
            let worked = since.elapsed();
            if worked >= Duration::from_secs(100 * 60) && ISLAND_ON.load(Ordering::SeqCst) && crate::pet::is_running() && !crate::island_extras::focus_on() {
                since = Instant::now();
                let mins = worked.as_secs() / 60;
                momo_toast("Momo", &format!("You've been at it for {} h {:02}. Stretch with me?", mins / 60, mins % 60));
                crate::momo_link::send("notify");
            }
        }
    });
    // The next meeting, once a minute.
    let _ = std::thread::Builder::new().name("island-meetings".into()).spawn(|| {
        std::thread::sleep(Duration::from_secs(8));
        let mut last: Option<crate::island_extras::Meeting> = None;
        let mut first = true;
        while RUNNING.load(Ordering::SeqCst) {
            if ISLAND_ON.load(Ordering::SeqCst) {
                let m = crate::island_extras::next_meeting(Duration::from_secs(15 * 60));
                if first || m != last {
                    first = false;
                    last = m.clone();
                    incoming(|inc| inc.meeting = Some(m));
                }
            }
            std::thread::sleep(Duration::from_secs(60));
        }
    });
    // Calls ring for under a minute: look more often, and only for calls.
    let _ = std::thread::Builder::new().name("island-calls".into()).spawn(|| {
        std::thread::sleep(Duration::from_secs(5));
        let mut last: Option<u32> = None;
        while RUNNING.load(Ordering::SeqCst) {
            if ISLAND_ON.load(Ordering::SeqCst) {
                let call = crate::calls::ringing().into_iter().next();
                let id = call.as_ref().map(|c| c.id);
                if id != last {
                    last = id;
                    let call = call.map(|mut c| {
                        // the app's icon, from the notification badges' last read
                        let snap = crate::system_notifications::notifications_cached(Duration::from_secs(60));
                        c.icon = snap.badges.into_iter().find(|b| b.app_id == c.app_id).and_then(|b| b.icon);
                        c
                    });
                    incoming(|inc| inc.call = Some(call));
                }
            }
            std::thread::sleep(crate::calls::EVERY);
        }
    });
    id
}

/// The copy is private (a password manager marks it so), or Desktop Hub made it itself
/// (its own tools say so already): the island stays quiet.
fn clip_private() -> bool {
    use windows::Win32::System::DataExchange::{GetClipboardOwner, IsClipboardFormatAvailable, RegisterClipboardFormatW};
    use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
    unsafe {
        for name in [windows::core::w!("ExcludeClipboardContentFromMonitorProcessing"), windows::core::w!("Clipboard Viewer Ignore")] {
            let f = RegisterClipboardFormatW(name);
            if f != 0 && IsClipboardFormatAvailable(f).is_ok() {
                return true;
            }
        }
        let f = RegisterClipboardFormatW(windows::core::w!("CanIncludeInClipboardHistory"));
        if f != 0 && IsClipboardFormatAvailable(f).is_ok() {
            // its value 0 means "keep me out of history": treat any marker as private
            return true;
        }
        if let Ok(owner) = GetClipboardOwner() {
            let mut pid = 0u32;
            GetWindowThreadProcessId(owner, Some(&mut pid));
            if pid == std::process::id() {
                return true;
            }
        }
    }
    false
}

pub(super) fn stop_feeds(app: &AppHandle, id: tauri::EventId) {
    use tauri::Listener;
    app.unlisten(id);
    if let Some(signals) = app.try_state::<crate::island_signals::IslandSignals>() {
        signals.unregister_listener();
    }
    ISLAND_ON.store(false, Ordering::SeqCst);
}

/// A short message that grows out of the island.
struct Toast {
    icon: Option<String>,
    svg: &'static str,
    title: String,
    body: String,
    tint: (u8, u8, u8),
    dur: Duration,
    until: Option<Instant>,
    /// Clicking it opens this notch panel tab (instead of just closing it).
    open: Option<&'static str>,
    /// A battery level to show (charging, earbuds).
    pct: Option<u8>,
}

#[derive(Clone, Copy)]
struct Spring {
    x: f32,
    v: f32,
}

impl Spring {
    fn at(x: f32) -> Self {
        Self { x, v: 0.0 }
    }

    /// Moves toward `to` (a damped spring, in small steps for stability); true while it moves.
    fn step(&mut self, to: f32, dt: f32, stiffness: f32, damping: f32) -> bool {
        let n = (dt / 0.004).ceil().max(1.0) as u32;
        let h = dt / n as f32;
        for _ in 0..n {
            let a = -stiffness * (self.x - to) - damping * self.v;
            self.v += a * h;
            self.x += self.v * h;
        }
        if (self.x - to).abs() < 0.05 && self.v.abs() < 0.6 {
            self.x = to;
            self.v = 0.0;
            false
        } else {
            true
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum View {
    Idle,
    IdlePeek,
    Media,
    MediaPeek,
    MediaOpen,
    Toast,
    Download,
    DownloadPeek,
    /// A game is running: its art, name and play time.
    Game,
    GamePeek,
    /// The hello at the start of desktop mode.
    Hello,
    /// Someone is calling: who, the app, Answer and Decline.
    Call,
    /// A timer is running: a ring and the time left.
    Timer,
    TimerPeek,
    /// The volume or brightness, as you change it.
    Level,
    /// Recording the screen: a red dot and the time; grown: Stop.
    Rec,
    RecPeek,
    /// A meeting soon: in how long; grown: its name, time and Join.
    Meeting,
    MeetingPeek,
}

impl View {
    fn grown(self) -> bool {
        !matches!(self, View::Idle | View::Media | View::Download | View::Game | View::Timer | View::Level | View::Meeting | View::Rec)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Grow {
    Compact,
    Peek,
    Open,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum IHit {
    None,
    Body,
    Prev,
    Play,
    Next,
    /// Pull the player off into the floating mini player.
    PopOut,
    /// The Music window (the cover and the title, and the mark beside the pop-out).
    Music,
    /// One of the opened player's page dots (card, vinyl, cassette).
    Dot(u8),
    /// Open the notch panel (tabs: home, control, clipboard…).
    Panel,
    /// Start a timer of this many minutes.
    TimerSet(u16),
    TimerAdd,
    TimerCancel,
    /// Open the notch panel's timer (from the player).
    TimerPanel,
    /// Start or end Focus.
    Focus,
    /// Join the meeting.
    Join,
    /// Ask Momo / jot a note.
    Momo,
    /// Send the sound to the next output (speakers → earbuds → …).
    NextOutput,
    /// Start or stop recording the screen.
    Record,
    CallAnswer,
    CallDecline,
}

impl IHit {
    fn slot(self) -> Option<usize> {
        match self {
            IHit::Prev => Some(0),
            IHit::Play => Some(1),
            IHit::Next => Some(2),
            _ => None,
        }
    }
}

pub(super) struct Island {
    pub hwnd: HWND,
    /// Where a press started (island y), for swiping a message away.
    press_y: Option<f32>,
    /// The call ringing now, when it started, and a call swiped away (by its id).
    call: Option<crate::calls::Call>,
    call_at: Instant,
    call_hidden: Option<u32>,
    /// The volume or brightness being changed: (brightness?, level, muted, when), and
    /// the level drawn (gliding to it).
    level: Option<(bool, f32, bool, Instant)>,
    level_shown: f32,
    /// Apps using the microphone, camera or screen now.
    privacy: Vec<(crate::island_extras::Sense, String)>,
    /// The width of the little lights at the right end (mic, camera, screen, Focus).
    strip_w: f32,
    meeting: Option<crate::island_extras::Meeting>,
    /// The meeting already announced as starting.
    meeting_told: Option<String>,
    /// The last recording saved (its notice opens the folder).
    rec_path: Option<std::path::PathBuf>,
    /// The weather: last refresh, rain already announced, the day the morning card came.
    weather_at: Instant,
    rain_told: bool,
    morning_told: Option<String>,
    layer: Layer,
    w: Spring,
    h: Spring,
    r: Spring,
    /// Vertical offset: negative while it slides away for a fullscreen app.
    drop: Spring,
    grow: Grow,
    view: View,
    view_since: Instant,
    /// When desktop mode began: the hello plays from here.
    hello_at: Option<Instant>,
    /// Size the current view is heading for (width, height, radius).
    target: (f32, f32, f32),
    /// The previous contents, fading out: (view, its size, since).
    leaving: Option<(View, (f32, f32, f32), Instant)>,
    hover: bool,
    hover_at: Option<Instant>,
    leave_at: Option<Instant>,
    tracking: bool,
    hot: IHit,
    pressed: IHit,
    /// Hover highlight of prev / play / next.
    mix: [f32; 3],
    /// Window size in DIPs: (width, height, pill top inside it, margin).
    frame: (f32, f32, f32, f32),
    placed: Option<(i32, i32, i32, i32)>,
    shown: bool,
    accent: (f32, f32, f32),
    accent_to: (f32, f32, f32),
    cover_key: u64,
    backdrop: Option<(u64, ID2D1Bitmap1)>,
    lyrics_key: String,
    lyrics: Option<crate::lyrics::Lyrics>,
    line: Option<usize>,
    prev_line: Option<usize>,
    /// The opened player's page, and when it last changed (for the cross-fade).
    page: u8,
    page_at: Instant,
    line_at: Instant,
    /// Smoothed sound level (0..1).
    glow: f32,
    /// The meter's five bars (bass first), following the music's bands.
    bars: [f32; 5],
    battery: Option<(u8, bool)>,
    battery_at: Instant,
    /// Switched on in settings (off when the top bar is the minimal bar).
    enabled: bool,
    toasts: std::collections::VecDeque<Toast>,
    /// A pause between two toasts, so each one grows out of the pill on its own.
    toast_gap: Option<Instant>,
    download: Option<crate::island_signals::IslandDownloadProgress>,
    /// Smoothed download progress (0..1).
    dl_pct: f32,
    badges: HashMap<String, u32>,
    badges_seeded: bool,
    /// Device toasts shown lately: a device that flaps, or one change Windows
    /// reports several times, shows once.
    devices_seen: HashMap<String, Instant>,
    /// Devices whose card was shown lately.
    arrived: Vec<(crate::bluetooth::BtDevice, Instant)>,
    born: Instant,
    last: Instant,
    pub busy: bool,
    /// Only the music moves it (no animation of its own): fewer pictures will do.
    pub calm: bool,
}

impl Island {
    /// How big it is, while it shows.
    pub(in crate::native_bar) fn spot(&self) -> Option<(f32, f32)> {
        self.shown.then_some((self.w.x, self.h.x))
    }

    /// Something hit it from below: up it goes, flatter and wider for a moment, and back.
    pub(in crate::native_bar) fn pushed(&mut self, push: f32) {
        self.drop.v += 260.0 * push;
        self.h.v += 420.0 * push;
        self.w.v -= 700.0 * push;
        self.busy = true;
    }

    pub(super) fn create(gfx: &Gfx) -> Option<Island> {
        unsafe {
            let hinstance = GetModuleHandleW(None).ok()?;
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
                w!("DesktopHubNativeIsland"),
                w!("Desktop Hub island"),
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
            let Ok(layer) = Layer::over_glass(gfx, hwnd) else {
                let _ = DestroyWindow(hwnd);
                return None;
            };
            let now = Instant::now();
            Some(Island {
                hwnd,
                press_y: None,
                call: None,
                call_at: now,
                call_hidden: None,
                level: None,
                level_shown: 0.0,
                privacy: Vec::new(),
                strip_w: 0.0,
                meeting: None,
                meeting_told: None,
                rec_path: None,
                weather_at: now - Duration::from_secs(50),
                rain_told: false,
                morning_told: None,
                layer,
                w: Spring::at(120.0),
                h: Spring::at(COMPACT_H),
                r: Spring::at(R_CHIP),
                // Drop in from above when desktop mode starts.
                drop: Spring::at(-(COMPACT_H + TOP + 14.0)),
                grow: Grow::Compact,
                view: View::Idle,
                view_since: now,
                hello_at: Some(now),
                target: (120.0, COMPACT_H, R_CHIP),
                leaving: None,
                hover: false,
                hover_at: None,
                leave_at: None,
                tracking: false,
                hot: IHit::None,
                pressed: IHit::None,
                mix: [0.0; 3],
                frame: (0.0, 0.0, 0.0, 0.0),
                placed: None,
                shown: false,
                accent: (1.0, 1.0, 1.0),
                accent_to: (1.0, 1.0, 1.0),
                cover_key: 0,
                backdrop: None,
                lyrics_key: String::new(),
                lyrics: None,
                line: None,
                prev_line: None,
                page: 0,
                page_at: now,
                line_at: now,
                glow: 0.0,
                bars: [0.0; 5],
                battery: battery_now(),
                battery_at: now,
                enabled: true,
                toasts: std::collections::VecDeque::new(),
                toast_gap: None,
                download: None,
                dl_pct: 0.0,
                badges: HashMap::new(),
                badges_seeded: false,
                devices_seen: HashMap::new(),
                arrived: Vec::new(),
                born: now,
                last: now,
                busy: true,
                calm: false,
            })
        }
    }

    pub(super) fn destroy(&self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }

    pub(super) fn is_open(&self) -> bool {
        self.grow == Grow::Open
    }

    fn has_lyrics(&self) -> bool {
        self.lyrics.as_ref().is_some_and(|l| !l.lines.is_empty())
    }

    /// Where pill-local point (x, y) falls, for a view laid out at width `tw`.
    fn hit(&self, x: f32, y: f32) -> IHit {
        let (w, h) = (self.w.x, self.h.x);
        if x < 0.0 || y < 0.0 || x > w || y > h {
            return IHit::None;
        }
        let off = (w - self.target.0) / 2.0;
        for (hit, r) in controls(self.view, self.target.0) {
            if inside(&r, x - off, y) {
                return hit;
            }
        }
        IHit::Body
    }
}

fn battery_now() -> Option<(u8, bool)> {
    unsafe {
        let mut s = SYSTEM_POWER_STATUS::default();
        GetSystemPowerStatus(&mut s).ok()?;
        // 128: no battery; 255: unknown.
        if s.BatteryFlag == 128 || s.BatteryFlag == 255 || s.BatteryLifePercent > 100 {
            return None;
        }
        Some((s.BatteryLifePercent, s.ACLineStatus == 1))
    }
}

/// Buttons of a view laid out at width `w`.
fn controls(view: View, w: f32) -> Vec<(IHit, D2D_RECT_F)> {
    match view {
        View::MediaPeek => {
            let cy = PLAYER_H / 2.0;
            vec![
                (IHit::Prev, rect(w - 114.0, cy - 16.0, 32.0, 32.0)),
                (IHit::Play, rect(w - 80.0, cy - 17.0, 34.0, 34.0)),
                (IHit::Next, rect(w - 46.0, cy - 16.0, 32.0, 32.0)),
                (IHit::PopOut, rect(w - 22.0, 4.0, 18.0, 16.0)),
                (IHit::TimerPanel, rect(w - 44.0, 4.0, 18.0, 16.0)),
                (IHit::Focus, rect(w - 66.0, 4.0, 18.0, 16.0)),
                (IHit::Momo, rect(w - 90.0, 3.0, 20.0, 18.0)),
                (IHit::NextOutput, rect(w - 114.0, 4.0, 18.0, 16.0)),
            ]
        }
        View::GamePeek => vec![(IHit::Play, rect(w - 52.0, 112.0, 34.0, 30.0))],
        View::Call => vec![(IHit::CallDecline, rect(w - 106.0, 15.0, 44.0, 44.0)), (IHit::CallAnswer, rect(w - 56.0, 15.0, 44.0, 44.0))],
        View::TimerPeek => vec![(IHit::TimerAdd, rect(w - 168.0, 24.0, 72.0, 30.0)), (IHit::TimerCancel, rect(w - 88.0, 24.0, 72.0, 30.0))],
        View::IdlePeek => {
            let mut v: Vec<(IHit, D2D_RECT_F)> =
                TIMER_PRESETS.iter().enumerate().map(|(i, &m)| (IHit::TimerSet(m), rect(26.0 + i as f32 * 76.0, 70.0, 68.0, 26.0))).collect();
            v.push((IHit::Focus, rect(26.0 + 3.0 * 76.0, 70.0, 68.0 + 26.0, 26.0)));
            let mut x = 26.0 + 3.0 * 76.0 + 102.0;
            if w > 500.0 {
                v.push((IHit::Momo, rect(x, 70.0, 96.0, 26.0)));
                x += 104.0;
            }
            v.push((IHit::Record, rect(x, 70.0, 80.0, 26.0)));
            v
        }
        View::MeetingPeek => vec![(IHit::Join, rect(w - 86.0, 22.0, 70.0, 30.0))],
        View::RecPeek => vec![(IHit::Record, rect(w - 86.0, 20.0, 70.0, 30.0))],
        View::MediaOpen => {
            let (cx, cy) = (w / 2.0, 198.0);
            let mut v = vec![
                (IHit::Prev, rect(cx - 100.0, cy - 22.0, 44.0, 44.0)),
                (IHit::Play, rect(cx - 27.0, cy - 27.0, 54.0, 54.0)),
                (IHit::Next, rect(cx + 56.0, cy - 22.0, 44.0, 44.0)),
                (IHit::PopOut, rect(w - 32.0, 10.0, 22.0, 22.0)),
                (IHit::Panel, rect(10.0, 10.0, 22.0, 22.0)),
            ];
            for i in 0..PAGES {
                v.push((IHit::Dot(i), dot_rect(w, i)));
            }
            v.push((IHit::Music, rect(w - 60.0, 10.0, 22.0, 22.0)));
            v.push((IHit::Music, rect(24.0, 34.0, w - 48.0, 84.0)));
            v
        }
        _ => Vec::new(),
    }
}

/// Timers you can start from the island (minutes).
const TIMER_PRESETS: [u16; 3] = [5, 15, 25];

fn unix_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// A meeting starts within 15 minutes, or has just begun.
fn meeting_soon(m: &crate::island_extras::Meeting) -> bool {
    let now = unix_now();
    m.start - now <= 15 * 60 && now < m.end && now - m.start <= 10 * 60
}

/// "in 8 min", "now".
fn meeting_when(m: &crate::island_extras::Meeting) -> String {
    let left = m.start - unix_now();
    if left <= 30 {
        "now".into()
    } else {
        format!("in {} min", (left + 59) / 60)
    }
}

/// Time left as 4:05, or 1:02:05 past an hour.
fn left_text(secs: u64) -> String {
    if secs >= 3600 {
        format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
    } else {
        format!("{}:{:02}", secs / 60, secs % 60)
    }
}

/// The opened player's pages: the card, a spinning vinyl, a cassette.
const PAGES: u8 = 3;
const DOTS_Y: f32 = 232.0;

fn dot_rect(w: f32, i: u8) -> D2D_RECT_F {
    let x = w / 2.0 - (PAGES as f32 - 1.0) * 9.0 + i as f32 * 18.0;
    rect(x - 8.0, DOTS_Y - 8.0, 16.0, 16.0)
}

fn fmt_bytes(b: u64) -> String {
    let b = b as f64;
    if b >= 1e9 {
        format!("{:.1} GB", b / 1e9)
    } else if b >= 1e6 {
        format!("{:.0} MB", b / 1e6)
    } else {
        format!("{:.0} KB", (b / 1e3).max(1.0))
    }
}

fn fmt_speed(bps: f64) -> String {
    if bps >= 1e6 {
        format!("{:.1} MB/s", bps / 1e6)
    } else {
        format!("{:.0} KB/s", (bps / 1e3).max(1.0))
    }
}

fn fmt_eta(secs: u64) -> String {
    match secs {
        0..=59 => format!("{secs} s left"),
        60..=3599 => format!("{} min left", (secs + 30) / 60),
        _ => format!("{} h {} min left", secs / 3600, (secs % 3600) / 60),
    }
}

fn device_icon(kind: &str) -> &'static str {
    match kind {
        "Bluetooth" => "bluetooth",
        "Media" | "MEDIA" | "Image" | "Camera" => "camera",
        "DiskDrive" | "Volume" => "drive",
        "AudioEndpoint" => "headphones",
        "HIDClass" | "Keyboard" => "keyboard",
        "Mouse" => "mouse",
        "Net" => "wifi",
        _ => "plug",
    }
}

/// Points along a circle from `start` turning by `sweep` (radians), for arcs.
fn arc(cx: f32, cy: f32, r: f32, start: f32, sweep: f32) -> Vec<(f32, f32)> {
    let n = ((sweep.abs() / std::f32::consts::TAU) * 48.0).ceil().max(2.0) as usize;
    (0..=n)
        .map(|i| {
            let a = start + sweep * i as f32 / n as f32;
            (cx + r * a.cos(), cy + r * a.sin())
        })
        .collect()
}

fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// "03:18", as the video writes times.
fn fmt_time(ms: f32) -> String {
    let s = (ms / 1000.0).max(0.0) as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}

/// Fills `area` with `bmp`, cropped to keep its shape.
fn draw_fill(dc: &ID2D1DeviceContext, bmp: &ID2D1Bitmap1, area: D2D_RECT_F, opacity: f32) {
    let size = unsafe { bmp.GetSize() };
    let (aw, ah) = (area.right - area.left, area.bottom - area.top);
    if aw <= 0.0 || ah <= 0.0 || size.width <= 0.0 || size.height <= 0.0 {
        return;
    }
    let k = (size.width / aw).min(size.height / ah);
    let (sw, sh) = (aw * k, ah * k);
    Gfx::draw_bitmap(dc, bmp, area, opacity, Some(rect((size.width - sw) / 2.0, (size.height - sh) / 2.0, sw, sh)));
}

/// Clips to `area` with `opacity` until `Gfx::pop_clip`.
fn push_shape(gfx: &Gfx, dc: &ID2D1DeviceContext, area: D2D1_ROUNDED_RECT, opacity: f32) -> bool {
    unsafe {
        let Ok(geometry) = gfx.factory.CreateRoundedRectangleGeometry(&area) else { return false };
        let Ok(geometry) = geometry.cast::<ID2D1Geometry>() else { return false };
        let params = D2D1_LAYER_PARAMETERS1 {
            contentBounds: area.rect,
            geometricMask: std::mem::ManuallyDrop::new(Some(geometry)),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(),
            opacity: opacity.clamp(0.0, 1.0),
            opacityBrush: std::mem::ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS1_NONE,
        };
        dc.PushLayer(&params, None);
        let _ = std::mem::ManuallyDrop::into_inner(params.geometricMask);
        true
    }
}

fn text(gfx: &mut Gfx, dc: &ID2D1DeviceContext, s: &str, area: D2D_RECT_F, size: f32, weight: u32, center: bool, color: D2D1_COLOR_F) {
    if let Some(b) = gfx.solid(color) {
        let brush: ID2D1Brush = b.into();
        gfx.draw_text(dc, s, area, size, weight, center, &brush);
    }
}

/// Text ending at `right`.
fn text_right(gfx: &mut Gfx, dc: &ID2D1DeviceContext, s: &str, right: f32, top: f32, h: f32, size: f32, weight: u32, color: D2D1_COLOR_F) {
    let w = gfx.text_width(s, size, weight) + 2.0;
    text(gfx, dc, s, rect(right - w, top, w + 1.0, h), size, weight, false, color);
}

/// Previous / play-pause / next glyphs, solid white as in the video; `u` is half their height.
fn glyph(gfx: &Gfx, dc: &ID2D1DeviceContext, hit: IHit, cx: f32, cy: f32, u: f32, playing: bool, alpha: f32) {
    let Some(b) = gfx.solid(rgba(255, 255, 255, alpha)) else { return };
    let brush: ID2D1Brush = b.into();
    let bar = u * 0.3;
    match hit {
        IHit::Play if playing => unsafe {
            let thick = u * 0.46;
            g_bar(dc, &brush, cx - u * 0.6, cy - u, thick, u * 2.0);
            g_bar(dc, &brush, cx + u * 0.6 - thick, cy - u, thick, u * 2.0);
        },
        IHit::Play => gfx.fill_polygon(dc, &[(cx - u * 0.72, cy - u), (cx + u * 0.98, cy), (cx - u * 0.72, cy + u)], &brush),
        IHit::Next => {
            gfx.fill_polygon(dc, &[(cx - u * 0.95, cy - u * 0.9), (cx + u * 0.5, cy), (cx - u * 0.95, cy + u * 0.9)], &brush);
            unsafe { g_bar(dc, &brush, cx + u * 0.5, cy - u * 0.9, bar, u * 1.8) };
        }
        IHit::Prev => {
            gfx.fill_polygon(dc, &[(cx + u * 0.95, cy - u * 0.9), (cx - u * 0.5, cy), (cx + u * 0.95, cy + u * 0.9)], &brush);
            unsafe { g_bar(dc, &brush, cx - u * 0.5 - bar, cy - u * 0.9, bar, u * 1.8) };
        }
        _ => {}
    }
}

/// A battery outline filled to `pct`, `w` wide, centred on `cy`.
fn battery_glyph(gfx: &Gfx, dc: &ID2D1DeviceContext, x: f32, cy: f32, w: f32, pct: u8, charging: bool) {
    let h = w * 0.5;
    let body = rect(x, cy - h / 2.0, w, h);
    let fill_color = if charging {
        rgba(48, 209, 88, 1.0)
    } else if pct <= 20 {
        rgba(255, 69, 58, 1.0)
    } else {
        rgba(255, 255, 255, 0.92)
    };
    unsafe {
        if let Some(b) = gfx.solid(rgba(255, 255, 255, 0.45)) {
            dc.DrawRoundedRectangle(&rounded(body, h * 0.3), &b, 1.0, None);
            dc.FillRoundedRectangle(&rounded(rect(x + w + 1.0, cy - h * 0.2, 1.6, h * 0.4), 0.8), &b);
        }
        let inner = (w - 3.0) * (pct as f32 / 100.0).clamp(0.06, 1.0);
        if let Some(b) = gfx.solid(fill_color) {
            dc.FillRoundedRectangle(&rounded(rect(x + 1.5, cy - h / 2.0 + 1.5, inner, h - 3.0), h * 0.18), &b);
        }
    }
}

impl Bar {
    fn island_view(&self, isl: &Island) -> View {
        if isl.hello_at.is_some_and(|at| at.elapsed().as_secs_f32() < HELLO_TOTAL) {
            return View::Hello;
        }
        if isl.call.as_ref().is_some_and(|c| Some(c.id) != isl.call_hidden) && !self.fullscreen {
            return View::Call;
        }
        // (headphones coming on bring their own volume: their card stays in front of it)
        let card = isl.toasts.front().is_some_and(|t| t.svg == "device" && t.until.is_some_and(|u| t.dur.saturating_sub(u.saturating_duration_since(Instant::now())) < Duration::from_secs(5)));
        if isl.level.is_some() && !card {
            return View::Level;
        }
        if crate::screen_rec::recording().is_some() && isl.grow != Grow::Open {
            return if isl.grow == Grow::Compact { View::Rec } else { View::RecPeek };
        }
        let grow = isl.grow;
        if grow != Grow::Open {
            if isl.toasts.front().is_some_and(|t| t.until.is_some()) {
                return View::Toast;
            }
            if isl.download.is_some() {
                return if grow == Grow::Compact { View::Download } else { View::DownloadPeek };
            }
            if self.game.is_some() {
                return if grow == Grow::Compact { View::Game } else { View::GamePeek };
            }
            if self.prefs.island_meetings && isl.meeting.as_ref().is_some_and(meeting_soon) {
                return if grow == Grow::Compact { View::Meeting } else { View::MeetingPeek };
            }
            if crate::notch_native::timer().is_some() {
                return if grow == Grow::Compact { View::Timer } else { View::TimerPeek };
            }
        }
        match (self.media.is_some(), grow) {
            (true, Grow::Compact) => View::Media,
            (true, Grow::Peek) => View::MediaPeek,
            (true, Grow::Open) => View::MediaOpen,
            (false, Grow::Compact) => View::Idle,
            (false, _) => View::IdlePeek,
        }
    }

    fn island_size(&mut self, isl: &Island, view: View) -> (f32, f32, f32) {
        match view {
            View::Idle => {
                // one line: the time, the date beside it, the battery
                let (time, date) = self.clock.clone();
                // like a MacBook notch: just the time (and a small battery)
                let _ = date;
                let words = self.gfx.text_width(&time, 11.5, 700);
                let battery = if isl.battery.is_some() { 24.0 } else { 0.0 };
                ((words + 24.0 + battery).clamp(70.0, 120.0), COMPACT_H, R_CHIP)
            }
            View::Media => {
                // the meter on the right; with lyrics, the line being sung beside it,
                // the notch widening to fit each line
                match self.compact_lyric(isl) {
                    // room for the cover (or note), the line and the meter
                    Some(line) => ((self.gfx.text_width(&line, 11.5, 600) + compact_text_left(self.media.as_ref().is_some_and(|m| m.artwork.is_some())) + 56.0).clamp(150.0, 440.0), COMPACT_H, R_CHIP),
                    None => (118.0, COMPACT_H, R_CHIP),
                }
            }
            View::IdlePeek => (if crate::pet::is_running() { 566.0 } else { 462.0 }, 106.0, R_PLAYER),
            View::Level => (if isl.level.is_some_and(|(b, ..)| !b) && crate::bluetooth::audio_now().is_some() { 276.0 } else { 236.0 }, COMPACT_H + 4.0, R_CHIP + 2.0),
            View::Meeting => {
                let t = isl.meeting.as_ref().map(meeting_when).unwrap_or_default();
                (self.gfx.text_width(&t, 11.5, 700) + 48.0, COMPACT_H, R_CHIP)
            }
            View::MeetingPeek => {
                let t = isl.meeting.as_ref().map(|m| m.title.clone()).unwrap_or_default();
                ((self.gfx.text_width(&t, 14.0, 700) + 170.0).clamp(300.0, 430.0), 74.0, R_PLAYER)
            }
            View::Call => {
                let who = isl.call.as_ref().map(|c| c.who.clone()).unwrap_or_default();
                ((self.gfx.text_width(&who, 14.5, 700) + 190.0).clamp(330.0, 420.0), 74.0, R_PLAYER + 4.0)
            }
            View::Timer => (128.0, COMPACT_H, R_CHIP),
            View::Rec => (118.0, COMPACT_H, R_CHIP),
            View::RecPeek => (300.0, 70.0, R_PLAYER),
            View::TimerPeek => (320.0, 78.0, R_PLAYER),
            View::MediaPeek => (330.0, if isl.has_lyrics() { PLAYER_H + 34.0 } else { PLAYER_H }, R_PLAYER),
            View::MediaOpen => (360.0, if isl.page == 0 && isl.has_lyrics() { 304.0 } else { 250.0 }, R_CARD),
            View::Toast => {
                let Some(t) = isl.toasts.front() else { return (300.0, 60.0, R_PLAYER + 2.0) };
                if t.svg == "device" {
                    return (320.0, 168.0, R_CARD);
                }
                let words = self.gfx.text_width(&t.title, 13.5, 700).max(self.gfx.text_width(&t.body, 12.0, 500));
                // a battery at the right needs its own room
                let battery = if t.pct.is_some() && t.svg != "battery" { 70.0 } else { 0.0 };
                ((words + 86.0 + battery).clamp(250.0, 460.0), 60.0, R_PLAYER + 2.0)
            }
            View::Download => (180.0, COMPACT_H, R_CHIP),
            View::DownloadPeek => (300.0, 88.0, R_PLAYER),
            View::Game => {
                let name = self.game.as_ref().map(|g| g.name.clone()).unwrap_or_default();
                ((self.gfx.text_width(&name, 11.0, 700).min(100.0) + 110.0).max(170.0), COMPACT_H, R_CHIP)
            }
            View::GamePeek => (340.0, if self.media.is_some() { 150.0 } else { 116.0 }, R_PLAYER + 2.0),
            View::Hello => {
                // breathing while it says hello
                let t = isl.hello_at.map(|a| a.elapsed().as_secs_f32()).unwrap_or(0.0);
                (196.0 + (t * 2.3).sin() * 5.0, 48.0 + (t * 2.3).sin() * 1.2, R_PLAYER)
            }
        }
    }

    /// Playback position in ms, moving on while it plays.
    fn media_pos(&self) -> Option<f32> {
        let m = self.media.as_ref()?;
        let mut pos = m.position_ms? as f32;
        if m.playing {
            pos += self.media_at.elapsed().as_millis() as f32;
        }
        Some(match m.duration_ms {
            Some(d) if d > 0 => pos.min(d as f32),
            _ => pos,
        })
    }

    /// The music meter and glow want the sound level.
    pub(super) fn island_wants_level(&self) -> bool {
        self.island.as_ref().is_some_and(|i| i.shown && i.enabled && !self.fullscreen)
            && self.media.as_ref().is_some_and(|m| m.playing)
    }

    pub(super) fn island_is_open(&self) -> bool {
        self.island.as_ref().is_some_and(|i| i.is_open())
    }

    /// Steps, places and draws the island.
    pub(super) fn island_frame(&mut self) {
        let Some(mut isl) = self.island.take() else { return };
        isl.busy = self.island_step(&mut isl);
        self.island_place(&mut isl);
        if isl.shown {
            self.island_render(&mut isl);
        }
        self.island = Some(isl);
    }

    fn island_step(&mut self, isl: &mut Island) -> bool {
        let now = Instant::now();
        let dt = now.duration_since(isl.last).as_secs_f32().min(0.05);
        isl.last = now;
        let mut busy = false;
        if let Some(at) = isl.hello_at {
            busy = true; // every frame while it writes
            if now.duration_since(at).as_secs_f32() >= HELLO_TOTAL + 1.0 {
                isl.hello_at = None;
            }
        }

        if now.duration_since(isl.battery_at) > Duration::from_secs(30) {
            isl.battery = battery_now();
            isl.battery_at = now;
        }

        // The track: its colour, backdrop and lyrics.
        self.island_track(isl);

        // Hover grows it; leaving shrinks it (an opened player waits longer).
        if isl.hover {
            if isl.grow == Grow::Compact && !self.fullscreen {
                match isl.hover_at {
                    Some(t) if now.duration_since(t) >= HOVER_GROW => isl.grow = Grow::Peek,
                    Some(_) => busy = true,
                    None => {}
                }
            }
        } else if let Some(t) = isl.leave_at {
            let wait = if isl.grow == Grow::Open { OPEN_IDLE } else { LEAVE_SHRINK };
            if now.duration_since(t) >= wait {
                isl.grow = Grow::Compact;
                isl.leave_at = None;
            } else if isl.grow == Grow::Peek {
                busy = true;
            }
        }
        // (while the big panel is open the island steps aside: one island, not two)
        let panel = crate::notch_native::panel_is_open();
        let hidden = self.fullscreen || !isl.enabled || panel;
        if hidden && isl.grow != Grow::Compact {
            isl.grow = Grow::Compact;
        }
        // Toasts: one at a time, a short pause between them; none over fullscreen apps.
        if hidden {
            // keep an update waiting for you; the rest would be stale by then
            isl.toasts.retain(|t| t.open == Some("update"));
        }
        if let Some(front) = isl.toasts.front_mut() {
            match front.until {
                None if isl.toast_gap.is_none_or(|g| now >= g) => {
                    front.until = Some(now + front.dur);
                    isl.toast_gap = None;
                }
                // Reading it: keep it a little longer.
                Some(t) if isl.hover && t < now + Duration::from_millis(1500) => front.until = Some(now + Duration::from_millis(1500)),
                Some(t) if now >= t => {
                    if isl.toasts.pop_front().is_some_and(|t| t.svg == "device") {
                        self.gfx.devices_done();
                    }
                    isl.toast_gap = Some(now + Duration::from_millis(420));
                }
                _ => {}
            }
            busy |= isl.toast_gap.is_some();
        }
        // a device's picture springs up
        if isl.toasts.front().is_some_and(|t| t.svg == "device" && t.until.is_some_and(|u| t.dur.saturating_sub(u.saturating_duration_since(now)) < Duration::from_millis(1400))) {
            busy = true;
        }
        // Download progress glides to each new reading.
        if let Some(d) = isl.download.as_ref() {
            let to = (d.pct / 100.0).clamp(0.0, 1.0);
            let next = isl.dl_pct + (to - isl.dl_pct) * (1.0 - (-dt * 6.0).exp());
            isl.dl_pct = if (next - to).abs() < 0.001 { to } else { next };
            if isl.dl_pct != to || d.indeterminate {
                busy = true;
            }
        }
        if isl.grow != Grow::Open && self.popover.is_none() {
            self.unhook();
        }

        // the volume / brightness shows a moment after the last change, gliding to it
        if let Some((_, to, _, at)) = isl.level {
            if now.duration_since(at) > Duration::from_millis(1600) {
                isl.level = None;
            } else {
                busy = true;
                isl.level_shown += (to - isl.level_shown) * (1.0 - (-dt * 18.0).exp());
            }
        }
        // a meeting starting: say so once
        if let Some(m) = isl.meeting.clone().filter(|_| self.prefs.island_meetings) {
            let now_s = unix_now();
            if (m.start - now_s) <= 60 && now_s - m.start < 300 && isl.meeting_told.as_deref() != Some(m.id.as_str()) {
                isl.meeting_told = Some(m.id.clone());
                isl.toasts.push_back(Toast {
                    icon: None,
                    svg: "calendar",
                    title: "Starting now".into(),
                    body: m.title.clone(),
                    tint: (255, 105, 97),
                    dur: Duration::from_secs(6),
                    until: None,
                open: None,
                pct: None,
                });
            }
        }
        // the weather: kept fresh; rain coming; the morning card
        if self.prefs.island_weather && now.duration_since(isl.weather_at) > Duration::from_secs(60) {
            isl.weather_at = now;
            crate::native_bar::live::refresh_for_island(&self.prefs.live_city);
            if let Some(w) = crate::native_bar::live::island_weather() {
                match w.rain_in {
                    Some(m) if m <= 30 && !isl.rain_told && !w.raining => {
                        isl.rain_told = true;
                        isl.toasts.push_back(Toast {
                            icon: None,
                            svg: "weather",
                            title: format!("Rain in about {m} min"),
                            body: format!("{} {}° now · take an umbrella", w.icon, w.temp),
                            tint: (125, 211, 252),
                            dur: Duration::from_secs(6),
                            until: None,
                            open: None,
                            pct: None,
                        });
                    }
                    None if !w.raining => isl.rain_told = false,
                    _ => {}
                }
                use chrono::Timelike;
                let local = chrono::Local::now();
                let today = local.format("%Y-%m-%d").to_string();
                if (6..12).contains(&local.hour()) && isl.morning_told.as_deref() != Some(today.as_str()) {
                    let seen = self.app.try_state::<crate::db::DbState>().and_then(|db| crate::db::get_setting(&db.lock(), "island_morning").ok());
                    if seen.as_deref() != Some(today.as_str()) {
                        if let Some(db) = self.app.try_state::<crate::db::DbState>() {
                            let _ = crate::db::set_setting(&db.lock(), "island_morning", &today);
                        }
                        isl.toasts.push_back(Toast {
                            icon: None,
                            svg: "weather",
                            title: "Good morning".into(),
                            body: format!("{} {}° now, up to {}° · rain {}%", w.icon, w.temp, w.max, w.rain),
                            tint: (255, 214, 10),
                            dur: Duration::from_secs(7),
                            until: None,
                            open: None,
                            pct: None,
                        });
                    }
                    isl.morning_told = Some(today);
                }
            }
        }
        // a recording ended: where it went
        if let Some(done) = crate::screen_rec::take_done() {
            let (title, body, open) = match &done {
                Ok(p) => ("Recording saved", p.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default(), Some("rec")),
                Err(e) => ("Recording stopped", e.chars().take(80).collect(), None),
            };
            isl.rec_path = done.ok();
            isl.toasts.push_back(Toast { icon: None, svg: "camera", title: title.into(), body, tint: (255, 105, 97), dur: Duration::from_secs(6), until: None, open, pct: None });
        }
        // the little lights at the right end
        let lights = isl.privacy.len() as f32 + if crate::island_extras::focus_on() { 1.3 } else { 0.0 };
        isl.strip_w = if lights > 0.0 { 16.0 + lights * 11.0 } else { 0.0 };

        let view = self.island_view(isl);
        if view != isl.view {
            isl.leaving = Some((isl.view, isl.target, now));
            isl.view = view;
            isl.view_since = now;
            isl.hot = IHit::None;
        }
        let mut target = self.island_size(isl, view);
        if !view.grown() && view != View::Level {
            target.0 += isl.strip_w;
        }
        isl.target = target;

        // Growing overshoots a little; shrinking settles without bouncing.
        let growing = target.0 * target.1 > isl.w.x * isl.h.x;
        let (k, c) = if growing { (300.0, 23.0) } else { (430.0, 39.0) };
        busy |= isl.w.step(target.0, dt, k, c);
        busy |= isl.h.step(target.1, dt, k, c);
        busy |= isl.r.step(target.2, dt, k, c);
        let away = -(isl.h.x + TOP + 14.0);
        busy |= isl.drop.step(if hidden { away } else { 0.0 }, dt, 240.0, 29.0);

        if isl.leaving.is_some_and(|(_, _, t)| now.duration_since(t).as_secs_f32() > FADE_OUT) {
            isl.leaving = None;
        }
        if isl.leaving.is_some() || now.duration_since(isl.view_since).as_secs_f32() < FADE_IN_DELAY + FADE_IN {
            busy = true;
        }

        for (i, hit) in [IHit::Prev, IHit::Play, IHit::Next].into_iter().enumerate() {
            let to = if isl.hot == hit { 1.0 } else { 0.0 };
            let next = isl.mix[i] + (to - isl.mix[i]) * (1.0 - (-dt * 20.0).exp());
            isl.mix[i] = if (next - to).abs() < 0.004 { to } else { next };
            if isl.mix[i] != to {
                busy = true;
            }
        }

        let playing = self.media.as_ref().is_some_and(|m| m.playing);
        let heard = playing && LEVEL_ON.load(Ordering::SeqCst) && BANDS_ON.load(Ordering::SeqCst);
        // the glow swells on the kick when the bands are heard, else with the loudness
        let level = if heard {
            f32::from_bits(BANDS[5].load(Ordering::SeqCst)) * 0.5
        } else if playing && LEVEL_ON.load(Ordering::SeqCst) {
            f32::from_bits(LEVEL.load(Ordering::SeqCst))
        } else {
            0.0
        };
        let rate = if level > isl.glow { 24.0 } else { if heard { 6.0 } else { 5.0 } };
        isl.glow += (level - isl.glow) * (1.0 - (-dt * rate).exp());
        // each bar jumps up with its band and falls back a little slower
        for i in 0..5 {
            let to = if heard { f32::from_bits(BANDS[i].load(Ordering::SeqCst)) } else { -1.0 };
            if to < 0.0 {
                isl.bars[i] = -1.0; // not heard: the meter falls back to the loudness
                continue;
            }
            let from = isl.bars[i].max(0.0);
            // up quickly (a hit is a hit), down gently: lively, not nervous
            let r = if to > from { 22.0 } else { 6.5 };
            isl.bars[i] = from + (to - from) * (1.0 - (-dt * r).exp());
        }

        let k = 1.0 - (-dt * 4.0).exp();
        let a = &mut isl.accent;
        let t = isl.accent_to;
        *a = (a.0 + (t.0 - a.0) * k, a.1 + (t.1 - a.1) * k, a.2 + (t.2 - a.2) * k);
        if (a.0 - t.0).abs() + (a.1 - t.1).abs() + (a.2 - t.2).abs() > 0.01 {
            busy = true;
        }

        // The lyric line under the playhead.
        if let (Some(lyrics), Some(pos)) = (isl.lyrics.as_ref(), self.media_pos()) {
            let line = lyrics.lines.iter().rposition(|l| l.at_ms as f32 <= pos);
            if line != isl.line {
                isl.prev_line = isl.line;
                isl.line = line;
                isl.line_at = now;
            }
        }
        if now.duration_since(isl.line_at).as_secs_f32() < LINE_MOVE {
            busy = true;
        }

        // While it plays and shows, the meter, glow and lyrics keep moving.
        isl.calm = !busy;
        if playing && isl.shown && !hidden {
            busy = true;
            spawn_level_thread();
        } else if !self.popover.as_ref().is_some_and(|p| p.kind == Kind::Music) && !self.glow_wants_level() && !words_listen() {
            // Nothing shows the level now: let its reader stop.
            LEVEL_ON.store(false, Ordering::SeqCst);
        }
        if self.badge.as_ref().is_some_and(|(h, _, _)| *h == Hit::Music) {
            busy = true;
            isl.calm = false;
        }
        // a call rings: its rings keep going out (for a minute at most)
        if isl.view == View::Call {
            busy = true;
            isl.calm = false;
            if now.duration_since(isl.call_at) > Duration::from_secs(70) {
                isl.call = None;
            }
        }
        busy
    }

    /// Notices a new track: takes its colour, drops the old backdrop, looks up lyrics.
    fn island_track(&mut self, isl: &mut Island) {
        let Some(media) = self.media.clone() else {
            isl.accent_to = (1.0, 1.0, 1.0);
            return;
        };
        let cover_key = media.artwork.as_deref().map(hash).unwrap_or(0);
        if cover_key != isl.cover_key {
            isl.cover_key = cover_key;
            isl.backdrop = None;
            let accent = media
                .artwork
                .as_deref()
                .and_then(data_uri_bytes)
                .and_then(|bytes| self.gfx.accent_of(&bytes));
            isl.accent_to = accent.map(|(r, g, b)| (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)).unwrap_or((1.0, 1.0, 1.0));
        }
        let artist = media.artist.clone().unwrap_or_default();
        let key = format!("{}\u{1}{}", media_title(&media).as_str(), artist.trim());
        if key != isl.lyrics_key {
            if !isl.lyrics_key.is_empty() {
                crate::momo_link::send("new_song");
            }
            isl.lyrics_key = key.clone();
            isl.lyrics = None;
            isl.line = None;
            isl.prev_line = None;
            if self.prefs.lyrics && !artist.trim().is_empty() {
                let (title, duration) = (media.title.clone(), media.duration_ms.map(|d| d.max(0) as u64));
                std::thread::spawn(move || {
                    let found = crate::lyrics::lookup(title.trim(), artist.trim(), duration);
                    if let Ok(mut slot) = LYRICS_IN.lock() {
                        *slot = Some((key, found));
                    }
                    post(WM_APP_WAKE);
                });
            }
        }
    }

    /// Reads whether the island is on (the top bar setting), after a settings change.
    pub(super) fn island_reload(&mut self) {
        let on = setting(&self.app, "shell_top_bar").map(|v| v != "minimal_bar").unwrap_or(true);
        ISLAND_ON.store(on, Ordering::SeqCst);
        if let Some(isl) = self.island.as_mut() {
            isl.enabled = on;
            isl.busy = true;
        }
    }

    /// Downloads, device events and notification badges from the feeds.
    pub(super) fn island_take_feed(&mut self) {
        let Some(inc) = INCOMING.lock().ok().and_then(|mut s| s.take()) else { return };
        let Some(isl) = self.island.as_mut() else { return };
        if let Some(d) = inc.download {
            let d = d.filter(|d| d.indeterminate || d.pct < 100.0);
            if d.is_some() && isl.download.is_none() {
                isl.dl_pct = 0.0;
            }
            if d.is_none() && isl.download.as_ref().is_some_and(|p| p.pct >= 90.0) {
                crate::momo_link::send("download_done");
            }
            isl.download = d;
        }
        if let Some(v) = inc.volume {
            // not while the bar's own volume slider is open: it shows the level already
            if self.popover.is_none() {
                if isl.level.is_none() {
                    isl.level_shown = v.0;
                }
                isl.level = Some((false, v.0, v.1, Instant::now()));
            }
        }
        if let Some(b) = inc.brightness {
            let b = b.min(100) as f32 / 100.0;
            if isl.level.is_none() {
                isl.level_shown = b;
            }
            isl.level = Some((true, b, false, Instant::now()));
        }
        if let Some(p) = inc.privacy {
            isl.privacy = p;
        }
        if let Some(m) = inc.meeting {
            isl.meeting = m;
        }
        if inc.power {
            let was = isl.battery.map(|(_, c)| c).unwrap_or(true);
            isl.battery = battery_now();
            isl.battery_at = Instant::now();
            if let Some((pct, true)) = isl.battery {
                if !was {
                    isl.toasts.push_back(Toast { icon: None, svg: "battery", title: "Charging".into(), body: format!("{pct}%"), tint: (48, 209, 88), dur: Duration::from_millis(2600), until: None, open: None, pct: Some(pct) });
                }
            }
        }
        if inc.probe_charge {
            isl.toasts.push_back(Toast { icon: None, svg: "battery", title: "Charging".into(), body: "76%".into(), tint: (48, 209, 88), dur: Duration::from_millis(2600), until: None, open: None, pct: Some(76) });
        }
        for (name, pct) in inc.earbuds {
            isl.toasts.push_back(Toast {
                icon: None,
                svg: "headphones",
                title: "Connected".into(),
                body: name,
                tint: (143, 212, 168),
                dur: Duration::from_secs(4),
                until: None,
                open: None,
                pct,
            });
        }
        for d in inc.arrived {
            // (Windows tells of one device twice: as a device, and as a place for the sound)
            isl.arrived.retain(|(_, at)| at.elapsed() < Duration::from_secs(3600));
            // (a mouse or a keyboard falls asleep and wakes all day: once an hour is enough)
            let calm = if d.kind == "audio" || d.look().is_pad() { 20 } else { 3600 };
            if isl.arrived.iter().any(|(o, at)| crate::bluetooth::key(&o.name) == crate::bluetooth::key(&d.name) && at.elapsed() < Duration::from_secs(calm)) {
                continue;
            }
            isl.arrived.retain(|(o, _)| o.name != d.name);
            isl.toasts.push_back(Toast { icon: Some(d.name.clone()), svg: "device", title: d.name.clone(), body: String::new(), tint: (255, 255, 255), dur: Duration::from_secs(if d.kind == "audio" { 9 } else { 6 }), until: None, open: None, pct: None });
            isl.arrived.push((d, Instant::now()));
        }
        for (title, body) in inc.momo {
            isl.toasts.push_back(Toast { icon: None, svg: "momo", title, body, tint: (255, 179, 64), dur: Duration::from_secs(7), until: None, open: None, pct: None });
        }
        if let Some(text) = inc.clip.filter(|_| self.prefs.island_clip) {
            let short: String = text.chars().take(70).collect();
            // a new copy replaces a "Copied" still showing
            isl.toasts.retain(|t| t.svg != "copy" || t.title != "Copied");
            isl.toasts.push_back(Toast {
                icon: None,
                svg: "copy",
                title: "Copied".into(),
                body: if text.chars().count() > 70 { format!("{short}…") } else { short },
                tint: (125, 211, 252),
                dur: Duration::from_millis(2200),
                until: None,
                open: Some("clipboard"),
                pct: None,
            });
        }
        if let Some(call) = inc.call.map(|c| c.filter(|_| self.prefs.island_calls)) {
            if call.is_some() {
                crate::momo_link::send("notify");
                isl.call_at = Instant::now();
            }
            isl.call = call;
        }
        for (title, body, svg, action) in inc.actions {
            isl.toasts.push_back(Toast {
                icon: None,
                svg,
                title,
                body,
                tint: (120, 200, 255),
                dur: Duration::from_secs(12),
                until: None,
                open: Some(action),
                pct: None,
            });
        }
        for (title, body, svg) in inc.notes {
            crate::momo_link::send("notify");
            isl.toasts.push_back(Toast {
                icon: None,
                svg,
                title,
                body,
                tint: (196, 181, 253),
                dur: Duration::from_secs(3),
                until: None,
                open: None,
                pct: None,
            });
        }
        let now = Instant::now();
        isl.devices_seen.retain(|_, at| now.duration_since(*at) < Duration::from_secs(30));
        for e in inc.hardware {
            let key = format!("{}|{}|{}", e.event, e.kind, e.device);
            if isl.devices_seen.insert(key, now).is_some() {
                continue;
            }
            let connected = e.event == "connected";
            if connected {
                crate::momo_link::send("usb");
            }
            // earbuds and headsets: a card with their battery, once Windows knows it
            if connected && matches!(e.kind.as_str(), "AudioEndpoint" | "Bluetooth") {
                let name = e.device.clone();
                std::thread::spawn(move || {
                    // read the devices again; the card comes as soon as it is known, and its
                    // batteries on it once they are heard
                    crate::bluetooth::refresh_now();
                    for _ in 0..10 {
                        std::thread::sleep(Duration::from_millis(500));
                        if let Some(d) = crate::bluetooth::find(&name) {
                            return device_card(d);
                        }
                    }
                    incoming(|inc| inc.earbuds.push((name, None)));
                });
                continue;
            }
            // a controller, a mouse, a keyboard: if it is a wireless one, its card
            if connected && matches!(e.kind.as_str(), "HIDClass" | "Mouse" | "Keyboard") {
                crate::bluetooth::refresh_now();
            }
            // (no name of its own: nothing to say)
            if e.device == e.kind {
                continue;
            }
            isl.toasts.push_back(Toast {
                icon: None,
                svg: device_icon(&e.kind),
                title: if connected { "Connected" } else { "Disconnected" }.into(),
                body: e.device,
                tint: if connected { (143, 212, 168) } else { (255, 176, 122) },
                dur: Duration::from_secs(4),
                until: None,
                open: None,
                pct: None,
            });
        }
        if let Some(badges) = inc.badges {
            let mut seen = HashMap::new();
            for b in badges {
                let before = isl.badges.get(&b.app_id).copied().unwrap_or(0);
                let words = format!("{} {}", b.latest_title.as_deref().unwrap_or(""), b.latest_body.as_deref().unwrap_or(""));
                // a ringing call shows as a call, not as a message too
                if isl.badges_seeded && b.count > before && !crate::calls::is_call_text(&words) && crate::island_extras::focus_on() {
                    // Focus: it waits, counted, for the summary at the end
                    crate::island_extras::focus_hold(&b.app_name, b.count - before);
                } else if isl.badges_seeded && b.count > before && !crate::calls::is_call_text(&words) {
                    crate::momo_link::send("notify");
                    let nonempty = |s: Option<String>| s.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
                    let body = nonempty(b.latest_body.clone()).unwrap_or_else(|| {
                        if b.count > 1 { format!("{} new notifications", b.count) } else { "New notification".into() }
                    });
                    isl.toasts.push_back(Toast {
                        icon: b.icon.clone(),
                        svg: "bell",
                        title: nonempty(b.latest_title.clone()).unwrap_or_else(|| b.app_name.clone()),
                        body,
                        tint: (255, 255, 255),
                        dur: Duration::from_secs(5),
                        until: None,
                open: None,
                pct: None,
                    });
                }
                seen.insert(b.app_id, b.count);
            }
            isl.badges = seen;
            isl.badges_seeded = true;
        }
        // A burst keeps only the first few.
        isl.toasts.truncate(4);
        isl.busy = true;
    }

    /// Lyrics arrived from the worker.
    pub(super) fn island_take_lyrics(&mut self) {
        let Some((key, lyrics)) = LYRICS_IN.lock().ok().and_then(|mut s| s.take()) else { return };
        if let Some(isl) = self.island.as_mut() {
            if isl.lyrics_key == key {
                isl.lyrics = lyrics.filter(|l| !l.instrumental && !l.lines.is_empty());
                isl.busy = true;
            }
        }
    }

    fn island_place(&mut self, isl: &mut Island) {
        let s = self.scale;
        let grown = isl.view.grown() || isl.leaving.is_some_and(|(v, _, _)| v.grown()) || isl.h.x > COMPACT_H + 1.0;
        let playing = self.media.as_ref().is_some_and(|m| m.playing);
        let m = if grown { MARGIN } else if playing { 16.0 } else { 0.0 };
        let pad = 0.0;
        let slack = if isl.busy { 1.08 } else { 1.0 };
        let w = isl.w.x.max(isl.target.0) * slack + 2.0 * m + 2.0 * EAR;
        let h = pad + isl.h.x.max(isl.target.1) * slack + m;
        let (fw, fh, fpad, fm) = isl.frame;
        let settled = !isl.busy;
        if w > fw || h > fh || pad != fpad || m != fm || (settled && ((w - fw).abs() > 0.5 || (h - fh).abs() > 0.5)) {
            isl.frame = (w, h, pad, m);
        }
        let (fw, fh, fpad, _) = isl.frame;
        let away = (self.fullscreen || !isl.enabled || crate::notch_native::panel_is_open()) && isl.drop.v == 0.0 && isl.drop.x < -isl.h.x;
        let cx = (self.mon.left + self.mon.right) / 2;
        let pw = (fw * s).ceil() as i32;
        let ph = (fh * s).ceil() as i32;
        let left = cx - pw / 2;
        let top = self.mon.top + ((TOP + isl.drop.x - fpad) * s).round() as i32;
        unsafe {
            if away {
                if isl.shown {
                    let _ = ShowWindow(isl.hwnd, SW_HIDE);
                    isl.shown = false;
                    isl.placed = None;
                }
                return;
            }
            let place = (left, top, pw, ph);
            if isl.placed != Some(place) || !isl.shown {
                let flags = SWP_NOACTIVATE | if isl.shown { SET_WINDOW_POS_FLAGS(0) } else { SWP_SHOWWINDOW };
                let _ = SetWindowPos(isl.hwnd, Some(HWND_TOPMOST), left, top, pw, ph, flags);
                if isl.placed.is_none_or(|p| (p.2, p.3) != (pw, ph)) {
                    // (it may reach over another window now)
                    post(super::clear::WM_APP_WINDOWS);
                }
                isl.placed = Some(place);
                isl.shown = true;
            }
        }
        // Fade while it slides away.
        let span = isl.h.x + TOP + 14.0;
        isl.layer.set_opacity(((span + isl.drop.x) / span).clamp(0.0, 1.0));
    }

    fn island_render(&mut self, isl: &mut Island) {
        let s = self.scale;
        let (fw, fh, _, _) = isl.frame;
        let (pw, ph) = ((fw * s).ceil() as u32, (fh * s).ceil() as u32);
        self.island_edges(isl, false);
        let Ok(dc) = isl.layer.begin(&self.gfx, pw, ph, s) else { return };
        self.island_paint(isl, &dc);
        let _ = isl.layer.end(&self.gfx);
    }

    /// Its bent edges: down its sides and along its bottom (its top is the screen's edge).
    pub(super) fn island_edges(&mut self, isl: &mut Island, fresh: bool) -> bool {
        if !self.island_clear() {
            self.clear.none(super::clear::ISLAND, &mut isl.layer);
            return false;
        }
        let Some((left, top, pw, ph)) = isl.placed else { return false };
        let s = self.scale;
        let (fw, _, pad, _) = isl.frame;
        let (w, h) = (isl.w.x.max(2.0), isl.h.x.max(2.0));
        let r = isl.r.x.clamp(0.0, h / 2.0);
        let deep = (h * 0.38).min(24.0);
        let over = deep + r + 4.0;
        let rim = crate::native_hub::lens::Rim { r: [(fw / 2.0 - w / 2.0) * s, (pad - over) * s, w * s, (h + over) * s], radius: r * s, deep: deep * s, clip: None };
        let win = RECT { left, top, right: left + pw, bottom: top + ph };
        self.clear.draw(&self.gfx, super::clear::ISLAND, &mut isl.layer, isl.hwnd, &self.mon, win, rim, None, fresh)
    }

    /// The video's "black glass": a dark body, the cover spread through it (blurred
    /// in the player, sharp and fading in from the right in the chip), a gloss over
    /// the upper half and a bright rim along the top edge.
    fn island_paint(&mut self, isl: &mut Island, dc: &ID2D1DeviceContext) {
        let (fw, _, pad, m) = isl.frame;
        let (w, h) = (isl.w.x.max(2.0), isl.h.x.max(2.0));
        let r = isl.r.x.clamp(0.0, h / 2.0);
        let x0 = fw / 2.0 - w / 2.0;
        let y0 = pad;
        let area = rect(x0, y0, w, h);
        // Only the bottom corners are round: the top is the screen's edge.
        let shape = rounded(area, r);
        let playing = self.media.as_ref().is_some_and(|m| m.playing);
        let ac = isl.accent;
        let accent = |a: f32| rgba((ac.0 * 255.0) as u8, (ac.1 * 255.0) as u8, (ac.2 * 255.0) as u8, a);
        let view = isl.view;
        let cover = if matches!(view, View::Media | View::MediaPeek | View::MediaOpen) { self.cover_bitmap() } else { None };

        // The blurred cover behind the player and the card (made once per cover).
        if matches!(view, View::MediaPeek | View::MediaOpen) && isl.backdrop.as_ref().map(|(k, _)| *k) != Some(isl.cover_key) {
            isl.backdrop = cover.as_ref().and_then(|c| self.gfx.blurred(c, 440.0, 300.0, 18.0)).map(|b| (isl.cover_key, b));
        }

        // Its colour (taskbar settings → Island): black, the cover's colours (easing from
        // song to song), the bar's theme, clear glass, or a colour of your choice.
        let pick = self.prefs.island.clone();
        let glass = self.island_clear();
        let body_rgb: (u8, u8, u8) = match pick.as_str() {
            "cover" if self.media.is_some() => ((ac.0 * 150.0) as u8, (ac.1 * 150.0) as u8, (ac.2 * 150.0) as u8),
            "theme" => (self.th.surface.0, self.th.surface.1, self.th.surface.2),
            id => super::popover::SETTINGS_ISLANDS
                .iter()
                .find(|(k, _, _)| *k == id && !matches!(*k, "cover" | "theme" | "glass"))
                .map(|(_, _, c)| *c)
                .unwrap_or((0, 0, 0)),
        };
        // clear glass: what is behind shows as it is, with enough tint for its white writing
        let thick = self.clear.thick(super::clear::ISLAND);
        let tint = |k: f32| if crate::native_hub::ui::bright() { rgba(8, 28, 76, thick * k) } else { rgba(0, 40, 112, thick * k) };
        let g = &self.gfx;
        let dark = |a: f32| rgba(14, 14, 19, a);
        unsafe {
            // The colour pulse: a glow in the cover's colour that swells with the music.
            if playing {
                let beat = (isl.glow * 1.9).min(1.0);
                let strength = 0.06 + 0.42 * beat;
                let reach = 3.0 + 3.2 * beat;
                for i in 1..=5 {
                    let e = i as f32 * reach;
                    let a = strength * (1.0 - i as f32 / 6.0).powi(2);
                    let rr = rounded(rect(x0 - e, y0 - e, w + 2.0 * e, h + 2.0 * e), r + e);
                    if let Some(b) = g.solid(accent(a)) {
                        dc.FillRoundedRectangle(&rr, &b);
                    }
                }
            }
            // The notch: matte black, square top flush with the screen, round bottom
            // corners, and concave ears curving out into the top edge.
            if let Some(b) = g.solid(rgba(body_rgb.0, body_rgb.1, body_rgb.2, 1.0)) {
                if let Ok(path) = g.factory.CreatePathGeometry() {
                    if let Ok(sink) = path.Open() {
                        use windows::Win32::Graphics::Direct2D::Common::{D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED, D2D_SIZE_F};
                        use windows::Win32::Graphics::Direct2D::{D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_SMALL, D2D1_SWEEP_DIRECTION_CLOCKWISE, D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE};
                        let e = EAR.min(h / 2.0);
                        let rr = r.min(h - e).max(0.0);
                        let (l, rt, b2) = (x0, x0 + w, y0 + h);
                        let arc = |sink: &windows::Win32::Graphics::Direct2D::ID2D1GeometrySink, to: (f32, f32), radius: f32, cw: bool| {
                            sink.AddArc(&D2D1_ARC_SEGMENT {
                                point: Vector2 { X: to.0, Y: to.1 },
                                size: D2D_SIZE_F { width: radius, height: radius },
                                rotationAngle: 0.0,
                                sweepDirection: if cw { D2D1_SWEEP_DIRECTION_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE },
                                arcSize: D2D1_ARC_SIZE_SMALL,
                            });
                        };
                        sink.BeginFigure(Vector2 { X: l - e, Y: y0 }, D2D1_FIGURE_BEGIN_FILLED);
                        sink.AddLine(Vector2 { X: rt + e, Y: y0 });
                        arc(&sink, (rt, y0 + e), e, false);
                        sink.AddLine(Vector2 { X: rt, Y: b2 - rr });
                        arc(&sink, (rt - rr, b2), rr, true);
                        sink.AddLine(Vector2 { X: l + rr, Y: b2 });
                        arc(&sink, (l, b2 - rr), rr, true);
                        sink.AddLine(Vector2 { X: l, Y: y0 + e });
                        arc(&sink, (l - e, y0), e, false);
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        if sink.Close().is_ok() {
                            match glass {
                                true => {
                                    // (clearer toward its lower edge, where it bends)
                                    if let Some(v) = g.gradient((0.0, y0), (0.0, y0 + h), &[(0.0, tint(1.1)), (0.7, tint(1.0)), (1.0, tint(0.85))]) {
                                        dc.FillGeometry(&path, &v, None);
                                    }
                                    if let Some(rim) = g.solid(rgba(255, 255, 255, 0.38)) {
                                        dc.DrawGeometry(&path, &rim, 1.0, None);
                                    }
                                }
                                false => dc.FillGeometry(&path, &b, None),
                            }
                        }
                    }
                }
            }
            if g.push_rounded_clip(dc, shape) {
                match (view, &isl.backdrop, &cover) {
                    // The chip: the cover itself, fading in from the right.
                    (View::Media, _, Some(bmp)) => {
                        // a tiny square cover on the left, like the notch apps
                        let side = h - 8.0;
                        let art = rect(x0 + 9.0, y0 + 4.0, side, side);
                        let size = bmp.GetSize();
                        let k = size.width.min(size.height);
                        if g.push_rounded_clip(dc, rounded(art, 5.0)) {
                            Gfx::draw_bitmap(dc, bmp, art, 1.0, Some(rect((size.width - k) / 2.0, (size.height - k) / 2.0, k, k)));
                            Gfx::pop_clip(dc);
                        }
                        let _ = dark;
                    }
                    // The player: the blurred cover across the whole glass, darker
                    // behind the words.
                    (View::MediaPeek, Some((_, bmp)), _) => {
                        draw_fill(dc, bmp, area, 0.95);
                        if let Some(b) = g.gradient((x0, 0.0), (x0 + w, 0.0), &[
                            (0.0, dark(0.78)),
                            (0.42, dark(0.42)),
                            (0.75, dark(0.38)),
                            (1.0, dark(0.58)),
                        ]) {
                            dc.FillRectangle(&area, &b);
                        }
                    }
                    // The card: frosted cover, light at the top, deeper toward the lyrics.
                    (View::MediaOpen, Some((_, bmp)), _) => {
                        let open = ((h - 90.0) / 120.0).clamp(0.0, 1.0);
                        draw_fill(dc, bmp, area, open);
                        if let Some(b) = g.gradient((0.0, y0), (0.0, y0 + h), &[
                            (0.0, rgba(24, 24, 32, 0.22)),
                            (0.5, rgba(16, 16, 22, 0.38)),
                            (1.0, rgba(10, 10, 14, 0.6)),
                        ]) {
                            dc.FillRectangle(&area, &b);
                        }
                    }
                    _ => {}
                }
                Gfx::pop_clip(dc);
            }
            let _ = accent;
        }

        // Contents: the old ones fade out, the new ones rise in.
        let now = Instant::now();
        if let Some((view, size, since)) = isl.leaving {
            let a = 1.0 - (now.duration_since(since).as_secs_f32() / FADE_OUT).clamp(0.0, 1.0);
            self.island_contents(isl, dc, shape, view, size, a, 1.0 - 0.03 * (1.0 - a), 0.0);
        }
        let t = now.duration_since(isl.view_since).as_secs_f32();
        let a = ease_out((t - FADE_IN_DELAY) / FADE_IN);
        if a > 0.0 {
            let (view, size) = (isl.view, isl.target);
            self.island_contents(isl, dc, shape, view, size, a, 0.95 + 0.05 * a, (1.0 - a) * 7.0);
        }
    }

    /// Draws `view`'s contents laid out at `size`, centred in the current shape.
    #[allow(clippy::too_many_arguments)]
    fn island_contents(
        &mut self,
        isl: &Island,
        dc: &ID2D1DeviceContext,
        shape: D2D1_ROUNDED_RECT,
        view: View,
        size: (f32, f32, f32),
        alpha: f32,
        scale: f32,
        rise: f32,
    ) {
        if alpha <= 0.01 || !push_shape(&self.gfx, dc, shape, alpha) {
            return;
        }
        let (tw, th, _) = size;
        // the lights at the right end take their strip off the content
        let strip = if !view.grown() && view != View::Level { isl.strip_w } else { 0.0 };
        let full_w = tw;
        let tw = tw - strip;
        let x = shape.rect.left + ((shape.rect.right - shape.rect.left) - tw) / 2.0;
        let y = shape.rect.top;
        let mut base = Matrix3x2::identity();
        unsafe {
            dc.GetTransform(&mut base);
            let origin = Vector2 { X: tw / 2.0, Y: th.min(80.0) / 2.0 };
            let place = Matrix3x2::scale_around(scale, scale, origin) * Matrix3x2::translation(x, y + rise);
            dc.SetTransform(&(place * base));
        }
        match view {
            View::Idle => self.paint_island_idle(isl, dc, tw),
            View::IdlePeek => self.paint_island_idle_peek(isl, dc, tw),
            View::Media => self.paint_island_media(isl, dc, tw),
            View::MediaPeek => self.paint_island_peek(isl, dc, tw),
            View::MediaOpen => self.paint_island_open(isl, dc, tw),
            View::Toast => self.paint_island_toast(isl, dc, tw),
            View::Download => self.paint_island_download(isl, dc, tw),
            View::DownloadPeek => self.paint_island_download_peek(isl, dc, tw),
            View::Game => self.paint_island_game(dc, tw),
            View::GamePeek => self.paint_island_game_peek(isl, dc, tw),
            View::Hello => self.paint_island_hello(isl, dc, tw),
            View::Call => self.paint_island_call(isl, dc, tw),
            View::Timer => self.paint_island_timer(dc, tw),
            View::TimerPeek => self.paint_island_timer_peek(isl, dc, tw),
            View::Level => self.paint_island_level(isl, dc, tw),
            View::Rec => self.paint_island_rec(isl, dc, tw, false),
            View::RecPeek => self.paint_island_rec(isl, dc, tw, true),
            View::Meeting => self.paint_island_meeting(isl, dc, tw),
            View::MeetingPeek => self.paint_island_meeting_peek(isl, dc, tw),
        }
        if strip > 0.0 {
            self.paint_island_lights(isl, dc, full_w - strip);
        }
        unsafe {
            dc.SetTransform(&base);
        }
        Gfx::pop_clip(dc);
    }

    /// Time over date, like the clock chip in the video, and the battery.
    /// "hello", "bonjour", "hola" writing themselves out, a glint riding the pen.
    fn paint_island_hello(&mut self, isl: &Island, dc: &ID2D1DeviceContext, tw: f32) {
        let t = isl.hello_at.map(|a| a.elapsed().as_secs_f32()).unwrap_or(HELLO_TOTAL) - HELLO_DELAY;
        if t < 0.0 {
            return;
        }
        let i = ((t / HELLO_WORD) as usize).min(HELLO_WORDS.len() - 1);
        let u = t - i as f32 * HELLO_WORD;
        let word = HELLO_WORDS[i];
        let write = ease_out((u / 0.95).clamp(0.0, 1.0));
        let fade = if u > HELLO_WORD - 0.28 { (1.0 - (u - (HELLO_WORD - 0.28)) / 0.28).clamp(0.0, 1.0) } else { 1.0 };
        let size = 21.0;
        let th = 48.0;
        let ww = self.gfx.text_width(word, size, crate::native_bar::gfx::SCRIPT);
        let x = (tw - ww) / 2.0;
        let area = rect(x - 6.0, 0.0, ww + 24.0, th - 6.0);
        // reveal left to right, like a pen
        let reveal = rect(x - 6.0, 0.0, (ww + 12.0) * write + 2.0, th);
        if self.gfx.push_rounded_clip(dc, rounded(reveal, 0.0)) {
            if let Some(b) = self.gfx.gradient((x, 0.0), (x + ww, 0.0), &[
                (0.0, rgba(255, 255, 255, fade)),
                (0.6, rgba(240, 236, 255, fade)),
                (1.0, rgba(255, 228, 214, fade)),
            ]) {
                let brush: ID2D1Brush = b.into();
                self.gfx.draw_text(dc, word, area, size, crate::native_bar::gfx::SCRIPT, false, &brush);
            }
            Gfx::pop_clip(dc);
        }
        // the glint at the pen's tip while it writes
        if write < 0.99 {
            let px = x + ww * write;
            let py = th / 2.0 - 3.0 + (u * 18.0).sin() * 4.0;
            if let Some(b) = self.gfx.radial((px, py), 7.0, 7.0, &[(0.0, rgba(255, 255, 255, 0.85 * fade)), (1.0, rgba(255, 255, 255, 0.0))]) {
                let brush: ID2D1Brush = b.into();
                unsafe {
                    dc.FillRectangle(&rect(px - 7.0, py - 7.0, 14.0, 14.0), &brush);
                }
            }
        }
    }

    fn paint_island_idle(&mut self, isl: &Island, dc: &ID2D1DeviceContext, tw: f32) {
        let (time, date) = self.clock.clone();
        let _ = date;
        let time_w = self.gfx.text_width(&time, 11.5, 700);
        let battery = if isl.battery.is_some() { 24.0 } else { 0.0 };
        let x = ((tw - battery - time_w) / 2.0).max(10.0);
        text(&mut self.gfx, dc, &time, rect(x, 0.0, time_w + 2.0, COMPACT_H), 11.5, 700, false, rgba(255, 255, 255, 1.0));
        if let Some((pct, charging)) = isl.battery {
            battery_glyph(&self.gfx, dc, tw - 26.0, COMPACT_H / 2.0, 16.0, pct, charging);
        }
    }

    fn paint_island_idle_peek(&mut self, isl: &Island, dc: &ID2D1DeviceContext, tw: f32) {
        let (_, mut long_date) = clock_long();
        if let Some(w) = crate::native_bar::live::island_weather().filter(|_| self.prefs.island_weather) {
            long_date = format!("{long_date}  ·  {} {}°  {}°/{}°", w.icon, w.temp, w.max, w.min);
        }
        let time = self.clock.0.clone();
        text(&mut self.gfx, dc, &time, rect(26.0, 10.0, 190.0, 36.0), 28.0, 700, false, rgba(255, 255, 255, 1.0));
        text(&mut self.gfx, dc, &long_date, rect(26.0, 46.0, tw - 150.0, 20.0), 12.5, 500, false, rgba(235, 235, 245, 0.6));
        let today = chrono::Local::now().date_naive();
        let next = super::popover::events_upcoming(&self.events, today, 1).into_iter().next();
        if let Some((pct, charging)) = isl.battery {
            battery_glyph(&self.gfx, dc, tw - 58.0, 25.0, 26.0, pct, charging);
            text_right(&mut self.gfx, dc, &format!("{pct}%"), tw - 64.0, 16.0, 18.0, 13.0, 600, rgba(255, 255, 255, 0.95));
            let state = if charging { "Charging" } else { "On battery" };
            text_right(&mut self.gfx, dc, state, tw - 26.0, 36.0, 16.0, 11.0, 500, rgba(235, 235, 245, 0.5));
        }
        // start a timer
        for (i, m) in TIMER_PRESETS.into_iter().enumerate() {
            let r = rect(26.0 + i as f32 * 76.0, 70.0, 68.0, 26.0);
            let hot = isl.hot == IHit::TimerSet(m);
            unsafe {
                if let Some(b) = self.gfx.solid(rgba(255, 255, 255, if hot { 0.2 } else { 0.1 })) {
                    dc.FillRoundedRectangle(&rounded(r, 13.0), &b);
                }
            }
            self.gfx.icon(dc, "clock-sm", r.left + 9.0, r.top + 6.5, 13.0, (255, 179, 64, 1.0));
            text(&mut self.gfx, dc, &format!("{m} min"), rect(r.left + 25.0, r.top, 42.0, 26.0), 11.5, 600, false, rgba(255, 255, 255, 0.92));
        }
        {
            let r = rect(26.0 + 3.0 * 76.0, 70.0, 94.0, 26.0);
            let on = crate::island_extras::focus_on();
            let hot = isl.hot == IHit::Focus;
            unsafe {
                let fill = if on { rgba(94, 92, 230, if hot { 1.0 } else { 0.85 }) } else { rgba(255, 255, 255, if hot { 0.2 } else { 0.1 }) };
                if let Some(b) = self.gfx.solid(fill) {
                    dc.FillRoundedRectangle(&rounded(r, 13.0), &b);
                }
            }
            self.gfx.icon(dc, "moon", r.left + 9.0, r.top + 6.5, 13.0, if on { (255, 255, 255, 1.0) } else { (167, 165, 255, 1.0) });
            let held = crate::island_extras::focus_held();
            let label = if on && held > 0 { format!("End · {held}") } else if on { "End focus".into() } else { "Focus".into() };
            text(&mut self.gfx, dc, &label, rect(r.left + 25.0, r.top, 66.0, 26.0), 11.5, 600, false, rgba(255, 255, 255, 0.95));
        }
        if let Some(r) = controls(View::IdlePeek, tw).into_iter().find(|(h, _)| *h == IHit::Record).map(|(_, r)| r) {
            let hot = isl.hot == IHit::Record;
            unsafe {
                if let Some(b) = self.gfx.solid(rgba(255, 255, 255, if hot { 0.2 } else { 0.1 })) {
                    dc.FillRoundedRectangle(&rounded(r, 13.0), &b);
                }
                if let Some(b) = self.gfx.solid(rgba(255, 69, 58, 1.0)) {
                    dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: r.left + 15.0, Y: r.top + 13.0 }, radiusX: 5.0, radiusY: 5.0 }, &b);
                }
            }
            text(&mut self.gfx, dc, "Record", rect(r.left + 26.0, r.top, 52.0, 26.0), 11.5, 600, false, rgba(255, 255, 255, 0.95));
        }
        if tw > 500.0 {
            let r = rect(26.0 + 3.0 * 76.0 + 102.0, 70.0, 96.0, 26.0);
            let hot = isl.hot == IHit::Momo;
            unsafe {
                if let Some(b) = self.gfx.solid(rgba(255, 179, 64, if hot { 0.34 } else { 0.18 })) {
                    dc.FillRoundedRectangle(&rounded(r, 13.0), &b);
                }
            }
            if let Some(bmp) = self.icon_bitmap(momo_uri()) {
                Gfx::draw_bitmap(dc, &bmp, rect(r.left + 6.0, r.top + 3.0, 22.0, 20.0), 1.0, None);
            }
            text(&mut self.gfx, dc, "Ask Momo", rect(r.left + 30.0, r.top, 64.0, 26.0), 11.5, 600, false, rgba(255, 255, 255, 0.95));
        }
        if let Some((day, title)) = next {
            if isl.battery.is_none() {
                let when = super::popover::relative_day_label(day, today);
                text_right(&mut self.gfx, dc, &title, tw - 26.0, 16.0, 20.0, 13.0, 600, rgba(255, 255, 255, 0.95));
                text_right(&mut self.gfx, dc, &when, tw - 26.0, 38.0, 18.0, 11.5, 500, rgba(255, 69, 58, 0.9));
            }
        }
    }

    /// The chip: title and artist over the dark side, the cover glowing in from the
    /// right with the sound meter on it, and a hairline of progress.
    fn paint_island_media(&mut self, isl: &Island, dc: &ID2D1DeviceContext, tw: f32) {
        let Some(media) = self.media.clone() else { return };
        let has_cover = media.artwork.is_some();
        if !has_cover {
            self.gfx.icon(dc, "music", 10.0, (COMPACT_H - 13.0) / 2.0, 13.0, (255, 255, 255, 0.7));
        }
        let left = compact_text_left(has_cover);
        // The line being sung, between the cover and the meter, sliding as it changes.
        if self.compact_lyric(isl).is_some() {
            self.paint_lyric(isl, dc, rect(left, 0.0, tw - left - 46.0, COMPACT_H), 11.5, 600, false);
        }
        // The meter: four white bars moving with the sound.
        // The meter: five bars that jump with the sound, tinted from the cover's colour
        // at the bottom to white at the top.
        let t = isl.born.elapsed().as_secs_f32();
        let level = (isl.glow * 2.2).min(1.0).powf(0.8);
        let ac = isl.accent;
        let max_h = COMPACT_H - 6.0;
        let top = COMPACT_H / 2.0 - max_h / 2.0;
        let alpha = if media.playing { 1.0 } else { 0.5 };
        if let Some(b) = self.gfx.gradient((0.0, top + max_h), (0.0, top), &[
            (0.0, rgba((ac.0 * 255.0) as u8, (ac.1 * 255.0) as u8, (ac.2 * 255.0) as u8, alpha)),
            (0.55, rgba((ac.0 * 160.0 + 95.0) as u8, (ac.1 * 160.0 + 95.0) as u8, (ac.2 * 160.0 + 95.0) as u8, alpha)),
            (1.0, rgba(255, 255, 255, alpha)),
        ]) {
            let brush: ID2D1Brush = b.into();
            for (i, (speed, phase)) in [(7.1f32, 0.0f32), (9.3, 1.3), (6.4, 2.1), (8.2, 0.7), (10.1, 2.7)].into_iter().enumerate() {
                let wobble = 0.5 + 0.5 * (t * speed + phase).sin();
                let v = if !media.playing {
                    0.12
                } else if isl.bars[i] >= 0.0 {
                    // the real band (bass on the left, treble on the right)
                    0.12 + 0.88 * isl.bars[i]
                } else {
                    0.14 + 0.86 * level * (0.3 + 0.7 * wobble)
                };
                let bh = (max_h * v).max(2.5);
                let x = tw - 36.0 + i as f32 * 4.8;
                unsafe { g_bar(dc, &brush, x, COMPACT_H / 2.0 - bh / 2.0, 3.0, bh) };
            }
        }
        // Progress along the bottom, in the cover's colour.
        if let Some(pct) = self.progress() {
            let ac = isl.accent;
            let track = rect(tw - 37.0, COMPACT_H - 2.6, 26.0, 1.4);
            unsafe {
                if let Some(b) = self.gfx.solid(rgba(255, 255, 255, 0.14)) {
                    dc.FillRoundedRectangle(&rounded(track, 1.0), &b);
                }
                if let Some(b) = self.gfx.solid(rgba((ac.0 * 255.0) as u8, (ac.1 * 255.0) as u8, (ac.2 * 255.0) as u8, 1.0)) {
                    let fill = D2D_RECT_F { right: track.left + (track.right - track.left) * pct, ..track };
                    dc.FillRoundedRectangle(&rounded(fill, 1.0), &b);
                }
            }
        }
    }

    /// The floating player from the video: cover, title over artist, big white
    /// controls, the pop-out mark, and the lyric line in a darker band below.
    fn paint_island_peek(&mut self, isl: &Island, dc: &ID2D1DeviceContext, tw: f32) {
        let Some(media) = self.media.clone() else { return };
        let cover = self.cover_bitmap();
        if isl.has_lyrics() {
            // The lyrics band: a step down from the player, with a soft seam.
            unsafe {
                if let Some(b) = self.gfx.solid(rgba(0, 0, 0, 0.42)) {
                    dc.FillRectangle(&rect(0.0, PLAYER_H, tw, 200.0), &b);
                }
                if let Some(b) = self.gfx.gradient((0.0, PLAYER_H), (0.0, PLAYER_H + 6.0), &[
                    (0.0, rgba(0, 0, 0, 0.35)),
                    (1.0, rgba(0, 0, 0, 0.0)),
                ]) {
                    dc.FillRectangle(&rect(0.0, PLAYER_H, tw, 6.0), &b);
                }
            }
            self.paint_lyric(isl, dc, rect(18.0, PLAYER_H + 5.0, tw - 36.0, 26.0), 14.5, 700, false);
        }
        self.paint_cover(dc, cover.as_ref(), rect(10.0, 10.0, 46.0, 46.0), 10.0);
        let ctl = controls(View::MediaPeek, tw);
        let words_right = ctl[0].1.left - 8.0;
        text(&mut self.gfx, dc, media_title(&media).as_str(), rect(68.0, 11.0, words_right - 68.0, 23.0), 15.0, 700, false, rgba(255, 255, 255, 1.0));
        let artist = media.artist.clone().filter(|a| !a.trim().is_empty()).or(media.app.as_deref().map(app_label)).unwrap_or_default();
        text(&mut self.gfx, dc, artist.trim(), rect(68.0, 33.0, words_right - 68.0, 19.0), 12.5, 500, false, rgba(255, 255, 255, 0.6));
        if let Some(pct) = self.progress() {
            let ac = isl.accent;
            let track = rect(68.0, 55.0, words_right - 68.0, 2.5);
            unsafe {
                if let Some(b) = self.gfx.solid(rgba(255, 255, 255, 0.14)) {
                    dc.FillRoundedRectangle(&rounded(track, 1.25), &b);
                }
                if let Some(b) = self.gfx.solid(rgba((ac.0 * 255.0) as u8, (ac.1 * 255.0) as u8, (ac.2 * 255.0) as u8, 1.0)) {
                    let fill = D2D_RECT_F { right: track.left + (track.right - track.left) * pct, ..track };
                    dc.FillRoundedRectangle(&rounded(fill, 1.25), &b);
                }
            }
        }
        self.paint_island_controls(isl, dc, &ctl, media.playing, 7.5, 9.0, 12.0);
    }

    /// The opened card from the video: big cover, title and artist, a thick progress
    /// bar in the cover's colour with times, centred controls and two lyric lines.
    fn paint_island_open(&mut self, isl: &Island, dc: &ID2D1DeviceContext, tw: f32) {
        match isl.page {
            1 => self.paint_open_vinyl(isl, dc, tw),
            2 => self.paint_open_cassette(isl, dc, tw),
            _ => self.paint_open_card(isl, dc, tw),
        }
        // the page dots under the controls
        for i in 0..PAGES {
            let r = dot_rect(tw, i);
            let (cx, cy) = center(&r);
            let on = i == isl.page;
            let hover = isl.hot == IHit::Dot(i);
            let w = if on { 14.0 } else { 6.0 };
            let a = if on { 0.95 } else if hover { 0.6 } else { 0.32 };
            if let Some(b) = self.gfx.solid(rgba(255, 255, 255, a)) {
                unsafe { dc.FillRoundedRectangle(&rounded(rect(cx - w / 2.0, cy - 3.0, w, 6.0), 3.0), &b) };
            }
        }
    }

    /// Page 1: the card — big cover, title, a thick progress bar, two lyric lines.
    fn paint_open_card(&mut self, isl: &Island, dc: &ID2D1DeviceContext, tw: f32) {
        let Some(media) = self.media.clone() else { return };
        let cover = self.cover_bitmap();
        let art = rect(24.0, 24.0, 92.0, 92.0);
        unsafe {
            if let Some(b) = self.gfx.solid(rgba(0, 0, 0, 0.28)) {
                dc.FillRoundedRectangle(&rounded(rect(art.left - 1.0, art.top + 3.0, 94.0, 94.0), 16.0), &b);
            }
        }
        self.paint_cover(dc, cover.as_ref(), art, 14.0);
        let ctl = controls(View::MediaOpen, tw);
        text(&mut self.gfx, dc, media_title(&media).as_str(), rect(134.0, 38.0, tw - 174.0, 30.0), 20.0, 700, false, rgba(255, 255, 255, 1.0));
        let artist = media.artist.clone().filter(|a| !a.trim().is_empty()).or(media.app.as_deref().map(app_label)).unwrap_or_default();
        text(&mut self.gfx, dc, artist.trim(), rect(134.0, 70.0, tw - 174.0, 22.0), 15.0, 500, false, rgba(255, 255, 255, 0.62));

        // A thick progress bar in the cover's colour, with times under its ends.
        let track = rect(24.0, 138.0, tw - 48.0, 6.0);
        let pos = self.media_pos();
        let dur = media.duration_ms.filter(|d| *d > 0).map(|d| d as f32);
        let ac = isl.accent;
        unsafe {
            if let Some(b) = self.gfx.solid(rgba(255, 255, 255, 0.22)) {
                dc.FillRoundedRectangle(&rounded(track, 3.0), &b);
            }
            if let (Some(p), Some(d)) = (pos, dur) {
                if let Some(b) = self.gfx.solid(rgba((ac.0 * 255.0) as u8, (ac.1 * 255.0) as u8, (ac.2 * 255.0) as u8, 1.0)) {
                    let fill = D2D_RECT_F { right: track.left + (track.right - track.left) * (p / d).clamp(0.0, 1.0), ..track };
                    dc.FillRoundedRectangle(&rounded(fill, 3.0), &b);
                }
            }
        }
        if let (Some(p), Some(d)) = (pos, dur) {
            text(&mut self.gfx, dc, &fmt_time(p), rect(24.0, 150.0, 90.0, 18.0), 12.5, 500, false, rgba(255, 255, 255, 0.75));
            text_right(&mut self.gfx, dc, &fmt_time(d), tw - 24.0, 150.0, 18.0, 12.5, 500, rgba(255, 255, 255, 0.75));
        }
        self.paint_island_controls(isl, dc, &ctl, media.playing, 9.0, 12.0, 15.0);
        if isl.has_lyrics() {
            self.paint_lyric(isl, dc, rect(24.0, 246.0, tw - 48.0, 30.0), 17.0, 700, false);
            self.paint_lyric(isl, dc, rect(24.0, 274.0, tw - 48.0, 24.0), 14.0, 500, true);
        }
    }

    /// Page 2: a vinyl record turning with the song, the cover as its label; beside it
    /// the date and time, the track, and a wavy progress line up to the playhead.
    fn paint_open_vinyl(&mut self, isl: &Island, dc: &ID2D1DeviceContext, tw: f32) {
        let Some(media) = self.media.clone() else { return };
        let cover = self.cover_bitmap();
        let (cx, cy, r) = (86.0, 92.0, 64.0);
        let pos = self.media_pos();
        // 33⅓ rpm: 200° a second, following the song (it stops when paused)
        let angle = pos.map(|p| (p / 1000.0 * 200.0) % 360.0).unwrap_or(0.0);
        unsafe {
            if let Some(b) = self.gfx.solid(rgba(0, 0, 0, 0.35)) {
                dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: cx, Y: cy + 4.0 }, radiusX: r + 2.0, radiusY: r + 2.0 }, &b);
            }
            if let Some(b) = self.gfx.solid(rgba(14, 14, 16, 1.0)) {
                dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: cx, Y: cy }, radiusX: r, radiusY: r }, &b);
            }
            // grooves
            if let Some(b) = self.gfx.solid(rgba(255, 255, 255, 0.07)) {
                for k in 0..7 {
                    let rr = r - 6.0 - k as f32 * 4.6;
                    dc.DrawEllipse(&D2D1_ELLIPSE { point: Vector2 { X: cx, Y: cy }, radiusX: rr, radiusY: rr }, &b, 0.8, None);
                }
            }
        }
        // the label (the cover) and a sheen, turning with the record
        let mut base = Matrix3x2::identity();
        unsafe {
            dc.GetTransform(&mut base);
            let (s, c) = angle.to_radians().sin_cos();
            let spin = Matrix3x2::translation(-cx, -cy) * Matrix3x2 { M11: c, M12: s, M21: -s, M22: c, M31: 0.0, M32: 0.0 } * Matrix3x2::translation(cx, cy);
            dc.SetTransform(&(spin * base));
        }
        self.paint_cover(dc, cover.as_ref(), rect(cx - 25.0, cy - 25.0, 50.0, 50.0), 25.0);
        unsafe {
            if let Some(b) = self.gfx.gradient((cx - r, cy - r), (cx + r, cy + r), &[
                (0.0, rgba(255, 255, 255, 0.0)),
                (0.45, rgba(255, 255, 255, 0.09)),
                (0.55, rgba(255, 255, 255, 0.0)),
            ]) {
                dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: cx, Y: cy }, radiusX: r, radiusY: r }, &b);
            }
            if let Some(b) = self.gfx.solid(rgba(20, 20, 22, 1.0)) {
                dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: cx, Y: cy }, radiusX: 3.0, radiusY: 3.0 }, &b);
            }
            dc.SetTransform(&base);
        }
        // the date and time, the track
        let x = 172.0;
        let (time, _) = self.clock.clone();
        let date = chrono::Local::now().format("%a %d %b").to_string();
        text(&mut self.gfx, dc, &date, rect(x, 28.0, 120.0, 16.0), 11.0, 500, false, rgba(255, 255, 255, 0.6));
        text_right(&mut self.gfx, dc, &time, tw - 24.0, 28.0, 16.0, 11.5, 700, rgba(255, 255, 255, 0.85));
        text(&mut self.gfx, dc, media_title(&media).as_str(), rect(x, 52.0, tw - x - 24.0, 24.0), 17.0, 700, false, rgba(255, 255, 255, 1.0));
        let artist = media.artist.clone().filter(|a| !a.trim().is_empty()).or(media.app.as_deref().map(app_label)).unwrap_or_default();
        text(&mut self.gfx, dc, artist.trim(), rect(x, 78.0, tw - x - 24.0, 18.0), 12.5, 500, false, rgba(255, 255, 255, 0.6));
        // the wavy progress line: a wave up to the playhead, a flat line after it
        let dur = media.duration_ms.filter(|d| *d > 0).map(|d| d as f32);
        let pct = match (pos, dur) {
            (Some(p), Some(d)) => (p / d).clamp(0.0, 1.0),
            _ => 0.0,
        };
        let (x0, x1, y) = (x, tw - 24.0, 124.0);
        let head = x0 + (x1 - x0) * pct;
        let phase = isl.born.elapsed().as_secs_f32() * if media.playing { 6.0 } else { 0.0 };
        let ac = isl.accent;
        unsafe {
            if let Some(b) = self.gfx.solid(rgba(255, 255, 255, 0.22)) {
                dc.DrawLine(Vector2 { X: head, Y: y }, Vector2 { X: x1, Y: y }, &b, 2.0, None);
            }
            if let Some(b) = self.gfx.solid(rgba((ac.0 * 160.0 + 95.0) as u8, (ac.1 * 160.0 + 95.0) as u8, (ac.2 * 160.0 + 95.0) as u8, 1.0)) {
                let mut px = x0;
                let wave = |xx: f32| y + (xx * 0.7 - phase).sin() * 3.2;
                let mut py = wave(px);
                while px < head {
                    let nx = (px + 2.0).min(head);
                    let ny = wave(nx);
                    dc.DrawLine(Vector2 { X: px, Y: py }, Vector2 { X: nx, Y: ny }, &b, 2.2, None);
                    px = nx;
                    py = ny;
                }
            }
            if let Some(b) = self.gfx.solid(rgba(255, 255, 255, 1.0)) {
                dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: head, Y: y }, radiusX: 5.0, radiusY: 5.0 }, &b);
            }
        }
        if let (Some(p), Some(d)) = (pos, dur) {
            text(&mut self.gfx, dc, &fmt_time(p), rect(x0, 136.0, 60.0, 16.0), 11.0, 500, false, rgba(255, 255, 255, 0.6));
            text_right(&mut self.gfx, dc, &format!("-{}", fmt_time((d - p).max(0.0))), x1, 136.0, 16.0, 11.0, 500, rgba(255, 255, 255, 0.6));
        }
        let ctl = controls(View::MediaOpen, tw);
        self.paint_island_controls(isl, dc, &ctl, media.playing, 9.0, 12.0, 15.0);
    }

    /// Page 3: an orange cassette with its reels turning; beside it the time and the
    /// lyrics (or the track), and a row of lit dots for the progress.
    fn paint_open_cassette(&mut self, isl: &Island, dc: &ID2D1DeviceContext, tw: f32) {
        let Some(media) = self.media.clone() else { return };
        let tape = rect(24.0, 26.0, 150.0, 98.0);
        let orange = rgba(245, 158, 40, 1.0);
        unsafe {
            if let Some(b) = self.gfx.solid(rgba(0, 0, 0, 0.3)) {
                dc.FillRoundedRectangle(&rounded(rect(tape.left, tape.top + 3.0, 150.0, 98.0), 10.0), &b);
            }
            if let Some(b) = self.gfx.gradient((0.0, tape.top), (0.0, tape.bottom), &[(0.0, rgba(252, 178, 66, 1.0)), (1.0, rgba(226, 132, 22, 1.0))]) {
                dc.FillRoundedRectangle(&rounded(tape, 10.0), &b);
            }
            // the label
            if let Some(b) = self.gfx.solid(rgba(255, 244, 222, 0.95)) {
                dc.FillRoundedRectangle(&rounded(rect(tape.left + 10.0, tape.top + 8.0, 130.0, 20.0), 5.0), &b);
            }
            // the window with the reels
            if let Some(b) = self.gfx.solid(rgba(40, 26, 12, 0.9)) {
                dc.FillRoundedRectangle(&rounded(rect(tape.left + 22.0, tape.top + 36.0, 106.0, 40.0), 18.0), &b);
            }
        }
        text(&mut self.gfx, dc, media_title(&media).as_str(), rect(tape.left + 16.0, tape.top + 8.0, 118.0, 20.0), 10.5, 700, false, rgba(90, 50, 10, 1.0));
        let artist = media.artist.clone().filter(|a| !a.trim().is_empty()).or(media.app.as_deref().map(app_label)).unwrap_or_default();
        text(&mut self.gfx, dc, &format!("side A · {}", artist.trim()), rect(tape.left + 12.0, tape.bottom - 20.0, 126.0, 16.0), 9.5, 600, false, rgba(90, 50, 10, 0.85));
        let pos = self.media_pos();
        let angle = pos.map(|p| (p / 1000.0 * 160.0) % 360.0).unwrap_or(0.0);
        for (rx, ry) in [(tape.left + 47.0, tape.top + 56.0), (tape.left + 103.0, tape.top + 56.0)] {
            unsafe {
                if let Some(b) = self.gfx.solid(rgba(255, 250, 240, 1.0)) {
                    dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: rx, Y: ry }, radiusX: 13.0, radiusY: 13.0 }, &b);
                }
                if let Some(b) = self.gfx.solid(rgba(40, 26, 12, 1.0)) {
                    dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: rx, Y: ry }, radiusX: 5.0, radiusY: 5.0 }, &b);
                    // six teeth, turning
                    for k in 0..6 {
                        let a = (angle + k as f32 * 60.0).to_radians();
                        let (s, c) = a.sin_cos();
                        dc.DrawLine(Vector2 { X: rx + c * 6.0, Y: ry + s * 6.0 }, Vector2 { X: rx + c * 10.5, Y: ry + s * 10.5 }, &b, 2.2, None);
                    }
                }
            }
        }
        // the time, the lyrics (or the track)
        let x = 192.0;
        let dur = media.duration_ms.filter(|d| *d > 0).map(|d| d as f32);
        if let (Some(p), Some(d)) = (pos, dur) {
            text(&mut self.gfx, dc, &format!("{} / {}", fmt_time(p), fmt_time(d)), rect(x, 28.0, tw - x - 24.0, 16.0), 11.5, 700, false, orange);
        }
        if isl.has_lyrics() {
            self.paint_lyric(isl, dc, rect(x, 54.0, tw - x - 24.0, 24.0), 13.5, 700, false);
            self.paint_lyric(isl, dc, rect(x, 82.0, tw - x - 24.0, 20.0), 12.0, 500, true);
        } else {
            text(&mut self.gfx, dc, media_title(&media).as_str(), rect(x, 54.0, tw - x - 24.0, 22.0), 15.0, 700, false, rgba(255, 255, 255, 1.0));
            text(&mut self.gfx, dc, artist.trim(), rect(x, 78.0, tw - x - 24.0, 18.0), 12.0, 500, false, rgba(255, 255, 255, 0.6));
        }
        // progress: a row of dots, lit in orange up to the playhead
        let pct = match (pos, dur) {
            (Some(p), Some(d)) => (p / d).clamp(0.0, 1.0),
            _ => 0.0,
        };
        let n = 36;
        let (x0, x1, y) = (24.0, tw - 24.0, 146.0);
        let step = (x1 - x0) / (n as f32 - 1.0);
        for i in 0..n {
            let lit = (i as f32 / (n as f32 - 1.0)) <= pct;
            let c = if lit { orange } else { rgba(255, 255, 255, 0.18) };
            if let Some(b) = self.gfx.solid(c) {
                unsafe { dc.FillRoundedRectangle(&rounded(rect(x0 + i as f32 * step - 2.5, y - 2.5, 5.0, 5.0), 1.5), &b) };
            }
        }
        let ctl = controls(View::MediaOpen, tw);
        self.paint_island_controls(isl, dc, &ctl, media.playing, 9.0, 12.0, 15.0);
    }

    /// The line being sung now, for the compact notch (None without lyrics or between lines).
    fn compact_lyric(&self, isl: &Island) -> Option<String> {
        let lyrics = isl.lyrics.as_ref()?;
        let line = lyrics.lines.get(isl.line?)?.text.trim().to_string();
        (!line.is_empty()).then_some(line)
    }

    fn paint_island_toast(&mut self, isl: &Island, dc: &ID2D1DeviceContext, tw: f32) {
        let Some(t) = isl.toasts.front() else { return };
        let (title, body, svg, tint) = (t.title.clone(), t.body.clone(), t.svg, t.tint);
        let pct = t.pct;
        let shown_for = t.until.map(|u| (t.dur.as_secs_f32() - u.saturating_duration_since(Instant::now()).as_secs_f32()).max(0.0)).unwrap_or(0.0);
        if svg == "device" {
            return self.paint_island_device(isl, &title, dc, tw, shown_for);
        }
        if svg == "momo" {
            // Momo pops up from the island's bottom edge, bobbing a little
            if let Some(bmp) = self.icon_bitmap(momo_uri()) {
                let rise = 1.0 - (1.0 - (shown_for / 0.45).min(1.0)).powi(3);
                let bob = (shown_for * 3.2).sin() * 1.5 * rise;
                let (w, h) = (48.0, 43.0);
                let y = 60.0 - h * rise * 0.95 + bob;
                Gfx::draw_bitmap(dc, &bmp, rect(8.0, y, w, h), 1.0, None);
            }
            text(&mut self.gfx, dc, &title, rect(62.0, 10.0, tw - 78.0, 21.0), 13.5, 700, false, rgba(tint.0, tint.1, tint.2, 1.0));
            text(&mut self.gfx, dc, &body, rect(62.0, 30.0, tw - 78.0, 19.0), 12.0, 500, false, rgba(235, 235, 245, 0.75));
            return;
        }
        if svg == "weather" {
            let icon = body.split_whitespace().next().unwrap_or("☀").to_string();
            unsafe {
                if let Some(b) = self.gfx.solid(rgba(tint.0, tint.1, tint.2, 0.16)) {
                    dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: 30.0, Y: 30.0 }, radiusX: 16.0, radiusY: 16.0 }, &b);
                }
            }
            text(&mut self.gfx, dc, &icon, rect(14.0, 14.0, 32.0, 32.0), 17.0, 500, true, rgba(255, 255, 255, 1.0));
            text(&mut self.gfx, dc, &title, rect(58.0, 10.0, tw - 74.0, 21.0), 13.5, 700, false, rgba(tint.0, tint.1, tint.2, 1.0));
            text(&mut self.gfx, dc, &body, rect(58.0, 30.0, tw - 74.0, 19.0), 12.0, 500, false, rgba(235, 235, 245, 0.75));
            return;
        }
        if svg == "battery" {
            let p = pct.unwrap_or(0);
            // the fill grows in as it opens
            let grow = (shown_for / 0.6).min(1.0);
            battery_glyph(&self.gfx, dc, 14.0, 30.0, 34.0, ((p as f32) * grow) as u8, true);
            text(&mut self.gfx, dc, &title, rect(62.0, 10.0, tw - 78.0, 21.0), 13.5, 700, false, rgba(tint.0, tint.1, tint.2, 1.0));
            text(&mut self.gfx, dc, &body, rect(62.0, 30.0, tw - 78.0, 19.0), 12.0, 600, false, rgba(255, 255, 255, 0.85));
            return;
        }
        if let Some(p) = pct {
            // a device's own battery, at the right
            battery_glyph(&self.gfx, dc, tw - 46.0, 30.0, 24.0, p, false);
            text_right(&mut self.gfx, dc, &format!("{p}%"), tw - 52.0, 20.0, 20.0, 12.0, 600, rgba(255, 255, 255, 0.9));
        }
        let tw = if pct.is_some() { tw - 70.0 } else { tw };
        let bitmap = t.icon.clone().and_then(|uri| self.icon_bitmap(&uri));
        let art = rect(14.0, 14.0, 32.0, 32.0);
        match bitmap {
            Some(bmp) => {
                if self.gfx.push_rounded_clip(dc, rounded(art, 9.0)) {
                    Gfx::draw_bitmap(dc, &bmp, art, 1.0, None);
                    Gfx::pop_clip(dc);
                }
            }
            None => {
                unsafe {
                    if let Some(b) = self.gfx.solid(rgba(tint.0, tint.1, tint.2, 0.16)) {
                        let e = D2D1_ELLIPSE { point: Vector2 { X: 30.0, Y: 30.0 }, radiusX: 16.0, radiusY: 16.0 };
                        dc.FillEllipse(&e, &b);
                    }
                }
                self.gfx.icon(dc, svg, 21.0, 21.0, 18.0, (tint.0, tint.1, tint.2, 1.0));
            }
        }
        let title_color = if svg == "bell" { rgba(255, 255, 255, 1.0) } else { rgba(tint.0, tint.1, tint.2, 1.0) };
        text(&mut self.gfx, dc, &title, rect(58.0, 10.0, tw - 74.0, 21.0), 13.5, 700, false, title_color);
        text(&mut self.gfx, dc, &body, rect(58.0, 30.0, tw - 74.0, 19.0), 12.0, 500, false, rgba(235, 235, 245, 0.66));
    }

    /// A device that came on: its name, its picture springing up (earbuds beside their case),
    /// and what is left in each battery.
    fn paint_island_device(&mut self, isl: &Island, name: &str, dc: &ID2D1DeviceContext, tw: f32, t: f32) {
        // (the batteries come a few seconds after it: the newest reading)
        let Some(d) = crate::bluetooth::devices().into_iter().find(|d| d.name == name).filter(|d| d.level().is_some()).or_else(|| isl.arrived.iter().find(|a| a.0.name == name).map(|a| a.0.clone())) else { return };
        let look = d.look();
        text(&mut self.gfx, dc, name, rect(18.0, 13.0, tw - 36.0, 22.0), 15.0, 700, true, rgba(255, 255, 255, 1.0));
        // it springs up, a little too far, and settles
        let pop = |late: f32| {
            let x = (t - late).max(0.0);
            1.0 - (-x * 7.5).exp() * (x * 11.0).cos()
        };
        let case = look.has_case();
        let mut thing = |s: &mut Self, cx: f32, size: f32, case: bool, late: f32| {
            let k = pop(late);
            if k > 0.05 {
                let size = size * (0.55 + 0.45 * k);
                s.gfx.device(dc, look, name, case, cx - size / 2.0, 80.0 - size / 2.0 + (1.0 - k) * 26.0, size, k.clamp(0.0, 1.0));
            }
        };
        let mid = tw / 2.0;
        let (a, b) = if case { (mid - 66.0, mid + 66.0) } else { (mid, mid) };
        if case {
            thing(self, b, 92.0, true, 0.10);
        }
        thing(self, a, if case { 96.0 } else { 104.0 }, false, 0.18);
        let y = 139.0;
        let mut level = |s: &mut Self, cx: f32, tag: &str, v: u8, charging: bool| {
            let words = if tag.is_empty() { format!("{v}%") } else { format!("{tag} {v}%") };
            let w = s.gfx.text_width(&words, 12.0, 600);
            let x = cx - (w + 30.0) / 2.0;
            text(&mut s.gfx, dc, &words, rect(x, y - 10.0, w + 4.0, 20.0), 12.0, 600, false, rgba(255, 255, 255, 0.92));
            battery_glyph(&s.gfx, dc, x + w + 7.0, y, 20.0, v, charging);
        };
        match (&d.pods, d.battery) {
            (Some(p), _) => {
                match (p.left, p.right) {
                    // (the same in both: once is enough)
                    (Some(l), Some(r)) if l != r || p.charging.0 != p.charging.1 => {
                        level(self, a - 36.0, "L", l, p.charging.0);
                        level(self, a + 36.0, "R", r, p.charging.1);
                    }
                    (Some(v), _) => level(self, a, if p.right.is_none() && case { "L" } else { "" }, v, p.charging.0),
                    (None, Some(v)) => level(self, a, if case { "R" } else { "" }, v, p.charging.1),
                    _ => {}
                }
                if let Some(v) = p.case {
                    level(self, b, "", v, p.charging.2);
                }
            }
            (None, Some(v)) => level(self, a, "", v, d.charging),
            _ => text(&mut self.gfx, dc, "Connected", rect(18.0, y - 10.0, tw - 36.0, 20.0), 12.0, 600, true, rgba(143, 212, 168, 1.0)),
        }
    }

    /// Someone calling: their picture with rings going out, who and how, Decline and Answer.
    fn paint_island_call(&mut self, isl: &Island, dc: &ID2D1DeviceContext, tw: f32) {
        let Some(call) = isl.call.clone() else { return };
        let t = isl.call_at.elapsed().as_secs_f32();
        let green = (48u8, 209u8, 88u8);
        let (cx, cy) = (37.0, 37.0);
        for k in 0..2 {
            let p = (t * 0.8 + k as f32 * 0.5).fract();
            let e = D2D1_ELLIPSE { point: Vector2 { X: cx, Y: cy }, radiusX: 21.0 + p * 11.0, radiusY: 21.0 + p * 11.0 };
            unsafe {
                if let Some(b) = self.gfx.solid(rgba(green.0, green.1, green.2, (1.0 - p) * 0.55)) {
                    dc.DrawEllipse(&e, &b, 1.6, None);
                }
            }
        }
        let art = rect(cx - 21.0, cy - 21.0, 42.0, 42.0);
        match call.icon.as_deref().and_then(|uri| self.icon_bitmap(uri)) {
            Some(bmp) => {
                if self.gfx.push_rounded_clip(dc, rounded(art, 21.0)) {
                    Gfx::draw_bitmap(dc, &bmp, art, 1.0, None);
                    Gfx::pop_clip(dc);
                }
            }
            None => {
                unsafe {
                    if let Some(b) = self.gfx.solid(rgba(green.0, green.1, green.2, 0.2)) {
                        dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: cx, Y: cy }, radiusX: 21.0, radiusY: 21.0 }, &b);
                    }
                }
                self.gfx.icon(dc, if call.video { "video" } else { "phone" }, cx - 10.0, cy - 10.0, 20.0, (green.0, green.1, green.2, 1.0));
            }
        }
        let how = format!("Incoming {} call{}", if call.video { "video" } else { "voice" }, if call.app.is_empty() { String::new() } else { format!(" · {}", call.app) });
        text(&mut self.gfx, dc, &call.who, rect(72.0, 14.0, tw - 190.0, 24.0), 14.5, 700, false, rgba(255, 255, 255, 1.0));
        text(&mut self.gfx, dc, &how, rect(72.0, 38.0, tw - 190.0, 20.0), 11.5, 500, false, rgba(235, 235, 245, 0.62));
        // Decline (red) and Answer (green, gently beating)
        for (hit, x, col, icon) in [
            (IHit::CallDecline, tw - 84.0, (255u8, 69u8, 58u8), "phone-down"),
            (IHit::CallAnswer, tw - 34.0, green, if call.video { "video" } else { "phone" }),
        ] {
            let hot = isl.hot == hit;
            let beat = if hit == IHit::CallAnswer { (t * 5.0).sin().max(0.0) * 1.6 } else { 0.0 };
            let r = 19.0 + beat + if hot { 1.5 } else { 0.0 };
            unsafe {
                if let Some(b) = self.gfx.solid(rgba(col.0, col.1, col.2, if hot { 1.0 } else { 0.9 })) {
                    dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: x, Y: 37.0 }, radiusX: r, radiusY: r }, &b);
                }
            }
            self.gfx.icon(dc, icon, x - 10.0, 27.0, 20.0, (255, 255, 255, 1.0));
        }
    }

    /// The volume or brightness: its icon, a bar filling to the level, the number.
    fn paint_island_level(&mut self, isl: &Island, dc: &ID2D1DeviceContext, tw: f32) {
        let Some((bright, _, muted, _)) = isl.level else { return };
        let h = COMPACT_H + 4.0;
        // earbuds or a headset on: their icon, and their battery by the number
        let buds = if bright { None } else { crate::bluetooth::audio_now() };
        let icon = if bright { "sun" } else if muted || isl.level_shown < 0.005 { "mute" } else if buds.is_some() { "headphones" } else { "volume" };
        self.gfx.icon(dc, icon, 12.0, h / 2.0 - 7.5, 15.0, (255, 255, 255, 0.95));
        let extra = if buds.is_some() { 40.0 } else { 0.0 };
        if let Some(b) = buds.as_ref().and_then(|d| d.level()) {
            battery_glyph(&self.gfx, dc, tw - 80.0, h / 2.0, 20.0, b, false);
        }
        let track = rect(36.0, h / 2.0 - 3.0, tw - 86.0 - extra, 6.0);
        let pct = if muted { 0.0 } else { isl.level_shown.clamp(0.0, 1.0) };
        unsafe {
            if let Some(b) = self.gfx.solid(rgba(255, 255, 255, 0.18)) {
                dc.FillRoundedRectangle(&rounded(track, 3.0), &b);
            }
            if pct > 0.0 {
                if let Some(b) = self.gfx.solid(rgba(255, 255, 255, 0.95)) {
                    let fill = D2D_RECT_F { right: track.left + (track.right - track.left) * pct, ..track };
                    dc.FillRoundedRectangle(&rounded(fill, 3.0), &b);
                }
            }
        }
        let label = if muted { "Muted".to_string() } else { format!("{}", (pct * 100.0).round() as u32) };
        text_right(&mut self.gfx, dc, &label, tw - 12.0, 0.0, h, 12.0, 700, rgba(255, 255, 255, 0.92));
    }

    /// Recording: a red dot that breathes, the time; grown, a Stop button.
    fn paint_island_rec(&mut self, isl: &Island, dc: &ID2D1DeviceContext, tw: f32, grown: bool) {
        let Some(at) = crate::screen_rec::recording() else { return };
        let secs = at.elapsed().as_secs();
        let pulse = 0.55 + 0.45 * (isl.born.elapsed().as_secs_f32() * 3.0).sin().abs();
        let (cx, cy, r) = if grown { (36.0, 35.0, 9.0) } else { (16.0, COMPACT_H / 2.0, 5.0) };
        unsafe {
            if let Some(b) = self.gfx.solid(rgba(255, 69, 58, pulse)) {
                dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: cx, Y: cy }, radiusX: r, radiusY: r }, &b);
            }
        }
        if !grown {
            text_right(&mut self.gfx, dc, &left_text(secs), tw - 12.0, 0.0, COMPACT_H, 12.0, 700, rgba(255, 255, 255, 0.95));
            return;
        }
        text(&mut self.gfx, dc, "Recording the screen", rect(58.0, 14.0, tw - 150.0, 22.0), 13.5, 700, false, rgba(255, 255, 255, 1.0));
        text(&mut self.gfx, dc, &left_text(secs), rect(58.0, 36.0, tw - 150.0, 20.0), 12.0, 600, false, rgba(255, 105, 97, 1.0));
        let b = rect(tw - 86.0, 20.0, 70.0, 30.0);
        let hot = isl.hot == IHit::Record;
        unsafe {
            if let Some(br) = self.gfx.solid(rgba(255, 69, 58, if hot { 1.0 } else { 0.85 })) {
                dc.FillRoundedRectangle(&rounded(b, 15.0), &br);
            }
        }
        text(&mut self.gfx, dc, "Stop", b, 12.5, 700, true, rgba(255, 255, 255, 1.0));
    }

    /// The lights at the right end: orange microphone, green camera, purple screen, Focus's moon.
    fn paint_island_lights(&mut self, isl: &Island, dc: &ID2D1DeviceContext, x: f32) {
        use crate::island_extras::Sense;
        let cy = COMPACT_H / 2.0;
        let mut x = x + 4.0;
        for (sense, _) in &isl.privacy {
            let c = match sense {
                Sense::Mic => rgba(255, 159, 10, 1.0),
                Sense::Camera => rgba(48, 209, 88, 1.0),
                Sense::Screen => rgba(191, 90, 242, 1.0),
            };
            unsafe {
                if let Some(b) = self.gfx.solid(c) {
                    dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: x + 3.5, Y: cy }, radiusX: 3.5, radiusY: 3.5 }, &b);
                }
            }
            x += 11.0;
        }
        if crate::island_extras::focus_on() {
            self.gfx.icon(dc, "moon", x - 1.0, cy - 6.5, 13.0, (167, 165, 255, 1.0));
        }
    }

    fn paint_island_meeting(&mut self, isl: &Island, dc: &ID2D1DeviceContext, tw: f32) {
        let Some(m) = isl.meeting.clone() else { return };
        self.gfx.icon(dc, "calendar", 10.0, (COMPACT_H - 13.0) / 2.0, 13.0, (255, 105, 97, 1.0));
        text_right(&mut self.gfx, dc, &meeting_when(&m), tw - 12.0, 0.0, COMPACT_H, 11.5, 700, rgba(255, 255, 255, 0.95));
    }

    fn paint_island_meeting_peek(&mut self, isl: &Island, dc: &ID2D1DeviceContext, tw: f32) {
        let Some(m) = isl.meeting.clone() else { return };
        unsafe {
            if let Some(b) = self.gfx.solid(rgba(255, 105, 97, 0.18)) {
                dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: 37.0, Y: 37.0 }, radiusX: 20.0, radiusY: 20.0 }, &b);
            }
        }
        self.gfx.icon(dc, "calendar", 27.0, 27.0, 20.0, (255, 105, 97, 1.0));
        let hm = |t: i64| chrono::DateTime::from_timestamp(t, 0).map(|d| d.with_timezone(&chrono::Local).format("%H:%M").to_string()).unwrap_or_default();
        let when = format!("{} – {} · {}", hm(m.start), hm(m.end), meeting_when(&m));
        let right = if m.link.is_some() { 100.0 } else { 20.0 };
        text(&mut self.gfx, dc, &m.title, rect(70.0, 14.0, tw - 70.0 - right, 24.0), 14.0, 700, false, rgba(255, 255, 255, 1.0));
        text(&mut self.gfx, dc, &when, rect(70.0, 38.0, tw - 70.0 - right, 20.0), 11.5, 500, false, rgba(235, 235, 245, 0.62));
        if m.link.is_some() {
            let r = rect(tw - 86.0, 22.0, 70.0, 30.0);
            let hot = isl.hot == IHit::Join;
            unsafe {
                if let Some(b) = self.gfx.solid(rgba(48, 209, 88, if hot { 1.0 } else { 0.88 })) {
                    dc.FillRoundedRectangle(&rounded(r, 15.0), &b);
                }
            }
            text(&mut self.gfx, dc, "Join", r, 12.5, 700, true, rgba(255, 255, 255, 1.0));
        }
    }

    /// The timer's ring in its colour: what is left of it.
    fn paint_timer_ring(&mut self, dc: &ID2D1DeviceContext, cx: f32, cy: f32, r: f32, width: f32) {
        let Some((end, len)) = crate::notch_native::timer() else { return };
        let left = end.saturating_duration_since(Instant::now()).as_secs_f32();
        let frac = (left / len.max(1) as f32).clamp(0.0, 1.0);
        let track = arc(cx, cy, r, 0.0, std::f32::consts::TAU);
        self.gfx.stroke_path(dc, &track, rgba(255, 255, 255, 0.14), width, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN);
        if frac > 0.003 {
            let top = -std::f32::consts::FRAC_PI_2;
            self.gfx.stroke_path(dc, &arc(cx, cy, r, top, std::f32::consts::TAU * frac), rgba(255, 159, 10, 1.0), width, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN);
        }
    }

    fn paint_island_timer(&mut self, dc: &ID2D1DeviceContext, tw: f32) {
        let Some((end, _)) = crate::notch_native::timer() else { return };
        let left = end.saturating_duration_since(Instant::now()).as_secs();
        self.paint_timer_ring(dc, 16.0, COMPACT_H / 2.0, 7.0, 2.2);
        text_right(&mut self.gfx, dc, &left_text(left), tw - 12.0, 0.0, COMPACT_H, 12.0, 700, rgba(255, 179, 64, 1.0));
    }

    fn paint_island_timer_peek(&mut self, isl: &Island, dc: &ID2D1DeviceContext, tw: f32) {
        let Some((end, len)) = crate::notch_native::timer() else { return };
        let left = end.saturating_duration_since(Instant::now()).as_secs();
        self.paint_timer_ring(dc, 39.0, 39.0, 20.0, 3.4);
        self.gfx.icon(dc, "clock-sm", 31.0, 31.0, 16.0, (255, 179, 64, 1.0));
        text(&mut self.gfx, dc, &left_text(left), rect(72.0, 12.0, 120.0, 34.0), 26.0, 700, false, rgba(255, 255, 255, 1.0));
        text(&mut self.gfx, dc, &format!("{}-minute timer", (len + 30) / 60), rect(72.0, 46.0, 120.0, 18.0), 11.5, 500, false, rgba(235, 235, 245, 0.55));
        for (hit, label, col) in [(IHit::TimerAdd, "+1 min", rgba(255, 255, 255, 0.92)), (IHit::TimerCancel, "Cancel", rgba(255, 105, 97, 1.0))] {
            let Some(r) = controls(View::TimerPeek, tw).into_iter().find(|(h, _)| *h == hit).map(|(_, r)| r) else { continue };
            let hot = isl.hot == hit;
            unsafe {
                if let Some(b) = self.gfx.solid(rgba(255, 255, 255, if hot { 0.2 } else { 0.1 })) {
                    dc.FillRoundedRectangle(&rounded(r, 15.0), &b);
                }
            }
            text(&mut self.gfx, dc, label, r, 12.0, 600, true, col);
        }
    }

    fn paint_ring(&mut self, isl: &Island, dc: &ID2D1DeviceContext, cx: f32, cy: f32, r: f32) {
        let indeterminate = isl.download.as_ref().is_some_and(|d| d.indeterminate);
        let track = arc(cx, cy, r, 0.0, std::f32::consts::TAU);
        self.gfx.stroke_path(dc, &track, rgba(255, 255, 255, 0.14), 2.2, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN);
        let fill = rgba(120, 180, 255, 1.0);
        let top = -std::f32::consts::FRAC_PI_2;
        if indeterminate {
            let spin = isl.born.elapsed().as_secs_f32() * std::f32::consts::TAU / 1.1;
            self.gfx.stroke_path(dc, &arc(cx, cy, r, top + spin, 1.5), fill, 2.2, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN);
        } else if isl.dl_pct > 0.005 {
            let sweep = std::f32::consts::TAU * isl.dl_pct;
            self.gfx.stroke_path(dc, &arc(cx, cy, r, top, sweep), fill, 2.2, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN);
        }
    }

    fn paint_island_download(&mut self, isl: &Island, dc: &ID2D1DeviceContext, tw: f32) {
        let Some(d) = isl.download.clone() else { return };
        self.paint_ring(isl, dc, 15.0, COMPACT_H / 2.0, 7.0);
        let mut line = if d.indeterminate { "Downloading".to_string() } else { format!("{}%", (isl.dl_pct * 100.0).round()) };
        if d.speed_bps > 1000.0 {
            line.push_str(&format!(" · {}", fmt_speed(d.speed_bps)));
        }
        text(&mut self.gfx, dc, &line, rect(30.0, 0.0, tw - 54.0, COMPACT_H), 11.0, 600, false, rgba(255, 255, 255, 0.88));
        self.gfx.icon(dc, "download", tw - 24.0, (COMPACT_H - 13.0) / 2.0, 13.0, (120, 180, 255, 1.0));
    }

    fn paint_island_download_peek(&mut self, isl: &Island, dc: &ID2D1DeviceContext, tw: f32) {
        let Some(d) = isl.download.clone() else { return };
        self.paint_ring(isl, dc, 34.0, 34.0, 15.0);
        self.gfx.icon(dc, "download", 26.0, 26.0, 16.0, (120, 180, 255, 1.0));
        text(&mut self.gfx, dc, &d.label, rect(62.0, 13.0, tw - 82.0, 17.0), 11.5, 600, false, rgba(235, 235, 245, 0.55));
        text(&mut self.gfx, dc, &d.title, rect(62.0, 29.0, tw - 82.0, 22.0), 14.0, 700, false, rgba(255, 255, 255, 1.0));
        let bar = rect(20.0, 64.0, tw - 40.0, 4.0);
        unsafe {
            if let Some(b) = self.gfx.solid(rgba(255, 255, 255, 0.14)) {
                dc.FillRoundedRectangle(&rounded(bar, 2.0), &b);
            }
            if let Some(b) = self.gfx.solid(rgba(120, 180, 255, 1.0)) {
                let span = bar.right - bar.left;
                let seg = if d.indeterminate {
                    // A segment sliding along the track.
                    let t = (isl.born.elapsed().as_secs_f32() / 1.2).fract();
                    let x = bar.left + span * (-0.4 + 1.4 * t);
                    D2D_RECT_F { left: x.max(bar.left), right: (x + span * 0.4).min(bar.right), ..bar }
                } else {
                    D2D_RECT_F { right: bar.left + span * isl.dl_pct, ..bar }
                };
                if seg.right > seg.left {
                    dc.FillRoundedRectangle(&rounded(seg, 2.0), &b);
                }
            }
        }
        let left = match (d.indeterminate, d.total_bytes) {
            (false, Some(total)) => format!("{}%  ·  {} of {}", (isl.dl_pct * 100.0).round(), fmt_bytes(d.received_bytes), fmt_bytes(total)),
            _ => format!("{} so far", fmt_bytes(d.received_bytes)),
        };
        text(&mut self.gfx, dc, &left, rect(20.0, 72.0, tw - 180.0, 18.0), 11.5, 500, false, rgba(235, 235, 245, 0.6));
        let right = match (d.speed_bps > 1000.0, d.eta_sec) {
            (true, Some(eta)) => format!("{} · {}", fmt_speed(d.speed_bps), fmt_eta(eta)),
            (true, None) => fmt_speed(d.speed_bps),
            _ => "Calculating speed…".to_string(),
        };
        text_right(&mut self.gfx, dc, &right, tw - 20.0, 72.0, 18.0, 11.5, 500, rgba(235, 235, 245, 0.6));
    }

    // —— Games ——

    /// A game started (Some) or ended (None): note when, and say so on the island.
    pub(super) fn set_game(&mut self, game: Option<crate::game::GameInfo>) {
        let same = match (&self.game, &game) {
            (Some(a), Some(b)) => a.key == b.key,
            (None, None) => true,
            _ => false,
        };
        if same {
            if game.is_some() {
                self.game = game;
                // (told again now and then: Momo may have been started in the middle of it)
                if self.game_told.is_none_or(|t| t.elapsed().as_secs() >= 10) {
                    self.game_told = Some(Instant::now());
                    crate::momo_link::send("game_start");
                }
            }
            return;
        }
        // Game mode follows the game: in when one starts, out when it ends.
        if game.is_some() {
            crate::game_mode::enter(&self.app);
            crate::gamer::boost(&self.app);
            self.game_told = Some(Instant::now());
            crate::momo_link::send("game_start"); // Momo tucks himself away while you play
        } else {
            crate::momo_link::send("game_over");
            crate::gamer::unboost();
            let missed = crate::game_mode::leave(&self.app);
            if !missed.is_empty() {
                let mut who: Vec<String> = Vec::new();
                for m in &missed {
                    if !who.contains(m) {
                        who.push(m.clone());
                    }
                }
                let n = missed.len();
                let body = format!("{n} notification{} · {}", if n == 1 { "" } else { "s" }, who.iter().take(3).cloned().collect::<Vec<_>>().join(", "));
                self.toast_now(None, "bell", "While you played".into(), body, (120, 170, 255), 8);
            }
        }
        // this week's play time
        crate::gamer::session_end(&self.app);
        if let Some(g) = &game {
            crate::gamer::session_start(&g.name);
        }
        if let (Some(old), Some(since)) = (self.game.take(), self.game_since.take()) {
            let mins = since.elapsed().as_secs() / 60;
            if mins >= 1 {
                let played = if mins >= 60 { format!("{} h {} min", mins / 60, mins % 60) } else { format!("{mins} min") };
                self.island_toast(old.art.clone().filter(|_| old.art_is_icon), "sparkle", "Game over".into(), format!("You played {} for {played}", old.name), (120, 220, 140), 6);
            }
        }
        if let Some(g) = &game {
            self.game_since = Some(Instant::now());
            self.island_toast(g.art.clone().filter(|_| g.art_is_icon), "sparkle", "Now playing".into(), g.name.clone(), (120, 220, 140), 4);
        }
        self.game = game;
        if let Some(isl) = self.island.as_mut() {
            isl.busy = true;
        }
    }

    fn island_toast(&mut self, icon: Option<String>, svg: &'static str, title: String, body: String, tint: (u8, u8, u8), secs: u64) {
        // Do not disturb while you play: hold it, sum it up afterwards.
        if crate::game_mode::active() && svg != "sparkle" {
            crate::game_mode::hold(&title);
            return;
        }
        self.toast_now(icon, svg, title, body, tint, secs);
    }

    fn toast_now(&mut self, icon: Option<String>, svg: &'static str, title: String, body: String, tint: (u8, u8, u8), secs: u64) {
        let Some(isl) = self.island.as_mut() else { return };
        isl.toasts.push_back(Toast { icon, svg, title, body, tint, dur: Duration::from_secs(secs), until: None, open: None, pct: None });
        isl.busy = true;
    }

    fn game_clock(&self) -> String {
        let secs = self.game_since.map(|t| t.elapsed().as_secs()).unwrap_or(0);
        let (h, m, s) = (secs / 3600, (secs / 60) % 60, secs % 60);
        if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
    }

    /// The game's art in `area`: a wide banner fills it, an icon sits whole in its middle.
    fn paint_game_art(&mut self, dc: &ID2D1DeviceContext, area: D2D_RECT_F, radius: f32) {
        let Some(game) = self.game.clone() else { return };
        let bmp = game.art.as_deref().and_then(|u| self.icon_bitmap(u));
        let rr = rounded(area, radius);
        if !self.gfx.push_rounded_clip(dc, rr) {
            return;
        }
        unsafe {
            if let Some(b) = self.gfx.solid(rgba(255, 255, 255, 0.08)) {
                dc.FillRectangle(&area, &b);
            }
        }
        match bmp {
            Some(b) if !game.art_is_icon => draw_fill(dc, &b, area, 1.0),
            Some(b) => {
                let (w, h) = (area.right - area.left, area.bottom - area.top);
                let s = w.min(h) * 0.78;
                Gfx::draw_bitmap(dc, &b, rect(area.left + (w - s) / 2.0, area.top + (h - s) / 2.0, s, s), 1.0, None);
            }
            None => {
                let (w, h) = (area.right - area.left, area.bottom - area.top);
                let s = w.min(h) * 0.6;
                self.gfx.icon(dc, "sparkle", area.left + (w - s) / 2.0, area.top + (h - s) / 2.0, s, (120, 220, 140, 1.0));
            }
        }
        Gfx::pop_clip(dc);
    }

    /// The chip: the game's art, its name, and how long it has been played.
    fn paint_island_game(&mut self, dc: &ID2D1DeviceContext, tw: f32) {
        let Some(game) = self.game.clone() else { return };
        let art_w = if game.art_is_icon { 18.0 } else { 34.0 };
        self.paint_game_art(dc, rect(7.0, 4.0, art_w, COMPACT_H - 8.0), 6.0);
        let clock = self.game_clock();
        let cw = self.gfx.text_width(&clock, 11.0, 700);
        text(&mut self.gfx, dc, &game.name, rect(art_w + 14.0, 0.0, tw - art_w - cw - 40.0, COMPACT_H), 11.0, 700, false, rgba(255, 255, 255, 0.95));
        // A green "live" dot before the time.
        unsafe {
            if let Some(b) = self.gfx.solid(rgba(48, 209, 88, 0.95)) {
                let e = D2D1_ELLIPSE { point: Vector2 { X: tw - cw - 22.0, Y: COMPACT_H / 2.0 }, radiusX: 3.5, radiusY: 3.5 };
                dc.FillEllipse(&e, &b);
            }
        }
        text_right(&mut self.gfx, dc, &clock, tw - 10.0, 0.0, COMPACT_H, 11.0, 700, rgba(255, 255, 255, 0.9));
    }

    /// Grown: bigger art, the name, the session, the machine's load, and the music.
    fn paint_island_game_peek(&mut self, isl: &Island, dc: &ID2D1DeviceContext, tw: f32) {
        let Some(game) = self.game.clone() else { return };
        self.paint_game_art(dc, rect(14.0, 14.0, 150.0, 70.0), 12.0);
        let x = 178.0;
        text(&mut self.gfx, dc, &game.name, rect(x, 14.0, tw - x - 16.0, 22.0), 15.0, 700, false, rgba(255, 255, 255, 1.0));
        let mins = self.game_since.map(|t| t.elapsed().as_secs() / 60).unwrap_or(0);
        let session = if mins >= 60 { format!("{} h {:02} min", mins / 60, mins % 60) } else { format!("{mins} min") };
        text(&mut self.gfx, dc, &format!("{} · playing for {session}", game.source), rect(x, 36.0, tw - x - 16.0, 18.0), 11.5, 500, false, rgba(120, 220, 140, 0.95));
        // Load: CPU, GPU (with its temperature) and memory, as small bars.
        let stats = self.stats.clone();
        let meters: Vec<(&str, Option<f32>, String)> = match &stats {
            Some(s) => {
                let ram = (s.ram_total > 0).then(|| s.ram_used as f32 / s.ram_total as f32 * 100.0);
                vec![
                    ("CPU", Some(s.cpu_pct), format!("{}%", s.cpu_pct.round())),
                    ("GPU", s.gpu_pct, match (s.gpu_pct, s.gpu_temp_c) {
                        (Some(p), Some(t)) => format!("{}% · {}°", p.round(), t.round()),
                        (Some(p), None) => format!("{}%", p.round()),
                        _ => "–".into(),
                    }),
                    ("RAM", ram, ram.map(|r| format!("{}%", r.round())).unwrap_or_else(|| "–".into())),
                ]
            }
            None => vec![("CPU", None, "…".into()), ("GPU", None, "…".into()), ("RAM", None, "…".into())],
        };
        let mw = (tw - x - 16.0 - 2.0 * 10.0) / 3.0;
        for (i, (label, pct, value)) in meters.into_iter().enumerate() {
            let mx = x + i as f32 * (mw + 10.0);
            text(&mut self.gfx, dc, label, rect(mx, 58.0, mw, 14.0), 10.0, 600, false, rgba(235, 235, 245, 0.5));
            text_right(&mut self.gfx, dc, &value, mx + mw, 58.0, 14.0, 10.0, 600, rgba(255, 255, 255, 0.9));
            let track = rect(mx, 76.0, mw, 4.0);
            unsafe {
                if let Some(b) = self.gfx.solid(rgba(255, 255, 255, 0.12)) {
                    dc.FillRoundedRectangle(&rounded(track, 2.0), &b);
                }
                if let Some(p) = pct {
                    let p = (p / 100.0).clamp(0.0, 1.0);
                    let c = if p >= 0.9 { rgba(255, 69, 58, 1.0) } else if p >= 0.7 { rgba(255, 179, 64, 1.0) } else { rgba(120, 220, 140, 1.0) };
                    if let Some(b) = self.gfx.solid(c) {
                        dc.FillRoundedRectangle(&rounded(D2D_RECT_F { right: track.left + (track.right - track.left) * p, ..track }, 2.0), &b);
                    }
                }
            }
        }
        // The music, with play/pause, while something plays alongside the game.
        if let Some(m) = self.media.clone() {
            let row = rect(14.0, 104.0, tw - 28.0, 36.0);
            unsafe {
                if let Some(b) = self.gfx.solid(rgba(255, 255, 255, 0.07)) {
                    dc.FillRoundedRectangle(&rounded(row, 10.0), &b);
                }
            }
            self.gfx.icon(dc, "music", row.left + 10.0, row.top + 9.0, 18.0, (255, 255, 255, 0.8));
            let line = match m.artist.as_deref().filter(|a| !a.is_empty()) {
                Some(a) => format!("{} · {a}", m.title),
                None => m.title.clone(),
            };
            text(&mut self.gfx, dc, &line, rect(row.left + 36.0, row.top, row.right - row.left - 90.0, 36.0), 12.0, 600, false, rgba(255, 255, 255, 0.9));
            let hot = isl.hot == IHit::Play;
            glyph(&self.gfx, dc, IHit::Play, tw - 35.0, row.top + 18.0, 6.0, m.playing, if hot { 1.0 } else { 0.85 });
        }
    }

    fn paint_cover(&mut self, dc: &ID2D1DeviceContext, cover: Option<&ID2D1Bitmap1>, area: D2D_RECT_F, radius: f32) {
        let rr = rounded(area, radius);
        match cover {
            Some(bmp) => {
                if self.gfx.push_rounded_clip(dc, rr) {
                    let size = unsafe { bmp.GetSize() };
                    let (aw, ah) = (area.right - area.left, area.bottom - area.top);
                    let k = (size.width / aw).min(size.height / ah);
                    let (sw, sh) = (aw * k, ah * k);
                    let src = rect((size.width - sw) / 2.0, (size.height - sh) / 2.0, sw, sh);
                    Gfx::draw_bitmap(dc, bmp, area, 1.0, Some(src));
                    Gfx::pop_clip(dc);
                }
            }
            None => {
                unsafe {
                    if let Some(b) = self.gfx.solid(rgba(255, 255, 255, 0.1)) {
                        dc.FillRoundedRectangle(&rr, &b);
                    }
                }
                let s = (area.right - area.left) * 0.56;
                let (cx, cy) = center(&area);
                self.gfx.icon(dc, "music", cx - s / 2.0, cy - s / 2.0, s, (255, 255, 255, 0.75));
            }
        }
    }

    /// The transport and the pop-out mark: solid white, brightening under the pointer
    /// and pressing in when clicked.
    #[allow(clippy::too_many_arguments)]
    fn paint_island_controls(&mut self, isl: &Island, dc: &ID2D1DeviceContext, ctl: &[(IHit, D2D_RECT_F)], playing: bool, u: f32, u_play: f32, pop: f32) {
        for (hit, r) in ctl {
            let (cx, cy) = center(r);
            if *hit == IHit::Music {
                // (the cover and the title open it too: they need no mark)
                if r.right - r.left < 30.0 {
                    let a = if isl.hot == IHit::Music { 0.95 } else { 0.55 };
                    self.gfx.icon(dc, "music", cx - pop / 2.0, cy - pop / 2.0, pop, (255, 255, 255, a));
                }
                continue;
            }
            if *hit == IHit::PopOut {
                let a = if isl.hot == IHit::PopOut { 0.95 } else { 0.55 };
                self.gfx.icon(dc, "detach", cx - pop / 2.0, cy - pop / 2.0, pop, (255, 255, 255, a));
                continue;
            }
            if *hit == IHit::NextOutput {
                let a = if isl.hot == IHit::NextOutput { 0.95 } else { 0.55 };
                let icon = if crate::bluetooth::audio_now().is_some() { "headphones" } else { "volume" };
                self.gfx.icon(dc, icon, cx - pop / 2.0, cy - pop / 2.0, pop, (255, 255, 255, a));
                continue;
            }
            if *hit == IHit::Momo {
                if !crate::pet::is_running() {
                    continue;
                }
                if let Some(bmp) = self.icon_bitmap(momo_uri()) {
                    let a = if isl.hot == IHit::Momo { 1.0 } else { 0.75 };
                    Gfx::draw_bitmap(dc, &bmp, rect(cx - 10.0, cy - 9.0, 20.0, 18.0), a, None);
                }
                continue;
            }
            if *hit == IHit::Focus {
                let on = crate::island_extras::focus_on();
                let a = if isl.hot == IHit::Focus { 0.95 } else { 0.55 };
                let c = if on { (167, 165, 255, 1.0) } else { (255, 255, 255, a) };
                self.gfx.icon(dc, "moon", cx - pop / 2.0, cy - pop / 2.0, pop, c);
                continue;
            }
            if *hit == IHit::TimerPanel {
                let a = if isl.hot == IHit::TimerPanel { 0.95 } else { 0.55 };
                self.gfx.icon(dc, "clock-sm", cx - pop / 2.0, cy - pop / 2.0, pop, (255, 255, 255, a));
                continue;
            }
            if *hit == IHit::Panel {
                let a = if isl.hot == IHit::Panel { 0.95 } else { 0.55 };
                self.gfx.icon(dc, "widgets", cx - pop / 2.0, cy - pop / 2.0, pop, (255, 255, 255, a));
                continue;
            }
            if matches!(hit, IHit::Dot(_)) {
                continue;
            }
            let hover = hit.slot().map(|i| isl.mix[i]).unwrap_or(0.0);
            let pressed = isl.pressed == *hit && isl.hot == *hit;
            let size = if *hit == IHit::Play { u_play } else { u } * if pressed { 0.86 } else { 1.0 + 0.06 * hover };
            glyph(&self.gfx, dc, *hit, cx, cy, size, playing, 0.9 + 0.1 * hover);
        }
    }

    /// The current lyric line (or the next one when `next`), sliding up as lines
    /// change, with the sung part lit and the rest dim.
    fn paint_lyric(&mut self, isl: &Island, dc: &ID2D1DeviceContext, area: D2D_RECT_F, size: f32, weight: u32, next: bool) {
        let Some(lyrics) = isl.lyrics.as_ref() else { return };
        let t = ease_out(isl.line_at.elapsed().as_secs_f32() / LINE_MOVE);
        let pick = |line: Option<usize>| -> Option<(String, u64, Option<u64>)> {
            let i = match (line, next) {
                (Some(i), false) => i,
                (Some(i), true) => i + 1,
                (None, false) => return None,
                (None, true) => 0,
            };
            let l = lyrics.lines.get(i)?;
            Some((l.text.trim().to_string(), l.at_ms, lyrics.lines.get(i + 1).map(|n| n.at_ms)))
        };
        let current = pick(isl.line);
        let previous = if t < 1.0 { pick(isl.prev_line) } else { None };
        let h = area.bottom - area.top;
        let clip = D2D_RECT_F { top: area.top - 2.0, bottom: area.bottom + 2.0, ..area };
        unsafe { dc.PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_ALIASED) };
        if let Some((s, _, _)) = previous.filter(|(s, _, _)| !s.is_empty()) {
            let dy = -h * 0.8 * t;
            let color = if next { rgba(255, 255, 255, 0.5 * (1.0 - t)) } else { rgba(255, 255, 255, 1.0 - t) };
            text(&mut self.gfx, dc, &s, D2D_RECT_F { top: area.top + dy, bottom: area.bottom + dy, ..area }, size, weight, false, color);
        }
        if let Some((s, at, until)) = current.filter(|(s, _, _)| !s.is_empty()) {
            let dy = h * 0.6 * (1.0 - t);
            let row = D2D_RECT_F { top: area.top + dy, bottom: area.bottom + dy, ..area };
            if next {
                text(&mut self.gfx, dc, &s, row, size, weight, false, rgba(255, 255, 255, 0.5 * t));
            } else {
                // Dim words, then the sung part lit from the left.
                text(&mut self.gfx, dc, &s, row, size, weight, false, rgba(255, 255, 255, 0.4 * t));
                let pos = self.media_pos().unwrap_or(at as f32);
                let span = until.map(|u| (u.saturating_sub(at)) as f32).unwrap_or(4000.0).clamp(600.0, 12000.0);
                let sung = ((pos - at as f32) / (span * 0.92)).clamp(0.0, 1.0);
                let width = self.gfx.text_width(&s, size, weight).min(area.right - area.left);
                let lit = D2D_RECT_F { right: area.left + width * sung + 1.0, ..clip };
                unsafe { dc.PushAxisAlignedClip(&lit, D2D1_ANTIALIAS_MODE_ALIASED) };
                text(&mut self.gfx, dc, &s, row, size, weight, false, rgba(255, 255, 255, t));
                unsafe { dc.PopAxisAlignedClip() };
            }
        }
        unsafe { dc.PopAxisAlignedClip() };
    }

    // —— Input ——

    pub(super) fn island_msg(&mut self, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        let s = self.scale;
        let isl = self.island.as_mut()?;
        let (fw, _, pad, _) = isl.frame;
        let px = (lparam.0 & 0xffff) as i16 as f32 / s;
        let py = ((lparam.0 >> 16) & 0xffff) as i16 as f32 / s;
        let (x, y) = (px - (fw / 2.0 - isl.w.x / 2.0), py - pad);
        match msg {
            WM_MOUSEMOVE => {
                // a message showing: swipe it up to send it away (and any waiting behind it)
                if wparam.0 & 0x0001 != 0 && matches!(isl.view, View::Toast | View::Call) && isl.press_y.is_some_and(|py| py - y > 12.0) {
                    isl.press_y = None;
                    isl.pressed = IHit::None;
                    isl.dismiss_toasts();
                    return Some(LRESULT(0));
                }
                if !isl.tracking {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: isl.hwnd,
                        dwHoverTime: 0,
                    };
                    unsafe {
                        let _ = TrackMouseEvent(&mut tme);
                    }
                    isl.tracking = true;
                }
                let hit = isl.hit(x, y);
                let over = hit != IHit::None;
                if over && !isl.hover {
                    isl.hover = true;
                    isl.hover_at = Some(Instant::now());
                    isl.leave_at = None;
                } else if !over && isl.hover {
                    isl.hover = false;
                    isl.hover_at = None;
                    isl.leave_at = Some(Instant::now());
                }
                isl.hot = hit;
                isl.busy = true;
                Some(LRESULT(0))
            }
            WM_MOUSELEAVE => {
                isl.tracking = false;
                if isl.hover {
                    isl.hover = false;
                    isl.hover_at = None;
                    isl.leave_at = Some(Instant::now());
                }
                isl.hot = IHit::None;
                isl.pressed = IHit::None;
                isl.busy = true;
                Some(LRESULT(0))
            }
            WM_LBUTTONDOWN => {
                isl.pressed = isl.hit(x, y);
                isl.press_y = Some(y);
                isl.busy = true;
                Some(LRESULT(0))
            }
            WM_LBUTTONUP => {
                isl.press_y = None;
                let hit = isl.hit(x, y);
                let pressed = std::mem::replace(&mut isl.pressed, IHit::None);
                isl.busy = true;
                if hit == pressed && hit != IHit::None {
                    self.island_click(hit);
                }
                Some(LRESULT(0))
            }
            WM_RBUTTONUP => {
                // The Hub is a right-click away, as on the web island.
                self.web_action("hub");
                Some(LRESULT(0))
            }
            WM_MOUSEWHEEL => {
                // scrolling up over a message sends it away
                if matches!(isl.view, View::Toast | View::Call) && ((wparam.0 >> 16) & 0xffff) as i16 > 0 {
                    isl.dismiss_toasts();
                    return Some(LRESULT(0));
                }
                if self.media.is_some() {
                    let delta = ((wparam.0 >> 16) & 0xffff) as i16;
                    self.wheel(Hit::Music, delta);
                    if let Some(isl) = self.island.as_mut() {
                        isl.busy = true;
                    }
                }
                Some(LRESULT(0))
            }
            _ => None,
        }
    }

    /// Focus on / off (its shortcut).
    pub(super) fn toggle_focus(&mut self) {
        self.island_click(IHit::Focus);
    }

    fn island_click(&mut self, hit: IHit) {
        if hit == IHit::Play && self.media.is_none() && self.island.as_ref().is_some_and(|i| i.view == View::GamePeek) {
            return;
        }
        match hit {
            IHit::Dot(i) => {
                if let Some(isl) = self.island.as_mut() {
                    if isl.page != i {
                        isl.page = i;
                        isl.page_at = Instant::now();
                    }
                }
            }
            IHit::Panel => {
                if let Some(isl) = self.island.as_mut() {
                    isl.grow = Grow::Compact;
                    isl.hover = false;
                }
                crate::notch_panel::toggle(&self.app, "home");
            }
            IHit::TimerSet(m) => {
                crate::notch_native::timer_start(m as u32 * 60);
                self.layout();
                self.moving = true;
                if let Some(isl) = self.island.as_mut() {
                    isl.busy = true;
                }
            }
            IHit::TimerAdd => crate::notch_native::timer_add(60),
            IHit::Record => {
                if let Some(isl) = self.island.as_mut() {
                    isl.grow = Grow::Compact;
                    isl.hover = false;
                    isl.busy = true;
                }
                crate::screen_rec::toggle();
            }
            IHit::NextOutput => {
                // the next connected output after the one playing
                std::thread::spawn(|| {
                    let outs: Vec<crate::audio_out::Output> = crate::audio_out::outputs().into_iter().filter(|o| o.active).collect();
                    if outs.len() < 2 {
                        notch_toast("Only one output", "Connect earbuds or speakers to switch", "volume");
                        return;
                    }
                    let at = outs.iter().position(|o| o.default).unwrap_or(0);
                    let next = &outs[(at + 1) % outs.len()];
                    if crate::audio_out::set_default(&next.id) {
                        let body = match next.battery {
                            Some(b) => format!("{} · {b}%", next.name),
                            None => next.name.clone(),
                        };
                        notch_toast("Sound output", &body, if next.bluetooth { "headphones" } else { "volume" });
                    }
                });
            }
            IHit::Momo => {
                if crate::pet::is_running() {
                    if let Some(isl) = self.island.as_mut() {
                        isl.grow = Grow::Compact;
                        isl.hover = false;
                    }
                    self.open_momo_box();
                }
            }
            IHit::Join => {
                if let Some(link) = self.island.as_ref().and_then(|i| i.meeting.as_ref()).and_then(|m| m.link.clone()) {
                    crate::island_extras::open_link(&link);
                }
            }
            IHit::Focus => {
                let Some(isl) = self.island.as_mut() else { return };
                if crate::island_extras::focus_on() {
                    let held = crate::island_extras::focus_end();
                    let total: u32 = held.iter().map(|(_, n)| n).sum();
                    let body = if total == 0 {
                        "Nothing came in".to_string()
                    } else {
                        let apps: Vec<String> = held.iter().take(3).map(|(a, n)| format!("{a} {n}")).collect();
                        format!("{total} message{} · {}", if total == 1 { "" } else { "s" }, apps.join(", "))
                    };
                    isl.toasts.push_back(Toast { icon: None, svg: "moon", title: "While you focused".into(), body, tint: (167, 165, 255), dur: Duration::from_secs(6), until: None, open: None, pct: None });
                } else {
                    crate::island_extras::focus_start();
                    isl.toasts.push_back(Toast { icon: None, svg: "moon", title: "Focus is on".into(), body: "Messages will wait for you".into(), tint: (167, 165, 255), dur: Duration::from_secs(3), until: None, open: None, pct: None });
                }
                isl.grow = Grow::Compact;
                isl.hover = false;
                isl.busy = true;
            }
            IHit::TimerPanel => {
                if let Some(isl) = self.island.as_mut() {
                    isl.grow = Grow::Compact;
                    isl.hover = false;
                }
                crate::notch_panel::toggle(&self.app, "timer");
            }
            IHit::TimerCancel => {
                crate::notch_native::timer_cancel();
                self.layout();
                self.moving = true;
            }
            IHit::CallAnswer | IHit::CallDecline => {
                if let Some(isl) = self.island.as_mut() {
                    if let Some(call) = isl.call.take() {
                        crate::calls::press(call, hit == IHit::CallAnswer);
                    }
                    isl.busy = true;
                }
            }
            IHit::Prev => self.click(Hit::Prev),
            IHit::Play => self.click(Hit::Play),
            IHit::Next => self.click(Hit::Next),
            IHit::Music => {
                if let Some(isl) = self.island.as_mut() {
                    isl.grow = Grow::Compact;
                    isl.hover = false;
                    isl.busy = true;
                }
                crate::native_hub::open_music(&self.app);
            }
            IHit::PopOut => {
                if let Some(isl) = self.island.as_mut() {
                    isl.grow = Grow::Compact;
                    isl.hover = false;
                }
                self.web_action("detach");
            }
            IHit::Body => {
                let has_media = self.media.is_some();
                let Some(isl) = self.island.as_mut() else { return };
                if isl.view == View::Rec {
                    crate::screen_rec::toggle();
                    return;
                }
                if isl.view == View::Call {
                    if let Some(c) = isl.call.as_ref() {
                        crate::calls::open_app(&c.app_id);
                    }
                    return;
                }
                if isl.view == View::Toast {
                    if isl.toasts.front().and_then(|t| t.open) == Some("rec") {
                        if let Some(p) = isl.rec_path.clone() {
                            crate::screen_rec::reveal(&p);
                        }
                        isl.toasts.clear();
                        return;
                    }
                    if isl.toasts.front().and_then(|t| t.open) == Some("spotify_here") {
                        isl.toasts.clear();
                        crate::spotify_here::play_here();
                        return;
                    }
                    if isl.toasts.front().and_then(|t| t.open) == Some("free_ram") {
                        isl.toasts.clear();
                        crate::memory::free_and_tell();
                        return;
                    }
                    if isl.toasts.front().and_then(|t| t.open) == Some("update") {
                        isl.toasts.clear();
                        crate::updater::install();
                        return;
                    }
                    if let Some(tab) = isl.toasts.front().and_then(|t| t.open) {
                        isl.toasts.clear();
                        isl.grow = Grow::Compact;
                        isl.hover = false;
                        crate::notch_panel::toggle(&self.app, tab);
                        return;
                    }
                    if let Some(t) = isl.toasts.front_mut() {
                        t.until = Some(Instant::now());
                    }
                    isl.busy = true;
                    return;
                }
                match isl.grow {
                    Grow::Open => isl.grow = Grow::Peek,
                    _ if has_media => {
                        isl.grow = Grow::Open;
                        if self.hook.is_none() {
                            unsafe {
                                if let Ok(hinstance) = GetModuleHandleW(None) {
                                    self.hook = SetWindowsHookExW(WH_MOUSE_LL, Some(outside_hook), Some(hinstance.into()), 0).ok();
                                }
                            }
                        }
                    }
                    // Without music, a click opens the notch panel.
                    _ => crate::notch_panel::toggle(&self.app, "home"),
                }
            }
            IHit::None => {}
        }
        if let Some(isl) = self.island.as_mut() {
            isl.busy = true;
        }
    }

    /// A click somewhere on screen: an opened island outside it closes.
    pub(super) fn island_outside(&mut self, x: i32, y: i32) {
        let Some(isl) = self.island.as_mut() else { return };
        if isl.grow != Grow::Open {
            return;
        }
        let on = isl.placed.is_some_and(|(l, t, w, h)| x >= l && x < l + w && y >= t && y < t + h);
        if !on {
            isl.grow = Grow::Compact;
            isl.hover = false;
            isl.leave_at = None;
            isl.busy = true;
        }
    }
}

pub(super) extern "system" fn island_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            WM_SETCURSOR => {
                if let Ok(cursor) = LoadCursorW(None, IDC_ARROW) {
                    SetCursor(Some(cursor));
                }
                return LRESULT(1);
            }
            _ => {}
        }
        if let Some(Some(result)) = with_bar(|bar| bar.island_msg(msg, wparam, lparam)) {
            return result;
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}

impl Island {
    pub(in crate::native_bar) fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Sends the messages showing and waiting away, and settles back down.
    fn dismiss_toasts(&mut self) {
        if self.view == View::Call {
            self.call_hidden = self.call.as_ref().map(|c| c.id);
        }
        self.toasts.clear();
        self.toast_gap = None;
        self.grow = Grow::Compact;
        self.hover = false;
        self.busy = true;
    }

    /// Not hovered and not grown: only its music meter moves.
    pub(super) fn is_shown(&self) -> bool {
        self.shown
    }

    pub(super) fn resting(&self) -> bool {
        !self.hover && self.grow == Grow::Compact
    }
}
