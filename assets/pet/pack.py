"""Packs rendered strips for the app: resizes each to 192 px frames, writes
strips.rs.in (embedded with include_bytes!) and eyes.json (where the eyes are, per frame).

  python -I pack.py <pet dir> <rendered dir> [more rendered dirs…]
"""
import json, os, shutil, sys
from PIL import Image

PET, SRCS = sys.argv[1], sys.argv[2:]
OUT = os.path.join(PET, 'out')
SIZE = 192

# Merge the manifests of every rendered folder (renders can run in parallel).
manifest = {'fps': 12, 'anims': {}, 'eyes': {}}
where = {}
for src in SRCS:
    m = json.load(open(os.path.join(src, 'pet.json')))
    manifest['fps'] = m.get('fps', 12)
    for name, info in m['anims'].items():
        manifest['anims'][name] = info
        where[name] = src
    manifest['eyes'].update(m.get('eyes', {}))
if os.path.isdir(OUT):
    shutil.rmtree(OUT)
os.makedirs(OUT)
lines = ['&[']
for name, info in manifest['anims'].items():
    im = Image.open(os.path.join(where[name], name + '.png'))
    n = info['frames']
    if im.height != SIZE:
        im = im.resize((SIZE * n, SIZE), Image.LANCZOS)
    im.save(os.path.join(OUT, name + '.png'), optimize=True)
    lines.append('    ("%s", include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../assets/pet/out/%s.png")), %d, %s),'
                 % (name, name, n, 'true' if info['loop'] else 'false'))
lines.append(']')
open(os.path.join(PET, 'strips.rs.in'), 'w', newline='\n').write('\n'.join(lines) + '\n')
json.dump(manifest.get('eyes', {}), open(os.path.join(PET, 'eyes.json'), 'w'), separators=(',', ':'))
manifest['size'] = SIZE
json.dump(manifest, open(os.path.join(OUT, 'pet.json'), 'w'), indent=1)
total = sum(os.path.getsize(os.path.join(OUT, f)) for f in os.listdir(OUT))
print('packed', len(manifest['anims']), 'strips,', round(total / 1e6, 1), 'MB')
