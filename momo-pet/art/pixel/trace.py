"""Rebuild the user's reference pixel art on a true pixel grid, so Momo looks exactly like it.

The reference (art/reference/momo_ref.gif, art/reference/momo_sheet.webp) is drawn with big
"pixels" that are not perfectly regular. For each frame: crop Momo, split into a grid of cells
the size of one reference pixel, take the most common colour of each cell (after reducing the
image to a small shared palette), and drop the background. Result: clean 48 x 40 pixel frames.

    python art/pixel/trace.py     # writes art/pixel/trace_preview.png
"""
import sys
from collections import Counter
from pathlib import Path

import numpy as np
from PIL import Image, ImageSequence

ROOT = Path(__file__).resolve().parents[1]
REF = ROOT / "reference"
W, H = 72, 60
MIN_SOLID = 0.5  # share of a cell that must be Momo for the cell to be a pixel


def palette_from(images, n=20):
    """one shared palette for every frame, so colours stay identical between frames"""
    pix = np.concatenate([np.array(i.convert("RGBA")).reshape(-1, 4) for i in images])
    pix = pix[pix[:, 3] > 200][:, :3]
    sample = Image.fromarray(pix[np.random.default_rng(1).choice(len(pix), min(len(pix), 60000), replace=False)].reshape(-1, 1, 3).astype(np.uint8))
    q = sample.quantize(colors=n, method=Image.Quantize.MEDIANCUT)
    pal = np.array(q.getpalette()[: n * 3]).reshape(-1, 3)
    return pal


def nearest(pal, rgb):
    d = ((rgb[:, None, :].astype(int) - pal[None, :, :]) ** 2).sum(-1)
    return d.argmin(1)


def trace(img, pal, cell, box, size=(W, H), anchor_bottom=True):
    """img: RGBA reference frame. box: (x0, y0) of the grid origin in the reference.
    Returns a size[0] x size[1] RGBA image."""
    a = np.array(img.convert("RGBA"))
    out = np.zeros((size[1], size[0], 4), np.uint8)
    x0, y0 = box
    for gy in range(size[1]):
        for gx in range(size[0]):
            sx0, sy0 = int(round(x0 + gx * cell)), int(round(y0 + gy * cell))
            sx1, sy1 = int(round(x0 + (gx + 1) * cell)), int(round(y0 + (gy + 1) * cell))
            # look at the middle of the cell only (edges are smudged in the reference)
            m = int(cell * 0.2) if cell >= 3 else 0
            blk = a[max(sy0 + m, 0):max(sy1 - m, 0), max(sx0 + m, 0):max(sx1 - m, 0)].reshape(-1, 4)
            if len(blk) == 0:
                continue
            solid = blk[blk[:, 3] > 128]
            if len(solid) < len(blk) * MIN_SOLID:
                continue
            idx = nearest(pal, solid[:, :3])
            k = Counter(idx.tolist()).most_common(1)[0][0]
            out[gy, gx, :3] = pal[k]
            out[gy, gx, 3] = 255
    return Image.fromarray(out)


def gif_frames():
    im = Image.open(REF / "momo_ref.gif")
    return [f.convert("RGBA") for f in ImageSequence.Iterator(im)]


if __name__ == "__main__":
    frames = gif_frames()
    pal = palette_from(frames)
    # union box of Momo in all frames
    boxes = [f.getbbox() for f in frames]
    x0 = min(b[0] for b in boxes); y0 = min(b[1] for b in boxes)
    x1 = max(b[2] for b in boxes); y1 = max(b[3] for b in boxes)
    cell = float(sys.argv[1]) if len(sys.argv) > 1 else 5.6
    gw, gh = int(np.ceil((x1 - x0) / cell)), int(np.ceil((y1 - y0) / cell))
    print("box", (x0, y0, x1, y1), "grid", gw, gh)
    ox = x0 - (W - gw) / 2 * cell
    oy = y1 - H * cell
    t = trace(frames[0], pal, cell, (ox, oy))
    z = 8
    sheet = Image.new("RGBA", (W * z * 2 + 30, H * z + 20), (150, 190, 215, 255))
    sheet.alpha_composite(t.resize((W * z, H * z), Image.NEAREST), (10, 10))
    ref = frames[0].crop((int(ox), int(oy), int(ox + W * cell), int(oy + H * cell))).resize((W * z, H * z), Image.NEAREST)
    sheet.alpha_composite(ref, (W * z + 20, 10))
    sheet.save(Path(__file__).parent / "trace_preview.png")
