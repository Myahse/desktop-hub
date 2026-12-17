# Desktop Hub

A lightweight always-on Windows desktop companion built with **Tauri 2 + React**.

Landscape **TV-style** window: News / Topics / Morning Brief play as an image-first channel (hero stage + thumbnail strip + auto-rotate).

Modules:

- **Morning Brief** — today’s birthdays/events, overnight topic digests, pinned notes
- **News** — RSS feeds with background refresh
- **Topic Watch** — set subjects overnight; continuous Google News RSS polling
- **YouTube** — connected liked/popular videos with embedded player
- **Mail** — Gmail + Outlook inbox preview
- **Notes** — quick notes, checklists, pin-to-brief
- **Music** — Spotify remote control + local folder player
- **Events & Reminders** — birthdays, events, reminders with OS notifications
- **Connect** — OAuth links for Spotify, YouTube, Gmail, Outlook
- **Ambient** — once activated, reacts on the desktop (wallpaper wash) and keyboard RGB via OpenRGB

## Desktop pin widget

1. In the main Hub top bar, pick **News / Mail / YouTube / Spotify**.
2. Toggle **Notify** if you want Windows notifications.
3. Click **Pin to desktop** — a compact always-on-top widget opens (also via tray → **Pin widget**).
4. On the pin itself you can switch the displayed source anytime.

The pin shows live content for the selected source and can alert you on new mail, news, or track changes.

## Ambient desktop + keyboard lighting

1. Install [OpenRGB](https://openrgb.org/) and enable **SDK Server** (default `127.0.0.1:6742`).
2. Close conflicting vendor RGB software if devices don’t appear.
3. Open the **Ambient** channel → **Activate**.
4. Keep **Keyboard lighting** / **Desktop wallpaper wash** on as you like.

While Ambient is ON:
- Spotify album art tints keyboard + wallpaper
- Unread mail pulses a warm alert color
- Reminders / channel switches trigger short color reactions

## Connect accounts (OAuth)

1. Open the **Connect** channel.
2. Copy the shown Redirect URI: `http://127.0.0.1:17843/callback`
3. Create developer apps and paste Client IDs (and secrets if required):
   - **Spotify** → [developer.spotify.com/dashboard](https://developer.spotify.com/dashboard)
   - **YouTube / Gmail** → Google Cloud Console (Desktop OAuth client; enable YouTube Data API and/or Gmail API)
   - **Outlook** → Azure App registration (public client / mobile & desktop redirect), permission `Mail.Read`
4. Click **Connect** — browser login opens; tokens stay on this PC (PKCE).

Spotify playback control needs an active Spotify device (desktop/mobile app already playing or open).

## Requirements

- Node.js 18+
- Rust (stable) + Visual Studio C++ Build Tools (Windows)

## Run

```bash
npm install
npm run tauri dev
```

Build a release installer:

```bash
npm run tauri build
```

## Usage tips

- Closing the window hides to the **system tray** (left-click tray icon to show/hide).
- Tray menu: Show, Hide, Pause polling, Quit.
- First open each day defaults to **Morning Brief**; press **Got it** to dismiss until tomorrow.
- Add Topic Watch subjects at night; digests appear in the morning brief after overnight polls.
- Music needs a local folder — Spotify/YouTube can be plugged in later via the player interface.

## Project layout

```
src/                 React UI (modules + shell)
src-tauri/src/       Rust: SQLite, RSS poller, tray, reminders
```

## Extending

Add a new module under `src/modules`, register it in `ModuleSwitcher` + `WidgetShell`, and expose any Rust commands from `src-tauri/src/commands.rs`.
