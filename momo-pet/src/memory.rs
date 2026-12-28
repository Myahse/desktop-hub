//! "What I remember…": Momo's memory page (right-click menu). A small dark window like his
//! chat bubble: his notes (text, when, kind), where you can change a note's text or time,
//! mark it done (or not), delete it; and your recent talk with him, which you can clear.

use crate::notes;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{SetWindowTheme, DRAWITEMSTRUCT, ODS_SELECTED, ODT_LISTBOX};
use windows::Win32::UI::HiDpi::{GetDpiForSystem, GetDpiForWindow};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const BG: (u8, u8, u8) = (30, 27, 34);
const FIELD: (u8, u8, u8) = (44, 40, 50);
const FIELD_HOT: (u8, u8, u8) = (62, 56, 70);
const TEXT: (u8, u8, u8) = (236, 232, 240);
const DIM: (u8, u8, u8) = (160, 150, 170);
/// Momo's fur
const ACCENT: (u8, u8, u8) = (232, 120, 64);

const ID_LIST: i32 = 100;
const ID_SAVE: i32 = 101;
const ID_DONE: i32 = 102;
const ID_DELETE: i32 = 103;
const ID_CLEAR: i32 = 104;

/// set when "Clear chat" is pressed: the window thread clears the chat bubble's talk
pub static CLEAR_CHAT: AtomicBool = AtomicBool::new(false);

static BG_BRUSH: AtomicIsize = AtomicIsize::new(0);
static FIELD_BRUSH: AtomicIsize = AtomicIsize::new(0);
static BOLD: AtomicIsize = AtomicIsize::new(0);
static SMALL: AtomicIsize = AtomicIsize::new(0);

struct Ui {
    hwnd: HWND,
    list: HWND,
    text: HWND,
    when: HWND,
    talk: HWND,
    done_btn: HWND,
    /// note id for each list row
    ids: Vec<u64>,
    /// the note being edited
    sel: Option<u64>,
    /// a word under the buttons (saved / use YYYY-MM-DD HH:MM)
    status: String,
}

thread_local! {
    static UI: RefCell<Option<Ui>> = const { RefCell::new(None) };
}

fn rgb(c: (u8, u8, u8)) -> COLORREF {
    COLORREF(c.0 as u32 | (c.1 as u32) << 8 | (c.2 as u32) << 16)
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn text_of(h: HWND) -> String {
    let mut b = [0u16; 400];
    let n = unsafe { GetWindowTextW(h, &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

fn set_text(h: HWND, s: &str) {
    let t = wide(s);
    unsafe {
        let _ = SetWindowTextW(h, PCWSTR(t.as_ptr()));
    }
}

fn kind_word(k: &str) -> &'static str {
    match k {
        "event" => "event",
        "todo" => "to-do",
        "reminder" => "reminder",
        _ => "to remember",
    }
}

/// what you type in "When": "2026-12-19 18:00", "2026-12-19", or just "18:00" (today)
fn read_when(s: &str) -> Result<Option<String>, ()> {
    let s = s.trim();
    if s.is_empty() {
        return Ok(None);
    }
    if let Some(m) = notes::parse(s) {
        return Ok(Some(notes::fmt(m)));
    }
    let today = &notes::fmt(notes::now())[..10];
    let t = if s.len() == 4 { format!("0{s}") } else { s.to_string() };
    notes::parse(&format!("{today} {t}")).map(|m| Some(notes::fmt(m))).ok_or(())
}

/// fills the list (open notes first, soonest first, then the done ones) and the talk
fn refill(ui: &mut Ui) {
    let (rows, ids) = {
        let s = crate::brain::store();
        let mut v: Vec<&notes::Note> = s.notes.iter().collect();
        v.sort_by(|a, b| {
            a.done.cmp(&b.done).then_with(|| match (&a.due, &b.due) {
                (Some(x), Some(y)) => x.cmp(y),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                _ => b.id.cmp(&a.id),
            })
        });
        let rows: Vec<String> = v
            .iter()
            .map(|n| {
                let mark = if n.done { "\u{2713}" } else { "\u{25CB}" };
                let when = n.due.as_deref().map(|d| format!("  \u{2014}  {}", notes::nice(d))).unwrap_or_default() + &n.every.as_deref().map(|e| format!(", {}", notes::often(e, false))).unwrap_or_default();
                format!("{mark}  {}{when}   \u{00B7} {}", n.text, kind_word(&n.kind))
            })
            .collect();
        (rows, v.iter().map(|n| n.id).collect::<Vec<_>>())
    };
    unsafe {
        SendMessageW(ui.list, LB_RESETCONTENT, None, None);
        if rows.is_empty() {
            let t = wide("Nothing yet. Ask me to remember something!");
            SendMessageW(ui.list, LB_ADDSTRING, None, Some(LPARAM(t.as_ptr() as isize)));
        }
        for r in &rows {
            let t = wide(r);
            SendMessageW(ui.list, LB_ADDSTRING, None, Some(LPARAM(t.as_ptr() as isize)));
        }
    }
    ui.ids = ids;
    // keep the note being edited selected
    if let Some(i) = ui.sel.and_then(|id| ui.ids.iter().position(|x| *x == id)) {
        unsafe {
            SendMessageW(ui.list, LB_SETCURSEL, Some(WPARAM(i)), None);
        }
    } else {
        ui.sel = None;
        set_text(ui.text, "");
        set_text(ui.when, "");
    }
    update_done_label(ui);
    // the talk
    let talk: Vec<String> = crate::chat::load_history()
        .iter()
        .rev()
        .take(20)
        .rev()
        .map(|(r, t)| format!("{}  {}", if r == "user" { "You:" } else { "Momo:" }, t.replace("\r\n", "\n").replace('\n', "\r\n")))
        .collect();
    let talk = if talk.is_empty() { "(no talk yet)".to_string() } else { talk.join("\r\n\r\n") };
    set_text(ui.talk, &talk);
    let n = talk.encode_utf16().count();
    unsafe {
        SendMessageW(ui.talk, 0x00B1 /* EM_SETSEL */, Some(WPARAM(n)), Some(LPARAM(n as isize)));
        SendMessageW(ui.talk, 0x00B7 /* EM_SCROLLCARET */, None, None);
    }
}

fn update_done_label(ui: &Ui) {
    let done = ui.sel.is_some_and(|id| crate::brain::store().notes.iter().any(|n| n.id == id && n.done));
    set_text(ui.done_btn, if done { "Not done" } else { "Done" });
}

fn status(ui: &mut Ui, s: &str) {
    ui.status = s.to_string();
    unsafe {
        let _ = InvalidateRect(Some(ui.hwnd), None, true);
    }
}

fn on_command(id: i32, code: u32) {
    UI.with(|cell| {
        // setting a field's text sends a change note back here: ignore it while busy
        let Ok(mut b) = cell.try_borrow_mut() else { return };
        let Some(ui) = b.as_mut() else { return };
        match id {
            ID_LIST if code == LBN_SELCHANGE => {
                let i = unsafe { SendMessageW(ui.list, LB_GETCURSEL, None, None) }.0;
                ui.sel = usize::try_from(i).ok().and_then(|i| ui.ids.get(i)).copied();
                let note = ui.sel.and_then(|id| crate::brain::store().notes.iter().find(|n| n.id == id).cloned());
                if let Some(n) = note {
                    set_text(ui.text, &n.text);
                    set_text(ui.when, n.due.as_deref().unwrap_or(""));
                }
                update_done_label(ui);
                status(ui, "");
            }
            ID_SAVE => {
                let Some(id) = ui.sel else {
                    // nothing selected: a new note of your own
                    let t = text_of(ui.text);
                    match read_when(&text_of(ui.when)) {
                        Ok(due) if !t.trim().is_empty() => {
                            let kind = if due.is_some() { "reminder" } else { "remember" };
                            let added = crate::brain::store().add(&t, kind, due, "you");
                            ui.sel = added.map(|n| n.id);
                            refill(ui);
                            status(ui, if ui.sel.is_some() { "Added" } else { "I already have that" });
                        }
                        Ok(_) => status(ui, "Write a note first"),
                        Err(_) => status(ui, "When: YYYY-MM-DD HH:MM"),
                    }
                    return;
                };
                match read_when(&text_of(ui.when)) {
                    Ok(due) => {
                        crate::brain::store().edit(id, &text_of(ui.text), due);
                        refill(ui);
                        let n = crate::brain::store().notes.iter().find(|n| n.id == id).cloned();
                        if let Some(n) = n {
                            set_text(ui.text, &n.text);
                            set_text(ui.when, n.due.as_deref().unwrap_or(""));
                        }
                        status(ui, "Saved");
                    }
                    Err(_) => {
                        status(ui, "When: YYYY-MM-DD HH:MM");
                    }
                }
            }
            ID_DONE => {
                if let Some(id) = ui.sel {
                    let done = crate::brain::store().notes.iter().any(|n| n.id == id && n.done);
                    crate::brain::store().set_done(id, !done);
                    refill(ui);
                    status(ui, if done { "Back on the list" } else { "Done \u{2713}" });
                }
            }
            ID_DELETE => {
                if let Some(id) = ui.sel.take() {
                    crate::brain::store().delete(id);
                    refill(ui);
                    status(ui, "Deleted");
                }
            }
            ID_CLEAR => {
                CLEAR_CHAT.store(true, Ordering::Relaxed);
                set_text(ui.talk, "(no talk yet)");
                status(ui, "Chat cleared");
            }
            _ => {}
        }
    });
}

/// one note in the list: his colours, the picked one in a warm tint, done ones dimmed
unsafe fn draw_row(di: &DRAWITEMSTRUCT) {
    let selected = (di.itemState.0 & ODS_SELECTED.0) != 0;
    let bg = if selected && di.itemID != u32::MAX { (88, 52, 42) } else { FIELD };
    let b = CreateSolidBrush(rgb(bg));
    FillRect(di.hDC, &di.rcItem, b);
    let _ = DeleteObject(b.into());
    if di.itemID == u32::MAX {
        return;
    }
    let len = SendMessageW(di.hwndItem, LB_GETTEXTLEN, Some(WPARAM(di.itemID as usize)), None).0;
    if len <= 0 {
        return;
    }
    let mut buf = vec![0u16; len as usize + 1];
    SendMessageW(di.hwndItem, LB_GETTEXT, Some(WPARAM(di.itemID as usize)), Some(LPARAM(buf.as_mut_ptr() as isize)));
    buf.truncate(len as usize);
    let done = buf.first() == Some(&0x2713);
    SetBkMode(di.hDC, TRANSPARENT);
    SetTextColor(di.hDC, rgb(if done { DIM } else { TEXT }));
    let dpi = GetDpiForWindow(di.hwndItem) as i32;
    let mut r = di.rcItem;
    r.left += 8 * dpi / 96;
    r.right -= 6 * dpi / 96;
    DrawTextW(di.hDC, &mut buf, &mut r, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX);
}

unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            let dc = HDC(wp.0 as _);
            SetTextColor(dc, rgb(TEXT));
            SetBkColor(dc, rgb(FIELD));
            LRESULT(FIELD_BRUSH.load(Ordering::Relaxed))
        }
        WM_CTLCOLORSTATIC => {
            let dc = HDC(wp.0 as _);
            SetTextColor(dc, rgb(TEXT));
            SetBkColor(dc, rgb(BG));
            LRESULT(BG_BRUSH.load(Ordering::Relaxed))
        }
        WM_ERASEBKGND => {
            let mut r = RECT::default();
            let _ = GetClientRect(hwnd, &mut r);
            FillRect(HDC(wp.0 as _), &r, HBRUSH(BG_BRUSH.load(Ordering::Relaxed) as _));
            LRESULT(1)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            let dpi = GetDpiForWindow(hwnd) as i32;
            let s = |v: i32| v * dpi / 96;
            let mut r = RECT::default();
            let _ = GetClientRect(hwnd, &mut r);
            SetBkMode(dc, TRANSPARENT);
            let label = |text: &str, y: i32, color: (u8, u8, u8), font: isize, right: bool| {
                if text.is_empty() {
                    return; // DrawTextW and an empty string do not mix
                }
                let old = SelectObject(dc, HGDIOBJ(font as _));
                SetTextColor(dc, rgb(color));
                let mut t: Vec<u16> = text.encode_utf16().collect();
                let mut tr = RECT { left: s(14), top: s(y), right: r.right - s(14), bottom: s(y + 20) };
                DrawTextW(dc, &mut t, &mut tr, (if right { DT_RIGHT } else { DT_LEFT }) | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
                SelectObject(dc, old);
            };
            let (bold, small) = (BOLD.load(Ordering::Relaxed), SMALL.load(Ordering::Relaxed));
            label("What I remember", 10, ACCENT, bold, false);
            label("drag here to move \u{00B7} Esc to close", 10, DIM, small, true);
            label("Notes \u{2014} pick one to change it, or write a new one below", 38, DIM, small, false);
            label("Note", 262, DIM, small, false);
            label("When (YYYY-MM-DD HH:MM, or empty)", 316, DIM, small, false);
            let st = UI.with(|c| c.try_borrow().ok().and_then(|u| u.as_ref().map(|u| u.status.clone()))).unwrap_or_default();
            label(&st, 316, ACCENT, small, true);
            label("Our recent talk", 386, DIM, small, false);
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_DRAWITEM => {
            let di = &*(lp.0 as *const DRAWITEMSTRUCT);
            if di.CtlType == ODT_LISTBOX {
                draw_row(di);
                return LRESULT(1);
            }
            // the buttons: rounded, in his colours
            let pressed = (di.itemState.0 & ODS_SELECTED.0) != 0;
            let primary = di.CtlID as i32 == ID_SAVE;
            let fill = if primary { ACCENT } else if pressed { FIELD_HOT } else { FIELD };
            let fill = if primary && pressed { (200, 100, 52) } else { fill };
            let brush = CreateSolidBrush(rgb(BG));
            FillRect(di.hDC, &di.rcItem, brush);
            let _ = DeleteObject(brush.into());
            let b = CreateSolidBrush(rgb(fill));
            let p = CreatePen(PS_SOLID, 1, rgb(fill));
            let ob = SelectObject(di.hDC, b.into());
            let op = SelectObject(di.hDC, p.into());
            let rr = di.rcItem;
            let rad = (rr.bottom - rr.top) / 2;
            let _ = RoundRect(di.hDC, rr.left, rr.top, rr.right, rr.bottom, rad, rad);
            SelectObject(di.hDC, ob);
            SelectObject(di.hDC, op);
            let _ = DeleteObject(b.into());
            let _ = DeleteObject(p.into());
            SetBkMode(di.hDC, TRANSPARENT);
            SetTextColor(di.hDC, rgb(if primary { (255, 255, 255) } else { TEXT }));
            let mut t: Vec<u16> = text_of(di.hwndItem).encode_utf16().collect();
            let mut r = di.rcItem;
            DrawTextW(di.hDC, &mut t, &mut r, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
            LRESULT(1)
        }
        WM_MEASUREITEM => {
            let mi = &mut *(lp.0 as *mut windows::Win32::UI::Controls::MEASUREITEMSTRUCT);
            mi.itemHeight = (26 * GetDpiForWindow(hwnd)) / 96;
            LRESULT(1)
        }
        WM_COMMAND => {
            on_command((wp.0 & 0xffff) as i32, ((wp.0 >> 16) & 0xffff) as u32);
            LRESULT(0)
        }
        WM_NCHITTEST => {
            // the title strip moves the window
            let r = DefWindowProcW(hwnd, msg, wp, lp);
            if r.0 == HTCLIENT as isize {
                let y = (lp.0 >> 16) as i16 as i32;
                let mut wr = RECT::default();
                let _ = GetWindowRect(hwnd, &mut wr);
                let dpi = GetDpiForWindow(hwnd) as i32;
                if y - wr.top < 32 * dpi / 96 {
                    return LRESULT(HTCAPTION as isize);
                }
            }
            r
        }
        WM_CLOSE => {
            let _ = ShowWindow(hwnd, SW_HIDE);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

pub struct Memory {
    pub hwnd: HWND,
}

impl Memory {
    pub fn new() -> Memory {
        unsafe {
            BG_BRUSH.store(CreateSolidBrush(rgb(BG)).0 as isize, Ordering::Relaxed);
            FIELD_BRUSH.store(CreateSolidBrush(rgb(FIELD)).0 as isize, Ordering::Relaxed);
            let hinst: HINSTANCE = GetModuleHandleW(None).unwrap().into();
            let class = w!("MomoMemory");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(proc_),
                hInstance: hinst,
                lpszClassName: class,
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                ..Default::default()
            };
            RegisterClassW(&wc);
            let dpi = GetDpiForSystem() as i32;
            let s = |v: i32| v * dpi / 96;
            let (ww, wh) = (s(480), s(580));
            let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW, class, w!("What Momo remembers"), WS_POPUP | WS_CLIPCHILDREN, 0, 0, ww, wh, None, None, Some(hinst), None).unwrap();
            let round = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as _, 4);
            let border = rgb(ACCENT);
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, &border as *const _ as _, 4);
            let dark: i32 = 1;
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as _, 4);
            let font = |px: i32, weight: i32| {
                CreateFontW(-s(px), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, DEFAULT_PITCH.0 as u32, w!("Segoe UI"))
            };
            let body = font(14, 400);
            BOLD.store(font(14, 700).0 as isize, Ordering::Relaxed);
            SMALL.store(font(12, 400).0 as isize, Ordering::Relaxed);
            let child = |class: PCWSTR, style: u32, x: i32, y: i32, w: i32, h: i32, id: i32| {
                let c = CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    class,
                    w!(""),
                    WS_CHILD | WS_VISIBLE | WINDOW_STYLE(style),
                    s(x),
                    s(y),
                    s(w),
                    s(h),
                    Some(hwnd),
                    Some(HMENU(id as isize as _)),
                    Some(hinst),
                    None,
                )
                .unwrap();
                SendMessageW(c, WM_SETFONT, Some(WPARAM(body.0 as usize)), Some(LPARAM(1)));
                c
            };
            let list = child(w!("LISTBOX"), (LBS_NOTIFY | LBS_NOINTEGRALHEIGHT | LBS_OWNERDRAWFIXED | LBS_HASSTRINGS) as u32 | WS_VSCROLL.0 | WS_TABSTOP.0, 14, 60, 452, 196, ID_LIST);
            SendMessageW(list, LB_SETITEMHEIGHT, Some(WPARAM(0)), Some(LPARAM(s(24) as isize)));
            let text = child(w!("EDIT"), ES_AUTOHSCROLL as u32 | WS_TABSTOP.0, 14, 282, 452, 28, 0);
            let when = child(w!("EDIT"), ES_AUTOHSCROLL as u32 | WS_TABSTOP.0, 14, 336, 170, 28, 0);
            let btn = (BS_OWNERDRAW as u32) | WS_TABSTOP.0;
            let save = child(w!("BUTTON"), btn, 196, 336, 84, 28, ID_SAVE);
            let done_btn = child(w!("BUTTON"), btn, 288, 336, 84, 28, ID_DONE);
            let del = child(w!("BUTTON"), btn, 380, 336, 86, 28, ID_DELETE);
            let clear = child(w!("BUTTON"), btn, 366, 382, 100, 26, ID_CLEAR);
            let talk = child(w!("EDIT"), (ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL) as u32 | WS_VSCROLL.0, 14, 414, 452, 152, 0);
            set_text(save, "Save");
            set_text(done_btn, "Done");
            set_text(del, "Delete");
            set_text(clear, "Clear chat");
            for h in [list, talk] {
                let _ = SetWindowTheme(h, w!("DarkMode_Explorer"), PCWSTR::null());
            }
            for h in [text, when] {
                SendMessageW(h, 0x00D3 /* EM_SETMARGINS */, Some(WPARAM(3)), Some(LPARAM(((s(6) << 16) | s(6)) as isize)));
            }
            UI.with(|c| *c.borrow_mut() = Some(Ui { hwnd, list, text, when, talk, done_btn, ids: Vec::new(), sel: None, status: String::new() }));
            Memory { hwnd }
        }
    }

    pub fn is_open(&self) -> bool {
        unsafe { IsWindowVisible(self.hwnd).as_bool() }
    }

    /// opens the page in the middle of Momo's screen, filled afresh
    pub fn show(&mut self, near: (f32, f32)) {
        UI.with(|c| {
            if let Some(ui) = c.borrow_mut().as_mut() {
                ui.sel = None;
                ui.status.clear();
                refill(ui);
            }
        });
        unsafe {
            let mon = MonitorFromPoint(POINT { x: near.0 as i32, y: near.1.max(0.0) as i32 }, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(mon, &mut mi);
            let wa = mi.rcWork;
            let mut r = RECT::default();
            let _ = GetWindowRect(self.hwnd, &mut r);
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            let x = (wa.left + wa.right - w) / 2;
            let y = (wa.top + wa.bottom - h) / 2;
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, 0, 0, SWP_NOSIZE);
            let _ = ShowWindow(self.hwnd, SW_SHOW);
            let _ = SetForegroundWindow(self.hwnd);
        }
    }

    /// his notes or the talk changed elsewhere: show them again (only while open)
    pub fn refresh(&mut self) {
        if !self.is_open() {
            return;
        }
        UI.with(|c| {
            if let Some(ui) = c.borrow_mut().as_mut() {
                refill(ui);
            }
        });
    }

    /// Esc closes the page; Enter in a field saves. True: the key was used.
    pub fn key(&mut self, msg: &MSG) -> bool {
        if msg.message != WM_KEYDOWN || !self.is_open() {
            return false;
        }
        let ours = msg.hwnd == self.hwnd || unsafe { IsChild(self.hwnd, msg.hwnd).as_bool() };
        if !ours {
            return false;
        }
        match VIRTUAL_KEY(msg.wParam.0 as u16) {
            VK_ESCAPE => {
                unsafe {
                    let _ = ShowWindow(self.hwnd, SW_HIDE);
                }
                true
            }
            VK_RETURN => {
                let is_field = UI.with(|c| c.borrow().as_ref().is_some_and(|u| msg.hwnd == u.text || msg.hwnd == u.when));
                if is_field {
                    on_command(ID_SAVE, 0);
                }
                is_field
            }
            VK_TAB => unsafe { IsDialogMessageW(self.hwnd, msg).as_bool() },
            _ => false,
        }
    }
}
