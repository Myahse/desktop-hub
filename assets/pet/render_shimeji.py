"""Renders Momo (model/momo_standing.blend) into a Shimeji mascot: the 46 standard frames
(img/shime1.png … shime46.png, 128×128, facing left) that Shimeji's actions.xml expects,
each anchored the way the standard actions place it (feet, wall, ceiling, seat).

  blender -b --python render_shimeji.py -- <model dir> <mascot dir> [frame numbers…]

The pose helpers (base, arm_to, hand, apply…) come from render_standing.py.
"""
import bpy, sys, os, math
from mathutils import Vector

argv = sys.argv[sys.argv.index('--') + 1:]
SRC, MASCOT = argv[0], argv[1]
ONLY = {int(a) for a in argv[2:]}
IMG = os.path.join(MASCOT, 'img')
TMP = os.path.join(MASCOT, '_render')
os.makedirs(IMG, exist_ok=True)
os.makedirs(TMP, exist_ok=True)

# Borrow the rig helpers (everything before the move list), then undo what doesn't fit here.
here = os.path.dirname(os.path.abspath(__file__))
src = open(os.path.join(here, 'render_standing.py'), encoding='utf-8').read()
g = {'__name__': 'render_standing_helpers', '__file__': os.path.join(here, 'render_standing.py')}
sys.argv = [sys.argv[0], '--', SRC, TMP]
exec(compile(src[:src.index('# —— The moves ——')], 'render_standing.py', 'exec'), g)
for k in ('base', 'arm_to', 'hand', 'apply', 'eyes', 'mouth', 'tail', 'happy', 'raise_arm', 'X', 'Y', 'Z', 'rig', 'sc', 'clamp', 'ease'):
    globals()[k] = g[k]
for ob in bpy.data.objects:  # real 3D eyes in these frames
    if ob.name.split('.')[0] in ('Iris', 'Pupil', 'Shine'):
        ob.hide_render = False

# 128 px frames rendered at 256 and shrunk: 30.5 px per unit, feet at the bottom edge.
SIZE = 256
sc.render.resolution_x = sc.render.resolution_y = SIZE
cam = sc.camera
cam.data.ortho_scale = 5.0
cam.location = (0, -15, 2.5)
PX = 128 / 5.0
TOP = 5.0

sin, cos, pi = math.sin, math.cos, math.pi


# —— On all fours (same as the live version) ——
def quad(p, pitch=1.0, fl=(0.0, 0.0), fr=(0.0, 0.0), head_up=0.0):
    body = p.get('body', {})
    s = body.get('scale', (1, 1, 1))
    p['body'] = dict(rot=[(X, pitch * 1.15)] + list(body.get('rot', [])), scale=(s[0] * 1.05, s[1] * 1.32, s[2] * 1.05))
    loc = p.get('root', {}).get('loc', (0, 0, 0))
    p['root'] = dict(p.get('root', {}), loc=(0, 0.05, 0.04 + loc[2]))
    p['head'] = dict(rot=[(X, -pitch - head_up)] + list(p.get('head', {}).get('rot', [])))
    for side, (reach, lift) in ((-1, fl), (1, fr)):
        d = (side * 0.12, -0.32 - reach * 0.38, -0.94 + lift * 0.55)
        arm_to(p, side, 1.0, d, (side * 0.05, -0.55 - reach * 0.2, -0.75 + lift * 0.6), palm=(0, 0, -1))
    hand(p, 'L', 'rest', 0)
    hand(p, 'R', 'rest', 0)
    for i in range(4):
        n = 'tail.%d' % (i + 1)
        p[n] = dict(rot=[(X, 0.08 + i * 0.03)] + list(p.get(n, {}).get('rot', [])))


def stand():
    p = base(0.6)
    quad(p, 1.0, (0.05, 0), (-0.05, 0), 0.05)
    return p


def walk(ph):
    p = base(0.3)
    a, b = sin(ph), sin(ph + pi)
    quad(p, 1.0, (a * 0.9, max(0, cos(ph)) * 0.55), (b * 0.9, max(0, cos(ph + pi)) * 0.55), 0.04)
    p['leg.L'] = dict(rot=[(X, b * 0.5)])
    p['leg.R'] = dict(rot=[(X, a * 0.5)])
    p['root'] = dict(loc=(0, 0.05, 0.04 + abs(sin(ph * 2)) * 0.035))
    tail(p, ph / (2 * pi), 1.2, 2.6)
    return p


def fall():
    p = base(0.2)
    quad(p, 0.9, (0.4, 0.3), (0.4, 0.1), 0.2)
    p['leg.L'] = dict(rot=[(X, -0.35), (Y, -0.2)])
    p['leg.R'] = dict(rot=[(X, -0.35), (Y, 0.2)])
    for i in range(4):
        p['tail.%d' % (i + 1)] = dict(rot=[(X, -0.35 - i * 0.05)])
    eyes(p, 1.15)
    mouth(p, 1.3)
    return p


def held(kick=0.0):
    p = base(0.2)
    for s in (-1, 1):
        arm_to(p, s, 1.0, (s * 0.35, -0.2, -0.92), (s * 0.2, -0.3, -0.95))
    p['leg.L'] = dict(rot=[(X, -0.25 + kick * 0.6), (Y, -0.1)])
    p['leg.R'] = dict(rot=[(X, -0.15 - kick * 0.6), (Y, 0.1)])
    for i in range(4):
        p['tail.%d' % (i + 1)] = dict(rot=[(X, 0.7 + i * 0.1)])
    eyes(p, 1.1)
    mouth(p, 1.1 + abs(kick) * 0.3)
    return p


def sit(head=None):
    p = base(0.4)
    p['root'] = dict(loc=(0, 0, -0.1))
    p['leg.L'] = dict(rot=[(X, -0.9)])
    p['leg.R'] = dict(rot=[(X, -0.9)])
    for s in (-1, 1):
        arm_to(p, s, 1.0, (s * 0.15, -0.45, -0.9), (s * 0.05, -0.6, -0.7), palm=(0, 0, -1))
    hand(p, 'L', 'rest', 0)
    hand(p, 'R', 'rest', 0)
    if head:
        p['head'] = dict(rot=head)
    return p


def climb(phase):
    # facing the wall (on the left), paw over paw
    s1 = phase
    p = base(0.2)
    p['body'] = dict(rot=[(X, 0.15)])
    p['head'] = dict(rot=[(X, -0.25)])
    arm_to(p, -1, 1.0, (-0.3, -0.6, 0.75 + 0.35 * s1), (-0.15, -0.7, 0.7))
    arm_to(p, 1, 1.0, (0.3, -0.6, 0.75 - 0.35 * s1), (0.15, -0.7, 0.7))
    p['leg.L'] = dict(rot=[(X, -0.35 - 0.3 * s1)])
    p['leg.R'] = dict(rot=[(X, -0.35 + 0.3 * s1)])
    for i in range(4):
        p['tail.%d' % (i + 1)] = dict(rot=[(X, 0.25 + i * 0.08)])
    hand(p, 'L', 'claw', 0.6)
    hand(p, 'R', 'claw', 0.6)
    mouth(p, 0.7)
    return p


def hang(reach):
    p = base(0.2)
    for s in (-1, 1):
        r = s * reach
        arm_to(p, s, 1.0, (s * (0.75 + r * 0.1), -0.25, 0.7 - max(0.0, -r) * 0.2), (s * 0.45, -0.2, 1))
    p['leg.L'] = dict(rot=[(X, -0.15 + reach * 0.2), (Y, -0.1)])
    p['leg.R'] = dict(rot=[(X, -0.15 - reach * 0.2), (Y, 0.1)])
    for i in range(4):
        p['tail.%d' % (i + 1)] = dict(rot=[(X, 0.55 + i * 0.12)])
    hand(p, 'L', 'claw', 0.7)
    hand(p, 'R', 'claw', 0.7)
    p['head'] = dict(rot=[(X, -0.12)])
    mouth(p, 1.0)
    return p


def bounce(k):
    p = stand()
    p['root'] = dict(p['root'], scale=(1 + 0.18 * k, 1 - 0.24 * k, 1 + 0.18 * k))
    happy(p, 0.5) if k > 0 else None
    return p


def creep(ph):
    p = base(0.2)
    a = sin(ph)
    quad(p, 1.3, (a * 0.7, max(0, cos(ph)) * 0.25), (-a * 0.7, max(0, -cos(ph)) * 0.25), 0.3)
    p['root'] = dict(loc=(0, 0.05, -0.16))
    p['leg.L'] = dict(rot=[(X, -0.4 - a * 0.35)])
    p['leg.R'] = dict(rot=[(X, -0.4 + a * 0.35)])
    eyes(p, 0.85)
    return p


def sprawl():
    p = base(0.2)
    p['root'] = dict(loc=(0, 0, -0.34))
    p['body'] = dict(rot=[(X, 1.42)])
    p['head'] = dict(rot=[(X, -1.12), (Y, 0.1)])
    for s in (-1, 1):
        arm_to(p, s, 1.0, (s * 0.15, -0.98, -0.12), (s * 0.1, -1, 0.05), palm=(0, 0, -1))
    p['leg.L'] = dict(rot=[(X, -1.35), (Y, -0.25)])
    p['leg.R'] = dict(rot=[(X, -1.35), (Y, 0.25)])
    for i in range(4):
        p['tail.%d' % (i + 1)] = dict(rot=[(Z, 0.2 + i * 0.08), (X, 0.3)])
    eyes(p, 0.75)
    mouth(p, 0.6)
    return p


def jump():
    p = base(0.2)
    quad(p, 0.55, (1.0, 0.9), (1.0, 0.9), 0.4)
    p['leg.L'] = dict(rot=[(X, 0.95)])
    p['leg.R'] = dict(rot=[(X, 0.85)])
    eyes(p, 1.1)
    mouth(p, 1.2)
    return p


def dangle(sw):
    p = base(0.4)
    p['leg.L'] = dict(rot=[(X, -1.2 + sw * 0.35)])
    p['leg.R'] = dict(rot=[(X, -1.2 - sw * 0.35)])
    for s in (-1, 1):
        arm_to(p, s, 1.0, (s * 0.75, -0.2, -0.65), (s * 0.5, -0.4, -0.8), palm=(0, 0, -1))
    for i in range(4):
        p['tail.%d' % (i + 1)] = dict(rot=[(X, 0.5 + i * 0.1)])
    mouth(p, 0.95)
    return p


def legs_up():
    p = dangle(0)
    p['leg.L'] = dict(rot=[(X, -1.6)])
    p['leg.R'] = dict(rot=[(X, -1.6)])
    happy(p, 0.6)
    return p


def carry(ph):
    # walking upright with a window held up over its head
    p = base(0.2)
    s = sin(ph)
    for side in (-1, 1):
        arm_to(p, side, 1.0, (side * 0.3, -0.15, 1.0), (side * 0.15, -0.1, 1), palm=(0, 0, 1))
    p['leg.L'] = dict(rot=[(X, -s * 0.5)])
    p['leg.R'] = dict(rot=[(X, s * 0.5)])
    p['root'] = dict(loc=(0, 0, abs(s) * 0.05))
    mouth(p, 1.15)
    return p


def throw():
    p = base(0.2)
    for side in (-1, 1):
        arm_to(p, side, 1.0, (side * 0.3, -0.85, 0.5), (side * 0.15, -0.9, 0.3), palm=(0, -1, 0))
    p['body'] = dict(rot=[(X, 0.25)])
    happy(p, 0.4)
    mouth(p, 1.4)
    return p


def reach_down(k):
    # lying at an edge, reaching down to pull a friend up
    p = sprawl()
    for s in (-1, 1):
        arm_to(p, s, 1.0, (s * 0.15, -0.6 + 0.3 * k, -0.8 + 0.5 * k), (s * 0.1, -0.5, -0.8 + 0.6 * k), palm=(0, 0, -1))
    eyes(p, 1.0)
    mouth(p, 0.9 + 0.4 * k)
    return p


def divide(k):
    p = stand()
    if k == 0:
        p['root'] = dict(p['root'], scale=(1.15, 0.8, 1.15))
    elif k == 1:
        p['root'] = dict(p['root'], scale=(0.85, 1.2, 0.85))
    elif k in (2, 3):
        p['root'] = dict(p['root'], scale=(1.25 + 0.1 * k, 0.9, 1.0))
    happy(p, 0.5)
    return p


# Each frame: (pose, facing yaw, how it is anchored, swing about the grab point)
# yaw −90° faces left in profile; −55° is three-quarter left.
H = -0.55 * pi / 2 - 0.3  # three-quarter left
F = {
    1: (stand, -1.0, 'floor'),
    2: (lambda: walk(pi / 2), -1.35, 'floor'),
    3: (lambda: walk(3 * pi / 2), -1.35, 'floor'),
    4: (fall, -0.8, 'floor'),
    5: (lambda: held(0.6), -0.35, 'grab', 0.15),
    6: (lambda: held(-0.6), -0.35, 'grab', -0.15),
    7: (lambda: held(0.2), -0.35, 'grab', 0.35),
    8: (lambda: held(-0.2), -0.35, 'grab', -0.35),
    9: (lambda: held(0.3), -0.35, 'grab', 0.6),
    10: (lambda: held(-0.3), -0.35, 'grab', -0.6),
    11: (sit, -0.5, 'floor'),
    12: (lambda: climb(1.0), -1.25, 'wall'),
    13: (lambda: climb(0.0), -1.25, 'wall'),
    14: (lambda: climb(-1.0), -1.25, 'wall'),
    15: (lambda: sit([(Z, 0.75)]), -0.5, 'floor'),
    16: (lambda: sit([(Z, 1.35)]), -0.5, 'floor'),
    17: (lambda: sit([(Z, -0.75)]), -0.5, 'floor'),
    18: (lambda: bounce(1.0), -1.0, 'floor'),
    19: (lambda: bounce(-0.5), -1.0, 'floor'),
    20: (lambda: creep(pi / 2), -1.35, 'floor'),
    21: (sprawl, -1.0, 'floor'),
    22: (jump, -1.2, 'floor'),
    23: (lambda: hang(0.0), -0.35, 'ceiling'),
    24: (lambda: hang(1.0), -0.35, 'ceiling'),
    25: (lambda: hang(-1.0), -0.35, 'ceiling'),
    26: (lambda: sit([(X, -0.35)]), -0.5, 'floor'),
    27: (lambda: sit([(X, -0.3), (Z, 0.45)]), -0.5, 'floor'),
    28: (lambda: sit([(X, -0.3), (Z, 0.95)]), -0.5, 'floor'),
    29: (lambda: sit([(X, -0.3), (Z, -0.5)]), -0.5, 'floor'),
    30: (legs_up, -0.4, 'seat'),
    31: (lambda: dangle(0.0), -0.4, 'seat'),
    32: (lambda: dangle(1.0), -0.4, 'seat'),
    33: (lambda: dangle(-1.0), -0.4, 'seat'),
    34: (lambda: carry(0.0), -1.2, 'floor'),
    35: (lambda: carry(pi / 2), -1.2, 'floor'),
    36: (lambda: carry(-pi / 2), -1.2, 'floor'),
    37: (throw, -1.2, 'floor'),
    38: (lambda: reach_down(0.0), -1.3, 'edge'),
    39: (lambda: reach_down(0.4), -1.3, 'edge'),
    40: (lambda: reach_down(0.8), -1.3, 'edge'),
    41: (lambda: reach_down(1.0), -1.3, 'edge'),
    42: (lambda: divide(0), -0.8, 'floor'),
    43: (lambda: divide(1), -0.8, 'floor'),
    44: (lambda: divide(2), -0.8, 'floor'),
    45: (lambda: divide(3), -0.4, 'floor'),
    46: (lambda: divide(4), -0.8, 'floor'),
}


def bone_tail(name):
    pb = rig.pose.bones[name]
    return rig.matrix_world @ pb.tail


def bone_head(name):
    pb = rig.pose.bones[name]
    return rig.matrix_world @ pb.head


def head_top_point():
    pb = rig.pose.bones['head']
    return rig.matrix_world @ pb.matrix @ Vector((0, 2.05, 0))


def head_top():
    return head_top_point().z


def place(kind, yaw, swing):
    """Turns Momo to `yaw` and moves it so the frame's anchor lands where Shimeji expects."""
    rig.rotation_mode = 'XYZ'
    rig.rotation_euler = (0, 0, yaw)
    rig.location = (0, 0, 0)
    bpy.context.view_layer.update()
    if kind in ('floor', 'edge'):
        # centre the footprint under the anchor (feet stay on the bottom edge)
        feet = [bone_tail(n) for n in ('leg.L', 'leg.R', 'hand.L', 'hand.R')]
        lowest = [f for f in feet if f.z < 0.35] or feet[:2]
        cx = sum(f.x for f in lowest) / len(lowest)
        rig.location = (-cx + (0.6 if kind == 'edge' else 0.0), 0, 0)
    elif kind == 'wall':
        # paws on the wall line (the middle of the frame); body to the right
        paws = [bone_tail('hand.L'), bone_tail('hand.R')]
        rig.location = (-min(p.x for p in paws) - 0.05, 0, 0)
    elif kind == 'ceiling':
        # raised paws on the ceiling line, 48 px from the top
        line = TOP - 48 / PX
        paws = [bone_tail('hand.L'), bone_tail('hand.R')]
        rig.location = (0, 0, line - max(p.z for p in paws) + 0.05)
    elif kind == 'seat':
        # sitting on an edge 16 px up from the bottom
        line = 16 / PX
        hip = bone_head('body')
        rig.location = (0, 0, line - hip.z + 0.1)
    elif kind == 'grab':
        # held by the scruff, 120 px above the anchor (where Shimeji puts the pointer)
        grab = Vector((0, 0, 120 / PX))
        rig.rotation_euler = (0, swing, yaw)
        bpy.context.view_layer.update()
        top = head_top_point()
        rig.location = (grab.x - top.x, 0, grab.z - top.z)
    bpy.context.view_layer.update()


# —— Render every frame at 256 px; shrink_frames.py makes the 128 px images ——
sc.render.film_transparent = True
sc.render.image_settings.file_format = 'PNG'
sc.render.image_settings.color_mode = 'RGBA'
for n, spec in F.items():
    if ONLY and n not in ONLY:
        continue
    pose_fn, yaw, kind = spec[0], spec[1], spec[2]
    swing = spec[3] if len(spec) > 3 else 0.0
    rig.rotation_euler = (0, 0, 0)
    rig.location = (0, 0, 0)
    bpy.context.view_layer.update()
    apply(pose_fn())
    bpy.context.view_layer.update()
    place(kind, yaw, swing)
    sc.render.filepath = os.path.join(TMP, 'shime%d.png' % n)
    bpy.ops.render.render(write_still=True)
    print('frame', n, kind)
print('rendered')
