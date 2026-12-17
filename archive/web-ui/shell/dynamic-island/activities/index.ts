export {
  collectActivities,
  resolveActiveActivity,
  resolveActivityScene,
} from "@/shell/dynamic-island/activities/ActivityManager";
export { activityToScene } from "@/shell/dynamic-island/activities/activityToScene";
export { createActivity } from "@/shell/dynamic-island/activities/createActivity";
export { ACTIVITY_PROVIDERS } from "@/shell/dynamic-island/activities/providers";
export { useActivityManager } from "@/shell/dynamic-island/activities/hooks/useActivityManager";
export { useActivitySyncLoop } from "@/shell/dynamic-island/activities/hooks/useActivitySyncLoop";
export {
  ActivityManagerProvider,
  useActivityFeed,
  useActivityInputPatch,
} from "@/shell/dynamic-island/activities/ActivityManagerContext";
export type { ActivityContext, ActivityProvider } from "@/shell/dynamic-island/activities/context";
export type {
  ActivityAction,
  ActivityKind,
  ActivityProgress,
  ActivityState,
  CallActivity,
  DownloadActivity,
  GamingActivity,
  HardwareActivity,
  IslandActivity,
  MediaActivity,
  NotificationActivity,
  SystemActivity,
  TimerActivity,
  TypedIslandActivity,
} from "@/shell/dynamic-island/activities/types";
export type { ActivityManagerInput } from "@/shell/dynamic-island/activities/hooks/useActivityManager";
