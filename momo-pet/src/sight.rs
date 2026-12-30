//! His look through the camera, for games, and only when you said he may. All he gets from it is where
//! a face is: no picture is kept, shown or sent, and he can't tell whose face it is.
//!
//! It runs in a process of its own (`momo-pet --sight`) that lives as long as the game: the camera, its
//! light and all the memory it takes are gone the moment the game is over.

use std::io::{BufRead, Write};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Capture::Frames::{MediaFrameReader, MediaFrameSourceKind};
use windows::Media::Capture::{MediaCapture, MediaCaptureInitializationSettings, MediaCaptureMemoryPreference, StreamingCaptureMode};
use windows::Media::FaceAnalysis::FaceDetector;

/// longer than any of his games: never a camera left on
const MOST: Duration = Duration::from_secs(180);

#[derive(Clone, Debug, PartialEq)]
pub enum Seen {
    /// the camera is still waking up
    Wait,
    Nobody,
    /// the middle of the face nearest to the camera and how wide it is, 0..1 of the picture
    Face(f32, f32, f32),
    /// why he can't look
    No(Why),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Why {
    /// Windows keeps the camera from apps
    Denied,
    /// there is none
    None,
    /// another app has it, or it broke
    Busy,
}

pub struct Sight {
    child: Child,
    now: Arc<Mutex<Seen>>,
}

impl Sight {
    pub fn open() -> Option<Sight> {
        use std::os::windows::process::CommandExt;
        let mut child = Command::new(std::env::current_exe().ok()?).arg("--sight").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(0x0800_0000).spawn().ok()?;
        let out = child.stdout.take()?;
        let now = Arc::new(Mutex::new(Seen::Wait));
        let to = now.clone();
        std::thread::spawn(move || {
            for l in std::io::BufReader::new(out).lines().map_while(std::result::Result::ok) {
                if let Some(s) = read(&l) {
                    *to.lock().unwrap_or_else(|e| e.into_inner()) = s;
                }
            }
            // (it ended by itself without a word)
            let mut s = to.lock().unwrap_or_else(|e| e.into_inner());
            if !matches!(*s, Seen::No(_)) {
                *s = Seen::No(Why::Busy);
            }
        });
        Some(Sight { child, now })
    }

    pub fn seen(&self) -> Seen {
        self.now.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

impl Drop for Sight {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn read(l: &str) -> Option<Seen> {
    let mut w = l.split(' ');
    Some(match w.next()? {
        "none" => Seen::Nobody,
        "face" => {
            let mut n = || w.next()?.parse::<f32>().ok().filter(|v| (0.0..=1.0).contains(v));
            Seen::Face(n()?, n()?, n()?)
        }
        "denied" => Seen::No(Why::Denied),
        "missing" => Seen::No(Why::None),
        "busy" => Seen::No(Why::Busy),
        _ => return None,
    })
}

/// `--sight [PICTURE...]`: the camera (or these pictures, for testing), one line for every look.
pub fn child(pictures: &[String]) {
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    }
    if !pictures.is_empty() {
        for p in pictures {
            println!("{p}: {}", picture(p).unwrap_or_else(|e| e.to_string()));
        }
        return;
    }
    if let Err(e) = watch() {
        let why = match e.code().0 as u32 {
            0x8007_0005 => "denied",
            0xC00D_ABE0 | 0x8007_0490 | 0xC00D_36D5 => "missing",
            _ => "busy",
        };
        let _ = writeln!(std::io::stdout(), "{why}");
    }
}

fn line(finder: &FaceDetector, grey: &SoftwareBitmap) -> Result<String> {
    let (w, h) = (grey.PixelWidth()?.max(1) as f32, grey.PixelHeight()?.max(1) as f32);
    let best = finder.DetectFacesAsync(grey)?.get()?.into_iter().filter_map(|f| f.FaceBox().ok()).max_by_key(|b| b.Width);
    Ok(best.map_or("none".into(), |b| format!("face {:.3} {:.3} {:.3}", ((b.X as f32 + b.Width as f32 / 2.0) / w).min(1.0), ((b.Y as f32 + b.Height as f32 / 2.0) / h).min(1.0), (b.Width as f32 / w).min(1.0))))
}

fn picture(path: &str) -> Result<String> {
    use windows::Graphics::Imaging::BitmapDecoder;
    use windows::Storage::{FileAccessMode, StorageFile};
    let s = StorageFile::GetFileFromPathAsync(&path.replace('/', "\\").into())?.get()?.OpenAsync(FileAccessMode::Read)?.get()?;
    let b = BitmapDecoder::CreateAsync(&s)?.get()?.GetSoftwareBitmapAsync()?.get()?;
    line(&FaceDetector::CreateAsync()?.get()?, &SoftwareBitmap::Convert(&b, BitmapPixelFormat::Gray8)?)
}

fn watch() -> Result<()> {
    let set = MediaCaptureInitializationSettings::new()?;
    set.SetStreamingCaptureMode(StreamingCaptureMode::Video)?; // (never the microphone)
    set.SetMemoryPreference(MediaCaptureMemoryPreference::Cpu)?;
    let cam = MediaCapture::new()?;
    cam.InitializeWithSettingsAsync(&set)?.get()?;
    let source = cam.FrameSources()?.into_iter().filter_map(|s| s.Value().ok()).find(|s| s.Info().and_then(|i| i.SourceKind()).is_ok_and(|k| k == MediaFrameSourceKind::Color)).ok_or(windows::core::Error::from_hresult(windows::core::HRESULT(0xC00D_ABE0u32 as i32)))?;
    // the smallest picture that will do: he only looks for a face
    let small = source.SupportedFormats()?.into_iter().filter_map(|f| Some((f.VideoFormat().ok()?.Width().ok()?, f))).filter(|f| f.0 >= 320).min_by_key(|f| f.0);
    if let Some((_, f)) = small {
        let _ = source.SetFormatAsync(&f)?.get();
    }
    let reader: MediaFrameReader = cam.CreateFrameReaderAsync(&source)?.get()?;
    reader.StartAsync()?.get()?;
    let finder = FaceDetector::CreateAsync()?.get()?;
    let t0 = Instant::now();
    let mut last = Instant::now();
    while t0.elapsed() < MOST {
        std::thread::sleep(Duration::from_millis(150));
        // (nothing new to look at: once in a while there is no frame)
        let Ok(b) = reader.TryAcquireLatestFrame().and_then(|f| f.VideoMediaFrame()).and_then(|v| v.SoftwareBitmap()) else {
            if last.elapsed() > Duration::from_secs(6) {
                return Err(windows::core::Error::from_hresult(windows::core::HRESULT(-1)));
            }
            continue;
        };
        last = Instant::now();
        let l = SoftwareBitmap::Convert(&b, BitmapPixelFormat::Gray8).and_then(|g| line(&finder, &g))?;
        // Momo is gone: so is this
        if writeln!(std::io::stdout(), "{l}").and_then(|_| std::io::stdout().flush()).is_err() {
            break;
        }
    }
    let _ = reader.StopAsync().map(|a| a.get());
    let _ = cam.Close();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_camera_says_is_read() {
        assert_eq!(read("none"), Some(Seen::Nobody));
        assert_eq!(read("face 0.5 0.4 0.2"), Some(Seen::Face(0.5, 0.4, 0.2)));
        assert_eq!(read("face 0.5 oops 0.2"), None);
        assert_eq!(read("face 7 0 0"), None);
        assert_eq!(read("denied"), Some(Seen::No(Why::Denied)));
        assert_eq!(read(""), None);
    }
}
