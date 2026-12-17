use crate::db::{get_setting, set_setting, DbState};
use crate::openrgb::{self, OpenRgbStatus};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use tauri::{AppHandle, Manager, State};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AmbientSettings {
    pub enabled: bool,
    pub keyboard: bool,
    pub wallpaper: bool,
    pub openrgb_host: String,
    pub last_r: u8,
    pub last_g: u8,
    pub last_b: u8,
    pub last_reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AmbientStatus {
    pub settings: AmbientSettings,
    pub openrgb: OpenRgbStatus,
    pub wallpaper_path: Option<String>,
}

fn load_settings(db: &DbState) -> AmbientSettings {
    let conn = db.lock();
    let flag = |key: &str, default: bool| {
        get_setting(&conn, key)
            .map(|v| v == "1")
            .unwrap_or(default)
    };
    let num = |key: &str, default: u8| {
        get_setting(&conn, key)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    };
    AmbientSettings {
        enabled: flag("ambient_enabled", false),
        keyboard: flag("ambient_keyboard", true),
        wallpaper: flag("ambient_wallpaper", false),
        openrgb_host: get_setting(&conn, "ambient_openrgb_host")
            .unwrap_or_else(|_| "127.0.0.1:6742".into()),
        last_r: num("ambient_last_r", 212),
        last_g: num("ambient_last_g", 163),
        last_b: num("ambient_last_b", 92),
        last_reason: get_setting(&conn, "ambient_last_reason").unwrap_or_default(),
    }
}

fn save_color(db: &DbState, r: u8, g: u8, b: u8, reason: &str) {
    let conn = db.lock();
    let _ = set_setting(&conn, "ambient_last_r", &r.to_string());
    let _ = set_setting(&conn, "ambient_last_g", &g.to_string());
    let _ = set_setting(&conn, "ambient_last_b", &b.to_string());
    let _ = set_setting(&conn, "ambient_last_reason", reason);
}

fn wallpaper_file(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("ambient_wallpaper.bmp"))
}

/// Write a simple 24-bit BMP gradient (landscape) tinted with the ambient color.
fn write_gradient_bmp(path: &PathBuf, r: u8, g: u8, b: u8) -> Result<(), String> {
    const W: i32 = 1920;
    const H: i32 = 1080;
    let row_stride = ((W * 3 + 3) / 4) * 4;
    let pixel_size = (row_stride * H) as u32;
    let file_size = 54 + pixel_size;

    let mut file = File::create(path).map_err(|e| e.to_string())?;
    // BITMAPFILEHEADER
    file.write_all(b"BM").map_err(|e| e.to_string())?;
    file.write_all(&file_size.to_le_bytes()).map_err(|e| e.to_string())?;
    file.write_all(&0u16.to_le_bytes()).map_err(|e| e.to_string())?;
    file.write_all(&0u16.to_le_bytes()).map_err(|e| e.to_string())?;
    file.write_all(&54u32.to_le_bytes()).map_err(|e| e.to_string())?;
    // BITMAPINFOHEADER
    file.write_all(&40u32.to_le_bytes()).map_err(|e| e.to_string())?;
    file.write_all(&W.to_le_bytes()).map_err(|e| e.to_string())?;
    file.write_all(&H.to_le_bytes()).map_err(|e| e.to_string())?;
    file.write_all(&1u16.to_le_bytes()).map_err(|e| e.to_string())?;
    file.write_all(&24u16.to_le_bytes()).map_err(|e| e.to_string())?;
    file.write_all(&0u32.to_le_bytes()).map_err(|e| e.to_string())?;
    file.write_all(&pixel_size.to_le_bytes()).map_err(|e| e.to_string())?;
    file.write_all(&2835u32.to_le_bytes()).map_err(|e| e.to_string())?;
    file.write_all(&2835u32.to_le_bytes()).map_err(|e| e.to_string())?;
    file.write_all(&0u32.to_le_bytes()).map_err(|e| e.to_string())?;
    file.write_all(&0u32.to_le_bytes()).map_err(|e| e.to_string())?;

    let mut row = vec![0u8; row_stride as usize];
    for y in 0..H {
        for x in 0..W {
            let fx = x as f32 / W as f32;
            let fy = y as f32 / H as f32;
            let mix = 0.25 + 0.55 * fx + 0.2 * fy;
            let pr = ((r as f32) * mix).clamp(0.0, 255.0) as u8;
            let pg = ((g as f32) * mix * 0.85).clamp(0.0, 255.0) as u8;
            let pb = ((b as f32) * (1.1 - mix * 0.4)).clamp(0.0, 255.0) as u8;
            // darken base so it's desktop-friendly
            let pr = (pr as u16 * 2 / 3) as u8;
            let pg = (pg as u16 * 2 / 3) as u8;
            let pb = (pb as u16 * 2 / 3) as u8;
            let i = (x * 3) as usize;
            row[i] = pb;
            row[i + 1] = pg;
            row[i + 2] = pr;
        }
        file.write_all(&row).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(windows)]
fn set_windows_wallpaper(path: &PathBuf) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    const SPI_SETDESKWALLPAPER: u32 = 0x0014;
    const SPIF_UPDATEINIFILE: u32 = 0x01;
    const SPIF_SENDCHANGE: u32 = 0x02;
    #[link(name = "user32")]
    extern "system" {
        fn SystemParametersInfoW(
            ui_action: u32,
            ui_param: u32,
            pv_param: *mut std::ffi::c_void,
            f_win_ini: u32,
        ) -> i32;
    }
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            wide.as_ptr() as *mut _,
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
    };
    if ok == 0 {
        Err("Windows refused to set wallpaper".into())
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
fn set_windows_wallpaper(_path: &PathBuf) -> Result<(), String> {
    Err("Wallpaper ambient is only supported on Windows".into())
}

/// The user's Windows wallpaper is theirs: the ambient wash never replaces it any more.
/// It only writes the tinted image (for anything that wants to preview it).
fn apply_wallpaper(app: &AppHandle, r: u8, g: u8, b: u8) -> Result<PathBuf, String> {
    let path = wallpaper_file(app)?;
    write_gradient_bmp(&path, r, g, b)?;
    let _ = set_windows_wallpaper; // kept for reference, never called
    Ok(path)
}

#[tauri::command]
pub fn get_ambient_status(app: AppHandle, db: State<DbState>) -> Result<AmbientStatus, String> {
    let settings = load_settings(&db);
    let openrgb = if settings.keyboard {
        openrgb::probe(&settings.openrgb_host)
    } else {
        OpenRgbStatus {
            ok: false,
            message: "Keyboard lighting disabled".into(),
            devices: 0,
        }
    };
    let wallpaper_path = wallpaper_file(&app)
        .ok()
        .filter(|p| p.exists())
        .map(|p| p.to_string_lossy().to_string());
    Ok(AmbientStatus {
        settings,
        openrgb,
        wallpaper_path,
    })
}

#[tauri::command]
pub fn set_ambient_settings(
    db: State<DbState>,
    enabled: bool,
    keyboard: bool,
    wallpaper: bool,
    openrgb_host: String,
) -> Result<AmbientSettings, String> {
    {
        let conn = db.lock();
        set_setting(&conn, "ambient_enabled", if enabled { "1" } else { "0" })?;
        set_setting(&conn, "ambient_keyboard", if keyboard { "1" } else { "0" })?;
        set_setting(&conn, "ambient_wallpaper", if wallpaper { "1" } else { "0" })?;
        set_setting(
            &conn,
            "ambient_openrgb_host",
            if openrgb_host.trim().is_empty() {
                "127.0.0.1:6742"
            } else {
                openrgb_host.trim()
            },
        )?;
    }
    Ok(load_settings(&db))
}

#[tauri::command]
pub fn apply_ambient_color(
    app: AppHandle,
    db: State<DbState>,
    r: u8,
    g: u8,
    b: u8,
    reason: String,
    force: Option<bool>,
) -> Result<AmbientStatus, String> {
    let settings = load_settings(&db);
    if !settings.enabled && !force.unwrap_or(false) {
        return Err("Ambient mode is not activated".into());
    }

    save_color(&db, r, g, b, &reason);

    if settings.keyboard || force.unwrap_or(false) {
        let _ = openrgb::apply_color(&settings.openrgb_host, r, g, b);
    }
    if settings.wallpaper || force.unwrap_or(false) {
        let _ = apply_wallpaper(&app, r, g, b);
    }

    get_ambient_status(app, db)
}

#[tauri::command]
pub fn pulse_ambient(
    app: AppHandle,
    db: State<DbState>,
    kind: String,
) -> Result<AmbientStatus, String> {
    let (r, g, b, reason) = match kind.as_str() {
        "mail" => (220u8, 90, 70, "mail"),
        "event" | "birthday" => (212u8, 163, 92, "event"),
        "music" => (90u8, 170, 140, "music"),
        "news" => (70u8, 140, 190, "news"),
        "alert" => (230u8, 60, 60, "alert"),
        "idle" => (40u8, 55, 48, "idle"),
        _ => (212u8, 163, 92, "pulse"),
    };
    apply_ambient_color(app, db, r, g, b, reason.into(), Some(true))
}

/// Used by scheduler when ambient is on and a reminder fires.
pub fn react_for_reminder(app: &AppHandle, db: &DbState) {
    let settings = load_settings(db);
    if !settings.enabled {
        return;
    }
    save_color(db, 212, 163, 92, "reminder");
    if settings.keyboard {
        let _ = openrgb::apply_color(&settings.openrgb_host, 212, 163, 92);
    }
    if settings.wallpaper {
        let _ = apply_wallpaper(app, 212, 163, 92);
    }
}
