//! Anime and manga: this season's shows and your AniList list (anilist.co, public, no key),
//! new manga chapters (api.mangadex.org), and the island telling you when an episode or a
//! chapter is out. Your AniList user name is the only thing sent, and only to AniList.

use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

#[derive(Clone, Debug)]
pub struct Show {
    pub id: i64,
    pub title: String,
    pub cover: String,
    /// The next episode: when (unix seconds) and its number.
    pub next: Option<(i64, i64)>,
    pub url: String,
    /// How far you are (your list only).
    pub progress: i64,
}

#[derive(Clone, Debug)]
pub struct Chapter {
    pub title: String,
    pub cover: String,
    pub chapter: String,
    pub url: String,
}

static SEASON: Mutex<Option<(Instant, Vec<Show>)>> = Mutex::new(None);
static MINE: Mutex<Option<(Instant, Vec<Show>)>> = Mutex::new(None);
static MANGA: Mutex<Option<(Instant, Vec<Chapter>)>> = Mutex::new(None);

fn client() -> Option<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder().user_agent(concat!("Desktop-Hub/", env!("CARGO_PKG_VERSION"))).timeout(Duration::from_secs(20)).build().ok()
}

fn anilist(query: &str, vars: Value) -> Option<Value> {
    let body = json!({ "query": query, "variables": vars }).to_string();
    let r = client()?.post("https://graphql.anilist.co").header("Content-Type", "application/json").header("Accept", "application/json").body(body).send().ok()?;
    let v: Value = serde_json::from_str(&r.text().ok()?).ok()?;
    Some(v["data"].clone())
}

fn show(m: &Value, progress: i64) -> Option<Show> {
    let t = &m["title"];
    let title = t["english"].as_str().or(t["romaji"].as_str())?.to_string();
    Some(Show {
        id: m["id"].as_i64()?,
        title,
        cover: m["coverImage"]["medium"].as_str().unwrap_or("").to_string(),
        next: m["nextAiringEpisode"].as_object().and_then(|n| Some((n.get("airingAt")?.as_i64()?, n.get("episode")?.as_i64()?))),
        url: m["siteUrl"].as_str().unwrap_or("").to_string(),
        progress,
    })
}

/// (season, year) right now, as AniList names them.
fn season_now() -> (&'static str, i32) {
    use chrono::Datelike;
    let d = chrono::Local::now();
    let s = match d.month() {
        1..=3 => "WINTER",
        4..=6 => "SPRING",
        7..=9 => "SUMMER",
        _ => "FALL",
    };
    (s, d.year())
}

pub fn season_label() -> String {
    let (s, y) = season_now();
    let mut name = s.to_lowercase();
    name[..1].make_ascii_uppercase();
    format!("{name} {y}")
}

/// This season's most popular shows (read every 6 hours, on a worker; empty until then).
pub fn seasonal() -> Vec<Show> {
    cached(&SEASON, Duration::from_secs(6 * 3600), || {
        let (s, y) = season_now();
        let q = "query($s:MediaSeason,$y:Int){Page(perPage:30){media(season:$s,seasonYear:$y,type:ANIME,sort:POPULARITY_DESC,isAdult:false){id title{romaji english} coverImage{medium} nextAiringEpisode{airingAt episode} siteUrl}}}";
        let d = anilist(q, json!({ "s": s, "y": y }))?;
        Some(d["Page"]["media"].as_array()?.iter().filter_map(|m| show(m, 0)).collect())
    })
}

/// Your user name on AniList (Hub → Settings), if set.
pub fn user(app: &AppHandle) -> Option<String> {
    app.try_state::<crate::db::DbState>()
        .and_then(|db| crate::db::get_setting(&db.lock(), "anilist_user").ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn list(user: &str, kind: &str) -> Option<Vec<(Value, i64)>> {
    let q = "query($u:String,$t:MediaType){MediaListCollection(userName:$u,type:$t,status:CURRENT){lists{entries{progress media{id title{romaji english} coverImage{medium} nextAiringEpisode{airingAt episode} siteUrl}}}}}";
    let d = anilist(q, json!({ "u": user, "t": kind }))?;
    let mut out = Vec::new();
    for l in d["MediaListCollection"]["lists"].as_array()? {
        for e in l["entries"].as_array().into_iter().flatten() {
            out.push((e["media"].clone(), e["progress"].as_i64().unwrap_or(0)));
        }
    }
    Some(out)
}

/// The shows you're watching (your AniList "Watching" list), soonest episode first.
pub fn mine(app: &AppHandle) -> Vec<Show> {
    let Some(u) = user(app) else { return Vec::new() };
    cached(&MINE, Duration::from_secs(30 * 60), move || {
        let mut v: Vec<Show> = list(&u, "ANIME")?.iter().filter_map(|(m, p)| show(m, *p)).collect();
        v.sort_by_key(|s| s.next.map(|n| n.0).unwrap_or(i64::MAX));
        Some(v)
    })
}

/// The newest English chapter of each manga you're reading (your AniList "Reading" list, via MangaDex).
pub fn manga(app: &AppHandle) -> Vec<Chapter> {
    let Some(u) = user(app) else { return Vec::new() };
    cached(&MANGA, Duration::from_secs(2 * 3600), move || {
        let c = client()?;
        let mut out = Vec::new();
        for (m, _) in list(&u, "MANGA")?.into_iter().take(15) {
            let Some(s) = show(&m, 0) else { continue };
            let found: Value = c.get("https://api.mangadex.org/manga").query(&[("title", s.title.as_str()), ("limit", "1")]).send().ok().and_then(|r| r.text().ok()).and_then(|t| serde_json::from_str(&t).ok())?;
            let Some(id) = found["data"][0]["id"].as_str() else { continue };
            let feed: Value = c
                .get(format!("https://api.mangadex.org/manga/{id}/feed"))
                .query(&[("translatedLanguage[]", "en"), ("order[chapter]", "desc"), ("limit", "1")])
                .send()
                .ok()
                .and_then(|r| r.text().ok())
                .and_then(|t| serde_json::from_str(&t).ok())
                .unwrap_or_default();
            let ch = feed["data"][0]["attributes"]["chapter"].as_str().unwrap_or("").to_string();
            if !ch.is_empty() {
                out.push(Chapter { title: s.title, cover: s.cover, chapter: ch, url: format!("https://mangadex.org/title/{id}") });
            }
            // be gentle with MangaDex
            std::thread::sleep(Duration::from_millis(400));
        }
        Some(out)
    })
}

/// A list read on a worker and kept for `age`; whatever is there meanwhile is returned.
fn cached<T: Clone + Send + 'static>(slot: &'static Mutex<Option<(Instant, Vec<T>)>>, age: Duration, read: impl FnOnce() -> Option<Vec<T>> + Send + 'static) -> Vec<T> {
    let (have, stale) = match slot.lock().ok().and_then(|s| s.clone()) {
        Some((at, v)) => (v, at.elapsed() > age),
        None => (Vec::new(), true),
    };
    if stale {
        // mark it fresh first, so only one read runs
        if let Ok(mut s) = slot.lock() {
            *s = Some((Instant::now(), have.clone()));
        }
        std::thread::spawn(move || {
            if let Some(v) = read() {
                if let Ok(mut s) = slot.lock() {
                    *s = Some((Instant::now(), v));
                }
                crate::native_desk::wake();
            }
        });
    }
    have
}

/// Forget the lists (the user name changed).
pub fn reset() {
    for s in [&MINE] {
        if let Ok(mut s) = s.lock() {
            *s = None;
        }
    }
    if let Ok(mut s) = MANGA.lock() {
        *s = None;
    }
}

/// The island tells you when an episode of a show you watch, or a chapter you read, is out.
pub fn start_alerts(app: AppHandle) {
    std::thread::Builder::new()
        .name("otaku-alerts".into())
        .spawn(move || {
            std::thread::sleep(Duration::from_secs(90));
            // what was already announced: "ep:<id>:<n>", "ch:<title>:<chapter>"
            let mut told: HashMap<String, bool> = HashMap::new();
            let mut first_manga = true;
            loop {
                if crate::native::desktop_active() && user(&app).is_some() {
                    let now = chrono::Utc::now().timestamp();
                    for s in mine(&app) {
                        if let Some((at, ep)) = s.next {
                            // aired in the last 2 hours: say so once
                            let key = format!("ep:{}:{}", s.id, ep);
                            if at <= now && now - at < 7200 && told.insert(key, true).is_none() {
                                crate::native_bar::notch_toast("New episode", &format!("{} · episode {ep} is out", s.title), "sparkle");
                            }
                        }
                    }
                    let chapters = manga(&app);
                    let seen: HashMap<String, String> = setting_json(&app, "otaku_chapters");
                    let mut now_seen = seen.clone();
                    for c in &chapters {
                        if seen.get(&c.title).is_some_and(|old| old != &c.chapter) && !first_manga {
                            crate::native_bar::notch_toast("New chapter", &format!("{} · chapter {}", c.title, c.chapter), "note");
                        }
                        now_seen.insert(c.title.clone(), c.chapter.clone());
                    }
                    if !chapters.is_empty() {
                        first_manga = false;
                        if let Some(db) = app.try_state::<crate::db::DbState>() {
                            let _ = crate::db::set_setting(&db.lock(), "otaku_chapters", &serde_json::to_string(&now_seen).unwrap_or_default());
                        }
                    }
                }
                std::thread::sleep(Duration::from_secs(120));
            }
        })
        .ok();
}

fn setting_json(app: &AppHandle, key: &str) -> HashMap<String, String> {
    app.try_state::<crate::db::DbState>()
        .and_then(|db| crate::db::get_setting(&db.lock(), key).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// "in 2d 4h", "in 35 min", "out now".
pub fn countdown(at: i64) -> String {
    let left = at - chrono::Utc::now().timestamp();
    if left <= 0 {
        "out now".into()
    } else if left < 3600 {
        format!("in {} min", left / 60 + 1)
    } else if left < 86400 {
        format!("in {}h {}m", left / 3600, left % 3600 / 60)
    } else {
        format!("in {}d {}h", left / 86400, left % 86400 / 3600)
    }
}

/// A Japanese word a day: (word, reading, meaning, example).
pub const WORDS: [(&str, &str, &str, &str); 40] = [
    ("頑張る", "ganbaru", "to do your best", "明日も頑張ろう! — Let's do our best tomorrow too!"),
    ("懐かしい", "natsukashii", "nostalgic, dearly missed", "この曲は懐かしい。 — This song brings back memories."),
    ("木漏れ日", "komorebi", "sunlight through the leaves", "木漏れ日がきれいだ。 — The light through the trees is beautiful."),
    ("一期一会", "ichigo ichie", "a once-in-a-lifetime meeting", "一期一会を大切に。 — Treasure each encounter."),
    ("仲間", "nakama", "comrade, close friends", "仲間を信じて。 — Believe in your friends."),
    ("夢", "yume", "dream", "夢を諦めない。 — I won't give up on my dream."),
    ("約束", "yakusoku", "promise", "約束だよ! — It's a promise!"),
    ("大丈夫", "daijoubu", "okay, all right", "大丈夫? — Are you okay?"),
    ("先輩", "senpai", "senior (at school or work)", "先輩、ありがとうございます。 — Thank you, senpai."),
    ("可愛い", "kawaii", "cute", "この猫、可愛い! — This cat is so cute!"),
    ("強い", "tsuyoi", "strong", "君は強い。 — You are strong."),
    ("空", "sora", "sky", "空が青い。 — The sky is blue."),
    ("星", "hoshi", "star", "星がきれいだね。 — The stars are pretty, aren't they."),
    ("桜", "sakura", "cherry blossom", "桜が咲いた。 — The cherry blossoms bloomed."),
    ("勇気", "yuuki", "courage", "勇気を出して! — Find your courage!"),
    ("心", "kokoro", "heart, mind", "心から感謝します。 — Thank you from the heart."),
    ("友達", "tomodachi", "friend", "友達になろう。 — Let's be friends."),
    ("冒険", "bouken", "adventure", "冒険に出よう! — Let's go on an adventure!"),
    ("魔法", "mahou", "magic", "魔法みたい。 — It's like magic."),
    ("運命", "unmei", "fate, destiny", "これは運命だ。 — This is fate."),
    ("絆", "kizuna", "bond between people", "絆は切れない。 — The bond can't be broken."),
    ("物語", "monogatari", "story, tale", "新しい物語が始まる。 — A new story begins."),
    ("世界", "sekai", "world", "世界を救う。 — Save the world."),
    ("記憶", "kioku", "memory", "その記憶は消えない。 — That memory won't fade."),
    ("笑顔", "egao", "smile", "笑顔が一番。 — A smile is the best."),
    ("涙", "namida", "tears", "涙が止まらない。 — I can't stop crying."),
    ("希望", "kibou", "hope", "希望を持って。 — Keep hope."),
    ("未来", "mirai", "future", "未来は明るい。 — The future is bright."),
    ("戦う", "tatakau", "to fight", "最後まで戦う。 — I'll fight to the end."),
    ("守る", "mamoru", "to protect", "君を守る。 — I'll protect you."),
    ("信じる", "shinjiru", "to believe", "自分を信じて。 — Believe in yourself."),
    ("旅", "tabi", "journey", "良い旅を! — Have a good trip!"),
    ("猫", "neko", "cat", "猫が好き。 — I like cats."),
    ("美味しい", "oishii", "delicious", "このラーメン、美味しい! — This ramen is delicious!"),
    ("すごい", "sugoi", "amazing", "すごいね! — That's amazing!"),
    ("楽しい", "tanoshii", "fun, enjoyable", "今日は楽しかった。 — Today was fun."),
    ("静か", "shizuka", "quiet, calm", "夜は静かだ。 — The night is quiet."),
    ("光", "hikari", "light", "光が見える。 — I can see the light."),
    ("風", "kaze", "wind", "風が気持ちいい。 — The breeze feels nice."),
    ("始まり", "hajimari", "beginning", "これは始まりにすぎない。 — This is only the beginning."),
];

pub fn word_today() -> (&'static str, &'static str, &'static str, &'static str) {
    use chrono::Datelike;
    WORDS[chrono::Local::now().ordinal() as usize % WORDS.len()]
}
