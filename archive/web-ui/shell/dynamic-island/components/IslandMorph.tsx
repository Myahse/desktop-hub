import { useLayoutEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";

type Props = {
  expanded: boolean;
  children: ReactNode;
};

/** Bottom-corner radius of the notch, compact and expanded. */
const RADIUS_COMPACT = 14;
const RADIUS_EXPANDED = 26;

/**
 * The island's one persistent shape. Content lays out at its natural size inside;
 * the black shape then springs to that size, so every change (idle → music, compact
 * → expanded) morphs width, height and corners together instead of snapping. It
 * stays mounted across scene changes, which is what makes those transitions morph.
 */
export function IslandMorph({ expanded, children }: Props) {
  const contentRef = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState<{ w: number; h: number } | null>(null);

  useLayoutEffect(() => {
    const el = contentRef.current;
    if (!el) return;
    // Layout size, not getBoundingClientRect: entering layers are mid-scale.
    const measure = () => {
      const w = el.offsetWidth;
      const h = el.offsetHeight;
      setSize((prev) => (prev && prev.w === w && prev.h === h ? prev : { w, h }));
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  const style = size
    ? ({
        width: size.w,
        height: size.h,
        "--di-radius": `${Math.min(expanded ? RADIUS_EXPANDED : RADIUS_COMPACT, size.h / 2)}px`,
      } as CSSProperties)
    : undefined;

  return (
    <div className={`di-morph${expanded ? " is-expanded" : ""}${size ? " is-ready" : ""}`} style={style}>
      <div className="di-morph__clip">
        <div ref={contentRef} className="di-morph__content">
          {children}
        </div>
      </div>
    </div>
  );
}
