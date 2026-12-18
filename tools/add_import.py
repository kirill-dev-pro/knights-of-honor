"""Adds a DLL import (first in load order) to a PE32 exe by appending a new
section that holds a rebuilt import directory. The original descriptors keep
their thunk RVAs, so the original IAT is still filled where the code expects it.

Usage: python3 -I add_import.py <in.exe> <out.exe> <dll-name> <exported-function>
"""
import struct
import sys

src, dst, dll, func = sys.argv[1:5]
d = bytearray(open(src, 'rb').read())
pe = struct.unpack_from('<I', d, 0x3C)[0]
assert d[pe:pe + 4] == b'PE\0\0'
nsec = struct.unpack_from('<H', d, pe + 6)[0]
optsz = struct.unpack_from('<H', d, pe + 20)[0]
opt = pe + 24
assert struct.unpack_from('<H', d, opt)[0] == 0x10B, 'PE32 only'
sect_align, file_align = struct.unpack_from('<II', d, opt + 32)
dd = opt + 96  # data directories
imp_rva, imp_size = struct.unpack_from('<II', d, dd + 8)
secs = []
for i in range(nsec):
    o = opt + optsz + 40 * i
    vsize, va, rsize, rptr = struct.unpack_from('<IIII', d, o + 8)
    secs.append((o, va, vsize, rptr, rsize))
first_raw = min(s[3] for s in secs if s[3])
new_hdr = opt + optsz + 40 * nsec
assert new_hdr + 40 <= first_raw, 'no room for another section header'


def rva2off(rva):
    for o, va, vs, rp, rs in secs:
        if va <= rva < va + max(vs, rs):
            return rp + rva - va
    raise ValueError(hex(rva))


# existing descriptors
descs = []
off = rva2off(imp_rva)
while True:
    desc = bytes(d[off:off + 20])
    if desc == b'\0' * 20:
        break
    descs.append(desc)
    off += 20

align = lambda x, a: (x + a - 1) // a * a
last = max(secs, key=lambda s: s[1])
new_va = align(last[1] + max(last[2], last[4]), sect_align)
new_raw = align(len(d), file_align)

# layout of the new section
n_desc = len(descs) + 2
desc_tab = 0
int_off = 20 * n_desc
iat_off = int_off + 8
hint_off = iat_off + 8
hint = struct.pack('<H', 0) + func.encode() + b'\0'
if len(hint) % 2:
    hint += b'\0'
name_off = hint_off + len(hint)
body = bytearray(align(name_off + len(dll) + 1, 16))
struct.pack_into('<IIIII', body, 0, new_va + int_off, 0, 0, new_va + name_off, new_va + iat_off)
for i, desc in enumerate(descs):
    body[20 * (i + 1):20 * (i + 2)] = desc
struct.pack_into('<II', body, int_off, new_va + hint_off, 0)
struct.pack_into('<II', body, iat_off, new_va + hint_off, 0)
body[hint_off:hint_off + len(hint)] = hint
body[name_off:name_off + len(dll)] = dll.encode()
raw_size = align(len(body), file_align)
body += b'\0' * (raw_size - len(body))

hdr = bytearray(40)
hdr[0:8] = b'.rfix\0\0\0'
struct.pack_into('<IIII', hdr, 8, len(body), new_va, raw_size, new_raw)
struct.pack_into('<I', hdr, 36, 0xC0000040)  # initialised data, read, write
d[new_hdr:new_hdr + 40] = hdr
struct.pack_into('<H', d, pe + 6, nsec + 1)
struct.pack_into('<I', d, opt + 56, align(new_va + len(body), sect_align))  # SizeOfImage
struct.pack_into('<II', d, dd + 8, new_va, 20 * n_desc)  # import directory
struct.pack_into('<II', d, dd + 11 * 8, 0, 0)  # drop bound imports
struct.pack_into('<I', d, opt + 64, 0)  # checksum
d += b'\0' * (new_raw - len(d))
d += body
open(dst, 'wb').write(d)
print(f'added {dll}!{func}: new section .rfix at rva {new_va:#x}, {len(descs)} original descriptors kept')
