import sys, struct; sys.path.insert(0,'.')
from kingdoms import load, name
def find_vt(m, vt):
    pat=struct.pack('<I',vt); out=[]
    for b,s,fo in m.regs:
        data=m.mm[fo:fo+s]; i=data.find(pat)
        while i!=-1:
            if i%4==0: out.append(b+i)
            i=data.find(pat,i+1)
    return out
def rels(m,ks):
    byaddr={v:k for k,v in ks.items()}
    R={}
    for a in find_vt(m,0x7ed20c):
        k1=m.u32(a+8); k2=m.u32(a+0xc)
        if k1 in byaddr and k2 in byaddr:
            R[(byaddr[k1],byaddr[k2])]=a
    return R
if __name__=='__main__':
    m,G,W,ks=load(sys.argv[1])
    R=rels(m,ks); print(len(R),'relations')
    me=1
    for (a,b),r in sorted(R.items()):
        if me in (a,b):
            o=b if a==me else a
            print(f"{name(m,ks[o]):14s} state={m.i32(r+0x10)} rel={m.i32(r+0x1c)} relbuf={m.i32(r+0x24)} trade={m.u8(r+0x2c)} tradepct={m.i32(r+0x30)} borders={m.i16(r+0x36)} c38={m.i32(r+0x38)}")
