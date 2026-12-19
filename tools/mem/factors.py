import sys; sys.path.insert(0,'.')
from world import World
def flist(m, base):
    out=[]; n=m.u32(base+8)
    while n:
        o=m.u32(n); out.append((o, m.u32(o+0xc), m.u16(o+8), m.u16(o+0xa))); n=m.u32(n+4)
    return out
if __name__=='__main__':
    w=World(sys.argv[1]); m=w.m
    pk=m.i16(w.G+0x1ac); k=w.ks[pk]
    print('kingdom', w.kname(pk), [(t,a,b) for o,t,a,b in flist(m,k+0x260)])
    for r in w.realms_of(pk):
        print(f"  {w.rname(r):12s} risk {-m.i32(r+0xec):3d}", [(t,a,b) for o,t,a,b in flist(m,r+0x164)])
