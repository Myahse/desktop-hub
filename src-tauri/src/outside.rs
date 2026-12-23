//! One settings folder, always.
//!
//! An app from the Store (or packaged like one) gives every program it starts a private copy
//! of the AppData folder. Started from one, Desktop Hub would read and save its settings in
//! that copy, and the next normal start would not know about them: presets, widgets and
//! themes seemed to come undone. So when it finds itself inside such an app, it asks Windows'
//! own shell to start it again, outside, and leaves.

/// Whether what we save in AppData lands in another app's private copy. Asked of a file, not
/// of Windows' idea of our package: a program started two steps down (from a shell inside
/// such an app) belongs to no package, and is still sent to the private copy.
#[cfg(windows)]
fn inside_an_app() -> bool {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Storage::FileSystem::{GetFinalPathNameByHandleW, GETFINALPATHNAMEBYHANDLE_FLAGS};
    let Some(base) = std::env::var_os("APPDATA") else { return false };
    let probe = std::path::Path::new(&base).join(format!("desktop-hub-where-{}.tmp", std::process::id()));
    let Ok(file) = std::fs::File::create(&probe) else { return false };
    let mut buf = [0u16; 1024];
    let n = unsafe { GetFinalPathNameByHandleW(HANDLE(file.as_raw_handle()), &mut buf, GETFINALPATHNAMEBYHANDLE_FLAGS(0)) } as usize;
    drop(file);
    let _ = std::fs::remove_file(&probe);
    is_private_copy(&String::from_utf16_lossy(&buf[..n.min(buf.len())]))
}

fn is_private_copy(path: &str) -> bool {
    let p = path.to_lowercase();
    p.contains(r"\appdata\local\packages\") && p.contains(r"\localcache\")
}

#[cfg(test)]
#[test]
fn knows_a_private_copy() {
    assert!(is_private_copy(r"\?\C:\Users\me\AppData\Local\Packages\Some.App_x1\LocalCache\Roaming\a.tmp"));
    assert!(!is_private_copy(r"\?\C:\Users\me\AppData\Roaming\a.tmp"));
}

/// True when another copy was started outside, and this one should leave.
#[cfg(windows)]
pub fn move_out() -> bool {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // `--outside`: already tried once
    if args.iter().any(|a| a == "--outside") || !inside_an_app() {
        return false;
    }
    let Ok(exe) = std::env::current_exe() else { return false };
    // the test switches are variables: they go along as arguments (see `take_env`)
    let vars = std::env::vars().filter(|(k, v)| k.starts_with("LUCENT_PROBE_") && !v.contains([' ', '"'])).map(|(k, v)| format!("--env={k}={v}"));
    let line = args.into_iter().chain(vars).chain(["--outside".to_string()]).collect::<Vec<_>>().join(" ");
    shell_start(&exe.to_string_lossy(), &line).is_ok()
}

#[cfg(not(windows))]
pub fn move_out() -> bool {
    false
}

/// Test switches handed over by the copy that moved out.
pub fn take_env() {
    for a in std::env::args() {
        if let Some((k, v)) = a.strip_prefix("--env=").and_then(|kv| kv.split_once('=')).filter(|(k, _)| k.starts_with("LUCENT_PROBE_")) {
            std::env::set_var(k, v);
        }
    }
}

/// Starts a program as if it had been opened from the desktop (Explorer starts it).
#[cfg(windows)]
fn shell_start(exe: &str, args: &str) -> windows::core::Result<()> {
    use windows::core::{Interface, BSTR};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, IDispatch, IServiceProvider, CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED};
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Shell::{
        IShellBrowser, IShellDispatch2, IShellFolderViewDual, IShellWindows, SID_STopLevelBrowser, ShellWindows, SVGIO_BACKGROUND, SWC_DESKTOP, SWFO_NEEDDISPATCH,
    };
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let windows: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER)?;
        let mut hwnd = 0i32;
        let desktop = windows.FindWindowSW(&VARIANT::from(0i32), &VARIANT::default(), SWC_DESKTOP, &mut hwnd, SWFO_NEEDDISPATCH)?;
        let browser: IShellBrowser = desktop.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
        let view: IDispatch = browser.QueryActiveShellView()?.GetItemObject(SVGIO_BACKGROUND)?;
        let shell: IShellDispatch2 = view.cast::<IShellFolderViewDual>()?.Application()?.cast()?;
        shell.ShellExecute(&BSTR::from(exe), &VARIANT::from(BSTR::from(args)), &VARIANT::default(), &VARIANT::default(), &VARIANT::default())
    }
}
