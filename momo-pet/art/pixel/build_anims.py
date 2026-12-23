"""Build Momo's animations from the user's own pixel art (art/reference): the GIF (sitting idle,
happy) and the sprite sheet (blink, happy, walk, run, jump, land, sit, sleep, wave, play, hurt).

Each sprite is rebuilt on a clean pixel grid (one colour per reference pixel, shared palette,
see trace.py) into 80 x 72 frames, feet on the bottom row, centred on his body.

    python art/pixel/build_anims.py          # writes art/anims/* and art/pixel/anims_preview.png
"""
import json
import shutil
from pathlib import Path

import numpy as np
from PIL import Image

import sheet_cut
import extras as X
import trace as tr
from trace import gif_frames, palette_from, trace

ART = Path(__file__).resolve().parents[1]
OUT = ART / "anims"
FW, FH = 80, 72


def fit(sprite, pal, cell):
    """rebuild one sprite on the pixel grid and place it in an 80 x 72 frame (feet at the bottom,
    centred on the middle of his mass)"""
    bb = sprite.getbbox()
    sprite = sprite.crop(bb)
    gw = int(np.ceil(sprite.width / cell))
    gh = int(np.ceil(sprite.height / cell))
    tr.MIN_SOLID = 0.5 if cell >= 3 else 0.3  # small sheet sprites: keep thin legs
    small = trace(sprite, pal, cell, (0, 0), size=(gw, gh))
    # drop anything under him that is separated by an empty row (ground shadows, dust)
    arr = np.array(small)
    filled = arr[..., 3].any(1)
    ys = np.nonzero(filled)[0]
    if len(ys):
        for y in range(ys.max(), int(gh * 0.6), -1):
            if not filled[y] and filled[:y].any():
                arr[y:, :, 3] = 0
                break
    small = Image.fromarray(arr)
    a = np.array(small)[..., 3] > 0
    if not a.any():
        return Image.new("RGBA", (FW, FH))
    ys, xs = np.nonzero(a)
    cx = xs.mean()
    frame = Image.new("RGBA", (FW, FH), (0, 0, 0, 0))
    ox = int(round(FW / 2 - cx))
    oy = FH - 1 - ys.max()
    frame.alpha_composite(small, (max(ox, 0), max(oy, 0)) if ox >= 0 and oy >= 0 else (0, 0))
    if ox < 0 or oy < 0:  # too big: paste with clipping
        frame = Image.new("RGBA", (FW, FH), (0, 0, 0, 0))
        frame.paste(small, (ox, oy), small)
    return frame


def drop_flat_shadows(sprite):
    """the sheet draws a grey ellipse under jumping Momo: remove flat greyish blobs at the bottom"""
    a = np.array(sprite)
    rgb = a[..., :3].astype(int)
    grey = (np.abs(rgb[..., 0] - rgb[..., 2]) < 30) & (rgb.max(-1) < 120) & (a[..., 3] > 0)
    h = a.shape[0]
    rows = np.nonzero(grey.sum(1) > a.shape[1] * 0.25)[0]
    for y in rows:
        if y > h * 0.75:
            a[y, grey[y], 3] = 0
    return Image.fromarray(a)


def main():
    gif = gif_frames()
    pal_gif = palette_from(gif)
    sheet = sheet_cut.cut()
    pal_sheet = palette_from([s for v in sheet.values() for s in v])

    anims = {}
    # GIF: 16 frames, Momo sitting. 0-2 + 8-15: calm idle; 3-7: happy with sparkles
    g = [fit(f, pal_gif, 4.0) for f in gif]
    anims["idle"] = (g[0:3] + g[8:16], 1000 / 180, True, "front")
    anims["happy"] = (g[3:8], 1000 / 180, False, "front")

    cell = 2.0  # the sheet is drawn about half as big as the GIF
    S = {k: [fit(s, pal_sheet, cell) for s in v] for k, v in sheet.items()}
    anims["blink"] = (S["blink"], 8, False, "front")
    anims["happy_sheet"] = (S["happy"], 6, False, "front")
    anims["walk"] = (S["walk_left"], 10, True, "side")
    anims["run"] = (S["run_left"], 14, True, "side")
    anims["crouch"] = (S["jump"][:1], 8, False, "side")
    anims["air"] = (S["jump"][1:4], 8, True, "side")
    anims["land"] = (S["land"], 10, False, "side")
    anims["sit"] = (S["sit"], 4, True, "front")
    anims["sleep"] = (S["sleep"][2:], 2, True, "front")
    anims["lie_down"] = (S["sleep"][:2], 4, False, "front")
    anims["wave"] = (S["wave"] + S["wave"][1:], 6, False, "front")
    anims["play"] = (S["play"], 8, False, "front")
    anims["hurt"] = (S["hurt"], 4, False, "front")
    # transitions, so he never snaps between side view (walking) and front view (sitting):
    # "settle" = the landing frames (crouched sideways -> sitting facing you), "rise" = backwards
    anims["settle"] = (S["land"], 10, False, "side")
    anims["rise"] = (S["land"][::-1], 12, False, "side")
    anims["wake"] = (S["sleep"][:2][::-1], 4, False, "front")
    anims["teeter"] = (S["walk_left"][:3], 5, True, "side")
    anims["dizzy"] = (S["hurt"] + S["hurt"][::-1], 3, False, "front")

    # extras on top of his own frames (art/pixel/extras.py): glasses, guitar, nodding, notes, "!"
    eyes = []
    for f in g:
        e = X.find_eyes(f)
        eyes.append(e if e else (eyes[-1] if eyes else ((44, 41), (58, 39))))
    calm = [0, 1, 0, 2]  # calm sitting frames, eyes open
    bop = []
    for i in range(8):
        k = calm[(i // 2) % len(calm)]
        bop.append(X.nod(g[k], eyes[k], 2 if i % 2 else 0))
    anims["bop"] = (bop, 4, True, "front")
    anims["bop_cool"] = ([X.glasses(f, X.find_eyes(f) or eyes[0], dark=True) for f in bop], 4, True, "front")

    def guitar_frames(cool):
        out = []
        for i in range(8):
            k = calm[(i // 4) % len(calm)]
            dy = 2 if i % 2 else 0
            f = X.nod(g[k], eyes[k], dy)
            e = ((eyes[k][0][0], eyes[k][0][1] + dy), (eyes[k][1][0], eyes[k][1][1] + dy))
            if cool:
                f = X.glasses(f, e, dark=True)
            f = X.guitar(f, eyes[k], i % 2)
            # notes floating up from the guitar, one after the other
            f = X.note(f, 66, 22 - (i % 4) * 4, (i // 4) % 2)
            if i % 4 >= 2:
                f = X.note(f, 71, 30 - (i % 4 - 2) * 4, 1 - (i // 4) % 2)
            out.append(f)
        return out

    anims["guitar"] = (guitar_frames(False), 6, True, "front")
    anims["guitar_cool"] = (guitar_frames(True), 6, True, "front")
    anims["read"] = ([X.glasses(f, e) for f, e in zip(anims["idle"][0], [eyes[i] for i in list(range(0, 3)) + list(range(8, 16))])], 1000 / 180, True, "front")
    hap = anims["happy"][0]
    dance = []
    for rep_ in range(2):
        for i, f in enumerate(hap):
            e = X.find_eyes(f) or eyes[3 + i]
            f = X.nod(f, e, 2 if i % 2 else 0)
            dance.append(X.note(f, 64 + (i % 2) * 6, 20 - i * 3, (i + rep_) % 2))
    anims["dance"] = (dance, 6, False, "front")
    e0 = eyes[0]
    up = X.nod(g[0], e0, -2)
    anims["surprised"] = ([X.bang(up, e0[1][0] + 9, 6), X.bang(up, e0[1][0] + 9, 5), X.bang(g[0], e0[1][0] + 9, 6), g[0]], 5, False, "front")

    def sh(e, dy):
        return ((e[0][0], e[0][1] + dy), (e[1][0], e[1][1] + dy))

    # love: his happy frames with hearts floating up
    love = []
    for rep_ in range(2):
        for i, f in enumerate(hap):
            top, cx, x0, x1 = X.head_box(f)
            f = X.heart(f, x1 - 4, max(0, top - 3 - i * 2))
            if i >= 2:
                f = X.heart(f, x1 + 2, top + 8 - (i - 2) * 3)
            love.append(f)
    anims["love"] = (love, 6, False, "front")
    # dizzy: his "ouch" frames with stars going round his head
    hurt = anims["hurt"][0]
    anims["dizzy"] = ([X.stars(hurt[(i // 3) % len(hurt)], i * 0.6) for i in range(12)], 8, False, "front")
    # think: calm frames, a "?" bobbing above
    think = []
    for i in range(6):
        k = calm[i % 2]
        top, cx, x0, x1 = X.head_box(g[k])
        think.append(X.question(g[k], x1 - 3, max(0, top - 6 + (i % 2))))
    anims["think"] = (think, 3, False, "front")
    # teeter at a window edge: the slow wobble, a drop of sweat
    tt = []
    for f in anims["teeter"][0]:
        top, cx, x0, x1 = X.head_box(f)
        tt.append(X.sweat(f, cx + 8, top + 3))
    anims["teeter"] = (tt, 5, True, "side")
    # listen: headphones on, nodding
    listen = []
    for i in range(8):
        k = calm[(i // 2) % len(calm)]
        dy = 2 if i % 2 else 0
        listen.append(X.headphones(X.nod(g[k], eyes[k], dy), sh(eyes[k], dy)))
    anims["listen"] = (listen, 4, True, "front")
    # eat: a bamboo stick, nibbled away
    eat = []
    for i in range(8):
        k = calm[(i // 4) % 2]
        dy = 1 if i % 2 else 0
        eat.append(X.bamboo(X.nod(g[k], eyes[k], dy), sh(eyes[k], dy), min(3, i // 2)))
    anims["eat"] = (eat, 3, False, "front")
    # coffee: a warm mug, the steam curling, a little sip now and then
    coffee = []
    for i in range(8):
        k = calm[(i // 4) % 2]
        dy = 1 if i in (3, 7) else 0
        coffee.append(X.mug(X.nod(g[k], eyes[k], dy), eyes[k], i))
    anims["coffee"] = (coffee, 3, True, "front")

    # the app's behaviour names, mapped onto these drawings
    alias = {
        "watch_l": "idle", "watch_r": "idle", "look_around": "idle", "sniff": "idle",
        "sit_down": "sit", "stand_up": "blink", "yawn": "sit", "scratch": "play",
        "fall_scared": "air", "tumble": "air", "leap": "air",
        "land_hard": "hurt", "trip": "hurt", "bump": "hurt",
        "pounce_ready": "crouch", "held": "air",
    }

    if OUT.exists():
        shutil.rmtree(OUT)
    rows = []
    for name, (frames, fps, looping, view) in anims.items():
        write(name, frames, fps, looping, view)
        rows.append((name, frames))
    for name, src in alias.items():
        frames, fps, looping, view = anims[src]
        if name in ("watch_l", "watch_r", "look_around"):
            looping = True
        write(name, frames, fps, looping, view)
    print(len(anims), "animations,", sum(len(f) for _, f in rows), "frames (+", len(alias), "aliases)")

    z, cols = 2, 11
    lines = sum((len(f) + cols - 1) // cols for _, f in rows)
    pv = Image.new("RGBA", (cols * FW * z, lines * FH * z), (150, 190, 215, 255))
    r = 0
    for _, frames in rows:
        for i, f in enumerate(frames):
            pv.alpha_composite(f.resize((FW * z, FH * z), Image.NEAREST), ((i % cols) * FW * z, (r + i // cols) * FH * z))
        r += (len(frames) + cols - 1) // cols
    pv.save(Path(__file__).parent / "anims_preview.png")


def write(name, frames, fps, looping, view):
    d = OUT / name
    d.mkdir(parents=True, exist_ok=True)
    for i, f in enumerate(frames):
        f.save(d / f"{i:03d}.png")
    meta = {"fps": round(fps, 3), "looping": looping, "anchor": [FW // 2, FH], "view": view, "pixel": True,
            "grab": [FW // 2, FH - 55], "speed": {"walk": 26, "run": 60}.get(name, 0)}
    (d / "anim.json").write_text(json.dumps(meta, indent=1))


if __name__ == "__main__":
    main()
    # his Christmas clothes go over the new frames
    import xmas
    xmas.main()
