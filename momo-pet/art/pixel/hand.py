"""Momo drawn by hand, pixel by pixel, as text grids (32 x 32). One letter = one pixel.

    python art/pixel/hand.py      # renders art/pixel/hand_preview.png (x10)

Palette letters are in PAL. '.' = transparent. Symmetric poses are written as the LEFT half
(16 columns) and mirrored; the tail is drawn on top afterwards.
"""
from pathlib import Path

from PIL import Image

PAL = {
    "o": (62, 28, 24),      # outline
    "r": (236, 116, 82),    # fur
    "R": (204, 88, 62),     # fur shade
    "h": (250, 156, 120),   # fur light
    "w": (252, 246, 240),   # white fur
    "W": (220, 208, 202),   # white shade
    "e": (120, 52, 40),     # inside of the ear
    "b": (118, 54, 40),     # tail ring
    "p": (40, 22, 18),      # eye
    "i": (224, 156, 52),    # amber iris
    "n": (80, 40, 32),      # nose
    "m": (110, 30, 36),     # mouth
    "k": (246, 130, 122),   # tongue / blush
    "s": (104, 54, 42),     # paws, soles
    "c": (252, 214, 182),   # belly
    "C": (236, 186, 152),   # belly shade
    "B": (84, 36, 28),      # tail ring shade
    "N": (150, 86, 66),     # shine on the nose
    "E": (156, 70, 54),     # lighter inside of the ear
}

FRONT_LEFT = [
    "................",
    "...ooo..........",
    "..owwwo.........",
    "..oweewo........",
    "..oweeewooooooo.",
    "..oweeeeorrrrrrr",
    "..owweeeerrrrrrr",
    "...owwrrrrrrrrrr",
    "...orrrrrrwwrrrr",
    "...orrrrrrrrrrrr",
    "...orrrrrppprrrr",
    "...orrrrpwwpprrr",
    "...orrrrpwppprrr",
    "..owwrrrppppprrr",
    ".owwwwrrpiiiprrr",
    ".owwwwrrrppprwwn",
    ".owwwwkkrrrwwwwn",
    "..owwwwrrrrwwomm",
    "...owwrrrrrwwwok",
    "....oorrrrrwwwww",
    "......oooooooooo",
    "......oorrrrrccc",
    ".....orrrorrcccc",
    ".....orrrorrcccc",
    ".....osssorrcccc",
    "......ooorrrcccc",
    "........orrrrccc",
    "........orrrrrrr",
    "........orrrro..",
    "........orrrro..",
    "........osssso..",
    "........oooooo..",
]

# frames are 40 x 32: Momo's 32 columns sit at x = 4..35, the tail fills the space on the right
FW, FH, OX = 40, 32, 4

TAIL = (26, 12, [
    "........ooo...",
    ".......obbbo..",
    "......obbbbbo.",
    "......orrrrro.",
    "......orrrrro.",
    "......obbbbbo.",
    "......obbbbbo.",
    ".....orrrrrro.",
    ".....orrrrrro.",
    "....obbbbbbo..",
    "...obbbbbbbo..",
    "..orrrrrrrro..",
    ".orrrrrrrro...",
    "obbbbbbbbo....",
    "obbbbbbbo.....",
    "orrrrrro......",
    ".oooooo.......",
])


def mirror(left):
    return [row + row[::-1] for row in left]


def overlay_under(grid, part):
    """draw `part` (x, y, rows) only where the grid is still transparent (it goes behind)"""
    x0, y0, rows = part
    g = [list(r) for r in grid]
    for j, row in enumerate(rows):
        for i, ch in enumerate(row):
            if ch != "." and g[y0 + j][x0 + i] == ".":
                g[y0 + j][x0 + i] = ch
    return ["".join(r) for r in g]


def to_image(grid):
    h, w = len(grid), len(grid[0])
    img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    for y, row in enumerate(grid):
        assert len(row) == w, (y, len(row), row)
        for x, ch in enumerate(row):
            if ch != ".":
                img.putpixel((x, y), PAL[ch] + (255,))
    return img


def place(grid32):
    """put a 32-wide drawing into a 40-wide frame"""
    return ["." * OX + row + "." * (FW - OX - len(row)) for row in grid32]


def setpx(g, pts, ch):
    for x, y in pts:
        g[y][x] = ch


def shade(g, region, cx):
    """light from the top left: fur next to the outline on the right / bottom gets the shade
    colour, fur next to the outline on the top left gets the light colour"""
    H, W = len(g), len(g[0])
    x0, y0, x1, y1 = region
    src = [row[:] for row in g]

    def at(x, y):
        return src[y][x] if 0 <= x < W and 0 <= y < H else "."

    for y in range(y0, y1 + 1):
        for x in range(x0, x1 + 1):
            c = src[y][x]
            edge = lambda dx, dy, n=2: any(at(x + dx * k, y + dy * k) in "o." for k in range(1, n + 1))
            if c == "r":
                if edge(1, 0) and x > cx or edge(0, 1, 1):
                    g[y][x] = "R"
                elif (edge(-1, 0) and x < cx and y < y0 + (y1 - y0) * 0.6) or edge(0, -1, 1):
                    g[y][x] = "h"
            elif c == "w" and (edge(0, 1, 1) or (edge(1, 0, 1) and x > cx)):
                g[y][x] = "W"
            elif c == "c" and (edge(0, 1, 1) or (edge(1, 0, 2) and x > cx)):
                g[y][x] = "C"
            elif c == "b" and edge(1, 0, 2):
                g[y][x] = "B"


def detail_front(grid):
    g = [list(r) for r in grid]
    # little tuft of fur on top of the head
    setpx(g, [(20, 3), (21, 3), (19, 4)], "o")
    setpx(g, [(20, 4), (21, 4)], "h")
    # both eyes lit from the same side (top left), plus a small second sparkle
    for ex in (12, 23):
        setpx(g, [(ex + 1, 11), (ex + 2, 11), (ex + 1, 12)], "w")
        setpx(g, [(ex + 3, 11), (ex + 3, 12), (ex + 2, 12), (ex + 4, 12), (ex + 4, 11)], "p")
        setpx(g, [(ex + 3, 13)], "w")
    # shine on the nose, lighter lower ear
    setpx(g, [(19, 15)], "N")
    setpx(g, [(10, 6), (11, 6), (28, 6), (29, 6), (10, 5), (29, 5)], "E")
    # pink toe beans on the soles, paw pads on the hands
    setpx(g, [(14, 30), (16, 30), (23, 30), (25, 30)], "k")
    setpx(g, [(11, 24), (27, 24)], "k")
    shade(g, (6, 5, 33, 19), 20)       # head
    shade(g, (9, 20, 30, 31), 20)      # body, arms, legs
    shade(g, (29, 12, 39, 28), 34)     # tail
    return ["".join(r) for r in g]


def front_idle():
    return detail_front(overlay_under(place(mirror(FRONT_LEFT)), TAIL))


if __name__ == "__main__":
    img = to_image(front_idle())
    z = 10
    sheet = Image.new("RGBA", (img.width * z + 20, img.height * z + 20), (150, 190, 215, 255))
    sheet.alpha_composite(img.resize((img.width * z, img.height * z), Image.NEAREST), (10, 10))
    sheet.save(Path(__file__).parent / "hand_preview.png")
