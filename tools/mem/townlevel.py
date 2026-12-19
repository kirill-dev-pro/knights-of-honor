"""Town level rule check on a KoH 1.05 memory dump (Q23e, exe-notes §18).

Usage: python3 townlevel.py d.mem [-v]

L (castle +0x40, town1 = 0) = floor(11 * N / 18), N = occupied building slots (!= -1)
of the 18 in the province (+0x1c0: data +0x1c4, count +0x1c8). Prints the (N, L) histogram
and every province where the rule does not hold.
"""
import sys; sys.path.insert(0, '.')
from collections import Counter
from world import World

w = World(sys.argv[1]); m = w.m
hist = Counter(); bad = []
for rid, r in sorted(w.realms.items()):
    L = w.level(r)
    if L is None: continue
    d = m.u32(r + 0x1c4); n = m.u32(r + 0x1c8)
    N = sum(1 for i in range(n) if m.i32(d + 4 * i) != -1)
    hist[(N, L)] += 1
    if L != 11 * N // 18: bad.append((rid, w.rname(r), N, L))
    if '-v' in sys.argv: print(rid, w.rname(r), 'slots', n, 'N', N, 'L', L)
print('game time, ms:', m.u32(w.G + 0x318), ' provinces:', sum(hist.values()), ' rule fails:', len(bad))
print(' '.join(f'({a},{b}) {c}' for (a, b), c in sorted(hist.items())))
for b in bad: print('  fails:', b)
