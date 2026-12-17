import type { CSSProperties, ReactNode, WheelEvent } from "react";

export type PopId =
  | "start"
  | "search"
  | "music"
  | "calendar"
  | "system"
  | "volume"
  | "tray"
  | "keyboard"
  | "clock"
  | "shelf"
  | "settings";

export type TileToggle = (id: PopId, anchor: HTMLElement) => void;

type Props = {
  id: PopId;
  open: boolean;
  onToggle: TileToggle;
  label: string;
  /** "value" hugs an icon and a number; "icon" is a square-ish chip. Omit for a wide tile. */
  fit?: "value" | "icon";
  className?: string;
  style?: CSSProperties;
  onWheel?: (event: WheelEvent<HTMLButtonElement>) => void;
  children: ReactNode;
};

/** One widget tile on the bar; a click opens its popover. */
export function BarTile({ id, open, onToggle, label, fit, className, style, onWheel, children }: Props) {
  return (
    <button
      type="button"
      className={`bar-tile bar-tile--${id}${fit ? ` bar-tile--fit-${fit}` : ""}${open ? " is-open" : ""}${className ? ` ${className}` : ""}`}
      style={style}
      aria-label={label}
      aria-haspopup="dialog"
      aria-expanded={open}
      data-bar-tile={id}
      onClick={(e) => onToggle(id, e.currentTarget)}
      onWheel={onWheel}
    >
      {children}
    </button>
  );
}

/** Reserves the width of the widest value so a changing number never resizes its tile. */
export function StableValue({ value, widest }: { value: string; widest: string }) {
  return (
    <span className="bar-stable">
      <span className="bar-stable__ghost" aria-hidden="true">
        {widest}
      </span>
      <span className="bar-stable__value">{value}</span>
    </span>
  );
}

/** A small titled section inside a popover. */
export function PopSection({ title, children, aside }: { title: string; children: ReactNode; aside?: ReactNode }) {
  return (
    <section className="bar-pop__section">
      <div className="bar-pop__section-head">
        <p className="bar-pop__label">{title}</p>
        {aside}
      </div>
      {children}
    </section>
  );
}
