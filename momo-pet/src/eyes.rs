//! What Momo reads when he looks over your shoulder (only when you let him: right-click >
//! "Momo reads my screen & messages"):
//!
//! - the window you are working in, through Windows' own text recognition (Windows.Media.Ocr,
//!   built into Windows, nothing downloaded), only the lines that are new since he last looked;
//! - new chat and mail notifications (WhatsApp, Telegram, Messenger, Outlook, Gmail...) from the
//!   Windows notification centre (UserNotificationListener).
//!
//! He never reads a window while a password box has the focus, nor password managers or
//! sign-in pages, and drops lines that look like secrets. The raw text is never stored: only
//! the short notes the model picks out of it (brain.rs).

use std::collections::{HashSet, VecDeque};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::WindowsAndMessaging::*;

/// apps whose notifications are chats or mail
const CHAT_APPS: &[&str] = &[
    "whatsapp", "telegram", "messenger", "facebook", "instagram", "signal", "discord", "slack", "teams", "skype", "outlook", "mail", "gmail",
    "thunderbird", "snapchat", "viber", "wechat",
];

/// Phone Link shows your phone's notifications: the phone app's name is the first line
const PHONE_LINK: &[&str] = &["yourphone", "phone link", "phoneexperience"];

/// windows he never reads
const PRIVATE_TITLES: &[&str] = &[
    "password", "mot de passe", "contraseña", "sign in", "log in", "login", "connexion", "bitwarden", "1password", "keepass", "lastpass", "dashlane",
    "proton pass", "credential", "private", "inprivate", "incognito", "bank", "banque",
];

/// lines that may hold a secret
const SECRET_WORDS: &[&str] = &["password", "passcode", "mot de passe", "contraseña", "verification code", "security code", "one-time", "otp", "cvv", "card number", "iban", "pin code", "2fa"];

/// words that make a line worth showing the model (plans, dates, to-dos), in a few languages
const HINTS: &[&str] = &[
    "today", "tonight", "tomorrow", "tmrw", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday", "weekend", "next week",
    "meeting", "meet", "call", "appointment", "deadline", "due", "remind", "don't forget", "dont forget", "remember", "todo", "to-do", "to do",
    "buy", "pay", "book", "reservation", "birthday", "dinner", "lunch", "party", "exam", "interview", "flight", "train", "doctor", "dentist", "invite",
    "event", "schedule", "january", "february", "march", "april", "june", "july", "august", "september", "october", "november", "december",
    "demain", "ce soir", "aujourd", "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche", "rendez-vous", "rdv", "réunion",
    "n'oublie", "rappel", "anniversaire", "mañana", "hoy", "esta noche", "reunión", "cita", "cumpleaños", "no olvides", "lunes", "martes",
    "miércoles", "jueves", "viernes", "sábado", "domingo",
];

pub struct Eyes {
    seen_lines: HashSet<u64>,
    order: VecDeque<u64>,
    seen_toasts: HashSet<u32>,
    asked_access: bool,
    pid: u32,
}

impl Eyes {
    pub fn new() -> Eyes {
        Eyes { seen_lines: HashSet::new(), order: VecDeque::new(), seen_toasts: HashSet::new(), asked_access: false, pid: unsafe { GetCurrentProcessId() } }
    }

    fn remember_line(&mut self, h: u64) -> bool {
        if !self.seen_lines.insert(h) {
            return false;
        }
        self.order.push_back(h);
        if self.order.len() > 4000 {
            if let Some(old) = self.order.pop_front() {
                self.seen_lines.remove(&old);
            }
        }
        true
    }

    /// New, interesting lines from the window you are working in: (title, lines).
    pub fn screen(&mut self) -> Option<(String, String)> {
        unsafe {
            let fg = GetForegroundWindow();
            if fg.0.is_null() || IsIconic(fg).as_bool() || !IsWindowVisible(fg).as_bool() {
                return None;
            }
            let mut pid = 0;
            GetWindowThreadProcessId(fg, Some(&mut pid));
            if pid == self.pid {
                return None; // his own chat bubble
            }
            let class = class_of(fg);
            if matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Windows.UI.Core.CoreWindow" | "LockScreenBackstopFrame") {
                return None;
            }
            let title = title_of(fg);
            let tl = title.to_lowercase();
            if PRIVATE_TITLES.iter().any(|p| tl.contains(p)) || password_focused(fg) || fullscreen(fg) {
                return None;
            }
            let (w, h, px) = grab(fg)?;
            let text = ocr(w, h, px)?;
            let lines: Vec<String> = text.lines().map(|l| l.trim().to_string()).filter(|l| l.chars().filter(|c| c.is_alphanumeric()).count() >= 3).collect();
            let fresh: Vec<bool> = lines.iter().map(|l| self.remember_line(hash(l))).collect();
            let picked = interesting(&lines, &fresh);
            if picked.is_empty() {
                return None;
            }
            let mut out = picked.join("\n");
            if out.len() > 2500 {
                let cut = (0..=2500).rev().find(|i| out.is_char_boundary(*i)).unwrap_or(0);
                out.truncate(cut);
            }
            Some((title.chars().take(80).collect(), out))
        }
    }

    /// New chat and mail notifications: "[WhatsApp] Sam: see you at 8 tomorrow"
    pub fn messages(&mut self) -> Vec<String> {
        use windows::UI::Notifications::Management::{UserNotificationListener, UserNotificationListenerAccessStatus};
        use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds};
        let mut out = Vec::new();
        let Ok(listener) = UserNotificationListener::Current() else { return out };
        let mut status = listener.GetAccessStatus().unwrap_or(UserNotificationListenerAccessStatus::Denied);
        if status != UserNotificationListenerAccessStatus::Allowed && !self.asked_access {
            self.asked_access = true;
            if let Ok(op) = listener.RequestAccessAsync() {
                status = op.get().unwrap_or(status);
            }
        }
        if status != UserNotificationListenerAccessStatus::Allowed {
            return out;
        }
        let Ok(list) = listener.GetNotificationsAsync(NotificationKinds::Toast).and_then(|o| o.get()) else { return out };
        let Ok(generic) = KnownNotificationBindings::ToastGeneric() else { return out };
        // FILETIME 100 ns ticks; only toasts from the last 6 hours
        let now_ft = unsafe { windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime() };
        let now_ticks = ((now_ft.dwHighDateTime as i64) << 32) | now_ft.dwLowDateTime as i64;
        for n in list {
            let id = n.Id().unwrap_or(0);
            if !self.seen_toasts.insert(id) {
                continue;
            }
            if let Ok(t) = n.CreationTime() {
                if now_ticks - t.UniversalTime > 6 * 3600 * 10_000_000 {
                    continue;
                }
            }
            let Ok(info) = n.AppInfo() else { continue };
            let app_id = info.AppUserModelId().map(|s| s.to_string()).unwrap_or_default();
            let app_name = info.DisplayInfo().and_then(|d| d.DisplayName()).map(|s| s.to_string()).unwrap_or_default();
            let texts: Vec<String> = n
                .Notification()
                .and_then(|x| x.Visual())
                .and_then(|v| v.GetBinding(&generic).or_else(|_| v.Bindings().and_then(|b| b.GetAt(0))))
                .and_then(|b| b.GetTextElements())
                .map(|els| els.into_iter().filter_map(|t| t.Text().ok()).map(|t| t.to_string().trim().to_string()).filter(|t| !t.is_empty()).collect())
                .unwrap_or_default();
            // which app it is from: its own name, the site of a browser notification, or for
            // Phone Link the phone app named on the first line (never the message text)
            let mut texts = texts;
            let me = format!("{app_id} {app_name}").to_lowercase();
            let site = texts.last().filter(|t| texts.len() >= 2 && !t.contains(' ') && t.contains('.')).cloned();
            if site.is_some() {
                texts.pop();
            }
            let from = if PHONE_LINK.iter().any(|p| me.contains(p)) {
                texts.first().cloned().unwrap_or_default().to_lowercase()
            } else {
                format!("{me} {}", site.unwrap_or_default().to_lowercase())
            };
            if !CHAT_APPS.iter().any(|a| from.contains(a)) {
                continue;
            }
            let body: String = texts.join(": ").chars().take(300).collect();
            if body.is_empty() || secret(&body) {
                continue;
            }
            let app = if app_name.is_empty() { "Message".to_string() } else { app_name };
            out.push(format!("[{app}] {body}"));
        }
        if self.seen_toasts.len() > 5000 {
            self.seen_toasts.clear(); // ids are re-learnt (old ones are filtered by age)
        }
        out
    }
}

fn hash(s: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.to_lowercase().hash(&mut h);
    h.finish()
}

fn secret(l: &str) -> bool {
    let l = l.to_lowercase();
    SECRET_WORDS.iter().any(|w| l.contains(w))
}

/// a line with a plan in it: a hint word, a clock time (14:30, 8pm, 9h) or a date (18/12)
pub fn hinted(l: &str) -> bool {
    let l = l.to_lowercase();
    let words: Vec<&str> = l.split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '-')).filter(|w| !w.is_empty()).collect();
    // whole words ("book", not "bookmarks"); longer ones also with an ending ("meetings")
    let hit = HINTS.iter().any(|h| {
        if h.contains(' ') {
            l.contains(h)
        } else {
            words.iter().any(|w| *w == *h || (h.chars().count() >= 6 && w.starts_with(h)))
        }
    });
    if hit {
        return true;
    }
    let b = l.as_bytes();
    for i in 0..b.len() {
        if !b[i].is_ascii_digit() {
            continue;
        }
        let next = b.get(i + 1).copied().unwrap_or(b' ');
        let next2 = b.get(i + 2).copied().unwrap_or(b' ');
        if (next == b':' && next2.is_ascii_digit())
            || (next == b'/' && next2.is_ascii_digit())
            || l[i + 1..].starts_with("am")
            || l[i + 1..].starts_with("pm")
            || l[i + 1..].starts_with(" am")
            || l[i + 1..].starts_with(" pm")
        {
            return true;
        }
    }
    false
}

/// the new lines with a plan in them, with one line around each for context
fn interesting(lines: &[String], fresh: &[bool]) -> Vec<String> {
    let mut keep = vec![false; lines.len()];
    for i in 0..lines.len() {
        if fresh[i] && !secret(&lines[i]) && hinted(&lines[i]) {
            for j in i.saturating_sub(1)..=(i + 1).min(lines.len() - 1) {
                keep[j] = !secret(&lines[j]);
            }
        }
    }
    lines.iter().zip(keep).filter(|(_, k)| *k).map(|(l, _)| l.clone()).collect()
}

fn class_of(h: HWND) -> String {
    let mut b = [0u16; 80];
    let n = unsafe { GetClassNameW(h, &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

fn title_of(h: HWND) -> String {
    let mut b = [0u16; 256];
    let n = unsafe { GetWindowTextW(h, &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

/// a classic password box has the keyboard focus
unsafe fn password_focused(fg: HWND) -> bool {
    let tid = GetWindowThreadProcessId(fg, None);
    let mut gi = GUITHREADINFO { cbSize: std::mem::size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    if GetGUIThreadInfo(tid, &mut gi).is_err() || gi.hwndFocus.0.is_null() {
        return false;
    }
    let style = GetWindowLongW(gi.hwndFocus, GWL_STYLE) as u32;
    class_of(gi.hwndFocus).to_lowercase().contains("edit") && style & ES_PASSWORD as u32 != 0
}

/// The window covers its whole screen (a game, a video, a presentation): leave it alone.
pub fn fullscreen(h: HWND) -> bool {
    unsafe {
        if h.0.is_null() {
            return false;
        }
        let class = class_of(h);
        if matches!(class.as_str(), "Progman" | "WorkerW" | crate::snip::CLASS) {
            return false;
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as _, 4);
        if cloaked != 0 {
            return false;
        }
        let mut r = RECT::default();
        if GetWindowRect(h, &mut r).is_err() {
            return false;
        }
        let mon = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(mon, &mut mi).as_bool() {
            return false;
        }
        let m = mi.rcMonitor;
        r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom || between_bars(&r, &m) && has_bars(h, &m)
    }
}

/// A picture between two black bars: in the middle, as wide or as high as the screen, and most of it.
fn between_bars(w: &RECT, m: &RECT) -> bool {
    let (ww, wh, mw, mh) = (w.right - w.left, w.bottom - w.top, m.right - m.left, m.bottom - m.top);
    // (a game may be a pixel wider than the screen: GTA VI is 2561 on 2560)
    let inside = w.left >= m.left - 4 && w.top >= m.top - 4 && w.right <= m.right + 4 && w.bottom <= m.bottom + 4;
    let middle = ((w.left - m.left) - (m.right - w.right)).abs() <= 4 && ((w.top - m.top) - (m.bottom - w.bottom)).abs() <= 4;
    inside && middle && ((ww - mw).abs() <= 4 && wh * 10 >= mh * 6 || (wh - mh).abs() <= 4 && ww * 10 >= mw * 6)
}

/// Another window of the same program fills the screen behind it: the black bars around a game whose
/// picture has another shape than the screen (GTA VI does it like that).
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
        (!f.found).into()
    }
    let mut f = Find { front, pid: 0, m: *m, found: false };
    GetWindowThreadProcessId(front, Some(&mut f.pid));
    let _ = EnumWindows(Some(each), LPARAM(&mut f as *mut _ as isize));
    f.found
}

/// The window's pixels as seen on screen (BGRA), shrunk to what the text reader accepts.
unsafe fn grab(h: HWND) -> Option<(u32, u32, Vec<u8>)> {
    let mut r = RECT::default();
    if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, std::mem::size_of::<RECT>() as u32).is_err() {
        GetWindowRect(h, &mut r).ok()?;
    }
    // only the part on its screen
    let mon = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
    let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    if GetMonitorInfoW(mon, &mut mi).as_bool() {
        let m = mi.rcMonitor;
        r = RECT { left: r.left.max(m.left), top: r.top.max(m.top), right: r.right.min(m.right), bottom: r.bottom.min(m.bottom) };
    }
    let (w, hh) = (r.right - r.left, r.bottom - r.top);
    if w < 120 || hh < 60 {
        return None;
    }
    let max = windows::Media::Ocr::OcrEngine::MaxImageDimension().unwrap_or(2600) as f32;
    let k = (max / w as f32).min(max / hh as f32).min(1.0);
    let (dw, dh) = (((w as f32) * k) as i32, ((hh as f32) * k) as i32);
    let sdc = GetDC(None);
    let mdc = CreateCompatibleDC(Some(sdc));
    let bmp = CreateCompatibleBitmap(sdc, dw, dh);
    let old = SelectObject(mdc, bmp.into());
    let ok = if k < 1.0 {
        SetStretchBltMode(mdc, HALFTONE);
        StretchBlt(mdc, 0, 0, dw, dh, Some(sdc), r.left, r.top, w, hh, SRCCOPY).as_bool()
    } else {
        BitBlt(mdc, 0, 0, dw, dh, Some(sdc), r.left, r.top, SRCCOPY).is_ok()
    };
    let mut px = vec![0u8; (dw * dh * 4) as usize];
    let mut bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: dw,
            biHeight: -dh,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    SelectObject(mdc, old);
    let lines = GetDIBits(mdc, bmp, 0, dh as u32, Some(px.as_mut_ptr() as _), &mut bmi, DIB_RGB_COLORS);
    let _ = DeleteObject(bmp.into());
    let _ = DeleteDC(mdc);
    ReleaseDC(None, sdc);
    if !ok || lines == 0 {
        return None;
    }
    for a in px.iter_mut().skip(3).step_by(4) {
        *a = 255;
    }
    Some((dw as u32, dh as u32, px))
}

pub fn ocr(w: u32, h: u32, px: Vec<u8>) -> Option<String> {
    use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::DataWriter;
    let writer = DataWriter::new().ok()?;
    writer.WriteBytes(&px).ok()?;
    let buffer = writer.DetachBuffer().ok()?;
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(&buffer, BitmapPixelFormat::Bgra8, w as i32, h as i32).ok()?;
    let engine = OcrEngine::TryCreateFromUserProfileLanguages().ok()?;
    let result = engine.RecognizeAsync(&bitmap).ok()?.get().ok()?;
    let mut lines = Vec::new();
    for line in result.Lines().ok()? {
        if let Ok(t) = line.Text() {
            lines.push(t.to_string());
        }
    }
    Some(lines.join("\n"))
}

#[cfg(test)]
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
