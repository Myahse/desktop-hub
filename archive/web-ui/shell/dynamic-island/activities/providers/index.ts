import type { ActivityProvider } from "@/shell/dynamic-island/activities/context";
import { callActivityProvider } from "@/shell/dynamic-island/activities/providers/call";
import { downloadActivityProvider } from "@/shell/dynamic-island/activities/providers/download";
import { gamingActivityProvider } from "@/shell/dynamic-island/activities/providers/gaming";
import { hardwareActivityProvider } from "@/shell/dynamic-island/activities/providers/hardware";
import { mediaActivityProvider } from "@/shell/dynamic-island/activities/providers/media";
import { notificationActivityProvider } from "@/shell/dynamic-island/activities/providers/notification";
import { systemActivityProvider } from "@/shell/dynamic-island/activities/providers/system";
import { timerActivityProvider } from "@/shell/dynamic-island/activities/providers/timer";

export const ACTIVITY_PROVIDERS: ActivityProvider[] = [
  systemActivityProvider,
  notificationActivityProvider,
  hardwareActivityProvider,
  callActivityProvider,
  mediaActivityProvider,
  downloadActivityProvider,
  gamingActivityProvider,
  timerActivityProvider,
];

export { mediaActivityProvider } from "@/shell/dynamic-island/activities/providers/media";
export { downloadActivityProvider } from "@/shell/dynamic-island/activities/providers/download";
export { callActivityProvider } from "@/shell/dynamic-island/activities/providers/call";
export { timerActivityProvider } from "@/shell/dynamic-island/activities/providers/timer";
export { gamingActivityProvider } from "@/shell/dynamic-island/activities/providers/gaming";
export { systemActivityProvider } from "@/shell/dynamic-island/activities/providers/system";
export { notificationActivityProvider } from "@/shell/dynamic-island/activities/providers/notification";
export { hardwareActivityProvider } from "@/shell/dynamic-island/activities/providers/hardware";
export { isLikelyGame } from "@/shell/dynamic-island/activities/providers/shared";
