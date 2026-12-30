//! What he looks like: the colours of his suit, hair and eyes, which ears are on his hood, what he
//! wears, how big he is. You choose it on a card ("change your look"), or just say it: "wear a crown",
//! "be blue", "bunny ears".

use crate::hands::plain;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Outfit {
    pub fur: u8,
    pub cloth: u8,
    pub hair: u8,
    pub eyes: u8,
    pub skin: u8,
    pub ears: u8,
    pub head: u8,
    pub face: u8,
    pub neck: u8,
    pub back: u8,
    pub size: u8,
}

/// One thing you can choose: its name in both languages, its colour or its part of the figure, and
/// the words it goes by.
pub struct Item {
    pub en: &'static str,
    pub fr: &'static str,
    pub rgb: u32,
    pub part: &'static str,
    words: &'static [&'static str],
}
const fn c(en: &'static str, fr: &'static str, rgb: u32, words: &'static [&'static str]) -> Item {
    Item { en, fr, rgb, part: "", words }
}
const fn w(en: &'static str, fr: &'static str, part: &'static str, words: &'static [&'static str]) -> Item {
    Item { en, fr, rgb: 0, part, words }
}

// (the first of each is how he was made)
pub const FUR: &[Item] = &[
    c("Red panda", "Panda roux", 0xDD6233, &["orange", "red panda", "rust", "panda roux", "roux"]),
    c("Cherry", "Cerise", 0xD23A45, &["red", "cherry", "rouge", "cerise"]),
    c("Rose", "Rose", 0xF08CB0, &["pink", "rose"]),
    c("Lavender", "Lavande", 0x9C82DC, &["purple", "lavender", "violet", "lavande", "mauve"]),
    c("Ocean", "Oc\u{e9}an", 0x3F86D6, &["blue", "ocean", "bleu", "bleue"]),
    c("Mint", "Menthe", 0x4DBE9C, &["mint", "turquoise", "teal", "menthe"]),
    c("Forest", "For\u{ea}t", 0x5E9A4B, &["green", "forest", "vert", "verte", "foret"]),
    c("Honey", "Miel", 0xF0B23C, &["yellow", "honey", "gold", "golden", "jaune", "miel", "dore"]),
    c("Snow", "Neige", 0xE9EEF6, &["white", "snow", "blanc", "blanche", "neige"]),
    c("Stone", "Pierre", 0x8C93A3, &["grey", "gray", "gris", "grise"]),
    c("Night", "Nuit", 0x3A3C50, &["black", "night", "dark", "noir", "noire", "nuit"]),
];
pub const CLOTH: &[Item] = &[
    c("Red", "Rouge", 0xE2455A, &["red", "rouge"]),
    c("Orange", "Orange", 0xF08838, &["orange"]),
    c("Yellow", "Jaune", 0xF4C33A, &["yellow", "gold", "jaune"]),
    c("Green", "Vert", 0x56AE5E, &["green", "vert", "verte"]),
    c("Blue", "Bleu", 0x3E84E0, &["blue", "bleu", "bleue"]),
    c("Purple", "Violet", 0x8E63D8, &["purple", "violet", "violette"]),
    c("Pink", "Rose", 0xF184B4, &["pink", "rose"]),
    c("White", "Blanc", 0xEEF1F6, &["white", "blanc", "blanche"]),
    c("Black", "Noir", 0x33343F, &["black", "noir", "noire"]),
];
pub const HAIR: &[Item] = &[
    c("Chestnut", "Ch\u{e2}tain", 0x8A5548, &["brown", "chestnut", "brun", "bruns", "chatain", "chatains", "marron"]),
    c("Black", "Noir", 0x3A3440, &["black", "noir", "noirs"]),
    c("Blond", "Blond", 0xE3B868, &["blond", "blonde", "yellow", "blonds"]),
    c("Copper", "Cuivre", 0xC4603A, &["red", "ginger", "copper", "orange", "roux", "rouge"]),
    c("Silver", "Argent", 0xC3C8D6, &["silver", "white", "grey", "gray", "argent", "blanc", "blancs", "gris"]),
    c("Pink", "Rose", 0xF08FB6, &["pink", "rose", "roses"]),
    c("Blue", "Bleu", 0x5488D8, &["blue", "bleu", "bleus"]),
    c("Purple", "Violet", 0x8D6BCB, &["purple", "violet", "violets"]),
    c("Green", "Vert", 0x63A968, &["green", "vert", "verts"]),
];
pub const EYES: &[Item] = &[
    c("Amber", "Ambre", 0xC9743A, &["brown", "amber", "orange", "marron", "ambre"]),
    c("Green", "Vert", 0x4FAE5C, &["green", "vert", "verts"]),
    c("Blue", "Bleu", 0x3F9BE8, &["blue", "bleu", "bleus"]),
    c("Violet", "Violet", 0x9A6BE8, &["purple", "violet", "violets"]),
    c("Ruby", "Rubis", 0xE2485C, &["red", "ruby", "rouge", "rouges"]),
    c("Gold", "Or", 0xF0C030, &["gold", "golden", "yellow", "jaune", "dore", "dores"]),
];
pub const SKIN: &[Item] = &[
    c("Peach", "P\u{ea}che", 0xFFE8DA, &["light", "peach", "claire"]),
    c("Honey", "Miel", 0xF0C49C, &["honey", "tan", "miel", "bronzee"]),
    c("Caramel", "Caramel", 0xC68D60, &["caramel", "brown", "mate"]),
    c("Cocoa", "Cacao", 0x8A5A3E, &["cocoa", "dark", "black", "cacao", "noire", "foncee"]),
];
pub const EARS: &[Item] = &[
    w("Red panda", "Panda roux", "+ears.panda", &["panda", "red panda", "panda roux"]),
    w("Cat", "Chat", "+ears.cat", &["cat", "chat", "kitty"]),
    w("Bunny", "Lapin", "+ears.bunny", &["bunny", "rabbit", "lapin"]),
    w("Bear", "Ours", "+ears.bear", &["bear", "ours", "nounours", "teddy"]),
];
pub const HEAD: &[Item] = &[
    w("Nothing", "Rien", "", &[]),
    w("Crown", "Couronne", "+crown", &["crown", "couronne"]),
    w("Cap", "Casquette", "+cap", &["cap", "casquette"]),
    w("Bow", "N\u{153}ud", "+bow", &["hair bow", "ribbon", "noeud", "ruban"]),
    w("Flower", "Fleur", "+flower", &["flower", "fleur"]),
    w("Leaf", "Feuille", "+leafhat", &["leaf", "sprout", "feuille", "pousse"]),
    w("Party hat", "Chapeau de f\u{ea}te", "+party", &["party hat", "birthday hat", "chapeau de fete"]),
    w("Santa hat", "Bonnet de No\u{eb}l", "+hat", &["santa hat", "christmas hat", "bonnet de noel"]),
    w("Headphones", "Casque", "+headphones", &["headphones", "headset", "casque", "ecouteurs"]),
];
pub const FACE: &[Item] = &[
    w("Nothing", "Rien", "", &[]),
    w("Glasses", "Lunettes", "+glasses", &["glasses", "lunettes"]),
    w("Sunglasses", "Lunettes noires", "+shades", &["sunglasses", "shades", "lunettes de soleil", "lunettes noires"]),
];
pub const NECK: &[Item] = &[
    w("Nothing", "Rien", "", &[]),
    w("Scarf", "\u{c9}charpe", "+scarf", &["scarf", "echarpe"]),
    w("Bow tie", "N\u{153}ud papillon", "+tie", &["bow tie", "tie", "noeud papillon", "cravate"]),
    w("Little bell", "Grelot", "+bell", &["bell", "collar", "grelot", "clochette", "collier"]),
];
pub const BACK: &[Item] = &[
    w("Nothing", "Rien", "", &[]),
    w("Cape", "Cape", "+cape", &["cape", "cloak"]),
    w("Backpack", "Sac \u{e0} dos", "+pack", &["backpack", "bag", "rucksack", "sac a dos", "sac"]),
    w("Wings", "Ailes", "+wings", &["wings", "ailes"]),
];
pub const SIZE: &[Item] = &[
    w("Normal", "Normal", "", &["normal size", "normal sized", "taille normale"]),
    w("Tiny", "Mini", "", &["tiny", "very small", "mini", "minuscule"]),
    w("Small", "Petit", "", &["small", "smaller", "petit", "plus petit"]),
    w("Big", "Grand", "", &["big", "bigger", "tall", "large", "grand", "plus grand", "gros"]),
];

/// name on the card, in English and French, and what there is to choose
pub const ALL: &[(&str, &str, &str, &[Item])] = &[
    ("fur", "Suit", "Tenue", FUR),
    ("cloth", "Extras", "Accessoires", CLOTH),
    ("hair", "Hair", "Cheveux", HAIR),
    ("eyes", "Eyes", "Yeux", EYES),
    ("skin", "Skin", "Peau", SKIN),
    ("ears", "Ears", "Oreilles", EARS),
    ("head", "Head", "T\u{ea}te", HEAD),
    ("face", "Face", "Visage", FACE),
    ("neck", "Neck", "Cou", NECK),
    ("back", "Back", "Dos", BACK),
    ("size", "Size", "Taille", SIZE),
];

impl Outfit {
    pub fn slot(&mut self, name: &str) -> &mut u8 {
        match name {
            "fur" => &mut self.fur,
            "cloth" => &mut self.cloth,
            "hair" => &mut self.hair,
            "eyes" => &mut self.eyes,
            "skin" => &mut self.skin,
            "ears" => &mut self.ears,
            "head" => &mut self.head,
            "face" => &mut self.face,
            "neck" => &mut self.neck,
            "back" => &mut self.back,
            _ => &mut self.size,
        }
    }

    /// The parts of the figure he has on; `santa`: his Christmas clothes (unless he wears something else there).
    pub fn parts(&self, santa: bool) -> Vec<&'static str> {
        let at = |l: &'static [Item], i: u8| l.get(i as usize).map_or("", |x| x.part);
        let head = if santa && self.head == 0 { "+hat" } else { at(HEAD, self.head) };
        let ears = EARS.get(self.ears as usize).unwrap_or(&EARS[0]).part;
        [ears, head, at(FACE, self.face), at(NECK, self.neck), at(BACK, self.back)].into_iter().filter(|p| !p.is_empty()).collect()
    }

    /// What each kind of colour becomes (as numbered in character.py), where it isn't his own.
    pub fn paint(&self) -> [Option<(u32, u32)>; 7] {
        let one = |l: &[Item], i: u8| l.get(i as usize).filter(|_| i > 0).map(|x| (l[0].rgb, x.rgb));
        [None, one(FUR, self.fur), one(HAIR, self.hair), None, one(EYES, self.eyes), one(SKIN, self.skin), one(CLOTH, self.cloth)]
    }

    pub fn scale(&self) -> f32 {
        [1.0, 0.62, 0.8, 1.16].get(self.size as usize).copied().unwrap_or(1.0)
    }

    /// Something new, all of it but his skin and size. `r`: four times 0..1 worth of luck.
    pub fn surprise(&mut self, mut luck: impl FnMut() -> f32) {
        for (name, _, _, l) in ALL.iter().filter(|x| !matches!(x.0, "skin" | "size")) {
            let bare = matches!(*name, "face" | "neck" | "back") && luck() < 0.45;
            *self.slot(name) = if bare { 0 } else { ((luck() * l.len() as f32) as usize).min(l.len() - 1) as u8 };
        }
    }
}

/// What you asked for about his looks.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Wish {
    /// the card
    Card,
    Set(&'static str, u8),
    Surprise,
    /// as he was made
    Plain,
}

fn has(low: &str, words: &[&str]) -> bool {
    let low = format!(" {low} ");
    words.iter().any(|w| low.contains(&format!(" {w} ")))
}

/// Is it about his looks? What to change, all of it.
pub fn asked(text: &str) -> Option<Vec<Wish>> {
    let low = plain(text);
    let low = low.trim();
    if low.split(' ').count() > 12 {
        return None;
    }
    if has(low, &["change your look", "change your looks", "change your clothes", "change your outfit", "change clothes", "dress up", "customize you", "customise you", "customize yourself", "your wardrobe", "open your wardrobe", "change ton look", "change de look", "change de tenue", "change toi", "ta garde robe", "habille toi"]) || matches!(low, "wardrobe" | "look" | "outfit" | "garde robe" | "tenue") {
        return Some(vec![Wish::Card]);
    }
    if has(low, &["surprise me with a new look", "surprise look", "random look", "random outfit", "new look", "look au hasard", "tenue au hasard", "nouveau look"]) {
        return Some(vec![Wish::Surprise]);
    }
    if has(low, &["your normal clothes", "your normal look", "your old look", "be yourself again", "look normal again", "reviens comme avant", "ton look normal", "ta tenue normale"]) {
        return Some(vec![Wish::Plain]);
    }
    let on = has(low, &["wear", "put on", "wearing", "porte", "mets", "met"]);
    let off = has(low, &["take off", "remove your", "take your", "enleve", "retire"]);
    let mine = has(low, &["my", "mon", "ma", "mes"]);
    if mine {
        return None;
    }
    let mut out: Vec<Wish> = vec![];
    // a thing he wears (the longest name counts: "bow tie", "lunettes de soleil")
    if on || off {
        let mut best: Vec<(&'static str, u8, usize)> = vec![];
        for (slot, _, _, l) in ALL.iter().filter(|x| matches!(x.0, "head" | "face" | "neck" | "back")) {
            for (i, item) in l.iter().enumerate() {
                if let Some(n) = item.words.iter().filter(|w| has(low, &[w])).map(|w| w.len()).max() {
                    best.push((slot, i as u8, n));
                }
            }
        }
        let long = best.iter().map(|b| b.2).max().unwrap_or(0);
        // ("a scarf and a cap": both; "bow tie": not the tie and the bow)
        let two = has(low, &["and", "et"]);
        best.retain(|b| two || b.2 == long);
        out.extend(best.iter().map(|b| Wish::Set(b.0, if off { 0 } else { b.1 })));
        if out.is_empty() && has(low, &["hat", "chapeau"]) {
            out.push(Wish::Set("head", if off { 0 } else { 2 }));
        }
    }
    let colour = |l: &[Item]| l.iter().position(|x| has(low, x.words)).map(|i| i as u8);
    let change = on || has(low, &["change", "make", "turn", "be", "become", "get", "have", "want", "give", "deviens", "sois", "veux", "with", "avec", "change toi"]);
    let about = |v: &[&str]| has(low, v);
    if about(&["ears", "oreilles"]) && change {
        out.extend(colour(EARS).map(|i| Wish::Set("ears", i)));
    } else if about(&["hair", "cheveux"]) && about(&["your", "tes", "have", "with", "les", "get", "aux"]) && change {
        out.extend(colour(HAIR).map(|i| Wish::Set("hair", i)));
    } else if about(&["eyes", "yeux"]) && about(&["your", "tes", "have", "with", "les", "get", "aux"]) && change {
        out.extend(colour(EYES).map(|i| Wish::Set("eyes", i)));
    } else if about(&["your skin", "ta peau"]) && change {
        out.extend(colour(SKIN).map(|i| Wish::Set("skin", i)));
    } else if !out.is_empty() && on {
        // ("wear a blue scarf")
        out.extend(colour(CLOTH).map(|i| Wish::Set("cloth", i)));
    } else if about(&["your suit", "your outfit", "your fur", "your colour", "your color", "you", "yourself", "ta tenue", "ta couleur", "ton costume", "toi", "deviens", "sois"]) || low.starts_with("be ") || (low.starts_with("turn ") && !has(low, &["on", "off", "up", "down", "the"])) || low.starts_with("become ") {
        let short = low.split(' ').count() <= 7 && change;
        if let Some(i) = colour(FUR).filter(|_| short) {
            out.push(Wish::Set("fur", i));
        } else if let Some(i) = colour(SIZE).filter(|_| short) {
            out.push(Wish::Set("size", i));
        }
    }
    (!out.is_empty()).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn he_gets_what_you_want_him_to_wear() {
        let one = |t: &str| asked(t).unwrap_or_default();
        assert_eq!(one("wear a crown"), [Wish::Set("head", 1)]);
        assert_eq!(one("put on a blue scarf"), [Wish::Set("neck", 1), Wish::Set("cloth", 4)]);
        assert_eq!(one("wear a bow tie please"), [Wish::Set("neck", 2)]);
        assert_eq!(one("take off your cape"), [Wish::Set("back", 0)]);
        assert_eq!(one("be blue"), [Wish::Set("fur", 4)]);
        assert_eq!(one("change your colour to pink"), [Wish::Set("fur", 2)]);
        assert_eq!(one("I want you to have bunny ears"), [Wish::Set("ears", 2)]);
        assert_eq!(one("give yourself green eyes with a smile"), [Wish::Set("eyes", 1)]);
        assert_eq!(one("be bigger"), [Wish::Set("size", 3)]);
        assert_eq!(one("mets une écharpe rouge"), [Wish::Set("neck", 1), Wish::Set("cloth", 0)]);
        assert_eq!(one("deviens violet"), [Wish::Set("fur", 3)]);
        assert_eq!(one("change your look"), [Wish::Card]);
        assert_eq!(one("wear a cap and a cape"), [Wish::Set("head", 2), Wish::Set("back", 1)]);
    }

    #[test]
    fn other_talk_is_left_alone() {
        for t in ["what colour are my eyes", "should I wear a scarf today? it is cold outside and my coat is thin", "be quiet", "open the red folder", "make the screen darker", "turn off the wifi", "turn on dark mode", "make a new folder", "find my black cat picture", "be nice", "remind me to put on my glasses"] {
            assert_eq!(asked(t), None, "{t}");
        }
    }

    #[test]
    fn everything_you_can_choose_is_there() {
        let f = crate::figure::Figure::load();
        for (_, _, _, l) in ALL {
            for i in l.iter().filter(|i| !i.part.is_empty()) {
                assert!(f.has(i.part), "{}", i.part);
            }
        }
        let mut o = Outfit::default();
        let mut n = 0.0;
        o.surprise(|| {
            n += 0.37;
            n % 1.0
        });
        assert!(o != Outfit::default() && o.size == 0 && o.skin == 0);
    }
}
