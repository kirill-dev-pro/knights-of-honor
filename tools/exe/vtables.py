#!/usr/bin/env python3
"""Find the virtual tables of a class in KoH.exe through MSVC RTTI.

Ghidra 12.2 does not label the vftables of this build, so we walk RTTI by hand:
type descriptor = address of ".?AV<Class>@@" minus 8; a complete object
locator (COL) is a dword in .rdata/.data that points to it at COL+12, with
signature 0 at COL; the vtable starts 4 bytes after the dword that points to
the COL. COL+4 is the this-offset (0 = primary vtable).

Usage:
    vtables.py KoH.exe <slots> <Class> [<Class> ...]
    vtables.py KoH.exe owner 0x0057f610      which vtable slot holds a function
"""
import struct
import sys

# KoH.exe 1.05.1532 (MD5 f70cc443607bfdcbf1e6ce4a6e6e4646): (va, file offset, size)
SECTIONS = [
    (0x401000, 0x400, 0x37D200),    # .text
    (0x77F000, 0x37D600, 0xD9600),  # .rdata
    (0x859000, 0x456C00, 0x11A00),  # .data (file part)
    (0x9AD000, 0x468600, 0x200),
    (0x9AE000, 0x468800, 0x9F000),
]
TEXT = (0x401000, 0x77F000)
DATA = (0x77F000, 0x859000 + 0x11A00)


class Exe:
    def __init__(self, path):
        self.data = open(path, "rb").read()

    def v2o(self, v):
        for va, po, sz in SECTIONS:
            if va <= v < va + sz:
                return v - va + po
        return None

    def o2v(self, o):
        for va, po, sz in SECTIONS:
            if po <= o < po + sz:
                return o - po + va
        return None

    def u32(self, v):
        return struct.unpack_from("<I", self.data, self.v2o(v))[0]

    def find_dw(self, val, lo=DATA[0], hi=DATA[1]):
        pat = struct.pack("<I", val)
        res, i = [], 0
        while True:
            i = self.data.find(pat, i)
            if i < 0:
                return res
            v = self.o2v(i)
            if v and lo <= v < hi and i % 4 == 0:
                res.append(v)
            i += 1

    def is_code(self, v):
        return TEXT[0] <= v < TEXT[1]

    def vtables(self, cls):
        name = (".?AV%s@@" % cls).encode() + b"\0"
        td = self.o2v(self.data.find(name)) - 8
        cols = [c - 12 for c in self.find_dw(td) if self.u32(c - 12) == 0]
        return [(self.u32(col + 4), ref + 4) for col in cols for ref in self.find_dw(col)]

    def slots(self, vt, n):
        out = []
        for k in range(n):
            f = self.u32(vt + 4 * k)
            if not self.is_code(f):
                break
            out.append(f)
        return out

    def owner(self, func):
        for x in self.find_dw(func):
            v = x
            while self.is_code(self.u32(v - 4)):
                v -= 4
            col = self.u32(v - 4)
            td = self.u32(col + 12)
            o = self.v2o(td + 8)
            yield v, x - v, self.data[o:o + 80].split(b"\0")[0].decode()


def main():
    exe = Exe(sys.argv[1])
    if sys.argv[2] == "owner":
        for vt, slot, cls in exe.owner(int(sys.argv[3], 16)):
            print(f"{cls} vtable {vt:08x} slot +0x{slot:x}")
        return
    n = int(sys.argv[2])
    for cls in sys.argv[3:]:
        for off, vt in exe.vtables(cls):
            print(f"== {cls} vtable {vt:08x} (this-offset {off})")
            for k, f in enumerate(exe.slots(vt, n)):
                print(f"  +0x{4 * k:03x} FUN_{f:08x}")


if __name__ == "__main__":
    main()
