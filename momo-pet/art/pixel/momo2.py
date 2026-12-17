"""Momo v2: a real little red panda (dark brown body and legs, white face mask, cream ears,
big ringed tail), drawn by hand pixel by pixel. Frames are 48 x 40.

Every part is given as hand-placed pixel spans per row ({row: (x0, x1), ...}) or explicit
pixels, on its own layer; layers get a 1 px outline and are stacked back to front.

    python art/pixel/momo2.py      # writes art/pixel/momo2_preview.png
"""
from pathlib import Path

from PIL import Image

W, H = 48, 40

PAL = {
    "o": (44, 18, 16),      # outline
    "r": (228, 94, 38),     # orange fur
    "R": (190, 68, 30),     # orange shade
    "h": (244, 134, 70),    # orange light
    "w": (250, 234, 214),   # cream
    "W": (224, 198, 176),   # cream shade
    "e": (120, 60, 52),     # inside of the ears
    "E": (176, 112, 98),    # inside of the ears, light
    "d": (78, 34, 32),      # dark brown body
    "D": (54, 22, 22),      # dark brown shade
    "q": (104, 50, 44),     # dark brown light
    "b": (150, 54, 26),     # tail ring
    "B": (118, 40, 20),     # tail ring shade
    "p": (22, 12, 12),      # eyes
    "n": (30, 14, 14),      # nose
    "x": (238, 218, 198),   # claws
}


class Part:
    def __init__(self, spans=None, fill="r"):
        self.px = {}
        for y, sp in (spans or {}).items():
            for x0, x1 in (sp if isinstance(sp, list) else [sp]):
                for x in range(x0, x1 + 1):
                    self.px[(x, y)] = fill

    def paint(self, spans, c):
        for y, sp in spans.items():
            for x0, x1 in (sp if isinstance(sp, list) else [sp]):
                for x in range(x0, x1 + 1):
                    if (x, y) in self.px:
                        self.px[(x, y)] = c

    def dots(self, pts, c):
        for p in pts:
            self.px[p] = c

    def outline(self, color="o", bottom="o"):
        """1 px outline; `color` for the sides/top (a soft inner line), `bottom` underneath"""
        out = dict(self.px)
        for (x, y) in self.px:
            for nx, ny in ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)):
                if (nx, ny) not in self.px and 0 <= nx < W and 0 <= ny < H:
                    out[(nx, ny)] = bottom if ny > y and ny >= H - 2 else color
        self.px = out
        return self

    def shade(self, base, dark, light, cx, top, bottom):
        """light from the top left"""
        src = dict(self.px)
        for (x, y), c in src.items():
            if c != base:
                continue
            right = any(src.get((x + k, y)) in (None, "o") for k in (1, 2)) and x > cx
            below = src.get((x, y + 1)) in (None, "o")
            left = any(src.get((x - k, y)) in (None, "o") for k in (1, 2)) and x < cx and y < (top + bottom) / 2
            above = src.get((x, y - 1)) in (None, "o")
            if right or below:
                self.px[(x, y)] = dark
            elif left or above:
                self.px[(x, y)] = light
        return self


def stack(parts):
    g = [["."] * W for _ in range(H)]
    for p in parts:
        for (x, y), c in p.px.items():
            if 0 <= x < W and 0 <= y < H:
                g[y][x] = c
    return ["".join(r) for r in g]


def to_image(grid):
    img = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    for y, row in enumerate(grid):
        for x, ch in enumerate(row):
            if ch != ".":
                img.putpixel((x, y), PAL[ch] + (255,))
    return img


def mirror_spans(spans, axis):
    """mirror {row: (x0, x1)} around x = axis (for the right ear / right cheek)"""
    out = {}
    for y, sp in spans.items():
        lst = sp if isinstance(sp, list) else [sp]
        out[y] = [(2 * axis - x1, 2 * axis - x0) for x0, x1 in lst]
    return out


# ------------------------------------------------------------------ sitting, front 3/4

def sit(blink=False, look=0, head_dy=0, tail_wave=0, mouth="smile", happy=False):
    parts = []
    hy = head_dy

    # big ringed tail curling round on the left, behind him
    tail = Part()
    import math
    cx, cy, rad = 10.0, 30.0 + tail_wave * 0.5, 9.4
    for y in range(18, 40):
        for x in range(0, 22):
            if (x + 0.5 - cx) ** 2 + ((y + 0.5 - cy) * 1.05) ** 2 <= rad * rad:
                tail.px[(x, y)] = "r"
    for x in range(14, 22):  # base joining the body
        for y in range(31, 38):
            tail.px[(x, y)] = "r"
    for (x, y) in list(tail.px):
        d = math.hypot(x + 0.5 - 21, y + 0.5 - 37) + tail_wave * 0.6
        if int(d / 3.2) % 2 == 1:
            tail.px[(x, y)] = "b"
    tail.outline()
    src = dict(tail.px)
    for (x, y), c in src.items():  # shade the right/bottom of the rings
        if c in "rb" and (src.get((x, y + 1)) in (None, "o") or src.get((x + 1, y)) in (None, "o")):
            tail.px[(x, y)] = "R" if c == "r" else "B"
        elif c == "r" and (src.get((x, y - 1)) in (None, "o") or src.get((x - 1, y)) in (None, "o")):
            tail.px[(x, y)] = "h"
    parts.append(tail)

    # hind leg (haunch) on the left, dark
    haunch = Part({29: (19, 23), 30: (18, 24), 31: (17, 25), 32: (17, 25), 33: (17, 25), 34: (17, 25),
                   35: (17, 25), 36: (17, 25), 37: (17, 26), 38: (18, 26)}, "d")
    haunch.outline().shade("d", "D", "q", 21, 29, 38)
    haunch.dots([(19, 38), (21, 38)], "x")
    parts.append(haunch)

    # body / chest
    body = Part({25: (23, 36), 26: (21, 38), 27: (21, 38), 28: (20, 39), 29: (20, 39), 30: (20, 39),
                 31: (20, 39), 32: (20, 40), 33: (20, 40), 34: (20, 40), 35: (21, 40), 36: (21, 40)}, "d")
    body.outline().shade("d", "D", "q", 30, 25, 36)
    body.paint({y: (28, 31) for y in range(28, 37)}, "D")
    parts.append(body)

    # right hind foot peeking out on the right
    rfoot = Part({35: (38, 41), 36: (37, 42), 37: (37, 42), 38: (37, 42)}, "d")
    rfoot.outline().shade("d", "D", "q", 39, 35, 38)
    rfoot.dots([(39, 38), (41, 38)], "x")
    parts.append(rfoot)

    # front legs, straight, with cream claws
    for lx in (23, 31):
        leg = Part({y: (lx, lx + 5) for y in range(29, 37)} | {37: (lx - 1, lx + 6), 38: (lx - 1, lx + 6)}, "d")
        leg.outline("D").shade("d", "d", "q", lx + 3, 29, 33)
        leg.dots([(lx, 38), (lx + 2, 38), (lx + 4, 38)], "x")
        parts.append(leg)

    # ears (behind the head): cream, dark inside
    ear_l = {0: (13, 16), 1: (12, 18), 2: (12, 20), 3: (12, 21), 4: (12, 21), 5: (12, 21), 6: (13, 20),
             7: (13, 19), 8: (14, 18), 9: (15, 17)}
    in_l = {2: (14, 16), 3: (14, 18), 4: (15, 19), 5: (15, 19), 6: (16, 18), 7: (16, 17)}
    for spans, inner in ((ear_l, in_l), (mirror_spans(ear_l, 28), mirror_spans(in_l, 28))):
        e = Part({y + hy: s for y, s in spans.items()}, "w")
        e.paint({y + hy: s for y, s in inner.items()}, "e")
        e.outline()
        parts.append(e)

    # head
    head_spans = {4: (22, 34), 5: (19, 37), 6: (17, 39), 7: (16, 40), 8: (15, 41)}
    head_spans |= {y: (14, 42) for y in range(9, 19)}
    head_spans |= {19: (15, 42), 20: (15, 41), 21: (16, 40), 22: (17, 39), 23: (18, 38), 24: (20, 36), 25: (22, 34)}
    head = Part({y + hy: s for y, s in head_spans.items()}, "r")
    head.outline().shade("r", "R", "h", 28, 4 + hy, 25 + hy)
    # white mask: eyebrow patches, cheeks, muzzle (orange "tear" stripes stay between)
    mask = {9: [(22, 24), (32, 34)], 10: [(21, 24), (32, 35)],
            15: [(15, 19), (37, 41)], 16: [(15, 21), (26, 30), (35, 41)], 17: [(15, 21), (24, 32), (35, 41)],
            18: [(16, 21), (24, 32), (35, 41)], 19: [(16, 41)], 20: [(16, 40)], 21: [(17, 39)],
            22: [(18, 38)], 23: [(19, 37)], 24: [(21, 35)]}
    head.paint({y + hy: s for y, s in mask.items()}, "w")
    src = dict(head.px)
    for (x, y), c in src.items():  # cream shade along the bottom of the mask
        if c == "w" and src.get((x, y + 1)) == "o":
            head.px[(x, y)] = "W"
    # eyes
    for ex in (22 + look, 31 + look):
        if blink or happy:
            head.dots([(ex, 14 + hy), (ex + 1, 15 + hy), (ex + 2, 15 + hy), (ex + 3, 14 + hy)] if happy
                      else [(ex, 15 + hy), (ex + 1, 15 + hy), (ex + 2, 15 + hy), (ex + 3, 15 + hy)], "p")
        else:
            head.dots([(ex + 1, 12 + hy), (ex + 2, 12 + hy)] + [(ex + i, 13 + hy) for i in range(4)] +
                      [(ex + i, 14 + hy) for i in range(4)] + [(ex + 1, 15 + hy), (ex + 2, 15 + hy)], "p")
            head.dots([(ex + 2, 13 + hy)], "w")
    # nose and little ":3" mouth
    head.dots([(27, 18 + hy), (28, 18 + hy), (29, 18 + hy), (28, 19 + hy)], "n")
    if mouth == "open":
        head.dots([(26, 20 + hy), (30, 20 + hy), (27, 21 + hy), (28, 21 + hy), (29, 21 + hy)], "o")
        head.dots([(27, 20 + hy), (28, 20 + hy), (29, 20 + hy)], "e")
    else:
        head.dots([(25, 20 + hy), (26, 21 + hy), (27, 21 + hy), (28, 20 + hy), (29, 21 + hy), (30, 21 + hy), (31, 20 + hy)], "o")
    parts.append(head)
    return stack(parts)


if __name__ == "__main__":
    img = to_image(sit())
    z = 10
    sheet = Image.new("RGBA", (W * z + 20, H * z + 20), (150, 190, 215, 255))
    sheet.alpha_composite(img.resize((W * z, H * z), Image.NEAREST), (10, 10))
    sheet.save(Path(__file__).parent / "momo2_preview.png")
