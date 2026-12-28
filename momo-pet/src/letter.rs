//! He helps with what you write and what you read: better words for your letter (they swirl off
//! the page into him and come back right), or the few lines of a long page that matter to you.
//! He reads a text only once you asked for it or said yes, and always shows his version first.

use crate::flight::{Flight, Ring};
use crate::glass::{Glass, Part, Tone};
use crate::hands::plain;
use crate::page::{Do, Got, Page, Told};
use crate::paws::Here;
use crate::writer::{self, Fact, Way};
use std::sync::atomic::Ordering;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

#[derive(Clone, Debug, PartialEq)]
pub enum Want {
    Better(Way),
    /// what the page says about this ("": what he knows you care about)
    Facts(String),
    Sum,
    /// "read it": what he sees there, then shall he fix it?
    See,
    /// "learn to talk": only the download
    Talk,
}

/// "fix my writing", "make it more formal", "what matters here", "what does this page say
/// about Lux", "résume cette page".
pub fn asked(text: &str) -> Option<Want> {
    let low = plain(text);
    let w: Vec<&str> = low.split(' ').filter(|w| !matches!(*w, "please" | "momo" | "hey" | "can" | "could" | "you" | "stp" | "peux" | "tu" | "pls")).collect();
    if w.is_empty() || w.len() > 16 {
        return None;
    }
    let s = format!(" {} ", w.join(" "));
    if matches!(s.trim(), "learn to talk" | "learn to chat" | "learn how to talk" | "apprends a parler" | "apprends a discuter") {
        return Some(Want::Talk);
    }
    let has = |v: &[&str]| v.iter().any(|x| w.contains(x));
    let says = |v: &[&str]| v.iter().any(|x| s.contains(&format!(" {x} ")));
    if has(&["remind", "rappelle", "note", "file", "folder", "dossier", "fichier"]) {
        return None;
    }
    let typed = says(&["i wrote", "i typed", "i write", "i am writing", "i m writing", "i ve written", "i have written", "i just wrote", "i just typed", "j ecris", "j ai ecrit", "j ai tape", "je viens d ecrire"]);
    let mine = typed || has(&["paragraphs", "paragraphes", "sentences", "phrases", "writing", "text", "letter", "mail", "email", "message", "draft", "paragraph", "sentence", "grammar", "spelling", "mistakes", "typos", "essay", "texte", "lettre", "brouillon", "paragraphe", "phrase", "orthographe", "fautes", "grammaire", "redaction"]);
    let it = has(&["it", "this", "that", "ca", "cela", "ce", "cette", "what"]);
    let near = |x: &str, n: usize| w.iter().any(|a| writer::apart(a, x) <= n);
    // ("are there mistakes in what I wrote")
    if mine && w.len() <= 14 && has(&["mistakes", "mistake", "typos", "errors", "wrong", "fautes", "faute", "erreurs"]) || typed && says(&["sound better", "look better", "plus joli", "mieux"]) {
        return Some(Want::Better(Way::Fix));
    }
    if has(&["paragraphs", "paragraphes", "text", "texte", "sentences", "phrases"]) && has(&["mess", "messy", "desordre", "order", "ordre"]) && w.len() <= 14 {
        return Some(Want::Better(Way::Structure));
    }
    let verb = has(&["fix", "correct", "check", "improve", "better", "enhance", "redo", "repair", "review", "arrange", "ameliore", "verifie", "corrige", "refais", "change", "work"]);
    // (typed in a hurry: "strucutre")
    if w.len() <= 12 && (has(&["restructure", "reorganize", "reorganise", "reorganiser", "restructurer"]) && (mine || it || w.len() == 1) || (near("structure", 2) || near("layout", 1)) && (verb || mine && has(&["make", "rends"]))) {
        return Some(Want::Better(Way::Structure));
    }
    // what he should make of what you wrote
    if w.len() <= 10 && (mine || it) {
        let make = has(&["make", "rewrite", "write", "rends", "rendre", "reecris", "mets", "sound", "turn"]);
        if (make || mine) && (has(&["formal", "polite", "politer", "professional", "formel", "poli", "polie", "professionnel", "serious"])) {
            return Some(Want::Better(Way::Formal));
        }
        if make && has(&["friendly", "friendlier", "warmer", "nicer", "casual", "amical", "gentil", "chaleureux", "sympa"]) {
            return Some(Want::Better(Way::Friendly));
        }
        if (make || has(&["shorten", "raccourcis"])) && has(&["shorter", "short", "shorten", "court", "courte", "raccourcis", "concise"]) && !has(&["video", "clip"]) {
            return Some(Want::Better(Way::Shorter));
        }
        if has(&["translate", "traduis", "traduire"]) {
            if has(&["english", "anglais"]) {
                return Some(Want::Better(Way::English));
            }
            if has(&["french", "francais"]) {
                return Some(Want::Better(Way::French));
            }
        }
    }
    if has(&["polish", "proofread", "corrige", "corriger", "relis"]) && w.len() <= 8 || mine && verb && !has(&["change", "work"]) && (w.len() <= 9 || !has(&["send", "tomorrow", "demain", "envoie", "call"])) {
        return Some(Want::Better(Way::Fix));
    }
    // "read it", "can you see my text in Word"
    let low_name = text.to_lowercase();
    let picture = has(&["picture", "photo", "image", "pic", "scan", "pdf", "screenshot", "capture"]) || [".png", ".jp", ".pdf", ".webp", ".heic"].iter().any(|e| low_name.contains(e));
    if !picture && w.len() <= 9 {
        let word = has(&["word", "words", "wrds", "notepad", "document", "doc"]);
        let look = has(&["see", "read", "look", "view", "lis", "lire", "vois", "voir", "regarde"]);
        if matches!(s.trim(), "read it" | "read this" | "read that" | "lis le" | "lis ca" | "lis" | "read it to me" | "what did i write" | "qu est ce que j ai ecrit") || look && (mine && !has(&["message", "mail", "email", "messages"]) || word && has(&["my", "the", "in", "on", "mon", "le", "dans", "sur"])) {
            return Some(Want::See);
        }
    }
    // what you are reading
    let page = has(&["page", "article", "patch", "site", "website", "document", "screen", "ecran"]);
    if (has(&["summarize", "summarise", "summary", "resume", "resumer"]) || says(&["sum up", "sum it up"])) && (page || it) && w.len() <= 9 {
        return Some(Want::Sum);
    }
    if w.len() <= 9 && has(&["page", "article", "website", "site"]) && (says(&["what is on", "what s on", "what is this", "tell me what is on", "read this", "read the", "read my", "qu est ce qu il y a sur", "lis la", "lis cette", "lis l"]) || s.trim_start().starts_with("read ")) {
        return Some(Want::Sum);
    }
    let topic = |v: &[&str]| -> Option<String> {
        v.iter().find_map(|k| s.split_once(&format!(" {k} "))).map(|x| {
            let t: Vec<&str> = x.1.split_whitespace().filter(|w| !matches!(*w, "me" | "my" | "mes" | "mon" | "ma" | "the" | "le" | "la" | "les" | "this" | "page" | "here" | "in" | "on" | "moi" | "ici" | "cette" | "sur" | "dans" | "patch" | "article")).collect();
            t.join(" ")
        })
    };
    if says(&["what matters", "what s important", "what is important", "ce qui compte", "ce qui est important", "ce qui m interesse", "what is in it for me", "anything for me", "important for me", "find what matters"]) && w.len() <= 14 {
        return Some(Want::Facts(topic(&["about", "for", "pour", "sur", "to"]).unwrap_or_default()));
    }
    if (page || has(&["here", "ici"])) && says(&["say about", "says about", "changed for", "changes for", "dit sur", "dit de", "change pour", "written about"]) || says(&["what changed for", "what changes for", "qu est ce qui change pour", "find on this page", "cherche sur cette page"]) {
        return topic(&["about", "for", "sur", "pour", "de", "page"]).filter(|t| !t.is_empty()).map(Want::Facts);
    }
    None
}

/// The window you named ("in Word"), if you did. Err: that app isn't open.
pub fn named(text: &str) -> Result<Option<isize>, &'static str> {
    let low = format!(" {} ", plain(text));
    let has = |v: &[&str]| v.iter().any(|x| low.contains(&format!(" {x} ")));
    let sure = |a: &str| ["on", "in", "from", "with", "sur", "dans", "de", "my", "mon"].iter().any(|p| low.contains(&format!(" {p} {a} ")));
    let (class, name) = if has(&["word", "words", "wrds"]) {
        ("OpusApp", "Word")
    } else if has(&["notepad", "bloc notes"]) {
        ("Notepad", "Notepad")
    } else {
        return Ok(None);
    };
    match window(class) {
        Some(h) => Ok(Some(h)),
        // ("check every word of my text" is about no app)
        None if sure("word") || sure("notepad") || sure("bloc notes") => Err(name),
        None => Ok(None),
    }
}

/// The one of these nearest to the front.
fn window(class: &str) -> Option<isize> {
    use windows::Win32::UI::WindowsAndMessaging::*;
    unsafe {
        let mut h = GetTopWindow(None).ok();
        while let Some(w) = h {
            let mut b = [0u16; 32];
            let n = GetClassNameW(w, &mut b).max(0) as usize;
            if IsWindowVisible(w).as_bool() && String::from_utf16_lossy(&b[..n]) == class {
                return Some(w.0 as isize);
            }
            h = GetWindow(w, GW_HWNDNEXT).ok();
        }
    }
    None
}

/// The window he should look into instead of the one in front (0: that one).
pub static ELSEWHERE: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

/// What he knows you care about, from what you told him to remember.
fn interests() -> String {
    const LIKE: [&str; 16] = ["i like", "i love", "i play", "my main", "my mains", "i follow", "i care about", "my favorite", "my favourite", "i m interested in", "j aime", "je joue", "j adore", "je suis fan", "mes mains", "ce qui m interesse"];
    const OUT: [&str; 36] = [
        "i", "like", "love", "play", "my", "main", "mains", "is", "are", "and", "the", "a", "in", "of", "on", "to", "with", "follow", "care", "about", "favorite", "favourite", "m", "interested", "j", "aime", "je", "joue", "adore", "suis", "fan", "de", "et", "les", "remember", "that",
    ];
    let mut v: Vec<String> = vec![];
    for n in brain_notes() {
        let low = plain(&n);
        if LIKE.iter().any(|l| low.contains(l)) {
            v.extend(low.split(' ').filter(|w| w.len() > 2 && !OUT.contains(w)).map(String::from));
        }
    }
    v.truncate(14);
    v.join(" ")
}

fn brain_notes() -> Vec<String> {
    crate::brain::store().notes.iter().filter(|n| !n.done).map(|n| n.text.clone()).collect()
}

enum Step {
    /// "Shall I?"
    Offer,
    /// he needs his writing brain first
    Need,
    Fetch,
    Read,
    Think,
    /// his version, or what he found
    Show,
    Away,
    Put,
    Home,
    /// a last word
    Bye(Instant),
    Over,
}

enum Came {
    Far(f32),
    Fetched(Result<(), String>),
    Better(Result<String, String>),
    Facts(Result<Vec<Fact>, String>),
    Sum(Result<String, String>),
}

pub struct Letter {
    want: Want,
    step: Step,
    since: Instant,
    page: Page,
    target: isize,
    card: Option<Glass>,
    old: Vec<Glass>,
    work: Option<Receiver<Came>>,
    got: Got,
    new: String,
    facts: Vec<Fact>,
    next: usize,
    flight: Option<Flight>,
    ring: Option<Ring>,
    fr: bool,
    /// he brought it up himself
    offered: bool,
    pub refused: bool,
    put: bool,
    /// the words have left
    up: bool,
}

impl Letter {
    pub fn new(want: Want, target: isize, offer: bool, here: &mut Here) -> Letter {
        let mut l = Letter {
            want,
            step: Step::Read,
            since: Instant::now(),
            page: Page::new(HWND(target as *mut _)),
            target,
            card: None,
            old: vec![],
            work: None,
            got: Got::default(),
            new: String::new(),
            facts: vec![],
            next: 0,
            flight: None,
            ring: None,
            fr: here.fr,
            offered: offer,
            refused: false,
            put: false,
            up: false,
        };
        if offer {
            l.step = Step::Offer;
            let parts = vec![
                Part::Title(l.t("Shall I polish the whole thing?", "Je relis tout ça ?")),
                Part::Note(l.t("I'd read it here on this PC, and show you my version first.", "Je le lirais ici, sur ce PC, et je te montrerais d'abord ma version.")),
                Part::Buttons(vec![("no", l.t("No", "Non"), false), ("yes", l.t("Yes", "Oui"), true)]),
            ];
            l.show(parts, here);
        } else {
            l.begin(here);
        }
        l
    }

    fn t(&self, en: &str, fr: &str) -> String {
        if self.fr { fr } else { en }.to_string()
    }

    fn show(&mut self, parts: Vec<Part>, here: &Here) {
        // (the same glass, saying something else)
        match &mut self.card {
            Some(g) => g.set(parts),
            None => self.card = Glass::card(parts, (here.spot.feet.0, here.spot.feet.1 - here.height * 1.32)),
        }
    }

    fn hide(&mut self) {
        if let Some(mut g) = self.card.take() {
            g.leave();
            self.old.push(g);
        }
    }

    fn go(&mut self, s: Step) {
        self.step = s;
        self.since = Instant::now();
    }

    fn begin(&mut self, here: &mut Here) {
        // (patch notes and the like need no model: he may find it without one)
        if !writer::ready() && !matches!(self.want, Want::Facts(_)) {
            self.need(here);
            return;
        }
        if self.want == Want::Talk {
            let (a, b) = (self.t("Now we can really talk!", "Maintenant on peut vraiment discuter !"), self.t("Click me and tell me anything.", "Clique sur moi et raconte-moi."));
            self.say(a, &b, here, true);
            return;
        }
        self.hide();
        here.fx.stop();
        here.momo.errand_start();
        self.go(Step::Read);
        self.page.ask(if matches!(self.want, Want::Better(_)) { Do::Draft } else { Do::Page });
    }

    fn need(&mut self, here: &mut Here) {
        self.go(Step::Need);
        let parts = vec![
            Part::Title(self.t("I need my writing brain first", "Il me faut d'abord mon cerveau d'écrivain")),
            Part::Note(self.t(
                "A one-time download of 1.2 GB from huggingface.co and github.com. It stays on this PC, works without internet, and only runs while I write or chat.",
                "Un seul téléchargement de 1,2 Go depuis huggingface.co et github.com. Il reste sur ce PC, marche sans internet et ne tourne que pendant que j'écris ou que je discute.",
            )),
            Part::Buttons(vec![("no", self.t("Not now", "Pas maintenant"), false), ("get", self.t("Get it", "Télécharger"), true)]),
        ];
        self.show(parts, here);
    }

    fn say(&mut self, title: String, note: &str, here: &mut Here, ok: bool) {
        let mut v = vec![Part::Title(title)];
        if !note.is_empty() {
            v.push(Part::Note(note.into()));
        }
        self.show(v, here);
        here.momo.errand_end(ok);
        here.fx.hold = None;
        self.go(Step::Bye(Instant::now()));
    }

    fn sorry(&mut self, e: &str, here: &mut Here) {
        let edit = matches!(self.want, Want::Better(_));
        let (en, fr, note_en, note_fr) = match e {
            "password" => ("I never look at passwords.", "Je ne regarde jamais les mots de passe.", "", ""),
            "empty" if edit => ("I can't see any text there.", "Je ne vois pas de texte ici.", "Click in what you're writing (or mark it), then ask me again. Some apps, like Google Docs, don't let me read them.", "Clique dans ton texte (ou sélectionne-le), puis redemande-moi. Certaines applis, comme Google Docs, ne me laissent pas lire."),
            "empty" => ("I can't read this one.", "Je n'arrive pas à lire ça.", "Mark the text and ask me again, that sometimes helps.", "Sélectionne le texte et redemande-moi, parfois ça aide."),
            "long" => ("That's a lot at once!", "C'est beaucoup d'un coup !", "Mark the part you want me to look at, up to two pages.", "Sélectionne la partie à relire, deux pages au plus."),
            "fixed" => ("I can only read this, not change it.", "Je peux lire ça, mais pas le changer.", "Click in the text you're writing first.", "Clique d'abord dans le texte que tu écris."),
            "changed" => ("The text changed meanwhile, so I left it alone.", "Le texte a changé entre-temps, je n'y ai pas touché.", "Ask me again and I'll look at the new one.", "Redemande-moi et je regarderai le nouveau."),
            "back" => ("It didn't go in, so I put your text back.", "Ça n'a pas marché, j'ai remis ton texte.", "Ask me again, or use Copy.", "Redemande-moi, ou utilise Copier."),
            "lost" => ("I'm not sure it arrived.", "Je ne suis pas sûr que ce soit arrivé.", "Press Ctrl+Z if something looks wrong.", "Fais Ctrl+Z si quelque chose cloche."),
            "busy" => ("The keyboard was busy, nothing changed.", "Le clavier était occupé, rien n'a changé.", "Let go of the keys and ask me again.", "Relâche les touches et redemande-moi."),
            "unsure" => ("I'm not sure enough about this one.", "Je ne suis pas assez sûr de moi.", "I'd rather leave it than spoil it.", "Je préfère ne pas y toucher que l'abîmer."),
            "memory" => ("Your PC is short of memory right now.", "Ton PC manque de mémoire là.", "Close something big and ask me again.", "Ferme quelque chose de lourd et redemande-moi."),
            "offline" => ("The download didn't work.", "Le téléchargement n'a pas marché.", "Is the internet on? I'll go on where I stopped.", "Internet est bien là ? Je reprendrai où j'en étais."),
            "disk" => ("There isn't enough room on your disk.", "Il n'y a pas assez de place sur ton disque.", "I need 4 GB free to be safe.", "Il me faut 4 Go libres pour être tranquille."),
            "stopped" => ("Okay, I stopped.", "D'accord, j'arrête.", "", ""),
            "broken" => ("The download came out broken.", "Le téléchargement est abîmé.", "I threw it away. Ask me again and I'll get a new one.", "Je l'ai jeté. Redemande-moi et j'en prends un nouveau."),
            "gone" => ("That window is gone.", "Cette fenêtre n'est plus là.", "", ""),
            _ => ("That didn't work, sorry.", "Ça n'a pas marché, désolé.", "Nothing was changed.", "Rien n'a changé."),
        };
        let (a, b) = (self.t(en, fr), self.t(note_en, note_fr));
        self.say(a, &b, here, false);
    }

    fn think(&mut self, here: &mut Here) {
        self.go(Step::Think);
        let (tx, rx) = channel();
        self.work = Some(rx);
        let (text, want) = (self.got.text.clone(), self.want.clone());
        let fr = self.fr;
        let topic = match &want {
            Want::Facts(t) if t.is_empty() => interests(),
            Want::Facts(t) => t.clone(),
            _ => String::new(),
        };
        std::thread::spawn(move || {
            let _ = tx.send(match want {
                Want::Better(w) => Came::Better(writer::better(&text, w)),
                Want::Facts(_) => Came::Facts(writer::facts(&text, &topic)),
                // (a few lines are shown as they are)
                Want::See if text.split_whitespace().count() < 45 => Came::Sum(Ok(text.trim().to_string())),
                Want::Sum | Want::See | Want::Talk => Came::Sum(writer::sum_up(&text, fr)),
            });
        });
        let what = match self.want {
            Want::Better(_) | Want::See => self.t("Reading what you wrote", "Je lis ce que tu as écrit"),
            _ => self.t("Looking for what matters", "Je cherche ce qui compte"),
        };
        let parts = vec![Part::Busy(what, self.t("only on this PC", "seulement sur ce PC"), -1.0), Part::Buttons(vec![("stop", self.t("Stop", "Arrêter"), false)])];
        self.show(parts, here);
    }

    pub fn over(&self) -> bool {
        matches!(self.step, Step::Over) && self.old.is_empty() && self.ring.is_none()
    }

    /// A question of his is on the screen that nobody answered yet.
    pub fn offering(&self) -> bool {
        matches!(self.step, Step::Offer)
    }

    /// Something else comes first.
    pub fn close(&mut self, here: &mut Here) {
        writer::STOP.store(true, Ordering::SeqCst);
        writer::STOP_FETCH.store(true, Ordering::SeqCst);
        if !matches!(self.step, Step::Over | Step::Bye(_) | Step::Offer | Step::Need | Step::Fetch) {
            here.momo.errand_end(false);
        }
        here.fx.hold = None;
        self.flight = None;
        self.ring = None;
        self.card = None;
        self.old.clear();
        self.step = Step::Over;
    }

    pub fn tick(&mut self, here: &mut Here) {
        self.old.retain_mut(|g| {
            g.tick();
            !g.gone()
        });
        if let Some(r) = &mut self.ring {
            r.draw();
            if r.over() || unsafe { GetForegroundWindow() }.0 as isize != self.target {
                self.ring = None;
            }
        }
        let clicked = self.card.as_mut().and_then(|g| g.tick());
        let click = clicked.as_deref();
        if here.momo.is_held() && matches!(self.step, Step::Read | Step::Think | Step::Show) {
            self.close(here);
            return;
        }
        // busy with it: he reads along, with his glass or his pencil
        if matches!(self.step, Step::Read | Step::Think) {
            here.fx.hold = Some(if matches!(self.want, Want::Better(_)) { ("pencil", crate::fx::Move::Bob) } else { ("glass", crate::fx::Move::Sweep) });
            if here.momo.errand_did() {
                here.momo.errand_do(&["read"]);
            }
        }
        let mut came = None;
        while let Some(r) = &self.work {
            let c = match r.try_recv() {
                Ok(c) => c,
                Err(TryRecvError::Empty) => break,
                Err(_) => {
                    // (it ended without an answer)
                    self.work = None;
                    if came.is_none() && matches!(self.step, Step::Think | Step::Fetch) {
                        self.sorry("", here);
                        return;
                    }
                    break;
                }
            };
            match c {
                Came::Far(p) => {
                    if let Some(g) = &mut self.card {
                        g.progress(p);
                    }
                }
                c => came = Some(c),
            }
        }
        let told = self.page.told.try_recv().ok();
        match self.step {
            Step::Offer => match click {
                Some("yes") => self.begin(here),
                Some(_) => {
                    self.refused = true;
                    self.hide();
                    self.go(Step::Over);
                }
                None if self.since.elapsed() > Duration::from_secs(14) => {
                    self.hide();
                    self.go(Step::Over);
                }
                None => {}
            },
            Step::Need => match click {
                Some("get") => {
                    let (tx, rx) = channel();
                    self.work = Some(rx);
                    std::thread::spawn(move || {
                        let t = tx.clone();
                        let r = writer::fetch(&mut |p| {
                            let _ = t.send(Came::Far(p));
                        });
                        let _ = tx.send(Came::Fetched(r));
                    });
                    self.go(Step::Fetch);
                    let parts = vec![Part::Busy(self.t("Getting my writing brain", "Je télécharge mon cerveau"), self.t("1.2 GB, only this once", "1,2 Go, une seule fois"), 0.0), Part::Buttons(vec![("stop", self.t("Stop", "Arrêter"), false)])];
                    self.show(parts, here);
                }
                Some(_) => {
                    self.hide();
                    self.go(Step::Over);
                }
                None if self.since.elapsed() > Duration::from_secs(90) => {
                    self.hide();
                    self.go(Step::Over);
                }
                None => {}
            },
            Step::Fetch => {
                if click.is_some() {
                    writer::STOP_FETCH.store(true, Ordering::SeqCst);
                }
                match came {
                    // (it took a while: you may be somewhere else, so he waits to be asked)
                    Some(Came::Fetched(Ok(()))) => {
                        let (a, b) = (self.t("I can write now!", "Je sais écrire maintenant !"), self.t("Click in your text and say \"fix my writing\".", "Clique dans ton texte et dis « corrige mon texte »."));
                        self.say(a, &b, here, true);
                    }
                    Some(Came::Fetched(Err(e))) => self.sorry(&e, here),
                    _ => {}
                }
            }
            Step::Read => match told {
                Some(Told::Got(g)) => {
                    self.got = g;
                    self.think(here);
                }
                Some(Told::No(e)) => self.sorry(e, here),
                _ if self.since.elapsed() > Duration::from_secs(12) => self.sorry("empty", here),
                _ => {}
            },
            Step::Think => {
                if click == Some("stop") {
                    writer::STOP.store(true, Ordering::SeqCst);
                    self.work = None;
                    self.sorry("stopped", here);
                    return;
                }
                match came {
                    Some(Came::Better(Ok(new))) => {
                        if new.split_whitespace().eq(self.got.text.split_whitespace()) {
                            let (a, b) = (self.t("I wouldn't change a thing!", "Je n'y changerais rien !"), self.t("No mistakes that I can see.", "Aucune faute à mes yeux."));
                            self.say(a, &b, here, true);
                            return;
                        }
                        self.new = new;
                        here.fx.hold = None;
                        self.go(Step::Show);
                        let mut parts = vec![Part::Title(self.t("Here's my version", "Voilà ma version")), Part::Text(self.new.clone())];
                        parts.push(Part::Buttons(vec![("no", self.t("No", "Non"), false), ("copy", self.t("Copy", "Copier"), false), ("use", self.t("Use it", "Utiliser"), true)]));
                        self.show(parts, here);
                    }
                    Some(Came::Facts(Ok(f))) => {
                        here.fx.hold = None;
                        if f.is_empty() {
                            let topic = matches!(&self.want, Want::Facts(t) if t.is_empty()) && interests().is_empty();
                            let (a, b) = if topic {
                                (self.t("I don't know yet what matters to you.", "Je ne sais pas encore ce qui compte pour toi."), self.t("Tell me: \"remember that I play Lux\", or ask \"what does this page say about...\"", "Dis-moi : « retiens que je joue Lux », ou demande « que dit cette page sur... »"))
                            } else {
                                (self.t("Nothing for you on this page.", "Rien pour toi sur cette page."), String::new())
                            };
                            self.say(a, &b, here, true);
                            return;
                        }
                        self.facts = f;
                        self.go(Step::Show);
                        let mut parts = vec![Part::Title(self.t("What matters to you", "Ce qui compte pour toi"))];
                        for (i, f) in self.facts.iter().enumerate() {
                            parts.push(match f.good {
                                Some(g) => Part::Row(f.name.clone(), f.about.clone(), f.value.clone(), if g { Tone::Good } else { Tone::Bad }),
                                None => Part::Fact(format!("f{i}"), if f.about.is_empty() { f.name.clone() } else { format!("{} \u{b7} {}", f.name, f.about) }, f.value.clone()),
                            });
                        }
                        let mut b = vec![("ok", self.t("Close", "Fermer"), false)];
                        if !self.got.part {
                            b.push(("where", self.t("Show me where", "Montre-moi où"), true));
                        }
                        parts.push(Part::Buttons(b));
                        self.show(parts, here);
                    }
                    Some(Came::Sum(Ok(s))) => {
                        here.fx.hold = None;
                        self.new = s.clone();
                        self.go(Step::Show);
                        let parts = if self.want == Want::See {
                            let n = self.got.text.split_whitespace().count();
                            let title = self.t(&format!("I can read it: {n} words"), &format!("Je le vois bien : {n} mots"));
                            vec![Part::Title(title), Part::Text(s), Part::Buttons(vec![("no", self.t("Close", "Fermer"), false), ("order", self.t("Structure", "Structure"), false), ("fix", self.t("Fix it", "Corriger"), true)])]
                        } else {
                            vec![Part::Title(self.t("In short", "En bref")), Part::Text(s), Part::Buttons(vec![("no", self.t("Close", "Fermer"), false), ("copy", self.t("Copy it", "Copier"), true)])]
                        };
                        self.show(parts, here);
                    }
                    Some(Came::Better(Err(e)) | Came::Facts(Err(e)) | Came::Sum(Err(e))) => {
                        if e == "not here" {
                            here.fx.hold = None;
                            here.momo.errand_end(false);
                            self.need(here);
                        } else {
                            self.sorry(&e, here);
                        }
                    }
                    _ => {}
                }
            }
            Step::Show => {
                if here.momo.errand_did() {
                    here.momo.errand_do(&["look_around"]);
                }
                if let Some(Told::Done(l)) = &told {
                    self.ring = Ring::new(l, 4.0);
                }
                if let Some(c @ ("fix" | "order")) = click {
                    self.want = Want::Better(if c == "fix" { Way::Fix } else { Way::Structure });
                    self.begin(here);
                    return;
                }
                let at = match click {
                    Some("where") => {
                        self.next += 1;
                        Some((self.next - 1) % self.facts.len().max(1))
                    }
                    Some(c) if c.starts_with('f') => c[1..].parse().ok(),
                    Some("use") => {
                        self.hide();
                        self.go(Step::Away);
                        None
                    }
                    Some(c) => {
                        if c == "copy" {
                            crate::paste::put_text(&self.new);
                        }
                        self.hide();
                        here.momo.errand_end(true);
                        self.go(Step::Over);
                        None
                    }
                    None if self.since.elapsed() > Duration::from_secs(300) => {
                        self.hide();
                        here.momo.errand_end(true);
                        self.go(Step::Over);
                        None
                    }
                    None => None,
                };
                if let Some(f) = at.and_then(|i: usize| self.facts.get(i)) {
                    self.page.ask(Do::Find(f.from.clone()));
                }
            }
            Step::Away | Step::Put | Step::Home => {
                let to = (here.spot.feet.0, here.spot.feet.1 - here.height * 0.45);
                // (first his card goes: it may cover some of the words)
                if matches!(self.step, Step::Away) && !self.up {
                    if !self.old.is_empty() {
                        return;
                    }
                    self.up = true;
                    self.flight = Flight::away(&self.got.lines, to);
                }
                // (you went somewhere else: no words over that)
                if self.flight.is_some() && unsafe { GetForegroundWindow() }.0 as isize != self.target {
                    self.flight = None;
                }
                if let Some(f) = &mut self.flight {
                    f.draw(to);
                }
                if here.momo.errand_did() {
                    here.momo.errand_do(&["happy"]);
                }
                match self.step {
                    // (the text changes while its words are in the air)
                    Step::Away if self.flight.as_ref().is_none_or(|f| f.there()) => {
                        if !self.put {
                            self.put = true;
                            self.page.ask(Do::Put(self.new.clone()));
                        }
                        self.go(Step::Put);
                    }
                    Step::Put => match told {
                        Some(Told::Done(l)) => {
                            let l = if l.is_empty() { self.got.lines.clone() } else { l };
                            if self.flight.as_mut().is_some_and(|f| f.home(&l)) {
                                self.go(Step::Home);
                            } else {
                                self.done(here);
                            }
                        }
                        Some(Told::No(e)) => {
                            self.flight = None;
                            self.sorry(e, here);
                        }
                        _ if self.since.elapsed() > Duration::from_secs(8) => {
                            self.flight = None;
                            self.sorry("lost", here);
                        }
                        _ => {}
                    },
                    Step::Home if self.flight.as_ref().is_none_or(|f| f.there()) => self.done(here),
                    _ => {}
                }
            }
            Step::Bye(t) => {
                if click.is_some() || t.elapsed() > Duration::from_secs(if self.offered { 5 } else { 7 }) {
                    self.hide();
                    self.go(Step::Over);
                }
            }
            Step::Over => {}
        }
    }

    fn done(&mut self, here: &mut Here) {
        self.flight = None;
        here.fx.burst(&["star", "spark"], here.spot.head, 10);
        let (a, b) = (self.t("Done!", "C'est fait !"), self.t("Ctrl+Z to undo.", "Ctrl+Z pour annuler."));
        self.say(a, &b, here, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_what_you_ask() {
        for (t, w) in [
            ("fix my writing", Want::Better(Way::Fix)),
            ("can you proofread this", Want::Better(Way::Fix)),
            ("corrige mon texte", Want::Better(Way::Fix)),
            ("make it more formal", Want::Better(Way::Formal)),
            ("make this shorter", Want::Better(Way::Shorter)),
            ("translate this to french", Want::Better(Way::French)),
            ("what matters here", Want::Facts(String::new())),
            ("what does this page say about Lux", Want::Facts("lux".into())),
            ("what changed for jinx and lux", Want::Facts("jinx and lux".into())),
            ("summarize this page", Want::Sum),
            ("résume cette page", Want::Sum),
            ("check my text on word and fix it if needde", Want::Better(Way::Fix)),
            ("can you fix the strucutre", Want::Better(Way::Structure)),
            ("améliore la structure de mon texte", Want::Better(Way::Structure)),
            ("can you see the wrds text?", Want::See),
            ("read it", Want::See),
            ("can you make what i typed sound better", Want::Better(Way::Fix)),
            ("tu peux regarder si y'a des fautes dans ce que j'écris", Want::Better(Way::Fix)),
            ("peux tu m'aider, mes paragraphes sont en désordre", Want::Better(Way::Structure)),
            ("can you tell me what is on my page", Want::Sum),
            ("lis mon texte", Want::See),
        ] {
            assert_eq!(asked(t), Some(w), "{t}");
        }
        for t in ["send a message to Sam", "fix the lamp tomorrow", "make photo.png smaller", "check my pc", "open the page", "make it louder", "what is this", "resume the music", "check my email folder", "how are you", "read the text in scan.png", "can you see me", "look at that", "read my messages", "make the music sound better", "put my files in order", "order a pizza"] {
            assert_eq!(asked(t), None, "{t}");
        }
    }
}
