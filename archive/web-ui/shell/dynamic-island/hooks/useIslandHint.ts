import { useCallback, useLayoutEffect, useRef, type RefObject } from "react";
import { reportIslandHint, resetIslandHintCache } from "@/shell/dynamic-island/lib/island-hint";

const ISLAND_MOTION_MS = 480;

type Options = {
  visible: boolean;
  anchorRef: RefObject<HTMLElement | null>;
  controlsRef: RefObject<HTMLElement | null>;
  controlsOpen: boolean;
  expanded: boolean;
  /** Re-run hint sync when layout drivers change */
  deps: unknown[];
};

export function useIslandHint({
  visible,
  anchorRef,
  controlsRef,
  controlsOpen,
  expanded,
  deps,
}: Options) {
  const hintTimerRef = useRef<number | undefined>(undefined);

  const sync = useCallback(() => {
    reportIslandHint(
      anchorRef.current,
      controlsOpen ? controlsRef.current : null,
      visible,
    );
  }, [visible, controlsOpen, anchorRef, controlsRef]);

  useLayoutEffect(() => {
    window.clearTimeout(hintTimerRef.current);

    if (!visible) {
      reportIslandHint(null, null, false);
      return;
    }

    const schedule = () => {
      window.clearTimeout(hintTimerRef.current);
      hintTimerRef.current = window.setTimeout(sync, controlsOpen ? 32 : 12);
    };

    sync();
    schedule();

    const anchor = anchorRef.current;
    const onTransitionEnd = (event: TransitionEvent) => {
      if (event.target instanceof HTMLElement && event.target.classList.contains("di-hub")) {
        sync();
      }
    };

    anchor?.addEventListener("transitionend", onTransitionEnd);
    window.addEventListener("resize", schedule);

    let observer: ResizeObserver | undefined;
    if (typeof ResizeObserver !== "undefined" && anchor) {
      observer = new ResizeObserver(schedule);
      observer.observe(anchor);
      anchor.querySelectorAll(".di-hub, .macbar__island-row").forEach((node) => {
        observer?.observe(node);
      });
    }

    return () => {
      anchor?.removeEventListener("transitionend", onTransitionEnd);
      window.removeEventListener("resize", schedule);
      observer?.disconnect();
      window.clearTimeout(hintTimerRef.current);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps -- deps passed explicitly
  }, [visible, controlsOpen, expanded, sync, ...deps]);

  useLayoutEffect(() => {
    if (!visible || !expanded) return;
    sync();
    const raf1 = window.requestAnimationFrame(() => {
      sync();
      window.requestAnimationFrame(sync);
    });
    const t = window.setTimeout(sync, ISLAND_MOTION_MS);
    return () => {
      window.cancelAnimationFrame(raf1);
      window.clearTimeout(t);
    };
  }, [visible, expanded, sync]);

  return { syncHint: sync, resetHintCache: resetIslandHintCache };
}
