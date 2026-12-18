//! Designer tools: a palette from what's on screen, colour maths (contrast, formats), a
//! palette and font pairing a day, and a pixel ruler drawn over the screen.

/// The main colours on the screen right now (up to `n`), most present first.
#[cfg(windows)]
pub fn screen_palette(n: usize) -> Vec<(u8, u8, u8)> {
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
    unsafe {
        let (w, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        // a small copy is plenty for colours
        let (sw, sh) = (w / 8, h / 8);
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen));
        let bmp = CreateCompatibleBitmap(screen, sw, sh);
        let old = SelectObject(mem, bmp.into());
        let _ = SetStretchBltMode(mem, HALFTONE);
        let _ = StretchBlt(mem, 0, 0, sw, sh, Some(screen), 0, 0, w, h, SRCCOPY);
        let mut bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: sw, biHeight: -sh, biPlanes: 1, biBitCount: 32, ..Default::default() },
            ..Default::default()
        };
        let mut px = vec![0u8; (sw * sh * 4) as usize];
        GetDIBits(mem, bmp, 0, sh as u32, Some(px.as_mut_ptr() as *mut _), &mut bi, DIB_RGB_COLORS);
        SelectObject(mem, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        quantize(px.chunks(4).map(|c| (c[2], c[1], c[0])), n)
    }
}

#[cfg(not(windows))]
pub fn screen_palette(_n: usize) -> Vec<(u8, u8, u8)> {
    Vec::new()
}

/// Groups colours into buckets and keeps the biggest ones that look different.
fn quantize(px: impl Iterator<Item = (u8, u8, u8)>, n: usize) -> Vec<(u8, u8, u8)> {
    use std::collections::HashMap;
    let mut buckets: HashMap<u16, (u64, u64, u64, u64)> = HashMap::new();
    for (r, g, b) in px {
        let k = ((r as u16 >> 3) << 10) | ((g as u16 >> 3) << 5) | (b as u16 >> 3);
        let e = buckets.entry(k).or_default();
        e.0 += r as u64;
        e.1 += g as u64;
        e.2 += b as u64;
        e.3 += 1;
    }
    let mut v: Vec<((u8, u8, u8), u64)> = buckets.values().map(|(r, g, b, c)| (((r / c) as u8, (g / c) as u8, (b / c) as u8), *c)).collect();
    v.sort_by(|a, b| b.1.cmp(&a.1));
    let mut out: Vec<(u8, u8, u8)> = Vec::new();
    for (c, _) in v {
        let far = out.iter().all(|o| {
            let d = (o.0 as i32 - c.0 as i32).pow(2) + (o.1 as i32 - c.1 as i32).pow(2) + (o.2 as i32 - c.2 as i32).pow(2);
            d > 40 * 40
        });
        if far {
            out.push(c);
            if out.len() == n {
                break;
            }
        }
    }
    out
}

pub fn hex(c: (u8, u8, u8)) -> String {
    format!("#{:02X}{:02X}{:02X}", c.0, c.1, c.2)
}

pub fn parse_hex(s: &str) -> Option<(u8, u8, u8)> {
    let s = s.trim().trim_start_matches('#');
    let s = if s.len() == 3 { s.chars().flat_map(|c| [c, c]).collect::<String>() } else { s.to_string() };
    if s.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(&s, 16).ok()?;
    Some(((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

/// WCAG contrast ratio between two colours (1–21).
pub fn contrast(a: (u8, u8, u8), b: (u8, u8, u8)) -> f32 {
    let lum = |c: (u8, u8, u8)| {
        let ch = |v: u8| {
            let s = v as f32 / 255.0;
            if s <= 0.03928 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * ch(c.0) + 0.7152 * ch(c.1) + 0.0722 * ch(c.2)
    };
    let (l1, l2) = (lum(a), lum(b));
    (l1.max(l2) + 0.05) / (l1.min(l2) + 0.05)
}

/// The palette as text for code: "hex", "rgb", "css" or "tailwind".
pub fn export(colors: &[(u8, u8, u8)], kind: &str) -> String {
    match kind {
        "rgb" => colors.iter().map(|c| format!("rgb({}, {}, {})", c.0, c.1, c.2)).collect::<Vec<_>>().join("\n"),
        "css" => format!(":root {{\n{}\n}}", colors.iter().enumerate().map(|(i, c)| format!("  --color-{}: {};", i + 1, hex(*c))).collect::<Vec<_>>().join("\n")),
        "tailwind" => format!(
            "colors: {{\n  palette: {{\n{}\n  }}\n}}",
            colors.iter().enumerate().map(|(i, c)| format!("    {}: '{}',", (i + 1) * 100, hex(*c))).collect::<Vec<_>>().join("\n")
        ),
        _ => colors.iter().map(|c| hex(*c)).collect::<Vec<_>>().join(", "),
    }
}

fn hsl(h: f32, s: f32, l: f32) -> (u8, u8, u8) {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = (h.rem_euclid(360.0)) / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    (((r + m) * 255.0) as u8, ((g + m) * 255.0) as u8, ((b + m) * 255.0) as u8)
}

/// A palette for day `seed`: a scheme from colour theory around a hue, and its name.
pub fn palette_of_day(seed: u32) -> (&'static str, Vec<(u8, u8, u8)>) {
    let h = (seed.wrapping_mul(137)) as f32 % 360.0;
    let schemes: [(&str, [(f32, f32, f32); 5]); 5] = [
        ("Analogous", [(h - 30.0, 0.55, 0.45), (h - 15.0, 0.6, 0.55), (h, 0.65, 0.5), (h + 15.0, 0.6, 0.6), (h + 30.0, 0.5, 0.7)]),
        ("Complementary", [(h, 0.6, 0.35), (h, 0.55, 0.55), (h, 0.25, 0.92), (h + 180.0, 0.6, 0.6), (h + 180.0, 0.65, 0.4)]),
        ("Triadic", [(h, 0.6, 0.5), (h + 120.0, 0.55, 0.55), (h + 240.0, 0.55, 0.55), (h, 0.2, 0.92), (h, 0.25, 0.15)]),
        ("Split", [(h, 0.65, 0.5), (h + 150.0, 0.5, 0.55), (h + 210.0, 0.5, 0.55), (h, 0.15, 0.95), (h, 0.3, 0.18)]),
        ("Monochrome", [(h, 0.5, 0.2), (h, 0.5, 0.35), (h, 0.5, 0.5), (h, 0.5, 0.68), (h, 0.5, 0.85)]),
    ];
    let (name, parts) = schemes[(seed / 7) as usize % schemes.len()];
    (name, parts.iter().map(|(h, s, l)| hsl(*h, *s, *l)).collect())
}

/// A font pairing for day `seed`: (headings, body), from fonts every Windows PC has.
pub fn fonts_of_day(seed: u32) -> (&'static str, &'static str) {
    const PAIRS: [(&str, &str); 8] = [
        ("Georgia", "Segoe UI"),
        ("Bahnschrift", "Segoe UI Variable Text"),
        ("Cambria", "Calibri"),
        ("Segoe UI Black", "Georgia"),
        ("Constantia", "Corbel"),
        ("Sitka Heading", "Sitka Text"),
        ("Franklin Gothic Medium", "Candara"),
        ("Palatino Linotype", "Segoe UI Variable Text"),
    ];
    PAIRS[seed as usize % PAIRS.len()]
}

// ——— The ruler: a see-through layer over the screen; drag to measure ———

#[cfg(windows)]
pub fn ruler() {
    std::thread::Builder::new().name("ruler".into()).spawn(|| unsafe { ruler_run() }).ok();
}

#[cfg(not(windows))]
pub fn ruler() {}

#[cfg(windows)]
static DRAG: std::sync::Mutex<Option<((i32, i32), (i32, i32))>> = std::sync::Mutex::new(None);

#[cfg(windows)]
unsafe fn ruler_run() {
    use windows::core::w;
    use windows::Win32::Foundation::*;
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::*;

    unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        let pt = || ((lp.0 & 0xffff) as i16 as i32, ((lp.0 >> 16) & 0xffff) as i16 as i32);
        match msg {
            WM_LBUTTONDOWN => {
                let p = pt();
                *DRAG.lock().unwrap() = Some((p, p));
                let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetCapture(hwnd);
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                if wp.0 & 1 != 0 {
                    if let Some(d) = DRAG.lock().unwrap().as_mut() {
                        d.1 = pt();
                    }
                    let _ = InvalidateRect(Some(hwnd), None, true);
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let _ = windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
                LRESULT(0)
            }
            WM_KEYDOWN if wp.0 == 0x1B => {
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_RBUTTONUP => {
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut ps);
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let bg = CreateSolidBrush(COLORREF(0x00201810));
                FillRect(dc, &rc, bg);
                let _ = DeleteObject(bg.into());
                SetBkMode(dc, TRANSPARENT);
                SetTextColor(dc, COLORREF(0x00FFFFFF));
                let font = CreateFontW(-22, 0, 0, 0, 600, 0, 0, 0, Default::default(), Default::default(), Default::default(), Default::default(), 0, w!("Segoe UI"));
                let old = SelectObject(dc, font.into());
                let tip: Vec<u16> = "Drag to measure · Esc or right-click to close".encode_utf16().collect();
                let mut tr = RECT { left: 0, top: 24, right: rc.right, bottom: 60 };
                DrawTextW(dc, &mut tip.clone(), &mut tr, DT_CENTER | DT_SINGLELINE);
                if let Some(((x0, y0), (x1, y1))) = *DRAG.lock().unwrap() {
                    let r = RECT { left: x0.min(x1), top: y0.min(y1), right: x0.max(x1), bottom: y0.max(y1) };
                    let pen = CreatePen(PS_SOLID, 2, COLORREF(0x0000D7FF));
                    let op = SelectObject(dc, pen.into());
                    let ob = SelectObject(dc, GetStockObject(NULL_BRUSH));
                    let _ = Rectangle(dc, r.left, r.top, r.right, r.bottom);
                    SelectObject(dc, ob);
                    SelectObject(dc, op);
                    let _ = DeleteObject(pen.into());
                    let (w, h) = (r.right - r.left, r.bottom - r.top);
                    let diag = ((w * w + h * h) as f32).sqrt().round() as i32;
                    let label: Vec<u16> = format!("{w} × {h} px   ·   {diag} px across").encode_utf16().collect();
                    let mut lr = RECT { left: r.left, top: r.bottom + 6, right: r.left + 600, bottom: r.bottom + 40 };
                    DrawTextW(dc, &mut label.clone(), &mut lr, DT_LEFT | DT_SINGLELINE);
                }
                SelectObject(dc, old);
                let _ = DeleteObject(font.into());
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }

    let Ok(hinst) = GetModuleHandleW(None) else { return };
    let wc = WNDCLASSW { lpfnWndProc: Some(proc_), hInstance: hinst.into(), lpszClassName: w!("DesktopHubRuler"), hCursor: LoadCursorW(None, IDC_CROSS).unwrap_or_default(), ..Default::default() };
    RegisterClassW(&wc);
    *DRAG.lock().unwrap() = None;
    let (sw, sh) = (GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
    let (sx, sy) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN));
    let Ok(hwnd) = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED, w!("DesktopHubRuler"), w!("Ruler"), WS_POPUP, sx, sy, sw, sh, None, None, Some(hinst.into()), None) else { return };
    // a faint veil: you see the screen through it
    let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 150, LWA_ALPHA);
    let _ = ShowWindow(hwnd, SW_SHOW);
    let _ = SetForegroundWindow(hwnd);
    let mut msg = MSG::default();
    while GetMessageW(&mut msg, None, 0, 0).as_bool() {
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
}
