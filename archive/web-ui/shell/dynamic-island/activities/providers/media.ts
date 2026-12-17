import { createActivity } from "@/shell/dynamic-island/activities/createActivity";
import type { ActivityContext } from "@/shell/dynamic-island/activities/context";
import type { MediaActivity } from "@/shell/dynamic-island/activities/types";
import { ISLAND_PRIORITIES } from "@/shell/dynamic-island/lib/priorities";
import { mediaKind } from "@/shell/media/mediaKind";

/** Spotify, browser video, GSMTC sessions → MediaActivity */
export function mediaActivityProvider(ctx: ActivityContext): MediaActivity | null {
  if (!ctx.enabled || !ctx.media?.title?.trim()) return null;

  const kind = mediaKind(ctx.media);
  const sceneId = kind === "video" ? "video" : "music";
  const artist = ctx.media.artist?.trim();
  const subtitle = artist || ctx.media.app || undefined;

  return createActivity({
    id: `media:active:${sceneId}`,
    kind: "media",
    sceneId,
    priority: ISLAND_PRIORITIES[sceneId],
    icon: ctx.media.artwork ?? null,
    title: ctx.media.title,
    subtitle,
    state: ctx.media.playing ? "active" : "paused",
    progress:
      ctx.media.durationMs && ctx.media.durationMs > 0
        ? {
            value: Math.min(
              100,
              ((ctx.media.positionMs ?? 0) / ctx.media.durationMs) * 100,
            ),
          }
        : undefined,
    expandable: true,
    source: ctx.media.app ?? "Media",
    payload: {
      sceneId,
      media: ctx.media,
      isVideoPreview: ctx.isVideoPreview,
      liveArtworkFrame: ctx.liveArtworkFrame,
    },
  }) as MediaActivity;
}
