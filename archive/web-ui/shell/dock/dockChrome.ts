import { api } from "@/lib/api";
import { isBarTheme, isStartColor, type BarThemeId, type StartColorId } from "@/shell/dock/bar/barThemes";

export type DockEdge = "bottom" | "top" | "left" | "right";
export type DockSpan = "floating" | "full";
export type DockSize = "small" | "medium" | "large";

/** Optional chips. The bar is minimal by default, as Lucent Obsidian is. */
export type DockChip = "search" | "calendar" | "system" | "volume" | "tray" | "keyboard" | "status" | "clock";

export const DOCK_CHIPS: { id: DockChip; label: string }[] = [
  { id: "clock", label: "Clock" },
  { id: "tray", label: "Hidden icons" },
  { id: "search", label: "Search" },
  { id: "calendar", label: "Calendar" },
  { id: "system", label: "CPU" },
  { id: "volume", label: "Volume" },
  { id: "keyboard", label: "Keyboard layout" },
  { id: "status", label: "Wi-Fi, sound and battery" },
];

export type DockChrome = {
  edge: DockEdge;
  always: boolean;
  span: DockSpan;
  theme: BarThemeId;
  /** Tint the bar with the colours of the album cover that is playing. */
  ambient: boolean;
  size: DockSize;
  startColor: StartColorId;
  chips: Record<DockChip, boolean>;
  /** Show time-synced lyrics in the floating player (asks lrclib.net). */
  lyrics: boolean;
  /** When always shown, keep the bar's strip free: maximized windows end above it. */
  reserve: boolean;
  /** Live chips on the bar, in order (ids from the bar's live chip catalog). */
  live: string[];
  /** City for the weather chips. */
  liveCity: string;
};

const STORAGE_KEY = "dock-chrome";
const PREFS_KEY = "dock_bar_prefs";

export const DEFAULT_DOCK_CHROME: DockChrome = {
  edge: "bottom",
  always: false,
  span: "floating",
  theme: "obsidian",
  ambient: true,
  size: "medium",
  startColor: "graphite",
  chips: {
    clock: true,
    tray: true,
    search: false,
    calendar: false,
    system: false,
    volume: false,
    keyboard: false,
    status: true,
  },
  lyrics: true,
  reserve: true,
  live: [],
  liveCity: "",
};

function isEdge(value: unknown): value is DockEdge {
  return value === "bottom" || value === "top" || value === "left" || value === "right";
}

function isSpan(value: unknown): value is DockSpan {
  return value === "floating" || value === "full";
}

function isSize(value: unknown): value is DockSize {
  return value === "small" || value === "medium" || value === "large";
}

function bool(value: unknown, fallback: boolean) {
  return typeof value === "boolean" ? value : fallback;
}

export function normalizeDockChrome(value: Partial<DockChrome> | null | undefined): DockChrome {
  const d = DEFAULT_DOCK_CHROME;
  const chips = { ...d.chips };
  for (const { id } of DOCK_CHIPS) chips[id] = bool(value?.chips?.[id], d.chips[id]);
  return {
    edge: isEdge(value?.edge) ? value.edge : d.edge,
    always: bool(value?.always, d.always),
    span: isSpan(value?.span) ? value.span : d.span,
    theme: isBarTheme(value?.theme) ? value.theme : d.theme,
    ambient: bool(value?.ambient, d.ambient),
    size: isSize(value?.size) ? value.size : d.size,
    startColor: isStartColor(value?.startColor) ? value.startColor : d.startColor,
    chips,
    lyrics: bool(value?.lyrics, d.lyrics),
    reserve: bool(value?.reserve, d.reserve),
    live: Array.isArray(value?.live) ? value.live.filter((x): x is string => typeof x === "string").slice(0, 24) : d.live,
    liveCity: typeof value?.liveCity === "string" ? value.liveCity : d.liveCity,
  };
}

export function readDockChrome(): DockChrome {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return DEFAULT_DOCK_CHROME;
    return normalizeDockChrome(JSON.parse(raw) as Partial<DockChrome>);
  } catch {
    return DEFAULT_DOCK_CHROME;
  }
}

export function writeDockChrome(chrome: DockChrome) {
  const next = normalizeDockChrome(chrome);
  localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
  void api.setSetting("dock_edge", next.edge);
  void api.setSetting("dock_always", next.always ? "1" : "0");
  void api.setSetting("dock_span", next.span);
  void api.setSetting(
    PREFS_KEY,
    JSON.stringify({
      theme: next.theme,
      ambient: next.ambient,
      size: next.size,
      startColor: next.startColor,
      chips: next.chips,
      lyrics: next.lyrics,
      reserve: next.reserve,
      live: next.live,
      liveCity: next.liveCity,
    }),
  );
}

/**
 * Applies only what changed between `prev` and `next` on top of `saved` (the latest
 * settings on disk), chip by chip. A page that loaded the settings a while ago then
 * cannot undo changes made since, elsewhere, when it saves one of its own.
 */
export function mergeDockChrome(saved: DockChrome, prev: DockChrome, next: DockChrome): DockChrome {
  const out: DockChrome = { ...saved, chips: { ...saved.chips } };
  for (const key of Object.keys(next) as (keyof DockChrome)[]) {
    if (key === "chips") continue;
    if (JSON.stringify(next[key]) !== JSON.stringify(prev[key])) {
      (out as Record<string, unknown>)[key] = next[key];
    }
  }
  for (const chip of Object.keys(next.chips) as DockChip[]) {
    if (next.chips[chip] !== prev.chips[chip]) out.chips[chip] = next.chips[chip];
  }
  return out;
}

export async function loadDockChrome(): Promise<DockChrome> {
  const cached = readDockChrome();
  try {
    const [edge, always, span, prefsRaw] = await Promise.all([
      api.getSetting("dock_edge"),
      api.getSetting("dock_always"),
      api.getSetting("dock_span"),
      api.getSetting(PREFS_KEY),
    ]);
    let prefs: Partial<DockChrome> = {};
    try {
      prefs = prefsRaw ? (JSON.parse(prefsRaw) as Partial<DockChrome>) : {};
    } catch {
      prefs = {};
    }
    const next = normalizeDockChrome({
      ...cached,
      ...prefs,
      chips: { ...cached.chips, ...(prefs.chips ?? {}) },
      edge: isEdge(edge) ? edge : cached.edge,
      always: always == null ? cached.always : always === "1",
      span: isSpan(span) ? span : cached.span,
    });
    localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
    return next;
  } catch {
    return cached;
  }
}

export function dockIsVertical(edge: DockEdge) {
  return edge === "left" || edge === "right";
}
