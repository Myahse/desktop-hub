# Puts each preview next to its reference picture, on the same background.
import sys
from PIL import Image
base = sys.argv[1]
out = sys.argv[2]
rows = []
for n in ('front', 'side'):
    ref = Image.open(f'{base}/reference/{n}.png').convert('RGBA').resize((512, 512))
    me = Image.open(f'{base}/model/preview_{n}.png').convert('RGBA').resize((512, 512))
    bg = Image.new('RGBA', (512, 512), ref.getpixel((20, 20)))
    bg.alpha_composite(me)
    row = Image.new('RGBA', (1024, 512))
    row.paste(ref, (0, 0))
    row.paste(bg, (512, 0))
    rows.append(row)
sheet = Image.new('RGBA', (1024, 1024))
for i, r in enumerate(rows):
    sheet.paste(r, (0, i * 512))
sheet.save(out)
