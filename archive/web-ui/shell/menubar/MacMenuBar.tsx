import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";

import { api } from "@/lib/api";
import { setShellCapture } from "@/shell/lib/shellCapture";
import { useNativeBarActive } from "@/shell/lib/useNativeBarActive";

import type {

  DesktopAgentContext,

  MediaSessionInfo,

  ShellTopBarMode,

  SystemStats,

  SystemNotificationBadge,

  WifiNetwork,

} from "@/lib/types";

import { ControlCenterPanel } from "@/shell/control-center/ControlCenterPanel";

import {
  DynamicIslandHub,
  DynamicIslandIdle,
  IslandMorph,
  resetIslandHintCache,
  useActivityFeed,
  useActivityInputPatch,
  useIslandBehavior,
  useIslandHint,
  useIslandHover,
  useIslandSession,
} from "@/shell/dynamic-island";

import { VoiceAgentButton } from "@/shell/menubar/VoiceAgentButton";

import { BoltIcon, HomeIcon } from "@/shell/icons";

import { useMenuBarStatus } from "@/shell/menubar/hooks/useMenuBarStatus";

import { useIslandBadges } from "@/shell/menubar/hooks/useIslandBadges";

import { useForegroundApp } from "@/shell/menubar/hooks/useForegroundApp";

import { useSystemControls } from "@/shell/control-center/hooks/useSystemControls";

import type { useVoiceAgent } from "@/shell/agent/hooks/useVoiceAgent";



type MenuId = "hub" | "system" | "app" | "widgets" | "view" | "controls" | null;

type VoiceHandle = ReturnType<typeof useVoiceAgent>;



type Props = {

  topBarMode: ShellTopBarMode;

  edit: boolean;

  clock: Date;

  stats: SystemStats | null;

  panelOpen: boolean;

  islandMedia: MediaSessionInfo | null;

  isVideoPreview: boolean;

  liveArtworkFrame?: number;

  unreadMail: number;

  systemBadges: SystemNotificationBadge[];

  onClearSystemBadge: (badge: SystemNotificationBadge) => void;

  mediaBusy: boolean;

  agentStatus: string;

  agentDetail?: string;

  agentContext: DesktopAgentContext | null;

  voice: VoiceHandle;

  onEdit: () => void;

  onDone: () => void;

  onGallery: () => void;

  onTogglePanel: () => void;

  onHideDesktop: () => void;

  onMedia: (action: string) => void;

  onDismissVideoPreview: () => void;

  onOpenMail: () => void;

  onShowHub: () => void;

};



function batteryLabel(stats: SystemStats | null) {

  if (stats?.battery_pct == null) return null;

  const pct = Math.round(stats.battery_pct);

  return `${pct}%`;

}



function networkTitle(connected: boolean, wifi: boolean, ssid: string | null, signal: number | null) {

  if (!connected) return "No connection";

  if (wifi) {

    const name = ssid ? ` · ${ssid}` : "";

    const bars = signal != null ? ` · ${signal}%` : "";

    return `Wi‑Fi${name}${bars}`;

  }

  return "Connected";

}



function signalBars(signal: number | null) {

  if (signal == null) return 3;

  if (signal >= 75) return 3;

  if (signal >= 45) return 2;

  return 1;

}



function networkMeta(net: WifiNetwork) {

  if (net.connected) return `Connected${net.signal != null ? ` · ${net.signal}%` : ""}`;

  if (net.saved && !net.inRange) return "Known · not in range";

  if (net.saved) return `Known${net.signal != null ? ` · ${net.signal}%` : ""}`;

  if (!net.secured) return `Open${net.signal != null ? ` · ${net.signal}%` : ""}`;

  return `Secured${net.signal != null ? ` · ${net.signal}%` : ""}`;

}



export function MacMenuBar({

  topBarMode,

  edit,

  clock,

  stats,

  panelOpen,

  islandMedia,

  unreadMail,

  systemBadges,

  onClearSystemBadge,

  mediaBusy,

  agentStatus,

  agentDetail,

  voice,

  onEdit,

  onDone,

  onGallery,

  onTogglePanel,

  onHideDesktop,

  onMedia,

  onDismissVideoPreview,

  onOpenMail,

  onShowHub,

}: Props) {

  const isMinimal = topBarMode === "minimal_bar";

  const [openMenu, setOpenMenu] = useState<MenuId>(null);

  const islandRef = useRef<HTMLDivElement>(null);

  const floatRef = useRef<HTMLDivElement>(null);

  const minimalShellRef = useRef<HTMLDivElement>(null);

  const controlsToggleRef = useRef<HTMLButtonElement>(null);

  const controlsPanelRef = useRef<HTMLDivElement>(null);

  const barRef = useRef<HTMLElement>(null);

  const controlsOpen = openMenu === "controls";



  const badges = useIslandBadges({
    unreadMail,
    onOpenMail,
    systemBadges,
    onClearSystemBadge,
  });

  const [joinTarget, setJoinTarget] = useState<WifiNetwork | null>(null);
  const [joinPassword, setJoinPassword] = useState("");
  const [networkExpanded, setNetworkExpanded] = useState(false);

  const {
    network,
    wifiNetworks,
    wifiEnabled,
    bluetooth,
    connectivityLinks,
    wifiBusy,
    connectivityBusy,
    wifiError,
    setWifiError,
    connectWifi,
    toggleConnectivity,
  } = useMenuBarStatus(controlsOpen && networkExpanded);

  // The native taskbar draws the island itself; the web one steps aside.
  const nativeIsland = useNativeBarActive();
  const islandVisible = !isMinimal && !nativeIsland;
  const { behavior, collapse, cyclePinMode } = useIslandBehavior(islandVisible);

  const patchActivityInput = useActivityInputPatch();
  const { activeScene: feedScene } = useActivityFeed();
  const resolvedScene = islandVisible ? feedScene : null;

  useEffect(() => {
    patchActivityInput({
      pinMode: behavior.pinMode,
      networkConnected: network?.connected ?? true,
      networkSsid: network?.ssid ?? null,
    });
  }, [behavior.pinMode, network?.connected, network?.ssid, patchActivityInput]);

  const islandSceneKey = resolvedScene
    ? resolvedScene.id === "hardware"
      ? `hardware:${resolvedScene.event}:${resolvedScene.device}`
      : resolvedScene.id === "music" || resolvedScene.id === "video"
        ? `${resolvedScene.id}:${resolvedScene.media.title ?? ""}`
        : `${resolvedScene.id}:${agentDetail ?? ""}:${islandMedia?.title ?? ""}`
    : "idle";

  const { scene: activeScene } = useIslandSession({
    scene: resolvedScene,
    sceneKey: islandSceneKey,
  });

  const showIdle = islandVisible && !activeScene;
  const hoverExpandIds = new Set([
    "music",
    "video",
    "gaming",
    "performance",
    "notification",
    "download",
  ]);

  const isHoverExpandScene = activeScene != null && hoverExpandIds.has(activeScene.id);
  const [clickExpanded, setClickExpanded] = useState(false);
  const islandCursorOver = useIslandHover(
    islandVisible && behavior.expandTrigger === "hover" && (showIdle || isHoverExpandScene),
  );
  const pointerExpanded =
    behavior.expandTrigger === "hover" ? islandCursorOver : clickExpanded;
  const idleExpanded = pointerExpanded || behavior.pinned;
  const hubExpanded = pointerExpanded || behavior.pinned;
  // Whether the island's shape is in its open (large-radius) form.
  const islandMorphExpanded = activeScene
    ? hubExpanded && isHoverExpandScene
    : showIdle
      ? idleExpanded
      : false;

  useEffect(() => {
    if (!showIdle) {
      setClickExpanded(false);
    } else {
      resetIslandHintCache();
    }
  }, [showIdle]);

  useEffect(() => {
    if (!idleExpanded && !hubExpanded) return;
    const onDown = (event: MouseEvent) => {
      const root = floatRef.current;
      if (!root || root.contains(event.target as Node)) return;
      collapse();
      setClickExpanded(false);
    };
    window.addEventListener("mousedown", onDown);
    return () => window.removeEventListener("mousedown", onDown);
  }, [idleExpanded, hubExpanded, collapse]);

  const menuExpanded = openMenu !== null;

  const {

    controls,

    busy: controlsBusy,

    error: controlsError,

    nudgeVolume,

    setMuted,

    commitVolume,

    commitBrightness,

    beginAdjust,

    runPower,

    runMedia,

  } = useSystemControls(controlsOpen);



  const closeControls = useCallback(() => {

    setOpenMenu(null);

    resetIslandHintCache();

    setShellCapture("menubar", false);

    void api.setShellIslandHint(-1, -1, -1, -1);

  }, []);



  const openControls = useCallback(() => {

    setShellCapture("menubar", true);

    setOpenMenu("controls");

  }, []);

  const toggleControls = useCallback(() => {

    if (controlsOpen) closeControls();

    else openControls();

  }, [controlsOpen, closeControls, openControls]);



  useEffect(() => {

    if (!controlsOpen) {

      setJoinTarget(null);

      setJoinPassword("");

      setNetworkExpanded(false);

    }

  }, [controlsOpen]);






  const menubarExpanded = menuExpanded || controlsOpen || idleExpanded || hubExpanded;

  useLayoutEffect(() => {
    // Tell native code the island is expanded on hover too — otherwise the hit zone
    // stays tight and the pill collapses while moving to the gear or controls.
    void api.setShellMenubarHint(islandVisible || isMinimal, menubarExpanded);
  }, [islandVisible, isMinimal, menubarExpanded]);

  const hintVisible = islandVisible || isMinimal;

  const hintAnchorRef = isMinimal ? minimalShellRef : floatRef;

  const { syncHint: syncIslandHint } = useIslandHint({
    visible: hintVisible,
    anchorRef: hintAnchorRef,
    controlsRef: controlsPanelRef,
    // The island bar's Control Center sits outside the island; keep it out of its hit zone.
    controlsOpen: isMinimal && controlsOpen,
    expanded: menubarExpanded,
    deps: [
      isMinimal,
      showIdle,
      activeScene?.id,
      hubExpanded,
      idleExpanded,
      networkExpanded,
      islandMedia?.title,
      islandMedia?.playing,
      voice.listening,
      agentStatus,
      agentDetail,
      badges.length,
      unreadMail,
      systemBadges.length,
    ],
  });

  useEffect(() => {

    if (!openMenu || controlsOpen) return;

    const close = (e: MouseEvent) => {

      if (barRef.current && !barRef.current.contains(e.target as Node)) {

        setOpenMenu(null);

      }

    };

    window.addEventListener("mousedown", close);

    return () => window.removeEventListener("mousedown", close);

  }, [openMenu, controlsOpen]);

  // An open menu takes every click until dismissed, as on macOS: a click outside it
  // lands on the shell and closes it instead of falling through to the window below.
  useEffect(() => {
    setShellCapture("menubar", openMenu !== null);
  }, [openMenu]);

  // The bar's strip is reserved as screen space, so maximized windows open below it.
  useEffect(() => {
    // The pill floats over windows; no strip is kept for it.
    const reserve = () => void api.setMenubarReserve(0);
    reserve();
    window.addEventListener("resize", reserve);
    return () => window.removeEventListener("resize", reserve);
  }, [islandVisible]);

  // A fullscreen app in front (a game, a video): the pill steps aside.
  const foreground = useForegroundApp(islandVisible && openMenu === null);

  useEffect(() => {

    if (!controlsOpen) return;

    const onKey = (event: KeyboardEvent) => {

      if (event.key !== "Escape") return;

      event.preventDefault();

      closeControls();

    };

    window.addEventListener("keydown", onKey, true);

    return () => window.removeEventListener("keydown", onKey, true);

  }, [controlsOpen, closeControls]);



  useEffect(() => {

    const onKey = (event: KeyboardEvent) => {

      if (event.ctrlKey && event.shiftKey && event.key.toLowerCase() === "c") {

        event.preventDefault();

        if (controlsOpen) closeControls();

        else openControls();

      }

    };

    window.addEventListener("keydown", onKey);

    return () => window.removeEventListener("keydown", onKey);

  }, [controlsOpen, closeControls, openControls]);



  // No seconds: a ticking clock keeps the island's resting state in motion.
  const time = clock.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });

  const date = clock.toLocaleDateString([], { weekday: "short", month: "short", day: "numeric" });

  const battery = batteryLabel(stats);

  const connected = network?.connected ?? false;

  const wifi = network?.wifi ?? false;

  const signal = network?.signal ?? null;

  const ssid = network?.ssid ?? null;

  const bars = signalBars(signal);



  function toggle(id: MenuId) {

    if (id === "controls") {

      if (controlsOpen) closeControls();

      else openControls();

      return;

    }

    setOpenMenu((prev) => (prev === id ? null : id));

  }



  function pick(action: () => void) {

    setOpenMenu(null);

    action();

  }



  async function pickNetwork(net: WifiNetwork) {

    if (net.connected || wifiBusy) return;

    if (!net.inRange && !net.saved) return;

    setWifiError(null);

    if (net.saved || !net.secured) {

      try {

        await connectWifi(net.ssid);

        setJoinTarget(null);

        setJoinPassword("");

      } catch {

        /* panel shows error */

      }

      return;

    }

    setJoinTarget(net);

    setJoinPassword("");

  }



  async function submitJoin(e: React.FormEvent) {

    e.preventDefault();

    if (!joinTarget || wifiBusy) return;

    try {

      await connectWifi(joinTarget.ssid, joinPassword);

      setJoinTarget(null);

      setJoinPassword("");

    } catch {

      /* panel shows error */

    }

  }



  const handleCancelJoin = useCallback(() => {

    setJoinTarget(null);

    setJoinPassword("");

    setWifiError(null);

  }, [setWifiError]);



  const handleMuteToggle = useCallback(() => {

    void setMuted(!(controls?.muted ?? false));

  }, [controls?.muted, setMuted]);



  const controlPanelProps = useMemo(

    () => ({

      stats,

      controls,

      controlsBusy,

      controlsError,

      ssid,

      wifiEnabled,

      wifiNetworks,

      wifiBusy,

      connectivityBusy,

      wifiError,

      bluetooth,

      links: connectivityLinks,

      joinTarget,

      joinPassword,

      onJoinPasswordChange: setJoinPassword,

      onCancelJoin: handleCancelJoin,

      onSubmitJoin: (e: React.FormEvent) => void submitJoin(e),

      onPickNetwork: (net: WifiNetwork) => void pickNetwork(net),

      onToggle: (setting: string, enabled: boolean) => void toggleConnectivity(setting, enabled),

      onVolumeCommit: (level: number) => void commitVolume(level),

      onVolumeNudge: (direction: "up" | "down") => void nudgeVolume(direction),

      onMuteToggle: handleMuteToggle,

      onBrightnessCommit: (level: number) => void commitBrightness(level),

      onAdjustStart: beginAdjust,

      onPower: (action: string) => void runPower(action),

      onMedia: (action: string) => void runMedia(action),

      networkMeta,

      networkExpanded,

      onNetworkExpandedChange: setNetworkExpanded,

    }),

    [

      stats,

      controls,

      controlsBusy,

      controlsError,

      ssid,

      wifiEnabled,

      wifiNetworks,

      wifiBusy,

      connectivityBusy,

      wifiError,

      bluetooth,

      connectivityLinks,

      joinTarget,

      joinPassword,

      handleCancelJoin,

      handleMuteToggle,

      commitVolume,

      nudgeVolume,

      commitBrightness,

      beginAdjust,

      runPower,

      runMedia,

      networkExpanded,

    ],

  );



  const widgetsMenu = (
    <div className="macbar__menu">
      <button type="button" className={`macbar__item${openMenu === "widgets" ? " is-open" : ""}`} onClick={() => toggle("widgets")}>Widgets</button>
      {openMenu === "widgets" ? (
        <ul className="macbar__drop">
          <li><button type="button" onClick={() => pick(onEdit)}>Edit Widgets…</button></li>
          <li><button type="button" onClick={() => pick(onGallery)}>Widget Gallery…</button></li>
        </ul>
      ) : null}
    </div>
  );

  const viewMenu = (
    <div className="macbar__menu">
      <button type="button" className={`macbar__item${openMenu === "view" ? " is-open" : ""}`} onClick={() => toggle("view")}>View</button>
      {openMenu === "view" ? (
        <ul className="macbar__drop">
          <li><button type="button" onClick={() => pick(onTogglePanel)}>{panelOpen ? "Hide Sidebar" : "Show Sidebar"}</button></li>
        </ul>
      ) : null}
    </div>
  );

  const controlsMenu = (
    <div className="macbar__menu macbar__menu--controls">
      <button
        type="button"
        className={`macbar__status macbar__net${connected ? " is-online" : " is-offline"}${controlsOpen ? " is-open" : ""}`}
        title={networkTitle(connected, wifi, ssid, signal)}
        aria-expanded={controlsOpen}
        onClick={() => toggle("controls")}
      >
        <span className={`macbar__wifi${connected ? "" : " is-off"}`} data-bars={bars} aria-hidden="true"><i /><i /><i /></span>
      </button>
      <button ref={controlsToggleRef} type="button" className={`macbar__status macbar__control-toggle${controlsOpen ? " is-open" : ""}`} title="Control Center" aria-expanded={controlsOpen} onClick={() => toggle("controls")}>
        <span className="macbar__control-icon" aria-hidden="true"><i /><i /></span>
      </button>
      {controlsOpen ? (
        <div ref={controlsPanelRef}>
          <ControlCenterPanel {...controlPanelProps} onClose={closeControls} />
        </div>
      ) : null}
    </div>
  );

  const batteryButton = battery ? (
    <button type="button" className="macbar__battery macbar__battery-btn" onClick={() => openControls()}>{battery}{stats?.battery_charging ? <BoltIcon size={11} aria-label="Charging" /> : null}</button>
  ) : null;

  return (

    <>

      {controlsOpen ? (

        <button

          type="button"

          className="macbar__controls-backdrop"

          aria-label="Close Control Center"

          onClick={closeControls}

        />

      ) : null}

    <header

      ref={barRef}

      className={`macbar macbar--${isMinimal ? "minimal" : "dynamic"}${edit ? " macbar--edit" : ""}${islandVisible || isMinimal ? " macbar--revealed" : ""}${!isMinimal ? " macbar--anchored" : ""}${controlsOpen ? " macbar--controls-open" : ""}`}

    >

      {isMinimal ? (

        <div className="macbar__minimal-shell" ref={minimalShellRef}>

          <nav className="macbar__left" aria-label="Application menu">

            <button type="button" className="macbar__hub-mark" aria-label="Hub menu" onClick={() => toggle("hub")}><HomeIcon size={15} /></button>

            <div className="macbar__menu">

              <button type="button" className={`macbar__item${openMenu === "hub" ? " is-open" : ""}`} onClick={() => toggle("hub")}>Hub</button>

              {openMenu === "hub" ? (

                <ul className="macbar__drop">

                  <li><button type="button" onClick={() => pick(onHideDesktop)}>Hide Widgets</button></li>

                  <li><button type="button" onClick={() => pick(onShowHub)}>Open Hub</button></li>

                </ul>

              ) : null}

            </div>

            {widgetsMenu}

            {viewMenu}

            {edit ? <span className="macbar__edit-label">Editing</span> : null}

          </nav>

          <div className="macbar__right">

            <VoiceAgentButton

              supported={voice.supported}

              listening={voice.listening}

              transcript={voice.transcript}

              error={voice.error}

              onToggle={voice.toggle}

              onClearError={voice.clearError}

            />

            {edit ? (

              <button type="button" className="macbar__done" onClick={onDone}>Done</button>

            ) : (

              <>

                {controlsMenu}

                {batteryButton}

                <span className="macbar__agent macbar__agent--mini" title={agentDetail ?? agentStatus}>

                  <span className="macbar__agent-dot" aria-hidden="true" />

                </span>

                <span className="macbar__clock" title={date}>{time}</span>

              </>

            )}

          </div>

        </div>

      ) : islandVisible ? (
        <>
        {/* No bar across the top: just the island, a floating pill. */}
        <div
          className={`macbar__float${foreground?.fullscreen ? " is-hidden" : ""}`}
          ref={floatRef}
          onPointerEnter={syncIslandHint}
          onPointerMove={syncIslandHint}
        >

          <IslandMorph expanded={islandMorphExpanded}>

          <div className={`macbar__island-row${islandMorphExpanded ? " is-expanded" : ""}`} ref={islandRef}>

          {/* The mic lives inside the island and only shows when it opens up. */}
          {islandMorphExpanded ? (
            <VoiceAgentButton
              compact
              supported={voice.supported}
              listening={voice.listening}
              transcript={voice.transcript}
              error={voice.error}
              onToggle={voice.toggle}
              onClearError={voice.clearError}
            />
          ) : null}

          {badges.length > 0 ? (
            <div className="macbar__notif-orbs" aria-label="Unread notifications">
              {badges.map((badge) => (
                <button
                  key={badge.id}
                  type="button"
                  className="macbar__notif-orb"
                  title={badge.label}
                  aria-label={badge.label}
                  onClick={(e) => {
                    e.stopPropagation();
                    badge.onClick();
                  }}
                >
                  {badge.icon ? (
                    <img className="macbar__notif-orb-img" src={badge.icon} alt="" draggable={false} />
                  ) : (
                    <span className="macbar__notif-orb-icon" aria-hidden="true">{badge.glyph}</span>
                  )}
                  {badge.count > 1 ? (
                    <span className="macbar__notif-orb-count">{badge.count > 9 ? "9+" : badge.count}</span>
                  ) : null}
                </button>
              ))}
            </div>
          ) : null}

          {activeScene ? (

              <DynamicIslandHub

                scene={activeScene}

                mediaBusy={mediaBusy}

                expanded={hubExpanded}

                onMedia={onMedia}

                onDismissPreview={onDismissVideoPreview}

                onToggleControls={toggleControls}

                controlsOpen={controlsOpen}

              />

          ) : showIdle ? (

            <DynamicIslandIdle

              time={time}

              date={date}

              battery={battery}

              charging={Boolean(stats?.battery_charging)}

              connected={network ? network.connected : null}

              wifi={wifi}

              bars={bars}

              stats={stats}

              agentStatus={agentStatus}

              agentDetail={agentDetail}

              voiceListening={voice.listening}

              pinMode={behavior.pinMode}

              expanded={idleExpanded}

              controlsOpen={controlsOpen}

              onToggleControls={toggleControls}

              onToggleExpanded={() => {
                if (behavior.expandTrigger === "click") {
                  setClickExpanded((v) => !v);
                } else {
                  cyclePinMode();
                }
              }}

            />

          ) : null}

          </div>

          </IslandMorph>

        </div>
        </>
      ) : null}

    </header>

    </>

  );

}


