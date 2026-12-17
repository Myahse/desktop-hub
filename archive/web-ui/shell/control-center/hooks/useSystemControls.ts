import { useCallback, useEffect, useRef, useState } from "react";
import { api } from "@/lib/api";
import type { SystemControlsSnapshot } from "@/lib/types";

function defaultControls(
  prev: SystemControlsSnapshot | null,
  patch: Partial<SystemControlsSnapshot>,
): SystemControlsSnapshot {
  return {
    volume: patch.volume ?? prev?.volume ?? 0.5,
    muted: patch.muted ?? prev?.muted ?? false,
    brightness: patch.brightness !== undefined ? patch.brightness : (prev?.brightness ?? null),
    media: patch.media !== undefined ? patch.media : (prev?.media ?? null),
  };
}

export function useSystemControls(open = false) {
  const [controls, setControls] = useState<SystemControlsSnapshot | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const adjustingRef = useRef(false);

  const refreshQuick = useCallback(async () => {
    if (adjustingRef.current) return;
    try {
      const snap = await api.getSystemControlsQuick();
      setControls((prev) => defaultControls(prev, snap));
    } catch {
      if (!adjustingRef.current) setControls(null);
    }
  }, []);

  const refreshFull = useCallback(async () => {
    if (adjustingRef.current) return;
    try {
      const snap = await api.getSystemControls();
      setControls(snap);
    } catch {
      if (!adjustingRef.current) setControls(null);
    }
  }, []);

  useEffect(() => {
    if (!open) return;
    let alive = true;
    const runQuick = async () => {
      if (!alive || adjustingRef.current) return;
      await refreshQuick();
    };
    const runFull = async () => {
      if (!alive || adjustingRef.current) return;
      await refreshFull();
    };
    void runQuick();
    const fullBoot = window.setTimeout(() => void runFull(), 900);
    const quickTimer = window.setInterval(() => void runQuick(), 12000);
    const fullTimer = window.setInterval(() => void runFull(), 30000);
    return () => {
      alive = false;
      window.clearTimeout(fullBoot);
      window.clearInterval(quickTimer);
      window.clearInterval(fullTimer);
    };
  }, [open, refreshQuick, refreshFull]);

  const apply = useCallback(
    async (fn: () => Promise<SystemControlsSnapshot>) => {
      setBusy(true);
      setError(null);
      try {
        const snap = await fn();
        setControls((prev) => defaultControls(prev, snap));
      } catch (e) {
        setError(e instanceof Error ? e.message : String(e));
        await refreshQuick();
      } finally {
        setBusy(false);
      }
    },
    [refreshQuick],
  );

  const beginAdjust = useCallback(() => {
    adjustingRef.current = true;
  }, []);

  const commitVolume = useCallback(async (level: number) => {
    const clamped = Math.min(1, Math.max(0, level));
    setControls((prev) => defaultControls(prev, { volume: clamped }));
    setError(null);
    try {
      const snap = await api.setMasterVolume(clamped);
      setControls((prev) => defaultControls(prev, snap));
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
      await refreshQuick();
    } finally {
      adjustingRef.current = false;
    }
  }, [refreshQuick]);

  const commitBrightness = useCallback(async (level: number) => {
    const clamped = Math.min(100, Math.max(1, Math.round(level)));
    setControls((prev) => defaultControls(prev, { brightness: clamped }));
    setError(null);
    try {
      const snap = await api.setBrightness(clamped);
      setControls((prev) => defaultControls(prev, snap));
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
      await refreshFull();
    } finally {
      adjustingRef.current = false;
    }
  }, [refreshFull]);

  return {
    controls,
    busy,
    error,
    setError,
    refresh: refreshFull,
    beginAdjust,
    commitVolume,
    commitBrightness,
    nudgeVolume: async (direction: "up" | "down") => {
      setError(null);
      try {
        const snap = await api.volumeNudge(direction);
        setControls((prev) => defaultControls(prev, snap));
      } catch (e) {
        setError(e instanceof Error ? e.message : String(e));
        await refreshQuick();
      }
    },
    setMuted: (muted: boolean) => apply(() => api.setMute(muted)),
    runPower: async (action: string) => {
      setBusy(true);
      setError(null);
      try {
        await api.powerAction(action);
      } catch (e) {
        setError(e instanceof Error ? e.message : String(e));
      } finally {
        setBusy(false);
      }
    },
    runMedia: async (action: string) => {
      setBusy(true);
      setError(null);
      try {
        await api.mediaTransport(action);
        await refreshFull();
      } catch (e) {
        setError(e instanceof Error ? e.message : String(e));
      } finally {
        setBusy(false);
      }
    },
  };
}
