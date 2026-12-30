"""Pictures of the character: blender -b --factory-startup -P look.py -- out.png [face]"""
import bpy, os, sys, math
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import character as C
from mathutils import Vector, Matrix
out = sys.argv[sys.argv.index('--') + 1]
bpy.ops.wm.read_factory_settings(use_empty=True)
bones, pieces = C.build()
B = lambda v: Vector((v[0], -v[2], v[1]))
lin = lambda x: x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4
mats = {}
def mat(flat):
    if flat in mats: return mats[flat]
    m = bpy.data.materials.new('m'); m.use_nodes = True; nt = m.node_tree; b = nt.nodes['Principled BSDF']; a = nt.nodes.new('ShaderNodeVertexColor'); a.layer_name = 'Col'
    nt.links.new(a.outputs[0], b.inputs['Base Color']); b.inputs['Roughness'].default_value = 0.65
    if flat: nt.links.new(a.outputs[0], b.inputs['Emission Color']); b.inputs['Emission Strength'].default_value = 0.35; nt.links.new(a.outputs[1], b.inputs['Alpha'])
    mats[flat] = m; return m
# expressions: size of a bone's patch (x, y), and turn
FACES = {
    'open': {'arc': 0, 'mouth': 0, 'line': 0, 'lid': 0.0, 'blush': 0.8},
    'happy': {'eye': 0, 'lid': 0, 'lash': 0, 'mouth': 0, 'line': 0, 'blush': 1.1},
    'bored': {'arc': 0, 'mouth': 0, 'smile': 0, 'lid': 0.46, 'blush': 0.6},
    'wow': {'arc': 0, 'smile': 0, 'line': 0, 'lid': 0, 'blush': 0.8},
}
def posed(q, bn, face):
    n = bn.split('.')[0]; f = FACES[face]
    s = -1 if bn.endswith('.L') else 1; cut = C.EY + C.EH - f.get('lid', 0) * 2 * C.EH
    if n == 'lash':
        return q + Vector((0, -f.get('lid', 0) * 2 * C.EH, 0))
    if n == 'eye' and f.get('eye', 1):
        return Vector((q.x, min(q.y, cut + 0.02), q.z))
    if n in ('eye', 'lid', 'arc', 'brow', 'blush', 'smile', 'mouth', 'line'):
        k = f.get(n, 1); pv = bones[bn][1]; d = q - pv; return pv + (Vector((d.x, d.y * k, d.z)) if n == 'lid' and k > 0 else d * k)
    return q
sc = bpy.context.scene
def make(face, x):
    for p in pieces:
        if p['part'] not in (None, '+ears.panda'): continue
        P = [posed(q, b[0][1], face) + Vector((x, 0, 0)) for q, b in zip(p['P'], p['bones'])]
        if p['name'] in ('eye', 'lid', 'arc', 'smile', 'mouth', 'line', 'lash') and max((a - P[0]).length for a in P) < 1e-5: continue
        me = bpy.data.meshes.new(p['name']); me.from_pydata([B(q) for q in P], [], p['F']); a = me.color_attributes.new('Col', 'FLOAT_COLOR', 'POINT')
        for i, c in enumerate(p['col']): a.data[i].color = (*[lin(v) for v in c[:3]], c[3] if len(c) > 3 else 1)
        for f in me.polygons: f.use_smooth = True
        me.materials.append(mat(p['flat'])); sc.collection.objects.link(bpy.data.objects.new(p['name'], me))
w = bpy.data.worlds.new('w'); sc.world = w; w.use_nodes = True; bg = w.node_tree.nodes['Background']; bg.inputs[0].default_value = (0.62, 0.56, 0.80, 1); bg.inputs[1].default_value = 0.75
def sun(r, e, c, a=0.3):
    l = bpy.data.lights.new('s', 'SUN'); l.energy = e; l.color = c; l.angle = a; o = bpy.data.objects.new('s', l); o.rotation_euler = [math.radians(v) for v in r]; sc.collection.objects.link(o)
sun((48, 0, -32), 2.6, (1, 0.94, 0.86)); sun((-60, 0, 30), 1.6, (0.75, 0.65, 1.0))
sc.view_settings.view_transform = 'Standard'; sc.render.film_transparent = True
sc.render.engine = 'CYCLES'; sc.cycles.samples = 24; sc.cycles.use_denoising = True
cam = bpy.data.objects.new('c', bpy.data.cameras.new('c')); sc.collection.objects.link(cam); sc.camera = cam; cam.data.type = 'ORTHO'
views = [('open', 0), ('open', 38), ('open', 90), ('open', 180)] if len(sys.argv) < sys.argv.index('--') + 3 else [('open', 0), ('happy', 0), ('bored', 0), ('wow', 0)]
close = len(sys.argv) >= sys.argv.index('--') + 3
last = None
for i, (f, a) in enumerate(views):
    if f != last:
        for o in [o for o in sc.objects if o.type == 'MESH']: bpy.data.objects.remove(o)
        make(f, 0); last = f
    a = math.radians(a); d = Vector((math.sin(a), 0.10, math.cos(a))); c = Vector((0.15, 0.25 if close else -0.1, 0)); cam.data.ortho_scale = 3.3 if close else 4.9
    cam.location = B(c + d * 12); cam.rotation_euler = (-B(d)).to_track_quat('-Z', 'Y').to_euler(); sc.render.resolution_x = sc.render.resolution_y = 620
    sc.render.filepath = out.replace('.png', f'{i}.png'); bpy.ops.render.render(write_still=True)
print('TRIS', sum(len(p['F']) for p in pieces), 'VERTS', sum(len(p['P']) for p in pieces))
