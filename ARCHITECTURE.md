# Widget Desktop — Architecture

## Overview

Three Tauri webviews share one codebase:

| Window | Entry | Role |
|--------|--------|------|
| `main` | `app/WidgetShell` | Hub app (connections, mail, settings) |
| `shell` | `shell/DesktopShell` | Top overlay — Dynamic Island, menubar, dock |
| `pin` | `widgets/DesktopWidgets` | Desktop widget layer |

Import paths use the `@/` alias (`src/*`).

## Source layout

```
src/
├── shell/                      # Shell overlay (primary UX)
│   ├── dynamic-island/         # ★ Dynamic Island — core component
│   │   ├── components/         # Hub + idle surfaces (dual-layer UI)
│   │   ├── hooks/              # Hover hysteresis, native hit-zone sync
│   │   ├── lib/                # Activity resolution, island hints
│   │   ├── styles/             # Motion / spring CSS
│   │   └── index.ts
│   ├── menubar/                # Mac-style menu bar + island host
│   ├── dock/                   # Bottom dock + now-playing
│   ├── control-center/         # Wi‑Fi, brightness, volume panels
│   ├── agent/                  # Voice agent + automation decisions
│   ├── notifications/          # System notification badges
│   ├── media/                  # Media session helpers
│   ├── hooks/                  # Shell-wide hooks (stats stream, top bar)
│   ├── styles/shell-chrome.css # Menubar, dock, shared chrome
│   ├── DesktopShell.tsx
│   └── index.ts                # Public shell API
│
├── widgets/                    # Pin-window widget system
│   ├── catalog/                # Gallery entries + module metadata
│   ├── layout/                 # Grid math, default layout, persistence hook
│   ├── state/                  # Desktop data + chrome state hooks
│   ├── tiles/                  # One file per tile type (Clock, Power, …)
│   ├── ui/                     # Gallery, panel, edit controls, renderers
│   ├── types.ts                # Widget/tile/layout types
│   ├── DesktopWidgets.tsx
│   └── index.ts
│
├── app/                        # Hub window shell
├── modules/                    # Hub feature modules (Mail, Music, …)
├── components/                 # Shared UI (NativeChrome, TvStage, …)
├── lib/                        # Cross-cutting API, types, utilities
└── pin/                        # Pin window bootstrap
```

## Module boundaries

| Concern | Location | Notes |
|---------|----------|-------|
| Island UI & motion | `shell/dynamic-island/` | Keep all island logic here |
| Native click capture | `src-tauri/src/native.rs` + `island-hint.ts` | Hint rects must track CSS transitions |
| New widget type | `widgets/tiles/` + `widgets/catalog/widgetCatalog.ts` | Tile + gallery entry |
| Shared types / API | `lib/types.ts`, `lib/api.ts` | No UI in `lib/` |
| Hub features | `modules/` | Separate from shell/widgets |

Each subfolder exposes a barrel `index.ts`. Import from the barrel when crossing module boundaries:

```ts
import { DynamicIslandHub, useIslandHover } from "@/shell/dynamic-island";
import { MODULE_CATALOG, createContainer } from "@/widgets";
```

## Dynamic Island

The island is the architectural center of the shell:

- **`useIslandHover`** — cursor tracking with ~180ms collapse hysteresis
- **`useIslandHint`** — syncs native click-capture rect with pill layout (`transitionend` aware)
- **Dual-layer UI** — compact + expanded surfaces stay mounted; CSS crossfades avoid layout pop
- **Spring motion** — `cubic-bezier(0.32, 0.72, 0, 1)` ~480ms in `dynamic-island.css`

## Scaling guidelines

When a feature grows large, split by responsibility—not by file count:

1. **New shell surface** → new folder under `shell/` with `components/`, `hooks/`, optional `lib/`, and `index.ts`.
2. **New widget** → one tile in `widgets/tiles/`, register in `widgetCatalog.ts`.
3. **Shared logic** → `lib/` only if used by 2+ top-level areas; otherwise keep it in the feature folder.
4. **Styles** → co-locate with the feature (`shell/dynamic-island/styles/`). Add to `shell-chrome.css` only for cross-cutting chrome.
5. **Avoid** `desktop/` or flat `src/` dumps—extend the existing tree.

## Rust (native)

| File | Role |
|------|------|
| `src-tauri/src/native.rs` | Island peek band, expanded hit zones |
| `src-tauri/src/pin.rs` | Pin viewport ↔ screen coordinate mapping |

Restart `npm run tauri dev` after native changes.
