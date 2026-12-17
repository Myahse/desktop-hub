import { useEffect, useRef, useState } from "react";

type Options = {
  positionMs?: number | null;
  durationMs?: number | null;
  playing?: boolean;
};

const TICK_MS = 100;

/**
 * Smooth playback position between GSMTC polls.
 * Re-anchors whenever the backend reports a new position or play state changes.
 */
export function useLiveMediaPosition({ positionMs, durationMs, playing = false }: Options) {
  const [livePosition, setLivePosition] = useState(() => Math.max(0, positionMs ?? 0));
  const anchorRef = useRef({ position: Math.max(0, positionMs ?? 0), at: performance.now() });
  const lastPaintRef = useRef(0);

  useEffect(() => {
    const pos = Math.max(0, positionMs ?? 0);
    anchorRef.current = { position: pos, at: performance.now() };
    setLivePosition(pos);
    lastPaintRef.current = 0;
  }, [positionMs, playing]);

  useEffect(() => {
    if (!playing || durationMs == null || durationMs <= 0) return;

    let raf = 0;

    const tick = (now: number) => {
      const { position, at } = anchorRef.current;
      const elapsed = now - at;
      const next = Math.min(position + elapsed, durationMs);

      if (lastPaintRef.current === 0 || now - lastPaintRef.current >= TICK_MS || next >= durationMs) {
        lastPaintRef.current = now;
        setLivePosition(next);
      }

      if (next < durationMs) {
        raf = window.requestAnimationFrame(tick);
      }
    };

    raf = window.requestAnimationFrame(tick);
    return () => window.cancelAnimationFrame(raf);
  }, [playing, durationMs, positionMs]);

  return {
    positionMs: livePosition,
    durationMs: durationMs ?? null,
  };
}
