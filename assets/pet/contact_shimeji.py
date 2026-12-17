"""Contact sheet of Shimeji frames with their anchor lines, for checking.

  python -I contact_shimeji.py <mascot dir> <out.png> [frame numbers…]
"""
import os, sys
from PIL import Image, ImageDraw

m, out = sys.argv[1], sys.argv[2]
nums = [int(a) for a in sys.argv[3:]] or list(range(1, 47))
S = 2  # each 128 frame shown at 256
cols = min(8, len(nums))
rows = (len(nums) + cols - 1) // cols
sheet = Image.new('RGBA', (cols * 128 * S, rows * (128 * S + 18)), (150, 140, 170, 255))
d = ImageDraw.Draw(sheet)
wall, ceil, seat = {12, 13, 14}, {23, 24, 25}, {30, 31, 32, 33}
for i, n in enumerate(nums):
    p = os.path.join(m, 'img', 'shime%d.png' % n)
    if not os.path.exists(p):
        continue
    x, y = (i % cols) * 128 * S, (i // cols) * (128 * S + 18)
    im = Image.open(p).resize((128 * S, 128 * S), Image.NEAREST)
    sheet.alpha_composite(im, (x, y))
    d.line([(x, y + 128 * S - 1), (x + 128 * S, y + 128 * S - 1)], fill=(0, 255, 0, 200))
    if n in wall:
        d.line([(x + 64 * S, y), (x + 64 * S, y + 128 * S)], fill=(255, 0, 0, 200))
    if n in ceil:
        d.line([(x, y + 48 * S), (x + 128 * S, y + 48 * S)], fill=(255, 0, 0, 200))
    if n in seat:
        d.line([(x, y + 112 * S), (x + 128 * S, y + 112 * S)], fill=(255, 0, 0, 200))
    d.line([(x + 64 * S, y + 120 * S), (x + 64 * S, y + 128 * S)], fill=(255, 255, 0, 255))
    d.text((x + 4, y + 128 * S + 3), 'shime%d' % n, fill=(255, 255, 255, 255))
sheet.save(out)
print('sheet', out)
