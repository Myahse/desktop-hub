import bpy, numpy as np, math, sys, os
import openvdb as vdb
V=lambda *a: np.array(a,dtype=np.float32)
def ln(*v): return np.sqrt(sum(a*a for a in v))
def smin(a,b,k):
    h=np.clip(.5+.5*(b-a)/k,0,1); return b*(1-h)+a*h-k*h*(1-h)
def smax(a,b,k): return -smin(-a,-b,k)
def step(a,b,x):
    t=np.clip((x-a)/(b-a),0,1); return t*t*(3-2*t)
def ell(p,c,r):
    x,y,z=[(p[i]-c[i])/r[i] for i in range(3)]; k0=ln(x,y,z); k1=ln(x/r[0],y/r[1],z/r[2]); return k0*(k0-1)/np.maximum(k1,1e-6)
def box(p,c,h,r):
    q=[np.abs(p[i]-c[i])-h[i]+r for i in range(3)]
    return ln(*[np.maximum(a,0) for a in q])+np.minimum(np.maximum(np.maximum(q[0],q[1]),q[2]),0)-r
def rect2(x,z,hx,hz,r):
    a=np.abs(x)-hx+r;b=np.abs(z)-hz+r
    return ln(np.maximum(a,0),np.maximum(b,0))+np.minimum(np.maximum(a,b),0)-r
def ext(d,y,h,r):
    "a flat shape d(x,z) with thickness 2h along y, edges rounded by r"
    a=d+r;b=np.abs(y)-h+r
    return ln(np.maximum(a,0),np.maximum(b,0))+np.minimum(np.maximum(a,b),0)-r
def cap(p,a,b,ra,rb=None,sy=1.):
    rb=ra if rb is None else rb
    P=[p[0]-a[0],(p[1]-a[1])/sy,p[2]-a[2]];B=[b[0]-a[0],(b[1]-a[1])/sy,b[2]-a[2]]
    h=np.clip(sum(P[i]*B[i] for i in range(3))/sum(q*q for q in B),0,1)
    return (ln(*[P[i]-B[i]*h for i in range(3)])-(ra+(rb-ra)*h))*min(1,sy)
def cyl(p,c,r,h,rd=.05):
    "axis along y"
    return ext(ln(p[0]-c[0],p[2]-c[2])-r,p[1]-c[1],h,rd)
def along(p,o,d):
    "coordinates (distance along d, distance from the axis)"
    d=np.array(d,float);d/=np.linalg.norm(d)
    q=[p[i]-o[i] for i in range(3)];t=sum(q[i]*d[i] for i in range(3))
    return t,np.sqrt(np.maximum(sum(a*a for a in q)-t*t,0))
def mir(p): return (np.abs(p[0]),p[1],p[2])
def surf(f,x,z,y0=-8.,y1=4.):
    ys=np.linspace(y0,y1,4000,dtype=np.float32);d=f((np.full_like(ys,x),ys,np.full_like(ys,z)))
    i=np.argmax(d<0);return float(ys[i])
def tex(*c): return tuple(((v/255)**2.2) for v in c)
def hx(s): return tex(int(s[0:2],16),int(s[2:4],16),int(s[4:6],16))
mats={}
def mat(name,col=None,rough=.3,metal=0.,coat=0.,emit=None,trans=0.,sss=0.):
    m=bpy.data.materials.new(name);m.use_nodes=True;b=m.node_tree.nodes['Principled BSDF']
    b.inputs['Roughness'].default_value=rough;b.inputs['Metallic'].default_value=metal;b.inputs['Coat Weight'].default_value=coat;b.inputs['Coat Roughness'].default_value=.06
    if trans: b.inputs['Transmission Weight'].default_value=trans
    if sss: b.inputs['Subsurface Weight'].default_value=sss; b.inputs['Subsurface Radius'].default_value=(.3,.3,.3)
    if col: b.inputs['Base Color'].default_value=(*col,1)
    else:
        a=m.node_tree.nodes.new('ShaderNodeVertexColor');a.layer_name='c';m.node_tree.links.new(a.outputs['Color'],b.inputs['Base Color'])
    if emit: b.inputs['Emission Color'].default_value=(*emit[0],1);b.inputs['Emission Strength'].default_value=emit[1]
    return m
def solid(f,lo,hi,m,n=170,col=None,root=None):
    lo=np.array(lo,np.float32);hi=np.array(hi,np.float32);h=float((hi-lo).max()/n)
    ax=[np.arange(lo[i]-2*h,hi[i]+2.5*h,h,dtype=np.float32) for i in range(3)]
    p=np.meshgrid(*ax,indexing='ij',sparse=True)
    d=np.broadcast_to(f(tuple(p)),tuple(len(a) for a in ax)).astype(np.float32)
    g=vdb.FloatGrid(background=float(3*h));g.copyFromArray(np.clip(np.ascontiguousarray(d),-3*h,3*h));g.gridClass=vdb.GridClass.LEVEL_SET
    pts,q=g.convertToQuads(0.0)
    if len(pts)==0: print('EMPTY',m.name);return
    pts=pts*h+np.array([a[0] for a in ax])
    me=bpy.data.meshes.new('m');me.from_pydata(pts.tolist(),[],q[:,::-1].tolist());me.shade_smooth()
    if col is not None:
        c=np.ones((len(pts),4),np.float32);c[:,:3]=col((pts[:,0],pts[:,1],pts[:,2]))
        me.color_attributes.new('c','FLOAT_COLOR','POINT').data.foreach_set('color',c.ravel())
    me.update();o=bpy.data.objects.new('o',me);o.data.materials.append(m);bpy.context.collection.objects.link(o)
    o.parent=root;return o
def mix(a,b,t): t=np.asarray(t)[:,None];return np.array(a)*(1-t)+np.array(b)*t
def fresh():
    bpy.ops.wm.read_factory_settings(use_empty=True);s=bpy.context.scene
    s.render.engine='CYCLES';pr=bpy.context.preferences.addons['cycles'].preferences;pr.compute_device_type='OPTIX';pr.get_devices()
    for d in pr.devices: d.use=d.type=='OPTIX'
    s.cycles.device='GPU';s.cycles.samples=128;s.cycles.use_denoising=True;s.render.film_transparent=True;s.view_settings.view_transform='Standard'
    r=bpy.data.objects.new('root',None);bpy.context.collection.objects.link(r);return r
def light(loc,size,power,col=(1,1,1),sy=None):
    l=bpy.data.lights.new('l','AREA');l.energy=power;l.size=size;l.color=col
    if sy: l.shape='RECTANGLE';l.size_y=sy
    o=bpy.data.objects.new('l',l);o.location=loc;bpy.context.collection.objects.link(o)
    from mathutils import Vector
    o.rotation_euler=(-Vector(loc)).to_track_quat('-Z','Y').to_euler();o.visible_camera=False;return o
def shoot(root,out,size,rot=(0,0,0),elev=8,px=480,dark=False,frames=None):
    s=bpy.context.scene
    root.rotation_euler=[math.radians(a) for a in rot]
    from mathutils import Vector
    w=bpy.data.worlds.new('w');s.world=w;w.use_nodes=True
    b=w.node_tree.nodes['Background'];b.inputs[0].default_value=(1,1,1,1);b.inputs[1].default_value=.55 if not dark else .3
    k=size
    light((-1.1*k,-1.5*k,1.5*k),1.2*k,(19 if not dark else 40)*k*k)
    light((1.6*k,-.7*k,.7*k),.5*k,(8 if not dark else 26)*k*k,sy=2*k)
    light((-1.5*k,.9*k,.2*k),.5*k,(8 if not dark else 40)*k*k,sy=2*k)
    light((.4*k,1.*k,1.7*k),1.*k,(5 if not dark else 26)*k*k)
    c=bpy.data.cameras.new('c');c.type='PERSP';c.lens=135;c.sensor_width=36
    d=size/(36/135);o=bpy.data.objects.new('c',c);e=math.radians(elev);o.location=(0,-d*math.cos(e),d*math.sin(e))
    o.rotation_euler=(-o.location).to_track_quat('-Z','Y').to_euler();bpy.context.collection.objects.link(o);s.camera=o
    s.render.resolution_x=s.render.resolution_y=px;s.render.image_settings.file_format='PNG';s.render.image_settings.color_mode='RGBA'
    s.render.filepath=out;bpy.ops.render.render(write_still=True)
