"""Draws Momo, a 2D red panda, in code: all 46 Shimeji frames.

  python -I draw_momo.py [out folder]          (default: ./momo2d)

Every frame is drawn at 4x and scaled down to 128 x 128, facing LEFT, with the
anchors the template uses (feet on the bottom edge, wall at x 64, ceiling at
y 48, seat edge at y 112, pointer 120 px above the feet). Then:

  python -I build_pack.py momo2d
"""
import math, os, sys
from PIL import Image, ImageDraw, ImageFilter, ImageChops

HERE = os.path.dirname(os.path.abspath(__file__))
S = 4                      # drawing scale
N = 128 * S                # canvas size

RUST = (205, 84, 40)
RUST_HI = (232, 120, 62)
RUST_DK = (150, 56, 28)
TAIL_LT = (236, 158, 92)
TAIL_TIP = (110, 42, 26)
CREAM = (252, 246, 236)
DARK = (66, 40, 34)
DARK_FAR = (44, 28, 26)
LINE = (46, 28, 24)
EYE = (28, 18, 16)
BLUSH = (246, 140, 130)


def P(x, y):
    return (x * S, y * S)


def ell_pts(cx, cy, rx, ry, rot=0.0, n=72):
    c, s = math.cos(math.radians(rot)), math.sin(math.radians(rot))
    out = []
    for i in range(n):
        a = 2 * math.pi * i / n
        x, y = rx * math.cos(a), ry * math.sin(a)
        out.append(P(cx + x * c - y * s, cy + x * s + y * c))
    return out


class Layer:
    """One part of the body, drawn on its own and outlined as a whole."""

    def __init__(self):
        self.im = Image.new('RGBA', (N, N), (0, 0, 0, 0))
        self.d = ImageDraw.Draw(self.im, 'RGBA')  # blend see-through colours

    def ell(self, cx, cy, rx, ry, fill, rot=0.0):
        self.d.polygon(ell_pts(cx, cy, rx, ry, rot), fill=fill)

    def cap(self, a, b, r1, r2, fill):
        (x1, y1), (x2, y2) = a, b
        dx, dy = x2 - x1, y2 - y1
        L = math.hypot(dx, dy) or 1e-6
        nx, ny = -dy / L, dx / L
        self.ell(x1, y1, r1, r1, fill)
        self.ell(x2, y2, r2, r2, fill)
        self.d.polygon([P(x1 + nx * r1, y1 + ny * r1), P(x2 + nx * r2, y2 + ny * r2),
                        P(x2 - nx * r2, y2 - ny * r2), P(x1 - nx * r1, y1 - ny * r1)], fill=fill)

    def clipped(self, draw_fn):
        """Draw something that only shows where this part already is."""
        t = Layer()
        draw_fn(t)
        mask = ImageChops.multiply(t.im.getchannel('A'), self.im.getchannel('A'))
        t.im.putalpha(mask)
        self.im.alpha_composite(t.im)

    def line(self, pts, fill, w):
        self.d.line([P(*p) for p in pts], fill=fill, width=max(1, int(w * S)), joint='curve')

    def put(self, canvas, outline=1.6):
        a = self.im.getchannel('A')
        k = int(outline * S) * 2 + 1
        ol = a.filter(ImageFilter.MaxFilter(k))
        base = Image.new('RGBA', (N, N), LINE + (0,))
        base.putalpha(ol)
        base.alpha_composite(self.im)
        canvas.alpha_composite(base)


# ---------------------------------------------------------------- parts

def limb(canvas, hip, foot, r1=4.6, r2=3.8, paw='floor', color=DARK):
    L = Layer()
    L.cap(hip, foot, r1, r2, color)
    fx, fy = foot
    if paw == 'floor':
        L.ell(fx - 2.2, fy + 0.6, r2 + 1.8, 3.0, color)
    elif paw == 'ball':
        L.ell(fx, fy, r2 + 1.0, r2 + 1.0, color)
    L.put(canvas)


def smooth(pts, steps=12):
    """Catmull-Rom through the points."""
    if len(pts) < 3:
        return pts
    p = [pts[0]] + list(pts) + [pts[-1]]
    out = []
    for i in range(1, len(p) - 2):
        p0, p1, p2, p3 = p[i - 1], p[i], p[i + 1], p[i + 2]
        for k in range(steps):
            t = k / steps
            t2, t3 = t * t, t * t * t
            out.append(tuple(0.5 * ((2 * p1[j]) + (-p0[j] + p2[j]) * t + (2 * p0[j] - 5 * p1[j] + 4 * p2[j] - p3[j]) * t2
                                    + (-p0[j] + 3 * p1[j] - 3 * p2[j] + p3[j]) * t3) for j in range(2)))
    out.append(pts[-1])
    return out


def tail(canvas, pts, w=8.5):
    L = Layer()
    path = smooth(pts)
    lens = [0.0]
    for a, b in zip(path, path[1:]):
        lens.append(lens[-1] + math.hypot(b[0] - a[0], b[1] - a[1]))
    total = lens[-1] or 1
    band = max(6.0, total / 5.5)
    for (x, y), s in zip(path, lens):
        t = s / total
        r = w * (0.72 + 0.5 * math.sin(math.pi * min(1, t * 1.15))) * (0.75 if t > 0.92 else 1)
        if t > 0.9:
            col = TAIL_TIP
        else:
            col = RUST if int(s / band) % 2 == 0 else TAIL_LT
        L.ell(x, y, r, r, col)
    L.put(canvas)


def body(canvas, cx, cy, rx, ry, rot=0.0, belly='low'):
    L = Layer()
    L.ell(cx, cy, rx, ry, RUST, rot)

    def shade(t):
        if belly == 'low':
            # dark underside along the bottom of the body
            c, s = math.cos(math.radians(rot)), math.sin(math.radians(rot))
            ox, oy = -s * ry * 0.75, c * ry * 0.75
            t.ell(cx + ox, cy + oy, rx * 0.95, ry * 0.55, DARK, rot)
        elif belly == 'back':
            pass
        elif belly == 'front':
            # sitting up, facing us: a dark chest and tummy
            t.ell(cx, cy + ry * 0.55, rx * 0.55, ry * 0.6, DARK, rot)
        c, s = math.cos(math.radians(rot)), math.sin(math.radians(rot))
        hx, hy = s * ry * 0.45 - c * rx * 0.25, -c * ry * 0.45 - s * rx * 0.25
        t.ell(cx + hx, cy + hy, rx * 0.55, ry * 0.35, RUST_HI + (150,), rot)
    L.clipped(shade)
    L.put(canvas)


def head(canvas, x, y, R=22.0, tilt=0.0, yaw=25.0, expr='normal', look=(0.0, 0.0), up=0.0, sx=1.0, sy=1.0):
    """yaw: 0 faces us, positive turns to the left (his front), 180 shows the back of his head."""
    a = math.radians(yaw)
    ct, st = math.cos(math.radians(tilt)), math.sin(math.radians(tilt))
    back = abs(yaw) > 110

    def at(u, v):
        u, v = u * R * sx, v * R * sy
        return (x + u * ct - v * st, y + u * st + v * ct)

    def proj(u0, v, d):
        """A point on the face: where it shows, and how much it faces us (0..1)."""
        u = u0 * math.cos(a) - d * math.sin(a)
        fz = (u0 * math.sin(a) + d * math.cos(a)) / max(0.3, math.hypot(u0, d))
        return u, v - up * (0.18 if v > -0.6 else 0.05), fz

    L = Layer()
    # ears (behind the head shape): big rounded triangles with white fur inside
    for side in (-1, 1):
        eu = side * 0.7 * math.cos(a) - 0.1 * math.sin(a) if not back else side * 0.7
        rot = tilt + side * 24
        def tri(w, top, bottom, k):
            # a rounded triangle pointing up and a little outward
            l, tp, r = at(eu - w, bottom), at(eu + side * k, top), at(eu + w, bottom)
            return [P(*l), P(*tp), P(*r)]
        L.d.polygon(tri(0.4, -1.12, -0.5, 0.16), fill=RUST)
        L.ell(*at(eu + side * 0.15, -1.05), R * 0.13, R * 0.13, RUST)
        L.d.polygon(tri(0.26, -1.0, -0.56, 0.12), fill=DARK if back else CREAM)
        if not back:
            L.d.polygon(tri(0.12, -0.86, -0.58, 0.08), fill=DARK)
    # the head itself, a little wider than tall
    L.ell(x, y, R * 1.06 * sx, R * 0.9 * sy, RUST, tilt)
    # fluffy white cheek fur sticking out at the sides
    if not back:
        for side in (-1, 1):
            u0, _, fz = proj(side * 0.75, 0.4, 0.55)
            if fz < -0.2:
                continue
            edge = side * 1.0
            for v, k in ((0.18, 0.16), (0.36, 0.2), (0.54, 0.16)):
                base1, base2 = at(edge * 0.82, v - k * 0.9), at(edge * 0.82, v + k * 0.9)
                tip = at(edge * 1.13, v + 0.06)
                L.d.polygon([P(*base1), P(*tip), P(*base2)], fill=CREAM)
            L.ell(*at(edge * 0.8, 0.36), R * 0.18 * sx, R * 0.26 * sy, CREAM, tilt)

    def face(t):
        # soft top highlight
        hx, hy = at(-0.15 if not back else 0, -0.45)
        t.ell(hx, hy, R * 0.55 * sx, R * 0.3 * sy, RUST_HI + (140,), tilt)
        if back:
            t.ell(*at(0, 0.55), R * 0.6 * sx, R * 0.4 * sy, RUST_DK + (120,), tilt)
            return
        # white cheeks
        for side in (-1, 1):
            u, v, fz = proj(side * 0.58, 0.36, 0.7)
            if fz > 0.05:
                t.ell(*at(u, v), R * 0.28 * sx * max(0.5, fz), R * 0.23 * sy, CREAM, tilt)
        # white brows
        for side in (-1, 1):
            u, v, fz = proj(side * 0.36, -0.36, 0.88)
            if fz > 0.15:
                t.ell(*at(u, v), R * 0.12 * sx * max(0.4, fz), R * 0.08 * sy, CREAM, tilt)
        # tear marks
        for side in (-1, 1):
            u1, v1, fz = proj(side * 0.4, 0.12, 0.86)
            u2, v2, _ = proj(side * 0.32, 0.46, 0.9)
            if fz > 0.15:
                t.line([at(u1, v1), at(u2, v2)], RUST_DK, R * 0.1 * max(0.5, fz))
        # muzzle
        u, v, fz = proj(0, 0.44, 0.97)
        t.ell(*at(u, v), R * 0.36 * sx * max(0.55, fz), R * 0.25 * sy, CREAM, tilt)
    L.clipped(face)

    if not back:
        d = L
        # eyes
        for side in (-1, 1):
            u, v, fz = proj(side * 0.4, 0.04, 0.86)
            if fz < 0.15:
                continue
            ex, ey = at(u, v)
            w = max(0.45, fz)
            if expr in ('normal', 'surprised'):
                big = 1.15 if expr == 'surprised' else 1.0
                rx, ry = R * 0.145 * w * big, R * 0.175 * big
                lx, ly = look
                d.ell(ex + lx * R * 0.05, ey + ly * R * 0.05, rx, ry, EYE, tilt)
                d.ell(ex - rx * 0.3 + lx * R * 0.05, ey - ry * 0.42 + ly * R * 0.05, rx * 0.42, rx * 0.42, (255, 255, 255))
                d.ell(ex + rx * 0.35, ey + ry * 0.35, rx * 0.18, rx * 0.18, (255, 255, 255, 200))
            elif expr == 'happy':
                k = R * 0.12 * w
                d.line([(ex - k, ey + 1), (ex, ey - k * 0.8), (ex + k, ey + 1)], EYE, R * 0.07)
            elif expr in ('sleep', 'yawn'):
                k = R * 0.12 * w
                d.line([(ex - k, ey - 0.5), (ex, ey + k * 0.55), (ex + k, ey - 0.5)], EYE, R * 0.065)
            elif expr == 'dizzy':
                k = R * 0.19 * w
                pts = [(ex + math.cos(t * 0.55 + side) * k * t / 16, ey + math.sin(t * 0.55 + side) * k * t / 16 * 1.1)
                       for t in range(0, 17)]
                d.ell(ex, ey, k * 1.05, k * 1.1, (255, 255, 255), tilt)
                d.line(pts, EYE, R * 0.06)
            elif expr == 'strain':
                k = R * 0.11 * w
                sgn = side * (1 if yaw >= 0 else -1)
                d.line([(ex - k * sgn, ey - k), (ex + k * sgn, ey), (ex - k * sgn, ey + k)], EYE, R * 0.065)
            # a little blush under the eye
            bu, bv, _ = proj(side * 0.5, 0.26, 0.8)
            d.ell(*at(bu, bv), R * 0.1 * w, R * 0.05, BLUSH + (150,), tilt)
        # nose and mouth
        u, v, fz = proj(0, 0.33, 1.05)
        nx, ny = at(u, v)
        d.ell(nx, ny, R * 0.1 * sx, R * 0.07, EYE, tilt)
        d.ell(nx - R * 0.03, ny - R * 0.025, R * 0.03, R * 0.02, (255, 255, 255, 160))
        mu, mv, _ = proj(0, 0.5, 1.0)
        mx, my = at(mu, mv)
        if expr == 'yawn':
            d.ell(mx, my + R * 0.1, R * 0.13, R * 0.17, EYE)
            d.ell(mx, my + R * 0.17, R * 0.08, R * 0.07, (236, 110, 120))
        elif expr in ('surprised', 'strain', 'dizzy'):
            d.ell(mx, my + R * 0.04, R * 0.06, R * 0.07 if expr == 'surprised' else R * 0.04, EYE)
        else:
            k = R * 0.08
            d.line([(mx - k * 1.8, my - k * 0.2), (mx - k * 0.9, my + k * 0.6), (mx, my - k * 0.1)], EYE, R * 0.045)
            d.line([(mx, my - k * 0.1), (mx + k * 0.9, my + k * 0.6), (mx + k * 1.8, my - k * 0.2)], EYE, R * 0.045)
    L.put(canvas)


# ---------------------------------------------------------------- poses

def frame(parts, rotate=None):
    c = Image.new('RGBA', (N, N), (0, 0, 0, 0))
    for fn, kw in parts:
        fn(c, **kw)
    if rotate:
        ang, (px, py) = rotate
        c = c.rotate(ang, resample=Image.BICUBIC, center=P(px, py))
    return c.resize((128, 128), Image.LANCZOS)


def H(**kw):
    return (head, kw)


def B(*a, **kw):
    kw.update(dict(zip(('cx', 'cy', 'rx', 'ry', 'rot'), a)))
    return (body, kw)


def T(pts, w=8.5):
    return (tail, dict(pts=pts, w=w))


def Lg(hip, foot, r1=4.6, r2=3.8, paw='floor', far=False):
    return (limb, dict(hip=hip, foot=foot, r1=r1, r2=r2, paw=paw, color=DARK_FAR if far else DARK))


def quad(phase=0.0, dx=0, dy=0, expr='normal', yaw=25, tilt=0, look=(0, 0), tail_pts=None, bob=0):
    bx, by = 72 + dx, 99 + dy + bob
    fy = 124
    t = tail_pts or [(bx + 20, by - 4), (bx + 32, by - 14), (bx + 36, by - 30), (bx + 30, by - 43)]
    return [
        Lg((bx - 11, by + 3), (bx - 11 - 6 * phase, fy), far=True),
        Lg((bx + 19, by + 3), (bx + 19 + 6 * phase, fy), far=True),
        T(t),
        B(bx, by, 24, 16, -4),
        Lg((bx - 16, by + 5), (bx - 17 + 6 * phase, fy)),
        Lg((bx + 14, by + 5), (bx + 13 - 6 * phase, fy)),
        H(x=bx - 28, y=by - 26, R=22, yaw=yaw, tilt=tilt, expr=expr, look=look),
    ]


def held(expr='normal', kick=0, yaw=10):
    return [
        T([(66, 88), (68, 100), (73, 111), (81, 119)], 7.5),
        Lg((57, 84), (55 - kick * 4, 104 - kick * 5), paw='ball', far=True),
        Lg((71, 84), (73 + kick * 4, 104 - (1 - kick) * 3), paw='ball', far=True),
        B(64, 70, 15, 21, 0, belly='front'),
        Lg((55, 62), (52, 80), 4, 3.4, paw='ball'),
        Lg((73, 62), (76, 80), 4, 3.4, paw='ball'),
        H(x=64, y=34, R=21, yaw=yaw, expr=expr),
    ]


def sit(yaw=8, tilt=0, expr='normal', look=(0, 0), up=0.0, breath=0.0, sway=0.0, hx=0.0, extra=()):
    back = abs(yaw) > 110
    tail_p = T([(76, 118), (94, 122), (106 + sway * 0.5, 112), (108 + sway, 98 + abs(sway) * 0.3)], 8)
    parts = [] if back else [tail_p]
    parts += [
        B(64, 104 - breath * 0.4, 17 + breath * 0.3, 19 + breath * 0.5, 0, belly='back' if back else 'front'),
        Lg((51, 119), (47, 123), 4.4, 4.0),
        Lg((77, 119), (81, 123), 4.4, 4.0),
    ]
    if back:
        parts.append(tail_p)
    else:
        parts += [Lg((59, 108), (58, 122), 3.7, 3.3, paw='ball'), Lg((69, 108), (70, 122), 3.7, 3.3, paw='ball')]
    parts.append(H(x=63 + hx, y=66 - breath * 0.8, R=23, yaw=yaw, tilt=tilt, expr=expr, look=look, up=up))
    return parts + list(extra)


def climb(reach=0):
    # wall at x = 64 on his left; reach: -1 near paw up, 0 both holding, 1 far paw up
    return [
        T([(90, 112), (101, 119), (110, 112), (112, 99)], 7.5),
        Lg((86, 84), (67, 80 if reach < 1 else 60), 4.5, 3.6, paw='ball', far=True),
        Lg((86, 112), (68, 123), 5, 4, paw='ball', far=True),
        B(82, 98, 14, 21, 0),
        Lg((74, 110), (67, 121), 5, 4, paw='ball'),
        Lg((74, 84), (66, 56 if reach < 0 else 72), 4.5, 3.6, paw='ball'),
        H(x=83, y=64, R=21, yaw=42, tilt=-10, look=(-1, -1)),
    ]


def ceiling(step=0):
    # ceiling at y = 48; arms up in a V, legs dangling
    l, r = {0: (40, 88), 1: (30, 84), 2: (44, 98)}[step]
    return [
        Lg((53, 92), (l, 50), 4.5, 3.6, paw='ball', far=True),
        Lg((75, 92), (r, 50), 4.5, 3.6, paw='ball', far=True),
        T([(72, 110), (83, 115), (91, 123)], 6.5),
        B(64, 103, 15, 16, 0, belly='front'),
        Lg((58, 112), (56 - step, 124), 4.5, 3.8, paw='ball'),
        Lg((70, 112), (72 + step, 124), 4.5, 3.8, paw='ball'),
        H(x=64, y=72, R=21, yaw=12, look=(0, -1)),
    ]


def edge(legs):
    # seat edge at y = 112
    return [
        T([(76, 108), (85, 116), (88, 126)], 6.5),
        B(64, 96, 17, 17, 0, belly='front'),
        Lg((56, 108), legs[0], 5, 4, paw='ball'),
        Lg((72, 108), legs[1], 5, 4, paw='ball'),
        Lg((57, 94), (55, 110), 4.5, 3.8, paw='ball'),
        Lg((71, 94), (73, 110), 4.5, 3.8, paw='ball'),
        H(x=62, y=60, R=23, yaw=12, expr='happy' if legs[0][1] < 120 and legs[0][0] < 50 else 'normal'),
    ]


def carry(phase=0, throw=False):
    lean = -14 if throw else -6
    parts = [
        T([(80, 108), (97, 116), (109, 108), (111, 95)], 8),
        Lg((64, 110), (60 + 5 * phase, 124), far=True),
        B(68, 96, 15, 20, lean, belly='front'),
        Lg((72, 110), (74 - 5 * phase, 124)),
    ]
    if throw:
        parts += [H(x=56, y=60, R=21, yaw=30, expr='happy'),
                  Lg((62, 84), (36, 70), 4.5, 3.6, paw='ball'),
                  Lg((68, 82), (40, 62), 4.5, 3.6, paw='ball', far=True)]
    else:
        parts += [Lg((60, 84), (52, 34), 4.5, 3.6, paw='ball', far=True),
                  Lg((74, 84), (76, 34), 4.5, 3.6, paw='ball', far=True),
                  H(x=62, y=60, R=21, yaw=25, look=(0, -1))]
    return parts


def pull(k):
    # lying at a ledge (anchor 96,128), reaching down to a friend
    reach = [(56, 126), (58, 126), (64, 124), (70, 124)][k]
    expr = ['normal', 'strain', 'strain', 'happy'][k]
    hx = [70, 71, 75, 72][k]
    return [
        T([(112, 112), (120, 104), (122, 94)], 7),
        Lg((100, 120), (116, 124), far=True),
        B(94, 116, 24, 11, 0),
        Lg((80, 118), reach, 4.5, 3.6, paw='ball', far=True),
        H(x=hx, y=104, R=20, yaw=25, tilt=8, expr=expr, look=(-1, 1)),
        Lg((84, 120), (reach[0] + 4, reach[1]), 4.5, 3.6, paw='ball'),
    ]


POSES = {
    1: quad(0),
    2: quad(1, bob=-1),
    3: quad(-1, bob=-1),
    4: [
        Lg((58, 92), (44, 104), far=True), Lg((86, 92), (104, 104), far=True),
        T([(88, 84), (100, 76), (110, 70), (116, 62)]),
        B(68, 88, 22, 16, -10),
        Lg((54, 94), (36, 108)), Lg((82, 96), (98, 113)),
        H(x=44, y=58, R=22, tilt=-10, expr='surprised'),
    ],
    5: (held('normal', kick=1), (-8, (64, 8))),
    6: (held('normal', kick=0), (8, (64, 8))),
    7: (held('strain', kick=1), (-16, (64, 8))),
    8: (held('strain', kick=0), (16, (64, 8))),
    9: (held('surprised', kick=1), (-26, (64, 8))),
    10: (held('surprised', kick=0), (26, (64, 8))),
    11: sit(),
    12: climb(-1),
    13: climb(0),
    14: climb(1),
    15: sit(yaw=50, tilt=6),
    16: sit(yaw=180),
    17: sit(yaw=-45, tilt=-6),
    18: [
        Lg((58, 114), (56, 124), far=True), Lg((86, 114), (94, 124), far=True),
        T([(94, 108), (106, 104), (114, 108), (116, 116)]),
        B(68, 112, 28, 12, 0),
        Lg((54, 116), (48, 124)), Lg((82, 116), (88, 124)),
        H(x=42, y=97, R=22, sy=0.9, expr='strain'),
    ],
    19: [
        Lg((60, 98), (60, 124), far=True), Lg((86, 98), (92, 124), far=True),
        T([(88, 86), (100, 74), (104, 58), (98, 46)]),
        B(70, 92, 22, 17, -8),
        Lg((56, 100), (52, 124)), Lg((82, 100), (84, 124)),
        H(x=44, y=60, R=22, tilt=-6, expr='happy'),
    ],
    20: [
        Lg((56, 114), (46, 124), far=True), Lg((92, 114), (104, 124), far=True),
        T([(98, 108), (110, 106), (120, 110)], 7.5),
        B(72, 112, 28, 11, 0),
        Lg((52, 116), (26, 124)), Lg((88, 116), (98, 124)),
        H(x=40, y=104, R=21, tilt=8, yaw=30, look=(-1, 0)),
    ],
    21: [
        Lg((96, 118), (120, 123), far=True),
        T([(102, 114), (114, 112), (121, 117)], 7),
        B(74, 116, 30, 10, 0),
        Lg((58, 120), (32, 125), 4.5, 3.6), Lg((92, 120), (114, 125), 4.5, 3.6),
        Lg((52, 120), (24, 124), 4.5, 3.6),
        H(x=40, y=109, R=20, tilt=-12, yaw=20, expr='sleep'),
    ],
    22: [
        Lg((58, 76), (38, 62), paw='ball', far=True), Lg((86, 96), (102, 116), far=True),
        T([(88, 96), (102, 100), (113, 96), (119, 86)]),
        B(68, 88, 24, 14, -32),
        Lg((54, 80), (30, 70), paw='ball'), Lg((82, 100), (96, 122)),
        H(x=42, y=56, R=21, tilt=-18, expr='happy'),
    ],
    23: ceiling(0),
    24: ceiling(1),
    25: ceiling(2),
    26: sit(yaw=5, up=1, look=(0, -1)),
    27: sit(yaw=20, up=1, look=(-0.5, -1), tilt=-4),
    28: sit(yaw=38, up=1, look=(-1, -1), tilt=-8),
    29: sit(yaw=-25, up=1, look=(1, -1), tilt=6),
    30: edge([(36, 108), (44, 111)]),
    31: edge([(55, 126), (73, 126)]),
    32: edge([(44, 122), (74, 126)]),
    33: edge([(55, 126), (62, 122)]),
    34: carry(1),
    35: carry(0),
    36: carry(-1),
    37: carry(0, throw=True),
    38: pull(0),
    39: pull(1),
    40: pull(2),
    41: pull(3),
    42: [
        Lg((58, 116), (56, 124), far=True), Lg((84, 116), (92, 124), far=True),
        T([(92, 110), (104, 106), (112, 110)], 7.5),
        B(68, 113, 27, 11, 0),
        Lg((54, 117), (48, 124)), Lg((80, 117), (86, 124)),
        H(x=44, y=98, R=22, sy=0.88, sx=1.08, expr='strain'),
    ],
    43: [
        T([(74, 104), (88, 98), (94, 84), (90, 72)], 7.5),
        B(64, 92, 16, 25, 0, belly='front'),
        Lg((58, 110), (56, 124)), Lg((70, 110), (72, 124)),
        Lg((56, 84), (46, 60), 4.5, 3.6, paw='ball'), Lg((72, 84), (82, 60), 4.5, 3.6, paw='ball'),
        H(x=64, y=48, R=22, sy=1.06, yaw=5, expr='happy'),
    ],
    44: [
        T([(92, 108), (106, 104), (114, 96)], 7.5),
        B(64, 106, 34, 16, 0, belly='front'),
        Lg((40, 114), (36, 124)), Lg((88, 114), (92, 124)),
        H(x=64, y=74, R=23, sx=1.25, sy=0.95, yaw=0, expr='strain'),
    ],
    45: [
        B(64, 108, 42, 15, 0, belly='front'),
        Lg((30, 116), (26, 124)), Lg((52, 116), (52, 124)), Lg((76, 116), (76, 124)), Lg((98, 116), (102, 124)),
        H(x=88, y=78, R=19, yaw=-30, expr='happy'),
        H(x=40, y=78, R=19, yaw=30, expr='happy'),
    ],
    46: quad(0, expr='happy', tilt=-6),
}


# ---------------------------------------------------------------- extra frames for smooth motion

def zzz(canvas, marks):
    """Little sleeping z's: (x, y, size)."""
    L = Layer()
    for x, y, k in marks:
        L.line([(x - k, y - k), (x + k, y - k), (x - k, y + k), (x + k, y + k)], (255, 255, 255), max(1.2, k * 0.45))
    L.put(canvas, outline=1.0)


def quad_g(feet, bob=0.0, sway=0.0, breath=0.0, expr='normal', tilt=0, yaw=25, body_rot=-4.0,
           head_dy=0.0, tail_flat=False):
    """Standing on four paws; feet: {leg: (dx, lift)} for nf, ff, nb, fb (near/far, front/back)."""
    bx, by = 72, 99 + bob
    fy = 124
    base = {'nf': bx - 17, 'ff': bx - 11, 'nb': bx + 13, 'fb': bx + 19}
    hips = {'nf': (bx - 16, by + 5), 'ff': (bx - 11, by + 3), 'nb': (bx + 14, by + 5), 'fb': (bx + 19, by + 3)}

    def foot(k):
        dx, lift = feet.get(k, (0, 0))
        return (base[k] + dx, fy - lift)
    if tail_flat:
        t = [(bx + 20, by - 3), (bx + 32, by - 8 + sway * 0.4), (bx + 44, by - 10 + sway)]
    else:
        t = [(bx + 20, by - 4), (bx + 32 + sway * 0.3, by - 14), (bx + 36 + sway * 0.7, by - 30),
             (bx + 30 + sway, by - 43 + abs(sway) * 0.3)]
    return [
        Lg(hips['ff'], foot('ff'), far=True),
        Lg(hips['fb'], foot('fb'), far=True),
        T(t),
        B(bx, by - breath * 0.3, 24 + breath * 0.2, 16 + breath * 0.5, body_rot),
        Lg(hips['nf'], foot('nf')),
        Lg(hips['nb'], foot('nb')),
        H(x=bx - 28, y=by - 26 + head_dy - breath * 0.6, R=22, yaw=yaw, tilt=tilt, expr=expr),
    ]


def gait(theta, A, lift):
    """Trot: the diagonal pairs move together, half a cycle apart. Forward is -x."""
    out = {}
    for legs, ph in ((('nf', 'fb'), theta), (('ff', 'nb'), theta + math.pi)):
        dx = A * math.cos(ph)
        up = lift * math.sin(ph) if math.sin(ph) > 0 else 0.0
        for k in legs:
            out[k] = (dx, up)
    return out


def sprawl(breath=0.0, marks=()):
    parts = [
        Lg((96, 118), (120, 123), far=True),
        T([(102, 114), (114, 112), (121, 117)], 7),
        B(74, 116 - breath * 0.4, 30, 10 + breath * 0.7, 0),
        Lg((58, 120), (32, 125), 4.5, 3.6), Lg((92, 120), (114, 125), 4.5, 3.6),
        Lg((52, 120), (24, 124), 4.5, 3.6),
        H(x=40, y=109 - breath * 0.3, R=20, tilt=-12, yaw=20, expr='sleep'),
    ]
    if marks:
        parts.append((zzz, dict(marks=marks)))
    return parts


EXTRA = {}
for i in range(6):
    th = 2 * math.pi * i / 6
    EXTRA['walk%d' % (i + 1)] = quad_g(gait(th, 6.5, 3.5), bob=0.7 * math.cos(2 * th) - 0.4,
                                       sway=3 * math.sin(th), head_dy=-0.5 * math.cos(2 * th))
for i in range(4):
    th = 2 * math.pi * i / 4 + 0.4
    EXTRA['run%d' % (i + 1)] = quad_g(gait(th, 10, 6), bob=-1.6 * abs(math.sin(th)), sway=2 * math.sin(th),
                                      body_rot=-4 + 4 * math.sin(th), tail_flat=True, tilt=-4)
EXTRA['idle1'] = quad_g({}, breath=0.0, sway=0)
EXTRA['idle2'] = quad_g({}, breath=0.9, sway=2.5)
EXTRA['idle3'] = quad_g({}, breath=0.4, sway=-2.5)
EXTRA['idleblink'] = quad_g({}, breath=0.4, expr='sleep')
EXTRA['idlelook'] = quad_g({}, breath=0.4, sway=1.5, yaw=8, tilt=4)
EXTRA['sit2'] = sit(breath=0.9, sway=3)
EXTRA['sit3'] = sit(breath=0.4, sway=-3)
EXTRA['sitblink'] = sit(breath=0.4, expr='sleep')
EXTRA['lookupblink'] = sit(yaw=5, up=1, expr='sleep')
EXTRA['lookup2'] = sit(yaw=5, up=1, look=(0, -1), breath=0.9, sway=3)
EXTRA['nap1'] = sprawl(0.0, [(30, 90, 2.2)])
EXTRA['nap2'] = sprawl(1.0, [(30, 88, 2.2), (24, 80, 3.0)])
EXTRA['nap3'] = sprawl(0.6, [(24, 78, 3.0), (18, 68, 3.8)])
EXTRA['nap4'] = sprawl(0.0, [(18, 66, 3.8)])


# ---------------------------------------------------------------- smooth cycles for the rest

YELLOW = (255, 214, 72)


def stars(canvas, cx, cy, ang):
    """Three little stars circling his head (dizzy)."""
    L = Layer()
    for k in range(3):
        a = ang + k * 2 * math.pi / 3
        x, y = cx + math.cos(a) * 26, cy + math.sin(a) * 7
        r = 3.2 + 0.8 * math.sin(a)
        pts = []
        for i in range(10):
            rr = r if i % 2 == 0 else r * 0.45
            t = -math.pi / 2 + i * math.pi / 5
            pts.append(P(x + math.cos(t) * rr, y + math.sin(t) * rr))
        L.d.polygon(pts, fill=YELLOW)
    L.put(canvas, outline=1.0)


def held_g(expr='normal', legs=(0.0, 0.0), arms=(0.0, 0.0), sway=0.0, yaw=10):
    """Hanging straight down from the scruff (pointer at 64,8). legs/arms: how much each kicks up."""
    l1, l2 = legs
    a1, a2 = arms
    return [
        T([(66, 88), (68 + sway * 0.3, 100), (73 + sway * 0.7, 111), (81 + sway, 119)], 7.5),
        Lg((57, 84), (54 - l1 * 4, 104 - l1 * 8), paw='ball', far=True),
        Lg((71, 84), (74 + l2 * 4, 104 - l2 * 8), paw='ball', far=True),
        B(64, 70, 15, 21, 0, belly='front'),
        Lg((55, 62), (52 - a1 * 5, 80 - a1 * 7), 4, 3.4, paw='ball'),
        Lg((73, 62), (76 + a2 * 5, 80 - a2 * 7), 4, 3.4, paw='ball'),
        H(x=64, y=34, R=21, yaw=yaw, expr=expr),
    ]


def climb_g(th, rest=False):
    """Clinging to a wall on his left (x = 64), front paws up above his head, reaching in turn."""
    s1, s2 = math.sin(th), math.sin(th + math.pi)
    nf = 46 - 9 * s1          # near front paw: reaches up, then pulls down
    ff = 52 - 9 * s2
    nb = 118 - 4 * max(0, s2)
    fb = 121 - 4 * max(0, s1)
    by = 100 + 1.2 * math.cos(2 * th)
    return [
        T([(92, by + 14), (103 + 2 * s1, by + 21), (112 + 3 * s1, by + 14), (114 + 4 * s1, by + 1)], 7.5),
        Lg((84, by - 16), (67, ff), 4.3, 3.5, paw='ball', far=True),
        Lg((88, by + 14), (68, fb), 5, 4, paw='ball', far=True),
        B(86, by, 14, 20, 0),
        Lg((78, by + 12), (67, nb), 5, 4, paw='ball'),
        Lg((80, by - 14), (66, nf), 4.3, 3.5, paw='ball'),
        H(x=89, y=by - 30, R=20, yaw=40, tilt=-14 - 3 * s1, look=(-1, -1), expr='sleep' if rest else 'normal'),
    ]


def ceil_g(th, rest=False):
    """Hanging from the ceiling (y = 48) by his front paws, moving hand over hand to the left."""
    s1 = math.sin(th)
    l = 40 - 10 * s1
    r = 86 - 10 * math.sin(th + math.pi)
    bx = 64 - 2 * s1
    sw = 3 * math.sin(th + 0.8)
    return [
        Lg((bx - 11, 92), (l, 50), 4.5, 3.6, paw='ball', far=True),
        Lg((bx + 11, 92), (r, 50), 4.5, 3.6, paw='ball', far=True),
        T([(bx + 8, 110), (bx + 19 + sw, 115), (bx + 27 + sw * 1.5, 123)], 6.5),
        B(bx, 103, 15, 16, sw * 0.6, belly='front'),
        Lg((bx - 6, 112), (bx - 8 + sw, 124), 4.5, 3.8, paw='ball'),
        Lg((bx + 6, 112), (bx + 8 + sw, 124), 4.5, 3.8, paw='ball'),
        H(x=bx, y=72, R=21, yaw=12, tilt=-2 * s1, look=(0, -1), expr='sleep' if rest else 'normal'),
    ]


def creep_g(th):
    """Sneaking low on his belly; front paws reach in turn."""
    c1, c2 = math.cos(th), math.cos(th + math.pi)
    return [
        Lg((56, 114), (46 + 7 * c2, 124), far=True), Lg((92, 114), (104 - 5 * c1, 124), far=True),
        T([(98, 108), (110, 106 + math.sin(th)), (120, 110 + math.sin(th) * 2)], 7.5),
        B(72 + c1, 112, 28, 11, 0),
        Lg((52, 116), (28 + 7 * c1, 124)), Lg((88, 116), (98 - 5 * c2, 124)),
        H(x=40 + c1, y=104, R=21, tilt=8, yaw=30, look=(-1, 0)),
    ]


def fall_g(k):
    """Falling, paws flailing."""
    w = [0, 1, 0, -1][k % 4]
    return [
        Lg((58, 92), (44 - 3 * w, 104 + 3 * w), far=True), Lg((86, 92), (104 + 3 * w, 104 - 3 * w), far=True),
        T([(88, 84), (100, 76 + 2 * w), (110, 70 - 2 * w), (116, 62 + 2 * w)]),
        B(68, 88, 22, 16, -10),
        Lg((54, 94), (36 + 3 * w, 108 - 3 * w)), Lg((82, 96), (98 - 3 * w, 113 + 3 * w)),
        H(x=44, y=58, R=22, tilt=-10 + 3 * w, expr='surprised'),
    ]


def land_g(k):
    """Landing: squash, recover, a little stretch."""
    sq = [1.0, 0.55, 0.15, -0.15][k]
    by = 99 + 12 * sq
    ry = 16 - 4 * sq
    rx = 24 + 4 * sq
    hy = by - 26 + 4 * sq
    return [
        Lg((61, by + 3), (60 - 3 * sq, 124), far=True), Lg((91, by + 3), (92 + 3 * sq, 124), far=True),
        T([(92, by - 4), (104, by - 12 + 8 * sq), (108 + 4 * sq, by - 26 + 14 * sq), (102 + 10 * sq, by - 39 + 20 * sq)]),
        B(72, by, rx, ry, -4 + 4 * sq),
        Lg((56, by + 5), (54 - 4 * sq, 124)), Lg((86, by + 5), (86 + 4 * sq, 124)),
        H(x=44 - 2 * sq, y=hy, R=22, sy=1 - 0.1 * sq, sx=1 + 0.06 * sq,
          expr='strain' if sq > 0.5 else 'happy' if sq < 0 else 'normal'),
    ]


def dangle_g(th):
    """Sitting on an edge (y = 112), legs swinging in turn."""
    a, b = math.sin(th), math.sin(th + math.pi)
    l1 = (55 - 9 * max(0, a), 126 - 10 * max(0, a))
    l2 = (73 - 9 * max(0, b), 126 - 10 * max(0, b))
    return [
        T([(76, 108), (85 + a, 116), (88 + 2 * a, 126)], 6.5),
        B(64, 96, 17, 17, 0, belly='front'),
        Lg((56, 108), l1, 5, 4, paw='ball'),
        Lg((72, 108), l2, 5, 4, paw='ball'),
        Lg((57, 94), (55, 110), 4.5, 3.8, paw='ball'),
        Lg((71, 94), (73, 110), 4.5, 3.8, paw='ball'),
        H(x=62, y=60, R=23, yaw=12, tilt=3 * a, expr='happy' if a > 0.8 else 'normal'),
    ]


# walking: stride length matched to his speed, so his paws don't slide
for i in range(6):
    th = 2 * math.pi * i / 6
    EXTRA['walk%d' % (i + 1)] = quad_g(gait(th, 9, 4), bob=0.7 * math.cos(2 * th) - 0.4,
                                       sway=3 * math.sin(th), head_dy=-0.5 * math.cos(2 * th))
for i in range(4):
    th = 2 * math.pi * i / 4 + 0.4
    EXTRA['run%d' % (i + 1)] = quad_g(gait(th, 8, 6), bob=-1.6 * abs(math.sin(th)), sway=2 * math.sin(th),
                                      body_rot=-4 + 4 * math.sin(th), tail_flat=True, tilt=-4)
EXTRA['held0'] = held_g()
EXTRA['heldblink'] = held_g(expr='sleep')
EXTRA['heldsway1'] = held_g(sway=3)
EXTRA['heldsway2'] = held_g(sway=-3)
EXTRA['kick1'] = held_g('strain', legs=(1, 0), arms=(0, 1), sway=4)
EXTRA['kick2'] = held_g('strain', legs=(0, 1), arms=(1, 0), sway=-4)
EXTRA['kick3'] = held_g('strain', legs=(1, 1), arms=(0.5, 0.5))
for i in range(6):
    th = 2 * math.pi * i / 6
    EXTRA['climb%d' % (i + 1)] = climb_g(th)
    EXTRA['ceil%d' % (i + 1)] = ceil_g(th)
    EXTRA['dangle%d' % (i + 1)] = dangle_g(th)
EXTRA['wallhold'] = climb_g(0)
EXTRA['wallblink'] = climb_g(0, rest=True)
EXTRA['ceilhold1'] = ceil_g(0)
EXTRA['ceilhold2'] = ceil_g(0.6)
EXTRA['ceilblink'] = ceil_g(0.3, rest=True)
for i in range(4):
    EXTRA['creep%d' % (i + 1)] = creep_g(2 * math.pi * i / 4)
    EXTRA['fall%d' % (i + 1)] = fall_g(i)
    EXTRA['land%d' % (i + 1)] = land_g(i)
# a full, smooth turn of the head (the standard frames jump about)
for i, yaw in enumerate([0, 40, 80, 125, 180, -125, -80, -40]):
    EXTRA['spin%d' % (i + 1)] = sit(yaw=yaw, up=0.4, tilt=yaw * 0.04 if abs(yaw) < 110 else 0)
# dizzy: spiral eyes, wobbling head, stars going round
for i in range(4):
    w = math.sin(2 * math.pi * i / 4)
    EXTRA['dizzy%d' % (i + 1)] = sit(yaw=8, expr='dizzy', tilt=12 * w, hx=2 * w,
                                     extra=[(stars, dict(cx=63, cy=34, ang=2 * math.pi * i / 4))])


# ---------------------------------------------------------------- transitions and new idle moves

def upright(yaw=25, expr='normal', rise=1.0, look=(0, 0), breath=0.0):
    """Standing up on his hind legs to look around (rise 0.5: half way up)."""
    by = 96 + (1 - rise) * 10
    hy = 58 + (1 - rise) * 16
    hx = 63 - (1 - rise) * 12
    return [
        T([(70, 118), (88, 124), (104, 122), (114, 114)], 8),
        B(64 - (1 - rise) * 4, by - breath * 0.4, 15 + (1 - rise) * 4, 22 - (1 - rise) * 4 + breath * 0.5,
          -(1 - rise) * 40, belly='front'),
        Lg((58, 114), (55, 124), 5, 4.2), Lg((71, 114), (75, 124), 5, 4.2),
        Lg((57, by - 12), (55 - (1 - rise) * 6, by + 2 + (1 - rise) * 16), 3.8, 3.3, paw='ball'),
        Lg((70, by - 12), (72 - (1 - rise) * 6, by + 2 + (1 - rise) * 16), 3.8, 3.3, paw='ball'),
        H(x=hx, y=hy - breath * 0.8, R=22, yaw=yaw, expr=expr, look=look),
    ]


def scratch(k):
    """Sitting, scratching his ear with a back paw."""
    parts = sit(yaw=20, tilt=-14, expr='happy')
    # a bent back leg behind his head: thigh out to the knee, then the paw up at his ear
    leg = [Lg((52, 114), (36, 98), 5.2, 4.4, paw=None), Lg((36, 98), (41, 48 + 6 * k), 4.4, 3.8, paw='ball')]
    return parts[:-1] + leg + parts[-1:]


def groom(k):
    """Sitting, washing his face with his front paws."""
    parts = sit(yaw=12, tilt=5 * k, expr='sleep')
    # replace the resting front paws with paws up at his face
    parts = [p for p in parts if not (p[0] is limb and p[1].get('paw') == 'ball')]
    parts += [Lg((58, 98), (51 + 3 * k, 76 - 2 * k), 3.9, 3.4, paw='ball'),
              Lg((70, 98), (68 - 3 * k, 79 + 2 * k), 3.9, 3.4, paw='ball')]
    return parts


def bow(expr='normal'):
    """The play bow / big stretch: front legs out low, bottom up."""
    return [
        Lg((92, 96), (94, 124), far=True), Lg((56, 106), (36, 124), far=True),
        T([(96, 88), (106, 76), (108, 62), (102, 51)]),
        B(74, 100, 26, 14, 16),
        Lg((52, 108), (26, 124)), Lg((88, 98), (88, 124)),
        H(x=38, y=99, R=21, tilt=10, yaw=25, expr=expr),
    ]


def tosit(k):
    """Half way between standing and sitting (k = 1, 2)."""
    if k == 1:
        return [
            Lg((60, 106), (60, 124), far=True), Lg((90, 110), (92, 124), far=True),
            T([(90, 106), (104, 112), (112, 104), (112, 92)]),
            B(70, 104, 22, 17, -18),
            Lg((56, 108), (54, 124)), Lg((84, 114), (80, 124), 5, 4.2),
            H(x=47, y=73, R=22.5, yaw=20),
        ]
    return [
        T([(80, 116), (96, 122), (107, 112), (109, 99)], 8),
        B(66, 104, 18, 18, -12, belly='front'),
        Lg((53, 118), (47, 123), 4.4, 4.0), Lg((79, 118), (83, 123), 4.4, 4.0),
        Lg((58, 106), (56, 122), 3.9, 3.4, paw='ball'), Lg((69, 106), (68, 122), 3.9, 3.4, paw='ball'),
        H(x=57, y=69, R=23, yaw=14),
    ]


EXTRA['tosit1'] = tosit(1)
EXTRA['tosit2'] = tosit(2)
EXTRA['rise'] = upright(rise=0.5)
EXTRA['upright1'] = upright(yaw=30)
EXTRA['upright2'] = upright(yaw=-30, breath=0.8)
EXTRA['upright3'] = upright(yaw=8, look=(0, -1))
EXTRA['uprightblink'] = upright(yaw=8, expr='sleep')
EXTRA['scratch1'] = scratch(0)
EXTRA['scratch2'] = scratch(1)
EXTRA['groom1'] = groom(1)
EXTRA['groom2'] = groom(-1)
EXTRA['bow'] = bow()
EXTRA['bowyawn'] = bow('yawn')
EXTRA['sityawn'] = sit(expr='yawn', tilt=-6, up=0.5)


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else os.path.join(HERE, 'momo2d')
    os.makedirs(out, exist_ok=True)
    for n, pose in POSES.items():
        rot = None
        if isinstance(pose, tuple):
            pose, rot = pose
        frame(pose, rot).save(os.path.join(out, 'shime%d.png' % n), optimize=True)
    for name, pose in EXTRA.items():
        frame(pose).save(os.path.join(out, 'momo_%s.png' % name), optimize=True)
    print('drew %d frames into %s' % (len(POSES) + len(EXTRA), out))


if __name__ == '__main__':
    main()
