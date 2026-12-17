"""Baby Momo in pixel art, drawn in code: 48 x 48 frames (he stands ~33 px tall inside, the rest
is room for jumps, stretches and little effects like Zzz, hearts and stars).

    python art/pixel/momo.py            # writes art/anims/<name>/*.png + anim.json
    python art/pixel/momo.py --sheet    # also a preview sheet: art/pixel/preview.png

Design (from Momo's reference): a coral baby red panda, big round head, small rounded ears with
white rims, white eyebrow dots, big amber eyes set low on the face (baby look), tiny white
muzzle, brown nose, pink cheeks, a tiny body with stubby legs, and a big fluffy ringed tail.

Each body part is drawn on its own layer, outlined, then stacked, like hand-made pixel art.
Light comes from the top left.
"""
import json
import math
import sys
from pathlib import Path

from PIL import Image

W = H = 48
OUT = Path(__file__).resolve().parents[1] / "anims"

C = {
    "line": (62, 28, 24),
    "fur": (236, 116, 82),
    "fur_hi": (250, 152, 116),
    "fur_sh": (200, 86, 62),
    "white": (252, 246, 240),
    "white_sh": (218, 206, 200),
    "ear_in": (170, 66, 50),
    "band": (124, 58, 42),
    "band_sh": (98, 44, 34),
    "sole": (110, 58, 44),
    "iris": (218, 150, 46),
    "iris_sh": (164, 98, 30),
    "pupil": (36, 20, 16),
    "nose": (92, 48, 38),
    "mouth": (96, 28, 32),
    "tongue": (230, 124, 116),
    "blush": (246, 132, 120),
    "star": (255, 222, 90),
    "heart": (238, 76, 98),
    "zzz": (150, 170, 230),
    "sweat": (140, 200, 250),
    "note": (90, 70, 160),
}


# ------------------------------------------------------------------ drawing helpers

class Layer:
    def __init__(self):
        self.px = {}

    def set(self, x, y, c):
        x, y = int(math.floor(x)), int(math.floor(y))
        if 0 <= x < W and 0 <= y < H:
            self.px[(x, y)] = c

    def ellipse(self, cx, cy, rx, ry, c, shade=None, hi=None):
        for y in range(int(cy - ry) - 1, int(cy + ry) + 2):
            for x in range(int(cx - rx) - 1, int(cx + rx) + 2):
                dx, dy = (x + 0.5 - cx) / rx, (y + 0.5 - cy) / ry
                d = dx * dx + dy * dy
                if d <= 1.0:
                    col = c
                    if shade and (dx * 0.6 + dy * 0.8) > 0.5:
                        col = shade
                    elif hi and (dx * 0.6 + dy * 0.8) < -0.6:
                        col = hi
                    self.set(x, y, col)

    def line(self, x0, y0, x1, y1, r, c, shade=None):
        n = int(max(abs(x1 - x0), abs(y1 - y0)) * 2) + 1
        for i in range(n + 1):
            t = i / n
            self.ellipse(x0 + (x1 - x0) * t, y0 + (y1 - y0) * t, r, r, c, shade)

    def poly(self, pts, c):
        ys = [p[1] for p in pts]
        for y in range(int(min(ys)), int(max(ys)) + 1):
            yc = y + 0.5
            xs = []
            for (x0, y0), (x1, y1) in zip(pts, pts[1:] + pts[:1]):
                if (y0 <= yc < y1) or (y1 <= yc < y0):
                    xs.append(x0 + (yc - y0) * (x1 - x0) / (y1 - y0))
            xs.sort()
            for a, b in zip(xs[::2], xs[1::2]):
                for x in range(int(round(a)), int(round(b))):
                    self.set(x, y, c)

    def outlined(self):
        out = dict(self.px)
        for (x, y) in self.px:
            for nx, ny in ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)):
                if (nx, ny) not in self.px and 0 <= nx < W and 0 <= ny < H:
                    out[(nx, ny)] = C["line"]
        self.px = out
        return self


def stack(layers):
    img = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    p = img.load()
    for l in layers:
        for (x, y), c in l.px.items():
            p[x, y] = c + (255,)
    return img


def ring_tail(l, pts, r):
    """a fluffy chain of circles along pts, coloured in rings, thickest in the middle"""
    path = []
    for (x0, y0), (x1, y1) in zip(pts, pts[1:]):
        for i in range(16):
            t = i / 16
            path.append((x0 + (x1 - x0) * t, y0 + (y1 - y0) * t))
    path.append(pts[-1])
    n = len(path)
    for i, (x, y) in enumerate(path):
        k = i / n
        band = int(k * 5) % 2 == 1 or k > 0.9
        rr = r * (0.75 + 0.35 * math.sin(min(k * 1.3, 1) * math.pi))
        l.ellipse(x, y, rr, rr, C["band"] if band else C["fur"], C["band_sh"] if band else C["fur_sh"])


def glyph(l, x, y, rows, c):
    for j, row in enumerate(rows):
        for i, ch in enumerate(row):
            if ch == "#":
                l.set(x + i, y + j, c)
            elif ch == "o":
                l.set(x + i, y + j, C["line"])


HEART = [" #.# ".replace(".", " "), "#####", " ### ", "  #  "]
HEART = ["##.##".replace(".", " "), "#####", " ### ", "  #  "]
STAR = [" # ", "###", " # "]
Z_BIG = ["###", "  #", " # ", "###"]
Z_SMALL = ["##", "##"]
EXCL = ["#", "#", "#", " ", "#"]
QUEST = ["## ", "  #", " # ", "   ", " # "]
NOTE = [" ##", " # ", " # ", "## "]
DROP = [" # ", "###", "###", " # "]


def fx_layer(fx, phase, top):
    """little effects drawn over Momo: 'zzz', 'stars', 'hearts', 'excl', 'quest', 'notes', 'sweat'"""
    l = Layer()
    for f in fx:
        if f == "zzz":
            for k in range(3):
                t = (phase + k / 3) % 1
                x = 30 + int(6 * t) + k
                y = top - 2 - int(10 * t)
                glyph(l, x, y, Z_BIG if k == 0 else Z_SMALL, C["zzz"])
        elif f == "stars":
            for k in range(3):
                a = 2 * math.pi * (phase + k / 3)
                glyph(l, 22 + 9 * math.cos(a), top - 2 + 2.5 * math.sin(a), STAR, C["star"])
        elif f == "hearts":
            for k in range(2):
                t = (phase + k / 2) % 1
                glyph(l, 13 + 18 * k + int(2 * math.sin(6 * t)), top + 2 - int(12 * t), HEART, C["heart"])
        elif f == "excl":
            glyph(l, 23, top - 7, EXCL, C["heart"])
        elif f == "quest":
            glyph(l, 31, top - 6, QUEST, C["note"])
        elif f == "notes":
            t = phase % 1
            glyph(l, 34 + int(3 * math.sin(6 * t)), top + 2 - int(10 * t), NOTE, C["note"])
        elif f == "sweat":
            glyph(l, 35, top + 6 + int(3 * (phase % 1)), DROP, C["sweat"])
    return l


# ------------------------------------------------------------------ front view

def eye_front(l, cx, cy, state, look=0):
    if state == "closed":
        for dx in (-2, -1, 0, 1, 2):
            l.set(cx + dx, cy + (0 if abs(dx) == 2 else 1), C["line"])
        return
    if state == "happy":  # ^ ^
        for dx, dy in ((-2, 1), (-1, 0), (0, -1), (1, 0), (2, 1)):
            l.set(cx + dx, cy + dy, C["line"])
        return
    if state == "dizzy":  # @ @
        for dx, dy in ((-1, -2), (0, -2), (1, -1), (1, 0), (0, 1), (-1, 1), (-2, 0), (-2, -1), (0, 0)):
            l.set(cx + dx, cy + dy, C["line"])
        return
    if state == "squint":  # > <
        for dx, dy in ((-2, -1), (-1, 0), (0, 0), (1, 0), (2, 1)):
            l.set(cx + dx, cy + dy, C["line"])
        return
    R = 4.3 if state != "wide" else 4.7
    for y in range(cy - 5, cy + 5):
        for x in range(cx - 5, cx + 5):
            dx, dy = x + 0.5 - cx, y + 0.5 - cy
            d = (dx / R) ** 2 + (dy / (R + 0.3)) ** 2
            if d <= 1:
                l.set(x, y, C["white"] if d < 0.62 else C["line"])
    ix = cx + look
    ir = 7.2 if state != "wide" else 5.0
    for y in range(cy - 4, cy + 4):
        for x in range(ix - 4, ix + 4):
            dx, dy = x + 0.5 - ix, y + 0.5 - (cy + 0.6)
            if dx * dx + dy * dy <= ir:
                l.set(x, y, C["iris_sh"] if dy > 1.2 else C["iris"])
    for x, y in ((ix - 1, cy), (ix, cy), (ix - 1, cy + 1), (ix, cy + 1)):
        l.set(x, y, C["pupil"])
    l.set(ix + 1, cy - 1, C["white"])
    l.set(ix + 1, cy - 2 if state == "wide" else cy - 1, C["white"])
    l.set(ix - 2, cy + 2, C["white"])
    if state == "half":
        for y in range(cy - 5, cy):
            for x in range(cx - 5, cx + 5):
                if (x, y) in l.px:
                    l.px[(x, y)] = C["fur"] if y < cy - 1 else C["line"]


def front(bob=0, sq=0, tilt=0, look=0, eyes="open", mouth="smile", arm_l=(-4, 4), arm_r=(4, 4),
          legs=(0, 0), lift=(0, 0), tail=0.0, ears=0, blush=True, sit=False, fx=(), phase=0.0, hx_off=0):
    """Baby Momo facing us. arm_* = paw offset from the shoulder (his right arm is on the screen's
    left). bob > 0 = lower. sq > 0 = squashed, < 0 = stretched. tilt = head tilt -1/0/1."""
    base = 47
    by = 40 + bob + max(sq, 0) + (2 if sit else 0)
    layers = []

    t = Layer()  # big fluffy tail, behind, to the screen's right, curling up
    sw = tail * 2.5
    ring_tail(t, [(29, by + 3), (35 + sw * 0.4, by + 2), (39 + sw, by - 3), (39 + sw * 1.3, by - 9)], 3.9)
    layers.append(t.outlined())

    for i, (lx, s) in enumerate(((21, -1), (27, 1))):  # stubby legs
        lg = Layer()
        x = lx + legs[i]
        if sit:
            lg.ellipse(x + s * 2, base - 1.5, 3.2, 2.2, C["fur"], C["fur_sh"])
            lg.ellipse(x + s * 2, base - 1, 2.0, 1.2, C["sole"])
        else:
            yb = base - lift[i]
            for y in range(by + 2, yb + 1):
                for xx in range(x - 2, x + 2):
                    lg.set(xx, y, C["fur_sh"] if xx == x + 1 else C["fur"])
            for xx in range(x - 2, x + 2):
                lg.set(xx, yb, C["sole"])
            lg.set(x - 3 if s < 0 else x + 2, yb, C["sole"])
        layers.append(lg.outlined())

    b = Layer()  # tiny round body
    b.ellipse(24, by, 7.2 + sq * 0.6, 5.8 - sq * 0.5, C["fur"], C["fur_sh"], C["fur_hi"])
    b.ellipse(24, by + 1.5, 3.5, 3, C["fur_hi"])
    layers.append(b.outlined())

    for (sx, (ax, ay)) in ((18, arm_l), (30, arm_r)):  # little arms
        a = Layer()
        sy = by - 2
        a.line(sx, sy, sx + ax, sy + ay, 1.6, C["fur"], C["fur_sh"])
        a.ellipse(sx + ax, sy + ay, 2.1, 2.1, C["fur"], C["fur_sh"])
        a.set(sx + ax + (1 if ax > 0 else -1), sy + ay, C["band"])
        layers.append(a.outlined())  # raised arms go behind the head: only the paws peek out

    hx = 24 + tilt + hx_off
    hy = 27 + bob + max(sq, 0) // 2 + min(sq, 0) + (2 if sit else 0)
    top = hy - 15

    ruff = Layer()  # white fluff on the sides of the head
    ruff.ellipse(hx - 12, hy + 2, 3.2, 5, C["white"], C["white_sh"])
    ruff.ellipse(hx + 12, hy + 2, 3.2, 5, C["white"], C["white_sh"])
    layers.append(ruff.outlined())

    for s in (-1, 1):  # small rounded ears
        e = Layer()
        up = ears + (s * tilt if tilt else 0)
        tx, ty = hx + s * 11, hy - 16 - up
        # rounded triangle: white rim, dark inside
        e.poly([(hx + s * 3, hy - 7), (tx - s * 2, ty + 1), (tx + s * 1, ty + 1), (hx + s * 14, hy - 2)], C["white"])
        e.ellipse(tx - s * 0.5, ty + 2, 2.2, 2.2, C["white"])
        e.poly([(hx + s * 6, hy - 7), (tx - s * 1, ty + 3), (hx + s * 12, hy - 4)], C["ear_in"])
        layers.append(e.outlined())

    h = Layer()  # big round head
    h.ellipse(hx, hy, 13.2, 11.2, C["fur"], C["fur_sh"], C["fur_hi"])
    h.outlined()
    for s in (-1, 1):
        for dx in (-1, 0, 1):
            h.set(hx + s * 5 + dx, hy - 5 + (s * tilt if tilt else 0) // 2, C["white"])
        h.set(hx + s * 5, hy - 6 + (s * tilt if tilt else 0) // 2, C["white"])
    if blush:
        for s in (-1, 1):
            h.set(hx + s * 10, hy + 6, C["blush"])
            h.set(hx + s * 10 - s, hy + 6, C["blush"])
    eye_front(h, hx - 6, hy + 2 - tilt, eyes, look)
    eye_front(h, hx + 6, hy + 2 + tilt, eyes, look)
    m = Layer()
    m.ellipse(hx + look * 0.3, hy + 7.5, 3.3, 2.5, C["white"], C["white_sh"])
    h.px.update(m.px)
    nx = int(hx + (1 if look > 0 else 0))
    h.set(nx - 1, hy + 6, C["nose"])
    h.set(nx, hy + 6, C["nose"])
    if mouth == "smile":
        h.set(nx - 2, hy + 8, C["line"])
        h.set(nx - 1, hy + 9, C["mouth"])
        h.set(nx, hy + 9, C["mouth"])
        h.set(nx + 1, hy + 8, C["line"])
    elif mouth == "open":
        for x in (nx - 2, nx - 1, nx, nx + 1):
            h.set(x, hy + 8, C["mouth"])
        h.set(nx - 1, hy + 9, C["tongue"])
        h.set(nx, hy + 9, C["tongue"])
    elif mouth == "o":
        for x, y in ((nx - 1, hy + 8), (nx, hy + 8), (nx - 1, hy + 9), (nx, hy + 9)):
            h.set(x, y, C["mouth"])
    elif mouth == "yawn":
        for y in (hy + 8, hy + 9, hy + 10):
            for x in range(nx - 2, nx + 2):
                h.set(x, y, C["mouth"])
        h.set(nx - 1, hy + 10, C["tongue"])
        h.set(nx, hy + 10, C["tongue"])
    elif mouth == "wobbly":
        for x, y in ((nx - 2, hy + 9), (nx - 1, hy + 8), (nx, hy + 9), (nx + 1, hy + 8)):
            h.set(x, y, C["line"])
    else:  # closed ".w."
        for x, y in ((nx - 2, hy + 8), (nx - 1, hy + 9), (nx, hy + 9), (nx + 1, hy + 8)):
            h.set(x, y, C["line"])
    layers.append(h)
    if fx:
        layers.append(fx_layer(fx, phase, top))
    return stack(layers)


# ------------------------------------------------------------------ side view (facing left)

def side(bob=0, step=0.0, stride=3.0, lift=2.0, lean=0, head_dy=0, tail=0.0, tail_up=0, eyes="open",
         mouth="smile", ears=0, arm=0.0, arm_up=0, crouch=0, fx=(), phase=0.0, nose=0):
    """baby Momo walking to the left. step = stride phase 0..1."""
    base = 47
    by = 40 + bob + crouch
    layers = []
    p = 2 * math.pi * step

    t = Layer()
    sw = tail * 2.2
    ring_tail(t, [(31, by + 1), (36, by - tail_up * 0.5 + sw * 0.3), (40, by - 4 - tail_up + sw), (42, by - 10 - tail_up + sw * 1.2)], 3.9)
    layers.append(t.outlined())

    def leg(offset, near):
        lg = Layer()
        ph = p + offset
        fx_ = 25 - stride * math.sin(ph)
        up = max(0.0, math.cos(ph)) * lift
        fy = base - up
        col, sh = (C["fur"], C["fur_sh"]) if near else (C["fur_sh"], C["band"])
        lg.line(26, by + 2, fx_, fy - 1.5, 2.0, col, sh)
        for xx in range(int(fx_) - 2, int(fx_) + 2):
            lg.set(xx, int(fy), C["sole"])
        return lg.outlined()

    layers.append(leg(math.pi, False))
    b = Layer()
    b.ellipse(26, by, 6.8, 5.8 - crouch * 0.3, C["fur"], C["fur_sh"], C["fur_hi"])
    layers.append(b.outlined())
    layers.append(leg(0.0, True))

    a = Layer()
    ax = 22 + 2 * math.sin(p) * arm - lean * 0.5
    ay = by + 1 - arm_up
    a.line(25, by - 2, ax - 1, ay, 1.6, C["fur"], C["fur_sh"])
    a.ellipse(ax - 1, ay, 2.0, 2.0, C["fur"], C["fur_sh"])
    arm_layer = a.outlined()
    if arm_up < 4:
        layers.append(arm_layer)

    hx, hy = 21 - lean, 27 + bob + head_dy + crouch
    top = hy - 15
    e = Layer()
    e.poly([(hx + 0, hy - 7), (hx + 5, hy - 17 - ears), (hx + 7, hy - 17 - ears), (hx + 11, hy - 5)], C["white"])
    e.ellipse(hx + 6, hy - 15 - ears, 1.8, 1.8, C["white"])
    e.poly([(hx + 3, hy - 7), (hx + 6, hy - 14 - ears), (hx + 9, hy - 6)], C["ear_in"])
    layers.append(e.outlined())

    h = Layer()
    h.ellipse(hx + 1, hy, 12, 10.8, C["fur"], C["fur_sh"], C["fur_hi"])
    h.ellipse(hx - 10 + nose * 0.5, hy + 4.5, 3.2, 2.6, C["white"], C["white_sh"])
    h.outlined()
    h.ellipse(hx + 5, hy + 3, 3.4, 3.8, C["white"], C["white_sh"])
    nx = hx - 13 + nose
    h.set(nx, hy + 3, C["nose"])
    h.set(nx + 1, hy + 3, C["nose"])
    h.set(nx, hy + 4, C["nose"])
    if mouth in ("smile", "open"):
        h.set(hx - 11, hy + 6, C["mouth"])
        h.set(hx - 10, hy + 6, C["mouth"])
        h.set(hx - 9, hy + 5, C["line"])
    elif mouth == "o":
        h.set(hx - 11, hy + 6, C["mouth"])
        h.set(hx - 11, hy + 7, C["mouth"])
    for x in (hx - 6, hx - 5, hx - 4):
        h.set(x, hy - 5, C["white"])
    ex, ey = hx - 5, hy + 1
    if eyes == "closed":
        for dx in (-2, -1, 0, 1):
            h.set(ex + dx, ey + 1, C["line"])
    elif eyes == "happy":
        for dx, dy in ((-2, 1), (-1, 0), (0, 0), (1, 1)):
            h.set(ex + dx, ey + dy, C["line"])
    else:
        R = 3.6 if eyes == "wide" else 3.2
        for y in range(ey - 5, ey + 5):
            for x in range(ex - 5, ex + 4):
                dx, dy = x + 0.5 - ex, y + 0.5 - ey
                d = (dx / (R - 0.4)) ** 2 + (dy / R) ** 2
                if d <= 1:
                    h.set(x, y, C["white"] if d < 0.55 else C["line"])
        for x in (ex - 2, ex - 1):
            for y in (ey - 1, ey, ey + 1):
                h.set(x, y, C["iris"])
        h.set(ex - 2, ey, C["pupil"])
        h.set(ex - 2, ey + 1, C["pupil"])
        h.set(ex - 1, ey - 1, C["white"])
    layers.append(h)
    if arm_up >= 4:
        layers.append(arm_layer)
    if fx:
        layers.append(fx_layer(fx, phase, top))
    return stack(layers)


# ------------------------------------------------------------------ curled up asleep

def curl(breath=0, fx=(), phase=0.0, eyes="closed", tail_over=True):
    """lying curled in a ball, head on the left resting on his paws, tail wrapped round"""
    layers = []
    b = Layer()
    b.ellipse(27, 41 - breath * 0.5, 11 + breath * 0.3, 5.5 + breath * 0.5, C["fur"], C["fur_sh"], C["fur_hi"])
    layers.append(b.outlined())
    e = Layer()
    e.ellipse(13, 31, 3.6, 3.8, C["white"], C["white_sh"])
    e.ellipse(13.5, 32, 1.8, 2.2, C["ear_in"])
    e.ellipse(22, 31, 3.6, 3.8, C["white"], C["white_sh"])
    e.ellipse(21.5, 32, 1.8, 2.2, C["ear_in"])
    layers.append(e.outlined())
    h = Layer()
    h.ellipse(18, 39, 10, 8, C["fur"], C["fur_sh"], C["fur_hi"])
    h.outlined()
    h.ellipse(14, 43, 3, 2.2, C["white"], C["white_sh"])
    h.set(13, 42, C["nose"])
    h.set(14, 42, C["nose"])
    for dx in (-1, 0, 1):
        h.set(14 + dx, 35, C["white"])
        h.set(21 + dx, 35, C["white"])
    if eyes == "closed":
        for x, y in ((12, 39), (13, 40), (14, 40), (15, 39), (19, 39), (20, 40), (21, 40), (22, 39)):
            h.set(x, y, C["line"])
    else:
        eye_front(h, 13, 39, "half")
        eye_front(h, 21, 39, "half")
    h.set(10, 44, C["blush"])
    h.set(25, 44, C["blush"])
    layers.append(h)
    p = Layer()  # paws under the chin
    p.ellipse(16, 46, 2.4, 1.4, C["fur"], C["fur_sh"])
    p.ellipse(22, 46, 2.4, 1.4, C["fur"], C["fur_sh"])
    layers.append(p.outlined())
    if tail_over:
        t = Layer()
        ring_tail(t, [(37, 42), (39, 46), (32, 46.5), (25, 46)], 3.0)
        layers.append(t.outlined())
    if fx:
        layers.append(fx_layer(fx, phase, 30))
    return stack(layers)


def rot(img, quarter):
    """pixel-perfect rotation by quarter turns around the frame centre (for tumbling)"""
    return img.rotate(-90 * quarter, resample=Image.NEAREST)


# ------------------------------------------------------------------ animations

def blink_eyes(i, at, base="open"):
    if i == at or i == at + 2:
        return "half"
    if i == at + 1:
        return "closed"
    return base


def a_idle():
    fr, n = [], 32
    for i in range(n):
        ph = 2 * math.pi * i / n
        bob = 1 if math.sin(ph) > 0.2 else 0
        fr.append(front(bob=bob, tail=math.sin(ph * 2), eyes=blink_eyes(i, 24),
                        arm_l=(-3, 4 + bob), arm_r=(3, 4 + bob), ears=1 if i in (10, 11) else 0))
    return fr, 10, True, "front"


def a_watch(side_):
    def f():
        fr, n = [], 16
        for i in range(n):
            ph = 2 * math.pi * i / n
            bob = 1 if math.sin(ph) > 0.2 else 0
            fr.append(front(bob=bob, look=2 * side_, tilt=side_ if i % 16 >= 6 else 0, tail=math.sin(ph),
                            eyes=blink_eyes(i, 12), arm_l=(-3, 4), arm_r=(3, 4)))
        return fr, 8, True, "front"
    return f


def a_look_around():
    fr = []
    seq = [0] * 4 + [-1] * 8 + [0] * 3 + [1] * 8 + [0] * 3
    for i, s in enumerate(seq):
        fr.append(front(look=2 * s, tilt=s, tail=0.5 * s, eyes=blink_eyes(i, 13),
                        fx=("quest",) if 18 <= i <= 22 else (), arm_l=(-3, 4), arm_r=(3, 4)))
    return fr, 8, False, "front"


def a_walk():
    fr, n = [], 12
    for i in range(n):
        st = i / n
        bob = -1 if (i % 6) in (2, 3) else 0
        fr.append(side(bob=bob, step=st, tail=math.sin(2 * math.pi * st + 1), arm=1.0, stride=3.0))
    return fr, 12, True, "side"


def a_run():
    fr, n = [], 8
    for i in range(n):
        st = i / n
        bob = -2 if (i % 4) in (1, 2) else 0
        fr.append(side(bob=bob, step=st, stride=5, lift=3.5, lean=2, tail=math.sin(2 * math.pi * st) * 1.5,
                       arm=2.0, ears=-1, mouth="open"))
    return fr, 16, True, "side"


def a_sniff():
    fr = []
    for i in range(20):
        nose = 1 if i % 4 in (1, 2) else 0
        fr.append(side(head_dy=3, lean=2, crouch=1, nose=nose, tail=0.6 * math.sin(i / 3), tail_up=2,
                       eyes="half" if i % 10 > 6 else "open", mouth="closed"))
    return fr, 10, False, "side"


def a_sit_down():
    return [front(bob=1, arm_l=(-3, 4), arm_r=(3, 4)),
            front(sq=1, bob=1, arm_l=(-4, 3), arm_r=(4, 3), eyes="half"),
            front(sit=True, sq=1, arm_l=(-2, 5), arm_r=(2, 5)),
            front(sit=True, arm_l=(-2, 5), arm_r=(2, 5))], 10, False, "front"


def a_stand_up():
    fr, *rest = a_sit_down()
    return fr[::-1], *rest


def a_sit():
    fr, n = [], 24
    for i in range(n):
        ph = 2 * math.pi * i / n
        bob = 1 if math.sin(ph) > 0.3 else 0
        fr.append(front(sit=True, bob=bob, tail=0.6 * math.sin(ph), eyes=blink_eyes(i, 18),
                        arm_l=(-2, 5), arm_r=(2, 5), mouth="closed"))
    return fr, 8, True, "front"


def a_yawn():
    fr = []
    plan = [("closed", "smile", 0, 0)] + [("closed", "o", 0, -2)] * 2 + [("closed", "yawn", -1, -12)] * 7 + \
           [("closed", "o", 0, -3)] * 2 + [("half", "closed", 0, 0)] * 3 + [("open", "closed", 0, 0)] * 2
    for eyes, mouth, bob, arms in plan:
        stretch = arms < -5
        fr.append(front(sit=True, bob=bob, sq=-1 if stretch else 0, eyes=eyes, mouth=mouth,
                        arm_l=(-10, arms) if stretch else (-2, 5), arm_r=(10, arms) if stretch else (2, 5)))
    return fr, 8, False, "front"


def a_lie_down():
    return [front(sit=True, eyes="half", mouth="closed", arm_l=(-2, 5), arm_r=(2, 5)),
            front(sit=True, bob=2, sq=1, eyes="half", mouth="closed", arm_l=(-3, 5), arm_r=(3, 5)),
            curl(eyes="half", tail_over=False), curl(eyes="half"), curl()], 7, False, "front"


def a_sleep():
    fr, n = [], 24
    for i in range(n):
        breath = 1 if (i // 6) % 2 == 0 else 0
        fr.append(curl(breath=breath, fx=("zzz",), phase=i / n))
    return fr, 6, True, "front"


def a_wake():
    fr = [curl(), curl(eyes="half"), curl(eyes="half", tail_over=False),
          front(sit=True, bob=2, sq=1, eyes="half", mouth="closed", arm_l=(-3, 5), arm_r=(3, 5)),
          front(sit=True, eyes="half", mouth="closed", arm_l=(-2, 5), arm_r=(2, 5))]
    for k in range(6):  # big baby stretch
        fr.append(front(sit=True, sq=-1, bob=-1, eyes="closed", mouth="yawn" if k < 4 else "o", arm_l=(-10, -12), arm_r=(10, -12)))
    for k in range(4):
        fr.append(front(sit=True, eyes=blink_eyes(k, 1), mouth="smile", arm_l=(-2, 5), arm_r=(2, 5)))
    return fr, 8, False, "front"


def a_scratch():
    fr = []
    for i in range(18):
        k = 1 if i % 2 else 0
        fr.append(front(sit=True, tilt=1, eyes="squint" if 2 < i < 15 else "half", mouth="closed",
                        arm_l=(-2, 5), arm_r=(9 + k, -12 + k), tail=0.4 * math.sin(i)))
    return fr, 12, False, "front"


def a_wave():
    fr = []
    for i in range(16):
        x = (-10, -12, -10, -8)[i % 4]
        fr.append(front(arm_l=(x, -10), arm_r=(3, 4), eyes="happy" if 4 <= i < 12 else "open",
                        mouth="open", tilt=-1 if i % 8 < 4 else 0, tail=math.sin(i)))
    return fr, 10, False, "front"


def a_happy():
    fr = []
    for i in range(20):
        up = 1 if i % 4 < 2 else 0
        fr.append(front(bob=-up, sq=0, eyes="happy", mouth="open", tail=1.4 * math.sin(i * 1.6),
                        arm_l=(-5, -1), arm_r=(5, -1), tilt=1 if i % 8 < 4 else -1, fx=("hearts",), phase=i / 20))
    return fr, 10, False, "front"


def a_crouch():
    return [front(sq=1, bob=1, arm_l=(-4, 3), arm_r=(4, 3), mouth="closed"),
            front(sq=2, bob=2, arm_l=(-5, 2), arm_r=(5, 2), mouth="closed", eyes="happy"),
            front(sq=3, bob=2, arm_l=(-5, 2), arm_r=(5, 2), mouth="closed", eyes="happy")], 14, False, "front"


def a_air():
    fr = []
    for i in range(4):
        k = (0, 1, 0, -1)[i]
        fr.append(front(sq=-1, bob=-1, arm_l=(-8, -6 - k), arm_r=(8, -6 + k), lift=(2 + k, 2 - k),
                        legs=(-1, 1), mouth="o", ears=1, eyes="wide"))
    return fr, 10, True, "front"


def a_fall_scared():
    fr = []
    for i in range(4):
        k = (0, 1, 0, -1)[i]
        fr.append(front(sq=-1, bob=-1, arm_l=(-9, -7 - k), arm_r=(9, -7 + k), lift=(3 + k, 3 - k),
                        legs=(-1, 1), mouth="o", ears=2, eyes="wide", fx=("excl",), blush=False))
    return fr, 12, True, "front"


def a_tumble():
    base = front(sq=-1, arm_l=(-8, -6), arm_r=(8, -6), lift=(2, 2), mouth="o", eyes="dizzy")
    return [rot(base, q) for q in range(4)], 12, True, "front"


def a_land():
    return [front(sq=3, bob=2, arm_l=(-6, 1), arm_r=(6, 1), mouth="closed", eyes="happy"),
            front(sq=2, bob=1, arm_l=(-5, 2), arm_r=(5, 2), mouth="closed", eyes="happy"),
            front(sq=-1, arm_l=(-4, 3), arm_r=(4, 3)),
            front(sq=0, arm_l=(-3, 4), arm_r=(3, 4))], 12, False, "front"


def a_land_hard():
    fr = [front(sq=3, bob=3, arm_l=(-8, 2), arm_r=(8, 2), eyes="squint", mouth="wobbly")] * 3
    fr += [front(sit=True, sq=2, arm_l=(-5, 4), arm_r=(5, 4), eyes="dizzy", mouth="wobbly")] * 2
    return fr, 10, False, "front"


def a_dizzy():
    fr = []
    for i in range(24):
        fr.append(front(sit=True, hx_off=(0, 1, 0, -1)[i % 4], tilt=(0, 1, 0, -1)[(i // 2) % 4],
                        eyes="dizzy", mouth="wobbly", arm_l=(-3, 5), arm_r=(3, 5), fx=("stars",), phase=i / 12))
    return fr, 10, False, "front"


def a_trip():
    fr = []
    for i in range(4):  # stumbles on his own feet
        fr.append(side(step=0.25 + i * 0.1, lean=i, head_dy=i // 2, eyes="wide", mouth="o", arm_up=i, stride=4))
    flat = side(step=0.25, lean=3, eyes="closed", mouth="o", arm_up=5)
    fr += [rot(flat, -1)] * 2  # face-plant (rotated onto his face)
    face_down = rot(side(eyes="closed", mouth="closed"), -1)
    fr += [face_down] * 6
    fr += [side(crouch=2, eyes="squint", mouth="wobbly", fx=("sweat",), phase=i / 6) for i in range(6)]
    fr += [side(eyes=blink_eyes(i, 1), mouth="smile") for i in range(4)]
    return fr, 10, False, "side"


def a_teeter():
    fr = []
    for i in range(16):
        k = math.sin(2 * math.pi * i / 8)
        fr.append(side(lean=3 + int(k), head_dy=1, arm=3.0, arm_up=int(3 + 2 * k), step=0.25 * k,
                       eyes="wide", mouth="o", tail=-k, tail_up=3, fx=("sweat",), phase=i / 16))
    return fr, 10, True, "side"


def a_bump():
    fr = [side(lean=-1, eyes="squint", mouth="o")] * 2
    fr += [front(sit=True, sq=2, eyes="squint", mouth="wobbly", arm_l=(-2, 5), arm_r=(9, -12), fx=("stars",), phase=i / 8)
           for i in range(8)]
    fr += [front(sit=True, eyes="half", mouth="wobbly", arm_l=(-2, 5), arm_r=(9, -12 + (i % 2)), tilt=1) for i in range(6)]
    return fr, 10, False, "front"


def a_pounce_ready():
    fr = []
    for i in range(14):
        w = 1 if i % 2 else -1
        fr.append(side(crouch=3, lean=1, head_dy=1, tail=w * 1.2, tail_up=4, eyes="wide", mouth="closed",
                       ears=1, step=0.0, stride=1))
    return fr, 12, False, "side"


def a_leap():
    return [side(lean=3, step=0.5, stride=6, lift=1, arm_up=5, eyes="wide", mouth="open", tail=-1, ears=-1),
            side(lean=3, step=0.6, stride=6, lift=2, arm_up=5, eyes="wide", mouth="open", tail=-1.5, ears=-1)], 10, True, "side"


def a_held():
    fr = []
    for i in range(12):
        k = math.sin(2 * math.pi * i / 6)
        fr.append(front(arm_l=(-10, -10), arm_r=(10, -10), lift=(int(2 + 2 * k), int(2 - 2 * k)),
                        legs=(int(-1 + k), int(1 + k)), mouth="o" if i < 8 else "smile", tail=k, ears=-1,
                        eyes="wide" if i < 8 else "open"))
    return fr, 10, True, "front"


def a_surprised():
    fr = [front(eyes="wide", mouth="o", ears=2, sq=-1, bob=-1, fx=("excl",), arm_l=(-6, -2), arm_r=(6, -2))] * 6
    fr += [front(eyes="wide", mouth="o", ears=1, fx=("excl",), arm_l=(-4, 2), arm_r=(4, 2))] * 4
    return fr, 10, False, "front"


def a_dance():
    fr = []
    for i in range(24):
        s = 1 if (i // 4) % 2 == 0 else -1
        up = i % 2
        fr.append(front(bob=-up, hx_off=s, arm_l=(-10 if s > 0 else -4, -10 if s > 0 else 3),
                        arm_r=(10 if s < 0 else 4, -10 if s < 0 else 3),
                        lift=(up * 2 if s > 0 else 0, up * 2 if s < 0 else 0), eyes="happy", mouth="open",
                        tail=s * 1.3, fx=("notes",), phase=i / 12))
    return fr, 10, False, "front"


ANIMS = {
    "idle": a_idle, "watch_l": a_watch(-1), "watch_r": a_watch(1), "look_around": a_look_around,
    "walk": a_walk, "run": a_run, "sniff": a_sniff,
    "sit_down": a_sit_down, "sit": a_sit, "stand_up": a_stand_up, "yawn": a_yawn, "scratch": a_scratch,
    "lie_down": a_lie_down, "sleep": a_sleep, "wake": a_wake,
    "wave": a_wave, "happy": a_happy, "dance": a_dance, "surprised": a_surprised,
    "crouch": a_crouch, "air": a_air, "fall_scared": a_fall_scared, "tumble": a_tumble,
    "land": a_land, "land_hard": a_land_hard, "dizzy": a_dizzy,
    "trip": a_trip, "teeter": a_teeter, "bump": a_bump,
    "pounce_ready": a_pounce_ready, "leap": a_leap, "held": a_held,
}


def main():
    for old in list(OUT.glob("*/anim.json")):
        for f in old.parent.glob("*"):
            f.unlink()
        old.parent.rmdir()
    rows, total = [], 0
    for name, fn in ANIMS.items():
        frames, fps, looping, view = fn()
        d = OUT / name
        d.mkdir(parents=True, exist_ok=True)
        for i, f in enumerate(frames):
            f.save(d / f"{i:03d}.png")
        speed = {"walk": 22, "run": 52}.get(name, 0)
        meta = {"fps": fps, "looping": looping, "anchor": [24, 47], "view": view, "pixel": True,
                "grab": [24, 14], "speed": speed}
        (d / "anim.json").write_text(json.dumps(meta, indent=1))
        rows.append((name, frames))
        total += len(frames)
    print(f"{len(rows)} animations, {total} frames")
    if "--sheet" in sys.argv:
        z, cols = 3, 16
        lines = sum((len(f) + cols - 1) // cols for _, f in rows)
        sheet = Image.new("RGBA", (cols * W * z, lines * H * z), (120, 170, 200, 255))
        r = 0
        for _, frames in rows:
            for i, f in enumerate(frames):
                sheet.alpha_composite(f.resize((W * z, H * z), Image.NEAREST), ((i % cols) * W * z, (r + i // cols) * H * z))
            r += (len(frames) + cols - 1) // cols
        sheet.save(Path(__file__).parent / "preview.png")


if __name__ == "__main__":
    main()
