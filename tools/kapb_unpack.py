"""Unpacks Knights of Honor (2004) .pak archives (magic "KAPB").

Layout (reverse-engineered from the demo's packs):
  header, 0x80 bytes:  "KAPB", u32 index_offset, u32 index_size, u32 version(=1), zero padding
  (the index at the end repeats the names/offsets; entries are walked directly)
  entries, back to back until EOF:
    u32  entry_size      bytes from the start of this entry to the next one
    u32  reserved        (0)
    u8   flags           1 = stored as is
    u32  data_size
    u8   name_len        in UTF-16 code units
    utf16le name         e.g. "Defs/Air/archer_fire.def"
    data_size bytes

Usage: python3 -I kapb_unpack.py <pak> <out-dir> [--list]
"""
import os
import struct
import sys
import zlib
from collections import Counter

pak, out = sys.argv[1], sys.argv[2]
list_only = '--list' in sys.argv
d = open(pak, 'rb').read()
assert d[:4] == b'KAPB', 'not a KAPB pack'
index_off = struct.unpack_from('<I', d, 4)[0]
pos = 0x80
flags = Counter()
n = 0
total = 0
while pos + 14 <= min(index_off, len(d)):
    entry_size, reserved = struct.unpack_from('<II', d, pos)
    flag = d[pos + 8]
    data_size = struct.unpack_from('<I', d, pos + 9)[0]
    name_len = d[pos + 13]
    name = d[pos + 14:pos + 14 + 2 * name_len].decode('utf-16le')
    data_at = pos + 14 + 2 * name_len
    data = d[data_at:data_at + data_size]
    flags[flag] += 1
    if flag not in (1,):
        # unknown flag: try zlib, else keep raw
        try:
            data = zlib.decompress(data)
        except zlib.error:
            pass
    if list_only:
        print(f'{flag:02x} {data_size:10d}  {name}')
    else:
        path = os.path.join(out, *name.replace('\\', '/').split('/'))
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, 'wb') as f:
            f.write(data)
    n += 1
    total += len(data)
    if entry_size == 0:
        break
    pos += entry_size
print(f'{os.path.basename(pak)}: {n} entries, {total} bytes, flags {dict(flags)}, stopped at {pos}/{len(d)}', file=sys.stderr)
