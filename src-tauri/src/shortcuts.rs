//! Keyboard shortcuts: every Desktop Hub action with its keys, changeable in Hub → Settings →
//! Shortcuts. Each action cycles through a few combinations that don't clash with Windows,
//! or Off. The taskbar registers them and runs them.

use tauri::{AppHandle, Manager};

/// (id, label, the combinations it can have; the first is the default)
pub const ACTIONS: [(&str, &str, &[&str]); 12] = [
    ("clipboard", "Clipboard history", &["Ctrl+Alt+V", "Ctrl+Shift+V", "Ctrl+Alt+H"]),
    ("seethrough", "See-through window", &["Ctrl+Alt+T", "Ctrl+Alt+9", "Ctrl+Alt+F6"]),
    ("notifications", "Notification center", &["Ctrl+Alt+N", "Ctrl+Shift+N", "Ctrl+Alt+B"]),
    ("spotlight", "Spotlight", &["Alt+Space", "Ctrl+Alt+Space", "Ctrl+Shift+Space"]),
    ("overview", "All windows", &["Ctrl+Alt+Up", "Ctrl+Alt+W", "Ctrl+Shift+Up"]),
    ("record", "Record the screen", &["Ctrl+Alt+R", "Ctrl+Shift+R", "Ctrl+Alt+F9"]),
    ("clip", "Save a clip", &["Ctrl+Alt+G", "Ctrl+Alt+F10", "Ctrl+Shift+G"]),
    ("focus", "Focus on / off", &["Ctrl+Alt+F", "Ctrl+Shift+F", "Ctrl+Alt+F8"]),
    ("momo", "Ask Momo", &["Ctrl+Alt+A", "Ctrl+Shift+M", "Ctrl+Alt+Enter", "Ctrl+Alt+M"]),
    ("ruler", "Screen ruler", &["Ctrl+Alt+P", "Ctrl+Shift+P", "Ctrl+Alt+F7"]),
    ("overlay", "Game overlay on / off", &["Ctrl+Shift+O", "Ctrl+Alt+O", "Ctrl+Alt+F11"]),
    ("snip", "Momo's screen snip", &["Ctrl+Alt+X", "Ctrl+Shift+F9", "Ctrl+Alt+F5"]),
];

/// Shortcuts another app already holds (Windows refused them), by id.
static TAKEN: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// Marks whether `id`'s keys could be registered.
pub fn set_taken(id: &str, taken: bool) {
    if let Ok(mut t) = TAKEN.lock() {
        t.retain(|x| x != id);
        if taken {
            t.push(id.to_string());
        }
    }
}

/// True when another app already holds `id`'s keys.
pub fn is_taken(id: &str) -> bool {
    TAKEN.lock().is_ok_and(|t| t.iter().any(|x| x == id))
}

/// The keys for `id` now ("Off" when switched off).
pub fn get(app: &AppHandle, id: &str) -> String {
    let saved: serde_json::Value = app
        .try_state::<crate::db::DbState>()
        .and_then(|db| crate::db::get_setting(&db.lock(), "shortcuts").ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    saved[id].as_str().map(str::to_string).unwrap_or_else(|| ACTIONS.iter().find(|(a, _, _)| *a == id).map(|(_, _, c)| c[0].to_string()).unwrap_or_else(|| "Off".into()))
}

/// The next choice for `id` (… → Off → the first again).
pub fn cycle(app: &AppHandle, id: &str) {
    let Some((_, _, choices)) = ACTIONS.iter().find(|(a, _, _)| *a == id) else { return };
    let now = get(app, id);
    let next = match choices.iter().position(|c| *c == now) {
        Some(i) if i + 1 < choices.len() => choices[i + 1].to_string(),
        Some(_) => "Off".to_string(),
        None => choices[0].to_string(),
    };
    let Some(db) = app.try_state::<crate::db::DbState>() else { return };
    let conn = db.lock();
    let mut saved: serde_json::Map<String, serde_json::Value> = crate::db::get_setting(&conn, "shortcuts").ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    saved.insert(id.to_string(), serde_json::Value::String(next));
    let _ = crate::db::set_setting(&conn, "shortcuts", &serde_json::Value::Object(saved).to_string());
    drop(conn);
    crate::native_bar::native_bar_refresh();
}

/// "Ctrl+Alt+R" → (modifier flags, virtual key).
pub fn parse(combo: &str) -> Option<(u32, u32)> {
    if combo == "Off" {
        return None;
    }
    let mut mods = 0x4000; // MOD_NOREPEAT
    let mut vk = None;
    for part in combo.split('+') {
        match part {
            "Ctrl" => mods |= 0x2,
            "Alt" => mods |= 0x1,
            "Shift" => mods |= 0x4,
            "Win" => mods |= 0x8,
            "Space" => vk = Some(0x20),
            "Enter" => vk = Some(0x0D),
            "Up" => vk = Some(0x26),
            p if p.len() > 1 && p.starts_with('F') => vk = p[1..].parse::<u32>().ok().map(|n| 0x6F + n),
            p if p.len() == 1 => vk = p.chars().next().map(|c| c.to_ascii_uppercase() as u32),
            _ => {}
        }
    }
    Some((mods, vk?))
}
