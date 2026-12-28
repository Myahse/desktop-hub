from kit import *
W=hx('f4f5f7')
def plastic(): return mat('white',None,.16,coat=.6)
def white(p): return np.tile(np.array(W),(len(p[0]),1))
def bud(root,sx,kind,dark=False):
    "one AirPod; sx=-1: the left one on the picture. Kinds: long, short, pro"
    L={'long':-3.05,'short':-2.15,'pro':-1.95}[kind]
    m=lambda p:(p[0]*-sx,p[1],p[2])     # head outwards, stem inwards
    hc=(-.18,-.05,.12)
    def f0(p):
        q=m(p);d=ell(q,hc,(1.02,.86,.92))
        d=smin(d,cap(q,(.52,.12,.30),(.60,.16,L),.37,.345),.42)
        if kind=='pro': d=smin(d,cap(q,(-.5,-.3,-.02),(-1.02,-.62,-.20),.52,.36),.3);d=np.maximum(d,along(q,(-.98,-.60,-.19),(-.80,-.50,-.28))[0]-.02)
        else: d=smin(d,ell(q,(-.72,-.3,-.05),(.52,.5,.62)),.35)
        return d
    vents=[((-.18,-.62,.62),(.40,.16),-.25)] if kind=='pro' else [((-.95,-.62,-.02),(.17,.36),.25),((-.02,-.66,.62),(.30,.10),-.2)]
    def vent(q):
        r=99.
        for c,(a,b),t in vents:
            x=q[0]-c[0];z=q[2]-c[2];X=x*math.cos(t)+z*math.sin(t);Z=-x*math.sin(t)+z*math.cos(t)
            r=np.minimum(r,np.where(q[1]<0.1,(ln(X/a,Z/b)-1)*min(a,b),9.))
        return r
    def f(p):
        q=m(p);v=vent(q);return f0(p)+.035*(1-step(-.03,.03,v))+.02*np.exp(-((q[2]-(L+.42))/.02)**2)*(q[0]>.1)
    def col(p):
        q=m(p);v=vent(q);c=mix(hx('08090b') if dark else hx('17181b'),hx('2b3040') if dark else W,step(-.012,.012,v))
        t=np.exp(-((q[2]-(L+.12))/.09)**8.)*(q[0]>.1)            # the metal ring at the bottom
        c=mix(c[0],c[0],np.zeros(len(t)))*0+c*(1-t[:,None])+np.array(hx('c9a56a') if dark else hx('9a9ea6'))*t[:,None]
        return c
    lo,hi=(-1.55,-1.3,L-.5),(1.15,1.0,1.2)
    if sx>0: lo,hi=(-hi[0],lo[1],lo[2]),(-lo[0],hi[1],hi[2])
    e=bpy.data.objects.new('e',None);bpy.context.collection.objects.link(e);e.parent=root
    solid(f,lo,hi,plastic() if not dark else mat('dm',None,.2,.45,coat=.8),240,col,e)
    if kind=='pro':
        o,d=(-.98,-.60,-.19),(-.80,-.50,-.28)
        def tip(p):
            t,r=along(m(p),o,d);s=ln(t/.46,r/.74)-1
            s=np.maximum(s*.46,-t-.12);s=smax(s,.30-r+.0*t,.12)      # a soft dome with a hole
            return s
        solid(tip,[a-1.1 for a in ((-.98 if sx<0 else .98),-.6,-.19)],[a+1.1 for a in ((-.98 if sx<0 else .98),-.6,-.19)],mat('tip',hx('e9ebee') if not dark else hx('15161a'),.5,sss=.25 if not dark else 0),200,None,e)
        def mesh(p):
            t,r=along(m(p),o,d);return np.maximum(r-.31,np.abs(t-.16)-.05)
        solid(mesh,[a-.7 for a in ((-.98 if sx<0 else .98),-.6,-.19)],[a+.7 for a in ((-.98 if sx<0 else .98),-.6,-.19)],mat('mesh',hx('26272b'),.7),90,None,e)
    return e
def buds(root,kind,dark=False):
    for sx in (-1,1):
        e=bud(root,sx,kind,dark);e.location=(sx*1.42,0,.85 if kind!='long' else 1.05);e.rotation_euler=(math.radians(4),math.radians(sx*5),math.radians(-sx*14))
def case(root,w,h,d,r,seam,dark=False):
    c=W if not dark else hx('2a2c31')
    def f(p):
        s=rect2(p[0],p[2],w,h,r);b=ext(s,p[1],d,min(d*.96,.95))
        return b+.045*np.exp(-((p[2]-seam)/.03)**2)
    def col(p):
        k=np.exp(-((p[2]-seam)/.035)**2)*.55;return mix(c,(.12,.12,.13) if not dark else (.01,.01,.01),k)
    solid(f,(-w,-d,-h),(w,d,h),plastic() if not dark else mat('dk',None,.33,coat=.25),300,col,root)
    y=surf(f,0,seam-.75);solid(lambda p:cyl(p,(0,y,seam-.75),.055,.03,.02),(-.1,y-.1,seam-.85),(.1,y+.1,seam-.65),mat('led',hx('30d158'),.3,emit=(hx('4dff7c'),2.2)),40,None,root)
def dualsense(root):
    w=hx('eef0f3');b=hx('17181c')
    def body(p):
        q=mir(p)
        d=box(q,(0,0,.95),(4.6,1.35,2.55),1.25)
        d=smin(d,cap(q,(5.0,0,1.75),(6.65,.55,-3.6),2.35,1.5,.62),1.3)
        return smax(d,-(ell(q,(0,0,-6.0),(3.9,9,4.1))),.9)
    def dark(p):
        q=mir(p);e=3.75+(.75-q[2])*.40
        return np.maximum(q[0]-e, q[2]-(.75+.10*np.maximum(q[0]-2.4,0)))
    def f(p): return body(p)+.05*np.exp(-(dark(p)/.05)**2)
    def col(p): return mix(b,w,step(-.03,.03,dark(p)))
    solid(f,(-8.5,-2,-5.6),(8.5,2.2,4),mat('ds',None,.42),420,col,root)
    trap=lambda p,g:np.maximum(np.maximum(np.abs(p[0])-(2.55+(p[2]-.75)*.17)-g,p[2]-3.42-g*.2),.72-p[2]-g)
    ty=surf(body,0,2.1)
    solid(lambda p:ext(trap(p,-.0)+.0,p[1]-ty,.24,.12),(-3.4,-1.6,.5),(3.4,-.8,3.7),mat('tp',hx('dfe2e8'),.30),240,None,root)
    solid(lambda p:ext(np.maximum(trap(p,.15),-p[2]+.95),p[1]-ty,.13,.04),(-3.5,-1.5,.6),(3.5,-.7,3.55),mat('blue',hx('2a7bff'),.4,emit=(hx('2f7dff'),3.5)),240,None,root)
    dk=mat('stick',hx('1b1c20'),.45);rim=mat('rim',hx('26282d'),.35)
    for s in (-1,1):
        x,z=s*2.45,-.42;y=surf(body,x,z)
        solid(lambda p:smax(cyl(p,(x,y,z),1.28,.16,.1),1.0-ln(p[0]-x,p[2]-z),.08),(x-1.4,y-.3,z-1.4),(x+1.4,y+.3,z+1.4),rim,150,None,root)
        def st(p):
            r=ln(p[0]-x,p[2]-z);d=cyl(p,(x,y-1.0,z),.98,.24,.16);d=smax(d,-(ell(p,(x,y-1.42,z),(.86,.34,.86))),.08)
            return smin(d,cyl(p,(x,y-.4,z),.80,.7,.1),.1)+.012*np.sin(np.arctan2(p[2]-z,p[0]-x)*46)*step(.9,.95,r)
        solid(st,(x-1.1,y-1.4,z-1.1),(x+1.1,y+.3,z+1.1),dk,190,None,root)
        solid(lambda p:ell(p,(s*4.7,.55,3.35),(1.55,1.0,.95)),(s*4.7-1.7,-.8,2.2),(s*4.7+1.7,1.8,4.7),mat('trig',hx('1a1b1f'),.3),110,None,root)
        px,pz=s*3.42,3.0;py=surf(body,px,pz);solid(lambda p:box(p,(px,py,pz),(.13,.1,.36),.12),(px-.2,py-.2,pz-.5),(px+.2,py+.2,pz+.5),mat('pill',hx('aeb3bd'),.3),60,None,root)
    cx,cz=4.95,2.0;keyc=mat('key',hx('dfe3ea'),.12,coat=.9);ink=mat('ink',hx('8b91a0'),.4)
    for i,(dx,dz) in enumerate([(0,.98),(.98,0),(0,-.98),(-.98,0)]):
        x,z=cx+dx,cz+dz;y=surf(body,x,z)
        solid(lambda p:cyl(p,(x,y,z),.50,.24,.14),(x-.6,y-.4,z-.6),(x+.6,y+.4,z+.6),keyc,90,None,root)
        X=lambda p:(p[0]-x,p[2]-z)
        def mark(p):
            a,c=X(p);t=.035
            if i==0: d=np.abs(np.maximum(np.abs(a)*.866+c*.5,-c)-.13)-t
            elif i==1: d=np.abs(ln(a,c)-.21)-t
            elif i==2: d=np.minimum(np.maximum(np.abs(a-c)*.707,np.abs(a+c)*.707-.27)-t+0,np.maximum(np.abs(a+c)*.707,np.abs(a-c)*.707-.27)-t+0)
            else: d=np.abs(np.maximum(np.abs(a),np.abs(c))-.18)-t
            return np.maximum(d,np.abs(p[1]-(y-.24))-.02)
        solid(mark,(x-.35,y-.3,z-.35),(x+.35,y-.18,z+.35),ink,110,None,root)
        x2,z2=-cx+dx*.82,cz+dz*.82;y2=surf(body,x2,z2);hv=dz==0
        def dp(p):
            a,c=(p[0]-x2),(p[2]-z2)
            if hv: a,c=c,-a if dx>0 else a
            else: c=c if dz<0 else -c;c=-c if False else c
            # a small house shape pointing to the middle
            u=np.maximum(np.maximum(np.abs(a)-.36,np.abs(c)-.44),(np.abs(a)+c)*.707-.36) if not hv else np.maximum(np.maximum(np.abs(p[2]-z2)-.36,np.abs(p[0]-x2)-.44),(np.abs(p[2]-z2)-np.sign(dx)*(p[0]-x2))*.707-.36)
            if not hv: u=np.maximum(np.maximum(np.abs(p[0]-x2)-.36,np.abs(p[2]-z2)-.44),(np.abs(p[0]-x2)-np.sign(dz)*(p[2]-z2))*.707-.36)
            return ext(u,p[1]-y2,.22,.12)
        solid(dp,(x2-.6,y2-.4,z2-.6),(x2+.6,y2+.4,z2+.6),keyc,90,None,root)
    y=surf(body,0,-.35);solid(lambda p:cyl(p,(0,y,-.35),.36,.08,.05),(-.5,y-.2,-.9),(.5,y+.2,.2),mat('home',hx('33353b'),.25,coat=.6),60,None,root)
    y=surf(body,0,.38)
    solid(lambda p:np.maximum(np.minimum.reduce([ln(p[0]-(i-2)*.27,p[2]-.38)-.07 for i in range(5)]),np.abs(p[1]-y)-.03),(-.8,y-.1,.2),(.8,y+.1,.55),mat('hole',hx('050506'),.8),120,None,root)
def headphones(root,look):
    maxi=look=='max'
    shell=hx('e8eaee') if maxi else hx('26282d');cush=hx('c9cdd6') if maxi else hx('141518')
    for s in (-1,1):
        def cup(p):
            q=(p[0]-s*3.0,p[1],p[2]+1.6);a=rect2(q[1],q[2],1.35 if maxi else 1.45,1.85,1.3)
            return ext(a,q[0],.62,.45)
        solid(cup,(s*3-.8,-1.7,-3.6),(s*3+.8,1.7,.4),mat('cup',shell,.28 if maxi else .38,.75 if maxi else .1,coat=.2),190,None,root)
        def pad_(p):
            q=(p[0]-s*2.1,p[1],p[2]+1.6);a=rect2(q[1],q[2],1.3,1.8,1.25);d=ext(a,q[0],.45,.42);return smax(d,-(rect2(q[1],q[2],.62,1.05,.6)),.3)
        solid(pad_,(s*2.1-.6,-1.6,-3.6),(s*2.1+.6,1.6,.4),mat('pad',cush,.85),150,None,root)
        solid(lambda p:cap(p,(s*3.02,0,.0),(s*2.98,0,1.7),.16),(s*3-.3,-.3,-.3),(s*3+.3,.3,2.),mat('rod',hx('c9ccd2') if maxi else hx('6d717a'),.18,1.),90,None,root)
        solid(lambda p:box(p,(s*3.35 if not maxi else s*3.62,0,-1.6),(.3,.02,.3),.02),(s*3.2,-.1,-2),(s*3.9,.1,-1),mat('x',shell,.3),20,None,root) if False else None
    def band(p):
        r=ln(p[0]/1.0,(p[2]-1.2)/1.12);d=np.abs(r-2.98)-.13;w=np.abs(p[1])-(.62 if not maxi else .5)
        q=ln(np.maximum(d+.1,0),np.maximum(w+.1,0))+np.minimum(np.maximum(d,w)+.1,0)-.1
        return np.maximum(q,1.0-p[2])
    solid(band,(-3.3,-.8,.9),(3.3,.8,4.8),mat('band',shell,.4 if not maxi else .3,coat=.2),260,None,root)
    solid(lambda p:np.maximum(ext(np.abs(ln(p[0],(p[2]-1.2)/1.12)-2.74)-.15,p[1],.5,.14),1.25-p[2]),(-3.1,-.7,1.1),(3.1,.7,4.6),mat('under',cush,.8),220,None,root)
def cross(p,x,y,z,a,b,h):
    d=np.minimum(rect2(p[0]-x,p[2]-z,a,b,.06),rect2(p[0]-x,p[2]-z,b,a,.06));return ext(d,p[1]-y,h,.05)
def stick(root,body,x,z,r=.92,out=.95,m=None,ring=None):
    y=surf(body,x,z);dk=m or mat('stick',hx('1d1e22'),.45)
    solid(lambda p:smax(cyl(p,(x,y,z),r+.34,.14,.1),r+.04-ln(p[0]-x,p[2]-z),.08),(x-r-.4,y-.3,z-r-.4),(x+r+.4,y+.3,z+r+.4),ring or mat('rim',hx('1b1c20'),.25,coat=.5),140,None,root)
    def st(p):
        q=ln(p[0]-x,p[2]-z);d=cyl(p,(x,y-out,z),r,.22,.15);d=smax(d,-ell(p,(x,y-out-.40,z),(r*.86,.34,r*.86)),.08)
        return smin(d,cyl(p,(x,y-out/2,z),r*.78,out*.7,.1),.1)+.011*np.sin(np.arctan2(p[2]-z,p[0]-x)*44)*step(r*.9,r*.96,q)
    solid(st,(x-r-.1,y-out-.4,z-r-.1),(x+r+.1,y+.4,z+r+.1),dk,180,None,root)
def pad(root,kind):
    P=dict(xbox=dict(c='2b2d32',ls=(-4.0,1.55),rs=(2.15,-.75),dp=(-2.15,-.75),bt=(4.25,1.6)),
     switch=dict(c='303237',ls=(-4.0,1.55),rs=(2.15,-.75),dp=(-2.15,-.75),bt=(4.25,1.6)),
     ps4=dict(c='26282d',ls=(-2.35,-.45),rs=(2.35,-.45),dp=(-4.75,1.85),bt=(4.75,1.85)),
     pad=dict(c='34363c',ls=(-2.35,-.45),rs=(2.35,-.45),dp=(-4.6,1.8),bt=(4.6,1.8)))[kind]
    def body(p):
        q=mir(p);lo=-4.1 if kind!='switch' else -3.8
        d=box(q,(0,0,.8 if kind!='ps4' else 1.0),(4.4,1.35,2.6 if kind!='ps4' else 2.4),1.25)
        d=smin(d,cap(q,(4.6,0,1.3),(6.2,.5,lo+.5) if kind!='ps4' else (6.35,.5,-3.5),2.6,1.6 if kind!='ps4' else 1.35,.62),1.4)
        return smax(d,-(ell(q,(0,0,-6.3),(4.2,9,4.0))),1.0)
    base=hx(P['c'])
    def col(p):
        c=np.tile(np.array(base),(len(p[0]),1));q=mir(p)
        if kind=='switch':   # grips a little darker
            c=mix(hx('1c1d21'),base,step(-.03,.03,(q[2]+.4)+(5.2-q[0])*.8))
        return c
    solid(body,(-8.6,-2.1,-5.8),(8.6,2.2,4),mat('b',None,.42,coat=.08),380,col,root)
    for s in (-1,1):
        solid(lambda p:ell(p,(s*4.3,.5,3.2),(1.95,1.05,1.0)),(s*4.3-2.1,-.8,2.),(s*4.3+2.1,1.8,4.5),mat('sh',hx('121317'),.18,coat=.6),120,None,root)
    stick(root,body,*P['ls']);stick(root,body,*P['rs'])
    x,z=P['dp'];y=surf(body,x,z)
    if kind=='xbox': solid(lambda p:smax(cyl(p,(x,y,z),1.12,.12,.08),-ell(p,(x,y-.25,z),(1.02,.3,1.02)),.05),(x-1.2,y-.2,z-1.2),(x+1.2,y+.2,z+1.2),mat('dish',hx('17181c'),.25,coat=.5),130,None,root)
    a=.98 if kind!='ps4' else 1.12
    solid(lambda p:cross(p,x,y-.06,z,a,.33,.24),(x-a-.1,y-.4,z-a-.1),(x+a+.1,y+.3,z+a+.1),mat('dp',hx('141519'),.3,coat=.4),130,None,root)
    x0,z0=P['bt'];letters={'xbox':['f5c400','f0453a','4fc92e','2f8bff'],'ps4':['35d0a0','ff6a62','6f9dff','e98ad6']}.get(kind)
    for i,(dx,dz) in enumerate([(0,.95),(.95,0),(0,-.95),(-.95,0)]):
        x,z=x0+dx,z0+dz;y=surf(body,x,z)
        solid(lambda p:smin(cyl(p,(x,y,z),.47,.26,.13),ell(p,(x,y-.1,z),(.44,.26,.44)),.05),(x-.6,y-.5,z-.6),(x+.6,y+.4,z+.6),mat('k',hx('17181c'),.1,coat=1.),90,None,root)
        c=hx(letters[i]) if letters else hx('d9dce3')
        def mark(p):
            a,c_=p[0]-x,p[2]-z;t=.045
            if kind=='ps4':
                if i==0:d=np.abs(np.maximum(np.abs(a)*.866+c_*.5,-c_)-.13)-t
                elif i==1:d=np.abs(ln(a,c_)-.2)-t
                elif i==2:d=np.minimum(np.maximum(np.abs(a-c_)*.707-t,np.abs(a+c_)*.707-.27),np.maximum(np.abs(a+c_)*.707-t,np.abs(a-c_)*.707-.27))
                else:d=np.abs(np.maximum(np.abs(a),np.abs(c_))-.17)-t
            else: d=np.abs(ln(a,c_)-.17)-.05 if kind!='xbox' else ln(a,c_)-.21
            return np.maximum(d,np.abs(p[1]-(y-.36+ (ln(a,c_)**2)*.55))-.03)
        solid(mark,(x-.32,y-.42,z-.32),(x+.32,y-.2,z+.32),mat('m',c,.3,emit=(c,.9)),100,None,root)
    if kind=='ps4':
        ty=surf(body,0,2.1)
        solid(lambda p:ext(rect2(p[0],p[2]-1.95,2.35,1.25,.28),p[1]-ty,.15,.09),(-2.6,ty-.3,.5),(2.6,ty+.3,3.4),mat('tp',hx('1b1c20'),.35),180,None,root)
        solid(lambda p:box(p,(0,-.75,3.42),(1.5,.35,.12),.08),(-1.7,-1.2,3.2),(1.7,-.3,3.6),mat('lb',hx('2f7dff'),.3,emit=(hx('3a86ff'),3.)),90,None,root)
    else:
        y=surf(body,0,2.45)
        g={'xbox':(.52,'f3f5f8',1.3),'switch':(.0,'',0),'pad':(.42,'3b8bff',1.8)}[kind]
        if g[0]: solid(lambda p:cyl(p,(0,y,2.45),g[0],.12,.07),(-.7,y-.3,1.8),(.7,y+.3,3.1),mat('hm',hx(g[1]),.25,emit=(hx(g[1]),g[2]*.5)),80,None,root)
        for s in (-1,1):
            xx,zz=(s*1.05,1.35) if kind=='xbox' else (s*1.3,2.1);yy=surf(body,xx,zz)
            solid(lambda p:cyl(p,(xx,yy,zz),.24,.1,.06),(xx-.3,yy-.2,zz-.3),(xx+.3,yy+.2,zz+.3),mat('sm',hx('8a8f9a') if kind!='switch' else hx('b6bbc6'),.3),50,None,root)
def joycon(root):
    for s,c in ((-1,'0aa9dc'),(1,'ff4b3e')):
        e=bpy.data.objects.new('e',None);bpy.context.collection.objects.link(e);e.parent=root;e.location=(s*2.35,0,0);e.rotation_euler=(0,0,math.radians(-s*8))
        def b(p):
            x=p[0]*s;d=np.where(x>.0,rect2(x-.0,p[2],1.75,5.0,1.7),np.maximum(-x-1.6,np.abs(p[2])-5.0))
            return ext(np.maximum(d,-x-1.6),p[1],.62,.38)
        solid(b,(-1.9,-.8,-5.2),(1.9,.8,5.2),mat('jc',hx(c),.4,coat=.1),300,None,e)
        solid(lambda p:box(p,(-s*1.75,.1,0),(.22,.28,4.6),.06),(-s*1.75-.3,-.3,-4.8),(-s*1.75+.3,.5,4.8),mat('rail',hx('2a2c31'),.35),200,None,e)
        sz,bz=(2.0,-1.0) if s<0 else (-1.35,1.75)
        stick(e,b,0.05,sz,.72,.7)
        for i,(dx,dz) in enumerate([(0,.82),(.82,0),(0,-.82),(-.82,0)]):
            solid(lambda p:cyl(p,(.05+dx,-.62,bz+dz),.36,.16,.09),(dx-.5,-.9,bz+dz-.5),(dx+.6,-.4,bz+dz+.5),mat('k',hx('1b1c20'),.25,coat=.5),70,None,e)
        mz=4.0
        solid(lambda p:ext(rect2(p[0]+s*.75,p[2]-mz,.34,.09,.03),p[1]+.62,.08,.03) if s<0 else np.minimum(ext(rect2(p[0]+s*.75,p[2]-mz,.34,.09,.03),p[1]+.62,.08,.03),ext(rect2(p[0]+s*.75,p[2]-mz,.09,.34,.03),p[1]+.62,.08,.03)),(-s*.75-.5,-.8,mz-.5),(-s*.75+.5,-.4,mz+.5),mat('pm',hx('1b1c20'),.3),80,None,e)
def roundbuds(root):
    for s in (-1,1):
        e=bpy.data.objects.new('e',None);bpy.context.collection.objects.link(e);e.parent=root;e.location=(s*1.3,0,0);e.rotation_euler=(0,math.radians(s*14),math.radians(-s*16))
        def f(p):
            q=(p[0]*s,p[1],p[2]);d=ell(q,(0,0,0),(1.0,.62,1.16));d=smin(d,cap(q,(.3,.4,-.2),(.95,.75,-.45),.62,.42),.35);return d
        solid(f,(-1.7,-.9,-1.4),(1.7,1.4,1.4),mat('gb',hx('34363d'),.16,.35,coat=.8),200,None,e)
        solid(lambda p:np.abs(ell((p[0]*s,p[1]+.05,p[2]),(0,0,0),(.80,.64,.95)))-.012,(-1.,-.9,-1.1),(1.,-.35,1.1),mat('in',hx('4b4e57'),.10,.6,coat=1.),150,None,e)
        o=(s*1.02,.80,-.48);d=(s*.8,.42,-.3)
        def tip(p):
            t,r=along(p,o,d);q=np.maximum((ln(t/.42,r/.64)-1)*.42,-t-.1);return smax(q,.26-r,.1)
        solid(tip,[a-.9 for a in o],[a+.9 for a in o],mat('tip',hx('17181b'),.55),130,None,e)
        solid(lambda p:cyl(p,(s*-.35,surf(f,s*-.35,.62),.62),.06,.05,.02),(s*-.35-.15,-.9,.45),(s*-.35+.15,0,.8),mat('mic',hx('08080a'),.6),40,None,e)
def speaker(root):
    def b(p): return ext(ln(p[0],p[1]*1.0)-2.05,p[2],3.3,.75)
    def mesh(p):
        a=np.arctan2(p[1],p[0]);return b(p)+.03*np.maximum(np.sin(a*34+p[2]*9),0)*np.maximum(np.sin(a*34-p[2]*9),0)*(np.abs(p[2])<2.6)
    solid(mesh,(-2.2,-2.2,-3.4),(2.2,2.2,3.4),mat('fab',hx('2c3a52'),.75),380,None,root)
    for z in (-2.95,2.95): solid(lambda p:ext(ln(p[0],p[1])-2.09,p[2]-z,.22,.1),(-2.2,-2.2,z-.3),(2.2,2.2,z+.3),mat('ring',hx('1a1c22'),.4),160,None,root)
    for i,c in enumerate(['e8ebf0']*3): solid(lambda p:ext(np.minimum(rect2(p[0]-(i-1)*.95,p[2]+2.05,.2,.045,.03),rect2(p[0]-(i-1)*.95,p[2]+2.05,.045,.2 if i==2 else .045,.03)) if i!=1 else ln(p[0],p[2]+2.05)-.14,p[1]+2.03,.12,.03),((i-1)*.95-.3,-2.3,-2.4),((i-1)*.95+.3,-1.5,-1.7),mat('bt',hx(c),.4),60,None,root)
    solid(lambda p:ext(rect2(p[0],p[2]-.4,.62,.12,.1),p[1]+2.06,.07,.03),(-.8,-2.3,.1),(.8,-1.9,.7),mat('lg',hx('d3d7df'),.25,.8),70,None,root)
def mouse(root):
    def b(p):
        z=p[2]/3.05;w=1.72*(1-.07*np.exp(-((z-.05)/.35)**2))
        q=(np.abs(p[0]/w)**2.5+np.abs(z)**2.7)**(1/2.6);H=1.75*(1-.25*step(-.2,1.,z))
        d=(np.sqrt(q**2+(np.minimum(p[1]-1.,0)/H)**2+1e-9)-1)*1.55
        return smax(d,p[1]-1.0,.18)
    def g(p):
        cut=np.where(p[2]>.35,np.abs(p[0]),np.abs(p[2]-.35)*1.+np.maximum(np.abs(p[0])-1.9,0));front=p[1]<.35
        return b(p)+.05*np.exp(-(cut/.035)**2)*front
    solid(g,(-2,-1.6,-3.4),(2,1.2,3.2),mat('ms',hx('33353b'),.4,coat=.12),330,None,root)
    y=surf(b,0,1.7)
    solid(lambda p:ext(rect2(p[0],p[2]-1.7,.30,.72,.28),p[1]-y,.05,.02),(-.4,y-.2,.8),(.4,y+.2,2.6),mat('slot',hx('0b0b0d'),.5),110,None,root)
    solid(lambda p:ln(np.maximum(np.abs(p[0])-.1,0),ln(p[1]-(y+.28),p[2]-1.7)-.44)*1.-.09+.02*np.sin(np.arctan2(p[1]-(y+.28),p[2]-1.7)*40),(-.25,y-.4,1.1),(.25,y+.9,2.3),mat('whl',hx('8a8f99'),.3,.8),130,None,root)
def keyboard(root):
    solid(lambda p:ext(rect2(p[0],p[2],7.6,3.0,.6),p[1],.32,.22),(-7.8,-.5,-3.2),(7.8,.5,3.2),mat('kb',hx('c9ccd3'),.3,.7),330,None,root)
    keys=[]
    for r in range(4):
        for k in range(13): keys.append((-6.6+k*1.1,2.2-r*1.1,.48))
    for x,w in ((-6.05,1.02),(-3.85,1.02),(0.0,2.65),(3.85,1.02),(6.05,1.02)): keys.append((x,-2.2,w))
    def f(p):
        d=9.
        for x,z,w in keys: d=np.minimum(d,rect2(p[0]-x,p[2]-z,w,.48,.14))
        return ext(d,p[1]+.42,.18,.09)
    solid(f,(-7.3,-.65,-2.8),(7.3,-.2,2.8),mat('ky',hx('f3f4f6'),.35),560,None,root)
def phone(root):
    out=lambda p:rect2(p[0],p[2],3.55,7.3,1.05)
    solid(lambda p:ext(out(p),p[1],.42,.16),(-3.7,-.5,-7.4),(3.7,.5,7.4),mat('fr',hx('8d919b'),.2,1.),330,None,root)
    solid(lambda p:ext(out(p)+.1,p[1]+.36,.09,.05),(-3.7,-.6,-7.4),(3.7,-.2,7.4),mat('gl',hx('050506'),.05,coat=1.),330,None,root)
    def col(p):
        t=np.clip((p[2]+7)/14,0,1);u=np.clip((p[0]+3.4)/6.8,0,1);w=.5+.5*np.sin(u*4+t*6+np.sin(t*9)*.6)
        return mix(hx('2a5bff'),hx('b04cff'),step(0,1,t))*(1-w[:,None]*.55)+np.array(hx('ff7a8a'))*(w[:,None]*.55)
    m=mat('sc',None,.08,coat=1.);bs=m.node_tree.nodes['Principled BSDF'];a=[n for n in m.node_tree.nodes if n.type=='VERTEX_COLOR'][0];m.node_tree.links.new(a.outputs[0],bs.inputs['Emission Color']);bs.inputs['Emission Strength'].default_value=.7
    solid(lambda p:ext(out(p)+.28,p[1]+.44,.02,.01),(-3.5,-.5,-7.2),(3.5,-.4,7.2),m,560,col,root)
    solid(lambda p:ext(rect2(p[0],p[2]-6.2,.95,.28,.27),p[1]+.46,.03,.01),(-1.1,-.55,5.8),(1.1,-.38,6.6),mat('di',hx('020202'),.1),220,None,root)
def pen(root):
    ang=math.radians(38);dx,dz=math.sin(ang),math.cos(ang)
    def loc(p): return p[0]*dx+p[2]*dz, ln(p[0]*dz-p[2]*dx,p[1])
    def f(p):
        t,r=loc(p);R=.42*step(-6.2,-4.6,t)*.72+.42*.28*step(-6.5,-6.1,t);d=np.maximum(r-np.maximum(R,.02),np.abs(t)-6.1);return smax(d,t-5.9+r*.3,.15)
    def col(p):
        t,r=loc(p);c=mix(W,hx('9fa4ae'),np.exp(-((t-3.6)/.06)**2));return c*(1-step(-5.75,-5.8,t)[:,None])+np.array(hx('3a3c42'))*step(-5.75,-5.8,t)[:,None]
    solid(f,(-4.4,-.6,-5.4),(4.4,.6,5.4),plastic(),620,col,root)
def watch(root):
    solid(lambda p:ext(rect2(p[0],p[2],1.45-.10*step(2,5.5,np.abs(p[2])),5.6,.6),p[1]-.35-.05*p[2]**2,.17,.12),(-1.6,0,-5.7),(1.6,2.4,5.7),mat('st',hx('2b2d33'),.6),300,None,root)
    solid(lambda p:ext(rect2(p[0],p[2],2.05,2.45,.85),p[1],.55,.38),(-2.2,-.7,-2.6),(2.2,.7,2.6),mat('wc',hx('a9adb6'),.22,1.),240,None,root)
    solid(lambda p:cyl((p[1],p[0],p[2]),(0,2.12,.9),.34,.2,.06)+.012*np.sin(np.arctan2(p[2]-.9,p[1])*30),(1.8,-.5,.4),(2.5,.5,1.4),mat('cr',hx('c4c8d0'),.2,1.),80,None,root)
    solid(lambda p:ext(rect2(p[0],p[2],1.82,2.22,.72),p[1]+.50,.12,.09),(-2.,-.8,-2.4),(2.,-.3,2.4),mat('wg',hx('030304'),.05,coat=1.),200,None,root)
    for R,c,a1 in ((1.32,'ff2d55',5.2),(.96,'9be62e',4.4),(.60,'1fd3ea',5.6)):
        def arc(p):
            a=np.mod(np.arctan2(p[0],p[2]),2*math.pi);r=ln(p[0],p[2]);d=np.abs(r-R)-.14
            e=np.minimum(ln(p[0],p[2]-R),ln(p[0]-R*math.sin(a1),p[2]-R*math.cos(a1)))-.14
            return np.maximum(np.where(a<a1,d,e),np.abs(p[1]+.64)-.02)
        solid(arc,(-1.6,-.7,-1.6),(1.6,-.6,1.6),mat('r',hx(c),.4,emit=(hx(c),1.4)),260,None,root)
def other(root):
    solid(lambda p:cyl(p,(0,0,0),3.,.42,.3),(-3.1,-.6,-3.1),(3.1,.6,3.1),mat('ot',hx('1f6bf2'),.18,coat=.9),220,None,root)
    pts=[(-1.05,1.),(1.05,-.95),(0,-1.95),(0,1.95),(1.05,.95),(-1.05,-1.)]
    def f(p):
        d=9.
        for (a,b),(c,e) in zip(pts,pts[1:]):
            h=np.clip(((p[0]-a)*(c-a)+(p[2]-b)*(e-b))/((c-a)**2+(e-b)**2),0,1);d=np.minimum(d,ln(p[0]-a-h*(c-a),p[2]-b-h*(e-b))-.19)
        return ext(d,p[1]+.44,.12,.07)
    solid(f,(-1.4,-.7,-2.3),(1.4,-.2,2.3),mat('ru',hx('ffffff'),.3),200,None,root)
def disc_case(root):
    "a round pebble of brushed dark metal, standing"
    def f(p):
        R=ln(p[0],p[2]);d=ell((p[0],p[1],p[2]),(0,0,0),(2.75,1.12,2.75));return d+.035*np.exp(-(p[1]-.0)**2/.0009)+.0014*np.sin(R*26)*step(.2,.6,R)*step(2.3,1.9,R)
    solid(f,(-2.8,-1.2,-2.8),(2.8,1.2,2.8),mat('dc',hx('3a4256'),.24,.75,coat=.6),330,None,root)
    solid(lambda p:np.maximum(np.abs(ln(p[0],p[2])-2.735)-.03,np.abs(p[1])-.06),(-2.9,-.1,-2.9),(2.9,.1,2.9),mat('rm',hx('cfd6e4'),.15,1.),330,None,root)
    y=surf(f,0,-1.75);solid(lambda p:ext(rect2(p[0],p[2]+1.75,.17,.05,.05),p[1]-y,.04,.02),(-.3,y-.1,-1.9),(.3,y+.1,-1.6),mat('ld',hx('9dff5a'),.3,emit=(hx('8dff4a'),2.)),60,None,root)
def boom(root,pro):
    sh=hx('3b3d43') if pro else hx('202125');cu=hx('26272b') if pro else hx('131417')
    band=lambda p:ln(p[0]/1.0,(p[2]-.9)/1.16)
    for s in (-1,1):
        t=math.radians(s*9)
        def q(p):
            x,z=p[0]-s*2.95,p[2]+1.55;return x*math.cos(t)-z*math.sin(t)*-1, p[1], x*-math.sin(t)+z*math.cos(t)
        def shell(p):
            x,y,z=q(p);o=(ln(y/1.72,z/2.05)-1)*1.72;d=ext(o,x-s*.1,.55,.42)
            return smin(d,ext(o+.42,x-s*.68,.16,.13),.10)
        solid(shell,(s*2.95-1.3,-1.9,-3.9),(s*2.95+1.3,1.9,.9),mat('sh',sh,.34,.35 if pro else .1,coat=.25),220,None,root)
        def rg(p):
            x,y,z=q(p);o=(ln(y/1.72,z/2.05)-1)*1.72;return np.maximum(np.abs(o+.36)-.03,np.abs(x-s*.66)-.05)
        solid(rg,(s*2.95-1.3,-1.9,-3.9),(s*2.95+1.4,1.9,.9),mat('rg',hx('c8a25c') if pro else hx('55575e'),.2,1.),220,None,root)
        def cush(p):
            x,y,z=q(p);o=(ln(y/1.62,z/1.95)-1)*1.62;d=ext(o,x+s*.78,.48,.44);return smax(d,-((ln(y/.72,z/1.05)-1)*.72),.35)
        solid(cush,(s*2.95-1.7,-1.9,-3.9),(s*2.95+1.7,1.9,.9),mat('cu',cu,.75),200,None,root)
        def arm(p):
            d=np.abs(band(p)-3.02)-.13;w=np.abs(p[1])-(.62-.10*step(1.5,.0,p[2]))
            e=ln(np.maximum(d+.1,0),np.maximum(w+.1,0))+np.minimum(np.maximum(d,w)+.1,0)-.1
            return np.maximum(np.maximum(e,p[2]-2.0),-.15-p[2])
        solid(arm,(s*3-.5,-.8,-.2),(s*3+.5,.8,2.1),mat('ar',sh,.32,.3,coat=.3),140,None,root)
        def ring(p):
            d=np.abs(band(p)-3.02)-.175;w=np.abs(p[1])-.71;return smax(np.maximum(np.maximum(d,w),np.abs(p[2]-2.12)-.13),-9.,.02)
        solid(ring,(s*3-.8,-.9,1.9),(s*3+.8,.9,2.4),mat('gd',hx('d0a95f') if pro else hx('2e2f34'),.2,1. if pro else .3),150,None,root)
    def top(p):
        a=np.clip((p[2]-2.0)/2.4,0,1);d=np.abs(band(p)-3.0)-(.20+.12*a);w=np.abs(p[1])-(.74+.12*a);e=ln(np.maximum(d+.2,0),np.maximum(w+.2,0))+np.minimum(np.maximum(d,w)+.2,0)-.2
        return np.maximum(e,2.2-p[2])
    solid(top,(-3.5,-1.,2.1),(3.5,1.,4.9),mat('tp',cu if not pro else hx('2f3035'),.62),280,None,root)
def f75(root):
    solid(lambda p:ext(rect2(p[0],p[2],8.1,3.3,.55),p[1],.62,.3),(-8.3,-.7,-3.5),(8.3,.7,3.5),mat('kb',hx('eef0f4'),.3,coat=.3),330,None,root)
    B,L,K=hx('8fb1dd'),hx('f4f5f7'),hx('25272d');rows=[]
    rows.append((2.62,[(1.,K)]+[(1.,L)]*4+[(1.,B)]*4+[(1.,L)]*4))
    rows.append((1.45,[(1.,L)]*13+[(2.,B),(1.,B)]))
    rows.append((.47,[(1.5,B)]+[(1.,L)]*12+[(1.5,B),(1.,B)]))
    rows.append((-.51,[(1.75,B)]+[(1.,L)]*11+[(2.25,K),(1.,B)]))
    rows.append((-1.49,[(2.25,B)]+[(1.,L)]*10+[(1.75,B),(1.,L),(1.,B)]))
    rows.append((-2.47,[(1.25,B)]*3+[(6.25,K)]+[(1.,B)]*3+[(1.,L)]*3))
    for name,c in (('B',B),('L',L),('K',K)):
        ks=[]
        for z,row in rows:
            x=-7.6
            for w,k in row:
                if k is c: ks.append((x+w*.475*1.0,z,w*.475-.045))
                x+=w*.95
        def f(p):
            d=9.;g=np.clip((-.62-p[1])/.5,0,1)*.10
            for x,z,w in ks: d=np.minimum(d,rect2(p[0]-x,p[2]-z,w,.43,.1)+g)
            return ext(d,p[1]+.85,.30,.08)
        solid(f,(-7.8,-1.25,-3.1),(7.8,-.5,3.2),mat('k'+name,c,.42),620,None,root)
    solid(lambda p:cyl(p,(7.05,-.95,2.62),.52,.42,.1)+.02*np.sin(np.arctan2(p[2]-2.62,p[0]-7.05)*36),(6.4,-1.5,2.),(7.7,-.5,3.3),mat('kn',hx('c9cdd5'),.2,1.),120,None,root)
    solid(lambda p:ext(rect2(p[0]-5.75,p[2]-2.62,.55,.45,.08),p[1]+.70,.12,.05),(5.1,-.9,2.1),(6.4,-.5,3.2),mat('sc',hx('050608'),.08,coat=1.),90,None,root)
    solid(lambda p:np.maximum(np.minimum(rect2(p[0]-5.75,p[2]-2.72,.32,.09,.03),rect2(p[0]-5.62,p[2]-2.46,.19,.05,.02)),np.abs(p[1]+.83)-.02),(5.2,-.9,2.3),(6.3,-.8,2.95),mat('tx',hx('7fd0ff'),.3,emit=(hx('7fd0ff'),1.5)),110,None,root)
ALL={
 'spacebuds':(lambda r:buds(r,'pro',True),6.6,(0,0,0),6,1),
 'case_round':(disc_case,6.8,(0,0,-24),12,1),
 'boompop':(lambda r:boom(r,False),10.6,(0,0,-36),8,1),
 'boompop_pro':(lambda r:boom(r,True),10.6,(0,0,-36),8,1),
 'f75':(f75,17.4,(-38,0,-10),14,0),
 'other':(other,7.2,(0,0,-16),8,0),
 'pods':(lambda r:buds(r,'long'),6.9,(0,0,0),6,0),
 'pods_short':(lambda r:buds(r,'short'),6.6,(0,0,0),6,0),
 'pods_pro':(lambda r:buds(r,'pro'),6.6,(0,0,0),6,0),
 'pods_max':(lambda r:headphones(r,'max'),10.2,(0,0,-32),8,0),
 'buds':(roundbuds,5.9,(0,0,0),10,1),
 'headphones':(lambda r:headphones(r,''),10.2,(0,0,-32),8,1),
 'speaker':(speaker,8.4,(0,0,-10),14,1),
 'xbox':(lambda r:pad(r,'xbox'),18,(-16,0,0),6,1),
 'dualsense':(dualsense,18,(-16,0,0),6,0),
 'ps4':(lambda r:pad(r,'ps4'),18,(-16,0,0),6,1),
 'switch':(lambda r:pad(r,'switch'),18,(-16,0,0),6,1),
 'joycon':(joycon,11.6,(0,0,0),6,0),
 'pad':(lambda r:pad(r,'pad'),18,(-16,0,0),6,1),
 'mouse':(mouse,8.0,(-28,0,-24),14,1),
 'keyboard':(keyboard,16.6,(-34,0,-10),14,0),
 'phone':(phone,15.8,(0,0,-20),4,0),
 'pen':(pen,11.6,(0,0,0),6,0),
 'watch':(watch,12.2,(0,0,-22),8,1),
 'case_tall':(lambda r:case(r,2.2,2.7,1.0,1.35,1.0),7.4,(0,0,-14),10,0),
 'case_wide':(lambda r:case(r,3.03,2.26,1.09,1.55,.72),7.4,(0,0,-14),10,0),
 'case_dark':(lambda r:case(r,2.55,2.4,1.2,1.5,.5,True),7.4,(0,0,-14),10,1),
}
