//! See-through windows: any app's windows partly transparent (a fade, not a blur: Windows
//! only lets an app put glass behind its own windows). A shortcut cycles the window in
//! front through 90 / 80 / 70 % and back; the choice is kept per app and put back on its
//! windows when they open. Hub → Settings lists them.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

/// Opacity steps (percent); 100 is "off".
const STEPS: [u8; 4] = [90, 80, 70, 100];

/// Windows we made layered ourselves (so going back to 100 % removes it again).
static OURS: Mutex<Option<HashSet<isize>>> = Mutex::new(None);
/// The saved choices, read once and kept here: app (exe name) → percent.
static SAVED: Mutex<Option<HashMap<String, u8>>> = Mutex::new(None);

fn load(app: &AppHandle) -> HashMap<String, u8> {
    if let Ok(g) = SAVED.lock() {
        if let Some(m) = g.as_ref() {
            return m.clone();
        }
    }
    let m: HashMap<String, u8> = app
        .try_state::<crate::db::DbState>()
        .and_then(|db| crate::db::get_setting(&db.lock(), "see_through").ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    if let Ok(mut g) = SAVED.lock() {
        *g = Some(m.clone());
    }
    m
}

fn store(app: &AppHandle, m: HashMap<String, u8>) {
    if let Some(db) = app.try_state::<crate::db::DbState>() {
        let _ = crate::db::set_setting(&db.lock(), "see_through", &serde_json::to_string(&m).unwrap_or_default());
    }
    if let Ok(mut g) = SAVED.lock() {
        *g = Some(m);
    }
}

/// The apps made see-through, with their opacity (percent), by name.
pub fn list(app: &AppHandle) -> Vec<(String, u8)> {
    let mut v: Vec<_> = load(app).into_iter().collect();
    v.sort();
    v
}

/// Back to fully opaque for one app (its open windows too).
pub fn clear(app: &AppHandle, exe: &str) {
    let mut m = load(app);
    m.remove(exe);
    store(app, m);
    #[cfg(windows)]
    imp::each_window(|hwnd, name| {
        if name == exe {
            imp::set(hwnd, 100);
        }
    });
}

/// The shortcut: the window in front one step more see-through (or back to opaque).
pub fn cycle_foreground(app: &AppHandle) {
    #[cfg(windows)]
    {
        let Some((hwnd, exe)) = imp::foreground() else { return };
        let mut m = load(app);
        let now = m.get(&exe).copied().unwrap_or(100);
        let next = STEPS.iter().position(|s| *s == now).map(|i| STEPS[(i + 1) % STEPS.len()]).unwrap_or(STEPS[0]);
        // every open window of that app follows
        imp::each_window(|h, name| {
            if name == exe {
                imp::set(h, next);
            }
        });
        imp::set(hwnd, next);
        if next >= 100 {
            m.remove(&exe);
        } else {
            m.insert(exe.clone(), next);
        }
        store(app, m);
        let label = if next >= 100 { "Back to solid".to_string() } else { format!("{next}% see-through") };
        crate::native_bar::notch_toast(&pretty(&exe), &label, "eye-off");
    }
}

/// Puts the saved opacity on the windows of those apps that opened since (every couple of
/// seconds; nothing to do when no app is see-through).
pub fn keep_applied(app: &AppHandle) {
    let m = load(app);
    if m.is_empty() {
        return;
    }
    #[cfg(windows)]
    imp::each_window(|h, name| {
        if let Some(pct) = m.get(name) {
            if !imp::is_at(h, *pct) {
                imp::set(h, *pct);
            }
        }
    });
}

/// "chrome.exe" → "Chrome".
pub fn pretty(exe: &str) -> String {
    let base = exe.trim_end_matches(".exe");
    let known = match base.to_lowercase().as_str() {
        "msedge" => "Microsoft Edge",
        "msedgewebview2" => "Web apps",
        "chrome" => "Google Chrome",
        "explorer" => "File Explorer",
        "code" => "VS Code",
        "winword" => "Word",
        "powerpnt" => "PowerPoint",
        "windowsterminal" => "Terminal",
        "applicationframehost" => "Windows app",
        "systemsettings" => "Settings",
        "vlc" => "VLC",
        _ => "",
    };
    if !known.is_empty() {
        return known.to_string();
    }
    let mut c = base.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => exe.to_string(),
    }
}

#[cfg(windows)]
mod imp {
    use super::OURS;
    use windows::core::BOOL;
    use windows::Win32::Foundation::{CloseHandle, COLORREF, HWND, LPARAM};
    use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClassNameW, GetForegroundWindow, GetLayeredWindowAttributes, GetWindowLongPtrW, GetWindowThreadProcessId, IsWindowVisible,
        SetLayeredWindowAttributes, SetWindowLongPtrW, GWL_EXSTYLE, GWL_STYLE, LAYERED_WINDOW_ATTRIBUTES_FLAGS, LWA_ALPHA, WS_CAPTION, WS_EX_LAYERED,
        WS_EX_TOOLWINDOW,
    };

    /// Shell and Desktop Hub's own windows are never made see-through.
    const SKIP: [&str; 6] = ["explorer.exe", "desktop-hub.exe", "momo-pet.exe", "searchhost.exe", "startmenuexperiencehost.exe", "shellexperiencehost.exe"];

    pub fn exe_of(hwnd: HWND) -> String {
        unsafe {
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
            let mut buf = [0u16; 512];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
            let _ = CloseHandle(h);
            if !ok {
                return String::new();
            }
            String::from_utf16_lossy(&buf[..len as usize]).rsplit(['\\', '/']).next().unwrap_or("").to_ascii_lowercase()
        }
    }

    /// An ordinary app window (visible, with a title bar, not a tool window).
    fn is_app_window(hwnd: HWND) -> bool {
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() {
                return false;
            }
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
            if style & WS_CAPTION.0 != WS_CAPTION.0 || ex & WS_EX_TOOLWINDOW.0 != 0 {
                return false;
            }
            let mut class = [0u16; 64];
            let n = GetClassNameW(hwnd, &mut class) as usize;
            let class = String::from_utf16_lossy(&class[..n]);
            !matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Windows.UI.Core.CoreWindow")
        }
    }

    pub fn foreground() -> Option<(HWND, String)> {
        unsafe {
            let h = GetForegroundWindow();
            if h.is_invalid() || !is_app_window(h) {
                return None;
            }
            let exe = exe_of(h);
            (!exe.is_empty() && !SKIP.contains(&exe.as_str())).then_some((h, exe))
        }
    }

    pub fn each_window(mut f: impl FnMut(HWND, &str)) {
        unsafe extern "system" fn cb(h: HWND, lp: LPARAM) -> BOOL {
            let list = &mut *(lp.0 as *mut Vec<HWND>);
            list.push(h);
            BOOL(1)
        }
        let mut all: Vec<HWND> = Vec::new();
        unsafe {
            let _ = EnumWindows(Some(cb), LPARAM(&mut all as *mut _ as isize));
        }
        for h in all {
            if !is_app_window(h) {
                continue;
            }
            let exe = exe_of(h);
            if exe.is_empty() || SKIP.contains(&exe.as_str()) {
                continue;
            }
            f(h, &exe);
        }
    }

    /// Already at `pct` (so it isn't set again every few seconds).
    pub fn is_at(hwnd: HWND, pct: u8) -> bool {
        unsafe {
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
            if ex & WS_EX_LAYERED.0 == 0 {
                return pct >= 100;
            }
            let (mut key, mut alpha, mut flags) = (COLORREF(0), 0u8, LAYERED_WINDOW_ATTRIBUTES_FLAGS(0));
            if GetLayeredWindowAttributes(hwnd, Some(&mut key), Some(&mut alpha), Some(&mut flags)).is_err() {
                return false;
            }
            flags.0 & LWA_ALPHA.0 != 0 && alpha == to_alpha(pct)
        }
    }

    fn to_alpha(pct: u8) -> u8 {
        ((pct.min(100) as u32 * 255) / 100) as u8
    }

    /// Sets a window's opacity; 100 takes the see-through off again.
    pub fn set(hwnd: HWND, pct: u8) {
        unsafe {
            let key = hwnd.0 as isize;
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let mut ours = OURS.lock().ok();
            let set = ours.as_mut().map(|g| g.get_or_insert_with(Default::default));
            if pct >= 100 {
                if let Some(s) = set {
                    if s.remove(&key) {
                        // it was layered by us: back to how the app made it
                        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
                        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex & !(WS_EX_LAYERED.0 as isize));
                        return;
                    }
                }
                if ex as u32 & WS_EX_LAYERED.0 != 0 {
                    let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
                }
                return;
            }
            if ex as u32 & WS_EX_LAYERED.0 == 0 {
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | WS_EX_LAYERED.0 as isize);
                if let Some(s) = set {
                    s.insert(key);
                }
            }
            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), to_alpha(pct), LWA_ALPHA);
        }
    }
}
