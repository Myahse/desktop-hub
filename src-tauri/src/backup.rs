//! Backup & restore: the whole setup in one `.dhub` file (JSON), to move to another PC or to
//! come back to after a reinstall. Settings, widgets, notes, events, feeds, topics, YouTube
//! channels, Start with Windows, and Momo's notebook, chat and personality.
//!
//! Left out on purpose: saved connections (they can hold passwords) and this screen's
//! window positions.

use rusqlite::types::Value as SqlValue;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

const TABLES: [&str; 5] = ["notes", "events", "feeds", "topics", "youtube_channels"];
/// Settings that belong to this screen, not to you.
const SKIP: [&str; 7] = ["pin_x", "pin_y", "pin_w", "pin_h", "pin_layer", "pin_source", "steam_key"];
const MOMO_FILES: [&str; 3] = ["notes.json", "chat.json", "soul.json"];

fn momo_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("MomoPet"))
}

fn to_json(v: SqlValue) -> Value {
    match v {
        SqlValue::Null => Value::Null,
        SqlValue::Integer(i) => json!(i),
        SqlValue::Real(f) => json!(f),
        SqlValue::Text(t) => json!(t),
        SqlValue::Blob(_) => Value::Null,
    }
}

fn to_sql(v: &Value) -> SqlValue {
    match v {
        Value::Null => SqlValue::Null,
        Value::Bool(b) => SqlValue::Integer(*b as i64),
        Value::Number(n) => n.as_i64().map(SqlValue::Integer).unwrap_or_else(|| SqlValue::Real(n.as_f64().unwrap_or(0.0))),
        Value::String(s) => SqlValue::Text(s.clone()),
        other => SqlValue::Text(other.to_string()),
    }
}

/// Saves the setup to `Documents\Desktop Hub backup <date>.dhub`; returns the file.
pub fn export(app: &AppHandle) -> Result<PathBuf, String> {
    let db = app.try_state::<crate::db::DbState>().ok_or("no database")?;
    let conn = db.lock();
    let mut settings = Map::new();
    {
        let mut st = conn.prepare("SELECT key, value FROM settings").map_err(|e| e.to_string())?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).map_err(|e| e.to_string())?;
        for (k, v) in rows.flatten() {
            if !SKIP.contains(&k.as_str()) {
                settings.insert(k, json!(v));
            }
        }
    }
    let mut tables = Map::new();
    for t in TABLES {
        let Ok(mut st) = conn.prepare(&format!("SELECT * FROM {t}")) else { continue };
        let cols: Vec<String> = st.column_names().iter().map(|c| c.to_string()).collect();
        let rows: Vec<Value> = st
            .query_map([], |r| {
                let mut m = Map::new();
                for (i, c) in cols.iter().enumerate() {
                    m.insert(c.clone(), to_json(r.get::<_, SqlValue>(i)?));
                }
                Ok(Value::Object(m))
            })
            .map(|it| it.flatten().collect())
            .unwrap_or_default();
        tables.insert(t.into(), Value::Array(rows));
    }
    drop(conn);
    let mut momo = Map::new();
    if let Some(dir) = momo_dir() {
        for f in MOMO_FILES {
            if let Ok(text) = std::fs::read_to_string(dir.join(f)) {
                if let Ok(v) = serde_json::from_str::<Value>(&text) {
                    momo.insert(f.into(), v);
                }
            }
        }
    }
    let doc = json!({
        "app": "Desktop Hub",
        "kind": "setup-backup",
        "version": crate::updater::current(),
        "created": chrono::Local::now().to_rfc3339(),
        "startWithWindows": crate::autostart::is_on(),
        "settings": settings,
        "tables": tables,
        "momo": momo,
    });
    let docs = std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("Documents")).ok_or("no Documents folder")?;
    let path = docs.join(format!("Desktop Hub backup {}.dhub", chrono::Local::now().format("%Y-%m-%d %H%M")));
    std::fs::write(&path, serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    Ok(path)
}

/// Puts a backup back: settings and widgets replace the current ones, notes and events are
/// added (not duplicated), Momo's files are restored. Desktop Hub restarts afterwards.
pub fn import(app: &AppHandle, path: &Path) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let doc: Value = serde_json::from_str(&text).map_err(|_| "this isn't a Desktop Hub backup".to_string())?;
    if doc["kind"] != "setup-backup" {
        return Err("this isn't a Desktop Hub backup".into());
    }
    let db = app.try_state::<crate::db::DbState>().ok_or("no database")?;
    {
        let conn = db.lock();
        if let Some(s) = doc["settings"].as_object() {
            for (k, v) in s {
                if SKIP.contains(&k.as_str()) {
                    continue;
                }
                let v = v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string());
                let _ = conn.execute("INSERT OR REPLACE INTO settings(key, value) VALUES (?1, ?2)", rusqlite::params![k, v]);
            }
        }
        for t in TABLES {
            let Some(rows) = doc["tables"][t].as_array() else { continue };
            for row in rows {
                let Some(m) = row.as_object() else { continue };
                // the id is left to this database (so nothing here is overwritten); the rest goes in
                let cols: Vec<&String> = m.keys().filter(|k| k.as_str() != "id").collect();
                if cols.is_empty() {
                    continue;
                }
                let sql = format!(
                    "INSERT OR IGNORE INTO {t} ({}) VALUES ({})",
                    cols.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(","),
                    vec!["?"; cols.len()].join(",")
                );
                let vals: Vec<SqlValue> = cols.iter().map(|c| to_sql(&m[*c])).collect();
                let _ = conn.execute(&sql, rusqlite::params_from_iter(vals));
            }
        }
    }
    if let (Some(dir), Some(m)) = (momo_dir(), doc["momo"].as_object()) {
        let _ = std::fs::create_dir_all(&dir);
        for f in MOMO_FILES {
            if let Some(v) = m.get(f) {
                let _ = std::fs::write(dir.join(f), serde_json::to_string_pretty(v).unwrap_or_default());
            }
        }
    }
    if let Some(on) = doc["startWithWindows"].as_bool() {
        crate::autostart::set(on);
    }
    Ok(())
}

/// Windows' own "Open" box for `.dhub` files.
#[cfg(windows)]
pub fn pick_file() -> Option<PathBuf> {
    pick_file_of("Desktop Hub backup", "*.dhub", "Restore a Desktop Hub backup")
}

/// Windows' own "Open" box for one kind of file.
#[cfg(windows)]
pub fn pick_file_of(kind: &str, pattern: &str, title: &str) -> Option<PathBuf> {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dlg: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let (k, p) = (HSTRING::from(kind), HSTRING::from(pattern));
        let types = [COMDLG_FILTERSPEC { pszName: PCWSTR(k.as_ptr()), pszSpec: PCWSTR(p.as_ptr()) }];
        let _ = dlg.SetFileTypes(&types);
        let _ = dlg.SetTitle(&HSTRING::from(title));
        dlg.Show(None).ok()?;
        let item = dlg.GetResult().ok()?;
        let p = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s.map(PathBuf::from)
    }
}

#[cfg(not(windows))]
pub fn pick_file_of(_: &str, _: &str, _: &str) -> Option<PathBuf> {
    None
}
