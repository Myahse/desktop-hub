"""Renders Momo (from the momo-app Blender rig) into transparent sprite strips for the
desktop pet: one PNG per animation, frames side by side, plus pet.json describing them.

Run with Blender:
  blender -b --python render_pet.py -- <momo-app/blender dir> <output dir>
"""
import bpy, sys, os, math, json

argv = sys.argv[sys.argv.index('--') + 1:]
SRC, OUT = argv[0], argv[1]
ONLY = set(argv[2:])  # render just these animations (all when empty)
sys.path.insert(0, SRC)
os.makedirs(OUT, exist_ok=True)

import momo_rig as R  # the rig's own poses: mood loops and one-shots

FPS = 12
SIZE = 256  # pixels per frame (drawn at about half, for sharpness on high-DPI screens)

bpy.ops.wm.open_mainfile(filepath=os.path.join(SRC, 'Momo.blend'))
sc = bpy.context.scene
arm = bpy.data.objects['MomoRig']
ad = arm.animation_data or arm.animation_data_create()
for tr in ad.nla_tracks:
    tr.mute = True
ad.action = None
if 'MomoOutline' in bpy.data.objects:
    bpy.data.objects['MomoOutline'].hide_render = False
BONES = [b.name for b in arm.data.bones]

# —— Render setup: transparent, soft light, a camera framing the whole body ——
try:
    sc.render.engine = 'BLENDER_EEVEE_NEXT'
except Exception:
    try:
        sc.render.engine = 'BLENDER_EEVEE'
    except Exception:
        sc.render.engine = 'CYCLES'
        sc.cycles.samples = 16
sc.render.resolution_x = sc.render.resolution_y = SIZE
sc.render.resolution_percentage = 100
sc.render.film_transparent = True
sc.render.image_settings.file_format = 'PNG'
sc.render.image_settings.color_mode = 'RGBA'
sc.view_settings.view_transform = 'Standard'
if sc.world is None:
    sc.world = bpy.data.worlds.new('W')
sc.world.use_nodes = True
bg = sc.world.node_tree.nodes.get('Background')
if bg:
    bg.inputs[0].default_value = (0.95, 0.93, 1.0, 1)
    bg.inputs[1].default_value = 0.9
for ob in list(sc.objects):
    if ob.type in ('CAMERA', 'LIGHT'):
        bpy.data.objects.remove(ob, do_unlink=True)
cam = bpy.data.objects.new('PetCam', bpy.data.cameras.new('PetCam'))
sc.collection.objects.link(cam)
sc.camera = cam
cam.data.type = 'ORTHO'
cam.data.ortho_scale = 5.6
cam.location = (0, -15, 0.15)
cam.rotation_euler = (math.radians(90), 0, 0)
sun = bpy.data.objects.new('PetSun', bpy.data.lights.new('PetSun', 'SUN'))
sc.collection.objects.link(sun)
sun.data.energy = 3.2
sun.rotation_euler = (math.radians(50), math.radians(-20), math.radians(-25))

# —— Poses ——
BASE = 'Tease'  # the calm, eyes-open loop: Momo's resting face


def blink_k(t):
    """1 = open, 0 = shut: two quick blinks per 2.4 s loop."""
    k = 1.0
    for at in (0.7, 2.0):
        d = abs(t - at)
        if d < 0.12:
            k = min(k, d / 0.12)
    return max(0.02, k)


def base(t):
    p = R.mood_pose(BASE, t)
    # No wink while idle: both eyes open, blinking now and then.
    p['eye.R'] = p['eye.L']
    k = blink_k(t)
    sx, sy, sz = p['eye.L'].get('scale', (1, 1, 1))
    p['eye.L'] = p['eye.R'] = dict(scale=(sx, max(0.001, sy * k), sz))
    p['arc.L'] = dict(scale=(0.001,) * 3)
    p['arc.R'] = dict(scale=(0.001,) * 3)
    return p


def walk(t):
    """A red panda waddle: body bobs and sways, legs and arms swing in turn."""
    ph = 2 * math.pi * t / 0.75
    p = base(t)
    s = math.sin(ph)
    p['root'] = dict(loc=(0, abs(math.sin(ph)) * 0.1, 0))
    p['body'] = dict(rot=[((0, 0, 1), s * 0.07)])
    p['leg.L'] = dict(rot=[((1, 0, 0), s * 0.55)])
    p['leg.R'] = dict(rot=[((1, 0, 0), -s * 0.55)])
    p['arm.L'] = dict(rot=[((0, 0, 1), 0.3), ((1, 0, 0), -s * 0.45)])
    p['arm.R'] = dict(rot=[((0, 0, 1), -0.3), ((1, 0, 0), s * 0.45)])
    for i in range(4):
        p['tail.%d' % (i + 1)] = dict(rot=[((0, 1, 0), math.sin(ph - i * 0.6) * 0.12)])
    return p


def with_base(fn, d):
    def pose(t):
        p = base(t)
        p.update(fn(t, d))
        return p
    return pose


# name: (seconds, pose(t), loops, turn toward travel)
ANIMS = {
    'idle': (2.4, base, True, False),
    'walk': (0.75, walk, True, True),
    'sleep': (2.4, lambda t: R.mood_pose('Sleepy', t), True, False),
    'dance': (2.4, lambda t: R.mood_pose('Happy', t), True, False),
    'laugh': (2.4, lambda t: R.mood_pose('Laugh', t), True, False),
}

def look(t):
    """Head turned toward the screen's right (mirrored for the left), ears up."""
    p = base(t)
    p['head'] = dict(rot=[((0, 1, 0), 0.5), ((0, 0, 1), -0.08), ((1, 0, 0), math.sin(2 * math.pi * t / 2.4) * 0.02)])
    p['ear.L'] = dict(rot=[((0, 0, 1), 0.1)])
    p['ear.R'] = dict(rot=[((0, 0, 1), -0.1)])
    return p


def lookup(t):
    p = base(t)
    p['head'] = dict(rot=[((1, 0, 0), -0.38), ((0, 0, 1), 0.06 * math.sin(2 * math.pi * t / 2.4))])
    p['ear.L'] = dict(rot=[((0, 0, 1), 0.18)])
    p['ear.R'] = dict(rot=[((0, 0, 1), -0.18)])
    return p


def fall(t):
    """Surprised, arms flailing, legs out."""
    p = R.mood_pose('Shout', t)
    f = math.sin(2 * math.pi * t / 0.5)
    p['arm.L'] = dict(rot=[((0, 0, 1), -2.3 + f * 0.35)])
    p['arm.R'] = dict(rot=[((0, 0, 1), 2.3 - f * 0.35)])
    p['leg.L'] = dict(rot=[((1, 0, 0), -0.4 + f * 0.25)])
    p['leg.R'] = dict(rot=[((1, 0, 0), -0.4 - f * 0.25)])
    return p


def cheer(t):
    d, hop = R.ONESHOTS['Hop']
    p = R.mood_pose('Happy', t)
    p.update(hop(t % d, d))
    up = 2.4 + 0.3 * math.sin(2 * math.pi * t / 0.5)
    p['arm.L'] = dict(rot=[((0, 0, 1), -up)])
    p['arm.R'] = dict(rot=[((0, 0, 1), up)])
    return p


def scratch(t):
    """Scratches behind its right ear, eyes squeezed happily."""
    p = R.mood_pose('Happy', t)
    e = R.env(t, 1.6, 0.25, 0.3)
    p['arm.R'] = dict(rot=[((0, 0, 1), 2.5 * e + math.sin(t * 34) * 0.18 * e), ((1, 0, 0), -0.5 * e)])
    p['head'] = dict(rot=[((0, 0, 1), -0.25 * e)])
    p['ear.R'] = dict(rot=[((0, 0, 1), math.sin(t * 34) * 0.15 * e)])
    return p


def sniff(t):
    """Nose up, little quick sniffs, ears forward."""
    p = base(t)
    e = R.env(t, 1.4, 0.2, 0.3)
    p['head'] = dict(rot=[((1, 0, 0), -0.18 * e + math.sin(t * 28) * 0.035 * e)])
    p['ear.L'] = dict(rot=[((1, 0, 0), -0.25 * e)])
    p['ear.R'] = dict(rot=[((1, 0, 0), -0.25 * e)])
    p['mouth'] = dict(scale=(1, 0.6 + 0.4 * abs(math.sin(t * 28)), 1))
    return p


def lookaround(t):
    """Looks left, then right, then back."""
    p = base(t)
    a = math.sin(2 * math.pi * t / 2.6) * 0.55
    p['head'] = dict(rot=[((0, 1, 0), a), ((1, 0, 0), -0.05)])
    p['ear.L'] = dict(rot=[((0, 0, 1), a * 0.2)])
    p['ear.R'] = dict(rot=[((0, 0, 1), a * 0.2)])
    return p


def shakeoff(t):
    """A whole-body shake, like a wet pet, fading out."""
    p = R.mood_pose('Happy', t)
    f = math.sin(t * 40) * (1 - t / 1.0) * R.env(t, 1.0, 0.05, 0.1)
    p['body'] = dict(rot=[((0, 1, 0), f * 0.35)])
    p['head'] = dict(rot=[((0, 1, 0), f * 0.5)])
    p['ear.L'] = dict(rot=[((0, 0, 1), f * 0.5)])
    p['ear.R'] = dict(rot=[((0, 0, 1), -f * 0.5)])
    for i in range(4):
        p['tail.%d' % (i + 1)] = dict(rot=[((0, 1, 0), f * 0.4)])
    return p


def sneeze(t):
    """Head back... and achoo!"""
    p = base(t)
    if t < 0.55:
        k = R.ease(t / 0.55)
        p['head'] = dict(rot=[((1, 0, 0), -0.3 * k)])
        p['mouth'] = dict(scale=(1 + 0.4 * k, 1 + 1.2 * k, 1))
        p['eye.L'] = p['eye.R'] = dict(scale=(1, max(0.05, 1 - k), 1))
    else:
        k = max(0.0, 1 - (t - 0.55) / 0.5)
        p['head'] = dict(rot=[((1, 0, 0), 0.25 * k)])
        p['root'] = dict(scale=(1 + 0.06 * k, 1 - 0.08 * k, 1 + 0.06 * k))
        p['eye.L'] = p['eye.R'] = dict(scale=(1, 0.05 if k > 0.3 else 1, 1))
    return p


def spin(t):
    p = R.mood_pose('Happy', t)
    p['__turn'] = 2 * math.pi * R.ease(min(1.0, t / 1.0))
    p['root'] = dict(loc=(0, math.sin(math.pi * min(1.0, t / 1.0)) * 0.2, 0))
    p['arm.L'] = dict(rot=[((0, 0, 1), -1.2)])
    p['arm.R'] = dict(rot=[((0, 0, 1), 1.2)])
    return p


def clap(t):
    p = R.mood_pose('Happy', t)
    c = abs(math.sin(t * 9))
    p['arm.L'] = dict(rot=[((0, 0, 1), -0.9), ((0, 1, 0), 0.6 * c)])
    p['arm.R'] = dict(rot=[((0, 0, 1), 0.9), ((0, 1, 0), -0.6 * c)])
    return p


def bounce(t):
    """Little happy hops in place."""
    p = R.mood_pose('Happy', t)
    ph = (t % 0.6) / 0.6
    up = math.sin(math.pi * ph) * 0.22
    sq = math.cos(math.pi * ph) ** 8 * 0.08
    p['root'] = dict(loc=(0, up, 0), scale=(1 + sq, 1 - sq, 1 + sq))
    return p


ANIMS['scratch'] = (1.6, scratch, False, False)
ANIMS['sniff'] = (1.4, sniff, False, False)
ANIMS['lookaround'] = (2.6, lookaround, False, False)
ANIMS['shakeoff'] = (1.0, shakeoff, False, False)
ANIMS['sneeze'] = (1.05, sneeze, False, False)
ANIMS['spin'] = (1.1, spin, False, False)
ANIMS['clap'] = (1.4, clap, False, False)
ANIMS['bounce'] = (1.8, bounce, True, False)

ANIMS['look'] = (2.4, look, True, False)
ANIMS['lookup'] = (2.4, lookup, True, False)
ANIMS['fall'] = (0.5, fall, True, False)
ANIMS['cheer'] = (1.7, cheer, False, False)

for name, key in [('wave', 'Wave'), ('hop', 'Hop'), ('yawn', 'Yawn'), ('stretch', 'Stretch'), ('think', 'Think'),
                  ('flick', 'TailFlick'), ('poke', 'Poke'), ('ears', 'EarWiggle'), ('nod', 'Nod')]:
    d, fn = R.ONESHOTS[key]
    ANIMS[name] = (d, with_base(fn, d), False, False)

old = os.path.join(OUT, 'pet.json')
manifest = json.load(open(old)) if ONLY and os.path.exists(old) else {'size': SIZE, 'fps': FPS, 'anims': {}}
for name, (dur, pose, loops, turn) in ANIMS.items():
    if ONLY and name not in ONLY:
        continue
    act = bpy.data.actions.new('pet_' + name)
    ad.action = act
    try:
        ad.action_slot = act.slots[0] if act.slots else ad.action_slot
    except Exception:
        pass
    n = max(2, round(dur * FPS))
    frames = n if loops else n + 1
    turns = []
    for f in range(frames):
        pp = pose(f / FPS)
        turns.append(pp.pop('__turn', None))
        R.key_pose(arm, pp, f, BONES)
    try:
        ad.action_slot = act.slots[0]
    except Exception:
        pass
    arm.rotation_euler = (arm.rotation_euler[0], arm.rotation_euler[1], math.radians(-38) if turn else 0)
    paths = []
    for f in range(frames):
        sc.frame_set(f)
        if turns[f] is not None:
            arm.rotation_euler = (arm.rotation_euler[0], arm.rotation_euler[1], turns[f])
        path = os.path.join(OUT, '_%s_%03d.png' % (name, f))
        sc.render.filepath = path
        bpy.ops.render.render(write_still=True)
        paths.append(path)
    arm.rotation_euler = (arm.rotation_euler[0], arm.rotation_euler[1], 0)
    # Join the frames into one strip.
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
    print('rendered', name, frames)

with open(os.path.join(OUT, 'pet.json'), 'w') as fh:
    json.dump(manifest, fh, indent=2)
print('done')
