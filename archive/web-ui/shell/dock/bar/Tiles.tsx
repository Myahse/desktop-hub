import { useEffect, useMemo, useRef, useState, type CSSProperties, type FormEvent } from "react";
import { api } from "@/lib/api";
import type { DockTrayIcon, EventItem, KeyboardLayouts, SystemControlsSnapshot, SystemStats } from "@/lib/types";
import { BarTile, PopSection, StableValue, type TileToggle } from "@/shell/dock/bar/BarTile";
import { dayKey, eventsOn, nextOccurrence, useNow } from "@/shell/dock/bar/barHooks";
import {
  CheckIcon,
  ChevronLeftIcon,
  ChevronRightIcon,
  ChevronUpIcon,
  ChipIcon,
  KeyboardIcon,
  MuteIcon,
  PlusIcon,
  SidebarIcon,
  VolumeIcon,
} from "@/shell/icons";

type TileBase = { open: boolean; onToggle: TileToggle };

const pct = (v: number | null | undefined) => (v == null || !Number.isFinite(v) ? "–" : `${Math.round(v)}%`);

/* —— Clock —— */

export type QuickTimer = {
  endsAt: number | null;
  minutes: number;
  start: (minutes: number) => void;
  cancel: () => void;
};

/** A countdown that outlives its popover; it notifies when it runs out. */
export function useQuickTimer(): QuickTimer {
  const [endsAt, setEndsAt] = useState<number | null>(null);
  const [minutes, setMinutes] = useState(0);
  useEffect(() => {
    if (endsAt == null) return;
    const timer = window.setTimeout(() => {
      setEndsAt(null);
      void api.sendNotification("Timer done", `Your ${minutes}-minute timer has finished.`);
    }, Math.max(0, endsAt - Date.now()));
    return () => window.clearTimeout(timer);
  }, [endsAt, minutes]);
  return {
    endsAt,
    minutes,
    start: (m) => {
      setMinutes(m);
      setEndsAt(Date.now() + m * 60_000);
    },
    cancel: () => setEndsAt(null),
  };
}

function remaining(endsAt: number, now: number) {
  const s = Math.max(0, Math.ceil((endsAt - now) / 1000));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

export function ClockTile({ open, onToggle, timer }: TileBase & { timer: QuickTimer }) {
  const now = useNow(1000);
  const time = now.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  const date = now.toLocaleDateString([], { day: "2-digit", month: "2-digit", year: "numeric" });
  return (
    <BarTile id="clock" open={open} onToggle={onToggle} label={`${time}, ${date}`} className="bar-tile--stack">
      <span className="bar-clock__time">{time}</span>
      <span className={`bar-clock__date${timer.endsAt ? " is-timer" : ""}`}>
        {timer.endsAt ? `⏱ ${remaining(timer.endsAt, now.getTime())}` : date}
      </span>
    </BarTile>
  );
}

const TIMER_PRESETS = [5, 15, 25];

export function ClockPanel({ timer, onTogglePanel }: { timer: QuickTimer; onTogglePanel: () => void }) {
  const now = useNow(1000);
  const h = now.getHours() % 12;
  const m = now.getMinutes();
  const s = now.getSeconds() + now.getMilliseconds() / 1000;
  const hand = (deg: number) => ({ transform: `rotate(${deg}deg)` }) as CSSProperties;
  return (
    <div className="bar-clock">
      <div className="bar-clock__head">
        <div>
          <p className="bar-clock__big">{now.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit" })}</p>
          <p className="bar-clock__full">
            {now.toLocaleDateString([], { weekday: "long", day: "numeric", month: "long", year: "numeric" })}
          </p>
        </div>
        <div className="bar-analog" aria-hidden="true">
          {Array.from({ length: 12 }, (_, i) => (
            <i key={i} className="bar-analog__tick" style={hand(i * 30)} />
          ))}
          <i className="bar-analog__hand bar-analog__hand--h" style={hand(h * 30 + m * 0.5)} />
          <i className="bar-analog__hand bar-analog__hand--m" style={hand(m * 6 + s * 0.1)} />
          {/* The second hand sweeps on its own; the delay sets where it starts. */}
          <i className="bar-analog__hand bar-analog__hand--s" style={{ animationDelay: `-${s}s` }} />
          <i className="bar-analog__pin" />
        </div>
      </div>
      <PopSection
        title="Timer"
        aside={
          timer.endsAt ? (
            <button type="button" className="bar-link" onClick={timer.cancel}>
              Cancel
            </button>
          ) : null
        }
      >
        {timer.endsAt ? (
          <p className="bar-clock__countdown">{remaining(timer.endsAt, now.getTime())}</p>
        ) : (
          <div className="bar-pills">
            {TIMER_PRESETS.map((minutes) => (
              <button key={minutes} type="button" className="bar-pill" onClick={() => timer.start(minutes)}>
                {minutes} min
              </button>
            ))}
          </div>
        )}
      </PopSection>
      <button type="button" className="bar-row" onClick={onTogglePanel}>
        <SidebarIcon size={16} />
        <span className="bar-row__title">Today and notifications</span>
      </button>
    </div>
  );
}

/* —— Calendar —— */

function relativeDay(day: Date, today: Date) {
  const ms = new Date(day.getFullYear(), day.getMonth(), day.getDate()).getTime() -
    new Date(today.getFullYear(), today.getMonth(), today.getDate()).getTime();
  const days = Math.round(ms / 86_400_000);
  if (days === 0) return "Today";
  if (days === 1) return "Tomorrow";
  if (days < 7) return `In ${days} days`;
  return day.toLocaleDateString([], { day: "numeric", month: "short" });
}

function upcoming(events: EventItem[], from: Date, limit = 6) {
  return events
    .filter((e) => !e.done)
    .map((event) => ({ event, at: nextOccurrence(event, from) }))
    .filter((x): x is { event: EventItem; at: Date } => x.at != null)
    .sort((a, b) => a.at.getTime() - b.at.getTime())
    .slice(0, limit);
}

export function CalendarTile({ open, onToggle, events }: TileBase & { events: EventItem[] }) {
  const now = useNow(60_000);
  const next = upcoming(events, now, 1)[0];
  const weekday = now.toLocaleDateString([], { weekday: "short" }).replace(".", "");
  return (
    <BarTile id="calendar" open={open} onToggle={onToggle} label="Calendar">
      <span className="bar-day" aria-hidden="true">
        <span className="bar-day__wk">{weekday}</span>
        <span className="bar-day__n">{now.getDate()}</span>
      </span>
      <span className="bar-tile__text">
        <span className="bar-tile__title">{next ? next.event.title : "No events"}</span>
        <span className="bar-tile__sub">
          {next ? (
            <>
              {next.at.toLocaleDateString([], { weekday: "short", day: "numeric", month: "short" })}
              <span className={relativeDay(next.at, now) === "Today" ? "bar-soon is-now" : "bar-soon"}>
                {" · "}
                {relativeDay(next.at, now)}
              </span>
            </>
          ) : (
            now.toLocaleDateString([], { weekday: "short", day: "numeric", month: "short" })
          )}
        </span>
      </span>
    </BarTile>
  );
}

export function CalendarPanel({ events, onAdded }: { events: EventItem[]; onAdded: () => void }) {
  const today = useNow(60_000);
  const [month, setMonth] = useState(() => new Date(today.getFullYear(), today.getMonth(), 1));
  const [selected, setSelected] = useState(() => today);
  const [draft, setDraft] = useState("");
  const [saving, setSaving] = useState(false);

  const cells = useMemo(() => {
    // Weeks start on Monday.
    const first = (month.getDay() + 6) % 7;
    const start = new Date(month.getFullYear(), month.getMonth(), 1 - first);
    return Array.from({ length: 42 }, (_, i) => new Date(start.getFullYear(), start.getMonth(), start.getDate() + i));
  }, [month]);

  const weekdays = useMemo(
    () => Array.from({ length: 7 }, (_, i) => new Date(2024, 0, 1 + i).toLocaleDateString([], { weekday: "narrow" })),
    [],
  );

  const dayEvents = eventsOn(events, selected);
  const later = upcoming(events, today, 5);

  const add = async (e: FormEvent) => {
    e.preventDefault();
    const title = draft.trim();
    if (!title || saving) return;
    setSaving(true);
    try {
      await api.upsertEvent({
        id: null,
        eventType: "event",
        title,
        occursOn: dayKey(selected),
        annual: false,
        notifyMinutesBefore: 0,
        done: false,
      });
      setDraft("");
      onAdded();
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="bar-cal">
      <div className="bar-cal__month">
        <div className="bar-cal__head">
          <p className="bar-cal__title">{month.toLocaleDateString([], { month: "long", year: "numeric" })}</p>
          <span className="bar-cal__nav">
            <button type="button" aria-label="Previous month" onClick={() => setMonth(new Date(month.getFullYear(), month.getMonth() - 1, 1))}>
              <ChevronLeftIcon size={14} />
            </button>
            <button
              type="button"
              className="bar-cal__today"
              onClick={() => {
                setMonth(new Date(today.getFullYear(), today.getMonth(), 1));
                setSelected(today);
              }}
            >
              Today
            </button>
            <button type="button" aria-label="Next month" onClick={() => setMonth(new Date(month.getFullYear(), month.getMonth() + 1, 1))}>
              <ChevronRightIcon size={14} />
            </button>
          </span>
        </div>
        <div className="bar-cal__grid" role="grid">
          {weekdays.map((d, i) => (
            <span key={`wd${i}`} className="bar-cal__wd">
              {d}
            </span>
          ))}
          {cells.map((day) => {
            const key = dayKey(day);
            const isToday = key === dayKey(today);
            const isSelected = key === dayKey(selected);
            const has = eventsOn(events, day).length > 0;
            return (
              <button
                key={key}
                type="button"
                className={`bar-cal__day${day.getMonth() !== month.getMonth() ? " is-out" : ""}${isToday ? " is-today" : ""}${isSelected ? " is-selected" : ""}`}
                onClick={() => setSelected(day)}
                aria-label={day.toLocaleDateString([], { weekday: "long", day: "numeric", month: "long" })}
                aria-pressed={isSelected}
              >
                {day.getDate()}
                {has ? <i className="bar-cal__dot" /> : null}
              </button>
            );
          })}
        </div>
      </div>
      <div className="bar-cal__agenda">
        <PopSection title={selected.toLocaleDateString([], { weekday: "long", day: "numeric", month: "long" })}>
          {dayEvents.length ? (
            <ul className="bar-cal__list">
              {dayEvents.map((event) => (
                <li key={event.id} className={`bar-cal__event bar-cal__event--${event.event_type}`}>
                  <i />
                  <span>{event.title}</span>
                </li>
              ))}
            </ul>
          ) : (
            <p className="bar-pop__empty">Nothing on this day.</p>
          )}
          <form className="bar-cal__add" onSubmit={(e) => void add(e)}>
            <input
              value={draft}
              placeholder="Add an event"
              aria-label="New event title"
              onPointerDown={() => void api.shellKeyboardFocus(true).catch(() => undefined)}
              onChange={(e) => setDraft(e.target.value)}
            />
            <button type="submit" aria-label="Add event" disabled={!draft.trim() || saving}>
              <PlusIcon size={14} />
            </button>
          </form>
        </PopSection>
        <PopSection title="Coming up">
          {later.length ? (
            <ul className="bar-cal__list">
              {later.map(({ event, at }) => (
                <li key={`${event.id}-${dayKey(at)}`} className={`bar-cal__event bar-cal__event--${event.event_type}`}>
                  <i />
                  <span>{event.title}</span>
                  <small>{relativeDay(at, today)}</small>
                </li>
              ))}
            </ul>
          ) : (
            <p className="bar-pop__empty">No upcoming events.</p>
          )}
        </PopSection>
      </div>
    </div>
  );
}

/* —— CPU —— */

const SPARK_POINTS = 48;

/** Recent CPU samples, kept while the bar lives so the chart has history. */
export function useCpuHistory(stats: SystemStats | null) {
  const [history, setHistory] = useState<number[]>([]);
  const last = useRef(0);
  useEffect(() => {
    if (!stats) return;
    const now = Date.now();
    if (now - last.current < 1000) return;
    last.current = now;
    setHistory((h) => [...h.slice(-(SPARK_POINTS - 1)), stats.cpu_pct]);
  }, [stats]);
  return history;
}

function Spark({ values, width, height }: { values: number[]; width: number; height: number }) {
  if (values.length < 2) return <svg width={width} height={height} aria-hidden="true" />;
  const step = width / (SPARK_POINTS - 1);
  const offset = (SPARK_POINTS - values.length) * step;
  const pts = values.map((v, i) => `${(offset + i * step).toFixed(1)},${(height - (Math.min(100, v) / 100) * (height - 2) - 1).toFixed(1)}`);
  return (
    <svg className="bar-spark" width={width} height={height} viewBox={`0 0 ${width} ${height}`} aria-hidden="true">
      <polyline points={`${offset},${height} ${pts.join(" ")} ${width},${height}`} className="bar-spark__fill" />
      <polyline points={pts.join(" ")} className="bar-spark__line" />
    </svg>
  );
}

export function SystemTile({ open, onToggle, stats }: TileBase & { stats: SystemStats | null }) {
  return (
    <BarTile id="system" open={open} onToggle={onToggle} label={`CPU ${pct(stats?.cpu_pct)}`} fit="value">
      <ChipIcon size={16} className="bar-accent-icon" />
      <span className="bar-tile__value">
        <StableValue value={pct(stats?.cpu_pct)} widest="100%" />
      </span>
    </BarTile>
  );
}

function gb(bytes: number | null | undefined) {
  if (bytes == null) return "–";
  return `${(bytes / 1024 ** 3).toFixed(bytes > 100 * 1024 ** 3 ? 0 : 1)} GB`;
}

function Meter({ label, value, detail }: { label: string; value: number | null; detail?: string }) {
  const v = value == null ? 0 : Math.min(100, Math.max(0, value));
  return (
    <div className="bar-meter">
      <div className="bar-meter__row">
        <span>{label}</span>
        <span className="bar-meter__value">{value == null ? "–" : `${Math.round(v)}%`}</span>
      </div>
      <span className={`bar-meter__track${v >= 90 ? " is-hot" : v >= 70 ? " is-warm" : ""}`}>
        <i style={{ transform: `scaleX(${v / 100})` }} />
      </span>
      {detail ? <span className="bar-meter__detail">{detail}</span> : null}
    </div>
  );
}

export function SystemPanel({ stats, history }: { stats: SystemStats | null; history: number[] }) {
  const ramPct = stats && stats.ram_total > 0 ? (stats.ram_used / stats.ram_total) * 100 : null;
  const vramPct = stats?.vram_used != null && stats.vram_total ? (stats.vram_used / stats.vram_total) * 100 : null;
  const diskPct = stats?.disk_used != null && stats.disk_total ? (stats.disk_used / stats.disk_total) * 100 : null;
  return (
    <div className="bar-sys">
      <div className="bar-sys__cpu">
        <div>
          <p className="bar-pop__label">CPU</p>
          <p className="bar-sys__big">{pct(stats?.cpu_pct)}</p>
        </div>
        <Spark values={history} width={200} height={44} />
      </div>
      <Meter label="Memory" value={ramPct} detail={stats ? `${gb(stats.ram_used)} of ${gb(stats.ram_total)}` : undefined} />
      {stats?.gpu_pct != null || stats?.gpu_name ? (
        <Meter
          label="GPU"
          value={stats?.gpu_pct ?? null}
          detail={[stats?.gpu_name, stats?.gpu_temp_c != null ? `${Math.round(stats.gpu_temp_c)}°C` : null].filter(Boolean).join(" · ") || undefined}
        />
      ) : null}
      {vramPct != null ? <Meter label="Video memory" value={vramPct} detail={`${gb(stats?.vram_used)} of ${gb(stats?.vram_total)}`} /> : null}
      {diskPct != null ? (
        <Meter label={stats?.disk_label ? `Disk ${stats.disk_label}` : "Disk"} value={diskPct} detail={`${gb(stats?.disk_used)} of ${gb(stats?.disk_total)}`} />
      ) : null}
      {stats?.battery_pct != null ? (
        <Meter label={stats.battery_charging ? "Battery · charging" : "Battery"} value={stats.battery_pct} />
      ) : null}
    </div>
  );
}

/* —— Volume —— */

type VolumeProps = {
  controls: SystemControlsSnapshot | null;
  onVolume: (level: number) => void;
  onMute: (muted: boolean) => void;
};

export function VolumeTile({ open, onToggle, controls, onVolume }: TileBase & VolumeProps) {
  const level = controls ? Math.round(controls.volume * 100) : null;
  const muted = controls?.muted ?? false;
  const lastWheel = useRef(0);
  return (
    <BarTile
      id="volume"
      open={open}
      onToggle={onToggle}
      label={muted ? "Volume muted" : `Volume ${level ?? ""}%`}
      fit="icon"
      className={muted ? "is-muted" : undefined}
      onWheel={(e) => {
        if (!controls) return;
        const now = performance.now();
        // Spinning fast moves twice as far per notch.
        const step = now - lastWheel.current < 60 ? 0.04 : 0.02;
        lastWheel.current = now;
        onVolume(controls.volume + (e.deltaY < 0 ? step : -step));
      }}
    >
      {muted ? <MuteIcon size={17} /> : <VolumeIcon size={17} />}
      <span className="bar-tile__value bar-tile__value--small">
        <StableValue value={level == null ? "–" : `${level}%`} widest="100%" />
      </span>
    </BarTile>
  );
}

export function VolumePanel({ controls, onVolume, onMute }: VolumeProps) {
  const level = controls ? Math.round(controls.volume * 100) : 0;
  const muted = controls?.muted ?? false;
  return (
    <div className="bar-vol">
      <PopSection title="Sound">
        <div className="bar-vol__row">
          <button
            type="button"
            className={`bar-round-btn${muted ? " is-on" : ""}`}
            aria-label={muted ? "Unmute" : "Mute"}
            aria-pressed={muted}
            onClick={() => onMute(!muted)}
          >
            {muted ? <MuteIcon size={16} /> : <VolumeIcon size={16} />}
          </button>
          <input
            className="bar-range"
            type="range"
            min={0}
            max={100}
            value={level}
            aria-label="Volume"
            style={{ "--fill": `${level}%` } as CSSProperties}
            onChange={(e) => onVolume(Number(e.target.value) / 100)}
            onWheel={(e) => onVolume((level + (e.deltaY < 0 ? 2 : -2)) / 100)}
          />
          <span className="bar-vol__value">{level}%</span>
        </div>
      </PopSection>
      <p className="bar-pop__hint">Scroll over the volume chip to change it without opening this.</p>
    </div>
  );
}

/* —— Hidden tray icons —— */

export function TrayTile({ open, onToggle, count }: TileBase & { count: number }) {
  return (
    <BarTile id="tray" open={open} onToggle={onToggle} label={`${count} background apps`} fit="icon" className="bar-tile--chevron">
      <ChevronUpIcon size={17} />
    </BarTile>
  );
}

export function TrayPanel({ icons, onPick }: { icons: DockTrayIcon[]; onPick: () => void }) {
  if (!icons.length) return <p className="bar-pop__empty">No background apps.</p>;
  return (
    <div className="bar-tray">
      {icons.map((tray) => (
        <button
          key={tray.id}
          type="button"
          className="bar-tray__cell"
          title={tray.label}
          aria-label={tray.label}
          onClick={() => {
            void api.clickTrayIcon(tray.toolbarHwnd, tray.buttonIndex);
            onPick();
          }}
        >
          {tray.icon ? <img src={tray.icon} alt="" draggable={false} /> : <span>{tray.label.charAt(0)}</span>}
        </button>
      ))}
    </div>
  );
}

/* —— Keyboard layout —— */

export function KeyboardTile({ open, onToggle, layouts }: TileBase & { layouts: KeyboardLayouts | null }) {
  const current = layouts?.current;
  if (!current) return null;
  return (
    <BarTile id="keyboard" open={open} onToggle={onToggle} label={`Keyboard: ${current.name}`} fit="value">
      <KeyboardIcon size={15} className="bar-muted-icon" />
      <span className="bar-tile__value">{current.short}</span>
    </BarTile>
  );
}

export function KeyboardPanel({
  layouts,
  onPick,
}: {
  layouts: KeyboardLayouts | null;
  onPick: (id: number) => void;
}) {
  if (!layouts?.layouts.length) return <p className="bar-pop__empty">No keyboard layouts found.</p>;
  return (
    <PopSection title="Keyboard">
      <ul className="bar-list" role="radiogroup" aria-label="Keyboard layout">
        {layouts.layouts.map((layout) => {
          const on = layout.id === layouts.current?.id;
          return (
            <li key={layout.id}>
              <button
                type="button"
                role="radio"
                aria-checked={on}
                className={`bar-row${on ? " is-on" : ""}`}
                onClick={() => onPick(layout.id)}
              >
                <span className="bar-row__badge">{layout.short}</span>
                <span className="bar-row__title">{layout.name}</span>
                {on ? <CheckIcon size={14} className="bar-row__check" /> : null}
              </button>
            </li>
          );
        })}
      </ul>
    </PopSection>
  );
}
