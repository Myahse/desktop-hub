import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { emit, listen } from "@tauri-apps/api/event";
import { applyGlass } from "@/lib/nativeWindow";
import {
  type DesktopTile,
  type WidgetSize,
} from "@/widgets/types";
import { useDesktopData } from "@/widgets/state/useDesktopData";
import { useDesktopLayout } from "@/widgets/layout/useDesktopLayout";
import {
  applyCustomSize,
  applySize,
  clampPosition,
  createContainer,
  desktopTiles,
  getSurfaceMetrics,
  tileDimensions,
  tileXY,
  updateContainerConfig,
  type SurfaceMetrics,
} from "@/widgets/layout/layoutUtils";
import { api } from "@/lib/api";
import { renderWidget } from "@/widgets/ui/renderWidget";
import { WidgetEditControls } from "@/widgets/ui/WidgetEditControls";
import { MODULE_LABELS } from "@/widgets/types";
import { DesktopApps } from "@/widgets/DesktopApps";
import { MacWidgetGallery, type GalleryAdd } from "@/widgets/ui/MacWidgetGallery";

type DragState = {
  pointerId: number;
  startClientX: number;
  startClientY: number;
  origins: Record<string, { x: number; y: number }>;
};

type ResizeState = {
  id: string;
  pointerId: number;
  startClientX: number;
  startClientY: number;
  originW: number;
  originH: number;
};

export function DesktopWidgets() {
  // the Windows wallpaper, drawn blurred under each widget for frosted glass
  const [wall, setWall] = useState<string | null>(null);
  const [surfaceOff, setSurfaceOff] = useState({ x: 0, y: 0 });
  useEffect(() => {
    void api.currentWallpaper().then((w) => setWall(w ?? null)).catch(() => undefined);
    const measure = () => {
      const r = surfaceRef.current?.getBoundingClientRect();
      if (r) setSurfaceOff({ x: r.left, y: r.top });
    };
    measure();
    window.addEventListener("resize", measure);
    return () => window.removeEventListener("resize", measure);
  }, []);
  const data = useDesktopData();
  const { layout, updateLayout } = useDesktopLayout();
  const surfaceRef = useRef<HTMLDivElement>(null);
  const [metrics, setMetrics] = useState<SurfaceMetrics>(() => getSurfaceMetrics());
  const [edit, setEdit] = useState(false);
  const [drag, setDrag] = useState<DragState | null>(null);
  const [dragDelta, setDragDelta] = useState({ dx: 0, dy: 0 });
  const [selectedIds, setSelectedIds] = useState<Set<string>>(() => new Set());
  const [primaryId, setPrimaryId] = useState<string | null>(null);
  const [resize, setResize] = useState<ResizeState | null>(null);
  const [resizeDim, setResizeDim] = useState<{ w: number; h: number } | null>(null);
  const [iconPicking, setIconPicking] = useState(false);
  /** The widget gallery (macOS-style), shown over the desktop while editing. */
  const [gallery, setGallery] = useState(false);
  /** Apps on the desktop changed shape: the clickable zones must follow. */
  const [appsShape, setAppsShape] = useState("");

  useLayoutEffect(() => {
    void api.desktopPinReady();
  }, []);

  useEffect(() => {
    document.documentElement.dataset.surface = "desktop";
    void applyGlass();
    let resizeTimer: number | undefined;
    const syncMetrics = () => setMetrics(getSurfaceMetrics());
    syncMetrics();
    const onResize = () => {
      window.clearTimeout(resizeTimer);
      resizeTimer = window.setTimeout(syncMetrics, 150);
    };
    window.addEventListener("resize", onResize);
    return () => {
      window.removeEventListener("resize", onResize);
      window.clearTimeout(resizeTimer);
    };
  }, []);

  useEffect(() => {
    let disposed = false;
    const unsubs: Array<() => void> = [];
    void listen("desktop-enter-edit", () => {
      if (!disposed) {
        setEdit(true);
        void api.setDesktopInteractive(true);
      }
    }).then((fn) => unsubs.push(fn));
    void listen("desktop-open-gallery", () => {
      if (!disposed) {
        setEdit(true);
        setGallery(true);
        void api.setDesktopInteractive(true);
      }
    }).then((fn) => unsubs.push(fn));
    void listen("desktop-exit-edit", () => {
      if (!disposed) {
        setEdit(false);
        setGallery(false);
        setSelectedIds(new Set());
        setPrimaryId(null);
        setIconPicking(false);
        setDrag(null);
        setDragDelta({ dx: 0, dy: 0 });
        setResize(null);
        setResizeDim(null);
        void api.setDesktopInteractive(false);
      }
    }).then((fn) => unsubs.push(fn));
    return () => {
      disposed = true;
      unsubs.forEach((fn) => fn());
    };
  }, []);

  useEffect(() => {
    if (!drag || !edit) return;

    const onMove = (e: PointerEvent) => {
      if (e.pointerId !== drag.pointerId) return;
      setDragDelta({
        dx: e.clientX - drag.startClientX,
        dy: e.clientY - drag.startClientY,
      });
    };

    const onUp = (e: PointerEvent) => {
      if (e.pointerId !== drag.pointerId) return;
      const dx = e.clientX - drag.startClientX;
      const dy = e.clientY - drag.startClientY;
      const m = getSurfaceMetrics();
      updateLayout((prev) => ({
        ...prev,
        tiles: prev.tiles.map((t) => {
          const origin = drag.origins[t.id];
          if (!origin) return t;
          return clampPosition(t, origin.x + dx, origin.y + dy, m);
        }),
      }));
      setDrag(null);
      setDragDelta({ dx: 0, dy: 0 });
    };

    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
    window.addEventListener("pointercancel", onUp);
    return () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
      window.removeEventListener("pointercancel", onUp);
    };
  }, [drag, edit, updateLayout]);

  useEffect(() => {
    if (!resize || !edit) return;

    const onMove = (e: PointerEvent) => {
      if (e.pointerId !== resize.pointerId) return;
      const dw = e.clientX - resize.startClientX;
      const dh = e.clientY - resize.startClientY;
      setResizeDim({ w: resize.originW + dw, h: resize.originH + dh });
    };

    const onUp = (e: PointerEvent) => {
      if (e.pointerId !== resize.pointerId) return;
      const m = getSurfaceMetrics();
      const dw = e.clientX - resize.startClientX;
      const dh = e.clientY - resize.startClientY;
      updateLayout((prev) => ({
        ...prev,
        tiles: prev.tiles.map((t) =>
          t.id === resize.id ? applyCustomSize(t, resize.originW + dw, resize.originH + dh, m) : t,
        ),
      }));
      setResize(null);
      setResizeDim(null);
    };

    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
    window.addEventListener("pointercancel", onUp);
    return () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
      window.removeEventListener("pointercancel", onUp);
    };
  }, [resize, edit, updateLayout]);

  const onDesktop = desktopTiles(layout);

  const startMove = useCallback(
    (e: React.PointerEvent, tile: DesktopTile) => {
      if (!edit) return;
      e.stopPropagation();
      e.preventDefault();
      const m = getSurfaceMetrics();
      const moveIds = new Set<string>();
      if (tile.groupId) {
        onDesktop
          .filter((t) => t.groupId === tile.groupId)
          .forEach((t) => moveIds.add(t.id));
      } else {
        moveIds.add(tile.id);
      }
      selectedIds.forEach((id) => {
        if (onDesktop.some((t) => t.id === id)) moveIds.add(id);
      });
      const origins: Record<string, { x: number; y: number }> = {};
      onDesktop.forEach((t) => {
        if (moveIds.has(t.id)) origins[t.id] = tileXY(t, m);
      });
      (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
      setPrimaryId(tile.id);
      setSelectedIds(moveIds);
      setDrag({
        pointerId: e.pointerId,
        startClientX: e.clientX,
        startClientY: e.clientY,
        origins,
      });
      setDragDelta({ dx: 0, dy: 0 });
    },
    [edit, onDesktop, selectedIds],
  );

  const startResize = useCallback(
    (e: React.PointerEvent, tile: DesktopTile) => {
      if (!edit) return;
      e.stopPropagation();
      e.preventDefault();
      const m = getSurfaceMetrics();
      const { w, h } = tileDimensions(tile, m);
      (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
      setPrimaryId(tile.id);
      setSelectedIds(new Set([tile.id]));
      setResize({
        id: tile.id,
        pointerId: e.pointerId,
        startClientX: e.clientX,
        startClientY: e.clientY,
        originW: w,
        originH: h,
      });
      setResizeDim({ w, h });
    },
    [edit],
  );

  const removeWidget = useCallback(
    (id: string) => {
      updateLayout((prev) => ({ ...prev, tiles: prev.tiles.filter((t) => t.id !== id) }));
      setSelectedIds((prev) => {
        const next = new Set(prev);
        next.delete(id);
        return next;
      });
      setPrimaryId((prev) => (prev === id ? null : prev));
    },
    [updateLayout],
  );

  const groupSelected = useCallback(() => {
    if (selectedIds.size < 2) return;
    const groupId = `group-${Date.now()}`;
    updateLayout((prev) => ({
      ...prev,
      tiles: prev.tiles.map((t) =>
        selectedIds.has(t.id) ? { ...t, groupId } : t,
      ),
    }));
  }, [selectedIds, updateLayout]);

  const ungroupSelected = useCallback(() => {
    updateLayout((prev) => ({
      ...prev,
      tiles: prev.tiles.map((t) =>
        selectedIds.has(t.id) ? { ...t, groupId: undefined } : t,
      ),
    }));
  }, [selectedIds, updateLayout]);

  const resizeWidget = useCallback(
    (id: string, size: WidgetSize) => {
      const m = getSurfaceMetrics();
      updateLayout((prev) => ({
        ...prev,
        tiles: prev.tiles.map((t) => {
          if (t.id !== id) return t;
          const { x, y } = tileXY(t, m);
          return clampPosition(applySize(t, size), x, y, m);
        }),
      }));
    },
    [updateLayout],
  );

  const updateTileConfig = useCallback(
    (id: string, patch: Parameters<typeof updateContainerConfig>[1]) => {
      updateLayout((prev) => ({
        ...prev,
        tiles: prev.tiles.map((t) =>
          t.id === id ? updateContainerConfig(t, patch) : t,
        ),
      }));
    },
    [updateLayout],
  );

  /** From the gallery: the widget in the size picked, where it was dropped (or the next free spot). */
  const addFromGallery = useCallback(
    (add: GalleryAdd) => {
      const m = getSurfaceMetrics();
      const count = desktopTiles(layout).length;
      let tile = createContainer("desktop", m, count, {
        module: add.module,
        title: add.title,
        size: add.size,
        powerActions: add.powerActions,
      });
      if (add.config) tile = { ...tile, config: { ...tile.config, ...add.config } };
      if (add.at) {
        const { w, h } = tileDimensions(tile, m);
        tile = clampPosition(tile, add.at.x - w / 2, add.at.y - h / 2, m);
      }
      updateLayout((prev) => ({ ...prev, tiles: [...prev.tiles, tile] }));
      setSelectedIds(new Set([tile.id]));
      setPrimaryId(tile.id);
      // the gallery stays open (like macOS) so you can add more
    },
    [layout, updateLayout],
  );


  useEffect(() => {
    let disposed = false;
    const unsubs: Array<() => void> = [];
    void listen<{ id: string }>("desktop-widget-remove", (event) => {
      if (disposed || !event.payload?.id) return;
      removeWidget(event.payload.id);
    }).then((fn) => unsubs.push(fn));
    void listen<{ id: string; size: WidgetSize }>("desktop-widget-resize", (event) => {
      if (disposed || !event.payload) return;
      resizeWidget(event.payload.id, event.payload.size);
    }).then((fn) => unsubs.push(fn));
    void listen<{ id: string }>("desktop-select-widget", (event) => {
      if (disposed || !event.payload?.id) return;
      setSelectedIds(new Set([event.payload.id]));
      setPrimaryId(event.payload.id);
    }).then((fn) => unsubs.push(fn));
    return () => {
      disposed = true;
      unsubs.forEach((fn) => fn());
    };
  }, [removeWidget, resizeWidget]);

  useLayoutEffect(() => {
    let hintTimer: number | undefined;
    let lastHintKey = "";
    const syncWidgetHints = () => {
      const surface = surfaceRef.current;
      if (!surface) {
        if (lastHintKey !== "") {
          lastHintKey = "";
          void api.setPinWidgetHints([]);
        }
        return;
      }
      // widgets, plus anything floating over the desktop (app panels, the widget gallery)
      const rects = [
        ...Array.from(surface.querySelectorAll<HTMLElement>(".desktop__widget, .desktop-app, .desktop-app-menu")),
        ...Array.from(document.querySelectorAll<HTMLElement>(".dtx-panel-layer, .mwg-layer, .desktop__edit-bar")),
      ].map(
        (el) => {
          const r = el.getBoundingClientRect();
          return {
            left: Math.round(r.left),
            top: Math.round(r.top),
            right: Math.round(r.right),
            bottom: Math.round(r.bottom),
          };
        },
      );
      const key = rects
        .map((r) => `${r.left}:${r.top}:${r.right}:${r.bottom}`)
        .join("|");
      if (key === lastHintKey) return;
      lastHintKey = key;
      void api.setPinWidgetHints(rects);
    };
    const scheduleHints = () => {
      window.clearTimeout(hintTimer);
      hintTimer = window.setTimeout(syncWidgetHints, 120);
    };
    scheduleHints();
    window.addEventListener("resize", scheduleHints);
    const surfaceEl = surfaceRef.current;
    surfaceEl?.addEventListener("transitionend", scheduleHints);
    surfaceEl?.addEventListener("animationend", scheduleHints);
    // panels open and close without a layout change: watch the page for them
    const mo = new MutationObserver(scheduleHints);
    mo.observe(document.body, { childList: true, subtree: true });
    return () => {
      mo.disconnect();
      window.removeEventListener("resize", scheduleHints);
      surfaceEl?.removeEventListener("transitionend", scheduleHints);
      surfaceEl?.removeEventListener("animationend", scheduleHints);
      window.clearTimeout(hintTimer);
    };
  }, [onDesktop, metrics, dragDelta, resizeDim, edit, appsShape]);

  useEffect(() => () => void api.setPinWidgetHints([]), []);

  // This layer never takes the keyboard on a click (it is part of the desktop). A widget's
  // text field (to-do, sticky note, calculator…) borrows it while focused, then gives it back.
  useEffect(() => {
    const editable = (el: EventTarget | null) =>
      el instanceof HTMLElement && (el.isContentEditable || el.tagName === "TEXTAREA" || (el.tagName === "INPUT" && !["checkbox", "radio", "button", "range", "color"].includes((el as HTMLInputElement).type)));
    let held = false;
    const onIn = (e: FocusEvent) => {
      if (!editable(e.target) || held) return;
      held = true;
      void api.shellKeyboardFocus(true, "pin").catch(() => undefined);
    };
    const onOut = () => {
      window.setTimeout(() => {
        if (!held || editable(document.activeElement)) return;
        held = false;
        void api.shellKeyboardFocus(false, "pin").catch(() => undefined);
      }, 0);
    };
    document.addEventListener("focusin", onIn);
    document.addEventListener("focusout", onOut);
    return () => {
      document.removeEventListener("focusin", onIn);
      document.removeEventListener("focusout", onOut);
    };
  }, []);

  // Esc always leaves edit mode.
  useEffect(() => {
    if (!edit) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      if (gallery) setGallery(false);
      else void emit("desktop-exit-edit");
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [edit, gallery]);

  return (
    <div
      className={`desktop desktop--widgets${edit ? " desktop--edit" : ""}`}
      style={wall ? ({ "--wall": `url("${wall}")` } as React.CSSProperties) : undefined}
    >
      {edit ? (
        <div className="desktop__edit-bar">
          {/* Editing lives entirely on this layer (it catches the clicks while editing). */}
          <button type="button" className="desktop__edit-btn" onClick={() => setGallery(true)}>
            ＋ Add widgets
          </button>
          <button
            type="button"
            className="desktop__edit-btn desktop__edit-btn--primary"
            onClick={() => void emit("desktop-exit-edit")}
          >
            Done
          </button>
          {selectedIds.size >= 2 ? (
            <>
              <button type="button" className="desktop__edit-btn" onClick={groupSelected}>
                Group ({selectedIds.size})
              </button>
              <button type="button" className="desktop__edit-btn" onClick={ungroupSelected}>
                Ungroup
              </button>
            </>
          ) : null}
        </div>
      ) : null}
      <div
        ref={surfaceRef}
        className="desktop__surface"
        onClick={(e) => {
          // like macOS: a click on empty desktop finishes editing
          if (edit && e.target === e.currentTarget) void emit("desktop-exit-edit");
        }}
      >
        {onDesktop.map((tile) => {
          const baseDim = tileDimensions(tile, metrics);
          const dim =
            resize?.id === tile.id && resizeDim
              ? resizeDim
              : baseDim;
          const base = tileXY(tile, metrics);
          const origin = drag?.origins[tile.id];
          const pos = origin
            ? { x: origin.x + dragDelta.dx, y: origin.y + dragDelta.dy }
            : base;
          const isDragging = Boolean(origin);
          const isResizing = resize?.id === tile.id;
          const mod = tile.config?.module;

          return (
            <article
              key={tile.id}
              className={`desktop__widget${wall && mod !== "clock" ? " desktop__widget--glass" : ""}${mod === "clock" ? " desktop__widget--bare" : ""}${mod === "power" ? " desktop__widget--power" : ""}${mod === "icons" ? " desktop__widget--icons" : ""}${tile.groupId ? " desktop__widget--grouped" : ""}${!mod ? " desktop__widget--empty" : ""}${edit && !isDragging && !isResizing ? " desktop__widget--jiggle" : ""}${isDragging ? " desktop__widget--dragging" : ""}${isResizing ? " desktop__widget--resizing" : ""}${selectedIds.has(tile.id) && edit ? " is-selected" : ""}`}
              style={
                {
                  left: pos.x,
                  top: pos.y,
                  width: dim.w,
                  height: dim.h,
                  "--wx": `${pos.x + surfaceOff.x}px`,
                  "--wy": `${pos.y + surfaceOff.y}px`,
                } as React.CSSProperties
              }
              onClick={(e) => {
                if (!edit) return;
                if (e.ctrlKey || e.metaKey) {
                  setSelectedIds((prev) => {
                    const next = new Set(prev);
                    if (next.has(tile.id)) next.delete(tile.id);
                    else next.add(tile.id);
                    return next;
                  });
                } else {
                  setSelectedIds(new Set([tile.id]));
                }
                setPrimaryId(tile.id);
                setIconPicking(false);
              }}
            >
              {edit ? (
                <>
                  <button
                    type="button"
                    className="desktop__remove"
                    onClick={(e) => {
                      e.stopPropagation();
                      removeWidget(tile.id);
                    }}
                    aria-label="Remove widget"
                  >
                    −
                  </button>
                  {primaryId === tile.id ? (
                    <div
                      className="desktop__drag-handle"
                      onPointerDown={(e) => startMove(e, tile)}
                      aria-label="Drag widget"
                    />
                  ) : (
                    <div className="desktop__drag" onPointerDown={(e) => startMove(e, tile)} />
                  )}
                  {primaryId === tile.id && selectedIds.size <= 1 ? (
                    <>
                    <button
                      type="button"
                      className="desktop__resize-handle"
                      aria-label="Resize widget"
                      onPointerDown={(e) => startResize(e, tile)}
                    />
                    <WidgetEditControls
                      tile={tile}
                      onResize={(s) => resizeWidget(tile.id, s)}
                      iconPicking={iconPicking}
                      onIconPickingChange={setIconPicking}
                      onConfigChange={(patch) => updateTileConfig(tile.id, patch)}
                      onModuleChange={(module) => {
                        const prevModule = tile.config?.module ?? null;
                        const prevDefault = prevModule ? MODULE_LABELS[prevModule] : "New widget";
                        const currentTitle = tile.config?.title ?? prevDefault;
                        const shouldRename =
                          !tile.config?.title || currentTitle === prevDefault;
                        updateTileConfig(tile.id, {
                          module,
                          iconPaths: module === "icons" ? tile.config?.iconPaths ?? [] : undefined,
                          powerActions: module === "power" ? tile.config?.powerActions ?? ["lock", "sleep", "logout"] : undefined,
                          title: shouldRename
                            ? module
                              ? MODULE_LABELS[module]
                              : "New widget"
                            : currentTitle,
                        });
                        if (module === "power") resizeWidget(tile.id, "small");
                        if (module === "icons") setIconPicking(true);
                        else setIconPicking(false);
                      }}
                    />
                    </>
                  ) : null}
                </>
              ) : null}
              <div className="desktop__widget-body">
                {renderWidget(tile, data, {
                  edit,
                  selected: primaryId === tile.id,
                  onTitleChange: (title) => updateTileConfig(tile.id, { title }),
                  onConfigChange: (patch) => updateTileConfig(tile.id, patch),
                })}
              </div>
            </article>
          );
        })}
        <DesktopApps edit={edit} onShapeChange={setAppsShape} />
      </div>
      {gallery ? <MacWidgetGallery data={data} onAdd={addFromGallery} onClose={() => setGallery(false)} /> : null}
    </div>
  );
}
