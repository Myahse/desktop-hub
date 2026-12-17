import { useEffect, type RefObject } from "react";
import type { DockEdge } from "@/shell/dock/dockChrome";

/**
 * Dock magnification, after Lucent's magnify.ts, with one difference: the slots
 * never move. Each icon grows and lifts inside its own fixed button, so the place
 * the pointer aims at stays where it is (the hover never shifts a hit target).
 *
 * One rAF loop writes CSS variables; no React state changes per frame.
 */

/** Scale by distance from the pointer, in slots: hovered, ±1, ±2, the rest. */
const PROFILE = [1.3, 1.12, 1.04, 1];
const MAX_GROW = PROFILE[0] - 1;
const LIFT_PX = 4;
/** Exponential smoothing rate; settles in about 0.22 s with no overshoot. */
const RATE = 18;
const MAX_DT = 0.05;

function profile(distance: number) {
  if (distance >= PROFILE.length - 1) return 1;
  const i = Math.floor(distance);
  const frac = distance - i;
  const k = (1 - Math.cos(Math.PI * frac)) / 2;
  return PROFILE[i] + (PROFILE[i + 1] - PROFILE[i]) * k;
}

function liftAxis(edge: DockEdge) {
  if (edge === "top") return { x: 0, y: 1 };
  if (edge === "left") return { x: 1, y: 0 };
  if (edge === "right") return { x: -1, y: 0 };
  return { x: 0, y: -1 };
}

export function useMagnify(stripRef: RefObject<HTMLElement | null>, edge: DockEdge, enabled: boolean) {
  useEffect(() => {
    const strip = stripRef.current;
    if (!strip || !enabled) return;
    if (window.matchMedia?.("(prefers-reduced-motion: reduce)").matches) return;

    const vertical = edge === "left" || edge === "right";
    const lift = liftAxis(edge);
    let icons: HTMLElement[] = [];
    let centers: number[] = [];
    let slot = 42;
    let scales: number[] = [];
    let pointer: number | null = null;
    let weight = 0;
    let frame = 0;
    let last = 0;

    const measure = () => {
      icons = Array.from(strip.querySelectorAll<HTMLElement>("[data-mag-icon]"));
      const slots = icons.map((icon) => (icon.closest("[data-mag-slot]") as HTMLElement | null) ?? icon);
      centers = slots.map((el) => {
        const r = el.getBoundingClientRect();
        return vertical ? r.top + r.height / 2 : r.left + r.width / 2;
      });
      if (slots[0]) {
        const r = slots[0].getBoundingClientRect();
        slot = Math.max(1, vertical ? r.height : r.width);
      }
      if (scales.length !== icons.length) scales = icons.map(() => 1);
    };

    const step = (time: number) => {
      const dt = Math.min(MAX_DT, last ? (time - last) / 1000 : 1 / 60);
      last = time;
      const k = 1 - Math.exp(-dt * RATE);
      weight += ((pointer == null ? 0 : 1) - weight) * k;
      let moving = Math.abs((pointer == null ? 0 : 1) - weight) > 0.002;

      icons.forEach((icon, i) => {
        const target =
          pointer == null ? 1 : 1 + (profile(Math.abs(pointer - centers[i]) / slot) - 1) * weight;
        const next = scales[i] + (target - scales[i]) * k;
        if (Math.abs(next - target) > 0.0005) moving = true;
        scales[i] = Math.abs(next - target) < 0.0005 ? target : next;
        const grow = (scales[i] - 1) / MAX_GROW;
        icon.style.setProperty("--mag-scale", scales[i].toFixed(4));
        icon.style.setProperty("--mag-x", `${(lift.x * LIFT_PX * grow).toFixed(2)}px`);
        icon.style.setProperty("--mag-y", `${(lift.y * LIFT_PX * grow).toFixed(2)}px`);
        icon.style.setProperty("--mag-label", Math.min(1, Math.max(0, (scales[i] - 1.2) * 10)).toFixed(3));
      });

      if (moving || pointer != null) {
        frame = window.requestAnimationFrame(step);
      } else {
        frame = 0;
        last = 0;
      }
    };

    const kick = () => {
      if (!frame) frame = window.requestAnimationFrame(step);
    };

    const onEnter = () => {
      measure();
      kick();
    };
    const onMove = (e: PointerEvent) => {
      if (!icons.length) measure();
      pointer = vertical ? e.clientY : e.clientX;
      kick();
    };
    const onLeave = () => {
      pointer = null;
      kick();
    };

    strip.addEventListener("pointerenter", onEnter);
    strip.addEventListener("pointermove", onMove);
    strip.addEventListener("pointerleave", onLeave);
    window.addEventListener("resize", measure);
    const observer = new MutationObserver(measure);
    observer.observe(strip, { childList: true, subtree: true });

    return () => {
      strip.removeEventListener("pointerenter", onEnter);
      strip.removeEventListener("pointermove", onMove);
      strip.removeEventListener("pointerleave", onLeave);
      window.removeEventListener("resize", measure);
      observer.disconnect();
      if (frame) window.cancelAnimationFrame(frame);
      icons.forEach((icon) => {
        icon.style.removeProperty("--mag-scale");
        icon.style.removeProperty("--mag-x");
        icon.style.removeProperty("--mag-y");
        icon.style.removeProperty("--mag-label");
      });
    };
  }, [stripRef, edge, enabled]);
}
