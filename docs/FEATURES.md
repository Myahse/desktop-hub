# Desktop Hub: everything it does, and how

Desktop Hub replaces the Windows desktop with a macOS-style one: a floating taskbar, a
"dynamic island" at the top of the screen, desktop widgets, and Momo, a pet in a red panda outfit who
lives on your desktop. Everything is native Rust (Direct2D / DirectComposition), with no
web views, so it stays light. Your wallpaper is never changed.

Turn it on: open **Desktop Hub** → **Enable widgets**, or start it with `--desktop`.

---

## The taskbar

| Feature | How it works |
|---|---|
| **Apps** | Your open and pinned apps. Click to open or switch, hover for live window previews. |
| **Window animation** | Minimizing shrinks a window into its icon; restoring grows it back out. |
| **Drag an app off** | Drag an icon out of the bar onto the desktop: it glides into place as a desktop tile. Removed apps can be added back in settings. |
| **Start menu** | Apps in folders, search, and buttons at the bottom (Add widgets, Taskbar settings, lock, sleep, power). |
| **Music chip** | What's playing, with controls. Pull it off the bar to get a floating mini player. |
| **Music that moves** | While music plays, the whole bar ripples with the song and glows in the album's colours. |
| **Live chips** | More than 100: CPU, memory, GPU, weather, world clocks, Spotify, WhatsApp, Telegram, Snapchat, Messenger, Instagram, Claude usage… |
| **Message cards** | A new message pops a card you can reply from. Swipe it up, scroll up or wait 8 s to close it. |
| **Sound card** | Volume slider and the **outputs**: speakers, headphones, Bluetooth earbuds (with battery). Click one to play there, **Connect** a paired one, **×** to disconnect. |
| **Quick settings** | Wi-Fi, Bluetooth, airplane mode and more; volume and brightness; battery; a **Bluetooth** section with your devices, their batteries, connect/disconnect. |
| **Themes** | Twelve, including a clear **Glass** theme (see-through, frosted). Start button colours, three sizes, auto-hide. |
| **Work area** | Maximized windows stop above the bar; when the bar is hidden they fill the screen. |

**Settings:** Start → Taskbar settings (theme, Start colour, island colour, hot corners,
size, visibility, which chips are on the bar).

## Spotlight, all windows, hot corners

| Feature | How it works |
|---|---|
| **Spotlight** | **Alt+Space** opens a big search: apps, open windows, quick maths (`12*7`), websites, Windows search, the web, system commands (lock, sleep, restart, **record**). |
| **All windows** | Every open window laid out side by side, live. Click one to go to it, Esc to close. |
| **Hot corners** | Rest the pointer in a corner: top-left **all windows**, top-right **show desktop**, bottom-left **Start**, bottom-right **Spotlight**. Change each in Taskbar settings → Hot corners. Quiet during full-screen games and videos. |
| **Window snapping** | Windows' own Snap (kept on purpose). |

## The island (top of the screen)

Hover it to grow it; click it to open the player. Swipe up or scroll up on any notice to
close it.

| Shows | How it works |
|---|---|
| **Now playing** | Cover, song, artist, controls, live lyrics; a big player with vinyl and cassette pages. A button on the player moves the sound to the next output. |
| **Colours** | Black, the album's colours, the bar's theme, clear glass, or a colour (Taskbar settings → Island). |
| **Messages** | New notifications from your apps (and your phone through Phone Link). |
| **Calls** | WhatsApp, Phone Link, Teams… ring in the island with **Answer** and **Decline** (they press the real call buttons). |
| **Timer** | 5 / 15 / 25 minutes from the hover view (or the notch panel); a countdown ring, **+1 min**, **Cancel**, "Time's up". |
| **Focus** | The moon button: messages wait, and you get a summary when it ends ("3 messages · WhatsApp 2…"). Calls still ring. |
| **Volume & brightness** | A slider while you change them; with earbuds on, their icon and battery. |
| **Mic / camera / screen lights** | Orange, green and purple dots while an app uses them (Windows' own privacy record). |
| **Next meeting** | From Windows' calendar: "in 8 min", its time, a **Join** button for Teams / Zoom / Meet links, "Starting now". |
| **Weather** | Next to the date when you hover; "Rain in about 15 min"; a "Good morning" card once a day. Uses the weather chip's city, or Windows' location rounded to ~10 km. |
| **Clipboard** | "Copied" with the text; click it for the history. Password managers' copies are never shown. |
| **Charging** | A card with the battery filling when you plug in. |
| **Bluetooth devices** | A card when earbuds/headsets connect, with their battery (AirPods: left, right and case); a notice at 20% and 10%. |
| **Downloads, USB, games** | Download progress, devices plugged in or out, the game you're playing. |
| **Screen recording** | **Record** (hover view, or "record" in Spotlight): a red dot and the time while it records; click to stop. Saved as MP4 in `Videos\Desktop Hub` (video only for now). |
| **Ask Momo** | A button with Momo's face: ask him anything, start with `note:` to jot something down, or type `memory` for his memory page. |

The **notch panel** (the grid button on the open player) has tabs: Home, Clipboard,
Shelf, Note, Timer, Weather and Control.

## Desktop widgets

More than 200, from clocks and calendars to system stats, notes, app chips and fun ones.

| Feature | How it works |
|---|---|
| **Add** | Start → Add widgets, or right-click a widget → **＋ Add widgets**. |
| **Edit** | Right-click a widget: move, resize, remove, and a glass background on or off (**BG**) per widget. |
| **Widget sets** | **Work**, **Home**, **Gaming** in the edit bar: switching keeps your current widgets in their set and puts out the other set's. |
| **Desktop stacks** | Your Desktop folder's files in piles by type (Images, Documents, Videos…); click a pile to open it. |
| **Bluetooth devices** | Every connected device and its battery (AirPods: L, R, case). |

## Momo, the desktop pet

A small 3D character in a red panda outfit who walks on the taskbar and your windows, naps, dances to your
music, runs over when a message comes in, hides in folders, and can be picked up and
thrown. Turn him on with the **Shijima** widget → **Let them out**. He hides during games.

**His brain (his own, inside him):**

| Feature | How it works |
|---|---|
| **Chat** | Click him and type; he answers in the same small pill beside him. The chat is kept between restarts. |
| **Doing things** | Files, apps, web search, sound, music, brightness, dark mode, timers, sleep and more, also several in one sentence. He asks before anything that can't be taken back. |
| **Learning** | "When I say cinema, open Netflix". Kept on this PC. |
| **Practice while you're away** | After ten minutes alone, plugged in and with no game open, he goes over what you taught him so he understands sentences like it, and plays practice Zuma to look for better ways. He keeps something new only if his exams still go well, or if it wins again in new games. A quarter of an hour a day at most, on this PC only. Ask "what did you learn?", say "go practise", or switch it off in his right-click menu. |
| **Notes and reminders** | "Remind me to call Sam tomorrow at 6pm": he notes it and reminds you on time (beside him and on the island). |
| **Watching (opt-in)** | Reads new messages, emails and the screen every few minutes for plans and dates, and notes them. Switch it off in his right-click menu. Never reads password fields. |
| **Memory page** | Right-click → **What I remember…**: edit, finish or delete notes, clear the chat. |
| **Nudges** | After 1 h 40 of work without a break, he asks you to stretch. |

Nothing leaves your computer: Momo thinks with a small model of his own, made and trained for
him, inside the app. Nothing to install or download, no account, no internet.

## Light on the PC

- Memory: around 170 MB of its own and 50–60 MB in RAM while idle (0.3.1). Drawing surfaces are reused while windows animate instead of remade every frame; Direct2D's image cache is capped at 48 MB; images are decoded at most 1024 px; closing the Hub frees it entirely; GPU readers load only while a GPU number is shown; unused memory is handed back every minute.

About 2–3 % of one processor core when idle, 30 frames a second when only the music moves,
and every reader (notifications, devices, weather, calendar) runs only while it's needed.

## Testing switches

`LUCENT_PROBE_ISLAND=1` (each island card once), `LUCENT_PROBE_BT=1` (a Bluetooth connect
and a low-battery notice), `LUCENT_PROBE_REC=1` (a 6-second recording), `--desktop`
(start straight in desktop mode).

## New in 0.3.0

- **Music that really moves with the song**: the island's bars, the taskbar's wave and glow, the music popover and the desktop music widgets listen to what's playing (locally, only while music plays) and split it from bass to treble. Loud songs and instruments stand tall, quiet ones stay low, and the glow pulses on the kick drum. Earbuds lag a little: Hub → Settings → Screens → Music bars Earlier / Later lines it up.
- **Shortcuts** (Hub → Settings → Shortcuts): every shortcut in one place; click one to change it or switch it off. It tells you when another app already uses it.
- **Notification center** (Ctrl+Alt+N, Spotlight "notifications", or a hot corner): everything waiting, grouped by app; click one to open its app, clear an app's or clear all.
- **Looks** (Hub → Settings → Looks): save your taskbar style, widgets and wallpaper as one `.dhlook` file to keep or share, put one on, or pick a ready-made look (Midnight, Frost, Sakura, Ocean, Desert).
- **More than one screen**: the taskbar and island on the main screen, a chosen one, or following your mouse.

## New in 0.3.4 – 0.3.7

- **Pick pictures with File Explorer** in the Photo frame and Slideshow widgets (the folder button), and a **Wallpaper widget** (Design).
- **See-through windows**: Ctrl+Alt+T (or "see-through" in Spotlight) makes the app in front 90 / 80 / 70 % see-through, then solid again; each app keeps its choice (Hub → Settings → See-through windows). A fade, not a blur.
- **Clipboard history**: Ctrl+Alt+V, or "clip" in Spotlight: the last 40 texts you copied; pick one to copy it again. In memory only; password managers' copies are never kept.
- **Music from the browser** (YouTube…): "Artist - Song (Official Video)" by "ArtistVEVO" shows as Song by Artist, so the lyrics are found too. Music apps (Spotify…) come before browsers in the island.
- **Spotify on another device**: when Spotify plays on your phone and no sound reaches the PC, the island offers to play it here (opens Spotify's device list and picks this PC).

## New in 0.3.8

- **Remove the taskbar's music chip**: taskbar settings → chips → Music. The song stays in the island.
- **Desktop Hub really replaces the Windows taskbar**: when Windows shows its own taskbar or desktop icons again (Windows key, Explorer restarting), they are hidden again within a second.
- **One island**: the small island steps aside while its big panel is open.
- **Hot corners and the window overview** work on the screen your mouse is on.

## New in 0.3.9

- **Every open app shows on the taskbar**: apps built like Desktop Hub (Tauri) were left out; now they show, and any window marked "show on taskbar" always does.

## New in 0.3.10

- **Store apps everywhere**: apps installed from the Microsoft Store (ChatGPT, WhatsApp…) now show in the search bar, the Start menu and the app widgets, with their icons, and open from there.

## New in 0.3.11

- **Momo gets into your apps**: while you type, he finds the box you are typing in (Claude, browsers, most apps; only where it is, never what you type, never a password box) and climbs up to sit on it. He hops onto Desktop Hub's search bar when it opens, and climbs and plays on your desktop widgets.

## New in 0.3.12

- **Store apps show their own icon on the taskbar** (WhatsApp…), the same one the Windows Start menu uses.

## New in 0.3.13

- **Web apps show their own icon on the taskbar**: Snapchat, TikTok and other sites installed as apps through Edge or Chrome, and Windows Settings.

## New in 0.3.14

- **A living recycle bin** on the taskbar: the lid lifts when you point at it and opens wide when you drag files over it; drop them and their icon flies in before the bin gulps them down. Files deleted elsewhere drop in as a sheet of paper; emptying it shakes the papers out.
- **Dropping files on the recycle bin works**: they used to land on the shelf instead.

## New in 0.3.15

- **Learn with Momo in the Hub** (Hub → Learn): the Momo language app's streak, your words coming back for review and today's lesson (phrases, readings, meanings, tips), drawn natively; Call Momo and Start the lesson open the Momo app. Reads the app's learner id and profile, changes nothing.

## New in 0.3.16

- **Pick Wi-Fi and Bluetooth from the menu bar** (Quick settings): the Wi-Fi networks in range, to join with a click (a new one with a password opens Windows' Wi-Fi page to type it); Bluetooth devices open Windows' Bluetooth page, plus "Add a device".
- **Browser pages are no longer taken for music**: a browser tab only shows as media when it really plays sound (or you just paused it).

## New in 0.3.17

- **Open video pages are no longer shown as playing**: a browser tab's title only names what really plays.
- **No more freezes from the recycle bin**: it is read in the background (a sleeping or cloud drive could stall the taskbar), and a dropped file's icon comes from its type, without opening the file. If the taskbar ever gets stuck, Desktop Hub notes where in its log (boot.log).

## New in 0.3.18

- **Low-memory warning** in the island: when free RAM stays under 3 GB (a tenth of the RAM on smaller PCs), it says how much is left and which app uses the most; click it to free some. At most every 15 minutes, never over a full-screen app.

## New in 0.3.34

- **Send Momo off to learn**: say "I'm going, go learn" and he starts a minute after you leave, for up to half an hour,
  and tells you when you're back what came of it. "Learn Zuma" practises right away; "learn that my sister is called
  Anna" is noted, and he has it in mind when you talk.
- **Momo is more careful in Zuma**: he starts clearing the front earlier and builds smaller dominoes, and he practises
  with hands as unsure as in the real game.
- **Momo sees better in Zuma**: the puffs and dust of burst balls are no white balls any more, and his own shot flying by
  is no ball about to reach the hole.
- **Momo reads Wikipedia when you ask**: say "learn about volcanoes online". He tells you what he learned in simple words and
  answers questions about it later. Only that topic goes out; nothing about you does. If what he read doesn't say, he
  tells you and offers to look on Wikipedia instead of guessing.
- **Momo plays and learns while you use the PC**: he plays Zuma on behind your other windows, without touching your mouse or
  keyboard, and pauses it when he stops or a big game starts. "Go learn" now makes him practise for half an hour while you work.
- **Momo writes on WhatsApp for you**: say "tell Sam I'm late". He finds Sam in your own WhatsApp app, shows you the message
  and sends it only after your yes, every time. If there are two Sams he asks which one. He doesn't read your chats.
- **Momo's training room**: say "open your training room", or right-click him → Training room. Watch him play a practice
  game, see how he does in the same 60 test games day after day, what he has read, and switch his training on or off.
- **Momo reads on by himself**: once you have asked him to read about something, he reads a few more Wikipedia pages around
  it while he trains (three a day; six when you send him to learn), and tells you what he found. Only the title of a page
  goes out. "Stop reading by yourself" ends it.
- **Momo sends emails for you**: say "email Sam that I'm late". He asks for Sam's address the first time and remembers it on
  this PC, shows you the mail, and sends it from your Gmail only after your yes. Works with Brave, Chrome and Edge.
- **Momo plays Zuma to the very end**: he knows the secret space stage too, and says so when he sees no level he knows.
- **Momo keeps playing**: if something breaks while he plays Zuma, he picks the game up again by himself.
- **Momo's game diary**: while he plays Zuma he notes what he saw and shot, in words and numbers only (no pictures), for
  his last two games: `%LOCALAPPDATA%\MomoPet\zuma.txt` and `zuma-before.txt`. It stays on this PC.
- **oraimo SpaceBuds and BoomPop Pro**: new 3D pictures of the earbuds, their open case and the headphones.

## New in 0.3.33

- **A new Momo**: a new character in a red panda outfit, soft and alive. Every move is worked out live:
  breathing, blinking, looking at your pointer, squashing on landing, ears, hair and tail that swing and
  settle. Drawn by the processor alone, in half the memory of the old one.
- **Momo plays Broforce** (still learning: he does not win every level): with your own Broforce (Steam), say "play Broforce". He opens it with two small helper files of his next to the game (none of the game's files is changed; "remove your Broforce helper" takes them away). Choose the offline campaign and he does the rest: he picks missions on the world map, plans his way to the flags, climbs, sprints over wide holes, shoots, frees prisoners (he digs to one under the floor), runs from grenades, takes the helicopter, and remembers where he died. Say "train in Broforce", or press Broforce in his training room: he repeats the levels one by one, nothing is saved to your progress, the game goes behind your windows, and the room opens by itself and shows him live with his levels won, tries and prisoners freed. He never plays online. Press a key in the game or say "stop" to take over.
- **Momo plays Zuma**: with your own Zuma Deluxe (Steam), say "play Zuma". Start a level and he plays it, and the next ones too. When there is time he sets up dominoes: one shot, and group after group falls. He knows the special balls (bomb, slower, backwards, aim) and goes for the ones that give time.
  Click in the game, press Esc or say "stop" and it is your turn. He looks only at the game's window,
  and nothing leaves the PC.
- **Momo learns by himself**: while you're away he goes over what you taught him and practises Zuma. Ask "what did you learn?"
  and he tells you as it was, also when he found nothing better. Never during a game.
- **A bigger brain for Momo (optional)**: on a PC with a strong graphics card he can talk with a much larger model,
  still only on your PC. It steps aside as soon as a game runs. How to add it: `momo-pet/README.md`.
- **Momo rests when you're away**: even with music on, or a game controller plugged in.

## New in 0.3.32

- **Apps that were missing**: search and the app lists also find installed programs that have no Start
  menu entry (LocalSend, for example).

## New in 0.3.31

- **A bigger Code window**: seventy-eight steps now. Four new chapters (words, errors, lists, things
  with a name), and **Projects**: hangman, secret messages, the locked garden and noughts and crosses,
  each built piece by piece from your own program. A finished project can be opened in Free play to
  change it. *Step by step* goes back through a run, line by line, and shows what is in every box
  at that moment (F10 and Shift+F10). After three tries that don't work, Momo comes and says what he
  sees; after the hints, *Show me one way* shows an answer.
- **Momo talks better**: his answers fit what you just said, come a second or two sooner, and he
  brings up what you told him another day only when it has to do with it. "My cat broke my cup" is a
  story now, not a note to write down. (He is still a small model on your own PC: now and then he
  says something odd, more often in French.)
- **Livelier lyrics**: the words and pictures now hear the drum, the clap and the speed of the song
  apart: the whole picture sways with the beat, pushes on every hit, and leaps when the song breaks
  loose. Four new looks, nineteen in all: **Cubes** (a wall of cubes that pushes the words out),
  **City** (a skyline whose towers are the music's bars), **Cut-outs** (letters cut out of paper that
  hop on the beat) and **Echo** (one word, repeated, each row as tall as its part of the music).
- **Your devices as they look**: when AirPods or other earbuds connect, the island opens a card like
  on an iPhone, with a 3D picture of the earbuds and their case and the battery of each (left, right and
  case for AirPods). Also headphones, speakers, Xbox, PlayStation and Switch controllers, mice,
  keyboards, phones, pens and watches; Quick settings, the sound card and the Bluetooth widget show
  the same pictures. Another picture for a device: put it in `%APPDATA%\com.widgetdesktop.app\device-pictures`,
  named after a part of the device's name (`airpods pro.png`, and `airpods pro case.png` for the case),
  then restart Desktop Hub.
- **Lighter**: the taskbar draws itself again only when something on it changed. It could go on
  drawing sixty pictures a second for nothing (after a window preview, or with the mouse resting on an
  icon, or while it was hidden): fixed. While music plays, the resting island draws 25 a second instead of 60.

## New in 0.3.30

- **Momo is curious about you**: when you have been at something for a while, he may ask one short
  question about it ("Who gets to read "Letter to Dad"?"), and come back to your answer another day.
  He only sees the app and its window title, never what is in it or what you type. He leaves out
  private windows, mail, chats, websites he doesn't know, and titles about money, health, love or the
  law. Not during calls, games or films, and less often when you don't answer. Say "stop asking", or
  right-click him, and he stops.
- **He is somebody**: his own character shapes how he talks. He has tastes, moods and opinions, and may
  disagree with you. Ask him "what are you like?" or "what do you like?".

## New in 0.3.29

- **A simpler chat**: the big dark bubble is gone. Click Momo and one small light pill opens beside
  him: you type in it, and his answer comes in the same place. Hold the round button to speak. Up
  shows what was said before, Esc closes it, and it goes away by itself when you go on working.
- **Learn to code**: a new window, **Code**, teaches Python from zero. Forty small steps in eight
  chapters, from your first `print` to a guessing game and a quiz: a few plain words, an example,
  then your turn. Write in the editor (colours, line numbers, brackets that close themselves, undo),
  press Run or F5, and it checks by running your program, also with other things typed in. When
  something goes wrong it marks the line and says it in plain words. *Hint* helps a little at a
  time, *Ask Momo* reads your program and says what he sees, and he cheers when a step is right.
  *Free play* is a page of your own. Your programs run on this PC in an empty folder that is
  deleted afterwards, with limits on time and memory, and *Stop* ends them at once. It needs
  Python 3.8 or newer (free, python.org); without it, the window says where to get it. Open it from
  the Hub, Learn, the tray menu, by typing "code" in the search, or tell Momo "teach me to code".
- **Momo fixes your writing**: click in what you are writing (or mark a part) and tell him "fix my
  writing", or right-click him → *Fix my writing*. He shows his version first. *Use it*, and your
  words swirl off the page into him and come back right; Ctrl+Z brings the old ones back. Also
  "make it more formal", "friendlier", "shorter", "translate this to French". When you have been
  writing for a while and pause, he may ask if he should; he knows that you type, never what, until
  you say yes. Never in a password box. Bold text and links in the part he changes become plain.
- **He finds what matters to you**: on a long page, ask "what does this page say about Lux?", "what
  matters here?" (he goes by what you told him you like or play) or "sum up this page". You get a
  small card with only those lines; *Show me where* scrolls there and circles them.
- **His writing brain** is a one-time download of 1.2 GB (Qwen3.5 2B with llama.cpp), which he asks
  for the first time you need it. It works without internet, nothing you write leaves this PC, and
  it uses memory only for the seconds he is writing.
- **Files in his hands**: drop a picture, a video, a sound, a PDF or a folder on Momo, and choose:
  smaller, under 10 MB for Discord, cut out the background, read the text in it, another format,
  zip or unzip. A messy folder he can tidy: he says what goes where, and starts after
  your yes. You see before and after, with *Undo*. Your own file is never changed. Or just say
  "cut out cat.jpg".
- **Study mode**: "study for 25 minutes" and pick what distracts you. Momo sits on a little red
  clock and closes the social media, video or game you open meanwhile. Click the clock to stop. Ask
  "can I take a break?", and see if you have earned it. He adds up your day.
- **A real conversation**: with his writing brain on the PC, Momo talks about anything, in English
  or French, follows what you said before, and still does what you order in the middle of it. He
  remembers what you tell him about your life ("I have an interview on Friday") and may ask how it
  went. "What do you know about me?" shows it, "forget what I told you" erases it; it stays on this
  PC, and nothing that looks like a password is kept. Say "learn to talk" if he can't yet. He is a
  small brain: names, dates and numbers he offers to look up instead of guessing.
- **He does it instead of offering**: say it your way ("check my text on Word and fix it if needed",
  "my paragraphs are a mess") and he starts. "Read it" shows what he sees in your window, with
  *Fix it* and *Structure* right there. "Do it" or "yes" goes on with what you were talking about,
  and what he can't do, he says so.
- **Enhance a picture**: "enhance my picture" (he proposes your newest one) or drop it on him. Light,
  colours, grain and sharpness, and a small one becomes twice as big. Nothing is made up: what is
  really out of focus stays soft. Your own file is never changed.
- **He plays**: he sinks behind the taskbar with only his ears and eyes showing ("go hide"), draws a
  heart, a star, a flower, a sun or a house on the desktop ("draw me a flower"; by himself only when
  the desktop is empty), sulks when you are rude, and goes off to hide if you click him five times.
- **Ten new lyric looks**, fifteen in all, in the colours of each cover:
  **Neon** (tubes on a brick wall that light up word by word over a wet street), **Record** (the
  words run in the grooves of a turning record), **Waves** (they swim), **Comic** (they burst out of
  the page), **Film** (slow and wide, out of focus behind), **Lights** (a board of lamps with the
  music as bars), **Ball** (they go round a glossy ball, the line circling it), **Marker** (a page
  of lyrics, a marker following the song), **Dots** (one word at a time over drifting printed dots)
  and **Keyboard** (your own keyboard's letters light up as the words are typed).

## New in 0.3.28

- **Momo remembers and answers**: "my locker number is 88", later "what's my locker number?"; "my
  keys are in the drawer", "where are my keys?"; your name; birthdays. All in his notebook on this
  PC (a plain file: nothing for a bank password).
- **Reminders that come back**: every day, on weekdays, every Monday and Thursday, every 2 hours,
  on the 1st of every month. "Remind me again in 10 minutes" or "snooze" for the one that just rang.
- **Alarm clock**: "wake me up at 7". It rings for up to two minutes and stops when you touch the
  mouse or the keyboard. The PC has to be on and awake.
- **He works things out**: days until a date, a holiday or a birthday; the time in other cities;
  units; capitals; percentages off; a coin, a dice, a choice between two things. "And in Dubai?",
  "and tomorrow?" follow up on the last question.
- **The weather and the song**: "do I need an umbrella tomorrow?", "weather in Paris", "what song is
  this?", from what Desktop Hub already knows.
- **Files by when and how big**: "open the last file I downloaded", "find the PDF from yesterday",
  "my biggest files".
- **When he doesn't know**, he says so and offers to look it up on the web, only after your yes.
  "How do I take a screenshot?" gets an offer to do it for you.

## New in 0.3.27

- **Momo helps by himself**: a short good morning with your reminders of the day (and a word if
  the battery or the disk needs you), one question about a reminder you may not have got to, and
  an offer to open the app you open every day at about this hour. He only ever asks, never during
  a game, a video or anything full screen. "Never" is remembered. Right-click him → *Momo helps by
  himself* turns it off. What you usually open is counted on this PC only.
- **Momo controls more**: Wi-Fi, Bluetooth, airplane mode and the hotspot; connecting and
  disconnecting your earbuds; windows left, right, side by side, big, small or in front; starting
  one of your games; playing a song, an artist or a playlist in Spotify; and moving or cancelling
  a reminder ("move the dentist to Friday at 3"). Bluetooth off and airplane mode only after your
  yes: a wireless mouse stops with them.
- **Lyrics on every screen**: with a second screen connected, it shows the same song in another
  look. Hub → Settings → Lyrics on every screen turns it off.
- **Fixed**: the Wi-Fi, Bluetooth, airplane mode and hotspot switches of the taskbar use a helper
  that had stopped working; the radios now switch at once, without an administrator question, and
  their state shows about twice as fast. Momo's right-click menu no longer freezes him.
  The installer waits until the old program has let go of its files, so an update always takes.

## New in 0.3.26

- **Livelier lyrics**: the words fill the screen as they are sung, the look changes every few
  lines instead of once a verse, and handwritten words are written in the song's colour before
  they dry.
- **Momo can do more**: close an app or the window in front, search the web or YouTube, change
  the screen's brightness, dark and light mode, empty the Recycle Bin, and put the PC to sleep,
  restart it or turn it off. Closing, emptying, restarting and turning off only after your yes,
  and apps still get to ask about unsaved work.
- **Several things in one sentence**: "create a folder Rome, put notes.txt in it and open
  Spotify". He does them one after the other, and stops if one goes wrong.
- **He follows what you say**: "now put it on the desktop", "same for notes.txt", "again",
  "no, I meant the blue one".
- **He learns your words**: "when I say cinema, open Netflix". When he didn't get something and
  you say it another way, he asks if he should remember it. It stays on this PC; "forget what I
  taught you" clears it.

## New in 0.3.25

- **The lyrics are your desktop**: while a music app plays, the song's words move behind your
  icons and widgets, like a film made for that song. Your wallpaper is never touched: it is back
  a few seconds after the music stops. Nothing is drawn while a window covers the desktop, in a
  game, or on battery saver. Hub → Settings → Look → Lyrics on the desktop turns it off.
- **Every song looks different**: the look follows the song. Its cover gives the colours, its
  words, pace and loudness choose the look of each verse, and the chorus looks the same each
  time it comes back. Five looks, also in the Music window and on the music sleep screen:
  **Poster** (huge slanted 3D words over the cover), **Tunnel** (the sung word is big, the ones
  before it shrink away), **Split colour** (two flat colours, the line between them swings on
  each word), **Shape** (words packed into a turning block) and **Handwritten** (a clean line,
  its key words circled, with small drawings). Hub → Settings → Lyrics style locks one; so does
  the palette button in the Music window.

- **Momo is your assistant now**: tell him what to do with your files, in English or French, by typing, with the mic, or from "Ask Momo": "move report.pdf to Documents", "zip the folder School", "put all the PDFs from Downloads in a folder Invoices", "find my budget", "open Spotify". Move, copy, rename, zip, unzip, new folder, delete, find, open.
- **You see him do it**: the two folders open side by side, he runs to the file, takes it on his head, carries it over and puts it down. To zip something he jumps on it.
- **Every job has its own act**: he hammers a zip together, unpacks with a wand and confetti, writes a new name with a pencil, builds a new folder, throws what you delete into a bin, and sweeps with a broom while the files fly.
- **Tidy a folder**: "tidy my downloads" sorts the loose files into Pictures, Documents, Videos, Music, Archives and Apps, after your yes. Folders and shortcuts stay; "undo" puts everything back.
- **More he can do**: timers with a countdown over his head, volume, pause / play / next song, a screenshot, show the desktop, lock the PC, a check-up of battery, memory and disk.
- **He looks after the PC**: when apps you aren't using sit in the background and hold memory, he comes and asks: "Shall I close them?", with what stops without them. Click Yes, No (he leaves it for a day) or Always. "What's using my RAM?", "why is my PC slow?" or right-click → Check my PC asks him now. He never offers Windows, protection, file sync, your work tools or the laptop's own tools, and only mentions what works hard with no window.
- **Call him from anywhere**: Ctrl+Alt+A and he comes to your screen, ready to type to; keep the keys down and talk instead. His questions have buttons to click.
- **A brain of his own**: Momo no longer needs Ollama or a 5 GB download. A small model made and trained for him, in English and French, lives inside the app and reads a sentence in about a millisecond. He understands what to do, notes, reminders and small talk, and says so when something is beyond him.
- **He lives in the computer**: he notices the power cord, a low battery, the network, a busy processor, a new hour, something copied (never what) and catches your downloads in a box. When nothing happens he sweeps, codes, fishes, gardens, blows bubbles, flies a kite, does magic, or watches the stars at night.
- **Screen reading is off on a new install** until you turn it on (right-click Momo). A choice you already made stays.
- **Careful with your things**: nothing is ever overwritten, deleting is always the Recycle Bin and only after your yes, he asks when several files fit, "undo" takes the last thing back and "stop" stops him. Windows, programs and app data are off limits.
- Web pages can no longer talk to Momo's local port; only apps on this PC can.

## New in 0.3.24

- **No more white sheet over dark apps**: the glass of the taskbar, its panels, the island, the Hub and Tasks now suits the app behind it: dark with white writing over a dark one, light with dark writing over a bright one.
- **Clearer glass**: over another window it has only as much tint as the writing needs; on the taskbar and the island that is often almost none.
- The graphics card only tells how bright it is behind the glass; the pictures themselves are still never kept or sent.

## New in 0.3.23

- **The glass keeps up**: when a window moves behind the taskbar, its panels or the island, their edges follow it at the screen's own speed (about 230 times a second on a 240 Hz screen), also while music plays; before, 25 to 60 times.
- **Livelier behind the glass**: a video or a page that scrolls there is bent up to 120 times a second instead of 30. A still window costs nothing.
- **Smoother dragging**: the Hub, Music, Games and Tasks no longer stop for a moment again and again while you drag them over another window.
- **Smoother animations** in those windows: about twice as many pictures a second.

## New in 0.3.22

- **Music opens by itself** when a song starts in a music app (Spotify, Apple Music, Deezer…): beside what you are doing, your keyboard stays where it is. Close it and it stays closed until the music has stopped for two minutes; never touched, it leaves by itself five minutes after the music ends. Over a game or a full-screen app it waits until you leave it. Hub → Settings → Open Music when a song plays.
- **Music from the taskbar**: a click on the song shows the Music window, another click puts it away; a right click opens the small player. Previous, play and next are where they were.
- **Music from the island**: open the player and click the cover, the title or the small note to bring up the Music window.
- **Close what this laptop doesn't need**: Tasks now lists the apps that hold RAM in the background with no window open (WhatsApp, Phone Link, Steam…) and says what stops if you close each one. Close them one by one or all together, with a second click to confirm, or choose "Always" and an app is closed by itself once it has been idle for 10 minutes and you haven't used it for 30. It looks at the PC it runs on: the maker's own tools (keys, fans, lights, sound), remote access, file sync, security and work tools are never offered, nor an app that plays sound, downloads or runs a game.
- **Much lighter memory**: Music, Games, Tasks and the Hub now give back everything they took when they close; before, a visit to Tasks could leave 150 MB behind. App icons and the NVIDIA card's numbers are read by a small helper that leaves after a few seconds.
- **Liquid glass**: the Hub, Music, Games and Tasks, and with the Glass theme the taskbar, its panels, the island and the desktop icons, are clear like quartz: what is behind shows sharp, with no blur and no shadow, and the curved edges bend it, live: the wallpaper, your icons and widgets, the app right behind, even a video that plays there. The light turns along the edges as you move a window. The glass suits what is behind it, wallpaper or app: over something dark it is dark with white writing, over something bright it is light with dark writing, with only as much tint as the writing needs. The pictures of what is behind stay on the graphics card, which only tells how bright they are on the whole: nothing is kept or sent, and none are taken while a game or a full-screen app is on. Hub → Settings → Glass windows brings back the dark windows.
- **Games keeps its picture**: the game's own background stays behind its page instead of fading away.
- **The music sleep screen comes up again**: a pen tablet or a game controller can tell Windows all the time that it is being touched; Desktop Hub now sees for itself whether somebody is there. It also comes over a full-screen Music window, and the moon opens it at any time.
- **Snowballs**: move the mouse sideways through the snow on the taskbar or on an icon and it rolls up into a ball that grows as it goes. Take it with the left button and throw it: it bursts on the edge of the screen, the taskbar or an icon, and what falls back down lies there again.

## New in 0.3.21

- **Tasks has its own window**, like Music and Games: your to-dos, the apps that are open with the RAM each one uses, and the apps you used lately. Three lists side by side in a wide window, two or one at a time in a narrow one. Pin it to the desktop or fill the screen (F11). Open it from the Hub, the tray menu, or by typing "tasks" in the search.
- **It comes back after a crash**: if Desktop Hub ever stops by accident, it starts again by itself within seconds, with the desktop as it was. Quit it, end it in the Task Manager or update it, and it stays away. After three crashes in ten minutes it stops trying, and Windows' own desktop is there.
- **A much lighter Games window**: the Grid and Xbox layouts needed up to 500 MB while the pictures appeared; now about 150 MB.
- **Christmas lights** along the taskbar, blinking with the music. By themselves from 1 December to 6 January; Hub → Settings → Christmas lights switches them on or off.
- **Momo dresses for Christmas**: a Santa hat and a green scarf in everything he does, by themselves on the same days. Hub → Settings, or a right click on Momo, puts them on or off.

## New in 0.3.20

- **A click plays the whole song**: with the Spotify app on this PC, a click on any song starts it there while Spotify stays out of sight; no account to link. The same artist's songs come next, in Spotify's order, not shuffled. Your own files play right away. Without Spotify, a 30-second sample plays inside Music, with an "Open in…" button.
- **Music fits any size**: from a small strip with the cover and the buttons, to a card, to the full page. One button switches between the small player and the page.
- **Pin Music to the desktop**: the pin keeps it on the wallpaper, under your windows, and it comes back when the desktop starts.
- **A new wave in Music**: a liquid along the bottom that swells with the sound, with a ripple from the middle on every beat.
- **Games has its own window** (from the Hub's list, the tray menu, or by typing "games" in the search): your library in tall covers over the chosen game's own picture. A double click or Play starts it while Steam or Epic stays out of the way; when the launcher needs an answer from you, its window comes back. Arrows and Enter work too, F11 fills the screen, and the pin keeps it on the desktop. Play time, boost, controllers and clips are under Activity; friends and free games under Friends.
- **Five ways to choose a game**: a grid, covers that turn as in Music, or rows in the manner of a PS5, a Switch or an Xbox. The small picture beside the search changes it, and it is remembered. Arrows, the wheel, a click and Enter work in all of them; so does an Xbox controller (stick or cross, A to start, Y for the full screen).
- **Accounts, inside Games**: connect Steam (your ID is found on this PC, the key comes from Steam's own page) and your whole library shows up, installed or not, with your play time and your friends. Epic's games come from the Epic launcher once you are signed in there. GOG, EA, Ubisoft, Xbox, Battle.net and Rockstar have no way to link an account to another program: the games you install show up by themselves, and a button opens each app.
- **Snow builds up where it falls**: flakes that come down on the taskbar or on an app icon stay there and pile up, into deep drifts if you let them. Over a maximized window only a little of it shows. Sweep the snow away with the mouse: some is pushed ahead, the rest tumbles down.
- **A cleaner hour in Music and on the sleep screen**, drawn like the desktop clock.
- **Lighter while music plays**: about 40% less memory. The glow around the taskbar no longer makes new colours on every frame, and what the graphics driver keeps is handed back every few seconds.
- **Fixed**: Desktop Hub could stop when you clicked a window in the overview of all windows. If it ever stops again, `crash.log` in its settings folder says where in the code.
- **Fixed**: a window minimized while it was still growing out of its icon could open off the screen the next time.

## New in 0.3.19

- **Lighter**: less than half the memory it used before (the drawing engine asks the graphics driver for less).
- **Snow on the desktop**: by itself from 1 December to 6 January, behind your windows, piling up on the app icons and the taskbar. It stops for games, on battery saver and behind a maximized window. Hub → Settings → Look turns it off, or on all year.
- **Your setup comes back**: after an update, or started from the Start menu, Desktop Hub returns to the desktop mode you left it in; and it always uses the same settings folder, whichever app starts it.
- **Music** has its own window (open it from the Hub's list, the taskbar's music card, the tray menu, or by typing "music" in the search): the album's colours fill the page, with a tall clock and the lyrics popping in word by word, big and glowing. At the left, your songs heard lately (or Spotify's queue, once Spotify is connected). The search button opens the covers, standing in a row that turns: the artist's albums, or whatever you type. The player at the bottom has the source (Spotify, YouTube Music, SoundCloud, Apple Music, Amazon Music, Deezer, your own files), the volume of each app and the outputs. It can fill the whole screen, with light along the edges that moves with the sound; Esc comes back.
- **What a click on a song does**: your own files play right away. With Spotify connected (Premium), the song starts there; otherwise the source opens at that song. Covers and searches come from Apple's public music catalogue, which gets the words typed or the song's title and artist.
- **Your files keep playing** when the Hub closes, and the keyboard's media keys, the island and the taskbar control them.
- **Music sleep screen**: away for 5 minutes with a music app playing, the song's words fill the screen, with the hour in the corner. Any key or the mouse puts it away. The moon in the player opens it now; Hub → Settings → Look turns it off. Never over a video, a game or a full-screen app.
- **Games center** (Hub → Games): the game going now, your whole library to search and start, this week's play time, game boost, controllers, Steam friends, free games, clips and freeing RAM.
- **Tasks center** (Hub → Tasks): your to-dos (the same list as the To-do widget), the open apps with the RAM each one uses (switch, minimize, close), and the apps used lately, to open them again.
- **It remembers what you use**: apps, songs and games, with when and how long. On this PC only, names and times, never window titles; the Tasks page pauses it or forgets it all.
