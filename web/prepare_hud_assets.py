#!/usr/bin/env python3
"""Ассеты HUD-рамки и курсоров (Q25) в web/assets/ — тот же принцип, что у prepare_endgame_assets.py:
источник — extracted/full/ (ванильные паки RUS 1.05), результат коммитится.

  ui/hud_frame.png            каменная рама 1024×768 (top_toolbar + main_world + square_minimap) — как в
                              prepare_assets.py, но без указателя Силы `[power_pointer]`: он теперь живой
                              (сдвиг 15 px на ступень, `param = 121` — ступень 0)
  ui/hud/power_pointer.png    указатель Силы державы (Top toolbar world/power_pointer.rle, 15×14)
  ui/hud/minimap_buttons.png  6 кнопок над миникартой (Square_minimap/*.bmp, кадры 26×26 N/R/S),
                              строка = кнопка в порядке MINIMAP_BUTTONS, 3 кадра (2-я строка `imagesize = 3,2`
                              — «включено» — отбрасывается: состояние показываем кадром S)
  cursors/<имя>.ani           14 анимированных курсоров Images/Cursors/*.ani — байт в байт (RIFF ACON;
                              разбирает src/data/ani.rs в рантайме)
  cursors/hand.bmp            15-й курсор — старая рука 32×32 без альфы (серый фон 128,128,128 — ключ)
  data/hud.json               строки табличек и миникарты: ui_help;03RoyalCourt (inc_kpower),
                              ui_help;08WVInterface (view_*, zoom_minimap), top_toolbar, piety;title

Источник по умолчанию — корень репозитория; рабочему дереву без extracted/ — KOH_SRC=<корень основного
клона>.  Запуск:  python3 web/prepare_hud_assets.py [--check]
"""
import json
import os
import re
import shutil
import sys

from PIL import Image, ImageFilter

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.environ.get('KOH_SRC', ROOT)
FULL = os.path.join(SRC, 'extracted', 'full')
ART_FULL = os.path.join(SRC, 'art', 'full')
OUT = os.path.join(ROOT, 'web', 'assets')
sys.path.insert(0, os.path.join(ROOT, 'tools'))

PW = 'Images/Screens/PlayWnd'
CURSORS = ('def', 'hand', 'hand-anim', 'sword', 'arrows', 'siege', 'assault', 'plunder', 'camp', 'deploy',
           'diplo', 'ladders', 'climb', 'wait')
# порядок строк листа = порядок `[child_N]` square_minimap.in2 по x
MINIMAP_BUTTONS = ('politmap', 'portraits', 'icons', 'labels', 'zoom', 'map')
STRINGS = {
    'ui_help;03RoyalCourt': ('inc_kpower', 'inc_kpower_d'),
    'ui_help;08WVInterface': ('view_piety', 'view_piety_d', 'view_books', 'view_books_d', 'view_treasury',
                              'view_treasury_d', 'view_polmap', 'view_polmap_d', 'view_shorthelp_0',
                              'view_shorthelp_1', 'view_shorthelp_d', 'view_realmnames_0', 'view_realmnames_1',
                              'view_realmnames_d', 'view_worldicons_0', 'view_worldicons_1', 'view_worldicons_d',
                              'view_morale_0', 'view_morale_1', 'view_morale_d', 'zoom_minimap',
                              'zoom_minimap_d'),
    'ui/top_toolbar': ('txt_power', 'txt_resources'),
    'ui/piety': ('title',),
}

OUTPUTS = (['ui/hud_frame.png'] + ['ui/hud/%s.png' % n for n in ('top_l', 'top_c', 'top_r', 'bottom', 'minimap', 'fill_top', 'fill_bottom')] + [ 'ui/hud/power_pointer.png', 'ui/hud/minimap_buttons.png', 'cursors/hand.bmp',
            'data/hud.json'] + ['cursors/%s.ani' % c for c in CURSORS])


def out(rel):
    p = os.path.join(OUT, rel)
    os.makedirs(os.path.dirname(p), exist_ok=True)
    return p


def read_ini(path):
    d = open(path, 'rb').read()
    for enc in ('utf-16', 'cp1251'):
        try:
            t = d.decode(enc)
            if enc == 'utf-16' and not d.startswith((b'\xff\xfe', b'\xfe\xff')):
                raise UnicodeError
            return t
        except UnicodeError:
            continue
    return d.decode('cp1251', 'replace')


def ini_strings(text):
    """[key] … 1 = строка (несколько строк до следующей секции склеиваются через \\n)."""
    res = {}
    for m in re.finditer(r'^\[([^\]\n]+)\][^\n]*\n(.*?)(?=^\[|\Z)', text, re.M | re.S):
        body = m.group(2)
        v = re.search(r'^\s*1\s*=\s*(.*?)\s*\Z', body.strip('\r\n'), re.M | re.S)
        if v:
            res[m.group(1).strip().lower()] = re.sub(r'\s*\r?\n\s*', ' ', v.group(1)).strip()
    return res


# верх и низ рамы на 1024×768: высота верхней полосы, верх нижних панелей
TOP_H, BOTTOM_Y = 95, 600


def frame_parts(parts):
    """Рама по частям для экрана шире 1024: верх — левая табличка, середина с местами двора, правая
    табличка; низ — панель кнопок и миникарта; `fill_*` — плитки камня и доски для промежутков."""
    import numpy as np
    top, bottom, mini = parts
    a = np.array(top.crop((0, 0, 1024, TOP_H)))
    # доска (бурая) отличается от камня (серого): рога середины отделяются от доски под ними
    r, b = a[..., 0].astype(int), a[..., 2].astype(int)
    wood = np.asarray(Image.fromarray(((r - b > 14) * 255).astype('uint8')).filter(ImageFilter.MedianFilter(5))) > 127
    ys, xs = np.mgrid[0:TOP_H, 0:1024]
    left = np.where(ys < 19, xs < 184, (ys < 47) & (xs < 236) & (wood | (xs < 184)))
    left |= (ys >= 19) & (ys < 47) & (xs < 206)
    left |= (ys >= 47) & (xs < 206)
    right = np.where(ys < 19, xs >= 838, (ys < 47) & (xs >= 790) & (wood | (xs >= 843)))
    right |= (ys >= 47) & (xs >= 822)
    left &= ~((ys >= 17) & (ys < 24) & (xs >= 184) & (xs < 206) & ~wood)
    for n, m in (('top_l', left), ('top_r', right), ('top_c', ~(left | right))):
        c = a.copy()
        c[~m] = 0
        Image.fromarray(c).save(out('ui/hud/%s.png' % n), optimize=True)
    bottom.crop((0, BOTTOM_Y, 1024, 768)).save(out('ui/hud/bottom.png'), optimize=True)
    mini.crop((0, BOTTOM_Y, 1024, 768)).save(out('ui/hud/minimap.png'), optimize=True)

    def mirror(im):
        t = Image.new('RGBA', (im.width * 2, im.height))
        t.paste(im, (0, 0))
        t.paste(im.transpose(Image.FLIP_LEFT_RIGHT), (im.width, 0))
        return t
    stone, plank = mirror(top.crop((996, 0, 1024, 19))), mirror(top.crop((940, 19, 1024, 52)))
    fill = Image.new('RGBA', (168, 52))
    for i in range(3):
        fill.paste(stone, (i * 56, 0))
    fill.paste(plank, (0, 19))
    fill.save(out('ui/hud/fill_top.png'), optimize=True)
    bottom.crop((64, 709, 95, 768)).save(out('ui/hud/fill_bottom.png'), optimize=True)


def build_frame():
    import koh_rle
    import koh_screens
    import render_art

    ctx = render_art.Ctx(FULL, ART_FULL)
    comp = koh_screens.Compositor(ctx)
    scr = os.path.join(FULL, 'Defs', 'Screens', 'PlayWnd')
    canvas = Image.new('RGBA', (1024, 768), (0, 0, 0, 0))
    parts = []
    for f in ('top_toolbar.in2', 'main_world.in2', 'square_minimap.in2'):
        tree = koh_rle.parse_tree(koh_rle.read_text(os.path.join(scr, f)))
        win = [c for c in tree['children'] if c['name'].lower() == 'window'][0]
        win = dict(win, children=[c for c in win['children'] if c['name'].lower() != 'power_pointer'])
        comp.draw(canvas, win, 0, 0, 1024, 768, 0, dict(drawn=0, hidden=0))
        part = Image.new('RGBA', (1024, 768), (0, 0, 0, 0))
        comp.draw(part, win, 0, 0, 1024, 768, 0, dict(drawn=0, hidden=0))
        parts.append(part)
    canvas.save(out('ui/hud_frame.png'), optimize=True)
    frame_parts(parts)

    render_art.load_any(os.path.join(FULL, PW, 'Top toolbar world', 'power_pointer.rle')).convert('RGBA').save(
        out('ui/hud/power_pointer.png'), optimize=True)

    sheet = Image.new('RGBA', (78, 26 * len(MINIMAP_BUTTONS)), (0, 0, 0, 0))
    for i, b in enumerate(MINIMAP_BUTTONS):
        im = render_art.load_any(os.path.join(FULL, PW, 'Square_minimap', b + '.bmp')).convert('RGBA')
        sheet.alpha_composite(im.crop((0, 0, 78, 26)), (0, 26 * i))
    sheet.save(out('ui/hud/minimap_buttons.png'), optimize=True)


def build_cursors():
    for c in CURSORS:
        shutil.copyfile(os.path.join(FULL, 'Images', 'Cursors', c + '.ani'), out('cursors/%s.ani' % c))
    shutil.copyfile(os.path.join(FULL, 'Images', 'Cursors', 'hand.bmp'), out('cursors/hand.bmp'))


def build_strings():
    strings = {}
    for table, keys in STRINGS.items():
        folder, name = table.split('/') if '/' in table else ('help', table)
        src = read_ini(os.path.join(FULL, 'Texts', folder, name + '.ini'))
        got = ini_strings(src)
        short = name.split(';')[0] if folder == 'help' else name
        for k in keys:
            if k not in got:
                raise SystemExit('нет строки %s;%s' % (table, k))
            strings['%s;%s' % (short if folder != 'help' else name, k)] = got[k]
    data = {'_source': 'extracted/full/Texts (RU) — prepare_hud_assets.py (Q25)', 'strings': strings}
    with open(out('data/hud.json'), 'w', encoding='utf-8') as f:
        json.dump(data, f, ensure_ascii=False, indent=1, sort_keys=True)
        f.write('\n')


def main():
    if '--check' in sys.argv:
        missing = [p for p in OUTPUTS if not os.path.exists(os.path.join(OUT, p))]
        print('нет: %s' % missing if missing else 'все %d файлов на месте' % len(OUTPUTS))
        return 1 if missing else 0
    if not os.path.isdir(FULL):
        raise SystemExit('нет %s (KOH_SRC=<корень основного клона>)' % FULL)
    build_frame()
    build_cursors()
    build_strings()
    print('готово: %d файлов' % len(OUTPUTS))
    return 0


if __name__ == '__main__':
    sys.exit(main())
