//! Apps widgets (native): a group of apps of one type (games, browsers, dev…) as a grid or a
//! dock shelf, one app on its own, and shortcuts from the desktop folder.
//!
//! The installed-app list and the desktop list are slow to read, so each is read once on a
//! thread into a static; icons are read by a few worker threads into a shared cache. When
//! something arrives the host is woken to redraw.

use crate::desktop_icons::{DesktopIconItem, InstalledApp};
use crate::native_desk::kit::*;
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Instant;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

// —— hit ids ——
const APP_BASE: u32 = 1;
const APP_MAX: u32 = 5000;
const MORE: u32 = 6000;
const DONE: u32 = 6001;
const BODY: u32 = 6002;
/// The search field of the picker (edit mode).
const FIELD: u32 = SETTINGS_IDS;
/// "Choose…" / "Done" in edit mode.
const CHOOSE: u32 = SETTINGS_IDS + 1;
const PICK_BODY: u32 = SETTINGS_IDS + 99;
const PICK_BASE: u32 = SETTINGS_IDS + 100;

// —— shared data: the lists (read once) and the icons (each read once) ——

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

static APPS: OnceLock<Vec<InstalledApp>> = OnceLock::new();
static APPS_ASKED: AtomicBool = AtomicBool::new(false);
static DESK: OnceLock<Vec<DesktopIconItem>> = OnceLock::new();
static DESK_ASKED: AtomicBool = AtomicBool::new(false);

/// The installed apps, once read (`load` starts the read if it hasn't been).
fn apps(load: bool) -> Option<&'static [InstalledApp]> {
    if let Some(a) = APPS.get() {
        return Some(a);
    }
    if load && !APPS_ASKED.swap(true, Ordering::SeqCst) {
        std::thread::spawn(|| {
            let _ = APPS.set(crate::desktop_icons::list_installed_apps());
            crate::native_desk::wake();
        });
    }
    None
}

/// The shortcuts in the desktop folder, once read.
fn desk(load: bool) -> Option<&'static [DesktopIconItem]> {
    if let Some(a) = DESK.get() {
        return Some(a);
    }
    if load && !DESK_ASKED.swap(true, Ordering::SeqCst) {
        std::thread::spawn(|| {
            let _ = DESK.set(crate::desktop_icons::list_desktop_icons().unwrap_or_default());
            crate::native_desk::wake();
        });
    }
    None
}

enum Slot {
    Loading,
    Done(Option<Arc<String>>),
}

#[derive(Default)]
struct Pool {
    /// (cache key, path, desktop kind — None for an app)
    queue: VecDeque<(String, String, Option<String>)>,
    workers: usize,
}

fn icon_cache() -> &'static Mutex<HashMap<String, Slot>> {
    static M: OnceLock<Mutex<HashMap<String, Slot>>> = OnceLock::new();
    M.get_or_init(|| Mutex::new(HashMap::new()))
}

fn pool() -> &'static Mutex<Pool> {
    static P: OnceLock<Mutex<Pool>> = OnceLock::new();
    P.get_or_init(|| Mutex::new(Pool::default()))
}

/// An item's icon as a data URI: Some once read (None while reading, or if it has none).
fn icon_uri(path: &str, kind: Option<&str>, load: bool) -> Option<Arc<String>> {
    if path.is_empty() {
        return None;
    }
    let key = match kind {
        Some(_) => format!("desk|{path}"),
        None => path.to_string(),
    };
    {
        let mut map = lock(icon_cache());
        match map.get(&key) {
            Some(Slot::Done(u)) => return u.clone(),
            Some(Slot::Loading) => return None,
            None => {}
        }
        if !load {
            return None;
        }
        map.insert(key.clone(), Slot::Loading);
    }
    let mut p = lock(pool());
    p.queue.push_back((key, path.to_string(), kind.map(str::to_string)));
    if p.workers < 4 {
        p.workers += 1;
        std::thread::spawn(icon_worker);
    }
    None
}

fn icon_worker() {
    let mut since_wake = 0;
    loop {
        let job = {
            let mut p = lock(pool());
            match p.queue.pop_front() {
                Some(j) => j,
                None => {
                    p.workers -= 1;
                    drop(p);
                    if since_wake > 0 {
                        crate::native_desk::wake();
                    }
                    return;
                }
            }
        };
        let (key, path, kind) = job;
        let uri = match kind {
            None => crate::desktop_icons::app_icon_uri(&path),
            Some(k) => crate::desktop_icons::get_desktop_icon(path, Some(k)).ok().flatten(),
        };
        lock(icon_cache()).insert(key, Slot::Done(uri.map(Arc::new)));
        since_wake += 1;
        if since_wake >= 6 {
            since_wake = 0;
            crate::native_desk::wake();
        }
    }
}

// —— shared drawing ——

/// One thing to show: an app or a desktop shortcut (`kind` is set for shortcuts).
#[derive(Clone, Copy)]
struct Item<'a> {
    name: &'a str,
    path: &'a str,
    kind: Option<&'a str>,
    cat: &'a str,
}

fn app_item(a: &InstalledApp) -> Item<'_> {
    Item { name: &a.name, path: &a.path, kind: None, cat: &a.category }
}

fn desk_item(d: &DesktopIconItem) -> Item<'_> {
    let name = d.name.strip_suffix(".lnk").or_else(|| d.name.strip_suffix(".url")).unwrap_or(&d.name);
    Item { name, path: &d.path, kind: Some(&d.kind), cat: &d.kind }
}

const GROUPS: [(&str, &str); 10] = [
    ("games", "Games"),
    ("browsers", "Browsers"),
    ("dev", "Dev tools"),
    ("social", "Social"),
    ("media", "Media"),
    ("creative", "Creative"),
    ("office", "Office"),
    ("utilities", "Utilities"),
    ("other", "Other"),
    ("custom", "My apps"),
];

fn group_name(g: &str) -> &'static str {
    GROUPS.iter().find(|(id, _)| *id == g).map(|(_, n)| *n).unwrap_or("Other")
}

const TINTS: [Col; 8] = [
    (91, 141, 239, 1.0),
    (139, 92, 246, 1.0),
    (20, 184, 166, 1.0),
    (249, 115, 22, 1.0),
    (239, 68, 68, 1.0),
    (34, 197, 94, 1.0),
    (234, 179, 8, 1.0),
    (236, 72, 153, 1.0),
];

fn tint(name: &str) -> Col {
    TINTS[name.chars().next().map(|c| c as usize).unwrap_or(0) % TINTS.len()]
}

fn lighten(col: Col) -> Col {
    let f = |v: u8| (v as f32 + (255.0 - v as f32) * 0.22) as u8;
    (f(col.0), f(col.1), f(col.2), col.3)
}

fn glyph(kind: &str) -> &'static str {
    match kind {
        "folder" => "📁",
        "shortcut" => "🔗",
        "app" => "⚙️",
        "image" => "🖼️",
        "audio" => "🎵",
        "video" => "🎬",
        "pdf" => "📕",
        "archive" => "🗜️",
        _ => "📄",
    }
}

/// An item's picture in the square (x, y, s): its real icon; a game's cover cut to a rounded
/// square; or a tinted tile with its initial (a glyph for desktop shortcuts).
fn draw_icon(cx: &mut Cx, it: &Item, x: f32, y: f32, s: f32, load: bool) {
    let inset = s * 0.04;
    let tile = r(x + inset, y + inset, s - 2.0 * inset, s - 2.0 * inset);
    let rad = s * 0.23;
    if let Some(u) = icon_uri(it.path, it.kind, load) {
        if let Some(bmp) = cx.image(&u) {
            if u.starts_with("data:image/jpeg") {
                cx.draw_image(&bmp, tile, rad);
                cx.outline(tile, rad, (255, 255, 255, 0.25), 0.6);
            } else {
                cx.draw_image(&bmp, r(x, y, s, s), 0.0);
            }
            return;
        }
    }
    if let Some(kind) = it.kind {
        cx.emoji(glyph(kind), x + s / 2.0, y + s / 2.0, s * 0.36);
        return;
    }
    let t = tint(it.name);
    cx.fill(r(tile.left, tile.top + 2.0, s - 2.0 * inset, s - 2.0 * inset), rad, (0, 0, 0, 0.22));
    cx.fill_v(tile, rad, lighten(t), t);
    cx.outline(tile, rad, (255, 255, 255, 0.25), 0.6);
    let initial: String = it.name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
    cx.text(&initial, tile, s * 0.42, 700, Al::Center, WHITE);
}

/// The little hop an icon makes when it is opened (px, negative is up).
fn bounce(launch: &Option<(String, Instant)>, path: &str) -> f32 {
    use std::f32::consts::PI;
    match launch {
        Some((p, at)) if p == path => {
            let t = at.elapsed().as_secs_f32() / 0.65;
            if t < 0.55 {
                -10.0 * (PI * t / 0.55).sin()
            } else if t < 1.0 {
                -4.0 * (PI * (t - 0.55) / 0.45).sin()
            } else {
                0.0
            }
        }
        _ => 0.0,
    }
}

fn animating(launch: &Option<(String, Instant)>) -> bool {
    launch.as_ref().is_some_and(|(_, at)| at.elapsed().as_secs_f32() < 0.7)
}

/// One app in a grid cell: icon on top (swells on hover), name under it, optional tick.
#[allow(clippy::too_many_arguments)]
fn app_cell(cx: &mut Cx, it: &Item, cell: D2D_RECT_F, s: f32, label: bool, id: u32, hop: f32, check: Option<bool>, load: bool) {
    let hover = cx.hit(id, cell);
    let pressed = cx.is_pressed(id);
    let k = if pressed { 0.93 } else if hover { 1.07 } else { 1.0 };
    let ss = s * k;
    let mid = (cell.left + cell.right) / 2.0;
    let y = cell.top + (s - ss) / 2.0 - if hover { 2.0 } else { 0.0 } + hop;
    draw_icon(cx, it, mid - ss / 2.0, y, ss, load);
    if label {
        let fs = if s < 40.0 { 10.0 } else { 11.0 };
        cx.text(it.name, r(cell.left, cell.top + s + 4.0, cell.right - cell.left, fs + 3.0), fs, 550, Al::Center, WHITE);
    }
    if check == Some(true) {
        let (bx, by) = (mid + s / 2.0 - 3.0, cell.top + 3.0);
        cx.circle(bx, by, 7.0, (10, 132, 255, 1.0));
        cx.text("✓", r(bx - 7.0, by - 7.0, 14.0, 14.0), 10.0, 700, Al::Center, WHITE);
    }
}

/// The "+N" tile that opens the whole group.
fn more_cell(cx: &mut Cx, cell: D2D_RECT_F, s: f32, n: usize, label: bool, k: f32) {
    let hover = cx.hit(MORE, cell);
    let ss = s * if cx.is_pressed(MORE) { 0.93 } else if hover { 1.07 * k } else { k };
    let mid = (cell.left + cell.right) / 2.0;
    let tile = r(mid - ss * 0.46, cell.top + (s - ss) / 2.0 + ss * 0.04, ss * 0.92, ss * 0.92);
    cx.fill(tile, ss * 0.23, (255, 255, 255, if hover { 0.24 } else { 0.16 }));
    cx.outline(tile, ss * 0.23, (255, 255, 255, 0.25), 0.6);
    cx.text(&format!("+{n}"), tile, 15.0, 700, Al::Center, WHITE);
    if label {
        cx.text("More", r(cell.left, cell.top + s + 4.0, cell.right - cell.left, 14.0), 11.0, 550, Al::Center, WHITE);
    }
}

/// A small pill button for the header.
fn pill(cx: &mut Cx, id: u32, right: f32, label: &str) -> f32 {
    let w = cx.text_w(label, 11.0, 600) + 18.0;
    let area = r(right - w, 0.0, w, 20.0);
    let hover = cx.hit(id, area);
    cx.fill(area, 7.0, (0, 0, 0, if hover { 0.45 } else { 0.3 }));
    cx.text(label, area, 11.0, 600, Al::Center, WHITE);
    w
}

/// A string list setting (["a", "b"]).
fn str_list(opts: &Value, key: &str) -> Vec<String> {
    opts.get(key)
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

fn toggle_in(act: &mut Act, key: &str, path: &str) {
    let mut v = str_list(act.opts, key);
    if let Some(i) = v.iter().position(|p| p == path) {
        v.remove(i);
    } else {
        v.push(path.to_string());
    }
    act.set_opt(key, json!(v));
}

// —— the picker shown while editing: a search field over a scrolling grid ——

#[derive(Default)]
struct Picker {
    open: bool,
    query: String,
    scroll: usize,
    /// Paths of the matches, in the order drawn (for clicks and Enter).
    paths: Vec<String>,
    /// Which match Enter picks next (one-app widget).
    cycle: usize,
}

fn paint_picker(cx: &mut Cx, pk: &mut Picker, items: &[Item], top: f32, chosen: &dyn Fn(&str) -> bool, load: bool) {
    cx.field(FIELD, r(0.0, top, cx.w, 22.0), &pk.query, "Type to search");
    let q = pk.query.trim().to_lowercase();
    let list: Vec<&Item> = items.iter().filter(|it| q.is_empty() || it.name.to_lowercase().contains(&q) || it.cat.contains(&q)).collect();
    pk.paths = list.iter().map(|it| it.path.to_string()).collect();
    let body_top = top + 28.0;
    let bh = (cx.h - body_top).max(20.0);
    if list.is_empty() {
        cx.text(if items.is_empty() { "Nothing found yet…" } else { "No matches" }, r(0.0, body_top, cx.w, bh), 12.0, 500, Al::Center, DIM);
        return;
    }
    let (s, cw, ch, gap) = (34.0, 54.0, 50.0, 4.0);
    let cols = (((cx.w + gap) / (cw + gap)).floor() as usize).max(1);
    let rows_vis = (((bh + gap) / (ch + gap)).floor() as usize).max(1);
    let rows = list.len().div_ceil(cols);
    pk.scroll = pk.scroll.min(rows.saturating_sub(rows_vis));
    let cell_w = (cx.w - gap * (cols as f32 - 1.0)) / cols as f32;
    let start = pk.scroll * cols;
    for (n, it) in list.iter().enumerate().skip(start).take(rows_vis * cols) {
        let (row, col) = ((n - start) / cols, (n - start) % cols);
        let cell = r(col as f32 * (cell_w + gap), body_top + row as f32 * (ch + gap), cell_w, ch);
        app_cell(cx, it, cell, s, true, PICK_BASE + n as u32, 0.0, Some(chosen(it.path)), load);
    }
    cx.hit(PICK_BODY, r(0.0, body_top, cx.w, bh));
    if rows > rows_vis {
        // where we are in the list
        let track = r(cx.w - 2.0, body_top, 2.0, bh);
        cx.fill(track, 1.0, (255, 255, 255, 0.12));
        let th = (bh * rows_vis as f32 / rows as f32).max(10.0);
        let ty = body_top + (bh - th) * pk.scroll as f32 / (rows - rows_vis) as f32;
        cx.fill(r(cx.w - 2.0, ty, 2.0, th), 1.0, (255, 255, 255, 0.6));
    }
}

enum Pk {
    /// Not the picker's event.
    Nothing,
    Handled,
    Pick(String),
    Enter,
}

fn picker_event(pk: &mut Picker, ev: &Ev, act: &mut Act) -> Pk {
    match ev {
        Ev::Char(FIELD, ch) => {
            if !ch.is_control() {
                pk.query.push(*ch);
                pk.scroll = 0;
                pk.cycle = 0;
            }
            Pk::Handled
        }
        Ev::Key(FIELD, 8) => {
            pk.query.pop();
            pk.scroll = 0;
            pk.cycle = 0;
            Pk::Handled
        }
        Ev::Key(FIELD, 13) => Pk::Enter,
        Ev::Key(FIELD, 27) => {
            pk.open = false;
            act.focus(None);
            Pk::Handled
        }
        Ev::Click(CHOOSE) => {
            pk.open = !pk.open;
            pk.query.clear();
            pk.scroll = 0;
            pk.cycle = 0;
            act.focus(if pk.open { Some(FIELD) } else { None });
            Pk::Handled
        }
        Ev::Click(PICK_BODY) => Pk::Handled,
        Ev::Click(id) if *id >= PICK_BASE => match pk.paths.get((*id - PICK_BASE) as usize) {
            Some(p) => Pk::Pick(p.clone()),
            None => Pk::Handled,
        },
        Ev::Wheel(_, d) if pk.open => {
            if *d > 0.0 {
                pk.scroll = pk.scroll.saturating_sub(1);
            } else {
                pk.scroll += 1;
            }
            Pk::Handled
        }
        _ => Pk::Nothing,
    }
}

// —— sample apps for gallery previews ——

fn sample_names(group: &str) -> &'static [&'static str] {
    match group {
        "games" => &["Steam", "Minecraft", "Fortnite", "Epic Games", "Valorant", "Rocket League", "Roblox", "Terraria"],
        "browsers" => &["Chrome", "Firefox", "Edge", "Brave", "Opera", "Vivaldi"],
        "dev" => &["VS Code", "Terminal", "GitHub Desktop", "Docker", "Postman", "Python", "Git Bash"],
        "social" => &["Discord", "WhatsApp", "Telegram", "Slack", "Teams", "Zoom"],
        "media" => &["Spotify", "VLC", "Netflix", "Photos", "OBS Studio", "Audacity"],
        "creative" => &["Photoshop", "Figma", "Blender", "Premiere", "Illustrator", "Krita"],
        "office" => &["Word", "Excel", "PowerPoint", "Outlook", "OneNote", "Notion"],
        "utilities" => &["Settings", "Calculator", "Notepad", "Snipping Tool", "7-Zip", "Task Manager"],
        _ => &["Spotify", "Chrome", "Discord", "VS Code", "Steam", "Word"],
    }
}

fn samples(group: &'static str) -> Vec<Item<'static>> {
    sample_names(group).iter().map(|n| Item { name: n, path: "", kind: None, cat: group }).collect()
}

fn static_group(g: &str) -> &'static str {
    GROUPS.iter().find(|(id, _)| *id == g).map(|(id, _)| *id).unwrap_or("games")
}

// —— apps.group (and apps.games, apps.browsers…): a group of apps ——

struct Group {
    /// Fixed by the gallery entry; None reads the "appGroup" setting.
    fixed: Option<&'static str>,
    /// How often each app was opened from here (most-used first).
    uses: HashMap<String, u64>,
    /// Showing every app of the group (after "+N").
    expanded: bool,
    scroll: usize,
    /// Paths of the items drawn, by hit id.
    paths: Vec<String>,
    launch: Option<(String, Instant)>,
    picker: Picker,
}

impl Group {
    fn new(state: Value, fixed: Option<&'static str>) -> Self {
        let uses = state
            .get("uses")
            .and_then(|u| u.as_object())
            .map(|m| m.iter().filter_map(|(k, v)| v.as_u64().map(|n| (k.clone(), n))).collect())
            .unwrap_or_default();
        Group { fixed, uses, expanded: false, scroll: 0, paths: Vec::new(), launch: None, picker: Picker::default() }
    }
}

impl Widget for Group {
    fn paint(&mut self, cx: &mut Cx) {
        let group = self.fixed.unwrap_or_else(|| static_group(&cx.opt("appGroup")));
        let custom = group == "custom";
        let name = group_name(group);
        if !cx.edit || cx.preview {
            self.picker.open = false;
        }
        if cx.edit {
            self.expanded = false;
        }
        let load = !cx.preview;
        let all = apps(load);
        let chosen = str_list(cx.opts, "appPaths");
        let mut items: Vec<Item> = match all {
            None => Vec::new(),
            Some(all) if custom => chosen.iter().filter_map(|p| all.iter().find(|a| &a.path == p)).map(app_item).collect(),
            Some(all) => {
                let mut v: Vec<Item> = all.iter().filter(|a| a.category == group).map(app_item).collect();
                let uses = &self.uses;
                v.sort_by(|a, b| {
                    let (ua, ub) = (uses.get(a.path).copied().unwrap_or(0), uses.get(b.path).copied().unwrap_or(0));
                    ub.cmp(&ua).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                });
                v
            }
        };
        if cx.preview && items.is_empty() {
            items = samples(group);
        }
        self.paths = items.iter().map(|it| it.path.to_string()).collect();

        // header: the group's name; on the right the hovered app, "Done", or "Choose…"
        let mut right = cx.w;
        if cx.edit && custom && !cx.preview {
            right -= pill(cx, CHOOSE, right, if self.picker.open { "Done" } else { "Choose…" }) + 6.0;
        } else if self.expanded {
            right -= pill(cx, DONE, right, "Done") + 6.0;
        } else if let Some(i) = cx.hover.filter(|h| (APP_BASE..APP_BASE + APP_MAX).contains(h)).map(|h| (h - APP_BASE) as usize) {
            if let Some(it) = items.get(i) {
                let n = it.name.to_string();
                cx.text(&n, r(cx.w * 0.4, 0.0, cx.w * 0.6, 20.0), 11.0, 500, Al::Right, DIM);
                right = cx.w * 0.4;
            }
        }
        let title = if self.expanded { format!("{name} · {}", items.len()) } else { name.to_string() };
        cx.text(&title, r(0.0, 0.0, right.max(20.0), 20.0), 13.0, 650, Al::Left, WHITE);
        let top = 26.0;
        let bh = cx.h - top;

        if self.picker.open {
            let every: Vec<Item> = all.map(|a| a.iter().map(app_item).collect()).unwrap_or_default();
            paint_picker(cx, &mut self.picker, &every, top, &|p: &str| chosen.iter().any(|c| c == p), load);
            return;
        }
        if items.is_empty() {
            let msg = if all.is_none() {
                "Finding your apps…".to_string()
            } else if custom {
                if cx.edit { "Press Choose… to add apps".into() } else { "Edit widgets to add apps".into() }
            } else {
                format!("No {} found", name.to_lowercase())
            };
            cx.text(&msg, r(0.0, top, cx.w, bh), 12.0, 500, Al::Center, alpha(WHITE, 0.75));
            return;
        }

        let dock = (cx.style == "dock" || cx.opt("layout") == "dock") && !self.expanded;
        if dock {
            self.paint_dock(cx, &items, top, load);
        } else {
            self.paint_grid(cx, &items, top, load);
        }
    }

    fn event(&mut self, ev: Ev, act: &mut Act) {
        match picker_event(&mut self.picker, &ev, act) {
            Pk::Nothing => {}
            Pk::Handled => return,
            Pk::Pick(p) => return toggle_in(act, "appPaths", &p),
            Pk::Enter => {
                if let Some(p) = self.picker.paths.first().cloned() {
                    toggle_in(act, "appPaths", &p);
                }
                return;
            }
        }
        match ev {
            Ev::Click(id) if (APP_BASE..APP_BASE + APP_MAX).contains(&id) => {
                if let Some(p) = self.paths.get((id - APP_BASE) as usize).cloned() {
                    if p.is_empty() {
                        return;
                    }
                    *self.uses.entry(p.clone()).or_insert(0) += 1;
                    act.save(json!({ "uses": self.uses }));
                    act.open(&p);
                    self.launch = Some((p, Instant::now()));
                }
            }
            Ev::Click(MORE) => {
                self.expanded = true;
                self.scroll = 0;
            }
            Ev::Click(DONE) => self.expanded = false,
            Ev::Wheel(_, d) if self.expanded => {
                if d > 0.0 {
                    self.scroll = self.scroll.saturating_sub(1);
                } else {
                    self.scroll += 1;
                }
            }
            _ => {}
        }
    }

    fn interval_ms(&self) -> u32 {
        if animating(&self.launch) {
            16
        } else {
            1000
        }
    }

    fn wants_text(&self, id: u32) -> bool {
        id == FIELD
    }
}

impl Group {
    /// Big icons with names (icons alone when short); "+N" opens the whole group.
    fn paint_grid(&mut self, cx: &mut Cx, items: &[Item], top: f32, load: bool) {
        let bh = cx.h - top;
        let compact = bh < 96.0 && !self.expanded;
        let (s, iw, ih) = if compact { (46.0, 50.0, 48.0) } else { (52.0, 60.0, 70.0) };
        let gap = 6.0;
        let cols = (((cx.w + gap) / (iw + gap)).floor() as usize).max(1);
        let rows = (((bh + gap) / (ih + gap)).floor() as usize).max(1);
        let cell_w = (cx.w - gap * (cols as f32 - 1.0)) / cols as f32;
        let y0 = if compact { top + ((bh - rows as f32 * ih - (rows as f32 - 1.0) * gap) / 2.0).max(0.0) } else { top };
        let cell_at = |n: usize| r((n % cols) as f32 * (cell_w + gap), y0 + (n / cols) as f32 * (ih + gap), cell_w, ih);

        if self.expanded {
            let total_rows = items.len().div_ceil(cols);
            self.scroll = self.scroll.min(total_rows.saturating_sub(rows));
            let start = self.scroll * cols;
            for (i, it) in items.iter().enumerate().skip(start).take(rows * cols) {
                let hop = bounce(&self.launch, it.path);
                app_cell(cx, it, cell_at(i - start), s, true, APP_BASE + i as u32, hop, None, load);
            }
            cx.hit(BODY, r(0.0, top, cx.w, bh));
            if total_rows > rows {
                let th = (bh * rows as f32 / total_rows as f32).max(10.0);
                let ty = top + (bh - th) * self.scroll as f32 / (total_rows - rows) as f32;
                cx.fill(r(cx.w - 2.0, top, 2.0, bh), 1.0, (255, 255, 255, 0.12));
                cx.fill(r(cx.w - 2.0, ty, 2.0, th), 1.0, (255, 255, 255, 0.6));
            }
            return;
        }

        let cap = cols * rows;
        let overflow = if items.len() > cap { items.len() - (cap - 1) } else { 0 };
        let visible = if overflow > 0 { cap - 1 } else { items.len() };
        for (i, it) in items.iter().take(visible).enumerate() {
            let hop = bounce(&self.launch, it.path);
            app_cell(cx, it, cell_at(i), s, !compact, APP_BASE + i as u32, hop, None, load);
        }
        if overflow > 0 {
            more_cell(cx, cell_at(visible), s, overflow, !compact, 1.0);
        }
    }

    /// One row on a glass shelf; the icon under the pointer (and its neighbours) swell.
    fn paint_dock(&mut self, cx: &mut Cx, items: &[Item], top: f32, load: bool) {
        let bh = cx.h - top;
        let gap = 6.0;
        let base = 52.0f32.min(bh - 8.0).max(22.0);
        let cap = (((cx.w - 8.0) / (base + gap)).floor() as usize).max(1);
        let overflow = if items.len() > cap { items.len() - (cap - 1) } else { 0 };
        let visible = if overflow > 0 { cap - 1 } else { items.len() };
        let count = visible + usize::from(overflow > 0);
        let hovered = cx.hover.and_then(|h| {
            if h == MORE && overflow > 0 {
                Some(count - 1)
            } else if (APP_BASE..APP_BASE + visible as u32).contains(&h) {
                Some((h - APP_BASE) as usize)
            } else {
                None
            }
        });
        let max_k = ((bh - 6.0) / base).max(1.0);
        let mag = |i: usize| -> f32 {
            let k = match hovered {
                Some(hi) => match i.abs_diff(hi) {
                    0 => 1.4,
                    1 => 1.16,
                    _ => 1.0,
                },
                None => 1.0,
            };
            f32::min(k, max_k)
        };
        // the shelf
        let shelf_h = 42.0f32.min(bh);
        let shelf = r(0.0, cx.h - shelf_h, cx.w, shelf_h);
        cx.fill(shelf, 16.0, (255, 255, 255, 0.14));
        cx.outline(shelf, 16.0, (255, 255, 255, 0.2), 0.8);
        let total: f32 = (0..count).map(|i| base * mag(i)).sum::<f32>() + gap * (count as f32 - 1.0);
        let mut x = (cx.w - total) / 2.0;
        let bottom = cx.h - 6.0;
        for i in 0..count {
            let s = base * mag(i);
            let cell = r(x, bottom - s, s, s);
            if i < visible {
                let it = &items[i];
                let id = APP_BASE + i as u32;
                cx.hit(id, cell);
                let k = if cx.is_pressed(id) { 0.93 } else { 1.0 };
                let hop = bounce(&self.launch, it.path);
                let ss = s * k;
                draw_icon(cx, it, x + (s - ss) / 2.0, bottom - ss + hop, ss, load);
                if hovered == Some(i) {
                    cx.circle(x + s / 2.0, cx.h - 2.5, 1.6, alpha(WHITE, 0.8));
                }
            } else {
                more_cell(cx, cell, s, overflow, false, 1.0);
            }
            x += s + gap;
        }
    }
}

// —— apps.single: one app on its own ——

#[derive(Default)]
struct Single {
    picker: Picker,
    launch: Option<(String, Instant)>,
}

const OPEN: u32 = 1;

impl Widget for Single {
    fn paint(&mut self, cx: &mut Cx) {
        if !cx.edit || cx.preview {
            self.picker.open = false;
        }
        let load = !cx.preview;
        let all = apps(load);
        let path = cx.opt("appPath");
        if self.picker.open {
            pill(cx, CHOOSE, cx.w, "Done");
            cx.text("Choose an app", r(0.0, 0.0, cx.w - 60.0, 20.0), 13.0, 650, Al::Left, WHITE);
            let every: Vec<Item> = all.map(|a| a.iter().map(app_item).collect()).unwrap_or_default();
            paint_picker(cx, &mut self.picker, &every, 26.0, &|p: &str| p == path, load);
            return;
        }
        let found = all.and_then(|a| a.iter().find(|x| x.path == path)).map(app_item);
        let app = match found {
            Some(a) => Some(a),
            None if cx.preview => Some(Item { name: "Spotify", path: "", kind: None, cat: "media" }),
            None => None,
        };
        if cx.edit && !cx.preview && all.is_some() {
            pill(cx, CHOOSE, cx.w, if app.is_some() { "Change…" } else { "Choose…" });
        }
        let Some(it) = app else {
            let msg = if all.is_none() {
                "…"
            } else if cx.edit {
                "Pick an app"
            } else {
                "Edit widgets to pick an app"
            };
            cx.text(msg, r(0.0, 0.0, cx.w, cx.h), 12.0, 500, Al::Center, alpha(WHITE, 0.75));
            return;
        };
        let kind = group_name(it.cat);
        let kind = if kind == "Other" { "App" } else { kind };
        let hover = cx.hit(OPEN, r(0.0, 0.0, cx.w, cx.h));
        let k = if cx.is_pressed(OPEN) { 0.94 } else if hover { 1.05 } else { 1.0 };
        let hop = bounce(&self.launch, it.path);
        if cx.w >= 220.0 {
            // icon with the name beside it
            let s = (cx.h - 12.0).min(76.0);
            let name_w = cx.text_w(it.name, 16.0, 650).min(cx.w - s - 40.0);
            let total = s + 14.0 + name_w.max(cx.text_w(kind, 12.0, 500));
            let x = ((cx.w - total) / 2.0).max(4.0);
            let ss = s * k;
            draw_icon(cx, &it, x + (s - ss) / 2.0, (cx.h - ss) / 2.0 + hop, ss, load);
            let tx = x + s + 14.0;
            cx.text(it.name, r(tx, cx.h / 2.0 - 21.0, cx.w - tx - 4.0, 22.0), 16.0, 650, Al::Left, WHITE);
            cx.text(kind, r(tx, cx.h / 2.0 + 2.0, cx.w - tx - 4.0, 16.0), 12.0, 500, Al::Left, DIM);
        } else {
            // icon over its name
            let s = (cx.h - 38.0).clamp(28.0, 64.0);
            let y = ((cx.h - s - 34.0) / 2.0).max(0.0);
            let ss = s * k;
            draw_icon(cx, &it, (cx.w - ss) / 2.0, y + (s - ss) / 2.0 + hop, ss, load);
            cx.text(it.name, r(2.0, y + s + 6.0, cx.w - 4.0, 16.0), 12.5, 600, Al::Center, WHITE);
            cx.text(kind, r(2.0, y + s + 22.0, cx.w - 4.0, 13.0), 10.5, 500, Al::Center, DIM);
        }
    }

    fn event(&mut self, ev: Ev, act: &mut Act) {
        let pick = |act: &mut Act, p: &str| act.set_opt("appPath", Value::String(p.to_string()));
        match picker_event(&mut self.picker, &ev, act) {
            Pk::Nothing => {}
            Pk::Handled => return,
            Pk::Pick(p) => {
                pick(act, &p);
                self.picker.open = false;
                act.focus(None);
                return;
            }
            Pk::Enter => {
                // the first match, then the next one each time
                if !self.picker.paths.is_empty() {
                    let p = self.picker.paths[self.picker.cycle % self.picker.paths.len()].clone();
                    self.picker.cycle += 1;
                    pick(act, &p);
                }
                return;
            }
        }
        if let Ev::Click(OPEN) = ev {
            let p = act.opts.get("appPath").and_then(|v| v.as_str()).unwrap_or("").to_string();
            if !p.is_empty() {
                act.open(&p);
                self.launch = Some((p, Instant::now()));
            }
        }
    }

    fn interval_ms(&self) -> u32 {
        if animating(&self.launch) {
            16
        } else {
            1000
        }
    }

    fn wants_text(&self, id: u32) -> bool {
        id == FIELD
    }
}

// —— apps.icons: shortcuts from the desktop folder ——

#[derive(Default)]
struct Icons {
    picker: Picker,
    paths: Vec<String>,
}

fn desk_samples() -> Vec<Item<'static>> {
    [("Documents", "folder"), ("Steam", "shortcut"), ("Photos", "folder"), ("Notes.txt", "doc"), ("Music", "folder"), ("Report.pdf", "pdf")]
        .iter()
        .map(|(n, k)| Item { name: n, path: "", kind: Some(k), cat: k })
        .collect()
}

impl Widget for Icons {
    fn paint(&mut self, cx: &mut Cx) {
        if !cx.edit || cx.preview {
            self.picker.open = false;
        }
        let load = !cx.preview;
        let list = desk(load);
        let all: Vec<Item> = match list {
            Some(l) => l.iter().map(desk_item).collect(),
            None if cx.preview => desk_samples(),
            None => Vec::new(),
        };
        let chosen = str_list(cx.opts, "iconPaths");
        if self.picker.open {
            pill(cx, CHOOSE, cx.w, "Done");
            cx.text("Pick shortcuts", r(0.0, 0.0, cx.w - 60.0, 20.0), 13.0, 650, Al::Left, WHITE);
            paint_picker(cx, &mut self.picker, &all, 26.0, &|p: &str| chosen.iter().any(|c| c == p), load);
            return;
        }
        // the picked ones (in desktop order), or every shortcut when none are picked
        let shown: Vec<Item> = if chosen.is_empty() { all.clone() } else { all.iter().filter(|it| chosen.iter().any(|c| c == it.path)).copied().collect() };
        self.paths = shown.iter().map(|it| it.path.to_string()).collect();
        let mut top = 0.0;
        if cx.edit && !cx.preview {
            pill(cx, CHOOSE, cx.w, "Pick…");
            top = 26.0;
        }
        if shown.is_empty() {
            let msg = if list.is_none() && !cx.preview { "Loading shortcuts…" } else { "No shortcuts on your Desktop" };
            cx.text(msg, r(0.0, top, cx.w, cx.h - top), 12.0, 500, Al::Center, alpha(WHITE, 0.75));
            return;
        }
        let (w, h) = (cx.w, cx.h - top);
        // the column count that makes the tiles biggest, names included
        let n = shown.len();
        let mut best = (1usize, 0.0f32);
        for cols in 1..=n {
            let rows = n.div_ceil(cols);
            let (cw, ch) = (w / cols as f32, h / rows as f32);
            let s = (cw * 0.66).min(ch - 18.0).min(56.0);
            if s > best.1 {
                best = (cols, s);
            }
        }
        let (mut cols, mut s) = best;
        let mut count = n;
        if s < 26.0 {
            // too many to fit: as many as fit at a readable size
            s = 26.0;
            cols = ((w / 44.0).floor() as usize).max(1);
            let rows = ((h / 46.0).floor() as usize).max(1);
            count = (cols * rows).min(n);
        }
        let rows = count.div_ceil(cols);
        let (cw, ch) = (w / cols as f32, h / rows as f32);
        let label = ch - s >= 16.0;
        let block = s + if label { 17.0 } else { 0.0 };
        for (i, it) in shown.iter().take(count).enumerate() {
            let (row, col) = (i / cols, i % cols);
            let cell = r(col as f32 * cw, top + row as f32 * ch, cw, ch);
            let id = APP_BASE + i as u32;
            let hover = cx.hit(id, cell);
            let k = if cx.is_pressed(id) { 0.93 } else if hover { 1.06 } else { 1.0 };
            let ss = s * k;
            let mid = col as f32 * cw + cw / 2.0;
            let ty = cell.top + (ch - block) / 2.0 + (s - ss) / 2.0;
            // a glass tile with the icon on it
            let tile = r(mid - ss / 2.0, ty, ss, ss);
            cx.fill(tile, ss * 0.26, (255, 255, 255, if hover { 0.22 } else { 0.13 }));
            cx.outline(tile, ss * 0.26, (255, 255, 255, 0.24), 0.8);
            let inner = ss * 0.68;
            draw_icon(cx, it, mid - inner / 2.0, ty + (ss - inner) / 2.0, inner, load);
            if label {
                let ly = cell.top + (ch - block) / 2.0 + s + 3.0;
                cx.text(it.name, r(cell.left + 2.0, ly, cw - 4.0, 14.0), 10.5, 550, Al::Center, WHITE);
            }
        }
    }

    fn event(&mut self, ev: Ev, act: &mut Act) {
        match picker_event(&mut self.picker, &ev, act) {
            Pk::Nothing => {}
            Pk::Handled => return,
            Pk::Pick(p) => return toggle_in(act, "iconPaths", &p),
            Pk::Enter => {
                if let Some(p) = self.picker.paths.first().cloned() {
                    toggle_in(act, "iconPaths", &p);
                }
                return;
            }
        }
        if let Ev::Click(id) = ev {
            if let Some(p) = id.checked_sub(APP_BASE).and_then(|i| self.paths.get(i as usize)) {
                if !p.is_empty() {
                    act.open(p);
                }
            }
        }
    }

    fn wants_text(&self, id: u32) -> bool {
        id == FIELD
    }
}

// —— Desktop stacks: the desktop's files in piles by type ——

/// The piles, in order: (id, label).
const PILES: [(&str, &str); 8] = [
    ("folders", "Folders"),
    ("apps", "Apps"),
    ("images", "Images"),
    ("docs", "Documents"),
    ("videos", "Videos"),
    ("music", "Music"),
    ("archives", "Archives"),
    ("other", "Other"),
];
const BACK: u32 = 6100;
const PILE_BASE: u32 = 6200;

/// Which pile a desktop item goes in, by its extension.
fn pile_of(d: &DesktopIconItem) -> usize {
    if d.is_dir {
        return 0;
    }
    let ext = d.path.rsplit('.').next().unwrap_or("").to_lowercase();
    match ext.as_str() {
        "lnk" | "url" | "exe" | "appref-ms" => 1,
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "heic" | "svg" | "ico" | "tif" | "tiff" | "avif" => 2,
        "pdf" | "doc" | "docx" | "txt" | "md" | "rtf" | "odt" | "xls" | "xlsx" | "csv" | "ppt" | "pptx" | "json" => 3,
        "mp4" | "mkv" | "mov" | "avi" | "webm" | "wmv" | "m4v" => 4,
        "mp3" | "wav" | "flac" | "m4a" | "ogg" | "aac" | "wma" => 5,
        "zip" | "rar" | "7z" | "tar" | "gz" | "iso" => 6,
        _ => 7,
    }
}

#[derive(Default)]
struct Stacks {
    /// The pile fanned open (an index into PILES).
    open: Option<usize>,
    /// What each hit id stands for: a pile, or a file's path.
    piles: Vec<usize>,
    paths: Vec<String>,
}

impl Widget for Stacks {
    fn paint(&mut self, cx: &mut Cx) {
        let load = !cx.preview;
        let list = desk(load);
        let samples = [("Holiday.jpg", 2usize), ("Beach.png", 2), ("Notes.txt", 3), ("Report.pdf", 3), ("Budget.xlsx", 3), ("Steam", 1), ("Projects", 0), ("Clip.mp4", 4)];
        // (name, path, kind, pile)
        let items: Vec<(String, String, Option<String>, usize)> = match list {
            Some(l) => l.iter().map(|d| (desk_item(d).name.to_string(), d.path.clone(), Some(d.kind.clone()), pile_of(d))).collect(),
            None if cx.preview => samples.iter().map(|(n, p)| (n.to_string(), String::new(), Some(PILES[*p].0.to_string()), *p)).collect(),
            None => Vec::new(),
        };
        self.piles.clear();
        self.paths.clear();
        if items.is_empty() {
            let msg = if list.is_none() && !cx.preview { "Loading your Desktop…" } else { "Your Desktop is tidy" };
            cx.text(msg, r(0.0, 0.0, cx.w, cx.h), 12.0, 500, Al::Center, alpha(WHITE, 0.75));
            return;
        }
        if let Some(open) = self.open.filter(|&p| items.iter().any(|it| it.3 == p)) {
            // one pile fanned open: back, then its files
            let back = r(0.0, 0.0, 26.0, 22.0);
            let hover = cx.hit(BACK, back);
            cx.fill(back, 7.0, (255, 255, 255, if hover { 0.25 } else { 0.14 }));
            cx.text("‹", back, 15.0, 700, Al::Center, WHITE);
            let files: Vec<&(String, String, Option<String>, usize)> = items.iter().filter(|it| it.3 == open).collect();
            cx.text(&format!("{} · {}", PILES[open].1, files.len()), r(34.0, 0.0, cx.w - 34.0, 22.0), 13.0, 650, Al::Left, WHITE);
            let top = 30.0;
            let (w, h) = (cx.w, cx.h - top);
            let s = 40.0f32.min(w / 4.0 - 10.0).max(24.0);
            let cw = s + 26.0;
            let ch = s + 20.0;
            let cols = ((w / cw).floor() as usize).max(1);
            let rows = ((h / ch).floor() as usize).max(1);
            let cw = w / cols as f32;
            for (i, it) in files.iter().take(cols * rows).enumerate() {
                let (row, col) = (i / cols, i % cols);
                let cell = r(col as f32 * cw, top + row as f32 * ch, cw, ch);
                let id = APP_BASE + i as u32;
                let hover = cx.hit(id, cell);
                let mid = cell.left + cw / 2.0;
                if hover {
                    cx.fill(r(cell.left + 2.0, cell.top, cw - 4.0, ch - 2.0), 9.0, (255, 255, 255, 0.12));
                }
                let item = Item { name: &it.0, path: &it.1, kind: it.2.as_deref(), cat: "" };
                draw_icon(cx, &item, mid - s / 2.0, cell.top + 2.0, s, load);
                cx.text(&it.0, r(cell.left + 2.0, cell.top + s + 3.0, cw - 4.0, 14.0), 10.0, 550, Al::Center, WHITE);
                self.paths.push(it.1.clone());
            }
            return;
        }
        self.open = None;
        // the piles: a few cards fanned behind the top one, the name and count below
        let piles: Vec<(usize, Vec<&(String, String, Option<String>, usize)>)> =
            (0..PILES.len()).map(|p| (p, items.iter().filter(|it| it.3 == p).collect::<Vec<_>>())).filter(|(_, v)| !v.is_empty()).collect();
        let n = piles.len();
        let (w, h) = (cx.w, cx.h);
        let mut best = (1usize, 0.0f32);
        for cols in 1..=n {
            let rows = n.div_ceil(cols);
            let s = (w / cols as f32 * 0.6).min(h / rows as f32 - 22.0).min(58.0);
            if s > best.1 {
                best = (cols, s);
            }
        }
        let (cols, s) = (best.0, best.1.max(22.0));
        let rows = n.div_ceil(cols);
        let (cw, ch) = (w / cols as f32, h / rows as f32);
        for (i, (p, files)) in piles.iter().enumerate() {
            let (row, col) = (i / cols, i % cols);
            let cell = r(col as f32 * cw, row as f32 * ch, cw, ch);
            let id = PILE_BASE + i as u32;
            let hover = cx.hit(id, cell);
            let mid = cell.left + cw / 2.0;
            let top = cell.top + (ch - s - 20.0) / 2.0;
            // the cards behind: more files, more cards (up to two), spreading under the pointer
            let behind = (files.len() - 1).min(2);
            let spread = if hover { 6.0 } else { 3.5 };
            for k in (1..=behind).rev() {
                let off = k as f32 * spread;
                let card = r(mid - s / 2.0 + off, top - off, s, s);
                cx.fill(card, s * 0.24, (255, 255, 255, 0.1 + 0.04 * (2 - k) as f32));
                cx.outline(card, s * 0.24, (255, 255, 255, 0.22), 0.7);
            }
            let card = r(mid - s / 2.0, top, s, s);
            cx.fill(card, s * 0.24, (255, 255, 255, if hover { 0.24 } else { 0.16 }));
            cx.outline(card, s * 0.24, (255, 255, 255, 0.3), 0.8);
            let first = files[0];
            let item = Item { name: &first.0, path: &first.1, kind: first.2.as_deref(), cat: "" };
            let inner = s * 0.66;
            draw_icon(cx, &item, mid - inner / 2.0, top + (s - inner) / 2.0, inner, load);
            cx.text(&format!("{} {}", PILES[*p].1, files.len()), r(cell.left + 2.0, top + s + 4.0, cw - 4.0, 15.0), 10.5, 600, Al::Center, WHITE);
            self.piles.push(*p);
        }
    }

    fn event(&mut self, ev: Ev, act: &mut Act) {
        let Ev::Click(id) = ev else { return };
        if id == BACK {
            self.open = None;
        } else if let Some(&p) = id.checked_sub(PILE_BASE).and_then(|i| self.piles.get(i as usize)) {
            self.open = Some(p);
        } else if let Some(path) = id.checked_sub(APP_BASE).and_then(|i| self.paths.get(i as usize)) {
            if !path.is_empty() {
                act.open(path);
            }
        }
    }
}

// —— the gallery ——

const GROUP_SIZES: &[&str] = &["medium", "large", "xlarge", "small"];
const GROUP_STYLES: &[(&str, &str)] = &[("grid", "Grid"), ("dock", "Dock")];

fn group_def(id: &'static str, label: &'static str, blurb: &'static str, icon: &'static str, make: fn(Value) -> Box<dyn Widget>) -> Def {
    Def { id, label, blurb, icon, category: "apps", sizes: GROUP_SIZES, styles: GROUP_STYLES, glass: true, make }
}

pub fn defs() -> Vec<Def> {
    vec![
        group_def("apps.games", "Games", "Your games, most played first", "🎮", |s| Box::new(Group::new(s, Some("games")))),
        group_def("apps.browsers", "Browsers", "Your web browsers", "🌐", |s| Box::new(Group::new(s, Some("browsers")))),
        group_def("apps.dev", "Dev tools", "Editors, terminals and dev apps", "🛠️", |s| Box::new(Group::new(s, Some("dev")))),
        group_def("apps.social", "Social", "Chat and call apps", "💬", |s| Box::new(Group::new(s, Some("social")))),
        group_def("apps.media", "Media", "Music, video and photo apps", "🎬", |s| Box::new(Group::new(s, Some("media")))),
        group_def("apps.creative", "Creative", "Design, drawing and editing apps", "🎨", |s| Box::new(Group::new(s, Some("creative")))),
        group_def("apps.office", "Office", "Documents, sheets and mail", "📊", |s| Box::new(Group::new(s, Some("office")))),
        group_def("apps.utilities", "Utilities", "Tools and system apps", "🧰", |s| Box::new(Group::new(s, Some("utilities")))),
        group_def("apps.custom", "My apps", "The apps you pick", "⭐", |s| Box::new(Group::new(s, Some("custom")))),
        group_def("apps.group", "App group", "Apps of the type set in its settings", "📱", |s| Box::new(Group::new(s, None))),
        Def {
            id: "apps.single",
            label: "One app",
            blurb: "One app's big icon; click to open it",
            icon: "🚀",
            category: "apps",
            sizes: &["small", "medium"],
            styles: &[],
            glass: true,
            make: |_| Box::<Single>::default(),
        },
        Def {
            id: "apps.icons",
            label: "Desktop icons",
            blurb: "Shortcuts from your Desktop folder",
            icon: "🗂️",
            category: "apps",
            sizes: &["medium", "small", "large"],
            styles: &[],
            glass: true,
            make: |_| Box::<Icons>::default(),
        },
        Def {
            id: "apps.stacks",
            label: "Desktop stacks",
            blurb: "Your Desktop's files in piles by type; click a pile to open it",
            icon: "🗃️",
            category: "apps",
            sizes: &["large", "medium", "xlarge"],
            styles: &[],
            glass: true,
            make: |_| Box::<Stacks>::default(),
        },
    ]
}
