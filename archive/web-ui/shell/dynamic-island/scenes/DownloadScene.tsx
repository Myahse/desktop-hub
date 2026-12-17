import { IslandLayer } from "@/shell/dynamic-island/components/IslandLayer";
import { DownloadProgressRing } from "@/shell/dynamic-island/components/DownloadProgressRing";
import {
  formatDownloadProgress,
  formatEta,
  formatSpeed,
} from "@/shell/dynamic-island/lib/downloadFormat";
import type { IslandDownloadScene } from "@/shell/dynamic-island/types/scenes";

type Props = {
  scene: IslandDownloadScene;
  expanded: boolean;
};

function compactChip(
  speed: string,
  eta: string,
  progressText: string,
): string {
  const live = [speed, eta].filter(Boolean);
  if (live.length > 0) return live.join(" · ");
  return progressText;
}

export function DownloadScene({ scene, expanded }: Props) {
  const indeterminate = Boolean(scene.indeterminate && (scene.receivedBytes ?? 0) > 0);
  const pct = Math.round(scene.pct);
  const speed = formatSpeed(scene.speedBps);
  const eta = formatEta(scene.etaSec);
  const progressText = formatDownloadProgress(scene.receivedBytes, scene.totalBytes);

  return (
    <IslandLayer
      expanded={expanded}
      compact={
        <div className="di-hub__row di-hub__row--download di-hub__row--download-tight">
          <DownloadProgressRing
            pct={pct}
            indeterminate={indeterminate}
            size={22}
            label={indeterminate ? undefined : `${pct}`}
          />
          <span className="di-hub__download-chip">{compactChip(speed, eta, progressText)}</span>
        </div>
      }
      expandedContent={
        <div className="di-hub__download-grid">
          <div className="di-hub__download-head">
            <span className="di-hub__download-label">{scene.label}</span>
            <span className="di-hub__download-title">{scene.title}</span>
          </div>
          <div
            className={`di-hub__download-bar${indeterminate ? " di-hub__download-bar--indeterminate" : ""}`}
            aria-hidden="true"
          >
            {indeterminate ? (
              <span className="di-hub__download-fill di-hub__download-fill--indeterminate" />
            ) : (
              <span className="di-hub__download-fill" style={{ transform: `scaleX(${pct / 100})` }} />
            )}
          </div>
          <div className="di-hub__download-meta">
            <span className="di-hub__download-stat di-hub__download-stat--pct">
              {indeterminate ? "Downloading…" : `${pct}%`}
            </span>
            <span className="di-hub__download-stat">{progressText}</span>
            <span className="di-hub__download-stat">
              {speed || "Calculating speed…"}
            </span>
            {eta ? <span className="di-hub__download-stat">{eta}</span> : null}
          </div>
        </div>
      }
    />
  );
}
