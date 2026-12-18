"""Decoder for Knights of Honor (2004) ".bft" bitmap fonts (magic "tnof").

Layout (little-endian), reverse-engineered from the demo's Fonts/ folder:

    0x00  4      magic "tnof" ("font" reversed)
    0x04  u32    version (2)
    0x08  u32    style flags: 1 = antialiased, 2 = bold, 4 = italic
                 (matches the a/b/i suffixes of the file names)
    0x0C  u16    line height in pixels
    0x0E  u16    number of character ranges
    0x10  48*u16 face name, UTF-16LE, NUL-terminated (rest of the buffer is
                 left-over garbage from the tool, e.g. part of a sample text)
    0x70  u32    unused (a stale pointer)
    0x74  u16    point size
    0x76  u16    ascent
    0x78  u16    0
    0x7A  u16    descent             (ascent + descent = line height)
    0x7C  6      zero
    0x82  ranges, 8 bytes each: u16 first_char, u16 end_char (exclusive),
                 u32 absolute file offset of the range's first glyph
    glyphs, back to back inside each range:
          f32 A (left bearing), f32 B (bitmap width, integral),
          f32 C (right bearing)  -- Windows ABC widths; advance = A + B + C
          B * line_height bytes of 8-bit coverage, row-major
          (values 0..252 in steps of 28 for antialiased fonts)
"""
import struct

import numpy as np


class BFTFont:
    def __init__(self, data):
        if data[:4] != b'tnof':
            raise ValueError('not a .bft font')
        self.version, self.flags, self.height, nranges = struct.unpack_from('<IIHH', data, 4)
        raw = data[0x10:0x70]
        name = []
        for i in range(0, len(raw), 2):
            c = raw[i] | (raw[i + 1] << 8)
            if c == 0:
                break
            name.append(chr(c))
        self.name = ''.join(name)
        self.point_size, self.ascent, _, self.descent = struct.unpack_from('<HHHH', data, 0x74)
        self.ranges = [struct.unpack_from('<HHI', data, 0x82 + 8 * i) for i in range(nranges)]
        self.glyphs = {}
        for first, end, off in self.ranges:
            p = off
            for ch in range(first, end):
                a, b, c = struct.unpack_from('<fff', data, p)
                w = int(round(b))
                p += 12
                bmp = np.frombuffer(data, np.uint8, w * self.height, p).reshape(self.height, w) if w else \
                    np.zeros((self.height, 0), np.uint8)
                p += w * self.height
                self.glyphs[ch] = (a, b, c, bmp)

    @property
    def style(self):
        s = []
        if self.flags & 2:
            s.append('bold')
        if self.flags & 4:
            s.append('italic')
        if self.flags & 1:
            s.append('antialiased')
        return ', '.join(s) or 'plain'

    def measure(self, text):
        x = 0.0
        for ch in text:
            g = self.glyphs.get(ord(ch)) or self.glyphs.get(ord('?'))
            if g:
                x += g[0] + g[1] + g[2]
        return int(np.ceil(x)) + 4

    def render(self, text, color=(0, 0, 0)):
        """Return an RGBA numpy array with the text drawn in `color`."""
        w = max(1, self.measure(text))
        alpha = np.zeros((self.height, w + 8), np.uint16)
        x = 2.0
        for ch in text:
            g = self.glyphs.get(ord(ch)) or self.glyphs.get(ord('?'))
            if not g:
                continue
            a, b, c, bmp = g
            gx = int(round(x + a))
            if bmp.shape[1] and gx >= 0:
                x2 = min(gx + bmp.shape[1], alpha.shape[1])
                alpha[:, gx:x2] = np.maximum(alpha[:, gx:x2], bmp[:, :x2 - gx])
            x += a + b + c
        out = np.zeros((self.height, alpha.shape[1], 4), np.uint8)
        out[..., 0], out[..., 1], out[..., 2] = color
        a = alpha.astype(np.uint32) * 255 // 252
        out[..., 3] = np.minimum(a, 255)
        return out


def load(path):
    with open(path, 'rb') as f:
        return BFTFont(f.read())
