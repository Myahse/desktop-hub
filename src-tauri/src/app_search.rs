//! App search for the taskbar's search field: Start Menu and Desktop shortcuts,
//! matched by name the way the Start menu does (word starts first).

use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppHit {
    pub name: String,
    /// Shortcut or program to open with `open_desktop_item`.
    pub path: String,
    pub icon: Option<String>,
}

#[derive(Clone)]
struct Entry {
    name: String,
    lower: String,
    path: PathBuf,
}

/// The shortcut index is rebuilt at most this often.
const INDEX_TTL: Duration = Duration::from_secs(120);
const MAX_HITS: usize = 8;
const MAX_DEPTH: usize = 6;

static INDEX: Mutex<Option<(Instant, Vec<Entry>)>> = Mutex::new(None);
static ICONS: Mutex<Option<HashMap<PathBuf, Option<String>>>> = Mutex::new(None);

/// For the native taskbar's search (called from a worker thread).
pub fn search_now(query: &str) -> Vec<AppHit> {
    search(query)
}

#[tauri::command]
pub async fn search_apps(query: String) -> Result<Vec<AppHit>, String> {
    tauri::async_runtime::spawn_blocking(move || search(&query))
        .await
        .map_err(|e| e.to_string())
}

fn roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for (var, tail) in [
        ("ProgramData", "Microsoft\\Windows\\Start Menu\\Programs"),
        ("APPDATA", "Microsoft\\Windows\\Start Menu\\Programs"),
        ("USERPROFILE", "Desktop"),
        ("PUBLIC", "Desktop"),
    ] {
        if let Ok(base) = std::env::var(var) {
            roots.push(Path::new(&base).join(tail));
        }
    }
    roots
}

/// Shortcuts that are not apps a person means to open.
fn is_noise(lower: &str) -> bool {
    ["uninstall", "désinstaller", "readme", "release notes", "documentation", "help"]
        .iter()
        .any(|word| lower.contains(word))
}

fn walk(dir: &Path, depth: usize, out: &mut Vec<Entry>) {
    let Ok(read) = std::fs::read_dir(dir) else { return };
    for item in read.flatten() {
        let path = item.path();
        let Ok(kind) = item.file_type() else { continue };
        if kind.is_dir() {
            if depth < MAX_DEPTH {
                walk(&path, depth + 1, out);
            }
            continue;
        }
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        if !matches!(ext.as_str(), "lnk" | "url" | "appref-ms" | "exe") {
            continue;
        }
        let Some(stem) = path.file_stem().map(|s| s.to_string_lossy().to_string()) else {
            continue;
        };
        let lower = stem.to_lowercase();
        if is_noise(&lower) {
            continue;
        }
        out.push(Entry { name: stem, lower, path });
    }
}

fn index() -> Vec<Entry> {
    if let Ok(guard) = INDEX.lock() {
        if let Some((at, entries)) = guard.as_ref() {
            if at.elapsed() < INDEX_TTL {
                return entries.clone();
            }
        }
    }
    let mut entries = Vec::new();
    for root in roots() {
        walk(&root, 0, &mut entries);
    }
    // Store apps (ChatGPT, WhatsApp…) have no shortcut file: Windows' own app list has them.
    for (name, id) in crate::desktop_icons::apps_folder() {
        let lower = name.to_lowercase();
        if !is_noise(&lower) {
            entries.push(Entry { name, lower, path: PathBuf::from(format!("shell:AppsFolder\\{id}")) });
        }
    }
    // Neither a shortcut nor in that list (LocalSend…): the programs Windows knows as installed.
    for (name, exe) in crate::desktop_icons::unlisted_apps(&entries.iter().map(|e| e.name.clone()).collect::<Vec<_>>()) {
        let lower = name.to_lowercase();
        if !is_noise(&lower) {
            entries.push(Entry { name, lower, path: PathBuf::from(exe) });
        }
    }
    // One entry per name: the Start Menu copy wins over a Desktop duplicate.
    let mut seen = std::collections::HashSet::new();
    entries.retain(|e| seen.insert(e.lower.clone()));
    if let Ok(mut guard) = INDEX.lock() {
        *guard = Some((Instant::now(), entries.clone()));
    }
    entries
}

/// Lower is better; None means no match.
fn score(name: &str, query: &str) -> Option<u32> {
    if name == query {
        return Some(0);
    }
    if name.starts_with(query) {
        return Some(1);
    }
    let word_start = name
        .split(|c: char| c.is_whitespace() || c == '-' || c == '_' || c == '.')
        .any(|word| word.starts_with(query));
    if word_start {
        return Some(2);
    }
    if name.contains(query) {
        return Some(3);
    }
    // Initials: "vsc" finds "Visual Studio Code".
    let initials: String = name
        .split_whitespace()
        .filter_map(|word| word.chars().next())
        .collect();
    if query.len() >= 2 && initials.starts_with(query) {
        return Some(4);
    }
    None
}

fn icon(path: &Path) -> Option<String> {
    if let Ok(mut guard) = ICONS.lock() {
        let cache = guard.get_or_insert_with(HashMap::new);
        if let Some(hit) = cache.get(path) {
            return hit.clone();
        }
        let p = path.to_string_lossy();
        let found = if p.starts_with("shell:") {
            crate::desktop_icons::store_app_icon(&p, 48)
        } else {
            crate::taskbar_apps::file_icon_data_uri_sized(&p, 32)
        };
        cache.insert(path.to_path_buf(), found.clone());
        return found;
    }
    None
}

fn search(query: &str) -> Vec<AppHit> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    let mut hits: Vec<(u32, Entry)> = index()
        .into_iter()
        .filter_map(|entry| score(&entry.lower, &query).map(|s| (s, entry)))
        .collect();
    hits.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.name.len().cmp(&b.1.name.len())));
    hits.into_iter()
        .take(MAX_HITS)
        .map(|(_, entry)| AppHit {
            icon: icon(&entry.path),
            name: entry.name,
            path: entry.path.to_string_lossy().to_string(),
        })
        .collect()
}

