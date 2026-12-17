//! Weather for native widgets: Open-Meteo (free, no key), by the city a widget was given.
//! Fetched on a worker, cached 15 minutes per city; `get` never blocks (None until ready).
//! Without a city (or in the gallery) widgets use `sample()`.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct Hour {
    pub time: String,
    pub temp: i32,
    pub code: i32,
    pub rain: i32,
}

#[derive(Clone, Debug)]
pub struct Day {
    pub day: String,
    pub min: i32,
    pub max: i32,
    pub code: i32,
    pub rain: i32,
    pub sunrise: String,
    pub sunset: String,
    pub uv: i32,
}

#[derive(Clone, Debug)]
pub struct Weather {
    pub place: String,
    pub temp: i32,
    pub feels: i32,
    pub code: i32,
    pub wind: i32,
    pub humidity: i32,
    pub is_day: bool,
    pub hourly: Vec<Hour>,
    pub daily: Vec<Day>,
    /// US AQI and PM2.5 (if the air-quality call worked).
    pub aqi: Option<i32>,
    pub pm25: Option<f32>,
    pub sample: bool,
}

static CACHE: Mutex<Option<HashMap<String, (Instant, Option<Weather>)>>> = Mutex::new(None);

/// The weather for `city` if known; starts a fetch when missing or older than 15 minutes.
pub fn get(city: &str) -> Option<Weather> {
    let key = city.trim().to_lowercase();
    if key.is_empty() {
        return None;
    }
    let mut guard = CACHE.lock().ok()?;
    let map = guard.get_or_insert_with(HashMap::new);
    let stale = map.get(&key).map_or(true, |(at, _)| at.elapsed() > Duration::from_secs(15 * 60));
    let current = map.get(&key).and_then(|(_, w)| w.clone());
    if stale {
        // mark as fetching (keeps the old value meanwhile)
        map.insert(key.clone(), (Instant::now(), current.clone()));
        let city = city.trim().to_string();
        std::thread::spawn(move || {
            let w = fetch(&city);
            if let Ok(mut g) = CACHE.lock() {
                let m = g.get_or_insert_with(HashMap::new);
                let keep = w.or_else(|| m.get(&key).and_then(|(_, old)| old.clone()));
                m.insert(key, (Instant::now(), keep));
            }
            super::wake();
        });
    }
    current
}

/// The weather to show: the city's, or a sample (marked `sample`).
pub fn get_or_sample(city: &str, preview: bool) -> Weather {
    if preview {
        return sample();
    }
    get(city).unwrap_or_else(sample)
}

pub fn sample() -> Weather {
    let codes = [0, 1, 2, 3, 61, 2, 0];
    Weather {
        place: "Your city".into(),
        temp: 22,
        feels: 21,
        code: 2,
        wind: 12,
        humidity: 48,
        is_day: true,
        hourly: (0..24)
            .map(|i| Hour { time: format!("{:02}:00", (9 + i) % 24), temp: 18 + (5.0 * (i as f32 / 4.0).sin()).round() as i32, code: codes[i % 5], rain: if i % 5 == 4 { 60 } else { 5 } })
            .collect(),
        daily: ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
            .iter()
            .enumerate()
            .map(|(i, d)| Day { day: d.to_string(), min: 12 + (i % 3) as i32, max: 22 + (i % 4) as i32, code: codes[i], rain: [0, 10, 40, 80, 5, 0, 20][i], sunrise: "07:42".into(), sunset: "17:21".into(), uv: 3 + (i % 4) as i32 })
            .collect(),
        aqi: Some(42),
        pm25: Some(8.5),
        sample: true,
    }
}

/// An emoji and words for a WMO weather code.
pub fn look(code: i32, is_day: bool) -> (&'static str, &'static str) {
    match code {
        0 => (if is_day { "☀️" } else { "🌙" }, "Clear"),
        1..=2 => (if is_day { "🌤️" } else { "☁️" }, "Partly cloudy"),
        3 => ("☁️", "Cloudy"),
        45..=48 => ("🌫️", "Fog"),
        51..=57 => ("🌦️", "Drizzle"),
        61..=67 => ("🌧️", "Rain"),
        71..=77 => ("🌨️", "Snow"),
        80..=82 => ("🌧️", "Showers"),
        85..=86 => ("🌨️", "Snow showers"),
        _ => ("⛈️", "Thunderstorm"),
    }
}

fn get_json(client: &reqwest::blocking::Client, url: &str, query: &[(&str, &str)]) -> Option<serde_json::Value> {
    let text = client.get(url).query(query).send().ok()?.text().ok()?;
    serde_json::from_str(&text).ok()
}

fn fetch(city: &str) -> Option<Weather> {
    let client = reqwest::blocking::Client::builder().timeout(Duration::from_secs(12)).build().ok()?;
    let geo = get_json(&client, "https://geocoding-api.open-meteo.com/v1/search", &[("count", "1"), ("name", city)])?;
    let g = geo.get("results")?.get(0)?;
    let (lat, lon) = (g.get("latitude")?.as_f64()?.to_string(), g.get("longitude")?.as_f64()?.to_string());
    let place = g.get("name").and_then(|v| v.as_str()).unwrap_or(city).to_string();
    let f = get_json(
        &client,
        "https://api.open-meteo.com/v1/forecast",
        &[
            ("latitude", &lat),
            ("longitude", &lon),
            ("timezone", "auto"),
            ("forecast_hours", "24"),
            ("current", "temperature_2m,apparent_temperature,weather_code,wind_speed_10m,relative_humidity_2m,is_day"),
            ("hourly", "temperature_2m,weather_code,precipitation_probability"),
            ("daily", "temperature_2m_max,temperature_2m_min,weather_code,precipitation_probability_max,sunrise,sunset,uv_index_max"),
        ],
    )?;
    let n = |v: Option<&serde_json::Value>| v.and_then(|x| x.as_f64()).map(|x| x.round() as i32).unwrap_or(0);
    let cur = f.get("current")?;
    let hourly = f.get("hourly")?;
    let daily = f.get("daily")?;
    let arr = |o: &serde_json::Value, k: &str| o.get(k).and_then(|a| a.as_array()).cloned().unwrap_or_default();
    let htime = arr(hourly, "time");
    let (ht, hc, hr) = (arr(hourly, "temperature_2m"), arr(hourly, "weather_code"), arr(hourly, "precipitation_probability"));
    let dtime = arr(daily, "time");
    let (dmax, dmin, dcode, drain, drise, dset, duv) = (
        arr(daily, "temperature_2m_max"),
        arr(daily, "temperature_2m_min"),
        arr(daily, "weather_code"),
        arr(daily, "precipitation_probability_max"),
        arr(daily, "sunrise"),
        arr(daily, "sunset"),
        arr(daily, "uv_index_max"),
    );
    let hhmm = |v: Option<&serde_json::Value>| v.and_then(|x| x.as_str()).map(|s| s.get(11..16).unwrap_or(s).to_string()).unwrap_or_default();
    let weekday = |v: Option<&serde_json::Value>| {
        v.and_then(|x| x.as_str())
            .and_then(|s| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
            .map(|d| d.format("%a").to_string())
            .unwrap_or_default()
    };
    let mut w = Weather {
        place,
        temp: n(cur.get("temperature_2m")),
        feels: n(cur.get("apparent_temperature")),
        code: n(cur.get("weather_code")),
        wind: n(cur.get("wind_speed_10m")),
        humidity: n(cur.get("relative_humidity_2m")),
        is_day: n(cur.get("is_day")) == 1,
        hourly: (0..htime.len()).map(|i| Hour { time: hhmm(htime.get(i)), temp: n(ht.get(i)), code: n(hc.get(i)), rain: n(hr.get(i)) }).collect(),
        daily: (0..dtime.len())
            .map(|i| Day {
                day: weekday(dtime.get(i)),
                min: n(dmin.get(i)),
                max: n(dmax.get(i)),
                code: n(dcode.get(i)),
                rain: n(drain.get(i)),
                sunrise: hhmm(drise.get(i)),
                sunset: hhmm(dset.get(i)),
                uv: n(duv.get(i)),
            })
            .collect(),
        aqi: None,
        pm25: None,
        sample: false,
    };
    if let Some(a) = get_json(
        &client,
        "https://air-quality-api.open-meteo.com/v1/air-quality",
        &[("latitude", &lat), ("longitude", &lon), ("current", "us_aqi,pm2_5")],
    ) {
        let cur = a.get("current");
        w.aqi = cur.and_then(|c| c.get("us_aqi")).and_then(|v| v.as_f64()).map(|v| v.round() as i32);
        w.pm25 = cur.and_then(|c| c.get("pm2_5")).and_then(|v| v.as_f64()).map(|v| v as f32);
    }
    Some(w)
}
