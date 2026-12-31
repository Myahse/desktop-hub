"""Writes figure.bin, the character as src/figure.rs reads it: blender -b --factory-startup -P export.py

Little endian: "FIG2"; u8 bones, each: u8 parent (255: none), 3 f32 pivot, 3 f32 tip, u8 length + name;
u8 parts, each: u8 length + name, u8 flat, u16 places, u32 triangles, places (3 i16 place / 8192,
3 i8 normal, 4 u8 colour with alpha, u8 shine, u8 kind (what the colour is for), 4 u8 bones, 4 u8 shares), triangles (3 u16).
"""
import os, struct, sys
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
import character as C
bones, pieces = C.build(40); names = list(bones); at = {n: i for i, n in enumerate(names)}
parts = {}
for p in pieces:
    key = p['part'] if p['part'] else 'face' if p['flat'] else 'body'
    P, F = parts.setdefault(key, ([], [])); o = len(P)
    many = len(p['P'])
    for q, n, c, b, s, k in zip(p['P'], p['N'], p['col'], p['bones'], p.get('shines', [p['shine']] * many), p.get('kinds', [p['kind']] * many)): P.append((q, n, c, s, k, b))
    F += [tuple(i + o for i in f) for f in p['F'] if len({tuple(round(x, 5) for x in p['P'][i]) for i in f}) == 3]
clip = lambda v, a, b: max(a, min(b, int(round(v))))
with open(os.path.join(HERE, 'figure.bin'), 'wb') as o:
    o.write(b'FIG2' + bytes([len(names)]))
    for n in names:
        par, pv, tip = bones[n]; o.write(struct.pack('<B6f', at[par] if par else 255, *pv, *tip) + bytes([len(n)]) + n.encode())
    o.write(bytes([len(parts)]))
    for name, (P, F) in parts.items():
        o.write(bytes([len(name)]) + name.encode() + struct.pack('<BHI', name == 'face', len(P), len(F)))
        for q, n, c, s, kd, b in P:
            b = sorted(((w, at[k]) for w, k in b if w > 0.004), reverse=True)[:4]; t = sum(w for w, _ in b); w = [round(255 * x / t) for x, _ in b]; w[0] += 255 - sum(w)
            j = [k for _, k in b] + [0] * (4 - len(b)); w += [0] * (4 - len(w))
            o.write(struct.pack('<3h3b4BBB4B4B', *[clip(x * 8192, -32768, 32767) for x in q], *[clip(127 * x, -127, 127) for x in n], *[clip(255 * x, 0, 255) for x in (*c[:3], c[3] if len(c) > 3 else 1)], s, kd, *j, *w))
        for f in F: o.write(struct.pack('<3H', *f))
        print('PART', name, len(P), len(F))
