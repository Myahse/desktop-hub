//! What the music sounds like right now: the sound going to the speakers (WASAPI loopback),
//! split into five bands from bass to treble, for the island's meter and colour pulse.
//! Nothing is stored or sent anywhere; it only runs while music plays and the island shows.

use std::time::{Duration, Instant};
use windows::Win32::Media::Audio::{IAudioCaptureClient, IAudioClient};

const N: usize = 1024;
/// Band edges in Hz: kick, bass/low voices, voices, presence, air.
const EDGES: [f32; 6] = [35.0, 140.0, 400.0, 1600.0, 5000.0, 14000.0];
/// A fixed scale, so loud songs and instruments stand tall and quiet ones stay low: each
/// band's "full" level (music has more energy low down), measured on real songs.
const FULL_DB: [f32; 5] = [34.0, 33.0, 25.0, 17.0, 4.0];
/// How far under "full" a bar reads as empty.
const SPAN_DB: f32 = 34.0;

/// The music's five bands (bass first) and its beat, as f32 bits, and whether they're heard
/// right now. Every music visual reads these (island, taskbar, popover, desktop widgets).
pub static BANDS: [std::sync::atomic::AtomicU32; 6] = [const { std::sync::atomic::AtomicU32::new(0) }; 6];
pub static BANDS_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static BANDS_AT: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);

/// Shares what's heard now (None: nothing heard).
pub fn publish(b: Option<Bands>) {
    use std::sync::atomic::Ordering;
    BANDS_ON.store(b.is_some(), Ordering::SeqCst);
    if let Some(b) = b {
        for (i, x) in b.bars.iter().chain(std::iter::once(&b.beat)).enumerate() {
            BANDS[i].store(x.to_bits(), Ordering::SeqCst);
        }
        if let Ok(mut t) = BANDS_AT.lock() {
            *t = Some(Instant::now());
        }
    }
}

/// The five bands now, if they were heard in the last moment.
pub fn now() -> Option<[f32; 5]> {
    use std::sync::atomic::Ordering;
    let fresh = BANDS_AT.lock().ok().and_then(|t| *t).is_some_and(|t| t.elapsed() < Duration::from_millis(300));
    if !BANDS_ON.load(Ordering::SeqCst) || !fresh {
        return None;
    }
    Some(std::array::from_fn(|i| f32::from_bits(BANDS[i].load(Ordering::SeqCst))))
}

/// The five bands spread over `n` bars, bass on the left (None when nothing is heard).
pub fn spread(n: usize) -> Option<Vec<f32>> {
    let b = now()?;
    Some(
        (0..n)
            .map(|i| {
                let x = if n > 1 { i as f32 / (n - 1) as f32 * 4.0 } else { 2.0 };
                let (k, f) = ((x as usize).min(3), x - (x as usize).min(3) as f32);
                b[k] * (1.0 - f) + b[k + 1] * f
            })
            .collect(),
    )
}

/// The user's nudge for the bars' timing, in ms (Hub → Settings → Island; + = later).
pub static OFFSET_MS: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

pub struct Spectrum {
    _client: IAudioClient,
    cap: IAudioCaptureClient,
    rate: f32,
    ch: usize,
    float: bool,
    ring: Vec<f32>,
    pos: usize,
    last_sound: Instant,
    /// Per band: its level a moment ago (to hear hits).
    recent: [f32; 5],
    last_read: Instant,
    window: Vec<f32>,
}

/// Five bands (0..1, bass first) and the beat (0..1).
#[derive(Clone, Copy, Default)]
pub struct Bands {
    pub bars: [f32; 5],
    pub beat: f32,
    /// Each band's raw loudness in dB (for the test log).
    pub db: [f32; 5],
}

impl Spectrum {
    /// Listens to the default output. The caller has COM set up on this thread.
    pub fn open() -> Option<Self> {
        use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK};
        use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL};
        unsafe {
            let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let dev = en.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
            let client: IAudioClient = dev.Activate(CLSCTX_ALL, None).ok()?;
            let fmt = client.GetMixFormat().ok()?;
            let (rate, ch, bits, tag) = ((*fmt).nSamplesPerSec, (*fmt).nChannels, (*fmt).wBitsPerSample, (*fmt).wFormatTag);
            let float = tag == 3 || (tag == 0xFFFE && bits == 32);
            let r = client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 2_000_000, 0, fmt, None);
            CoTaskMemFree(Some(fmt as *const _));
            r.ok()?;
            if !float && bits != 16 {
                return None;
            }
            let cap: IAudioCaptureClient = client.GetService().ok()?;
            client.Start().ok()?;
            let window = (0..N).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / (N - 1) as f32).cos()).collect();
            Some(Self {
                _client: client,
                cap,
                rate: rate.max(8000) as f32,
                ch: ch.max(1) as usize,
                float,
                ring: vec![0.0; N],
                pos: 0,
                last_sound: Instant::now() - Duration::from_secs(10),
                recent: [f32::NAN; 5],
                last_read: Instant::now(),
                window,
            })
        }
    }

    /// True when sound came in the last moment (so its bands mean something).
    pub fn hearing(&self) -> bool {
        self.last_sound.elapsed() < Duration::from_millis(250)
    }

    /// Takes in what played since the last call; Err when the output went away.
    pub fn read(&mut self) -> Result<Bands, ()> {
        use windows::Win32::Media::Audio::AUDCLNT_BUFFERFLAGS_SILENT;
        unsafe {
            loop {
                let size = self.cap.GetNextPacketSize().map_err(|_| ())?;
                if size == 0 {
                    break;
                }
                let mut data: *mut u8 = std::ptr::null_mut();
                let (mut frames, mut flags) = (0u32, 0u32);
                self.cap.GetBuffer(&mut data, &mut frames, &mut flags, None, None).map_err(|_| ())?;
                let silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null();
                let mut any = false;
                for f in 0..frames as usize {
                    let mut v = 0.0f32;
                    if !silent {
                        for c in 0..self.ch.min(2) {
                            v += if self.float {
                                *(data as *const f32).add(f * self.ch + c)
                            } else {
                                *(data as *const i16).add(f * self.ch + c) as f32 / 32768.0
                            };
                        }
                        v /= self.ch.min(2) as f32;
                    }
                    any |= v.abs() > 1e-4;
                    self.ring[self.pos] = v;
                    self.pos = (self.pos + 1) % N;
                }
                let _ = self.cap.ReleaseBuffer(frames);
                if any {
                    self.last_sound = Instant::now();
                }
            }
        }
        if !self.hearing() {
            return Ok(Bands::default());
        }
        // the last N samples, oldest first, windowed
        let mut re: Vec<f32> = (0..N).map(|i| self.ring[(self.pos + i) % N] * self.window[i]).collect();
        let mut im = vec![0.0f32; N];
        fft(&mut re, &mut im);
        let hz = self.rate / N as f32;
        let dt = self.last_read.elapsed().as_secs_f32().clamp(0.001, 0.2);
        self.last_read = Instant::now();
        let mut out = Bands::default();
        for b in 0..5 {
            let lo = ((EDGES[b] / hz) as usize).max(1);
            let hi = ((EDGES[b + 1] / hz) as usize).clamp(lo + 1, N / 2);
            let power: f32 = (lo..hi).map(|k| re[k] * re[k] + im[k] * im[k]).sum::<f32>() / (hi - lo) as f32;
            let db = 10.0 * (power + 1e-12).log10();
            out.db[b] = db;
            if self.recent[b].is_nan() {
                self.recent[b] = db;
            }
            // how loud the band really is (the same scale for every song)
            let level = ((db - (FULL_DB[b] - SPAN_DB)) / SPAN_DB).clamp(0.0, 1.0).powf(1.5);
            // a hit: the band jumps above where it was a moment ago (~0.15 s); it adds a
            // kick on top, in proportion to how loud the band is
            let jump = db - self.recent[b];
            let onset = ((jump - 1.5) / 7.0).clamp(0.0, 1.0);
            self.recent[b] += jump * (1.0 - (-dt / 0.15).exp());
            out.bars[b] = (level * (0.8 + 0.35 * onset)).min(1.0);
            if b == 0 {
                // the glow: kick hits only, not the bass line holding a note
                // the glow: kick hits only, as strong as the kick is loud
                out.beat = ((jump - 1.0) / 6.0).clamp(0.0, 1.0).powf(1.2) * (0.35 + 0.65 * level).min(1.0);
            }
        }
        Ok(out)
    }
}

/// In-place radix-2 FFT (N is a power of two).
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -std::f32::consts::TAU / len as f32;
        let (wr, wi) = (ang.cos(), ang.sin());
        for start in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0f32, 0.0f32);
            for k in 0..len / 2 {
                let (a, b) = (start + k, start + k + len / 2);
                let (tr, ti) = (re[b] * cr - im[b] * ci, re[b] * ci + im[b] * cr);
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                let nr = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = nr;
            }
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Which of the five bars a pure tone at `freq` lands in (48 kHz).
    fn band_of(freq: f32) -> usize {
        let rate = 48000.0;
        let w: Vec<f32> = (0..N).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / (N - 1) as f32).cos()).collect();
        let mut re: Vec<f32> = (0..N).map(|i| (std::f32::consts::TAU * freq * i as f32 / rate).sin() * w[i]).collect();
        let mut im = vec![0.0; N];
        fft(&mut re, &mut im);
        let hz = rate / N as f32;
        let power: Vec<f32> = (0..5)
            .map(|b| {
                let lo = ((EDGES[b] / hz) as usize).max(1);
                let hi = ((EDGES[b + 1] / hz) as usize).clamp(lo + 1, N / 2);
                (lo..hi).map(|k| re[k] * re[k] + im[k] * im[k]).sum::<f32>() / (hi - lo) as f32
            })
            .collect();
        (0..5).max_by(|a, b| power[*a].total_cmp(&power[*b])).unwrap()
    }

    #[test]
    fn tones_land_in_their_bars() {
        assert_eq!(band_of(70.0), 0); // kick
        assert_eq!(band_of(250.0), 1); // bass / low voice
        assert_eq!(band_of(900.0), 2); // voice
        assert_eq!(band_of(3000.0), 3); // presence
        assert_eq!(band_of(9000.0), 4); // cymbals
    }
}
