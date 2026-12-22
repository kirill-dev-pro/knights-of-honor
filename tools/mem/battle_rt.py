"""Parse samples of a live realtime battle (battle_rt.ps1, Q28).

  python3 battle_rt.py b.bin tick     # squad tick period: counter +0x1a8 against the game clock
  python3 battle_rt.py b.bin squads   # squads, first and last sample
  python3 battle_rt.py b.bin moves    # squad speed per walk mode, stamina per tick
"""
import struct, sys
from collections import defaultdict

UNIT_VT = {0x7fa6b4: 'unit', 0x7f853c: 'ranged', 0x7f8ccc: 'tower', 0x7f8024: 'ladder'}


class Sq:
    def __init__(s, a, b):
        u = lambda o, f='<i': struct.unpack_from(f, b, o)[0]
        s.a, s.b, s.h, s.flags = a, b, u(0x1c, '<I'), u(0x20, '<I')
        s.x, s.y, s.k = u(0x28), u(0x2c), u(0x64, '<h')
        s.type, s.n, s.lvl, s.morale = b[0x9c], u(0x9e, '<H'), u(0xa0), u(0xa8)
        s.army, s.status, s.arrows, s.hp = u(0xd8, '<I'), u(0xe8, '<h'), u(0xf4), u(0xfc)
        s.enemy, s.form, s.tent = u(0x11c, '<I'), u(0x120, '<I'), u(0x13c, '<I')
        s.mode, s.bits, s.tick, s.stam, s.charge = u(0x150), u(0x154, '<I'), u(0x1a8), u(0x1b0), u(0x1b4)
        s.moved = u(0x6c, '<I')
        s.ok = u(0, '<I') == 0x7f4a14 and s.n < 200 and 0 <= s.x < 20000


class Un:
    def __init__(s, a, b):
        u = lambda o, f='<i': struct.unpack_from(f, b, o)[0]
        s.a, s.b, s.vt, s.h = a, b, u(0, '<I'), u(0x1c, '<I')
        s.flags, s.x, s.y, s.k = u(0x20, '<I'), u(0x28), u(0x2c), u(0x64, '<h')
        s.state, s.squad, s.defn = u(0x44, '<I'), u(0x98, '<I'), u(0x14, '<I')
        s.ok = s.vt in UNIT_VT and 0 <= s.x < 20000


def samples(path):
    d = open(path, 'rb').read(); o = 0
    while o + 17 <= len(d):
        assert d[o:o+1] == b'S'
        w, g, ns, nu = struct.unpack_from('<4I', d, o + 1); o += 17
        if o + ns * 0x1c4 + nu * 0xc4 > len(d): break
        sq = []
        for _ in range(ns):
            sq.append(Sq(struct.unpack_from('<I', d, o)[0], d[o+4:o+0x1c4])); o += 0x1c4
        un = []
        for _ in range(nu):
            un.append(Un(struct.unpack_from('<I', d, o)[0], d[o+4:o+0xc4])); o += 0xc4
        yield w, g, [s for s in sq if s.ok], [x for x in un if x.ok]


def main():
    ss = list(samples(sys.argv[1])); cmd = sys.argv[2]
    print(f'{len(ss)} samples, wall {ss[-1][0]-ss[0][0]} ms, game {ss[-1][1]-ss[0][1]} ms')
    if cmd == 'tick':
        f, l = {s.a: (g, s) for _, g, sq, _ in ss[:1] for s in sq}, ss[-1]
        for s in l[2]:
            if s.a in f and s.tick > f[s.a][1].tick:
                g0, s0 = f[s.a]; print(hex(s.a), 'type', s.type, 'ticks', s.tick - s0.tick, 'game ms per tick %.1f' % ((l[1]-g0)/(s.tick-s0.tick)))
    elif cmd == 'squads':
        for i in (0, -1):
            print('--- game', ss[i][1])
            for s in ss[i][2]:
                print(f'{s.a:x} k{s.k} type {s.type:2} n {s.n:2} lvl {s.lvl} mor {s.morale:3} st {s.status} mode {s.mode} bits {s.bits:x} stam {s.stam} ch {s.charge} arr {s.arrows} ({s.x},{s.y}) enemy {s.enemy:x} h {s.h:x}')
    elif cmd == 'moves':
        last = {}; sp = defaultdict(list); st = defaultdict(list)
        for _, g, sq, _ in ss:
            for s in sq:
                p = last.get(s.a)
                if p is None: last[s.a] = (g, s); continue
                g0, s0 = p
                if g - g0 < 1000: continue
                if s.mode == s0.mode and s.status == s0.status:
                    d = ((s.x-s0.x)**2 + (s.y-s0.y)**2) ** .5
                    sp[(s.type, s.mode, s.status)].append(d * 1000 / (g - g0))
                    if s.tick > s0.tick: st[(s.mode, s.status)].append((s.stam - s0.stam) / (s.tick - s0.tick))
                last[s.a] = (g, s)
        for k, v in sorted(sp.items()):
            v.sort(); print('type %d mode %d status %d: n %d median %.1f max %.1f px/s' % (*k, len(v), v[len(v)//2], v[-1]))
        for k, v in sorted(st.items()):
            v.sort(); print('mode %d status %d: stamina per tick median %.2f (%.2f .. %.2f)' % (*k, v[len(v)//2], v[0], v[-1]))


if __name__ == '__main__': main()
