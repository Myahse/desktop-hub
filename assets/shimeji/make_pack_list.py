"""Writes momo_pack.rs.in: Momo's mascot files, built into the app with include_bytes!.

  python -I make_pack_list.py
"""
import os
here = os.path.dirname(os.path.abspath(__file__))
src = os.path.join(here, 'pack', 'img', 'Momo')
lines = ['&[']
for root, _, files in os.walk(src):
    for f in sorted(files):
        # Kling frames are installed into the mascots folder by kling/import_all.py, not
        # built into the app (they are big)
        if f.startswith('k_') or f == 'kling.json':
            continue
        full = os.path.join(root, f)
        rel = os.path.relpath(full, src).replace('\\', '/')
        inc = os.path.relpath(full, os.path.join(here, '..', '..')).replace('\\', '/')
        lines.append('    ("%s", include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../%s"))),' % (rel, inc))
lines.append(']')
open(os.path.join(here, 'momo_pack.rs.in'), 'w', newline='\n').write('\n'.join(lines) + '\n')
print(len(lines) - 2, 'files')
