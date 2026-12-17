export type VoiceCommand =
  | { type: "showHub" }
  | { type: "morningBrief" }
  | { type: "hideWidgets" }
  | { type: "editWidgets" }
  | { type: "openGallery" }
  | { type: "toggleSidebar" }
  | { type: "media"; action: "play" | "pause" | "toggle" | "next" | "previous" }
  | { type: "whatsPlaying" }
  | { type: "search"; query: string }
  | { type: "volumeUp" }
  | { type: "volumeDown" }
  | { type: "mute" }
  | { type: "showDesktop" }
  | { type: "stopListening" };

function normalize(raw: string) {
  return raw
    .trim()
    .toLowerCase()
    .replace(/[.,!?]/g, " ")
    .replace(/\s+/g, " ");
}

function matches(text: string, phrases: string[]) {
  return phrases.some(
    (phrase) => text === phrase || text.startsWith(`${phrase} `) || text.includes(` ${phrase}`),
  );
}

export function parseVoiceCommand(raw: string): VoiceCommand | null {
  const text = normalize(raw);
  if (!text) return null;

  if (matches(text, ["stop listening", "stop", "cancel", "never mind", "nevermind"])) {
    return { type: "stopListening" };
  }
  if (matches(text, ["morning brief", "show brief", "today brief", "open brief", "daily brief"])) {
    return { type: "morningBrief" };
  }
  if (matches(text, ["open hub", "show hub", "launch hub"])) {
    return { type: "showHub" };
  }
  if (matches(text, ["hide widgets", "hide desktop", "turn off widgets", "close widgets"])) {
    return { type: "hideWidgets" };
  }
  if (matches(text, ["edit widgets", "edit desktop", "jiggle mode", "move widgets"])) {
    return { type: "editWidgets" };
  }
  if (matches(text, ["widget gallery", "open gallery", "add widget", "new widget"])) {
    return { type: "openGallery" };
  }
  if (matches(text, ["toggle sidebar", "open sidebar", "show sidebar", "today panel", "today sidebar"])) {
    return { type: "toggleSidebar" };
  }
  if (matches(text, ["what's playing", "whats playing", "now playing", "what is playing"])) {
    return { type: "whatsPlaying" };
  }
  if (matches(text, ["next track", "next song", "skip", "skip track"])) {
    return { type: "media", action: "next" };
  }
  if (matches(text, ["previous track", "previous song", "go back", "last track"])) {
    return { type: "media", action: "previous" };
  }
  if (matches(text, ["pause", "pause music", "pause video", "stop music"])) {
    return { type: "media", action: "pause" };
  }
  if (matches(text, ["play", "resume", "continue", "play music"])) {
    return { type: "media", action: "play" };
  }
  if (matches(text, ["toggle play", "play pause"])) {
    return { type: "media", action: "toggle" };
  }
  if (matches(text, ["volume up", "louder", "turn up volume", "turn it up"])) {
    return { type: "volumeUp" };
  }
  if (matches(text, ["volume down", "quieter", "turn down volume", "turn it down"])) {
    return { type: "volumeDown" };
  }
  if (matches(text, ["mute", "unmute", "toggle mute"])) {
    return { type: "mute" };
  }
  if (matches(text, ["show desktop", "go to desktop", "desktop please"])) {
    return { type: "showDesktop" };
  }

  const searchPrefixes = ["search for ", "search ", "look up ", "find "];
  for (const prefix of searchPrefixes) {
    if (text.startsWith(prefix)) {
      const query = text.slice(prefix.length).trim();
      if (query) return { type: "search", query };
    }
  }

  return null;
}

export const VOICE_HINTS = [
  "morning brief",
  "open hub",
  "edit widgets",
  "what's playing",
  "pause / play",
  "volume up",
  "search for …",
];
