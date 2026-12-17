"""Builds the standing, clay-toy Momo for the desktop pet, after the reference pictures
in reference/: a huge round head with puffy cheeks and white side tufts, big pointed ears
with thick white rims, big amber eyes ringed in brown, a small white muzzle with a dark
nose and a wide open smile, a small pear-shaped body on short legs with dark soles, and a
thick ringed tail curling up behind.

It is rigged with a simple skeleton (each part rides one bone; the tail bends), saved as
momo_standing.blend, and rendered as a front and a side preview.

  blender -b --python build_momo.py -- <output dir>
"""
import bpy, bmesh, math, os, sys
from mathutils import Vector

argv = sys.argv[sys.argv.index('--') + 1:]
OUT = argv[0]
os.makedirs(OUT, exist_ok=True)

bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene


# —— Materials: soft matte clay with subsurface warmth ——
def mat(name, rgb, rough=0.62, sss=0.15, spec=0.18, emit=0.0):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = m.node_tree.nodes['Principled BSDF']
    b.inputs['Base Color'].default_value = (*rgb, 1)
    b.inputs['Roughness'].default_value = rough
    for key, val in (('Subsurface Weight', sss), ('Subsurface Radius', (0.5, 0.2, 0.1)), ('Specular IOR Level', spec), ('Coat Weight', 0.0)):
        if key in b.inputs:
            b.inputs[key].default_value = val
    if 'Subsurface Scale' in b.inputs:
        b.inputs['Subsurface Scale'].default_value = 0.06
    if emit and 'Emission Strength' in b.inputs:
        b.inputs['Emission Color'].default_value = (*rgb, 1)
        b.inputs['Emission Strength'].default_value = emit
    return m


def clay(m, deep, bump=0.08, space=None):
    """Darkens the colour toward a deeper tone in creases (neck, armpits, between the legs)
    and gives the surface a very soft hand-made unevenness, like the reference's clay."""
    nt = m.node_tree
    b = nt.nodes['Principled BSDF']
    base = tuple(b.inputs['Base Color'].default_value)
    ao = nt.nodes.new('ShaderNodeAmbientOcclusion')
    ao.inputs['Distance'].default_value = 0.35
    ramp = nt.nodes.new('ShaderNodeMapRange')
    ramp.inputs['From Min'].default_value = 0.35
    ramp.inputs['From Max'].default_value = 0.95
    nt.links.new(ao.outputs['AO'], ramp.inputs['Value'])
    mix = nt.nodes.new('ShaderNodeMix')
    mix.data_type = 'RGBA'
    mix.inputs['A'].default_value = (*deep, 1)
    mix.inputs['B'].default_value = base
    nt.links.new(ramp.outputs['Result'], mix.inputs['Factor'])
    if space is not None:
        tc = nt.nodes.new('ShaderNodeTexCoord')
        tc.object = space
        sep = nt.nodes.new('ShaderNodeSeparateXYZ')
        nt.links.new(tc.outputs['Object'], sep.inputs[0])
        ax = nt.nodes.new('ShaderNodeMath'); ax.operation = 'ABSOLUTE'
        nt.links.new(sep.outputs['X'], ax.inputs[0])
        a = nt.nodes.new('ShaderNodeMath'); a.operation = 'MULTIPLY_ADD'
        nt.links.new(sep.outputs['Z'], a.inputs[0]); a.inputs[1].default_value = -0.5; a.inputs[2].default_value = 0.45
        b2 = nt.nodes.new('ShaderNodeMath'); b2.operation = 'MULTIPLY_ADD'
        nt.links.new(ax.outputs[0], b2.inputs[0]); b2.inputs[1].default_value = 0.28
        nt.links.new(a.outputs[0], b2.inputs[2])
        cr = nt.nodes.new('ShaderNodeValToRGB')
        el = cr.color_ramp.elements
        el[0].position, el[0].color = 0.15, (0.66, 0.2, 0.09, 1)
        el[1].position, el[1].color = 0.95, (0.34, 0.032, 0.022, 1)
        mid = el.new(0.5); mid.color = (*base[:3], 1)
        nt.links.new(b2.outputs[0], cr.inputs['Fac'])
        nt.links.new(cr.outputs['Color'], mix.inputs['B'])
    nt.links.new(mix.outputs['Result'], b.inputs['Base Color'])
    noise = nt.nodes.new('ShaderNodeTexNoise')
    noise.inputs['Scale'].default_value = 9.0
    noise.inputs['Detail'].default_value = 3.0
    bmp = nt.nodes.new('ShaderNodeBump')
    bmp.inputs['Strength'].default_value = bump
    bmp.inputs['Distance'].default_value = 0.02
    nt.links.new(noise.outputs['Fac'], bmp.inputs['Height'])
    nt.links.new(bmp.outputs['Normal'], b.inputs['Normal'])
    if 'Sheen Weight' in b.inputs:
        b.inputs['Sheen Weight'].default_value = 0.25
        b.inputs['Sheen Tint'].default_value = (1.0, 0.75, 0.62, 1)
    return m


# Colours taken from the references (linear values of the sRGB pixels).
ORANGE = clay(mat('Fur', (0.58, 0.12, 0.05), rough=0.66, sss=0.22), (0.30, 0.045, 0.022))
HEADSPACE = bpy.data.objects.new('HeadSpace', None)
sc.collection.objects.link(HEADSPACE)
HEADSPACE.location = (0, -0.1, 2.1)
HEADFUR = clay(mat('HeadFur', (0.58, 0.12, 0.05), rough=0.66, sss=0.22), (0.30, 0.045, 0.022), space=HEADSPACE)
WHITE = clay(mat('White', (0.86, 0.82, 0.76), rough=0.75, sss=0.1), (0.5, 0.4, 0.34), bump=0.05)
EARIN = clay(mat('EarIn', (0.42, 0.06, 0.035), rough=0.7), (0.2, 0.02, 0.012))
SOLE = mat('Sole', (0.17, 0.06, 0.03), rough=0.55)
RING = clay(mat('Ring', (0.19, 0.065, 0.032), rough=0.62), (0.08, 0.025, 0.012))
SCLERA = mat('Sclera', (0.88, 0.87, 0.84), rough=0.2, sss=0.0, spec=0.5)
IRIS = mat('Iris', (0.48, 0.21, 0.035), rough=0.15, sss=0.0, spec=0.5)
PUPIL = mat('Pupil', (0.04, 0.012, 0.004), rough=0.1, sss=0.0, spec=0.5)
SHINE = mat('Shine', (1, 1, 1), rough=0.1, sss=0.0, emit=2.5)
LID = mat('EyeLine', (0.10, 0.035, 0.015), rough=0.45, sss=0.0)
NOSE = mat('Nose', (0.22, 0.08, 0.04), rough=0.3, spec=0.4)
MOUTH = mat('Mouth', (0.06, 0.008, 0.004), rough=0.6, sss=0.0)
TONGUE = mat('Tongue', (0.42, 0.07, 0.06), rough=0.45)
TEETH = mat('Teeth', (0.92, 0.91, 0.88), rough=0.3, sss=0.0)
PAD = mat('Pad', (0.22, 0.085, 0.055), rough=0.5)

PARTS = []  # (object, bone)


def finish(ob, material, bone, level=2):
    ob.data.materials.append(material)
    for p in ob.data.polygons:
        p.use_smooth = True
    if level:
        m = ob.modifiers.new('S', 'SUBSURF')
        m.levels = level
        m.render_levels = level
    PARTS.append((ob, bone))
    return ob


def ball(name, loc, scale, material, bone, rot=(0, 0, 0), seg=32, level=1):
    bpy.ops.mesh.primitive_uv_sphere_add(segments=seg, ring_count=seg // 2, radius=1, location=loc)
    ob = bpy.context.active_object
    ob.name = name
    ob.rotation_mode = 'XYZ'
    ob.rotation_euler = rot
    ob.scale = scale
    return finish(ob, material, bone, level)


def tube(name, path, radius, material_of, bone_weights=None, sides=24, rings=40, cap_end=True):
    """A smooth tube along path(t) with radius(t); domed at both ends.
    material_of(t) picks a material slot per ring."""
    bm = bmesh.new()
    ring_verts = []
    pts = [path(i / rings) for i in range(rings + 1)]
    for i in range(rings + 1):
        t = i / rings
        d = (pts[min(i + 1, rings)] - pts[max(i - 1, 0)]).normalized()
        ref = Vector((1, 0, 0)) if abs(d.x) < 0.9 else Vector((0, 1, 0))
        u = d.cross(ref).normalized()
        v = d.cross(u).normalized()
        r = radius(t)
        ring_verts.append([bm.verts.new(pts[i] + (u * math.cos(a) + v * math.sin(a)) * r) for a in [2 * math.pi * k / sides for k in range(sides)]])
    for i in range(rings):
        m_i = material_of((i + 0.5) / rings)
        for k in range(sides):
            f = bm.faces.new((ring_verts[i][k], ring_verts[i][(k + 1) % sides], ring_verts[i + 1][(k + 1) % sides], ring_verts[i + 1][k]))
            f.material_index = m_i
            f.smooth = True
    # domes
    for end in (0, 1):
        idx = 0 if end == 0 else rings
        c = pts[idx]
        d = (pts[min(idx + 1, rings)] - pts[max(idx - 1, 0)]).normalized() * (1 if end else -1)
        r = radius(1.0 if end else 0.0)
        prev = ring_verts[idx]
        for j in range(1, 5):
            ang = math.pi / 2 * j / 5
            cur = [bm.verts.new(c + d * r * math.sin(ang) + (p.co - c) * math.cos(ang)) for p in ring_verts[idx]]
            for k in range(sides):
                q = (prev[k], prev[(k + 1) % sides], cur[(k + 1) % sides], cur[k])
                f = bm.faces.new(q if end else q[::-1])
                f.material_index = material_of(1.0 if end else 0.0)
                f.smooth = True
            prev = cur
        tip = bm.verts.new(c + d * r)
        for k in range(sides):
            q = (prev[k], prev[(k + 1) % sides], tip)
            f = bm.faces.new(q if end else q[::-1])
            f.material_index = material_of(1.0 if end else 0.0)
            f.smooth = True
    me = bpy.data.meshes.new(name)
    bm.normal_update()
    bm.to_mesh(me)
    bm.free()
    ob = bpy.data.objects.new(name, me)
    sc.collection.objects.link(ob)
    m = ob.modifiers.new('S', 'SUBSURF')
    m.levels = m.render_levels = 1
    return ob


def limb(name, a, b, r1, r2, material, bone):
    a, b = Vector(a), Vector(b)
    ob = tube(name, lambda t: a.lerp(b, t), lambda t: r1 + (r2 - r1) * t, lambda t: 0, sides=20, rings=8)
    ob.data.materials.append(material)
    PARTS.append((ob, bone))
    return ob


def ear(name, base, s, material, bone, size, depth, push=0.0):
    """A pointed ear with a rounded tip: a flattened cone, tilted outward."""
    bpy.ops.mesh.primitive_cone_add(vertices=24, radius1=size, radius2=size * 0.14, depth=size * 1.75, location=(0, 0, 0))
    ob = bpy.context.active_object
    ob.name = name
    for v in ob.data.vertices:
        v.co.y = v.co.y * depth - push
        # cup it: the edges curl forward, so the side shows an arc
        v.co.y -= (v.co.x / size) ** 2 * size * 0.75
        v.co.z += size * 0.875
    ob.location = base
    ob.rotation_mode = 'XYZ'
    ob.rotation_euler = (math.radians(-6), s * math.radians(-34), s * math.radians(28))
    return finish(ob, material, bone, 2)


# —— Head: huge and round, with puffy cheeks ——
HC = Vector((0, 0, 2.12))
ball('Head', HC, (1.15, 0.97, 0.93), HEADFUR, 'head', seg=48, level=2)
ball('Cheeks', HC + Vector((0, -0.1, -0.3)), (1.13, 0.86, 0.56), HEADFUR, 'head', seg=40, level=2)
for s in (-1, 1):
    side = 'L' if s < 0 else 'R'
    # white tufts down the sides of the face, below the ears
    ball('Tuft.' + side, HC + Vector((s * 1.02, 0.12, -0.08)), (0.15, 0.44, 0.56), WHITE, 'head', rot=(0, s * math.radians(-6), s * math.radians(10)), level=2)
    ball('TuftLow.' + side, HC + Vector((s * 0.97, -0.02, -0.42)), (0.12, 0.32, 0.28), WHITE, 'head', rot=(0, s * math.radians(-20), 0), level=2)
    ball('Brow.' + side, HC + Vector((s * 0.37, -0.9, 0.42)), (0.13, 0.05, 0.06), WHITE, 'head', rot=(0, s * math.radians(14), 0))
    # ears: thick white rim, orange inside in front
    eb = HC + Vector((s * 0.84, 0.04, 0.42))
    ear('EarRim.' + side, eb, s, WHITE, 'ear.' + side, 0.6, 0.55)
    ear('EarIn.' + side, eb + Vector((s * -0.05, 0, 0.07)), s, EARIN, 'ear.' + side, 0.4, 0.4, push=0.16)
    # eyes: dark lid ring, white, big amber iris, pupil, square-ish highlight
    e = HC + Vector((s * 0.43, -0.82, -0.02))
    ball('Lid.' + side, e + Vector((0, 0.03, 0)), (0.3, 0.17, 0.335), LID, 'eye.' + side, level=2)
    ball('Eye.' + side, e + Vector((0, -0.005, 0)), (0.27, 0.17, 0.3), SCLERA, 'eye.' + side, level=2)
    ball('Iris.' + side, e + Vector((s * -0.04, -0.11, 0.02)), (0.21, 0.1, 0.225), IRIS, 'eye.' + side, level=2)
    ball('Pupil.' + side, e + Vector((s * -0.04, -0.16, 0.02)), (0.13, 0.07, 0.14), PUPIL, 'eye.' + side, level=2)
    ball('Shine.' + side, e + Vector((s * -0.05 + 0.065, -0.235, 0.07)), (0.05, 0.02, 0.055), SHINE, 'eye.' + side, level=0)
# muzzle (small, just around the nose), nose, and the wide open smile under it
ball('Muzzle', HC + Vector((0, -0.95, -0.25)), (0.24, 0.15, 0.17), WHITE, 'head', seg=32, level=2)
ball('Nose', HC + Vector((0, -1.09, -0.19)), (0.135, 0.075, 0.09), NOSE, 'head', level=2)
ball('Mouth', HC + Vector((0, -0.93, -0.46)), (0.36, 0.1, 0.11), MOUTH, 'mouth', level=2)
ball('Teeth', HC + Vector((0, -1.02, -0.43)), (0.28, 0.035, 0.035), TEETH, 'mouth', level=1)
ball('Tongue', HC + Vector((0, -0.95, -0.545)), (0.13, 0.05, 0.03), TONGUE, 'mouth', level=1)

# —— Body: small, pear-shaped, tucked under the head ——
def body_r(t):
    # pear: wide at the hips, narrow at the chest
    return 0.55 + 0.09 * math.sin(math.pi * min(1.0, t * 1.5)) - 0.13 * t


body = tube('Body', lambda t: Vector((0, 0.02, 0.6 + 1.0 * t)), body_r, lambda t: 0, sides=32, rings=24)
body.scale = (1.0, 0.9, 1.0)
body.data.materials.append(ORANGE)
PARTS.append((body, 'body'))
ball('Belly', (0, -0.1, 0.92), (0.53, 0.44, 0.46), ORANGE, 'body', seg=32, level=2)
ball('Rump', (0, 0.1, 0.74), (0.56, 0.44, 0.32), ORANGE, 'body', seg=32, level=2)

FINGERS = []  # (bone, root, direction, length, radius, side, palm normal)
HANDS = {}  # side -> (wrist, end, palm normal)
for s in (-1, 1):
    side = 'L' if s < 0 else 'R'
    # arms (down and a little out at rest), paws with a pad
    sh = Vector((s * 0.47, -0.08, 1.42))
    paw = Vector((s * 1.12, -0.26, 0.86))
    limb('Arm.' + side, sh, paw, 0.17, 0.14, ORANGE, 'arm.' + side)
    ball('Paw.' + side, paw + Vector((s * 0.02, -0.01, -0.03)), (0.175, 0.16, 0.18), ORANGE, 'hand.' + side, level=2)
    d = (paw - sh).normalized()
    n = (Vector((0, -1, 0)) - d * d.dot(Vector((0, -1, 0)))).normalized()  # palm faces the camera
    u = d.cross(n).normalized()
    if u.x * s < 0:
        u = -u  # u points to the outer side, where the thumb is
    pc = paw + Vector((s * 0.02, -0.01, -0.03))
    ball('Pad.' + side, pc + n * 0.135 - d * 0.02, (0.06, 0.06, 0.025), PAD, 'hand.' + side, level=1,
         rot=n.to_track_quat('Z', 'Y').to_euler())
    for i, (off, fan, ln, r) in enumerate(((-0.09, -0.5, 0.1, 0.056), (-0.02, -0.12, 0.12, 0.06), (0.06, 0.25, 0.11, 0.058))):
        root = pc + d * 0.1 + u * off + n * 0.03
        dirn = (d + u * fan * 0.5).normalized()
        FINGERS.append(('finger.%s.%d' % (side, i + 1), root, dirn, ln, r, side, n))
    HANDS[side] = (pc - d * 0.06, pc + d * 0.12, n)
    root = pc + u * 0.12 + n * 0.06 + d * 0.01
    dirn = (u * 0.85 + d * 0.35 + n * 0.25).normalized()
    FINGERS.append(('thumb.' + side, root, dirn, 0.09, 0.058, side, n))
    # short thick legs, round feet with dark soles
    hip = Vector((s * 0.3, 0.0, 0.62))
    ank = Vector((s * 0.44, -0.05, 0.16))
    limb('Leg.' + side, hip, ank, 0.21, 0.2, ORANGE, 'leg.' + side)
    ball('Foot.' + side, ank + Vector((s * 0.03, -0.06, -0.06)), (0.22, 0.27, 0.12), ORANGE, 'leg.' + side, rot=(0, 0, s * math.radians(22)), level=2)
    ball('Sole.' + side, ank + Vector((s * 0.03, -0.06, -0.125)), (0.215, 0.265, 0.055), SOLE, 'leg.' + side, rot=(0, 0, s * math.radians(22)), level=2)

for name, root, dirn, ln, r, side, n in FINGERS:
    ob = ball(name.capitalize(), root + dirn * ln * 0.5, (r, ln * 0.5 + r * 0.6, r), ORANGE, name, level=2)
    ob.rotation_mode = 'QUATERNION'
    ob.rotation_quaternion = Vector((0, 1, 0)).rotation_difference(dirn)

# —— Tail: thick, curling up, with bold dark rings and a dark tip ——
TAIL = [Vector((0.04, 0.38, 0.62)), Vector((0.2, 0.9, 0.5)), Vector((0.38, 1.32, 0.55)), Vector((0.5, 1.62, 0.74)), Vector((0.55, 1.78, 1.02))]


def spline(t):
    n = len(TAIL) - 1
    f = min(max(t, 0.0) * n, n - 1e-6)
    i = int(f)
    u = f - i
    p0 = TAIL[max(i - 1, 0)]
    p1, p2 = TAIL[i], TAIL[i + 1]
    p3 = TAIL[min(i + 2, n)]
    return 0.5 * ((2 * p1) + (-p0 + p2) * u + (2 * p0 - 5 * p1 + 4 * p2 - p3) * u * u + (-p0 + 3 * p1 - 3 * p2 + p3) * u * u * u)


BANDS = [0.0, 0.24, 0.36, 0.48, 0.6, 0.72, 0.86]  # orange / dark rings, a big dark tip
tail_ob = tube('Tail', spline, lambda t: 0.22 + 0.14 * math.sin(math.pi * min(1.0, t * 1.05)) + 0.03 * t,
               lambda t: (sum(1 for b in BANDS if t >= b) - 1) % 2, sides=28, rings=80)
tail_ob.data.materials.append(ORANGE)
tail_ob.data.materials.append(RING)
for b_i in range(4):
    tail_ob.vertex_groups.new(name='tail.%d' % (b_i + 1))
samples = [spline(j / 100) for j in range(101)]
for v in tail_ob.data.vertices:
    bt = min(range(101), key=lambda j: (samples[j] - v.co).length) / 100
    f = bt * 4 - 0.5
    for b_i in range(4):
        wgt = max(0.0, 1 - abs(f - b_i))
        if (b_i == 0 and f < 0) or (b_i == 3 and f > 3):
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
bone('head', (0, 0, 1.4), (0, 0, 2.6), 'body')
for s in (-1, 1):
    side = 'L' if s < 0 else 'R'
    bone('ear.' + side, HC + Vector((s * 0.84, 0.04, 0.42)), HC + Vector((s * 1.25, 0.04, 1.15)), 'head')
    e = HC + Vector((s * 0.43, -0.82, -0.02))
    bone('eye.' + side, e - Vector((0, 0, 0.3)), e + Vector((0, 0, 0.3)), 'head')
    bone('arm.' + side, (s * 0.47, -0.08, 1.42), (s * 1.12, -0.26, 0.86), 'body')
    bone('hand.' + side, HANDS[side][0], HANDS[side][1], 'arm.' + side)
    bone('leg.' + side, (s * 0.3, 0.0, 0.62), (s * 0.44, -0.05, 0.16), 'root')
bone('mouth', HC + Vector((0, -0.95, -0.58)), HC + Vector((0, -0.95, -0.36)), 'head')
for side, (w0, w1, n) in HANDS.items():
    eb['hand.' + side].align_roll(n)
for name, root, dirn, ln, r, side, n in FINGERS:
    fb = bone(name, root, root + dirn * ln, 'hand.' + side)
    fb.align_roll(n)  # local Z = palm side: +X rotation curls the finger in
bone('tail.1', TAIL[0], TAIL[1], 'body')
for i in range(2, 5):
    bone('tail.%d' % i, TAIL[i - 1], TAIL[i], 'tail.%d' % (i - 1))
bpy.ops.object.mode_set(mode='OBJECT')

tail_ob.parent = rig
mod = tail_ob.modifiers.new('Rig', 'ARMATURE')
mod.object = rig
tail_ob.modifiers.move(len(tail_ob.modifiers) - 1, 0)
PARTS.append((HEADSPACE, 'head'))
for ob, bn in PARTS:
    mw = ob.matrix_world.copy()
    ob.parent = rig
    ob.parent_type = 'BONE'
    ob.parent_bone = bn
    ob.matrix_world = mw

# —— Studio light like the references: soft key, fill, rim ——
engines = [e.identifier for e in bpy.types.RenderSettings.bl_rna.properties['engine'].enum_items]
sc.render.engine = 'BLENDER_EEVEE_NEXT' if 'BLENDER_EEVEE_NEXT' in engines else 'BLENDER_EEVEE'
sc.render.film_transparent = True
# Soft contact shadows, like the studio render.
for attr, val in (('use_gtao', True), ('gtao_distance', 0.6), ('use_raytracing', True), ('use_shadows', True)):
    try:
        setattr(sc.eevee, attr, val)
    except Exception:
        pass
transforms = [i.identifier for i in sc.view_settings.bl_rna.properties['view_transform'].enum_items]
sc.view_settings.view_transform = 'AgX' if 'AgX' in transforms else 'Standard'
w = bpy.data.worlds.new('W')
sc.world = w
w.use_nodes = True
w.node_tree.nodes['Background'].inputs[0].default_value = (0.75, 0.72, 0.85, 1)
w.node_tree.nodes['Background'].inputs[1].default_value = 0.6


def light(name, energy, size, loc, aim=(0, 0, 1.5)):
    ob = bpy.data.objects.new(name, bpy.data.lights.new(name, 'AREA'))
    ob.data.energy = energy
    ob.data.size = size
    ob.location = loc
    ob.rotation_mode = 'QUATERNION'
    ob.rotation_quaternion = (Vector(aim) - Vector(loc)).to_track_quat('-Z', 'Y')
    sc.collection.objects.link(ob)


light('Key', 470, 5, (-3.5, -6, 5.5))
light('Fill', 170, 6, (5, -4, 2))
light('Rim', 420, 4, (2, 6, 5))
cam = bpy.data.objects.new('PetCam', bpy.data.cameras.new('PetCam'))
sc.collection.objects.link(cam)
sc.camera = cam
cam.data.type = 'ORTHO'
cam.data.ortho_scale = 4.8
cam.location = (0, -15, 1.6)
cam.rotation_euler = (math.radians(90), 0, 0)

bpy.ops.wm.save_as_mainfile(filepath=os.path.join(OUT, 'momo_standing.blend'))

sc.render.resolution_x = sc.render.resolution_y = 1024
for name, turn in (('front', 0), ('side', -90)):
    rig.rotation_euler = (0, 0, math.radians(turn))
    sc.render.filepath = os.path.join(OUT, 'preview_%s.png' % name)
    bpy.ops.render.render(write_still=True)
rig.rotation_euler = (0, 0, 0)
print('built')
