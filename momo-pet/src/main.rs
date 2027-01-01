//! Momo, the cat in the white hoodie, living on the Windows desktop.
//!
//! One see-through, always-on-top window that follows him around. It is a layered window
//! updated with per-pixel alpha (UpdateLayeredWindow), so clicks go through everywhere except
//! on Momo himself. Left-drag to carry and throw him, right-click for a little menu.
//! Other apps can talk to him over ws://127.0.0.1:47321 (see ws.rs and README.md).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod acting;
mod anim;
mod away;
mod banter;
mod body;
mod brain;
mod broforce;
mod care;
mod chat;
mod crafts;
mod deeds;
mod draw;
mod enhance;
mod errand;
mod eyes;
mod figure;
#[cfg(test)]
mod figure_tests;
mod flight;
mod friend;
mod fx;
mod glass;
mod hands;
mod curious;
mod helps;
mod knows;
mod letter;
mod library;
mod life;
mod live;
mod live_film;
mod memory;
mod mind;
mod mouth;
mod natural;
mod ninja;
mod ninja_hands;
mod ninja_mind;
mod notes;
mod chatter;
mod outfit;
mod rules;
mod will;
mod seek;
mod sight;
mod snip;
mod tricks;
mod wardrobe;
mod order;
mod page;
mod paste;
mod paws;
mod pins;
mod pc;
mod pet;
mod room;
mod school;
mod senses;
mod talk;
mod study;
mod tasks;
mod voice;
mod mail;
mod whats;
mod when;
mod writer;
mod ws;
mod zuma;
mod zuma_eyes;
mod zuma_hands;

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Media::timeBeginPeriod;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// how much room he takes at 100 % display scale, the tips of his ears included
const HEIGHT_AT_96DPI: f32 = 108.0;
/// from his feet to the top of his hood, of that
const TALL: f32 = 0.86;

enum Input {
    Down,
    Up,
    Menu,
}

thread_local! {
    static INPUT: RefCell<Vec<Input>> = const { RefCell::new(Vec::new()) };
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let push = |i| INPUT.with(|q| q.borrow_mut().push(i));
    match msg {
        WM_LBUTTONDOWN => {
            let _ = SetCapture(hwnd);
            push(Input::Down);
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
            push(Input::Up);
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            push(Input::Menu);
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_DESTROY => {
            zuma_hands::let_go();
            broforce::stop();
            ninja::let_go();
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn cursor() -> (f32, f32) {
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    (p.x as f32, p.y as f32)
}

fn work_area_at(x: f32, y: f32) -> RECT {
    unsafe {
        let mon = MonitorFromPoint(POINT { x: x as i32, y: y as i32 }, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(mon, &mut mi);
        mi.rcWork
    }
}

fn is_night() -> bool {
    let h = unsafe { GetLocalTime() }.wHour;
    !(7..22).contains(&h)
}

/// The holidays: 1 December to 6 January (as Desktop Hub's snow).
fn is_christmas(month: u16, day: u16) -> bool {
    month == 12 || (month == 1 && day <= 6)
}

/// Whether he wears his Christmas clothes now: as you chose, else for the holidays.
fn dressed(s: &pet::Soul) -> bool {
    s.clothes.unwrap_or_else(|| {
        let t = unsafe { GetLocalTime() };
        is_christmas(t.wMonth, t.wDay)
    })
}

fn class_of(h: HWND) -> String {
    let mut b = [0u16; 80];
    let n = unsafe { GetClassNameW(h, &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

fn title_of(h: HWND) -> String {
    let mut b = [0u16; 256];
    let n = unsafe { GetWindowTextW(h, &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

fn menu(hwnd: HWND, opens_folders: bool, watching: bool, talking: bool, dressed: bool, helps: bool, curious: bool, practises: bool, studying: bool) -> u32 {
    unsafe {
        let Ok(m) = CreatePopupMenu() else { return 0 };
        let _ = AppendMenuW(m, MF_STRING, 20, w!("Talk to Momo..."));
        let _ = AppendMenuW(m, MF_STRING, 25, w!("Check my PC"));
        let _ = AppendMenuW(m, MF_STRING, 38, w!("Snip the screen"));
        let _ = AppendMenuW(m, MF_STRING, 28, w!("Fix my writing"));
        let _ = AppendMenuW(m, MF_STRING, 29, w!("What matters on this page?"));
        let _ = AppendMenuW(m, MF_STRING, 27, if studying { w!("Stop studying") } else { w!("Study mode...") });
        let _ = AppendMenuW(m, MF_STRING, 21, w!("What I remember..."));
        let _ = AppendMenuW(m, MF_STRING, 32, w!("Training room..."));
        let _ = AppendMenuW(m, MF_STRING, 33, w!("Change his look..."));
        let _ = AppendMenuW(m, MF_STRING, 34, w!("Show me your moves"));
        let _ = AppendMenuW(m, MF_STRING | if watching { MF_CHECKED } else { MF_UNCHECKED }, 22, w!("Momo reads my screen && messages"));
        let _ = AppendMenuW(m, MF_STRING | if talking { MF_CHECKED } else { MF_UNCHECKED }, 24, w!("Momo talks out loud"));
        // (his own voice: fetched when you choose this, then on and off)
        let (own, name) = if natural::ready() {
            (if natural::on() { MF_CHECKED } else { MF_UNCHECKED }, w!("Momo's natural voice"))
        } else if natural::getting() {
            (MF_GRAYED, w!("Momo's natural voice (on its way)"))
        } else {
            (MF_UNCHECKED, w!("Get Momo's natural voice (130 MB)"))
        };
        let _ = AppendMenuW(m, MF_STRING | own, 37, name);
        let _ = AppendMenuW(m, MF_STRING | if helps { MF_CHECKED } else { MF_UNCHECKED }, 26, w!("Momo helps by himself"));
        let _ = AppendMenuW(m, MF_STRING | if curious { MF_CHECKED } else { MF_UNCHECKED }, 30, w!("Momo asks what I'm doing"));
        let _ = AppendMenuW(m, MF_STRING | if practises { MF_CHECKED } else { MF_UNCHECKED }, 31, w!("Momo practises while I'm away"));
        let _ = AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(m, MF_STRING, 1, w!("Wave"));
        let _ = AppendMenuW(m, MF_STRING, 2, w!("Jump"));
        let _ = AppendMenuW(m, MF_STRING, 3, w!("Dance"));
        let _ = AppendMenuW(m, MF_STRING, 10, w!("Play guitar"));
        let _ = AppendMenuW(m, MF_STRING, 11, w!("Glasses on"));
        let _ = AppendMenuW(m, MF_STRING, 12, w!("Headphones"));
        let _ = AppendMenuW(m, MF_STRING, 13, w!("Bamboo snack"));
        let _ = AppendMenuW(m, MF_STRING, 14, w!("Coffee break"));
        let _ = AppendMenuW(m, MF_STRING, 5, w!("Play hide and seek"));
        let _ = AppendMenuW(m, MF_STRING, 35, w!("Play with his friend"));
        let _ = AppendMenuW(m, MF_STRING, 4, w!("Nap time"));
        let _ = AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(m, MF_STRING | if opens_folders { MF_CHECKED } else { MF_UNCHECKED }, 7, w!("Momo may open folders"));
        let _ = AppendMenuW(m, MF_STRING | if dressed { MF_CHECKED } else { MF_UNCHECKED }, 15, w!("Christmas clothes"));
        let _ = AppendMenuW(m, MF_STRING | if friend::home() { MF_CHECKED } else { MF_UNCHECKED }, 36, w!("Momo's friend lives here"));
        let _ = AppendMenuW(m, MF_STRING, 6, w!("About Momo..."));
        let _ = AppendMenuW(m, MF_STRING, 9, w!("Bye Momo (quit)"));
        let (x, y) = cursor();
        let _ = SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY, x as i32, y as i32, Some(0), hwnd, None);
        let _ = DestroyMenu(m);
        cmd.0 as u32
    }
}

/// where Momo's personality and memories are kept between runs
fn soul_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("MomoPet").join("soul.json"))
}

fn load_soul() -> pet::Soul {
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7);
    soul_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_else(|| pet::Soul::roll(seed))
}

/// What he says out loud: without the answers in brackets at the end.
fn aloud(t: &str) -> &str {
    match t.rfind(" (") {
        Some(i) if t.ends_with(')') && t[i..].contains(" / ") => &t[..i],
        _ => t,
    }
}

fn save_soul(s: &pet::Soul) {
    if let (Some(p), Ok(t)) = (soul_path(), serde_json::to_string_pretty(s)) {
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::write(p, t);
    }
}

fn about(s: &pet::Soul) {
    let bar = |v: f32| {
        let n = (v * 5.0).round().clamp(0.0, 5.0) as usize;
        format!("{}{}", "\u{25CF}".repeat(n), "\u{25CB}".repeat(5 - n))
    };
    let text = format!(
        "Momo, the cat in the white hoodie\n\n\
         Curious\t{}\nPlayful\t{}\nShy\t{}\nLazy\t{}\nCuddly\t{}\n\n\
         Loves you\t{}\n\n\
         Petted {} times, danced to {} songs, hid {} times,\nclimbed {} windows, ran to {} messages.",
        bar(s.curious),
        bar(s.playful),
        bar(s.shy),
        bar(s.lazy),
        bar(s.cuddly),
        bar(s.affection),
        s.pets,
        s.songs,
        s.hides,
        s.climbs,
        s.messages
    );
    std::thread::spawn(move || unsafe {
        let t: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        MessageBoxW(None, PCWSTR(t.as_ptr()), w!("About Momo"), MB_ICONINFORMATION);
    });
}

/// Says it out loud when "Momo talks out loud" is on, nodding along. False: he stays quiet.
fn speak(momo: &mut pet::Pet, chat: &chat::Chat, text: &str) -> bool {
    if !brain::store().talk {
        return false;
    }
    voice::say(text);
    momo.command(if chat.open { "speak_chat" } else { "speak" }, Some(voice::secs_for(text)));
    true
}

/// the first two sentences of an answer, for the island (his "✓ Noted" lines kept apart)
fn short(t: &str) -> String {
    let main: Vec<&str> = t.lines().filter(|l| !l.trim_start().starts_with('\u{2713}')).collect();
    let main = main.join(" ");
    let mut out = String::new();
    let mut n = 0;
    for (i, c) in main.char_indices() {
        out.push(c);
        if matches!(c, '.' | '!' | '?') && main[i + c.len_utf8()..].starts_with(' ') {
            n += 1;
            if n == 2 {
                break;
            }
        }
    }
    let mut out = out.trim().to_string();
    if out.chars().count() > 220 {
        out = out.chars().take(217).collect::<String>() + "\u{2026}";
    }
    if let Some(noted) = t.lines().find(|l| l.trim_start().starts_with('\u{2713}')) {
        out = format!("{out} {}", noted.trim());
    }
    if out.is_empty() {
        t.trim().chars().take(220).collect()
    } else {
        out
    }
}

/// The outcome of an errand, for the island (its tick shown as is).
fn short_line(t: &str) -> String {
    t.chars().take(220).collect()
}

/// `momo-pet --selftest`: prints what his eyes and brain see (for checking, debug console).
fn selftest() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    }
    println!("now: {}  nice(+1d 9:00) = {}", notes::now_line(), notes::nice(&notes::fmt(notes::now() + 1440)));
    for d in ["2026-12-19 18:30", "2026-12-19T08:05", "2026-12-20", "bad"] {
        println!("parse {d:?} -> {:?}", notes::parse(d).map(notes::fmt));
    }
    for l in ["See you tomorrow at 8", "meeting 14:30 room B", "File Edit View", "Total 12.99", "rdv vendredi", "Import bookmarks now", "dinner on 19/12", "n'oublie pas le pain"] {
        println!("hinted {l:?} = {}", eyes::hinted(l));
    }
    if std::env::args().any(|a| a == "--voice") {
        println!("{}", voice::report());
        let rx = voice::start();
        for t in ["Hi! I'm Momo. I'll remind you to call Sam tomorrow at six.", "Coucou ! Je te rappelle d'appeler Maman demain soir."] {
            voice::say(t);
            std::thread::sleep(Duration::from_millis(400));
            let t0 = Instant::now();
            while voice::SPEAKING.load(std::sync::atomic::Ordering::Relaxed) && t0.elapsed() < Duration::from_secs(15) {
                std::thread::sleep(Duration::from_millis(100));
            }
            println!("spoke {:.1}s: {t}", t0.elapsed().as_secs_f32() + 0.4);
        }
        if let Some(f) = std::env::args().skip_while(|a| a != "--listen-file").nth(1) {
            println!("from {f}: {:?}", voice::listen_file(&f));
        }
        if std::env::args().any(|a| a == "--listen") {
            println!("listening 5 s...");
            voice::listen(true);
            std::thread::sleep(Duration::from_secs(5));
            voice::listen(false);
            match rx.recv_timeout(Duration::from_secs(5)) {
                Ok(voice::Heard::Text(t)) => println!("heard: {t:?}"),
                Ok(voice::Heard::Nothing) => println!("heard nothing"),
                Ok(voice::Heard::Problem(p)) => println!("problem: {p}"),
                Err(_) => println!("no answer from the ears"),
            }
        }
        return;
    }
    // --plan: what he makes of a few sentences (nothing is done). With MOMO_HOME, on a make-believe home.
    if std::env::args().any(|a| a == "--plan") {
        for q in std::env::args().skip_while(|a| a != "--plan").skip(1) {
            let t0 = Instant::now();
            let Some(m) = mind::read(&q) else { continue };
            print!("{} {:.2} ", m.want, m.sure);
            let r = match tasks::plan(&q, &m) {
                tasks::Heard::NotMine => "(just talk)".to_string(),
                tasks::Heard::Order(s) => format!("order: {s}"),
                tasks::Heard::Paws(p, c, _) => format!("PAWS {p:?} {c:?}"),
                tasks::Heard::Say(s) => format!("says: {s}"),
                tasks::Heard::Go(j, s) => format!("GOES: {:?} {:?} -> {:?} {:?} | {s}", j.act, j.what, j.to, j.name),
            };
            tasks::BUSY.store(false, std::sync::atomic::Ordering::SeqCst);
            println!("{:.1} ms {q:?}\n   {r}", t0.elapsed().as_secs_f32() * 1000.0);
        }
        return;
    }
    // --room 6: his training room, open that long
    if let Some(n) = std::env::args().skip_while(|a| a != "--room").nth(1).and_then(|n| n.parse().ok()) {
        println!("{}", room::try_out(n));
        return;
    }
    // --cards out.png: his glass cards and the ring, as they look on what is behind them now
    if let Some(out) = std::env::args().skip_while(|a| a != "--cards").nth(1) {
        use glass::{Choice, Glass, Part, Tone};
        let files = [PathBuf::from("C:/x/cat.jpg")];
        let mut ring: Vec<Choice> = crafts::offers(&files).into_iter().map(|c| crafts::label(c, &files, false)).map(|(icon, label)| Choice { id: "a", icon, label }).collect();
        ring.push(Choice { id: "x", icon: '\u{E711}', label: "Nothing".into() });
        let pic = std::env::args().skip_while(|a| a != "--cards").nth(2).and_then(|p| crafts::thumb(&PathBuf::from(p), 520)).map(std::rc::Rc::new);
        let b = |a: &str, c: &str| Part::Buttons(vec![("n", a.into(), false), ("y", c.into(), true)]);
        let at = (900.0, 900.0);
        let mut all = vec![
            Glass::ring(ring, at),
            Glass::ring(vec![Choice { id: "a", icon: '\u{F012}', label: "Zip".into() }, Choice { id: "x", icon: '\u{E711}', label: "Nothing".into() }], at),
            Glass::clock("24:59", at),
            Glass::clock("1:32:08", at),
            Glass::card(vec![Part::Busy("Making it fit in 10 MB".into(), "holiday clip.mp4".into(), 0.4), b("Undo", "Show it")], at),
            Glass::card(vec![Part::Title("Your two mains".into()), Part::Row("Jinx".into(), "damage".into(), "\u{2212}5 %".into(), Tone::Bad), Part::Row("Lux".into(), "shield".into(), "+5 %".into(), Tone::Good), Part::Row("A very long name that has no room".into(), "from the page".into(), "14:30".into(), Tone::Plain), b("Close", "Show me")], at),
            Glass::card(vec![Part::Title("Study time".into()), Part::Pick("min", ["25", "45", "60", "90"].map(String::from).to_vec(), 0), Part::Switch("a", "Social media".into(), true), Part::Switch("b", "Games".into(), false), Part::Note("I close matching tabs. Save your drafts first!".into()), b("Not now", "Start")], at),
            Glass::card(vec![Part::Title("Here's my version".into()), Part::Text("Dear Dad,\n\nI hope you are well. ".repeat(14)), b("No", "Use it")], at),
        ];
        if let Some(p) = pic {
            all.push(Glass::card(vec![Part::Pictures(vec![(p.clone(), "3.2 MB".into()), (p, "1.1 MB".into())]), Part::Note("Saved in the same folder".into()), b("Undo", "Show it")], at));
        }
        if std::env::var_os("MOMO_WARDROBE").is_some() {
            let mut o = outfit::Outfit::default();
            all = vec![Glass::card(wardrobe::parts(&o, false), at)];
            (o.fur, o.cloth, o.head, o.face, o.neck, o.back) = (11, 4, 6, 2, 2, 2);
            all.push(Glass::card(wardrobe::parts(&o, true), at));
        }
        if std::env::var_os("MOMO_ROOM").is_some() {
            all = room::pictures().into_iter().map(Some).collect();
        }
        let pics: Vec<_> = all.into_iter().flatten().map(|g| g.picture()).collect();
        let (w, h) = (pics.iter().map(|p| p.0 + 20).sum::<usize>(), pics.iter().map(|p| p.1).max().unwrap());
        let mut img = vec![120u8; w * h * 3];
        let mut x0 = 0;
        for (pw, ph, px) in pics {
            for (i, p) in px.iter().enumerate() {
                let k = ((i / pw) * w + x0 + i % pw) * 3;
                let _ = ph;
                let rest = 255 - (p >> 24);
                for (d, sh) in [(0, 16), (1, 8), (2, 0)] {
                    img[k + d] = ((p >> sh & 255) + 120 * rest / 255).min(255) as u8;
                }
            }
            x0 += pw + 20;
        }
        let _ = image::save_buffer(out, &img, w as u32, h as u32, image::ColorType::Rgb8);
        return;
    }
    // --fix fix|formal|friendly|shorter|english|french FILE...: his better version of these texts
    // --facts TOPIC FILE, --sum FILE: what matters in a page
    if let Some(i) = std::env::args().position(|a| matches!(a.as_str(), "--fix" | "--facts" | "--sum")) {
        use writer::Way::*;
        let a: Vec<String> = std::env::args().skip(i).collect();
        let read = |f: &str| std::fs::read_to_string(f).unwrap_or_default().replace("\r\n", "\n");
        let t0 = Instant::now();
        match a[0].as_str() {
            "--fix" => {
                let w = match a[1].as_str() {
                    "formal" => Formal,
                    "friendly" => Friendly,
                    "shorter" => Shorter,
                    "english" => English,
                    "french" => French,
                    "structure" => Structure,
                    _ => Fix,
                };
                for f in &a[2..] {
                    let t0 = Instant::now();
                    println!("== {f}\n{}\n-- {:.1}s", writer::better(&read(f), w).unwrap_or_else(|e| format!("!! {e}")), t0.elapsed().as_secs_f32());
                }
            }
            "--facts" => println!("== {} {:#?}", a[1], writer::facts(&read(&a[2]), &a[1])),
            _ => println!("== {:?}", writer::sum_up(&read(&a[1]), false)),
        }
        println!("{:.1}s", t0.elapsed().as_secs_f32());
        return;
    }
    // --craft smaller|fit|cutout|read|convert FILE...: what he makes of these files
    if let Some(i) = std::env::args().position(|a| a == "--craft") {
        use crafts::Craft::*;
        let a: Vec<String> = std::env::args().skip(i + 1).collect();
        let c = match a[0].as_str() {
            "smaller" => Smaller,
            "fit" => Fit,
            "cutout" => CutOut,
            "enhance" => Enhance,
            "read" => Read,
            "convert" => Convert,
            "unzip" => Unzip,
            _ => Zip,
        };
        for f in &a[1..] {
            let t0 = Instant::now();
            let m = crafts::make(c, &[PathBuf::from(f)], false, &mut |_| ());
            println!("{:.1}s ok={} {} {} -> {} {:?} {:?}", t0.elapsed().as_secs_f32(), m.ok, m.text, m.before, m.after, m.files, m.words.map(|w| w.chars().take(400).collect::<String>()));
        }
        return;
    }
    if std::env::args().any(|a| a == "--mail") {
        return mail::try_out(&std::env::args().skip_while(|a| a != "--mail").skip(1).collect::<Vec<_>>());
    }
    if std::env::args().any(|a| a == "--whats") {
        return whats::try_out(&std::env::args().skip_while(|a| a != "--whats").skip(1).collect::<Vec<_>>());
    }
    if let Some(i) = std::env::args().position(|a| a == "--zuma-try") {
        return zuma_hands::try_out(&std::env::args().skip(i + 1).collect::<Vec<_>>());
    }
    // --zuma FOLDER picture.png x,y ...: what he sees in pictures of the game, the frog looking at x,y
    if std::env::args().any(|a| a == "--zuma") {
        let a: Vec<String> = std::env::args().skip_while(|a| a != "--zuma").skip(1).collect();
        let mut all = zuma_eyes::levels(std::path::Path::new(&a[0]));
        println!("LEVELS {}", all.len());
        let marks = zuma_eyes::Marks::new(std::path::Path::new(&a[0]));
        for p in a[1..].chunks(2) {
            let Ok(img) = image::open(&p[0]) else { continue };
            let pic: Vec<u32> = img.to_rgb8().pixels().map(|p| (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32).collect();
            let Some(l) = zuma_eyes::Frog::new(std::path::Path::new(&a[0])).and_then(|f| zuma_eyes::level(&all, &pic, &f)) else {
                println!("PIC {} none", p[0]);
                continue;
            };
            all[l].open();
            let t0 = Instant::now();
            let found = zuma_eyes::balls(&all[l], &pic);
            let ms = t0.elapsed().as_secs_f32() * 1000.0;
            let aim: Vec<f32> = p[1].split(',').filter_map(|v| v.parse().ok()).collect();
            let looks = zuma_eyes::Frog::new(std::path::Path::new(&a[0])).and_then(|f| f.looks(&all[l], &pic));
            println!("PIC {} {} {:?} {looks:.2?} aim {:.2},{:.2} {ms:.1}ms", p[0], all[l].name.replace(' ', "_"), zuma_eyes::mouth(&all[l], &pic, looks.unwrap_or((0.0, 1.0))), (aim[0] - all[l].frog.0) / 100.0, (aim[1] - all[l].frog.1) / 100.0);
            for f in found {
                let g = marks.as_ref().map(|m| m.on(&all[l], &pic, &f));
                println!("B {} {} {} {g:?}", f.lane, f.s, f.colour);
            }
        }
        return;
    }
    // --moves out.png [size] [name,name] [shots]: every move, a few moments of each, and what a picture costs
    if let Some(i) = std::env::args().position(|a| a == "--ninja") {
        println!("{}", ninja::try_out(&std::env::args().skip(i + 1).collect::<Vec<_>>()));
        return;
    }
    if std::env::args().any(|a| a == "--moves") {
        let a: Vec<String> = std::env::args().skip_while(|a| a != "--moves").skip(1).collect();
        let Some(out) = a.first() else { return };
        let tall: f32 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(139.0);
        let only: Vec<&str> = a.get(2).map(|s| s.split(',').collect()).unwrap_or_default();
        let list: Vec<_> = anim::all(tall).into_iter().filter(|m| only.is_empty() || only.contains(&m.name.as_str())).collect();
        let shots = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(if only.is_empty() { 3 } else { 8 });
        let (w, h) = ((tall * 1.7) as usize, (tall * 1.8) as usize);
        let cols = shots * if only.is_empty() { 4 } else { 1 };
        let rows = (list.len() * shots).div_ceil(cols);
        let mut all = vec![0u8; cols * w * rows * h * 3];
        let (mut spent, mut n) = (0.0, 0);
        for (i, m) in list.iter().enumerate() {
            let mut actor = acting::Actor::new();
            let mut o = outfit::Outfit::default();
            for (k, v) in a.get(4).iter().flat_map(|s| s.split(',')).filter_map(|s| s.split_once('=')) {
                *o.slot(k) = v.parse().unwrap_or(0);
            }
            actor.wear(o);
            let secs = m.duration().max(if m.looping { 1.6 } else { 0.0 });
            for k in 0..shots {
                let to = secs * (k as f32 + 0.6) / shots as f32;
                let from = if k == 0 { -1.0 } else { secs * (k as f32 - 0.4) / shots as f32 };
                let mut t = from;
                while t < to {
                    let side = m.view == anim::View::Side;
                    let v = m.speed / (tall / (figure::TOP - figure::FEET));
                    let name = if t < 0.0 { "idle" } else { m.name.as_str() };
                    let pointer = if m.name == "watch_l" { (-6.0, 2.0) } else { (6.0, 2.0) };
                    actor.update(1.0 / 60.0, &acting::Now { name, t: t.max(0.0), secs: m.duration(), side, facing: -1.0, speed: (-v, 0.0), pointer, rested: 9.0, ..Default::default() });
                    t += 1.0 / 60.0;
                }
                let mut c = draw::Canvas::new(w, h);
                let t0 = Instant::now();
                let held = m.name == "held";
                actor.draw(&mut c, (w as f32 * 0.5, if held { tall * 0.38 } else { h as f32 - tall * 0.32 }), tall, held, 0.0);
                spent += t0.elapsed().as_secs_f32() * 1000.0;
                n += 1;
                let cell = i * shots + k;
                for (j, p) in c.px.iter().enumerate() {
                    let q = ((cell / cols * h + j / w) * cols * w + cell % cols * w + j % w) * 3;
                    let rest = 255 - (p >> 24);
                    for (d, sh, bg) in [(0, 16, 104), (1, 8, 92), (2, 0, 170)] {
                        // (what he stands on is darker)
                        let bg = if (j / w) as f32 > h as f32 - tall * 0.32 { bg / 2 } else { bg };
                        all[q + d] = ((p >> sh & 255) + bg * rest / 255).min(255) as u8;
                    }
                }
            }
            println!("{} {}", i, m.name);
        }
        println!("{:.2} ms a picture", spent / n as f32);
        let _ = image::save_buffer(out, &all, (cols * w) as u32, (rows * h) as u32, image::ColorType::Rgb8);
        return;
    }
    // --looks out.png "head=1,fur=4" ...: him in each of these
    if std::env::args().any(|a| a == "--looks") {
        let a: Vec<String> = std::env::args().skip_while(|a| a != "--looks").skip(1).collect();
        let Some(out) = a.first() else { return };
        let (w, h, cols) = (250usize, 250usize, 6usize);
        let rows = (a.len() - 1).div_ceil(cols).max(1);
        let mut all = vec![0u8; cols * w * rows * h * 3];
        for (i, s) in a[1..].iter().enumerate() {
            let (mut o, mut name) = (outfit::Outfit::default(), "idle");
            for (k, v) in s.split(',').filter_map(|s| s.split_once('=')) {
                match k {
                    "do" => name = v,
                    k => *o.slot(k) = v.parse().unwrap_or(0),
                }
            }
            let mut actor = acting::Actor::new();
            actor.wear(o);
            for _ in 0..90 {
                actor.update(1.0 / 60.0, &acting::Now { name, t: 1.0, secs: 2.4, pointer: (0.0, 0.0), rested: 0.0, ..Default::default() });
            }
            let mut c = draw::Canvas::new(w, h);
            actor.draw(&mut c, (w as f32 * 0.45, h as f32 - 20.0), 175.0 * o.scale().min(1.0), false, 0.0);
            for (j, p) in c.px.iter().enumerate() {
                let q = ((i / cols * h + j / w) * cols * w + i % cols * w + j % w) * 3;
                let rest = 255 - (p >> 24);
                for (d, sh, bg) in [(0, 16, 120), (1, 8, 150), (2, 0, 190)] {
                    all[q + d] = ((p >> sh & 255) + bg * rest / 255).min(255) as u8;
                }
            }
        }
        let _ = image::save_buffer(out, &all, (cols * w) as u32, (rows * h) as u32, image::ColorType::Rgb8);
        return;
    }
    // --scenes out.png: a moment of every scene, side by side
    // --cost: a minute of each at the pace of the desktop, how many pictures and how much of one core
    if std::env::args().any(|a| a == "--cost") {
        let tall = 139.0;
        let px = tall / (figure::TOP - figure::FEET);
        for (name, calm) in [("idle", true), ("sit", true), ("sleep", false), ("bop", false), ("dance", false)] {
            let mut actor = acting::Actor::new();
            let mut c = draw::Canvas::new(286, 279);
            let (mut n, mut drawn, t0) = (0, 0, Instant::now());
            for i in 0..3600 {
                let t = i as f32 / 60.0;
                actor.update(1.0 / 60.0, &acting::Now { name, t, secs: 2.0, pointer: (20.0, 3.0), rested: 9.0, beat: name == "bop" && i % 30 == 0, ..Default::default() });
                drawn += 1;
                let gap = if name == "sleep" { 5 } else if calm { 3 } else { 2 };
                if drawn >= gap && (actor.moved(px) || drawn > 240) {
                    c.clear();
                    actor.draw(&mut c, (143.0, 220.0), tall, false, 0.0);
                    (drawn, n) = (0, n + 1);
                }
            }
            println!("{name}: {:.1} pictures a second, {:.2} % of a core", n as f32 / 60.0, t0.elapsed().as_secs_f32() / 60.0 * 100.0);
        }
        // the same for how he stands, goes and falls by balance
        for (name, what) in [("idle", 0), ("walk", 1), ("run", 2), ("land_hard", 3)] {
            let (mut actor, mut l) = (acting::Actor::new(), live::Live::new(0.0, 5));
            let mut c = draw::Canvas::new(286, 279);
            let (mut n, mut drawn, mut out, t0) = (0, 0, 0, Instant::now());
            for i in 0..3600 {
                if what == 3 && i % 480 == 10 {
                    let q = i as f32;
                    l.fall([q.sin(), 0.0]);
                }
                let to = if what == 1 || what == 2 { Some(l.at[0] + 20.0) } else { None };
                l.update(1.0 / 60.0, &live::Ask { to, run: what == 2, look: None });
                actor.update(1.0 / 60.0, &acting::Now { name, t: 1.0, secs: 2.0, pointer: (20.0, 3.0), rested: 9.0, live: Some(&l), ..Default::default() });
                drawn += 1;
                let gap = l.gap(actor.far(px));
                if drawn >= gap && (actor.moved(px) || drawn > 240) {
                    c.clear();
                    actor.draw(&mut c, (143.0, 220.0), tall, false, 0.0);
                    (drawn, n) = (0, n + 1);
                    let edge = (0..279).any(|y| c.px[y * 286] >> 24 > 0 || c.px[y * 286 + 285] >> 24 > 0) || (0..286).any(|x| c.px[x] >> 24 > 0 || c.px[278 * 286 + x] >> 24 > 0);
                    out += i32::from(edge);
                }
            }
            println!("live {name}: {:.1} pictures a second, {:.2} % of a core, {out} cut off by the window", n as f32 / 60.0, t0.elapsed().as_secs_f32() / 60.0 * 100.0);
        }
        return;
    }
    // --film out_dir "idle:2,wave,cheer,idle:1" [fps] ["pointer"]: one after the other as he does them on the
    // desktop, a picture each
    if let Some(out) = std::env::args().skip_while(|a| a != "--live").nth(1) {
        let fps = std::env::args().skip_while(|a| a != "--live").nth(2).and_then(|s| s.parse().ok()).unwrap_or(60);
        return live_film::run(std::path::Path::new(&out), fps);
    }
    if std::env::args().any(|a| a == "--film") {
        let a: Vec<String> = std::env::args().skip_while(|a| a != "--film").skip(1).collect();
        let (Some(out), Some(list)) = (a.first(), a.get(1)) else { return };
        let fps: usize = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(30);
        let near = a.iter().any(|s| s == "pointer");
        let _ = std::fs::create_dir_all(out);
        let tall = 210.0;
        let anims = anim::all(tall);
        let mut actor = acting::Actor::new();
        for (k, v) in a.iter().flat_map(|s| s.split(',')).filter_map(|s| s.split_once('=')) {
            let mut o = outfit::Outfit::default();
            *o.slot(k) = v.parse().unwrap_or(0);
            actor.wear(o);
        }
        let (w, h) = (340usize, 330usize);
        let (mut n, mut tick) = (0, 0usize);
        for s in list.split(',') {
            let (name, secs) = s.split_once(':').unwrap_or((s, ""));
            let Some(m) = anims.iter().find(|m| m.name == name) else { continue };
            let secs = secs.parse().unwrap_or(m.duration());
            for i in 0..(secs * 60.0) as usize {
                let side = m.view == anim::View::Side;
                let v = m.speed / (tall / (figure::TOP - figure::FEET));
                let beat = matches!(name, "bop" | "bop_cool" | "listen") && tick % 30 == 0;
                let c = tick as f32 / 60.0;
                let pointer = if near { ((c * 0.9).sin() * 7.0, 1.0) } else { (12.0, 2.0) };
                actor.update(1.0 / 60.0, &acting::Now { name, t: i as f32 / 60.0, secs: m.duration(), side, facing: -1.0, speed: (-v, 0.0), pointer, beat, rested: if near { 0.1 } else { 9.0 }, ..Default::default() });
                if tick % (60 / fps) == 0 {
                    let mut c = draw::Canvas::new(w, h);
                    actor.draw(&mut c, (w as f32 * 0.46, h as f32 - 24.0), tall, false, 0.0);
                    let all: Vec<u8> = c.px.iter().flat_map(|p| {
                        let rest = 255 - (p >> 24);
                        [(16, 104), (8, 92), (0, 170)].map(|(sh, bg)| ((p >> sh & 255) + bg * rest / 255).min(255) as u8)
                    }).collect();
                    let _ = image::save_buffer(std::path::Path::new(out).join(format!("{n:04}.png")), &all, w as u32, h as u32, image::ColorType::Rgb8);
                    n += 1;
                }
                tick += 1;
            }
        }
        return;
    }
    if std::env::args().any(|a| a == "--scenes") {
        let Some(out) = std::env::args().skip_while(|a| a != "--scenes").nth(1) else { return };
        let body = HEIGHT_AT_96DPI * 1.5;
        let (tall, unit) = (body * TALL, 2.0);
        let anims = anim::all(tall);
        let mut actor = acting::Actor::new();
        let (w, h, n) = (300usize, 260usize, fx::SCENES.len());
        let (cols, rows) = (8, n.div_ceil(8));
        let mut all = vec![0u8; cols * w * rows * h * 3];
        for (i, s) in fx::SCENES.iter().enumerate() {
            let mut c = draw::Canvas::new(w, h);
            let mut f = fx::Fx::new(unit);
            let step = s.steps.iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0;
            let a = anims.iter().find(|a| a.name == step).unwrap();
            let feet = (w as f32 * 0.45, h as f32 - 14.0);
            let front = a.view == anim::View::Front;
            let at = fx::Spot { feet, head: (feet.0 + a.grab.0 - a.anchor.0, feet.1 + a.grab.1 - a.anchor.1), side: if front { 1.0 } else { -1.0 }, body };
            f.play(s);
            f.sign(s.name, 9.0);
            for _ in 0..170 {
                f.tick(1.0 / 60.0, &at, false, false, true);
            }
            let now = acting::Now { name: step, secs: a.duration(), side: !front, facing: -1.0, rested: 9.0, ..Default::default() };
            for j in 0..60 {
                actor.update(1.0 / 60.0, &acting::Now { t: j as f32 / 60.0, ..now });
            }
            actor.draw(&mut c, feet, tall, false, 0.0);
            f.draw(&mut c, &at, (0.0, 0.0));
            for (j, p) in c.px.iter().enumerate() {
                let (x, y) = (i % cols * w + j % w, i / cols * h + j / w);
                let k = (y * cols * w + x) * 3;
                let rest = 255 - (p >> 24);
                for (d, sh, bg) in [(0, 16, 78), (1, 8, 92), (2, 0, 120)] {
                    all[k + d] = ((p >> sh & 255) + bg * rest / 255).min(255) as u8;
                }
            }
        }
        let _ = image::save_buffer(out, &all, (cols * w) as u32, (rows * h) as u32, image::ColorType::Rgb8);
        return;
    }
    if std::env::args().any(|a| a == "--brain") {
        // notes go to a throw-away notebook (MOMO_TEST_DIR), never the real one
        if let Some(d) = std::env::var_os("MOMO_TEST_DIR") {
            std::env::set_var("APPDATA", d);
        }
        let (tx, rx) = mpsc::channel();
        brain::connect(tx);
        let samples = [
            "[WhatsApp] Sam: hey are we still on for dinner tomorrow at 7pm at Luigi's?",
            "[Outlook] Anna Martin: Project review moved to Monday 10:30, please bring the slides",
            "[Screen: Brave]\nBREAKING: markets fall on Friday\nSubscribe now for 9.99",
            "[Telegram] Maman: n'oublie pas de m'appeler demain soir vers 20h",
        ];
        for t in samples {
            let t0 = Instant::now();
            brain::extract(t);
            let got: Vec<String> = rx.try_iter().filter_map(|s| if let brain::Said::Noted(n) = s { Some(format!("[{}] {} @ {:?}", n.kind, n.text, n.due)) } else { None }).collect();
            println!("extract {:.1}s {t:?}\n   -> {got:?}", t0.elapsed().as_secs_f32());
        }
        // (sentences after --brain; nothing is done, he only says what he would do)
        let mut talk: Vec<(String, String)> = vec![];
        for q in std::env::args().skip_while(|a| a != "--brain").skip(1) {
            let m = mind::read(&q);
            let kind = m.map(|m| format!("{} {:.2}", m.want, m.sure)).unwrap_or_default();
            // ("doing:winword|Letter.docx - Word": he asks about that)
            if let Some((exe, title)) = q.strip_prefix("doing:").and_then(|d| d.split_once('|')) {
                let t = curious::pretend(exe, title, std::env::var_os("MOMO_FR").is_some()).unwrap_or_else(|| "(not his business)".into());
                println!("{q}\n   [asks] {t}");
                talk.push(("assistant".into(), t));
                continue;
            }
            // ("school:20": he practises that long)
            if let Some(n) = q.strip_prefix("school:").and_then(|n| n.parse().ok()) {
                println!("{q}\n   {}", school::try_out(n));
                continue;
            }
            // (MOMO_TALK: one talk, instead of a new one each time)
            if std::env::var_os("MOMO_TALK").is_none() {
                talk.clear();
            }
            talk.push(("user".into(), q.clone()));
            let t0 = Instant::now();
            brain::ask(talk.clone(), false);
            // (all he says about it; on a make-believe home the errands are really done)
            let mut r = String::new();
            while let Ok(x) = rx.recv_timeout(Duration::from_millis(if r.is_empty() || library::busy() { 50_000 } else { 1200 })) {
                match x {
                    brain::Said::Reply(t, _) => {
                        r += &format!("{t} ({:.1}s) | ", t0.elapsed().as_secs_f32());
                        talk.push(("assistant".into(), t));
                    }
                    brain::Said::Letter(w) => r += &format!("DOES {w:?} | "),
                    brain::Said::Scene(s) => r += &format!("PLAYS {s} | "),
                    brain::Said::Tricks(v) => r += &format!("PLAYS {v:?} | "),
                    brain::Said::Snip(c) => r += &format!("SNIPS {c:?} | "),
                    brain::Said::Paws(f, c) => r += &format!("DOES {c:?} {f:?} | "),
                    brain::Said::Job(j, _) => {
                        r += &format!("GOES {:?} {:?} -> {:?} {:?} | ", j.act, j.what, j.to, j.name);
                        if std::env::var_os("MOMO_HOME").is_some() {
                            r += &format!("{} | ", tasks::perform(&j, &mut |_| ()).text);
                        }
                        tasks::BUSY.store(false, std::sync::atomic::Ordering::SeqCst);
                    }
                    _ => {}
                }
            }
            println!("{q}\n   [{kind}] {}", r.replace('\n', " / "));
        }
        println!("notes:\n{}", brain::store().listing(20));
        return;
    }
    let mut e = eyes::Eyes::new();
    let t = Instant::now();
    println!("messages: {:?} ({:?})", e.messages(), t.elapsed());
    std::thread::sleep(Duration::from_secs(2));
    let t = Instant::now();
    println!("screen: {:?} ({:?})", e.screen(), t.elapsed());
}

fn main() {
    // --sight: the camera, in a process of its own (sight.rs)
    if std::env::args().nth(1).as_deref() == Some("--sight") {
        sight::child(&std::env::args().skip(2).collect::<Vec<_>>());
        return;
    }
    // --natural-voice: his voice, in a process of its own (natural.rs)
    if std::env::args().nth(1).as_deref() == Some("--natural-voice") {
        natural::serve();
        return;
    }
    if std::env::args().any(|a| a == "--selftest") {
        return selftest();
    }
    // only one Momo at a time
    unsafe {
        let _m = CreateMutexW(None, true, w!("Local\\MomoPetSingleInstance"));
        if GetLastError() == ERROR_ALREADY_EXISTS && std::env::var_os("MOMO_SECOND").is_none() {
            return;
        }
    }
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        timeBeginPeriod(1);
    }
    let dpi = unsafe { GetDpiForSystem() } as f32 / 96.0;
    let soul = load_soul();
    let mut wearing = dressed(&soul);
    let height = HEIGHT_AT_96DPI * dpi;
    let tall = height * TALL;
    let zoom_k = height / 150.0;
    let anims = anim::all(tall);
    let mut actor = acting::Actor::new();
    // (how big the little things around him are)
    let zoom = (height / 72.0).round().max(1.0);

    // canvas big enough for any pose, swung around, with room for the shadow below
    let maxdim = height * 1.15;
    let cw = (maxdim * 2.0).ceil() as usize;
    // room above his feet for any pose, below for the shadow and his tail when he climbs
    let ch = (maxdim * 1.95).ceil() as usize;
    let feet_in_canvas = ((cw as f32 / 2.0).round(), (ch as f32 - maxdim * 0.6).round());

    let (events_tx, events) = mpsc::channel();
    ws::start(events_tx);
    let (said_tx, said) = mpsc::channel();
    brain::start(said_tx);
    school::start();
    let heard = voice::start();

    unsafe {
        let hinst: HINSTANCE = GetModuleHandleW(None).unwrap().into();
        let class = w!("MomoPet");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: hinst,
            lpszClassName: class,
            hCursor: LoadCursorW(None, IDC_HAND).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class,
            w!("Momo"),
            WS_POPUP,
            0,
            0,
            cw as i32,
            ch as i32,
            None,
            None,
            Some(hinst),
            None,
        )
        .unwrap();

        // the pixels: a top-down 32-bit DIB we draw into, then hand to UpdateLayeredWindow
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen));
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: cw as i32,
                biHeight: -(ch as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let dib = CreateDIBSection(Some(mem), &bmi, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
        SelectObject(mem, dib.into());
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        paws::open_to_drops(hwnd);

        // start: drop in from the top of the screen, somewhere above the middle
        let wa = work_area_at(cursor().0, cursor().1);
        let start_x = (wa.left + wa.right) as f32 / 2.0 + (wa.right - wa.left) as f32 * 0.15;
        let mut momo = pet::Pet::new(&anims, height, zoom, start_x, wa.top as f32 - 20.0, soul);
        let mut clothes_at = Instant::now();
        let mut senses = senses::Senses::new();
        let mut last_save = Instant::now();
        let mut tucked_under: Option<isize> = None;
        let mut gaming = false;
        // (a game is on, as Desktop Hub says; the one he plays himself; is a game in front, and is it his; when that was looked at)
        let (mut game_on, mut his_game, mut ahead, mut game_seen) = (false, false, (false, false), Instant::now());
        // what he is doing with your files, and whether you asked from the island
        let mut errand: Option<(errand::Errand, bool)> = None;
        // a file in his paws
        let mut held: Option<paws::Paws> = None;
        // a piece of the screen: when you asked (and what for), while you draw the box, what you pinned
        let mut want_snip: Option<(Instant, Option<crafts::Craft>)> = None;
        let mut tidied = Instant::now();
        let mut snipping: Option<(snip::Snip, Option<crafts::Craft>)> = None;
        let mut pins = pins::Pins::new();
        if std::env::var_os("MOMO_SECOND").is_none() {
            snip::clean();
        }
        // a text he looks at, and the window you were in before you talked to him
        let mut letter: Option<letter::Letter> = None;
        let mut want_letter: Option<(letter::Want, bool)> = None;
        let mut doodle: Option<flight::Doodle> = None;
        let mut want_doodle: Option<&'static str> = None;
        let mut in_front = 0isize;
        // you have been writing here for so long; when he last offered to help
        let mut wrote = (0isize, 0f32, Instant::now());
        let mut offer_at = Instant::now() + Duration::from_secs(300);
        let mut study: Option<study::Study> = None;
        let mut want_study: Option<Option<u32>> = None;
        let mut training: Option<room::Room> = None;
        let mut room_again = false;
        let mut wardrobe: Option<wardrobe::Wardrobe> = None;
        let mut want_look: Vec<outfit::Wish> = vec![];
        let mut worn = momo.soul.outfit;
        actor.wear(worn);
        let mut saying: Option<mouth::Say>;
        // hide and seek, and what comes next (his words stay up for a moment first)
        let mut game: Option<seek::Game> = None;
        let mut next_game: Option<(seek::Want, Instant)> = None;
        // his friend (friend.rs)
        let mut friend = friend::Friend::new(friend::Size { height, tall, zoom, cw, ch, feet: feet_in_canvas }, hwnd);
        let mut goals = ninja::trained().goals;
        let mut give: Option<(Vec<PathBuf>, Option<crafts::Craft>)> = None;
        // a folder Momo opened himself: (when asked, window in front before) then (window, its title)
        let mut fx = fx::Fx::new(zoom);
        let mut life = life::Life::new();
        // you called him with the shortcut: since when
        let mut called: Option<Instant> = None;
        // what was closed, told once he has answered you
        let mut swept: Option<String> = None;
        // he brought something up by himself: his bubble goes away again if you leave it
        let mut spoke: Option<Instant> = None;
        // his bubble is away while he takes a picture of the screen
        let mut smile = false;
        let mut spot = fx::Spot { feet: (start_x, 0.0), head: (start_x, 0.0), side: 1.0, body: height };
        // a file that just arrived: its icon falls out of the sky (being fetched, on a thread)
        let mut falling: Option<mpsc::Receiver<Option<(anim::Frame, String)>>> = None;
        let mut opening: Option<(Instant, HWND)> = None;
        let mut opened: Option<(isize, String)> = None;
        // Explorer puts a new window back where it last was: keep setting it down for a moment
        let mut placing: Option<(Instant, HWND, RECT)> = None;
        let debug = std::env::var_os("MOMO_DEBUG").is_some();
        let mut last_log = Instant::now();
        let mut beats = 0u32;
        let mut canvas = draw::Canvas::new(cw, ch);
        let mut chat = chat::Chat::new();
        let mut memory = memory::Memory::new();
        let mut last_due = Instant::now();
        let mut petted = momo.soul.pets;
        let mut looked = Instant::now();
        banter::set_soul(&momo.soul);
        let mut helped = Instant::now();
        // his own island notes come back as "notify" from widget_desktop: don't jump at those
        let mut quiet_until = Instant::now();

        // MOMO_SECOND (testing): MOMO_DO is said to him, or "drop:PATH|PATH" put into his paws
        let mut test = std::env::var("MOMO_DO").ok().filter(|_| std::env::var_os("MOMO_SECOND").is_some()).map(|t| (Instant::now(), t));

        let mut last = Instant::now();
        let mut down_at: Option<(Instant, (f32, f32))> = None;
        let mut last_top = Instant::now();
        let frame = Duration::from_micros(16_667);
        let (mut was_at, mut drawn) = ((start_x, wa.top as f32 - 20.0), 0u32);
        let (mut was_in, mut was_origin) = ((0.0f32, 0.0f32, 0.0f32, 0.0f32), (0.0f32, 0.0f32));
        let mut msg = MSG::default();
        'run: loop {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    break 'run;
                }
                if memory.key(&msg) {
                    continue;
                }
                if let Some(text) = chat.key(&msg) {
                    if text.is_empty() && !chat.open {
                        voice::hush();
                        momo.command("chat_end", None);
                    } else if !text.is_empty() {
                        voice::hush();
                        chat.send(&text);
                        if chat.waiting {
                            momo.command("think", None);
                        }
                    }
                    continue;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let now = Instant::now();
            let dt = (now - last).as_secs_f32().min(0.05);
            last = now;
            // asleep and nobody there: 20 looks around a second instead of 60
            let napping = momo.asleep() && !momo.is_held() && errand.is_none() && !chat.open && away::secs() > 60.0;
            let frame = if napping { frame * 3 } else { frame };

            let cur = cursor();
            let wa = work_area_at(momo.x, momo.y.max(0.0)); // above the screen counts as the screen below
            let s = senses.tick(hwnd, dt);
            // the line being typed: a little spot just right of the text cursor
            let caret = s.caret.map(|(x, _top, bottom)| {
                let x0 = x + maxdim * 0.3;
                pet::Ground { y: bottom, x0, x1: x0 + maxdim * 0.6, id: -1, kind: pet::Spot::Caret, bottom, wall_l: None, wall_r: None }
            })
            // no text cursor shown: the top of the box being typed in. Its sides reach down to
            // the floor, so he can climb up the app to it when it is too high to jump.
            .or(s.type_box.map(|(l, r, top)| {
                let x0 = l + 10.0;
                let x1 = (r - 10.0).max(x0 + maxdim * 0.6);
                let floor = wa.bottom as f32;
                let bottom = if floor > top + 24.0 { floor } else { top };
                pet::Ground { y: top, x0, x1, id: -1, kind: pet::Spot::Caret, bottom, wall_l: Some(l), wall_r: Some(r) }
            }));
            let mut ledges = s.ledges;
            if let Some((e, _)) = &errand {
                ledges.extend(e.grounds());
            }
            ledges.extend(study.as_ref().and_then(|s| s.ground()));
            friend.shelves(&mut ledges);
            let world = pet::World {
                floor: pet::Ground::floor(friend.floor(wa.bottom as f32, dt), wa.left as f32, wa.right as f32),
                ledges,
                caret,
                cursor: cur,
                user_idle: away::secs(),
                night: is_night(),
                music: s.music,
                beat: s.beat,
                music_at: s.music_at,
                video: s.video,
                typing: s.typing,
                typing_in: s.typing_in,
                sent: s.sent,
                message: s.message,
                fg: s.fg,
                fg_changed: s.fg_changed,
                page_changed: s.page_changed,
                music_app: s.music_app,
                perch_new: s.perch_new,
                perching: s.perching,
            };

            // mouse: press = pick up once it moves a little; a click without moving = a poke
            for inp in INPUT.with(|q| std::mem::take(&mut *q.borrow_mut())) {
                if let Some((s, _)) = &mut snipping {
                    match inp {
                        Input::Down => s.press(),
                        Input::Up => s.lift(),
                        Input::Menu => snipping = None,
                    }
                    continue;
                }
                match inp {
                    Input::Down => down_at = Some((now, cur)),
                    Input::Up => {
                        if momo.is_held() {
                            momo.release();
                        } else if down_at.is_some() {
                            friend.stop(&mut momo);
                            // a click: open (or close) the chat bubble
                            if game.is_some() {
                                momo.poke(); // (found!)
                            } else if momo.fed_up() {
                                banter::feels("cross");
                                // clicked again and again: off he goes
                                voice::hush();
                                chat.hide();
                                fx.sign("Hmph!", 2.0);
                            } else if chat.open && GetForegroundWindow() == chat.hwnd {
                                voice::hush();
                                chat.hide();
                                momo.command("chat_end", None);
                            } else {
                                momo.poke();
                                chat.show((momo.x, momo.y), height, true);
                                momo.command("chat", None);
                            }
                        }
                        down_at = None;
                    }
                    Input::Menu => {
                        friend.stop(&mut momo);
                        // (read first: the notebook must be free again for what you choose)
                        let (watch, talk, helps, curious, practises) = {
                            let st = brain::store();
                            (st.watch, st.talk, st.helps, st.curious, st.practises)
                        };
                        match menu(hwnd, momo.soul.opens_folders, watch, talk, wearing, helps, curious, practises, study.as_ref().is_some_and(|s| s.running())) {
                        24 => {
                            let on = {
                                let mut st = brain::store();
                                st.talk = !st.talk;
                                st.save();
                                st.talk
                            };
                            chat.show((momo.x, momo.y), height, false);
                            if on {
                                let t = "Okay! I'll say my answers and reminders out loud now.";
                                chat.tell(t);
                                speak(&mut momo, &chat, t);
                            } else {
                                voice::hush();
                                chat.tell("Okay, I'll stay quiet and just write.");
                            }
                        }
                        37 if natural::ready() => {
                            let on = {
                                let mut st = brain::store();
                                st.natural = !st.natural;
                                st.save();
                                st.natural
                            };
                            voice::hush();
                            chat.show((momo.x, momo.y), height, false);
                            let t = if on { "This is my own voice. Better, no?" } else { "Back to the Windows voice." };
                            chat.tell(t);
                            speak(&mut momo, &chat, t);
                        }
                        37 => {
                            natural::get();
                            chat.show((momo.x, momo.y), height, false);
                            chat.tell("I'm getting my own voice: 130 MB, only this once. It stays on your PC. I'll tell you when I have it.");
                        }
                        26 => {
                            let on = {
                                let mut st = brain::store();
                                st.helps = !st.helps;
                                st.save();
                                st.helps
                            };
                            chat.show((momo.x, momo.y), height, false);
                            chat.tell(if on {
                                "Okay! In the morning I'll tell you what your day holds, I'll ask about what was left undone, and offer the app you usually open. I only ever ask."
                            } else {
                                "Okay, I'll wait until you ask me."
                            });
                        }
                        30 => {
                            let (on, fr) = (!brain::store().curious, tasks::in_french(chat.last_said()));
                            if let Some(t) = curious::asked(if on { "ask me questions" } else { "stop asking" }, fr, false) {
                                chat.show((momo.x, momo.y), height, false);
                                chat.tell(&t);
                            }
                        }
                        31 => {
                            let on = !brain::store().practises;
                            let t = school::switch(on, tasks::in_french(chat.last_said()));
                            chat.show((momo.x, momo.y), height, false);
                            chat.tell(&t);
                        }
                        20 => {
                            chat.show((momo.x, momo.y), height, true);
                            momo.command("chat", None);
                        }
                        38 => want_snip = Some((Instant::now(), None)),
                        28 => want_letter = Some((letter::Want::Better(writer::Way::Fix), false)),
                        29 => want_letter = Some((letter::Want::Facts(String::new()), false)),
                        27 => match &mut study {
                            Some(s) if s.running() => s.stop(&mut paws::Here { momo: &mut momo, fx: &mut fx, spot, height, fr: tasks::in_french(chat.last_said()) }),
                            _ => want_study = Some(None),
                        },
                        21 => memory.show((momo.x, momo.y)),
                        32 => room::OPEN.store(true, std::sync::atomic::Ordering::SeqCst),
                        25 => {
                            chat.show((momo.x, momo.y), height, false);
                            chat.send(if tasks::in_french(chat.last_said()) { "vérifie mon pc" } else { "check my pc" });
                        }
                        22 => {
                            let on = !brain::watching();
                            brain::set_watching(on);
                            chat.show((momo.x, momo.y), height, false);
                            chat.tell(if on {
                                "Okay! Every few minutes I'll peek at the window you work in and at new chat and mail notifications, and write down plans, dates and to-dos. Never passwords. All on this PC."
                            } else {
                                "Okay, I won't look at your screen or messages. You can still tell me what to remember."
                            });
                        }
                        1 => momo.command("wave", None),
                        2 => momo.command("jump", None),
                        3 => momo.command("dance", None),
                        4 => momo.command("sleep", None),
                        5 => {
                            chat.hide();
                            seek::play();
                        }
                        33 => want_look.push(outfit::Wish::Card),
                        34 => momo.tricks(&tricks::SHOW),
                        35 => {
                            friend::want(friend::Want::Here(true));
                            friend::want(friend::Want::Play(None));
                        }
                        36 => friend::want(friend::Want::Here(!friend::home())),
                        10 => momo.command("guitar", None),
                        11 => momo.command("glasses", None),
                        12 => momo.command("music", None),
                        13 => momo.command("eat", None),
                        14 => momo.command("coffee", None),
                        6 => about(&momo.soul),
                        7 => {
                            momo.soul.opens_folders = !momo.soul.opens_folders;
                            save_soul(&momo.soul);
                        }
                        15 => {
                            momo.soul.clothes = Some(!wearing);
                            save_soul(&momo.soul);
                        }
                        9 => break 'run,
                        _ => {}
                    }
                    }
                }
            }
            if let Some((_, p)) = down_at {
                if !momo.is_held() && ((cur.0 - p.0).abs() > 5.0 || (cur.1 - p.1).abs() > 5.0) {
                    momo.pick_up(&anims, p);
                }
                if momo.is_held() {
                    momo.drag(&anims, cur);
                }
            }

            while let Ok(ev) = events.try_recv() {
                match ev.event.as_str() {
                    "quit" => break 'run,
                    "clothes" => {
                        momo.soul.clothes = ev.on;
                        save_soul(&momo.soul);
                    }
                    // a game in full screen: get out of the way completely until it ends
                    "game_start" => {
                        game_on = true;
                    }
                    "notify" if Instant::now() < quiet_until => {}
                    "game_over" => {
                        game_on = false;
                    }
                    _ if gaming => {}
                    // a line for his chat from another app: the bubble opens (keyboard left alone)
                    // the shortcut, from anywhere: here he is. Kept down: you talk, he listens.
                    "call" => {
                        if chat.open && GetForegroundWindow() == chat.hwnd {
                            chat.hide();
                            momo.command("chat_end", None);
                        } else {
                            let there = work_area_at(cur.0, cur.1);
                            if there != wa {
                                momo.come(cur.0.clamp(there.left as f32 + maxdim, there.right as f32 - maxdim), there.bottom as f32 - height * 2.5);
                            }
                            chat.show((momo.x, momo.y), height, true);
                            called = Some(Instant::now());
                            spoke = None;
                        }
                    }
                    "snip" => want_snip = Some((Instant::now(), None)),
                    // Desktop Hub's look at the PC, every minute: is there something to say?
                    "pc" => {
                        let calm = !chat.open && !chat.waiting && !s.video && s.typing < 0.3 && away::secs() < 90.0 && errand.is_none() && held.is_none() && study.is_none() && letter.is_none() && !momo.is_held() && !tasks::waiting() && !helps::waiting();
                        if let Some(t) = calm.then(|| care::news(care::load(), tasks::in_french(chat.last_said()))).flatten() {
                            chat.show((momo.x, momo.y), height, false);
                            chat.reply(&t);
                            spoke = Some(Instant::now());
                            if let Some(s) = fx::scene("check").filter(|s| momo.play(s.steps)) {
                                fx.play(s);
                            }
                            if brain::store().talk {
                                voice::say(aloud(&t));
                            }
                        }
                    }
                    // you asked him in Desktop Hub's Code window: he looks at your program with you
                    "code" => momo.command("think", None),
                    "closed" => swept = Some(care::closed(&ev)),
                    "scene" => {
                        if let Some(s) = ev.text.as_deref().and_then(fx::scene) {
                            if momo.play(s.steps) {
                                fx.play(s);
                            }
                        }
                    }
                    "notify" if !chat.open && !momo.asleep() && fx::scene("mail").is_some_and(|s| momo.play(s.steps)) => fx.play(fx::scene("mail").unwrap()),
                    // something was downloaded: he catches it
                    "download_done" => {
                        let (tx, rx) = mpsc::channel();
                        let size = (height * 0.42) as u32;
                        std::thread::spawn(move || {
                            let got = life::newest_download().and_then(|p| Some((errand::icon(&p, size)?, p.file_name()?.to_string_lossy().into_owned())));
                            let _ = tx.send(got);
                        });
                        falling = Some(rx);
                    }
                    "say" => {
                        if let Some(t) = ev.text.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
                            chat.show((momo.x, momo.y), height, false);
                            chat.send(t);
                            momo.command(if chat.waiting { "think" } else { "chat" }, None);
                        }
                    }
                    "memory" => memory.show((momo.x, momo.y)),
                    "room" => room::OPEN.store(true, std::sync::atomic::Ordering::SeqCst),
                    // from Desktop Hub's island: answered in the island, the bubble stays shut
                    "ask" => {
                        if let Some(t) = ev.text.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
                            chat.ask_quiet(t);
                            momo.command("think", None);
                        }
                    }
                    "note" => {
                        if let Some(t) = ev.text.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
                            brain::quick_note(t.to_string());
                            momo.command("think", None);
                        }
                    }
                    _ => momo.command(&ev.event, ev.x),
                }
            }
            // A game of yours: he is away until it ends. One he plays himself is no reason to hide: only while a
            // game is in front of you (Desktop Hub counts it as on until it closes, behind your windows too).
            if game_on && game_seen.elapsed() > Duration::from_millis(400) {
                game_seen = Instant::now();
                his_game |= broforce::plays() || ninja::plays();
                let f = GetForegroundWindow();
                ahead = if his_game && eyes::fullscreen(f) && !IsZoomed(f).as_bool() {
                    let exe = pc::exe(f).to_lowercase();
                    (!matches!(&*exe, "" | "desktop-hub" | "momo-pet" | "explorer"), exe == "broforce_beta")
                } else {
                    (false, false)
                };
            }
            his_game &= game_on;
            let away_now = game_on && (!his_game || ahead.0);
            if away_now != gaming {
                gaming = away_now;
                if gaming {
                    if let Some((e, _)) = &mut errand {
                        e.hurry(); // (your files don't wait for the game to end)
                    }
                    chat.vanish();
                    // (from here on nothing moves until the game ends: whatever still shows would stay there)
                    if momo.is_held() {
                        momo.release();
                    }
                    friend.leave(&mut momo);
                    if let Some(mut g) = game.take() {
                        g.end(&mut momo); // (and the camera with it)
                    }
                    next_game = None;
                    doodle = None;
                    want_doodle = None;
                    fx.clear();
                    let _ = ShowWindow(hwnd, SW_HIDE);
                } else {
                    let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                    momo.command("game_over", None);
                }
            }
            if let Some(t) = swept.take_if(|_| !chat.waiting) {
                chat.show((momo.x, momo.y), height, false);
                chat.tell_kept(&t);
                spoke = Some(Instant::now());
                if let Some(s) = fx::scene("sweep").filter(|s| momo.play(s.steps)) {
                    fx.play(s);
                }
            }
            if let Some(t) = chat.picked() {
                chat.send(&t);
                spoke = spoke.map(|_| Instant::now());
            }
            if let Some(t0) = called {
                let down = |k: VIRTUAL_KEY| GetAsyncKeyState(k.0 as i32) < 0;
                let held = down(VK_CONTROL) && (down(VK_MENU) || down(VK_SHIFT));
                if held && t0.elapsed() > Duration::from_millis(400) {
                    chat.hold(true);
                }
                if !held || t0.elapsed() > Duration::from_secs(60) {
                    chat.hold(false);
                    called = None;
                    momo.command("chat", None);
                }
            }
            if spoke.is_some_and(|t| t.elapsed() > Duration::from_secs(60)) {
                spoke = None;
                if chat.open && !chat.waiting && GetForegroundWindow() != chat.hwnd {
                    care::forget();
                    chat.hide();
                }
            }
            // he changes clothes: when you choose, and on the day the holidays start or end
            if momo.soul.clothes.is_some_and(|c| c != wearing) || clothes_at.elapsed() > Duration::from_secs(60) {
                clothes_at = Instant::now();
                let want = dressed(&momo.soul);
                if want != wearing {
                    wearing = want;
                    momo.command("happy", None);
                }
            }
            brain::IDLE_SECS.store(away::secs() as u32, std::sync::atomic::Ordering::Relaxed);
            brain::BUSY.store(gaming || s.video, std::sync::atomic::Ordering::Relaxed);
            brain::GAME.store(gaming, std::sync::atomic::Ordering::Relaxed);
            // the app you are in and its title (switched off: not even that)
            if looked.elapsed() > Duration::from_secs(5) {
                looked = Instant::now();
                let f = GetForegroundWindow();
                let class = class_of(f);
                let ours = class.starts_with("Momo") || class.starts_with("DesktopHub") || matches!(&*class, "Progman" | "WorkerW" | "Shell_TrayWnd" | "");
                if !ours && brain::store().curious {
                    curious::look(&pc::exe(f), &title_of(f), gaming && eyes::fullscreen(f), away::secs());
                }
            }
            // his errand: the next bit of it, and what he says when it's done
            if let Some((e, island)) = &mut errand {
                if let Some(o) = e.tick(&mut momo, &mut fx, wa, height) {
                    chat.tell_kept(&o.text);
                    if *island {
                        quiet_until = Instant::now() + Duration::from_secs(3);
                        ws::island("Momo", &short_line(&o.text), "momo");
                    } else if !gaming {
                        chat.show((momo.x, momo.y), height, false);
                    }
                    if brain::store().talk && !gaming {
                        voice::say(o.text.trim_start_matches('\u{2713}').trim());
                    }
                }
                // the bubble would hide what he carries: away with it until he's done
                if e.sets_off() && chat.open {
                    chat.hide();
                }
                if let Some(p) = e.progress() {
                    chat.progress(&format!("{} %", (p * 100.0) as u32));
                }
                if e.over() {
                    chat.progress("");
                    errand = None;
                    life.rest();
                }
            }
            if let Some((_, t)) = test.take_if(|t| t.0.elapsed() > Duration::from_secs(4)) {
                match t.strip_prefix("drop:") {
                    // (without a click in the bubble the keyboard stays where it is)
                    _ if t.starts_with("letter:") => want_letter = letter::asked(&t[7..]).map(|w| (w, false)),
                    _ if t.starts_with("offer:") => want_letter = letter::asked(&t[6..]).map(|w| (w, true)),
                    Some(p) => give = Some((p.split('|').map(PathBuf::from).collect(), None)),
                    // (as you do it: with the bubble open, and the keyboard in it)
                    // (he asks about "exe|title", as if you had been at it for a while)
                    None if t.starts_with("doing:") => {
                        if let Some(q) = t[6..].split_once('|').and_then(|(e, n)| curious::pretend(e, n, false)) {
                            chat.show((momo.x, momo.y), height, false);
                            chat.reply(&q);
                            momo.command("remind", None);
                        }
                    }
                    None if t.starts_with("show:") => {
                        chat.show((momo.x, momo.y), height, false);
                        chat.send(&t[5..]);
                    }
                    None => chat.send(&t),
                }
            }
            // a file dropped on him, and what he does with it
            let mut given = None;
            for d in paws::drops() {
                match d {
                    paws::Dropped::Over if errand.is_none() && held.is_none() => {
                        let _ = momo.play(&[("surprised", 0.0), ("look_around", 4.0)]);
                    }
                    paws::Dropped::Files(v) => given = Some((v, None)),
                    _ => {}
                }
            }
            given = give.take().or(given);
            macro_rules! here {
                () => {
                    paws::Here { momo: &mut momo, fx: &mut fx, spot, height, fr: tasks::in_french(chat.last_said()) }
                };
            }
            if let Some((v, c)) = given {
                if errand.is_some() || momo.is_held() {
                    chat.show((momo.x, momo.y), height, false);
                    chat.tell(if tasks::in_french(chat.last_said()) { "Un instant, j'ai les pattes pleines ! Redonne-le-moi quand j'ai fini." } else { "One moment, my paws are full! Give it to me again when I'm done." });
                } else {
                    if let Some(p) = &mut held {
                        p.close(&mut momo);
                    }
                    if chat.open {
                        chat.hide();
                    }
                    held = Some(paws::Paws::new(v, c, &mut here!()));
                }
            }
            // a piece of the screen for him
            if let Some((t0, _)) = &want_snip {
                if gaming || snipping.is_some() {
                    want_snip = None;
                } else if errand.is_some() || momo.is_held() {
                    want_snip = None;
                    chat.show((momo.x, momo.y), height, false);
                    chat.tell(if tasks::in_french(chat.last_said()) { "Un instant, j'ai les pattes pleines !" } else { "One moment, my paws are full!" });
                } else if t0.elapsed() > Duration::from_millis(450) {
                    // (his menu and his bubble have faded away by now)
                    let c = want_snip.take().and_then(|w| w.1);
                    if let Some(mut p) = held.take() {
                        p.close(&mut momo);
                    }
                    if let Some(l) = &mut letter {
                        l.close(&mut here!());
                    }
                    chat.vanish();
                    snipping = snip::Snip::new(tasks::in_french(chat.last_said())).map(|s| (s, c));
                } else if chat.open && t0.elapsed() > Duration::from_millis(200) {
                    chat.hide();
                }
            }
            if let Some((s, c)) = &mut snipping {
                let (w, t) = (height * 0.45, height * 1.1);
                let body = RECT { left: (momo.x - w) as i32, top: (momo.y - t) as i32, right: (momo.x + w) as i32, bottom: momo.y as i32 };
                match s.tick(hwnd, body) {
                    _ if gaming => snipping = None,
                    Some(snip::End::Took(p, at)) => {
                        held = Some(paws::Paws::snipped(p, at, *c, &mut here!()));
                        snipping = None;
                    }
                    Some(snip::End::Never) => snipping = None,
                    None => {}
                }
            }
            // (nobody holds a snip: none stays behind, also one that was written late)
            if held.is_none() && snipping.is_none() && tidied.elapsed() > Duration::from_secs(5) {
                tidied = Instant::now();
                snip::clean();
            }
            if let Some(t) = pins.tick(gaming, tasks::in_french(chat.last_said())) {
                chat.show((momo.x, momo.y), height, false);
                chat.tell(&t);
            }
            if let Some(p) = &mut held {
                if let Some((p, at)) = p.pin.take() {
                    pins.add(&p, at);
                }
                if gaming {
                    p.close(&mut momo);
                } else if let Some(t) = p.tick(&mut here!()) {
                    chat.show((momo.x, momo.y), height, false);
                    chat.tell(&t);
                }
                // (pinned only now: first it goes up, then the file goes)
                if p.over() && p.pin.is_none() {
                    held = None;
                    snip::clean();
                }
            }
            // the text you are writing or reading
            let front = GetForegroundWindow();
            // (Desktop Hub's own windows are where you call him from)
            if front.0 as isize != in_front && front != chat.hwnd && front != hwnd && !front.0.is_null() && !matches!(class_of(front).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd") && !class_of(front).starts_with("DesktopHub") {
                in_front = front.0 as isize;
            }
            if wrote.0 != front.0 as isize {
                wrote = (front.0 as isize, 0.0, now);
            }
            if s.typing > 0.5 {
                wrote.1 += dt;
                wrote.2 = now;
            }
            // (he only knows that you type, not what)
            if wrote.1 > 25.0 && wrote.2.elapsed() > Duration::from_secs(5) && now > offer_at {
                wrote.1 = 0.0;
                let calm = !chat.open && errand.is_none() && held.is_none() && study.is_none() && letter.is_none() && !gaming && !s.video && !tasks::waiting() && !care::waiting() && !eyes::fullscreen(front);
                if calm && s.typing_in == Some(front.0 as isize) && brain::store().helps && writer::ready() && senses::writes(front) {
                    want_letter = Some((letter::Want::Better(writer::Way::Fix), true));
                }
            }
            if let Some((w, offer)) = want_letter.take_if(|_| errand.is_none() && held.is_none() && !momo.is_held() && !chat.waiting) {
                if let Some(l) = &mut letter {
                    l.close(&mut here!());
                }
                chat.hide();
                offer_at = now + Duration::from_secs(1800);
                let named = letter::ELSEWHERE.swap(0, std::sync::atomic::Ordering::SeqCst);
                letter = Some(letter::Letter::new(w, if named != 0 { named } else { in_front }, offer, &mut here!()));
            }
            if let Some(l) = &mut letter {
                if gaming || errand.is_some() || held.is_some() || l.offering() && s.typing > 0.8 {
                    l.close(&mut here!());
                } else {
                    l.tick(&mut here!());
                }
                if l.over() {
                    if l.refused {
                        offer_at = now + Duration::from_secs(4 * 3600);
                    }
                    letter = None;
                }
            }
            // his training room (not over a game: it would take from it; his own Broforce is what it shows)
            let hides = gaming && !(broforce::trains() && ahead.1);
            if room_again && !hides {
                room_again = false;
                room::OPEN.store(broforce::trains(), std::sync::atomic::Ordering::SeqCst);
            }
            if !chat.waiting && room::OPEN.swap(false, std::sync::atomic::Ordering::SeqCst) && training.is_none() && (!gaming || broforce::trains()) {
                chat.hide();
                training = room::Room::new((momo.x, momo.y - height * 1.32), tasks::in_french(chat.last_said()));
            }
            if let Some(r) = &mut training {
                if hides && !r.over() {
                    // (back after the game, when he still trains)
                    room_again = broforce::trains();
                    r.close();
                }
                r.tick();
                if r.over() {
                    training = None;
                }
            }
            // his looks: what you asked for, and the card
            for w in std::mem::take(&mut want_look) {
                let o = &mut momo.soul.outfit;
                match w {
                    outfit::Wish::Card if wardrobe.is_none() => {
                        chat.hide();
                        wardrobe = wardrobe::Wardrobe::new((momo.x, momo.y - height * 1.32), o, tasks::in_french(chat.last_said()));
                    }
                    outfit::Wish::Card => {}
                    outfit::Wish::Set(slot, i) => *o.slot(slot) = i,
                    outfit::Wish::Surprise => o.surprise(|| fx.rand()),
                    outfit::Wish::Plain => *o = outfit::Outfit::default(),
                }
                if w != outfit::Wish::Card {
                    momo.tricks(&["tada"]);
                }
            }
            if let Some(c) = &mut wardrobe {
                if gaming {
                    c.close();
                }
                c.tick(&mut momo.soul.outfit, || fx.rand());
                if c.over() {
                    wardrobe = None;
                }
            }
            if worn != momo.soul.outfit {
                worn = momo.soul.outfit;
                actor.wear(worn);
                save_soul(&momo.soul);
            }
            // study mode: he sits on his clock and keeps an eye on what you open
            if let Some(m) = want_study.take_if(|_| errand.is_none() && held.is_none() && !momo.is_held() && !chat.waiting) {
                if let Some(s) = &mut study {
                    s.stop(&mut here!());
                }
                chat.hide();
                study = Some(study::Study::new(m, &mut here!()));
            }
            if let Some(s) = &mut study {
                let free = errand.is_none() && held.is_none() && letter.is_none();
                if let Some(t) = s.tick(&mut here!(), gaming, free) {
                    if gaming {
                        ws::island("Momo", &t, "momo");
                    } else {
                        chat.show((momo.x, momo.y), height, false);
                        chat.tell(&t);
                        spoke = Some(Instant::now() - Duration::from_secs(52));
                    }
                }
                if s.rang() {
                    quiet_until = Instant::now() + Duration::from_secs(3);
                    ws::island("Momo", if tasks::in_french(chat.last_said()) { "C'est fini, bravo !" } else { "Time's up, well done!" }, "bell");
                    let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK);
                }
                if s.over() {
                    study = None;
                }
            }
            // a timer runs out (also over a game: then only the island says so)
            deeds::alarm_ends(away::secs());
            if let Some(t) = deeds::rings() {
                quiet_until = Instant::now() + Duration::from_secs(3);
                ws::island("Momo", &t, "bell");
                let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK);
                if !gaming {
                    chat.show((momo.x, momo.y), height, false);
                    care::drop_questions();
                    chat.tell(&format!("\u{23F0} {t}"));
                    let s = fx::scene("ring").unwrap();
                    if momo.play(s.steps) {
                        fx.play(s);
                    }
                    if brain::store().talk {
                        voice::say(&t);
                    }
                }
            }
            if gaming {
                std::thread::sleep(Duration::from_millis(100));
                last = Instant::now();
                continue;
            }

            // the assistant: answers, notes he took, reminders that are due
            while let Ok(said) = said.try_recv() {
                match said {
                    brain::Said::Reply(t, false) => {
                        if std::mem::take(&mut smile) {
                            chat.show((momo.x, momo.y), height, false);
                        }
                        chat.reply(&t);
                        if !speak(&mut momo, &chat, &t) {
                            momo.command(if chat.open { "answer" } else { "happy" }, Some(mouth::secs(&t)));
                        }
                        memory.refresh();
                    }
                    brain::Said::Reply(t, true) => {
                        chat.reply_quiet(&t);
                        quiet_until = Instant::now() + Duration::from_secs(3);
                        ws::island("Momo", &short(&t), "momo");
                        if !speak(&mut momo, &chat, &short(&t)) {
                            momo.command(if chat.open { "answer" } else { "chat_end" }, Some(mouth::secs(&t)));
                        }
                        memory.refresh();
                    }
                    brain::Said::Study(study::Ask::Stop) => {
                        if let Some(s) = &mut study {
                            s.stop(&mut paws::Here { momo: &mut momo, fx: &mut fx, spot, height, fr: tasks::in_french(chat.last_said()) });
                        }
                    }
                    brain::Said::Study(study::Ask::Start(m)) => want_study = Some(m),
                    // (his clock sees to it)
                    brain::Said::Study(study::Ask::Break) => {}
                    brain::Said::Letter(w) => want_letter = Some((w, false)),
                    brain::Said::Snip(c) => want_snip = Some((Instant::now(), c)),
                    brain::Said::Paws(files, c) => give = Some((files, Some(c))),
                    brain::Said::Job(job, island) => {
                        if let Some(mut p) = held.take() {
                            p.close(&mut momo);
                        }
                        if let Some((mut e, _)) = errand.take() {
                            e.close();
                        }
                        fx.stop();
                        errand = Some((errand::Errand::new(job, (height * 0.42) as u32), island));
                    }
                    brain::Said::Look(w) => want_look.extend(w),
                    brain::Said::Tricks(v) => momo.tricks(&v),
                    brain::Said::Scene("hide") => {
                        chat.hide();
                        momo.command("hide", None);
                    }
                    brain::Said::Scene(name) if name.starts_with("draw_") => {
                        if let Some(s) = fx::scene("doodle").filter(|s| momo.play(s.steps)) {
                            fx.play(s);
                        }
                        let pick = flight::SHAPES.iter().find(|s| name.ends_with(**s)).copied();
                        want_doodle = Some(pick.unwrap_or(flight::SHAPES[(fx.rand() * 4.99) as usize]));
                    }
                    brain::Said::Scene(name) => {
                        if let Some(s) = fx::scene(name).filter(|s| momo.play(s.steps)) {
                            fx.play(s);
                            if name == "sulk" {
                                fx.sign("Hmph!", 4.0);
                            }
                            if name == "launch" {
                                fx.throw("rocket", (momo.x, momo.y - height * 0.4), (momo.x, wa.top as f32 - 60.0), 1.5, 0.0, false, &["star", "spark"]);
                            }
                        }
                    }
                    brain::Said::Smile => {
                        chat.hide();
                        if let Some(s) = fx::scene("cheese").filter(|s| momo.play(s.steps)) {
                            fx.play(s);
                        }
                        smile = true;
                    }
                    brain::Said::Island(title, body, icon) => {
                        quiet_until = Instant::now() + Duration::from_secs(3);
                        ws::island(&title, &body, &icon);
                        momo.command("happy", None);
                    }
                    brain::Said::Noted(n) => {
                        let when = n.due.as_deref().map(|d| format!(" \u{2014} {}", notes::nice(d))).unwrap_or_default();
                        memory.refresh();
                        quiet_until = Instant::now() + Duration::from_secs(3);
                        ws::island("Momo noted", &format!("{}{when}", n.text), if n.kind == "event" { "calendar" } else { "note" });
                        momo.command("noted", None);
                        if chat.open {
                            care::drop_questions();
                            chat.tell(&if tasks::in_french(chat.last_said()) { format!("J'ai noté, de {} : {}{when}", n.source, n.text) } else { format!("I noted from {}: {}{when}", n.source, n.text) });
                        }
                    }
                }
            }
            if last_due.elapsed() > Duration::from_secs(5) {
                last_due = Instant::now();
                let due = brain::store().due();
                for (early, n) in due {
                    if talk::UP.contains(&&*n.text) {
                        deeds::alarm();
                    }
                    let line = match (early, tasks::in_french(chat.last_said())) {
                        (true, false) => format!("In 15 minutes: {}", n.text),
                        (false, false) => format!("Reminder: {}", n.text),
                        (true, true) => format!("Dans 15 minutes : {}", n.text),
                        (false, true) => format!("Rappel : {}", n.text),
                    };
                    quiet_until = Instant::now() + Duration::from_secs(3);
                    ws::island(if early { "Coming up" } else { "Momo reminds you" }, &n.text, if n.kind == "event" { "calendar" } else { "bell" });
                    chat.show((momo.x, momo.y), height, false);
                    care::drop_questions();
                    chat.tell(&format!("\u{23F0} {line}"));
                    momo.command("remind", None);
                    if brain::store().talk {
                        voice::say(&line);
                    }
                }
            }
            // ideas of his own about your day: only when it's calm
            if helped.elapsed() > Duration::from_secs(20) {
                helped = Instant::now();
                chatter::feel(away::secs());
                // his own games: a new goal reached is worth a cup
                let g = ninja::trained().goals;
                if std::mem::replace(&mut goals, g) < g && momo.idle() {
                    momo.tricks(&["trophy"]);
                }
                let load = !s.video && !brain::BUSY.load(std::sync::atomic::Ordering::Relaxed);
                let alone = brain::store().alone == Some(true);
                if ninja::by_himself(alone, load) && momo.idle() {
                    momo.tricks(&["gamepad"]);
                    fx.sign("Mini Ninjas!", 4.0);
                }
                let calm = game.is_none() && next_game.is_none() && wardrobe.is_none() && training.is_none() && !chat.open && !chat.waiting && !s.video && s.typing < 0.3 && away::secs() < 60.0 && errand.is_none() && held.is_none() && study.is_none() && letter.is_none() && !momo.is_held() && !tasks::waiting() && !care::waiting() && !eyes::fullscreen(GetForegroundWindow());
                let fr = tasks::in_french(chat.last_said());
                if let Some(t) = calm.then(|| helps::news(fr).or_else(|| will::news(fr)).or_else(|| school::news(fr)).or_else(|| curious::news(fr))).flatten() {
                    chat.show((momo.x, momo.y), height, false);
                    chat.reply(&t);
                    spoke = Some(Instant::now());
                    momo.command(if helps::waiting() || curious::waiting() { "remind" } else { "wave" }, None);
                    if brain::store().talk {
                        voice::say(aloud(&t));
                    }
                } else if let Some(t) = calm.then(|| chatter::news(fr, fx.rand())).flatten() {
                    chat.show((momo.x, momo.y), height, false);
                    chat.reply(&t);
                    spoke = Some(Instant::now());
                    momo.tricks(chatter::moves());
                    if brain::store().talk {
                        voice::say(aloud(&t));
                    }
                }
            }
            // stroked: little stars around his head
            if momo.soul.pets != petted {
                petted = momo.soul.pets;
                banter::set_soul(&momo.soul);
                banter::feels("happy");
                fx.burst(&["spark", "star", "heart"], spot.head, 7);
            }
            if chat.follow((momo.x, momo.y), height) {
                spoke = None;
                momo.command("chat_end", None);
            }
            // what he heard while you held the mic button
            while let Ok(h) = heard.try_recv() {
                chat.ready();
                match h {
                    voice::Heard::Text(t) => {
                        chat.send(&t);
                        if chat.waiting {
                            momo.command("think", None);
                        }
                    }
                    voice::Heard::Nothing => chat.tell(if tasks::in_french(chat.last_said()) { "Je n'ai pas bien entendu. Garde le micro appuyé pendant que tu parles, puis relâche." } else { "I didn't catch that. Hold the mic while you talk, and let go when you're done." }),
                    voice::Heard::Problem(p) => chat.tell(&p),
                }
            }
            if memory::CLEAR_CHAT.swap(false, std::sync::atomic::Ordering::Relaxed) {
                chat.clear_history();
            }

            beats += world.beat as u32;
            // his own voice has come, or not
            if let Some(r) = natural::came() {
                chat.show((momo.x, momo.y), height, false);
                match r {
                    Ok(()) => {
                        {
                            let mut st = brain::store();
                            (st.talk, st.natural) = (true, true);
                            st.save();
                        }
                        let t = "Hello! This is my own voice now. Do you like it?";
                        chat.tell(t);
                        speak(&mut momo, &chat, t);
                    }
                    Err(e) => chat.tell(match &*e {
                        "disk" => "There's no room on your disk for my voice.",
                        "offline" => "I couldn't get my voice: the internet didn't answer. Choose it again and I'll go on where I stopped.",
                        _ => "My new voice doesn't work on this PC, so I'm keeping the Windows one.",
                    }),
                }
            }
            // what his mouth says now: the voice knows, or else the words in his pill
            saying = if voice::SPEAKING.load(std::sync::atomic::Ordering::Relaxed) { Some(voice::mouth()) } else if brain::store().talk { None } else { chat.says() };
            (momo.scale, momo.say) = (worn.scale(), saying);
            momo.update(&anims, &world, dt);

            // hide and seek, peekaboo, a look at you
            if let Some(w) = seek::wanted() {
                next_game = None;
                if let Some(mut g) = game.take() {
                    g.end(&mut momo);
                }
                if w != seek::Want::Stop {
                    next_game = Some((w, now));
                }
            }
            let free = errand.is_none() && held.is_none() && letter.is_none() && study.is_none() && !gaming;
            if let Some((w, _)) = next_game.take_if(|n| free && !momo.is_held() && momo.on_ground() && (n.1.elapsed() > Duration::from_secs(3) || !chat.open)) {
                fx.stop();
                chat.hide();
                game = seek::Game::new(w, tasks::in_french(chat.last_said()), &mut momo);
                if game.as_ref().is_some_and(|g| g.looks()) {
                    quiet_until = Instant::now() + Duration::from_secs(3);
                    ws::island("Momo", if tasks::in_french(chat.last_said()) { "Caméra allumée pendant le jeu" } else { "Camera on while we play" }, "momo");
                }
            }
            if let Some(g) = &mut game {
                let o = g.tick(&mut momo, &mut fx, &world, dt, zoom_k);
                if let Some(t) = &o.say {
                    chat.show((momo.x, momo.y), height, false);
                    chat.reply(t);
                    speak(&mut momo, &chat, t);
                    spoke = Some(Instant::now());
                }
                if o.over || !free {
                    g.end(&mut momo);
                    game = None;
                    save_soul(&momo.soul);
                }
            }

            // his friend, and what they do together
            let mood = friend::Mood {
                may: free && game.is_none() && next_game.is_none() && !chat.open && !momo.is_held() && opening.is_none() && opened.is_none() && give.is_none() && !fx.playing(),
                calm: world.typing < 0.3 && !world.video,
                learning: school::at_it(),
                fr: tasks::in_french(chat.last_said()),
            };
            friend.tick(&anims, &world, &mut momo, &mut fx, &mood, wearing, gaming, dt);

            // what goes on in the computer, and ideas of his own
            if game.is_none() && errand.is_none() && held.is_none() && letter.is_none() && study.as_ref().is_none_or(|s| !s.running()) {
                fx.hold = None;
                fx.spray = None;
                if let Some(h) = life.news() {
                    let s = fx::scene(h.scene).unwrap();
                    // (asleep he only wakes for what matters)
                    let matters = !matches!(h.scene, "copied" | "hour" | "hot");
                    if (matters || !momo.asleep() && !chat.open && !fx.playing()) && !world.video && momo.play(s.steps) {
                        fx.play(s);
                        if let Some(t) = &h.sign {
                            fx.sign(t, 4.0);
                        }
                    }
                }
                let quiet = !chat.open && !world.video && world.typing < 0.5 && !fx.playing();
                if quiet && momo.idle() {
                    let t = GetLocalTime();
                    let r = fx.rand();
                    if let Some(s) = life.whim(r, world.night, matches!(t.wMonth, 12 | 1)).and_then(fx::scene) {
                        if momo.play(s.steps) {
                            if debug {
                                eprintln!("[momo] scene {}", s.name);
                            }
                            fx.play(s);
                            // (by himself only on the empty desktop, never over your work)
                            if s.name == "doodle" && matches!(class_of(GetForegroundWindow()).as_str(), "Progman" | "WorkerW") {
                                want_doodle = Some(flight::SHAPES[(fx.rand() * 4.99) as usize]);
                            }
                        }
                    }
                }
            }
            if let Some(got) = falling.as_ref().and_then(|f| f.try_recv().ok()) {
                falling = None;
                match (got, fx::scene("caught")) {
                    (Some((icon, name)), Some(s)) if momo.play(s.steps) => {
                        fx.play(s);
                        fx.sign(&name, 5.0);
                        fx.fly(icon, (momo.x + height, wa.top as f32 - 60.0), (momo.x, momo.y - height * 0.5), 0.9, 0.0, true, fx::CONFETTI);
                    }
                    _ => momo.command("download_done", None),
                }
            }
            if let Some(t) = deeds::countdown() {
                fx.sign(&t, 0.3);
            }
            if momo.is_held() {
                fx.stop();
            }
            fx.tick(dt, &spot, momo.running(), momo.landed, momo.in_scene());
            if debug && (last_log.elapsed() > Duration::from_secs(1) || world.message.is_some() || world.sent || world.fg_changed || world.music_app.is_some()) {
                last_log = Instant::now();
                let kinds: Vec<String> = world
                    .ledges
                    .iter()
                    .map(|l| format!("{:?} y{:.0} x{:.0}-{:.0} bot{:.0} walls{:?}/{:?}", l.kind, l.y, l.x0, l.x1, l.bottom, l.wall_l, l.wall_r))
                    .collect();
                eprintln!(
                    "[momo] spotify_opened={:?} ledges={} {:?} music={:.2} beats/s={} at={:?} video={} typing={:.1} caret={} perch={} sent={} msg={:?} fg_changed={} page={}\n        {}",
                    world.music_app,
                    world.ledges.len(),
                    kinds,
                    world.music,
                    std::mem::take(&mut beats),
                    world.music_at,
                    world.video,
                    world.typing,
                    world.caret.is_some(),
                    world.perching,
                    world.sent,
                    world.message,
                    world.fg_changed,
                    world.page_changed,
                    momo.status()
                );
            }

            // Momo wants a folder to hide in: open one, set it down low next to him
            if momo.take_open_request() && opening.is_none() && opened.is_none() {
                let place = ["shell:My Pictures", "shell:Desktop", "shell:Downloads"][(now.elapsed().subsec_nanos() as usize + cur.0 as usize) % 3];
                if std::process::Command::new("explorer.exe").arg(place).spawn().is_ok() {
                    opening = Some((now, GetForegroundWindow()));
                }
            }
            if let Some((t0, before)) = opening {
                let fg = GetForegroundWindow();
                if fg != before && fg != hwnd && class_of(fg) == "CabinetWClass" {
                    opening = None;
                    let _ = ShowWindow(fg, SW_RESTORE);
                    let wa = work_area_at(momo.x, momo.y.max(0.0));
                    let (fw, fh) = ((maxdim * 4.6) as i32, (maxdim * 1.9) as i32);
                    let side = if momo.x > ((wa.left + wa.right) / 2) as f32 { -1 } else { 1 };
                    let x = (momo.x as i32 + side * (maxdim as i32) - fw / 2).clamp(wa.left, wa.right - fw);
                    let y = wa.bottom - fh - (maxdim * 0.3) as i32;
                    let _ = SetWindowPos(fg, None, x, y, fw, fh, SWP_NOZORDER | SWP_NOACTIVATE);
                    placing = Some((now, fg, RECT { left: x, top: y, right: x + fw, bottom: y + fh }));
                    opened = Some((fg.0 as isize, title_of(fg)));
                    momo.hide_in(fg.0 as isize);
                } else if t0.elapsed() > Duration::from_secs(8) {
                    opening = None;
                }
            }
            if let Some((t0, h, r)) = placing {
                let mut now_r = RECT::default();
                let _ = GetWindowRect(h, &mut now_r);
                if (now_r.left - r.left).abs() > 20 || (now_r.top - r.top).abs() > 20 {
                    let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                }
                if t0.elapsed() > Duration::from_millis(1500) {
                    placing = None;
                }
            }
            if let Some(id) = momo.take_left_hide() {
                if let Some((oid, title)) = &opened {
                    if *oid == id {
                        // done with it: close it again, unless you started using it
                        let h = HWND(id as *mut _);
                        if IsWindow(Some(h)).as_bool() && title_of(h) == *title && (GetForegroundWindow() != h || away::secs() > 10.0) {
                            let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
                        }
                        opened = None;
                    }
                }
            }
            if let Some((oid, _)) = &opened {
                if !IsWindow(Some(HWND(*oid as *mut _))).as_bool() {
                    opened = None;
                }
            }

            if let Some(shape) = want_doodle.take() {
                let size = height * 1.5;
                let x = momo.x + if momo.x > (wa.left + wa.right) as f32 / 2.0 { -1.6 } else { 1.6 } * height;
                doodle = flight::Doodle::new(shape, (x, momo.y - height * 1.3), size, wa);
            }
            if let Some(d) = &mut doodle {
                d.draw();
            }
            doodle.take_if(|d| d.over());

            // draw
            let look = momo.look(&anims, &world);
            let a = &anims[look.anim];
            // how fast he really goes, in his own size
            let tall = tall * worn.scale();
            let px = tall / (figure::TOP - figure::FEET);
            let v = ((look.at.0 - was_at.0) / px / dt.max(0.004), (was_at.1 - look.at.1) / px / dt.max(0.004));
            was_at = look.at;
            let jumped = v.0.abs() > 160.0 || v.1.abs() > 160.0;
            let eyes = (look.at.0, look.at.1 - tall * 0.72);
            // a window you just opened or a new page: he looks that way
            let notice = (world.fg_changed || world.page_changed).then(|| world.fg.and_then(|id| world.ledges.iter().find(|g| g.id == id))).flatten().map(|g| (((g.x0 + g.x1) / 2.0 - eyes.0) / px, (eyes.1 - g.y) / px - 1.5));
            let mood = 0.5 * momo.soul.affection + 0.4 * world.music - if world.night { 0.7 } else { 0.0 };
            let doing = acting::Now {
                name: &a.name,
                t: look.t,
                secs: a.duration(),
                side: a.view == anim::View::Side,
                facing: momo.facing(),
                speed: if jumped { (0.0, 0.0) } else { v },
                // (or at you, while he looks through the camera)
                pointer: game.as_ref().and_then(|g| g.face()).map_or(((cur.0 - eyes.0) / px, (eyes.1 - cur.1) / px), |f| (f.0 * 3.0, f.1 * 2.0)),
                rested: world.user_idle,
                beat: world.beat && world.music > 0.3,
                talking: saying,
                landed: momo.landed,
                wall: look.wall,
                edge: look.edge.map(|e| figure::FEET + e / px),
                dressed: wearing,
                notice,
                mood,
                live: momo.live(),
            };
            actor.update(dt, &doing);
            fx.mood(&a.name, look.t, dt, &spot);
            // a new picture only when he visibly moved: 60 a second in your hand and in the air, 30 when
            // busy, 20 when calm, 12 asleep.
            // Between two, his window is only moved along.
            drawn += 1;
            let origin = ((momo.x - feet_in_canvas.0).round(), (momo.y - feet_in_canvas.1).round());
            let within = (look.at.0 - origin.0, look.at.1 - origin.1, look.rot, look.shadow);
            let lively = momo.is_held() || !momo.on_ground();
            let shift = (within.0 - was_in.0).abs().max((within.1 - was_in.1).abs()).max((within.2 - was_in.2).abs() * tall).max((within.3 - was_in.3).abs() * 20.0);
            let around = errand.is_some() || held.is_some() || fx.showing() || momo.below().is_some();
            let far = actor.far(px);
            let same = !(far > 0.6 || shift > 0.8 || around || drawn > 240);
            // (never more than 30 a second; his window goes along at 60)
            let gap = if lively {
                2
            } else if let Some(l) = momo.live().filter(|_| !momo.asleep()) {
                l.gap(far)
            } else if napping {
                3
            } else if momo.asleep() {
                5
            } else if momo.idle() && !fx.showing() || matches!(a.name.as_str(), "read" | "sit" | "think" | "laptop" | "yawn" | "dizzy") {
                3
            } else {
                2
            };
            if same || drawn < gap {
                let steps = momo.live().is_some_and(|l| l.steps()) && !lively;
                if origin != was_origin && !(steps && drawn < gap) {
                    was_origin = origin;
                    let _ = SetWindowPos(hwnd, None, origin.0 as i32, origin.1 as i32, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                }
                let spent = now.elapsed();
                if spent < frame {
                    std::thread::sleep(frame - spent);
                }
                continue;
            }
            (drawn, was_in, was_origin) = (0, within, origin);
            canvas.clear();
            let sw = 46.0 * (height / 150.0) * (0.5 + 0.5 * look.shadow);
            canvas.shadow(momo.x - origin.0, look.shadow_y - origin.1 - 2.0, sw, sw * 0.22, look.shadow * 0.9);
            actor.draw(&mut canvas, (look.at.0 - origin.0, look.at.1 - origin.1), tall, momo.is_held(), look.rot);
            if let Some((e, _)) = &errand {
                e.draw(&mut canvas, &look, a, origin, height);
            }
            if let Some(p) = &held {
                p.draw(&mut canvas, &look, a, origin, height);
            }
            // the top of his head, as it was just drawn
            spot = fx::Spot { feet: look.at, head: (actor.head.0 + origin.0, actor.head.1 + origin.1), side: momo.side(&look), body: height };
            if let Some(y) = momo.below() {
                canvas.cut(y - origin.1);
            } else if momo.behind().is_none() {
                fx.draw(&mut canvas, &spot, origin);
            }
            std::ptr::copy_nonoverlapping(canvas.px.as_ptr(), bits as *mut u32, cw * ch);
            let pos = POINT { x: origin.0.round() as i32, y: origin.1.round() as i32 };
            let size = SIZE { cx: cw as i32, cy: ch as i32 };
            let src = POINT::default();
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            let _ = UpdateLayeredWindow(hwnd, Some(screen), Some(&pos), Some(&size), Some(mem), Some(&src), COLORREF(0), Some(&blend), ULW_ALPHA);

            // hiding in a folder: slip in just behind that window. Otherwise stay above
            // everything, other always-on-top windows (the taskbar...) included.
            let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
            match momo.behind() {
                Some(id) if tucked_under != Some(id) || last_top.elapsed() > Duration::from_secs(1) => {
                    last_top = Instant::now();
                    if tucked_under.is_none() {
                        let _ = SetWindowPos(hwnd, Some(HWND_NOTOPMOST), 0, 0, 0, 0, flags);
                    }
                    tucked_under = Some(id);
                    let _ = SetWindowPos(hwnd, Some(HWND(id as *mut _)), 0, 0, 0, 0, flags);
                }
                None if tucked_under.is_some() || last_top.elapsed() > Duration::from_secs(2) => {
                    tucked_under = None;
                    last_top = Instant::now();
                    let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, flags);
                }
                _ => {}
            }
            if last_save.elapsed() > Duration::from_secs(60) {
                last_save = Instant::now();
                save_soul(&momo.soul);
            }

            let spent = now.elapsed();
            if spent < frame {
                std::thread::sleep(frame - spent);
            }
        }
        if let Some((mut e, _)) = errand.take() {
            e.leave();
        }
        snip::clean();
        save_soul(&momo.soul);
        friend.save();
        let _ = DestroyWindow(hwnd);
    }
}


