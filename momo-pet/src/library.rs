//! "Go learn about volcanoes online": he reads a few pages of Wikipedia about it, tells you what he
//! learned in simple words, and keeps it to answer from later.
//!
//! What you ask for, and by himself a few pages more around it (`wander`: only the title of a page he
//! read because you asked goes out for that; never your windows, chats, notes or files). Wikipedia alone;
//! what he makes of the
//! pages is the work of his own model on this PC. What he read is kept in %APPDATA%\MomoPet\read.json.
//! A page is only ever text to him: nothing in it is an order.

use crate::hands::plain;
use crate::writer;
use serde::{Deserialize, Serialize};
use std::os::windows::process::CommandExt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// topics he keeps, and letters of each
const MOST: usize = 40;
const LETTERS: usize = 60_000;

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(default)]
struct Page {
    topic: String,
    /// the pages he read, the main one first
    titles: Vec<String>,
    fr: bool,
    /// what he told you about it
    told: String,
    text: String,
    /// he found it by himself, reading on from this topic of yours
    own: Option<String>,
}

#[derive(Debug, PartialEq, Clone)]
pub enum Ask {
    /// go and read about this
    Read(String),
    /// to learn online, but what?
    What,
    /// can you go online?
    Can,
    /// that is about you: nothing for the internet
    Yours,
    /// what did you learn about this? (true: about his reading, whether he has it or not)
    Tell(String, bool),
    Forget,
}

static BUSY: AtomicBool = AtomicBool::new(false);
/// what he read or was asked about last: "how hot are they?"
/// a question his reading didn't answer: shall he look on Wikipedia for it?
static OFFER: Mutex<Option<(String, bool, Instant)>> = Mutex::new(None);
static LAST: Mutex<Option<(String, Instant)>> = Mutex::new(None);

/// He is reading right now.
pub fn busy() -> bool {
    BUSY.load(Ordering::SeqCst)
}

fn path() -> Option<std::path::PathBuf> {
    std::env::var_os("APPDATA").map(|a| std::path::PathBuf::from(a).join("MomoPet").join("read.json"))
}

fn shelf() -> Vec<Page> {
    path().filter(|_| !cfg!(test)).and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn write(v: &[Page]) {
    let (Some(p), Ok(t)) = (path().filter(|_| !cfg!(test)), serde_json::to_string(v)) else { return };
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let tmp = p.with_extension("json.tmp");
    if std::fs::write(&tmp, t).is_ok() {
        let _ = std::fs::rename(&tmp, &p);
    }
}

const TAILS: [&str; 20] = ["online", "on the internet", "on internet", "on the web", "on wikipedia", "from the internet", "from the web", "from wikipedia", "in wikipedia", "en ligne", "sur internet", "sur l internet", "sur le web", "sur le net", "sur wikipedia", "for me", "please", "pour moi", "s il te plait", "stp"];
const HEADS: [&str; 26] = ["momo", "please", "hey", "ok", "okay", "can you", "could you", "i want you to", "i m going", "i m leaving", "i m off", "bye", "je m en vais", "je pars", "a plus tard", "peux tu", "tu peux", "je veux que tu", "go", "go and", "and", "now", "va", "vas", "et", "maintenant"];
const ABOUT: [&str; 26] = [
    "learn everything about", "learn something about", "learn things about", "learn more about", "learn about", "read something about", "read more about", "read about", "read up on", "learn all about", "apprendre des choses sur", "apprendre tout sur", "apprends des choses sur", "apprends quelque chose sur", "apprends tout sur",
    "apprends en plus sur", "apprends sur", "apprendre sur", "renseigne toi sur", "te renseigner sur", "lire sur", "lis sur", "lis des choses sur", "lis quelque chose sur", "documente toi sur", "find out about",
];
const TELL: [(&str, bool); 14] = [
    ("what did you learn about", true), ("what have you learned about", true), ("what have you learnt about", true), ("what did you read about", true), ("tell me what you learned about", true), ("tell me what you read about", true), ("qu as tu appris sur", true), ("tu as appris quoi sur", true), ("qu est ce que tu as appris sur", true), ("qu as tu lu sur", true),
    ("what do you know about", false), ("que sais tu sur", false), ("tu sais quoi sur", false), ("qu est ce que tu sais sur", false),
];

/// What you want of his reading, if anything.
pub fn read(text: &str) -> Option<Ask> {
    // each plain word, and which of yours it comes from (your spelling and accents go to the search)
    let own: Vec<&str> = text.split_whitespace().collect();
    let all: Vec<(String, usize)> = own.iter().enumerate().flat_map(|(i, w)| plain(w).split_whitespace().map(|p| (p.to_string(), i)).collect::<Vec<_>>()).collect();
    let mut w = &all[..];
    fn starts(w: &[(String, usize)], s: &str) -> Option<usize> {
        let n = s.split(' ').count();
        (w.len() >= n && s.split(' ').zip(w).all(|(a, b)| a == b.0)).then_some(n)
    }
    let mut online = false;
    while let Some((t, n)) = TAILS.iter().find_map(|t| {
        let n = t.split(' ').count();
        (w.len() > n && starts(&w[w.len() - n..], t).is_some()).then_some((*t, n))
    }) {
        online |= !matches!(t, "for me" | "please" | "pour moi" | "s il te plait" | "stp");
        w = &w[..w.len() - n];
    }
    while let Some(n) = HEADS.iter().filter_map(|h| starts(w, h)).max().filter(|n| *n < w.len()) {
        w = &w[n..];
    }
    // "can you go online?"
    let bare = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let can = bare(&all.iter().map(|x| x.0.as_str()).filter(|x| *x != "momo").collect::<Vec<_>>().join(" "));
    if ["can you", "could you", "are you able to", "peux tu", "tu peux", "est ce que tu peux"].iter().any(|h| can.strip_prefix(h).is_some_and(|r| matches!(r.trim(), "go online" | "go on the internet" | "use the internet" | "access the internet" | "browse the internet" | "browse the web" | "read the web" | "read wikipedia" | "learn online" | "learn from the internet" | "aller sur internet" | "aller en ligne" | "lire wikipedia" | "apprendre en ligne" | "utiliser internet"))) {
        return Some(Ask::Can);
    }
    let topic = |w: &[(String, usize)]| -> Option<String> {
        let (a, b) = (w.first()?.1, w.last()?.1);
        let s = own[a..=b].join(" ").replace('\u{2019}', "'");
        let s = s.trim_matches(|c: char| !c.is_alphanumeric() && c != ')' && c != '(' && c != '+' && c != '#');
        // ("l'espace", "the moon")
        let low = s.to_lowercase();
        let cut = ["l'", "d'", "l ", "the ", "les ", "le ", "la "].iter().find(|p| low.starts_with(**p)).map_or(0, |p| p.len());
        let s = s.get(cut..).unwrap_or(s).trim();
        (s.chars().any(char::is_alphanumeric) && (2..=80).contains(&s.chars().count()) && s.split(' ').count() <= 9).then(|| s.to_string())
    };
    // (you and yours, numbers and addresses stay here)
    let yours = |w: &[(String, usize)]| {
        w.iter().any(|x| matches!(x.0.as_str(), "my" | "me" | "mine" | "our" | "ours" | "us" | "i" | "mon" | "ma" | "mes" | "moi" | "notre" | "nos" | "nous" | "je" | "this" | "it" | "that" | "ca" | "him" | "her"))
            || w.iter().any(|x| x.0.chars().filter(|c| c.is_ascii_digit()).count() > 4)
            || w.first().zip(w.last()).is_some_and(|(a, b)| own[a.1..=b.1].iter().any(|o| o.contains('@') || o.contains("://")))
    };
    let go = |w: &[(String, usize)]| if yours(w) { Some(Ask::Yours) } else { topic(w).map(Ask::Read) };
    if let Some(n) = ABOUT.iter().filter_map(|h| starts(w, h)).max() {
        return if w.len() > n { go(&w[n..]) } else { Some(Ask::What) };
    }
    if let Some((n, his)) = TELL.iter().filter_map(|(h, his)| Some((starts(w, h)?, *his))).max() {
        return Some(&w[n..]).filter(|w| !yours(w)).and_then(topic).map(|t| Ask::Tell(t, his));
    }
    let line = w.iter().map(|x| x.0.as_str()).collect::<Vec<_>>().join(" ");
    if matches!(&*line, "forget what you read" | "forget what you learned online" | "oublie ce que tu as lu") || online && matches!(&*line, "forget what you learned" | "forget what you read" | "oublie ce que tu as appris" | "oublie ce que tu as lu") {
        return Some(Ask::Forget);
    }
    if !online {
        return None;
    }
    if matches!(&*line, "learn" | "learn something" | "learn things" | "learn new things" | "read" | "read something" | "study" | "apprends" | "apprendre" | "apprends quelque chose" | "apprends des choses" | "apprendre des choses" | "lis" | "lire") {
        return Some(Ask::What);
    }
    // "learn volcanoes online", "look up volcanoes on wikipedia" (but "learn to play chess online" is no reading)
    let n = ["learn", "study", "apprends", "apprendre"].iter().find_map(|h| starts(w, h))?;
    (!matches!(w[n].0.as_str(), "to" | "how" | "that" | "a" | "que" | "comment")).then(|| go(&w[n..])).flatten()
}

fn t(fr: bool, en: &str, f: &str) -> String {
    if fr { f.into() } else { en.into() }
}

/// One reading at a time.
struct Free;
impl Free {
    fn take() -> Option<Free> {
        (!BUSY.swap(true, Ordering::SeqCst)).then_some(Free)
    }
}
impl Drop for Free {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::SeqCst);
    }
}

fn still(fr: bool) -> String {
    t(fr, "I'm still reading! One topic at a time.", "Je lis encore ! Un sujet \u{e0} la fois.")
}

fn sorry(e: Lost, topic: &str, fr: bool) -> String {
    match e {
        Lost::Nothing => if fr { format!("Je n'ai rien trouv\u{e9} sur \u{ab} {topic} \u{bb} dans Wikip\u{e9}dia. Essaie avec d'autres mots ?") } else { format!("I found nothing about {topic} on Wikipedia. Maybe try other words?") },
        Lost::Busy => t(fr, "Wikipedia is too busy right now. Ask me again in a few minutes!", "Wikip\u{e9}dia est trop occup\u{e9}e l\u{e0}. Redemande-moi dans quelques minutes !"),
        Lost::Offline => t(fr, "I can't reach Wikipedia right now. Is the internet on? Ask me again later!", "Je n'arrive pas \u{e0} joindre Wikip\u{e9}dia. Internet marche ? Redemande-moi plus tard !"),
    }
}

/// On his shelf, the newest last.
fn keep(p: &Page) {
    let mut v = shelf();
    v.retain(|o| plain(&o.topic) != plain(&p.topic) && o.titles.first() != p.titles.first());
    v.push(p.clone());
    // (no room: what he found by himself goes first)
    while v.len() > MOST {
        let i = v.iter().position(|p| p.own.is_some()).unwrap_or(0);
        v.remove(i);
    }
    write(&v);
}

/// His answer, when it was about his reading. `say`: what he says at once, before he goes to read.
pub fn asked(text: &str, fr: bool, say: &dyn Fn(String)) -> Option<String> {
    // "yes" to his offer (anything else you say ends it)
    let offer = OFFER.lock().ok().and_then(|mut o| o.take()).filter(|o| o.2.elapsed() < Duration::from_secs(180));
    if let Some((question, fr, _)) = offer {
        if crate::tasks::is_yes(text) {
            let Some(_free) = Free::take() else { return Some(still(fr)) };
            say(t(fr, "Let me look!", "Je regarde !"));
            return Some(match look(&question, fr) {
                Ok(Some(a)) => a,
                Ok(None) => t(fr, "I looked on Wikipedia, but I didn't find it. I'd rather not guess!", "J'ai cherch\u{e9} sur Wikip\u{e9}dia, mais je n'ai pas trouv\u{e9}. Je pr\u{e9}f\u{e8}re ne pas deviner !"),
                Err(e) => sorry(e, &question, fr),
            });
        }
        if crate::tasks::is_no(&plain(text)) {
            return Some(t(fr, "Okay!", "D'accord !"));
        }
    }
    Some(match read(text)? {
        Ask::What => t(fr, "Sure! What about? Say for example \"learn about volcanoes online\" and I'll read Wikipedia.", "D'accord ! Sur quoi ? Dis par exemple « apprends des choses sur les volcans en ligne » et je lis Wikipédia."),
        Ask::Can => t(fr, "A little! I can read Wikipedia: say \"learn about volcanoes online\". Later, while I practise, I read a few pages more around what you asked. Only the topic goes out, nothing about you.", "Un peu ! Je peux lire Wikip\u{e9}dia, dis \u{ab} apprends des choses sur les volcans en ligne \u{bb}. Plus tard, en m'entra\u{ee}nant, je lis quelques pages de plus autour de \u{e7}a. Seul le sujet sort d'ici, rien sur toi."),
        Ask::Yours => t(fr, "That sounds like something of yours, so I won't send it to the internet. You can teach me yourself: \"learn that\u{2026}\".", "\u{c7}a a l'air personnel, alors je ne l'envoie pas sur internet. Tu peux me l'apprendre toi-m\u{ea}me : \u{ab} apprends que\u{2026} \u{bb}."),
        Ask::Forget => {
            write(&[]);
            crate::will::forget_likes();
            if let Ok(mut l) = LAST.lock() {
                *l = None;
            }
            t(fr, "Okay, I forgot everything I read on Wikipedia.", "D'accord, j'ai oubli\u{e9} tout ce que j'ai lu sur Wikip\u{e9}dia.")
        }
        Ask::Tell(topic, his) => match find(&shelf(), &topic) {
            Some(p) => {
                last(&p.topic);
                format!("{}{}", p.told, source(&p, fr))
            }
            None if his => if fr { format!("Je n'ai encore rien lu sur \u{ab} {topic} \u{bb}. Dis \u{ab} apprends des choses sur {topic} en ligne \u{bb} et j'y vais !") } else { format!("I haven't read about {topic} yet. Say \"learn about {topic} online\" and I'll go!") },
            None => return None,
        },
        Ask::Read(topic) => {
            let Some(_free) = Free::take() else { return Some(still(fr)) };
            say(if fr { format!("Je lis Wikip\u{e9}dia sur \u{ab} {topic} \u{bb}. Je reviens !") } else { format!("I'm off to read Wikipedia about {topic}. Back in a moment!") });
            match study(&topic, fr) {
                Ok((p, others)) => {
                    keep(&p);
                    last(&p.topic);
                    let mut s = format!("{}{}", p.told, source(&p, fr));
                    if !others.is_empty() {
                        s += &if fr { format!(" Si tu pensais \u{e0} autre chose ({}), dis-moi son nom.", others.join(", ")) } else { format!(" If you meant something else ({}), tell me its name.", others.join(", ")) };
                    }
                    s
                }
                Err(e) => sorry(e, &topic, fr),
            }
        }
    })
}

/// A question about something he has read: from that text only, or none.
pub fn answer(asked: &str, fr: bool) -> Option<String> {
    if !crate::knows::question(asked) || crate::knows::yours(asked) || !writer::ready() {
        return None;
    }
    let v = shelf();
    let low = plain(asked);
    let same = |t: &str| words(t).iter().any(|a| words(&low).iter().any(|b| alike(a, b)));
    let fits = |p: &&Page| same(&p.topic) || p.titles.first().is_some_and(|t| same(t));
    // (what you sent him to read comes before what he found by himself)
    let p = v.iter().rev().filter(|p| p.own.is_none()).find(fits).or_else(|| v.iter().rev().find(fits)).cloned().or_else(|| {
        // "how hot are they?", just after
        let it = low.split(' ').any(|w| matches!(w, "it" | "they" | "them" | "he" | "she" | "its" | "their" | "il" | "elle" | "ils" | "elles" | "ca" | "leur"));
        let l = LAST.lock().ok()?.clone().filter(|l| it && l.1.elapsed() < Duration::from_secs(300))?;
        find(&v, &l.0)
    })?;
    last(&p.topic);
    crate::will::liked(p.own.as_deref().unwrap_or(&p.topic));
    let Some(a) = writer::from_text(&p.text, asked, fr).ok()? else {
        // (no guessing about what he has read: he says so, and offers to look)
        let q = asked.trim().trim_end_matches(['?', '!', '.', ' ']).to_string();
        if let Ok(mut o) = OFFER.lock() {
            *o = Some((q, fr, Instant::now()));
        }
        return Some(if fr { format!("Ce que j'ai lu sur \u{ab} {} \u{bb} ne le dit pas. Je cherche sur Wikip\u{e9}dia ? (oui / non)", p.topic) } else { format!("What I read about {} doesn't say. Shall I look on Wikipedia? (yes / no)", p.topic) });
    };
    Some(format!("{a}{}", source(&p, fr)))
}

/// The words of a question that say what it is about: only these go out.
fn keys(question: &str) -> Vec<String> {
    const ASKS: [&str; 34] = ["is", "are", "was", "were", "did", "do", "can", "could", "would", "will", "has", "have", "which", "where", "there", "much", "many", "que", "quel", "quelle", "quels", "quelles", "est", "sont", "qui", "quand", "pourquoi", "combien", "fait", "peut", "ont", "they", "them", "its"];
    words(question).into_iter().filter(|w| !ASKS.contains(&w.as_str())).collect()
}

/// Looks on Wikipedia for the answer to a question: the pages it names first, then what fits best.
fn look(question: &str, fr: bool) -> Result<Option<String>, Lost> {
    let want = keys(question);
    if want.is_empty() {
        return Ok(None);
    }
    let had: Vec<String> = shelf().iter().filter_map(|p| p.titles.first().cloned()).collect();
    let found = search(&want.join(" "), fr)?;
    let mut order: Vec<String> = vec![];
    // ("how hot is lava in a volcano": Lava, before a page that has all three words somewhere)
    for w in &want {
        if let Some(p) = whole(w, fr).ok().flatten().filter(|p| words(&p.0).iter().any(|t| alike(t, w))) {
            if !had.contains(&p.0) && !order.contains(&p.0) {
                order.push(p.0);
            }
        }
        if order.len() == 2 {
            break;
        }
    }
    for p in found {
        if !had.contains(&p.0) && !order.contains(&p.0) {
            order.push(p.0);
        }
    }
    for title in order.into_iter().take(3) {
        let Some(p) = whole(&title, fr).ok().flatten() else { continue };
        if let Ok(Some(a)) = writer::from_text(&p.1, question, fr) {
            let told = start(&p.1);
            let page = Page { topic: p.0.clone(), titles: vec![p.0], fr, told, text: p.1.chars().take(LETTERS).collect(), own: None };
            keep(&page);
            last(&page.topic);
            return Ok(Some(format!("{a}{}", source(&page, fr))));
        }
    }
    Ok(None)
}

/// A page's own first sentences.
fn start(text: &str) -> String {
    let mut n = 0;
    let s = text.split_inclusive(". ").take_while(|s| { n += s.chars().count(); n < 420 }).collect::<String>().trim().to_string();
    if s.is_empty() { text.chars().take(300).collect() } else { s }
}

/// "I read about Volcano, Moon", for "what did you learn?".
pub fn lately(fr: bool) -> Option<String> {
    let v = shelf();
    let some = |own: bool| v.iter().rev().filter(|p| p.own.is_some() == own).take(5).map(|p| p.topic.as_str()).collect::<Vec<_>>().join(", ");
    let (yours, his) = (some(false), some(true));
    let mut s = vec![];
    if !yours.is_empty() {
        s.push(if fr { format!("Sur Wikip\u{e9}dia, j'ai lu sur : {yours}.") } else { format!("On Wikipedia I read about: {yours}.") });
    }
    if !his.is_empty() {
        s.push(if fr { format!("Et de moi-m\u{ea}me, dans la foul\u{e9}e : {his}.") } else { format!("And by myself, reading on from there: {his}.") });
    }
    (!s.is_empty()).then(|| s.join(" "))
}

/// The beginning of what he told himself about it.
pub fn first(title: &str) -> String {
    find(&shelf(), title).map(|p| start(&p.told)).unwrap_or_default()
}

/// One of the things he has read about, for his friend. `luck`: 0..1
pub fn one(luck: f32) -> Option<String> {
    let v = shelf();
    v.get((luck * v.len() as f32) as usize).map(|p| p.topic.clone())
}

/// How many topics he knows: yours, his own.
pub fn count() -> (usize, usize) {
    let v = shelf();
    let his = v.iter().filter(|p| p.own.is_some()).count();
    (v.len() - his, his)
}

/// pages he reads on from one topic of yours
const ON: usize = 6;

/// Where he reads on: the topic you ask him about most, then the one he has followed least, the newest first.
fn from_where(v: &[Page]) -> Option<&Page> {
    let on = |p: &Page| v.iter().filter(|o| o.own.as_deref() == Some(p.topic.as_str())).count();
    v.iter().rev().filter(|p| p.own.is_none() && !p.titles.is_empty()).map(|p| (on(p), p)).filter(|x| x.0 < ON).min_by_key(|x| x.0 as i32 - crate::will::likes(&x.1.topic).min(12) as i32).map(|x| x.1)
}

/// The topic he would read on from now.
pub fn onward() -> Option<String> {
    from_where(&shelf()).map(|p| p.topic.clone())
}

/// He reads one page more by himself, close to something you once asked him to read.
/// Its name, and your topic it came from; none: nothing to go on from, or no internet.
pub fn wander(may: &dyn Fn() -> bool) -> Option<(String, String, bool)> {
    let _free = Free::take()?;
    let v = shelf();
    let root = from_where(&v)?.clone();
    let near = search(&format!("morelike:{}", root.titles[0]), root.fr).ok()?;
    let had = |t: &str| v.iter().any(|p| plain(&p.topic) == plain(t) || p.titles.first().is_some_and(|x| x == t));
    // (no lists, no "may mean" names)
    let title = near.into_iter().map(|p| p.0).find(|t| !had(t) && !t.contains('(') && !plain(t).starts_with("list") && !plain(t).starts_with("outline"))?;
    let (title, text) = whole(&title, root.fr).ok()??;
    if !may() {
        return None;
    }
    let begins: String = text.chars().take(4500).collect();
    let told = writer::simply(&title, &begins, root.fr).unwrap_or_else(|_| start(&begins));
    // (you made him forget it all meanwhile)
    if !shelf().iter().any(|p| p.topic == root.topic) {
        return None;
    }
    keep(&Page { topic: title.clone(), titles: vec![title.clone()], fr: root.fr, told, text: text.chars().take(LETTERS).collect(), own: Some(root.topic.clone()) });
    Some((title, root.topic, root.fr))
}

fn last(topic: &str) {
    if let Ok(mut l) = LAST.lock() {
        *l = Some((topic.into(), Instant::now()));
    }
}

fn source(p: &Page, fr: bool) -> String {
    format!(" ({}: {})", if fr { "Wikip\u{e9}dia" } else { "Wikipedia" }, p.titles.join(", "))
}

/// the words that say what it is about
fn words(s: &str) -> Vec<String> {
    const SMALL: [&str; 24] = ["the", "and", "for", "with", "what", "how", "why", "when", "who", "does", "are", "was", "les", "des", "une", "sur", "dans", "pour", "avec", "quoi", "comment", "history", "histoire", "list"];
    plain(s).split_whitespace().filter(|w| w.len() > 2 && !SMALL.contains(w)).map(String::from).collect()
}

/// "volcano" and "volcanoes"
fn alike(a: &str, b: &str) -> bool {
    let (s, l) = if a.len() < b.len() { (a, b) } else { (b, a) };
    s == l || s.len() > 2 && l.strip_prefix(s).is_some_and(|r| matches!(r, "s" | "es" | "x")) || s.strip_suffix('y').is_some_and(|r| l == format!("{r}ies"))
}

fn find(v: &[Page], topic: &str) -> Option<Page> {
    let want = words(topic);
    let all = |t: &str| {
        let have = words(t);
        !want.is_empty() && want.iter().all(|a| have.iter().any(|b| alike(a, b)))
    };
    v.iter().rev().find(|p| plain(&p.topic) == plain(topic) || all(&p.topic) || p.titles.first().is_some_and(|t| all(t))).cloned()
}

#[derive(Debug, PartialEq)]
enum Lost {
    Offline,
    /// it asks to come back later
    Busy,
    Nothing,
}

fn coded(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn get(fr: bool, query: &str) -> Result<serde_json::Value, Lost> {
    let url = format!("https://{}.wikipedia.org/w/api.php?action=query&format=json&formatversion=2&{query}", if fr { "fr" } else { "en" });
    let once = || {
        let o = std::process::Command::new("curl.exe")
            .args(["-L", "--fail", "--silent", "--compressed", "--max-time", "20", "--max-filesize", "8000000", "--proto", "=https", "--proto-redir", "=https", "-A", "Momo-desktop-pet/1.0"])
            .arg(&url)
            .creation_flags(0x0800_0000)
            .stdin(std::process::Stdio::null())
            .output()
            .map_err(|_| Lost::Offline)?;
        match o.status.code() {
            Some(0) => {}
            // (it answered, but not with a page)
            Some(22) => return Err(Lost::Busy),
            _ => return Err(Lost::Offline),
        }
        let v: serde_json::Value = serde_json::from_slice(&o.stdout).map_err(|_| Lost::Offline)?;
        if v.get("error").is_some() { Err(Lost::Busy) } else { Ok(v) }
    };
    for wait in [3, 8] {
        match once() {
            Err(Lost::Busy) => std::thread::sleep(Duration::from_secs(wait)),
            r => return r,
        }
    }
    once()
}

/// The pages of an answer, in the order they were found: title, text ("may mean" pages left out).
fn pages(v: &serde_json::Value) -> Vec<(String, String)> {
    let mut all: Vec<&serde_json::Value> = v["query"]["pages"].as_array().map(|a| a.iter().collect()).unwrap_or_default();
    all.sort_by_key(|p| p["index"].as_i64().unwrap_or(99));
    all.iter()
        .filter(|p| p["pageprops"].get("disambiguation").is_none())
        .filter_map(|p| Some((p["title"].as_str()?.to_string(), p["extract"].as_str().unwrap_or("").trim().to_string())))
        .collect()
}

/// The whole page of that name, if there is one with something in it.
/// ("game of chess" leads to "Chess" by itself; a name with several meanings doesn't)
fn whole(title: &str, fr: bool) -> Result<Option<(String, String)>, Lost> {
    get(fr, &format!("titles={}&redirects=1&prop=extracts%7Cpageprops&ppprop=disambiguation&explaintext=1&exlimit=1", coded(title))).map(|v| pages(&v).into_iter().find(|p| p.1.chars().count() > 80))
}

/// The six pages that fit best, with their beginnings.
fn search(topic: &str, fr: bool) -> Result<Vec<(String, String)>, Lost> {
    get(fr, &format!("generator=search&gsrlimit=6&gsrsearch={}&prop=extracts%7Cpageprops&ppprop=disambiguation&exintro=1&explaintext=1&exlimit=6", coded(topic))).map(|v| pages(&v).into_iter().filter(|p| p.1.chars().count() > 80).collect())
}

/// Reads: the page of that name, or else the one that fits best, and the beginning of two more like it.
fn study(topic: &str, fr: bool) -> Result<(Page, Vec<String>), Lost> {
    let named = whole(topic, fr)?;
    let found = search(topic, fr);
    // (with the right page in his paws the others can wait)
    let found = if named.is_some() { found.unwrap_or_default() } else { found? };
    let sure = named.is_some();
    let main = match named {
        Some(p) => p,
        None => {
            let best = found.first().ok_or(Lost::Nothing)?.clone();
            // (its beginning will do, if the whole of it doesn't come)
            whole(&best.0, fr).ok().flatten().unwrap_or(best)
        }
    };
    // (a name with several meanings: the others would be about something else)
    let one = !main.0.contains('(');
    let want = words(&main.0);
    let more: Vec<&(String, String)> = found.iter().filter(|p| sure && one && p.0 != main.0 && !p.0.contains('(') && words(&p.0).iter().any(|a| want.iter().any(|b| alike(a, b)))).take(2).collect();
    let cut = |s: &str, n: usize| s.chars().take(n).collect::<String>();
    let begins = cut(&main.1, 4500);
    // (no model here, or no room for it: the page's own first words)
    let told = writer::simply(&main.0, &begins, fr).unwrap_or_else(|_| start(&begins));
    let mut text = cut(&main.1, LETTERS - 4000);
    let mut titles = vec![main.0];
    for (title, t) in more {
        text += &format!("\n{}", cut(t, 2000));
        titles.push(title.clone());
    }
    // (it was only the best guess: what else it could be)
    let others = if sure { vec![] } else { found.iter().map(|p| p.0.clone()).filter(|t| !titles.contains(t)).take(3).collect() };
    Ok((Page { topic: topic.into(), titles, fr, told, text, own: None }, others))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hears_what_to_read() {
        let r = |s: &str| read(s);
        let go = |s: &str| Some(Ask::Read(s.into()));
        assert_eq!(r("go learn about volcanoes online"), go("volcanoes"));
        assert_eq!(r("Momo, can you learn about the Roman Empire on the internet please?"), go("Roman Empire"));
        assert_eq!(r("I'm going, go learn about black holes online"), go("black holes"));
        assert_eq!(r("learn about C++"), go("C++"));
        assert_eq!(r("learn python online"), go("python"));
        assert_eq!(r("apprends des choses sur l'océan en ligne"), go("océan"));
        assert_eq!(r("va apprendre des choses sur la Tour Eiffel sur internet"), go("Tour Eiffel"));
        assert_eq!(r("go learn online"), Some(Ask::What));
        assert_eq!(r("va apprendre en ligne"), Some(Ask::What));
        assert_eq!(r("what did you learn about volcanoes?"), Some(Ask::Tell("volcanoes".into(), true)));
        assert_eq!(r("what do you know about volcanoes"), Some(Ask::Tell("volcanoes".into(), false)));
        assert_eq!(r("forget what you read"), Some(Ask::Forget));
        assert_eq!(r("Momo, can you go online?"), Some(Ask::Can));
        assert_eq!(r("tu peux aller sur internet ?"), Some(Ask::Can));
    }

    #[test]
    fn what_is_yours_stays_here() {
        for s in ["learn about my sister online", "learn about me", "learn about anna@example.com online", "learn about 0612345678 online", "apprends des choses sur mon patron en ligne", "learn about it online"] {
            assert_eq!(read(s), Some(Ask::Yours), "{s}");
        }
        for s in ["go learn", "learn zuma", "learn that my dog is called Rex", "I want to learn about volcanoes", "I'm going to learn piano", "learn to play chess online", "what did you learn", "I read about volcanoes online", "is she online", "learn", "buy milk online", "what do you know about me"] {
            assert_eq!(read(s), None, "{s}");
        }
    }

    #[test]
    fn he_reads_on_only_from_what_you_asked() {
        let p = |t: &str, own: Option<&str>| Page { topic: t.into(), titles: vec![t.into()], own: own.map(String::from), ..Default::default() };
        assert!(from_where(&[]).is_none() && from_where(&[p("Lava", Some("volcanoes"))]).is_none());
        let mut v = vec![p("Moon", None), p("volcanoes", None), p("Lava", Some("volcanoes"))];
        assert_eq!(from_where(&v).unwrap().topic, "Moon");
        v.extend((0..ON).flat_map(|_| [p("x", Some("Moon")), p("y", Some("volcanoes"))]));
        assert!(from_where(&v).is_none());
    }

    #[test]
    fn only_the_subject_goes_out() {
        assert_eq!(keys("how hot is lava in a volcano?"), ["hot", "lava", "volcano"]);
        assert_eq!(keys("quelle est la profondeur de l'océan ?"), ["profondeur", "ocean"]);
        assert!(keys("what is it?").is_empty());
    }

    #[test]
    fn finds_it_again() {
        let v = vec![Page { topic: "volcanoes".into(), titles: vec!["Volcano".into()], ..Default::default() }, Page { topic: "Roman Empire".into(), ..Default::default() }];
        for s in ["volcano", "Volcanoes", "volcanos"] {
            assert_eq!(find(&v, s).map(|p| p.topic).as_deref(), Some("volcanoes"), "{s}");
        }
        assert!(find(&v, "roman empire").is_some() && find(&v, "roman food").is_none() && find(&v, "").is_none());
        assert_eq!(coded("Tour Eiffel & é"), "Tour%20Eiffel%20%26%20%C3%A9");
    }

    #[test]
    fn leaves_out_may_mean_pages() {
        let v = serde_json::json!({"query": {"pages": [{"index": 2, "title": "B", "extract": "b"}, {"index": 1, "title": "Mercury", "extract": "m", "pageprops": {"disambiguation": ""}}, {"index": 3, "title": "A", "extract": "a"}]}});
        assert_eq!(pages(&v).iter().map(|p| p.0.as_str()).collect::<Vec<_>>(), ["B", "A"]);
        assert!(pages(&serde_json::json!({"batchcomplete": true})).is_empty());
    }
}
