import { resolveActivityScene } from "@/shell/dynamic-island/activities/ActivityManager";
import type { ActivityContext } from "@/shell/dynamic-island/activities/context";
import type {
  ActiveIslandScene,
  IslandSceneSignals,
} from "@/shell/dynamic-island/types/scenes";

/** @deprecated Prefer useActivityManager — maps legacy signals into ActivityContext. */
export function signalsToActivityContext(signals: IslandSceneSignals): ActivityContext {
  return {
    enabled: true,
    edit: signals.edit,
    voiceListening: signals.voiceListening,
    voiceTranscript: signals.voiceTranscript,
    aiProcessing: signals.aiProcessing,
    media: signals.media,
    isVideoPreview: signals.isVideoPreview,
    liveArtworkFrame: signals.liveArtworkFrame,
    agentStatus: signals.agentStatus,
    agentDetail: signals.agentDetail,
    stats: signals.stats ?? null,
    agentContext: null,
    pinMode: "none",
    networkConnected: true,
    networkSsid: null,
    islandSignals: null,
    transient: { notifications: [], hardware: [], network: null },
  };
}

/** Pick the highest-priority active scene, or null → idle pill. */
export function resolveIslandScene(signals: IslandSceneSignals): ActiveIslandScene | null {
  return resolveActivityScene(signalsToActivityContext(signals)).activeScene;
}

/** @deprecated Use IslandActivity from activities/types */
export type IslandActivity = ActiveIslandScene["id"];

/** @deprecated Use resolveActivityScene */
export function resolveIslandActivity(
  edit: boolean,
  voiceListening: boolean,
  media: IslandSceneSignals["media"],
  agentDetail?: string,
): IslandActivity | null {
  const scene = resolveIslandScene({
    edit,
    voiceListening,
    media,
    agentDetail,
  });
  return scene?.id ?? null;
}
