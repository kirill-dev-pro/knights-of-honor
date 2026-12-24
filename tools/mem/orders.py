"""Q40: записи orders.ps1 — приказы, миссии и бои армий живой игры раз в 3 с игрового времени.

orders.py o1.bin [держава]   сводка: сколько армий, распределение приказов и состояний
Модуль: samples(path) -> [(мс, [Army], [Battle])], поля — словарём по смещениям CArmy / CBattle.
"""
import collections
import gzip
import struct
import sys


class Obj:
    __slots__ = ("addr", "men", "squads", "raw")

    def __init__(self, addr, men, squads, raw):
        self.addr, self.men, self.squads, self.raw = addr, men, squads, raw

    def u8(self, o):
        return self.raw[o]

    def u16(self, o):
        return struct.unpack_from("<H", self.raw, o)[0]

    def i32(self, o):
        return struct.unpack_from("<i", self.raw, o)[0]

    def u32(self, o):
        return struct.unpack_from("<I", self.raw, o)[0]

    # CArmy
    id = property(lambda s: s.u32(0x1C))
    k = property(lambda s: s.u16(0x38))
    pos = property(lambda s: (s.i32(0x28), s.i32(0x2C)))
    p = property(lambda s: s.u16(0xFC))
    home = property(lambda s: s.u32(0xBC))
    order = property(lambda s: s.u32(0xCC))
    state = property(lambda s: s.u16(0xE0))
    mission = property(lambda s: (s.i32(0x138), s.u32(0x13C)))


def samples(path):
    f = gzip.open(path, "rb") if path.endswith(".gz") else open(path, "rb")
    out = []
    while True:
        h = f.read(16)
        if len(h) < 16:
            break
        m, t, n, k = struct.unpack("<4I", h)
        assert m == 0x4C504D53
        a, b = [], []
        ab = f.read(n * 0x180)
        bb = f.read(k * 0x204)
        if len(ab) < n * 0x180 or len(bb) < k * 0x204:
            break
        for i in range(n):
            r = ab[i * 0x180 : (i + 1) * 0x180]
            addr, men, sq = struct.unpack_from("<IHH", r)
            a.append(Obj(addr, men, sq, r[8:]))
        for i in range(k):
            r = bb[i * 0x204 : (i + 1) * 0x204]
            b.append(Obj(struct.unpack_from("<I", r)[0], 0, 0, r[4:]))
        out.append((t, a, b))
    return out


if __name__ == "__main__":
    s = samples(sys.argv[1])
    print(len(s), "снимков,", s[0][0], "…", s[-1][0], "мс; армий", len(s[-1][1]), "боёв", len(s[-1][2]))
    only = int(sys.argv[2]) if len(sys.argv) > 2 else None
    o, st = collections.Counter(), collections.Counter()
    for _, a, _ in s:
        for x in a:
            if x.home == 0 and (only is None or x.k == only):
                o[hex(x.order)] += 1
                st[x.state] += 1
    print("приказы", o.most_common(20))
    print("состояния", st.most_common(20))
