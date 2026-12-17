import type {
  DesktopAgentContext,
  IslandSignalsSnapshot,
  MediaSessionInfo,
  SystemNotificationBadge,
  SystemStats,
} from "@/lib/types";
import { useActivityManager } from "@/shell/dynamic-island/activities/hooks/useActivityManager";
import { activityToScene } from "@/shell/dynamic-island/activities/activityToScene";
import type { IslandPinMode } from "@/shell/dynamic-island/types/behavior";
import type { IslandScene } from "@/shell/dynamic-island/types/scenes";

type Options = {
  enabled: boolean;
  stats: SystemStats | null;
  badges: SystemNotificationBadge[];
  networkConnected: boolean;
  networkSsid: string | null;
  pinMode: IslandPinMode;
  agentContext?: DesktopAgentContext | null;
  islandSignals?: IslandSignalsSnapshot | null;
  /** Optional extras when migrating callers — prefer useActivityManager directly. */
  edit?: boolean;
  voiceListening?: boolean;
  voiceTranscript?: string;
  aiProcessing?: boolean;
  media?: MediaSessionInfo | null;
  agentStatus?: string;
  agentDetail?: string;
};

/**
 * @deprecated Use useActivityManager — thin wrapper that maps activities back to IslandScene[].
 */
export function useIslandAwareness(options: Options) {
  const { activities, activeActivity } = useActivityManager({
    enabled: options.enabled,
    edit: options.edit ?? false,
    voiceListening: options.voiceListening ?? false,
    voiceTranscript: options.voiceTranscript,
    aiProcessing: options.aiProcessing,
    media: options.media ?? null,
    agentStatus: options.agentStatus,
    agentDetail: options.agentDetail,
    stats: options.stats,
    badges: options.badges,
    networkConnected: options.networkConnected,
    networkSsid: options.networkSsid,
    pinMode: options.pinMode,
    agentContext: options.agentContext,
    islandSignals: options.islandSignals,
  });

  const awarenessScenes: IslandScene[] = activities
    .map((a) => activityToScene(a))
    .filter((s): s is IslandScene => s != null);

  return {
    agentContext: options.agentContext ?? null,
    awarenessScenes,
    activities,
    activeActivity,
  };
}
