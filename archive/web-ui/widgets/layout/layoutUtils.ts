import {
  DEFAULT_POWER_ACTIONS,
  DESKTOP_COLS,
  DESKTOP_ROW_HEIGHT,
  MODULE_LABELS,
  type DesktopLayout,
  type DesktopTile,
  type WidgetModuleKind,
  type WidgetPlacement,
  type WidgetSize,
} from "@/widgets/types";
import { moduleEntry } from "@/widgets/catalog/widgetCatalog";

export const MENUBAR_H = 48;
export const DOCK_H = 88;
export const SURFACE_PAD = 20;
export const WIDGET_GAP = 10;
export const SNAP_PX = 8;
export const MIN_WIDGET_W = 88;
export const MIN_WIDGET_H = 64;

export const SIZE_SPANS: Record<WidgetSize, { colSpan: number; rowSpan: number }> = {
  small: { colSpan: 2, rowSpan: 2 },
  medium: { colSpan: 3, rowSpan: 2 },
  large: { colSpan: 3, rowSpan: 3 },
  xlarge: { colSpan: 4, rowSpan: 3 },
};

export type SurfaceMetrics = {
  width: number;
  pad: number;
  gap: number;
  cellW: number;
  rowH: number;
  menubar: number;
  dock: number;
};

export function getSurfaceMetrics(width = window.innerWidth): SurfaceMetrics {
  const pad = SURFACE_PAD;
  const gap = WIDGET_GAP;
  const innerW = Math.max(320, width - pad * 2);
  const cellW = (innerW - gap * (DESKTOP_COLS - 1)) / DESKTOP_COLS;
  return {
    width,
    pad,
    gap,
    cellW,
    rowH: DESKTOP_ROW_HEIGHT,
    menubar: MENUBAR_H,
    dock: DOCK_H,
  };
}

export function widgetPixelSize(size: WidgetSize, m: SurfaceMetrics) {
  const spans = SIZE_SPANS[size];
  return {
    w: spans.colSpan * m.cellW + (spans.colSpan - 1) * m.gap,
    h: spans.rowSpan * m.rowH + (spans.rowSpan - 1) * m.gap,
  };
}

export function tileDimensions(tile: DesktopTile, m: SurfaceMetrics) {
  if (tile.wPx != null && tile.hPx != null) {
    return { w: tile.wPx, h: tile.hPx };
  }
  return widgetPixelSize(tileSize(tile), m);
}

export function clampDimensions(w: number, h: number, m: SurfaceMetrics) {
  const maxW = Math.max(MIN_WIDGET_W, m.width - m.pad * 2);
  const maxH = Math.max(
    MIN_WIDGET_H,
    window.innerHeight - m.menubar - m.dock - m.pad * 2,
  );
  return {
    w: snapPx(Math.min(maxW, Math.max(MIN_WIDGET_W, w))),
    h: snapPx(Math.min(maxH, Math.max(MIN_WIDGET_H, h))),
  };
}

export function snapPx(value: number) {
  return Math.round(value / SNAP_PX) * SNAP_PX;
}

export function tileSize(tile: DesktopTile): WidgetSize {
  if (tile.size) return tile.size;
  const { colSpan, rowSpan } = tile;
  if (colSpan >= 4 || rowSpan >= 4) return "xlarge";
  if (colSpan >= 3 && rowSpan >= 3) return "large";
  if (colSpan >= 3 || rowSpan >= 3) return "medium";
  return "small";
}

export function tilePlacement(tile: DesktopTile): WidgetPlacement {
  return tile.placement ?? "desktop";
}

export function tileXY(tile: DesktopTile, m: SurfaceMetrics): { x: number; y: number } {
  if (tile.x != null && tile.y != null) {
    return { x: tile.x, y: tile.y };
  }
  const gap = m.gap;
  const x = m.pad + tile.col * (m.cellW + gap);
  const y = m.menubar + m.pad + tile.row * (m.rowH + gap);
  return { x, y };
}

export function xyToColRow(x: number, y: number, m: SurfaceMetrics) {
  const gap = m.gap;
  const col = Math.max(0, Math.round((x - m.pad) / (m.cellW + gap)));
  const row = Math.max(0, Math.round((y - m.menubar - m.pad) / (m.rowH + gap)));
  return { col, row };
}

export function applySize(tile: DesktopTile, size: WidgetSize): DesktopTile {
  const spans = SIZE_SPANS[size];
  const { wPx: _w, hPx: _h, ...rest } = tile;
  return { ...rest, size, colSpan: spans.colSpan, rowSpan: spans.rowSpan };
}

export function applyCustomSize(
  tile: DesktopTile,
  w: number,
  h: number,
  m: SurfaceMetrics,
): DesktopTile {
  const { w: cw, h: ch } = clampDimensions(w, h, m);
  const { x, y } = tileXY(tile, m);
  return clampPosition({ ...tile, wPx: cw, hPx: ch }, x, y, m);
}

export function clampTile(tile: DesktopTile, cols: number): DesktopTile {
  const colSpan = Math.max(1, Math.min(tile.colSpan, cols));
  const col = Math.max(0, Math.min(tile.col, cols - colSpan));
  const row = Math.max(0, tile.row);
  const rowSpan = Math.max(1, tile.rowSpan);
  return { ...tile, col, row, colSpan, rowSpan };
}

export function clampPosition(
  tile: DesktopTile,
  x: number,
  y: number,
  m: SurfaceMetrics,
): DesktopTile {
  const { w, h } = tileDimensions(tile, m);
  const maxX = Math.max(m.pad, m.width - m.pad - w);
  const maxY = Math.max(
    m.menubar + m.pad,
    window.innerHeight - m.pad - m.dock - h,
  );
  const nx = snapPx(Math.min(maxX, Math.max(m.pad, x)));
  const ny = snapPx(Math.min(maxY, Math.max(m.menubar + m.pad, y)));
  const { col, row } = xyToColRow(nx, ny, m);
  return clampTile({ ...tile, x: nx, y: ny, col, row }, DESKTOP_COLS);
}

type CreateContainerOpts = {
  title?: string;
  module?: WidgetModuleKind | null;
  size?: WidgetSize;
  powerActions?: import("@/widgets/types").PowerActionId[];
};

export function createContainer(
  placement: WidgetPlacement,
  m: SurfaceMetrics,
  stackIndex = 0,
  opts: CreateContainerOpts = {},
): DesktopTile {
  const module = opts.module ?? null;
  const size = opts.size ?? (module ? moduleEntry(module).defaultSize : undefined) ?? "small";
  const title = opts.title ?? (module ? MODULE_LABELS[module] : "New widget");
  const tile = applySize(
    {
      id: `container-${Date.now()}`,
      kind: "container",
      col: 0,
      row: 0,
      colSpan: SIZE_SPANS[size].colSpan,
      rowSpan: SIZE_SPANS[size].rowSpan,
      size,
      placement,
      config: {
        title,
        module,
        iconPaths: module === "icons" ? [] : undefined,
        quote: module === "quote" ? "" : undefined,
        photoUrl: module === "photo" ? "" : undefined,
        powerActions:
          module === "power"
            ? opts.powerActions?.length
              ? [...opts.powerActions]
              : [...DEFAULT_POWER_ACTIONS]
            : undefined,
      },
    },
    size,
  );
  const offset = stackIndex * 24;
  return clampPosition(
    tile,
    m.pad + offset,
    m.menubar + m.pad + offset,
    m,
  );
}

/** @deprecated Use createContainer */
export function createWidget(
  _kind: WidgetModuleKind,
  placement: WidgetPlacement,
  m: SurfaceMetrics,
  stackIndex = 0,
) {
  return createContainer(placement, m, stackIndex);
}

type LegacyTile = Omit<DesktopTile, "kind"> & { kind: string };

function migrateLegacyTile(raw: LegacyTile): DesktopTile {
  if (raw.kind === "container") {
    return raw as DesktopTile;
  }
  const legacyKind = raw.kind as WidgetModuleKind;
  const config = raw.config ?? {};
  return {
    ...raw,
    kind: "container",
    config: {
      ...config,
      title: config.title ?? MODULE_LABELS[legacyKind] ?? "Widget",
      module: legacyKind,
    },
  };
}

export function normalizeLayout(layout: DesktopLayout, width = window.innerWidth): DesktopLayout {
  const m = getSurfaceMetrics(width);
  return {
    ...layout,
    tiles: (layout.tiles as LegacyTile[]).map((raw) => {
      const tile = migrateLegacyTile(raw);
      const hasCustom = tile.wPx != null && tile.hPx != null;
      const size = tileSize(tile);
      const placement = tilePlacement(tile);
      const sized = hasCustom ? { ...tile, placement } : applySize({ ...tile, placement }, size);
      const { x, y } = tileXY(sized, m);
      if (hasCustom && tile.wPx != null && tile.hPx != null) {
        return clampPosition({ ...sized, wPx: tile.wPx, hPx: tile.hPx }, x, y, m);
      }
      return clampPosition(sized, x, y, m);
    }),
  };
}

export function desktopTiles(layout: DesktopLayout): DesktopTile[] {
  return layout.tiles.filter((t) => tilePlacement(t) === "desktop");
}

export function sidebarTiles(layout: DesktopLayout): DesktopTile[] {
  return layout.tiles.filter((t) => tilePlacement(t) === "sidebar");
}

export function updateContainerConfig(
  tile: DesktopTile,
  patch: Partial<NonNullable<DesktopTile["config"]>>,
): DesktopTile {
  return {
    ...tile,
    config: { ...(tile.config ?? {}), ...patch },
  };
}

