import type { SystemStats } from "@/lib/types";
import { fmtBytesPrecise, fmtPctPrecise } from "./shared";

export type StatMetricId = "cpu" | "ram" | "gpu" | "vram" | "disk" | "battery";

export type StatMetric = {
  id: StatMetricId;
  /** One short word — it sits under a small dial. */
  label: string;
  pct: number;
  primary: string;
  secondary: string;
  /** Longer context (device name, time left) for the tooltip. */
  detail?: string;
};

function fmtBatteryTime(secs: number | null | undefined, charging: boolean | null) {
  if (secs == null || secs <= 0) return charging ? "Charging" : undefined;
  const hours = Math.floor(secs / 3600);
  const mins = Math.floor((secs % 3600) / 60);
  const label = charging ? "to full" : "left";
  if (hours <= 0) return `${mins}m ${label}`;
  return `${hours}h ${mins.toString().padStart(2, "0")}m ${label}`;
}

export function buildStatMetrics(stats: SystemStats): StatMetric[] {
  const out: StatMetric[] = [
    {
      id: "cpu",
      label: "CPU",
      pct: stats.cpu_pct,
      primary: fmtPctPrecise(stats.cpu_pct),
      secondary: "%",
    },
    {
      id: "ram",
      label: "RAM",
      pct: stats.ram_total ? (stats.ram_used / stats.ram_total) * 100 : 0,
      primary: fmtBytesPrecise(stats.ram_used),
      secondary: fmtBytesPrecise(stats.ram_total),
    },
  ];

  if (stats.gpu_pct != null) {
    out.push({
      id: "gpu",
      label: "GPU",
      pct: stats.gpu_pct,
      primary: fmtPctPrecise(stats.gpu_pct),
      secondary: "%",
      detail: stats.gpu_name ?? undefined,
    });
  }

  if (stats.vram_total) {
    out.push({
      id: "vram",
      label: "VRAM",
      pct: stats.vram_used != null ? (stats.vram_used / stats.vram_total) * 100 : 0,
      primary: fmtBytesPrecise(stats.vram_used),
      secondary: fmtBytesPrecise(stats.vram_total),
    });
  }

  if (stats.disk_total) {
    out.push({
      id: "disk",
      label: stats.disk_label || "Disk",
      pct: stats.disk_used != null ? (stats.disk_used / stats.disk_total) * 100 : 0,
      primary: fmtBytesPrecise(stats.disk_used),
      secondary: fmtBytesPrecise(stats.disk_total),
    });
  }

  if (stats.battery_pct != null) {
    out.push({
      id: "battery",
      label: "Battery",
      pct: stats.battery_pct,
      primary: fmtPctPrecise(stats.battery_pct),
      secondary: "%",
      detail: fmtBatteryTime(stats.battery_secs_left, stats.battery_charging),
    });
  }

  return out;
}
