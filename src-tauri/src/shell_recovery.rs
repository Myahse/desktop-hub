use crate::db::{set_setting, DbState};
use crate::native;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::{thread, time::Duration};

const HIDDEN_MARKER: &str = "shell_hidden";
const CLEAN_MARKER: &str = "shell_clean_exit";

static GUARD_DIR: OnceLock<PathBuf> = OnceLock::new();

/// Restore taskbar + desktop icons if a prior session crashed while the shell was hidden.
/// True when it did.
pub fn recover_if_crashed(data_dir: &Path, db: &DbState) -> bool {
    let hidden = data_dir.join(HIDDEN_MARKER);
    if !hidden.is_file() {
        return false;
    }

    force_recover(data_dir);
    let _ = set_setting(&db.lock(), "pin_active", "0");
    true
}

pub fn on_shell_hidden(data_dir: &Path) {
    let _ = fs::create_dir_all(data_dir);
    let _ = fs::remove_file(data_dir.join(CLEAN_MARKER));
    let _ = fs::write(data_dir.join(HIDDEN_MARKER), std::process::id().to_string());
    spawn_watchdog(data_dir);
}

pub fn on_shell_released(data_dir: &Path) {
    let _ = fs::write(data_dir.join(CLEAN_MARKER), "1");
    let _ = fs::remove_file(data_dir.join(HIDDEN_MARKER));
}

pub fn force_recover(data_dir: &Path) {
    native::force_restore_windows_shell();
    let _ = fs::remove_file(data_dir.join(HIDDEN_MARKER));
    let _ = fs::write(data_dir.join(CLEAN_MARKER), "1");
}

pub fn was_clean_shutdown(data_dir: &Path) -> bool {
    data_dir.join(CLEAN_MARKER).is_file()
}

/// Handle `--recover-watch` / `--recover-now` when this executable is used as a watchdog.
pub fn try_cli_recovery() -> bool {
    try_cli_recovery_from_args(&std::env::args().collect::<Vec<_>>())
}

pub fn try_cli_recovery_from_args(args: &[String]) -> bool {
    if args.iter().any(|a| a == "--recover-now") {
        if let Some(dir) = parse_flag_path(args, "--state-dir") {
            force_recover(&dir);
        } else {
            native::force_restore_windows_shell();
        }
        return true;
    }

    if let Some(pid) = parse_flag_u32(args, "--recover-watch") {
        let dir = parse_flag_path(args, "--state-dir").unwrap_or_else(|| PathBuf::from("."));
        run_watchdog(pid, &dir);
        return true;
    }

    false
}

pub fn run_watchdog(pid: u32, state_dir: &Path) {
    while process_alive(pid) {
        thread::sleep(Duration::from_secs(1));
    }
    if was_clean_shutdown(state_dir) {
        return;
    }
    force_recover(state_dir);
}

/// Remember app data dir for optional recovery helpers (watchdog uses marker files).
pub fn install_exit_guard(data_dir: PathBuf) {
    let _ = GUARD_DIR.set(data_dir);
}

fn spawn_watchdog(data_dir: &Path) {
    let pid = std::process::id();

    #[cfg(windows)]
    if let Ok(exe) = std::env::current_exe() {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        if Command::new(exe)
            .args([
                "--recover-watch",
                &pid.to_string(),
                "--state-dir",
                &data_dir.to_string_lossy(),
            ])
            .creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
            .spawn()
            .is_ok()
        {
            return;
        }
    }

    if let Some(recover) = recover_binary_path() {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            const DETACHED_PROCESS: u32 = 0x0000_0008;
            const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
            if Command::new(recover)
                .args([
                    "--watch",
                    &pid.to_string(),
                    "--state-dir",
                    &data_dir.to_string_lossy(),
                ])
                .creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
                .spawn()
                .is_ok()
            {
                return;
            }
        }
    }

    spawn_powershell_watchdog(pid, data_dir);
}

fn recover_binary_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    for name in [
        "desktop-hub-recover.exe",
        "desktop-hub-recover-x86_64-pc-windows-msvc.exe",
    ] {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn parse_flag_u32(args: &[String], flag: &str) -> Option<u32> {
    args.windows(2).find_map(|w| {
        if w[0] == flag {
            w[1].parse().ok()
        } else {
            None
        }
    })
}

fn parse_flag_path(args: &[String], flag: &str) -> Option<PathBuf> {
    args.windows(2).find_map(|w| {
        if w[0] == flag {
            Some(PathBuf::from(&w[1]))
        } else {
            None
        }
    })
}

#[cfg(windows)]
pub(crate) fn process_alive(pid: u32) -> bool {
    // Opening a process isn't enough: an exited process can still be opened while anyone
    // holds a handle to it. Ask for its exit code, and close the handle (a leaked handle
    // kept the crashed copy "alive" for the watchdog and blocked the next launch).
    use windows::Win32::Foundation::{CloseHandle, STILL_ACTIVE};
    use windows::Win32::System::Threading::{GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
        if h.is_invalid() {
            return false;
        }
        let mut code = 0u32;
        let alive = GetExitCodeProcess(h, &mut code).is_ok() && code == STILL_ACTIVE.0 as u32;
        let _ = CloseHandle(h);
        alive
    }
}

#[cfg(not(windows))]
fn process_alive(_pid: u32) -> bool {
    false
}

#[cfg(windows)]
fn spawn_powershell_watchdog(pid: u32, data_dir: &Path) {
    let hidden = data_dir.join(HIDDEN_MARKER);
    let clean = data_dir.join(CLEAN_MARKER);
    let script = format!(
        r#"
$watchPid = {pid}
$hidden = '{hidden}'
$clean = '{clean}'
while (Get-Process -Id $watchPid -ErrorAction SilentlyContinue) {{ Start-Sleep -Seconds 1 }}
if (Test-Path $clean) {{ exit 0 }}
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class HubShell {{
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string w);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr p, IntPtr a, string c, string w);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
}}
"@
function Show-DesktopIcons($parent) {{
  $def = [HubShell]::FindWindowEx($parent, [IntPtr]::Zero, 'SHELLDLL_DefView', $null)
  if ($def -ne [IntPtr]::Zero) {{
    $lv = [HubShell]::FindWindowEx($def, [IntPtr]::Zero, 'SysListView32', $null)
    if ($lv -ne [IntPtr]::Zero) {{ [HubShell]::ShowWindow($lv, 5) | Out-Null }}
  }}
}}
foreach ($cls in @('Shell_TrayWnd','Shell_SecondaryTrayWnd')) {{
  $h = [HubShell]::FindWindow($cls, $null)
  if ($h -ne [IntPtr]::Zero) {{ [HubShell]::ShowWindow($h, 5) | Out-Null }}
}}
$prog = [HubShell]::FindWindow('Progman', $null)
if ($prog -ne [IntPtr]::Zero) {{ Show-DesktopIcons $prog }}
$worker = [IntPtr]::Zero
while ($true) {{
  $worker = [HubShell]::FindWindowEx([IntPtr]::Zero, $worker, 'WorkerW', $null)
  if ($worker -eq [IntPtr]::Zero) {{ break }}
  Show-DesktopIcons $worker
}}
Remove-Item $hidden -ErrorAction SilentlyContinue
"#,
        pid = pid,
        hidden = hidden.to_string_lossy().replace('\'', "''"),
        clean = clean.to_string_lossy().replace('\'', "''"),
    );
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    let _ = Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
        .spawn();
}

#[cfg(not(windows))]
fn spawn_powershell_watchdog(_pid: u32, _data_dir: &Path) {}
