//! Wallpaper changer, only when you ask: set a picture, or let a folder of pictures rotate
//! (every 15 minutes, an hour, or a day). Your old wallpaper is remembered the first time,
//! and one click puts it back.

use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::{AppHandle, Manager};

const PICS: [&str; 6] = ["jpg", "jpeg", "png", "bmp", "webp", "jfif"];

fn get(app: &AppHandle, k: &str) -> Option<String> {
    app.try_state::<crate::db::DbState>().and_then(|db| crate::db::get_setting(&db.lock(), k).ok()).filter(|s| !s.is_empty())
}

fn put(app: &AppHandle, k: &str, v: &str) {
    if let Some(db) = app.try_state::<crate::db::DbState>() {
        let _ = crate::db::set_setting(&db.lock(), k, v);
    }
}

/// Sets the Windows wallpaper (remembering the one you had, the first time).
pub fn set(app: &AppHandle, path: &Path) -> bool {
    if get(app, "wallpaper_before").is_none() {
        if let Some(old) = crate::desktop_icons::wallpaper_path() {
            put(app, "wallpaper_before", &old);
        }
    }
    apply(path)
}

#[cfg(windows)]
fn apply(path: &Path) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_SETDESKWALLPAPER};
    let wide: Vec<u16> = path.as_os_str().to_string_lossy().encode_utf16().chain(Some(0)).collect();
    unsafe { SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, Some(wide.as_ptr() as *mut _), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE).is_ok() }
}

#[cfg(not(windows))]
fn apply(_path: &Path) -> bool {
    false
}

/// Back to the wallpaper you had before Desktop Hub changed it (and stop rotating).
pub fn restore(app: &AppHandle) -> bool {
    put(app, "wallpaper_folder", "");
    match get(app, "wallpaper_before") {
        Some(old) => apply(Path::new(&old)),
        None => false,
    }
}

/// The pictures in a folder.
fn pictures(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .map(|d| d.flatten().map(|e| e.path()).filter(|p| p.extension().and_then(|e| e.to_str()).is_some_and(|e| PICS.contains(&e.to_lowercase().as_str()))).collect())
        .unwrap_or_default()
}

/// Rotates through `dir` every `minutes` (0: only now).
pub fn set_folder(app: &AppHandle, dir: &Path, minutes: u32) -> bool {
    put(app, "wallpaper_folder", &dir.to_string_lossy());
    put(app, "wallpaper_every", &minutes.to_string());
    next(app)
}

/// The next picture from the folder (a different one each time).
pub fn next(app: &AppHandle) -> bool {
    let Some(dir) = get(app, "wallpaper_folder") else { return false };
    let mut pics = pictures(Path::new(&dir));
    if pics.is_empty() {
        return false;
    }
    pics.sort();
    let last = get(app, "wallpaper_last").unwrap_or_default();
    let at = pics.iter().position(|p| p.to_string_lossy() == last).map(|i| i + 1).unwrap_or(0);
    // a light shuffle: jump ahead by a step that changes with the day
    let step = 1 + (chrono::Utc::now().timestamp() as usize / 3600) % pics.len().max(1);
    let pick = pics[(at + step - 1) % pics.len()].clone();
    put(app, "wallpaper_last", &pick.to_string_lossy());
    set(app, &pick)
}

pub fn every(app: &AppHandle) -> u32 {
    get(app, "wallpaper_every").and_then(|v| v.parse().ok()).unwrap_or(0)
}

pub fn folder(app: &AppHandle) -> Option<String> {
    get(app, "wallpaper_folder")
}

/// Keeps a rotating folder turning.
pub fn start(app: AppHandle) {
    std::thread::Builder::new()
        .name("wallpaper".into())
        .spawn(move || {
            let mut waited = 0u32;
            loop {
                std::thread::sleep(Duration::from_secs(60));
                waited += 1;
                let mins = every(&app);
                if mins > 0 && folder(&app).is_some() && waited >= mins {
                    waited = 0;
                    next(&app);
                }
            }
        })
        .ok();
}

/// Windows' "Open" box: a picture, or (`folder`) a folder of pictures.
#[cfg(windows)]
pub fn pick(folder: bool) -> Option<PathBuf> {
    use windows::core::{w, HSTRING};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, FOS_PICKFOLDERS, SIGDN_FILESYSPATH};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dlg: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        if folder {
            let opts = dlg.GetOptions().ok()?;
            let _ = dlg.SetOptions(opts | FOS_PICKFOLDERS);
            let _ = dlg.SetTitle(&HSTRING::from("A folder of wallpapers"));
        } else {
            let types = [COMDLG_FILTERSPEC { pszName: w!("Pictures"), pszSpec: w!("*.jpg;*.jpeg;*.png;*.bmp;*.webp;*.jfif") }];
            let _ = dlg.SetFileTypes(&types);
            let _ = dlg.SetTitle(&HSTRING::from("Choose a wallpaper"));
        }
        dlg.Show(None).ok()?;
        let p = dlg.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s.map(PathBuf::from)
    }
}

#[cfg(not(windows))]
pub fn pick(_folder: bool) -> Option<PathBuf> {
    None
}
