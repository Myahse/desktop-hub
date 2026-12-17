import { mediaAppLabel } from "@/lib/mediaAppLabel";
import type { MediaSessionInfo } from "@/lib/types";
import { IslandLayer } from "@/shell/dynamic-island/components/IslandLayer";
import { MediaProgressBar } from "@/shell/dynamic-island/components/MediaProgressBar";
import { CloseIcon, NextIcon, PauseIcon, PlayIcon, PreviousIcon } from "@/shell/icons";

type Props = {
  media: MediaSessionInfo;
  mediaBusy: boolean;
  isVideoPreview?: boolean;
  liveArtworkFrame?: number;
  expanded: boolean;
  onMedia: (action: string) => void;
  onDismissPreview?: () => void;
};

function VideoThumb({
  media,
  preview,
  large = false,
  frame = 0,
}: {
  media: MediaSessionInfo;
  preview?: boolean;
  large?: boolean;
  frame?: number;
}) {
  if (media.artwork?.trim()) {
    return (
      <img
        key={`${media.title}:${frame}:${media.artwork.slice(-24)}`}
        className={`di-hub__thumb${large ? " di-hub__thumb--lg" : ""}${preview ? " di-hub__thumb--preview" : ""}${!preview ? " di-hub__thumb--live" : ""}`}
        src={media.artwork}
        alt=""
        draggable={false}
      />
    );
  }
  return (
    <span className={`di-hub__thumb di-hub__thumb--fallback${large ? " di-hub__thumb--lg" : ""}${preview ? " di-hub__thumb--preview" : ""}`} aria-hidden="true">
      <PlayIcon size={large ? 20 : 12} />
    </span>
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

export function VideoScene({
  media,
  mediaBusy,
  isVideoPreview = false,
  liveArtworkFrame = 0,
  expanded,
  onMedia,
  onDismissPreview,
}: Props) {
  const source = media.app ? mediaAppLabel(media.app) : null;

  return (
    <IslandLayer
      expanded={expanded}
      compact={
        <div className={`di-hub__row di-hub__row--media${isVideoPreview ? " di-hub__row--preview" : ""}`}>
          <VideoThumb media={media} preview={isVideoPreview} large={isVideoPreview} frame={liveArtworkFrame} />
          <div className="di-hub__copy">
            <span className="di-hub__title">{media.title}</span>
            {isVideoPreview ? <span className="di-hub__sub">Recently watched</span> : null}
          </div>
          {!isVideoPreview ? (
            <span
              className={`di-hub__live-dot${media.playing ? " is-live" : ""}`}
              title={media.playing ? "Playing" : "Paused"}
              aria-hidden="true"
            />
          ) : null}
        </div>
      }
      expandedContent={
        <div className="di-hub__media-stack">
          <div className="di-hub__row di-hub__row--media">
            <VideoThumb media={media} preview={isVideoPreview} large frame={liveArtworkFrame} />
            <div className="di-hub__copy">
              <span className="di-hub__title di-hub__title--hero">{media.title}</span>
              {source ? (
                <span className="di-hub__sub">{isVideoPreview ? "Recently watched" : source}</span>
              ) : null}
            </div>
          </div>
          {!isVideoPreview ? (
            <MediaProgressBar
              positionMs={media.positionMs}
              durationMs={media.durationMs}
              playing={media.playing}
            />
          ) : null}
          {isVideoPreview ? (
            <div className="di-hub__actions di-hub__actions--bar">
              <button type="button" className="di-hub__preview-dismiss" title="Dismiss preview" aria-label="Dismiss preview" onClick={(e) => { e.stopPropagation(); onDismissPreview?.(); }}>
                <CloseIcon size={14} />
              </button>
            </div>
          ) : (
            <MediaActions media={media} mediaBusy={mediaBusy} onMedia={onMedia} />
          )}
        </div>
      }
    />
  );
}
