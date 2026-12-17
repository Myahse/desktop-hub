import "./info.css";
import { useEffect, useId, useRef, useState, type ReactNode, type SyntheticEvent } from "react";
import type { LibProps, LibWidget } from "./types";
import { Field, Panel, Ring, Spark, clamp01, pad2, useStored, useWeather, weatherLook, type Weather } from "./shared";

/* Info widgets: weather in many looks, air quality, currency, news, on this day, quote, word,
   fact, country, holiday countdown and the moon. Network: Open-Meteo, Frankfurter and
   Wikimedia only (free, no key), only what the user typed is sent, every answer is cached
   (at least 15 minutes). The gallery (preview) always shows sample data. */

// —— Small helpers ——

const stop = (e: SyntheticEvent) => e.stopPropagation();

/** Settings strip shown at the bottom while editing (fields stop their own events). */
function Settings({ children }: { children: ReactNode }) {
  return <div className="inf-edit">{children}</div>;
}

/** A small round button that stays inert while editing. */
function RoundBtn({ edit, onClick, title, children }: { edit: boolean; onClick: () => void; title: string; children: ReactNode }) {
  return (
    <button
      type="button"
      className="inf-round"
      title={title}
      disabled={edit}
      onPointerDown={stop}
      onClick={(e) => {
        e.stopPropagation();
        if (!edit) onClick();
      }}
    >
      {children}
    </button>
  );
}

const dayOfYear = (d: Date) => Math.floor((Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()) - Date.UTC(d.getFullYear(), 0, 0)) / 86_400_000);

/** Pick today's item from a list, moved on by a saved offset (the shuffle button). */
function useDaily<T>(tileId: string, list: T[], now: Date) {
  const [offset, setOffset] = useStored<number>(tileId, "offset", 0);
  const idx = (((dayOfYear(now) + now.getFullYear() * 7 + offset) % list.length) + list.length) % list.length;
  return { item: list[idx], next: () => setOffset((o) => o + 1) };
}

function timeAgo(iso: string | null, now: Date) {
  if (!iso) return "";
  const t = new Date(iso).getTime();
  if (Number.isNaN(t)) return "";
  const m = Math.max(0, Math.round((now.getTime() - t) / 60_000));
  if (m < 1) return "now";
  if (m < 60) return `${m}m ago`;
  const h = Math.round(m / 60);
  if (h < 24) return `${h}h ago`;
  return `${Math.round(h / 24)}d ago`;
}

/** A flag picture from flagcdn (two-letter code); falls back to the code as text. */
function Flag({ code, className }: { code: string; className?: string }) {
  const [bad, setBad] = useState(false);
  const c = code.toLowerCase();
  useEffect(() => setBad(false), [c]);
  if (bad || !/^[a-z]{2}$/.test(c)) return <span className={`inf-flag inf-flag--text ${className ?? ""}`}>{code.toUpperCase()}</span>;
  return <img className={`inf-flag ${className ?? ""}`} src={`https://flagcdn.com/w160/${c}.png`} alt="" draggable={false} onError={() => setBad(true)} />;
}

// —— Cache + remote data (≥ 15 minutes between calls) ——

const CACHE_PREFIX = "lib-info-cache:";
const MIN_REFRESH = 15 * 60_000;
const mem = new Map<string, { at: number; v: unknown }>();
const inflight = new Map<string, Promise<unknown>>();

function cacheGet<T>(key: string, maxAge: number): T | null {
  let hit = mem.get(key);
  if (!hit) {
    try {
      const raw = localStorage.getItem(CACHE_PREFIX + key);
      if (raw) {
        hit = JSON.parse(raw) as { at: number; v: unknown };
        mem.set(key, hit);
      }
    } catch {
      /* ignore */
    }
  }
  return hit && Date.now() - hit.at < maxAge ? (hit.v as T) : null;
}

function cachePut(key: string, v: unknown) {
  const hit = { at: Date.now(), v };
  mem.set(key, hit);
  try {
    localStorage.setItem(CACHE_PREFIX + key, JSON.stringify(hit));
  } catch {
    /* full storage: memory only */
  }
}

/** Loads `key` with `load` (shared between widgets), cached for `maxAge` (≥ 15 min). */
function useRemote<T>(key: string | null, maxAge: number, load: () => Promise<T>) {
  const loadRef = useRef(load);
  loadRef.current = load;
  const age = Math.max(MIN_REFRESH, maxAge);
  const [value, setValue] = useState<T | null>(() => (key ? cacheGet<T>(key, Infinity) : null));
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    if (!key) {
      setValue(null);
      setError(null);
      return;
    }
    let alive = true;
    const run = async () => {
      const fresh = cacheGet<T>(key, age);
      if (fresh) {
        if (alive) setValue(fresh);
        return;
      }
      const stale = cacheGet<T>(key, Infinity);
      if (stale && alive) setValue(stale);
      try {
        let p = inflight.get(key) as Promise<T> | undefined;
        if (!p) {
          p = loadRef.current();
          inflight.set(key, p);
          p.then(
            () => inflight.delete(key),
            () => inflight.delete(key),
          );
        }
        const v = await p;
        cachePut(key, v);
        if (alive) {
          setValue(v);
          setError(null);
        }
      } catch (e) {
        if (alive) setError(e instanceof Error ? e.message : "Unavailable");
      }
    };
    void run();
    const t = window.setInterval(() => void run(), Math.min(age, 60 * 60_000));
    return () => {
      alive = false;
      window.clearInterval(t);
    };
  }, [key, age]);
  return { value, error };
}

async function getJson(url: string) {
  const r = await fetch(url);
  if (!r.ok) throw new Error(r.status === 404 ? "Not found" : `Error ${r.status}`);
  return r.json();
}

async function geocode(city: string) {
  const key = `geo:${city.toLowerCase()}`;
  const hit = cacheGet<{ name: string; lat: number; lon: number }>(key, Infinity);
  if (hit) return hit;
  const geo = await getJson(`https://geocoding-api.open-meteo.com/v1/search?count=1&name=${encodeURIComponent(city)}`);
  const g = geo?.results?.[0];
  if (!g) throw new Error("City not found");
  const v = { name: String(g.name), lat: Number(g.latitude), lon: Number(g.longitude) };
  cachePut(key, v);
  return v;
}

// —— Weather drawing ——

type Sky = "clear" | "partly" | "cloudy" | "fog" | "rain" | "snow" | "storm";

function skyOf(code: number): Sky {
  if (code === 0) return "clear";
  if (code <= 2) return "partly";
  if (code === 3) return "cloudy";
  if (code <= 48) return "fog";
  if (code <= 67) return "rain";
  if (code <= 77) return "snow";
  if (code <= 82) return "rain";
  if (code <= 86) return "snow";
  return "storm";
}

const CLOUD = "M18 46h30a10 10 0 0 0 1-19.9a14 14 0 0 0-26.5-3.6A10 10 0 0 0 18 46z";

/** A drawn weather icon (sun, moon, cloud, rain, snow, storm). */
function SkyIcon({ code, isDay = true, className }: { code: number; isDay?: boolean; className?: string }) {
  const sky = skyOf(code);
  const id = useId().replace(/:/g, "");
  const sunny = sky === "clear" || sky === "partly";
  const wet = sky === "rain" || sky === "snow" || sky === "storm";
  const dark = sky === "rain" || sky === "storm";
  return (
    <svg viewBox="0 0 64 64" className={`inf-sky-icon ${className ?? ""}`} aria-hidden>
      <defs>
        <radialGradient id={`s${id}`} cx="40%" cy="35%" r="70%">
          <stop offset="0" stopColor="#fff3a6" />
          <stop offset="0.55" stopColor="#ffd23f" />
          <stop offset="1" stopColor="#ffa91a" />
        </radialGradient>
        <linearGradient id={`c${id}`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor={dark ? "#dfe5ee" : "#ffffff"} />
          <stop offset="1" stopColor={dark ? "#9aa7b9" : "#d6deea"} />
        </linearGradient>
      </defs>
      {sunny && isDay ? (
        <g transform={sky === "clear" ? "translate(32 32)" : "translate(23 23) scale(0.78)"}>
          {Array.from({ length: 8 }, (_, i) => (
            <line key={i} x1="0" y1="-19" x2="0" y2="-24" stroke="#ffc531" strokeWidth="3.2" strokeLinecap="round" transform={`rotate(${i * 45})`} />
          ))}
          <circle r="14" fill={`url(#s${id})`} />
        </g>
      ) : null}
      {sunny && !isDay ? (
        <path
          d={sky === "clear" ? "M38 12a20 20 0 1 0 16 30a16 16 0 1 1-16-30z" : "M28 8a15 15 0 1 0 12 22a12 12 0 1 1-12-22z"}
          fill="#f6f1cf"
          stroke="rgba(160,150,90,0.35)"
          strokeWidth="0.8"
        />
      ) : null}
      {sky !== "clear" ? (
        <path
          d={CLOUD}
          fill={`url(#c${id})`}
          stroke="rgba(110,130,160,0.28)"
          strokeWidth="0.8"
          transform={sky === "partly" ? "translate(9 7) scale(0.82)" : wet ? "translate(0 -6)" : sky === "fog" ? "translate(0 -5)" : undefined}
        />
      ) : null}
      {sky === "rain" ? (
        <g stroke="#4aa3ff" strokeWidth="3" strokeLinecap="round">
          <line x1="24" y1="46" x2="21" y2="55" />
          <line x1="34" y1="46" x2="31" y2="55" />
          <line x1="44" y1="46" x2="41" y2="55" />
        </g>
      ) : null}
      {sky === "snow" ? (
        <g fill="#e8f3ff" stroke="rgba(110,140,180,0.5)" strokeWidth="0.6">
          <circle cx="23" cy="49" r="2.6" />
          <circle cx="33" cy="54" r="2.6" />
          <circle cx="43" cy="49" r="2.6" />
        </g>
      ) : null}
      {sky === "storm" ? <path d="M35 38l-9 12h7l-4 11l12-15h-7l4-8z" fill="#ffd23f" stroke="#e8a200" strokeWidth="0.8" strokeLinejoin="round" /> : null}
      {sky === "fog" ? (
        <g stroke="rgba(220,228,240,0.95)" strokeWidth="3" strokeLinecap="round">
          <line x1="14" y1="49" x2="50" y2="49" />
          <line x1="20" y1="56" x2="56" y2="56" />
        </g>
      ) : null}
    </svg>
  );
}

/** The city's current hour (the hourly forecast starts at the city's current hour). */
function cityTime(w: Weather, now: Date) {
  // sample data: a mid-morning sky (matches the sample's sunny icon)
  const h = w.sample ? (w.isDay ? 10 : 22) : w.hourly[0] ? Number(w.hourly[0].time.slice(0, 2)) : now.getHours();
  return { h: Number.isFinite(h) ? h : now.getHours(), m: now.getMinutes() };
}

function dayPart(h: number) {
  if (h >= 5 && h < 12) return "Morning";
  if (h >= 12 && h < 17) return "Afternoon";
  if (h >= 17 && h < 21) return "Evening";
  return "Night";
}

const toMin = (hhmm: string) => {
  const [h, m] = hhmm.split(":").map(Number);
  return (h || 0) * 60 + (m || 0);
};

/** Place name, or a hint when there is no city / it was not found. */
function placeText(w: Weather, error: string | null, preview: boolean) {
  if (error && !preview) return error;
  if (w.sample && !preview) return "Set a city";
  return w.place;
}

function useCityWeather({ options, preview }: LibProps) {
  const city = (options.city as string) || "";
  const { weather, error } = useWeather(city, preview);
  return { w: weather, error, place: placeText(weather, error, preview), hint: weather.sample && !preview };
}

function CityField({ options, setOptions }: LibProps) {
  return (
    <Settings>
      <Field label="City" value={(options.city as string) ?? ""} placeholder="e.g. Jakarta" onChange={(v) => setOptions({ city: v })} />
    </Settings>
  );
}

/** Background class for the coloured card, by sky and day/night. */
function skyTone(w: Weather) {
  const sky = skyOf(w.code);
  if (!w.isDay) return "night";
  if (sky === "rain" || sky === "storm") return "rain";
  if (sky === "cloudy" || sky === "fog") return "cloud";
  if (sky === "snow") return "snow";
  return "day";
}

function HourStrip({ w, count = 12 }: { w: Weather; count?: number }) {
  return (
    <div className="inf-strip">
      {w.hourly.slice(0, count).map((h, i) => {
        const hour = Number(h.time.slice(0, 2));
        return (
          <div key={i} className="inf-strip__cell">
            <span className="inf-strip__t">{i === 0 ? "Now" : h.time.slice(0, 2)}</span>
            <SkyIcon code={h.code} isDay={hour >= 6 && hour < 19} className="inf-strip__icon" />
            <span className="inf-strip__v">{h.temp}°</span>
          </div>
        );
      })}
    </div>
  );
}

function DayStrip({ w }: { w: Weather }) {
  return (
    <div className="inf-strip inf-strip--days">
      {w.daily.map((d, i) => (
        <div key={i} className="inf-strip__cell">
          <span className="inf-strip__t">{i === 0 ? "Today" : d.day}</span>
          <SkyIcon code={d.code} className="inf-strip__icon" />
          <span className="inf-strip__v">
            {d.max}° <span className="inf-dim">{d.min}°</span>
          </span>
        </div>
      ))}
    </div>
  );
}

function DayRows({ w }: { w: Weather }) {
  const lo = Math.min(...w.daily.map((d) => d.min));
  const hi = Math.max(...w.daily.map((d) => d.max));
  const span = Math.max(1, hi - lo);
  return (
    <div className="inf-days">
      {w.daily.map((d, i) => (
        <div key={i} className="inf-days__row">
          <span className="inf-days__d">{i === 0 ? "Today" : d.day}</span>
          <SkyIcon code={d.code} className="inf-days__icon" />
          <span className="inf-days__rain">{d.rain >= 20 ? `${d.rain}%` : ""}</span>
          <span className="inf-days__lo">{d.min}°</span>
          <span className="inf-days__bar">
            <span style={{ left: `${((d.min - lo) / span) * 100}%`, right: `${100 - ((d.max - lo) / span) * 100}%` }} />
            {i === 0 ? <i style={{ left: `${clamp01((w.temp - lo) / span) * 100}%` }} /> : null}
          </span>
          <span className="inf-days__hi">{d.max}°</span>
        </div>
      ))}
    </div>
  );
}

// —— Weather: the main card, in six looks ——

function WeatherCard(props: LibProps) {
  const { style, edit, data } = props;
  const { w, place } = useCityWeather(props);
  const look = weatherLook(w.code, w.isDay);
  const today = w.daily[0];
  const st = style === "default" ? "current" : style;
  if (st === "minimal") return <WeatherMinimal {...props} />;
  const { h } = cityTime(w, data.clock);
  const tone = st === "gradient" ? ` inf-tone--${skyTone(w)}` : "";
  const frame = st === "apple" ? "inf-light" : st === "gradient" ? "inf-solid" : "inf";
  return (
    <Panel className={`${frame} inf-w inf-w--${st}${tone}`}>
      <div className="inf-w__main">
        <div className="inf-w__now">
          <div className="inf-w__text">
            <span className="inf-w__place lw-ellipsis">
              {st === "apple" ? null : <span className="inf-w__pin">➤</span>}
              {place}
            </span>
            <span className="inf-w__temp">{w.temp}°</span>
            {st === "apple" ? (
              <span className="inf-w__line lw-ellipsis">
                <b>
                  {dayPart(h)} {w.temp}°,
                </b>{" "}
                {look.text}
              </span>
            ) : (
              <span className="inf-w__line lw-ellipsis">
                {look.text}
                {today ? (
                  <span className="inf-dim">
                    {" "}
                    · H:{today.max}° L:{today.min}°
                  </span>
                ) : null}
              </span>
            )}
          </div>
          <SkyIcon code={w.code} isDay={w.isDay} className="inf-w__icon" />
        </div>
        {st === "current" ? (
          <div className="inf-w__stats inf-wide">
            <span>
              <i>Feels</i>
              {w.feels}°
            </span>
            <span>
              <i>Wind</i>
              {w.wind} km/h
            </span>
            <span>
              <i>Humidity</i>
              {w.humidity}%
            </span>
          </div>
        ) : null}
        {st === "hourly" || st === "apple" || st === "gradient" ? (
          <div className={`inf-w__side${st === "hourly" ? "" : " inf-wide"}`}>
            <HourStrip w={w} />
          </div>
        ) : null}
        {st === "daily" ? (
          <div className="inf-w__side inf-short-only">
            <DayStrip w={w} />
          </div>
        ) : null}
      </div>
      {st === "current" ? (
        <div className="inf-w__below inf-tall">
          <HourStrip w={w} />
        </div>
      ) : null}
      {st === "daily" ? (
        <div className="inf-w__below inf-tall inf-w__below--grow">
          <DayRows w={w} />
        </div>
      ) : null}
      {st === "apple" || st === "gradient" || st === "current" ? (
        <div className="inf-w__below inf-xtall inf-w__below--grow">
          <DayRows w={w} />
        </div>
      ) : null}
      {edit ? <CityField {...props} /> : null}
    </Panel>
  );
}

function WeatherMinimal(props: LibProps) {
  const { w, place } = useCityWeather(props);
  const look = weatherLook(w.code, w.isDay);
  const today = w.daily[0];
  return (
    <Panel className="inf inf-min">
      <div className="inf-min__temp">{w.temp}°</div>
      <div className="inf-min__text">
        <span className="lw-ellipsis">{look.text.toLowerCase()}</span>
        <span className="lw-ellipsis inf-dim">
          in {place}
          {today ? ` · ${today.max}°/${today.min}°` : ""}
        </span>
      </div>
      {props.edit ? <CityField {...props} /> : null}
    </Panel>
  );
}

// —— Weather details: rain, wind, humidity, UV, sun, feels-like ——

function beaufort(kmh: number) {
  const steps = [1, 6, 12, 20, 29, 39, 50, 62, 75, 89, 103, 118];
  const names = ["Calm", "Light air", "Light breeze", "Gentle breeze", "Moderate breeze", "Fresh breeze", "Strong breeze", "Near gale", "Gale", "Strong gale", "Storm", "Violent storm", "Hurricane"];
  let b = steps.findIndex((s) => kmh < s);
  if (b < 0) b = 12;
  return { force: b, name: names[b] };
}

function dewPoint(t: number, rh: number) {
  const a = 17.62;
  const b = 243.12;
  const g = Math.log(Math.max(1, rh) / 100) + (a * t) / (b + t);
  return Math.round((b * g) / (a - g));
}

function uvLevel(uv: number) {
  if (uv <= 2) return { name: "Low", tip: "No protection needed.", color: "#4ade80" };
  if (uv <= 5) return { name: "Moderate", tip: "Sunglasses and SPF around midday.", color: "#facc15" };
  if (uv <= 7) return { name: "High", tip: "Seek shade 11:00–16:00, use SPF 30+.", color: "#fb923c" };
  if (uv <= 10) return { name: "Very high", tip: "Avoid the midday sun; cover up.", color: "#f87171" };
  return { name: "Extreme", tip: "Stay indoors around midday.", color: "#c084fc" };
}

function DetailHead({ icon, title, place }: { icon: string; title: string; place: string }) {
  return (
    <div className="lw-head">
      <span className="lw-head__icon">{icon}</span>
      <span className="lw-head__title">{title}</span>
      <span className="lw-head__right lw-ellipsis inf-head-place">{place}</span>
    </div>
  );
}

function WeatherDetail(props: LibProps) {
  const { style, data, edit } = props;
  const { w, place } = useCityWeather(props);
  const st = style === "default" ? "rain" : style;
  const uid = useId().replace(/:/g, "");
  const now = data.clock;
  const today = w.daily[0];
  let body: ReactNode = null;

  if (st === "rain") {
    const hours = w.hourly.slice(0, 24);
    const nowRain = hours[0]?.rain ?? 0;
    const peak = hours.reduce((a, b) => (b.rain > a.rain ? b : a), hours[0] ?? { rain: 0, time: "" });
    const msg = peak && peak.rain >= 40 ? `Rain likely around ${peak.time}` : "Mostly dry ahead";
    body = (
      <>
        <DetailHead icon="☔" title="Rain chance" place={place} />
        <div className="inf-d">
          <div className="inf-d__text">
            <span className="inf-d__big">{nowRain}%</span>
            <span className="inf-d__sub lw-ellipsis">{msg}</span>
            <span className="inf-d__sub inf-dim inf-tall-inline">Today max {today?.rain ?? 0}%</span>
          </div>
          <div className="inf-d__vis inf-rainbars">
            {hours.map((h, i) => (
              <span key={i} className="inf-rainbars__col">
                <span className="inf-rainbars__bar">
                  <span style={{ height: `${Math.max(4, h.rain)}%`, opacity: 0.45 + h.rain / 180 }} />
                </span>
                <span className="inf-rainbars__t">{i % 3 === 0 ? h.time.slice(0, 2) : ""}</span>
              </span>
            ))}
          </div>
        </div>
      </>
    );
  } else if (st === "wind") {
    const bf = beaufort(w.wind);
    const v = clamp01(w.wind / 60);
    const a = Math.PI * (1 - v);
    body = (
      <>
        <DetailHead icon="🌬️" title="Wind" place={place} />
        <div className="inf-d">
          <div className="inf-d__text">
            <span className="inf-d__big">
              {w.wind}
              <small> km/h</small>
            </span>
            <span className="inf-d__sub lw-ellipsis">{bf.name}</span>
            <span className="inf-d__sub inf-dim lw-ellipsis">Beaufort force {bf.force}</span>
          </div>
          <svg viewBox="0 0 100 60" className="inf-d__vis inf-gauge">
            <path d="M10 52A40 40 0 0 1 90 52" className="inf-gauge__track" />
            <path d="M10 52A40 40 0 0 1 90 52" className="inf-gauge__fill" pathLength={100} strokeDasharray={`${v * 100} 100`} />
            <line x1="50" y1="52" x2={50 + Math.cos(a) * 32} y2={52 - Math.sin(a) * 32} className="inf-gauge__needle" />
            <circle cx="50" cy="52" r="3.5" fill="#fff" />
            <text x="10" y="59" className="inf-gauge__lbl">0</text>
            <text x="90" y="59" className="inf-gauge__lbl" textAnchor="end">60</text>
          </svg>
        </div>
      </>
    );
  } else if (st === "humidity") {
    const dp = dewPoint(w.temp, w.humidity);
    const level = w.humidity < 30 ? "Dry" : w.humidity < 60 ? "Comfortable" : w.humidity < 80 ? "Humid" : "Very humid";
    const fillY = 8 + (1 - w.humidity / 100) * 50;
    const clip = `d${uid}`;
    body = (
      <>
        <DetailHead icon="💧" title="Humidity" place={place} />
        <div className="inf-d">
          <div className="inf-d__text">
            <span className="inf-d__big">{w.humidity}%</span>
            <span className="inf-d__sub lw-ellipsis">{level}</span>
            <span className="inf-d__sub inf-dim lw-ellipsis">Dew point {dp}°</span>
          </div>
          <svg viewBox="0 0 48 64" className="inf-d__vis inf-drop">
            <defs>
              <clipPath id={clip}>
                <path d="M24 4C24 4 6 26 6 40a18 18 0 0 0 36 0C42 26 24 4 24 4z" />
              </clipPath>
            </defs>
            <path d="M24 4C24 4 6 26 6 40a18 18 0 0 0 36 0C42 26 24 4 24 4z" className="inf-drop__shell" />
            <rect x="0" y={fillY} width="48" height="64" clipPath={`url(#${clip})`} className="inf-drop__water" />
          </svg>
        </div>
      </>
    );
  } else if (st === "uv") {
    const uv = today?.uv ?? 0;
    const lv = uvLevel(uv);
    body = (
      <>
        <DetailHead icon="🕶️" title="UV index" place={place} />
        <div className="inf-uv">
          <div className="inf-uv__top">
            <span className="inf-d__big">{uv}</span>
            <span className="inf-uv__name" style={{ color: lv.color }}>
              {lv.name}
            </span>
            <span className="inf-uv__week inf-wide">
              {w.daily.slice(0, 7).map((d, i) => (
                <span key={i} title={`${d.day}: ${d.uv}`}>
                  <span style={{ height: `${Math.max(8, clamp01(d.uv / 11) * 100)}%`, background: uvLevel(d.uv).color }} />
                  <i>{d.day.slice(0, 1)}</i>
                </span>
              ))}
            </span>
          </div>
          <span className="inf-uv__scale">
            <i style={{ left: `${clamp01(uv / 11) * 100}%` }} />
          </span>
          <span className="inf-d__sub lw-ellipsis">{lv.tip}</span>
        </div>
      </>
    );
  } else if (st === "sun") {
    const rise = today?.sunrise ?? "07:00";
    const set = today?.sunset ?? "17:00";
    const { h, m } = cityTime(w, now);
    const cur = h * 60 + m;
    const r = toMin(rise);
    const s = toMin(set);
    const up = cur >= r && cur <= s;
    const t = clamp01((cur - r) / Math.max(1, s - r));
    const ang = Math.PI * (1 - t);
    const sx = 50 + Math.cos(ang) * 42;
    const sy = 48 - Math.sin(ang) * 36;
    const len = Math.max(0, s - r);
    body = (
      <>
        <DetailHead icon={up ? "🌇" : "🌅"} title={up ? "Sunset" : "Sunrise"} place={place} />
        <div className="inf-d">
          <div className="inf-d__text">
            <span className="inf-d__big">{up ? set : rise}</span>
            <span className="inf-d__sub lw-ellipsis">{up ? `Sunrise ${rise}` : `Sunset ${set}`}</span>
            <span className="inf-d__sub inf-dim lw-ellipsis">
              Daylight {Math.floor(len / 60)}h {pad2(len % 60)}m
            </span>
          </div>
          <svg viewBox="0 0 100 58" className="inf-d__vis inf-arc">
            <path d="M8 48A42 36 0 0 1 92 48" className="inf-arc__path" />
            {up ? <path d="M8 48A42 36 0 0 1 92 48" className="inf-arc__done" pathLength={100} strokeDasharray={`${t * 100} 100`} /> : null}
            <line x1="2" y1="48" x2="98" y2="48" className="inf-arc__horizon" />
            {up ? <circle cx={sx} cy={sy} r="5.5" className="inf-arc__sun" /> : <circle cx={cur < r ? 8 : 92} cy="48" r="4" className="inf-arc__sun inf-arc__sun--down" />}
          </svg>
        </div>
      </>
    );
  } else {
    const diff = w.feels - w.temp;
    const why =
      Math.abs(diff) <= 1 ? "Similar to the actual temperature." : diff < 0 ? (w.wind > 15 ? "Wind is making it feel cooler." : "It feels cooler than it is.") : w.humidity > 60 ? "Humidity is making it feel warmer." : "It feels warmer than it is.";
    const lo = Math.min(w.temp, w.feels) - 8;
    const hi = Math.max(w.temp, w.feels) + 8;
    const pos = (v: number) => `${((v - lo) / (hi - lo)) * 100}%`;
    body = (
      <>
        <DetailHead icon="🌡️" title="Feels like" place={place} />
        <div className="inf-feels">
          <span className="inf-d__big">{w.feels}°</span>
          <span className="inf-d__sub inf-feels__why">{why}</span>
          <span className="inf-feels__scale">
            <i className="inf-feels__mark inf-feels__mark--real" style={{ left: pos(w.temp) }}>
              <b>Actual {w.temp}°</b>
            </i>
            <i className="inf-feels__mark" style={{ left: pos(w.feels) }} />
          </span>
        </div>
      </>
    );
  }

  return (
    <Panel className={`inf inf-detail inf-detail--${st}`}>
      {body}
      {edit ? <CityField {...props} /> : null}
    </Panel>
  );
}

// —— Air quality (Open-Meteo air quality) ——

interface Air {
  place: string;
  aqi: number;
  pm25: number;
  pm10: number;
  o3: number;
  no2: number;
  hourly: number[];
}

const SAMPLE_AIR: Air = { place: "Your city", aqi: 42, pm25: 8, pm10: 15, o3: 61, no2: 12, hourly: [38, 40, 42, 45, 48, 52, 50, 46, 44, 41, 39, 37] };

function aqiLevel(aqi: number) {
  if (aqi <= 50) return { name: "Good", tip: "Air quality is great. Enjoy the outdoors.", color: "#4ade80" };
  if (aqi <= 100) return { name: "Moderate", tip: "Acceptable; very sensitive people take care.", color: "#facc15" };
  if (aqi <= 150) return { name: "Unhealthy for some", tip: "Sensitive groups should limit time outside.", color: "#fb923c" };
  if (aqi <= 200) return { name: "Unhealthy", tip: "Limit long outdoor effort.", color: "#f87171" };
  if (aqi <= 300) return { name: "Very unhealthy", tip: "Avoid outdoor activity.", color: "#c084fc" };
  return { name: "Hazardous", tip: "Stay indoors.", color: "#e11d48" };
}

function AirQuality(props: LibProps) {
  const { options, preview, style, edit } = props;
  const city = ((options.city as string) || "").trim();
  const key = city && !preview ? `air:${city.toLowerCase()}` : null;
  const { value, error } = useRemote<Air>(key, MIN_REFRESH, async () => {
    const g = await geocode(city);
    const f = await getJson(
      `https://air-quality-api.open-meteo.com/v1/air-quality?latitude=${g.lat}&longitude=${g.lon}&timezone=auto&current=us_aqi,pm2_5,pm10,ozone,nitrogen_dioxide&hourly=us_aqi&forecast_hours=12`,
    );
    return {
      place: g.name,
      aqi: Math.round(f.current.us_aqi ?? 0),
      pm25: Math.round(f.current.pm2_5 ?? 0),
      pm10: Math.round(f.current.pm10 ?? 0),
      o3: Math.round(f.current.ozone ?? 0),
      no2: Math.round(f.current.nitrogen_dioxide ?? 0),
      hourly: ((f.hourly?.us_aqi as (number | null)[]) ?? []).map((v) => v ?? 0),
    };
  });
  const a = value ?? SAMPLE_AIR;
  const place = error && !preview ? error : !key && !preview ? "Set a city" : a.place;
  const lv = aqiLevel(a.aqi);
  const pollutants: [string, number][] = [
    ["PM2.5", a.pm25],
    ["PM10", a.pm10],
    ["O₃", a.o3],
    ["NO₂", a.no2],
  ];
  return (
    <Panel className={`inf inf-air inf-air--${style}`}>
      <DetailHead icon="🍃" title="Air quality" place={place} />
      {style === "bar" ? (
        <div className="inf-uv">
          <div className="inf-uv__top">
            <span className="inf-d__big">{a.aqi}</span>
            <span className="inf-uv__name" style={{ color: lv.color }}>
              {lv.name}
            </span>
            <span className="inf-air__spark inf-wide">
              <Spark values={a.hourly} max={Math.max(100, ...a.hourly)} color={lv.color} height={30} />
            </span>
          </div>
          <span className="inf-uv__scale inf-uv__scale--aqi">
            <i style={{ left: `${clamp01(a.aqi / 300) * 100}%` }} />
          </span>
          <span className="inf-d__sub lw-ellipsis">{lv.tip}</span>
        </div>
      ) : (
        <div className="inf-d">
          <Ring value={a.aqi / 300} size={68} stroke={7} color={lv.color}>
            <span className="inf-air__num">{a.aqi}</span>
            <span className="inf-air__unit">AQI</span>
          </Ring>
          <div className="inf-d__text">
            <span className="inf-air__name" style={{ color: lv.color }}>
              {lv.name}
            </span>
            <span className="inf-d__sub inf-clamp2">{lv.tip}</span>
          </div>
          <div className="inf-air__list inf-wide">
            {pollutants.map(([n, v]) => (
              <span key={n}>
                <i>{n}</i>
                {v}
              </span>
            ))}
          </div>
        </div>
      )}
      {edit ? <CityField {...props} /> : null}
    </Panel>
  );
}

// —— Currency (Frankfurter) ——

interface Rates {
  base: string;
  date: string;
  /** code → last 30 days of rates (oldest first) */
  series: Record<string, number[]>;
}

const SAMPLE_RATES: Rates = {
  base: "EUR",
  date: "",
  series: {
    USD: Array.from({ length: 22 }, (_, i) => 1.07 + 0.012 * Math.sin(i / 3) + i * 0.0008),
    GBP: Array.from({ length: 22 }, (_, i) => 0.85 + 0.004 * Math.cos(i / 4)),
    JPY: Array.from({ length: 22 }, (_, i) => 160 + 2.4 * Math.sin(i / 5) + i * 0.1),
    CHF: Array.from({ length: 22 }, (_, i) => 0.94 - 0.003 * Math.sin(i / 3)),
  },
};

/** Currency code → flag country (for the picture). */
function currencyFlag(code: string) {
  const special: Record<string, string> = { EUR: "eu", ANG: "cw", XAF: "cm", XOF: "sn", XCD: "ag", XPF: "pf" };
  return special[code] ?? code.slice(0, 2);
}

const fmtRate = (v: number) => (v >= 100 ? v.toFixed(1) : v >= 10 ? v.toFixed(2) : v.toFixed(4));
const fmtMoney = (v: number) => (Number.isFinite(v) ? v.toLocaleString([], { maximumFractionDigits: Math.abs(v) >= 1 ? 2 : 4 }) : "—");

function parseCodes(raw: string) {
  return raw
    .toUpperCase()
    .split(/[\s,;]+/)
    .map((s) => s.trim())
    .filter((s) => /^[A-Z]{3}$/.test(s));
}

function Currency(props: LibProps) {
  const { tileId, options, setOptions, preview, style, edit } = props;
  const base = parseCodes((options.base as string) || "EUR")[0] ?? "EUR";
  const targets = parseCodes((options.targets as string) || "USD, GBP, JPY, CHF").filter((c) => c !== base).slice(0, 6);
  const key = !preview && targets.length ? `fx:${base}:${targets.join(",")}` : null;
  const { value, error } = useRemote<Rates>(key, 60 * 60_000, async () => {
    const start = new Date(Date.now() - 32 * 86_400_000).toISOString().slice(0, 10);
    const f = await getJson(`https://api.frankfurter.dev/v1/${start}..?from=${base}&to=${targets.join(",")}`);
    const days = Object.keys(f.rates ?? {}).sort();
    const series: Record<string, number[]> = {};
    for (const c of targets) series[c] = days.map((d) => Number(f.rates[d]?.[c])).filter((v) => Number.isFinite(v));
    return { base, date: days[days.length - 1] ?? "", series };
  });
  const r = value ?? SAMPLE_RATES;
  const codes = Object.keys(r.series).filter((c) => r.series[c].length);
  const [amountRaw, setAmount] = useStored<string>(tileId, "amount", "100");
  const [swap, setSwap] = useStored<boolean>(tileId, "swap", false);
  const amount = Number(amountRaw.replace(",", ".")) || 0;
  const status = error && !preview ? error : r.date ? `Rates of ${r.date}` : preview || !key ? "Sample rates" : "Loading…";

  const settings = edit ? (
    <Settings>
      <Field label="From" value={(options.base as string) ?? "EUR"} placeholder="EUR" onChange={(v) => setOptions({ base: v })} />
      <Field label="To (codes)" value={(options.targets as string) ?? "USD, GBP, JPY, CHF"} placeholder="USD, GBP" onChange={(v) => setOptions({ targets: v })} />
    </Settings>
  ) : null;

  if (style === "rates") {
    return (
      <Panel className="inf inf-fx" title={`${r.base} rates`} icon="💱" right={<span className="inf-fx__date">{status}</span>}>
        <div className="inf-fx__rows">
          {codes.map((c) => {
            const s = r.series[c];
            const last = s[s.length - 1];
            const first = s[0];
            const ch = first ? ((last - first) / first) * 100 : 0;
            const min = Math.min(...s);
            const range = Math.max(...s) - min || 1;
            return (
              <div key={c} className="inf-fx__row">
                <Flag code={currencyFlag(c)} />
                <span className="inf-fx__code">{c}</span>
                <span className="inf-fx__spark inf-wide">
                  <Spark values={s.map((v) => 0.1 + ((v - min) / range) * 0.85)} max={1} color={ch >= 0 ? "#4ade80" : "#f87171"} height={18} fill={false} />
                </span>
                <span className="inf-fx__rate">{fmtRate(last)}</span>
                <span className={`inf-fx__ch ${ch >= 0 ? "is-up" : "is-down"}`}>
                  {ch >= 0 ? "▲" : "▼"} {Math.abs(ch).toFixed(1)}%
                </span>
              </div>
            );
          })}
        </div>
        {settings}
      </Panel>
    );
  }

  const main = codes[0];
  const rate = main ? r.series[main][r.series[main].length - 1] : 0;
  const from = swap ? main ?? "USD" : r.base;
  const to = swap ? r.base : main ?? "USD";
  const k = swap ? (rate ? 1 / rate : 0) : rate;
  const baseAmount = swap ? amount * k : amount;
  return (
    <Panel className="inf inf-cv" title="Converter" icon="💱" right={<span className="inf-fx__date">{status}</span>}>
      <div className="inf-cv__main">
        <div className="inf-cv__pair">
          <label className="inf-cv__box" onPointerDown={stop} onClick={stop}>
            <Flag code={currencyFlag(from)} />
            <input
              value={amountRaw}
              inputMode="decimal"
              readOnly={edit}
              tabIndex={edit ? -1 : 0}
              onChange={(e) => setAmount(e.target.value.replace(/[^\d.,]/g, "").slice(0, 12))}
            />
            <span className="inf-cv__code">{from}</span>
          </label>
          <RoundBtn edit={edit} title="Swap" onClick={() => setSwap(!swap)}>
            ⇅
          </RoundBtn>
          <div className="inf-cv__box inf-cv__box--out">
            <Flag code={currencyFlag(to)} />
            <span className="inf-cv__out lw-ellipsis">{fmtMoney(amount * k)}</span>
            <span className="inf-cv__code">{to}</span>
          </div>
        </div>
        <div className="inf-cv__more inf-wide">
          {codes
            .filter((c) => c !== main)
            .map((c) => {
              const s = r.series[c];
              return (
                <span key={c} className="inf-cv__line">
                  <span className="lw-ellipsis">{c}</span>
                  <b className="lw-ellipsis">{fmtMoney(baseAmount * s[s.length - 1])}</b>
                </span>
              );
            })}
        </div>
      </div>
      <span className="inf-cv__rate lw-ellipsis inf-dim">
        1 {from} = {fmtRate(k)} {to}
      </span>
      {settings}
    </Panel>
  );
}

// —— News (the app's own top article) ——

const SAMPLE_ARTICLE = {
  title: "Astronomers spot a rare double comet passing close to Earth this week",
  source: "Lucent News",
  summary: "The pair will be visible with binoculars just after sunset, low in the western sky, for the next few evenings.",
  image_url: null as string | null,
  published_at: null as string | null,
};

function News({ data, style, preview }: LibProps) {
  const a = !preview && data.article ? data.article : SAMPLE_ARTICLE;
  const ago = timeAgo(a.published_at, data.clock);
  if (style === "ticker") {
    return (
      <Panel className="inf inf-tick">
        <div className="inf-tick__head">
          <span className="inf-tick__live">TOP STORY</span>
          <span className="lw-ellipsis inf-dim">{[a.source, ago].filter(Boolean).join(" · ")}</span>
        </div>
        <div className="inf-tick__track">
          <span className="inf-tick__run" key={a.title}>
            <span>{a.title}</span>
            <span aria-hidden>{a.title}</span>
          </span>
        </div>
        {a.summary ? <span className="inf-tick__sum inf-tall-inline lw-ellipsis inf-dim">{a.summary}</span> : null}
      </Panel>
    );
  }
  return (
    <Panel className={`inf inf-news${a.image_url ? " has-img" : ""}`}>
      {a.image_url ? <img className="inf-news__img" src={a.image_url} alt="" draggable={false} /> : null}
      <div className="inf-news__body">
        <div className="lw-head">
          <span className="lw-head__icon">📰</span>
          <span className="lw-head__title">{a.source || "News"}</span>
          {ago ? <span className="lw-head__right">{ago}</span> : null}
        </div>
        <span className="inf-news__title">{a.title}</span>
        {a.summary ? <span className="inf-news__sum inf-tall">{a.summary}</span> : null}
      </div>
    </Panel>
  );
}

// —— On this day (Wikimedia feed) ——

interface DayEvent {
  year: number;
  text: string;
}

const SAMPLE_EVENTS: DayEvent[] = [
  { year: 1969, text: "Apollo 11 astronauts complete a lunar landing simulation ahead of the first crewed Moon landing." },
  { year: 1903, text: "The Wright brothers prepare their Flyer for its first powered, controlled flight." },
  { year: 1773, text: "Colonists dump tea into Boston Harbor in protest of British taxes." },
  { year: 1997, text: "A new space telescope sends back its first deep-field images." },
  { year: 2010, text: "A record-breaking cold snap covers much of northern Europe in snow." },
];

function OnThisDay({ data, style, preview }: LibProps) {
  const now = data.clock;
  const mm = pad2(now.getMonth() + 1);
  const dd = pad2(now.getDate());
  const key = preview ? null : `otd:${mm}-${dd}`;
  const { value } = useRemote<DayEvent[]>(key, 24 * 60 * 60_000, async () => {
    const f = await getJson(`https://api.wikimedia.org/feed/v1/wikipedia/en/onthisday/events/${mm}/${dd}`);
    return ((f.events ?? []) as { year: number; text: string }[]).slice(0, 40).map((e) => ({ year: e.year, text: e.text }));
  });
  const list = value && value.length ? value : SAMPLE_EVENTS;
  const date = now.toLocaleDateString([], { month: "long", day: "numeric" });
  if (style === "list") {
    const sorted = [...list].sort((x, y) => y.year - x.year).slice(0, 8);
    return (
      <Panel className="inf inf-otd" title={`On this day · ${date}`} icon="📜">
        <div className="inf-otd__rows">
          {sorted.map((e, i) => (
            <div key={i} className="inf-otd__row">
              <b>{e.year}</b>
              <span className="lw-ellipsis">{e.text}</span>
            </div>
          ))}
        </div>
      </Panel>
    );
  }
  const idx = Math.floor(now.getTime() / 45_000) % list.length;
  const e = list[idx];
  const ago = now.getFullYear() - e.year;
  return (
    <Panel className="inf inf-otd inf-otd--card">
      <div className="lw-head">
        <span className="lw-head__icon">📜</span>
        <span className="lw-head__title">On this day</span>
        <span className="lw-head__right">{date}</span>
      </div>
      <div className="inf-otd__card" key={idx}>
        <span className="inf-otd__year">
          {e.year}
          <small>{ago > 0 ? ` · ${ago} years ago` : ""}</small>
        </span>
        <span className="inf-otd__text">{e.text}</span>
      </div>
    </Panel>
  );
}

// —— Local lists: quotes, words, facts, countries ——

const QUOTES: [string, string][] = [
  ["The journey of a thousand miles begins with one step.", "Lao Tzu"],
  ["Waste no more time arguing what a good man should be. Be one.", "Marcus Aurelius"],
  ["It does not matter how slowly you go as long as you do not stop.", "Confucius"],
  ["Luck is what happens when preparation meets opportunity.", "Seneca"],
  ["We suffer more often in imagination than in reality.", "Seneca"],
  ["Well done is better than well said.", "Benjamin Franklin"],
  ["Go confidently in the direction of your dreams.", "Henry David Thoreau"],
  ["The secret of getting ahead is getting started.", "Mark Twain"],
  ["The only true wisdom is in knowing you know nothing.", "Socrates"],
  ["Simplicity is the ultimate sophistication.", "Leonardo da Vinci"],
  ["Well begun is half done.", "Aristotle"],
  ["Adopt the pace of nature: her secret is patience.", "Ralph Waldo Emerson"],
  ["Our life is frittered away by detail. Simplify, simplify.", "Henry David Thoreau"],
  ["The best way out is always through.", "Robert Frost"],
  ["Energy and persistence conquer all things.", "Benjamin Franklin"],
  ["Fortune favors the bold.", "Virgil"],
  ["Hope is the thing with feathers that perches in the soul.", "Emily Dickinson"],
  ["Do what you can, with what you have, where you are.", "Theodore Roosevelt"],
  ["Happiness depends upon ourselves.", "Aristotle"],
  ["Dwell on the beauty of life. Watch the stars, and see yourself running with them.", "Marcus Aurelius"],
  ["To be, rather than to seem.", "Cicero"],
  ["I think, therefore I am.", "René Descartes"],
  ["Time is the wisest counselor of all.", "Pericles"],
  ["The most wasted of all days is one without laughter.", "Nicolas Chamfort"],
  ["Knowing is not enough; we must apply.", "Johann Wolfgang von Goethe"],
  ["Nature does not hurry, yet everything is accomplished.", "Lao Tzu"],
  ["What we achieve inwardly will change outer reality.", "Plutarch"],
  ["He who is not courageous enough to take risks will accomplish nothing in life.", "Muhammad Ali"],
  ["The obstacle is the path.", "Zen proverb"],
  ["Little by little, one travels far.", "Spanish proverb"],
];

const WORDS: { w: string; pos: string; say: string; def: string; ex: string }[] = [
  { w: "serendipity", pos: "noun", say: "ser·en·dip·i·ty", def: "Finding something good without looking for it.", ex: "Meeting her there was pure serendipity." },
  { w: "ephemeral", pos: "adjective", say: "e·phem·er·al", def: "Lasting for a very short time.", ex: "The ephemeral glow of a sunset." },
  { w: "petrichor", pos: "noun", say: "pet·ri·chor", def: "The pleasant earthy smell after rain falls on dry ground.", ex: "The petrichor drifted through the open window." },
  { w: "luminous", pos: "adjective", say: "lu·mi·nous", def: "Giving off light; bright or shining.", ex: "A luminous full moon rose over the bay." },
  { w: "mellifluous", pos: "adjective", say: "mel·lif·lu·ous", def: "Sweet or musical; pleasant to hear.", ex: "Her mellifluous voice filled the hall." },
  { w: "halcyon", pos: "adjective", say: "hal·cy·on", def: "Calm, peaceful and happy, often of a past time.", ex: "The halcyon days of summer." },
  { w: "quintessential", pos: "adjective", say: "quin·tes·sen·tial", def: "The most perfect or typical example of something.", ex: "A quintessential seaside town." },
  { w: "ebullient", pos: "adjective", say: "e·bul·lient", def: "Cheerful and full of energy.", ex: "An ebullient crowd greeted the team." },
  { w: "sanguine", pos: "adjective", say: "san·guine", def: "Optimistic, especially in a hard situation.", ex: "She stayed sanguine about the results." },
  { w: "wanderlust", pos: "noun", say: "wan·der·lust", def: "A strong desire to travel.", ex: "Wanderlust took him across six continents." },
  { w: "solace", pos: "noun", say: "sol·ace", def: "Comfort in a time of sadness.", ex: "He found solace in music." },
  { w: "ineffable", pos: "adjective", say: "in·ef·fa·ble", def: "Too great to be described in words.", ex: "The ineffable beauty of the canyon." },
  { w: "laconic", pos: "adjective", say: "la·con·ic", def: "Using very few words.", ex: "His laconic reply: “Fine.”" },
  { w: "zenith", pos: "noun", say: "ze·nith", def: "The highest point reached.", ex: "The sun was at its zenith." },
  { w: "nebulous", pos: "adjective", say: "neb·u·lous", def: "Unclear, vague or hazy.", ex: "The plan was still nebulous." },
  { w: "aplomb", pos: "noun", say: "a·plomb", def: "Calm self-confidence, especially under pressure.", ex: "She handled the questions with aplomb." },
  { w: "candor", pos: "noun", say: "can·dor", def: "Openness and honesty.", ex: "I appreciated his candor." },
  { w: "ethereal", pos: "adjective", say: "e·the·re·al", def: "Extremely light and delicate; heavenly.", ex: "Ethereal mist hung over the lake." },
  { w: "gregarious", pos: "adjective", say: "gre·gar·i·ous", def: "Fond of company; sociable.", ex: "A gregarious host who knew every guest." },
  { w: "idyllic", pos: "adjective", say: "i·dyl·lic", def: "Extremely happy, peaceful or picturesque.", ex: "An idyllic village in the hills." },
  { w: "juxtapose", pos: "verb", say: "jux·ta·pose", def: "To place side by side to compare or contrast.", ex: "The gallery juxtaposes old and new art." },
  { w: "lucid", pos: "adjective", say: "lu·cid", def: "Clear and easy to understand.", ex: "A lucid explanation of the theory." },
  { w: "meander", pos: "verb", say: "me·an·der", def: "To wander slowly without a fixed path.", ex: "The river meanders through the valley." },
  { w: "penchant", pos: "noun", say: "pen·chant", def: "A strong liking or habit.", ex: "A penchant for late-night walks." },
  { w: "quixotic", pos: "adjective", say: "quix·ot·ic", def: "Idealistic in a way that is not practical.", ex: "A quixotic quest to read every book." },
  { w: "ubiquitous", pos: "adjective", say: "u·biq·ui·tous", def: "Found everywhere.", ex: "Phones have become ubiquitous." },
  { w: "verdant", pos: "adjective", say: "ver·dant", def: "Green with grass or plants.", ex: "Verdant hills rolled to the horizon." },
  { w: "whimsical", pos: "adjective", say: "whim·si·cal", def: "Playful and unusual in an appealing way.", ex: "A whimsical little teapot." },
  { w: "eloquent", pos: "adjective", say: "el·o·quent", def: "Fluent and persuasive in speaking or writing.", ex: "An eloquent speech moved the room." },
  { w: "resilience", pos: "noun", say: "re·sil·ience", def: "The ability to recover quickly from difficulty.", ex: "The town showed great resilience." },
];

const FACTS = [
  "Honey never spoils: edible honey has been found in ancient Egyptian tombs.",
  "Octopuses have three hearts and blue blood.",
  "A day on Venus is longer than a year on Venus.",
  "Bananas are berries, but strawberries are not.",
  "The Eiffel Tower can grow about 15 cm taller in summer heat.",
  "Sharks existed before trees did.",
  "A group of flamingos is called a flamboyance.",
  "Wombat droppings are cube-shaped.",
  "There are more possible games of chess than atoms in the observable universe.",
  "Sea otters hold hands while they sleep so they don't drift apart.",
  "The heart of a blue whale is about the size of a small car.",
  "Light from the Sun takes about 8 minutes to reach Earth.",
  "Butterflies taste with their feet.",
  "A bolt of lightning is about five times hotter than the Sun's surface.",
  "Koalas sleep up to 22 hours a day.",
  "The shortest war in history lasted around 38 minutes.",
  "Saturn would float in water if you had a bathtub big enough.",
  "Cows have best friends and get stressed when separated.",
  "Your brain uses about 20% of your body's energy.",
  "Hot water can freeze faster than cold water under some conditions.",
  "There are more trees on Earth than stars in the Milky Way.",
  "Snails can sleep for up to three years.",
  "The Moon drifts about 3.8 cm farther from Earth every year.",
  "Sloths can hold their breath longer than dolphins.",
  "Venus is the only planet that spins clockwise.",
  "A cloud can weigh more than a million kilograms.",
  "Pineapples take about two years to grow.",
  "Some turtles can breathe through their rear ends.",
  "The inventor of the Pringles can was buried in one.",
  "Hummingbirds are the only birds that can fly backwards.",
  "Antarctica is the largest desert in the world.",
  "An ostrich's eye is bigger than its brain.",
];

const COUNTRIES: { c: string; n: string; cap: string; reg: string; pop: string; lang: string; cur: string }[] = [
  { c: "jp", n: "Japan", cap: "Tokyo", reg: "East Asia", pop: "124M", lang: "Japanese", cur: "Yen" },
  { c: "br", n: "Brazil", cap: "Brasília", reg: "South America", pop: "216M", lang: "Portuguese", cur: "Real" },
  { c: "ca", n: "Canada", cap: "Ottawa", reg: "North America", pop: "40M", lang: "English, French", cur: "Dollar" },
  { c: "fr", n: "France", cap: "Paris", reg: "Western Europe", pop: "68M", lang: "French", cur: "Euro" },
  { c: "id", n: "Indonesia", cap: "Jakarta", reg: "Southeast Asia", pop: "278M", lang: "Indonesian", cur: "Rupiah" },
  { c: "ke", n: "Kenya", cap: "Nairobi", reg: "East Africa", pop: "55M", lang: "Swahili, English", cur: "Shilling" },
  { c: "no", n: "Norway", cap: "Oslo", reg: "Northern Europe", pop: "5.5M", lang: "Norwegian", cur: "Krone" },
  { c: "mx", n: "Mexico", cap: "Mexico City", reg: "North America", pop: "129M", lang: "Spanish", cur: "Peso" },
  { c: "nz", n: "New Zealand", cap: "Wellington", reg: "Oceania", pop: "5.2M", lang: "English, Māori", cur: "Dollar" },
  { c: "eg", n: "Egypt", cap: "Cairo", reg: "North Africa", pop: "113M", lang: "Arabic", cur: "Pound" },
  { c: "in", n: "India", cap: "New Delhi", reg: "South Asia", pop: "1.43B", lang: "Hindi, English", cur: "Rupee" },
  { c: "it", n: "Italy", cap: "Rome", reg: "Southern Europe", pop: "59M", lang: "Italian", cur: "Euro" },
  { c: "pe", n: "Peru", cap: "Lima", reg: "South America", pop: "34M", lang: "Spanish, Quechua", cur: "Sol" },
  { c: "kr", n: "South Korea", cap: "Seoul", reg: "East Asia", pop: "52M", lang: "Korean", cur: "Won" },
  { c: "za", n: "South Africa", cap: "Pretoria", reg: "Southern Africa", pop: "60M", lang: "11 official", cur: "Rand" },
  { c: "is", n: "Iceland", cap: "Reykjavík", reg: "Northern Europe", pop: "0.39M", lang: "Icelandic", cur: "Króna" },
  { c: "ma", n: "Morocco", cap: "Rabat", reg: "North Africa", pop: "37M", lang: "Arabic, Berber", cur: "Dirham" },
  { c: "au", n: "Australia", cap: "Canberra", reg: "Oceania", pop: "27M", lang: "English", cur: "Dollar" },
  { c: "ar", n: "Argentina", cap: "Buenos Aires", reg: "South America", pop: "46M", lang: "Spanish", cur: "Peso" },
  { c: "vn", n: "Vietnam", cap: "Hanoi", reg: "Southeast Asia", pop: "99M", lang: "Vietnamese", cur: "Đồng" },
  { c: "gr", n: "Greece", cap: "Athens", reg: "Southern Europe", pop: "10M", lang: "Greek", cur: "Euro" },
  { c: "ch", n: "Switzerland", cap: "Bern", reg: "Central Europe", pop: "8.8M", lang: "German, French, Italian", cur: "Franc" },
  { c: "th", n: "Thailand", cap: "Bangkok", reg: "Southeast Asia", pop: "72M", lang: "Thai", cur: "Baht" },
  { c: "ng", n: "Nigeria", cap: "Abuja", reg: "West Africa", pop: "224M", lang: "English", cur: "Naira" },
  { c: "se", n: "Sweden", cap: "Stockholm", reg: "Northern Europe", pop: "10.5M", lang: "Swedish", cur: "Krona" },
  { c: "tr", n: "Türkiye", cap: "Ankara", reg: "Western Asia", pop: "85M", lang: "Turkish", cur: "Lira" },
  { c: "cl", n: "Chile", cap: "Santiago", reg: "South America", pop: "20M", lang: "Spanish", cur: "Peso" },
  { c: "pt", n: "Portugal", cap: "Lisbon", reg: "Southern Europe", pop: "10.4M", lang: "Portuguese", cur: "Euro" },
  { c: "np", n: "Nepal", cap: "Kathmandu", reg: "South Asia", pop: "30M", lang: "Nepali", cur: "Rupee" },
  { c: "ie", n: "Ireland", cap: "Dublin", reg: "Northern Europe", pop: "5.3M", lang: "English, Irish", cur: "Euro" },
  { c: "et", n: "Ethiopia", cap: "Addis Ababa", reg: "East Africa", pop: "126M", lang: "Amharic", cur: "Birr" },
  { c: "fi", n: "Finland", cap: "Helsinki", reg: "Northern Europe", pop: "5.6M", lang: "Finnish, Swedish", cur: "Euro" },
  { c: "ph", n: "Philippines", cap: "Manila", reg: "Southeast Asia", pop: "117M", lang: "Filipino, English", cur: "Peso" },
  { c: "de", n: "Germany", cap: "Berlin", reg: "Central Europe", pop: "84M", lang: "German", cur: "Euro" },
  { c: "co", n: "Colombia", cap: "Bogotá", reg: "South America", pop: "52M", lang: "Spanish", cur: "Peso" },
  { c: "mn", n: "Mongolia", cap: "Ulaanbaatar", reg: "East Asia", pop: "3.4M", lang: "Mongolian", cur: "Tögrög" },
];

function Quote({ tileId, data, style, edit }: LibProps) {
  const { item, next } = useDaily(tileId, QUOTES, data.clock);
  const [text, who] = item;
  return (
    <Panel className={`inf inf-quote inf-quote--${style}`}>
      <div className="inf-quote__top">
        <span className="inf-quote__mark">“</span>
        <RoundBtn edit={edit} title="Another quote" onClick={next}>
          ↻
        </RoundBtn>
      </div>
      <span className="inf-quote__text">{text}</span>
      <span className="inf-quote__who lw-ellipsis">— {who}</span>
    </Panel>
  );
}

function Word({ tileId, data, style, edit }: LibProps) {
  const { item, next } = useDaily(tileId, WORDS, data.clock);
  return (
    <Panel className={`${style === "paper" ? "inf-light inf-paper" : "inf"} inf-word`}>
      <div className="inf-word__top">
        <span className="inf-word__label">Word of the day</span>
        <RoundBtn edit={edit} title="Another word" onClick={next}>
          ↻
        </RoundBtn>
      </div>
      <span className="inf-word__w lw-ellipsis">{item.w}</span>
      <span className="inf-word__say lw-ellipsis">
        <i>{item.pos}</i> · {item.say}
      </span>
      <span className="inf-word__def">{item.def}</span>
      <span className="inf-word__ex inf-tall">“{item.ex}”</span>
    </Panel>
  );
}

function Fact({ tileId, data, style, edit }: LibProps) {
  const { item, next } = useDaily(tileId, FACTS, data.clock);
  return (
    <Panel className={`${style === "bubble" ? "inf-solid inf-fact--bubble" : "inf"} inf-fact`}>
      <div className="inf-quote__top">
        <span className="inf-fact__label">💡 Did you know?</span>
        <RoundBtn edit={edit} title="Another fact" onClick={next}>
          ↻
        </RoundBtn>
      </div>
      <span className="inf-fact__text">{item}</span>
    </Panel>
  );
}

function Country({ tileId, data, style, edit }: LibProps) {
  const { item, next } = useDaily(tileId, COUNTRIES, data.clock);
  const stats: [string, string][] = [
    ["Capital", item.cap],
    ["People", item.pop],
    ["Language", item.lang],
    ["Currency", item.cur],
  ];
  if (style === "card") {
    return (
      <Panel className="inf inf-country inf-country--card">
        <div className="inf-country__top">
          <Flag code={item.c} className="inf-country__mini" />
          <span className="inf-grow">
            <span className="inf-country__name lw-ellipsis">{item.n}</span>
            <span className="inf-d__sub lw-ellipsis">{item.reg}</span>
          </span>
          <RoundBtn edit={edit} title="Another country" onClick={next}>
            ↻
          </RoundBtn>
        </div>
        <div className="inf-country__grid">
          {stats.map(([k, v]) => (
            <span key={k}>
              <i>{k}</i>
              <b className="lw-ellipsis">{v}</b>
            </span>
          ))}
        </div>
      </Panel>
    );
  }
  return (
    <Panel className="inf inf-country">
      <div className="inf-country__flagwrap">
        <Flag code={item.c} className="inf-country__flag" />
      </div>
      <div className="inf-country__info">
        <span className="inf-country__label">Country of the day</span>
        <span className="inf-country__name lw-ellipsis">{item.n}</span>
        <span className="inf-d__sub lw-ellipsis">
          {item.cap} · {item.reg}
        </span>
        <span className="inf-d__sub inf-dim lw-ellipsis inf-tall-inline">
          {item.pop} people · {item.lang}
        </span>
      </div>
      <span className="inf-country__btn">
        <RoundBtn edit={edit} title="Another country" onClick={next}>
          ↻
        </RoundBtn>
      </span>
    </Panel>
  );
}

// —— Holiday countdown ——

const HOLIDAYS: [string, number, number, string][] = [
  ["New Year's Day", 1, 1, "🎆"],
  ["Valentine's Day", 2, 14, "💝"],
  ["Halloween", 10, 31, "🎃"],
  ["Christmas", 12, 25, "🎄"],
];

function nextHoliday(now: Date) {
  const today = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  let best: { name: string; date: Date; icon: string } | null = null;
  for (const [name, m, d, icon] of HOLIDAYS) {
    let date = new Date(now.getFullYear(), m - 1, d);
    if (date < today) date = new Date(now.getFullYear() + 1, m - 1, d);
    if (!best || date < best.date) best = { name, date, icon };
  }
  return best!;
}

function Holiday({ data, options, setOptions, style, edit }: LibProps) {
  const now = data.clock;
  const today = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  const raw = ((options.date as string) || "").trim();
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(raw);
  const auto = nextHoliday(now);
  const name = ((options.name as string) || "").trim() || (m ? "The big day" : auto.name);
  const target = m ? new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3])) : auto.date;
  const icon = m ? "🎉" : auto.icon;
  const days = Math.round((target.getTime() - today.getTime()) / 86_400_000);
  const msLeft = target.getTime() - now.getTime();
  const hours = Math.max(0, Math.floor((msLeft % 86_400_000) / 3_600_000));
  const label = days === 0 ? "It's today!" : days < 0 ? `${-days} day${days === -1 ? "" : "s"} ago` : days === 1 ? "Tomorrow" : `${days} days to go`;
  const when = target.toLocaleDateString([], { weekday: "short", month: "short", day: "numeric", year: target.getFullYear() !== now.getFullYear() ? "numeric" : undefined });
  const progress = days <= 0 ? 1 : clamp01(1 - days / 100);
  const settings = edit ? (
    <Settings>
      <Field label="Name" value={(options.name as string) ?? ""} placeholder={auto.name} onChange={(v) => setOptions({ name: v })} />
      <Field label="Date" type="date" value={raw} onChange={(v) => setOptions({ date: v })} />
    </Settings>
  ) : null;
  if (style === "ring") {
    return (
      <Panel className="inf inf-hol inf-hol--ring">
        <Ring value={progress} size={78} stroke={7} color="#ff9f0a">
          <span className="inf-hol__ringnum">{Math.max(0, days)}</span>
          <span className="inf-air__unit">{days === 1 ? "day" : "days"}</span>
        </Ring>
        <div className="inf-d__text">
          <span className="inf-hol__icon">{icon}</span>
          <span className="inf-hol__name lw-ellipsis">{name}</span>
          <span className="inf-d__sub lw-ellipsis">{when}</span>
          {days > 0 && days < 3 ? <span className="inf-d__sub inf-dim">{hours}h left today</span> : null}
        </div>
        {settings}
      </Panel>
    );
  }
  return (
    <Panel className="inf-solid inf-hol inf-hol--big">
      <div className="inf-hol__row">
        <span className="inf-hol__days">{days > 0 ? days : icon}</span>
        <span className="inf-hol__side">
          <span className="inf-hol__label lw-ellipsis">{days > 0 ? (days === 1 ? "day until" : "days until") : label}</span>
          <span className="inf-hol__name lw-ellipsis">{name}</span>
          <span className="inf-d__sub lw-ellipsis">
            {icon} {when}
          </span>
        </span>
      </div>
      {settings}
    </Panel>
  );
}

// —— Moon phase (computed, no network) ——

const SYNODIC = 29.530588853;
const NEW_MOON = Date.UTC(2000, 0, 6, 18, 14);

function moonAt(d: Date) {
  const age = ((((d.getTime() - NEW_MOON) / 86_400_000) % SYNODIC) + SYNODIC) % SYNODIC;
  const p = age / SYNODIC;
  const lit = (1 - Math.cos(2 * Math.PI * p)) / 2;
  const names = ["New moon", "Waxing crescent", "First quarter", "Waxing gibbous", "Full moon", "Waning gibbous", "Last quarter", "Waning crescent"];
  const name = names[Math.floor((p * 8 + 0.5) % 8)];
  return { p, age, lit, name };
}

function MoonDisc({ p, className }: { p: number; className?: string }) {
  const r = 30;
  const c = 32;
  const waxing = p < 0.5;
  const crescent = p < 0.25 || p > 0.75;
  const rx = Math.abs(Math.cos(2 * Math.PI * p)) * r;
  const limb = waxing ? 1 : 0;
  const term = waxing ? (crescent ? 0 : 1) : crescent ? 1 : 0;
  const d = `M${c} ${c - r}A${r} ${r} 0 0 ${limb} ${c} ${c + r}A${rx.toFixed(2)} ${r} 0 0 ${term} ${c} ${c - r}z`;
  return (
    <svg viewBox="0 0 64 64" className={className} aria-hidden>
      <circle cx={c} cy={c} r={r} fill="rgba(255,255,255,0.1)" stroke="rgba(255,255,255,0.18)" strokeWidth="0.8" />
      <path d={d} fill="#f4efd8" />
      <circle cx="24" cy="24" r="4" fill="rgba(0,0,0,0.06)" />
      <circle cx="38" cy="40" r="5" fill="rgba(0,0,0,0.05)" />
    </svg>
  );
}

function Moon({ data }: LibProps) {
  const now = data.clock;
  const m = moonAt(now);
  const toFull = ((0.5 - m.p + 1) % 1) * SYNODIC;
  const toNew = ((1 - m.p) % 1) * SYNODIC;
  const full = new Date(now.getTime() + toFull * 86_400_000);
  const week = Array.from({ length: 7 }, (_, i) => {
    const d = new Date(now.getTime() + (i + 1) * 86_400_000);
    return { d, p: moonAt(d).p };
  });
  return (
    <Panel className="inf inf-moon">
      <MoonDisc p={m.p} className="inf-moon__disc" />
      <div className="inf-d__text">
        <span className="inf-word__label">Moon</span>
        <span className="inf-moon__name lw-ellipsis">{m.name}</span>
        <span className="inf-d__sub lw-ellipsis">{Math.round(m.lit * 100)}% lit</span>
        <span className="inf-d__sub inf-dim lw-ellipsis">
          {toFull < 0.6 ? "Full moon tonight" : `Full moon ${full.toLocaleDateString([], { month: "short", day: "numeric" })}`}
          {toNew < toFull ? ` · New in ${Math.round(toNew)}d` : ""}
        </span>
      </div>
      <div className="inf-moon__week inf-wide">
        {week.map((x, i) => (
          <span key={i}>
            <MoonDisc p={x.p} className="inf-moon__mini" />
            <i>{x.d.toLocaleDateString([], { weekday: "narrow" })}</i>
          </span>
        ))}
      </div>
    </Panel>
  );
}

// —— The list ——

const ALL = ["small", "medium", "large", "xlarge"] as LibWidget["sizes"];

/** Info widgets. */
export const WIDGETS: LibWidget[] = [
  {
    id: "info.weather",
    label: "Weather",
    blurb: "Now, hourly and the week ahead",
    icon: "🌤️",
    category: "info",
    sizes: ["small", "medium", "large", "xlarge"],
    styles: [
      { id: "current", label: "Current" },
      { id: "apple", label: "Light card" },
      { id: "gradient", label: "Sky" },
      { id: "hourly", label: "Hourly" },
      { id: "daily", label: "Forecast" },
      { id: "minimal", label: "Minimal" },
    ],
    defaults: { city: "" },
    Component: WeatherCard,
  },
  {
    id: "info.weather-detail",
    label: "Weather detail",
    blurb: "One reading, up close",
    icon: "🌡️",
    category: "info",
    sizes: ["small", "medium", "large"],
    styles: [
      { id: "rain", label: "Rain chance" },
      { id: "wind", label: "Wind" },
      { id: "humidity", label: "Humidity" },
      { id: "uv", label: "UV index" },
      { id: "sun", label: "Sunrise & sunset" },
      { id: "feels", label: "Feels like" },
    ],
    defaults: { city: "" },
    Component: WeatherDetail,
  },
  {
    id: "info.air",
    label: "Air quality",
    blurb: "US AQI and pollutants for a city",
    icon: "🍃",
    category: "info",
    sizes: ["small", "medium", "large"],
    styles: [
      { id: "ring", label: "Ring" },
      { id: "bar", label: "Scale" },
    ],
    defaults: { city: "" },
    Component: AirQuality,
  },
  {
    id: "info.currency",
    label: "Currency",
    blurb: "Convert money and follow rates",
    icon: "💱",
    category: "info",
    sizes: ["small", "medium", "large"],
    styles: [
      { id: "converter", label: "Converter" },
      { id: "rates", label: "Rates" },
    ],
    defaults: { base: "EUR", targets: "USD, GBP, JPY, CHF" },
    Component: Currency,
  },
  {
    id: "info.news",
    label: "Top story",
    blurb: "The latest headline from your feeds",
    icon: "📰",
    category: "info",
    sizes: ["medium", "small", "large", "xlarge"],
    styles: [
      { id: "card", label: "Card" },
      { id: "ticker", label: "Ticker" },
    ],
    Component: News,
  },
  {
    id: "info.onthisday",
    label: "On this day",
    blurb: "What happened on today's date",
    icon: "📜",
    category: "info",
    sizes: ["medium", "small", "large"],
    styles: [
      { id: "card", label: "Card" },
      { id: "list", label: "Timeline" },
    ],
    Component: OnThisDay,
  },
  {
    id: "info.quote",
    label: "Quote of the day",
    blurb: "A short line to think about",
    icon: "💬",
    category: "info",
    sizes: ["medium", "small", "large"],
    styles: [
      { id: "serif", label: "Classic" },
      { id: "bold", label: "Bold" },
    ],
    Component: Quote,
  },
  {
    id: "info.word",
    label: "Word of the day",
    blurb: "A new word, its meaning and use",
    icon: "📖",
    category: "info",
    sizes: ["medium", "small", "large"],
    styles: [
      { id: "card", label: "Glass" },
      { id: "paper", label: "Paper" },
    ],
    Component: Word,
  },
  {
    id: "info.fact",
    label: "Random fact",
    blurb: "Something surprising, every day",
    icon: "💡",
    category: "info",
    sizes: ["medium", "small", "large"],
    styles: [
      { id: "card", label: "Glass" },
      { id: "bubble", label: "Bubble" },
    ],
    Component: Fact,
  },
  {
    id: "info.country",
    label: "Country of the day",
    blurb: "A flag and a few facts",
    icon: "🌐",
    category: "info",
    sizes: ["medium", "small", "large"],
    styles: [
      { id: "flag", label: "Flag" },
      { id: "card", label: "Facts" },
    ],
    Component: Country,
  },
  {
    id: "info.holiday",
    label: "Holiday countdown",
    blurb: "Days until the next big day",
    icon: "🎄",
    category: "info",
    sizes: ["small", "medium", "large"],
    styles: [
      { id: "big", label: "Big number" },
      { id: "ring", label: "Ring" },
    ],
    defaults: { name: "", date: "" },
    Component: Holiday,
  },
  {
    id: "info.moon",
    label: "Moon phase",
    blurb: "Tonight's moon and the week ahead",
    icon: "🌙",
    category: "info",
    sizes: ALL,
    Component: Moon,
  },
];
