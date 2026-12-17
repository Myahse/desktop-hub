import { useEffect, useRef, useState, type ReactNode, type RefObject } from "react";
import { api } from "@/lib/api";

/** Lucent's Start mark: a small glass capsule with a bright upper rim. */
export function CapsuleGlyph({ size = 22 }: { size?: number }) {
  const h = Math.round(size * 0.5);
  return (
    <svg width={size} height={h} viewBox="0 0 44 22" aria-hidden="true" focusable="false" className="bar-capsule">
      <defs>
        <linearGradient id="bar-capsule-body" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="currentColor" stopOpacity="0.5" />
          <stop offset="0.55" stopColor="currentColor" stopOpacity="0.12" />
          <stop offset="1" stopColor="currentColor" stopOpacity="0.32" />
        </linearGradient>
        <linearGradient id="bar-capsule-rim" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="currentColor" stopOpacity="1" />
          <stop offset="1" stopColor="currentColor" stopOpacity="0.45" />
        </linearGradient>
      </defs>
      <rect x="2" y="2" width="40" height="18" rx="9" fill="url(#bar-capsule-body)" stroke="url(#bar-capsule-rim)" strokeWidth="2.4" />
      <rect x="9" y="5.5" width="26" height="3" rx="1.5" fill="currentColor" opacity="0.55" />
    </svg>
  );
}

type Phase = "in" | "shown" | "out";

/**
 * A chip that comes and goes (music, shelf): its width opens from nothing so the
 * bar grows around it smoothly, and it keeps showing its last content while it
 * closes.
 */
export function Collapsible<T>({
  value,
  children,
}: {
  value: T | null | undefined;
  children: (value: T) => ReactNode;
}) {
  const [held, setHeld] = useState<T | null>(value ?? null);
  const [phase, setPhase] = useState<Phase>(value ? "shown" : "out");

  useEffect(() => {
    if (value) {
      setHeld(value);
      setPhase((p) => (p === "shown" ? p : "in"));
      const raf = window.requestAnimationFrame(() => window.requestAnimationFrame(() => setPhase("shown")));
      return () => window.cancelAnimationFrame(raf);
    }
    setPhase("out");
    const timer = window.setTimeout(() => setHeld(null), 460);
    return () => window.clearTimeout(timer);
  }, [value]);

  if (!held) return null;
  return (
    <div className={`bar-collapse is-${phase}`} aria-hidden={phase === "out"}>
      <div className="bar-collapse__inner">{children(held)}</div>
    </div>
  );
}

const BEAT_POLL_MS = 90;

/**
 * "It moves with the music": writes the sound level to --beat on the bar, smoothed,
 * so its colour glow breathes with what is playing. No React state per frame.
 */
export function useBeat(target: RefObject<HTMLElement | null>, active: boolean) {
  const level = useRef(0);
  useEffect(() => {
    const el = target.current;
    if (!el) return;
    if (!active || window.matchMedia?.("(prefers-reduced-motion: reduce)").matches) {
      el.style.setProperty("--beat", "0");
      return;
    }
    let alive = true;
    let peak = 0;
    let frame = 0;
    let last = 0;
    const poll = window.setInterval(() => {
      void api
        .getAudioMeter()
        .then((snap) => {
          peak = Math.min(1, Math.max(0, snap.peak));
        })
        .catch(() => undefined);
    }, BEAT_POLL_MS);
    const tick = (time: number) => {
      if (!alive) return;
      const dt = Math.min(0.05, last ? (time - last) / 1000 : 1 / 60);
      last = time;
      // Fast attack, slow release, like a VU meter.
      const rate = peak > level.current ? 22 : 5;
      level.current += (peak - level.current) * (1 - Math.exp(-dt * rate));
      el.style.setProperty("--beat", level.current.toFixed(3));
      frame = window.requestAnimationFrame(tick);
    };
    frame = window.requestAnimationFrame(tick);
    return () => {
      alive = false;
      window.clearInterval(poll);
      window.cancelAnimationFrame(frame);
      el.style.setProperty("--beat", "0");
    };
  }, [target, active]);
}
