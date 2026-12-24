//! "Free up RAM": asks every program it may touch to give back the memory it is not
//! actively using (its working set), like RAMMap's "Empty working sets". Windows
//! pages memory back in as programs need it again, so nothing is lost; programs
//! that were idle simply stop holding RAM they were not using.

#[derive(Debug, Clone, Copy, Default)]
pub struct FreeResult {
    /// More RAM available afterwards (bytes; 0 if nothing changed).
    pub freed: u64,
    pub available: u64,
    pub total: u64,
    /// Programs that gave memory back.
    pub trimmed: u32,
}

#[cfg(windows)]
fn memory_now() -> (u64, u64) {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    unsafe {
        if GlobalMemoryStatusEx(&mut m).is_ok() {
            return (m.ullAvailPhys, m.ullTotalPhys);
        }
    }
    (0, 0)
}

pub fn free_ram() -> FreeResult {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::ProcessStatus::{K32EmptyWorkingSet, K32EnumProcesses};
        use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA};
        let (before, total) = memory_now();
        let mut pids = vec![0u32; 4096];
        let mut bytes = 0u32;
        if !K32EnumProcesses(pids.as_mut_ptr(), (pids.len() * 4) as u32, &mut bytes).as_bool() {
            return FreeResult { available: before, total, ..Default::default() };
        }
        pids.truncate(bytes as usize / 4);
        let mut trimmed = 0;
        for pid in pids.into_iter().filter(|p| *p > 4) {
            // Programs running as another user or elevated refuse; they are skipped.
            let Ok(h) = OpenProcess(PROCESS_SET_QUOTA | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { continue };
            if K32EmptyWorkingSet(h).as_bool() {
                trimmed += 1;
            }
            let _ = CloseHandle(h);
        }
        // Give Windows a moment to count the freed pages.
        std::thread::sleep(std::time::Duration::from_millis(400));
        let (after, _) = memory_now();
        return FreeResult { freed: after.saturating_sub(before), available: after, total, trimmed };
    }
    #[cfg(not(windows))]
    FreeResult::default()
}

// ---- the low-memory warning in the island

const GB: u64 = 1 << 30;

/// Under this much free RAM the PC may start to stutter: 3 GB, or a tenth of the RAM on
/// smaller PCs.
fn low_line(total: u64) -> u64 {
    (3 * GB).min(total / 10)
}

/// When to warn: low twice in a row (not a short spike), then not again before the memory
/// has recovered and a quarter of an hour has passed.
#[derive(Default)]
struct Watch {
    low: u32,
    warned: bool,
    last: Option<std::time::Instant>,
}

impl Watch {
    fn check(&mut self, free: u64, total: u64, now: std::time::Instant) -> bool {
        if total == 0 {
            return false;
        }
        let line = low_line(total);
        if free >= line {
            self.low = 0;
            if free > line + line / 2 {
                self.warned = false;
            }
            return false;
        }
        self.low += 1;
        let rested = self.last.is_none_or(|t| now.duration_since(t).as_secs() >= 15 * 60);
        if self.low < 3 || self.warned || !rested {
            return false;
        }
        self.warned = true;
        self.last = Some(now);
        true
    }
}

/// Called every few seconds by the taskbar's data thread (never over a full-screen app).
#[cfg(windows)]
pub fn watch_low() {
    static WATCH: std::sync::Mutex<Option<Watch>> = std::sync::Mutex::new(None);
    static PROBE: std::sync::Once = std::sync::Once::new();
    let (free, total) = memory_now();
    let mut warn = WATCH.lock().is_ok_and(|mut w| w.get_or_insert_with(Watch::default).check(free, total, std::time::Instant::now()));
    // LUCENT_PROBE_LOWRAM=1: shows the warning once after start (testing)
    PROBE.call_once(|| warn |= std::env::var_os("LUCENT_PROBE_LOWRAM").is_some());
    if !warn {
        return;
    }
    let top = biggest_app().map(|(name, bytes)| format!("{} uses {} · ", crate::seethrough::pretty(&name), gb(bytes))).unwrap_or_default();
    crate::native_bar::notch_toast_action(&format!("Low memory: {} free", gb(free)), &format!("{top}click to free some"), "chip", "free_ram");
}

/// The warning was clicked: free what can be, and say what came back.
pub fn free_and_tell() {
    std::thread::spawn(|| {
        let r = free_ram();
        let title = if r.freed > GB / 10 { format!("Freed {}", gb(r.freed)) } else { "Nothing more to free".to_string() };
        let body = if r.freed > GB / 10 { format!("{} free now", gb(r.available)) } else { "Close an app you don't need".to_string() };
        crate::native_bar::notch_toast(&title, &body, "chip");
    });
}

pub fn gb(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / GB as f64)
}

/// "850 MB", "1.2 GB".
pub fn size(bytes: u64) -> String {
    if bytes >= GB { gb(bytes) } else { format!("{} MB", bytes >> 20) }
}

/// The app using the most RAM (exe name, bytes).
#[cfg(windows)]
fn biggest_app() -> Option<(String, u64)> {
    by_app().into_iter().max_by_key(|(_, b)| *b)
}

/// (free, total) RAM in bytes.
#[cfg(windows)]
pub fn now() -> (u64, u64) {
    memory_now()
}

/// The RAM each app uses, its processes added up (exe name in small letters → bytes).
#[cfg(windows)]
pub fn by_app() -> std::collections::HashMap<String, u64> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::ProcessStatus::{K32EnumProcesses, K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
    use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
    let mut sums: std::collections::HashMap<String, u64> = std::collections::HashMap::new();
    unsafe {
        let mut pids = vec![0u32; 4096];
        let mut bytes = 0u32;
        if !K32EnumProcesses(pids.as_mut_ptr(), (pids.len() * 4) as u32, &mut bytes).as_bool() {
            return sums;
        }
        pids.truncate(bytes as usize / 4);
        for pid in pids.into_iter().filter(|p| *p > 4) {
            let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { continue };
            let mut c = PROCESS_MEMORY_COUNTERS_EX::default();
            let size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
            let mut buf = [0u16; 512];
            let mut len = buf.len() as u32;
            let ok = K32GetProcessMemoryInfo(h, &mut c as *mut _ as *mut PROCESS_MEMORY_COUNTERS, size).as_bool()
                && QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
            let _ = CloseHandle(h);
            if ok {
                let path = String::from_utf16_lossy(&buf[..len as usize]).to_lowercase();
                let name = path.rsplit('\\').next().unwrap_or("").to_string();
                if name == "svchost.exe" {
                    continue; // Windows' own services, not an app to close
                }
                // its own memory that is in RAM (not what it shares or has on disk)
                *sums.entry(name).or_default() += c.PrivateUsage.min(c.WorkingSetSize) as u64;
            }
        }
    }
    sums
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn warns_once_until_it_recovers() {
        let (total, t) = (32 * GB, Instant::now());
        let mut w = Watch::default();
        let at = |m: u64| t + Duration::from_secs(m * 60);
        assert!(!w.check(12 * GB, total, t));
        assert!(!w.check(2 * GB, total, t) && !w.check(2 * GB, total, t)); // a short spike
        assert!(!w.check(12 * GB, total, t));
        assert!(!w.check(2 * GB, total, t) && !w.check(2 * GB, total, t));
        assert!(w.check(2 * GB, total, t)); // stays low
        assert!(!w.check(2 * GB, total, at(60))); // still the same shortage
        w.check(12 * GB, total, at(5)); // recovered, low again too soon
        assert!((0..4).all(|_| !w.check(GB, total, at(6))));
        assert!(w.check(GB, total, at(20)));
        assert_eq!(low_line(8 * GB), 8 * GB / 10);
    }

    #[test]
    fn finds_the_biggest_app() {
        let (name, bytes) = biggest_app().unwrap();
        println!("{name} {}", gb(bytes));
        assert!(name.ends_with(".exe") && bytes > GB / 100);
    }
}
