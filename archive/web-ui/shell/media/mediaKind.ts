import type { MediaSessionInfo } from "@/lib/types";

const BROWSERS = ["chrome", "chromium", "brave", "edge", "firefox", "opera", "vivaldi", "mshtml"];
const VIDEO_SERVICES = ["youtube", "netflix", "twitch", "prime video", "disney", "hulu", "crunchyroll", "vimeo", "plex"];

export type MediaKind = "video" | "music";

export function mediaKind(media: MediaSessionInfo): MediaKind {
  const app = (media.app ?? "").toLowerCase();
  const title = (media.title ?? "").toLowerCase();

  if (app.includes("spotify") || app.includes("groove") || app.includes("music")) {
    return "music";
  }

  if (VIDEO_SERVICES.some((service) => app.includes(service) || title.includes(service))) {
    return "video";
  }

  if (BROWSERS.some((browser) => app.includes(browser))) {
    return "video";
  }

  if (media.artist?.trim()) {
    return "music";
  }

  return "music";
}

export function hasActiveMedia(media: MediaSessionInfo | null) {
  return Boolean(media?.title?.trim());
}
