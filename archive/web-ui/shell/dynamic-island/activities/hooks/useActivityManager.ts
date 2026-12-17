import { useEffect, useMemo, useRef, useState } from "react";
import type {
  DesktopAgentContext,
  IslandSignalsSnapshot,
  MediaSessionInfo,
  SystemNotificationBadge,
  SystemStats,
} from "@/lib/types";
import { resolveActivityScene } from "@/shell/dynamic-island/activities/ActivityManager";
import type { ActivityContext } from "@/shell/dynamic-island/activities/context";
import { createActivity } from "@/shell/dynamic-island/activities/createActivity";
import type { IslandActivity } from "@/shell/dynamic-island/activities/types";
import { ISLAND_PRIORITIES } from "@/shell/dynamic-island/lib/priorities";
import type { IslandPinMode } from "@/shell/dynamic-island/types/behavior";
import type { ActiveIslandScene } from "@/shell/dynamic-island/types/scenes";

const NOTIFICATION_TTL_MS = 5000;
const HARDWARE_TTL_MS = 4000;
const NETWORK_TTL_MS = 6000;

export type ActivityManagerInput = {
  enabled: boolean;
  edit: boolean;
  voiceListening: boolean;
  voiceTranscript?: string;
  aiProcessing?: boolean;
  media: MediaSessionInfo | null;
  isVideoPreview?: boolean;
  liveArtworkFrame?: number;
  agentStatus?: string;
  agentDetail?: string;
  stats: SystemStats | null;
  badges: SystemNotificationBadge[];
  networkConnected: boolean;
  networkSsid: string | null;
  pinMode: IslandPinMode;
  agentContext?: DesktopAgentContext | null;
  islandSignals?: IslandSignalsSnapshot | null;
};

/** ActivityManager hook — sources register activities; island only resolves the winner. */
export function useActivityManager(input: ActivityManagerInput) {
  const {
    enabled,
    edit,
    voiceListening,
    voiceTranscript,
    aiProcessing,
    media,
    isVideoPreview,
    liveArtworkFrame,
    agentStatus,
    agentDetail,
    stats,
    badges,
    networkConnected,
    networkSsid,
    pinMode,
    agentContext = null,
    islandSignals = null,
  } = input;

  const [pendingNotifications, setPendingNotifications] = useState<IslandActivity[]>([]);
  const [pendingHardware, setPendingHardware] = useState<IslandActivity[]>([]);
  const [networkFlash, setNetworkFlash] = useState<IslandActivity | null>(null);

  const prevBadgeCounts = useRef(new Map<string, number>());
  const initialBadgeLoad = useRef(true);
  const prevNetworkConnected = useRef<boolean | null>(null);
  useEffect(() => {
    if (!enabled) return;

    if (initialBadgeLoad.current) {
      for (const badge of badges) {
        prevBadgeCounts.current.set(badge.appId, badge.count);
      }
      if (badges.length > 0) initialBadgeLoad.current = false;
      return;
    }

    const fresh: IslandActivity[] = [];
    for (const badge of badges) {
      const prev = prevBadgeCounts.current.get(badge.appId) ?? 0;
      prevBadgeCounts.current.set(badge.appId, badge.count);
      if (badge.count <= prev) continue;

      const title = badge.latestTitle?.trim() || badge.appName;
      const body =
        badge.latestBody?.trim()
        || (badge.count > 1 ? `${badge.count} new notifications` : "New notification");

      fresh.push(
        createActivity({
          id: `notification:${badge.appId}:${Date.now()}`,
          kind: "notification",
          sceneId: "notification",
          priority: ISLAND_PRIORITIES.notification,
          icon: badge.icon,
          title,
          subtitle: body,
          state: "active",
          duration: NOTIFICATION_TTL_MS,
          expandable: true,
          source: badge.appName,
          payload: { app: badge.appName, body },
        }),
      );
    }

    if (fresh.length === 0) return;

    setPendingNotifications((queue) => [...queue, ...fresh]);
    for (const activity of fresh) {
      window.setTimeout(() => {
        setPendingNotifications((queue) => queue.filter((a) => a !== activity));
      }, NOTIFICATION_TTL_MS);
    }
  }, [enabled, badges]);

  useEffect(() => {
    if (!enabled) return;
    const was = prevNetworkConnected.current;
    prevNetworkConnected.current = networkConnected;
    if (was === null) return;

    if (was && !networkConnected) {
      const activity = createActivity({
        id: `system:network:${Date.now()}`,
        kind: "system",
        sceneId: "network",
        priority: ISLAND_PRIORITIES.network,
        icon: "📡",
        title: "Offline",
        subtitle: networkSsid ?? undefined,
        state: "warning",
        duration: NETWORK_TTL_MS,
        expandable: false,
        source: "Windows",
        payload: { sceneId: "network", connected: false, ssid: networkSsid },
      });
      setNetworkFlash(activity);
      const timer = window.setTimeout(() => setNetworkFlash(null), NETWORK_TTL_MS);
      return () => window.clearTimeout(timer);
    }
  }, [enabled, networkConnected, networkSsid]);

  useEffect(() => {
    if (!enabled || !islandSignals?.hardwareEvents?.length) return;

    const fresh: IslandActivity[] = [];
    for (const evt of islandSignals.hardwareEvents) {
      const key = `${evt.event}:${evt.kind}:${evt.device}`;
      fresh.push(
        createActivity({
          id: `hardware:${key}:${Date.now()}`,
          kind: "hardware",
          sceneId: "hardware",
          priority: ISLAND_PRIORITIES.hardware,
          icon: evt.kind === "Bluetooth" ? "📶" : "🔌",
          title: evt.device,
          subtitle: evt.event === "connected" ? "Connected" : "Disconnected",
          state: "active",
          duration: HARDWARE_TTL_MS,
          expandable: false,
          source: "Windows",
          payload: {
            event: evt.event === "disconnected" ? "disconnected" : "connected",
            device: evt.device,
            deviceKind: evt.kind,
          },
        }),
      );
    }

    if (fresh.length === 0) return;

    setPendingHardware((queue) => [...queue, ...fresh]);
    for (const activity of fresh) {
      window.setTimeout(() => {
        setPendingHardware((queue) => queue.filter((a) => a !== activity));
      }, HARDWARE_TTL_MS);
    }
  }, [enabled, islandSignals]);

  const context = useMemo((): ActivityContext => ({
    enabled,
    edit,
    voiceListening,
    voiceTranscript,
    aiProcessing,
    media,
    isVideoPreview,
    liveArtworkFrame,
    agentStatus,
    agentDetail,
    stats,
    agentContext,
    pinMode,
    networkConnected,
    networkSsid,
    islandSignals,
    transient: {
      notifications: pendingNotifications,
      hardware: pendingHardware,
      network: networkFlash,
    },
  }), [
    enabled,
    edit,
    voiceListening,
    voiceTranscript,
    aiProcessing,
    media,
    isVideoPreview,
    liveArtworkFrame,
    agentStatus,
    agentDetail,
    stats,
    agentContext,
    pinMode,
    networkConnected,
    networkSsid,
    islandSignals,
    pendingNotifications,
    pendingHardware,
    networkFlash,
  ]);

  return useMemo(() => {
    if (!enabled) {
      return {
        activities: [] as IslandActivity[],
        activeActivity: null as IslandActivity | null,
        activeScene: null as ActiveIslandScene | null,
      };
    }
    return resolveActivityScene(context);
  }, [enabled, context]);
}
