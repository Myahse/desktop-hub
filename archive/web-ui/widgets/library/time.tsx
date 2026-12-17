import "./time.css";
import { useEffect, useState, type ReactNode, type SyntheticEvent } from "react";
import type { LibProps, LibWidget } from "./types";
import { Field, Panel, clamp01, fmtDuration, pad2, partsIn, timeIn, useStored, useWeather } from "./shared";

// —— Analog clock ——

function AnalogClock({ data, style, options, edit, setOptions }: LibProps) {
  const zone = (options.zone as string) || undefined;
  const { h, m, s } = partsIn(data.clock, zone);
  const hourA = ((h % 12) + m / 60) * 30;
  const minA = (m + s / 60) * 6;
  const secA = s * 6;
  const neon = style === "neon";
  const minimal = style === "minimal";
  const hand = neon ? "#7cf9ff" : "#fff";
  return (
    <Panel className={`lw-analog lw-analog--${style}`}>
      <div className="lw-center">
        <svg viewBox="0 0 100 100" className="lw-analog__face">
          {!minimal ? <circle cx="50" cy="50" r="47" className="lw-analog__rim" /> : null}
          {Array.from({ length: 12 }, (_, i) => {
            const a = (i * 30 * Math.PI) / 180;
            const long = i % 3 === 0;
            if (minimal && !long) return null;
            const r1 = long ? 36 : 39;
            return (
              <line
                key={i}
                x1={50 + Math.sin(a) * r1}
                y1={50 - Math.cos(a) * r1}
                x2={50 + Math.sin(a) * 43}
                y2={50 - Math.cos(a) * 43}
                className="lw-analog__tick"
                strokeWidth={long ? 2.4 : 1.2}
              />
            );
          })}
          <line x1="50" y1="50" x2="50" y2="27" stroke={hand} strokeWidth="3.6" strokeLinecap="round" transform={`rotate(${hourA} 50 50)`} />
          <line x1="50" y1="50" x2="50" y2="16" stroke={hand} strokeWidth="2.4" strokeLinecap="round" transform={`rotate(${minA} 50 50)`} />
          {!minimal ? <line x1="50" y1="56" x2="50" y2="12" stroke={neon ? "#ff4fd8" : "#ff9f0a"} strokeWidth="1.2" strokeLinecap="round" transform={`rotate(${secA} 50 50)`} /> : null}
          <circle cx="50" cy="50" r="2.6" fill={neon ? "#ff4fd8" : "#ff9f0a"} />
        </svg>
      </div>
      {edit ? <Field label="Time zone (optional)" value={(options.zone as string) ?? ""} placeholder="e.g. Asia/Tokyo" onChange={(v) => setOptions({ zone: v })} /> : null}
    </Panel>
  );
}

// —— World clock ——

const DEFAULT_CITIES = "New York=America/New_York, London=Europe/London, Dubai=Asia/Dubai, Tokyo=Asia/Tokyo";

function parseCities(raw: string) {
  return raw
    .split(",")
    .map((p) => p.trim())
    .filter(Boolean)
    .map((p) => {
      const [name, zone] = p.split("=").map((x) => x.trim());
      return { name, zone: zone || name };
    });
}

function WorldClock({ data, style, options, edit, setOptions, size }: LibProps) {
  const cities = parseCities((options.cities as string) || DEFAULT_CITIES);
  const shown = size === "small" ? cities.slice(0, 2) : size === "medium" ? cities.slice(0, 4) : cities.slice(0, 8);
  const localDay = data.clock.getDay();
  return (
    <Panel title="World clock" icon="🌍">
      {style === "analog" ? (
        <div className="lw-world-dials">
          {shown.map((c) => {
            const { h, m } = partsIn(data.clock, c.zone);
            const night = h < 6 || h >= 19;
            return (
              <div key={c.name} className="lw-world-dial">
                <svg viewBox="0 0 40 40" className={night ? "is-night" : ""}>
                  <circle cx="20" cy="20" r="18" />
                  <line x1="20" y1="20" x2="20" y2="10" strokeWidth="2.6" transform={`rotate(${((h % 12) + m / 60) * 30} 20 20)`} />
                  <line x1="20" y1="20" x2="20" y2="6" strokeWidth="1.6" transform={`rotate(${m * 6} 20 20)`} />
                </svg>
                <span className="lw-sub lw-ellipsis">{c.name}</span>
              </div>
            );
          })}
        </div>
      ) : (
        <div className="lw-list">
          {shown.map((c) => {
            const { h } = partsIn(data.clock, c.zone);
            const other = new Date(data.clock.toLocaleString("en-US", { timeZone: c.zone }));
            const dayDiff = other.getDay() - localDay;
            const tag = dayDiff === 0 ? "Today" : dayDiff === 1 || dayDiff === -6 ? "Tomorrow" : "Yesterday";
            return (
              <div key={c.name} className="lw-row">
                <span>{h < 6 || h >= 19 ? "🌙" : "☀️"}</span>
                <span className="lw-grow">
                  <span className="lw-ellipsis" style={{ display: "block", fontWeight: 600 }}>{c.name}</span>
                  <span className="lw-sub">{tag}</span>
                </span>
                <span className="lw-mid">{timeIn(data.clock, c.zone)}</span>
              </div>
            );
          })}
        </div>
      )}
      {edit ? <Field label="Cities (Name=Zone, …)" value={(options.cities as string) ?? DEFAULT_CITIES} onChange={(v) => setOptions({ cities: v })} /> : null}
    </Panel>
  );
}

// —— Small helpers for the time widgets ——

const stop = (e: SyntheticEvent) => e.stopPropagation();

/** Click handlers for a control: never reach the tile, and do nothing while editing. */
function tap(edit: boolean, fn: () => void) {
  return {
    onPointerDown: stop,
    onClick: (e: SyntheticEvent) => {
      e.stopPropagation();
      if (!edit) fn();
    },
  };
}

/** Re-render every `ms` while `active` (for the few widgets that need more than the 1 s clock). */
function useTick(ms: number, active: boolean) {
  const [, setN] = useState(0);
  useEffect(() => {
    if (!active) return;
    const t = window.setInterval(() => setN((n) => n + 1), ms);
    return () => window.clearInterval(t);
  }, [ms, active]);
}

function notify(title: string, body: string) {
  try {
    if ("Notification" in window && Notification.permission === "granted") new Notification(title, { body });
  } catch {
    /* notifications unavailable */
  }
}

/** Ask for notification permission (only from a click, never in the gallery). */
function askNotify(preview: boolean) {
  if (preview) return;
  try {
    if ("Notification" in window && Notification.permission === "default") void Notification.requestPermission();
  } catch {
    /* ignore */
  }
}

/** Settings shown over the widget while editing (scrolls, so it never spills out). */
function Settings({ children }: { children: ReactNode }) {
  return (
    <div className="tw-settings" onPointerDown={stop} onClick={stop}>
      {children}
    </div>
  );
}

/** A small set of chips to pick one value from (settings). */
function Choice({ label, value, options, onChange }: { label: string; value: string; options: { id: string; label: string }[]; onChange: (v: string) => void }) {
  return (
    <div className="lw-field">
      <span>{label}</span>
      <div className="tw-choice">
        {options.map((o) => (
          <button key={o.id} type="button" className={`lw-chip tw-choice__chip${o.id === value ? " is-on" : ""}`} onPointerDown={stop} onClick={(e) => { e.stopPropagation(); onChange(o.id); }}>
            {o.label}
          </button>
        ))}
      </div>
    </div>
  );
}

/** A ring that scales with its box (viewBox based), with content in the middle. */
function Dial({ value, color = "#fff", stroke = 8, children, className }: { value: number; color?: string; stroke?: number; children?: ReactNode; className?: string }) {
  const r = 50 - stroke / 2;
  const c = 2 * Math.PI * r;
  return (
    <div className={`tw-dial${className ? ` ${className}` : ""}`}>
      <svg viewBox="0 0 100 100">
        <circle cx="50" cy="50" r={r} fill="none" stroke="rgba(255,255,255,0.16)" strokeWidth={stroke} />
        <circle
          cx="50"
          cy="50"
          r={r}
          fill="none"
          stroke={color}
          strokeWidth={stroke}
          strokeLinecap="round"
          strokeDasharray={`${c * clamp01(value)} ${c}`}
          transform="rotate(-90 50 50)"
          style={{ transition: "stroke-dasharray 0.6s ease" }}
        />
      </svg>
      {children != null ? <div className="tw-dial__in">{children}</div> : null}
    </div>
  );
}

const ORANGE = "#ff9f0a";
const DAY_MS = 86_400_000;

/** "mm:ss" or "h:mm:ss" */
function clockDur(ms: number) {
  const s = Math.max(0, Math.ceil(ms / 1000));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  return h > 0 ? `${h}:${pad2(m)}:${pad2(s % 60)}` : `${pad2(m)}:${pad2(s % 60)}`;
}

/** "3d 4h", "4h 12m", "12m 05s" */
function longDur(ms: number) {
  const d = Math.floor(Math.max(0, ms) / DAY_MS);
  if (d > 0) return `${d}d ${Math.floor((ms % DAY_MS) / 3_600_000)}h`;
  return fmtDuration(ms);
}

function startOfDay(d: Date) {
  return new Date(d.getFullYear(), d.getMonth(), d.getDate());
}

/** "HH:MM" (or "h:MM" with an am/pm part) for a date in a zone (or local). */
function hm(d: Date, h12: boolean, zone?: string) {
  const { h, m, s } = partsIn(d, zone);
  if (!h12) return { main: `${pad2(h)}:${pad2(m)}`, sec: pad2(s), ampm: "" };
  return { main: `${h % 12 || 12}:${pad2(m)}`, sec: pad2(s), ampm: h < 12 ? "AM" : "PM" };
}

function dayOfYear(d: Date) {
  return Math.round((startOfDay(d).getTime() - new Date(d.getFullYear(), 0, 1).getTime()) / DAY_MS) + 1;
}

function daysInYear(y: number) {
  return (y % 4 === 0 && y % 100 !== 0) || y % 400 === 0 ? 366 : 365;
}

function isoWeek(d: Date) {
  const t = new Date(Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()));
  const day = t.getUTCDay() || 7;
  t.setUTCDate(t.getUTCDate() + 4 - day);
  const y0 = new Date(Date.UTC(t.getUTCFullYear(), 0, 1));
  return Math.ceil(((t.getTime() - y0.getTime()) / DAY_MS + 1) / 7);
}

/** "HH:MM" → minutes since midnight (or null). */
function parseHM(s: string) {
  const m = /^(\d{1,2})[:.h](\d{2})/.exec(s.trim());
  if (!m) return null;
  const h = Number(m[1]);
  const mi = Number(m[2]);
  return h < 24 && mi < 60 ? h * 60 + mi : null;
}

/** "2027-01-01" or "2027-01-01 18:30" → Date (local), or null. */
function parseDate(s: string) {
  const m = /^(\d{4})-(\d{1,2})-(\d{1,2})(?:[ T](\d{1,2}):(\d{2}))?/.exec(s.trim());
  if (!m) return null;
  const d = new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3]), Number(m[4] ?? 0), Number(m[5] ?? 0));
  return Number.isNaN(d.getTime()) ? null : d;
}

const H12_CHOICES = [
  { id: "24", label: "24-hour" },
  { id: "12", label: "12-hour" },
];

// —— Digital clock ——

function DigitalClock({ data, style, options, edit, setOptions }: LibProps) {
  const zone = (options.zone as string) || undefined;
  const h12 = options.hours === "12";
  const t = hm(data.clock, h12, zone);
  const date = data.clock.toLocaleDateString([], { weekday: "long", month: "long", day: "numeric", timeZone: zone });
  const label = (options.label as string) || "";
  return (
    <Panel className={`tw-digital tw-digital--${style}`}>
      {style === "date" ? (
        <div className="tw-digital__split">
          <div className="tw-digital__time">
            {t.main}
            {t.ampm ? <span className="tw-digital__ampm">{t.ampm}</span> : null}
          </div>
          <div className="tw-digital__side">
            <span className="tw-digital__wd">{data.clock.toLocaleDateString([], { weekday: "long", timeZone: zone })}</span>
            <span className="lw-sub lw-ellipsis">{data.clock.toLocaleDateString([], { month: "long", day: "numeric", year: "numeric", timeZone: zone })}</span>
            {label ? <span className="lw-sub lw-ellipsis">{label}</span> : null}
          </div>
        </div>
      ) : (
        <div className="tw-digital__stack">
          <div className="tw-digital__time">
            {t.main}
            {style === "seconds" ? <span className="tw-digital__sec">:{t.sec}</span> : null}
            {t.ampm ? <span className="tw-digital__ampm">{t.ampm}</span> : null}
          </div>
          <div className="lw-sub lw-ellipsis tw-digital__date">{label || date}</div>
        </div>
      )}
      {edit ? (
        <Settings>
          <Choice label="Hours" value={h12 ? "12" : "24"} options={H12_CHOICES} onChange={(v) => setOptions({ hours: v })} />
          <Field label="Time zone (optional)" value={(options.zone as string) ?? ""} placeholder="e.g. Europe/Paris" onChange={(v) => setOptions({ zone: v })} />
          <Field label="Caption (optional)" value={label} placeholder="e.g. Home" onChange={(v) => setOptions({ label: v })} />
        </Settings>
      ) : null}
    </Panel>
  );
}

// —— Flip clock ——

function FlipDigit({ d }: { d: string }) {
  return (
    <span className="tw-flip__card">
      <span key={d} className="tw-flip__digit">
        {d}
      </span>
    </span>
  );
}

function FlipClock({ data, style, options, edit, setOptions }: LibProps) {
  const h12 = options.hours === "12";
  const { h, m, s } = partsIn(data.clock);
  const hh = h12 ? String(h % 12 || 12).padStart(2, "0") : pad2(h);
  const mm = pad2(m);
  const ss = pad2(s);
  return (
    <Panel className={`tw-flip tw-flip--${style}`}>
      <div className="tw-flip__row">
        <span className="tw-flip__group">
          <FlipDigit d={hh[0]} />
          <FlipDigit d={hh[1]} />
        </span>
        <span className="tw-flip__colon">:</span>
        <span className="tw-flip__group">
          <FlipDigit d={mm[0]} />
          <FlipDigit d={mm[1]} />
        </span>
        <span className="tw-flip__group tw-flip__sec">
          <FlipDigit d={ss[0]} />
          <FlipDigit d={ss[1]} />
        </span>
      </div>
      <div className="lw-sub tw-flip__date lw-ellipsis">
        {h12 ? (h < 12 ? "AM · " : "PM · ") : ""}
        {data.clock.toLocaleDateString([], { weekday: "long", month: "short", day: "numeric" })}
      </div>
      {edit ? (
        <Settings>
          <Choice label="Hours" value={h12 ? "12" : "24"} options={H12_CHOICES} onChange={(v) => setOptions({ hours: v })} />
        </Settings>
      ) : null}
    </Panel>
  );
}

// —— Word clock ——

const WORD_GRID = ["ITLISASAMPM", "ACQUARTERDC", "TWENTYFIVEX", "HALFSTENFTO", "PASTERUNINE", "ONESIXTHREE", "FOURFIVETWO", "EIGHTELEVEN", "SEVENTWELVE", "TENSEOCLOCK"];
type WordPos = [row: number, col: number, len: number];
const W: Record<string, WordPos> = {
  IT: [0, 0, 2], IS: [0, 3, 2], A: [1, 0, 1], QUARTER: [1, 2, 7], TWENTY: [2, 0, 6], FIVE_M: [2, 6, 4], HALF: [3, 0, 4], TEN_M: [3, 5, 3], TO: [3, 9, 2], PAST: [4, 0, 4],
  OCLOCK: [9, 5, 6],
};
const HOUR_POS: WordPos[] = [[8, 5, 6], [5, 0, 3], [6, 8, 3], [5, 6, 5], [6, 0, 4], [6, 4, 4], [5, 3, 3], [8, 0, 5], [7, 0, 5], [4, 7, 4], [9, 0, 3], [7, 5, 6]];
const HOUR_NAMES = ["twelve", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven"];
const MIN_WORDS: Record<number, { keys: string[]; text: string }> = {
  0: { keys: ["OCLOCK"], text: "o'clock" },
  5: { keys: ["FIVE_M", "PAST"], text: "five past" },
  10: { keys: ["TEN_M", "PAST"], text: "ten past" },
  15: { keys: ["A", "QUARTER", "PAST"], text: "quarter past" },
  20: { keys: ["TWENTY", "PAST"], text: "twenty past" },
  25: { keys: ["TWENTY", "FIVE_M", "PAST"], text: "twenty-five past" },
  30: { keys: ["HALF", "PAST"], text: "half past" },
  35: { keys: ["TWENTY", "FIVE_M", "TO"], text: "twenty-five to" },
  40: { keys: ["TWENTY", "TO"], text: "twenty to" },
  45: { keys: ["A", "QUARTER", "TO"], text: "quarter to" },
  50: { keys: ["TEN_M", "TO"], text: "ten to" },
  55: { keys: ["FIVE_M", "TO"], text: "five to" },
};

function wordTime(d: Date) {
  let r = Math.round((d.getMinutes() + d.getSeconds() / 60) / 5) * 5;
  let h = d.getHours();
  if (r === 60) {
    r = 0;
    h += 1;
  }
  const hour = (r > 30 ? h + 1 : h) % 12;
  return { r, hour, words: MIN_WORDS[r] };
}

function WordClock({ data, style }: LibProps) {
  const { r, hour, words } = wordTime(data.clock);
  const lit = new Set<string>();
  const mark = ([row, col, len]: WordPos) => {
    for (let i = 0; i < len; i++) lit.add(`${row}:${col + i}`);
  };
  mark(W.IT);
  mark(W.IS);
  words.keys.forEach((k) => mark(W[k]));
  mark(HOUR_POS[hour]);
  const sentence =
    r === 0 ? (
      <>
        It's <b>{HOUR_NAMES[hour]}</b> o'clock
      </>
    ) : (
      <>
        It's {words.text} <b>{HOUR_NAMES[hour]}</b>
      </>
    );
  return (
    <Panel className={`tw-word tw-word--${style}`}>
      {style === "grid" ? (
        <div className="tw-word__grid" aria-label={`It's ${words.text} ${HOUR_NAMES[hour]}`}>
          {WORD_GRID.map((row, ri) =>
            row.split("").map((ch, ci) => (
              <span key={`${ri}:${ci}`} className={lit.has(`${ri}:${ci}`) ? "is-lit" : ""}>
                {ch}
              </span>
            )),
          )}
        </div>
      ) : null}
      <div className="tw-word__sentence">{sentence}</div>
    </Panel>
  );
}

// —— Binary clock ——

function BinaryClock({ data, style }: LibProps) {
  const { h, m, s } = partsIn(data.clock);
  if (style === "rows") {
    const rows: [string, number, string][] = [
      ["H", h, pad2(h)],
      ["M", m, pad2(m)],
      ["S", s, pad2(s)],
    ];
    return (
      <Panel className="tw-binary tw-binary--rows">
        <div className="tw-binary__rows">
          {rows.map(([k, v, txt]) => (
            <div key={k} className="tw-binary__row">
              <span className="tw-binary__k">{k}</span>
              {[32, 16, 8, 4, 2, 1].map((b) => (
                <span key={b} className={`tw-bit${v & b ? " is-on" : ""}`} />
              ))}
              <span className="tw-binary__v">{txt}</span>
            </div>
          ))}
        </div>
      </Panel>
    );
  }
  const digits = [pad2(h), pad2(m), pad2(s)].join("").split("").map(Number);
  const bitsFor = [2, 4, 3, 4, 3, 4];
  return (
    <Panel className="tw-binary tw-binary--bcd">
      <div className="tw-binary__cols">
        {digits.map((d, i) => (
          <div key={i} className={`tw-binary__col${i % 2 === 1 && i < 5 ? " is-gap" : ""}`}>
            {[8, 4, 2, 1].map((b, bi) => (bi < 4 - bitsFor[i] ? <span key={b} className="tw-bit is-blank" /> : <span key={b} className={`tw-bit${d & b ? " is-on" : ""}`} />))}
            <span className="tw-binary__digit">{d}</span>
          </div>
        ))}
      </div>
    </Panel>
  );
}

// —— Timer ——

interface TimerState {
  total: number;
  left: number;
  endAt: number | null;
  done: boolean;
}

const TIMER_PRESETS = [1, 5, 10, 25];

function Timer({ tileId, data, style, edit, preview, options, setOptions }: LibProps) {
  const [st, setSt] = useStored<TimerState>(tileId, "timer", { total: 5 * 60_000, left: 5 * 60_000, endAt: null, done: false });
  const now = data.clock.getTime();
  const running = st.endAt != null && !preview;
  const left = preview ? 14 * 60_000 + 32_000 : running ? Math.max(0, (st.endAt as number) - now) : st.left;
  const total = preview ? 25 * 60_000 : st.total;
  const name = (options.name as string) || "Timer";

  useEffect(() => {
    if (preview || st.endAt == null || now < st.endAt) return;
    setSt((p) => ({ ...p, endAt: null, left: 0, done: true }));
    notify(`${name} done`, `${fmtDuration(st.total)} is up.`);
  }, [now, st.endAt, st.total, preview, name, setSt]);

  const toggle = () => {
    askNotify(preview);
    setSt((p) => {
      if (p.endAt != null) return { ...p, endAt: null, left: Math.max(0, p.endAt - Date.now()) };
      const l = p.left > 0 ? p.left : p.total;
      return { ...p, done: false, left: l, endAt: Date.now() + l };
    });
  };
  const preset = (min: number) => setSt({ total: min * 60_000, left: min * 60_000, endAt: null, done: false });
  const reset = () => setSt((p) => ({ ...p, left: p.total, endAt: null, done: false }));
  const add = () => setSt((p) => (p.endAt != null ? { ...p, total: p.total + 60_000, endAt: p.endAt + 60_000 } : { ...p, total: p.total + 60_000, left: p.left + 60_000, done: false }));
  const frac = total > 0 ? left / total : 0;
  const shownRunning = preview || running;

  const controls = (
    <div className="tw-ctrl">
      <button type="button" className={`lw-btn${shownRunning ? "" : " lw-btn--accent"}`} {...tap(edit || preview, toggle)}>
        {shownRunning ? "Pause" : st.left > 0 && st.left < st.total ? "Resume" : "Start"}
      </button>
      <button type="button" className="lw-btn" {...tap(edit || preview, reset)}>
        Reset
      </button>
      <button type="button" className="lw-btn tw-ctrl__extra" {...tap(edit || preview, add)}>
        +1m
      </button>
    </div>
  );
  const presets = (
    <div className="tw-presets">
      {TIMER_PRESETS.map((p) => (
        <button key={p} type="button" className={`lw-chip tw-chipbtn${total === p * 60_000 ? " is-on" : ""}`} {...tap(edit || preview, () => preset(p))}>
          {p}m
        </button>
      ))}
    </div>
  );
  const status = st.done && !preview ? "Done!" : shownRunning ? `of ${fmtDuration(total)}` : "Paused";

  return (
    <Panel className={`tw-timer tw-timer--${style}${st.done && !preview ? " is-done" : ""}`}>
      {style === "bar" ? (
        <div className="tw-timer__barlay">
          <div className="lw-row">
            <span className="tw-timer__name lw-ellipsis lw-grow">⏱ {name}</span>
            <span className="lw-sub">{status}</span>
          </div>
          <div className="tw-timer__big">{clockDur(left)}</div>
          <span className="tw-bar">
            <span style={{ width: `${clamp01(frac) * 100}%`, background: ORANGE }} />
          </span>
          <div className="lw-row tw-timer__foot">
            {presets}
            {controls}
          </div>
        </div>
      ) : (
        <div className="tw-timer__ringlay">
          <Dial value={frac} color={ORANGE}>
            <span className="tw-dial__big">{clockDur(left)}</span>
          </Dial>
          <div className="tw-timer__side">
            <span className="tw-timer__name lw-ellipsis">{name}</span>
            <span className="lw-sub">{status}</span>
            {presets}
            {controls}
          </div>
        </div>
      )}
      {edit ? (
        <Settings>
          <Field label="Name" value={(options.name as string) ?? ""} placeholder="Timer" onChange={(v) => setOptions({ name: v })} />
          <Field
            label="Length (minutes)"
            type="number"
            value={String(Math.round(st.total / 60_000))}
            onChange={(v) => {
              const n = Math.max(1, Math.min(24 * 60, Number(v) || 1));
              setSt({ total: n * 60_000, left: n * 60_000, endAt: null, done: false });
            }}
          />
        </Settings>
      ) : null}
    </Panel>
  );
}

// —— Stopwatch ——

interface SwState {
  start: number | null;
  acc: number;
  laps: number[];
}

function swFmt(ms: number) {
  const t = Math.max(0, Math.floor(ms / 100));
  const tenth = t % 10;
  const s = Math.floor(t / 10);
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  return `${h > 0 ? `${h}:${pad2(m)}` : pad2(m)}:${pad2(s % 60)}.${tenth}`;
}

function Stopwatch({ tileId, style, edit, preview }: LibProps) {
  const [st, setSt] = useStored<SwState>(tileId, "stopwatch", { start: null, acc: 0, laps: [] });
  const running = st.start != null && !preview;
  useTick(100, running);
  const sample: SwState = { start: null, acc: 754_300, laps: [182_400, 371_900, 560_200] };
  const s = preview ? sample : st;
  const elapsed = s.acc + (s.start != null ? Date.now() - s.start : 0);
  const toggle = () => setSt((p) => (p.start != null ? { ...p, start: null, acc: p.acc + Date.now() - p.start } : { ...p, start: Date.now() }));
  const lapOrReset = () =>
    setSt((p) => {
      if (p.start != null) return { ...p, laps: [...p.laps, p.acc + Date.now() - p.start].slice(-99) };
      return { start: null, acc: 0, laps: [] };
    });
  const laps = s.laps.map((t, i) => ({ n: i + 1, split: t - (i > 0 ? s.laps[i - 1] : 0), total: t })).reverse();
  const splits = laps.map((l) => l.split);
  const best = splits.length > 1 ? Math.min(...splits) : -1;
  const worst = splits.length > 1 ? Math.max(...splits) : -1;
  const isRunning = preview ? true : running;
  return (
    <Panel className={`tw-sw tw-sw--${style}`}>
      <div className="tw-sw__lay">
        <div className="tw-sw__main">
          <div className="tw-sw__time">{swFmt(elapsed)}</div>
          <div className="tw-ctrl">
            <button type="button" className={`lw-btn${isRunning ? " tw-btn--stop" : " tw-btn--go"}`} {...tap(edit || preview, toggle)}>
              {isRunning ? "Stop" : elapsed > 0 ? "Resume" : "Start"}
            </button>
            <button type="button" className="lw-btn" {...tap(edit || preview, lapOrReset)}>
              {isRunning ? "Lap" : "Reset"}
            </button>
          </div>
        </div>
        {style === "laps" ? (
          <div className="tw-sw__laps lw-list">
            {laps.length === 0 ? <span className="lw-sub">Laps show here</span> : null}
            {laps.map((l) => (
              <div key={l.n} className={`tw-sw__lap${l.split === best ? " is-best" : l.split === worst ? " is-worst" : ""}`}>
                <span className="lw-sub">Lap {l.n}</span>
                <span className="lw-grow" />
                <span>{swFmt(l.split)}</span>
              </div>
            ))}
          </div>
        ) : null}
      </div>
    </Panel>
  );
}

// —— Countdown ——

function nextNewYear(now: Date) {
  return new Date(now.getFullYear() + 1, 0, 1);
}

function Countdown({ data, style, options, edit, setOptions, preview }: LibProps) {
  const now = data.clock;
  const set = parseDate((options.date as string) || "");
  const target = preview || !set ? nextNewYear(now) : set;
  const title = preview || !set ? (options.title as string) || "New Year" : (options.title as string) || "Countdown";
  const diff = target.getTime() - now.getTime();
  const past = diff < 0;
  const abs = Math.abs(diff);
  const days = Math.floor(abs / DAY_MS);
  const hrs = Math.floor((abs % DAY_MS) / 3_600_000);
  const mins = Math.floor((abs % 3_600_000) / 60_000);
  const secs = Math.floor((abs % 60_000) / 1000);
  const when = target.toLocaleDateString([], { weekday: "short", month: "short", day: "numeric", year: target.getFullYear() === now.getFullYear() ? undefined : "numeric" });
  return (
    <Panel className={`tw-count tw-count--${style}`}>
      {style === "full" ? (
        <div className="tw-count__full">
          <div className="lw-row">
            <span className="tw-count__title lw-ellipsis lw-grow">🎯 {title}</span>
            <span className="lw-sub lw-ellipsis">{past ? "since " : ""}{when}</span>
          </div>
          <div className="tw-count__boxes">
            {[
              [days, "days"],
              [hrs, "hours"],
              [mins, "min"],
              [secs, "sec"],
            ].map(([v, k]) => (
              <div key={k} className="tw-count__box">
                <span className="tw-count__num">{k === "days" ? v : pad2(v as number)}</span>
                <span className="tw-count__unit">{k}</span>
              </div>
            ))}
          </div>
        </div>
      ) : (
        <div className="tw-count__days">
          <div className="tw-count__big">{days}</div>
          <div className="tw-count__text">
            <span className="tw-count__unit">{days === 1 ? "day" : "days"} {past ? "since" : "until"}</span>
            <span className="tw-count__title lw-ellipsis">{title}</span>
            <span className="lw-sub lw-ellipsis">
              {when} · {pad2(hrs)}:{pad2(mins)}:{pad2(secs)}
            </span>
          </div>
        </div>
      )}
      {!set && !preview && !edit ? <span className="tw-hint">Edit to set your own date</span> : null}
      {edit ? (
        <Settings>
          <Field label="Event" value={(options.title as string) ?? ""} placeholder="e.g. Holidays" onChange={(v) => setOptions({ title: v })} />
          <Field label="Date (YYYY-MM-DD, optional HH:MM)" value={(options.date as string) ?? ""} placeholder="2027-07-14 09:00" onChange={(v) => setOptions({ date: v })} />
        </Settings>
      ) : null}
    </Panel>
  );
}

// —— Alarms ——

const DEFAULT_ALARMS = "07:00 Wake up, 12:30 Lunch, 18:00 Go home";

function parseAlarms(raw: string) {
  return raw
    .split(",")
    .map((p) => p.trim())
    .filter(Boolean)
    .map((p) => {
      const min = parseHM(p);
      const label = p.replace(/^\d{1,2}[:.h]\d{2}\s*/, "").trim() || "Alarm";
      return min == null ? null : { id: `${min}-${label}`, min, label };
    })
    .filter((a): a is { id: string; min: number; label: string } => a != null)
    .sort((a, b) => a.min - b.min);
}

function Alarms({ tileId, data, style, options, edit, setOptions, preview }: LibProps) {
  const alarms = parseAlarms((options.alarms as string) ?? DEFAULT_ALARMS);
  const [off, setOff] = useStored<string[]>(tileId, "off", []);
  const [fired, setFired] = useStored<string>(tileId, "fired", "");
  const h12 = options.hours === "12";
  const now = data.clock;
  const nowMin = now.getHours() * 60 + now.getMinutes();
  const dayKey = now.toDateString();
  const on = alarms.filter((a) => preview || !off.includes(a.id));
  const ringing = !preview ? on.find((a) => a.min === nowMin) : undefined;

  useEffect(() => {
    if (preview || !ringing) return;
    const key = `${dayKey}|${ringing.id}`;
    if (fired === key) return;
    setFired(key);
    notify(`⏰ ${ringing.label}`, `It's ${hm(now, h12).main}${hm(now, h12).ampm ? ` ${hm(now, h12).ampm}` : ""}`);
  }, [ringing, dayKey, fired, setFired, preview, now, h12]);

  const fmt = (min: number) => {
    const d = new Date(2000, 0, 1, Math.floor(min / 60), min % 60);
    const t = hm(d, h12);
    return t.ampm ? `${t.main} ${t.ampm}` : t.main;
  };
  const untilMs = (min: number) => {
    let d = (min - nowMin) * 60_000 - now.getSeconds() * 1000;
    if (d <= 0) d += DAY_MS;
    return d;
  };
  const next = [...on].sort((a, b) => untilMs(a.min) - untilMs(b.min))[0];
  const toggle = (id: string) => {
    askNotify(preview);
    setOff((p) => (p.includes(id) ? p.filter((x) => x !== id) : [...p, id]));
  };

  return (
    <Panel className={`tw-alarm tw-alarm--${style}${ringing ? " is-ringing" : ""}`} title={style === "list" ? "Alarms" : undefined} icon={style === "list" ? "⏰" : undefined} right={style === "list" && next ? `next in ${longDur(untilMs(next.min))}` : undefined}>
      {style === "list" ? (
        <div className="lw-list tw-alarm__list">
          {alarms.length === 0 ? <span className="lw-sub">Edit to add alarms</span> : null}
          {alarms.map((a) => {
            const enabled = preview || !off.includes(a.id);
            return (
              <div key={a.id} className={`lw-row tw-alarm__row${enabled ? "" : " is-off"}`}>
                <span className="tw-alarm__time">{fmt(a.min)}</span>
                <span className="lw-grow lw-ellipsis lw-sub">{a.label}</span>
                <button type="button" className={`tw-switch${enabled ? " is-on" : ""}`} aria-label={enabled ? "Turn off" : "Turn on"} {...tap(edit || preview, () => toggle(a.id))} />
              </div>
            );
          })}
        </div>
      ) : next ? (
        <div className="tw-alarm__next">
          <span className="tw-alarm__bell">{ringing ? "🔔" : "⏰"}</span>
          <div className="lw-grow tw-alarm__info">
            <span className="tw-alarm__big">{fmt(next.min)}</span>
            <span className="tw-alarm__label lw-ellipsis">{ringing ? `${ringing.label} — now!` : next.label}</span>
            <span className="lw-sub lw-ellipsis">
              {ringing ? "Ringing" : `in ${longDur(untilMs(next.min))}`} · {on.length} on
            </span>
          </div>
        </div>
      ) : (
        <div className="lw-center lw-sub">No alarms on</div>
      )}
      {edit ? (
        <Settings>
          <Field label="Alarms (HH:MM label, …)" value={(options.alarms as string) ?? DEFAULT_ALARMS} onChange={(v) => setOptions({ alarms: v })} />
          <Choice label="Hours" value={h12 ? "12" : "24"} options={H12_CHOICES} onChange={(v) => setOptions({ hours: v })} />
        </Settings>
      ) : null}
    </Panel>
  );
}

// —— Pomodoro ——

type Phase = "focus" | "short" | "long";
interface PomoState {
  phase: Phase;
  left: number;
  endAt: number | null;
  done: number;
}

const PHASE_LOOK: Record<Phase, { label: string; color: string; icon: string }> = {
  focus: { label: "Focus", color: "#ff6b5e", icon: "🍅" },
  short: { label: "Short break", color: "#4ade80", icon: "☕" },
  long: { label: "Long break", color: "#5aa9ff", icon: "🌿" },
};

function Pomodoro({ tileId, data, style, options, edit, setOptions, preview }: LibProps) {
  const mins = {
    focus: Math.max(1, Number(options.focus) || 25),
    short: Math.max(1, Number(options.short) || 5),
    long: Math.max(1, Number(options.long) || 15),
  };
  const rounds = Math.max(2, Math.min(8, Number(options.rounds) || 4));
  const len = (p: Phase) => mins[p] * 60_000;
  const [st, setSt] = useStored<PomoState>(tileId, "pomo", { phase: "focus", left: len("focus"), endAt: null, done: 0 });
  const now = data.clock.getTime();
  const s: PomoState = preview ? { phase: "focus", left: 17 * 60_000 + 48_000, endAt: null, done: 2 } : st;
  const running = !preview && s.endAt != null;
  const left = running ? Math.max(0, (s.endAt as number) - now) : s.left;
  const look = PHASE_LOOK[s.phase];

  const advance = (p: PomoState): PomoState => {
    if (p.phase === "focus") {
      const done = p.done + 1;
      const next: Phase = done % rounds === 0 ? "long" : "short";
      return { phase: next, left: len(next), endAt: null, done };
    }
    return { phase: "focus", left: len("focus"), endAt: null, done: p.done };
  };

  useEffect(() => {
    if (preview || st.endAt == null || now < st.endAt) return;
    const next = advance(st);
    setSt(next);
    notify(st.phase === "focus" ? "Focus done 🍅" : "Break over", st.phase === "focus" ? `Time for a ${PHASE_LOOK[next.phase].label.toLowerCase()}.` : "Back to focus.");
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [now, st.endAt, preview]);

  const toggle = () => {
    askNotify(preview);
    setSt((p) => (p.endAt != null ? { ...p, endAt: null, left: Math.max(0, p.endAt - Date.now()) } : { ...p, endAt: Date.now() + (p.left > 0 ? p.left : len(p.phase)) }));
  };
  const skip = () => setSt((p) => advance(p));
  const reset = () => setSt({ phase: "focus", left: len("focus"), endAt: null, done: 0 });
  const inRound = s.done % rounds;
  const dots = (
    <div className="tw-pomo__dots">
      {Array.from({ length: rounds }, (_, i) => (
        <span key={i} className={`tw-pomo__dot${i < inRound || (s.phase === "long" && s.done > 0) ? " is-done" : ""}${i === inRound && s.phase === "focus" ? " is-now" : ""}`} />
      ))}
    </div>
  );
  const ctrl = (
    <div className="tw-ctrl">
      <button type="button" className="lw-btn lw-btn--accent" style={{ background: look.color }} {...tap(edit || preview, toggle)}>
        {running || preview ? "Pause" : "Start"}
      </button>
      <button type="button" className="lw-btn" {...tap(edit || preview, skip)}>
        Skip
      </button>
      <button type="button" className="lw-btn tw-ctrl__extra" {...tap(edit || preview, reset)}>
        Reset
      </button>
    </div>
  );
  return (
    <Panel className={`tw-pomo tw-pomo--${style}`}>
      {style === "ring" ? (
        <div className="tw-timer__ringlay">
          <Dial value={left / len(s.phase)} color={look.color}>
            <span className="tw-dial__big">{clockDur(left)}</span>
          </Dial>
          <div className="tw-timer__side">
            <span className="tw-timer__name lw-ellipsis">
              {look.icon} {look.label}
            </span>
            <span className="lw-sub">{s.done} done today</span>
            {dots}
            {ctrl}
          </div>
        </div>
      ) : (
        <div className="tw-pomo__plain">
          <div className="lw-row">
            <span className="tw-pomo__phase lw-ellipsis lw-grow" style={{ color: look.color }}>
              {look.icon} {look.label}
            </span>
            {dots}
          </div>
          <div className="tw-timer__big">{clockDur(left)}</div>
          {ctrl}
        </div>
      )}
      {edit ? (
        <Settings>
          <Field label="Focus (min)" type="number" value={String(mins.focus)} onChange={(v) => setOptions({ focus: v })} />
          <Field label="Short break (min)" type="number" value={String(mins.short)} onChange={(v) => setOptions({ short: v })} />
          <Field label="Long break (min)" type="number" value={String(mins.long)} onChange={(v) => setOptions({ long: v })} />
          <Field label="Focus rounds before a long break" type="number" value={String(rounds)} onChange={(v) => setOptions({ rounds: v })} />
        </Settings>
      ) : null}
    </Panel>
  );
}

// —— Sunrise & sunset ——

function SunTimes({ data, style, options, edit, setOptions, preview }: LibProps) {
  const city = (options.city as string) || "";
  const { weather, error } = useWeather(city, preview);
  const today = weather.daily[0];
  const tomorrow = weather.daily[1];
  const rise = parseHM(today?.sunrise ?? "") ?? 7 * 60;
  const set = parseHM(today?.sunset ?? "") ?? 19 * 60;
  const nowMin = data.clock.getHours() * 60 + data.clock.getMinutes();
  const t = (nowMin - rise) / Math.max(1, set - rise);
  const day = t >= 0 && t <= 1;
  const dayLen = set - rise;
  const tRise = parseHM(tomorrow?.sunrise ?? "");
  const tSet = parseHM(tomorrow?.sunset ?? "");
  const delta = tRise != null && tSet != null ? tSet - tRise - dayLen : null;
  const nextEvent = nowMin < rise ? { k: "Sunrise", at: rise } : nowMin < set ? { k: "Sunset", at: set } : { k: "Sunrise", at: (tRise ?? rise) + 24 * 60 };
  const inMin = nextEvent.at - nowMin;
  const fmtLen = (m: number) => `${Math.floor(m / 60)}h ${pad2(m % 60)}m`;
  const place = weather.sample ? (city ? city : "Set a city") : weather.place;
  const px = 100 - 90 * Math.cos(Math.PI * clamp01(t));
  const py = 64 - 54 * Math.sin(Math.PI * clamp01(t));
  return (
    <Panel className={`tw-sun tw-sun--${style}`} title={place} icon={day ? "☀️" : "🌙"} right={`${nextEvent.k} in ${fmtLen(Math.max(0, inMin))}`}>
      {style === "arc" ? (
        <div className="tw-sun__arclay">
          <svg className="tw-sun__arc" viewBox="0 0 200 74" preserveAspectRatio="xMidYMax meet">
            <line x1="0" y1="64" x2="200" y2="64" stroke="rgba(255,255,255,0.25)" strokeWidth="1" />
            <path d="M10 64 A90 54 0 0 1 190 64" fill="none" stroke="rgba(255,255,255,0.35)" strokeWidth="1.5" strokeDasharray="3 4" />
            {day ? (
              <>
                <path d={`M10 64 A90 54 0 0 1 ${px.toFixed(1)} ${py.toFixed(1)}`} fill="none" stroke="#ffcc4d" strokeWidth="2.4" strokeLinecap="round" />
                <circle cx={px} cy={py} r="7" fill="#ffd25a" style={{ filter: "drop-shadow(0 0 5px #ffb703)" }} />
              </>
            ) : null}
          </svg>
          <div className="tw-sun__ends">
            <span>
              <span className="lw-sub">Sunrise</span> {today?.sunrise}
            </span>
            <span className="tw-sun__len lw-sub">{fmtLen(dayLen)} of light</span>
            <span>
              <span className="lw-sub">Sunset</span> {today?.sunset}
            </span>
          </div>
        </div>
      ) : (
        <div className="tw-sun__list">
          <div className="tw-sun__item">
            <span className="tw-sun__ico">🌅</span>
            <span className="tw-sun__val">{today?.sunrise}</span>
            <span className="lw-sub">Sunrise</span>
          </div>
          <div className="tw-sun__item">
            <span className="tw-sun__ico">🌇</span>
            <span className="tw-sun__val">{today?.sunset}</span>
            <span className="lw-sub">Sunset</span>
          </div>
          <div className="tw-sun__item">
            <span className="tw-sun__ico">⏳</span>
            <span className="tw-sun__val">{fmtLen(dayLen)}</span>
            <span className="lw-sub">{delta == null ? "Daylight" : `${delta >= 0 ? "+" : "−"}${Math.abs(delta)}m tomorrow`}</span>
          </div>
        </div>
      )}
      {error && !edit ? <span className="tw-hint">{error}</span> : null}
      {edit ? (
        <Settings>
          <Field label="City" value={city} placeholder="e.g. Lisbon" onChange={(v) => setOptions({ city: v })} />
        </Settings>
      ) : null}
    </Panel>
  );
}

// —— Moon phase ——

const SYNODIC = 29.530588853;
const NEW_MOON_REF = Date.UTC(2000, 0, 6, 18, 14);
const MOON_NAMES = ["New moon", "Waxing crescent", "First quarter", "Waxing gibbous", "Full moon", "Waning gibbous", "Last quarter", "Waning crescent"];

function moonPhase(d: Date) {
  const days = (d.getTime() - NEW_MOON_REF) / DAY_MS;
  const p = (((days / SYNODIC) % 1) + 1) % 1;
  return { p, illum: (1 - Math.cos(2 * Math.PI * p)) / 2, name: MOON_NAMES[Math.floor(p * 8 + 0.5) % 8], age: p * SYNODIC };
}

function MoonDisc({ p }: { p: number }) {
  const r = 46;
  const rx = Math.abs(Math.cos(2 * Math.PI * p)) * r;
  const waxing = p < 0.5;
  const outer = waxing ? 1 : 0;
  const inner = waxing ? (p < 0.25 ? 0 : 1) : p < 0.75 ? 0 : 1;
  const lit = `M50 ${50 - r} A${r} ${r} 0 0 ${outer} 50 ${50 + r} A${rx.toFixed(2)} ${r} 0 0 ${inner} 50 ${50 - r} Z`;
  return (
    <svg className="tw-moon__disc" viewBox="0 0 100 100">
      <defs>
        <radialGradient id="tw-moon-lit" cx="40%" cy="38%" r="70%">
          <stop offset="0" stopColor="#fffdf2" />
          <stop offset="1" stopColor="#d9d4c2" />
        </radialGradient>
      </defs>
      <circle cx="50" cy="50" r={r} fill="rgba(30,32,44,0.75)" stroke="rgba(255,255,255,0.14)" />
      <path d={lit} fill="url(#tw-moon-lit)" />
      <circle cx="36" cy="38" r="6" fill="rgba(0,0,0,0.07)" />
      <circle cx="60" cy="62" r="9" fill="rgba(0,0,0,0.06)" />
      <circle cx="62" cy="34" r="4" fill="rgba(0,0,0,0.06)" />
    </svg>
  );
}

function MoonPhase({ data, style }: LibProps) {
  const now = data.clock;
  const m = moonPhase(now);
  const until = (target: number) => (((target - m.p) % 1) + 1) % 1 * SYNODIC * DAY_MS;
  const at = (ms: number) => new Date(now.getTime() + ms).toLocaleDateString([], { weekday: "short", month: "short", day: "numeric" });
  const events = [
    { k: "New moon", ms: until(0) || SYNODIC * DAY_MS },
    { k: "First quarter", ms: until(0.25) },
    { k: "Full moon", ms: until(0.5) },
    { k: "Last quarter", ms: until(0.75) },
  ].sort((a, b) => a.ms - b.ms);
  return (
    <Panel className={`tw-moon tw-moon--${style}`}>
      <div className="tw-moon__lay">
        <MoonDisc p={m.p} />
        {style === "next" ? (
          <div className="tw-moon__info lw-list">
            {events.map((e) => (
              <div key={e.k} className="lw-row tw-moon__ev">
                <span className="lw-grow lw-ellipsis">{e.k}</span>
                <span className="lw-sub">{at(e.ms)}</span>
              </div>
            ))}
          </div>
        ) : (
          <div className="tw-moon__info">
            <span className="tw-moon__name">{m.name}</span>
            <span className="tw-moon__pct">{Math.round(m.illum * 100)}% lit</span>
            <span className="lw-sub lw-ellipsis">Day {Math.floor(m.age) + 1} of {Math.round(SYNODIC)}</span>
            <span className="lw-sub lw-ellipsis tw-moon__extra">Full moon {at(until(0.5))}</span>
          </div>
        )}
      </div>
    </Panel>
  );
}

// —— Day / week / month / year progress ——

function progressOf(now: Date) {
  const t = now.getTime();
  const d0 = startOfDay(now).getTime();
  const wd = (now.getDay() + 6) % 7;
  const w0 = d0 - wd * DAY_MS;
  const m0 = new Date(now.getFullYear(), now.getMonth(), 1).getTime();
  const m1 = new Date(now.getFullYear(), now.getMonth() + 1, 1).getTime();
  const y0 = new Date(now.getFullYear(), 0, 1).getTime();
  const y1 = new Date(now.getFullYear() + 1, 0, 1).getTime();
  return [
    { k: "Day", v: (t - d0) / DAY_MS, color: "#ffd25a", left: d0 + DAY_MS - t },
    { k: "Week", v: (t - w0) / (7 * DAY_MS), color: "#4ade80", left: w0 + 7 * DAY_MS - t },
    { k: "Month", v: (t - m0) / (m1 - m0), color: "#5aa9ff", left: m1 - t },
    { k: "Year", v: (t - y0) / (y1 - y0), color: "#f472b6", left: y1 - t },
  ];
}

function Progress({ data, style }: LibProps) {
  const now = data.clock;
  const rows = progressOf(now);
  if (style === "year") {
    const y = rows[3];
    const doy = dayOfYear(now);
    const total = daysInYear(now.getFullYear());
    return (
      <Panel className="tw-prog tw-prog--year">
        <div className="tw-prog__year">
          <div className="lw-row">
            <span className="tw-prog__yr lw-grow">{now.getFullYear()}</span>
            <span className="tw-prog__pct">{(y.v * 100).toFixed(1)}%</span>
          </div>
          <span className="tw-bar tw-bar--thick">
            <span style={{ width: `${y.v * 100}%`, background: "linear-gradient(90deg,#a78bfa,#f472b6)" }} />
          </span>
          <span className="lw-sub lw-ellipsis">
            Day {doy} of {total} · {total - doy} days left
          </span>
        </div>
      </Panel>
    );
  }
  if (style === "rings") {
    return (
      <Panel className="tw-prog tw-prog--rings">
        <div className="tw-prog__rings">
          {rows.map((r) => (
            <div key={r.k} className="tw-prog__ring">
              <Dial value={r.v} color={r.color} stroke={10}>
                <span className="tw-prog__ringpct">{Math.floor(r.v * 100)}%</span>
              </Dial>
              <span className="lw-sub">{r.k}</span>
            </div>
          ))}
        </div>
      </Panel>
    );
  }
  return (
    <Panel className="tw-prog tw-prog--bars">
      <div className="tw-prog__bars">
        {rows.map((r) => (
          <div key={r.k} className="tw-prog__row">
            <span className="tw-prog__k">{r.k}</span>
            <span className="tw-bar">
              <span style={{ width: `${r.v * 100}%`, background: r.color }} />
            </span>
            <span className="tw-prog__v">{Math.floor(r.v * 100)}%</span>
            <span className="tw-prog__left lw-sub">{longDur(r.left)} left</span>
          </div>
        ))}
      </div>
    </Panel>
  );
}

// —— Calendar: week strip / month ——

function Calendar({ data, style }: LibProps) {
  const now = data.clock;
  const today = startOfDay(now);
  const wd = (now.getDay() + 6) % 7;
  const monday = new Date(today.getFullYear(), today.getMonth(), today.getDate() - wd);
  const event = data.event;
  if (style === "month") {
    const first = new Date(now.getFullYear(), now.getMonth(), 1);
    const lead = (first.getDay() + 6) % 7;
    const count = new Date(now.getFullYear(), now.getMonth() + 1, 0).getDate();
    const cells = [...Array.from({ length: lead }, () => 0), ...Array.from({ length: count }, (_, i) => i + 1)];
    const weeks = Math.ceil(cells.length / 7);
    return (
      <Panel className="tw-cal tw-cal--month">
        <div className="tw-cal__monthlay">
          <div className="tw-cal__today">
            <span className="tw-cal__wd">{now.toLocaleDateString([], { weekday: "long" })}</span>
            <span className="tw-cal__num">{now.getDate()}</span>
            <span className="lw-sub lw-ellipsis">{now.toLocaleDateString([], { month: "long", year: "numeric" })}</span>
          </div>
          <div className="tw-cal__grid" style={{ gridTemplateRows: `repeat(${weeks + 1}, 1fr)` }}>
            {["M", "T", "W", "T", "F", "S", "S"].map((d, i) => (
              <span key={`h${i}`} className="tw-cal__head">
                {d}
              </span>
            ))}
            {cells.map((d, i) => (
              <span key={i} className={`tw-cal__cell${d === now.getDate() ? " is-today" : ""}${i % 7 >= 5 ? " is-wkend" : ""}`}>
                {d || ""}
              </span>
            ))}
          </div>
        </div>
      </Panel>
    );
  }
  return (
    <Panel className="tw-cal tw-cal--week" title={now.toLocaleDateString([], { month: "long", year: "numeric" })} right={`Week ${isoWeek(now)}`}>
      <div className="tw-cal__strip">
        {Array.from({ length: 7 }, (_, i) => {
          const d = new Date(monday.getFullYear(), monday.getMonth(), monday.getDate() + i);
          const isToday = d.getTime() === today.getTime();
          return (
            <div key={i} className={`tw-cal__day${isToday ? " is-today" : ""}${d < today ? " is-past" : ""}${i >= 5 ? " is-wkend" : ""}`}>
              <span className="tw-cal__dname">{d.toLocaleDateString([], { weekday: "short" }).slice(0, 3)}</span>
              <span className="tw-cal__dnum">{d.getDate()}</span>
            </div>
          );
        })}
      </div>
      {event ? (
        <div className="tw-cal__event lw-ellipsis">
          <span className="tw-cal__evdot" /> {event.title} <span className="lw-sub">· {new Date(event.occurs_on).toLocaleDateString([], { weekday: "short", day: "numeric", month: "short" })}</span>
        </div>
      ) : null}
    </Panel>
  );
}

// —— Time-zone converter ——

const DEFAULT_CONVERT = "Here=local, London=Europe/London, New York=America/New_York, Tokyo=Asia/Tokyo";

function Converter({ tileId, data, options, edit, setOptions, preview, size }: LibProps) {
  const zones = parseCities((options.zones as string) || DEFAULT_CONVERT);
  const [offset, setOffset] = useStored<number>(tileId, "offset", 0);
  const off = preview ? 3 : offset;
  const h12 = options.hours === "12";
  const at = new Date(data.clock.getTime() + off * 30 * 60_000);
  const shown = size === "small" ? zones.slice(0, 3) : zones.slice(0, 8);
  const localDay = startOfDay(at).getTime();
  const dayTag = (zone?: string) => {
    if (!zone) return "";
    try {
      const o = new Date(at.toLocaleString("en-US", { timeZone: zone }));
      const diff = Math.round((startOfDay(o).getTime() - localDay) / DAY_MS);
      return diff === 0 ? "" : diff > 0 ? "+1 day" : "−1 day";
    } catch {
      return "";
    }
  };
  const shift = off === 0 ? "Now" : `${off > 0 ? "+" : "−"}${Math.floor(Math.abs(off) / 2)}${Math.abs(off) % 2 ? ":30" : "h"}`;
  return (
    <Panel
      className="tw-conv"
      title="Time converter"
      icon="🔁"
      right={
        <span className="tw-conv__ctrl">
          <button type="button" className="tw-mini" aria-label="Earlier" {...tap(edit || preview, () => setOffset((p) => Math.max(-48, p - 1)))}>
            −
          </button>
          <button type="button" className={`tw-mini tw-mini--wide${off === 0 ? " is-on" : ""}`} {...tap(edit || preview, () => setOffset(0))}>
            {shift}
          </button>
          <button type="button" className="tw-mini" aria-label="Later" {...tap(edit || preview, () => setOffset((p) => Math.min(48, p + 1)))}>
            +
          </button>
        </span>
      }
    >
      <div className="lw-list tw-conv__list">
        {shown.map((z) => {
          const zone = z.zone.toLowerCase() === "local" ? undefined : z.zone;
          const { h } = partsIn(at, zone);
          const t = hm(at, h12, zone);
          const tag = dayTag(zone);
          return (
            <div key={z.name} className="lw-row tw-conv__row">
              <span className="tw-conv__dot" style={{ background: h >= 9 && h < 18 ? "#4ade80" : h >= 7 && h < 22 ? "#facc15" : "rgba(255,255,255,0.3)" }} />
              <span className="lw-grow lw-ellipsis">{z.name}</span>
              {tag ? <span className="lw-sub">{tag}</span> : null}
              <span className="tw-conv__t">
                {t.main}
                {t.ampm ? <small> {t.ampm}</small> : null}
              </span>
            </div>
          );
        })}
      </div>
      {edit ? (
        <Settings>
          <Field label="Zones (Name=Zone, …; local = this PC)" value={(options.zones as string) ?? DEFAULT_CONVERT} onChange={(v) => setOptions({ zones: v })} />
          <Choice label="Hours" value={h12 ? "12" : "24"} options={H12_CHOICES} onChange={(v) => setOptions({ hours: v })} />
        </Settings>
      ) : null}
    </Panel>
  );
}

// —— Until the weekend ——

function Weekend({ data, style, options, edit, setOptions }: LibProps) {
  const now = data.clock;
  const endMin = parseHM((options.end as string) || "") ?? 17 * 60;
  const startMin = parseHM((options.start as string) || "") ?? 9 * 60;
  const wd = (now.getDay() + 6) % 7;
  const monday = new Date(now.getFullYear(), now.getMonth(), now.getDate() - wd);
  const friEnd = new Date(monday.getFullYear(), monday.getMonth(), monday.getDate() + 4, Math.floor(endMin / 60), endMin % 60);
  const nextMon = new Date(monday.getFullYear(), monday.getMonth(), monday.getDate() + 7, Math.floor(startMin / 60), startMin % 60);
  const weekend = now >= friEnd;
  const target = weekend ? nextMon : friEnd;
  const left = target.getTime() - now.getTime();
  const dayFrac = (i: number) => {
    const s = new Date(monday.getFullYear(), monday.getMonth(), monday.getDate() + i, Math.floor(startMin / 60), startMin % 60).getTime();
    const e = new Date(monday.getFullYear(), monday.getMonth(), monday.getDate() + i, Math.floor(endMin / 60), endMin % 60).getTime();
    return clamp01((now.getTime() - s) / Math.max(1, e - s));
  };
  const headline = weekend ? "It's the weekend 🎉" : wd === 4 ? "It's Friday!" : "Until the weekend";
  return (
    <Panel className={`tw-wkend tw-wkend--${style}${weekend ? " is-weekend" : ""}`}>
      {style === "dots" ? (
        <div className="tw-wkend__dotslay">
          <div className="lw-row">
            <span className="tw-wkend__head lw-grow lw-ellipsis">{headline}</span>
            <span className="tw-wkend__left">{longDur(left)}</span>
          </div>
          <div className="tw-wkend__days">
            {["Mon", "Tue", "Wed", "Thu", "Fri"].map((d, i) => (
              <div key={d} className="tw-wkend__day">
                <span className="tw-bar tw-bar--thick">
                  <span style={{ width: `${(weekend ? 1 : dayFrac(i)) * 100}%`, background: weekend ? "#4ade80" : "#5aa9ff" }} />
                </span>
                <span className="lw-sub">{d}</span>
              </div>
            ))}
          </div>
          <span className="lw-sub lw-ellipsis">{weekend ? "Back to work" : "Weekend starts"} {target.toLocaleDateString([], { weekday: "short" })} {hm(target, false).main}</span>
        </div>
      ) : (
        <div className="tw-wkend__count">
          <span className="tw-wkend__emoji">{weekend ? "🏖️" : wd === 4 ? "🥳" : "💼"}</span>
          <div className="lw-grow tw-wkend__text">
            <span className="tw-wkend__big">{longDur(left)}</span>
            <span className="tw-wkend__head lw-ellipsis">{weekend ? "of weekend left" : wd === 4 ? "to go — it's Friday!" : "until the weekend"}</span>
          </div>
        </div>
      )}
      {edit ? (
        <Settings>
          <Field label="Work starts (HH:MM)" value={(options.start as string) ?? ""} placeholder="09:00" onChange={(v) => setOptions({ start: v })} />
          <Field label="Friday ends (HH:MM)" value={(options.end as string) ?? ""} placeholder="17:00" onChange={(v) => setOptions({ end: v })} />
        </Settings>
      ) : null}
    </Panel>
  );
}

// —— Birthday / age ——

function Birthday({ data, style, options, edit, setOptions, preview }: LibProps) {
  const now = data.clock;
  const saved = parseDate((options.birthday as string) || "");
  const born = preview || !saved ? new Date(1995, 5, 15) : saved;
  const name = (options.name as string) || (preview || !saved ? "You" : "");
  const years = (now.getTime() - born.getTime()) / (365.2425 * DAY_MS);
  let next = new Date(now.getFullYear(), born.getMonth(), born.getDate());
  if (next < startOfDay(now)) next = new Date(now.getFullYear() + 1, born.getMonth(), born.getDate());
  const days = Math.round((next.getTime() - startOfDay(now).getTime()) / DAY_MS);
  const turning = next.getFullYear() - born.getFullYear();
  const prev = new Date(next.getFullYear() - 1, born.getMonth(), born.getDate());
  const frac = (now.getTime() - prev.getTime()) / (next.getTime() - prev.getTime());
  const isToday = days === 0;
  const unset = !saved && !preview;
  return (
    <Panel className={`tw-bday tw-bday--${style}${isToday ? " is-today" : ""}`}>
      {style === "age" ? (
        <div className="tw-bday__age">
          <span className="lw-sub lw-ellipsis">{name ? `${name} ${name === "You" ? "are" : "is"}` : "Age"}</span>
          <span className="tw-bday__years">
            {Math.floor(years)}
            <span className="tw-bday__dec">{(years % 1).toFixed(7).slice(1)}</span>
          </span>
          <span className="lw-sub lw-ellipsis">years old{isToday ? " — happy birthday! 🎉" : ""}</span>
        </div>
      ) : (
        <div className="tw-bday__next">
          <Dial value={frac} color="#f472b6">
            <span className="tw-bday__icon">{isToday ? "🎉" : "🎂"}</span>
          </Dial>
          <div className="lw-grow tw-bday__text">
            <span className="tw-bday__big">{isToday ? "Today!" : `${days} ${days === 1 ? "day" : "days"}`}</span>
            <span className="lw-ellipsis">
              {name || "Birthday"} {name === "You" ? "turn" : "turns"} {turning}
            </span>
            <span className="lw-sub lw-ellipsis">{next.toLocaleDateString([], { weekday: "long", month: "long", day: "numeric" })}</span>
          </div>
        </div>
      )}
      {unset && !edit ? <span className="tw-hint">Edit to set a birthday</span> : null}
      {edit ? (
        <Settings>
          <Field label="Name" value={(options.name as string) ?? ""} placeholder="e.g. Sam" onChange={(v) => setOptions({ name: v })} />
          <Field label="Birthday (YYYY-MM-DD)" value={(options.birthday as string) ?? ""} placeholder="1995-06-15" onChange={(v) => setOptions({ birthday: v })} />
        </Settings>
      ) : null}
    </Panel>
  );
}

// —— Day of the year ——

function DayOfYear({ data, style }: LibProps) {
  const now = data.clock;
  const y = now.getFullYear();
  const doy = dayOfYear(now);
  const total = daysInYear(y);
  if (style === "dots") {
    const lead = (new Date(y, 0, 1).getDay() + 6) % 7;
    const cols = Math.ceil((lead + total) / 7);
    return (
      <Panel className="tw-doy tw-doy--dots" title={`${y} · day ${doy}`} right={`${total - doy} left`}>
        <svg className="tw-doy__dots" viewBox={`0 0 ${cols * 10} 70`} preserveAspectRatio="xMidYMid meet">
          {Array.from({ length: total }, (_, i) => {
            const k = i + lead;
            const c = Math.floor(k / 7);
            const r = k % 7;
            const d = i + 1;
            return <circle key={i} cx={c * 10 + 5} cy={r * 10 + 5} r={d === doy ? 4.2 : 3.4} fill={d === doy ? ORANGE : d < doy ? "rgba(255,255,255,0.88)" : "rgba(255,255,255,0.18)"} />;
          })}
        </svg>
      </Panel>
    );
  }
  return (
    <Panel className="tw-doy tw-doy--number">
      <div className="tw-doy__lay">
        <div className="lw-row tw-doy__top">
          <span className="tw-doy__big">{doy}</span>
          <span className="tw-doy__of">
            <span>day of {y}</span>
            <span className="lw-sub">
              Week {isoWeek(now)} · {Math.round((doy / total) * 100)}%
            </span>
          </span>
        </div>
        <span className="tw-bar">
          <span style={{ width: `${(doy / total) * 100}%`, background: ORANGE }} />
        </span>
        <span className="lw-sub lw-ellipsis">{total - doy} days until {y + 1}</span>
      </div>
    </Panel>
  );
}

/** Time widgets. */
export const WIDGETS: LibWidget[] = [
  {
    id: "time.analog",
    label: "Analog clock",
    blurb: "A clock face with hands",
    icon: "🕰️",
    category: "time",
    sizes: ["small", "medium", "large"],
    styles: [
      { id: "classic", label: "Classic" },
      { id: "minimal", label: "Minimal" },
      { id: "neon", label: "Neon" },
    ],
    Component: AnalogClock,
  },
  {
    id: "time.world",
    label: "World clock",
    blurb: "The time in cities around the world",
    icon: "🌍",
    category: "time",
    sizes: ["medium", "small", "large"],
    styles: [
      { id: "list", label: "List" },
      { id: "analog", label: "Dials" },
    ],
    Component: WorldClock,
  },
  {
    id: "time.digital",
    label: "Digital clock",
    blurb: "Big, clean digits with the date",
    icon: "🕐",
    category: "time",
    sizes: ["small", "medium", "large", "xlarge"],
    styles: [
      { id: "big", label: "Big" },
      { id: "seconds", label: "Seconds" },
      { id: "date", label: "With date" },
    ],
    Component: DigitalClock,
  },
  {
    id: "time.flip",
    label: "Flip clock",
    blurb: "Retro flip cards that turn each minute",
    icon: "🎴",
    category: "time",
    sizes: ["small", "medium", "large", "xlarge"],
    styles: [
      { id: "dark", label: "Dark" },
      { id: "glass", label: "Glass" },
    ],
    Component: FlipClock,
  },
  {
    id: "time.words",
    label: "Word clock",
    blurb: "Tells the time in words",
    icon: "🔤",
    category: "time",
    sizes: ["medium", "small", "large", "xlarge"],
    styles: [
      { id: "sentence", label: "Sentence" },
      { id: "grid", label: "Letter grid" },
    ],
    Component: WordClock,
  },
  {
    id: "time.binary",
    label: "Binary clock",
    blurb: "The time in lit-up bits",
    icon: "💡",
    category: "time",
    sizes: ["small", "medium", "large"],
    styles: [
      { id: "bcd", label: "Columns" },
      { id: "rows", label: "Rows" },
    ],
    Component: BinaryClock,
  },
  {
    id: "time.timer",
    label: "Timer",
    blurb: "Count down with presets and an alert",
    icon: "⏲️",
    category: "time",
    sizes: ["medium", "small", "large", "xlarge"],
    styles: [
      { id: "ring", label: "Ring" },
      { id: "bar", label: "Bar" },
    ],
    Component: Timer,
  },
  {
    id: "time.stopwatch",
    label: "Stopwatch",
    blurb: "Time anything, with laps",
    icon: "⏱️",
    category: "time",
    sizes: ["medium", "small", "large", "xlarge"],
    styles: [
      { id: "laps", label: "Laps" },
      { id: "simple", label: "Simple" },
    ],
    Component: Stopwatch,
  },
  {
    id: "time.countdown",
    label: "Countdown",
    blurb: "Days left until a date that matters",
    icon: "🎯",
    category: "time",
    sizes: ["medium", "small", "large", "xlarge"],
    styles: [
      { id: "days", label: "Days" },
      { id: "full", label: "Full" },
    ],
    Component: Countdown,
  },
  {
    id: "time.alarms",
    label: "Alarms",
    blurb: "Your alarms and the next one up",
    icon: "⏰",
    category: "time",
    sizes: ["medium", "small", "large", "xlarge"],
    styles: [
      { id: "next", label: "Next alarm" },
      { id: "list", label: "List" },
    ],
    defaults: { alarms: DEFAULT_ALARMS },
    Component: Alarms,
  },
  {
    id: "time.pomodoro",
    label: "Pomodoro",
    blurb: "Focus sprints with breaks in between",
    icon: "🍅",
    category: "time",
    sizes: ["medium", "small", "large", "xlarge"],
    styles: [
      { id: "ring", label: "Ring" },
      { id: "plain", label: "Plain" },
    ],
    Component: Pomodoro,
  },
  {
    id: "time.sun",
    label: "Sunrise & sunset",
    blurb: "Daylight today where you are",
    icon: "🌅",
    category: "time",
    sizes: ["medium", "small", "large", "xlarge"],
    styles: [
      { id: "arc", label: "Sun arc" },
      { id: "list", label: "Times" },
    ],
    Component: SunTimes,
  },
  {
    id: "time.moon",
    label: "Moon phase",
    blurb: "Tonight's moon and the next phases",
    icon: "🌙",
    category: "time",
    sizes: ["small", "medium", "large"],
    styles: [
      { id: "phase", label: "Phase" },
      { id: "next", label: "Upcoming" },
    ],
    Component: MoonPhase,
  },
  {
    id: "time.progress",
    label: "Time progress",
    blurb: "How much of the day, week, month and year is gone",
    icon: "📊",
    category: "time",
    sizes: ["medium", "small", "large", "xlarge"],
    styles: [
      { id: "bars", label: "Bars" },
      { id: "rings", label: "Rings" },
      { id: "year", label: "Year" },
    ],
    Component: Progress,
  },
  {
    id: "time.calendar",
    label: "Calendar",
    blurb: "This week or this month at a glance",
    icon: "📅",
    category: "time",
    sizes: ["medium", "small", "large", "xlarge"],
    styles: [
      { id: "week", label: "Week" },
      { id: "month", label: "Month" },
    ],
    Component: Calendar,
  },
  {
    id: "time.converter",
    label: "Time converter",
    blurb: "Slide the time across zones to plan calls",
    icon: "🔁",
    category: "time",
    sizes: ["medium", "large", "small", "xlarge"],
    Component: Converter,
  },
  {
    id: "time.weekend",
    label: "Until the weekend",
    blurb: "How long until Friday evening",
    icon: "🏖️",
    category: "time",
    sizes: ["small", "medium", "large"],
    styles: [
      { id: "count", label: "Countdown" },
      { id: "dots", label: "Work week" },
    ],
    Component: Weekend,
  },
  {
    id: "time.birthday",
    label: "Birthday",
    blurb: "Your age ticking up, or days to the party",
    icon: "🎂",
    category: "time",
    sizes: ["small", "medium", "large"],
    styles: [
      { id: "next", label: "Next birthday" },
      { id: "age", label: "Live age" },
    ],
    Component: Birthday,
  },
  {
    id: "time.dayofyear",
    label: "Day of the year",
    blurb: "Which day of the year it is",
    icon: "🗓️",
    category: "time",
    sizes: ["small", "medium", "large", "xlarge"],
    styles: [
      { id: "number", label: "Number" },
      { id: "dots", label: "Dots" },
    ],
    Component: DayOfYear,
  },
];
