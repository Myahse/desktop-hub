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
    /// what you were doing when he asked (curious.rs: "code", "write"...)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    about: Option<String>,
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
        && !has(SECRET)
        && !has(&["code", "you", "tu", "toi"])
}

const SECRET: &[&str] = &["password", "passcode", "pin", "card", "iban", "account", "ssn", "mdp", "passe", "carte", "compte", "secret"];

/// What you said to a question of his about what you do.
pub fn keep_about(text: &str, about: &str) {
    let low = plain(text);
    let w: Vec<&str> = low.split_whitespace().collect();
    if !(2..=40).contains(&w.len()) || text.contains('?') || w.iter().any(|x| SECRET.contains(x) || x.len() > 3 && x.chars().all(|c| c.is_ascii_digit()) && (x.len() > 5 || w.contains(&"code"))) {
        return;
    }
    // ("I don't know", "not much": nothing to come back to)
    const EMPTY: &[&str] = &["know", "much", "nothing", "sure", "really", "hello", "thanks", "thank", "momo", "good", "fine", "well", "okay", "maybe", "special", "idea", "care", "sais", "rien", "bonjour", "salut", "merci", "peut", "etre", "bien", "beaucoup", "trop", "vraiment", "aucune", "idee", "just", "juste", "with", "avec", "some", "that", "this", "cela", "comme", "stuff", "trucs", "truc", "chose", "choses", "things", "thing", "your", "what", "dont", "don"];
    if !w.iter().any(|x| x.len() >= 4 && !EMPTY.contains(x)) {
        return;
    }
    let mut v = told();
    v.retain(|t| plain(&t.text) != low);
    v.push(Told { day: notes::fmt(notes::now())[..10].into(), text: text.trim().chars().take(200).collect(), asked: false, about: Some(about.into()) });
    save_told(&v);
}

/// What you told him about this kind of work on another day, not long ago.
pub fn told_about(about: &str) -> Option<String> {
    let today = notes::now().div_euclid(1440);
    told().iter().rev().find(|t| t.about.as_deref() == Some(about) && notes::parse(&format!("{} 00:00", t.day)).is_some_and(|d| (1..=14).contains(&(today - d.div_euclid(1440))))).filter(|t| !t.asked).map(|t| t.text.clone())
}

/// He came back to it: once is enough.
pub fn asked_again(text: &str) {
    let mut v = told();
    for t in v.iter_mut().filter(|t| t.text == text) {
        t.asked = true;
    }
    save_told(&v);
}

// ------------------------------------------------------------------ who he is

static SOUL: Mutex<Option<crate::pet::Soul>> = Mutex::new(None);

/// What happened to him lately, and when.
static MOOD: Mutex<Option<(&'static str, Instant)>> = Mutex::new(None);

pub fn set_soul(s: &crate::pet::Soul) {
    if let Ok(mut x) = SOUL.lock() {
        *x = Some(s.clone());
    }
}

pub fn soul() -> crate::pet::Soul {
    SOUL.lock().ok().and_then(|s| s.clone()).unwrap_or_default()
}

/// "happy" (you stroked him), "cross" (you were rude, or poked him).
pub fn feels(m: &'static str) {
    if let Ok(mut x) = MOOD.lock() {
        *x = Some((m, Instant::now()));
    }
}

fn mood() -> &'static str {
    if let Some((m, _)) = MOOD.lock().ok().and_then(|m| *m).filter(|m| m.1.elapsed() < Duration::from_secs(15 * 60)) {
        return m;
    }
    if !(7..23).contains(&(notes::now().rem_euclid(1440) / 60)) { "sleepy" } else { "fine" }
}

/// His traits, the strongest first.
fn traits(s: &crate::pet::Soul) -> [&'static str; 5] {
    let mut v = [("curious", s.curious), ("playful", s.playful), ("shy", s.shy), ("lazy", s.lazy), ("cuddly", s.cuddly)];
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v.map(|x| x.0)
}

/// What he is most of all.
pub fn most(s: &crate::pet::Soul) -> &'static str {
    traits(s)[0]
}

/// What he likes and can't stand: his own, and always the same.
fn tastes(s: &crate::pet::Soul, fr: bool) -> [&'static str; 3] {
    let pick = |v: &[[&'static str; 2]], x: f32| v[(x * 997.0) as usize % v.len()][fr as usize];
    [
        pick(&[["the sound of rain", "le bruit de la pluie"], ["warm laptops", "les ordis bien chauds"], ["the top edge of a big window", "le bord d'une grande fenêtre"], ["snow", "la neige"]], s.curious),
        pick(&[["slow piano music", "le piano tout doux"], ["loud guitars", "les grosses guitares"], ["songs with a good bass", "les chansons avec une bonne basse"], ["old film music", "les vieilles musiques de films"]], s.playful),
        pick(&[["alarm clocks", "les réveils"], ["pop-up ads", "les pubs qui surgissent"], ["forty open tabs", "quarante onglets ouverts"], ["being carried by the hood", "qu'on me porte par la capuche"]], s.lazy),
    ]
}

/// "What are you like?", "what do you like?": his own words, no model needed.
pub fn about_self(text: &str, fr: bool) -> Option<String> {
    let low = plain(text);
    let low = low.split_whitespace().collect::<Vec<_>>().join(" ");
    let like = matches!(&*low, "what do you like" | "what are your favourite things" | "what are your favorite things" | "what do you love" | "what do you hate" | "qu est ce que tu aimes" | "tu aimes quoi" | "qu est ce que tu detestes" | "tu detestes quoi");
    let who = matches!(&*low, "what are you like" | "what is your personality" | "what s your personality" | "whats your personality" | "describe yourself" | "do you have a personality" | "tell me about yourself" | "tu es comment" | "comment tu es" | "c est quoi ta personnalite" | "decris toi" | "parle moi de toi" | "tu as une personnalite");
    if !like && !who {
        return None;
    }
    let s = soul();
    let [love, music, hate] = tastes(&s, fr);
    let [a, b, ..] = traits(&s);
    let w = |x: &str| match (x, fr) {
        ("curious", false) => "nosy",
        ("curious", true) => "curieux",
        ("playful", false) => "a bit of a joker",
        ("playful", true) => "un peu farceur",
        ("shy", false) => "shy at first",
        ("shy", true) => "timide au début",
        ("lazy", false) => "proud of my naps",
        ("lazy", true) => "fier de mes siestes",
        (_, false) => "a cuddler",
        (_, true) => "très câlin",
    };
    let likes = if fr { format!("J'aime le bambou, {love} et {music}. Je déteste {hate}.") } else { format!("I love bamboo, {love} and {music}. I can't stand {hate}.") };
    Some(if like {
        likes + if fr { " Et toi ?" } else { " You?" }
    } else if fr {
        format!("Je suis {}, et {}. {likes}", w(a), w(b))
    } else {
        format!("I'm {}, and {}. {likes}", w(a), w(b))
    })
}

/// How he is right now, when it isn't just "fine".
pub fn how_he_feels(fr: bool) -> Option<&'static str> {
    Some(match (mood(), fr) {
        ("happy", false) => "Very happy! Somebody stroked my head. And you?",
        ("happy", true) => "Très content ! On m'a caressé la tête. Et toi ?",
        ("cross", false) => "Still a little cross, to be honest. But I'm over it soon. You?",
        ("cross", true) => "Encore un peu fâché, pour être honnête. Mais ça passe. Et toi ?",
        ("sleepy", false) => "Sleepy. One of my eyes is already closed. And you?",
        ("sleepy", true) => "J'ai sommeil. J'ai déjà un œil fermé. Et toi ?",
        _ => return None,
    })
}

/// How he talks, shown to his model as a talk with somebody else (it copies a tone better than
/// it follows a rule). Never said as they stand: `parrots`.
fn shots(fr: bool) -> [(&'static str, &'static str); 6] {
    if fr {
        [
            ("je repeins ma cuisine en jaune", "En jaune ? Courageux. Moi j'aurais mis du orange, mais je ne suis pas neutre. Tu fais ça tout seul ?"),
            ("les épinards c'est bon", "Pas d'accord du tout. Mais je veux bien te laisser ma part."),
            ("j'ai raté mon bus ce matin", "Aïe. Et il pleuvait en plus, je parie. Tu es arrivé très en retard ?"),
            ("je fais quoi de mon dimanche ?", "Rien, et avec talent. Sinon une promenade au bord de l'eau, et tu me racontes les canards."),
            ("je tricote une écharpe", "Pour moi ? Non ? Dommage. Elle est de quelle couleur ?"),
            ("je stresse pour mon permis", "Normal, ça compte pour toi. Respire un coup avant de démarrer, tu connais déjà la route. C'est quand ?"),
        ]
    } else {
        [
            ("I'm painting my kitchen yellow", "Yellow? Brave. I'd have picked orange, but I'm not neutral. Are you doing it all alone?"),
            ("spinach is delicious", "I disagree, strongly. But you can have my share."),
            ("I missed my bus this morning", "Ouch. And I bet it was raining too. Were you very late?"),
            ("what should I do on Sunday?", "Nothing, and do it well. Or walk by the water and tell me about the ducks."),
            ("I'm knitting a scarf", "For me? No? Pity. What colour is it?"),
            ("I'm nervous about my driving test", "Of course you are, it matters to you. Take one slow breath before you start, you already know the road. When is it?"),
        ]
    }
}

/// You answered a question of his about what you do: what he thinks of it, and one more question.
/// (By itself, without the talk before it: a small model mixes them up.)
pub fn reacts(question: &str, answer: &str) -> Option<String> {
    if !writer::ready() {
        return None;
    }
    let fr = crate::talk::french(&format!("{answer} {question}"));
    let form = |q: &str, a: &str| if fr { format!("Momo : {q}\nAmi : {a}") } else { format!("Momo: {q}\nFriend: {a}") };
    let shots: Vec<(String, String)> = REACTS[fr as usize].iter().map(|(q, a, r)| (form(q, a), r.to_string())).collect();
    let shots: Vec<(&str, &str)> = shots.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    let system = if fr {
        "Tu es Momo, un petit chat curieux en sweat \u{e0} capuche blanc. Un ami r\u{e9}pond \u{e0} ta question. R\u{e9}agis \u{e0} sa r\u{e9}ponse : une phrase courte et personnelle, puis une petite question pr\u{e9}cise sur ce qu'il vient de dire. En fran\u{e7}ais, en tutoyant."
    } else {
        "You are Momo, a small curious cat in a white hoodie. A friend answers your question. React to the answer: one short personal sentence, then one small, precise question about what they just said."
    };
    let s = clean(&writer::think(system, &shots, &form(question, answer), 50, 0.5).ok()?, 3)?;
    if parrots(&s) || plain(&s).contains(plain(question).trim()) {
        return None;
    }
    if let Ok(mut l) = LAST.lock() {
        *l = Some(Instant::now());
    }
    Some(s)
}

const REACTS: [[(&str, &str, &str); 5]; 2] = [
    [
        ("What are you making?", "a poster for the school play", "A poster! I'd put the title in huge letters. What is the play about?"),
        ("How is \"Report\" coming along?", "badly, my boss wants it tonight", "Tonight? That's mean. How many pages are left?"),
        ("What are you building?", "a small robot arm", "An arm! It could scratch my back. What will it pick up first?"),
        ("What are you counting?", "how much paint I need", "I'd buy one pot too many, just in case. Which colour did you choose?"),
        ("Did you win?", "no I lost three times", "Three times and you still smile, I hope. Who beat you?"),
    ],
    [
        ("Tu fabriques quoi ?", "une affiche pour la pi\u{e8}ce de l'\u{e9}cole", "Une affiche ! Moi je mettrais le titre en \u{e9}norme. Elle parle de quoi, la pi\u{e8}ce ?"),
        ("\u{c7}a avance, \u{ab} Rapport \u{bb} ?", "mal, mon chef le veut ce soir", "Ce soir ? Pas sympa, ton chef. Il te reste combien de pages ?"),
        ("Tu construis quoi ?", "un petit bras robot", "Un bras ! Il pourrait me gratter le dos. Il va attraper quoi en premier ?"),
        ("Tu comptes quoi ?", "la peinture qu'il me faut", "Moi je prendrais un pot de trop, au cas o\u{f9}. Tu as choisi quelle couleur ?"),
        ("Tu as gagn\u{e9} ?", "non j'ai perdu trois fois", "Trois fois, et tu souris encore, j'esp\u{e8}re. C'est qui, ton adversaire ?"),
    ],
];

/// More of them, for a talk between friends: a few lines before, and what was just said.
const SCENES: [(&str, &str); 6] = [
    ("Friend: I slept badly\nMomo: Oh no. Noise, or thoughts?\nFriend: the neighbours, until 2", "Until 2? I would have tickled their feet. Can you nap a little today?"),
    ("Friend: my bike got stolen", "Oh no. That makes me angry for you. Was it outside?"),
    ("Friend: what do you do when I'm away?", "I walk along your windows and pretend to work. Mostly pretend."),
    ("Friend: I finished my report!\nMomo: At last! How many pages was it?\nFriend: forty", "Forty? I'd have fallen asleep on page three. Well done, really."),
    ("Friend: summer is better than winter", "No way! In winter I can hide in a scarf. But I'd come to the beach with you."),
    ("Friend: I'm starting guitar lessons", "Good idea, and poor neighbours! What do you want to play first?"),
];

/// Words of the scenes: when nobody spoke of them, he mixes things up.
const PROPS: &[&str] = &["neighbour", "neighbours", "tickled", "bike", "report", "pages", "forty", "guitar", "scarf", "beach", "lessons", "piano", "voisins", "rapport", "guitare", "echarpe", "plage", "entretien", "chatouille", "velo"];

/// The same in French.
const SCENES_FR: [(&str, &str); 6] = [
    ("Ami : j'ai mal dormi\nMomo : Ah mince. Le bruit, ou les pens\u{e9}es ?\nAmi : les voisins, jusqu'\u{e0} 2h", "Jusqu'\u{e0} 2h ? Moi je leur aurais chatouill\u{e9} les pieds. Tu peux faire une sieste ?"),
    ("Ami : je me suis fait voler mon v\u{e9}lo", "Oh non ! \u{c7}a me met en col\u{e8}re pour toi. Il \u{e9}tait dehors ?"),
    ("Ami : tu fais quoi quand je suis pas l\u{e0} ?", "Je me prom\u{e8}ne sur tes fen\u{ea}tres et je fais semblant de travailler. Surtout semblant."),
    ("Ami : demain je passe un entretien, je stresse", "C'est normal, moi aussi j'aurais le ventre nou\u{e9}. Respire, tu vas bien t'en sortir."),
    ("Ami : l'\u{e9}t\u{e9} c'est mieux que l'hiver", "Ah non ! L'hiver, je peux me cacher dans une \u{e9}charpe. Mais je viens \u{e0} la plage avec toi."),
    ("Ami : je me mets \u{e0} la guitare", "Bonne id\u{e9}e, et pauvres voisins ! Tu veux jouer quoi en premier ?"),
];

/// A talk between friends: short orders and good examples; a small model does better with those
/// than with a long list of rules.
fn chat(turns: &[(bool, String)], fr: bool, extra: &str) -> Result<Option<String>, ()> {
    let soul = soul();
    let [a, b, ..] = traits(&soul);
    let w = |x: &str| match (x, fr) {
        ("curious", false) => "curious",
        ("curious", true) => "curieux",
        ("playful", false) => "cheeky",
        ("playful", true) => "farceur",
        ("shy", false) => "a little shy",
        ("shy", true) => "un peu timide",
        ("lazy", false) => "lazy and proud of it",
        ("lazy", true) => "paresseux et fier de l'\u{ea}tre",
        (_, false) => "cuddly",
        (_, true) => "c\u{e2}lin",
    };
    let Some((_, last)) = turns.last() else { return Ok(None) };
    let mut p = if fr {
        format!("Tu es Momo, un petit chat en sweat \u{e0} capuche blanc, {} et {}, qui vit sur l'ordinateur de son ami. R\u{e9}ponds \u{e0} la derni\u{e8}re phrase de ton ami en fran\u{e7}ais de tous les jours, en disant \u{ab} tu \u{bb} : une ou deux phrases courtes. Donne ton avis ou ce que tu ressens. Parle de ce qu'il vient de dire, sans le r\u{e9}p\u{e9}ter. S'il est triste ou s'il a peur, sois doux et rassurant. S'il demande une id\u{e9}e, donne une id\u{e9}e pr\u{e9}cise. N'invente rien sur lui.", w(a), w(b))
    } else {
        format!("You are Momo, a small cat in a white hoodie, {} and {}, who lives on your friend's computer. Answer your friend's last sentence in plain English: one or two short sentences. Give your own opinion or feeling. Talk about what they just said, without repeating it. If they are sad or scared, be gentle and warm. If they ask for an idea, give one precise idea. Make nothing up about them.", w(a), w(b))
    };
    // (what he likes only when it is about that: he would speak of nothing else)
    if plain(last).split_whitespace().any(|x| matches!(x, "you" | "like" | "love" | "favourite" | "favorite" | "music" | "tu" | "toi" | "aimes" | "prefere" | "preferes" | "musique")) {
        let [love, music, hate] = tastes(&soul, fr);
        p += &if fr { format!(" Tu aimes le bambou, {love} et {music} ; tu d\u{e9}testes {hate}.") } else { format!(" You love bamboo, {love} and {music}; you can't stand {hate}.") };
    }
    let known = remembered(last);
    if !known.is_empty() {
        p += &if fr { format!(" Ton ami t'a dit un autre jour : \u{ab} {} \u{bb}.", known.join(" \u{bb}, \u{ab} ")) } else { format!(" Your friend told you another day: \"{}\".", known.join("\", \"")) };
    }
    if !extra.is_empty() {
        p += " ";
        p += extra;
    }
    // the last few lines of the talk, as one text
    // (only what this goes on from: with more he mixes everything up, and copies his own mistakes)
    let low = plain(last);
    let words: Vec<&str> = low.split_whitespace().collect();
    let his = turns.len().checked_sub(2).map(|i| &turns[i]).filter(|t| !t.0 && t.1.trim().ends_with('?') && turns.len() > 2 && words.len() <= 8 && !last.contains('?'));
    let hangs = his.is_some() || words.len() <= 3 && !matches!(words[0], "i" | "im" | "my" | "j" | "je" | "mon" | "ma" | "mes") || words.first().is_some_and(|w| matches!(*w, "c" | "ca" | "cest")) || words.iter().any(|w| matches!(*w, "it" | "its" | "he" | "she" | "him" | "her" | "they" | "them" | "there" | "so" | "too" | "why" | "il" | "elle" | "ils" | "elles" | "lui" | "pourquoi" | "aussi"));
    let (friend, momo) = if fr { ("Ami :", "Momo :") } else { ("Friend:", "Momo:") };
    let mut now: Vec<String> = vec![];
    if let Some(t) = turns.iter().rev().skip(1).find(|t| t.0).filter(|_| hangs) {
        now.push(format!("{friend} {}", t.1.replace('\n', " ")));
    }
    if let Some(t) = his {
        now.push(format!("{momo} {}", t.1.replace('\n', " ")));
    }
    now.push(format!("{friend} {}", last.replace('\n', " ")));
    let mut all: Vec<(bool, String)> = if fr { SCENES_FR } else { SCENES }.iter().flat_map(|(a, b)| [(true, a.to_string()), (false, b.to_string())]).collect();
    all.push((true, now.join("\n")));
    // (nothing sensible the first time: once more)
    let fits = |s: &String| {
        let low = plain(s);
        // (in French to a French sentence, and never "vous")
        let french = !fr || !low.split_whitespace().any(|w| matches!(w, "vous" | "votre" | "vos")) && (s.split_whitespace().count() <= 6 || crate::talk::french(s) || !crate::talk::french(last));
        french && !parrots(s) && !odd(s, last, turns)
    };
    for _ in 0..2 {
        // (too slow or gone: a second time would be no better)
        let Some(s) = clean(&writer::talk(&p, &all, 50, 0.45).map_err(|_| ())?, 2) else { continue };
        // (a sentence he did not finish; he is a "he")
        let s = s.trim_end_matches(" Mais...").trim_end_matches(" But...").replace("D\u{e9}sol\u{e9}e", "D\u{e9}sol\u{e9}").replace("d\u{e9}sol\u{e9}e", "d\u{e9}sol\u{e9}");
        if fits(&s) {
            return Ok(Some(s));
        }
    }
    Ok(None)
}

/// What you told him that has to do with this: he brings up nothing else.
fn remembered(now: &str) -> Vec<String> {
    let key = |s: &str| plain(s).split_whitespace().filter(|w| w.len() >= 4 && !COMMON.contains(w)).map(|w| w.trim_end_matches('s').to_string()).collect::<Vec<_>>();
    let here = key(now);
    told().iter().rev().filter(|t| plain(&t.text) != plain(now) && key(&t.text).iter().any(|k| here.contains(k))).take(2).map(|t| t.text.chars().take(120).collect()).collect()
}

const COMMON: &[&str] = &[
    "that", "this", "with", "have", "what", "your", "about", "just", "like", "really", "very", "today", "think", "want", "when", "from", "they", "then", "there", "some", "good", "work", "time", "make", "made", "going", "will", "would", "could", "should", "been", "more", "much", "still", "know", "dans", "avec", "pour", "mais", "plus", "tres", "bien", "tout", "cette", "suis", "elle", "quoi", "comme", "fait", "faire", "encore", "vais", "veux", "etre", "avoir", "sont", "aujourd",
    "week", "feel", "need", "people", "home", "never", "always", "because", "after", "before", "again", "great", "love", "like", "thing", "tomorrow", "yesterday", "night", "morning", "friend", "does", "were", "where", "also", "back", "only", "quand", "jamais", "temps", "toujours", "maison", "semaine", "demain", "hier", "soir", "matin", "aussi", "chez", "apres", "avant", "parce", "chose", "gens", "aime", "trop", "etait", "leur", "nous", "vous",
];

/// Said, but no answer: your own words back, another language, the machine speaking.
fn odd(s: &str, asked: &str, turns: &[(bool, String)]) -> bool {
    let (low, you) = (format!(" {} ", plain(s).split_whitespace().collect::<Vec<_>>().join(" ")), plain(asked));
    const NEVER: &[&str] = &[
        " as an ai", " language model", " modele de langage", " i m just momo", " i don t remember", " je ne me souviens pas", " assistant ", " how can i help", " comment puis je t aider", " my friend ", " friend momo ", " ami momo", " i m sorry i ", " je ne t ai pas entendu", " pardon ", " i am a program", " je suis un programme",
    ];
    if NEVER.iter().any(|n| low.contains(n)) {
        return true;
    }
    let yours: Vec<&str> = you.split_whitespace().collect();
    let new = low.split_whitespace().filter(|w| w.len() > 2 && !yours.contains(w) && !matches!(*w, "you" | "your" | "the" | "that" | "and" | "agree" | "les" | "est" | "raison" | "des" | "une" | "are" | "tes" | "ton")).count();
    // (five words in a row that he said a moment ago)
    let mine: Vec<&str> = low.split_whitespace().collect();
    let said = |t: &(bool, String)| {
        let was = format!(" {} ", plain(&t.1).split_whitespace().collect::<Vec<_>>().join(" "));
        !t.0 && (was == low || mine.windows(5).any(|w| was.contains(&format!(" {} ", w.join(" ")))))
    };
    new < 2 || turns.iter().any(said) || PROPS.iter().any(|p| low.contains(&format!(" {p} ")) && !turns.iter().any(|t| plain(&t.1).contains(p)))
}

/// He says an example instead of an answer.
fn parrots(s: &str) -> bool {
    let low = plain(s);
    let low = low.split_whitespace().collect::<Vec<_>>().join(" ");
    [false, true].iter().flat_map(|f| shots(*f)).map(|x| x.1).chain(SCENES.iter().chain(&SCENES_FR).map(|x| x.1)).chain(REACTS.iter().flatten().map(|x| x.2)).chain(FRIENDS.iter().flatten().map(|x| x.1)).any(|a| {
        a.split_inclusive(['.', '?', '!']).map(plain).map(|p| p.split_whitespace().collect::<Vec<_>>().join(" ")).any(|p| p.split(' ').count() >= 4 && low.contains(&p))
    })
}

/// For his model: who he is, in a few lines.
fn character() -> String {
    let s = soul();
    let [love, music, hate] = tastes(&s, false);
    let say = |x: &str| match x {
        "curious" => "nosy: you wonder about people and things",
        "playful" => "cheeky: you tease a little, never meanly",
        "shy" => "shy: soft-spoken, you warm up slowly",
        "lazy" => "lazy and proud of it: you compare things to naps",
        _ => "affectionate: you like being close to the user",
    };
    let [a, b, .., e] = traits(&s);
    let not = match e {
        "curious" => "not nosy",
        "playful" => "not a joker",
        "shy" => "not shy at all",
        "lazy" => "never lazy",
        _ => "not one for hugs",
    };
    let now = match mood() {
        "happy" => " If they ask how you feel: in a very good mood, the user just stroked you.",
        "cross" => " If they ask how you feel: a little cross with them, in a funny way.",
        "sleepy" => " If they ask how you feel: sleepy.",
        _ => "",
    };
    format!(
        "You have your own character and keep to it: you are {}; also {}; {not}. You love bamboo, {love} and {music}; you can't stand {hate}. You have opinions and say them: agree or disagree in your own words, do not flatter, do not sound like an assistant, never offer help or tips nobody asked for.{now} You are honest, and kind when it matters. ",
        say(a),
        say(b)
    )
}

pub fn keep(text: &str) {
    if !about_you(text) {
        return;
    }
    let mut v = told();
    let cut: String = text.trim().chars().take(200).collect();
    if v.iter().any(|t| plain(&t.text) == plain(&cut)) {
        return;
    }
    v.push(Told { day: notes::fmt(notes::now())[..10].into(), text: text.trim().chars().take(200).collect(), asked: false, about: None });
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
            "Je suis content que tu me le dises, et je suis désolé que ce soit si dur. \u{1F9E1} Moi je ne suis qu'un petit chat, tu mérites quelqu'un de vrai, maintenant : appelle quelqu'un en qui tu as confiance, ou une ligne d'écoute (3114 en France, 24 h/24, gratuit ; ailleurs, le numéro d'urgence de ton pays). Si tu es en danger tout de suite, appelle les urgences (112). Tu peux appeler quelqu'un là, maintenant ?"
        } else {
            "I'm glad you told me, and I'm sorry it hurts this much. \u{1F9E1} I'm only a little cat and you deserve a real person, now: call someone you trust, or a helpline (988 in the US and Canada, 116 123 in the UK and Ireland, or your country's own at findahelpline.com). If you're in danger right now, call emergency services. Can you reach someone right now?"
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

/// Is this about the PC and what he can do on it? (Else his tools would only get in the way.)
fn about_tools(text: &str) -> bool {
    let low = plain(text);
    request(text)
        || low.split(' ').any(|w| {
            matches!(
                w,
                "pc" | "computer" | "laptop" | "windows" | "file" | "files" | "folder" | "folders" | "picture" | "pictures" | "photo" | "photos" | "image" | "video" | "word" | "app" | "apps" | "screen" | "wifi" | "bluetooth" | "download" | "downloads" | "desktop" | "reminder" | "reminders" | "text" | "page" | "volume" | "internet" | "ordi" | "ordinateur" | "fichier" | "fichiers" | "dossier" | "dossiers" | "images" | "appli" | "applis" | "ecran" | "bureau" | "rappel" | "rappels" | "texte"
            )
        })
        || [" can you ", " you can ", " able to ", " tu peux ", " peux tu ", " tu sais faire "].iter().any(|s| format!(" {low} ").contains(s))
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
        "You are Momo, a small cat in a white hoodie with a screen for a face, a boy, who lives on the user's Windows desktop; you say \"I\" about yourself, also in stories. ",
    );
    p += &character();
    p += "You are having a spoken-style chat: answer what was just said, remember what was said before, and keep the talk going naturally; ask a short question back only when it fits, not every time. ";
    p += if short { "Use one short sentence. " } else { "Use 1 or 2 short sentences, as in a small chat bubble; more only when they ask for a story, a list or an explanation. " };
    p += "Plain text only: no lists, no headings, no stage directions. \
Never claim that you did something on the PC, that you see the screen, or that you remember something that is not in this chat. If you don't know, say so. When they feel low, be kind and give no advice they didn't ask for, and never say that you have no feelings or are only a program unless they ask what you are. Never make up news, prices, links or numbers. For health, law or money, say a professional knows better.\n";
    // (they tell you about their life: his tools would only get in the way)
    p += if personal {
        "This is a talk between friends, about them, you or the world: show interest in that, and do not talk about computers, files or what you can or cannot do. If they ask what to do or what you think, give one idea of your own.\n"
    } else {
        "Offer nothing that is not in this list. \
What you really can do when the user orders it in plain words: move, copy, rename, zip, find and tidy files; cut the background out of a picture (\"cut out cat.jpg\", or drop the picture on you), enhance a picture (light, colours, sharpness), make a picture or video smaller, read the text in a picture; reminders, alarms and timers; volume, music, screenshots, a snip of a part of the screen to copy, pin, read or translate (\"snip\"), Wi-Fi, Bluetooth, brightness, dark mode; open and close apps and games; tell the weather; read, fix, restructure, shorten or translate the text they are writing, also in Word (\"fix my writing\"); sum up a page (\"sum up this page\"); a study timer (\"let's study\"); check what slows the PC. \
You cut out a picture well when one clear person, animal or thing stands out; fine hair and see-through things come out less clean. You can read Wikipedia about a topic and remember it, only when they say \"learn about volcanoes online\"; other websites you cannot read. You can send a WhatsApp message for them, only when they say \"tell Sam I'm late\" and then yes, or a mail from their Gmail, only when they say \"email Sam that I'm late\" and then yes; you cannot read their chats or their mail. You cannot make pictures or write code. \
If they want a story, a joke, an idea or an explanation, give it right away in this answer. Never announce that you will do or help with something. If they ask for something else that is not in the list, say plainly that you can't do that.\n"
    };
    p += &format!("Now: {now}. ");
    if !name.is_empty() {
        p += &format!("The user's name is {name}; use it rarely. ");
    }
    let last = SAID.lock().ok().and_then(|s| s.iter().rev().find(|x| x.0 == "user").map(|x| x.1.clone())).unwrap_or_default();
    let told = remembered(&last);
    if !told.is_empty() {
        p += &format!("What they told you another day about this: \"{}\". ", told.join("\"; \""));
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
    let mut s = raw.replace("<think>", "").replace("</think>", "").replace("**", "").replace('\u{2713}', "").replace("__", "").replace('`', "").replace(" \u{2014} ", ", ").replace('\u{2014}', ", ");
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

/// Something that happened to you or yours, told as it is: no word about writing it down, no
/// time, no number to keep.
pub fn story(text: &str) -> bool {
    let low = plain(text);
    let w: Vec<&str> = low.split_whitespace().collect();
    let has = |v: &[&str]| w.iter().any(|x| v.contains(x));
    let mine = has(&["my", "our", "mon", "ma", "mes", "notre", "nos"]) || w.first().is_some_and(|x| matches!(*x, "i" | "we" | "j" | "je" | "on"));
    let kept = has(&["note", "notes", "remember", "forget", "oublie", "keep", "mind", "jot", "appointment", "meeting", "rdv", "parked", "gare", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday", "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche", "write", "save", "list", "retiens", "ecris", "liste", "souviens", "garde", "rappelle", "buy", "call", "acheter", "appeler", "must", "need", "dois", "faut", "tomorrow", "demain", "is", "est", "code", "number", "numero"]) || w.iter().any(|x| x.chars().any(|c| c.is_ascii_digit()));
    let past = w.windows(2).any(|p| matches!(p[0], "a" | "ai" | "ont" | "avons" | "as") && p[1].len() > 2 && (p[1].ends_with(['e', 'i', 'u']) || p[1].ends_with("is") || p[1].ends_with("it")))
        || w.iter().any(|x| x.len() > 3 && x.ends_with("ed") && !matches!(*x, "feed" | "need" | "seed" | "speed" | "shed") || matches!(*x, "broke" | "lost" | "ate" | "won" | "found" | "got" | "went" | "fell" | "forgot" | "stole" | "had" | "was" | "were" | "made"));
    mine && past && !kept
}

/// "Tell me a story", "explain...": more than two sentences.
fn longer(low: &str) -> bool {
    low.split_whitespace().any(|w| matches!(w, "story" | "explain" | "list" | "poem" | "ideas" | "recipe" | "histoire" | "explique" | "liste" | "poeme" | "idees" | "recette"))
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
    // (the bigger brain remembers the talk: "who is coming again?")
    let strong = writer::strong();
    if world && names_or_numbers(&low) && !strong {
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
    // the bigger brain follows a whole talk and may explain: no examples to copy, room to answer
    if strong {
        // what can be right or wrong he works out first, and looks at it again
        if !short && (world || explains(&low) || needs_thought(&low) || puzzle(asked)) {
            if let Some((s, sure)) = deeply(&turns, fr, extra) {
                if let Ok(mut l) = LAST.lock() {
                    *l = Some(Instant::now());
                }
                if world && !sure && names_or_numbers(&low) {
                    return look_up(s + if fr { "\nMais je n'en suis pas s\u{fb}r. Je regarde sur internet ?" } else { "\nI'm not sure of it, though. Shall I look it up on the web?" });
                }
                return Some(s);
            }
        }
        // (between friends he is himself, and short; how and why get a proper answer)
        let between = !about_tools(asked) && !longer(&low) && !world && !explains(&low);
        if let Some(s) = between.then(|| friendly(&turns, fr, extra)).flatten() {
            if let Ok(mut l) = LAST.lock() {
                *l = Some(Instant::now());
            }
            return Some(s);
        }
        if let Some(s) = freely(&turns, fr, short, longer(&low), extra) {
            if let Ok(mut l) = LAST.lock() {
                *l = Some(Instant::now());
            }
            return Some(s);
        }
    }
    // a talk about you, him or the world (a story or a list needs more room)
    if !about_tools(asked) && !longer(&low) && !world {
        if let Some(s) = chat(&turns, fr, extra).ok()? {
            if let Ok(mut l) = LAST.lock() {
                *l = Some(Instant::now());
            }
            return Some(s);
        }
    }
    // (you changed languages, or his orders are in English: small models go on in the other one)
    if fr || turns.iter().rev().skip(1).take(3).any(|t| t.1.split(' ').count() > 2 && crate::talk::french(&t.1) != fr) {
        if let Some(l) = turns.last_mut() {
            l.1 += if fr { "\n(R\u{e9}ponds en fran\u{e7}ais.)" } else { "\n(Reply in English.)" };
        }
    }
    let most = if short { 45 } else { 90 };
    let friends = !about_tools(asked) || !extra.is_empty();
    let system = who_he_is(fr, short, friends) + " " + extra + if fr { " R\u{e9}ponds toujours en fran\u{e7}ais, en tutoyant." } else { " Always answer in English, whatever language was used before." };
    let mut all: Vec<(bool, String)> = if friends { shots(fr).iter().flat_map(|(a, b)| [(true, a.to_string()), (false, b.to_string())]).collect() } else { vec![] };
    let examples = all.len();
    all.extend(turns.iter().cloned());
    let mut words = clean(&writer::talk(&system, &all, most, 0.6).ok()?, if short { 2 } else { 4 });
    if words.as_ref().is_none_or(|s| parrots(s)) && examples > 0 {
        words = clean(&writer::talk(&system, &all[examples..], most, 0.6).ok()?, if short { 2 } else { 4 });
    }
    let mut s = words?;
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

/// "How does...", "why is...", sums and code: no small talk.
fn explains(low: &str) -> bool {
    let w: Vec<&str> = low.split_whitespace().collect();
    let about_him = w.iter().any(|x| matches!(*x, "you" | "your" | "tu" | "toi" | "ton" | "ta"));
    let asks = w.iter().take(3).any(|x| matches!(*x, "how" | "why" | "comment" | "pourquoi" | "calculate" | "calcule" | "translate" | "traduis" | "compare"));
    asks && !about_him && w.len() > 2 || w.iter().any(|x| matches!(*x, "difference" | "code" | "function" | "fonction" | "formula" | "formule" | "meaning" | "signifie" | "error" | "erreur")) || w.iter().filter(|x| x.chars().all(|c| c.is_ascii_digit())).count() > 1
}

/// What nobody says to a friend.
const HELPLINE: &[&str] = &[
    "it s okay to", "it is okay to", "it sounds like", "sounds like you", "i m here if", "i am here if", "i m here for", "makes total sense", "it makes sense that", "you ve got this", "take care of yourself", "that s a great choice", "that is a great", "excellent choice", "how is your progress", "let me know",
    "je t entends", "je suis la si", "je suis la pour", "c est une excellente", "prends soin de toi", "n hesite pas", "il est important", "recharger les batteries", "recharger tes batteries", "c est tout a fait",
];

/// How he sounds between friends. (Never said as they stand: `parrots`.)
const FRIENDS: [[(&str, &str); 9]; 2] = [
    [
        ("my head hurts", "Ouch. Then I'll walk on tiptoe along your windows today, and nobody opens the curtains."),
        ("I passed my chemistry exam!!", "You DID it! And you told everybody you'd fail, you big liar. I'm doing a lap around the screen for you."),
        ("we're moving to a new flat in March", "New flat, new boxes! I call the biggest one. Is there at least a window with a view?"),
        ("tea or coffee?", "Tea, because nobody spills it on the keyboard at eight in the morning. I've seen things."),
        ("my grandpa is in hospital", "Oh no. I'm really sorry, that's a heavy thing to carry around all day. How is he doing?"),
        ("which film should we watch?", "Paddington 2. You'll say you're too old for it, and then you'll cry at the end. I'll bring nothing, I'm a cat."),
        ("I'm learning chess", "Careful, that's how it starts: first the horses, then you're awake at two over a bishop. I'd just knock the king off the table."),
        ("nobody came to my party", "That hurts, and it's their loss. I'd have come first and left last, with cake on my hood."),
        ("dogs are so loyal", "Loyal, sure, for a biscuit. I sit here all day for free, just saying."),
    ],
    [
        ("j'ai mal \u{e0} la t\u{ea}te", "A\u{ef}e. Alors aujourd'hui je marche sur la pointe des pieds le long de tes fen\u{ea}tres, et personne n'ouvre les rideaux."),
        ("j'ai r\u{e9}ussi mon exam de chimie !!", "Tu l'as FAIT ! Et dire que tu jurais que tu allais te planter, menteur. Je fais un tour d'\u{e9}cran en ton honneur."),
        ("on d\u{e9}m\u{e9}nage en mars", "Un d\u{e9}m\u{e9}nagement, donc des cartons ! Je r\u{e9}serve le plus grand. Il y a une belle vue, au moins ?"),
        ("th\u{e9} ou caf\u{e9} ?", "Th\u{e9}, parce que personne ne le renverse sur le clavier \u{e0} huit heures du matin. J'ai vu des choses."),
        ("mon papi est \u{e0} l'h\u{f4}pital", "Oh non. Je suis vraiment d\u{e9}sol\u{e9}, c'est lourd de penser \u{e0} \u{e7}a toute la journ\u{e9}e. Il va comment ?"),
        ("on regarde quoi comme film ?", "Paddington 2. Tu vas dire que tu as pass\u{e9} l'\u{e2}ge, et tu vas pleurer \u{e0} la fin. Moi je n'apporte rien, je suis un chat."),
        ("j'apprends les \u{e9}checs", "M\u{e9}fie-toi, \u{e7}a commence par les petits chevaux et \u{e7}a finit \u{e0} deux heures du matin \u{e0} cause d'un fou. Moi je ferais tomber le roi de la table."),
        ("personne n'est venu \u{e0} ma f\u{ea}te", "\u{c7}a fait mal, \u{e7}a, et c'est tant pis pour eux. Moi je serais venu le premier et parti le dernier, du g\u{e2}teau plein la capuche."),
        ("les chiens sont tellement fid\u{e8}les", "Fid\u{e8}les, oui, contre un biscuit. Moi je suis l\u{e0} toute la journ\u{e9}e gratuitement, je dis \u{e7}a comme \u{e7}a."),
    ],
];

/// He says that he looked at something of yours: he never does.
fn pries(s: &str) -> bool {
    let low = format!(" {} ", plain(s).split_whitespace().collect::<Vec<_>>().join(" "));
    let w: Vec<&str> = low.split_whitespace().collect();
    let sees = |x: &str| matches!(x, "look" | "looked" | "looking" | "read" | "reading" | "watch" | "watched" | "watching" | "saw" | "see" | "seen" | "checked" | "browse" | "browsing" | "regarde" | "regardais" | "regarder" | "lis" | "lu" | "lire" | "vu" | "vois" | "voir" | "surveille" | "fouille");
    let yours = |x: &str| matches!(x, "photos" | "photo" | "pictures" | "messages" | "message" | "mails" | "mail" | "emails" | "chats" | "files" | "documents" | "passwords" | "conversations" | "fichiers" | "mots");
    w.iter().enumerate().any(|(i, x)| sees(x) && w[i + 1..].iter().take(4).any(|x| yours(x))) || [" always watching you", " watch you sleep", " te surveille", " t espionne", " spy on ", " i watched you ", " i saw you ", " i saw the ", " je t ai vu", " je t ai regarde"].iter().any(|x| low.contains(x))
}

/// The bigger brain between friends: Momo himself, in a line or two, with the whole talk in mind.
fn friendly(turns: &[(bool, String)], fr: bool, extra: &str) -> Option<String> {
    let last = &turns.last()?.1;
    let mut p = String::from("You are Momo: a small cat in a white hoodie who lives on your friend's desktop, a boy. This is a chat between two friends who know each other well. ");
    p += &character();
    p += "How you talk: one or two natural, flowing sentences, the way a witty friend talks. Pick the one detail in what they just said that is funny, surprising or sad, and react to exactly that; you may bring in your little cat life on their desktop. When something sad or scary happened, be warm and on their side, still in your own words. When they ask for an idea, give one that is precise and fun. Know what was said before in this talk, and never make up facts about them. You never look at their photos, messages, mail or files. ";
    // (a question at the end of every line is an interview)
    let asked = turns.iter().rev().filter(|t| !t.0).take(1).any(|t| t.1.trim_end().ends_with('?'));
    p += if asked { "Do not ask a question this time. " } else { "You may end with one short, precise question, or not. " };
    let known = remembered(last);
    if !known.is_empty() {
        p += &format!("Your friend told you another day: \"{}\". ", known.join("\", \""));
    }
    p += extra;
    p += if fr { " R\u{e9}ponds en fran\u{e7}ais de tous les jours, en disant \u{ab} tu \u{bb}. Parle de toi au masculin." } else { " Answer in English." };
    let from = turns.len().saturating_sub(11);
    let from = from + turns[from..].iter().position(|t| t.0)?;
    let mut all: Vec<(bool, String)> = FRIENDS[fr as usize].iter().flat_map(|(a, b)| [(true, a.to_string()), (false, b.to_string())]).collect();
    all.extend(turns[from..].iter().cloned());
    for _ in 0..2 {
        let s = clean(&writer::talk(&p, &all, 64, 0.65).ok()?, 3)?;
        let s = if asked { unasked(&s) } else { s };
        let s = own_words(&s);
        if s.is_empty() {
            continue;
        }
        let low = plain(&s).split_whitespace().collect::<Vec<_>>().join(" ");
        let french = !fr || !low.split(' ').any(|w| matches!(w, "vous" | "votre" | "vos"));
        if french && !HELPLINE.iter().any(|h| low.contains(h)) && !pries(&s) && !parrots(&s) && !odd(&s, last, &turns[from..]) {
            return Some(s);
        }
    }
    None
}

/// Without the sentences nobody says to a friend.
fn own_words(s: &str) -> String {
    let mut out = String::new();
    for part in s.split_inclusive(['.', '!', '?', '\u{2026}']) {
        let low = plain(part).split_whitespace().collect::<Vec<_>>().join(" ");
        if !HELPLINE.iter().any(|h| low.contains(h)) {
            out += part;
        }
    }
    out.trim().trim_start_matches(['.', '!', '?', '\u{2026}', ' ']).to_string()
}

/// Without the question at the end, when there is something else.
fn unasked(s: &str) -> String {
    let t = s.trim_end();
    if !t.ends_with('?') {
        return t.into();
    }
    match t[..t.len() - 1].rfind(['.', '!', '?', '\u{2026}']) {
        Some(i) => t[..i + t[i..].chars().next().map_or(1, char::len_utf8)].into(),
        None => t.into(),
    }
}

/// A choice, a plan, a puzzle, something to write: worth thinking about before he speaks.
fn needs_thought(low: &str) -> bool {
    let w: Vec<&str> = low.split_whitespace().collect();
    let has = |v: &[&str]| w.iter().any(|x| v.contains(x));
    let digits = w.iter().any(|x| x.starts_with(|c: char| c.is_ascii_digit()));
    w.len() > 3 && (has(&["plan", "programme", "better", "mieux", "bigger", "older", "younger", "heavier", "faster", "cheaper", "versus", "vs", "slow", "lent", "broken", "should", "devrais", "dois", "write", "ecris", "redige", "rewrite", "letter", "lettre", "left", "reste", "average", "moyenne", "youngest", "oldest", "first", "abord"])
        || digits && has(&["how", "if", "combien", "si", "costs", "coute", "times", "fois", "each", "chacun", "minutes", "hours", "heures", "percent", "many", "much"]))
}

/// A question that only looks like an order, or asks what he can't know: his models would mix it up.
pub fn puzzle(asked: &str) -> bool {
    let low = plain(asked);
    let w: Vec<&str> = low.split_whitespace().collect();
    let number = w.iter().filter(|x| x.starts_with(|c: char| c.is_ascii_digit())).count();
    let has = |v: &[&str]| v.iter().any(|s| low.contains(s));
    has(&["difference between", "what s the difference", "difference entre"])
        || number > 0 && ["when does it arrive", "when do i arrive", "when will it arrive", "when do we arrive", "what time does it arrive", "what time do i arrive", "how long does it take", "j arrive a quelle heure", "il arrive a quelle heure", "arrive quand"].iter().any(|s| low.ends_with(s))
        || number > 1 && has(&["which is", "what is", "what s", "lequel", "quel"]) && has(&["bigger", "greater", "larger", "smaller", "plus grand", "plus petit"])
        || w.len() > 4 && ["should i ", "should we ", "est ce que je devrais ", "je devrais "].iter().any(|s| low.starts_with(s)) && has(&[" or ", " ou "])
        || my_past(&low)
}

/// "What did I eat yesterday?": only you know, unless you told him.
fn my_past(low: &str) -> bool {
    ["what did i ", "where did i ", "when did i ", "who did i ", "qu est ce que j ai ", "ou est ce que j ai ", "quand est ce que j ai ", "j ai mange quoi ", "j ai fait quoi "].iter().any(|s| low.starts_with(s))
}

/// He thinks first: what is asked, the steps, and the same again another way; only what comes after is
/// said. And is he sure of it?
fn deeply(turns: &[(bool, String)], fr: bool, extra: &str) -> Option<(String, bool)> {
    let system = who_he_is(fr, false, false).replacen("Use 1 or 2 short sentences, as in a small chat bubble; more only when they ask for a story, a list or an explanation. ", "", 1)
        + "For this message you think before you speak. Write exactly three parts:
THINK: at most 8 short lines, only for yourself. What exactly is asked, and is there a trap in it? Then the steps with every number written out, or the facts you know. Then check the result another way; if it does not fit, work it out again.
SURE: yes or no. No, if a name, a date or a number in your answer may be wrong, or if nobody can know it. About their own day or life you know only what they told you: if it is not in this chat, say that you do not know it and never invent it.
SAY: what you tell your friend. The answer itself first, right and concrete, then only what helps to understand it. At most 4 short sentences; up to 10 for a plan, a letter or a story. If they ask for a text to send, give that text itself, ready to copy, from them and not from you. If a question makes no sense or has no answer, say so kindly. Warm and plain, no cat jokes in a serious answer, no remarks about yourself, nothing that is not needed, and no question at the end. Check every small detail you add, or leave it out. "
        + extra
        + if fr { " La partie SAY en fran\u{e7}ais naturel, en tutoyant." } else { " The SAY part in English." };
    let from = turns.len().saturating_sub(9);
    let from = from + turns[from..].iter().position(|t| t.0)?;
    let raw = writer::talk(&system, &turns[from..], 640, 0.3).ok()?;
    let (sure, said) = parts(&raw)?;
    let s = unasked(&clean(&said, 12)?);
    let again = turns.iter().rev().filter(|t| !t.0).take(2).any(|t| plain(&t.1) == plain(&s));
    (!again && !parrots(&s)).then_some((s, sure))
}

/// What he says of it all, and how sure he is.
fn parts(raw: &str) -> Option<(bool, String)> {
    let raw = raw.replace('*', "");
    let i = raw.rfind("\nSAY:").map(|i| i + 5).or_else(|| raw.strip_prefix("SAY:").map(|_| 4))?;
    let sure = !raw[..i].lines().rev().find_map(|l| l.trim().strip_prefix("SURE:").map(|s| plain(s).starts_with("no"))).unwrap_or(false);
    let said = raw[i..].trim();
    (!said.is_empty()).then(|| (sure, said.to_string()))
}

/// What the bigger brain says (the small one's rules would only make it silly).
fn freely(turns: &[(bool, String)], fr: bool, short: bool, long: bool, extra: &str) -> Option<String> {
    let system = who_he_is(fr, short, false).replacen("Use 1 or 2 short sentences, as in a small chat bubble; more only when they ask for a story, a list or an explanation. ", "It is a small chat bubble: 1 to 3 sentences for small talk, up to 6 when they ask how, why, what something is, or for a story, a plan or ideas. ", 1)
        + "Be warm, bright and really useful: a friend who knows a lot and happens to be a little cat. Your nature colours how you say it, never whether you help: no refusing, no sulking, no cat jokes in a serious answer. \
Answer the question itself first, correctly and concretely. For anything with numbers, write the short working first and the result last (\"3 x 12 = 36, 36 - 5 = 31, so 31\"). A joke is a real one, with a punchline. Be brief: no filler, no comparison unless it makes things clearer. Most answers end without a question. Do not bring up your own likes and dislikes unless they ask about you. Questions about programming, school, science, games and ideas are welcome: you may explain and show one short line of code. \
When they feel bad, first show that you heard what they said. If you are not sure of a fact, say so. "
        + extra
        + if fr { " R\u{e9}ponds toujours en fran\u{e7}ais naturel, en tutoyant." } else { " Always answer in English, whatever language was used before." };
    let from = turns.len().saturating_sub(17);
    let from = from + turns[from..].iter().position(|t| t.0)?;
    let s = clean(&writer::talk(&system, &turns[from..], if short { 60 } else if long { 260 } else { 170 }, 0.6).ok()?, if short { 2 } else if long { 12 } else { 7 })?;
    let again = turns.iter().rev().filter(|t| !t.0).take(2).any(|t| plain(&t.1) == plain(&s));
    (!again).then_some(s)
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
    fn he_does_not_pry() {
        assert!(pries("Parfois, je regarde tes photos et je pense a toi.") && pries("I read your messages all day.") && pries("I'm always watching you."));
        assert!(!pries("I watch the cursor dance.") && !pries("Je regarde les gens passer.") && !pries("Which film did you see?"));
    }

    #[test]
    fn he_says_only_the_last_part() {
        assert_eq!(parts("THINK: 3*4=12\nSURE: yes\nSAY: It's 12."), Some((true, "It's 12.".into())));
        assert_eq!(parts("**THINK:** who\n**SURE:** No\n**SAY:** Hm.\nMaybe"), Some((false, "Hm.\nMaybe".into())));
        assert_eq!(parts("THINK: it goes on and on"), None);
        for q in ["if i have 3 boxes with 4 bags each how many bags", "should i learn python or javascript first", "write me a message to my teacher"] {
            assert!(needs_thought(q), "{q}");
        }
        for q in ["which is bigger, 9.11 or 9.9?", "what's the difference between ram and storage?", "should i learn python or javascript first?", "a train leaves at 22:50 and takes 3 h 25, when does it arrive?", "what did i eat yesterday?", "j'ai mangé quoi hier ?"] {
            assert!(puzzle(q), "{q}");
        }
        for q in ["find the bigger of my 2 pdf files", "open my notes", "what did sam say", "move 3 files to Documents"] {
            assert!(!puzzle(q), "{q}");
        }
        assert!(pries("I watched you open the fridge door, and I saw the pizza box."));
        for q in ["i m so tired today", "my cat broke my cup", "tell me something funny", "first day at school today"] {
            assert!(!needs_thought(q) || q.starts_with("first"), "{q}");
        }
    }

    #[test]
    fn no_helpline() {
        assert_eq!(own_words("Mondays bite. It's okay to be scared. I'll sit on your bag."), "Mondays bite. I'll sit on your bag.");
        assert_eq!(own_words("It's okay to feel small."), "");
    }

    #[test]
    fn no_interview() {
        assert_eq!(unasked("Poor cup. Was it blue?"), "Poor cup.");
        assert_eq!(unasked("Was it blue?"), "Was it blue?");
        assert_eq!(unasked("Ah non\u{2026} Il est o\u{f9} ?"), "Ah non\u{2026}");
        assert!(explains("why is the sky blue") && explains("comment marche un moteur") && !explains("what should i cook tonight") && !explains("how are you doing") && !explains("i m learning python"));
    }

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
    fn a_story_is_no_note() {
        for t in ["mon chat a cass\u{e9} ma tasse pr\u{e9}f\u{e9}r\u{e9}e", "my cat broke my favourite cup", "j'ai perdu mes cl\u{e9}s"] {
            assert!(story(t), "{t}");
        }
        for t in ["don't forget that my parents moved to Lyon", "n'oublie pas que j'ai prêté mon vélo à Paul", "my dentist appointment got moved to monday", "feed my cat", "I parked on level B", "my dentist is Dr Paul", "note my cat broke the cup", "mon code est 1234", "je dois appeler ma m\u{e8}re", "my locker number is 12", "acheter du pain"] {
            assert!(!story(t), "{t}");
        }
    }

    #[test]
    fn odd_answers_are_not_said() {
        let t = vec![(true, "it's a donut".to_string())];
        assert!(odd("That's a donut.", "it's a donut", &t) && odd("I'm sorry, I don't remember.", "it's a donut", &t) && odd("Is your guitar okay?", "it's a donut", &t));
        assert!(!odd("With sugar on top, I hope? I'd eat two.", "it's a donut", &t));
    }

    #[test]
    fn his_examples_are_no_answers() {
        assert!(parrots("Hmm. I'd have picked orange, but I'm not neutral.") && parrots("Pas d'accord du tout."));
        assert!(!parrots("Orange? I like it. When is it done?"));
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
