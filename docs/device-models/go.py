import sys,os,time
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from models import *
a=sys.argv[sys.argv.index('--')+1:];out=a[0];px=int(a[1])
for n in (a[2:] or ALL):
    t=time.time();f,size,rot,elev,dark=ALL[n];r=fresh();f(r)
    shoot(r,os.path.join(out,n+'.png'),size,rot,elev,px,bool(dark));print('DONE',n,round(time.time()-t,1))
