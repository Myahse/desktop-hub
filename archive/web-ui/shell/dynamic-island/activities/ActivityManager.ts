import { activityToScene } from "@/shell/dynamic-island/activities/activityToScene";
import type { ActivityContext, ActivityProvider } from "@/shell/dynamic-island/activities/context";
import { ACTIVITY_PROVIDERS } from "@/shell/dynamic-island/activities/providers";
import type { IslandActivity } from "@/shell/dynamic-island/activities/types";
import type { ActiveIslandScene } from "@/shell/dynamic-island/types/scenes";

function flatten(
  result: IslandActivity | IslandActivity[] | null | undefined,
): IslandActivity[] {
  if (result == null) return [];
  return Array.isArray(result) ? result : [result];
}

/** Collect all active activities from registered providers. */
export function collectActivities(
  ctx: ActivityContext,
  providers: ActivityProvider[] = ACTIVITY_PROVIDERS,
): IslandActivity[] {
  const out: IslandActivity[] = [];
  for (const provider of providers) {
    out.push(...flatten(provider(ctx)));
  }
  return out;
}

/** Pick the highest-priority activity — the island asks only this question. */
export function resolveActiveActivity(
  activities: IslandActivity[],
): IslandActivity | null {
  if (activities.length === 0) return null;
  let best = activities[0];
  for (let i = 1; i < activities.length; i += 1) {
    if (activities[i].priority > best.priority) best = activities[i];
  }
  return best;
}

/** Full pipeline: context → activities → winner → renderable scene. */
export function resolveActivityScene(
  ctx: ActivityContext,
  providers?: ActivityProvider[],
): {
  activities: IslandActivity[];
  activeActivity: IslandActivity | null;
  activeScene: ActiveIslandScene | null;
} {
  const activities = collectActivities(ctx, providers);
  const activeActivity = resolveActiveActivity(activities);
  const activeScene = activeActivity ? activityToScene(activeActivity) : null;
  return { activities, activeActivity, activeScene };
}
