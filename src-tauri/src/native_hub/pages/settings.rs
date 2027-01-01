//! Settings: Desktop Hub's switches in one place (the taskbar's look, colours and chips stay
//! in Start → Taskbar settings, next to what they change).

use super::common::header;
use super::Ctx;
use crate::native_bar::gfx::rect;
use crate::native_hub::ui::{th, Btn, Ui};
use tauri::Manager;

/// What a backup or restore running on a worker has to say.
static BACKUP_NOTE: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// Something changed from a worker: read the settings again.
static RELOAD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The settings were changed somewhere else.
pub fn reload() {
    RELOAD.store(true, std::sync::atomic::Ordering::SeqCst);
}

fn backup_note(s: String) {
    if let Ok(mut n) = BACKUP_NOTE.lock() {
        *n = Some(s);
    }
}

pub struct Settings {
    /// dock_bar_prefs as last read
    prefs: serde_json::Map<String, serde_json::Value>,
    startup: bool,
    momo: bool,
    /// his Christmas clothes
    dressed: bool,
    loaded: bool,
    note: Option<String>,
    anilist: String,
    steam_id: String,
    steam_key: String,
    boost: bool,
    overlay: bool,
    project: String,
}

/// (key in the taskbar's settings, label, hint, default)
const ISLAND: [(&str, &str, &str, bool); 4] = [
    ("islandClip", "Show what I copy", "\"Copied\" with the text (never password managers' copies)", true),
    ("islandCalls", "Incoming calls", "WhatsApp, Phone Link, Teams… ring in the island", true),
    ("islandMeetings", "Next meeting", "From Windows' calendar, with a Join button", true),
    ("islandWeather", "Weather and rain alerts", "Uses the weather city, or this PC's location (rounded)", true),
];

const LOOK: [(&str, &str, &str, bool); 10] = [
    ("hubGlass", "Glass windows", "The Hub, Music, Games, Tasks, Goals and Code let your desktop show through", true),
    ("musicOpens", "Open Music when a song plays", "Closed, it stays closed until the music stops", true),
    ("ambient", "Music colours", "The bar glows in the album's colours", true),
    ("lyrics", "Live lyrics", "In the island and the player", true),
    ("lyricDesk", "Lyrics on the desktop", "Behind your icons while a song plays; then your wallpaper is back", true),
    ("lyricMore", "Lyrics on every screen", "Another screen shows the same song in another look", true),
    ("reserve", "Keep windows above the bar", "Maximized windows stop above it", true),
    ("sleepScreen", "Music sleep screen", "The lyrics, full screen, after 5 minutes away", true),
    ("snow", "Snow on the desktop", "Piles up on icons and the taskbar. By itself 1 Dec – 6 Jan", true),
    ("lights", "Christmas lights", "Along the taskbar, blinking with the music. By itself 1 Dec – 6 Jan", true),
];

impl Settings {
    pub fn new() -> Self {
        Self { prefs: serde_json::Map::new(), startup: false, momo: false, dressed: false, loaded: false, note: None, anilist: String::new(), steam_id: String::new(), steam_key: String::new(), boost: true, overlay: true, project: String::new() }
    }

    fn load(&mut self, app: &tauri::AppHandle) {
        let get = |k: &str| app.try_state::<crate::db::DbState>().and_then(|db| crate::db::get_setting(&db.lock(), k).ok());
        self.prefs = get("dock_bar_prefs").and_then(|j| serde_json::from_str::<serde_json::Value>(&j).ok()).and_then(|v| v.as_object().cloned()).unwrap_or_default();
        self.momo = get("shimeji_enabled").as_deref() == Some("1");
        self.dressed = crate::pet::dressed();
        self.startup = crate::autostart::is_on();
        self.anilist = get("anilist_user").unwrap_or_default();
        self.steam_id = get("steam_id").unwrap_or_default();
        self.steam_key = get("steam_key").unwrap_or_default();
        self.boost = get("game_boost").as_deref() != Some("0");
        self.overlay = get("game_overlay").as_deref() != Some("0");
        self.project = get("dev_project").unwrap_or_default();
        self.loaded = true;
    }

    fn flag(&self, key: &str, default: bool) -> bool {
        self.prefs.get(key).and_then(|v| v.as_bool()).unwrap_or(default)
    }

    /// Saves one change to the taskbar's settings; the bar and island read them again.
    fn save(&mut self, app: &tauri::AppHandle, key: &str, value: serde_json::Value) {
        self.prefs.insert(key.to_string(), value);
        if let Some(db) = app.try_state::<crate::db::DbState>() {
            let _ = crate::db::set_setting(&db.lock(), "dock_bar_prefs", &serde_json::Value::Object(self.prefs.clone()).to_string());
        }
        if key == "hubGlass" {
            crate::native_hub::ui::read_glass(app);
            crate::native_hub::own_window::glass_changed();
            crate::native_hub::glass_changed();
        }
        crate::native_bar::native_bar_refresh();
    }

    fn corners_on(&self) -> bool {
        match self.prefs.get("corners").and_then(|v| v.as_array()) {
            Some(list) => list.iter().any(|c| c.as_str() != Some("off")),
            None => true,
        }
    }

    /// One labelled switch in a card; true when it was clicked.
    fn row(ui: &mut Ui, x: f32, y: f32, w: f32, label: &str, hint: &str, on: bool, key: &str) -> bool {
        ui.text(label, rect(x, y, w - 70.0, 20.0), 13.5, 600, th::TEXT);
        ui.text(hint, rect(x, y + 20.0, w - 70.0, 18.0), 11.5, 500, th::MUTED);
        ui.toggle(rect(x + w - 46.0, y + 6.0, 46.0, 24.0), on, key)
    }

    pub fn paint(&mut self, ui: &mut Ui, ctx: &mut Ctx) {
        if !self.loaded || RELOAD.swap(false, std::sync::atomic::Ordering::SeqCst) {
            self.load(ctx.app);
        }
        let a = ctx.area;
        let y = header(ui, a, "Settings", &format!("Desktop Hub {}", crate::updater::current()));
        // the cards scroll under the header
        let view = rect(a.left - 4.0, y - 4.0, a.right - a.left + 8.0, a.bottom - y + 4.0);
        ui.begin_scroll("settings-page", view);
        let half = (a.right - a.left - 18.0) / 2.0;
        const ROW: f32 = 50.0;

        // —— left: the desktop ——
        let left = rect(a.left, y, half, 30.0 + (3 + LOOK.len()) as f32 * ROW + 12.0);
        ui.card(left, 18.0, false);
        let (lx, lw) = (left.left + 18.0, half - 36.0);
        let mut ly = left.top + 14.0;
        ui.text("Desktop", rect(lx, ly, lw, 20.0), 14.5, 700, th::TEXT);
        ly += 30.0;
        if Self::row(ui, lx, ly, lw, "Start with Windows", "Opens in desktop mode when you sign in", self.startup, "set-startup") {
            if crate::autostart::set(!self.startup) {
                self.startup = !self.startup;
            } else {
                self.note = Some("Couldn't change Start with Windows".into());
            }
        }
        ly += ROW;
        if Self::row(ui, lx, ly, lw, "Momo on the desktop", "The little cat who walks on your windows", self.momo, "set-momo") {
            let on = !self.momo;
            self.momo = on;
            let app = ctx.app.clone();
            std::thread::spawn(move || {
                let _ = crate::pet::shijima_set_enabled(app, on);
            });
        }
        ly += ROW;
        if Self::row(ui, lx, ly, lw, "Momo's Christmas clothes", "A Santa hat and a scarf. By themselves 1 Dec – 6 Jan", self.dressed, "set-dressed") {
            self.dressed = !self.dressed;
            let on = self.dressed;
            std::thread::spawn(move || crate::pet::dress(on));
        }
        ly += ROW;
        for (key, label, hint, default) in LOOK {
            // snow and lights follow the season until you choose
            let on = self.flag(key, if matches!(key, "snow" | "lights") { crate::native_desk::snow::by_default() } else { default });
            if Self::row(ui, lx, ly, lw, label, hint, on, &format!("set-{key}")) {
                self.save(ctx.app, key, serde_json::Value::Bool(!on));
            }
            ly += ROW;
        }

        // —— right: the island ——
        let right = rect(a.left + half + 18.0, y, half, 30.0 + (ISLAND.len() + 1) as f32 * ROW + 12.0);
        ui.card(right, 18.0, false);
        let (rx, rw) = (right.left + 18.0, half - 36.0);
        let mut ry = right.top + 14.0;
        ui.text("Island", rect(rx, ry, rw, 20.0), 14.5, 700, th::TEXT);
        ry += 30.0;
        for (key, label, hint, default) in ISLAND {
            let on = self.flag(key, default);
            if Self::row(ui, rx, ry, rw, label, hint, on, &format!("set-{key}")) {
                self.save(ctx.app, key, serde_json::Value::Bool(!on));
            }
            ry += ROW;
        }
        let corners = self.corners_on();
        if Self::row(ui, rx, ry, rw, "Hot corners", "Choose each corner in Start → Taskbar settings", corners, "set-corners") {
            let list: Vec<serde_json::Value> = if corners { vec!["off"; 4] } else { vec!["overview", "desktop", "start", "search"] }
                .into_iter()
                .map(|c| serde_json::Value::String(c.into()))
                .collect();
            self.save(ctx.app, "corners", serde_json::Value::Array(list));
        }

        // —— the big lyrics: one style, or all in turn ——
        // (its buttons wrap: the card is as tall as they need)
        let wide = a.right - a.left;
        let (mut bx, mut spots) = ((18.0, 56.0), Vec::new());
        for name in crate::lyric_styles::NAMES {
            let w = ui.width(name, 13.0, 600) + 28.0;
            if bx.0 + w > wide - 18.0 {
                bx = (18.0, bx.1 + 38.0);
            }
            spots.push((bx.0, bx.1, w));
            bx.0 += w + 8.0;
        }
        let words = rect(a.left, left.bottom.max(right.bottom) + 18.0, wide, bx.1 + 40.0);
        ui.card(words, 18.0, false);
        ui.text("Lyrics style", rect(words.left + 18.0, words.top + 14.0, 300.0, 20.0), 14.5, 700, th::TEXT);
        ui.text("On the desktop, in Music and on the sleep screen. Follow the song: its words, colours and beat choose the look.", rect(words.left + 18.0, words.top + 36.0, words.right - words.left - 36.0, 18.0), 11.5, 500, th::MUTED);
        for (i, name) in crate::lyric_styles::NAMES.iter().enumerate() {
            let (x, y, w) = spots[i];
            if ui.button(rect(words.left + x, words.top + y, w, 30.0), name, if crate::lyric_styles::choice() == i { Btn::Primary } else { Btn::Ghost }) {
                crate::lyric_styles::choose(i);
                self.save(ctx.app, "lyricStyle", serde_json::Value::String(crate::lyric_styles::key(i).into()));
            }
        }

        // —— screens: which one the taskbar and island are on ——
        let scr = rect(a.left, words.bottom + 18.0, a.right - a.left, 96.0);
        ui.card(scr, 18.0, false);
        ui.text("Screens", rect(scr.left + 18.0, scr.top + 14.0, 300.0, 20.0), 14.5, 700, th::TEXT);
        let screens = unsafe { windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(windows::Win32::UI::WindowsAndMessaging::SM_CMONITORS) }.max(1) as usize;
        let hint = if screens > 1 {
            format!("{screens} screens. The taskbar and the island go where you choose; widgets stay on the main screen.")
        } else {
            "One screen connected. With more, the taskbar can follow your mouse or stay on one of them.".to_string()
        };
        ui.text(&hint, rect(scr.left + 18.0, scr.top + 36.0, scr.right - scr.left - 36.0, 18.0), 11.5, 500, th::MUTED);
        let current = self.prefs.get("screen").and_then(|v| v.as_str()).unwrap_or("main").to_string();
        let mut opts: Vec<(String, String)> = vec![("main".into(), "Main screen".into()), ("follow".into(), "Follow the mouse".into())];
        if screens > 1 {
            for i in 1..=screens.min(4) {
                opts.push((i.to_string(), format!("Screen {i}")));
            }
        }
        // the music bars' timing, nudged by ear (earbuds differ)
        {
            let ms = crate::spectrum::OFFSET_MS.load(std::sync::atomic::Ordering::SeqCst);
            let label = match ms {
                0 => "Music bars: in time".to_string(),
                m if m > 0 => format!("Music bars: {m} ms later"),
                m => format!("Music bars: {} ms earlier", -m),
            };
            let rx = scr.right - 18.0 - 2.0 * 84.0 - 8.0;
            ui.text(&label, rect(rx - 220.0, scr.top + 62.0, 212.0, 18.0), 12.0, 600, th::MUTED);
            for (i, (txt, step)) in [("Earlier", -30), ("Later", 30)].into_iter().enumerate() {
                if ui.button(rect(rx + i as f32 * 92.0, scr.top + 56.0, 84.0, 30.0), txt, Btn::Ghost) {
                    let v = (ms + step).clamp(-240, 480);
                    crate::spectrum::OFFSET_MS.store(v, std::sync::atomic::Ordering::SeqCst);
                    if let Some(db) = ctx.app.try_state::<crate::db::DbState>() {
                        let _ = crate::db::set_setting(&db.lock(), "bars_offset", &v.to_string());
                    }
                }
            }
        }
        let mut x = scr.left + 18.0;
        for (id, label) in opts {
            let w = ui.width(&label, 12.5, 600) + 30.0;
            if ui.button(rect(x, scr.top + 56.0, w, 30.0), &label, if current == id { Btn::Primary } else { Btn::Ghost }) {
                self.save(ctx.app, "screen", serde_json::Value::String(id.clone()));
            }
            x += w + 8.0;
        }

        // —— shortcuts: click one to change it ——
        let rows = crate::shortcuts::ACTIONS.len().div_ceil(2) as f32;
        let sc = rect(a.left, scr.bottom + 18.0, a.right - a.left, 60.0 + rows * 40.0);
        ui.card(sc, 18.0, false);
        ui.text("Shortcuts", rect(sc.left + 18.0, sc.top + 14.0, 300.0, 20.0), 14.5, 700, th::TEXT);
        ui.text("Click one to change it (or switch it off).", rect(sc.left + 120.0, sc.top + 15.0, 400.0, 18.0), 11.5, 500, th::MUTED);
        let colw = (sc.right - sc.left - 54.0) / 2.0;
        for (i, (id, label, _)) in crate::shortcuts::ACTIONS.iter().enumerate() {
            let (cx, cy) = (sc.left + 18.0 + (i % 2) as f32 * (colw + 18.0), sc.top + 46.0 + (i / 2) as f32 * 40.0);
            ui.text(label, rect(cx, cy, colw - 170.0, 32.0), 13.0, 600, th::TEXT);
            let keys = crate::shortcuts::get(ctx.app, id);
            if crate::shortcuts::is_taken(id) {
                ui.text("used by another app", rect(cx + colw - 300.0, cy + 8.0, 134.0, 16.0), 11.0, 600, th::MUTED);
            }
            if ui.button(rect(cx + colw - 160.0, cy, 160.0, 32.0), &keys, if keys == "Off" { Btn::Ghost } else { Btn::Primary }) {
                crate::shortcuts::cycle(ctx.app, id);
            }
        }

        // —— see-through windows ——
        let see = crate::seethrough::list(ctx.app);
        let st = rect(a.left, sc.bottom + 18.0, a.right - a.left, 78.0 + see.len() as f32 * 38.0);
        ui.card(st, 18.0, false);
        ui.text("See-through windows", rect(st.left + 18.0, st.top + 14.0, 300.0, 20.0), 14.5, 700, th::TEXT);
        let keys = crate::shortcuts::get(ctx.app, "seethrough");
        let how = if keys == "Off" {
            "Turn on its shortcut above, or type “see-through” in Spotlight, with the app in front.".to_string()
        } else {
            format!("Press {keys} with an app in front: 90%, 80%, 70%, then solid again. Each app keeps its choice.")
        };
        ui.text(&how, rect(st.left + 18.0, st.top + 38.0, st.right - st.left - 36.0, 18.0), 11.5, 500, th::MUTED);
        if see.is_empty() {
            ui.text("No app is see-through.", rect(st.left + 18.0, st.top + 56.0, 300.0, 18.0), 11.5, 500, th::MUTED);
        }
        for (i, (exe, pct)) in see.iter().enumerate() {
            let y = st.top + 64.0 + i as f32 * 38.0;
            ui.text(&format!("{} · {pct}%", crate::seethrough::pretty(exe)), rect(st.left + 18.0, y + 6.0, 300.0, 20.0), 13.0, 600, th::TEXT);
            if ui.button(rect(st.right - 18.0 - 110.0, y, 110.0, 30.0), "Make solid", Btn::Ghost) {
                crate::seethrough::clear(ctx.app, exe);
            }
        }

        // —— below: Momo, updates ——
        let top = st.bottom + 18.0;
        let momo = rect(a.left, top, half, 128.0);
        ui.card(momo, 18.0, false);
        ui.text("Momo's brain", rect(momo.left + 18.0, momo.top + 14.0, half - 36.0, 20.0), 14.5, 700, th::TEXT);
        ui.para_lines("A small brain of his own, inside him: nothing to install, no internet, all on this PC.", momo.left + 18.0, momo.top + 38.0, half - 36.0, 11.5, 500, th::MUTED, 2);
        if ui.button(rect(momo.left + 18.0, momo.bottom - 48.0, 170.0, 34.0), "What he remembers", Btn::Ghost) {
            crate::momo_link::send("memory");
            self.note = (!self.momo).then(|| "Turn Momo on first (Desktop card)".into());
        }

        let upd = rect(a.left + half + 18.0, top, half, 128.0);
        ui.card(upd, 18.0, false);
        ui.text("Updates", rect(upd.left + 18.0, upd.top + 14.0, half - 36.0, 20.0), 14.5, 700, th::TEXT);
        ui.para_lines(
            &format!("You have Desktop Hub {}. New versions show \"Update ready\" in the island.", crate::updater::current()),
            upd.left + 18.0,
            upd.top + 38.0,
            half - 36.0,
            11.5,
            500,
            th::MUTED,
            2,
        );
        if ui.button(rect(upd.left + 18.0, upd.bottom - 48.0, 160.0, 34.0), "Check for updates", Btn::Primary) {
            crate::updater::check_now();
            self.note = Some("Checking… the answer shows in the island".into());
        }
        if ui.button(rect(upd.left + 186.0, upd.bottom - 48.0, 150.0, 34.0), "All features", Btn::Ghost) {
            use tauri_plugin_opener::OpenerExt;
            let _ = ctx.app.opener().open_url("https://github.com/Myahse/desktop-hub/blob/main/docs/FEATURES.md", None::<&str>);
        }

        // —— your setup: save it, bring it back ——
        if let Some(n) = BACKUP_NOTE.lock().ok().and_then(|mut n| n.take()) {
            self.note = Some(n);
        }
        let setup = rect(a.left, momo.bottom + 18.0, a.right - a.left, 100.0);
        ui.card(setup, 18.0, false);
        ui.text("Your setup", rect(setup.left + 18.0, setup.top + 14.0, 300.0, 20.0), 14.5, 700, th::TEXT);
        ui.para_lines(
            "Save everything (settings, widgets, notes, Momo's memory) to a file, to move to another PC or after a reinstall. Saved passwords are never included.",
            setup.left + 18.0,
            setup.top + 38.0,
            setup.right - setup.left - 380.0,
            11.5,
            500,
            th::MUTED,
            3,
        );
        if ui.button(rect(setup.right - 350.0, setup.top + 33.0, 160.0, 34.0), "Save a backup", Btn::Primary) {
            let app = ctx.app.clone();
            self.note = Some("Saving…".into());
            std::thread::spawn(move || match crate::backup::export(&app) {
                Ok(p) => {
                    let _ = std::process::Command::new("explorer.exe").arg(format!("/select,{}", p.display())).spawn();
                    backup_note(format!("Saved: {}", p.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default()));
                }
                Err(e) => backup_note(format!("Couldn't save the backup ({e})")),
            });
        }
        if ui.button(rect(setup.right - 178.0, setup.top + 33.0, 160.0, 34.0), "Restore…", Btn::Ghost) {
            let app = ctx.app.clone();
            std::thread::spawn(move || {
                let Some(path) = crate::backup::pick_file() else { return };
                match crate::backup::import(&app, &path) {
                    Ok(()) => {
                        backup_note("Restored. Desktop Hub restarts to use it…".into());
                        // Momo reads his files when he starts: send him off, Desktop Hub brings him back
                        crate::pet::stop();
                        std::thread::sleep(std::time::Duration::from_millis(2500));
                        app.restart();
                    }
                    Err(e) => backup_note(format!("Couldn't restore ({e})")),
                }
            });
        }

        // —— looks: the taskbar, widgets and wallpaper as one file ——
        let lk = rect(a.left, setup.bottom + 18.0, a.right - a.left, 128.0);
        ui.card(lk, 18.0, false);
        ui.text("Looks", rect(lk.left + 18.0, lk.top + 14.0, 300.0, 20.0), 14.5, 700, th::TEXT);
        ui.para_lines(
            "Save your taskbar style, widgets and wallpaper as one file to keep or share, or put one on. Your old wallpaper is remembered.",
            lk.left + 18.0,
            lk.top + 38.0,
            lk.right - lk.left - 380.0,
            11.5,
            500,
            th::MUTED,
            3,
        );
        if ui.button(rect(lk.right - 350.0, lk.top + 33.0, 160.0, 34.0), "Save my look", Btn::Primary) {
            let app = ctx.app.clone();
            std::thread::spawn(move || match crate::looks::save(&app) {
                Ok(p) => {
                    let _ = std::process::Command::new("explorer.exe").arg(format!("/select,{}", p.display())).spawn();
                    backup_note(format!("Look saved: {}", p.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default()));
                }
                Err(e) => backup_note(format!("Couldn't save the look ({e})")),
            });
        }
        if ui.button(rect(lk.right - 178.0, lk.top + 33.0, 160.0, 34.0), "Put on a look…", Btn::Ghost) {
            let app = ctx.app.clone();
            std::thread::spawn(move || {
                let Some(path) = crate::backup::pick_file_of("Desktop Hub look", "*.dhlook", "Put on a Desktop Hub look") else { return };
                match crate::looks::load(&app, &path) {
                    Ok(()) => backup_note("Look put on.".into()),
                    Err(e) => backup_note(format!("Couldn't put it on ({e})")),
                }
            });
        }
        // ready-made: the taskbar and island only
        let mut x = lk.left + 18.0;
        ui.text("Ready-made:", rect(x, lk.top + 92.0, 90.0, 18.0), 12.0, 600, th::MUTED);
        x += 90.0;
        for (i, (name, _, _, _)) in crate::looks::PRESETS.iter().enumerate() {
            let w = ui.width(name, 12.5, 600) + 30.0;
            if ui.button(rect(x, lk.top + 86.0, w, 30.0), name, Btn::Ghost) {
                crate::looks::apply_preset(ctx.app, i);
                RELOAD.store(true, std::sync::atomic::Ordering::SeqCst);
            }
            x += w + 8.0;
        }

        // —— anime & manga ——
        let ani = rect(a.left, lk.bottom + 18.0, a.right - a.left, 92.0);
        ui.card(ani, 18.0, false);
        ui.text("Anime & manga", rect(ani.left + 18.0, ani.top + 14.0, 300.0, 20.0), 14.5, 700, th::TEXT);
        ui.para_lines(
            "Your AniList user name: the Watching and Manga widgets show your lists, and the island tells you when an episode or chapter is out.",
            ani.left + 18.0,
            ani.top + 38.0,
            ani.right - ani.left - 400.0,
            11.5,
            500,
            th::MUTED,
            3,
        );
        let (_, entered) = ui.field("set-anilist", rect(ani.right - 370.0, ani.top + 30.0, 230.0, 34.0), &mut self.anilist, "AniList user name");
        if ui.button(rect(ani.right - 128.0, ani.top + 30.0, 110.0, 34.0), "Save", Btn::Ghost) || entered {
            if let Some(db) = ctx.app.try_state::<crate::db::DbState>() {
                let _ = crate::db::set_setting(&db.lock(), "anilist_user", self.anilist.trim());
            }
            crate::otaku::reset();
            self.note = Some(if self.anilist.trim().is_empty() { "AniList name removed".into() } else { format!("Saved: {}", self.anilist.trim()) });
        }

        // —— gaming ——
        let gm = rect(a.left, ani.bottom + 18.0, a.right - a.left, 150.0);
        ui.card(gm, 18.0, false);
        let (gx, gw) = (gm.left + 18.0, (gm.right - gm.left - 54.0) / 2.0);
        ui.text("Gaming", rect(gx, gm.top + 14.0, 300.0, 20.0), 14.5, 700, th::TEXT);
        let set = |app: &tauri::AppHandle, k: &str, v: &str| {
            if let Some(db) = app.try_state::<crate::db::DbState>() {
                let _ = crate::db::set_setting(&db.lock(), k, v);
            }
        };
        if Self::row(ui, gx, gm.top + 42.0, gw, "Game boost", "Best-performance power plan and Focus while you play", self.boost, "set-boost") {
            self.boost = !self.boost;
            set(ctx.app, "game_boost", if self.boost { "1" } else { "0" });
        }
        if Self::row(ui, gx, gm.top + 92.0, gw, "In-game overlay", "Usage, temperature, time · Ctrl+Shift+O hides it", self.overlay, "set-overlay") {
            self.overlay = !self.overlay;
            set(ctx.app, "game_overlay", if self.overlay { "1" } else { "0" });
        }
        let fx = gx + gw + 18.0;
        ui.text("Steam friends (optional)", rect(fx, gm.top + 42.0, gw, 18.0), 12.0, 600, th::SOFT);
        let (_, e1) = ui.field("set-steamid", rect(fx, gm.top + 64.0, gw * 0.5 - 4.0, 32.0), &mut self.steam_id, "Steam ID (17 digits)");
        let (_, e2) = ui.field("set-steamkey", rect(fx + gw * 0.5 + 4.0, gm.top + 64.0, gw * 0.5 - 4.0, 32.0), &mut self.steam_key, "Web API key");
        if ui.button(rect(fx, gm.top + 104.0, 90.0, 32.0), "Save", Btn::Ghost) || e1 || e2 {
            set(ctx.app, "steam_id", self.steam_id.trim());
            set(ctx.app, "steam_key", self.steam_key.trim());
            self.note = Some("Steam saved (kept on this PC only)".into());
        }
        if ui.button(rect(fx + 98.0, gm.top + 104.0, 150.0, 32.0), "Get a key", Btn::Ghost) {
            use tauri_plugin_opener::OpenerExt;
            let _ = ctx.app.opener().open_url("https://steamcommunity.com/dev/apikey", None::<&str>);
        }

        // —— wallpaper ——
        let wp = rect(a.left, gm.bottom + 18.0, a.right - a.left, 128.0);
        ui.card(wp, 18.0, false);
        ui.text("Wallpaper", rect(wp.left + 18.0, wp.top + 14.0, 300.0, 20.0), 14.5, 700, th::TEXT);
        let folder = crate::wallpaper::folder(ctx.app);
        let every = crate::wallpaper::every(ctx.app);
        let state = match &folder {
            Some(f) if every > 0 => format!("Rotating {} · {}", f.rsplit('\\').next().unwrap_or(f), match every { 15 => "every 15 min", 60 => "every hour", _ => "every day" }),
            Some(f) => format!("Folder: {}", f.rsplit('\\').next().unwrap_or(f)),
            None => "Change it only when you want; your old one is kept.".into(),
        };
        ui.text(&state, rect(wp.left + 18.0, wp.top + 38.0, wp.right - wp.left - 36.0, 18.0), 11.5, 500, th::MUTED);
        let by = wp.top + 70.0;
        if ui.button(rect(wp.left + 18.0, by, 160.0, 34.0), "Choose a picture…", Btn::Ghost) {
            let app = ctx.app.clone();
            std::thread::spawn(move || {
                if let Some(p) = crate::wallpaper::pick(false) {
                    backup_note(if crate::wallpaper::set(&app, &p) { "Wallpaper changed".into() } else { "Couldn't set that picture".into() });
                }
            });
        }
        if ui.button(rect(wp.left + 186.0, by, 160.0, 34.0), "Rotate a folder…", Btn::Ghost) {
            let app = ctx.app.clone();
            std::thread::spawn(move || {
                if let Some(d) = crate::wallpaper::pick(true) {
                    let mins = match crate::wallpaper::every(&app) { 0 => 60, m => m };
                    backup_note(if crate::wallpaper::set_folder(&app, &d, mins) { "Rotating that folder".into() } else { "No pictures in that folder".into() });
                }
            });
        }
        let mut x = wp.left + 362.0;
        for (label, mins) in [("15 min", 15u32), ("1 hour", 60), ("1 day", 1440)] {
            let kind = if every == mins && folder.is_some() { Btn::Primary } else { Btn::Ghost };
            if ui.button(rect(x, by, 84.0, 34.0), label, kind) {
                if let Some(f) = folder.clone() {
                    crate::wallpaper::set_folder(ctx.app, std::path::Path::new(&f), mins);
                }
            }
            x += 92.0;
        }
        if ui.button(rect(wp.right - 178.0, by, 160.0, 34.0), "Back to my old one", Btn::Ghost) {
            self.note = Some(if crate::wallpaper::restore(ctx.app) { "Your old wallpaper is back".into() } else { "Nothing to put back".into() });
        }

        // —— game dev ——
        let dv = rect(a.left, wp.bottom + 18.0, a.right - a.left, 100.0);
        ui.card(dv, 18.0, false);
        ui.text("Game dev", rect(dv.left + 18.0, dv.top + 14.0, 300.0, 20.0), 14.5, 700, th::TEXT);
        ui.para_lines(
            "Your project folder, for the Git chip (Start → Taskbar settings → chips → Game dev). Builds (Unreal, Unity, MSBuild, cargo) are watched by themselves.",
            dv.left + 18.0,
            dv.top + 38.0,
            dv.right - dv.left - 520.0,
            11.5,
            500,
            th::MUTED,
            3,
        );
        let (_, entered) = ui.field("set-project", rect(dv.right - 490.0, dv.top + 32.0, 290.0, 34.0), &mut self.project, r"C:\path	o\your\project");
        if ui.button(rect(dv.right - 192.0, dv.top + 32.0, 84.0, 34.0), "Save", Btn::Ghost) || entered {
            if let Some(db) = ctx.app.try_state::<crate::db::DbState>() {
                let _ = crate::db::set_setting(&db.lock(), "dev_project", self.project.trim());
            }
            crate::devtools::set_project(&self.project);
            self.note = Some("Project saved".into());
        }
        if ui.button(rect(dv.right - 100.0, dv.top + 32.0, 82.0, 34.0), "Browse…", Btn::Ghost) {
            let app = ctx.app.clone();
            std::thread::spawn(move || {
                if let Some(d) = crate::wallpaper::pick(true) {
                    let dir = d.to_string_lossy().to_string();
                    if let Some(db) = app.try_state::<crate::db::DbState>() {
                        let _ = crate::db::set_setting(&db.lock(), "dev_project", &dir);
                    }
                    crate::devtools::set_project(&dir);
                    RELOAD.store(true, std::sync::atomic::Ordering::SeqCst);
                    backup_note(format!("Project: {dir}"));
                }
            });
        }

        let foot = dv.bottom + 16.0;
        let line = self.note.clone().unwrap_or_else(|| "The taskbar's theme, island colours and chips are in Start → Taskbar settings.".into());
        ui.text(&line, rect(a.left, foot, a.right - a.left, 20.0), 12.0, 500, if self.note.is_some() { th::ACCENT } else { th::MUTED });
        ui.end_scroll("settings-page", foot + 40.0 - view.top);
    }
}
