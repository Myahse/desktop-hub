//! Momo lives in this computer: what goes on in it reaches him. The power cord, an empty
//! battery, a busy processor, the network going away, something copied, a file that arrives, the
//! hour. And when nothing happens for a while he finds something to do.
//!
//! He only notices *that* it happened: never what was copied, nor what is in a file.

use std::path::PathBuf;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::DataExchange::GetClipboardSequenceNumber;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::GetSystemTimes;

/// What he does about it: a scene (fx.rs), and what stands on his sign.
pub struct Happening {
    pub scene: &'static str,
    pub sign: Option<String>,
}

pub struct Life {
    looked: Instant,
    online_at: Instant,
    plugged: Option<bool>,
    low: bool,
    full: bool,
    online: Option<bool>,
    clip: u32,
    hour: u16,
    cpu: (u64, u64),
    busy: u32,
    hot_at: Option<Instant>,
    clip_at: Option<Instant>,
    whim_at: Instant,
    last: usize,
}

pub fn battery() -> Option<(u8, bool)> {
    let mut p = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut p) }.ok()?;
    (p.BatteryLifePercent <= 100 && p.BatteryFlag & 128 == 0).then_some((p.BatteryLifePercent, p.ACLineStatus == 1))
}

fn online() -> bool {
    use windows::Win32::Networking::WinInet::{InternetGetConnectedState, INTERNET_CONNECTION};
    let mut f = INTERNET_CONNECTION::default();
    unsafe { InternetGetConnectedState(&mut f, None) }.is_ok()
}

/// (busy, all) processor time so far
pub fn cpu() -> (u64, u64) {
    let (mut i, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    if unsafe { GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u)) }.is_err() {
        return (0, 0);
    }
    let n = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
    (n(k) + n(u) - n(i), n(k) + n(u))
}

impl Life {
    pub fn new() -> Life {
        let now = Instant::now();
        Life {
            looked: now,
            online_at: now,
            plugged: battery().map(|b| b.1),
            low: battery().is_some_and(|b| b.0 <= 20),
            full: battery().is_some_and(|b| b.0 >= 100),
            online: None,
            clip: unsafe { GetClipboardSequenceNumber() },
            hour: unsafe { GetLocalTime() }.wHour,
            cpu: cpu(),
            busy: 0,
            hot_at: None,
            clip_at: None,
            whim_at: now + Duration::from_secs(20),
            last: 0,
        }
    }

    /// Something that just happened on the computer (looked at every 2 seconds).
    pub fn news(&mut self) -> Option<Happening> {
        if self.looked.elapsed() < Duration::from_secs(2) {
            return None;
        }
        self.looked = Instant::now();
        let h = |scene, sign: Option<String>| Some(Happening { scene, sign });
        if let Some((pct, ac)) = battery() {
            let was = self.plugged.replace(ac);
            let (low, full) = (pct <= 20 && !ac, pct >= 100 && ac);
            let (was_low, was_full) = (std::mem::replace(&mut self.low, low), std::mem::replace(&mut self.full, full));
            if was.is_some_and(|w| w != ac) {
                return h(if ac { "plugged" } else { "unplugged" }, Some(format!("{pct} %")));
            }
            if low && !was_low {
                return h("low_battery", Some(format!("{pct} %")));
            }
            if full && !was_full {
                return h("full_battery", Some("100 %".into()));
            }
        }
        let c = cpu();
        let (b, a) = (c.0 - self.cpu.0.min(c.0), c.1 - self.cpu.1.min(c.1));
        self.cpu = c;
        self.busy = if a > 0 && b * 100 / a > 85 { self.busy + 1 } else { 0 };
        if self.busy >= 5 && self.hot_at.is_none_or(|t| t.elapsed() > Duration::from_secs(600)) {
            self.hot_at = Some(Instant::now());
            return h("hot", None);
        }
        if self.online_at.elapsed() > Duration::from_secs(6) {
            self.online_at = Instant::now();
            let on = online();
            if self.online.replace(on).is_some_and(|w| w != on) {
                return h(if on { "online" } else { "offline" }, None);
            }
        }
        let hour = unsafe { GetLocalTime() }.wHour;
        if std::mem::replace(&mut self.hour, hour) != hour {
            return h("hour", Some(format!("{hour}:00")));
        }
        let clip = unsafe { GetClipboardSequenceNumber() };
        if std::mem::replace(&mut self.clip, clip) != clip && self.clip_at.is_none_or(|t| t.elapsed() > Duration::from_secs(90)) {
            self.clip_at = Some(Instant::now());
            return h("copied", None);
        }
        None
    }

    /// Something to do by himself, every now and then (`r`: 0..1). Never the same twice running.
    pub fn whim(&mut self, r: f32, night: bool, winter: bool) -> Option<&'static str> {
        if Instant::now() < self.whim_at {
            return None;
        }
        self.whim_at = Instant::now() + Duration::from_secs(14 + (r * 1000.0) as u64 % 22);
        let mut all = vec!["sweep", "code", "fish", "garden", "bubbles", "fix", "explore", "photo", "magic", "kite", "rain", "doodle"];
        if night {
            all.extend(["stars", "stars"]);
        }
        if winter {
            all.extend(["snowball", "snowball"]);
        }
        let mut i = ((r * all.len() as f32) as usize).min(all.len() - 1);
        if i == self.last {
            i = (i + 1) % all.len();
        }
        self.last = i;
        Some(all[i])
    }

    /// He was busy: no whim right after.
    pub fn rest(&mut self) {
        self.whim_at = self.whim_at.max(Instant::now() + Duration::from_secs(12));
    }
}

/// The file that just arrived in Downloads (its place; it isn't opened).
pub fn newest_download() -> Option<PathBuf> {
    let dir = crate::hands::Hands::new().known("downloads")?;
    let (t, p) = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .filter(|(_, p)| !p.extension().is_some_and(|e| matches!(e.to_string_lossy().as_ref(), "crdownload" | "part" | "tmp" | "ini")))
        .max()?;
    (t.elapsed().ok()? < Duration::from_secs(120)).then_some(p)
}
