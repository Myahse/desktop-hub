const DIAL_R = 30;
const DIAL_C = 2 * Math.PI * DIAL_R;

export function fmtBytes(bytes: number | null | undefined) {
  if (bytes == null || bytes < 0) return "—";
  const gb = bytes / 1024 ** 3;
  if (gb >= 10) return `${gb.toFixed(0)}G`;
  if (gb >= 1) return `${gb.toFixed(1)}G`;
  return `${Math.max(0, Math.round(bytes / 1024 ** 2))}M`;
}

export function fmtBytesPrecise(bytes: number | null | undefined) {
  if (bytes == null || bytes < 0) return "—";
  const gb = bytes / 1024 ** 3;
  if (gb >= 100) return `${gb.toFixed(0)} GB`;
  if (gb >= 10) return `${gb.toFixed(1)} GB`;
  if (gb >= 1) return `${gb.toFixed(2)} GB`;
  const mb = bytes / 1024 ** 2;
  return `${mb.toFixed(0)} MB`;
}

export function fmtPct(value: number | null | undefined) {
  if (value == null || Number.isNaN(value)) return "—";
  return `${Math.round(value)}`;
}

export function fmtPctPrecise(value: number | null | undefined, decimals = 1) {
  if (value == null || Number.isNaN(value)) return "—";
  return value.toFixed(decimals);
}

/** A ring reads as a share at a glance; exact figures live in the tooltip. */
export function Dial({
  label,
  pct,
  title,
}: {
  label: string;
  pct: number | null | undefined;
  title?: string;
}) {
  const p = Math.max(0, Math.min(100, pct ?? 0));
  return (
    <div className="dt-dial" title={title ?? label}>
      <div className="dt-dial__ring">
        <svg viewBox="0 0 72 72" aria-hidden="true" shapeRendering="geometricPrecision">
          <circle className="dt-dial__track" cx="36" cy="36" r={DIAL_R} />
          <circle
            className="dt-dial__fill"
            cx="36"
            cy="36"
            r={DIAL_R}
            strokeDasharray={DIAL_C}
            strokeDashoffset={DIAL_C - (p / 100) * DIAL_C}
          />
        </svg>
        <div className="dt-dial__value">
          {Math.round(p)}
          <span>%</span>
        </div>
      </div>
      <em>{label}</em>
    </div>
  );
}
