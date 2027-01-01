//! Files in his paws: drop one on Momo (or name it) and he holds it while a ring of choices
//! opens around him; he does what you pick, then shows what came of it.

use crate::anim::{Anim, Frame};
use crate::crafts::{self, Craft, Made};
use crate::draw::{Canvas, Place};
use crate::fx::{Fx, Spot, CONFETTI};
use crate::glass::{Choice, Glass, Part};
use crate::pet::{Look, Pet};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};
use windows::core::implement;
use windows::Win32::Foundation::{HWND, POINTL, RECT};
use windows::Win32::System::Com::{IDataObject, DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL};
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};

pub enum Dropped {
    Over,
    Away,
    Files(Vec<PathBuf>),
}

thread_local! {
    static DROPS: RefCell<Vec<Dropped>> = const { RefCell::new(Vec::new()) };
}

/// What was dragged over him since the last time.
pub fn drops() -> Vec<Dropped> {
    DROPS.with(|q| std::mem::take(&mut *q.borrow_mut()))
}

#[implement(IDropTarget)]
struct Target;

const FILES: FORMATETC = FORMATETC { cfFormat: CF_HDROP.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };

fn has_files(d: windows::core::Ref<IDataObject>) -> bool {
    d.as_ref().is_some_and(|d| unsafe { d.QueryGetData(&FILES) }.is_ok())
}

/// (your file stays where it is, whatever the keys say)
unsafe fn effect(e: *mut DROPEFFECT, ok: bool) {
    if !e.is_null() {
        let may = *e;
        *e = if !ok {
            DROPEFFECT_NONE
        } else if may.0 & DROPEFFECT_COPY.0 != 0 {
            DROPEFFECT_COPY
        } else {
            DROPEFFECT(may.0 & DROPEFFECT_LINK.0)
        };
    }
}

thread_local! {
    static OVER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(&self, d: windows::core::Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, e: *mut DROPEFFECT) -> windows::core::Result<()> {
        let ok = has_files(d);
        OVER.set(ok);
        if ok {
            DROPS.with(|q| q.borrow_mut().push(Dropped::Over));
        }
        unsafe { effect(e, ok) };
        Ok(())
    }

    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, _: &POINTL, e: *mut DROPEFFECT) -> windows::core::Result<()> {
        unsafe { effect(e, OVER.get()) };
        Ok(())
    }

    fn DragLeave(&self) -> windows::core::Result<()> {
        DROPS.with(|q| q.borrow_mut().push(Dropped::Away));
        Ok(())
    }

    fn Drop(&self, d: windows::core::Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, e: *mut DROPEFFECT) -> windows::core::Result<()> {
        let mut all = vec![];
        if let Some(d) = d.as_ref() {
            unsafe {
                if let Ok(mut m) = d.GetData(&FILES) {
                    let h = HDROP(m.u.hGlobal.0);
                    for i in 0..DragQueryFileW(h, u32::MAX, None).min(200) {
                        let mut b = vec![0u16; DragQueryFileW(h, i, None) as usize + 1];
                        let n = DragQueryFileW(h, i, Some(&mut b)) as usize;
                        use std::os::windows::ffi::OsStringExt;
                        all.push(PathBuf::from(std::ffi::OsString::from_wide(&b[..n])));
                    }
                    ReleaseStgMedium(&mut m);
                }
            }
        }
        unsafe { effect(e, !all.is_empty()) };
        DROPS.with(|q| q.borrow_mut().push(if all.is_empty() { Dropped::Away } else { Dropped::Files(all) }));
        Ok(())
    }
}

/// From now on files can be dropped on this window.
pub fn open_to_drops(h: HWND) {
    unsafe {
        let t: IDropTarget = Target.into();
        let r = OleInitialize(None).and_then(|_| RegisterDragDrop(h, &t));
        if let (Err(e), true) = (r, std::env::var_os("MOMO_DEBUG").is_some()) {
            eprintln!("[momo] no drops: {e}");
        }
    }
}

enum Step {
    /// he holds it, the ring is open
    Ask,
    Work,
    /// what came of it
    Show(Instant),
    Over,
}

enum News {
    Far(f32),
    Done(Box<Made>, Vec<(Frame, String)>),
}

/// Where he is, and who asks.
pub struct Here<'a> {
    pub momo: &'a mut Pet,
    pub fx: &'a mut Fx,
    pub spot: Spot,
    pub height: f32,
    pub fr: bool,
}

pub struct Paws {
    files: Vec<PathBuf>,
    icons: Vec<Frame>,
    icon_rx: Option<Receiver<Vec<Frame>>>,
    step: Step,
    since: Instant,
    glass: Option<Glass>,
    old: Option<Glass>,
    craft: Craft,
    work: Option<Receiver<News>>,
    made: Made,
    fr: bool,
    size: u32,
    /// a piece of the screen: where it was, and whether its background is gone already
    snip: Option<RECT>,
    was_cut: bool,
    /// to be pinned there (main.rs does it)
    pub pin: Option<(PathBuf, RECT)>,
}

impl Paws {
    /// His own ring is open.
    pub fn asking(&self) -> bool {
        self.glass.is_some() && matches!(self.step, Step::Ask)
    }

    /// A piece of the screen (snip.rs).
    pub fn snipped(file: PathBuf, at: RECT, craft: Option<Craft>, here: &mut Here) -> Paws {
        Paws::take(vec![file], craft, Some(at), here)
    }

    /// `craft`: what you already said he should do with it.
    pub fn new(files: Vec<PathBuf>, craft: Option<Craft>, here: &mut Here) -> Paws {
        Paws::take(files, craft, None, here)
    }

    fn take(files: Vec<PathBuf>, craft: Option<Craft>, snip: Option<RECT>, here: &mut Here) -> Paws {
        let size = (here.height * 0.46) as u32;
        let (tx, rx) = channel();
        let few: Vec<PathBuf> = files.iter().take(3).cloned().collect();
        std::thread::spawn(move || {
            // (a picture shows itself, anything else its icon)
            let v = few.iter().filter_map(|p| crafts::thumb(p, size).or_else(|| crate::errand::icon(p, size))).collect();
            let _ = tx.send(v);
        });
        here.fx.stop();
        here.momo.errand_start();
        let mut p = Paws { files, icons: vec![], icon_rx: Some(rx), step: Step::Ask, since: Instant::now(), glass: None, old: None, craft: Craft::Zip, work: None, made: Made::default(), fr: here.fr, size, snip, was_cut: false, pin: None };
        match craft {
            Some(Craft::Pin) => p.pin_it(here),
            Some(c) => p.start(c),
            None => p.ask(here),
        }
        p
    }

    /// The ring opens around him.
    fn ask(&mut self, here: &Here) {
        let offers = if self.snip.is_some() { crafts::snip_offers(self.was_cut) } else { crafts::offers(&self.files) };
        let mut all: Vec<Choice> = offers
            .into_iter()
            .map(|c| {
                let (icon, label) = crafts::label(c, &self.files, self.fr);
                Choice { id: id(c), icon, label, on: None }
            })
            .collect();
        all.push(Choice { id: "x", icon: '\u{E711}', label: if self.fr { "Rien" } else { "Nothing" }.into(), on: None });
        self.glass = Glass::ring(all, (here.spot.feet.0, here.spot.feet.1 - here.height * 0.5));
        self.step = Step::Ask;
        self.since = Instant::now();
    }

    /// It goes up on the screen, and his paws are free again.
    fn pin_it(&mut self, here: &mut Here) {
        self.pin = self.files.first().cloned().zip(self.snip);
        here.momo.errand_end(true);
        self.step = Step::Over;
    }

    fn start(&mut self, c: Craft) {
        self.craft = c;
        self.step = Step::Work;
        self.since = Instant::now();
        let (tx, rx) = channel();
        self.work = Some(rx);
        let (files, fr) = (self.files.clone(), self.fr);
        std::thread::spawn(move || {
            let t = tx.clone();
            let m = crafts::make(c, &files, fr, &mut |p| {
                let _ = t.send(News::Far(p));
            });
            // (before and after, side by side)
            let mut both = vec![];
            if let ([a], [b], true) = (&files[..], &m.files[..], crafts::kind(&files) == crafts::Kind::Picture && !matches!(c, Craft::Zip | Craft::Save)) {
                if let (Some(x), Some(y)) = (crafts::thumb(a, 520), crafts::thumb(b, 520)) {
                    both = vec![(x, crafts::heavy(m.before, fr)), (y, crafts::heavy(m.after, fr))];
                }
            }
            let _ = tx.send(News::Done(Box::new(m), both));
        });
    }

    pub fn over(&self) -> bool {
        matches!(self.step, Step::Over) && self.glass.is_none() && self.old.is_none()
    }

    /// Something else comes first: he lets go of it.
    pub fn close(&mut self, momo: &mut Pet) {
        if !matches!(self.step, Step::Over) {
            crafts::STOP.store(true, std::sync::atomic::Ordering::SeqCst);
            // (zipping is done by his hands)
            crate::hands::STOP.store(true, std::sync::atomic::Ordering::SeqCst);
            momo.errand_end(false);
            self.step = Step::Over;
        }
        self.glass = None;
        self.old = None;
    }

    fn away(&mut self) {
        if let Some(mut g) = self.glass.take() {
            g.leave();
            self.old = Some(g);
        }
    }

    fn card(&mut self, parts: Vec<Part>, here: &Here) {
        match &mut self.glass {
            Some(g) => g.set(parts),
            None => self.glass = Glass::card(parts, (here.spot.feet.0, here.spot.feet.1 - here.height * 1.32)),
        }
    }

    /// Every frame. Some text: he has something to say in his bubble.
    pub fn tick(&mut self, here: &mut Here) -> Option<String> {
        if let Some(v) = self.icon_rx.as_ref().and_then(|r| r.try_recv().ok()) {
            self.icons = v;
            self.icon_rx = None;
        }
        if let Some(g) = &mut self.old {
            g.tick();
            if g.gone() {
                self.old = None;
            }
        }
        let clicked = self.glass.as_mut().and_then(|g| g.tick());
        // picked up in the middle of it: he drops it
        if here.momo.is_held() && !matches!(self.step, Step::Over) {
            self.close(here.momo);
            return None;
        }
        match self.step {
            Step::Ask => {
                if here.momo.errand_did() {
                    here.momo.errand_do(&["look_around"]);
                }
                match clicked.as_deref() {
                    Some("x") => {
                        self.away();
                        here.momo.errand_end(true);
                        self.step = Step::Over;
                    }
                    Some(c) => {
                        let c = craft(c)?;
                        self.away();
                        if c == Craft::Tidy {
                            here.momo.errand_end(true);
                            self.step = Step::Over;
                            return Some(crate::tasks::tidy_this(&self.files[0], self.fr));
                        }
                        if c == Craft::Pin {
                            self.pin_it(here);
                            return None;
                        }
                        self.start(c);
                    }
                    None if self.since.elapsed() > Duration::from_secs(if self.snip.is_some() { 120 } else { 45 }) => {
                        self.away();
                        here.momo.errand_end(true);
                        self.step = Step::Over;
                    }
                    None => {}
                }
            }
            Step::Work => {
                // (he waits until the ring is gone)
                if self.glass.is_none() && self.old.is_none() {
                    let what = crate::tasks::names(&self.files, self.fr);
                    let parts = vec![Part::Busy(crafts::doing(self.craft, self.fr), what, 0.0), Part::Buttons(vec![("stop", if self.fr { "Arrêter" } else { "Stop" }.into(), false)])];
                    self.card(parts, here);
                }
                if here.momo.errand_did() {
                    here.momo.errand_do(if matches!(self.craft, Craft::Read | Craft::Translate) { &["read"] } else { &["play"] });
                }
                if clicked.as_deref() == Some("stop") {
                    crate::writer::STOP.store(true, std::sync::atomic::Ordering::SeqCst);
                    crafts::STOP.store(true, std::sync::atomic::Ordering::SeqCst);
            // (zipping is done by his hands)
            crate::hands::STOP.store(true, std::sync::atomic::Ordering::SeqCst);
                }
                let mut done = None;
                while let Some(n) = self.work.as_ref().and_then(|r| r.try_recv().ok()) {
                    match n {
                        News::Far(p) => {
                            if let Some(g) = &mut self.glass {
                                g.progress(p);
                            }
                        }
                        News::Done(m, both) => done = Some((m, both)),
                    }
                }
                // (at least one jump on it)
                if let Some((m, both)) = done {
                    self.work = None;
                    self.finish(*m, both, here);
                }
            }
            Step::Show(t) => {
                // (a piece of the screen stays in his paws for the next thing)
                let next = clicked.as_deref().filter(|_| self.snip.is_some()).and_then(|c| match c {
                    "more" => Some(None),
                    "keep" => Some(Some(Craft::Save)),
                    "take" => Some(Some(Craft::Copy)),
                    _ => None,
                });
                if let Some(c) = next {
                    self.away();
                    here.momo.errand_start();
                    match c {
                        Some(c) => self.start(c),
                        None => self.ask(here),
                    }
                    return None;
                }
                let left = match clicked.as_deref() {
                    Some("show") => {
                        if let Some(p) = self.made.files.first() {
                            use std::os::windows::process::CommandExt;
                            let _ = std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", p.display())).spawn();
                        }
                        true
                    }
                    Some("undo") => {
                        let h = crate::hands::Hands::new();
                        let ok = self.made.files.iter().all(|p| h.bin(p).is_ok());
                        self.away();
                        self.step = Step::Over;
                        return Some(match (ok, self.fr) {
                            (true, false) => "Okay, the new one is in the recycle bin. Yours never changed.".into(),
                            (true, true) => "D'accord, le nouveau est à la corbeille. Le tien n'a jamais changé.".into(),
                            (false, false) => "I couldn't take it back: is it open somewhere?".into(),
                            (false, true) => "Je n'ai pas pu l'enlever : il est ouvert quelque part ?".into(),
                        });
                    }
                    Some("copy") => {
                        crate::paste::put_text(self.made.words.as_deref().unwrap_or_default());
                        true
                    }
                    Some(_) => true,
                    None => t.elapsed() > Duration::from_secs(if self.made.words.is_some() { 120 } else if self.snip.is_some() { 60 } else { 25 }),
                };
                if left {
                    self.away();
                    self.step = Step::Over;
                }
            }
            Step::Over => {}
        }
        None
    }

    fn finish(&mut self, m: Made, both: Vec<(Frame, String)>, here: &mut Here) {
        let fr = self.fr;
        let t = |en: &str, f: &str| if fr { f } else { en }.to_string();
        let mut parts = vec![];
        let sizes = if m.before > 0 && m.after > 0 && self.files.iter().all(|p| p.is_file()) { format!("{} \u{2192} {}", crafts::heavy(m.before, fr), crafts::heavy(m.after, fr)) } else { String::new() };
        let mut buttons = vec![];
        if let Some(w) = &m.words {
            parts.push(Part::Title(m.text.clone()));
            parts.push(Part::Text(w.clone()));
            buttons = vec![("ok", t("Close", "Fermer"), false), ("copy", t("Copy it", "Copier"), true)];
        } else if !both.is_empty() {
            parts.push(Part::Pictures(both.into_iter().map(|(f, s)| (Rc::new(f), s)).collect()));
            parts.push(Part::Note(m.text.clone()));
        } else if m.ok && !m.files.is_empty() {
            parts.push(Part::Busy(m.text.clone(), sizes, 1.0));
        } else {
            parts.push(Part::Note(m.text.clone()));
            buttons = vec![("ok", t("Okay", "D'accord"), true)];
        }
        let changed = self.snip.is_some() && matches!(self.craft, Craft::CutOut | Craft::Enhance) && m.ok && !m.files.is_empty();
        if changed {
            // the new one is what he holds from now on
            self.was_cut |= self.craft == Craft::CutOut;
            self.files = m.files.clone();
            if let Some(Part::Note(n)) = parts.last_mut() {
                *n = t("Tada! What shall I do with it?", "Tada ! J'en fais quoi ?");
            }
            buttons = vec![("more", t("More", "Plus"), false), ("keep", t("Save", "Enregistrer"), false), ("take", t("Copy", "Copier"), true)];
        } else if self.snip.is_some() {
            if !m.files.is_empty() {
                crate::tasks::made_all(m.files.clone());
                buttons = vec![("ok", t("Close", "Fermer"), false), ("more", t("More", "Plus"), false), ("show", t("Show it", "Montrer"), true)];
            } else if m.words.is_some() {
                buttons.insert(1, ("more", t("More", "Plus"), false));
            } else {
                buttons.insert(0, ("more", t("More", "Plus"), false));
            }
        } else if !m.files.is_empty() {
            crate::tasks::made_all(m.files.clone());
            buttons = vec![("ok", t("Close", "Fermer"), false), ("undo", t("Undo", "Annuler"), false), ("show", t("Show it", "Montrer"), true)];
        }
        if let Some(p) = m.files.first().filter(|_| m.ok) {
            self.icons = crafts::thumb(p, self.size).or_else(|| crate::errand::icon(p, self.size)).into_iter().collect();
            here.fx.burst(CONFETTI, (here.spot.feet.0, here.spot.head.1), 10);
        }
        parts.push(Part::Buttons(buttons));
        self.card(parts, here);
        here.momo.errand_end(m.ok);
        self.made = m;
        self.step = Step::Show(Instant::now());
        self.since = Instant::now();
    }

    /// What he holds, or jumps on, drawn with him.
    pub fn draw(&self, canvas: &mut Canvas, look: &Look, a: &Anim, origin: (f32, f32), body: f32) {
        let at = (look.at.0 - origin.0, look.at.1 - origin.1);
        let secs = self.since.elapsed().as_secs_f32();
        let ease = |t: f32| {
            let t = t.clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let _ = a;
        // in his paws, or on the ground next to him
        let paws = (at.0, at.1 - body * 0.1);
        let ground = (at.0 + body * 0.62, at.1);
        let (p, grow, flat) = match self.step {
            Step::Ask => (paws, ease(secs / 0.25), 0.0),
            // (nothing to work on: it stays where it is)
            Step::Work if matches!(self.craft, Craft::Copy | Craft::Save) => (paws, 1.0, 0.0),
            Step::Work => {
                let k = ease(secs / 0.35);
                let hop = (k * std::f32::consts::PI).sin() * body * 0.2;
                ((paws.0 + (ground.0 - paws.0) * k, paws.1 + (ground.1 - paws.1) * k - hop), 1.0, if k >= 1.0 && !matches!(self.craft, Craft::Read | Craft::Translate) { 0.4 * (secs * 9.0).sin().max(0.0) } else { 0.0 })
            }
            Step::Show(_) if self.snip.is_some() || self.made.ok && !self.made.files.is_empty() => (paws, 1.0, 0.0),
            _ => return,
        };
        for (i, f) in self.icons.iter().enumerate().rev() {
            let o = i as f32 * f.w as f32 * 0.16;
            canvas.draw(
                f,
                &Place { pivot: (f.w as f32 * 0.5, f.h as f32), at: ((p.0 + o).round(), (p.1 - o).round()), sx: grow.max(0.01) * (1.0 + flat * 0.5), sy: grow.max(0.01) * (1.0 - flat), rot: 0.0, nearest: false },
            );
        }
    }
}

fn id(c: Craft) -> &'static str {
    match c {
        Craft::Smaller => "smaller",
        Craft::Fit => "fit",
        Craft::CutOut => "cutout",
        Craft::Enhance => "enhance",
        Craft::Read => "read",
        Craft::Convert => "convert",
        Craft::Zip => "zip",
        Craft::Unzip => "unzip",
        Craft::Tidy => "tidy",
        Craft::Copy => "copy",
        Craft::Save => "save",
        Craft::Pin => "pin",
        Craft::Translate => "translate",
    }
}

fn craft(s: &str) -> Option<Craft> {
    use Craft::*;
    [Smaller, Fit, CutOut, Enhance, Read, Convert, Zip, Unzip, Tidy, Copy, Save, Pin, Translate].into_iter().find(|c| id(*c) == s)
}
