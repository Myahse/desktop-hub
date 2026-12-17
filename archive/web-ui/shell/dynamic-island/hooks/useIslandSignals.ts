import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "@/lib/api";
import type { IslandSignalsSnapshot } from "@/lib/types";

/** FPS, active downloads, and hardware plug events from the native island signals stream. */
export function useIslandSignals(enabled = true) {
  const [signals, setSignals] = useState<IslandSignalsSnapshot | null>(null);
  const latest = useRef<IslandSignalsSnapshot | null>(null);

  useEffect(() => {
    if (!enabled) return;

    let disposed = false;

    const apply = (next: IslandSignalsSnapshot) => {
      latest.current = next;
      setSignals(next);
    };

    void api.getIslandSignals().then((s) => {
      if (!disposed) apply(s);
    });
    void api.islandSignalsSubscribe();

    const unlistenPromise = listen<IslandSignalsSnapshot>("island-signals", (event) => {
      if (!disposed && event.payload) apply(event.payload);
    });

    return () => {
      disposed = true;
      void api.islandSignalsUnsubscribe();
      void unlistenPromise.then((fn) => fn());
    };
  }, [enabled]);

  return signals ?? latest.current;
}
