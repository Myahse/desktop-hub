import { mediaAppLabel } from "@/lib/mediaAppLabel";
import type { MediaSessionInfo } from "@/lib/types";
import { LiveSoundBars } from "@/shell/dock/LiveSoundBars";
import { IslandLayer } from "@/shell/dynamic-island/components/IslandLayer";
import { MediaProgressBar } from "@/shell/dynamic-island/components/MediaProgressBar";
import { useIslandMediaControls } from "@/shell/dynamic-island/hooks/useIslandMediaControls";
import {
  MusicIcon,
  MuteIcon,
  NextIcon,
  PauseIcon,
  PlayIcon,
  PreviousIcon,
  VolumeIcon,
} from "@/shell/icons";

type Props = {
  media: MediaSessionInfo;
  mediaBusy: boolean;
  expanded: boolean;
  onMedia: (action: string) => void;
};

function Artwork({ media, large = false }: { media: MediaSessionInfo; large?: boolean }) {
  if (!media.artwork?.trim()) {
    return (
      <span className={`di-hub__thumb di-hub__thumb--fallback${large ? " di-hub__thumb--lg" : ""}`} aria-hidden="true">
        <MusicIcon size={large ? 22 : 14} />
      </span>
    );
  }
  return (
    <img
      className={`di-hub__thumb${large ? " di-hub__thumb--lg" : ""}`}
      src={media.artwork}
      alt=""
      draggable={false}
    />
  );
}

function MediaActions({
  media,
  mediaBusy,
  onMedia,
}: {
  media: MediaSessionInfo;
  mediaBusy: boolean;
  onMedia: (action: string) => void;
}) {
  return (
    <div className="di-hub__actions di-hub__actions--bar">
      <button type="button" disabled={mediaBusy} title="Previous" aria-label="Previous" onClick={(e) => { e.stopPropagation(); onMedia("previous"); }}>
        <PreviousIcon size={20} />
      </button>
      <button
        type="button"
        className="di-hub__play"
        disabled={mediaBusy}
        title={media.playing ? "Pause" : "Play"}
        aria-label={media.playing ? "Pause" : "Play"}
        onClick={(e) => { e.stopPropagation(); onMedia("toggle"); }}
      >
        {media.playing ? <PauseIcon size={24} /> : <PlayIcon size={24} />}
      </button>
      <button type="button" disabled={mediaBusy} title="Next" aria-label="Next" onClick={(e) => { e.stopPropagation(); onMedia("next"); }}>
        <NextIcon size={20} />
      </button>
    </div>
  );
}

function VolumeStrip({
  volume,
  muted,
  onVolume,
  onMute,
}: {
  volume: number;
  muted: boolean;
  onVolume: (v: number) => void;
  onMute: () => void;
}) {
  const pct = Math.round(volume * 100);
  return (
    <div className="di-media-volume">
      <button
        type="button"
        className="di-media-volume__mute"
        title={muted ? "Unmute" : "Mute"}
        aria-label={muted ? "Unmute" : "Mute"}
        onClick={(e) => { e.stopPropagation(); onMute(); }}
      >
        {muted ? <MuteIcon size={16} /> : <VolumeIcon size={16} />}
      </button>
      <input
        type="range"
        className="di-media-volume__slider"
        min={0}
        max={100}
        value={muted ? 0 : pct}
        aria-label="Volume"
        style={{ ["--fill" as string]: `${muted ? 0 : pct}%` }}
        onClick={(e) => e.stopPropagation()}
        onChange={(e) => onVolume(Number(e.target.value) / 100)}
      />
    </div>
  );
}

/** Compact: artwork leading, title, live bars trailing. Expanded: the full player. */
export function MediaScene({ media, mediaBusy, expanded, onMedia }: Props) {
  const source = media.app ? mediaAppLabel(media.app) : null;
  const { controls, setVolume, toggleMute } = useIslandMediaControls(expanded);

  return (
    <IslandLayer
      expanded={expanded}
      compact={
        <div className="di-hub__row di-hub__row--media">
          <Artwork media={media} />
          <span className="di-hub__title">{media.title}</span>
          <LiveSoundBars active={media.playing} />
        </div>
      }
      expandedContent={
        <div className="di-hub__media-stack">
          <div className="di-hub__row di-hub__row--media di-hub__row--media-expanded">
            <Artwork media={media} large />
            <div className="di-hub__copy">
              <span className="di-hub__title di-hub__title--hero">{media.title}</span>
              {media.artist || source ? (
                <span className="di-hub__sub">{media.artist ?? source}</span>
              ) : null}
            </div>
            <LiveSoundBars active={media.playing} />
          </div>
          <MediaProgressBar
            positionMs={media.positionMs}
            durationMs={media.durationMs}
            playing={media.playing}
          />
          <MediaActions media={media} mediaBusy={mediaBusy} onMedia={onMedia} />
          {controls ? (
            <VolumeStrip
              volume={controls.volume}
              muted={controls.muted}
              onVolume={(v) => void setVolume(v)}
              onMute={() => void toggleMute()}
            />
          ) : null}
        </div>
      }
    />
  );
}
