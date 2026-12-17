import { useCallback, useEffect, useRef, useState, type KeyboardEvent, type PointerEvent as ReactPointerEvent } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "@/lib/api";
import { DOCK_H, MENUBAR_H, SURFACE_PAD } from "@/widgets/layout/layoutUtils";
import { GlassAppFace } from "@/widgets/ui/GlassAppFace";

/** An app placed on the desktop, on the icon grid. */
type DesktopApp = {
  id: string;
  name: string;
  launch: string | null;
  icon: string | null;
  col: number;
  row: number;
};

/** What the native taskbar sends when an app is dragged off it ("desktop-app-drop"). */
type AppDrop = {
  id: string;
  name: string;
  launch: string | null;
  exe: string;
  icon: string | null;
  /** The pointer, in this window's CSS pixels. */
  x: number;
  y: number;
};

const SETTING = "desktop_apps";
/** One grid cell: the glass tile with room for a two-line name. */
const CELL_W = 96;
const CELL_H = 108;
/** The tile's centre inside its cell (6px above the 62px tile). */
const TILE_CY = 6 + 31;

function gridSize() {
  return {
    cols: Math.max(1, Math.floor((window.innerWidth - SURFACE_PAD * 2) / CELL_W)),
    rows: Math.max(1, Math.floor((window.innerHeight - MENUBAR_H - DOCK_H) / CELL_H)),
  };
}

/** The cell whose tile centre is nearest to (x, y). */
function cellAt(x: number, y: number) {
  const { cols, rows } = gridSize();
  return {
    col: Math.min(cols - 1, Math.max(0, Math.round((x - SURFACE_PAD - CELL_W / 2) / CELL_W))),
    row: Math.min(rows - 1, Math.max(0, Math.round((y - MENUBAR_H - TILE_CY) / CELL_H))),
  };
}

/** The nearest cell to `want` that no other app sits in. */
function freeCell(apps: DesktopApp[], want: { col: number; row: number }, self?: string) {
  const taken = new Set(apps.filter((a) => a.id !== self).map((a) => `${a.col}:${a.row}`));
  if (!taken.has(`${want.col}:${want.row}`)) return want;
  const { cols, rows } = gridSize();
  let best = want;
  let bestD = Infinity;
  for (let row = 0; row < rows; row += 1) {
    for (let col = 0; col < cols; col += 1) {
      if (taken.has(`${col}:${row}`)) continue;
      const d = (col - want.col) ** 2 + (row - want.row) ** 2;
      if (d < bestD) {
        bestD = d;
        best = { col, row };
      }
    }
  }
  return best;
}

function cellPos(app: Pick<DesktopApp, "col" | "row">) {
  return { left: SURFACE_PAD + app.col * CELL_W, top: MENUBAR_H + app.row * CELL_H };
}

type Props = {
  edit: boolean;
  /** Something the desktop must catch clicks for moved, appeared or went away. */
  onShapeChange: (key: string) => void;
};

/**
 * Apps dragged off the taskbar onto the desktop: glass tiles on an invisible grid.
 * Double-click opens; drag to move; drop on the taskbar (or "Remove") takes it off.
 */
export function DesktopApps({ edit, onShapeChange }: Props) {
  const [apps, setApps] = useState<DesktopApp[]>([]);
  const [loaded, setLoaded] = useState(false);
  const [selected, setSelected] = useState<string | null>(null);
  const [dragging, setDragging] = useState<{ id: string; left: number; top: number } | null>(null);
  const [menu, setMenu] = useState<{ id: string; x: number; y: number } | null>(null);
  /** Short-lived animation states: an icon bouncing after a launch, or shrinking away. */
  const [launching, setLaunching] = useState<string | null>(null);
  const [leaving, setLeaving] = useState<Set<string>>(() => new Set());
  const editRef = useRef(edit);
  editRef.current = edit;

  useEffect(() => {
    let alive = true;
    void api
      .getSetting(SETTING)
      .then((raw) => {
        if (!alive) return;
        try {
          const list = raw ? (JSON.parse(raw) as DesktopApp[]) : [];
          setApps(Array.isArray(list) ? list : []);
        } catch {
          setApps([]);
        }
      })
      .catch(() => undefined)
      .finally(() => {
        if (alive) setLoaded(true);
      });
    return () => {
      alive = false;
    };
  }, []);

  useEffect(() => {
    if (!loaded) return;
    void api.setSetting(SETTING, JSON.stringify(apps)).catch(() => undefined);
  }, [apps, loaded]);

  // An app dropped off the taskbar: put it in the nearest free cell (or move it there).
  useEffect(() => {
    let off: (() => void) | undefined;
    let alive = true;
    void listen<AppDrop>("desktop-app-drop", (e) => {
      const drop = e.payload;
      if (!drop.launch) return;
      setApps((prev) => {
        const cell = freeCell(prev, cellAt(drop.x, drop.y), drop.id);
        const rest = prev.filter((a) => a.id !== drop.id);
        return [...rest, { id: drop.id, name: drop.name, launch: drop.launch, icon: drop.icon, ...cell }];
      });
      setSelected(drop.id);
    }).then((fn) => {
      if (alive) off = fn;
      else fn();
    });
    return () => {
      alive = false;
      off?.();
    };
  }, []);

  // Selection and the menu go when the desktop loses the pointer to another window.
  useEffect(() => {
    const clear = () => {
      setSelected(null);
      setMenu(null);
    };
    window.addEventListener("blur", clear);
    return () => window.removeEventListener("blur", clear);
  }, []);

  useEffect(() => {
    if (!menu) return;
    const close = (e: Event) => {
      if (!(e.target as HTMLElement | null)?.closest?.(".desktop-app-menu")) setMenu(null);
    };
    const onKey = (e: globalThis.KeyboardEvent) => {
      if (e.key === "Escape") setMenu(null);
    };
    window.addEventListener("pointerdown", close, true);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("pointerdown", close, true);
      window.removeEventListener("keydown", onKey);
    };
  }, [menu]);

  // Tell the desktop where to catch clicks whenever the icons or the menu change.
  useEffect(() => {
    onShapeChange(`${apps.map((a) => `${a.id}@${a.col},${a.row}`).join("|")}#${menu ? `${menu.x},${menu.y}` : ""}`);
  }, [apps, menu, onShapeChange]);

  const open = useCallback((app: DesktopApp) => {
    void api.activateDockApp(null, app.launch).catch(() => undefined);
    setLaunching(app.id);
    window.setTimeout(() => setLaunching((cur) => (cur === app.id ? null : cur)), 700);
  }, []);

  const remove = useCallback((id: string) => {
    setSelected((s) => (s === id ? null : s));
    setMenu(null);
    // Shrink away first, then drop it from the desktop.
    setLeaving((prev) => new Set(prev).add(id));
    window.setTimeout(() => {
      setApps((prev) => prev.filter((a) => a.id !== id));
      setLeaving((prev) => {
        const next = new Set(prev);
        next.delete(id);
        return next;
      });
    }, 200);
  }, []);

  const onPointerDown = (e: ReactPointerEvent<HTMLButtonElement>, app: DesktopApp) => {
    if (e.button !== 0) return;
    setSelected(app.id);
    setMenu(null);
    const el = e.currentTarget;
    const box = el.getBoundingClientRect();
    const offX = e.clientX - box.left;
    const offY = e.clientY - box.top;
    const startX = e.clientX;
    const startY = e.clientY;
    let moved = false;
    el.setPointerCapture(e.pointerId);
    const move = (ev: PointerEvent) => {
      if (!moved && Math.hypot(ev.clientX - startX, ev.clientY - startY) < 5) return;
      if (!moved) {
        moved = true;
        // Keep the pointer while it travels over parts of the desktop with no widget.
        void api.setPinDrag(true);
      }
      setDragging({ id: app.id, left: ev.clientX - offX, top: ev.clientY - offY });
    };
    const up = (ev: PointerEvent) => {
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerup", up);
      el.removeEventListener("pointercancel", up);
      if (el.hasPointerCapture(ev.pointerId)) el.releasePointerCapture(ev.pointerId);
      if (!moved) return;
      void api.setPinDrag(false);
      setDragging(null);
      if (ev.clientY > window.innerHeight - DOCK_H + 12) {
        // Dropped back on the taskbar: off the desktop.
        remove(app.id);
        return;
      }
      const want = cellAt(ev.clientX - offX + CELL_W / 2, ev.clientY - offY + TILE_CY);
      setApps((prev) => {
        const cell = freeCell(prev, want, app.id);
        return prev.map((a) => (a.id === app.id ? { ...a, ...cell } : a));
      });
    };
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerup", up);
    el.addEventListener("pointercancel", up);
  };

  const onKeyDown = (e: KeyboardEvent<HTMLButtonElement>, app: DesktopApp) => {
    if (e.key === "Enter") open(app);
    if (e.key === "Delete") remove(app.id);
  };

  const menuApp = menu ? apps.find((a) => a.id === menu.id) : undefined;

  return (
    <>
      {apps.map((app) => {
        const isDragging = dragging?.id === app.id;
        const pos = isDragging ? { left: dragging.left, top: dragging.top } : cellPos(app);
        return (
          <button
            key={app.id}
            type="button"
            className={`desktop-app${selected === app.id ? " is-selected" : ""}${isDragging ? " is-dragging" : ""}${
              launching === app.id ? " is-launching" : ""
            }${leaving.has(app.id) ? " is-leaving" : ""}`}
            // Placed with a transform, not left/top: moving it then never re-lays out the page.
            style={{ transform: `translate3d(${pos.left}px, ${pos.top}px, 0)`, width: CELL_W }}
            title={app.name}
            onPointerDown={(e) => onPointerDown(e, app)}
            onDoubleClick={() => open(app)}
            onKeyDown={(e) => onKeyDown(e, app)}
            onContextMenu={(e) => {
              e.preventDefault();
              setSelected(app.id);
              setMenu({ id: app.id, x: e.clientX, y: e.clientY });
            }}
          >
            <GlassAppFace name={app.name} icon={app.icon} />
          </button>
        );
      })}
      {menu && menuApp ? (
        <div className="desktop-app-menu" style={{ left: menu.x, top: menu.y }} role="menu">
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              open(menuApp);
              setMenu(null);
            }}
          >
            Open
          </button>
          <button type="button" role="menuitem" className="is-danger" onClick={() => remove(menuApp.id)}>
            Remove from desktop
          </button>
        </div>
      ) : null}
    </>
  );
}
