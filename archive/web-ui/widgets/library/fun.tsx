import "./fun.css";
import { useEffect, useRef, useState, type CSSProperties, type PointerEvent as RPointerEvent, type ReactNode, type SyntheticEvent } from "react";
import type { LibProps, LibWidget } from "./types";
import { Field, Panel, Ring, TINT, pad2, useNow, useStored } from "./shared";

// ———————————————————————————————— helpers ————————————————————————————————

const stop = (e: SyntheticEvent) => e.stopPropagation();

/** The interactive part of a widget. Outside edit mode it keeps pointer and key events to
 *  itself (so the desktop doesn't start a drag); in edit mode it is inert. */
function Live({ edit, className, style, children }: { edit: boolean; className?: string; style?: CSSProperties; children: ReactNode }) {
  const handlers = edit ? {} : { onPointerDown: stop, onMouseDown: stop, onClick: stop, onDoubleClick: stop, onKeyDown: stop, onContextMenu: stop };
  return (
    <div className={`fx-live${edit ? " is-inert" : ""}${className ? ` ${className}` : ""}`} style={style} {...handlers}>
      {children}
    </div>
  );
}

/** Settings strip shown at the bottom while editing. */
function EditStrip({ children }: { children: ReactNode }) {
  return <div className="fx-edit">{children}</div>;
}

type Setter<T> = (next: T | ((prev: T) => T)) => void;

/** Saved state, except in the gallery where it lives in memory only. */
function useSaved<T>(tileId: string, key: string, initial: T, preview: boolean): [T, Setter<T>] {
  const [stored, setStored] = useStored<T>(preview ? "gallery-preview" : tileId, key, initial);
  const [mem, setMem] = useState<T>(initial);
  return preview ? [mem, setMem as Setter<T>] : [stored, setStored];
}

/** Timeouts/intervals cleared automatically when the widget goes away. */
function useTimers() {
  const ids = useRef<number[]>([]);
  useEffect(
    () => () => {
      ids.current.forEach((i) => {
        window.clearTimeout(i);
        window.clearInterval(i);
      });
    },
    [],
  );
  return useRef({
    after(ms: number, fn: () => void) {
      const id = window.setTimeout(fn, ms);
      ids.current.push(id);
      return id;
    },
    every(ms: number, fn: () => void) {
      const id = window.setInterval(fn, ms);
      ids.current.push(id);
      return id;
    },
    clear(id: number | undefined) {
      if (id == null) return;
      window.clearTimeout(id);
      window.clearInterval(id);
    },
  }).current;
}

/** A short message that disappears ("Copied"). */
function useFlash(ms = 1200) {
  const [msg, setMsg] = useState<string | null>(null);
  const t = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(t.current), []);
  const flash = (m: string) => {
    setMsg(m);
    window.clearTimeout(t.current);
    t.current = window.setTimeout(() => setMsg(null), ms);
  };
  return [msg, flash] as const;
}

function copyText(s: string) {
  try {
    void navigator.clipboard?.writeText(s).catch(() => undefined);
  } catch {
    /* clipboard unavailable */
  }
}

/** A small seeded random generator (same seed → same numbers). */
function seeded(seed: number) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

function dayOfYear(d: Date) {
  return Math.floor((Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()) - Date.UTC(d.getFullYear(), 0, 1)) / 864e5) + 1;
}
const daySeed = (d = new Date()) => d.getFullYear() * 1000 + dayOfYear(d);
const dayKey = (d = new Date()) => `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())}`;
const rnd = (n: number) => Math.floor(Math.random() * n);
const pick = <T,>(a: readonly T[]) => a[rnd(a.length)];

/** Uniform secure random integer in [0, n). */
function secureInt(n: number) {
  const buf = new Uint32Array(1);
  const limit = Math.floor(0x100000000 / n) * n;
  let x = 0;
  do {
    crypto.getRandomValues(buf);
    x = buf[0];
  } while (x >= limit);
  return x % n;
}

function hslHex(h: number, s: number, l: number) {
  const S = s / 100;
  const L = l / 100;
  const k = (n: number) => (n + h / 30) % 12;
  const a = S * Math.min(L, 1 - L);
  const f = (n: number) => L - a * Math.max(-1, Math.min(k(n) - 3, Math.min(9 - k(n), 1)));
  return `#${[f(0), f(8), f(4)].map((x) => Math.round(x * 255).toString(16).padStart(2, "0")).join("").toUpperCase()}`;
}

function isLight(hex: string) {
  const n = parseInt(hex.slice(1), 16);
  const r = (n >> 16) & 255;
  const g = (n >> 8) & 255;
  const b = n & 255;
  return 0.299 * r + 0.587 * g + 0.114 * b > 165;
}

const HUE_NAMES: [number, string][] = [
  [12, "Red"], [28, "Coral"], [42, "Orange"], [55, "Amber"], [68, "Yellow"], [95, "Lime"], [145, "Green"], [172, "Teal"],
  [198, "Cyan"], [225, "Blue"], [252, "Indigo"], [280, "Violet"], [315, "Magenta"], [345, "Pink"], [361, "Red"],
];
function colorName(h: number, l: number) {
  const base = HUE_NAMES.find(([max]) => h < max)?.[1] ?? "Red";
  return `${l < 40 ? "Deep " : l > 66 ? "Soft " : ""}${base}`;
}

function fmtNum(n: number) {
  if (!Number.isFinite(n)) return "—";
  if (n !== 0 && (Math.abs(n) >= 1e9 || Math.abs(n) < 1e-4)) return n.toExponential(3);
  return Number(n.toPrecision(6)).toLocaleString(undefined, { maximumFractionDigits: 6 });
}

const money = (n: number) => (Number.isFinite(n) ? n.toLocaleString(undefined, { minimumFractionDigits: 2, maximumFractionDigits: 2 }) : "—");

// ———————————————————————————————— Calculator ————————————————————————————————

type CalcState = { cur: string; acc: number | null; op: string | null; fresh: boolean };
const CALC0: CalcState = { cur: "0", acc: null, op: null, fresh: false };

function calcFmt(n: number) {
  if (!Number.isFinite(n)) return "Error";
  const s = String(Number(n.toPrecision(10)));
  return s.length > 11 ? n.toExponential(4) : s;
}
function calcApply(a: number, op: string, b: number) {
  if (op === "+") return a + b;
  if (op === "−") return a - b;
  if (op === "×") return a * b;
  if (op === "÷") return a / b;
  return b;
}
function calcPress(prev: CalcState, k: string): CalcState {
  const s = prev.cur === "Error" && k !== "C" ? CALC0 : prev;
  if (/^[0-9]$/.test(k) || k === ".") {
    if (s.fresh || s.cur === "0") return { ...s, cur: k === "." ? "0." : k, fresh: false };
    if (k === "." && s.cur.includes(".")) return s;
    if (s.cur.replace(/[-.]/g, "").length >= 10) return s;
    return { ...s, cur: s.cur + k };
  }
  switch (k) {
    case "C":
      return CALC0;
    case "±":
      return { ...s, cur: s.cur.startsWith("-") ? s.cur.slice(1) : s.cur === "0" ? "0" : `-${s.cur}` };
    case "%":
      return { ...s, cur: calcFmt(Number(s.cur) / 100) };
    case "⌫": {
      if (s.fresh) return s;
      const c = s.cur.slice(0, -1);
      return { ...s, cur: c === "" || c === "-" ? "0" : c };
    }
    case "=":
      if (s.op == null || s.acc == null) return { ...s, fresh: true };
      return { cur: calcFmt(calcApply(s.acc, s.op, Number(s.cur))), acc: null, op: null, fresh: true };
    default:
      if (s.op && s.acc != null && !s.fresh) {
        const r = calcApply(s.acc, s.op, Number(s.cur));
        return { cur: calcFmt(r), acc: r, op: k, fresh: true };
      }
      return { ...s, acc: Number(s.cur), op: k, fresh: true };
  }
}

const CALC_KEYS = ["C", "±", "%", "÷", "⌫", "7", "8", "9", "×", "−", "4", "5", "6", "+", "=", "1", "2", "3", "0", "."];
const CALC_OPS = new Set(["÷", "×", "−", "+", "="]);
const CALC_FN = new Set(["C", "±", "%", "⌫"]);

function Calculator({ style, edit, preview }: LibProps) {
  const [s, setS] = useState<CalcState>(preview ? { cur: "1284.5", acc: 642.25, op: "×", fresh: false } : CALC0);
  const len = s.cur.length;
  return (
    <Panel className={`fx-calc fx-calc--${style}`}>
      <Live edit={edit} className="fx-calc__wrap">
        <div className="fx-calc__screen">
          <div className="fx-calc__expr">{s.acc != null && s.op ? `${calcFmt(s.acc)} ${s.op}` : " "}</div>
          <div className={`fx-calc__cur${len > 10 ? " is-xlong" : len > 7 ? " is-long" : ""}`}>{s.cur}</div>
        </div>
        <div className="fx-calc__keys">
          {CALC_KEYS.map((k) => {
            const kind = CALC_OPS.has(k) ? "op" : CALC_FN.has(k) ? "fn" : "num";
            const on = s.op === k && s.fresh && k !== "=";
            return (
              <button key={k} type="button" className={`fx-key fx-key--${kind}${on ? " is-on" : ""}`} onClick={() => setS((p) => calcPress(p, k))}>
                {k === "C" ? (s.cur !== "0" || s.acc != null ? "C" : "AC") : k}
              </button>
            );
          })}
        </div>
      </Live>
    </Panel>
  );
}

// ———————————————————————————————— Unit converter ————————————————————————————————

type UnitDef = { id: string; f: number };
const UNIT_KINDS: Record<string, { label: string; icon: string; units: UnitDef[]; from: string; to: string }> = {
  length: {
    label: "Length",
    icon: "📏",
    from: "km",
    to: "mi",
    units: [
      { id: "mm", f: 0.001 }, { id: "cm", f: 0.01 }, { id: "m", f: 1 }, { id: "km", f: 1000 },
      { id: "in", f: 0.0254 }, { id: "ft", f: 0.3048 }, { id: "yd", f: 0.9144 }, { id: "mi", f: 1609.344 },
    ],
  },
  weight: {
    label: "Weight",
    icon: "⚖️",
    from: "kg",
    to: "lb",
    units: [
      { id: "mg", f: 0.001 }, { id: "g", f: 1 }, { id: "kg", f: 1000 }, { id: "t", f: 1e6 },
      { id: "oz", f: 28.349523125 }, { id: "lb", f: 453.59237 }, { id: "st", f: 6350.29318 },
    ],
  },
  temp: {
    label: "Temp",
    icon: "🌡️",
    from: "°C",
    to: "°F",
    units: [{ id: "°C", f: 1 }, { id: "°F", f: 1 }, { id: "K", f: 1 }],
  },
  speed: {
    label: "Speed",
    icon: "💨",
    from: "km/h",
    to: "mph",
    units: [{ id: "m/s", f: 1 }, { id: "km/h", f: 1 / 3.6 }, { id: "mph", f: 0.44704 }, { id: "knot", f: 0.514444 }, { id: "ft/s", f: 0.3048 }],
  },
};

function convertUnit(kind: string, v: number, from: string, to: string) {
  if (kind === "temp") {
    const c = from === "°C" ? v : from === "°F" ? ((v - 32) * 5) / 9 : v - 273.15;
    return to === "°C" ? c : to === "°F" ? (c * 9) / 5 + 32 : c + 273.15;
  }
  const units = UNIT_KINDS[kind]?.units ?? [];
  const a = units.find((u) => u.id === from)?.f ?? 1;
  const b = units.find((u) => u.id === to)?.f ?? 1;
  return (v * a) / b;
}

type ConvState = { kind: string; v: string; from: string; to: string };

function Converter({ tileId, style, edit, preview }: LibProps) {
  const startKind = style in UNIT_KINDS ? style : "length";
  const def0 = UNIT_KINDS[startKind];
  const [st, setSt] = useSaved<ConvState>(tileId, "conv", { kind: startKind, v: startKind === "temp" ? "21" : "10", from: def0.from, to: def0.to }, preview);
  const def = UNIT_KINDS[st.kind] ?? def0;
  const n = Number(st.v.replace(",", "."));
  const out = st.v.trim() === "" || Number.isNaN(n) ? NaN : convertUnit(st.kind, n, st.from, st.to);
  const setKind = (kind: string) => {
    const d = UNIT_KINDS[kind];
    setSt({ kind, v: kind === "temp" ? "21" : "10", from: d.from, to: d.to });
  };
  const unitSelect = (value: string, onChange: (v: string) => void) => (
    <select className="fx-select" value={value} onChange={(e) => onChange(e.target.value)}>
      {def.units.map((u) => (
        <option key={u.id} value={u.id}>
          {u.id}
        </option>
      ))}
    </select>
  );
  return (
    <Panel className="fx-conv">
      <Live edit={edit} className="fx-conv__wrap">
        <div className="fx-tabs">
          {Object.entries(UNIT_KINDS).map(([k, u]) => (
            <button key={k} type="button" className={k === st.kind ? "is-on" : ""} onClick={() => setKind(k)} title={u.label}>
              <span className="fx-tabs__icon">{u.icon}</span>
              <span className="fx-tabs__label">{u.label}</span>
            </button>
          ))}
        </div>
        <div className="fx-conv__row">
          <label className="fx-conv__box">
            <input className="fx-conv__in" value={st.v} inputMode="decimal" onChange={(e) => setSt((p) => ({ ...p, v: e.target.value }))} />
            {unitSelect(st.from, (from) => setSt((p) => ({ ...p, from })))}
          </label>
          <button type="button" className="fx-icon-btn" title="Swap" onClick={() => setSt((p) => ({ ...p, from: p.to, to: p.from }))}>
            ⇄
          </button>
          <div className="fx-conv__box is-out">
            <span className="fx-conv__out lw-ellipsis">{fmtNum(out)}</span>
            {unitSelect(st.to, (to) => setSt((p) => ({ ...p, to })))}
          </div>
        </div>
      </Live>
    </Panel>
  );
}

// ———————————————————————————————— Tip & split ————————————————————————————————

const TIPS = [10, 15, 18, 20, 25];
type TipState = { bill: string; tip: number; people: number };

function TipSplit({ tileId, style, edit, preview }: LibProps) {
  const [st, setSt] = useSaved<TipState>(tileId, "tip", { bill: "64.80", tip: 18, people: 2 }, preview);
  const bill = Number(st.bill.replace(",", ".")) || 0;
  const tip = (bill * st.tip) / 100;
  const total = bill + tip;
  const each = total / Math.max(1, st.people);
  return (
    <Panel className={`fx-tip fx-tip--${style}`}>
      <Live edit={edit} className="fx-tip__wrap">
        <div className="fx-tip__in">
          <label className="fx-tip__bill">
            <span className="fx-label">Bill</span>
            <input value={st.bill} inputMode="decimal" onChange={(e) => setSt((p) => ({ ...p, bill: e.target.value }))} />
          </label>
          <div className="fx-tip__chips">
            {TIPS.map((t) => (
              <button key={t} type="button" className={t === st.tip ? "is-on" : ""} onClick={() => setSt((p) => ({ ...p, tip: t }))}>
                {t}%
              </button>
            ))}
          </div>
          <div className="fx-stepper">
            <button type="button" onClick={() => setSt((p) => ({ ...p, people: Math.max(1, p.people - 1) }))}>
              −
            </button>
            <span>
              {st.people} {st.people === 1 ? "person" : "people"}
            </span>
            <button type="button" onClick={() => setSt((p) => ({ ...p, people: Math.min(50, p.people + 1) }))}>
              +
            </button>
          </div>
        </div>
        <div className="fx-tip__out">
          <span className="fx-label">Each pays</span>
          <span className="fx-tip__each">{money(each)}</span>
          <span className="fx-tip__line">
            <span>Tip</span>
            <b>{money(tip)}</b>
          </span>
          <span className="fx-tip__line">
            <span>Total</span>
            <b>{money(total)}</b>
          </span>
        </div>
      </Live>
    </Panel>
  );
}

// ———————————————————————————————— Dice ————————————————————————————————

const PIPS: Record<number, number[]> = { 1: [4], 2: [0, 8], 3: [0, 4, 8], 4: [0, 2, 6, 8], 5: [0, 2, 4, 6, 8], 6: [0, 2, 3, 5, 6, 8] };

function Die({ v, rolling, i }: { v: number; rolling: boolean; i: number }) {
  return (
    <span className={`fx-die${rolling ? " is-rolling" : ""}`} style={{ animationDelay: `${i * 70}ms` }}>
      {Array.from({ length: 9 }, (_, k) => (
        <i key={k} className={PIPS[v]?.includes(k) ? "on" : ""} />
      ))}
    </span>
  );
}

function Dice({ tileId, style, edit, preview }: LibProps) {
  const [st, setSt] = useSaved<{ n: number; vals: number[] }>(tileId, "dice", { n: 2, vals: [5, 3, 6] }, preview);
  const [rolling, setRolling] = useState(false);
  const [faces, setFaces] = useState<number[] | null>(null);
  const timers = useTimers();
  const shown = (faces ?? st.vals).slice(0, st.n);
  const roll = () => {
    if (rolling) return;
    setRolling(true);
    const spin = timers.every(90, () => setFaces([1 + rnd(6), 1 + rnd(6), 1 + rnd(6)]));
    timers.after(700, () => {
      timers.clear(spin);
      setFaces(null);
      setRolling(false);
      setSt((p) => ({ ...p, vals: [1 + rnd(6), 1 + rnd(6), 1 + rnd(6)] }));
    });
  };
  const total = shown.reduce((a, b) => a + b, 0);
  return (
    <Panel className={`fx-dice fx-dice--${style}`}>
      <Live edit={edit} className="fx-dice__wrap">
        <button type="button" className="fx-dice__tray" onClick={roll} title="Roll">
          {shown.map((v, i) => (
            <Die key={i} v={v} rolling={rolling} i={i} />
          ))}
        </button>
        <div className="fx-dice__side">
          <span className="fx-label">Total</span>
          <span className="fx-dice__total">{rolling ? "…" : total}</span>
          <div className="fx-stepper fx-stepper--tiny">
            <button type="button" onClick={() => setSt((p) => ({ ...p, n: Math.max(1, p.n - 1) }))}>
              −
            </button>
            <span>🎲{st.n}</span>
            <button type="button" onClick={() => setSt((p) => ({ ...p, n: Math.min(3, p.n + 1) }))}>
              +
            </button>
          </div>
          <button type="button" className="fx-btn fx-btn--accent" onClick={roll}>
            Roll
          </button>
        </div>
      </Live>
    </Panel>
  );
}

// ———————————————————————————————— Coin flip ————————————————————————————————

type CoinState = { side: "H" | "T"; h: number; t: number };

function CoinFlip({ tileId, style, edit, preview }: LibProps) {
  const [st, setSt] = useSaved<CoinState>(tileId, "coin", preview ? { side: "H", h: 7, t: 5 } : { side: "H", h: 0, t: 0 }, preview);
  const [anim, setAnim] = useState<{ side: "H" | "T"; n: number } | null>(null);
  const timers = useTimers();
  const flip = () => {
    if (anim) return;
    const side: "H" | "T" = Math.random() < 0.5 ? "H" : "T";
    setAnim({ side, n: Date.now() });
    timers.after(1100, () => {
      setAnim(null);
      setSt((p) => ({ side, h: p.h + (side === "H" ? 1 : 0), t: p.t + (side === "T" ? 1 : 0) }));
    });
  };
  const total = st.h + st.t;
  return (
    <Panel className={`fx-coin fx-coin--${style}`}>
      <Live edit={edit} className="fx-coin__wrap">
        <button type="button" className="fx-coin__btn" onClick={flip} title="Flip">
          <span key={anim?.n ?? "rest"} className={`fx-coin__inner${anim ? ` is-flip-${anim.side}` : st.side === "T" ? " is-tails" : ""}`}>
            <span className="fx-coin__face">★</span>
            <span className="fx-coin__face fx-coin__face--back">◆</span>
          </span>
        </button>
        <div className="fx-coin__side">
          <span className="fx-coin__result">{anim ? "Flipping…" : total === 0 ? "Tap to flip" : st.side === "H" ? "Heads" : "Tails"}</span>
          <span className="lw-sub">
            Heads {st.h} · Tails {st.t}
          </span>
          {total > 0 ? (
            <button type="button" className="fx-link" onClick={() => setSt({ side: st.side, h: 0, t: 0 })}>
              Reset
            </button>
          ) : null}
        </div>
      </Live>
    </Panel>
  );
}

// ———————————————————————————————— Decision maker ————————————————————————————————

function Decider({ tileId, style, options, setOptions, edit, preview }: LibProps) {
  const list = String(options.list ?? "Pizza, Sushi, Tacos, Burgers, Salad")
    .split(",")
    .map((x) => x.trim())
    .filter(Boolean);
  const min = Number(options.min ?? 1) || 0;
  const max = Number(options.max ?? 100) || 0;
  const lo = Math.min(min, max);
  const hi = Math.max(min, max);
  const choices = style === "list" ? (list.length ? list : ["Add choices"]) : style === "yesno" ? ["Yes", "No", "Maybe"] : [];
  const draw = () => (style === "number" ? String(lo + rnd(hi - lo + 1)) : pick(choices));
  const sample = style === "number" ? "42" : style === "list" ? choices[1] ?? choices[0] : "Yes";
  const [result, setResult] = useSaved<string>(tileId, "decide", preview ? sample : "", preview);
  const [spin, setSpin] = useState<string | null>(null);
  const timers = useTimers();
  const go = () => {
    if (spin != null) return;
    setSpin(draw());
    const id = timers.every(70, () => setSpin(draw()));
    timers.after(850, () => {
      timers.clear(id);
      setSpin(null);
      setResult(draw());
    });
  };
  const shown = spin ?? result;
  const tone = style === "yesno" ? (shown === "Yes" ? "yes" : shown === "No" ? "no" : shown === "Maybe" ? "maybe" : "") : "";
  const prompt = style === "yesno" ? "Should I…?" : style === "list" ? `Pick from ${choices.length}` : `${lo} – ${hi}`;
  return (
    <Panel className={`fx-decide fx-decide--${style}`}>
      <Live edit={edit} className="fx-decide__wrap">
        <span className="fx-label">{prompt}</span>
        <button type="button" className={`fx-decide__result${spin != null ? " is-spinning" : ""}${tone ? ` is-${tone}` : ""}`} onClick={go}>
          <span className="lw-ellipsis">{shown || (style === "number" ? "?" : "Tap to decide")}</span>
        </button>
        <button type="button" className="fx-btn fx-btn--accent fx-decide__go" onClick={go}>
          {style === "number" ? "Roll" : style === "list" ? "Pick one" : "Decide"}
        </button>
      </Live>
      {edit && style === "list" ? (
        <EditStrip>
          <Field label="Choices (comma separated)" value={String(options.list ?? "Pizza, Sushi, Tacos, Burgers, Salad")} onChange={(v) => setOptions({ list: v })} />
        </EditStrip>
      ) : null}
      {edit && style === "number" ? (
        <EditStrip>
          <div className="lw-row">
            <Field label="From" type="number" value={String(options.min ?? 1)} onChange={(v) => setOptions({ min: v })} />
            <Field label="To" type="number" value={String(options.max ?? 100)} onChange={(v) => setOptions({ max: v })} />
          </div>
        </EditStrip>
      ) : null}
    </Panel>
  );
}

// ———————————————————————————————— Magic 8-ball ————————————————————————————————

const EIGHT = [
  "It is certain", "Without a doubt", "Yes, definitely", "You may rely on it", "Most likely", "Outlook good", "Signs point to yes",
  "Ask again later", "Cannot predict now", "Better not tell you now", "Concentrate and ask again",
  "Don't count on it", "My reply is no", "Very doubtful", "Outlook not so good",
];

function EightBall({ edit, preview }: LibProps) {
  const [answer, setAnswer] = useState<string | null>(preview ? "Signs point to yes" : null);
  const [shaking, setShaking] = useState(false);
  const timers = useTimers();
  const ask = () => {
    if (shaking) return;
    setShaking(true);
    setAnswer(null);
    timers.after(750, () => {
      setShaking(false);
      setAnswer(pick(EIGHT));
    });
  };
  return (
    <Panel className="fx-8">
      <Live edit={edit} className="fx-8__wrap">
        <button type="button" className={`fx-8__ball${shaking ? " is-shaking" : ""}`} onClick={ask} title="Shake">
          <span className="fx-8__window">
            {answer ? (
              <span key={answer} className="fx-8__tri">
                <span>{answer}</span>
              </span>
            ) : (
              <span className="fx-8__eight">8</span>
            )}
          </span>
        </button>
        <div className="fx-8__side">
          <span className="fx-8__title">Magic 8-ball</span>
          <span className="lw-sub">{shaking ? "Consulting the spirits…" : answer ? `“${answer}.”` : "Think of a question, then tap the ball."}</span>
        </div>
      </Live>
    </Panel>
  );
}

// ———————————————————————————————— Colors ————————————————————————————————

type Hsl = { h: number; s: number; l: number };

function makePalette(seed: number): Hsl[] {
  const r = seeded(seed);
  const base = r() * 360;
  const j = (n: number) => n + (r() - 0.5) * n * 0.12;
  const mode = Math.floor(r() * 4);
  if (mode === 0)
    // analogous, dark to light
    return [-30, -15, 0, 15, 30].map((o, i) => ({ h: (base + o + 360) % 360, s: j(58), l: 28 + i * 12 }));
  if (mode === 1)
    // split complementary with a light neutral
    return [
      { h: base, s: j(50), l: 24 },
      { h: base, s: j(62), l: 46 },
      { h: (base + 150) % 360, s: j(58), l: 60 },
      { h: (base + 210) % 360, s: j(52), l: 56 },
      { h: base, s: 22, l: 90 },
    ];
  if (mode === 2)
    // monochrome
    return [0, 1, 2, 3, 4].map((i) => ({ h: base, s: j(48), l: 18 + i * 16 }));
  // pastels
  return [0, 1, 2, 3, 4].map((i) => ({ h: (base + i * 38) % 360, s: j(68), l: j(80) }));
}

function ColorWidget({ tileId, style, edit, preview }: LibProps) {
  const [seed, setSeed] = useSaved<number>(tileId, "palette", 20261216, preview);
  const [msg, flash] = useFlash();
  const copy = (hex: string) => {
    if (preview) return;
    copyText(hex);
    flash(`Copied ${hex}`);
  };
  if (style === "day") {
    const r = seeded(preview ? 2026350 : daySeed());
    const c = { h: r() * 360, s: 55 + r() * 30, l: 46 + r() * 18 };
    const hex = hslHex(c.h, c.s, c.l);
    const pair = hslHex((c.h + 180) % 360, c.s * 0.7, Math.min(88, c.l + 22));
    return (
      <Panel className="fx-cday">
        <Live edit={edit} className="fx-cday__wrap">
          <button type="button" className="fx-cday__swatch" style={{ background: `linear-gradient(135deg, ${hex}, ${hslHex(c.h, c.s, Math.max(20, c.l - 14))})` }} onClick={() => copy(hex)} title="Copy">
            <span className="fx-cday__pair" style={{ background: pair }} />
          </button>
          <div className="fx-cday__info">
            <span className="fx-label">Color of the day</span>
            <span className="fx-cday__name">{colorName(c.h, c.l)}</span>
            <span className="fx-cday__hex">{msg ?? hex}</span>
            <span className="lw-sub fx-cday__hint">Pairs with {pair}</span>
          </div>
        </Live>
      </Panel>
    );
  }
  const pal = makePalette(seed);
  return (
    <Panel className="fx-pal">
      <Live edit={edit} className="fx-pal__wrap">
        <div className="fx-pal__stripes">
          {pal.map((c, i) => {
            const hex = hslHex(c.h, c.s, c.l);
            return (
              <button key={i} type="button" className={`fx-pal__sw${isLight(hex) ? " is-light" : ""}`} style={{ background: hex }} onClick={() => copy(hex)} title={`Copy ${hex}`}>
                <span>{hex.slice(1)}</span>
              </button>
            );
          })}
        </div>
        <div className="fx-pal__bar">
          <span className="lw-sub lw-ellipsis">{msg ?? "Tap a color to copy"}</span>
          <button type="button" className="fx-icon-btn" title="New palette" onClick={() => setSeed(Math.floor(Math.random() * 1e9))}>
            ↻
          </button>
        </div>
      </Live>
    </Panel>
  );
}

// ———————————————————————————————— Password ————————————————————————————————

const WORDS = [
  "apple", "river", "cloud", "tiger", "maple", "piano", "rocket", "candle", "pepper", "falcon", "harbor", "velvet", "comet", "meadow", "lemon", "puzzle",
  "silver", "orbit", "cactus", "willow", "pixel", "summit", "breeze", "canyon", "ember", "glacier", "honey", "island", "jungle", "koala", "lantern", "marble",
  "nectar", "ocean", "pebble", "quartz", "raven", "saffron", "thunder", "umbra", "violet", "walnut", "yonder", "zephyr", "anchor", "bamboo", "copper", "dragon",
  "eclipse", "fossil", "garnet", "hazel", "igloo", "jasper", "kettle", "lotus", "mango", "nimbus", "otter", "prism", "quill", "ripple", "sparrow", "tulip",
  "acorn", "badger", "biscuit", "blossom", "cobalt", "coral", "crimson", "dune", "echo", "fable", "fern", "galaxy", "ginger", "harvest", "horizon", "indigo",
  "ivory", "juniper", "kayak", "kiwi", "lagoon", "lilac", "magnet", "meteor", "mosaic", "nebula", "noodle", "oasis", "olive", "orchid", "paddle", "panda",
  "parrot", "plume", "pumpkin", "quasar", "radar", "rainbow", "reef", "saddle", "sequoia", "sketch", "sorbet", "tango", "timber", "topaz", "tundra", "valley",
];
const LOWER = "abcdefghijkmnopqrstuvwxyz";
const UPPER = "ABCDEFGHJKLMNPQRSTUVWXYZ";
const DIGITS = "23456789";
const SYMBOLS = "!@#$%^&*-_=+?";

function genPassword(kind: string, len: number) {
  if (kind === "pin") return Array.from({ length: len }, () => String(secureInt(10))).join("");
  if (kind === "memorable") {
    const words = Array.from({ length: len }, () => WORDS[secureInt(WORDS.length)]);
    const cap = secureInt(words.length);
    words[cap] = words[cap][0].toUpperCase() + words[cap].slice(1);
    return `${words.join("-")}${secureInt(10)}`;
  }
  const all = LOWER + UPPER + DIGITS + SYMBOLS;
  for (;;) {
    const p = Array.from({ length: len }, () => all[secureInt(all.length)]).join("");
    if ([LOWER, UPPER, DIGITS, SYMBOLS].every((set) => [...p].some((ch) => set.includes(ch)))) return p;
  }
}

function pwBits(kind: string, len: number) {
  if (kind === "pin") return len * Math.log2(10);
  if (kind === "memorable") return len * Math.log2(WORDS.length) + Math.log2(10) + Math.log2(len);
  return len * Math.log2(LOWER.length + UPPER.length + DIGITS.length + SYMBOLS.length);
}

const PW_LIMITS: Record<string, { min: number; max: number; def: number; unit: string }> = {
  strong: { min: 8, max: 40, def: 16, unit: "chars" },
  memorable: { min: 3, max: 10, def: 6, unit: "words" },
  pin: { min: 4, max: 12, def: 6, unit: "digits" },
};
const PW_SAMPLE: Record<string, string> = { strong: "q7#Lm9-vTz2!Kd4e", memorable: "Comet-velvet-harbor-maple-kiwi-fern7", pin: "482913" };

function PasswordGen({ style, options, setOptions, edit, preview }: LibProps) {
  const kind = style in PW_LIMITS ? style : "strong";
  const lim = PW_LIMITS[kind];
  const len = Math.min(lim.max, Math.max(lim.min, Number(options.length ?? lim.def) || lim.def));
  // Never saved: a fresh password each time the widget is shown.
  const [pw, setPw] = useState(() => (preview ? PW_SAMPLE[kind] : genPassword(kind, len)));
  const [msg, flash] = useFlash();
  const setLen = (n: number) => {
    const next = Math.min(lim.max, Math.max(lim.min, n));
    setOptions({ length: next });
    setPw(genPassword(kind, next));
  };
  const bits = pwBits(kind, len);
  const grade = bits < 40 ? ["Weak", TINT.red] : bits < 64 ? ["Fair", TINT.orange] : bits < 90 ? ["Strong", TINT.yellow] : ["Very strong", TINT.green];
  return (
    <Panel className={`fx-pw fx-pw--${kind}`}>
      <Live edit={edit} className="fx-pw__wrap">
        <button
          type="button"
          className={`fx-pw__value${pw.length > 22 ? " is-long" : ""}`}
          title="Copy"
          onClick={() => {
            if (preview) return;
            copyText(pw);
            flash("Copied to clipboard");
          }}
        >
          {pw}
        </button>
        <div className="fx-pw__meter">
          <span className="fx-pw__bar">
            <span style={{ width: `${Math.min(100, (bits / 110) * 100)}%`, background: grade[1] }} />
          </span>
          <span className="fx-pw__grade" style={{ color: grade[1] }}>
            {msg ?? grade[0]}
          </span>
        </div>
        <div className="fx-pw__ctrl">
          <div className="fx-stepper fx-stepper--tiny">
            <button type="button" onClick={() => setLen(len - 1)}>
              −
            </button>
            <span>
              {len} {lim.unit}
            </span>
            <button type="button" onClick={() => setLen(len + 1)}>
              +
            </button>
          </div>
          <button type="button" className="fx-btn" onClick={() => setPw(genPassword(kind, len))}>
            ↻ New
          </button>
        </div>
      </Live>
    </Panel>
  );
}

// ———————————————————————————————— Counter ————————————————————————————————

function Tally({ n }: { n: number }) {
  const max = 45;
  const groups = Math.ceil(Math.min(n, max) / 5);
  return (
    <span className="fx-tally__marks">
      {Array.from({ length: groups }, (_, g) => {
        const k = Math.min(5, Math.min(n, max) - g * 5);
        return (
          <svg key={g} viewBox="0 0 30 26" className="fx-tally__group">
            {Array.from({ length: Math.min(4, k) }, (_, i) => (
              <line key={i} x1={4 + i * 6.5} y1={3} x2={4 + i * 6.5 + (i % 2 ? 0.6 : -0.4)} y2={23} />
            ))}
            {k === 5 ? <line x1={1} y1={19} x2={27} y2={6} /> : null}
          </svg>
        );
      })}
      {n > max ? <span className="fx-tally__more">+{n - max}</span> : null}
    </span>
  );
}

function Counter({ tileId, style, options, setOptions, edit, preview }: LibProps) {
  const [n, setN] = useSaved<number>(tileId, "count", preview ? (style === "tally" ? 17 : 6) : 0, preview);
  const label = String(options.label ?? (style === "tally" ? "Tally" : "Glasses of water"));
  const goal = Number(options.goal ?? 0) || 0;
  return (
    <Panel className={`fx-count fx-count--${style}`}>
      <Live edit={edit} className="fx-count__wrap">
        <div className="fx-count__head">
          <span className="fx-label lw-ellipsis">{label}</span>
          {goal > 0 ? <span className="lw-chip">{Math.min(100, Math.round((n / goal) * 100))}%</span> : null}
        </div>
        {style === "tally" ? (
          <button type="button" className="fx-tally" onClick={() => setN((p) => p + 1)} title="Add one">
            <Tally n={n} />
            <span className="fx-tally__n">{n}</span>
          </button>
        ) : (
          <div className="fx-count__main">
            <button type="button" className="fx-round" onClick={() => setN((p) => Math.max(0, p - 1))}>
              −
            </button>
            <button type="button" className="fx-count__n" onClick={() => setN((p) => p + 1)}>
              {n}
              {goal > 0 ? <small>/{goal}</small> : null}
            </button>
            <button type="button" className="fx-round fx-round--accent" onClick={() => setN((p) => p + 1)}>
              +
            </button>
          </div>
        )}
        <div className="fx-count__foot">
          {style === "tally" ? (
            <button type="button" className="fx-link" onClick={() => setN((p) => Math.max(0, p - 1))}>
              Undo
            </button>
          ) : null}
          <button type="button" className="fx-link" onClick={() => setN(0)}>
            Reset
          </button>
        </div>
      </Live>
      {edit ? (
        <EditStrip>
          <div className="lw-row">
            <Field label="Label" value={label} onChange={(v) => setOptions({ label: v })} />
            <Field label="Goal" type="number" value={goal ? String(goal) : ""} placeholder="none" onChange={(v) => setOptions({ goal: v })} />
          </div>
        </EditStrip>
      ) : null}
    </Panel>
  );
}

// ———————————————————————————————— Breathing ————————————————————————————————

const BREATH: Record<string, { name: string; phases: [string, number][] }> = {
  box: { name: "Box breathing", phases: [["Breathe in", 4], ["Hold", 4], ["Breathe out", 4], ["Hold", 4]] },
  relax: { name: "4-7-8 relax", phases: [["Breathe in", 4], ["Hold", 7], ["Breathe out", 8]] },
};

function Breathe({ tileId, style, edit, preview }: LibProps) {
  const pat = BREATH[style] ?? BREATH.box;
  const cycle = pat.phases.reduce((a, [, s]) => a + s, 0);
  const [start, setStart] = useState<number | null>(null);
  const [, tick] = useState(0);
  const [sessions, setSessions] = useSaved<number>(tileId, "sessions", preview ? 12 : 0, preview);
  useEffect(() => {
    if (start == null) return;
    const id = window.setInterval(() => tick((x) => x + 1), 250);
    return () => window.clearInterval(id);
  }, [start]);
  let phase = "Tap to begin";
  let left = 0;
  let cycles = 0;
  if (start != null) {
    const t = (Date.now() - start) / 1000;
    cycles = Math.floor(t / cycle);
    let within = t % cycle;
    for (const [name, secs] of pat.phases) {
      if (within < secs) {
        phase = name;
        left = Math.ceil(secs - within);
        break;
      }
      within -= secs;
    }
  }
  const toggle = () => {
    if (start == null) setStart(Date.now());
    else {
      if (Date.now() - start > 30_000) setSessions((p) => p + 1);
      setStart(null);
    }
  };
  return (
    <Panel className={`fx-breathe fx-breathe--${style}${start != null ? " is-on" : ""}`}>
      <Live edit={edit} className="fx-breathe__wrap">
        <button type="button" className="fx-breathe__stage" onClick={toggle} title={start != null ? "Stop" : "Start"}>
          <span className="fx-breathe__halo" />
          <span className="fx-breathe__orb" style={{ animationDuration: `${cycle}s` }} />
          {start != null ? <span className="fx-breathe__count">{left}</span> : null}
        </button>
        <div className="fx-breathe__side">
          <span className="fx-label">{pat.name}</span>
          <span className="fx-breathe__phase">{phase}</span>
          <span className="lw-sub">{start != null ? `Cycle ${cycles + 1}` : `${sessions} session${sessions === 1 ? "" : "s"} done`}</span>
          <button type="button" className={`fx-btn${start != null ? "" : " fx-btn--accent"}`} onClick={toggle}>
            {start != null ? "Stop" : "Start"}
          </button>
        </div>
      </Live>
    </Panel>
  );
}

// ———————————————————————————————— Tic-tac-toe ————————————————————————————————

const LINES = [[0, 1, 2], [3, 4, 5], [6, 7, 8], [0, 3, 6], [1, 4, 7], [2, 5, 8], [0, 4, 8], [2, 4, 6]];
type Cell = "" | "X" | "O";

function winnerOf(b: Cell[]): { who: Cell; line: number[] } | null {
  for (const l of LINES) if (b[l[0]] && b[l[0]] === b[l[1]] && b[l[0]] === b[l[2]]) return { who: b[l[0]], line: l };
  return null;
}
function aiMove(b: Cell[]) {
  const free = b.map((c, i) => (c ? -1 : i)).filter((i) => i >= 0);
  const tryFor = (who: Cell) => free.find((i) => winnerOf(b.map((c, j) => (j === i ? who : c)))?.who === who);
  const win = tryFor("O");
  if (win != null) return win;
  const block = tryFor("X");
  if (block != null) return block;
  if (!b[4]) return 4;
  if (Math.random() < 0.25) return pick(free);
  const corners = [0, 2, 6, 8].filter((i) => !b[i]);
  return corners.length ? pick(corners) : pick(free);
}

function TicTacToe({ tileId, edit, preview }: LibProps) {
  const [board, setBoard] = useState<Cell[]>(preview ? ["X", "O", "", "", "X", "", "O", "", ""] : Array(9).fill(""));
  const [score, setScore] = useSaved(tileId, "ttt", preview ? { w: 3, l: 2, d: 4 } : { w: 0, l: 0, d: 0 }, preview);
  const [thinking, setThinking] = useState(false);
  const timers = useTimers();
  const win = winnerOf(board);
  const full = board.every(Boolean);
  const over = Boolean(win) || full;
  const finish = (b: Cell[]) => {
    const w = winnerOf(b);
    if (w) setScore((p) => (w.who === "X" ? { ...p, w: p.w + 1 } : { ...p, l: p.l + 1 }));
    else if (b.every(Boolean)) setScore((p) => ({ ...p, d: p.d + 1 }));
    return Boolean(w) || b.every(Boolean);
  };
  const play = (i: number) => {
    if (over) {
      setBoard(Array(9).fill(""));
      return;
    }
    if (thinking || board[i]) return;
    const b = board.map((c, j) => (j === i ? "X" : c)) as Cell[];
    setBoard(b);
    if (finish(b)) return;
    setThinking(true);
    timers.after(380, () => {
      const m = aiMove(b);
      const b2 = b.map((c, j) => (j === m ? "O" : c)) as Cell[];
      setBoard(b2);
      setThinking(false);
      finish(b2);
    });
  };
  const status = win ? (win.who === "X" ? "You win! 🎉" : "I win 🤖") : full ? "Draw" : thinking ? "Thinking…" : "Your move";
  return (
    <Panel className="fx-ttt">
      <Live edit={edit} className="fx-ttt__wrap">
        <div className="fx-ttt__board">
          {board.map((c, i) => (
            <button key={i} type="button" className={`fx-ttt__cell${c ? ` is-${c}` : ""}${win?.line.includes(i) ? " is-win" : ""}`} onClick={() => play(i)}>
              {c === "X" ? "✕" : c === "O" ? "◯" : ""}
            </button>
          ))}
        </div>
        <div className="fx-ttt__side">
          <span className="fx-ttt__status">{status}</span>
          <span className="fx-ttt__score">
            <span>
              <b>{score.w}</b> You
            </span>
            <span>
              <b>{score.l}</b> Me
            </span>
            <span>
              <b>{score.d}</b> Draw
            </span>
          </span>
          <button type="button" className="fx-btn" onClick={() => setBoard(Array(9).fill(""))}>
            New game
          </button>
        </div>
      </Live>
    </Panel>
  );
}

// ———————————————————————————————— Memory pairs ————————————————————————————————

const MEM_EMOJI = ["🍓", "🐙", "🚀", "🌵", "🎧", "🦊", "🍩", "⚡️"];
const MEM_COLORS = [TINT.red, TINT.orange, TINT.yellow, TINT.green, TINT.teal, TINT.blue, TINT.purple, TINT.pink];

function newDeck(pairs: number) {
  const d = Array.from({ length: pairs * 2 }, (_, i) => i % pairs);
  for (let i = d.length - 1; i > 0; i--) {
    const j = rnd(i + 1);
    [d[i], d[j]] = [d[j], d[i]];
  }
  return d;
}

function Memory({ tileId, style, size, edit, preview }: LibProps) {
  const pairs = size === "large" || size === "xlarge" ? 8 : 6;
  const [deck, setDeck] = useState<number[]>(() => (preview ? [0, 3, 1, 5, 2, 4, 3, 0, 5, 2, 4, 1, 6, 7, 6, 7].slice(0, pairs * 2) : newDeck(pairs)));
  const [open, setOpen] = useState<number[]>(preview ? [1, 4] : []);
  const [done, setDone] = useState<number[]>(preview ? [0, 7] : []);
  const [moves, setMoves] = useState(preview ? 5 : 0);
  const [best, setBest] = useSaved<Record<string, number>>(tileId, "best", {}, preview);
  const timers = useTimers();
  useEffect(() => {
    if (deck.length !== pairs * 2) {
      setDeck(newDeck(pairs));
      setOpen([]);
      setDone([]);
      setMoves(0);
    }
  }, [pairs, deck.length]);
  const won = done.length === deck.length && deck.length > 0;
  const reset = () => {
    setDeck(newDeck(pairs));
    setOpen([]);
    setDone([]);
    setMoves(0);
  };
  const flip = (i: number) => {
    if (open.length >= 2 || open.includes(i) || done.includes(i)) return;
    const next = [...open, i];
    setOpen(next);
    if (next.length < 2) return;
    const m = moves + 1;
    setMoves(m);
    const [a, b] = next;
    if (deck[a] === deck[b]) {
      const d = [...done, a, b];
      timers.after(250, () => {
        setDone(d);
        setOpen([]);
        if (d.length === deck.length) setBest((p) => ({ ...p, [pairs]: Math.min(p[pairs] ?? Infinity, m) }));
      });
    } else timers.after(750, () => setOpen([]));
  };
  const b = best[pairs];
  return (
    <Panel className={`fx-mem fx-mem--${style}`}>
      <Live edit={edit} className="fx-mem__wrap">
        <div className="fx-mem__head">
          <span className="fx-label">{won ? `Solved in ${moves} moves 🎉` : `Moves ${moves}`}</span>
          <span className="lw-grow" />
          {b ? <span className="lw-sub">Best {b}</span> : null}
          <button type="button" className="fx-icon-btn fx-icon-btn--sm" title="New game" onClick={reset}>
            ↻
          </button>
        </div>
        <div className="fx-mem__grid" style={{ gridTemplateColumns: `repeat(${pairs}, 1fr)` }}>
          {deck.map((v, i) => {
            const up = open.includes(i) || done.includes(i);
            return (
              <button key={i} type="button" className={`fx-mem__card${up ? " is-up" : ""}${done.includes(i) ? " is-done" : ""}`} onClick={() => flip(i)}>
                <span className="fx-mem__back" />
                <span className="fx-mem__front">{style === "colors" ? <i style={{ background: MEM_COLORS[v] }} /> : MEM_EMOJI[v]}</span>
              </button>
            );
          })}
        </div>
      </Live>
    </Panel>
  );
}

// ———————————————————————————————— Sketch pad ————————————————————————————————

const INKS: Record<string, string[]> = {
  chalk: ["#ffffff", "#facc15", "#5aa9ff", "#f472b6"],
  paper: ["#1f2937", "#ef4444", "#2563eb", "#16a34a"],
};

function Sketch({ tileId, style, edit, preview }: LibProps) {
  const kind = style === "paper" ? "paper" : "chalk";
  const inks = INKS[kind];
  const [saved, setSaved] = useSaved<string>(tileId, "sketch", "", preview);
  const [ink, setInk] = useState(0);
  const [eraser, setEraser] = useState(false);
  const canvas = useRef<HTMLCanvasElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const savedRef = useRef(saved);
  savedRef.current = saved;
  const drawing = useRef<{ x: number; y: number } | null>(null);

  // Keep the canvas sharp at its shown size; repaint the saved drawing after a resize.
  useEffect(() => {
    const el = box.current;
    const cv = canvas.current;
    if (!el || !cv) return;
    const paint = () => {
      const dpr = window.devicePixelRatio || 1;
      const w = Math.max(1, Math.round(el.clientWidth * dpr));
      const h = Math.max(1, Math.round(el.clientHeight * dpr));
      if (cv.width === w && cv.height === h) return;
      cv.width = w;
      cv.height = h;
      const ctx = cv.getContext("2d");
      if (!ctx) return;
      if (preview) {
        ctx.strokeStyle = inks[0];
        ctx.lineWidth = 3 * dpr;
        ctx.lineCap = "round";
        ctx.beginPath();
        for (let x = 0; x <= w * 0.8; x += 4) {
          const y = h / 2 + Math.sin(x / (18 * dpr)) * h * 0.22;
          if (x === 0) ctx.moveTo(w * 0.1 + x, y);
          else ctx.lineTo(w * 0.1 + x, y);
        }
        ctx.stroke();
        ctx.fillStyle = inks[1];
        ctx.beginPath();
        ctx.arc(w * 0.82, h * 0.28, 7 * dpr, 0, Math.PI * 2);
        ctx.fill();
        return;
      }
      const url = savedRef.current;
      if (url) {
        const img = new Image();
        img.onload = () => ctx.drawImage(img, 0, 0);
        img.src = url;
      }
    };
    paint();
    const ro = new ResizeObserver(paint);
    ro.observe(el);
    return () => ro.disconnect();
  }, [preview, inks]);

  const pos = (e: RPointerEvent<HTMLCanvasElement>) => {
    const r = e.currentTarget.getBoundingClientRect();
    const dpr = window.devicePixelRatio || 1;
    return { x: (e.clientX - r.left) * dpr, y: (e.clientY - r.top) * dpr };
  };
  const line = (a: { x: number; y: number }, b: { x: number; y: number }) => {
    const ctx = canvas.current?.getContext("2d");
    if (!ctx) return;
    const dpr = window.devicePixelRatio || 1;
    ctx.globalCompositeOperation = eraser ? "destination-out" : "source-over";
    ctx.strokeStyle = inks[ink];
    ctx.lineWidth = (eraser ? 16 : 3) * dpr;
    ctx.lineCap = "round";
    ctx.lineJoin = "round";
    ctx.beginPath();
    ctx.moveTo(a.x, a.y);
    ctx.lineTo(b.x + 0.01, b.y);
    ctx.stroke();
  };
  const down = (e: RPointerEvent<HTMLCanvasElement>) => {
    if (edit || preview) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    const p = pos(e);
    drawing.current = p;
    line(p, p);
  };
  const move = (e: RPointerEvent<HTMLCanvasElement>) => {
    if (!drawing.current) return;
    const p = pos(e);
    line(drawing.current, p);
    drawing.current = p;
  };
  const up = () => {
    if (!drawing.current) return;
    drawing.current = null;
    try {
      setSaved(canvas.current?.toDataURL("image/png") ?? "");
    } catch {
      /* too big to keep */
    }
  };
  const clear = () => {
    const cv = canvas.current;
    cv?.getContext("2d")?.clearRect(0, 0, cv.width, cv.height);
    setSaved("");
  };
  return (
    <Panel className={`fx-sketch fx-sketch--${kind}`}>
      <Live edit={edit} className="fx-sketch__wrap">
        <div className="fx-sketch__board" ref={box}>
          <canvas ref={canvas} onPointerDown={down} onPointerMove={move} onPointerUp={up} onPointerCancel={up} />
          {!saved && !preview ? <span className="fx-sketch__hint">Draw here</span> : null}
        </div>
        <div className="fx-sketch__tools">
          {inks.map((c, i) => (
            <button
              key={c}
              type="button"
              className={`fx-sketch__ink${!eraser && i === ink ? " is-on" : ""}`}
              style={{ background: c }}
              onClick={() => {
                setInk(i);
                setEraser(false);
              }}
            />
          ))}
          <button type="button" className={`fx-sketch__tool${eraser ? " is-on" : ""}`} title="Eraser" onClick={() => setEraser((x) => !x)}>
            ⌫
          </button>
          <button type="button" className="fx-sketch__tool" title="Clear" onClick={clear}>
            ✕
          </button>
        </div>
      </Live>
    </Panel>
  );
}

// ———————————————————————————————— New Year countdown ————————————————————————————————

function NewYear({ style, size, preview }: LibProps) {
  const live = useNow(1000);
  const now = preview ? new Date(2026, 11, 16, 14, 25, 30) : live;
  const year = now.getFullYear();
  const start = new Date(year, 0, 1).getTime();
  const target = new Date(year + 1, 0, 1).getTime();
  const left = Math.max(0, target - now.getTime());
  const done = (now.getTime() - start) / (target - start);
  const d = Math.floor(left / 864e5);
  const h = Math.floor((left % 864e5) / 36e5);
  const m = Math.floor((left % 36e5) / 6e4);
  const s = Math.floor((left % 6e4) / 1000);
  const party = now.getMonth() === 0 && now.getDate() === 1;
  if (party) {
    return (
      <Panel className="fx-ny">
        <div className="lw-center fx-ny__party">
          <span>🎆</span>
          <b>Happy {year}!</b>
        </div>
      </Panel>
    );
  }
  if (style === "ring") {
    const ring = size === "large" || size === "xlarge" ? 118 : 84;
    return (
      <Panel className="fx-ny fx-ny--ring">
        <div className="fx-ny__ringrow">
          <Ring value={done} size={ring} stroke={8} color={TINT.yellow}>
            <span className="fx-ny__pct">{Math.floor(done * 100)}%</span>
          </Ring>
          <div className="fx-ny__info">
            <span className="fx-label">{year} is</span>
            <span className="fx-ny__big">{(done * 100).toFixed(1)}% done</span>
            <span className="lw-sub">
              {d} day{d === 1 ? "" : "s"} to {year + 1} 🎆
            </span>
          </div>
        </div>
      </Panel>
    );
  }
  const units: [number, string][] = [
    [d, "days"],
    [h, "hrs"],
    [m, "min"],
    [s, "sec"],
  ];
  return (
    <Panel className="fx-ny fx-ny--digits">
      <span className="fx-label">Until {year + 1} 🎆</span>
      <div className="fx-ny__tiles">
        {units.map(([v, l]) => (
          <span key={l} className="fx-ny__tile">
            <b>{l === "days" ? v : pad2(v)}</b>
            <small>{l}</small>
          </span>
        ))}
      </div>
    </Panel>
  );
}

// ———————————————————————————————— Quote of the day ————————————————————————————————

const QUOTES: [string, string][] = [
  ["The journey of a thousand miles begins with one step.", "Lao Tzu"],
  ["It does not matter how slowly you go as long as you do not stop.", "Confucius"],
  ["Well done is better than well said.", "Benjamin Franklin"],
  ["Luck is what happens when preparation meets opportunity.", "Seneca"],
  ["Waste no more time arguing what a good man should be. Be one.", "Marcus Aurelius"],
  ["Do what you can, with what you have, where you are.", "Theodore Roosevelt"],
  ["Simplicity is the ultimate sophistication.", "Leonardo da Vinci"],
  ["Nothing is impossible to a willing heart.", "John Heywood"],
  ["Act as if what you do makes a difference. It does.", "William James"],
  ["Go confidently in the direction of your dreams.", "Henry David Thoreau"],
  ["Little by little, one travels far.", "Proverb"],
  ["Fall seven times, stand up eight.", "Japanese proverb"],
  ["Begin, be bold, and venture to be wise.", "Horace"],
  ["Knowing is not enough; we must apply.", "Goethe"],
  ["Whatever you are, be a good one.", "Abraham Lincoln"],
  ["He who has a why to live can bear almost any how.", "Nietzsche"],
  ["Patience is bitter, but its fruit is sweet.", "Rousseau"],
  ["Energy and persistence conquer all things.", "Benjamin Franklin"],
  ["To be prepared is half the victory.", "Cervantes"],
  ["Dwell on the beauty of life.", "Marcus Aurelius"],
  ["The best time to plant a tree was twenty years ago. The second best time is now.", "Proverb"],
  ["Hope is a waking dream.", "Aristotle"],
  ["Keep your face always toward the sunshine.", "Walt Whitman"],
  ["The best way out is always through.", "Robert Frost"],
  ["Well begun is half done.", "Aristotle"],
  ["He who is brave is free.", "Seneca"],
  ["Every day is a new life to a wise man.", "Dale Carnegie"],
  ["What we think, we become.", "Buddha"],
];

function Quote({ tileId, style, edit, preview }: LibProps) {
  const [offset, setOffset] = useSaved<number>(tileId, "offset", 0, preview);
  const idx = ((preview ? 9 : daySeed()) + offset) % QUOTES.length;
  const [text, who] = QUOTES[idx];
  return (
    <Panel className={`fx-quote fx-quote--${style}`}>
      <Live edit={edit} className="fx-quote__wrap">
        <blockquote key={idx} className={`fx-quote__text${text.length > 60 ? " is-long" : ""}`}>
          {text}
        </blockquote>
        <div className="fx-quote__foot">
          <span className="fx-quote__who lw-ellipsis">— {who}</span>
          <button type="button" className="fx-icon-btn fx-icon-btn--sm" title="Another" onClick={() => setOffset((p) => p + 1)}>
            ↻
          </button>
        </div>
      </Live>
    </Panel>
  );
}

// ———————————————————————————————— Fortune cookie ————————————————————————————————

const FORTUNES = [
  "A pleasant surprise is waiting for you.",
  "Your next idea will be a good one. Write it down.",
  "Today is a great day to finish something small.",
  "Someone is quietly grateful you exist.",
  "A short walk will bring a big thought.",
  "The bug you're hunting is in the last place you look.",
  "Good news will travel a long way to reach you.",
  "Your patience is about to pay off.",
  "Say yes to the next small adventure.",
  "What you lost will turn up somewhere unexpected.",
  "A clear desk invites a clear mind.",
  "Laughter is in your near future.",
  "The best snack is the one you share.",
  "An old friend is thinking of you.",
  "Ship it. It's better than you think.",
  "Rest is part of the work.",
  "A new skill is closer than it looks.",
  "Fortune favors the well-hydrated.",
  "Kindness you give returns to you doubled.",
  "Tomorrow's you will thank today's you.",
];

type FortuneState = { text: string; nums: number[] } | null;

function Fortune({ tileId, edit, preview }: LibProps) {
  const [st, setSt] = useSaved<FortuneState>(tileId, "fortune", preview ? { text: FORTUNES[0], nums: [7, 14, 23, 31, 42] } : null, preview);
  const [cracking, setCracking] = useState(false);
  const timers = useTimers();
  const crack = () => {
    if (cracking) return;
    setCracking(true);
    timers.after(550, () => {
      const nums = new Set<number>();
      while (nums.size < 5) nums.add(1 + rnd(49));
      setSt({ text: pick(FORTUNES.filter((f) => f !== st?.text)), nums: [...nums].sort((a, b) => a - b) });
      setCracking(false);
    });
  };
  return (
    <Panel className="fx-fortune">
      <Live edit={edit} className="fx-fortune__wrap">
        <button type="button" className={`fx-fortune__cookie${cracking ? " is-cracking" : ""}`} onClick={crack} title="Open a cookie">
          🥠
        </button>
        <div className="fx-fortune__slip">
          {st && !cracking ? (
            <>
              <span key={st.text} className="fx-fortune__text">
                {st.text}
              </span>
              <span className="fx-fortune__nums">Lucky {st.nums.join(" · ")}</span>
            </>
          ) : (
            <span className="lw-sub">{cracking ? "Cracking…" : "Tap the cookie for your fortune."}</span>
          )}
        </div>
      </Live>
    </Panel>
  );
}

// ———————————————————————————————— Mood ————————————————————————————————

const MOODS = ["😞", "😕", "😐", "🙂", "😄"];
const MOOD_TINT = [TINT.purple, TINT.blue, TINT.teal, TINT.green, TINT.yellow];

function Mood({ tileId, edit, preview }: LibProps) {
  const sample = (() => {
    const o: Record<string, number> = {};
    const d = new Date();
    [3, 4, 2, 3, 4, 1, 3].forEach((v, i) => {
      const x = new Date(d);
      x.setDate(d.getDate() - i);
      o[dayKey(x)] = v;
    });
    return o;
  })();
  const [log, setLog] = useSaved<Record<string, number>>(tileId, "moods", preview ? sample : {}, preview);
  const today = dayKey();
  const week = Array.from({ length: 7 }, (_, i) => {
    const x = new Date();
    x.setDate(x.getDate() - (6 - i));
    return { key: dayKey(x), letter: x.toLocaleDateString([], { weekday: "narrow" }) };
  });
  const cur = log[today];
  return (
    <Panel className="fx-mood">
      <Live edit={edit} className="fx-mood__wrap">
        <span className="fx-label">{cur != null ? "Today you feel" : "How are you today?"}</span>
        <div className="fx-mood__pick">
          {MOODS.map((m, i) => (
            <button key={m} type="button" className={cur === i ? "is-on" : ""} onClick={() => setLog((p) => ({ ...p, [today]: i }))}>
              {m}
            </button>
          ))}
        </div>
        <div className="fx-mood__week">
          {week.map((w) => {
            const v = log[w.key];
            return (
              <span key={w.key} className={`fx-mood__day${w.key === today ? " is-today" : ""}`}>
                <i style={v != null ? { background: MOOD_TINT[v], height: `${30 + v * 17.5}%` } : undefined} />
                <small>{w.letter}</small>
              </span>
            );
          })}
        </div>
      </Live>
    </Panel>
  );
}

// ———————————————————————————————— registry ————————————————————————————————

/** Fun & tools widgets. */
export const WIDGETS: LibWidget[] = [
  {
    id: "fun.calculator",
    label: "Calculator",
    blurb: "A pocket calculator",
    icon: "🧮",
    category: "fun",
    sizes: ["large", "xlarge", "medium"],
    styles: [
      { id: "ios", label: "Classic" },
      { id: "minimal", label: "Minimal" },
    ],
    Component: Calculator,
  },
  {
    id: "fun.converter",
    label: "Unit converter",
    blurb: "Length, weight, temperature and speed",
    icon: "📐",
    category: "fun",
    sizes: ["medium", "large", "small"],
    styles: [
      { id: "length", label: "Length" },
      { id: "weight", label: "Weight" },
      { id: "temp", label: "Temperature" },
      { id: "speed", label: "Speed" },
    ],
    Component: Converter,
  },
  {
    id: "fun.tip",
    label: "Tip & split",
    blurb: "Work out the tip and who pays what",
    icon: "🧾",
    category: "fun",
    sizes: ["medium", "large", "xlarge"],
    styles: [
      { id: "glass", label: "Glass" },
      { id: "receipt", label: "Receipt" },
    ],
    Component: TipSplit,
  },
  {
    id: "fun.dice",
    label: "Dice",
    blurb: "Roll one to three dice",
    icon: "🎲",
    category: "fun",
    sizes: ["small", "medium", "large"],
    styles: [
      { id: "classic", label: "Classic" },
      { id: "neon", label: "Neon" },
    ],
    Component: Dice,
  },
  {
    id: "fun.coin",
    label: "Coin flip",
    blurb: "Heads or tails, with a tally",
    icon: "🪙",
    category: "fun",
    sizes: ["small", "medium"],
    styles: [
      { id: "gold", label: "Gold" },
      { id: "silver", label: "Silver" },
    ],
    Component: CoinFlip,
  },
  {
    id: "fun.decide",
    label: "Decision maker",
    blurb: "Let chance decide",
    icon: "🤔",
    category: "fun",
    sizes: ["small", "medium"],
    styles: [
      { id: "yesno", label: "Yes / No" },
      { id: "list", label: "Pick from a list" },
      { id: "number", label: "Random number" },
    ],
    Component: Decider,
  },
  {
    id: "fun.8ball",
    label: "Magic 8-ball",
    blurb: "Ask a question, shake for an answer",
    icon: "🎱",
    category: "fun",
    sizes: ["small", "medium", "large"],
    Component: EightBall,
  },
  {
    id: "fun.color",
    label: "Colors",
    blurb: "A color of the day and palettes; tap to copy",
    icon: "🎨",
    category: "fun",
    sizes: ["medium", "small", "large"],
    styles: [
      { id: "palette", label: "Palette" },
      { id: "day", label: "Color of the day" },
    ],
    Component: ColorWidget,
  },
  {
    id: "fun.password",
    label: "Password generator",
    blurb: "Made on this computer; tap to copy",
    icon: "🔐",
    category: "fun",
    sizes: ["medium", "small", "large"],
    styles: [
      { id: "strong", label: "Strong" },
      { id: "memorable", label: "Memorable" },
      { id: "pin", label: "PIN" },
    ],
    Component: PasswordGen,
  },
  {
    id: "fun.counter",
    label: "Counter",
    blurb: "Count anything with a tap",
    icon: "🔢",
    category: "fun",
    sizes: ["small", "medium"],
    styles: [
      { id: "big", label: "Big number" },
      { id: "tally", label: "Tally marks" },
    ],
    Component: Counter,
  },
  {
    id: "fun.breathe",
    label: "Breathe",
    blurb: "A guided breathing exercise",
    icon: "🫧",
    category: "fun",
    sizes: ["small", "medium", "large"],
    styles: [
      { id: "box", label: "Box 4-4-4-4" },
      { id: "relax", label: "Relax 4-7-8" },
    ],
    Component: Breathe,
  },
  {
    id: "fun.tictactoe",
    label: "Tic-tac-toe",
    blurb: "Play against the computer",
    icon: "❌",
    category: "fun",
    sizes: ["medium", "large", "small"],
    Component: TicTacToe,
  },
  {
    id: "fun.memory",
    label: "Memory pairs",
    blurb: "Find the matching cards",
    icon: "🃏",
    category: "fun",
    sizes: ["medium", "large", "xlarge"],
    styles: [
      { id: "emoji", label: "Emoji" },
      { id: "colors", label: "Colors" },
    ],
    Component: Memory,
  },
  {
    id: "fun.sketch",
    label: "Sketch pad",
    blurb: "Doodle on your desktop",
    icon: "✏️",
    category: "fun",
    sizes: ["large", "xlarge", "medium"],
    styles: [
      { id: "chalk", label: "Chalkboard" },
      { id: "paper", label: "Paper" },
    ],
    Component: Sketch,
  },
  {
    id: "fun.newyear",
    label: "New Year countdown",
    blurb: "Time left until next year",
    icon: "🎆",
    category: "fun",
    sizes: ["small", "medium", "large"],
    styles: [
      { id: "digits", label: "Countdown" },
      { id: "ring", label: "Year progress" },
    ],
    Component: NewYear,
  },
  {
    id: "fun.quote",
    label: "Quote of the day",
    blurb: "A little motivation each day",
    icon: "💬",
    category: "fun",
    sizes: ["medium", "large", "small"],
    styles: [
      { id: "serif", label: "Serif" },
      { id: "bold", label: "Bold" },
    ],
    Component: Quote,
  },
  {
    id: "fun.fortune",
    label: "Fortune cookie",
    blurb: "Crack one open",
    icon: "🥠",
    category: "fun",
    sizes: ["small", "medium"],
    Component: Fortune,
  },
  {
    id: "fun.mood",
    label: "Mood tracker",
    blurb: "Log how you feel, see your week",
    icon: "🙂",
    category: "fun",
    sizes: ["small", "medium"],
    Component: Mood,
  },
];
