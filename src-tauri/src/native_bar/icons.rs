//! The shell's line icons (the same 24×24 shapes as src/shell/icons.tsx), as SVG
//! for Direct2D's SVG renderer, so native popovers match the web layer exactly.

fn body(name: &str) -> Option<&'static str> {
    Some(match name {
        "phone" => r#"<path d="M5.5 4h3l1.6 4.2-2.1 1.4a11 11 0 0 0 6.4 6.4l1.4-2.1 4.2 1.6v3A1.5 1.5 0 0 1 18.5 20 15.5 15.5 0 0 1 4 5.5 1.5 1.5 0 0 1 5.5 4Z"/>"#,
        "phone-down" => r#"<path transform="rotate(135 12 12)" d="M5.5 4h3l1.6 4.2-2.1 1.4a11 11 0 0 0 6.4 6.4l1.4-2.1 4.2 1.6v3A1.5 1.5 0 0 1 18.5 20 15.5 15.5 0 0 1 4 5.5 1.5 1.5 0 0 1 5.5 4Z"/>"#,
        "video" => r#"<rect x="3.5" y="6.5" width="12" height="11" rx="2.5"/><path d="m15.5 10.5 5-3v9l-5-3"/>"#,
        "bell" => r#"<path d="M6.5 16.5V11a5.5 5.5 0 0 1 11 0v5.5l1.5 1.5H5l1.5-1.5ZM10 20.5a2.2 2.2 0 0 0 4 0"/>"#,
        "plug" => r#"<path d="M9 3v4M15 3v4M7 7h10v3.5a5 5 0 0 1-10 0V7ZM12 15.5V21"/>"#,
        "download" => r#"<path d="M12 4v11M7.5 10.5 12 15l4.5-4.5M5 19.5h14"/>"#,
        "headphones" => r#"<path d="M4 15v-3a8 8 0 0 1 16 0v3"/><rect x="3.5" y="14" width="4" height="6" rx="1.6"/><rect x="16.5" y="14" width="4" height="6" rx="1.6"/>"#,
        "drive" => r#"<rect x="3.5" y="13" width="17" height="6.5" rx="2"/><path d="M5.2 13 7.6 5.6A1.5 1.5 0 0 1 9 4.5h6a1.5 1.5 0 0 1 1.4 1.1l2.4 7.4M16.5 16.3h.01"/>"#,
        "bluetooth" => r#"<path d="m7 7.5 10 9-5 4.5V3l5 4.5-10 9"/>"#,
        "mouse" => r#"<rect x="6.5" y="3" width="11" height="18" rx="5.5"/><path d="M12 7v3"/>"#,
        "camera" => r#"<path d="M4 8.5A1.5 1.5 0 0 1 5.5 7h2.3l1.5-2h5.4l1.5 2h2.3A1.5 1.5 0 0 1 20 8.5v9a1.5 1.5 0 0 1-1.5 1.5h-13A1.5 1.5 0 0 1 4 17.5v-9Z"/><circle cx="12" cy="12.8" r="3.3"/>"#,
        "wifi" => r#"<path d="M3.5 9.5a12 12 0 0 1 17 0M6.5 12.8a7.7 7.7 0 0 1 11 0M9.5 16a3.4 3.4 0 0 1 5 0"/><path d="M12 19.2h.01"/>"#,
        "home" => r#"<path d="M4 10.5 12 4l8 6.5V19a1 1 0 0 1-1 1h-4.5v-5.5h-5V20H5a1 1 0 0 1-1-1v-8.5Z"/>"#,
        "folder" => r#"<path d="M3.5 7.5a2 2 0 0 1 2-2h4l2 2.2h7a2 2 0 0 1 2 2v7.8a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2V7.5Z"/>"#,
        "sidebar" => r#"<rect x="3.5" y="4.5" width="17" height="15" rx="2.5"/><path d="M14.5 4.5v15"/>"#,
        "widgets" => r#"<rect x="4" y="4" width="7" height="7" rx="2"/><rect x="13" y="4" width="7" height="7" rx="2"/><rect x="4" y="13" width="7" height="7" rx="2"/><rect x="13" y="13" width="7" height="7" rx="2"/>"#,
        "plus" => r#"<path d="M12 5v14M5 12h14"/>"#,
        "palette" => r#"<path d="M12 3.5a8.5 8.5 0 0 0 0 17c1.3 0 1.9-.9 1.6-2-.3-1.2.4-2.3 1.7-2.3H17a3.5 3.5 0 0 0 3.5-3.5c0-5.1-3.8-9.2-8.5-9.2Z"/><circle cx="7.8" cy="11" r="1.1"/><circle cx="10.5" cy="7.4" r="1.1"/><circle cx="15" cy="7.6" r="1.1"/>"#,
        "eye-off" => r#"<path d="M3 12s3.2-6 9-6c1.6 0 3 .45 4.2 1.1M21 12s-3.2 6-9 6c-1.6 0-3-.45-4.2-1.1"/><path d="M9.9 9.9a3 3 0 0 0 4.2 4.2M4 4l16 16"/>"#,
        "lock" => r#"<rect x="5" y="10.5" width="14" height="10" rx="2.4"/><path d="M8 10.5V8a4 4 0 0 1 8 0v2.5"/>"#,
        "moon" => r#"<path d="M19.5 14.5A7.5 7.5 0 0 1 9.5 4.5a7.5 7.5 0 1 0 10 10Z"/>"#,
        "restart" => r#"<path d="M19.5 12a7.5 7.5 0 1 1-2.2-5.3"/><path d="M19.5 4.5v4.2h-4.2"/>"#,
        "power" => r#"<path d="M12 3.5v8"/><path d="M7.4 6.4a7.5 7.5 0 1 0 9.2 0"/>"#,
        "desktop" => r#"<rect x="3.5" y="4.5" width="17" height="11.5" rx="2"/><path d="M9 20h6M12 16v4"/>"#,
        "detach" => r#"<rect x="3.5" y="9" width="11.5" height="11.5" rx="2.2"/><path d="M12 4h8v8M20 4l-7.5 7.5"/>"#,
        "music" => r#"<path d="M9 18V6l10-2v12"/><circle cx="6.5" cy="18" r="2.5"/><circle cx="16.5" cy="16" r="2.5"/>"#,
        "shelf" => r#"<path d="M4 13.5V18a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-4.5"/><path d="M4 13.5 6.4 6.3A2 2 0 0 1 8.3 5h7.4a2 2 0 0 1 1.9 1.3L20 13.5h-4.3a1 1 0 0 0-.9.6l-.6 1.3a1 1 0 0 1-.9.6h-2.6a1 1 0 0 1-.9-.6l-.6-1.3a1 1 0 0 0-.9-.6Z"/>"#,
        "copy" => r#"<rect x="8.5" y="8.5" width="11" height="11" rx="2.2"/><path d="M15.5 8.5V6.2A1.7 1.7 0 0 0 13.8 4.5H6.2A1.7 1.7 0 0 0 4.5 6.2v7.6a1.7 1.7 0 0 0 1.7 1.7h2.3"/>"#,
        "close" => r#"<path d="M6.5 6.5l11 11M17.5 6.5l-11 11"/>"#,
        "trash" => r#"<path d="M4.5 7h15M10 7V5h4v2M6.5 7l1 12a1.5 1.5 0 0 0 1.5 1.4h6a1.5 1.5 0 0 0 1.5-1.4l1-12"/>"#,
        "file" => r#"<path d="M14 3.5H7.5a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h9a2 2 0 0 0 2-2V8Z"/><path d="M14 3.5V8h4.5"/>"#,
        "volume" => r#"<path d="M4 9.5v5h3.5L12 18.5v-13L7.5 9.5H4Z"/><path d="M15.5 9a4 4 0 0 1 0 6M18 6.5a7.5 7.5 0 0 1 0 11"/>"#,
        "mute" => r#"<path d="M4 9.5v5h3.5L12 18.5v-13L7.5 9.5H4Z"/><path d="M16 9.5l5 5M21 9.5l-5 5"/>"#,
        "keyboard" => r#"<rect x="3" y="6" width="18" height="12" rx="2.5"/><path d="M7 10h.01M10.3 10h.01M13.7 10h.01M17 10h.01M8 14h8"/>"#,
        "chip" => r#"<rect x="6" y="6" width="12" height="12" rx="2.2"/><rect x="9.5" y="9.5" width="5" height="5" rx="0.8"/><path d="M9.5 3v3M14.5 3v3M9.5 18v3M14.5 18v3M3 9.5h3M3 14.5h3M18 9.5h3M18 14.5h3"/>"#,
        "chevron-up" => r#"<path d="m6 14.5 6-6 6 6"/>"#,
        "chevron-left" => r#"<path d="m14.5 6-6 6 6 6"/>"#,
        "chevron-right" => r#"<path d="m9.5 6 6 6-6 6"/>"#,
        // Wi-Fi by strength: the arcs it has signal for (the weak ones are drawn faint by the caller).
        "wifi-1" => r#"<path d="M12 19.2h.01"/><path d="M9.5 16a3.4 3.4 0 0 1 5 0"/>"#,
        "wifi-2" => r#"<path d="M12 19.2h.01"/><path d="M9.5 16a3.4 3.4 0 0 1 5 0M6.5 12.8a7.7 7.7 0 0 1 11 0"/>"#,
        "wifi-off" => r#"<path d="M3.5 9.5a12 12 0 0 1 4.2-2.6M12.4 6.6a12 12 0 0 1 8.1 2.9M6.5 12.8a7.7 7.7 0 0 1 3-1.9M9.5 16a3.4 3.4 0 0 1 5 0M12 19.2h.01M4 4l16 16"/>"#,
        "ethernet" => r#"<rect x="4" y="9" width="16" height="10" rx="2"/><path d="M8 9V6h8v3M8 13v2M11 13v2M14 13v2M17 13v2"/>"#,
        "airplane" => r#"<path d="M12 3.5c.9 0 1.5 1 1.5 2.2V10l6.5 3.8v1.9l-6.5-2v4.2l2 1.6v1.5L12 20l-3.5 1v-1.5l2-1.6v-4.2l-6.5 2v-1.9L10.5 10V5.7c0-1.2.6-2.2 1.5-2.2Z"/>"#,
        "hotspot" => r#"<circle cx="12" cy="12" r="1.6"/><path d="M8.6 15.4a4.8 4.8 0 0 1 0-6.8M15.4 8.6a4.8 4.8 0 0 1 0 6.8M5.8 18.2a8.8 8.8 0 0 1 0-12.4M18.2 5.8a8.8 8.8 0 0 1 0 12.4"/>"#,
        "vpn" => r#"<path d="M12 3.5 19 6v5.5c0 4.3-3 7.6-7 9-4-1.4-7-4.7-7-9V6l7-2.5Z"/><path d="M9.2 12.2 11.2 14.2 15 10.3"/>"#,
        "sun" => r#"<circle cx="12" cy="12" r="3.6"/><path d="M12 3.5v2M12 18.5v2M3.5 12h2M18.5 12h2M6 6l1.4 1.4M16.6 16.6 18 18M18 6l-1.4 1.4M7.4 16.6 6 18"/>"#,
        "nearby" => r#"<circle cx="7" cy="12" r="2.3"/><circle cx="17" cy="7" r="2.3"/><circle cx="17" cy="17" r="2.3"/><path d="m9.1 11 5.8-2.9M9.1 13l5.8 2.9"/>"#,
        "cast" => r#"<rect x="3.5" y="5" width="17" height="12" rx="2"/><path d="M9 20.5h6M12 17v3.5"/>"#,
        "settings" => r#"<circle cx="12" cy="12" r="3"/><path d="M12 3.5v2.3M12 18.2v2.3M3.5 12h2.3M18.2 12h2.3M6 6l1.6 1.6M16.4 16.4 18 18M18 6l-1.6 1.6M7.6 16.4 6 18"/>"#,
        // The Hub's channels and window buttons.
        "brief" => r#"<path d="M4 18.5h16M7 15a5 5 0 0 1 10 0M12 5.5v2.5M5.2 9.2l1.7 1.7M18.8 9.2l-1.7 1.7"/>"#,
        "news" => r#"<rect x="4" y="5" width="13" height="14" rx="2"/><path d="M17 9h2.5v8a2 2 0 0 1-4 0M7.5 9h6M7.5 12.5h6M7.5 16h4"/>"#,
        "hash" => r#"<path d="M9.5 4 8 20M16 4l-1.5 16M4.5 9h15.5M4 15h15.5"/>"#,
        "youtube" => r#"<rect x="3.5" y="6" width="17" height="12" rx="3.5"/><path d="m10.5 9.5 4 2.5-4 2.5v-5Z"/>"#,
        "mail" => r#"<rect x="3.5" y="5.5" width="17" height="13" rx="2.5"/><path d="m4.5 7 7.5 6 7.5-6"/>"#,
        "note" => r#"<path d="M6 3.5h8.5L19 8v11a1.5 1.5 0 0 1-1.5 1.5h-11A1.5 1.5 0 0 1 5 19V5a1.5 1.5 0 0 1 1-1.5ZM14 3.5V8h5M8.5 12.5h7M8.5 16h5"/>"#,
        "calendar" => r#"<rect x="4" y="5.5" width="16" height="14.5" rx="2.5"/><path d="M4 10h16M8.5 3.5v4M15.5 3.5v4"/>"#,
        "bulb" => r#"<path d="M9 17.5h6M10 20.5h4M12 3.5a6 6 0 0 0-3.6 10.8c.6.5 1 1.2 1 2V17h5.2v-.7c0-.8.4-1.5 1-2A6 6 0 0 0 12 3.5Z"/>"#,
        "link" => r#"<path d="M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1"/>"#,
        "min" => r#"<path d="M6 12h12"/>"#,
        "max" => r#"<rect x="6" y="6" width="12" height="12" rx="1.5"/>"#,
        "restore" => r#"<rect x="5.5" y="8.5" width="10" height="10" rx="1.5"/><path d="M8.5 8.5V6.5A1 1 0 0 1 9.5 5.5h8a1 1 0 0 1 1 1v8a1 1 0 0 1-1 1h-2"/>"#,
        "pin" => r#"<path d="M14.5 4 20 9.5l-3 1.5-3.5 3.5.5 4-1.5 1.5-4-4L5 19.5M10 9l3.5-3.5L14.5 4"/><path d="m8.5 11.5 4 4"/>"#,
        "refresh" => r#"<path d="M19.5 12a7.5 7.5 0 1 1-2.2-5.3M19.5 4.5v4.2h-4.2"/>"#,
        "external" => r#"<path d="M13.5 5.5h5v5M18.5 5.5 11 13M17 14v4a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 5 18V8.5A1.5 1.5 0 0 1 6.5 7h4"/>"#,
        "edit" => r#"<path d="M5 19l1-4L15.5 5.5a2.1 2.1 0 0 1 3 3L9 18l-4 1ZM14 7l3 3"/>"#,
        "check" => r#"<path d="M5 12.5 10 17.5 19 7"/>"#,
        "goal" => r#"<circle cx="12" cy="12" r="8.5"/><circle cx="12" cy="12" r="4.5"/><circle cx="12" cy="12" r="0.8"/>"#,
        "clock-sm" => r#"<circle cx="12" cy="12" r="8.5"/><path d="M12 7.5V12l3 2"/>"#,
        "search" => r#"<circle cx="10.5" cy="10.5" r="6"/><path d="m15 15 5 5"/>"#,
        "gamepad" => r#"<path d="M8 7.5h8a5 5 0 0 1 4.9 4l.7 3.6a2.4 2.4 0 0 1-4.2 1.9L15.5 15h-7l-1.9 2a2.4 2.4 0 0 1-4.2-1.9l.7-3.6A5 5 0 0 1 8 7.5z"/><path d="M8.5 10v3M7 11.5h3M15.5 10.5v.01M17 12.5v.01"/>"#,
        "tasks" => r#"<path d="m4 7 1.5 1.5L8.5 5.5M4 16l1.5 1.5 3-3M12 7h8M12 16h8"/>"#,
        "code" => r#"<path d="m8 7.5-4.5 4.5L8 16.5M16 7.5l4.5 4.5-4.5 4.5M13.6 5.5l-3.2 13"/>"#,
        "learn" => r#"<path d="M5 5.5h14a1.5 1.5 0 0 1 1.5 1.5v8a1.5 1.5 0 0 1-1.5 1.5h-7l-4 3v-3H5A1.5 1.5 0 0 1 3.5 15V7A1.5 1.5 0 0 1 5 5.5z"/><path d="M8.5 9.5h7M8.5 12.5h4.5"/>"#,
        "sparkle" => r#"<path d="M12 4v4M12 16v4M4 12h4M16 12h4M7 7l2 2M15 15l2 2M17 7l-2 2M9 15l-2 2"/>"#,
        _ => return None,
    })
}

/// A complete SVG document for icon `name`, stroked in `color`.
pub fn markup(name: &str, color: (u8, u8, u8, f32)) -> Option<String> {
    let body = body(name)?;
    let (r, g, b, a) = color;
    Some(format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="100%" height="100%" fill="none" stroke="rgb({r},{g},{b})" stroke-opacity="{a}" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">{body}</svg>"#
    ))
}
