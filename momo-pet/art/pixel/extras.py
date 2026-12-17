"""Extras drawn on top of the user's own Momo frames, never redrawing him:
glasses (clear or dark), a guitar with a strumming paw, music notes, a "!" of surprise,
and a head nod (the head moves one pixel down / up, the body stays put).

Everything is plain pixel art on the 80 x 72 frames, in colours that sit with his palette.
"""

from PIL import Image
import numpy as np

OUTLINE = (34, 14, 18, 255)
WOOD = (196, 120, 58, 255)
WOOD_LIGHT = (232, 164, 86, 255)
WOOD_DARK = (120, 62, 34, 255)
NECK = (92, 50, 30, 255)
STRING = (250, 236, 210, 255)
PAW = (74, 34, 34, 255)
PAW_LIGHT = (110, 56, 50, 255)
LENS = (190, 225, 245)
SHADE = (30, 26, 40)
NOTE = (255, 238, 214, 255)
BANG = (255, 92, 60, 255)


def _arr(im):
    return np.array(im.convert("RGBA")).copy()


def find_eyes(im):
    """the two eyes: small, very dark blobs inside the head (not the outline). (left, right) centres"""
    a = _arr(im)
    h, w = a.shape[:2]
    alpha = a[..., 3] > 0
    lum = a[..., :3].astype(int).sum(-1)
    dark = alpha & (lum < 150)
    # inside: no transparent pixel within 2 px
    inside = alpha.copy()
    for dy in range(-2, 3):
        for dx in range(-2, 3):
            inside &= np.roll(np.roll(alpha, dy, 0), dx, 1)
    cand = dark & inside
    cand[int(h * 0.75):] = False  # eyes are in the head, well above the feet
    seen = np.zeros_like(cand)
    blobs = []
    for y in range(h):
        for x in range(w):
            if cand[y, x] and not seen[y, x]:
                stack, pts = [(y, x)], []
                seen[y, x] = True
                while stack:
                    cy, cx = stack.pop()
                    pts.append((cy, cx))
                    for ny, nx in ((cy + 1, cx), (cy - 1, cx), (cy, cx + 1), (cy, cx - 1)):
                        if 0 <= ny < h and 0 <= nx < w and cand[ny, nx] and not seen[ny, nx]:
                            seen[ny, nx] = True
                            stack.append((ny, nx))
                if 4 <= len(pts) <= 40:
                    ys, xs = zip(*pts)
                    blobs.append((len(pts), sum(xs) / len(xs), sum(ys) / len(ys), max(ys) - min(ys) + 1))
    best = None
    for i in range(len(blobs)):
        for j in range(len(blobs)):
            if i == j:
                continue
            a1, b1 = blobs[i], blobs[j]
            dx, dy = b1[1] - a1[1], abs(b1[2] - a1[2])
            if 8 <= dx <= 22 and dy <= 5 and a1[3] >= 3 and b1[3] >= 3:
                score = a1[0] + b1[0] - dy * 3
                if best is None or score > best[0]:
                    best = (score, (round(a1[1]), round(a1[2])), (round(b1[1]), round(b1[2])))
    return None if best is None else (best[1], best[2])


def _put(a, x, y, c):
    if 0 <= y < a.shape[0] and 0 <= x < a.shape[1]:
        a[y, x] = c


def _tint(a, x, y, c, k):
    if 0 <= y < a.shape[0] and 0 <= x < a.shape[1] and a[y, x, 3] > 0:
        a[y, x, :3] = (a[y, x, :3] * (1 - k) + np.array(c) * k).astype(np.uint8)


def glasses(im, eyes, dark=False):
    """round little glasses over his eyes (dark = sunglasses)"""
    a = _arr(im)
    (lx, ly), (rx, ry) = eyes
    for (cx, cy) in ((lx, ly), (rx, ry)):
        # lens 7 x 6 with cut corners, outline around it
        for y in range(cy - 3, cy + 3):
            for x in range(cx - 3, cx + 4):
                corner = (x in (cx - 3, cx + 3)) and (y in (cy - 3, cy + 2))
                if corner:
                    continue
                edge = x in (cx - 3, cx + 3) or y in (cy - 3, cy + 2)
                if edge:
                    _put(a, x, y, OUTLINE)
                elif dark:
                    _tint(a, x, y, SHADE, 0.88)
                else:
                    _tint(a, x, y, LENS, 0.28)
        # a shine on the glass
        _put(a, cx - 1, cy - 2, (255, 255, 255, 255) if dark else (255, 255, 255, 255))
    # bridge, and a bit of the arms towards the ears
    for x in range(lx + 4, rx - 3):
        _put(a, x, round(ly + (ry - ly) * (x - lx) / max(1, rx - lx)) - 1, OUTLINE)
    for i in range(1, 4):
        _put(a, lx - 3 - i, ly - 2, OUTLINE)
        _put(a, rx + 3 + i, ry - 2, OUTLINE)
    return Image.fromarray(a)


def nod(im, eyes, dy):
    """move the head (everything above the chin, right of the tail) dy pixels; body stays"""
    if dy == 0:
        return im
    a = _arr(im)
    out = a.copy()
    (lx, ly), (rx, ry) = eyes
    chin = max(ly, ry) + 9
    x0 = max(0, lx - 20)
    head = a[:chin, x0:].copy()
    out[:chin, x0:] = 0
    if dy > 0:
        out[dy:chin, x0:] = head[: chin - dy]
        out[chin - 1 + dy:chin + dy, x0:][head[chin - 1:chin, :, 3] > 0] = head[chin - 1:chin][head[chin - 1:chin, :, 3] > 0]
    else:
        out[: chin + dy, x0:] = head[-dy:]
        out[chin + dy:chin, x0:] = np.where(head[chin - 1:chin, :, 3:4] > 0, head[chin - 1:chin], a[chin + dy:chin, x0:])
    # under the moved head, keep the body pixels that were there
    keep = (out[..., 3] == 0) & (a[..., 3] > 0)
    keep[:chin - 1] = False
    out[keep] = a[keep]
    return Image.fromarray(out)


def guitar(im, eyes, strum):
    """a guitar held across his tummy, neck up to the left; his paw strums (strum = 0 / 1)"""
    a = _arr(im)
    h, w = a.shape[:2]
    (lx, ly), (rx, ry) = eyes
    chin = max(ly, ry) + 9
    G = 1.4  # size of the guitar
    bx, by = (lx + rx) / 2 + 7, chin + 13  # centre of the big round part, on his tummy
    ux, uy = -0.88, -0.47  # along the guitar, towards the head of the neck
    vx, vy = -uy, ux
    region = {}
    for y in range(h):
        for x in range(w):
            dx, dy = x + 0.5 - bx, y + 0.5 - by
            u, v = dx * ux + dy * uy, dx * vx + dy * vy
            r = None
            u, v = u / G, v / G
            if (u - 0) ** 2 + v * v <= 8.2 ** 2 or (u - 9.5) ** 2 + v * v <= 6.2 ** 2 or (4 < u < 10 and abs(v) <= 5.5):
                r = "body"
                if (u - 6) ** 2 + v * v <= 2.4 ** 2:
                    r = "hole"
                elif -4.5 <= u <= -3.2 and abs(v) <= 3:
                    r = "bridge"
                elif abs(v) < 0.45 and -3.2 < u < 15.5:
                    r = "string"
                elif v < -3 and u > 1:
                    r = "shine"
                elif v > 4.5 or u < -5.5:
                    r = "shade"
            elif 15 <= u <= 27 and abs(v) <= 1.5:
                r = "string" if abs(v) < 0.45 else "neck"
            elif 27 < u <= 31 and abs(v) <= 2.3:
                r = "head"
            if r:
                region[(x, y)] = r
    col = {"body": WOOD, "shine": WOOD_LIGHT, "shade": WOOD_DARK, "hole": OUTLINE, "bridge": OUTLINE,
           "string": STRING, "neck": NECK, "head": WOOD_DARK}
    for (x, y), r in region.items():
        edge = any((x + dx, y + dy) not in region for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)))
        _put(a, x, y, OUTLINE if edge and r not in ("string",) else col[r])
    # tuning pegs
    for t in (28.3, 30.3):
        for sgn in (-1, 1):
            px = bx + ux * t * G + vx * 3.2 * G * sgn
            py = by + uy * t * G + vy * 3.2 * G * sgn
            _put(a, int(px), int(py), STRING)
    # the strumming paw, over the strings near the hole: up / down with the beat
    sx = int(bx + (ux * 2.5 + vx * (-2.8 if strum else 2.2)) * G) - 2
    sy = int(by + (uy * 2.5 + vy * (-2.8 if strum else 2.2)) * G) - 1
    _paw(a, sx, sy)
    # the other paw on the neck
    nx = int(bx + ux * 21 * G) - 1
    ny = int(by + uy * 21 * G) - 1
    _paw(a, nx, ny, small=True)
    return Image.fromarray(a)


def _paw(a, x, y, small=False):
    shape = ["oPPo", "PpPP", "oPPo"] if not small else ["oPo", "PpP", "oPo"]
    for r, row in enumerate(shape):
        for c, ch in enumerate(row):
            _put(a, x + c, y + r, {"o": OUTLINE, "P": PAW, "p": PAW_LIGHT}[ch])


NOTE_SHAPES = [
    ["..ooo", "..o.o", "..o..", "..o..", "ooo..", "ooo.."],  # a quaver
    ["oooooo", "o....o", "o....o", "o....o", "oo..oo", "oo..oo"],  # two joined notes
]


def note(im, x, y, kind=0):
    a = _arr(im)
    for r, row in enumerate(NOTE_SHAPES[kind]):
        for c, ch in enumerate(row):
            if ch == "o":
                _put(a, x + c, y + r, NOTE)
                # thin dark edge on the right/below so it reads on any background
                if c + 1 >= len(row) or row[c + 1] != "o":
                    _put(a, x + c + 1, y + r, OUTLINE)
    return Image.fromarray(a)


def bang(im, x, y):
    """a "!" of surprise"""
    a = _arr(im)
    for r in range(7):
        if r == 5:
            continue
        for c in range(2):
            _put(a, x + c, y + r, BANG)
        _put(a, x - 1, y + r, OUTLINE)
        _put(a, x + 2, y + r, OUTLINE)
    _put(a, x, y - 1, OUTLINE)
    _put(a, x + 1, y - 1, OUTLINE)
    return Image.fromarray(a)


# ----------------------------------------------------------------- more little things

PINK = (255, 110, 140, 255)
PINK_LIGHT = (255, 190, 205, 255)
GOLD = (255, 214, 90, 255)
GOLD_LIGHT = (255, 246, 190, 255)
DROP = (150, 210, 255, 255)
DROP_LIGHT = (235, 248, 255, 255)
BAND = (60, 150, 175, 255)
BAND_LIGHT = (130, 210, 225, 255)
GREEN = (96, 170, 70, 255)
GREEN_LIGHT = (160, 215, 110, 255)
GREEN_DARK = (50, 110, 45, 255)
MUG = (245, 240, 230, 255)
MUG_SHADE = (200, 190, 180, 255)
COFFEE = (110, 62, 40, 255)
STEAM = (255, 255, 255, 200)


def _sprite(a, x, y, rows, cols):
    for r, row in enumerate(rows):
        for c, ch in enumerate(row):
            if ch != ".":
                _put(a, x + c, y + r, cols[ch])


def head_box(im):
    """top of his head and its middle, for things floating above him"""
    a = _arr(im)
    al = a[..., 3] > 0
    ys = np.nonzero(al.any(1))[0]
    top = int(ys[0])
    xs = np.nonzero(al[top:top + 14].any(0))[0]
    return top, int((xs[0] + xs[-1]) / 2), int(xs[0]), int(xs[-1])


HEART = [".oo.oo.", "oPPoPPo", "oPpPPPo", ".oPPPo.", "..oPo..", "...o..."]


def heart(im, x, y):
    a = _arr(im)
    _sprite(a, x, y, HEART, {"o": OUTLINE, "P": PINK, "p": PINK_LIGHT})
    return Image.fromarray(a)


STAR = ["...o...", "..oSo..", "ooSsSoo", "oSsssSo", "ooSsSoo", "..oSo..", "...o..."]


def stars(im, phase):
    """three little stars going round above his head (dizzy)"""
    a = _arr(im)
    top, cx, _, _ = head_box(im)
    for k in range(3):
        ang = phase + k * 2.094
        x = int(cx + 15 * np.cos(ang)) - 3
        y = int(top + 1 + 5 * np.sin(ang)) - 3
        _sprite(a, x, y, STAR, {"o": OUTLINE, "S": GOLD, "s": GOLD_LIGHT})
    return Image.fromarray(a)


QUESTION = [".ooo.", "oQQQo", "o.oQo", "..oQo", ".oQo.", ".oQo.", "..o..", ".oQo.", "..o.."]


def question(im, x, y):
    a = _arr(im)
    _sprite(a, x, y, QUESTION, {"o": OUTLINE, "Q": GOLD})
    return Image.fromarray(a)


SWEAT = ["...o...", "..oDo..", ".oDDDo.", "oDdDDDo", "oDdDDDo", "oDDDDDo", ".ooooo."]


def sweat(im, x, y):
    a = _arr(im)
    _sprite(a, x, y, SWEAT, {"o": OUTLINE, "D": DROP, "d": DROP_LIGHT})
    return Image.fromarray(a)


def headphones(im, eyes):
    """a headband over his head, round cups on both sides of his face"""
    a = _arr(im)
    (lx, ly), (rx, ry) = eyes
    top, _, _, _ = head_box(im)
    cl = (lx - 10, ly - 4)
    cr = (rx + 9, ry - 4)
    # band: an arc from cup to cup over the top of the head
    n = 40
    for i in range(n + 1):
        t = i / n
        x = cl[0] + (cr[0] - cl[0]) * t
        ybase = cl[1] + (cr[1] - cl[1]) * t
        y = ybase - (ybase - (top + 9)) * (1 - (2 * t - 1) ** 2) * 1.0
        _put(a, int(x), int(y) - 1, OUTLINE)
        _put(a, int(x), int(y), BAND)
        _put(a, int(x), int(y) + 1, OUTLINE)
    cup = [".ooo.", "oBBBo", "oBbBo", "oBBBo", "oBBBo", "oBBBo", ".ooo."]
    for (x, y) in (cl, cr):
        _sprite(a, x - 2, y - 3, cup, {"o": OUTLINE, "B": BAND, "b": BAND_LIGHT})
    return Image.fromarray(a)


def bamboo(im, eyes, bite):
    """a bamboo stick in his paws, up to his mouth; bite = how much is eaten (0..3)"""
    a = _arr(im)
    (lx, ly), (rx, ry) = eyes
    mx, my = (lx + rx) // 2 + 2, max(ly, ry) + 6  # his mouth
    top = my - 3 + bite * 2
    for y in range(top, my + 22):
        x = mx + (y - my) // 4
        _put(a, x - 2, y, OUTLINE)
        _put(a, x - 1, y, GREEN_LIGHT)
        _put(a, x, y, GREEN)
        _put(a, x + 1, y, GREEN_DARK)
        _put(a, x + 2, y, OUTLINE)
        if (y - my) % 7 == 3:  # the joints
            for d in range(-1, 2):
                _put(a, x + d, y, GREEN_DARK)
    _put(a, mx - 1, top - 1, OUTLINE)
    _put(a, mx, top - 1, OUTLINE)
    _put(a, mx + 1, top - 1, OUTLINE)
    # a leaf sticking out
    leaf = ["....oo", "..ooLo", ".oLLo.", "oLlo..", ".oo..."]
    _sprite(a, mx + 3, my + 8, leaf, {"o": OUTLINE, "L": GREEN, "l": GREEN_LIGHT})
    # his paws holding it
    _paw(a, mx + (14 // 4) - 2, my + 13)
    _paw(a, mx + (19 // 4) - 2, my + 18)
    return Image.fromarray(a)


MUG_ROWS = [
    "oooooooo...",
    "oCCCCCCo...",
    "oMMMMMMoooo",
    "oMMPMMMo..o",
    "oMPPPMMo..o",
    "oMMPMMMo..o",
    "omMMMMMoooo",
    "ommMMMmo...",
    ".oooooo....",
]


def mug(im, eyes, steam):
    """a warm mug in his paws, steam curling up"""
    a = _arr(im)
    (lx, ly), (rx, ry) = eyes
    x, y = (lx + rx) // 2 - 5, max(ly, ry) + 10
    _sprite(a, x, y, MUG_ROWS, {"o": OUTLINE, "C": COFFEE, "M": MUG, "m": MUG_SHADE, "P": PINK})
    _paw(a, x - 3, y + 4)
    _paw(a, x + 6, y + 5, small=True)
    for k in range(4):
        sx = x + 2 + k + (1 if (steam + k) % 2 else 0)
        sy = y - 2 - k * 2 - steam % 2
        _put(a, sx, sy, STEAM)
        _put(a, sx + (1 if k % 2 else -1), sy - 1, STEAM)
    return Image.fromarray(a)
