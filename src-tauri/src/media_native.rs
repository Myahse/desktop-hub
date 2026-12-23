//! What's playing, read straight from Windows (Global System Media Transport
//! Controls) instead of through a PowerShell process per read. Same rules as the old
//! script: the best session wins (playing over paused, browsers and titled sessions
//! first), the position moves on since Windows last reported it, and the cover is
//! shrunk to a small PNG — only when the track changes.

use crate::system_control::MediaSessionInfo;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use std::sync::Mutex;
use windows::core::{Interface, HSTRING};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Storage::Streams::{DataReader, IRandomAccessStreamReference};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppRGBA, IWICBitmapSource, IWICImagingFactory, WICBitmapDitherTypeNone,
    WICBitmapInterpolationModeFant, WICBitmapPaletteTypeMedianCut, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};

/// The last cover: (track key, data URI).
static COVER: Mutex<Option<(String, Option<String>)>> = Mutex::new(None);

/// Reads the media session on its own thread (Windows' async calls want a
/// multithreaded apartment, and must not block the app's main thread).
/// `Err` means the native read failed and the caller should fall back.
pub fn fetch() -> Result<Option<MediaSessionInfo>, String> {
    std::thread::spawn(|| {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        read().map_err(|e| e.to_string())
    })
    .join()
    .map_err(|_| "media thread panicked".to_string())?
}

/// Whatever is actually playing always wins: the browser and title bonuses (at most
/// 65) only break ties between sessions in the same state. (A paused browser tab used
/// to outrank music playing in an app, so the bar showed the tab, lost its pulse, and
/// its play button paused the wrong thing.)
fn status_score(status: Status) -> Option<i32> {
    match status {
        Status::Closed => None,
        Status::Playing => Some(1000),
        Status::Paused => Some(500),
        _ => Some(100),
    }
}

/// Play/pause, next or previous on the same session the bar shows.
pub fn transport(action: &str) -> Result<(), String> {
    let action = action.to_string();
    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let run = || -> windows::core::Result<bool> {
            let manager = Manager::RequestAsync()?.get()?;
            let Some(session) = pick(&manager)? else { return Ok(false) };
            let op = match action.as_str() {
                "next" => session.TrySkipNextAsync()?,
                "previous" | "prev" => session.TrySkipPreviousAsync()?,
                "play" => session.TryPlayAsync()?,
                "pause" => session.TryPauseAsync()?,
                _ => session.TryTogglePlayPauseAsync()?,
            };
            op.get()
        };
        match run() {
            Ok(true) => Ok(()),
            Ok(false) => Err("The player didn't accept it".to_string()),
            Err(e) => Err(e.to_string()),
        }
    })
    .join()
    .map_err(|_| "media thread panicked".to_string())?
}

/// Jumps to `ms` in the song the bar shows (players that allow it).
pub fn seek(ms: i64) {
    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let run = || -> windows::core::Result<()> {
            let manager = Manager::RequestAsync()?.get()?;
            if let Some(session) = pick(&manager)? {
                // in 100-nanosecond units
                session.TryChangePlaybackPositionAsync(ms * 10_000)?.get()?;
            }
            Ok(())
        };
        let _ = run();
        crate::system_control::media_forget();
    });
}

fn read() -> windows::core::Result<Option<MediaSessionInfo>> {
    let manager = Manager::RequestAsync()?.get()?;
    match pick(&manager)? {
        Some(session) => describe(&session, true),
        None => Ok(None),
    }
}

/// One app's own session (its app id contains `needle`, e.g. "spotify"), whatever else
/// is playing. No cover (the shared cover cache follows the main session). Call it off
/// the UI thread.
pub fn fetch_for(needle: &str) -> Option<MediaSessionInfo> {
    let needle = needle.to_lowercase();
    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let manager = Manager::RequestAsync().ok()?.get().ok()?;
        let session = find_app(&manager, &needle)?;
        describe(&session, false).ok().flatten()
    })
    .join()
    .ok()
    .flatten()
}

/// Play/pause, next or previous on one app's own session.
pub fn transport_for(needle: &str, action: &str) -> Result<(), String> {
    let (needle, action) = (needle.to_lowercase(), action.to_string());
    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let manager = Manager::RequestAsync().and_then(|o| o.get()).map_err(|e| e.to_string())?;
        let session = find_app(&manager, &needle).ok_or("The app isn't playing")?;
        let op = match action.as_str() {
            "next" => session.TrySkipNextAsync(),
            "previous" | "prev" => session.TrySkipPreviousAsync(),
            "play" => session.TryPlayAsync(),
            "pause" => session.TryPauseAsync(),
            "in order" => session.TryChangeShuffleActiveAsync(false),
            _ => session.TryTogglePlayPauseAsync(),
        };
        match op.and_then(|o| o.get()) {
            Ok(true) => Ok(()),
            Ok(false) => Err("The player didn't accept it".to_string()),
            Err(e) => Err(e.to_string()),
        }
    })
    .join()
    .map_err(|_| "media thread panicked".to_string())?
}

fn find_app(manager: &Manager, needle: &str) -> Option<Session> {
    let sessions = manager.GetSessions().ok()?;
    (0..sessions.Size().ok()?).filter_map(|i| sessions.GetAt(i).ok()).find(|s| s.SourceAppUserModelId().map(|a| a.to_string().to_lowercase().contains(needle)).unwrap_or(false))
}

/// The session to show and control.
fn pick(manager: &Manager) -> windows::core::Result<Option<Session>> {
    let sessions = manager.GetSessions()?;
    let mut best: Option<(i32, Session)> = None;
    for i in 0..sessions.Size()? {
        let Ok(session) = sessions.GetAt(i) else { continue };
        let Ok(info) = session.GetPlaybackInfo() else { continue };
        let Some(mut score) = info.PlaybackStatus().ok().and_then(status_score) else { continue };
        let app = session.SourceAppUserModelId().map(|s| s.to_string()).unwrap_or_default();
        let lower = app.to_lowercase();
        // A music app first: browsers often say "playing" for a muted video, a preview or a
        // forgotten tab, and used to win over Spotify. A playing browser still beats a
        // paused music app.
        let playing = info.PlaybackStatus().ok() == Some(Status::Playing);
        if MUSIC_APPS.iter().any(|m| lower.contains(m)) {
            score += 80;
        } else if let Some(b) = BROWSERS.iter().find(|b| lower.contains(*b)) {
            // Browsers list every page with a video or a sound, paused or muted: only one that
            // really plays (sound coming out), or the one you were just playing, counts.
            let just_shown = LAST.lock().ok().is_some_and(|l| l.as_deref() == Some(lower.as_str()))
                && LAST_AT.lock().ok().and_then(|t| *t).is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(120));
            if !(playing && audible(b)) && !just_shown {
                continue;
            }
            score -= 30;
        }
        // the one already shown stays while it plays (no flipping between two players)
        if playing && LAST.lock().ok().is_some_and(|l| l.as_deref() == Some(lower.as_str())) {
            score += 150;
        }
        if let Ok(props) = session.TryGetMediaPropertiesAsync().and_then(|op| op.get()) {
            if !props.Title().map(|t| t.to_string()).unwrap_or_default().trim().is_empty() {
                score += 25;
            } else if !props.Subtitle().map(|t| t.to_string()).unwrap_or_default().trim().is_empty() {
                score += 15;
            }
        }
        if best.as_ref().map_or(true, |(s, _)| score > *s) {
            best = Some((score, session));
        }
    }
    let chosen = match best {
        Some((_, s)) => Some(s),
        // nothing worth showing: Windows' own pick, unless it is a browser tab we left out
        None => manager.GetCurrentSession().ok().filter(|s| {
            let app = s.SourceAppUserModelId().map(|a| a.to_string().to_lowercase()).unwrap_or_default();
            !BROWSERS.iter().any(|b| app.contains(b))
        }),
    };
    if let (Some(s), Ok(mut last)) = (&chosen, LAST.lock()) {
        let playing = s.GetPlaybackInfo().ok().and_then(|i| i.PlaybackStatus().ok()) == Some(Status::Playing);
        if playing {
            *last = s.SourceAppUserModelId().ok().map(|a| a.to_string().to_lowercase());
            if let Ok(mut at) = LAST_AT.lock() {
                *at = Some(std::time::Instant::now());
            }
        }
    }
    Ok(chosen)
}

/// Players whose music the island shows first.
/// Whether a player's id is a music app's (not a browser's, nor a video player's).
pub fn is_music_app(id: &str) -> bool {
    let id = id.to_lowercase();
    MUSIC_APPS.iter().any(|m| *m != "vlc" && id.contains(m))
}

const MUSIC_APPS: [&str; 16] = [
    "spotify", "applemusic", "apple.music", "itunes", "deezer", "tidal", "amazonmusic", "youtube music", "ytmusic", "zunemusic", "vlc", "foobar", "aimp", "musicbee", "winamp", "soundcloud",
];
const BROWSERS: [&str; 8] = ["brave", "chrome", "chromium", "edge", "opera", "vivaldi", "firefox", "thebrowsercompany"];

/// The app last shown playing (its id, lower case): it keeps the island while it plays.
static LAST: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
/// When it was last seen playing (a paused browser tab stays a little while after).
static LAST_AT: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);

/// Whether this browser has really made sound in the last few seconds (Windows' per-app
/// sound levels, as the volume mixer shows them; read at most once a second).
fn audible(browser: &str) -> bool {
    use std::time::{Duration, Instant};
    static HEARD: std::sync::Mutex<(Option<Instant>, Vec<(String, Instant)>)> = std::sync::Mutex::new((None, Vec::new()));
    let Ok(mut heard) = HEARD.lock() else { return true };
    if heard.0.is_none_or(|t| t.elapsed() > Duration::from_millis(900)) {
        heard.0 = Some(Instant::now());
        for exe in sounding_exes() {
            match heard.1.iter_mut().find(|(e, _)| *e == exe) {
                Some(entry) => entry.1 = Instant::now(),
                None => heard.1.push((exe, Instant::now())),
            }
        }
        heard.1.retain(|(_, t)| t.elapsed() < Duration::from_secs(60));
    }
    // the exe a browser's media id stands for ("thebrowsercompany" is Arc)
    let key = if browser == "thebrowsercompany" { "arc" } else { browser };
    heard.1.iter().any(|(exe, t)| exe.contains(key) && t.elapsed() < Duration::from_secs(5))
}

/// The programs whose sound is coming out right now (lower-case exe names, no ".exe").
fn sounding_exes() -> Vec<String> {
    use windows::core::Interface;
    use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
    use windows::Win32::Media::Audio::{eConsole, eRender, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, MMDeviceEnumerator};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};
    let mut out = Vec::new();
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(enumerator) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return out };
        let Ok(device) = enumerator.GetDefaultAudioEndpoint(eRender, eConsole) else { return out };
        let Ok(manager) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { return out };
        let Ok(sessions) = manager.GetSessionEnumerator() else { return out };
        for i in 0..sessions.GetCount().unwrap_or(0) {
            let Ok(control) = sessions.GetSession(i) else { continue };
            let Ok(meter) = control.cast::<IAudioMeterInformation>() else { continue };
            if meter.GetPeakValue().unwrap_or(0.0) <= 0.0005 {
                continue;
            }
            let Ok(c2) = control.cast::<IAudioSessionControl2>() else { continue };
            let pid = c2.GetProcessId().unwrap_or(0);
            if let Some(name) = exe_of(pid) {
                out.push(name);
            }
        }
    }
    out
}

fn exe_of(pid: u32) -> Option<String> {
    use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
    if pid == 0 {
        return None;
    }
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = windows::Win32::Foundation::CloseHandle(h);
        if !ok {
            return None;
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]).to_lowercase();
        let name = path.rsplit('\\').next()?.trim_end_matches(".exe").to_string();
        Some(name)
    }
}

fn describe(session: &Session, with_cover: bool) -> windows::core::Result<Option<MediaSessionInfo>> {
    let status = session.GetPlaybackInfo()?.PlaybackStatus()?;
    if status == Status::Closed {
        return Ok(None);
    }
    let playing = status == Status::Playing;
    let props = session.TryGetMediaPropertiesAsync()?.get()?;
    let text = |h: windows::core::Result<HSTRING>| h.map(|s| s.to_string().trim().to_string()).unwrap_or_default();
    let mut title = text(props.Title());
    let mut artist = text(props.Artist());
    let subtitle = text(props.Subtitle());
    let album_artist = text(props.AlbumArtist());
    if title.is_empty() && !subtitle.is_empty() {
        title = subtitle.clone();
    }
    if artist.is_empty() && !album_artist.is_empty() {
        artist = album_artist;
    }
    if artist.is_empty() && !subtitle.is_empty() && subtitle != title {
        artist = subtitle;
    }
    let app = session.SourceAppUserModelId().map(|s| s.to_string()).unwrap_or_default();
    if title.is_empty() {
        title = if app.to_lowercase().contains("brave") {
            "Brave".into()
        } else if !app.is_empty() {
            app.clone()
        } else {
            "Now playing".into()
        };
    }

    let (mut position_ms, mut duration_ms) = (None, None);
    if let Ok(timeline) = session.GetTimelineProperties() {
        let dur = timeline.EndTime().map(|t| t.Duration / 10_000).unwrap_or(0);
        if dur > 0 {
            let mut pos = timeline.Position().map(|t| t.Duration / 10_000).unwrap_or(0);
            // Many players only report the position when playback changes: add the
            // time since that report while it plays.
            if playing {
                if let Ok(updated) = timeline.LastUpdatedTime() {
                    let now = now_universal();
                    let age = (now - updated.UniversalTime) / 10_000;
                    if age > 0 && age < 86_400_000 {
                        pos += age;
                    }
                }
            }
            position_ms = Some(pos.clamp(0, dur));
            duration_ms = Some(dur);
        }
    }

    // A browser (YouTube…): "Artist - Song (Official Video)" by "ArtistVEVO" → Song by Artist
    if BROWSERS.iter().any(|b| app.to_lowercase().contains(b)) {
        (title, artist) = tidy_web(&title, &artist);
    }
    let key = format!("{app}\u{1}{title}\u{1}{artist}");
    let artwork = if with_cover { cover_for(&key, props.Thumbnail().ok()) } else { None };

    Ok(Some(MediaSessionInfo {
        title,
        artist: (!artist.is_empty()).then_some(artist),
        playing,
        app: (!app.is_empty()).then_some(app),
        artwork,
        position_ms,
        duration_ms,
    }))
}

/// Windows' DateTime clock: 100 ns ticks since 1601.
fn now_universal() -> i64 {
    let unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as i64 / 100)
        .unwrap_or(0);
    unix + 116_444_736_000_000_000
}

/// The cover as a small PNG data URI, read again only when the track changes.
fn cover_for(key: &str, thumb: Option<IRandomAccessStreamReference>) -> Option<String> {
    if let Ok(cache) = COVER.lock() {
        if let Some((k, uri)) = cache.as_ref() {
            if k == key {
                return uri.clone();
            }
        }
    }
    let uri = thumb.and_then(|t| read_stream(&t).ok()).and_then(|bytes| shrink(&bytes));
    if let Ok(mut cache) = COVER.lock() {
        *cache = Some((key.to_string(), uri.clone()));
    }
    uri
}

fn read_stream(thumb: &IRandomAccessStreamReference) -> windows::core::Result<Vec<u8>> {
    let stream = thumb.OpenReadAsync()?.get()?;
    let size = stream.Size()? as u32;
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
    reader.LoadAsync(size)?.get()?;
    let mut buf = vec![0u8; size as usize];
    reader.ReadBytes(&mut buf)?;
    Ok(buf)
}

/// Decodes any image Windows can read and re-encodes it as a PNG at most 256 px wide.
fn shrink(bytes: &[u8]) -> Option<String> {
    const MAX: u32 = 256;
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let stream = wic.CreateStream().ok()?;
        stream.InitializeFromMemory(bytes).ok()?;
        let decoder = wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?;
        let frame = decoder.GetFrame(0).ok()?;
        let (mut w, mut h) = (0u32, 0u32);
        frame.GetSize(&mut w, &mut h).ok()?;
        if w == 0 || h == 0 {
            return None;
        }
        let k = (MAX as f32 / w.max(h) as f32).min(1.0);
        let (tw, th) = (((w as f32) * k).round().max(1.0) as u32, ((h as f32) * k).round().max(1.0) as u32);
        let scaler = wic.CreateBitmapScaler().ok()?;
        scaler.Initialize(&frame, tw, th, WICBitmapInterpolationModeFant).ok()?;
        let converter = wic.CreateFormatConverter().ok()?;
        let source: IWICBitmapSource = scaler.cast().ok()?;
        converter
            .Initialize(&source, &GUID_WICPixelFormat32bppRGBA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeMedianCut)
            .ok()?;
        let mut pixels = vec![0u8; (tw * th * 4) as usize];
        converter.CopyPixels(std::ptr::null(), tw * 4, &mut pixels).ok()?;
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, tw, th);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().ok()?;
            writer.write_image_data(&pixels).ok()?;
        }
        Some(format!("data:image/png;base64,{}", STANDARD.encode(out)))
    }
}

/// Video-site song info made tidy: noise like "(Official Video)" or "[Lyrics]" off the
/// title, "Artist - Song" split when the artist given is only the channel, and channel
/// names ("ArtistVEVO", "Artist - Topic") back to the artist.
pub fn tidy_web(title: &str, artist: &str) -> (String, String) {
    const NOISE: [&str; 23] = [
        "official", "video", "audio", "lyric", "lyrics", "visualizer", "visualiser", "clip", "hd", "4k", "mv", "m/v", "paroles", "letra", "remaster", "remastered",
        "music video", "full album", "explicit", "clean", "1080p", "720p", "hq",
    ];
    // the page's own suffix
    let mut t = title.trim().to_string();
    for suffix in [" - YouTube", " - YouTube Music", " | YouTube"] {
        if let Some(x) = t.strip_suffix(suffix) {
            t = x.trim().to_string();
        }
    }
    // (…) and […] that are only video talk
    let mut out = String::new();
    let mut rest = t.as_str();
    while let Some(i) = rest.find(['(', '[']) {
        let close = if rest[i..].starts_with('(') { ')' } else { ']' };
        match rest[i..].find(close) {
            Some(j) => {
                let inner = rest[i + 1..i + j].to_lowercase();
                let noisy = inner.split(|c: char| !c.is_alphanumeric() && c != '/').any(|w| NOISE.contains(&w));
                out.push_str(&rest[..i]);
                if !noisy {
                    out.push_str(&rest[i..i + j + 1]);
                }
                rest = &rest[i + j + 1..];
            }
            None => break,
        }
    }
    out.push_str(rest);
    // "| Official Video" tails
    if let Some(i) = out.find(" | ") {
        if out[i..].to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| NOISE.contains(&w)) {
            out.truncate(i);
        }
    }
    let mut t = out.split_whitespace().collect::<Vec<_>>().join(" ");
    // the channel's name back to the artist's
    let mut a = artist.trim().to_string();
    for tail in [" - Topic", "VEVO", "Vevo", " Official", "Official"] {
        if let Some(x) = a.strip_suffix(tail) {
            a = x.trim().to_string();
        }
    }
    // "Artist - Song" in the title
    let norm = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    for sep in [" - ", " – ", " — ", " ~ "] {
        if let Some((left, right)) = t.split_once(sep) {
            let (left, right) = (left.trim(), right.trim());
            let (nl, na) = (norm(left), norm(&a));
            let channel_only = a.is_empty() || na.contains(&nl) || nl.contains(&na) || !na.is_empty() && norm(right).is_empty();
            if !left.is_empty() && !right.is_empty() && channel_only {
                a = left.to_string();
                t = right.to_string();
            }
            break;
        }
    }
    (t, a)
}

#[cfg(test)]
mod tests {
    use super::tidy_web;

    #[test]
    fn youtube_titles() {
        let t = |a: &str, b: &str| {
            let (x, y) = tidy_web(a, b);
            (x, y)
        };
        assert_eq!(t("Daft Punk - Get Lucky (Official Audio) ft. Pharrell Williams", "Daft Punk"), ("Get Lucky ft. Pharrell Williams".into(), "Daft Punk".into()));
        assert_eq!(t("Adele - Hello [Official Music Video]", "AdeleVEVO"), ("Hello".into(), "Adele".into()));
        assert_eq!(t("Bohemian Rhapsody (Remastered 2011)", "Queen - Topic"), ("Bohemian Rhapsody".into(), "Queen".into()));
        assert_eq!(t("Stromae - Alors On Danse (Clip officiel)", "Stromae"), ("Alors On Danse".into(), "Stromae".into()));
        assert_eq!(t("Blinding Lights", "The Weeknd"), ("Blinding Lights".into(), "The Weeknd".into()));
        assert_eq!(t("Song Name (Live at Wembley)", "Band"), ("Song Name (Live at Wembley)".into(), "Band".into()));
        assert_eq!(t("Some Song - Remix", "DJ Person"), ("Some Song - Remix".into(), "DJ Person".into()));
        assert_eq!(t("Rick Astley - Never Gonna Give You Up (Official Music Video) - YouTube", ""), ("Never Gonna Give You Up".into(), "Rick Astley".into()));
    }
}


