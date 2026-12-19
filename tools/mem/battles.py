import sys; sys.path.insert(0,'.')
from world import World
from rels import find_vt
def battles(w):
    m=w.m; out=[]
    for b in find_vt(w.m,0x7c4ffc):
        try:
            t=m.i32(b+0x40)
            if t not in (1,2,3): continue
            out.append(dict(addr=b,type=t,phase=m.i32(b+0x44),start=m.u32(b+0x54),supply=m.i32(b+0xa8),cnt=m.i32(b+0xc4),
                            k1=m.i16(b+0x80),k2=m.i16(b+0x82),a0=m.i32(b+0xa0),a4=m.i32(b+0xa4),castle=hex(m.u32(b+0xac))))
        except KeyError: pass
    return out
if __name__=='__main__':
    w=World(sys.argv[1])
    for d in battles(w):
        kn=lambda k: w.kname(k) if k in w.ks else k
        print(d['type'],d['phase'],'supply',d['supply'],'cnt',d['cnt'],'start',d['start'],kn(d['k1']),'->',kn(d['k2']),hex(d['addr']),d['castle'])
