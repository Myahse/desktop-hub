import type { DesktopAgentContext, MediaSessionInfo } from "@/lib/types";

export type TaskbarMode = "hidden" | "peek" | "visible" | "pinned";

export type AgentDirective = {
  taskbar: TaskbarMode;
  status: string;
  detail?: string;
};

export type AgentSignals = {
  edit: boolean;
  gallery: boolean;
  panelOpen: boolean;
  previewOpen: boolean;
  dockActive: boolean;
  context: DesktopAgentContext | null;
  media: MediaSessionInfo | null;
  idleMs: number;
  pointerNearBottom: boolean;
  pointerNearTop: boolean;
};
