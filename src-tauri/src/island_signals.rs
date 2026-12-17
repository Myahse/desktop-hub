#[cfg(windows)]
#[allow(unused_imports)]
use std::os::windows::process::CommandExt as _;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IslandDownloadProgress {
    pub label: String,
    pub title: String,
    pub pct: f32,
    pub received_bytes: u64,
    pub total_bytes: Option<u64>,
    pub speed_bps: f64,
    pub eta_sec: Option<u64>,
    /// True when bytes are moving but total size is not yet known.
    pub indeterminate: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IslandHardwareEvent {
    pub event: String,
    pub device: String,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IslandSignalsSnapshot {
    pub fps: Option<f32>,
    pub download: Option<IslandDownloadProgress>,
    pub hardware_events: Vec<IslandHardwareEvent>,
}

pub struct IslandSignals {
    inner: Mutex<IslandSignalsInner>,
}

struct IslandSignalsInner {
    last_poll: Instant,
    pending_hardware: Vec<IslandHardwareEvent>,
    #[cfg(windows)]
    fps: fps::FpsTracker,
    #[cfg(windows)]
    devices: hardware::DeviceTracker,
    #[cfg(windows)]
    downloads: downloads::DownloadTracker,
}

static SIGNALS_LISTENERS: AtomicU32 = AtomicU32::new(0);
const SIGNALS_STREAM_MS: u64 = 750;
const HARDWARE_POLL_MS: u64 = 3000;

impl IslandSignals {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(IslandSignalsInner {
                last_poll: Instant::now() - Duration::from_secs(60),
                pending_hardware: Vec::new(),
                #[cfg(windows)]
                fps: fps::FpsTracker::new(),
                #[cfg(windows)]
                devices: hardware::DeviceTracker::new(),
                #[cfg(windows)]
                downloads: downloads::DownloadTracker::new(),
            }),
        }
    }

    pub fn register_listener(&self) {
        SIGNALS_LISTENERS.fetch_add(1, Ordering::SeqCst);
    }

    pub fn unregister_listener(&self) {
        SIGNALS_LISTENERS
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| {
                Some(n.saturating_sub(1))
            })
            .ok();
    }

    #[cfg(windows)]
    pub fn poll_hardware(&self) {
        let mut inner = self.inner.lock();
        if let Some(events) = inner.devices.poll_diff() {
            inner.pending_hardware.extend(events);
        }
    }

    pub(crate) fn snapshot(&self) -> IslandSignalsSnapshot {
        let mut inner = self.inner.lock();
        let now = Instant::now();

        #[cfg(windows)]
        {
            if inner.last_poll.elapsed() >= Duration::from_millis(SIGNALS_STREAM_MS) {
                inner.last_poll = now;
            }

            let fps = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| inner.fps.sample()))
                .unwrap_or(None);
            let download = inner.downloads.poll();
            let hardware_events = std::mem::take(&mut inner.pending_hardware);

            return IslandSignalsSnapshot {
                fps,
                download,
                hardware_events,
            };
        }

        #[cfg(not(windows))]
        {
            let _ = now;
            IslandSignalsSnapshot {
                fps: None,
                download: None,
                hardware_events: std::mem::take(&mut inner.pending_hardware),
            }
        }
    }
}

#[tauri::command]
pub fn get_island_signals(signals: State<IslandSignals>) -> IslandSignalsSnapshot {
    signals.snapshot()
}

#[tauri::command]
pub fn island_signals_subscribe(signals: State<IslandSignals>) -> Result<(), String> {
    signals.register_listener();
    Ok(())
}

#[tauri::command]
pub fn island_signals_unsubscribe(signals: State<IslandSignals>) -> Result<(), String> {
    signals.unregister_listener();
    Ok(())
}

/// Windows said a device came or went (WM_DEVICECHANGE reaches the taskbar's window):
/// the hardware list is read again only then (and once a minute just in case).
static DEVICES_DIRTY: AtomicBool = AtomicBool::new(true);

pub fn devices_changed() {
    DEVICES_DIRTY.store(true, Ordering::SeqCst);
}

pub fn spawn_island_signals_stream(app: AppHandle) {
    #[cfg(windows)]
    {
        let hw_app = app.clone();
        let _ = std::thread::Builder::new().name("signals-hw".into()).spawn(move || {
            // Let the UI finish boot before touching SetupDi.
            std::thread::sleep(Duration::from_secs(3));
            let mut last_full = Instant::now();
            loop {
                std::thread::sleep(Duration::from_millis(HARDWARE_POLL_MS));
                if SIGNALS_LISTENERS.load(Ordering::SeqCst) == 0 || !crate::native::desktop_active() {
                    continue;
                }
                if !DEVICES_DIRTY.swap(false, Ordering::SeqCst) && last_full.elapsed() < Duration::from_secs(60) {
                    continue;
                }
                last_full = Instant::now();
                let Some(signals) = hw_app.try_state::<IslandSignals>() else {
                    continue;
                };
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    signals.poll_hardware();
                }));
            }
        });
    }

    let _ = std::thread::Builder::new().name("signals-stream".into()).spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(SIGNALS_STREAM_MS));
            // Listeners in the pre-loaded (hidden) shell page do not count outside desktop mode.
            if SIGNALS_LISTENERS.load(Ordering::SeqCst) == 0 || !crate::native::desktop_active() {
                continue;
            }
            let Some(signals) = app.try_state::<IslandSignals>() else {
                continue;
            };
            let snapshot = signals.snapshot();
            let _ = app.emit("island-signals", snapshot);
        }
    });
}

#[cfg(windows)]
mod fps {
    use super::*;
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::sync::OnceLock;
    use windows::core::PCSTR;
    use windows::Win32::Foundation::{LUID, NTSTATUS};
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIAdapter1, IDXGIFactory1};
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowThreadProcessId,
    };

    const D3DKMT_QUERYSTATISTICS_PROCESS: u32 = 6;
    /// See query_flip_count: keep off until the struct matches the real Windows layout.
    const FPS_QUERY_ENABLED: bool = false;

    type D3dkmtQueryStatisticsFn = unsafe extern "system" fn(*mut D3dkmtQueryStatistics) -> NTSTATUS;

    #[repr(C)]
    struct D3dkmtQueryStatistics {
        type_: u32,
        adapter_luid: LUID,
        h_process: *mut c_void,
        process_id: u64,
        node_index: u32,
        query_result: D3dkmtQueryStatisticsResult,
    }

    #[repr(C)]
    struct D3dkmtQueryStatisticsResult {
        process_node: ProcessNodeStats,
    }

    #[repr(C)]
    struct ProcessNodeStats {
        running_time: u64,
        context_switch: u32,
        flip_count: u32,
        flip_count_mp: u32,
        flip_count_async_mp: u32,
        flip_count_imm_mp: u32,
    }

    pub struct FpsTracker {
        adapter_luid: Option<LUID>,
        last_pid: u32,
        last_flip: u32,
        last_sample: Instant,
        cached_fps: Option<f32>,
    }

    impl FpsTracker {
        pub fn new() -> Self {
            Self {
                adapter_luid: None,
                last_pid: 0,
                last_flip: 0,
                last_sample: Instant::now() - Duration::from_secs(10),
                cached_fps: None,
            }
        }

        pub fn sample(&mut self) -> Option<f32> {
            if self.adapter_luid.is_none() {
                self.adapter_luid = primary_adapter_luid();
            }
            let pid = foreground_pid()?;
            if pid == std::process::id() {
                self.reset();
                return None;
            }

            let luid = *self.adapter_luid.as_ref()?;
            let flip = query_flip_count(luid, pid)?;

            let now = Instant::now();
            if pid != self.last_pid {
                self.last_pid = pid;
                self.last_flip = flip;
                self.last_sample = now;
                self.cached_fps = None;
                return None;
            }

            let elapsed = now.duration_since(self.last_sample);
            if elapsed < Duration::from_millis(700) {
                return self.cached_fps;
            }

            let delta = flip.saturating_sub(self.last_flip);
            self.last_flip = flip;
            self.last_sample = now;

            if delta == 0 {
                self.cached_fps = None;
                return None;
            }

            let fps = delta as f32 / elapsed.as_secs_f32();
            let fps = if fps.is_finite() && fps > 0.0 && fps <= 1000.0 {
                Some(fps)
            } else {
                None
            };
            self.cached_fps = fps;
            fps
        }

        fn reset(&mut self) {
            self.last_pid = 0;
            self.last_flip = 0;
            self.cached_fps = None;
        }
    }

    fn d3dkmt_query_statistics() -> Option<D3dkmtQueryStatisticsFn> {
        static FN: OnceLock<Option<D3dkmtQueryStatisticsFn>> = OnceLock::new();
        *FN.get_or_init(|| unsafe {
            let lib = LoadLibraryA(PCSTR(b"gdi32.dll\0".as_ptr())).ok()?;
            let proc = GetProcAddress(lib, PCSTR(b"D3DKMTQueryStatistics\0".as_ptr()))?;
            Some(std::mem::transmute(proc))
        })
    }

    fn query_flip_count(luid: LUID, pid: u32) -> Option<u32> {
        // Off: the struct above is far smaller than the real D3DKMT_QUERYSTATISTICS (its result
        // union is ~800 bytes and process queries need a process handle), so the kernel wrote
        // past it on the stack — harmless-looking in debug builds, a startup crash in release.
        // The game card shows play time and load without an FPS figure instead.
        if !FPS_QUERY_ENABLED {
            let _ = (luid, pid);
            return None;
        }
        let query_fn = d3dkmt_query_statistics()?;
        let mut query = D3dkmtQueryStatistics {
            type_: D3DKMT_QUERYSTATISTICS_PROCESS,
            adapter_luid: luid,
            h_process: std::ptr::null_mut(),
            process_id: pid as u64,
            node_index: 0,
            query_result: unsafe { std::mem::zeroed() },
        };
        let status = unsafe { query_fn(&mut query) };
        if status.is_err() {
            return None;
        }
        let flips = query.query_result.process_node.flip_count;
        if flips == 0 {
            return None;
        }
        Some(flips)
    }

    fn primary_adapter_luid() -> Option<LUID> {
        unsafe {
            let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
            let adapter: IDXGIAdapter1 = factory.EnumAdapters1(0).ok()?;
            adapter.GetDesc1().ok().map(|d| d.AdapterLuid)
        }
    }

    fn foreground_pid() -> Option<u32> {
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.0.is_null() {
                return None;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == 0 {
                None
            } else {
                Some(pid)
            }
        }
    }

    #[allow(dead_code)]
    const _QUERY_SIZE: usize = size_of::<D3dkmtQueryStatistics>();
}

#[cfg(windows)]
mod hardware {
    use super::*;
    use std::collections::HashSet;
    use windows::Win32::Devices::DeviceAndDriverInstallation::{
        SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo, SetupDiGetClassDevsW,
        SetupDiGetDeviceInstanceIdW, SetupDiGetDeviceRegistryPropertyW, DIGCF_ALLCLASSES,
        DIGCF_PRESENT, SETUP_DI_REGISTRY_PROPERTY, SP_DEVINFO_DATA,
    };
    use windows::Win32::Foundation::{GetLastError, WIN32_ERROR};

    const SPDRP_CLASS: SETUP_DI_REGISTRY_PROPERTY = SETUP_DI_REGISTRY_PROPERTY(7);
    const SPDRP_FRIENDLYNAME: SETUP_DI_REGISTRY_PROPERTY = SETUP_DI_REGISTRY_PROPERTY(12);

    const DEVICE_CLASSES: &[&str] = &[
        "USB",
        "Bluetooth",
        "MEDIA",
        "Media",
        "Image",
        "DiskDrive",
        "Biometric",
        "SmartCardReader",
        "AudioEndpoint",
        "HIDClass",
        "Keyboard",
        "Mouse",
        "WPD",
        "Volume",
        "PrintQueue",
        "Camera",
        "Ports",
        "Modem",
        "Net",
    ];

    const IGNORE_NAME_MARKERS: &[&str] = &[
        "root hub",
        "host controller",
        "host router",
        "enumerator",
        "generic attribute",
        "generic access",
        "device information service",
        "avrcp transport",
        "microsoft streaming",
        "virtual usb",
        "software device",
    ];

    #[derive(Debug, Clone, PartialEq, Eq, Hash)]
    struct DeviceRecord {
        id: String,
        class: String,
        name: String,
    }

    pub struct DeviceTracker {
        known: HashSet<DeviceRecord>,
        bootstrapped: bool,
    }

    impl DeviceTracker {
        pub fn new() -> Self {
            Self {
                known: HashSet::new(),
                bootstrapped: false,
            }
        }

        pub fn poll_diff(&mut self) -> Option<Vec<IslandHardwareEvent>> {
            let current = list_present_devices();
            let mut events = Vec::new();

            if !self.bootstrapped {
                self.known = current.into_iter().collect();
                self.bootstrapped = true;
                return Some(events);
            }

            let current_set: HashSet<_> = current.iter().cloned().collect();
            for dev in &current {
                if !self.known.contains(dev) {
                    events.push(IslandHardwareEvent {
                        event: "connected".into(),
                        device: dev.name.clone(),
                        kind: dev.class.clone(),
                    });
                }
            }
            for dev in &self.known {
                if !current_set.contains(dev) {
                    events.push(IslandHardwareEvent {
                        event: "disconnected".into(),
                        device: dev.name.clone(),
                        kind: dev.class.clone(),
                    });
                }
            }

            self.known = current.into_iter().collect();
            Some(events)
        }
    }

    fn list_present_devices() -> Vec<DeviceRecord> {
        unsafe {
            let dev_info = SetupDiGetClassDevsW(None, None, None, DIGCF_ALLCLASSES | DIGCF_PRESENT);
            let Ok(dev_info) = dev_info else {
                return Vec::new();
            };
            if dev_info.is_invalid() || dev_info.0 == -1isize {
                return Vec::new();
            }

            let mut out = Vec::new();
            let mut index = 0u32;
            loop {
                let mut info = SP_DEVINFO_DATA {
                    cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32,
                    ..Default::default()
                };
                if SetupDiEnumDeviceInfo(dev_info, index, &mut info).is_err() {
                    break;
                }
                index += 1;

                let id = read_instance_id(dev_info, &info);
                let class = read_registry_string(dev_info, &info, SPDRP_CLASS)
                    .unwrap_or_else(|| "Device".into());
                let name = read_registry_string(dev_info, &info, SPDRP_FRIENDLYNAME)
                    .filter(|n| !n.trim().is_empty())
                    .or_else(|| Some(class.clone()));

                let Some(id) = id else { continue };
                let Some(name) = name else { continue };
                if id.is_empty() || name.is_empty() {
                    continue;
                }
                if !class_allowed(&class) || should_ignore_name(&name) {
                    continue;
                }

                out.push(DeviceRecord {
                    id,
                    class,
                    name,
                });
            }

            let _ = SetupDiDestroyDeviceInfoList(dev_info);
            out
        }
    }

    fn class_allowed(class: &str) -> bool {
        DEVICE_CLASSES
            .iter()
            .any(|allowed| class.eq_ignore_ascii_case(allowed))
    }

    fn should_ignore_name(name: &str) -> bool {
        let lower = name.to_ascii_lowercase();
        IGNORE_NAME_MARKERS.iter().any(|m| lower.contains(m))
    }

    unsafe fn read_instance_id(
        dev_info: windows::Win32::Devices::DeviceAndDriverInstallation::HDEVINFO,
        info: &SP_DEVINFO_DATA,
    ) -> Option<String> {
        let mut required = 0u32;
        let _ = SetupDiGetDeviceInstanceIdW(dev_info, info, None, Some(&mut required));
        if required == 0 {
            return None;
        }
        let mut buf = vec![0u16; required as usize];
        SetupDiGetDeviceInstanceIdW(dev_info, info, Some(buf.as_mut_slice()), None).ok()?;
        utf16_to_string(&buf)
    }

    unsafe fn read_registry_string(
        dev_info: windows::Win32::Devices::DeviceAndDriverInstallation::HDEVINFO,
        info: &SP_DEVINFO_DATA,
        property: SETUP_DI_REGISTRY_PROPERTY,
    ) -> Option<String> {
        let mut required = 0u32;
        let err = SetupDiGetDeviceRegistryPropertyW(
            dev_info,
            info,
            property,
            None,
            None,
            Some(&mut required),
        );
        if err.is_err() && GetLastError() != WIN32_ERROR(122) {
            return None;
        }
        if required == 0 {
            return None;
        }
        let mut buf = vec![0u8; required as usize];
        SetupDiGetDeviceRegistryPropertyW(
            dev_info,
            info,
            property,
            None,
            Some(buf.as_mut_slice()),
            None,
        )
        .ok()?;
        utf16_from_bytes(&buf)
    }

    fn utf16_from_bytes(raw: &[u8]) -> Option<String> {
        if raw.len() < 2 {
            return None;
        }
        let mut units = Vec::new();
        for chunk in raw.chunks_exact(2) {
            let unit = u16::from_le_bytes([chunk[0], chunk[1]]);
            if unit == 0 {
                break;
            }
            units.push(unit);
        }
        utf16_to_string(&units)
    }

    fn utf16_to_string(units: &[u16]) -> Option<String> {
        let end = units.iter().position(|&c| c == 0).unwrap_or(units.len());
        String::from_utf16(&units[..end]).ok()
    }
}

#[cfg(windows)]
mod downloads {
    use super::*;
    use rusqlite::OpenFlags;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use walkdir::WalkDir;

    const PARTIAL_SUFFIXES: &[&str] = &[
        ".crdownload",
        ".part",
        ".partial",
        ".download",
        ".tmp",
        ".opdownload",
    ];

    /// Paused or abandoned downloads leave partial files on disk for weeks; a source
    /// only counts as live when something in it was written within this window.
    const ACTIVE_WRITE_WINDOW: Duration = Duration::from_secs(120);

    fn written_recently(meta: &fs::Metadata) -> bool {
        meta.modified()
            .ok()
            .and_then(|t| t.elapsed().ok())
            .map(|age| age <= ACTIVE_WRITE_WINDOW)
            .unwrap_or(false)
    }

    fn tree_written_recently(dir: &Path) -> bool {
        WalkDir::new(dir)
            .max_depth(3)
            .into_iter()
            .flatten()
            .filter_map(|e| e.metadata().ok())
            .any(|m| written_recently(&m))
    }

    struct TrackedDownload {
        track_key: String,
        last_bytes: u64,
        last_time: Instant,
        speed_bps: f64,
    }

    pub struct DownloadTracker {
        tracked: Option<TrackedDownload>,
    }

    impl DownloadTracker {
        pub fn new() -> Self {
            Self { tracked: None }
        }

        pub fn poll(&mut self) -> Option<IslandDownloadProgress> {
            // Nothing downloading: look again every 3 s (a full check reads folders and
            // browser databases). While something downloads, follow it every tick.
            static IDLE_UNTIL: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);
            if self.tracked.is_none() {
                if let Ok(g) = IDLE_UNTIL.lock() {
                    if g.is_some_and(|t| Instant::now() < t) {
                        return None;
                    }
                }
            }
            let Some(candidate) = scan_active_downloads() else {
                self.tracked = None;
                if let Ok(mut g) = IDLE_UNTIL.lock() {
                    *g = Some(Instant::now() + Duration::from_secs(3));
                }
                return None;
            };
            Some(self.finalize(candidate))
        }

        fn finalize(&mut self, candidate: DownloadCandidate) -> IslandDownloadProgress {
            let now = Instant::now();
            let track_key = candidate.track_key();

            let speed_bps = if let Some(prev) = self.tracked.as_ref() {
                if prev.track_key == track_key {
                    let dt = now.duration_since(prev.last_time).as_secs_f64();
                    if dt >= 0.35 {
                        let delta =
                            candidate.received_bytes.saturating_sub(prev.last_bytes) as f64;
                        (delta / dt).max(0.0)
                    } else {
                        prev.speed_bps
                    }
                } else {
                    0.0
                }
            } else {
                0.0
            };

            let total = candidate.total_bytes.filter(|t| *t > 0);
            let indeterminate = total.is_none() && candidate.received_bytes > 0;
            let pct = total
                .map(|t| (candidate.received_bytes as f32 / t as f32) * 100.0)
                .unwrap_or(0.0)
                .clamp(0.0, 100.0);

            let eta_sec = if speed_bps > 1024.0 {
                total.and_then(|t| {
                    let remaining = t.saturating_sub(candidate.received_bytes);
                    Some((remaining as f64 / speed_bps).round() as u64)
                })
            } else {
                None
            };

            self.tracked = Some(TrackedDownload {
                track_key,
                last_bytes: candidate.received_bytes,
                last_time: now,
                speed_bps,
            });

            IslandDownloadProgress {
                label: candidate.label,
                title: candidate.title,
                pct,
                received_bytes: candidate.received_bytes,
                total_bytes: total,
                speed_bps,
                eta_sec,
                indeterminate,
            }
        }
    }

    #[derive(Clone)]
    struct DownloadCandidate {
        label: String,
        title: String,
        path: PathBuf,
        received_bytes: u64,
        total_bytes: Option<u64>,
        score: u64,
    }

    impl DownloadCandidate {
        fn track_key(&self) -> String {
            format!("{}:{}", self.label, self.path.to_string_lossy())
        }
    }

    fn scan_active_downloads() -> Option<DownloadCandidate> {
        let mut best: Option<DownloadCandidate> = None;

        let mut consider = |candidate: DownloadCandidate| {
            if candidate.received_bytes == 0 {
                return;
            }
            if best.as_ref().map(|b| b.score).unwrap_or(0) < candidate.score {
                best = Some(candidate);
            }
        };

        // BITS is asked through PowerShell (a process each time): at most every 2 min.
        if let Some(bits) = poll_bits_throttled() {
            consider(bits);
        }
        // Files still downloading, found by name (cheap).
        let mut browser_busy = false;
        for dir in download_dirs() {
            if let Some(file) = scan_dir_partials(&dir) {
                browser_busy |= file.path.to_string_lossy().to_ascii_lowercase().ends_with(".crdownload");
                consider(file);
            }
        }
        // The browsers' download lists (a database copy each) only while a Chromium
        // download is actually running, and at most every 5 s.
        if browser_busy {
            static LAST: std::sync::Mutex<Option<(Instant, Option<DownloadCandidate>)>> = std::sync::Mutex::new(None);
            let found = match LAST.lock() {
                Ok(mut g) => match g.as_ref() {
                    Some((at, found)) if at.elapsed() < Duration::from_secs(5) => found.clone(),
                    _ => {
                        let found = scan_chromium_downloads();
                        *g = Some((Instant::now(), found.clone()));
                        found
                    }
                },
                Err(_) => None,
            };
            if let Some(chromium) = found {
                consider(chromium);
            }
        }
        // Steam: every 10 s.
        {
            static LAST: std::sync::Mutex<Option<(Instant, Option<DownloadCandidate>)>> = std::sync::Mutex::new(None);
            let found = match LAST.lock() {
                Ok(mut g) => match g.as_ref() {
                    Some((at, found)) if at.elapsed() < Duration::from_secs(10) => found.clone(),
                    _ => {
                        let found = scan_steam_progress();
                        *g = Some((Instant::now(), found.clone()));
                        found
                    }
                },
                Err(_) => None,
            };
            if let Some(steam) = found {
                consider(steam);
            }
        }

        best
    }

    fn poll_bits_throttled() -> Option<DownloadCandidate> {
        static LAST: std::sync::Mutex<Option<(Instant, Option<DownloadCandidate>)>> = std::sync::Mutex::new(None);
        let mut last = LAST.lock().ok()?;
        if let Some((at, found)) = last.as_ref() {
            if at.elapsed() < Duration::from_secs(120) {
                return found.clone();
            }
        }
        let found = poll_bits_transfer();
        *last = Some((Instant::now(), found.clone()));
        found
    }

    fn poll_bits_transfer() -> Option<DownloadCandidate> {
        let script = r#"
Get-BitsTransfer -AllUsers -ErrorAction SilentlyContinue |
  Where-Object { $_.JobState -in 'Transferring','Connecting' } |
  Sort-Object BytesTransferred -Descending |
  Select-Object -First 1 |
  ForEach-Object {
    [PSCustomObject]@{
      Title = if ($_.DisplayName) { $_.DisplayName } else { 'Download' }
      Received = [uint64]$_.BytesTransferred
      Total = if ($_.BytesTotal -gt 0) { [uint64]$_.BytesTotal } else { $null }
    }
  } | ConvertTo-Json -Compress
"#;
        let output = run_powershell(script).ok()?;
        if output.is_empty() {
            return None;
        }
        let value: serde_json::Value = serde_json::from_str(&output).ok()?;
        let title = value
            .get("Title")
            .and_then(|v| v.as_str())
            .unwrap_or("Download")
            .to_string();
        let received = value.get("Received").and_then(|v| v.as_u64()).unwrap_or(0);
        if received == 0 {
            return None;
        }
        let total = value.get("Total").and_then(|v| v.as_u64()).filter(|t| *t > 0);
        let score = total.unwrap_or(received);
        Some(DownloadCandidate {
            label: "Windows".into(),
            title,
            path: PathBuf::from("bits:active"),
            received_bytes: received,
            total_bytes: total,
            score,
        })
    }

    fn scan_chromium_downloads() -> Option<DownloadCandidate> {
        let mut best: Option<DownloadCandidate> = None;
        for (label, history) in chromium_history_paths() {
            if let Some(candidate) = query_chromium_history(&label, &history) {
                if best.as_ref().map(|b| b.score).unwrap_or(0) < candidate.score {
                    best = Some(candidate);
                }
            }
        }
        best
    }

    fn chromium_history_paths() -> Vec<(String, PathBuf)> {
        let mut out = Vec::new();
        let Some(local) = std::env::var_os("LOCALAPPDATA") else {
            return out;
        };
        let local = PathBuf::from(local);
        let profiles = [
            ("Chrome", local.join("Google/Chrome/User Data/Default/History")),
            ("Edge", local.join("Microsoft/Edge/User Data/Default/History")),
            (
                "Brave",
                local.join("BraveSoftware/Brave-Browser/User Data/Default/History"),
            ),
        ];
        for (label, path) in profiles {
            if path.is_file() {
                out.push((label.to_string(), path));
            }
        }
        out
    }

    fn query_chromium_history(label: &str, history: &Path) -> Option<DownloadCandidate> {
        let temp = std::env::temp_dir().join(format!(
            "hub-dl-{}-{}.db",
            label.to_ascii_lowercase(),
            std::process::id()
        ));
        if fs::copy(history, &temp).is_err() {
            return None;
        }
        let result = (|| {
            let conn = rusqlite::Connection::open_with_flags(&temp, OpenFlags::SQLITE_OPEN_READ_ONLY)
                .ok()?;
            let mut stmt = conn
                .prepare(
                    "SELECT target_path, url, received_bytes, total_bytes \
                     FROM downloads \
                     WHERE received_bytes > 0 \
                       AND (end_time = 0 OR end_time IS NULL) \
                       AND (total_bytes IS NULL OR total_bytes = 0 OR received_bytes < total_bytes) \
                     ORDER BY start_time DESC LIMIT 1",
                )
                .ok()?;
            let row = stmt
                .query_row([], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, i64>(3)?,
                    ))
                })
                .ok()?;
            let (target_path, url, received, total_raw) = row;
            let received = received.max(0) as u64;
            if received == 0 {
                return None;
            }
            let total = (total_raw > 0).then_some(total_raw as u64);
            let title = PathBuf::from(&target_path)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| url_file_name(&url));
            let score = total.unwrap_or(received);
            Some(DownloadCandidate {
                label: label.to_string(),
                title,
                path: PathBuf::from(target_path),
                received_bytes: received,
                total_bytes: total,
                score,
            })
        })();
        let _ = fs::remove_file(temp);
        result
    }

    fn url_file_name(url: &str) -> String {
        url.rsplit('/')
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or("Download")
            .split('?')
            .next()
            .unwrap_or("Download")
            .to_string()
    }

    fn scan_steam_progress() -> Option<DownloadCandidate> {
        let steam_root = steam_path()?;
        let steamapps = steam_root.join("steamapps");
        if !steamapps.is_dir() {
            return None;
        }

        let mut best: Option<DownloadCandidate> = None;
        if let Ok(entries) = fs::read_dir(&steamapps) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if !name.starts_with("appmanifest_") || !name.ends_with(".acf") {
                    continue;
                }
                let Ok(content) = fs::read_to_string(entry.path()) else {
                    continue;
                };
                let Some(downloaded) = parse_acf_u64(&content, "BytesDownloaded") else {
                    continue;
                };
                let Some(total) = parse_acf_u64(&content, "BytesToDownload") else {
                    continue;
                };
                if total <= downloaded || downloaded == 0 {
                    continue;
                }
                let manifest_live = entry.metadata().map(|m| written_recently(&m)).unwrap_or(false);
                let depot_live = parse_acf_string(&content, "appid")
                    .map(|id| tree_written_recently(&steamapps.join("downloading").join(id)))
                    .unwrap_or(false);
                if !manifest_live && !depot_live {
                    continue;
                }
                let title = parse_acf_string(&content, "name")
                    .unwrap_or_else(|| "Steam download".to_string());
                let candidate = DownloadCandidate {
                    label: "Steam".into(),
                    title,
                    path: entry.path(),
                    received_bytes: downloaded,
                    total_bytes: Some(total),
                    score: total,
                };
                if best.as_ref().map(|b| b.score).unwrap_or(0) < candidate.score {
                    best = Some(candidate);
                }
            }
        }

        if best.is_some() {
            return best;
        }

        scan_steam_downloading_folder(&steam_root)
    }

    fn scan_steam_downloading_folder(steam_root: &Path) -> Option<DownloadCandidate> {
        let downloading = steam_root.join("steamapps").join("downloading");
        if !downloading.is_dir() {
            return None;
        }
        let mut total_bytes = 0u64;
        let mut live = false;
        for entry in WalkDir::new(&downloading)
            .min_depth(1)
            .max_depth(3)
            .into_iter()
            .flatten()
        {
            if entry.file_type().is_file() {
                if let Ok(meta) = entry.metadata() {
                    total_bytes = total_bytes.saturating_add(meta.len());
                    live |= written_recently(&meta);
                }
            }
        }
        if !live || total_bytes < 256 * 1024 {
            return None;
        }
        Some(DownloadCandidate {
            label: "Steam".into(),
            title: "Game download".into(),
            path: downloading,
            received_bytes: total_bytes,
            total_bytes: None,
            score: total_bytes,
        })
    }

    fn parse_acf_u64(content: &str, key: &str) -> Option<u64> {
        parse_acf_string(content, key)?.parse().ok()
    }

    fn parse_acf_string(content: &str, key: &str) -> Option<String> {
        let needle = format!("\"{key}\"");
        for line in content.lines() {
            if !line.contains(&needle) {
                continue;
            }
            let parts: Vec<&str> = line.split('"').collect();
            if parts.len() >= 4 {
                let value = parts[3].trim();
                if !value.is_empty() {
                    return Some(value.to_string());
                }
            }
        }
        None
    }

    fn scan_dir_partials(dir: &Path) -> Option<DownloadCandidate> {
        if !dir.is_dir() {
            return None;
        }
        let mut best: Option<DownloadCandidate> = None;
        for entry in fs::read_dir(dir).ok()? {
            let entry = entry.ok()?;
            // the name first (free): only partial downloads are looked at further
            let fname = entry.file_name();
            let name = fname.to_string_lossy();
            let lower = name.to_ascii_lowercase();
            if !entry.file_type().is_ok_and(|t| t.is_file()) {
                continue;
            }
            let path = entry.path();
            let is_partial = PARTIAL_SUFFIXES
                .iter()
                .any(|s| lower.ends_with(s))
                || lower.ends_with(".!ut")
                || lower.contains(".part");
            if !is_partial {
                continue;
            }
            let meta = entry.metadata().ok()?;
            let received = meta.len();
            if received < 64 * 1024 || !written_recently(&meta) {
                continue;
            }
            let title = partial_display_name(&name);
            let total = guess_total_bytes(&path, received);
            let score = total.unwrap_or(received);
            let candidate = DownloadCandidate {
                label: "Browser".into(),
                title,
                path,
                received_bytes: received,
                total_bytes: total,
                score,
            };
            if best.as_ref().map(|b| b.score).unwrap_or(0) < candidate.score {
                best = Some(candidate);
            }
        }
        best
    }

    fn partial_display_name(name: &str) -> String {
        for suffix in PARTIAL_SUFFIXES {
            if name.ends_with(suffix) {
                return name.trim_end_matches(suffix).to_string();
            }
        }
        if name.ends_with(".!ut") {
            return name.trim_end_matches(".!ut").to_string();
        }
        name.to_string()
    }

    fn guess_total_bytes(path: &Path, received: u64) -> Option<u64> {
        let sidecar = path.with_extension("crdownload.totalBytes");
        if sidecar.is_file() {
            if let Ok(text) = fs::read_to_string(&sidecar) {
                if let Ok(n) = text.trim().parse::<u64>() {
                    if n >= received {
                        return Some(n);
                    }
                }
            }
        }
        None
    }

    fn download_dirs() -> Vec<PathBuf> {
        let mut dirs = Vec::new();
        if let Some(home) = std::env::var_os("USERPROFILE") {
            dirs.push(PathBuf::from(home).join("Downloads"));
        }
        dirs
    }

    fn steam_path() -> Option<PathBuf> {
        use windows::Win32::System::Registry::{
            RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
            REG_VALUE_TYPE,
        };
        unsafe {
            let mut key = HKEY::default();
            let sub = windows::core::w!("Software\\Valve\\Steam");
            if RegOpenKeyExW(HKEY_CURRENT_USER, sub, Some(0), KEY_READ, &mut key).is_err() {
                return None;
            }
            let mut buf = [0u16; 512];
            let mut size = (buf.len() * 2) as u32;
            let mut kind = REG_VALUE_TYPE::default();
            let name = windows::core::w!("SteamPath");
            let status = RegQueryValueExW(
                key,
                name,
                None,
                Some(&mut kind),
                Some(buf.as_mut_ptr() as *mut u8),
                Some(&mut size),
            );
            let _ = RegCloseKey(key);
            if status.is_err() || size < 2 {
                return None;
            }
            let len = (size as usize / 2).min(buf.len());
            let path = String::from_utf16_lossy(&buf[..len.saturating_sub(1)]);
            let path = path.trim().trim_matches('"');
            if path.is_empty() {
                None
            } else {
                Some(PathBuf::from(path))
            }
        }
    }

    fn run_powershell(script: &str) -> Result<String, String> {
        let output = Command::new("powershell").creation_flags(0x0800_0000)
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .output()
            .map_err(|e| format!("PowerShell failed: {e}"))?;
        if !output.status.success() {
            return Err("PowerShell command failed".into());
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }
}
