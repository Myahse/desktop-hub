use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

const DESKTOP_ICON_PX: i32 = 48;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopIconItem {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub kind: String,
}

#[tauri::command]
pub fn list_desktop_icons() -> Result<Vec<DesktopIconItem>, String> {
    let mut items = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for dir in desktop_dirs() {
        if !dir.is_dir() {
            continue;
        }
        let Ok(read) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in read.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if name.is_empty() || name.starts_with('.') || name.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            let key = path.to_string_lossy().to_lowercase();
            if !seen.insert(key) {
                continue;
            }
            let meta = entry.metadata().ok();
            let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
            let kind = icon_kind(&path, is_dir);
            items.push(DesktopIconItem {
                name: display_name(&name),
                path: path.to_string_lossy().to_string(),
                is_dir,
                kind,
            });
        }
    }

    items.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    items.truncate(48);
    Ok(items)
}

/// An app's sharp icon (or a game's Steam cover) as a data URI, for the Start menu.
pub fn app_icon_uri(path: &str) -> Option<String> {
    extract_desktop_icon(path, Some("app"))
}

#[tauri::command]
pub fn get_desktop_icon(path: String, kind: Option<String>) -> Result<Option<String>, String> {
    Ok(extract_desktop_icon(&path, kind.as_deref()))
}

#[tauri::command]
pub fn open_desktop_item(app: AppHandle, path: String) -> Result<(), String> {
    let target = PathBuf::from(&path);
    if !target.exists() {
        return Err(format!("Not found: {path}"));
    }
    app.opener()
        .open_path(&path, None::<&str>)
        .map_err(|e| format!("Could not open {path}: {e}"))
}

#[tauri::command]
pub fn open_desktop_folder(app: AppHandle) -> Result<(), String> {
    let dir = desktop_dirs()
        .into_iter()
        .find(|p| p.is_dir())
        .ok_or_else(|| "Desktop folder not found".to_string())?;
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|e| e.to_string())
}

fn extract_desktop_icon(path: &str, kind: Option<&str>) -> Option<String> {
    #[cfg(windows)]
    if let Some(icon) = crate::helper::ask(&format!("desktop:{}", kind.unwrap_or("")), path, 0) {
        return icon;
    }
    read_icon(path, kind)
}

/// Reads it in this process (see `helper`).
pub(crate) fn read_icon(path: &str, kind: Option<&str>) -> Option<String> {
    let p = Path::new(path);
    let ext = p
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    if let Some(kind) = kind {
        if matches!(kind, "image" | "video" | "audio" | "pdf" | "doc" | "archive") {
            let type_ext = match kind {
                "image" => "jpg",
                "video" => "mp4",
                "audio" => "mp3",
                "pdf" => "pdf",
                "doc" => "docx",
                "archive" => "zip",
                _ => "txt",
            };
            if let Some(icon) = crate::taskbar_apps::file_type_icon_data_uri(type_ext, DESKTOP_ICON_PX) {
                return Some(icon);
            }
        }
    }

    // a Store app: Windows draws its own tile image
    if path.starts_with("shell:AppsFolder") {
        return shell_app_image(path, 128);
    }
    // app widgets: the shell's own high-resolution app image (no shortcut arrow)
    if kind == Some("app") {
        // a shortcut's own icon file (a game's .exe, an .ico) gives the real picture; the
        // shortcut itself often only shows a blank page (Steam .url) or a generic window
        let source = if ext == "url" {
            url_icon_file(path)
        } else if ext == "lnk" {
            resolve_lnk_icon_location(path).filter(|(_, i)| *i == 0).map(|(p, _)| p)
        } else {
            None
        };
        if let Some(src) = source.filter(|s| {
            let l = s.to_ascii_lowercase();
            (l.ends_with(".exe") || l.ends_with(".ico")) && Path::new(s).exists()
        }) {
            if let Some(icon) = shell_app_image(&src, 128) {
                return Some(icon);
            }
        }
        // a Steam game whose files aren't reachable (drive unplugged…): Steam's cached cover art
        if ext == "url" {
            if let Some(cover) = steam_cover(path) {
                return Some(cover);
            }
        }
        // a shortcut to something that isn't there (game on an unplugged drive) only gets
        // Windows' blank placeholder: return nothing so the widget draws its own tile
        let missing = |p: &str| {
            let l = p.to_ascii_lowercase();
            !p.is_empty() && (l.contains(":\\") || l.starts_with("\\\\")) && !Path::new(p).exists()
        };
        if ext == "url" && url_icon_file(path).is_some_and(|f| missing(&f)) {
            return None;
        }
        if ext == "lnk" && resolve_lnk_target(path).is_some_and(|t| missing(&t)) {
            return None;
        }
        if let Some(icon) = shell_app_image(path, 128) {
            return Some(icon);
        }
    }

    if ext == "lnk" || ext == "url" {
        if let Some(icon) = shortcut_icon(path, DESKTOP_ICON_PX) {
            return Some(icon);
        }
        if let Some(icon) = crate::taskbar_apps::file_icon_data_uri_sized(path, DESKTOP_ICON_PX) {
            return Some(icon);
        }
        if let Some(target) = resolve_lnk_target(path) {
            if let Some(icon) = crate::taskbar_apps::file_icon_data_uri_sized(&target, DESKTOP_ICON_PX) {
                return Some(icon);
            }
        }
        return None;
    }

    if is_media_ext(&ext) {
        if let Some(icon) = crate::taskbar_apps::file_type_icon_data_uri(&ext, DESKTOP_ICON_PX) {
            return Some(icon);
        }
    }

    crate::taskbar_apps::file_icon_data_uri_sized(path, DESKTOP_ICON_PX)
}

#[cfg(windows)]
fn shortcut_icon(path: &str, size: i32) -> Option<String> {
    if let Some((icon_path, icon_index)) = resolve_lnk_icon_location(path) {
        if let Some(icon) =
            crate::taskbar_apps::icon_from_path_index(&icon_path, icon_index, size)
        {
            return Some(icon);
        }
    }
    crate::taskbar_apps::file_icon_data_uri_sized(path, size)
}

#[cfg(not(windows))]
fn shortcut_icon(path: &str, size: i32) -> Option<String> {
    let _ = (path, size);
    None
}

#[cfg(windows)]
fn resolve_lnk_icon_location(path: &str) -> Option<(String, i32)> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::Interface;
    use windows::core::PCWSTR;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED, STGM_READ,
    };
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink, SLGP_RAWPATH};

    let wide: Vec<u16> = OsStr::new(path).encode_wide().chain([0]).collect();
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let persist: IPersistFile = link.cast().ok()?;
        persist.Load(PCWSTR(wide.as_ptr()), STGM_READ).ok()?;

        let mut icon_path = [0u16; 1024];
        let mut icon_index = 0i32;
        if link.GetIconLocation(&mut icon_path, &mut icon_index).is_ok() {
            let len = icon_path.iter().position(|&c| c == 0).unwrap_or(icon_path.len());
            let icon_path = String::from_utf16_lossy(&icon_path[..len]).trim().to_string();
            if !icon_path.is_empty() {
                return Some((icon_path, icon_index));
            }
        }

        let mut target = [0u16; 1024];
        link.GetPath(&mut target, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)
            .ok()?;
        let len = target.iter().position(|&c| c == 0).unwrap_or(target.len());
        let target = String::from_utf16_lossy(&target[..len]).trim().to_string();
        if target.is_empty() {
            None
        } else {
            Some((target, 0))
        }
    }
}

#[cfg(windows)]
fn resolve_lnk_target(path: &str) -> Option<String> {
    resolve_lnk_icon_location(path).map(|(target, _)| target)
}

#[cfg(not(windows))]
fn resolve_lnk_icon_location(_path: &str) -> Option<(String, i32)> {
    None
}

#[cfg(not(windows))]
fn resolve_lnk_target(_path: &str) -> Option<String> {
    None
}

fn is_media_ext(ext: &str) -> bool {
    matches!(
        ext,
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "mp3" | "wav" | "flac" | "m4a" | "mp4"
            | "mkv" | "avi" | "mov"
    )
}

fn desktop_dirs() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let profile = PathBuf::from(&profile);
        candidates.push(profile.join("OneDrive").join("Desktop"));
        candidates.push(profile.join("Desktop"));
    }
    if let Ok(one_drive) = std::env::var("OneDrive") {
        candidates.push(PathBuf::from(one_drive).join("Desktop"));
    }
    if let Ok(one_drive_commercial) = std::env::var("OneDriveCommercial") {
        candidates.push(PathBuf::from(one_drive_commercial).join("Desktop"));
    }
    if let Ok(public) = std::env::var("PUBLIC") {
        candidates.push(PathBuf::from(public).join("Desktop"));
    }

    let mut dirs = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for path in candidates {
        let canonical = path.canonicalize().unwrap_or(path.clone());
        if !canonical.is_dir() {
            continue;
        }
        let key = canonical.to_string_lossy().to_lowercase();
        if seen.insert(key) {
            dirs.push(canonical);
        }
    }
    dirs.sort_by_key(|dir| {
        std::fs::read_dir(dir)
            .map(|read| read.flatten().count())
            .unwrap_or(0)
    });
    dirs.reverse();
    dirs
}

fn display_name(raw: &str) -> String {
    raw.trim_end_matches(".lnk")
        .trim_end_matches(".url")
        .to_string()
}

fn icon_kind(path: &Path, is_dir: bool) -> String {
    if is_dir {
        return "folder".into();
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "lnk" | "url" => "shortcut".into(),
        "exe" | "bat" | "cmd" | "msi" => "app".into(),
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" => "image".into(),
        "mp3" | "wav" | "flac" | "m4a" => "audio".into(),
        "mp4" | "mkv" | "avi" | "mov" => "video".into(),
        "pdf" => "pdf".into(),
        "doc" | "docx" | "txt" | "md" => "doc".into(),
        "zip" | "rar" | "7z" => "archive".into(),
        _ => "file".into(),
    }
}

// —— Installed apps, sorted by type (for the app widgets) ——

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledApp {
    pub name: String,
    pub path: String,
    /// games, browsers, dev, social, media, creative, office, utilities, other
    pub category: String,
}

/// Apps from the Start menu (yours and everyone's) and the desktop, each sorted into a
/// type. Steam and other launchers' game shortcuts count as games.
#[tauri::command]
pub fn list_installed_apps() -> Vec<InstalledApp> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Ok(pd) = std::env::var("ProgramData") {
        roots.push(PathBuf::from(pd).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    if let Ok(ad) = std::env::var("APPDATA") {
        roots.push(PathBuf::from(ad).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    roots.extend(desktop_dirs());
    let mut out: Vec<InstalledApp> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for root in roots {
        walk_apps(&root, 0, &mut out, &mut seen);
    }
    // Store apps (ChatGPT, WhatsApp…) have no shortcut file: Windows' own app list has them.
    for (name, id) in apps_folder() {
        let lower = name.to_lowercase();
        if is_not_an_app(&lower) || !seen.insert(lower.clone()) {
            continue;
        }
        let full = format!("shell:AppsFolder\\{id}");
        let category = app_category(&lower, &full.to_lowercase(), Path::new(""));
        out.push(InstalledApp { name, path: full, category: category.to_string() });
    }
    // and those with neither (LocalSend…): the programs Windows knows as installed
    for (name, exe) in unlisted_apps(&out.iter().map(|a| a.name.clone()).collect::<Vec<_>>()) {
        let lower = name.to_lowercase();
        if is_not_an_app(&lower) || !seen.insert(lower.clone()) {
            continue;
        }
        let category = app_category(&lower, &exe.to_lowercase(), Path::new(""));
        out.push(InstalledApp { name, path: exe, category: category.to_string() });
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

/// Installed programs that are in none of the app lists: (name, program). `listed` are the
/// names already there.
pub fn unlisted_apps(listed: &[String]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for (name, icon) in registered_programs() {
        let Some(exe) = own_program(&icon) else { continue };
        let name = without_version(&name);
        if !already_listed(listed, &name) && !out.iter().any(|(n, e)| n.eq_ignore_ascii_case(&name) || e.eq_ignore_ascii_case(&exe)) && Path::new(&exe).is_file() {
            out.push((name, exe));
        }
    }
    out
}

/// What is in Windows' list of installed programs: (name, icon).
#[cfg(windows)]
fn registered_programs() -> Vec<(String, String)> {
    use crate::gamer::{reg_str, reg_subkeys};
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    let mut out = Vec::new();
    for (root, base) in [
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
        (HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
    ] {
        for k in reg_subkeys(root, base) {
            let at = format!("{base}\\{k}");
            if let (Some(name), Some(icon)) = (reg_str(root, &at, "DisplayName"), reg_str(root, &at, "DisplayIcon")) {
                out.push((name, icon));
            }
        }
    }
    out
}

#[cfg(not(windows))]
fn registered_programs() -> Vec<(String, String)> {
    Vec::new()
}

/// The program an installed app's icon comes from, if it is the app itself: not its
/// installer, its uninstaller or a part of Windows.
fn own_program(icon: &str) -> Option<String> {
    let lower = icon.to_lowercase();
    let end = lower.find(".exe")? + 4;
    let exe = icon.get(..end)?.trim().trim_start_matches('"').to_string();
    let lower = exe.to_lowercase();
    let file = lower.rsplit('\\').next()?;
    let tool = ["unins", "setup", "install", "redist", "update", "oalinst", "clicktorun", "webview"].iter().any(|w| file.contains(w));
    let place = ["\\package cache\\", "\\windows\\", "\\temp\\", "\\common files\\", "\\steamapps\\"].iter().any(|w| lower.contains(w));
    if tool || place {
        return None;
    }
    // "…\Application\159.0.4402.78\msedge.exe": the one beside that folder stays after an update
    let path = Path::new(&exe);
    let steady = path.parent().filter(|d| d.file_name().is_some_and(|n| n.to_string_lossy().chars().all(|c| c.is_ascii_digit() || c == '.')));
    let steady = steady.and_then(|d| Some(d.parent()?.join(path.file_name()?))).filter(|f| f.is_file());
    Some(steady.map_or(exe.clone(), |f| f.to_string_lossy().into_owned()))
}

/// "LocalSend version 1.18.2" → "LocalSend"; "WinRAR 7.23 (64-bit)" → "WinRAR".
fn without_version(name: &str) -> String {
    let mut words: Vec<&str> = name.split('(').next().unwrap_or(name).split_whitespace().collect();
    while words.len() > 1 {
        let last = words[words.len() - 1].to_lowercase();
        let number = last.trim_start_matches('v');
        if last == "version" || last == "-" || (number.contains('.') && number.chars().all(|c| c.is_ascii_digit() || c == '.' || c == '-')) {
            words.pop();
        } else {
            break;
        }
    }
    words.join(" ")
}

/// The same app under a slightly other name ("Microsoft Visual Studio Code", "Visual Studio Code").
fn already_listed(listed: &[String], name: &str) -> bool {
    let plain = |s: &str| format!(" {} ", s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" "));
    let n = plain(name);
    listed.iter().any(|l| {
        let l = plain(l);
        l.len() > 5 && n.len() > 5 && (l.contains(&n) || n.contains(&l)) || l == n
    })
}

/// Not apps: uninstallers, help, readmes, websites.
fn is_not_an_app(lower: &str) -> bool {
    lower == "run"
        || [
            "uninstall", "unistall", "désinstaller", "help", "aide de", "readme", "manual", "manuel", "documentation", "release notes",
            "website", "license", "support", "telemetry", "language preferences", "spreadsheet compare", "administrative tools",
            "safe mode", "quelles sont", "module docs", "recording manager", "what's new",
        ]
        .iter()
        .any(|w| lower.contains(w))
}

/// Every app in Windows' own app list (the Start menu's "All apps"): (name, app id).
#[cfg(windows)]
pub fn apps_folder() -> Vec<(String, String)> {
    use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::{
        BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, SHGetKnownFolderItem, KF_FLAG_DEFAULT,
        SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
    };
    let mut out = Vec::new();
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let Ok(folder) = SHGetKnownFolderItem::<IShellItem>(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None) else { return out };
        let Ok(items) = folder.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) else { return out };
        loop {
            let mut got = [None];
            let mut n = 0u32;
            if items.Next(&mut got, Some(&mut n)).is_err() || n == 0 {
                break;
            }
            let Some(item) = got[0].take() else { break };
            let read = |kind| -> Option<String> {
                let p = item.GetDisplayName(kind).ok()?;
                let s = p.to_string().ok();
                CoTaskMemFree(Some(p.0 as *const _));
                s
            };
            if let (Some(name), Some(id)) = (read(SIGDN_NORMALDISPLAY), read(SIGDN_PARENTRELATIVEPARSING)) {
                // (a plain web link in the list is not an app)
                if !name.trim().is_empty() && !id.starts_with("http") {
                    out.push((name, id));
                }
            }
        }
    }
    out
}

#[cfg(not(windows))]
pub fn apps_folder() -> Vec<(String, String)> {
    Vec::new()
}

/// A Store app's own tile image ("shell:AppsFolder\\…"), as a data URI.
pub fn store_app_icon(path: &str, size: i32) -> Option<String> {
    #[cfg(windows)]
    if let Some(icon) = crate::helper::ask("store", path, size) {
        return icon;
    }
    shell_app_image(path, size)
}

/// Opens an app from the list: a shortcut or file, or a Store app ("shell:AppsFolder\…").
pub fn open_app(app: &AppHandle, path: &str) {
    if path.starts_with("shell:") {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            let _ = std::process::Command::new("explorer.exe").arg(path).creation_flags(0x0800_0000).spawn();
        }
        return;
    }
    use tauri_plugin_opener::OpenerExt;
    let _ = app.opener().open_path(path, None::<&str>);
}

fn walk_apps(dir: &Path, depth: u32, out: &mut Vec<InstalledApp>, seen: &mut std::collections::HashSet<String>) {
    if depth > 3 {
        return;
    }
    let Ok(read) = std::fs::read_dir(dir) else { return };
    for entry in read.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk_apps(&path, depth + 1, out, seen);
            continue;
        }
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        if ext != "lnk" && ext != "url" {
            continue;
        }
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
        let lower = stem.to_lowercase();
        // not apps: uninstallers, help, readmes, websites
        if stem.is_empty() || is_not_an_app(&lower) {
            continue;
        }
        if !seen.insert(lower.clone()) {
            continue;
        }
        let full = path.to_string_lossy().to_string();
        let category = app_category(&lower, &full.to_lowercase(), &path);
        out.push(InstalledApp { name: stem, path: full, category: category.to_string() });
    }
}

fn app_category(name: &str, path: &str, file: &Path) -> &'static str {
    let has = |words: &[&str]| words.iter().any(|w| name.contains(w));
    // a .url to steam://, epic, etc. is a game
    if file.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("url")) {
        if let Ok(text) = std::fs::read_to_string(file) {
            let t = text.to_lowercase();
            if t.contains("steam://rungameid") || t.contains("com.epicgames.launcher://") || t.contains("uplay://") {
                return "games";
            }
        }
    }
    if path.contains(r"\steam\") || path.contains("epic games") || path.contains(r"\riot") {
        return "games";
    }
    // where a shortcut leads: games live in game folders (Steam libraries, "Games" folders)
    if file.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
        if let Ok(bytes) = std::fs::read(file) {
            let text: String = bytes.iter().filter(|b| **b != 0).map(|b| (*b as char).to_ascii_lowercase()).collect();
            let gamey = ["steamapps", "\\games\\", "\\game\\", "epic games", "gog galaxy", "ubisoft game launcher", "ea games", "xboxgames", "rockstar games"];
            let emulators = ["ppsspp", "rpcs3", "yuzu", "ryujinx", "dolphin", "retroarch", "pcsx2", "cemu", "ds4windows", "astralrinth", "modrinth", "prismlauncher"];
            if gamey.iter().any(|w| text.contains(w)) || emulators.iter().any(|w| text.contains(w) || name.contains(w)) {
                return "games";
            }
        }
    }
    if has(&["chrome", "brave", "edge", "firefox", "opera", "vivaldi", "arc browser"]) {
        return "browsers";
    }
    if has(&["steam", "epic games", "riot", "battle.net", "ubisoft", "ea app", "origin", "playnite", "minecraft", "roblox", "xbox", "hoyoplay", "genshin", "gta", "fifa", "fc 25", "nba", "zuma", "solitaire", "broforce", "rockstar", "game"]) {
        return "games";
    }
    if has(&["visual studio", "vs code", "code", "cursor", "terminal", "powershell", "command prompt", "invite de commandes", "git ", "git bash", "docker", "postman", "insomnia", "android studio", "pycharm", "intellij", "webstorm", "pgadmin", "python", "idle", "node", "ubuntu", "wsl", "opencode", "cline", "ollama", "pinokio", "sublime", "notepad++", "github"]) {
        return "dev";
    }
    if has(&["discord", "whatsapp", "telegram", "teams", "zoom", "skype", "slack", "signal", "messenger", "snapchat", "tiktok", "instagram", "facebook", "phone link"]) {
        return "social";
    }
    if has(&["spotify", "vlc", "netflix", "media player", "music", "itunes", "youtube", "prime video", "disney", "deezer", "obs", "twitch", "podcast"]) {
        return "media";
    }
    if has(&["photoshop", "figma", "blender", "capcut", "clipchamp", "paint", "illustrator", "premiere", "after effects", "davinci", "krita", "gimp", "canva", "lightroom", "inkscape", "xppen", "photos"]) {
        return "creative";
    }
    if has(&["word", "excel", "powerpoint", "onenote", "outlook", "notion", "obsidian", "acrobat", "sticky notes", "to do", "notepad", "access", "publisher", "calendar", "mail"]) {
        return "office";
    }
    if has(&["settings", "calculator", "explorer", "explorateur", "control panel", "panneau", "task manager", "snipping", "winrar", "7-zip", "nvidia", "omen", "hp ", "proton", "onedrive", "backup", "security", "clock", "camera", "weather", "store"]) {
        return "utilities";
    }
    "other"
}

/// An installed app's icon by its app id (Store apps too: "shell:AppsFolder\\<id>"), as a PNG data URI.
pub fn aumid_icon_uri(app_id: &str, size: i32) -> Option<String> {
    #[cfg(windows)]
    {
        return shell_app_image(&format!("shell:AppsFolder\\{app_id}"), size);
    }
    #[cfg(not(windows))]
    {
        let _ = (app_id, size);
        None
    }
}

/// The icon the shell itself shows for a file or shortcut, as large and sharp as it has
/// (IShellItemImageFactory, like Explorer's big icon views), as a PNG data URI.
#[cfg(windows)]
fn shell_app_image(path: &str, size: i32) -> Option<String> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use windows::core::HSTRING;
    use windows::Win32::Foundation::SIZE;
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HGDIOBJ,
    };
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::{
        IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY,
    };

    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let factory: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(path), None).ok()?;
        let hbmp = factory
            .GetImage(SIZE { cx: size, cy: size }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK)
            .ok()?;
        let obj = HGDIOBJ(hbmp.0);
        let mut bm = BITMAP::default();
        GetObjectW(obj, std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut _));
        let (w, h) = (bm.bmWidth, bm.bmHeight.abs());
        if w <= 0 || h <= 0 {
            let _ = DeleteObject(obj);
            return None;
        }
        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0 as u32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut raw = vec![0u8; (w * h * 4) as usize];
        let dc = CreateCompatibleDC(None);
        let lines = GetDIBits(dc, hbmp, 0, h as u32, Some(raw.as_mut_ptr() as *mut _), &mut bmi, DIB_RGB_COLORS);
        let _ = DeleteDC(dc);
        let _ = DeleteObject(obj);
        if lines == 0 {
            return None;
        }
        let has_alpha = raw.chunks_exact(4).any(|p| p[3] != 0);
        let mut rgba = Vec::with_capacity(raw.len());
        for p in raw.chunks_exact(4) {
            let (b, g, r, a) = (p[0] as u32, p[1] as u32, p[2] as u32, if has_alpha { p[3] } else { 255 });
            // the shell hands back premultiplied alpha
            let un = |c: u32| if a == 0 || a == 255 { c as u8 } else { (c * 255 / a as u32).min(255) as u8 };
            rgba.extend_from_slice(&[un(r), un(g), un(b), a]);
        }
        let mut buf = Vec::new();
        let mut enc = png::Encoder::new(&mut buf, w as u32, h as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().ok()?;
        writer.write_image_data(&rgba).ok()?;
        drop(writer);
        Some(format!("data:image/png;base64,{}", STANDARD.encode(buf)))
    }
}

/// Steam's cached portrait cover (library_600x900) for a steam://rungameid/<id> shortcut, as a JPEG data URI.
fn steam_cover(path: &str) -> Option<String> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let text = std::fs::read_to_string(path).ok()?;
    let id: String = text.split("rungameid/").nth(1)?.chars().take_while(|c| c.is_ascii_digit()).collect();
    if id.is_empty() {
        return None;
    }
    let roots = [
        std::env::var("ProgramFiles(x86)").map(|p| format!(r"{p}\Steam")).unwrap_or_default(),
        std::env::var("ProgramFiles").map(|p| format!(r"{p}\Steam")).unwrap_or_default(),
    ];
    for root in roots.iter().filter(|r| !r.is_empty()) {
        let dir = PathBuf::from(root).join(r"appcache\librarycache").join(&id);
        let direct = dir.join("library_600x900.jpg");
        let found = if direct.exists() {
            Some(direct)
        } else {
            std::fs::read_dir(&dir).ok()?.flatten().map(|e| e.path().join("library_600x900.jpg")).find(|p| p.exists())
        };
        if let Some(file) = found {
            let bytes = std::fs::read(file).ok()?;
            return Some(format!("data:image/jpeg;base64,{}", STANDARD.encode(bytes)));
        }
    }
    None
}

/// The IconFile= line of an internet shortcut (Steam and Epic games point it at the game's .exe).
fn url_icon_file(path: &str) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    text.lines()
        .find_map(|l| l.trim().strip_prefix("IconFile="))
        .map(|v| std::env::var("SystemRoot").map_or(v.to_string(), |root| v.replace("%SystemRoot%", &root)).trim().to_string())
}

#[cfg(not(windows))]
fn shell_app_image(_path: &str, _size: i32) -> Option<String> {
    None
}


/// The current Windows wallpaper as a data URI, so widgets can draw frosted glass over it
/// (the widget layer is a see-through window: CSS blur alone can't see what's behind it).
#[tauri::command]
pub fn current_wallpaper() -> Option<String> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let path = wallpaper_path()?;
    let bytes = std::fs::read(&path).ok()?;
    let mime = match Path::new(&path).extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
        Some("png") => "image/png",
        Some("bmp") => "image/bmp",
        Some("webp") => "image/webp",
        _ => "image/jpeg",
    };
    Some(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))
}

#[cfg(windows)]
pub(crate) fn wallpaper_path() -> Option<String> {
    use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETDESKWALLPAPER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS};
    let mut buf = [0u16; 1024];
    unsafe {
        SystemParametersInfoW(SPI_GETDESKWALLPAPER, buf.len() as u32, Some(buf.as_mut_ptr() as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).ok()?;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let path = String::from_utf16_lossy(&buf[..len]);
    (!path.is_empty() && Path::new(&path).exists()).then_some(path)
}

#[cfg(not(windows))]
pub(crate) fn wallpaper_path() -> Option<String> {
    None
}

#[cfg(test)]
mod unlisted_tests {
    use super::*;

    #[test]
    fn finds_the_program_itself() {
        assert_eq!(own_program(r"C:\Program Files\LocalSend\localsend_app.exe").as_deref(), Some(r"C:\Program Files\LocalSend\localsend_app.exe"));
        assert_eq!(own_program(r#""C:\Apps\q\q.exe",0"#).as_deref(), Some(r"C:\Apps\q\q.exe"));
        assert_eq!(own_program(r"C:\Program Files\GOG Galaxy\unins000.exe"), None);
        assert_eq!(own_program(r"C:\ProgramData\Package Cache\{1}\VC_redist.x64.exe,0"), None);
        assert_eq!(own_program(r"C:\x\icon.ico"), None);
    }

    #[test]
    fn names_without_versions_and_doubles() {
        assert_eq!(without_version("LocalSend version 1.18.2"), "LocalSend");
        assert_eq!(without_version("WinRAR 7.23 (64-bit)"), "WinRAR");
        assert_eq!(without_version("TreeSize V9.8.2"), "TreeSize");
        assert_eq!(without_version("It Takes Two"), "It Takes Two");
        let listed = ["Visual Studio Code".to_string(), "Telegram".into(), "R".into()];
        assert!(already_listed(&listed, "Microsoft Visual Studio Code"));
        assert!(already_listed(&listed, "Telegram Desktop"));
        assert!(!already_listed(&listed, "LocalSend"));
    }

    /// What this PC would get besides (nothing is opened).
    #[test]
    #[ignore]
    fn unlisted_here() {
        let mut names: Vec<String> = apps_folder().into_iter().map(|a| a.0).collect();
        names.extend(list_installed_apps().into_iter().filter(|a| !a.path.to_lowercase().ends_with(".exe")).map(|a| a.name));
        println!("{:#?}", unlisted_apps(&names));
    }
}
