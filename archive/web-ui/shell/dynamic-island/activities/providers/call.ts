import type { ActivityContext } from "@/shell/dynamic-island/activities/context";
import type { CallActivity } from "@/shell/dynamic-island/activities/types";

/** Discord, Teams, Zoom calls → CallActivity (stub until call detection lands). */
export function callActivityProvider(_ctx: ActivityContext): CallActivity | null {
  return null;
}
