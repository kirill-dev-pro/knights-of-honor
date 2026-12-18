"""Decoder for Knights of Honor (2004) ".rle" sprites (magic "RL") and helpers
for the ".img" text descriptors and the ".in2"/".def"/".ini" layout files.

Format (all integers little-endian), reverse-engineered from the 2004 demo:

    off  size  field
    0    2     magic "RL"
    2    4     data_size   bytes from the start of the line-offset table to EOF
    6    4     width
    10   4     height
    14   4     pixel type  (see TYPES below)
    18   2     palette entry count (0 = no palette)
    -- only when the palette count is non-zero:
    20   4     palette entry format: 3 = RGB565 (2 bytes), 5 = B,G,R,X (4 bytes,
               X = colorization weight 0..255, not alpha)
    24   n*e   palette
    -- then
    T    4*h   line offsets, relative to T (the start of this table)
    ...        line data

Each line is a sequence of [skip][run] byte pairs:
    skip  u8  number of fully transparent pixels
    run   u8  number of pixels that follow; for types with alpha runs, bit 7
              set means "alpha run": (run & 0x7f) pixels each prefixed with a
              5-bit alpha byte (0..31, shadows 0..32).
A line ends when x reaches the width; some encoders still write a trailing
zero "run" byte after the final skip (it is ignored).

Pixel types:
    1  8-bit indexed, opaque runs only (run byte = full 0..255 count)
    3  RGB565, opaque runs only (run byte = full count)
    6  shadow mask: runs carry no data (every run pixel is shadow)
    7  shadow with soft edges: opaque runs = full shadow, alpha runs carry
       1 alpha byte per pixel (0..32)
    8  RGB565 + alpha runs: opaque pixel = 2 bytes, alpha pixel = a,lo,hi
    9  8-bit indexed + alpha runs: opaque pixel = index, alpha pixel = a,index
"""
import os
import re
import struct

import numpy as np

TYPES = {
    # type: (bytes per opaque pixel, bytes per alpha pixel, run byte has alpha flag)
    1: (1, 0, False),
    3: (2, 0, False),
    6: (0, 0, False),
    7: (0, 1, True),
    8: (2, 3, True),
    9: (1, 2, True),
}
TYPE_NAMES = {
    1: 'indexed 8-bit, opaque',
    3: 'RGB565, opaque',
    6: 'shadow mask',
    7: 'shadow with alpha',
    8: 'RGB565 + 5-bit alpha',
    9: 'indexed 8-bit + 5-bit alpha',
}
SHADOW_ALPHA = 128  # how dark a full shadow pixel is drawn in the PNG output


class RLEError(Exception):
    pass


def rgb565_to_rgb(v):
    v = np.asarray(v, dtype=np.uint32)
    r = (v >> 11) & 31
    g = (v >> 5) & 63
    b = v & 31
    return np.stack([(r * 527 + 23) >> 6, (g * 259 + 33) >> 6, (b * 527 + 23) >> 6], -1).astype(np.uint8)


def read_header(d):
    if d[:2] != b'RL':
        raise RLEError('bad magic %r' % d[:2])
    size, w, h, t = struct.unpack_from('<IIII', d, 2)
    pc = struct.unpack_from('<H', d, 18)[0]
    hdr = dict(size=size, width=w, height=h, type=t, pal_count=pc, pal_format=None,
               palette=None, pal_extra=None)
    base = 20
    if pc:
        pf = struct.unpack_from('<I', d, 20)[0]
        hdr['pal_format'] = pf
        base = 24
        if pf == 3:
            raw = np.frombuffer(d, '<u2', pc, base)
            hdr['palette'] = rgb565_to_rgb(raw)
            hdr['pal_extra'] = np.zeros(pc, np.uint8)
            base += 2 * pc
        elif pf == 5:
            raw = np.frombuffer(d, np.uint8, 4 * pc, base).reshape(pc, 4)
            hdr['palette'] = raw[:, [2, 1, 0]].copy()  # stored B,G,R
            hdr['pal_extra'] = raw[:, 3].copy()        # colorization weight
            base += 4 * pc
        else:
            raise RLEError('unknown palette format %d' % pf)
    hdr['table'] = base
    return hdr


def decode(d, colorize=None):
    """Decode RLE bytes -> (RGBA uint8 array h x w x 4, header dict).

    colorize: optional function(rgb_array_Nx3, weight_N) -> rgb_array, applied
    to palette colours of indexed sprites (types 1/9 with 4-byte palettes).
    """
    hdr = read_header(d)
    w, h, t = hdr['width'], hdr['height'], hdr['type']
    if t not in TYPES:
        raise RLEError('unknown pixel type %d' % t)
    opq, alp, flag = TYPES[t]
    base = hdr['table']
    if base + 4 * h > len(d):
        raise RLEError('truncated line table')
    offs = list(struct.unpack_from('<%dI' % h, d, base)) + [hdr['size']]
    out = np.zeros((h, w, 4), np.uint8)
    pal = hdr['palette']
    if pal is not None and colorize is not None and hdr['pal_format'] == 5:
        pal = colorize(pal, hdr['pal_extra'])
    if pal is not None:
        pal4 = np.concatenate([pal, np.full((len(pal), 1), 255, np.uint8)], 1)
    for y in range(h):
        p = base + offs[y]
        end = base + offs[y + 1]
        if end > len(d) or p > end:
            raise RLEError('bad line offset at line %d' % y)
        row = out[y]
        x = 0
        while x < w:
            if p >= end:
                raise RLEError('line %d ended early at x=%d' % (y, x))
            x += d[p]
            p += 1
            if x >= w:
                break
            if p >= end:
                raise RLEError('line %d: missing run byte' % y)
            n = d[p]
            p += 1
            is_alpha = flag and (n & 0x80)
            if is_alpha:
                n &= 0x7f
            if x + n > w:
                raise RLEError('line %d: run overflows width' % y)
            if n == 0:
                continue
            if t == 6:
                row[x:x + n] = (0, 0, 0, SHADOW_ALPHA)
            elif t == 7:
                if is_alpha:
                    a = np.frombuffer(d, np.uint8, n, p).astype(np.uint32)
                    p += n
                    row[x:x + n, 3] = np.minimum(a * SHADOW_ALPHA // 32, 255)
                else:
                    row[x:x + n, 3] = SHADOW_ALPHA
            elif is_alpha:
                seg = np.frombuffer(d, np.uint8, n * alp, p).reshape(n, alp)
                p += n * alp
                a = np.minimum(seg[:, 0].astype(np.uint32) * 255 // 31, 255).astype(np.uint8)
                if t == 8:
                    c = rgb565_to_rgb(seg[:, 1].astype(np.uint16) | (seg[:, 2].astype(np.uint16) << 8))
                    row[x:x + n, :3] = c
                else:
                    row[x:x + n, :3] = pal4[seg[:, 1], :3]
                row[x:x + n, 3] = a
            else:
                if opq == 2:
                    c = rgb565_to_rgb(np.frombuffer(d, '<u2', n, p))
                    row[x:x + n, :3] = c
                    row[x:x + n, 3] = 255
                else:
                    idx = np.frombuffer(d, np.uint8, n, p)
                    row[x:x + n] = pal4[idx]
                p += n * opq
            x += n
        # optional trailing zero run byte; anything else is an error
        if p < end and not (p + 1 == end and d[p] == 0):
            raise RLEError('line %d: %d unread bytes' % (y, end - p))
    return out, hdr


def decode_file(path, colorize=None):
    with open(path, 'rb') as f:
        return decode(f.read(), colorize)


# ---------------------------------------------------------------- text defs

def read_text(path):
    with open(path, 'rb') as f:
        raw = f.read()
    for enc in ('utf-8', 'cp1252', 'latin-1'):
        try:
            return raw.decode(enc)
        except UnicodeDecodeError:
            pass
    return raw.decode('latin-1', 'replace')


SECTION_RE = re.compile(r'^\[(/?)([^\]]+)\]\s*(;.*)?$')


def parse_tree(text):
    """Parse the bracketed key=value format used by .img/.in2/.def/.menu files.

    "[name]" opens a node, "[/name]" closes the innermost node with that name.
    A "[name]" without a matching close is a sibling at the current level that
    stays open until the next "[x]" at the same level or the parent closes.
    Returns a root node: {'name','keys'(ordered list of (k,v)),'children'}.
    """
    lines = text.replace('\r', '').split('\n')
    # find which section names are explicitly closed
    closed = set()
    for ln in lines:
        m = SECTION_RE.match(ln.strip())
        if m and m.group(1):
            closed.add(m.group(2).strip().lower())
    root = {'name': '', 'keys': [], 'children': []}
    stack = [root]
    for ln in lines:
        s = ln.strip()
        if not s or s.startswith(';') or s.startswith('//'):
            continue
        m = SECTION_RE.match(s)
        if m:
            name = m.group(2).strip()
            if m.group(1):  # close tag
                for i in range(len(stack) - 1, 0, -1):
                    if stack[i]['name'].lower() == name.lower():
                        del stack[i:]
                        break
                continue
            # an open-ended node (never closed) is replaced by its next sibling
            while len(stack) > 1 and not stack[-1].get('closable') and stack[-1].get('openended'):
                stack.pop()
            node = {'name': name, 'keys': [], 'children': []}
            if name.lower() in closed:
                node['closable'] = True
            else:
                node['openended'] = True
            stack[-1]['children'].append(node)
            stack.append(node)
            continue
        if '=' in s:
            k, v = s.split('=', 1)
            v = v.split(';')[0] if not v.strip().startswith('"') else v
            stack[-1]['keys'].append((k.strip().lower(), v.strip()))
    return root


def node_get(node, key, default=None):
    key = key.lower()
    for k, v in node['keys']:
        if k == key:
            return v
    return default


def ints(v, n=None):
    if v is None:
        return None
    vals = [int(float(x)) for x in re.findall(r'-?\d+(?:\.\d+)?', v)]
    if n is not None and len(vals) < n:
        return None
    return vals


def parse_img(path):
    """Return a list of image layers described by an .img file: each a dict with
    image (absolute path), origin, width, height, cols, rows, drawmode, class."""
    root = parse_tree(read_text(path))
    out = []
    base_dir = os.path.dirname(path)

    def walk(node):
        img = node_get(node, 'image')
        if img and node_get(node, 'class', '').lower() != 'ccompimagedef':
            rel = img.replace('\\', '/')
            if rel.startswith('./'):
                rel = rel[2:]
            out.append(dict(
                cls=node_get(node, 'class', ''),
                image=os.path.normpath(os.path.join(base_dir, rel)),
                origin=ints(node_get(node, 'origin'), 2),
                width=(ints(node_get(node, 'width')) or [None])[0],
                height=(ints(node_get(node, 'height')) or [None])[0],
                cols=(ints(node_get(node, 'cols')) or [1])[0],
                rows=(ints(node_get(node, 'rows')) or [1])[0],
                drawmode=node_get(node, 'drawmode'),
                colorization=node_get(node, 'colorization'),
            ))
        for c in node['children']:
            walk(c)
    walk(root)
    return out


if __name__ == '__main__':
    import sys
    if len(sys.argv) < 3:
        print('usage: koh_rle.py <file.rle> <out.png>   (needs Pillow)')
        sys.exit(1)
    from PIL import Image
    arr, hdr = decode_file(sys.argv[1])
    Image.fromarray(arr, 'RGBA').save(sys.argv[2])
    print('%dx%d type %d (%s)' % (hdr['width'], hdr['height'], hdr['type'], TYPE_NAMES[hdr['type']]))
