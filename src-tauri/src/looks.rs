//! Looks: the taskbar's style, the desktop's widgets and the wallpaper, saved as one file
//! (`.dhlook`) to share or keep, and a few ready-made ones.

use base64::Engine;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

/// The taskbar settings a look carries (not the screen, chips or other personal choices).
const BAR_KEYS: [&str; 6] = ["theme", "start", "island", "size", "corners", "ambient"];
/// The largest wallpaper packed into a look.
const MAX_WALL: u64 = 15 * 1024 * 1024;

/// Ready-made looks: (name, taskbar theme, island colour, Start button colour).
pub const PRESETS: [(&str, &str, &str, &str); 5] = [
    ("Midnight", "obsidian", "black", "graphite"),
    ("Frost", "frost", "glass", "white"),
    ("Sakura", "rose", "cover", "pink"),
    ("Ocean", "cerulean", "theme", "cyan"),
    ("Desert", "sand", "cover", "orange"),
];

fn get(app: &AppHandle, key: &str) -> Option<String> {
    let db = app.try_state::<crate::db::DbState>()?;
    let v = crate::db::get_setting(&db.lock(), key).ok();
    v
}

fn put(app: &AppHandle, key: &str, value: &str) {
    if let Some(db) = app.try_state::<crate::db::DbState>() {
        let _ = crate::db::set_setting(&db.lock(), key, value);
    }
}

fn bar_prefs(app: &AppHandle) -> Map<String, Value> {
    get(app, "dock_bar_prefs").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

/// Puts these taskbar settings over the current ones.
fn apply_bar(app: &AppHandle, bar: &Map<String, Value>) {
    let mut prefs = bar_prefs(app);
    for k in BAR_KEYS {
        if let Some(v) = bar.get(k) {
            prefs.insert(k.to_string(), v.clone());
        }
    }
    put(app, "dock_bar_prefs", &Value::Object(prefs).to_string());
    crate::native_bar::native_bar_refresh();
}

/// A ready-made look: only the taskbar and island (your widgets and wallpaper stay).
pub fn apply_preset(app: &AppHandle, i: usize) {
    let Some((_, theme, island, start)) = PRESETS.get(i) else { return };
    let mut bar = Map::new();
    bar.insert("theme".into(), json!(theme));
    bar.insert("island".into(), json!(island));
    bar.insert("start".into(), json!(start));
    apply_bar(app, &bar);
}

/// Saves the current look to Documents\Desktop Hub looks\<name>.dhlook.
pub fn save(app: &AppHandle) -> Result<PathBuf, String> {
    let prefs = bar_prefs(app);
    let bar: Map<String, Value> = BAR_KEYS.iter().filter_map(|k| prefs.get(*k).map(|v| (k.to_string(), v.clone()))).collect();
    let layout: Value = get(app, "desktop_layout").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null);
    let mut doc = json!({ "kind": "desktop-hub-look", "version": 1, "bar": bar, "widgets": layout });
    if let Some(wall) = crate::desktop_icons::wallpaper_path().map(PathBuf::from) {
        if std::fs::metadata(&wall).is_ok_and(|m| m.len() <= MAX_WALL) {
            if let Ok(bytes) = std::fs::read(&wall) {
                let ext = wall.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_else(|| "jpg".into());
                doc["wallpaper"] = json!({ "ext": ext, "data": base64::engine::general_purpose::STANDARD.encode(bytes) });
            }
        }
    }
    let dir = std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("Documents")).ok_or("no Documents folder")?.join("Desktop Hub looks");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let name = format!("My look {}", chrono::Local::now().format("%Y-%m-%d %H.%M"));
    let path = dir.join(format!("{name}.dhlook"));
    std::fs::write(&path, doc.to_string()).map_err(|e| e.to_string())?;
    Ok(path)
}

/// Puts on a saved look. Your current wallpaper is remembered ("Back to my old one").
pub fn load(app: &AppHandle, path: &Path) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let doc: Value = serde_json::from_str(&text).map_err(|_| "not a look file".to_string())?;
    if doc["kind"] != "desktop-hub-look" {
        return Err("not a look file".into());
    }
    if let Some(bar) = doc["bar"].as_object() {
        apply_bar(app, bar);
    }
    if doc["widgets"].is_object() {
        // a safety copy of the widgets it replaces
        if let Some(old) = get(app, "desktop_layout") {
            put(app, "desktop_layout_before_look", &old);
        }
        put(app, "desktop_layout", &doc["widgets"].to_string());
        crate::native_desk::reload();
    }
    if let (Some(ext), Some(data)) = (doc["wallpaper"]["ext"].as_str(), doc["wallpaper"]["data"].as_str()) {
        let ext: String = ext.chars().filter(|c| c.is_ascii_alphanumeric()).take(5).collect();
        if ["jpg", "jpeg", "png", "bmp", "webp"].contains(&ext.as_str()) {
            let bytes = base64::engine::general_purpose::STANDARD.decode(data).map_err(|_| "the wallpaper in it is damaged".to_string())?;
            let dir = app.path().app_data_dir().map_err(|e| e.to_string())?.join("looks");
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "look".into());
            let stem: String = stem.chars().filter(|c| c.is_alphanumeric() || " -_.".contains(*c)).collect();
            let wall = dir.join(format!("{stem}.{ext}"));
            std::fs::write(&wall, bytes).map_err(|e| e.to_string())?;
            crate::wallpaper::set(app, &wall);
        }
    }
    Ok(())
}

/// LUCENT_PROBE_LOOK=1 (testing): saves a look, then puts on a copy of it without the
/// wallpaper (so nothing visible changes), and logs what happened.
pub fn probe(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(10));
        match save(&app) {
            Ok(p) => {
                let text = std::fs::read_to_string(&p).unwrap_or_default();
                let mut doc: Value = serde_json::from_str(&text).unwrap_or_default();
                crate::boot_log::step(&format!(
                    "look saved: {} bytes, bar keys {:?}, widgets {}, wallpaper {} bytes",
                    text.len(),
                    doc["bar"].as_object().map(|m| m.keys().cloned().collect::<Vec<_>>()).unwrap_or_default(),
                    doc["widgets"]["tiles"].as_array().map(|t| t.len()).unwrap_or(0),
                    doc["wallpaper"]["data"].as_str().map(|d| d.len() * 3 / 4).unwrap_or(0)
                ));
                doc.as_object_mut().map(|m| m.remove("wallpaper"));
                let copy = p.with_file_name("probe-no-wallpaper.dhlook");
                let _ = std::fs::write(&copy, doc.to_string());
                let r = load(&app, &copy);
                crate::boot_log::step(&format!("look put on: {r:?}"));
                let _ = std::fs::remove_file(&copy);
                let _ = std::fs::remove_file(&p);
            }
            Err(e) => crate::boot_log::step(&format!("look save failed: {e}")),
        }
    });
}
