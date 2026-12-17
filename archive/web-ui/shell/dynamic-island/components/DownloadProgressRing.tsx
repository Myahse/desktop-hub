type Props = {
  pct: number;
  indeterminate?: boolean;
  size?: number;
  label?: string;
  hideLabel?: boolean;
};

const R = 13;
const C = 2 * Math.PI * R;

export function DownloadProgressRing({
  pct,
  indeterminate = false,
  size = 22,
  label,
  hideLabel = false,
}: Props) {
  const clamped = Math.max(0, Math.min(100, pct));
  const offset = C - (clamped / 100) * C;
  const center = label ?? (indeterminate ? "…" : `${Math.round(clamped)}`);
  const showLabel = !hideLabel;
  const sizeClass =
    size <= 22 ? " di-download-ring--xs" : size <= 26 ? " di-download-ring--sm" : "";

  return (
    <div
      className={`di-download-ring${indeterminate ? " di-download-ring--indeterminate" : ""}${sizeClass}`}
      style={{ width: size, height: size }}
      aria-hidden="true"
    >
      <svg viewBox="0 0 32 32" shapeRendering="geometricPrecision">
        <circle className="di-download-ring__track" cx="16" cy="16" r={R} />
        {indeterminate ? (
          <circle className="di-download-ring__fill di-download-ring__fill--indeterminate" cx="16" cy="16" r={R} />
        ) : (
          <circle
            className="di-download-ring__fill"
            cx="16"
            cy="16"
            r={R}
            strokeDasharray={C}
            strokeDashoffset={offset}
          />
        )}
      </svg>
      {showLabel ? <span className="di-download-ring__label">{center}</span> : null}
    </div>
  );
}
