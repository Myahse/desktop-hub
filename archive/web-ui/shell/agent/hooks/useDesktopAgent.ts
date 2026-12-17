import { useCallback, useEffect, useRef, useState } from "react";
import { api } from "@/lib/api";
import type { DesktopAgentContext, MediaSessionInfo } from "@/lib/types";
import { decideAgent, taskbarShouldShow } from "@/shell/agent/decide";
import type { AgentDirective } from "@/shell/agent/types";
import { mediaKind } from "@/shell/media/mediaKind";

const CONTEXT_MS = 4000;
const MEDIA_MS_IDLE = 6000;
const MEDIA_MS_ISLAND = 1800;
const MEDIA_MS_ACTIVE = 1200;
const MEDIA_MS_PREVIEW = 2500;
const ARTWORK_REFRESH_MS = 2200;
const ARTWORK_REFRESH_LIVE_MS = 750;
const IDLE_HIDE_MS = 12000;
const VIDEO_PREVIEW_MS = 45000;

type Options = {
  edit: boolean;
  gallery: boolean;
  panelOpen: boolean;
  enabled?: boolean;
  islandMode?: boolean;
};

function sessionKey(media: MediaSessionInfo | null) {
  if (!media) return "";
  return `${media.app ?? ""}|${media.title}|${media.artist ?? ""}`;
}

function mergeArtwork(next: MediaSessionInfo, prev: MediaSessionInfo | null) {
  if (next.artwork?.trim()) return next;
  if (prev && sessionKey(prev) === sessionKey(next) && prev.artwork?.trim()) {
    return { ...next, artwork: prev.artwork };
  }
  return next;
}

export function useDesktopAgent({
  edit,
  gallery,
  panelOpen,
  enabled = true,
  islandMode = false,
}: Options) {
  const [context, setContext] = useState<DesktopAgentContext | null>(null);
  const [media, setMedia] = useState<MediaSessionInfo | null>(null);
  const [videoPreview, setVideoPreview] = useState<MediaSessionInfo | null>(null);
  const [liveArtworkFrame, setLiveArtworkFrame] = useState(0);
  const [dismissedKey, setDismissedKey] = useState<string | null>(null);
  const [mediaBusy, setMediaBusy] = useState(false);
  const [previewOpen, setPreviewOpen] = useState(false);
  const [dockActive, setDockActive] = useState(false);
  const [pointerNearBottom, setPointerNearBottom] = useState(false);
  const [pointerNearTop, setPointerNearTop] = useState(false);
  const [idleMs, setIdleMs] = useState(0);
  const lastMediaKey = useRef("");
  const lastPlaying = useRef(false);
  const lastVideoSnap = useRef<MediaSessionInfo | null>(null);
  const mediaRef = useRef<MediaSessionInfo | null>(null);
  const previewArtworkBusy = useRef(false);
  const lastArtworkAt = useRef(0);
  const lastArtworkKey = useRef("");
  const mediaStateRef = useRef<MediaSessionInfo | null>(null);
  const videoPreviewRef = useRef<MediaSessionInfo | null>(null);
  const lastMoveAt = useRef(Date.now());

  mediaStateRef.current = media;
  videoPreviewRef.current = videoPreview;

  const refreshVideoArtwork = useCallback(
    async (snap: MediaSessionInfo, opts?: { force?: boolean; sessionChanged?: boolean }) => {
      const key = sessionKey(snap);
      const now = Date.now();
      const artworkStale = now - lastArtworkAt.current >= ARTWORK_REFRESH_MS;
      const keyChanged = key !== lastArtworkKey.current;
      const shouldCapture =
        opts?.force || opts?.sessionChanged || keyChanged || !snap.artwork?.trim() || artworkStale;

      if (!shouldCapture) {
        return mergeArtwork(snap, lastVideoSnap.current ?? mediaRef.current);
      }

      if (previewArtworkBusy.current) {
        return mergeArtwork(snap, lastVideoSnap.current ?? mediaRef.current);
      }

      previewArtworkBusy.current = true;
      try {
        let artwork = snap.artwork?.trim() ? snap.artwork : null;
        if (keyChanged || opts?.sessionChanged || artworkStale || opts?.force || !artwork) {
          const captured = await api.captureVideoPreviewArtwork(snap.title, snap.app ?? undefined);
          if (captured?.trim()) artwork = captured;
        }
        lastArtworkAt.current = Date.now();
        lastArtworkKey.current = key;
        if (artwork?.trim()) {
          setLiveArtworkFrame((frame) => frame + 1);
          return { ...snap, artwork };
        }
        return snap;
      } catch {
        return snap;
      } finally {
        previewArtworkBusy.current = false;
      }
    },
    [],
  );

  const applyVideoState = useCallback((snap: MediaSessionInfo, mode: "live" | "preview") => {
    lastVideoSnap.current = snap;
    if (mode === "live") {
      setVideoPreview(null);
      mediaRef.current = snap;
      setMedia(snap);
      return;
    }
    setVideoPreview({ ...snap, playing: false });
    setMedia(null);
    mediaRef.current = null;
  }, []);

  const activateVideoPreview = useCallback(
    async (snap: MediaSessionInfo) => {
      const enriched = await refreshVideoArtwork(snap, { force: true });
      applyVideoState(enriched, "preview");
    },
    [applyVideoState, refreshVideoArtwork],
  );

  const refreshContext = useCallback(async () => {
    if (!enabled) return;
    try {
      setContext(await api.getDesktopAgentContext());
    } catch {
      setContext(null);
    }
  }, [enabled]);

  const refreshMedia = useCallback(async () => {
    if (!enabled) return;
    try {
      const snap = await api.getMediaSession();
      const prevKey = lastMediaKey.current;
      const prevPlaying = lastPlaying.current;

      if (!snap?.title.trim()) {
        if (lastVideoSnap.current) {
          void activateVideoPreview(lastVideoSnap.current);
          lastVideoSnap.current = null;
        } else {
          setVideoPreview(null);
        }
        mediaRef.current = null;
        setMedia(null);
        lastMediaKey.current = "";
        lastPlaying.current = false;
        setDismissedKey(null);
        return;
      }

      let merged = mergeArtwork(snap, lastVideoSnap.current ?? mediaRef.current);
      const key = sessionKey(merged);
      const kind = mediaKind(merged);
      const sessionChanged = key !== prevKey;
      const playbackStarted = merged.playing && !prevPlaying;
      const playbackStopped = !merged.playing && prevPlaying;
      const resumedAfterIdle = prevKey === "" && key.length > 0;

      if (sessionChanged || playbackStarted || resumedAfterIdle) {
        setDismissedKey(null);
      }

      if (kind === "video") {
        merged = await refreshVideoArtwork(merged, { sessionChanged, force: sessionChanged });

        if (merged.playing) {
          applyVideoState(merged, "live");
        } else if (playbackStopped) {
          void activateVideoPreview(merged);
        } else {
          applyVideoState(merged, "live");
        }
      } else {
        if (lastVideoSnap.current && (playbackStarted || sessionChanged || prevPlaying)) {
          void activateVideoPreview(lastVideoSnap.current);
          lastVideoSnap.current = null;
        }
        mediaRef.current = merged;
        setMedia(merged);
      }

      lastMediaKey.current = key;
      lastPlaying.current = merged.playing;
    } catch {
      if (lastVideoSnap.current) {
        void activateVideoPreview(lastVideoSnap.current);
        lastVideoSnap.current = null;
      } else {
        setVideoPreview(null);
      }
      mediaRef.current = null;
      setMedia(null);
      lastMediaKey.current = "";
      lastPlaying.current = false;
      setDismissedKey(null);
    }
  }, [enabled, activateVideoPreview, applyVideoState, refreshVideoArtwork]);

  useEffect(() => {
    if (!videoPreview) return;
    const timer = window.setTimeout(() => setVideoPreview(null), VIDEO_PREVIEW_MS);
    return () => window.clearTimeout(timer);
  }, [videoPreview]);

  useEffect(() => {
    if (!enabled) {
      setContext(null);
      setMedia(null);
      setVideoPreview(null);
      return;
    }
    let alive = true;
    const runContext = async () => {
      if (!alive) return;
      await refreshContext();
    };
    void runContext();
    const contextTimer = window.setInterval(() => void runContext(), CONTEXT_MS);
    return () => {
      alive = false;
      window.clearInterval(contextTimer);
    };
  }, [enabled, refreshContext]);

  useEffect(() => {
    if (!enabled) return;
    const liveVideo = media && mediaKind(media) === "video" && media.playing;
    const interval = videoPreview
      ? MEDIA_MS_PREVIEW
      : liveVideo
        ? pointerNearTop
          ? 700
          : MEDIA_MS_ACTIVE
        : media?.playing
          ? MEDIA_MS_ACTIVE
          : pointerNearTop && islandMode
            ? MEDIA_MS_ACTIVE
            : islandMode
              ? MEDIA_MS_ISLAND
              : MEDIA_MS_IDLE;
    void refreshMedia();
    const mediaTimer = window.setInterval(() => void refreshMedia(), interval);
    return () => window.clearInterval(mediaTimer);
  }, [enabled, islandMode, media?.playing, pointerNearTop, videoPreview, refreshMedia]);

  useEffect(() => {
    if (!enabled) return;

    let alive = true;
    const tick = async () => {
      if (!alive) return;
      const live = mediaStateRef.current;
      const preview = videoPreviewRef.current;
      const snap =
        live && mediaKind(live) === "video"
          ? live
          : preview
            ? preview
            : null;
      if (!snap) return;

      const enriched = await refreshVideoArtwork(snap, { force: true });
      if (!alive) return;

      const liveNow = mediaStateRef.current;
      const previewNow = videoPreviewRef.current;
      if (liveNow && mediaKind(liveNow) === "video" && liveNow.playing) {
        applyVideoState(enriched, "live");
      } else if (previewNow) {
        applyVideoState(enriched, "preview");
      }
    };

    const liveVideo = media && mediaKind(media) === "video" && media.playing;
    const hasVideo = liveVideo || Boolean(videoPreview);
    if (!hasVideo) return;

    void tick();
    const interval = liveVideo ? ARTWORK_REFRESH_LIVE_MS : ARTWORK_REFRESH_MS;
    const timer = window.setInterval(() => void tick(), interval);
    return () => {
      alive = false;
      window.clearInterval(timer);
    };
  }, [
    enabled,
    media?.title,
    media?.playing,
    videoPreview?.title,
    refreshVideoArtwork,
    applyVideoState,
  ]);

  useEffect(() => {
    if (!enabled) return;
    const edges = { bottom: false, top: false };
    const onMove = (event: MouseEvent) => {
      lastMoveAt.current = Date.now();
      const nearBottom = event.clientY >= window.innerHeight - 12;
      const nearTop = event.clientY <= 28;
      if (nearBottom !== edges.bottom) {
        edges.bottom = nearBottom;
        setPointerNearBottom(nearBottom);
      }
      if (nearTop !== edges.top) {
        edges.top = nearTop;
        setPointerNearTop(nearTop);
      }
    };
    window.addEventListener("mousemove", onMove, { passive: true });
    return () => window.removeEventListener("mousemove", onMove);
  }, [enabled]);

  useEffect(() => {
    if (!enabled) return;
    const timer = window.setInterval(() => {
      setIdleMs(Date.now() - lastMoveAt.current);
    }, 500);
    return () => window.clearInterval(timer);
  }, [enabled]);

  const islandMedia = videoPreview ?? media;
  const isVideoPreview = Boolean(videoPreview);

  const directive: AgentDirective = decideAgent({
    edit,
    gallery,
    panelOpen,
    previewOpen,
    dockActive,
    context,
    media: islandMedia,
    idleMs,
    pointerNearBottom: pointerNearBottom || (context?.cursorNearBottom ?? false),
    pointerNearTop: pointerNearTop || (context?.cursorNearTop ?? false),
  });

  const nowPlayingVisible =
    enabled &&
    media != null &&
    media.title.trim().length > 0 &&
    sessionKey(media) !== dismissedKey;

  const taskbarVisible = taskbarShouldShow(
    directive.taskbar,
    pointerNearBottom ||
      dockActive ||
      previewOpen ||
      (media?.playing ?? false) ||
      Boolean(videoPreview) ||
      idleMs < IDLE_HIDE_MS,
  );

  const dismissNowPlaying = useCallback(() => {
    setDismissedKey(sessionKey(media));
  }, [media]);

  const dismissVideoPreview = useCallback(() => {
    setVideoPreview(null);
    lastVideoSnap.current = null;
    lastArtworkKey.current = "";
  }, []);

  const runMedia = useCallback(
    async (action: string) => {
      setMediaBusy(true);
      try {
        await api.mediaTransport(action);
        await refreshMedia();
      } finally {
        setMediaBusy(false);
      }
    },
    [refreshMedia],
  );

  return {
    directive,
    context,
    media,
    islandMedia,
    isVideoPreview,
    liveArtworkFrame,
    videoPreview,
    nowPlayingVisible,
    nowPlayingBusy: mediaBusy,
    taskbarVisible,
    dismissNowPlaying,
    dismissVideoPreview,
    runMedia,
    reportPreviewOpen: setPreviewOpen,
    reportDockActive: setDockActive,
    refreshMedia,
    pointerNearTop: pointerNearTop || (context?.cursorNearTop ?? false),
    idleMs,
  };
}
