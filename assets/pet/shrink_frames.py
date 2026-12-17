"""Shrinks the 256 px Shimeji renders (mascot/_render) to the 128 px frames (mascot/img).

  python -I shrink_frames.py <mascot dir>
"""
import os, sys
from PIL import Image

m = sys.argv[1]
src, dst = os.path.join(m, '_render'), os.path.join(m, 'img')
os.makedirs(dst, exist_ok=True)
n = 0
for f in sorted(os.listdir(src)):
    if f.endswith('.png'):
        Image.open(os.path.join(src, f)).convert('RGBA').resize((128, 128), Image.LANCZOS).save(os.path.join(dst, f), optimize=True)
        n += 1
print('shrunk', n)
