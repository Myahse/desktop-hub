import { useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type PointerEvent as ReactPointerEvent } from "react";
import { createPortal } from "react-dom";
import { api } from "@/lib/api";
import type { LyricLine, MediaSessionInfo } from "@/lib/types";
import { LiveSoundBars } from "@/shell/dock/LiveSoundBars";
import type { TileToggle } from "@/shell/dock/bar/BarTile";
import { setShellCapture } from "@/shell/lib/shellCapture";
import { useLiveMediaPosition } from "@/shell/dynamic-island/hooks/useLiveMediaPosition";
import { CloseIcon, DetachIcon, MusicIcon, NextIcon, PauseIcon, PlayIcon, PreviousIcon } from "@/shell/icons";

type Transport = (action: "previous" | "toggle" | "next") => void;

/** Upward drag that tears the player off the bar. */
const TEAR_PX = 50;
const DRAG_START_PX = 6;
const MINI_W = 400;
const MINI_H = 66;
/** The tear-off preview that follows the pointer (its size is in bar.css). */
const GHOST_W = 330;
const GHOST_H = 60;
/** Dropping the mini player this close to the bar puts it back. */
const DOCK_SNAP_PX = 80;
const MINI_POS_KEY = "bar-mini-pos";

function clock(ms: number | null | undefined) {
  if (ms == null || !Number.isFinite(ms) || ms < 0) return "0:00";
  const total = Math.floor(ms / 1000);
  const m = Math.floor(total / 60);
  const s = String(total % 60).padStart(2, "0");
  return m >= 60 ? `${Math.floor(m / 60)}:${String(m % 60).padStart(2, "0")}:${s}` : `${m}:${s}`;
}

/** "03:18", as the floating player in the reference video writes times. */
function clockFull(ms: number | null | undefined) {
  const short = clock(ms);
  return /^\d:\d\d$/.test(short) ? `0${short}` : short;
}

function useProgress(media: MediaSessionInfo | null) {
  const live = useLiveMediaPosition({
    positionMs: media?.positionMs,
    durationMs: media?.durationMs,
    playing: media?.playing ?? false,
  });
  const duration = live.durationMs ?? 0;
  const pct = duration > 0 ? Math.min(1, Math.max(0, live.positionMs / duration)) : 0;
  return { position: live.positionMs, duration, pct };
}

function TransportButtons({
  media,
  busy,
  onMedia,
  sizes,
}: {
  media: MediaSessionInfo;
  busy: boolean;
  onMedia: Transport;
  sizes: [number, number];
}) {
  return (
    <>
      <button type="button" className="bar-transport__btn" disabled={busy} aria-label="Previous" onClick={() => onMedia("previous")}>
        <PreviousIcon size={sizes[0]} />
      </button>
      <button
        type="button"
        className="bar-transport__btn bar-transport__btn--play"
        disabled={busy}
        aria-label={media.playing ? "Pause" : "Play"}
        onClick={() => onMedia("toggle")}
      >
        {media.playing ? <PauseIcon size={sizes[1]} /> : <PlayIcon size={sizes[1]} />}
      </button>
      <button type="button" className="bar-transport__btn" disabled={busy} aria-label="Next" onClick={() => onMedia("next")}>
        <NextIcon size={sizes[0]} />
      </button>
    </>
  );
}

type TileProps = {
  media: MediaSessionInfo | null;
  busy: boolean;
  onMedia: Transport;
  open: boolean;
  onToggle: TileToggle;
  onDetach: (x: number, y: number) => void;
  /** Scrolling the chip changes the player app's own volume. */
  onWheel?: (deltaY: number) => void;
  /** Shown briefly over the chip, e.g. "Spotify 30%". */
  badge?: string | null;
};

/** The music tile: the cover fills it while something plays; drag it up to tear it off. */
export function MusicTile({ media, busy, onMedia, open, onToggle, onDetach, onWheel, badge }: TileProps) {
  const tileRef = useRef<HTMLDivElement>(null);
  const dragged = useRef(false);
  const [ghost, setGhost] = useState<{ x: number; y: number; armed: boolean } | null>(null);
  const { pct } = useProgress(media);
  const cover = media?.artwork?.trim() || null;
  const title = media?.title?.trim() || "No media";
  const subtitle = media ? media.artist?.trim() || media.app?.trim() || "" : "Play some music";

  const onPointerDown = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (e.button !== 0 || !media) return;
    if ((e.target as HTMLElement).closest(".bar-transport__btn")) return;
    const startX = e.clientX;
    const startY = e.clientY;
    dragged.current = false;
    let tearing = false;

    const move = (ev: PointerEvent) => {
      const dy = ev.clientY - startY;
      if (!tearing) {
        if (Math.abs(dy) < DRAG_START_PX || Math.abs(ev.clientX - startX) > Math.abs(dy) * 1.5) return;
        tearing = true;
        dragged.current = true;
        // The pointer leaves the bar's clickable zone while dragging: hold every click.
        setShellCapture("music-tear", true);
      }
      setGhost({ x: ev.clientX, y: ev.clientY, armed: startY - ev.clientY > TEAR_PX });
    };
    const up = (ev: PointerEvent) => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      setGhost(null);
      if (!tearing) return;
      setShellCapture("music-tear", false);
      if (startY - ev.clientY > TEAR_PX) onDetach(ev.clientX, ev.clientY);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  return (
    <>
      <div
        ref={tileRef}
        className={`bar-tile bar-tile--music${cover ? " has-cover" : ""}${open ? " is-open" : ""}${ghost ? " is-tearing" : ""}`}
        data-bar-tile="music"
        onPointerDown={onPointerDown}
        onWheel={(e) => onWheel?.(e.deltaY)}
      >
        {cover ? <img key={cover} className="bar-music__cover" src={cover} alt="" draggable={false} /> : null}
        <button
          type="button"
          className="bar-music__body"
          aria-label={media ? `${title}, open player` : "Music"}
          aria-haspopup="dialog"
          aria-expanded={open}
          onClick={() => {
            if (dragged.current) {
              dragged.current = false;
              return;
            }
            if (tileRef.current) onToggle("music", tileRef.current);
          }}
        >
          {cover ? null : (
            <span className="bar-music__art">
              <MusicIcon size={15} />
            </span>
          )}
          <span className="bar-tile__text">
            <span className="bar-tile__title">{title}</span>
            {subtitle ? <span className="bar-tile__sub">{subtitle}</span> : null}
          </span>
        </button>
        {media ? (
          <span className="bar-transport bar-transport--tile">
            <TransportButtons media={media} busy={busy} onMedia={onMedia} sizes={[12, 13]} />
          </span>
        ) : null}
        {badge ? (
          <span key={badge} className="bar-music__badge" role="status">
            {badge}
          </span>
        ) : null}
        {media && media.durationMs ? (
          <span className="bar-music__seek" aria-hidden="true">
            <i style={{ transform: `scaleX(${pct})` }} />
          </span>
        ) : null}
      </div>
      {ghost
        ? createPortal(
            <div
              className={`bar-music-ghost${ghost.armed ? " is-armed" : ""}`}
              style={{ left: ghost.x - GHOST_W / 2, top: ghost.y - GHOST_H / 2 }}
              aria-hidden="true"
            >
              {cover ? <img src={cover} alt="" /> : <MusicIcon size={18} />}
              <span>{ghost.armed ? "Release to detach" : title}</span>
            </div>,
            document.body,
          )
        : null}
    </>
  );
}

type FlyoutProps = {
  media: MediaSessionInfo | null;
  busy: boolean;
  onMedia: Transport;
  tint: string | null;
  onDetach: () => void;
};

/** The player the music tile opens. */
export function MusicFlyout({ media, busy, onMedia, tint, onDetach }: FlyoutProps) {
  const { position, duration, pct } = useProgress(media);
  if (!media) {
    return (
      <div className="bar-player bar-player--empty">
        <span className="bar-player__placeholder">
          <MusicIcon size={28} />
        </span>
        <p className="bar-player__title">Nothing playing</p>
        <p className="bar-player__artist">Start music in any app and it shows up here.</p>
      </div>
    );
  }
  const cover = media.artwork?.trim() || null;
  return (
    <div className="bar-player" style={tint ? ({ "--tint": tint } as CSSProperties) : undefined}>
      <div className="bar-player__art">
        {cover ? (
          <img key={cover} src={cover} alt="" draggable={false} />
        ) : (
          <span className="bar-player__placeholder">
            <MusicIcon size={34} />
          </span>
        )}
      </div>
      <div className="bar-player__meta">
        <p className="bar-player__title">{media.title}</p>
        <p className="bar-player__artist">{[media.artist, media.app].filter(Boolean).join(" · ")}</p>
      </div>
      {duration > 0 ? (
        <div className="bar-player__progress">
          <span>{clock(position)}</span>
          <span className="bar-player__track">
            <i style={{ transform: `scaleX(${pct})` }} />
          </span>
          <span>{clock(duration)}</span>
        </div>
      ) : null}
      <div className="bar-transport bar-transport--flyout">
        <TransportButtons media={media} busy={busy} onMedia={onMedia} sizes={[16, 20]} />
      </div>
      <div className="bar-player__foot">
        <LiveSoundBars active={media.playing} />
        <button type="button" className="bar-chip-btn" onClick={onDetach}>
          <DetachIcon size={13} />
          Detach
        </button>
      </div>
    </div>
  );
}

/** Time-synced lyrics for what is playing, while `enabled`. */
export function useLyrics(media: MediaSessionInfo | null, enabled: boolean) {
  const [lines, setLines] = useState<LyricLine[]>([]);
  const title = media?.title?.trim() ?? "";
  const artist = media?.artist?.trim() ?? "";
  const duration = media?.durationMs ?? null;
  useEffect(() => {
    setLines([]);
    if (!enabled || !title) return;
    let alive = true;
    void api
      .getLyrics(title, artist, duration)
      .then((found) => {
        if (alive) setLines(found?.lines.filter((l) => l.text.trim()) ?? []);
      })
      .catch(() => undefined);
    return () => {
      alive = false;
    };
    // The duration settles a moment after a track starts; the title is the track.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [enabled, title, artist]);
  return lines;
}

/** Index of the line being sung at `positionMs`, or -1 before the first. */
function lineAt(lines: LyricLine[], positionMs: number) {
  let lo = 0;
  let hi = lines.length - 1;
  let found = -1;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    if (lines[mid].atMs <= positionMs + 250) {
      found = mid;
      lo = mid + 1;
    } else {
      hi = mid - 1;
    }
  }
  return found;
}

type MiniProps = {
  media: MediaSessionInfo | null;
  busy: boolean;
  onMedia: Transport;
  tint: string | null;
  themeStyle: CSSProperties;
  /** Where it was torn off; null to use the last saved place. */
  at: { x: number; y: number } | null;
  bar: HTMLElement | null;
  lyrics: LyricLine[];
  onDock: () => void;
};

function savedPosition(): { left: number; top: number } | null {
  try {
    const raw = localStorage.getItem(MINI_POS_KEY);
    if (!raw) return null;
    const pos = JSON.parse(raw) as { left: number; top: number };
    return Number.isFinite(pos.left) && Number.isFinite(pos.top) ? pos : null;
  } catch {
    return null;
  }
}

function clampPos(left: number, top: number, w = MINI_W, h = MINI_H) {
  return {
    left: Math.min(Math.max(8, left), window.innerWidth - w - 8),
    top: Math.min(Math.max(8, top), window.innerHeight - h - 8),
  };
}

/** Clamps to the screen and, if the player would sit on the bar, lifts it above. */
function fitAboveBar(left: number, top: number, w: number, h: number, bar: HTMLElement | null) {
  const pos = clampPos(left, top, w, h);
  if (!bar) return pos;
  const b = bar.getBoundingClientRect();
  const overlaps =
    pos.left < b.right + 8 && pos.left + w > b.left - 8 && pos.top < b.bottom + 8 && pos.top + h > b.top - 8;
  if (overlaps) pos.top = Math.max(8, b.top - h - 14);
  return pos;
}

function nearBar(rect: DOMRect, bar: HTMLElement | null) {
  if (!bar) return false;
  const b = bar.getBoundingClientRect();
  const dx = Math.max(b.left - rect.right, 0, rect.left - b.right);
  const dy = Math.max(b.top - rect.bottom, 0, rect.top - b.bottom);
  return Math.hypot(dx, dy) < DOCK_SNAP_PX;
}

/**
 * The torn-off player: a pill that floats anywhere until it is put back. It sings
 * along when lyrics are found, and a click opens it into a larger card.
 */
export function MiniPlayer({ media, busy, onMedia, tint, themeStyle, at, bar, lyrics, onDock }: MiniProps) {
  const ref = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState(() => {
    if (at) return fitAboveBar(at.x - MINI_W / 2, at.y - MINI_H / 2, MINI_W, MINI_H, bar);
    const saved = savedPosition();
    if (saved) return fitAboveBar(saved.left, saved.top, MINI_W, MINI_H, bar);
    // First time: just above the right end of the bar, where the music chip is.
    const b = bar?.getBoundingClientRect();
    return fitAboveBar((b?.right ?? window.innerWidth) - MINI_W, (b?.top ?? window.innerHeight) - MINI_H - 14, MINI_W, MINI_H, bar);
  });
  const [dragging, setDragging] = useState(false);
  const [near, setNear] = useState(false);
  const [expanded, setExpanded] = useState(false);
  const { position, duration, pct } = useProgress(media);
  const index = useMemo(() => lineAt(lyrics, position), [lyrics, position]);
  const line = index >= 0 ? lyrics[index].text : lyrics.length ? "♪" : null;
  const next = index + 1 < lyrics.length ? lyrics[index + 1].text : null;

  // The shell is click-through except where it says it has something: report the
  // player's box whenever it moves or changes size.
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const report = () => {
      const r = el.getBoundingClientRect();
      void api.setShellNowPlayingHint(Math.round(r.left), Math.round(r.top), Math.round(r.right), Math.round(r.bottom));
    };
    report();
    const observer = new ResizeObserver(report);
    observer.observe(el);
    // Say it again now and then: the entry animation changes the box without a
    // resize, and a report can cross the clear sent by a remount in flight.
    const again = window.setInterval(report, 1000);
    return () => {
      observer.disconnect();
      window.clearInterval(again);
    };
  }, [pos]);

  // Keep a grown card on screen and off the bar: near the bottom it grows upward.
  const lastHeight = useRef(MINI_H);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const h = el.offsetHeight;
    const grew = h - lastHeight.current;
    lastHeight.current = h;
    const b = bar?.getBoundingClientRect();
    const growUp = b ? pos.top + h / 2 > b.top - 200 : false;
    const next = fitAboveBar(pos.left, growUp ? pos.top - grew : pos.top, el.offsetWidth, h, bar);
    if (next.left !== pos.left || next.top !== pos.top) setPos(next);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [expanded, line != null]);

  useEffect(() => {
    return () => {
      void api.setShellNowPlayingHint(0, 0, 0, 0);
      setShellCapture("mini-drag", false);
    };
  }, []);

  useEffect(() => {
    try {
      localStorage.setItem(MINI_POS_KEY, JSON.stringify(pos));
    } catch {
      /* position is a nicety */
    }
  }, [pos]);

  const onPointerDown = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (e.button !== 0 || (e.target as HTMLElement).closest("button")) return;
    const el = ref.current;
    const startX = e.clientX;
    const startY = e.clientY;
    const offX = e.clientX - pos.left;
    const offY = e.clientY - pos.top;
    let moved = false;
    setShellCapture("mini-drag", true);
    const move = (ev: PointerEvent) => {
      if (!moved && Math.hypot(ev.clientX - startX, ev.clientY - startY) < 4) return;
      if (!moved) {
        moved = true;
        setDragging(true);
      }
      const nextPos = clampPos(ev.clientX - offX, ev.clientY - offY, el?.offsetWidth, el?.offsetHeight);
      setPos(nextPos);
      if (el) setNear(nearBar(new DOMRect(nextPos.left, nextPos.top, el.offsetWidth, el.offsetHeight), bar));
    };
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      setDragging(false);
      setShellCapture("mini-drag", false);
      setNear(false);
      if (!moved) {
        // A click, not a drag: open or close the card.
        setExpanded((x) => !x);
        return;
      }
      if (el && nearBar(el.getBoundingClientRect(), bar)) onDock();
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  const cover = media?.artwork?.trim() || null;
  const style = {
    ...themeStyle,
    left: pos.left,
    top: pos.top,
    ...(tint ? { "--tint": tint } : {}),
  } as CSSProperties;

  return createPortal(
    <div
      ref={ref}
      className={`bar-mini${expanded ? " is-expanded" : ""}${line ? " has-lyrics" : ""}${media?.playing ? " is-playing" : ""}${dragging ? " is-dragging" : ""}${near ? " is-near" : ""}`}
      style={style}
      onPointerDown={onPointerDown}
      onDoubleClick={(e) => {
        if (!(e.target as HTMLElement).closest("button")) onDock();
      }}
      role="group"
      aria-label="Mini player"
    >
      {cover ? <img className="bar-mini__blur" src={cover} alt="" draggable={false} /> : null}
      <div className="bar-mini__main">
        <span className="bar-mini__art">
          {cover ? <img key={cover} src={cover} alt="" draggable={false} /> : <MusicIcon size={18} />}
        </span>
        <span className="bar-mini__text">
          <span className="bar-mini__title">{media?.title?.trim() || "Nothing playing"}</span>
          <span className="bar-mini__artist">{media?.artist?.trim() || media?.app?.trim() || ""}</span>
        </span>
        {media && !expanded ? (
          <span className="bar-transport bar-transport--mini">
            <TransportButtons media={media} busy={busy} onMedia={onMedia} sizes={[16, 22]} />
          </span>
        ) : null}
      </div>
      {expanded && media ? (
        <>
          {duration > 0 ? (
            <div className="bar-mini__progress">
              <span className="bar-mini__track">
                <i style={{ transform: `scaleX(${pct})` }} />
              </span>
              <span className="bar-mini__times">
                <span>{clockFull(position)}</span>
                <span>{clockFull(duration)}</span>
              </span>
            </div>
          ) : null}
          <span className="bar-transport bar-transport--card">
            <TransportButtons media={media} busy={busy} onMedia={onMedia} sizes={[22, 30]} />
          </span>
        </>
      ) : null}
      {line ? (
        <div className="bar-mini__lyrics" aria-live="polite">
          <p key={`${index}-now`} className="bar-mini__line">
            {line}
          </p>
          {expanded && next ? (
            <p key={`${index}-next`} className="bar-mini__line is-next">
              {next}
            </p>
          ) : null}
        </div>
      ) : null}
      <button
        type="button"
        className="bar-mini__expand"
        aria-label={expanded ? "Make the player small" : "Open the player"}
        onClick={() => setExpanded((x) => !x)}
      >
        <DetachIcon size={11} />
      </button>
      <button type="button" className="bar-mini__close" aria-label="Put the player back on the bar" onClick={onDock}>
        <CloseIcon size={10} />
      </button>
    </div>,
    document.body,
  );
}
