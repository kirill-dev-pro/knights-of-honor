#!/usr/bin/env python3
"""Render the graphics of the Knights of Honor (2004) demo to PNG.

usage:
  <venv>/bin/python -I tools/render_art.py <extracted_demo_dir> <out_dir>
        [--steps png,sheets,fonts,maps,movies,screens] [--jobs N] [--force]

Needs Pillow and numpy (install them into a virtualenv). Reads the extracted
data only; never executes anything from it. ffmpeg (with Bink support) is used
for the movies step when it is on PATH.

Output layout (out_dir):
  png/<path in extracted dir>.<ext>.png   1:1 conversion of every .bmp/.rle
  png/manifest.tsv, png/failed.txt
  sheets/*.png                              labelled contact sheets
  screens/*.png                             UI windows composited from Defs/Screens
  maps/*.png                                Europe political map, minimaps
  movies/*.mp4, *_poster.png                Bink logo movies
"""
import argparse
import collections
import io
import json
import math
import os
import re
import shutil
import struct
import subprocess
import sys
import time
from multiprocessing import Pool

import numpy as np
from PIL import Image, ImageDraw, ImageFont

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import koh_bft  # noqa: E402
import koh_rle  # noqa: E402

MAX_SIDE = 4000
SHEET_BG = (28, 28, 30)
CHECK_A = (58, 58, 62)
CHECK_B = (70, 70, 74)
LABEL_COL = (210, 210, 200)
TITLE_COL = (240, 220, 160)


def log(*a):
    print(time.strftime('%H:%M:%S'), *a, flush=True)


def label_font(size=11):
    try:
        return ImageFont.load_default(size=size)
    except TypeError:
        return ImageFont.load_default()


FONT = label_font(11)
FONT_TITLE = label_font(18)


# ------------------------------------------------------------------ loading

def rel_of(root, path):
    return os.path.relpath(path, root).replace(os.sep, '/')


def png_path(out, rel):
    return os.path.join(out, 'png', rel + '.png')


def load_any(path, colorize=None):
    """Load .bmp/.rle as an RGBA PIL image."""
    if path.lower().endswith('.rle'):
        arr, _ = koh_rle.decode_file(path, colorize)
        return Image.fromarray(arr)
    im = Image.open(path)
    im.load()
    return im.convert('RGBA')


def colorkey(im, key=(0, 0, 0)):
    """Make pixels of colour `key` transparent (UI BMPs drawn with drawmode=transp)."""
    a = np.array(im.convert('RGBA'))
    m = (a[..., 0] == key[0]) & (a[..., 1] == key[1]) & (a[..., 2] == key[2])
    a[m, 3] = 0
    return Image.fromarray(a)


# ------------------------------------------------------------- colorization

class Colorizer:
    """Kingdom colours: Images/colorization/colorization.bmp holds 16 ramps of
    8 rows x 256 px. A palette entry's 4th byte is the weight with which its
    luminance-looked-up ramp colour replaces the original colour."""

    def __init__(self, root):
        p = os.path.join(root, 'Images', 'colorization', 'colorization.bmp')
        self.ramps = None
        self.names = []
        if os.path.exists(p):
            a = np.asarray(Image.open(p).convert('RGB'))
            n = a.shape[0] // 8
            self.ramps = np.stack([a[i * 8 + 4] for i in range(n)])
        ini = os.path.join(root, 'Images', 'colorization', 'colorization.ini')
        self.ini_colors = {}
        if os.path.exists(ini):
            for k, v in re.findall(r'color(\d+)\s*=\s*([\d, ]+)', koh_rle.read_text(ini)):
                self.ini_colors[int(k)] = tuple(int(x) for x in v.split(',')[:3])

    def nearest(self, rgb):
        """Index of the ramp whose middle colour is closest to rgb."""
        mids = self.ramps[:, 128].astype(int)
        return int(np.argmin(((mids - np.array(rgb)) ** 2).sum(1)))

    def fn(self, k):
        if self.ramps is None:
            return None
        ramp = self.ramps[k % len(self.ramps)].astype(np.float32)

        def f(pal, weight):
            lum = (pal.astype(np.float32) @ np.array([0.299, 0.587, 0.114], np.float32)).clip(0, 255).astype(int)
            w = (weight.astype(np.float32) / 255.0)[:, None]
            return (pal * (1 - w) + ramp[lum] * w).clip(0, 255).astype(np.uint8)
        return f


# ------------------------------------------------------------ .img indexing

def build_img_index(root):
    """Map lower-case absolute image path -> descriptor info (cols/rows/...)."""
    idx = {}
    for r, ds, fs in os.walk(os.path.join(root, 'Images')):
        for f in fs:
            if f.lower().endswith('.img'):
                p = os.path.join(r, f)
                try:
                    layers = koh_rle.parse_img(p)
                except Exception:
                    continue
                for i, L in enumerate(layers):
                    L['img_file'] = p
                    L['layer'] = i
                    L['n_layers'] = len(layers)
                    idx.setdefault(L['image'].lower(), L)
    return idx


def resolve_image(root, ref):
    """Resolve an image reference from Defs (e.g. 'Images\\Screens\\x.bmp') to a
    real path, case-insensitively."""
    ref = ref.strip().strip('"').replace('\\', '/')
    if ref.startswith('./'):
        ref = ref[2:]
    p = os.path.join(root, ref)
    if os.path.exists(p):
        return p
    # case-insensitive walk
    cur = root
    for part in ref.split('/'):
        if not part:
            continue
        try:
            names = os.listdir(cur)
        except OSError:
            return None
        low = {n.lower(): n for n in names}
        if part.lower() not in low:
            # try alternative extension
            stem = os.path.splitext(part)[0].lower()
            alt = [n for n in names if os.path.splitext(n)[0].lower() == stem and
                   n.lower().endswith(('.rle', '.bmp'))]
            if not alt:
                return None
            part = alt[0]
        else:
            part = low[part.lower()]
        cur = os.path.join(cur, part)
    return cur


def first_frame(im, info):
    if not info:
        return im
    cols, rows = max(1, info.get('cols') or 1), max(1, info.get('rows') or 1)
    if cols == 1 and rows == 1:
        return im
    fw, fh = im.width // cols, im.height // rows
    if fw < 1 or fh < 1:
        return im
    return im.crop((0, 0, fw, fh))


def trim(im, pad=1):
    bb = im.getbbox()
    if not bb:
        return im
    x0, y0, x1, y1 = bb
    return im.crop((max(0, x0 - pad), max(0, y0 - pad), min(im.width, x1 + pad), min(im.height, y1 + pad)))


# ------------------------------------------------------------ PNG mirroring

def parse_ani(data):
    """Windows animated cursor (RIFF 'ACON') -> list of PIL images."""
    frames = []
    if data[:4] != b'RIFF' or data[8:12] != b'ACON':
        return frames

    def walk(buf, start, end):
        p = start
        while p + 8 <= end:
            cid = buf[p:p + 4]
            size = struct.unpack_from('<I', buf, p + 4)[0]
            body = p + 8
            if cid == b'LIST':
                walk(buf, body + 4, body + size)
            elif cid == b'icon':
                try:
                    # frames are .cur files; Pillow's CUR reader ignores the AND
                    # mask, so present the frame as an .ico (type 1) instead
                    fr = bytearray(buf[body:body + size])
                    if fr[2:4] == b'\x02\x00':
                        fr[2] = 1
                    im = Image.open(io.BytesIO(bytes(fr)))
                    im.load()
                    frames.append(im.convert('RGBA'))
                except Exception:
                    pass
            p = body + size + (size & 1)
    walk(data, 12, len(data))
    return frames


def _convert_one(job):
    src, dst, rel, force = job
    ext = os.path.splitext(src)[1].lower()
    try:
        if ext == '.rle':
            with open(src, 'rb') as f:
                d = f.read()
            hdr = koh_rle.read_header(d)
            info = 'rle type %d' % hdr['type']
            if hdr['pal_count']:
                info += ' pal %d/%s' % (hdr['pal_count'], {3: 'rgb565', 5: 'bgrx'}.get(hdr['pal_format']))
            w, h = hdr['width'], hdr['height']
            if force or not os.path.exists(dst):
                arr, _ = koh_rle.decode(d)
                os.makedirs(os.path.dirname(dst), exist_ok=True)
                Image.fromarray(arr).save(dst, compress_level=6)
            return (rel, 'ok', w, h, info)
        if ext == '.bmp':
            im = Image.open(src)
            w, h = im.size
            info = 'bmp %s' % im.mode
            if force or not os.path.exists(dst):
                im.load()
                if im.mode not in ('RGB', 'RGBA', 'P', 'L'):
                    im = im.convert('RGB')
                if im.mode == 'RGBA':  # 32-bit BMPs: alpha channel is unused (all zero) in this data
                    a = np.asarray(im)
                    if a[..., 3].max() == 0:
                        im = im.convert('RGB')
                os.makedirs(os.path.dirname(dst), exist_ok=True)
                im.save(dst, compress_level=6)
            return (rel, 'ok', w, h, info)
        if ext == '.ani':
            with open(src, 'rb') as f:
                frames = parse_ani(f.read())
            if not frames:
                return (rel, 'FAILED: no frames', 0, 0, 'ani')
            w = sum(fr.width for fr in frames)
            h = max(fr.height for fr in frames)
            if force or not os.path.exists(dst):
                strip = Image.new('RGBA', (w, h))
                x = 0
                for fr in frames:
                    strip.paste(fr, (x, 0))
                    x += fr.width
                os.makedirs(os.path.dirname(dst), exist_ok=True)
                strip.save(dst)
            return (rel, 'ok', w, h, 'ani %d frames' % len(frames))
    except Exception as e:  # noqa
        return (rel, 'FAILED: %r' % e, 0, 0, ext)
    return (rel, 'skipped', 0, 0, ext)


def step_png(root, out, jobs, force):
    log('png: scanning')
    work = []
    for r, ds, fs in os.walk(root):
        ds.sort()
        for f in sorted(fs):
            if f.lower().endswith(('.bmp', '.rle', '.ani')):
                src = os.path.join(r, f)
                rel = rel_of(root, src)
                work.append((src, png_path(out, rel), rel, force))
    # biggest first for better load balancing
    work.sort(key=lambda j: -os.path.getsize(j[0]))
    log('png: converting %d files with %d workers' % (len(work), jobs))
    res = []
    with Pool(jobs) as pool:
        for i, r in enumerate(pool.imap_unordered(_convert_one, work, chunksize=4)):
            res.append(r)
            if (i + 1) % 1000 == 0:
                log('png: %d/%d' % (i + 1, len(work)))
    res.sort()
    os.makedirs(os.path.join(out, 'png'), exist_ok=True)
    with open(os.path.join(out, 'png', 'manifest.tsv'), 'w') as f:
        f.write('source\tstatus\twidth\theight\tformat\n')
        for r in res:
            f.write('%s\t%s\t%d\t%d\t%s\n' % r)
    failed = [r for r in res if r[1] != 'ok']
    with open(os.path.join(out, 'png', 'failed.txt'), 'w') as f:
        f.write('# files that could not be converted (%d)\n' % len(failed))
        for r in failed:
            f.write('%s\t%s\n' % (r[0], r[1]))
    c = collections.Counter(os.path.splitext(r[0])[1].lower() for r in res if r[1] == 'ok')
    log('png: done', dict(c), 'failed', len(failed))
    return res


# ------------------------------------------------------------ contact sheets

_checker_cache = {}


def checker(w, h, s=8):
    key = (w, h)
    if key not in _checker_cache:
        yy, xx = np.mgrid[0:h, 0:w]
        m = ((xx // s + yy // s) & 1).astype(bool)
        a = np.empty((h, w, 3), np.uint8)
        a[m] = CHECK_A
        a[~m] = CHECK_B
        _checker_cache[key] = Image.fromarray(a).convert('RGBA')
    return _checker_cache[key].copy()


def text_w(s, font=FONT):
    return int(math.ceil(font.getlength(s)))


def wrap_label(s, width, lines=2, font=FONT):
    out = []
    cur = ''
    for ch in s:
        if text_w(cur + ch, font) > width and cur:
            out.append(cur)
            cur = ch
            if len(out) == lines:
                break
        else:
            cur += ch
    else:
        out.append(cur)
        return out
    if out:
        last = out[-1]
        while last and text_w(last + '…', font) > width:
            last = last[:-1]
        out[-1] = last + '…'
    return out[:lines]


def fit(im, max_w, max_h, upscale=1):
    w, h = im.size
    if w <= 0 or h <= 0:
        return im
    s = min(max_w / w, max_h / h)
    if s >= 1:
        k = max(1, min(int(s), upscale))
        return im.resize((w * k, h * k), Image.NEAREST) if k > 1 else im
    return im.resize((max(1, int(w * s)), max(1, int(h * s))), Image.LANCZOS)


def make_sheets(out, name, title, items, cell=(160, 160), upscale=1, min_label_w=84,
                label_lines=2, bg=None, max_side=MAX_SIDE, sheet_log=None):
    """items: list of (label, PIL image). Shelf-packs labelled thumbnails into
    one or more PNGs no larger than max_side on either side."""
    os.makedirs(os.path.join(out, 'sheets'), exist_ok=True)
    if not items:
        return []
    pad = 6
    lab_h = 13 * label_lines + 2
    cells = []
    for lab, im in items:
        t = fit(im, cell[0], cell[1], upscale)
        cw = max(t.width, min_label_w)
        cells.append((lab, t, cw, t.height + lab_h))
    header_h = 34
    usable_w = max_side - 2 * pad
    # pack rows
    rows = []
    cur, cur_w = [], 0
    for c in cells:
        if cur and cur_w + c[2] + pad > usable_w:
            rows.append(cur)
            cur, cur_w = [], 0
        cur.append(c)
        cur_w += c[2] + pad
    if cur:
        rows.append(cur)
    # split rows into parts
    parts = []
    cur, cur_h = [], header_h
    for r in rows:
        rh = max(c[3] for c in r) + pad
        if cur and cur_h + rh > max_side - pad:
            parts.append(cur)
            cur, cur_h = [], header_h
        cur.append(r)
        cur_h += rh
    if cur:
        parts.append(cur)
    paths = []
    n_total = len(items)
    for pi, prow in enumerate(parts):
        W = min(max_side, max(sum(c[2] + pad for c in r) for r in prow) + pad)
        W = max(W, 420)
        H = header_h + sum(max(c[3] for c in r) + pad for r in prow) + pad
        sheet = Image.new('RGBA', (W, H), bg or SHEET_BG + (255,))
        d = ImageDraw.Draw(sheet)
        t = title + ('  |  part %d/%d' % (pi + 1, len(parts)) if len(parts) > 1 else '') + \
            '  |  %d images' % n_total
        d.text((pad, 7), t, fill=TITLE_COL, font=FONT_TITLE)
        y = header_h
        for r in prow:
            x = pad
            rh = max(c[3] for c in r)
            for lab, im, cw, ch in r:
                bgc = checker(cw, im.height)
                bgc.alpha_composite(im, ((cw - im.width) // 2, 0))
                sheet.alpha_composite(bgc, (x, y))
                for li, line in enumerate(wrap_label(lab, cw, label_lines)):
                    d.text((x + 1, y + im.height + 1 + 13 * li), line, fill=LABEL_COL, font=FONT)
                x += cw + pad
            y += rh + pad
        fn = '%s%s.png' % (name, '' if len(parts) == 1 else '_part%02d' % (pi + 1))
        p = os.path.join(out, 'sheets', fn)
        sheet.convert('RGB').save(p, optimize=False, compress_level=6)
        paths.append(p)
    if sheet_log is not None:
        sheet_log.append(dict(name=name, title=title, files=[os.path.basename(p) for p in paths], count=n_total))
    log('sheet %-28s %4d images -> %d file(s)' % (name, n_total, len(paths)))
    return paths


class Ctx:
    def __init__(self, root, out):
        self.root = root
        self.out = out
        self.idx = build_img_index(root)
        self.colz = Colorizer(root)
        self.red = self.colz.nearest((229, 60, 66)) if self.colz.ramps is not None else 0
        self.sheet_log = []
        self.cache = {}

    def colorizable(self, path):
        """Kingdom colour is applied only where the .img descriptor says
        colorization = 2 (units, flags); colorization = 1 (some buildings)
        uses the palette's 4th byte differently and is left raw."""
        inf = self.info(path)
        if inf is not None:
            return (inf.get('colorization') or '').strip() == '2'
        rel = rel_of(self.root, path).lower()
        return rel.startswith(('images/flags/', 'images/shields/', 'images/units/'))

    def info(self, path):
        return self.idx.get(os.path.normpath(path).lower())

    def load(self, path, colorize=None, frame0=True, ckey=False):
        key = (path, colorize, frame0, ckey)
        if key in self.cache:
            return self.cache[key]
        fn = self.colz.fn(colorize) if colorize is not None else None
        rel = rel_of(self.root, path)
        pp = png_path(self.out, rel)
        if fn is None and os.path.exists(pp):
            im = Image.open(pp)
            im.load()
            im = im.convert('RGBA')
        else:
            im = load_any(path, fn)
        if ckey:
            im = colorkey(im)
        if frame0:
            im = first_frame(im, self.info(path))
        if len(self.cache) > 64:
            self.cache.clear()
        self.cache[key] = im
        return im


def is_shadow(path):
    n = os.path.basename(path).lower()
    if '.sh.' in n or n.endswith('_sh.rle') or n.endswith('.sh.rle'):
        return True
    if n.endswith('.rle'):
        try:
            with open(path, 'rb') as f:
                t = struct.unpack_from('<I', f.read(18), 14)[0]
            return t in (6, 7)
        except Exception:
            return False
    return False


def gather(root, subdirs, exts=('.bmp', '.rle'), skip_shadows=True, recursive=True, exclude=()):
    out = []
    for sd in subdirs:
        base = os.path.join(root, sd)
        if not os.path.isdir(base):
            continue
        for r, ds, fs in os.walk(base):
            ds.sort()
            rr = rel_of(root, r)
            if any(rr.lower().startswith(e.lower()) for e in exclude):
                continue
            for f in sorted(fs):
                if f.lower().endswith(exts) and not f.lower().startswith('thumbs'):
                    p = os.path.join(r, f)
                    if skip_shadows and is_shadow(p):
                        continue
                    out.append(p)
            if not recursive:
                break
    return out


def lab_rel(root, p, strip=''):
    s = rel_of(root, p)
    if s.startswith('Images/'):
        s = s[7:]
    if strip and s.lower().startswith(strip.lower()):
        s = s[len(strip):].lstrip('/')
    return s


def with_shadow(ctx, p, im, colorize=None):
    """Composite the sibling shadow (<stem>.sh.rle or <stem>_sh.rle) under a sprite when sizes agree."""
    stem, ext = os.path.splitext(p)
    for cand in (stem + '.sh.rle', stem + '_sh.rle', stem + '.sh.bmp'):
        if os.path.exists(cand):
            try:
                sh = ctx.load(cand)
                if sh.size == im.size:
                    base = sh.copy()
                    base.alpha_composite(im)
                    return base
            except Exception:
                pass
    return im


def sheet_files(ctx, name, title, files, strip='', cell=(160, 160), upscale=1, colorize=None,
                ckey=False, shadow=False, frame0=True, cycle_colors=False, label_fn=None, **kw):
    items = []
    for i, p in enumerate(files):
        try:
            col = (i % 16) if cycle_colors else colorize
            if col is not None and not ctx.colorizable(p):
                col = None
            im = ctx.load(p, col, frame0=frame0, ckey=ckey)
            if shadow:
                im = with_shadow(ctx, p, im)
            im = trim(im) if kw.pop('_trim', False) else im
        except Exception as e:
            log('  ! %s: %r' % (p, e))
            continue
        lab = label_fn(p) if label_fn else lab_rel(ctx.root, p, strip)
        items.append((lab, im))
    return make_sheets(ctx.out, name, title, items, cell=cell, upscale=upscale, sheet_log=ctx.sheet_log, **kw)


def anim_strip(ctx, img_layer, colorize=None, gap=2, max_dirs=16):
    """Frame 0 of every direction of a CUniformAnimationDef (directions = cols,
    frames = rows; for 1-column sheets the rows are the directions)."""
    p = img_layer['image']
    if not os.path.exists(p):
        p2 = resolve_image(ctx.root, rel_of(ctx.root, p))
        if not p2:
            return None
        p = p2
    if colorize is not None and not ctx.colorizable(p):
        colorize = None
    im = ctx.load(p, colorize, frame0=False)
    cols, rows = max(1, img_layer['cols'] or 1), max(1, img_layer['rows'] or 1)
    fw, fh = im.width // cols, im.height // rows
    if cols > 1:
        frames = [im.crop((c * fw, 0, (c + 1) * fw, fh)) for c in range(min(cols, max_dirs))]
    else:
        n = min(rows, max_dirs)
        step = max(1, rows // n)
        frames = [im.crop((0, r * fh, fw, (r + 1) * fh)) for r in range(0, rows, step)][:max_dirs]
    # common bbox
    boxes = [f.getbbox() for f in frames if f.getbbox()]
    if boxes:
        x0 = min(b[0] for b in boxes)
        y0 = min(b[1] for b in boxes)
        x1 = max(b[2] for b in boxes)
        y1 = max(b[3] for b in boxes)
        frames = [f.crop((x0, y0, x1, y1)) for f in frames]
    W = sum(f.width for f in frames) + gap * (len(frames) - 1)
    H = max(f.height for f in frames)
    strip = Image.new('RGBA', (W, H))
    x = 0
    for f in frames:
        strip.alpha_composite(f, (x, H - f.height))
        x += f.width + gap
    return strip, cols, rows


def unit_animations(ctx):
    """Return {unit folder: [(anim name, layer)]} for every animation under Images/Units."""
    res = collections.OrderedDict()
    base = os.path.join(ctx.root, 'Images', 'Units')
    for r, ds, fs in os.walk(base):
        ds.sort()
        for f in sorted(fs):
            if not f.lower().endswith('.img'):
                continue
            try:
                layers = koh_rle.parse_img(os.path.join(r, f))
            except Exception:
                continue
            for L in layers:
                if L['cls'].lower() not in ('cuniformanimationdef', 'cdrawsourceimagedef', 'ctimedanimationdef'):
                    continue
                if L['cols'] * L['rows'] < 2:
                    continue
                if not os.path.exists(L['image']) and not resolve_image(ctx.root, rel_of(ctx.root, L['image'])):
                    continue
                if is_shadow(L['image']) if os.path.exists(L['image']) else False:
                    continue
                unit = rel_of(base, r)
                if unit.lower().startswith(('icons', 'selection')):
                    continue
                res.setdefault(unit, []).append((os.path.splitext(f)[0], L))
    return res


def step_sheets(ctx):
    root = ctx.root
    S = sheet_files

    # --- knight portraits
    P = 'Images/Nobles/Portraits/'
    for sz, label in (('Big', 'big'), ('normal+', 'normal+'), ('normal', 'normal'), ('small', 'small'), ('mini', 'mini')):
        files = []
        for nat in ('Euro', 'Arab'):
            d = os.path.join(root, P, nat)
            if not os.path.isdir(d):
                continue
            for sub in sorted(os.listdir(d)):
                if sub.lower() == sz.lower():
                    files += gather(root, [P + nat + '/' + sub])
        S(ctx, 'portraits_%s' % label.replace('+', 'plus'), 'Knight portraits (%s): Euro + Arab' % label, files,
          strip=P[7:], cell=(140, 160), upscale=2 if sz in ('small', 'mini') else 1)
    S(ctx, 'portraits_frames_misc', 'Portrait frames, absent/missing placeholders',
      gather(root, [P], recursive=False), strip=P[7:], cell=(260, 260))

    # --- skills
    S(ctx, 'skill_icons', 'Knight skill icons (3 button states stacked)', gather(root, ['Images/Nobles/Skills']),
      strip='Nobles/Skills', cell=(120, 280), frame0=False)

    # --- unit icons
    S(ctx, 'unit_icons', 'Unit icons (Units/Icons): big, small, squad, battle view, battle meter',
      gather(root, ['Images/Units/Icons']), strip='Units/Icons', cell=(130, 130), upscale=2, frame0=False)

    # --- valuables / goods / assets
    files = gather(root, ['Images/World_icons/valuables', 'Images/World_icons/exotics', 'Images/World_icons/assets',
                          'Images/Ground/valuables', 'Images/Screens/PlayWnd/economy/icons',
                          'Images/Screens/PlayWnd/PolitmapAssets'])
    S(ctx, 'valuables_goods_assets', 'Valuables, exotic goods, province assets, economy icons', files,
      cell=(130, 130), upscale=2, frame0=False)

    # --- structures
    S(ctx, 'building_icons', 'Building icons (Structures/Icons)', gather(root, ['Images/Structures/Icons']),
      strip='Structures/Icons', cell=(128, 128))
    for sub, cell in (('Houses', (200, 200)), ('Exts', (150, 150)), ('Zones', (220, 220)),
                      ('Market', (160, 160)), ('Stagings', (160, 160)), ('Effects', (160, 160)),
                      ('Smoke', (120, 200)), ('Fire', (120, 200))):
        files = gather(root, ['Images/Structures/' + sub])
        S(ctx, 'structures_%s' % sub.lower(), 'Structures/%s (frame 0, shadow composited where present)' % sub,
          files, strip='Structures/' + sub, cell=cell, shadow=True, colorize=ctx.red)
    S(ctx, 'castles', 'Castles: Structures/Castle and Structures/Houses/Castle (frame 0)',
      gather(root, ['Images/Structures/Castle', 'Images/Structures/Houses/Castle']), strip='Structures',
      cell=(260, 260), shadow=True, colorize=ctx.red)

    # --- unit sprites: one row per unit, frame 0 of every direction
    anims = unit_animations(ctx)
    pref = ('idle', 'stand', 'walk', 'run', 'move')
    items = []
    all_items = []
    for unit, lst in anims.items():
        def score(a):
            n = a[0].lower()
            for i, k in enumerate(pref):
                if n.endswith('_' + k) or n == k:
                    return i
            for i, k in enumerate(pref):
                if k in n:
                    return i + 10
            return 99
        best = sorted(lst, key=score)[0]
        for name, L in lst:
            try:
                st = anim_strip(ctx, L, colorize=ctx.red)
            except Exception as e:
                log('  ! %s %s: %r' % (unit, name, e))
                continue
            if not st:
                continue
            strip, cols, rows = st
            lab = '%s / %s  (%d cols x %d rows)' % (unit, name, cols, rows)
            all_items.append((lab, strip))
            if (name, L['image']) == (best[0], best[1]['image']):
                items.append((lab, strip))
    make_sheets(ctx.out, 'units_directions', 'Unit sprites: one animation per unit, frame 0 of each direction '
                '(red kingdom colour)', items, cell=(900, 140), label_lines=1, min_label_w=200,
                sheet_log=ctx.sheet_log)
    make_sheets(ctx.out, 'units_all_animations', 'Unit sprites: every animation, frame 0 of each direction',
                all_items, cell=(900, 140), label_lines=1, min_label_w=200, sheet_log=ctx.sheet_log)

    # --- flags / shields (cycle through the 16 kingdom colours)
    S(ctx, 'flags', 'Flags (frame 0; kingdom colours cycled)', gather(root, ['Images/Flags']), strip='Flags',
      cell=(110, 130), upscale=2, cycle_colors=True)
    S(ctx, 'shields', 'Shields / coats of arms (kingdom colours cycled)', gather(root, ['Images/Shields']),
      strip='Shields', cell=(80, 80), upscale=3, cycle_colors=True)
    S(ctx, 'shields_raw', 'Shields / coats of arms (raw, uncolorized)', gather(root, ['Images/Shields']),
      strip='Shields', cell=(80, 80), upscale=3)

    # --- terrain
    S(ctx, 'terrain_tiles', 'Terrain textures (Terrain/close, Terrain/world)',
      gather(root, ['Images/Terrain/close', 'Images/Terrain/world'], exclude=('Images/Terrain/world/shores',
                                                                             'Images/Terrain/world/borders',
                                                                             'Images/Terrain/world/roads',
                                                                             'Images/Terrain/world/grid')),
      strip='Terrain', cell=(240, 160))
    S(ctx, 'terrain_world_overlays', 'World-map shores, borders, roads, grid (Terrain/world/*)',
      gather(root, ['Images/Terrain/world/shores', 'Images/Terrain/world/borders', 'Images/Terrain/world/roads',
                    'Images/Terrain/world/grid']), strip='Terrain/world', cell=(140, 140), upscale=2)
    S(ctx, 'terrain_masks_templates', 'Terrain blend masks and relief templates',
      gather(root, ['Images/Terrain/mask', 'Images/Terrain/templates']), strip='Terrain', cell=(96, 96), upscale=3)
    S(ctx, 'ground_objects', 'Ground: fields, patches, objects, stockpiles, mines, quarry, water',
      gather(root, ['Images/Ground', 'Images/Water'], exclude=('Images/Ground/valuables',)), strip='',
      cell=(160, 160), shadow=True)
    S(ctx, 'trees', 'Trees and bushes (frame 0)', gather(root, ['Images/Trees']), strip='Trees', cell=(160, 220),
      shadow=True)

    # --- UI pieces
    sc = 'Images/Screens/'
    subs = sorted(d for d in os.listdir(os.path.join(root, sc)) if os.path.isdir(os.path.join(root, sc, d)))
    pw = sorted(d for d in os.listdir(os.path.join(root, sc, 'PlayWnd')) if os.path.isdir(os.path.join(root, sc, 'PlayWnd', d)))
    groups = collections.OrderedDict()
    groups['ui_playwnd_hud'] = ['Main', 'Main menu', 'Top toolbar world', 'Square_minimap', 'Diamond_minimap',
                                'Messages', 'Event Icons', 'Event List Wnd', 'Army world', 'World battle',
                                'Start Battle', 'BattleView', 'Reinforce', 'Outcomes']
    groups['ui_playwnd_kingdom'] = ['KingdomInfo', 'piety', 'books', 'taxes', 'Happiness', 'Population',
                                    'Production', 'advantages', 'advantagescomplete', 'Bonuses', 'Ranking',
                                    'Election', 'RoyalFamily', 'Noble Info', 'NobleMenu', 'Marshals', 'Pick Skill']
    groups['ui_playwnd_diplomacy_map'] = ['Dipl', 'Enemy kingdom', 'Enemy realm', 'Spies', 'Rebels',
                                          'Converting realm', 'ri', 'Realm Icons', 'Zones', 'Castle interface'] + \
        [d for d in pw if d.lower().startswith('politmap')]
    groups['ui_playwnd_economy'] = ['economy']
    used = set(x.lower() for g in groups.values() for x in g)
    groups['ui_playwnd_other'] = [d for d in pw if d.lower() not in used]
    for g, dirs in groups.items():
        files = gather(root, [sc + 'PlayWnd/' + d for d in dirs])
        if g == 'ui_playwnd_hud':
            files = gather(root, [sc + 'PlayWnd'], recursive=False) + files
        S(ctx, g, 'UI pieces: Screens/PlayWnd ' + g.split('_', 2)[-1].replace('_', ' '), files,
          strip='Screens/PlayWnd', cell=(300, 220), frame0=False)
    files = gather(root, [sc + d for d in subs if d != 'PlayWnd']) + gather(root, [sc], recursive=False)
    S(ctx, 'ui_menus_dialogs_multiplayer', 'UI pieces: dialogs, multiplayer, score, help, profile, credits',
      files, strip='Screens', cell=(300, 220), frame0=False)

    # --- cursors / pointers / path arrows
    items = []
    for p in gather(root, ['Images/Cursors'], exts=('.ani', '.bmp')):
        try:
            if p.lower().endswith('.ani'):
                with open(p, 'rb') as f:
                    frames = parse_ani(f.read())
                if not frames:
                    continue
                strip = Image.new('RGBA', (sum(fr.width + 2 for fr in frames), max(fr.height for fr in frames)))
                x = 0
                for fr in frames:
                    strip.alpha_composite(fr, (x, 0))
                    x += fr.width + 2
                items.append(('%s (%d frames)' % (os.path.basename(p), len(frames)), strip))
            else:
                items.append((os.path.basename(p), ctx.load(p)))
        except Exception as e:
            log('  ! %s %r' % (p, e))
    for p in gather(root, ['Images/pointers', 'Images/PathArrows', 'Images/PathArrows2']):
        items.append((lab_rel(root, p), ctx.load(p, ctx.red if ctx.colorizable(p) else None)))
    make_sheets(ctx.out, 'cursors_pointers', 'Mouse cursors (.ani frames), pointers, path arrows', items,
                cell=(400, 96), upscale=2, sheet_log=ctx.sheet_log)

    # --- misc world graphics
    S(ctx, 'world_icons_effects', 'World icons, 3D-map icons, realms, inscriptions, air, smoke, fire, misc',
      gather(root, ['Images/World_icons', 'Images/3dmapicons', 'Images/Realms', 'Images/Inscribe', 'Images/Air',
                    'Images/Smoke', 'Images/Fire'], exclude=('Images/World_icons/valuables',
                                                             'Images/World_icons/exotics',
                                                             'Images/World_icons/assets')) +
      gather(root, ['Images'], recursive=False), cell=(140, 140), upscale=2, colorize=ctx.red)
    S(ctx, 'colorization', 'Kingdom colour ramps (Images/colorization)',
      gather(root, ['Images/colorization'], exts=('.bmp',)), cell=(768, 400), upscale=3, frame0=False)

    # --- end screens
    S(ctx, 'end_screens', 'Demo end screens (EndScreens/*.bmp)', gather(root, ['EndScreens']), strip='EndScreens',
      cell=(1024, 768), frame0=False)


# ------------------------------------------------------------------ fonts

PANGRAM = 'The quick brown fox jumps over the lazy dog. 0123456789'
CHARSET = ''.join(chr(c) for c in range(0x21, 0x7f))


def step_fonts(ctx):
    fdir = os.path.join(ctx.root, 'Fonts')
    if not os.path.isdir(fdir):
        return
    paper = (233, 219, 180, 255)
    ink = (52, 30, 12)
    items = []
    mapping = {}
    fin2 = os.path.join(fdir, 'fonts.in2')
    if os.path.exists(fin2):
        for k, v in re.findall(r'^\s*([A-Za-z0-9_]+)\s*=\s*fonts/(.+?\.bft)\s*$', koh_rle.read_text(fin2), re.M):
            mapping.setdefault(v.strip().lower(), []).append(k)
    os.makedirs(os.path.join(ctx.out, 'png', 'Fonts'), exist_ok=True)
    meta = []
    for f in sorted(os.listdir(fdir)):
        if not f.lower().endswith('.bft'):
            continue
        try:
            fo = koh_bft.load(os.path.join(fdir, f))
        except Exception as e:
            log('  ! font %s %r' % (f, e))
            continue
        uses = mapping.get(f.lower(), [])
        lines = [PANGRAM, CHARSET[:47], CHARSET[47:]]
        extra = ''.join(chr(c) for c in range(0xc0, 0x100) if c in fo.glyphs)[:40]
        cyr = ''.join(chr(c) for c in range(0x410, 0x450) if c in fo.glyphs)[:40]
        if extra:
            lines.append(extra)
        if cyr:
            lines.append(cyr)
        rendered = [fo.render(s, ink) for s in lines]
        W = max(r.shape[1] for r in rendered) + 8
        H = sum(r.shape[0] + 2 for r in rendered) + 6
        img = Image.new('RGBA', (W, H), paper)
        y = 3
        for r in rendered:
            img.alpha_composite(Image.fromarray(r), (4, y))
            y += r.shape[0] + 2
        lab = '%s  |  face "%s", height %dpx, %s, %d glyphs%s' % (
            f, fo.name, fo.height, fo.style, len(fo.glyphs), ('  |  used as: ' + ', '.join(uses[:6])) if uses else '')
        items.append((lab, img))
        meta.append(dict(file=f, face=fo.name, height=fo.height, style=fo.style, glyphs=len(fo.glyphs), uses=uses))
        # glyph atlas for the png mirror
        chars = sorted(fo.glyphs)
        per = 32
        cw = max([g[3].shape[1] for g in fo.glyphs.values()] + [1]) + 4
        ch = fo.height + 4
        rows = int(math.ceil(len(chars) / per))
        atlas = Image.new('RGBA', (per * cw, rows * ch), (0, 0, 0, 0))
        for i, c in enumerate(chars):
            bmp = fo.glyphs[c][3]
            if bmp.shape[1] == 0:
                continue
            a = np.zeros(bmp.shape + (4,), np.uint8)
            a[..., :3] = 255
            a[..., 3] = np.minimum(bmp.astype(np.uint32) * 255 // 252, 255)
            atlas.alpha_composite(Image.fromarray(a), ((i % per) * cw + 2, (i // per) * ch + 2))
        atlas.save(os.path.join(ctx.out, 'png', 'Fonts', f + '.png'))
    make_sheets(ctx.out, 'fonts', 'Bitmap fonts (Fonts/*.bft) rendered with their own glyphs', items,
                cell=(1900, 200), label_lines=1, min_label_w=600, max_side=MAX_SIDE, sheet_log=ctx.sheet_log)
    with open(os.path.join(ctx.out, 'png', 'Fonts', 'fonts.json'), 'w') as fh:
        json.dump(meta, fh, indent=1)


# ------------------------------------------------------------------- maps

def step_maps(ctx):
    mdir = os.path.join(ctx.root, 'Maps', 'Europe')
    od = os.path.join(ctx.out, 'maps')
    os.makedirs(od, exist_ok=True)
    done = []
    for sub, name in (('politmap/base.bmp', 'europe_politmap_base.png'),
                      ('politmap/introbase.bmp', 'europe_politmap_introbase.png'),
                      ('minimap/big.bmp', 'europe_minimap_big.png'),
                      ('minimap/mid.bmp', 'europe_minimap_mid.png'),
                      ('minimap/mini.bmp', 'europe_minimap_mini.png'),
                      ('politmap/realms.bmp', 'europe_realms_index.png'),
                      ('politmap/shtrih.bmp', 'europe_politmap_hatching.png'),
                      ('politmap/introrealms.bmp', 'europe_introrealms_index.png')):
        p = os.path.join(mdir, sub)
        if os.path.exists(p):
            im = Image.open(p)
            im.load()
            im.convert('RGB').save(os.path.join(od, name))
            done.append(name)
    # political map: base terrain tinted by realm index + realm borders
    bp, rp = os.path.join(mdir, 'politmap/base.bmp'), os.path.join(mdir, 'politmap/realms.bmp')
    if os.path.exists(bp) and os.path.exists(rp):
        base = np.asarray(Image.open(bp).convert('RGB')).astype(np.float32)
        rim = Image.open(rp)
        idx = np.asarray(rim if rim.mode == 'P' else rim.convert('L')).astype(np.int32)
        rng = np.random.RandomState(7)
        n = int(idx.max()) + 1
        pal = rng.randint(60, 230, (n, 3)).astype(np.float32)
        # index 0 (and the most common index, likely sea) keep untinted
        counts = np.bincount(idx.ravel(), minlength=n)
        sea = int(np.argmax(counts))
        tint = pal[idx]
        mask = (idx != sea) & (idx != 0)
        out = base.copy()
        out[mask] = base[mask] * 0.55 + tint[mask] * 0.45
        border = np.zeros(idx.shape, bool)
        border[:, 1:] |= idx[:, 1:] != idx[:, :-1]
        border[1:, :] |= idx[1:, :] != idx[:-1, :]
        border &= mask | np.roll(mask, 1, 0) | np.roll(mask, 1, 1)
        out[border] = (40, 20, 10)
        Image.fromarray(out.clip(0, 255).astype(np.uint8)).save(os.path.join(od, 'europe_political_composite.png'))
        done.append('europe_political_composite.png (%d realm indices, sea index %d)' % (n, sea))
    # sheet of map pictures
    items = [(n, Image.open(os.path.join(od, n.split(' ')[0])).convert('RGBA')) for n in done]
    make_sheets(ctx.out, 'maps', 'Europe map pictures (Maps/Europe politmap + minimap)', items, cell=(1300, 1300),
                sheet_log=ctx.sheet_log)
    log('maps:', done)
    return done


# ----------------------------------------------------------------- movies

def step_movies(ctx):
    od = os.path.join(ctx.out, 'movies')
    os.makedirs(od, exist_ok=True)
    movies = []
    for r, ds, fs in os.walk(os.path.join(ctx.root, 'Movies')):
        for f in sorted(fs):
            if f.lower().endswith('.bik'):
                movies.append(os.path.join(r, f))
    ff = shutil.which('ffmpeg')
    has_bink = False
    if ff:
        try:
            codecs = subprocess.run([ff, '-hide_banner', '-codecs'], capture_output=True, text=True).stdout
            has_bink = 'binkvideo' in codecs
        except Exception:
            pass
    rows = []
    for m in movies:
        name = os.path.splitext(os.path.basename(m))[0]
        info = dict(file=rel_of(ctx.root, m), size=os.path.getsize(m))
        if has_bink:
            mp4 = os.path.join(od, name + '.mp4')
            if not os.path.exists(mp4):
                subprocess.run([ff, '-hide_banner', '-loglevel', 'error', '-y', '-i', m, '-c:v', 'libx264',
                                '-pix_fmt', 'yuv420p', '-crf', '18', '-c:a', 'aac', '-b:a', '160k', mp4])
            probe = subprocess.run([ff, '-hide_banner', '-i', m], capture_output=True, text=True).stderr
            mm = re.search(r'Duration: ([\d:.]+)', probe)
            vv = re.search(r'Video: (\w+).*?(\d{2,5}x\d{2,5}).*?([\d.]+) fps', probe)
            info['duration'] = mm.group(1) if mm else '?'
            info['video'] = '%s %s %s fps' % vv.groups() if vv else '?'
            # poster frames: 1/4, 1/2, 3/4 into the movie
            try:
                h, mi, s = info['duration'].split(':')
                dur = int(h) * 3600 + int(mi) * 60 + float(s)
            except Exception:
                dur = 4
            for k, frac in enumerate((0.25, 0.5, 0.75)):
                pp = os.path.join(od, '%s_frame%d.png' % (name, k + 1))
                if not os.path.exists(pp):
                    subprocess.run([ff, '-hide_banner', '-loglevel', 'error', '-y', '-ss', '%.2f' % (dur * frac),
                                    '-i', m, '-frames:v', '1', pp])
            info['mp4'] = os.path.exists(mp4)
        rows.append(info)
    with open(os.path.join(od, 'movies.json'), 'w') as fh:
        json.dump(dict(ffmpeg=ff, bink_supported=has_bink, movies=rows), fh, indent=1)
    log('movies:', rows)
    return rows


# ------------------------------------------------------------------- main

def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('extracted')
    ap.add_argument('out')
    ap.add_argument('--steps', default='png,sheets,fonts,maps,movies,screens')
    ap.add_argument('--jobs', type=int, default=max(1, (os.cpu_count() or 2) - 2))
    ap.add_argument('--force', action='store_true')
    a = ap.parse_args()
    root = os.path.abspath(a.extracted)
    out = os.path.abspath(a.out)
    os.makedirs(out, exist_ok=True)
    steps = a.steps.split(',')
    if 'png' in steps:
        step_png(root, out, a.jobs, a.force)
    ctx = None
    if any(s in steps for s in ('sheets', 'fonts', 'maps', 'screens')):
        ctx = Ctx(root, out)
        log('img index: %d descriptor layers; red colour ramp = %d' % (len(ctx.idx), ctx.red))
    if 'sheets' in steps:
        step_sheets(ctx)
    if 'fonts' in steps:
        step_fonts(ctx)
    if 'maps' in steps:
        step_maps(ctx)
    if 'movies' in steps:
        step_movies(ctx or Ctx(root, out))
    if 'screens' in steps:
        import koh_screens
        koh_screens.step_screens(ctx)
    if ctx and ctx.sheet_log:
        p = os.path.join(out, 'sheets', 'index.json')
        old = []
        if os.path.exists(p):
            try:
                old = json.load(open(p))
            except Exception:
                old = []
        names = {s['name'] for s in ctx.sheet_log}
        merged = [s for s in old if s['name'] not in names] + ctx.sheet_log
        with open(p, 'w') as fh:
            json.dump(merged, fh, indent=1)


if __name__ == '__main__':
    main()
