//! How orders hang together: several in one sentence, "again", "same for the other one", and the
//! words you taught him ("when I say cinema, open Netflix"). What he learned stays on this PC, in
//! learned.json next to his notes.

use crate::hands::plain;
use std::collections::BTreeMap;
use std::sync::Mutex;

/// The last order he understood, and the thing in it.
static BEFORE: Mutex<Option<(String, String)>> = Mutex::new(None);
/// The last thing you said that he didn't get.
static MISSED: Mutex<Option<String>> = Mutex::new(None);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Lower case and no accents, letter for letter (places stay the same).
fn folded(text: &str) -> Vec<char> {
    text.chars()
        .map(|c| match plain(&c.to_string()).chars().next() {
            Some(p) => p,
            None if matches!(c, ',' | ';' | '.' | '"' | '\u{ab}' | '\u{bb}') => c,
            None => ' ',
        })
        .collect()
}

const VERBS: &[&str] = &[
    "move", "put", "copy", "zip", "unzip", "rename", "delete", "remove", "open", "close", "quit", "create", "make", "find", "play", "pause", "stop", "mute", "unmute", "lock", "set", "turn", "empty", "restart", "reboot",
    "shut", "google", "search", "remind", "tidy", "show", "start", "launch", "take", "lower", "raise", "skip", "compress", "extract", "organize", "clean", "mets", "met", "deplace", "copie", "zippe", "dezippe", "renomme",
    "supprime", "efface", "ouvre", "ferme", "quitte", "cree", "lance", "coupe", "verrouille", "vide", "redemarre", "eteins", "cherche", "trouve", "rappelle", "range", "trie", "fais", "prends", "baisse", "monte", "arrete",
    "passe", "joue", "connect", "disconnect", "switch", "bring", "maximize", "minimize", "enable", "disable", "snap", "split", "cancel", "reschedule", "connecte", "deconnecte", "desactive", "allume", "agrandis", "reduis", "decale", "reporte", "annule", "compresse", "decompresse", "active", "montre",
];

/// Does his model take this for something to do (not talk)?
pub fn an_order(text: &str) -> bool {
    ordered(text, 0.6)
}

/// "Remind me ...": all that follows is what he keeps.
fn reminds(text: &str) -> bool {
    ["remind me ", "rappelle moi ", "rappelle-moi "].iter().any(|s| plain(text).starts_with(s))
}

fn ordered(text: &str, least: f32) -> bool {
    const TALK: &[&str] = &["other", "plan", "notes", "note", "hello", "howareyou", "thanks", "bye", "night", "who", "can", "joke", "time", "date", "love", "insult", "sad", "bored", "weather", "note_done"];
    reminds(text) || crate::deeds::read(text).is_some() || crate::mind::read(text).is_some_and(|r| r.sure >= least && !TALK.contains(&&*r.want))
}

/// "Close Word and open Excel, then play music": each order by itself. Anything he isn't sure
/// about stays one sentence.
pub fn split(text: &str) -> Vec<String> {
    let whole = vec![text.trim().to_string()];
    let (raw, low): (Vec<char>, Vec<char>) = (text.chars().collect(), folded(text));
    let said = |a: usize, b: usize| low[a..b].iter().collect::<String>();
    // (what is remembered may hold an "and": "remind me to call Sam and send the report")
    let low_text = plain(text);
    let later = [" remind me ", " rappelle moi "].iter().any(|s| low_text.contains(s));
    if !later && crate::mind::read(text).is_some_and(|r| matches!(&*r.want, "remind" | "note" | "plan" | "note_done" | "change_note")) || low_text.starts_with("remind") || low_text.starts_with("rappelle") {
        return whole;
    }
    const GLUE: &[&str] = &[" and then ", " and also ", " after that ", " et ensuite ", " et apres ", " et puis ", " ensuite ", " puis ", " then ", " and ", " et ", ", ", "; ", ". "];
    let (mut parts, mut from, mut i, mut quoted) = (Vec::new(), 0, 0, false);
    // ("..., then ...": said as two things; he may be a bit less sure of each)
    let mut then = false;
    while i < low.len() {
        if matches!(low[i], '"' | '\u{ab}' | '\u{bb}') {
            quoted = !quoted;
        }
        let kept = || reminds(&raw[from..].iter().collect::<String>());
        let glue = GLUE.iter().find(|g| !quoted && i > from && i + g.len() < low.len() && said(i, i + g.len()) == **g);
        if let Some(g) = glue {
            let mut at = i + g.len();
            // (", and then": the next one starts after all of it)
            while let Some(w) = ["and ", "then ", "also ", "please ", "now ", "et ", "puis ", "ensuite ", "apres "].iter().find(|w| at + w.len() < low.len() && said(at, at + w.len()) == **w) {
                at += w.len();
            }
            let next: String = low[at..].iter().take_while(|c| c.is_alphanumeric()).collect();
            if VERBS.contains(&&*next) && !kept() {
                then |= said(i, at).contains("then ") || said(i, at).contains("puis ") || said(i, at).contains("ensuite ");
                parts.push(raw[from..i].iter().collect::<String>().trim().to_string());
                from = at;
                i = at;
                continue;
            }
        }
        i += 1;
    }
    parts.push(raw[from..].iter().collect::<String>().trim().to_string());
    if (2..=6).contains(&parts.len()) && parts.iter().all(|p| ordered(p, if then { 0.3 } else { 0.6 })) { parts } else { whole }
}

/// He understood this one: "again" and "same for ..." know it.
pub fn understood(text: &str, r: Option<&crate::mind::Read>) {
    let item = r.map(|r| r.whole('I')).unwrap_or_default();
    *lock(&BEFORE) = Some((text.into(), item));
}

/// What is really meant: a taught word, "again", "same for the photos". Else what you said.
pub fn meant(text: &str) -> String {
    let low = plain(text);
    if let Some(y) = learned().get(&key(text)) {
        return y.clone();
    }
    let before = lock(&BEFORE).clone();
    let Some((order, item)) = before else { return text.into() };
    const AGAIN: &[&str] = &["again", "do it again", "do that again", "once more", "one more time", "repeat", "repeat that", "encore", "encore une fois", "refais le", "refais ca", "recommence", "same again"];
    if AGAIN.contains(&&*low) {
        return order;
    }
    let Some(other) = other_thing(text) else { return text.into() };
    if item.is_empty() || !order.contains(&item) { text.into() } else { order.replacen(&item, &other, 1) }
}

/// "same for report.pdf", "and Spotify too", "no, I meant the blue one": that thing.
fn other_thing(text: &str) -> Option<String> {
    let raw: Vec<char> = text.trim().trim_end_matches(['.', '!', '?']).trim().chars().collect();
    let low: String = folded(&raw.iter().collect::<String>()).into_iter().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    const START: &[&str] = &[
        "do the same with ", "do the same for ", "the same with ", "the same for ", "same with ", "same for ", "same thing for ", "same thing with ", "fais pareil pour ", "fais pareil avec ", "pareil pour ", "pareil avec ",
        "la meme chose pour ", "la meme chose avec ", "meme chose pour ", "meme chose avec ", "no  i meant ", "no i meant ", "i meant ", "non  je voulais dire ", "non je voulais dire ", "je voulais dire ",
    ];
    let cut = |a: usize, b: usize| Some(raw[a..b].iter().collect::<String>().trim().to_string()).filter(|s| !s.is_empty());
    if let Some(s) = START.iter().find(|s| low.starts_with(**s)) {
        return cut(s.len(), raw.len());
    }
    // (every letter of `low` is one byte only when nothing foreign is in it)
    if !low.is_ascii() {
        return None;
    }
    let a = ["and ", "et "].iter().find(|s| low.starts_with(**s)).map(|s| s.len())?;
    let b = [" too", " as well", " also", " aussi"].iter().find(|s| low.ends_with(**s)).map(|s| raw.len() - s.len())?;
    (b > a).then(|| cut(a, b)).flatten()
}

// ------------------------------------------------------------------ learning

/// The same sentence, however politely.
fn key(text: &str) -> String {
    plain(text).split(' ').filter(|w| !matches!(*w, "please" | "momo" | "hey" | "stp" | "the" | "le" | "la" | "les")).collect::<Vec<_>>().join(" ")
}

fn path() -> Option<std::path::PathBuf> {
    std::env::var_os("APPDATA").map(|a| std::path::PathBuf::from(a).join("MomoPet").join("learned.json"))
}

fn learned() -> BTreeMap<String, String> {
    path().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn write(m: &BTreeMap<String, String>) -> bool {
    let (Some(p), Ok(s)) = (path(), serde_json::to_string_pretty(m)) else { return false };
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, s).is_ok() && std::fs::rename(&tmp, &p).is_ok()
}

/// From now on `said` means `order`.
pub fn learn(said: &str, order: &str) -> bool {
    let mut m = learned();
    if m.len() >= 200 && !m.contains_key(&key(said)) {
        return false;
    }
    m.insert(key(said), order.trim().into());
    write(&m)
}

/// All of it: what you said, what it means.
pub fn lessons() -> Vec<(String, String)> {
    learned().into_iter().collect()
}

/// "When I say cinema, open Netflix", "forget what I taught you": what he answers.
pub fn taught(text: &str, fr: bool) -> Option<String> {
    let t = |en: String, f: String| if fr { f } else { en };
    let low = plain(text);
    if matches!(&*low, "forget what i taught you" | "forget what you learned" | "forget everything you learned" | "oublie ce que je t ai appris" | "oublie ce que tu as appris" | "oublie tout ce que tu as appris") {
        let n = learned().len();
        write(&BTreeMap::new());
        crate::school::forget_words();
        return Some(t(format!("Forgotten: {n} things you had taught me."), format!("Oublié : {n} choses que tu m'avais apprises.")));
    }
    let start = ["when i say ", "whenever i say ", "if i say ", "quand je dis ", "lorsque je dis ", "si je dis "].iter().find(|s| low.starts_with(**s))?;
    let raw: Vec<char> = text.trim().chars().collect();
    let flat = folded(&raw.iter().collect::<String>());
    let from = start.len().min(raw.len());
    let help = || t("Teach me like this: \"when I say cinema, open Netflix\".".into(), "Apprends-moi comme ça : « quand je dis cinéma, ouvre Netflix ».".into());
    // the words end at a quote, else at the comma, else at "do"
    let quote = |c: &char| matches!(c, '"' | '\u{ab}' | '\u{bb}' | '\u{201c}' | '\u{201d}');
    let rest = &raw[from..];
    let (a, b, then) = if rest.first().is_some_and(quote) {
        let Some(end) = rest[1..].iter().position(quote) else { return Some(help()) };
        (from + 1, from + 1 + end, from + end + 2)
    } else if let Some(c) = rest.iter().position(|c| matches!(c, ',' | ':')) {
        (from, from + c, from + c + 1)
    } else {
        let s: String = flat[from..].iter().collect();
        // (letters and places are the same only in plain text)
        let Some(c) = [" do ", " you ", " tu ", " fais "].iter().filter_map(|w| s.is_ascii().then(|| s.find(w)).flatten()).min() else { return Some(help()) };
        (from, from + c, from + c + 1)
    };
    let said: String = raw[a..b].iter().collect::<String>().trim().into();
    let mut order: String = raw[then.min(raw.len())..].iter().collect::<String>().trim_start_matches([',', ':', ' ']).trim().into();
    for w in ["then ", "do ", "you ", "it means ", "that means ", "i mean ", "tu ", "ça veut dire ", "je veux dire "] {
        if order.to_lowercase().starts_with(w) {
            order = order.chars().skip(w.chars().count()).collect();
        }
    }
    let k = key(&said);
    if k.is_empty() || order.is_empty() {
        return Some(help());
    }
    if crate::tasks::is_yes(&said) || matches!(&*k, "no" | "non" | "stop" | "undo" | "annule" | "cancel") {
        return Some(t("That word already means something to me: pick another one.".into(), "Ce mot veut déjà dire quelque chose pour moi : choisis-en un autre.".into()));
    }
    if !split(&order).iter().all(|p| an_order(p)) {
        return Some(t(format!("I don't know how to do \"{order}\", so I can't learn that one."), format!("Je ne sais pas faire « {order} », je ne peux donc pas apprendre ça.")));
    }
    Some(if learn(&said, &order) { t(format!("\u{2713} Learned! When you say \"{said}\", I'll do: {order}."), format!("\u{2713} Appris ! Quand tu dis « {said} », je fais : {order}.")) } else { t("I couldn't write that down.".into(), "Je n'ai pas pu le noter.".into()) })
}

/// He didn't get it. (Kept until the next thing you say, never written down.)
pub fn missed(text: &str) {
    *lock(&MISSED) = Some(text.trim().into()).filter(|s: &String| (2..=10).contains(&s.split_whitespace().count()));
}

/// You said it another way and he got it: the two sentences are about the same thing?
pub fn same_as_missed(order: &str) -> Option<String> {
    let old = lock(&MISSED).take()?;
    const SMALL: &[&str] = &["the", "my", "a", "to", "in", "on", "of", "and", "it", "is", "me", "le", "la", "les", "un", "une", "mon", "ma", "mes", "de", "du", "des", "dans", "sur", "et", "ce", "can", "you", "tu", "what", "how", "for", "pour"];
    let now = plain(order);
    let both = plain(&old).split(' ').any(|w| w.len() > 2 && !SMALL.contains(&w) && now.split(' ').any(|x| x == w));
    (both && key(&old) != key(order)).then_some(old)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_this_then_that() {
        for q in ["make a folder called Trip on my desktop, then remind me tomorrow at 9 to pack", "create a folder called Trip on my desktop and then remind me tomorrow at 9 to pack"] {
            let v = split(q);
            assert_eq!(v.len(), 2, "{q}");
        }
        assert_eq!(split("make a folder called Trip, then remind me tomorrow to call Sam and send the report").len(), 2);
    }

    #[test]
    fn several_orders_in_one_sentence() {
        for (s, n) in [
            ("close word and open excel", 2),
            ("Open Spotify, then set the volume to 30 and turn on dark mode", 3),
            ("ferme chrome et lance un minuteur de 10 minutes", 2),
            ("ouvre Spotify puis baisse la luminosité", 2),
            ("move a.pdf and b.pdf to documents", 1),
            ("remind me to call Sam and send the report tomorrow", 1),
            ("rappelle-moi d'appeler maman et range la cuisine demain", 1),
            ("open the folder Salt and Pepper", 1),
            ("how are you and what can you do", 1),
        ] {
            assert_eq!(split(s).len(), n, "{s}: {:?}", split(s));
        }
        assert_eq!(split("Crée un dossier Été et ouvre Spotify"), ["Crée un dossier Été", "ouvre Spotify"]);
    }

    #[test]
    fn again_and_the_other_one() {
        *lock(&BEFORE) = Some(("move report.pdf to documents".into(), "report.pdf".into()));
        assert_eq!(meant("same for notes.txt"), "move notes.txt to documents");
        assert_eq!(meant("and Trip.png too"), "move Trip.png to documents");
        assert_eq!(meant("No, I meant résumé.pdf"), "move résumé.pdf to documents");
        assert_eq!(meant("pareil pour Été.pdf"), "move Été.pdf to documents");
        assert_eq!(meant("do it again"), "move report.pdf to documents");
        assert_eq!(meant("open spotify"), "open spotify");
        *lock(&MISSED) = Some("fire up spotify".into());
        assert_eq!(same_as_missed("open spotify").as_deref(), Some("fire up spotify"));
        *lock(&MISSED) = Some("what about the moon".into());
        assert_eq!(same_as_missed("open spotify"), None);
    }
}
