import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { api } from "@/lib/api";
import type { DesktopIconItem } from "@/lib/types";
import { GlassAppFace } from "@/widgets/ui/GlassAppFace";

const GLYPH: Record<string, string> = {
  folder: "📁",
  shortcut: "🔗",
  app: "⚙️",
  image: "🖼️",
  audio: "🎵",
  video: "🎬",
  pdf: "📕",
  doc: "📄",
  archive: "🗜️",
  file: "📄",
};

type Props = {
  paths?: string[];
  edit?: boolean;
  picking?: boolean;
  onPathsChange?: (paths: string[]) => void;
};

async function loadArtwork(items: DesktopIconItem[]) {
  const out: Record<string, string> = {};
  const queue = [...items];
  const workers = Array.from({ length: Math.min(4, queue.length || 1) }, async () => {
    while (queue.length > 0) {
      const item = queue.shift();
      if (!item) break;
      try {
        const icon = await api.getDesktopIcon(item.path, item.kind);
        if (icon) out[item.path] = icon;
      } catch {
        /* glyph fallback */
      }
    }
  });
  await Promise.all(workers);
  return out;
}

function bestIconGrid(width: number, height: number, count: number) {
  if (count <= 0 || width <= 0 || height <= 0) {
    return { cols: 1, rows: 1, cell: 48, icon: 32 };
  }
  let best = { cols: 1, rows: count, cell: 0, icon: 24 };
  for (let cols = 1; cols <= count; cols += 1) {
    const rows = Math.ceil(count / cols);
    const cellW = width / cols;
    const cellH = height / rows;
    const cell = Math.min(cellW, cellH);
    if (cell > best.cell) {
      best = { cols, rows, cell, icon: Math.max(20, Math.floor(cell * 0.72)) };
    }
  }
  return best;
}

export function IconsTile({ paths = [], edit = false, picking = false, onPathsChange }: Props) {
  const [allIcons, setAllIcons] = useState<DesktopIconItem[]>([]);
  const [artwork, setArtwork] = useState<Record<string, string>>({});
  const [broken, setBroken] = useState<Set<string>>(() => new Set());
  const [loading, setLoading] = useState(true);
  const gridRef = useRef<HTMLDivElement>(null);
  const [grid, setGrid] = useState({ cols: 3, icon: 36 });
  /** Glass tiles shrink (down to 60%) so every one fits the widget, names included. */
  const [glassScale, setGlassScale] = useState(1);

  const selectedSet = useMemo(() => new Set(paths), [paths]);

  const markBroken = useCallback((path: string) => {
    setBroken((prev) => {
      const next = new Set(prev);
      next.add(path);
      return next;
    });
  }, []);

  useEffect(() => {
    let alive = true;
    void (async () => {
      try {
        const list = await api.listDesktopIcons();
        if (!alive) return;
        setAllIcons(list);
        setLoading(false);
        if (list.length > 0) {
          const art = await loadArtwork(list);
          if (alive) setArtwork(art);
        }
      } catch {
        if (alive) {
          setAllIcons([]);
          setLoading(false);
        }
      }
    })();
    return () => {
      alive = false;
    };
  }, []);

  const togglePath = useCallback(
    (path: string) => {
      if (!onPathsChange) return;
      const next = new Set(selectedSet);
      if (next.has(path)) next.delete(path);
      else next.add(path);
      onPathsChange([...next]);
    },
    [onPathsChange, selectedSet],
  );

  const displayIcons = useMemo(() => {
    if (picking) return allIcons;
    if (paths.length === 0) return [];
    const wanted = new Set(paths);
    return allIcons.filter((item) => wanted.has(item.path));
  }, [allIcons, paths, picking]);

  const iconCount = picking ? allIcons.length : displayIcons.length;

  useLayoutEffect(() => {
    const el = gridRef.current;
    if (!el) return;
    const sync = () => {
      const { width, height } = el.getBoundingClientRect();
      const layout = bestIconGrid(width, height, iconCount);
      setGrid({ cols: layout.cols, icon: layout.icon });
      let scale = 1;
      while (scale > 0.6) {
        const cols = Math.max(1, Math.floor(width / (96 * scale)));
        if (Math.ceil(iconCount / cols) * 104 * scale <= height) break;
        scale -= 0.05;
      }
      setGlassScale(Math.max(0.6, scale));
    };
    sync();
    const ro = new ResizeObserver(sync);
    ro.observe(el);
    return () => ro.disconnect();
  }, [iconCount, picking]);

  if (loading) {
    return <p className="dt-muted">Loading shortcuts…</p>;
  }

  if (allIcons.length === 0) {
    return (
      <div className="dt-icons-empty">
        <p className="dt-muted">No shortcuts on your Desktop folder.</p>
        <p className="dt-muted">Add shortcuts in Windows, then pick them here.</p>
      </div>
    );
  }

  const gridStyle = {
    gridTemplateColumns: `repeat(${grid.cols}, minmax(0, 1fr))`,
    ["--icon-size" as string]: `${grid.icon}px`,
  };

  if (picking) {
    return (
      <div className="dt-icons dt-icons--picker">
        <header className="dt-icons__head">
          <span className="dt-kicker">Pick shortcuts</span>
          <strong>{selectedSet.size} selected</strong>
        </header>
        <p className="dt-icons__hint">Tap icons to add or remove from this widget.</p>
        <div ref={gridRef} className="dt-icons__grid" style={gridStyle}>
          {allIcons.map((item) => {
            const src = artwork[item.path];
            const showImg = Boolean(src) && !broken.has(item.path);
            const isOn = selectedSet.has(item.path);
            return (
              <button
                key={item.path}
                type="button"
                className={`dt-icons__item${isOn ? " is-selected" : ""}`}
                title={item.path}
                onClick={(e) => {
                  e.stopPropagation();
                  togglePath(item.path);
                }}
              >
                {showImg ? (
                  <img
                    className="dt-icons__img"
                    src={src}
                    alt=""
                    draggable={false}
                    onError={() => markBroken(item.path)}
                  />
                ) : (
                  <span className="dt-icons__glyph">{GLYPH[item.kind] ?? "📄"}</span>
                )}
                <span className="dt-icons__label">{item.name}</span>
              </button>
            );
          })}
        </div>
      </div>
    );
  }

  if (displayIcons.length === 0) {
    // Nothing picked: only edit mode says so; on the desktop the widget stays empty.
    return edit ? (
      <div className="dt-icons-empty">
        <p className="dt-muted">Use “Pick icons” below to choose shortcuts for this widget.</p>
      </div>
    ) : null;
  }

  return (
    <div
      ref={gridRef}
      className="dt-icons dt-icons--widget dt-icons--glass dt-icons__grid"
      style={{ ["--glass-scale" as string]: glassScale }}
    >
      {displayIcons.map((item) => (
        // The same glass tiles as apps dragged off the taskbar, name underneath.
        <button
          key={item.path}
          type="button"
          className="dt-icons__item dt-icons__item--glass"
          title={item.path}
          onClick={() => void api.openDesktopItem(item.path).catch(() => {})}
        >
          <GlassAppFace
            name={item.name.replace(/\.(lnk|url)$/i, "")}
            icon={broken.has(item.path) ? null : artwork[item.path]}
            glyph={GLYPH[item.kind] ?? "📄"}
          />
        </button>
      ))}
    </div>
  );
}
