import struct, bisect, mmap
class Mem:
    def __init__(self, path):
        f = open(path, 'rb'); self.mm = mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ)
        self.regs = []  # (base, size, fileoff)
        o = 0; n = len(self.mm)
        while o < n:
            b, s = struct.unpack_from('<II', self.mm, o); o += 8
            self.regs.append((b, s, o)); o += s
        self.regs.sort(); self.bases = [r[0] for r in self.regs]
    def off(self, a):
        k = bisect.bisect_right(self.bases, a) - 1
        if k < 0: return None
        b, s, fo = self.regs[k]
        if a < b + s: return fo + a - b
        return None
    def has(self, a): return self.off(a) is not None
    def bytes(self, a, n):
        o = self.off(a)
        if o is None: raise KeyError(hex(a))
        return self.mm[o:o+n]
    def u32(self, a): return struct.unpack('<I', self.bytes(a, 4))[0]
    def i32(self, a): return struct.unpack('<i', self.bytes(a, 4))[0]
    def u16(self, a): return struct.unpack('<H', self.bytes(a, 2))[0]
    def i16(self, a): return struct.unpack('<h', self.bytes(a, 2))[0]
    def u8(self, a): return self.bytes(a, 1)[0]
    def f32(self, a): return struct.unpack('<f', self.bytes(a, 4))[0]
    def wstr(self, a, maxn=64):
        b = self.bytes(a, maxn*2); s = b.decode('utf-16le', 'replace')
        return s.split('\0')[0]
