import type { ActivityKind } from "@/shell/dynamic-island/activities/types";
import { ISLAND_PRIORITIES } from "@/shell/dynamic-island/lib/priorities";

export type ActivityRegistryEntry = {
  kind: ActivityKind;
  label: string;
  sourceExamples: string[];
  status: "live" | "partial" | "planned";
  priority: number;
};

/** Catalog of activity kinds the island can display. */
export const ACTIVITY_REGISTRY: ActivityRegistryEntry[] = [
  {
    kind: "media",
    label: "MediaActivity",
    sourceExamples: ["Spotify", "Chrome", "GSMTC"],
    status: "live",
    priority: ISLAND_PRIORITIES.music,
  },
  {
    kind: "download",
    label: "DownloadActivity",
    sourceExamples: ["Steam", "Edge", "Windows BITS"],
    status: "live",
    priority: ISLAND_PRIORITIES.download,
  },
  {
    kind: "call",
    label: "CallActivity",
    sourceExamples: ["Discord", "Teams", "Zoom"],
    status: "planned",
    priority: ISLAND_PRIORITIES.call,
  },
  {
    kind: "timer",
    label: "TimerActivity",
    sourceExamples: ["Pomodoro", "Meetings"],
    status: "planned",
    priority: ISLAND_PRIORITIES.productivity,
  },
  {
    kind: "gaming",
    label: "GamingActivity",
    sourceExamples: ["Foreground game", "GPU", "FPS"],
    status: "live",
    priority: ISLAND_PRIORITIES.gaming,
  },
  {
    kind: "system",
    label: "SystemActivity",
    sourceExamples: ["Alerts", "Voice", "AI", "Performance pin"],
    status: "live",
    priority: ISLAND_PRIORITIES.alert,
  },
  {
    kind: "notification",
    label: "NotificationActivity",
    sourceExamples: ["Windows toast badges"],
    status: "live",
    priority: ISLAND_PRIORITIES.notification,
  },
  {
    kind: "hardware",
    label: "HardwareActivity",
    sourceExamples: ["USB", "Bluetooth plug events"],
    status: "live",
    priority: ISLAND_PRIORITIES.hardware,
  },
];
