import { useEffect, useRef, useState } from "react";
import { api } from "@/lib/api";

const POLL_MS = 80;
const COLLAPSE_DELAY_MS = 320;

/** Tracks cursor over the menubar / island zone with hysteresis so expand/collapse feels smooth. */
export function useIslandHover(enabled: boolean) {
  const [over, setOver] = useState(false);
  const collapseTimer = useRef<number | undefined>(undefined);

  useEffect(() => {
    if (!enabled) {
      setOver(false);
      return;
    }

    let alive = true;

    const sync = async () => {
      if (!alive) return;
      try {
        const nativeOver = await api.menubarUnderCursor();
        if (!alive) return;
        if (nativeOver) {
          window.clearTimeout(collapseTimer.current);
          setOver(true);
        } else {
          window.clearTimeout(collapseTimer.current);
          collapseTimer.current = window.setTimeout(() => {
            if (alive) setOver(false);
          }, COLLAPSE_DELAY_MS);
        }
      } catch {
        if (alive) setOver(false);
      }
    };

    void sync();
    const timer = window.setInterval(() => void sync(), POLL_MS);
    return () => {
      alive = false;
      window.clearInterval(timer);
      window.clearTimeout(collapseTimer.current);
    };
  }, [enabled]);

  return over;
}
