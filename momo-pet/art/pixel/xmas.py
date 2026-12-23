"""Momo's Christmas clothes: a Santa hat between his ears and a green scarf under his chin.

His own frames are never changed: for each art/anims/<name>/NNN.png the clothes alone go to
art/anims/<name>/xmas/NNN.png (same size), and the app lays them over him in the holidays.
Run: python art/pixel/xmas.py [preview.png]
"""

import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).parent))
import extras as X  # noqa: E402

OUT = Path(__file__).parent.parent / "anims"
LINE = (40, 12, 20, 255)
RED = (214, 30, 48, 255)
RED_DARK = (158, 16, 38, 255)
RED_LIGHT = (240, 74, 82, 255)
WHITE = (255, 252, 246, 255)
WHITE_DARK = (214, 214, 226, 255)
GREEN = (34, 142, 84, 255)
GREEN_DARK = (20, 98, 60, 255)
STRIPE = (250, 240, 224, 255)


def ears(im):
    """the cream insides of his two ears: (left, right) centres"""
    a = np.array(im.convert("RGBA")).astype(int)
    r, g, b, al = a[..., 0], a[..., 1], a[..., 2], a[..., 3]
    cream = (al > 0) & (r > 215) & (g > 165) & (b > 120) & (r - b < 125)
    h, w = cream.shape
    seen = np.zeros_like(cream)
    blobs = []
    for y in range(h):
        for x in range(w):
            if cream[y, x] and not seen[y, x]:
                stack, pts = [(y, x)], []
                seen[y, x] = True
                while stack:
                    cy, cx = stack.pop()
                    pts.append((cy, cx))
                    for dy in (-1, 0, 1):
                        for dx in (-1, 0, 1):
                            ny, nx = cy + dy, cx + dx
                            if 0 <= ny < h and 0 <= nx < w and cream[ny, nx] and not seen[ny, nx]:
                                seen[ny, nx] = True
                                stack.append((ny, nx))
                if len(pts) >= 12:
                    ys, xs = zip(*pts)
                    blobs.append((len(pts), sum(xs) / len(xs), sum(ys) / len(ys), min(ys)))
    best = None
    for p in blobs:
        for q in blobs:
            dx, dy = q[1] - p[1], abs(q[2] - p[2])
            if 14 <= dx <= 42 and dy <= dx * 0.5:
                score = min(p[0], q[0], 60) - 2.5 * (p[2] + q[2]) / 2 - dy * 0.5
                if best is None or score > best[0]:
                    best = (score, (p[1], p[2]), (q[1], q[2]))
    return None if best is None else (best[1], best[2])


def paint(layer, inside, colour):
    """fills the pixels whose centre is inside; colour(x, y) gives each its colour"""
    h, w = layer.shape[:2]
    hit = np.zeros((h, w), bool)
    for y in range(h):
        for x in range(w):
            if inside(x + 0.5, y + 0.5):
                hit[y, x] = True
                layer[y, x] = colour(x + 0.5, y + 0.5)
    return hit


def outline(layer, hit):
    h, w = hit.shape
    for y in range(h):
        for x in range(w):
            if not hit[y, x] and any(0 <= y + j < h and 0 <= x + i < w and hit[y + j, x + i] for i, j in ((1, 0), (-1, 0), (0, 1), (0, -1))):
                layer[y, x] = LINE


def neck(name, i, n):
    """in the poses seen from the side his neck isn't right under his ears:
    where it is from the middle of his ears (pixels), and the scarf's size"""
    if name in ("walk", "teeter"):
        return 2.5, 26.0, 0.72
    if name == "run":
        return 5.5, 21.5, 0.6
    if name in ("air", "leap", "tumble", "held", "fall_scared"):
        return -1.0, 19.5, 0.72
    if name in ("land", "settle", "rise") and (n - 1 - i if name == "rise" else i) < 2:
        return -2.0, 21.5, 0.75
    return None


def dress(im, e, at=None):
    (lx, ly), (rx, ry) = e
    d = math.hypot(rx - lx, ry - ly)
    ux, uy = (rx - lx) / d, (ry - ly) / d  # along his head
    nx, ny = uy, -ux  # up, out of his head
    cx, cy = (lx + rx) / 2, (ly + ry) / 2
    k = d / 30
    w, h = im.size

    def local(x, y):
        dx, dy = x - cx, y - cy
        return (dx * ux + dy * uy) / k, (dx * nx + dy * ny) / k

    # —— the scarf, behind the hat ——
    if at:
        nx0, ny0, ks = cx + at[0], cy + at[1], at[2]

        def around(x, y):
            dx, dy = x - nx0, y - ny0
            # (level: his neck does not lean with his head)
            return dx / ks + 1.0, -dy / ks - 27.5
    else:
        around = local
    scarf = np.zeros((h, w, 4), np.uint8)
    chin = -27.5

    def band(x, y):
        u, v = around(x, y)
        u -= 1.0
        mid = chin + (u / 11.5) ** 2 * 3.2
        return abs(u) <= 11.5 and abs(v - mid) <= 2.5

    def tail(x, y):
        u, v = around(x, y)
        t = chin - 1 - v
        return 0 <= t <= 10.5 and abs(u - 6.0 - t * 0.12) <= 2.3

    def cloth(x, y):
        u, v = around(x, y)
        if int(math.floor((u + 40) / 2.4)) % 4 == 0:
            return STRIPE
        return GREEN_DARK if v < chin + (u / 11.5) ** 2 * 3.2 - 1.2 else GREEN

    def end(x, y):
        u, v = around(x, y)
        t = chin - 1 - v
        return STRIPE if 6 <= t < 7.8 or t > 9.4 else (GREEN_DARK if u - 6.0 - t * 0.12 > 1.1 else GREEN)

    outline(scarf, paint(scarf, tail, end))
    outline(scarf, paint(scarf, band, cloth))
    # it goes round him: nothing of it outside his own shape
    scarf[np.array(im)[..., 3] == 0] = 0

    # —— the hat ——
    hat = np.zeros((h, w, 4), np.uint8)
    base = 1.0
    # as tall as the picture leaves room for
    tall = min(14.0, (cy - 3.0) / k - base - 3.0)

    def spine(t):
        # from the middle of the brim, up, then flopping over to the right
        return 0.6 + 10.5 * t * t, base + tall * math.sin(min(t, 1.0) * 1.95) / math.sin(1.57)

    pts = [(spine(i / 24), 7.6 * (1 - i / 24) ** 0.8 + 1.0) for i in range(25)]

    def cone(x, y):
        u, v = local(x, y)
        return v >= base - 1 and any((u - p[0]) ** 2 + (v - p[1]) ** 2 <= r * r for p, r in pts)

    def felt(x, y):
        u, v = local(x, y)
        (pu, pv), r = min(pts, key=lambda q: math.hypot(u - q[0][0], v - q[0][1]) - q[1])
        s = (u - pu) / max(r, 1)
        return RED_DARK if s > 0.45 else (RED_LIGHT if s < -0.45 and v > base + 4 else RED)

    outline(hat, paint(hat, cone, felt))

    def brim(x, y):
        u, v = local(x, y)
        return ((u - 0.6) / 10.0) ** 2 + ((v - base + 0.6 + (u / 10) ** 2 * 1.2) / 2.7) ** 2 <= 1

    outline(hat, paint(hat, brim, lambda x, y: WHITE_DARK if local(x, y)[1] < base - 1.6 else WHITE))
    pu, pv = spine(1.0)

    def pom(x, y):
        u, v = local(x, y)
        return (u - pu - 1.2) ** 2 + (v - pv + 0.8) ** 2 <= 3.1 ** 2

    outline(hat, paint(hat, pom, lambda x, y: WHITE_DARK if local(x, y)[1] < pv - 2.2 else WHITE))
    return scarf, hat


# what he holds or wears stays in front of the clothes: found by what differs from his bare frames
HOLDING = {"guitar", "guitar_cool", "coffee", "eat", "listen"}


def held_things(im, bare):
    a = np.array(im).astype(int)
    best = min((np.abs(a - b).sum(-1) > 40 for b in bare), key=lambda m: m.sum())
    return best & (a[..., 3] > 0)


def main():
    idle = [Image.open(p).convert("RGBA") for p in sorted((OUT / "idle").glob("*.png"))]
    bare = []
    for f in idle[:3]:
        e = X.find_eyes(f)
        bare += [np.array(X.nod(f, e, dy)).astype(int) for dy in (0, 1, 2)]
    shown, missed, cut = [], [], []
    for d in sorted(p for p in OUT.iterdir() if (p / "anim.json").is_file()):
        (d / "xmas").mkdir(exist_ok=True)
        files = sorted(d.glob("*.png"))
        for i, f in enumerate(files):
            im = Image.open(f).convert("RGBA")
            e = ears(im)
            layer = Image.new("RGBA", im.size)
            if e is None:
                missed.append(f"{d.name}/{f.name}")
            else:
                scarf, hat = dress(im, e, neck(d.name, i, len(files)))
                if d.name in HOLDING:
                    m = held_things(im, bare)
                    scarf[m] = 0
                    if d.name == "listen":
                        hat[m] = 0
                if hat[0, :, 3].any():
                    cut.append(f"{d.name}/{f.name}")
                layer.alpha_composite(Image.fromarray(scarf))
                layer.alpha_composite(Image.fromarray(hat))
            layer.save(d / "xmas" / f.name, optimize=True)
            shown.append((d.name + f.stem[-2:], Image.alpha_composite(im, layer)))
    print(len(shown), "frames; no ears found:", missed, "; hat reaches the top:", cut)
    if len(sys.argv) > 1:
        z, cols, seen, uniq = 2, 11, set(), []
        for n, i in shown:
            if i.tobytes() not in seen:
                seen.add(i.tobytes())
                uniq.append((n, i))
        rows = (len(uniq) + cols - 1) // cols
        pv = Image.new("RGBA", (cols * 80 * z, rows * 74 * z), (90, 110, 130, 255))
        for i, (_, f) in enumerate(uniq):
            pv.alpha_composite(f.resize((80 * z, 72 * z), Image.NEAREST), ((i % cols) * 80 * z, (i // cols) * 74 * z))
        pv.save(sys.argv[1])
        print(len(uniq), "different", pv.size)


if __name__ == "__main__":
    main()
