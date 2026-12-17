# Desktop Hub

A macOS-style desktop for Windows, written in Rust. A taskbar with live chips, a notch
"island" at the top of the screen, desktop widgets and little desktop mascots: all drawn
natively with Direct2D and DirectComposition (no web views), so it stays light.

![The taskbar, the island and the desktop](docs/screenshots/desktop.png)

▶ **[Watch the 90-second demo](docs/demo.mp4)**: how it starts, the taskbar and island, the
bar moving with the music, themes, widgets, dragging things off the taskbar, and windows
shrinking into their icon.

## What's in it

- **Taskbar**: your apps, a Start menu with folders and search, a music chip, and live chips
  (CPU, weather, world clocks, Spotify, WhatsApp, Telegram, Snapchat, Messenger, Instagram,
  Claude usage and more than 100 others). Themes include a frosted **Glass** theme.
- **Music that moves**: while something plays, the bar ripples with the song and glows in
  the cover's colours. Pull the music chip off the bar to get a floating player.
- **The island**: a notch at the top showing what's playing (with live lyrics), messages,
  downloads and devices you plug in.
- **Desktop widgets**: more than 200, from clocks and calendars to system stats, notes and
  app widgets. Right-click a widget to edit: move, resize, remove, and turn its glass
  background on or off (**BG**), one widget at a time.
- **Windows that grow out of the taskbar**: minimizing shrinks a window into its icon;
  restoring grows it back out.
- **Drag an app off the taskbar** to put it on the desktop.
- **Shijima**: desktop mascots (Momo the red panda comes with it), compatible with
  Shimeji-ee and Shijima-Qt mascots. See [Shijima](#shijima-desktop-mascots) below.

| | |
|---|---|
| ![Taskbar](docs/screenshots/taskbar.png) | ![Island](docs/screenshots/island.png) |

## Install

1. Download `Desktop-Hub_0.1.0_x64-setup.exe` from the
   [Releases page](https://github.com/Myahse/desktop-hub/releases) and run it.
2. Open **Desktop Hub** and click **Enable widgets** (or start it with `--desktop`, below).

Windows 10/11, 64-bit. Your wallpaper stays as it is; the Windows taskbar comes back when you
leave desktop mode.

### Start it with Windows

The `scripts/startup.ps1` script adds a shortcut to your Startup folder that opens Desktop Hub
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

## Shijima (desktop mascots)

Momo, a small red panda, walks along your windows and the taskbar, sits, climbs and naps.

**Turn it on**

1. Be in desktop mode.
2. Click the taskbar's Start button and choose **Add widgets** (or right-click any widget,
   then **＋ Add widgets**).
3. Open the **Fun** category and add the **Shijima** widget.
4. Click **Let them out** on the widget. Click **Put away** to send them back.

**Add other mascots**

Any Shimeji-ee or Shijima-Qt mascot works:

1. Open `%APPDATA%\com.widgetdesktop.app\shimeji` (paste it in File Explorer's address bar).
2. Copy the mascot's folder there. It must contain its pictures (`shime1.png`, `shime2.png`, …,
   in the folder or in an `img` subfolder) and a `conf` folder with `actions.xml` and
   `behaviors.xml`.
3. Click **Put away**, then **Let them out** on the Shijima widget: every mascot in the folder
   comes out.

Want to draw your own? `assets/shimeji/template` has a guide and a frame-by-frame template.

## Build from source

You need Node.js 18+, Rust (stable) and the Visual Studio C++ Build Tools.

```powershell
npm install
npm run tauri build -- --bundles nsis
```

The installer ends up in `src-tauri/target/release/bundle/nsis/`. For development,
`npm run tauri dev` runs it straight from the source.

## Layout

- `src-tauri/src/native_bar`: the taskbar, its popovers, the island, the music glow and wave
- `src-tauri/src/native_desk`: desktop widgets and the widget gallery
- `src-tauri/src/native_hub`: the Hub window
- `src-tauri/src/shimeji`: the mascot engine
- `archive/web-ui`: the old React interface (no longer used)

Everything is stored on your PC (`%APPDATA%\com.widgetdesktop.app`).
