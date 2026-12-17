import { useLiveMediaPosition } from "@/shell/dynamic-island/hooks/useLiveMediaPosition";

type Props = {
  positionMs?: number | null;
  durationMs?: number | null;
  playing?: boolean;
  compact?: boolean;
};

function formatTime(ms: number) {
  const totalSec = Math.max(0, Math.floor(ms / 1000));
  const min = Math.floor(totalSec / 60);
  const sec = totalSec % 60;
  return `${min}:${sec.toString().padStart(2, "0")}`;
}

export function MediaProgressBar({
  positionMs,
  durationMs,
  playing = false,
  compact = false,
}: Props) {
  const live = useLiveMediaPosition({ positionMs, durationMs, playing });

  if (live.durationMs == null || live.durationMs <= 0) return null;

  const position = Math.max(0, Math.min(live.positionMs, live.durationMs));
  const pct = (position / live.durationMs) * 100;

  return (
    <div className={`di-media-progress${compact ? " di-media-progress--compact" : ""}`}>
      <div className="di-media-progress__track" aria-hidden="true">
        <div
          className={`di-media-progress__fill${playing ? " is-live" : ""}`}
          style={{ transform: `scaleX(${pct / 100})` }}
        />
      </div>
      {!compact ? (
        <div className="di-media-progress__times">
          <span>{formatTime(position)}</span>
          <span>{formatTime(live.durationMs)}</span>
        </div>
      ) : null}
    </div>
  );
}
