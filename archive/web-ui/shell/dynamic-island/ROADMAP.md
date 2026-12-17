# Dynamic Island — Feature Roadmap

Context-aware pill: **idle dot** → **event expands** → **auto-collapse**.

## Architecture

```
signals (media, stats, calls, …)
        ↓
resolveIslandScene()   ← priority queue
        ↓
useIslandSession()     ← transient TTL (notifications, alerts)
        ↓
IslandSceneView        ← routes to scene component
```

Add a feature = **type** in `types/scenes.ts` + **scene component** in `scenes/` + **signal provider** + registry status.

## Implementation order

| # | Feature | Scene id | Status |
|---|---------|----------|--------|
| 1 | **Media** — play/pause, skip, title, artist, art, progress, volume | `music`, `video` | **Live** |
| 2 | **Notifications** — expand toast, auto-collapse | `notification` | Planned |
| 3 | **AI / Voice** — listening, thinking, transcription | `voice`, `ai` | Partial |
| 4 | **System / Performance** — CPU, GPU, RAM, temps, FPS | `performance`, `alert` | Planned |
| 5 | **Gaming** — game title, FPS, GPU, timer | `gaming` | Planned |
| 6 | **Downloads** — progress, speed, ETA | `download` | Planned |
| 7 | **Communication** — Discord/calls, mute, timer | `call` | Planned |
| 8 | **Hardware** — USB/BT plug events | `hardware` | Planned |
| 9 | **Network** — Wi‑Fi, VPN, speeds, ping | `network` | Planned |
| 10 | **Productivity** — pomodoro, meetings, tasks | `productivity` | Planned |
| 11 | **Laptop controls** — expanded mini control center | (gear panel) | Partial |

## Priority (higher wins)

`alert` → `call` → `voice` → `ai` → `gaming` → `download` → `notification` → `hardware` → `edit` → `agent` → `music`/`video` → `performance` → `network` → `productivity` → idle

## Media (Feature 1) — done in this pass

- [x] Spotify / YouTube / system media via GSMTC
- [x] Play / pause / previous / next
- [x] Title + artist + artwork
- [x] Progress bar (when app exposes timeline)
- [x] Volume slider in expanded view
- [ ] Audio device switching (needs endpoint API)
- [x] Live progress tick while playing (client-side interpolation between GSMTC polls)

## Next up: Notifications (Feature 2)

1. `useIslandNotifications` — listen for Windows toast / app hooks
2. Push `notification` scene into `transientScenes`
3. Expand island ~5s, then collapse to idle

See `registry.ts` for the full feature catalog.
