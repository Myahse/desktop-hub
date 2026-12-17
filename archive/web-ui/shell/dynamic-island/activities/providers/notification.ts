import type { ActivityContext } from "@/shell/dynamic-island/activities/context";
import type { NotificationActivity } from "@/shell/dynamic-island/activities/types";

/** Windows toast badge diffs → NotificationActivity (transient queue from hook). */
export function notificationActivityProvider(ctx: ActivityContext): NotificationActivity[] {
  if (!ctx.enabled) return [];
  return ctx.transient.notifications as NotificationActivity[];
}
