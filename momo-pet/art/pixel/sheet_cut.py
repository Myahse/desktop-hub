"""Cut the user's sprite sheet (art/reference/momo_sheet.webp) into single sprites.

Finds every sprite in each row of boxes, removes the dark background (flood fill from the
outside, so Momo's own dark outline stays), and returns RGBA crops.
"""
from collections import deque
from pathlib import Path

import numpy as np
from PIL import Image

REF = Path(__file__).resolve().parents[1] / "reference"
BG = np.array([22, 13, 21])
# rows of boxes in the sheet (inside the frames): name of each box, x range, y range
BOXES = [
    ("idle", (14, 582), (62, 212)), ("blink", (602, 1032), (62, 212)), ("happy", (1052, 1528), (46, 212)),
    ("walk_right", (14, 756), (272, 404)), ("walk_left", (776, 1528), (272, 404)),
    ("run_right", (14, 768), (464, 580)), ("run_left", (786, 1528), (464, 580)),
    ("jump", (14, 664), (628, 785)), ("land", (684, 1162), (640, 785)), ("sit", (1182, 1528), (640, 785)),
    ("sleep", (14, 434), (838, 985)), ("wave", (452, 782), (846, 985)), ("play", (800, 1204), (846, 985)),
    ("hurt", (1222, 1528), (842, 985)),
]


def components(mask):
    h, w = mask.shape
    seen = np.zeros_like(mask, bool)
    comps = []
    for y in range(h):
        for x in range(w):
            if mask[y, x] and not seen[y, x]:
                q = deque([(y, x)])
                seen[y, x] = True
                pts = []
                while q:
                    cy, cx = q.popleft()
                    pts.append((cy, cx))
                    for ny, nx in ((cy + 1, cx), (cy - 1, cx), (cy, cx + 1), (cy, cx - 1)):
                        if 0 <= ny < h and 0 <= nx < w and mask[ny, nx] and not seen[ny, nx]:
                            seen[ny, nx] = True
                            q.append((ny, nx))
                comps.append(pts)
    return comps


def cut():
    img = np.array(Image.open(REF / "momo_sheet.webp").convert("RGB")).astype(int)
    out = {}
    for name, (x0, x1), (y0, y1) in BOXES:
        sub = img[y0:y1, x0:x1]
        fg = np.abs(sub - BG).sum(2) > 18
        # the box border lines and label pills are orange lines along the edges: drop the outer 6 px
        fg[:6, :] = fg[-6:, :] = False
        fg[:, :6] = fg[:, -6:] = False
        comps = [c for c in components(fg) if len(c) > 30]
        # drop the flat ground shadows drawn under jumping / landing Momo
        def flat(c):
            ys = [p[0] for p in c]; xs = [p[1] for p in c]
            return max(ys) - min(ys) <= 9 and max(xs) - min(xs) >= 18
        comps = [c for c in comps if not flat(c)]
        # group components into sprites by horizontal overlap (effects stay with their sprite)
        boxes = []
        for c in comps:
            ys = [p[0] for p in c]; xs = [p[1] for p in c]
            boxes.append([min(xs), max(xs), min(ys), max(ys), len(c)])
        boxes.sort()
        groups = []
        for b in boxes:
            if groups and b[0] <= groups[-1][1] + 3:
                g = groups[-1]
                g[1] = max(g[1], b[1]); g[2] = min(g[2], b[2]); g[3] = max(g[3], b[3]); g[4] += b[4]
            else:
                groups.append(list(b))
        # sprites joined by dust puffs: split groups wider than ~1.5 sprites at the emptiest columns
        split = []
        for g in groups:
            gx0, gx1, gy0, gy1, n = g
            parts = max(1, round((gx1 - gx0) / 122))
            if parts == 1:
                split.append(g)
                continue
            col = fg[gy0:gy1 + 1, gx0:gx1 + 1].sum(0)
            cuts = [gx0]
            for k in range(1, parts):
                mid = (gx1 - gx0) * k // parts
                lo, hi = max(mid - 30, 1), min(mid + 30, len(col) - 1)
                cuts.append(gx0 + lo + int(np.argmin(col[lo:hi])))
            cuts.append(gx1 + 1)
            for c0, c1 in zip(cuts, cuts[1:]):
                ys = np.nonzero(fg[:, c0:c1].any(1))[0]
                split.append([c0, c1 - 1, ys.min(), ys.max(), n // parts])
        groups = split
        sprites = []
        for gx0, gx1, gy0, gy1, n in groups:
            if n < 1500:
                continue
            crop = sub[gy0:gy1 + 1, gx0:gx1 + 1]
            alpha = background_alpha(crop)
            rgba = np.dstack([crop, alpha]).astype(np.uint8)
            sprites.append(Image.fromarray(rgba))
        out[name] = sprites
    return out


def background_alpha(crop):
    """flood-fill the dark background from the crop's border; everything else is Momo"""
    h, w, _ = crop.shape
    near_bg = np.abs(crop - BG).sum(2) < 18
    bg = np.zeros((h, w), bool)
    q = deque()
    for y in range(h):
        for x in (0, w - 1):
            if near_bg[y, x]:
                bg[y, x] = True; q.append((y, x))
    for x in range(w):
        for y in (0, h - 1):
            if near_bg[y, x] and not bg[y, x]:
                bg[y, x] = True; q.append((y, x))
    while q:
        cy, cx = q.popleft()
        for ny, nx in ((cy + 1, cx), (cy - 1, cx), (cy, cx + 1), (cy, cx - 1)):
            if 0 <= ny < h and 0 <= nx < w and near_bg[ny, nx] and not bg[ny, nx]:
                bg[ny, nx] = True; q.append((ny, nx))
    return np.where(bg, 0, 255)


if __name__ == "__main__":
    res = cut()
    for k, v in res.items():
        print(k, len(v), [s.size for s in v])
