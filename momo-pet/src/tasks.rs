//! What you ask Momo to do with your files: from a sentence to a job he can carry out.
//!
//! His own model (mind.rs) only says what you want and which of your words are the thing, the
//! place and the new name. It never sees your disk and never writes a path. Everything after that is plain code: the
//! files are looked up (hands.rs), and he asks when several fit, before he bins anything, before
//! he takes many things at once, and when he only guessed the name.

use crate::hands::{best, plain, Hands, Hit, Undo, STOP};
use crate::mind::Read;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    Move,
    Copy,
    Zip,
    Unzip,
    Rename,
    NewFolder,
    Delete,
    Find,
    Open,
    /// the loose files of a folder, each into a folder of its kind
    Tidy,
}

/// What was asked, in your words.
#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub act: Act,
    pub items: Vec<String>,
    pub from: String,
    pub to: String,
    pub name: String,
    /// only files (false), only folders (true)
    pub folders: Option<bool>,
    pub fr: bool,
    /// what you picked when he asked which one: (what you had said, that one)
    chosen: Vec<(String, PathBuf)>,
}

/// Something to do, with the real files.
#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    pub act: Act,
    pub what: Vec<PathBuf>,
    /// the folder it ends up in
    pub to: Option<PathBuf>,
    /// the new name (rename, new folder, zip)
    pub name: Option<String>,
    /// `to` isn't there yet: make this folder in it first
    make: Option<String>,
    pub fr: bool,
    /// already done for it (the folder he just made)
    pub undo: Vec<Undo>,
}

pub enum Heard {
    /// not about files: just talk
    NotMine,
    Say(String),
    Go(Job, String),
    /// yes: this order of yours, then
    Order(String),
    /// yes: this one in his paws
    Paws(PathBuf, crate::crafts::Craft, bool),
}

enum Pending {
    /// which of these did you mean by `said`?
    Which(Ask, String, Vec<PathBuf>),
    /// where to?
    Where(Ask),
    Sure(Job),
    /// what is its new name?
    Name(Ask),
    /// something to the PC itself (true: in French)
    Pc(crate::pc::Pc, bool),
    /// a message to somebody (whats.rs)
    Write(crate::whats::Draft, bool),
    /// a mail to somebody (mail.rs)
    Mail(crate::mail::Draft, bool),
    /// shall this mean that from now on?
    Learn(String, String, bool),
    /// these notes of yours away?
    Clear(Vec<u64>, bool),
    /// shall he do that? (you asked how)
    Order(String, bool),
    /// is it this picture you mean?
    Paws(PathBuf, crate::crafts::Craft, bool),
}

static PENDING: Mutex<Option<(Pending, Instant)>> = Mutex::new(None);
/// what he can take back, the newest last
static DONE: Mutex<Vec<Vec<Undo>>> = Mutex::new(Vec::new());
/// what he last had in his paws ("now zip it")
static LAST: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
/// how the last thing he was asked went
pub static WELL: AtomicBool = AtomicBool::new(true);
/// he is on an errand
pub static BUSY: AtomicBool = AtomicBool::new(false);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn t(fr: bool, en: &str, f: &str) -> String {
    if fr { f } else { en }.to_string()
}

/// Does this look like French? (for what he says without the model)
fn french(low: &str) -> bool {
    const W: [&str; 26] = [
        "le", "la", "les", "un", "une", "des", "mon", "ma", "mes", "dans", "sur", "vers", "oui", "non", "arrete", "annule", "dossier", "fichier", "du", "ca", "ce", "cette",
        "premier", "deuxieme", "moi", "ouais",
    ];
    low.split(' ').any(|w| W.contains(&w))
}

/// The language you spoke, by its little words (the model's guess when they don't tell).
fn speaks_french(low: &str, guess: bool) -> bool {
    const EN: [&str; 26] = ["unzip", "zip", "compress", "delete", "rename", "find", "open", "create", "make", "undo", "the", "my", "to", "in", "and", "of", "from", "please", "folder", "file", "into", "it", "is", "move", "called", "you"];
    match (french(low), low.split(' ').any(|w| EN.contains(&w))) {
        (a, b) if a != b => a,
        _ => guess,
    }
}

/// His question is off the table.
pub fn forget() {
    *lock(&PENDING) = None;
}

/// He is waiting for an answer about your files.
pub fn waiting() -> bool {
    lock(&PENDING).as_ref().is_some_and(|p| p.1.elapsed() < Duration::from_secs(300))
}

pub fn in_french(text: &str) -> bool {
    const W: [&str; 16] = ["mets", "minuteur", "son", "baisse", "monte", "coupe", "musique", "chanson", "suivante", "precedente", "capture", "reduis", "batterie", "reste", "ordi", "danse"];
    let low = plain(text);
    speaks_french(&low, low.split(' ').any(|w| W.contains(&w)))
}

/// A plain yes.
pub fn is_yes(text: &str) -> bool {
    let l = text.trim().to_lowercase();
    let l = l.trim_matches(|c: char| !c.is_alphanumeric());
    matches!(l, "yes" | "y" | "ok" | "okay" | "sure" | "go" | "yes please" | "do it" | "do it please" | "please do" | "please do it" | "yes do it" | "yes, do it" | "ok do it" | "just do it" | "do that" | "go ahead" | "go on" | "yeah" | "yep" | "yup" | "of course" | "oui stp" | "fais le" | "fais-le" | "oui fais le" | "vas y" | "allez" | "bien sûr" | "oui" | "ouais" | "d'accord" | "vas-y" | "si" | "sí" | "ja" | "نعم")
}

pub fn is_no(low: &str) -> bool {
    matches!(low, "no" | "nope" | "non" | "cancel" | "no thanks" | "non merci" | "never mind" | "nevermind" | "stop" | "annule" | "laisse" | "laisse tomber" | "dont" | "don t")
}

/// Could this be about files, folders or apps at all? (Then the model reads it; else it's a chat.)
fn gate(low: &str) -> bool {
    const W: [&str; 71] = [
        "move", "put", "copy", "duplicate", "displace", "transfer", "bring", "take", "send", "drop", "place", "zip", "unzip", "compress", "decompress", "extract", "unpack", "pack", "archive", "rename",
        "call", "delete", "remove", "trash", "bin", "throw", "erase", "find", "search", "locate", "show", "where", "open", "launch", "start", "run", "create", "make", "folder", "file", "files",
        "deplace", "deplacer", "mets", "met", "mettre", "copie", "copier", "transfere", "range", "compresse", "compresser", "decompresse", "extrais", "archiver", "renomme", "renommer", "supprime",
        "supprimer", "efface", "jette", "corbeille", "trouve", "cherche", "ouvre", "ouvrir", "lance", "cree", "creer", "dossier", "fichier",
    ];
    low.split(' ').any(|w| W.contains(&w))
}

/// What needs no model: answers to what he just asked, "stop", "undo".
pub fn quick(text: &str) -> Option<Heard> {
    let low = plain(text);
    let fr = french(&low);
    let stop = matches!(low.as_str(), "stop" | "stop it" | "cancel" | "arrete" | "arrete toi" | "stoppe" | "annule") && BUSY.load(Ordering::SeqCst);
    if stop {
        STOP.store(true, Ordering::SeqCst);
        return Some(Heard::Say(t(fr, "Okay, stopping!", "D'accord, j'arrête !")));
    }
    // (an old question is no longer one)
    let pending = lock(&PENDING).take().filter(|p| p.1.elapsed() < Duration::from_secs(300)).map(|p| p.0);
    if let Some(p) = pending {
        let fr = match &p {
            Pending::Which(a, ..) | Pending::Where(a) | Pending::Name(a) => a.fr,
            Pending::Sure(j) => j.fr,
            Pending::Pc(_, fr) | Pending::Write(_, fr) | Pending::Mail(_, fr) | Pending::Learn(.., fr) | Pending::Order(_, fr) | Pending::Paws(_, _, fr) | Pending::Clear(_, fr) => *fr,
        };
        if let Pending::Mail(d, fr) = p {
            return crate::mail::answered(d, text, fr);
        }
        if let Pending::Write(d, fr) = p {
            return crate::whats::answered(d, text, fr);
        }
        if is_no(&low) {
            return Some(Heard::Say(t(fr, "Okay, I won't touch anything.", "D'accord, je ne touche à rien.")));
        }
        match p {
            Pending::Sure(job) if is_yes(text) => return Some(go(job)),
            Pending::Pc(p, fr) if is_yes(text) => return Some(Heard::Say(crate::pc::act(p, fr))),
            Pending::Clear(ids, fr) if is_yes(text) => {
                let mut s = crate::brain::store();
                ids.iter().for_each(|id| s.set_done(*id, true));
                return Some(Heard::Say(t(fr, "\u{2713} Done: they're off your list.", "\u{2713} C'est fait : ils ne sont plus sur ta liste.")));
            }
            Pending::Order(o, _) if is_yes(text) => return Some(Heard::Order(o)),
            Pending::Paws(p, c, fr) if is_yes(text) => return Some(Heard::Paws(p, c, fr)),
            Pending::Learn(said, order, fr) if is_yes(text) => {
                let ok = crate::order::learn(&said, &order);
                return Some(Heard::Say(if ok { t(fr, "\u{2713} Learned! I'll remember.", "\u{2713} Appris ! Je m'en souviendrai.") } else { t(fr, "I couldn't write that down.", "Je n'ai pas pu le noter.") }));
            }
            Pending::Name(mut ask) if !gate(&low) || low.split(' ').count() <= 3 => {
                let n = text.trim().trim_matches(|c: char| matches!(c, '"' | '\'' | '«' | '»' | '“' | '”' | ' '));
                ask.name = n.to_string();
                return Some(resolve(&Hands::new(), ask));
            }
            Pending::Which(mut ask, said, options) => {
                if let Some(p) = chosen(&low, &options) {
                    ask.chosen.push((said, p));
                    return Some(resolve(&Hands::new(), ask));
                }
            }
            Pending::Where(mut ask) if !gate(&low) || low.split(' ').count() <= 3 => {
                ask.to = text.trim().to_string();
                return Some(resolve(&Hands::new(), ask));
            }
            _ => {}
        }
    }
    if let Some(dir) = to_tidy(&low) {
        return Some(tidy(&Hands::new(), dir, speaks_french(&low, fr)));
    }
    if is_no(&low) && crate::banter::not_that() {
        return Some(Heard::Say(t(fr, "Okay! \u{1F43E}", "D'accord ! \u{1F43E}")));
    }
    // "do it": what you were just talking about
    if is_yes(text) {
        if let Some(h) = crate::banter::go_on(text) {
            return Some(h);
        }
        return Some(Heard::Say(t(fr, "Yes to what? \u{1F43E} I wasn't waiting for an answer: tell me what you'd like me to do.", "Oui à quoi ? \u{1F43E} Je n'attendais pas de réponse : dis-moi ce que je dois faire.")));
    }
    let undo = matches!(low.as_str(), "undo" | "undo it" | "undo that" | "undo this" | "put it back" | "put them back" | "annule" | "annule ca" | "defais ca" | "remets le" | "remets la" | "remets les" | "remets le a sa place");
    undo.then(|| Heard::Say(undo_last(fr)))
}

/// A question about the PC itself, with its answers.
pub fn asks(p: crate::pc::Pc, question: String, fr: bool) -> Heard {
    wait_for(Pending::Pc(p, fr));
    Heard::Say(question + &t(fr, " (yes / no)", " (oui / non)"))
}

/// A question about a mail he is to send.
pub fn asks_to_mail(d: crate::mail::Draft, question: String, fr: bool) -> Heard {
    wait_for(Pending::Mail(d, fr));
    Heard::Say(question)
}

/// A question about a message he is to send.
pub fn asks_to_write(d: crate::whats::Draft, question: String, fr: bool) -> Heard {
    wait_for(Pending::Write(d, fr));
    Heard::Say(question)
}

/// "Cancel everything tomorrow": which ones, and are you sure?
pub fn asks_to_clear(notes: Vec<(u64, String)>, fr: bool) -> String {
    let list: Vec<String> = notes.iter().take(8).map(|n| format!("\n\u{2022} {}", n.1)).collect();
    let more = if notes.len() > 8 { "\n\u{2026}" } else { "" };
    let n = notes.len();
    wait_for(Pending::Clear(notes.into_iter().map(|n| n.0).collect(), fr));
    t(fr, &format!("Cancel {}?{}{more}\n(yes / no)", if n == 1 { "this one".into() } else { format!("these {n}") }, list.concat()), &format!("J'annule {} ?{}{more}\n(oui / non)", if n == 1 { "celui-ci".into() } else { format!("ces {n}-là") }, list.concat()))
}

/// "How do I take a screenshot?": he can do that himself.
pub fn offers(order: String, fr: bool) -> String {
    let s = t(fr, &format!("I can do that for you: \"{order}\". Shall I? (yes / no)"), &format!("Je peux le faire pour toi : « {order} ». J'y vais ? (oui / non)"));
    wait_for(Pending::Order(order, fr));
    s
}

/// "Enhance my picture", without its name: this one?
pub fn asks_which(p: PathBuf, c: crate::crafts::Craft, fr: bool) -> String {
    let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let s = t(fr, &format!("Your newest one is \"{name}\". That one? (yes / no) Or drop another on me!"), &format!("Ta plus récente est « {name} ». Celle-là ? (oui / non) Ou dépose-en une autre sur moi !"));
    wait_for(Pending::Paws(p, c, fr));
    s
}

/// He didn't get `said`, then did get `order`: is it the same?
pub fn asks_to_learn(said: String, order: String, fr: bool) -> String {
    let s = t(fr, &format!("I didn't get \"{said}\" before. Next time, shall it mean \"{order}\"? (yes / no)"), &format!("Je n'avais pas compris « {said} ». La prochaine fois, ça veut dire « {order} » ? (oui / non)"));
    wait_for(Pending::Learn(said, order, fr));
    s
}

/// He made this himself (a picture of the screen): "undo" and "zip it" know it.
pub fn made(p: PathBuf) {
    made_all(vec![p]);
}

pub fn made_all(v: Vec<PathBuf>) {
    lock(&DONE).push(v.iter().cloned().map(Undo::Made).collect());
    *lock(&LAST) = v;
}

/// What the last thing was about ("it").
pub fn last() -> Vec<PathBuf> {
    lock(&LAST).clone()
}

/// "tidy up my downloads", "range le bureau": the folder's name, when that is all you say.
fn to_tidy(low: &str) -> Option<String> {
    const DO: [&str; 12] = ["tidy", "clean", "organize", "organise", "sort", "range", "ranger", "trie", "trier", "nettoie", "nettoyer", "organiser"];
    let mut w: Vec<&str> = low.split(' ').filter(|w| !matches!(*w, "please" | "momo" | "can" | "could" | "you" | "peux" | "tu" | "stp" | "up" | "out" | "all" | "files" | "fichiers")).collect();
    if w.len() < 2 || !DO.contains(&w.remove(0)) {
        return None;
    }
    let dir = bare(&w.join(" "));
    Hands::new().known(&dir).map(|_| dir)
}

/// The folder a file of this kind goes to.
fn kind(p: &Path, fr: bool) -> Option<&'static str> {
    let e = p.extension()?.to_string_lossy().to_lowercase();
    let (en, f) = match e.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "heic" | "svg" | "tif" | "tiff" | "psd" | "avif" => ("Pictures", "Images"),
        "mp4" | "mov" | "mkv" | "avi" | "webm" | "wmv" | "m4v" => ("Videos", "Vidéos"),
        "mp3" | "wav" | "flac" | "m4a" | "ogg" | "aac" | "opus" => ("Music", "Musique"),
        "pdf" | "doc" | "docx" | "odt" | "rtf" | "txt" | "md" | "xls" | "xlsx" | "ods" | "csv" | "ppt" | "pptx" | "odp" | "epub" | "pages" => ("Documents", "Documents"),
        "zip" | "rar" | "7z" | "tar" | "gz" | "tgz" => ("Archives", "Archives"),
        "exe" | "msi" | "msix" | "appx" | "iso" | "apk" => ("Apps", "Applications"),
        _ => return None,
    };
    Some(if fr { f } else { en })
}

/// Looks what there is to tidy, and asks. Folders, shortcuts and what he doesn't know stay.
fn tidy(h: &Hands, dir: String, fr: bool) -> Heard {
    match h.known(&dir) {
        Some(at) => tidy_at(h, at, fr),
        None => Heard::NotMine,
    }
}

/// A folder put into his paws: what he would do with what lies in it (a question, or why not).
pub fn tidy_this(at: &Path, fr: bool) -> String {
    // (a "yes" after this is about this folder, nothing older)
    crate::care::drop_questions();
    crate::brain::drop_rest();
    let h = Hands::new();
    if h.may(at).is_err() {
        return t(fr, "I'd better not touch that folder.", "Ce dossier-là, je préfère ne pas y toucher.");
    }
    match tidy_at(&h, at.to_path_buf(), fr) {
        Heard::Say(s) => s,
        _ => String::new(),
    }
}

fn tidy_at(h: &Hands, at: PathBuf, fr: bool) -> Heard {
    let what: Vec<PathBuf> = h.all(&at, "*").into_iter().filter(|p| p.is_file() && kind(p, fr).is_some() && h.may_take(p).is_ok()).take(500).collect();
    let place = h.say(&at);
    if what.is_empty() {
        return Heard::Say(t(fr, &format!("{place} is tidy already! \u{1F43E}"), &format!("{place}, c'est déjà bien rangé ! \u{1F43E}")));
    }
    let mut n: Vec<(&str, usize)> = Vec::new();
    for k in what.iter().filter_map(|p| kind(p, fr)) {
        match n.iter_mut().find(|x| x.0 == k) {
            Some(x) => x.1 += 1,
            None => n.push((k, 1)),
        }
    }
    let list = n.iter().map(|(k, c)| format!("{k} ({c})")).collect::<Vec<_>>().join(", ");
    let s = t(
        fr,
        &format!("In {place} I'd put {} loose file{} into folders by kind: {list}. Folders, shortcuts and anything else stay where they are. Shall I? (yes / no)", what.len(), if what.len() == 1 { "" } else { "s" }),
        &format!("Dans {place}, je mettrais {} fichier{} dans des dossiers par type : {list}. Les dossiers, les raccourcis et le reste ne bougent pas. J'y vais ? (oui / non)", what.len(), if what.len() < 2 { "" } else { "s" }),
    );
    wait_for(Pending::Sure(Job { act: Act::Tidy, what, to: Some(at), name: None, make: None, fr, undo: vec![] }));
    Heard::Say(s)
}

/// Which one of these you mean: "2", "the second", "the one in Downloads".
fn chosen(low: &str, options: &[PathBuf]) -> Option<PathBuf> {
    let nth = |w: &str| match w {
        "1" | "first" | "premier" | "premiere" | "one" => Some(0),
        "2" | "second" | "deuxieme" | "two" | "deux" => Some(1),
        "3" | "third" | "troisieme" | "three" | "trois" => Some(2),
        "4" | "fourth" | "quatrieme" | "four" | "quatre" => Some(3),
        "5" | "fifth" | "cinquieme" | "five" | "cinq" => Some(4),
        "last" | "dernier" | "derniere" => Some(options.len() - 1),
        _ => None,
    };
    let words: Vec<&str> = low.split(' ').filter(|w| !matches!(*w, "the" | "one" | "in" | "on" | "le" | "la" | "un" | "celui" | "celle" | "dans" | "sur" | "du" | "de" | "number" | "numero" | "please")).collect();
    if words.is_empty() {
        return None;
    }
    if let [w] = words[..] {
        if let Some(i) = nth(w) {
            return options.get(i).cloned();
        }
    }
    let h = Hands::new();
    let fits: Vec<&PathBuf> = options
        .iter()
        .filter(|p| {
            let s = plain(&h.say(p));
            words.iter().all(|w| s.split(' ').any(|x| x == *w))
        })
        .collect();
    (fits.len() == 1).then(|| fits[0].clone())
}

/// What our own model read (mind.rs), turned into a job; `NotMine` when it asks for nothing here.
pub fn plan(text: &str, r: &Read) -> Heard {
    let low = plain(text);
    // ("don't delete my photos" is no order; "I don't need it, delete it" is one)
    let not = low.split(' ').any(|w| matches!(w, "don" | "dont" | "not" | "never" | "ne" | "pas" | "jamais" | "surtout"));
    let need = low.contains("need") || low.contains("besoin");
    if r.want == "tidy" && !not {
        let dir = bare(&r.joined('F'));
        return if dir.is_empty() { Heard::NotMine } else { tidy(&Hands::new(), dir, crate::talk::french(text)) };
    }
    if !not {
        if let Some(h) = seek(&Hands::new(), &low, r) {
            return h;
        }
    }
    let last = !lock(&LAST).is_empty();
    if (not && !need && r.want != "find") || r.sure < if gate(&low) { 0.45 } else { 0.7 } {
        return Heard::NotMine;
    }
    let Some(mut ask) = form(&fill(r, crate::talk::french(text)), &low, last) else { return Heard::NotMine };
    // "put my photos in it": the folder he just made or found
    if matches!(ask.act, Act::Move | Act::Copy) && !ask.items.iter().any(|i| i == "@last") {
        let into = matches!(&*plain(&r.joined('T')), "it" | "there" | "that folder" | "this folder" | "that" | "dedans" | "la dedans" | "ce dossier" | "interieur");
        let there = into || ["in it", "into it", "in there", "inside", "dedans", "la dedans"].iter().any(|s| low.ends_with(s));
        if there && lock(&LAST).first().is_some_and(|p| p.is_dir()) {
            ask.to = "@last".into();
        }
    }
    if BUSY.load(Ordering::SeqCst) {
        return Heard::Say(t(ask.fr, "One thing at a time! I'm still busy with the last one. Say \"stop\" if I should drop it.", "Une chose à la fois ! Je m'occupe encore de la précédente. Dis « stop » si je dois arrêter."));
    }
    STOP.store(false, Ordering::SeqCst);
    resolve(&Hands::new(), ask)
}

/// "The last file I downloaded", "the PDF from yesterday", "my biggest files": files by when they
/// came or how big they are.
fn seek(h: &Hands, low: &str, r: &Read) -> Option<Heard> {
    let w: Vec<&str> = low.split(' ').collect();
    let has = |v: &[&str]| w.iter().any(|x| v.contains(x));
    let fr = crate::talk::french(low);
    let newest = has(&["last", "latest", "newest", "recent", "dernier", "derniere", "derniers", "dernieres", "recents", "recentes"]);
    let big = has(&["biggest", "largest", "big", "huge", "heaviest", "gros", "grosses", "volumineux", "lourds"]);
    let day = if has(&["yesterday", "hier"]) {
        Some((1, 1))
    } else if has(&["today"]) || low.contains("aujourd hui") || low.contains("this morning") || low.contains("ce matin") {
        Some((0, 0))
    } else if low.contains("this week") || low.contains("cette semaine") {
        Some((6, 0))
    } else {
        // "from the last 3 days"
        w.windows(2).find(|x| matches!(x[1], "days" | "jours")).and_then(|x| x[0].parse::<u64>().ok()).map(|n| (n, 0))
    };
    if !(newest || big || day.is_some()) {
        return None;
    }
    // what sort of file
    let (kind, many) = w.iter().find_map(|x| {
        Some(match *x {
            "file" | "fichier" => ("*", false),
            "files" | "fichiers" => ("*", true),
            "download" | "telechargement" if newest => ("*", false),
            "pdf" => ("pdfs", false),
            "pdfs" => ("pdfs", true),
            "photo" | "picture" | "image" => ("photos", false),
            "photos" | "pictures" | "images" => ("photos", true),
            "screenshot" | "capture" => ("shots", false),
            "screenshots" | "captures" => ("shots", true),
            "video" => ("videos", false),
            "videos" => ("videos", true),
            "document" | "doc" => ("documents", false),
            "documents" | "docs" => ("documents", true),
            "zip" | "archive" => ("zips", false),
            _ => return None,
        })
    })?;
    let act = match &*r.want {
        // (a reminder, a note, a song... may speak of files too)
        w if !matches!(w, "move" | "copy" | "zip" | "delete" | "rename" | "find" | "open" | "other") => return None,
        "move" | "copy" | "zip" | "delete" | "rename" if r.sure < 0.6 => return None,
        "move" => Act::Move,
        "copy" => Act::Copy,
        "zip" => Act::Zip,
        "delete" => Act::Delete,
        "rename" => Act::Rename,
        "find" => Act::Find,
        _ if has(&["open", "ouvre", "ouvrir"]) => Act::Open,
        _ if has(&["find", "show", "where", "what", "which", "list", "trouve", "montre", "ou", "quel", "quels", "cherche", "liste"]) => Act::Find,
        "open" => Act::Open,
        _ if ["the last", "my last", "last ", "the latest", "my latest", "the biggest", "my biggest", "les dernier", "le dernier", "la dernier", "mes dernier", "les plus gros"].iter().any(|s| low.starts_with(s)) => Act::Find,
        _ => return None,
    };
    // where
    let mut dirs: Vec<PathBuf> = Vec::new();
    let from = plain(&r.joined('F'));
    if has(&["downloaded", "downloads", "download", "telecharge", "telechargements", "telechargement", "telechargee"]) {
        dirs.extend(h.known("downloads"));
    }
    if has(&["desktop", "bureau"]) && !plain(&r.joined('T')).contains("desktop") && !plain(&r.joined('T')).contains("bureau") {
        dirs.extend(h.known("desktop"));
    }
    if dirs.is_empty() && !from.is_empty() {
        dirs.extend(h.known(&bare(&from)));
    }
    if dirs.is_empty() {
        dirs = ["desktop", "downloads", "documents", "pictures", "videos"].iter().filter_map(|k| h.known(k)).collect();
    }
    // any other word of the thing is in its name ("the last report pdf")
    const SMALL: &[&str] = &[
        "the", "a", "my", "i", "of", "from", "in", "on", "that", "which", "is", "are", "was", "me", "all", "have", "ve", "got", "just", "s", "last", "latest", "newest", "recent", "most", "biggest", "largest", "big", "huge", "heaviest", "yesterday", "today", "this", "week", "morning", "downloaded", "download", "downloads", "desktop", "saved", "made", "took", "taken", "one", "ones", "pc", "computer", "folder", "please", "did", "to", "very", "really", "created", "edited", "worked", "word",
        "days", "jours", "file", "files", "le", "la", "les", "mon", "ma", "mes", "de", "du", "des", "d", "l", "j", "ai", "que", "qui", "plus", "dernier", "derniere", "derniers", "dernieres", "recents", "recentes", "gros", "grosses", "volumineux", "lourds", "hier", "aujourd", "hui", "ce", "cette", "semaine", "matin", "telecharge", "telechargee", "telechargement", "telechargements", "bureau", "sur", "dans", "ordi", "pris", "prise", "ecran", "un", "une", "tous", "toutes",
        "pdf", "pdfs", "photo", "photos", "picture", "pictures", "image", "images", "screenshot", "screenshots", "capture", "captures", "video", "videos", "document", "documents", "doc", "docs", "zip", "archive", "fichier", "fichiers",
    ];
    let item = plain(&r.all('I').join(" "));
    let names: Vec<&str> = item.split(' ').filter(|x| !x.is_empty() && !SMALL.contains(x) && x.parse::<u32>().is_err()).collect();
    let pats: Vec<&str> = match kind {
        "*" => vec![],
        "shots" => patterns("png").into_iter().chain(patterns("jpg")).flatten().copied().collect(),
        "zips" => patterns("zips")?.to_vec(),
        k => patterns(k)?.to_vec(),
    };
    let now = std::time::SystemTime::now();
    let minutes = crate::notes::now().rem_euclid(1440) as u64;
    // (whole days, by your clock)
    let days_ago = |t: std::time::SystemTime| now.duration_since(t).map_or(0, |d| { let m = d.as_secs() / 60; if m <= minutes { 0 } else { (m - minutes) / 1440 + 1 } });
    let mut v: Vec<_> = h
        .files(&dirs)
        .into_iter()
        .filter(|(p, at, _)| {
            let n = p.file_name().map(|n| plain(&n.to_string_lossy())).unwrap_or_default();
            let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            let kind_ok = pats.is_empty() || pats.iter().any(|p| p.trim_start_matches("*.") == ext);
            let shot = kind != "shots" || ["screenshot", "capture", "screen"].iter().any(|s| n.contains(s));
            let part = matches!(&*ext, "crdownload" | "part" | "tmp" | "lnk" | "ini" | "url");
            kind_ok && shot && !part && names.iter().all(|x| n.contains(x)) && day.is_none_or(|(a, b)| (b..=a).contains(&days_ago(*at)))
        })
        .collect();
    if big {
        v.sort_by_key(|x| std::cmp::Reverse(x.2));
    } else {
        v.sort_by_key(|x| std::cmp::Reverse(x.1));
    }
    if v.is_empty() {
        // (then it is a name like any other)
        if !names.is_empty() {
            return None;
        }
        return Some(Heard::Say(t(fr, "I looked, but I found nothing like that.", "J'ai regardé, mais je n'ai rien trouvé de tel.")));
    }
    let count = w.iter().enumerate().filter(|(i, _)| !matches!(w.get(i + 1), Some(&("days" | "jours")))).find_map(|(_, x)| x.parse::<usize>().ok()).filter(|n| (1..=50).contains(n) && many);
    // several to do something with: only as many as you said, or all of a day
    let take = match (many, count, act) {
        (false, ..) if newest || big => 1,
        (_, Some(n), _) => n,
        (_, _, Act::Find) => 6,
        (true, None, _) if day.is_some() => 50,
        (true, None, _) => return Some(Heard::Say(t(fr, "How many of them? For example \"the last 5 photos\".", "Combien ? Par exemple « les 5 dernières photos »."))),
        _ => 6,
    };
    let more = v.len() > take && take == 50;
    if more {
        return Some(Heard::Say(t(fr, "That's a lot of files: tell me how many, or which folder.", "Ça fait beaucoup de fichiers : dis-moi combien, ou dans quel dossier.")));
    }
    v.truncate(take);
    let paths: Vec<PathBuf> = v.iter().map(|x| x.0.clone()).collect();
    if act == Act::Find && paths.len() > 1 {
        let size = |b: u64| if b >= 1 << 30 { format!("{:.1} GB", b as f64 / (1u64 << 30) as f64) } else if b >= 1 << 20 { format!("{} MB", b >> 20) } else { format!("{} KB", (b >> 10).max(1)) };
        let mut s = t(fr, if big { "The biggest I found:" } else { "Here's what I found:" }, if big { "Les plus gros que j'ai trouvés :" } else { "Voilà ce que j'ai trouvé :" });
        for (p, _, b) in &v {
            let place = p.parent().map(|d| h.say(d)).unwrap_or_default();
            s += &format!("\n\u{2022} {} ({}, {place})", p.file_name().unwrap_or_default().to_string_lossy(), if fr { size(*b).replace('B', "o") } else { size(*b) });
        }
        *lock(&LAST) = paths;
        return Some(Heard::Say(s));
    }
    if BUSY.load(Ordering::SeqCst) {
        return Some(Heard::Say(t(fr, "One thing at a time! I'm still busy with the last one.", "Une chose à la fois ! Je m'occupe encore de la précédente.")));
    }
    STOP.store(false, Ordering::SeqCst);
    let ask = Ask { act, items: paths.iter().map(|p| p.to_string_lossy().into_owned()).collect(), from: String::new(), to: path(&r.joined('T')), name: r.whole('N'), folders: None, fr, chosen: vec![] };
    // several at once from a day you only described: which ones?
    if act == Act::Open && paths.len() > 1 {
        return Some(which(h, Ask { items: vec!["@these".into()], ..ask }, "@these", paths.into_iter().map(|p| Hit { path: p, score: 100 }).collect()));
    }
    Some(resolve(h, ask))
}

/// The kinds of files people name together ("all the photos"), as patterns.
fn patterns(low: &str) -> Option<&'static [&'static str]> {
    Some(match low {
        "pdf" | "pdfs" | "pdf files" | "fichiers pdf" => &["*.pdf"],
        "photos" | "photo" | "pictures" | "images" | "screenshots" | "captures d ecran" => &["*.jpg", "*.jpeg", "*.png", "*.heic", "*.webp", "*.gif", "*.bmp"],
        "videos" | "movies" | "films" => &["*.mp4", "*.mov", "*.mkv", "*.avi", "*.webm"],
        "songs" | "music files" | "chansons" | "musiques" | "music" => &["*.mp3", "*.wav", "*.flac", "*.m4a", "*.ogg"],
        "mp3" | "mp3s" => &["*.mp3"],
        "jpg" | "jpgs" => &["*.jpg", "*.jpeg"],
        "png" | "pngs" => &["*.png"],
        "documents" | "docs" => &["*.pdf", "*.doc", "*.docx", "*.odt", "*.txt", "*.rtf", "*.xlsx", "*.pptx"],
        "word files" | "word documents" | "fichiers word" => &["*.doc", "*.docx"],
        "excel files" | "spreadsheets" | "fichiers excel" => &["*.xls", "*.xlsx", "*.csv"],
        "zip files" | "zips" | "archives" | "fichiers zip" => &["*.zip", "*.rar", "*.7z"],
        "text files" | "fichiers texte" => &["*.txt"],
        "installers" => &["*.exe", "*.msi"],
        "files" | "fichiers" | "everything" | "whole lot" | "tout" | "contenu" | "stuff" => &["*"],
        _ => return None,
    })
}

/// A name without the small words around it, and whether those said "all" or "folder".
fn name(said: &str) -> (String, bool, Option<bool>) {
    let words: Vec<&str> = said.split_whitespace().collect();
    let (mut a, mut all, mut folder) = (0, false, None);
    let mut b = words.len();
    let sort = |w: &str| match w {
        "folder" | "directory" | "dossier" | "repertoire" => Some(true),
        "file" | "document" | "picture" | "photo" | "image" | "fichier" => Some(false),
        _ => None,
    };
    while a + 1 < b {
        let w = plain(words[a]);
        match w.as_str() {
            "all" | "every" | "tous" | "toutes" | "tout" => all = true,
            "the" | "my" | "our" | "a" | "an" | "of" | "that" | "le" | "la" | "les" | "mon" | "ma" | "mes" | "un" | "une" | "l" | "du" | "de" | "called" | "named" | "nomme" | "appele" => {}
            _ if sort(&w).is_some() => folder = sort(&w),
            _ => break,
        }
        a += 1;
    }
    if a + 1 < b {
        if let Some(k) = sort(&plain(words[b - 1])).filter(|_| matches!(plain(words[b - 1]).as_str(), "folder" | "directory" | "file")) {
            folder = Some(k);
            b -= 1;
        }
    }
    let quote = |c: char| matches!(c, '"' | '\'' | '«' | '»' | '“' | '”' | '’' | ' ');
    let mut s = words[a..b].join(" ");
    // ("l'image" is one word with its "l'")
    for p in ["l'", "l’", "d'", "d’"] {
        if s.to_lowercase().starts_with(p) && s.chars().count() > 3 {
            s = s.chars().skip(2).collect();
        }
    }
    (s.trim_matches(quote).to_string(), all, folder)
}

/// "the folder Invoices in documents": "documents/Invoices".
fn path(said: &str) -> String {
    let home = Hands::at(PathBuf::from("C:\\"));
    for cut in [" in ", " inside ", " on ", " dans ", " sur "] {
        if let Some((inner, outer)) = said.rsplit_once(cut) {
            let outer = name(outer).0;
            if home.known(&outer).is_some() {
                return format!("{outer}/{}", name(inner).0);
            }
        }
    }
    name(said).0
}

/// The form `form` checks.
fn fill(r: &Read, fr: bool) -> Value {
    let (mut items, mut kind) = (Vec::<String>::new(), "any");
    for said in r.all('I') {
        let low = plain(&said);
        if matches!(low.as_str(), "it" | "this" | "that" | "them" | "these" | "those" | "this one" | "the last one" | "this file" | "that file" | "those files" | "this folder" | "that folder" | "ca" | "cela" | "le" | "la" | "les" | "ce fichier" | "ce dossier" | "cette archive" | "celui ci" | "tout ca" | "le dernier" | "ce zip" | "this archive" | "that zip") {
            items.push("@last".into());
            continue;
        }
        let (n, all, folder) = name(&said);
        // (only "my" was marked: the name is elsewhere)
        if matches!(plain(&n).as_str(), "" | "the" | "my" | "a" | "le" | "la" | "les" | "mon" | "ma" | "mes" | "folder" | "file" | "dossier" | "fichier") {
            continue;
        }
        // "my downloads" to open is the folder; "all my photos" are files
        let home = Hands::at(PathBuf::from("C:\\")).known(&n).is_some();
        match patterns(&plain(&n)).filter(|_| all || !(home && matches!(&*r.want, "open" | "find" | "zip" | "copy"))) {
            Some(p) => items.extend(p.iter().map(|p| p.to_string())),
            None => items.push(n),
        }
        match folder {
            Some(true) => kind = "folder",
            Some(false) if kind == "any" => kind = "file",
            _ => {}
        }
    }
    let (mut from, mut to) = (path(&r.joined('F')), path(&r.joined('T')));
    // "open my downloads": the place is the thing
    if items.is_empty() && matches!(&*r.want, "open" | "find" | "zip") {
        items.extend([std::mem::take(&mut from), std::mem::take(&mut to)].into_iter().find(|p| !p.is_empty()));
    }
    let new = r.whole('N');
    json!({"action": r.want, "items": items, "kind": kind, "from": from, "to": to,
        "new_name": new.trim_matches(|c: char| matches!(c, '"' | '\'' | '«' | '»' | '“' | '”' | ' ')), "language": if fr { "fr" } else { "en" }})
}

/// The filled-in form, checked: names you never said are not taken.
fn form(v: &Value, low: &str, last: bool) -> Option<Ask> {
    let act = match v["action"].as_str()? {
        "move" => Act::Move,
        "copy" => Act::Copy,
        "zip" => Act::Zip,
        "unzip" => Act::Unzip,
        "rename" => Act::Rename,
        "new_folder" => Act::NewFolder,
        "delete" => Act::Delete,
        "find" => Act::Find,
        "open" => Act::Open,
        _ => return None,
    };
    let s = |k: &str| v[k].as_str().unwrap_or("").trim().to_string();
    let said = |n: &str| plain(n).split(' ').any(|w| !w.is_empty() && low.contains(w));
    let items: Vec<String> = v["items"]
        .as_array()?
        .iter()
        .filter_map(|i| i.as_str())
        .map(|i| i.trim().to_string())
        .filter(|i| if i == "@last" { last } else { i.starts_with('*') || said(i) })
        .take(20)
        .collect();
    if items.is_empty() && act != Act::NewFolder {
        return None;
    }
    let kind = v["kind"].as_str().unwrap_or("any");
    // (places go by other names too: "bureau" is "desktop")
    let place = |k: &str| {
        let p = s(k);
        let home = Hands::at(PathBuf::from("C:\\"));
        let ok = p.split(['/', '\\']).all(|x| home.known(x).is_some() || said(x));
        if ok { p } else { String::new() }
    };
    let name = Some(s("new_name")).filter(|n| said(n)).unwrap_or_default();
    Some(Ask {
        act,
        items,
        from: place("from"),
        to: place("to"),
        name,
        folders: match kind {
            "file" => Some(false),
            "folder" => Some(true),
            _ => None,
        },
        fr: speaks_french(low, v["language"] == "fr"),
        chosen: vec![],
    })
}

/// Without the words around a name: "in my School folder" is "School".
pub fn bare(s: &str) -> String {
    const W: [&str; 29] = [
        "in", "into", "to", "the", "my", "on", "folder", "file", "directory", "a", "dans", "sur", "vers", "le", "la", "les", "mon", "ma", "mes", "l", "dossier", "fichier", "un", "une", "au", "aux", "du", "de", "please",
    ];
    let w: Vec<&str> = s.split_whitespace().collect();
    let is = |x: &&str| W.contains(&plain(x).as_str());
    let a = w.iter().take_while(|x| is(x)).count();
    let b = w.iter().rev().take_while(|x| is(x)).count();
    if a + b >= w.len() { s.trim().into() } else { w[a..w.len() - b].join(" ") }
}

fn wait_for(p: Pending) {
    // (one question at a time)
    crate::care::forget();
    *lock(&PENDING) = Some((p, Instant::now()));
}

fn which(h: &Hands, ask: Ask, said: &str, hits: Vec<Hit>) -> Heard {
    let mut s = if said == "@these" { t(ask.fr, "Which one?", "Lequel ?") } else { t(ask.fr, &format!("I found several for \"{said}\". Which one?"), &format!("J'en ai trouvé plusieurs pour « {said} ». Lequel ?")) };
    let options: Vec<PathBuf> = hits.into_iter().map(|h| h.path).take(5).collect();
    for (i, p) in options.iter().enumerate() {
        s += &format!("\n{}. {}", i + 1, h.say(p));
    }
    wait_for(Pending::Which(ask, said.into(), options));
    Heard::Say(s)
}

/// Why not, in words.
pub fn why(e: &str, fr: bool) -> String {
    let (en, f) = match e {
        "system" => ("that belongs to Windows or to an app, so I keep my paws off it", "ça appartient à Windows ou à une appli, je n'y touche pas"),
        "big" => ("that's one of your main folders, it has to stay where it is", "c'est un de tes dossiers principaux, il doit rester à sa place"),
        "gone" => ("it isn't there any more", "ce n'est plus là"),
        "in use" => ("another app is using it: close it there first", "une autre appli l'utilise : ferme-le d'abord"),
        "not allowed" => ("Windows doesn't let me", "Windows ne me laisse pas faire"),
        "disk full" => ("the disk is full", "le disque est plein"),
        "taken" => ("something else is in its place now", "autre chose a pris sa place"),
        "already there" => ("it's already there", "c'est déjà là"),
        "inside itself" => ("a folder can't go inside itself", "un dossier ne peut pas aller dans lui-même"),
        "too big" => ("it's too big for a zip I can make (4 GB at most)", "c'est trop gros pour un zip (4 Go maximum)"),
        "not an archive" => ("that isn't a zip or another archive", "ce n'est pas une archive"),
        "broken archive" | "unknown archive" => ("I can't read that archive", "je n'arrive pas à lire cette archive"),
        "locked archive" => ("that archive has a password", "cette archive a un mot de passe"),
        "unsafe archive" => ("that archive tries to write outside its folder, so I left it alone", "cette archive essaie d'écrire hors de son dossier, je l'ai laissée"),
        "bad name" => ("Windows doesn't take that name", "Windows n'accepte pas ce nom"),
        "name too long" => ("the name gets too long", "le nom devient trop long"),
        "no bin" => ("that drive has no Recycle Bin, so it would be gone for good. Do that one yourself", "ce disque n'a pas de corbeille, ce serait définitif. Fais-le toi-même"),
        "gone for good" => ("it was too big for the bin, so Windows deleted it for good after asking you", "c'était trop gros pour la corbeille, Windows l'a supprimé définitivement après t'avoir demandé"),
        "only copied" => ("I brought a complete copy there, but the original is still in its old place too", "j'y ai mis une copie complète, mais l'original est resté à sa place aussi"),
        "stopped" => ("you told me to stop", "tu m'as dit d'arrêter"),
        e => return e.to_string(),
    };
    t(fr, en, f)
}

/// "report.pdf", or "12 things (a.pdf, b.pdf, c.pdf…)".
pub fn names(v: &[PathBuf], fr: bool) -> String {
    let n = |p: &PathBuf| p.file_name().unwrap_or(p.as_os_str()).to_string_lossy().into_owned();
    match v {
        [] => String::new(),
        [one] => n(one),
        _ => {
            let some: Vec<String> = v.iter().take(3).map(n).collect();
            format!("{} {} ({}{})", v.len(), t(fr, "things", "éléments"), some.join(", "), if v.len() > 3 { "\u{2026}" } else { "" })
        }
    }
}

/// Looks up the real files, and asks when it isn't clear.
fn resolve(h: &Hands, mut ask: Ask) -> Heard {
    // only one place, and it isn't in there: then that is where it goes
    if matches!(ask.act, Act::Move | Act::Copy) && ask.to.is_empty() && !ask.from.is_empty() && !ask.items.iter().any(|i| i.starts_with('*')) {
        let dirs = h.place(&ask.from);
        if !dirs.is_empty() && !ask.items.iter().any(|i| dirs.iter().any(|d| !h.find(i, Some(&d.path), None).is_empty())) {
            ask.to = std::mem::take(&mut ask.from);
        }
    }
    let fr = ask.fr;
    let no = |e: &str| {
        WELL.store(false, Ordering::SeqCst);
        Heard::Say(t(fr, &format!("I can't do that: {}.", why(e, false)), &format!("Je ne peux pas : {}.", why(e, true))))
    };
    let missing = |n: &str| {
        WELL.store(false, Ordering::SeqCst);
        Heard::Say(t(fr, &format!("I couldn't find \"{n}\" in your folders. Is that its exact name?"), &format!("Je n'ai pas trouvé « {n} » dans tes dossiers. C'est bien son nom ?")))
    };
    let picked = |said: &str| ask.chosen.iter().find(|c| c.0 == said).map(|c| c.1.clone());
    let place = |said: &str| match picked(said).or_else(|| lock(&LAST).first().filter(|p| said == "@last" && p.is_dir()).cloned()) {
        Some(p) => vec![Hit { path: p, score: 100 }],
        None => {
            let v = h.place(said);
            if v.is_empty() { h.place(&bare(said)) } else { v }
        }
    };

    // where they are now (the model sometimes writes where they go here too)
    let mut from = None;
    if !ask.from.is_empty() && plain(&ask.from) != plain(&ask.to) {
        let mut v = place(&ask.from);
        match v.len() {
            0 => return missing(&ask.from),
            1 => from = v.pop().map(|h| h.path),
            _ => return which(h, ask.clone(), &ask.from, v),
        }
    }

    // the things themselves
    let (mut what, mut guessed, mut many) = (Vec::<PathBuf>::new(), false, false);
    for said in ask.items.iter().filter(|_| ask.act != Act::NewFolder) {
        if let Some(p) = picked(said) {
            what.push(p);
            continue;
        }
        if said == "@last" {
            what.extend(lock(&LAST).iter().filter(|p| p.exists()).cloned());
            continue;
        }
        if said.starts_with('*') {
            let Some(dir) = &from else {
                return Heard::Say(t(fr, "From which folder? Tell me again with the folder, like \"all the PDFs in Downloads\".", "De quel dossier ? Redis-le-moi avec le dossier, par exemple « tous les PDF de Téléchargements »."));
            };
            what.extend(h.all(dir, said));
            many = true;
            continue;
        }
        let direct = Path::new(said);
        if direct.is_absolute() && direct.exists() {
            what.push(direct.into());
            continue;
        }
        if from.is_none() && ask.folders != Some(false) {
            if let Some(p) = h.known(said).or_else(|| h.known(&bare(said))) {
                what.push(p);
                continue;
            }
        }
        if ask.act == Act::Open && from.is_none() && ask.folders.is_none() {
            if let Some(name) = open_app(said, 95) {
                return Heard::Say(t(fr, &format!("Opening {name}! \u{1F43E}"), &format!("J'ouvre {name} ! \u{1F43E}")));
            }
        }
        // ("documents/School/notes": the last part, in the folder before it)
        let (dir, name) = match said.rsplit_once(['/', '\\']) {
            Some((d, n)) if from.is_none() => (place(d).into_iter().next().map(|h| h.path), n.to_string()),
            _ => (from.clone(), said.clone()),
        };
        let look = |folders| {
            let v = best(h.find(&name, dir.as_deref(), folders));
            if v.is_empty() { best(h.find(&bare(&name), dir.as_deref(), folders)) } else { v }
        };
        let mut hits = look(ask.folders);
        if hits.is_empty() && ask.folders.is_some() {
            hits = look(None); // (you called it a file and it is a folder, or so)
        }
        // not in there: maybe it is somewhere else, then he asks if that's the one
        if hits.is_empty() && dir.is_some() {
            hits = best(h.find(&bare(&name), None, ask.folders));
            guessed |= !hits.is_empty();
        }
        if ask.act == Act::Unzip {
            let arch = |p: &Path| p.extension().is_some_and(|e| ["zip", "7z", "rar", "tar", "gz", "tgz"].contains(&e.to_string_lossy().to_lowercase().as_str()));
            hits = best(h.find(&name, dir.as_deref(), Some(false)).into_iter().filter(|h| arch(&h.path)).collect());
        }
        match hits.len() {
            0 if ask.act == Act::Open => match open_app(said, 60) {
                Some(name) => return Heard::Say(t(fr, &format!("Opening {name}! \u{1F43E}"), &format!("J'ouvre {name} ! \u{1F43E}"))),
                None => return missing(said),
            },
            0 => return missing(said),
            1 => {
                guessed |= hits[0].score < 70;
                what.push(hits.remove(0).path);
            }
            _ => return which(h, ask.clone(), said, hits),
        }
    }
    let mut seen = std::collections::HashSet::new();
    what.retain(|p| seen.insert(p.clone()));
    if what.is_empty() && ask.act != Act::NewFolder {
        return Heard::Say(t(fr, "I looked, but there's nothing like that in there.", "J'ai regardé, mais il n'y a rien de tel là-dedans."));
    }
    for p in &what {
        let ok = match ask.act {
            Act::Move | Act::Rename | Act::Delete => h.may_take(p),
            Act::Copy | Act::Zip => h.may_copy(p),
            _ => h.may(p),
        };
        if let Err(e) = ok {
            return no(e);
        }
    }

    if ask.act == Act::Open {
        return open(h, &what[0], fr);
    }
    if matches!(ask.act, Act::Rename) && (ask.name.is_empty() || what.len() != 1) {
        if what.len() == 1 {
            let s = t(fr, &format!("What should the new name of {} be?", names(&what, false)), &format!("Quel nouveau nom pour {} ?", names(&what, true)));
            // (that one, not whatever is called so later)
            ask.items = vec![what[0].to_string_lossy().into_owned()];
            ask.from.clear();
            wait_for(Pending::Name(ask));
            return Heard::Say(s);
        }
        return Heard::Say(t(fr, "I can only rename one thing at a time.", "Je ne peux renommer qu'une chose à la fois."));
    }

    // where to
    let beside = what.first().and_then(|p| p.parent()).map(Path::to_path_buf);
    let (mut to, mut make) = (None, None);
    if matches!(ask.act, Act::Move | Act::Copy | Act::Zip | Act::Unzip | Act::NewFolder) {
        if ask.to.is_empty() {
            to = match ask.act {
                Act::Move | Act::Copy => {
                    let s = t(fr, &format!("Where should I put {}?", names(&what, false)), &format!("Où est-ce que je mets {} ?", names(&what, true)));
                    wait_for(Pending::Where(ask));
                    return Heard::Say(s);
                }
                Act::NewFolder => h.known("desktop"),
                _ => beside.clone(),
            };
        } else {
            // (never the thing itself, when it is called the same)
            let mut v: Vec<Hit> = place(&ask.to).into_iter().filter(|p| !what.contains(&p.path)).collect();
            match v.len() {
                0 => {
                    let (up, name) = match ask.to.rsplit_once(['/', '\\']) {
                        Some((d, n)) => (place(d).into_iter().next().map(|h| h.path), n.to_string()),
                        None => (beside.clone().or(h.known("documents")), bare(&ask.to)),
                    };
                    let Some(up) = up else { return missing(&ask.to) };
                    (to, make) = (Some(up), Some(name));
                }
                1 => to = v.pop().map(|h| h.path),
                _ => return which(h, ask.clone(), &ask.to, v),
            }
        }
        if let Some(Err(e)) = to.as_deref().map(|p| h.may(p)) {
            return no(e);
        }
    }
    let name = Some(ask.name.clone()).filter(|n| !n.is_empty()).or_else(|| (ask.act == Act::NewFolder).then(|| ask.items.first().cloned()).flatten());
    if let Some(n) = name.as_deref().or(make.as_deref()) {
        if crate::hands::clean(n).is_none() {
            return no("bad name");
        }
    } else if ask.act == Act::NewFolder {
        wait_for(Pending::Name(ask));
        return Heard::Say(t(fr, "What should the folder be called?", "Comment s'appelle le dossier ?"));
    }
    let job = Job { act: ask.act, what, to, name, make, fr, undo: vec![] };

    // sure?
    let n = names(&job.what, fr);
    let at = job.to.as_deref().map(|p| h.say(p)).unwrap_or_default();
    let ask = if let Some(m) = &job.make {
        t(fr, &format!("There's no folder \"{m}\" yet. Shall I make it in {at} and put {n} in it?"), &format!("Il n'y a pas encore de dossier « {m} ». Je le crée dans {at} et j'y mets {n} ?"))
    } else if job.act == Act::Delete {
        let place = beside.map(|p| h.say(&p)).unwrap_or_default();
        t(fr, &format!("Put {n} (in {place}) in the Recycle Bin?"), &format!("Je mets {n} (dans {place}) à la corbeille ?"))
    } else if (guessed || many) && job.act != Act::Find {
        let place = beside.map(|p| h.say(&p)).unwrap_or_default();
        t(fr, &format!("You mean {n}, in {place}?"), &format!("Tu veux dire {n}, dans {place} ?"))
    } else {
        return go(job);
    };
    wait_for(Pending::Sure(job));
    Heard::Say(ask + &t(fr, " (yes / no)", " (oui / non)"))
}

/// Off he goes.
fn go(mut job: Job) -> Heard {
    if BUSY.swap(true, Ordering::SeqCst) {
        return Heard::Say(t(job.fr, "One thing at a time! I'm still busy with the last one.", "Une chose à la fois ! Je m'occupe encore de la précédente."));
    }
    STOP.store(false, Ordering::SeqCst);
    let h = Hands::new();
    if let (Some(name), Some(up)) = (job.make.take(), job.to.clone()) {
        match h.new_folder(&up, &name) {
            Ok((p, u)) => {
                job.to = Some(p);
                job.undo.push(u);
            }
            Err(e) => {
                BUSY.store(false, Ordering::SeqCst);
                return Heard::Say(t(job.fr, &format!("I couldn't make that folder: {}.", why(&e, false)), &format!("Je n'ai pas pu créer ce dossier : {}.", why(&e, true))));
            }
        }
    }
    let (en, f) = (names(&job.what, false), names(&job.what, true));
    let at = job.to.as_deref().map(|p| h.say(p)).unwrap_or_default();
    let new = job.name.clone().unwrap_or_default();
    let (e, f) = match job.act {
        Act::Move => (format!("On it! Taking {en} to {at}."), format!("C'est parti ! J'emporte {f} dans {at}.")),
        Act::Copy => (format!("On it! Bringing a copy of {en} to {at}."), format!("C'est parti ! J'apporte une copie de {f} dans {at}.")),
        Act::Zip => (format!("On it! Squeezing {en} into a zip."), format!("C'est parti ! Je compresse {f}.")),
        Act::Unzip => (format!("On it! Unpacking {en}."), format!("C'est parti ! Je décompresse {f}.")),
        Act::Rename => (format!("On it! {en} becomes {new}."), format!("C'est parti ! {f} devient {new}.")),
        Act::NewFolder => (format!("On it! A new folder {new} in {at}."), format!("C'est parti ! Un nouveau dossier {new} dans {at}.")),
        Act::Delete => (format!("On it! {en} goes in the bin."), format!("C'est parti ! {f} va à la corbeille.")),
        Act::Tidy => (format!("On it! Time to sweep {at}."), format!("C'est parti ! Un coup de balai dans {at}.")),
        Act::Find | Act::Open => {
            let place = job.what[0].parent().map(|p| h.say(p)).unwrap_or_default();
            (format!("Found it: {en}, in {place}. I'll show you!"), format!("Trouvé : {f}, dans {place}. Je te montre !"))
        }
    };
    let s = t(job.fr, &e, &f) + " \u{1F43E}";
    Heard::Go(job, s)
}

// ------------------------------------------------------------------ doing it

pub struct Outcome {
    /// what he says about it
    pub text: String,
    pub ok: bool,
    /// what came out of it, where it is now
    pub made: Vec<PathBuf>,
}

/// The real work (on a worker thread). `progress`: 0..1.
pub fn perform(job: &Job, progress: &mut dyn FnMut(f32)) -> Outcome {
    let o = perform_it(job, progress);
    WELL.store(o.ok, Ordering::SeqCst);
    o
}

fn perform_it(job: &Job, progress: &mut dyn FnMut(f32)) -> Outcome {
    let h = Hands::new();
    let fr = job.fr;
    let (mut made, mut undo, mut failed): (Vec<PathBuf>, Vec<Undo>, Option<String>) = (vec![], job.undo.clone(), None);
    let none = PathBuf::new();
    let to = job.to.as_ref().unwrap_or(&none);
    let mut keep = |r: Result<(PathBuf, Undo), String>| match r {
        Ok((p, u)) => {
            made.push(p);
            undo.push(u);
            true
        }
        Err(e) => {
            failed = Some(e);
            false
        }
    };
    let mut done = 0;
    let mut binned = Vec::new();
    let mut stayed = 0;
    crate::hands::LINKS.store(0, Ordering::SeqCst);
    match job.act {
        _ if STOP.load(Ordering::SeqCst) => {
            keep(Err("stopped".into()));
        }
        Act::Zip => done = if keep(h.zip(&job.what, to, job.name.as_deref(), progress)) { job.what.len() } else { 0 },
        Act::NewFolder => done = keep(h.new_folder(to, job.name.as_deref().unwrap_or(""))) as usize,
        Act::Find | Act::Open => made = job.what.clone(),
        Act::Tidy => {
            for (i, p) in job.what.iter().enumerate() {
                progress(i as f32 / job.what.len() as f32);
                if STOP.load(Ordering::SeqCst) {
                    keep(Err("stopped".into()));
                    break;
                }
                let Some(k) = kind(p, fr) else { continue };
                let dir = to.join(k);
                if !dir.is_dir() && !keep(h.new_folder(to, k)) {
                    break;
                }
                // (one that is open somewhere just stays where it is)
                match h.move_to(p, &dir) {
                    Ok(r) => {
                        keep(Ok(r));
                        done += 1;
                    }
                    Err(_) => stayed += 1,
                }
            }
        }
        _ => {
            for (i, p) in job.what.iter().enumerate() {
                progress(i as f32 / job.what.len() as f32);
                let ok = if STOP.load(Ordering::SeqCst) {
                    keep(Err("stopped".into()))
                } else {
                    match job.act {
                        Act::Move => keep(h.move_to(p, to)),
                        Act::Copy => keep(h.copy_to(p, to)),
                        Act::Unzip => keep(h.unzip(p, to)),
                        Act::Rename => keep(h.rename_to(p, job.name.as_deref().unwrap_or(""))),
                        _ => match h.bin(p) {
                            Ok(()) => {
                                binned.push(Undo::Binned(p.clone()));
                                true
                            }
                            Err(e) => keep(Err(e)),
                        },
                    }
                };
                if !ok {
                    break;
                }
                done += 1;
            }
        }
    }
    progress(1.0);
    undo.extend(binned);
    let can_undo = !undo.is_empty();
    if can_undo {
        let mut d = lock(&DONE);
        d.push(undo);
        if d.len() > 20 {
            d.remove(0);
        }
    }
    if job.act == Act::Tidy {
        made.clear();
    }
    if !made.is_empty() {
        *lock(&LAST) = made.clone();
    }
    let back = if can_undo && job.act != Act::Delete { t(fr, " Say \"undo\" to take it back.", " Dis « annule » pour revenir en arrière.") } else { String::new() };
    if let Some(e) = failed {
        let part = if done > 0 { t(fr, &format!(" ({done} of {} done.)", job.what.len()), &format!(" ({done} sur {} faits.)", job.what.len())) } else { String::new() };
        let text = t(fr, &format!("It didn't work: {}.", why(&e, false)), &format!("Ça n'a pas marché : {}.", why(&e, true))) + &part;
        return Outcome { text: if done > 0 { text + &back } else { text }, ok: false, made };
    }
    let at = |p: &Path| p.parent().map(|d| h.say(d)).unwrap_or_default();
    let n = names(&job.what, fr);
    let one = made.first().cloned().unwrap_or_default();
    let new = names(&made[..made.len().min(1)], fr);
    // (a name that was taken: say what it is called now)
    let named = if job.what.len() == 1 && made.len() == 1 && one.file_name() != job.what[0].file_name() { t(fr, &format!(" as {new}"), &format!(" sous le nom {new}")) } else { String::new() };
    let (is, est) = if job.what.len() > 1 { ("are", "sont") } else { ("is", "est") };
    let text = match job.act {
        Act::Move => t(fr, &format!("\u{2713} {n} {is} now in {}{named}.", at(&one)), &format!("\u{2713} {n} {est} maintenant dans {}{named}.", at(&one))),
        Act::Copy => t(fr, &format!("\u{2713} A copy of {n} is in {}{named}.", at(&one)), &format!("\u{2713} Une copie de {n} est dans {}{named}.", at(&one))),
        Act::Zip => t(fr, &format!("\u{2713} Squeezed! {new} is in {}.", at(&one)), &format!("\u{2713} Compressé ! {new} est dans {}.", at(&one))),
        Act::Unzip => t(fr, &format!("\u{2713} Unpacked into {}.", h.say(&one)), &format!("\u{2713} Décompressé dans {}.", h.say(&one))),
        Act::Rename => t(fr, &format!("\u{2713} It's called {new} now."), &format!("\u{2713} Ça s'appelle maintenant {new}.")),
        Act::NewFolder => t(fr, &format!("\u{2713} The folder {new} is in {}.", at(&one)), &format!("\u{2713} Le dossier {new} est dans {}.", at(&one))),
        Act::Delete => t(fr, &format!("\u{2713} {n} {is} in the Recycle Bin. You can get that back from there."), &format!("\u{2713} {n} {est} à la corbeille. Tu peux tout y reprendre.")),
        Act::Tidy => {
            let left = match stayed {
                0 => String::new(),
                n => t(fr, &format!(" {n} stayed (in use)."), &format!(" {n} sont restés (en cours d'utilisation).")),
            };
            t(fr, &format!("\u{2713} All tidy! {done} files in {} are in their folders.{left}", h.say(to)), &format!("\u{2713} Tout est rangé ! {done} fichiers de {} sont dans leurs dossiers.{left}", h.say(to)))
        }
        Act::Find | Act::Open => t(fr, &format!("Here it is: {n}!"), &format!("Le voilà : {n} !")),
    };
    let links = match crate::hands::LINKS.swap(0, Ordering::SeqCst) {
        0 => String::new(),
        n => t(fr, &format!(" (I left out {n} links to other places.)"), &format!(" (J'ai laissé de côté {n} liens vers d'autres endroits.)")),
    };
    Outcome { text: text + &links + &back, ok: true, made }
}

fn undo_last(fr: bool) -> String {
    if BUSY.swap(true, Ordering::SeqCst) {
        return t(fr, "I'm still at it! Say \"stop\" first.", "Je n'ai pas fini ! Dis d'abord « stop ».");
    }
    STOP.store(false, Ordering::SeqCst);
    let s = match lock(&DONE).pop() {
        Some(steps) => take_back(&Hands::new(), steps, fr),
        None => t(fr, "There's nothing to undo.", "Il n'y a rien à annuler."),
    };
    BUSY.store(false, Ordering::SeqCst);
    s
}

/// The newest step first. It ends at the first one that can't be taken back: what is left
/// waits for another "undo" (unless what it is about isn't there any more).
fn take_back(h: &Hands, mut steps: Vec<Undo>, fr: bool) -> String {
    if steps.iter().any(|u| matches!(u, Undo::Binned(_))) {
        return t(fr, "That went to the Recycle Bin: open it, right-click the file, and choose Restore.", "C'est à la corbeille : ouvre-la, clic droit sur le fichier, puis Restaurer.");
    }
    let (mut back, mut binned, mut gone, mut err) = (Vec::new(), Vec::new(), false, None);
    while let Some(u) = steps.last() {
        match h.undo(u) {
            Ok(()) => match u {
                Undo::Moved { from, .. } => back.push(from.clone()),
                Undo::Made(p) => binned.push(p.clone()),
                _ => {}
            },
            Err(e) if e == "gone" => gone = true,
            Err(e) => {
                err = Some(e);
                break;
            }
        }
        steps.pop();
    }
    // (which one it was: it may not be the one you had in mind)
    let mut s = String::new();
    if let Some(p) = back.first() {
        let n = names(&back, fr);
        let d = p.parent().map(|d| h.say(d)).unwrap_or_default();
        s += &t(fr, &format!("\u{2713} Undone: {n} back in {d}."), &format!("\u{2713} Annulé : {n} de retour dans {d}."));
    } else if !binned.is_empty() {
        let n = names(&binned, fr);
        s += &t(fr, &format!("\u{2713} Undone: {n} went to the Recycle Bin."), &format!("\u{2713} Annulé : {n} est parti à la corbeille."));
    } else if err.is_none() && !gone {
        s += &t(fr, "\u{2713} Undone.", "\u{2713} Annulé.");
    }
    *lock(&LAST) = back;
    if gone {
        s += &t(fr, " Something I had moved isn't where I put it any more, so I left that.", " Quelque chose n'est plus là où je l'avais mis, je n'y ai pas touché.");
    }
    if let Some(e) = err {
        lock(&DONE).push(steps);
        s += &t(fr, &format!(" I couldn't undo the rest: {}.", why(&e, false)), &format!(" Je n'ai pas pu annuler le reste : {}.", why(&e, true)));
    }
    s.trim().to_string()
}

// ------------------------------------------------------------------ opening

/// Opens a file or a folder as a double click would. Programs and scripts he only shows you.
fn open(h: &Hands, p: &Path, fr: bool) -> Heard {
    const RUNS: [&str; 24] = [
        "exe", "com", "bat", "cmd", "ps1", "psm1", "msi", "msix", "appx", "vbs", "vbe", "js", "jse", "wsf", "wsh", "hta", "scr", "pif", "cpl", "reg", "lnk", "url", "jar", "appref-ms",
    ];
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if p.is_file() && (RUNS.contains(&ext.as_str()) || ext.is_empty()) {
        return go(Job { act: Act::Find, what: vec![p.into()], to: None, name: None, make: None, fr, undo: vec![] });
    }
    *lock(&LAST) = vec![p.into()];
    let ok = std::process::Command::new("explorer.exe").arg(p).spawn().is_ok();
    Heard::Say(if ok { t(fr, &format!("Opening {}! \u{1F43E}", h.say(p)), &format!("J'ouvre {} ! \u{1F43E}", h.say(p))) } else { t(fr, "It didn't open.", "Ça ne s'est pas ouvert.") })
}

/// Starts an installed app by its name in the Start menu, when it fits at least that well.
fn open_app(said: &str, least: u32) -> Option<String> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::*;
    let mut found: Vec<(u32, String, String)> = Vec::new();
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        let all: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None).ok()?;
        let list: IEnumShellItems = all.BindToHandler(None, &BHID_EnumItems).ok()?;
        loop {
            let mut one = [None];
            if list.Next(&mut one, None).is_err() {
                break;
            }
            let [Some(i)] = one else { break };
            let text = |k| {
                let p = i.GetDisplayName(k).ok()?;
                let s = p.to_string().ok();
                CoTaskMemFree(Some(p.0 as _));
                s
            };
            let (Some(name), Some(id)) = (text(SIGDN_NORMALDISPLAY), text(SIGDN_PARENTRELATIVEPARSING)) else { continue };
            if let Some(score) = crate::hands::fits(said, &name).or_else(|| crate::hands::fits(&bare(said), &name)) {
                found.push((score, name, id));
            }
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.len().cmp(&b.1.len())));
    let (score, name, id) = found.into_iter().next()?;
    if score < least {
        return None;
    }
    crate::pc::opened(&name);
    // (testing: nothing really starts)
    if std::env::var_os("MOMO_HOME").is_some() {
        return Some(name);
    }
    std::process::Command::new("explorer.exe").arg(format!("shell:AppsFolder\\{id}")).spawn().ok()?;
    Some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home(name: &str) -> (PathBuf, Hands) {
        let dir = std::env::temp_dir().join(format!("momo-tasks-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for d in ["Desktop", "Downloads", "Documents\\School", "Pictures", "Videos", "Music"] {
            std::fs::create_dir_all(dir.join(d)).unwrap();
        }
        (dir.clone(), Hands::at(dir))
    }

    fn ask(act: Act, items: &[&str], from: &str, to: &str) -> Ask {
        Ask { act, items: items.iter().map(|s| s.to_string()).collect(), from: from.into(), to: to.into(), name: String::new(), folders: None, fr: false, chosen: vec![] }
    }

    fn say(h: Heard) -> String {
        match h {
            Heard::Say(s) => s,
            Heard::Go(j, _) => format!("GO {j:?}"),
            Heard::NotMine => "not mine".into(),
            Heard::Order(o) => o,
            Heard::Paws(p, c, _) => format!("PAWS {p:?} {c:?}"),
        }
    }

    #[test]
    fn he_answers_in_your_language() {
        assert!(!speaks_french("unzip pack2 zip", true) && speaks_french("supprime notes txt", true) && speaks_french("ouvre le dossier", false));
    }

    #[test]
    fn a_form_only_keeps_what_was_said() {
        let v = json!({"action":"move","items":["report","passwords"],"kind":"any","from":"desktop","to":"documents/Secret","new_name":"","language":"en"});
        let a = form(&v, "move my report from the bureau to documents", false).unwrap();
        assert_eq!((a.items, a.from.as_str(), a.to.as_str()), (vec!["report".to_string()], "desktop", ""));
        let v = json!({"action":"delete","items":["@last"],"kind":"any","from":"","to":"","new_name":"","language":"en"});
        assert!(form(&v, "delete it", false).is_none()); // nothing was handled before
        assert!(form(&v, "delete it", true).is_some());
        assert!(form(&json!({"action":"none","items":[]}), "hello", false).is_none());
        assert!(gate("deplace mes photos") && gate("zip school") && !gate("how are you today"));
        assert_eq!(bare("in my School folder"), "School");
        assert_eq!(bare("the"), "the");
        assert!(!speaks_french("displace the folder school to my desktop please", true));
        assert!(speaks_french("mets le rapport sur le bureau", false));
    }

    /// (one test: the question he waits on is shared)
    #[test]
    fn he_asks_when_it_is_not_clear() {
        let (dir, h) = home("ask");
        std::fs::write(dir.join("Desktop\\notes.txt"), "a").unwrap();
        std::fs::write(dir.join("Downloads\\notes.txt"), "b").unwrap();
        std::fs::write(dir.join("Downloads\\one.pdf"), "c").unwrap();
        std::fs::write(dir.join("Downloads\\two.pdf"), "d").unwrap();
        // two alike
        let s = say(resolve(&h, ask(Act::Move, &["notes"], "", "documents")));
        assert!(s.contains("Which one") && s.contains("1. Desktop\\notes.txt") && s.contains("2. Downloads\\notes.txt"), "{s}");
        let opts = vec![dir.join("Desktop\\notes.txt"), dir.join("Downloads\\notes.txt")];
        assert_eq!(chosen("the second one", &opts), Some(opts[1].clone()));
        assert_eq!(chosen("2", &opts), Some(opts[1].clone()));
        assert_eq!(chosen("what", &opts), None);
        // binning, many at once, a name he guessed, a folder that isn't there: only after a yes
        for (a, has) in [
            (ask(Act::Delete, &["one.pdf"], "", ""), "Recycle Bin?"),
            (ask(Act::Move, &["*.pdf"], "downloads", "documents"), "2 things (one.pdf, two.pdf)"),
            (ask(Act::Move, &["three.pdf"], "downloads", "documents"), "couldn't find"),
            (ask(Act::Move, &["one"], "pictures", "documents"), "You mean one.pdf, in Downloads?"),
            (ask(Act::Move, &["one"], "", "Invoices"), "no folder \"Invoices\""),
            (ask(Act::Move, &["one"], "", ""), "Where should I put"),
            (ask(Act::Move, &["Documents"], "", "desktop"), "main folders"),
        ] {
            let s = say(resolve(&h, a));
            assert!(s.contains(has), "{s}");
        }
        assert!(matches!(quick("no"), None | Some(Heard::Say(_))));
        assert!(!dir.join("Documents\\one.pdf").exists() && dir.join("Downloads\\one.pdf").exists());
        // the destination put in the wrong box
        let Heard::Go(job, _) = resolve(&h, ask(Act::Copy, &["one"], "pictures", "")) else { panic!() };
        assert_eq!(job.to, Some(dir.join("Pictures")));
        BUSY.store(false, Ordering::SeqCst);
        // undo, when something else took the old place: nothing is lost, nothing binned
        let new = h.new_folder(&dir.join("Documents"), "Invoices").unwrap();
        let moved = h.move_to(&dir.join("Downloads\\two.pdf"), &new.0).unwrap();
        std::fs::write(dir.join("Downloads\\two.pdf"), "another").unwrap();
        let s = take_back(&h, vec![new.1, moved.1], false);
        assert!(s.contains("something else is in its place") && moved.0.exists(), "{s}");
        std::fs::remove_file(dir.join("Downloads\\two.pdf")).unwrap();
        let left = lock(&DONE).pop().unwrap();
        let s = take_back(&h, left, false);
        assert!(s.contains("two.pdf back in Downloads") && !new.0.exists() && dir.join("Downloads\\two.pdf").exists(), "{s}");
        // tidying: each to its kind, folders and shortcuts stay, and all of it comes back
        std::fs::write(dir.join("Downloads\\pic.PNG"), "p").unwrap();
        std::fs::write(dir.join("Downloads\\app.lnk"), "l").unwrap();
        assert!(matches!(tidy(&h, "downloads".into(), false), Heard::Say(s) if s.contains("Pictures (1)")));
        let Some((Pending::Sure(job), _)) = lock(&PENDING).take() else { panic!() };
        let n = job.what.len();
        let mut undo = Vec::new();
        for p in &job.what {
            let to = dir.join("Downloads").join(kind(p, false).unwrap());
            if !to.is_dir() {
                undo.push(h.new_folder(&dir.join("Downloads"), kind(p, false).unwrap()).unwrap().1);
            }
            undo.push(h.move_to(p, &to).unwrap().1);
        }
        assert!(n >= 2 && dir.join("Downloads\\Pictures\\pic.PNG").exists() && dir.join("Downloads\\app.lnk").exists());
        take_back(&h, undo, false);
        assert!(dir.join("Downloads\\pic.PNG").exists() && !dir.join("Downloads\\Pictures").exists());
        assert_eq!(to_tidy("tidy up my downloads").as_deref(), Some("downloads"));
        assert!(to_tidy("range mon rapport dans documents").is_none() && to_tidy("clean the kitchen").is_none());
        // clear: off he goes, and it can be taken back
        let Heard::Go(job, _) = resolve(&h, ask(Act::Move, &["one"], "downloads", "documents/school")) else { panic!() };
        assert_eq!(job.to, Some(dir.join("Documents\\School")));
        BUSY.store(false, Ordering::SeqCst);
        let _ = std::fs::remove_dir_all(dir);
    }
}
