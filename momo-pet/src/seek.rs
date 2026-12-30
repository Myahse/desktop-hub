//! Hide and seek with you, and peekaboo. He hides behind one of your windows or the taskbar and you
//! find him; then you hide: yourself, when he may use the camera, or else your pointer, and he really
//! looks for it (he only sees what is near him).

use crate::brain::store;
use crate::fx::Fx;
use crate::hands::plain;
use crate::pet::{Pet, World};
use crate::sight::{Seen, Sight, Why};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Want {
    /// he hides
    Hide,
    /// you hide
    Seek,
    Look,
    Peekaboo,
    Stop,
}

/// what he waits for a yes or a no to: the camera, and what comes after it; or just your turn
#[derive(Clone, Copy, PartialEq, Debug)]
enum Asked {
    Camera(Want),
    Turn,
}

static WANT: Mutex<Option<Want>> = Mutex::new(None);
static ASKED: Mutex<Option<(Asked, bool, Instant)>> = Mutex::new(None);
static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn want(w: Want) {
    *WANT.lock().unwrap_or_else(|e| e.into_inner()) = Some(w);
}
pub fn wanted() -> Option<Want> {
    WANT.lock().unwrap_or_else(|e| e.into_inner()).take()
}
fn wait(a: Asked, fr: bool) {
    *ASKED.lock().unwrap_or_else(|e| e.into_inner()) = Some((a, fr, Instant::now()));
}
pub fn waiting() -> bool {
    ASKED.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|a| a.2.elapsed() < Duration::from_secs(180))
}
/// the menu, "hide and seek"
pub fn play() {
    want(Want::Hide);
}

pub fn allow(on: bool) {
    let mut s = store();
    s.camera = Some(on);
    s.save();
    drop(s);
    if !on {
        // (whatever looks now, stops)
        want(Want::Stop);
    }
}

fn t(fr: bool, en: &str, f: &str) -> String {
    if fr { f } else { en }.into()
}

fn asks_camera(then: Want, fr: bool) -> String {
    wait(Asked::Camera(then), fr);
    t(fr, "For that I'd look through your camera. It's on only while we play, all I get is where a face is, and no picture is kept or sent. May I? (yes / no)", "Pour ça, je regarderais par ta caméra. Elle n'est allumée que pendant le jeu, je vois seulement où est un visage, et aucune image n'est gardée ni envoyée. Je peux ? (oui / non)")
}

/// What you said to him, when it is about these games.
pub fn asked(text: &str, fr: bool) -> Option<String> {
    let low = plain(text);
    let low = low.trim();
    let pending = ASKED.lock().unwrap_or_else(|e| e.into_inner()).take().filter(|a| a.2.elapsed() < Duration::from_secs(180));
    if let Some((a, fr, _)) = pending {
        let (yes, no) = (crate::tasks::is_yes(text), crate::tasks::is_no(low));
        match a {
            Asked::Camera(then) if yes => {
                allow(true);
                want(then);
                return Some(t(fr, "Yay! Let me open my eyes\u{2026}", "Youpi ! J'ouvre les yeux\u{2026}"));
            }
            Asked::Camera(then) if no => {
                allow(false);
                if then == Want::Seek {
                    want(then);
                    return Some(pointer_rules(fr));
                }
                return Some(t(fr, "Okay, no camera. Say \"you may use the camera\" if you change your mind.", "D'accord, pas de caméra. Dis « tu peux utiliser la caméra » si tu changes d'avis."));
            }
            Asked::Turn if yes => return Some(your_turn(fr)),
            Asked::Turn if no => return Some(t(fr, "Okay! That was fun.", "D'accord ! C'était chouette.")),
            _ => {}
        }
    }
    let is = |v: &[&str]| v.contains(&low);
    if is(&["you may use the camera", "you can use the camera", "you may use my camera", "you can use my camera", "use my camera", "use the camera", "camera on", "tu peux utiliser la camera", "tu peux utiliser ma camera", "utilise la camera", "utilise ma camera"]) {
        allow(true);
        return Some(t(fr, "Thank you! I'll only open it while we play, or when you ask \"can you see me?\". I only get where a face is; no picture is kept or sent. \"No camera\" stops it.", "Merci ! Je ne l'ouvre que pendant nos jeux, ou quand tu demandes « tu me vois ? ». Je sais seulement où est un visage ; aucune image n'est gardée ni envoyée. « Pas de caméra » l'arrête."));
    }
    if is(&["no camera", "camera off", "don t use the camera", "don t use my camera", "stop using the camera", "stop using my camera", "close the camera", "pas de camera", "n utilise pas la camera", "n utilise plus la camera", "n utilise plus ma camera", "ferme la camera"]) {
        allow(false);
        return Some(t(fr, "Okay, my eyes are off the camera.", "D'accord, je ne touche plus à la caméra."));
    }
    let may = store().camera == Some(true);
    if is(&["can you see me", "do you see me", "look at me", "can you see my face", "tu me vois", "est ce que tu me vois", "regarde moi", "tu vois mon visage"]) {
        if !may {
            return Some(asks_camera(Want::Look, fr));
        }
        want(Want::Look);
        return Some(t(fr, "Let me look\u{2026}", "Attends, je regarde\u{2026}"));
    }
    if is(&["peekaboo", "peek a boo", "play peekaboo", "let s play peekaboo", "coucou cache", "joue a coucou cache", "coucou caché"]) {
        if !may {
            return Some(asks_camera(Want::Peekaboo, fr));
        }
        want(Want::Peekaboo);
        return Some(t(fr, "Peekaboo! Hide your face behind your hands, then show it!", "Coucou-caché ! Cache ton visage derrière tes mains, puis montre-le !"));
    }
    if is(&["hide and seek", "let s play hide and seek", "play hide and seek", "play hide and seek with me", "can we play hide and seek", "let s play", "play with me", "cache cache", "on joue a cache cache", "joue a cache cache", "joue avec moi", "on joue"]) {
        want(Want::Hide);
        return Some(t(fr, "Yes! I hide first. Close your eyes\u{2026} no peeking! Click me when you find me.", "Oui ! Je me cache en premier. Ferme les yeux\u{2026} on ne triche pas ! Clique sur moi quand tu me trouves."));
    }
    if is(&["i hide", "i ll hide", "my turn to hide", "you seek", "now you seek", "you search", "find me", "come and find me", "je me cache", "a moi de me cacher", "c est mon tour de me cacher", "cherche moi", "trouve moi"]) {
        return Some(your_turn(fr));
    }
    if ON.load(std::sync::atomic::Ordering::SeqCst) && is(&["stop", "stop playing", "stop the game", "i give up", "give up", "where are you", "come out", "arrete", "arrete de jouer", "j abandonne", "je donne ma langue au chat", "ou es tu", "sors", "montre toi"]) {
        want(Want::Stop);
        return Some(if low.contains("stop") || low.contains("arrete") { t(fr, "Okay, game over!", "D'accord, fin du jeu !") } else { t(fr, "Here I am! I win this one.", "Me voilà ! J'ai gagné cette fois.") });
    }
    None
}

fn pointer_rules(fr: bool) -> String {
    t(fr, "Then hide your pointer! I'll shut my eyes for eight seconds: put it somewhere and don't move it. I can hear it when it moves!", "Alors cache ton pointeur ! Je ferme les yeux huit secondes : pose-le quelque part et n'y touche plus. S'il bouge, je l'entends !")
}

fn your_turn(fr: bool) -> String {
    let may = store().camera;
    if may.is_none() {
        return asks_camera(Want::Seek, fr);
    }
    want(Want::Seek);
    if may == Some(true) {
        t(fr, "I count to ten with my eyes shut. Hide from the camera! Then I look for you.", "Je compte jusqu'à dix, les yeux fermés. Cache-toi de la caméra ! Puis je te cherche.")
    } else {
        pointer_rules(fr)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Stage {
    /// off to his hiding place
    Off,
    Hidden,
    Counting,
    /// he looks through the camera
    Watching,
    /// he gave up; and there you are?
    GaveUp,
    /// he goes about looking for the pointer
    Searching,
    Look,
    Peekaboo,
}

pub struct Game {
    stage: Stage,
    since: Instant,
    fr: bool,
    sight: Option<Sight>,
    /// how long he has seen you, or not, without a break
    held: f32,
    n: u32,
    /// where the pointer was when he opened his eyes; what he has searched
    pointer: (f32, f32),
    been: Vec<(isize, i32)>,
    heard: Option<Instant>,
    shown: bool,
}

/// What came of it this time: words for his bubble, and whether that was the end.
pub struct Out {
    pub say: Option<String>,
    pub over: bool,
}

impl Game {
    pub fn new(w: Want, fr: bool, momo: &mut Pet) -> Option<Game> {
        let stage = match w {
            Want::Hide => Stage::Off,
            Want::Seek => Stage::Counting,
            Want::Look => Stage::Look,
            Want::Peekaboo => Stage::Peekaboo,
            Want::Stop => return None,
        };
        let camera = store().camera == Some(true) && w != Want::Hide;
        if !camera && matches!(w, Want::Look | Want::Peekaboo) {
            return None;
        }
        let sight = if camera { Sight::open() } else { None };
        momo.game_start();
        ON.store(true, std::sync::atomic::Ordering::SeqCst);
        Some(Game { stage, since: Instant::now(), fr, sight, held: 0.0, n: 0, pointer: (0.0, 0.0), been: vec![], heard: None, shown: false })
    }

    /// Is the camera on?
    pub fn looks(&self) -> bool {
        self.sight.is_some()
    }

    /// Where your face is from him, while he looks through the camera (-1..1, y up).
    pub fn face(&self) -> Option<(f32, f32)> {
        match self.sight.as_ref()?.seen() {
            // (the camera sees you the other way round)
            Seen::Face(x, y, _) if self.stage != Stage::Counting => Some((1.0 - 2.0 * x, 1.0 - 2.0 * y)),
            _ => None,
        }
    }

    fn to(&mut self, s: Stage) {
        self.stage = s;
        self.since = Instant::now();
        self.held = 0.0;
        self.n = 0;
        self.shown = false;
    }

    fn no(&self, why: Why) -> String {
        match why {
            Why::Denied => t(self.fr, "Windows keeps the camera from me. In Settings, Privacy & security, Camera, switch on \"Let desktop apps access your camera\". Then ask me again!", "Windows me refuse la caméra. Dans Paramètres, Confidentialité et sécurité, Caméra, active « Autoriser les applications de bureau à accéder à votre caméra ». Puis redemande-moi !"),
            Why::None => t(self.fr, "I can't find a camera on this computer.", "Je ne trouve pas de caméra sur cet ordinateur."),
            Why::Busy => t(self.fr, "The camera won't open. Maybe another app is using it?", "La caméra ne s'ouvre pas. Une autre appli s'en sert peut-être ?"),
        }
    }

    pub fn end(&mut self, momo: &mut Pet) {
        self.sight = None;
        ON.store(false, std::sync::atomic::Ordering::SeqCst);
        momo.game_end();
    }

    /// Every frame. `open`: his bubble is open.
    pub fn tick(&mut self, momo: &mut Pet, fx: &mut Fx, w: &World, dt: f32, k: f32) -> Out {
        let fr = self.fr;
        let secs = self.since.elapsed().as_secs_f32();
        let go = Out { say: None, over: false };
        let end = |s: String| Out { say: Some(s), over: true };
        // (lifted up in the middle of it: found, or a break)
        if momo.is_held() && !matches!(self.stage, Stage::Off | Stage::Hidden) {
            return Out { say: None, over: true };
        }
        let seen = self.sight.as_ref().map(|s| s.seen());
        if let Some(Seen::No(why)) = &seen {
            let s = self.no(*why);
            return end(s);
        }
        match self.stage {
            Stage::Off => {
                if momo.hidden() {
                    self.to(Stage::Hidden);
                } else if secs > 20.0 {
                    return end(t(fr, "I can't find a good place to hide. Open a window or two and ask me again!", "Je ne trouve pas de bonne cachette. Ouvre une ou deux fenêtres et redemande-moi !"));
                } else if momo.can_play() && !momo.on_his_way() && (self.n == 0 || secs > 2.5 * self.n as f32) {
                    self.n += 1;
                    momo.game_hide(w, self.n > 2);
                }
                go
            }
            Stage::Hidden => {
                if momo.caught() || momo.is_held() {
                    wins(true);
                    fx.burst(crate::fx::CONFETTI, (momo.x, momo.y), 22);
                    momo.game_do(&["surprised", "laugh"]);
                    wait(Asked::Turn, fr);
                    let s = secs.max(1.0) as u32;
                    return end(if fr { format!("Trouvé en {s} secondes ! Bravo. À toi de te cacher ? (oui / non)") } else { format!("You found me in {s} seconds! Well done. Your turn to hide? (yes / no)") });
                }
                // he can't keep still for ever: the longer it takes, the more he shows
                momo.game_pace(if secs < 25.0 { 1.8 } else if secs < 60.0 { 0.9 } else { 0.35 });
                if secs > 120.0 {
                    wins(false);
                    wait(Asked::Turn, fr);
                    return end(t(fr, "Two minutes! I win! I was here all along. Your turn to hide? (yes / no)", "Deux minutes ! J'ai gagné ! J'étais là depuis le début. À toi de te cacher ? (oui / non)"));
                }
                go
            }
            Stage::Counting => {
                let most = if self.sight.is_some() { 10 } else { 8 };
                if momo.can_play() && !self.shown {
                    self.shown = true;
                    self.since = Instant::now();
                    momo.game_do(&["count"]);
                    return go;
                }
                if !self.shown {
                    return Out { say: None, over: secs > 12.0 };
                }
                let i = secs as u32 + 1;
                if i > most {
                    fx.sign(if fr { "J'arrive !" } else { "Here I come!" }, 1.6);
                    self.pointer = w.cursor;
                    self.to(if self.sight.is_some() { Stage::Watching } else { Stage::Searching });
                    momo.game_do(&["surprised"]);
                    return go;
                }
                if i != self.n {
                    self.n = i;
                    fx.sign(&i.to_string(), 1.1);
                }
                momo.game_keep("count");
                go
            }
            Stage::Watching => {
                momo.game_keep("seek");
                let face = matches!(seen, Some(Seen::Face(..)));
                self.held = if face { self.held + dt } else { 0.0 };
                if seen == Some(Seen::Wait) {
                    self.since = Instant::now();
                    return go;
                }
                // (a shadow that looks like a face for a moment is nobody)
                if self.held > 0.5 {
                    wins(false);
                    momo.game_do(&["point", "laugh"]);
                    fx.burst(&["star", "spark"], (momo.x, momo.y), 14);
                    return end(if secs < 3.0 { t(fr, "Found you! You didn't even hide!", "Trouvé ! Tu ne t'es même pas caché !") } else if fr { format!("Je te vois ! Trouvé en {} secondes !", secs as u32) } else { format!("I see you! Found you in {} seconds!", secs as u32) });
                }
                if secs > 35.0 {
                    self.to(Stage::GaveUp);
                    momo.game_do(&["shrug", "look_around"]);
                    wins(true);
                    return Out { say: Some(t(fr, "I give up, you win! Where are you? Come out!", "J'abandonne, tu as gagné ! Où es-tu ? Sors de là !")), over: false };
                }
                go
            }
            Stage::GaveUp => {
                self.held = if matches!(seen, Some(Seen::Face(..))) { self.held + dt } else { 0.0 };
                if self.held > 0.5 {
                    momo.game_do(&["surprised", "clap"]);
                    return end(t(fr, "There you are! What a hiding place!", "Te voilà ! Quelle cachette !"));
                }
                momo.game_keep("look_around");
                Out { say: None, over: secs > 25.0 }
            }
            Stage::Searching => {
                let (cx, cy) = w.cursor;
                let eyes = (momo.x, momo.y - 90.0 * k);
                let far = (cx - eyes.0).hypot(cy - eyes.1);
                self.held = if far < 270.0 * k && momo.can_play() { self.held + dt } else { 0.0 };
                if self.held > 0.35 {
                    wins(false);
                    momo.game_do(&["point", "giggle"]);
                    fx.burst(&["star", "spark"], (cx, cy), 14);
                    return end(if fr { format!("Le voilà, ton pointeur ! Trouvé en {} secondes !", secs as u32) } else { format!("There's your pointer! Found it in {} seconds!", secs as u32) });
                }
                if secs > 45.0 {
                    wins(true);
                    momo.game_do(&["shrug", "bow"]);
                    return end(t(fr, "I give up! You win. Where did you put it?", "J'abandonne ! Tu as gagné. Tu l'as mis où ?"));
                }
                // it moved: he heard that
                if (cx - self.pointer.0).hypot(cy - self.pointer.1) > 40.0 * k && self.heard.is_none_or(|h| h.elapsed() > Duration::from_secs(4)) {
                    self.heard = Some(Instant::now());
                    self.pointer = (cx, cy);
                    fx.sign(if fr { "J'ai entendu !" } else { "I heard that!" }, 1.8);
                    momo.game_go(w, Some((cx, cy)), &mut self.been);
                    return go;
                }
                if momo.can_play() && !momo.on_his_way() {
                    if momo.game_there() {
                        momo.game_do(&["seek"]);
                    } else if momo.errand_did() {
                        momo.game_go(w, None, &mut self.been);
                    }
                }
                go
            }
            Stage::Look => match seen {
                Some(Seen::Face(x, y, wide)) => {
                    self.held += dt;
                    if self.held < 0.4 {
                        return go;
                    }
                    momo.game_do(&["surprised", "wave"]);
                    let near = wide > 0.38;
                    let where_ = if near { t(fr, "really close", "tout près") } else if y > 0.68 { t(fr, "down low", "tout en bas") } else if x < 0.33 { t(fr, "to my left", "à ma gauche") } else if x > 0.67 { t(fr, "to my right", "à ma droite") } else { t(fr, "right in front of me", "juste en face de moi") };
                    end(if fr { format!("Oui, je vois un visage, {where_} ! Coucou !") } else { format!("Yes, I see a face, {where_}! Hello!") })
                }
                _ if secs > 12.0 => {
                    momo.game_do(&["shrug"]);
                    end(t(fr, "I don't see anybody. Is it dark, or is the camera covered?", "Je ne vois personne. Il fait sombre, ou la caméra est cachée ?"))
                }
                _ => {
                    self.held = 0.0;
                    momo.game_keep("seek");
                    go
                }
            },
            Stage::Peekaboo => {
                // gone: he wonders. There again: boo!
                let face = match seen {
                    Some(Seen::Face(..)) => true,
                    Some(Seen::Nobody) => false,
                    _ => return go,
                };
                self.held = if face != self.shown { self.held + dt } else { 0.0 };
                if self.held > 0.3 {
                    self.shown = face;
                    self.held = 0.0;
                    if face {
                        self.n += 1;
                        momo.game_do(&[["tada", "laugh", "spin", "cheer"][self.n as usize % 4]]);
                        fx.sign(if fr { "Coucou !" } else { "Peekaboo!" }, 1.6);
                        fx.burst(&["star", "heart", "spark"], (momo.x, momo.y - 60.0 * k), 10);
                    } else {
                        momo.game_do(&["look_around"]);
                        fx.sign(if fr { "Où es-tu ?" } else { "Where are you?" }, 2.5);
                    }
                }
                if secs > 60.0 || self.n > 7 {
                    momo.game_do(&["bow"]);
                    return end(t(fr, "Hihi, I love that game! Again another time!", "Hihi, j'adore ce jeu ! On recommence une autre fois !"));
                }
                go
            }
        }
    }
}

fn wins(you: bool) {
    if cfg!(test) {
        return;
    }
    let mut s = store();
    if you {
        s.seek_you += 1;
    } else {
        s.seek_me += 1;
    }
    s.save();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn he_hears_that_you_want_to_play() {
        assert!(asked("Let's play hide and seek!", false).unwrap().contains("hide first"));
        assert_eq!(wanted(), Some(Want::Hide));
        for t in ["play zuma", "hide the taskbar", "find my holiday pictures", "open the camera app", "look at my text", "stop the music"] {
            assert_eq!(asked(t, false), None, "{t}");
        }
        assert_eq!(wanted(), None);
    }

    fn world(cursor: (f32, f32)) -> World {
        use crate::pet::{Ground, Spot};
        let floor = Ground::floor(1000.0, 0.0, 1900.0);
        let mut win = floor;
        (win.id, win.kind, win.y, win.bottom, win.x0, win.x1) = (7, Spot::Window, 700.0, 960.0, 300.0, 1000.0);
        (win.wall_l, win.wall_r) = (Some(300.0), Some(1000.0));
        World {
            floor, ledges: vec![win], caret: None, cursor, user_idle: 1.0, night: false, music: 0.0, beat: false, music_at: None, video: false,
            typing: 0.0, typing_in: None, sent: false, message: None, fg: None, fg_changed: false, page_changed: false, music_app: None, perch_new: false, perching: false,
        }
    }

    fn at(stage: Stage, cursor: (f32, f32)) -> Game {
        Game { stage, since: Instant::now(), fr: false, sight: None, held: 0.0, n: 0, pointer: cursor, been: vec![], heard: None, shown: false }
    }

    /// Whole rounds, on a make-believe desktop: he gets out of sight and is found by a click; he goes and
    /// finds the pointer.
    #[test]
    fn a_round_of_hide_and_seek() {
        let anims = crate::anim::all(150.0);
        let dt = 1.0 / 30.0;
        let mut places = std::collections::HashSet::new();
        for i in 0..12 {
            let mut p = Pet::new(&anims, 150.0, 1.0, 200.0 + i as f32 * 120.0, 990.0, Default::default());
            for _ in 0..i * 17 {
                p.rand();
            }
            let (mut fx, w) = (Fx::new(1.0), world((1800.0, 100.0)));
            for _ in 0..60 {
                p.update(&anims, &w, dt);
            }
            p.game_start();
            let mut g = at(Stage::Off, w.cursor);
            let (mut hid, mut found) = (None, false);
            for f in 0..3000 {
                p.update(&anims, &w, dt);
                let o = g.tick(&mut p, &mut fx, &w, dt, 1.0);
                if g.stage == Stage::Hidden && hid.is_none() {
                    hid = Some(f);
                    places.insert(p.on_what());
                }
                // he stays there until he is found
                if hid.is_some_and(|h| f == h + 900) {
                    assert!(p.hidden(), "he came out by himself");
                    p.poke();
                }
                if o.over {
                    found = o.say.is_some_and(|s| s.contains("You found me"));
                    break;
                }
            }
            assert!(hid.is_some() && found, "round {i}: hid {hid:?}, found {found}");
            g.end(&mut p);
            for _ in 0..90 {
                p.update(&anims, &w, dt);
            }
            assert!(!p.hidden());

            // and now he looks for the pointer
            let w = world([(1500.0, 940.0), (600.0, 620.0), (60.0, 900.0)][i % 3]);
            p.game_start();
            let mut g = at(Stage::Searching, w.cursor);
            let end = (0..4500).find_map(|f| {
                p.update(&anims, &w, dt);
                g.tick(&mut p, &mut fx, &w, dt, 1.0).say.map(|s| (f as f32 * dt, s))
            });
            let (secs, said) = end.expect("he never found it");
            println!("pointer {:?}: {secs:.0} s", w.cursor);
            assert!(said.contains("pointer"), "{said}");
        }
        assert!(places.len() > 1, "always the same hiding place: {places:?}");
    }
}
