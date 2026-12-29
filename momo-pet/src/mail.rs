//! "Email Sam that I'm late": he writes it in your own Gmail, shows you, and sends it only after your yes.

use std::sync::atomic::Ordering;
use std::time::Duration;
use windows::core::{BOOL, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::hands::plain;
use crate::tasks::Heard;
use crate::whats::SAID;

const LETTERS: usize = 3000;

#[derive(Clone, Debug, PartialEq)]
pub struct Order {
    /// a name, or an address
    to: String,
    about: String,
    what: String,
}

/// What he waits for.
#[derive(Clone, Debug, PartialEq)]
pub enum Draft {
    /// their address?
    Address(Order),
    /// what shall he write? (to this address)
    What(Order, String),
    /// send that? (the address; how much he had said by then)
    Sure(Order, String, u64),
}

fn t(fr: bool, en: String, f: String) -> String {
    if fr { f } else { en }
}

// ---- what you said

/// "sam@x.com" in what you typed.
fn address(s: &str) -> Option<String> {
    s.split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '<' | '>' | '(' | ')' | '"' | ':')).map(|w| w.trim_matches(['.', '\'', '!', '?'])).find(|w| is_address(w)).map(str::to_lowercase)
}

fn is_address(w: &str) -> bool {
    let Some((a, b)) = w.split_once('@') else { return false };
    let fine = |s: &str, more: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || more.contains(c));
    fine(a, "._%+-") && fine(b, ".-") && b.contains('.') && !b.starts_with('.') && !b.contains("..") && b.rsplit('.').next().is_some_and(|e| e.len() >= 2 && e.chars().all(|c| c.is_ascii_alphabetic()))
}

/// Where this phrase (its words, however written) starts and ends in `s`.
fn at(s: &str, phrases: &[&str]) -> Option<(usize, usize)> {
    let mut w: Vec<(usize, usize, String)> = vec![];
    let mut from = None;
    for (i, c) in s.char_indices().chain([(s.len(), ' ')]) {
        match (c.is_whitespace(), from) {
            (false, None) => from = Some(i),
            (true, Some(a)) => {
                w.push((a, i, plain(&s[a..i]).trim().to_string()));
                from = None;
            }
            _ => {}
        }
    }
    (0..w.len()).find_map(|k| {
        phrases.iter().find_map(|p| {
            let p: Vec<&str> = p.split(' ').collect();
            (k + p.len() <= w.len() && p.iter().zip(&w[k..]).all(|(a, b)| *a == b.2)).then(|| (w[k].0, w[k + p.len() - 1].1))
        })
    })
}

/// "email Sam that I'm late", "send an email to sam@x.com about the meeting saying see you at 8",
/// "envoie un mail à Léa pour lui dire que ...".
pub fn read(text: &str) -> Option<Order> {
    let text = text.trim();
    let low = plain(text);
    let low = low.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut l = low.as_str();
    for p in ["hey ", "momo ", "ok ", "please ", "can you ", "could you ", "tu peux ", "peux tu ", "stp "].iter().cycle().take(18) {
        l = l.strip_prefix(p).unwrap_or(l);
    }
    const VERB: &[&str] = &[
        "send an email to", "send a mail to", "send an e mail to", "send email to", "send mail to", "write an email to", "write a mail to", "write an e mail to", "email to", "email", "e mail", "mail",
        "envoie un mail a", "envoie un email a", "envoie un e mail a", "envoyer un mail a", "envoyer un email a", "ecris un mail a", "ecris un email a", "ecrire un mail a", "envoie un courriel a", "ecris un courriel a",
    ];
    let verb = VERB.iter().find(|v| l.strip_prefix(**v).is_some_and(|r| r.starts_with(' ')))?;
    // (the same words in what you typed; "e-mail" is one of yours, two of his)
    let (_, end) = at(text, &[verb, &verb.replace("e mail", "email")]).or_else(|| {
        let i = text.to_lowercase().find("e-mail")? + 6;
        let rest = &text[i..];
        let to = at(rest, &["to", "a"]).filter(|x| rest[..x.0].trim().is_empty()).map_or(0, |x| x.1);
        Some((0, i + to))
    })?;
    let rest = text[end..].trim();
    // where the words for them start
    const SAY: &[&str] = &["saying that", "saying", "that says", "to say that", "to say", "to tell them that", "to tell him that", "to tell her that", "to tell them", "to tell him", "to tell her", "that", "disant que", "disant", "pour lui dire que", "pour lui dire", "pour dire que", "pour dire", "que"];
    const ABOUT: &[&str] = &["about", "with the subject", "with subject", "subject", "a propos de", "au sujet de", "avec le sujet", "sujet", "objet"];
    let colon = rest.char_indices().find(|(i, c)| *c == ':' && !rest[i + 1..].starts_with("//")).map(|(i, _)| (i, i + 1));
    let say = [at(rest, SAY), colon].into_iter().flatten().min_by_key(|x| x.0);
    // ("que" may be an apostrophe: "qu'il")
    let say = say.or_else(|| rest.find(" qu'").map(|i| (i, i + 4)));
    let head = say.map_or(rest, |x| &rest[..x.0]);
    let mut what = say.map_or("", |x| &rest[x.1..]).to_string();
    let (mut who, mut about) = match at(head, ABOUT) {
        Some((a, b)) => (head[..a].to_string(), head[b..].to_string()),
        None => (head.to_string(), String::new()),
    };
    if say.is_none() && about.is_empty() {
        // "email Sam I'm late": the first word is who
        if let Some((a, b)) = who.trim().split_once(char::is_whitespace) {
            let b = b.trim();
            // ("email Sam Smith": a name, not a message)
            let name = b.split_whitespace().count() <= 2 && b.split_whitespace().all(|w| w.chars().next().is_some_and(char::is_uppercase) && !w.contains(['\'', '\u{2019}'])) && b != "I";
            if a.ends_with(',') || !name {
                (what, who) = (b.to_string(), a.to_string());
            }
        }
    }
    let edge = |s: &str| s.trim_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ':' | ';' | '"' | '\u{ab}' | '\u{bb}' | '\u{201c}' | '\u{201d}')).to_string();
    let mut who = edge(&who);
    for my in ["my ", "My ", "mon ", "ma "] {
        who = who.strip_prefix(my).map(String::from).unwrap_or(who);
    }
    about = edge(&about);
    let n = who.split_whitespace().count();
    let first = plain(who.split_whitespace().next()?);
    let nobody = ["me", "it", "this", "that", "the", "a", "an", "app", "address", "is", "in", "on", "from", "box", "them", "him", "her", "us", "moi", "le", "la", "les", "client", "server", "file", "files", "photo", "photos", "again", "i", "and", "to"];
    if n > 4 || nobody.contains(&first.trim()) || (who.contains('@') && !is_address(&who)) {
        return None;
    }
    Some(Order { to: who, about, what: tidy(&what) })
}

/// A capital first, the lines as you made them, no quotes around it.
fn tidy(s: &str) -> String {
    let s: String = s.chars().filter(|c| !c.is_control() || *c == '\n').collect();
    let s = s.trim().trim_start_matches([':', ',', ' ']);
    let s = s.strip_prefix(['"', '\u{201c}', '\u{ab}']).and_then(|x| x.strip_suffix(['"', '\u{201d}', '\u{bb}'])).unwrap_or(s).trim();
    let mut c = s.chars();
    match c.next() {
        Some(f) if !s.starts_with("http") => f.to_uppercase().collect::<String>() + c.as_str(),
        _ => s.to_string(),
    }
}

/// The line above the mail: what you said it's about, or its first words.
fn subject(o: &Order) -> String {
    if !o.about.is_empty() {
        return tidy(&o.about);
    }
    let one = o.what.split(['\n', '.', '!', '?']).next().unwrap_or("").trim();
    let w: Vec<&str> = one.split_whitespace().collect();
    if w.len() <= 8 { one.to_string() } else { w[..8].join(" ") + "\u{2026}" }
}

// ---- whose address is that? (`%APPDATA%\MomoPet\people.json`: a name and its address, on this PC only)

fn book() -> Option<std::path::PathBuf> {
    let dir = std::env::var_os("MOMO_TEST_DIR").or_else(|| std::env::var_os("APPDATA"))?;
    Some(std::path::PathBuf::from(dir).join("MomoPet").join("people.json"))
}

fn people() -> std::collections::BTreeMap<String, String> {
    book().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn key(name: &str) -> String {
    plain(name).split_whitespace().collect::<Vec<_>>().join(" ")
}

fn keep(name: &str, address: Option<&str>) {
    let mut all = people();
    match address {
        Some(a) => all.insert(key(name), a.to_string()),
        None => all.remove(&key(name)),
    };
    if let (Some(p), Ok(s)) = (book(), serde_json::to_vec_pretty(&all)) {
        let _ = p.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(p, s);
    }
}

/// "Sam's email is sam@x.com", "l'adresse de Sam est ...": (name, address)
fn told(text: &str) -> Option<(String, String)> {
    let a = address(text)?;
    let low = plain(text);
    let w: Vec<&str> = low.split_whitespace().collect();
    if !w.iter().any(|x| matches!(*x, "is" | "est" | "s")) || !w.iter().any(|x| matches!(*x, "email" | "mail" | "address" | "adresse" | "courriel")) {
        return None;
    }
    let before = |s: &str, end: &str| s.split(end).next().map(str::trim).map(String::from);
    let name = if let Some(i) = text.find("'s ").or_else(|| text.find("\u{2019}s ")) {
        text[..i].to_string()
    } else if let Some((_, r)) = text.split_once(" de ").or_else(|| text.split_once(" of ")) {
        before(r, " est ").and_then(|r| before(&r, " is "))?
    } else {
        return None;
    };
    let name = name.trim().trim_start_matches("my ").trim_start_matches("My ").trim();
    (!name.is_empty() && name.split_whitespace().count() <= 4 && !name.contains('@')).then(|| (name.to_string(), a))
}

// ---- the talk about it

fn show(o: Order, address: String, fr: bool) -> Heard {
    if o.what.is_empty() {
        let q = t(fr, format!("What shall I write to {}?", o.to), format!("Qu'est-ce que j'\u{e9}cris \u{e0} {} ?", o.to));
        return crate::tasks::asks_to_mail(Draft::What(o, address), q, fr);
    }
    if o.what.chars().count() > LETTERS {
        return Heard::Say(t(fr, "That's too long for me: I only write short mails.".into(), "C'est trop long pour moi : je n'\u{e9}cris que de courts mails.".into()));
    }
    let whom = if is_address(&o.to) { address.clone() } else { format!("{} <{address}>", o.to) };
    let q = t(
        fr,
        format!("Mail to {whom}\nSubject: {}\n\u{201c}{}\u{201d}\nShall I send it from your Gmail? (yes / no)", subject(&o), o.what),
        format!("Mail \u{e0} {whom}\nObjet : {}\n\u{ab} {} \u{bb}\nJe l'envoie depuis ton Gmail ? (oui / non)", subject(&o), o.what),
    );
    let said = SAID.load(Ordering::SeqCst);
    crate::tasks::asks_to_mail(Draft::Sure(o, address, said), q, fr)
}

/// A mail to write, or somebody's address to remember. Nothing leaves yet.
pub fn asked(text: &str, fr: bool) -> Option<Heard> {
    if let Some((name, a)) = told(text) {
        keep(&name, Some(&a));
        return Some(Heard::Say(t(fr, format!("\u{2713} Noted: {name} is {a}. Say \"email {name} that\u{2026}\" when you like."), format!("\u{2713} Not\u{e9} : {name}, c'est {a}. Dis \u{ab} envoie un mail \u{e0} {name} pour dire que\u{2026} \u{bb} quand tu veux."))));
    }
    let o = read(text)?;
    if is_address(&o.to) {
        let a = o.to.to_lowercase();
        return Some(show(o, a, fr));
    }
    Some(match people().get(&key(&o.to)).cloned() {
        Some(a) => show(o, a, fr),
        None => {
            let q = t(fr, format!("What is {}'s email address? I'll remember it, on this PC only.", o.to), format!("Quelle est l'adresse mail de {} ? Je la retiens, sur ce PC seulement.", o.to));
            crate::tasks::asks_to_mail(Draft::Address(o), q, fr)
        }
    })
}

/// Your answer to his question. None: it was no answer (and the mail is dropped).
pub fn answered(d: Draft, text: &str, fr: bool) -> Option<Heard> {
    if crate::tasks::is_no(&key(text)) {
        return Some(Heard::Say(t(fr, "Okay, I sent nothing.".into(), "D'accord, je n'ai rien envoy\u{e9}.".into())));
    }
    match d {
        Draft::Address(o) => {
            let a = address(text)?;
            keep(&o.to, Some(&a));
            Some(show(o, a, fr))
        }
        Draft::What(o, a) => (!text.trim().is_empty() && read(text).is_none()).then(|| show(Order { what: tidy(text), ..o }, a, fr)),
        Draft::Sure(o, a, said) => {
            if !crate::tasks::is_yes(text) {
                return None;
            }
            // he said something else since: is the yes for this?
            if SAID.load(Ordering::SeqCst) > said + 1 {
                return Some(show(o, a, fr));
            }
            if std::env::var_os("MOMO_HOME").is_some() {
                return Some(Heard::Say(format!("(would mail {a} | {} | {})", subject(&o), o.what)));
            }
            Some(Heard::Say(send(&o, &a, fr)))
        }
    }
}

fn send(o: &Order, a: &str, fr: bool) -> String {
    let (su, body, to) = (subject(o), o.what.clone(), a.to_string());
    // (another app's window may keep him waiting: a thread of its own)
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(unsafe { in_gmail(&to, &su, &body, true) });
    });
    let whom = &o.to;
    match rx.recv_timeout(Duration::from_secs(75)).unwrap_or(End::Unsure) {
        End::Sent => t(fr, format!("\u{2713} Mail sent to {whom}."), format!("\u{2713} Mail envoy\u{e9} \u{e0} {whom}.")),
        End::Browser => t(fr, "I can only do that when your browser is Brave, Chrome or Edge. I sent nothing.".into(), "Je ne sais le faire que si ton navigateur est Brave, Chrome ou Edge. Je n'ai rien envoy\u{e9}.".into()),
        End::Yours => t(fr, "Your mail is open in Gmail, but I'm not sure enough to press Send. Have a look and send it yourself.".into(), "Ton mail est ouvert dans Gmail, mais je ne suis pas assez s\u{fb}r pour appuyer sur Envoyer. Regarde-le et envoie-le toi-m\u{ea}me.".into()),
        End::Unsure => t(fr, "I pressed Send, but I didn't see Gmail say it's gone. Look in your Sent mail before you ask me again.".into(), "J'ai appuy\u{e9} sur Envoyer, mais je n'ai pas vu Gmail confirmer. Regarde dans tes messages envoy\u{e9}s avant de me le redemander.".into()),
    }
}

#[derive(Debug, PartialEq, Clone, Copy)]
enum End {
    Sent,
    /// no browser he can do it in
    Browser,
    /// left open: yours to check and send
    Yours,
    /// he pressed it, but saw no "sent"
    Unsure,
}

/// The browser that opens your links, when it is one that shows a page in a window of its own.
fn browser() -> Option<std::path::PathBuf> {
    use windows::Win32::UI::Shell::*;
    let mut b = [0u16; 600];
    let mut n = b.len() as u32;
    unsafe { AssocQueryStringW(ASSOCF_NONE, ASSOCSTR_EXECUTABLE, windows::core::w!("https"), None, Some(windows::core::PWSTR(b.as_mut_ptr())), &mut n) }.ok().ok()?;
    let p = std::path::PathBuf::from(String::from_utf16_lossy(&b[..(n as usize).saturating_sub(1)]));
    matches!(p.file_stem()?.to_str()?.to_lowercase().as_str(), "brave" | "chrome" | "msedge" | "vivaldi").then_some(p)
}

/// Letters and digits only, those that look alike made the same (he reads from a picture).
fn blurred(s: &str) -> String {
    plain(s).chars().filter(|c| c.is_alphanumeric()).map(|c| match c { 'l' | 'i' | '1' | 'j' => 'i', 'o' | '0' | 'q' => 'o', '5' => 's', 'c' => 'e', _ => c }).collect()
}

/// Is that the mail he was to write? The address and the first words must stand there.
fn right(v: &[Word], to: &str, su: &str, body: &str) -> bool {
    let all = blurred(&v.iter().map(|w| w.t.as_str()).collect::<String>());
    let begins = |s: &str| {
        let b: String = blurred(s).chars().take(18).collect();
        b.is_empty() || all.contains(&b)
    };
    all.contains(&blurred(to)) && begins(su) && begins(body)
}

/// Its Send button: the lowest "Send" on the left.
fn button(v: &[Word], wide: i32) -> Option<(i32, i32)> {
    v.iter().filter(|w| matches!(plain(&w.t).trim(), "send" | "envoyer") && w.x < wide * 2 / 5).max_by_key(|w| w.y).map(|w| (w.x, w.y))
}

fn gone(v: &[Word]) -> bool {
    let all = plain(&v.iter().map(|w| w.t.as_str()).collect::<Vec<_>>().join(" "));
    ["message sent", "message has been sent", "message envoye", "message a ete envoye"].iter().any(|s| all.split_whitespace().collect::<Vec<_>>().join(" ").contains(s))
}

unsafe extern "system" fn page(h: HWND, out: LPARAM) -> BOOL {
    let mut c = [0u16; 64];
    let n = GetClassNameW(h, &mut c) as usize;
    if String::from_utf16_lossy(&c[..n]) == "Chrome_RenderWidgetHostHWND" {
        *(out.0 as *mut Option<HWND>) = Some(h);
        return false.into();
    }
    true.into()
}

/// A click in the page of this window; your mouse stays where it is.
unsafe fn tap(h: HWND, x: i32, y: i32) -> bool {
    let mut k: Option<HWND> = None;
    let _ = EnumChildWindows(Some(h), Some(page), LPARAM(&mut k as *mut _ as isize));
    let Some(k) = k else { return false };
    let mut p = [POINT { x, y }];
    MapWindowPoints(Some(h), Some(k), &mut p);
    let at = LPARAM((p[0].y as isize) << 16 | (p[0].x as isize & 0xffff));
    let _ = PostMessageW(Some(k), WM_MOUSEMOVE, WPARAM(0), at);
    let _ = PostMessageW(Some(k), WM_LBUTTONDOWN, WPARAM(1), at);
    PostMessageW(Some(k), WM_LBUTTONUP, WPARAM(0), at).is_ok()
}

/// Opens the mail, written, in a small Gmail window of its own; looks at the picture of that window
/// alone; presses Send only when all is as it should be (`press` false: closes it instead).
unsafe fn in_gmail(to: &str, su: &str, body: &str, press: bool) -> End {
    let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    let Some(exe) = browser() else { return End::Browser };
    let stem = exe.file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
    let front = GetForegroundWindow();
    let was = windows_(&stem);
    let arg = HSTRING::from(format!("--app=https://mail.google.com/mail/?view=cm&fs=1&tf=1&to={}&su={}&body={}", coded(to), coded(su), coded(body)));
    let file = HSTRING::from(exe.as_os_str());
    windows::Win32::UI::Shell::ShellExecuteW(None, windows::core::w!("open"), PCWSTR(file.as_ptr()), PCWSTR(arg.as_ptr()), None, SW_SHOWNORMAL);
    let mut h = None;
    for _ in 0..60 {
        std::thread::sleep(Duration::from_millis(250));
        h = windows_(&stem).into_iter().find(|w| !was.contains(w));
        if h.is_some() {
            break;
        }
    }
    let Some(h) = h.map(|h| HWND(h as *mut _)) else { return End::Yours };
    // in the corner, above the others: you see him do it
    let mut area = RECT::default();
    let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut area as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    let (w, hh) = (((area.right - area.left) / 3).max(760), ((area.bottom - area.top) * 3 / 5).max(560));
    let _ = SetWindowPos(h, Some(HWND_TOPMOST), area.right - w - 16, area.bottom - hh - 16, w, hh, SWP_NOACTIVATE);
    crate::whats::to_front(h);
    let mut wide = RECT::default();
    let mut send = None;
    let mut back = false;
    for i in 0..22 {
        std::thread::sleep(Duration::from_millis(900));
        if !IsWindow(Some(h)).as_bool() {
            return End::Yours;
        }
        let v = read_window(h).unwrap_or_default();
        let _ = GetClientRect(h, &mut wide);
        send = button(&v, wide.right).filter(|_| right(&v, to, su, body));
        crate::whats::trace(&format!("mail {i}: {} words, in front {}, right {}, button {:?}", v.len(), GetForegroundWindow() == h, right(&v, to, su, body), button(&v, wide.right)));
        // (once it is painted, the keyboard is yours again)
        if v.len() > 14 && !back {
            back = true;
            crate::whats::to_front(front);
        }
        if send.is_some() {
            break;
        }
    }
    let end = |keep: bool| {
        let _ = SetWindowPos(h, Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        if !keep {
            let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    };
    if !press {
        // (testing: does a click reach the page? the address line shows Cc then)
        let cc = |v: &[Word]| v.iter().filter(|w| matches!(plain(&w.t).trim(), "cc" | "bcc" | "cci")).count();
        let v = read_window(h).unwrap_or_default();
        if let Some(w) = v.iter().find(|w| w.t.contains('@') && w.y < wide.bottom / 2 && w.y > 50) {
            crate::whats::to_front(h);
            std::thread::sleep(Duration::from_millis(200));
            let hit = tap(h, w.x, w.y);
            std::thread::sleep(Duration::from_millis(900));
            println!("clicked {hit}: Cc seen {} -> {}, in front {}", cc(&v), cc(&read_window(h).unwrap_or_default()), GetForegroundWindow() == h);
        }
        end(false);
        return if send.is_some() { End::Sent } else { End::Yours };
    }
    // (in front for the press itself)
    crate::whats::to_front(h);
    std::thread::sleep(Duration::from_millis(200));
    let pressed = send.is_some_and(|(x, y)| tap(h, x, y));
    std::thread::sleep(Duration::from_millis(300));
    if !pressed {
        end(true);
        return End::Yours;
    }
    crate::whats::to_front(front);
    for _ in 0..24 {
        std::thread::sleep(Duration::from_millis(500));
        // (its own window closes when the mail is gone)
        if !IsWindow(Some(h)).as_bool() {
            return End::Sent;
        }
        if gone(&read_window(h).unwrap_or_default()) {
            // (Gmail holds a mail back a moment, for "Undo": closed too soon, it might not leave)
            std::thread::sleep(Duration::from_secs(12));
            end(false);
            return End::Sent;
        }
    }
    end(true);
    End::Unsure
}

#[link(name = "user32")]
unsafe extern "system" {
    fn PrintWindow(h: HWND, dc: HDC, how: u32) -> BOOL;
}

/// A word he read in the window's picture, and where.
#[derive(Debug, Clone)]
struct Word {
    t: String,
    x: i32,
    y: i32,
}

unsafe extern "system" fn each(h: HWND, out: LPARAM) -> BOOL {
    let mut c = [0u16; 64];
    let n = GetClassNameW(h, &mut c) as usize;
    let find = &mut *(out.0 as *mut (String, Vec<isize>));
    if IsWindowVisible(h).as_bool() && String::from_utf16_lossy(&c[..n]) == "Chrome_WidgetWin_1" && crate::pc::exe(h).eq_ignore_ascii_case(&find.0) {
        find.1.push(h.0 as isize);
    }
    true.into()
}

/// The windows of this browser.
unsafe fn windows_(stem: &str) -> Vec<isize> {
    let mut v = (stem.to_string(), vec![]);
    let _ = EnumWindows(Some(each), LPARAM(&mut v as *mut _ as isize));
    v.1
}

/// The words in the picture of this window alone (whatever lies over it).
unsafe fn read_window(h: HWND) -> Option<Vec<Word>> {
    use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    let mut r = RECT::default();
    GetClientRect(h, &mut r).ok()?;
    let (w, hh) = (r.right, r.bottom);
    if w < 200 || hh < 200 {
        return None;
    }
    let screen = GetDC(None);
    let dc = CreateCompatibleDC(Some(screen));
    let bmi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -hh, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
    let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
    let mut px: Option<Vec<u8>> = None;
    if let Ok(bmp) = CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
        let old = SelectObject(dc, bmp.into());
        if PrintWindow(h, dc, 3).as_bool() {
            let _ = GdiFlush();
            px = Some(std::slice::from_raw_parts(bits as *const u8, (w * hh * 4) as usize).to_vec());
        }
        SelectObject(dc, old);
        let _ = DeleteObject(bmp.into());
    }
    let _ = DeleteDC(dc);
    ReleaseDC(None, screen);
    let px = px?;
    let writer = windows::Storage::Streams::DataWriter::new().ok()?;
    writer.WriteBytes(&px).ok()?;
    let bmp = SoftwareBitmap::CreateCopyFromBuffer(&writer.DetachBuffer().ok()?, BitmapPixelFormat::Bgra8, w, hh).ok()?;
    let got = OcrEngine::TryCreateFromUserProfileLanguages().ok()?.RecognizeAsync(&bmp).ok()?.get().ok()?;
    let mut v = vec![];
    for l in got.Lines().ok()? {
        for x in l.Words().ok()? {
            let b = x.BoundingRect().ok()?;
            v.push(Word { t: x.Text().ok()?.to_string(), x: (b.X + b.Width / 2.0) as i32, y: (b.Y + b.Height / 2.0) as i32 });
        }
    }
    Some(v)
}

fn coded(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// --selftest --mail: a mail to an address that doesn't exist, written and closed. Never sent.
pub fn try_out(a: &[String]) {
    if a.first().is_some_and(|x| x == "drafts") {
        // did the tests leave drafts? (counts only)
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
            let front = GetForegroundWindow();
            let was = windows_("brave");
            windows::Win32::UI::Shell::ShellExecuteW(None, windows::core::w!("open"), windows::core::w!("brave.exe"), windows::core::w!("--app=https://mail.google.com/mail/#search/in%3Adraft+momotestmail"), None, SW_SHOWNORMAL);
            std::thread::sleep(Duration::from_millis(2500));
            let Some(h) = windows_("brave").into_iter().find(|w| !was.contains(w)).map(|h| HWND(h as *mut _)) else { return println!("no window") };
            crate::whats::to_front(h);
            std::thread::sleep(Duration::from_millis(7000));
            let v = read_window(h).unwrap_or_default();
            let low = blurred(&v.iter().map(|w| w.t.as_str()).collect::<String>());
            println!("{} words, test word {} times, 'no messages matched' {}", v.len(), low.matches(&blurred("momotestmail")).count(), low.contains(&blurred("no messages matched")) || low.contains(&blurred("aucun message")));
            let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
            crate::whats::to_front(front);
        }
        return;
    }
    let t0 = std::time::Instant::now();
    println!("browser {:?}", browser().and_then(|b| b.file_name().map(|f| f.to_owned())));
    let r = unsafe { in_gmail("momotest@example.com", "Momotestmail subject", "Hello Sam,\n\nThis is a test that nobody gets.", false) };
    println!("right mail and Send button found: {} ({:?})", r == End::Sent, t0.elapsed());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_and_what() {
        for (s, to, about, what) in [
            ("email Sam that I'm late", "Sam", "", "I'm late"),
            ("email Sam I'm late", "Sam", "", "I'm late"),
            ("email sam@x.com saying see you at 8", "sam@x.com", "", "See you at 8"),
            ("send an email to Sam Smith about the meeting saying I can't come", "Sam Smith", "the meeting", "I can't come"),
            ("can you send a mail to my boss: I'm sick today", "boss", "", "I'm sick today"),
            ("Send an e-mail to Sam: hello", "Sam", "", "Hello"),
            ("send an email to Sam", "Sam", "", ""),
            ("send an email to Sam Smith", "Sam Smith", "", ""),
            ("envoie un mail \u{e0} L\u{e9}a pour lui dire que je suis en retard", "L\u{e9}a", "", "Je suis en retard"),
            ("\u{e9}cris un mail \u{e0} Sam : \u{e0} demain", "Sam", "", "\u{c0} demain"),
        ] {
            assert_eq!(read(s), Some(Order { to: to.into(), about: about.into(), what: what.into() }), "{s}");
        }
        for s in ["email", "open my email", "mail app", "check my mail", "do I have mail", "email me the file", "write an email", "tell Sam I'm late", "email is broken", "send this file to Sam"] {
            assert_eq!(read(s), None, "{s}");
        }
    }

    #[test]
    fn presses_only_the_right_one() {
        let w = |t: &str, x, y| Word { t: t.into(), x, y };
        let v = vec![w("momotest@examp1e.com", 90, 60), w("Lunch", 60, 90), w("Send", 30, 120), w("me", 50, 120), w("Send", 40, 500), w("Send", 600, 520)];
        assert_eq!(button(&v, 800), Some((40, 500)));
        assert!(right(&v, "momotest@example.com", "Lunch", "Send me"));
        assert!(!right(&v, "sam@example.com", "Lunch", "Send me") && !right(&v, "momotest@example.com", "Dinner", "Send me"));
        assert!(gone(&[w("Message", 0, 0), w("sent", 0, 0)]) && !gone(&v));
    }

    #[test]
    fn addresses() {
        for ok in ["sam@x.com", "a.b+c@mail.co.uk"] {
            assert!(is_address(ok));
        }
        for no in ["sam@x", "@x.com", "sam", "sam@x..com", "a&b@x.com", "sam@x.com&bcc=me@y.com", "sam@x.c0m"] {
            assert!(!is_address(no), "{no}");
        }
        assert_eq!(address("it's Sam@X.com."), Some("sam@x.com".into()));
        assert_eq!(told("Sam's email is sam@x.com"), Some(("Sam".into(), "sam@x.com".into())));
        assert_eq!(told("l'adresse de L\u{e9}a est lea@x.fr"), Some(("L\u{e9}a".into(), "lea@x.fr".into())));
        assert_eq!(told("email sam@x.com that it is ready"), None);
        assert_eq!(coded("a&b=c \u{e9}\n"), "a%26b%3Dc%20%C3%A9%0A");
    }

    #[test]
    fn nothing_leaves_without_a_yes() {
        let o = || Order { to: "Sam".into(), about: "".into(), what: "Hi".into() };
        let sure = || Draft::Sure(o(), "sam@x.com".into(), SAID.load(Ordering::SeqCst));
        assert!(answered(sure(), "yes but later", false).is_none());
        assert!(answered(Draft::Address(o()), "I don't know", false).is_none());
        assert!(matches!(answered(sure(), "no", false), Some(Heard::Say(s)) if s.contains("sent nothing")));
        assert_eq!(subject(&Order { what: "I can't come tomorrow because the car broke down again".into(), ..o() }), "I can't come tomorrow because the car broke\u{2026}");
    }
}
