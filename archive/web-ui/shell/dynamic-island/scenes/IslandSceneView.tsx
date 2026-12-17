import { LiveSoundBars } from "@/shell/dock/LiveSoundBars";
import type { ActiveIslandScene } from "@/shell/dynamic-island/types/scenes";
import { AiScene } from "@/shell/dynamic-island/scenes/AiScene";
import { AlertScene } from "@/shell/dynamic-island/scenes/AlertScene";
import { DownloadScene } from "@/shell/dynamic-island/scenes/DownloadScene";
import { GamingScene } from "@/shell/dynamic-island/scenes/GamingScene";
import { HardwareScene } from "@/shell/dynamic-island/scenes/HardwareScene";
import { MediaScene } from "@/shell/dynamic-island/scenes/MediaScene";
import { NetworkScene } from "@/shell/dynamic-island/scenes/NetworkScene";
import { NotificationScene } from "@/shell/dynamic-island/scenes/NotificationScene";
import { PerformanceScene } from "@/shell/dynamic-island/scenes/PerformanceScene";
import { VideoScene } from "@/shell/dynamic-island/scenes/VideoScene";
import { SlidersIcon, SparkleIcon } from "@/shell/icons";

type Props = {
  scene: ActiveIslandScene;
  mediaBusy: boolean;
  expanded: boolean;
  onMedia: (action: string) => void;
  onDismissPreview?: () => void;
  onToggleControls: () => void;
  controlsOpen: boolean;
};

function IslandGear({
  visible,
  controlsOpen,
  onToggleControls,
  variant = "default",
}: {
  visible: boolean;
  controlsOpen: boolean;
  onToggleControls: () => void;
  variant?: "default" | "media";
}) {
  return (
    <button
      type="button"
      className={`di-hub__gear${variant === "media" ? " di-hub__gear--media" : ""}${controlsOpen ? " is-open" : ""}${visible ? " is-visible" : ""}`}
      title={controlsOpen ? "Close Control Center" : "Control Center"}
      aria-label={controlsOpen ? "Close Control Center" : "Control Center"}
      aria-expanded={controlsOpen}
      onClick={(e) => {
        e.stopPropagation();
        onToggleControls();
      }}
    >
      <SlidersIcon size={15} />
    </button>
  );
}

const EXPAND_ON_HOVER = new Set([
  "music",
  "video",
  "notification",
  "gaming",
  "performance",
  "download",
]);

export function IslandSceneView({
  scene,
  mediaBusy,
  expanded,
  onMedia,
  onDismissPreview,
  onToggleControls,
  controlsOpen,
}: Props) {
  const isMedia = scene.id === "music" || scene.id === "video";
  const gearVisible = isMedia ? expanded : EXPAND_ON_HOVER.has(scene.id) ? expanded : true;

  return (
    <div
      className={`di-hub di-hub--${scene.id}${expanded ? " di-hub--expanded" : ""}${scene.id === "video" && scene.isVideoPreview ? " di-hub--preview" : ""}`}
      data-scene={scene.id}
    >
      {scene.id === "voice" ? (
        <div className="di-hub__row" aria-live="polite">
          <LiveSoundBars active />
          <span className="di-hub__label">Listening</span>
          {scene.transcript ? <span className="di-hub__sub">“{scene.transcript}”</span> : null}
        </div>
      ) : null}

      {scene.id === "ai" ? <AiScene scene={scene} /> : null}
      {scene.id === "edit" ? (
        <div className="di-hub__row">
          <span className="di-hub__glyph"><SparkleIcon size={14} /></span>
          <span className="di-hub__label">Editing widgets</span>
        </div>
      ) : null}
      {scene.id === "agent" ? (
        <div className="di-hub__row">
          <span className="di-hub__dot" aria-hidden="true" />
          <span className="di-hub__label">{scene.detail ?? scene.status ?? "Agent active"}</span>
        </div>
      ) : null}
      {scene.id === "notification" ? <NotificationScene scene={scene} expanded={expanded} /> : null}
      {scene.id === "alert" ? <AlertScene scene={scene} /> : null}
      {scene.id === "network" ? <NetworkScene scene={scene} /> : null}
      {scene.id === "gaming" ? <GamingScene scene={scene} expanded={expanded} /> : null}
      {scene.id === "download" ? <DownloadScene scene={scene} expanded={expanded} /> : null}
      {scene.id === "hardware" ? <HardwareScene scene={scene} /> : null}
      {scene.id === "performance" ? <PerformanceScene scene={scene} expanded={expanded} /> : null}
      {scene.id === "music" ? (
        <MediaScene media={scene.media} mediaBusy={mediaBusy} expanded={expanded} onMedia={onMedia} />
      ) : null}
      {scene.id === "video" ? (
        <VideoScene
          media={scene.media}
          mediaBusy={mediaBusy}
          isVideoPreview={scene.isVideoPreview}
          liveArtworkFrame={scene.liveArtworkFrame}
          expanded={expanded}
          onMedia={onMedia}
          onDismissPreview={onDismissPreview}
        />
      ) : null}

      <IslandGear
        visible={gearVisible}
        controlsOpen={controlsOpen}
        onToggleControls={onToggleControls}
        variant={isMedia ? "media" : "default"}
      />
    </div>
  );
}
