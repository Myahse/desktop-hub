//! His eyes and hands in Mini Ninjas. The helper next to the game (../ninja/pad.c) shares a piece of memory with him:
//! his controller goes in, a small picture of the game comes out. Where things are he reads (never writes) in the
//! game's memory; what kinds of things there are stands in the game's own program file.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows::Win32::System::Memory::*;
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;

pub type Pic = crate::anim::Frame;
type P = [f32; 3];

pub const UP: u16 = 1;
pub const DOWN: u16 = 2;
pub const LEFT: u16 = 4;
pub const RIGHT: u16 = 8;
pub const START: u16 = 16;
pub const RB: u16 = 512;
pub const A: u16 = 0x1000;
pub const B: u16 = 0x2000;
pub const X: u16 = 0x4000;
pub const Y: u16 = 0x8000;

/// the game's picture, small
const SIZE: (usize, usize) = (640, 400);

/// "stop"
pub static STOP: AtomicBool = AtomicBool::new(false);
/// somebody watches: until then (milliseconds since Windows started) he looks a few times a second
static WATCHED: AtomicU32 = AtomicU32::new(0);
static LOOK: Mutex<Option<Arc<Pic>>> = Mutex::new(None);

/// What he sees now, for the training room.
pub fn seen() -> Option<Arc<Pic>> {
    WATCHED.store(unsafe { GetTickCount() }.wrapping_add(1500), Ordering::SeqCst);
    LOOK.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn unseen() {
    *LOOK.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

impl Pic {
    pub fn light(&self, x: usize, y: usize) -> u32 {
        let v = self.px[y * self.w + x];
        ((v >> 16 & 255) * 299 + (v >> 8 & 255) * 587 + (v & 255) * 114) / 1000
    }

    /// Nothing but black in these rows?
    pub fn dark(&self, y0: usize, y1: usize) -> bool {
        (y0..y1).all(|y| (0..self.w).all(|x| self.light(x, y) < 12))
    }
}

/// The piece of memory he shares with his helper in the game (the fields are in pad.c).
pub struct Link {
    map: HANDLE,
    at: *mut u8,
}

const WANTED: usize = 4;
const TICK: usize = 8;
const WINDOWED: usize = 16;
const PAD: usize = 20;
const HWND_AT: usize = 32;
const SNAP: usize = 120;

impl Link {
    pub fn open() -> Option<Link> {
        unsafe {
            let map = OpenFileMappingW(FILE_MAP_ALL_ACCESS.0, false, w!("Local\\MomoNinja")).ok()?;
            let at = MapViewOfFile(map, FILE_MAP_ALL_ACCESS, 0, 0, 4096 + SIZE.0 * SIZE.1 * 4).Value as *mut u8;
            if at.is_null() {
                let _ = CloseHandle(map);
                return None;
            }
            Some(Link { map, at })
        }
    }

    fn get(&self, off: usize) -> u32 {
        unsafe { (self.at.add(off) as *const u32).read_volatile() }
    }

    fn set(&self, off: usize, v: u32) {
        unsafe { (self.at.add(off) as *mut u32).write_volatile(v) }
    }

    /// Started by him, out of sight?
    pub fn his(&self) -> bool {
        self.get(WINDOWED) == 1
    }

    pub fn pid(&self) -> Option<u32> {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(HWND(self.get(HWND_AT) as usize as _), Some(&mut pid)) };
        (pid != 0).then_some(pid)
    }

    fn pad(&self, b: u16, l: (f32, f32), r: (f32, f32)) {
        let s = |v: f32| (v.clamp(-1.0, 1.0) * 32767.0) as i16 as u16 as u32;
        self.set(PAD, b as u32);
        self.set(PAD + 4, s(l.0) | s(l.1) << 16);
        self.set(PAD + 8, s(r.0) | s(r.1) << 16);
        self.set(TICK, unsafe { GetTickCount() });
        self.set(WANTED, 1);
    }

    fn picture(&self) -> Pic {
        let n = SIZE.0 * SIZE.1;
        let px = unsafe { std::slice::from_raw_parts(self.at.add(4096) as *const u32, n) }.iter().map(|p| p | 0xff00_0000).collect();
        Pic { w: SIZE.0, h: SIZE.1, px }
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        unsafe {
            let _ = UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: self.at as _ });
            let _ = CloseHandle(self.map);
        }
    }
}

/// The game's memory, to read in.
pub struct Mem {
    h: HANDLE,
}

impl Mem {
    pub fn open(pid: u32) -> Option<Mem> {
        unsafe { OpenProcess(PROCESS_VM_READ | PROCESS_QUERY_INFORMATION | PROCESS_SYNCHRONIZE, false, pid) }.ok().map(|h| Mem { h })
    }

    fn fill(&self, a: u32, b: &mut [u8]) -> usize {
        let mut n = 0;
        let _ = unsafe { ReadProcessMemory(self.h, a as usize as _, b.as_mut_ptr() as _, b.len(), Some(&mut n)) };
        n
    }

    /// (shorter, or empty, where nothing is)
    pub fn rd(&self, a: u32, n: usize) -> Vec<u8> {
        let mut b = vec![0; n];
        let got = self.fill(a, &mut b);
        b.truncate(got);
        b
    }

    pub fn u(&self, a: u32) -> u32 {
        let mut b = [0; 4];
        if self.fill(a, &mut b) == 4 { u32::from_le_bytes(b) } else { 0 }
    }

    /// Three numbers that can be a place.
    pub fn place(&self, a: u32) -> Option<P> {
        let mut b = [0; 12];
        (self.fill(a, &mut b) == 12).then(|| three(&b, 0)).filter(|p| p.iter().all(|v| v.is_finite()))
    }

    pub fn text(&self, a: u32, n: usize) -> Option<String> {
        let b = self.rd(a, n);
        let end = b.iter().position(|c| *c == 0)?;
        Some(b[..end].iter().map(|c| *c as char).collect())
    }

    /// What the game keeps its things in: start and size.
    fn regions(&self) -> Vec<(u32, usize)> {
        let (mut v, mut a) = (vec![], 0x10000usize);
        let mut m = MEMORY_BASIC_INFORMATION::default();
        while a < 0xFFFF_0000 && unsafe { VirtualQueryEx(self.h, Some(a as _), &mut m, std::mem::size_of_val(&m)) } > 0 {
            if m.State == MEM_COMMIT && m.Protect.0 & 0x101 == 0 && m.Protect.0 & 0xCC != 0 {
                v.push((m.BaseAddress as usize as u32, m.RegionSize));
            }
            a = m.BaseAddress as usize + m.RegionSize.max(0x1000);
        }
        v
    }

    fn ended(&self) -> bool {
        unsafe { WaitForSingleObject(self.h, 0) == WAIT_OBJECT_0 }
    }
}

impl Drop for Mem {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.h) };
    }
}

fn word(b: &[u8], i: usize) -> u32 {
    b.get(i..i + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()))
}
fn three(b: &[u8], i: usize) -> P {
    [0, 4, 8].map(|k| f32::from_bits(word(b, i + k)))
}

/// Which kinds of things the game knows: its compiler left their names in the program (address of the kind -> name).
pub fn kinds(exe: &[u8]) -> Option<HashMap<u32, String>> {
    let pe = word(exe, 60) as usize;
    if exe.get(..2)? != b"MZ" || exe.get(pe..pe + 4)? != b"PE\0\0" {
        return None;
    }
    let half = |i: usize| exe.get(i..i + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]) as usize);
    let base = word(exe, pe + 24 + 28);
    let first = pe + 24 + half(pe + 20);
    // (each section: where in memory, how much in the file, where in the file)
    let parts: Vec<(u32, usize, usize)> = (0..half(pe + 6).min(40)).map(|i| first + 40 * i).map(|s| (word(exe, s + 12) + base, word(exe, s + 16) as usize, word(exe, s + 20) as usize)).filter(|p| p.2 + p.1 <= exe.len()).collect();
    let va = |p: usize| parts.iter().find(|s| (s.2..s.2 + s.1).contains(&p)).map(|s| s.0 + (p - s.2) as u32);
    let each = |f: &mut dyn FnMut(usize, u32)| {
        for s in &parts {
            for i in (s.2..s.2 + s.1.saturating_sub(3)).step_by(4) {
                f(i, word(exe, i));
            }
        }
    };
    // ".?AVName@@" -> what says "this is a Name" -> the table every Name begins with
    let mut names = HashMap::new();
    for i in 8..exe.len().saturating_sub(8) {
        if exe[i..].starts_with(b".?A") && matches!(exe[i + 3], b'V' | b'U') {
            let n: Vec<u8> = exe[i + 4..].iter().take(120).take_while(|c| c.is_ascii_alphanumeric() || **c == b'_').copied().collect();
            if !n.is_empty() && exe[i + 4 + n.len()..].starts_with(b"@@\0") {
                if let Some(a) = va(i - 8) {
                    names.insert(a, String::from_utf8_lossy(&n).into_owned());
                }
            }
        }
    }
    let mut says = HashMap::new();
    each(&mut |i, v| {
        if let Some(n) = names.get(&v).filter(|_| i >= 12 && word(exe, i - 12) == 0 && word(exe, i - 8) == 0) {
            if let Some(a) = va(i - 12) {
                says.insert(a, n.clone());
            }
        }
    });
    let mut out = HashMap::new();
    each(&mut |i, v| {
        if let (Some(n), Some(a)) = (says.get(&v), va(i + 4)) {
            out.insert(a, n.clone());
        }
    });
    (!out.is_empty()).then_some(out)
}

/// Kinds that are no place to go to: sounds, lights, the works behind the scenes.
fn dull(k: &str) -> bool {
    const NOT: [&str; 34] = [
        "Sound", "Audio", "Particle", "Anim", "Render", "Camera", "Filter", "Light", "Relay", "Limiter", "ENV", "STDOBJ", "OSD", "Butterfly", "Explode", "KillBox", "ActionMap", "GatePath", "Serializable", "SaveState", "FishManager", "Spline", "Player",
        "EventBase", "CutSeq", "EffectMover", "BoneFollower", "Manager", "Texture", "Material", "Shader", "Font", "Script", "PathBlocker",
    ];
    k.ends_with("Info") || NOT.iter().any(|n| k.contains(n))
}

pub struct Hands {
    pub m: Mem,
    link: Link,
    all: Vec<(u32, Arc<str>)>,
    hero: u32,
    cams: Vec<u32>,
    cam: u32,
    looked: RefCell<Instant>,
}

impl Hands {
    pub fn new(link: Link, m: Mem) -> Hands {
        Hands { m, link, all: vec![], hero: 0, cams: vec![], cam: 0, looked: RefCell::new(Instant::now()) }
    }

    /// Everything there is right now, by kind. False: he is in no level.
    pub fn find(&mut self, kinds: &HashMap<u32, String>) -> bool {
        self.all.clear();
        let names: HashMap<u32, Arc<str>> = kinds.iter().map(|(a, n)| (*a, Arc::from(&**n))).collect();
        let (lo, hi) = (kinds.keys().min().copied().unwrap_or(0), kinds.keys().max().copied().unwrap_or(0));
        let mut b = vec![0u8; 1 << 22];
        for (start, size) in self.m.regions() {
            // (the program itself)
            if (0x40_0000..0xA0_0000).contains(&start) && size < 0x10000 {
                continue;
            }
            for o in (0..size).step_by(b.len()) {
                // (his thumb stays on the stick meanwhile: a silent pad counts as pulled out)
                self.link.pad(0, (0.0, 0.0), (0.0, 0.0));
                let n = (size - o).min(b.len());
                let got = self.m.fill(start.wrapping_add(o as u32), &mut b[..n]);
                for (i, w) in b[..got].chunks_exact(4).enumerate() {
                    let v = u32::from_le_bytes([w[0], w[1], w[2], w[3]]);
                    if v >= lo && v <= hi {
                        if let Some(k) = names.get(&v) {
                            self.all.push((start + (o + i * 4) as u32, k.clone()));
                        }
                    }
                }
            }
        }
        self.hero = self.kind("ZFFPlayer").into_iter().find(|a| *a > 0x100_0000).unwrap_or(0);
        self.cams = self.kind("ZFFCamera1");
        self.cam = self.cams.first().copied().unwrap_or(0);
        self.hero != 0 && self.cam != 0 && self.me().is_some()
    }

    pub fn kind(&self, k: &str) -> Vec<u32> {
        self.all.iter().filter(|a| &*a.1 == k).map(|a| a.0).collect()
    }

    /// Stopped, or the game is closed.
    pub fn gone(&self) -> bool {
        STOP.load(Ordering::SeqCst) || self.m.ended()
    }

    pub fn me(&self) -> Option<P> {
        let v = self.m.u(self.hero + 0x434);
        (0x1_0000..0xFFFF_0000).contains(&v).then(|| self.m.place(v + 0x18)).flatten()
    }

    /// Where a figure stands.
    pub fn actor(&self, a: u32) -> Option<P> {
        let v = self.m.u(a + 0x480);
        (0x1_0000..0xFFFF_0000).contains(&v).then(|| self.m.place(v + 0x18)).flatten()
    }

    pub fn actors(&self) -> Vec<(u32, P)> {
        self.all.iter().filter(|a| &*a.1 == "ZFFActor").filter_map(|a| Some((a.0, self.actor(a.0)?))).collect()
    }

    fn spot(&self, a: u32) -> Option<u32> {
        let s = self.m.u(a.checked_add(0x24)?);
        let g = if (0x100_0000..0xFFFF_0000).contains(&s) { self.m.u(s + 4) } else { 0 };
        (0x100_0000..0xFFFF_0000).contains(&g).then_some(g)
    }

    pub fn name(&self, a: u32) -> Option<String> {
        self.m.text(self.m.u(self.spot(a)? + 0x6c), 80)
    }

    /// Everything with a place that may be worth a visit. Figures stand where they stand now.
    pub fn things(&self) -> Vec<(String, P)> {
        let mut v: Vec<(String, P)> = self.actors().into_iter().map(|a| ("ZFFActor".into(), a.1)).collect();
        for (a, k) in self.all.iter().filter(|a| &*a.1 != "ZFFActor" && !dull(&a.1)) {
            if let Some(q) = self.spot(*a).and_then(|g| self.m.place(g + 0x24)).filter(|q| q.iter().all(|c| c.abs() < 2e5)) {
                v.push((k.to_string(), q));
            }
        }
        v
    }

    /// Every named place of the level: they lie side by side in memory, `a`'s among them.
    pub fn atlas(&self, a: u32) -> Vec<(String, P)> {
        const STEP: usize = 0x70;
        let Some(g) = self.spot(a) else { return vec![] };
        let Some((start, size)) = self.m.regions().into_iter().find(|r| g >= r.0 && ((g - r.0) as usize) < r.1) else { return vec![] };
        let first = g - (g - start) / STEP as u32 * STEP as u32;
        let all = self.m.rd(first, size - (first - start) as usize);
        let mut out = vec![];
        for (n, i) in (0..all.len().saturating_sub(STEP)).step_by(STEP).enumerate() {
            if n % 512 == 0 {
                self.link.pad(0, (0.0, 0.0), (0.0, 0.0));
            }
            let (mut q, name, middle) = (three(&all, i + 0x24), word(&all, i + 0x6c), three(&all, i + 0x30));
            if q.iter().all(|c| c.abs() < 1.0) && middle.iter().all(|c| c.is_finite()) {
                q = middle;
            }
            if name > 0x100_0000 && q.iter().all(|c| c.is_finite() && c.abs() < 2e5) {
                if let Some(t) = self.m.text(name, 80).filter(|t| t.len() > 2 && t.bytes().all(|c| (32..127).contains(&c))) {
                    out.push((t, q));
                }
            }
        }
        out
    }

    /// Where the camera looks (over the ground). There can be a dead second camera: the one near him counts.
    fn ahead(&mut self) -> (f32, f32) {
        let far = |c: u32, h: P| self.m.place(c + 0x758).map_or(1e9, |q| (0..3).map(|i| (q[i] - h[i]).powi(2)).sum::<f32>().sqrt());
        if let Some(h) = self.me() {
            if far(self.cam, h) > 2500.0 {
                self.cam = self.cams.iter().copied().min_by(|a, b| far(*a, h).total_cmp(&far(*b, h))).unwrap_or(self.cam);
            }
        }
        let (Some(a), Some(b)) = (self.m.place(self.cam + 0x758), self.m.place(self.cam + 0x564)) else { return (1.0, 0.0) };
        let (x, z) = (b[0] - a[0], b[2] - a[2]);
        let l = x.hypot(z).max(0.001);
        (x / l, z / l)
    }

    /// Holds the controller like this for so long (seconds).
    pub fn hold(&self, b: u16, l: (f32, f32), r: (f32, f32), secs: f32) {
        let t0 = Instant::now();
        while t0.elapsed().as_secs_f32() < secs && !self.gone() {
            self.link.pad(b, l, r);
            // (somebody watches: a picture now and then)
            let watched = WATCHED.load(Ordering::SeqCst).wrapping_sub(unsafe { GetTickCount() }) < 2000;
            if watched && self.link.get(SNAP) == 0 && self.looked.borrow().elapsed() > Duration::from_millis(70) {
                self.show(self.link.picture());
                self.link.set(SNAP, 1);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        self.link.pad(0, (0.0, 0.0), (0.0, 0.0));
    }

    fn show(&self, p: Pic) -> Arc<Pic> {
        let p = Arc::new(p);
        *LOOK.lock().unwrap_or_else(|e| e.into_inner()) = Some(p.clone());
        *self.looked.borrow_mut() = Instant::now();
        p
    }

    pub fn press(&self, b: u16) {
        self.hold(b, (0.0, 0.0), (0.0, 0.0), 0.15);
    }

    pub fn rest(&self, secs: f32) {
        self.hold(0, (0.0, 0.0), (0.0, 0.0), secs);
    }

    /// Walks in that direction of the world (an angle), `how` far the stick is pushed, a button with it or 0.
    pub fn stick(&mut self, a: f32, how: f32, secs: f32, b: u16) {
        let (f, (dx, dz)) = (self.ahead(), (a.cos() * how, a.sin() * how));
        self.hold(b, (dx * f.1 - dz * f.0, dx * f.0 + dz * f.1), (0.0, 0.0), secs);
    }

    /// The game's picture as it is now.
    pub fn look(&self) -> Option<Arc<Pic>> {
        // (one on its way is an older one)
        for _ in 0..2 {
            self.link.set(SNAP, 1);
            let t0 = Instant::now();
            while self.link.get(SNAP) != 0 {
                if t0.elapsed() > Duration::from_secs(3) || self.gone() {
                    return None;
                }
                self.link.pad(0, (0.0, 0.0), (0.0, 0.0));
                std::thread::sleep(Duration::from_millis(4));
            }
        }
        Some(self.show(self.link.picture()))
    }

    /// Past a story film.
    pub fn skip(&self, secs: f32) {
        let t0 = Instant::now();
        let mut b = START;
        while t0.elapsed().as_secs_f32() < secs && !self.gone() && self.look().is_some_and(|p| crate::ninja_mind::film(&p)) {
            self.press(b);
            b = if b == START { A } else { START };
            self.rest(0.6);
        }
    }
}

/// The game's program, read once: its kinds of things.
pub fn read_kinds(dir: &Path) -> Option<HashMap<u32, String>> {
    kinds(&std::fs::read(dir.join("ninja.exe")).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_names_of_kinds() {
        assert!(kinds(b"no program").is_none());
        // a program with one section: a name, what points to it, and the table behind that
        let mut e = vec![0u8; 0x400];
        let put = |e: &mut Vec<u8>, i: usize, v: u32| e[i..i + 4].copy_from_slice(&v.to_le_bytes());
        e[..2].copy_from_slice(b"MZ");
        put(&mut e, 60, 0x40);
        e[0x40..0x44].copy_from_slice(b"PE\0\0");
        put(&mut e, 0x46, 1); // one section
        put(&mut e, 0x54, 0xE0); // size of the second header
        put(&mut e, 0x58 + 28, 0x40_0000);
        let s = 0x58 + 0xE0;
        put(&mut e, s + 12, 0x1000);
        put(&mut e, s + 16, 0x200);
        put(&mut e, s + 20, 0x200);
        e[0x208..0x208 + 15].copy_from_slice(b".?AVZReward@@\0\0");
        put(&mut e, 0x240 + 12, 0x40_1000); // -> the name
        put(&mut e, 0x260, 0x40_1040); // -> that; the table begins right after
        assert_eq!(kinds(&e).unwrap(), HashMap::from([(0x40_1064, "ZReward".to_string())]));
        assert!(dull("ZSoundEmitter") && dull("ZLevelInfo") && !dull("ZReward") && !dull("ZTenguTalk"));
    }

    #[test]
    fn a_film_is_black_above_and_below() {
        let mut p = Pic { w: 4, h: 10, px: vec![0xff000000; 40] };
        assert!(p.dark(0, 10));
        p.px[20] = 0xff808080;
        assert!(p.dark(0, 5) && !p.dark(0, 6) && p.light(0, 5) == 128);
    }
}
