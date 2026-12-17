import type { AgentDirective, AgentSignals } from "@/shell/agent/types";

export function decideAgent(signals: AgentSignals): AgentDirective {
  const {
    edit,
    gallery,
    panelOpen,
    previewOpen,
    dockActive,
    context,
    media,
    idleMs,
    pointerNearBottom,
    pointerNearTop,
  } = signals;

  if (edit || gallery) {
    return {
      taskbar: "pinned",
      status: "Design mode",
      detail: "Widgets are editable",
    };
  }

  if (previewOpen || dockActive) {
    return {
      taskbar: "visible",
      status: "Taskbar active",
    };
  }

  if (media?.playing) {
    const label = media.title.trim() || "Now playing";
    if (pointerNearBottom || dockActive) {
      return {
        taskbar: "visible",
        status: "Following media",
        detail: label,
      };
    }
    return {
      taskbar: "peek",
      status: "Media playing",
      detail: label,
    };
  }

  if (panelOpen) {
    return {
      taskbar: "visible",
      status: "Sidebar open",
    };
  }

  if (pointerNearBottom) {
    return {
      taskbar: "visible",
      status: "Ready",
    };
  }

  if (pointerNearTop && context?.foreground === "desktop") {
    return {
      taskbar: idleMs > 8000 ? "peek" : "visible",
      status: "Watching desktop",
    };
  }

  if (context?.foreground === "app") {
    return {
      taskbar: "peek",
      status: "App focused",
      detail: context.foregroundApp ?? undefined,
    };
  }

  if (context?.foreground === "desktop" && idleMs > 12000) {
    return {
      taskbar: "hidden",
      status: "Desktop clear",
      detail: context.widgetsVisible ? "Widgets on wallpaper" : "Widgets tucked away",
    };
  }

  return {
    taskbar: "visible",
    status: "Agent active",
  };
}

export function taskbarShouldShow(mode: AgentDirective["taskbar"], peekBoost: boolean) {
  if (mode === "hidden") return peekBoost;
  if (mode === "peek") return peekBoost;
  return true;
}
