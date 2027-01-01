# Momo pet

Momo, a little character in a white cat-ear hoodie with a screen for a face, living on the Windows desktop. A small native Rust app (no web page
inside): one see-through, always-on-top window that walks around with him.

- **Alive, not a flip-book**: a small 3D character in a cat-ear hoodie, drawn live by the
  processor alone (no graphics card, no web page). It breathes, blinks, looks at your pointer, and
  its ears, hair, hem and tail lag behind and settle by themselves.
- **Lives on the desktop**: walks along the taskbar, idles and breathes, blinks, waves when your
  pointer comes close, chases it when it zooms by low, loves being petted (pointer resting on
  him), hops, dances, naps when you are away (click to wake him).
- **Has a personality**: curious, playful, shy, lazy and cuddly, rolled once and then kept in
  `%APPDATA%\MomoPet\soul.json`, plus moods (energy, boredom, how much he loves you) and
  memories (pets, songs, hides, climbs). Right-click > *Settings* > *More* > *About Momo* shows them.
- **Grab him**: left-drag to carry him, let go to throw him (he tumbles, bonks the screen edges,
  goes dizzy after a big fall). Right-click: the wheel (`src/wheel.rs`), a ring of choices with more rings behind *Help me*, *Moves*, *Play*, *Look* and *Settings*; switches that are on have a small light. Esc or a click beside it closes it. His friend and pinned pictures have one too.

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

Everything stays on this PC (only the topic goes out when you send him to read Wikipedia, and a WhatsApp message or a mail after your yes): his brain is a small model of our own, trained from nothing for him and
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

**A bigger brain, if you want one**: with `Qwen3.5-9B-Q4_K_M.gguf` (5.7 GB, huggingface.co/unsloth) and llama.cpp's
`win-vulkan-x64` build (b13747) in `%LOCALAPPDATA%\MomoPet\writer\big`, he talks with that one, on the graphics card: it follows a
whole talk, explains and does sums, in about 6 seconds. It needs 9 GB free on the card, is loaded only while he answers,
and gives way to games: none is started beside a game (a full screen, Desktop Hub's game signal, or a program holding
more than 4 GB), and one that is answering is stopped when a game comes. The small brain answers then.

**How it is made** (`brain/`): `sentences.py` makes up training sentences, `train.py` trains (two small
GRU layers over pieces of words) and writes `momo.brain`, `exam.txt` is 221 sentences written by hand
that are never trained on; `cargo test` makes the Rust side pass that same exam. To train it again:
`pip install torch numpy`, then `python train.py` in `brain/` (`python train.py 2000 --on` goes on from the last training).
`exam3.txt` holds the newer orders: closing apps, the web, the screen, the PC itself, "put it in there".

**Around the model**: `src/pc.rs` closes apps, searches the web, and does brightness, dark mode, the
bin, sleep, restart and shutdown (what can't be taken back waits for a yes). `src/order.rs` cuts a
sentence into several orders, knows "again" and "same for ...", and keeps the words you teach him in
`%APPDATA%\MomoPet\learned.json`.

**He learns while you're away** (`src/school.rs`). Ten minutes alone, plugged in, no game open and the PC calm: he
goes over the words you taught him (only the last layer of his brain moves, `practise` in `src/mind.rs`; it is kept
only if his exams go as well as before, give or take one question in some 500) and plays practice Zuma, keeping a new
way of playing only if it wins again in games he hasn't seen. At most a quarter of an hour a day, one gentle thread,
no internet. "I'm going, go learn" sends him off a minute after you leave, for up to half an hour. Ask "what did you learn?", say "go practise", or switch it off in his menu.

**He sets his own goals** (`src/will.rs`): "win 58 of my 60 Zuma test games". While he trains he chooses himself among the few things he may do (Zuma, reading on, your words; Mini Ninjas when you let him play alone): what paid off lately comes first, a topic you ask about gets read on sooner, what brings nothing is left, and when nothing helps any more he rests for the day instead of using power. He practises half of his games at the pace he loses most. A goal reached is told once and followed by a harder one; one he can't reach in a week is put off. The limits (time a day, pages, your switches) are not his to change. "What's your goal?", "concentrate on Zuma", "do what you like". Kept in `%APPDATA%\MomoPet\will.json`.

**Thinking ahead in Zuma** (`src/zuma.rs`): he counts on a ball going in on the other side than he meant, and for his best five shots he works out what the next ball could build after each.

**Rules he writes himself** (`src/rules.rs`): "when I'm in a hurry, I go a bit more for shots that work on both sides". While he practises Zuma, every game has a few little changes in it; what goes with winning becomes an idea, and the idea has to win three times in new games (40, 120, 400) before he keeps it. A day later he checks it again, and takes it back if it doesn't help. He practises on ways he makes up as well, so it works without the game's drive, and his daily test is on 60 ways he never practises on. A rule is a few numbers in `%APPDATA%\MomoPet\rules.json`, never a program: it only leans his choice between shots he may take anyway. The last 40 versions stay in there. "Show me your rules", "undo your last rule", "forget your rules".

**Reading Wikipedia**: "learn about volcanoes online" and he reads a few pages, tells you what he learned in simple words and answers questions about it later (`library.rs`). Only when you ask, and only that topic goes out, to Wikipedia; topics about you ("my boss", a number, an address) are refused. What he read stays in `%APPDATA%\MomoPet\read.json`; "forget what you read" empties it.

**WhatsApp messages**: "tell Sam I'm late", "send a message to Sam: see you at 8", "dis à Sam que je suis en retard" (`whats.rs`). He looks the name up in the search of your own WhatsApp app, asks which one if there are several, shows the message and sends it only after your yes, each time. A yes counts only right after that question. Before sending he checks that the open chat is the right one and that the words are right; if you had started writing there yourself, he leaves it alone. He uses only the names the search finds: chats are not read or kept.

**Training room** (`room.rs`): "open your training room" or the right-click wheel. The board shows one practice game, twice as fast as a real one, played the way he plays now (his real practice is far too fast to see). The chart is his mean longest domino in the same 60 test games, once on each day he trains and again when he finds a better way. It only costs something while it is open.

**Reading on by himself** (`library.rs`, `wander`): while he trains he reads pages of Wikipedia close to what you once asked him to read, three a day at most (six when you send him to learn), six for each topic of yours. Only the title of that page goes out, never anything from your windows, chats, notes or files. "Stop reading by yourself" or the switch in his room ends it; "forget what you read" clears it all.

**Emails**: "email Sam that I'm late", "send an email to Sam about lunch saying see you at noon", "envoie un mail à Léa pour lui dire que..." (`mail.rs`). He asks for an address once and keeps it in `%APPDATA%\MomoPet\people.json`, on this PC ("Sam's email is ..." changes it). He shows the mail and waits for your yes, each time. Then your browser (Brave, Chrome or Edge, signed in to Gmail) opens it, filled in, in a small window; he reads the picture of that window alone, and presses Send only when the address and the words are right. Otherwise he leaves it open for you. No password is asked or kept. The mail is filled in through its link, so your browser may keep that link in its history.

- **Talk to him**: click Momo (or right-click > *Talk*). A small light pill opens beside
  him; type, Enter sends, and his answer takes the place of your line. Type again to answer him, Up and
  Down go back through the talk, Ctrl+C copies what he said, Esc closes (it also goes away by itself
  once you work elsewhere). `src/chat.rs` (keyboard), `Pill` in `src/glass.rs` (the look). He sits down with his glasses while you talk. Ask him to
  remember something or to remind you ("remind me to call Sam tomorrow at 6") and he writes it down.
  Tell him a note is done and he crosses it off. Type `notes` to see them all.
  Your talk with him is kept in `%APPDATA%\MomoPet\chat.json` (last 40 lines).
- **He talks out loud** (right-click > *Settings* > *Talks out loud*, off until you turn it on, `src/voice.rs`):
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
- **His memory page** (right-click > *Help me* > *What I remember*, `src/memory.rs`): his notes with their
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
  (Desktop Hub counts that, `recent.rs`). Calm moments only; the right-click wheel turns it off.
- **From words to hands** (`src/banter.rs`: `wants`, `go_on`): when no rule knows your sentence, the model picks one word
  from a fixed list (FIX, STRUCTURE, READ, ENHANCE...) and the code does that; it never acts by itself. "Do it" goes on
  with what was just said. `src/enhance.rs` is the picture enhancer: plain sums on the pixels, no model.
- **Curious about you** (`src/curious.rs`): every 5 seconds he looks at which app is in front and at its window title,
  nothing else. Private windows, chats, mail, unknown sites and titles about money, health, love or the law are left out
  (`PRIVATE`, `see`). After 12 minutes at one thing (or when a film or game is over) he may ask one question, in a calm
  moment and never during a call; each one you leave alone doubles the wait. Your answer goes into `told.json` and he
  comes back to it another day, once. Titles stay in memory, except the ones he says aloud in the chat (`chat.json`).
  "Stop asking" or the right-click wheel ends it.
- **His character** (`character`, `tastes`, `shots` in `src/banter.rs`): the traits rolled once for `soul.json` also
  shape how he talks, what he likes and can't stand; being stroked, poked or insulted changes his mood for 15 minutes.
- **Little games** (`games` in `src/brain.rs`): hiding behind the taskbar (`Pet::below`, the canvas is cut at the
  floor), drawings on the desktop (`Doodle` in `src/flight.rs`), sulking (scene `sulk`).
- **Files in his hands** (`src/paws.rs`, `crafts.rs`, cards in `glass.rs`): drop files on him, a ring of
  choices opens. Pictures, sound, video, PDF and text recognition are Windows' own; the cut-out uses
  u2netp (Apache-2.0, `src/cutout.onnx`, inside the program) through Windows ML. Results are new files. A folder can also be
  tidied: he says what he would do and asks first (`tidy_this` in `src/tasks.rs`).
- **A piece of the screen** (`src/snip.rs`, pinned ones in `pins.rs`): say "snip", right-click > *Snip*, or
  Ctrl+Alt+X in Desktop Hub. The screen stands still, you draw a box or click a window, and he holds what was in it:
  copy, save (with your screenshots), pin it in front of everything, cut out, enhance, read or translate its text
  ("translate this part of the screen" does it at once). Nothing leaves the PC; the picture waits in a temporary folder
  and is deleted when he lets go of it, unless you save it.
- **Broforce** (`src/broforce.rs`, `broforce/`; switched off since 0.3.46, `broforce` in `Cargo.toml`, because Windows Defender takes
  `version.dll` for malware by mistake): "play Broforce" with your own Broforce, offline only. Two small files of
  his go next to the game: `version.dll` (`starter.c`) lets him in, `MomoBro.dll` (`MomoBro.cs`) sits in the seat the
  game keeps for a computer player and answers which buttons are down. No file of the game is changed; "remove your
  Broforce helper" takes both away. Press a key in the game or say "stop" to take over. Before the first time he copies your
  progress to `%LOCALAPPDATA%\MomoPet\broforce\your-saves`. `broforce/build.cmd` builds them.
  He plans his way over the level (`Routes.cs`: walking, jumping, sprint jumps, walls, ladders, digging to a prisoner under
  the floor) and keeps what went wrong in `learned.txt`. "Train in Broforce" (`Practice.cs`) repeats the campaign's
  levels one by one with saving switched off, so your progress does not move; the training room shows him live.
  A minimised game is kept off-screen instead (`Window1.cs`): minimised, it stands still.
- **Mini Ninjas** (`src/ninja*.rs`, `ninja/`): "play Mini Ninjas" with your own copy, out of sight and without sound. One small
  file of his next to the game (`xinput1_3.dll`, a game pad) shares its picture and takes his buttons; "remove your Mini
  Ninjas helper" takes it away. He plays only in the second profile and copies your progress to
  `%LOCALAPPDATA%\MomoPet\ninja\your-saves` first. When you allow it he goes there by himself while you work: 25 minutes at
  a time, at least three hours apart, never on battery or during a game of yours. `ninja/build.cmd` builds the file.
- **His looks** (`src/outfit.rs`, `src/wardrobe.rs`): "change your look" opens his wardrobe (colours of his hoodie, its trim and his eyes, hats, glasses,
  scarf, cape, wings, size), or just say it: "wear a crown", "be blue". **His moves** (`src/tricks.rs`): "do a flip", "show me
  your moves".
- **His balance** (`src/live.rs`, `live_walk.rs`, `live_fall.rs`, `live_app.rs`): standing, walking, running, jumping,
  stumbling and falling over are not recorded: his body is worked out picture by picture, with springs, footsteps and his
  weight, so no two steps are the same. The same goes for what he does with all of him (`live_feel.rs`): shy of you and blowing you a kiss, stamping his feet when he is cross,
  banging his head to the beat, and hanging in your hand (his legs swing after him; held still for long enough, he folds his arms). Pull a window from under him or throw him and he catches himself, or falls and gets up.
- **His friend**: Kiko, a smaller one in mint green, lives on the same desktop (`src/friend.rs`). They greet, dance, read, play the guitar, tell each other what Momo read about, play tag, and hide and seek with each other. When you are away they play Momo's practice games side by side, so he gets through more of them. "Bring your friend", "send your friend home", "call your friend Pixel", "play tag", "learn together", or right-click either of them. Both keep to 30 pictures a second and share one look around the desktop.
- **He looks after him, and the desktop is their playground** (`src/friend_play.rs`, hands in `src/live_act.rs`): when Kiko falls hard Momo runs over, pats him, gives him a hand and hugs him. He takes him on his head, climbs a window first and pulls him over the edge, and plays ball with him. If a desktop icon lies free, he knocks it down with the ball, they toss it about and throw it back into place: Desktop Hub only stops drawing it for that long (`icons` event, `{"do":"icon"}`), a click where it belongs still opens it, and nothing is moved or deleted. Alone, Momo hangs by one hand from your resting pointer (he lets go when you move it), pushes at windows (they don't move) and knocks on the glass. "Play ball", "hug your friend", "carry your friend", "climb together", "play with the icons", or right-click Kiko.
- **What one of them does alone** (`src/solo.rs`, the moves in `src/live_feel.rs`, letters and pictures in `src/pen.rs`): he draws or writes
  on a see-through window before him, a question of his can be clicked for yes, he peeks round the edge of the window in front (only his
  own picture is cut there), and holds a magnifying glass over an app. For that one small picture of the screen beside him is taken, kept in
  memory and dropped with the glass; nobody reads it. Every minute or two at most, never while you write, watch something full screen or use
  the mouse, and gone at once when you reach for the place. "Stay out of my apps" holds for these too. He rides his board when he really
  reads Wikipedia, or when you ask. His six walks and his habits while he stands are in `src/live_gait.rs`.
- **How he moves** (`src/acting.rs`): a move keeps the swing of the one before it, hips first, head and hands last; ears, hair
  and tail follow his own hops and turns. Standing, he shifts his weight and has small habits; he starts when your pointer
  rushes at him, looks up when it comes gently, turns to a window you open, sways to the music and talks with his hands.
  `--selftest --film DIR "idle:2,wave,spin"` writes it picture by picture, `--selftest --cost` says what it takes.
- **Hide and seek** (`src/seek.rs`): he hides behind a window or the taskbar, you click him; then you hide. With the
  **camera** (`src/sight.rs`) he looks for your face, but only after your yes: it is on only during the game, in a process of
  its own that ends with it, Windows' own face finder runs on this PC, and no picture is kept or sent. Without it you hide
  your pointer. Also "can you see me?", "peekaboo", and "no camera" to take the yes back.
- **He starts talking himself** (`src/chatter.rs`) when there is a reason: you come back, you sat for long, it is late, he
  wants to play. "Talk less", "talk more", "talk normally".
- **Zuma** (`src/zuma*.rs`): "play Zuma" with your own Zuma Deluxe. `zuma_eyes.rs` reads the levels from the
  game's folder (nothing of the game is copied here) and finds the balls in a picture of its window;
  `zuma.rs` chooses the shot; `zuma_hands.rs` looks and clicks, in that window only. Practice on the real
  levels: `ZUMA=<game folder> cargo test plays_the_real_levels -- --ignored --nocapture`.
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
- **He looks while you work** (right-click > *Settings* > *Reads screen, messages*, off until you turn it on):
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
| The character: body, outfit, face, colours, bones, and what it holds (glasses, guitar, cup...) | `art/model/character.py` |
| Write it as `figure.bin` (570 KB, built into the app) | `art/model/export.py` |
| Look at it in Blender's own light | `art/model/look.py` |
| Skeleton, light and drawing | `src/figure.rs` |
| Every move, breathing, blinking, looking, springs | `src/acting.rs` |
| Names and lengths of the moves | `src/anim.rs` |
| The app: window, mouse, drawing | `src/main.rs`, `src/draw.rs` |
| What he notices on the computer | `src/senses.rs` |
| His brain: personality, moods, goals, route through windows, physics | `src/pet.rs` |

After changing the character (Blender 5), then build the app again:

```powershell
blender -b --factory-startup -P art\model\export.py
```

`momo-pet.exe --selftest --moves out.png` draws every move side by side and says what one picture
costs. A new picture is only made when the body visibly moved: 60 a second while you hold it, 30 while
busy, 20 when calm, 12 asleep. The first Momo, in pixel art, is still in `art/reference`, `art/pixel`
and `art/anims`, unused.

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
