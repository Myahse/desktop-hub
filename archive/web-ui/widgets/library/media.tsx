/** Media widgets: now playing (five looks), lyrics, a visualizer, volume, transport
 *  controls, recently played, album art, a progress ring, a photo frame and a slideshow.
 *  One shared poller per data source (media session ~1 s, audio meter ~10 Hz, volume ~2 s)
 *  runs only while a widget that needs it is on screen. No animation-frame loops: motion is
 *  CSS transitions and keyframes. */
import "./media.css";
import { useEffect, useId, useRef, useState, useSyncExternalStore, type CSSProperties, type ReactNode, type WheelEvent as ReactWheelEvent } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { api } from "@/lib/api";
import type { LyricLine, MediaSessionInfo } from "@/lib/types";
import type { LibProps, LibWidget } from "./types";
import { Field, Ring, clamp01, pad2, useNow } from "./shared";

// ———————————————————————————— Tiny shared stores ————————————————————————————

type Listener = () => void;

/** A value polled every `ms` while anybody is subscribed. */
function createPolled<T>(initial: T, ms: number, fetcher: (prev: T) => Promise<T>) {
  let value = initial;
  const subs = new Set<Listener>();
  let timer = 0;
  let busy = false;
  const emit = () => subs.forEach((f) => f());
  const tick = async () => {
    if (busy) return;
    busy = true;
    try {
      value = await fetcher(value);
    } catch {
      /* keep the last value */
    }
    busy = false;
    emit();
  };
  return {
    get: () => value,
    set(next: T) {
      value = next;
      emit();
    },
    refresh: () => void tick(),
    subscribe(fn: Listener) {
      subs.add(fn);
      if (subs.size === 1) {
        void tick();
        timer = window.setInterval(() => void tick(), ms);
      }
      return () => {
        subs.delete(fn);
        if (subs.size === 0) window.clearInterval(timer);
      };
    },
  };
}

const noSub = () => () => undefined;

// —— Media session ——

interface MediaSnap {
  media: MediaSessionInfo | null;
  /** Position at `baseAt` (ms) — extrapolated while playing. */
  basePos: number;
  baseAt: number;
}

interface RecentTrack {
  title: string;
  artist: string;
  app: string;
  art: string | null;
  at: number;
}

const RECENT_KEY = "lwm:recent";

function loadRecent(): RecentTrack[] {
  try {
    const raw = localStorage.getItem(RECENT_KEY);
    return raw ? (JSON.parse(raw) as RecentTrack[]) : [];
  } catch {
    return [];
  }
}

let recentCache: RecentTrack[] = loadRecent();
const recentSubs = new Set<Listener>();
const recentStore = {
  get: () => recentCache,
  subscribe(fn: Listener) {
    recentSubs.add(fn);
    return () => void recentSubs.delete(fn);
  },
  set(list: RecentTrack[]) {
    recentCache = list;
    try {
      localStorage.setItem(RECENT_KEY, JSON.stringify(list));
    } catch {
      /* full storage: keep in memory */
    }
    recentSubs.forEach((f) => f());
  },
};

function noteTrack(m: MediaSessionInfo) {
  const title = m.title.trim();
  if (!title) return;
  const artist = (m.artist ?? "").trim();
  const head = recentCache[0];
  const art = m.artwork && m.artwork.length < 90_000 ? m.artwork : null;
  if (head && head.title === title && head.artist === artist) {
    if (!head.art && art) recentStore.set([{ ...head, art }, ...recentCache.slice(1)]);
    return;
  }
  const rest = recentCache.filter((t) => !(t.title === title && t.artist === artist));
  recentStore.set([{ title, artist, app: m.app ?? "", art, at: Date.now() }, ...rest].slice(0, 14));
}

/** Pretend play/pause right away after a click, until the next real read agrees. */
let optimistic: { playing: boolean; until: number } | null = null;

const mediaStore = createPolled<MediaSnap>({ media: null, basePos: 0, baseAt: Date.now() }, 1000, async (prev) => {
  const m = await api.getMediaSession();
  const now = Date.now();
  if (!m || !m.title?.trim()) return { media: null, basePos: 0, baseAt: now };
  noteTrack(m);
  if (optimistic && (now > optimistic.until || optimistic.playing === m.playing)) optimistic = null;
  const same = prev.media && prev.media.title === m.title && prev.media.artist === m.artist;
  const predicted = predictPos(prev, now);
  const pos = m.positionMs ?? 0;
  // Apps update the timeline only now and then: keep extrapolating unless it really jumped.
  const keep = same && prev.media!.playing === m.playing && m.positionMs != null && Math.abs(pos - predicted) < 2500;
  const merged: MediaSessionInfo = { ...m, artwork: m.artwork || (same ? prev.media!.artwork : null) };
  return keep ? { media: merged, basePos: prev.basePos, baseAt: prev.baseAt } : { media: merged, basePos: pos, baseAt: now };
});

function predictPos(s: MediaSnap, now: number) {
  if (!s.media) return 0;
  const dur = s.media.durationMs ?? 0;
  const p = s.basePos + (s.media.playing ? now - s.baseAt : 0);
  return dur > 0 ? Math.min(dur, Math.max(0, p)) : Math.max(0, p);
}

function transport(action: "toggle" | "next" | "prev", preview: boolean) {
  if (preview) return;
  if (action === "toggle") {
    const cur = mediaStore.get();
    if (cur.media) {
      const playing = !(optimistic?.playing ?? cur.media.playing);
      optimistic = { playing, until: Date.now() + 3000 };
      mediaStore.set({ ...cur, basePos: predictPos(cur, Date.now()), baseAt: Date.now() });
    }
  }
  void api
    .mediaTransport(action)
    .catch(() => undefined)
    .finally(() => {
      window.setTimeout(() => mediaStore.refresh(), 450);
      window.setTimeout(() => mediaStore.refresh(), 1700);
    });
}

// —— Sample data for the gallery ——

const SAMPLE: MediaSessionInfo = {
  title: "Golden Hour Drive",
  artist: "Neon Coast",
  playing: true,
  app: "Spotify",
  artwork: null,
  positionMs: 84_000,
  durationMs: 212_000,
};
const SAMPLE_SNAP: MediaSnap = { media: SAMPLE, basePos: 84_000, baseAt: 0 };
const getSampleSnap = () => SAMPLE_SNAP;

const SAMPLE_LYRICS: LyricLine[] = [
  "City lights are fading out",
  "We keep driving into gold",
  "Radio low and windows down",
  "Every song we used to know",
  "Hold the moment, hold it still",
  "Till the morning finds the road",
  "Nothing left for us to prove",
  "Only miles and open sky",
].map((text, i) => ({ atMs: 60_000 + i * 6_000, text }));

const SAMPLE_RECENT: RecentTrack[] = [
  { title: "Golden Hour Drive", artist: "Neon Coast", app: "Spotify", art: null, at: Date.now() },
  { title: "Paper Planets", artist: "Lumen Bay", app: "Spotify", art: null, at: Date.now() - 4 * 60_000 },
  { title: "Low Tide", artist: "The Quiet Hours", app: "YouTube", art: null, at: Date.now() - 11 * 60_000 },
  { title: "Velvet Static", artist: "Mira Sol", app: "Spotify", art: null, at: Date.now() - 26 * 60_000 },
  { title: "North of Here", artist: "Atlas Youth", app: "Apple Music", art: null, at: Date.now() - 58 * 60_000 },
  { title: "Glass Garden", artist: "Opaline", app: "Spotify", art: null, at: Date.now() - 2 * 3600_000 },
];

// —— Playback hook ——

interface Playback {
  media: MediaSessionInfo | null;
  playing: boolean;
  pos: number;
  dur: number;
  progress: number;
}

function usePlayback(preview: boolean): Playback {
  const snap = useSyncExternalStore(preview ? noSub : mediaStore.subscribe, preview ? getSampleSnap : mediaStore.get);
  const media = snap.media;
  const playing = media ? (preview ? true : optimistic?.playing ?? media.playing) : false;
  const dur = media?.durationMs ?? 0;
  const pos = preview ? snap.basePos : predictPos(snap, Date.now());
  return { media, playing, pos, dur, progress: dur > 0 ? clamp01(pos / dur) : 0 };
}

// —— Audio meter (~10 Hz) ——

interface MeterSnap {
  peak: number;
  channels: number[];
  history: number[];
  t: number;
}

const meterStore = createPolled<MeterSnap>({ peak: 0, channels: [], history: [], t: 0 }, 100, async (prev) => {
  const s = await api.getAudioMeter();
  const peak = clamp01(s.peak || 0);
  return { peak, channels: s.channels ?? [], history: [...prev.history, peak].slice(-48), t: prev.t + 1 };
});

/** Fake levels for the gallery preview (ticks only while a preview is shown). */
const previewMeter = createPolled<MeterSnap>({ peak: 0.5, channels: [], history: [], t: 0 }, 140, async (prev) => {
  const t = prev.t + 1;
  const peak = clamp01(0.42 + 0.3 * Math.sin(t * 0.45) * Math.sin(t * 0.13 + 1) + 0.18 * Math.abs(Math.sin(t * 1.7)));
  return { peak, channels: [], history: [...prev.history, peak].slice(-48), t };
});

function useMeter(preview: boolean) {
  const store = preview ? previewMeter : meterStore;
  return useSyncExternalStore(store.subscribe, store.get);
}

/** Spread one level into `n` lively bars (a hump in the low-mids, a bit of jitter). */
function barLevels(m: MeterSnap, n: number, active: boolean) {
  return Array.from({ length: n }, (_, i) => {
    if (!active) return 0.05;
    const x = n > 1 ? i / (n - 1) : 0.5;
    const env = 0.5 + 0.5 * Math.sin(Math.PI * (0.12 + x * 0.8));
    const ch = m.channels.length ? m.channels[i % m.channels.length] ?? m.peak : m.peak;
    const lag = m.history[m.history.length - 1 - (i % 5)] ?? m.peak;
    const jitter = 0.4 + 0.6 * Math.abs(Math.sin(m.t * 0.83 + i * 2.17 + Math.sin(m.t * 0.31 + i * 0.7)));
    const level = Math.max(ch, lag) * env * jitter;
    return Math.max(0.05, clamp01(Math.pow(level, 0.6) * 1.2));
  });
}

// —— System volume (~2 s) ——

interface VolSnap {
  volume: number;
  muted: boolean;
  ready: boolean;
}

let volHoldUntil = 0;
const volumeStore = createPolled<VolSnap>({ volume: 0.5, muted: false, ready: false }, 2000, async (prev) => {
  if (Date.now() < volHoldUntil) return prev;
  const s = await api.getSystemControlsQuick();
  return { volume: clamp01(s.volume), muted: s.muted, ready: true };
});

let volPending: number | null = null;
let volSending = false;
function setVolume(v: number) {
  const level = clamp01(Math.round(v * 100) / 100);
  volHoldUntil = Date.now() + 1500;
  volumeStore.set({ ...volumeStore.get(), volume: level, muted: level === 0 ? volumeStore.get().muted : false });
  volPending = level;
  if (volSending) return;
  volSending = true;
  void (async () => {
    while (volPending != null) {
      const x = volPending;
      volPending = null;
      try {
        await api.setMasterVolume(x);
      } catch {
        /* no audio device */
      }
    }
    volSending = false;
  })();
}
function toggleMute() {
  const cur = volumeStore.get();
  volHoldUntil = Date.now() + 1500;
  volumeStore.set({ ...cur, muted: !cur.muted });
  void api.setMute(!cur.muted).catch(() => undefined);
}

const SAMPLE_VOL: VolSnap = { volume: 0.64, muted: false, ready: true };
const getSampleVol = () => SAMPLE_VOL;

function useVolume(preview: boolean) {
  return useSyncExternalStore(preview ? noSub : volumeStore.subscribe, preview ? getSampleVol : volumeStore.get);
}

// —— Lyrics (cached per song) ——

const lyricsCache = new Map<string, Promise<{ lines: LyricLine[]; instrumental: boolean } | null>>();

function useLyricsFor(media: MediaSessionInfo | null, preview: boolean) {
  const title = media?.title?.trim() ?? "";
  const artist = media?.artist?.trim() ?? "";
  const [state, setState] = useState<{ key: string; lines: LyricLine[]; instrumental: boolean; loading: boolean }>({ key: "", lines: [], instrumental: false, loading: false });
  useEffect(() => {
    if (preview) {
      setState({ key: "sample", lines: SAMPLE_LYRICS, instrumental: false, loading: false });
      return;
    }
    const key = `${title}|${artist}`;
    if (!title) {
      setState({ key: "", lines: [], instrumental: false, loading: false });
      return;
    }
    let alive = true;
    setState({ key, lines: [], instrumental: false, loading: true });
    let p = lyricsCache.get(key);
    if (!p) {
      p = api.getLyrics(title, artist, media?.durationMs ?? null).catch(() => null);
      lyricsCache.set(key, p);
    }
    void p.then((found) => {
      if (!alive) return;
      setState({ key, lines: found?.lines.filter((l) => l.text.trim()) ?? [], instrumental: Boolean(found?.instrumental), loading: false });
    });
    return () => {
      alive = false;
    };
    // The duration settles a moment after a track starts; the title is the track.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [title, artist, preview]);
  return state;
}

function lineAt(lines: LyricLine[], pos: number) {
  let lo = 0;
  let hi = lines.length - 1;
  let found = -1;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    if (lines[mid].atMs <= pos + 300) {
      found = mid;
      lo = mid + 1;
    } else hi = mid - 1;
  }
  return found;
}

// ———————————————————————————— Drawing parts ————————————————————————————

const fmtTime = (ms: number) => {
  const s = Math.max(0, Math.floor(ms / 1000));
  return `${Math.floor(s / 60)}:${pad2(s % 60)}`;
};

function hueOf(s: string) {
  let h = 7;
  for (let i = 0; i < s.length; i++) h = (h * 31 + s.charCodeAt(i)) >>> 0;
  return h % 360;
}

function artGradient(seed: string) {
  const h = hueOf(seed || "music");
  return `radial-gradient(120% 90% at 20% 10%, hsl(${(h + 40) % 360} 85% 68% / 0.95), transparent 60%), linear-gradient(140deg, hsl(${h} 75% 55%), hsl(${(h + 300) % 360} 70% 32%))`;
}

function artBg(m: { artwork?: string | null; art?: string | null; title: string; artist?: string | null }): CSSProperties {
  const src = m.artwork ?? m.art ?? null;
  return { backgroundImage: src ? `url("${src}")` : artGradient(`${m.title}${m.artist ?? ""}`) };
}

function hueVar(m: MediaSessionInfo | null): CSSProperties {
  return { ["--lwm-h" as string]: String(hueOf(m ? `${m.title}${m.artist ?? ""}` : "music")) } as CSSProperties;
}

function Art({ media, className, children }: { media: MediaSessionInfo | RecentTrack; className?: string; children?: ReactNode }) {
  const has = "artwork" in media ? Boolean(media.artwork) : Boolean((media as RecentTrack).art);
  return (
    <div className={`lwm-art${className ? ` ${className}` : ""}`} style={artBg(media)}>
      {!has ? <NoteIcon className="lwm-art__note" /> : null}
      {children}
    </div>
  );
}

const NoteIcon = ({ className }: { className?: string }) => (
  <svg viewBox="0 0 24 24" className={className} aria-hidden>
    <path d="M9 18.2V6.6l10-2.3v11.2" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinejoin="round" />
    <ellipse cx="6.6" cy="18.3" rx="2.6" ry="2.1" fill="currentColor" />
    <ellipse cx="16.6" cy="15.6" rx="2.6" ry="2.1" fill="currentColor" />
  </svg>
);

const PlayIcon = () => (
  <svg viewBox="0 0 24 24" aria-hidden>
    <path d="M7.5 4.8c0-.9 1-1.4 1.7-.9l10.3 6.9c.7.5.7 1.5 0 2l-10.3 6.9c-.7.5-1.7 0-1.7-.9z" fill="currentColor" />
  </svg>
);
const PauseIcon = () => (
  <svg viewBox="0 0 24 24" aria-hidden>
    <rect x="6" y="4.5" width="4.2" height="15" rx="1.3" fill="currentColor" />
    <rect x="13.8" y="4.5" width="4.2" height="15" rx="1.3" fill="currentColor" />
  </svg>
);
const NextIcon = () => (
  <svg viewBox="0 0 24 24" aria-hidden>
    <path d="M3 6.6c0-.8.9-1.3 1.6-.8l7.4 5.4c.6.4.6 1.2 0 1.6l-7.4 5.4c-.7.5-1.6 0-1.6-.8z M12 6.6c0-.8.9-1.3 1.6-.8l7.4 5.4c.6.4.6 1.2 0 1.6l-7.4 5.4c-.7.5-1.6 0-1.6-.8z" fill="currentColor" />
  </svg>
);
const PrevIcon = () => (
  <svg viewBox="0 0 24 24" aria-hidden style={{ transform: "scaleX(-1)" }}>
    <path d="M3 6.6c0-.8.9-1.3 1.6-.8l7.4 5.4c.6.4.6 1.2 0 1.6l-7.4 5.4c-.7.5-1.6 0-1.6-.8z M12 6.6c0-.8.9-1.3 1.6-.8l7.4 5.4c.6.4.6 1.2 0 1.6l-7.4 5.4c-.7.5-1.6 0-1.6-.8z" fill="currentColor" />
  </svg>
);

function SpeakerIcon({ level, muted }: { level: number; muted: boolean }) {
  return (
    <svg viewBox="0 0 24 24" aria-hidden className="lwm-speaker">
      <path d="M4 9.2h3.2L12 5v14l-4.8-4.2H4z" fill="currentColor" />
      {muted ? (
        <path d="M15.5 9.5l5 5m0-5l-5 5" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" />
      ) : (
        <>
          {level > 0.02 ? <path d="M15 9.3a4 4 0 0 1 0 5.4" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" /> : null}
          {level > 0.4 ? <path d="M17.6 6.8a7.6 7.6 0 0 1 0 10.4" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" /> : null}
        </>
      )}
    </svg>
  );
}

/** A button that never starts a widget drag, and does nothing while editing. */
function Btn({ label, onPress, edit, className, children, active }: { label: string; onPress: () => void; edit: boolean; className?: string; children: ReactNode; active?: boolean }) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      disabled={edit}
      className={`lwm-btn${className ? ` ${className}` : ""}${active ? " is-on" : ""}`}
      onPointerDown={(e) => {
        if (!edit) e.stopPropagation();
      }}
      onClick={(e) => {
        e.stopPropagation();
        if (!edit) onPress();
      }}
    >
      {children}
    </button>
  );
}

function Transport({ playing, edit, preview, className }: { playing: boolean; edit: boolean; preview: boolean; className?: string }) {
  return (
    <div className={`lwm-transport${className ? ` ${className}` : ""}`}>
      <Btn label="Previous" edit={edit} className="lwm-btn--skip" onPress={() => transport("prev", preview)}>
        <PrevIcon />
      </Btn>
      <Btn label={playing ? "Pause" : "Play"} edit={edit} className="lwm-btn--play" onPress={() => transport("toggle", preview)}>
        {playing ? <PauseIcon /> : <PlayIcon />}
      </Btn>
      <Btn label="Next" edit={edit} className="lwm-btn--skip" onPress={() => transport("next", preview)}>
        <NextIcon />
      </Btn>
    </div>
  );
}

function Progress({ p, className }: { p: Playback; className?: string }) {
  return (
    <div className={`lwm-progress${className ? ` ${className}` : ""}`}>
      <span className="lwm-progress__track">
        <span className="lwm-progress__fill" style={{ width: `${p.progress * 100}%` }} />
      </span>
      {p.dur > 0 ? (
        <span className="lwm-progress__times">
          <span>{fmtTime(p.pos)}</span>
          <span>-{fmtTime(p.dur - p.pos)}</span>
        </span>
      ) : null}
    </div>
  );
}

function Meta({ media, playing, showApp = true }: { media: MediaSessionInfo; playing: boolean; showApp?: boolean }) {
  return (
    <div className="lwm-meta">
      {showApp ? (
        <span className="lwm-meta__app">
          {playing ? <EqIcon /> : null}
          <span className="lw-ellipsis">{media.app || (playing ? "Now playing" : "Paused")}</span>
        </span>
      ) : null}
      <b className="lwm-meta__title">{media.title}</b>
      {media.artist ? <span className="lwm-meta__artist">{media.artist}</span> : null}
    </div>
  );
}

/** Three little bouncing bars ("playing"). */
const EqIcon = () => (
  <span className="lwm-eq" aria-hidden>
    <i />
    <i />
    <i />
  </span>
);

function Idle({ title = "Not playing", hint = "Play music or a video and it shows here", icon }: { title?: string; hint?: string; icon?: ReactNode }) {
  return (
    <div className="lw lwm-idle">
      <div className="lwm-idle__disc">{icon ?? <NoteIcon className="lwm-idle__note" />}</div>
      <b className="lwm-idle__title">{title}</b>
      <span className="lwm-idle__hint">{hint}</span>
    </div>
  );
}

// ———————————————————————————— Now playing ————————————————————————————

function NowPlaying({ style, edit, preview }: LibProps) {
  const p = usePlayback(preview);
  const look = style === "default" ? "card" : style;
  if (!p.media) return <Idle />;
  const m = p.media;
  const playCls = p.playing ? " is-playing" : "";

  if (look === "vinyl") {
    return (
      <div className={`lw lwm-np lwm-vinyl${playCls}`} style={hueVar(m)}>
        <div className="lwm-vinyl__deck">
          <Art media={m} className="lwm-vinyl__sleeve" />
          <div className="lwm-vinyl__disc">
            <div className="lwm-vinyl__label" style={artBg(m)} />
          </div>
        </div>
        <div className="lwm-vinyl__side">
          <Meta media={m} playing={p.playing} />
          <Progress p={p} />
          <Transport playing={p.playing} edit={edit} preview={preview} />
        </div>
      </div>
    );
  }

  if (look === "cassette") {
    const left = 1 - p.progress;
    return (
      <div className={`lw lwm-np lwm-cassette${playCls}`} style={{ ...hueVar(m), ["--lwm-l" as string]: String(left), ["--lwm-r" as string]: String(p.progress) } as CSSProperties}>
        <div className="lwm-tape">
          <div className="lwm-tape__label">
            <b className="lw-ellipsis">{m.title}</b>
            <span className="lw-ellipsis">{m.artist || m.app || "Side A"}</span>
          </div>
          <div className="lwm-tape__window">
            <span className="lwm-reel lwm-reel--l" />
            <span className="lwm-tape__glass" />
            <span className="lwm-reel lwm-reel--r" />
          </div>
          <span className="lwm-tape__screws" aria-hidden />
        </div>
        <div className="lwm-cassette__deck">
          <Progress p={p} />
          <Transport playing={p.playing} edit={edit} preview={preview} />
        </div>
      </div>
    );
  }

  if (look === "minimal") {
    return (
      <div className={`lw lwm-np lwm-minimal${playCls}`}>
        <Meta media={m} playing={p.playing} />
        <div className="lwm-minimal__foot">
          <Progress p={p} />
          <Transport playing={p.playing} edit={edit} preview={preview} />
        </div>
      </div>
    );
  }

  if (look === "big") {
    return (
      <div className={`lw lwm-np lwm-big${playCls}`}>
        <Art media={m} className="lwm-big__art" />
        <div className="lwm-big__scrim" />
        <div className="lwm-big__over">
          <Meta media={m} playing={p.playing} showApp={false} />
          <Progress p={p} />
          <Transport playing={p.playing} edit={edit} preview={preview} />
        </div>
      </div>
    );
  }

  // card
  return (
    <div className={`lw lwm-np lwm-card${playCls}`}>
      <div className="lwm-card__top">
        <Art media={m} className="lwm-card__art" />
        <div className="lwm-card__info">
          <Meta media={m} playing={p.playing} />
          <Progress p={p} />
          <Transport playing={p.playing} edit={edit} preview={preview} />
        </div>
      </div>
    </div>
  );
}

// ———————————————————————————— Lyrics ————————————————————————————

function LyricsWidget({ style, preview }: LibProps) {
  const p = usePlayback(preview);
  const ly = useLyricsFor(p.media, preview);
  if (!p.media) return <Idle title="Lyrics" hint="Play a song to see its words here" />;
  const m = p.media;
  const synced = ly.lines.some((l) => l.atMs > 0);
  const idx = synced ? lineAt(ly.lines, p.pos) : 0;

  const head = (
    <div className="lwm-lyr__head">
      <Art media={m} className="lwm-lyr__thumb" />
      <span className="lw-ellipsis">
        <b>{m.title}</b>
        {m.artist ? <span className="lw-muted"> · {m.artist}</span> : null}
      </span>
    </div>
  );

  let body: ReactNode;
  if (ly.loading) body = <div className="lwm-lyr__note">Finding lyrics…</div>;
  else if (ly.instrumental) body = <div className="lwm-lyr__note">♪ Instrumental</div>;
  else if (!ly.lines.length) body = <div className="lwm-lyr__note">No lyrics for this song</div>;
  else if (style === "scroll") {
    body = (
      <div className="lwm-lyr__scroll">
        <div className="lwm-lyr__track" style={{ ["--i" as string]: String(Math.max(0, idx)) } as CSSProperties}>
          {ly.lines.map((l, i) => (
            <div key={i} className={`lwm-lyr__row${i === idx ? " is-now" : i < idx ? " is-past" : ""}`}>
              {l.text}
            </div>
          ))}
        </div>
      </div>
    );
  } else {
    const cur = idx >= 0 ? ly.lines[idx] : null;
    const prev = idx > 0 ? ly.lines[idx - 1] : null;
    const next = ly.lines.slice(idx + 1, idx + 3);
    body = (
      <div className="lwm-lyr__focus">
        <div className="lwm-lyr__prev lw-ellipsis">{prev?.text ?? " "}</div>
        <div key={idx} className="lwm-lyr__now">{cur?.text ?? "♪"}</div>
        {next.map((l, i) => (
          <div key={`${idx}-${i}`} className={`lwm-lyr__next lw-ellipsis${i ? " is-far" : ""}`}>
            {l.text}
          </div>
        ))}
      </div>
    );
  }

  return (
    <div className={`lw lwm-lyr lwm-lyr--${style === "scroll" ? "scroll" : "focus"}`} style={hueVar(m)}>
      {head}
      {body}
    </div>
  );
}

// ———————————————————————————— Visualizer ————————————————————————————

function Visualizer({ style, size, preview }: LibProps) {
  const p = usePlayback(preview);
  const meter = useMeter(preview);
  const active = p.playing;
  const look = style === "default" ? "bars" : style;
  const n = look === "circle" ? 40 : size === "small" ? 12 : size === "large" ? 28 : 32;
  const levels = barLevels(meter, n, active);
  const m = p.media;
  const gradId = `lwm-wave-${useId().replace(/:/g, "")}`;

  let stage: ReactNode;
  if (look === "wave") {
    const hist = meter.history.length ? meter.history : [0];
    const pts = Array.from({ length: 40 }, (_, i) => {
      const v = active ? hist[hist.length - 40 + i] ?? 0 : 0;
      return Math.max(0.02, clamp01(Math.pow(v, 0.6) * 1.15));
    });
    const step = 100 / (pts.length - 1);
    const top = pts.map((v, i) => `${i ? "L" : "M"}${(i * step).toFixed(2)} ${(20 - v * 18).toFixed(2)}`).join(" ");
    const bottom = pts
      .map((v, i) => [i, v] as const)
      .reverse()
      .map(([i, v]) => `L${(i * step).toFixed(2)} ${(20 + v * 18).toFixed(2)}`)
      .join(" ");
    stage = (
      <svg className="lwm-wave" viewBox="0 0 100 40" preserveAspectRatio="none">
        <defs>
          <linearGradient id={gradId} x1="0" x2="1">
            <stop offset="0" style={{ stopColor: "hsl(var(--lwm-h) 90% 70%)" }} />
            <stop offset="1" style={{ stopColor: "hsl(calc(var(--lwm-h) + 80) 90% 68%)" }} />
          </linearGradient>
        </defs>
        <path d={`${top} ${bottom} Z`} fill={`url(#${gradId})`} opacity="0.85" />
        <line x1="0" y1="20" x2="100" y2="20" stroke="rgba(255,255,255,0.35)" strokeWidth="0.4" vectorEffect="non-scaling-stroke" />
      </svg>
    );
  } else if (look === "circle") {
    stage = (
      <div className="lwm-circ">
        {levels.map((v, i) => (
          <span key={i} className="lwm-circ__bar" style={{ ["--a" as string]: `${(i * 360) / n}deg`, ["--v" as string]: String(v) } as CSSProperties} />
        ))}
        {m ? <Art media={m} className={`lwm-circ__art${active ? " is-playing" : ""}`} /> : <div className="lwm-circ__art lwm-art" style={{ backgroundImage: artGradient("idle") }} />}
      </div>
    );
  } else {
    stage = (
      <div className={`lwm-bars${look === "mirror" ? " lwm-bars--mirror" : ""}`}>
        {levels.map((v, i) => (
          <span key={i} style={{ transform: `scaleY(${v})`, ["--x" as string]: String(i / Math.max(1, n - 1)) } as CSSProperties} />
        ))}
      </div>
    );
  }

  return (
    <div className={`lw lwm-viz lwm-viz--${look}`} style={hueVar(m)}>
      <div className="lwm-viz__stage">{stage}</div>
      <div className="lwm-viz__foot">
        {m ? (
          <>
            {active ? <EqIcon /> : <span className="lwm-viz__paused">❚❚</span>}
            <span className="lw-ellipsis">
              <b>{m.title}</b>
              {m.artist ? <span className="lw-muted"> · {m.artist}</span> : null}
            </span>
          </>
        ) : (
          <span className="lw-muted">Not playing</span>
        )}
      </div>
    </div>
  );
}

// ———————————————————————————— Volume ————————————————————————————

function useWheelVolume(v: VolSnap, edit: boolean, preview: boolean) {
  return (e: ReactWheelEvent) => {
    if (edit || preview) return;
    e.stopPropagation();
    setVolume(v.volume + (e.deltaY < 0 ? 0.02 : -0.02));
  };
}

function VolumeWidget({ style, edit, preview }: LibProps) {
  const v = useVolume(preview);
  const onWheel = useWheelVolume(v, edit, preview);
  const look = style === "default" ? "slider" : style;
  const pct = Math.round(v.volume * 100);
  const shown = v.muted ? 0 : v.volume;
  const set = (x: number) => {
    if (!edit && !preview) setVolume(x);
  };
  const mute = (
    <Btn label={v.muted ? "Unmute" : "Mute"} edit={edit} className="lwm-btn--icon" active={v.muted} onPress={() => !preview && toggleMute()}>
      <SpeakerIcon level={v.volume} muted={v.muted} />
    </Btn>
  );
  const drag = useRef<{ y: number; v: number } | null>(null);

  if (look === "knob") {
    const a0 = 135;
    const sweep = 270;
    const ang = a0 + sweep * shown;
    const arc = (from: number, to: number, r: number) => {
      const p = (deg: number) => [50 + r * Math.cos((deg * Math.PI) / 180), 50 + r * Math.sin((deg * Math.PI) / 180)];
      const [x1, y1] = p(from);
      const [x2, y2] = p(to);
      return `M${x1.toFixed(2)} ${y1.toFixed(2)} A${r} ${r} 0 ${to - from > 180 ? 1 : 0} 1 ${x2.toFixed(2)} ${y2.toFixed(2)}`;
    };
    return (
      <div className="lw lwm-vol lwm-vol--knob" onWheel={onWheel}>
        <div
          className="lwm-knob"
          onPointerDown={(e) => {
            if (edit || preview) return;
            e.stopPropagation();
            (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
            drag.current = { y: e.clientY, v: v.volume };
          }}
          onPointerMove={(e) => {
            if (!drag.current) return;
            set(drag.current.v + (drag.current.y - e.clientY) / 160);
          }}
          onPointerUp={() => (drag.current = null)}
          onPointerCancel={() => (drag.current = null)}
        >
          <svg viewBox="0 0 100 100">
            <path d={arc(a0, a0 + sweep, 44)} className="lwm-knob__track" />
            {shown > 0.005 ? <path d={arc(a0, ang, 44)} className="lwm-knob__fill" /> : null}
            <circle cx="50" cy="50" r="33" className="lwm-knob__cap" />
            <line
              x1={50 + 20 * Math.cos((ang * Math.PI) / 180)}
              y1={50 + 20 * Math.sin((ang * Math.PI) / 180)}
              x2={50 + 29 * Math.cos((ang * Math.PI) / 180)}
              y2={50 + 29 * Math.sin((ang * Math.PI) / 180)}
              className="lwm-knob__tick"
            />
          </svg>
          <span className="lwm-knob__val">{v.muted ? "Muted" : `${pct}%`}</span>
        </div>
        <div className="lwm-vol__side">
          <span className="lwm-vol__label">Volume</span>
          <span className="lwm-vol__hint">Drag or scroll the knob</span>
          {mute}
        </div>
      </div>
    );
  }

  if (look === "ring") {
    return (
      <div className="lw lwm-vol lwm-vol--ring" onWheel={onWheel}>
        <div className="lwm-vol__ring">
          <Ring value={shown} size={100} stroke={9} color={v.muted ? "rgba(255,255,255,0.3)" : "#fff"}>
            <span className="lwm-vol__ringval">{v.muted ? "—" : pct}</span>
          </Ring>
        </div>
        <div className="lwm-vol__row">
          <Btn label="Volume down" edit={edit} className="lwm-btn--icon" onPress={() => set(v.volume - 0.05)}>
            <span className="lwm-pm">−</span>
          </Btn>
          {mute}
          <Btn label="Volume up" edit={edit} className="lwm-btn--icon" onPress={() => set(v.volume + 0.05)}>
            <span className="lwm-pm">+</span>
          </Btn>
        </div>
      </div>
    );
  }

  // slider
  return (
    <div className="lw lwm-vol lwm-vol--slider" onWheel={onWheel}>
      <div className="lwm-vol__top">
        <span className="lwm-vol__label">Sound</span>
        <span className="lwm-vol__pct">{v.muted ? "Muted" : `${pct}%`}</span>
      </div>
      <div className="lwm-slider">
        {mute}
        <span className="lwm-slider__track">
          <span className="lwm-slider__fill" style={{ width: `${shown * 100}%` }} />
          <input
            type="range"
            min={0}
            max={100}
            value={pct}
            disabled={edit}
            aria-label="Volume"
            onPointerDown={(e) => !edit && e.stopPropagation()}
            onChange={(e) => set(Number(e.target.value) / 100)}
          />
        </span>
      </div>
      <div className="lwm-vol__presets">
        {[0.25, 0.5, 0.75, 1].map((x) => (
          <Btn key={x} label={`${x * 100}%`} edit={edit} className="lwm-chipbtn" active={!v.muted && Math.abs(v.volume - x) < 0.03} onPress={() => set(x)}>
            {x * 100}
          </Btn>
        ))}
      </div>
    </div>
  );
}

// ———————————————————————————— Controls only ————————————————————————————

function ControlsWidget({ style, edit, preview }: LibProps) {
  const p = usePlayback(preview);
  const m = p.media;
  return (
    <div className={`lw lwm-ctl lwm-ctl--${style === "round" ? "round" : "pill"}${m ? "" : " is-idle"}`} style={hueVar(m)}>
      <div className="lwm-ctl__title">
        {m ? (
          <>
            {p.playing ? <EqIcon /> : null}
            <span className="lw-ellipsis">
              <b>{m.title}</b>
              {m.artist ? <span className="lw-muted"> · {m.artist}</span> : null}
            </span>
          </>
        ) : (
          <span className="lw-muted">Nothing playing</span>
        )}
      </div>
      <Transport playing={p.playing} edit={edit || !m} preview={preview} className="lwm-ctl__buttons" />
      {m && p.dur > 0 ? (
        <span className="lwm-ctl__line">
          <span style={{ width: `${p.progress * 100}%` }} />
        </span>
      ) : null}
    </div>
  );
}

// ———————————————————————————— Recently played ————————————————————————————

function ago(at: number, now: number) {
  const m = Math.round((now - at) / 60_000);
  if (m < 1) return "now";
  if (m < 60) return `${m}m`;
  const h = Math.round(m / 60);
  if (h < 24) return `${h}h`;
  return `${Math.round(h / 24)}d`;
}

function RecentWidget({ style, edit, preview }: LibProps) {
  const live = useSyncExternalStore(recentStore.subscribe, recentStore.get);
  // Keep the poller (which records tracks) running while this is shown.
  usePlayback(preview);
  const now = useNow(30_000).getTime();
  const list = preview ? SAMPLE_RECENT : live;
  const grid = style === "grid";
  return (
    <div className={`lw lwm-recent${grid ? " lwm-recent--grid" : ""}`}>
      <div className="lw-head">
        <span className="lw-head__icon">🕘</span>
        <span className="lw-head__title">Recently played</span>
        {edit && list.length && !preview ? (
          <Btn label="Clear" edit={false} className="lwm-chipbtn" onPress={() => recentStore.set([])}>
            Clear
          </Btn>
        ) : null}
      </div>
      {!list.length ? (
        <div className="lwm-recent__empty">Songs you play will be listed here</div>
      ) : grid ? (
        <div className="lwm-recent__grid">
          {list.slice(0, 12).map((t, i) => (
            <div key={`${t.title}-${i}`} className="lwm-recent__tile" title={`${t.title}${t.artist ? ` — ${t.artist}` : ""}`}>
              <Art media={t} className="lwm-recent__cover" />
              <span className="lwm-recent__cap lw-ellipsis">{t.title}</span>
            </div>
          ))}
        </div>
      ) : (
        <div className="lw-list lwm-recent__list">
          {list.map((t, i) => (
            <div key={`${t.title}-${i}`} className={`lwm-recent__row${i === 0 ? " is-first" : ""}`}>
              <Art media={t} className="lwm-recent__thumb" />
              <span className="lw-grow">
                <span className="lwm-recent__t lw-ellipsis">{t.title}</span>
                <span className="lwm-recent__a lw-ellipsis">{t.artist || t.app || "Unknown artist"}</span>
              </span>
              <span className="lwm-recent__ago">{ago(t.at, now)}</span>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

// ———————————————————————————— Album art ————————————————————————————

function AlbumArt({ style, preview }: LibProps) {
  const p = usePlayback(preview);
  const m = p.media;
  if (!m) return <Idle title="Album art" hint="The cover of what's playing shows here" />;
  const full = style === "full";
  return (
    <div className={`lw lwm-frame${full ? " lwm-frame--full" : ""}${p.playing ? " is-playing" : ""}`}>
      <div className="lwm-frame__bg" style={artBg(m)} />
      <Art media={m} className="lwm-frame__art" />
      <div className="lwm-frame__cap">
        <b className="lw-ellipsis">{m.title}</b>
        {m.artist ? <span className="lw-ellipsis">{m.artist}</span> : null}
      </div>
    </div>
  );
}

// ———————————————————————————— Progress ring ————————————————————————————

function ProgressRing({ style, edit, preview }: LibProps) {
  const p = usePlayback(preview);
  const m = p.media;
  if (!m) return <Idle />;
  if (style === "arc") {
    const r = 42;
    const len = Math.PI * r;
    return (
      <div className="lw lwm-arc" style={hueVar(m)}>
        <div className="lwm-arc__gauge">
          <svg viewBox="0 0 100 56">
            <path d={`M8 50 A${r} ${r} 0 0 1 92 50`} className="lwm-arc__track" />
            <path d={`M8 50 A${r} ${r} 0 0 1 92 50`} className="lwm-arc__fill" style={{ strokeDasharray: `${len * p.progress} ${len}` }} />
          </svg>
          <div className="lwm-arc__mid">
            <span className="lwm-arc__time">{fmtTime(p.pos)}</span>
            <span className="lwm-arc__of">of {fmtTime(p.dur)}</span>
          </div>
        </div>
        <div className="lwm-arc__meta">
          <b className="lw-ellipsis">{m.title}</b>
          <span className="lw-ellipsis">{m.artist || m.app}</span>
        </div>
        <Transport playing={p.playing} edit={edit} preview={preview} />
      </div>
    );
  }
  return (
    <div className={`lw lwm-pring${p.playing ? " is-playing" : ""}`} style={hueVar(m)}>
      <div className="lwm-pring__dial">
        <svg viewBox="0 0 100 100" className="lwm-pring__svg">
          <circle cx="50" cy="50" r="46" className="lwm-pring__track" />
          <circle cx="50" cy="50" r="46" className="lwm-pring__fill" pathLength={100} style={{ strokeDasharray: `${p.progress * 100} 100` }} transform="rotate(-90 50 50)" />
        </svg>
        <Art media={m} className="lwm-pring__art" />
        <Btn label={p.playing ? "Pause" : "Play"} edit={edit} className="lwm-pring__play" onPress={() => transport("toggle", preview)}>
          {p.playing ? <PauseIcon /> : <PlayIcon />}
        </Btn>
      </div>
      <div className="lwm-pring__side">
        <Meta media={m} playing={p.playing} />
        <span className="lwm-pring__time">
          {fmtTime(p.pos)} / {fmtTime(p.dur)}
        </span>
        <Transport playing={p.playing} edit={edit} preview={preview} />
      </div>
    </div>
  );
}

// ———————————————————————————— Photos ————————————————————————————

/** A web link stays as it is; a file path on this computer goes through the asset protocol. */
function picSrc(raw: string) {
  const s = raw.trim().replace(/^"(.*)"$/, "$1");
  if (!s) return "";
  if (/^(https?:|data:|blob:|asset:)/i.test(s)) return s;
  if (/^file:\/\//i.test(s)) return convertFileSrc(decodeURI(s.replace(/^file:\/\/\/?/i, "")));
  return convertFileSrc(s);
}

async function pickPictures(multiple: boolean): Promise<string[]> {
  try {
    const r: unknown = await openDialog({
      multiple,
      directory: false,
      filters: [{ name: "Pictures", extensions: ["png", "jpg", "jpeg", "gif", "webp", "bmp", "avif", "svg"] }],
    });
    if (!r) return [];
    return (Array.isArray(r) ? r : [r]).map((x) => (typeof x === "string" ? x : String((x as { path?: string }).path ?? ""))).filter(Boolean);
  } catch {
    return [];
  }
}

const SAMPLE_PICS = 4;

function SamplePic({ n, className }: { n: number; className?: string }) {
  return (
    <div className={`lwm-sample lwm-sample--${n % SAMPLE_PICS}${className ? ` ${className}` : ""}`}>
      <span className="lwm-sample__sun" />
      <span className="lwm-sample__hill" />
      <span className="lwm-sample__hill lwm-sample__hill--2" />
    </div>
  );
}

function Pic({ src, className, alt = "" }: { src: string; className?: string; alt?: string }) {
  const [bad, setBad] = useState(false);
  useEffect(() => setBad(false), [src]);
  if (bad) {
    return (
      <div className={`lwm-pic lwm-pic--bad${className ? ` ${className}` : ""}`}>
        <span>Can't open this picture</span>
      </div>
    );
  }
  return <img className={`lwm-pic${className ? ` ${className}` : ""}`} src={src} alt={alt} draggable={false} onError={() => setBad(true)} />;
}

function SettingsSheet({ children }: { children: ReactNode }) {
  return <div className="lwm-sheet">{children}</div>;
}

function PhotoFrame({ style, options, setOptions, edit, preview }: LibProps) {
  const look = style === "default" ? "polaroid" : style;
  const raw = (options.src as string) ?? "";
  const caption = (options.caption as string) ?? "";
  const src = picSrc(raw);
  const picture = preview ? <SamplePic n={1} className="lwm-photo__img" /> : src ? <Pic src={src} className="lwm-photo__img" /> : null;

  return (
    <div className={`lw lwm-photo lwm-photo--${look}`}>
      {picture ? (
        look === "polaroid" ? (
          <div className="lwm-polaroid">
            <div className="lwm-polaroid__pic">{picture}</div>
            <span className="lwm-polaroid__cap lw-ellipsis">{preview ? "Summer, 2026" : caption}</span>
          </div>
        ) : look === "round" ? (
          <div className="lwm-round">{picture}</div>
        ) : (
          <div className="lwm-borderless">{picture}</div>
        )
      ) : (
        <Idle title="Photo frame" hint={edit ? "Add a picture below" : "Edit widgets to choose a picture"} icon={<span className="lwm-idle__emoji">🖼️</span>} />
      )}
      {edit && !preview ? (
        <SettingsSheet>
          <Field label="Picture (web link or file path)" value={raw} placeholder="https://… or C:\\Pictures\\me.jpg" onChange={(v) => setOptions({ src: v })} />
          <div className="lwm-sheet__row">
            <Btn
              label="Choose a picture"
              edit={false}
              className="lwm-chipbtn"
              onPress={() =>
                void pickPictures(false).then((p) => {
                  if (p[0]) setOptions({ src: p[0] });
                })
              }
            >
              Choose…
            </Btn>
          </div>
          {look === "polaroid" ? <Field label="Caption" value={caption} placeholder="A few words" onChange={(v) => setOptions({ caption: v })} /> : null}
        </SettingsSheet>
      ) : null}
    </div>
  );
}

function splitPics(raw: string) {
  return raw
    .split(/[;\n]+/)
    .map((s) => s.trim())
    .filter(Boolean)
    .slice(0, 40);
}

function Slideshow({ style, options, setOptions, edit, preview }: LibProps) {
  const raw = (options.srcs as string) ?? "";
  const secs = Math.max(3, Math.min(600, Number(options.seconds) || 8));
  const list = preview ? [] : splitPics(raw);
  const count = preview ? SAMPLE_PICS : list.length;
  const [idx, setIdx] = useState(0);
  useEffect(() => {
    if (count < 2) return;
    const t = window.setInterval(() => setIdx((i) => (i + 1) % count), (preview ? 4 : secs) * 1000);
    return () => window.clearInterval(t);
  }, [count, secs, preview]);
  const cur = count ? idx % count : 0;
  const ken = style === "kenburns";

  return (
    <div className={`lw lwm-slides${ken ? " lwm-slides--ken" : ""}`} style={{ ["--lwm-secs" as string]: `${preview ? 4 : secs}s` } as CSSProperties}>
      {count ? (
        <div className="lwm-slides__stage">
          {Array.from({ length: count }, (_, i) => (
            <div key={i} className={`lwm-slides__slide${i === cur ? " is-on" : ""}`}>
              {preview ? <SamplePic n={i} className="lwm-slides__img" /> : <Pic src={picSrc(list[i])} className="lwm-slides__img" />}
            </div>
          ))}
          {count > 1 ? (
            <>
              <Btn label="Previous picture" edit={edit} className="lwm-slides__nav lwm-slides__nav--l" onPress={() => setIdx((i) => (i - 1 + count) % count)}>
                ‹
              </Btn>
              <Btn label="Next picture" edit={edit} className="lwm-slides__nav lwm-slides__nav--r" onPress={() => setIdx((i) => (i + 1) % count)}>
                ›
              </Btn>
              <div className="lwm-slides__dots">
                {Array.from({ length: Math.min(count, 12) }, (_, i) => (
                  <i key={i} className={i === cur % 12 ? "is-on" : ""} />
                ))}
              </div>
            </>
          ) : null}
        </div>
      ) : (
        <Idle title="Slideshow" hint={edit ? "Add pictures below" : "Edit widgets to add pictures"} icon={<span className="lwm-idle__emoji">🎞️</span>} />
      )}
      {edit && !preview ? (
        <SettingsSheet>
          <Field label="Pictures (links or file paths, separated by ;)" value={raw} placeholder="https://…; C:\\Pictures\\a.jpg" onChange={(v) => setOptions({ srcs: v })} />
          <div className="lwm-sheet__row">
            <Btn
              label="Add pictures"
              edit={false}
              className="lwm-chipbtn"
              onPress={() =>
                void pickPictures(true).then((p) => {
                  if (p.length) setOptions({ srcs: [...splitPics(raw), ...p].join("; ") });
                })
              }
            >
              Add pictures…
            </Btn>
            {list.length ? <span className="lw-sub">{list.length} pictures</span> : null}
          </div>
          <Field label="Seconds per picture" type="number" value={String(secs)} onChange={(v) => setOptions({ seconds: Number(v) || 8 })} />
        </SettingsSheet>
      ) : null}
    </div>
  );
}

// ———————————————————————————— Registry ————————————————————————————

/** Media widgets. */
export const WIDGETS: LibWidget[] = [
  {
    id: "media.now-playing",
    label: "Now playing",
    blurb: "The song or video playing, with controls",
    icon: "🎵",
    category: "media",
    sizes: ["medium", "small", "large"],
    styles: [
      { id: "card", label: "Card" },
      { id: "vinyl", label: "Vinyl" },
      { id: "cassette", label: "Cassette" },
      { id: "minimal", label: "Minimal" },
      { id: "big", label: "Big cover" },
    ],
    Component: NowPlaying,
  },
  {
    id: "media.lyrics",
    label: "Lyrics",
    blurb: "The words of the song, line by line",
    icon: "🎤",
    category: "media",
    sizes: ["medium", "large", "small"],
    styles: [
      { id: "focus", label: "Focus" },
      { id: "scroll", label: "Scrolling" },
    ],
    Component: LyricsWidget,
  },
  {
    id: "media.visualizer",
    label: "Visualizer",
    blurb: "Bars and waves that move with the sound",
    icon: "📊",
    category: "media",
    sizes: ["medium", "small", "large"],
    styles: [
      { id: "bars", label: "Bars" },
      { id: "mirror", label: "Mirror" },
      { id: "wave", label: "Wave" },
      { id: "circle", label: "Circle" },
    ],
    Component: Visualizer,
  },
  {
    id: "media.volume",
    label: "Volume",
    blurb: "Turn the sound up or down",
    icon: "🔊",
    category: "media",
    sizes: ["small", "medium"],
    styles: [
      { id: "slider", label: "Slider" },
      { id: "knob", label: "Knob" },
      { id: "ring", label: "Ring" },
    ],
    Component: VolumeWidget,
  },
  {
    id: "media.controls",
    label: "Media controls",
    blurb: "Play, pause and skip",
    icon: "⏯️",
    category: "media",
    sizes: ["small", "medium"],
    styles: [
      { id: "pill", label: "Pill" },
      { id: "round", label: "Round" },
    ],
    Component: ControlsWidget,
  },
  {
    id: "media.recent",
    label: "Recently played",
    blurb: "The last songs you listened to",
    icon: "🕘",
    category: "media",
    sizes: ["medium", "large", "small"],
    styles: [
      { id: "list", label: "List" },
      { id: "grid", label: "Covers" },
    ],
    Component: RecentWidget,
  },
  {
    id: "media.album-art",
    label: "Album art",
    blurb: "The cover of what's playing, framed",
    icon: "💿",
    category: "media",
    sizes: ["small", "medium", "large"],
    styles: [
      { id: "framed", label: "Framed" },
      { id: "full", label: "Full bleed" },
    ],
    Component: AlbumArt,
  },
  {
    id: "media.progress",
    label: "Song progress",
    blurb: "How far into the song you are",
    icon: "⏱️",
    category: "media",
    sizes: ["small", "medium", "large"],
    styles: [
      { id: "ring", label: "Ring" },
      { id: "arc", label: "Arc" },
    ],
    Component: ProgressRing,
  },
  {
    id: "media.photo",
    label: "Photo frame",
    blurb: "A picture you love on the desktop",
    icon: "🖼️",
    category: "media",
    sizes: ["small", "medium", "large", "xlarge"],
    styles: [
      { id: "polaroid", label: "Polaroid" },
      { id: "borderless", label: "Borderless" },
      { id: "round", label: "Round" },
    ],
    defaults: { src: "", caption: "" },
    Component: PhotoFrame,
  },
  {
    id: "media.slideshow",
    label: "Slideshow",
    blurb: "Your pictures, one after another",
    icon: "🎞️",
    category: "media",
    sizes: ["medium", "large", "small", "xlarge"],
    styles: [
      { id: "fade", label: "Fade" },
      { id: "kenburns", label: "Slow zoom" },
    ],
    defaults: { srcs: "", seconds: 8 },
    Component: Slideshow,
  },
];
