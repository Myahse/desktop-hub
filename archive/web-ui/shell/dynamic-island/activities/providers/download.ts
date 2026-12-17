import { createActivity } from "@/shell/dynamic-island/activities/createActivity";
import type { ActivityContext } from "@/shell/dynamic-island/activities/context";
import type { DownloadActivity } from "@/shell/dynamic-island/activities/types";
import {
  formatDownloadProgress,
  formatEta,
  formatSpeed,
} from "@/shell/dynamic-island/lib/downloadFormat";

/** Steam, BITS, browser partials → DownloadActivity */
export function downloadActivityProvider(ctx: ActivityContext): DownloadActivity | null {
  if (!ctx.enabled) return null;

  const download = ctx.islandSignals?.download;
  if (!download) return null;
  if (download.pct >= 100 && !download.indeterminate) return null;
  if ((download.receivedBytes ?? 0) === 0 && download.pct <= 0 && !download.indeterminate) {
    return null;
  }

  const indeterminate = Boolean(download.indeterminate);
  const pct = indeterminate ? undefined : download.pct;

  const speedPart = formatSpeed(download.speedBps);
  const etaPart = formatEta(download.etaSec ?? undefined);
  const progressPart = formatDownloadProgress(download.receivedBytes, download.totalBytes ?? undefined);
  const subtitleParts = [speedPart, etaPart, progressPart].filter(Boolean);
  const subtitle = subtitleParts.length > 0 ? subtitleParts.join(" · ") : download.label;

  return createActivity({
    id: "download:active",
    kind: "download",
    icon: "⬇",
    title: download.title,
    subtitle,
    state: "active",
    progress: {
      value: pct,
      indeterminate,
      receivedBytes: download.receivedBytes,
      totalBytes: download.totalBytes ?? undefined,
      speedBps: download.speedBps,
      etaSec: download.etaSec ?? undefined,
    },
    expandable: true,
    persistent: true,
    source: download.label,
    payload: {
      label: download.label,
      receivedBytes: download.receivedBytes,
      totalBytes: download.totalBytes ?? undefined,
      speedBps: download.speedBps,
      etaSec: download.etaSec ?? undefined,
    },
  }) as DownloadActivity;
}
