"""Best-effort reconstruction of Knights of Honor UI windows from the layout
files in Defs/Screens (*.in2), compositing the BMP/RLE pieces they reference.

Layout model (as used by the .in2 files):
  [window]            root window: class, wndrectwh = x,y,w,h (x/y = -1: centred on 1024x768)
  [child] ... [/child]  child controls, nested; wndrectwh is relative to the parent
  backimage / backimage1 / backimage_clr / fullimage / lbackimage   drawn at the control origin
  tileimage           tiled over the control rect
  image + imagesize = cols,rows   a grid of state frames (stateorder = NRS: normal,
                      rollover, selected...); frame 0 (or imageidx) is drawn
  style = WL_HIDDEN   initially hidden: skipped (tab pages other than the first, popups)
Text labels are not drawn (they come from string tables at run time).

Only graphics are composited; called from render_art.py (step "screens").
"""
import os
import re

from PIL import Image, ImageDraw

import koh_rle
from render_art import (FONT, FONT_TITLE, TITLE_COL, colorkey, log, make_sheets, rel_of,
                        resolve_image)

SCREEN_W, SCREEN_H = 1024, 768
BACK_KEYS = ('backimage', 'backimage1', 'backimage_clr', 'fullimage', 'lbackimage', 'npaganback')


def _rect(node):
    v = koh_rle.ints(koh_rle.node_get(node, 'wndrectwh'), 4)
    if not v:
        v2 = koh_rle.ints(koh_rle.node_get(node, 'wndrect'), 4)
        if v2:
            return v2[0], v2[1], v2[2] - v2[0] + 1, v2[3] - v2[1] + 1
        return None
    return tuple(v[:4])


def _hidden(node):
    st = (koh_rle.node_get(node, 'style') or '').upper()
    return 'WL_HIDDEN' in st


class Compositor:
    def __init__(self, ctx):
        self.ctx = ctx
        self.root = ctx.root
        self.cache = {}
        self.missing = set()
        self.used = 0

    def image(self, ref, ckey=False):
        if not ref:
            return None
        key = (ref.lower(), ckey)
        if key in self.cache:
            return self.cache[key]
        p = resolve_image(self.root, ref)
        im = None
        if p and os.path.isfile(p):
            try:
                im = self.ctx.load(p, self.ctx.red if self.ctx.colorizable(p) else None, frame0=False)
                if ckey and p.lower().endswith('.bmp'):
                    im = colorkey(im)
            except Exception:
                im = None
        if im is None:
            self.missing.add(ref)
        self.cache[key] = im
        return im

    def draw(self, canvas, node, px, py, pw, ph, depth=0, stats=None):
        r = _rect(node)
        if r is None:
            x, y, w, h = 0, 0, pw, ph
        else:
            x, y, w, h = r
        if x == -1:
            x = (pw - w) // 2
        if y == -1:
            y = (ph - h) // 2
        ax, ay = px + x, py + y
        if depth > 0 and _hidden(node):
            # show the first hidden page of a tabbed dialog (e.g. piety_wnd);
            # other hidden controls (popups, alternative states) are skipped
            first_page = (depth == 1 and node['name'].lower().endswith('_wnd') and
                          any(koh_rle.node_get(node, k) for k in BACK_KEYS) and
                          not stats.get('page_shown'))
            if not first_page:
                stats['hidden'] += 1
                return
            stats['page_shown'] = True
        # background
        for k in BACK_KEYS:
            im = self.image(koh_rle.node_get(node, k))
            if im is not None:
                canvas.alpha_composite(im, (ax, ay)) if ax >= 0 and ay >= 0 else _paste(canvas, im, ax, ay)
                stats['drawn'] += 1
                break
        tile = self.image(koh_rle.node_get(node, 'tileimage'))
        if tile is not None and w > 0 and h > 0:
            layer = Image.new('RGBA', (w, h))
            for ty in range(0, h, tile.height):
                for tx in range(0, w, tile.width):
                    layer.alpha_composite(tile, (tx, ty))
            _paste(canvas, layer, ax, ay)
            stats['drawn'] += 1
        img = koh_rle.node_get(node, 'image')
        if img and koh_rle.node_get(node, 'class', '').lower() not in ('cdrawsourcedef',):
            im = self.image(img, ckey=True)
            if im is not None:
                cr = koh_rle.ints(koh_rle.node_get(node, 'imagesize'), 2) or [1, 1]
                cols, rows = max(1, cr[0]), max(1, cr[1])
                fw, fh = max(1, im.width // cols), max(1, im.height // rows)
                idx = koh_rle.ints(koh_rle.node_get(node, 'imageidx'))
                i = idx[0] if idx else 0
                c, rr = i % cols, (i // cols) % rows
                fr = im.crop((c * fw, rr * fh, (c + 1) * fw, (rr + 1) * fh))
                _paste(canvas, fr, ax, ay)
                stats['drawn'] += 1
        for ch in node['children']:
            self.draw(canvas, ch, ax, ay, w, h, depth + 1, stats)

    def render_file(self, path, full_screen=False):
        tree = koh_rle.parse_tree(koh_rle.read_text(path))
        wins = [c for c in tree['children'] if c['name'].lower() == 'window'] or tree['children']
        if not wins:
            return None, None
        win = wins[0]
        r = _rect(win) or (0, 0, SCREEN_W, SCREEN_H)
        x, y, w, h = r
        stats = dict(drawn=0, hidden=0)
        if full_screen:
            canvas = Image.new('RGBA', (SCREEN_W, SCREEN_H), (0, 0, 0, 0))
            self.draw(canvas, win, 0, 0, SCREEN_W, SCREEN_H, 0, stats)
        else:
            w = max(w, 1)
            h = max(h, 1)
            canvas = Image.new('RGBA', (w, h), (0, 0, 0, 0))
            win2 = dict(win)
            win2['keys'] = [(k, v) for k, v in win['keys'] if k != 'wndrectwh'] + [('wndrectwh', '0,0,%d,%d' % (w, h))]
            self.draw(canvas, win2, 0, 0, w, h, 0, stats)
        return canvas, stats


def _paste(canvas, im, x, y):
    # alpha_composite with clipping for negative / overflowing offsets
    sx, sy = max(0, -x), max(0, -y)
    dx, dy = max(0, x), max(0, y)
    w = min(im.width - sx, canvas.width - dx)
    h = min(im.height - sy, canvas.height - dy)
    if w <= 0 or h <= 0:
        return
    canvas.alpha_composite(im.crop((sx, sy, sx + w, sy + h)), (dx, dy))


def _backdrop(w, h):
    """Neutral dark backdrop so transparent window areas stay readable."""
    bg = Image.new('RGBA', (w, h), (24, 26, 30, 255))
    d = ImageDraw.Draw(bg)
    for i in range(-h, w, 24):
        d.line([(i, 0), (i + h, h)], fill=(30, 33, 38, 255))
    return bg


def step_screens(ctx):
    out = os.path.join(ctx.out, 'screens')
    os.makedirs(out, exist_ok=True)
    comp = Compositor(ctx)
    sdir = os.path.join(ctx.root, 'Defs', 'Screens')
    results = []
    for r, ds, fs in os.walk(sdir):
        ds.sort()
        for f in sorted(fs):
            if not f.lower().endswith('.in2') or f.lower() == 'apprects.in2':
                continue
            p = os.path.join(r, f)
            try:
                im, st = comp.render_file(p)
            except Exception as e:
                log('  ! screen %s %r' % (f, e))
                continue
            if im is None or st['drawn'] == 0 or not im.getbbox():
                results.append((rel_of(sdir, p), 0, None))
                continue
            name = rel_of(sdir, p)[:-4].replace('/', '__').replace(' ', '_')
            bg = _backdrop(im.width, im.height)
            bg.alpha_composite(im)
            bg.convert('RGB').save(os.path.join(out, name + '.png'))
            results.append((rel_of(sdir, p), st['drawn'], name + '.png'))

    # composite: the main in-game HUD on a 1024x768 screen
    pw = os.path.join(sdir, 'PlayWnd')
    hud_layers = ['top_toolbar.in2', 'main_world.in2', 'square_minimap.in2']
    canvas = _backdrop(SCREEN_W, SCREEN_H)
    n = 0
    for f in hud_layers:
        p = os.path.join(pw, f)
        if os.path.exists(p):
            im, st = comp.render_file(p, full_screen=True)
            if im is not None:
                canvas.alpha_composite(im)
                n += st['drawn']
    d = ImageDraw.Draw(canvas)
    d.text((330, 330), 'game world view', fill=(90, 95, 105, 255), font=FONT_TITLE)
    canvas.convert('RGB').save(os.path.join(out, '_main_game_hud_1024x768.png'))
    # composites: each major dialog over the HUD
    bottom_panels = ('bottom_wnd_castle_world.in2', 'enemy_kingdom.in2', 'army_world.in2')
    for f, label in (('kingdom_info.in2', 'kingdom'), ('Royal_family.in2', 'royal_family'),
                     ('own_kingdom_dlg.in2', 'diplomacy'), ('message_diploffer.in2', 'diplomacy_offer'),
                     ('menu_dlg.in2', 'main_menu'), ('knights_info_dlg.in2', 'knights_info'),
                     ('load_dlg.in2', 'load_game'), ('save_dlg.in2', 'save_game'),
                     ('ranking_dlg.in2', 'ranking'), ('Election.in2', 'election'),
                     ('bottom_wnd_castle_world.in2', 'province_castle'),
                     ('enemy_kingdom.in2', 'foreign_kingdom_diplomacy'),
                     ('army_world.in2', 'army')):
        p = os.path.join(pw, f)
        if not os.path.exists(p):
            continue
        im, st = comp.render_file(p, full_screen=True)
        if im is None or not st['drawn']:
            continue
        c2 = canvas.copy()
        if f in bottom_panels:
            # these panels replace the plain bottom toolbar
            c2 = _backdrop(SCREEN_W, SCREEN_H)
            for f2 in ('top_toolbar.in2', 'square_minimap.in2'):
                im2, _ = comp.render_file(os.path.join(pw, f2), full_screen=True)
                if im2 is not None:
                    c2.alpha_composite(im2)
        else:
            shade = Image.new('RGBA', (SCREEN_W, SCREEN_H), (0, 0, 0, 90))
            c2.alpha_composite(shade)
        c2.alpha_composite(im)
        c2.convert('RGB').save(os.path.join(out, '_hud_with_%s_1024x768.png' % label))

    with open(os.path.join(out, 'screens_index.tsv'), 'w') as fh:
        fh.write('layout_file\tpieces_drawn\toutput\n')
        for a, b, c in results:
            fh.write('%s\t%d\t%s\n' % (a, b, c or '(nothing drawable)'))
    with open(os.path.join(out, 'missing_images.txt'), 'w') as fh:
        fh.write('# image references in Defs/Screens that do not exist in the demo data\n')
        for m in sorted(comp.missing):
            fh.write(m + '\n')
    ok = [x for x in results if x[2]]
    log('screens: %d layout files, %d rendered, %d missing image refs' % (len(results), len(ok), len(comp.missing)))
    # overview sheets
    items = []
    for f in sorted(os.listdir(out)):
        if f.endswith('.png'):
            items.append((f[:-4], Image.open(os.path.join(out, f)).convert('RGBA')))
    make_sheets(ctx.out, 'screens_overview', 'Reconstructed UI windows (Defs/Screens layouts, graphics only)',
                items, cell=(360, 300), sheet_log=ctx.sheet_log)
    return results
