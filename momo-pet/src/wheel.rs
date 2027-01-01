//! The wheel: what a right-click on Momo, on his friend or on a pinned picture opens. It is the same ring of
//! choices as around his paws (glass.rs). What doesn't fit in one turn is behind a choice that opens the next
//! wheel, with a way back. Esc, a click beside it, or half a minute without the mouse closes it.

use crate::glass::{Choice, Glass};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE, VK_LBUTTON, VK_RBUTTON};
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

/// You last spoke French with him.
pub static FR: AtomicBool = AtomicBool::new(false);

/// more than this is too narrow to read
pub const MOST: usize = 8;
const IDS: [&str; MOST] = ["0", "1", "2", "3", "4", "5", "6", "7"];
const BACK: u32 = u32::MAX;
const SHUT: u32 = u32::MAX - 1;

#[derive(Clone)]
pub struct Item {
    cmd: u32,
    icon: char,
    label: &'static str,
    /// a switch: how it stands
    on: Option<bool>,
    /// the next wheel
    more: Vec<Item>,
}

fn t(en: &'static str, fr: &'static str) -> &'static str {
    if FR.load(Ordering::Relaxed) { fr } else { en }
}

fn item(cmd: u32, icon: char, en: &'static str, fr: &'static str) -> Item {
    Item { cmd, icon, label: t(en, fr), on: None, more: vec![] }
}

fn switch(cmd: u32, icon: char, en: &'static str, fr: &'static str, on: bool) -> Item {
    Item { on: Some(on), ..item(cmd, icon, en, fr) }
}

fn group(icon: char, en: &'static str, fr: &'static str, mut more: Vec<Item>) -> Item {
    more.push(item(BACK, '\u{E72B}', "Back", "Retour"));
    Item { more, ..item(0, icon, en, fr) }
}

fn shut() -> Item {
    item(SHUT, '\u{E711}', "Close", "Fermer")
}

/// How his switches stand.
#[derive(Clone, Copy, Default)]
pub struct Now {
    pub folders: bool,
    pub watch: bool,
    pub talk: bool,
    /// his own voice: it is there and on, there and off, or on its way (none: to be fetched)
    pub voice: Option<bool>,
    pub coming: bool,
    pub clothes: bool,
    pub helps: bool,
    pub curious: bool,
    pub practises: bool,
    pub studying: bool,
    pub friend: bool,
}

/// Momo's (the numbers are what main.rs does).
pub fn momo(n: Now) -> Vec<Item> {
    let voice = match n.voice {
        Some(on) => switch(37, '\u{E720}', "Natural voice", "Voix naturelle", on),
        None if n.coming => item(0, '\u{E896}', "Voice on its way", "Voix en route"),
        None => item(37, '\u{E896}', "Get his voice (130 MB)", "Avoir sa voix (130 Mo)"),
    };
    vec![
        item(20, '\u{E8BD}', "Talk", "Parler"),
        item(38, '\u{E7A8}', "Snip", "Capture"),
        group('\u{E82F}', "Help me", "Aide-moi", vec![
            item(25, '\u{E7F4}', "Check my PC", "Vérifier mon PC"),
            item(28, '\u{E70F}', "Fix my writing", "Corriger mon texte"),
            item(29, '\u{E721}', "What matters here", "L'essentiel ici"),
            if n.studying { item(27, '\u{E71A}', "Stop studying", "Arrêter l'étude") } else { item(27, '\u{E7BE}', "Study mode", "Mode étude") },
            item(21, '\u{E82D}', "What I remember", "Ce que je retiens"),
            item(32, '\u{E945}', "Training room", "Entraînement"),
        ]),
        group('\u{E76E}', "Moves", "Gestes", vec![
            item(1, '\u{E76E}', "Wave", "Coucou"),
            item(2, '\u{E74A}', "Jump", "Saute"),
            item(3, '\u{E8D6}', "Dance", "Danse"),
            item(10, '\u{EC4F}', "Guitar", "Guitare"),
            item(12, '\u{E7F6}', "Headphones", "Casque"),
            item(13, '\u{ED56}', "Snack", "Goûter"),
            item(14, '\u{EC32}', "Coffee", "Café"),
        ]),
        group('\u{E7FC}', "Play", "Jouer", vec![
            item(5, '\u{E890}', "Hide and seek", "Cache-cache"),
            item(35, '\u{E716}', "With his friend", "Avec son ami"),
            item(34, '\u{E768}', "Show your moves", "Montre tes figures"),
            item(39, '\u{E70F}', "Draw something", "Dessine"),
            item(40, '\u{E890}', "Peek out", "Coucou caché"),
            item(41, '\u{E721}', "Look in this app", "Loupe sur l'appli"),
            item(4, '\u{E708}', "Nap time", "Sieste"),
        ]),
        group('\u{E771}', "Look", "Style", vec![
            item(33, '\u{E790}', "Change his look", "Changer son style"),
            switch(15, '\u{E734}', "Christmas clothes", "Habits de Noël", n.clothes),
            item(11, '\u{E7B3}', "Glasses on", "Lunettes"),
        ]),
        group('\u{E713}', "Settings", "Réglages", vec![
            switch(22, '\u{E7B3}', "Reads screen, messages", "Lit écran et messages", n.watch),
            switch(24, '\u{E767}', "Talks out loud", "Parle à voix haute", n.talk),
            voice,
            switch(26, '\u{E82F}', "Helps by himself", "Aide de lui-même", n.helps),
            switch(30, '\u{E9CE}', "Curious", "Curieux", n.curious),
            switch(31, '\u{E823}', "Practises alone", "S'entraîne seul", n.practises),
            group('\u{E712}', "More", "Plus", vec![
                switch(7, '\u{E838}', "May open folders", "Peut ouvrir des dossiers", n.folders),
                switch(36, '\u{E80F}', "His friend lives here", "Son ami vit ici", n.friend),
                item(6, '\u{E946}', "About Momo", "À propos"),
                item(9, '\u{E7E8}', "Bye Momo (quit)", "Au revoir (quitter)"),
            ]),
        ]),
        shut(),
    ]
}

/// His friend's (the numbers are what friend.rs does).
pub fn friend() -> Vec<Item> {
    vec![
        group('\u{E716}', "With Momo", "Avec Momo", vec![
            item(1, '\u{E805}', "Play tag", "Jouer à chat"),
            item(2, '\u{E890}', "Hide and seek", "Cache-cache"),
            item(3, '\u{E8D6}', "Dance", "Danser"),
            item(4, '\u{E7BE}', "Practise", "S'entraîner"),
            item(7, '\u{E774}', "Ball", "Ballon"),
            item(8, '\u{E74A}', "Ride on his head", "Sur sa tête"),
            item(9, '\u{E737}', "Climb a window", "Grimper une fenêtre"),
        ]),
        group('\u{E90E}', "Taskbar", "Barre des tâches", vec![
            item(11, '\u{E8D6}', "Piano", "Piano"),
            item(12, '\u{E898}', "Pull out an icon", "Sortir une icône"),
            item(16, '\u{E76E}', "A wave", "Une vague"),
            item(17, '\u{E896}', "Jump icons down", "Taper les icônes"),
            item(18, '\u{E8AB}', "Tug-of-war", "Tir à la corde"),
            item(19, '\u{E945}', "Sled", "Luge"),
            item(20, '\u{E81E}', "Tower", "Tour"),
        ]),
        group('\u{E7F4}', "Desktop", "Bureau", vec![
            item(10, '\u{E768}', "Play with an icon", "Jouer avec une icône"),
            item(13, '\u{E74D}', "Paper in the bin", "Papier à la corbeille"),
            item(14, '\u{E774}', "Ball at the island", "Ballon sur l'île"),
            item(15, '\u{E74A}', "Bounce on a widget", "Rebondir sur un widget"),
            item(25, '\u{E70F}', "Draw something", "Dessiner"),
            item(26, '\u{E890}', "Peek out", "Coucou caché"),
            item(27, '\u{E721}', "Look in this app", "Loupe sur l'appli"),
        ]),
        group('\u{E737}', "App in front", "App devant", vec![
            item(21, '\u{E74A}', "Climb up it", "L'escalader"),
            item(22, '\u{E7FC}', "Squash in it", "Squash dedans"),
            item(23, '\u{E74B}', "Slide down it", "Glisser dessus"),
            item(24, '\u{E7BA}', "Forbidden button", "Bouton interdit"),
        ]),
        item(5, '\u{E771}', "Another look", "Autre style"),
        item(6, '\u{E80F}', "Go home", "Rentrer"),
        shut(),
    ]
}

/// A pinned picture's (pins.rs).
pub fn pin() -> Vec<Item> {
    vec![item(1, '\u{E8C8}', "Copy", "Copier"), item(2, '\u{E74E}', "Save", "Enregistrer"), item(3, '\u{E77A}', "Unpin", "Détacher"), shut()]
}

pub struct Wheel {
    glass: Option<Glass>,
    old: Option<Glass>,
    at: (f32, f32),
    all: Vec<Item>,
    /// the way to the wheel that is open
    path: Vec<usize>,
    /// the mouse was last on it then
    near: Instant,
    /// a button of the mouse was last down then
    down: Option<Instant>,
    told: bool,
}

impl Wheel {
    /// `at`: its middle.
    pub fn new(all: Vec<Item>, at: (f32, f32)) -> Option<Wheel> {
        let mut w = Wheel { glass: None, old: None, at, all, path: vec![], near: Instant::now(), down: Some(Instant::now()), told: false };
        w.open();
        w.glass.is_some().then_some(w)
    }

    fn here(&self) -> &[Item] {
        let mut v = &self.all;
        for i in &self.path {
            v = &v[*i].more;
        }
        v
    }

    fn open(&mut self) {
        // (the one before is off the screen first: the glass shows what is behind it)
        if self.glass.take().is_some() {
            let _ = unsafe { windows::Win32::Graphics::Dwm::DwmFlush() };
        }
        let all = self.here().iter().zip(IDS).map(|(i, id)| Choice { id, icon: i.icon, label: i.label.into(), on: i.on }).collect();
        self.glass = Glass::ring(all, self.at);
        self.near = Instant::now();
    }

    pub fn leave(&mut self) {
        if let Some(mut g) = self.glass.take() {
            g.leave();
            self.old = Some(g);
        }
    }

    /// It is closing.
    pub fn left(&self) -> bool {
        self.glass.is_none()
    }

    /// It closes: true once.
    pub fn over(&mut self) -> bool {
        self.glass.is_none() && !std::mem::replace(&mut self.told, true)
    }

    /// It is closed. (Not before the click that closed it is over: it would open it again.)
    pub fn gone(&self) -> bool {
        self.glass.is_none() && self.old.is_none() && self.down.is_none_or(|d| d.elapsed() > Duration::from_millis(150))
    }

    /// Every frame: the number of what you chose, once.
    pub fn tick(&mut self) -> Option<u32> {
        if let Some(g) = &mut self.old {
            g.tick();
            if g.gone() {
                self.old = None;
            }
        }
        let pressed = unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0 || GetAsyncKeyState(VK_RBUTTON.0 as i32) < 0 };
        let fresh = pressed && self.down.is_none_or(|d| d.elapsed() > Duration::from_millis(60));
        if pressed {
            self.down = Some(Instant::now());
        }
        let g = self.glass.as_mut()?;
        let clicked = g.tick();
        let mut p = POINT::default();
        let _ = unsafe { GetCursorPos(&mut p) };
        let on = g.on(p.x, p.y);
        if on {
            self.near = Instant::now();
        }
        if let Some(i) = clicked.and_then(|c| IDS.iter().position(|x| *x == c)) {
            return self.choose(i);
        }
        if fresh && !on || unsafe { GetAsyncKeyState(VK_ESCAPE.0 as i32) } < 0 || self.near.elapsed() > Duration::from_secs(30) {
            self.leave();
        }
        None
    }

    fn choose(&mut self, i: usize) -> Option<u32> {
        let it = self.here().get(i)?.clone();
        if !it.more.is_empty() {
            self.path.push(i);
            self.open();
            return None;
        }
        if it.cmd == BACK {
            self.path.pop();
            self.open();
            return None;
        }
        self.leave();
        (it.cmd != SHUT && it.cmd != 0).then_some(it.cmd)
    }
}

/// Every wheel there is, to look at (--cards).
pub fn pictures() -> Vec<Glass> {
    fn all(v: &[Item], out: &mut Vec<Glass>) {
        out.extend(Glass::ring(v.iter().zip(IDS).map(|(i, id)| Choice { id, icon: i.icon, label: i.label.into(), on: i.on }).collect(), (900.0, 900.0)));
        v.iter().filter(|i| !i.more.is_empty()).for_each(|i| all(&i.more, out));
    }
    let mut out = vec![];
    FR.store(std::env::var_os("MOMO_FR").is_some(), Ordering::Relaxed);
    all(&momo(Now { talk: true, voice: Some(true), folders: true, friend: true, ..Default::default() }), &mut out);
    all(&friend(), &mut out);
    all(&pin(), &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walk(v: &[Item], deep: usize, out: &mut Vec<u32>) {
        assert!((2..=MOST).contains(&v.len()) && deep < 4, "{}", v.len());
        assert!(v.iter().filter(|i| matches!(i.cmd, BACK | SHUT)).count() == 1);
        for i in v {
            assert!(!i.label.is_empty() && (i.more.is_empty() || i.cmd == 0));
            if i.more.is_empty() { out.push(i.cmd) } else { walk(&i.more, deep + 1, out) }
        }
    }

    fn numbers(v: &[Item]) -> Vec<u32> {
        let mut out = vec![];
        walk(v, 0, &mut out);
        out.retain(|c| *c < SHUT);
        out.sort();
        out
    }

    #[test]
    fn nothing_of_the_old_menus_is_lost() {
        // (each of them once)
        assert_eq!(numbers(&momo(Now::default())), [1, 2, 3, 4, 5, 6, 7, 9, 10, 11, 12, 13, 14, 15, 20, 21, 22, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41]);
        assert_eq!(numbers(&friend()), (1..=27).collect::<Vec<_>>());
        assert_eq!(numbers(&pin()), [1, 2, 3]);
    }

    #[test]
    fn goes_in_and_back() {
        let all = momo(Now::default());
        let play = all.iter().position(|i| i.label == t("Play", "Jouer")).unwrap();
        let mut w = Wheel { glass: None, old: None, at: (0.0, 0.0), all, path: vec![], near: Instant::now(), down: None, told: false };
        // (without its window: only the way through it)
        w.path.push(play);
        assert_eq!(w.here()[0].cmd, 5);
        assert_eq!(w.choose(0), Some(5));
        assert_eq!(w.here().last().unwrap().cmd, BACK);
        w.path.pop();
        let last = w.here().len() - 1;
        assert_eq!(w.choose(last), None);
        assert!(w.gone());
        assert!(w.over() && !w.over());
    }
}
