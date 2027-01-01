//! Which game is being played, for the island.
//!
//! - A Steam game: Steam writes the running game's id to `HKCU\Software\Valve\Steam`
//!   (`RunningAppID`). Its name comes from the library's `appmanifest_<id>.acf`, its
//!   art from Steam's own library cache.
//! - Any other game: a window that fills the screen in front, from a program that is
//!   not a browser, a video player or part of Windows.
//!
//! Reading this is cheap (a registry value and the window in front); the name and the
//! art are looked up once per game and kept.

use base64::{engine::general_purpose::STANDARD, Engine as _};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Debug, Clone, PartialEq)]
pub struct GameInfo {
    /// Stays the same for one game: "steam:<id>" or the program's path.
    pub key: String,
    pub name: String,
    /// "Steam", or the program's file name.
    pub source: String,
    /// Wide art (data URI): Steam's header, or the program's icon.
    pub art: Option<String>,
    /// Whether the art is a small icon (drawn whole) rather than a wide banner.
    pub art_is_icon: bool,
}

/// The last game looked up, so its name and art are read once.
static KNOWN: Mutex<Option<GameInfo>> = Mutex::new(None);
/// The process of the last non-Steam game seen full screen: the session goes on while
/// it runs, even after switching to another window.
static LAST_PID: Mutex<Option<(u32, String)>> = Mutex::new(None);

/// Programs that fill the screen but are not games.
const NOT_GAMES: &[&str] = &[
    "brave", "chrome", "msedge", "firefox", "opera", "vivaldi", "arc", "explorer", "vlc", "mpc-hc", "mpc-hc64",
    "potplayer", "potplayermini64", "wmplayer", "video.ui", "microsoft.media.player", "spotify", "netflix",
    "applicationframehost", "powerpnt", "winword", "excel", "code", "cursor", "devenv", "desktop-hub", "momo-pet",
    "searchhost", "startmenuexperiencehost", "shellexperiencehost", "lockapp", "textinputhost", "obs64",
    "discord", "telegram", "whatsapp", "zoom", "teams", "ms-teams", "photos", "steamwebhelper", "steam",
    "epicgameslauncher", "playnite.desktopapp", "playnite.fullscreenapp", "studio64", "figma", "photoshop",
    "capcut", "clipchamp", "snippingtool", "screenclippinghost", "claude", "chatgpt", "notion", "slack",
];

pub fn detect() -> Option<GameInfo> {
    #[cfg(windows)]
    {
        if let Some(id) = steam_running_app().filter(|id| !momos_own(*id)) {
            return Some(cached(&format!("steam:{id}"), || steam_game(id)));
        }
        if let Some((pid, exe, title)) = fullscreen_program() {
            if let Ok(mut last) = LAST_PID.lock() {
                *last = Some((pid, exe.to_lowercase()));
            }
            return Some(cached(&exe.to_lowercase(), || program_game(&exe, &title)));
        }
        let last = LAST_PID.lock().ok().and_then(|l| l.clone());
        if let Some((pid, key)) = last {
            if process_alive(pid) {
                if let Some(g) = KNOWN.lock().ok().and_then(|k| k.clone()).filter(|g| g.key == key) {
                    return Some(g);
                }
            } else if let Ok(mut l) = LAST_PID.lock() {
                *l = None;
            }
        }
    }
    None
}

/// Momo's own hidden Mini Ninjas is no game of yours: his helper says so in the memory it shares.
#[cfg(windows)]
fn momos_own(id: u32) -> bool {
    use windows::core::w;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Memory::{MapViewOfFile, OpenFileMappingW, UnmapViewOfFile, FILE_MAP_READ};
    if id != 35000 {
        return false;
    }
    unsafe {
        let Ok(map) = OpenFileMappingW(FILE_MAP_READ.0, false, w!("Local\\MomoNinja")) else { return false };
        let view = MapViewOfFile(map, FILE_MAP_READ, 0, 0, 20);
        let his = !view.Value.is_null() && (view.Value as *const u32).add(4).read_volatile() == 1;
        if !view.Value.is_null() {
            let _ = UnmapViewOfFile(view);
        }
        let _ = CloseHandle(map);
        his
    }
}

fn cached(key: &str, make: impl FnOnce() -> GameInfo) -> GameInfo {
    if let Ok(known) = KNOWN.lock() {
        if let Some(g) = known.as_ref().filter(|g| g.key == key) {
            return g.clone();
        }
    }
    let mut g = make();
    g.key = key.to_string();
    if let Ok(mut known) = KNOWN.lock() {
        *known = Some(g.clone());
    }
    g
}

#[cfg(windows)]
fn reg_string(name: &str) -> Option<String> {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
    let mut buf = [0u16; 512];
    let mut len = (buf.len() * 2) as u32;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(r"Software\Valve\Steam"),
            &HSTRING::from(name),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut _),
            Some(&mut len),
        )
        .ok()
        .ok()?;
    }
    let n = (len as usize / 2).saturating_sub(1);
    Some(String::from_utf16_lossy(&buf[..n]))
}

#[cfg(windows)]
fn steam_running_app() -> Option<u32> {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
    let mut value = 0u32;
    let mut len = 4u32;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(r"Software\Valve\Steam"),
            &HSTRING::from("RunningAppID"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut _),
            Some(&mut len),
        )
        .ok()
        .ok()?;
    }
    (value != 0).then_some(value)
}

#[cfg(windows)]
fn steam_root() -> Option<PathBuf> {
    reg_string("SteamPath").map(PathBuf::from).filter(|p| p.is_dir())
}

/// The value after `"key"` on a line of a Valve key-value file.
fn vdf_value<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let rest = line.trim().strip_prefix(&format!("\"{key}\""))?;
    let rest = rest.trim();
    let rest = rest.strip_prefix('"')?;
    rest.strip_suffix('"')
}

#[cfg(windows)]
fn steam_game(id: u32) -> GameInfo {
    let root = steam_root();
    let mut name = None;
    if let Some(root) = &root {
        let mut libraries = vec![root.clone()];
        if let Ok(text) = std::fs::read_to_string(root.join("steamapps").join("libraryfolders.vdf")) {
            for line in text.lines() {
                if let Some(p) = vdf_value(line, "path") {
                    libraries.push(PathBuf::from(p.replace("\\\\", "\\")));
                }
            }
        }
        for lib in libraries {
            let manifest = lib.join("steamapps").join(format!("appmanifest_{id}.acf"));
            if let Ok(text) = std::fs::read_to_string(&manifest) {
                name = text.lines().find_map(|l| vdf_value(l, "name")).map(str::to_string);
                if name.is_some() {
                    break;
                }
            }
        }
    }
    let art = root.as_deref().and_then(|r| steam_art(r, id));
    GameInfo {
        key: String::new(),
        name: name.unwrap_or_else(|| "Steam game".into()),
        source: "Steam".into(),
        art,
        art_is_icon: false,
    }
}

/// Steam's wide header for a game, from its library cache (old flat files or the
/// newer per-game folder).
fn steam_art(root: &Path, id: u32) -> Option<String> {
    let cache = root.join("appcache").join("librarycache");
    let mut candidates = vec![
        cache.join(id.to_string()).join("header.jpg"),
        cache.join(format!("{id}_header.jpg")),
        cache.join(id.to_string()).join("library_hero.jpg"),
        cache.join(format!("{id}_library_hero.jpg")),
    ];
    // The newer cache names files by hash: take the largest picture in the folder.
    if let Ok(entries) = std::fs::read_dir(cache.join(id.to_string())) {
        let mut files: Vec<(u64, PathBuf)> = entries
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("jpg") || x.eq_ignore_ascii_case("png")))
            .filter_map(|e| Some((e.metadata().ok()?.len(), e.path())))
            .filter(|(len, _)| *len < 1_500_000)
            .collect();
        files.sort_by(|a, b| b.0.cmp(&a.0));
        candidates.extend(files.into_iter().map(|(_, p)| p));
    }
    for path in candidates {
        let Ok(bytes) = std::fs::read(&path) else { continue };
        if bytes.len() < 4_000 {
            continue;
        }
        let mime = if path.extension().is_some_and(|x| x.eq_ignore_ascii_case("png")) { "png" } else { "jpeg" };
        return Some(format!("data:image/{mime};base64,{}", STANDARD.encode(bytes)));
    }
    None
}

#[cfg(windows)]
fn program_game(exe: &str, title: &str) -> GameInfo {
    let file = Path::new(exe).file_stem().and_then(|s| s.to_str()).unwrap_or("Game").to_string();
    let name = if title.trim().is_empty() || title.len() > 60 { file.clone() } else { title.trim().to_string() };
    GameInfo {
        key: String::new(),
        name,
        source: file,
        art: crate::taskbar_apps::file_icon_data_uri_sized(exe, 64),
        art_is_icon: true,
    }
}

#[cfg(windows)]
pub(crate) fn process_alive(pid: u32) -> bool {
    use windows::Win32::Foundation::{CloseHandle, STILL_ACTIVE};
    use windows::Win32::System::Threading::{GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
        let mut code = 0u32;
        let alive = GetExitCodeProcess(h, &mut code).is_ok() && code == STILL_ACTIVE.0 as u32;
        let _ = CloseHandle(h);
        alive
    }
}

/// The program whose window fills the screen in front, if it looks like a game:
/// (its process id, its path, its window title).
#[cfg(windows)]
fn fullscreen_program() -> Option<(u32, String, String)> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTOPRIMARY};
    use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowLongW, GetWindowTextW, IsZoomed, GWL_STYLE, WS_CAPTION,
    };
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() || !IsWindowVisible(fg).as_bool() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        if pid == 0 || pid == std::process::id() {
            return None;
        }
        // A maximised app window also covers the screen in desktop mode (the Windows
        // taskbar is hidden); games are borderless, without a title bar.
        if IsZoomed(fg).as_bool() || (GetWindowLongW(fg, GWL_STYLE) as u32 & WS_CAPTION.0) == WS_CAPTION.0 {
            return None;
        }
        let mut wr = RECT::default();
        GetWindowRect(fg, &mut wr).ok()?;
        let mon = MonitorFromWindow(fg, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(mon, &mut info).as_bool() {
            return None;
        }
        let m = info.rcMonitor;
        let fills = wr.left <= m.left && wr.top <= m.top && wr.right >= m.right && wr.bottom >= m.bottom;
        if !fills && !(between_bars(&wr, &m) && has_bars(fg, &m)) {
            return None;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(process);
        if !ok {
            return None;
        }
        let exe = String::from_utf16_lossy(&buf[..len as usize]);
        let stem = Path::new(&exe).file_stem().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
        let lower = exe.to_lowercase();
        if NOT_GAMES.contains(&stem.as_str()) || lower.contains(r"\windows\") || lower.contains("windowsapps\\microsoft.") {
            return None;
        }
        let mut title = [0u16; 256];
        let n = GetWindowTextW(fg, &mut title) as usize;
        Some((pid, exe, String::from_utf16_lossy(&title[..n])))
    }
}

#[cfg(windows)]
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowRect, GetWindowThreadProcessId, IsWindowVisible};

/// A picture between two black bars: in the middle, as wide or as high as the screen, and most of it.
#[cfg(windows)]
fn between_bars(w: &RECT, m: &RECT) -> bool {
    let (ww, wh, mw, mh) = (w.right - w.left, w.bottom - w.top, m.right - m.left, m.bottom - m.top);
    // (a game may be a pixel wider than the screen: GTA VI is 2561 on 2560)
    let inside = w.left >= m.left - 4 && w.top >= m.top - 4 && w.right <= m.right + 4 && w.bottom <= m.bottom + 4;
    let middle = ((w.left - m.left) - (m.right - w.right)).abs() <= 4 && ((w.top - m.top) - (m.bottom - w.bottom)).abs() <= 4;
    inside && middle && ((ww - mw).abs() <= 4 && wh * 10 >= mh * 6 || (wh - mh).abs() <= 4 && ww * 10 >= mw * 6)
}

/// Another window of the same program fills the screen behind it: the black bars around a game whose
/// picture has another shape than the screen (GTA VI does it like that).
#[cfg(windows)]
unsafe fn has_bars(front: HWND, m: &RECT) -> bool {
    struct Find {
        front: HWND,
        pid: u32,
        m: RECT,
        found: bool,
    }
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> windows::core::BOOL {
        let f = &mut *(l.0 as *mut Find);
        let (mut pid, mut r) = (0u32, RECT::default());
        GetWindowThreadProcessId(h, Some(&mut pid));
        if pid == f.pid && h != f.front && IsWindowVisible(h).as_bool() && GetWindowRect(h, &mut r).is_ok() {
            f.found = r.left <= f.m.left && r.top <= f.m.top && r.right >= f.m.right && r.bottom >= f.m.bottom;
        }
        windows::core::BOOL(!f.found as i32)
    }
    let mut f = Find { front, pid: 0, m: *m, found: false };
    GetWindowThreadProcessId(front, Some(&mut f.pid));
    let _ = EnumWindows(Some(each), LPARAM(&mut f as *mut _ as isize));
    f.found
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    /// GTA VI on a 16:10 screen: 2560 x 1440 in the middle of 2560 x 1600.
    #[test]
    fn a_game_between_black_bars() {
        let r = |left, top, right, bottom| RECT { left, top, right, bottom };
        let m = r(0, 0, 2560, 1600);
        assert!(between_bars(&r(0, 80, 2560, 1520), &m));
        assert!(between_bars(&r(0, 80, 2561, 1520), &m));
        assert!(between_bars(&r(320, 0, 2240, 1600), &m));
        assert!(between_bars(&r(2560, 80, 5120, 1520), &r(2560, 0, 5120, 1600)));
        for w in [r(0, 0, 2560, 1440), r(400, 200, 2160, 1400), r(0, 700, 2560, 900), r(-11, -11, 2571, 1611)] {
            assert!(!between_bars(&w, &m), "{w:?}");
        }
    }
}
