import { islandScene } from "@/shell/dynamic-island/lib/sceneFactory";
import type { ActiveIslandScene } from "@/shell/dynamic-island/types/scenes";
import type { IslandActivity } from "@/shell/dynamic-island/activities/types";
import {
  isActivityKind,
  type DownloadActivityPayload,
  type GamingActivityPayload,
  type HardwareActivityPayload,
  type MediaActivityPayload,
  type NotificationActivityPayload,
  type SystemActivityPayload,
} from "@/shell/dynamic-island/activities/types";

/** Map a resolved activity into the island scene the renderer already understands. */
export function activityToScene(activity: IslandActivity): ActiveIslandScene | null {
  const meta = {
    priority: activity.priority,
    transient: !activity.persistent,
    ttlMs: activity.duration,
  };

  if (isActivityKind(activity, "media")) {
    const p = activity.payload as MediaActivityPayload;
    if (p.sceneId === "video") {
      return islandScene({
        id: "video",
        ...meta,
        media: p.media,
        isVideoPreview: p.isVideoPreview,
        liveArtworkFrame: p.liveArtworkFrame,
      });
    }
    return islandScene({
      id: "music",
      ...meta,
      media: p.media,
    });
  }

  if (isActivityKind(activity, "download")) {
    const p = activity.payload as DownloadActivityPayload;
    return islandScene({
      id: "download",
      ...meta,
      label: p.label,
      title: activity.title,
      pct: activity.progress?.value ?? 0,
      indeterminate: activity.progress?.indeterminate,
      receivedBytes: p.receivedBytes,
      totalBytes: p.totalBytes,
      speedBps: p.speedBps,
      etaSec: p.etaSec,
    });
  }

  if (isActivityKind(activity, "gaming")) {
    const p = activity.payload as GamingActivityPayload;
    return islandScene({
      id: "gaming",
      ...meta,
      game: p.game,
      fps: p.fps,
      gpuPct: p.gpuPct,
      gpuTempC: p.gpuTempC,
    });
  }

  if (isActivityKind(activity, "notification")) {
    const p = activity.payload as NotificationActivityPayload;
    return islandScene({
      id: "notification",
      ...meta,
      app: p.app,
      title: activity.title,
      body: p.body,
      icon: activity.icon,
    });
  }

  if (isActivityKind(activity, "hardware")) {
    const p = activity.payload as HardwareActivityPayload;
    return islandScene({
      id: "hardware",
      ...meta,
      event: p.event,
      device: p.device,
      kind: p.deviceKind,
    });
  }

  if (isActivityKind(activity, "system")) {
    const p = activity.payload as SystemActivityPayload;
    switch (p.sceneId) {
      case "alert":
        return islandScene({
          id: "alert",
          ...meta,
          level: p.level ?? "warn",
          title: activity.title,
          detail: p.detail ?? activity.subtitle,
        });
      case "voice":
        return islandScene({
          id: "voice",
          ...meta,
          transcript: p.transcript,
        });
      case "ai":
        return islandScene({
          id: "ai",
          ...meta,
          phase: p.aiPhase ?? "thinking",
          label: p.aiLabel ?? activity.title,
        });
      case "agent":
        return islandScene({
          id: "agent",
          ...meta,
          status: p.agentStatus ?? "Agent",
          detail: p.detail ?? activity.title,
        });
      case "edit":
        return islandScene({ id: "edit", ...meta });
      case "performance":
        if (!p.stats) return null;
        return islandScene({ id: "performance", ...meta, stats: p.stats });
      case "network":
        return islandScene({
          id: "network",
          ...meta,
          connected: p.connected ?? false,
          ssid: p.ssid,
        });
      default:
        return null;
    }
  }

  return null;
}
