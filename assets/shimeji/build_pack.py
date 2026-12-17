"""Turns finished Momo drawings into the mascot the app runs.

  python -I build_pack.py <folder with shime1.png … shime46.png>

- Drawings may be 128 px (final size) or 256 px (the template's double size); bigger ones
  are scaled down to 128 px, keeping transparency.
- Extra pictures (momo_*.png, used by Momo's smoother animations) are copied too.
- Missing frames keep the current picture, so you can swap drawings in a few at a time.
- Updates pack/img/Momo (built into the app), Momo-shimeji.zip (for Shijima-Qt), and
  copies the pictures into the app's mascots folder so the running app picks them up
  the next time the mascots start ("Put away", then "Let them out").
"""
import os, shutil, subprocess, sys, zipfile
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
PACK = os.path.join(HERE, 'pack', 'img', 'Momo')
SIZE = 128


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    src = sys.argv[1]
    done, skipped = [], []
    extra = sorted(f[:-4] for f in os.listdir(src) if f.endswith('.png') and not f.startswith('shime'))
    for n in list(range(1, 47)) + extra:
        name = 'shime%d' % n if isinstance(n, int) else n
        p = os.path.join(src, name + '.png')
        if not os.path.exists(p):
            skipped.append(n)
            continue
        im = Image.open(p).convert('RGBA')
        if im.size != (SIZE, SIZE):
            if im.width != im.height:
                sys.exit('shime%d.png is %dx%d: frames must be square (128 or 256 px).' % (n, im.width, im.height))
            im = im.resize((SIZE, SIZE), Image.LANCZOS)
        im.save(os.path.join(PACK, name + '.png'), optimize=True)
        done.append(name)
    # the zip Shijima-Qt can import
    z = os.path.join(HERE, 'Momo-shimeji.zip')
    with zipfile.ZipFile(z, 'w', zipfile.ZIP_DEFLATED) as out:
        root = os.path.join(HERE, 'pack')
        for dirpath, _, files in os.walk(root):
            for f in files:
                full = os.path.join(dirpath, f)
                out.write(full, os.path.relpath(full, root))
    # the list built into the app
    subprocess.run([sys.executable, '-I', os.path.join(HERE, 'make_pack_list.py')], check=True)
    # the running app's copy
    app = os.path.join(os.environ.get('APPDATA', ''), 'com.widgetdesktop.app', 'shimeji', 'Momo')
    if os.path.isdir(app):
        for name in done:
            shutil.copy2(os.path.join(PACK, name + '.png'), os.path.join(app, name + '.png'))
        for f in ('actions.xml', 'behaviors.xml'):
            os.makedirs(os.path.join(app, 'conf'), exist_ok=True)
            shutil.copy2(os.path.join(PACK, 'conf', f), os.path.join(app, 'conf', f))
    print('updated %d frames' % len(done) + (', kept %d old ones: %s' % (len(skipped), skipped) if skipped else ''))


if __name__ == '__main__':
    main()
