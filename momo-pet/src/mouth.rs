//! His mouth: a lit shape on his round screen, there only while he talks. It follows the sounds: from the
//! voice while he talks out loud (Windows says which one it is at), else from the letters of what he
//! writes. A few shapes, each held a moment and swapped quickly; a small smile when he is done.

/// What a sound looks like.
#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u8)]
pub enum Say {
    /// nothing: a small smile
    Smile,
    /// m, b, p
    Press,
    /// f, v
    Bite,
    /// w, oo
    Small,
    /// o
    Round,
    /// a
    Wide,
    /// most others
    Half,
    /// ee, s, sh
    Teeth,
}
use Say::*;

pub const ALL: [Say; 8] = [Smile, Press, Bite, Small, Round, Wide, Half, Teeth];

/// Windows' 22 mouth positions, in ours.
pub fn of_viseme(v: i32) -> Say {
    match v {
        0 => Smile,
        2 | 9 | 11 => Wide,
        1 | 4 => Half,
        3 | 8 | 10 => Round,
        5 | 7 | 13 => Small,
        6 | 15 | 16 => Teeth,
        18 => Bite,
        21 => Press,
        _ => Half,
    }
}

/// Seconds a letter takes when he writes.
pub const LETTER: f32 = 0.055;
const HOLD: f32 = 0.085;

/// How long saying it in writing takes.
pub fn secs(text: &str) -> f32 {
    (text.chars().count() as f32 * LETTER).clamp(0.9, 7.0)
}

/// The shape for a written text, this long after he began.
pub fn of_text(text: &str, t: f32) -> Say {
    if t < 0.0 || t >= secs(text) {
        return Smile;
    }
    // (one shape for a little while, and the vowel in it wins)
    let from = ((t / HOLD).floor() * HOLD / LETTER) as usize;
    let some: Vec<char> = text.chars().skip(from).take(2).flat_map(char::to_lowercase).collect();
    let one = |c: &char| match c {
        'a' | 'à' | 'â' => Some(Wide),
        'o' | 'ô' => Some(Round),
        'u' | 'ù' | 'û' | 'w' | 'q' => Some(Small),
        'i' | 'î' | 'y' => Some(Teeth),
        'e' | 'é' | 'è' | 'ê' => Some(Half),
        _ => None,
    };
    if let Some(s) = some.iter().find_map(one) {
        return s;
    }
    match some.first() {
        Some('m' | 'b' | 'p') => Press,
        Some('f' | 'v') => Bite,
        Some('s' | 'z' | 'c' | 'j' | 'x') => Teeth,
        Some(c) if c.is_alphanumeric() => Half,
        Some('.' | '!' | '?' | ',' | ';' | ':') => Smile,
        _ => Press,
    }
}

/// What a sound is like to the ear.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Ear {
    /// a, e, i, o, u: loud
    Vowel,
    /// s, sh, f: hisses
    Hiss,
    /// p, t, k: a short silence
    Stop,
    /// m, l, r
    Soft,
    /// between words and after a sentence; it may not be there at all
    Pause,
}

/// The sounds of a text, roughly: enough to know what his mouth does.
fn sounds(text: &str, fr: bool) -> Vec<(Say, Ear)> {
    use Ear::*;
    let mut out = vec![(Smile, Pause)];
    for word in text.to_lowercase().split_whitespace() {
        let c: Vec<char> = word.chars().filter(|c| c.is_alphanumeric()).collect();
        let vowel = |x: Option<&char>| x.is_some_and(|x| "aeiouyàâéèêëîïôùûœ".contains(*x));
        let mut i = 0;
        while i < c.len() {
            let left = &c[i..];
            let has = |s: &str| left.iter().copied().take(s.chars().count()).eq(s.chars());
            let last = |n: usize| i + n >= c.len();
            let (n, some): (usize, &[(Say, Ear)]) = if fr {
                // (n and m after a vowel, with no vowel behind: said through the nose)
                let nose = |n: usize| matches!(left.get(n), Some('n' | 'm')) && !vowel(left.get(n + 1)) && !matches!(left.get(n + 1), Some('n' | 'm'));
                match left[0] {
                    'e' if has("eau") => (3, &[(Round, Vowel)]),
                    'a' if has("au") => (2, &[(Round, Vowel)]),
                    'o' if has("ou") || has("oû") => (2, &[(Small, Vowel)]),
                    'o' if has("oi") => (2, &[(Small, Soft), (Wide, Vowel)]),
                    'a' if has("ai") && nose(2) => (3, &[(Half, Vowel)]),
                    'a' | 'e' if nose(1) => (2, &[(Wide, Vowel)]),
                    'o' if nose(1) => (2, &[(Round, Vowel)]),
                    'i' | 'u' if nose(1) => (2, &[(Half, Vowel)]),
                    'e' | 'œ' if has("eu") || has("œu") => (2, &[(Small, Vowel)]),
                    'a' | 'e' if has("ai") || has("ei") => (2, &[(Half, Vowel)]),
                    'e' if last(1) && c.len() > 2 || has("es") && last(2) && c.len() > 3 => (2, &[]),
                    'a' | 'à' | 'â' => (1, &[(Wide, Vowel)]),
                    'o' | 'ô' => (1, &[(Round, Vowel)]),
                    'u' | 'û' | 'ù' => (1, &[(Small, Vowel)]),
                    'i' | 'î' | 'ï' | 'y' => (1, &[(Teeth, Vowel)]),
                    'e' | 'é' | 'è' | 'ê' | 'ë' => (1, &[(Half, Vowel)]),
                    's' | 't' | 'd' | 'x' | 'p' | 'z' if last(1) && c.len() > 1 => (1, &[]),
                    'q' if has("qu") => (2, &[(Half, Stop)]),
                    'c' if has("ch") => (2, &[(Teeth, Hiss)]),
                    'p' if has("ph") => (2, &[(Bite, Hiss)]),
                    'c' if matches!(left.get(1), Some('e' | 'i' | 'é' | 'y')) => (1, &[(Teeth, Hiss)]),
                    'g' if matches!(left.get(1), Some('e' | 'i' | 'é')) => (1, &[(Teeth, Soft)]),
                    'ç' | 's' | 'z' => (1, &[(Teeth, Hiss)]),
                    'j' => (1, &[(Teeth, Soft)]),
                    'h' => (1, &[]),
                    _ => (1, &[]),
                }
            } else {
                match left[0] {
                    'i' if has("igh") => (3, &[(Wide, Vowel), (Teeth, Vowel)]),
                    'o' if has("oo") || has("ou") || has("ow") => (2, &[(Round, Vowel), (Small, Vowel)]),
                    'e' if has("ee") || has("ea") => (2, &[(Teeth, Vowel)]),
                    'e' if has("ew") => (2, &[(Small, Vowel)]),
                    'a' if has("ay") || has("ai") => (2, &[(Half, Vowel), (Teeth, Vowel)]),
                    'a' if has("aw") || has("au") || has("al") && !last(2) => (2, &[(Round, Vowel)]),
                    'e' if last(1) && c.len() > 2 && !vowel(c.get(i.wrapping_sub(1))) && c[..i].iter().any(|x| vowel(Some(x))) => (1, &[]),
                    'i' if c.len() == 1 => (1, &[(Wide, Vowel), (Teeth, Vowel)]),
                    'a' => (1, &[(Wide, Vowel)]),
                    'o' => (1, &[(Round, Vowel)]),
                    'u' => (1, &[(if has("ur") { Small } else { Half }, Vowel)]),
                    'y' if i == 0 => (1, &[(Teeth, Soft)]),
                    'i' | 'y' => (1, &[(Teeth, Vowel)]),
                    'e' => (1, &[(Half, Vowel)]),
                    'w' if has("wh") => (2, &[(Small, Soft)]),
                    's' | 'c' if has("sh") || has("ch") => (2, &[(Teeth, Hiss)]),
                    't' if has("th") => (2, &[(Half, Soft)]),
                    'p' if has("ph") => (2, &[(Bite, Hiss)]),
                    'c' if matches!(left.get(1), Some('e' | 'i' | 'y')) => (1, &[(Teeth, Hiss)]),
                    's' | 'z' => (1, &[(Teeth, Hiss)]),
                    'j' => (1, &[(Teeth, Soft)]),
                    _ => (1, &[]),
                }
            };
            out.extend(some);
            if some.is_empty() && !(vowel(left.first()) || fr && last(1) && matches!(left[0], 's' | 't' | 'd' | 'x' | 'p' | 'z')) {
                // (a double letter is one sound)
                if i == 0 || c[i - 1] != left[0] {
                    match left[0] {
                        'm' => out.push((Press, Soft)),
                        'b' | 'p' => out.push((Press, Stop)),
                        'f' => out.push((Bite, Hiss)),
                        'v' => out.push((Bite, Soft)),
                        'w' => out.push((Small, Soft)),
                        't' | 'd' | 'k' | 'c' | 'g' | 'q' | 'x' => out.push((Half, Stop)),
                        'n' | 'l' | 'r' => out.push((Half, Soft)),
                        // (a number is a word or so)
                        '0'..='9' => out.extend([(Half, Vowel), (Teeth, Hiss)]),
                        _ => {}
                    }
                }
            }
            i += n;
        }
        // (a breath only after a mark; between two words nearly nothing)
        if word.ends_with(|c: char| ".,;:!?\u{2026}".contains(c)) {
            out.push((Smile, Pause));
        }
    }
    if out.last() != Some(&(Smile, Pause)) {
        out.push((Smile, Pause));
    }
    out
}

const FRAME: f32 = 0.01;

/// Where each sound of a text is in the voice that says it (seconds): vowels are loud, an s hisses,
/// a p is a moment of silence. The way through that fits best.
pub fn follow(text: &str, fr: bool, pcm: &[i16], rate: u32) -> Vec<(f32, Say)> {
    let k = sounds(text, fr);
    let f: Vec<(f32, f32)> = pcm
        .chunks((rate as f32 * FRAME) as usize)
        .map(|c| {
            let e = c.iter().map(|x| (*x as f32).powi(2)).sum::<f32>() + 1.0;
            let d = c.windows(2).map(|w| (w[1] as f32 - w[0] as f32).powi(2)).sum::<f32>();
            (10.0 * (e / c.len() as f32).log10(), (d / e).sqrt())
        })
        .collect();
    let mut by: Vec<f32> = f.iter().map(|x| x.0).collect();
    by.sort_by(f32::total_cmp);
    let Some(top) = by.get(by.len() * 95 / 100).copied() else { return vec![] };
    // (how much the voice changes from one moment to the next, against how loud: an s does all the time)
    let sharp = 48_000.0 / rate as f32;
    let cost = |ear: Ear, (l, h): (f32, f32)| {
        let (l, hiss) = (l - top, ((h * sharp.recip().max(0.5) - 0.18) / 0.35).clamp(0.0, 1.0));
        let over = |x: f32, by: f32| (x / by).clamp(0.0, 2.0);
        match ear {
            Ear::Vowel => over(-7.0 - l, 8.0) + hiss * 1.2,
            Ear::Soft => over(-16.0 - l, 10.0) + over(l + 4.0, 8.0) + hiss * 0.8,
            Ear::Hiss => (1.0 - hiss) * 1.1 + over(-34.0 - l, 8.0),
            Ear::Stop => over(l + 16.0, 9.0) * (1.0 - 0.4 * hiss),
            Ear::Pause => over(l + 33.0, 7.0) * 1.6,
        }
    };
    let (n, m) = (f.len(), k.len());
    if n < m || n > 12_000 {
        return vec![(0.0, Half), (n as f32 * FRAME, Smile)];
    }
    // best[t]: the least it costs to be through the first sounds by t; from: when the last of them began
    let mut best = vec![f32::MAX; n + 1];
    best[0] = 0.0;
    let mut from: Vec<Vec<u16>> = Vec::with_capacity(m);
    for (_, ear) in &k {
        let mut sum = vec![0.0f32; n + 1];
        for t in 0..n {
            sum[t + 1] = sum[t] + cost(*ear, f[t]);
        }
        let (few, usual, most) = match ear {
            Ear::Vowel => (3, 9, 45),
            Ear::Hiss => (3, 9, 26),
            Ear::Soft => (2, 6, 20),
            Ear::Stop => (2, 6, 16),
            Ear::Pause => (0, 0, 250),
        };
        let (mut next, mut began) = (vec![f32::MAX; n + 1], vec![0u16; n + 1]);
        for t in few..=n {
            for d in few..=most.min(t) {
                let was = best[t - d];
                if was == f32::MAX {
                    continue;
                }
                let odd = if *ear == Ear::Pause { 0.0 } else { let x = (d as f32 / usual as f32).ln(); 1.3 * x * x };
                let c = was + sum[t] - sum[t - d] + odd;
                if c < next[t] {
                    (next[t], began[t]) = (c, (t - d) as u16);
                }
            }
        }
        best = next;
        from.push(began);
    }
    let mut out: Vec<(f32, Say)> = vec![(n as f32 * FRAME, Smile)];
    let mut t = n;
    if best[n] == f32::MAX {
        return vec![(0.0, Half), (n as f32 * FRAME, Smile)];
    }
    for i in (0..m).rev() {
        let b = from[i][t] as usize;
        if b < t {
            out.push((b as f32 * FRAME, k[i].0));
        }
        t = b;
    }
    out.reverse();
    out.dedup_by(|b, a| a.1 == b.1);
    out
}

/// Half as wide, how far open, corners up, square (more than 2: a box), how white, tongue.
type Form = [f32; 6];

fn form(s: Say) -> Form {
    match s {
        Smile => [0.150, 0.0, 0.066, 2.0, 0.0, 0.0],
        Press => [0.115, 0.0, 0.006, 2.0, 0.0, 0.0],
        Bite => [0.125, 0.045, 0.008, 2.6, 0.5, 0.0],
        Small => [0.050, 0.080, 0.0, 2.0, 0.0, 0.0],
        Round => [0.095, 0.170, 0.0, 2.0, 0.0, 0.3],
        Wide => [0.180, 0.225, 0.020, 2.3, 0.0, 1.0],
        Half => [0.150, 0.105, 0.016, 2.4, 0.0, 0.4],
        Teeth => [0.190, 0.078, 0.018, 3.4, 0.75, 0.0],
    }
}

/// half as thick as his lips are when they touch
const LIP: f32 = 0.027;
/// where it is on the screen
const AT: f32 = 0.200;
const COLS: usize = 17;

/// How deep the screen lies there (fitted to the model), and a little in front of it.
fn deep(x: f32, y: f32) -> f32 {
    0.617 - 0.408 * x * x + 0.879 * y - 0.970 * y * y + 0.036
}

pub struct Mouth {
    form: Form,
    say: Say,
    held: f32,
    /// how much of it is there
    there: f32,
    quiet: f32,
    shown: Form,
}

/// Places (x, y, z), faces, colour.
pub struct Lit {
    pub at: Vec<[f32; 3]>,
    pub faces: Vec<[u16; 3]>,
    pub rgb: [u8; 3],
}

impl Mouth {
    pub fn new() -> Mouth {
        Mouth { form: form(Smile), say: Smile, held: 9.0, there: 0.0, quiet: 9.0, shown: [0.0; 6] }
    }

    pub fn step(&mut self, dt: f32, talking: bool, say: Say) {
        self.quiet = if talking { 0.0 } else { self.quiet + dt };
        // (the smile stays a moment)
        let to = if self.quiet < 0.9 { 1.0 } else { 0.0 };
        self.there += (to - self.there) * (1.0 - (-dt * 16.0).exp());
        self.held += dt;
        let say = if talking { say } else { Smile };
        // (never faster than one can see it)
        if say != self.say && self.held > 0.055 {
            (self.say, self.held) = (say, 0.0);
        }
        let k = 1.0 - (-dt * if self.say == Smile { 14.0 } else { 38.0 }).exp();
        for (v, t) in self.form.iter_mut().zip(form(self.say)) {
            *v += (t - *v) * k;
        }
    }

    /// How far open, 0 to 1.
    pub fn open(&self) -> f32 {
        (self.form[1] / 0.225).min(1.0) * self.there
    }

    pub fn there(&self) -> bool {
        self.there > 0.06
    }

    /// He has just finished: glad about it.
    pub fn done(&self) -> bool {
        self.quiet > 0.12 && self.quiet < 0.95 && self.there()
    }

    /// How far it has moved since it was last drawn (body units).
    pub fn moved(&self) -> f32 {
        let now = self.now();
        (0..3).map(|i| (now[i] - self.shown[i]).abs()).fold(0.0, f32::max)
    }

    pub fn drawn(&mut self) {
        self.shown = self.now();
    }

    fn now(&self) -> Form {
        let mut f = self.form;
        for v in &mut f[..3] {
            *v *= self.there;
        }
        f
    }

    /// The shape, and the tongue in it.
    pub fn lit(&self) -> [Lit; 2] {
        let [wide, open, corner, square, white, tongue] = self.now();
        let lip = LIP * self.there.min(1.0);
        let w = wide + lip;
        // (the jaw goes down, the upper lip hardly moves)
        let edge = |u: f32| {
            let round = (1.0 - u.abs().powf(square)).max(0.0).powf(1.0 / square);
            let bend = AT + corner * (u * u - 0.35);
            (bend + (open * 0.32 + lip) * round, bend - (open * 0.68 + lip) * round)
        };
        let sheet = |w: f32, front: f32, edge: &dyn Fn(f32) -> (f32, f32)| {
            let (mut at, mut faces) = (vec![], vec![]);
            for i in 0..COLS {
                // (closer together at the round ends)
                let u = -(std::f32::consts::PI * i as f32 / (COLS - 1) as f32).cos();
                let (a, b) = edge(u);
                for y in [a, b] {
                    at.push([u * w, y, deep(u * w, y) + front]);
                }
                if i > 0 {
                    let n = i as u16 * 2;
                    faces.extend([[n - 2, n - 1, n], [n - 1, n + 1, n]]);
                }
            }
            (at, faces)
        };
        let light = |c: f32| (c + (255.0 - c) * white) as u8;
        let (at, faces) = sheet(w, 0.0, &edge);
        let whole = Lit { at, faces, rgb: [light(244.0), light(176.0), light(239.0)] };
        // a hill at the bottom, well inside
        let tw = w * 0.62;
        let up = open * 0.50 * tongue;
        let (at, faces) = sheet(tw, 0.012, &|u: f32| {
            let low = edge(u * 0.62).1 + lip * 0.7;
            (low + up * (1.0 - u * u).max(0.0).sqrt(), low)
        });
        [whole, Lit { at, faces, rgb: [196, 84, 160] }]
    }

    pub fn tongue(&self) -> bool {
        let f = self.now();
        f[1] * f[5] > 0.03
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_follows_the_sounds() {
        let mut m = Mouth::new();
        assert!(!m.there());
        for _ in 0..20 {
            m.step(1.0 / 60.0, true, Wide);
        }
        assert!(m.there() && m.open() > 0.9 && m.tongue());
        // shut for an m within a twentieth of a second or so
        for _ in 0..5 {
            m.step(1.0 / 60.0, true, Press);
        }
        assert!(m.open() < 0.1, "{}", m.open());
        // done: a smile that stays a moment, and goes
        for _ in 0..40 {
            m.step(1.0 / 60.0, false, Press);
        }
        assert!(m.there() && m.form[2] > 0.055);
        for _ in 0..40 {
            m.step(1.0 / 60.0, false, Press);
        }
        assert!(!m.there());
    }

    /// (SPOKEN=dir, --ignored) Against Windows' voice, that says itself where each sound is.
    #[test]
    #[ignore]
    fn follows_a_voice() {
        let Ok(dir) = std::env::var("SPOKEN") else { return };
        for (n, text) in crate::live_film::LINES.iter().enumerate() {
            let (Ok(w), Ok(l)) = (std::fs::read(format!("{dir}/line{n}.wav")), std::fs::read_to_string(format!("{dir}/line{n}.txt"))) else { continue };
            let pcm: Vec<i16> = w[46..].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
            let real: Vec<(f32, Say)> = l.lines().filter_map(|l| l.split_once(' ').and_then(|(a, b)| Some((a.parse().ok()?, of_viseme(b.parse().ok()?))))).collect();
            let t0 = std::time::Instant::now();
            let mine = follow(text, n == 2, &pcm, 22050);
            let ms = t0.elapsed().as_millis();
            let at = |v: &[(f32, Say)], t: f32| v.iter().rev().find(|x| x.0 <= t).map_or(Smile, |x| x.1);
            let secs = pcm.len() as f32 / 22050.0;
            let open = |s: Say| form(s)[1];
            // the same shape, or one as open; and the same without listening: letters spread evenly
            let k: Vec<Say> = sounds(text, n == 2).iter().map(|x| x.0).collect();
            let even: Vec<(f32, Say)> = k.iter().enumerate().map(|(i, s)| (i as f32 / k.len() as f32 * secs, *s)).collect();
            let score = |v: &[(f32, Say)]| {
                let all: Vec<bool> = (0..(secs * 50.0) as usize).map(|i| i as f32 * 0.02).map(|t| [-0.03, 0.0, 0.03].iter().any(|d| (open(at(v, t + d)) - open(at(&real, t))).abs() < 0.05)).collect();
                all.iter().filter(|x| **x).count() as f32 / all.len() as f32
            };
            println!("line {n}: fits {:.2}, spread evenly {:.2}; {} shapes, theirs {}; {ms} ms", score(&mine), score(&even), mine.len(), real.len());
        }
    }

    #[test]
    fn what_a_text_sounds_like() {
        let say = |t: &str, fr| sounds(t, fr).iter().map(|x| x.0).collect::<Vec<_>>();
        assert_eq!(say("Momo", false), [Smile, Press, Round, Press, Round, Smile]);
        assert_eq!(say("beau chat", true), [Smile, Press, Round, Teeth, Wide, Smile]);
        assert_eq!(say("bon", true), [Smile, Press, Round, Smile]);
        // a loud "a", a silence, an "o": each where it is
        let mut pcm = vec![0i16; 4800];
        let tone = |n: usize| (0..n).map(|i| ((i as f32 * 0.03).sin() * 12000.0) as i16).collect::<Vec<_>>();
        pcm.extend(tone(7200));
        pcm.extend(vec![0i16; 14400]);
        pcm.extend(tone(7200));
        let m = follow("a, o", true, &pcm, 48_000);
        let at = |s: Say| m.iter().find(|x| x.1 == s).unwrap().0;
        assert!((at(Wide) - 0.1).abs() < 0.03 && (at(Round) - 0.55).abs() < 0.03, "{m:?}");
        assert_eq!(m.last().unwrap().1, Smile);
    }

    #[test]
    fn written_words() {
        let t = "Hello! Mama is home, wow.";
        let all: Vec<Say> = (0..200).map(|i| of_text(t, i as f32 * 0.01)).collect();
        for s in [Wide, Press, Half, Round, Smile] {
            assert!(all.contains(&s), "{s:?} {all:?}");
        }
        assert_eq!(of_text(t, 60.0), Smile);
        assert!((0..22).all(|v| ALL.contains(&of_viseme(v))));
    }
}
