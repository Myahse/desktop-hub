# Dynamic Island — Feature / State Checklist

Think in **states** (what the island is showing) not **effects** (how it animates).

| State ID | Category | Trigger | Status |
|----------|----------|---------|--------|
| `idle` | Core | No active event | Live |
| `music` / `video` | Media | GSMTC session | Live |
| `notification` | Notifications | New toast / badge | Live |
| `voice` | AI | Mic listening | Live |
| `ai` | AI | Command processing | Live |
| `agent` | AI | Agent toast | Live |
| `gaming` | Gaming | Game foreground + GPU | Partial |
| `performance` | Performance | Pinned / hover expand | Partial |
| `alert` | System | CPU/GPU threshold | Live |
| `network` | Network | Offline / VPN issue | Partial |
| `edit` | Shell | Widget edit mode | Live |
| `call` | Communication | Discord/Teams call | Planned |
| `download` | Downloads | Active transfer | Planned |
| `hardware` | Hardware | USB/BT event | Planned |
| `productivity` | Productivity | Timer / meeting | Planned |

## Core behavior

| Feature | State / hook | Status |
|---------|--------------|--------|
| Always-on / auto-hide | `behavior.autoHide` | Live |
| Top-center positioning | CSS + native hints | Live |
| Auto-collapse | `useIslandSession` TTL | Live |
| Manual pinning | `useIslandBehavior.pinned` | Live |
| Hover → preview | `useIslandHover` | Live |
| Click → expand | `behavior.expandTrigger` | Live |
| Click outside → collapse | `useIslandBehavior` | Live |
| Multi-monitor / DPI | Rust viewport→screen | Live |
| Gaming mode | `gaming` scene | Partial |
| Full-screen detection | `DesktopAgentContext` | Partial |
| Drag / custom size / theme | — | Planned |

## Animation system

Handled in `styles/dynamic-island.css` — spring expand/collapse, layer crossfade, progress, pulse.

## Data sources (lightweight)

| Provider | Poll / event | Interval |
|----------|--------------|----------|
| Media | `useDesktopAgent` | 1.2–1.8s when playing |
| Stats | `system-stats` event | ~2s stream |
| Notifications | badge diff | 8s |
| Agent context | `getDesktopAgentContext` | 4s when island visible |
| Network | `getNetworkStatus` | on expand / 30s |

Wired in `MacMenuBar` via `useIslandAwareness` + `useIslandBehavior`. Agent context is reused from `useDesktopAgent` (no duplicate poll).
