use parking_lot::Mutex;
use serde::Serialize;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};
use sysinfo::{Disks, System};
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Debug, Clone, Serialize)]
pub struct SystemStats {
    pub cpu_pct: f32,
    pub ram_used: u64,
    pub ram_total: u64,
    pub gpu_name: Option<String>,
    pub gpu_pct: Option<f32>,
    pub vram_used: Option<u64>,
    pub vram_total: Option<u64>,
    pub disk_label: Option<String>,
    pub disk_used: Option<u64>,
    pub disk_total: Option<u64>,
    pub battery_pct: Option<f32>,
    pub battery_secs_left: Option<u64>,
    pub battery_charging: Option<bool>,
    pub gpu_temp_c: Option<f32>,
}

pub struct SysMon {
    inner: std::sync::Arc<Mutex<SysMonInner>>,
}

struct SysMonInner {
    sys: System,
    last_cpu: Instant,
    last_slow: Instant,
    disks: Disks,
    gpu_ready: bool,
    /// When a GPU reading was last asked for (the GPU readers unload after a minute).
    gpu_asked: Instant,
    disk_label: Option<String>,
    disk_used: Option<u64>,
    disk_total: Option<u64>,
    battery_pct: Option<f32>,
    battery_secs_left: Option<u64>,
    battery_charging: Option<bool>,
    #[cfg(windows)]
    gpu_util: Option<pdh::PdhArray>,
    #[cfg(windows)]
    vram_usage: Option<pdh::PdhArray>,
}

static STATS_LISTENERS: AtomicU32 = AtomicU32::new(0);
const STATS_STREAM_MS: u64 = 2000;

impl SysMon {
    pub fn new() -> Self {
        Self {
            inner: std::sync::Arc::new(Mutex::new(SysMonInner {
                sys: System::new(),
                last_cpu: Instant::now(),
                last_slow: Instant::now() - Duration::from_secs(30),
                disks: Disks::new_with_refreshed_list(),
                gpu_ready: false,
                gpu_asked: Instant::now(),
                disk_label: None,
                disk_used: None,
                disk_total: None,
                battery_pct: None,
                battery_secs_left: None,
                battery_charging: None,
                #[cfg(windows)]
                gpu_util: None,
                #[cfg(windows)]
                vram_usage: None,
            })),
        }
    }

    pub fn register_listener(&self) {
        STATS_LISTENERS.fetch_add(1, Ordering::SeqCst);
    }

    pub fn unregister_listener(&self) {
        STATS_LISTENERS.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| {
            Some(n.saturating_sub(1))
        }).ok();
    }

    fn refresh_slow_metrics(&self, inner: &mut SysMonInner) {
        inner.disks.refresh(true);
        let (disk_label, disk_used, disk_total) = primary_disk(&inner.disks);
        inner.disk_label = disk_label;
        inner.disk_used = disk_used;
        inner.disk_total = disk_total;
        let (battery_pct, battery_secs_left, battery_charging) = battery_stats();
        inner.battery_pct = battery_pct;
        inner.battery_secs_left = battery_secs_left;
        inner.battery_charging = battery_charging;
        inner.last_slow = Instant::now();
    }

    fn ensure_gpu(&self, inner: &mut SysMonInner) {
        if inner.gpu_ready {
            return;
        }
        inner.gpu_ready = true;
        // lets go of them by itself, whether or not anything else is read afterwards
        let mine = self.inner.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_secs(5));
            let mut inner = mine.lock();
            Self::release_gpu(&mut inner);
            if !inner.gpu_ready {
                return;
            }
        });
        // The "GPU Engine(*)" counters make Windows keep a value for every engine of every
        // process (tens of MB, refreshed constantly). Only open them when the NVIDIA
        // library can't tell us the load and video memory.
        let nvml_works = nvidia().is_some_and(|n| n.1.is_some() && n.2.is_some());
        // The load: only the 3D engines (far fewer entries than every engine), summed per
        // graphics chip. Always read, because on a laptop the NVIDIA card often sleeps
        // at 0% while the built-in graphics do the work.
        #[cfg(windows)]
        {
            inner.gpu_util = pdh::PdhArray::open(windows::core::w!(
                r"\GPU Engine(*engtype_3D)\Utilization Percentage"
            ));
        }
        #[cfg(windows)]
        if !nvml_works {
            inner.vram_usage = pdh::PdhArray::open(windows::core::w!(
                r"\GPU Adapter Memory(*)\Dedicated Usage"
            ));
        }
        #[cfg(not(windows))]
        let _ = nvml_works;
    }

    /// Lets go of the GPU readers (Windows' GPU counters) when nothing
    /// has shown a GPU reading for ten seconds.
    fn release_gpu(inner: &mut SysMonInner) {
        if inner.gpu_ready && inner.gpu_asked.elapsed() > Duration::from_secs(10) {
            inner.gpu_ready = false;
            #[cfg(windows)]
            {
                inner.gpu_util = None;
                inner.vram_usage = None;
            }
        }
    }

    fn snapshot(&self) -> SystemStats {
        self.snapshot_with(true)
    }

    /// `gpu`: false for a light reading (CPU, memory, disk, battery) that loads nothing.
    fn snapshot_with(&self, gpu: bool) -> SystemStats {
        let mut inner = self.inner.lock();
        if gpu {
            inner.gpu_asked = Instant::now();
            self.ensure_gpu(&mut inner);
        } else {
            Self::release_gpu(&mut inner);
        }
        if inner.last_cpu.elapsed() >= sysinfo::MINIMUM_CPU_UPDATE_INTERVAL {
            inner.sys.refresh_cpu_usage();
            inner.last_cpu = Instant::now();
        }
        inner.sys.refresh_memory();
        if inner.last_slow.elapsed() >= Duration::from_secs(5) {
            self.refresh_slow_metrics(&mut inner);
        }

        let cpu_pct = inner.sys.global_cpu_usage().clamp(0.0, 100.0);
        let ram_used = inner.sys.used_memory();
        let ram_total = inner.sys.total_memory();
        let disk_label = inner.disk_label.clone();
        let disk_used = inner.disk_used;
        let disk_total = inner.disk_total;
        let battery_pct = inner.battery_pct;
        let battery_secs_left = inner.battery_secs_left;
        let battery_charging = inner.battery_charging;

        let mut gpu_name = None;
        let mut gpu_pct = None;
        let mut vram_used = None;
        let mut vram_total = None;
        let mut gpu_temp_c = None;

        #[cfg(windows)]
        if let Some(info) = dxgi_gpu().filter(|_| gpu) {
            gpu_name = Some(info.0);
            vram_total = Some(info.1);
        }

        if let Some(n) = gpu.then(nvidia).flatten() {
            gpu_name = n.0.or(gpu_name);
            gpu_pct = n.1;
            vram_used = n.2;
            vram_total = n.3.or(vram_total);
            gpu_temp_c = n.4;
        }

        #[cfg(windows)]
        {
            if let Some(q) = inner.gpu_util.as_mut() {
                // The busiest chip: the 3D load of every app, added up per chip.
                if let Some(busiest) = q.max_sum_by_luid() {
                    let busiest = busiest.clamp(0.0, 100.0);
                    gpu_pct = Some(gpu_pct.map_or(busiest, |n| n.max(busiest)));
                }
            }
            if vram_used.is_none() {
                if let Some(q) = inner.vram_usage.as_mut() {
                    vram_used = q.max_value().map(|v| v as u64);
                }
            }
        }

        SystemStats {
            cpu_pct,
            ram_used,
            ram_total,
            gpu_name,
            gpu_pct,
            vram_used,
            vram_total,
            disk_label,
            disk_used,
            disk_total,
            battery_pct,
            battery_secs_left,
            battery_charging,
            gpu_temp_c,
        }
    }
}

#[tauri::command]
pub fn get_system_stats(mon: State<SysMon>) -> SystemStats {
    mon.snapshot()
}

/// CPU, memory, disk and battery only (no GPU, which loads ~25 MB of readers).
pub fn light_stats(mon: State<SysMon>) -> SystemStats {
    mon.snapshot_with(false)
}

#[tauri::command]
pub fn stats_stream_subscribe(mon: State<SysMon>) -> Result<(), String> {
    mon.register_listener();
    Ok(())
}

#[tauri::command]
pub fn stats_stream_unsubscribe(mon: State<SysMon>) -> Result<(), String> {
    mon.unregister_listener();
    Ok(())
}

pub fn spawn_stats_stream(app: AppHandle) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(STATS_STREAM_MS));
            if STATS_LISTENERS.load(Ordering::SeqCst) == 0 {
                continue;
            }
            let Some(mon) = app.try_state::<SysMon>() else {
                continue;
            };
            let stats = mon.snapshot();
            let _ = app.emit("system-stats", stats);
        }
    });
}

fn primary_disk(disks: &Disks) -> (Option<String>, Option<u64>, Option<u64>) {
    let mut best = None::<(u64, String, u64, u64)>;
    for disk in disks.iter() {
        let total = disk.total_space();
        if total == 0 {
            continue;
        }
        let used = total.saturating_sub(disk.available_space());
        let label = disk.mount_point().to_string_lossy().trim_end_matches('\\').to_string();
        let score = total;
        if best.as_ref().map(|(s, _, _, _)| *s).unwrap_or(0) < score {
            best = Some((score, label, used, total));
        }
    }
    match best {
        Some((_, label, used, total)) => (Some(label), Some(used), Some(total)),
        None => (None, None, None),
    }
}

/// (percent, seconds left, charging), or Nones without a battery.
pub fn battery_now() -> (Option<f32>, Option<u64>, Option<bool>) {
    battery_stats()
}

fn battery_stats() -> (Option<f32>, Option<u64>, Option<bool>) {
    let Ok(manager) = starship_battery::Manager::new() else {
        return (None, None, None);
    };
    let Ok(batteries) = manager.batteries() else {
        return (None, None, None);
    };
    for bat in batteries.flatten() {
        use starship_battery::units::{ratio::percent, time::second};
        use starship_battery::State;
        let pct = bat.state_of_charge().get::<percent>() as f32;
        let charging = matches!(bat.state(), State::Charging | State::Full);
        let secs = if charging {
            bat.time_to_full()
        } else {
            bat.time_to_empty()
        }
        .map(|t| t.get::<second>() as u64);
        return (Some(pct.clamp(0.0, 100.0)), secs, Some(charging));
    }
    (None, None, None)
}

/// The NVIDIA card: name, load, memory used and there, temperature.
type Nvidia = (Option<String>, Option<f32>, Option<u64>, Option<u64>, Option<f32>);

/// Read by the helper: its library never leaves the program it was loaded in (20 MB).
/// None on a PC without an NVIDIA card (asked once).
fn nvidia() -> Option<Nvidia> {
    #[cfg(windows)]
    {
        static NONE_HERE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if NONE_HERE.load(Ordering::SeqCst) {
            return None;
        }
        // (loading it costs nothing here: only whether the file is there is looked at)
        let there = std::env::var_os("SystemRoot").is_some_and(|r| std::path::Path::new(&r).join("System32").join("nvml.dll").exists());
        if !there {
            NONE_HERE.store(true, Ordering::SeqCst);
            return None;
        }
        return crate::helper::ask("gpu", "", 0).flatten().and_then(|s| serde_json::from_str(&s).ok());
    }
    #[cfg(not(windows))]
    nvidia_here()
}

/// Reads it in this process.
pub(crate) fn nvidia_here() -> Option<Nvidia> {
    static NVML: std::sync::OnceLock<Option<nvml_wrapper::Nvml>> = std::sync::OnceLock::new();
    NVML.get_or_init(|| nvml_wrapper::Nvml::init().ok()).as_ref().and_then(nvml_stats)
}

fn nvml_stats(nv: &nvml_wrapper::Nvml) -> Option<Nvidia> {
    use nvml_wrapper::enum_wrappers::device::TemperatureSensor;
    let count = nv.device_count().ok()?;
    let mut best = None;
    for i in 0..count {
        let Ok(dev) = nv.device_by_index(i) else { continue };
        let name = dev.name().ok();
        let pct = dev.utilization_rates().ok().map(|u| u.gpu as f32);
        let mem = dev.memory_info().ok();
        let used = mem.as_ref().map(|m| m.used);
        let total = mem.as_ref().map(|m| m.total);
        let temp = dev.temperature(TemperatureSensor::Gpu).ok().map(|t| t as f32);
        let score = total.unwrap_or(0);
        if best.as_ref().map(|(s, _, _, _, _, _)| *s).unwrap_or(0) <= score {
            best = Some((score, name, pct, used, total, temp));
        }
    }
    best.map(|(_, name, pct, used, total, temp)| (name, pct, used, total, temp))
}

/// The main GPU's name and video memory (read once: they don't change).
#[cfg(windows)]
fn dxgi_gpu() -> Option<(String, u64)> {
    static ONCE: std::sync::OnceLock<Option<(String, u64)>> = std::sync::OnceLock::new();
    ONCE.get_or_init(dxgi_gpu_read).clone()
}

#[cfg(windows)]
fn dxgi_gpu_read() -> Option<(String, u64)> {
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory1, IDXGIAdapter1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE,
    };
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        let mut i = 0u32;
        let mut best: Option<(u64, String, u64)> = None;
        loop {
            let adapter: IDXGIAdapter1 = match factory.EnumAdapters1(i) {
                Ok(a) => a,
                Err(_) => break,
            };
            i += 1;
            let Ok(desc) = adapter.GetDesc1() else { continue };
            if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                continue;
            }
            let len = desc
                .Description
                .iter()
                .position(|c| *c == 0)
                .unwrap_or(desc.Description.len());
            let name = String::from_utf16_lossy(&desc.Description[..len]);
            if name.to_ascii_lowercase().contains("microsoft basic") {
                continue;
            }
            let total = desc.DedicatedVideoMemory as u64;
            if best.as_ref().map(|(s, _, _)| *s).unwrap_or(0) < total.max(1) {
                best = Some((total.max(1), name, total));
            }
        }
        best.map(|(_, name, total)| (name, total))
    }
}

#[cfg(windows)]
mod pdh {
    use windows::core::PCWSTR;
    use windows::Win32::System::Performance::{
        PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
        PdhOpenQueryW, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
    };

    const PDH_MORE_DATA: u32 = 0x8000_07D2;

    pub struct PdhArray {
        query: PDH_HQUERY,
        counter: PDH_HCOUNTER,
        primed: bool,
    }

    unsafe impl Send for PdhArray {}
    unsafe impl Sync for PdhArray {}

    impl PdhArray {
        pub fn open(path: PCWSTR) -> Option<Self> {
            unsafe {
                let mut query = PDH_HQUERY::default();
                if PdhOpenQueryW(PCWSTR::null(), 0, &mut query) != 0 {
                    return None;
                }
                let mut counter = PDH_HCOUNTER::default();
                if PdhAddEnglishCounterW(query, path, 0, &mut counter) != 0 {
                    let _ = PdhCloseQuery(query);
                    return None;
                }
                let _ = PdhCollectQueryData(query);
                Some(Self {
                    query,
                    counter,
                    primed: false,
                })
            }
        }

        pub fn max_value(&mut self) -> Option<f32> {
            self.collect().and_then(|items| {
                items
                    .into_iter()
                    .map(|(_, v)| v)
                    .max_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
            })
        }

        pub fn max_matching(&mut self, needle: &str) -> Option<f32> {
            let needle = needle.to_ascii_lowercase();
            self.collect().and_then(|items| {
                items
                    .into_iter()
                    .filter(|(name, _)| name.to_ascii_lowercase().contains(&needle))
                    .map(|(_, v)| v)
                    .max_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
            })
        }

        /// Adds the values up per graphics chip (the "luid_…" part of each name) and
        /// returns the largest total.
        pub fn max_sum_by_luid(&mut self) -> Option<f32> {
            let items = self.collect()?;
            let mut sums: std::collections::HashMap<String, f32> = std::collections::HashMap::new();
            for (name, v) in items {
                let key = name
                    .find("luid_")
                    .map(|i| name[i..].split("_phys").next().unwrap_or("").to_string())
                    .unwrap_or_default();
                *sums.entry(key).or_insert(0.0) += v;
            }
            sums.into_values().reduce(f32::max)
        }

        fn collect(&mut self) -> Option<Vec<(String, f32)>> {
            unsafe {
                let _ = PdhCollectQueryData(self.query);
                if !self.primed {
                    self.primed = true;
                    return None;
                }
                let mut buf_size = 0u32;
                let mut item_count = 0u32;
                let status = PdhGetFormattedCounterArrayW(
                    self.counter,
                    PDH_FMT_DOUBLE,
                    &mut buf_size,
                    &mut item_count,
                    None,
                );
                if status != PDH_MORE_DATA && status != 0 {
                    return None;
                }
                if buf_size == 0 {
                    return None;
                }
                let mut buf = vec![0u8; buf_size as usize];
                let items_ptr = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
                let status = PdhGetFormattedCounterArrayW(
                    self.counter,
                    PDH_FMT_DOUBLE,
                    &mut buf_size,
                    &mut item_count,
                    Some(items_ptr),
                );
                if status != 0 {
                    return None;
                }
                let mut out = Vec::new();
                for i in 0..item_count as usize {
                    let item = &*items_ptr.add(i);
                    let name = item.szName.to_string().unwrap_or_default();
                    let value = item.FmtValue.Anonymous.doubleValue;
                    if value.is_finite() && value >= 0.0 {
                        out.push((name, value as f32));
                    }
                }
                Some(out)
            }
        }
    }

    impl Drop for PdhArray {
        fn drop(&mut self) {
            unsafe {
                let _ = PdhCloseQuery(self.query);
            }
        }
    }
}
