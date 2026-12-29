"""The pet: a small person in a red panda outfit, made entirely here (no model of anyone else's).

Design coordinates: x right, y up, z towards the viewer; the feet stand at y = -2.2.
Every piece is (places, faces, colour of a place, bones of a place, shine). `build()` returns the
skeleton and the pieces; look.py renders them, export.py writes them for the app.
"""
import math, random
from mathutils import Vector, Matrix, noise as N
from mathutils.bvhtree import BVHTree
pi, tau = math.pi, 2 * math.pi
sin, cos = math.sin, math.cos
V3 = Vector

def hexc(h): return (h >> 16 & 255) / 255, (h >> 8 & 255) / 255, (h & 255) / 255
def mix(a, b, t):
    t = 0 if t < 0 else 1 if t > 1 else t
    return tuple(x + (y - x) * t for x, y in zip(a, b))
def step(a, b, x):
    t = max(0.0, min(1.0, (x - a) / (b - a))); return t * t * (3 - 2 * t)
RUST, RUSTL, RUSTD = hexc(0xDD6233), hexc(0xF08A4E), hexc(0xA83F22)
CREAM, CREAMD = hexc(0xFFF3E3), hexc(0xEFD3B8)
COCOA, COCOAL = hexc(0x4B2B26), hexc(0x6B4037)
SKIN, SKINP = hexc(0xFFE8DA), hexc(0xFFB9A8)
HAIR, HAIRL, HAIRD = hexc(0x8A5548), hexc(0xCB9070), hexc(0x5E3634)
INK, AMBER, WHITE, PINK, BEAN = hexc(0x2B1A20), hexc(0xC9743A), (1, 1, 1), hexc(0xF98E8B), hexc(0xF7A3A6)
LEAF, LEAFD = hexc(0x7DB45A), hexc(0x4F8440)

# ---------- skeleton: name -> (parent, pivot, tip) ----------
BONES = {}
def bone(name, parent, pivot, tip=None): BONES[name] = (parent, V3(pivot), V3(tip or (pivot[0], pivot[1] + 0.3, pivot[2])))
bone('root', None, (0, -2.2, 0)); bone('body', 'root', (0, -2.05, 0)); bone('chest', 'body', (0, -1.3, 0))
bone('hem', 'body', (0, -1.35, 0)); bone('head', 'chest', (0, -0.62, 0))
HC, HR = V3((0, 0.3, 0)), V3((1.12, 1.02, 1.0))          # the head under the hood
DC, DR = V3((0, 0.38, -0.08)), V3((1.42, 1.30, 1.26))    # the hood
for s, k in ((-1, 'L'), (1, 'R')):
    bone('ear.' + k, 'head', (s * 0.84, 1.30, -0.1), (s * 1.15, 1.95, -0.1))
    bone('lock.' + k, 'head', (s * 0.86, 0.05, 0.72), (s * 0.95, -0.85, 0.75))
    bone('hand.' + k, 'chest', (s * 0.62, -1.32, 0.98)); bone('foot.' + k, 'root', (s * 0.40, -2.05, 0.25))
bone('fringe', 'head', (0, 1.0, 0.75))
TAIL = [V3(p) for p in ((0.35, -1.72, -0.55), (0.95, -1.80, -0.80), (1.48, -1.52, -0.86), (1.76, -1.00, -0.84), (1.78, -0.42, -0.80), (1.56, 0.06, -0.76))]
def tail_at(u):
    f = u * (len(TAIL) - 1); i = min(int(f), len(TAIL) - 2); f -= i
    P = [TAIL[max(0, i - 1)], TAIL[i], TAIL[i + 1], TAIL[min(len(TAIL) - 1, i + 2)]]
    return 0.5 * (2 * P[1] + (P[2] - P[0]) * f + (2 * P[0] - 5 * P[1] + 4 * P[2] - P[3]) * f * f + (3 * P[1] - P[0] - 3 * P[2] + P[3]) * f ** 3)
for i in range(4): bone('tail.%d' % (i + 1), 'body' if i == 0 else 'tail.%d' % i, tail_at(i / 4), tail_at((i + 1) / 4))

PIECES = []
def piece(name, P, F, col, bones, shine=40, flat=False):
    """col, bones: one value, or a function of (place, index)"""
    c = [col(p, i) if callable(col) else col for i, p in enumerate(P)]
    b = [bones(p, i) if callable(bones) else [(1.0, bones)] for i, p in enumerate(P)]
    # a closed thing that is inside out is turned round (thin patches are written the right way)
    if not flat and name not in ('brow spot', 'cheek', 'ear in', 'belly', 'under'):
        m = sum((V3(p) for p in P), V3((0, 0, 0))) / len(P)
        if sum((V3(P[a]) - m).dot((V3(P[b_]) - m).cross(V3(P[c_]) - m)) for a, b_, c_ in F) < 0: F = [(a, c_, b_) for a, b_, c_ in F]
    PIECES.append(dict(name=name, P=[V3(p) for p in P], F=F, col=c, bones=b, shine=shine, flat=flat))
def grid(nu, nv, f, closed_u=False):
    """a sheet of places f(u, v); faces turned so that u x v looks out"""
    P = [f(i / (nu if closed_u else nu), j / nv) for j in range(nv + 1) for i in range(nu if closed_u else nu + 1)]
    w = nu if closed_u else nu + 1
    F = []
    for j in range(nv):
        for i in range(nu):
            a, b = j * w + i, j * w + (i + 1) % w; F += [(a, b, b + w), (a, b + w, a + w)]
    return P, F
def ball(c, r, nu=20, nv=12, turn=None):
    c, r = V3(c), V3(r)
    def f(u, v):
        a, t = tau * u, pi * (1 - v); d = V3((sin(t) * sin(a), cos(t), sin(t) * cos(a)))
        d = V3((d.x * r.x, d.y * r.y, d.z * r.z)); return c + (turn @ d if turn else d)
    return grid(nu, nv, f, True)
def turned(rx=0, ry=0, rz=0): return Matrix.Rotation(rz, 3, 'Z') @ Matrix.Rotation(ry, 3, 'Y') @ Matrix.Rotation(rx, 3, 'X')
def tube(path, radius, nu, nv, flat=1.0, face=None, bump=None):
    """along path(v); `face`: the way its flat side looks; radius(v)"""
    def f(u, v):
        e = 1e-3; p = path(v); t = (path(min(1, v + e)) - path(max(0, v - e))).normalized()
        n = face(p) if face else V3((0, 0, 1)); n = (n - t * n.dot(t)).normalized(); s = n.cross(t)
        a = -tau * u; r = radius(v) * (bump(u, v) if bump else 1); return p + s * (cos(a) * r) + n * (sin(a) * r * flat)
    return grid(nu, nv, f, True)
def bezier(*c):
    c = [V3(p) for p in c]
    def f(t):
        q = c
        while len(q) > 1: q = [a.lerp(b, t) for a, b in zip(q, q[1:])]
        return q[0]
    return f

# ---------- the head ----------
def on(E, R, x, y, lift=0.0):
    """on the front of a ball, over (x, y)"""
    k = 1 - ((x - E.x) / R.x) ** 2 - ((y - E.y) / R.y) ** 2
    p = V3((x, y, E.z + R.z * math.sqrt(max(0.0, k)))); n = V3(((x - E.x) / R.x ** 2, (y - E.y) / R.y ** 2, (p.z - E.z) / R.z ** 2)).normalized()
    return p + n * lift
def skin(p, i):
    c = SKIN
    for s in (-1, 1): c = mix(c, SKINP, 0.45 * (1 - step(0.1, 0.36, math.hypot(p.x - s * 0.66, (p.y + 0.12) * 1.35))) * (p.z > 0))
    return mix(c, hexc(0xF3C3AE), 0.7 * step(0.55, 0.95, abs(p.x) + max(0, p.y - 0.5) * 0.6))
piece('skin', *ball(HC, HR, 26, 18), skin, 'head', 30)

def rim(a): return math.radians(47.5 - 9.5 * max(0, sin(a)) ** 1.5 + 1.0 * max(0, -sin(a)))   # how wide the hood opens, all around
def hood_at(a, th, k=1.0):
    d = V3((sin(th) * cos(a), sin(th) * sin(a), cos(th)))
    peak = 0.10 * max(0, 1 - ((d - V3((0, 0.86, -0.5)).normalized()).length / 0.7)) if k >= 1 else 0
    return DC + V3((d.x * DR.x, d.y * DR.y, d.z * DR.z)) * (k + peak)
def hood(u, v):
    a = tau * u; r = rim(a)
    if v < 0.12: return hood_at(a, r + 0.10 * (1 - v / 0.12) * 1.0, 0.86 + 0.14 * v / 0.12)
    return hood_at(a, r + (pi - r) * ((v - 0.12) / 0.88))
def hood_col(p, i):
    c = mix(RUST, RUSTL, step(0.4, 1.6, p.y) * 0.7)
    c = mix(c, RUSTD, 0.45 * step(0.3, -0.7, p.y) )
    return c
piece('hood', *grid(44, 22, hood, True), hood_col, 'head', 30)
def on_hood(d, lift=0.012):
    d = V3(d).normalized(); p = hood_at(math.atan2(d.y, d.x), math.acos(max(-1, min(1, d.z)))); return p + (p - DC).normalized() * lift
def marking(name, mid, wide, tall, col, sq=2.0, turn=0.0, nu=26, nv=3):
    m = V3(mid).normalized(); x = V3((0, 1, 0)).cross(m).normalized(); y = m.cross(x)
    def f(u, v):
        a = -tau * u; k = (abs(cos(a)) ** sq + abs(sin(a)) ** sq) ** (-1 / sq); q, w = wide * cos(a) * k * v, tall * sin(a) * k * v
        return on_hood(m + x * (q * cos(turn) - w * sin(turn)) + y * (q * sin(turn) + w * cos(turn)), 0.016 * (1 - v ** 6) - 0.004)
    piece(name, *grid(nu, nv, f), col, 'head', 20)
for s in (-1, 1):
    marking('brow spot', (s * 0.40, 0.80, 0.50), 0.17, 0.105, CREAM, 2.0, s * -0.25)
    marking('cheek', (s * 0.94, -0.26, 0.30), 0.30, 0.38, CREAM, 2.4, s * 0.15)
def trim(v): a = tau * v; return hood_at(a, rim(a) + 0.02, 1.0)
P, F = grid(8, 66, lambda u, v: None or (lambda c, q: c + q)(trim(v), (lambda a, b: ((trim(v) - DC).normalized() * cos(a) + V3((cos(b), sin(b), 0)) * sin(a)) * (0.125 + 0.022 * abs(sin(11 * b))))(tau * u, tau * v)), True)
piece('trim', P, F, lambda p, i: mix(CREAM, CREAMD, 0.35 * abs(cos(11 * tau * (i // 8) / 66)) ** 3), 'head', 15)
for s, k in ((-1, 'L'), (1, 'R')):
    T = turned(rx=-0.12, ry=s * 0.22, rz=-s * 0.42); Ti = T.inverted(); c = V3((s * 0.98, 1.62, -0.12))
    def ear(p, i, T=Ti, c=c):
        q = T @ (p - c); e = math.hypot(q.x / 0.31, (q.y + 0.03) / 0.36)
        return mix(RUSTD, COCOA, step(-0.1, 0.42, q.y))
    P, F = ball(c, (0.45, 0.50, 0.21), 20, 12, T)
    piece('ear', P, F, ear, lambda p, i, k=k: [(step(1.18, 1.5, p.y), 'ear.' + k), (1 - step(1.18, 1.5, p.y), 'head')], 30)
    for rx, ry, dz, dy, cc in ((0.33, 0.37, 0.0, -0.035, CREAM), (0.20, 0.21, 0.020, -0.15, hexc(0xF3B9A4))):
        def inner(u, v, rx=rx, ry=ry, dz=dz, dy=dy):
            x, y = rx * cos(tau * u) * v, dy - ry * sin(tau * u) * v; return c + T @ V3((x, y, 0.21 * math.sqrt(1 - (x / 0.45) ** 2 - (y / 0.5) ** 2) + 0.014 + dz - 0.02 * v ** 8))
        piece('ear in', *grid(24, 3, inner), cc, lambda p, i, k=k: [(step(1.18, 1.5, p.y), 'ear.' + k), (1 - step(1.18, 1.5, p.y), 'head')], 20)

# ---------- hair: thick soft locks ----------
random.seed(11)
def lock(path, w, bones, nu=8, nv=10, flat=0.5, tint=0.0):
    P, F = tube(path, lambda v: max(0.012, w * (0.55 + 0.45 * sin(pi * min(1, v * 1.25 + 0.12))) * (1 - v ** 2.6) ** 0.8), nu, nv, flat, lambda p: (p - HC + V3((0, 0, 0.25))).normalized())
    def col(p, i):
        v, u = i // nu / nv, i % nu / nu
        c = mix(HAIRD, HAIR, step(0.0, 0.3, v)); c = mix(c, HAIRL, step(0.35, 1.0, v) * 0.75 + tint); return mix(c, HAIRL, 0.25 * max(0, -sin(tau * u)) * abs(sin(u * 40)))
    piece('hair', P, F, col, bones, 70)
def fringe(x0, x1, y1, w, lift=0.10, curl=0.0, tint=0.0):
    a = on(HC, HR, x0, 1.12, 0.02); b = on(HC, HR, x0 * 0.55 + x1 * 0.45, 0.93, 0.24 + lift); c = on(HC, HR, x1 * 0.95, y1 + 0.22, 0.17 + lift); d = on(HC, HR, x1 + curl, y1, 0.05 + lift * 0.6)
    lock(bezier(a, b, c, d), w, lambda p, i: [(0.75 * step(1.0, 0.5, p.y), 'fringe'), (1 - 0.75 * step(1.0, 0.5, p.y), 'head')], tint=tint)
for a in ((-0.60, -0.90, 0.20, 0.22, 0.00, 0.05, 0.05), (0.62, 0.90, 0.22, 0.22, 0.00, -0.04, 0.0), (0.44, 0.70, 0.36, 0.25, 0.04, 0.05, 0.10),
          (-0.40, -0.66, 0.36, 0.26, 0.04, 0.02, 0.0), (0.24, 0.42, 0.47, 0.25, 0.08, 0.10, 0.02), (-0.20, -0.42, 0.44, 0.24, 0.08, 0.02, 0.09), (0.12, -0.10, 0.37, 0.27, 0.12, -0.12, 0.05), (0.18, 0.16, 0.42, 0.20, 0.13, 0.12, 0.12)): fringe(*a)
for s, k in ((-1, 'L'), (1, 'R')):
    for x, y, w, dz, t in ((0.93, -0.62, 0.20, 0.10, 0.0), (0.80, -0.38, 0.17, 0.17, 0.08), (1.05, -0.40, 0.15, 0.03, 0.05)):
        a = on(HC, HR, s * 0.80, 0.66, 0.06); b = V3((s * (x + 0.06), 0.40, 0.88 + dz)); c = V3((s * (x + 0.10), y + 0.42, 0.92 + dz)); d = V3((s * (x - 0.13), y, 0.92 + dz))
        lock(bezier(a, b, c, d), w, lambda p, i, k=k: [(step(0.35, -0.45, p.y), 'lock.' + k), (1 - step(0.35, -0.45, p.y), 'head')], tint=t)
# one strand that never lies flat
lock(bezier((0.02, 1.10, 0.88), (0.10, 1.42, 1.16), (0.42, 1.62, 1.18), (0.50, 1.36, 1.24)), 0.09, 'fringe', 8, 10, 0.7, 0.1)

# ---------- the face, painted on: thin patches that follow the head ----------
def patch(name, cx, cy, f, nu, nv, col, b, lift, shine=0):
    """f(u, v) -> (dx, dy) in the face's plane"""
    P, F = grid(nu, nv, lambda u, v: on(HC, HR, cx + f(u, v)[0], cy + f(u, v)[1], lift)); piece(name, P, F, col, b, shine, True)
def disc(rx, ry, sq=2.0):
    def f(u, v):
        a = tau * u; k = (abs(cos(a)) ** sq + abs(sin(a)) ** sq) ** (-1 / sq); return rx * cos(a) * k * v, ry * sin(a) * k * v
    return f
def stroke(pts, w):
    path = bezier(*[(x, y, 0) for x, y in pts])
    def f(u, v):
        p = path(u); t = path(min(1, u + .01)) - path(max(0, u - .01)); t.normalize(); r = w * (0.35 + 0.65 * sin(pi * u) ** 0.5) * (2 * v - 1); return p.x - t.y * r, p.y + t.x * r
    return f
EX, EY, EW, EH = 0.40, 0.06, 0.165, 0.225
for s, k in ((-1, 'L'), (1, 'R')):
    e = 'eye.' + k; pv = on(HC, HR, s * EX, EY); bone(e, 'head', pv)
    bone('arc.' + k, 'head', on(HC, HR, s * EX, EY - 0.04)); bone('brow.' + k, 'head', on(HC, HR, s * EX, EY + 0.40)); bone('blush.' + k, 'head', on(HC, HR, s * 0.66, -0.14))
    patch('eye', s * EX, EY, disc(EW, EH, 2.3), 28, 5, lambda p, i, y0=EY: mix(INK, AMBER, 0.85 * step(0.0, -0.95, (p.y - y0) / EH) * step(1.02, 0.78, i // 29 / 5 + 0.0)), e, 0.012, 120)
    patch('eye', s * EX - 0.055, EY + 0.085, disc(0.055, 0.065), 14, 2, WHITE, e, 0.022); patch('eye', s * EX + 0.06, EY - 0.10, disc(0.026, 0.028), 10, 1, mix(WHITE, AMBER, 0.2), e, 0.022)
    LW = EW + 0.035
    patch('lash', s * EX, EY + EH + 0.02, stroke([(-LW, -0.055), (-LW * 0.5, 0.035), (LW * 0.5, 0.035), (LW, -0.055)], 0.030), 16, 2, INK, 'lash.' + k, 0.036)
    bone('lash.' + k, 'head', on(HC, HR, s * EX, EY + EH + 0.02))
    patch('arc', s * EX, EY - 0.04, stroke([(-0.17, -0.06), (-0.10, 0.17), (0.10, 0.17), (0.17, -0.06)], 0.032), 18, 2, INK, 'arc.' + k, 0.034)
    patch('brow', s * EX, EY + 0.40, stroke([(-0.11, -0.015 - 0.01 * s), (0, 0.04), (0.11, -0.015 + 0.01 * s)], 0.024), 10, 2, HAIRD, 'brow.' + k, 0.02)
    patch('blush', s * 0.66, -0.14, disc(0.19, 0.12), 20, 4, lambda p, i: (*PINK, 0.75 * (1 - step(0.3, 1.0, i // 21 / 4))), 'blush.' + k, 0.010)
MY = -0.20
bone('smile', 'head', on(HC, HR, 0, MY)); bone('mouth', 'head', on(HC, HR, 0, MY - 0.02)); bone('line', 'head', on(HC, HR, 0, MY - 0.01))
for s in (-1, 1): patch('smile', 0, MY, stroke([(0, 0.0), (s * 0.02, -0.075), (s * 0.095, -0.075), (s * 0.115, 0.012)], 0.016), 10, 2, INK, 'smile', 0.014)
patch('line', 0, MY, stroke([(-0.055, -0.015), (0, 0.005), (0.055, -0.015)], 0.016), 8, 2, INK, 'line', 0.014)
patch('mouth', 0, MY - 0.03, disc(0.095, 0.11, 2.2), 20, 4, lambda p, i: mix(hexc(0x6E2430), BEAN, step(MY - 0.05, MY - 0.12, p.y)), 'mouth', 0.014)

# ---------- the outfit ----------
def bell(u, v):
    a = tau * u; y = -0.60 - 1.50 * v
    r = 0.44 + 0.30 * step(0, 0.35, v) + 0.33 * step(0.2, 1.0, v); r += 0.035 * step(0.45, 1, v) * sin(9 * a + 0.6)
    if v > 0.94: r *= 1 - 0.18 * ((v - 0.94) / 0.06) ** 2
    return V3((r * sin(a), y, r * cos(a) * 0.90))
def bell_col(p, i):
    c = mix(RUST, RUSTL, 0.5 * step(-1.9, -0.8, p.y))
    return mix(c, RUSTD, step(-1.93, -2.0, p.y))
def bell_w(p, i):
    lo = step(-1.35, -2.05, p.y); up = step(-1.7, -0.8, p.y); return [(lo * 0.8, 'hem'), (up, 'chest'), (max(0, 1 - up - lo * 0.8), 'body')]
piece('bell', *grid(54, 18, lambda u, v: bell(u, 1 - v), True), bell_col, bell_w, 25)
def belly(u, v):
    a = tau * u; k = (abs(cos(a)) ** 2.5 + abs(sin(a)) ** 2.5) ** (-1 / 2.5); an = 0.62 * cos(a) * k * v; h = 0.68 + 0.42 * sin(a) * k * v
    q = bell(an / tau % 1.0, 1 - h); return q + V3((q.x, 0, q.z)).normalized() * (0.018 * (1 - v ** 6) - 0.004)
piece('belly', *grid(30, 6, lambda u, v: belly(-u % 1.0, v)), lambda p, i: mix(COCOAL, COCOA, step(-1.0, -1.9, p.y)), bell_w, 20)
piece('under', *grid(24, 1, lambda u, v: V3((sin(tau * u), 0, cos(tau * u) * 0.9)) * (0.85 * (1 - v)) + V3((0, -2.06, 0)), True), COCOA, 'hem', 10)
def ruff(u, v):
    b = tau * v; a = tau * u; r = 0.185 + 0.05 * abs(sin(6.5 * b)); d = V3((sin(b), 0, cos(b)))
    return V3((0, -0.70 - 0.05 * cos(b), 0.03)) + V3((d.x * 0.58, 0, d.z * 0.56)) + (d * cos(a) * 1.05 + V3((0, 1, 0)) * sin(a) * 0.8) * r
P, F = grid(8, 65, ruff, True); piece('ruff', P, F, lambda p, i: mix(CREAM, CREAMD, 0.55 * abs(cos(6.5 * tau * (i // 8) / 65)) ** 4), 'chest', 15)
leaf = V3((0.0, -0.93, 0.80))
for r, c in ((0.55, LEAF), (-0.65, LEAFD), (2.6, LEAF)):
    P, F = ball((0, 0.13, 0), (0.065, 0.14, 0.03), 8, 6); T = turned(rx=-0.15, rz=-r); piece('leaf', [leaf + T @ p for p in P], F, lambda p, i, c=c: mix(c, WHITE, 0.15 * step(0.02, 0.05, p.z - leaf.z)), 'chest', 70)
piece('leaf', *ball(leaf + V3((0, 0, 0.02)), (0.06, 0.06, 0.05), 8, 6), hexc(0xFFD36B), 'chest', 160)
for s, k in ((-1, 'L'), (1, 'R')):
    h = BONES['hand.' + k][1]; sh = V3((s * 0.52, -0.98, 0.18)); ell = V3((s * 0.98, -1.28, 0.50))
    path = bezier(sh, ell, h + V3((s * 0.10, 0.02, -0.16)))
    P, F = tube(path, lambda v: 0.17 + 0.05 * v, 12, 8, 1.0)
    piece('sleeve', P, F, lambda p, i: mix(RUST, RUSTD, 0.4 * step(0.5, 1, i // 12 / 8)), lambda p, i, k=k: [(step(0, 1, i // 12 / 8), 'hand.' + k), (1 - step(0, 1, i // 12 / 8), 'chest')], 25)
    T = turned(rz=s * 0.15)
    piece('mitt', *ball(h, (0.235, 0.225, 0.215), 16, 10, T), lambda p, i: mix(COCOA, COCOAL, step(-0.1, 0.25, p.y - h.y)), 'hand.' + k, 40)
    P, F = tube(lambda v, h=h, s=s: h + V3((s * 0.09, 0.02, -0.14)) + V3((s * 0.6, 0.1, -0.8)).normalized().cross(V3((0, 1, 0))).normalized() * (0.19 * cos(tau * v)) + V3((0, 0.19 * sin(tau * v), 0)), lambda v: 0.055, 6, 16)
    piece('cuff', P, F, CREAM, 'hand.' + k, 15)
    for x, y, r in ((0, -0.03, 0.085), (-0.10, 0.075, 0.036), (0, 0.115, 0.038), (0.10, 0.075, 0.036)):
        z = 0.215 * math.sqrt(max(0, 1 - (x / 0.235) ** 2 - (y / 0.225) ** 2)); piece('bean', *ball(h + V3((x, y, z - 0.005)), (r, r * 0.9, 0.025), 9, 4), BEAN, 'hand.' + k, 60)
    f = V3((s * 0.42, -2.03, 0.52)); piece('boot', *ball(f, (0.29, 0.20, 0.42), 14, 8, turned(ry=s * 0.16)), lambda p, i: mix(COCOA, COCOAL, step(-2.1, -1.85, p.y)), 'foot.' + k, 45)

# ---------- the tail ----------
NT, UT = 56, 14
def tail_r(v): return (0.20 + 0.40 * step(0, 0.45, v)) * (1 - max(0, (v - 0.62) / 0.38) ** 2.4) ** 0.5 * 1.0
P, F = tube(tail_at, lambda v: max(0.015, tail_r(v)), UT, NT, 1.0, None, lambda u, v: 1 + 0.05 * sin(5 * tau * u + 16 * v) * step(0.1, 0.4, v) + 0.035 * abs(sin(v * pi * 5)))
def tail_col(p, i):
    v, u = i // UT / NT, i % UT / UT; w = v + 0.006 * sin(3 * tau * u); r = step(-0.12, 0.12, cos(w * pi * 2 * 4.6 + 0.6)); c = mix(RUSTD, mix(RUSTL, CREAM, 0.55), r); return mix(c, COCOA, step(0.88, 0.93, w))
def tail_w(p, i):
    f = i // UT / NT * 4 - 0.5; a = max(0, min(3, math.floor(f))); b = min(3, a + 1); t = max(0, min(1, f - a)); return [(1 - t, 'tail.%d' % (a + 1)), (t, 'tail.%d' % (b + 1))]
piece('tail', P, F, tail_col, tail_w, 25)

# ---------- worn or held only in some moves: pieces whose name starts with '+' ----------
def flatring(cx, cy, r, t, turn): return tube(lambda v: V3((cx, cy, 1.10)) + turn @ V3((r * cos(tau * v), r * 0.95 * sin(tau * v), 0)), lambda v: t, 8, 28)
def glasses(name, col, r, t, lens=None):
    for s in (-1, 1):
        T = turned(rx=0.05, ry=s * 0.36); piece(name, *flatring(s * EX, EY, r, t, T), col, 'head', 160)
        if lens: piece(name, *ball((s * EX, EY, 1.09), (r, r * 0.95, 0.03), 24, 10, T), lens, 'head', 255)
        piece(name, *tube(bezier((s * (EX + r * 0.92), EY + 0.04, 1.0), (s * 0.95, EY + 0.06, 0.80), (s * 1.08, EY + 0.05, 0.45)), lambda v: t, 8, 6), col, 'head', 160)
    piece(name, *tube(bezier((-EX + r * 0.9, EY + 0.04, 1.18), (0, EY + 0.11, 1.26), (EX - r * 0.9, EY + 0.04, 1.18)), lambda v: t, 8, 8), col, 'head', 160)
glasses('+shades', hexc(0x2A2230), 0.29, 0.040, hexc(0x1B1622)); glasses('+glasses', hexc(0x5A3A2A), 0.31, 0.030)
BLUE = hexc(0x4BA3D9)
piece('+headphones', *tube(lambda v: V3((1.52 * cos(0.1 + (pi - 0.2) * v), 0.30 + 1.50 * sin(0.1 + (pi - 0.2) * v), -0.02)), lambda v: 0.085, 10, 40), BLUE, 'head', 120)
for s in (-1, 1):
    piece('+headphones', *ball((s * 1.44, 0.28, 0), (0.20, 0.42, 0.42), 20, 14), WHITE, 'head', 120); piece('+headphones', *ball((s * 1.58, 0.28, 0), (0.12, 0.30, 0.30), 18, 12), BLUE, 'head', 160)
RED = hexc(0xE23A3A)
piece('+hat', *tube(bezier((0, 1.52, -0.10), (0.0, 2.15, -0.12), (0.10, 2.75, -0.12), (0.85, 2.60, 0.0), (0.92, 2.05, 0.12)), lambda v: 0.58 * (1 - v) ** 0.75 + 0.07, 24, 22), lambda p, i: mix(RED, hexc(0xA82230), 0.4 * step(2.3, 1.6, p.y)), 'head', 25)
piece('+hat', *tube(lambda v: V3((0.62 * sin(tau * v), 1.62 - 0.03 * cos(tau * v), -0.08 + 0.60 * cos(tau * v))), lambda v: 0.15 + 0.02 * abs(sin(7 * tau * v)), 12, 48), WHITE, 'head', 10)
piece('+hat', *ball((0.93, 1.98, 0.14), (0.18, 0.18, 0.18), 16, 10), WHITE, 'head', 10)
H = BONES['hand.R'][1]
piece('+cup', *tube(lambda v: H + V3((0, 0.05 + 0.42 * v, 0.24)), lambda v: 0.02 if v <= 0 else 0.18 + 0.05 * v if v < 0.97 else 0.0, 22, 24), lambda p, i: hexc(0x6B3B22) if i // 22 >= 24 else hexc(0xFFF7EE), 'hand.R', 160)
piece('+cup', *tube(lambda v: H + V3((0.20 + 0.13 * sin(pi * v), 0.27 + 0.12 * cos(pi * v), 0.24)), lambda v: 0.035, 8, 12), hexc(0xFFF7EE), 'hand.R', 160)
piece('+cup', *ball(H + V3((0, 0.26, 0.445)), (0.075, 0.075, 0.025), 14, 8), hexc(0xF26D7D), 'hand.R', 60)
piece('+bamboo', *tube(lambda v: H + V3((0.10 - 0.05 * v, -0.30 + 1.0 * v, 0.24)), lambda v: (0.075 + 0.018 * (abs(cos(v * pi * 4)) > 0.96)) * (0 if v in (0, 1) else 1), 14, 48), lambda p, i: hexc(0x8ECB58) if i // 14 % 12 > 1 else hexc(0x5F9A3C), 'hand.R', 80)
for x, y, r in ((0.27, 0.60, -0.6), (-0.08, 0.72, 0.9), (0.24, 0.42, -1.1)): piece('+bamboo', *ball(H + V3((x, y, 0.24)), (0.075, 0.24, 0.03), 14, 8, turned(rz=r)), LEAFD, 'hand.R', 60)
WOOD = hexc(0xD98B45)
for x, y, rx, ry in ((0.30, -1.60, 0.42, 0.38), (-0.05, -1.42, 0.31, 0.29)): piece('+guitar', *ball((x, y, 1.12), (rx, ry, 0.12), 26, 14), WOOD, 'chest', 140)
piece('+guitar', *ball((0.10, -1.50, 1.225), (0.12, 0.12, 0.03), 16, 8), COCOA, 'chest', 60)
piece('+guitar', *tube(bezier((0.02, -1.46, 1.22), (-0.95, -0.98, 1.22)), lambda v: 0.06, 8, 6), COCOAL, 'chest', 100); piece('+guitar', *ball((-1.03, -0.94, 1.22), (0.15, 0.085, 0.05), 14, 8, turned(rz=-0.46)), COCOA, 'chest', 100)

def normals(p):
    n = [V3((0, 0, 0)) for _ in p['P']]
    for a, b, c in p['F']:
        A, B, C = p['P'][a], p['P'][b], p['P'][c]; k = (B - A).cross(C - A)
        for i in (a, b, c): n[i] += k
    # (places that lie on each other share theirs)
    key = {}
    for i, q in enumerate(p['P']): key.setdefault((round(q.x, 4), round(q.y, 4), round(q.z, 4)), []).append(i)
    for v in key.values():
        if len(v) > 1:
            s = sum((n[i] for i in v), V3((0, 0, 0)))
            for i in v: n[i] = s.copy()
    return [k.normalized() if k.length > 1e-12 else V3((0, 0, 1)) for k in n]

def build(rays=30):
    """normals, and the paint: a soft shade where things meet, an uneven hand-painted wash"""
    P, F = [], []
    for p in PIECES:
        p['N'] = normals(p)
        if not p['flat'] and p['name'][0] != '+': o = len(P); P += p['P']; F += [tuple(i + o for i in f) for f in p['F']]
    tree = BVHTree.FromPolygons(P, F)
    for p in PIECES:
        if p['flat'] or p['name'][0] == '+': continue
        out = []
        for q, n, c in zip(p['P'], p['N'], p['col']):
            hit = 0; R = 0.6; t = n.orthogonal().normalized(); b = n.cross(t)
            for k in range(rays):
                u = (k + 0.5) / rays; a = k * 2.39996; r = math.sqrt(u); h = tree.ray_cast(q + n * 0.03, (t * (r * cos(a)) + b * (r * sin(a)) + n * math.sqrt(1 - u)).normalized(), R)
                if h[0] is not None: hit += 1 - h[3] / R
            soft = p['name'] == 'skin'; ao = 1 - (0.30 if soft else 0.80) * hit / rays; k = 0.35 if soft else 1.0
            wash = 1 + k * (0.09 * N.noise(q * 2.1) + 0.08 * N.noise(q * 5.0 + V3((9, 2, 5))) + 0.05 * N.noise(V3((q.x * 14, q.y * 5, q.z * 14))))
            # shade leans to plum, not to grey
            out.append(tuple(max(0, min(1, x * w * wash)) for x, w in zip(c, (ao ** 0.75, ao, ao ** 0.85))))
        p['col'] = out
    return BONES, PIECES
