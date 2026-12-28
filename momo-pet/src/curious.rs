//! He is curious about you: now and then, when it's calm, one short question about what you
//! are doing, and later how it went.
//!
//! He knows the app in front and the title of its window, never what is in it or what you
//! type. A page in a browser counts only on a few sites (YouTube, Google Docs...); chats, mail,
//! private windows, and titles about money, health, love or the law are not looked at at all.
//! What he saw stays in memory: titles are written down only where he says them in the chat.
//! "Stop asking" (or the right-click menu) ends it.

use crate::banter;
use crate::brain::store;
use crate::hands::plain;
use crate::notes;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Code,
    Write,
    Sheet,
    Slides,
    /// pictures, films, music, 3D
    Make,
    Read,
    Watch,
    Game,
}

impl Kind {
    pub fn key(self) -> &'static str {
        match self {
            Kind::Code => "code",
            Kind::Write => "write",
            Kind::Sheet => "sheet",
            Kind::Slides => "slides",
            Kind::Make => "make",
            Kind::Read => "read",
            Kind::Watch => "watch",
            Kind::Game => "game",
        }
    }

    fn says(self, fr: bool) -> &'static str {
        match (self, fr) {
            (Kind::Code, false) => "coding",
            (Kind::Code, true) => "en train de coder",
            (Kind::Write, false) => "writing",
            (Kind::Write, true) => "en train d'écrire",
            (Kind::Sheet, false) => "working on a spreadsheet",
            (Kind::Sheet, true) => "sur un tableur",
            (Kind::Slides, false) => "making slides",
            (Kind::Slides, true) => "sur une présentation",
            (Kind::Make, false) => "making something",
            (Kind::Make, true) => "en pleine création",
            (Kind::Read, false) => "reading",
            (Kind::Read, true) => "en train de lire",
            (Kind::Watch, false) => "watching something",
            (Kind::Watch, true) => "en train de regarder quelque chose",
            (Kind::Game, false) => "playing",
            (Kind::Game, true) => "en train de jouer",
        }
    }
}

// ------------------------------------------------------------------ what he may know

/// Beginnings of words that make a window none of his business.
const PRIVATE: &[&str] = &[
    "privat", "prive", "inprivate", "incognito", "confiden", "secret", "password", "passcode", "credential", "login", "signin", "connexion", "bitwarden", "1password", "keepass", "lastpass", "dashlane", "2fa", "otp",
    "bank", "banque", "paypal", "tax", "impot", "salar", "salaire", "payslip", "payroll", "paie", "invoice", "factur", "loan", "mortgage", "debt", "dette", "insurance", "assurance", "iban", "crypto", "wallet",
    "medic", "doctor", "docteur", "health", "sante", "hiv", "vih", "cancer", "pregnan", "grossesse", "enceinte", "abort", "avort", "therap", "psych", "depress", "anxi", "suicid", "diagnos", "symptom", "ordonnance", "prescription", "hospital", "hopital", "disease", "maladie",
    "divorce", "lawyer", "avocat", "lawsuit", "tribunal", "police", "passport", "passeport", "visa", "resign", "demission", "cv", "resume", "curriculum", "diary", "intime", "testament",
    "sex", "porn", "xxx", "nsfw", "onlyfans", "nude", "erotic", "erotique", "dating", "tinder", "bumble", "grindr", "hinge", "breakup", "rupture",
    "whatsapp", "messenger", "telegram", "discord", "slack", "teams", "signal", "gmail", "outlook", "inbox", "mail", "email", "courriel",
];
const PRIVATE_WORDS: &[&str] = &["mot de passe", "sign in", "log in", "se connecter", "proton pass", "love letter", "lettre d amour", "cover letter", "lettre de motivation", "bank statement", "releve de compte"];

/// Never his business, wherever they stand in a word ("MesSalaires", "bancaire").
const ANYWHERE: &[&str] = &[
    "password", "passwort", "motdepasse", "identifiant", "salair", "salary", "demission", "licenci", "banc", "banque", "bank", "medec", "medic", "docteur", "diabet", "cancer", "chimio", "tumeur", "tumor", "psychi", "psycho", "therap", "porn", "divorc", "impot", "lawyer", "avocat", "heritage",
];
const PRIVATE_TOO: &[&str] = &[
    "mdp", "pwd", "pin", "rib", "paye", "payment", "paiement", "saving", "epargne", "credit", "pension", "retraite", "candidat", "applicat", "terminat", "motivation", "affair", "cheat", "infidel", "tromp", "psy", "rdv", "patient", "clinic", "clinique", "surgery", "chirurg", "autis", "adhd", "tdah", "alcool", "alcohol", "addict", "drug", "drogue", "gay", "lesb", "transgen", "transsex", "std", "ist", "fertil", "miscarr", "funeral", "obseque", "deces", "prison", "asile", "asylum", "caf", "rsa", "kyc", "releve",
];

pub fn private(title: &str) -> bool {
    // ("MyPasswords" is two words)
    let mut apart = String::with_capacity(title.len() + 8);
    let mut small = false;
    for c in title.chars() {
        if small && c.is_uppercase() {
            apart.push(' ');
        }
        small = c.is_lowercase();
        apart.push(c);
    }
    let low = plain(&apart);
    let low = low.split_whitespace().collect::<Vec<_>>().join(" ");
    let glued = low.replace(' ', "");
    // (short ones are whole words: "rib", not "ribbon")
    let is = |w: &str, p: &str| if p.len() <= 3 { w == p || w.strip_suffix('s') == Some(p) } else { w.starts_with(p) };
    low.split(' ').any(|w| PRIVATE.iter().any(|p| w.starts_with(p)) || PRIVATE_TOO.iter().any(|p| is(w, p)) || ANYWHERE.iter().any(|p| w.contains(p)))
        || ["motdepasse", "password"].iter().any(|p| glued.contains(p))
        || PRIVATE_WORDS.iter().any(|p| low.contains(p))
}

const CHATS: &[&str] = &["whatsapp", "telegram", "messenger", "signal", "discord", "slack", "teams", "skype", "zoom", "outlook", "olk", "thunderbird", "mail", "snapchat", "viber", "wechat", "keepass", "1password", "bitwarden", "explorer", "applicationframehost"];
const BROWSERS: &[&str] = &["chrome", "msedge", "firefox", "brave", "opera", "vivaldi", "arc", "librewolf"];

/// What this window is about, or none: not something he asks about, or not his business.
pub fn see(exe: &str, title: &str) -> Option<(Kind, Option<String>)> {
    let exe = exe.to_lowercase();
    let title: String = title.chars().filter(|c| !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{feff}') && !c.is_control()).collect();
    if title.trim().is_empty() || private(&title) {
        return None;
    }
    let parts: Vec<&str> = title.split([" - ", " \u{2013} ", " \u{2014} "].iter().find(|s| title.contains(**s)).copied().unwrap_or(" - ")).map(str::trim).filter(|p| !p.is_empty()).collect();
    let first = parts.first().copied().filter(|_| parts.len() > 1);
    let any = |v: &[&str]| v.iter().any(|x| exe == *x || x.ends_with('*') && exe.starts_with(&x[..x.len() - 1]));
    if any(BROWSERS) {
        // (only sites he knows: everything else on the web is yours alone)
        for (mark, kind, named) in [
            (" - YouTube Music", None, false),
            (" - YouTube", Some(Kind::Watch), true),
            ("Netflix", Some(Kind::Watch), false),
            (" - Twitch", Some(Kind::Watch), false),
            (" - Google Docs", Some(Kind::Write), true),
            (" - Google Sheets", Some(Kind::Sheet), false),
            (" - Google Slides", Some(Kind::Slides), true),
            (" - Wikipedia", Some(Kind::Read), true),
            (" \u{2014} Wikip\u{e9}dia", Some(Kind::Read), true),
            (" \u{2013} Figma", Some(Kind::Make), true),
            (" - Canva", Some(Kind::Make), true),
            ("Stack Overflow", Some(Kind::Code), false),
            ("GitHub", Some(Kind::Code), false),
        ] {
            if let Some(i) = title.find(mark) {
                // (its own pages are no films; "YouTube Studio" is work)
                if mark == " - YouTube" {
                    let page = plain(&title[..i]);
                    let page = page.trim_start_matches(|c: char| c.is_ascii_digit() || c == ' ').trim();
                    let more = title[i + mark.len()..].trim_start();
                    if !(more.is_empty() || more.starts_with(['-', '\u{2013}', '\u{2014}']) || more.starts_with("and ") || more.starts_with("et ")) || matches!(page, "" | "subscriptions" | "history" | "watch later" | "liked videos" | "library" | "shorts" | "playlists" | "abonnements" | "historique" | "a regarder plus tard" | "videos j aime" | "bibliotheque" | "notifications" | "you" | "vous") {
                        return None;
                    }
                }
                return kind.map(|k| (k, named.then(|| name(&title[..i])).flatten()));
            }
        }
        return None;
    }
    let editor = |v: &[&str]| any(v);
    if editor(&["code", "cursor", "windsurf", "zed", "vscodium"]) {
        // "main.rs - my-game - Visual Studio Code": the project says more
        let p = if parts.len() >= 3 { Some(parts[1]) } else { first };
        return Some((Kind::Code, p.and_then(name)));
    }
    if editor(&["devenv", "idea64", "pycharm64", "webstorm64", "rider64", "clion64", "phpstorm64", "studio64", "sublime_text", "notepad++"]) {
        return Some((Kind::Code, first.and_then(name)));
    }
    let kind = if any(&["excel"]) || exe.starts_with("soffice") && title.ends_with("Calc") {
        Kind::Sheet
    } else if any(&["powerpnt"]) || exe.starts_with("soffice") && title.ends_with("Impress") {
        Kind::Slides
    } else if any(&["winword", "soffice*", "scrivener"]) {
        Kind::Write
    } else if any(&["photoshop", "illustrator", "figma", "blender", "gimp*", "krita", "mspaint", "afterfx", "adobe premiere pro", "resolve", "inkscape", "affinity*", "unity", "unrealeditor", "godot*", "audacity", "fl64", "ableton*", "reaper"]) {
        Kind::Make
    } else if any(&["vlc", "mpc-hc64", "mpc-hc", "mpv", "potplayermini64", "microsoft.media.player", "netflix"]) {
        Kind::Watch
    } else {
        return None;
    };
    // (what a drawing program writes in its title is rarely a name; a spreadsheet's is often money)
    Some((kind, first.filter(|_| !matches!(kind, Kind::Make | Kind::Sheet)).and_then(name)))
}

/// A name he can say aloud: "Letter to Dad.docx" is "Letter to Dad", "Document1" is nothing.
fn name(raw: &str) -> Option<String> {
    // ("Letter.doc [Compatibility Mode]")
    let raw = raw.split(" [").next().unwrap_or(raw);
    let s = raw.trim().trim_start_matches(['\u{25cf}', '*', '\u{2022}', ' ']).trim();
    // "(3) A video"
    let s = match s.strip_prefix('(').and_then(|r| r.split_once(')')) {
        Some((n, rest)) if !n.is_empty() && n.chars().all(|c| c.is_ascii_digit() || c == '+') => rest.trim(),
        _ => s,
    };
    let s = match s.rsplit_once('.') {
        Some((a, e)) if (2..=5).contains(&e.len()) && e.chars().all(|c| c.is_ascii_alphanumeric()) && !a.trim().is_empty() => a.trim(),
        _ => s,
    };
    let s: String = s.chars().map(|c| if matches!(c, '_' | '"' | '\u{201c}' | '\u{201d}' | '<' | '>' | '|') { ' ' } else { c }).collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let low = plain(&s);
    let word = low.split_whitespace().next().unwrap_or("").trim_end_matches(|c: char| c.is_ascii_digit()).to_string();
    let blank = low.split_whitespace().count() <= 2 && matches!(&*word, "" | "document" | "book" | "classeur" | "presentation" | "untitled" | "new" | "nouveau" | "sans" | "welcome" | "bienvenue" | "start" | "youtube" | "google" | "settings" | "home" | "accueil");
    // (a path, an address, a long number: nothing to say aloud)
    let odd = s.contains(['@', '\\', '/']) || s.split(|c: char| !c.is_ascii_digit()).any(|d| d.len() >= 6);
    if blank || odd || s.chars().filter(|c| c.is_alphabetic()).count() < 3 {
        return None;
    }
    if s.chars().count() <= 48 {
        return Some(s);
    }
    let mut short: String = s.chars().take(46).collect();
    if let Some(i) = short.rfind(' ').filter(|i| *i > 20) {
        short.truncate(i);
    }
    Some(short.trim_end_matches([',', ':', '-', ' ', '|']).to_string() + "\u{2026}")
}

/// Somebody is talking into the microphone (a call, a recording): not now.
fn on_the_phone() -> bool {
    use windows::core::Interface;
    use windows::Win32::Media::Audio::*;
    use windows::Win32::System::Com::*;
    unsafe {
        let there = || -> windows::core::Result<bool> {
            let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            for role in [eConsole, eCommunications] {
                let Ok(dev) = en.GetDefaultAudioEndpoint(eCapture, role) else { continue };
                let all = dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)?.GetSessionEnumerator()?;
                for i in 0..all.GetCount()? {
                    let s: IAudioSessionControl = all.GetSession(i)?.cast()?;
                    if s.GetState()? == AudioSessionStateActive {
                        return Ok(true);
                    }
                }
            }
            Ok(false)
        };
        there().unwrap_or(false)
    }
}

// ------------------------------------------------------------------ what you do

struct Track {
    kind: Kind,
    name: Option<String>,
    secs: f32,
    last: Instant,
    /// the day he asked about it
    asked: Option<i64>,
}

struct Pending {
    kind: Kind,
    fr: bool,
    /// his own words
    said: String,
    at: Instant,
    /// you said something to it
    heard: u8,
}

struct State {
    tracks: Vec<Track>,
    /// the window in front now is one he looks at
    here: bool,
    looked: Option<Instant>,
    asked: Option<Pending>,
    last: Option<Instant>,
    /// questions in a row that you left alone
    ignored: u32,
    /// not before this minute
    quiet: i64,
    late: i64,
}
static S: Mutex<State> = Mutex::new(State { tracks: vec![], here: false, looked: None, asked: None, last: None, ignored: 0, quiet: 0, late: 0 });

fn state() -> std::sync::MutexGuard<'static, State> {
    S.lock().unwrap_or_else(|e| e.into_inner())
}

/// How long an answer still belongs to his question.
const ANSWER: Duration = Duration::from_secs(10 * 60);
/// How long you have been at it before he wonders.
const LONG: f32 = 12.0 * 60.0;

/// Every few seconds: the window in front (`game`: a game runs, and this one fills the screen).
pub fn look(exe: &str, title: &str, game: bool, idle: f32) {
    let low = exe.to_lowercase();
    let other = BROWSERS.iter().chain(CHATS).any(|x| low.contains(x));
    let seen = see(exe, title).or_else(|| (game && !other && !private(title)).then(|| (Kind::Game, name(title))));
    let mut s = state();
    let now = Instant::now();
    let dt = s.looked.replace(now).map_or(0.0, |t| t.elapsed().as_secs_f32()).min(15.0);
    s.here = seen.is_some();
    let Some((kind, name)) = seen else { return };
    // (you went for a coffee: a film goes on without you, a letter doesn't)
    let dt = if idle > 120.0 && !matches!(kind, Kind::Watch | Kind::Game) { 0.0 } else { dt };
    match s.tracks.iter_mut().find(|t| t.kind == kind && t.name == name) {
        Some(t) => {
            // (this morning's hour is another sitting)
            if t.last.elapsed() > Duration::from_secs(45 * 60) {
                t.secs = 0.0;
            }
            t.secs += dt;
            t.last = now;
        }
        None => {
            if s.tracks.len() >= 24 {
                s.tracks.sort_by_key(|t| std::cmp::Reverse(t.last));
                s.tracks.truncate(16);
            }
            s.tracks.push(Track { kind, name, secs: dt, last: now, asked: None });
        }
    }
}

/// Switched off: what he saw is gone too.
pub fn set(on: bool) {
    {
        let mut st = store();
        st.curious = on;
        st.save();
    }
    let mut s = state();
    s.tracks.clear();
    s.asked = None;
    s.here = false;
    s.quiet = 0;
    s.ignored = 0;
}

/// A question now? (Asked every now and then, only when you are there and it's calm.)
pub fn news(fr: bool) -> Option<String> {
    if !store().curious {
        return None;
    }
    let now = notes::now();
    let (day, minute) = (now.div_euclid(1440), now.rem_euclid(1440));
    let soul = banter::soul();
    let mut s = state();
    if now < s.quiet {
        return None;
    }
    if let Some(p) = &s.asked {
        if p.at.elapsed() < ANSWER {
            return None;
        }
        s.ignored = if p.heard > 0 { 0 } else { (s.ignored + 1).min(4) };
        s.asked = None;
    }
    // (a curious one asks more often; one you don't answer, less and less)
    let rest = 75.0 * (1.3 - 0.6 * soul.curious) * 60.0 * (1 << s.ignored) as f32;
    if s.last.is_some_and(|l| l.elapsed().as_secs_f32() < rest) {
        return None;
    }
    let pick = wonders(&mut s, day);
    let late = (30..270).contains(&minute) && s.late != day && s.here;
    if pick.is_none() && !late || on_the_phone() {
        return None;
    }
    let text = if let Some((kind, name, before)) = pick {
        if let Some(t) = s.tracks.iter_mut().find(|t| t.kind == kind && t.name == name) {
            t.asked = Some(day);
        }
        s.asked = Some(Pending { kind, fr, said: String::new(), at: Instant::now(), heard: 0 });
        let q = match before {
            Some(b) => {
                banter::asked_again(&b);
                if fr { format!("La dernière fois, tu m'as dit : « {b} ». Ça avance ?") } else { format!("Last time you told me: \"{b}\". How's it going?") }
            }
            None => question(kind, name.as_deref(), fr, banter::most(&soul), now as usize),
        };
        if let Some(p) = &mut s.asked {
            p.said = q.clone();
        }
        q
    } else {
        s.late = day;
        let h = &notes::fmt(now)[11..];
        if fr { format!("Il est {h}. Moi je bâille. Tu tiens encore longtemps ?") } else { format!("It's {h}. I'm yawning. How long are you staying up?") }
    };
    s.last = Some(Instant::now());
    drop(s);
    let mut st = store();
    if !st.curious_told {
        st.curious_told = true;
        st.save();
        return Some(text + if fr { "\n(Je ne vois que l'appli et le titre de la fenêtre. Dis « arrête de demander » et j'arrête.)" } else { "\n(I only see the app and its window title. Say \"stop asking\" and I'll stop.)" });
    }
    Some(text)
}

/// What he wonders about: (kind, name, what you told him about that kind another day).
fn wonders(s: &mut State, day: i64) -> Option<(Kind, Option<String>, Option<String>)> {
    let after = |k| matches!(k, Kind::Watch | Kind::Game);
    let here = s.here;
    let now: Vec<&Track> = s.tracks.iter().filter(|t| t.asked != Some(day)).collect();
    // what you are at now
    if let Some(t) = now.iter().find(|t| here && !after(t.kind) && t.last.elapsed() < Duration::from_secs(12)) {
        if t.secs >= 180.0 {
            if let Some(b) = banter::told_about(t.kind.key()) {
                return Some((t.kind, t.name.clone(), Some(b)));
            }
        }
        if t.secs >= LONG {
            return Some((t.kind, t.name.clone(), None));
        }
    }
    // a film or a game: once it is over
    now.iter().find(|t| after(t.kind) && t.secs >= LONG && (15..300).contains(&t.last.elapsed().as_secs())).map(|t| (t.kind, t.name.clone(), None))
}

fn question(kind: Kind, name: Option<&str>, fr: bool, trait_: &str, seed: usize) -> String {
    let v: &[&str] = match (kind, name.is_some(), fr) {
        (Kind::Code, true, false) => &["What is \"{}\" going to do?", "How is \"{}\" behaving? Be honest.", "Is \"{}\" your idea, or somebody else's?"],
        (Kind::Code, true, true) => &["Il va faire quoi, « {} » ?", "Il se tient bien, « {} » ? Sois honnête.", "« {} », c'est ton idée ou celle de quelqu'un ?"],
        (Kind::Code, false, false) => &["What are you building?", "So much code. What does it do?"],
        (Kind::Code, false, true) => &["Tu construis quoi ?", "Que de code ! Ça fait quoi ?"],
        (Kind::Write, true, false) => &["Who gets to read \"{}\"?", "How is \"{}\" coming along?", "Is \"{}\" fun to write, or a have-to?"],
        (Kind::Write, true, true) => &["Qui va lire « {} » ?", "Ça avance, « {} » ?", "« {} », c'est pour le plaisir ou par obligation ?"],
        (Kind::Write, false, false) => &["What are you writing?", "Is it a story? Say it's a story."],
        (Kind::Write, false, true) => &["Tu écris quoi ?", "C'est une histoire ? Dis-moi que c'est une histoire."],
        (Kind::Sheet, true, false) => &["What are you counting in \"{}\"?", "Do the numbers in \"{}\" look good?"],
        (Kind::Sheet, true, true) => &["Tu comptes quoi dans « {} » ?", "Ils sont bons, les chiffres de « {} » ?"],
        (Kind::Sheet, false, false) => &["What are you counting?", "All those little boxes. What goes in them?"],
        (Kind::Sheet, false, true) => &["Tu comptes quoi ?", "Toutes ces petites cases. On y met quoi ?"],
        (Kind::Slides, true, false) => &["Who are you showing \"{}\" to?", "When is the big day for \"{}\"?"],
        (Kind::Slides, true, true) => &["Tu montres « {} » à qui ?", "C'est quand, le grand jour pour « {} » ?"],
        (Kind::Slides, false, false) => &["Who are you showing those slides to?"],
        (Kind::Slides, false, true) => &["Tu la montres à qui, cette présentation ?"],
        (Kind::Make, true, false) => &["What's the idea behind \"{}\"?", "Are you happy with \"{}\" so far?"],
        (Kind::Make, true, true) => &["C'est quoi l'idée derrière « {} » ?", "Tu es content de « {} » pour l'instant ?"],
        (Kind::Make, false, false) => &["What are you making?", "Can I see it when it's done?"],
        (Kind::Make, false, true) => &["Tu fabriques quoi ?", "Je pourrai voir quand c'est fini ?"],
        (Kind::Read, true, false) => &["Why \"{}\"? Now I want to know too.", "Did you learn something good about \"{}\"?"],
        (Kind::Read, true, true) => &["Pourquoi « {} » ? Moi aussi je veux savoir.", "Tu as appris un truc bien sur « {} » ?"],
        (Kind::Read, false, false) => &["What are you reading about?"],
        (Kind::Read, false, true) => &["Tu lis quoi ?"],
        (Kind::Watch, true, false) => &["So, \"{}\": any good?", "Would you watch \"{}\" again?"],
        (Kind::Watch, true, true) => &["Alors, « {} » : c'était bien ?", "Tu regarderais « {} » une deuxième fois ?"],
        (Kind::Watch, false, false) => &["Was it good? I only watched you watching."],
        (Kind::Watch, false, true) => &["C'était bien ? Moi, je te regardais regarder."],
        (Kind::Game, true, false) => &["Did you win at \"{}\"?", "\"{}\" again! What's the best part?"],
        (Kind::Game, true, true) => &["Tu as gagné à « {} » ?", "Encore « {} » ! C'est quoi le meilleur moment ?"],
        (Kind::Game, false, false) => &["Did you win?"],
        (Kind::Game, false, true) => &["Tu as gagné ?"],
    };
    let q = v[seed % v.len()].replace("{}", name.unwrap_or(""));
    // (his nature shows, but not every time)
    let before = if seed / 7 % 2 == 0 {
        ""
    } else {
        match (trait_, fr) {
            ("curious", false) => "I have to know. ",
            ("curious", true) => "Il faut que je sache. ",
            ("playful", false) => "Quick, before I steal your cursor: ",
            ("playful", true) => "Vite, avant que je vole ton curseur : ",
            ("shy", false) => "Um\u{2026} can I ask? ",
            ("shy", true) => "Euh\u{2026} je peux demander ? ",
            ("lazy", false) => "I'm too comfy to get up and look. ",
            ("lazy", true) => "Je suis trop bien installé pour aller voir. ",
            ("cuddly", false) => "I like sitting next to you. ",
            _ if fr => "J'aime bien être à côté de toi. ",
            _ => "",
        }
    };
    format!("{before}{q}")
}

// ------------------------------------------------------------------ what you say to it

/// He asked, and you haven't answered yet.
pub fn waiting() -> bool {
    state().asked.as_ref().is_some_and(|p| p.at.elapsed() < ANSWER && p.heard == 0)
}

/// "None of your business", "yes": he takes it well.
pub fn quick(text: &str) -> Option<String> {
    if !waiting() || crate::tasks::waiting() || crate::care::waiting() {
        return None;
    }
    let low = plain(text);
    let low = low.split_whitespace().collect::<Vec<_>>().join(" ");
    let hush = matches!(&*low, "none of your business" | "mind your own business" | "leave me alone" | "not now" | "go away" | "later" | "busy" | "i m busy" | "im busy" | "shut up" | "be quiet" | "ca ne te regarde pas" | "ca te regarde pas" | "occupe toi de tes affaires" | "laisse moi" | "laisse moi tranquille" | "pas maintenant" | "plus tard" | "je suis occupe" | "je suis occupee" | "tais toi" | "chut");
    let yes = matches!(&*low, "yes" | "yeah" | "yep" | "yes i am" | "yes i did" | "yes it is" | "a bit" | "a little" | "kind of" | "oui" | "ouais" | "un peu" | "bof oui");
    if yes || matches!(&*low, "no" | "nope" | "nah" | "not really" | "no i didn t" | "non" | "pas vraiment" | "pas trop" | "bof") {
        let mut s = state();
        s.ignored = 0;
        let fr = s.asked.as_mut().is_some_and(|p| {
            p.heard = 1;
            p.fr
        });
        return Some(
            match (yes, fr) {
                (true, false) => "I had a feeling! Tell me more, if you like.",
                (true, true) => "Je m'en doutais ! Raconte, si tu veux.",
                (false, false) => "Oh. Well, at least you're honest. I like that.",
                (false, true) => "Oh. Au moins tu es honnête. J'aime bien.",
            }
            .into(),
        );
    }
    let no = matches!(&*low, "nothing" | "rien" | "secret" | "it s a secret" | "c est un secret");
    if !hush && !no {
        return None;
    }
    let mut s = state();
    let fr = s.asked.take().is_some_and(|p| p.fr);
    if hush {
        s.quiet = notes::now() + 12 * 60;
    }
    Some(
        match (hush, fr) {
            (true, false) => "Okay, okay. My lips are sealed for today.",
            (true, true) => "D'accord, d'accord. Je ne demande plus rien aujourd'hui.",
            (false, false) => "Mysterious. I like it.",
            (false, true) => "Mystérieux. J'aime bien.",
        }
        .into(),
    )
}

/// "Stop asking", "ask me things", "what am I doing?".
/// (`aloud`: the answer goes to the island, so without the title.)
pub fn asked(text: &str, fr: bool, aloud: bool) -> Option<String> {
    let low = plain(text);
    let low = low.split_whitespace().filter(|w| !matches!(*w, "please" | "momo" | "stp" | "ok" | "okay")).collect::<Vec<_>>().join(" ");
    let t = |a: &str, b: &str| Some(if fr { b } else { a }.to_string());
    let starts = |v: &[&str]| v.iter().any(|p| low.strip_prefix(p).is_some_and(|r| r.is_empty() || r.starts_with(' ')));
    let off = starts(&[
        "stop asking", "don t ask me about", "don t ask me that", "don t ask me what", "don t ask me any", "don t ask me again", "stop watching me", "stop watching what i", "stop looking at what i", "stop looking at my", "stop spying", "don t watch me", "don t look at what i", "arrete de demander", "arrete de me demander", "arrete de poser", "arrete de me poser", "arrete de me surveiller", "arrete de m espionner", "arrete de me regarder", "arrete de regarder ce que je", "ne me demande plus", "ne regarde plus ce que je",
    ]);
    let low = if off { "stop asking".to_string() } else { low };
    match &*low {
        "stop asking" | "stop asking me" | "stop asking questions" | "stop asking me questions" | "stop asking me things" | "don t ask me questions" | "don t ask me" | "no more questions" | "stop being curious" | "stop being nosy" | "arrete de demander" | "arrete de me demander" | "arrete de poser des questions" | "arrete de me poser des questions" | "arrete avec tes questions" | "ne me pose plus de questions" | "plus de questions" => {
            set(false);
            t("Okay. I won't look at what you're doing any more. Say \"ask me questions\" if you miss me.", "D'accord. Je ne regarde plus ce que tu fais. Dis « pose-moi des questions » si je te manque.")
        }
        "ask me questions" | "ask me things" | "be curious" | "you can ask me questions" | "you can ask questions" | "ask me what i m doing" | "pose moi des questions" | "sois curieux" | "tu peux me poser des questions" | "demande moi ce que je fais" => {
            set(true);
            t("Yes! Now and then I'll ask what you're up to. I only see the app and its window title.", "Oui ! De temps en temps, je te demanderai ce que tu fais. Je ne vois que l'appli et le titre de la fenêtre.")
        }
        "what am i doing" | "what am i doing now" | "what am i doing right now" | "what am i working on" | "do you know what i m doing" | "do you see what i m doing" | "guess what i m doing" | "qu est ce que je fais" | "je fais quoi" | "tu sais ce que je fais" | "tu vois ce que je fais" | "devine ce que je fais" | "sur quoi je travaille" => {
            if !store().curious {
                return t("I don't look. Say \"ask me questions\" and I will, only at the app and its title.", "Je ne regarde pas. Dis « pose-moi des questions » et je le ferai, seulement l'appli et son titre.");
            }
            let s = state();
            // (he himself is in front now: what was there just before)
            let Some(k) = s.tracks.iter().filter(|k| k.last.elapsed() < Duration::from_secs(120)).max_by_key(|k| k.last).filter(|k| s.here || k.last.elapsed() < Duration::from_secs(60)) else {
                return t("I can't tell. Either it's nothing I know, or it's something I don't look at.", "Je ne sais pas. Soit je ne connais pas, soit c'est une chose que je ne regarde pas.");
            };
            let what = k.name.as_ref().filter(|_| !aloud).map(|n| if fr { format!(" : « {n} »") } else { format!(": \"{n}\"") }).unwrap_or_default();
            let min = (k.secs / 60.0) as u32;
            let long = match (min, fr) {
                (0..=1, _) => String::new(),
                (m, false) => format!(", for {m} minutes now"),
                (m, true) => format!(", depuis {m} minutes"),
            };
            Some(if fr { format!("Tu es {}{what}{long}.", k.kind.says(true)) } else { format!("You're {}{what}{long}.", k.kind.says(false)) })
        }
        _ => None,
    }
}

/// An order goes its usual way, also just after a question of his.
pub fn an_order(text: &str) -> bool {
    let low = plain(text);
    let w: Vec<&str> = low.split_whitespace().filter(|w| !matches!(*w, "please" | "momo" | "can" | "could" | "you" | "hey" | "ok" | "then" | "now" | "stp" | "tu" | "peux")).collect();
    let has = |v: &[&str]| w.iter().any(|x| v.contains(x));
    // "make a game" is what you do; "make a folder" and "I need to call Sam" are for him
    let makes = has(&["make", "create", "add", "write", "cree", "ajoute", "fais", "ecris"]) && has(&["folder", "file", "reminder", "note", "alarm", "timer", "pdf", "dossier", "fichier", "rappel", "alarme", "minuteur"]);
    let wants = [" i want you to ", " i need to ", " i have to ", " je veux que tu ", " je dois ", " il faut que je ", " n oublie pas ", " don t forget "].iter().any(|p| format!(" {low} ").contains(p));
    // "dentist tomorrow at 3", "rendez-vous à 15h"
    let digit = |x: &str| x.starts_with(|c: char| c.is_ascii_digit());
    let clock = w.windows(2).any(|p| matches!(p[0], "at" | "a") && digit(p[1])) || w.iter().any(|x| digit(x) && (x.ends_with("am") || x.ends_with("pm") || x.trim_end_matches(|c: char| c.is_ascii_digit()).ends_with('h')));
    makes
        || wants
        || clock
        || text.trim().ends_with('?')
        || w.first().is_none_or(|w| {
            matches!(
                *w,
                "what" | "whats" | "when" | "where" | "who" | "why" | "how" | "which" | "quel" | "quelle" | "quand" | "ou" | "qui" | "pourquoi" | "comment" | "combien" | "open" | "close" | "move" | "copy" | "put" | "zip" | "unzip" | "rename" | "delete" | "remove" | "find" | "search" | "show" | "play" | "pause" | "stop" | "next" | "skip" | "mute" | "unmute" | "turn" | "set" | "remind" | "remember" | "note" | "wake" | "start" | "launch" | "take" | "lock" | "tidy" | "clean" | "empty" | "undo" | "tell" | "call" | "snooze" | "cancel" | "volume" | "check" | "switch" | "connect" | "restart" | "shut" | "quit" | "increase" | "decrease" | "sort" | "send" | "change" | "enable" | "disable" | "translate" | "fix" | "resize" | "convert"
                    | "ouvre" | "ferme" | "deplace" | "copie" | "mets" | "zippe" | "dezippe" | "renomme" | "supprime" | "efface" | "trouve" | "cherche" | "montre" | "joue" | "arrete" | "suivante" | "coupe" | "allume" | "eteins" | "rappelle" | "retiens" | "reveille" | "lance" | "prends" | "verrouille" | "range" | "vide" | "annule" | "dis" | "appelle" | "monte" | "baisse" | "verifie" | "active" | "connecte" | "redemarre" | "quitte" | "trie" | "augmente" | "diminue" | "envoie" | "change" | "desactive" | "traduis" | "corrige" | "convertis"
            )
        })
}

/// You answer his question: he remembers it, and what he says without his writing brain.
pub fn answered(text: &str) -> Option<String> {
    let (question, first, simple) = hears(text)?;
    // (what comes after it is talk like any other)
    if !first {
        return None;
    }
    Some(banter::reacts(&question, text).unwrap_or(simple))
}

/// The next few things you say are still about that ("she gets married in June" is no search).
pub fn talking() -> bool {
    state().asked.as_ref().is_some_and(|p| p.at.elapsed() < ANSWER && (2..=4).contains(&p.heard))
}

fn hears(text: &str) -> Option<(String, bool, String)> {
    let mut s = state();
    let p = s.asked.as_mut().filter(|p| p.at.elapsed() < ANSWER)?;
    let first = p.heard == 0;
    p.heard = p.heard.saturating_add(1);
    let (kind, fr, said) = (p.kind, p.fr, p.said.clone());
    s.ignored = 0;
    drop(s);
    if first {
        banter::keep_about(text, kind.key());
    }
    let v: [&str; 3] = if fr { ["Ooh ! Je veux voir ça quand c'est fini.", "Ça me plaît. Je retiens.", "Hmm, pas mal du tout. Raconte-moi la suite un jour."] } else { ["Ooh! I want to see it when it's done.", "I like that. I'll remember.", "Hmm, not bad at all. Tell me more some day."] };
    Some((said, first, v[text.len() % 3].into()))
}

/// (testing) As if you had been at it for a while; his question.
pub fn pretend(exe: &str, title: &str, fr: bool) -> Option<String> {
    let (kind, name) = see(exe, title)?;
    let q = question(kind, name.as_deref(), fr, banter::most(&banter::soul()), notes::now() as usize);
    state().asked = Some(Pending { kind, fr, said: q.clone(), at: Instant::now(), heard: 0 });
    Some(q)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_what_you_do_by_its_title() {
        let is = |e: &str, t: &str| see(e, t).map(|(k, n)| (k, n.unwrap_or_default()));
        let some = |k, n: &str| Some((k, n.to_string()));
        assert_eq!(is("Code", "\u{25cf} main.rs - my-game - Visual Studio Code"), some(Kind::Code, "my-game"));
        assert_eq!(is("Code", "main.rs - my-game - Python - Visual Studio Code"), some(Kind::Code, "my-game"));
        assert_eq!(is("winword", "Letter.doc [Compatibility Mode] - Word"), some(Kind::Write, "Letter"));
        assert_eq!(is("soffice.bin", "Trip.ods \u{2014} LibreOffice Calc"), some(Kind::Sheet, ""));
        assert_eq!(is("chrome", "Subscriptions - YouTube - Google Chrome"), None);
        assert_eq!(is("chrome", "Channel content - YouTube Studio - Google Chrome"), None);
        assert_eq!(is("WINWORD", "Letter to Dad.docx - Word"), some(Kind::Write, "Letter to Dad"));
        assert_eq!(is("winword", "Document1 - Word"), some(Kind::Write, ""));
        assert_eq!(is("EXCEL", "Classeur1 - Excel"), some(Kind::Sheet, ""));
        assert_eq!(is("chrome", "(3) How to grow bamboo - YouTube - Google Chrome"), some(Kind::Watch, "How to grow bamboo"));
        assert_eq!(is("msedge", "Red panda - Wikipedia and 3 more pages - Personal - Microsoft\u{200b} Edge"), some(Kind::Read, "Red panda"));
        assert_eq!(is("firefox", "Trip plan - Google Docs \u{2014} Mozilla Firefox"), some(Kind::Write, "Trip plan"));
        assert_eq!(is("chrome", "Song - YouTube Music - Google Chrome"), None);
        assert!(name(&"A very long title ".repeat(9)).unwrap().chars().count() <= 48);
    }

    #[test]
    fn some_things_are_not_his_business() {
        for (e, t) in [
            ("chrome", "Some shop, red shoes - Google Chrome"),
            ("chrome", "Red panda - Wikipedia - Google Chrome (Incognito)"),
            ("msedge", "Red panda - Wikipedia - [InPrivate] - Microsoft Edge"),
            ("firefox", "Red panda - Wikipedia \u{2014} Navigation priv\u{e9}e de Mozilla Firefox"),
            ("chrome", "Depression symptoms - YouTube - Google Chrome"),
            ("winword", "Lettre de d\u{e9}mission.docx - Word"),
            ("winword", "Letter to my lawyer.docx - Word"),
            ("excel", "Salaires 2026.xlsx - Excel"),
            ("excel", "Impots.xlsx - Excel"),
            ("whatsapp", "WhatsApp"),
            ("outlook", "Inbox - me@example.com - Outlook"),
            ("chrome", "Inbox (12) - Gmail - Google Chrome"),
            ("keepass", "Database - KeePass"),
            ("notepad", "keys.txt - Notepad"),
        ] {
            assert_eq!(see(e, t), None, "{t}");
        }
        for t in ["Lettre au m\u{e9}decin", "Relev\u{e9} bancaire", "Relev\u{e9}s de compte", "Fiche de paye", "RIB", "mdp", "Identifiants", "Licenciement", "Candidature", "Diab\u{e8}te", "Rendez-vous psy", "Payment plan", "Savings", "Diabetes", "Job application", "Termination letter", "Is my husband cheating", "MyPasswords", "LettreDemission", "MesSalaires", "mot-de-passe"] {
            assert!(private(t), "{t}");
        }
        for t in ["Letter to Dad", "Expos\u{e9} volcans", "Ribbon patterns", "Caf\u{e9} stories", "Bamboo", "my-game", "Translation of a poem"] {
            assert!(!private(t), "{t}");
        }
        assert_eq!(see("winword", "Client 12345678.docx - Word"), Some((Kind::Write, None)));
        assert_eq!(see("code", "me@host.txt - Visual Studio Code"), Some((Kind::Code, None)));
    }

    #[test]
    fn asks_after_a_while_and_once() {
        let mut s = State { tracks: vec![], here: true, looked: None, asked: None, last: None, ignored: 0, quiet: 0, late: 0 };
        let mut add = |kind, secs, ago| s.tracks.push(Track { kind, name: Some("X".into()), secs, last: Instant::now() - Duration::from_secs(ago), asked: None });
        add(Kind::Code, 100.0, 0);
        add(Kind::Watch, 2000.0, 1);
        assert!(wonders(&mut s, 5).is_none(), "too soon, and the film still runs");
        s.tracks[0].secs = 800.0;
        assert_eq!(wonders(&mut s, 5).map(|w| w.0), Some(Kind::Code));
        s.tracks[0].asked = Some(5);
        assert!(wonders(&mut s, 5).is_none());
        s.tracks[1].last = Instant::now() - Duration::from_secs(60);
        assert_eq!(wonders(&mut s, 5).map(|w| w.0), Some(Kind::Watch), "over");
        s.tracks[1].asked = Some(5);
        s.here = false;
        assert!(wonders(&mut s, 6).is_some_and(|w| w.0 == Kind::Watch), "something private is in front: not about now");
    }

    #[test]
    fn an_answer_is_no_order() {
        for t in ["a game for my sister", "my thesis", "un cadeau pour ma mère", "nothing special, just learning", "yes, it's my idea", "make a game", "elle se marie en juin", "he turns 60"] {
            assert!(!an_order(t), "{t}");
        }
        for t in ["open Spotify", "can you close Word", "ouvre mes images", "why do you ask?", "what time is it", "quelle heure est-il", "remind me to eat at 6", "create a folder called Taxes", "dentist appointment tomorrow at 3", "rendez-vous demain \u{e0} 15h", "je dois appeler Sam"] {
            assert!(an_order(t), "{t}");
        }
    }

    #[test]
    fn a_game_in_the_background_is_not_what_is_in_front() {
        look("chrome", "Some shop, red shoes - Google Chrome", true, 0.0);
        look("Telegram", "Somebody", true, 0.0);
        look("mygame", "Zorblax", false, 0.0);
        assert!(!state().tracks.iter().any(|t| t.kind == Kind::Game));
        look("mygame", "Zorblax", true, 0.0);
        assert!(state().tracks.iter().any(|t| t.kind == Kind::Game && t.name.as_deref() == Some("Zorblax")));
    }

    #[test]
    fn every_question_is_whole() {
        for k in [Kind::Code, Kind::Write, Kind::Sheet, Kind::Slides, Kind::Make, Kind::Read, Kind::Watch, Kind::Game] {
            for (n, fr) in [(Some("Bamboo"), false), (Some("Bamboo"), true), (None, false), (None, true)] {
                for tr in ["curious", "playful", "shy", "lazy", "cuddly"] {
                    for seed in 0..14 {
                        let q = question(k, n, fr, tr, seed);
                        assert!(!q.contains("{}") && q.contains('?') && q.contains("Bamboo") == n.is_some() || q.contains("honest") || q.contains("histoire") || q.contains("know too"), "{q}");
                    }
                }
            }
        }
    }
}
