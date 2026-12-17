//! Opens the exact WhatsApp chat a notification came from, the way clicking that
//! notification would, then pastes the reply into it (never sends: you press Enter).
//!
//! Windows keeps each notification's layout in its notification database, including the
//! link the app gets when the notification is clicked ("action=Click&key=…&tag=<chat>").
//! We read that link for the notification id we already have and hand it to WhatsApp's
//! registered notification handler (a COM class named in its package manifest).

use std::path::PathBuf;
use std::time::{Duration, Instant};

use windows::core::{GUID, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_LOCAL_SERVER, COINIT_MULTITHREADED};
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_CONTROL,
};
use windows::Win32::UI::Notifications::INotificationActivationCallback;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

pub const WHATSAPP_PKG: &str = "5319275A.WhatsAppDesktop_cv1g1gvanyjgm";
/// "WhatsApp Toast Activator" in WhatsApp's AppxManifest.xml.
const WHATSAPP_TOAST_ACTIVATOR: GUID = GUID::from_u128(0xbebd6a5e_1b14_4a57_a195_c772d28b6d15);

fn log(s: &str) {
    crate::boot_log::step(&format!("reply: {s}"));
}

fn unescape(s: &str) -> String {
    s.replace("&quot;", "\"").replace("&apos;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

/// The click link of notification `id`, from a private copy of Windows' notification database
/// (the live file stays locked by Windows).
fn launch_args(id: u32) -> Option<String> {
    let src = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Microsoft\\Windows\\Notifications");
    let dir = std::env::temp_dir().join("desktop-hub-wpn");
    let _ = std::fs::create_dir_all(&dir);
    for ext in ["", "-wal", "-shm"] {
        let name = format!("wpndatabase.db{ext}");
        let _ = std::fs::remove_file(dir.join(&name));
        let _ = std::fs::copy(src.join(&name), dir.join(&name));
    }
    let out = (|| {
        let db = rusqlite::Connection::open(dir.join("wpndatabase.db")).ok()?;
        let payload: Vec<u8> = db.query_row("SELECT Payload FROM Notification WHERE Id = ?1", [id as i64], |r| r.get(0)).ok()?;
        let xml = String::from_utf8_lossy(&payload).to_string();
        let start = xml.find("launch=\"")? + 8;
        let end = start + xml[start..].find('"')?;
        Some(unescape(&xml[start..end]))
    })();
    let _ = std::fs::remove_dir_all(&dir);
    out
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Whether the foreground window belongs to WhatsApp.
fn whatsapp_in_front() -> Option<HWND> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(h);
        let path = String::from_utf16_lossy(&buf[..len as usize]).to_lowercase();
        (ok && path.contains("whatsapp")).then_some(hwnd)
    }
}

fn key(vk: VIRTUAL_KEY, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, time: 0, dwExtraInfo: 0 } },
    }
}

/// Opens the chat of WhatsApp notification `id`; with `paste`, pastes the clipboard into it
/// once WhatsApp is in front. False when the chat couldn't be opened (the caller opens the app).
pub fn open_whatsapp_chat(app_id: &str, id: u32, paste: bool) -> bool {
    let Some(args) = launch_args(id) else {
        log(&format!("no click link stored for notification {id}"));
        return false;
    };
    let opened = unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        match CoCreateInstance::<_, INotificationActivationCallback>(&WHATSAPP_TOAST_ACTIVATOR, None, CLSCTX_LOCAL_SERVER) {
            Ok(cb) => {
                let (a, b) = (wide(app_id), wide(&args));
                match cb.Activate(PCWSTR(a.as_ptr()), PCWSTR(b.as_ptr()), &[]) {
                    Ok(()) => true,
                    Err(e) => {
                        log(&format!("WhatsApp didn't take the click: {e}"));
                        false
                    }
                }
            }
            Err(e) => {
                log(&format!("WhatsApp's notification handler unavailable: {e}"));
                false
            }
        }
    };
    if !opened {
        return false;
    }
    log(&format!("opened WhatsApp chat of notification {id}"));
    if !paste {
        return true;
    }
    // wait for WhatsApp to come to the front, give the chat a moment to load, then paste
    let until = Instant::now() + Duration::from_secs(5);
    while Instant::now() < until {
        if whatsapp_in_front().is_some() {
            std::thread::sleep(Duration::from_millis(700));
            if whatsapp_in_front().is_some() {
                let v = VIRTUAL_KEY(b'V' as u16);
                let keys = [key(VK_CONTROL, false), key(v, false), key(v, true), key(VK_CONTROL, true)];
                unsafe {
                    SendInput(&keys, std::mem::size_of::<INPUT>() as i32);
                }
                log("pasted the reply into WhatsApp");
            }
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    log("WhatsApp didn't come to the front; the reply is on the clipboard");
    true
}
