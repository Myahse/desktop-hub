import { useCallback, useEffect, useState } from "react";
import { api } from "@/lib/api";

type MediaControls = {
  volume: number;
  muted: boolean;
};

/** Lightweight volume read for expanded media island. */
export function useIslandMediaControls(active: boolean) {
  const [controls, setControls] = useState<MediaControls | null>(null);

  const refresh = useCallback(async () => {
    try {
      const snap = await api.getSystemControlsQuick();
      setControls({ volume: snap.volume, muted: snap.muted });
    } catch {
      setControls(null);
    }
  }, []);

  useEffect(() => {
    if (!active) {
      setControls(null);
      return;
    }
    void refresh();
    const timer = window.setInterval(() => void refresh(), 2000);
    return () => window.clearInterval(timer);
  }, [active, refresh]);

  const setVolume = useCallback(async (level: number) => {
    const snap = await api.setMasterVolume(level);
    setControls({ volume: snap.volume, muted: snap.muted });
  }, []);

  const toggleMute = useCallback(async () => {
    const snap = await api.setMute(!(controls?.muted ?? false));
    setControls({ volume: snap.volume, muted: snap.muted });
  }, [controls?.muted]);

  return { controls, setVolume, toggleMute, refresh };
}
