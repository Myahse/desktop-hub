# python small.py <folder of go.py's pictures> <src-tauri/src/devices>: cuts them out and makes them 288 x 288
import sys, glob, os
import numpy as np
from PIL import Image
for f in sorted(glob.glob(sys.argv[1] + '/*.png')):
    im = Image.open(f).convert('RGBA')
    b = im.getchannel('A').point(lambda v: 255 if v > 8 else 0).getbbox()
    if b[0] == 0 or b[1] == 0 or b[2] == im.width or b[3] == im.height:
        print('cut off:', f)
    w, h = b[2] - b[0], b[3] - b[1]
    n = int(max(w, h) * 1.03)
    o = Image.new('RGBA', (n, n))
    o.paste(im.crop(b), ((n - w) // 2, (n - h) // 2))
    x = np.asarray(o, np.float32).copy()
    x[..., :3] *= x[..., 3:] / 255
    y = np.stack([np.asarray(Image.fromarray(x[..., i]).resize((288, 288), Image.LANCZOS)) for i in range(4)], -1)
    a = np.clip(y[..., 3:], 0, 255)
    y[..., :3] = np.where(a > 0, y[..., :3] * 255 / np.maximum(a, 1e-3), 0)
    y[..., 3:] = a
    Image.fromarray(np.clip(y + .5, 0, 255).astype(np.uint8)).save(os.path.join(sys.argv[2], os.path.basename(f)), optimize=True)
