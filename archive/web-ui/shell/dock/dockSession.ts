import type { TaskbarApp } from "@/lib/types";

export type DockSession = "coding" | "meeting" | "design";

const SESSION_NEEDLES: { id: DockSession; needles: string[] }[] = [
  { id: "meeting", needles: ["zoom", "microsoft teams", "google meet", "webex"] },
  { id: "design", needles: ["photoshop", "illustrator", "figma", "indesign"] },
  {
    id: "coding",
    needles: ["visual studio code", "cursor", "windows terminal", "powershell", "github.dev"],
  },
];

const PREFERRED: Record<DockSession, string[]> = {
  coding: ["code", "cursor", "windowsterminal", "powershell", "chrome", "msedge", "firefox", "brave"],
  meeting: ["zoom", "teams", "outlook", "chrome", "msedge"],
  design: ["photoshop", "illustrator", "figma", "explorer"],
};

export const SESSION_LABEL: Record<DockSession, string> = {
  coding: "Coding",
  meeting: "Meeting",
  design: "Design",
};

function compact(value: string) {
  return value.toLowerCase().replace(/\.exe$/i, "").replace(/[^a-z0-9]+/g, "");
}

export function detectDockSession(foreground: string | null | undefined): DockSession | null {
  const hay = (foreground ?? "").toLowerCase();
  if (!hay) return null;
  for (const session of SESSION_NEEDLES) {
    if (session.needles.some((needle) => hay.includes(needle))) return session.id;
  }
  return null;
}

function appRank(app: TaskbarApp, preferred: string[]) {
  const blob = compact(`${app.exeName} ${app.windows.map((win) => win.title).join(" ")}`);
  const index = preferred.findIndex((key) => blob.includes(compact(key)));
  return index === -1 ? preferred.length : index;
}

/** Pull the session's tools to the front. Other apps keep their relative order. */
export function orderAppsForSession(apps: TaskbarApp[], session: DockSession | null) {
  if (!session) return apps;
  const preferred = PREFERRED[session];
  return apps
    .map((app, index) => ({ app, index, rank: appRank(app, preferred) }))
    .sort((a, b) => a.rank - b.rank || a.index - b.index)
    .map((entry) => entry.app);
}
