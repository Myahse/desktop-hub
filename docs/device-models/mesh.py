# a ready-made 3D model (FBX or GLB) in the same light: mesh.py -- <file> <out.png> <px> <dark 0/1> rx ry rz [rx ry rz ...]
import sys,os
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from kit import *
from mathutils import Vector
def plain(ms):       # PLAIN=x,y,radius: raised letters on top of it, smoothed away (a curved lid is fitted around them)
    import numpy as np
    x,y,R=[float(v) for v in os.environ['PLAIN'].split(',')]
    for o in ms:
        n=len(o.data.vertices);v=np.empty(n*3,np.float32);o.data.vertices.foreach_get('co',v);w=np.array(o.matrix_world);q=np.c_[v.reshape(-1,3),np.ones(n)]@w.T
        u,t,h=q[:,0]-x,q[:,1]-y,q[:,2];r2=np.hypot(u,t);c=(np.floor(u/.03).astype(int)+500)*1000+np.floor(t/.03).astype(int)+500;mx_=np.full(c.max()+1,-9.);np.maximum.at(mx_,c,h);top=h>mx_[c]-.05
        f=lambda u,t:np.c_[np.ones(len(u)),u,t,u*u,t*t,u*t,(u*u+t*t)**2]
        ring=top&(r2>R*1.05)&(r2<R*1.5);k=np.linalg.lstsq(f(u[ring],t[ring]),h[ring],rcond=None)[0]
        for _ in range(3): good=np.abs(f(u[ring],t[ring])@k-h[ring])<.004;ix=np.nonzero(ring)[0][good];k=np.linalg.lstsq(f(u[ix],t[ix]),h[ix],rcond=None)[0]
        i=top&(r2<R);q[i,2]=(f(u,t)@k)[i];print('PLAIN',int(i.sum()),int(ring.sum()))
        o.data.vertices.foreach_set('co',(q@np.linalg.inv(w).T)[:,:3].astype(np.float32).ravel());o.data.update()
        # (the file brings its own shading: the fitted lid's instead, there)
        m=len(o.data.loops);li=np.empty(m,np.int32);o.data.loops.foreach_get('vertex_index',li);cn=np.empty(m*3,np.float32);o.data.corner_normals.foreach_get('vector',cn);cn=cn.reshape(-1,3)
        hu=k[1]+2*k[3]*u+k[5]*t+4*k[6]*u*(u*u+t*t);ht=k[2]+2*k[4]*t+k[5]*u+4*k[6]*t*(u*u+t*t);nw=np.c_[-hu,-ht,np.ones(n)]@w[:3,:3];nw/=np.linalg.norm(nw,axis=1)[:,None]
        soft=np.where(i,np.clip((R-r2)/(R*.2),0,1),0);sl=soft[li][:,None];cn=cn*(1-sl)+nw[li]*sl;cn/=np.maximum(np.linalg.norm(cn,axis=1),1e-6)[:,None];o.data.normals_split_custom_set(cn.tolist())
        g_=o.data.attributes.new('plain','FLOAT','POINT');g_.data.foreach_set('value',soft.astype(np.float32))
        t_=o.data.materials[0].node_tree;b_=t_.nodes['Principled BSDF'];at=t_.nodes.new('ShaderNodeAttribute');at.attribute_name='plain'
        for name,col in (('Base Color',None),('Roughness',.45),('Metallic',0)):
            l=b_.inputs[name].links[0];src_=l.from_socket;mx=t_.nodes.new('ShaderNodeMix');mx.data_type='RGBA'
            A,B2=[c for c in mx.inputs if c.type=='RGBA'];t_.links.new(at.outputs['Fac'],mx.inputs[0]);t_.links.new(src_,A);B2.default_value=(*hx('363a3f')[:3],1) if col is None else (col,col,col,1)
            t_.links.new([c for c in mx.outputs if c.type=='RGBA'][0],b_.inputs[name])
        if b_.inputs['Normal'].links:
            nm=b_.inputs['Normal'].links[0].from_node;inv=t_.nodes.new('ShaderNodeMath');inv.operation='SUBTRACT';inv.inputs[0].default_value=1;t_.links.new(at.outputs['Fac'],inv.inputs[1]);t_.links.new(inv.outputs[0],nm.inputs['Strength'])
def paint(ms):       # PAINT=x,z1,z2: letters printed on both outer sides (beyond x, between z1 and z2), painted over in the colour around them
    import numpy as np
    x,z1,z2=[float(v) for v in os.environ['PAINT'].split(',')]
    for o in ms:
        me=o.data;n=len(me.vertices);v=np.empty(n*3,np.float32);me.vertices.foreach_get('co',v);q=np.c_[v.reshape(-1,3),np.ones(n)]@np.array(o.matrix_world).T
        e=.03;i=np.clip((abs(q[:,0])-x)/e,0,1)*np.clip((q[:,2]-z1)/e,0,1)*np.clip((z2-q[:,2])/e,0,1)
        t=me.materials[0].node_tree;b=t.nodes['Principled BSDF'];m=len(me.loops);li=np.empty(m,np.int32);me.loops.foreach_get('vertex_index',li);uv=np.empty(m*2,np.float32);me.uv_layers.active.uv.foreach_get('vector',uv);uv=uv.reshape(-1,2)[i[li]>.9]
        me.attributes.new('paint','FLOAT','POINT').data.foreach_set('value',i.astype(np.float32));at=t.nodes.new('ShaderNodeAttribute');at.attribute_name='paint';print('PAINT',int((i>0).sum()))
        for name in ('Base Color','Roughness','Metallic'):
            l=b.inputs[name].links[0];im=l.from_node.image;w,h=im.size;px=np.empty(w*h*4,np.float32);im.pixels.foreach_get(px);c=np.median(px.reshape(h,w,4)[(uv[:,1]%1*h).astype(int)%h,(uv[:,0]%1*w).astype(int)%w],axis=0)[:3]
            if name=='Base Color': c=np.where(c<=.04045,c/12.92,((c+.055)/1.055)**2.4)
            src=l.from_socket;mx=t.nodes.new('ShaderNodeMix');mx.data_type='RGBA';A,B2=[k for k in mx.inputs if k.type=='RGBA'];t.links.new(at.outputs['Fac'],mx.inputs[0]);t.links.new(src,A);B2.default_value=(*[float(k) for k in c],1);t.links.new([k for k in mx.outputs if k.type=='RGBA'][0],b.inputs[name])
        nm=b.inputs['Normal'].links[0].from_node;sb=t.nodes.new('ShaderNodeMath');sb.operation='SUBTRACT';sb.inputs[0].default_value=1;t.links.new(at.outputs['Fac'],sb.inputs[1]);t.links.new(sb.outputs[0],nm.inputs['Strength'])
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
        if os.environ.get('TINT'):       # TINT=1f2a44,15171b: another colour for what is white, and for what is grey (the tips)
            import numpy as np
            im=c.image;v=np.empty(len(im.pixels),np.float32);im.pixels.foreach_get(v);v=v.reshape(-1,4);l=v[:,:3].mean(1)
            body,tip=[np.array([int(h[i:i+2],16)/255 for i in (0,2,4)]) for h in os.environ['TINT'].split(',')]
            f=np.clip((l-.66)/.12,0,1)[:,None];v[:,:3]=np.clip((body*f+tip*(1-f))*np.where(f>.5,l[:,None]/.9,np.maximum(l[:,None],.25)/.58),0,1)
            n_=bpy.data.images.new('tint',*im.size);n_.pixels.foreach_set(v.ravel());n_.update();n_.pack();c.image=n_
        for e,k in (('_metallic','Metallic'),('_roughness','Roughness')):
            i=tex_(e,False)
            if i: t.links.new(i.outputs[0],b.inputs[k])
        i=tex_('_normal',False)
        if i: nm=t.nodes.new('ShaderNodeNormalMap');t.links.new(i.outputs[0],nm.inputs['Color']);t.links.new(nm.outputs[0],b.inputs['Normal'])
        for o in ms: o.data.materials.clear();o.data.materials.append(m)
    bpy.context.view_layer.update()
    P=[o.matrix_world@Vector(c) for o in ms for c in o.bound_box];lo=Vector([min(p[i] for p in P) for i in range(3)]);hi=Vector([max(p[i] for p in P) for i in range(3)])
    if os.environ.get('PLAIN'): plain(ms)
    if os.environ.get('PAINT'): paint(ms)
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
