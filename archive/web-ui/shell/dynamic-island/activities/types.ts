import type { MediaSessionInfo, SystemStats } from "@/lib/types";

/** Canonical activity kinds — sources map into these; the island only reads activities. */
export type ActivityKind =
  | "media"
  | "download"
  | "call"
  | "timer"
  | "gaming"
  | "system"
  | "notification"
  | "hardware";

export type ActivityState =
  | "active"
  | "idle"
  | "paused"
  | "completed"
  | "warning"
  | "critical";

export type ActivityAction = {
  id: string;
  label: string;
  icon?: string;
};

export type ActivityProgress = {
  /** 0–100 when known */
  value?: number;
  indeterminate?: boolean;
  receivedBytes?: number;
  totalBytes?: number;
  speedBps?: number;
  etaSec?: number;
};

/** Shared surface every activity exposes to the island. */
export type IslandActivity = {
  id: string;
  kind: ActivityKind;
  priority: number;
  icon?: string | null;
  title: string;
  subtitle?: string;
  progress?: ActivityProgress;
  state: ActivityState;
  actions?: ActivityAction[];
  /** Auto-hide after ms when not persistent */
  duration?: number;
  expandable: boolean;
  persistent: boolean;
  /** Origin label for debugging — Spotify, Steam, Windows, GPU, … */
  source?: string;
  payload: unknown;
};

export type MediaActivityPayload = {
  sceneId: "music" | "video";
  media: MediaSessionInfo;
  isVideoPreview?: boolean;
  liveArtworkFrame?: number;
};

export type DownloadActivityPayload = {
  label: string;
  receivedBytes?: number;
  totalBytes?: number;
  speedBps?: number;
  etaSec?: number;
};

export type CallActivityPayload = {
  app: string;
  participant: string;
  elapsedSec: number;
  muted?: boolean;
};

export type TimerActivityPayload = {
  timerKind: "pomodoro" | "stopwatch" | "countdown" | "meeting" | "task";
  remainingSec?: number;
};

export type GamingActivityPayload = {
  game: string;
  fps?: number;
  cpuPct?: number;
  gpuPct?: number;
  gpuTempC?: number;
};

export type SystemActivityPayload = {
  sceneId: "alert" | "voice" | "ai" | "agent" | "edit" | "performance" | "network";
  level?: "warn" | "critical";
  detail?: string;
  transcript?: string;
  aiPhase?: "listening" | "thinking" | "generating" | "transcribing";
  aiLabel?: string;
  agentStatus?: string;
  connected?: boolean;
  ssid?: string | null;
  stats?: SystemStats;
};

export type NotificationActivityPayload = {
  app: string;
  body?: string;
};

export type HardwareActivityPayload = {
  event: "connected" | "disconnected";
  device: string;
  deviceKind: string;
};

export type MediaActivity = IslandActivity & { kind: "media"; payload: MediaActivityPayload };
export type DownloadActivity = IslandActivity & { kind: "download"; payload: DownloadActivityPayload };
export type CallActivity = IslandActivity & { kind: "call"; payload: CallActivityPayload };
export type TimerActivity = IslandActivity & { kind: "timer"; payload: TimerActivityPayload };
export type GamingActivity = IslandActivity & { kind: "gaming"; payload: GamingActivityPayload };
export type SystemActivity = IslandActivity & { kind: "system"; payload: SystemActivityPayload };
export type NotificationActivity = IslandActivity & {
  kind: "notification";
  payload: NotificationActivityPayload;
};
export type HardwareActivity = IslandActivity & { kind: "hardware"; payload: HardwareActivityPayload };

export type TypedIslandActivity =
  | MediaActivity
  | DownloadActivity
  | CallActivity
  | TimerActivity
  | GamingActivity
  | SystemActivity
  | NotificationActivity
  | HardwareActivity;

export function isActivityKind<K extends ActivityKind>(
  activity: IslandActivity,
  kind: K,
): activity is Extract<TypedIslandActivity, { kind: K }> {
  return activity.kind === kind;
}
