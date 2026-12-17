import type { ActivityContext } from "@/shell/dynamic-island/activities/context";
import type { HardwareActivity } from "@/shell/dynamic-island/activities/types";

/** USB / Bluetooth plug events → HardwareActivity (transient queue from hook). */
export function hardwareActivityProvider(ctx: ActivityContext): HardwareActivity[] {
  if (!ctx.enabled) return [];
  return ctx.transient.hardware as HardwareActivity[];
}
