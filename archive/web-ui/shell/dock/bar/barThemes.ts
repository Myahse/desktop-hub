import type { CSSProperties } from "react";

/**
 * Taskbar themes. The shell cannot blur the windows behind it, so every theme is a
 * solid (or nearly solid) surface; tiles are the surface lifted a few percent toward
 * white on dark themes and toward black on light ones.
 */
export type BarThemeId =
  | "obsidian"
  | "black"
  | "smoke"
  | "frost"
  | "white"
  | "sand"
  | "cobalt"
  | "purple"
  | "teal"
  | "rose"
  | "orange"
  | "cerulean";

type BarTheme = {
  id: BarThemeId;
  label: string;
  surface: string;
  light: boolean;
  /** Focused-app dot, selected rows, sliders. */
  accent: string;
};

const BLUE = "#0a84ff";

export const BAR_THEMES: BarTheme[] = [
  { id: "obsidian", label: "Obsidian", surface: "#0c0c0e", light: false, accent: BLUE },
  { id: "black", label: "Black", surface: "#000000", light: false, accent: BLUE },
  { id: "smoke", label: "Smoke", surface: "rgba(22, 22, 26, 0.84)", light: false, accent: BLUE },
  { id: "frost", label: "Frost", surface: "#e6e6e6", light: true, accent: BLUE },
  { id: "white", label: "White", surface: "#f7f7f8", light: true, accent: BLUE },
  { id: "sand", label: "Sand", surface: "#e8dfd0", light: true, accent: "#b3562e" },
  { id: "cobalt", label: "Cobalt", surface: "#233c96", light: false, accent: "#ffffff" },
  { id: "purple", label: "Purple", surface: "#451b71", light: false, accent: "#e4b8ff" },
  { id: "teal", label: "Teal", surface: "#2c6d6c", light: false, accent: "#9ff5e8" },
  { id: "rose", label: "Rose", surface: "#d35077", light: false, accent: "#ffffff" },
  { id: "orange", label: "Orange", surface: "#e46731", light: false, accent: "#ffffff" },
  { id: "cerulean", label: "Cerulean", surface: "#137fa8", light: false, accent: "#ffffff" },
];

export function isBarTheme(value: unknown): value is BarThemeId {
  return BAR_THEMES.some((theme) => theme.id === value);
}

export function barTheme(id: BarThemeId): BarTheme {
  return BAR_THEMES.find((theme) => theme.id === id) ?? BAR_THEMES[0];
}

/** The theme as custom properties, set on the taskbar and on its popovers. */
export function barThemeVars(id: BarThemeId): CSSProperties {
  const theme = barTheme(id);
  const text = theme.light ? "#111113" : "#f5f5f7";
  const toward = theme.light ? "black" : "white";
  const translucent = theme.surface.startsWith("rgba");
  // Mixing a translucent surface would make tiles see-through too; use plain veils.
  const card = translucent
    ? "rgba(255, 255, 255, 0.07)"
    : `color-mix(in oklch, ${theme.surface}, ${toward} ${theme.light ? 5 : 8}%)`;
  const cardHover = translucent
    ? "rgba(255, 255, 255, 0.12)"
    : `color-mix(in oklch, ${theme.surface}, ${toward} ${theme.light ? 9 : 14}%)`;
  // Popovers stay opaque: windows behind them would show through otherwise.
  const menu = translucent ? "rgb(28, 28, 32)" : theme.surface;
  return {
    "--bar-surface": theme.surface,
    "--bar-menu": menu,
    "--bar-card": card,
    "--bar-card-hover": cardHover,
    "--bar-text": text,
    "--bar-muted": `color-mix(in srgb, ${text} 66%, transparent)`,
    "--bar-faint": `color-mix(in srgb, ${text} 40%, transparent)`,
    "--bar-track": theme.light ? "rgba(0, 0, 0, 0.1)" : "rgba(255, 255, 255, 0.12)",
    "--bar-rim": theme.light ? "rgba(255, 255, 255, 0.7)" : "rgba(255, 255, 255, 0.1)",
    "--bar-edge": theme.light ? "rgba(0, 0, 0, 0.12)" : "rgba(255, 255, 255, 0.08)",
    "--bar-accent": theme.accent,
    // Pale accents carry the surface colour on top; saturated ones carry white.
    "--bar-on-accent": theme.accent === BLUE || theme.light ? "#ffffff" : theme.surface,
    colorScheme: theme.light ? "light" : "dark",
  } as CSSProperties;
}

/** Colours for the Start button's square, as Lucent offers them. */
export type StartColorId =
  | "graphite"
  | "cream"
  | "orange"
  | "pink"
  | "purple"
  | "blue"
  | "cyan"
  | "teal"
  | "white";

export const START_COLORS: { id: StartColorId; label: string; fill: string | null; light: boolean }[] = [
  // Graphite follows the bar's own tile colour.
  { id: "graphite", label: "Graphite", fill: null, light: false },
  { id: "cream", label: "Cream", fill: "#ece6dc", light: true },
  { id: "orange", label: "Orange", fill: "#e4622c", light: false },
  { id: "pink", label: "Pink", fill: "#d6457a", light: false },
  { id: "purple", label: "Purple", fill: "#5b2a86", light: false },
  { id: "blue", label: "Blue", fill: "#2f52d6", light: false },
  { id: "cyan", label: "Cyan", fill: "#1592b4", light: false },
  { id: "teal", label: "Teal", fill: "#2c6d6c", light: false },
  { id: "white", label: "White", fill: "#f4f4f5", light: true },
];

export function isStartColor(value: unknown): value is StartColorId {
  return START_COLORS.some((c) => c.id === value);
}

export function startColorVars(id: StartColorId): CSSProperties {
  const color = START_COLORS.find((c) => c.id === id) ?? START_COLORS[0];
  if (!color.fill) return {};
  return {
    "--start-fill": color.fill,
    "--start-ink": color.light ? "#1c1c1f" : "#ffffff",
  } as CSSProperties;
}
