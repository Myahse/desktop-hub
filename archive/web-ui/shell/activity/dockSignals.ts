import type { SystemNotificationBadge, TaskbarApp } from "@/lib/types";
import { isActivityKind } from "@/shell/dynamic-island/activities/types";
import type { GamingActivity, IslandActivity } from "@/shell/dynamic-island/activities/types";

export type DockIconSignals = {
  unread: number;
  downloading: boolean;
  error: boolean;
  onCall: boolean;
};

function compact(value: string) {
  return value.toLowerCase().replace(/\.exe$/i, "").replace(/[^a-z0-9]+/g, "");
}

/** Match a badge or activity label to a dock executable. */
export function matchesDockApp(app: TaskbarApp, label: string | null | undefined) {
  if (!label) return false;
  const appKey = compact(app.exeName);
  const labelKey = compact(label);
  if (!appKey || !labelKey) return false;
  if (appKey === labelKey) return true;
  const [shorter, longer] =
    appKey.length <= labelKey.length ? [appKey, labelKey] : [labelKey, appKey];
  if (shorter.length < 4) return false;
  return longer.includes(shorter);
}

export function signalsForApp(
  app: TaskbarApp,
  activities: IslandActivity[],
  badges: SystemNotificationBadge[],
): DockIconSignals {
  let unread = 0;
  for (const badge of badges) {
    if (matchesDockApp(app, badge.appName) || matchesDockApp(app, badge.appId)) {
      unread += badge.count;
    }
  }

  let downloading = false;
  let error = false;
  let onCall = false;

  for (const activity of activities) {
    const labels = [activity.source, activity.title];
    if (isActivityKind(activity, "download")) {
      labels.push(activity.payload.label);
      if (labels.some((label) => matchesDockApp(app, label))) downloading = true;
    }
    if (isActivityKind(activity, "call")) {
      labels.push(activity.payload.app);
      if (labels.some((label) => matchesDockApp(app, label))) onCall = true;
    }
    if (
      (activity.state === "warning" || activity.state === "critical") &&
      labels.some((label) => matchesDockApp(app, label))
    ) {
      error = true;
    }
  }

  return { unread, downloading, error, onCall };
}

export function signalsActive(signals: DockIconSignals) {
  return signals.unread > 0 || signals.downloading || signals.error || signals.onCall;
}

export function findGamingActivity(activities: IslandActivity[]): GamingActivity | null {
  for (const activity of activities) {
    if (isActivityKind(activity, "gaming")) return activity;
  }
  return null;
}
