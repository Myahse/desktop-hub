import type {
  DesktopAgentContext,
  IslandSignalsSnapshot,
  MediaSessionInfo,
  SystemStats,
} from "@/lib/types";
import type { IslandPinMode } from "@/shell/dynamic-island/types/behavior";
import type { IslandActivity } from "@/shell/dynamic-island/activities/types";

/** Everything activity providers need — assembled once per tick. */
export type ActivityContext = {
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
  agentContext: DesktopAgentContext | null;
  pinMode: IslandPinMode;
  networkConnected: boolean;
  networkSsid: string | null;
  islandSignals: IslandSignalsSnapshot | null;
  /** Transient activities queued by edge detectors (badges, hardware, network). */
  transient: {
    notifications: IslandActivity[];
    hardware: IslandActivity[];
    network: IslandActivity | null;
  };
};

export type ActivityProvider = (ctx: ActivityContext) => IslandActivity | IslandActivity[] | null;

export type TransientActivityQueues = ActivityContext["transient"];
