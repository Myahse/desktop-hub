import { useEffect, useMemo, useRef, useState } from "react";
import type { useDesktopData } from "@/widgets/state/useDesktopData";
import type { DesktopTile, PowerActionId, WidgetModuleKind, WidgetSize } from "@/widgets/types";
import { CATEGORY_LABELS, MODULE_CATALOG, type ModuleCatalogEntry, type WidgetCategory } from "@/widgets/catalog/widgetCatalog";
import { renderWidget } from "@/widgets/ui/renderWidget";
import { getSurfaceMetrics, widgetPixelSize } from "@/widgets/layout/layoutUtils";

export type GalleryAdd = {
  module: WidgetModuleKind;
  size: WidgetSize;
  title: string;
  powerActions?: PowerActionId[];
  config?: Partial<NonNullable<DesktopTile["config"]>>;
  /** Where it was dropped on the desktop (screen px), if dragged out. */
  at?: { x: number; y: number };
};

type Props = {
  data: ReturnType<typeof useDesktopData>;
  onAdd: (add: GalleryAdd) => void;
  onClose: () => void;
};

/** Which sizes each kind of widget comes in. */
function sizesFor(e: ModuleCatalogEntry): WidgetSize[] {
  if (e.sizes?.length) return e.sizes;
  switch (e.kind) {
    case "power":
    case "shijima":
    case "app":
    case "clock":
    case "calendar":
      return ["small", "medium"];
    case "icons":
      return ["medium", "large"];
    default:
      return ["small", "medium", "large"];
  }
}

const SIZE_NAMES: Record<WidgetSize, string> = { small: "Small", medium: "Medium", large: "Large", xlarge: "Extra large" };
const DRAG_TYPE = "application/x-desktop-widget";
/** Previews are a little smaller than life, like macOS. */
const PREVIEW_SCALE = 0.78;
const idOf = (e: ModuleCatalogEntry) => e.id ?? e.kind;

/** A stand-in tile, so the gallery shows the real widget with live data. */
function sample(e: ModuleCatalogEntry, size: WidgetSize): DesktopTile {
  return {
    id: `gallery-${idOf(e)}-${size}`,
    kind: "container",
    col: 0,
    row: 0,
    colSpan: 1,
    rowSpan: 1,
    size,
    placement: "desktop",
    config: { module: e.kind, title: e.label, powerActions: e.defaultPowerActions, ...e.defaultConfig },
  };
}

/**
 * The widget gallery, like macOS: a sheet docked at the bottom of the screen (the desktop
 * stays in view above it). Every widget is in one scroll, grouped by type, each in its
 * sizes and live; the list on the left jumps to a type. Click a widget to add it, or
 * drag it up onto the desktop.
 */
export function MacWidgetGallery({ data, onAdd, onClose }: Props) {
  const [query, setQuery] = useState("");
  const [current, setCurrent] = useState<WidgetCategory>("time");
  const [dragging, setDragging] = useState(false);
  const [added, setAdded] = useState<string | null>(null);
  const metrics = useMemo(() => getSurfaceMetrics(), []);
  const scrollRef = useRef<HTMLDivElement>(null);

  // the categories, in gallery order, with how many widgets each has
  const categories = useMemo(() => {
    const order: WidgetCategory[] = ["time", "system", "productivity", "info", "media", "fun", "apps"];
    return order
      .map((c) => ({ id: c, label: CATEGORY_LABELS[c], count: MODULE_CATALOG.filter((e) => e.category === c).length }))
      .filter((c) => c.count > 0);
  }, []);
  const CAT_ICONS: Record<WidgetCategory, string> = { time: "🕒", system: "🖥️", productivity: "✅", info: "🌤️", media: "🎵", fun: "🎲", apps: "🧩" };

  // one category at a time (live previews are not free); search looks everywhere
  const list = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (q) return MODULE_CATALOG.filter((e) => e.label.toLowerCase().includes(q) || e.blurb.toLowerCase().includes(q)).slice(0, 40);
    return MODULE_CATALOG.filter((e) => e.category === current);
  }, [query, current]);

  useEffect(() => {
    scrollRef.current?.scrollTo({ top: 0 });
  }, [current, query]);

  const add = (e: ModuleCatalogEntry, size: WidgetSize, at?: { x: number; y: number }) => {
    onAdd({ module: e.kind, size, title: e.label, powerActions: e.defaultPowerActions, config: e.defaultConfig, at });
    setAdded(`${idOf(e)}-${size}`);
    window.setTimeout(() => setAdded(null), 900);
  };

  return (
    <div
      className={`mwg-layer${dragging ? " is-dragging" : ""}`}
      onDragOver={(ev) => {
        if (ev.dataTransfer.types.includes(DRAG_TYPE)) ev.preventDefault();
      }}
      onDrop={(ev) => {
        const raw = ev.dataTransfer.getData(DRAG_TYPE);
        if (!raw) return;
        ev.preventDefault();
        const { id, size } = JSON.parse(raw) as { id: string; size: WidgetSize };
        const entry = MODULE_CATALOG.find((e) => idOf(e) === id);
        if (entry) add(entry, size, { x: ev.clientX, y: ev.clientY });
        setDragging(false);
      }}
      onKeyDown={(ev) => {
        if (ev.key === "Escape") onClose();
      }}
      onClick={(ev) => {
        // a click on the desktop above the sheet closes it
        if (ev.target === ev.currentTarget) onClose();
      }}
    >
      <div className="mwg-sheet" role="dialog" aria-label="Widgets">
        <aside className="mwg-side">
          <div className="mwg-search">
            <svg viewBox="0 0 16 16" aria-hidden="true">
              <circle cx="7" cy="7" r="4.6" />
              <path d="M10.5 10.5 14 14" />
            </svg>
            <input placeholder="Search Widgets" value={query} autoFocus onChange={(ev) => setQuery(ev.target.value)} />
          </div>
          <nav className="mwg-apps">
            {categories.map((c) => (
              <button
                key={c.id}
                type="button"
                className={`mwg-app${!query && current === c.id ? " is-on" : ""}`}
                onClick={() => {
                  setQuery("");
                  setCurrent(c.id);
                }}
              >
                <span className="mwg-app__icon">{CAT_ICONS[c.id]}</span>
                <span className="mwg-app__name">{c.label}</span>
                <span className="mwg-app__count">{c.count}</span>
              </button>
            ))}
          </nav>
        </aside>

        <div className="mwg-main">
          <div className="mwg-scroll" ref={scrollRef}>
            {list.length === 0 ? <p className="mwg-none">No widgets match “{query}”.</p> : null}
            {list.map((e) => (
              <section key={idOf(e)} className="mwg-group" data-id={idOf(e)}>
                <header className="mwg-group__head">
                  <span className="mwg-app__icon">{e.icon}</span>
                  <div>
                    <h3>{e.label}</h3>
                    <p>{e.blurb}</p>
                  </div>
                </header>
                <div className="mwg-row">
                  {sizesFor(e).map((size) => {
                    const px = widgetPixelSize(size, metrics);
                    const w = px.w * PREVIEW_SCALE;
                    const h = px.h * PREVIEW_SCALE;
                    const key = `${idOf(e)}-${size}`;
                    return (
                      <figure key={size} className="mwg-item">
                        <div
                          role="button"
                          tabIndex={0}
                          className={`mwg-card${added === key ? " is-added" : ""}`}
                          style={{ width: w, height: h }}
                          title={`Add ${SIZE_NAMES[size].toLowerCase()} ${e.label}`}
                          draggable
                          onClick={() => add(e, size)}
                          onKeyDown={(ev) => {
                            if (ev.key === "Enter" || ev.key === " ") add(e, size);
                          }}
                          onDragStart={(ev) => {
                            ev.dataTransfer.setData(DRAG_TYPE, JSON.stringify({ id: idOf(e), size }));
                            ev.dataTransfer.effectAllowed = "copy";
                            window.setTimeout(() => setDragging(true), 0);
                          }}
                          onDragEnd={() => setDragging(false)}
                        >
                          <span className="mwg-card__live desktop__widget" style={{ width: px.w, height: px.h, transform: `scale(${PREVIEW_SCALE})` }}>
                            <span className="desktop__widget-body">{renderWidget(sample(e, size), data)}</span>
                          </span>
                          <span className="mwg-card__plus" aria-hidden="true">
                            +
                          </span>
                          <span className="mwg-card__done" aria-hidden="true">
                            ✓
                          </span>
                        </div>
                        <figcaption>{SIZE_NAMES[size]}</figcaption>
                      </figure>
                    );
                  })}
                </div>
              </section>
            ))}
          </div>
          <footer className="mwg-foot">
            <span>Click a widget to add it, or drag it onto your desktop.</span>
            <button type="button" className="mwg-done" onClick={onClose}>
              Done
            </button>
          </footer>
        </div>
      </div>
    </div>
  );
}
