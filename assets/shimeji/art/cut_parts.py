"""Cuts Momo's generated artwork sheets into the parts the live rig animates.

  python -I cut_parts.py

Reads the generated sheets in generated/ (transparent background) and writes the parts
into ../pack/img/Momo/parts/ (built into the app with the rest of Momo).
"""
import os
from PIL import Image, ImageEnhance

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, '..', 'pack', 'img', 'Momo', 'parts')
SCALE = 0.5   # the sheets are much bigger than Momo is ever drawn

# name: (sheet, bbox, flip). sheet3_toy matches the 3D reference design (Momo stands on two legs).
PARTS = {
    'head': ('sheet3_toy', (8, 106, 314, 428), False),
    'head_happy': ('sheet3_toy', (328, 110, 634, 428), False),
    'head_laugh': ('sheet3_toy', (646, 106, 952, 430), False),
    'head_back': ('sheet3_toy', (968, 110, 1266, 430), False),
    'torso': ('sheet3_toy', (32, 474, 300, 852), False),
    'arm': ('sheet3_toy', (388, 510, 504, 798), False),
    'leg': ('sheet3_toy', (602, 584, 752, 848), False),
    'tail': ('sheet3_toy', (850, 624, 1256, 794), False),   # root on the left, tip on the right
}


def main():
    os.makedirs(OUT, exist_ok=True)
    for f in os.listdir(OUT):
        os.remove(os.path.join(OUT, f))
    sheets = {n: Image.open(os.path.join(HERE, 'generated', n + '.png')).convert('RGBA') for n in {v[0] for v in PARTS.values()}}
    for name, (sheet, (l, t, r, b), flip) in PARTS.items():
        pad = 8
        im = sheets[sheet].crop((l - pad, t - pad, r + pad + 2, b + pad + 2))
        if flip:
            im = im.transpose(Image.FLIP_LEFT_RIGHT)
        im = im.resize((round(im.width * SCALE), round(im.height * SCALE)), Image.LANCZOS)
        im.save(os.path.join(OUT, name + '.png'), optimize=True)
        if name.startswith(('leg', 'arm')):
            # the legs on the far side of his body, in shadow
            rgb = ImageEnhance.Brightness(im.convert('RGB')).enhance(0.72)
            far = rgb.convert('RGBA')
            far.putalpha(im.getchannel('A'))
            far.save(os.path.join(OUT, name + '_far.png'), optimize=True)
        print(name, im.size)


if __name__ == '__main__':
    main()
