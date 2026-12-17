import { useLayoutEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { createPortal } from "react-dom";
import type { DockEdge } from "@/shell/dock/dockChrome";

type Props = {
  /** The tile the popover belongs to. */
  anchor: HTMLElement;
  /** The bar itself: the popover keeps a fixed distance from it. */
  bar: HTMLElement | null;
  edge: DockEdge;
  width: number;
  closing: boolean;
  onClosed: () => void;
  themeStyle: CSSProperties;
  className?: string;
  label: string;
  children: ReactNode;
};

const GAP = 10;
const MARGIN = 8;

// Lucent's flyout motion: a short rise into place, a quicker drop away.
const OPEN_MS = 180;
const CLOSE_MS = 120;
const OPEN_EASE = "cubic-bezier(0.2, 0, 0, 1)";
const CLOSE_EASE = "cubic-bezier(0.4, 0, 1, 1)";

function offsetFor(edge: DockEdge) {
  if (edge === "top") return "translateY(-6px)";
  if (edge === "left") return "translateX(-6px)";
  if (edge === "right") return "translateX(6px)";
  return "translateY(6px)";
}

function reducedMotion() {
  return window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false;
}

export function BarPopover({
  anchor,
  bar,
  edge,
  width,
  closing,
  onClosed,
  themeStyle,
  className,
  label,
  children,
}: Props) {
  const ref = useRef<HTMLDivElement>(null);
  const [place, setPlace] = useState<CSSProperties>({ visibility: "hidden" });

  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const a = anchor.getBoundingClientRect();
    const b = (bar ?? anchor).getBoundingClientRect();
    const vw = window.innerWidth;
    const vh = window.innerHeight;
    const w = Math.min(width, vw - MARGIN * 2);
    const next: CSSProperties = { width: w };
    if (edge === "bottom" || edge === "top") {
      const center = a.left + a.width / 2;
      const left = Math.min(Math.max(center - w / 2, MARGIN), vw - w - MARGIN);
      next.left = left;
      next.transformOrigin = `${Math.round(center - left)}px ${edge === "bottom" ? "100%" : "0"}`;
      if (edge === "bottom") {
        next.bottom = vh - b.top + GAP;
        next.maxHeight = b.top - GAP - 18;
      } else {
        next.top = b.bottom + GAP;
        next.maxHeight = vh - b.bottom - GAP - 18;
      }
    } else {
      const h = el.offsetHeight;
      const center = a.top + a.height / 2;
      const top = Math.min(Math.max(center - h / 2, MARGIN), vh - h - MARGIN);
      next.top = top;
      next.maxHeight = vh - MARGIN * 2;
      next.transformOrigin = `${edge === "left" ? "0" : "100%"} ${Math.round(center - top)}px`;
      if (edge === "left") next.left = b.right + GAP;
      else next.right = vw - b.left + GAP;
    }
    setPlace(next);
  }, [anchor, bar, edge, width]);

  useLayoutEffect(() => {
    const el = ref.current;
    if (!el || place.visibility === "hidden" || closing) return;
    if (reducedMotion()) return;
    el.animate(
      [
        { opacity: 0, transform: `${offsetFor(edge)} scale(0.97)` },
        { opacity: 1, transform: "none" },
      ],
      { duration: OPEN_MS, easing: OPEN_EASE },
    );
    // Only on the first placement.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [place.visibility === "hidden"]);

  useLayoutEffect(() => {
    if (!closing) return;
    const el = ref.current;
    if (!el || reducedMotion()) {
      onClosed();
      return;
    }
    const anim = el.animate(
      [
        { opacity: 1, transform: "none" },
        { opacity: 0, transform: `${offsetFor(edge)} scale(0.97)` },
      ],
      { duration: CLOSE_MS, easing: CLOSE_EASE, fill: "forwards" },
    );
    anim.onfinish = onClosed;
    return () => {
      anim.onfinish = null;
    };
  }, [closing, edge, onClosed]);

  return createPortal(
    <div
      ref={ref}
      className={`bar-pop${className ? ` ${className}` : ""}${closing ? " is-closing" : ""}`}
      style={{ ...themeStyle, ...place }}
      role="dialog"
      aria-label={label}
    >
      {children}
    </div>,
    document.body,
  );
}
