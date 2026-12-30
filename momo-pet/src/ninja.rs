//! "Play Mini Ninjas": Momo plays your own Mini Ninjas while you work: out of sight, without a sound, never taking your
//! keyboard or mouse. One small file of his stands next to the game (xinput1_3.dll, from ../ninja: his controller and
//! his eyes); no file of the game is changed, and "remove your Mini Ninjas helper" takes it away again. He plays in
//! the second profile only, and closes the game when he stops. Nothing leaves the PC.

use crate::brain::{say, Said};
use crate::ninja_hands::{self as hands, Hands, Link, Mem, Pic, A, B, DOWN, LEFT, RIGHT, START, STOP, UP};
use crate::ninja_mind::{film, Mind, Play};
use crate::zuma_hands::{ask, libraries, steam, Ask};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNOACTIVATE;

static ON: AtomicBool = AtomicBool::new(false);
static NOW: Mutex<Option<Trained>> = Mutex::new(None);

const GAME: &str = "ninja.exe";
const HELPER: (&str, &[u8]) = ("xinput1_3.dll", include_bytes!("../ninja/xinput1_3.dll"));

fn desk() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("MomoPet").join("ninja"))
}

fn folder() -> Option<PathBuf> {
    let steam = steam()?;
    let list = std::fs::read_to_string(steam.join("steamapps").join("libraryfolders.vdf")).unwrap_or_default();
    std::iter::once(steam).chain(libraries(&list)).map(|l| l.join("steamapps").join("common").join("Mini Ninjas")).find(|p| p.join(GAME).is_file())
}

/// Is that file his own? (somebody else's, of another mod, stays as it is)
fn his(bytes: &[u8]) -> bool {
    bytes.windows(9).any(|w| w == b"MomoNinja")
}

fn put(dir: &Path) -> Result<(), bool> {
    let f = dir.join(HELPER.0);
    match std::fs::read(&f) {
        Ok(b) if b == HELPER.1 => return Ok(()),
        Ok(b) if !his(&b) => return Err(true),
        _ => {}
    }
    std::fs::write(f, HELPER.1).map_err(|_| false)
}

fn take_out(dir: &Path) -> bool {
    let f = dir.join(HELPER.0);
    match std::fs::read(&f) {
        Ok(b) if his(&b) => std::fs::remove_file(f).is_ok(),
        _ => true,
    }
}

/// The game's saved profiles, copied once before he plays the first time.
fn keep_progress(from: &Path, to: &Path) -> bool {
    if to.is_file() || !from.is_file() {
        return true;
    }
    let half = to.with_extension("half");
    to.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok()) && std::fs::copy(from, &half).is_ok() && std::fs::rename(&half, to).is_ok()
}

pub fn stop() {
    STOP.store(true, Ordering::SeqCst);
}

/// Momo himself ends: his game must not stay behind where nobody sees it.
pub fn let_go() {
    if ON.load(Ordering::SeqCst) {
        stop();
        close();
    }
}

/// Closes the game he started himself, never one of yours.
fn close() {
    let Some(pid) = Link::open().filter(|l| l.his()).and_then(|l| l.pid()) else { return };
    unsafe {
        if let Ok(p) = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, pid) {
            let _ = TerminateProcess(p, 0);
            WaitForSingleObject(p, 5000);
            let _ = CloseHandle(p);
        }
    }
}

pub fn plays() -> bool {
    ON.load(Ordering::SeqCst)
}

/// He went by himself, since when; and from when he may go again.
static ALONE: Mutex<Option<Instant>> = Mutex::new(None);
static NEXT: Mutex<Option<Instant>> = Mutex::new(None);
const A_VISIT: Duration = Duration::from_secs(25 * 60);
/// how he stood when he left
static WAS: Mutex<Option<Trained>> = Mutex::new(None);

/// The game is there, and you know which profile is his.
pub fn ready() -> bool {
    folder().is_some() && desk().is_some_and(|d| d.join("profile").is_file())
}

/// You don't want him to go by himself any more.
pub fn come_back() {
    if ALONE.lock().unwrap_or_else(|e| e.into_inner()).is_some() {
        stop();
    }
}

/// Now and then: off to his game by himself, when you allowed it and nothing else needs the computer;
/// and back in time. True when he just left.
pub fn by_himself(may: bool, calm: bool) -> bool {
    let power = crate::life::battery().is_none_or(|b| b.1);
    let mut a = ALONE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(t) = *a {
        if !plays() {
            *a = None;
            drop(a);
            // was it worth it? Then he goes again sooner
            if let Some(was) = WAS.lock().unwrap_or_else(|e| e.into_inner()).take() {
                let now = trained();
                let gain = (now.goals.saturating_sub(was.goals) as f32 + now.won.saturating_sub(was.won) as f32 * 0.3 + now.steps.saturating_sub(was.steps) as f32 * 0.01).min(1.0);
                crate::will::did(crate::will::Act::Ninja, gain, crate::notes::now().div_euclid(1440));
            }
            *NEXT.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now() + crate::will::away());
            return false;
        } else if t.elapsed() > A_VISIT || !power || !may {
            stop();
        }
        return false;
    }
    let mut next = NEXT.lock().unwrap_or_else(|e| e.into_inner());
    // (not in the first quarter of an hour)
    let since = next.get_or_insert_with(|| Instant::now() + Duration::from_secs(900));
    if !may || !calm || !power || plays() || Instant::now() < *since || !ready() || crate::pc::big_game() || crate::pc::runs(GAME) || crate::broforce::plays() {
        return false;
    }
    *since = Instant::now() + crate::will::away();
    *a = Some(Instant::now());
    *WAS.lock().unwrap_or_else(|e| e.into_inner()) = Some(trained());
    drop((a, next));
    let _ = asked("play mini ninjas", false);
    if !plays() {
        *ALONE.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
    plays()
}

/// How it goes, over all the days.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trained {
    pub minutes: u32,
    pub goals: u32,
    pub won: u32,
    pub steps: u32,
    /// what the game asks for now
    pub goal: Option<String>,
}

fn sum(m: &Mind, goal: Option<String>) -> Trained {
    Trained { minutes: m.minutes as u32, goals: m.goals, won: m.moves.values().map(|m| m.1).sum(), steps: m.maps.values().map(|m| m.ways.len() as u32).sum(), goal }
}

pub fn trained() -> Trained {
    let mut now = NOW.lock().unwrap_or_else(|e| e.into_inner());
    now.get_or_insert_with(|| {
        let text = desk().and_then(|d| std::fs::read_to_string(d.join("mind.json")).ok());
        text.map(|t| sum(&Mind::read(&t, ""), None)).unwrap_or_default()
    })
    .clone()
}

/// What he sees now, for his training room.
pub fn seen() -> Option<Arc<Pic>> {
    plays().then(hands::seen).flatten()
}

fn about(low: &[&str]) -> bool {
    low.contains(&"ninjas") || low.windows(2).any(|w| w == ["mini", "ninja"])
}

/// "remove your Mini Ninjas helper"
fn wants_out(w: &[&str]) -> bool {
    about(w) && w.len() <= 10 && w.iter().any(|x| ["remove", "delete", "enleve", "supprime", "retire"].contains(x)) && w.iter().any(|x| ["helper", "helpers", "file", "files", "fichier", "fichiers", "assistant", "aide"].contains(x))
}

/// "train in Mini Ninjas", "entraîne-toi à Mini Ninjas"
fn wants_training(w: &[&str]) -> bool {
    let has = |v: &[&str]| v.iter().any(|x| w.contains(x));
    w.len() <= 10 && about(w) && has(&["train", "practise", "practice", "entraine", "entrainer", "learn", "apprends", "apprendre"]) && !has(&["how", "what", "why", "when", "comment", "pourquoi", "quand", "stop", "not", "don", "pas", "arrete", "tomorrow", "demain", "remind", "rappelle", "yesterday", "hier"]) && !(matches!(w[0], "i" | "we" | "je" | "j" | "on" | "nous") && !has(&["you", "tu", "toi"]))
}

/// His answer, when that was about playing Mini Ninjas (and off he goes).
pub fn asked(text: &str, fr: bool) -> Option<String> {
    let t = |en: &str, f: &str| if fr { f.to_string() } else { en.to_string() };
    let low = crate::hands::plain(text);
    let w: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let missing = || Some(t("I can't find Mini Ninjas on this PC. If it's on another drive, plug it in and ask me again!", "Je ne trouve pas Mini Ninjas sur ce PC. S'il est sur un autre disque, branche-le et redemande-moi !"));
    if wants_out(&w) {
        let Some(dir) = folder() else { return missing() };
        if crate::pc::runs(GAME) {
            return Some(t("Close Mini Ninjas first (or tell me \"stop\"), then ask me again.", "Ferme d'abord Mini Ninjas (ou dis-moi « stop »), puis redemande-moi."));
        }
        return Some(if take_out(&dir) { t("Done! My file is gone and Mini Ninjas is exactly as before.", "C'est fait ! Mon fichier est parti, Mini Ninjas est exactement comme avant.") } else { t("I couldn't remove it, something holds it.", "Je n'ai pas pu l'enlever, quelque chose le retient.") });
    }
    let training = wants_training(&w);
    let word = if w.contains(&"ninjas") { "ninjas" } else { "ninja" };
    match if training { Ask::Play } else { ask(text, plays(), word).filter(|a| *a == Ask::Stop || about(&w))? } {
        Ask::Stop => {
            stop();
            Some(t("Okay, I'm closing Mini Ninjas.", "D'accord, je ferme Mini Ninjas."))
        }
        Ask::Play => {
            if training {
                crate::room::OPEN.store(true, Ordering::SeqCst); // (there you see him at it)
            }
            if plays() {
                return Some(t("I'm on it! \"Open your training room\" shows you, \"stop\" ends it.", "J'y suis ! « Ouvre ta salle d'entraînement » pour me voir, « stop » pour arrêter."));
            }
            let Some(dir) = folder() else { return missing() };
            // (testing: nothing is opened or written)
            if std::env::var_os("MOMO_HOME").is_some() {
                return Some("(would play Mini Ninjas)".into());
            }
            if crate::pc::runs(GAME) {
                return Some(t("Mini Ninjas is already open. Close it, then ask me again: I open my own.", "Mini Ninjas est déjà ouvert. Ferme-le, puis redemande-moi : j'ouvre le mien."));
            }
            if crate::pc::big_game() {
                return Some(t("You're in a game right now, I'd slow it down. Ask me again after it!", "Tu es dans un jeu, je le ralentirais. Redemande-moi après !"));
            }
            let desk = desk()?;
            // whose profile is it? Told once, before anything is played in it
            let told = desk.join("profile");
            if !told.is_file() {
                let _ = std::fs::create_dir_all(&desk);
                let _ = std::fs::write(&told, "2");
                return Some(t("I only play in the second profile of Mini Ninjas, so yours stays as it is. If there's no second one, make one for me in the game (Change profile), then close it. If the second one is somebody's, don't let me. Say \"play Mini Ninjas\" again when that's fine.", "Je ne joue que dans le deuxième profil de Mini Ninjas, le tien reste comme il est. S'il n'y en a pas, crée-le pour moi dans le jeu (changer de profil), puis ferme-le. Si le deuxième est à quelqu'un, ne me laisse pas faire. Redis « joue à Mini Ninjas » quand c'est bon."));
            }
            let saves = std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("Saved Games").join("Eidos").join("Mini Ninjas").join("playerprofiles.bin"));
            if !saves.is_some_and(|s| keep_progress(&s, &desk.join("your-saves").join("playerprofiles.bin"))) {
                return Some(t("I couldn't make a copy of your progress first, so I'd rather not play.", "Je n'ai pas pu copier ta progression d'abord, donc je préfère ne pas jouer."));
            }
            match put(&dir) {
                Ok(()) => {}
                Err(true) => return Some(t("There's already an xinput1_3.dll of another mod next to Mini Ninjas. I leave it alone, so I can't come in.", "Il y a déjà un xinput1_3.dll d'un autre mod à côté de Mini Ninjas. Je n'y touche pas, donc je ne peux pas entrer.")),
                Err(false) => return Some(t("I couldn't put my helper next to Mini Ninjas.", "Je n'ai pas pu poser mon assistant à côté de Mini Ninjas.")),
            }
            STOP.store(false, Ordering::SeqCst);
            ON.store(true, Ordering::SeqCst);
            let ran = std::thread::Builder::new().name("ninja".into()).spawn(move || {
                let how = std::panic::catch_unwind(|| game(&dir, &desk, fr)).unwrap_or_else(|_| if fr { "Oups, je me suis emmêlé dans Mini Ninjas.".into() } else { "Oops, I got tangled up in Mini Ninjas.".into() });
                let _ = std::fs::remove_file(desk.join("play"));
                close();
                hands::unseen();
                if let Some(n) = NOW.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
                    n.goal = None;
                }
                ON.store(false, Ordering::SeqCst);
                // (gone by himself: no reason to interrupt you)
                if ALONE.lock().unwrap_or_else(|e| e.into_inner()).take().is_none() {
                    say(Said::Reply(how, false));
                }
            });
            if ran.is_err() {
                ON.store(false, Ordering::SeqCst);
            }
            Some(t("I'm off to Mini Ninjas! I play out of sight and without sound, so just carry on. \"Open your training room\" shows you what I see, \"stop\" ends it. I'm still learning!", "Je pars dans Mini Ninjas ! Je joue hors de ta vue et sans son, continue tranquillement. « Ouvre ta salle d'entraînement » montre ce que je vois, « stop » arrête. J'apprends encore !"))
        }
    }
}

/// Which one line of a menu is the bright one. None: no menu (the page "Press A to begin" has the game's name there).
fn lit(p: &Pic) -> Option<usize> {
    let v = LINES.map(|y| brightest(p, (280, y - 4, 360, y + 5), 60, true) > 200);
    (v.iter().filter(|l| **l).count() == 1).then(|| v.iter().position(|l| *l)).flatten()
}

/// How light the `n` lightest points of this piece are: on average, or the last of them.
fn brightest(p: &Pic, r: (usize, usize, usize, usize), n: usize, mean: bool) -> u32 {
    let mut v: Vec<u32> = (r.1..r.3).flat_map(|y| (r.0..r.2).map(move |x| (x, y))).map(|(x, y)| p.light(x, y)).collect();
    v.sort_unstable_by(|a, b| b.cmp(a));
    if mean { v[..n].iter().sum::<u32>() / n as u32 } else { v[n - 1] }
}

/// The game's red sign: it only stands over the main menu.
fn main_menu(p: &Pic) -> bool {
    let red = |x: usize, y: usize| p.px[y * p.w + x] >> 16 & 255 > 190 && p.px[y * p.w + x] >> 8 & 255 < 70;
    (125..160).flat_map(|y| (320..365).map(move |x| (x, y))).filter(|a| red(a.0, a.1)).count() > 250
}

const LINES: [usize; 6] = [191, 204, 217, 230, 243, 256];
const CHANGE: usize = 3;

/// The arrows left and right of a profile: lit when there is one more on that side.
fn arrows(p: &Pic) -> (bool, bool) {
    let a = |x: usize| brightest(p, (x - 6, 147, x + 7, 163), 40, false) > 215;
    (a(238), a(406))
}

fn until(h: &Hands, tries: u32, b: u16, ok: impl Fn(&Pic) -> bool) -> bool {
    for _ in 0..tries {
        if h.gone() {
            return false;
        }
        if h.look().is_some_and(|p| ok(&p)) {
            return true;
        }
        h.press(b);
        h.rest(1.1);
    }
    false
}

/// From the start of the program into the game, in his own profile. Err: what is in the way.
fn begin(h: &Hands) -> Result<(), &'static str> {
    // past the makers' films to the menu, to its fourth line
    let t0 = Instant::now();
    h.hold(0, (0.0, 0.0), (0.2, 0.0), 0.4);
    let (mut n, mut dim) = (0, 0);
    loop {
        if h.gone() || t0.elapsed() > Duration::from_secs(150) {
            return Err("menu");
        }
        let Some(p) = h.look() else { continue };
        if !main_menu(&p) {
            if t0.elapsed() > Duration::from_secs(6) {
                n += 1;
                h.press(if n % 2 == 0 { START } else { B });
            }
            h.rest(0.9);
            continue;
        }
        match lit(&p) {
            None => {
                // ("Press A to begin": twice in a row, so that it is no menu just fading in)
                dim += 1;
                if dim > 1 {
                    h.press(A);
                    dim = 0;
                }
                h.rest(0.9);
            }
            Some(CHANGE) => break,
            Some(l) => {
                dim = 0;
                h.press(if l < CHANGE { DOWN } else { UP });
                h.rest(0.6);
            }
        }
    }
    if !until(h, 8, A, |p| !main_menu(p)) {
        return Err("menu");
    }
    h.rest(0.8);
    // the first profile (nothing more to its left), then exactly one further
    if !until(h, 12, LEFT, |p| !arrows(p).0) || !h.look().is_some_and(|p| arrows(&p).1) {
        return Err("profile");
    }
    h.press(RIGHT);
    h.rest(1.1);
    if !h.look().is_some_and(|p| arrows(&p).0) {
        return Err("profile");
    }
    if !until(h, 3, A, main_menu) {
        return Err("menu");
    }
    h.rest(0.8);
    if !until(h, 8, UP, |p| lit(p) == Some(0)) || !until(h, 8, A, |p| !main_menu(p)) {
        return Err("menu");
    }
    Ok(())
}

/// Plays until "stop" (or you close the game, or start one of yours); what he says at the end.
fn game(dir: &Path, desk: &Path, fr: bool) -> String {
    let t = |en: &str, f: &str| if fr { f.to_string() } else { en.to_string() };
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
    }
    let odd = || t("I couldn't get into Mini Ninjas. If Steam asks something, answer it, then ask me again.", "Je n'ai pas pu entrer dans Mini Ninjas. Si Steam demande quelque chose, réponds-lui, puis redemande-moi.");
    let Some(kinds) = hands::read_kinds(dir) else { return t("This Mini Ninjas is another version than the one I know.", "Ce Mini Ninjas est une autre version que celle que je connais.") };
    // (his helper only hides a game that he asked for just now)
    if std::fs::write(desk.join("play"), "his").is_err() {
        return odd();
    }
    unsafe { windows::Win32::UI::Shell::ShellExecuteW(None, w!("open"), w!("steam://rungameid/35000"), PCWSTR::null(), PCWSTR::null(), SW_SHOWNOACTIVATE) };
    let t0 = Instant::now();
    let (link, mem) = loop {
        if STOP.load(Ordering::SeqCst) {
            return t("Okay, no Mini Ninjas now.", "D'accord, pas de Mini Ninjas maintenant.");
        }
        if t0.elapsed() > Duration::from_secs(180) {
            return odd();
        }
        if let Some(l) = Link::open() {
            if let Some(m) = l.pid().and_then(Mem::open) {
                if !l.his() {
                    return odd();
                }
                break (l, m);
            }
        }
        std::thread::sleep(Duration::from_millis(500));
    };
    let _ = std::fs::remove_file(desk.join("play"));
    let mut h = Hands::new(link, mem);
    let file = desk.join("mind.json");
    let before = trained();
    if let Err(why) = begin(&h) {
        return if STOP.load(Ordering::SeqCst) {
            t("Mini Ninjas is closed.", "Mini Ninjas est fermé.")
        } else if why == "profile" {
            t("I found no second profile in Mini Ninjas. Make one for me (Change profile), then ask me again. I leave yours alone.", "Je n'ai pas trouvé de deuxième profil dans Mini Ninjas. Crée-le pour moi (changer de profil), puis redemande-moi. Je ne touche pas au tien.")
        } else {
            odd()
        };
    }
    let (mut mind, mut lost, mut dull, mut yours) = (None, Instant::now(), 0, false);
    while !h.gone() {
        // a game of yours goes first
        if crate::pc::big_game() {
            yours = true;
            break;
        }
        // the level is still loading, or a film
        if h.look().is_some_and(|p| film(&p)) {
            h.press(START);
            h.rest(1.0);
            continue;
        }
        if !h.find(&kinds) {
            if lost.elapsed() > Duration::from_secs(120) {
                break;
            }
            // ("Continue game", or some page before it)
            h.press(A);
            h.rest(2.5);
            continue;
        }
        let Some(mut p) = Play::new(&mut h, &file, &mut mind) else {
            h.rest(1.0);
            continue;
        };
        let goal = p.goal();
        *NOW.lock().unwrap_or_else(|e| e.into_inner()) = Some(sum(p.mind, goal));
        let got = p.play(50.0);
        p.keep();
        let (goal, log) = (p.goal(), std::mem::take(&mut p.log));
        lost = Instant::now();
        // nothing new for ten minutes: places he crossed off count again
        dull = if got > 0.0 { 0 } else { dull + 1 };
        if dull >= 12 {
            p.again();
            dull = 0;
        }
        let m = mind.as_ref().unwrap();
        *NOW.lock().unwrap_or_else(|e| e.into_inner()) = Some(sum(m, goal));
        let new = file.with_extension("new");
        if std::fs::write(&new, m.text()).is_ok() {
            let _ = std::fs::rename(&new, &file);
        }
        note(&desk.join("diary.txt"), &log);
    }
    let now = trained();
    let (min, goals, won, steps) = (now.minutes.saturating_sub(before.minutes), now.goals.saturating_sub(before.goals), now.won.saturating_sub(before.won), now.steps.saturating_sub(before.steps));
    let end = if yours { t("You started a game, so I closed Mini Ninjas. ", "Tu as lancé un jeu, alors j'ai fermé Mini Ninjas. ") } else { String::new() };
    end + &if fr {
        format!("Mini Ninjas : {min} min de jeu, {goals} objectif(s) atteint(s), {won} adversaire(s) battu(s), {steps} pas de plus sur ma carte.")
    } else {
        format!("Mini Ninjas: {min} min played, {goals} goal{} reached, {won} opponent{} beaten, {steps} new steps on my map.", if goals == 1 { "" } else { "s" }, if won == 1 { "" } else { "s" })
    }
}

/// What happened, a line each; only the last days of it stay.
fn note(f: &Path, log: &[String]) {
    if log.is_empty() {
        return;
    }
    let at = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let mut s = std::fs::read_to_string(f).unwrap_or_default();
    if s.len() > 200_000 {
        s = s[s.len() / 2..].split_once('\n').map(|x| x.1.to_string()).unwrap_or_default();
    }
    for l in log {
        s += &format!("{at}\t{l}\n");
    }
    let _ = std::fs::write(f, s);
}

/// (testing) `--ninja <seconds>`: plays, says how it went. Pictures of what he sees go to the folder named after it.
pub fn try_out(a: &[String]) -> String {
    let secs: u64 = a.first().and_then(|s| s.parse().ok()).unwrap_or(60);
    let (Some(dir), Some(desk)) = (folder(), desk()) else { return "no game".into() };
    if crate::pc::runs(GAME) || !matches!(put(&dir), Ok(())) {
        return "the game is open, or the helper has no place".into();
    }
    let out = a.get(1).map(PathBuf::from);
    ON.store(true, Ordering::SeqCst);
    let clock = std::thread::spawn(move || {
        let t0 = Instant::now();
        let mut n = 0;
        while t0.elapsed().as_secs() < secs && !STOP.load(Ordering::SeqCst) {
            if let (Some(p), Some(d)) = (seen(), &out) {
                let rgb: Vec<u8> = p.px.iter().flat_map(|v| [(v >> 16) as u8, (v >> 8) as u8, *v as u8]).collect();
                let _ = image::save_buffer(d.join(format!("look{:02}.png", n % 40)), &rgb, p.w as u32, p.h as u32, image::ColorType::Rgb8);
                n += 1;
            }
            std::thread::sleep(Duration::from_secs(4));
        }
        stop();
    });
    let how = game(&dir, &desk, false);
    stop();
    let _ = clock.join();
    let _ = std::fs::remove_file(desk.join("play"));
    close();
    format!("{how}\n{:?}", trained())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_what_you_want() {
        let w = |s: &str| crate::hands::plain(s).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect::<Vec<_>>();
        let out = |s: &str| wants_out(&w(s).iter().map(|s| &**s).collect::<Vec<_>>());
        let train = |s: &str| wants_training(&w(s).iter().map(|s| &**s).collect::<Vec<_>>());
        for s in ["play mini ninjas", "can you play Mini Ninja", "joue à Mini Ninjas"] {
            assert!(ask(s, false, if s.ends_with('s') { "ninjas" } else { "ninja" }) == Some(Ask::Play) && about(&w(s).iter().map(|s| &**s).collect::<Vec<_>>()), "{s}");
        }
        for s in ["how do you play mini ninjas", "play broforce", "play a ninja song", "stop", "open mini ninjas"] {
            assert_eq!(asked(s, false), None, "{s}");
        }
        assert!(out("remove your Mini Ninjas helper") && !out("remove mini ninjas") && !out("remove your broforce helper"));
        assert!(train("train in Mini Ninjas") && train("entraîne-toi à Mini Ninjas") && !train("how do I train in mini ninjas") && !train("train in broforce"));
    }

    #[test]
    fn tells_the_menu_from_the_first_page() {
        let mut p = Pic { w: 640, h: 400, px: vec![0xff505050; 640 * 400] };
        let mut line = |p: &mut Pic, y: usize| (y - 3..y + 3).for_each(|y| p.px[y * 640 + 290..y * 640 + 350].fill(0xffffffff));
        assert_eq!(lit(&p), None);
        line(&mut p, LINES[CHANGE]);
        assert_eq!(lit(&p), Some(CHANGE));
        line(&mut p, LINES[0]);
        assert_eq!(lit(&p), None);
        p.px[150 * 640 + 230..150 * 640 + 246].fill(0xffffffff);
        assert_eq!(arrows(&p), (false, false));
        (148..153).for_each(|y| p.px[y * 640 + 232..y * 640 + 245].fill(0xffffffff));
        assert_eq!(arrows(&p), (true, false));
    }

    #[test]
    fn puts_one_file_and_takes_it_out() {
        let d = std::env::temp_dir().join(format!("momo-ninja-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        assert!(his(HELPER.1));
        assert_eq!((put(&d), put(&d)), (Ok(()), Ok(())));
        assert!(take_out(&d) && !d.join(HELPER.0).exists());
        std::fs::write(d.join(HELPER.0), b"another mod").unwrap();
        assert_eq!(put(&d), Err(true));
        assert!(take_out(&d) && d.join(HELPER.0).is_file());
        // your progress is copied once, and never written over
        let (a, b) = (d.join("one.bin"), d.join("copy").join("one.bin"));
        std::fs::write(&a, b"1").unwrap();
        assert!(keep_progress(&a, &b));
        std::fs::write(&a, b"2").unwrap();
        assert!(keep_progress(&a, &b));
        assert_eq!(std::fs::read(&b).unwrap(), b"1");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
