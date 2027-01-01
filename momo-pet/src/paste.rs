//! The clipboard: put a text there, and paste into another app while keeping what you had copied.

use windows::Win32::Foundation::{HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

const TEXT: u32 = 13;

/// Opened (it may be busy for a moment), and closed again when dropped.
struct Open;

impl Open {
    fn new() -> Option<Open> {
        for _ in 0..20 {
            if unsafe { OpenClipboard(None) }.is_ok() {
                return Some(Open);
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        None
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseClipboard();
        }
    }
}

unsafe fn set(format: u32, b: &[u8]) -> bool {
    let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, b.len().max(1)) else { return false };
    let p = GlobalLock(g) as *mut u8;
    if p.is_null() {
        return false;
    }
    std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len());
    let _ = GlobalUnlock(g);
    SetClipboardData(format, Some(HANDLE(g.0))).is_ok()
}

unsafe fn text(s: &str) -> bool {
    let w: Vec<u8> = s.replace("\r\n", "\n").replace('\n', "\r\n").encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
    set(TEXT, &w)
}

pub fn put_text(s: &str) -> bool {
    let Some(_o) = Open::new() else { return false };
    unsafe { EmptyClipboard().is_ok() && text(s) }
}

/// A picture: as it is for what knows PNG (see-through parts stay so), on white for the rest.
pub fn put_picture(p: &crate::crafts::Pic, png: &[u8]) -> bool {
    let head: [u32; 10] = [40, p.w, p.h, 1 | 32 << 16, 0, p.w * p.h * 4, 0, 0, 0, 0];
    let mut dib: Vec<u8> = head.iter().flat_map(|v| v.to_le_bytes()).collect();
    dib.reserve(p.px.len());
    // (from the bottom row up)
    for row in p.px.chunks_exact(p.w as usize * 4).rev() {
        for c in row.chunks_exact(4) {
            let a = c[3] as u32;
            let on = |v: u8| ((v as u32 * a + 255 * (255 - a)) / 255) as u8;
            dib.extend([on(c[0]), on(c[1]), on(c[2]), 255]);
        }
    }
    let Some(_o) = Open::new() else { return false };
    unsafe {
        if EmptyClipboard().is_err() {
            return false;
        }
        let f = RegisterClipboardFormatW(windows::core::w!("PNG"));
        let one = f != 0 && set(f, png);
        set(8, &dib) || one
    }
}

/// What you had copied: every kind of it that is plain memory.
pub struct Kept(Vec<(u32, Vec<u8>)>);

pub fn keep() -> Option<Kept> {
    let _o = Open::new()?;
    let mut v = vec![];
    let mut f = 0;
    let mut room = 64usize << 20;
    unsafe {
        loop {
            f = EnumClipboardFormats(f);
            if f == 0 {
                break;
            }
            // (drawings kept by handle: Windows makes those again from the others)
            if matches!(f, 2 | 3 | 9 | 14 | 0x80..=0x8e | 0x300..=0x3ff) {
                continue;
            }
            let Ok(h) = GetClipboardData(f) else { continue };
            let g = HGLOBAL(h.0);
            let n = GlobalSize(g);
            if n == 0 || n > room {
                continue;
            }
            let p = GlobalLock(g) as *const u8;
            if !p.is_null() {
                v.push((f, std::slice::from_raw_parts(p, n).to_vec()));
                room -= n;
                let _ = GlobalUnlock(g);
            }
        }
    }
    Some(Kept(v))
}

impl Kept {
    pub fn back(self) {
        let Some(_o) = Open::new() else { return };
        unsafe {
            let _ = EmptyClipboard();
            for (f, b) in &self.0 {
                set(*f, b);
            }
            hide();
        }
    }
}

/// (clipboard histories leave this one out)
unsafe fn hide() {
    let f = RegisterClipboardFormatW(windows::core::w!("ExcludeClipboardContentFromMonitorProcessing"));
    if f != 0 {
        set(f, &[0]);
    }
}

/// Only for the moment of pasting.
pub fn lend(s: &str) -> bool {
    let Some(_o) = Open::new() else { return false };
    unsafe {
        let ok = EmptyClipboard().is_ok() && text(s);
        hide();
        ok
    }
}

/// Ctrl and this key, in the app in front.
pub fn ctrl(k: VIRTUAL_KEY) -> bool {
    let one = |k: VIRTUAL_KEY, up: bool| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: k, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, ..Default::default() } } };
    unsafe {
        // (you hold a key yourself: it would become another shortcut)
        if [VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN, VK_CONTROL].iter().any(|k| GetAsyncKeyState(k.0 as i32) < 0) {
            return false;
        }
        SendInput(&[one(VK_CONTROL, false), one(k, false), one(k, true), one(VK_CONTROL, true)], std::mem::size_of::<INPUT>() as i32) == 4
    }
}
