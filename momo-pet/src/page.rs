//! Reading and changing the text in another app, through the way in Windows gives to screen
//! readers. Only when you ask for it, never in a password box, and nothing of it is kept.

use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};
use windows::core::{Interface, BSTR};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Longer than this he does in pieces you choose.
const MOST: usize = 6000;

#[derive(Clone, Debug, Default)]
pub struct Got {
    pub text: String,
    /// it was only the part you had selected
    pub part: bool,
    /// where its lines are on the screen
    pub lines: Vec<RECT>,
}

pub enum Do {
    /// what you are writing
    Draft,
    /// what you are reading
    Page,
    /// this instead of what was read
    Put(String),
    /// where these words are (brought into view)
    Find(String),
}

pub enum Told {
    Got(Got),
    Done(Vec<RECT>),
    /// "password", "empty", "long", "fixed" (not a text you can change), "gone", "changed"
    No(&'static str),
}

/// A window he looks into, on a thread of its own as long as this lives.
pub struct Page {
    ask: Sender<Do>,
    pub told: Receiver<Told>,
}

impl Page {
    pub fn new(h: HWND) -> Page {
        let (ask, rx) = channel::<Do>();
        let (tx, told) = channel();
        let h = h.0 as isize;
        std::thread::spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let Ok(ui) = CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) else {
                let _ = tx.send(Told::No("gone"));
                return;
            };
            let mut here = Here { ui, h: HWND(h as *mut _), el: None, was: Got::default(), page: None };
            while let Ok(d) = rx.recv() {
                let r = match d {
                    Do::Draft => here.draft().map(Told::Got),
                    Do::Page => here.page().map(Told::Got),
                    Do::Put(s) => here.put(&s).map(Told::Done),
                    Do::Find(s) => here.find(&s).map(Told::Done),
                };
                if let (Err(e), true) = (&r, std::env::var_os("MOMO_DEBUG").is_some()) {
                    eprintln!("[momo] page: {e}");
                }
                if tx.send(r.unwrap_or_else(Told::No)).is_err() {
                    return;
                }
            }
        });
        Page { ask, told }
    }

    pub fn ask(&self, d: Do) {
        let _ = self.ask.send(d);
    }
}

struct Here {
    ui: IUIAutomation,
    h: HWND,
    el: Option<IUIAutomationElement>,
    was: Got,
    page: Option<IUIAutomationTextPattern>,
}

type Res<T> = Result<T, &'static str>;

fn tidy(s: &str) -> String {
    s.replace("\r\n", "\n").replace(['\r', '\u{b}'], "\n").replace('\u{a0}', " ").replace('\u{fffc}', "")
}

/// The same text, whatever the app makes of its line ends.
fn same(a: &str, b: &str) -> bool {
    let n = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    n(a) == n(b)
}

impl Here {
    /// Back in front, with the keyboard where it was.
    unsafe fn front(&self) -> Res<()> {
        if !IsWindow(Some(self.h)).as_bool() {
            return Err(if self.h.0.is_null() { "empty" } else { "gone" });
        }
        if IsIconic(self.h).as_bool() {
            let _ = ShowWindow(self.h, SW_RESTORE);
            std::thread::sleep(Duration::from_millis(350));
        }
        let t0 = Instant::now();
        while GetForegroundWindow() != self.h {
            if t0.elapsed() > Duration::from_millis(1500) {
                return Err("gone");
            }
            let _ = SetForegroundWindow(self.h);
            std::thread::sleep(Duration::from_millis(60));
        }
        Ok(())
    }

    unsafe fn text_of(&self, e: &IUIAutomationElement) -> Res<(Got, bool)> {
        if e.CurrentIsPassword().is_ok_and(|b| b.as_bool()) {
            return Err("password");
        }
        if let Ok(t) = e.GetCurrentPattern(UIA_TextPatternId).and_then(|p| p.cast::<IUIAutomationTextPattern>()) {
            if let Ok(r) = t.GetSelection().and_then(|s| s.GetElement(0)) {
                let s = tidy(&r.GetText(MOST as i32 + 1).unwrap_or_default().to_string());
                if s.trim().chars().count() > 2 {
                    return Ok((Got { text: s, part: true, lines: lines(&r) }, true));
                }
            }
            let r = t.DocumentRange().map_err(|_| "empty")?;
            let s = tidy(&r.GetText(MOST as i32 + 1).unwrap_or_default().to_string());
            return Ok((Got { text: s, part: false, lines: lines(&r) }, true));
        }
        if let Ok(v) = e.GetCurrentPattern(UIA_ValuePatternId).and_then(|p| p.cast::<IUIAutomationValuePattern>()) {
            let s = tidy(&v.CurrentValue().unwrap_or_default().to_string());
            let b = e.CurrentBoundingRectangle().unwrap_or_default();
            return Ok((Got { text: s, part: false, lines: vec![b] }, false));
        }
        Err("empty")
    }

    /// Can you write in it?
    unsafe fn open(&self, e: &IUIAutomationElement) -> bool {
        if let Ok(v) = e.GetCurrentPattern(UIA_ValuePatternId).and_then(|p| p.cast::<IUIAutomationValuePattern>()) {
            if let Ok(b) = v.CurrentIsReadOnly() {
                return !b.as_bool();
            }
        }
        if let Ok(r) = e.GetCurrentPattern(UIA_TextPatternId).and_then(|p| p.cast::<IUIAutomationTextPattern>()).and_then(|t| t.DocumentRange()) {
            if let Ok(v) = r.GetAttributeValue(UIA_IsReadOnlyAttributeId) {
                if let Ok(b) = bool::try_from(&v) {
                    return !b;
                }
            }
        }
        e.CurrentControlType().is_ok_and(|t| t == UIA_EditControlTypeId)
    }

    unsafe fn draft(&mut self) -> Res<Got> {
        self.front()?;
        // (a browser needs a moment, the first time, until it lets others read, and one more to say where)
        let mut left = 9;
        let (e, g) = loop {
            std::thread::sleep(Duration::from_millis(120));
            let e = self.ui.GetFocusedElement().map_err(|_| "empty")?;
            let g = self.text_of(&e);
            if std::env::var_os("MOMO_DEBUG").is_some() {
                eprintln!("[momo] focus {:?} {:?} open {} {:?}", e.CurrentControlType(), e.CurrentClassName(), self.open(&e), g.as_ref().map(|g| g.0.text.len()));
            }
            match g {
                Err("password") => return Err("password"),
                Ok((g, _)) if self.open(&e) && g.text.trim().chars().count() > 2 && (!g.lines.is_empty() || left < 5) => break (e, g),
                g if left == 0 => return Err(if g.is_ok_and(|g| g.0.text.trim().chars().count() > 2) { "fixed" } else { "empty" }),
                _ => {}
            }
            left -= 1;
            // (you came from his bubble: the keyboard is not back in your text yet)
            if left == 5 {
                if let Some(d) = self.written() {
                    let _ = d.SetFocus();
                }
            }
            std::thread::sleep(Duration::from_millis(160));
        };
        if g.text.chars().count() > MOST {
            return Err("long");
        }
        let mut g = g;
        if let Some(t) = self.airy(&e, &g) {
            g.text = t;
        }
        self.el = Some(e);
        self.was = g.clone();
        Ok(g)
    }

    /// The document you write in, in this window: the biggest one that can be changed. (Not any
    /// small box: only you know which of those you mean.)
    unsafe fn written(&self) -> Option<IUIAutomationElement> {
        let root = self.ui.ElementFromHandle(self.h).ok()?;
        let c = self.ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &UIA_DocumentControlTypeId.0.into()).ok()?;
        let all = root.FindAll(TreeScope_Subtree, &c).ok()?;
        let size = |e: &IUIAutomationElement| {
            let b = e.CurrentBoundingRectangle().unwrap_or_default();
            (b.right - b.left) as i64 * (b.bottom - b.top) as i64
        };
        (0..all.Length().ok()?.min(12)).filter_map(|i| all.GetElement(i).ok()).filter(|e| self.open(e) && !e.CurrentIsPassword().is_ok_and(|b| b.as_bool())).max_by_key(size)
    }

    /// Browsers leave out the empty lines: they are put back from where the paragraphs stand.
    unsafe fn airy(&self, e: &IUIAutomationElement, g: &Got) -> Option<String> {
        let t = g.text.trim_end();
        if !t.trim().contains('\n') || t.contains("\n\n") {
            return None;
        }
        let high = g.lines.iter().map(|r| r.bottom - r.top).min()? as f32;
        let c = self.ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &UIA_TextControlTypeId.0.into()).ok()?;
        let all = e.FindAll(TreeScope_Descendants, &c).ok()?;
        let bare = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
        let bits: Vec<(String, RECT)> = (0..all.Length().ok()?.min(400)).filter_map(|i| all.GetElement(i).ok()).map(|e| (bare(&tidy(&e.CurrentName().unwrap_or_default().to_string())), e.CurrentBoundingRectangle().unwrap_or_default())).filter(|b| !b.0.is_empty()).collect();
        let lines: Vec<&str> = t.split('\n').collect();
        // (a selection may begin and end in the middle of one)
        'from: for s in 0..bits.len() {
            let (mut i, mut out, mut under) = (s, String::new(), None);
            for (n, l) in lines.iter().enumerate() {
                let want = bare(l);
                let mut have = String::new();
                let (mut top, mut low) = (None, 0);
                while i < bits.len() && have.len() < want.len() {
                    have += &bits[i].0;
                    top.get_or_insert(bits[i].1.top);
                    low = low.max(bits[i].1.bottom);
                    i += 1;
                }
                let ok = have == want || g.part && (n == 0 && have.ends_with(&want) || n + 1 == lines.len() && have.starts_with(&want));
                if !ok {
                    continue 'from;
                }
                if n > 0 {
                    out.push('\n');
                    if let (Some(a), Some(b)) = (under, top) {
                        if (b - a) as f32 > high * 0.55 {
                            out.push('\n');
                        }
                    }
                }
                out += l;
                under = Some(low);
            }
            return Some(out);
        }
        None
    }

    unsafe fn put(&mut self, new: &str) -> Res<Vec<RECT>> {
        let e = self.el.clone().ok_or("gone")?;
        self.front()?;
        // the keyboard must be in the same box, with the same text in it
        let f = self.ui.GetFocusedElement().map_err(|_| "gone")?;
        if !self.ui.CompareElements(&e, &f).is_ok_and(|b| b.as_bool()) {
            e.SetFocus().map_err(|_| "gone")?;
            std::thread::sleep(Duration::from_millis(120));
        }
        let (now, _) = self.text_of(&e)?;
        if !same(&now.text, &self.was.text) || now.part != self.was.part {
            return Err("changed");
        }
        let text = e.GetCurrentPattern(UIA_TextPatternId).and_then(|p| p.cast::<IUIAutomationTextPattern>()).ok();
        if !now.part {
            let all = text.as_ref().and_then(|t| t.DocumentRange().ok()).is_some_and(|r| r.Select().is_ok());
            if !all && !crate::paste::ctrl(VK_A) {
                return Err("busy");
            }
            std::thread::sleep(Duration::from_millis(90));
            // (never over something else than what was read)
            if let Some(s) = text.as_ref().and_then(|t| t.GetSelection().ok()).and_then(|s| s.GetElement(0).ok()) {
                if !same(&tidy(&s.GetText(MOST as i32 + 1).unwrap_or_default().to_string()), &self.was.text) {
                    return Err("changed");
                }
            }
        }
        // what stood around it stays: the empty line at the end of a selected paragraph
        let old = &self.was.text;
        let head: String = old.chars().take_while(|c| c.is_whitespace()).collect();
        let tail: String = old.chars().rev().take_while(|c| c.is_whitespace()).collect::<Vec<_>>().into_iter().rev().collect();
        let whole = if now.part { format!("{head}{}{tail}", new.trim()) } else { new.trim().to_string() };
        let kept = crate::paste::keep();
        if GetForegroundWindow() != self.h || !crate::paste::lend(&whole) {
            return Err("busy");
        }
        let n = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
        let all = |t: &IUIAutomationTextPattern| t.DocumentRange().and_then(|d| d.GetText(-1)).map(|s| n(&tidy(&s.to_string())));
        let before = text.as_ref().and_then(|t| all(t).ok());
        let want: Vec<String> = new.lines().map(n).filter(|l| !l.is_empty()).map(|l| l.chars().take(40).collect::<String>().trim().to_string()).collect();
        let ok = crate::paste::ctrl(VK_V);
        // The clipboard stays lent until the text is really there: a slow app would paste what
        // comes after it, or nothing at all, over your words.
        let mut there = false;
        let t0 = Instant::now();
        while ok && !there && t0.elapsed() < Duration::from_millis(if text.is_some() { 4000 } else { 900 }) {
            std::thread::sleep(Duration::from_millis(120));
            there = text.as_ref().is_some_and(|t| all(t).is_ok_and(|s| want.iter().all(|l| s.contains(l.as_str())) && Some(&s) != before.as_ref()));
        }
        std::thread::sleep(Duration::from_millis(150));
        if let Some(k) = kept {
            k.back();
        }
        if !ok {
            return Err("busy");
        }
        let Some(t) = text else { return Ok(vec![]) };
        if !there {
            let now = all(&t).ok();
            if now == before {
                return Err("busy");
            }
            // your own words are gone and mine aren't there: they come back
            if self.was.text.lines().map(n).any(|l| !l.is_empty() && !now.as_ref().is_some_and(|s| s.contains(&l))) && now.as_ref().is_some_and(|s| !s.contains(want.first().map_or("", |l| l.as_str())) || s.is_empty()) {
                for _ in 0..3 {
                    if GetForegroundWindow() != self.h || !crate::paste::ctrl(VK_Z) {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(500));
                    if all(&t).ok() == before {
                        return Err("back");
                    }
                }
            }
            return Err("lost");
        }
        let doc = t.DocumentRange().map_err(|_| "gone")?;
        // where its lines are now
        if !now.part {
            return Ok(lines(&doc));
        }
        let first = new.trim().lines().next().unwrap_or("");
        let last = new.trim().lines().last().unwrap_or("");
        let find = |s: &str| self.at(&doc, s.chars().take(60).collect::<String>().trim());
        match (find(first), find(last)) {
            (Some(a), Some(b)) => {
                let _ = a.MoveEndpointByRange(TextPatternRangeEndpoint_End, &b, TextPatternRangeEndpoint_End);
                Ok(lines(&a))
            }
            _ => Ok(vec![]),
        }
    }

    unsafe fn page(&mut self) -> Res<Got> {
        self.front()?;
        let f = self.ui.GetFocusedElement().ok();
        if f.as_ref().is_some_and(|e| e.CurrentIsPassword().is_ok_and(|b| b.as_bool())) {
            return Err("password");
        }
        // what you marked comes first
        if let Some((g, _)) = f.as_ref().and_then(|e| self.text_of(e).ok()).filter(|x| x.0.part && x.0.text.trim().len() > 20) {
            return Ok(g);
        }
        // else the biggest document in the window
        let root = self.ui.ElementFromHandle(self.h).map_err(|_| "gone")?;
        let c = self.ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &UIA_DocumentControlTypeId.0.into()).map_err(|_| "gone")?;
        let mut best: Option<(i64, IUIAutomationTextPattern, String)> = None;
        // (a browser needs a moment until it lets others read its page)
        for turn in 0..6 {
            if let Ok(all) = root.FindAll(TreeScope_Subtree, &c) {
                for i in 0..all.Length().unwrap_or(0).min(12) {
                    let Ok(e) = all.GetElement(i) else { continue };
                    let b = e.CurrentBoundingRectangle().unwrap_or_default();
                    let size = (b.right - b.left) as i64 * (b.bottom - b.top) as i64;
                    let Ok(t) = e.GetCurrentPattern(UIA_TextPatternId).and_then(|p| p.cast::<IUIAutomationTextPattern>()) else { continue };
                    if best.as_ref().is_some_and(|b| b.0 >= size) {
                        continue;
                    }
                    let s = tidy(&t.DocumentRange().and_then(|r| r.GetText(200_000)).unwrap_or_default().to_string());
                    if s.trim().len() > 40 {
                        best = Some((size, t, s));
                    }
                }
            }
            if best.is_some() || turn == 5 {
                break;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        let (_, t, s) = best.ok_or("empty")?;
        self.page = Some(t);
        Ok(Got { text: s, part: false, lines: vec![] })
    }

    /// Where these words are.
    unsafe fn at(&self, d: &IUIAutomationTextRange, want: &str) -> Option<IUIAutomationTextRange> {
        // (browsers find them, then point some lines too far: what is there is read again)
        d.FindText(&BSTR::from(want), false, true).ok().filter(|r| same(&tidy(&r.GetText(-1).unwrap_or_default().to_string()).to_lowercase(), &want.to_lowercase()))
    }

    /// The piece of the window with these words in it, brought into view.
    unsafe fn piece(&self, want: &str) -> Option<RECT> {
        let how = PropertyConditionFlags(PropertyConditionFlags_IgnoreCase.0 | PropertyConditionFlags_MatchSubstring.0);
        let c = self.ui.CreatePropertyConditionEx(UIA_NamePropertyId, &VARIANT::from(BSTR::from(want)), how).ok()?;
        let all = self.ui.ElementFromHandle(self.h).ok()?.FindAll(TreeScope_Descendants, &c).ok()?;
        let n = all.Length().unwrap_or(0);
        if std::env::var_os("MOMO_DEBUG").is_some() {
            eprintln!("[momo] looks for {want:?}: {n} pieces");
        }
        let e = (0..n.min(12)).filter_map(|i| all.GetElement(i).ok()).min_by_key(|e| e.CurrentName().unwrap_or_default().len())?;
        if let Ok(s) = e.GetCurrentPattern(UIA_ScrollItemPatternId).and_then(|p| p.cast::<IUIAutomationScrollItemPattern>()) {
            let _ = s.ScrollIntoView();
        }
        let mut was = RECT::default();
        for _ in 0..12 {
            std::thread::sleep(Duration::from_millis(130));
            let r = e.CurrentBoundingRectangle().unwrap_or_default();
            if r == was && r.right > r.left {
                break;
            }
            was = r;
        }
        (was.right > was.left && was.bottom > was.top).then_some(was)
    }

    unsafe fn find(&mut self, s: &str) -> Res<Vec<RECT>> {
        let t = self.page.as_ref().ok_or("empty")?;
        let d = t.DocumentRange().map_err(|_| "gone")?;
        let mut words: Vec<&str> = s.split_whitespace().collect();
        while !words.is_empty() {
            let want = words.join(" ");
            if let Some(r) = self.at(&d, &want) {
                let mut l = lines(&r);
                if l.is_empty() {
                    let _ = r.ScrollIntoView(true);
                    // (pages glide there)
                    let mut was = vec![];
                    for _ in 0..10 {
                        std::thread::sleep(Duration::from_millis(130));
                        l = lines(&r);
                        if !l.is_empty() && l == was {
                            break;
                        }
                        was = l.clone();
                    }
                }
                return Ok(l);
            }
            if let Some(r) = self.piece(&want) {
                return Ok(vec![r]);
            }
            words.truncate(words.len() / 2);
        }
        Err("empty")
    }
}

/// The lines of this text that can be seen now.
unsafe fn lines(r: &IUIAutomationTextRange) -> Vec<RECT> {
    let a = match r.GetBoundingRectangles() {
        Ok(a) => a,
        Err(e) => {
            if std::env::var_os("MOMO_DEBUG").is_some() {
                eprintln!("[momo] no lines: {e}");
            }
            return vec![];
        }
    };
    let mut out: Vec<RECT> = vec![];
    if !a.is_null() {
        let (lo, hi) = (SafeArrayGetLBound(a, 1).unwrap_or(0), SafeArrayGetUBound(a, 1).unwrap_or(-1));
        let mut p: *mut f64 = std::ptr::null_mut();
        if hi >= lo && SafeArrayAccessData(a, &mut p as *mut _ as *mut _).is_ok() {
            for c in std::slice::from_raw_parts(p, (hi - lo + 1) as usize).chunks_exact(4).take(400) {
                let q = RECT { left: c[0] as i32, top: c[1] as i32, right: (c[0] + c[2]) as i32, bottom: (c[1] + c[3]) as i32 };
                if c[2] > 3.0 && c[3] > 5.0 && !out.contains(&q) {
                    out.push(q);
                }
            }
            let _ = SafeArrayUnaccessData(a);
        }
        let _ = SafeArrayDestroy(a);
    }
    out
}
