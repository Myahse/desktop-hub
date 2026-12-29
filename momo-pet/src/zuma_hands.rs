//! "Play Zuma": Momo plays your own Zuma Deluxe. He looks at the game's window only, while it is in front,
//! and his clicks go to that window only: your mouse stays yours. Click in the game, press Esc or say
//! "stop" and it is your turn. Everything stays on the PC.

use crate::brain::{say, Said};
use crate::zuma::{drag, choose, settle, Coming, Table};
use crate::zuma_eyes as eyes;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows::core::{w, BOOL, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

static ON: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(false);

/// how fast the frog's shots fly: 6 pixels a tick, 100 ticks a second (levels.xml)
const FLIES: f32 = 600.0;
/// the same with the steadier aim (measured)
const FASTER: f32 = 1500.0;
/// from what he sees to the ball leaving the frog, seconds
const LATE: f32 = 0.08;

#[derive(Debug, PartialEq)]
enum Ask {
    Play,
    Stop,
}

fn read(asked: &str, playing: bool) -> Option<Ask> {
    let low = crate::hands::plain(asked);
    let w: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let has = |v: &[&str]| v.iter().any(|x| w.contains(x));
    let zuma = has(&["zuma"]);
    if playing && (zuma || w.len() <= 4) && has(&["stop", "arrete", "arreter", "enough", "quit", "assez", "stoppe"]) || playing && ["my turn", "a moi", "a mon tour", "let me play", "laisse moi jouer"].contains(&&*w.join(" ")) {
        return Some(Ask::Stop);
    }
    if !zuma || w.len() > 10 || !has(&["play", "joue", "jouer", "joues", "playing"]) {
        return None;
    }
    // (a question, a memory or something for later is talk)
    if has(&["how", "what", "why", "when", "who", "comment", "pourquoi", "quand", "qui", "quoi", "know", "sais", "like", "love", "aime", "aimes", "yesterday", "hier", "tomorrow", "demain", "remind", "rappelle", "not", "don", "pas", "ne", "stop", "arrete", "music", "musique"]) {
        return None;
    }
    if matches!(w[0], "i" | "we" | "je" | "j" | "on" | "nous") && !has(&["you", "tu", "toi"]) {
        return None;
    }
    Some(Ask::Play)
}

/// His answer, when that was about playing Zuma (and off he goes).
pub fn asked(text: &str, fr: bool) -> Option<String> {
    let t = |en: &str, f: &str| if fr { f.to_string() } else { en.to_string() };
    match read(text, ON.load(Ordering::SeqCst))? {
        Ask::Stop => {
            STOP.store(true, Ordering::SeqCst);
            Some(t("Okay, your turn!", "D'accord, à toi !"))
        }
        Ask::Play if ON.load(Ordering::SeqCst) => Some(t("I'm on it! Say \"stop\" when you want to play.", "J'y suis ! Dis « stop » quand tu veux jouer.")),
        Ask::Play => {
            let open = unsafe { window() };
            let Some(dir) = folder(open) else {
                return Some(t("I can't find Zuma Deluxe on this PC. If it's on another drive, plug it in and ask me again!", "Je ne trouve pas Zuma Deluxe sur ce PC. S'il est sur un autre disque, branche-le et redemande-moi !"));
            };
            // (testing: nothing is opened)
            if std::env::var_os("MOMO_HOME").is_some() {
                return Some("(would play Zuma)".into());
            }
            if open.is_none() {
                unsafe { windows::Win32::UI::Shell::ShellExecuteW(None, w!("open"), w!("steam://rungameid/3330"), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
            }
            STOP.store(false, Ordering::SeqCst);
            ON.store(true, Ordering::SeqCst);
            std::thread::spawn(move || {
                let how = play(dir, fr);
                ON.store(false, Ordering::SeqCst);
                if let Some(how) = how {
                    say(Said::Reply(how, false));
                }
            });
            Some(if open.is_some() {
                t("Give me the frog! Click in the game or say \"stop\" to take over.", "Donne-moi la grenouille ! Clique dans le jeu ou dis « stop » pour reprendre.")
            } else {
                t("Opening Zuma! Start a level and I'll play it. Click in the game or say \"stop\" to take over.", "J'ouvre Zuma ! Lance un niveau et je le joue. Clique dans le jeu ou dis « stop » pour reprendre.")
            })
        }
    }
}

unsafe extern "system" fn each(h: HWND, out: LPARAM) -> BOOL {
    if IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() {
        let mut t = [0u16; 64];
        let n = GetWindowTextW(h, &mut t) as usize;
        if String::from_utf16_lossy(&t[..n]).to_lowercase().contains("zuma") && matches!(&*crate::pc::exe(h).to_lowercase(), "zuma" | "popcapgame1") {
            *(out.0 as *mut Option<HWND>) = Some(h);
            return false.into();
        }
    }
    true.into()
}

unsafe fn window() -> Option<HWND> {
    let mut found: Option<HWND> = None;
    let _ = EnumWindows(Some(each), LPARAM(&mut found as *mut _ as isize));
    found
}

/// Where the game is: next to its program, or in one of Steam's libraries.
pub fn folder(open: Option<HWND>) -> Option<PathBuf> {
    let good = |p: &PathBuf| p.join("levels").join("levels.xml").is_file();
    if let Some(p) = open.and_then(|h| crate::pc::program(h)?.parent().map(PathBuf::from)).filter(good) {
        return Some(p);
    }
    let steam = steam()?;
    let list = std::fs::read_to_string(steam.join("steamapps").join("libraryfolders.vdf")).unwrap_or_default();
    std::iter::once(steam).chain(libraries(&list)).map(|l| l.join("steamapps").join("common").join("Zuma Deluxe")).find(good)
}

fn libraries(vdf: &str) -> Vec<PathBuf> {
    vdf.lines().filter_map(|l| l.trim().strip_prefix("\"path\"")?.trim().trim_matches('"').replace("\\\\", "\\").into()).map(PathBuf::from).collect()
}

fn steam() -> Option<PathBuf> {
    use windows::Win32::System::Registry::*;
    let mut b = [0u16; 512];
    let mut n = std::mem::size_of_val(&b) as u32;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Valve\\Steam"), w!("SteamPath"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)) }.ok().ok()?;
    Some(PathBuf::from(String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]).replace('/', "\\")))
}

/// The game's picture inside its window: x, y, width, height (4:3, in the middle).
fn picture(w: i32, h: i32) -> (i32, i32, i32, i32) {
    if w * 3 > h * 4 {
        let pw = h * 4 / 3;
        ((w - pw) / 2, 0, pw, h)
    } else {
        let ph = w * 3 / 4;
        (0, (h - ph) / 2, w, ph)
    }
}

/// The game as it shows now, 640 x 480.
unsafe fn look(h: HWND) -> Option<Vec<u32>> {
    let (mut r, mut o) = (RECT::default(), POINT::default());
    GetClientRect(h, &mut r).ok()?;
    if !ClientToScreen(h, &mut o).as_bool() || r.right < 320 || r.bottom < 240 {
        return None;
    }
    let (x, y, w, hh) = picture(r.right, r.bottom);
    let screen = GetDC(None);
    let dc = CreateCompatibleDC(Some(screen));
    let bmi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -hh, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
    let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
    let made = CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0);
    let mut out = None;
    if let Ok(bmp) = made {
        let old = SelectObject(dc, bmp.into());
        if BitBlt(dc, 0, 0, w, hh, Some(screen), o.x + x, o.y + y, SRCCOPY).is_ok() {
            let _ = GdiFlush();
            let px = std::slice::from_raw_parts(bits as *const u32, (w * hh) as usize);
            out = Some(small(px, w as usize, hh as usize));
        }
        SelectObject(dc, old);
        let _ = DeleteObject(bmp.into());
    }
    let _ = DeleteDC(dc);
    ReleaseDC(None, screen);
    out
}

/// Down (or up) to 640 x 480: the middle of four looks at each place.
fn small(px: &[u32], w: usize, h: usize) -> Vec<u32> {
    if (w, h) == (eyes::W, eyes::H) {
        return px.iter().map(|p| p & 0xff_ffff).collect();
    }
    let at = |i: usize, n: usize, of: usize| ((i * 4 + 1) * n / (of * 4), (i * 4 + 3) * n / (of * 4));
    let xs: Vec<_> = (0..eyes::W).map(|x| at(x, w, eyes::W)).collect();
    let mut out = Vec::with_capacity(eyes::W * eyes::H);
    for y in 0..eyes::H {
        let (a, b) = at(y, h, eyes::H);
        for &(l, r) in &xs {
            let four = [px[a * w + l], px[a * w + r], px[b * w + l], px[b * w + r]];
            let mid = |s: u32| four.iter().map(|p| p >> s & 255).sum::<u32>() / 4 << s;
            out.push(mid(16) | mid(8) | mid(0));
        }
    }
    out
}

/// A place in the game's picture, in real pixels of its window (Windows turns them into the game's own).
unsafe fn place(h: HWND, at: (f32, f32)) -> LPARAM {
    let mut r = RECT::default();
    let _ = GetClientRect(h, &mut r);
    let (x, y, w, hh) = picture(r.right, r.bottom);
    let px = (x as f32 + at.0.clamp(2.0, 637.0) * w as f32 / 640.0) as i32;
    let py = (y as f32 + at.1.clamp(2.0, 477.0) * hh as f32 / 480.0) as i32;
    LPARAM(((py as isize & 0xffff) << 16) | (px as isize & 0xffff))
}

/// Turn and click, all at once: your own mouse may be over the game too, and the frog looks at both.
unsafe fn click(h: HWND, at: (f32, f32), right: bool) {
    let (down, up, key) = if right { (WM_RBUTTONDOWN, WM_RBUTTONUP, 2) } else { (WM_LBUTTONDOWN, WM_LBUTTONUP, 1) };
    let p = place(h, at);
    for (m, k) in [(WM_MOUSEMOVE, 0), (down, key), (up, 0)] {
        let _ = PostMessageW(Some(h), m, WPARAM(k), p);
    }
}

/// Until it is your turn again. What he says at the end.
fn play(dir: PathBuf, fr: bool) -> Option<String> {
    let t = |en: String, f: String| if fr { f } else { en };
    let _ = unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let mut all = eyes::levels(&dir);
    let frog = eyes::Frog::new(&dir).filter(|_| !all.is_empty());
    let Some(frog) = frog else {
        return Some(t("Hmm, I can't read this Zuma's levels.".into(), "Hmm, je n'arrive pas à lire les niveaux de ce Zuma.".into()));
    };
    let marks = eyes::Marks::new(&dir);
    let long_ago = Instant::now().checked_sub(Duration::from_secs(60)).unwrap_or_else(Instant::now);
    let (mut h, mut level, mut named) = (None, None::<usize>, long_ago);
    let (mut last_shot, mut seen, mut ready, mut waits) = (long_ago, Instant::now(), Instant::now(), None::<Instant>);
    let mut was: Option<(Instant, Vec<eyes::Found>)> = None;
    let mut shots = 0u32;
    // shots in the air, and the ball that should come up in the frog's mouth
    let mut busy: Vec<(Instant, crate::zuma::Zone)> = vec![];
    let mut comes: Option<u8> = None;
    // what the shots in the air will do: when they land, how fast that place rolls, when he shot
    let mut coming: Vec<(Instant, f32, Instant, Coming)> = vec![];
    // the chain's usual speed on this level
    let mut pace = 75.0f32;
    let mut looks_at = std::collections::VecDeque::new();
    // (testing: how far the rolling part still has to go, and how fast it goes)
    let mut rolls = (0.0f32, 0.0f32);
    let mut lands = Instant::now();
    // a big domino falls: hands off until then
    let mut falls = Instant::now();
    let done = |shots: u32| t(format!("Your turn! I shot {shots} balls."), format!("À toi ! J'ai tiré {shots} boules."));
    loop {
        if STOP.load(Ordering::SeqCst) {
            return None; // (he said it already)
        }
        // nothing to play for ten minutes: he lets go
        if seen.elapsed() > Duration::from_secs(600) {
            return (shots > 0).then(|| done(shots));
        }
        let Some(win) = h.filter(|h| unsafe { IsWindow(Some(*h)) }.as_bool()) else {
            if h.take().is_some() && shots > 0 {
                return Some(t(format!("That was fun! I shot {shots} balls."), format!("C'était chouette ! J'ai tiré {shots} boules.")));
            }
            h = unsafe { window() };
            std::thread::sleep(Duration::from_millis(500));
            continue;
        };
        if unsafe { GetForegroundWindow() } != win {
            was = None;
            level = None;
            std::thread::sleep(Duration::from_millis(200));
            continue;
        }
        // your own hand on the mouse, or Esc, while he plays: it's yours
        let down = |k: VIRTUAL_KEY| unsafe { GetAsyncKeyState(k.0 as i32) } < 0;
        if last_shot.elapsed() < Duration::from_secs(3) && (down(VK_LBUTTON) || down(VK_ESCAPE)) {
            return Some(done(shots));
        }
        let t0 = Instant::now();
        let rest = || std::thread::sleep(Duration::from_millis(40).saturating_sub(t0.elapsed()).max(Duration::from_millis(5)));
        let Some(pic) = (unsafe { look(win) }) else {
            std::thread::sleep(Duration::from_millis(300));
            continue;
        };
        if named.elapsed() > Duration::from_secs(1) {
            named = Instant::now();
            // a level he won: on to the next one
            if let Some(ok) = eyes::results(&pic) {
                say(Said::Scene("check"));
                std::thread::sleep(Duration::from_millis(1500));
                unsafe { click(win, ok, false) };
                std::thread::sleep(Duration::from_millis(1500));
                continue;
            }
            let now = eyes::which(&all, &pic);
            if now != level {
                (level, was) = (now, None);
                looks_at.clear();
                // (only the picture of the level he plays is kept)
                for (i, l) in all.iter_mut().enumerate() {
                    if Some(i) == now { l.open() } else { l.back = vec![] }
                }
            }
        }
        let Some(l) = level.map(|i| &all[i]).filter(|l| !l.back.is_empty()) else {
            std::thread::sleep(Duration::from_millis(200));
            continue;
        };
        let found = eyes::balls(l, &pic);
        if found.is_empty() {
            was = None;
            rest();
            continue;
        }
        seen = Instant::now();
        // how they roll: against what he saw about a tenth of a second before
        let mut balls = match &was {
            Some((at, w)) => eyes::moving(l, &found, w, (t0 - *at).as_secs_f32()),
            None => vec![],
        };
        if was.as_ref().is_none_or(|w| t0 - w.0 > Duration::from_millis(100)) {
            was = Some((t0, found));
        }
        if balls.is_empty() || Instant::now() < ready.max(falls) {
            rest();
            continue;
        }
        // (no frog: a menu is in front of it; no ball yet: it is still coming up)
        let Some(looks) = frog.looks(l, &pic) else {
            rest();
            continue;
        };
        let (Some(now), next) = eyes::mouth(l, &pic, looks) else {
            rest();
            continue;
        };
        if comes.is_some_and(|c| c != now) && last_shot.elapsed() < Duration::from_millis(500) {
            rest();
            continue;
        }
        busy.retain(|b| b.0 > t0);
        // (a ball just going in between two others looks like nothing he knows: a moment)
        let settles = Duration::from_millis(190);
        coming.retain(|c| c.0 + settles > t0);
        if coming.iter().any(|c| t0 + Duration::from_millis(20) > c.0) {
            rest();
            continue;
        }
        let mut v: Vec<f32> = balls.iter().map(|b| b.speed.0.hypot(b.speed.1)).filter(|v| (15.0..220.0).contains(v)).collect();
        if v.len() > 4 {
            v.sort_by(f32::total_cmp);
            // (slower for a while is a gift, not how the level is)
            // (what rolls sets the pace, and it goes slower and slower near the hole)
            let left = balls.iter().filter(|b| !b.stands).map(|b| b.left).fold(f32::MAX, f32::min);
            rolls = (left, v[v.len() / 2]);
            // (the middle of the last few hundred looks: a pull back or a rush says nothing about the level, and
            // slower for a while is a gift)
            let v = rolls.1 / drag(left);
            if (45.0..160.0).contains(&v) {
                looks_at.push_back(v);
                if looks_at.len() > 300 {
                    looks_at.pop_front();
                }
                let mut all: Vec<f32> = looks_at.iter().copied().collect();
                all.sort_by(f32::total_cmp);
                if all.len() > 20 {
                    pace = all[all.len() / 2];
                }
            }
        }
        if let Some(m) = &marks {
            for b in &mut balls {
                b.gift = m.on(l, &pic, &eyes::Found { lane: b.lane, s: b.s, colour: b.colour, gift: None }).0;
            }
        }
        let shot = if eyes::ray(l, &pic, looks) { FASTER } else { FLIES };
        let gifts: Vec<_> = balls.iter().filter_map(|b| b.gift).collect();
        let known: Vec<Coming> = coming.iter().map(|(at, v, from, c)| Coming { lands: (*at - t0).as_secs_f32(), by: c.by + v * (t0 - *from).as_secs_f32(), ..*c }).collect();
        settle(&mut balls, &known, |n, s| { let at = &l.lanes[n].at; at[(s.max(0.0) as usize).min(at.len() - 1)] });
        for b in &mut balls {
            b.at = (b.at.0 + b.speed.0 * LATE, b.at.1 + b.speed.1 * LATE);
        }
        let table = Table { tunnels: l.tunnels(), front: eyes::front(l, &balls), frog: l.frog, now, next: next.unwrap_or(now), balls, shot, busy: busy.iter().map(|b| b.1).collect(), pace };
        let Some(s) = choose(&table) else {
            rest();
            continue;
        };
        // while one is still flying, only a sure thing
        if t0 < lands && s.worth <= 9.0 {
            rest();
            continue;
        }
        // nothing good yet: a moment of patience
        if s.worth <= 0.0 && waits.get_or_insert(t0).elapsed() < Duration::from_millis(700) {
            rest();
            continue;
        }
        waits = None;
        if s.swap {
            unsafe { click(win, (l.frog.0 + looks.0 * 100.0, l.frog.1 + looks.1 * 100.0), true) };
            ready = Instant::now() + Duration::from_millis(220);
            continue;
        }
        unsafe { click(win, s.aim, false) };
        shots += 1;
        last_shot = Instant::now();
        // the next one can go while this one flies, somewhere else
        ready = last_shot + Duration::from_millis(150);
        comes = next;
        if s.times > 2 {
            falls = last_shot + Duration::from_secs_f32(s.flies / shot + LATE + 0.7 * s.times as f32);
        }
        // (measured: the ball touches this long after the click)
        let there = last_shot + Duration::from_secs_f32(s.flies / shot + 0.01);
        if s.times > 1 {
            // (a domino: he sees what is left of it once it is over)
            lands = there + Duration::from_millis(170);
            busy.push((there + Duration::from_secs_f32(0.22 + 0.45 * s.times as f32), s.zone));
        } else if s.zone.0 < l.lanes.len() {
            let v = table.balls.iter().find(|b| b.lane == s.zone.0 && b.s == s.by).map_or(0.0, |b| b.speed.0.hypot(b.speed.1));
            coming.push((there, v, t0, Coming { colour: now, lane: s.zone.0, by: s.by, ahead: s.ahead, lands: 0.0 }));
        }
        if std::env::var_os("MOMO_DEBUG").is_some() {
            println!("zuma: {} shot {shots} now {now} next {next:?} balls {} at {:.0},{:.0} worth {:.1} falls {} pace {pace:.0} left {:.0} rolls {:.0} gifts {gifts:?} air {} ray {} took {:?}", l.name, table.balls.len(), s.aim.0, s.aim.1, s.worth, s.times, rolls.0, rolls.1, known.len(), shot > FLIES, t0.elapsed());
            // (testing: the picture he chose from)
            if let Some(d) = std::env::var_os("ZUMA_SHOTS") {
                save(&pic, &PathBuf::from(d).join(format!("{shots:03}.png")).to_string_lossy());
            }
        }
    }
}

/// --selftest --zuma-try look out.png | click x,y | right x,y | play SECONDS [folder for pictures]
pub fn try_out(a: &[String]) {
    let _ = unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let Some(h) = (unsafe { window() }) else { return println!("no game window") };
    let front = unsafe { GetForegroundWindow() } == h;
    let xy = || { let v: Vec<f32> = a[1].split(',').filter_map(|v| v.parse().ok()).collect(); (v[0], v[1]) };
    println!("window {h:?} front {front} program {:?}", crate::pc::program(h));
    match &*a[0] {
        "look" => match unsafe { look(h) } {
            Some(p) => { let _ = save(&p, &a[1]); }
            None => println!("no picture"),
        },
        "click" => unsafe { click(h, xy(), false) },
        "right" => unsafe { click(h, xy(), true) },
        "play" => {
            let secs: u64 = a[1].parse().unwrap_or(20);
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(secs));
                STOP.store(true, Ordering::SeqCst);
            });
            println!("{:?}", folder(Some(h)).map(|d| play(d, false)));
        }
        _ => {}
    }
}

fn save(p: &[u32], to: &str) -> bool {
    let b: Vec<u8> = p.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]).collect();
    image::save_buffer(to, &b, eyes::W as u32, eyes::H as u32, image::ExtendedColorType::Rgb8).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_when_to_play() {
        for s in ["play zuma", "Play Zuma!", "can you play zuma for me", "i want you to play zuma", "joue à Zuma", "momo tu peux jouer à zuma ?"] {
            assert_eq!(read(s, false), Some(Ask::Play), "{s}");
        }
        for s in ["how do you play zuma", "i played zuma yesterday", "i play zuma", "remind me to play zuma", "open zuma", "do you like to play zuma", "ne joue pas à zuma", "stop", "play music"] {
            assert_eq!(read(s, false), None, "{s}");
        }
        for s in ["stop", "stop zuma", "arrête", "arrête de jouer à zuma", "my turn"] {
            assert_eq!(read(s, true), Some(Ask::Stop), "{s}");
        }
        assert_eq!(read("stop the noise in my head please thanks", true), None);
    }

    #[test]
    fn the_picture_in_the_window() {
        assert_eq!(picture(640, 480), (0, 0, 640, 480));
        assert_eq!(picture(1920, 1080), (240, 0, 1440, 1080));
        assert_eq!(picture(1024, 1280), (0, 256, 1024, 768));
        assert_eq!(libraries("\t\"path\"\t\t\"D:\\\\SteamLibrary\"\n\t\"label\"\t\"\"")[0], PathBuf::from("D:\\SteamLibrary"));
    }
}
