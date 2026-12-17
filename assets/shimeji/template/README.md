# Drawing Momo for Shijima

Momo runs on the desktop as a Shimeji-style mascot: a set of 46 pictures (frames) that the
app plays and moves around the screen. This folder is everything needed to draw them.

## What's here

- `momo_template.png`: the whole set on one sheet. Each frame has its number, its name, what
  Momo is doing in it, and guide lines.
- `guides/shime1.png` … `shime46.png`: one guide per frame at **256 × 256**, made to draw over.
  Open it, add a new layer on top, and draw Momo there.
- `reference/front.png`, `reference/side.png`: what Momo looks like.

## The rules

1. **One file per frame**, named exactly `shime1.png` … `shime46.png`.
2. **Square, transparent PNG.** Draw at 256 × 256 (the guides' size) or 128 × 128 (the final
   size). 256 is easier; it gets scaled down automatically.
3. **Momo faces left in every frame.** The app mirrors him when he walks right.
4. **Same size in every frame.** Standing, Momo should be about 90–110 px tall at 128 px,
   or 180–220 px at 256 px. The grey sketch shows roughly how big.
5. **Hide the guide layer before exporting.** Only Momo goes in the file: no grid, no lines.

## The guide lines

- **Green line:** the ground. Feet (or the belly, when he lies down) touch it.
- **Red vertical line (frames 12–14):** a wall on his **left**. His paws hold onto it, and his
  body is to the right of it.
- **Red line near the top (23–25):** the ceiling. He hangs from it by his front paws.
- **Red line near the bottom (30–33):** the edge of a window he sits on. His bottom rests on
  it and his legs hang below it.
- **Blue ring (5–10):** where the mouse pointer holds him (the scruff of his neck) when you
  drag him. Draw him dangling from that point.
- **Blue cross:** the anchor, the point the app positions him by. Keep feet, paws or bottom
  on it as the lines show.
- **Grey sketch:** only a suggestion of the pose, from the 3D model. Use it for size and
  position, not for style: draw Momo your way.

## Frames that go together

Frames that play one after another should line up, so he doesn't jump around:

- Walking: 1 → 2 → 1 → 3
- Climbing a wall: 13 → 12 → 13 → 14
- Along the ceiling: 23 → 24 → 23 → 25
- Being dragged: 9 · 7 · 5 · 1 · 6 · 8 · 10, from swung far left to far right
- Sitting and turning his head: 26 → 15 → 27 → 16 → 28 → 17 → 29 → 11
- Sitting on an edge, legs swinging: 31 → 32 → 31 → 33
- Splitting in two: 42 → 43 → 44 → 45 → 46

## Putting the drawings in the app

Put the finished `shime*.png` files in one folder, then run:

```powershell
python -I "assets\shimeji\build_pack.py" "C:\path\to\your\drawings"
```

It scales them to 128 px, builds them into the app, updates `Momo-shimeji.zip`, and copies
them into the running app's mascots. To see them, use the Shijima widget's "Put away", then
"Let them out". Missing frames keep the current picture, so you can add drawings a few at a time.

To rebuild the template itself: `python -I make_template.py`.
