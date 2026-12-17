import type { DesktopAgentContext, SystemStats } from "@/lib/types";

const GAME_BLOCKLIST = [
  "chrome",
  "firefox",
  "edge",
  "brave",
  "opera",
  "code",
  "cursor",
  "explorer",
  "widget",
  "desktop hub",
  "spotify",
  "discord",
  "slack",
  "teams",
  "zoom",
  "claude",
  "chatgpt",
  "copilot",
];

// A single 20% threshold made GPU-accelerated apps (e.g. Electron clients idling
// around 20%) flip in and out of "gaming", which kept inserting and removing the
// dock's game readout. Enter on clearly heavy use; leave only well below it.
const GPU_ENTER_PCT = 40;
const GPU_EXIT_PCT = 25;
let gamingApp: string | null = null;

export function isLikelyGame(
  ctx: DesktopAgentContext | null,
  stats: SystemStats | null,
): boolean {
  const name = ctx?.foreground === "app" ? (ctx.foregroundApp ?? "").toLowerCase() : "";
  if (!name || GAME_BLOCKLIST.some((b) => name.includes(b))) {
    gamingApp = null;
    return false;
  }
  if (name.includes("game")) return true;
  const gpu = stats?.gpu_pct ?? 0;
  if (gamingApp === name) {
    if (gpu < GPU_EXIT_PCT) gamingApp = null;
  } else if (gpu >= GPU_ENTER_PCT) {
    gamingApp = name;
  }
  return gamingApp === name;
}
