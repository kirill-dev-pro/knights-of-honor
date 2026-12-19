"""Sieges (CBattle type 1) from a KoH 1.05 memory dump: armies, squads, castle attrition (Q23e).

Usage:
  python3 sieges.py d.mem            # every siege: armies with soldiers per squad, castle towers
  python3 sieges.py --towers d.mem   # every province whose buildings have attritionbonus > 0

Per game second a besieging army loses sum(attritionbonus) / 1000 soldiers to the castle's
buildings (one random attacker army) plus the garrison squads' attrition (exe-notes §17).
Compare two dumps a known game time apart to check it live (`series.py`, `G+0x318`).
"""
import sys; sys.path.insert(0, '.')
from world import World
from rels import find_vt

BATTLE_VT, ARMY_VT = 0x7c4ffc, 0x7c2f2c


def lst(m, a):
    """{vt, n, head, tail}, node {object, next, prev}."""
    n = m.i32(a + 4); p = m.u32(a + 8); out = []
    while p and len(out) < n + 2:
        out.append(m.u32(p)); p = m.u32(p + 4)
    return out


def realm_by_castle(w, handle):
    for r in w.realms.values():
        if w.m.u32(r + 0x64) == handle: return r
    return None


def castle_attrition(w, r):
    """Buildings of province r with attritionbonus (description +0x18c)."""
    m = w.m; out = []
    for i in range(400):
        rec = w.C + 0xedb4 + i * 500
        try: bi = m.u32(rec + 4); at = m.i32(rec + 0x18c)
        except KeyError: break
        if at and w.has(r, bi):
            out.append((m.wstr(m.u32(rec + 0x94), 32), at))
    return out


def armies_by_id(w):
    byid = {}
    for a in find_vt(w.m, ARMY_VT):
        try: byid.setdefault(w.m.u32(a + 0x1c), []).append(a)
        except KeyError: pass
    return byid


def sieges(w):
    m = w.m; byid = armies_by_id(w); out = []
    for b in find_vt(m, BATTLE_VT):
        try:
            if m.i32(b + 0x40) != 1: continue
            d = dict(addr=b, cnt=m.i32(b + 0xc4), phase=m.i32(b + 0x44), start=m.u32(b + 0x54),
                     supply=m.i32(b + 0xa8), k=(m.i16(b + 0x80), m.i16(b + 0x82)),
                     mult=[m.i32(b + o) for o in range(0x84, 0x9c, 4)], castle=m.u32(b + 0xac), armies=[])
            for h in lst(m, b + 0xb0):
                for a in byid.get(h & 0xffffff, []):
                    sq = [(m.u8(s + 4), m.i16(s + 6)) for s in lst(m, a + 0x9c)]
                    d['armies'].append(dict(h=h, kid=m.i16(a + 0x38), state=m.i16(a + 0xe0), squads=sq))
            out.append(d)
        except KeyError:
            pass
    return out


if __name__ == '__main__':
    towers = sys.argv[1] == '--towers'
    w = World(sys.argv[-1]); m = w.m
    kn = lambda k: w.kname(k) if k in w.ks else k
    print('game time, ms:', m.u32(w.G + 0x318))
    if towers:
        for rid, r in sorted(w.realms.items()):
            at = castle_attrition(w, r)
            if at: print(rid, w.rname(r), kn(w.owner(r)), 'L', w.level(r), 'sum', sum(x[1] for x in at), at)
        sys.exit()
    for d in sieges(w):
        r = realm_by_castle(w, d['castle'])
        at = castle_attrition(w, r) if r else []
        print(f"siege {hex(d['addr'])} {kn(d['k'][0])} -> {kn(d['k'][1])} at {w.rname(r) if r else hex(d['castle'])}"
              f" cnt={d['cnt']} phase={d['phase']} supply={d['supply']} mult={d['mult']}"
              f" towers={sum(x[1] for x in at)} {at}")
        for a in d['armies']:
            print(f"   army {hex(a['h'])} {kn(a['kid'])} state={a['state']} soldiers={sum(s[1] for s in a['squads'])}"
                  f" squads(type, soldiers)={a['squads']}")
