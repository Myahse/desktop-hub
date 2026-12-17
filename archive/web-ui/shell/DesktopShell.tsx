import React, { useCallback, useEffect, useLayoutEffect, useState } from "react";
import { emit } from "@tauri-apps/api/event";
import { api } from "@/lib/api";
import { applyGlass } from "@/lib/nativeWindow";
import { type WidgetSize } from "@/widgets/types";
import { useDesktopData } from "@/widgets/state/useDesktopData";
import { useDesktopLayout } from "@/widgets/layout/useDesktopLayout";
import { useDesktopChromeState } from "@/widgets/state/useDesktopChromeState";
import {
  applySize,
  clampPosition,
  createContainer,
  getSurfaceMetrics,
  sidebarTiles,
  tileXY,
} from "@/widgets/layout/layoutUtils";
import { MacDock } from "@/shell/dock/MacDock";
import { MacMenuBar } from "@/shell/menubar/MacMenuBar";
import { useDesktopAgent } from "@/shell/agent/hooks/useDesktopAgent";
import { useSystemNotifications } from "@/shell/notifications/useSystemNotifications";
import { useShellTopBar } from "@/shell/hooks/useShellTopBar";
import { useAgentAutomation } from "@/shell/agent/hooks/useAgentAutomation";
import { useVoiceAgent } from "@/shell/agent/hooks/useVoiceAgent";
import { useVoiceActions } from "@/shell/agent/hooks/useVoiceActions";
import type { GalleryPick } from "@/widgets/ui/WidgetGallery";
import { WidgetPanel } from "@/widgets/ui/WidgetPanel";
import { ActivityManagerProvider, useActivityFeed } from "@/shell/activity";

function DesktopShellBody({
  edit,
  panelOpen,
  setGallery,
  setPanelOpen,
  enterEdit,
  exitEdit,
  removeWidget,
  resizeWidget,
  onSidebar,
  topBarMode,
  data,
  agent,
  systemNotifications,
  agentStatus,
  agentDetail,
  voice,
}: {
  edit: boolean;
  gallery: boolean;
  panelOpen: boolean;
  setGallery: React.Dispatch<React.SetStateAction<boolean>>;
  setPanelOpen: React.Dispatch<React.SetStateAction<boolean>>;
  enterEdit: () => void;
  exitEdit: () => void;
  addWidget: (pick: GalleryPick) => void;
  removeWidget: (id: string) => void;
  resizeWidget: (id: string, size: WidgetSize) => void;
  onSidebar: ReturnType<typeof sidebarTiles>;
  topBarMode: ReturnType<typeof useShellTopBar>["topBarMode"];
  data: ReturnType<typeof useDesktopData>;
  agent: ReturnType<typeof useDesktopAgent>;
  systemNotifications: ReturnType<typeof useSystemNotifications>;
  agentStatus: string;
  agentDetail?: string;
  voice: ReturnType<typeof useVoiceAgent>;
}) {
  const { activities, activeActivity } = useActivityFeed();

  return (
    <div className={`desktop desktop--shell${edit ? " desktop--edit" : ""}${panelOpen ? " desktop--panel-open" : ""}`}>
      <MacMenuBar
        topBarMode={topBarMode}
        edit={edit}
        clock={data.clock}
        stats={data.stats}
        panelOpen={panelOpen}
        islandMedia={agent.islandMedia}
        isVideoPreview={agent.isVideoPreview}
        liveArtworkFrame={agent.liveArtworkFrame}
        unreadMail={data.unread}
        systemBadges={systemNotifications.badges}
        onClearSystemBadge={(badge) => void systemNotifications.clearApp(badge)}
        mediaBusy={agent.nowPlayingBusy}
        agentStatus={agentStatus}
        agentDetail={agentDetail}
        agentContext={agent.context}
        voice={voice}
        onEdit={() => void enterEdit()}
        onDone={() => void exitEdit()}
        onGallery={() => {
          void enterEdit();
          setGallery(true);
        }}
        onTogglePanel={() => setPanelOpen((v) => !v)}
        onHideDesktop={() => void api.closePinWidget()}
        onMedia={(action) => void agent.runMedia(action)}
        onDismissVideoPreview={agent.dismissVideoPreview}
        onOpenMail={() => setPanelOpen(true)}
        onShowHub={() => void api.showHub()}
      />

      <WidgetPanel
        open={panelOpen}
        edit={edit}
        tiles={onSidebar}
        selected={null}
        data={data}
        activities={activities}
        activeActivityId={activeActivity?.id ?? null}
        onClose={() => setPanelOpen(false)}
        onSelect={() => undefined}
        onRemove={removeWidget}
        onResize={resizeWidget}
        onOpen={() => setPanelOpen(true)}
      />

      <MacDock
        edit={edit}
        panelOpen={panelOpen}
        agent={agent}
        onShowHub={() => void api.showHub()}
        onGallery={() => {
          void enterEdit();
          setGallery(true);
        }}
        onEdit={() => void enterEdit()}
        onDone={() => void exitEdit()}
        onTogglePanel={() => setPanelOpen((v) => !v)}
        onOpenDesktop={() => void api.openDesktopFolder()}
        onHideDesktop={() => void api.closePinWidget()}
      />

      {/* The widget gallery lives on the widgets layer now (MacWidgetGallery). */}
    </div>
  );
}

export function DesktopShell() {
  const data = useDesktopData();
  const { layout, updateLayout } = useDesktopLayout();
  const {
    edit,
    gallery,
    panelOpen,
    setGallery,
    setPanelOpen,
    activateEdit,
    deactivateEdit,
  } = useDesktopChromeState();

  useLayoutEffect(() => {
    void api.desktopShellReady();
  }, []);

  useEffect(() => {
    document.documentElement.dataset.surface = "shell";
    void applyGlass();
  }, []);

  useEffect(() => {
    void api.setShellPanelHint(panelOpen);
  }, [panelOpen]);

  useEffect(() => {
    void api.setShellGalleryHint(gallery);
  }, [gallery]);

  const exitEdit = useCallback(async () => {
    await deactivateEdit();
    await emit("desktop-exit-edit");
  }, [deactivateEdit]);

  const enterEdit = useCallback(async () => {
    await activateEdit();
    await emit("desktop-enter-edit");
  }, [activateEdit]);

  const addWidget = useCallback(
    (pick: GalleryPick) => {
      const m = getSurfaceMetrics();
      const count = layout.tiles.filter((t) => (t.placement ?? "desktop") === pick.placement).length;
      const tile = createContainer(pick.placement, m, count, {
        module: pick.module ?? null,
        title: pick.title,
        powerActions: pick.powerActions,
      });
      updateLayout((prev) => ({
        ...prev,
        tiles: [...prev.tiles, tile],
      }));
      if (pick.placement === "sidebar") setPanelOpen(true);
      void enterEdit();
      void emit("desktop-select-widget", { id: tile.id });
    },
    [enterEdit, layout.tiles, setPanelOpen, updateLayout],
  );

  const removeWidget = useCallback(
    (id: string) => {
      updateLayout((prev) => ({ ...prev, tiles: prev.tiles.filter((t) => t.id !== id) }));
      void emit("desktop-widget-remove", { id });
    },
    [updateLayout],
  );

  const resizeWidget = useCallback(
    (id: string, size: WidgetSize) => {
      const m = getSurfaceMetrics();
      updateLayout((prev) => ({
        ...prev,
        tiles: prev.tiles.map((t) => {
          if (t.id !== id) return t;
          const { x, y } = tileXY(t, m);
          return clampPosition(applySize(t, size), x, y, m);
        }),
      }));
      void emit("desktop-widget-resize", { id, size });
    },
    [updateLayout],
  );

  const onSidebar = sidebarTiles(layout);
  const { topBarMode } = useShellTopBar();
  const agent = useDesktopAgent({
    edit,
    gallery,
    panelOpen,
    islandMode: topBarMode === "dynamic_island",
  });
  const systemNotifications = useSystemNotifications(topBarMode === "dynamic_island");
  const [agentOverlay, setAgentOverlay] = useState<{ status: string; detail?: string } | null>(
    null,
  );

  const onAgentMessage = useCallback((status: string, detail?: string) => {
    setAgentOverlay({ status, detail });
    window.setTimeout(() => setAgentOverlay((current) => (current?.status === status ? null : current)), 6000);
  }, []);

  useAgentAutomation({
    media: agent.media,
    onAgentMessage,
  });

  const runVoice = useVoiceActions({
    enterEdit,
    openGallery: () => {
      void enterEdit();
      setGallery(true);
    },
    togglePanel: () => setPanelOpen((v) => !v),
    media: agent.media,
    runMedia: agent.runMedia,
    onHeard: onAgentMessage,
  });

  const voice = useVoiceAgent(runVoice);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.ctrlKey && event.shiftKey && event.key.toLowerCase() === "v") {
        event.preventDefault();
        voice.toggle();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [voice]);

  const agentStatus = agentOverlay?.status ?? agent.directive.status;
  const agentDetail = agentOverlay?.detail;

  return (
    <ActivityManagerProvider
      enabled
      input={{
        edit,
        voiceListening: voice.listening,
        voiceTranscript: voice.transcript,
        aiProcessing: voice.processing,
        media: agent.islandMedia,
        isVideoPreview: agent.isVideoPreview,
        liveArtworkFrame: agent.liveArtworkFrame,
        agentStatus,
        agentDetail,
        stats: data.stats,
        badges: systemNotifications.badges,
        agentContext: agent.context,
      }}
    >
      <DesktopShellBody
        edit={edit}
        gallery={gallery}
        panelOpen={panelOpen}
        setGallery={setGallery}
        setPanelOpen={setPanelOpen}
        enterEdit={enterEdit}
        exitEdit={exitEdit}
        addWidget={addWidget}
        removeWidget={removeWidget}
        resizeWidget={resizeWidget}
        onSidebar={onSidebar}
        topBarMode={topBarMode}
        data={data}
        agent={agent}
        systemNotifications={systemNotifications}
        agentStatus={agentStatus}
        agentDetail={agentDetail}
        voice={voice}
      />
    </ActivityManagerProvider>
  );
}
