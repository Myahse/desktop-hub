import { useCallback, useEffect, useRef, useState, type CSSProperties, type ReactElement } from "react";
import { createPortal } from "react-dom";
import { api } from "@/lib/api";
import type { DockTrayIcon, TaskbarApp, WindowPreview } from "@/lib/types";
import {
  findGamingActivity,
  signalsActive,
  signalsForApp,
  useActivityFeed,
  type DockIconSignals,
} from "@/shell/activity";
import { DockChromePanel } from "@/shell/dock/DockChromePanel";
import { DockGamingStrip } from "@/shell/dock/DockGamingStrip";
import {
  mergeDockChrome,
  dockIsVertical,
  loadDockChrome,
  readDockChrome,
  writeDockChrome,
  type DockChrome,
  type DockEdge,
} from "@/shell/dock/dockChrome";
import { detectDockSession, orderAppsForSession, type DockSession } from "@/shell/dock/dockSession";
import { barThemeVars, startColorVars } from "@/shell/dock/bar/barThemes";
import { CapsuleGlyph, Collapsible, useBeat } from "@/shell/dock/bar/BarBits";
import { ShelfChip, ShelfPanel, useShelf } from "@/shell/dock/bar/Shelf";
import { BarPopover } from "@/shell/dock/bar/BarPopover";
import type { PopId } from "@/shell/dock/bar/BarTile";
import { useCalendarEvents, useKeyboardLayout } from "@/shell/dock/bar/barHooks";
import { MiniPlayer, MusicFlyout, MusicTile, useLyrics } from "@/shell/dock/bar/Music";
import { SearchResults, SearchTile, useBarSearch } from "@/shell/dock/bar/Search";
import { StartMenu } from "@/shell/dock/bar/StartMenu";
import {
  CalendarPanel,
  CalendarTile,
  ClockPanel,
  ClockTile,
  KeyboardPanel,
  KeyboardTile,
  SystemPanel,
  SystemTile,
  TrayPanel,
  TrayTile,
  useCpuHistory,
  useQuickTimer,
  VolumePanel,
  VolumeTile,
} from "@/shell/dock/bar/Tiles";
import { useArtworkPalette } from "@/shell/dock/bar/useArtworkPalette";
import { useMagnify } from "@/shell/dock/bar/useMagnify";
import type { useDesktopAgent } from "@/shell/agent/hooks/useDesktopAgent";
import { useSystemControls } from "@/shell/control-center/hooks/useSystemControls";
import { useSystemStatsStream } from "@/shell/hooks/useSystemStatsStream";
import { setShellCapture } from "@/shell/lib/shellCapture";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { CheckIcon, HomeIcon, PlusIcon } from "@/shell/icons";
import "@/shell/dock/bar/bar.css";

type DockItem = {
  id: string;
  label: string;
  glyph: string;
  icon: string | null;
  /** Drawn icon for the dock's own buttons (apps use their real icon). */
  Icon?: (props: { size?: number }) => ReactElement;
  onClick: () => void;
  active?: boolean;
  minimized?: boolean;
  pinned?: boolean;
  stacked?: number;
  app?: boolean;
  appGroup?: TaskbarApp;
  tray?: boolean;
  signals?: DockIconSignals;
};

type DockLayout = {
  gaming: ReturnType<typeof findGamingActivity>;
  session: DockSession | null;
};

type OpenPop = { id: PopId; anchor: HTMLElement };

/** Popover widths, after Lucent's flyouts. */
const POP_WIDTH: Record<PopId, number> = {
  start: 330,
  search: 380,
  music: 280,
  calendar: 580,
  system: 340,
  volume: 300,
  tray: 172,
  keyboard: 280,
  clock: 316,
  shelf: 360,
  settings: 320,
};

/** Bar height per size (CSS px), as in bar.css; used to reserve its strip. */
const BAR_HEIGHT = { small: 40, medium: 48, large: 58 } as const;
const BAR_OFFSET = 10;

type CssRect = { left: number; top: number; right: number; bottom: number };
type NativePopover = { id: PopId; anchor: CssRect; bar: CssRect };

/**
 * The native taskbar is another window, so its chips have no element here. A
 * hidden fixed element at the chip's place stands in as the popover's anchor.
 */
function placeVirtual(ref: { current: HTMLDivElement | null }, r: CssRect) {
  let el = ref.current;
  if (!el) {
    el = document.createElement("div");
    el.className = "native-anchor";
    el.setAttribute("aria-hidden", "true");
    el.style.cssText = "position:fixed;pointer-events:none;visibility:hidden;";
    document.body.appendChild(el);
    ref.current = el;
  }
  el.style.left = `${r.left}px`;
  el.style.top = `${r.top}px`;
  el.style.width = `${Math.max(1, r.right - r.left)}px`;
  el.style.height = `${Math.max(1, r.bottom - r.top)}px`;
  return el;
}

/** "SpotifyAB.SpotifyMusic_…!Spotify" or "Spotify.exe" → "Spotify". */
function friendlyApp(app: string | null | undefined) {
  if (!app) return "Volume";
  const tail = app.includes("!") ? app.slice(app.lastIndexOf("!") + 1) : app;
  const base = tail.replace(/\.exe$/i, "").split(/[\\/]/).pop() ?? tail;
  return base.charAt(0).toUpperCase() + base.slice(1);
}

const POP_LABEL: Record<PopId, string> = {
  start: "Start",
  search: "Search",
  music: "Now playing",
  calendar: "Calendar",
  system: "System monitor",
  volume: "Sound",
  tray: "Background apps",
  keyboard: "Keyboard layout",
  clock: "Clock",
  shelf: "File Shelf",
  settings: "Taskbar settings",
};

type PreviewState = {
  edge: DockEdge;
  x: number;
  y: number;
  label: string;
  icon: string | null;
  items: WindowPreview[];
  loading: boolean;
  hoveredHwnd: number | null;
};

const PREVIEW_LIVE_MS = 2000;
const STRIP_PREVIEW_W = 300;
const STRIP_PREVIEW_H = 170;
/** Small margin above the dock; it no longer needs room for magnified icons. */
const DOCK_HINT_PAD = 10;

function mergePreviewItems(
  prev: WindowPreview[],
  next: WindowPreview[],
): WindowPreview[] {
  return next.map((item) => {
    const old = prev.find((entry) => entry.hwnd === item.hwnd);
    if (
      old &&
      old.thumbnail === item.thumbnail &&
      old.title === item.title &&
      old.live === item.live &&
      old.thumbWidth === item.thumbWidth &&
      old.thumbHeight === item.thumbHeight
    ) {
      return old;
    }
    return item;
  });
}

function dockHintChanged(
  prev: [number, number, number, number] | null,
  next: [number, number, number, number],
) {
  if (!prev) return true;
  return prev.some((value, index) => Math.abs(value - next[index]) > 2);
}

/** Uniform taskbar preview tiles — same size for every window (Windows-style). */
function stripPreviewSize(_item: WindowPreview, _isMulti: boolean) {
  return { width: STRIP_PREVIEW_W, height: STRIP_PREVIEW_H };
}

function previewPanelHeight() {
  return STRIP_PREVIEW_H + 96;
}

function clampPreviewY(y: number, viewportHeight: number) {
  const half = previewPanelHeight() / 2;
  const pad = 16;
  return Math.min(Math.max(y, half + pad), Math.max(half + pad, viewportHeight - half - pad));
}

function previewAnchor(el: HTMLElement, tray: HTMLElement, items: WindowPreview[], edge: DockEdge) {
  const trayRect = tray.getBoundingClientRect();
  const itemRect = el.getBoundingClientRect();
  if (edge === "left" || edge === "right") {
    return {
      edge,
      x: edge === "left" ? trayRect.right + 12 : window.innerWidth - trayRect.left + 12,
      y: clampPreviewY(itemRect.top + itemRect.height / 2, window.innerHeight),
    };
  }
  const rawX = itemRect.left + itemRect.width / 2;
  return {
    edge,
    x: clampPreviewX(rawX, window.innerWidth, items),
    y: edge === "top" ? trayRect.bottom + 12 : window.innerHeight - trayRect.top + 12,
  };
}

function previewStyle(preview: PreviewState): CSSProperties {
  if (preview.edge === "top") return { left: preview.x, top: preview.y };
  if (preview.edge === "left") return { left: preview.x, top: preview.y };
  if (preview.edge === "right") return { right: preview.x, top: preview.y };
  return { left: preview.x, bottom: preview.y };
}

function previewPanelWidth(items: WindowPreview[]) {
  if (items.length === 0) return 320;
  const gap = 12;
  const multi = items.length > 1;
  return items.reduce((sum, item) => sum + stripPreviewSize(item, multi).width + gap, gap);
}

function clampPreviewX(x: number, viewportWidth: number, items: WindowPreview[]) {
  const previewWidth = previewPanelWidth(items);
  const half = previewWidth / 2;
  const pad = 16;
  return Math.min(Math.max(x, half + pad), Math.max(half + pad, viewportWidth - half - pad));
}

type AgentHandle = ReturnType<typeof useDesktopAgent>;

type Props = {
  edit: boolean;
  panelOpen: boolean;
  agent: AgentHandle;
  onShowHub: () => void;
  onGallery: () => void;
  onEdit: () => void;
  onDone: () => void;
  onTogglePanel: () => void;
  onOpenDesktop: () => void;
  onHideDesktop: () => void;
};

function appGlyph(app: TaskbarApp) {
  const base = app.exeName.replace(/\.exe$/i, "") || "App";
  return base.charAt(0).toUpperCase() || "?";
}

function shortLabel(label: string, max = 28) {
  const clean = label.trim();
  if (clean.length <= max) return clean;
  return `${clean.slice(0, max - 1)}…`;
}

function windowMinimized(apps: TaskbarApp[], hwnd: number) {
  for (const app of apps) {
    const win = app.windows.find((entry) => entry.hwnd === hwnd);
    if (win) return win.minimized;
  }
  return false;
}

function activateGroup(app: TaskbarApp) {
  if (app.windows.length === 1) {
    void api.activateDockApp(app.windows[0].hwnd, app.launchPath);
    return;
  }
  if (app.windows.length > 1) {
    const target = app.windows.find((w) => w.focused) ?? app.windows[0];
    void api.activateDockApp(target.hwnd, null);
    return;
  }
  void api.activateDockApp(null, app.launchPath);
}

function GlyphContent({ item }: { item: DockItem }) {
  if (item.Icon) return <item.Icon size={20} />;
  if (item.icon) {
    return <img className="bar-app__img" src={item.icon} alt="" draggable={false} />;
  }
  return <span className="bar-app__letter">{item.glyph}</span>;
}

export function MacDock({
  edit,
  agent,
  onShowHub,
  onGallery,
  onEdit,
  onDone,
  onTogglePanel,
  onOpenDesktop,
  onHideDesktop,
}: Props) {
  const dockRef = useRef<HTMLDivElement>(null);
  const trayRef = useRef<HTMLDivElement>(null);
  const previewTimer = useRef<number | undefined>(undefined);
  const previewHover = useRef(false);
  const hoverAppId = useRef<string | null>(null);
  const previewSession = useRef(0);
  const dockBusy = useRef(false);
  const hideTimerRef = useRef<number | undefined>(undefined);
  const overlayRaisedAt = useRef(0);
  const lastDockHint = useRef<[number, number, number, number] | null>(null);
  const previewEnterSession = useRef(0);
  const [runningApps, setRunningApps] = useState<TaskbarApp[]>([]);
  const runningAppsRef = useRef(runningApps);
  const [trayIcons, setTrayIcons] = useState<DockTrayIcon[]>([]);
  const [preview, setPreview] = useState<PreviewState | null>(null);
  const [dockRaised, setDockRaised] = useState(false);
  const [chrome, setChrome] = useState<DockChrome>(() => readDockChrome());
  const [pop, setPop] = useState<OpenPop | null>(null);
  const [leaving, setLeaving] = useState<OpenPop | null>(null);
  const popRef = useRef<OpenPop | null>(null);
  popRef.current = pop;
  /** Whether the bar is shown; the hit zone shrinks to the screen edge when it is not. */
  const revealedRef = useRef(true);
  const appsRef = useRef<HTMLDivElement>(null);
  const [mini, setMini] = useState<{ x: number; y: number } | null | false>(false);
  // The native taskbar (a Rust window) replaces this one while it runs; this
  // component then only shows the popovers the native bar asks for.
  const [nativeActive, setNativeActive] = useState(false);
  const nativeActiveRef = useRef(false);
  nativeActiveRef.current = nativeActive;
  const nativeAnchorEl = useRef<HTMLDivElement | null>(null);
  const nativeBarEl = useRef<HTMLDivElement | null>(null);
  const chromeRef = useRef(chrome);
  chromeRef.current = chrome;
  const previewOpenRef = useRef(false);
  const { activities, badges } = useActivityFeed();
  const gaming = findGamingActivity(activities);
  // Sections that come and go (gaming readout, now playing, session label) are held
  // as they were when the pointer entered, so nothing slides under the cursor.
  const [frozenLayout, setFrozenLayout] = useState<DockLayout | null>(null);
  const liveLayoutRef = useRef<DockLayout | null>(null);
  const {
    media: nowPlaying,
    nowPlayingBusy,
    taskbarVisible: agentTaskbarVisible,
    runMedia: runNowPlayingMedia,
    reportPreviewOpen,
    reportDockActive,
  } = agent;

  useEffect(() => {
    let alive = true;
    void loadDockChrome().then((next) => {
      if (alive) setChrome(next);
    });
    return () => {
      alive = false;
    };
  }, []);

  const savedChromeRef = useRef(chrome);
  savedChromeRef.current = chrome;
  const updateChrome = useCallback((next: DockChrome) => {
    const prev = savedChromeRef.current;
    setChrome(next);
    // Save only what changed, over the latest saved settings (this page may have
    // loaded them long ago).
    void loadDockChrome().then((saved) => {
      const merged = mergeDockChrome(saved, prev, next);
      setChrome(merged);
      writeDockChrome(merged);
      // The native bar reads the saved settings; give the save a moment.
      window.setTimeout(() => void api.nativeBarRefresh().catch(() => undefined), 400);
    });
  }, []);

  useEffect(() => {
    previewOpenRef.current = preview !== null;
    reportPreviewOpen(preview !== null);
  }, [preview, reportPreviewOpen]);

  useEffect(() => {
    runningAppsRef.current = runningApps;
  }, [runningApps]);

  useEffect(() => {
    void api.setShellOverlayHint(preview !== null);
  }, [preview]);

  useEffect(() => {
    if (!preview || preview.loading) return;
    const hwnds = preview.items.map((item) => item.hwnd);
    if (hwnds.length === 0) return;
    let alive = true;
    let live = false;
    const refresh = () => {
      void api.getWindowPreviews(hwnds, live).then((items) => {
        live = true;
        if (!alive) return;
        setPreview((current) => {
          if (!current || current.loading) return current;
          const merged = mergePreviewItems(current.items, items);
          if (merged.every((item, index) => item === current.items[index])) {
            return current;
          }
          return { ...current, items: merged };
        });
      });
    };
    const timer = window.setInterval(refresh, PREVIEW_LIVE_MS);
    return () => {
      alive = false;
      window.clearInterval(timer);
    };
  }, [preview?.loading, preview?.items.map((item) => item.hwnd).join(",")]);

  useEffect(() => {
    let alive = true;

    const reportDockHint = () => {
      if (!alive || nativeActiveRef.current) return;
      const tray = trayRef.current;
      if (!tray) return;
      const rect = tray.getBoundingClientRect();
      if (rect.width <= 0 || rect.height <= 0) return;
      if (!revealedRef.current) {
        // Hidden: only the last pixels at the screen edge wake the bar, so windows
        // reaching the edge stay clickable underneath. The native side pads the
        // zone by 20 screen pixels, so the band is pushed that far off screen.
        const off = 18 / (window.devicePixelRatio || 1);
        const w = window.innerWidth;
        const h = window.innerHeight;
        const edge = chromeRef.current.edge;
        const band: [number, number, number, number] =
          edge === "top"
            ? [rect.left - 16, 0, rect.right + 16, 1]
            : edge === "left"
              ? [0, rect.top - 16, 1, rect.bottom + 16]
              : edge === "right"
                ? [w + off, rect.top - 16, w + off + 1, rect.bottom + 16]
                : [rect.left - 16, h + off, rect.right + 16, h + off + 1];
        const hint = band.map((v) => Math.round(v)) as [number, number, number, number];
        if (!dockHintChanged(lastDockHint.current, hint)) return;
        lastDockHint.current = hint;
        void api.setShellDockHint(hint[0], hint[1], hint[2], hint[3]);
        return;
      }
      // An open popover sits outside the tray; include it or its controls fall
      // outside the clickable zone.
      const panel = document.querySelector<HTMLElement>(".bar-pop:not(.is-closing)");
      const panelRect = panel?.getBoundingClientRect();
      const left = Math.min(rect.left, panelRect?.left ?? rect.left);
      const top = Math.min(rect.top, panelRect?.top ?? rect.top);
      const right = Math.max(rect.right, panelRect?.right ?? rect.right);
      const bottom = Math.max(rect.bottom, panelRect?.bottom ?? rect.bottom);
      const hint: [number, number, number, number] = [
        Math.round(left - 16),
        Math.round(top - DOCK_HINT_PAD),
        Math.round(right + 16),
        Math.round(bottom + 8),
      ];
      if (!dockHintChanged(lastDockHint.current, hint)) return;
      lastDockHint.current = hint;
      void api.setShellDockHint(hint[0], hint[1], hint[2], hint[3]);
    };

    const scheduleReport = () => {
      window.requestAnimationFrame(reportDockHint);
    };

    scheduleReport();
    const onResize = () => scheduleReport();
    window.addEventListener("resize", onResize);
    const timer = window.setInterval(scheduleReport, 1000);
    let observer: ResizeObserver | undefined;
    if (typeof ResizeObserver !== "undefined" && trayRef.current) {
      observer = new ResizeObserver(scheduleReport);
      observer.observe(trayRef.current);
    }
    return () => {
      alive = false;
      window.removeEventListener("resize", onResize);
      window.clearInterval(timer);
      observer?.disconnect();
    };
  }, [dockRaised, preview, edit, runningApps.length, trayIcons.length, agentTaskbarVisible, pop, chrome]);

  useEffect(() => {
    return () => {
      lastDockHint.current = null;
      void api.setShellDockHint(0, 0, 0, 0);
    };
  }, []);

  const raiseOverlay = useCallback(() => {
    const now = Date.now();
    if (now - overlayRaisedAt.current < 1200) return;
    overlayRaisedAt.current = now;
    void api.raiseDesktopOverlay();
  }, []);

  const keepTaskbarVisible = useCallback(() => {
    window.clearTimeout(hideTimerRef.current);
    reportDockActive(true);
    dockBusy.current = true;
    raiseOverlay();
    setDockRaised(true);
  }, [raiseOverlay, reportDockActive]);

  const scheduleHideTaskbar = useCallback(() => {
    if (edit || previewOpenRef.current || popRef.current) return;
    window.clearTimeout(hideTimerRef.current);
    hideTimerRef.current = window.setTimeout(() => {
      if (!previewOpenRef.current && !popRef.current) {
        reportDockActive(false);
        setDockRaised(false);
        dockBusy.current = false;
      }
    }, 900);
  }, [edit, reportDockActive]);

  useEffect(() => {
    if (edit) return;
    let alive = true;
    const refresh = () => {
      if (dockBusy.current || previewOpenRef.current || nativeActiveRef.current) return;
      void api
        .listDockItems()
        .then((snapshot) => {
          if (!alive || dockBusy.current || previewOpenRef.current) return;
          setRunningApps(snapshot.apps);
          setTrayIcons(snapshot.trayIcons);
        })
        .catch(() => {
          if (!alive) return;
          setRunningApps([]);
          setTrayIcons([]);
        });
    };
    refresh();
    const timer = window.setInterval(refresh, 5000);
    return () => {
      alive = false;
      window.clearInterval(timer);
    };
  }, [edit]);

  // No hover magnification: scaling and lifting icons toward the cursor moved each
  // button away from where the pointer was aiming. Hover is a background tint only.

  const clearPreviewTimer = () => {
    window.clearTimeout(previewTimer.current);
  };

  const closePreview = useCallback(() => {
    clearPreviewTimer();
    previewHover.current = false;
    hoverAppId.current = null;
    previewSession.current += 1;
    setPreview(null);
  }, []);

  // Backstop for a missed mouseleave: the shell turns click-through the moment the
  // cursor exits, so a quick exit can skip the DOM event and leave the dock raised,
  // its preview open and its layout held. Ask the native side where the cursor is.
  const dockEngaged = frozenLayout !== null || dockRaised || preview !== null;
  useEffect(() => {
    // An open popover holds the bar up until it is dismissed.
    if (!dockEngaged || edit || pop) return;
    let alive = true;
    let misses = 0;
    const timer = window.setInterval(() => {
      void api
        .dockUnderCursor(previewOpenRef.current)
        .then((inside) => {
          if (!alive) return;
          misses = inside ? 0 : misses + 1;
          if (misses < 2) return;
          misses = 0;
          setFrozenLayout(null);
          hoverAppId.current = null;
          if (previewOpenRef.current) closePreview();
          scheduleHideTaskbar();
        })
        .catch(() => undefined);
    }, 250);
    return () => {
      alive = false;
      window.clearInterval(timer);
    };
  }, [dockEngaged, edit, pop, closePreview, scheduleHideTaskbar]);

  const reloadDock = useCallback(() => {
    void api
      .listDockItems()
      .then((snapshot) => {
        setRunningApps(snapshot.apps);
        setTrayIcons(snapshot.trayIcons);
      })
      .catch(() => undefined);
  }, []);

  const runWindowAction = useCallback(
    async (hwnd: number, action: "close" | "minimize" | "maximize" | "restore") => {
      try {
        await api.setDockWindowState(hwnd, action);
      } catch {
        return;
      }
      if (action === "close") {
        previewSession.current += 1;
        setRunningApps((apps) =>
          apps.flatMap((app) => {
            if (!app.windows.some((win) => win.hwnd === hwnd)) return [app];
            const windows = app.windows.filter((win) => win.hwnd !== hwnd);
            if (windows.length === 0 && !app.pinned) return [];
            return [
              {
                ...app,
                windows,
                focused: false,
                minimized: windows.length > 0 && windows.every((win) => win.minimized),
              },
            ];
          }),
        );
        setPreview((current) => {
          if (!current) return null;
          const items = current.items.filter((item) => item.hwnd !== hwnd);
          return items.length === 0 ? null : { ...current, items };
        });
      } else if (action === "minimize" || action === "restore") {
        const minimized = action === "minimize";
        setRunningApps((apps) =>
          apps.map((app) => {
            if (!app.windows.some((win) => win.hwnd === hwnd)) return app;
            const windows = app.windows.map((win) =>
              win.hwnd === hwnd ? { ...win, minimized, focused: minimized ? false : win.focused } : win,
            );
            return {
              ...app,
              windows,
              minimized: windows.length > 0 && windows.every((win) => win.minimized),
            };
          }),
        );
      }
      window.setTimeout(reloadDock, 280);
    },
    [reloadDock],
  );

  const openPreview = useCallback(async (el: HTMLElement, app: TaskbarApp) => {
    const tray = trayRef.current;
    if (!tray || app.windows.length === 0) return;
    if (hoverAppId.current === app.id && previewOpenRef.current) return;

    const session = previewSession.current + 1;
    previewSession.current = session;
    hoverAppId.current = app.id;
    const label = app.exeName.replace(/\.exe$/i, "") || "App";
    const placeholderItems: WindowPreview[] = app.windows.map((w) => ({
      hwnd: w.hwnd,
      title: w.title,
      thumbnail: null,
      thumbWidth: 320,
      thumbHeight: 180,
      live: false,
    }));
    const anchor = previewAnchor(el, tray, placeholderItems, chromeRef.current.edge);
    previewHover.current = true;
    previewEnterSession.current = session;
    setPreview({
      ...anchor,
      label,
      icon: app.icon,
      items: placeholderItems,
      loading: true,
      hoveredHwnd: null,
    });
    try {
      const items = await api.getWindowPreviews(app.windows.map((w) => w.hwnd));
      if (session !== previewSession.current) return;
      setPreview({
        ...previewAnchor(el, tray, items, chromeRef.current.edge),
        label,
        icon: app.icon,
        items,
        loading: false,
        hoveredHwnd: null,
      });
    } catch {
      if (session !== previewSession.current) return;
      const items = app.windows.map((w) => ({
        hwnd: w.hwnd,
        title: w.title,
        thumbnail: null,
        thumbWidth: 320,
        thumbHeight: 180,
        live: false,
      }));
      setPreview({
        ...previewAnchor(el, tray, items, chromeRef.current.edge),
        label,
        icon: app.icon,
        items,
        loading: false,
        hoveredHwnd: null,
      });
    }
  }, []);

  const schedulePreviewForApp = useCallback((el: HTMLElement, app: TaskbarApp) => {
    if (hoverAppId.current === app.id && previewOpenRef.current) return;
    previewHover.current = true;
    clearPreviewTimer();
    previewTimer.current = window.setTimeout(() => {
      void openPreview(el, app);
    }, 140);
  }, [openPreview]);

  const clearAppHover = useCallback(() => {
    hoverAppId.current = null;
    previewHover.current = false;
    clearPreviewTimer();
    window.setTimeout(() => {
      if (!previewHover.current) closePreview();
    }, 260);
  }, [closePreview]);

  const pickClosestApp = useCallback((client: number): { el: HTMLElement; app: TaskbarApp; dist: number } | null => {
    const tray = trayRef.current;
    if (!tray) return null;
    const vertical = dockIsVertical(chromeRef.current.edge);
    let best: { el: HTMLElement; app: TaskbarApp; dist: number } | null = null;
    tray.querySelectorAll<HTMLElement>(".bar-app[data-app-id]").forEach((el) => {
      const rect = el.getBoundingClientRect();
      const start = vertical ? rect.top : rect.left;
      const end = vertical ? rect.bottom : rect.right;
      if (client < start || client > end) return;
      const appId = el.dataset.appId;
      if (!appId) return;
      const app = runningAppsRef.current.find((entry) => entry.id === appId);
      if (!app || app.windows.length === 0) return;
      const center = vertical ? rect.top + rect.height / 2 : rect.left + rect.width / 2;
      const dist = Math.abs(client - center);
      if (!best || dist < best.dist) {
        best = { el, app, dist };
      }
    });
    return best;
  }, []);

  const onTrayMouseMove = useCallback(
    (clientX: number) => {
      const picked = pickClosestApp(clientX);
      if (!picked) {
        if (hoverAppId.current) clearAppHover();
        return;
      }
      if (hoverAppId.current === picked.app.id) return;
      schedulePreviewForApp(picked.el, picked.app);
    },
    [clearAppHover, pickClosestApp, schedulePreviewForApp],
  );

  const closePop = useCallback(() => {
    const current = popRef.current;
    if (!current) return;
    setLeaving(current);
    setPop(null);
  }, []);

  const openPop = useCallback(
    (id: PopId, anchor: HTMLElement) => {
      if (popRef.current?.id === id) return;
      // Switching tiles swaps the popover at once; only a dismissal animates out.
      setLeaving(null);
      setPop({ id, anchor });
      closePreview();
    },
    [closePreview],
  );

  const togglePop = useCallback(
    (id: PopId, anchor: HTMLElement) => {
      if (popRef.current?.id === id) closePop();
      else openPop(id, anchor);
    },
    [closePop, openPop],
  );

  const togglePopRef = useRef(togglePop);
  togglePopRef.current = togglePop;

  // What the native popovers hand over to the shell: things only it can do.
  const nativeActionRef = useRef<(action: string, anchor: CssRect, bar: CssRect) => void>(() => undefined);
  nativeActionRef.current = (action, anchor, bar) => {
    switch (action) {
      case "hub":
        onShowHub();
        break;
      case "folder":
        onOpenDesktop();
        break;
      case "today":
        onTogglePanel();
        break;
      case "edit":
        onEdit();
        break;
      case "gallery":
        onGallery();
        break;
      case "leave":
        onHideDesktop();
        break;
      case "detach":
        // The mini player sits above the bar: say where the native bar is first
        // (the island can ask before any native popover has placed it).
        placeVirtual(nativeBarEl, bar);
        setMini(null);
        break;
      case "settings": {
        const el = placeVirtual(nativeAnchorEl, anchor);
        placeVirtual(nativeBarEl, bar);
        togglePopRef.current("settings", el);
        break;
      }
      default:
        break;
    }
  };

  // The native bar: whether it runs, and the popovers it asks for.
  useEffect(() => {
    let alive = true;
    const offs: Array<() => void> = [];
    const keep = (off: () => void) => (alive ? offs.push(off) : off());
    void api
      .nativeBarActive()
      .then((on) => {
        if (alive) setNativeActive(on);
      })
      .catch(() => undefined);
    void listen<{ active: boolean }>("native-bar-state", (e) => setNativeActive(e.payload.active)).then(keep);
    void listen<{ action: string; anchor: CssRect; bar: CssRect }>("native-bar-action", (e) => {
      const { action, anchor, bar } = e.payload;
      nativeActionRef.current(action, anchor, bar);
    }).then(keep);
    void listen<NativePopover>("native-bar-popover", (e) => {
      const { id, anchor, bar } = e.payload;
      const anchorEl = placeVirtual(nativeAnchorEl, anchor);
      placeVirtual(nativeBarEl, bar);
      togglePopRef.current(id, anchorEl);
    }).then(keep);
    return () => {
      alive = false;
      offs.forEach((off) => off());
      nativeAnchorEl.current?.remove();
      nativeBarEl.current?.remove();
    };
  }, []);

  // While one of its popovers is open the native bar stays up.
  useEffect(() => {
    if (nativeActive) void api.nativeBarHold(pop !== null).catch(() => undefined);
  }, [pop, nativeActive]);

  // In widget edit mode the web edit bar takes over.
  useEffect(() => {
    void api.nativeBarSuspend(edit).catch(() => undefined);
  }, [edit]);

  // An open popover takes every click, so a click anywhere else dismisses it.
  useEffect(() => {
    setShellCapture("dock", pop !== null);
  }, [pop]);

  useEffect(() => {
    return () => setShellCapture("dock", false);
  }, []);

  // Search and the calendar's quick add take keyboard focus; give it back on close.
  const lastPopId = useRef<PopId | null>(null);
  useEffect(() => {
    const was = lastPopId.current;
    lastPopId.current = pop?.id ?? null;
    if ((was === "search" || was === "calendar") && pop?.id !== was) {
      void api.shellKeyboardFocus(false).catch(() => undefined);
    }
  }, [pop]);

  useEffect(() => {
    if (!pop) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") closePop();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [pop, closePop]);

  const taskbarActive =
    chrome.always || pop !== null || agentTaskbarVisible || dockRaised || preview !== null || edit;
  revealedRef.current = taskbarActive;

  const search = useBarSearch(runningApps, closePop);
  useEffect(() => {
    if (pop?.id !== "search") search.reset();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [pop?.id]);

  const stats = useSystemStatsStream(taskbarActive && !edit);
  const cpuHistory = useCpuHistory(stats);
  const { controls, commitVolume, setMuted } = useSystemControls(taskbarActive && !edit);
  const { layouts, switchTo } = useKeyboardLayout(taskbarActive && !edit);
  const { events, refresh: refreshEvents } = useCalendarEvents(!edit);
  const timer = useQuickTimer();
  const palette = useArtworkPalette(nowPlaying?.artwork);
  useMagnify(appsRef, chrome.edge, !edit && preview === null);
  const shelf = useShelf();
  const lyrics = useLyrics(nowPlaying, chrome.lyrics && mini !== false);
  const barRef = useRef<HTMLDivElement>(null);
  useBeat(barRef, chrome.ambient && Boolean(nowPlaying?.playing) && taskbarActive && !edit);

  // Files dragged over the shell: show the shelf as a drop target, keep the dropped ones.
  const [dropping, setDropping] = useState(false);
  const shelfAdd = shelf.add;
  useEffect(() => {
    let alive = true;
    let unlisten: (() => void) | undefined;
    void getCurrentWebview()
      .onDragDropEvent((event) => {
        const p = event.payload;
        if (p.type === "enter" || p.type === "over") {
          setDropping(true);
          keepTaskbarVisible();
        } else if (p.type === "leave") {
          setDropping(false);
          scheduleHideTaskbar();
        } else if (p.type === "drop") {
          setDropping(false);
          const scale = window.devicePixelRatio || 1;
          const x = p.position.x / scale;
          const y = p.position.y / scale;
          const r = trayRef.current?.getBoundingClientRect();
          if (r && x >= r.left - 24 && x <= r.right + 24 && y >= r.top - 60 && y <= r.bottom + 24) {
            void shelfAdd(p.paths);
          }
          scheduleHideTaskbar();
        }
      })
      .then((fn) => {
        if (alive) unlisten = fn;
        else fn();
      })
      .catch(() => undefined);
    return () => {
      alive = false;
      unlisten?.();
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Scroll on an app icon or on the music chip: that app's own volume, shown briefly.
  const [volBadge, setVolBadge] = useState<{ key: string; text: string } | null>(null);
  const volBadgeTimer = useRef(0);
  const lastVolWheel = useRef(0);
  const nudgeAppVolume = useCallback((key: string, target: string, deltaY: number, label?: string) => {
    const now = performance.now();
    const step = now - lastVolWheel.current < 60 ? 0.04 : 0.02;
    lastVolWheel.current = now;
    void api
      .appVolumeAdjust(target, deltaY < 0 ? step : -step)
      .then((vol) => {
        window.clearTimeout(volBadgeTimer.current);
        const pct = vol ? Math.round(vol.level * 100) : null;
        setVolBadge({
          key,
          text: pct == null ? (label ? `${label}: silent` : "–") : label ? `${label} ${pct}%` : String(pct),
        });
        volBadgeTimer.current = window.setTimeout(() => setVolBadge(null), 1200);
      })
      .catch(() => undefined);
  }, []);

  // Always shown: keep the bar's strip so maximized windows end above it.
  const reserveHeight =
    !edit && chrome.always && chrome.reserve && chrome.edge === "bottom"
      ? BAR_HEIGHT[chrome.size] + (chrome.span === "full" ? 0 : BAR_OFFSET)
      : 0;
  useEffect(() => {
    void api.setDockReserve(reserveHeight).catch(() => undefined);
  }, [reserveHeight]);
  useEffect(() => {
    return () => void api.setDockReserve(0).catch(() => undefined);
  }, []);

  // Coalesce slider and wheel changes to one volume call per frame.
  const volumeTarget = useRef<number | null>(null);
  const volumeFrame = useRef(0);
  const setVolume = useCallback(
    (level: number) => {
      volumeTarget.current = Math.min(1, Math.max(0, level));
      if (volumeFrame.current) return;
      volumeFrame.current = window.requestAnimationFrame(() => {
        volumeFrame.current = 0;
        if (volumeTarget.current != null) void commitVolume(volumeTarget.current);
      });
    },
    [commitVolume],
  );

  const themeStyle = barThemeVars(chrome.theme);
  const vertical = dockIsVertical(chrome.edge);
  const tint = palette[0] ?? null;
  const ambientOn = chrome.ambient && Boolean(nowPlaying?.playing) && palette.length > 0;
  const ambientStyle = ambientOn
    ? ({
        "--amb-1": palette[0],
        "--amb-2": palette[1] ?? palette[0],
        "--amb-3": palette[2] ?? palette[1] ?? palette[0],
      } as CSSProperties)
    : undefined;

  const onMediaAction = useCallback(
    (action: "previous" | "toggle" | "next") => void runNowPlayingMedia(action),
    [runNowPlayingMedia],
  );

  const renderApp = (item: DockItem) => {
    const running = item.appGroup ? item.appGroup.windows.length > 0 : false;
    const signals = item.signals && signalsActive(item.signals) ? item.signals : null;
    return (
      <button
        key={item.id}
        type="button"
        data-mag-slot
        className={`bar-app${item.Icon ? " bar-app--system" : ""}${item.active ? " is-active" : ""}${item.minimized ? " is-minimized" : ""}${running ? " is-running" : ""}`}
        data-app-id={item.appGroup?.id}
        onClick={item.onClick}
        aria-label={item.label}
        onMouseEnter={(e) => {
          keepTaskbarVisible();
          if (item.appGroup) schedulePreviewForApp(e.currentTarget, item.appGroup);
        }}
        onFocus={(e) => {
          keepTaskbarVisible();
          if (item.appGroup) schedulePreviewForApp(e.currentTarget, item.appGroup);
        }}
        onBlur={() => {
          if (item.app) clearAppHover();
        }}
        onWheel={(e) => {
          if (item.appGroup) nudgeAppVolume(item.id, item.appGroup.exeName, e.deltaY);
        }}
      >
        <span className="bar-app__icon" data-mag-icon>
          <GlyphContent item={item} />
          {volBadge?.key === item.id ? (
            <span key={volBadge.text} className="bar-app__vol" role="status">
              {volBadge.text}
            </span>
          ) : null}
          <span className="bar-app__label" aria-hidden="true">
            {shortLabel(item.label, 32)}
          </span>
        </span>
        {signals ? (
          <span className="bar-app__signals">
            {signals.onCall ? <i className="bar-signal bar-signal--call" title="Call" /> : null}
            {signals.downloading ? <i className="bar-signal bar-signal--download" title="Downloading" /> : null}
            {signals.error ? <i className="bar-signal bar-signal--error" title="Needs attention" /> : null}
            {signals.unread > 0 ? (
              <i className="bar-signal bar-signal--unread" title={`${signals.unread} unread`}>
                {signals.unread > 1 ? (signals.unread > 9 ? "9+" : signals.unread) : null}
              </i>
            ) : null}
          </span>
        ) : null}
        <span className="bar-app__dot" aria-hidden="true" />
      </button>
    );
  };

  const renderPreview = () => {
    if (!preview) return null;
    const isMulti = preview.items.length > 1;
    return (
      <div
        className={`dock__preview dock__preview--${preview.edge}${
          previewEnterSession.current === previewSession.current && !preview.loading
            ? " dock__preview--enter"
            : ""
        }`}
        style={previewStyle(preview)}
        onMouseEnter={() => {
          previewHover.current = true;
        }}
        onMouseLeave={() => {
          previewHover.current = false;
          window.setTimeout(() => {
            if (!previewHover.current) closePreview();
          }, 260);
        }}
      >
        {isMulti ? (
          <header className="dock__preview-head">{shortLabel(preview.label, 36)}</header>
        ) : (
          <header className="dock__preview-head dock__preview-head--single">
            {shortLabel(preview.label, 36)}
            {preview.items.some((item) => item.live) ? (
              <span className="dock__preview-live-badge">Live</span>
            ) : null}
          </header>
        )}
        <div
          className={`dock__preview-row${preview.items.length === 1 ? " is-single" : " is-multi"}`}
        >
          {preview.loading
            ? preview.items.map((item) => (
                <div
                  key={item.hwnd}
                  className="dock__preview-card dock__preview-card--loading"
                  style={{ width: stripPreviewSize(item, isMulti).width }}
                >
                  <div
                    className="dock__preview-thumb dock__preview-thumb--loading"
                    style={{
                      width: stripPreviewSize(item, isMulti).width,
                      height: stripPreviewSize(item, isMulti).height,
                    }}
                  />
                  <span className="dock__preview-title">{shortLabel(item.title, 42)}</span>
                </div>
              ))
            : preview.items.map((item, index) => {
                const minimized = windowMinimized(runningApps, item.hwnd);
                return (
                <div
                  key={item.hwnd}
                  className={`dock__preview-card${item.live ? " is-live" : ""}${
                    preview.hoveredHwnd === item.hwnd ? " is-hovered" : ""
                  }`}
                  style={{
                    width: stripPreviewSize(item, isMulti).width,
                    ["--fan-offset" as string]: `${(index - (preview.items.length - 1) / 2) * 4}px`,
                  }}
                  onMouseEnter={() => {
                    setPreview((current) =>
                      current ? { ...current, hoveredHwnd: item.hwnd } : current,
                    );
                  }}
                >
                  <button
                    type="button"
                    className="dock__preview-open"
                    onClick={() => {
                      void api.activateDockApp(item.hwnd, null);
                      closePreview();
                    }}
                  >
                    <div
                      className="dock__preview-thumb"
                      style={{
                        width: stripPreviewSize(item, isMulti).width,
                        height: stripPreviewSize(item, isMulti).height,
                      }}
                    >
                      {item.thumbnail ? (
                        <img src={item.thumbnail} alt="" draggable={false} />
                      ) : preview.icon ? (
                        <div className="dock__preview-fallback">
                          <img src={preview.icon} alt="" draggable={false} />
                        </div>
                      ) : (
                        <div className="dock__preview-fallback">
                          <span>{shortLabel(item.title, 24)}</span>
                        </div>
                      )}
                    </div>
                    <span className="dock__preview-title">{shortLabel(item.title, 42)}</span>
                  </button>
                  <div className="dock__preview-actions">
                    <button
                      type="button"
                      onClick={() => void runWindowAction(item.hwnd, minimized ? "restore" : "minimize")}
                    >
                      {minimized ? "Restore" : "Minimize"}
                    </button>
                    <button type="button" onClick={() => void runWindowAction(item.hwnd, "maximize")}>
                      Maximize
                    </button>
                    <button
                      type="button"
                      className="dock__preview-action--close"
                      onClick={() => void runWindowAction(item.hwnd, "close")}
                    >
                      Close
                    </button>
                  </div>
                </div>
                );
              })}
        </div>
      </div>
    );
  };

  const renderPopContent = (id: PopId) => {
    switch (id) {
      case "start":
        return (
          <StartMenu
            onShowHub={onShowHub}
            onOpenDesktop={onOpenDesktop}
            onEdit={onEdit}
            onGallery={onGallery}
            onTogglePanel={onTogglePanel}
            onHideDesktop={onHideDesktop}
            onSettings={() => {
              const anchor = popRef.current?.anchor;
              if (anchor) {
                setLeaving(null);
                setPop({ id: "settings", anchor });
              }
            }}
            onClose={closePop}
          />
        );
      case "search":
        return <SearchResults search={search} />;
      case "music":
        return (
          <MusicFlyout
            media={nowPlaying}
            busy={nowPlayingBusy}
            onMedia={onMediaAction}
            tint={tint}
            onDetach={() => {
              setMini(null);
              closePop();
            }}
          />
        );
      case "calendar":
        return <CalendarPanel events={events} onAdded={refreshEvents} />;
      case "system":
        return <SystemPanel stats={stats} history={cpuHistory} />;
      case "volume":
        return <VolumePanel controls={controls} onVolume={setVolume} onMute={(m) => void setMuted(m)} />;
      case "tray":
        return <TrayPanel icons={trayIcons} onPick={closePop} />;
      case "keyboard":
        return (
          <KeyboardPanel
            layouts={layouts}
            onPick={(layoutId) => {
              void switchTo(layoutId);
              closePop();
            }}
          />
        );
      case "clock":
        return (
          <ClockPanel
            timer={timer}
            onTogglePanel={() => {
              closePop();
              onTogglePanel();
            }}
          />
        );
      case "shelf":
        return <ShelfPanel shelf={shelf} />;
      case "settings":
        return <DockChromePanel chrome={chrome} onChange={updateChrome} />;
      default:
        return null;
    }
  };

  const renderPopover = (entry: OpenPop, closing: boolean) => (
    <BarPopover
      key={`${entry.id}${closing ? "-out" : ""}`}
      anchor={entry.anchor}
      bar={nativeActive ? nativeBarEl.current : trayRef.current}
      edge={chrome.edge}
      width={POP_WIDTH[entry.id]}
      closing={closing}
      onClosed={() => setLeaving(null)}
      themeStyle={themeStyle}
      className={`bar-pop--${entry.id}`}
      label={POP_LABEL[entry.id]}
    >
      {renderPopContent(entry.id)}
    </BarPopover>
  );

  const dockClass = `dock dock--edge-${chrome.edge}${chrome.span === "full" ? " dock--full" : ""}${chrome.always ? " dock--always" : ""}${taskbarActive ? " dock--revealed" : ""}${dockRaised || preview || pop ? " dock--raised" : ""}${preview ? " has-preview" : ""}${vertical ? " dock--vertical" : ""} dock--size-${chrome.size}`;

  if (edit) {
    const editItems: DockItem[] = [
      { id: "done", label: "Done", glyph: "", Icon: CheckIcon, icon: null, onClick: onDone, active: true },
      { id: "add", label: "Add widget", glyph: "", Icon: PlusIcon, icon: null, onClick: onGallery },
      { id: "hub", label: "Hub", glyph: "", Icon: HomeIcon, icon: null, onClick: onShowHub },
    ];
    return (
      <div
        ref={dockRef}
        className={`${dockClass} dock--edit dock--revealed dock--always`}
        style={themeStyle}
        role="toolbar"
        aria-label="Taskbar"
      >
        <div ref={trayRef} className="dock__tray">
          <div className="bar bar--edit">
            <span className="bar__edit-label">Editing widgets</span>
            <div className="bar-apps">{editItems.map(renderApp)}</div>
          </div>
        </div>
      </div>
    );
  }

  const liveLayout: DockLayout = {
    gaming,
    session: gaming ? null : detectDockSession(agent.context?.foregroundApp),
  };
  liveLayoutRef.current = liveLayout;
  const layout = frozenLayout ?? liveLayout;

  const holdLayout = () => setFrozenLayout(liveLayoutRef.current);

  const appItems: DockItem[] = orderAppsForSession(runningApps, layout.session).map((app) => ({
    id: app.id,
    label: app.exeName.replace(/\.exe$/i, "") || "App",
    glyph: appGlyph(app),
    icon: app.icon,
    onClick: () => activateGroup(app),
    active: app.focused,
    minimized: app.minimized,
    pinned: app.pinned,
    stacked: app.windows.length,
    app: true,
    appGroup: app,
    signals: signalsForApp(app, activities, badges),
  }));

  const startOpen = pop?.id === "start" || pop?.id === "settings";

  return (
    <>
      {pop ? <div className="bar-backdrop" aria-hidden="true" onPointerDown={closePop} /> : null}
      {nativeActive ? null : (
        <>
      {!taskbarActive ? (
        <div
          className={`dock-reveal dock-reveal--${chrome.edge}`}
          aria-hidden="true"
          onMouseEnter={() => {
            holdLayout();
            keepTaskbarVisible();
          }}
        />
      ) : null}
      <div
        ref={dockRef}
        className={dockClass}
        style={themeStyle}
        onMouseEnter={() => {
          holdLayout();
          keepTaskbarVisible();
        }}
        onMouseLeave={() => {
          setFrozenLayout(null);
          hoverAppId.current = null;
          scheduleHideTaskbar();
          if (!previewOpenRef.current) return;
          previewHover.current = false;
          window.setTimeout(() => {
            if (!previewHover.current) closePreview();
          }, 280);
        }}
        role="toolbar"
        aria-label="Taskbar"
      >
        <div ref={trayRef} className="dock__tray">
          <div
            ref={barRef}
            className={`bar${ambientOn ? " has-ambient" : ""}`}
            style={ambientStyle}
            onContextMenu={(e) => {
              if ((e.target as HTMLElement).closest(".bar-app, .bar-tile")) return;
              e.preventDefault();
              togglePop("settings", e.currentTarget);
            }}
          >
            <button
              type="button"
              className={`bar-start-btn${startOpen ? " is-open" : ""}`}
              aria-label="Start"
              aria-haspopup="dialog"
              aria-expanded={startOpen}
              style={startColorVars(chrome.startColor)}
              onClick={(e) => togglePop("start", e.currentTarget)}
            >
              <CapsuleGlyph size={chrome.size === "small" ? 18 : chrome.size === "large" ? 26 : 22} />
            </button>
            {appItems.length > 0 ? (
              <>
                <div
                  ref={appsRef}
                  className="bar-apps"
                  onMouseMove={(e) => onTrayMouseMove(vertical ? e.clientY : e.clientX)}
                  onMouseLeave={() => {
                    window.setTimeout(() => {
                      if (!previewHover.current) clearAppHover();
                    }, 180);
                  }}
                >
                  {appItems.map(renderApp)}
                </div>
                <span className="bar-sep" aria-hidden="true" />
              </>
            ) : null}
            <div className="bar-widgets">
              {layout.gaming ? <DockGamingStrip activity={layout.gaming} /> : null}
              <Collapsible value={shelf.items.length > 0 || dropping ? { n: shelf.items.length, dropping } : null}>
                {(v) => (
                  <ShelfChip count={v.n} dropping={dropping} open={pop?.id === "shelf"} onToggle={togglePop} />
                )}
              </Collapsible>
              <Collapsible value={nowPlaying && nowPlaying.title.trim() ? nowPlaying : null}>
                {(media) => (
                  <MusicTile
                    media={nowPlaying ?? media}
                    busy={nowPlayingBusy}
                    onMedia={onMediaAction}
                    open={pop?.id === "music"}
                    onToggle={togglePop}
                    onDetach={(x, y) => setMini({ x, y })}
                    onWheel={(deltaY) =>
                      nowPlaying?.app && nudgeAppVolume("music", nowPlaying.app, deltaY, friendlyApp(nowPlaying.app))
                    }
                    badge={volBadge?.key === "music" ? volBadge.text : null}
                  />
                )}
              </Collapsible>
              {chrome.chips.search ? (
                <SearchTile search={search} open={pop?.id === "search"} onToggle={togglePop} onOpen={openPop} />
              ) : null}
              {chrome.chips.calendar ? (
                <CalendarTile open={pop?.id === "calendar"} onToggle={togglePop} events={events} />
              ) : null}
              {chrome.chips.system ? (
                <SystemTile open={pop?.id === "system"} onToggle={togglePop} stats={stats} />
              ) : null}
              {chrome.chips.volume ? (
                <VolumeTile
                  open={pop?.id === "volume"}
                  onToggle={togglePop}
                  controls={controls}
                  onVolume={setVolume}
                  onMute={(m) => void setMuted(m)}
                />
              ) : null}
              {chrome.chips.tray && trayIcons.length > 0 ? (
                <TrayTile open={pop?.id === "tray"} onToggle={togglePop} count={trayIcons.length} />
              ) : null}
              {chrome.chips.keyboard ? (
                <KeyboardTile open={pop?.id === "keyboard"} onToggle={togglePop} layouts={layouts} />
              ) : null}
              {chrome.chips.clock ? <ClockTile open={pop?.id === "clock"} onToggle={togglePop} timer={timer} /> : null}
            </div>
            <button
              type="button"
              className="bar-desktop-line"
              aria-label="Show desktop"
              title="Show desktop"
              onClick={() => void api.showDesktop()}
            />
          </div>
        </div>
      </div>
        </>
      )}
      {pop ? renderPopover(pop, false) : null}
      {leaving && leaving.id !== pop?.id ? renderPopover(leaving, true) : null}
      {mini !== false ? (
        <MiniPlayer
          media={nowPlaying}
          busy={nowPlayingBusy}
          onMedia={onMediaAction}
          tint={tint}
          themeStyle={themeStyle}
          at={mini}
          bar={nativeActive ? nativeBarEl.current : trayRef.current}
          lyrics={lyrics}
          onDock={() => setMini(false)}
        />
      ) : null}
      {preview ? createPortal(renderPreview(), document.body) : null}
    </>
  );
}
