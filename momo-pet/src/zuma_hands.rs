//! "Play Zuma": Momo plays your own Zuma Deluxe, also behind your other windows while you use the PC. He looks at
//! the game's window only (what lies over it is never in its picture), and his clicks go to that window only: your
//! mouse and keyboard stay yours. Click in the game, press Esc in it or say "stop" and it is your turn.
//! Everything stays on the PC.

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
/// he keeps the game going behind your windows: it has to be stopped again when he goes
static BEHIND: AtomicBool = AtomicBool::new(false);

/// how fast the frog's shots fly: 6 pixels a tick, 100 ticks a second (levels.xml)
const FLIES: f32 = 600.0;
/// the same with the steadier aim (measured)
const FASTER: f32 = 1500.0;
/// from what he sees to the ball leaving the frog, seconds
const LATE: f32 = 0.08;

#[derive(Debug, PartialEq)]
pub enum Ask {
    Play,
    Stop,
}

fn read(asked: &str, playing: bool) -> Option<Ask> {
    ask(asked, playing, "zuma")
}

/// "Play …" or "stop", said about that game.
pub fn ask(asked: &str, playing: bool, game: &str) -> Option<Ask> {
    let low = crate::hands::plain(asked);
    let w: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let has = |v: &[&str]| v.iter().any(|x| w.contains(x));
    let zuma = has(&[game]);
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
            crate::broforce::stop();
            crate::ninja::stop();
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
            if let Some(d) = std::env::var_os("LOCALAPPDATA") {
                note_breaks(PathBuf::from(d).join("MomoPet"));
            }
            let game = std::thread::Builder::new().name("zuma".into()).spawn(move || {
                let how = kept_up(3, || play(dir.clone(), fr)).unwrap_or_else(|| {
                    Some(if fr { "Oups, je me suis emmêlé dans Zuma. Dis « joue à zuma » et je réessaie !".into() } else { "Oops, I got tangled up in Zuma. Say \"play zuma\" and I'll try again!".into() })
                });
                let_go();
                ON.store(false, Ordering::SeqCst);
                if let Some(how) = how {
                    say(Said::Reply(how, false));
                }
            });
            if game.is_err() {
                ON.store(false, Ordering::SeqCst);
            }
            Some(if open.is_some() {
                t("Give me the frog! You can use the PC meanwhile, I play on behind your windows. Click in the game or say \"stop\" to take over.", "Donne-moi la grenouille ! Tu peux te servir du PC, je joue derrière tes fenêtres. Clique dans le jeu ou dis « stop » pour reprendre.")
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

pub fn libraries(vdf: &str) -> Vec<PathBuf> {
    vdf.lines().filter_map(|l| l.trim().strip_prefix("\"path\"")?.trim().trim_matches('"').replace("\\\\", "\\").into()).map(PathBuf::from).collect()
}

pub fn steam() -> Option<PathBuf> {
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

/// how big Windows makes things on this screen (96: as they are)
unsafe fn dpi_of(m: HMONITOR) -> u32 {
    let (mut x, mut y) = (96, 96);
    let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
    x
}

#[link(name = "user32")]
extern "system" {
    fn PrintWindow(h: HWND, dc: HDC, flags: u32) -> BOOL;
}

/// The game as it shows now, 640 x 480: from the screen when it is in front, or from Windows' own picture of
/// that one window when others lie over it (what lies over it is never in that picture).
unsafe fn look(h: HWND) -> Option<Vec<u32>> {
    look_so(h, GetForegroundWindow() != h)
}

unsafe fn look_so(h: HWND, behind: bool) -> Option<Vec<u32>> {
    let (mut r, mut o) = (RECT::default(), POINT::default());
    GetClientRect(h, &mut r).ok()?;
    if !ClientToScreen(h, &mut o).as_bool() || r.right < 320 || r.bottom < 240 {
        return None;
    }
    // (an old game knows nothing of big screens: Windows makes it bigger, but its own picture is as it drew it)
    let (cw, ch) = if behind {
        let big = dpi_of(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST)).max(96) as i32;
        let own = GetDpiForWindow(h).max(96) as i32;
        ((r.right * own + big / 2) / big, (r.bottom * own + big / 2) / big)
    } else {
        (r.right, r.bottom)
    };
    let (x, y, w, hh) = picture(cw, ch);
    let screen = GetDC(None);
    let dc = CreateCompatibleDC(Some(screen));
    let bmi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -hh, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
    let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
    let made = CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0);
    let mut out = None;
    if let Ok(bmp) = made {
        let old = SelectObject(dc, bmp.into());
        // (the whole window's picture, moved so that the game's part is ours: client only, as the desktop has it)
        let got = if behind {
            let _ = SetViewportOrgEx(dc, -x, -y, None);
            let got = PrintWindow(h, dc, 1 | 2).as_bool();
            let _ = SetViewportOrgEx(dc, 0, 0, None);
            got
        } else {
            BitBlt(dc, 0, 0, w, hh, Some(screen), o.x + x, o.y + y, SRCCOPY).is_ok()
        };
        if got {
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

/// The game stops when you go to another window. Told that it is still the one in use, it goes on, behind the others:
/// only this window hears it, yours keeps your keyboard and mouse.
unsafe fn awake(h: HWND) {
    BEHIND.store(true, Ordering::SeqCst);
    let _ = PostMessageW(Some(h), WM_ACTIVATEAPP, WPARAM(1), LPARAM(0));
}

/// He stops, or goes: a game he kept going behind your windows pauses, so that no life is lost.
pub fn let_go() {
    if BEHIND.swap(false, Ordering::SeqCst) {
        unsafe {
            if let Some(h) = window().filter(|h| GetForegroundWindow() != *h) {
                let _ = PostMessageW(Some(h), WM_ACTIVATEAPP, WPARAM(0), LPARAM(0));
            }
        }
    }
}

/// Your mouse is over the game itself, not over a window of yours.
unsafe fn over(h: HWND) -> bool {
    let mut p = POINT::default();
    GetCursorPos(&mut p).is_ok() && GetAncestor(WindowFromPoint(p), GA_ROOT) == h
}

/// His own shots cross the ways too: a ball by itself, in the colour of a shot and on its line, is that shot,
/// not a ball about to fall in the hole. `air`: how far each can be from the frog by now, where it goes, its colour.
fn without_flying(l: &eyes::Level, found: Vec<eyes::Found>, air: &[(f32, (f32, f32), u8)]) -> Vec<eyes::Found> {
    let alone = |f: &eyes::Found| !found.iter().any(|o| o.lane == f.lane && o.s != f.s && (o.s - f.s).abs() < crate::zuma::WIDE * 1.5);
    let flies = |f: &eyes::Found| {
        let at = l.lanes[f.lane].at[f.s as usize];
        let v = (at.0 - l.frog.0, at.1 - l.frog.1);
        air.iter().any(|&(far, to, colour)| {
            let d = (to.0 - l.frog.0, to.1 - l.frog.1);
            let n = d.0.hypot(d.1).max(1.0);
            let (along, side) = ((v.0 * d.0 + v.1 * d.1) / n, (v.0 * d.1 - v.1 * d.0).abs() / n);
            colour == f.colour && side < 20.0 && along > 0.0 && along < far + 40.0
        })
    };
    let keep: Vec<bool> = found.iter().map(|f| !(flies(f) && alone(f))).collect();
    found.into_iter().zip(keep).filter(|f| f.1).map(|f| f.0).collect()
}

/// Something broke while he played: he picks the game up again where it is, a few times. None: it keeps breaking.
/// (where it broke, not what he saw: %LOCALAPPDATA%\MomoPet\zuma-broke.txt)
fn kept_up<T>(times: u32, mut play: impl FnMut() -> T) -> Option<T> {
    for _ in 0..times {
        if let Ok(how) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(&mut play)) {
            return Some(how);
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    None
}

/// Notes the place in his own code where the playing broke.
fn note_breaks(dir: PathBuf) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |p| {
            if std::thread::current().name() == Some("zuma") {
                use std::io::Write;
                if let (Some(at), Ok(mut f)) = (p.location(), std::fs::OpenOptions::new().create(true).append(true).open(dir.join("zuma-broke.txt"))) {
                    let _ = writeln!(f, "{} {}:{}:{}", env!("CARGO_PKG_VERSION"), at.file(), at.line(), at.column());
                }
            }
            before(p);
        }));
    });
}

/// What happened in his last game, in words and numbers only (no pictures), to see why he lost one:
/// %LOCALAPPDATA%\MomoPet\zuma.txt, and the game before that in zuma-before.txt.
struct Diary {
    file: Option<std::fs::File>,
    from: Instant,
    last: Instant,
    /// why he didn't shoot, since the last line: how often each
    why: Vec<(&'static str, u32)>,
    size: usize,
}

impl Diary {
    /// (one game's worth: about an hour of play)
    const MOST: usize = 1_500_000;

    fn new(dir: Option<PathBuf>) -> Diary {
        let file = dir.and_then(|d| {
            let _ = std::fs::create_dir_all(&d);
            let _ = std::fs::rename(d.join("zuma.txt"), d.join("zuma-before.txt"));
            std::fs::File::create(d.join("zuma.txt")).ok()
        });
        Diary { file, from: Instant::now(), last: Instant::now(), why: vec![], size: 0 }
    }
    fn write(&mut self, line: &str) {
        use std::io::Write;
        if let Some(f) = self.file.as_mut().filter(|_| self.size < Self::MOST) {
            let line = format!("{:.2} {line}\n", self.from.elapsed().as_secs_f32());
            self.size += line.len();
            let _ = f.write_all(line.as_bytes());
        }
    }
    fn wait(&mut self, why: &'static str) {
        match self.why.iter_mut().find(|w| w.0 == why) {
            Some(w) => w.1 += 1,
            None => self.why.push((why, 1)),
        }
        if self.last.elapsed() > Duration::from_secs(1) {
            self.last = Instant::now();
            let all = std::mem::take(&mut self.why).iter().map(|(w, n)| format!("{w} x{n}")).collect::<Vec<_>>().join(", ");
            self.write(&format!("waits: {all}"));
        }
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
    let mut diary = Diary::new(std::env::var_os("LOCALAPPDATA").map(|a| PathBuf::from(a).join("MomoPet")));
    let mut looked = Instant::now();
    let long_ago = Instant::now().checked_sub(Duration::from_secs(60)).unwrap_or_else(Instant::now);
    let (mut h, mut level, mut named) = (None, None::<usize>, long_ago);
    let (mut last_shot, mut seen, mut ready, mut waits) = (long_ago, Instant::now(), Instant::now(), None::<Instant>);
    let mut was: Option<(Instant, Vec<eyes::Found>)> = None;
    // since when the game is in front, and when it was last told to go on behind
    let (mut front, mut woken) = (None::<Instant>, long_ago);
    let mut shots = 0u32;
    // shots in the air, and the ball that should come up in the frog's mouth
    let mut busy: Vec<(Instant, crate::zuma::Zone)> = vec![];
    let mut comes: Option<u8> = None;
    // when he last knew the level, and whether he told you that he doesn't
    let (mut known, mut told) = (Instant::now(), false);
    // the balls he shot a moment ago: when, where to, their colour, how fast
    let mut air: Vec<(Instant, (f32, f32), u8, f32)> = vec![];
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
        let behind = unsafe { GetForegroundWindow() } != win;
        if behind {
            front = None;
            // (nothing to see in a window made small)
            let small = unsafe { IsIconic(win) }.as_bool();
            if small || crate::pc::big_game() {
                let_go();
                (was, level) = (None, None);
                seen = Instant::now();
                diary.wait(if small { "the game is made small" } else { "a big game is on" });
                std::thread::sleep(Duration::from_millis(500));
                continue;
            }
            // (it stops when you go to another window: it is told to go on)
            if !BEHIND.load(Ordering::SeqCst) || level.is_none() && woken.elapsed() > Duration::from_secs(2) {
                if !BEHIND.load(Ordering::SeqCst) {
                    diary.write("plays on behind your windows");
                    (was, level, named) = (None, None, long_ago);
                }
                woken = Instant::now();
                unsafe { awake(win) };
                std::thread::sleep(Duration::from_millis(150));
            }
        } else {
            BEHIND.store(false, Ordering::SeqCst);
            front.get_or_insert_with(Instant::now);
        }
        // your own click in the game, or Esc in it, while he plays: it's yours
        // (not the click that only brings it to the front, nor what you do in other windows)
        let there = front.is_some_and(|f| f.elapsed() > Duration::from_millis(700));
        let down = |k: VIRTUAL_KEY| unsafe { GetAsyncKeyState(k.0 as i32) } < 0;
        if there && last_shot.elapsed() < Duration::from_secs(3) && (down(VK_LBUTTON) && unsafe { over(win) } || down(VK_ESCAPE)) {
            diary.write("you took over");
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
                diary.write("won the level");
                say(Said::Scene("check"));
                std::thread::sleep(Duration::from_millis(1500));
                unsafe { click(win, ok, false) };
                std::thread::sleep(Duration::from_millis(1500));
                continue;
            }
            let mut now = eyes::level(&all, &pic, &frog);
            // (the last level is known by its frog alone, and a turning frog is missed now and then)
            if now.is_some() {
                known = Instant::now();
            } else if known.elapsed() < Duration::from_secs(3) && level.is_some_and(|i| all[i].space) {
                now = level;
            }
            if now != level {
                diary.write(&format!("level: {}", now.map_or("none (a menu, or nothing he knows)", |i| all[i].name.as_str())));
                (level, was) = (now, None);
                looks_at.clear();
                // (only the picture of the level he plays is kept)
                for (i, l) in all.iter_mut().enumerate() {
                    if Some(i) == now { l.open() } else { l.back = vec![] }
                }
            }
        }
        let Some(l) = level.map(|i| &all[i]).filter(|l| !l.back.is_empty()) else {
            diary.wait("no level");
            // (you asked him to play: he says why he doesn't)
            if !told && shots == 0 && known.elapsed() > Duration::from_secs(20) {
                told = true;
                say(Said::Reply(t("I see Zuma, but no level I know. Is a menu open? Start a level and I'll play it.".into(), "Je vois Zuma, mais aucun niveau que je connais. Un menu est ouvert ? Lance un niveau et je le joue.".into()), false));
            }
            std::thread::sleep(Duration::from_millis(200));
            continue;
        };
        air.retain(|a| t0 - a.0 < Duration::from_millis(900));
        let flying: Vec<_> = air.iter().map(|a| ((t0 - a.0).as_secs_f32() * a.3, a.1, a.2)).collect();
        let found = without_flying(l, eyes::balls(l, &pic), &flying);
        if found.is_empty() {
            was = None;
            diary.wait("no balls");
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
        // (twice a second: how near the hole each way is, and how many balls)
        if looked.elapsed() > Duration::from_millis(500) && !balls.is_empty() {
            looked = Instant::now();
            let ways: Vec<String> = (0..l.lanes.len()).map(|n| {
                let on: Vec<f32> = balls.iter().filter(|b| b.lane == n).map(|b| b.left).collect();
                format!("{} balls, {:.0} left", on.len(), on.iter().copied().fold(9999.0, f32::min))
            }).collect();
            diary.write(&format!("sees: {}", ways.join(" | ")));
        }
        if balls.is_empty() || Instant::now() < ready.max(falls) {
            diary.wait(if balls.is_empty() { "nothing sure" } else if Instant::now() < falls { "a domino falls" } else { "loading" });
            rest();
            continue;
        }
        // (no frog: a menu is in front of it; no ball yet: it is still coming up)
        let Some(looks) = frog.looks(l, &pic) else {
            diary.wait("no frog");
            rest();
            continue;
        };
        let (Some(now), next) = eyes::mouth(l, &pic, looks) else {
            diary.wait("no ball in the mouth");
            rest();
            continue;
        };
        if comes.is_some_and(|c| c != now) && last_shot.elapsed() < Duration::from_millis(500) {
            diary.wait("another ball than he thought");
            rest();
            continue;
        }
        busy.retain(|b| b.0 > t0);
        // (a ball just going in between two others looks like nothing he knows: a moment)
        let settles = Duration::from_millis(190);
        coming.retain(|c| c.0 + settles > t0);
        if coming.iter().any(|c| t0 + Duration::from_millis(20) > c.0) {
            diary.wait("a shot lands");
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
            diary.wait("no shot at all");
            rest();
            continue;
        };
        // while one is still flying, only a sure thing
        if t0 < lands && s.worth <= 9.0 {
            diary.wait("one is flying");
            rest();
            continue;
        }
        // nothing good yet: a moment of patience
        if s.worth <= 0.0 && waits.get_or_insert(t0).elapsed() < Duration::from_millis(700) {
            diary.wait("nothing good");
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
        air.push((Instant::now(), s.aim, now, shot));
        // (each way from the hole back, a colour for each ball, a dot where there is a gap: to see where the shot went in)
        for n in 0..l.lanes.len() {
            let mut on: Vec<&crate::zuma::Ball> = table.balls.iter().filter(|b| b.lane == n).collect();
            on.sort_by(|a, b| b.s.total_cmp(&a.s));
            let line: String = on.iter().enumerate().map(|(i, b)| format!("{}{}", if i > 0 && on[i - 1].s - b.s > crate::zuma::WIDE * 1.5 { "." } else { "" }, b.colour)).collect();
            diary.write(&format!("line {n}: {line} from {:.0}", on.first().map_or(0.0, |b| b.s)));
        }
        diary.write(&format!("goes to way {} {} the ball at {:.0}", s.zone.0, if s.ahead { "in front of" } else { "behind" }, s.by));
        diary.write(&format!("shot {shots}: colour {now} next {next:?} at {:.0},{:.0} worth {:.1} falls {} pace {pace:.0} took {} ms", s.aim.0, s.aim.1, s.worth, s.times, t0.elapsed().as_millis()));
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
        // (only numbers: what he makes of the window's own picture, against the screen's when it is in front)
        "behind" => unsafe {
            let (mut r, mut c) = (RECT::default(), RECT::default());
            let _ = (GetWindowRect(h, &mut r), GetClientRect(h, &mut c));
            println!("at {},{}-{},{} client {}x{} style {:x} ex {:x} small {}", r.left, r.top, r.right, r.bottom, c.right, c.bottom, GetWindowLongW(h, GWL_STYLE), GetWindowLongW(h, GWL_EXSTYLE), IsIconic(h).as_bool());
            let mut all = folder(Some(h)).map(|d| eyes::levels(&d)).unwrap_or_default();
            for _ in 0..a.get(1).and_then(|n| n.parse().ok()).unwrap_or(5) {
                for behind in [true, false] {
                    if !behind && GetForegroundWindow() != h {
                        continue;
                    }
                    let t = Instant::now();
                    let Some(p) = look_so(h, behind) else { println!("behind {behind}: nothing"); continue };
                    let ms = t.elapsed().as_secs_f32() * 1000.0;
                    let dark = p.iter().filter(|p| **p == 0).count() * 100 / p.len();
                    let sum = p.iter().fold(0u32, |a, p| a.wrapping_mul(31).wrapping_add(*p));
                    let n = eyes::which(&all, &p);
                    let balls = n.map(|n| { if all[n].back.is_empty() { all[n].open(); } eyes::balls(&all[n], &p).len() });
                    println!("behind {behind}: {ms:.1} ms, black {dark}%, {sum:08x}, level {:?}, balls {balls:?}", n.map(|n| all[n].name.clone()));
                }
                std::thread::sleep(Duration::from_millis(300));
            }
        },
        "wake" => unsafe { awake(h) },
        "peek" => match unsafe { look_so(h, true) } {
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
            let_go();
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
    #[test]
    fn he_gets_up_again() {
        let mut n = 0;
        assert_eq!(super::kept_up(3, || { n += 1; if n < 3 { panic!("tangled") } n }), Some(3));
        assert_eq!(super::kept_up(2, || -> u32 { panic!("tangled") }), None);
    }

    #[test]
    fn his_own_shot_is_no_ball_on_the_way() {
        use crate::zuma_eyes::{Found, Lane, Level};
        // a straight way 100 to the right of the frog, going down
        let lane = Lane { at: (0..480).map(|y| (420.0, y as f32)).collect(), hidden: vec![false; 480] };
        let l = Level { name: "x".into(), frog: (320.0, 240.0), lanes: vec![lane], back: vec![], few: vec![], file: Default::default(), space: false };
        let see = |v: &[(f32, u8)], air: &[(f32, (f32, f32), u8)]| super::without_flying(&l, v.iter().map(|&(s, colour)| Found { lane: 0, s, colour, gift: None }).collect(), air).iter().map(|f| f.s as i32).collect::<Vec<_>>();
        let shot = (120.0, (600.0, 240.0), 2);
        assert_eq!(see(&[(20.0, 1), (52.0, 2), (240.0, 2)], &[shot]), [20, 52], "the shot, crossing");
        assert_eq!(see(&[(240.0, 1)], &[shot]), [240], "another colour");
        assert_eq!(see(&[(240.0, 2)], &[(30.0, shot.1, 2)]), [240], "it can't be there yet");
        assert_eq!(see(&[(300.0, 2)], &[shot]), [300], "not on its line");
        assert_eq!(see(&[(240.0, 2), (272.0, 1)], &[shot]), [240, 272], "part of a line");
        assert_eq!(see(&[(240.0, 2)], &[]), [240]);
    }

    #[test]
    fn keeps_a_diary_of_two_games() {
        let dir = std::env::temp_dir().join(format!("momo-diary-{}", std::process::id()));
        for n in 1..=3 {
            let mut d = super::Diary::new(Some(dir.clone()));
            d.write(&format!("game {n}"));
            d.last -= std::time::Duration::from_secs(2);
            d.wait("no frog");
        }
        let read = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap();
        assert!(read("zuma.txt").contains("game 3") && read("zuma.txt").contains("waits: no frog x1") && read("zuma-before.txt").contains("game 2"));
        let mut d = super::Diary::new(Some(dir.clone()));
        d.size = super::Diary::MOST;
        d.write("too much");
        assert!(read("zuma.txt").is_empty());
        drop(d);
        let _ = std::fs::remove_dir_all(dir);
    }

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
