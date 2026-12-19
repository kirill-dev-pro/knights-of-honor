import sys; sys.path.insert(0,'.')
from kmem import Mem
def load(path):
    m=Mem(path)
    G=m.u32(0x912e94); W=m.u32(G+0x1a4)
    kd=m.u32(W+0x1a8+4); kn=m.u32(W+0x1a8+8)
    ks={}
    for i in range(kn):
        k=m.u32(kd+4*i)
        if k: ks[m.i16(k+0x20)]=k
    return m,G,W,ks
def name(m,k): return m.wstr(m.u32(k+0x10),24)
def F(m,k,i): return m.i32(k+4*i)
BOOK=[('gold',0xe),('dgold',0x15),('wartax',0x23),('tax',0x25),('towns',0x26),('x27',0x27),('trade',0x28),('king',0x29),('power',0x2a),('vass',0x2b),('relig',0x2c),('orth',0x2d),('TOTAL',0x2e),('w2f',0x2f),('w30',0x30),('w31',0x31),('w32',0x32),('w33',0x33),('exo',0x34),('x35',0x35),('tosuz',0x36),('x37',0x37),('infl',0x38),('infl%',0x39),('EXP',0x3a),('NET',0x3b),('pop',0x4c)]
if __name__=='__main__':
    m,G,W,ks=load(sys.argv[1])
    me=m.i16(G+0x1ac); print('player id',me)
    for kid,k in sorted(ks.items()):
        suz=m.i16(k+0x2b8)
        sel = (kid==me) or suz or (len(sys.argv)>2 and name(m,k) in sys.argv[2:])
        if not sel: continue
        print(kid,name(m,k),'suz=',suz,'relst',F(m,k,0xa6),'KP',F(m,k,0xca)/100000,'taxrate',m.u8(k+0x59*4))
        print('   ',' '.join(f'{n}={F(m,k,o)}' for n,o in BOOK))
