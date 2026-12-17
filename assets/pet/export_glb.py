"""Exports the standing Momo (model/momo_standing.blend, from build_momo.py) as a GLB for
the live 3D pet (public/pet/momo.glb).

  blender -b --python export_glb.py -- <model dir> <out .glb>

Blender's clay shading (ambient occlusion, noise bump, the head's colour gradient) is node
work glTF can't carry, so it is flattened here: every material gets its plain colour, and
the head's light-crown-to-rosy-jowl gradient is baked into the head's vertex colours.
"""
import bpy, sys, os
from mathutils import Vector

argv = sys.argv[sys.argv.index('--') + 1:]
SRC, OUT = argv[0], argv[1]
bpy.ops.wm.open_mainfile(filepath=os.path.join(SRC, 'momo_standing.blend'))


def flat_colour(m):
    nt = m.node_tree
    b = nt.nodes.get('Principled BSDF')
    if b is None:
        return None
    col = tuple(b.inputs['Base Color'].default_value)
    for n in nt.nodes:
        if n.bl_idname == 'ShaderNodeMix' and n.data_type == 'RGBA':
            if n.inputs['B'].is_linked:
                ramp = n.inputs['B'].links[0].from_node
                els = ramp.color_ramp.elements
                col = tuple(sorted(els, key=lambda e: abs(e.position - 0.5))[0].color)
            else:
                col = tuple(n.inputs['B'].default_value)
    for inp in ('Base Color', 'Normal'):
        for l in list(b.inputs[inp].links):
            nt.links.remove(l)
    b.inputs['Base Color'].default_value = col
    return col


for m in bpy.data.materials:
    if m.use_nodes:
        flat_colour(m)

# —— Head gradient → vertex colours (same formula as build_momo.clay(space=…)) ——
space = bpy.data.objects.get('HeadSpace')
head_mat = bpy.data.materials.get('HeadFur')
if space and head_mat:
    stops = [(0.15, (0.66, 0.2, 0.09)), (0.5, tuple(head_mat.node_tree.nodes['Principled BSDF'].inputs['Base Color'].default_value)[:3]), (0.95, (0.34, 0.032, 0.022))]

    def ramp(f):
        if f <= stops[0][0]:
            return stops[0][1]
        for (a, ca), (b, cb) in zip(stops, stops[1:]):
            if f <= b:
                k = (f - a) / (b - a)
                return tuple(x + (y - x) * k for x, y in zip(ca, cb))
        return stops[-1][1]

    inv = space.matrix_world.inverted()
    for ob in bpy.data.objects:
        if ob.type != 'MESH' or not ob.data.materials or ob.data.materials[0] != head_mat:
            continue
        me = ob.data
        attr = me.color_attributes.new('Col', 'FLOAT_COLOR', 'POINT')
        for v in me.vertices:
            p = inv @ (ob.matrix_world @ v.co)
            f = p.z * -0.5 + 0.45 + abs(p.x) * 0.28
            attr.data[v.index].color = (*ramp(f), 1.0)
        nt = head_mat.node_tree
        vc = nt.nodes.new('ShaderNodeVertexColor')
        vc.layer_name = 'Col'
        nt.links.new(vc.outputs['Color'], nt.nodes['Principled BSDF'].inputs['Base Color'])

# Lighter mesh: one level of smoothing is plenty at pet size (three.js smooths the shading).
for ob in bpy.data.objects:
    for md in getattr(ob, 'modifiers', []):
        if md.type == 'SUBSURF':
            md.levels = min(md.levels, 1)

# Only Momo: no camera, lights, helper empties.
for ob in list(bpy.data.objects):
    if ob.type in ('CAMERA', 'LIGHT') or ob.name == 'HeadSpace':
        bpy.data.objects.remove(ob)

os.makedirs(os.path.dirname(OUT), exist_ok=True)
bpy.ops.export_scene.gltf(
    filepath=OUT,
    export_format='GLB',
    export_apply=True,
    export_yup=True,
    export_skins=True,
    export_animations=False,
    export_cameras=False,
    export_lights=False,
    export_vertex_color='ACTIVE',
)
print('exported', OUT)
