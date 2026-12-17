import "./system.css";
import { useEffect, useRef, useState, type ReactNode, type SyntheticEvent } from "react";
import { api } from "@/lib/api";
import type { NetworkStatus, SystemStats } from "@/lib/types";
import type { LibProps, LibWidget } from "./types";
import { TINT, clamp01, fmtBytes, fmtDuration } from "./shared";

// —— Data ——

const GB = 1024 ** 3;

/** What the gallery shows when there are no live numbers yet. */
const SAMPLE: SystemStats = {
  cpu_pct: 23,
  ram_used: 11.2 * GB,
  ram_total: 16 * GB,
  gpu_name: "NVIDIA GeForce RTX 4070",
  gpu_pct: 18,
  vram_used: 3.1 * GB,
  vram_total: 12 * GB,
  disk_label: "C:",
  disk_used: 412 * GB,
  disk_total: 1000 * GB,
  battery_pct: 76,
  battery_secs_left: 3 * 3600 + 12 * 60,
  battery_charging: false,
  gpu_temp_c: 52,
};

interface Stats {
  live: boolean;
  cpu: number | null;
  ram: number | null;
  ramUsed: number | null;
  ramTotal: number | null;
  gpu: number | null;
  gpuName: string | null;
  vram: number | null;
  vramUsed: number | null;
  vramTotal: number | null;
  temp: number | null;
  disk: number | null;
  diskUsed: number | null;
  diskTotal: number | null;
  diskLabel: string | null;
  battery: number | null;
  batterySecs: number | null;
  charging: boolean | null;
}

const ratio = (a: number | null | undefined, b: number | null | undefined) => (a != null && b ? clamp01(a / b) : null);

function readStats(data: LibProps["data"], preview: boolean): Stats {
  const s = data.stats ?? (preview ? SAMPLE : null);
  if (!s) {
    return { live: false, cpu: null, ram: null, ramUsed: null, ramTotal: null, gpu: null, gpuName: null, vram: null, vramUsed: null, vramTotal: null, temp: null, disk: null, diskUsed: null, diskTotal: null, diskLabel: null, battery: null, batterySecs: null, charging: null };
  }
  return {
    live: data.stats != null,
    cpu: s.cpu_pct != null ? clamp01(s.cpu_pct / 100) : null,
    ram: ratio(s.ram_used, s.ram_total),
    ramUsed: s.ram_used,
    ramTotal: s.ram_total,
    gpu: s.gpu_pct != null ? clamp01(s.gpu_pct / 100) : null,
    gpuName: s.gpu_name,
    vram: ratio(s.vram_used, s.vram_total),
    vramUsed: s.vram_used,
    vramTotal: s.vram_total,
    temp: s.gpu_temp_c,
    disk: ratio(s.disk_used, s.disk_total),
    diskUsed: s.disk_used,
    diskTotal: s.disk_total,
    diskLabel: s.disk_label,
    battery: s.battery_pct != null ? clamp01(s.battery_pct / 100) : null,
    batterySecs: s.battery_secs_left,
    charging: s.battery_charging,
  };
}

/** A gentle made-up series for gallery previews. */
function sampleSeries(base: number, seed: number, n = 40) {
  return Array.from({ length: n }, (_, i) => clamp01(base + 0.12 * Math.sin(i / 3 + seed) + 0.06 * Math.sin(i * 1.7 + seed * 2)));
}

/** The last `n` values, sampled once every `ms` (live stats are smoothed every frame, so they
 *  are read on a slow timer instead of on every change). */
function useSeries(value: number | null, preview: boolean, seed: number, n = 40, ms = 1000) {
  const latest = useRef(value);
  latest.current = value;
  const [list, setList] = useState<number[]>(() => (preview ? sampleSeries(value ?? 0.3, seed, n) : []));
  useEffect(() => {
    if (preview) return;
    const t = window.setInterval(() => {
      const v = latest.current;
      if (v == null || Number.isNaN(v)) return;
      setList((prev) => [...prev, v].slice(-n));
    }, ms);
    return () => window.clearInterval(t);
  }, [preview, n, ms]);
  return list;
}

/** Poll something from the backend every `ms` (never in the gallery). */
function usePoll<T>(load: () => Promise<T>, ms: number, enabled: boolean) {
  const [value, setValue] = useState<T | null>(null);
  const loadRef = useRef(load);
  loadRef.current = load;
  useEffect(() => {
    if (!enabled) return;
    let alive = true;
    const run = () =>
      loadRef
        .current()
        .then((v) => {
          if (alive) setValue(v);
        })
        .catch(() => {
          /* keep the last value */
        });
    void run();
    const t = window.setInterval(run, ms);
    return () => {
      alive = false;
      window.clearInterval(t);
    };
  }, [ms, enabled]);
  return [value, setValue] as const;
}

// —— Helpers ——

const pct = (v: number | null | undefined) => (v == null ? "—" : `${Math.round(v * 100)}`);

/** Green when calm, then yellow, orange and red as load climbs. */
function loadTint(v: number | null | undefined, calm: string = TINT.green) {
  if (v == null) return "rgba(255,255,255,0.5)";
  if (v < 0.6) return calm;
  if (v < 0.8) return TINT.yellow;
  if (v < 0.92) return TINT.orange;
  return TINT.red;
}

function tempTint(c: number | null | undefined) {
  if (c == null) return "rgba(255,255,255,0.5)";
  if (c < 60) return TINT.teal;
  if (c < 75) return TINT.yellow;
  if (c < 85) return TINT.orange;
  return TINT.red;
}

const stop = (e: SyntheticEvent) => e.stopPropagation();

function seriesStats(values: number[]) {
  if (!values.length) return { min: null, avg: null, max: null };
  const sum = values.reduce((a, b) => a + b, 0);
  return { min: Math.min(...values), avg: sum / values.length, max: Math.max(...values) };
}

function pickStyle(style: string, styles: string[]) {
  return styles.includes(style) ? style : styles[0];
}

// —— Drawing parts (all SVG with viewBoxes, so they scale with the widget) ——

/** A ring that fills the space it is given, with text drawn inside. */
function Dial({ value, color, text, label, thick = 9 }: { value: number | null; color: string; text: string; label?: string; thick?: number }) {
  const r = 50 - thick / 2 - 1;
  return (
    <svg className="sy-dial" viewBox="0 0 100 100" role="img" aria-label={label ? `${label} ${text}` : text}>
      <circle cx="50" cy="50" r={r} fill="none" stroke="rgba(255,255,255,0.14)" strokeWidth={thick} />
      <circle
        cx="50"
        cy="50"
        r={r}
        fill="none"
        stroke={color}
        strokeWidth={thick}
        strokeLinecap="round"
        pathLength={100}
        strokeDasharray={`${clamp01(value ?? 0) * 100} 100`}
        transform="rotate(-90 50 50)"
        className="sy-arc"
        opacity={value == null ? 0 : 1}
      />
      <text x="50" y={label ? 52 : 57} textAnchor="middle" className="sy-dial__value">
        {text}
      </text>
      {label ? (
        <text x="50" y="69" textAnchor="middle" className="sy-dial__label">
          {label}
        </text>
      ) : null}
    </svg>
  );
}

/** An area chart for one or more series (0–1), filling its box. */
function Area({ series, grid = true }: { series: { values: number[]; color: string }[]; grid?: boolean }) {
  const W = 100;
  const H = 50;
  return (
    <svg className="sy-area" viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" aria-hidden>
      {grid
        ? [0.25, 0.5, 0.75].map((g) => <line key={g} x1="0" x2={W} y1={H * g} y2={H * g} className="sy-area__grid" vectorEffect="non-scaling-stroke" />)
        : null}
      {series.map((s, k) => {
        const n = s.values.length;
        if (n < 2) return null;
        const pts = s.values.map((v, i) => [(i / (n - 1)) * W, H - clamp01(v) * (H - 2) - 1]);
        const line = pts.map(([x, y], i) => `${i ? "L" : "M"}${x.toFixed(2)} ${y.toFixed(2)}`).join(" ");
        return (
          <g key={k}>
            <path d={`${line} L${W} ${H} L0 ${H} Z`} fill={s.color} opacity={series.length > 1 ? 0.12 : 0.22} />
            <path d={line} fill="none" stroke={s.color} strokeWidth={1.8} strokeLinejoin="round" strokeLinecap="round" vectorEffect="non-scaling-stroke" />
          </g>
        );
      })}
    </svg>
  );
}

/** Vertical columns of recent values. */
function Columns({ values, color }: { values: number[]; color: (v: number) => string }) {
  const n = Math.max(values.length, 1);
  const w = 100 / n;
  return (
    <svg className="sy-area" viewBox="0 0 100 50" preserveAspectRatio="none" aria-hidden>
      {values.map((v, i) => {
        const h = Math.max(1.5, clamp01(v) * 48);
        return <rect key={i} x={i * w + w * 0.15} width={w * 0.7} y={50 - h} height={h} rx={0.8} fill={color(v)} opacity={0.4 + 0.6 * ((i + 1) / n)} />;
      })}
    </svg>
  );
}

/** A thick rounded meter. */
function Meter({ value, color }: { value: number | null; color: string }) {
  return (
    <span className="sy-meter">
      <span style={{ width: `${clamp01(value ?? 0) * 100}%`, background: color }} />
    </span>
  );
}

function Head({ icon, title, right }: { icon: string; title: string; right?: ReactNode }) {
  return (
    <div className="sy-head">
      <span className="sy-head__icon">{icon}</span>
      <span className="sy-head__title">{title}</span>
      {right != null ? <span className="sy-head__right">{right}</span> : null}
    </div>
  );
}

function Empty({ icon, text }: { icon: string; text: string }) {
  return (
    <div className="sy-empty">
      <span className="sy-empty__icon">{icon}</span>
      <span>{text}</span>
    </div>
  );
}

// —— One metric, many looks (CPU, memory, GPU) ——

interface Metric {
  title: string;
  icon: string;
  value: number | null;
  color: string;
  detail: string;
  series: number[];
  /** Extra facts for bigger sizes. */
  facts?: { label: string; value: string }[];
}

function MetricView({ m, look, size }: { m: Metric; look: string; size: LibProps["size"] }) {
  const { min, avg, max } = seriesStats(m.series);
  const facts = m.facts ?? [
    { label: "Low", value: min == null ? "—" : `${pct(min)}%` },
    { label: "Average", value: avg == null ? "—" : `${pct(avg)}%` },
    { label: "Peak", value: max == null ? "—" : `${pct(max)}%` },
  ];
  const wide = size !== "small";
  const tall = size === "large" || size === "xlarge";

  if (look === "graph") {
    return (
      <div className={`sy sy-graph sy--${size}`}>
        <Head icon={m.icon} title={m.title} right={<b style={{ color: m.color }}>{pct(m.value)}%</b>} />
        <div className="sy-fill">
          <Area series={[{ values: m.series, color: m.color }]} />
        </div>
        <div className="sy-foot">
          <span className="lw-ellipsis">{m.detail}</span>
          {wide && max != null ? <span className="sy-foot__right">Peak {pct(max)}%</span> : null}
        </div>
      </div>
    );
  }

  if (look === "number" || look === "bar") {
    return (
      <div className={`sy sy-number sy--${size}`}>
        <Head icon={m.icon} title={m.title} />
        <div className="sy-number__value">
          {pct(m.value)}
          <small>%</small>
        </div>
        <div className="sy-number__detail lw-ellipsis">{m.detail}</div>
        {tall ? (
          <div className="sy-fill">
            <Area series={[{ values: m.series, color: m.color }]} />
          </div>
        ) : null}
        <Meter value={m.value} color={m.color} />
        {wide ? (
          <div className="sy-facts">
            {facts.map((f) => (
              <span key={f.label}>
                <i>{f.label}</i>
                <b className="lw-ellipsis">{f.value}</b>
              </span>
            ))}
          </div>
        ) : null}
      </div>
    );
  }

  // Ring
  if (!wide) {
    return (
      <div className="sy sy-ring sy--small">
        <div className="sy-fill sy-fill--center">
          <Dial value={m.value} color={m.color} text={`${pct(m.value)}%`} label={m.title} />
        </div>
      </div>
    );
  }
  return (
    <div className={`sy sy-ring sy--${size}`}>
      {tall ? <Head icon={m.icon} title={m.title} /> : null}
      <div className={tall ? "sy-ring__tall" : "sy-ring__wide"}>
        <div className="sy-ring__dial">
          <Dial value={m.value} color={m.color} text={`${pct(m.value)}%`} label={tall ? undefined : m.title} />
        </div>
        <div className="sy-ring__info">
          {!tall ? <div className="sy-ring__title lw-ellipsis">{m.icon} {m.title}</div> : null}
          <div className="sy-ring__detail lw-ellipsis">{m.detail}</div>
          <div className="sy-ring__spark">
            <Area series={[{ values: m.series, color: m.color }]} grid={false} />
          </div>
          {tall ? (
            <div className="sy-facts">
              {facts.map((f) => (
                <span key={f.label}>
                  <i>{f.label}</i>
                  <b className="lw-ellipsis">{f.value}</b>
                </span>
              ))}
            </div>
          ) : null}
        </div>
      </div>
    </div>
  );
}

// —— CPU ——

function CpuWidget({ data, preview, style, size }: LibProps) {
  const s = readStats(data, preview);
  const series = useSeries(s.cpu, preview, 1);
  if (s.cpu == null && !preview && !data.stats) return <Waiting icon="🧠" title="Processor" />;
  return (
    <MetricView
      look={pickStyle(style, ["ring", "graph", "number"])}
      size={size}
      m={{ title: "CPU", icon: "🧠", value: s.cpu, color: loadTint(s.cpu, TINT.blue), detail: cpuWords(s.cpu), series }}
    />
  );
}

function cpuWords(v: number | null) {
  if (v == null) return "Waiting for data";
  if (v < 0.25) return "Mostly idle";
  if (v < 0.6) return "Working steadily";
  if (v < 0.85) return "Busy";
  return "Under heavy load";
}

function Waiting({ icon, title }: { icon: string; title: string }) {
  return (
    <div className="sy">
      <Head icon={icon} title={title} />
      <Empty icon="⏳" text="Reading your PC…" />
    </div>
  );
}

// —— Memory ——

function RamWidget({ data, preview, style, size }: LibProps) {
  const s = readStats(data, preview);
  const series = useSeries(s.ram, preview, 2);
  if (s.ram == null && !data.stats && !preview) return <Waiting icon="🧩" title="Memory" />;
  const free = s.ramTotal != null && s.ramUsed != null ? s.ramTotal - s.ramUsed : null;
  return (
    <MetricView
      look={pickStyle(style, ["ring", "bar", "graph"])}
      size={size}
      m={{
        title: "Memory",
        icon: "🧩",
        value: s.ram,
        color: loadTint(s.ram, TINT.purple),
        detail: `${fmtBytes(s.ramUsed)} of ${fmtBytes(s.ramTotal)}`,
        series,
        facts: [
          { label: "Used", value: fmtBytes(s.ramUsed) },
          { label: "Free", value: fmtBytes(free) },
          { label: "Total", value: fmtBytes(s.ramTotal) },
        ],
      }}
    />
  );
}

// —— GPU ——

function shortGpu(name: string | null) {
  if (!name) return "Graphics";
  return name.replace(/\b(NVIDIA|AMD|Intel\(R\)|Intel|Corporation|\(TM\)|\(R\))\b/gi, "").replace(/\s+/g, " ").trim() || name;
}

function GpuWidget({ data, preview, style, size }: LibProps) {
  const s = readStats(data, preview);
  const series = useSeries(s.gpu, preview, 3);
  const vramSeries = useSeries(s.vram, preview, 4);
  const look = pickStyle(style, ["dual", "ring", "graph"]);
  if (!data.stats && !preview) return <Waiting icon="🎮" title="Graphics" />;
  if (s.gpu == null && s.vram == null) {
    return (
      <div className="sy">
        <Head icon="🎮" title="Graphics" />
        <Empty icon="🎮" text="No graphics card readings" />
      </div>
    );
  }
  const name = shortGpu(s.gpuName);
  if (look === "dual") {
    const tall = size === "large" || size === "xlarge";
    return (
      <div className={`sy sy-dual sy--${size}`}>
        <Head icon="🎮" title={size === "small" ? "GPU" : name} />
        <div className="sy-dual__rows">
          <div className="sy-dual__row">
            <div className="sy-dual__label">
              <span>Load</span>
              <b style={{ color: loadTint(s.gpu, TINT.green) }}>{pct(s.gpu)}%</b>
            </div>
            <Meter value={s.gpu} color={loadTint(s.gpu, TINT.green)} />
          </div>
          <div className="sy-dual__row">
            <div className="sy-dual__label">
              <span>VRAM</span>
              <b style={{ color: TINT.pink }}>{size === "small" ? `${pct(s.vram)}%` : `${fmtBytes(s.vramUsed)} / ${fmtBytes(s.vramTotal)}`}</b>
            </div>
            <Meter value={s.vram} color={TINT.pink} />
          </div>
          {s.temp != null && size !== "small" ? (
            <div className="sy-dual__row">
              <div className="sy-dual__label">
                <span>Temperature</span>
                <b style={{ color: tempTint(s.temp) }}>{Math.round(s.temp)}°C</b>
              </div>
              <Meter value={clamp01((s.temp - 20) / 80)} color={tempTint(s.temp)} />
            </div>
          ) : null}
        </div>
        {tall ? (
          <div className="sy-fill">
            <Area
              series={[
                { values: series, color: TINT.green },
                { values: vramSeries, color: TINT.pink },
              ]}
            />
          </div>
        ) : null}
      </div>
    );
  }
  return (
    <MetricView
      look={look}
      size={size}
      m={{
        title: "GPU",
        icon: "🎮",
        value: s.gpu,
        color: loadTint(s.gpu, TINT.green),
        detail: size === "small" ? `VRAM ${pct(s.vram)}%` : `${name} · VRAM ${fmtBytes(s.vramUsed)}`,
        series,
        facts: [
          { label: "VRAM", value: fmtBytes(s.vramUsed) },
          { label: "Of", value: fmtBytes(s.vramTotal) },
          { label: "Temp", value: s.temp != null ? `${Math.round(s.temp)}°` : "—" },
        ],
      }}
    />
  );
}

// —— GPU temperature ——

function TempWidget({ data, preview, style, size, edit, options, setOptions }: LibProps) {
  const s = readStats(data, preview);
  const series = useSeries(s.temp != null ? clamp01((s.temp - 20) / 80) : null, preview, 5);
  const f = options.unit === "F";
  const shown = s.temp == null ? null : f ? s.temp * 1.8 + 32 : s.temp;
  const text = shown == null ? "—" : `${Math.round(shown)}°`;
  const frac = s.temp == null ? null : clamp01((s.temp - 20) / 80);
  const color = tempTint(s.temp);
  const words = s.temp == null ? "No reading" : s.temp < 60 ? "Cool" : s.temp < 75 ? "Warm" : s.temp < 85 ? "Hot" : "Very hot";
  const look = pickStyle(style, ["gauge", "thermo"]);
  const unitToggle = edit ? (
    <div className="sy-seg" onPointerDown={stop} onClick={stop}>
      {(["C", "F"] as const).map((u) => (
        <button key={u} type="button" className={(options.unit ?? "C") === u ? "is-on" : ""} onClick={() => setOptions({ unit: u })}>
          °{u}
        </button>
      ))}
    </div>
  ) : null;
  if (!data.stats && !preview) return <Waiting icon="🌡️" title="GPU temperature" />;
  if (s.temp == null) {
    return (
      <div className="sy">
        <Head icon="🌡️" title="GPU temperature" />
        <Empty icon="🌡️" text="No temperature sensor" />
      </div>
    );
  }
  if (look === "thermo") {
    return (
      <div className={`sy sy-thermo sy--${size}`}>
        <Head icon="🌡️" title={size === "small" ? "GPU temp" : "GPU temperature"} right={unitToggle} />
        <div className="sy-thermo__main">
          <svg className="sy-thermo__bulb" viewBox="0 0 30 100" aria-hidden>
            <rect x="9" y="4" width="12" height="74" rx="6" fill="rgba(255,255,255,0.14)" />
            <rect x="11.5" y={6 + 70 * (1 - (frac ?? 0))} width="7" height={70 * (frac ?? 0) + 6} rx="3.5" fill={color} className="sy-arc" />
            <circle cx="15" cy="84" r="11" fill={color} />
          </svg>
          <div className="sy-thermo__text">
            <div className="sy-number__value">{text}</div>
            <div className="sy-number__detail" style={{ color }}>
              {words}
            </div>
            {size !== "small" ? (
              <div className="sy-thermo__spark">
                <Area series={[{ values: series, color }]} grid={false} />
              </div>
            ) : null}
          </div>
        </div>
      </div>
    );
  }
  // Gauge: a half dial from 20°C to 100°C.
  const needle = -90 + 180 * (frac ?? 0);
  return (
    <div className={`sy sy-gauge sy--${size}`}>
      {size !== "small" || edit ? <Head icon="🌡️" title="GPU temperature" right={unitToggle} /> : null}
      <div className="sy-fill sy-fill--center">
        <svg className="sy-gauge__svg" viewBox="0 0 100 66" role="img" aria-label={`GPU ${text}`}>
          <defs>
            <linearGradient id="sy-temp-grad" x1="0" x2="1" y1="0" y2="0">
              <stop offset="0" stopColor={TINT.teal} />
              <stop offset="0.5" stopColor={TINT.yellow} />
              <stop offset="0.8" stopColor={TINT.orange} />
              <stop offset="1" stopColor={TINT.red} />
            </linearGradient>
          </defs>
          <path d="M12 56 A38 38 0 0 1 88 56" fill="none" stroke="url(#sy-temp-grad)" strokeWidth="7" strokeLinecap="round" opacity="0.9" />
          <g transform={`rotate(${needle} 50 56)`} className="sy-needle">
            <line x1="50" y1="56" x2="50" y2="26" stroke="#fff" strokeWidth="2.2" strokeLinecap="round" />
          </g>
          <circle cx="50" cy="56" r="4" fill="#fff" />
          <text x="50" y="45" textAnchor="middle" className="sy-gauge__value">
            {text}
          </text>
          <text x="12" y="65.5" textAnchor="middle" className="sy-gauge__tick">
            {f ? "68" : "20"}
          </text>
          <text x="88" y="65.5" textAnchor="middle" className="sy-gauge__tick">
            {f ? "212" : "100"}
          </text>
        </svg>
      </div>
      <div className="sy-foot sy-foot--center">
        <span style={{ color }}>{words}</span>
        {size !== "small" && s.gpuName ? <span className="lw-ellipsis"> · {shortGpu(s.gpuName)}</span> : null}
      </div>
    </div>
  );
}

// —— Storage ——

function DiskWidget({ data, preview, style, size }: LibProps) {
  const s = readStats(data, preview);
  const look = pickStyle(style, ["bar", "ring"]);
  if (!data.stats && !preview) return <Waiting icon="💽" title="Storage" />;
  if (s.disk == null) {
    return (
      <div className="sy">
        <Head icon="💽" title="Storage" />
        <Empty icon="💽" text="No disk readings" />
      </div>
    );
  }
  const free = s.diskTotal != null && s.diskUsed != null ? s.diskTotal - s.diskUsed : null;
  const color = s.disk > 0.9 ? TINT.red : s.disk > 0.75 ? TINT.orange : TINT.blue;
  const name = s.diskLabel ? `Disk ${s.diskLabel}` : "Disk";
  if (look === "ring") {
    if (size === "small") {
      return (
        <div className="sy sy-ring sy--small">
          <div className="sy-fill sy-fill--center">
            <Dial value={s.disk} color={color} text={fmtBytes(free)} label="free" />
          </div>
          <div className="sy-foot sy-foot--center lw-ellipsis">{name}</div>
        </div>
      );
    }
    return (
      <div className={`sy sy-ring sy--${size}`}>
        <div className="sy-ring__wide">
          <div className="sy-ring__dial">
            <Dial value={s.disk} color={color} text={`${pct(s.disk)}%`} label="used" />
          </div>
          <div className="sy-ring__info">
            <div className="sy-ring__title lw-ellipsis">💽 {name}</div>
            <div className="sy-number__value sy-number__value--mid">{fmtBytes(free)}</div>
            <div className="sy-ring__detail lw-ellipsis">free of {fmtBytes(s.diskTotal)}</div>
          </div>
        </div>
      </div>
    );
  }
  return (
    <div className={`sy sy-disk sy--${size}`}>
      <Head icon="💽" title={name} right={size === "small" ? undefined : `${pct(s.disk)}% used`} />
      <div className="sy-number__value sy-number__value--mid">{fmtBytes(free)}</div>
      <div className="sy-number__detail lw-ellipsis">free of {fmtBytes(s.diskTotal)}</div>
      <div className="sy-spacer" />
      <div className="sy-stack">
        <span style={{ width: `${s.disk * 100}%`, background: color }} />
      </div>
      {size !== "small" ? (
        <div className="sy-legend">
          <span>
            <i style={{ background: color }} />
            Used {fmtBytes(s.diskUsed)}
          </span>
          <span>
            <i style={{ background: "rgba(255,255,255,0.25)" }} />
            Free {fmtBytes(free)}
          </span>
        </div>
      ) : null}
    </div>
  );
}

// —— Battery ——

function batteryWords(s: Stats) {
  if (s.battery == null) return "";
  if (s.charging) return s.battery >= 0.995 ? "Fully charged" : "Charging";
  if (s.batterySecs != null && s.batterySecs > 0) return `${fmtDuration(s.batterySecs * 1000)} left`;
  return "On battery";
}

function BatteryGlyph({ value, charging, color }: { value: number; charging: boolean; color: string }) {
  return (
    <svg className="sy-batt" viewBox="0 0 64 30" aria-hidden>
      <rect x="1.5" y="1.5" width="55" height="27" rx="7" fill="none" stroke="rgba(255,255,255,0.55)" strokeWidth="2.4" />
      <rect x="59" y="10" width="4" height="10" rx="2" fill="rgba(255,255,255,0.55)" />
      <rect x="5" y="5" width={Math.max(3, 48 * clamp01(value))} height="20" rx="4" fill={color} className="sy-arc" />
      {charging ? <path d="M31 4 L22 17 H29 L26 26 L36 12 H29 Z" fill="#fff" stroke="rgba(0,0,0,0.35)" strokeWidth="0.8" /> : null}
    </svg>
  );
}

function BatteryWidget({ data, preview, style, size }: LibProps) {
  const s = readStats(data, preview);
  const look = pickStyle(style, ["ios", "ring", "bar"]);
  if (!data.stats && !preview) return <Waiting icon="🔋" title="Battery" />;
  if (s.battery == null) {
    return (
      <div className="sy">
        <Head icon="🔌" title="Power" />
        <Empty icon="🔌" text="Plugged in · no battery" />
      </div>
    );
  }
  const charging = Boolean(s.charging);
  const color = charging ? TINT.green : s.battery < 0.2 ? TINT.red : s.battery < 0.4 ? TINT.yellow : TINT.green;
  const words = batteryWords(s);
  if (look === "ring") {
    return (
      <div className={`sy sy-ring sy--${size}`}>
        {size === "small" ? (
          <div className="sy-fill sy-fill--center">
            <Dial value={s.battery} color={color} text={`${pct(s.battery)}%`} label={charging ? "⚡ charging" : "battery"} />
          </div>
        ) : (
          <div className="sy-ring__wide">
            <div className="sy-ring__dial">
              <Dial value={s.battery} color={color} text={`${pct(s.battery)}%`} label={charging ? "⚡" : "🔋"} />
            </div>
            <div className="sy-ring__info">
              <div className="sy-ring__title lw-ellipsis">🔋 Battery</div>
              <div className="sy-number__value sy-number__value--mid">{pct(s.battery)}%</div>
              <div className="sy-ring__detail lw-ellipsis">{words}</div>
            </div>
          </div>
        )}
      </div>
    );
  }
  if (look === "bar") {
    return (
      <div className={`sy sy-battbar sy--${size}`}>
        <Head icon="🔋" title="Battery" right={size === "small" ? undefined : charging ? "⚡ Charging" : undefined} />
        <div className="sy-battbar__main">
          <BatteryGlyph value={s.battery} charging={charging} color={color} />
          <div className="sy-number__value">
            {pct(s.battery)}
            <small>%</small>
          </div>
        </div>
        <div className="sy-number__detail lw-ellipsis">{words}</div>
      </div>
    );
  }
  // iOS "Batteries": a ring around the device, the percent under it.
  return (
    <div className={`sy sy-ios sy--${size}`}>
      <div className="sy-ios__cell">
        <div className="sy-ios__ring">
          <svg viewBox="0 0 100 100" className="sy-dial" aria-hidden>
            <circle cx="50" cy="50" r="43" fill="rgba(255,255,255,0.08)" stroke="rgba(255,255,255,0.14)" strokeWidth="8" />
            <circle cx="50" cy="50" r="43" fill="none" stroke={color} strokeWidth="8" strokeLinecap="round" pathLength={100} strokeDasharray={`${s.battery * 100} 100`} transform="rotate(-90 50 50)" className="sy-arc" />
            <text x="50" y="62" textAnchor="middle" className="sy-ios__glyph">
              💻
            </text>
            {charging ? (
              <text x="80" y="24" textAnchor="middle" className="sy-ios__bolt">
                ⚡
              </text>
            ) : null}
          </svg>
        </div>
        <div className="sy-ios__pct">{pct(s.battery)}%</div>
      </div>
      {size !== "small" ? (
        <div className="sy-ios__side">
          <div className="sy-ring__title">This PC</div>
          <div className="sy-ring__detail lw-ellipsis">{words}</div>
          <BatteryGlyph value={s.battery} charging={charging} color={color} />
        </div>
      ) : null}
    </div>
  );
}

// —— Overview (everything at a glance) ——

function OverviewWidget({ data, preview, style, size }: LibProps) {
  const s = readStats(data, preview);
  const look = pickStyle(style, ["rings", "list"]);
  if (!data.stats && !preview) return <Waiting icon="🖥️" title="System" />;
  const items = [
    { key: "cpu", label: "CPU", icon: "🧠", value: s.cpu, color: loadTint(s.cpu, TINT.blue), detail: cpuWords(s.cpu) },
    { key: "ram", label: "Memory", icon: "🧩", value: s.ram, color: loadTint(s.ram, TINT.purple), detail: `${fmtBytes(s.ramUsed)} / ${fmtBytes(s.ramTotal)}` },
    { key: "gpu", label: "GPU", icon: "🎮", value: s.gpu, color: loadTint(s.gpu, TINT.green), detail: s.temp != null ? `${Math.round(s.temp)}°C` : shortGpu(s.gpuName) },
    { key: "disk", label: "Disk", icon: "💽", value: s.disk, color: s.disk != null && s.disk > 0.9 ? TINT.red : TINT.teal, detail: `${fmtBytes(s.diskTotal != null && s.diskUsed != null ? s.diskTotal - s.diskUsed : null)} free` },
    { key: "bat", label: "Battery", icon: "🔋", value: s.battery, color: s.charging ? TINT.green : s.battery != null && s.battery < 0.2 ? TINT.red : TINT.yellow, detail: batteryWords(s) },
  ].filter((i) => i.value != null);
  const count = size === "small" ? 4 : look === "rings" && size === "medium" ? 4 : 5;
  const shown = items.slice(0, count);
  if (look === "list") {
    return (
      <div className={`sy sy-list sy--${size}`}>
        <Head icon="🖥️" title="System" right={s.live || !preview ? undefined : "Sample"} />
        <div className="sy-list__rows">
          {shown.map((i) => (
            <div key={i.key} className="sy-list__row">
              <span className="sy-list__label lw-ellipsis">
                {size === "small" ? i.label : `${i.icon} ${i.label}`}
              </span>
              <Meter value={i.value} color={i.color} />
              <b className="sy-list__value">{pct(i.value)}%</b>
              {size === "large" || size === "xlarge" ? <span className="sy-list__detail lw-ellipsis">{i.detail}</span> : null}
            </div>
          ))}
        </div>
      </div>
    );
  }
  return (
    <div className={`sy sy-rings sy--${size} sy-rings--n${shown.length}`}>
      {size !== "small" ? <Head icon="🖥️" title="System" /> : null}
      <div className="sy-rings__grid">
        {shown.map((i) => (
          <div key={i.key} className="sy-rings__cell">
            <div className="sy-rings__dial">
              <Dial value={i.value} color={i.color} text={`${pct(i.value)}`} thick={11} />
            </div>
            <span className="sy-rings__label lw-ellipsis">{i.label}</span>
          </div>
        ))}
      </div>
    </div>
  );
}

// —— History (CPU + memory over time) ——

function HistoryWidget({ data, preview, style, size }: LibProps) {
  const s = readStats(data, preview);
  const cpu = useSeries(s.cpu, preview, 1, 60);
  const ram = useSeries(s.ram, preview, 2, 60);
  const gpu = useSeries(s.gpu, preview, 3, 60);
  const look = pickStyle(style, ["lines", "columns"]);
  if (!data.stats && !preview) return <Waiting icon="📈" title="Activity" />;
  const tall = size === "large" || size === "xlarge";
  const legend = (
    <div className="sy-legend">
      <span>
        <i style={{ background: TINT.blue }} />
        CPU {pct(s.cpu)}%
      </span>
      <span>
        <i style={{ background: TINT.purple }} />
        RAM {pct(s.ram)}%
      </span>
      {s.gpu != null && size !== "small" ? (
        <span>
          <i style={{ background: TINT.green }} />
          GPU {pct(s.gpu)}%
        </span>
      ) : null}
    </div>
  );
  if (look === "columns") {
    return (
      <div className={`sy sy-history sy--${size}`}>
        <Head icon="📊" title="CPU activity" right={<b style={{ color: loadTint(s.cpu, TINT.blue) }}>{pct(s.cpu)}%</b>} />
        <div className="sy-fill">
          <Columns values={size === "small" ? cpu.slice(-16) : cpu.slice(-36)} color={(v) => loadTint(v, TINT.blue)} />
        </div>
        {tall ? (
          <>
            <Head icon="🧩" title="Memory" right={<b style={{ color: TINT.purple }}>{pct(s.ram)}%</b>} />
            <div className="sy-fill">
              <Columns values={ram.slice(-36)} color={() => TINT.purple} />
            </div>
          </>
        ) : null}
        <div className="sy-foot">
          <span>Last {size === "small" ? 16 : 36} seconds</span>
        </div>
      </div>
    );
  }
  const series: { values: number[]; color: string }[] = [
    { values: cpu, color: TINT.blue },
    { values: ram, color: TINT.purple },
  ];
  if (size !== "small" && s.gpu != null) series.push({ values: gpu, color: TINT.green });
  return (
    <div className={`sy sy-history sy--${size}`}>
      <Head icon="📈" title="Activity" right={size === "small" ? undefined : "Last minute"} />
      <div className="sy-fill">
        <Area series={series} />
      </div>
      {legend}
    </div>
  );
}

// —— Network ——

const SAMPLE_NET: NetworkStatus = { connected: true, wifi: true, ssid: "Home Wi-Fi", signal: 82 };

function WifiGlyph({ signal, connected }: { signal: number | null; connected: boolean }) {
  const lit = !connected ? 0 : signal == null ? 3 : signal > 66 ? 3 : signal > 33 ? 2 : 1;
  const on = "#fff";
  const off = "rgba(255,255,255,0.22)";
  return (
    <svg className="sy-wifi" viewBox="0 0 48 40" aria-hidden>
      <path d="M4 14 A30 30 0 0 1 44 14" fill="none" stroke={lit >= 3 ? on : off} strokeWidth="5" strokeLinecap="round" />
      <path d="M11 22 A19 19 0 0 1 37 22" fill="none" stroke={lit >= 2 ? on : off} strokeWidth="5" strokeLinecap="round" />
      <path d="M18 30 A8.5 8.5 0 0 1 30 30" fill="none" stroke={lit >= 1 ? on : off} strokeWidth="5" strokeLinecap="round" />
      <circle cx="24" cy="36" r="3" fill={connected ? on : off} />
    </svg>
  );
}

function Bars({ signal }: { signal: number | null }) {
  const lit = signal == null ? 0 : Math.ceil((signal / 100) * 4);
  return (
    <span className="sy-bars" aria-hidden>
      {[1, 2, 3, 4].map((b) => (
        <i key={b} style={{ height: `${25 * b}%`, opacity: b <= lit ? 1 : 0.22 }} />
      ))}
    </span>
  );
}

function signalWords(n: NetworkStatus) {
  if (!n.connected) return "Not connected";
  if (!n.wifi) return "Wired connection";
  if (n.signal == null) return "Connected";
  return n.signal > 66 ? "Strong signal" : n.signal > 33 ? "Good signal" : "Weak signal";
}

function NetworkWidget({ preview, style, size, edit }: LibProps) {
  const [live] = usePoll(() => api.getNetworkStatus(), 15000, !preview);
  const net = preview ? SAMPLE_NET : live;
  const look = pickStyle(style, ["card", "signal"]);
  const open = (e: SyntheticEvent) => {
    e.stopPropagation();
    if (edit || preview) return;
    void api.openWifiSettings().catch(() => undefined);
  };
  if (!net) return <Waiting icon="📶" title="Network" />;
  const name = net.connected ? (net.wifi ? net.ssid || "Wi-Fi" : "Ethernet") : "Offline";
  if (look === "signal") {
    return (
      <div className={`sy sy-net sy--${size}`}>
        <Head icon="📶" title={net.wifi ? "Wi-Fi" : "Network"} right={net.signal != null && net.connected ? `${net.signal}%` : undefined} />
        <div className="sy-net__signal">
          <Bars signal={net.connected ? (net.wifi ? net.signal : 100) : 0} />
        </div>
        <div className="sy-net__name lw-ellipsis">{name}</div>
        <div className="sy-number__detail lw-ellipsis">{signalWords(net)}</div>
      </div>
    );
  }
  return (
    <div className={`sy sy-net sy-net--card sy--${size}`}>
      <div className="sy-net__top">
        <span className={`sy-net__badge${net.connected ? " is-on" : ""}`}>{net.wifi || !net.connected ? <WifiGlyph signal={net.signal} connected={net.connected} /> : <span>🔌</span>}</span>
        {size !== "small" ? (
          <button type="button" className="lw-btn sy-btn" disabled={edit} onPointerDown={stop} onClick={open}>
            Settings
          </button>
        ) : null}
      </div>
      <div className="sy-spacer" />
      <div className="sy-net__name lw-ellipsis">{name}</div>
      <div className="sy-number__detail lw-ellipsis">
        {signalWords(net)}
        {size !== "small" && net.signal != null && net.connected ? ` · ${net.signal}%` : ""}
      </div>
    </div>
  );
}

// —— Volume ——

function useThrottled<T>(fn: (v: T) => void, ms = 80) {
  const last = useRef(0);
  const pending = useRef<number | undefined>(undefined);
  const fnRef = useRef(fn);
  fnRef.current = fn;
  useEffect(() => () => window.clearTimeout(pending.current), []);
  return (v: T) => {
    const now = Date.now();
    window.clearTimeout(pending.current);
    if (now - last.current >= ms) {
      last.current = now;
      fnRef.current(v);
    } else {
      pending.current = window.setTimeout(() => {
        last.current = Date.now();
        fnRef.current(v);
      }, ms);
    }
  };
}

function Slider({ value, onChange, disabled, label, icon, color }: { value: number; onChange: (v: number) => void; disabled: boolean; label: string; icon: ReactNode; color: string }) {
  return (
    <label className="sy-slider" onPointerDown={stop} onClick={stop} style={{ ["--sy-fill" as string]: `${Math.round(value)}%`, ["--sy-tint" as string]: color }}>
      <span className="sy-slider__icon">{icon}</span>
      <input type="range" min={0} max={100} value={Math.round(value)} aria-label={label} disabled={disabled} onChange={(e) => onChange(Number(e.target.value))} />
    </label>
  );
}

function VolumeWidget({ preview, style, size, edit }: LibProps) {
  const [snap, setSnap] = usePoll(() => api.getSystemControlsQuick(), 5000, !preview);
  const [local, setLocal] = useState<number | null>(null);
  const sendVolume = useThrottled<number>((v) => {
    void api.setMasterVolume(v / 100).then((r) => setSnap(r)).catch(() => undefined);
  });
  const volume = local ?? (preview ? 64 : snap ? snap.volume * 100 : null);
  const muted = preview ? false : Boolean(snap?.muted);
  const look = pickStyle(style, ["slider", "ring"]);
  useEffect(() => {
    if (local == null) return;
    const t = window.setTimeout(() => setLocal(null), 1200);
    return () => window.clearTimeout(t);
  }, [local]);
  if (volume == null) return <Waiting icon="🔊" title="Sound" />;
  const icon = muted || volume === 0 ? "🔇" : volume < 34 ? "🔈" : volume < 67 ? "🔉" : "🔊";
  const inert = edit || preview;
  const change = (v: number) => {
    if (inert) return;
    setLocal(v);
    sendVolume(v);
  };
  const nudge = (d: number) => (e: SyntheticEvent) => {
    e.stopPropagation();
    change(Math.max(0, Math.min(100, Math.round(volume + d))));
  };
  const mute = (e: SyntheticEvent) => {
    e.stopPropagation();
    if (inert) return;
    void api.setMute(!muted).then((r) => setSnap(r)).catch(() => undefined);
  };
  const shownPct = muted ? "Muted" : `${Math.round(volume)}%`;
  if (look === "ring") {
    return (
      <div className={`sy sy-vol sy--${size}`}>
        {size !== "small" ? <Head icon="🔊" title="Sound" right={shownPct} /> : null}
        <div className="sy-vol__ring">
          <button type="button" className="sy-round" disabled={inert} onPointerDown={stop} onClick={nudge(-5)} aria-label="Volume down">
            −
          </button>
          <button type="button" className="sy-vol__dial" disabled={inert} onPointerDown={stop} onClick={mute} aria-label={muted ? "Unmute" : "Mute"}>
            <Dial value={muted ? 0 : volume / 100} color={muted ? "rgba(255,255,255,0.4)" : TINT.blue} text={icon} label={size === "small" ? shownPct : undefined} thick={10} />
          </button>
          <button type="button" className="sy-round" disabled={inert} onPointerDown={stop} onClick={nudge(5)} aria-label="Volume up">
            +
          </button>
        </div>
      </div>
    );
  }
  return (
    <div className={`sy sy-vol sy--${size}`}>
      <Head icon="🔊" title="Sound" right={shownPct} />
      <div className="sy-spacer" />
      <Slider value={muted ? 0 : volume} onChange={change} disabled={inert} label="Volume" icon={icon} color={muted ? "rgba(255,255,255,0.4)" : "#fff"} />
      <div className="sy-vol__buttons">
        <button type="button" className={`lw-btn sy-btn${muted ? " is-on" : ""}`} disabled={inert} onPointerDown={stop} onClick={mute}>
          {muted ? "Unmute" : "Mute"}
        </button>
        {size !== "small" ? (
          <>
            <button type="button" className="lw-btn sy-btn" disabled={inert} onPointerDown={stop} onClick={nudge(-10)} aria-label="Volume down">
              −10
            </button>
            <button type="button" className="lw-btn sy-btn" disabled={inert} onPointerDown={stop} onClick={nudge(10)} aria-label="Volume up">
              +10
            </button>
          </>
        ) : null}
      </div>
    </div>
  );
}

// —— Brightness ——

function BrightnessWidget({ preview, size, edit }: LibProps) {
  const [snap, setSnap] = usePoll(() => api.getSystemControlsQuick(), 8000, !preview);
  const [local, setLocal] = useState<number | null>(null);
  const send = useThrottled<number>((v) => {
    void api.setBrightness(v).then((r) => setSnap(r)).catch(() => undefined);
  });
  useEffect(() => {
    if (local == null) return;
    const t = window.setTimeout(() => setLocal(null), 1500);
    return () => window.clearTimeout(t);
  }, [local]);
  const level = local ?? (preview ? 72 : snap?.brightness ?? null);
  if (!preview && !snap) return <Waiting icon="☀️" title="Display" />;
  if (level == null) {
    return (
      <div className="sy">
        <Head icon="☀️" title="Display" />
        <Empty icon="🖥️" text="This display has no brightness control" />
      </div>
    );
  }
  const inert = edit || preview;
  const change = (v: number) => {
    if (inert) return;
    setLocal(v);
    send(v);
  };
  const presets = size === "small" ? [] : [25, 50, 75, 100];
  return (
    <div className={`sy sy-vol sy--${size}`}>
      <Head icon="☀️" title="Brightness" right={`${Math.round(level)}%`} />
      <div className="sy-spacer" />
      <Slider value={level} onChange={change} disabled={inert} label="Brightness" icon={level < 40 ? "🔅" : "🔆"} color={TINT.yellow} />
      {presets.length ? (
        <div className="sy-vol__buttons">
          {presets.map((p) => (
            <button
              key={p}
              type="button"
              className={`lw-btn sy-btn${Math.round(level) === p ? " is-on" : ""}`}
              disabled={inert}
              onPointerDown={stop}
              onClick={(e) => {
                e.stopPropagation();
                change(p);
              }}
            >
              {p}%
            </button>
          ))}
        </div>
      ) : null}
    </div>
  );
}

// —— PC health ——

function health(s: Stats) {
  const checks: { label: string; icon: string; ok: boolean; warn: boolean; note: string }[] = [];
  if (s.cpu != null) checks.push({ label: "Processor", icon: "🧠", ok: s.cpu < 0.8, warn: s.cpu >= 0.8 && s.cpu < 0.95, note: `${pct(s.cpu)}% busy` });
  if (s.ram != null) checks.push({ label: "Memory", icon: "🧩", ok: s.ram < 0.85, warn: s.ram >= 0.85 && s.ram < 0.95, note: `${pct(s.ram)}% used` });
  if (s.disk != null) checks.push({ label: "Storage", icon: "💽", ok: s.disk < 0.9, warn: s.disk >= 0.9 && s.disk < 0.97, note: `${fmtBytes(s.diskTotal != null && s.diskUsed != null ? s.diskTotal - s.diskUsed : null)} free` });
  if (s.temp != null) checks.push({ label: "Temperature", icon: "🌡️", ok: s.temp < 80, warn: s.temp >= 80 && s.temp < 90, note: `${Math.round(s.temp)}°C` });
  if (s.battery != null) checks.push({ label: "Battery", icon: "🔋", ok: Boolean(s.charging) || s.battery >= 0.2, warn: !s.charging && s.battery < 0.2 && s.battery >= 0.08, note: `${pct(s.battery)}%` });
  let score = 100;
  for (const c of checks) score -= c.ok ? 0 : c.warn ? 12 : 25;
  if (s.cpu != null) score -= Math.round(s.cpu * 8);
  if (s.ram != null) score -= Math.round(s.ram * 6);
  score = Math.max(0, Math.min(100, score));
  const bad = checks.filter((c) => !c.ok);
  const words = bad.length === 0 ? "Running smoothly" : bad.length === 1 ? `Check ${bad[0].label.toLowerCase()}` : `${bad.length} things need a look`;
  const color = score >= 80 ? TINT.green : score >= 60 ? TINT.yellow : TINT.red;
  return { checks, score, words, color };
}

function HealthWidget({ data, preview, style, size }: LibProps) {
  const s = readStats(data, preview);
  const look = pickStyle(style, ["score", "checklist"]);
  if (!data.stats && !preview) return <Waiting icon="🩺" title="PC health" />;
  const h = health(s);
  if (look === "checklist") {
    const rows = size === "small" ? h.checks.slice(0, 3) : h.checks;
    return (
      <div className={`sy sy-check sy--${size}`}>
        <Head icon="🩺" title="PC health" right={<b style={{ color: h.color }}>{h.score}</b>} />
        <div className="sy-check__rows">
          {rows.map((c) => (
            <div key={c.label} className="sy-check__row">
              <span className={`sy-check__mark ${c.ok ? "is-ok" : c.warn ? "is-warn" : "is-bad"}`}>{c.ok ? "✓" : "!"}</span>
              <span className="lw-grow lw-ellipsis">{size === "small" ? c.label : `${c.icon} ${c.label}`}</span>
              {size !== "small" ? <span className="sy-check__note">{c.note}</span> : null}
            </div>
          ))}
        </div>
      </div>
    );
  }
  if (size === "small") {
    return (
      <div className="sy sy-ring sy--small">
        <div className="sy-fill sy-fill--center">
          <Dial value={h.score / 100} color={h.color} text={`${h.score}`} label="health" />
        </div>
        <div className="sy-foot sy-foot--center lw-ellipsis">{h.words}</div>
      </div>
    );
  }
  return (
    <div className={`sy sy-ring sy--${size}`}>
      <div className="sy-ring__wide">
        <div className="sy-ring__dial">
          <Dial value={h.score / 100} color={h.color} text={`${h.score}`} label="score" />
        </div>
        <div className="sy-ring__info">
          <div className="sy-ring__title lw-ellipsis">🩺 PC health</div>
          <div className="sy-health__words" style={{ color: h.color }}>
            {h.words}
          </div>
          <div className="sy-health__chips">
            {h.checks.map((c) => (
              <span key={c.label} className={`sy-health__chip ${c.ok ? "is-ok" : c.warn ? "is-warn" : "is-bad"}`} title={`${c.label}: ${c.note}`}>
                {c.icon}
              </span>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}

// —— Power ——

const POWER = [
  { id: "lock", label: "Lock", icon: "🔒", confirm: false },
  { id: "sleep", label: "Sleep", icon: "🌙", confirm: false },
  { id: "restart", label: "Restart", icon: "🔄", confirm: true },
  { id: "shutdown", label: "Shut down", icon: "⏻", confirm: true },
  { id: "signout", label: "Sign out", icon: "🚪", confirm: true },
] as const;

function PowerWidget({ style, size, edit, preview }: LibProps) {
  const [armed, setArmed] = useState<string | null>(null);
  useEffect(() => {
    if (!armed) return;
    const t = window.setTimeout(() => setArmed(null), 3500);
    return () => window.clearTimeout(t);
  }, [armed]);
  const look = pickStyle(style, ["grid", "pills"]);
  const items = POWER.filter((p) => p.id !== "signout" || size === "large" || size === "xlarge" || (look === "pills" && size !== "small"));
  const inert = edit || preview;
  const press = (id: string, confirm: boolean) => (e: SyntheticEvent) => {
    e.stopPropagation();
    if (inert) return;
    if (confirm && armed !== id) {
      setArmed(id);
      return;
    }
    setArmed(null);
    void api.powerAction(id).catch(() => undefined);
  };
  return (
    <div className={`sy sy-power sy-power--${look} sy--${size}`}>
      {size !== "small" ? <Head icon="⏻" title="Power" right={armed ? "Click again to confirm" : undefined} /> : null}
      <div className={`sy-power__items sy-power__items--n${items.length}`}>
        {items.map((p) => (
          <button key={p.id} type="button" className={`sy-power__btn${armed === p.id ? " is-armed" : ""}${p.id === "shutdown" ? " is-danger" : ""}`} disabled={inert} onPointerDown={stop} onClick={press(p.id, p.confirm)} aria-label={p.label}>
            <span className="sy-power__icon">{p.icon}</span>
            <span className="sy-power__label lw-ellipsis">{armed === p.id ? "Sure?" : p.label}</span>
          </button>
        ))}
      </div>
    </div>
  );
}

/** System widgets. */
export const WIDGETS: LibWidget[] = [
  {
    id: "system.cpu",
    label: "CPU",
    blurb: "How busy your processor is",
    icon: "🧠",
    category: "system",
    sizes: ["small", "medium", "large"],
    styles: [
      { id: "ring", label: "Ring" },
      { id: "graph", label: "Graph" },
      { id: "number", label: "Big number" },
    ],
    Component: CpuWidget,
  },
  {
    id: "system.ram",
    label: "Memory",
    blurb: "RAM in use and free",
    icon: "🧩",
    category: "system",
    sizes: ["small", "medium", "large"],
    styles: [
      { id: "ring", label: "Ring" },
      { id: "bar", label: "Bar" },
      { id: "graph", label: "Graph" },
    ],
    Component: RamWidget,
  },
  {
    id: "system.gpu",
    label: "Graphics",
    blurb: "GPU load and video memory",
    icon: "🎮",
    category: "system",
    sizes: ["small", "medium", "large"],
    styles: [
      { id: "dual", label: "Load + VRAM" },
      { id: "ring", label: "Ring" },
      { id: "graph", label: "Graph" },
    ],
    Component: GpuWidget,
  },
  {
    id: "system.gpu-temp",
    label: "GPU temperature",
    blurb: "How hot your graphics card runs",
    icon: "🌡️",
    category: "system",
    sizes: ["small", "medium"],
    styles: [
      { id: "gauge", label: "Gauge" },
      { id: "thermo", label: "Thermometer" },
    ],
    defaults: { unit: "C" },
    Component: TempWidget,
  },
  {
    id: "system.disk",
    label: "Storage",
    blurb: "Space used and free on your disk",
    icon: "💽",
    category: "system",
    sizes: ["small", "medium"],
    styles: [
      { id: "bar", label: "Bar" },
      { id: "ring", label: "Ring" },
    ],
    Component: DiskWidget,
  },
  {
    id: "system.battery",
    label: "Battery",
    blurb: "Charge and time left",
    icon: "🔋",
    category: "system",
    sizes: ["small", "medium"],
    styles: [
      { id: "ios", label: "Batteries" },
      { id: "ring", label: "Ring" },
      { id: "bar", label: "Bar" },
    ],
    Component: BatteryWidget,
  },
  {
    id: "system.overview",
    label: "System",
    blurb: "CPU, memory, GPU, disk and battery together",
    icon: "🖥️",
    category: "system",
    sizes: ["medium", "small", "large"],
    styles: [
      { id: "rings", label: "Rings" },
      { id: "list", label: "List" },
    ],
    Component: OverviewWidget,
  },
  {
    id: "system.history",
    label: "Activity",
    blurb: "CPU and memory over the last minute",
    icon: "📈",
    category: "system",
    sizes: ["medium", "small", "large"],
    styles: [
      { id: "lines", label: "Lines" },
      { id: "columns", label: "Columns" },
    ],
    Component: HistoryWidget,
  },
  {
    id: "system.network",
    label: "Wi-Fi",
    blurb: "Your network and signal strength",
    icon: "📶",
    category: "system",
    sizes: ["small", "medium"],
    styles: [
      { id: "card", label: "Card" },
      { id: "signal", label: "Signal bars" },
    ],
    Component: NetworkWidget,
  },
  {
    id: "system.volume",
    label: "Sound",
    blurb: "Change the volume or mute",
    icon: "🔊",
    category: "system",
    sizes: ["small", "medium"],
    styles: [
      { id: "slider", label: "Slider" },
      { id: "ring", label: "Dial" },
    ],
    Component: VolumeWidget,
  },
  {
    id: "system.brightness",
    label: "Brightness",
    blurb: "Change your screen brightness",
    icon: "☀️",
    category: "system",
    sizes: ["small", "medium"],
    styles: [{ id: "slider", label: "Slider" }],
    Component: BrightnessWidget,
  },
  {
    id: "system.health",
    label: "PC health",
    blurb: "One score for how your PC is doing",
    icon: "🩺",
    category: "system",
    sizes: ["small", "medium"],
    styles: [
      { id: "score", label: "Score" },
      { id: "checklist", label: "Checklist" },
    ],
    Component: HealthWidget,
  },
  {
    id: "system.power",
    label: "Power",
    blurb: "Lock, sleep, restart or shut down",
    icon: "⏻",
    category: "system",
    sizes: ["small", "medium", "large"],
    styles: [
      { id: "grid", label: "Grid" },
      { id: "pills", label: "Row" },
    ],
    Component: PowerWidget,
  },
];
