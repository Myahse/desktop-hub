import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "@/lib/api";
import type { SystemStats } from "@/lib/types";

function lerp(a: number, b: number, t: number) {
  return a + (b - a) * t;
}

function lerpStats(from: SystemStats, to: SystemStats, t: number): SystemStats {
  const mix = (a: number, b: number) => lerp(a, b, t);
  const mixOpt = (a: number | null | undefined, b: number | null | undefined) => {
    if (a == null && b == null) return null;
    if (a == null) return b ?? null;
    if (b == null) return a;
    return mix(a, b);
  };
  return {
    cpu_pct: mix(from.cpu_pct, to.cpu_pct),
    ram_used: Math.round(mix(from.ram_used, to.ram_used)),
    ram_total: to.ram_total,
    gpu_name: to.gpu_name,
    gpu_pct: mixOpt(from.gpu_pct, to.gpu_pct),
    vram_used:
      from.vram_used != null && to.vram_used != null
        ? Math.round(mix(from.vram_used, to.vram_used))
        : to.vram_used,
    vram_total: to.vram_total,
    disk_label: to.disk_label,
    disk_used: to.disk_used,
    disk_total: to.disk_total,
    battery_pct: mixOpt(from.battery_pct, to.battery_pct),
    battery_secs_left: to.battery_secs_left,
    battery_charging: to.battery_charging,
    gpu_temp_c: mixOpt(from.gpu_temp_c, to.gpu_temp_c),
  };
}

/** Live system stats via Tauri event stream (~450ms) with rAF smoothing. */
export function useSystemStatsStream(enabled = true) {
  const [stats, setStats] = useState<SystemStats | null>(null);
  const [display, setDisplay] = useState<SystemStats | null>(null);
  const target = useRef<SystemStats | null>(null);
  const animFrom = useRef<SystemStats | null>(null);
  const animStart = useRef(0);
  const raf = useRef<number | undefined>(undefined);

  useEffect(() => {
    if (!enabled) return;

    let disposed = false;
    const applyTarget = (next: SystemStats) => {
      target.current = next;
      setStats(next);
      if (!animFrom.current) {
        animFrom.current = next;
        setDisplay(next);
        return;
      }
      animStart.current = performance.now();
      startAnimation();
    };

    void api.getSystemStats().then((s) => {
      if (!disposed) applyTarget(s);
    });
    void api.statsStreamSubscribe();

    const unlistenPromise = listen<SystemStats>("system-stats", (event) => {
      if (!disposed && event.payload) applyTarget(event.payload);
    });

    const tick = () => {
      raf.current = undefined;
      const to = target.current;
      const from = animFrom.current;
      if (!to || !from) return;

      const elapsed = performance.now() - animStart.current;
      const t = Math.min(1, elapsed / 280);
      if (t >= 1) {
        animFrom.current = to;
        setDisplay(to);
        return;
      }

      const eased = 1 - (1 - t) ** 3;
      setDisplay(lerpStats(from, to, eased));
      raf.current = window.requestAnimationFrame(tick);
    };

    const startAnimation = () => {
      if (raf.current === undefined) {
        raf.current = window.requestAnimationFrame(tick);
      }
    };

    return () => {
      disposed = true;
      void api.statsStreamUnsubscribe();
      void unlistenPromise.then((fn) => fn());
      if (raf.current !== undefined) window.cancelAnimationFrame(raf.current);
    };
  }, [enabled]);

  return display ?? stats;
}
