//! Anime widgets: this season, your watching list with countdowns, new manga chapters, and a
//! Japanese word a day. Data comes from `crate::otaku` (AniList and MangaDex, read on workers).

use crate::native_desk::kit::*;
use serde_json::Value;

const ITEM: u32 = 1;

fn cover(cx: &mut Cx, url: &str, area: windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F) {
    cx.fill(area, 6.0, (255, 255, 255, 0.08));
    if !url.is_empty() && !cx.preview {
        if let Some(bmp) = cx.image(url) {
            cx.draw_image(&bmp, area, 6.0);
        }
    }
}

/// This season's popular shows: covers in a row (or grid), the next episode under each.
#[derive(Default)]
struct Season {
    urls: Vec<String>,
}

impl Widget for Season {
    fn paint(&mut self, cx: &mut Cx) {
        let shows = if cx.preview { Vec::new() } else { crate::otaku::seasonal() };
        cx.text(&crate::otaku::season_label(), r(0.0, 0.0, cx.w, 18.0), 12.0, 650, Al::Left, alpha(WHITE, 0.75));
        self.urls.clear();
        if shows.is_empty() {
            let msg = if cx.preview { "This season's anime" } else { "Loading this season…" };
            cx.text(msg, r(0.0, 18.0, cx.w, cx.h - 18.0), 12.0, 500, Al::Center, alpha(WHITE, 0.7));
            return;
        }
        let (cw, ch) = (78.0, 136.0);
        let cols = ((cx.w + 8.0) / (cw + 8.0)).floor().max(1.0) as usize;
        let rows = ((cx.h - 22.0 + 8.0) / (ch + 8.0)).floor().max(1.0) as usize;
        for (i, s) in shows.iter().take(cols * rows).enumerate() {
            let (x, y) = ((i % cols) as f32 * (cw + 8.0), 22.0 + (i / cols) as f32 * (ch + 8.0));
            let area = r(x, y, cw, 104.0);
            let hover = cx.hit(ITEM + i as u32, r(x, y, cw, ch));
            cover(cx, &s.cover, area);
            if hover {
                cx.outline(area, 6.0, (255, 255, 255, 0.6), 1.5);
            }
            cx.text(&s.title, r(x, y + 106.0, cw, 14.0), 10.0, 600, Al::Left, WHITE);
            let when = s.next.map(|(at, ep)| format!("Ep {ep} {}", crate::otaku::countdown(at))).unwrap_or_else(|| "finished".into());
            cx.text(&when, r(x, y + 120.0, cw, 13.0), 9.5, 500, Al::Left, alpha(WHITE, 0.65));
            self.urls.push(s.url.clone());
        }
    }

    fn event(&mut self, ev: Ev, act: &mut Act) {
        if let Ev::Click(id) = ev {
            if let Some(u) = id.checked_sub(ITEM).and_then(|i| self.urls.get(i as usize)).filter(|u| !u.is_empty()) {
                act.open(u);
            }
        }
    }

    fn interval_ms(&self) -> u32 {
        30_000
    }
}

/// Your AniList "Watching" list: the next episode of each, counting down.
#[derive(Default)]
struct Mine {
    urls: Vec<String>,
}

impl Widget for Mine {
    fn paint(&mut self, cx: &mut Cx) {
        cx.text("Watching", r(0.0, 0.0, cx.w, 18.0), 12.0, 650, Al::Left, alpha(WHITE, 0.75));
        self.urls.clear();
        if cx.preview {
            cx.text("Your anime list, with the next episode counting down", r(0.0, 18.0, cx.w, cx.h - 18.0), 12.0, 500, Al::Center, alpha(WHITE, 0.7));
            return;
        }
        if crate::otaku::user(cx.app).is_none() {
            cx.para("Add your AniList user name in Hub → Settings → Anime & manga to see your list here.", r(0.0, 24.0, cx.w, cx.h - 24.0), 12.0, 500, alpha(WHITE, 0.75));
            return;
        }
        let shows = crate::otaku::mine(cx.app);
        if shows.is_empty() {
            cx.text("Loading your list…", r(0.0, 18.0, cx.w, cx.h - 18.0), 12.0, 500, Al::Center, alpha(WHITE, 0.7));
            return;
        }
        let row = 44.0;
        for (i, s) in shows.iter().take(((cx.h - 22.0) / row).floor().max(1.0) as usize).enumerate() {
            let y = 22.0 + i as f32 * row;
            let hover = cx.hit(ITEM + i as u32, r(0.0, y, cx.w, row - 4.0));
            if hover {
                cx.fill(r(-4.0, y - 2.0, cx.w + 8.0, row), 8.0, (255, 255, 255, 0.08));
            }
            cover(cx, &s.cover, r(0.0, y, 28.0, 38.0));
            cx.text(&s.title, r(36.0, y + 2.0, cx.w - 36.0, 16.0), 12.0, 600, Al::Left, WHITE);
            let line = match s.next {
                Some((at, ep)) => format!("Ep {ep} {} · seen {}", crate::otaku::countdown(at), s.progress),
                None => format!("seen {}", s.progress),
            };
            cx.text(&line, r(36.0, y + 20.0, cx.w - 36.0, 14.0), 10.5, 500, Al::Left, alpha(WHITE, 0.65));
            self.urls.push(s.url.clone());
        }
    }

    fn event(&mut self, ev: Ev, act: &mut Act) {
        if let Ev::Click(id) = ev {
            if let Some(u) = id.checked_sub(ITEM).and_then(|i| self.urls.get(i as usize)).filter(|u| !u.is_empty()) {
                act.open(u);
            }
        }
    }

    fn interval_ms(&self) -> u32 {
        30_000
    }
}

/// The newest chapter of each manga you're reading.
#[derive(Default)]
struct Manga {
    urls: Vec<String>,
}

impl Widget for Manga {
    fn paint(&mut self, cx: &mut Cx) {
        cx.text("Manga", r(0.0, 0.0, cx.w, 18.0), 12.0, 650, Al::Left, alpha(WHITE, 0.75));
        self.urls.clear();
        if cx.preview {
            cx.text("The newest chapter of what you read", r(0.0, 18.0, cx.w, cx.h - 18.0), 12.0, 500, Al::Center, alpha(WHITE, 0.7));
            return;
        }
        if crate::otaku::user(cx.app).is_none() {
            cx.para("Add your AniList user name in Hub → Settings → Anime & manga; your \"Reading\" list shows here.", r(0.0, 24.0, cx.w, cx.h - 24.0), 12.0, 500, alpha(WHITE, 0.75));
            return;
        }
        let list = crate::otaku::manga(cx.app);
        if list.is_empty() {
            cx.text("Looking for new chapters…", r(0.0, 18.0, cx.w, cx.h - 18.0), 12.0, 500, Al::Center, alpha(WHITE, 0.7));
            return;
        }
        let row = 44.0;
        for (i, c) in list.iter().take(((cx.h - 22.0) / row).floor().max(1.0) as usize).enumerate() {
            let y = 22.0 + i as f32 * row;
            let hover = cx.hit(ITEM + i as u32, r(0.0, y, cx.w, row - 4.0));
            if hover {
                cx.fill(r(-4.0, y - 2.0, cx.w + 8.0, row), 8.0, (255, 255, 255, 0.08));
            }
            cover(cx, &c.cover, r(0.0, y, 28.0, 38.0));
            cx.text(&c.title, r(36.0, y + 2.0, cx.w - 36.0, 16.0), 12.0, 600, Al::Left, WHITE);
            cx.text(&format!("Chapter {}", c.chapter), r(36.0, y + 20.0, cx.w - 36.0, 14.0), 10.5, 500, Al::Left, alpha(WHITE, 0.65));
            self.urls.push(c.url.clone());
        }
    }

    fn event(&mut self, ev: Ev, act: &mut Act) {
        if let Ev::Click(id) = ev {
            if let Some(u) = id.checked_sub(ITEM).and_then(|i| self.urls.get(i as usize)) {
                act.open(u);
            }
        }
    }

    fn interval_ms(&self) -> u32 {
        60_000
    }
}

/// 今日の言葉: a Japanese word, its reading, meaning and an example.
#[derive(Default)]
struct Word;

impl Widget for Word {
    fn paint(&mut self, cx: &mut Cx) {
        let (w, reading, meaning, example) = crate::otaku::word_today();
        cx.text("今日の言葉 · word of the day", r(0.0, 0.0, cx.w, 16.0), 10.5, 600, Al::Left, alpha(WHITE, 0.6));
        let big = (cx.h * 0.3).clamp(26.0, 54.0);
        cx.text(w, r(0.0, 18.0, cx.w, big + 8.0), big, 700, Al::Left, WHITE);
        let y = 18.0 + big + 8.0;
        cx.text(&format!("{reading} — {meaning}"), r(0.0, y, cx.w, 18.0), 12.5, 600, Al::Left, (255, 183, 197, 1.0));
        cx.para(example, r(0.0, y + 22.0, cx.w, cx.h - y - 22.0), 11.0, 500, alpha(WHITE, 0.72));
    }

    fn interval_ms(&self) -> u32 {
        600_000
    }
}

pub fn defs() -> Vec<Def> {
    vec![
        Def {
            id: "anime.season",
            label: "This season",
            blurb: "This season's popular anime, with the next episode's countdown",
            icon: "🌸",
            category: "anime",
            sizes: &["large", "xlarge", "medium"],
            styles: &[],
            glass: true,
            make: |_: Value| Box::<Season>::default(),
        },
        Def {
            id: "anime.watching",
            label: "Watching",
            blurb: "Your AniList list: the next episode of each, counting down",
            icon: "📺",
            category: "anime",
            sizes: &["medium", "large"],
            styles: &[],
            glass: true,
            make: |_: Value| Box::<Mine>::default(),
        },
        Def {
            id: "anime.manga",
            label: "Manga chapters",
            blurb: "The newest chapter of what you read",
            icon: "📖",
            category: "anime",
            sizes: &["medium", "large"],
            styles: &[],
            glass: true,
            make: |_: Value| Box::<Manga>::default(),
        },
        Def {
            id: "anime.word",
            label: "Japanese word",
            blurb: "A word a day: reading, meaning, example",
            icon: "🈁",
            category: "anime",
            sizes: &["medium", "small", "large"],
            styles: &[],
            glass: true,
            make: |_: Value| Box::<Word>::default(),
        },
    ]
}
