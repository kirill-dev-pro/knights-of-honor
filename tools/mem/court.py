import sys; sys.path.insert(0,'.')
from world import World
CLS={1:'marshal',2:'builder',3:'spy',4:'merchant',5:'cleric',6:'prisoner',7:'landlord',8:'patriarch',9:'pope',10:'crusader'}
LV={4:0x84,5:0x96,8:0x96,7:0xa4,2:0xa5,3:0x6c}
def court(w,kid):
    m=w.m; k=w.ks[kid]; out=[]
    for i in range(9):
        n=m.u32(k+0x1d0+4*i)
        if not n: out.append(None); continue
        c=m.i32(n+0x14); c2=m.i32(n+0x18) if c==6 else c
        lv=m.u8(n+LV.get(c2,0xb2))
        out.append(dict(slot=i,addr=hex(n),cls=CLS.get(c,c),level=lv,x88=m.i32(n+0x88),target=m.i16(n+0x94)))
    return out
if __name__=='__main__':
    w=World(sys.argv[1])
    for d in court(w,int(sys.argv[2]) if len(sys.argv)>2 else 1):
        if d: print(d, w.kname(d['target']) if d['target'] in w.ks else '')
