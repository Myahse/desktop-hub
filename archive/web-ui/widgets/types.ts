export type WidgetModuleKind =
  | "clock"
  | "stats"
  | "music"
  | "mail"
  | "news"
  | "calendar"
  | "event"
  | "quote"
  | "photo"
  | "icons"
  | "power"
  | "shijima"
  | "apps"
  | "app"
  /** A widget from the library (src/widgets/library): config.libId says which. */
  | "lib";

export type PowerActionId = "lock" | "sleep" | "logout" | "restart" | "shutdown";

export const POWER_ACTION_META: Record<
  PowerActionId,
  { label: string; short: string; danger?: boolean }
> = {
  lock: { label: "Lock", short: "Lock" },
  sleep: { label: "Sleep", short: "Sleep" },
  logout: { label: "Sign out", short: "Out" },
  restart: { label: "Restart", short: "Restart" },
  shutdown: { label: "Shut down", short: "Off", danger: true },
};

export const ALL_POWER_ACTIONS: PowerActionId[] = [
  "lock",
  "sleep",
  "logout",
  "restart",
  "shutdown",
];

export const DEFAULT_POWER_ACTIONS: PowerActionId[] = ["lock", "sleep", "logout"];

/** @deprecated Legacy alias — tiles are containers; use WidgetModuleKind for inner content. */
export type DesktopTileKind = WidgetModuleKind | "container";

export type WidgetSize = "small" | "medium" | "large" | "xlarge";
export type WidgetPlacement = "desktop" | "sidebar";

export type StatsDisplayStyle = "dial" | "bar" | "compact" | "glass" | "minimal" | "terminal";

export const STATS_STYLE_LABELS: Record<StatsDisplayStyle, string> = {
  dial: "Dial",
  bar: "Bars",
  compact: "Compact",
  glass: "Glass",
  minimal: "Minimal",
  terminal: "Terminal",
};

export interface DesktopTile {
  id: string;
  kind: "container";
  col: number;
  row: number;
  colSpan: number;
  rowSpan: number;
  size?: WidgetSize;
  placement?: WidgetPlacement;
  /** Pixel position on desktop surface */
  x?: number;
  y?: number;
  /** Custom pixel size — overrides preset S/M/L/XL when set */
  wPx?: number;
  hPx?: number;
  /** Tiles with the same groupId move together in edit mode */
  groupId?: string;
  config?: {
    title?: string;
    module?: WidgetModuleKind | null;
    /** Desktop shortcut paths shown when module is "icons" */
    iconPaths?: string[];
    quote?: string;
    photoUrl?: string;
    /** System widget display style */
    statsStyle?: StatsDisplayStyle;
    /** Power widget — which actions to show */
    powerActions?: PowerActionId[];
    /** App group: a type (games, browsers, dev, social, media, creative, office, utilities) or "custom" */
    appGroup?: string;
    /** Apps picked by hand (custom group) */
    appPaths?: string[];
    /** The one app of a single-app widget */
    appPath?: string;
    /** App group widgets: a grid of big icons, or a Dock-like shelf. */
    appLayout?: "grid" | "dock";
    /** Library widget: which one, which look, and its own settings. */
    libId?: string;
    libStyle?: string;
    libOptions?: Record<string, unknown>;
  };
}

export interface DesktopLayout {
  cols: number;
  rowHeight: number;
  tiles: DesktopTile[];
}

export const DESKTOP_COLS = 12;
export const DESKTOP_ROW_HEIGHT = 56;

export const MODULE_LABELS: Record<WidgetModuleKind, string> = {
  clock: "Clock",
  stats: "System",
  music: "Music",
  mail: "Mail",
  news: "News",
  calendar: "Calendar",
  event: "Events",
  quote: "Quote",
  photo: "Photo",
  icons: "Desktop Icons",
  power: "Power",
  shijima: "Shijima",
  apps: "Apps",
  app: "App",
  lib: "Widget",
};
