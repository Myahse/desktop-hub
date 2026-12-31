"""Writes art/model/figure.bin, the character and his filmed moves as src/figure.rs reads them:
blender -b --factory-startup -P to_app.py -- folder_with_clip-*.blend momo-pet/art/model

The app's axes: x to the right on the picture, y up, z towards you; K units to one of Blender's, feet at FEET.
"FIG3"; u8 bones: u8 parent (255 none), 3 f32 pivot, u8 length + name;
u8 parts: u8 length + name, u8 flat, u16 places, u32 triangles, places (3 i16 / 8192, 3 i8 normal, 4 u8 colour,
u8 shine, u8 kind, 4 u8 bones, 4 u8 shares), triangles (3 u16);
u8 clips: u8 length + name, u16 pictures (30 a second), each: 2 u8 screen shape (his right, left), every bone 9 i16 / 8192 + 3 i16 / 4096.
"""
import bpy,sys,os,struct,math
import numpy as np
from mathutils import Matrix,Vector
src,dst=sys.argv[sys.argv.index('--')+1:][:2];sys.path.insert(0,dst);sys.dont_write_bytecode=True
K,FEET=2.15,-2.2
C=Matrix(((K,0,0,0),(0,0,K,FEET),(0,-K,0,0),(0,0,0,1)));CI=C.inverted()
SHAPES=['open','arc','angry','heart','star','squint','madsquint','spiral','line','sleep','dot','bars']
srgb=lambda v:np.where(np.asarray(v)<=.0031308,np.asarray(v)*12.92,1.055*np.maximum(np.asarray(v),1e-9)**(1/2.4)-.055)
bpy.ops.wm.open_mainfile(filepath=src+'/clip-wave.blend')
arm=bpy.data.objects['Skeleton'];dep=[b.name for b in arm.data.bones]
bones=[(b.name,b.parent.name if b.parent else None,C@b.head_local) for b in arm.data.bones]
piv={n:p for n,_,p in bones}
parts={}
def add(name,flat,P,N,Cc,sh,kd,B,F):parts[name]=[flat,P,N,Cc,sh,kd,B,F]
def nrm(v):
    v=np.asarray(v,float);return v/max(1e-9,np.linalg.norm(v))
# ---- his body: one place where the picture's colour changes gets more places
o=bpy.data.objects['Momo'];me=o.data;me.calc_loop_triangles();MW=o.matrix_world
tex=[n.image for n in me.materials[0].node_tree.nodes if n.type=='TEX_IMAGE' and n.image.name=='texture_0.png'][0]
TW,TH=tex.size;px=np.array(tex.pixels[:],dtype=np.float32).reshape(TH,TW,4)[:,:,:3]
R=1;box=sum(np.roll(np.roll(px,a,0),b,1) for a in range(-R,R+1) for b in range(-R,R+1))/(2*R+1)**2
def look(uv):return box[int(uv[1]*TH)%TH,int(uv[0]*TW)%TW]
uvl=me.uv_layers[0].data;gn=[g.name for g in o.vertex_groups]
P=[np.array(MW@v.co) for v in me.vertices];Nn=[np.array(v.normal) for v in me.vertices]
B=[{gn[g.group]:g.weight for g in v.groups if g.weight>.004} for v in me.vertices]
T=[(list(t.vertices),[np.array(uvl[l].uv) for l in t.loops]) for t in me.loop_triangles]
for _ in range(2):
    cut={};ends={}
    for vs,uv in T:
        for i in range(3):
            j=(i+1)%3;e=tuple(sorted((vs[i],vs[j])));a,b,m=look(uv[i]),look(uv[j]),look((uv[i]+uv[j])/2)
            ends[e]=max(ends.get(e,0),float(np.abs(a-b).sum()+np.abs(m-(a+b)/2).sum()*2)*(np.linalg.norm(P[vs[i]]-P[vs[j]])>.012))
    for e,d in ends.items():
        if d>.55:
            a,b=e;cut[e]=len(P);P.append((P[a]+P[b])/2);Nn.append(nrm(Nn[a]+Nn[b]))
            w={k:(B[a].get(k,0)+B[b].get(k,0))/2 for k in {*B[a],*B[b]}};B.append(w)
    new=[]
    for vs,uv in T:
        m=[cut.get(tuple(sorted((vs[i],vs[(i+1)%3])))) for i in range(3)];mu=[(uv[i]+uv[(i+1)%3])/2 for i in range(3)];n=sum(x is not None for x in m)
        if n==0:new.append((vs,uv))
        elif n==3:
            new+=[([vs[0],m[0],m[2]],[uv[0],mu[0],mu[2]]),([m[0],vs[1],m[1]],[mu[0],uv[1],mu[1]]),([m[2],m[1],vs[2]],[mu[2],mu[1],uv[2]]),(m,mu)]
        else:
            r=next(i for i in range(3) if (m[i] is not None and (n==1 or m[(i+1)%3] is not None)))
            v=[vs[(r+i)%3] for i in range(3)];u=[uv[(r+i)%3] for i in range(3)];q=[m[(r+i)%3] for i in range(3)];w=[mu[(r+i)%3] for i in range(3)]
            if n==1:new+=[([v[0],q[0],v[2]],[u[0],w[0],u[2]]),([q[0],v[1],v[2]],[w[0],u[1],u[2]])]
            else:new+=[([q[0],v[1],q[1]],[w[0],u[1],w[1]]),([v[0],q[0],q[1]],[u[0],w[0],w[1]]),([v[0],q[1],v[2]],[u[0],w[1],u[2]])]
    T=new;print('CUT',len(cut),'places',len(P),'faces',len(T))
seen=[[] for _ in P]
for vs,uv in T:
    for v,u in zip(vs,uv):seen[v].append(look(u))
col=[np.median(np.array(s),axis=0) if s else np.zeros(3) for s in seen]
kinds,shine=[],[]
white,purple=[],[]
for i,c in enumerate(col):
    l=float(c@[.3,.59,.11]);sat=float(c.max()-c.min())
    if l<.24 and sat<.16:k=0;s=.55 if B[i].get('head',0)>.5 and P[i][1]<-.1 else .18
    elif l>.60:k=1;s=.06;white.append(c)
    elif sat>.16 and c[2]>c[1]*1.25:k=6;s=.12;purple.append(c)
    else:k=0;s=.1
    kinds.append(k);shine.append(int(s*255))
print('COLOUR hood',np.median(white,axis=0)*255,'purple',np.median(purple,axis=0)*255,'black',np.median([c for c,k in zip(col,kinds) if k==0],axis=0)*255)
R3=C.to_3x3()*(1/K)
V=lambda p:tuple(C@Vector(p));NV=lambda n:tuple(R3@Vector(n))
add('body',0,[V(p) for p in P],[NV(n) for n in Nn],[tuple(c)+(1,) for c in col],shine,kinds,[[(w,k) for k,w in b.items()] or [(1,'hips')] for b in B],[t[0] for t in T])
# ---- the shapes on his screen
def shape(name,ob,bone,rgb,kind,binds=None):
    m=ob.data
    if m.shape_keys:
        base=m.shape_keys.reference_key;co=[np.array(d.co) for d in base.data]
        for kb in m.shape_keys.key_blocks[1:]:co=[c+np.array(kb.data[i].co)-np.array(base.data[i].co) for i,c in enumerate(co)]
    else:co=[np.array(v.co) for v in m.vertices]
    m.calc_loop_triangles();n=len(co)
    add(name,1,[V(ob.matrix_world@Vector(c)) for c in co],[(0,0,1)]*n,[tuple(rgb)+(1,)]*n,[0]*n,[kind]*n,[[(1,binds[i] if binds else bone)] for i in range(n)],[list(t.vertices) for t in m.loop_triangles])
PINK=(.957,.690,.937)
for k in 'LR':
    for s in SHAPES:
        if s=='arc':
            ob=bpy.data.objects['Eyes'];m=ob.data;m.calc_loop_triangles();g=ob.vertex_groups[f'eye.{k}'].index
            own=[i for i,v in enumerate(m.vertices) if any(x.group==g and x.weight>.5 for x in v.groups)];at={v:i for i,v in enumerate(own)}
            add(f'+e.arc.{k}',1,[V(ob.matrix_world@m.vertices[i].co) for i in own],[(0,0,1)]*len(own),[PINK+(1,)]*len(own),[0]*len(own),[4]*len(own),[[(1,f'eye.{k}')]]*len(own),[[at[i] for i in t.vertices] for t in m.loop_triangles if all(i in at for i in t.vertices)]);continue
        ob=bpy.data.objects[f'Face {s}.{k}'];binds=None
        if s=='bars':
            xs=[v.co.x for v in ob.data.vertices];order=sorted(range(20),key=lambda i:xs[i]);binds=[None]*20
            for r,i in enumerate(order):binds[i]=f'bar{r//4}.{k}'
            m=ob.data;kb=m.shape_keys
            for j in range(5):
                own=[i for i in range(20) if binds[i]==f'bar{j}.{k}'];c=sum((Vector(kb.reference_key.data[i].co) for i in own),Vector())/len(own);bones.append((f'bar{j}.{k}',f'eye_open.{k}',C@c));piv[f'bar{j}.{k}']=C@c
        red=s in('angry','madsquint');shape(f'+e.{s}.{k}',ob,f'eye_open.{k}',(1.,.37,.45) if red else PINK,0 if red else 4,binds)
    ob=bpy.data.objects[f'Face tear.{k}'];c=sum((v.co for v in ob.data.vertices),Vector())/len(ob.data.vertices);bones.append((f'tear.{k}','head',C@c));shape(f'+e.tear.{k}',ob,f'tear.{k}',(.62,.87,1.),0)
# ---- what he holds and wears, made for the old figure: moved to where his hands and head are now
import character as Old
bones+=[('hold.R','chest',Vector((.88,-1.18,.15))),('hold.L','chest',Vector((-.88,-1.18,.15)))]
HAND=np.array([.62,-1.32,.98]);HOLD=np.array([.88,-1.18,.15])
A=lambda s,d:(np.array(s if hasattr(s,'__len__') else [s]*3,float),np.array(d,float))
MOVE={'+shades':A((1,1,1),(0,.52,0)),'+glasses':A((1,1,1),(0,.52,0)),
 '+hat':A(.86,(0,.30,-.02)),'+bow':A(.8,(.02,.32,.02)),'+crown':A(.85,(0,.24,.0)),'+cap':A(.92,(0,.17,-.06)),'+party':A(.85,(0,.24,.02)),'+flower':A(.9,(-.02,.16,.02)),'+leafhat':A(.9,(0,.14,0)),
 '+scarf':A((.78,.72,.80),(0,.16,-.02)),'+bell':A((.80,.8,.80),(0,.22,-.02)),'+tie':A(.8,(0,.12,.10)),
 '+cape':A((.72,.80,.72),(0,.10,.0)),'+pack':A((.80,.82,.80),(0,.02,.10)),'+wings':A(.8,(0,.10,.20)),
 **{k:A(1,(0,.35,-.22)) for k in('+guitar','+book','+laptop','+pad','+heart','+trophy')}}
_,old=Old.build(40)
for q in old:
    n=q['part']
    if not n or not(n in MOVE or n in('+cup','+bamboo','+lens','+balloon')):continue
    many=len(q['P']);e=parts.setdefault(n,[0,[],[],[],[],[],[],[]]);b0=len(e[1])
    if n in MOVE:
        s,d=MOVE[n];pp=[tuple(np.array(p)*s+d) for p in q['P']];bn=lambda b:[(w,'head' if k in('head','fringe') else 'chest') for w,k in b]
    else:pp=[tuple(np.array(p)-HAND+HOLD) for p in q['P']];bn=lambda b:[(1,'hold.L')]   # (his left hand is on the right of the picture)
    e[1]+=pp;e[2]+=[tuple(x) for x in q['N']];e[3]+=[tuple(c)[:3]+((c[3],) if len(c)>3 else (1,)) for c in q['col']]
    e[4]+=list(q.get('shines',[q['shine']]*many));e[5]+=[6 if k==6 else 0 for k in q.get('kinds',[q['kind']]*many)];e[6]+=[bn(b) for b in q['bones']]
    e[7]+=[[i+b0 for i in f] for f in q['F'] if len({tuple(round(x,5) for x in q['P'][i]) for i in f})==3]
names=[b[0] for b in bones];at={n:i for i,n in enumerate(names)}
# (a bone must come after the one it hangs on)
assert all(p is None or at[p]<at[n] for n,p,_ in bones)
# ---- his filmed moves
CLIPS=[('walk','walk',.72,1.44),('wave','wave',.80,4.10),('jump','jump',.30,4.10),('dance','dance',0,99),('rock','rock',0,99),('mad','mad',0,99),('love','love',0,99),('sleepy','sleepy',0,99),('mantle','climb',3.02,5.62)]
clips=[]
for name,f,t0,t1 in CLIPS:
    bpy.ops.wm.open_mainfile(filepath=f'{src}/clip-{f}.blend');sc=bpy.context.scene;a=bpy.data.objects['Skeleton'];t1=min(t1,sc.frame_end/30)
    n=24 if name=='walk' else int(round((t1-t0)*30))+1;rest={b.name:b.matrix_local.inverted() for b in a.data.bones};pic=[]
    ob={(s,k):bpy.data.objects.get('Eyes' if s=='arc' else f'Face {s}.{k}') for s in SHAPES for k in'RL'}
    for i in range(n+(5 if name=='walk' else 0)):
        t=(t0+(t1-t0)*i/n if name=='walk' else t0+i/30)*30;sc.frame_set(int(t+1e-6),subframe=max(0,t-int(t+1e-6)))
        D={}
        for b in a.pose.bones:D[b.name]=C@(b.matrix@rest[b.name])@CI
        L={}
        for b in a.pose.bones:
            L[b.name]=(D[b.parent.name].inverted_safe()@D[b.name]) if b.parent else D[b.name]
        if name=='walk':L['root']=Matrix.Identity(4)
        if name=='mantle':L['root']=Matrix.Translation(C.to_3x3()@Vector((-.95,0,-1.80)))@L['root']
        now=[]
        for k in'RL':
            s=next((j for j,s in enumerate(SHAPES) if s!='arc' and ob[s,k] and not ob[s,k].hide_render),1);now.append(s)
            # (hidden shapes are kept at nothing; the app wants whole ones)
        pic.append((now,[np.array(L[x])[:3,:4] if x in L else np.eye(4)[:3,:4] for x in names]))
    if name=='walk':
        # the end runs into the beginning
        for i in range(5):
            w=(i+1)/6;pic[i]=(pic[i][0],[a_*w+b_*(1-w) for a_,b_ in zip(pic[i][1],pic[n+i][1])])
        pic=pic[:n]
    clips.append((name,pic));print('CLIP',name,len(pic),sorted({SHAPES[s] for p in pic for s in p[0]}),'far',max(np.abs(m[:,3]).max() for p in pic for m in p[1]))
clip=lambda v,a,b:max(a,min(b,int(round(float(v)))))
with open(os.path.join(dst,'figure.bin'),'wb') as o:
    o.write(b'FIG3'+bytes([len(names)]))
    for n,p,q in bones:o.write(struct.pack('<B3f',at[p] if p else 255,*q)+bytes([len(n)])+n.encode())
    o.write(bytes([len(parts)]))
    for name,(flat,P,N,Cc,sh,kd,B,F) in parts.items():
        o.write(bytes([len(name)])+name.encode()+struct.pack('<BHI',flat,len(P),len(F)))
        for q,n,c,s,k,b in zip(P,N,Cc,sh,kd,B):
            b=sorted(((w,at[x]) for w,x in b if w>.004),reverse=True)[:4];t=sum(w for w,_ in b);w=[round(255*x/t) for x,_ in b];w[0]+=255-sum(w);j=[x for _,x in b]+[0]*(4-len(b));w+=[0]*(4-len(w))
            o.write(struct.pack('<3h3b4BBB4B4B',*[clip(x*8192,-32768,32767) for x in q],*[clip(127*x,-127,127) for x in n],*[clip(255*x,0,255) for x in c[:4]],clip(s,0,255),k,*j,*w))
        for f in F:o.write(struct.pack('<3H',*f))
        lo=[round(min(c),2) for c in zip(*P)];hi=[round(max(c),2) for c in zip(*P)];print('PART',name,len(P),len(F),lo,hi)
    o.write(bytes([len(clips)]))
    for name,pic in clips:
        o.write(bytes([len(name)])+name.encode()+struct.pack('<H',len(pic)))
        for s,L in pic:
            o.write(bytes(s))
            for m in L:o.write(struct.pack('<12h',*[clip(m[r,c]*8192,-32768,32767) for r in range(3) for c in range(3)],*[clip(m[r,3]*4096,-32768,32767) for r in range(3)]))
print('SIZE',os.path.getsize(os.path.join(dst,'figure.bin')))
