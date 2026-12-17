/** Shared pieces for library widgets: live time, saved state, weather, history, and a few
 *  small drawing parts (ring, bar, sparkline, settings field). Keep widgets light: no
 *  per-frame work, timers at the slowest rate that still looks right. */
import { useEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";

// —— Time ——

/** The current time, refreshed every `ms` (default each second). */
export function useNow(ms = 1000) {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    const t = window.setInterval(() => setNow(new Date()), ms);
    return () => window.clearInterval(t);
  }, [ms]);
  return now;
}

export const pad2 = (n: number) => String(Math.floor(Math.abs(n))).padStart(2, "0");

/** "1h 05m", "4m 09s", "12s" */
export function fmtDuration(ms: number) {
  const s = Math.max(0, Math.round(ms / 1000));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const sec = s % 60;
  if (h > 0) return `${h}h ${pad2(m)}m`;
  if (m > 0) return `${m}m ${pad2(sec)}s`;
  return `${sec}s`;
}

/** Time in another zone, e.g. timeIn(now, "Asia/Tokyo") → "04:12". */
export function timeIn(now: Date, zone: string, withSeconds = false) {
  try {
    return new Intl.DateTimeFormat([], {
      timeZone: zone,
      hour: "2-digit",
      minute: "2-digit",
      second: withSeconds ? "2-digit" : undefined,
      hourCycle: "h23",
    }).format(now);
  } catch {
    return "--:--";
  }
}

/** Hours and minutes of `now` in `zone`, as numbers (for dials). */
export function partsIn(now: Date, zone?: string) {
  if (!zone) return { h: now.getHours(), m: now.getMinutes(), s: now.getSeconds() };
  try {
    const p = new Intl.DateTimeFormat("en-GB", { timeZone: zone, hour: "numeric", minute: "numeric", second: "numeric", hourCycle: "h23" }).formatToParts(now);
    const get = (t: string) => Number(p.find((x) => x.type === t)?.value ?? 0);
    return { h: get("hour"), m: get("minute"), s: get("second") };
  } catch {
    return { h: now.getHours(), m: now.getMinutes(), s: now.getSeconds() };
  }
}

// —— Saved state ——

/** State kept on this computer for one widget (to-dos, notes, counts…). */
export function useStored<T>(tileId: string, key: string, initial: T) {
  const storageKey = `lib:${tileId}:${key}`;
  const [value, setValue] = useState<T>(() => {
    try {
      const raw = localStorage.getItem(storageKey);
      return raw ? (JSON.parse(raw) as T) : initial;
    } catch {
      return initial;
    }
  });
  const set = (next: T | ((prev: T) => T)) => {
    setValue((prev) => {
      const v = typeof next === "function" ? (next as (p: T) => T)(prev) : next;
      try {
        localStorage.setItem(storageKey, JSON.stringify(v));
      } catch {
        /* full storage: keep it in memory */
      }
      return v;
    });
  };
  return [value, set] as const;
}

/** The last `n` values of something that changes (for sparklines). */
export function useHistory(value: number | null | undefined, n = 40) {
  const ref = useRef<number[]>([]);
  const [list, setList] = useState<number[]>([]);
  useEffect(() => {
    if (value == null || Number.isNaN(value)) return;
    ref.current = [...ref.current, value].slice(-n);
    setList(ref.current);
  }, [value, n]);
  return list;
}

// —— Weather (Open-Meteo: free, no key) ——

export interface Weather {
  place: string;
  temp: number;
  feels: number;
  code: number;
  wind: number;
  humidity: number;
  isDay: boolean;
  hourly: { time: string; temp: number; code: number; rain: number }[];
  daily: { day: string; min: number; max: number; code: number; rain: number; sunrise: string; sunset: string; uv: number }[];
  sample: boolean;
}

const SAMPLE_WEATHER: Weather = {
  place: "Your city",
  temp: 22,
  feels: 21,
  code: 2,
  wind: 12,
  humidity: 48,
  isDay: true,
  hourly: Array.from({ length: 24 }, (_, i) => ({ time: `${pad2((9 + i) % 24)}:00`, temp: 18 + Math.round(5 * Math.sin(i / 4)), code: [0, 1, 2, 3, 61][i % 5], rain: i % 5 === 4 ? 60 : 5 })),
  daily: ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"].map((d, i) => ({ day: d, min: 12 + (i % 3), max: 22 + (i % 4), code: [0, 2, 3, 61, 1, 0, 2][i], rain: [0, 10, 40, 80, 5, 0, 20][i], sunrise: "07:42", sunset: "17:21", uv: 3 + (i % 4) })),
  sample: true,
};

const weatherCache = new Map<string, { at: number; w: Weather }>();

/** Weather for a city name. Without a city (or in the gallery), sample data. */
export function useWeather(city: string | undefined, preview = false) {
  const q = (city ?? "").trim();
  const [w, setW] = useState<Weather>(() => (q && weatherCache.get(q.toLowerCase())?.w) || SAMPLE_WEATHER);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    if (!q || preview) {
      setW(SAMPLE_WEATHER);
      return;
    }
    let alive = true;
    const load = async () => {
      const key = q.toLowerCase();
      const hit = weatherCache.get(key);
      if (hit && Date.now() - hit.at < 15 * 60_000) {
        setW(hit.w);
        return;
      }
      try {
        const geo = await fetch(`https://geocoding-api.open-meteo.com/v1/search?count=1&name=${encodeURIComponent(q)}`).then((r) => r.json());
        const g = geo?.results?.[0];
        if (!g) throw new Error("City not found");
        const url =
          `https://api.open-meteo.com/v1/forecast?latitude=${g.latitude}&longitude=${g.longitude}&timezone=auto` +
          "&current=temperature_2m,apparent_temperature,weather_code,wind_speed_10m,relative_humidity_2m,is_day" +
          "&hourly=temperature_2m,weather_code,precipitation_probability&forecast_hours=24" +
          "&daily=temperature_2m_max,temperature_2m_min,weather_code,precipitation_probability_max,sunrise,sunset,uv_index_max";
        const f = await fetch(url).then((r) => r.json());
        const next: Weather = {
          place: g.name,
          temp: Math.round(f.current.temperature_2m),
          feels: Math.round(f.current.apparent_temperature),
          code: f.current.weather_code,
          wind: Math.round(f.current.wind_speed_10m),
          humidity: Math.round(f.current.relative_humidity_2m),
          isDay: f.current.is_day === 1,
          hourly: (f.hourly.time as string[]).map((t, i) => ({
            time: t.slice(11, 16),
            temp: Math.round(f.hourly.temperature_2m[i]),
            code: f.hourly.weather_code[i],
            rain: f.hourly.precipitation_probability?.[i] ?? 0,
          })),
          daily: (f.daily.time as string[]).map((t, i) => ({
            day: new Date(t).toLocaleDateString([], { weekday: "short" }),
            min: Math.round(f.daily.temperature_2m_min[i]),
            max: Math.round(f.daily.temperature_2m_max[i]),
            code: f.daily.weather_code[i],
            rain: f.daily.precipitation_probability_max?.[i] ?? 0,
            sunrise: String(f.daily.sunrise[i]).slice(11, 16),
            sunset: String(f.daily.sunset[i]).slice(11, 16),
            uv: Math.round(f.daily.uv_index_max?.[i] ?? 0),
          })),
          sample: false,
        };
        weatherCache.set(key, { at: Date.now(), w: next });
        if (alive) {
          setW(next);
          setError(null);
        }
      } catch (e) {
        if (alive) setError(e instanceof Error ? e.message : "Weather unavailable");
      }
    };
    void load();
    const t = window.setInterval(() => void load(), 15 * 60_000);
    return () => {
      alive = false;
      window.clearInterval(t);
    };
  }, [q, preview]);
  return { weather: w, error };
}

/** A WMO weather code as an emoji and words. */
export function weatherLook(code: number, isDay = true): { icon: string; text: string } {
  if (code === 0) return { icon: isDay ? "☀️" : "🌙", text: "Clear" };
  if (code <= 2) return { icon: isDay ? "🌤️" : "☁️", text: "Partly cloudy" };
  if (code === 3) return { icon: "☁️", text: "Cloudy" };
  if (code <= 48) return { icon: "🌫️", text: "Fog" };
  if (code <= 57) return { icon: "🌦️", text: "Drizzle" };
  if (code <= 67) return { icon: "🌧️", text: "Rain" };
  if (code <= 77) return { icon: "🌨️", text: "Snow" };
  if (code <= 82) return { icon: "🌧️", text: "Showers" };
  if (code <= 86) return { icon: "🌨️", text: "Snow showers" };
  return { icon: "⛈️", text: "Thunderstorm" };
}

// —— Formatting ——

export function fmtBytes(b: number | null | undefined) {
  if (b == null) return "—";
  const u = ["B", "KB", "MB", "GB", "TB"];
  let i = 0;
  let v = b;
  while (v >= 1024 && i < u.length - 1) {
    v /= 1024;
    i++;
  }
  return `${v >= 10 || i === 0 ? v.toFixed(0) : v.toFixed(1)} ${u[i]}`;
}

export const clamp01 = (v: number) => Math.min(1, Math.max(0, v));

// —— Drawing parts ——

/** A progress ring (0–1) with optional text in the middle. */
export function Ring({ value, size = 64, stroke = 7, color = "#fff", track = "rgba(255,255,255,0.16)", children }: { value: number; size?: number; stroke?: number; color?: string; track?: string; children?: ReactNode }) {
  const r = (size - stroke) / 2;
  const c = 2 * Math.PI * r;
  return (
    <span className="lw-ring" style={{ width: size, height: size }}>
      <svg width={size} height={size} viewBox={`0 0 ${size} ${size}`}>
        <circle cx={size / 2} cy={size / 2} r={r} fill="none" stroke={track} strokeWidth={stroke} />
        <circle
          cx={size / 2}
          cy={size / 2}
          r={r}
          fill="none"
          stroke={color}
          strokeWidth={stroke}
          strokeLinecap="round"
          strokeDasharray={`${c * clamp01(value)} ${c}`}
          transform={`rotate(-90 ${size / 2} ${size / 2})`}
          style={{ transition: "stroke-dasharray 0.6s ease" }}
        />
      </svg>
      {children != null ? <span className="lw-ring__in">{children}</span> : null}
    </span>
  );
}

/** A thin horizontal bar (0–1). */
export function Bar({ value, color = "#fff", height = 6 }: { value: number; color?: string; height?: number }) {
  return (
    <span className="lw-bar" style={{ height }}>
      <span style={{ width: `${clamp01(value) * 100}%`, background: color }} />
    </span>
  );
}

/** A small line chart of recent values (scaled to `max`, or to the values). */
export function Spark({ values, max, color = "#fff", height = 36, fill = true }: { values: number[]; max?: number; color?: string; height?: number; fill?: boolean }) {
  const w = 100;
  const top = max ?? Math.max(1, ...values);
  const pts = values.map((v, i) => [values.length < 2 ? 0 : (i / (values.length - 1)) * w, height - (clamp01(v / top) * (height - 2) + 1)]);
  const line = pts.map(([x, y], i) => `${i ? "L" : "M"}${x.toFixed(1)} ${y.toFixed(1)}`).join(" ");
  return (
    <svg className="lw-spark" viewBox={`0 0 ${w} ${height}`} preserveAspectRatio="none" style={{ height }}>
      {fill && pts.length > 1 ? <path d={`${line} L${w} ${height} L0 ${height} Z`} fill={color} opacity={0.18} /> : null}
      {pts.length > 1 ? <path d={line} fill="none" stroke={color} strokeWidth={1.6} vectorEffect="non-scaling-stroke" strokeLinejoin="round" /> : null}
    </svg>
  );
}

/** A labelled text field for a widget's settings (shown while editing). */
export function Field({ label, value, placeholder, onChange, type = "text" }: { label: string; value: string; placeholder?: string; onChange: (v: string) => void; type?: string }) {
  return (
    <label className="lw-field" onClick={(e) => e.stopPropagation()} onPointerDown={(e) => e.stopPropagation()}>
      <span>{label}</span>
      <input type={type} value={value} placeholder={placeholder} onChange={(e) => onChange(e.target.value)} />
    </label>
  );
}

/** The standard widget layout: an optional small title row, then the content. */
export function Panel({ title, icon, right, children, className, style }: { title?: string; icon?: string; right?: ReactNode; children: ReactNode; className?: string; style?: CSSProperties }) {
  return (
    <div className={`lw${className ? ` ${className}` : ""}`} style={style}>
      {title ? (
        <div className="lw-head">
          {icon ? <span className="lw-head__icon">{icon}</span> : null}
          <span className="lw-head__title">{title}</span>
          {right != null ? <span className="lw-head__right">{right}</span> : null}
        </div>
      ) : null}
      <div className="lw-body">{children}</div>
    </div>
  );
}

/** Accent colours library widgets share. */
export const TINT = {
  blue: "#5aa9ff",
  green: "#4ade80",
  orange: "#fb923c",
  red: "#f87171",
  purple: "#a78bfa",
  pink: "#f472b6",
  teal: "#2dd4bf",
  yellow: "#facc15",
} as const;
