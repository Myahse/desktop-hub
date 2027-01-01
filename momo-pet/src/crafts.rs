//! What Momo can do with a file you put in his paws: make it smaller, make it fit where files
//! may only be so big, cut the background out of a photo, read the words in a picture or a scan,
//! turn a picture into another kind, zip, unzip.
//!
//! All of it with parts Windows brings along (its picture, video and text-reading code) plus one
//! small model for the cut-out (u2netp, inside him). Nothing leaves the PC. Your file is never
//! changed: what he makes is a new one, next to it.

use crate::hands::{free, Hands};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use windows::core::{Interface, HSTRING};
use windows::Foundation::{IPropertyValue, PropertyValue};
use windows::Graphics::Imaging::*;
use windows::Storage::Streams::*;
use windows::Storage::{CreationCollisionOption, FileAccessMode, StorageFile, StorageFolder};

type Res<T> = Result<T, String>;

/// "stop": he drops it
pub static STOP: AtomicBool = AtomicBool::new(false);

/// What people can send without paying on Discord, and what most mail boxes still take.
pub const FITS: u64 = 10 << 20;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Picture,
    Video,
    Sound,
    Pdf,
    Archive,
    Folder,
    /// something with words in it
    Words,
    Other,
    /// several at once
    Many,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Craft {
    Smaller,
    Fit,
    CutOut,
    Enhance,
    Read,
    Convert,
    Zip,
    Unzip,
    /// (he asks first, then his errand does it: tasks.rs)
    Tidy,
    /// for a piece of the screen (snip.rs)
    Copy,
    Save,
    Pin,
    Translate,
}

/// What came of it.
#[derive(Clone, Debug, Default)]
pub struct Made {
    pub ok: bool,
    pub text: String,
    pub files: Vec<PathBuf>,
    pub before: u64,
    pub after: u64,
    /// the words he read
    pub words: Option<String>,
}

fn ext(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

pub fn kind_of(p: &Path) -> Kind {
    if p.is_dir() {
        return Kind::Folder;
    }
    match ext(p).as_str() {
        "png" | "jpg" | "jpeg" | "jfif" | "bmp" | "gif" | "webp" | "heic" | "heif" | "avif" | "tif" | "tiff" => Kind::Picture,
        "mp4" | "mov" | "mkv" | "avi" | "webm" | "wmv" | "m4v" | "3gp" => Kind::Video,
        "mp3" | "wav" | "flac" | "m4a" | "aac" | "wma" | "ogg" | "opus" => Kind::Sound,
        "pdf" => Kind::Pdf,
        "zip" | "7z" | "rar" | "tar" | "gz" | "tgz" => Kind::Archive,
        "txt" | "md" | "csv" | "log" => Kind::Words,
        _ => Kind::Other,
    }
}

pub fn kind(v: &[PathBuf]) -> Kind {
    match v {
        [one] => kind_of(one),
        _ => {
            let k = v.first().map(|p| kind_of(p)).unwrap_or(Kind::Other);
            if k == Kind::Picture && v.iter().all(|p| kind_of(p) == k) { k } else { Kind::Many }
        }
    }
}

/// What he offers for these.
pub fn offers(v: &[PathBuf]) -> Vec<Craft> {
    use Craft::*;
    match kind(v) {
        Kind::Picture if v.len() == 1 => vec![Enhance, CutOut, Smaller, Fit, Read, Convert, Zip],
        Kind::Picture => vec![Enhance, CutOut, Smaller, Convert, Zip],
        Kind::Video => vec![Smaller, Fit, Zip],
        Kind::Sound => vec![Smaller, Fit, Zip],
        Kind::Pdf => vec![Read, Zip],
        Kind::Archive => vec![Unzip],
        Kind::Folder => vec![Tidy, Zip],
        _ => vec![Zip],
    }
}

/// What he offers for a piece of the screen.
pub fn snip_offers(was_cut: bool) -> Vec<Craft> {
    use Craft::*;
    [Copy, Save, Pin, CutOut, Enhance, Read, Translate].into_iter().filter(|c| *c != CutOut || !was_cut).collect()
}

fn t(fr: bool, en: &str, f: &str) -> String {
    if fr { f } else { en }.to_string()
}

pub fn label(c: Craft, v: &[PathBuf], fr: bool) -> (char, String) {
    match c {
        Craft::Smaller => ('\u{E73F}', t(fr, "Smaller", "Réduire")),
        Craft::Fit => ('\u{E724}', t(fr, "Fit 10 MB", "Tenir en 10 Mo")),
        Craft::CutOut => ('\u{E8C6}', t(fr, "Cut out", "Détourer")),
        Craft::Enhance => ('\u{E706}', t(fr, "Enhance", "Améliorer")),
        Craft::Read => ('\u{E8D2}', t(fr, "Read text", "Lire le texte")),
        Craft::Convert => {
            let png = v.first().is_some_and(|p| ext(p) == "png");
            ('\u{E8AB}', if png { t(fr, "Make a JPG", "En JPG") } else { t(fr, "Make a PNG", "En PNG") })
        }
        Craft::Zip => ('\u{F012}', t(fr, "Zip", "Zipper")),
        Craft::Unzip => ('\u{E838}', t(fr, "Unzip", "Dézipper")),
        Craft::Tidy => ('\u{E8CB}', t(fr, "Tidy up", "Ranger")),
        Craft::Copy => ('\u{E8C8}', t(fr, "Copy", "Copier")),
        Craft::Save => ('\u{E74E}', t(fr, "Save", "Enregistrer")),
        Craft::Pin => ('\u{E718}', t(fr, "Pin it", "Épingler")),
        Craft::Translate => ('\u{F2B7}', t(fr, "Translate", "Traduire")),
    }
}

/// What he says while he does it.
pub fn doing(c: Craft, fr: bool) -> String {
    match c {
        Craft::Smaller => t(fr, "Making it smaller", "Je le rends plus petit"),
        Craft::Fit => t(fr, "Making it fit in 10 MB", "Je le fais tenir en 10 Mo"),
        Craft::CutOut => t(fr, "Cutting it out", "Je le découpe"),
        Craft::Enhance => t(fr, "Making it look better", "Je l'embellis"),
        Craft::Read => t(fr, "Reading the text", "Je lis le texte"),
        Craft::Convert => t(fr, "Changing its kind", "Je le convertis"),
        Craft::Zip => t(fr, "Zipping it", "Je le zippe"),
        Craft::Unzip => t(fr, "Unpacking it", "Je le déballe"),
        Craft::Tidy => t(fr, "Tidying up", "Je range"),
        Craft::Copy => t(fr, "Copying it", "Je le copie"),
        Craft::Save => t(fr, "Saving it", "Je l'enregistre"),
        Craft::Pin => t(fr, "Pinning it", "Je l'épingle"),
        Craft::Translate => t(fr, "Translating it", "Je le traduis"),
    }
}

/// "19.6 MB"
pub fn heavy(b: u64, fr: bool) -> String {
    let s = if b >= 1 << 30 {
        format!("{:.1} GB", b as f64 / (1u64 << 30) as f64)
    } else if b >= 1 << 20 {
        format!("{:.1} MB", b as f64 / (1u64 << 20) as f64)
    } else {
        format!("{} KB", (b >> 10).max(1))
    };
    if fr { s.replace('.', ",").replace("GB", "Go").replace("MB", "Mo").replace("KB", "Ko") } else { s }
}

fn weigh(p: &Path) -> u64 {
    std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)
}

pub(crate) fn err(e: windows::core::Error) -> String {
    e.message()
}

/// Next to the file; when he may not write there, in your Downloads.
pub(crate) fn next_to(h: &Hands, p: &Path, what: &str, ext: &str) -> PathBuf {
    let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "file".into());
    let name = format!("{stem} ({what}).{ext}");
    // (a piece of the screen waits with the others until you save it)
    let here = p.parent().filter(|d| crate::snip::mine(p) || h.may(d).is_ok() && !std::fs::metadata(d).is_ok_and(|m| m.permissions().readonly() && !d.is_dir()));
    let dir = here.map(Path::to_path_buf).or_else(|| h.known("downloads")).unwrap_or_else(std::env::temp_dir);
    free(&dir.join(name))
}

/// Does it (on a worker thread). `progress`: 0..1.
pub fn make(c: Craft, v: &[PathBuf], fr: bool, progress: &mut dyn FnMut(f32)) -> Made {
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    }
    STOP.store(false, Ordering::SeqCst);
    crate::hands::STOP.store(false, Ordering::SeqCst);
    let h = Hands::new();
    let before: u64 = v.iter().map(|p| weigh(p)).sum();
    let mut files: Vec<PathBuf> = vec![];
    let mut words = String::new();
    let mut wrong: Option<String> = None;
    // (what was already as small as it gets)
    let mut same = 0;
    let dir = || v[0].parent().map(Path::to_path_buf).unwrap_or_default();
    match c {
        Craft::Copy => {
            let done = open(&v[0]).and_then(|s| load(&s, 16000)).and_then(|x| pack(&x, None).map(|b| (x, b))).is_ok_and(|(x, b)| crate::paste::put_picture(&x, &b));
            return Made { ok: done, text: if done { t(fr, "Copied! Paste it where you like.", "Copié ! Colle-le où tu veux.") } else { t(fr, "Another app holds the clipboard. Try again!", "Une autre appli tient le presse-papiers. Réessaie !") }, ..Default::default() };
        }
        Craft::Save => match crate::snip::keep_as().ok_or(String::new()).and_then(|to| std::fs::copy(&v[0], &to).map(|_| to).map_err(|e| e.to_string())) {
            Ok(to) => return Made { ok: true, text: t(fr, "Saved with your screenshots", "Enregistré avec tes captures d'écran"), files: vec![to], ..Default::default() },
            Err(_) => return Made { text: t(fr, "I couldn't save it. Is your disk full?", "Je n'ai pas pu l'enregistrer. Ton disque est plein ?"), ..Default::default() },
        },
        Craft::Translate => return translate(&v[0], fr, progress),
        Craft::Zip => match h.zip(v, &dir(), None, progress) {
            Ok((p, _)) => files.push(p),
            Err(e) => wrong = Some(crate::tasks::why(&e, fr)),
        },
        Craft::Unzip => match h.unzip(&v[0], &dir()) {
            Ok((p, _)) => files.push(p),
            Err(e) => wrong = Some(crate::tasks::why(&e, fr)),
        },
        _ => {
            for (i, p) in v.iter().enumerate() {
                if STOP.load(Ordering::SeqCst) {
                    wrong = Some("stopped".into());
                    break;
                }
                let n = v.len() as f32;
                let mut bar = |x: f32| progress((i as f32 + x) / n);
                bar(0.02);
                let got = match (c, kind_of(p)) {
                    (Craft::Smaller | Craft::Fit, Kind::Picture) => smaller_picture(&h, p, c == Craft::Fit, fr),
                    (Craft::Smaller | Craft::Fit, Kind::Video) => smaller_film(&h, p, c == Craft::Fit, true, fr, &mut bar),
                    (Craft::Smaller | Craft::Fit, Kind::Sound) => smaller_film(&h, p, c == Craft::Fit, false, fr, &mut bar),
                    (Craft::CutOut, _) => cut_out(&h, p, fr),
                    (Craft::Enhance, Kind::Picture) => crate::enhance::picture(&h, p, fr),
                    (Craft::Convert, _) => convert(&h, p, fr),
                    (Craft::Read, k) => match read(p, k == Kind::Pdf, &mut bar) {
                        Ok(s) => {
                            words += &s;
                            continue;
                        }
                        Err(e) => Err(e),
                    },
                    _ => Err(t(fr, "I can't do that with this kind of file", "je ne sais pas faire ça avec ce genre de fichier")),
                };
                match got {
                    Ok(Some(p)) => files.push(p),
                    Ok(None) => same += 1,
                    Err(e) => wrong = Some(e),
                }
            }
        }
    }
    progress(1.0);
    let after: u64 = files.iter().map(|p| weigh(p)).sum();
    if c == Craft::Read && wrong.is_none() {
        let words = words.trim().to_string();
        let ok = !words.is_empty();
        return Made { ok, text: if ok { t(fr, "Here's what it says", "Voilà ce qui est écrit") } else { t(fr, "I found no words in it.", "Je n'y ai trouvé aucun mot.") }, words: ok.then_some(words), before, ..Default::default() };
    }
    let text = match (&wrong, files.len(), same) {
        (Some(e), 0, _) if e == "stopped" => t(fr, "Okay, I dropped it. Your file is as it was.", "D'accord, j'ai arrêté. Ton fichier n'a pas changé."),
        (Some(e), 0, _) => t(fr, &format!("That didn't work: {e}. Your file is as it was."), &format!("Ça n'a pas marché : {e}. Ton fichier n'a pas changé.")),
        (None, 0, _) if c == Craft::Fit => t(fr, "It already fits: nothing to do!", "Il tient déjà : rien à faire !"),
        (None, 0, _) => t(fr, "It's already as small as I can get it without spoiling it.", "Il est déjà aussi petit que possible sans l'abîmer."),
        (e, n, s) => {
            let mut x = if n == 1 { t(fr, "Saved in the same folder", "Enregistré dans le même dossier") } else { t(fr, &format!("{n} new files in the same folder"), &format!("{n} nouveaux fichiers dans le même dossier")) };
            // (where he may not write, it went elsewhere)
            if files[0].parent() != v[0].parent() {
                x = t(fr, &format!("Saved in {}", h.say(files[0].parent().unwrap())), &format!("Enregistré dans {}", h.say(files[0].parent().unwrap())));
            }
            if s > 0 || e.is_some() {
                x += &t(fr, &format!(" ({} left as they were)", v.len() - n), &format!(" ({} laissés tels quels)", v.len() - n));
            }
            x
        }
    };
    Made { ok: !files.is_empty() || same > 0 && wrong.is_none(), text, before, after, files, words: None }
}

// ------------------------------------------------------------------ pictures

/// A picture: width, height, BGRA (not multiplied).
pub(crate) struct Pic {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
}

pub(crate) fn open(p: &Path) -> windows::core::Result<IRandomAccessStream> {
    FileRandomAccessStream::OpenAsync(&HSTRING::from(p.as_os_str()), FileAccessMode::Read)?.get()?.cast()
}

/// Upright, at most `most` pixels on its long side.
pub(crate) fn load(s: &IRandomAccessStream, most: u32) -> windows::core::Result<Pic> {
    let d = BitmapDecoder::CreateAsync(s)?.get()?;
    let (w, h) = (d.PixelWidth()?, d.PixelHeight()?);
    let k = (most as f64 / w.max(h) as f64).min(1.0);
    let f = BitmapTransform::new()?;
    if k < 1.0 {
        f.SetScaledWidth(((w as f64 * k).round() as u32).max(1))?;
        f.SetScaledHeight(((h as f64 * k).round() as u32).max(1))?;
        f.SetInterpolationMode(BitmapInterpolationMode::Fant)?;
    }
    let px = d.GetPixelDataTransformedAsync(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Straight, &f, ExifOrientationMode::RespectExifOrientation, ColorManagementMode::ColorManageToSRgb)?.get()?.DetachPixelData()?;
    let (mut w, mut h) = if k < 1.0 { (f.ScaledWidth()?, f.ScaledHeight()?) } else { (w, h) };
    // (turned on its side by the camera)
    if (d.OrientedPixelWidth()? > d.OrientedPixelHeight()?) != (d.PixelWidth()? > d.PixelHeight()?) {
        std::mem::swap(&mut w, &mut h);
    }
    Ok(Pic { w, h, px: px.to_vec() })
}

fn bytes(s: &IRandomAccessStream) -> windows::core::Result<Vec<u8>> {
    let n = s.Size()? as u32;
    let r = DataReader::CreateDataReader(&s.GetInputStreamAt(0)?)?;
    r.LoadAsync(n)?.get()?;
    let mut v = vec![0u8; n as usize];
    r.ReadBytes(&mut v)?;
    Ok(v)
}

/// As a JPG (`quality` 0..1) or a PNG.
pub(crate) fn pack(p: &Pic, quality: Option<f32>) -> windows::core::Result<Vec<u8>> {
    let s: IRandomAccessStream = InMemoryRandomAccessStream::new()?.cast()?;
    let e = match quality {
        Some(q) => {
            let set = BitmapPropertySet::new()?;
            let v = PropertyValue::CreateSingle(q)?;
            set.Insert(&HSTRING::from("ImageQuality"), &BitmapTypedValue::Create(&v.cast::<IPropertyValue>()?, windows::Foundation::PropertyType::Single)?)?;
            BitmapEncoder::CreateWithEncodingOptionsAsync(BitmapEncoder::JpegEncoderId()?, &s, &set)?.get()?
        }
        None => BitmapEncoder::CreateAsync(BitmapEncoder::PngEncoderId()?, &s)?.get()?,
    };
    let alpha = if quality.is_some() { BitmapAlphaMode::Ignore } else { BitmapAlphaMode::Straight };
    e.SetPixelData(BitmapPixelFormat::Bgra8, alpha, p.w, p.h, 96.0, 96.0, &p.px)?;
    e.FlushAsync()?.get()?;
    bytes(&s)
}

/// On white where it was see-through.
fn on_white(p: &mut Pic) {
    for c in p.px.chunks_exact_mut(4).filter(|c| c[3] < 255) {
        let a = c[3] as u32;
        for v in &mut c[..3] {
            *v = ((*v as u32 * a + 255 * (255 - a)) / 255) as u8;
        }
        c[3] = 255;
    }
}

pub(crate) fn save(to: &Path, b: &[u8]) -> Res<()> {
    std::fs::write(to, b).map_err(|e| {
        let _ = std::fs::remove_file(to);
        e.to_string()
    })
}

fn smaller_picture(h: &Hands, p: &Path, fit: bool, fr: bool) -> Res<Option<PathBuf>> {
    let was = weigh(p);
    if fit && was <= FITS {
        return Ok(None);
    }
    let s = open(p).map_err(err)?;
    let full = load(&s, if fit { 8000 } else { 2560 }).map_err(err)?;
    let clear = full.px.chunks_exact(4).any(|c| c[3] < 250);
    let room = if fit { FITS } else { was * 9 / 10 };
    // (a see-through picture stays one)
    let tries: &[(u32, f32)] = if fit { &[(8000, 0.9), (4000, 0.85), (3000, 0.8), (2000, 0.75), (1400, 0.7)] } else { &[(2560, 0.8), (2560, 0.7), (1920, 0.7), (1400, 0.7)] };
    for (most, q) in tries {
        let mut x = if *most >= full.w.max(full.h) { Pic { w: full.w, h: full.h, px: full.px.clone() } } else { load(&s, *most).map_err(err)? };
        if !clear {
            on_white(&mut x);
        }
        let b = pack(&x, (!clear).then_some(*q)).map_err(err)?;
        if (b.len() as u64) < room {
            let to = next_to(h, p, &if fit { t(fr, "fits 10 MB", "tient en 10 Mo") } else { t(fr, "small", "petit") }, if clear { "png" } else { "jpg" });
            save(&to, &b)?;
            return Ok(Some(to));
        }
        if STOP.load(Ordering::SeqCst) {
            return Err("stopped".into());
        }
    }
    if fit { Err(t(fr, "it stays too big", "il reste trop gros")) } else { Ok(None) }
}

fn convert(h: &Hands, p: &Path, fr: bool) -> Res<Option<PathBuf>> {
    let png = ext(p) == "png";
    let mut x = load(&open(p).map_err(err)?, 16000).map_err(err)?;
    if png {
        on_white(&mut x);
    }
    let b = pack(&x, png.then_some(0.92)).map_err(err)?;
    let _ = fr;
    let to = {
        let e = if png { "jpg" } else { "png" };
        let q = next_to(h, p, "x", e);
        free(&q.with_file_name(format!("{}.{e}", p.file_stem().unwrap_or_default().to_string_lossy())))
    };
    save(&to, &b)?;
    Ok(Some(to))
}

// ------------------------------------------------------------------ the cut-out

const SIDE: usize = 320;

/// What stands out in it, 0..1, `SIDE` by `SIDE`.
fn subject(p: &Pic) -> windows::core::Result<Vec<f32>> {
    use windows::AI::MachineLearning::*;
    static MODEL: &[u8] = include_bytes!("cutout.onnx");
    let s = InMemoryRandomAccessStream::new()?;
    let w = DataWriter::CreateDataWriter(&s)?;
    w.WriteBytes(MODEL)?;
    w.StoreAsync()?.get()?;
    w.DetachStream()?;
    s.Seek(0)?;
    let model = LearningModel::LoadFromStream(&RandomAccessStreamReference::CreateFromStream(&s)?)?;
    let session = LearningModelSession::CreateFromModelOnDevice(&model, &LearningModelDevice::Create(LearningModelDeviceKind::Cpu)?)?;
    // the picture, squeezed to a square, in the colours the model learned with
    let mut rgb = vec![0f32; SIDE * SIDE * 3];
    let mut top = 1f32;
    for y in 0..SIDE {
        for x in 0..SIDE {
            let (x0, x1) = (x * p.w as usize / SIDE, ((x + 1) * p.w as usize / SIDE).max(x * p.w as usize / SIDE + 1));
            let (y0, y1) = (y * p.h as usize / SIDE, ((y + 1) * p.h as usize / SIDE).max(y * p.h as usize / SIDE + 1));
            let (mut c, mut n) = ([0f32; 3], 0f32);
            for yy in y0..y1.min(p.h as usize) {
                for xx in x0..x1.min(p.w as usize) {
                    let i = (yy * p.w as usize + xx) * 4;
                    (0..3).for_each(|k| c[k] += p.px[i + 2 - k] as f32);
                    n += 1.0;
                }
            }
            for k in 0..3 {
                let v = c[k] / n.max(1.0);
                top = top.max(v);
                rgb[k * SIDE * SIDE + y * SIDE + x] = v;
            }
        }
    }
    for (i, v) in rgb.iter_mut().enumerate() {
        let k = i / (SIDE * SIDE);
        *v = (*v / top - [0.485, 0.456, 0.406][k]) / [0.229, 0.224, 0.225][k];
    }
    let input = TensorFloat::CreateFromShapeArrayAndDataArray(&[1, 3, SIDE as i64, SIDE as i64], &rgb)?;
    let bind = LearningModelBinding::CreateFromSession(&session)?;
    bind.Bind(&model.InputFeatures()?.GetAt(0)?.Name()?, &input)?;
    let out = session.Evaluate(&bind, &HSTRING::new())?;
    let first: TensorFloat = out.Outputs()?.Lookup(&model.OutputFeatures()?.GetAt(0)?.Name()?)?.cast()?;
    let v = first.GetAsVectorView()?;
    let mut m = vec![0f32; SIDE * SIDE];
    let mut at = 0;
    while at < m.len() {
        let n = v.GetMany(at as u32, &mut m[at..])? as usize;
        if n == 0 {
            break;
        }
        at += n;
    }
    let (lo, hi) = m.iter().fold((f32::MAX, f32::MIN), |a, v| (a.0.min(*v), a.1.max(*v)));
    m.iter_mut().for_each(|v| *v = (*v - lo) / (hi - lo).max(1e-6));
    Ok(m)
}

/// Mean over a square around every point (`r` to each side).
pub(crate) fn blur(v: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let run = |v: &[f32], w: usize, h: usize| {
        // along the rows; the result is turned, so twice does both ways
        let mut o = vec![0f32; w * h];
        for y in 0..h {
            let row = &v[y * w..(y + 1) * w];
            let mut sum: f32 = row[..(r + 1).min(w)].iter().sum();
            let mut n = (r + 1).min(w) as f32;
            for x in 0..w {
                o[x * h + y] = sum / n;
                if x + r + 1 < w {
                    sum += row[x + r + 1];
                    n += 1.0;
                }
                if x >= r {
                    sum -= row[x - r];
                    n -= 1.0;
                }
            }
        }
        o
    };
    run(&run(v, w, h), h, w)
}

pub(crate) fn stretch(m: &[f32], w: usize, h: usize, x: f32, y: f32) -> f32 {
    let (x, y) = (x.clamp(0.0, w as f32 - 1.0), y.clamp(0.0, h as f32 - 1.0));
    let (i, j, tx, ty) = (x as usize, y as usize, x.fract(), y.fract());
    let g = |a: usize, b: usize| m[b.min(h - 1) * w + a.min(w - 1)];
    (g(i, j) * (1.0 - tx) + g(i + 1, j) * tx) * (1.0 - ty) + (g(i, j + 1) * (1.0 - tx) + g(i + 1, j + 1) * tx) * ty
}

fn cut_out(h: &Hands, p: &Path, fr: bool) -> Res<Option<PathBuf>> {
    let s = open(p).map_err(err)?;
    let mut full = load(&s, 4000).map_err(err)?;
    let small = load(&s, 900).map_err(err)?;
    let m = subject(&small).map_err(err)?;
    if STOP.load(Ordering::SeqCst) {
        return Err("stopped".into());
    }
    let sure = m.iter().filter(|v| **v > 0.8).count() as f32 / m.len() as f32;
    if !(0.004..0.97).contains(&sure) {
        return Err(t(fr, "I can't tell what stands out in it", "je ne vois pas ce qui se détache dessus"));
    }
    // the model's outline is coarse: it is pulled to the edges of the picture itself
    let (w, hh) = (small.w as usize, small.h as usize);
    let grey: Vec<f32> = small.px.chunks_exact(4).map(|c| (c[0] as f32 * 0.11 + c[1] as f32 * 0.59 + c[2] as f32 * 0.3) / 255.0).collect();
    let mask: Vec<f32> = (0..w * hh).map(|i| stretch(&m, SIDE, SIDE, ((i % w) as f32 + 0.5) * SIDE as f32 / w as f32 - 0.5, ((i / w) as f32 + 0.5) * SIDE as f32 / hh as f32 - 0.5)).collect();
    let r = (w.max(hh) / 110).max(2);
    let mul = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(x, y)| x * y).collect::<Vec<_>>();
    let (mg, mm) = (blur(&grey, w, hh, r), blur(&mask, w, hh, r));
    let (gm, gg) = (blur(&mul(&grey, &mask), w, hh, r), blur(&mul(&grey, &grey), w, hh, r));
    let a: Vec<f32> = (0..w * hh).map(|i| (gm[i] - mg[i] * mm[i]) / (gg[i] - mg[i] * mg[i] + 0.0006)).collect();
    let b: Vec<f32> = (0..w * hh).map(|i| mm[i] - a[i] * mg[i]).collect();
    let (a, b) = (blur(&a, w, hh, r), blur(&b, w, hh, r));
    let (fw, fh) = (full.w as usize, full.h as usize);
    for (i, c) in full.px.chunks_exact_mut(4).enumerate() {
        let (x, y) = (((i % fw) as f32 + 0.5) * w as f32 / fw as f32 - 0.5, ((i / fw) as f32 + 0.5) * hh as f32 / fh as f32 - 0.5);
        let g = (c[0] as f32 * 0.11 + c[1] as f32 * 0.59 + c[2] as f32 * 0.3) / 255.0;
        let v = stretch(&a, w, hh, x, y) * g + stretch(&b, w, hh, x, y);
        let v = ((v - 0.28) / 0.5).clamp(0.0, 1.0);
        c[3] = (c[3] as f32 * v * v * (3.0 - 2.0 * v)) as u8;
    }
    let to = next_to(h, p, &t(fr, "cut out", "détouré"), "png");
    save(&to, &pack(&full, None).map_err(err)?)?;
    Ok(Some(to))
}

// ------------------------------------------------------------------ words in pictures

fn words_in(p: Pic) -> Option<String> {
    crate::eyes::ocr(p.w, p.h, p.px)
}

fn read(p: &Path, pdf: bool, bar: &mut dyn FnMut(f32)) -> Res<String> {
    let most = windows::Media::Ocr::OcrEngine::MaxImageDimension().unwrap_or(2600);
    if !pdf {
        let mut x = load(&open(p).map_err(err)?, most).map_err(err)?;
        on_white(&mut x);
        if crate::snip::mine(p) && x.w.max(x.h) * 2 <= most.min(2600) {
            x = twice(&x);
        }
        return Ok(words_in(x).unwrap_or_default());
    }
    use windows::Data::Pdf::*;
    let doc = PdfDocument::LoadFromStreamAsync(&open(p).map_err(err)?).and_then(|d| d.get()).map_err(err)?;
    let n = doc.PageCount().map_err(err)?.min(40);
    let mut out = String::new();
    for i in 0..n {
        if STOP.load(Ordering::SeqCst) {
            return Err("stopped".into());
        }
        bar(i as f32 / n as f32);
        let page = (|| -> windows::core::Result<Pic> {
            let page = doc.GetPage(i)?;
            let s: IRandomAccessStream = InMemoryRandomAccessStream::new()?.cast()?;
            let o = PdfPageRenderOptions::new()?;
            let z = page.Size()?;
            // about 200 dots an inch
            o.SetDestinationWidth(((z.Width * 2.1) as u32).clamp(600, most))?;
            page.RenderWithOptionsToStreamAsync(&s, &o)?.get()?;
            load(&s, most)
        })()
        .map_err(err)?;
        if let Some(s) = words_in(page) {
            out += &s;
            out.push_str("\n\n");
        }
    }
    Ok(out)
}

/// Letters on a screen are small: twice as big he reads them better.
fn twice(p: &Pic) -> Pic {
    let (w, h) = (p.w as usize, p.h as usize);
    let mut px = vec![255u8; w * h * 16];
    let ch: Vec<Vec<f32>> = (0..3).map(|k| p.px.chunks_exact(4).map(|c| c[k] as f32).collect()).collect();
    for (i, c) in px.chunks_exact_mut(4).enumerate() {
        let (x, y) = (((i % (w * 2)) as f32 - 0.5) / 2.0, ((i / (w * 2)) as f32 - 0.5) / 2.0);
        (0..3).for_each(|k| c[k] = stretch(&ch[k], w, h, x, y).round() as u8);
    }
    Pic { w: p.w * 2, h: p.h * 2, px }
}

/// The language it goes into: the other one of the two you use, else yours.
fn into(text: &str, fr: bool) -> crate::writer::Way {
    use crate::writer::Way;
    const E: &[&str] = &["the", "and", "of", "is", "are", "you", "your", "with", "for", "this", "that", "was", "have", "it", "be", "not", "to", "in"];
    let low = crate::hands::plain(text);
    let w: Vec<&str> = low.split_whitespace().collect();
    let english = w.iter().filter(|x| E.contains(x)).count();
    if crate::talk::french(text) {
        Way::English
    } else if english > w.len() / 10 || fr {
        Way::French
    } else {
        Way::English
    }
}

fn translate(p: &Path, fr: bool, bar: &mut dyn FnMut(f32)) -> Made {
    let no = |en: &str, f: &str| Made { text: t(fr, en, f), ..Default::default() };
    if !crate::writer::ready() {
        return no("To translate I need the brain I write with. Ask me to \"fix my writing\" once and I'll get it.", "Pour traduire, il me faut le cerveau avec lequel j'écris. Demande-moi une fois « corrige mon texte » et je vais le chercher.");
    }
    let words = match read(p, false, bar) {
        Ok(s) if !s.trim().is_empty() => s,
        _ => return no("I found no words in it.", "Je n'y ai trouvé aucun mot."),
    };
    bar(0.3);
    let way = into(&words, fr);
    match crate::writer::better(words.trim(), way) {
        _ if STOP.load(Ordering::SeqCst) => no("Okay, I dropped it.", "D'accord, j'ai arrêté."),
        Ok(s) => Made { ok: true, text: if way == crate::writer::Way::French { t(fr, "In French", "En français") } else { t(fr, "In English", "En anglais") }, words: Some(s.trim().to_string()), ..Default::default() },
        Err(_) => no("I'm not sure enough about this one. Try a smaller piece!", "Je ne suis pas assez sûr de moi. Essaie un plus petit morceau !"),
    }
}

// ------------------------------------------------------------------ films and sounds

fn smaller_film(h: &Hands, p: &Path, fit: bool, film: bool, fr: bool, bar: &mut dyn FnMut(f32)) -> Res<Option<PathBuf>> {
    use windows::Media::MediaProperties::*;
    use windows::Media::Transcoding::*;
    let was = weigh(p);
    if fit && was <= FITS {
        return Ok(None);
    }
    let src = StorageFile::GetFileFromPathAsync(&HSTRING::from(p.as_os_str())).and_then(|f| f.get()).map_err(err)?;
    let what = src.Properties().map_err(err)?;
    let (secs, w, hh) = if film {
        let v = what.GetVideoPropertiesAsync().and_then(|v| v.get()).map_err(err)?;
        (v.Duration().map_err(err)?.Duration as f64 / 1e7, v.Width().unwrap_or(0) as f64, v.Height().unwrap_or(0) as f64)
    } else {
        (what.GetMusicPropertiesAsync().and_then(|v| v.get()).and_then(|v| v.Duration()).map_err(err)?.Duration as f64 / 1e7, 0.0, 0.0)
    };
    if secs < 0.1 || (film && (w < 16.0 || hh < 16.0)) {
        return Err(t(fr, "Windows can't play this one", "Windows ne sait pas lire celui-ci"));
    }
    // (bits a second, all together)
    let now = was as f64 * 8.0 / secs;
    let mut room = if fit { FITS as f64 * 0.92 * 8.0 / secs } else { now * 0.5 };
    let end = if film { "mp4" } else { "m4a" };
    let to = next_to(h, p, &if fit { t(fr, "fits 10 MB", "tient en 10 Mo") } else { t(fr, "small", "petit") }, end);
    for turn in 0..3 {
        let sound = if film { (room * 0.12).clamp(96_000.0, 128_000.0) } else { room.clamp(96_000.0, 160_000.0) };
        let sound = [96_000.0, 128_000.0, 160_000.0].into_iter().rfind(|s| *s <= sound).unwrap_or(96_000.0);
        let light = room - sound;
        if film && light < 120_000.0 || !film && fit && room < 98_000.0 {
            let m = (secs / 60.0).round();
            return Err(t(fr, &format!("{m} minutes are too long for 10 MB, it would be all blur"), &format!("{m} minutes, c'est trop long pour 10 Mo, on ne verrait plus rien")));
        }
        let profile = (|| -> windows::core::Result<MediaEncodingProfile> {
            let q = if film { MediaEncodingProfile::CreateMp4(VideoEncodingQuality::HD720p)? } else { MediaEncodingProfile::CreateM4a(AudioEncodingQuality::Medium)? };
            // (as the film itself: size, pictures a second, with or without sound)
            let own = MediaEncodingProfile::CreateFromFileAsync(&src)?.get()?;
            let has_sound = own.Audio().is_ok_and(|a| a.SampleRate().unwrap_or(0) > 0);
            if has_sound {
                q.SetAudio(&AudioEncodingProperties::CreateAac(48_000, 2, sound as u32)?)?;
            } else {
                q.SetAudio(None)?;
            }
            if film {
                let v = q.Video()?;
                let (mut rate, mut per) = own.Video().and_then(|v| v.FrameRate()).and_then(|r| Ok((r.Numerator()?, r.Denominator()?))).unwrap_or((30, 1));
                if per == 0 || rate / per.max(1) > 60 || rate == 0 {
                    (rate, per) = (30, 1);
                }
                if light < 2_500_000.0 && rate as f64 / per as f64 > 31.0 {
                    per *= 2;
                }
                let fps = rate as f64 / per as f64;
                // as many pixels as these bits can fill, never more than it had
                let most = (light / (fps * 0.075)).min(1920.0 * 1080.0);
                let k = (most / (w * hh)).sqrt().min(1.0);
                let even = |v: f64| ((v * k / 2.0).round() as u32 * 2).max(16);
                v.SetWidth(even(w))?;
                v.SetHeight(even(hh))?;
                v.SetBitrate(light as u32)?;
                v.FrameRate()?.SetNumerator(rate)?;
                v.FrameRate()?.SetDenominator(per)?;
            }
            Ok(q)
        })()
        .map_err(err)?;
        let run = || -> windows::core::Result<Option<windows_future::IAsyncActionWithProgress<f64>>> {
            let dir = StorageFolder::GetFolderFromPathAsync(&HSTRING::from(to.parent().unwrap().as_os_str()))?.get()?;
            let dst = dir.CreateFileAsync(&HSTRING::from(to.file_name().unwrap()), CreationCollisionOption::ReplaceExisting)?.get()?;
            // (on the graphics chip when it can, else on the processor)
            for chip in [true, false] {
                let m = MediaTranscoder::new()?;
                m.SetHardwareAccelerationEnabled(chip)?;
                m.SetAlwaysReencode(true)?;
                let ready = m.PrepareFileTranscodeAsync(&src, &dst, &profile)?.get()?;
                if ready.CanTranscode()? {
                    return Ok(Some(ready.TranscodeAsync()?));
                }
                if std::env::var_os("MOMO_DEBUG").is_some() {
                    let v = profile.Video()?;
                    eprintln!("[momo] chip {chip}: {:?} {}x{} {} {}/{}", ready.FailureReason(), v.Width()?, v.Height()?, v.Bitrate()?, v.FrameRate()?.Numerator()?, v.FrameRate()?.Denominator()?);
                }
            }
            Ok(None)
        };
        let done = match run() {
            Ok(Some(op)) => wait(&op, bar),
            Ok(None) => Err(t(fr, "Windows can't convert this kind", "Windows ne sait pas convertir ce format")),
            Err(e) => Err(err(e)),
        };
        if let Err(e) = done {
            let _ = std::fs::remove_file(&to);
            return Err(e);
        }
        let got = weigh(&to);
        if got > 0 && if fit { got <= FITS } else { got < was * 9 / 10 } {
            return Ok(Some(to));
        }
        if !fit || turn == 2 {
            break;
        }
        // (a little over: tighter)
        room *= (FITS as f64 / got.max(1) as f64).min(1.0) * 0.9;
    }
    let _ = std::fs::remove_file(&to);
    if fit { Err(t(fr, "it stays too big", "il reste trop gros")) } else { Ok(None) }
}

fn wait(op: &windows_future::IAsyncActionWithProgress<f64>, bar: &mut dyn FnMut(f32)) -> Res<()> {
    use std::sync::atomic::AtomicU32;
    use std::sync::Arc;
    let far = Arc::new(AtomicU32::new(0));
    let f = far.clone();
    let _ = op.SetProgress(&windows_future::AsyncActionProgressHandler::new(move |_, p: windows::core::Ref<f64>| {
        f.store(((*p / 100.0) as f32).to_bits(), Ordering::Relaxed);
        Ok(())
    }));
    loop {
        std::thread::sleep(std::time::Duration::from_millis(80));
        bar(f32::from_bits(far.load(Ordering::Relaxed)).clamp(0.0, 0.99));
        if STOP.load(Ordering::SeqCst) {
            let _ = op.Cancel();
            std::thread::sleep(std::time::Duration::from_millis(400));
            return Err("stopped".into());
        }
        match op.Status().map_err(err)? {
            windows_future::AsyncStatus::Started => {}
            windows_future::AsyncStatus::Completed => return Ok(()),
            _ => return Err(op.ErrorCode().map(|e| e.message()).unwrap_or_default()),
        }
    }
}

/// A small picture of a picture, for his paws and cards.
pub fn thumb(p: &Path, size: u32) -> Option<crate::anim::Frame> {
    if kind_of(p) != Kind::Picture {
        return None;
    }
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    }
    let x = load(&open(p).ok()?, size).ok()?;
    let px = x
        .px
        .chunks_exact(4)
        .map(|c| {
            let a = c[3] as u32;
            let m = |v: u8| v as u32 * a / 255;
            a << 24 | m(c[2]) << 16 | m(c[1]) << 8 | m(c[0])
        })
        .collect();
    Some(crate::anim::Frame { w: x.w as usize, h: x.h as usize, px })
}

/// What you want done with a file, whichever it is.
pub fn kind_of_job(text: &str) -> Option<Craft> {
    let low = crate::hands::plain(text);
    let words: Vec<&str> = low.split_whitespace().collect();
    let has = |v: &[&str]| v.iter().any(|w| words.contains(w));
    let says = |v: &[&str]| v.iter().any(|w| format!(" {low} ").contains(&format!(" {w} ")));
    let raw = text.to_lowercase();
    let pic = has(&["picture", "pictures", "pic", "pics", "photo", "photos", "image", "images", "img", "selfie"]) || [".png", ".jpg", ".jpeg", ".webp", ".heic", ".bmp"].iter().any(|e| raw.contains(e));
    let now_pic = || has(&["it", "this", "la", "le", "ca"]) && matches!(kind(&crate::tasks::last()), Kind::Picture);
    Some(if says(&["remove the background", "remove background", "without background", "cut out", "without the background", "enleve le fond", "supprime le fond", "retire le fond", "enlever le fond", "sans le fond", "sans fond"]) || has(&["detoure", "detourer"]) {
        Craft::CutOut
    } else if (has(&["enhance", "enhanced", "sharpen", "sharper", "upscale", "unblur", "deblur", "retouch", "retouche", "embellis", "embellir", "nette", "nettes", "clearer"]) || says(&["better quality", "more quality", "higher quality", "meilleure qualite", "less blurry", "moins floue"])) && (pic || now_pic()) || pic && (has(&["improve", "better", "beautiful", "ameliore", "ameliorer", "belle", "belles", "blurry", "floue", "hd", "edit"]) || has(&["fix"])) && !has(&["smaller", "text", "texte"]) {
        Craft::Enhance
    } else if says(&["for discord", "pour discord", "10 mb", "10mb", "10 mo", "10mo", "8 mb", "for email", "for mail", "par mail"]) && has(&["fit", "make", "smaller", "compress", "tenir", "reduis", "compresse", "under", "fais", "rends", "prepare"]) {
        Craft::Fit
    } else if (says(&["read the text", "extract the text", "get the text", "copy the text", "read the words", "text in", "text from", "lis le texte", "extrais le texte", "recupere le texte", "copie le texte"]) || says(&["what does"]) && has(&["say", "says"])) && !has(&["send", "message", "envoie"]) {
        Craft::Read
    } else if has(&["convert", "convertis", "convertir"]) && has(&["png", "jpg", "jpeg"]) {
        Craft::Convert
    } else if has(&["smaller", "shrink", "lighter", "plus petit", "reduis", "reduire", "allege", "compress", "compresse"]) || says(&["plus petit", "plus petite", "plus leger", "plus legere"]) {
        Craft::Smaller
    } else {
        return None;
    })
}

/// The picture you most likely mean: the newest on the desktop, in Downloads or Pictures.
fn newest_picture(h: &Hands) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = ["downloads", "desktop", "pictures"].iter().filter_map(|d| h.known(d)).collect();
    if let Some(p) = h.known("pictures") {
        dirs.extend(["Screenshots", "Captures d\u{2019}\u{e9}cran", "Camera Roll"].iter().map(|d| p.join(d)));
    }
    dirs.iter()
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| kind_of(p) == Kind::Picture && p.is_file())
        .filter_map(|p| Some((std::fs::metadata(&p).ok()?.modified().ok()?, p)))
        .max()
        .map(|x| x.1)
}

/// "make clip.mp4 fit for Discord", "remove the background of cat.jpg", "lis le texte de
/// scan.pdf": the file and what to do with it. Err: what he says about it.
pub fn asked(text: &str) -> Option<Result<(Vec<PathBuf>, Craft), String>> {
    let low = crate::hands::plain(text);
    let words: Vec<&str> = low.split_whitespace().collect();
    if words.len() > 16 {
        return None;
    }
    let has = |v: &[&str]| v.iter().any(|w| words.contains(w));
    let fr = crate::tasks::in_french(text) || has(&["fond", "texte", "petit", "petite", "leger", "detoure", "decoupe", "reduis", "lis", "tenir", "convertis"]);
    let c = kind_of_job(text)?;
    // what is left is the file's name
    const OUT: &[&str] = &[
        "pic", "pics", "pictures", "photos", "images", "img", "enhance", "enhanced", "sharpen", "sharper", "upscale", "unblur", "deblur", "retouch", "clearer", "improve", "better", "beautiful", "quality", "higher", "more", "less", "blurry", "hd", "edit", "fix", "look", "me", "hey", "help", "some", "ameliore", "ameliorer", "retouche", "embellis", "embellir", "nette", "nettes", "belle", "belles", "floue", "meilleure", "qualite", "moins", "rendre", "est", "moi", "ta", "sa", "allege",
        "please", "momo", "can", "could", "you", "make", "the", "a", "my", "this", "that", "file", "picture", "photo", "image", "video", "clip", "from", "of", "in", "on", "for", "to", "into", "it", "fit", "discord", "remove",
        "background", "cut", "out", "without", "read", "text", "extract", "get", "copy", "words", "convert", "png", "jpg", "jpeg", "smaller", "shrink", "lighter", "compress", "under", "10", "mb", "mo", "10mb", "10mo", "8", "email", "mail",
        "what", "does", "say", "says", "peux", "tu", "stp", "le", "la", "les", "l", "un", "une", "mon", "ma", "ce", "cette", "fichier", "fond", "enleve", "retire", "supprime", "detoure", "lis", "texte", "dans", "de", "du", "en", "pour", "plus",
    ];
    const OUT_FR: &[&str] = &["petit", "petite", "leger", "legere", "rends", "fais", "tenir", "reduis", "compresse", "convertis", "extrais", "recupere", "copie", "decoupe", "sans", "par", "prepare", "is", "written", "ecrit", "allege", "stp"];
    // (the name as you wrote it: "my_cat.png" keeps its sign and its ending)
    let name: Vec<&str> = text.split_whitespace().map(|w| w.trim_matches(|c: char| matches!(c, '"' | '\'' | ',' | '?' | '!' | ':' | '«' | '»')).trim_end_matches('.')).filter(|w| {
        let p = crate::hands::plain(w);
        w.contains('.') && w.len() > 3 || !p.is_empty() && !OUT.contains(&p.as_str()) && !OUT_FR.contains(&p.as_str())
    }).collect();
    let name = name.join(" ");
    let h = Hands::new();
    let hits: Vec<PathBuf> = if name.is_empty() {
        crate::tasks::last().into_iter().filter(|p| p.exists()).collect()
    } else {
        crate::hands::best(h.find(&name, None, Some(false))).into_iter().map(|h| h.path).collect()
    };
    // (only what this can be done with: "compress my notes folder" is about a zip)
    let pic = kind_of_job(text).is_some_and(|c| matches!(c, Craft::CutOut | Craft::Enhance)) || has(&["picture", "pic", "photo", "image", "img", "selfie"]);
    if name.is_empty() && pic && !hits.iter().any(|p| kind_of(p) == Kind::Picture) {
        return Some(Err(match newest_picture(&h) {
            Some(p) => crate::tasks::asks_which(p, c, fr),
            None => t(fr, "Which one? Drop it on me, or tell me its name!", "Laquelle ? Dépose-la sur moi, ou dis-moi son nom !"),
        }));
    }
    let good: Vec<PathBuf> = hits.iter().filter(|p| offers(std::slice::from_ref(p)).contains(&c)).cloned().collect();
    match (good.len(), hits.len()) {
        (1, _) => Some(Ok((good, c))),
        (n, _) if n > 1 && name.is_empty() => Some(Ok((good, c))),
        (n, _) if n > 1 => {
            let some: Vec<PathBuf> = good.into_iter().take(4).collect();
            Some(Err(t(fr, &format!("I found several: {}. Say its whole name, or drop the right one on me!", crate::tasks::names(&some, fr)), &format!("J'en ai trouvé plusieurs : {}. Dis-moi son nom entier, ou dépose le bon sur moi !", crate::tasks::names(&some, fr)))))
        }
        // (a "smaller" or a "text" about something else is no order for him)
        (_, 0) if c == Craft::Smaller || c == Craft::Read && !name.contains('.') || name.split(' ').count() > 5 => None,
        (_, 0) => Some(Err(t(fr, "I can't find that file. Drop it on me and I'll do it!", "Je ne trouve pas ce fichier. Dépose-le sur moi et je m'en occupe !"))),
        _ if c == Craft::Smaller => None,
        _ => Some(Err(t(fr, "I can't do that with this kind of file.", "Je ne sais pas faire ça avec ce genre de fichier."))),
    }
}
