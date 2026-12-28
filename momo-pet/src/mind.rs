//! Momo's own model: small, made for him, trained from nothing (brain/train.py) on sentences
//! made up for it (brain/sentences.py). It lives inside his program, needs no other app and no
//! internet, and takes its memory back after every sentence.
//!
//! It reads one sentence and says what you want ("move", "remind", "joke"...) and which words
//! are the thing, the place, the new name, what to note, and when. It only reads: what is then
//! done is plain code (tasks.rs, deeds.rs, talk.rs), with its own checks.
//!
//! Words are cut in pieces (so a typo or a name it never saw still looks like something), and
//! two layers read the sentence in both directions (GRU). brain/train.py is the same thing in
//! Python: `words`, `grams` and `shape` must stay alike.

static BRAIN: &[u8] = include_bytes!("momo.brain");
const MAXW: usize = 40;
const MAXG: usize = 24;
const TAGS: &[u8] = b"IFTNXW";

#[derive(Clone)]
pub struct Read {
    pub want: String,
    /// how sure it is, 0 to 1
    pub sure: f32,
    text: Vec<char>,
    /// (first letter, after the last one, 0 or 1 + its place in TAGS, begins one)
    words: Vec<(usize, usize, usize, bool)>,
}

impl Read {
    /// The whole sentence.
    pub fn said(&self) -> String {
        self.text.iter().collect()
    }

    /// The words marked `tag`: I things, F from, T to, N new name, X what to note, W when.
    pub fn all(&self, tag: char) -> Vec<String> {
        self.spans(tag).into_iter().map(|(a, b)| self.text[a..b].iter().collect()).collect()
    }

    pub fn joined(&self, tag: char) -> String {
        self.all(tag).join(" ")
    }

    /// The same, with a small word it skipped in the middle ("Trip [to] Rome").
    pub fn whole(&self, tag: char) -> String {
        let v = self.spans(tag);
        let (Some(a), Some(b)) = (v.first(), v.last()) else { return String::new() };
        let between = self.words.iter().filter(|w| w.0 >= a.0 && w.1 <= b.1);
        let k = TAGS.iter().position(|t| *t as char == tag).map_or(0, |i| i + 1);
        if between.clone().any(|w| w.2 != 0 && w.2 != k) || between.filter(|w| w.2 == 0).count() > 2 {
            return self.joined(tag);
        }
        self.text[a.0..b.1].iter().collect()
    }

    fn spans(&self, tag: char) -> Vec<(usize, usize)> {
        let k = TAGS.iter().position(|t| *t as char == tag).map_or(0, |i| i + 1);
        let mut out: Vec<(usize, usize)> = Vec::new();
        let mut open = false;
        for w in &self.words {
            if w.2 != k {
                open = false;
            } else if open && !w.3 {
                out.last_mut().unwrap().1 = w.1;
            } else {
                out.push((w.0, w.1));
                open = true;
            }
        }
        out
    }

    /// The sentence without the words marked `tag`.
    pub fn without(&self, tag: char) -> String {
        let cut = self.spans(tag);
        let s: String = self.text.iter().enumerate().filter(|(i, _)| !cut.iter().any(|c| *i >= c.0 && *i < c.1)).map(|c| *c.1).collect();
        s.split_whitespace().collect::<Vec<_>>().join(" ").trim_matches(|c: char| !c.is_alphanumeric()).to_string()
    }
}

/// One letter as the model sees it: small, without its accent.
fn fold(c: char) -> String {
    c.to_lowercase()
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .map(|c| match c {
            'à'..='å' | 'ā' | 'ă' | 'ą' => 'a',
            'ç' | 'ć' | 'č' => 'c',
            'è'..='ë' | 'ē' | 'ę' | 'ě' => 'e',
            'ì'..='ï' | 'ī' => 'i',
            'ñ' | 'ń' | 'ň' => 'n',
            'ò'..='ö' | 'ō' | 'ő' => 'o',
            'ù'..='ü' | 'ū' | 'ů' | 'ű' => 'u',
            'ý' | 'ÿ' => 'y',
            'ś' | 'š' | 'ş' => 's',
            'ź' | 'ż' | 'ž' => 'z',
            '’' => '\'',
            c if c.is_ascii_digit() => '0',
            c => c,
        })
        .collect()
}

/// The words: (first letter, after the last one, between quotes).
fn words(s: &[char]) -> Vec<(usize, usize, bool)> {
    let sep = |c: char| matches!(c, ' ' | '\t' | '\r' | '\n' | ',' | ';' | '!' | '?' | '"' | '(' | ')' | '«' | '»' | '[' | ']' | '“' | '”');
    let (mut out, mut i, mut q) = (Vec::new(), 0, false);
    while i < s.len() {
        if sep(s[i]) {
            if matches!(s[i], '"' | '“' | '”' | '«' | '»') {
                q = !q;
            }
            i += 1;
            continue;
        }
        let (mut a, mut b) = (i, i);
        while b < s.len() && !sep(s[b]) {
            b += 1;
            // ("l'image" is two words)
            if matches!(s[b - 1], '\'' | '’') {
                break;
            }
        }
        i = b;
        while a < b && matches!(s[a], '.' | ':' | '\'' | '’' | '-') {
            a += 1;
        }
        while b > a && matches!(s[b - 1], '.' | ':') {
            b -= 1;
        }
        if a >= b {
            continue;
        }
        // ("zippe-le" too)
        let mut ends = Vec::new();
        while let Some(d) = s[a..b].iter().rposition(|c| *c == '-').filter(|d| *d > 0) {
            let last: String = s[a + d + 1..b].iter().collect::<String>().to_lowercase();
            if !matches!(last.as_str(), "le" | "la" | "les" | "moi" | "toi" | "tu" | "vous" | "il" | "lui" | "leur" | "en") {
                break;
            }
            ends.push((a + d + 1, b, q));
            b = a + d;
        }
        out.push((a, b, q));
        out.extend(ends.into_iter().rev());
    }
    out.truncate(MAXW);
    out
}

/// A word's pieces, as places in the table.
fn grams(w: &[char], buckets: usize) -> Vec<usize> {
    let x: Vec<char> = std::iter::once('<').chain(w.iter().flat_map(|c| fold(*c).chars().collect::<Vec<_>>())).chain(['>']).collect();
    let hash = |p: &[char]| {
        let s: String = p.iter().collect();
        let h = s.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193));
        h as usize % (buckets - 1) + 1
    };
    let mut g = vec![hash(&x)];
    for n in 2..=4 {
        g.extend(x.windows(n).map(hash));
    }
    g.truncate(MAXG);
    g
}

fn shape(w: &[char], quoted: bool, first: bool, last: bool) -> [bool; 8] {
    let digit = |c: &char| c.is_ascii_digit();
    let letters = w.iter().filter(|c| c.is_alphabetic()).count();
    let ending = w.iter().rposition(|c| *c == '.').is_some_and(|d| d > 0 && (w[d - 1].is_alphanumeric() || w[d - 1] == '_') && (1..=5).contains(&(w.len() - d - 1)) && w[d + 1..].iter().all(|c| c.is_ascii_alphanumeric()));
    [
        w[0].is_uppercase(),
        w.len() > 1 && letters > 0 && !w.iter().any(|c| c.is_lowercase()),
        w.iter().any(digit),
        w.iter().all(digit),
        ending,
        quoted,
        first,
        last,
    ]
}

/// The numbers of the model, read in the order train.py wrote them.
struct Cut(&'static [u8]);
impl Cut {
    fn bytes(&mut self, n: usize) -> &'static [u8] {
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        a
    }
    fn int(&mut self) -> usize {
        u32::from_le_bytes(self.bytes(4).try_into().unwrap()) as usize
    }
    fn floats(&mut self, n: usize) -> Vec<f32> {
        self.bytes(n * 4).chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect()
    }
}

/// out += m (rows of `x.len()`) times x
fn add_mul(m: &[f32], x: &[f32], out: &mut [f32]) {
    for (row, o) in m.chunks_exact(x.len()).zip(out) {
        *o += row.iter().zip(x).map(|(a, b)| a * b).sum::<f32>();
    }
}

fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

/// Reads the sentence one way.
fn gru(c: &mut Cut, x: &[Vec<f32>], hid: usize, back: bool) -> Vec<Vec<f32>> {
    let (wi, wh) = (c.floats(3 * hid * x[0].len()), c.floats(3 * hid * hid));
    let (bi, bh) = (c.floats(3 * hid), c.floats(3 * hid));
    let mut h = vec![0.0; hid];
    let mut out = vec![Vec::new(); x.len()];
    let order: Vec<usize> = if back { (0..x.len()).rev().collect() } else { (0..x.len()).collect() };
    for t in order {
        let (mut a, mut b) = (bi.clone(), bh.clone());
        add_mul(&wi, &x[t], &mut a);
        add_mul(&wh, &h, &mut b);
        for i in 0..hid {
            let r = sigmoid(a[i] + b[i]);
            let z = sigmoid(a[hid + i] + b[hid + i]);
            let n = (a[2 * hid + i] + r * b[2 * hid + i]).tanh();
            h[i] = (1.0 - z) * n + z * h[i];
        }
        out[t] = h.clone();
    }
    out
}

fn best(v: &[f32]) -> usize {
    (0..v.len()).max_by(|a, b| v[*a].total_cmp(&v[*b])).unwrap_or(0)
}

/// What this sentence asks for.
pub fn read(text: &str) -> Option<Read> {
    let s: Vec<char> = text.chars().take(600).collect();
    let ws = words(&s);
    if ws.is_empty() {
        return None;
    }
    let mut c = Cut(BRAIN);
    if c.bytes(5) != b"MOMO1" {
        return None;
    }
    let (buckets, dim, hid, shapes, n) = (c.int(), c.int(), c.int(), c.int(), c.int());
    let wants: Vec<&str> = std::str::from_utf8(c.bytes(n)).ok()?.split(',').collect();
    let (scale, table) = (c.bytes(buckets * 4), c.bytes(buckets * dim));
    let (sw, sb) = (c.floats(shapes * dim), c.floats(dim));
    let mut x: Vec<Vec<f32>> = Vec::new();
    for (i, w) in ws.iter().enumerate() {
        let w_ = &s[w.0..w.1];
        let g = grams(w_, buckets);
        let mut v = vec![0.0f32; dim];
        for k in &g {
            let sc = f32::from_le_bytes(scale[k * 4..k * 4 + 4].try_into().unwrap());
            for (o, b) in v.iter_mut().zip(&table[k * dim..(k + 1) * dim]) {
                *o += *b as i8 as f32 * sc;
            }
        }
        let many = (g.len() as f32).sqrt();
        v.iter_mut().zip(&sb).for_each(|(v, b)| *v = *v / many + b);
        let sh = shape(w_, w.2, i == 0, i + 1 == ws.len()).map(|b| b as u8 as f32);
        add_mul(&sw, &sh, &mut v);
        x.push(v);
    }
    for _ in 0..2 {
        let (f, b) = (gru(&mut c, &x, hid, false), gru(&mut c, &x, hid, true));
        x = f.into_iter().zip(b).map(|(f, b)| [f, b].concat()).collect();
    }
    let kinds = 1 + 2 * TAGS.len();
    let (tw, tb) = (c.floats(kinds * 2 * hid), c.floats(kinds));
    let words = ws
        .iter()
        .zip(&x)
        .map(|(w, x)| {
            let mut o = tb.clone();
            add_mul(&tw, x, &mut o);
            // (0 nothing, then "begins" and "goes on" for each)
            let k = best(&o);
            (w.0, w.1, k.div_ceil(2), k % 2 == 1)
        })
        .collect();
    let mut all = vec![f32::MIN; 2 * hid];
    let mut mean = vec![0.0; 2 * hid];
    for v in &x {
        for i in 0..2 * hid {
            all[i] = all[i].max(v[i]);
            mean[i] += v[i] / x.len() as f32;
        }
    }
    all.extend(mean);
    let (ww, mut o) = (c.floats(wants.len() * 4 * hid), c.floats(wants.len()));
    add_mul(&ww, &all, &mut o);
    let k = best(&o);
    let sure = 1.0 / o.iter().map(|v| (v - o[k]).exp()).sum::<f32>();
    Some(Read { want: wants[k].to_string(), sure, text: s, words })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same exam as in training (brain/exam.txt), read by this code; and how people really type.
    #[test]
    fn it_passes_its_exams() {
        exam(include_str!("../brain/exam.txt"), 97, 92);
        exam(include_str!("../brain/exam2.txt"), 90, 85);
        exam(include_str!("../brain/exam3.txt"), 95, 90);
        exam(include_str!("../brain/exam4.txt"), 92, 85);
        exam(include_str!("../brain/exam5.txt"), 85, 80);
    }

    fn exam(lines: &str, least: i32, least_words: i32) {
        let (mut all, mut good, mut words) = (0, 0, 0);
        for l in lines.lines().filter(|l| !l.starts_with('#')) {
            let Some((want, marked)) = l.split_once(" | ") else { continue };
            let (mut text, mut spans, mut rest) = (String::new(), Vec::new(), marked);
            while let Some((a, b)) = rest.split_once('[') {
                let (inside, after) = b.split_once(']').unwrap();
                text += a;
                text += &inside[2..];
                spans.push((inside.chars().next().unwrap(), inside[2..].to_string()));
                rest = after;
            }
            text += rest;
            let r = read(&text).unwrap();
            all += 1;
            good += (r.want == want) as i32;
            let right = matches!(want, "plan" | "other") || TAGS.iter().all(|t| r.all(*t as char).join(" ") == spans.iter().filter(|s| s.0 == *t as char).map(|s| s.1.as_str()).collect::<Vec<_>>().join(" "));
            words += (r.want == want && right) as i32;
            if r.want != want || !right {
                println!("{want} > {} {:.2} | {text} | {:?}", r.want, r.sure, TAGS.iter().map(|t| (*t as char, r.joined(*t as char))).filter(|x| !x.1.is_empty()).collect::<Vec<_>>());
            }
        }
        println!("what: {good}/{all}, with every word: {words}/{all}");
        assert!(good * 100 >= all * least && words * 100 >= all * least_words);
    }

    #[test]
    fn it_cuts_sentences_as_in_training() {
        let cut = |t: &str| {
            let s: Vec<char> = t.chars().collect();
            words(&s).iter().map(|w| s[w.0..w.1].iter().collect::<String>()).collect::<Vec<_>>()
        };
        assert_eq!(cut("Zippe-le, l'image \"a b.png\"."), ["Zippe", "le", "l'", "image", "a", "b.png"]);
        assert_eq!(cut("rappelle-moi à 18:30..."), ["rappelle", "moi", "à", "18:30"]);
        assert!(read("  ?! ").is_none());
    }
}
