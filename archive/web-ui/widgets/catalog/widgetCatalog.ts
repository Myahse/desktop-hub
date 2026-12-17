import type { DesktopTile, PowerActionId, WidgetModuleKind, WidgetSize } from "@/widgets/types";
import { LIBRARY } from "@/widgets/library";

export type WidgetCategory = "time" | "system" | "productivity" | "media" | "info" | "fun" | "apps";

export interface ModuleCatalogEntry {
  /** Unique gallery id (defaults to kind) */
  id?: string;
  kind: WidgetModuleKind;
  label: string;
  blurb: string;
  category: WidgetCategory;
  icon: string;
  /** Good fit for the Notification Center sidebar stack */
  sidebar: boolean;
  defaultSize?: WidgetSize;
  defaultPowerActions?: PowerActionId[];
  /** Extra settings a new widget of this entry starts with */
  defaultConfig?: Partial<NonNullable<DesktopTile["config"]>>;
  /** Sizes it comes in (library widgets say; others use the gallery's defaults). */
  sizes?: WidgetSize[];
}

const APP_GROUPS: [string, string, string, string][] = [
  ["games", "Games", "Your games, one click away", "🎮"],
  ["browsers", "Browsers", "Every browser you have", "🌐"],
  ["dev", "Dev tools", "Editors, terminals and tools", "💻"],
  ["social", "Social", "Chats and calls", "💬"],
  ["media", "Media apps", "Music and video apps", "🎬"],
  ["creative", "Creative", "Design, photo and video tools", "🎨"],
  ["office", "Office", "Documents, notes and mail", "📄"],
  ["utilities", "Utilities", "Settings and handy tools", "🧰"],
];

export const CONTAINER_SIZES: WidgetSize[] = ["small", "medium", "large", "xlarge"];

export const SIZE_LABELS: Record<WidgetSize, string> = {
  small: "S",
  medium: "M",
  large: "L",
  xlarge: "XL",
};

export const MODULE_CATALOG: ModuleCatalogEntry[] = [
  ...APP_GROUPS.map(
    ([group, label, blurb, icon]): ModuleCatalogEntry => ({
      id: `apps-${group}`,
      kind: "apps",
      label,
      blurb,
      category: "apps",
      icon,
      sidebar: false,
      defaultSize: "medium",
      defaultConfig: { appGroup: group },
    }),
  ),
  {
    id: "apps-custom",
    kind: "apps",
    label: "My apps",
    blurb: "A group of the apps you pick",
    category: "apps",
    icon: "⭐",
    sidebar: false,
    defaultSize: "medium",
    defaultConfig: { appGroup: "custom", appPaths: [] },
  },
  {
    kind: "app",
    label: "Single app",
    blurb: "One app, on its own big tile",
    category: "apps",
    icon: "▢",
    sidebar: false,
    defaultSize: "small",
  },
  {
    kind: "shijima",
    label: "Shijima",
    blurb: "Desktop mascots: switch Momo and friends on",
    category: "fun",
    icon: "🐾",
    sidebar: true,
    defaultSize: "small",
  },
  {
    kind: "clock",
    label: "Clock",
    blurb: "Time and date",
    category: "time",
    icon: "🕐",
    sidebar: true,
    defaultSize: "small",
  },
  {
    kind: "calendar",
    label: "Calendar",
    blurb: "Month at a glance",
    category: "time",
    icon: "📅",
    sidebar: true,
    defaultSize: "small",
  },
  {
    kind: "event",
    label: "Events",
    blurb: "Next on your schedule",
    category: "time",
    icon: "🎂",
    sidebar: true,
    defaultSize: "small",
  },
  {
    kind: "mail",
    label: "Mail",
    blurb: "Latest inbox message",
    category: "productivity",
    icon: "✉️",
    sidebar: true,
    defaultSize: "small",
  },
  {
    kind: "news",
    label: "News",
    blurb: "Top headline",
    category: "productivity",
    icon: "📰",
    sidebar: true,
    defaultSize: "small",
  },
  {
    kind: "stats",
    label: "System",
    blurb: "Live CPU, RAM, GPU — pick a style",
    category: "productivity",
    icon: "📊",
    sidebar: false,
  },
  {
    kind: "music",
    label: "Music",
    blurb: "Now playing",
    category: "media",
    icon: "🎵",
    sidebar: true,
    defaultSize: "small",
  },
  {
    kind: "quote",
    label: "Quote",
    blurb: "Daily words",
    category: "info",
    icon: "💬",
    sidebar: true,
    defaultSize: "small",
  },
  {
    kind: "photo",
    label: "Photo",
    blurb: "Picture frame",
    category: "info",
    icon: "🖼️",
    sidebar: false,
  },
  {
    kind: "icons",
    label: "Desktop Icons",
    blurb: "Your Desktop shortcuts",
    category: "productivity",
    icon: "▦",
    sidebar: false,
  },
  {
    kind: "power",
    label: "Power",
    blurb: "Lock, sleep, sign out — pick the buttons you want",
    category: "productivity",
    icon: "⏻",
    sidebar: false,
    defaultSize: "small",
  },
  {
    id: "power-shutdown",
    kind: "power",
    label: "Shut down",
    blurb: "Turn off this PC",
    category: "productivity",
    icon: "⏻",
    sidebar: false,
    defaultSize: "small",
    defaultPowerActions: ["shutdown"],
  },
  {
    id: "power-sleep",
    kind: "power",
    label: "Sleep",
    blurb: "Put this PC to sleep",
    category: "productivity",
    icon: "💤",
    sidebar: false,
    defaultSize: "small",
    defaultPowerActions: ["sleep"],
  },
  {
    id: "power-restart",
    kind: "power",
    label: "Restart",
    blurb: "Restart this PC",
    category: "productivity",
    icon: "↻",
    sidebar: false,
    defaultSize: "small",
    defaultPowerActions: ["restart"],
  },
];

/** Every look of every library widget becomes its own gallery entry. */
const LIBRARY_ENTRIES: ModuleCatalogEntry[] = LIBRARY.flatMap((w) => {
  const looks = w.styles?.length ? w.styles : [{ id: "default", label: "" }];
  return looks.map((look) => ({
    id: `lib:${w.id}:${look.id}`,
    kind: "lib" as const,
    label: look.label && looks.length > 1 ? `${w.label} · ${look.label}` : w.label,
    blurb: w.blurb,
    category: w.category,
    icon: w.icon,
    sidebar: false,
    defaultSize: w.sizes[0],
    sizes: w.sizes,
    defaultConfig: { libId: w.id, libStyle: look.id, libOptions: { ...(w.defaults ?? {}) } },
  }));
});
MODULE_CATALOG.push(...LIBRARY_ENTRIES);
// the old placeholder Quote and Photo widgets are replaced by the library's (placed ones still work)
for (let i = MODULE_CATALOG.length - 1; i >= 0; i--) {
  if (MODULE_CATALOG[i].kind === "quote" || MODULE_CATALOG[i].kind === "photo") MODULE_CATALOG.splice(i, 1);
}

export const CATEGORY_LABELS: Record<WidgetCategory, string> = {
  time: "Time",
  system: "System",
  productivity: "Productivity",
  media: "Media",
  info: "Info",
  fun: "Fun",
  apps: "Apps",
};

export function moduleEntry(kind: WidgetModuleKind): ModuleCatalogEntry {
  return MODULE_CATALOG.find((w) => w.kind === kind)!;
}
