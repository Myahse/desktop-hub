//! The song's words, drawn in many ways, in the colours of its cover and moving with its beat:
//! a slanted 3D poster over the cover, a tunnel of shrinking words, two flat colours with a
//! line that swings, words packed into a turning block, and a clean line with things drawn
//! by hand around it. The style changes every few lines, or stays on the one you locked.
//!
//! Letters are outlines here (points), so they can be bent, slanted and given depth. All of it
//! follows from where the song is: nothing is kept from one frame to the next but the beat.

mod more;
mod motion;
mod show;

use crate::lyrics::Lyrics;
use crate::native_bar::gfx::{rect, Gfx};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;
use windows::core::{implement, BOOL, HSTRING};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap1, ID2D1Brush, ID2D1DeviceContext, ID2D1PathGeometry1, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_ELLIPSE, D2D1_INTERPOLATION_MODE_LINEAR};
use windows::Win32::Graphics::DirectWrite::*;
use windows_numerics::{Matrix3x2, Vector2};

pub const NAMES: [&str; 20] = ["Follow the song", "Poster", "Tunnel", "Split colour", "Shape", "Handwritten", "Neon", "Record", "Waves", "Comic", "Film", "Lights", "Ball", "Marker", "Dots", "Keyboard", "Cubes", "City", "Cut-outs", "Echo"];
const KEYS: [&str; 20] = ["auto", "poster", "tunnel", "split", "shape", "hand", "neon", "record", "waves", "comic", "film", "lights", "ball", "marker", "dots", "keyboard", "cubes", "city", "cutout", "echo"];
/// 0: they take turns; else the one you locked.
static CHOICE: AtomicUsize = AtomicUsize::new(0);

pub fn choice() -> usize {
    CHOICE.load(Ordering::Relaxed)
}

pub fn choose(i: usize) {
    CHOICE.store(i % NAMES.len(), Ordering::Relaxed);
}

pub fn key(i: usize) -> &'static str {
    KEYS[i % KEYS.len()]
}

pub fn from_key(k: &str) -> usize {
    KEYS.iter().position(|x| *x == k).unwrap_or(0)
}

/// Reads the locked style from the taskbar's settings (they are read again on every change).
pub fn read(prefs: &serde_json::Value) {
    choose(from_key(prefs.get("lyricStyle").and_then(|v| v.as_str()).unwrap_or("")));
    crate::lyric_desk::want_everywhere(prefs.get("lyricMore").and_then(|v| v.as_bool()).unwrap_or(true));
    crate::lyric_desk::want(prefs.get("lyricDesk").and_then(|v| v.as_bool()).unwrap_or(true));
}

/// Locks a style (0: they take turns again), and remembers it.
pub fn save(app: &tauri::AppHandle, i: usize) {
    use tauri::Manager;
    choose(i);
    if let Some(db) = app.try_state::<crate::db::DbState>() {
        let db = db.lock();
        let mut v = crate::db::get_setting(&db, "dock_bar_prefs").ok().and_then(|j| serde_json::from_str::<serde_json::Value>(&j).ok()).filter(|v| v.is_object()).unwrap_or_else(|| serde_json::json!({}));
        v["lyricStyle"] = key(i).into();
        let _ = crate::db::set_setting(&db, "dock_bar_prefs", &v.to_string());
    }
    crate::native_hub::pages::settings::reload();
}

/// Words made up for trying it, with some that have a drawing.
pub fn demo() -> Lyrics {
    let lines = [
        "we paint the evening over quiet houses", "and every window learns a little music", "you drive the car until the road is water", "tonight the stars are dancing in the kitchen",
        "nobody told the ocean to be silent", "so take my hand and hold the summer", "extraordinary", "little stars", "we paint the evening over quiet houses", "and every window learns a little music", "under the snow the garden dreams of fire", "call me when the morning finds your number",
    ];
    Lyrics { lines: lines.iter().enumerate().map(|(i, t)| crate::lyrics::LyricLine { at_ms: 4000 + 3000 * i as u64, text: t.to_string() }).collect(), instrumental: false }
}

const POSTER: usize = 1;
const TUNNEL: usize = 2;
const SPLIT: usize = 3;
const SHAPE: usize = 4;
const HAND: usize = 5;
const NEON: usize = 6;
const RECORD: usize = 7;
const WAVES: usize = 8;
const COMIC: usize = 9;
const FILM: usize = 10;
const LIGHTS: usize = 11;
const BALL: usize = 12;
const MARKER: usize = 13;
const DOTS: usize = 14;
const KEYBOARD: usize = 15;
const CUBES: usize = 16;
const CITY: usize = 17;
const CUTOUT: usize = 18;
const ECHO: usize = 19;

// ——— when each word is sung ———

#[derive(Clone, Debug)]
struct Sung {
    text: String,
    at: i64,
    /// Its line, and its group of two or three words (counted through the song).
    line: usize,
    group: usize,
}

#[derive(Clone, Debug)]
struct Line {
    at: i64,
    /// Nothing of it shows after this.
    until: i64,
    words: std::ops::Range<usize>,
    /// Its verse: a look lasts that long.
    verse: usize,
}

/// A few lines that belong together, and what they are like.
#[derive(Clone, Debug, Default)]
struct Verse {
    /// Words a second.
    pace: f32,
    /// Letters in a word, and words in a line.
    long: f32,
    line: f32,
    /// How many of its lines have a picture.
    drawn: f32,
    /// A chorus: which one (it looks the same each time).
    again: Option<u64>,
}

/// A line stays this long after it was sung.
const REST_MS: i64 = 6000;
/// A verse is no longer than this many lines.
const VERSE: usize = 3;
/// Without words, the title comes again (another way) this often.
const TITLE_MS: i64 = 16_000;

#[derive(Default)]
struct Score {
    words: Vec<Sung>,
    lines: Vec<Line>,
    title: Vec<String>,
    artist: String,
    verses: Vec<Verse>,
    /// A number of its own for each song.
    seed: usize,
    /// Words a second, all through.
    pace: f32,
}

/// "Song (feat. Somebody) - Remastered": "Song".
fn plain_title(t: &str) -> String {
    let cut = [" (", " [", " - ", " feat", " ft."].iter().filter_map(|c| t.to_lowercase().find(c)).filter(|i| *i > 0 && t.is_char_boundary(*i)).min();
    t[..cut.unwrap_or(t.len())].trim().to_string()
}

fn score(title: &str, artist: &str, lyrics: Option<&Lyrics>) -> Score {
    let seed = title.bytes().chain(artist.bytes()).fold(7usize, |h, b| h.wrapping_mul(31).wrapping_add(b as usize));
    let mut s = Score { title: plain_title(title).split_whitespace().take(6).map(String::from).collect(), artist: artist.to_string(), seed, ..Default::default() };
    let lines = lyrics.map(|l| l.lines.as_slice()).unwrap_or_default();
    // lines sung more than once, not right after each other, are the chorus
    let plain = |t: &str| t.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let mut met: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, l) in lines.iter().enumerate() {
        met.entry(plain(&l.text)).or_default().push(i);
    }
    let comes_back = |i: usize| {
        let t = plain(&lines[i].text);
        t.len() > 6 && met.get(&t).is_some_and(|v| v.windows(2).any(|w| w[1] - w[0] > 2))
    };
    let (mut in_verse, mut group, mut gap, mut chorus) = (0usize, 0usize, false, false);
    let mut verse = 0usize;
    for (i, l) in lines.iter().enumerate() {
        let words: Vec<&str> = l.text.split_whitespace().filter(|w| w.chars().any(|c| c.is_alphanumeric())).collect();
        if words.is_empty() {
            gap = true;
            continue;
        }
        let at = l.at_ms as i64;
        let starts = crate::lyric_screen::word_starts(&words, lines.get(i + 1).map(|n| n.at_ms as i64 - at));
        // a pause, the chorus, or enough lines: another verse, another look
        let paused = gap || s.lines.last().is_some_and(|p| at - p.at > 9000);
        let turns = comes_back(i) != chorus && lines.get(i + 1).is_none_or(|_| i + 1 >= lines.len() || comes_back(i + 1) != chorus);
        if !s.lines.is_empty() && (in_verse >= VERSE || ((paused || turns) && in_verse >= 2)) {
            verse += 1;
            in_verse = 0;
        }
        if in_verse == 0 {
            chorus = comes_back(i);
        }
        gap = false;
        in_verse += 1;
        let from = s.words.len();
        for (a, b) in crate::lyric_screen::phrases(words.len()) {
            for k in a..b {
                s.words.push(Sung { text: words[k].to_string(), at: at + starts[k], line: s.lines.len(), group });
            }
            group += 1;
        }
        if let Some(p) = s.lines.last_mut() {
            p.until = p.until.min(at);
        }
        // (an empty line in the lyrics is a pause)
        let pause = lines.get(i + 1).filter(|n| n.text.trim().is_empty()).map(|n| n.at_ms as i64 + 1200);
        let until = pause.unwrap_or(i64::MAX).min(at + starts.last().copied().unwrap_or(0) + REST_MS);
        s.lines.push(Line { at, until, words: from..s.words.len(), verse });
        if s.verses.len() <= verse {
            let again = chorus.then(|| plain(&l.text).bytes().fold(7u64, |h, b| h.wrapping_mul(131).wrapping_add(b as u64)));
            s.verses.push(Verse { again, ..Default::default() });
        }
    }
    let pace = |of: &[Line], s: &Score| -> f32 {
        let (Some(a), Some(b)) = (of.first(), of.last()) else { return 2.0 };
        let last = s.words[b.words.end - 1].at + 400;
        (b.words.end - a.words.start) as f32 / ((last - a.at) as f32 / 1000.0).max(1.0)
    };
    s.pace = pace(&s.lines, &s);
    for v in 0..s.verses.len() {
        let of: Vec<Line> = s.lines.iter().filter(|l| l.verse == v).cloned().collect();
        let words = &s.words[of[0].words.start..of[of.len() - 1].words.end];
        let n = words.len().max(1) as f32;
        let letters: usize = words.iter().map(|w| bare(&w.text).chars().count()).sum();
        let drawn = of.iter().filter(|l| s.words[l.words.clone()].iter().any(|w| emoji(&bare(&w.text)).is_some())).count();
        let (p, count) = (pace(&of, &s), of.len() as f32);
        s.verses[v] = Verse { pace: p, long: letters as f32 / n, line: n / count, drawn: drawn as f32 / count, again: s.verses[v].again };
    }
    s
}

/// What a song is given of its own, so that no two look alike: its letters, and how they stand.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
struct Cut {
    seed: usize,
    /// 0 hard and quick, 1 soft and slow.
    soft: f32,
}

impl Cut {
    fn pick(&self, what: usize, n: usize) -> usize {
        ((dice(self.seed % 1_000_003, what) * n as f32) as usize).min(n - 1)
    }
    fn side(&self, what: usize) -> f32 {
        if self.pick(what, 2) == 0 { 1.0 } else { -1.0 }
    }
    fn some(&self, what: usize) -> f32 {
        dice(self.seed % 1_000_003, what)
    }
}

/// The looks of the desktop's main screen, for the song with that number.
static PAIR: std::sync::Mutex<(usize, Vec<usize>)> = std::sync::Mutex::new((0, Vec::new()));

/// The look that suits these words, this cover and how loud the music is right now (`heat`:
/// 0 much quieter than the rest of the song, 1 much louder).
fn suits(v: &Verse, cut: &Cut, c: &Palette, cover: bool, heat: f32, verse: usize, before: &[usize], taken: usize) -> usize {
    let quick = ((v.pace - 1.2) / 2.2).clamp(0.0, 1.0);
    let loud = (heat - 0.5) * 2.0;
    let chorus = if v.again.is_some() { 1.0 } else { 0.0 };
    let score = |look: usize| -> f32 {
        let fits = match look {
            // huge words on the cover: a chorus, short lines, the loud part
            POSTER => (if cover { 0.55 } else { -0.4 }) + chorus * 0.55 + loud * 0.6 + (6.0 - v.line).clamp(-3.0, 3.0) * 0.07,
            // one word at a time, rushing by
            TUNNEL => quick * 0.8 + loud * 0.3 + (1.0 - c.l) * 0.25,
            // print: long words, a bright cover
            SPLIT => c.l * 0.55 + (v.long - 3.8) * 0.22 + 0.15 - loud * 0.1,
            // built up, word on word
            SHAPE => quick * 0.45 + (1.0 - c.l) * 0.35 + loud * 0.35 + (v.line - 5.0).clamp(-2.0, 3.0) * 0.06,
            // a sign at night: few words, a dark cover
            NEON => (1.0 - c.l) * 0.5 + (6.0 - v.line).clamp(-3.0, 3.0) * 0.08 + 0.2,
            // round and round: steady songs, with their cover
            RECORD => (if cover { 0.45 } else { 0.0 }) + (1.0 - (quick - 0.4).abs() * 1.6) * 0.35 + chorus * 0.1,
            // swimming: soft, not too slow
            WAVES => (1.0 - quick) * 0.45 + 0.3 - loud.abs() * 0.25,
            // loud and bright, short words
            COMIC => c.l * 0.4 + loud * 0.6 + quick * 0.4 + (4.4 - v.long) * 0.15,
            // slow and quiet, with a cover to look at
            FILM => (1.0 - quick) * 0.7 - loud * 0.45 + if cover { 0.15 } else { -0.2 },
            // electric: quick, with a beat
            LIGHTS => quick * 0.6 + loud * 0.45 + (1.0 - c.l) * 0.15,
            // turning: groups of short words, a chorus
            BALL => 0.30 + chorus * 0.3 + loud * 0.25 + (5.0 - v.long) * 0.10,
            // a page to read: long lines, not too loud
            MARKER => c.l * 0.35 + (v.line - 5.0).clamp(-3.0, 4.0) * 0.10 + 0.25 - loud * 0.25,
            // word after word, with a beat
            DOTS => quick * 0.4 + 0.30 + loud * 0.2 + c.l * 0.1,
            // typed: quick words at night
            KEYBOARD => quick * 0.45 + (1.0 - c.l) * 0.35 + (v.long - 3.8) * 0.12,
            // a wall that is pushed out: loud, a dark cover
            CUBES => quick * 0.25 + loud * 0.55 + (1.0 - c.l) * 0.30 + chorus * 0.2 + 0.05,
            // the towers are the bars: steady, at night
            CITY => (1.0 - c.l) * 0.35 + 0.30 + loud * 0.2 + (6.0 - v.line).clamp(-3.0, 3.0) * 0.05,
            // cut out by hand: cheerful, short words, a bright cover
            CUTOUT => c.l * 0.45 + quick * 0.25 + (4.4 - v.long) * 0.12 + 0.15,
            // one word at a time, as loud as it gets
            ECHO => quick * 0.35 + loud * 0.6 + chorus * 0.2 + (4.6 - v.long) * 0.08,
            // written down quietly, with drawings
            _ => (1.0 - quick) * 0.6 + v.drawn * 0.75 - loud * 0.55,
        };
        // (what was there last, or just before that, comes back later)
        let turn = before.iter().rev().zip([1.8, 0.9, 0.45]).filter(|b| *b.0 == look).map(|b| b.1).sum::<f32>();
        fits + 0.7 * dice(cut.seed % 1_000_003 + verse, look + 40) - turn
    };
    (POSTER..=ECHO).filter(|l| *l != taken).max_by(|a, b| score(*a).total_cmp(&score(*b))).unwrap_or(POSTER)
}

impl Score {
    /// The line on screen (none: the title), and the verse (without words: how many times the
    /// title came).
    fn at(&self, pos: i64) -> (Option<usize>, usize) {
        let i = self.lines.iter().rposition(|l| l.at <= pos);
        let verse = i.map(|i| self.lines[i].verse).unwrap_or(if self.lines.is_empty() { (pos.max(0) / TITLE_MS) as usize } else { 0 });
        (i.filter(|i| pos < self.lines[*i].until), verse)
    }

    /// The title as if it was sung, coming again now and then.
    fn title_line(&self, pos: i64) -> Vec<Sung> {
        let start = match self.lines.iter().rfind(|l| l.at <= pos) {
            Some(l) => l.until,
            None => pos.max(0) / TITLE_MS * TITLE_MS,
        };
        let group = (start / 1000).unsigned_abs() as usize * 2;
        let g: Vec<(usize, usize)> = crate::lyric_screen::phrases(self.title.len());
        self.title.iter().enumerate().map(|(k, w)| Sung { text: w.clone(), at: start + 260 * k as i64, line: 0, group: group + g.iter().position(|(a, b)| k >= *a && k < *b).unwrap_or(0) }).collect()
    }

    /// How far the wipe between two verses is (0 to 1), if one is going on.
    fn wipe(&self, pos: i64) -> Option<(f32, usize, usize)> {
        let change = |from: usize, to: usize, at: i64| {
            let u = (pos - at + WIPE_MS / 2) as f32 / WIPE_MS as f32;
            (from != to && (0.0..1.0).contains(&u)).then_some((u, from, to))
        };
        if self.lines.is_empty() {
            let n = (pos.max(0) + TITLE_MS / 2) / TITLE_MS;
            return if n > 0 { change(n as usize - 1, n as usize, n * TITLE_MS) } else { None };
        }
        let i = self.lines.iter().position(|l| l.at + WIPE_MS > pos)?;
        (i.max(1)..(i + 2).min(self.lines.len())).find_map(|k| change(self.lines[k - 1].verse, self.lines[k].verse, self.lines[k].at))
    }
}
const WIPE_MS: i64 = 520;

// ——— colours ———

type Rgb = (f32, f32, f32);

fn hsl(h: f32, s: f32, l: f32) -> Rgb {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0).rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match (h.rem_euclid(360.0) / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    (r + m, g + m, b + m)
}

fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb {
    (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k, a.2 + (b.2 - a.2) * k)
}

fn col(c: Rgb, a: f32) -> D2D1_COLOR_F {
    // (in steps: a brush is kept for each colour)
    D2D1_COLOR_F { r: c.0.clamp(0.0, 1.0), g: c.1.clamp(0.0, 1.0), b: c.2.clamp(0.0, 1.0), a: (a.clamp(0.0, 1.0) * 24.0).round() / 24.0 }
}

fn light(c: Rgb) -> f32 {
    let f = |x: f32| if x <= 0.03928 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) };
    0.2126 * f(c.0) + 0.7152 * f(c.1) + 0.0722 * f(c.2)
}

fn contrast(a: Rgb, b: Rgb) -> f32 {
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// `c`, darker or lighter until it can be read on all of `on`.
fn readable(c: Rgb, on: &[Rgb], least: f32) -> Rgb {
    let worst = |c: Rgb| on.iter().map(|b| contrast(c, *b)).fold(f32::MAX, f32::min);
    let ways = [(0.0, 0.0, 0.0), (1.0, 1.0, 1.0)].map(|to| (0..=20).map(|k| mix(c, to, k as f32 / 20.0)).enumerate().find(|(_, x)| worst(*x) >= least));
    match ways {
        [Some(a), Some(b)] => if a.0 <= b.0 { a.1 } else { b.1 },
        [Some(a), None] | [None, Some(a)] => a.1,
        _ => if worst((0.0, 0.0, 0.0)) > worst((1.0, 1.0, 1.0)) { (0.0, 0.0, 0.0) } else { (1.0, 1.0, 1.0) },
    }
}

/// The three hues a cover is about.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Palette {
    h: [f32; 3],
    /// How colourful it is on the whole (a grey cover gets quieter colours).
    s: f32,
    /// How bright.
    l: f32,
}

impl Default for Palette {
    fn default() -> Self {
        Self { h: [268.0, 172.0, 330.0], s: 0.8, l: 0.4 }
    }
}

/// From BGRA pixels.
fn palette(px: &[u8]) -> Palette {
    const N: usize = 24;
    let (mut bins, mut all, mut lit) = ([0.0f32; N], 0.0f32, 0.0f32);
    for p in px.chunks_exact(4) {
        let (b, g, r) = (p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0);
        let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
        let d = hi - lo;
        all += 1.0;
        lit += 0.3 * r + 0.59 * g + 0.11 * b;
        if d < 0.08 || hi < 0.12 {
            continue;
        }
        let h = if hi == r { ((g - b) / d).rem_euclid(6.0) } else if hi == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 } * 60.0;
        bins[(h / 360.0 * N as f32) as usize % N] += d * hi;
    }
    let sum: f32 = bins.iter().sum();
    if all == 0.0 || sum / all < 0.012 {
        return Palette { s: 0.45, l: lit / all.max(1.0), ..Default::default() };
    }
    let smooth: Vec<f32> = (0..N).map(|i| bins[i] + 0.5 * (bins[(i + 1) % N] + bins[(i + N - 1) % N])).collect();
    let mut found: Vec<f32> = Vec::new();
    let mut order: Vec<usize> = (0..N).collect();
    order.sort_by(|a, b| smooth[*b].total_cmp(&smooth[*a]));
    let away = |a: f32, b: f32| (a - b).rem_euclid(360.0).min((b - a).rem_euclid(360.0));
    for i in order {
        let h = (i as f32 + 0.5) * 360.0 / N as f32;
        if smooth[i] > sum * 0.07 && found.iter().all(|f| away(*f, h) >= 44.0) {
            found.push(h);
        }
    }
    // a cover of one colour: what goes well with it
    let h0 = found.first().copied().unwrap_or(268.0);
    for turn in [45.0, 300.0, 165.0] {
        let h = (h0 + turn) % 360.0;
        if found.len() < 3 && found.iter().all(|f| away(*f, h) >= 30.0) {
            found.push(h);
        }
    }
    found.resize(3, h0);
    Palette { h: [found[0], found[1], found[2]], s: (0.62 + sum / all * 1.4).min(0.95), l: lit / all }
}

impl Palette {
    fn vivid(&self, i: usize) -> Rgb {
        hsl(self.h[i], self.s, 0.52)
    }
    fn pale(&self, i: usize) -> Rgb {
        hsl(self.h[i], self.s, 0.8)
    }
    fn deep(&self, i: usize) -> Rgb {
        hsl(self.h[i], self.s * 0.8, 0.1)
    }
    /// Two flat colours, and letters that can be read on both.
    fn flat(&self) -> [Rgb; 3] {
        // (light enough for dark letters)
        let one = (0..45).map(|k| hsl(self.h[1], 1.0, 0.5 + 0.01 * k as f32)).find(|c| light(*c) > 0.36).unwrap_or(self.pale(1));
        let two = mix(self.pale(1), (0.93, 0.89, 0.83), 0.6);
        // as colourful as it can be, and still dark enough
        let away = |h: f32| (h - self.h[1]).rem_euclid(360.0).min((self.h[1] - h).rem_euclid(360.0));
        let ink = [self.h[2], self.h[0]]
            .into_iter()
            .filter(|h| away(*h) > 50.0)
            .filter_map(|h| (0..50usize).find(|k| [one, two].iter().all(|b| contrast(hsl(h, 1.0, 0.5 - 0.01 * *k as f32), *b) >= 4.5)).map(|k| (k, h)))
            .min_by_key(|x| x.0)
            .map(|(k, h)| hsl(h, 1.0, 0.5 - 0.01 * k as f32));
        [one, two, ink.unwrap_or_else(|| readable(hsl(self.h[2], 1.0, 0.3), &[one, two], 4.6))]
    }
}

// ——— the beat ———

struct Beat {
    /// How loud its bass is, and each of its five bands (bass first).
    level: f32,
    bands: [f32; 5],
    avg: f32,
    /// 1 on a hit of the drum, then gone in a quarter second; the same for a clap.
    kick: f32,
    since: f32,
    snap: f32,
    high: f32,
    since_snap: f32,
    /// The time between two beats, and how sure that is (0 to 1).
    period: f32,
    sure: f32,
    /// The beats so far: it goes on evenly between two hits, and each hit sets it right.
    count: f32,
    /// 1 when the music breaks loose after a quiet part.
    burst: f32,
    since_burst: f32,
    soon: f32,
    before: f32,
    /// The last few seconds, and the song so far.
    lately: f32,
    usual: f32,
    /// Time that runs faster when it is loud: what drifts goes by it.
    flow: f32,
}

impl Default for Beat {
    fn default() -> Self {
        Self { level: 0.0, bands: [0.0; 5], avg: 0.0, kick: 0.0, since: 1.0, snap: 0.0, high: 0.0, since_snap: 1.0, period: 0.5, sure: 0.0, count: 0.0, burst: 0.0, since_burst: 0.0, soon: 0.3, before: 0.3, lately: 0.3, usual: 0.3, flow: 0.0 }
    }
}

impl Beat {
    /// How loud it is now next to the rest of the song: 0 quiet, 1 loud.
    fn heat(&self) -> f32 {
        (0.5 + (self.lately - self.usual) * 3.2).clamp(0.0, 1.0)
    }

    /// From one side to the other, a beat each way (-1 to 1): wide when the beat is clear.
    fn sway(&self) -> f32 {
        (self.count * std::f32::consts::PI).cos() * (0.25 + 0.75 * self.sure)
    }

    /// `dt` seconds later: the five bands as they are heard now (none: it can't be heard).
    fn hear(&mut self, heard: Option<[f32; 5]>, playing: bool, t: f32, dt: f32) {
        let bands = match heard {
            Some(b) if playing => b,
            // not heard (another device): a calm one, a clap on every second beat
            _ if playing => {
                let beat = t * 1.9;
                let (hit, clap) = ((-beat.fract() * 5.0).exp(), if beat as i64 % 2 == 1 { (-beat.fract() * 7.0).exp() } else { 0.0 });
                [0.25 + 0.45 * hit, 0.22 + 0.30 * hit, 0.30 + 0.14 * (t * 0.9).sin(), 0.20 + 0.30 * clap, 0.16 + 0.34 * clap]
            }
            _ => [0.0; 5],
        };
        let raw = (0.6 * bands[0] + 0.4 * bands[1]).min(1.0);
        let near = |now: f32, to: f32, rate: f32| now + (to - now) * (1.0 - (-dt * rate).exp());
        self.level = near(self.level, raw, if raw > self.level { 34.0 } else { 9.0 });
        for (b, to) in self.bands.iter_mut().zip(bands) {
            *b = near(*b, to, if to > *b { 30.0 } else { 7.0 });
        }
        self.avg = near(self.avg, self.level, 3.0);
        self.lately = near(self.lately, raw, 0.35);
        self.usual = near(self.usual, raw, 0.03);
        self.flow += dt * (0.55 + 0.7 * self.heat() + 1.3 * self.level);
        self.kick *= (-dt * 6.0).exp();
        self.snap *= (-dt * 8.0).exp();
        self.burst *= (-dt * 1.8).exp();
        self.since += dt;
        self.since_snap += dt;
        self.since_burst += dt;
        if playing {
            self.count += dt / self.period;
        }
        if self.level > self.avg * 1.15 + 0.05 && self.since > 0.18 {
            self.kick = self.kick.max(((self.level - self.avg) * 2.6).clamp(0.3, 1.0));
            self.keep_time(self.since);
            self.since = 0.0;
        }
        // a clap or a snare: high up, sudden
        let high = 0.5 * bands[3] + 0.5 * bands[4];
        if high > self.high * 1.25 + 0.07 && self.since_snap > 0.16 {
            self.snap = ((high - self.high) * 3.0).clamp(0.3, 1.0);
            self.since_snap = 0.0;
        }
        self.high = near(self.high, high, 6.0);
        // much louder than the last seconds: it breaks loose
        if playing {
            self.soon = near(self.soon, raw, 2.2);
            self.before = near(self.before, raw, 0.22);
        }
        if playing && self.soon > self.before * 1.45 + 0.05 && self.since_burst > 7.0 {
            (self.burst, self.since_burst) = (1.0, 0.0);
        }
    }

    /// A hit, `gap` seconds after the last one: how fast the song goes, and where its beats are.
    fn keep_time(&mut self, gap: f32) {
        if (0.24..2.2).contains(&gap) {
            // (two, or four, beats may have passed, or half of one)
            let mut one = gap;
            while one > 0.80 {
                one /= 2.0;
            }
            while one < 0.38 {
                one *= 2.0;
            }
            if (one - self.period).abs() < 0.06 {
                self.period += (one - self.period) * 0.18;
                self.sure = (self.sure + 0.12).min(1.0);
            } else {
                self.sure -= 0.10;
                if self.sure <= 0.0 {
                    (self.period, self.sure) = (one, 0.10);
                }
            }
        }
        // the hit is where a beat is (a hit between two beats changes nothing)
        let off = self.count - self.count.round();
        if off.abs() < 0.28 || self.sure < 0.3 {
            self.count -= off * 0.4;
        }
    }
}

// ——— letters as points ———

type Points = Vec<(f32, f32)>;

/// Takes a letter's outline from DirectWrite, its curves cut into short lines.
#[implement(ID2D1SimplifiedGeometrySink)]
struct Sink(Rc<std::cell::RefCell<Vec<Points>>>);

#[allow(non_snake_case)]
impl ID2D1SimplifiedGeometrySink_Impl for Sink_Impl {
    fn SetFillMode(&self, _: D2D1_FILL_MODE) {}
    fn SetSegmentFlags(&self, _: D2D1_PATH_SEGMENT) {}
    fn BeginFigure(&self, p: &Vector2, _: D2D1_FIGURE_BEGIN) {
        self.0.borrow_mut().push(vec![(p.X, p.Y)]);
    }
    fn AddLines(&self, p: *const Vector2, n: u32) {
        if let Some(f) = self.0.borrow_mut().last_mut() {
            f.extend(unsafe { std::slice::from_raw_parts(p, n as usize) }.iter().map(|p| (p.X, p.Y)));
        }
    }
    fn AddBeziers(&self, p: *const D2D1_BEZIER_SEGMENT, n: u32) {
        let mut v = self.0.borrow_mut();
        let Some(f) = v.last_mut() else { return };
        for b in unsafe { std::slice::from_raw_parts(p, n as usize) } {
            let a = *f.last().unwrap_or(&(0.0, 0.0));
            const STEPS: usize = 8;
            for i in 1..=STEPS {
                let t = i as f32 / STEPS as f32;
                let u = 1.0 - t;
                let (k0, k1, k2, k3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                f.push((k0 * a.0 + k1 * b.point1.X + k2 * b.point2.X + k3 * b.point3.X, k0 * a.1 + k1 * b.point1.Y + k2 * b.point2.Y + k3 * b.point3.Y));
            }
        }
    }
    fn EndFigure(&self, _: D2D1_FIGURE_END) {}
    fn Close(&self) -> windows::core::Result<()> {
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Face {
    /// Very heavy, for the poster, the tunnel and the clean line.
    Heavy,
    /// Bold, with serifs.
    Serif,
    /// Handwriting.
    Script,
}

struct Letter {
    /// In ems, the baseline at 0, down is more.
    lines: Vec<Points>,
    wide: f32,
}

/// A word, laid out on its baseline, in ems.
#[derive(Clone)]
struct Word {
    letters: Vec<(f32, Rc<Letter>)>,
    wide: f32,
    /// How tall a capital is.
    cap: f32,
}

#[derive(Default)]
struct Faces {
    faces: HashMap<Face, Vec<IDWriteFontFace>>,
    letters: HashMap<(Face, char), Option<Rc<Letter>>>,
    /// The drawings of this song.
    pictures: HashMap<&'static str, Option<ID2D1Bitmap1>>,
    cut: Cut,
}

/// Fonts that go with quick, hard songs, with any, and with soft ones (many PCs have only
/// some: the next one is taken).
type Fonts = &'static [(&'static str, i32)];
const HEAVY: [Fonts; 3] = [
    &[("Arial Black", 900), ("Franklin Gothic", 900), ("Franklin Gothic Heavy", 400), ("Impact", 400)],
    &[("Arial Black", 900), ("Segoe UI", 900), ("Gill Sans Ultra Bold", 400), ("Rockwell", 800)],
    &[("Cooper Black", 400), ("Arial Rounded MT Bold", 700), ("Berlin Sans FB", 700), ("Arial Black", 900)],
];
const SERIF: [Fonts; 3] = [
    &[("Bodoni MT", 900), ("Rockwell", 700), ("Bodoni MT", 700)],
    &[("Bodoni MT", 700), ("Century Schoolbook", 700), ("Elephant", 400)],
    &[("Century Schoolbook", 700), ("Goudy Old Style", 700), ("Georgia", 700), ("Bodoni MT", 700)],
];
const SCRIPT: [Fonts; 3] = [
    &[("Brush Script MT", 400), ("Vladimir Script", 400), ("Freestyle Script", 400)],
    &[("Edwardian Script ITC", 400), ("Kunstler Script", 400), ("Vivaldi", 400)],
    &[("Edwardian Script ITC", 400), ("Monotype Corsiva", 400), ("Lucida Calligraphy", 400)],
];

impl Faces {
    /// Another song: its own letters.
    fn wear(&mut self, cut: Cut) {
        if self.cut != cut {
            *self = Self { cut, ..Default::default() };
        }
    }

    fn picture(&mut self, gfx: &mut Gfx, e: &'static str) -> Option<ID2D1Bitmap1> {
        if self.pictures.len() > 24 {
            self.pictures.clear();
        }
        self.pictures.entry(e).or_insert_with(|| gfx.emoji(e, 320)).clone()
    }

    /// The first of these fonts that is on this PC, then ones for other alphabets.
    fn load(gfx: &Gfx, face: Face, cut: &Cut) -> Vec<IDWriteFontFace> {
        let (first, others): (&[(&str, i32)], &[(&str, i32)]) = match face {
            Face::Heavy => (&[("Arial Black", 900), ("Arial", 900), ("Segoe UI", 900)], &[("Segoe UI", 700), ("Yu Gothic UI", 700), ("Microsoft YaHei UI", 700), ("Malgun Gothic", 700)]),
            Face::Serif => (&[("Bodoni MT", 700), ("Century Schoolbook", 700), ("Georgia", 700), ("Times New Roman", 700)], &[("Georgia", 700), ("Times New Roman", 700), ("Yu Mincho", 700), ("Microsoft YaHei UI", 700), ("Malgun Gothic", 700)]),
            Face::Script => (&[("Edwardian Script ITC", 400), ("Monotype Corsiva", 400), ("Segoe Script", 700)], &[("Segoe Script", 700), ("Segoe UI", 400), ("Yu Gothic UI", 400), ("Microsoft YaHei UI", 400), ("Malgun Gothic", 400)]),
        };
        let get = |name: &str, weight: i32| unsafe {
            let mut all = None;
            gfx.dwrite.GetSystemFontCollection(&mut all, false).ok()?;
            let all = all?;
            let (mut i, mut there) = (0u32, BOOL(0));
            all.FindFamilyName(&HSTRING::from(name), &mut i, &mut there).ok()?;
            if !there.as_bool() {
                return None;
            }
            all.GetFontFamily(i).ok()?.GetFirstMatchingFont(DWRITE_FONT_WEIGHT(weight), DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL).ok()?.CreateFontFace().ok()
        };
        let kind = ((cut.soft * 3.0) as usize).min(2);
        let own = match face {
            Face::Heavy => HEAVY[kind],
            Face::Serif => SERIF[kind],
            Face::Script => SCRIPT[kind],
        };
        // (from its own place in the list, round)
        let at = cut.pick(10 + face as usize, own.len());
        let own = own[at..].iter().chain(&own[..at]);
        let mut v: Vec<IDWriteFontFace> = own.chain(first.iter()).find_map(|(n, w)| get(n, *w)).into_iter().collect();
        v.extend(others.iter().filter_map(|(n, w)| get(n, *w)));
        v
    }

    fn letter(&mut self, gfx: &Gfx, face: Face, c: char) -> Option<Rc<Letter>> {
        if let Some(l) = self.letters.get(&(face, c)) {
            return l.clone();
        }
        let faces = self.faces.entry(face).or_insert_with(|| Self::load(gfx, face, &self.cut));
        let made = faces.iter().find_map(|f| unsafe {
            let mut g = 0u16;
            f.GetGlyphIndices(&(c as u32), 1, &mut g).ok()?;
            if g == 0 {
                return None;
            }
            let mut m = DWRITE_FONT_METRICS::default();
            f.GetMetrics(&mut m);
            let mut size = DWRITE_GLYPH_METRICS::default();
            f.GetDesignGlyphMetrics(&g, 1, &mut size, false).ok()?;
            let got = Rc::new(std::cell::RefCell::new(Vec::new()));
            let sink: ID2D1SimplifiedGeometrySink = Sink(got.clone()).into();
            f.GetGlyphRunOutline(1.0, &g, None, None, 1, false, false, &sink).ok()?;
            let lines = got.borrow().iter().filter(|p: &&Points| p.len() > 2).cloned().collect();
            Some(Rc::new(Letter { lines, wide: size.advanceWidth as f32 / m.designUnitsPerEm.max(1) as f32 }))
        });
        self.letters.insert((face, c), made.clone());
        made
    }

    fn word(&mut self, gfx: &Gfx, face: Face, text: &str) -> Word {
        let (mut x, mut letters) = (0.0, Vec::new());
        for c in text.chars() {
            if c == ' ' {
                x += 0.27;
            } else if let Some(l) = self.letter(gfx, face, c) {
                letters.push((x, l.clone()));
                x += l.wide;
            }
        }
        Word { letters, wide: x.max(0.05), cap: match face { Face::Script => 0.6, _ => 0.71 } }
    }
}

/// Alphabets whose letters join or change with their neighbours: these outlines would be wrong.
fn joined_up(s: &str) -> bool {
    s.chars().any(|c| matches!(c as u32, 0x0590..=0x0EFF | 0x1000..=0x109F | 0x1780..=0x17FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF))
}

// ——— moving ———

fn ease(p: f32) -> f32 {
    let q = 1.0 - p.clamp(0.0, 1.0);
    1.0 - q * q * q
}

/// Goes a little too far, and comes back.
fn spring(p: f32) -> f32 {
    let q = p.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.4 * q * q * q + 1.4 * q * q
}

/// How far the light around a word reaches.
fn h_of(h: f32) -> f32 {
    h * 0.022
}

fn since(pos: i64, at: i64, ms: f32) -> f32 {
    ((pos - at) as f32 / ms).clamp(0.0, 1.0)
}

/// The same number for the same thing, 0 to 1.
fn dice(a: usize, b: usize) -> f32 {
    let mut x = (a as u32).wrapping_mul(0x9E37_79B9) ^ (b as u32).wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x % 10_000) as f32 / 10_000.0
}

type Point = (f32, f32);

/// Takes the unit square to any four corners (left top, right top, right bottom, left bottom),
/// as a photo of a wall seen from the side.
#[derive(Clone, Copy)]
struct Quad([f32; 8]);

impl Quad {
    fn new(p: [Point; 4]) -> Self {
        let [a, b, c, d] = p;
        let (sx, sy) = (a.0 - b.0 + c.0 - d.0, a.1 - b.1 + c.1 - d.1);
        let (d1x, d2x, d1y, d2y) = (b.0 - c.0, d.0 - c.0, b.1 - c.1, d.1 - c.1);
        let det = d1x * d2y - d2x * d1y;
        let (g, h) = if det.abs() < 1e-6 { (0.0, 0.0) } else { ((sx * d2y - d2x * sy) / det, (d1x * sy - sx * d1y) / det) };
        Self([b.0 - a.0 + g * b.0, d.0 - a.0 + h * d.0, a.0, b.1 - a.1 + g * b.1, d.1 - a.1 + h * d.1, a.1, g, h])
    }

    fn at(&self, u: f32, v: f32) -> Point {
        let m = &self.0;
        let w = (m[6] * u + m[7] * v + 1.0).max(0.02);
        ((m[0] * u + m[1] * v + m[2]) / w, (m[3] * u + m[4] * v + m[5]) / w)
    }
}

/// The song's stage: what is kept while it plays.
pub struct Stage {
    song: String,
    score: Score,
    art: Option<ID2D1Bitmap1>,
    art_key: String,
    /// The cover it waits for, since when.
    waits: Option<(String, Instant)>,
    colours: Palette,
    faces: Faces,
    beat: Beat,
    /// When the last picture was drawn, on the clock its background goes by.
    last: Option<f32>,
    /// The look each verse was given.
    looks: Vec<usize>,
    /// On the desktop with others: is it the main screen's?
    pair: Option<bool>,
    /// It is light now: dark writing suits it.
    pub bright: bool,
    /// With the hour in the corner (not on the desktop: that has its own).
    pub clocked: bool,
    born: Instant,
    /// (tests) The time the background is at.
    pub clock: Option<f32>,
}

/// One frame of it.
struct Pen<'a> {
    gfx: &'a mut Gfx,
    dc: &'a ID2D1DeviceContext,
    faces: &'a mut Faces,
    base: Matrix3x2,
    a: D2D_RECT_F,
    w: f32,
    h: f32,
    cx: f32,
    cy: f32,
    c: Palette,
    t: f32,
    pos: i64,
    level: f32,
    kick: f32,
    /// The five bands, a clap, from side to side with the beat, and the beats so far.
    bands: [f32; 5],
    snap: f32,
    sway: f32,
    beats: f32,
    flow: f32,
    cut: Cut,
}

impl Default for Stage {
    fn default() -> Self {
        Self::new()
    }
}

impl Stage {
    pub fn new() -> Self {
        Self {
            song: String::new(),
            score: Score::default(),
            art: None,
            art_key: String::new(),
            waits: None,
            colours: Palette::default(),
            faces: Faces::default(),
            beat: Beat::default(),
            last: None,
            looks: Vec::new(),
            pair: None,
            bright: false,
            clocked: true,
            born: Instant::now(),
            clock: None,
        }
    }

    /// What plays. Cheap when it is the same as before.
    pub fn song(&mut self, title: &str, artist: &str, lyrics: Option<&Lyrics>) {
        let key = format!("{title}\u{1}{artist}\u{1}{}", lyrics.map_or(0, |l| l.lines.len()));
        if key != self.song {
            self.song = key;
            self.score = score(title, artist, lyrics);
            self.looks.clear();
            // slow words are soft; without words, whatever the song's number says
            let slow = if self.score.lines.is_empty() { dice(self.score.seed % 1_000_003, 1) } else { (1.0 - (self.score.pace - 1.0) / 2.4).clamp(0.0, 0.999) };
            self.faces.wear(Cut { seed: self.score.seed, soft: slow });
        }
    }

    /// One of the desktop's screens: the main one, or one that shows another look.
    pub fn pair(&mut self, main: bool) {
        self.pair = Some(main);
    }

    /// Whether this cover is the one it has.
    pub fn has_cover(&self, key: &str) -> bool {
        self.art_key == key
    }

    /// The new song's cover isn't there yet; after a moment, the old one goes.
    pub fn wait_for(&mut self, key: &str) {
        match &self.waits {
            Some((k, at)) if k == key => {
                if at.elapsed().as_secs() >= 3 && self.art.is_some() {
                    self.art = None;
                    self.colours = Palette::default();
                }
            }
            _ => self.waits = Some((key.to_string(), Instant::now())),
        }
    }

    pub fn cover(&mut self, gfx: &mut Gfx, key: &str, art: Option<ID2D1Bitmap1>) {
        self.waits = None;
        self.art_key = key.to_string();
        self.colours = art.as_ref().and_then(|b| gfx.pixels(b, 48)).map(|px| palette(&px)).unwrap_or_default();
        self.art = art;
    }

    /// Lets go of what can be made again.
    pub fn rest(&mut self) {
        self.art = None;
        self.art_key.clear();
        self.faces = Faces::default();
    }

    /// The look of a verse. Settled when it starts, by what the words are like and how the
    /// music sounds then; a chorus looks the same each time.
    fn look(&mut self, verse: usize) -> usize {
        while self.looks.len() <= verse {
            let k = self.looks.len();
            let v = self.score.verses.get(k).cloned().unwrap_or(Verse { pace: 1.0 + 2.0 * self.beat.heat(), long: 4.0, line: 3.0, ..Default::default() });
            // (what the main screen shows then, whichever of them gets there first)
            let taken = match self.pair {
                Some(main) => {
                    let mut p = PAIR.lock().unwrap_or_else(|e| e.into_inner());
                    if p.0 != self.score.seed {
                        *p = (self.score.seed, Vec::new());
                    }
                    if p.1.len() == k {
                        let same = v.again.and_then(|a| self.score.verses[..k].iter().position(|o| o.again == Some(a)));
                        let look = same.map(|i| p.1[i]).unwrap_or_else(|| suits(&v, &self.faces.cut, &self.colours, self.art.is_some(), self.beat.heat(), k, &p.1, 0));
                        p.1.push(look);
                    }
                    let theirs = p.1.get(k).copied();
                    if let (true, Some(l)) = (main, theirs) {
                        self.looks.push(l);
                        continue;
                    }
                    let lock = choice();
                    if lock > 0 { lock } else { theirs.unwrap_or(0) }
                }
                None => 0,
            };
            let same = v.again.and_then(|a| self.score.verses[..k].iter().position(|o| o.again == Some(a)));
            let look = match same {
                Some(i) => self.looks[i],
                None => suits(&v, &self.faces.cut, &self.colours, self.art.is_some(), self.beat.heat(), k, &self.looks, taken),
            };
            self.looks.push(look);
        }
        self.looks[verse]
    }

    /// Draws the moment `pos` ms into the song. True while something moves fast.
    pub fn paint(&mut self, gfx: &mut Gfx, dc: &ID2D1DeviceContext, a: D2D_RECT_F, pos: i64, playing: bool, lock: usize) -> bool {
        let t = self.clock.unwrap_or_else(|| self.born.elapsed().as_secs_f32());
        let dt = self.last.map_or(0.0, |l| (t - l).clamp(0.0, 0.1));
        self.last = Some(t);
        self.beat.hear(crate::spectrum::now(), playing, t, dt);
        let flow = if self.clock.is_some() { t * 1.6 } else { self.beat.flow };
        let (line, verse) = self.score.at(pos);
        let mut wipe = self.score.wipe(pos).map(|(u, a, b)| (u, self.look(a), self.look(b))).filter(|w| w.1 != w.2);
        let mut style = self.look(verse);
        if lock > 0 {
            (style, wipe) = (lock, None);
        }
        // the wipe hides the moment it changes
        if let Some((u, from, to)) = wipe {
            style = if u < 0.5 { from } else { to };
        }
        let on = line.or_else(|| self.score.lines.iter().rposition(|l| l.at <= pos)).unwrap_or(0);
        self.bright = matches!(style, SPLIT | COMIC | MARKER | CUTOUT) || (style == HAND && !by_night(on));
        let title = self.score.title_line(pos);
        let cut = self.faces.cut;
        let mut base = Matrix3x2::identity();
        unsafe { dc.GetTransform(&mut base) };
        let (w, h) = (a.right - a.left, a.bottom - a.top);
        let moved = moving(style, &self.beat, a) * base;
        let mut p = Pen {
            gfx,
            dc,
            faces: &mut self.faces,
            base: moved,
            a,
            w,
            h,
            cx: a.left + w / 2.0,
            cy: a.top + h / 2.0,
            c: self.colours,
            t,
            pos,
            level: self.beat.level,
            kick: self.beat.kick,
            bands: self.beat.bands,
            snap: self.beat.snap,
            sway: self.beat.sway(),
            beats: self.beat.count,
            flow,
            cut,
        };
        unsafe { dc.PushAxisAlignedClip(&a, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
        unsafe { dc.SetTransform(&moved) };
        // every word so far; between two verses, the title
        let (words, now): (&[Sung], usize) = match line {
            Some(i) => {
                let l = &self.score.lines[i];
                let n = self.score.words[l.words.clone()].iter().rposition(|w| w.at <= pos).unwrap_or(0) + l.words.start;
                (&self.score.words, n)
            }
            None => (&title, title.iter().rposition(|w| w.at <= pos).unwrap_or(0)),
        };
        let busy = if words.is_empty() {
            p.air(0);
            false
        } else if joined_up(&words[now].text) {
            p.air(0);
            let line: Vec<&str> = words.iter().filter(|w| w.line == words[now].line).map(|w| w.text.as_str()).collect();
            p.simple(&line.join(" "));
            false
        } else {
            match style {
                POSTER => p.poster(words, now, self.art.as_ref()),
                TUNNEL => p.tunnel(words, now),
                SPLIT => p.split(words, now),
                SHAPE => p.shape(words, now),
                NEON => p.neon(words, now),
                RECORD => p.record(words, now, self.art.as_ref()),
                WAVES => p.waves(words, now),
                COMIC => p.comic(words, now),
                FILM => p.film(words, now, self.art.as_ref()),
                LIGHTS => p.lights(words, now),
                BALL => p.ball(words, now),
                MARKER => p.marker(words, now),
                DOTS => p.dots(words, now),
                KEYBOARD => p.keyboard(words, now),
                CUBES => p.cubes(words, now),
                CITY => p.city(words, now),
                CUTOUT => p.cutout(words, now),
                ECHO => p.echo(words, now),
                _ => p.hand(words, now),
            }
            pos - words[now].at < 650
        };
        // (the small writing stands still)
        p.camera_off(base);
        if line.is_none() && !self.score.artist.is_empty() {
            p.byline(&self.score.artist.clone(), style);
        }
        if self.clocked {
            p.hour(style, words.get(now).map_or(0, |w| w.line));
        }
        if let Some((u, ..)) = wipe {
            p.curtain(u);
        }
        unsafe { dc.PopAxisAlignedClip() };
        busy || wipe.is_some()
    }
}

/// Half a poster: its rows of letters (when each comes, is it the big one), their sizes and places,
/// where it leans, (width, height, left, top), the lower half, mirrored.
type Block = (Vec<(Word, Vec<(i64, i64)>, bool)>, Vec<f32>, Vec<(f32, f32)>, Quad, (f32, f32, f32, f32), bool, bool);
type Point3 = (f32, f32, f32);

/// Where one letter of a word is, away from its place on the line.
#[derive(Clone, Copy)]
struct Loose {
    dx: f32,
    dy: f32,
    turn: f32,
    grow: f32,
    a: f32,
}

const PLACED: Loose = Loose { dx: 0.0, dy: 0.0, turn: 0.0, grow: 1.0, a: 1.0 };

/// The whole picture goes with the music: from side to side with the beat, a push on every hit,
/// a big one when the song breaks loose. Never so far that its edges show.
fn moving(style: usize, b: &Beat, a: D2D_RECT_F) -> Matrix3x2 {
    let much = match style {
        // (its lamps would flicker)
        LIGHTS => return Matrix3x2::identity(),
        FILM | HAND | MARKER => 0.35,
        RECORD | KEYBOARD | NEON => 0.6,
        _ => 1.0,
    } * (0.55 + 0.75 * b.heat());
    let (w, h) = (a.right - a.left, a.bottom - a.top);
    let sway = b.sway() * much;
    let (turn, aside) = (0.0055 * sway, 0.0035 * sway);
    let near = 1.0 + turn.abs() * (w / h).max(h / w) + 2.0 * aside.abs() + (0.016 * b.kick + 0.055 * b.burst) * much;
    let mid = Vector2 { X: (a.left + a.right) / 2.0, Y: (a.top + a.bottom) / 2.0 };
    let (sn, cs) = turn.sin_cos();
    let (c, s) = (cs * near, sn * near);
    Matrix3x2 { M11: c, M12: s, M21: -s, M22: c, M31: mid.X - mid.X * c + mid.Y * s + aside * w, M32: mid.Y - mid.X * s - mid.Y * c }
}

/// Which word of a group is the big one.
fn hero(words: &[Sung]) -> usize {
    (0..words.len()).max_by_key(|k| (words[*k].text.chars().filter(|c| c.is_alphanumeric()).count(), std::cmp::Reverse(*k))).unwrap_or(0)
}

/// Now and then the paper is black.
fn by_night(line: usize) -> bool {
    line % 3 == 2
}

/// Without the commas and quotes around it.
fn bare(w: &str) -> String {
    w.trim_matches(|c: char| !c.is_alphanumeric()).to_string()
}

impl Pen<'_> {
    /// Looks at what is sung so far, as close as it can: near on the first word, further away
    /// with every one that comes. `seen`: when a word comes, and all there is to see from then
    /// (left, top, right, bottom). Returns how things stood before.
    fn camera(&mut self, seen: &[(i64, [f32; 4])], (wide, tall): (f32, f32), most: f32) -> Matrix3x2 {
        let was = self.base;
        let mut at: Option<Point3> = None;
        for (when, b) in seen {
            // (it moves a little before the word)
            let q = ease((self.pos + 150 - when) as f32 / 460.0);
            if q <= 0.0 && at.is_some() {
                break;
            }
            let near = (self.w * wide / (b[2] - b[0]).max(1.0)).min(self.h * tall / (b[3] - b[1]).max(1.0)).clamp(0.85, most);
            let to = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0, near);
            at = Some(at.map_or(to, |a| (a.0 + (to.0 - a.0) * q, a.1 + (to.1 - a.1) * q, a.2 + (to.2 - a.2) * q)));
        }
        if let Some((x, y, z)) = at {
            self.base = Matrix3x2 { M11: z, M12: 0.0, M21: 0.0, M22: z, M31: self.cx - x * z, M32: self.cy - y * z } * was;
            unsafe { self.dc.SetTransform(&self.base) };
        }
        was
    }

    fn camera_off(&mut self, was: Matrix3x2) {
        self.base = was;
        unsafe { self.dc.SetTransform(&was) };
    }

    // ——— basic strokes ———

    fn brush(&self, c: Rgb, a: f32) -> Option<ID2D1Brush> {
        // (nearly equal colours share a brush: some change with every frame)
        let near = |v: f32| (v * 96.0).round() / 96.0;
        let c = (near(c.0), near(c.1), near(c.2));
        self.gfx.solid(col(c, a)).map(|b| b.into())
    }

    fn fill(&self, r: D2D_RECT_F, b: &ID2D1Brush) {
        unsafe { self.dc.FillRectangle(&r, b) };
    }

    fn blob(&self, x: f32, y: f32, rx: f32, ry: f32, c: Rgb, a: f32) {
        let k = |a: f32| D2D1_COLOR_F { r: c.0, g: c.1, b: c.2, a };
        if let Some(b) = self.gfx.radial((x, y), rx, ry, &[(0.0, k(a)), (0.35, k(a * 0.72)), (0.7, k(a * 0.22)), (1.0, k(0.0))]) {
            self.fill(self.a, &b.into());
        }
    }

    /// The shape of `word`, every point put in place by `map` (from ems); `show` is how far
    /// each letter has come (0 to 1). `fine`: long straight parts are cut, so they can bend.
    fn outline(&self, word: &Word, map: impl Fn(f32, f32) -> Point, show: impl Fn(usize) -> f32, fine: bool) -> Option<ID2D1PathGeometry1> {
        unsafe {
            let path = self.gfx.factory.CreatePathGeometry().ok()?;
            let sink = path.Open().ok()?;
            sink.SetFillMode(D2D1_FILL_MODE_WINDING);
            let mut pts: Vec<Vector2> = Vec::new();
            for (k, (x, l)) in word.letters.iter().enumerate() {
                let s = show(k);
                if s <= 0.01 {
                    continue;
                }
                let (mx, my) = (x + l.wide / 2.0, -word.cap / 2.0);
                let put = |q: Point| {
                    let (px, py) = map(mx + (x + q.0 - mx) * s, my + (q.1 - my) * s);
                    Vector2 { X: px, Y: py }
                };
                for f in &l.lines {
                    pts.clear();
                    for i in 0..f.len() {
                        let (a, b) = (f[i], f[(i + 1) % f.len()]);
                        pts.push(put(a));
                        if fine {
                            let n = (((b.0 - a.0).abs() + (b.1 - a.1).abs()) / 0.12) as usize;
                            for j in 1..=n {
                                let q = j as f32 / (n + 1) as f32;
                                pts.push(put((a.0 + (b.0 - a.0) * q, a.1 + (b.1 - a.1) * q)));
                            }
                        }
                    }
                    sink.BeginFigure(pts[0], D2D1_FIGURE_BEGIN_FILLED);
                    sink.AddLines(&pts[1..]);
                    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                }
            }
            sink.Close().ok()?;
            Some(path)
        }
    }

    fn put(&self, g: &ID2D1PathGeometry1, b: &ID2D1Brush, dx: f32, dy: f32) {
        unsafe {
            if dx != 0.0 || dy != 0.0 {
                self.dc.SetTransform(&(Matrix3x2::translation(dx, dy) * self.base));
            }
            self.dc.FillGeometry(g, b, None);
            if dx != 0.0 || dy != 0.0 {
                self.dc.SetTransform(&self.base);
            }
        }
    }

    /// The same, with every edge moved out a little: heavier than any font.
    fn put_fat(&self, g: &ID2D1PathGeometry1, b: &ID2D1Brush, dx: f32, dy: f32, fat: f32) {
        self.put(g, b, dx, dy);
        unsafe {
            self.dc.SetTransform(&(Matrix3x2::translation(dx, dy) * self.base));
            self.dc.DrawGeometry(g, b, fat, self.gfx.round_stroke());
            self.dc.SetTransform(&self.base);
        }
    }

    /// Letters with a body: `deep` thick, going back towards (vx, vy), lit from above left.
    #[allow(clippy::too_many_arguments)]
    fn solid(&self, g: &ID2D1PathGeometry1, face: &ID2D1Brush, c: Rgb, fat: f32, deep: f32, (vx, vy): Point, layers: usize) {
        let all = self.gfx.ready(self.dc, g, fat);
        if all.is_empty() {
            return self.put_fat(g, face, 0.0, 0.0, fat.max(0.1));
        }
        // how much smaller its back is
        let far = deep / self.h * 0.9;
        let (near, back) = (mix(c, self.c.deep(0), 0.34), mix(c, self.c.deep(0), 0.80));
        unsafe {
            for s in (1..=layers).rev() {
                let k = s as f32 / layers as f32;
                let z = 1.0 - far * k;
                let m = Matrix3x2 { M11: z, M12: 0.0, M21: 0.0, M22: z, M31: vx * (1.0 - z) + deep * 0.22 * k, M32: vy * (1.0 - z) + deep * 0.62 * k };
                self.dc.SetTransform(&(m * self.base));
                if let Some(b) = self.brush(mix(near, back, k), 1.0) {
                    Gfx::draw_ready(self.dc, &all, &b);
                }
            }
            // its upper edge catches the light
            let edge = (self.h * 0.0022).max(0.7);
            self.dc.SetTransform(&(Matrix3x2::translation(-edge * 0.6, -edge) * self.base));
            if let Some(b) = self.brush(mix(c, (1.0, 1.0, 1.0), 0.78), 1.0) {
                Gfx::draw_ready(self.dc, &all, &b);
            }
            self.dc.SetTransform(&self.base);
        }
        Gfx::draw_ready(self.dc, &all, face);
    }

    /// Draws `f` standing a little above the page: with a soft shadow.
    fn lifted(&mut self, by: f32, f: impl FnOnce(&mut Pen)) {
        let Some((list, dc)) = self.gfx.record() else { return };
        f(&mut Pen { gfx: &mut *self.gfx, dc: &dc, faces: &mut *self.faces, base: Matrix3x2::identity(), ..*self });
        if Gfx::recorded(&list, &dc) {
            unsafe {
                self.dc.SetTransform(&(Matrix3x2::translation(by * 0.5, by) * self.base));
                let faded = Gfx::push_opacity(self.dc, self.a, 0.36);
                self.gfx.draw_blurred(self.dc, &list, by * 0.55, None);
                if faded {
                    Gfx::pop_clip(self.dc);
                }
                self.dc.SetTransform(&self.base);
                self.dc.DrawImage(&list, None, None, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_COMPOSITE_MODE_SOURCE_OVER);
            }
        }
    }

    /// A drawing in full colour, `size` tall, its middle at (x, y).
    fn drawing(&mut self, e: &'static str, x: f32, y: f32, size: f32, turn: f32, a: f32) {
        let Some(pic) = self.faces.picture(self.gfx, e) else { return };
        // (it fills about 70% of its picture)
        let s = size * 1.4;
        unsafe {
            self.dc.SetTransform(&(Matrix3x2::rotation_around(turn, Vector2 { X: x, Y: y }) * self.base));
            Gfx::draw_bitmap(self.dc, &pic, rect(x - s / 2.0, y - s / 2.0, s, s), a, None);
            self.dc.SetTransform(&self.base);
        }
    }

    /// Specks of light, some close and out of focus: the room between the words and you.
    fn specks(&mut self, n: usize, c: Rgb) {
        for i in 0..n {
            let near = dice(i, 31);
            let run = (self.flow * (0.012 + 0.03 * near) + dice(i, 32)).fract();
            let x = self.a.left + self.w * (dice(i, 33) + 0.06 * (self.flow * 0.2 + i as f32).sin()).rem_euclid(1.0);
            let y = self.a.bottom - self.h * (run * 1.2 - 0.1);
            let r = self.h * (0.004 + 0.022 * near * near) * (1.0 + 0.5 * self.kick);
            let a = (run * std::f32::consts::PI).sin() * (0.75 - 0.5 * near);
            let k = |a: f32| col(c, a);
            if let Some(b) = self.gfx.radial((x, y), r, r, &[(0.0, k(a)), (0.6, k(a * 0.8)), (1.0, k(0.0))]) {
                self.fill(rect(x - r, y - r, r * 2.0, r * 2.0), &b.into());
            }
        }
    }

    /// Letters come one after the other, quickly.
    fn typed(pos: i64, at: i64, n: usize) -> impl Fn(usize) -> f32 {
        let step = (260.0 / n.max(1) as f32).min(48.0);
        move |k| {
            let p = ((pos - at) as f32 - k as f32 * step) / 170.0;
            if p <= 0.0 { 0.0 } else { spring(p) }
        }
    }

    /// `text` centred on (x, y), `size` tall (its em), turned by `angle`.
    #[allow(clippy::too_many_arguments)]
    fn flat(&mut self, face: Face, text: &str, x: f32, y: f32, size: f32, angle: f32, slant: f32, c: Rgb, a: f32, show: impl Fn(usize) -> f32) {
        let w = self.faces.word(self.gfx, face, text);
        let (sn, cs) = angle.sin_cos();
        let (mx, my) = (w.wide / 2.0, -w.cap / 2.0);
        let map = |u: f32, v: f32| {
            let (dx, dy) = ((u - mx - (v - my) * slant) * size, (v - my) * size);
            (x + dx * cs - dy * sn, y + dx * sn + dy * cs)
        };
        if let (Some(g), Some(b)) = (self.outline(&w, map, show, false), self.brush(c, a)) {
            self.put(&g, &b, 0.0, 0.0);
        }
    }

    /// Draws `f` out of focus: `sigma` wide, all round or (in degrees) one way.
    fn soft(&mut self, sigma: f32, along: Option<f32>, f: impl FnOnce(&mut Pen)) {
        let Some((list, dc)) = self.gfx.record() else { return };
        f(&mut Pen { gfx: &mut *self.gfx, dc: &dc, faces: &mut *self.faces, base: Matrix3x2::identity(), ..*self });
        if Gfx::recorded(&list, &dc) {
            self.gfx.draw_blurred(self.dc, &list, sigma, along);
        }
    }

    /// Every letter by itself: `f` says how far it is moved, turned, grown and faded.
    #[allow(clippy::too_many_arguments)]
    fn letters(&mut self, face: Face, text: &str, x: f32, y: f32, size: f32, angle: f32, c: Rgb, f: impl Fn(usize) -> Loose) {
        let w = self.faces.word(self.gfx, face, text);
        let (sn, cs) = angle.sin_cos();
        let (mx, my) = (w.wide / 2.0, -w.cap / 2.0);
        for (k, (lx, l)) in w.letters.iter().enumerate() {
            let o = f(k);
            if o.a <= 0.01 {
                continue;
            }
            // its middle on the line, then where it is put
            let (cx, cy) = ((lx + l.wide / 2.0 - mx) * size, 0.0);
            let (px, py) = (x + cx * cs - cy * sn + o.dx, y + cx * sn + cy * cs + o.dy);
            let (s2, c2) = (angle + o.turn).sin_cos();
            let one = Word { letters: vec![(0.0, l.clone())], wide: l.wide, cap: w.cap };
            let g = self.outline(&one, |u, v| {
                let (dx, dy) = ((u - l.wide / 2.0) * size * o.grow, (v - my) * size * o.grow);
                (px + dx * c2 - dy * s2, py + dx * s2 + dy * c2)
            }, |_| 1.0, false);
            if let (Some(g), Some(b)) = (g, self.brush(c, o.a)) {
                self.put(&g, &b, 0.0, 0.0);
            }
        }
    }

    /// Letters fade in one after the other, turning into place.
    fn arriving(pos: i64, at: i64, n: usize, size: f32) -> impl Fn(usize) -> Loose {
        let step = (300.0 / n.max(1) as f32).min(55.0);
        move |k| {
            let p = ease(((pos - at) as f32 - k as f32 * step) / 240.0);
            Loose { dx: (1.0 - p) * size * 0.12, dy: -(1.0 - p) * size * 0.10, turn: (1.0 - p) * 0.55, grow: 0.8 + 0.2 * p, a: p }
        }
    }

    /// A fine grain over everything, so colours look printed and never in bands.
    fn grain(&mut self, a: f32) {
        let k = (self.t * 10.0) as usize;
        if let Some(b) = self.gfx.grain((dice(k, 1) * 256.0, dice(k, 2) * 256.0), a) {
            self.fill(self.a, &b);
        }
    }

    fn wide(&mut self, face: Face, text: &str) -> f32 {
        self.faces.word(self.gfx, face, text).wide
    }

    fn stroke(&self, pts: &[Point], c: Rgb, a: f32, width: f32, closed: bool) {
        self.gfx.stroke_path(self.dc, pts, col(c, a), width, D2D1_FIGURE_BEGIN_HOLLOW, if closed { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
    }

    fn polygon(&self, pts: &[Point], c: Rgb, a: f32) {
        if let Some(b) = self.brush(c, a) {
            self.gfx.fill_polygon(self.dc, pts, &b);
        }
    }

    /// Clouds of the cover's colours, drifting: dark in the corners, a pale light from below.
    fn air(&mut self, kind: usize) {
        self.far(|p| p.clouds(kind));
        self.grain(0.05);
    }

    /// What has no edges is drawn an eighth as large, and spread out: far less work.
    fn far(&mut self, f: impl FnOnce(&mut Pen)) {
        const LESS: f32 = 8.0;
        let (w, h) = ((self.w / LESS).ceil().max(8.0) as u32, (self.h / LESS).ceil().max(8.0) as u32);
        let Some((pic, dc)) = self.gfx.aside(w, h, true) else { return };
        let base = Matrix3x2::translation(-self.a.left, -self.a.top) * Matrix3x2 { M11: w as f32 / self.w, M12: 0.0, M21: 0.0, M22: h as f32 / self.h, M31: 0.0, M32: 0.0 };
        unsafe { dc.SetTransform(&base) };
        f(&mut Pen { gfx: &mut *self.gfx, dc: &dc, faces: &mut *self.faces, base, ..*self });
        Gfx::aside_done(&dc);
        // (its outermost points would fade into nothing)
        Gfx::draw_bitmap(self.dc, &pic, self.a, 1.0, Some(rect(0.5, 0.5, w as f32 - 1.0, h as f32 - 1.0)));
    }

    fn clouds(&mut self, kind: usize) {
        let (t, w, h) = (self.flow * 0.20, self.w, self.h);
        let x = |k: f32| self.a.left + w * k;
        let y = |k: f32| self.a.top + h * k;
        let up = 1.0 + 0.10 * self.level + 0.07 * self.kick;
        if kind == 0 {
            let (rich, dark) = (hsl(self.c.h[0], 0.95 * self.c.s + 0.05, 0.47), hsl(self.c.h[0] - 22.0, self.c.s * 0.75, 0.085));
            let (pale, side) = (hsl(self.c.h[0] + 8.0, self.c.s, 0.84), hsl(self.c.h[2], self.c.s, 0.55));
            if let Some(b) = self.brush(rich, 1.0) {
                self.fill(self.a, &b);
            }
            self.blob(x(0.95 + 0.05 * t.sin()), y(0.72), w * 0.42, h * 0.7, side, 0.42);
            self.blob(x(0.60 + 0.08 * (t * 1.1).cos()), y(1.10 + 0.05 * t.sin()), w * 0.62 * up, h * 0.98 * up, pale, 0.95);
            self.blob(x(0.02 + 0.05 * (t * 0.8).cos()), y(0.04), w * 0.44, h * 0.98, dark, 1.0);
            self.blob(x(0.50 + 0.14 * t.sin()), y(-0.24), w * 0.62, h * 0.52, dark, 0.9);
            self.blob(x(0.97 + 0.04 * (t * 0.7).sin()), y(-0.04), w * 0.34, h * 0.60, dark, 0.95);
        } else {
            // the block's: night above, burning at its foot
            let (night, foot) = self.dusk();
            if let Some(b) = self.gfx.gradient((0.0, self.a.top), (0.0, self.a.bottom), &[(0.0, col(night, 1.0)), (0.42, col(mix(night, foot, 0.34), 1.0)), (1.0, col(foot, 1.0))]) {
                self.fill(self.a, &b.into());
            }
            self.blob(x(0.5 + 0.12 * t.sin()), y(1.1), w * 0.75 * up, h * 0.62 * up, hsl(self.c.h[0] + 12.0, 1.0, 0.56), 0.55);
            self.blob(x(0.1), y(0.0), w * 0.5, h * 0.7, night, 0.6);
        }
    }

    /// The block's sky, from top to foot.
    fn dusk(&self) -> (Rgb, Rgb) {
        (hsl(self.c.h[0] - 18.0, self.c.s, 0.11), hsl(self.c.h[0] + 8.0, (self.c.s + 0.1).min(1.0), 0.43))
    }

    /// One line in Windows' own way of drawing text (alphabets that join).
    fn simple(&mut self, text: &str) {
        let r = rect(self.a.left + self.w * 0.06, self.a.top, self.w * 0.88, self.h);
        let size = (self.h * 0.13).clamp(16.0, 110.0).min(self.w * 0.88 / self.gfx.text_width(text, 1.0f32.max(20.0), 800).max(1.0) * 20.0);
        if let Some(b) = self.brush((1.0, 1.0, 1.0), 0.96) {
            self.gfx.draw_text(self.dc, text, r, (size * 2.0).round() / 2.0, 800, true, &b);
        }
    }

    /// Who sings, under the title.
    fn byline(&mut self, artist: &str, style: usize) {
        let dark = self.dark_ink(style, 0);
        let size = (self.h * 0.034).clamp(11.0, 26.0).round();
        let wide = self.gfx.text_width(artist, size, 700).min(self.w * 0.9);
        self.plate(style, rect(self.cx - wide / 2.0 - size * 0.8, self.a.bottom - size * 3.0, wide + size * 1.6, size * 1.8));
        if let Some(b) = self.brush(if dark { self.c.deep(0) } else { (1.0, 1.0, 1.0) }, 0.82) {
            self.gfx.draw_text(self.dc, artist, rect(self.a.left, self.a.bottom - size * 2.9, self.w, size * 1.6), size, 700, true, &b);
        }
    }

    /// A box behind small writing, in the looks that are full up to their edges.
    fn plate(&self, style: usize, r: D2D_RECT_F) {
        let (paper, a, ink) = match style {
            COMIC => ((1.0, 1.0, 1.0), 1.0, Some((0.055, 0.045, 0.075))),
            LIGHTS | KEYBOARD | DOTS | RECORD | CUBES | CITY | ECHO => (self.c.deep(0), 0.94, None),
            _ => return,
        };
        if let Some(b) = self.brush(paper, a) {
            self.fill(r, &b);
        }
        if let Some(b) = ink.and_then(|c| self.brush(c, 1.0)) {
            unsafe { self.dc.DrawRectangle(&r, &b, (self.h * 0.006).max(1.5), None) };
        }
    }

    /// Dark letters or light ones, at the edges of this style?
    fn dark_ink(&self, style: usize, line: usize) -> bool {
        match style {
            SPLIT | COMIC | MARKER | CUTOUT => true,
            HAND => !by_night(line),
            _ => false,
        }
    }

    /// The hour, small, in the corner.
    fn hour(&mut self, style: usize, line: usize) {
        let now = chrono::Local::now();
        let ink = if self.dark_ink(style, line) { self.c.deep(0) } else { (1.0, 1.0, 1.0) };
        let size = (self.h * 0.05).clamp(15.0, 44.0).round();
        // (it moves a little each minute, so it doesn't burn into the screen)
        let min = chrono::Timelike::minute(&now) as f32;
        let (x, y) = (self.a.left + size * (0.95 + 0.2 * (min * 1.3).sin()), self.a.top + size * (0.65 + 0.14 * (min * 0.9).cos()));
        let hm = now.format("%H:%M").to_string();
        let w = self.gfx.text_width(&hm, size, 700);
        let small = (size * 0.42).max(10.0).round();
        let day = now.format("%a %-d %b").to_string();
        let all = w + size * 0.32 + self.gfx.text_width(&day, small, 600);
        self.plate(style, rect(x - size * 0.35, y, all + size * 0.7, size * 1.36));
        // (over a picture, a little shade)
        for (d, c, a) in [(1.0, (0.0, 0.0, 0.0), if style == POSTER { 0.4 } else { 0.0 }), (0.0, ink, 0.9)] {
            if a > 0.0 {
                if let Some(b) = self.brush(c, a) {
                    self.gfx.draw_text(self.dc, &hm, rect(x + d, y + d, w + 8.0, size * 1.3), size, 700, false, &b);
                    self.gfx.draw_text(self.dc, &day, rect(x + d + w + size * 0.32, y + d + size * 0.1, 200.0, size * 1.3), small, 600, false, &b);
                }
            }
        }
    }

    /// Two bands of colour run across while the style changes behind them.
    fn curtain(&self, u: f32) {
        let lean = self.h * 0.35;
        let run = self.w * 2.0 + lean * 2.0;
        for (k, c) in [(0.0, self.c.pale(1)), (0.12, self.c.pale(2)), (0.24, mix(self.c.vivid(0), self.c.deep(0), 0.25))] {
            // each is wide enough to cover everything in the middle
            let q = ((u - k * 0.5) / (1.0 - 0.12)).clamp(0.0, 1.0);
            let q = q * q * (3.0 - 2.0 * q);
            let left = self.a.left - self.w - lean * 2.0 + run * q;
            let right = left + self.w + lean * 1.4;
            self.polygon(&[(left + lean, self.a.top), (right + lean, self.a.top), (right, self.a.bottom), (left, self.a.bottom)], c, 1.0);
        }
    }

    // ——— 1: the poster ———

    fn poster(&mut self, words: &[Sung], now: usize, art: Option<&ID2D1Bitmap1>) {
        let up = 1.0 + 0.018 * self.kick;
        match art {
            Some(b) => {
                let s = unsafe { b.GetSize() };
                let k = (self.w / s.width).max(self.h / s.height) * (1.16 + 0.06 * (self.t * 0.13).sin()) * up;
                let (sw, sh) = (self.w / k, self.h / k);
                let (sx, sy) = ((s.width - sw) * (0.5 + 0.5 * (self.t * 0.09).sin()), (s.height - sh) * (0.5 + 0.42 * (self.t * 0.11 + 1.0).sin()));
                Gfx::draw_bitmap(self.dc, b, self.a, 1.0, Some(rect(sx, sy, sw, sh)));
                // its own colour over it, so the words stand out
                self.blob(self.cx, self.cy, self.w * 0.7, self.h * 0.9, mix(self.c.vivid(0), self.c.deep(0), 0.35), 0.26);
            }
            None => self.air(0),
        }
        self.poster_words(words, now);
        // what was there before flies past you
        let w = &words[now];
        let first = words.iter().find(|x| x.line == w.line).map_or(w.group, |x| x.group);
        let pair = (w.group - first) / 2 * 2 + first;
        if let Some(f) = words.iter().position(|x| x.line == w.line && x.group == pair).filter(|f| *f > 0) {
            let q = (self.pos - words[f].at) as f32 / 280.0;
            if (0.0..1.0).contains(&q) && words[f].at - words[f - 1].at < 4000 {
                let was = self.base;
                let faded = Gfx::push_opacity(self.dc, self.a, 1.0 - q);
                let z = 1.0 + 1.5 * q * q;
                self.base = Matrix3x2 { M11: z, M12: 0.0, M21: 0.0, M22: z, M31: self.cx * (1.0 - z), M32: self.cy * (1.0 - z) } * was;
                self.poster_words(words, f - 1);
                self.camera_off(was);
                if faded {
                    Gfx::pop_clip(self.dc);
                }
            }
        }
        self.specks(16, mix(self.c.pale(1), (1.0, 1.0, 1.0), 0.5));
        self.grain(0.045);
    }

    /// The words of the poster around `now`, standing in the room.
    fn poster_words(&mut self, words: &[Sung], now: usize) {
        let up = 1.0 + 0.018 * self.kick;
        // two groups together, one leaning up, the next down
        let w = &words[now];
        let first = words.iter().find(|x| x.line == w.line).map_or(w.group, |x| x.group);
        let pair = (w.group - first) / 2 * 2 + first;
        let last = words.iter().filter(|x| x.line == w.line).map(|x| x.group).max().unwrap_or(pair);
        let two = last > pair;
        let ink = [hsl(self.c.h[0], (self.c.s + 0.1).min(1.0), 0.84), hsl(self.c.h[1], 1.0, 0.6), hsl(self.c.h[2], 1.0, 0.58)];
        let mut blocks: Vec<Block> = Vec::new();
        for g in [pair, pair + 1] {
            let low = g > pair;
            let of = |g: usize| -> Vec<Sung> { words.iter().filter(|x| x.group == g && x.line == w.line).cloned().collect() };
            let mut part = of(g);
            let mut big = hero(&part);
            if two {
                // what follows the first big word starts the second half
                let mut top = of(pair);
                let rest = top.split_off(hero(&top) + 1);
                if low {
                    big += rest.len();
                    part = rest.into_iter().chain(part).collect();
                } else {
                    part = top;
                }
            }
            if part.is_empty() || part[0].at > self.pos {
                continue;
            }
            let rows: Vec<(String, Vec<(i64, i64)>, bool)> = {
                // (each letter comes with its own word)
                let row = |v: &[Sung]| (v.iter().map(|x| bare(&x.text).to_uppercase()).collect::<Vec<_>>().join(" "), v.iter().flat_map(|x| (0..bare(&x.text).to_uppercase().chars().count()).map(|k| (x.at + 45 * k as i64, x.at))).collect::<Vec<(i64, i64)>>());
                let mut r = Vec::new();
                if big > 0 {
                    let (s, at) = row(&part[..big]);
                    r.push((s, at, false));
                }
                let (s, at) = row(&part[big..=big]);
                r.push((s, at, true));
                if big + 1 < part.len() {
                    let (s, at) = row(&part[big + 1..]);
                    r.push((s, at, false));
                }
                r
            };
            // the block's size: as wide as it can, no taller than its half
            let (bw, room) = (self.w * if two { 0.62 } else { 0.74 }, self.h * if two { 0.29 } else { 0.58 });
            let laid: Vec<(Word, Vec<(i64, i64)>, bool)> = rows.into_iter().map(|(s, at, b)| (self.faces.word(self.gfx, Face::Heavy, &s), at, b)).collect();
            let hero_em = laid.iter().find(|r| r.2).map_or(100.0, |r| (bw / r.0.wide).min(room / 0.71 * 0.66));
            let ems: Vec<f32> = laid.iter().map(|r| if r.2 { hero_em } else { (hero_em * 0.42).min(bw * 0.86 / r.0.wide).max(12.0) }).collect();
            let gap = hero_em * 0.13;
            let sway = (self.t * 0.7 + g as f32).sin() * self.h * 0.008;
            let tall: f32 = ems.iter().map(|e| e * 0.71 + gap).sum::<f32>() - gap;
            let (x0, x1) = (self.cx - bw / 2.0 + self.w * if low { 0.05 } else { -0.03 }, self.cx + bw / 2.0 + self.w * if low { 0.05 } else { -0.03 });
            // (which end is nearer, and by how much, is the song's own)
            let mirror = self.cut.side(2) < 0.0;
            let steep = 0.75 + 0.6 * self.cut.some(3);
            let lean = bw * steep * if low { -0.045 } else if two { 0.065 } else { 0.10 } * if mirror { -1.0 } else { 1.0 } + sway;
            let near = tall * (0.10 + 0.08 * self.cut.some(4));
            let mid = if !two { self.cy } else if low { self.cy + self.h * 0.055 + tall / 2.0 + lean.abs() } else { self.cy - self.h * 0.005 - tall / 2.0 - lean.abs() };
            let reach = tall / 2.0 + lean.abs() + near + self.h * 0.03;
            let mid = if reach * 2.0 < self.h { mid.clamp(self.a.top + reach, self.a.bottom - reach) } else { self.cy };
            // one end is closer to you
            let made = |mid: f32| {
                let (top, bottom) = (mid - tall / 2.0, mid + tall / 2.0);
                if low != mirror { Quad::new([(x0, top + lean - near), (x1, top - lean), (x1, bottom - lean), (x0, bottom + lean + near)]) } else { Quad::new([(x0, top + lean), (x1, top - lean - near), (x1, bottom - lean + near), (x0, bottom + lean)]) }
            };
            // (the second half never sits on the first, however the two lean)
            let edge = |q: &Quad, v: f32, x: f32| {
                let (a, b) = (q.at(0.0, v), q.at(1.0, v));
                a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0)
            };
            let mid = match blocks.first() {
                Some((_, _, _, above, ..)) => {
                    let q = made(mid);
                    let over = [x0, x1].into_iter().map(|x| edge(above, 1.0, x) - edge(&q, 0.0, x)).fold(f32::MIN, f32::max);
                    mid + (over + self.h * 0.035).max(0.0)
                }
                None => mid,
            };
            let (top, q) = (mid - tall / 2.0, made(mid));
            let mut y = 0.0;
            let rows: Vec<(f32, f32)> = laid
                .iter()
                .zip(&ems)
                .enumerate()
                .map(|(i, ((word, _, is_big), em))| {
                    let line = y + em * 0.71;
                    y = line + gap;
                    (line, if *is_big { 0.0 } else if i == 0 { bw * 0.02 } else { (bw - word.wide * em) * 0.35 })
                })
                .collect();
            blocks.push((laid, ems, rows, q, (bw, tall, x0, top), low, mirror));
        }
        // the camera goes with the words
        let mut seen: std::collections::BTreeMap<i64, [f32; 4]> = Default::default();
        for (laid, ems, rows, q, (bw, tall, ..), ..) in &blocks {
            for (((word, at, _), em), (line, indent)) in laid.iter().zip(ems).zip(rows) {
                for ((x, l), (_, when)) in word.letters.iter().zip(at) {
                    let b = seen.entry(*when).or_insert([f32::MAX, f32::MAX, f32::MIN, f32::MIN]);
                    for (u, v) in [(*x, -0.72), (x + l.wide, -0.72), (*x, 0.0), (x + l.wide, 0.0)] {
                        let p = q.at((indent + u * em) / bw, (line + v * em) / tall);
                        *b = [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)];
                    }
                }
            }
        }
        let mut all = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        let seen: Vec<(i64, [f32; 4])> = seen
            .into_iter()
            .map(|(when, b)| {
                all = [all[0].min(b[0]), all[1].min(b[1]), all[2].max(b[2]), all[3].max(b[3])];
                (when, all)
            })
            .collect();
        let was = self.camera(&seen, (0.82, 0.74), 2.5);
        for (laid, ems, rows, q, (bw, tall, x0, top), low, mirror) in blocks {
            for (((word, at, is_big), em), (line, indent)) in laid.iter().zip(&ems).zip(&rows) {
                let pos = self.pos;
                let show = |k: usize| {
                    let p = since(pos, at.get(k).map_or(0, |a| a.0), 190.0);
                    if p <= 0.0 { 0.0 } else { spring(p) }
                };
                if at.first().is_none_or(|a| a.0 > pos) {
                    continue;
                }
                let k = up;
                let Some(g) = self.outline(word, |u, v| {
                    let p = q.at((indent + u * em) / bw, (line + v * em) / tall);
                    (self.cx + (p.0 - self.cx) * k, self.cy + (p.1 - self.cy) * k)
                }, show, false) else { continue };
                let c = if *is_big { ink[0] } else if low != mirror { ink[2] } else { ink[1] };
                // its soft shadow on the wall, its body, its face
                let fat = em * 0.030;
                let deep = em * (0.10 + 0.07 * self.cut.some(5)) * (1.0 + 0.55 * self.kick);
                self.soft((em * 0.06).max(1.0), None, |p| {
                    if let Some(b) = p.brush((0.0, 0.0, 0.0), 0.72) {
                        p.put_fat(&g, &b, em * 0.09, em * 0.17, fat);
                    }
                });
                let (yt, yb) = (top + (line - em * 0.71), top + line);
                // light from above left, a little deeper at its foot
                if let Some(b) = self.gfx.gradient((x0, yt), (x0 + em * 0.8, yb + em * 0.2), &[(0.0, col(mix(c, (1.0, 1.0, 1.0), 0.22), 1.0)), (0.55, col(c, 1.0)), (1.0, col(mix(c, self.c.vivid(0), 0.24), 1.0))]) {
                    self.solid(&g, &b.into(), c, fat, deep, (self.cx, self.cy + self.h * 0.25), 12);
                }
            }
        }
        self.camera_off(was);
    }

    // ——— 2: the tunnel ———

    fn tunnel(&mut self, words: &[Sung], now: usize) {
        self.air(0);
        let glint = mix(self.c.pale(0), (1.0, 1.0, 1.0), 0.6);
        self.specks(12, glint);
        let e = ease(since(self.pos, words[now].at, 260.0));
        // where a word `d` steps back stands: (size, height above the middle)
        let place = |d: f32| -> (f32, f32) {
            const S: [(f32, f32); 7] = [(1.0, 0.0), (0.36, 0.60), (0.215, 0.86), (0.135, 1.04), (0.085, 1.15), (0.05, 1.22), (0.02, 1.26)];
            let i = (d.max(0.0) as usize).min(5);
            let f = (d.max(0.0) - i as f32).clamp(0.0, 1.0);
            (S[i].0 + (S[i + 1].0 - S[i].0) * f, S[i].1 + (S[i + 1].1 - S[i].1) * f)
        };
        let full = self.h * 0.25;
        let y0 = self.cy + self.h * 0.07;
        let white = mix(self.c.pale(0), (1.0, 1.0, 1.0), 0.8);
        let shade = mix(hsl(self.c.h[0] - 40.0, self.c.s, 0.8), white, 0.25);
        let back = mix(hsl(self.c.h[1], self.c.s * 0.35, 0.68), (0.66, 0.68, 0.7), 0.4);
        // dust in the light
        for i in 0..14usize {
            let run = (self.t * (0.05 + 0.10 * dice(i, 4)) + dice(i, 5)).fract();
            let (dx, dy) = (self.a.left + self.w * ((dice(i, 6) + run * 0.25).fract()), self.a.top + self.h * (dice(i, 7) * 0.9 + 0.1 * run));
            let l = self.w * (0.006 + 0.016 * dice(i, 8));
            self.stroke(&[(dx, dy), (dx + l, dy - l * (0.1 + 0.3 * dice(i, 9)))], white, 0.5 * (run * std::f32::consts::PI).sin(), (self.h * 0.0016).max(0.8), false);
        }
        for j in (now.saturating_sub(5)..=now).rev().collect::<Vec<_>>().into_iter().rev() {
            let text = bare(&words[j].text);
            let old = (now - j) as f32;
            let d = if j == now { 0.0 } else { old - 1.0 + e };
            let (s, up) = place(d);
            let wide = self.wide(Face::Heavy, &text);
            let size = (full * (1.0 + 0.05 * self.kick)).min(self.w * 0.84 / wide) * if d < 1.0 { 1.0 } else { (0.8 + 0.2 / d).min(1.0) } * s;
            // they step left and right on their way
            let side = if j % 2 == 0 { -1.0 } else { 1.0 } * self.cut.side(6) * (0.25 + 0.5 * dice(j, 3));
            let x = self.cx + side * d.min(1.0) * full * 0.62 * if d > 1.0 { 1.0 / (0.55 + 0.45 * d) } else { 1.0 };
            let y = y0 - up * full * 1.22;
            if j == now {
                // light falls out of it as it lands
                let k = 1.0 - e;
                let grow = 0.55 + 0.45 * spring(since(self.pos, words[j].at, 300.0));
                let sz = size * grow;
                if k > 0.02 {
                    let word = self.faces.word(self.gfx, Face::Heavy, &text);
                    let (h, cx) = (self.h, self.cx);
                    self.soft(h * 0.012, Some(90.0), |p| {
                        let left = x - wide * size / 2.0;
                        for (i, (lx, l)) in word.letters.iter().enumerate() {
                            let (a, b) = (left + lx * size, left + (lx + l.wide * 0.8) * size);
                            let far = h * (0.22 + 0.22 * dice(i, j));
                            let out = |v: f32| cx + (v - cx) * 1.45;
                            if let Some(br) = p.gfx.gradient((0.0, y), (0.0, y + far), &[(0.0, col(white, 0.62 * k)), (0.6, col(white, 0.22 * k)), (1.0, col(white, 0.0))]) {
                                p.gfx.fill_polygon(p.dc, &[(a, y), (b, y), (out(b), y + far), (out(a), y + far)], &br.into());
                            }
                        }
                    });
                    // and it is smeared by its own speed
                    self.soft(h * 0.075 * k, Some(90.0), |p| p.flat(Face::Heavy, &text, x, y + full * 0.35 * k, sz, 0.0, 0.0, white, 0.95, |_| 1.0));
                    self.soft(h * 0.02 * k, Some(0.0), |p| p.flat(Face::Heavy, &text, x, y, sz * (1.0 + 0.25 * k), 0.0, 0.0, white, 0.5 * k, |_| 1.0));
                } else {
                    self.soft(h_of(self.h) * (1.0 + 0.8 * self.kick), None, |p| p.flat(Face::Heavy, &text, x, y, sz, 0.0, 0.0, white, 0.42, |_| 1.0));
                }
                let word = self.faces.word(self.gfx, Face::Heavy, &text);
                let my = -word.cap / 2.0;
                let shape = self.outline(&word, |u, v| (x + (u - word.wide / 2.0) * sz, y + (v - my) * sz), |_| 1.0, false);
                let half = wide * sz / 2.0;
                let a = ((e - 0.35) / 0.65).clamp(0.0, 1.0);
                if let (Some(g), Some(b)) = (shape, self.gfx.gradient((x - half, y - sz * 0.3), (x + half, y + sz * 0.3), &[(0.0, col(white, a)), (0.45, col(white, a)), (1.0, col(shade, a))])) {
                    if a >= 1.0 {
                        let deep = sz * 0.085 * (1.0 + 0.8 * self.kick);
                        self.solid(&g, &b.into(), mix(white, self.c.vivid(0), 0.30), sz * 0.012, deep, (self.cx, self.cy - self.h * 0.5), 10);
                    } else {
                        self.put(&g, &b.into(), 0.0, 0.0);
                    }
                }
                if let Some(d) = doodle(&text) {
                    let s = size * 0.42 * grow;
                    let dx = (wide * size / 2.0 + s * 0.8).min(self.w / 2.0 - s);
                    self.gfx.svg(self.dc, &coloured(&d, white, self.c.vivid(2), self.c.pale(1)), x + dx - s * 0.3, y - s * 0.95, s, s);
                }
            } else {
                let c = mix(white, back, d.min(1.0));
                self.flat(Face::Heavy, &text, x, y, size, 0.0, 0.0, c, (1.0 - (d - 2.0).max(0.0) / 3.2).clamp(0.0, 1.0) * 0.95, |_| 1.0);
            }
        }
    }

    // ——— 3: two colours ———

    /// How a word shows: 0 on a side of the line, 1 on a curve among stars, 2 growing to fill
    /// everything, 3 in two rows, 4 blown apart, its letters still tied together.
    fn split_kind(w: &Sung, seed: usize) -> usize {
        let n = bare(&w.text).chars().count();
        match (w.group * 5 + 2 + seed) % 7 {
            1 => 1,
            3 if (3..=6).contains(&n) => 2,
            4 | 6 if (6..=14).contains(&n) => 3,
            5 | 0 if (6..=11).contains(&n) => 4,
            _ if n >= 9 && n <= 14 => 3,
            _ => 0,
        }
    }

    fn split(&mut self, words: &[Sung], now: usize) {
        let [one, two, ink] = self.c.flat();
        if let Some(b) = self.gfx.gradient((0.0, self.a.top), (0.0, self.a.bottom), &[(0.0, col(two, 1.0)), (1.0, col(mix(two, one, 0.22), 1.0))]) {
            self.fill(self.a, &b.into());
        }
        let t = self.t * 0.3;
        self.blob(self.a.left + self.w * (0.68 + 0.2 * t.sin()), self.a.bottom, self.w * 0.55, self.h * (0.75 + 0.15 * self.level), hsl(self.c.h[1] + 38.0, 0.75, 0.68), 0.75);
        self.blob(self.a.left + self.w * (0.1 + 0.1 * t.cos()), self.a.top + self.h * 0.9, self.w * 0.35, self.h * 0.5, one, 0.35);
        let w = &words[now];
        let group: Vec<&Sung> = words.iter().filter(|x| x.group == w.group && x.line == w.line && x.at <= w.at).collect();
        let lone = bare(&w.text);
        let n = lone.chars().count();
        let seed = self.cut.pick(7, 7);
        let kind = Self::split_kind(w, seed);
        let e = spring(since(self.pos, w.at, 420.0));
        // the line: each word throws it to another angle, or right off the screen
        let far = self.w + self.h;
        let place = |i: usize| -> (f32, f32) {
            const A: [f32; 8] = [-0.10, 0.06, 0.66, -0.05, 0.13, -0.62, 0.02, -0.16];
            let a = A[(i * 3 + 1) % 8];
            let away = self.h * 0.62 + self.w * 0.56 * a.sin().abs();
            match Self::split_kind(&words[i], seed) {
                0 => (a, if i % 2 == 0 { self.h * 0.17 } else { -self.h * 0.17 }),
                3 => (a, -away),
                _ => (a, away),
            }
        };
        let (from, to) = (if now > 0 { place(now - 1) } else { (0.5, self.h) }, place(now));
        let a = from.0 + (to.0 - from.0) * e + 0.02 * (self.t * 1.1).sin() + 0.03 * self.kick;
        let s = from.1 + (to.1 - from.1) * e;
        let (sn, cs) = a.sin_cos();
        let (mx, my) = (self.cx - sn * s, self.cy + cs * s);
        let (dx, dy) = (cs * far, sn * far);
        // (a sheet of paper, over the other one)
        let edge = self.h * 0.055;
        if let Some(b) = self.gfx.gradient((mx, my), (mx + sn * edge, my - cs * edge), &[(0.0, col((0.0, 0.0, 0.0), 0.25)), (0.35, col((0.0, 0.0, 0.0), 0.085)), (1.0, col((0.0, 0.0, 0.0), 0.0))]) {
            self.gfx.fill_polygon(self.dc, &[(mx - dx, my - dy), (mx + dx, my + dy), (mx + dx + sn * edge, my + dy - cs * edge), (mx - dx + sn * edge, my - dy - cs * edge)], &b.into());
        }
        self.polygon(&[(mx - dx, my - dy), (mx + dx, my + dy), (mx + dx - sn * far, my + dy + cs * far), (mx - dx - sn * far, my - dy + cs * far)], one, 1.0);
        self.grain(0.04);
        // the letters of what was there fall off and scatter
        let gone = since(self.pos, w.at, 620.0);
        if now > 0 && gone < 1.0 && (group.len() == 1 || kind > 1) && w.at - words[now - 1].at < 4000 {
            let old = bare(&words[now - 1].text);
            let ow = self.wide(Face::Serif, &old);
            let (size, h) = ((self.h * 0.26).min(self.w * 0.6 / ow), self.h);
            self.letters(Face::Serif, &old, self.cx, self.cy + h * 0.10, size, from.0 * 0.45, ink, |k| {
                let q = (gone * 1.25 - dice(k, now) * 0.25).clamp(0.0, 1.0);
                Loose { dx: (dice(k, now + 1) - 0.5) * h * 0.22 * q, dy: h * (0.10 + 0.62 * q * q - 0.05 * q), turn: (dice(k, now + 2) - 0.5) * 5.0 * q, grow: 1.0 - 0.25 * q, a: 0.42 * (1.0 - q) }
            });
        }
        let beat = 1.0 + 0.025 * self.kick;
        match kind {
            2 => {
                // each letter larger than the one before
                let word = self.faces.word(self.gfx, Face::Serif, &lone);
                let grow = |k: usize| 0.72 + 0.62 * k as f32 / (n.max(2) - 1) as f32;
                let wide: f32 = word.letters.iter().enumerate().map(|(k, l)| l.1.wide * grow(k)).sum();
                let size = (self.w * 0.86 / wide).min(self.h * 0.70) * beat;
                let mut x = self.cx - wide * size / 2.0;
                let mut at = Vec::new();
                let mut plain = self.cx - word.wide * size / 2.0;
                for (k, l) in word.letters.iter().enumerate() {
                    at.push(x + l.1.wide * grow(k) * size / 2.0 - (plain + l.1.wide * size / 2.0));
                    x += l.1.wide * grow(k) * size;
                    plain += l.1.wide * size;
                }
                let come = Self::arriving(self.pos, w.at, n, size);
                let t = self.t;
                self.letters(Face::Serif, &lone, self.cx, self.cy + self.h * 0.03, size, 0.0, ink, |k| {
                    let o = come(k);
                    let wave = (t * 1.4 + k as f32 * 1.1).sin();
                    Loose { dx: o.dx + at.get(k).copied().unwrap_or(0.0), dy: o.dy + wave * size * 0.02, turn: o.turn + 0.10 * if k % 2 == 0 { -1.0 } else { 0.6 } + wave * 0.015, grow: o.grow * grow(k), a: o.a }
                });
            }
            3 => {
                // it fills it all, in two rows
                let cut = n.div_ceil(2);
                let halves = [lone.chars().take(cut).collect::<String>(), lone.chars().skip(cut).collect::<String>()];
                for (i, half) in halves.iter().enumerate() {
                    let word = self.faces.word(self.gfx, Face::Serif, half);
                    let (top, tall) = (self.a.top + self.h * (0.085 + 0.405 * i as f32), self.h * 0.36);
                    let em_y = tall / 0.71;
                    let em_x = (self.w * 0.92 / word.wide).min(em_y * 1.5);
                    let left = self.cx - word.wide * em_x / 2.0;
                    let at = w.at + 130 * i as i64;
                    let (h, t) = (self.h, self.t);
                    let g = self.outline(&word, |u, v| (left + u * em_x, top + tall + v * em_y + (t * 1.2 + u * 1.5).sin() * h * 0.006), Self::typed(self.pos, at, word.letters.len()), false);
                    if let (Some(g), Some(b)) = (g, self.brush(ink, 1.0)) {
                        self.put_fat(&g, &b, 0.0, 0.0, em_y * 0.012);
                    }
                }
            }
            4 => {
                // written plainly, then blown apart
                let ww = self.wide(Face::Serif, &lone);
                let size = (self.h * 0.27).min(self.w * 0.8 / ww);
                let q = spring(since(self.pos, w.at + 430, 520.0)).max(0.0);
                let word = self.faces.word(self.gfx, Face::Serif, &lone);
                let (wd, h, t) = (self.w, self.h, self.t);
                let spot = |k: usize| -> Point {
                    let u = (k as f32 + 0.5) / n as f32 - 0.5;
                    let up = if k % 2 == 0 { -1.0 } else { 1.0 };
                    (wd * 0.86 * u + wd * 0.02 * (t + k as f32).sin(), up * h * (0.20 + 0.10 * dice(k, now)) + h * 0.012 * (t * 1.3 + k as f32 * 2.0).cos())
                };
                let place = |k: usize| -> Point {
                    let l = &word.letters[k.min(word.letters.len() - 1)];
                    let x = (l.0 + l.1.wide / 2.0 - word.wide / 2.0) * size;
                    let to = spot(k);
                    (x + (to.0 - x) * q, to.1 * q)
                };
                if q > 0.05 {
                    // threads between the letters
                    for k in 1..word.letters.len() {
                        for (from, side) in [(k - 1, 1.0), (k.saturating_sub(2), -1.0)] {
                            if from >= k {
                                continue;
                            }
                            let (a, b) = (place(from), place(k));
                            let pts: Vec<Point> = (0..=12)
                                .map(|i| {
                                    let u = i as f32 / 12.0;
                                    let sag = (u * std::f32::consts::PI).sin() * h * 0.03 * side;
                                    (self.cx + a.0 + (b.0 - a.0) * u + sag, self.cy + a.1 + (b.1 - a.1) * u + sag * 0.4)
                                })
                                .collect();
                            self.stroke(&pts, ink, 0.55 * q.min(1.0), (h * 0.0022).max(1.0), false);
                        }
                    }
                }
                let come = Self::arriving(self.pos, w.at, n, size);
                self.letters(Face::Serif, &lone, self.cx, self.cy, size * beat, 0.0, ink, |k| {
                    let o = come(k);
                    let l = &word.letters[k];
                    let x = (l.0 + l.1.wide / 2.0 - word.wide / 2.0) * size;
                    let p = place(k);
                    Loose { dx: o.dx + p.0 - x, dy: o.dy + p.1, turn: o.turn + (dice(k, now + 5) - 0.5) * 0.9 * q, grow: o.grow, a: o.a }
                });
            }
            _ => {
                // the group so far, along the line, on its side of it
                let text = group.iter().map(|x| bare(&x.text)).collect::<Vec<_>>().join(" ");
                let wide = self.wide(Face::Serif, &text);
                let before = group[..group.len() - 1].iter().map(|x| bare(&x.text).chars().count()).sum::<usize>();
                let curve = kind == 1;
                let size = (self.h * if curve { 0.23 } else { 0.40 }).min(self.w * if curve { 0.50 } else { 0.84 } / wide) * beat;
                let tilt = if curve { -0.03 } else if a.abs() > 0.3 { a * 0.45 } else { a };
                let y = self.cy + self.h * if curve { 0.02 } else if now % 2 == 0 { -0.02 } else { 0.08 };
                let come = Self::arriving(self.pos, w.at, n, size);
                let word = self.faces.word(self.gfx, Face::Serif, &text);
                let round = (wide * size * 0.62).max(1.0);
                self.letters(Face::Serif, &text, self.cx, y, size, tilt, ink, |k| {
                    let mut o = if k < before { PLACED } else { come(k - before) };
                    if curve {
                        let l = &word.letters[k];
                        let x = (l.0 + l.1.wide / 2.0 - word.wide / 2.0) * size;
                        let th = x / round;
                        o.dx += round * th.sin() - x;
                        o.dy += round * (1.0 - th.cos());
                        o.turn += th;
                    }
                    o
                });
                if curve {
                    // turning stars around it
                    for (i, (x, y, s)) in [(0.15, 0.32, 0.32), (0.87, 0.76, 0.36), (0.16, 0.84, 0.16), (0.83, 0.17, 0.12)].into_iter().enumerate() {
                        let r = self.h * s * spring(since(self.pos, group[0].at + 70 * i as i64, 420.0)).max(0.0) * (1.0 + 0.12 * self.kick);
                        self.asterisk(self.a.left + self.w * x, self.a.top + self.h * y, r * 0.5, self.t * 0.5 * if i % 2 == 0 { 1.0 } else { -1.0 }, ink);
                    }
                }
            }
        }
        if kind == 0 || kind == 2 {
            if let Some(d) = doodle(&lone) {
                let s = self.h * 0.17 * e;
                self.gfx.svg(self.dc, &coloured(&d, ink, two, one), self.a.right - self.w * 0.11 - s / 2.0, self.a.top + self.h * 0.16 - s / 2.0, s, s);
            }
        }
    }

    fn asterisk(&self, x: f32, y: f32, r: f32, turn: f32, c: Rgb) {
        for k in 0..3 {
            let a = turn + k as f32 * std::f32::consts::PI / 3.0;
            let (s, cs) = a.sin_cos();
            // wide at the ends, thin in the middle
            let p = |along: f32, side: f32| (x + cs * along - s * side, y + s * along + cs * side);
            self.polygon(&[p(-r, -r * 0.2), p(0.0, -r * 0.07), p(r, -r * 0.2), p(r, r * 0.2), p(0.0, r * 0.07), p(-r, r * 0.2)], c, 1.0);
        }
    }

    // ——— 4: the block ———

    fn shape(&mut self, words: &[Sung], now: usize) {
        self.air(1);
        let cur = words[now].group;
        let e = ease(since(self.pos, words[now].at, 340.0));
        let start = words.iter().find(|w| w.group == cur).map_or(words[now].at, |w| w.at);
        let turn = ease(since(self.pos, start, 520.0));
        // two walls of a tower; each group of words is built on the other wall
        let way = self.cut.side(8);
        let side = |g: usize| if g % 2 == 0 { -way } else { way };
        let lean = side(cur) * (turn * 2.0 - 1.0);
        let yaw = -0.40 * lean + 0.05 * (self.t * 0.6).sin();
        let foot = self.dusk().1;
        let ink = (0..=10).map(|k| mix(hsl(self.c.h[1], self.c.s, 0.72), (1.0, 1.0, 1.0), k as f32 / 10.0)).find(|c| contrast(*c, foot) >= 3.2).unwrap_or((1.0, 1.0, 1.0));
        let Some((list, dc)) = self.gfx.record() else { return };
        let mut p = Pen { gfx: &mut *self.gfx, dc: &dc, faces: &mut *self.faces, base: Matrix3x2::identity(), ..*self };
        p.walls(words, cur, ink, (e, turn, yaw, lean));
        if Gfx::recorded(&list, &dc) {
            // light around it, and a smear while it turns
            self.gfx.draw_blurred(self.dc, &list, self.h * (0.014 + 0.008 * self.kick), None);
            let speed = (1.0 - turn) * turn.min(0.25) * 4.0;
            if speed > 0.04 {
                self.gfx.draw_blurred(self.dc, &list, self.h * 0.06 * speed, Some(0.0));
            }
            if speed < 0.75 {
                unsafe { self.dc.DrawImage(&list, None, None, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_COMPOSITE_MODE_SOURCE_OVER) };
            }
        }
    }

    /// The words on both walls: `e` how far the last one is in, `turn` how far the tower has turned.
    fn walls(&mut self, words: &[Sung], cur: usize, ink: Rgb, (e, turn, yaw, lean): (f32, f32, f32, f32)) {
        let way = self.cut.side(8);
        let side = |g: usize| if g % 2 == 0 { -way } else { way };
        let k = self.h.min(self.w * 0.62) * (1.0 + 0.02 * self.kick);
        let project = |x: f32, y: f32, z: f32| -> Point {
            let (s, c) = yaw.sin_cos();
            let (x, z) = (x * c - z * s, x * s + z * c);
            // seen from below: the top leans away
            let (sp, cp) = 0.20f32.sin_cos();
            let (y, z) = (y * cp - z * sp, y * sp + z * cp);
            let d = 2.5 / (2.5 + z);
            (self.cx + (x * d - lean * 0.17) * k * 0.86, self.cy + self.h * 0.36 - y * d * k * 0.86)
        };
        for wall in [side(cur) * -1.0, side(cur)] {
            let mut floor = 0.0f32;
            // from the newest, at the foot, up to the oldest
            for back in 0..7usize {
                let Some(g) = cur.checked_sub(back) else { break };
                if side(g) != wall {
                    continue;
                }
                let part: Vec<&Sung> = words.iter().filter(|w| w.group == g && w.at <= self.pos).collect();
                if part.is_empty() {
                    break;
                }
                let age = if back == 0 { 0.0 } else { back as f32 - 1.0 + turn };
                let wide = 0.92 * 0.76f32.powf(age);
                let fade = (1.0 - (age - 4.0).max(0.0) / 2.0).clamp(0.0, 1.0);
                // the last word sung is at the foot
                for (i, w) in part.iter().rev().enumerate() {
                    let text = bare(&w.text).to_uppercase();
                    let word = self.faces.word(self.gfx, Face::Serif, &text);
                    if word.letters.is_empty() {
                        continue;
                    }
                    // as wide as the wall, whatever that does to its height
                    let own = (wide / word.wide * 0.71).clamp(wide * 0.17, wide * 0.52);
                    let fresh = back == 0 && i == 0;
                    let tall = own * if fresh { e } else { 1.0 };
                    if tall < 0.004 {
                        continue;
                    }
                    let (lo, hi) = (floor, floor + tall);
                    floor = hi + wide * 0.022 * if fresh { e } else { 1.0 };
                    if hi > 1.0 {
                        continue;
                    }
                    // the wall goes away from the corner they share
                    const DIAGONAL: f32 = std::f32::consts::FRAC_1_SQRT_2;
                    let at = |u: f32, y: f32| {
                        let far = (0.02 + 0.98 * if wall < 0.0 { 1.0 - u } else { u }) * wide * DIAGONAL;
                        project(wall * far, y, far)
                    };
                    let q = Quad::new([at(0.0, hi), at(1.0, hi), at(1.0, lo), at(0.0, lo)]);
                    let bend = 0.035 * (1.0 - 2.0 * dice(g, i));
                    let map = |u: f32, v: f32| {
                        let u = u / word.wide;
                        q.at(u, 1.0 + v / word.cap + bend * (u * std::f32::consts::PI).sin() * (1.0 + v / word.cap))
                    };
                    let Some(shape) = self.outline(&word, map, |_| 1.0, true) else { continue };
                    // it slides in, leaving ghosts of itself
                    if fresh && e < 0.95 {
                        if let Some(b) = self.brush(ink, 0.16) {
                            for s in 1..=4 {
                                self.put(&shape, &b, wall * s as f32 * (1.0 - e) * k * 0.07, 0.0);
                            }
                        }
                    }
                    let shade = if wall == side(cur) { 0.0 } else { 0.24 * turn };
                    if let Some(b) = self.brush(mix(ink, self.c.deep(0), shade), fade * if fresh { 0.3 + 0.7 * e } else { 1.0 }) {
                        if fade >= 1.0 && !(fresh && e < 1.0) {
                            let body = mix(mix(ink, self.c.vivid(0), 0.45), self.c.deep(0), shade);
                            self.solid(&shape, &b, body, 0.0, k * wide * 0.030, (self.cx, self.cy - self.h * 0.2), 6);
                        } else {
                            self.put(&shape, &b, 0.0, 0.0);
                        }
                    }
                }
            }
        }
    }

    // ——— 5: by hand ———

    /// A word in fine handwriting, its strokes a little fuller than the font's.
    fn script(&mut self, word: &str, x: f32, y: f32, size: f32, c: Rgb, a: f32) {
        let w = self.faces.word(self.gfx, Face::Script, word);
        let g = self.outline(&w, |u, v| (x + (u - w.wide / 2.0) * size, y + (v + 0.2) * size), |_| 1.0, false);
        if let (Some(g), Some(b)) = (g, self.brush(c, a)) {
            self.put_fat(&g, &b, 0.0, 0.0, size * 0.012);
        }
    }

    fn hand(&mut self, words: &[Sung], now: usize) {
        let w = &words[now];
        let dark = by_night(w.line);
        let paper = if dark { hsl(self.c.h[0], 0.08, 0.13) } else { mix(self.c.pale(0), (0.945, 0.905, 0.835), 0.9) };
        let ink = if dark { readable(self.c.pale(1), &[paper], 6.0) } else { hsl(self.c.h[0], 0.5, 0.11) };
        let pop = if dark { self.c.pale(2) } else { hsl(self.c.h[0], self.c.s, 0.5) };
        let bold = readable(if dark { pop } else { hsl(self.c.h[1], self.c.s, 0.45) }, &[paper], 4.0);
        if let Some(b) = self.brush(paper, 1.0) {
            self.fill(self.a, &b);
        }
        if !dark {
            // a warm lamp above it, the edges in shade
            self.blob(self.cx + self.w * 0.1, self.a.top, self.w * 0.7, self.h * 0.9, (1.0, 0.98, 0.93), 0.7);
        }
        for x in [self.a.left, self.a.right] {
            self.blob(x, self.a.bottom, self.w * 0.5, self.h * 0.6, if dark { (0.0, 0.0, 0.0) } else { (0.62, 0.53, 0.42) }, if dark { 0.5 } else { 0.20 });
        }
        self.grain(0.06);
        // a soft shape at the edge, breathing with the music
        let r = self.h * (0.40 + 0.10 * self.level + 0.08 * self.kick);
        // (a star, a diamond or a round one, on the left or the right: the song's own)
        let bent = [2.6, 1.0, 3.4, 1.7][self.cut.pick(9, 4)];
        let slide = self.h * 0.05 * (self.t * 0.5).sin() + if self.cut.side(12) > 0.0 { self.a.left + self.w * 0.015 } else { self.a.right - self.w * 0.015 };
        let star: Vec<Point> = (0..=64)
            .map(|i| {
                let a = i as f32 / 64.0 * std::f32::consts::TAU + self.t * 0.12;
                let (s, c) = a.sin_cos();
                (slide + r * c.abs().powf(bent) * c.signum(), self.cy + r * s.abs().powf(bent) * s.signum())
            })
            .collect();
        if let Some(b) = self.gfx.gradient((slide, self.cy - r), (slide, self.cy + r), &[(0.0, col(self.c.vivid(0), if dark { 0.6 } else { 0.5 })), (1.0, col(self.c.vivid(1), if dark { 0.75 } else { 0.7 }))]) {
            self.gfx.fill_polygon(self.dc, &star, &b.into());
        }
        // the whole line keeps its place; its words are written in as they come
        let line: Vec<&Sung> = words.iter().filter(|x| x.line == w.line).collect();
        let texts: Vec<String> = line.iter().map(|x| x.text.trim_matches(|c| matches!(c, '"' | '(' | ')')).to_string()).collect();
        let widths: Vec<f32> = texts.iter().map(|s| self.wide(Face::Heavy, s)).collect();
        const SPACE: f32 = 0.27;
        let total: f32 = widths.iter().sum::<f32>() + SPACE * (widths.len().max(1) - 1) as f32;
        let most = self.w * 0.86;
        let best = self.h * 0.145;
        // one row, or two when it would get small
        let rows = if total * best > most * 1.35 { 2 } else { 1 };
        let mut cut = widths.len();
        if rows == 2 {
            let mut x = 0.0;
            cut = widths.iter().position(|v| { x += v + SPACE; x > total / 2.0 }).map_or(widths.len(), |i| (i + 1).min(widths.len()));
        }
        let row_wide = |v: &[f32]| v.iter().sum::<f32>() + SPACE * (v.len().max(1) - 1) as f32;
        let size = best.min(most / row_wide(&widths[..cut]).max(row_wide(&widths[cut..])).max(0.1));
        // the camera: near on the first words, then all of the line
        let mut seen = Vec::new();
        let mut all = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        let mut free = true;
        for (i, row) in [0..cut, cut..widths.len()].into_iter().enumerate() {
            let y = self.cy + if rows == 2 { if i == 0 { -size * 0.85 } else { size * 0.85 } } else { 0.0 };
            let mut x = self.cx - row_wide(&widths[row.clone()]) * size / 2.0;
            for k in row {
                let word = bare(&texts[k]);
                let (over, room) = if emoji(&word).is_some() { (rows == 2 && i == 0 || rows == 1 && k % 2 == 0, size * 1.2 + self.h * 0.22) } else { (true, size * 0.9) };
                free &= !rings(&word);
                all = [all[0].min(x - size * 0.5), all[1].min(y - if over { room } else { size * 0.9 }), all[2].max(x + widths[k] * size + size * 0.7), all[3].max(y + if over { size * 0.9 } else { room })];
                x += (widths[k] + SPACE) * size;
                // (stars going round it need all the room)
                seen.push((line[k].at, if free { all } else { self.a_box() }));
            }
        }
        let was = self.camera(&seen, (0.92, 0.86), if rows == 1 { 1.4 } else { 1.7 });
        // strokes of the pen flying off with each word
        let beat = since(self.pos, w.at, 620.0);
        for i in 0..13usize {
            let a = (i as f32 + dice(i, now)) / 13.0 * std::f32::consts::TAU;
            let (s, c) = a.sin_cos();
            let near = 0.29 + 0.06 * dice(now, i) + 0.11 * ease(beat);
            let (x, y) = (self.cx + self.w * near * c, self.cy + self.h * (near + 0.05) * s);
            let l = self.h * (0.05 + 0.08 * dice(i, now + 9)) * (1.0 - 0.6 * ease(beat)) * (1.0 + 0.5 * self.level);
            let bow = l * 0.12;
            let fade = (1.0 - beat).powf(0.6);
            if fade > 0.02 {
                let pts: Vec<Point> = (0..=8)
                    .map(|j| {
                        let u = j as f32 / 8.0;
                        let b = bow * (u * std::f32::consts::PI).sin();
                        (x + c * l * u - s * b, y + s * l * u + c * b)
                    })
                    .collect();
                self.stroke(&pts, if i % 3 == 0 { pop } else { ink }, 0.9 * fade, (size * 0.04).max(1.2), false);
            }
        }
        // its longest words matter most; a picture comes once
        let mut long: Vec<usize> = (0..texts.len()).filter(|k| bare(&texts[*k]).chars().count() >= 5).collect();
        long.sort_by_key(|k| std::cmp::Reverse(texts[*k].chars().count()));
        long.truncate(1 + texts.len() / 6);
        let mut seen: Vec<&'static str> = Vec::new();
        let mut at = 0;
        let mut end = (self.cx, self.cy);
        for row in [0..cut, cut..widths.len()] {
            if row.is_empty() {
                continue;
            }
            let y = self.cy + if rows == 2 { if at == 0 { -size * 0.85 } else { size * 0.85 } } else { 0.0 };
            let mut x = self.cx - row_wide(&widths[row.clone()]) * size / 2.0;
            for k in row {
                let (mid, wide) = (x + widths[k] * size / 2.0, widths[k] * size);
                x += wide + SPACE * size;
                let s = line[k];
                if s.at > self.pos {
                    continue;
                }
                let is_now = std::ptr::eq(s, w);
                let word = bare(&texts[k]);
                let drawn = emoji(&word).filter(|d| !seen.contains(d));
                seen.extend(drawn);
                let key = drawn.is_some() || long.contains(&k);
                if is_now {
                    // the word again in handwriting, over and under the line, then gone
                    let gone = 1.0 - since(self.pos, s.at + 380, 420.0);
                    let come = ease(since(self.pos, s.at, 220.0));
                    let script = self.wide(Face::Script, &word);
                    let sz = (size * 2.0).min(self.w * 0.5 / script);
                    let sx = mid.clamp(self.a.left + script * sz / 2.0, self.a.right - script * sz / 2.0);
                    if rows == 1 && drawn.is_none() {
                        let (sm, tint) = (self.h * 0.004, mix(pop, paper, 0.18));
                        self.soft(sm, None, |p| p.script(&word, sx + size * 0.2, y - size * (1.35 + 0.25 * come), sz, tint, 0.62 * gone * come));
                        self.script(&word, sx, y + size * (1.2 + 0.15 * come), sz * 0.66, ink, 0.95 * gone * come);
                    }
                }
                // written in colour, then it dries; what has a picture keeps it
                let c = if key && (dark || drawn.is_some()) { bold } else { mix(bold, ink, since(self.pos, s.at + 380, 420.0)) };
                self.flat(Face::Heavy, &texts[k], mid, y, size, 0.0, 0.16, c, 1.0, Self::typed(self.pos, s.at, texts[k].chars().count()));
                if key && line.get(k + 1).is_none_or(|n| self.pos < n.at + 750) {
                    // round it, by hand: twice, never quite the same
                    let q = ease(since(self.pos, s.at + 160, 480.0));
                    // (until the next word is there)
                    let faint = 0.85 * line.get(k + 1).map_or(1.0, |n| 1.0 - since(self.pos, n.at + 250, 500.0));
                    for turn in 0..2usize {
                        let n = (60.0 * q) as usize;
                        let wob = |i: usize, z: usize| (dice(k * 7 + turn, i / 12 + z) - 0.5) * 0.05;
                        let pts: Vec<Point> = (0..=n)
                            .map(|i| {
                                let a = i as f32 / 60.0 * std::f32::consts::TAU * 1.08 - 2.2 + turn as f32 * 0.35;
                                let grow = 1.0 + 0.05 * i as f32 / 60.0 + turn as f32 * 0.035;
                                (mid + (wide * 0.5 + size * 0.34) * a.cos() * (grow + wob(0, 1)), y + size * 0.72 * a.sin() * (grow + wob(0, 5)))
                            })
                            .collect();
                        self.stroke(&pts, if dark { pop } else { ink }, faint, (size * 0.022).max(1.0), false);
                    }
                }
                if let Some(d) = drawn.filter(|_| rings(&word) && total * size < self.w * 0.62) {
                    // many of them, going round the line
                    let q = spring(since(self.pos, s.at + 60, 620.0)).max(0.0);
                    const N: usize = 18;
                    let mut all: Vec<(f32, f32, f32, usize)> = (0..N)
                        .map(|i| {
                            let a = i as f32 / N as f32 * std::f32::consts::TAU + self.t * 0.55;
                            let near = 0.5 + 0.5 * a.sin();
                            (self.cx + self.w * 0.40 * q * a.cos(), self.cy + self.h * 0.35 * q * a.sin(), self.h * (0.075 + 0.075 * near) * q * (1.0 + 0.1 * self.kick), i)
                        })
                        .collect();
                    all.sort_by(|a, b| a.2.total_cmp(&b.2));
                    for (px, py, sz, i) in all {
                        let turn = 0.35 * (self.t * 1.6 + i as f32 * 1.9).sin();
                        self.drawing(d, px, py, sz * 1.25, turn, 1.0);
                    }
                } else if let Some(d) = drawn {
                    // its picture, a little alive
                    let q = spring(since(self.pos, s.at + 120, 360.0)).max(0.0);
                    let sz = self.h * 0.17 * q * (1.0 + 0.08 * self.kick);
                    let over = if rows == 2 { at == 0 } else { k % 2 == 0 };
                    let py = y + if over { -size * 1.25 - self.h * 0.10 } else { size * 1.25 + self.h * 0.10 };
                    let px = mid.clamp(self.a.left + sz, self.a.right - sz);
                    let tilt = 0.10 * if (self.t * 3.0) as i32 % 2 == 0 { 1.0 } else { -1.0 } * if over { 1.0 } else { -1.0 };
                    self.drawing(d, px, py, sz * 1.2, tilt, 1.0);
                }
                // (the pen is at the letter being written)
                let n = texts[k].chars().count().max(1) as f32;
                let step = (260.0 / n).min(48.0);
                let come = (((self.pos - s.at) as f32 / step + 1.0) / n).clamp(0.0, 1.0);
                end = (mid - wide / 2.0 + wide * come, y);
            }
            at += 1;
        }
        // where the pen is: broad while it writes
        let writing = 1.0 - since(self.pos, w.at + 200, 160.0);
        if writing > 0.0 {
            let (x, wide, up) = (end.0 + size * 0.05, size * 0.46 * writing, size * 0.40);
            self.polygon(&[(x + up * 0.16, end.1 - up), (x + up * 0.16 + wide, end.1 - up), (x - up * 0.16 + wide, end.1 + up), (x - up * 0.16, end.1 + up)], bold, 1.0);
        } else if (self.t * 2.0) as i32 % 2 == 0 || beat < 1.0 {
            self.stroke(&[(end.0 + size * 0.14, end.1 - size * 0.52), (end.0 + size * 0.14, end.1 + size * 0.52)], ink, 0.8, (size * 0.03).max(1.2), false);
        }
        self.camera_off(was);
    }

    fn a_box(&self) -> [f32; 4] {
        [self.a.left, self.a.top, self.a.right, self.a.bottom]
    }
}

/// The drawing in full colour for a word, if there is one (English and French).
fn emoji(word: &str) -> Option<&'static str> {
    let w: String = word.to_lowercase().chars().filter(|c| c.is_alphabetic()).collect();
    Some(match w.as_str() {
        "heart" | "hearts" | "love" | "loved" | "loving" | "lover" | "lovers" | "cœur" | "coeur" | "cœurs" | "amour" | "aime" | "aimer" | "corazón" | "amor" => "❤️",
        "heartbreak" | "heartbroken" | "broken" | "brisé" => "💔",
        "kiss" | "kisses" | "lips" | "bisou" | "embrasse" | "lèvres" | "beso" => "💋",
        "star" | "stars" | "étoile" | "étoiles" | "estrella" | "estrellas" => "⭐",
        "moon" | "night" | "nights" | "tonight" | "midnight" | "nuit" | "nuits" | "lune" | "soir" | "minuit" | "noche" | "luna" => "🌙",
        "sun" | "sunshine" | "summer" | "soleil" | "été" | "sunny" | "sol" => "☀️",
        "morning" | "sunrise" | "dawn" | "matin" | "aube" | "sunset" => "🌅",
        "snow" | "winter" | "cold" | "ice" | "neige" | "hiver" | "froid" | "frozen" => "❄️",
        "christmas" | "noël" => "🎄",
        "music" | "song" | "songs" | "melody" | "musique" | "chanson" | "música" => "🎵",
        "sing" | "singing" | "mic" | "chanter" | "chante" => "🎤",
        "radio" | "stereo" => "📻",
        "guitar" | "guitare" => "🎸",
        "drum" | "drums" | "beat" | "tambour" => "🥁",
        "piano" => "🎹",
        "car" | "cars" | "drive" | "driving" | "ride" | "riding" | "voiture" | "conduire" | "whip" => "🚗",
        "train" => "🚆",
        "shoe" | "shoes" | "walk" | "walking" | "run" | "running" | "sneakers" | "chaussures" | "marche" | "marcher" | "courir" | "cours" => "👟",
        "heels" | "talons" => "👠",
        "dress" | "robe" => "👗",
        "bag" | "bags" | "sac" => "👜",
        "house" | "home" | "maison" | "casa" => "🏠",
        "door" | "doors" | "porte" => "🚪",
        "city" | "town" | "ville" | "downtown" => "🌃",
        "bed" | "sleep" | "sleeping" | "lit" | "dors" | "dormir" => "🛏️",
        "eye" | "eyes" | "see" | "look" | "looking" | "watch" | "watching" | "yeux" | "regard" | "regarde" | "ojos" => "👀",
        "blind" | "aveugle" => "🙈",
        "hand" | "hands" | "main" | "mains" => "🤝",
        "clap" | "applause" => "👏",
        "pray" | "prayer" | "prayers" | "god" | "prie" | "prière" | "dieu" => "🙏",
        "angel" | "angels" | "heaven" | "ange" | "anges" | "paradis" => "😇",
        "devil" | "hell" | "demon" | "demons" | "diable" | "enfer" => "😈",
        "ghost" | "ghosts" | "fantôme" => "👻",
        "flower" | "flowers" | "spring" | "garden" | "fleur" | "fleurs" | "jardin" => "🌸",
        "rose" | "roses" => "🌹",
        "tree" | "trees" | "forest" | "arbre" | "forêt" => "🌳",
        "fire" | "burn" | "burning" | "flame" | "flames" | "hot" | "feu" | "brûle" | "flamme" | "fuego" => "🔥",
        "rain" | "raining" | "storm" | "pluie" | "orage" => "🌧️",
        "thunder" | "lightning" | "electric" | "éclair" | "foudre" => "⚡",
        "rainbow" => "🌈",
        "cloud" | "clouds" | "nuage" | "nuages" => "☁️",
        "tears" | "tear" | "cry" | "crying" | "cried" | "larmes" | "pleure" | "pleurer" => "😢",
        "water" | "eau" | "drown" | "drowning" => "💧",
        "phone" | "call" | "calling" | "number" | "téléphone" | "appelle" | "appeler" => "📱",
        "text" | "message" | "letter" | "lettre" => "💌",
        "fly" | "flying" | "plane" | "avion" | "voler" => "✈️",
        "bird" | "birds" | "wings" | "oiseau" | "ailes" => "🕊️",
        "butterfly" | "butterflies" | "papillon" => "🦋",
        "wolf" | "wolves" | "loup" => "🐺",
        "lion" => "🦁",
        "dog" | "dogs" | "chien" => "🐶",
        "cat" | "cats" | "chat" => "🐱",
        "snake" | "snakes" | "serpent" => "🐍",
        "king" | "queen" | "crown" | "roi" | "reine" | "couronne" => "👑",
        "money" | "cash" | "rich" | "argent" | "riche" | "dollars" | "bills" => "💸",
        "gold" | "golden" | "or" | "medal" => "🏆",
        "diamond" | "diamonds" | "diamant" | "diamants" => "💎",
        "ring" | "bague" | "marry" => "💍",
        "time" | "clock" | "hour" | "hours" | "minute" | "minutes" | "temps" | "heure" | "heures" => "⏰",
        "smile" | "smiling" | "happy" | "sourire" | "heureux" => "😊",
        "laugh" | "laughing" | "rire" => "😂",
        "world" | "earth" | "planet" | "monde" | "terre" | "mundo" => "🌍",
        "space" | "rocket" | "espace" | "fusée" => "🚀",
        "sea" | "ocean" | "wave" | "waves" | "mer" | "océan" | "vagues" | "mar" => "🌊",
        "beach" | "island" | "plage" | "île" => "🏝️",
        "boat" | "ship" | "sail" | "bateau" => "⛵",
        "mountain" | "mountains" | "montagne" => "🏔️",
        "lights" | "light" | "shine" | "shining" | "bright" | "lumière" | "lumières" | "brille" => "✨",
        "lamp" | "idea" => "💡",
        "candle" | "candles" => "🕯️",
        "dance" | "dancing" | "danse" | "danser" | "baila" => "💃",
        "party" | "fête" | "celebrate" => "🎉",
        "disco" | "club" => "🪩",
        "birthday" | "cake" | "anniversaire" | "gâteau" => "🎂",
        "gift" | "present" | "cadeau" => "🎁",
        "wine" | "drink" | "drinks" | "drunk" | "vin" | "boire" => "🍷",
        "champagne" | "toast" => "🥂",
        "coffee" | "café" => "☕",
        "sugar" | "candy" | "sweet" | "sucre" | "bonbon" => "🍬",
        "honey" | "miel" => "🍯",
        "kitchen" | "cuisine" | "cook" => "🍳",
        "cherry" | "cherries" | "cerise" => "🍒",
        "apple" | "pomme" => "🍎",
        "game" | "games" | "play" | "jeu" | "jouer" => "🎮",
        "ball" | "football" => "⚽",
        "book" | "story" | "livre" | "histoire" => "📖",
        "camera" | "picture" | "pictures" | "photo" | "photos" => "📸",
        "movie" | "film" | "cinema" | "hollywood" => "🎬",
        "window" | "windows" | "fenêtre" => "🪟",
        "key" | "keys" | "clé" => "🔑",
        "magic" | "magie" => "🪄",
        "crazy" | "mad" | "insane" | "fou" | "folle" => "🤪",
        "strong" | "power" | "fort" => "💪",
        "speak" | "talk" | "talking" | "parle" | "parler" => "💬",
        "silence" | "silent" | "quiet" | "secret" => "🤫",
        "baby" | "bébé" => "👶",
        "dream" | "dreams" | "dreaming" | "rêve" | "rêves" => "💭",
        "poison" | "die" | "dead" | "death" | "mort" | "mourir" => "💀",
        "bomb" | "boom" | "explode" | "bombe" => "💥",
        "paris" => "🗼",
        _ => return None,
    })
}

fn hex(c: Rgb) -> String {
    let b = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", b(c.0), b(c.1), b(c.2))
}

/// A drawing in these colours, lit from above.
fn coloured(d: &str, ink: Rgb, one: Rgb, two: Rgb) -> String {
    let (lit, low) = (mix(one, (1.0, 1.0, 1.0), 0.42), mix(one, ink, 0.18));
    d.replace("fill=\"ONE\"", "fill=\"url(#lit)\"").replace("LIT", &hex(lit)).replace("LOW", &hex(low)).replace("INK", &hex(ink)).replace("ONE", &hex(one)).replace("TWO", &hex(two))
}

/// Drawings that look well many at a time.
fn rings(word: &str) -> bool {
    matches!(word.to_lowercase().as_str(), "star" | "stars" | "étoile" | "étoiles" | "heart" | "hearts" | "love" | "amour" | "cœur" | "snow" | "neige" | "flowers" | "roses" | "fleurs" | "diamonds" | "music" | "musique")
}

/// A small drawing for a word: INK is the line, ONE and TWO its colours.
fn doodle(word: &str) -> Option<String> {
    let w: String = word.to_lowercase().chars().filter(|c| c.is_alphabetic()).collect();
    let body = match w.as_str() {
        "heart" | "hearts" | "love" | "loved" | "loving" | "lover" | "cœur" | "coeur" | "cœurs" | "amour" | "aime" | "aimer" => r#"<path fill="ONE" d="M24 41C9 31 4 23 6 15c2-8 13-9 18 1 5-10 17-9 18-1 2 8-4 16-18 26z"/><path fill="none" stroke="TWO" d="M12 16c0-3 2-4 4-4"/>"#,
        "star" | "stars" | "étoile" | "étoiles" => r#"<path fill="ONE" d="M24 5l6 13 13 2-10 9 3 14-12-7-12 7 3-14L5 20l13-2z"/>"#,
        "moon" | "night" | "nights" | "tonight" | "nuit" | "nuits" | "lune" => r#"<path fill="ONE" d="M30 6a18 18 0 1 0 12 27A15 15 0 0 1 30 6z"/><path fill="TWO" d="M38 9l1 4 4 1-4 1-1 4-1-4-4-1 4-1z"/>"#,
        "sun" | "sunshine" | "summer" | "soleil" | "été" | "day" | "jour" => r#"<circle fill="ONE" cx="24" cy="24" r="9"/><path fill="none" d="M24 5v6M24 37v6M5 24h6M37 24h6M10 10l5 5M33 33l5 5M38 10l-5 5M15 33l-5 5"/>"#,
        "snow" | "winter" | "christmas" | "cold" | "ice" | "neige" | "hiver" | "noël" | "froid" => r#"<path fill="none" d="M24 5v38M8 14l32 20M40 14L8 34M19 8l5 5 5-5M19 40l5-5 5 5M8 21l6-3-1-7M40 27l-6 3 1 7"/>"#,
        "music" | "song" | "songs" | "sing" | "singing" | "sound" | "musique" | "chanson" | "chanter" => r#"<path fill="none" d="M17 36V11l22-4v25"/><ellipse fill="ONE" cx="12" cy="36" rx="6" ry="5"/><ellipse fill="TWO" cx="34" cy="32" rx="6" ry="5"/>"#,
        "car" | "cars" | "drive" | "driving" | "ride" | "road" | "voiture" | "route" | "conduire" => r#"<path fill="ONE" d="M5 33V24l6-2 5-9h17l6 9 5 3v8z"/><path fill="TWO" d="M17 16h6v6h-9zM26 16h6l4 6H26z"/><circle fill="INK" cx="14" cy="34" r="4"/><circle fill="INK" cx="35" cy="34" r="4"/>"#,
        "shoe" | "shoes" | "walk" | "walking" | "run" | "running" | "chaussures" | "marche" | "marcher" | "courir" => r#"<path fill="ONE" d="M6 15c4 3 8 2 10-1 4 8 10 12 20 14 6 1 7 4 7 7H6z"/><path fill="TWO" d="M5 35h39v4H7z"/><path fill="none" d="M19 22l4-3M23 26l4-3"/>"#,
        "house" | "home" | "room" | "door" | "maison" | "chambre" | "porte" => r#"<path fill="ONE" d="M9 22v20h30V22"/><path fill="TWO" d="M4 24L24 6l20 18z"/><path fill="INK" d="M20 42V30h8v12z"/>"#,
        "eye" | "eyes" | "see" | "look" | "looking" | "watch" | "yeux" | "regard" | "regarde" | "voir" => r#"<path fill="TWO" d="M4 24c10-14 30-14 40 0-10 14-30 14-40 0z"/><circle fill="ONE" cx="24" cy="24" r="8"/><circle fill="INK" cx="24" cy="24" r="3"/>"#,
        "flower" | "flowers" | "rose" | "roses" | "spring" | "garden" | "fleur" | "fleurs" | "jardin" => r#"<path fill="none" d="M24 24v20M24 36c5 0 8-3 9-6"/><circle fill="ONE" cx="24" cy="9" r="6"/><circle fill="ONE" cx="33" cy="16" r="6"/><circle fill="ONE" cx="30" cy="26" r="6"/><circle fill="ONE" cx="18" cy="26" r="6"/><circle fill="ONE" cx="15" cy="16" r="6"/><circle fill="TWO" cx="24" cy="18" r="5"/>"#,
        "fire" | "burn" | "burning" | "flame" | "flames" | "hot" | "feu" | "brûle" | "flamme" => r#"<path fill="ONE" d="M25 4c2 9 13 13 13 25 0 9-6 15-14 15S10 38 10 30c0-6 4-9 5-14 3 2 4 4 5 7 4-5 6-11 5-19z"/><path fill="TWO" d="M24 42c-5 0-7-4-7-7 0-4 4-6 6-10 4 4 8 6 8 10 0 4-3 7-7 7z"/>"#,
        "rain" | "tears" | "tear" | "cry" | "crying" | "water" | "pluie" | "larmes" | "pleure" | "pleurer" | "eau" => r#"<path fill="ONE" d="M24 5c7 10 13 17 13 25a13 13 0 0 1-26 0C11 22 17 15 24 5z"/><path fill="none" stroke="TWO" d="M17 31c0 4 3 7 6 7"/>"#,
        "phone" | "call" | "calling" | "text" | "téléphone" | "appelle" | "appeler" => r#"<rect fill="ONE" x="13" y="4" width="22" height="40" rx="4"/><path fill="TWO" d="M16 10h16v25H16z"/><path fill="none" d="M22 40h4"/>"#,
        "fly" | "flying" | "plane" | "wings" | "sky" | "avion" | "voler" | "ailes" | "ciel" => r#"<path fill="ONE" d="M4 25L44 7 34 41 23 31z"/><path fill="TWO" d="M23 31L44 7 18 27v12z"/>"#,
        "king" | "queen" | "crown" | "roi" | "reine" | "couronne" => r#"<path fill="ONE" d="M6 37L4 14l11 9 9-16 9 16 11-9-2 23z"/><path fill="TWO" d="M6 37h36v5H6z"/>"#,
        "money" | "cash" | "gold" | "rich" | "diamond" | "diamonds" | "argent" | "riche" | "diamant" => r#"<path fill="ONE" d="M12 8h24l8 11-20 24L4 19z"/><path fill="none" d="M4 19h40M12 8l6 11 6 24 6-24 6-11M18 19l6-11 6 11"/>"#,
        "time" | "clock" | "hour" | "hours" | "minute" | "temps" | "heure" | "heures" => r#"<circle fill="ONE" cx="24" cy="25" r="18"/><circle fill="TWO" cx="24" cy="25" r="13"/><path fill="none" d="M24 16v9l7 4"/>"#,
        "smile" | "happy" | "laugh" | "sourire" | "heureux" | "rire" => r#"<circle fill="ONE" cx="24" cy="24" r="19"/><path fill="none" d="M14 28c4 9 16 9 20 0M17 18v3M31 18v3"/>"#,
        "world" | "earth" | "planet" | "monde" | "terre" => r#"<circle fill="ONE" cx="24" cy="24" r="19"/><path fill="TWO" d="M12 12c8-4 14 0 11 6s-10 3-12 10c-6-4-5-12 1-16zM31 23c8-2 11 3 6 10-5 6-10 3-9-2 1-3 0-7 3-8z"/>"#,
        "sea" | "ocean" | "wave" | "waves" | "beach" | "mer" | "océan" | "vagues" | "plage" => r#"<path fill="ONE" d="M4 40V28c7 0 9-14 20-16 9-1 13 6 10 11-3-4-9-2-8 4 1 5 9 7 18 5v8z"/>"#,
        "lights" | "light" | "shine" | "bright" | "lumière" | "lumières" | "brille" => r#"<path fill="ONE" d="M24 5a14 14 0 0 0-8 25v5h16v-5A14 14 0 0 0 24 5z"/><path fill="TWO" d="M17 35h14v7H17z"/>"#,
        "dance" | "dancing" | "party" | "danse" | "danser" | "fête" => r#"<circle fill="ONE" cx="24" cy="27" r="16"/><path fill="none" d="M24 4v7M8 27h32M24 11c-9 9-9 23 0 32M24 11c9 9 9 23 0 32M11 18h26M11 36h26"/><path fill="TWO" d="M40 6l1 4 4 1-4 1-1 4-1-4-4-1 4-1z"/>"#,
        _ => return None,
    };
    Some(format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48"><defs><linearGradient id="lit" x1="0.2" y1="0" x2="0.7" y2="1"><stop offset="0" stop-color="LIT"/><stop offset="0.5" stop-color="ONE"/><stop offset="1" stop-color="LOW"/></linearGradient></defs><g stroke="INK" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round">{body}</g></svg>"#))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn styles_take_turns_and_can_be_locked() {
        let s = score("A Song (feat. Someone)", "Somebody", Some(&demo()));
        assert_eq!(s.title, ["A", "Song"]);
        let v: Vec<usize> = s.lines.iter().map(|l| l.verse).collect();
        // two lines that come back are the chorus, a verse of their own
        assert_eq!((v[0], v[1], v[2], v[7], v[8], v[9]), (0, 0, 1, 2, 3, 3), "{v:?}");
        assert!(s.verses[0].again.is_some() && s.verses[0].again == s.verses[3].again && s.verses[1].again.is_none());
        // before the words, the title; then the line; and a wipe where the verse changes
        assert_eq!(s.at(0).0, None);
        assert_eq!(s.at(4100).0, Some(0));
        assert!(s.wipe(4100).is_none() && s.wipe(s.lines[2].at).is_some_and(|w| w.1 == 0 && w.2 == 1));
        // without words: the title, in turns
        let t = score("Song", "", None);
        assert!(t.at(1000).1 != t.at(TITLE_MS + 1000).1 && t.wipe(TITLE_MS).is_some() && t.wipe(1000).is_none());
        // the chorus looks the same again, the verse between doesn't
        let mut stage = Stage::new();
        stage.song("A Song", "Somebody", Some(&demo()));
        let looks: Vec<usize> = (0..4).map(|i| stage.look(i)).collect();
        assert!(looks[0] == looks[3] && looks[0] != looks[1] && looks[1] != looks[2] && looks[0] != looks[2], "{looks:?}");
        // and it follows the music
        let c = Palette::default();
        let (calm, wild) = (Verse { pace: 1.0, long: 4.0, line: 5.0, drawn: 0.8, again: None }, Verse { pace: 3.6, long: 4.0, line: 5.0, drawn: 0.0, again: Some(1) });
        let hand = |v: &Verse, heat: f32| (0..60).filter(|i| suits(v, &Cut { seed: *i, soft: 0.5 }, &c, true, heat, 1, &[], 0) == HAND).count();
        assert!(hand(&calm, 0.1) > 40 && hand(&wild, 0.9) == 0, "{} {}", hand(&calm, 0.1), hand(&wild, 0.9));
        for i in 0..NAMES.len() {
            assert_eq!(from_key(key(i)), i);
        }
        assert_eq!(from_key("?"), 0);
    }

    #[test]
    fn it_finds_the_beat() {
        // 120 beats a minute, a clap on every second one, then twice as loud
        let mut b = Beat::default();
        let (dt, mut t, mut claps, mut bursts) = (1.0 / 30.0, 0.0f32, 0, 0);
        while t < 24.0 {
            let (beat, loud) = (t * 2.0, if t > 14.0 { 1.0 } else { 0.35 });
            let hit = (-beat.fract() * 6.0).exp();
            let clap = if beat as i32 % 2 == 1 { hit } else { 0.0 };
            let (snap, burst) = (b.snap, b.burst);
            b.hear(Some([loud * hit, 0.6 * loud * hit, 0.2, 0.7 * clap, 0.7 * clap]), true, t, dt);
            claps += (b.snap > snap) as i32;
            bursts += (b.burst > burst && t > 8.0) as i32;
            t += dt;
        }
        assert!((b.period - 0.5).abs() < 0.03 && b.sure > 0.7, "{} {}", b.period, b.sure);
        assert!((20..=26).contains(&claps), "{claps}");
        assert_eq!(bursts, 1);
        // on a beat it is at one end
        let off = (b.count - b.count.round()).abs();
        let real = (t * 2.0 - (t * 2.0).round()).abs();
        assert!((off - real).abs() < 0.25, "{off} {real}");
        // however it moves, no edge shows
        let a = rect(10.0, 20.0, 960.0, 540.0);
        for k in 0..40 {
            (b.count, b.kick, b.burst) = (k as f32 / 20.0, (k % 3) as f32 / 2.0, (k % 2) as f32);
            let m = moving(POSTER, &b, a);
            let det = m.M11 * m.M22 - m.M12 * m.M21;
            for (x, y) in [(a.left, a.top), (a.right, a.top), (a.right, a.bottom), (a.left, a.bottom)] {
                // (where this corner of the screen is in the picture)
                let (dx, dy) = (x - m.M31, y - m.M32);
                let (u, v) = ((dx * m.M22 - dy * m.M21) / det, (dy * m.M11 - dx * m.M12) / det);
                assert!(u > a.left - 0.6 && u < a.right + 0.6 && v > a.top - 0.6 && v < a.bottom + 0.6, "{k}: {u} {v}");
            }
        }
    }

    #[test]
    fn colours_can_be_read_whatever_the_cover() {
        for h in (0..360).step_by(15) {
            for (d, s) in [(120.0, 0.9), (165.0, 0.5), (40.0, 0.95)] {
                let c = Palette { h: [h as f32, (h as f32 + d) % 360.0, (h as f32 + 2.0 * d) % 360.0], s, l: 0.5 };
                let [one, two, ink] = c.flat();
                assert!(contrast(ink, one) > 4.5 && contrast(ink, two) > 4.5, "{h} {d}: {} {}", contrast(ink, one), contrast(ink, two));
            }
        }
        // red and blue pixels: red first, blue next
        let px: Vec<u8> = (0..100).flat_map(|i| if i < 70 { [30, 30, 220, 255] } else { [220, 60, 30, 255] }).collect();
        let p = palette(&px);
        assert!((p.h[0] < 20.0 || p.h[0] > 340.0) && (200.0..250.0).contains(&p.h[1]), "{p:?}");
        assert!(palette(&[90, 90, 90, 255].repeat(50)).s < 0.5);
    }

    #[test]
    fn a_wall_keeps_its_corners() {
        let c = [(10.0, 20.0), (110.0, 0.0), (120.0, 90.0), (0.0, 70.0)];
        let q = Quad::new(c);
        for ((u, v), p) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].into_iter().zip(c) {
            let g = q.at(u, v);
            assert!((g.0 - p.0).abs() < 0.01 && (g.1 - p.1).abs() < 0.01);
        }
    }

    #[test]
    fn drawings_are_all_drawn() {
        for w in ["love", "Stars", "nuit", "sun", "snow", "music", "cars", "shoes", "home", "eyes", "roses", "fire", "rain", "phone", "fly", "queen", "money", "time", "smile", "world", "sea", "lights", "dance"] {
            assert!(doodle(w).is_some_and(|d| d.contains("viewBox")), "{w}");
        }
        assert!(doodle("the").is_none() && emoji("the").is_none() && emoji("Stars,") == Some("⭐"));
    }

    /// Pictures of every style, without showing anything:
    /// LYRIC_SHOTS=<folder> (and LYRIC_COVER=<picture>) cargo test --lib lyric_shots -- --ignored
    #[test]
    fn two_screens_never_look_the_same() {
        let (mut a, mut b) = (Stage::new(), Stage::new());
        a.pair(true);
        b.pair(false);
        for s in [&mut a, &mut b] {
            s.song("Paper Houses", "The Demo Band", Some(&demo()));
        }
        for v in 0..a.score.verses.len() {
            // (either may get there first)
            let (x, y) = if v % 2 == 0 { (a.look(v), b.look(v)) } else { let y = b.look(v); (a.look(v), y) };
            assert_ne!(x, y, "verse {v}");
        }
    }

    #[test]
    #[ignore]
    fn lyric_shots() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let dir = std::path::PathBuf::from(std::env::var("LYRIC_SHOTS").expect("a folder"));
        let mut gfx = Gfx::apart().unwrap();
        let mut stage = Stage::new();
        let l = demo();
        stage.song(&std::env::var("LYRIC_SONG").unwrap_or("Paper Houses".into()), "The Demo Band", Some(&l));
        if let Some(b) = std::env::var("LYRIC_COVER").ok().and_then(|p| std::fs::read(p).ok()).and_then(|b| gfx.decode_max(&b, 640)) {
            stage.cover(&mut gfx, "x", Some(b));
        }
        println!("{:?}", stage.colours);
        // (LYRIC_TALL: a narrow, tall window)
        let (w, h) = if std::env::var_os("LYRIC_TALL").is_some() { (440u32, 850u32) } else { (960, 540) };
        // LYRIC_FILM=<file.mp4>: the whole made-up song as a film (needs ffmpeg)
        if let Ok(film) = std::env::var("LYRIC_FILM") {
            use std::io::Write;
            let size = format!("{w}x{h}");
            let mut ff = std::process::Command::new("ffmpeg")
                .args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "bgra", "-s", &size, "-r", "30", "-i", "-", "-pix_fmt", "yuv420p", "-crf", "20", &film])
                .stdin(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            let mut pipe = ff.stdin.take().unwrap();
            for i in 0..36 * 30 {
                stage.clock = Some(i as f32 / 30.0);
                let pic = gfx.picture(w, h, |g, dc| {
                    stage.paint(g, dc, rect(0.0, 0.0, w as f32, h as f32), i * 1000 / 30, true, 0);
                });
                pipe.write_all(&gfx.read_back(&pic.unwrap()).unwrap()).unwrap();
            }
            drop(pipe);
            assert!(ff.wait().unwrap().success());
            return;
        }
        let mut times: Vec<(usize, i64)> = Vec::new();
        // LYRIC_ONLY=6,7: only those
        let only: Vec<usize> = std::env::var("LYRIC_ONLY").map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect()).unwrap_or_default();
        for style in 1..NAMES.len() {
            times.extend([2500, 4900, 6500, 10_350, 12_950, 15_700, 26_600, 28_900].map(|t| (style, t)));
        }
        times.extend([1500, 5000, 5500, 6900, 7700, 8900, 9900, 11_900, 13_300, 14_000, 14_700, 16_900, 17_700, 19_600, 20_600, 23_300, 23_900, 29_900, 31_500, 32_400].map(|t| (SPLIT, t)));
        times.extend([4600, 5300, 6000, 12_500, 26_100, 26_300, 26_900, 27_500].map(|t| (POSTER, t)));
        times.extend([-200, -100, 0, 100, 200].map(|t| (0, 16_000 + t)));
        times.retain(|t| only.is_empty() || only.contains(&t.0));
        for (i, (style, pos)) in times.iter().enumerate() {
            // (the music of the second before it)
            for k in (0..30).rev() {
                let t = (*pos - k * 33) as f32 / 1000.0;
                stage.beat.hear(None, true, t, 0.033);
                stage.last = Some(t);
            }
            stage.clock = Some(*pos as f32 / 1000.0);
            let t0 = Instant::now();
            let pic = gfx.picture(w, h, |g, dc| {
                stage.paint(g, dc, rect(0.0, 0.0, w as f32, h as f32), *pos, true, *style);
            }).unwrap();
            let took = t0.elapsed().as_secs_f32() * 1000.0;
            let mut px = gfx.read_back(&pic).unwrap();
            px.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
            let mut enc = png::Encoder::new(std::fs::File::create(dir.join(format!("{i:02}.png"))).unwrap(), w, h);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header().unwrap().write_image_data(&px).unwrap();
            println!("{i:02} style {style} at {pos}: {took:.1} ms");
        }
    }
}
