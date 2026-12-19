import sys, math; sys.path.insert(0,'.')
from kingdoms import load, name
class World:
    def __init__(s, path):
        s.m,s.G,s.W,s.ks=load(path); m=s.m
        s.C=m.u32(0x914298)
        s.mgr=m.u32(s.G+0x2dc)
        rd=m.u32(s.W+0x24+4); rn=m.u32(s.W+0x24+8)
        s.realms={}
        for i in range(rn):
            r=m.u32(rd+4*i)
            if r: s.realms[m.i16(r+0x20)]=r
    def castle(s,r):
        m=s.m; h=m.u32(r+0x64)
        if (h>>24)!=0: return None
        idx=h-m.u32(s.mgr+0x14)
        if idx<0 or idx>=m.u32(s.mgr+0x10): return None
        o=m.u32(m.u32(s.mgr+8)+4*idx)
        return o-0x18 if o else None
    def level(s,r):
        c=s.castle(r); return s.m.u16(c+0x40) if c else None
    def bidx(s,asset):
        m=s.m; i=m.i32(s.C+0x8bdd8+4*asset)
        if i==-1: return None
        return m.u32(s.C+0xedb4+i*500+4)
    def has(s,r,bi):
        m=s.m; cont=r+0x1ac; d=m.u32(cont+4); n=m.u32(cont+8)
        if bi>=n: return False
        return m.u32(d+4*bi)!=0
    def owner(s,r): return s.m.i16(r+0x2a)
    def rname(s,r): return s.m.wstr(s.m.u32(r+0x10),24)
    def kname(s,kid): return name(s.m,s.ks[kid])
    def realms_of(s,kid): return [r for i,r in sorted(s.realms.items()) if s.owner(r)==kid]
