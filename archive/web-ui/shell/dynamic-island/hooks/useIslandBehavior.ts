import { useCallback, useEffect, useState } from "react";
import {
  DEFAULT_ISLAND_BEHAVIOR,
  type IslandBehaviorState,
  type IslandExpandTrigger,
  type IslandPinMode,
} from "@/shell/dynamic-island/types/behavior";

export function useIslandBehavior(enabled = true) {
  const [behavior, setBehavior] = useState<IslandBehaviorState>(DEFAULT_ISLAND_BEHAVIOR);

  const setPinned = useCallback((pinned: boolean) => {
    setBehavior((prev) => ({ ...prev, pinned, pinMode: pinned ? prev.pinMode : "none" }));
  }, []);

  const togglePin = useCallback(() => {
    setBehavior((prev) => ({
      ...prev,
      pinned: !prev.pinned,
      pinMode: !prev.pinned ? prev.pinMode : "none",
    }));
  }, []);

  const setPinMode = useCallback((pinMode: IslandPinMode) => {
    setBehavior((prev) => ({
      ...prev,
      pinned: pinMode !== "none",
      pinMode,
    }));
  }, []);

  const cyclePinMode = useCallback(() => {
    setBehavior((prev) => {
      const order: IslandPinMode[] = ["none", "performance", "network"];
      const idx = order.indexOf(prev.pinMode);
      const next = order[(idx + 1) % order.length];
      return { ...prev, pinned: next !== "none", pinMode: next };
    });
  }, []);

  const setExpandTrigger = useCallback((expandTrigger: IslandExpandTrigger) => {
    setBehavior((prev) => ({ ...prev, expandTrigger }));
  }, []);

  const collapse = useCallback(() => {
    setBehavior((prev) => ({ ...prev, pinned: false, pinMode: "none" }));
  }, []);

  useEffect(() => {
    if (!enabled) collapse();
  }, [enabled, collapse]);

  return {
    behavior,
    setPinned,
    togglePin,
    setPinMode,
    cyclePinMode,
    setExpandTrigger,
    collapse,
  };
}
