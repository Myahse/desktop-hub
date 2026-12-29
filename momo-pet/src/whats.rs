//! "Tell Sam I'm late": he finds Sam in your own WhatsApp, shows you the message, and sends it only
//! after your yes. He reads nothing but the names his search finds: no chat, no message.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::channel;
use std::sync::Arc;
use std::time::{Duration, Instant};

use windows::core::{Interface, BSTR, BOOL};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::hands::plain;
use crate::tasks::Heard;

/// longer than this is no quick message
const LETTERS: usize = 1000;

#[derive(Clone, Debug, PartialEq)]
pub struct Order {
    /// as you said it: "sam", "my mom"
    to: String,
    /// "" when you didn't say what
    what: String,
    /// where the name ends was plain ("tell Sam Smith that ...")
    sharp: bool,
}

/// What he waits for.
#[derive(Clone, Debug, PartialEq)]
pub enum Draft {
    /// who of these did you mean?
    Which(Vec<String>, String),
    /// what shall he write to them?
    What(String),
    /// shall he send that? (the last number: how much he had said by then)
    Sure(String, String, u64),
}

/// How many things he has said: a yes counts only right after his question.
pub static SAID: AtomicU64 = AtomicU64::new(0);

fn t(fr: bool, en: String, f: String) -> String {
    if fr { f } else { en }
}

fn testing() -> bool {
    std::env::var_os("MOMO_HOME").is_some()
}

// ---- what you said

/// Nobody's name: "tell me", "text files", "message in a bottle".
fn nobody(w: &str) -> bool {
    matches!(
        w,
        "" | "me" | "us" | "them" | "him" | "her" | "it" | "you" | "your" | "yourself" | "everyone" | "everybody" | "someone" | "somebody" | "people" | "the" | "a" | "an" | "another" | "some" | "any" | "that" | "this"
            | "these" | "those" | "what" | "when" | "where" | "why" | "how" | "if" | "which" | "who" | "story" | "stories" | "joke" | "jokes" | "time" | "about" | "again" | "more" | "to" | "in" | "on" | "from" | "for" | "of"
            | "with" | "and" | "is" | "size" | "file" | "files" | "editor" | "box" | "message" | "messages" | "momo" | "windows" | "spotify" | "steam" | "chrome" | "claude" | "i" | "moi" | "nous" | "lui" | "leur" | "toi" | "vous"
            | "tout" | "tous" | "quelqu" | "personne" | "le" | "la" | "les" | "un" | "une" | "des" | "ce" | "ca" | "cette" | "quoi" | "comment" | "pourquoi" | "bonjour" | "dans" | "sur" | "pour" | "avec" | "voir" | "word" | "notepad"
    )
}

/// The words of `s`, each with where it starts and ends.
fn words(s: &str) -> Vec<(usize, usize, String)> {
    let mut v = vec![];
    let mut from = None;
    for (i, c) in s.char_indices().chain([(s.len(), ' ')]) {
        match (c.is_whitespace(), from) {
            (false, None) => from = Some(i),
            (true, Some(a)) => {
                v.push((a, i, plain(&s[a..i])));
                from = None;
            }
            _ => {}
        }
    }
    v
}

/// "tell Sam (that) I'm late", "send a message to Sam: ...", "dis à Sam que je suis en retard".
pub fn read(text: &str) -> Option<Order> {
    let text = text.trim();
    let w = words(text);
    let is = |i: usize, s: &str| w.get(i).is_some_and(|x| x.2 == s);
    let any = |i: usize, s: &[&str]| w.get(i).is_some_and(|x| s.contains(&x.2.as_str()));
    let mut i = 0;
    // "hey momo, can you please ..."
    loop {
        if any(i, &["hey", "momo", "please", "ok", "okay", "stp", "salut", "and"]) {
            i += 1;
        } else if any(i, &["can", "could", "will", "would"]) && is(i + 1, "you") || is(i, "tu") && is(i + 1, "peux") || is(i, "peux") && is(i + 1, "tu") {
            i += 2;
        } else if any(i, &["peux tu", "pourrais tu"]) {
            i += 1;
        } else {
            break;
        }
    }
    let on_it = |i: usize| (any(i, &["on", "sur", "with", "via", "par"]) && any(i + 1, &["whatsapp", "whats"])).then(|| if is(i + 1, "whats") && is(i + 2, "app") { 3 } else { 2 });
    // the verb, up to the name; `long`: he was plainly asked for a message, so the content may be missing
    let mut long = false;
    let message = |i: usize| -> Option<usize> {
        let mut j = i;
        if any(j, &["a", "an", "un", "the", "this", "le", "ce"]) {
            j += 1;
        }
        if any(j, &["whatsapp", "quick", "petit"]) {
            j += 1;
        }
        any(j, &["message", "msg", "text", "whatsapp", "texto"]).then_some(j + 1).or((j > i && w.get(j - 1).is_some_and(|x| x.2 == "whatsapp")).then_some(j))
    };
    let to = &["to", "a", "au"][..];
    if any(i, &["send", "write", "envoie", "envoyer", "envoies", "ecris", "ecrire"]) {
        let fr = !any(i, &["send", "write"]);
        i += 1;
        if let Some(mut j) = message(i) {
            if let Some(n) = on_it(j) {
                j += n;
            }
            if !any(j, to) {
                return None;
            }
            i = j + 1;
            long = true;
        } else if any(i, to) && (fr || !is(i, "a")) {
            // "write to Sam ...", "écris à Sam ..."
            i += 1;
        } else {
            // "send Sam a message saying ..."
            let end = (i + 1..(i + 4).min(w.len())).find(|k| message(*k).is_some() && any(*k, &["a", "un", "whatsapp", "message"]))?;
            let name = &text[w[i].0..w[end - 1].1];
            if nobody(&w[i].2) {
                return None;
            }
            let mut j = message(end)?;
            if let Some(n) = on_it(j) {
                j += n;
            }
            let what = rest(text, &w, j);
            return Some(Order { to: trim(name), what, sharp: true });
        }
    } else if any(i, &["message", "whatsapp", "text"]) {
        i += 1;
        if any(i, &["to"]) {
            i += 1;
        }
    } else if is(i, "tell") {
        i += 1;
    } else if any(i, &["dis", "dire"]) {
        i += 1;
        if !any(i, to) {
            return None;
        }
        i += 1;
    } else if any(i, &["previens", "prevenir"]) {
        i += 1;
    } else {
        return None;
    }
    // ("my mom": in WhatsApp she is "Mom")
    if any(i, &["my", "mon", "ma"]) {
        i += 1;
    }
    if w.get(i).is_none_or(|x| nobody(x.2.split(' ').next().unwrap_or("")) || x.2.trim().is_empty()) {
        return None;
    }
    // (a letter to somebody by mail is something else)
    if w.iter().any(|x| matches!(x.2.as_str(), "email" | "mail" | "gmail" | "e mail")) && w.iter().position(|x| matches!(x.2.as_str(), "email" | "mail" | "gmail" | "e mail")).is_some_and(|p| p <= i + 3) {
        return None;
    }
    // where the name ends: at a comma, "that", "on WhatsApp"...; else after its first word (the
    // contacts tell whether the next ones belong to it)
    for k in i..(i + 5).min(w.len()) {
        if k > i {
            if let Some(n) = on_it(k) {
                return Some(Order { to: trim(&text[w[i].0..w[k - 1].1]), what: rest(text, &w, k + n), sharp: true });
            }
            if any(k, &["that", "que", "saying", "to", "de"]) || w[k].2.starts_with("qu ") {
                // ("tell Sam to call me": he is not asked to do that himself)
                return Some(Order { to: trim(&text[w[i].0..w[k - 1].1]), what: rest(text, &w, k), sharp: true });
            }
        }
        if text[w[k].0..w[k].1].ends_with([',', ':']) {
            return Some(Order { to: trim(&text[w[i].0..w[k].1]), what: rest(text, &w, k + 1), sharp: true });
        }
    }
    let what = rest(text, &w, i + 1);
    if what.is_empty() && !long {
        return None;
    }
    if long && w.len() <= i + 3 && what.chars().next().is_some_and(char::is_uppercase) && !what.starts_with("I ") && !what.starts_with("I'") {
        // "send a message to Sam Smith"
        return Some(Order { to: trim(&text[w[i].0..]), what: String::new(), sharp: true });
    }
    Some(Order { to: trim(&text[w[i].0..w[i].1]), what, sharp: false })
}

fn trim(s: &str) -> String {
    s.trim_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ':' | '"' | '\u{ab}' | '\u{bb}' | '\u{201c}' | '\u{201d}')).to_string()
}

/// What to write: from this word on, without "that", as a sentence.
fn rest(text: &str, w: &[(usize, usize, String)], mut k: usize) -> String {
    let Some(x) = w.get(k) else { return String::new() };
    let mut from = x.0;
    if matches!(x.2.as_str(), "that" | "saying" | "que" | "to" | "de" | "disant") && w.len() > k + 1 {
        k += 1;
        from = w[k].0;
        if matches!(x.2.as_str(), "saying" | "disant") && matches!(w[k].2.as_str(), "that" | "que") && w.len() > k + 1 {
            from = w[k + 1].0;
        }
    } else if x.2.starts_with("qu ") {
        from += text[x.0..].find(['\'', '\u{2019}']).map(|p| p + text[x.0 + p..].chars().next().map_or(1, char::len_utf8)).unwrap_or(0);
    }
    tidy(&text[from..])
}

/// One line (a new line would send it), no quotes around it, a capital first.
fn tidy(s: &str) -> String {
    let s: String = s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let s = s.trim_start_matches([':', ',', ' ']);
    let s = match (s.chars().next(), s.chars().last()) {
        (Some('"'), Some('"')) | (Some('\u{201c}'), Some('\u{201d}')) | (Some('\u{ab}'), Some('\u{bb}')) if s.chars().count() > 2 => s.trim_matches(['"', '\u{201c}', '\u{201d}', '\u{ab}', '\u{bb}', ' ']),
        _ => s,
    };
    let mut c = s.chars();
    // (an address stays as it is)
    match c.next() {
        Some(f) if !s.starts_with("http") && !s.starts_with("www") => f.to_uppercase().collect::<String>() + c.as_str(),
        _ => s.to_string(),
    }
}

// ---- who is it?

fn parts(s: &str) -> Vec<String> {
    plain(s).split_whitespace().map(String::from).collect()
}

/// The contacts that `to` names, and what is left to write: in "tell sam smith i'm late" the
/// contacts know that Smith belongs to the name.
fn meant(o: &Order, names: &[String]) -> (Vec<String>, String) {
    let to = parts(&o.to);
    let more = words(&o.what);
    let mut best: Vec<String> = vec![];
    let mut most = 0;
    for n in names {
        let p = parts(n);
        let Some(at) = (0..p.len()).find(|a| p[*a..].starts_with(&to)) else { continue };
        let k = if o.sharp { 0 } else { p[at + to.len()..].iter().zip(&more).take_while(|(a, b)| **a == b.2).count() };
        // (not the whole message)
        let k = if k < more.len() { k } else { 0 };
        if k > most {
            best.clear();
            most = k;
        }
        if k == most {
            best.push(n.clone());
        }
    }
    // the very name you said
    if most == 0 {
        let exact: Vec<String> = best.iter().filter(|n| parts(n) == to).cloned().collect();
        if !exact.is_empty() {
            best = exact;
        }
    }
    let what = if most > 0 { tidy(&o.what[more[most].0..]) } else { o.what.clone() };
    (best, what)
}

/// The name in a row of the list: "Sam Smith 10:42 AM", "Sam Smith Yesterday".
fn undated(s: &str) -> String {
    let mut w: Vec<&str> = s.split_whitespace().collect();
    let digits = |x: &str| x.chars().any(|c| c.is_ascii_digit()) && x.chars().all(|c| c.is_ascii_digit() || matches!(c, ':' | '/' | '.' | '-'));
    if w.len() > 1 {
        let last = plain(w[w.len() - 1]);
        if matches!(last.trim(), "am" | "pm" | "a m" | "p m") && w.len() > 2 && w[w.len() - 2].contains(':') {
            w.truncate(w.len() - 2);
        } else if digits(w[w.len() - 1]) && w[w.len() - 1].contains([':', '/', '.', '-'])
            || matches!(last.trim(), "today" | "yesterday" | "monday" | "tuesday" | "wednesday" | "thursday" | "friday" | "saturday" | "sunday" | "hier" | "lundi" | "mardi" | "mercredi" | "jeudi" | "vendredi" | "samedi" | "dimanche")
        {
            w.pop();
        }
    }
    w.join(" ")
}

/// Is that the box of this chat? ("Type a message to Sam Smith")
fn box_of(label: &str, name: &str) -> bool {
    let (l, n) = (parts(label), parts(name));
    if !n.is_empty() && l.len() > n.len() && l.ends_with(&n) {
        return true;
    }
    // your own chat: "Name @you (You)", and its box says "... @you"
    name.ends_with("(You)") && label.split_whitespace().last().is_some_and(|w| w.starts_with('@') && w.len() > 2 && name.contains(&format!("{w} (You)")))
}

/// The same words? (its box gives pictures of faces back as something else)
fn same(a: &str, b: &str) -> bool {
    let n = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    n(a) == n(b) && !a.trim().is_empty()
}

// ---- in its window

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum No {
    /// not on this PC, or it didn't open
    App,
    /// its window is not as he knows it
    Lost,
    /// something of yours is already written there
    Yours,
    /// written, but he can't tell whether it left
    Unsure,
}

unsafe extern "system" fn each(h: HWND, out: LPARAM) -> BOOL {
    if IsWindowVisible(h).as_bool() && crate::pc::exe(h).to_lowercase().starts_with("whatsapp") && GetWindowTextLengthW(h) > 0 {
        *(out.0 as *mut Option<HWND>) = Some(h);
        return false.into();
    }
    true.into()
}

unsafe fn window() -> Option<HWND> {
    let mut found: Option<HWND> = None;
    let _ = EnumWindows(Some(each), LPARAM(&mut found as *mut _ as isize));
    found
}

unsafe extern "system" fn web(h: HWND, out: LPARAM) -> BOOL {
    let mut c = [0u16; 64];
    let n = GetClassNameW(h, &mut c) as usize;
    if String::from_utf16_lossy(&c[..n]).starts_with("Chrome_WidgetWin") {
        *(out.0 as *mut Option<HWND>) = Some(h);
        return false.into();
    }
    true.into()
}

fn name(e: &IUIAutomationElement) -> String {
    unsafe { e.CurrentName() }.map(|s| s.to_string()).unwrap_or_default()
}

pub fn trace(s: &str) {
    if std::env::var_os("MOMO_DEBUG").is_some() {
        eprintln!("[momo] sends: {s}");
    }
}

fn pause(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

/// This window in front, with the keyboard.
pub unsafe fn to_front(h: HWND) {
    use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    let _ = SetForegroundWindow(h);
    let now = GetForegroundWindow();
    if now != h {
        // (Windows lets only the one in front give it away)
        let (me, it) = (GetCurrentThreadId(), GetWindowThreadProcessId(now, None));
        if AttachThreadInput(me, it, true).as_bool() {
            let _ = BringWindowToTop(h);
            let _ = SetForegroundWindow(h);
            let _ = AttachThreadInput(me, it, false);
        }
    }
}

/// WhatsApp, for as long as he needs it; then as it was (small, or behind your windows).
struct App {
    ui: IUIAutomation,
    h: HWND,
    root: IUIAutomationElement,
    front: HWND,
    small: bool,
}

impl Drop for App {
    fn drop(&mut self) {
        unsafe {
            if let Some(f) = self.boxes().first().filter(|_| self.boxes().len() > 1) {
                if value(f).is_some_and(|v| !v.trim().is_empty()) {
                    set(f, "");
                }
            }
            self.back();
            if self.small {
                let _ = ShowWindow(self.h, SW_SHOWMINNOACTIVE);
            }
        }
    }
}

unsafe fn pattern<T: Interface>(e: &IUIAutomationElement, id: UIA_PATTERN_ID) -> Option<T> {
    e.GetCurrentPattern(id).ok()?.cast().ok()
}

unsafe fn value(e: &IUIAutomationElement) -> Option<String> {
    pattern::<IUIAutomationValuePattern>(e, UIA_ValuePatternId)?.CurrentValue().ok().map(|s| s.to_string())
}

unsafe fn set(e: &IUIAutomationElement, s: &str) -> bool {
    pattern::<IUIAutomationValuePattern>(e, UIA_ValuePatternId).is_some_and(|v| v.SetValue(&BSTR::from(s)).is_ok())
}

impl App {
    unsafe fn open() -> Result<App, No> {
        let front = GetForegroundWindow();
        let ui: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).map_err(|_| No::Lost)?;
        let mut h = window();
        if h.is_none() {
            // not open: Windows opens it
            let r = windows::Win32::UI::Shell::ShellExecuteW(None, windows::core::w!("open"), windows::core::w!("whatsapp:"), None, None, SW_SHOWMINNOACTIVE);
            if r.0 as isize <= 32 {
                return Err(No::App);
            }
            for _ in 0..40 {
                pause(500);
                h = window();
                if h.is_some() {
                    break;
                }
            }
        }
        let h = h.ok_or(No::App)?;
        let small = IsIconic(h).as_bool();
        if small {
            // open, but behind everything
            let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
            let _ = SetWindowPos(h, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
        let win = ui.ElementFromHandle(h).map_err(|_| No::Lost)?;
        let c = ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &windows::Win32::System::Variant::VARIANT::from(UIA_DocumentControlTypeId.0)).map_err(|_| No::Lost)?;
        // (it builds what he looks at only once somebody looks)
        for _ in 0..30 {
            if let Ok(root) = win.FindFirst(TreeScope_Descendants, &c) {
                let app = App { ui: ui.clone(), h, root, front, small };
                if !app.boxes().is_empty() {
                    return Ok(app);
                }
                std::mem::forget(app);
            }
            pause(400);
        }
        if small {
            let _ = ShowWindow(h, SW_SHOWMINNOACTIVE);
        }
        Err(No::Lost)
    }

    /// The window you were in gets the keyboard back.
    unsafe fn back(&self) {
        let now = GetForegroundWindow();
        let his = GetAncestor(now, GA_ROOT) == self.h || matches!(crate::pc::exe(now).to_lowercase().as_str(), "whatsapp.root" | "msedgewebview2");
        if now == self.front || !his || !IsWindow(Some(self.front)).as_bool() {
            return;
        }
        to_front(self.front);
    }

    unsafe fn of(&self, e: &IUIAutomationElement, kind: UIA_CONTROLTYPE_ID) -> Vec<IUIAutomationElement> {
        let Ok(c) = self.ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &windows::Win32::System::Variant::VARIANT::from(kind.0)) else { return vec![] };
        let Ok(all) = e.FindAll(TreeScope_Descendants, &c) else { return vec![] };
        (0..all.Length().unwrap_or(0)).filter_map(|i| all.GetElement(i).ok()).collect()
    }

    /// The search first, the box of the open chat last.
    unsafe fn boxes(&self) -> Vec<IUIAutomationElement> {
        self.of(&self.root, UIA_EditControlTypeId)
    }

    unsafe fn chat(&self) -> Option<IUIAutomationElement> {
        let mut b = self.boxes();
        if b.len() > 1 { b.pop() } else { None }
    }

    /// Who its search finds: their names, and where to press.
    unsafe fn search(&self, who: &str) -> Result<Vec<(String, IUIAutomationElement)>, No> {
        let b = self.boxes();
        let find = b.first().ok_or(No::Lost)?;
        if !set(find, who) {
            return Err(No::Lost);
        }
        let mut found = vec![];
        for wait in [1100, 900, 1200] {
            pause(wait);
            found = self.rows();
            if !found.is_empty() {
                break;
            }
        }
        Ok(found)
    }

    unsafe fn rows(&self) -> Vec<(String, IUIAutomationElement)> {
        let mut v = vec![];
        let Ok(w) = self.ui.RawViewWalker() else { return v };
        for g in self.of(&self.root, UIA_DataGridControlTypeId) {
            let mut row = w.GetFirstChildElement(&g);
            // (only people and chats: what follows "Messages" is what was written)
            let mut ours = false;
            while let Ok(r) = row {
                let title = plain(&name(&r));
                let kids = self.of(&r, UIA_DataItemControlTypeId);
                if kids.is_empty() {
                    ours = matches!(title.trim(), "chats" | "contacts" | "discussions" | "groups" | "groupes");
                } else if ours {
                    let whole = name(&kids[0]);
                    let buttons = self.of(&r, UIA_ButtonControlTypeId);
                    // a contact is a button with its name in a button; a chat has its name and date
                    let n = match &buttons[..] {
                        // (your own chat keeps its "@you (You)": its box says only "@you")
                        _ if whole.ends_with("(You)") => whole.clone(),
                        [a, b, ..] if name(a) == whole => name(b),
                        _ => kids.get(1).map(|k| undated(&name(k))).unwrap_or_default(),
                    };
                    if !n.trim().is_empty() {
                        v.push((n, r.clone()));
                    }
                }
                row = w.GetNextSiblingElement(&r);
            }
        }
        v
    }

    /// Opens this chat; the box in it says whose it is.
    unsafe fn enter(&self, who: &str, row: &IUIAutomationElement) -> Result<IUIAutomationElement, No> {
        let here = |ms: u64| {
            let t0 = Instant::now();
            loop {
                if let Some(b) = self.chat().filter(|b| box_of(&name(b), who)) {
                    return Some(b);
                }
                if t0.elapsed() > Duration::from_millis(ms) {
                    return None;
                }
                pause(150);
            }
        };
        if let Some(b) = here(0) {
            return Ok(b);
        }
        let kids = self.of(row, UIA_DataItemControlTypeId);
        let buttons = self.of(row, UIA_ButtonControlTypeId);
        // (a button in a chat's row is the person's status, not the chat)
        let contact = buttons.len() > 1 && kids.first().is_some_and(|k| name(k) == name(&buttons[0]));
        if contact {
            for b in &buttons {
                if let Some(p) = pattern::<IUIAutomationInvokePattern>(b, UIA_InvokePatternId) {
                    let _ = p.Invoke();
                    if let Some(b) = here(1200) {
                        return Ok(b);
                    }
                }
            }
        }
        // a chat: pressed (in its window only: your mouse stays where it is)
        let Some(item) = kids.first() else { return Err(No::Lost) };
        if self.press(item) {
            if let Some(b) = here(1500) {
                return Ok(b);
            }
        }
        Err(No::Lost)
    }

    /// The part of its window that takes the keys.
    unsafe fn web(&self) -> Option<HWND> {
        let mut k: Option<HWND> = None;
        let _ = EnumChildWindows(Some(self.h), Some(web), LPARAM(&mut k as *mut _ as isize));
        k
    }

    /// A click in its window only: your mouse and keyboard stay where they are.
    unsafe fn press(&self, e: &IUIAutomationElement) -> bool {
        let (Some(k), Ok(r)) = (self.web(), e.CurrentBoundingRectangle()) else { return false };
        if r.right <= r.left || r.bottom <= r.top {
            return false;
        }
        let mut p = POINT { x: r.left + (r.right - r.left) / 2, y: (r.top + r.bottom) / 2 };
        let _ = windows::Win32::Graphics::Gdi::ScreenToClient(k, &mut p);
        let at = LPARAM((p.y as isize) << 16 | (p.x as isize & 0xffff));
        let _ = PostMessageW(Some(k), WM_MOUSEMOVE, WPARAM(0), at);
        let _ = PostMessageW(Some(k), WM_LBUTTONDOWN, WPARAM(1), at);
        let _ = PostMessageW(Some(k), WM_LBUTTONUP, WPARAM(0), at);
        true
    }

    unsafe fn type_in(&self, keys: &[u16]) -> Result<(), No> {
        let k = self.web().ok_or(No::Lost)?;
        for c in keys {
            let _ = PostMessageW(Some(k), WM_CHAR, WPARAM(*c as usize), LPARAM(1));
        }
        Ok(())
    }

    unsafe fn wipe(&self, n: usize) {
        let k = self.web();
        for _ in 0..n {
            let _ = PostMessageW(k, WM_KEYDOWN, WPARAM(8), LPARAM(0x000E0001));
            let _ = PostMessageW(k, WM_KEYUP, WPARAM(8), LPARAM(0xC00E0001));
        }
        pause(400);
    }

    unsafe fn send_button(&self) -> Option<IUIAutomationElement> {
        self.of(&self.root, UIA_ButtonControlTypeId).into_iter().rev().find(|b| matches!(name(b).as_str(), "Send" | "Envoyer"))
    }

    /// Writes it in this chat, reads it back, and presses Send (`press` false: wipes it instead).
    unsafe fn write(&self, who: &str, what: &str, press: bool, off: &AtomicBool) -> Result<(), No> {
        let ask = if who.ends_with("(You)") { "(You)" } else { who };
        let found: Vec<_> = self.search(ask)?.into_iter().filter(|r| parts(&r.0) == parts(who)).collect();
        // (two of the same name: he can't tell them apart)
        let [(_, row)] = &found[..] else { return Err(No::Lost) };
        let b = self.enter(who, row)?;
        let empty = |b: &IUIAutomationElement| value(b).map(|v| v.trim().is_empty());
        if empty(&b) != Some(true) {
            return Err(No::Yours);
        }
        let keys: Vec<u16> = what.encode_utf16().collect();
        let written = |ms: u64| {
            let t0 = Instant::now();
            while t0.elapsed() < Duration::from_millis(ms) {
                pause(150);
                if value(&b).is_some_and(|v| same(&v, what)) {
                    return true;
                }
            }
            false
        };
        // a click in the box is enough most times
        self.press(&b);
        pause(250);
        self.type_in(&keys)?;
        let mut ok = written(2000);
        trace(&format!("after a click: written {ok}, focus {:?}, front {:?}", b.CurrentHasKeyboardFocus().map(|f| f.as_bool()), GetForegroundWindow() == self.front));
        if !ok && !off.load(Ordering::SeqCst) {
            // else it needs the keyboard, for a moment
            if empty(&b) != Some(true) {
                self.wipe(keys.len() + 8);
            }
            let _ = b.SetFocus();
            pause(250);
            if empty(&b) != Some(true) || !b.CurrentHasKeyboardFocus().is_ok_and(|f| f.as_bool()) {
                trace("no focus");
                return Err(No::Lost);
            }
            self.type_in(&keys)?;
            ok = written(2500);
            trace(&format!("with the keyboard: written {ok}"));
        }
        // the right words, in the right chat, and still wanted
        let right = ok && self.chat().is_some_and(|b| box_of(&name(&b), who)) && !off.load(Ordering::SeqCst);
        let button = self.send_button();
        // (the keyboard is yours again; the button needs none)
        if right && press {
            self.back();
        }
        if !right || !press || button.is_none() {
            self.wipe(keys.len() + 8);
            let clean = empty(&b) == Some(true);
            return if right && !press && button.is_some() && clean { Ok(()) } else { Err(No::Lost) };
        }
        let sent = pattern::<IUIAutomationInvokePattern>(&button.unwrap(), UIA_InvokePatternId).is_some_and(|p| p.Invoke().is_ok());
        for _ in 0..12 {
            pause(150);
            if sent && empty(&b) == Some(true) {
                return Ok(());
            }
        }
        Err(No::Unsure)
    }
}

/// On a thread of its own: another app's window may keep him waiting.
fn there<T: Send + 'static>(late: No, f: impl FnOnce(&AtomicBool) -> Result<T, No> + Send + 'static) -> Result<T, No> {
    let (tx, rx) = channel();
    let off = Arc::new(AtomicBool::new(false));
    let stop = off.clone();
    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let _ = tx.send(f(&stop));
    });
    rx.recv_timeout(Duration::from_secs(45)).unwrap_or_else(|_| {
        off.store(true, Ordering::SeqCst);
        Err(late)
    })
}

/// The names WhatsApp finds for this one.
fn names(who: &str) -> Result<Vec<String>, No> {
    if testing() {
        return Ok(["Sam Smith", "Sam Jones", "Mom", "L\u{e9}a", "Alex Martin"].map(String::from).to_vec());
    }
    let who = who.to_string();
    there(No::Lost, move |_| unsafe { Ok(App::open()?.search(&who)?.into_iter().map(|r| r.0).collect()) })
}

fn sorry(e: No, who: &str, fr: bool) -> String {
    match e {
        No::App => t(fr, "I couldn't open WhatsApp on this PC. Open it yourself once, then ask me again.".into(), "Je n'ai pas pu ouvrir WhatsApp sur ce PC. Ouvre-le une fois toi-m\u{ea}me, puis redemande-moi.".into()),
        No::Lost => t(fr, "I got lost in WhatsApp, so I sent nothing.".into(), "Je me suis perdu dans WhatsApp, alors je n'ai rien envoy\u{e9}.".into()),
        No::Yours => t(fr, format!("You already started writing to {who}. I left it as it is and sent nothing."), format!("Tu as d\u{e9}j\u{e0} commenc\u{e9} \u{e0} \u{e9}crire \u{e0} {who}. Je n'y ai pas touch\u{e9} et je n'ai rien envoy\u{e9}.")),
        No::Unsure => t(fr, format!("I'm not sure it left. Have a look at {who} in WhatsApp before you ask me again."), format!("Je ne suis pas s\u{fb}r que ce soit parti. Regarde {who} dans WhatsApp avant de me le redemander.")),
    }
}

// ---- the talk about it

/// He shows it, and waits for your yes.
fn show(who: String, what: String, fr: bool) -> Heard {
    if what.is_empty() {
        let q = t(fr, format!("What shall I write to {who}?"), format!("Qu'est-ce que j'\u{e9}cris \u{e0} {who} ?"));
        return crate::tasks::asks_to_write(Draft::What(who), q, fr);
    }
    if what.chars().count() > LETTERS {
        return Heard::Say(t(fr, "That's too long for me: I only write short messages.".into(), "C'est trop long pour moi : je n'\u{e9}cris que de courts messages.".into()));
    }
    let q = t(fr, format!("To {who} on WhatsApp: \u{201c}{what}\u{201d} Shall I send it? (yes / no)"), format!("\u{c0} {who} sur WhatsApp : \u{ab} {what} \u{bb} Je l'envoie ? (oui / non)"));
    let said = SAID.load(Ordering::SeqCst);
    crate::tasks::asks_to_write(Draft::Sure(who, what, said), q, fr)
}

/// "Tell Sam I'm late": who is that? Nothing is written yet.
pub fn asked(text: &str, fr: bool, say: &dyn Fn(String)) -> Option<Heard> {
    let o = read(text)?;
    say(t(fr, format!("Let me find {} in WhatsApp.", o.to), format!("Je cherche {} dans WhatsApp.", o.to)));
    let all = match names(&o.to) {
        Ok(v) => v,
        Err(e) => return Some(Heard::Say(sorry(e, &o.to, fr))),
    };
    let (mut who, what) = meant(&o, &all);
    let many = who.len();
    who.sort();
    who.dedup();
    if who.len() < many && who.len() == 1 {
        return Some(Heard::Say(t(fr, format!("You have more than one \"{}\" in WhatsApp and I can't tell them apart, so I'd rather not write.", who[0]), format!("Tu as plusieurs \u{ab} {} \u{bb} dans WhatsApp et je ne peux pas les distinguer, alors je pr\u{e9}f\u{e8}re ne pas \u{e9}crire.", who[0]))));
    }
    Some(match who.len() {
        0 => Heard::Say(t(fr, format!("I can't find \"{}\" in your WhatsApp. Say the name as it is there.", o.to), format!("Je ne trouve pas \u{ab} {} \u{bb} dans ton WhatsApp. Dis le nom comme il y est \u{e9}crit.", o.to))),
        1 => show(who.remove(0), what, fr),
        n if n > 5 => Heard::Say(t(fr, format!("{n} people in your WhatsApp have that name. Tell me the whole name."), format!("{n} personnes ont ce nom dans ton WhatsApp. Dis-moi le nom entier."))),
        _ => {
            let list: String = who.iter().enumerate().map(|(i, n)| format!("\n{}. {n}", i + 1)).collect();
            crate::tasks::asks_to_write(Draft::Which(who, what), t(fr, format!("Which one?{list}"), format!("Lequel ?{list}")), fr)
        }
    })
}

/// Your answer to his question. None: it was no answer (and the message is dropped).
pub fn answered(d: Draft, text: &str, fr: bool) -> Option<Heard> {
    let low = plain(text);
    let low = low.split_whitespace().collect::<Vec<_>>().join(" ");
    if crate::tasks::is_no(&low) {
        return Some(Heard::Say(t(fr, "Okay, I sent nothing.".into(), "D'accord, je n'ai rien envoy\u{e9}.".into())));
    }
    match d {
        Draft::Which(who, what) => {
            let nth = low.split(' ').find_map(|w| match w {
                "1" | "first" | "premier" | "premiere" => Some(0),
                "2" | "second" | "deuxieme" => Some(1),
                "3" | "third" | "troisieme" => Some(2),
                "4" | "fourth" | "quatrieme" => Some(3),
                "5" | "fifth" | "cinquieme" => Some(4),
                _ => None,
            });
            let short = low.split(' ').count() <= 4;
            let one = match nth.filter(|_| short) {
                Some(i) => who.get(i).cloned(),
                None => {
                    let said = parts(text);
                    let exact = who.iter().find(|n| parts(n) == said).cloned();
                    let fit: Vec<&String> = who.iter().filter(|n| !said.is_empty() && said.iter().all(|w| parts(n).contains(w))).collect();
                    exact.or_else(|| (fit.len() == 1).then(|| fit[0].clone()))
                }
            }?;
            Some(show(one, what, fr))
        }
        Draft::What(who) => (read(text).is_none() && !low.is_empty()).then(|| show(who, tidy(text), fr)),
        Draft::Sure(who, what, said) => {
            if !crate::tasks::is_yes(text) {
                return None;
            }
            // he said something else since: is the yes for this?
            if SAID.load(Ordering::SeqCst) > said + 1 {
                return Some(show(who, what, fr));
            }
            if testing() {
                return Some(Heard::Say(format!("(would send to {who}: {what})")));
            }
            let (to, it) = (who.clone(), what);
            Some(Heard::Say(match there(No::Unsure, move |off| unsafe { App::open()?.write(&to, &it, true, off) }) {
                Ok(()) => t(fr, format!("\u{2713} Sent to {who}."), format!("\u{2713} Envoy\u{e9} \u{e0} {who}.")),
                Err(e) => sorry(e, &who, fr),
            }))
        }
    }
}

/// --selftest --whats find NAME | dry NAME: in the real WhatsApp, names hidden; `dry` writes a
/// line, reads it back and wipes it. Nothing is ever sent from here.
pub fn try_out(a: &[String]) {
    let [what, who, ..] = a else { return println!("find NAME | dry NAME") };
    let t0 = Instant::now();
    let hidden = |s: &str| s.chars().map(|c| if c.is_alphabetic() { 'a' } else if c.is_ascii_digit() { '9' } else { c }).collect::<String>();
    let (who, dry) = (who.clone(), what == "dry");
    let r = there(No::Lost, move |off| unsafe {
        let app = App::open()?;
        let v = app.search(&who)?;
        println!("{} found: {:?}", v.len(), v.iter().take(6).map(|r| hidden(&r.0)).collect::<Vec<_>>());
        if who == "open" {
            // a chat with nothing new in it, only opened; then your own again
            for (n, row) in app.search("a")?.iter().filter(|r| app.of(&r.1, UIA_ButtonControlTypeId).is_empty() && !name(&r.1).to_lowercase().contains("unread") && !name(&r.1).contains("non lu")).take(1) {
                println!("opened {}: {:?}", hidden(n), app.enter(n, row).map(|b| hidden(&name(&b))));
            }
            if let Some((n, row)) = app.search("(You)")?.iter().find(|r| r.0.contains("(You)")) {
                println!("back in your own: {}", app.enter(n, row).is_ok());
            }
            return Ok(());
        }
        if dry {
            let one = v.iter().find(|r| r.0.contains("(You)")).ok_or(No::Lost)?;
            println!("written, read back and wiped: {:?}", app.write(&one.0, "momo test: \u{e9}t\u{e9}, it's ok :) \u{1F43E}", false, off));
        }
        Ok(())
    });
    println!("{r:?} in {:?}", t0.elapsed());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn o(s: &str) -> Option<(String, String)> {
        read(s).map(|o| (o.to, o.what))
    }

    #[test]
    fn who_and_what() {
        for (s, to, what) in [
            ("tell Sam I'm late", "Sam", "I'm late"),
            ("tell Sam that I'm late and tired", "Sam", "I'm late and tired"),
            ("hey momo, can you tell sam i'm on my way?", "sam", "I'm on my way?"),
            ("tell my mom I love her", "mom", "I love her"),
            ("tell Sam to call me", "Sam", "Call me"),
            ("text Sam I'm here", "Sam", "I'm here"),
            ("tell Sam Smith on whatsapp that dinner is ready", "Sam Smith", "Dinner is ready"),
            ("send a message to Sam: see you at 8", "Sam", "See you at 8"),
            ("send a whatsapp message to Sam saying that I'm late", "Sam", "I'm late"),
            ("send Sam a message saying I'm late", "Sam", "I'm late"),
            ("send a message to Sam", "Sam", ""),
            ("send a message to Sam Smith", "Sam Smith", ""),
            ("send a message on whatsapp to Sam Smith", "Sam Smith", ""),
            ("write to Sam, \"happy birthday!\"", "Sam", "Happy birthday!"),
            ("dis \u{e0} Sam que je suis en retard", "Sam", "Je suis en retard"),
            ("dis \u{e0} ma m\u{e8}re qu'il pleut", "m\u{e8}re", "Il pleut"),
            ("envoie un message \u{e0} L\u{e9}a : bonne nuit", "L\u{e9}a", "Bonne nuit"),
            ("tell Sam see you\nat 8", "Sam", "See you at 8"),
        ] {
            assert_eq!(o(s), Some((to.into(), what.into())), "{s}");
        }
        for s in [
            "tell me a joke", "tell me about Sam", "tell the time", "tell us a story", "text files on my desktop", "send photo.png to my desktop", "send an email to Sam saying hello", "write a letter to Sam", "send it to the bin",
            "tell Sam", "dis moi l'heure", "dis bonjour", "what did Sam tell you", "write to me", "message", "whatsapp", "close whatsapp", "write a text about dogs", "envoie le fichier dans documents", "tell Spotify to play jazz",
            "send my photos to the usb key", "write python code", "text size bigger",
        ] {
            assert_eq!(o(s), None, "{s}");
        }
    }

    #[test]
    fn the_right_one() {
        let all = ["Sam Smith", "Sam Jones", "Mom", "Samuel"].map(String::from);
        let m = |s: &str| meant(&read(s).unwrap(), &all);
        assert_eq!(m("tell sam smith i'm late"), (vec!["Sam Smith".to_string()], "I'm late".to_string()));
        assert_eq!(m("tell sam i'm late").0.len(), 2);
        assert_eq!(m("tell mom i'm late").0, ["Mom"]);
        assert!(m("tell Alex hi there").0.is_empty());
        for (row, n) in [("Sam Smith 10:42 AM", "Sam Smith"), ("Sam Smith 22:10", "Sam Smith"), ("Sam 12/3/2026", "Sam"), ("Sam Yesterday", "Sam"), ("+212 6 11 22 33", "+212 6 11 22 33"), ("Class 7", "Class 7"), ("Friday", "Friday")] {
            assert_eq!(undated(row), n);
        }
    }

    #[test]
    fn only_in_the_right_chat() {
        assert!(box_of("Type a message to Sam Smith", "Sam Smith"));
        assert!(!box_of("Type a message to Sam Smith", "Sam Jones"));
        assert!(!box_of("Type a message to Sam Smith", "Sam"));
        assert!(!box_of("Type a message to anyone", "\u{1F43E}"));
        assert!(!box_of("Search or start a new chat", "Sam"));
        assert!(box_of("Type a message to @sam", "Sam Smith @sam (You)"));
        assert!(!box_of("Type a message to @bob", "Sam Smith @sam (You)"));
        assert!(same("I'm late \u{fffc}", "I'm late \u{1F43E}") && !same("I'm late", "I'm later") && !same("", "\u{1F43E}"));
    }

    #[test]
    fn nothing_leaves_without_a_yes() {
        let sure = |n| Draft::Sure("Sam Smith".into(), "I'm late".into(), n);
        let now = SAID.load(Ordering::SeqCst);
        assert!(answered(sure(now), "what time is it", false).is_none());
        assert!(answered(sure(now), "yes but later", false).is_none());
        assert!(matches!(answered(sure(now), "no", false), Some(Heard::Say(s)) if s.contains("sent nothing")));
    }
}
