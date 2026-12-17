import type { IslandPerformanceScene } from "@/shell/dynamic-island/types/scenes";
import { BoltIcon } from "@/shell/icons";

function fmtGb(bytes: number) {
  return `${(bytes / 1024 ** 3).toFixed(1)} GB`;
}

type Props = {
  scene: IslandPerformanceScene;
  expanded: boolean;
};

export function PerformanceScene({ scene, expanded }: Props) {
  const { stats } = scene;
  const ramPct = stats.ram_total > 0 ? (stats.ram_used / stats.ram_total) * 100 : 0;

  if (!expanded) {
    return (
      <div className="di-hub__row di-hub__row--perf">
        <span className="di-hub__perf-chip">CPU {Math.round(stats.cpu_pct)}%</span>
        {stats.gpu_pct != null ? (
          <span className="di-hub__perf-chip">GPU {Math.round(stats.gpu_pct)}%</span>
        ) : null}
        {stats.gpu_temp_c != null ? (
          <span className="di-hub__perf-chip">{Math.round(stats.gpu_temp_c)}°C</span>
        ) : null}
      </div>
    );
  }

  return (
    <div className="di-hub__perf-grid">
      <div className="di-hub__perf-row">
        <span className="di-hub__perf-label">{stats.gpu_name ?? "GPU"}</span>
        <span className="di-hub__perf-value">
          {stats.gpu_pct != null ? `${Math.round(stats.gpu_pct)}%` : "—"}
          {stats.gpu_temp_c != null ? ` · ${Math.round(stats.gpu_temp_c)}°C` : ""}
        </span>
      </div>
      <div className="di-hub__perf-row">
        <span className="di-hub__perf-label">CPU</span>
        <span className="di-hub__perf-value">{Math.round(stats.cpu_pct)}%</span>
      </div>
      <div className="di-hub__perf-row">
        <span className="di-hub__perf-label">RAM</span>
        <span className="di-hub__perf-value">
          {fmtGb(stats.ram_used)} / {fmtGb(stats.ram_total)} ({Math.round(ramPct)}%)
        </span>
      </div>
      {stats.vram_used != null && stats.vram_total != null ? (
        <div className="di-hub__perf-row">
          <span className="di-hub__perf-label">VRAM</span>
          <span className="di-hub__perf-value">
            {fmtGb(stats.vram_used)} / {fmtGb(stats.vram_total)}
          </span>
        </div>
      ) : null}
      {stats.battery_pct != null ? (
        <div className="di-hub__perf-row">
          <span className="di-hub__perf-label">Battery</span>
          <span className="di-hub__perf-value">
            {Math.round(stats.battery_pct)}%
            {stats.battery_charging ? <BoltIcon size={11} className="di-hub__charging" aria-label="Charging" /> : null}
          </span>
        </div>
      ) : null}
    </div>
  );
}
