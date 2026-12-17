import type { ComponentType } from "react";
import type { useDesktopData } from "@/widgets/state/useDesktopData";
import type { WidgetSize } from "@/widgets/types";

/** The gallery's sections for library widgets. */
export type LibCategory = "time" | "system" | "productivity" | "info" | "fun" | "media";

/** A widget's own settings, saved with the tile (a city, a date, a list…). */
export type LibOptions = Record<string, unknown>;

/** What a library widget gets to draw itself. */
export interface LibProps {
  /** The tile's id: a key for anything the widget keeps (to-dos, notes…). */
  tileId: string;
  /** Live desktop data: clock (ticks each second), system stats, music, mail, news. */
  data: ReturnType<typeof useDesktopData>;
  size: WidgetSize;
  /** Which look was picked (one of the widget's `styles`, or "default"). */
  style: string;
  options: LibOptions;
  /** Save settings (merged into the saved ones). */
  setOptions: (patch: LibOptions) => void;
  /** True while editing widgets: show settings, don't act on clicks. */
  edit: boolean;
  /** True when drawn as a preview in the gallery: use sample data, never ask for input. */
  preview: boolean;
}

export interface LibStyle {
  id: string;
  label: string;
}

/** One widget in the library. Each style shows as its own entry in the gallery. */
export interface LibWidget {
  /** Unique, stable id (saved in layouts): "category.name", e.g. "time.world-clock". */
  id: string;
  label: string;
  /** One short line for the gallery. */
  blurb: string;
  /** An emoji for the gallery list. */
  icon: string;
  category: LibCategory;
  /** Sizes it comes in (first is the default). */
  sizes: WidgetSize[];
  /** Different looks; each becomes a gallery entry ("Clock · Flip"). */
  styles?: LibStyle[];
  /** Settings a new widget starts with. */
  defaults?: LibOptions;
  Component: ComponentType<LibProps>;
}
