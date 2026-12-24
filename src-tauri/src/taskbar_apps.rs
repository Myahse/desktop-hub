use serde::Serialize;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DockWindow {
    pub hwnd: i64,
    pub title: String,
    pub minimized: bool,
    pub focused: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowPreview {
    pub hwnd: i64,
    pub title: String,
    pub thumbnail: Option<String>,
    pub thumb_width: u32,
    pub thumb_height: u32,
    pub live: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DockApp {
    pub id: String,
    pub launch_path: Option<String>,
    pub exe_name: String,
    pub icon: Option<String>,
    pub minimized: bool,
    pub focused: bool,
    pub pinned: bool,
    pub windows: Vec<DockWindow>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DockTrayIcon {
    pub id: String,
    pub label: String,
    pub icon: Option<String>,
    pub toolbar_hwnd: i64,
    pub button_index: i32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DockSnapshot {
    pub apps: Vec<DockApp>,
    pub tray_icons: Vec<DockTrayIcon>,
}

static ICON_CACHE: LazyLock<Mutex<HashMap<String, String>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static THUMB_CACHE: LazyLock<Mutex<HashMap<i64, (String, u32, u32)>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static FULL_THUMB_CACHE: LazyLock<Mutex<HashMap<i64, (String, u32, u32)>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

#[cfg(windows)]
pub fn icon_for_exe_path(path: &str) -> Option<String> {
    windows_impl::icon_for_path(path)
}

#[cfg(windows)]
pub fn capture_window_artwork(hwnd: i64, force_refresh: bool) -> Option<String> {
    windows_impl::capture_window_artwork_uri(hwnd, force_refresh)
}

#[tauri::command]
pub fn list_dock_items() -> Result<DockSnapshot, String> {
    #[cfg(windows)]
    {
        return Ok(windows_impl::snapshot());
    }
    #[cfg(not(windows))]
    {
        Ok(DockSnapshot {
            apps: Vec::new(),
            tray_icons: Vec::new(),
        })
    }
}

#[tauri::command]
pub fn list_taskbar_apps() -> Result<Vec<DockApp>, String> {
    Ok(list_dock_items()?.apps)
}

#[tauri::command]
pub fn focus_taskbar_app(hwnd: i64) -> Result<(), String> {
    #[cfg(windows)]
    {
        windows_impl::focus_app(hwnd)?;
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd;
    }
    Ok(())
}

#[tauri::command]
pub fn activate_dock_app(
    app: AppHandle,
    hwnd: Option<i64>,
    launch_path: Option<String>,
) -> Result<(), String> {
    #[cfg(windows)]
    {
        if let Some(h) = hwnd.filter(|&v| v != 0) {
            return windows_impl::focus_app(h);
        }
        if let Some(path) = launch_path {
            return app
                .opener()
                .open_path(path, None::<&str>)
                .map_err(|e| e.to_string());
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (hwnd, launch_path, app);
    }
    Err("No app target".into())
}

#[tauri::command]
pub fn get_window_previews(
    hwnds: Vec<i64>,
    force_refresh: Option<bool>,
) -> Result<Vec<WindowPreview>, String> {
    #[cfg(windows)]
    {
        return Ok(windows_impl::get_previews(hwnds, force_refresh.unwrap_or(false)));
    }
    #[cfg(not(windows))]
    {
        let _ = hwnds;
        Ok(Vec::new())
    }
}

#[tauri::command]
pub fn get_window_preview_full(
    hwnd: i64,
    max_width: Option<u32>,
    max_height: Option<u32>,
    force_refresh: Option<bool>,
) -> Result<WindowPreview, String> {
    #[cfg(windows)]
    {
        return Ok(windows_impl::get_preview_full(
            hwnd,
            max_width.unwrap_or(960),
            max_height.unwrap_or(600),
            force_refresh.unwrap_or(false),
        ));
    }
    #[cfg(not(windows))]
    {
        let _ = (hwnd, max_width, max_height);
        Err("Unsupported platform".into())
    }
}

#[tauri::command]
pub fn set_dock_window_state(hwnd: i64, action: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        return windows_impl::set_window_state(hwnd, &action);
    }
    #[cfg(not(windows))]
    {
        let _ = (hwnd, action);
        Err("Unsupported platform".into())
    }
}

#[tauri::command]
pub fn click_tray_icon(toolbar_hwnd: i64, button_index: i32) -> Result<(), String> {
    #[cfg(windows)]
    {
        windows_impl::click_tray(toolbar_hwnd, button_index)?;
    }
    #[cfg(not(windows))]
    {
        let _ = (toolbar_hwnd, button_index);
    }
    Ok(())
}

#[cfg(windows)]
mod windows_impl {
    use super::{
        DockApp, DockSnapshot, DockTrayIcon, DockWindow, WindowPreview, FULL_THUMB_CACHE,
        ICON_CACHE, THUMB_CACHE,
    };
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::sync::{LazyLock, Mutex};
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::path::PathBuf;
    use windows::core::BOOL;
    use windows::Win32::Foundation::{HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, SIZE, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC,
        SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HGDIOBJ,
    };
    use windows::Win32::System::Diagnostics::Debug::ReadProcessMemory;
    use windows::Win32::System::Memory::{
        VirtualAllocEx, VirtualFreeEx, MEM_COMMIT, MEM_RELEASE, PAGE_READWRITE,
    };
    use windows::Win32::System::Threading::{
        AttachThreadInput, GetCurrentThreadId, OpenProcess, PROCESS_QUERY_INFORMATION,
        PROCESS_VM_OPERATION, PROCESS_VM_READ, PROCESS_VM_WRITE,
    };
    use windows::Win32::UI::Controls::{
        ImageList_GetIcon, ILD_TRANSPARENT, TB_BUTTONCOUNT, TB_GETBUTTON, TB_GETBUTTONINFOW,
        TB_GETIMAGELIST, TB_PRESSBUTTON, TBBUTTON, TBBUTTONINFOW, TBIF_IMAGE, TBIF_TEXT,
    };
    use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_NORMAL;
    use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
    use windows::Win32::UI::Controls::IImageList;
    use windows::Win32::UI::Shell::{
        SHGetFileInfoW, SHGetImageList, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON,
        SHGFI_SYSICONINDEX, SHGFI_USEFILEATTRIBUTES, SHIL_EXTRALARGE, SHIL_JUMBO, SHIL_LARGE,
    };

    const ICON_SRC_PX: i32 = 128;
    const TRAY_SRC_PX: i32 = 64;
    const PREVIEW_MAX_W: i32 = 640;
    const PREVIEW_MAX_H: i32 = 400;
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Dwm::{
        DwmFlush, DwmGetWindowAttribute, DWMWA_CLOAKED, DwmQueryThumbnailSourceSize, DwmRegisterThumbnail, DwmUnregisterThumbnail,
        DwmUpdateThumbnailProperties, DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY,
        DWM_TNP_RECTDESTINATION, DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE,
    };
    use windows::Win32::Graphics::Gdi::{
        BitBlt, GetWindowDC, PatBlt, ReleaseDC as ReleaseWindowDC, SRCCOPY, WHITENESS,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyIcon, DrawIconEx, FindWindowExW,
        FindWindowW, GetClassNameW, GetClientRect, GetForegroundWindow, GetWindow,
        GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW, GetWindowTextW,
        BringWindowToTop, GetWindowThreadProcessId, HICON, IsIconic, IsWindow, IsWindowVisible,
        IsZoomed, PostMessageW, RegisterClassW, SendMessageW, SetForegroundWindow, SetWindowPos,
        ShowWindow, CS_HREDRAW, CS_VREDRAW,
        DI_NORMAL, GWL_EXSTYLE, GW_OWNER, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, SW_SHOWNOACTIVATE,
        SW_SHOW, WM_CLOSE, SWP_NOACTIVATE,
        SWP_NOZORDER, WINDOW_EX_STYLE,
        WINDOW_STYLE, WNDCLASSW, WNDPROC, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
    };

    unsafe extern "system" fn thumb_host_wndproc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    const PW_RENDERFULLCONTENT: PRINT_WINDOW_FLAGS = PRINT_WINDOW_FLAGS(2);
    const PW_CLIENTONLY: PRINT_WINDOW_FLAGS = PRINT_WINDOW_FLAGS(1);

    static THUMB_HOST: LazyLock<Mutex<Option<i64>>> = LazyLock::new(|| Mutex::new(None));

    #[derive(Clone)]
    struct RawWindow {
        hwnd: i64,
        title: String,
        exe_name: String,
        exe_path: Option<String>,
        icon: Option<String>,
        minimized: bool,
        focused: bool,
    }

    thread_local! {
        static COLLECT: RefCell<Vec<RawWindow>> = RefCell::new(Vec::new());
    }

    struct CapturedThumb {
        data_uri: String,
        width: u32,
        height: u32,
    }

    pub fn snapshot() -> DockSnapshot {
        DockSnapshot {
            apps: list_apps(),
            tray_icons: list_tray_icons(),
        }
    }

    fn list_apps() -> Vec<DockApp> {
        let foreground = unsafe { GetForegroundWindow() };
        // (Process names are looked up per window, below: no full process list.)
        PROC_NAMES.with(|c| {
            let mut c = c.borrow_mut();
            if c.1.is_none_or(|t: std::time::Instant| t.elapsed() > std::time::Duration::from_secs(60)) {
                c.0.clear();
                c.1 = Some(std::time::Instant::now());
            }
        });

        let running = COLLECT.with(|slot| {
            slot.borrow_mut().clear();
            unsafe {
                use windows::Win32::UI::WindowsAndMessaging::EnumWindows;
                let _ = EnumWindows(Some(enum_window), LPARAM(foreground.0 as isize));
            }
            group_windows(slot.borrow().clone())
        });

        merge_dock_apps(running, list_pinned_apps())
    }

    pub fn get_previews(hwnds: Vec<i64>, force_refresh: bool) -> Vec<WindowPreview> {
        hwnds
            .into_iter()
            .map(|hwnd| {
                let hwnd_handle = HWND(hwnd as *mut _);
                let title = window_title(hwnd_handle);
                if let Some(captured) = capture_window_thumbnail(hwnd, force_refresh) {
                    return WindowPreview {
                        hwnd,
                        title,
                        thumbnail: Some(captured.data_uri),
                        thumb_width: captured.width,
                        thumb_height: captured.height,
                        live: true,
                    };
                }
                let (thumb_width, thumb_height) = preview_dimensions_for_hwnd(hwnd_handle);
                WindowPreview {
                    hwnd,
                    title,
                    thumbnail: None,
                    thumb_width,
                    thumb_height,
                    live: false,
                }
            })
            .collect()
    }

    fn preview_dimensions_for_hwnd(hwnd: HWND) -> (u32, u32) {
        let (w, h) = window_client_size(hwnd).unwrap_or((16, 9));
        let (pw, ph) = preview_size(w, h);
        (pw as u32, ph as u32)
    }

    fn preview_size(src_w: i32, src_h: i32) -> (i32, i32) {
        preview_size_with_max(src_w, src_h, PREVIEW_MAX_W, PREVIEW_MAX_H)
    }

    fn preview_size_with_max(src_w: i32, src_h: i32, max_w: i32, max_h: i32) -> (i32, i32) {
        if src_w <= 0 || src_h <= 0 {
            return (320, 180);
        }
        let scale = (max_w as f32 / src_w as f32)
            .min(max_h as f32 / src_h as f32)
            .min(1.0);
        let min_w = if max_w >= 640 { 160 } else { 120 };
        let min_h = if max_h >= 400 { 100 } else { 80 };
        let w = ((src_w as f32 * scale).round() as i32).clamp(min_w, max_w);
        let h = ((src_h as f32 * scale).round() as i32).clamp(min_h, max_h);
        (w, h)
    }

    pub fn get_preview_full(
        hwnd: i64,
        max_width: u32,
        max_height: u32,
        force_refresh: bool,
    ) -> WindowPreview {
        let hwnd_handle = HWND(hwnd as *mut _);
        let title = window_title(hwnd_handle);
        let max_w = max_width.clamp(640, 2560) as i32;
        let max_h = max_height.clamp(360, 1600) as i32;
        if let Some(captured) = capture_window_preview_full(hwnd, max_w, max_h, force_refresh) {
            return WindowPreview {
                hwnd,
                title,
                thumbnail: Some(captured.data_uri),
                thumb_width: captured.width,
                thumb_height: captured.height,
                live: true,
            };
        }
        let (thumb_width, thumb_height) = preview_dimensions_for_hwnd(hwnd_handle);
        WindowPreview {
            hwnd,
            title,
            thumbnail: None,
            thumb_width,
            thumb_height,
            live: false,
        }
    }

    fn group_key(exe_path: Option<&str>, exe_name: &str) -> String {
        exe_path
            .map(|p| p.to_lowercase())
            .unwrap_or_else(|| format!("name:{}", normalize_name(exe_name)))
    }

    fn group_windows(raw: Vec<RawWindow>) -> Vec<DockApp> {
        let mut map: HashMap<String, DockApp> = HashMap::new();
        for w in raw {
            let key = group_key(w.exe_path.as_deref(), &w.exe_name);
            let entry = map.entry(key.clone()).or_insert_with(|| DockApp {
                id: format!("grp:{key}"),
                launch_path: w.exe_path.clone(),
                exe_name: w.exe_name.clone(),
                icon: None,
                minimized: true,
                focused: false,
                pinned: false,
                windows: Vec::new(),
            });
            if w.focused {
                entry.focused = true;
            }
            if !w.minimized {
                entry.minimized = false;
            }
            if entry.icon.is_none() {
                entry.icon = w.icon.clone();
            }
            if entry.launch_path.is_none() {
                entry.launch_path = w.exe_path.clone();
            }
            entry.windows.push(DockWindow {
                hwnd: w.hwnd,
                title: w.title,
                minimized: w.minimized,
                focused: w.focused,
            });
        }
        let mut out: Vec<DockApp> = map.into_values().collect();
        for app in &mut out {
            app.windows.sort_by(|a, b| {
                b.focused
                    .cmp(&a.focused)
                    .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
            });
        }
        out.sort_by(|a, b| {
            b.focused
                .cmp(&a.focused)
                .then(b.pinned.cmp(&a.pinned))
                .then_with(|| a.exe_name.to_lowercase().cmp(&b.exe_name.to_lowercase()))
        });
        out
    }

    fn merge_dock_apps(running: Vec<DockApp>, pinned: Vec<DockApp>) -> Vec<DockApp> {
        let mut out = running;
        for pin in pinned {
            let pin_name = normalize_name(&pin.exe_name);
            if let Some(slot) = out.iter_mut().find(|app| names_match_group(app, &pin_name)) {
                slot.pinned = true;
                if slot.icon.is_none() {
                    slot.icon = pin.icon.clone();
                }
                if slot.launch_path.is_none() {
                    slot.launch_path = pin.launch_path.clone();
                }
                continue;
            }
            out.push(pin);
        }
        out.sort_by(|a, b| {
            b.focused
                .cmp(&a.focused)
                .then(b.pinned.cmp(&a.pinned))
                .then_with(|| a.exe_name.to_lowercase().cmp(&b.exe_name.to_lowercase()))
        });
        out
    }

    fn normalize_name(name: &str) -> String {
        name.trim_end_matches(".exe")
            .trim_end_matches(".lnk")
            .trim()
            .to_lowercase()
    }

    fn names_match_group(app: &DockApp, pin_name: &str) -> bool {
        normalize_name(&app.exe_name) == pin_name
    }

    fn pinned_dirs() -> Vec<PathBuf> {
        let mut dirs = Vec::new();
        if let Ok(appdata) = std::env::var("APPDATA") {
            let root = PathBuf::from(appdata)
                .join("Microsoft")
                .join("Internet Explorer")
                .join("Quick Launch")
                .join("User Pinned");
            dirs.push(root.join("TaskBar"));
            dirs.push(root.join("ImplicitAppShortcuts"));
        }
        dirs
    }

    fn list_pinned_apps() -> Vec<DockApp> {
        let mut pins = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for dir in pinned_dirs() {
            if !dir.is_dir() {
                continue;
            }
            let Ok(read) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in read.flatten() {
                let path = entry.path();
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if ext != "lnk" && ext != "url" {
                    continue;
                }
                let key = path.to_string_lossy().to_lowercase();
                if !seen.insert(key.clone()) {
                    continue;
                }
                let file_name = entry.file_name().to_string_lossy().to_string();
                let label = file_name
                    .trim_end_matches(".lnk")
                    .trim_end_matches(".url")
                    .trim()
                    .to_string();
                if label.is_empty() {
                    continue;
                }
                let path_str = path.to_string_lossy().into_owned();
                let icon = icon_for_path(&path_str);
                pins.push(DockApp {
                    id: format!("pin:{key}"),
                    launch_path: Some(path_str),
                    exe_name: label,
                    icon,
                    minimized: false,
                    focused: false,
                    pinned: true,
                    windows: Vec::new(),
                });
            }
        }
        pins
    }

    pub fn set_window_state(hwnd: i64, action: &str) -> Result<(), String> {
        let hwnd = HWND(hwnd as *mut _);
        unsafe {
            if hwnd.0.is_null() || !IsWindow(Some(hwnd)).as_bool() {
                return Err("Invalid window".into());
            }
            match action {
                "close" => {
                    PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0))
                        .map_err(|e| e.to_string())?;
                }
                "minimize" => {
                    let _ = ShowWindow(hwnd, SW_MINIMIZE);
                }
                "maximize" => {
                    if IsZoomed(hwnd).as_bool() {
                        let _ = ShowWindow(hwnd, SW_RESTORE);
                    } else {
                        let _ = ShowWindow(hwnd, SW_MAXIMIZE);
                    }
                }
                "restore" => {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                }
                _ => return Err("Unknown window action".into()),
            }
        }
        Ok(())
    }

    pub fn focus_app(hwnd: i64) -> Result<(), String> {
        let hwnd = HWND(hwnd as *mut _);
        unsafe {
            if hwnd.0.is_null() || !IsWindow(Some(hwnd)).as_bool() {
                return Err("Invalid window".into());
            }
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            } else {
                let _ = ShowWindow(hwnd, SW_SHOW);
            }

            let target_tid = GetWindowThreadProcessId(hwnd, None);
            let fg = GetForegroundWindow();
            let fg_tid = if fg.0.is_null() {
                0
            } else {
                GetWindowThreadProcessId(fg, None)
            };
            let cur_tid = GetCurrentThreadId();
            let attached = fg_tid != 0 && fg_tid != target_tid;
            if attached {
                let _ = AttachThreadInput(cur_tid, fg_tid, true);
                let _ = AttachThreadInput(cur_tid, target_tid, true);
            }

            let _ = BringWindowToTop(hwnd);
            let ok = SetForegroundWindow(hwnd).as_bool();

            if attached {
                let _ = AttachThreadInput(cur_tid, target_tid, false);
                let _ = AttachThreadInput(cur_tid, fg_tid, false);
            }

            if !ok {
                return Err("Could not focus window".into());
            }
        }
        Ok(())
    }

    pub fn click_tray(toolbar_hwnd: i64, index: i32) -> Result<(), String> {
        let hwnd = HWND(toolbar_hwnd as *mut _);
        unsafe {
            if hwnd.0.is_null() {
                return Err("Invalid tray toolbar".into());
            }
            SendMessageW(
                hwnd,
                TB_PRESSBUTTON,
                Some(WPARAM(index as usize)),
                Some(LPARAM(1)),
            );
        }
        Ok(())
    }

    unsafe extern "system" fn enum_window(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let foreground = HWND(lparam.0 as *mut _);
        let visible = IsWindowVisible(hwnd).as_bool();
        let minimized = IsIconic(hwnd).as_bool();
        if !visible && !minimized {
            return BOOL(1);
        }

        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        // Windows' own rule: "app window" always shows; tool windows and owned windows don't.
        let app_window = ex_style & 0x0004_0000 != 0; // WS_EX_APPWINDOW
        if !app_window {
            if ex_style & WS_EX_TOOLWINDOW.0 != 0 {
                return BOOL(1);
            }
            if let Ok(owner) = GetWindow(hwnd, GW_OWNER) {
                if !owner.0.is_null() && IsWindowVisible(owner).as_bool() {
                    return BOOL(1);
                }
            }
        }

        if skip_class(hwnd) || is_cloaked(hwnd) {
            return BOOL(1);
        }

        let title = window_title(hwnd);
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let (exe_name, exe_path) = process_info(pid);
        // our own windows aren't apps, but Music and Games are; and DWM keeps a hidden helper around
        let ours = exe_name.eq_ignore_ascii_case("desktop-hub.exe") && !crate::native_hub::is_app_window(hwnd.0 as isize);
        if ours
            || title == "DWM Notification Window"
            || SYSTEM_EXES.iter().any(|s| exe_name.eq_ignore_ascii_case(s))
        {
            return BOOL(1);
        }

        let label = if title.trim().is_empty() {
            exe_name.trim_end_matches(".exe").to_string()
        } else {
            title
        };
        if label.trim().is_empty() {
            return BOOL(1);
        }

        // a Store app (WhatsApp...): its program file has no proper icon; Windows' app list has
        let store = exe_path.as_deref().is_some_and(|p| p.to_ascii_lowercase().contains("\\windowsapps\\"));
        // web apps from Edge/Chrome (Snapchat, TikTok...) and Settings say which app they are
        let icon = window_app_id(hwnd)
            .and_then(|id| app_id_icon(&id))
            .or_else(|| store.then(|| store_icon(pid)).flatten())
            .or_else(|| exe_path.as_deref().and_then(icon_for_path));

        COLLECT.with(|slot| {
            let hwnd_id = hwnd.0 as i64;
            if slot.borrow().iter().any(|a| a.hwnd == hwnd_id) {
                return;
            }
            slot.borrow_mut().push(RawWindow {
                hwnd: hwnd_id,
                title: label,
                exe_name,
                exe_path,
                icon,
                minimized,
                focused: hwnd == foreground,
            });
        });

        BOOL(1)
    }

    fn window_title(hwnd: HWND) -> String {
        unsafe {
            let title_len = GetWindowTextLengthW(hwnd);
            if title_len <= 0 {
                return String::new();
            }
            let mut title_buf = vec![0u16; (title_len + 1) as usize];
            let read = GetWindowTextW(hwnd, &mut title_buf);
            if read <= 0 {
                return String::new();
            }
            String::from_utf16_lossy(&title_buf[..read as usize])
        }
    }

    thread_local! {
        /// pid → (program name, path), forgotten every minute (pids get reused).
        static PROC_NAMES: RefCell<(HashMap<u32, (String, Option<String>)>, Option<std::time::Instant>)> = RefCell::new((HashMap::new(), None));
    }

    /// The app id a window says it belongs to (Edge and Chrome web apps like Snapchat and
    /// TikTok set their own; most windows set none).
    fn window_app_id(hwnd: HWND) -> Option<String> {
        use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
        use windows::Win32::Foundation::PROPERTYKEY;
        use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
        const PKEY_APP_ID: PROPERTYKEY = PROPERTYKEY { fmtid: windows::core::GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3), pid: 5 };
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
            let store: IPropertyStore = SHGetPropertyStoreForWindow(hwnd).ok()?;
            let v = store.GetValue(&PKEY_APP_ID).ok()?;
            let s = PropVariantToStringAlloc(&v).ok()?;
            let id = s.to_string().ok();
            windows::Win32::System::Com::CoTaskMemFree(Some(s.0 as *const _));
            id.filter(|i| !i.trim().is_empty())
        }
    }

    /// The icon Windows' app list shows for this app id, if the list has it.
    fn app_id_icon(aumid: &str) -> Option<String> {
        let key = format!("store:{aumid}");
        if let Some(cached) = ICON_CACHE.lock().ok()?.get(&key).cloned() {
            return Some(cached);
        }
        let icon = crate::desktop_icons::store_app_icon(&format!("shell:AppsFolder\\{aumid}"), ICON_SRC_PX)?;
        if let Ok(mut cache) = ICON_CACHE.lock() {
            cache.insert(key, icon.clone());
        }
        Some(icon)
    }

    /// A Store app's own icon, from its app id (as Windows' Start menu shows it).
    fn store_icon(pid: u32) -> Option<String> {
        use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
        use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
        let aumid = unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut buf = [0u16; 256];
            let mut len = buf.len() as u32;
            let ok = GetApplicationUserModelId(h, &mut len, Some(windows::core::PWSTR(buf.as_mut_ptr()))).is_ok();
            let _ = windows::Win32::Foundation::CloseHandle(h);
            if !ok {
                return None;
            }
            String::from_utf16_lossy(&buf[..len.saturating_sub(1) as usize])
        };
        app_id_icon(&aumid)
    }

    fn process_info(pid: u32) -> (String, Option<String>) {
        if pid == 0 {
            return ("app".into(), None);
        }
        if let Some(found) = PROC_NAMES.with(|c| c.borrow().0.get(&pid).cloned()) {
            return found;
        }
        let found = unsafe {
            use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
            match OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                Ok(h) => {
                    let mut buf = [0u16; 1024];
                    let mut len = buf.len() as u32;
                    let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
                    let _ = windows::Win32::Foundation::CloseHandle(h);
                    if ok {
                        let path = String::from_utf16_lossy(&buf[..len as usize]);
                        let name = path.rsplit(['\\', '/']).next().unwrap_or("app").to_string();
                        (name, Some(path))
                    } else {
                        ("app".into(), None)
                    }
                }
                Err(_) => ("app".into(), None),
            }
        };
        PROC_NAMES.with(|c| c.borrow_mut().0.insert(pid, found.clone()));
        found
    }

    /// System hosts that own visible top-level windows (DWM's notification window, the
    /// touch keyboard, Start and Search) which the Windows taskbar never lists.
    const SYSTEM_EXES: &[&str] = &[
        "dwm.exe",
        "textinputhost.exe",
        "shellexperiencehost.exe",
        "startmenuexperiencehost.exe",
        "searchhost.exe",
        "lockapp.exe",
        "nvidia overlay.exe",
    ];

    /// Cloaked windows are on another virtual desktop or are suspended UWP frames;
    /// the Windows taskbar hides them too.
    fn is_cloaked(hwnd: HWND) -> bool {
        let mut cloaked = 0u32;
        unsafe {
            DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED,
                &mut cloaked as *mut u32 as *mut _,
                std::mem::size_of::<u32>() as u32,
            )
            .is_ok()
                && cloaked != 0
        }
    }

    fn skip_class(hwnd: HWND) -> bool {
        let mut buf = [0u16; 256];
        let len = unsafe { GetClassNameW(hwnd, &mut buf) };
        if len <= 0 {
            return false;
        }
        let class = String::from_utf16_lossy(&buf[..len as usize]);
        matches!(
            class.as_str(),
            "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "Progman"
                | "WorkerW"
                | "Shell_ChildWnd"
                | "NotifyIconOverflowWindow"
                | "Windows.UI.Core.CoreWindow"
        )
        // (other apps built like Desktop Hub — Tauri, WebView — are real apps: they show.
        // Desktop Hub's own windows are left out by its exe name.)
    }

    pub fn icon_for_path(path: &str) -> Option<String> {
        icon_for_path_sized(path, ICON_SRC_PX)
    }

    pub fn icon_for_path_sized(path: &str, size: i32) -> Option<String> {
        let size = size.clamp(16, ICON_SRC_PX);
        let cache_key = format!("{path}@{size}");
        if let Some(cached) = ICON_CACHE.lock().ok()?.get(&cache_key).cloned() {
            return Some(cached);
        }
        let icon = crate::helper::ask("file", path, size).unwrap_or_else(|| extract_file_icon(path, size))?;
        if let Ok(mut cache) = ICON_CACHE.lock() {
            cache.insert(cache_key, icon.clone());
        }
        Some(icon)
    }

    pub fn icon_for_file_type(extension: &str, size: i32) -> Option<String> {
        let size = size.clamp(16, ICON_SRC_PX);
        let ext = extension.trim_start_matches('.');
        let cache_key = format!("type:{ext}@{size}");
        if let Some(cached) = ICON_CACHE.lock().ok()?.get(&cache_key).cloned() {
            return Some(cached);
        }
        let fake = format!("placeholder.{ext}");
        let icon = crate::helper::ask("type", ext, size).unwrap_or_else(|| extract_type_icon(&fake, size))?;
        if let Ok(mut cache) = ICON_CACHE.lock() {
            cache.insert(cache_key, icon.clone());
        }
        Some(icon)
    }

    pub fn icon_from_path_index(path: &str, index: i32, size: i32) -> Option<String> {
        let size = size.clamp(16, ICON_SRC_PX);
        let cache_key = format!("{path}#{index}@{size}");
        if let Some(cached) = ICON_CACHE.lock().ok()?.get(&cache_key).cloned() {
            return Some(cached);
        }
        let wide_path = wide(path);
        unsafe {
            use windows::Win32::UI::Shell::ExtractIconExW;
            let mut hicon = HICON::default();
            let count = ExtractIconExW(
                windows::core::PCWSTR(wide_path.as_ptr()),
                index,
                Some(&mut hicon),
                None,
                1,
            );
            if count == 0 || hicon.is_invalid() {
                return None;
            }
            let data = hicon_to_data_uri(hicon, size);
            let _ = DestroyIcon(hicon);
            if let Some(icon) = data.clone() {
                if let Ok(mut cache) = ICON_CACHE.lock() {
                    cache.insert(cache_key, icon);
                }
            }
            data
        }
    }

    fn extract_type_icon(fake_name: &str, size: i32) -> Option<String> {
        let wide_path = wide(fake_name);
        unsafe {
            let mut shfi = SHFILEINFOW::default();
            let got = SHGetFileInfoW(
                windows::core::PCWSTR(wide_path.as_ptr()),
                FILE_ATTRIBUTE_NORMAL,
                Some(&mut shfi as *mut _),
                std::mem::size_of::<SHFILEINFOW>() as u32,
                SHGFI_SYSICONINDEX | SHGFI_USEFILEATTRIBUTES,
            );
            if got == 0 {
                return None;
            }
            for shil in [SHIL_JUMBO, SHIL_EXTRALARGE, SHIL_LARGE] {
                let Ok(list): Result<IImageList, windows::core::Error> = SHGetImageList(shil as i32)
                else {
                    continue;
                };
                let Ok(hicon) = list.GetIcon(shfi.iIcon as i32, ILD_TRANSPARENT.0 as u32) else {
                    continue;
                };
                let data = hicon_to_data_uri(hicon, size);
                let _ = DestroyIcon(hicon);
                if data.is_some() {
                    return data;
                }
            }
            None
        }
    }

    fn extract_file_icon(path: &str, size: i32) -> Option<String> {
        let wide_path = wide(path);
        unsafe {
            // SHGFI_ICON on a shortcut returns its icon with the arrow overlay baked
            // in. The system image list holds the target's own icon (overlays are
            // drawn separately), so shortcuts — every pinned app — go through it.
            if path.to_ascii_lowercase().ends_with(".lnk") {
                if let Some(data) = icon_from_link_index(&wide_path, size) {
                    return Some(data);
                }
            }
            if let Some(data) = icon_from_direct_handle(&wide_path, size) {
                return Some(data);
            }
            let mut shfi = SHFILEINFOW::default();
            let got = SHGetFileInfoW(
                windows::core::PCWSTR(wide_path.as_ptr()),
                FILE_ATTRIBUTE_NORMAL,
                Some(&mut shfi as *mut _),
                std::mem::size_of::<SHFILEINFOW>() as u32,
                SHGFI_SYSICONINDEX | SHGFI_USEFILEATTRIBUTES,
            );
            if got == 0 {
                return None;
            }
            for shil in [SHIL_JUMBO, SHIL_EXTRALARGE, SHIL_LARGE] {
                let Ok(list): Result<IImageList, windows::core::Error> = SHGetImageList(shil as i32)
                else {
                    continue;
                };
                let Ok(hicon) = list.GetIcon(shfi.iIcon as i32, ILD_TRANSPARENT.0 as u32) else {
                    continue;
                };
                let data = hicon_to_data_uri(hicon, size);
                let _ = DestroyIcon(hicon);
                if data.is_some() {
                    return data;
                }
            }
            None
        }
    }

    /// The shortcut's real icon index (reads the file, unlike USEFILEATTRIBUTES), drawn
    /// from the system image list without overlays. 48px first: the jumbo list pads
    /// apps that lack a 256px icon into a mostly empty square.
    fn icon_from_link_index(wide_path: &[u16], size: i32) -> Option<String> {
        unsafe {
            let mut shfi = SHFILEINFOW::default();
            let got = SHGetFileInfoW(
                windows::core::PCWSTR(wide_path.as_ptr()),
                Default::default(),
                Some(&mut shfi as *mut _),
                std::mem::size_of::<SHFILEINFOW>() as u32,
                SHGFI_SYSICONINDEX,
            );
            if got == 0 {
                return None;
            }
            for shil in [SHIL_EXTRALARGE, SHIL_JUMBO, SHIL_LARGE] {
                let Ok(list): Result<IImageList, windows::core::Error> = SHGetImageList(shil as i32)
                else {
                    continue;
                };
                let Ok(hicon) = list.GetIcon(shfi.iIcon as i32, ILD_TRANSPARENT.0 as u32) else {
                    continue;
                };
                let data = hicon_to_data_uri(hicon, size);
                let _ = DestroyIcon(hicon);
                if data.is_some() {
                    return data;
                }
            }
            None
        }
    }

    fn icon_from_direct_handle(wide_path: &[u16], size: i32) -> Option<String> {
        unsafe {
            let mut shfi = SHFILEINFOW::default();
            let got = SHGetFileInfoW(
                windows::core::PCWSTR(wide_path.as_ptr()),
                FILE_ATTRIBUTE_NORMAL,
                Some(&mut shfi as *mut _),
                std::mem::size_of::<SHFILEINFOW>() as u32,
                SHGFI_ICON | SHGFI_LARGEICON,
            );
            if got == 0 || shfi.hIcon.is_invalid() {
                return None;
            }
            let data = hicon_to_data_uri(shfi.hIcon, size);
            let _ = DestroyIcon(shfi.hIcon);
            data
        }
    }

    fn hicon_to_data_uri(hicon: HICON, size: i32) -> Option<String> {
        unsafe {
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(Some(screen));
            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: size,
                    biHeight: -size,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0 as u32,
                    ..Default::default()
                },
                ..Default::default()
            };
            let hbmp = CreateDIBSection(Some(screen), &bmi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
            let old = SelectObject(dc, HGDIOBJ(hbmp.0));
            let count = (size * size) as usize;
            let raw_mut = std::slice::from_raw_parts_mut(bits as *mut u8, count * 4);
            raw_mut.fill(0);
            let _ = DrawIconEx(dc, 0, 0, hicon, size, size, 0, None, DI_NORMAL);
            let raw = std::slice::from_raw_parts(bits as *const u8, count * 4);
            let mut rgba = Vec::with_capacity(count * 4);
            for px in raw.chunks_exact(4) {
                let b = px[0];
                let g = px[1];
                let r = px[2];
                let mut a = px[3];
                if a == 0 && (r | g | b) != 0 {
                    a = 255;
                }
                rgba.extend_from_slice(&[r, g, b, a]);
            }
            SelectObject(dc, old);
            let _ = DeleteObject(HGDIOBJ(hbmp.0));
            let _ = DeleteDC(dc);
            let _ = ReleaseDC(None, screen);
            png_data_uri(size as u32, size as u32, &rgba)
        }
    }

    fn png_data_uri(width: u32, height: u32, rgba: &[u8]) -> Option<String> {
        let mut buf = Vec::new();
        let mut encoder = png::Encoder::new(&mut buf, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(rgba).ok()?;
        drop(writer);
        Some(format!("data:image/png;base64,{}", STANDARD.encode(buf)))
    }

    fn wide(value: &str) -> Vec<u16> {
        OsStr::new(value).encode_wide().chain(Some(0)).collect()
    }

    pub fn capture_window_artwork_uri(hwnd: i64, force_refresh: bool) -> Option<String> {
        capture_window_thumbnail(hwnd, force_refresh).map(|thumb| thumb.data_uri)
    }

    fn capture_window_thumbnail(hwnd: i64, force_refresh: bool) -> Option<CapturedThumb> {
        if force_refresh {
            if let Ok(mut cache) = THUMB_CACHE.lock() {
                cache.remove(&hwnd);
            }
        } else if let Ok(cache) = THUMB_CACHE.lock() {
            if let Some((data_uri, width, height)) = cache.get(&hwnd) {
                return Some(CapturedThumb {
                    data_uri: data_uri.clone(),
                    width: *width,
                    height: *height,
                });
            }
        }
        let captured = capture_window_thumbnail_inner(hwnd, PREVIEW_MAX_W, PREVIEW_MAX_H)?;
        if let Ok(mut cache) = THUMB_CACHE.lock() {
            if cache.len() > 48 {
                cache.clear();
            }
            cache.insert(
                hwnd,
                (
                    captured.data_uri.clone(),
                    captured.width,
                    captured.height,
                ),
            );
        }
        Some(captured)
    }

    fn capture_window_preview_full(
        hwnd: i64,
        max_w: i32,
        max_h: i32,
        force_refresh: bool,
    ) -> Option<CapturedThumb> {
        if force_refresh {
            if let Ok(mut cache) = FULL_THUMB_CACHE.lock() {
                cache.remove(&hwnd);
            }
        } else if let Ok(cache) = FULL_THUMB_CACHE.lock() {
            if let Some((data_uri, width, height)) = cache.get(&hwnd) {
                return Some(CapturedThumb {
                    data_uri: data_uri.clone(),
                    width: *width,
                    height: *height,
                });
            }
        }
        let captured = capture_window_preview_high_res(hwnd, max_w, max_h)?;
        if let Ok(mut cache) = FULL_THUMB_CACHE.lock() {
            if cache.len() > 24 {
                cache.clear();
            }
            cache.insert(
                hwnd,
                (
                    captured.data_uri.clone(),
                    captured.width,
                    captured.height,
                ),
            );
        }
        Some(captured)
    }

    /// Sharp fullscreen preview — direct window capture at target resolution (no low-res DWM).
    fn capture_window_preview_high_res(hwnd: i64, max_w: i32, max_h: i32) -> Option<CapturedThumb> {
        let hwnd = HWND(hwnd as *mut _);
        let (src_w, src_h) = window_client_size(hwnd).unwrap_or((1280, 720));
        let (dest_w, dest_h) = preview_size_with_max(src_w, src_h, max_w, max_h);
        // Capture at full target resolution first — sharpest result for hover zoom.
        if let Some(src_rgba) = capture_print_window(hwnd, dest_w, dest_h) {
            if !is_mostly_blank(&src_rgba) {
                let data_uri = png_data_uri(dest_w as u32, dest_h as u32, &src_rgba)?;
                return Some(CapturedThumb {
                    data_uri,
                    width: dest_w as u32,
                    height: dest_h as u32,
                });
            }
        }
        // Fall back to native-size capture + downscale only if needed.
        let cap_w = src_w.clamp(1, max_w).min(1920);
        let cap_h = src_h.clamp(1, max_h).min(1400);
        if cap_w != dest_w || cap_h != dest_h {
            if let Some(src_rgba) = capture_print_window(hwnd, cap_w, cap_h) {
                if !is_mostly_blank(&src_rgba) {
                    let thumb_rgba = downscale_rgba(&src_rgba, cap_w, cap_h, dest_w, dest_h);
                    let data_uri = png_data_uri(dest_w as u32, dest_h as u32, &thumb_rgba)?;
                    return Some(CapturedThumb {
                        data_uri,
                        width: dest_w as u32,
                        height: dest_h as u32,
                    });
                }
            }
        }
        capture_via_dwm(hwnd, dest_w, dest_h)
    }

    fn capture_window_thumbnail_inner(hwnd: i64, max_w: i32, max_h: i32) -> Option<CapturedThumb> {
        let hwnd = HWND(hwnd as *mut _);
        let (src_w, src_h) = window_client_size(hwnd).unwrap_or((1280, 720));
        let (dest_w, dest_h) = preview_size_with_max(src_w, src_h, max_w, max_h);
        if let Some(captured) = capture_via_dwm(hwnd, dest_w, dest_h) {
            return Some(captured);
        }
        let cap_w = src_w.clamp(1, 1920);
        let cap_h = src_h.clamp(1, 1080);
        let src_rgba = capture_print_window(hwnd, cap_w, cap_h)?;
        if is_mostly_blank(&src_rgba) {
            return None;
        }
        let thumb_rgba = downscale_rgba(&src_rgba, cap_w, cap_h, dest_w, dest_h);
        let data_uri = png_data_uri(dest_w as u32, dest_h as u32, &thumb_rgba)?;
        Some(CapturedThumb {
            data_uri,
            width: dest_w as u32,
            height: dest_h as u32,
        })
    }

    fn window_client_size(hwnd: HWND) -> Option<(i32, i32)> {
        unsafe {
            let mut client = RECT::default();
            if GetClientRect(hwnd, &mut client).is_ok() {
                let w = client.right - client.left;
                let h = client.bottom - client.top;
                if w > 0 && h > 0 {
                    return Some((w, h));
                }
            }
            let mut rect = RECT::default();
            GetWindowRect(hwnd, &mut rect).ok()?;
            let w = rect.right - rect.left;
            let h = rect.bottom - rect.top;
            if w > 0 && h > 0 {
                Some((w, h))
            } else {
                None
            }
        }
    }

    fn offscreen_host_origin(source: HWND, width: i32, height: i32) -> (i32, i32) {
        unsafe {
            let mut rect = RECT::default();
            if GetWindowRect(source, &mut rect).is_ok() {
                return (rect.right + 24, rect.top.max(0));
            }
            (-width - 64, -height - 64)
        }
    }

    fn ensure_thumbnail_host(source: HWND, width: i32, height: i32) -> Option<HWND> {
        let mut guard = THUMB_HOST.lock().ok()?;
        let (x, y) = offscreen_host_origin(source, width, height);
        if let Some(stored) = *guard {
            let hwnd = HWND(stored as *mut _);
            if unsafe { IsWindow(Some(hwnd)).as_bool() } {
                unsafe {
                    let _ = SetWindowPos(
                        hwnd,
                        None,
                        x,
                        y,
                        width,
                        height,
                        SWP_NOACTIVATE | SWP_NOZORDER,
                    );
                    let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                }
                return Some(hwnd);
            }
        }
        unsafe {
            let class = wide("HubDockThumbHost");
            let instance = GetModuleHandleW(None).ok()?;
            let wc = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: WNDPROC::Some(thumb_host_wndproc),
                hInstance: HINSTANCE(instance.0),
                lpszClassName: windows::core::PCWSTR(class.as_ptr()),
                ..Default::default()
            };
            let _ = RegisterClassW(&wc);
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE((WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE).0),
                windows::core::PCWSTR(class.as_ptr()),
                windows::core::w!("ThumbHost"),
                WINDOW_STYLE(WS_POPUP.0),
                x,
                y,
                width,
                height,
                None,
                None,
                Some(HINSTANCE(instance.0)),
                None,
            )
            .ok()?;
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            *guard = Some(hwnd.0 as i64);
            Some(hwnd)
        }
    }

    fn capture_via_dwm(source: HWND, dest_w: i32, dest_h: i32) -> Option<CapturedThumb> {
        let host = ensure_thumbnail_host(source, dest_w, dest_h)?;
        unsafe {
            let thumb = DwmRegisterThumbnail(host, source).ok()?;
            let src_size = DwmQueryThumbnailSourceSize(thumb).unwrap_or(SIZE::default());
            let (fit_w, fit_h) = if src_size.cx > 0 && src_size.cy > 0 {
                preview_size_with_max(src_size.cx, src_size.cy, dest_w, dest_h)
            } else {
                (dest_w, dest_h)
            };
            let offset_x = ((dest_w - fit_w) / 2).max(0);
            let offset_y = ((dest_h - fit_h) / 2).max(0);

            for client_only in [true, false] {
                let mut props = DWM_THUMBNAIL_PROPERTIES::default();
                props.dwFlags = DWM_TNP_RECTDESTINATION
                    | DWM_TNP_VISIBLE
                    | DWM_TNP_OPACITY
                    | DWM_TNP_SOURCECLIENTAREAONLY;
                props.fVisible = true.into();
                props.opacity = 255;
                props.fSourceClientAreaOnly = client_only.into();
                props.rcDestination = RECT {
                    left: offset_x,
                    top: offset_y,
                    right: offset_x + fit_w,
                    bottom: offset_y + fit_h,
                };
                if DwmUpdateThumbnailProperties(thumb, &props).is_err() {
                    continue;
                }
                let _ = DwmFlush();
                std::thread::sleep(std::time::Duration::from_millis(48));
                let rgba = capture_print_window(host, dest_w, dest_h)?;
                if !is_mostly_blank(&rgba) {
                    let _ = DwmUnregisterThumbnail(thumb);
                    let data_uri = png_data_uri(dest_w as u32, dest_h as u32, &rgba)?;
                    return Some(CapturedThumb {
                        data_uri,
                        width: dest_w as u32,
                        height: dest_h as u32,
                    });
                }
            }
            let _ = DwmUnregisterThumbnail(thumb);
            None
        }
    }

    fn capture_print_window(hwnd: HWND, width: i32, height: i32) -> Option<Vec<u8>> {
        unsafe {
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(Some(screen));
            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0 as u32,
                    ..Default::default()
                },
                ..Default::default()
            };
            let hbmp = CreateDIBSection(Some(screen), &bmi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
            let old = SelectObject(dc, HGDIOBJ(hbmp.0));
            let _ = PatBlt(dc, 0, 0, width, height, WHITENESS);
            let printed = PrintWindow(hwnd, dc, PW_RENDERFULLCONTENT).as_bool()
                || PrintWindow(hwnd, dc, PW_CLIENTONLY).as_bool()
                || PrintWindow(hwnd, dc, PRINT_WINDOW_FLAGS(0)).as_bool();
            if !printed {
                let window_dc = GetWindowDC(Some(hwnd));
                if !window_dc.is_invalid() {
                    let _ = BitBlt(dc, 0, 0, width, height, Some(window_dc), 0, 0, SRCCOPY);
                    let _ = ReleaseWindowDC(Some(hwnd), window_dc);
                }
            }
            let count = (width * height) as usize;
            let raw = std::slice::from_raw_parts(bits as *const u8, count * 4);
            let mut rgba = Vec::with_capacity(count * 4);
            for px in raw.chunks_exact(4) {
                let b = px[0];
                let g = px[1];
                let r = px[2];
                let mut a = px[3];
                if a == 0 && (r | g | b) != 0 {
                    a = 255;
                }
                rgba.extend_from_slice(&[r, g, b, a]);
            }
            SelectObject(dc, old);
            let _ = DeleteObject(HGDIOBJ(hbmp.0));
            let _ = DeleteDC(dc);
            let _ = ReleaseDC(None, screen);
            Some(rgba)
        }
    }

    fn is_mostly_blank(rgba: &[u8]) -> bool {
        if rgba.is_empty() {
            return true;
        }
        let mut visible = 0usize;
        for px in rgba.chunks_exact(4) {
            if px[3] > 12 && (px[0] < 250 || px[1] < 250 || px[2] < 250) {
                visible += 1;
            }
        }
        visible * 20 < rgba.len() / 4
    }

    fn downscale_rgba(
        src: &[u8],
        src_w: i32,
        src_h: i32,
        dst_w: i32,
        dst_h: i32,
    ) -> Vec<u8> {
        let mut out = vec![0u8; (dst_w * dst_h * 4) as usize];
        for y in 0..dst_h {
            for x in 0..dst_w {
                let sx = (x * src_w) / dst_w;
                let sy = (y * src_h) / dst_h;
                let si = ((sy * src_w + sx) * 4) as usize;
                let di = ((y * dst_w + x) * 4) as usize;
                if si + 3 < src.len() && di + 3 < out.len() {
                    out[di..di + 4].copy_from_slice(&src[si..si + 4]);
                }
            }
        }
        out
    }

    fn list_tray_icons() -> Vec<DockTrayIcon> {
        let mut toolbars = Vec::new();
        collect_toolbars(None, &mut toolbars);
        if let Ok(overflow) = unsafe { FindWindowW(windows::core::w!("NotifyIconOverflowWindow"), None) } {
            collect_toolbars(Some(overflow), &mut toolbars);
        }
        if let Ok(tray) = unsafe { FindWindowW(windows::core::w!("Shell_TrayWnd"), None) } {
            collect_toolbars(Some(tray), &mut toolbars);
        }

        let mut icons = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for (toolbar, source) in toolbars {
            for entry in read_toolbar_buttons(toolbar, source) {
                if seen.insert(entry.id.clone()) {
                    icons.push(entry);
                }
            }
        }
        icons
    }

    fn collect_toolbars(parent: Option<HWND>, out: &mut Vec<(HWND, &'static str)>) {
        unsafe {
            let mut child = HWND::default();
            let root = parent.unwrap_or(HWND::default());
            loop {
                child = if root.0.is_null() {
                    FindWindowExW(None, Some(child), windows::core::w!("ToolbarWindow32"), None)
                        .unwrap_or(HWND::default())
                } else {
                    FindWindowExW(
                        Some(root),
                        Some(child),
                        windows::core::w!("ToolbarWindow32"),
                        None,
                    )
                    .unwrap_or(HWND::default())
                };
                if child.0.is_null() {
                    break;
                }
                let source = if parent.is_some() { "tray" } else { "overflow" };
                if !out.iter().any(|(h, _)| *h == child) {
                    out.push((child, source));
                }
            }
            if let Some(root) = parent {
                let mut sub = HWND::default();
                loop {
                    sub = FindWindowExW(Some(root), Some(sub), None, None)
                        .unwrap_or(HWND::default());
                    if sub.0.is_null() {
                        break;
                    }
                    collect_toolbars(Some(sub), out);
                }
            }
        }
    }

    fn read_toolbar_buttons(toolbar: HWND, source: &str) -> Vec<DockTrayIcon> {
        unsafe {
            let count =
                SendMessageW(toolbar, TB_BUTTONCOUNT, Some(WPARAM(0)), Some(LPARAM(0))).0 as i32;
            if count <= 0 {
                return Vec::new();
            }
            let himl =
                SendMessageW(toolbar, TB_GETIMAGELIST, Some(WPARAM(0)), Some(LPARAM(0))).0 as isize;
            let mut pid = 0u32;
            GetWindowThreadProcessId(toolbar, Some(&mut pid));
            let process = match OpenProcess(
                PROCESS_VM_READ | PROCESS_VM_WRITE | PROCESS_VM_OPERATION | PROCESS_QUERY_INFORMATION,
                false,
                pid,
            ) {
                Ok(p) => p,
                Err(_) => return Vec::new(),
            };

            let remote_btn = VirtualAllocEx(
                process,
                None,
                std::mem::size_of::<TBBUTTON>() + 512,
                MEM_COMMIT,
                PAGE_READWRITE,
            );
            if remote_btn.is_null() {
                return Vec::new();
            }
            let remote_text = VirtualAllocEx(process, None, 512, MEM_COMMIT, PAGE_READWRITE);
            if remote_text.is_null() {
                let _ = VirtualFreeEx(process, remote_btn, 0, MEM_RELEASE);
                return Vec::new();
            }

            let mut out = Vec::new();
            for index in 0..count {
                if let Some(entry) = read_toolbar_button(
                    toolbar,
                    process,
                    remote_btn,
                    remote_text,
                    index,
                    himl,
                    source,
                ) {
                    out.push(entry);
                }
            }

            let _ = VirtualFreeEx(process, remote_text, 0, MEM_RELEASE);
            let _ = VirtualFreeEx(process, remote_btn, 0, MEM_RELEASE);
            out
        }
    }

    fn read_toolbar_button(
        toolbar: HWND,
        process: HANDLE,
        remote_btn: *mut core::ffi::c_void,
        remote_text: *mut core::ffi::c_void,
        index: i32,
        himl: isize,
        source: &str,
    ) -> Option<DockTrayIcon> {
        unsafe {
            SendMessageW(
                toolbar,
                TB_GETBUTTON,
                Some(WPARAM(index as usize)),
                Some(LPARAM(remote_btn as isize)),
            );
            let mut button = TBBUTTON::default();
            ReadProcessMemory(
                process,
                remote_btn,
                &mut button as *mut _ as *mut core::ffi::c_void,
                std::mem::size_of::<TBBUTTON>(),
                None,
            )
            .ok()?;

            let mut info = TBBUTTONINFOW {
                cbSize: std::mem::size_of::<TBBUTTONINFOW>() as u32,
                dwMask: TBIF_TEXT | TBIF_IMAGE,
                pszText: windows::core::PWSTR(remote_text as *mut _),
                ..Default::default()
            };
            SendMessageW(
                toolbar,
                TB_GETBUTTONINFOW,
                Some(WPARAM(index as usize)),
                Some(LPARAM(&mut info as *mut _ as isize)),
            );
            let mut text_buf = [0u16; 256];
            ReadProcessMemory(
                process,
                remote_text,
                text_buf.as_mut_ptr() as *mut _,
                512,
                None,
            )
            .ok()?;
            let label = String::from_utf16_lossy(
                &text_buf[..text_buf.iter().position(|&c| c == 0).unwrap_or(text_buf.len())],
            );
            let label = if label.trim().is_empty() {
                format!("Tray {}", index + 1)
            } else {
                label
            };

            let icon = if himl != 0 && button.iBitmap >= 0 {
                let hicon = ImageList_GetIcon(
                    windows::Win32::UI::Controls::HIMAGELIST(himl),
                    button.iBitmap as i32,
                    ILD_TRANSPARENT,
                );
                if !hicon.is_invalid() {
                    let data = hicon_to_data_uri(hicon, TRAY_SRC_PX);
                    let _ = DestroyIcon(hicon);
                    data
                } else {
                    None
                }
            } else {
                None
            };

            Some(DockTrayIcon {
                id: format!("{source}-{}-{index}", toolbar.0 as i64),
                label,
                icon,
                toolbar_hwnd: toolbar.0 as i64,
                button_index: index,
            })
        }
    }
}

#[allow(dead_code)]
pub fn file_icon_data_uri(path: &str) -> Option<String> {
    file_icon_data_uri_sized(path, 128)
}

pub fn file_icon_data_uri_sized(path: &str, size: i32) -> Option<String> {
    #[cfg(windows)]
    {
        windows_impl::icon_for_path_sized(path, size)
    }
    #[cfg(not(windows))]
    {
        let _ = (path, size);
        None
    }
}

pub fn file_type_icon_data_uri(extension: &str, size: i32) -> Option<String> {
    #[cfg(windows)]
    {
        windows_impl::icon_for_file_type(extension, size)
    }
    #[cfg(not(windows))]
    {
        let _ = (extension, size);
        None
    }
}

pub fn icon_from_path_index(path: &str, index: i32, size: i32) -> Option<String> {
    #[cfg(windows)]
    {
        windows_impl::icon_from_path_index(path, index, size)
    }
    #[cfg(not(windows))]
    {
        let _ = (path, index, size);
        None
    }
}


