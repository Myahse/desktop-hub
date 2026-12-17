import type { SpotifyPlayback } from "@/lib/types";

function progressPct(now: SpotifyPlayback | null) {
  if (!now || now.duration_ms <= 0) return 0;
  return Math.min(100, (now.progress_ms / now.duration_ms) * 100);
}

export function MusicTile({ spotify }: { spotify: SpotifyPlayback | null }) {
  if (!spotify) {
    return <p className="dt-muted">Connect Spotify in Hub to show music here.</p>;
  }
  return (
    <div className="dt-music">
      <div
        className="dt-music__art"
        style={spotify.image_url ? { backgroundImage: `url(${spotify.image_url})` } : undefined}
      />
      <div className="dt-music__copy">
        <strong>{spotify.track_name}</strong>
        <em>{spotify.is_playing ? spotify.artists : `${spotify.artists} · Paused`}</em>
        <span className="dt-bar">
          <span style={{ width: `${progressPct(spotify)}%` }} />
        </span>
      </div>
    </div>
  );
}
