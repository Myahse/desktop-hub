/** Shell-wide activity feed. Island, taskbar, and widgets read this — they do not own copies. */
export {
  ActivityManagerProvider,
  useActivityFeed,
  useActivityInputPatch,
} from "@/shell/dynamic-island/activities/ActivityManagerContext";
export { findGamingActivity, matchesDockApp, signalsActive, signalsForApp } from "./dockSignals";
export type { DockIconSignals } from "./dockSignals";
export type { GamingActivity, IslandActivity } from "@/shell/dynamic-island/activities/types";
