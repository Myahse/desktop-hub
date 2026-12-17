"""Builds the standing, clay-toy Momo for the desktop pet (a big round head, white ear
rims and cheek patches, big eyes with warm irises, a slim upright body on two legs with
brown feet, and a long ringed tail), rigs it with a simple skeleton (every part rides
one bone), saves momo_standing.blend and renders a front and a side preview.

  blender -b --python build_momo.py -- <output dir>
"""
import bpy, bmesh, math, os, sys
from mathutils import Vector, Quaternion, Euler

argv = sys.argv[sys.argv.index('--') + 1:]
OUT = argv[0]
os.makedirs(OUT, exist_ok=True)

bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene

# —— Materials: matte clay with a little subsurface glow ——
def mat(name, rgb, rough=0.62, sss=0.12, spec=0.22, emit=0.0):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = m.node_tree.nodes['Principled BSDF']
    b.inputs['Base Color'].default_value = (*rgb, 1)
    b.inputs['Roughness'].default_value = rough
    for key, val in (('Subsurface Weight', sss), ('Subsurface Radius', (0.6, 0.25, 0.15)), ('Specular IOR Level', spec), ('Coat Weight', 0.0)):
        if key in b.inputs:
            b.inputs[key].default_value = val
    if 'Subsurface Color' in b.inputs:
        b.inputs['Subsurface Color'].default_value = (*rgb, 1)
    if emit and 'Emission Strength' in b.inputs:
        b.inputs['Emission Color'].default_value = (*rgb, 1)
        b.inputs['Emission Strength'].default_value = emit
    return m

ORANGE = mat('Fur', (0.62, 0.15, 0.065))
BLUSH = mat('Blush', (0.70, 0.11, 0.07), rough=0.6)
WHITE = mat('White', (0.80, 0.77, 0.72), rough=0.6)
BROWN = mat('Brown', (0.13, 0.05, 0.025), rough=0.5)
RING = mat('Ring', (0.16, 0.06, 0.03), rough=0.55)
SCLERA = mat('Sclera', (0.85, 0.84, 0.82), rough=0.25, sss=0.0)
IRIS = mat('Iris', (0.45, 0.2, 0.03), rough=0.2, sss=0.0)
PUPIL = mat('Pupil', (0.10, 0.04, 0.02), rough=0.15, sss=0.0)
SHINE = mat('Shine', (1, 1, 1), rough=0.1, sss=0.0, emit=2.0)
OUTLINE = mat('EyeLine', (0.14, 0.05, 0.02), rough=0.4, sss=0.0)
NOSE = mat('Nose', (0.38, 0.16, 0.09), rough=0.3)
MOUTH = mat('Mouth', (0.35, 0.05, 0.05), rough=0.5, sss=0.0)
TONGUE = mat('Tongue', (0.85, 0.32, 0.32), rough=0.5)
TEETH = mat('Teeth', (0.98, 0.97, 0.95), rough=0.3, sss=0.0)
PAD = mat('Pad', (0.40, 0.20, 0.16), rough=0.5)

PARTS = []  # (object, bone)


def smooth(ob, level=2):
    for p in ob.data.polygons:
        p.use_smooth = True
    if level:
        m = ob.modifiers.new('S', 'SUBSURF')
        m.levels = level
        m.render_levels = level


def ball(name, loc, scale, material, bone, rot=(0, 0, 0), seg=24, level=1):
    bpy.ops.mesh.primitive_uv_sphere_add(segments=seg, ring_count=seg // 2, radius=1, location=loc, rotation=rot)
    ob = bpy.context.active_object
    ob.name = name
    ob.scale = scale
    ob.data.materials.append(material)
    smooth(ob, level)
    PARTS.append((ob, bone))
    return ob


def capsule(name, a, b, r, material, bone, r2=None):
    """A smooth rounded limb from point a to point b (an ellipsoid along the limb)."""
    a, b = Vector(a), Vector(b)
    d = b - a
    rr = (r + (r2 or r)) / 2
    ob = ball(name, (a + b) / 2, (rr, rr, d.length / 2 + rr * 0.6), material, bone, seg=28, level=2)
    ob.rotation_mode = 'QUATERNION'
    ob.rotation_quaternion = Vector((0, 0, 1)).rotation_difference(d.normalized())
    return ob


# —— Head (big and round) ——
HC = Vector((0, 0, 2.05))
ball('Head', HC, (1.08, 0.98, 0.95), ORANGE, 'head', seg=40, level=2)
ball('Jaw', HC + Vector((0, -0.18, -0.32)), (0.92, 0.82, 0.62), ORANGE, 'head', seg=32, level=2)
for s in (-1, 1):
    side = 'L' if s < 0 else 'R'
    # white cheek patches down the sides of the face
    ball('Cheek.' + side, HC + Vector((s * 0.9, -0.2, -0.3)), (0.16, 0.34, 0.32), WHITE, 'head', rot=(0, 0, s * -0.35))
    ball('Blush.' + side, HC + Vector((s * 0.62, -0.72, -0.28)), (0.2, 0.08, 0.13), BLUSH, 'head')
    # brows: little white dashes
    ball('Brow.' + side, HC + Vector((s * 0.36, -0.86, 0.42)), (0.14, 0.06, 0.06), WHITE, 'head', rot=(0, s * 0.25, 0))
    # ears: a thick white rim around an orange inside
    ear = HC + Vector((s * 0.74, 0.08, 0.78))
    ball('EarRim.' + side, ear, (0.32, 0.16, 0.42), WHITE, 'ear.' + side, rot=(0.1, s * 0.5, 0))
    ball('EarIn.' + side, ear + Vector((-s * 0.02, -0.1, -0.02)), (0.2, 0.08, 0.28), ORANGE, 'ear.' + side, rot=(0.1, s * 0.5, 0))
    # eyes: brown outline, white, warm iris, pupil, a bright highlight
    e = HC + Vector((s * 0.4, -0.8, 0.05))
    ball('EyeLine.' + side, e + Vector((0, 0.035, 0)), (0.29, 0.17, 0.32), OUTLINE, 'eye.' + side, level=1)
    ball('Eye.' + side, e, (0.26, 0.18, 0.29), SCLERA, 'eye.' + side, level=1)
    ball('Iris.' + side, e + Vector((s * -0.04, -0.12, -0.01)), (0.19, 0.09, 0.2), IRIS, 'eye.' + side, level=1)
    ball('Pupil.' + side, e + Vector((s * -0.04, -0.17, -0.01)), (0.125, 0.07, 0.135), PUPIL, 'eye.' + side, level=1)
    ball('Shine.' + side, e + Vector((0.06, -0.225, 0.08)), (0.05, 0.02, 0.05), SHINE, 'eye.' + side, level=0)
# muzzle, nose, mouth
ball('Muzzle', HC + Vector((0, -0.9, -0.3)), (0.34, 0.22, 0.24), WHITE, 'head', seg=28, level=2)
ball('Nose', HC + Vector((0, -1.1, -0.2)), (0.11, 0.07, 0.075), NOSE, 'head')
ball('Mouth', HC + Vector((0, -0.98, -0.5)), (0.26, 0.1, 0.13), MOUTH, 'mouth')
ball('Tongue', HC + Vector((0, -1.0, -0.56)), (0.16, 0.06, 0.06), TONGUE, 'mouth')
ball('Teeth', HC + Vector((0, -1.06, -0.42)), (0.2, 0.04, 0.035), TEETH, 'mouth')

# —— Body: slim and upright ——
ball('Body', (0, 0.02, 0.95), (0.62, 0.55, 0.72), ORANGE, 'body', seg=32, level=2)

# arms (shoulder to paw), with a pad on each paw
for s in (-1, 1):
    side = 'L' if s < 0 else 'R'
    sh = Vector((s * 0.48, -0.08, 1.38))
    paw = Vector((s * 0.86, -0.28, 0.86))
    capsule('Arm.' + side, sh, paw, 0.15, ORANGE, 'arm.' + side, r2=0.13)
    ball('Paw.' + side, paw + Vector((0, -0.02, -0.04)), (0.16, 0.15, 0.16), ORANGE, 'arm.' + side)
    ball('PawPad.' + side, paw + Vector((s * 0.03, -0.16, -0.02)), (0.06, 0.02, 0.06), PAD, 'arm.' + side, level=0)
    # legs (hip to ankle) and brown feet
    hip = Vector((s * 0.28, 0.0, 0.5))
    ank = Vector((s * 0.3, -0.02, 0.14))
    capsule('Leg.' + side, hip, ank, 0.2, ORANGE, 'leg.' + side, r2=0.19)
    ball('Foot.' + side, ank + Vector((0, -0.08, -0.07)), (0.22, 0.28, 0.1), BROWN, 'leg.' + side)

# —— Tail: one smooth tapered tube with crisp dark rings, bending on four bones ——
TAIL = [Vector((0, 0.42, 0.55)), Vector((0, 0.95, 0.48)), Vector((0, 1.42, 0.58)), Vector((0, 1.82, 0.8)), Vector((0, 2.08, 1.08))]


def spline(t):
    """A smooth point along the tail (t in 0..1)."""
    n = len(TAIL) - 1
    f = min(t * n, n - 1e-6)
    i = int(f)
    u = f - i
    p0 = TAIL[max(i - 1, 0)]
    p1, p2 = TAIL[i], TAIL[i + 1]
    p3 = TAIL[min(i + 2, n)]
    return 0.5 * ((2 * p1) + (-p0 + p2) * u + (2 * p0 - 5 * p1 + 4 * p2 - p3) * u * u + (-p0 + 3 * p1 - 3 * p2 + p3) * u * u * u)


def tail_radius(t):
    return 0.2 + 0.1 * math.sin(math.pi * min(1.0, t * 1.15)) - 0.06 * t


RINGS, SIDES = 64, 24
me = bpy.data.meshes.new('Tail')
bm = bmesh.new()
rings = []
for i in range(RINGS + 1):
    t = i / RINGS
    p = spline(t)
    d = (spline(min(1, t + 0.01)) - spline(max(0, t - 0.01))).normalized()
    side = d.cross(Vector((1, 0, 0))).normalized()
    up = d.cross(side).normalized()
    r = tail_radius(t) * (1 if i < RINGS else 0.3)
    rings.append([bm.verts.new(p + (side * math.cos(a) + up * math.sin(a)) * r) for a in [2 * math.pi * k / SIDES for k in range(SIDES)]])
tip = bm.verts.new(spline(1.0) + (spline(1.0) - spline(0.98)).normalized() * 0.12)
base = bm.verts.new(spline(0.0) - (spline(0.02) - spline(0.0)).normalized() * 0.1)
for i in range(RINGS):
    band = int((i / RINGS) * 9)  # alternating orange and dark rings
    for k in range(SIDES):
        f = bm.faces.new((rings[i][k], rings[i][(k + 1) % SIDES], rings[i + 1][(k + 1) % SIDES], rings[i + 1][k]))
        f.material_index = band % 2
        f.smooth = True
for k in range(SIDES):
    f = bm.faces.new((rings[-1][k], rings[-1][(k + 1) % SIDES], tip))
    f.material_index = 1
    f.smooth = True
    f2 = bm.faces.new((rings[0][(k + 1) % SIDES], rings[0][k], base))
    f2.material_index = 0
    f2.smooth = True
bm.to_mesh(me)
bm.free()
tail_ob = bpy.data.objects.new('Tail', me)
sc.collection.objects.link(tail_ob)
me.materials.append(ORANGE)
me.materials.append(RING)
smooth(tail_ob, 1)
# weights: each ring follows the bones around it
for b_i in range(4):
    tail_ob.vertex_groups.new(name='tail.%d' % (b_i + 1))
for v in me.vertices:
    # nearest point along the spline gives t
    best, bt = 1e9, 0.0
    for j in range(101):
        dd = (spline(j / 100) - v.co).length
        if dd < best:
            best, bt = dd, j / 100
    f = bt * 4 - 0.5
    for b_i in range(4):
        wgt = max(0.0, 1 - abs(f - b_i))
        if b_i == 0 and f < 0:
            wgt = 1.0
        if b_i == 3 and f > 3:
            wgt = 1.0
        if wgt > 0:
            tail_ob.vertex_groups['tail.%d' % (b_i + 1)].add([v.index], wgt, 'REPLACE')

# —— Skeleton ——
arm_data = bpy.data.armatures.new('PetRig')
rig = bpy.data.objects.new('PetRig', arm_data)
sc.collection.objects.link(rig)
bpy.context.view_layer.objects.active = rig
bpy.ops.object.mode_set(mode='EDIT')
eb = arm_data.edit_bones


def bone(name, head, tail, parent=None):
    b = eb.new(name)
    b.head, b.tail = Vector(head), Vector(tail)
    if parent:
        b.parent = eb[parent]
    return b


bone('root', (0, 0, 0), (0, 0, 0.3))
bone('body', (0, 0, 0.45), (0, 0, 1.4), 'root')
bone('head', (0, 0, 1.45), (0, 0, 2.6), 'body')
for s in (-1, 1):
    side = 'L' if s < 0 else 'R'
    bone('ear.' + side, HC + Vector((s * 0.6, 0.08, 0.55)), HC + Vector((s * 0.85, 0.08, 1.15)), 'head')
    e = HC + Vector((s * 0.4, -0.8, 0.05))
    bone('eye.' + side, e - Vector((0, 0, 0.25)), e + Vector((0, 0, 0.25)), 'head')
    bone('arm.' + side, (s * 0.48, -0.08, 1.38), (s * 0.86, -0.28, 0.86), 'body')
    bone('leg.' + side, (s * 0.28, 0.0, 0.5), (s * 0.3, -0.02, 0.14), 'root')
bone('mouth', HC + Vector((0, -0.98, -0.62)), HC + Vector((0, -0.98, -0.38)), 'head')
bone('tail.1', TAIL[0], TAIL[1], 'body')
for i in range(2, 5):
    bone('tail.%d' % i, TAIL[i - 1], TAIL[i], 'tail.%d' % (i - 1))
bpy.ops.object.mode_set(mode='OBJECT')

# The tail bends with its bones.
tail_ob.parent = rig
mod = tail_ob.modifiers.new('Rig', 'ARMATURE')
mod.object = rig
tail_ob.modifiers.move(len(tail_ob.modifiers) - 1, 0)

# Every part rides its bone.
for ob, bn in PARTS:
    mw = ob.matrix_world.copy()
    ob.parent = rig
    ob.parent_type = 'BONE'
    ob.parent_bone = bn
    ob.matrix_world = mw

# —— Light and camera ——
sc.render.engine = 'BLENDER_EEVEE_NEXT' if 'BLENDER_EEVEE_NEXT' in [e.identifier for e in bpy.types.RenderSettings.bl_rna.properties['engine'].enum_items] else 'BLENDER_EEVEE'
sc.render.film_transparent = True
sc.view_settings.view_transform = 'Standard'
w = bpy.data.worlds.new('W')
sc.world = w
w.use_nodes = True
w.node_tree.nodes['Background'].inputs[0].default_value = (0.92, 0.9, 1.0, 1)
w.node_tree.nodes['Background'].inputs[1].default_value = 0.45
key = bpy.data.objects.new('Key', bpy.data.lights.new('Key', 'AREA'))
key.data.energy = 520
key.data.size = 6
key.location = (-3, -5, 5)
key.rotation_euler = (math.radians(50), 0, math.radians(-30))
sc.collection.objects.link(key)
rim = bpy.data.objects.new('Rim', bpy.data.lights.new('Rim', 'AREA'))
rim.data.energy = 380
rim.data.size = 4
rim.location = (3, 4, 4)
rim.rotation_euler = (math.radians(-55), 0, math.radians(145))
sc.collection.objects.link(rim)
cam = bpy.data.objects.new('PetCam', bpy.data.cameras.new('PetCam'))
sc.collection.objects.link(cam)
sc.camera = cam
cam.data.type = 'ORTHO'
cam.data.ortho_scale = 4.0
cam.location = (0, -15, 1.55)
cam.rotation_euler = (math.radians(90), 0, 0)

bpy.ops.wm.save_as_mainfile(filepath=os.path.join(OUT, 'momo_standing.blend'))

# Previews: front, three-quarter and side.
sc.render.resolution_x = sc.render.resolution_y = 512
for name, turn in (('front', 0), ('three_quarter', -38), ('side', -90)):
    rig.rotation_euler = (0, 0, math.radians(turn))
    sc.render.filepath = os.path.join(OUT, 'preview_%s.png' % name)
    bpy.ops.render.render(write_still=True)
rig.rotation_euler = (0, 0, 0)
print('built')
