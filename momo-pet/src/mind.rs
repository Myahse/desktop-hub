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

/// A sentence as his two layers see it: every word, and the whole.
struct Seen {
    text: Vec<char>,
    cut: Vec<(usize, usize, bool)>,
    words: Vec<Vec<f32>>,
    whole: Vec<f32>,
}

/// The last step, from what he sees to what it means: the part that goes on learning (`practise`).
#[derive(Clone)]
struct Last {
    wants: Vec<String>,
    tw: Vec<f32>,
    tb: Vec<f32>,
    ww: Vec<f32>,
    wb: Vec<f32>,
}

fn look(text: &str) -> Option<(Seen, Last)> {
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
    let mut all = vec![f32::MIN; 2 * hid];
    let mut mean = vec![0.0; 2 * hid];
    for v in &x {
        for i in 0..2 * hid {
            all[i] = all[i].max(v[i]);
            mean[i] += v[i] / x.len() as f32;
        }
    }
    all.extend(mean);
    let (ww, wb) = (c.floats(wants.len() * 4 * hid), c.floats(wants.len()));
    Some((Seen { text: s, cut: ws, words: x, whole: all }, Last { wants: wants.iter().map(|w| w.to_string()).collect(), tw, tb, ww, wb }))
}

/// What this sentence asks for.
pub fn read(text: &str) -> Option<Read> {
    let (seen, born) = look(text)?;
    let mine = mine();
    Some(tell(seen, mine.as_deref().unwrap_or(&born)))
}

fn tell(s: Seen, l: &Last) -> Read {
    let (want, sure, words) = means(&s, l);
    Read { want: l.wants[want].clone(), sure, text: s.text, words }
}

#[allow(clippy::type_complexity)]
fn means(s: &Seen, l: &Last) -> (usize, f32, Vec<(usize, usize, usize, bool)>) {
    let words = s
        .cut
        .iter()
        .zip(&s.words)
        .map(|(w, x)| {
            let mut o = l.tb.clone();
            add_mul(&l.tw, x, &mut o);
            // (0 nothing, then "begins" and "goes on" for each)
            let k = best(&o);
            (w.0, w.1, k.div_ceil(2), k % 2 == 1)
        })
        .collect();
    let mut o = l.wb.clone();
    add_mul(&l.ww, &s.whole, &mut o);
    let k = best(&o);
    let sure = 1.0 / o.iter().map(|v| (v - o[k]).exp()).sum::<f32>();
    (k, sure, words)
}

// ------------------------------------------------------------------ what he learns himself

type Mine = std::sync::Arc<Last>;
static MINE: std::sync::Mutex<(bool, Option<Mine>)> = std::sync::Mutex::new((false, None));

fn path() -> Option<std::path::PathBuf> {
    std::env::var_os("APPDATA").map(|a| std::path::PathBuf::from(a).join("MomoPet").join("mind.bin"))
}

/// Which brain he came with: what he learned fits only that one.
fn birth() -> u64 {
    BRAIN.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3))
}

fn mine() -> Option<Mine> {
    let mut m = MINE.lock().unwrap_or_else(|e| e.into_inner());
    if !m.0 {
        // (tests know only the brain he came with)
        *m = (true, if cfg!(test) { None } else { load() });
    }
    m.1.clone()
}

fn load() -> Option<Mine> {
    let b = std::fs::read(path()?).ok()?;
    let mut l = look("hello")?.1;
    let all: usize = [&l.tw, &l.tb, &l.ww, &l.wb].iter().map(|v| v.len()).sum();
    if b.len() != 8 + all * 4 || b[..8] != birth().to_le_bytes() {
        return None;
    }
    let mut v = b[8..].chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap()));
    for x in [&mut l.tw, &mut l.tb, &mut l.ww, &mut l.wb].into_iter().flat_map(|p| p.iter_mut()) {
        *x = v.next().filter(|x| x.is_finite())?;
    }
    Some(l.into())
}

/// Back to the brain he came with.
pub fn forget() {
    *MINE.lock().unwrap_or_else(|e| e.into_inner()) = (true, None);
    if let Some(p) = path() {
        let _ = std::fs::remove_file(p);
    }
}

/// One step towards `goal` (how likely each should be), for one thing seen.
fn step(m: &mut [f32], bias: &mut [f32], x: &[f32], goal: &[f32], pull: f32) {
    let mut o = bias.to_vec();
    add_mul(m, x, &mut o);
    likely(&mut o);
    let by = pull / (1.0 + x.iter().map(|v| v * v).sum::<f32>());
    for ((row, b), (p, g)) in m.chunks_exact_mut(x.len()).zip(bias).zip(o.iter().zip(goal)) {
        let d = by * (g - p);
        if d.abs() > 1e-7 {
            row.iter_mut().zip(x).for_each(|(w, x)| *w += d * x);
            *b += d;
        }
    }
}

fn likely(o: &mut [f32]) {
    let top = o.iter().copied().fold(f32::MIN, f32::max);
    o.iter_mut().for_each(|v| *v = (*v - top).exp());
    let all: f32 = o.iter().sum();
    o.iter_mut().for_each(|v| *v /= all);
}

/// "fire up spotify" is "open spotify": which want, and which words are the thing (by their number).
struct Lesson {
    seen: Seen,
    want: usize,
    tags: Vec<usize>,
}

fn lesson(said: &str, order: &str) -> Option<Lesson> {
    let (o, born) = look(order)?;
    let o = tell(o, &born);
    if o.sure < 0.8 || o.want == "other" {
        return None;
    }
    let seen = look(said)?.0;
    let small = |c: &[char]| c.iter().map(|c| fold(*c)).collect::<String>();
    let mut tags = vec![0; seen.cut.len()];
    for w in o.words.iter().filter(|w| w.2 != 0) {
        let it = small(&o.text[w.0..w.1]);
        // (a word of the order that isn't in what you said: he would never find it there)
        let i = (0..tags.len()).find(|&i| tags[i] == 0 && small(&seen.text[seen.cut[i].0..seen.cut[i].1]) == it)?;
        tags[i] = 2 * w.2 - w.3 as usize;
    }
    // (something in it must be the thing, or it is a password of yours and not a way of saying it)
    tags.iter().any(|t| *t != 0).then_some(())?;
    Some(Lesson { want: born.wants.iter().position(|w| *w == o.want)?, seen, tags })
}

/// The same lesson in other clothes: with a please, about another thing.
fn alike(said: &str, order: &str) -> Vec<(String, String)> {
    let mut v = vec![(said.to_string(), order.to_string())];
    let fr = crate::talk::french(order) || crate::talk::french(said);
    let thing = look(order).map(|(s, l)| tell(s, &l)).map(|r| r.joined('I')).filter(|t| !t.is_empty() && said.to_lowercase().contains(&t.to_lowercase()));
    if let Some(t) = thing {
        let at = said.to_lowercase().find(&t.to_lowercase()).unwrap_or(0);
        if let (Some(a), Some(b)) = (said.get(..at), said.get(at + t.len()..)) {
            let others: &[&str] = if t.contains('.') { &["notes.txt", "budget.xlsx", "photo.png", "cv.pdf"] } else if fr { &["discord", "chrome", "word", "spotify", "steam"] } else { &["discord", "chrome", "word", "spotify", "steam", "excel"] };
            v.extend(others.iter().map(|o| (format!("{a}{o}{b}"), order.replacen(&t, o, 1))));
        }
    }
    let more: Vec<_> = v.iter().flat_map(|(s, o)| if fr { ["momo ", "stp "] } else { ["please ", "hey momo "] }.map(|p| (format!("{p}{s}"), o.clone()))).collect();
    v.extend(more);
    v
}

/// (sentences of his exams he gets right, and with every word right)
fn exams(all: &[(Question, Seen)], l: &Last) -> (usize, usize) {
    all.iter().fold((0, 0), |n, (q, s)| {
        let (want, sure, words) = means(s, l);
        let (want, words) = q.right(&Read { want: l.wants[want].clone(), sure, text: s.text.clone(), words });
        (n.0 + want as usize, n.1 + words as usize)
    })
}

const EXAMS: [&str; 5] = [include_str!("../brain/exam.txt"), include_str!("../brain/exam2.txt"), include_str!("../brain/exam3.txt"), include_str!("../brain/exam4.txt"), include_str!("../brain/exam5.txt")];

struct Question {
    want: String,
    text: String,
    spans: Vec<(char, String)>,
}

impl Question {
    fn right(&self, r: &Read) -> (bool, bool) {
        let words = matches!(&*self.want, "plan" | "other") || TAGS.iter().all(|t| r.all(*t as char).join(" ") == self.spans.iter().filter(|s| s.0 == *t as char).map(|s| s.1.as_str()).collect::<Vec<_>>().join(" "));
        (r.want == self.want, r.want == self.want && words)
    }
}

fn questions(lines: &str) -> impl Iterator<Item = Question> + '_ {
    lines.lines().filter(|l| !l.starts_with('#')).filter_map(|l| {
        let (want, marked) = l.split_once(" | ")?;
        let (mut text, mut spans, mut rest) = (String::new(), Vec::new(), marked);
        while let Some((a, b)) = rest.split_once('[') {
            let (inside, after) = b.split_once(']')?;
            text += a;
            text += inside.get(2..)?;
            spans.push((inside.chars().next()?, inside[2..].to_string()));
            rest = after;
        }
        text += rest;
        Some(Question { want: want.into(), text, spans })
    })
}

/// What came of an hour of school.
#[derive(Debug, Default, PartialEq)]
pub struct Marks {
    /// lessons he understands now, of how many
    pub knows: usize,
    pub of: usize,
    /// his exams: as he came, and now
    pub before: usize,
    pub now: usize,
    pub kept: bool,
}

/// He goes over what you taught him ((what you said, what it means)) until he understands sentences like it.
/// He keeps it only if his exams go as well as with the brain he came with: one question of some five hundred may
/// slip. (He starts from that brain every time, so slips don't add up.)
/// `go`: false stops him, and nothing changes.
pub fn practise(taught: &[(String, String)], go: impl Fn() -> bool) -> Option<Marks> {
    let lessons: Vec<Vec<Lesson>> = taught.iter().map(|(s, o)| if lesson(s, o).is_some() { alike(s, o).iter().filter_map(|(s, o)| lesson(s, o)).collect() } else { vec![] }).filter(|v: &Vec<Lesson>| !v.is_empty()).collect();
    if lessons.is_empty() {
        return None;
    }
    let born = look("hello")?.1;
    // everyday sentences, to be understood exactly as before
    let mut usual = vec![];
    for l in include_str!("usual.txt").lines() {
        if !go() {
            return None;
        }
        let Some((s, _)) = look(l) else { continue };
        let mut want = born.wb.clone();
        add_mul(&born.ww, &s.whole, &mut want);
        likely(&mut want);
        let tags: Vec<Vec<f32>> = s.words.iter().map(|x| {
            let mut o = born.tb.clone();
            add_mul(&born.tw, x, &mut o);
            likely(&mut o);
            o
        }).collect();
        usual.push((s, want, tags));
    }
    let hall: Vec<(Question, Seen)> = EXAMS.iter().flat_map(|e| questions(e)).filter_map(|q| look(&q.text).map(|s| (q, s.0))).collect();
    let before = exams(&hall, &born);
    let mut marks = Marks { of: lessons.len(), before: before.0, now: before.0, ..Default::default() };
    let sure = |k: usize, n: usize| (0..n).map(|i| (i == k) as u8 as f32).collect::<Vec<f32>>();
    let firsts: Vec<&Lesson> = lessons.iter().map(|v| &v[0]).collect();
    // gently: a little of the new, all of the old, and an exam; he keeps the best he was
    let mut l = born.clone();
    let mut top: Option<(usize, Last)> = None;
    for round in 0..40 {
        for a in lessons.iter().flatten() {
            step(&mut l.ww, &mut l.wb, &a.seen.whole, &sure(a.want, l.wants.len()), 0.25);
            a.seen.words.iter().zip(&a.tags).for_each(|(x, t)| step(&mut l.tw, &mut l.tb, x, &sure(*t, 1 + 2 * TAGS.len()), 0.15));
        }
        for _ in 0..2 {
            if !go() {
                return None;
            }
            for (s, want, tags) in &usual {
                step(&mut l.ww, &mut l.wb, &s.whole, want, 0.6);
                s.words.iter().zip(tags).for_each(|(x, t)| step(&mut l.tw, &mut l.tb, x, t, 0.6));
            }
        }
        let knows = firsts.iter().filter(|a| {
            let (want, sure, words) = means(&a.seen, &l);
            want == a.want && sure > 0.6 && words.iter().zip(&a.tags).all(|(w, t)| w.2 == t.div_ceil(2))
        }).count();
        let now = exams(&hall, &l);
        #[cfg(test)]
        println!("round {round} knows {knows} exams {now:?} of {before:?}");
        if now.0 + 1 >= before.0 && now.1 + 1 >= before.1 && knows > top.as_ref().map_or(0, |t| t.0) {
            marks.now = now.0;
            top = Some((knows, l.clone()));
            if knows == firsts.len() && round >= 3 {
                break;
            }
        }
    }
    if let Some((knows, l)) = top {
        (marks.knows, marks.kept) = (knows, true);
        keep(l);
    }
    Some(marks)
}

fn keep(l: Last) {
    if let Some(p) = path().filter(|_| !cfg!(test)) {
        let mut b = birth().to_le_bytes().to_vec();
        b.extend([&l.tw, &l.tb, &l.ww, &l.wb].into_iter().flatten().flat_map(|v| v.to_le_bytes()));
        let tmp = p.with_extension("tmp");
        if p.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok()) && std::fs::write(&tmp, b).is_ok() {
            let _ = std::fs::rename(&tmp, &p);
        }
    }
    *MINE.lock().unwrap_or_else(|e| e.into_inner()) = (true, Some(l.into()));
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
        for q in questions(lines) {
            // (the brain he came with, whatever another test taught him)
            let (s, born) = look(&q.text).unwrap();
            let r = tell(s, &born);
            let (want, right) = q.right(&r);
            all += 1;
            good += want as i32;
            words += right as i32;
            if !right {
                println!("{} > {} {:.2} | {} | {:?}", q.want, r.want, r.sure, q.text, TAGS.iter().map(|t| (*t as char, r.joined(*t as char))).filter(|x| !x.1.is_empty()).collect::<Vec<_>>());
            }
        }
        println!("what: {good}/{all}, with every word: {words}/{all}");
        assert!(good * 100 >= all * least && words * 100 >= all * least_words);
    }

    /// He learns new ways of saying things, for other things too, and forgets nothing.
    #[test]
    fn he_learns_from_you() {
        let t = |s: &str, o: &str| (s.to_string(), o.to_string());
        let taught = [t("yeet spotify", "open spotify"), t("nuke chrome", "close chrome"), t("balance discord", "ouvre discord"), t("cinema", "open netflix")];
        let new = ["yeet blender", "nuke photoshop", "balance firefox"];
        let how = |s: &str| read(s).map(|r| (r.want.clone(), r.joined('I'), (r.sure * 100.0) as u8)).unwrap();
        println!("before {:?}", new.map(how));
        let t0 = std::time::Instant::now();
        let m = practise(&taught, || true).unwrap();
        println!("after {:?} {m:?} in {:?}", new.map(how), t0.elapsed());
        assert!(m.kept && m.of == 3 && m.knows == 3 && m.now + 1 >= m.before);
        assert_eq!(how("yeet blender").0, "open");
        assert_eq!(how("nuke photoshop").0, "close");
        *MINE.lock().unwrap() = (true, None);
        // stopped half way: nothing changes
        assert_eq!(practise(&taught, || false), None);
        assert!(practise(&[t("cinema", "open netflix")], || true).is_none());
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
