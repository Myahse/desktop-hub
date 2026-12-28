# Momo pet

Momo, the red panda, living on the Windows desktop. A small native Rust app (no web page
inside): one see-through, always-on-top window that walks around with him.

- **Your Momo**: the red panda from your own pixel art (`art/reference/momo_ref.gif` and
  `momo_sheet.webp`), rebuilt on a clean pixel grid (80 × 72 frames, one colour per pixel), shown
  at a whole-number zoom (×2) so every pixel stays sharp.
- **Lives on the desktop**: walks along the taskbar, idles and breathes, blinks, waves when your
  pointer comes close, chases it when it zooms by low, loves being petted (pointer resting on
  him), hops, dances, naps when you are away (click to wake him).
- **Has a personality**: curious, playful, shy, lazy and cuddly, rolled once and then kept in
  `%APPDATA%\MomoPet\soul.json`, plus moods (energy, boredom, how much he loves you) and
  memories (pets, songs, hides, climbs). Right-click > *About Momo...* shows them.
- **Grab him**: left-drag to carry him, let go to throw him (he tumbles, bonks the screen edges,
  goes dizzy after a big fall). Right-click: Wave / Jump / Dance / Hide and seek / Nap / About / Quit.

### What he notices (`src/senses.rs`)

Only *looks*: never touches other apps, never reads what you type (only that keys go down).

| What happens | What Momo does |
|---|---|
| Windows that are not maximized | every visible window top is a place to go: he jumps up to low ones, climbs up the side of high ones, plans a way through several windows, hops down, rides along when you drag one, falls with a fright when it closes |
| A folder window (File Explorer) | his hiding place: goes *inside* (behind it), creeps around in there, peeks out from different spots; the shy ones duck when the pointer comes close; comes out over the top or drops out from under the window; click him to find him |
| No folder around, he is bored, you are taking a short break | now and then (at most every 15 min) **opens a folder himself** (Pictures, Desktop or Downloads), sets it down low next to him, hides in it, and closes it again when he leaves (unless you used it). Right-click > *Momo may open folders* turns this off |
| You open Spotify (or another music app) | gets excited: surprised, happy, a little dance; runs over to dance on its window when it is not maximized |
| Music playing | hears it, bops on the beats, dances (on top of the music app's window when it is visible) |
| A video (YouTube, Netflix, Twitch, VLC...) | goes to sit on top of it and watches |
| You type | comes to sit on the line you are typing (apps that show their text cursor, like Notepad); in other apps (Claude, browsers...) on top of the box you type in, found with Windows accessibility (only where it is, never its text, never a password box), climbing up the app when it is high; cheers when you press Enter |
| Desktop Hub's search bar opens | hops over and sits on it while it is open |
| The power cord, a low or full battery, the network going or coming back, a processor busy for long, a new hour, something copied | reacts with a little scene of his own (`src/life.rs`; he only knows *that* you copied, never what) |
| A finished download | its icon falls from the sky and he catches it in his box |
| Nothing at all | finds something to do: sweeps, codes, fishes, gardens, blows bubbles, flies a kite, does magic, looks at the stars at night... (`src/fx.rs`) |
| Desktop Hub's widgets | climbs onto the ones no window covers, plays a little or sits and watches |
| A new message (unread count going up in WhatsApp, Telegram, Discord, Gmail tabs... even minimized) or a Windows notification | gets a surprise and rushes over to it |
| You switch app / the page changes | comes to sniff the new window / looks around |
| You go away, night | gets sleepy, naps; wakes up when you come back |

Debug: set `MOMO_DEBUG=1` and run the debug exe to print what he senses and what he is doing,
once a second, to the console.

## Momo the assistant (`src/brain.rs`, `mind.rs`, `talk.rs`, `when.rs`, `eyes.rs`, `notes.rs`, `chat.rs`)

Everything stays on this PC: his brain is a small model of our own, trained from nothing for him and
built into the exe (`src/momo.brain`, about 2 MB). No other app, no download, no internet. It reads one
English or French sentence and says what you want and which words are the thing, the place, the new
name, what to note and when; plain code does the rest.

**Talking** (`src/banter.rs`): when the writing brain is there (a one-time 1.2 GB download, also used to
fix your writing; "learn to talk" asks for it), he answers what is no order with it: about 3 seconds, on
the processor, nothing leaves the PC. It has no hands: only the code above ever does something, and
sentences where it claims to have done something are dropped. What you say about your life is kept in
`%APPDATA%\MomoPet\told.json` (the last 40, nothing that looks like a secret); "what do you know about me"
shows it, "forget what I told you" or *Clear chat* erases it. He gets only what
has to do with your sentence, never the whole talk: with more he mixes things up. Answers that repeat,
echo you or make no sense are thrown away and he tries once more. Names, dates and numbers he offers to look up.

**How it is made** (`brain/`): `sentences.py` makes up training sentences, `train.py` trains (two small
GRU layers over pieces of words) and writes `momo.brain`, `exam.txt` is 221 sentences written by hand
that are never trained on; `cargo test` makes the Rust side pass that same exam. To train it again:
`pip install torch numpy`, then `python train.py` in `brain/` (`python train.py 2000 --on` goes on from the last training).
`exam3.txt` holds the newer orders: closing apps, the web, the screen, the PC itself, "put it in there".

**Around the model**: `src/pc.rs` closes apps, searches the web, and does brightness, dark mode, the
bin, sleep, restart and shutdown (what can't be taken back waits for a yes). `src/order.rs` cuts a
sentence into several orders, knows "again" and "same for ...", and keeps the words you teach him in
`%APPDATA%\MomoPet\learned.json`.

- **Talk to him**: click Momo (or right-click > *Talk to Momo...*). A small light pill opens beside
  him; type, Enter sends, and his answer takes the place of your line. Type again to answer him, Up and
  Down go back through the talk, Ctrl+C copies what he said, Esc closes (it also goes away by itself
  once you work elsewhere). `src/chat.rs` (keyboard), `Pill` in `src/glass.rs` (the look). He sits down with his glasses while you talk. Ask him to
  remember something or to remind you ("remind me to call Sam tomorrow at 6") and he writes it down.
  Tell him a note is done and he crosses it off. Type `notes` to see them all.
  Your talk with him is kept in `%APPDATA%\MomoPet\chat.json` (last 40 lines).
- **He talks out loud** (right-click > *Momo talks out loud*, off until you turn it on, `src/voice.rs`):
  his chat answers and reminders are spoken with Windows' own offline voices (SAPI), a female voice in
  the language of the answer when one is installed (here: Zira for English, Hortense for French),
  pitched up a little; he nods his head (`bop`) while he speaks. Typing, Esc or closing the pill stops him.
- **He does things with your files, and you see him do it** (`src/tasks.rs`, `hands.rs`, `errand.rs`):
  "move report.pdf to Documents", "zip the folder School", "copy, rename, unzip, delete, find, open...",
  "create a folder Taxes on my desktop", in English or French, typed, spoken or from Desktop Hub's
  "Ask Momo". Both folders open side by side, he runs over to the file, takes it (its own Windows icon,
  on his head), carries it across and puts it down: that is when it really moves. For a zip he jumps on it
  until it is one. Then the folders close again (unless you used them).
  - The model only points at *your* words. It never sees your disk, notes, messages or
    screen for this, and never writes a path: plain code looks the files up, and names you never said are dropped.
  - He asks when several files fit, when he had to guess a name, before taking many things at once, before
    making a folder that isn't there, and always before the bin. Deleting is always the Recycle Bin.
  - Nothing is overwritten ("name (2)"). "undo" takes the last thing back, "stop" stops him.
  - Off limits: Windows, installed programs, app data, hidden and dot folders, and Desktop, Documents...
    themselves. Programs and scripts he only shows you, he doesn't start them.
  - Web pages can't reach his local port (connections that come from a page are refused).
- **Hold to talk**: hold the round mic button in his chat pill, speak, let go: Windows' offline
  dictation turns it into text, sent as if you typed it. The microphone is open only while you
  hold the button. On this PC the only installed recogniser is French (an English one comes with
  the English speech pack in Settings › Time & language › Speech); no recogniser: he says so.
- **What he works out without his model** (`src/knows.rs`, `src/capitals.txt`): what you told him
  ("what's my locker number?"), days until a date, world time (Windows' own time zones), units,
  capitals, a coin or a choice, and follow-ups ("and in Dubai?"). The weather and the song come from
  Desktop Hub (`{"do":"tell"}`). What he can't know he offers to look up on the web, after your yes.
- **What comes back** (`every` in notes.json: `day:1`, `on:4,0`, `month`, `year`, `min:120`), alarms
  ("wake me up at 7") and "snooze".
- **His memory page** (right-click > *What I remember...*, `src/memory.rs`): his notes with their
  time and kind; pick one to change its text or time (`YYYY-MM-DD HH:MM`, or just `18:30` for
  today), mark it done / not done, or delete it; write a new one with nothing picked; your recent
  talk with him, and *Clear chat*.
- **Around the computer** (`src/deeds.rs`): "timer 10 minutes" (it counts down on a sign over his head),
    "volume 40", "mute", "pause", "next song", "take a screenshot", "show the desktop", "lock my PC", "how is my PC".
    "Tidy my downloads" sorts the loose files into folders by kind, after your yes; "undo" puts them all back.
- **He looks after the PC** (`src/care.rs`; Desktop Hub does the looking and the closing, its `background.rs`):
  once a minute Desktop Hub sends which known apps sit in the background unused, and what works hard with no
  window. He brings it up at most every 2 hours (30 minutes when memory is nearly full), never in a game or
  video, and closes only after your yes. "No" is kept for a day (`leave` in notes.json).
- **He helps by himself** (`src/helps.rs`): a good morning with your day in it, one question about a
  reminder you may not have got to, and an offer to open what you open every day at about this hour
  (Desktop Hub counts that, `recent.rs`). Calm moments only; the right-click menu turns it off.
- **From words to hands** (`src/banter.rs`: `wants`, `go_on`): when no rule knows your sentence, the model picks one word
  from a fixed list (FIX, STRUCTURE, READ, ENHANCE...) and the code does that; it never acts by itself. "Do it" goes on
  with what was just said. `src/enhance.rs` is the picture enhancer: plain sums on the pixels, no model.
- **Curious about you** (`src/curious.rs`): every 5 seconds he looks at which app is in front and at its window title,
  nothing else. Private windows, chats, mail, unknown sites and titles about money, health, love or the law are left out
  (`PRIVATE`, `see`). After 12 minutes at one thing (or when a film or game is over) he may ask one question, in a calm
  moment and never during a call; each one you leave alone doubles the wait. Your answer goes into `told.json` and he
  comes back to it another day, once. Titles stay in memory, except the ones he says aloud in the chat (`chat.json`).
  "Stop asking" or the right-click menu ends it.
- **His character** (`character`, `tastes`, `shots` in `src/banter.rs`): the traits rolled once for `soul.json` also
  shape how he talks, what he likes and can't stand; being stroked, poked or insulted changes his mood for 15 minutes.
- **Little games** (`games` in `src/brain.rs`): hiding behind the taskbar (`Pet::below`, the canvas is cut at the
  floor), drawings on the desktop (`Doodle` in `src/flight.rs`), sulking (scene `sulk`).
- **Files in his hands** (`src/paws.rs`, `crafts.rs`, cards in `glass.rs`): drop files on him, a ring of
  choices opens. Pictures, sound, video, PDF and text recognition are Windows' own; the cut-out uses
  u2netp (Apache-2.0, `src/cutout.onnx`, inside the program) through Windows ML. Results are new files. A folder can also be
  tidied: he says what he would do and asks first (`tidy_this` in `src/tasks.rs`).
- **Study mode** (`src/study.rs`): he sits on a clock and closes what you chose to stay away from. It
  looks at the address and title of the window in front only while it runs. "Can I take a break?" has to
  be earned (`may_rest`): five minutes in which nothing is closed.
- **Writing and reading** (`src/letter.rs`, `page.rs`, `writer.rs`, `flight.rs`): the text of the window
  in front through UI Automation, only when you ask or say yes, never a password box; written back as
  one paste (the clipboard is given back). The model is Qwen3.5 2B (Apache-2.0) run by llama.cpp (MIT),
  fetched once after your yes into `%LOCALAPPDATA%\MomoPet\writer` and checked by its SHA-256; it runs
  only while he writes. Every answer is checked: names, numbers and the words themselves have to be
  yours, else he leaves the text alone.
- **What the Hub does for him** (`ws::ask_hub`, the Hub's `momo_do.rs`): Wi-Fi, Bluetooth, earbuds, games,
  songs and playlists. He sends `{"do":"play","id":7,...}` to the subscriber and gets `{"event":"did","id":7,...}` back.
- **Beside you while you code**: "teach me to code" opens Desktop Hub's Code window; `{"event":"code"}`
  makes him think along when you press *Ask Momo* there (the window itself reads the program).
- **Called from anywhere**: Desktop Hub's shortcut (Ctrl+Alt+A) sends `{"event":"call"}`; kept down, he listens.
- **He looks while you work** (right-click > *Momo reads my screen & messages*, off until you turn it on):
  every minute the new chat and mail notifications (WhatsApp, Telegram, Messenger, Discord, Outlook,
  Gmail..., also those Phone Link brings from your phone), every 3 minutes the window you are
  working in (Windows' own text recognition, `Windows.Media.Ocr`, nothing downloaded). Only *new*
  lines with a plan in them (a day, a time, "meeting", "demain", "rdv", "mañana"...) go to the model,
  which keeps those that read like a plan with a moment still to come. The raw text is never stored.
- **Never**: while you are away (no input for 90 s), while a game, a video or anything full screen is
  in front; never a window whose password box has the focus, password managers, sign-in, bank or
  private-browsing windows; lines that look like codes or passwords are dropped. One background
  thread at background priority.
- **Notes and reminders**: `%APPDATA%\MomoPet\notes.json`. At the right time he runs over, waves, and
  the reminder shows in his pill (without taking your keyboard); events get a heads-up 15 minutes
  before. Each new note and reminder also goes to Desktop Hub's dynamic island (below).

Test helpers: `--selftest --plan "move a to b" ...` prints what he makes of each sentence (`MOMO_HOME=<folder>`: on a
make-believe home, always use that when trying things out); `momo-pet.exe --selftest` (debug build) prints what his eyes read; `--selftest --voice` lists the voices and says two lines, `--listen-file x.wav` runs
dictation on a recording; `MOMO_SECOND=1` + `MOMO_PORT=47399` run a second Momo next to the real one.

## Run

```powershell
.\run.cmd            # build (debug) and start
.\run.cmd release    # small optimized exe: target\release\momo-pet.exe (and start it)
.\run.cmd build-release   # only build it
```

`run.cmd` loads the Visual Studio C++ build tools first (cargo does not find them on its own on
this PC). Only one Momo runs at a time.

## How he is made

| What | File |
|---|---|
| Your reference art | `art/reference/` |
| Rebuild a reference frame on a clean pixel grid (shared palette, one colour per pixel) | `art/pixel/trace.py` |
| Cut the sprite sheet into single sprites (background removed) | `art/pixel/sheet_cut.py` |
| Build every animation + `anim.json` (and the names the behaviour uses) | `art/pixel/build_anims.py` |
| Frames per animation | `art/anims/<name>/` |
| The app: window, mouse, drawing | `src/main.rs`, `src/draw.rs` |
| What he notices on the computer | `src/senses.rs` |
| His brain: personality, moods, goals, route through windows, physics | `src/pet.rs` |

Rebuild the frames (Python 3 with Pillow and NumPy):

```powershell
python art\pixel\build_anims.py     # also writes art/pixel/anims_preview.png
```

Animations: idle, blink, happy, walk, run, crouch / air / land (jump), sit, lie_down, sleep,
wave, play (paw), hurt. Extras drawn on top of your frames (never redrawing him, `art/pixel/extras.py`, eyes found
automatically in each frame): *bop* / *bop_cool* (nodding his head to the music, with or without
sunglasses), *guitar* / *guitar_cool* (strumming, nodding, notes coming out), *read* (round
glasses: when you type or watch a video), *dance* (your happy frames + nodding + notes),
*surprised* (head jerks up, a "!"), *love* (hearts, when petted), *dizzy* (stars going round),
*think* (a "?"), *teeter* (a drop of sweat at a window edge), *listen* (headphones, nodding),
*eat* (a bamboo snack), *coffee* (a steaming mug, keeping you company while you type).
Right-click > *Play guitar* / *Glasses on* / *Headphones* / *Bamboo snack* / *Coffee break*.
Transitions keep him coherent: *settle* (the landing frames: crouched
sideways -> sitting facing you) after every walk, *rise* (the same, backwards) before every
walk, *wake* (lying down, backwards), so he never snaps between side view and front view. Older experiments (code-drawn Momo) are in `art/pixel/momo.py`,
`hand.py`, `momo2.py`, unused.

## Talking to Momo (for widget_desktop)

Momo listens on a **local WebSocket: `ws://127.0.0.1:47321`** (this computer only).
Send one JSON object per text message; he answers `{"ok":true}` (or `{"ok":false,"error":...}`).

| Message | What he does |
|---|---|
| `{"event":"ping"}` | answers `{"ok":true,"pet":"momo"}` (is he running?) |
| `{"event":"wave"}` / `"hello"` / `"notify"` | waves |
| `{"event":"jump"}` | jumps |
| `{"event":"dance"}` | dances |
| `{"event":"hide"}` | goes to hide in a folder window (if one is open) |
| `{"event":"open_folder"}` | opens a folder and hides in it |
| `{"event":"guitar"}` / `"glasses"` / `"music"` / `"eat"` / `"coffee"` | guitar / glasses / headphones / bamboo snack / coffee |
| `{"event":"walk_to","x":1200}` | walks to that screen x (physical pixels) |
| `{"event":"drop"}` | falls from above (fun for "look here") |
| `{"event":"clothes","on":true}` | puts his Christmas clothes on (`false`: off; without `on`: by themselves from 1 December to 6 January) |
| `{"event":"quit"}` | closes the pet |
| `{"event":"say","text":"remind me to call Sam at 6"}` | opens his chat pill (without taking the keyboard) and answers that line as if you typed it |
| `{"event":"ask","text":"what do I have tomorrow?"}` | answers like a chat line, without opening the pill; the answer (first two sentences) goes to the island as `{"island":{"title":"Momo","body":"...","icon":"momo"}}` and into the saved chat |
| `{"event":"note","text":"call the plumber friday 9am"}` | the model reads the time and he keeps it as a note; confirmed to the island as `{"island":{"title":"Momo noted","body":"call the plumber — Fri 25 Dec 9:00","icon":"note"}}` |
| `{"event":"memory"}` | opens his memory page |
| `{"event":"subscribe"}` | from then on, that connection carries Momo's notes and reminders **to you**: `{"island":{"title":"Momo noted","body":"Dinner with Sam (tomorrow 19:00)","icon":"note"}}` (icon: `note`, `calendar`, `bell`), and a ping every 25 s |

Sent by **widget_desktop** (`src-tauri/src/momo_link.rs`, hooked in `native_bar/imp/island.rs`):

| widget_desktop sees | Message | Momo |
|---|---|---|
| a new notification (badge going up, feed note) | `notify` | surprise "!", waves |
| a USB device plugged in | `usb` | "!", "?", sniffs |
| a download finished | `download_done` | happy, hearts |
| the track changed | `new_song` | sits down, headphones, nods |
| a game started / ended | `game_start` / `game_over` | disappears completely while you play (never over your game) / comes back, wakes, waves |

widget_desktop subscribes (`momo_link::listen`, started with the island's feeds) and shows Momo's
notes and reminders as island notes (`notch_toast`).

The link never blocks widget_desktop: a background thread sends, and if Momo is not running
the events are dropped (it tries again every 5 s). No extra dependency (tiny WebSocket client).

Quick test from PowerShell 7:

```powershell
$ws=[System.Net.WebSockets.ClientWebSocket]::new(); $ws.ConnectAsync([uri]"ws://127.0.0.1:47321",[Threading.CancellationToken]::None).Wait(); $b=[Text.Encoding]::UTF8.GetBytes('{"event":"wave"}'); $ws.SendAsync($b,'Text',$true,[Threading.CancellationToken]::None).Wait()
```

From widget_desktop (Rust, Tauri side), with the `tungstenite` crate:

```rust
// fire-and-forget: ignore errors when Momo is not running
fn tell_momo(event: &str) {
    if let Ok((mut ws, _)) = tungstenite::connect("ws://127.0.0.1:47321") {
        let _ = ws.send(tungstenite::Message::text(format!(r#"{{"event":"{event}"}}"#)));
        let _ = ws.close(None);
    }
}
// e.g. tell_momo("notify") when a reminder fires, tell_momo("dance") when Spotify starts.
```

Or from the React side: `new WebSocket("ws://127.0.0.1:47321")` and `ws.send(JSON.stringify({event:"wave"}))`.
For many events, keep one connection open instead of connecting each time.
