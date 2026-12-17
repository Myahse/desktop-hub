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
