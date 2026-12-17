import type { GamingActivity } from "@/shell/activity";

type Props = {
  activity: GamingActivity;
};

function stat(value: number | undefined, suffix: string) {
  if (value == null || Number.isNaN(value)) return null;
  return `${Math.round(value)}${suffix}`;
}

/** Performance readout for the foreground game. Same gaming activity the island uses. */
export function DockGamingStrip({ activity }: Props) {
  const { game, fps, cpuPct, gpuPct, gpuTempC } = activity.payload;
  const parts = [
    stat(fps, " FPS"),
    stat(cpuPct, "% CPU"),
    stat(gpuPct, "% GPU"),
    gpuTempC == null ? null : `${Math.round(gpuTempC)}°`,
  ].filter((part): part is string => Boolean(part));

  return (
    <div className="dock__gaming" aria-label={`${game} performance`}>
      <span className="dock__gaming-name">{game}</span>
      {parts.map((part) => (
        <span key={part}>{part}</span>
      ))}
    </div>
  );
}
