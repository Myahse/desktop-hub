"""Trains Momo's own model from zero (python train.py), checks it on exam.txt, writes ../src/momo.brain.
A sentence goes in word by word (pieces of words, hashed), two layers read it in both directions, and
out come what you want and which words are the file, the folder, the new name, what to note, and when."""
import re, random, struct, sys, time, os
import numpy as np, torch, torch.nn as nn, torch.nn.functional as TF
from multiprocessing import Pool
import sentences as S
HERE=os.path.dirname(os.path.abspath(__file__))
BUCKETS,DIM,HID,SHAPES=16384,64,96,8
TAGS=['O']+[b+t for t in 'IFTNXW' for b in 'BI']      # O BI II BF IF ...
MAXW,MAXG=40,24
SEP=set(' \t\r\n,;!?"()«»[]“”')
CLIT=re.compile(r"-(le|la|les|moi|toi|tu|vous|il|lui|leur|en)$",re.I)
def words(s):
    """[(start, end, in quotes)]: src/mind.rs cuts the same way"""
    out,i,q=[],0,False
    while i<len(s):
        c=s[i]
        if c in SEP:
            if c in '"“”«»': q=not q
            i+=1; continue
        j=i
        while j<len(s) and s[j] not in SEP:
            j+=1
            if s[j-1] in "'’": break
        a,b=i,j; i=j
        while a<b and s[a] in ".:'’-": a+=1
        while b>a and s[b-1] in ".:": b-=1
        if a>=b: continue
        cut=[]; t=s[a:b]
        while True:
            m=CLIT.search(t)
            if not m or m.start()==0: break
            cut.append((a+m.start()+1,a+len(t))); t=t[:m.start()]
        out.append((a,a+len(t),q)); out+= [(x,y,q) for x,y in reversed(cut)]
    return out[:MAXW]
def fnv(b):
    h=0x811c9dc5
    for c in b: h=((h^c)*0x01000193)&0xffffffff
    return h
_c={}
def grams(w):
    """a word's pieces, as places in the table (0 is empty)"""
    k=_c.get(w)
    if k is None:
        x='<'+''.join('0' if c.isdigit() else c for c in S.fold(w.lower()).replace('’',"'"))+'>'
        g=[x]+[x[i:i+n] for n in (2,3,4) for i in range(len(x)-n+1)]
        k=[fnv(t.encode())%(BUCKETS-1)+1 for t in g[:MAXG]]
        if len(_c)<400000: _c[w]=k
    return k
def shape(w,q,i,n):
    return [w[0].isupper(),len(w)>1 and w.isupper(),any(c.isdigit() for c in w),w.isdigit(),bool(re.search(r"\w\.[A-Za-z0-9]{1,5}$",w)),q,i==0,i==n-1]
def encode(s):
    ws=words(s); return [grams(s[a:b]) for a,b,_ in ws],[shape(s[a:b],q,i,len(ws)) for i,(a,b,q) in enumerate(ws)],ws
def one(_=0):
    s,k,sp=S.make()
    # a slip of the finger, outside file names
    if random.random()<.18:
        ws=words(s)
        if ws:
            a,b,_q=random.choice(ws); t=S.typo(s[a:b]); d=len(t)-(b-a); s=s[:a]+t+s[b:]
            sp=[(g,x+(d if x>=b else 0),y+(d if y>=b else 0)) for g,x,y in sp]
    g,h,ws=encode(s); tags=[]; prev=None
    for a,b,_q in ws:
        hit=next((i for i,(t,x,y) in enumerate(sp) if a<y and b>x),None)
        tags.append(0 if hit is None else TAGS.index(('I' if hit==prev else 'B')+sp[hit][0])); prev=hit
    return g,h,tags,S.INTENTS.index(k)
def batch(seed,n=4096):
    random.seed(seed)
    G=np.zeros((n,MAXW,MAXG),np.int16); H=np.zeros((n,MAXW,SHAPES),np.bool_); T=np.full((n,MAXW),-1,np.int8); K=np.zeros(n,np.int64); L=np.zeros(n,np.int64)
    r=0
    while r<n:
        g,h,t,k=one()
        if not g: continue
        L[r]=len(g); K[r]=k; T[r,:len(t)]=t; H[r,:len(h)]=h
        for i,x in enumerate(g): G[r,i,:len(x)]=x
        r+=1
    m=L.max(); return G[:,:m],H[:,:m],T[:,:m],K,L
class Mind(nn.Module):
    def __init__(s):
        super().__init__()
        s.emb=nn.Embedding(BUCKETS,DIM,padding_idx=0); nn.init.normal_(s.emb.weight,std=.1); s.emb.weight.data[0]=0
        s.shape=nn.Linear(SHAPES,DIM); s.g1=nn.GRU(DIM,HID,batch_first=True,bidirectional=True); s.g2=nn.GRU(2*HID,HID,batch_first=True,bidirectional=True)
        s.tag=nn.Linear(2*HID,len(TAGS)); s.want=nn.Linear(4*HID,len(S.INTENTS)); s.drop=nn.Dropout(.2)
    def forward(s,G,H,L):
        n=(G>0).sum(-1,keepdim=True).clamp(min=1); x=s.emb(G).sum(2)/n.sqrt()
        if s.training: # sometimes a word is new to it
            x=x*(torch.rand(x.shape[:2],device=x.device)>.04)[...,None]
        x=s.drop(x+s.shape(H.float()))
        for g in (s.g1,s.g2):
            p=nn.utils.rnn.pack_padded_sequence(x,L.cpu(),batch_first=True,enforce_sorted=False)
            x=s.drop(nn.utils.rnn.pad_packed_sequence(g(p)[0],batch_first=True,total_length=G.shape[1])[0])
        m=(torch.arange(G.shape[1],device=G.device)[None]<L.to(G.device)[:,None])[...,None]
        top=x.masked_fill(~m,-1e4).max(1)[0]; mean=(x*m).sum(1)/m.sum(1)
        return s.tag(x),s.want(torch.cat([top,mean],-1))
def exam(path=HERE+'/exam.txt'):
    for l in open(path,encoding='utf8'):
        if l.startswith('#') or '|' not in l: continue
        k,t=l.rstrip('\n').split(' | ',1); out='';sp=[]
        for a,g,x,b in re.findall(r"([^\[]*)(?:\[(\w):([^\]]*)\])?()",t):
            out+=a
            if g: sp.append((g,len(out),len(out)+len(x))); out+=x
        yield k,out,sp
def check(net,dev,show=False,path=HERE+'/exam.txt'):
    net.eval(); ok=wi=ws_=0; bad=[]
    with torch.no_grad():
        for k,s,sp in exam(path):
            g,h,ws=encode(s); G=torch.zeros(1,len(g),MAXG,dtype=torch.long,device=dev)
            for i,x in enumerate(g): G[0,i,:len(x)]=torch.tensor(x)
            t,w=net(G,torch.tensor([h],device=dev),torch.tensor([len(g)])); p=w.softmax(-1)[0]; got=S.INTENTS[p.argmax()]
            tg=[TAGS[i][-1] for i in t[0].argmax(-1).tolist()]
            want=[next((q for q,x,y in sp if a<y and b>x),'O') for a,b,_ in ws]
            same=tg==want if k not in('plan','other') else True
            ok+=got==k; wi+=got==k and same; ws_+=1
            if got!=k or not same: bad.append(f"  {k}>{got} {p.max():.2f} | {s} | {' '.join(tg)}"+('' if same else '  WANT '+' '.join(want)))
    if show: print('\n'.join(bad))
    net.train(); return ok/ws_,wi/ws_
def save(net,path):
    """table in 8 bits (one scale a row), the rest in 32-bit floats, in this order"""
    d={k:v.detach().cpu().numpy().astype('<f4') for k,v in net.state_dict().items()}
    with open(path,'wb') as f:
        names=','.join(S.INTENTS).encode(); f.write(b'MOMO1'+struct.pack('<5I',BUCKETS,DIM,HID,SHAPES,len(names))+names)
        e=d.pop('emb.weight'); sc=np.abs(e).max(1).clip(1e-8)/127; f.write(sc.astype('<f4').tobytes()+np.round(e/sc[:,None]).astype('i1').tobytes())
        for k in d: f.write(d[k].tobytes())
    print('saved',os.path.getsize(path)>>10,'KB',list(d))
if __name__=='__main__':
    steps=int(sys.argv[1]) if len(sys.argv)>1 else 6000; dev='cuda' if torch.cuda.is_available() else 'cpu'; BS=1024 if dev=='cuda' else 256
    if dev=='cpu': torch.set_num_threads(8)
    torch.manual_seed(0); net=Mind().to(dev); print(sum(p.numel() for p in net.parameters())/1e6,'M numbers')
    old=os.path.expanduser('~/momo-brain/mind.pt')
    if '--on' in sys.argv and os.path.exists(old): # goes on from the last one (new intents start fresh)
        d=torch.load(old); mine=net.state_dict()
        net.load_state_dict({k:v if v.shape==mine[k].shape else mine[k] for k,v in d.items()})
    opt=torch.optim.AdamW(net.parameters(),lr=3e-3,weight_decay=.01); sch=torch.optim.lr_scheduler.OneCycleLR(opt,3e-3,total_steps=steps,pct_start=.08)
    t0=time.time(); st=0
    with Pool(5) as pool:
        # a few ready ahead, never more: they are made faster than they are used
        ahead=[pool.apply_async(batch,(i,)) for i in range(8)]
        for i in range(8,10**6):
            G,H,T,K,L=ahead.pop(0).get(); ahead.append(pool.apply_async(batch,(i,)))
            G=torch.from_numpy(G.astype(np.int64)).to(dev); H,T,K,L=[torch.from_numpy(x).to(dev) for x in (H,T,K,L)]
            for i in range(0,len(K),BS):
                t,w=net(G[i:i+BS],H[i:i+BS],L[i:i+BS])
                loss=TF.cross_entropy(w,K[i:i+BS],label_smoothing=.03)+TF.cross_entropy(t.flatten(0,1),T[i:i+BS].flatten().long(),ignore_index=-1)*2
                opt.zero_grad(set_to_none=True); loss.backward(); nn.utils.clip_grad_norm_(net.parameters(),1.); opt.step(); sch.step(); st+=1
                if st%500==0 or st==steps: print(st,f"loss {loss.item():.3f} exam want {check(net,dev)[0]:.3f} all {check(net,dev)[1]:.3f} {time.time()-t0:.0f}s",flush=True)
                if st>=steps: break
            if st>=steps: break
        pool.terminate()
    check(net,dev,True); torch.save(net.state_dict(),os.path.expanduser('~/momo-brain/mind.pt')); save(net,HERE+'/../src/momo.brain')
