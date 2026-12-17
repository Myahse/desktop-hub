import { useEffect, useState } from "react";
import type { DesktopAgentContext, IslandSignalsSnapshot, MediaSessionInfo, SystemStats } from "@/lib/types";
import { isLikelyGame } from "@/shell/dynamic-island/activities/providers/shared";

type Options = {
  enabled: boolean;
  media: MediaSessionInfo | null;
  islandSignals: IslandSignalsSnapshot | null;
  stats: SystemStats | null;
  agentContext: DesktopAgentContext | null;
  voiceListening: boolean;
  aiProcessing?: boolean;
};

/** Forces activity recompute while tasks are running — media ~100ms, others ~250ms. */
export function useActivitySyncLoop({
  enabled,
  media,
  islandSignals,
  stats,
  agentContext,
  voiceListening,
  aiProcessing,
}: Options) {
  const [syncTick, setSyncTick] = useState(0);

  useEffect(() => {
    if (!enabled) return;

    const mediaLive = Boolean(media?.playing && media.durationMs && media.durationMs > 0);
    const downloadLive = Boolean(
      islandSignals?.download
      && (islandSignals.download.indeterminate
        || islandSignals.download.pct < 100
        || (islandSignals.download.receivedBytes ?? 0) > 0),
    );
    const gamingLive = isLikelyGame(agentContext, stats);
    const voiceLive = voiceListening || aiProcessing;

    if (!mediaLive && !downloadLive && !gamingLive && !voiceLive) return;

    const intervalMs = mediaLive ? 100 : 250;
    const timer = window.setInterval(() => {
      setSyncTick((n) => n + 1);
    }, intervalMs);

    return () => window.clearInterval(timer);
  }, [
    enabled,
    media?.playing,
    media?.durationMs,
    islandSignals?.download?.pct,
    islandSignals?.download?.receivedBytes,
    islandSignals?.fps,
    stats?.gpu_pct,
    stats?.cpu_pct,
    agentContext?.foregroundApp,
    voiceListening,
    aiProcessing,
  ]);

  return syncTick;
}
