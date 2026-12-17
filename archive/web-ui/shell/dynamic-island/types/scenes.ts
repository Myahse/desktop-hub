import type { MediaSessionInfo, SystemStats } from "@/lib/types";

/** Every island surface — current + planned. Add payloads here as features land. */
export type IslandSceneId =
  | "idle"
  | "alert"
  | "call"
  | "voice"
  | "ai"
  | "gaming"
  | "download"
  | "music"
  | "video"
  | "notification"
  | "hardware"
  | "productivity"
  | "performance"
  | "network"
  | "agent"
  | "edit";

export type IslandSceneMeta = {
  id: IslandSceneId;
  priority: number;
  /** Auto-collapse after TTL (notifications, hardware plug, etc.) */
  transient?: boolean;
  ttlMs?: number;
};

export type IslandAlertScene = IslandSceneMeta & {
  id: "alert";
  level: "warn" | "critical";
  title: string;
  detail?: string;
};

export type IslandCallScene = IslandSceneMeta & {
  id: "call";
  app: string;
  participant: string;
  elapsedSec: number;
  muted?: boolean;
};

export type IslandVoiceScene = IslandSceneMeta & {
  id: "voice";
  transcript?: string;
};

export type IslandAiScene = IslandSceneMeta & {
  id: "ai";
  phase: "listening" | "thinking" | "generating" | "transcribing";
  label?: string;
  progress?: number;
};

export type IslandGamingScene = IslandSceneMeta & {
  id: "gaming";
  game: string;
  fps?: number;
  gpuPct?: number;
  gpuTempC?: number;
  elapsedSec?: number;
};

export type IslandDownloadScene = IslandSceneMeta & {
  id: "download";
  label: string;
  title: string;
  pct: number;
  indeterminate?: boolean;
  receivedBytes?: number;
  totalBytes?: number;
  speedBps?: number;
  etaSec?: number;
};

export type IslandMediaScene = IslandSceneMeta & {
  id: "music" | "video";
  media: MediaSessionInfo;
  isVideoPreview?: boolean;
  liveArtworkFrame?: number;
};

export type IslandNotificationScene = IslandSceneMeta & {
  id: "notification";
  app: string;
  title: string;
  body?: string;
  icon?: string | null;
};

export type IslandHardwareScene = IslandSceneMeta & {
  id: "hardware";
  event: "connected" | "disconnected";
  device: string;
  kind: string;
};

export type IslandProductivityScene = IslandSceneMeta & {
  id: "productivity";
  kind: "pomodoro" | "stopwatch" | "countdown" | "meeting" | "task";
  label: string;
  remainingSec?: number;
};

export type IslandPerformanceScene = IslandSceneMeta & {
  id: "performance";
  stats: SystemStats;
};

export type IslandNetworkScene = IslandSceneMeta & {
  id: "network";
  connected: boolean;
  ssid?: string | null;
  downloadMbps?: number;
  uploadMbps?: number;
  pingMs?: number;
};

export type IslandAgentScene = IslandSceneMeta & {
  id: "agent";
  status: string;
  detail?: string;
};

export type IslandEditScene = IslandSceneMeta & {
  id: "edit";
};

export type IslandScene =
  | IslandAlertScene
  | IslandCallScene
  | IslandVoiceScene
  | IslandAiScene
  | IslandGamingScene
  | IslandDownloadScene
  | IslandMediaScene
  | IslandNotificationScene
  | IslandHardwareScene
  | IslandProductivityScene
  | IslandPerformanceScene
  | IslandNetworkScene
  | IslandAgentScene
  | IslandEditScene;

/** Active hub scene — everything except idle. */
export type ActiveIslandScene = IslandScene;

export type IslandSceneSignals = {
  edit: boolean;
  voiceListening: boolean;
  voiceTranscript?: string;
  aiProcessing?: boolean;
  media: MediaSessionInfo | null;
  isVideoPreview?: boolean;
  liveArtworkFrame?: number;
  agentStatus?: string;
  agentDetail?: string;
  stats?: SystemStats | null;
  /** Scenes from computer awareness (notifications, gaming, alerts, …) */
  awarenessScenes?: IslandScene[];
};
