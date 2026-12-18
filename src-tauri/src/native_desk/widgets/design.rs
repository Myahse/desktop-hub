//! Design widgets: a palette grabbed from the screen, a contrast checker, and a palette and
//! font pairing a day. The ruler opens from the palette widget (and "ruler" in Spotlight).

use crate::native_desk::kit::*;
use serde_json::{json, Value};

const SWATCH: u32 = 1;
const GRAB: u32 = 50;
const RULER: u32 = 51;
const FMT: u32 = 60;
const FIELD_A: u32 = 100;
const FIELD_B: u32 = 101;
const SHUFFLE: u32 = 70;

fn copy(text: &str) {
    let t = text.to_string();
    std::thread::spawn(move || {
        let _ = crate::shelf::copy_text_now(0, &t);
    });
    crate::native_bar::notch_toast("Copied", &text.lines().next().unwrap_or("").chars().take(60).collect::<String>(), "palette");
}

fn swatches(cx: &mut Cx, colors: &[(u8, u8, u8)], top: f32, h: f32) {
    if colors.is_empty() {
        return;
    }
    let w = cx.w / colors.len() as f32;
    for (i, c) in colors.iter().enumerate() {
        let area = r(i as f32 * w, top, w - 4.0, h);
        let hover = cx.hit(SWATCH + i as u32, area);
        cx.fill(area, 8.0, (c.0, c.1, c.2, 1.0));
        if hover {
            cx.outline(area, 8.0, (255, 255, 255, 0.9), 2.0);
        }
        // the hex in black or white, whichever reads better
        let ink = if crate::design::contrast(*c, (0, 0, 0)) > 7.0 { (0, 0, 0, 0.75) } else { (255, 255, 255, 0.9) };
        cx.text(&crate::design::hex(*c), r(area.left, area.bottom - 18.0, area.right - area.left, 16.0), 9.5, 650, Al::Center, ink);
    }
}

fn pill(cx: &mut Cx, id: u32, area: windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F, label: &str) {
    let hover = cx.hit(id, area);
    cx.fill(area, 8.0, (255, 255, 255, if hover { 0.22 } else { 0.12 }));
    cx.text(label, area, 11.0, 600, Al::Center, WHITE);
}

/// A palette from what's on screen; click a colour to copy it, or copy all as code.
struct Palette {
    colors: Vec<(u8, u8, u8)>,
}

impl Widget for Palette {
    fn paint(&mut self, cx: &mut Cx) {
        if cx.preview && self.colors.is_empty() {
            self.colors = crate::design::palette_of_day(3).1;
        }
        cx.text("Palette", r(0.0, 0.0, 120.0, 18.0), 12.0, 650, Al::Left, alpha(WHITE, 0.75));
        pill(cx, GRAB, r(cx.w - 172.0, -2.0, 104.0, 22.0), "Grab screen");
        pill(cx, RULER, r(cx.w - 62.0, -2.0, 62.0, 22.0), "Ruler");
        if self.colors.is_empty() {
            cx.para("Grab the colours on your screen: what you're designing, a photo, a site.", r(0.0, 28.0, cx.w, cx.h - 28.0), 12.0, 500, alpha(WHITE, 0.7));
            return;
        }
        let sh = (cx.h - 58.0).max(30.0);
        let colors = self.colors.clone();
        swatches(cx, &colors, 26.0, sh);
        for (i, (k, label)) in [("hex", "HEX"), ("rgb", "RGB"), ("css", "CSS"), ("tailwind", "Tailwind")].iter().enumerate() {
            let w = (cx.w - 18.0) / 4.0;
            let _ = k;
            pill(cx, FMT + i as u32, r(i as f32 * (w + 6.0), cx.h - 24.0, w, 22.0), label);
        }
    }

    fn event(&mut self, ev: Ev, act: &mut Act) {
        let Ev::Click(id) = ev else { return };
        match id {
            GRAB => {
                self.colors = crate::design::screen_palette(6);
                act.save(json!({ "colors": self.colors.iter().map(|c| crate::design::hex(*c)).collect::<Vec<_>>() }));
            }
            RULER => crate::design::ruler(),
            i if (FMT..FMT + 4).contains(&i) => {
                let kind = ["hex", "rgb", "css", "tailwind"][(i - FMT) as usize];
                copy(&crate::design::export(&self.colors, kind));
            }
            i if i >= SWATCH && i < SWATCH + 16 => {
                if let Some(c) = self.colors.get((i - SWATCH) as usize) {
                    copy(&crate::design::hex(*c));
                }
            }
            _ => {}
        }
    }

    fn interval_ms(&self) -> u32 {
        60_000
    }
}

/// Two colours, their WCAG contrast, and whether text reads.
struct Contrast {
    a: String,
    b: String,
}

impl Widget for Contrast {
    fn paint(&mut self, cx: &mut Cx) {
        cx.text("Contrast", r(0.0, 0.0, cx.w, 18.0), 12.0, 650, Al::Left, alpha(WHITE, 0.75));
        let half = (cx.w - 8.0) / 2.0;
        cx.field(FIELD_A, r(0.0, 24.0, half, 28.0), &self.a, "Text #FFFFFF");
        cx.field(FIELD_B, r(half + 8.0, 24.0, half, 28.0), &self.b, "Background #1E1E2E");
        let (Some(fg), Some(bg)) = (crate::design::parse_hex(&self.a), crate::design::parse_hex(&self.b)) else {
            cx.text("Type two colours (hex)", r(0.0, 60.0, cx.w, cx.h - 60.0), 12.0, 500, Al::Center, alpha(WHITE, 0.6));
            return;
        };
        let sample = r(0.0, 60.0, cx.w, (cx.h - 60.0 - 26.0).max(30.0));
        cx.fill(sample, 10.0, (bg.0, bg.1, bg.2, 1.0));
        cx.text("Aa The quick brown fox", sample, 15.0, 600, Al::Center, (fg.0, fg.1, fg.2, 1.0));
        let ratio = crate::design::contrast(fg, bg);
        let badge = |ok: bool| if ok { (48, 209, 88, 1.0) } else { (255, 105, 97, 1.0) };
        let y = cx.h - 22.0;
        cx.text(&format!("{ratio:.2} : 1"), r(0.0, y, 90.0, 20.0), 13.0, 700, Al::Left, WHITE);
        let mut x = 96.0;
        for (label, ok) in [("AA", ratio >= 4.5), ("AAA", ratio >= 7.0), ("AA large", ratio >= 3.0)] {
            let w = cx.text_w(label, 10.5, 700) + 26.0;
            cx.fill(r(x, y, w, 20.0), 10.0, (badge(ok).0, badge(ok).1, badge(ok).2, 0.22));
            cx.text(&format!("{} {label}", if ok { "✓" } else { "✕" }), r(x, y, w, 20.0), 10.5, 700, Al::Center, badge(ok));
            x += w + 6.0;
        }
    }

    fn event(&mut self, ev: Ev, act: &mut Act) {
        fn field(id: u32, s: &mut Contrast) -> Option<&mut String> {
            match id {
                FIELD_A => Some(&mut s.a),
                FIELD_B => Some(&mut s.b),
                _ => None,
            }
        }
        match ev {
            Ev::Click(id) if id == FIELD_A || id == FIELD_B => act.focus(Some(id)),
            Ev::Char(id, ch) => {
                if let Some(f) = field(id, self) {
                    if f.len() < 9 && (ch.is_ascii_hexdigit() || ch == '#') {
                        f.push(ch);
                    }
                }
            }
            Ev::Key(id, 8) => {
                if let Some(f) = field(id, self) {
                    f.pop();
                }
            }
            Ev::Key(_, 13) | Ev::Key(_, 27) => act.focus(None),
            _ => {}
        }
        act.save(json!({ "a": self.a, "b": self.b }));
    }

    fn wants_text(&self, id: u32) -> bool {
        id == FIELD_A || id == FIELD_B
    }

    fn interval_ms(&self) -> u32 {
        60_000
    }
}

/// A palette and a font pairing a day; click a colour to copy it, shuffle for another.
struct Inspiration {
    seed: u32,
}

impl Widget for Inspiration {
    fn paint(&mut self, cx: &mut Cx) {
        let (name, colors) = crate::design::palette_of_day(self.seed);
        let (head, body) = crate::design::fonts_of_day(self.seed);
        cx.text(&format!("Today · {name}"), r(0.0, 0.0, cx.w - 80.0, 18.0), 12.0, 650, Al::Left, alpha(WHITE, 0.75));
        pill(cx, SHUFFLE, r(cx.w - 72.0, -2.0, 72.0, 22.0), "Shuffle");
        let sh = ((cx.h - 26.0) * 0.5).max(28.0);
        swatches(cx, &colors, 26.0, sh);
        let y = 26.0 + sh + 10.0;
        cx.gfx_font_text(head, "Headline in style", r(0.0, y, cx.w, 26.0), 20.0, (colors[2].0, colors[2].1, colors[2].2, 1.0));
        cx.gfx_font_text(body, &format!("{head} with {body} for the body text."), r(0.0, y + 28.0, cx.w, 18.0), 12.0, (235, 235, 245, 0.8));
    }

    fn event(&mut self, ev: Ev, act: &mut Act) {
        match ev {
            Ev::Click(SHUFFLE) => {
                self.seed = self.seed.wrapping_add(1);
                act.save(json!({ "seed": self.seed }));
            }
            Ev::Click(i) if i >= SWATCH && i < SWATCH + 8 => {
                if let Some(c) = crate::design::palette_of_day(self.seed).1.get((i - SWATCH) as usize) {
                    copy(&crate::design::hex(*c));
                }
            }
            _ => {}
        }
    }

    fn interval_ms(&self) -> u32 {
        600_000
    }
}

fn day() -> u32 {
    use chrono::Datelike;
    let d = chrono::Local::now();
    (d.year() as u32) * 400 + d.ordinal()
}

// —— Wallpaper ——

const WP_CHOOSE: u32 = 300;
const WP_FOLDER: u32 = 301;
const WP_NEXT: u32 = 302;
const WP_BACK: u32 = 303;

/// Change the wallpaper from the desktop: a picture, a folder that turns every hour, the
/// next one, or back to the one you had.
#[derive(Default)]
struct Wallpaper;

impl Widget for Wallpaper {
    fn paint(&mut self, cx: &mut Cx) {
        let (w, h) = (cx.w, cx.h);
        // the wallpaper itself, dimmed, behind the buttons
        if let Some(path) = crate::desktop_icons::wallpaper_path() {
            if let Some(bmp) = cx.image(&path) {
                cx.draw_image(&bmp, r(0.0, 0.0, w, h), 12.0);
                cx.fill(r(0.0, 0.0, w, h), 12.0, (0, 0, 0, 0.45));
            }
        }
        let folder = if cx.preview { None } else { crate::wallpaper::folder(cx.app).filter(|f| !f.is_empty()) };
        let status = match &folder {
            Some(f) => {
                let name = std::path::Path::new(f).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                format!("Changes every hour from “{name}”")
            }
            None => "Your old one is always kept".into(),
        };
        let tall = h >= 150.0;
        cx.text("Wallpaper", r(10.0, 8.0, w - 20.0, 20.0), 14.0, 700, Al::Left, WHITE);
        if tall {
            cx.text(&status, r(10.0, 28.0, w - 20.0, 16.0), 11.0, 500, Al::Left, alpha(WHITE, 0.75));
        }
        let mut buttons = vec![(WP_CHOOSE, "Choose…"), (WP_FOLDER, "Folder…")];
        if folder.is_some() {
            buttons.push((WP_NEXT, "Next"));
        }
        buttons.push((WP_BACK, "My old one"));
        // two to a row at the bottom; a short widget puts them all in one row
        let per = if tall { 2 } else { buttons.len() };
        let rows = buttons.len().div_ceil(per) as f32;
        let bh = 28.0;
        let top = h - 10.0 - rows * (bh + 6.0) + 6.0;
        let bw = (w - 20.0 - 6.0 * (per as f32 - 1.0)) / per as f32;
        for (i, (id, label)) in buttons.into_iter().enumerate() {
            let b = r(10.0 + (i % per) as f32 * (bw + 6.0), top + (i / per) as f32 * (bh + 6.0), bw, bh);
            let hot = cx.hit(id, b);
            cx.fill(b, 9.0, if id == WP_CHOOSE { (10, 132, 255, if hot { 1.0 } else { 0.85 }) } else { (255, 255, 255, if hot { 0.28 } else { 0.16 }) });
            cx.text(label, b, 12.0, 600, Al::Center, WHITE);
        }
    }

    fn event(&mut self, ev: Ev, act: &mut Act) {
        let app = act.app.clone();
        match ev {
            // File Explorer opens on its own thread: the desktop keeps drawing
            Ev::Click(WP_CHOOSE) => {
                std::thread::spawn(move || {
                    if let Some(p) = crate::wallpaper::pick(false) {
                        crate::wallpaper::set(&app, &p);
                    }
                });
            }
            Ev::Click(WP_FOLDER) => {
                std::thread::spawn(move || {
                    if let Some(d) = crate::wallpaper::pick(true) {
                        crate::wallpaper::set_folder(&app, &d, 60);
                    }
                });
            }
            Ev::Click(WP_NEXT) => {
                std::thread::spawn(move || {
                    crate::wallpaper::next(&app);
                });
            }
            Ev::Click(WP_BACK) => {
                std::thread::spawn(move || {
                    crate::wallpaper::restore(&app);
                });
            }
            _ => {}
        }
    }

    fn interval_ms(&self) -> u32 {
        5000
    }
}

pub fn defs() -> Vec<Def> {
    vec![
        Def {
            id: "design.wallpaper",
            label: "Wallpaper",
            blurb: "Change your wallpaper: a picture, a folder that turns every hour, or back to your old one",
            icon: "🖼️",
            category: "design",
            sizes: &["medium", "large"],
            styles: &[],
            glass: true,
            make: |_: Value| Box::<Wallpaper>::default(),
        },
        Def {
            id: "design.palette",
            label: "Palette",
            blurb: "Grab the colours on screen; copy as HEX, RGB, CSS or Tailwind. Has the ruler too",
            icon: "🎨",
            category: "design",
            sizes: &["medium", "large"],
            styles: &[],
            glass: true,
            make: |s: Value| {
                let colors = s["colors"].as_array().map(|a| a.iter().filter_map(|c| c.as_str().and_then(crate::design::parse_hex)).collect()).unwrap_or_default();
                Box::new(Palette { colors })
            },
        },
        Def {
            id: "design.contrast",
            label: "Contrast checker",
            blurb: "Two colours, their WCAG ratio, AA / AAA",
            icon: "🌓",
            category: "design",
            sizes: &["large", "medium"],
            styles: &[],
            glass: true,
            make: |s: Value| Box::new(Contrast { a: s["a"].as_str().unwrap_or("#FFFFFF").into(), b: s["b"].as_str().unwrap_or("#1E1E2E").into() }),
        },
        Def {
            id: "design.inspiration",
            label: "Inspiration",
            blurb: "A palette and a font pairing a day",
            icon: "✨",
            category: "design",
            sizes: &["large", "medium"],
            styles: &[],
            glass: true,
            make: |s: Value| Box::new(Inspiration { seed: s["seed"].as_u64().map(|v| v as u32).unwrap_or_else(day) }),
        },
    ]
}
