import type { IslandSceneId } from "@/shell/dynamic-island/types/scenes";
import { ISLAND_DEFAULT_TTL, ISLAND_PRIORITIES } from "@/shell/dynamic-island/lib/priorities";

export type IslandFeatureStatus = "live" | "partial" | "planned";

export type IslandFeatureEntry = {
  id: IslandSceneId;
  category: string;
  label: string;
  status: IslandFeatureStatus;
  priority: number;
  defaultTtlMs?: number;
  notes?: string;
};

/** Master catalog — update status as each feature ships. */
export const ISLAND_FEATURES: IslandFeatureEntry[] = [
  { id: "music", category: "Media", label: "Now playing", status: "live", priority: ISLAND_PRIORITIES.music },
  { id: "video", category: "Media", label: "Video / YouTube", status: "live", priority: ISLAND_PRIORITIES.video },
  { id: "voice", category: "AI assistant", label: "Voice commands", status: "live", priority: ISLAND_PRIORITIES.voice },
  { id: "ai", category: "AI assistant", label: "Thinking / processing", status: "live", priority: ISLAND_PRIORITIES.ai },
  { id: "agent", category: "AI assistant", label: "Agent status", status: "live", priority: ISLAND_PRIORITIES.agent, defaultTtlMs: ISLAND_DEFAULT_TTL.agent },
  { id: "notification", category: "Notifications", label: "Toast title + body", status: "live", priority: ISLAND_PRIORITIES.notification, defaultTtlMs: ISLAND_DEFAULT_TTL.notification },
  { id: "alert", category: "System", label: "CPU/GPU alerts", status: "live", priority: ISLAND_PRIORITIES.alert, defaultTtlMs: ISLAND_DEFAULT_TTL.alert },
  { id: "gaming", category: "Gaming", label: "Game + FPS/GPU", status: "live", priority: ISLAND_PRIORITIES.gaming },
  { id: "performance", category: "Performance", label: "CPU/GPU/RAM/VRAM/temp", status: "live", priority: ISLAND_PRIORITIES.performance, notes: "Pin mode + hover" },
  { id: "network", category: "Network", label: "Offline alert", status: "partial", priority: ISLAND_PRIORITIES.network },
  { id: "edit", category: "Shell", label: "Widget edit mode", status: "live", priority: ISLAND_PRIORITIES.edit },
  { id: "idle", category: "Shell", label: "Idle pill + controls", status: "live", priority: ISLAND_PRIORITIES.idle },
  { id: "download", category: "Transfers", label: "Downloads", status: "live", priority: ISLAND_PRIORITIES.download },
  { id: "call", category: "Communication", label: "Calls", status: "planned", priority: ISLAND_PRIORITIES.call },
  { id: "hardware", category: "Hardware", label: "Plug / unplug", status: "live", priority: ISLAND_PRIORITIES.hardware, defaultTtlMs: ISLAND_DEFAULT_TTL.hardware },
  { id: "productivity", category: "Productivity", label: "Timers / meetings", status: "planned", priority: ISLAND_PRIORITIES.productivity },
];
