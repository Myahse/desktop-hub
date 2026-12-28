# a ready-made 3D model (FBX or GLB) in the same light: mesh.py -- <file> <out.png> <px> <dark 0/1> rx ry rz [rx ry rz ...]
import sys,os
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from kit import *
from mathutils import Vector
a=sys.argv[sys.argv.index('--')+1:];src,out,px,dark=a[0],a[1],int(a[2]),a[3]=='1';ang=[float(v) for v in a[4:]]
for n in range(0,len(ang),3):
    r=fresh();bpy.context.preferences.filepaths.use_scripts_auto_execute=False
    (bpy.ops.import_scene.fbx if src.lower().endswith('fbx') else bpy.ops.import_scene.gltf)(filepath=src)
    ms=[o for o in bpy.context.scene.objects if o.type=='MESH'];d=os.path.dirname(src);fs=os.listdir(d)
    if src.lower().endswith('fbx'):
        m=bpy.data.materials.new('x');m.use_nodes=True;t=m.node_tree;b=t.nodes['Principled BSDF']
        def tex_(end,col):
            f=[f for f in fs if f.endswith(end+'.png')]
            if not f: return None
            i=t.nodes.new('ShaderNodeTexImage');i.image=bpy.data.images.load(os.path.join(d,f[0]))
            if not col: i.image.colorspace_settings.name='Non-Color'
            return i
        c=tex_('_texture',True);t.links.new(c.outputs[0],b.inputs['Base Color'])
        for e,k in (('_metallic','Metallic'),('_roughness','Roughness')):
            i=tex_(e,False)
            if i: t.links.new(i.outputs[0],b.inputs[k])
        i=tex_('_normal',False)
        if i: nm=t.nodes.new('ShaderNodeNormalMap');t.links.new(i.outputs[0],nm.inputs['Color']);t.links.new(nm.outputs[0],b.inputs['Normal'])
        for o in ms: o.data.materials.clear();o.data.materials.append(m)
    bpy.context.view_layer.update()
    P=[o.matrix_world@Vector(c) for o in ms for c in o.bound_box];lo=Vector([min(p[i] for p in P) for i in range(3)]);hi=Vector([max(p[i] for p in P) for i in range(3)])
    print('SIZE',tuple(round(v,3) for v in hi-lo),sum(len(o.data.polygons) for o in ms))
    g=bpy.data.objects.new('g',None);bpy.context.collection.objects.link(g);g.parent=r;k=10/max(hi-lo)
    top=[o for o in bpy.context.scene.objects if o.parent is None and o not in (r,)]
    for o in top:
        w=o.matrix_world.copy();o.parent=g;o.matrix_world=w
    g.scale=(k,)*3;g.location=-(lo+hi)/2*k
    if os.environ.get('COVER'):      # x,z,radius: a plain button over a maker's mark
        x,z,R=[float(v) for v in os.environ['COVER'].split(',')];bpy.context.view_layer.update()
        hit=[]
        dg=bpy.context.evaluated_depsgraph_get()
        for i in range(-2,3):
            ok,p,*_=bpy.context.scene.ray_cast(dg,Vector((x+i*R*.45,-20,z)),Vector((0,1,0)))
            if ok: hit.append(p.y)
        y=min(hit);print('COVER',hit);solid(lambda p:cyl(p,(x,y+.06,z),R,.12,.05),(x-R-.1,y-.2,z-R-.1),(x+R+.1,y+.3,z+R+.1),mat('cov',hx('222327'),.42),90,None,r)
    shoot(r,out.replace('.png',f'_{n//3}.png') if len(ang)>3 else out,12.2,ang[n:n+3],6,px,dark)
