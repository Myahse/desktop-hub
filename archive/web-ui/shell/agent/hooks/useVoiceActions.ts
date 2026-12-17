import { useCallback } from "react";
import { api } from "@/lib/api";
import type { VoiceCommand } from "@/shell/agent/voiceCommands";
import type { MediaSessionInfo } from "@/lib/types";

type Options = {
  enterEdit: () => Promise<void>;
  openGallery: () => void;
  togglePanel: () => void;
  media: MediaSessionInfo | null;
  runMedia: (action: string) => Promise<void>;
  onHeard?: (status: string, detail?: string) => void;
};

export function useVoiceActions({
  enterEdit,
  openGallery,
  togglePanel,
  media,
  runMedia,
  onHeard,
}: Options) {
  return useCallback(
    async (command: VoiceCommand) => {
      switch (command.type) {
        case "stopListening":
          onHeard?.("Voice idle");
          return;
        case "showHub":
          onHeard?.("Opening Hub");
          await api.showHub();
          return;
        case "morningBrief":
          onHeard?.("Morning brief");
          await api.openMorningBrief();
          return;
        case "hideWidgets":
          onHeard?.("Hiding widgets");
          await api.closePinWidget();
          return;
        case "editWidgets":
          onHeard?.("Edit mode");
          await enterEdit();
          return;
        case "openGallery":
          onHeard?.("Widget gallery");
          openGallery();
          return;
        case "toggleSidebar":
          onHeard?.("Sidebar");
          togglePanel();
          return;
        case "media":
          onHeard?.("Media", command.action);
          await runMedia(command.action);
          return;
        case "whatsPlaying": {
          const title = media?.title?.trim() || "Nothing playing";
          const detail = [media?.artist, media?.app].filter(Boolean).join(" · ");
          onHeard?.("Now playing", title);
          await api.sendNotification(`Now playing · ${title}`, detail || "No active media");
          return;
        }
        case "search":
          onHeard?.("Search", command.query);
          await api.openSystemSearch(command.query);
          return;
        case "volumeUp":
          onHeard?.("Volume", "Up");
          await api.volumeNudge("up");
          return;
        case "volumeDown":
          onHeard?.("Volume", "Down");
          await api.volumeNudge("down");
          return;
        case "mute":
          onHeard?.("Mute");
          await api.volumeNudge("mute");
          return;
        case "showDesktop":
          onHeard?.("Desktop");
          await api.focusDesktop();
          return;
        default:
          return;
      }
    },
    [enterEdit, media, onHeard, openGallery, runMedia, togglePanel],
  );
}
