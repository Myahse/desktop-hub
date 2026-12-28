//! Momo's hands: finds your files and moves, copies, renames, zips, unzips and bins them.
//!
//! Plain, strict code: the model only says what you asked for (tasks.rs), never touches the disk.
//! - Only in your own folders (and on your other drives): never Windows, installed programs,
//!   app data, hidden or dot folders; never Desktop, Documents... themselves.
//! - Nothing is ever overwritten: a taken name becomes "name (2)".
//! - "Delete" is the Recycle Bin. Everything else can be undone (`undo`).

use std::collections::{HashSet, VecDeque};
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::windows::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

/// "Stop": what is going on ends as soon as it safely can.
pub static STOP: AtomicBool = AtomicBool::new(false);
/// links to other folders that a copy or a zip left out
pub static LINKS: AtomicU32 = AtomicU32::new(0);

/// One thing found, and how well its name fits what was asked (100: exactly).
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub path: PathBuf,
    pub score: u32,
}

/// How to take back something he did.
#[derive(Clone, Debug, PartialEq)]
pub enum Undo {
    /// it was there, now it is here
    Moved { from: PathBuf, to: PathBuf },
    /// this is new
    Made(PathBuf),
    /// this folder is new (taken away again only while it is empty: what is in it is yours)
    Folder(PathBuf),
    /// it went to the Recycle Bin (that's where you take it back from)
    Binned(PathBuf),
}

pub struct Hands {
    pub home: PathBuf,
    /// (what it is called, where it is), the likeliest places first
    known: Vec<(&'static str, PathBuf)>,
}

const HIDDEN: u32 = 0x2;
const SYSTEM: u32 = 0x4;

/// Folders with nothing of yours to look for in them.
const SKIP: [&str; 9] = ["node_modules", "target", "__pycache__", "venv", "site-packages", "appdata", "$recycle.bin", "system volume information", "onedrivetemp"];

/// Never touched, wherever they are.
const FORBIDDEN: [&str; 9] = ["windows", "program files", "program files (x86)", "programdata", "appdata", "$recycle.bin", "system volume information", "recovery", "boot"];

impl Hands {
    pub fn new() -> Hands {
        // MOMO_HOME (testing): a make-believe home folder
        if let Some(h) = std::env::var_os("MOMO_HOME") {
            return Hands::at(PathBuf::from(h));
        }
        use windows::Win32::UI::Shell::*;
        let get = |id: &windows::core::GUID| unsafe {
            let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
            let s = p.to_string().ok();
            windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _));
            s.map(PathBuf::from)
        };
        let home = get(&FOLDERID_Profile).unwrap_or_default();
        let known = [
            ("desktop", get(&FOLDERID_Desktop)),
            ("downloads", get(&FOLDERID_Downloads)),
            ("documents", get(&FOLDERID_Documents)),
            ("pictures", get(&FOLDERID_Pictures)),
            ("videos", get(&FOLDERID_Videos)),
            ("music", get(&FOLDERID_Music)),
        ];
        Hands { known: known.into_iter().filter_map(|(n, p)| Some((n, p?))).collect(), home }
    }

    pub fn at(home: PathBuf) -> Hands {
        let known = [("desktop", "Desktop"), ("downloads", "Downloads"), ("documents", "Documents"), ("pictures", "Pictures"), ("videos", "Videos"), ("music", "Music")];
        Hands { known: known.iter().map(|(k, d)| (*k, home.join(d))).collect(), home }
    }

    pub fn known(&self, name: &str) -> Option<PathBuf> {
        let key = match plain(name).as_str() {
            "desktop" | "bureau" => "desktop",
            "downloads" | "download" | "telechargements" | "telechargement" => "downloads",
            "documents" | "document" | "my documents" | "mes documents" => "documents",
            "pictures" | "picture" | "images" | "photos" | "my pictures" => "pictures",
            "videos" | "video" | "my videos" => "videos",
            "music" | "musique" | "my music" => "music",
            "home" | "user" => return Some(self.home.clone()),
            _ => return None,
        };
        self.known.iter().find(|k| k.0 == key).map(|k| k.1.clone())
    }

    /// May he work on this at all? The reason, when not.
    pub fn may(&self, path: &Path) -> Result<(), &'static str> {
        // (where it really is, whatever links lead there)
        let real = real(path).ok_or("gone")?;
        if real.components().any(|c| matches!(c, Component::ParentDir)) || !real.is_absolute() {
            return Err("odd");
        }
        // (your home folder itself is fine, whatever it is called: what is inside it counts)
        let home = self::real(&self.home).unwrap_or(self.home.clone());
        let skip = if under(&real, &home) { home.components().count() } else { 0 };
        let mut so_far = PathBuf::new();
        for (i, c) in real.components().enumerate() {
            so_far.push(c);
            if i < skip {
                continue;
            }
            if let Component::Normal(n) = c {
                let n = n.to_string_lossy().to_lowercase();
                if FORBIDDEN.contains(&n.as_str()) {
                    return Err("system");
                }
                let hidden = std::fs::symlink_metadata(&so_far).is_ok_and(|m| m.file_attributes() & (HIDDEN | SYSTEM) != 0);
                if hidden || (n.starts_with('.') && n.len() > 1) {
                    return Err("system");
                }
            }
        }
        let mine = self.known.iter().map(|k| &k.1).chain([&self.home]).any(|r| under(&real, &self::real(r).unwrap_or(r.clone())));
        if mine {
            return Ok(());
        }
        // another drive of yours: but nowhere else on the one Windows is on
        let drive = |p: &Path| p.components().next().map(|c| c.as_os_str().to_string_lossy().to_uppercase());
        if drive(&real) == drive(&self.home) || real.to_string_lossy().starts_with(r"\\") {
            return Err("system");
        }
        Ok(())
    }

    /// `may`, for something that is copied or packed: not your whole user folder, with all the
    /// apps' data in it.
    pub fn may_copy(&self, path: &Path) -> Result<(), &'static str> {
        self.may(path)?;
        let p = real(path).ok_or("gone")?;
        if under(&real(&self.home).unwrap_or(self.home.clone()), &p) {
            return Err("big");
        }
        Ok(())
    }

    /// `may`, for something that is moved, renamed, or binned: not one of the big folders.
    pub fn may_take(&self, path: &Path) -> Result<(), &'static str> {
        self.may(path)?;
        let p = real(path).ok_or("gone")?;
        let big = self.known.iter().map(|k| &k.1).chain([&self.home]).any(|r| under(&real(r).unwrap_or(r.clone()), &p));
        if big || p.parent().is_none() {
            return Err("big");
        }
        Ok(())
    }

    /// The name of a place, as you would say it: "Downloads", "Documents\School".
    pub fn say(&self, p: &Path) -> String {
        self.name_of(p).replace('/', "\\")
    }

    fn name_of(&self, p: &Path) -> String {
        for (_, k) in &self.known {
            if let Ok(rest) = p.strip_prefix(k) {
                let base = k.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                return if rest.as_os_str().is_empty() { base } else { format!("{base}\\{}", rest.display()) };
            }
        }
        p.strip_prefix(&self.home).map(|r| r.display().to_string()).unwrap_or(p.display().to_string())
    }

    /// The folder you mean: "documents", "documents/School", "D:\Stuff", or just "School".
    /// Several when it isn't clear, none when there is no such folder.
    pub fn place(&self, said: &str) -> Vec<Hit> {
        let said = said.trim().trim_matches(['"', '\'']);
        let direct = Path::new(said);
        if direct.is_absolute() {
            return if direct.is_dir() { vec![Hit { path: direct.into(), score: 100 }] } else { vec![] };
        }
        let mut parts = said.split(['/', '\\']).filter(|p| !p.trim().is_empty() && *p != "..");
        let Some(first) = parts.next() else { return vec![] };
        let mut at = match self.known(first) {
            Some(p) => vec![Hit { path: p, score: 100 }],
            None => best(self.find(first, None, Some(true))),
        };
        for p in parts {
            at = best(at.iter().flat_map(|h| self.children(&h.path, p, Some(true))).collect());
        }
        at
    }

    /// What fits `name` right inside `dir`.
    fn children(&self, dir: &Path, name: &str, folders: Option<bool>) -> Vec<Hit> {
        let q = Query::new(name);
        list(dir).into_iter().filter(|(_, d)| folders.is_none_or(|f| f == *d)).filter_map(|(p, _)| Some(Hit { score: q.fits(&p)?, path: p })).collect()
    }

    /// Everything that fits a pattern ("*.pdf", "*") right inside `dir`.
    pub fn all(&self, dir: &Path, pattern: &str) -> Vec<PathBuf> {
        let ext = pattern.trim().trim_start_matches('*').trim_start_matches('.').to_lowercase();
        let mut v: Vec<PathBuf> = list(dir)
            .into_iter()
            .filter(|(p, d)| ext.is_empty() || (!d && p.extension().is_some_and(|e| e.to_string_lossy().to_lowercase() == ext)))
            .map(|(p, _)| p)
            .filter(|p| ext.is_empty() || p.is_file())
            .filter(|p| self.may_take(p).is_ok())
            .collect();
        v.sort();
        v
    }

    /// Every file under these folders, with when it came and how big it is. (Not endlessly.)
    pub fn files(&self, dirs: &[PathBuf]) -> Vec<(PathBuf, std::time::SystemTime, u64)> {
        let mut queue: std::collections::VecDeque<(PathBuf, u32)> = dirs.iter().map(|d| (d.clone(), 0)).collect();
        let (mut out, mut seen, t0) = (Vec::new(), 0, std::time::Instant::now());
        while let Some((dir, depth)) = queue.pop_front() {
            for (p, is_dir) in list(&dir) {
                seen += 1;
                if is_dir {
                    let n = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
                    if depth < 6 && !SKIP.contains(&n.as_str()) && !dirs.contains(&p) {
                        queue.push_back((p, depth + 1));
                    }
                } else if let Ok(m) = std::fs::metadata(&p) {
                    let at = m.modified().ok().max(m.created().ok()).unwrap_or(std::time::UNIX_EPOCH);
                    out.push((p, at, m.len()));
                }
            }
            if seen > 60_000 || t0.elapsed().as_secs() >= 6 {
                break;
            }
        }
        out
    }

    /// Looks for a file or a folder by its name, in `within` or everywhere of yours; the best
    /// first. A few seconds at most.
    pub fn find(&self, name: &str, within: Option<&Path>, folders: Option<bool>) -> Vec<Hit> {
        let t0 = Instant::now();
        let q = Query::new(name);
        let mut queue: VecDeque<(PathBuf, u32)> = match within {
            Some(d) => [(d.to_path_buf(), 0)].into(),
            None => self.known.iter().map(|k| k.1.clone()).chain([self.home.clone()]).map(|p| (p, 0)).collect(),
        };
        let mut seen = HashSet::new();
        let (mut hits, mut looked): (Vec<Hit>, usize) = (Vec::new(), 0);
        while let Some((dir, depth)) = queue.pop_front() {
            if !seen.insert(dir.clone()) {
                continue;
            }
            for (p, is_dir) in list(&dir) {
                looked += 1;
                if folders.is_none_or(|f| f == is_dir) {
                    if let Some(score) = q.fits(&p) {
                        if !hits.iter().any(|h| h.path == p) {
                            hits.push(Hit { path: p.clone(), score });
                        }
                    }
                }
                if is_dir && depth < 6 {
                    let n = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
                    if !SKIP.contains(&n.as_str()) {
                        queue.push_back((p, depth + 1));
                    }
                }
            }
            // what was asked for lies right there: no need to look deeper
            if within.is_some() && depth == 0 && hits.iter().any(|h| h.score >= 95) {
                break;
            }
            if looked > 80_000 || t0.elapsed() > Duration::from_secs(4) || STOP.load(Ordering::Relaxed) {
                break;
            }
        }
        hits.retain(|h| self.may(&h.path).is_ok());
        hits.sort_by(|a, b| b.score.cmp(&a.score).then(a.path.components().count().cmp(&b.path.components().count())));
        hits
    }

    // -------------------------------------------------------------- doing things

    pub fn move_to(&self, what: &Path, dir: &Path) -> Result<(PathBuf, Undo), String> {
        self.may_take(what).map_err(str::to_string)?;
        self.may(dir).map_err(str::to_string)?;
        let name = what.file_name().ok_or("odd")?;
        if what.parent().and_then(real) == real(dir) {
            return Err("already there".into());
        }
        if what.is_dir() && under(&real(dir).ok_or("gone")?, &real(what).ok_or("gone")?) {
            return Err("inside itself".into());
        }
        let to = free(&dir.join(name));
        rename(what, &to)?;
        Ok((to.clone(), Undo::Moved { from: what.into(), to }))
    }

    pub fn copy_to(&self, what: &Path, dir: &Path) -> Result<(PathBuf, Undo), String> {
        self.may_copy(what).map_err(str::to_string)?;
        self.may(dir).map_err(str::to_string)?;
        if what.is_dir() && under(&real(dir).ok_or("gone")?, &real(what).ok_or("gone")?) {
            return Err("inside itself".into());
        }
        let to = free(&dir.join(what.file_name().ok_or("odd")?));
        copy_whole(what, &to)?;
        Ok((to.clone(), Undo::Made(to)))
    }

    pub fn rename_to(&self, what: &Path, name: &str) -> Result<(PathBuf, Undo), String> {
        self.may_take(what).map_err(str::to_string)?;
        let mut name = clean(name).ok_or("bad name")?;
        // (it stays the kind of file it is, unless you say otherwise)
        // ("report v1.2" has no ending: "2" isn't one)
        let ending = |e: &std::ffi::OsStr| {
            let e = e.to_string_lossy();
            e.len() <= 5 && e.chars().all(|c| c.is_ascii_alphanumeric()) && e.chars().any(|c| c.is_ascii_alphabetic())
        };
        if what.is_file() && !Path::new(&name).extension().is_some_and(ending) {
            if let Some(e) = what.extension() {
                name = format!("{name}.{}", e.to_string_lossy());
            }
        }
        let to = what.with_file_name(&name);
        // (only capitals changed: Windows says that name is taken, by itself)
        let same = to.to_string_lossy().to_lowercase() == what.to_string_lossy().to_lowercase();
        let to = if same { to } else { free(&to) };
        rename(what, &to)?;
        Ok((to.clone(), Undo::Moved { from: what.into(), to }))
    }

    pub fn new_folder(&self, dir: &Path, name: &str) -> Result<(PathBuf, Undo), String> {
        self.may(dir).map_err(str::to_string)?;
        let to = free(&dir.join(clean(name).ok_or("bad name")?));
        std::fs::create_dir(&to).map_err(nice)?;
        Ok((to.clone(), Undo::Folder(to)))
    }

    /// Into the Recycle Bin, where you can take it back from.
    pub fn bin(&self, what: &Path) -> Result<(), String> {
        self.may_take(what).map_err(str::to_string)?;
        recycle(what)
    }

    /// Packs these into one zip in `dir`. `progress`: 0..1.
    pub fn zip(&self, what: &[PathBuf], dir: &Path, name: Option<&str>, progress: &mut dyn FnMut(f32)) -> Result<(PathBuf, Undo), String> {
        self.may(dir).map_err(str::to_string)?;
        for w in what {
            self.may_copy(w).map_err(str::to_string)?;
        }
        let first = what.first().ok_or("nothing")?;
        let stem = match name.and_then(clean) {
            Some(n) => n.strip_suffix(".zip").map(str::to_string).unwrap_or(n),
            None if what.len() == 1 && first.is_dir() => first.file_name().ok_or("odd")?.to_string_lossy().into_owned(),
            None if what.len() == 1 => first.file_stem().ok_or("odd")?.to_string_lossy().into_owned(),
            None => "Archive".into(),
        };
        let to = free(&dir.join(format!("{stem}.zip")));
        // (made new here, or not at all: only what he made himself is cleared away)
        let file = std::fs::OpenOptions::new().write(true).create_new(true).open(&to).map_err(nice)?;
        if let Err(e) = zip_all(what, file, progress) {
            drop_new(&to);
            return Err(e);
        }
        Ok((to.clone(), Undo::Made(to)))
    }

    /// Unpacks an archive into a new folder of its name in `dir`. Zips are read here; the others by
    /// Windows' own tar, which also refuses names that lead out of that folder.
    pub fn unzip(&self, what: &Path, dir: &Path) -> Result<(PathBuf, Undo), String> {
        use std::os::windows::process::CommandExt;
        self.may(what).map_err(str::to_string)?;
        self.may(dir).map_err(str::to_string)?;
        let ext = what.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if !matches!(ext.as_str(), "zip" | "7z" | "rar" | "tar" | "gz" | "tgz" | "xz" | "bz2") {
            return Err("not an archive".into());
        }
        let to = free(&dir.join(what.file_stem().ok_or("odd")?));
        std::fs::create_dir(&to).map_err(nice)?;
        if ext == "zip" {
            if let Err(e) = unzip_all(what, &to) {
                drop_new(&to);
                return Err(e);
            }
            return Ok((to.clone(), Undo::Made(to)));
        }
        let tar = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32\\tar.exe");
        let mut job = std::process::Command::new(tar).arg("-xf").arg(what).arg("-C").arg(&to).creation_flags(0x0800_0000).stdin(std::process::Stdio::null()).spawn().map_err(nice)?;
        let ok = loop {
            if STOP.load(Ordering::Relaxed) {
                let _ = job.kill();
                let _ = job.wait();
                drop_new(&to);
                return Err("stopped".into());
            }
            match job.try_wait().map_err(nice)? {
                Some(s) => break s.success(),
                None => std::thread::sleep(Duration::from_millis(60)),
            }
        };
        if !ok {
            drop_new(&to);
            return Err("broken archive".into());
        }
        Ok((to.clone(), Undo::Made(to)))
    }

    /// Takes one thing back.
    pub fn undo(&self, u: &Undo) -> Result<(), String> {
        match u {
            Undo::Moved { from, to } => {
                self.may_take(to).map_err(str::to_string)?;
                if from.exists() && real(from) != real(to) {
                    return Err("taken".into());
                }
                rename(to, from)
            }
            // (you may have worked on it since: the bin, not gone)
            Undo::Made(p) if p.exists() => self.bin(p),
            Undo::Made(_) => Ok(()),
            Undo::Folder(p) => {
                self.may_take(p).map_err(str::to_string)?;
                let _ = std::fs::remove_dir(p); // (does nothing when there is something in it)
                Ok(())
            }
            Undo::Binned(_) => Err("in the bin".into()),
        }
    }
}

// ------------------------------------------------------------------ names

/// Lower case, without accents or signs: "Été_2024-final" is "ete 2024 final".
pub fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.to_lowercase().chars() {
        let c = match c {
            'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' => 'a',
            'ç' => 'c',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ñ' => 'n',
            'ò' | 'ó' | 'ô' | 'ö' | 'õ' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            // (accents written apart, as on a Mac)
            '\u{300}'..='\u{36f}' => continue,
            c if c.is_alphanumeric() => c,
            _ => ' ',
        };
        if c != ' ' || !out.ends_with(' ') {
            out.push(c);
        }
    }
    out.trim().to_string()
}

struct Query {
    whole: String,
    words: Vec<String>,
}

impl Query {
    fn new(s: &str) -> Query {
        let whole = plain(s);
        Query { words: whole.split(' ').filter(|w| !w.is_empty()).map(String::from).collect(), whole }
    }

    /// How well a name fits: 100 exactly, 95 without its extension, 80 and less when it holds
    /// every word, 60 when it is only nearly that.
    fn fits(&self, p: &Path) -> Option<u32> {
        if self.whole.is_empty() {
            return None;
        }
        let name = plain(&p.file_name()?.to_string_lossy());
        if name == self.whole {
            return Some(100);
        }
        let stem = plain(&p.file_stem()?.to_string_lossy());
        if stem == self.whole {
            return Some(95);
        }
        let has: Vec<&str> = name.split(' ').collect();
        if self.words.iter().all(|w| has.contains(&w.as_str())) {
            return Some(80 - (has.len() - self.words.len().min(has.len())).min(10) as u32);
        }
        if self.words.iter().all(|w| w.len() >= 3 && name.contains(w.as_str())) {
            return Some(65);
        }
        let near = if self.whole.chars().count() >= 8 { 2 } else { 1 };
        (self.whole.chars().count() >= 4 && (apart(&stem, &self.whole) <= near || apart(&name, &self.whole) <= near)).then_some(60)
    }
}

/// How well what you said fits a name (an app's): 100 is exactly.
pub fn fits(said: &str, name: &str) -> Option<u32> {
    Query::new(said).fits(Path::new(name))
}

/// How many letters two names differ by.
fn apart(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().abs_diff(b.len()) > 2 {
        return 9;
    }
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut last = row[0];
        row[0] = i;
        for j in 1..=b.len() {
            let v = (row[j] + 1).min(row[j - 1] + 1).min(last + (a[i - 1] != b[j - 1]) as usize);
            last = std::mem::replace(&mut row[j], v);
        }
    }
    row[b.len()]
}

/// Only those that fit as well as the best one.
pub fn best(mut v: Vec<Hit>) -> Vec<Hit> {
    let top = v.iter().map(|h| h.score).max().unwrap_or(0);
    v.retain(|h| h.score == top);
    v
}

/// A name Windows takes, or none.
pub fn clean(name: &str) -> Option<String> {
    let n: String = name.trim().chars().filter(|c| !c.is_control() && !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')).take(120).collect();
    let n = n.trim().trim_end_matches('.').trim().to_string();
    let base = n.split('.').next().unwrap_or("").trim().to_uppercase();
    let device = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL") || (base.len() == 4 && (base.starts_with("COM") || base.starts_with("LPT")) && base.ends_with(|c: char| c.is_ascii_digit()));
    (!n.is_empty() && !n.starts_with('.') && !device).then_some(n)
}

/// This path, or "name (2)"... when it is taken.
pub fn free(p: &Path) -> PathBuf {
    if std::fs::symlink_metadata(p).is_err() {
        return p.into();
    }
    let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    (2..).map(|i| p.with_file_name(format!("{stem} ({i}){ext}"))).find(|p| std::fs::symlink_metadata(p).is_err()).unwrap()
}

/// Where a path really leads (of something that isn't there yet: its folder does).
fn real(p: &Path) -> Option<PathBuf> {
    let tidy = |p: PathBuf| {
        let s = p.to_string_lossy();
        match s.strip_prefix(r"\\?\UNC\") {
            Some(r) => PathBuf::from(format!(r"\\{r}")),
            None => PathBuf::from(s.strip_prefix(r"\\?\").unwrap_or(&s)),
        }
    };
    if let Ok(r) = std::fs::canonicalize(p) {
        return Some(tidy(r));
    }
    let dir = std::fs::canonicalize(p.parent()?).ok()?;
    Some(tidy(dir).join(p.file_name()?))
}

/// Is `p` inside `root` (or the same)?
fn under(p: &Path, root: &Path) -> bool {
    let low = |p: &Path| PathBuf::from(p.to_string_lossy().to_lowercase());
    low(p).starts_with(low(root))
}

/// What is in a folder: (path, is it a folder), without what Windows hides, or links.
fn list(dir: &Path) -> Vec<(PathBuf, bool)> {
    let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
    rd.flatten()
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            let dot = e.file_name().to_string_lossy().starts_with('.');
            if dot || m.file_attributes() & (HIDDEN | SYSTEM) != 0 || m.file_type().is_symlink() {
                return None;
            }
            Some((e.path(), m.is_dir()))
        })
        .collect()
}

// ------------------------------------------------------------------ the work

fn nice(e: std::io::Error) -> String {
    match e.raw_os_error() {
        Some(32 | 33) => "in use".into(),
        Some(5) => "not allowed".into(),
        Some(112 | 39) => "disk full".into(),
        Some(2 | 3) => "gone".into(),
        Some(80 | 183) => "taken".into(),
        Some(206) => "name too long".into(),
        _ => e.to_string(),
    }
}

fn wide(p: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    p.as_os_str().encode_wide().chain([0]).collect()
}

/// Moves it, never over something else. To another drive: copied, then the first one binned.
fn rename(from: &Path, to: &Path) -> Result<(), String> {
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{MoveFileExW, MOVE_FILE_FLAGS};
    let (a, b) = (wide(from), wide(to));
    match unsafe { MoveFileExW(PCWSTR(a.as_ptr()), PCWSTR(b.as_ptr()), MOVE_FILE_FLAGS(0)) } {
        Ok(()) => Ok(()),
        // ERROR_NOT_SAME_DEVICE
        Err(e) if e.code().0 as u32 & 0xffff == 17 => {
            LINKS.store(0, Ordering::Relaxed);
            copy_whole(from, to)?;
            // the first one only goes when the second is complete
            if LINKS.swap(0, Ordering::Relaxed) > 0 || recycle(from).is_err() {
                return Err("only copied".into());
            }
            Ok(())
        }
        Err(e) => Err(nice(std::io::Error::from_raw_os_error((e.code().0 as u32 & 0xffff) as i32))),
    }
}

/// All of it, or nothing: half a copy is cleared away (never something he didn't make).
fn copy_whole(from: &Path, to: &Path) -> Result<(), String> {
    let mut made = false;
    copy(from, to, &mut made).inspect_err(|_| {
        if made {
            drop_new(to);
        }
    })
}

/// `made`: the folder `to` is his own work.
fn copy(from: &Path, to: &Path, made: &mut bool) -> Result<(), String> {
    if STOP.load(Ordering::Relaxed) {
        return Err("stopped".into());
    }
    let m = std::fs::symlink_metadata(from).map_err(nice)?;
    if m.file_type().is_symlink() {
        LINKS.fetch_add(1, Ordering::Relaxed);
        return Ok(()); // (a link leads elsewhere: not part of it)
    }
    if m.is_dir() {
        std::fs::create_dir(to).map_err(nice)?;
        *made = true;
        for e in std::fs::read_dir(from).map_err(nice)? {
            let e = e.map_err(nice)?;
            copy(&e.path(), &to.join(e.file_name()), made)?;
        }
        return Ok(());
    }
    // (Windows' own copy, told to fail when the name is taken; it clears away its own half copies)
    use windows::core::PCWSTR;
    let (a, b) = (wide(from), wide(to));
    unsafe { windows::Win32::Storage::FileSystem::CopyFileW(PCWSTR(a.as_ptr()), PCWSTR(b.as_ptr()), true) }
        .map_err(|e| nice(std::io::Error::from_raw_os_error((e.code().0 as u32 & 0xffff) as i32)))
}

/// Something he was just making and didn't finish.
fn drop_new(p: &Path) {
    let _ = if p.is_dir() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) };
}

fn recycle(p: &Path) -> Result<(), String> {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::*;
    // only the PC's own disks have a bin: on a USB stick or a network drive it would be gone
    let root: PathBuf = p.components().take(2).collect();
    let root = wide(&root);
    let root = PCWSTR(root.as_ptr());
    if unsafe { windows::Win32::Storage::FileSystem::GetDriveTypeW(root) } != 3 {
        return Err("no bin".into());
    }
    let count = || {
        let mut i = SHQUERYRBINFO { cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
        unsafe { SHQueryRecycleBinW(root, &mut i) }.ok().map(|_| i.i64NumItems)
    };
    let before = count();
    let mut from = wide(p);
    from.push(0);
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(from.as_ptr()),
        // (WANTNUKEWARNING: where there is no bin, Windows asks you before it is gone for good)
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI | FOF_WANTNUKEWARNING).0 as u16,
        ..Default::default()
    };
    let r = unsafe { SHFileOperationW(&mut op) };
    if r != 0 || op.fAnyOperationsAborted.as_bool() || p.exists() {
        return Err(if r == 32 || r == 5 { "in use".into() } else { "the bin refused it".to_string() });
    }
    // (too big for the bin: Windows asked you, and you said yes)
    if before.is_some() && count() == before {
        return Err("gone for good".into());
    }
    Ok(())
}

/// Every file and folder in these, with its name in the archive.
fn gather(what: &[PathBuf]) -> Result<Vec<(PathBuf, String, u64, bool)>, String> {
    fn add(p: &Path, name: String, out: &mut Vec<(PathBuf, String, u64, bool)>) -> Result<(), String> {
        let m = std::fs::symlink_metadata(p).map_err(nice)?;
        if m.file_type().is_symlink() {
            LINKS.fetch_add(1, Ordering::Relaxed);
            return Ok(());
        }
        if m.is_dir() {
            out.push((p.into(), format!("{name}/"), 0, true));
            for e in std::fs::read_dir(p).map_err(nice)? {
                let e = e.map_err(nice)?;
                add(&e.path(), format!("{name}/{}", e.file_name().to_string_lossy()), out)?;
            }
        } else {
            out.push((p.into(), name, m.len(), false));
        }
        Ok(())
    }
    let mut out = Vec::new();
    let mut used = HashSet::new();
    for w in what {
        let base = w.file_name().ok_or("odd")?.to_string_lossy().into_owned();
        // (two of the same name, from two folders)
        let name = (1..).map(|i| if i == 1 { base.clone() } else { format!("{i} {base}") }).find(|n| !used.contains(&n.to_lowercase())).unwrap();
        used.insert(name.to_lowercase());
        add(w, name, &mut out)?;
    }
    Ok(out)
}

/// A plain zip, as every computer opens it: up to 4 GB and 65,000 files.
fn zip_all(what: &[PathBuf], to: std::fs::File, progress: &mut dyn FnMut(f32)) -> Result<(), String> {
    let all = gather(what)?;
    let total: u64 = all.iter().map(|a| a.2).sum();
    if total > 4_000_000_000 || all.len() > 65_000 {
        return Err("too big".into());
    }
    let mut out = std::io::BufWriter::new(to);
    let (mut index, mut done, mut at) = (Vec::new(), 0u64, 0u64);
    let mut buf = vec![0u8; 256 * 1024];
    for (path, name, size, dir) in &all {
        let (time, date) = dos_time(path);
        let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        // (already packed: squeezing it again only takes time)
        let packed = matches!(ext.as_str(), "zip" | "7z" | "rar" | "gz" | "jpg" | "jpeg" | "png" | "webp" | "mp3" | "mp4" | "mkv" | "mov" | "docx" | "xlsx" | "pptx");
        let method: u16 = if *dir || *size == 0 || packed { 0 } else { 8 };
        let head = |crc: u32, small: u32, big: u32| {
            let mut h = Vec::with_capacity(26);
            for v in [20u16, 0x800, method, time, date] {
                h.extend(v.to_le_bytes());
            }
            for v in [crc, small, big] {
                h.extend(v.to_le_bytes());
            }
            h.extend((name.len() as u16).to_le_bytes());
            h.extend(0u16.to_le_bytes());
            h
        };
        let start = at;
        out.write_all(b"PK\x03\x04").and_then(|_| out.write_all(&head(0, 0, 0))).and_then(|_| out.write_all(name.as_bytes())).map_err(nice)?;
        let (mut crc, mut small, mut big) = (0, 0u64, 0u64);
        if !dir {
            let mut f = std::fs::File::open(path).map_err(nice)?;
            let mut sum = flate2::Crc::new();
            let mut pour = |w: &mut dyn Write, big: &mut u64| -> Result<(), String> {
                loop {
                    if STOP.load(Ordering::Relaxed) {
                        return Err("stopped".into());
                    }
                    let n = f.read(&mut buf).map_err(nice)?;
                    if n == 0 {
                        return Ok(());
                    }
                    sum.update(&buf[..n]);
                    w.write_all(&buf[..n]).map_err(nice)?;
                    *big += n as u64;
                    done += n as u64;
                    progress(done as f32 / total.max(1) as f32);
                }
            };
            if method == 8 {
                let mut z = flate2::write::DeflateEncoder::new(&mut out, flate2::Compression::default());
                pour(&mut z, &mut big)?;
                small = { z.try_finish().map_err(nice)?; z.total_out() };
            } else {
                pour(&mut out, &mut big)?;
                small = big;
            }
            crc = sum.sum();
        }
        at = start + 30 + name.len() as u64 + small;
        if at > u32::MAX as u64 || big > u32::MAX as u64 {
            return Err("too big".into()); // (it grew meanwhile)
        }
        let head = head(crc, small as u32, big as u32);
        out.seek(SeekFrom::Start(start + 4)).and_then(|_| out.write_all(&head)).and_then(|_| out.seek(SeekFrom::Start(at))).map_err(nice)?;
        index.extend(b"PK\x01\x02");
        index.extend(20u16.to_le_bytes());
        index.extend(&head);
        index.extend([0u8; 6]);
        index.extend((if *dir { 0x10u32 } else { 0 }).to_le_bytes());
        index.extend((start as u32).to_le_bytes());
        index.extend(name.as_bytes());
    }
    out.write_all(&index).map_err(nice)?;
    let n = (all.len() as u16).to_le_bytes();
    let mut end = b"PK\x05\x06\0\0\0\0".to_vec();
    end.extend(n);
    end.extend(n);
    end.extend((index.len() as u32).to_le_bytes());
    end.extend((at as u32).to_le_bytes());
    end.extend([0, 0]);
    out.write_all(&end).and_then(|_| out.flush()).map_err(nice)
}

/// Where a name in an archive goes, inside `dir` and nowhere else.
fn inside(dir: &Path, name: &str) -> Option<PathBuf> {
    let mut to = dir.to_path_buf();
    let mut any = false;
    for part in name.split(['/', '\\']).filter(|p| !p.is_empty() && *p != ".") {
        let drive = !any && part.len() == 2 && part.ends_with(':');
        if part == ".." || drive {
            return None;
        }
        // (what Windows can't write in a name is left out; ".gitignore" is fine in there)
        let (dot, rest) = part.strip_prefix('.').map_or(("", part), |r| (".", r));
        to.push(format!("{dot}{}", clean(rest).unwrap_or_else(|| "_".into())));
        any = true;
    }
    (any && !name.starts_with(['/', '\\'])).then_some(to)
}

/// A name from an older zip, in the letters DOS used.
fn oem(raw: &[u8]) -> String {
    use windows::Win32::Globalization::*;
    let mut b = vec![0u16; raw.len() + 1];
    let n = unsafe { MultiByteToWideChar(CP_OEMCP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), raw, Some(&mut b)) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

/// Reads a zip into the (new, empty) folder `to`.
fn unzip_all(what: &Path, to: &Path) -> Result<(), String> {
    const BAD: &str = "broken archive";
    let mut f = std::fs::File::open(what).map_err(nice)?;
    let len = f.metadata().map_err(nice)?.len();
    let u16at = |b: &[u8], i: usize| b.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]])).ok_or(BAD);
    let u32at = |b: &[u8], i: usize| b.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).ok_or(BAD);
    // the end of it says where the list of files is
    let tail = len.min(66_000);
    let mut b = Vec::new();
    f.seek(SeekFrom::Start(len - tail)).and_then(|_| f.read_to_end(&mut b)).map_err(nice)?;
    let end = b.windows(4).rposition(|w| w == b"PK\x05\x06").ok_or(BAD)?;
    let (n, size, at) = (u16at(&b, end + 10)?, u32at(&b, end + 12)? as u64, u32at(&b, end + 16)? as u64);
    if n == u16::MAX || at == u32::MAX as u64 {
        return Err("too big".into());
    }
    if at + size > len {
        return Err(BAD.into());
    }
    let mut index = vec![0; size as usize];
    f.seek(SeekFrom::Start(at)).and_then(|_| f.read_exact(&mut index)).map_err(nice)?;
    let (mut i, mut total) = (0, 0u64);
    for _ in 0..n {
        if index.get(i..i + 4) != Some(b"PK\x01\x02") {
            return Err(BAD.into());
        }
        let (flags, method, crc) = (u16at(&index, i + 8)?, u16at(&index, i + 10)?, u32at(&index, i + 16)?);
        let (small, big) = (u32at(&index, i + 20)? as u64, u32at(&index, i + 24)? as u64);
        let (nl, el, cl) = (u16at(&index, i + 28)? as usize, u16at(&index, i + 30)? as usize, u16at(&index, i + 32)? as usize);
        let start = u32at(&index, i + 42)? as u64;
        let raw = index.get(i + 46..i + 46 + nl).ok_or(BAD)?;
        let name = std::str::from_utf8(raw).map(str::to_string).unwrap_or_else(|_| oem(raw));
        i += 46 + nl + el + cl;
        if flags & 1 != 0 {
            return Err("locked archive".into());
        }
        total += big;
        if big == u32::MAX as u64 || small == u32::MAX as u64 || total > 50_000_000_000 {
            return Err("too big".into());
        }
        let path = inside(to, &name).ok_or("unsafe archive")?;
        if name.ends_with(['/', '\\']) {
            std::fs::create_dir_all(&path).map_err(nice)?;
            continue;
        }
        std::fs::create_dir_all(path.parent().ok_or(BAD)?).map_err(nice)?;
        let mut head = [0u8; 30];
        f.seek(SeekFrom::Start(start)).and_then(|_| f.read_exact(&mut head)).map_err(|_| BAD)?;
        if &head[..4] != b"PK\x03\x04" {
            return Err(BAD.into());
        }
        let skip = u16at(&head, 26)? as i64 + u16at(&head, 28)? as i64;
        f.seek(SeekFrom::Current(skip)).map_err(nice)?;
        let part = std::io::Read::by_ref(&mut f).take(small);
        // (never more than it said it holds)
        let mut from: Box<dyn Read> = match method {
            0 => Box::new(part.take(big)),
            8 => Box::new(flate2::read::DeflateDecoder::new(part).take(big)),
            _ => return Err("unknown archive".into()),
        };
        let mut out = std::fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(nice)?;
        let mut sum = flate2::Crc::new();
        let mut buf = vec![0u8; 256 * 1024];
        loop {
            if STOP.load(Ordering::Relaxed) {
                return Err("stopped".into());
            }
            let n = from.read(&mut buf).map_err(|_| BAD)?;
            if n == 0 {
                break;
            }
            sum.update(&buf[..n]);
            out.write_all(&buf[..n]).map_err(nice)?;
        }
        if sum.sum() != crc {
            return Err(BAD.into());
        }
    }
    Ok(())
}

/// When it was last changed, as zips write it (local time).
fn dos_time(p: &Path) -> (u16, u16) {
    use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
    let Ok(t) = std::fs::metadata(p).map(|m| m.last_write_time()) else { return (0, 0x21) };
    let (f, mut u, mut s) = (FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 }, SYSTEMTIME::default(), SYSTEMTIME::default());
    if unsafe { FileTimeToSystemTime(&f, &mut u).and_then(|_| SystemTimeToTzSpecificLocalTime(None, &u, &mut s)) }.is_err() || !(1980..2107).contains(&s.wYear) {
        return (0, 0x21);
    }
    (s.wHour << 11 | s.wMinute << 5 | s.wSecond / 2, (s.wYear - 1980) << 9 | s.wMonth << 5 | s.wDay)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A make-believe home, gone at the end.
    struct Home(PathBuf, Hands);

    impl Home {
        fn new(name: &str) -> Home {
            let dir = std::env::temp_dir().join(format!("momo-hands-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            for d in ["Desktop", "Downloads", "Documents/School", "Pictures", "Videos", "Music", "AppData/Local", ".ssh"] {
                std::fs::create_dir_all(dir.join(d)).unwrap();
            }
            Home(dir.clone(), Hands::at(dir))
        }
        fn put(&self, p: &str, text: &str) -> PathBuf {
            let p = self.0.join(p);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, text).unwrap();
            p
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn finds_by_name_the_way_people_say_it() {
        let h = Home::new("find");
        let a = h.put("Downloads/Rapport_Été-2024.pdf", "a");
        h.put("Downloads/other.txt", "b");
        let b = h.put("Documents/School/maths homework.docx", "c");
        assert_eq!(h.1.find("rapport ete 2024", None, None)[0], Hit { path: a.clone(), score: 95 });
        assert_eq!(h.1.find("rapport ete 2024.pdf", None, None)[0].score, 100);
        assert_eq!(h.1.find("maths homework", None, None)[0].path, b);
        assert_eq!(h.1.find("homework", None, None)[0].path, b);
        assert_eq!(h.1.find("othre", None, None).len(), 0);
        assert_eq!(h.1.find("othr", None, None)[0].score, 60);
        assert!(h.1.find("nothing like it", None, None).is_empty());
        // places
        assert_eq!(h.1.place("documents/school")[0].path, h.0.join("Documents").join("School"));
        assert_eq!(h.1.place("School")[0].path, h.0.join("Documents").join("School"));
        assert_eq!(h.1.place("bureau")[0].path, h.0.join("Desktop"));
        assert!(h.1.place("documents/nope").is_empty());
        assert_eq!(h.1.say(&b), "Documents\\School\\maths homework.docx");
        // two alike: both come back, he has to ask
        h.put("Desktop/other.txt", "d");
        assert_eq!(best(h.1.find("other", None, None)).len(), 2);
    }

    #[test]
    fn nothing_is_ever_overwritten_and_all_can_be_undone() {
        let h = Home::new("move");
        let a = h.put("Downloads/a.txt", "new");
        let there = h.put("Documents/a.txt", "old");
        let (to, back) = h.1.move_to(&a, &h.0.join("Documents")).unwrap();
        assert_eq!(to.file_name().unwrap(), "a (2).txt");
        assert_eq!(std::fs::read_to_string(&there).unwrap(), "old");
        assert!(!a.exists());
        h.1.undo(&back).unwrap();
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "new");
        // what stands there again isn't pushed away by an undo
        let (to, back) = h.1.move_to(&a, &h.0.join("Desktop")).unwrap();
        h.put("Downloads/a.txt", "another");
        assert_eq!(h.1.undo(&back), Err("taken".into()));
        assert_eq!(std::fs::read_to_string(&to).unwrap(), "new");
        // renaming keeps the kind of file; only the capitals can change too
        let (r, _) = h.1.rename_to(&to, "Letter").unwrap();
        assert_eq!(r.file_name().unwrap(), "Letter.txt");
        assert_eq!(h.1.rename_to(&r, "letter").unwrap().0.file_name().unwrap(), "letter.txt");
        assert_eq!(h.1.rename_to(&r.with_file_name("letter.txt"), "letter v1.2").unwrap().0.file_name().unwrap(), "letter v1.2.txt");
        // a folder he made stays while there is something of yours in it
        let (f, back) = h.1.new_folder(&h.0, "New").unwrap();
        std::fs::write(f.join("mine.txt"), "m").unwrap();
        h.1.undo(&back).unwrap();
        assert!(f.join("mine.txt").exists());
        std::fs::remove_file(f.join("mine.txt")).unwrap();
        h.1.undo(&back).unwrap();
        assert!(!f.exists());
        // what stands where a copy should go is never cleared away
        std::fs::write(h.0.join("Desktop/there"), "t").unwrap();
        std::fs::create_dir(h.0.join("Desktop/full")).unwrap();
        assert!(copy_whole(&there, &h.0.join("Desktop/there")).is_err());
        assert!(copy_whole(&h.0.join("Documents"), &h.0.join("Desktop/full")).is_err());
        assert!(h.0.join("Desktop/there").exists() && h.0.join("Desktop/full").exists());
        // already there, or into itself
        assert_eq!(h.1.move_to(&there, &h.0.join("Documents")).unwrap_err(), "already there");
        let school = h.0.join("Documents").join("School");
        std::fs::create_dir(school.join("in")).unwrap();
        assert_eq!(h.1.move_to(&school, &school.join("in")).unwrap_err(), "inside itself");
        assert_eq!(h.1.copy_to(&school, &school.join("in")).unwrap_err(), "inside itself");
    }

    #[test]
    fn he_keeps_his_paws_off_what_isnt_yours() {
        let h = Home::new("may");
        for p in ["Desktop", "Documents", ""] {
            assert!(h.1.may_take(&h.0.join(p)).is_err(), "{p}");
        }
        assert!(h.1.may(&h.put(".ssh/key", "k")).is_err());
        assert!(h.1.may(Path::new("C:\\Windows\\notepad.exe")).is_err());
        assert!(h.1.may(Path::new("C:\\")).is_err());
        assert!(h.1.may_take(&h.0.join("Desktop\\..\\..\\..")).is_err());
        assert!(h.1.move_to(&h.put("Desktop/a.txt", "a"), Path::new("C:\\Windows")).is_err());
        let me = Hands::new();
        assert!(me.may(&me.home.join("AppData\\Local")).is_err());
        assert!(me.may_take(&me.home).is_err() && me.may_copy(&me.home).is_err());
        let hid = h.put("Desktop/hid.txt", "h");
        std::process::Command::new("attrib").arg("+h").arg(&hid).status().unwrap();
        assert!(h.1.may(&hid).is_err());
        assert_eq!(clean("a/b\\c:*?.txt").as_deref(), Some("abc.txt"));
        for bad in ["", "..", "...", "CON", "nul.txt", "COM1", ".hidden", "///"] {
            assert_eq!(clean(bad), None, "{bad}");
        }
    }

    #[test]
    fn zips_that_open_again() {
        let h = Home::new("zip");
        let long = "Momo ".repeat(50_000);
        h.put("Documents/School/é ü 日本/notes.txt", &long);
        h.put("Documents/School/empty.txt", "");
        h.put("Documents/School/pic.png", "not really");
        std::fs::create_dir(h.0.join("Documents/School/nothing in it")).unwrap();
        let school = h.0.join("Documents").join("School");
        let mut last = 0.0;
        let (z, back) = h.1.zip(&[school.clone()], &h.0.join("Desktop"), None, &mut |p| last = p).unwrap();
        assert_eq!(z.file_name().unwrap(), "School.zip");
        assert!(last > 0.99 && std::fs::metadata(&z).unwrap().len() < 10_000);
        let (out, _) = h.1.unzip(&z, &h.0.join("Downloads")).unwrap();
        assert_eq!(std::fs::read_to_string(out.join("School/é ü 日本/notes.txt")).unwrap(), long);
        assert_eq!(std::fs::read_to_string(out.join("School/pic.png")).unwrap(), "not really");
        assert!(out.join("School/nothing in it").is_dir() && out.join("School/empty.txt").is_file());
        assert_eq!(back, Undo::Made(z));
        // something that is no archive leaves nothing behind
        let bad = h.put("Desktop/bad.zip", "nope");
        assert!(h.1.unzip(&bad, &h.0.join("Videos")).is_err());
        assert!(list(&h.0.join("Videos")).is_empty());
        // names that lead out of the folder are refused
        let d = Path::new("C:\\x");
        for bad in ["../a", "a/../../b", "/a", "C:\\a", "\\\\pc\\a", ""] {
            assert_eq!(inside(d, bad), None, "{bad}");
        }
        assert_eq!(inside(d, "a/.b/c.txt"), Some(d.join("a").join(".b").join("c.txt")));
        assert_eq!(inside(d, "a:b/nul/what?.txt"), Some(d.join("ab").join("_").join("what.txt")));
        assert_eq!(oem(&[b't', 0x82]), "té");
        // and other programs can read his zips too
        let small = h.put("Pictures/one/plain.txt", &long);
        let (z, _) = h.1.zip(&[small], &h.0.join("Music"), Some("x"), &mut |_| {}).unwrap();
        let t = std::process::Command::new("C:\\Windows\\System32\\tar.exe").arg("-xOf").arg(&z).output().unwrap();
        assert!(t.status.success() && t.stdout == long.as_bytes());
    }
}
