//! "Start with Windows": a shortcut in the user's Startup folder that opens Desktop Hub
//! straight into desktop mode (`--desktop`) at sign-in. No admin rights, nothing else changed;
//! the same shortcut `scripts/startup.ps1` makes, so the two agree.

use std::path::PathBuf;

fn link() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join(r"Microsoft\Windows\Start Menu\Programs\Startup\Desktop Hub.lnk"))
}

/// The shortcut is there.
pub fn is_on() -> bool {
    link().is_some_and(|p| p.exists())
}

/// Adds or removes the shortcut. True when it's now as asked.
pub fn set(on: bool) -> bool {
    let Some(path) = link() else { return false };
    if !on {
        let _ = std::fs::remove_file(&path);
        return !path.exists();
    }
    #[cfg(windows)]
    unsafe {
        use windows::core::{Interface, HSTRING};
        use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
        use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let Ok(exe) = std::env::current_exe() else { return false };
        let Ok(sl) = CoCreateInstance::<_, IShellLinkW>(&ShellLink, None, CLSCTX_INPROC_SERVER) else { return false };
        let _ = sl.SetPath(&HSTRING::from(exe.as_os_str()));
        let _ = sl.SetArguments(&HSTRING::from("--desktop"));
        if let Some(dir) = exe.parent() {
            let _ = sl.SetWorkingDirectory(&HSTRING::from(dir.as_os_str()));
        }
        let _ = sl.SetDescription(&HSTRING::from("Desktop Hub in desktop mode"));
        let Ok(pf) = sl.cast::<IPersistFile>() else { return false };
        return pf.Save(&HSTRING::from(path.as_os_str()), true).is_ok() && path.exists();
    }
    #[cfg(not(windows))]
    false
}
