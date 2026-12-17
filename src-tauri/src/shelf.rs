//! The File Shelf: files dropped on the taskbar are copied into a folder of the app's
//! own, listed in the shelf popover, and can be opened, copied back to the clipboard
//! (to paste in File Explorer), renamed or removed. The originals are never touched.

use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShelfItem {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub is_dir: bool,
}

fn shelf_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("shelf");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

fn dir_size(path: &Path) -> u64 {
    let Ok(read) = std::fs::read_dir(path) else { return 0 };
    read.flatten()
        .map(|e| match e.metadata() {
            Ok(m) if m.is_dir() => dir_size(&e.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

fn list(dir: &Path) -> Vec<ShelfItem> {
    let Ok(read) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut items: Vec<(std::time::SystemTime, ShelfItem)> = read
        .flatten()
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            let path = e.path();
            Some((
                meta.modified().unwrap_or(std::time::UNIX_EPOCH),
                ShelfItem {
                    name: e.file_name().to_string_lossy().to_string(),
                    size: if meta.is_dir() { dir_size(&path) } else { meta.len() },
                    is_dir: meta.is_dir(),
                    path: path.to_string_lossy().to_string(),
                },
            ))
        })
        .collect();
    // Newest first.
    items.sort_by(|a, b| b.0.cmp(&a.0));
    items.into_iter().map(|(_, item)| item).collect()
}

/// "report.pdf" → "report (2).pdf" until the name is free.
fn free_name(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let path = Path::new(name);
    let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let ext = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    (2..)
        .map(|n| dir.join(format!("{stem} ({n}){ext}")))
        .find(|p| !p.exists())
        .unwrap_or(first)
}

fn copy_into(src: &Path, dest: &Path) -> std::io::Result<()> {
    if src.is_dir() {
        std::fs::create_dir_all(dest)?;
        for entry in std::fs::read_dir(src)?.flatten() {
            copy_into(&entry.path(), &dest.join(entry.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::copy(src, dest).map(|_| ())
    }
}

fn add(dir: &Path, paths: &[String]) -> Result<(), String> {
    let mut failed = Vec::new();
    for raw in paths {
        let src = Path::new(raw);
        // Dropping a file that is already on the shelf does nothing.
        if src.parent() == Some(dir) {
            continue;
        }
        let Some(name) = src.file_name().map(|n| n.to_string_lossy().to_string()) else {
            continue;
        };
        if copy_into(src, &free_name(dir, &name)).is_err() {
            failed.push(name);
        }
    }
    if failed.is_empty() {
        Ok(())
    } else {
        Err(format!("Could not copy {}", failed.join(", ")))
    }
}

/// Only names directly inside the shelf, so a crafted name cannot reach elsewhere.
fn item_path(dir: &Path, name: &str) -> Result<PathBuf, String> {
    let clean = Path::new(name).file_name().ok_or("Bad name")?;
    if clean.to_string_lossy() != name {
        return Err("Bad name".into());
    }
    Ok(dir.join(clean))
}

fn remove_path(path: &Path) -> Result<(), String> {
    if path.is_dir() {
        std::fs::remove_dir_all(path).map_err(|e| e.to_string())
    } else {
        std::fs::remove_file(path).map_err(|e| e.to_string())
    }
}

// —— For the native taskbar, which calls these from its own worker threads ——

pub fn list_now(app: &AppHandle) -> Vec<ShelfItem> {
    shelf_dir(app).map(|d| list(&d)).unwrap_or_default()
}

pub fn add_now(app: &AppHandle, paths: &[String]) -> Result<(), String> {
    add(&shelf_dir(app)?, paths)
}

pub fn remove_now(app: &AppHandle, name: &str) -> Result<(), String> {
    remove_path(&item_path(&shelf_dir(app)?, name)?)
}

pub fn clear_now(app: &AppHandle) -> Result<(), String> {
    let dir = shelf_dir(app)?;
    for item in list(&dir) {
        let _ = remove_path(Path::new(&item.path));
    }
    Ok(())
}

pub fn copy_now(owner: isize, paths: &[String]) -> Result<(), String> {
    clip::put_files(owner, paths)
}

/// The clipboard's text, for pasting into the native search field.
pub fn clipboard_text() -> Option<String> {
    clip::get_text()
}

/// Puts plain text on the clipboard (the search field's calculator results).
pub fn copy_text_now(owner: isize, text: &str) -> Result<(), String> {
    clip::put_text(owner, text)
}

pub fn paste_now(app: &AppHandle) -> Result<(), String> {
    let files = clip::get_files();
    if files.is_empty() {
        return Err("There are no copied files to paste".into());
    }
    add(&shelf_dir(app)?, &files)
}

#[tauri::command]
pub async fn shelf_list(app: AppHandle) -> Result<Vec<ShelfItem>, String> {
    let dir = shelf_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || list(&dir))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn shelf_add(app: AppHandle, paths: Vec<String>) -> Result<Vec<ShelfItem>, String> {
    let dir = shelf_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || add(&dir, &paths).map(|_| list(&dir)))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn shelf_remove(app: AppHandle, name: String) -> Result<Vec<ShelfItem>, String> {
    let dir = shelf_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        remove_path(&item_path(&dir, &name)?)?;
        Ok(list(&dir))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn shelf_clear(app: AppHandle) -> Result<Vec<ShelfItem>, String> {
    let dir = shelf_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        for item in list(&dir) {
            let _ = remove_path(Path::new(&item.path));
        }
        Ok(list(&dir))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn shelf_rename(app: AppHandle, name: String, to: String) -> Result<Vec<ShelfItem>, String> {
    let dir = shelf_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let from = item_path(&dir, &name)?;
        let to = item_path(&dir, to.trim())?;
        if to.exists() {
            return Err("A file with that name is already on the shelf".into());
        }
        std::fs::rename(from, to).map_err(|e| e.to_string())?;
        Ok(list(&dir))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Puts shelf files on the clipboard as files, ready to paste in File Explorer.
#[tauri::command]
pub async fn shelf_copy(app: AppHandle, paths: Vec<String>) -> Result<(), String> {
    let owner = app
        .get_webview_window("shell")
        .and_then(|w| w.hwnd().ok())
        .map(|h| h.0 as isize)
        .unwrap_or(0);
    tauri::async_runtime::spawn_blocking(move || clip::put_files(owner, &paths))
        .await
        .map_err(|e| e.to_string())?
}

/// Adds the files on the clipboard (copied in File Explorer) to the shelf.
#[tauri::command]
pub async fn shelf_paste(app: AppHandle) -> Result<Vec<ShelfItem>, String> {
    let dir = shelf_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let files = clip::get_files();
        if files.is_empty() {
            return Err("There are no copied files to paste".into());
        }
        add(&dir, &files)?;
        Ok(list(&dir))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Opens File Explorer with the item selected.
#[tauri::command]
pub fn shelf_reveal(path: String) -> Result<(), String> {
    std::process::Command::new("explorer.exe")
        .arg(format!("/select,{path}"))
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(windows)]
mod clip {
    use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND, POINT};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
        SetClipboardData,
    };
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    use windows::Win32::UI::Shell::{DragQueryFileW, DROPFILES, HDROP};

    const CF_HDROP: u32 = 15;

    pub fn put_files(owner: isize, paths: &[String]) -> Result<(), String> {
        if paths.is_empty() {
            return Ok(());
        }
        // DROPFILES header, then each path NUL-terminated, then one more NUL.
        let mut wide: Vec<u16> = Vec::new();
        for p in paths {
            wide.extend(p.encode_utf16());
            wide.push(0);
        }
        wide.push(0);
        let header = std::mem::size_of::<DROPFILES>();
        let bytes = header + wide.len() * 2;
        unsafe {
            let mem: HGLOBAL = GlobalAlloc(GMEM_MOVEABLE, bytes).map_err(|e| e.to_string())?;
            let ptr = GlobalLock(mem) as *mut u8;
            if ptr.is_null() {
                return Err("Could not lock clipboard memory".into());
            }
            let drop = DROPFILES {
                pFiles: header as u32,
                pt: POINT::default(),
                fNC: false.into(),
                fWide: true.into(),
            };
            std::ptr::write_unaligned(ptr as *mut DROPFILES, drop);
            std::ptr::copy_nonoverlapping(wide.as_ptr() as *const u8, ptr.add(header), wide.len() * 2);
            let _ = GlobalUnlock(mem);

            OpenClipboard(Some(HWND(owner as *mut _))).map_err(|e| e.to_string())?;
            let _ = EmptyClipboard();
            let set = SetClipboardData(CF_HDROP, Some(HANDLE(mem.0)));
            let _ = CloseClipboard();
            set.map(|_| ()).map_err(|e| e.to_string())
        }
    }

    pub fn put_text(owner: isize, text: &str) -> Result<(), String> {
        const CF_UNICODETEXT: u32 = 13;
        let mut wide: Vec<u16> = text.encode_utf16().collect();
        wide.push(0);
        unsafe {
            let mem: HGLOBAL = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2).map_err(|e| e.to_string())?;
            let ptr = GlobalLock(mem) as *mut u16;
            if ptr.is_null() {
                return Err("Could not lock clipboard memory".into());
            }
            std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
            let _ = GlobalUnlock(mem);
            OpenClipboard(Some(HWND(owner as *mut _))).map_err(|e| e.to_string())?;
            let _ = EmptyClipboard();
            let set = SetClipboardData(CF_UNICODETEXT, Some(HANDLE(mem.0)));
            let _ = CloseClipboard();
            set.map(|_| ()).map_err(|e| e.to_string())
        }
    }

    /// The clipboard's text, if any.
    pub fn get_text() -> Option<String> {
        const CF_UNICODETEXT: u32 = 13;
        unsafe {
            if IsClipboardFormatAvailable(CF_UNICODETEXT).is_err() || OpenClipboard(None).is_err() {
                return None;
            }
            let mut out = None;
            if let Ok(handle) = GetClipboardData(CF_UNICODETEXT) {
                let ptr = GlobalLock(HGLOBAL(handle.0)) as *const u16;
                if !ptr.is_null() {
                    let mut len = 0usize;
                    while *ptr.add(len) != 0 && len < 4096 {
                        len += 1;
                    }
                    out = Some(String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len)));
                    let _ = GlobalUnlock(HGLOBAL(handle.0));
                }
            }
            let _ = CloseClipboard();
            out
        }
    }

    pub fn get_files() -> Vec<String> {
        let mut out = Vec::new();
        unsafe {
            if IsClipboardFormatAvailable(CF_HDROP).is_err() {
                return out;
            }
            if OpenClipboard(None).is_err() {
                return out;
            }
            if let Ok(handle) = GetClipboardData(CF_HDROP) {
                let hdrop = HDROP(handle.0);
                let count = DragQueryFileW(hdrop, u32::MAX, None);
                for i in 0..count {
                    let mut buf = [0u16; 1024];
                    let len = DragQueryFileW(hdrop, i, Some(&mut buf)) as usize;
                    if len > 0 {
                        out.push(String::from_utf16_lossy(&buf[..len]));
                    }
                }
            }
            let _ = CloseClipboard();
        }
        out
    }
}

#[cfg(not(windows))]
mod clip {
    pub fn put_files(_owner: isize, _paths: &[String]) -> Result<(), String> {
        Err("Not supported".into())
    }

    pub fn get_files() -> Vec<String> {
        Vec::new()
    }

    pub fn put_text(_owner: isize, _text: &str) -> Result<(), String> {
        Err("Not supported".into())
    }

    pub fn get_text() -> Option<String> {
        None
    }
}
