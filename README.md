# Desktop Hub

A macOS-style desktop for Windows, written in Rust. A taskbar with live chips, a notch
"island" at the top of the screen, desktop widgets and Momo, a little red panda: all drawn
natively with Direct2D and DirectComposition (no web views), so it stays light.

![The taskbar, the island and the desktop](docs/screenshots/desktop.png)

▶ **[Watch the 90-second demo](docs/demo.mp4)**: how it starts, the taskbar and island, the
bar moving with the music, themes, widgets, dragging things off the taskbar, and windows
shrinking into their icon.

## What's in it

**Everything, and how each part works: [docs/FEATURES.md](docs/FEATURES.md).** In short:

- **Taskbar**: your apps, a Start menu with folders and search, a music chip, and live chips
  (CPU, weather, world clocks, Spotify, WhatsApp, Telegram, Snapchat, Messenger, Instagram,
  Claude usage and more than 100 others). Twelve themes, including a clear **Glass** theme:
  the bar, the island and the menus turn see-through and show your wallpaper, frosted.
- **Music that moves with the song**: the island's bars, the taskbar's wave and glow and the
  music widgets listen to what's playing (on the PC, nothing recorded or sent) from bass to
  treble: loud songs stand tall, quiet ones stay low, the glow pulses on the kick drum. Pull
  the music chip off the bar to get a floating player.
- **Any player**: Spotify and other music apps come first; music from YouTube and other sites
  shows the real song and artist (no "Official Video" or "VEVO"), with lyrics. When Spotify
  plays on your phone, the island offers to bring it to the PC.
- **The island**: a notch at the top showing what's playing (with live lyrics), messages,
  downloads and devices you plug in. Its colour is yours to pick: black, the colours of the
  album that's playing (changing with each song), the same as the bar, clear glass, or one of
  several colours (taskbar settings → **Island**).
- **Desktop widgets**: more than 200, from clocks and calendars to system stats, notes and
  app widgets. Right-click a widget to edit: move, resize, remove, and turn its glass
  background on or off (**BG**), one widget at a time.
- **Windows that grow out of the taskbar**: minimizing shrinks a window into its icon;
  restoring grows it back out.
- **Drag an app off the taskbar** to put it on the desktop. A **Recycle Bin** sits on the
  bar: drop files on it, click to open, right-click to empty.
- **Notification center** (Ctrl+Alt+N): everything waiting, grouped by app; open, clear one
  app's or all. Calls (WhatsApp, Teams…) ring in the island with Answer and Decline.
- **Spotlight** (Alt+Space): apps, windows, games, files, a calculator, commands, and your
  **clipboard history** (Ctrl+Alt+V or "clip": the last 40 texts you copied, memory only,
  password managers' copies skipped).
- **See-through windows** (Ctrl+Alt+T): make the app in front 90, 80 or 70 % see-through;
  each app keeps its choice.
- **Earbuds and Bluetooth**: batteries (AirPods included), low-battery alerts, switch the
  sound between outputs, connect and disconnect from the quick settings.
- **Screen recording** with the PC's sound, from the island or Spotlight.
- **Packs of widgets**: anime and manga (AniList, new episodes and chapters), design
  (palette from the screen, contrast, a ruler), gaming (every launcher's library, play time,
  free games, an in-game overlay, clips, a game boost) and game dev (build watcher, git,
  playtest notes).
- **Wallpapers**: a picture, or a folder that changes every hour (Hub → Settings, or the
  Wallpaper widget); your old one is always kept. Photo and slideshow widgets take pictures
  straight from File Explorer.
- **Looks**: save your taskbar style, widgets and wallpaper as one `.dhlook` file to keep or
  share, or pick a ready-made one (Midnight, Frost, Sakura, Ocean, Desert).
- **Your way**: Hub → Settings has every shortcut (change or turn off), the taskbar's screen
  (main, a chosen one, or following the mouse), start with Windows, backup and restore of
  your whole setup, and a welcome tour.
- **Updates itself**: a new version shows "Update ready" in the island; one click installs it.
- **Light**: around 170–210 MB of its own memory (50–60 MB in RAM when idle); things it
  only needs now and then (notifications, news feeds) run in short helper runs that end.
- **Momo**: a pixel-art red panda who lives on your desktop and reacts to what you do. See
  [Momo](#momo-the-desktop-pet) below.

| | |
|---|---|
| ![Taskbar](docs/screenshots/taskbar.png) | ![Island](docs/screenshots/island.png) |

## Install

1. Download the latest `Desktop-Hub_…_x64-setup.exe` from the
   [Releases page](https://github.com/Myahse/desktop-hub/releases/latest) and run it.
2. Open **Desktop Hub** and click **Enable widgets** (or start it with `--desktop`, below).
   The welcome tour shows the main things in a minute.

Windows 10/11, 64-bit. After that it updates itself: "Update ready" appears in the island.
Your wallpaper stays as it is unless you change it with Desktop Hub (and then your old one is
kept); the Windows taskbar comes back when you leave desktop mode.

### Start it with Windows

Turn on **Start with Windows** in Hub → Settings (or the taskbar settings). Or, from a copy of
this repository, the `scripts/startup.ps1` script adds a shortcut to your Startup folder that opens Desktop Hub
straight into desktop mode when you sign in (no admin rights, nothing else changed):

```powershell
.\scripts\startup.ps1           # turn it on
.\scripts\startup.ps1 -Status   # is it on?
.\scripts\startup.ps1 -Remove   # turn it off
```

If PowerShell refuses to run scripts, run it once like this instead:

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\startup.ps1
```

## Momo, the desktop pet

Momo is a small red panda who lives on your desktop: he walks along the taskbar and your
windows, naps when you're away, dances to your music, runs over when a message comes in,
hides in folder windows, and lets you pick him up and throw him. He's his own little app
(`momo-pet/`, installed next to Desktop Hub), and Desktop Hub tells him what's going on.

**Let him out**

1. Be in desktop mode.
2. Click the taskbar's Start button and choose **Add widgets** (or right-click any widget,
   then **＋ Add widgets**).
3. Open the **Fun** category and add the **Shijima** widget.
4. Click **Let them out** on the widget. Click **Put away** to send him back.

Once out, he comes back by himself whenever desktop mode starts. Right-click him for his
menu (wave, jump, dance, hide and seek, nap, guitar, about him…). While you play a game he
tucks himself away.

**Give him a brain (optional).** Momo can chat, take notes and remind you. He thinks on
your own PC with [Ollama](https://ollama.com), so nothing you say or see leaves your
computer, and there's no account or cost. He sets it up himself:

- Right-click Momo → **Give Momo a brain…** (or just chat with him: he offers, you type
  *yes*).
- If the engine his brain runs in (Ollama) isn't there, he downloads and installs it
  quietly himself: no windows, no tray icon, nothing starting with Windows. If it's
  installed but asleep, he wakes it hidden whenever you talk to him.
- He downloads a model that fits the PC (qwen3:8b, about 5 GB, with 16 GB of RAM;
  qwen3:4b, 2.5 GB, with 8 GB; qwen3:1.7b below that), showing the progress in his
  bubble. A dropped download picks up where it stopped.

By hand instead: install Ollama, then `ollama pull qwen3:8b`.

Without Ollama he's still a pet: he walks, plays and reacts, and tells you how to give him
a brain if you try to chat.

More about how he's made and what he notices: [`momo-pet/README.md`](momo-pet/README.md).

## Build from source

You need Node.js 18+, Rust (stable) and the Visual Studio C++ Build Tools.

```powershell
cd momo-pet; cargo build --release; cd ..    # Momo, bundled into the installer
npm install
npm run tauri build -- --bundles nsis
```

The installer ends up in `src-tauri/target/release/bundle/nsis/`. For development,
`npm run tauri dev` runs it straight from the source.

## Layout

- `src-tauri/src/native_bar`: the taskbar, its popovers, the island, the music glow and wave
- `src-tauri/src/native_desk`: desktop widgets and the widget gallery
- `src-tauri/src/native_hub`: the Hub window
- `momo-pet`: Momo, the desktop pet (his own Rust app); `src-tauri/src/pet.rs` and
  `src-tauri/src/momo_link.rs` start him and talk to him
- `archive/web-ui`: the old React interface (no longer used)

Everything is stored on your PC (`%APPDATA%\com.widgetdesktop.app`).
