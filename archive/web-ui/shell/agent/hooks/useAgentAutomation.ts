import { useEffect, useRef } from "react";
import {
  isPermissionGranted,
  requestPermission,
} from "@tauri-apps/plugin-notification";
import { api } from "@/lib/api";
import type { MediaSessionInfo } from "@/lib/types";

function sessionKey(media: MediaSessionInfo | null) {
  if (!media) return "";
  return `${media.app ?? ""}|${media.title}|${media.playing}`;
}

type Options = {
  enabled?: boolean;
  media: MediaSessionInfo | null;
  onAgentMessage?: (status: string, detail?: string) => void;
};

export function useAgentAutomation({ enabled = true, media, onAgentMessage }: Options) {
  const briefChecked = useRef(false);
  const lastMediaKey = useRef("");
  const lastPlaying = useRef(false);

  useEffect(() => {
    if (!enabled) return;
    void (async () => {
      let granted = await isPermissionGranted();
      if (!granted) {
        granted = (await requestPermission()) === "granted";
      }
    })();
  }, [enabled]);

  useEffect(() => {
    if (!enabled || briefChecked.current) return;
    briefChecked.current = true;

    void (async () => {
      try {
        const [showBrief, morningEnabled] = await Promise.all([
          api.shouldShowBriefFirst(),
          api.getSetting("agent_morning_brief"),
        ]);
        if (morningEnabled === "0" || !showBrief) return;

        onAgentMessage?.("Morning brief ready", "Opening Hub");
        await api.sendNotification(
          "Desktop Agent",
          "Your morning brief is ready — opening Hub.",
        );
        window.setTimeout(() => {
          void api.openMorningBrief();
        }, 1200);
      } catch {
        /* optional automation */
      }
    })();
  }, [enabled, onAgentMessage]);

  useEffect(() => {
    if (!enabled || !media?.title.trim()) return;

    const key = sessionKey(media);
    const started =
      media.playing &&
      (!lastPlaying.current || (key !== lastMediaKey.current && key.length > 0));

    lastPlaying.current = media.playing;
    lastMediaKey.current = key;

    if (!started) return;

    void (async () => {
      const notify = (await api.getSetting("agent_media_notify")) ?? "1";
      if (notify === "0") return;

      const title = media.title.trim();
      const body = [media.artist, media.app].filter(Boolean).join(" · ") || "Now playing";
      onAgentMessage?.("Following media", title);
      try {
        await api.sendNotification(`Now playing · ${title}`, body);
      } catch {
        /* notifications optional */
      }
    })();
  }, [enabled, media, onAgentMessage]);
}
