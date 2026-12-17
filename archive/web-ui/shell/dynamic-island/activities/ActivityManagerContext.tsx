import {
  createContext,
  useContext,
  useMemo,
  useState,
  type ReactNode,
} from "react";
import type { ActivityManagerInput } from "@/shell/dynamic-island/activities/hooks/useActivityManager";
import { useActivityManager } from "@/shell/dynamic-island/activities/hooks/useActivityManager";
import { useActivitySyncLoop } from "@/shell/dynamic-island/activities/hooks/useActivitySyncLoop";
import type { SystemNotificationBadge } from "@/lib/types";
import type { IslandActivity } from "@/shell/dynamic-island/activities/types";
import { useLiveMediaPosition } from "@/shell/dynamic-island/hooks/useLiveMediaPosition";
import { useIslandSignals } from "@/shell/dynamic-island/hooks/useIslandSignals";
import { useShellNetwork } from "@/shell/hooks/useShellNetwork";
import type { ActiveIslandScene } from "@/shell/dynamic-island/types/scenes";

type ActivityFeed = {
  activities: IslandActivity[];
  activeActivity: IslandActivity | null;
  activeScene: ActiveIslandScene | null;
  syncTick: number;
  badges: SystemNotificationBadge[];
};

const FeedContext = createContext<ActivityFeed | null>(null);
const PatchContext = createContext<(patch: Partial<ActivityManagerInput>) => void>(() => {});

export type ActivityManagerProviderProps = {
  enabled: boolean;
  input: Omit<
    ActivityManagerInput,
    "enabled" | "islandSignals" | "networkConnected" | "networkSsid" | "pinMode" | "media"
  > & {
    media: ActivityManagerInput["media"];
  };
  children: ReactNode;
};

/** Single activity feed — island, taskbar, and sidebar read the same snapshot. */
export function ActivityManagerProvider({ enabled, input, children }: ActivityManagerProviderProps) {
  const islandSignals = useIslandSignals(enabled);
  const shellNetwork = useShellNetwork(enabled);
  const [patch, setPatch] = useState<Partial<ActivityManagerInput>>({});

  const liveMedia = useLiveMediaPosition({
    positionMs: input.media?.positionMs,
    durationMs: input.media?.durationMs,
    playing: input.media?.playing,
  });

  const mediaWithLive = useMemo(() => {
    if (!input.media) return null;
    if (liveMedia.positionMs == null) return input.media;
    return { ...input.media, positionMs: liveMedia.positionMs };
  }, [input.media, liveMedia.positionMs]);

  const syncTick = useActivitySyncLoop({
    enabled,
    media: mediaWithLive,
    islandSignals,
    stats: input.stats,
    agentContext: input.agentContext ?? null,
    voiceListening: input.voiceListening,
    aiProcessing: input.aiProcessing,
  });

  const mergedInput = useMemo((): ActivityManagerInput => ({
    enabled: true,
    ...input,
    media: mediaWithLive,
    islandSignals,
    networkConnected: patch.networkConnected ?? shellNetwork?.connected ?? true,
    networkSsid: patch.networkSsid ?? shellNetwork?.ssid ?? null,
    pinMode: patch.pinMode ?? "none",
  }), [input, mediaWithLive, islandSignals, patch, shellNetwork, syncTick]);

  const manager = useActivityManager(mergedInput);

  const feed = useMemo(
    (): ActivityFeed => ({
      ...manager,
      syncTick,
      badges: mergedInput.badges,
    }),
    [manager, syncTick, mergedInput.badges],
  );

  return (
    <PatchContext.Provider value={setPatch}>
      <FeedContext.Provider value={feed}>{children}</FeedContext.Provider>
    </PatchContext.Provider>
  );
}

export function useActivityFeed(): ActivityFeed {
  const feed = useContext(FeedContext);
  if (!feed) {
    return {
      activities: [],
      activeActivity: null,
      activeScene: null,
      syncTick: 0,
      badges: [],
    };
  }
  return feed;
}

/** MacMenuBar patches pin mode + fresher network into the shared feed. */
export function useActivityInputPatch() {
  return useContext(PatchContext);
}
