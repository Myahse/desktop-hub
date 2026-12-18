//! The Recycle Bin (la corbeille) on the taskbar: how full it is, opening it, emptying it
//! (with Windows' own "are you sure?"), and files dropped on it going in (restorable).

/// (items, bytes) in the Recycle Bin, every drive together.
#[cfg(windows)]
pub fn state() -> (u64, u64) {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::{SHQueryRecycleBinW, SHQUERYRBINFO};
    let mut info = SHQUERYRBINFO { cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    unsafe {
        if SHQueryRecycleBinW(PCWSTR::null(), &mut info).is_ok() {
            return (info.i64NumItems.max(0) as u64, info.i64Size.max(0) as u64);
        }
    }
    (0, 0)
}

#[cfg(not(windows))]
pub fn state() -> (u64, u64) {
    (0, 0)
}

pub fn open() {
    let _ = std::process::Command::new("explorer.exe").arg("shell:RecycleBinFolder").spawn();
}

/// Empties it; Windows asks first (and plays its sound).
pub fn empty() {
    #[cfg(windows)]
    std::thread::spawn(|| unsafe {
        use windows::core::PCWSTR;
        use windows::Win32::UI::Shell::SHEmptyRecycleBinW;
        let _ = SHEmptyRecycleBinW(None, PCWSTR::null(), 0);
    });
}

/// Moves files to the Recycle Bin (they can be put back from there).
pub fn recycle(paths: Vec<String>) {
    #[cfg(windows)]
    std::thread::spawn(move || unsafe {
        use windows::core::PCWSTR;
        use windows::Win32::UI::Shell::{SHFileOperationW, FOF_ALLOWUNDO, FO_DELETE, SHFILEOPSTRUCTW};
        // a list of paths, each ending with 0, the whole list with another 0
        let mut from: Vec<u16> = Vec::new();
        for p in &paths {
            from.extend(p.encode_utf16());
            from.push(0);
        }
        from.push(0);
        let mut op = SHFILEOPSTRUCTW { wFunc: FO_DELETE, pFrom: PCWSTR(from.as_ptr()), fFlags: FOF_ALLOWUNDO.0 as u16, ..Default::default() };
        let ok = SHFileOperationW(&mut op) == 0 && !op.fAnyOperationsAborted.as_bool();
        if ok {
            let n = paths.len();
            crate::native_bar::notch_toast("Moved to the Recycle Bin", &format!("{n} item{}", if n == 1 { "" } else { "s" }), "trash");
        }
    });
}

pub fn size_text(bytes: u64) -> String {
    let b = bytes as f64;
    if b >= 1_073_741_824.0 {
        format!("{:.1} GB", b / 1_073_741_824.0)
    } else if b >= 1_048_576.0 {
        format!("{:.0} MB", b / 1_048_576.0)
    } else {
        format!("{:.0} KB", (b / 1024.0).max(1.0))
    }
}
