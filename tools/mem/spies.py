"""Spies, prisoners and hire counters from a KoH 1.05 memory dump (Q23e).

Usage: python3 spies.py d.mem

Prints:
- every kingdom's queue of foreign spies waiting to infiltrate (+0x34c) with each spy's
  owner, stars (+0x6c), target (+0x6e), puppet id (+0x78; ids, not pointers);
- hire counters since the game was loaded: +0x174 all hires, +0x170 hires taken over
  by a waiting spy, +0x16c hires with a non-empty queue that no spy took
  (the counters are not saved: they start at 0 after a load);
- all spies and puppets (+0x74 master id / +0x78 puppet id);
- every prisoner (class 6) with jailer, tortures and the ransom price by the formula
  of FUN_0062d910 / FUN_005a4710 (exe-notes §16).
"""
import sys; sys.path.insert(0, '.')
from world import World
from court import CLS

# econst.in2: RelCostGoldTribute1..5, RelGoldTribute1..5, RelCostBase, Tax1
REL_COST = {1: 180, 2: 160, 3: 140, 4: 120, 5: 100}
REL_GOLD = {1: 50, 2: 100, 3: 250, 4: 500, 5: 1000}
REL_COST_BASE = 80
TAX1 = 5


def queue(m, kp):
    n = m.u32(kp + 0x34c + 4); node = m.u32(kp + 0x34c + 8); out = []
    while node and len(out) < 64:
        out.append(m.u32(node)); node = m.u32(node + 4)
    return n, out


def cap_table(w):
    m = w.m; a = w.C + 0x8bf78; d = m.u32(a + 4); n = m.u32(a + 0x10)
    return [(m.i32(d + 8 * i), m.i32(d + 8 * i + 4)) for i in range(n)]


def interp(pts, x):
    """FUN_005d0020: linear between the two points around x, clamped segment at the ends."""
    if len(pts) == 1: return pts[0][1]
    i = 0
    while i + 1 < len(pts) - 1 and x > pts[i + 1][0]: i += 1
    (x0, y0), (x1, y1) = pts[i], pts[i + 1]
    return int((y1 - y0) * (x - x0) / (x1 - x0)) + y0


def roundup(p):
    """FUN_005a2a60."""
    step = 10 if p <= 1000 else (100 if p < 10000 else 1000)
    return -(-p // step) * step


def ransom_sort(m, kn):
    """FUN_0062d850: 3 for a family member, marshal by level, others by stars."""
    if m.u32(kn + 0x2c): return 3
    cls = m.i32(kn + 0x18) if m.i32(kn + 0x14) == 6 else m.i32(kn + 0x14)
    if cls == 1:
        lv = m.u8(kn + 0xb2)
        return 1 if lv <= 4 else (2 if lv <= 12 else 3)
    stars = m.u8(kn + {4: 0x84, 5: 0x96, 8: 0x96, 7: 0xa4, 2: 0xa5, 3: 0x6c}.get(cls, 0xb2))
    return 1 if stars <= 1 else (2 if stars <= 3 else 3)


def ransom(w, kn):
    m = w.m; kp = w.ks.get(m.i16(kn + 0x1c))
    if not kp: return None
    i = ransom_sort(m, kn) + 2
    income = TAX1 * m.i32(kp + 0x130) // 100 + m.i32(kp + 0xb8) - m.i32(kp + 0x94)
    cap = interp(cap_table(w), income)
    return roundup(REL_COST[i] * REL_COST_BASE // 100 * cap // 100 * REL_GOLD[i] // 1000), income, cap, i - 2


if __name__ == '__main__':
    w = World(sys.argv[1]); m = w.m
    kn = lambda k: w.kname(k) if k in w.ks else k
    print('game time, ms:', m.u32(w.G + 0x318), ' player:', kn(m.i16(w.G + 0x1ac)))
    print('\n# queues (+0x34c) and hires since load (+0x174 all, +0x170 by a spy, +0x16c queue but no spy)')
    for kid, kp in sorted(w.ks.items()):
        try:
            n, q = queue(m, kp); a, b, c = m.i32(kp + 0x16c), m.i32(kp + 0x170), m.i32(kp + 0x174)
        except KeyError:
            continue
        if n or c:
            spies = [f"{kn(m.i16(s + 0x1c))} {m.u8(s + 0x6c)}* puppet={hex(m.u32(s + 0x78))}" for s in q]
            print(f"{kid:3d} {kn(kid):16s} hires={c} by_spy={b} missed={a} queue={n} {spies}")
    print('\n# knights with a master or a puppet, and prisoners')
    seen = set()
    for kid, kp in sorted(w.ks.items()):
        for i in range(9):
            try: k = m.u32(kp + 0x1d0 + 4 * i)
            except KeyError: continue
            if not k or k in seen: continue
            seen.add(k); c = m.i32(k + 0x14)
            if c == 6:
                r = ransom(w, k)
                print(f"prisoner {hex(k)} of {kn(m.i16(k + 0x1c))} ({CLS.get(m.i32(k + 0x18))}) jailer={kn(m.i16(k + 0xac))}"
                      f" since={m.u32(k + 0xa8)} tortures={m.u16(k + 0xae)} ransom={r}")
            elif m.u32(k + 0x74) or m.u32(k + 0x78) or c == 3:
                print(f"{CLS.get(c, c)} {hex(k)} of {kn(m.i16(k + 0x1c))} at {kn(kid)}: stars={m.u8(k + 0x6c)}"
                      f" target={kn(m.i16(k + 0x6e))} master={hex(m.u32(k + 0x74))} puppet={hex(m.u32(k + 0x78))}"
                      f" last={kn(m.i16(k + 0x82))}")
