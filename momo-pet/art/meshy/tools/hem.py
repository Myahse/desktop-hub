"""The hoodie hangs from the hips: takes its hem off the thighs, so a leg that kicks back no longer pulls it to a spike.
python hem.py figure.bin (changed in place; run it once after to_app.py, a second time changes nothing much)"""
import sys,numpy as np
path=sys.argv[1];d=bytearray(open(path,'rb').read())
j=d.index(b'\x04body')+6;nv=int.from_bytes(d[j:j+2],'little');j+=6
V=np.frombuffer(d,np.dtype([('p','<i2',3),('n','i1',3),('c','u1',4),('s','u1'),('k','u1'),('b','u1',4),('w','u1',4)]),nv,j).copy()
HIPS=1;LEG=range(19,25)
y=V['p'][:,1]/8192;light=(V['c'][:,:3]@[.3,.59,.11])/255
st=lambda a,b,x:(lambda t:t*t*(3-2*t))(np.clip((x-a)/(b-a),0,1))
cloth=(light>.40)|np.isin(V['k'],[1,6])
keep=np.where(cloth&(y>-1.36),.12,1-.60*st(-1.44,-1.26,y))   # the top of the shorts goes along, half way
n=0
for i in np.nonzero(keep<.999)[0]:
    w={}
    for b,x in zip(V['b'][i],V['w'][i]):
        if x:w[int(b)]=w.get(int(b),0)+float(x)
    leg=sum(x for b,x in w.items() if b in LEG)
    if leg<=2:continue
    for b in list(w):
        if b in LEG:w[b]*=keep[i]
    w[HIPS]=w.get(HIPS,0)+leg*(1-keep[i])
    top=sorted(w.items(),key=lambda q:-q[1])[:4];s=sum(x for _,x in top)
    q=[round(x*255/s) for _,x in top];q[0]+=255-sum(q)
    top=[b for b,_ in top]+[0]*(4-len(top));q+=[0]*(4-len(q))
    V['b'][i]=top;V['w'][i]=q;n+=1
d[j:j+len(V.tobytes())]=V.tobytes();open(path,'wb').write(d);print(n,'places')
