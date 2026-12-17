"""Animates the standing Momo (momo_standing.blend from build_momo.py) and renders every
move into transparent sprite strips for the desktop pet.

  blender -b --python render_standing.py -- <model dir> <output dir> [names…]
"""
import bpy, sys, os, math, json
from mathutils import Quaternion, Vector

argv = sys.argv[sys.argv.index('--') + 1:]
SRC, OUT = argv[0], argv[1]
ONLY = set(argv[2:])
os.makedirs(OUT, exist_ok=True)
FPS = 12
SIZE = int(os.environ.get("PET_SIZE", "256"))

bpy.ops.wm.open_mainfile(filepath=os.path.join(SRC, 'momo_standing.blend'))
sc = bpy.context.scene
rig = bpy.data.objects['PetRig']
sc.render.resolution_x = sc.render.resolution_y = SIZE
sc.render.film_transparent = True
sc.render.image_settings.file_format = 'PNG'
sc.render.image_settings.color_mode = 'RGBA'
BONES = [b.name for b in rig.data.bones]

# The irises, pupils and highlights are drawn live by the pet (they follow the pointer,
# dilate, and the lids blink), so the frames show plain white eyes; each frame records
# where the eyes are instead.
for ob in bpy.data.objects:
    if ob.name.split('.')[0] in ('Iris', 'Pupil', 'Shine'):
        ob.hide_render = True
from bpy_extras.object_utils import world_to_camera_view
EYES = [bpy.data.objects['Eye.L'], bpy.data.objects['Eye.R']]


def eye_spots():
    """Each eye's white, as an ellipse in the frame: (cx, cy, rx, ry, visible), all 0..1."""
    cam = sc.camera
    out = []
    for ob in EYES:
        mw = ob.matrix_world
        pts = [world_to_camera_view(sc, cam, mw @ Vector(c)) for c in ob.bound_box]
        xs = [p.x for p in pts]
        ys = [1 - p.y for p in pts]
        c = world_to_camera_view(sc, cam, mw.translation)
        fwd = (mw.to_3x3() @ Vector((0, -1, 0))).normalized()
        visible = 1 if fwd.y < -0.2 else 0
        if visible:
            dg = bpy.context.evaluated_depsgraph_get()
            hit, _, _, _, what, _ = sc.ray_cast(dg, Vector((mw.translation.x, -40, mw.translation.z)), Vector((0, 1, 0)))
            if hit and what.name.split('.')[0] not in ('Eye', 'Lid', 'Iris', 'Pupil', 'Shine'):
                visible = 0
        out.append([round(c.x, 4), round(1 - c.y, 4), round((max(xs) - min(xs)) / 2 * 0.86, 4), round((max(ys) - min(ys)) / 2 * 0.86, 4), visible])
    return out


def mixv(a, b, k):
    return tuple(x + (y - x) * k for x, y in zip(a, b))


def clamp(x, a=0.0, b=1.0):
    return max(a, min(b, x))


def ease(p):
    p = clamp(p)
    return p * p * (3 - 2 * p)


def env(t, d, a=0.2, b=0.25):
    return ease(t / a) * ease((d - t) / b)


# —— Pose helpers (world axes: X screen-right, -Y toward the camera, Z up) ——
# Side s: -1 is the screen-left limb, +1 the screen-right one.
X, Y, Z = (1, 0, 0), (0, 1, 0), (0, 0, 1)


def raise_arm(s, a):
    """Lifts an arm sideways and up by angle a."""
    return (Y, -s * a)


REST_ARM = (0.65, -0.18, -0.56)


def arm_to(p, s, e, arm_dir, hand_dir=None, palm=(0, -1, 0), shift=(0, 0, 0)):
    """Moves a whole arm (s: -1 screen-left, +1 screen-right) from rest toward arm_dir,
    the paw bending at the wrist toward hand_dir; e blends 0..1. The head is huge, so
    arms that should be up go out and forward instead of straight up, where they'd vanish."""
    side = 'L' if s < 0 else 'R'
    rest = (s * REST_ARM[0], REST_ARM[1], REST_ARM[2])
    # shift: a cartoon cheat, sliding the shoulder (hidden under the head) to reach the face
    p['arm.' + side] = dict(aim=mixv(rest, arm_dir, e), palm=palm, loc=tuple(v * e for v in shift))
    if hand_dir is not None:
        p['hand.' + side] = dict(aim=mixv(rest, hand_dir, e), palm=palm)


def apply(pose):
    for name in BONES:
        pb = rig.pose.bones[name]
        spec = pose.get(name, {})
        R = pb.bone.matrix_local.to_quaternion()
        q = Quaternion()
        for axis, ang in spec.get('rot', []):
            q = Quaternion(axis, ang) @ q
        pb.rotation_mode = 'QUATERNION'
        lq = Quaternion()
        for axis, ang in spec.get('lrot', []):
            lq = lq @ Quaternion(axis, ang)  # in the bone's own axes (fingers)
        pb.rotation_quaternion = R.inverted() @ q @ R @ lq
        loc = Vector(spec.get('loc', (0, 0, 0)))
        pb.location = R.inverted() @ loc
        pb.scale = spec.get('scale', (1, 1, 1))
    # Aimed bones, parents first: point the bone along a direction, palm toward a side.
    for name in BONES:
        spec = pose.get(name, {})
        if 'aim' not in spec:
            continue
        bpy.context.view_layer.update()
        pb = rig.pose.bones[name]
        rest = pb.bone.matrix_local.to_3x3()
        d0 = rest.col[1].normalized()
        z0 = rest.col[2].normalized()
        d1 = Vector(spec['aim']).normalized()
        q = d0.rotation_difference(d1)
        want = Vector(spec.get('palm', (0, -1, 0)))
        want = (want - d1 * d1.dot(want)).normalized()
        z1 = (q @ z0)
        z1 = (z1 - d1 * d1.dot(z1)).normalized()
        ang = z1.angle(want, 0.0)
        if z1.cross(want).dot(d1) < 0:
            ang = -ang
        q = Quaternion(d1, ang + spec.get('twist', 0.0)) @ q
        m = (q.to_matrix() @ rest).to_4x4()
        m.translation = pb.matrix.translation
        sx = Vector(pb.scale)
        pb.matrix = m
        pb.scale = sx


# —— Hands: three fingers and a thumb per paw. Local X curls a finger into the palm,
# local Z spreads it sideways in the palm's plane, local Y scale stretches it. ——
HANDS = {
    #          finger 1 (outer)     finger 2           finger 3 (inner)    thumb
    'rest':  [(0.45, 0.0, 1.0), (0.4, 0.0, 1.0), (0.5, 0.0, 1.0), (0.35, 0.0, 1.0)],
    'open':  [(0.05, -0.35, 1.05), (0.0, 0.0, 1.08), (0.05, 0.35, 1.05), (0.0, -0.3, 1.0)],
    'fist':  [(1.7, 0.0, 0.85), (1.75, 0.0, 0.85), (1.7, 0.0, 0.85), (1.2, 0.2, 0.9)],
    'peace': [(1.9, 0.1, 0.7), (-0.05, -0.42, 1.55), (-0.05, 0.38, 1.55), (1.25, 0.7, 0.8)],
    'point': [(1.7, 0.0, 0.85), (0.0, 0.0, 1.7), (1.7, 0.0, 0.85), (1.2, 0.3, 0.9)],
    'claw':  [(0.9, -0.25, 1.05), (0.95, 0.0, 1.08), (0.9, 0.25, 1.05), (0.7, 0.0, 1.0)],
}
FINGER_BONES = ['finger.{0}.1', 'finger.{0}.2', 'finger.{0}.3', 'thumb.{0}']


def hand(p, side, shape, k=1.0, wiggle=0.0, t=0.0):
    """Shapes one paw: side 'L' or 'R'; k blends from rest (0) to the shape (1)."""
    for i, (fmt, a, b) in enumerate(zip(FINGER_BONES, HANDS['rest'], HANDS[shape])):
        curl = a[0] + (b[0] - a[0]) * k + math.sin(t * 14 + i * 1.3) * wiggle
        spread = -(a[1] + (b[1] - a[1]) * k)  # table is written fingers-outward positive
        length = a[2] + (b[2] - a[2]) * k
        p[fmt.format(side)] = dict(lrot=[((1, 0, 0), curl), ((0, 0, 1), spread)], scale=(1, length, 1))


def blink_k(t, at=(0.7, 2.0)):
    k = 1.0
    for a in at:
        d = abs(t - a)
        if d < 0.11:
            k = min(k, d / 0.11)
    return max(0.06, k)


def eyes(p, k):
    """k: 1 open … 0.06 shut (eye bones run vertically: local Y squashes them)."""
    p['eye.L'] = dict(scale=(1, k, 1))
    p['eye.R'] = dict(scale=(1, k, 1))


def mouth(p, open_):
    p['mouth'] = dict(scale=(1 + 0.15 * (open_ - 1), open_, 1))


def tail(p, t, amp=1.0, speed=1.0):
    for i in range(4):
        p['tail.%d' % (i + 1)] = dict(rot=[(Z, math.sin(2 * math.pi * t * speed / 2.4 - i * 0.6) * 0.12 * amp), (X, -0.04 * i * amp)])


def base(t, blink=False):
    w = 2 * math.pi * t / 2.4
    p = {}
    p['body'] = dict(scale=(1, 1 + 0.012 * math.sin(w), 1))
    p['head'] = dict(rot=[(Y, math.sin(w) * 0.035), (X, math.sin(w + 1) * 0.02)])
    p['arm.L'] = dict(rot=[raise_arm(-1, 0.12 + math.sin(w) * 0.03)])
    p['arm.R'] = dict(rot=[raise_arm(1, 0.12 + math.sin(w) * 0.03)])
    p['ear.L'] = dict(rot=[(Y, math.sin(w * 2) * 0.03)])
    p['ear.R'] = dict(rot=[(Y, -math.sin(w * 2) * 0.03)])
    eyes(p, blink_k(t) if blink else 1.0)
    mouth(p, 0.9)
    tail(p, t)
    # fingers never sit perfectly still
    hand(p, 'L', 'open', 0.15 + 0.1 * math.sin(w * 1.3), t=t)
    hand(p, 'R', 'open', 0.15 + 0.1 * math.sin(w * 1.3 + 1), t=t)
    return p


def happy(p, squint=0.45):
    eyes(p, squint)
    mouth(p, 1.25)


# —— The moves ——

def idle(t):
    return base(t)


def look(t):
    p = base(t)
    p['head'] = dict(rot=[(Z, 0.45), (Y, -0.08), (X, math.sin(2 * math.pi * t / 2.4) * 0.02)])
    return p


def lookup(t):
    p = base(t)
    p['head'] = dict(rot=[(X, -0.32), (Y, 0.05 * math.sin(2 * math.pi * t / 2.4))])
    mouth(p, 1.05)
    return p


def walk(t):
    ph = 2 * math.pi * t / 0.75
    s = math.sin(ph)
    p = base(t, blink=False)
    p['root'] = dict(loc=(0, 0, abs(math.sin(ph)) * 0.07))
    p['body'] = dict(rot=[(Y, s * 0.05)])
    p['head'] = dict(rot=[(Y, -s * 0.04)])
    p['leg.L'] = dict(rot=[(X, -s * 0.55)])
    p['leg.R'] = dict(rot=[(X, s * 0.55)])
    p['arm.L'] = dict(rot=[raise_arm(-1, 0.18), (X, s * 0.5)])
    p['arm.R'] = dict(rot=[raise_arm(1, 0.18), (X, -s * 0.5)])
    tail(p, t, 1.3, 3.2)
    return p


def sleep(t):
    w = 2 * math.pi * t / 2.4
    p = base(t, blink=False)
    p['body'] = dict(scale=(1, 1 + 0.03 * math.sin(w), 1), rot=[(X, 0.08)])
    p['head'] = dict(rot=[(X, 0.3 + 0.03 * math.sin(w)), (Y, 0.22)])
    p['ear.L'] = dict(rot=[(Y, -0.25)])
    p['ear.R'] = dict(rot=[(Y, 0.25)])
    eyes(p, 0.06)
    mouth(p, 0.35)
    tail(p, t, 0.4)
    return p


def dance(t):
    w = 2 * math.pi * t / 1.2
    p = base(t, blink=False)
    happy(p)
    p['root'] = dict(loc=(0, 0, abs(math.sin(w)) * 0.08), rot=[(Y, math.sin(w) * 0.14)])
    p['head'] = dict(rot=[(Y, -math.sin(w) * 0.12), (X, abs(math.sin(w)) * 0.06)])
    for s in (-1, 1):
        k = math.sin(w * 2) * s
        arm_to(p, s, 1.0, (s * 0.82, -0.35, 0.25 + 0.3 * k), (s * (0.3 + 0.2 * k), -0.3, 1))
    p['leg.L'] = dict(rot=[(Y, math.sin(w) * 0.12)])
    p['leg.R'] = dict(rot=[(Y, math.sin(w) * 0.12)])
    tail(p, t, 2.0, 2.0)
    hand(p, 'L', 'open', 0.8 + 0.2 * math.sin(w * 2), t=t)
    hand(p, 'R', 'open', 0.8 - 0.2 * math.sin(w * 2), t=t)
    return p


def laugh(t):
    p = base(t, blink=False)
    eyes(p, 0.3)
    mouth(p, 1.4 + 0.25 * math.sin(t * 26))
    p['body'] = dict(rot=[(Y, math.sin(t * 22) * 0.04)])
    p['head'] = dict(rot=[(X, -0.15), (Y, math.sin(t * 22) * 0.05)])
    p['arm.L'] = dict(rot=[raise_arm(-1, 0.3), (X, -0.6)])
    p['arm.R'] = dict(rot=[raise_arm(1, 0.3), (X, -0.6)])
    hand(p, 'L', 'fist', 0.6)
    hand(p, 'R', 'fist', 0.6)
    return p


def wave(t):
    d = 2.0
    p = base(t)
    e = env(t, d, 0.3, 0.3)
    sw = math.sin(t * 11)
    # the forearm sways and the wrist lags behind it: a floppy, friendly wave
    arm_to(p, 1, e, (0.86, -0.38, 0.32 + 0.06 * sw), (0.25 + 0.45 * math.sin(t * 11 - 0.9), -0.3, 1))
    hand(p, 'R', 'open', e, wiggle=0.12 * e, t=t)
    p['head'] = dict(rot=[(Y, -0.12 * e)])
    mouth(p, 0.9 + 0.35 * e)
    return p


def peace(t):
    """The pose from the reference: peace sign by the face, other arm out, big smile."""
    d = 2.2
    p = base(t)
    e = env(t, d, 0.3, 0.35)
    p['arm.L'] = dict(aim=mixv((-0.65, -0.18, -0.56), (-0.62, -0.62, 0.05), e), palm=(0, -1, 0))
    p['hand.L'] = dict(aim=mixv((-0.65, -0.18, -0.56), (-0.18, -0.12, 1.0), e), palm=(0, -1, 0))
    p['arm.R'] = dict(aim=mixv((0.65, -0.18, -0.56), (0.88, -0.3, 0.3 + math.sin(t * 6) * 0.06), e), palm=(0, -1, 0))
    p['hand.R'] = dict(aim=mixv((0.65, -0.18, -0.56), (0.8, -0.3, 0.5), e), palm=(0, -1, 0))
    p['head'] = dict(rot=[(Y, 0.12 * e)])
    p['root'] = dict(rot=[(Y, -0.05 * e)])
    hand(p, 'L', 'peace', e)
    hand(p, 'R', 'open', e)
    mouth(p, 0.9 + 0.5 * e)
    return p


def paws(t):
    """Lifts both paws in front of its face and studies them, wiggling its fingers."""
    d = 2.8
    e = env(t, d, 0.45, 0.45)
    p = base(t)
    for s, side in ((-1, 'L'), (1, 'R')):
        arm_to(p, s, e, (s * 0.3, -0.95, 0.1), (s * 0.05, -0.5, 0.9), palm=(0, 1, 0), shift=(0, -0.3, 0.05))
        # one paw then the other: each finger in turn
        hand(p, side, 'open', e, wiggle=0.45 * e, t=t + (0.8 if s > 0 else 0))
    look = math.sin(2 * math.pi * t / d * 2) * 0.22
    p['head'] = dict(rot=[(X, 0.2 * e), (Z, look * e)])
    mouth(p, 0.7 + 0.3 * e)
    tail(p, t, 1.4)
    return p


def peekaboo(t):
    """Hides its eyes behind its paws… then peeks out with a big grin."""
    d = 2.6
    cover = ease(t / 0.35) * (1 - ease((t - 1.35) / 0.25))
    grin = ease((t - 1.4) / 0.25) * ease((d - t) / 0.5)
    p = base(t, blink=False)
    for s, side in ((-1, 'L'), (1, 'R')):
        out = 0.55 * grin
        arm_to(p, s, max(cover, grin), (s * (0.05 + out), -0.95, 0.3), (s * (0.02 + out), -0.4, 0.9), palm=(0, 1, 0), shift=(-s * 0.08, -0.42 * (1 - grin), 0.2 * (1 - grin)))
        hand(p, side, 'open', max(cover, grin))
    p['head'] = dict(rot=[(X, 0.3 * cover - 0.1 * grin)])
    p['root'] = dict(loc=(0, 0, 0.1 * math.sin(math.pi * clamp((t - 1.35) / 0.4))))
    happy(p, 1 - 0.6 * grin)
    mouth(p, 0.6 + 0.9 * grin)
    tail(p, t, 1 + 2 * grin, 1 + grin)
    return p


def hop(t):
    up = math.sin(math.pi * clamp((t - 0.15) / 0.4)) * 0.4
    sq = math.sin(math.pi * clamp(t / 0.15)) * 0.12 + math.sin(math.pi * clamp((t - 0.55) / 0.25)) * 0.14
    st = math.sin(math.pi * clamp((t - 0.15) / 0.4)) * 0.07
    arms = math.sin(math.pi * clamp((t - 0.1) / 0.5)) * 1.4
    p = base(t, blink=False)
    p['root'] = dict(loc=(0, 0, up), scale=(1 + sq - st * 0.5, 1 - sq + st, 1 + sq - st * 0.5))
    p['arm.L'] = dict(rot=[raise_arm(-1, 0.2 + arms)])
    p['arm.R'] = dict(rot=[raise_arm(1, 0.2 + arms)])
    p['leg.L'] = dict(rot=[(X, 0.3 * st / 0.07)])
    p['leg.R'] = dict(rot=[(X, 0.3 * st / 0.07)])
    mouth(p, 1.2)
    return p


def yawn(t):
    d = 2.4
    e = env(t, d, 0.6, 0.6)
    p = base(t, blink=False)
    eyes(p, 1 - 0.94 * e)
    mouth(p, 0.9 + 1.0 * e)
    p['head'] = dict(rot=[(X, -0.25 * e)])
    for s in (-1, 1):
        arm_to(p, s, e, (s * 0.9, -0.25, 0.3), (s * 0.6, -0.15, 1))
    p['body'] = dict(scale=(1, 1 + 0.06 * e, 1))
    hand(p, 'L', 'fist', e)
    hand(p, 'R', 'fist', e)
    return p


def stretch(t):
    d = 1.8
    e = env(t, d, 0.5, 0.5)
    p = base(t)
    p['root'] = dict(scale=(1 - 0.04 * e, 1 + 0.09 * e, 1 - 0.04 * e))
    for s in (-1, 1):
        arm_to(p, s, e, (s * 0.92, -0.22, 0.32), (s * 0.7, -0.15, 1))
    p['head'] = dict(rot=[(X, -0.14 * e)])
    eyes(p, 1 - 0.6 * e)
    hand(p, 'L', 'open', e, wiggle=0.15 * e, t=t)
    hand(p, 'R', 'open', e, wiggle=0.15 * e, t=t)
    return p


def think(t):
    s = math.sin(2 * math.pi * t / 2.4)
    p = base(t)
    p['head'] = dict(rot=[(Y, 0.18 + 0.03 * s), (X, -0.1)])
    p['arm.L'] = dict(aim=(-0.45, -0.75, 0.35), palm=(0.3, 0, 1))
    p['hand.L'] = dict(aim=(0.3, -0.35, 0.9), palm=(0.6, 0.6, 0))
    hand(p, 'L', 'point', 1.0, wiggle=0.08 * (0.5 + 0.5 * s), t=t)  # taps its chin
    eyes(p, 0.75)
    mouth(p, 0.5)
    tail(p, t, 0.6)
    return p


def flick(t):
    d = 0.9
    p = base(t)
    for i in range(4):
        p['tail.%d' % (i + 1)] = dict(rot=[(Z, math.sin(t * 14 - i * 0.8) * 0.32 * env(t, d, 0.08, 0.3))])
    return p


def poke(t):
    d = 0.6
    s = math.sin(math.pi * t / d) * (1 - t / d)
    p = base(t)
    p['root'] = dict(scale=(1 + 0.14 * s, 1 - 0.16 * s, 1 + 0.14 * s))
    eyes(p, 1 - 0.7 * s)
    mouth(p, 0.9 + 0.5 * s)
    return p


def ears(t):
    d = 0.8
    p = base(t)
    p['ear.L'] = dict(rot=[(Y, math.sin(t * 32) * 0.3 * (1 - t / d))])
    p['ear.R'] = dict(rot=[(Y, -math.sin(t * 32) * 0.3 * (1 - t / d))])
    return p


def nod(t):
    d = 0.9
    p = base(t)
    p['head'] = dict(rot=[(X, math.sin(t / d * math.pi * 4) * 0.16 * env(t, d, 0.1, 0.2))])
    return p


def fall(t):
    f = math.sin(2 * math.pi * t / 0.5)
    p = base(t, blink=False)
    eyes(p, 1.15)
    mouth(p, 1.5)
    for s in (-1, 1):
        arm_to(p, s, 1.0, (s * 0.88, -0.25, 0.35 + 0.3 * f * s), (s * 0.6, -0.2, 1))
    p['leg.L'] = dict(rot=[(Y, 0.25 + f * 0.15)])
    p['leg.R'] = dict(rot=[(Y, -0.25 + f * 0.15)])
    tail(p, t, 2.0, 4.0)
    hand(p, 'L', 'open', 1.0, wiggle=0.25, t=t)
    hand(p, 'R', 'open', 1.0, wiggle=0.25, t=t)
    return p


def cheer(t):
    d = 1.7
    p = hop(t % 0.85)
    happy(p, 0.3)
    up = math.sin(t * 13) * 0.12
    for s in (-1, 1):
        arm_to(p, s, 1.0, (s * 0.86, -0.42, 0.3 + up), (s * 0.45, -0.3, 1))
    hand(p, 'L', 'open', 1.0, wiggle=0.15, t=t)
    hand(p, 'R', 'open', 1.0, wiggle=0.15, t=t)
    return p


def scratch(t):
    d = 1.6
    e = env(t, d, 0.25, 0.3)
    p = base(t, blink=False)
    happy(p, 0.35)
    # paw up by the side of its head, curled over, scratching fast
    arm_to(p, 1, e, (0.78, -0.4, 0.5 + 0.05 * math.sin(t * 34)), (-0.25 + 0.15 * math.sin(t * 34), -0.35, 1))
    p['head'] = dict(rot=[(Y, 0.2 * e)])
    p['ear.R'] = dict(rot=[(Y, math.sin(t * 34) * 0.12 * e)])
    hand(p, 'R', 'claw', e, wiggle=0.35 * e, t=t * 2.4)
    return p


def sniff(t):
    d = 1.4
    e = env(t, d, 0.2, 0.3)
    p = base(t)
    p['head'] = dict(rot=[(X, -0.16 * e + math.sin(t * 28) * 0.035 * e)])
    mouth(p, 0.5 + 0.3 * abs(math.sin(t * 28)))
    return p


def lookaround(t):
    a = math.sin(2 * math.pi * t / 2.6) * 0.55
    p = base(t)
    p['head'] = dict(rot=[(Z, a), (X, -0.04)])
    return p


def shakeoff(t):
    d = 1.0
    f = math.sin(t * 40) * (1 - t / d) * env(t, d, 0.05, 0.1)
    p = base(t, blink=False)
    happy(p, 0.3)
    p['body'] = dict(rot=[(Z, f * 0.3)])
    p['head'] = dict(rot=[(Z, f * 0.45)])
    p['ear.L'] = dict(rot=[(Y, f * 0.5)])
    p['ear.R'] = dict(rot=[(Y, -f * 0.5)])
    for i in range(4):
        p['tail.%d' % (i + 1)] = dict(rot=[(Z, f * 0.4)])
    return p


def sneeze(t):
    p = base(t, blink=False)
    if t < 0.55:
        k = ease(t / 0.55)
        p['head'] = dict(rot=[(X, -0.3 * k)])
        mouth(p, 0.9 + 0.8 * k)
        eyes(p, 1 - 0.9 * k)
    else:
        k = max(0.0, 1 - (t - 0.55) / 0.5)
        p['head'] = dict(rot=[(X, 0.28 * k)])
        p['root'] = dict(scale=(1 + 0.06 * k, 1 - 0.08 * k, 1 + 0.06 * k))
        eyes(p, 0.06 if k > 0.3 else 1.0)
        mouth(p, 1.3 * k + 0.5)
    return p


def spin(t):
    d = 1.0
    p = base(t, blink=False)
    happy(p, 0.35)
    p['__turn'] = 2 * math.pi * ease(t / d)
    p['root'] = dict(loc=(0, 0, math.sin(math.pi * clamp(t / d)) * 0.22))
    p['arm.L'] = dict(rot=[raise_arm(-1, 1.3)])
    p['arm.R'] = dict(rot=[raise_arm(1, 1.3)])
    hand(p, 'L', 'open', 1.0)
    hand(p, 'R', 'open', 1.0)
    return p


def clap(t):
    c = abs(math.sin(t * 9))
    p = base(t, blink=False)
    happy(p, 0.4)
    for s, side in ((-1, 'L'), (1, 'R')):
        p['arm.' + side] = dict(rot=[raise_arm(s, 0.5), (X, -1.1), (Z, -s * (0.55 * c))])
    hand(p, 'L', 'open', 1.0)
    hand(p, 'R', 'open', 1.0)
    return p


def bounce(t):
    ph = (t % 0.6) / 0.6
    up = math.sin(math.pi * ph) * 0.2
    sq = math.cos(math.pi * ph) ** 8 * 0.08
    p = base(t, blink=False)
    happy(p, 0.4)
    p['root'] = dict(loc=(0, 0, up), scale=(1 + sq, 1 - sq, 1 + sq))
    p['arm.L'] = dict(rot=[raise_arm(-1, 0.6 + up * 3)])
    p['arm.R'] = dict(rot=[raise_arm(1, 0.6 + up * 3)])
    tail(p, t, 1.6, 2.5)
    hand(p, 'L', 'fist', 0.7)
    hand(p, 'R', 'fist', 0.7)
    return p


# name: (seconds, pose, loops, turn toward travel)
ANIMS = {
    'idle': (2.4, idle, True, False),
    'look': (2.4, look, True, False),
    'lookup': (2.4, lookup, True, False),
    'walk': (0.75, walk, True, True),
    'sleep': (2.4, sleep, True, False),
    'dance': (2.4, dance, True, False),
    'laugh': (2.4, laugh, True, False),
    'fall': (0.5, fall, True, False),
    'bounce': (1.8, bounce, True, False),
    'wave': (2.0, wave, False, False),
    'peace': (2.2, peace, False, False),
    'hop': (0.85, hop, False, False),
    'yawn': (2.4, yawn, False, False),
    'stretch': (1.8, stretch, False, False),
    'think': (2.4, think, False, False),
    'flick': (0.9, flick, False, False),
    'poke': (0.6, poke, False, False),
    'ears': (0.8, ears, False, False),
    'nod': (0.9, nod, False, False),
    'cheer': (1.7, cheer, False, False),
    'scratch': (1.6, scratch, False, False),
    'sniff': (1.4, sniff, False, False),
    'lookaround': (2.6, lookaround, False, False),
    'shakeoff': (1.0, shakeoff, False, False),
    'sneeze': (1.05, sneeze, False, False),
    'spin': (1.1, spin, False, False),
    'clap': (1.4, clap, False, False),
    'paws': (2.8, paws, False, False),
    'peekaboo': (2.6, peekaboo, False, False),
}

old = os.path.join(OUT, 'pet.json')
manifest = json.load(open(old)) if ONLY and os.path.exists(old) else {'size': SIZE, 'fps': FPS, 'anims': {}}
manifest.setdefault('eyes', {})
for name, (dur, pose, loops, turn) in ANIMS.items():
    if ONLY and name not in ONLY:
        continue
    n = max(2, round(dur * FPS))
    frames = n if loops else n + 1
    paths = []
    spots = []
    for f in range(frames):
        p = pose(f / FPS)
        spin_turn = p.pop('__turn', None)
        apply(p)
        z = math.radians(-38) if turn else 0.0
        if spin_turn is not None:
            z = spin_turn
        rig.rotation_euler = (0, 0, z)
        bpy.context.view_layer.update()
        spots.append(eye_spots())
        path = os.path.join(OUT, '_%s_%03d.png' % (name, f))
        sc.render.filepath = path
        bpy.ops.render.render(write_still=True)
        paths.append(path)
    rig.rotation_euler = (0, 0, 0)
    strip = bpy.data.images.new('strip_' + name, SIZE * frames, SIZE, alpha=True)
    px = [0.0] * (SIZE * frames * SIZE * 4)
    for i, path in enumerate(paths):
        img = bpy.data.images.load(path)
        src = list(img.pixels)
        for y in range(SIZE):
            row = (y * SIZE) * 4
            dst = (y * SIZE * frames + i * SIZE) * 4
            px[dst:dst + SIZE * 4] = src[row:row + SIZE * 4]
        bpy.data.images.remove(img)
        os.remove(path)
    strip.pixels = px
    strip.filepath_raw = os.path.join(OUT, name + '.png')
    strip.file_format = 'PNG'
    strip.save()
    manifest['anims'][name] = {'frames': frames, 'loop': loops}
    manifest['eyes'][name] = spots
    print('rendered', name, frames)

with open(os.path.join(OUT, 'pet.json'), 'w') as fh:
    json.dump(manifest, fh, indent=2)
print('done')
