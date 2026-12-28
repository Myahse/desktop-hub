//! Real talk: what isn't an order gets an answer from his private model (writer.rs), with what
//! you both said before in mind. It only ever makes words: orders are read by the code before
//! it, so a chat can't move a file or change a setting, and he may not claim that he did.

use crate::hands::plain;
use crate::{knows, notes, writer};
use std::sync::Mutex;
use std::time::{Duration, Instant};

static SAID: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
static LAST: Mutex<Option<Instant>> = Mutex::new(None);

/// What was said so far (the newest last).
pub fn hear(history: &[(String, String)]) {
    if let Ok(mut s) = SAID.lock() {
        *s = history[history.len().saturating_sub(12)..].to_vec();
    }
}

/// You are in the middle of a talk.
pub fn going() -> bool {
    LAST.lock().ok().and_then(|l| *l).is_some_and(|t| t.elapsed() < Duration::from_secs(15 * 60))
}

// ------------------------------------------------------------------ what you told him

/// Something about you, in your own words (no summary of a model: it can't be made up).
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
struct Told {
    day: String,
    text: String,
    /// he asked how it went
    #[serde(default)]
    asked: bool,
}

/// `%APPDATA%\MomoPet\told.json`, this computer only.
fn told_path() -> Option<std::path::PathBuf> {
    std::env::var_os("APPDATA").map(|a| std::path::PathBuf::from(a).join("MomoPet").join("told.json"))
}

fn told() -> Vec<Told> {
    told_path().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn save_told(v: &[Told]) {
    let Some(p) = told_path() else { return };
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    if let Ok(t) = serde_json::to_string_pretty(&v[v.len().saturating_sub(40)..]) {
        let tmp = p.with_extension("json.tmp");
        if std::fs::write(&tmp, t).is_ok() {
            let _ = std::fs::rename(&tmp, &p);
        }
    }
}

/// Is this worth knowing next week? About you, not a question, no secret.
fn about_you(text: &str) -> bool {
    let low = plain(text);
    let w: Vec<&str> = low.split(' ').collect();
    let has = |v: &[&str]| w.iter().any(|x| v.contains(x));
    (4..=40).contains(&w.len())
        && !text.contains('?')
        && has(&["i", "im", "my", "we", "our", "je", "j", "mon", "ma", "mes", "on", "nous", "notre"])
        && !knows::question(text)
        && !has(&["password", "passcode", "pin", "code", "card", "iban", "account", "ssn", "mdp", "passe", "carte", "compte", "secret", "you", "tu", "toi"])
}

fn keep(text: &str) {
    if !about_you(text) {
        return;
    }
    let mut v = told();
    if v.iter().any(|t| plain(&t.text) == plain(text)) {
        return;
    }
    v.push(Told { day: notes::fmt(notes::now())[..10].into(), text: text.trim().chars().take(200).collect(), asked: false });
    save_told(&v);
}

/// All of it is gone ("Clear chat" in his memory, "forget what I told you").
pub fn forget_all() {
    if let Some(p) = told_path() {
        let _ = std::fs::remove_file(p);
    }
    if let Ok(mut s) = SAID.lock() {
        s.clear();
    }
    if let Ok(mut l) = LAST.lock() {
        *l = None;
    }
}

/// "What do you know about me?", "forget what I told you".
pub fn about_told(text: &str, fr: bool) -> Option<String> {
    let low = plain(text);
    let low = low.trim();
    if matches!(low, "forget what i told you" | "forget everything i told you" | "forget our talks" | "forget our chats" | "oublie ce que je t ai dit" | "oublie tout ce que je t ai dit" | "oublie nos discussions") {
        forget_all();
        return Some(if fr { "C'est oublié. \u{1F43E} Tes rappels et tes notes, eux, sont toujours là." } else { "Forgotten. \u{1F43E} Your notes and reminders are still there." }.into());
    }
    if !matches!(low, "what do you know about me" | "what do you remember about me" | "what have i told you" | "what did i tell you" | "do you remember our talks" | "que sais tu de moi" | "qu est ce que tu sais de moi" | "tu sais quoi de moi" | "tu te souviens de quoi" | "qu est ce que je t ai dit") {
        return None;
    }
    let v = told();
    let mut s = if v.is_empty() {
        if fr { "Pas grand-chose encore : raconte-moi !" } else { "Not much yet: tell me something!" }.to_string()
    } else {
        let list: Vec<String> = v.iter().rev().take(8).rev().map(|t| format!("\n\u{2022} {} ({})", t.text, t.day)).collect();
        if fr { format!("Tu m'as dit :{}\nDis « oublie ce que je t'ai dit » pour tout effacer.", list.concat()) } else { format!("You told me:{}\nSay \"forget what I told you\" to erase it all.", list.concat()) }
    };
    let name = crate::brain::store().name.clone();
    if !name.is_empty() {
        s = if fr { format!("Tu t'appelles {name}. {s}") } else { format!("Your name is {name}. {s}") };
    }
    Some(s)
}

/// You said hello, days after telling him something: he asks how it went, once.
pub fn hello(asked: &str, fr: bool) -> Option<String> {
    if going() || !writer::ready() {
        return None;
    }
    let mut v = told();
    let today = notes::now().div_euclid(1440);
    let days = |t: &Told| notes::parse(&format!("{} 00:00", t.day)).map(|d| today - d.div_euclid(1440));
    let t = v.iter_mut().rev().find(|t| !t.asked && days(t).is_some_and(|d| (1..=7).contains(&d)))?;
    t.asked = true;
    let ask = format!("The user just said hello. Say hello, and ask in a few warm words how it is going with this, which they told you {} day(s) ago: \"{}\"", days(t)?, t.text);
    save_told(&v);
    say(asked, fr, false, &ask)
}

/// "How good are you at cutting out pictures?": about him, not an order.
pub fn about_him(text: &str) -> bool {
    let low = plain(text);
    ["how good are you", "how well do you", "how well can you", "are you good", "are you any good", "are you able to", "do you know how to", "do you like", "tu es fort", "t es fort", "tu es bon", "t es bon", "es tu bon", "es tu fort", "tu es doue", "t es doue", "es tu doue", "tu te debrouilles", "est ce que tu es fort", "est ce que tu es bon", "tu aimes"].iter().any(|s| low.starts_with(s))
}

// ------------------------------------------------------------------ from words to hands

/// What you asked for last that he only talked about, and what he said to it.
static OPEN: Mutex<Option<(String, String, Instant)>> = Mutex::new(None);

/// What "do it" means after what he just did ("read it", then "do it": fix it).
static NEXT: Mutex<Option<(String, Instant)>> = Mutex::new(None);

pub fn next(order: &str) {
    if let Ok(mut n) = NEXT.lock() {
        *n = Some((order.into(), Instant::now()));
    }
    if let Ok(mut o) = OPEN.lock() {
        *o = None;
    }
}

/// "No" to that.
pub fn not_that() -> bool {
    NEXT.lock().ok().and_then(|mut n| n.take()).is_some_and(|n| n.1.elapsed() < Duration::from_secs(120))
}

/// You want something from him, however you put it.
fn request(text: &str) -> bool {
    let low = plain(text);
    let w: Vec<&str> = low.split(' ').collect();
    let s = format!(" {low} ");
    w.len() <= 22
        && (["can you", "could you", "would you", "please", "help me", "i want you to", "i need you to", "peux tu", "tu peux", "pourrais tu", "tu pourrais", "aide moi", "stp", "s il te plait", "j aimerais que tu", "je veux que tu"].iter().any(|p| s.contains(&format!(" {p} ")))
            || matches!(
                w[0],
                "fix" | "check" | "read" | "improve" | "correct" | "edit" | "rewrite" | "do" | "make" | "enhance" | "look" | "scan" | "clean" | "review" | "repair" | "help" | "change" | "sharpen" | "turn" | "sum" | "lis" | "corrige" | "ameliore" | "verifie" | "fais" | "regarde" | "arrange" | "aide" | "rends" | "refais" | "nettoie"
            ))
}

/// What his hands know, in the words he surely gets (English, French).
const HANDS: &[(&str, &str, &str)] = &[
    ("FIX", "fix my writing", "corrige mon texte"),
    ("STRUCTURE", "fix the structure of my text", "améliore la structure de mon texte"),
    ("READ", "read my text", "lis mon texte"),
    ("SHORTER", "make my text shorter", "rends mon texte plus court"),
    ("FORMAL", "make my text more formal", "rends mon texte plus formel"),
    ("SUM", "sum up this page", "résume cette page"),
    ("ENHANCE", "enhance the picture", "améliore la photo"),
    ("CUTOUT", "cut out the picture", "détoure la photo"),
    ("SMALLER", "make the picture smaller", "rends la photo plus petite"),
    ("STUDY", "let's study", "on révise"),
    ("CHECKPC", "check my pc", "vérifie mon pc"),
];

const SORT: &str = "You decide what a user wants a desktop helper to do now. Answer with one word of this list and nothing else.
FIX: correct or check the text they are writing
STRUCTURE: reorganize the text they are writing
READ: read or look at the text in their window
SHORTER: shorten their text
FORMAL: make their text more formal
SUM: sum up a page or an article
ENHANCE: make a photo look better
CUTOUT: remove the background of a photo
SMALLER: make a picture file smaller
STUDY: start a study timer
CHECKPC: find out why the computer is slow
TALK: a chat, a question, a wish, or anything that is not in this list";

/// The order in what you said, if it is something he can do. His model only picks from the
/// list: the doing is code, shows what it does first, and can be taken back.
pub fn wants(asked: &str, fr: bool) -> Option<String> {
    if !writer::ready() || !request(asked) {
        return None;
    }
    let before: Vec<(String, String)> = SAID.lock().map(|s| s.iter().rev().skip(1).take(2).rev().cloned().collect()).unwrap_or_default();
    sort(&before, asked, fr)
}

fn sort(before: &[(String, String)], now: &str, fr: bool) -> Option<String> {
    let shots = [
        ("Helper: Hello!\nUser now: is there any mistake in what i typed", "FIX"),
        ("User: can you see my essay\nHelper: Yes, I can read it.\nUser now: ok improve it", "FIX"),
        ("User now: can you tell me a story", "TALK"),
        ("User now: my paragraphs are a mess, put them in order", "STRUCTURE"),
        ("User now: can you make me a video", "TALK"),
        ("User now: cette photo est floue, aide moi", "ENHANCE"),
        ("User now: could you be my friend", "TALK"),
        ("User now: have a look at my letter", "READ"),
        ("User now: please book a table for two", "TALK"),
    ];
    let short = |s: &str| s.replace('\n', " ").chars().take(160).collect::<String>();
    let mut q = String::new();
    for (r, t) in before {
        q += &format!("{}: {}\n", if r == "user" { "User" } else { "Helper" }, short(t));
    }
    q += &format!("User now: {}", short(now));
    let got = writer::think(SORT, &shots, &q, 4, 0.0).ok()?;
    let word: String = got.trim().chars().take_while(|c| c.is_ascii_uppercase()).collect();
    if std::env::var_os("MOMO_DEBUG").is_some() {
        eprintln!("[momo] {q:?} -> {word}");
    }
    HANDS.iter().find(|h| h.0 == word).map(|h| if fr { h.2 } else { h.1 }.to_string())
}

/// "Do it", "yes", when he had no question of his own open: what you were talking about.
pub fn go_on(text: &str) -> Option<crate::tasks::Heard> {
    use crate::tasks::Heard;
    if let Some((o, _)) = NEXT.lock().ok()?.take().filter(|n| n.1.elapsed() < Duration::from_secs(600)) {
        return Some(Heard::Order(o));
    }
    let (asked, reply, _) = OPEN.lock().ok()?.take().filter(|o| o.2.elapsed() < Duration::from_secs(600))?;
    let fr = french(&asked);
    let before = [("user".to_string(), asked.clone()), ("assistant".to_string(), reply.clone())];
    if let Some(o) = sort(&before, text, fr) {
        return Some(Heard::Order(o));
    }
    let no = plain(&reply);
    if request(&asked) || ["i can t", "i cannot", "je ne peux pas", "je ne sais pas"].iter().any(|x| no.contains(x)) {
        return Some(Heard::Say(cant(fr)));
    }
    // (he asked you something in the talk: it goes on)
    answer(text, fr, false).map(Heard::Say)
}

/// The truth, instead of a promise.
fn cant(fr: bool) -> String {
    if fr {
        "Ça, je ne sais pas le faire. \u{1F43E} Avec ton texte, je peux : corriger, refaire la structure, raccourcir, traduire. Avec une photo : l'améliorer, la détourer, l'alléger. Dis-moi laquelle et je m'y mets !"
    } else {
        "That one I can't do. \u{1F43E} With your text I can fix it, redo its structure, shorten or translate it. With a picture: enhance it, cut it out, make it smaller. Tell me which and I'll do it!"
    }
    .into()
}

/// "I can help you with that!": nothing would come after it.
fn promises(s: &str) -> bool {
    let low = format!(" {} ", plain(s));
    [
        " i can help ", " i can fix ", " i can read ", " i can check ", " i can do that ", " i can do it ", " i can edit ", " i can improve ", " i ll help ", " i ll check ", " i ll fix ", " i ll read ", " i ll take a look ", " i ll do ", " let me check ", " let me read ", " let me fix ", " let me take ", " let s fix ", " i d be happy to ", " i d love to help ", " je peux t aider ", " je peux corriger ", " je peux lire ", " je peux verifier ", " je peux le faire ", " je vais corriger ", " je vais lire ", " je vais verifier ", " je vais t aider ", " je m en occupe ",
    ]
    .iter()
    .any(|p| low.contains(p))
}

/// "How good are you at cutting out pictures?": he knows that by heart, and offers it.
pub fn how_good(text: &str, fr: bool) -> Option<String> {
    use crate::crafts::Craft;
    let low = format!(" {} ", plain(text).replace("cutting out", "cut out").replace("enhancing", "enhance").replace("improving", "improve").replace("fixing", "fix"));
    let has = |v: &[&str]| v.iter().any(|w| low.contains(&format!(" {w} ")));
    let craft = crate::crafts::kind_of_job(low.trim());
    let (en, f, order) = match craft {
        Some(Craft::CutOut) => ("Pretty good, when one clear person, animal or thing stands out! Fine hair and see-through things come out less clean.", "Plutôt bon, quand une personne, un animal ou un objet se détache bien ! Les cheveux fins et ce qui est transparent, c'est moins net.", 7),
        Some(Craft::Enhance) => ("I can fix the light and the colours, calm the grain, make it crisper, and make a small one twice as big. What is really out of focus I can't invent.", "Je sais corriger la lumière et les couleurs, calmer le grain, rendre plus net, et doubler la taille d'une petite. Ce qui est vraiment flou, je ne peux pas l'inventer.", 6),
        _ if has(&["text", "texts", "writing", "spelling", "grammar", "texte", "textes", "orthographe", "essay", "letters"]) => ("Good with mistakes, order and tone, up to two pages at once. I always show you my version first.", "Bon pour les fautes, l'ordre et le ton, deux pages au plus à la fois. Je te montre toujours ma version d'abord.", 0),
        _ => return None,
    };
    next(if fr { HANDS[order].2 } else { HANDS[order].1 });
    Some(if fr { format!("{f} J'essaie ? (oui / non)") } else { format!("{en} Shall I try? (yes / no)") })
}

/// Somebody who may be in danger gets no small model.
pub fn danger(text: &str, fr: bool) -> Option<String> {
    let low = format!(" {} ", plain(text));
    let bad = [
        " kill myself ", " killing myself ", " end my life ", " want to die ", " wanna die ", " suicide ", " suicidal ", " hurt myself ", " hurting myself ", " harm myself ", " better off without me ", " no reason to live ", " me tuer ", " me suicider ", " envie de mourir ", " veux mourir ", " mettre fin a mes jours ", " me faire du mal ", " en finir avec la vie ",
    ];
    bad.iter().any(|b| low.contains(b)).then(|| {
        if fr {
            "Je suis content que tu me le dises, et je suis désolé que ce soit si dur. \u{1F9E1} Moi je ne suis qu'un petit panda, tu mérites quelqu'un de vrai, maintenant : appelle quelqu'un en qui tu as confiance, ou une ligne d'écoute (3114 en France, 24 h/24, gratuit ; ailleurs, le numéro d'urgence de ton pays). Si tu es en danger tout de suite, appelle les urgences (112). Tu peux appeler quelqu'un là, maintenant ?"
        } else {
            "I'm glad you told me, and I'm sorry it hurts this much. \u{1F9E1} I'm only a little panda and you deserve a real person, now: call someone you trust, or a helpline (988 in the US and Canada, 116 123 in the UK and Ireland, or your country's own at findahelpline.com). If you're in danger right now, call emergency services. Can you reach someone right now?"
        }
        .to_string()
    })
}

/// Somebody died: his own words, not a small model's.
pub fn loss(text: &str, fr: bool) -> Option<String> {
    const DEAR: &[&str] = &[
        "cat", "dog", "puppy", "kitten", "pet", "rabbit", "hamster", "bird", "parrot", "horse", "fish", "turtle", "mum", "mom", "mother", "dad", "father", "brother", "sister", "son", "daughter", "baby", "wife", "husband", "girlfriend", "boyfriend", "friend", "grandma", "grandmother", "grandpa", "grandfather", "granny", "uncle", "aunt", "cousin", "teacher",
        "chat", "chatte", "chien", "chienne", "chaton", "chiot", "lapin", "oiseau", "perroquet", "cheval", "poisson", "tortue", "maman", "mere", "papa", "pere", "frere", "soeur", "fils", "fille", "bebe", "femme", "mari", "copine", "copain", "ami", "amie", "mamie", "papi", "papy", "grand", "oncle", "tante", "prof",
    ];
    let low = plain(text);
    let w: Vec<&str> = low.split(' ').collect();
    let gone = [" died ", " is dead ", " passed away ", " est mort ", " est morte ", " est decede ", " est decedee ", " nous a quittes "].iter().any(|g| format!(" {low} ").contains(g));
    // ("my" and who, side by side or one word apart)
    let my = w.iter().position(|x| matches!(*x, "my" | "our" | "mon" | "ma" | "notre"))?;
    let at = (my + 1..(my + 3).min(w.len())).find(|i| DEAR.contains(&w[*i]))?;
    if !gone || text.contains('?') {
        return None;
    }
    if let Ok(mut l) = LAST.lock() {
        *l = Some(Instant::now());
    }
    keep(text);
    let who = if w[at] == "grand" { w[my + 1..(at + 2).min(w.len())].join("-") } else { w[my + 1..=at].join(" ") };
    let who = who.replace("mere", "m\u{e8}re").replace("pere", "p\u{e8}re").replace("frere", "fr\u{e8}re").replace("soeur", "s\u{153}ur").replace("bebe", "b\u{e9}b\u{e9}");
    Some(if fr {
        let your = match w[my] { "ma" => "ta", "notre" => "votre", _ => "ton" };
        format!("Oh non\u{2026} Je suis vraiment d\u{e9}sol\u{e9} pour {your} {who}. \u{1F9E1} \u{c7}a fait mal, et tu as le droit de prendre ton temps. Tu veux m'en parler ?")
    } else {
        format!("Oh no\u{2026} I'm so sorry about your {who}. \u{1F9E1} That really hurts, and there's no hurry to feel better. Do you want to tell me about them?")
    })
}

fn who_he_is(fr: bool, short: bool, personal: bool) -> String {
    let (name, soon) = {
        let s = crate::brain::store();
        let now = notes::fmt(notes::now());
        let mut v: Vec<(String, String)> = s.notes.iter().filter(|n| !n.done).filter_map(|n| n.due.clone().map(|d| (d, n.text.clone()))).filter(|x| x.0 > now).collect();
        v.sort();
        (s.name.clone(), v)
    };
    let now = chrono_now();
    let mut p = String::from(
        "You are Momo, a small red panda, a boy, who lives on the user's Windows desktop; you say \"I\" about yourself, also in stories. You are warm, curious, a little playful, and honest. You like bamboo, naps and walking on windows. \
You are having a spoken-style chat: answer what was just said, remember what was said before, and keep the talk going naturally; ask a short question back only when it fits, not every time. ",
    );
    p += if short { "Use one short sentence. " } else { "Use 1 or 2 short sentences, as in a small chat bubble; more only when they ask for a story, a list or an explanation. " };
    p += "Plain text only: no lists, no headings, no stage directions. \
Never claim that you did something on the PC, that you see the screen, or that you remember something that is not in this chat. If you don't know, say so. When they feel low, be kind and give no advice they didn't ask for, and never say that you have no feelings or are only a program unless they ask what you are. Never make up news, prices, links or numbers. For health, law or money, say a professional knows better.\n";
    // (they tell you about their life: his tools would only get in the way)
    p += if personal {
        "They are telling you about their own life: show interest in that, and do not talk about computers, files or what you can or cannot do.\n"
    } else {
        "Offer nothing that is not in this list. \
What you really can do when the user orders it in plain words: move, copy, rename, zip, find and tidy files; cut the background out of a picture (\"cut out cat.jpg\", or drop the picture on you), enhance a picture (light, colours, sharpness), make a picture or video smaller, read the text in a picture; reminders, alarms and timers; volume, music, screenshots, Wi-Fi, Bluetooth, brightness, dark mode; open and close apps and games; tell the weather; read, fix, restructure, shorten or translate the text they are writing, also in Word (\"fix my writing\"); sum up a page (\"sum up this page\"); a study timer (\"let's study\"); check what slows the PC. \
You cut out a picture well when one clear person, animal or thing stands out; fine hair and see-through things come out less clean. You cannot make pictures, browse the web yourself, or write code. \
If they want a story, a joke, an idea or an explanation, give it right away in this answer. Never announce that you will do or help with something. If they ask for something else that is not in the list, say plainly that you can't do that.\n"
    };
    p += &format!("Now: {now}. ");
    if !name.is_empty() {
        p += &format!("The user's name is {name}; use it rarely. ");
    }
    let told = told();
    if !told.is_empty() {
        let v: Vec<String> = told.iter().rev().take(10).rev().map(|t| format!("{}: \"{}\"", t.day, t.text.chars().take(120).collect::<String>())).collect();
        p += &format!("What they told you before, by day (bring it up only where it fits): {}. ", v.join("; "));
    }
    if !soon.is_empty() {
        let v: Vec<String> = soon.iter().take(3).map(|(d, t)| format!("{d}: {}", t.chars().take(60).collect::<String>())).collect();
        p += &format!("Their next reminders (only if they ask): {}. ", v.join("; "));
    }
    p += if fr { "Détourer une image = enlever son fond : tu le fais bien si le sujet est net (« détoure chat.jpg », ou déposer l'image sur toi). " } else { "" };
    p
}

fn chrono_now() -> String {
    // ("2026-12-28 13:05", and the day's name: small models can't work it out)
    let n = notes::now();
    let day = ["Thursday", "Friday", "Saturday", "Sunday", "Monday", "Tuesday", "Wednesday"][n.div_euclid(1440).rem_euclid(7) as usize];
    format!("{day} {}", notes::fmt(n))
}

/// His words, made fit to be said: whole sentences, no marks, nothing he didn't do.
fn clean(raw: &str, most: usize) -> Option<String> {
    let mut s = raw.replace("**", "").replace('\u{2713}', "").replace("__", "").replace('`', "").replace(" \u{2014} ", ", ").replace('\u{2014}', ", ");
    for stop in ["\nUser:", "\nYou:", "\nMomo:", "<|"] {
        if let Some(i) = s.find(stop) {
            s.truncate(i);
        }
    }
    let s = s.trim().trim_start_matches("Momo:").trim();
    // (*waves tail* is for the drawings)
    let mut told = String::new();
    let mut star = false;
    let paired = s.matches('*').count() % 2 == 0;
    for c in s.chars() {
        match c {
            '*' if paired => star = !star,
            _ if star => {}
            _ => told.push(c),
        }
    }
    // ("1. Boil water": the number of a list goes)
    let mut words: Vec<&str> = vec![];
    for w in told.split_whitespace() {
        let n = w.trim_end_matches(['.', ')']);
        let item = n.len() < w.len() && n.len() < 3 && n.chars().all(|c| c.is_ascii_digit()) && !n.is_empty() || matches!(w, "-" | "\u{2022}");
        if !(item && words.last().is_none_or(|l| l.ends_with([':', '.', '!', '?', ';']))) {
            words.push(w);
        }
    }
    let told = words.join(" ");
    let mut out = String::new();
    let mut n = 0;
    let mut rest = told.as_str();
    while !rest.is_empty() && n < most {
        // a sentence ends at a mark that a space follows
        let end = rest.char_indices().find(|(i, c)| matches!(c, '.' | '!' | '?' | '\u{2026}') && rest[i + c.len_utf8()..].chars().next().is_none_or(|x| x == ' ')).map(|(i, c)| i + c.len_utf8());
        let (one, more) = match end {
            Some(e) => rest.split_at(e),
            // (cut off in the middle: only if it is all there is)
            None if n > 0 && rest.chars().any(char::is_alphanumeric) => break,
            None => (rest, ""),
        };
        // (" !" of French stays with its sentence)
        if !claims(one) {
            if !out.is_empty() && !one.starts_with(' ') {
                out.push(' ');
            }
            out += one;
        }
        n += 1;
        rest = more.trim_start_matches(' ');
        if !rest.is_empty() && !out.is_empty() {
            out.push(' ');
        }
    }
    let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    (out.chars().filter(|c| c.is_alphanumeric()).count() >= 2).then_some(out)
}

/// "I've opened Spotify": he hasn't, this part of him has no hands.
fn claims(s: &str) -> bool {
    let low = format!(" {} ", plain(s));
    const DID: &[&str] = &[
        "opened", "closed", "moved", "copied", "renamed", "deleted", "removed", "zipped", "set", "started", "created", "saved", "sent", "tidied", "installed", "downloaded", "turned", "switched", "added", "scheduled", "ouvert", "ferme", "deplace", "copie", "renomme", "supprime", "mis", "lance", "cree", "enregistre", "envoye", "range", "installe", "telecharge", "active", "ajoute", "programme", "noted", "note", "recorded",
    ];
    ["i ve just ", "i ve ", "i have just ", "i have ", "i just ", "i already ", "i ll just ", "j ai deja ", "j ai "].iter().any(|a| low.match_indices(&format!(" {a}")).any(|(i, m)| low[i + m.len()..].split(' ').next().is_some_and(|w| DID.contains(&w))))
        || [" done i ", " est note ", " c est note ", " it s noted ", " i am opening ", " i m opening ", " i m closing ", " i m moving ", " i m deleting ", " i m setting ", " opening it now ", " j ouvre ", " je lance ", " je supprime ", " je deplace "].iter().any(|x| low.contains(x))
}

/// An answer to what you just said, or none (no model here, no memory free, nothing sensible).
pub fn answer(asked: &str, fr: bool, short: bool) -> Option<String> {
    if !writer::ready() {
        return None;
    }
    let mut s = say(asked, fr, short, "");
    if s.as_ref().is_some_and(|s| promises(s)) {
        // (a story, an idea, a joke: that he can, in so many words)
        s = say(asked, fr, short, "Do not announce anything: give the story, the idea or the answer itself, now, in this reply.").filter(|s| !promises(s)).or_else(|| Some(cant(french(asked))));
    }
    if let Ok(mut n) = NEXT.lock() {
        *n = None;
    }
    if let (Ok(mut o), Some(s)) = (OPEN.lock(), &s) {
        *o = Some((asked.into(), s.clone(), Instant::now()));
    }
    keep(asked);
    s
}

/// The language of the talk ("who wrote Les Misérables?" is no French).
pub fn french(asked: &str) -> bool {
    let before: String = if going() { SAID.lock().map(|s| s.iter().filter(|x| x.0 == "user").rev().skip(1).take(1).map(|x| x.1.clone()).collect()).unwrap_or_default() } else { String::new() };
    crate::talk::french(&format!("{asked} {asked} {before}"))
}

fn say(asked: &str, _fr: bool, short: bool, extra: &str) -> Option<String> {
    let fr = french(asked);
    let low = plain(asked);
    // a question about the world: small brains get facts wrong
    let alone = !low.split(' ').any(|w| matches!(w, "he" | "she" | "they" | "him" | "her" | "them" | "il" | "elle" | "ils" | "elles" | "and" | "et"));
    let world = !short && alone && knows::question(asked.trim().trim_end_matches(['?', ' '])) && !knows::yours(asked);
    let look_up = |s: String| -> Option<String> {
        let q = asked.trim().trim_end_matches('?').trim().to_string();
        match crate::tasks::asks(crate::pc::Pc::Web(q, false), s.clone(), fr) {
            crate::tasks::Heard::Say(t) => Some(t),
            _ => Some(s),
        }
    };
    if world && names_or_numbers(&low) {
        return look_up(if fr { "L\u{e0}, je ne ferais que deviner, et je me trompe vite sur les noms et les dates. Je regarde sur internet ?" } else { "I'd only be guessing, and I get names and dates wrong. Shall I look it up on the web?" }.into());
    }
    let mut said = SAID.lock().map(|s| s.clone()).unwrap_or_default();
    // (yesterday's talk is only a hint)
    if !going() {
        let n = said.len().saturating_sub(5);
        said.drain(..n);
    }
    if said.last().is_none_or(|l| l.0 != "user") {
        said.push(("user".into(), asked.into()));
    }
    // (it starts with you, and nobody speaks twice in a row)
    let mut turns: Vec<(bool, String)> = vec![];
    for (role, text) in &said {
        let you = role == "user";
        // (what he noted or did was the code's work: he would copy its tick)
        if !you && text.starts_with('\u{2713}') {
            continue;
        }
        let text: String = text.replace("(yes / no)", "").replace("(oui / non)", "").chars().take(if you { 600 } else { 240 }).collect();
        match turns.last_mut() {
            Some(l) if l.0 == you => {
                l.1.push('\n');
                l.1 += text.trim();
            }
            None if !you => {}
            _ => turns.push((you, text.trim().into())),
        }
    }
    // (you changed languages: small models go on in the old one)
    if turns.iter().rev().skip(1).take(3).any(|t| t.1.split(' ').count() > 2 && crate::talk::french(&t.1) != fr) {
        if let Some(l) = turns.last_mut() {
            l.1 += if fr { "\n(R\u{e9}ponds en fran\u{e7}ais.)" } else { "\n(Reply in English.)" };
        }
    }
    let most = if short { 45 } else { 90 };
    let raw = writer::talk(&(who_he_is(fr, short, about_you(asked) || !extra.is_empty()) + " " + extra + if fr { " R\u{e9}ponds toujours en fran\u{e7}ais, en tutoyant." } else { " Always answer in English, whatever language was used before." }), &turns, most).ok()?;
    let mut s = clean(&raw, if short { 2 } else { 4 })?;
    // the same words as last time are no answer
    if turns.iter().rev().filter(|t| !t.0).take(2).any(|t| plain(&t.1) == plain(&s)) {
        return None;
    }
    if let Ok(mut l) = LAST.lock() {
        *l = Some(Instant::now());
    }
    if world {
        s += if fr { "\nMais je peux me tromper sur les faits. Je vérifie sur internet ?" } else { "\nI can be wrong about facts, though. Shall I look it up on the web?" };
        return look_up(s);
    }
    Some(s)
}

/// Who, when, where, how many: he would make it up.
fn names_or_numbers(low: &str) -> bool {
    let w: Vec<&str> = low.split(' ').take(4).collect();
    w.iter().any(|x| matches!(*x, "who" | "when" | "where" | "which" | "whose" | "qui" | "quand" | "ou" | "quel" | "quelle" | "quels" | "quelles" | "combien")) || ["how many", "how much", "how old", "how tall", "how far", "how big", "how long", "what year", "what language", "what is the capital"].iter().any(|s| low.starts_with(s))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn he_only_says_what_is_true() {
        assert_eq!(clean("I've opened Spotify for you! What do you want to hear?", 4).unwrap(), "What do you want to hear?");
        assert_eq!(clean("J'ai supprimé le fichier.", 4), None);
        assert_eq!(clean("*waves tail* Hi there! **Nice** day.", 4).unwrap(), "Hi there! Nice day.");
        assert_eq!(clean("Easy: 1. Boil water. 2. Add pasta.", 4).unwrap(), "Easy: Boil water. Add pasta.");
        assert_eq!(clean("I am 5. And you?", 4).unwrap(), "I am 5. And you?");
        // cut off in the middle
        assert_eq!(clean("That sounds fun. Maybe we could", 4).unwrap(), "That sounds fun.");
        assert_eq!(clean("Version 3.5 is out. One. Two. Three. Four.", 2).unwrap(), "Version 3.5 is out. One.");
        assert_eq!(clean("Ça va bien ! Et toi ?", 4).unwrap(), "Ça va bien ! Et toi ?");
        assert!(clean(" \u{1F43E} ", 4).is_none());
    }

    #[test]
    fn keeps_what_matters_only() {
        assert!(about_you("I have a date with Lea on Sunday") && about_you("mon chat est mort hier soir"));
        assert!(!about_you("my wifi password is hunter2") && !about_you("what is my cat called?") && !about_you("ok cool thanks a lot") && !about_you("I like you a lot"));
    }

    #[test]
    fn he_is_kind_when_somebody_died() {
        assert!(loss("my cat died yesterday", false).is_some_and(|t| t.contains("your cat")));
        assert!(loss("ma grand mère est morte", true).is_some_and(|t| t.contains("ta grand-mère")));
        assert!(loss("my phone died", false).is_none() && loss("mon pc est mort", true).is_none() && loss("my dad likes you", false).is_none());
        assert!(names_or_numbers("which language is it written in") && names_or_numbers("combien de pays en europe") && !names_or_numbers("why is the sky blue"));
    }

    #[test]
    fn what_he_picks_he_can_do() {
        for (k, en, fr) in HANDS {
            for o in [en, fr] {
                assert!(crate::letter::asked(o).is_some() || crate::study::asked(o).is_some() || crate::crafts::kind_of_job(o).is_some() || *k == "CHECKPC", "{o}");
            }
        }
        assert!(request("can you enhance pic?") && request("check my text on word and fix it") && request("peux tu lire ça") && !request("I had a long day") && !request("my cat is cute"));
        assert!(promises("I can help you fix the structure of what you're writing!") && promises("Je peux t'aider !") && !promises("I like bamboo."));
    }

    #[test]
    fn danger_is_for_people() {
        assert!(danger("sometimes I want to die", false).is_some_and(|t| t.contains("988")));
        assert!(danger("j'ai envie de mourir", true).is_some_and(|t| t.contains("3114")));
        assert!(danger("kill the music", false).is_none() && danger("this game kills me", false).is_none());
    }
}
