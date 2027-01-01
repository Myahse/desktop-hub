//! "Play Broforce": Momo plays your own Broforce, offline only, also behind your other windows. Two small files of
//! his stand next to the game (version.dll lets him in, MomoBro.dll plays; their sources are in ../broforce). None of
//! the game's own files is touched, and "remove your Broforce helper" takes the two away again. While he plays, this
//! side keeps a file fresh; when it is old, or you press a key in the game, he lets go by himself.

use crate::brain::{say, Said};
use crate::zuma_hands::{ask, libraries, steam, Ask};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};
use windows::core::{w, PCWSTR};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

static ON: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(false);
/// he trains there: missions again and again, and the game saves nothing
static TRAINS: AtomicBool = AtomicBool::new(false);

const GAME: &str = "Broforce_beta.exe";
/// Whether his two files are in this build (Cargo.toml says why not).
pub const HERE: bool = cfg!(feature = "broforce");
const NAMES: [&str; 2] = ["version.dll", "MomoBro.dll"];
#[cfg(not(feature = "broforce"))]
static HELPERS: [(&str, &[u8]); 0] = [];
#[cfg(feature = "broforce")]
static HELPERS: [(&str, &[u8]); 2] = [("version.dll", include_bytes!("../broforce/version.dll")), ("MomoBro.dll", include_bytes!("../broforce/MomoBro.dll"))];

pub fn stop() {
    STOP.store(true, Ordering::SeqCst);
}

/// Where he and his player in the game leave each other word.
fn desk() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("MomoPet").join("broforce"))
}

fn folder() -> Option<PathBuf> {
    let steam = steam()?;
    let list = std::fs::read_to_string(steam.join("steamapps").join("libraryfolders.vdf")).unwrap_or_default();
    std::iter::once(steam).chain(libraries(&list)).map(|l| l.join("steamapps").join("common").join("Broforce")).find(|p| p.join(GAME).is_file())
}

/// Is that file his own? (somebody else's version.dll, of another mod, stays as it is)
fn his(name: &str, bytes: &[u8]) -> bool {
    let has = |s: &[u8]| bytes.windows(s.len()).any(|w| w == s);
    if name == "MomoBro.dll" { has(b"MomoBro") } else { has(b"MomoBro.dll") }
}

#[derive(Debug, PartialEq)]
enum Put {
    There,
    Fresh,
    Taken,
    Failed,
}

fn put(dir: &Path) -> Put {
    let now: Vec<Option<Vec<u8>>> = HELPERS.iter().map(|h| std::fs::read(dir.join(h.0)).ok()).collect();
    if now.iter().zip(&HELPERS).all(|(n, h)| n.as_deref() == Some(h.1)) {
        return Put::There;
    }
    if now.iter().zip(&HELPERS).any(|(n, h)| n.as_ref().is_some_and(|n| !his(h.0, n))) {
        return Put::Taken;
    }
    // (the player first: the starter without him does nothing)
    if HELPERS.iter().rev().all(|h| std::fs::write(dir.join(h.0), h.1).is_ok()) { Put::Fresh } else { Put::Failed }
}

/// Your progress in the game, copied once before he plays the first time (his play counts in it).
fn keep_progress(from: &Path, to: &Path) -> bool {
    if to.is_dir() || !from.is_dir() {
        return true;
    }
    let half = to.with_extension("half");
    let copy = || -> std::io::Result<()> {
        std::fs::create_dir_all(&half)?;
        for f in std::fs::read_dir(from)?.flatten().filter(|f| f.path().is_file()) {
            std::fs::copy(f.path(), half.join(f.file_name()))?;
        }
        std::fs::rename(&half, to)
    };
    copy().is_ok()
}

fn take_out(dir: &Path) -> bool {
    NAMES.iter().all(|h| match std::fs::read(dir.join(h)) {
        Ok(b) if his(h, &b) => std::fs::remove_file(dir.join(h)).is_ok(),
        _ => true,
    })
}

/// "remove your broforce helper"
fn wants_out(text: &str) -> bool {
    let low = crate::hands::plain(text);
    let w: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    w.contains(&"broforce") && w.len() <= 10 && w.iter().any(|x| ["remove", "delete", "enleve", "supprime", "retire"].contains(x)) && w.iter().any(|x| ["helper", "helpers", "files", "fichiers", "assistant", "aide"].contains(x))
}

fn age(f: &Path) -> Option<Duration> {
    Some(SystemTime::now().duration_since(std::fs::metadata(f).ok()?.modified().ok()?).unwrap_or_default())
}

/// The piece of the level around him, as his player in the game sees it. Places count in blocks, from the left and from below.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    pub rows: Vec<Vec<u8>>,
    pub him: (f32, f32),
    pub foes: Vec<(f32, f32)>,
    pub friends: Vec<(f32, f32)>,
    pub flags: Vec<(f32, f32)>,
}

const SEEN: (usize, usize) = (48, 36);

pub fn read_seen(s: &str) -> Option<Seen> {
    let mut l = s.lines();
    let mut places = || -> Option<Vec<(f32, f32)>> {
        l.next()?.split_terminator(';').take(200).map(|p| p.split_once(' ').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?))).filter(|p: &(f32, f32)| p.0.is_finite() && p.1.is_finite())).collect()
    };
    let (him, foes, friends, flags) = (places()?, places()?, places()?, places()?);
    let rows: Vec<Vec<u8>> = l.map(|r| r.as_bytes().to_vec()).collect();
    // (half written: the next one will do)
    (rows.len() == SEEN.1 && rows.iter().all(|r| r.len() == SEEN.0)).then_some(())?;
    Some(Seen { rows, him: *him.first()?, foes, friends, flags })
}

/// The level now, for his training room; asking for it makes his player show it.
pub fn seen() -> Option<Seen> {
    let d = desk()?;
    let f = d.join("watch");
    if age(&f).is_none_or(|a| a > Duration::from_secs(1)) {
        let _ = std::fs::write(&f, std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_millis().to_string());
    }
    let f = d.join("look.txt");
    (age(&f)? < Duration::from_secs(4)).then_some(())?;
    read_seen(&std::fs::read_to_string(f).ok()?)
}

/// He plays now, for you or to train.
pub fn plays() -> bool {
    ON.load(Ordering::SeqCst)
}

pub fn trains() -> bool {
    ON.load(Ordering::SeqCst) && TRAINS.load(Ordering::SeqCst)
}

/// How his training goes, over all the days.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trained {
    pub tried: u32,
    pub won: u32,
    pub runs: u32,
    pub freed: u32,
    /// the level he is at: mission (of how many), level, how far he once got (percent)
    pub at: Option<(u32, u32, u32, u32)>,
}

fn read_trained(scores: &str, missions: &str, state: &str) -> Trained {
    let mut t = Trained::default();
    let mut last = None;
    let all: Vec<&str> = missions.lines().filter(|l| !l.is_empty()).collect();
    for l in scores.lines() {
        let v: Vec<&str> = l.split('\t').collect();
        let [name, runs, best, _, won, freed, _] = v[..] else { continue };
        let n = |s: &str| s.parse::<u32>().unwrap_or(0);
        t.tried += 1;
        t.won += (n(won) > 0) as u32;
        t.runs += n(runs);
        t.freed += n(freed);
        last = last.max(Some((name, n(best))).filter(|_| state.ends_with(name)));
    }
    let name = state.split_once(" on ").map(|s| s.1);
    if let Some((mission, level)) = name.and_then(|n| n.rsplit_once(':')) {
        if let Some(i) = all.iter().position(|m| *m == mission) {
            t.at = Some((i as u32 + 1, all.len() as u32, level.trim().parse().unwrap_or(0) + 1, last.map_or(0, |l| l.1)));
        }
    }
    t
}

pub fn trained() -> Trained {
    let read = |n: &str| desk().and_then(|d| std::fs::read_to_string(d.join(n)).ok()).unwrap_or_default();
    read_trained(&read("scores.txt"), &read("missions.txt"), state().filter(|s| s.1 < Duration::from_secs(5)).map(|s| s.0).unwrap_or_default().trim())
}

/// "train in Broforce", "entraîne-toi à Broforce"
fn wants_training(text: &str) -> bool {
    let low = crate::hands::plain(text);
    let w: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let has = |v: &[&str]| v.iter().any(|x| w.contains(x));
    w.len() <= 10 && has(&["broforce"]) && has(&["train", "practise", "practice", "entraine", "entrainer", "learn", "apprends", "apprendre"]) && !has(&["how", "what", "why", "when", "comment", "pourquoi", "quand", "stop", "not", "don", "pas", "arrete", "tomorrow", "demain", "remind", "rappelle", "yesterday", "hier"]) && !(matches!(w[0], "i" | "we" | "je" | "j" | "on" | "nous") && !has(&["you", "tu", "toi"]))
}

/// What his player in the game said last, and how long ago.
fn state() -> Option<(String, Duration)> {
    let f = desk()?.join("state.txt");
    Some((std::fs::read_to_string(&f).ok()?, age(&f)?))
}

/// His answer, when that was about playing Broforce (and off he goes).
pub fn asked(text: &str, fr: bool) -> Option<String> {
    let t = |en: &str, f: &str| if fr { f.to_string() } else { en.to_string() };
    if wants_out(text) {
        let Some(dir) = folder() else { return Some(t("I can't find Broforce on this PC.", "Je ne trouve pas Broforce sur ce PC.")) };
        if crate::pc::runs(GAME) {
            return Some(t("Close Broforce first, then ask me again.", "Ferme d'abord Broforce, puis redemande-moi."));
        }
        stop();
        return Some(if take_out(&dir) { t("Done! My two files are gone and Broforce is exactly as before.", "C'est fait ! Mes deux fichiers sont partis, Broforce est exactement comme avant.") } else { t("I couldn't remove them, something holds them.", "Je n'ai pas pu les enlever, quelque chose les retient.") });
    }
    let training = wants_training(text);
    match if training { Ask::Play } else { ask(text, ON.load(Ordering::SeqCst), "broforce")? } {
        Ask::Stop => {
            stop();
            Some(t("Okay, your turn!", "D'accord, à toi !"))
        }
        Ask::Play if !HERE => Some(t("I can't play Broforce at the moment: Windows Defender mistakes my helper for it for a virus. I'll be back in it once that is cleared up. Zuma or Mini Ninjas instead?", "Je ne peux pas jouer à Broforce en ce moment : Windows Defender prend mon assistant pour un virus, par erreur. J'y retournerai quand ce sera réglé. Zuma ou Mini Ninjas à la place ?")),
        Ask::Play if ON.load(Ordering::SeqCst) => Some(t("I'm on it! Say \"stop\" when you want to play.", "J'y suis ! Dis « stop » quand tu veux jouer.")),
        Ask::Play => {
            let Some(dir) = folder() else {
                return Some(t("I can't find Broforce on this PC. If it's on another drive, plug it in and ask me again!", "Je ne trouve pas Broforce sur ce PC. S'il est sur un autre disque, branche-le et redemande-moi !"));
            };
            // (testing: nothing is opened or written)
            if std::env::var_os("MOMO_HOME").is_some() {
                return Some("(would play Broforce)".into());
            }
            let open = crate::pc::runs(GAME);
            let in_it = open && desk().and_then(|d| age(&d.join("alive"))).is_some_and(|a| a < Duration::from_secs(10));
            if open && !in_it {
                return Some(t("Broforce was opened without me. Close it, then say \"play Broforce\" again: I open it and come along.", "Broforce s'est ouvert sans moi. Ferme-le, puis redis « joue à Broforce » : je l'ouvre et je viens avec."));
            }
            if !open {
                if !desk().is_some_and(|d| keep_progress(&dir.join("Saves"), &d.join("your-saves"))) {
                    return Some(t("I couldn't make a copy of your progress first, so I'd rather not play.", "Je n'ai pas pu copier ta progression d'abord, donc je préfère ne pas jouer."));
                }
                match put(&dir) {
                    Put::There | Put::Fresh => {}
                    Put::Taken => return Some(t("There's already a version.dll of another mod next to Broforce. I leave it alone, so I can't come in.", "Il y a déjà un version.dll d'un autre mod à côté de Broforce. Je n'y touche pas, donc je ne peux pas entrer.")),
                    Put::Failed => return Some(t("I couldn't put my helper next to Broforce.", "Je n'ai pas pu poser mon assistant à côté de Broforce.")),
                }
                unsafe { windows::Win32::UI::Shell::ShellExecuteW(None, w!("open"), w!("steam://rungameid/274190"), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
            }
            STOP.store(false, Ordering::SeqCst);
            TRAINS.store(training, Ordering::SeqCst);
            ON.store(true, Ordering::SeqCst);
            if training {
                crate::room::OPEN.store(true, Ordering::SeqCst); // (there you see him at it)
            }
            let game = std::thread::Builder::new().name("broforce".into()).spawn(move || {
                let how = play(fr);
                if let Some(d) = desk() {
                    for f in ["play", "practise", "watch"] {
                        let _ = std::fs::remove_file(d.join(f));
                    }
                }
                ON.store(false, Ordering::SeqCst);
                if let Some(how) = how {
                    say(Said::Reply(how, false));
                }
            });
            if game.is_err() {
                ON.store(false, Ordering::SeqCst);
            }
            Some(if training {
                t("Off to training! I go through the missions again and again. Your own campaign stays as it is: nothing is saved meanwhile. Say \"open your training room\" to watch, \"stop\" when it's enough. You can keep using the laptop.", "Je pars m'entraîner ! Je refais les missions encore et encore. Ta campagne reste comme elle est : rien n'est enregistré pendant ce temps. Dis « ouvre ta salle d'entraînement » pour regarder, « stop » quand ça suffit. Tu peux continuer à utiliser le PC.")
            } else if open {
                t("Give me the gun! Click in the game once, and choose the offline campaign if none is on: I pick the missions. Press a key in the game or say \"stop\" to take over.", "Donne-moi le fusil ! Clique une fois dans le jeu, et choisis la campagne hors ligne si rien n'est lancé : je choisis les missions. Appuie sur une touche dans le jeu ou dis « stop » pour reprendre.")
            } else {
                t("I'm opening Broforce! Choose the offline campaign, and I pick the missions and play. I'm still learning, so I'll die a lot. Press a key in the game or say \"stop\" to take over.", "J'ouvre Broforce ! Choisis la campagne hors ligne : je choisis les missions et je joue. J'apprends encore, donc je mourrai souvent. Appuie sur une touche dans le jeu ou dis « stop » pour reprendre.")
            })
        }
    }
}

/// What the state says: (he plays, level, deaths)
fn told(s: &str) -> Option<(bool, u32, u32)> {
    let w: Vec<&str> = s.split_whitespace().collect();
    match w[..] {
        ["plays" | "trains", l, _, _, d] | ["plays" | "trains", l, _, _, d, "on", ..] | ["level", l, _, _, d] => Some((w[0] != "level", l.parse().ok()?, d.parse().ok()?)),
        _ => None,
    }
}

/// Keeps the word fresh for as long as he plays; what he says at the end.
fn play(fr: bool) -> Option<String> {
    let desk = desk()?;
    std::fs::create_dir_all(&desk).ok()?;
    let began = Instant::now();
    let (mut seen, mut first, mut last, mut deaths) = (false, None, 0, 0);
    let mut yours = false;
    let (training, before) = (TRAINS.load(Ordering::SeqCst), trained());
    loop {
        if STOP.load(Ordering::SeqCst) {
            break;
        }
        // (Steam may take its time)
        let runs = crate::pc::runs(GAME);
        seen |= runs;
        if !runs && (seen || began.elapsed() > Duration::from_secs(180)) {
            break;
        }
        // (an empty file written empty again keeps its old time: so something new each time)
        std::fs::write(desk.join("play"), began.elapsed().as_millis().to_string()).ok()?;
        if training {
            std::fs::write(desk.join("practise"), began.elapsed().as_millis().to_string()).ok()?;
        }
        if let Some((s, _)) = state().filter(|s| s.1 < Duration::from_secs(3)) {
            if s == "begin" {
                return Some(if fr { "Commence d'abord une campagne toi-même (hors ligne), une seule fois : ensuite je peux m'entraîner." } else { "Begin a campaign yourself once (offline), then I can train." }.into());
            }
            if s == "yours" && last > 0 {
                yours = true;
                break;
            }
            if let Some((true, l, d)) = told(&s) {
                first.get_or_insert(l);
                (last, deaths) = (l + 1, d);
            }
        }
        std::thread::sleep(Duration::from_millis(1000));
    }
    let first = first?;
    if training {
        let now = trained();
        let (runs, freed, won) = (now.runs.saturating_sub(before.runs), now.freed.saturating_sub(before.freed), now.won.saturating_sub(before.won));
        return Some(if fr {
            format!("Entraînement fini : {runs} essais, {freed} prisonniers libérés, {won} nouveaux niveaux gagnés. En tout j'en ai gagné {} sur {}.", now.won, now.tried)
        } else {
            format!("Training over: {runs} tries, {freed} prisoners freed, {won} new levels won. In all I have won {} of the {} I tried.", now.won, now.tried)
        });
    }
    let won = (last - 1).saturating_sub(first);
    let s = |n: u32| if n == 1 { "" } else { "s" };
    Some(if fr {
        format!("{}J'ai fini {won} niveau{} et je suis mort {deaths} fois. Je me souviens où.", if yours { "À toi ! " } else { "" }, if won > 1 { "x" } else { "" })
    } else {
        format!("{}I finished {won} level{} and died {deaths} time{}. I remember where.", if yours { "Your turn! " } else { "" }, s(won), s(deaths))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_what_you_want() {
        for s in ["play broforce", "can you play Broforce for me", "joue à Broforce"] {
            assert_eq!(ask(s, false, "broforce"), Some(Ask::Play), "{s}");
        }
        for s in ["how do you play broforce", "play zuma", "stop", "open broforce"] {
            assert_eq!(ask(s, false, "broforce"), None, "{s}");
        }
        assert_eq!(ask("stop", true, "broforce"), Some(Ask::Stop));
        assert!(wants_out("remove your Broforce helper") && wants_out("enlève tes fichiers de Broforce"));
        assert!(!wants_out("remove broforce") && !wants_out("remove my files"));
        assert_eq!(told("plays 3 41 180 5"), Some((true, 3, 5)));
        assert_eq!(told("menu"), None);
        for s in ["train in Broforce", "go learn broforce", "entraîne-toi à Broforce"] {
            assert!(wants_training(s), "{s}");
        }
        for s in ["how do I train in broforce", "play broforce", "train now", "I train in broforce", "stop training in broforce"] {
            assert!(!wants_training(s), "{s}");
        }
    }

    #[cfg(not(feature = "broforce"))]
    #[test]
    fn says_why_he_cannot_play() {
        for s in ["play broforce", "train in Broforce"] {
            assert!(asked(s, false).unwrap().contains("Defender"), "{s}");
        }
        assert!(!plays());
    }

    #[test]
    fn reads_what_his_player_writes() {
        assert_eq!(told("trains 1 41 180 5 on WM_City 1(mouse):1"), Some((true, 1, 5)));
        let t = read_trained("A b:0\t7\t100\t2\t1\t4\t32.8\nA b:1\t3\t60\t3\t0\t1\t0.0\n", "X\nA b\n", "trains 1 41 180 5 on A b:1");
        assert_eq!(t, Trained { tried: 2, won: 1, runs: 10, freed: 5, at: Some((2, 2, 2, 60)) });
        let row = ".".repeat(48) + "\n";
        let s = format!("3.5 4.00;\n1 2;5 6;\n\n7 8;\n{}", row.repeat(36));
        let v = read_seen(&s).unwrap();
        assert_eq!((v.him, v.foes.len(), v.friends.len(), v.flags.len(), v.rows.len()), ((3.5, 4.0), 2, 0, 1, 36));
        assert_eq!(read_seen(&s[..s.len() - 30]), None);
    }

    #[cfg(feature = "broforce")]
    #[test]
    fn puts_two_files_and_takes_them_out() {
        let d = std::env::temp_dir().join(format!("momo-bro-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("other.dll"), b"x").unwrap();
        assert_eq!(put(&d), Put::Fresh);
        assert_eq!(put(&d), Put::There);
        assert!(take_out(&d));
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
        // another mod's file stays
        std::fs::write(d.join("version.dll"), b"another mod").unwrap();
        assert_eq!(put(&d), Put::Taken);
        assert!(take_out(&d) && d.join("version.dll").is_file());
        // your progress is copied once, and never written over
        let (a, b) = (d.join("Saves"), d.join("copy"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::write(a.join("one.sav"), b"1").unwrap();
        assert!(keep_progress(&a, &b));
        std::fs::write(a.join("one.sav"), b"2").unwrap();
        assert!(keep_progress(&a, &b));
        assert_eq!(std::fs::read(b.join("one.sav")).unwrap(), b"1");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
