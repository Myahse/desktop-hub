import { useCallback, useEffect, useRef, useState } from "react";
import { emit, listen } from "@tauri-apps/api/event";
import { api } from "@/lib/api";
import { DEFAULT_DESKTOP_LAYOUT } from "@/widgets/layout/defaultLayout";
import type { DesktopLayout } from "@/widgets/types";
import { normalizeLayout } from "@/widgets/layout/layoutUtils";

/**
 * The saved layout is the source of truth; what renders is that layout fitted to the
 * current window. The overlay windows load hidden at a small default size and only
 * later grow to full screen, so fitting is redone on every resize and is never saved
 * on its own: only tiles the user actually changed are written back.
 */
export function useDesktopLayout() {
  const saveTimer = useRef<number | undefined>(undefined);
  const savedRef = useRef<DesktopLayout>(DEFAULT_DESKTOP_LAYOUT);
  const shownRef = useRef<DesktopLayout>(DEFAULT_DESKTOP_LAYOUT);
  const [layout, setShown] = useState<DesktopLayout>(DEFAULT_DESKTOP_LAYOUT);
  const [ready, setReady] = useState(false);

  const setLayout = useCallback((saved: DesktopLayout) => {
    savedRef.current = saved;
    const fitted = normalizeLayout(saved);
    shownRef.current = fitted;
    setShown(fitted);
  }, []);

  const persist = useCallback((next: DesktopLayout) => {
    window.clearTimeout(saveTimer.current);
    saveTimer.current = window.setTimeout(() => {
      void api.setDesktopLayout(next).then(() => {
        void emit("desktop-layout-changed", next);
      });
    }, 400);
  }, []);

  const updateLayout = useCallback(
    (updater: (prev: DesktopLayout) => DesktopLayout) => {
      const shown = shownRef.current;
      const next = updater(shown);
      // Updaters return untouched tiles as the same objects; those keep their saved
      // (unfitted) position instead of whatever the current window squeezed them to.
      const shownById = new Map(shown.tiles.map((t) => [t.id, t]));
      const savedById = new Map(savedRef.current.tiles.map((t) => [t.id, t]));
      const saved: DesktopLayout = {
        ...next,
        tiles: next.tiles.map((t) =>
          shownById.get(t.id) === t ? (savedById.get(t.id) ?? t) : t,
        ),
      };
      setLayout(saved);
      persist(saved);
      void emit("desktop-layout-changed", saved);
    },
    [persist, setLayout],
  );

  useEffect(() => {
    void (async () => {
      try {
        setLayout(await api.getDesktopLayout());
      } catch {
        setLayout(DEFAULT_DESKTOP_LAYOUT);
      } finally {
        setReady(true);
      }
    })();

    let disposed = false;
    const unsubs: Array<() => void> = [];
    void listen<DesktopLayout>("desktop-layout-changed", (event) => {
      if (disposed || !event.payload) return;
      setLayout(event.payload);
    }).then((fn) => unsubs.push(fn));

    let refitTimer: number | undefined;
    const refit = () => {
      window.clearTimeout(refitTimer);
      refitTimer = window.setTimeout(() => setLayout(savedRef.current), 150);
    };
    window.addEventListener("resize", refit);

    return () => {
      disposed = true;
      unsubs.forEach((fn) => fn());
      window.clearTimeout(saveTimer.current);
      window.clearTimeout(refitTimer);
      window.removeEventListener("resize", refit);
    };
  }, [setLayout]);

  return { layout, setLayout, updateLayout, ready };
}
