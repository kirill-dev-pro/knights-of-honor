#!/usr/bin/env python3
"""Ассеты армий (Q14): иконки отрядов и фоны панели армии / найма.

Источники (read-only, gitignored): extracted/full/ (RUS 1.05, Q2) и art/full/png/ (PNG-зеркало render_art).
В отдельном worktree их нет — тогда берутся из KOH_SRC (по умолчанию основной checkout). Результат коммитится:

  ui/army/icons.png      иконки отрядов Images/Units/Icons/Small/*.img (44×70) — по `[icons] small` из
                         Defs/Units/Military/<unit>.unit, 16 в ряд; порядок — data/army_ui.json `icons`
  ui/army/back.png       панель армии Screens/PlayWnd/Army world/back.rle (795×151, bottom_army_world.in2)
  ui/army/hire.png       окно найма hire_back.rle (441×258, bottom_wnd_buyarmy_world.in2)
  ui/army/merc.png       окно наёмников mercenary_back.rle (785×146)
  ui/army/state.png      полосы состояния army_outside/camp/fort/onship.bmp (215×39), по строке
  ui/army/castle.png     гарнизон army_castle.bmp (634×100)
  ui/army/food.png       значок обоза food.rle (44×45)
  data/army_ui.json      unit id → индекс иконки, раскладка атласов

Запуск из корня репозитория:  venv/bin/python web/prepare_army_assets.py  (нужен Pillow)
"""
import json
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.environ.get('KOH_SRC', '/Users/kirill/Projects/games/knights-of-honor')


def first_dir(*cands):
    for c in cands:
        if os.path.isdir(c):
            return c
    sys.exit('нет каталога: %s' % ' | '.join(cands))


FULL = first_dir(os.path.join(ROOT, 'extracted', 'full'), os.path.join(SRC, 'extracted', 'full'))
PNG = first_dir(os.path.join(ROOT, 'art', 'full', 'png'), os.path.join(SRC, 'art', 'full', 'png'))
OUT = os.path.join(ROOT, 'web', 'assets')
AW = 'Images/Screens/PlayWnd/Army world/'
CELL = (44, 70)
COLS = 16
STATES = ('army_outside', 'army_camp', 'army_fort', 'army_onship')


def out(rel):
    p = os.path.join(OUT, rel)
    os.makedirs(os.path.dirname(p), exist_ok=True)
    return p


def png(rel):
    return os.path.join(PNG, rel + '.png')


def small_icon(unit_file):
    """`[icons] small = images/units/icons/small/<x>.img` → путь PNG-зеркала (без регистра)."""
    path = os.path.join(FULL, unit_file)
    if not os.path.isfile(path):
        return None
    raw = open(path, 'rb').read().decode('cp1251', 'replace')
    m = re.search(r'^\s*small\s*=\s*(\S+)', raw, re.M | re.I)
    if not m:
        return None
    name = os.path.basename(m.group(1)).rsplit('.', 1)[0].lower()
    d = os.path.join(PNG, 'Images', 'Units', 'Icons', 'Small')
    for f in os.listdir(d):
        if f.lower() == name + '.rle.png':
            return os.path.join(d, f)
    return None


def main():
    from PIL import Image
    units = json.load(open(os.path.join(OUT, 'data', 'units.json'), encoding='utf-8'))['units']
    files, index = [], {}
    for u in units:
        uf = (u.get('unit_file') or {}).get('file')
        f = small_icon(uf) if uf else None
        if f is None:
            continue
        if f not in files:
            files.append(f)
        index[u['id']] = files.index(f)
    rows = (len(files) + COLS - 1) // COLS
    atlas = Image.new('RGBA', (COLS * CELL[0], rows * CELL[1]), (0, 0, 0, 0))
    for i, f in enumerate(files):
        im = Image.open(f).convert('RGBA').crop((0, 0) + CELL)
        atlas.alpha_composite(im, ((i % COLS) * CELL[0], (i // COLS) * CELL[1]))
    atlas.save(out('ui/army/icons.png'), optimize=True)
    for src, dst in (('back.rle', 'back'), ('hire_back.rle', 'hire'), ('mercenary_back.rle', 'merc'),
                     ('army_castle.bmp', 'castle'), ('food.rle', 'food')):
        Image.open(png(AW + src)).convert('RGBA').save(out('ui/army/%s.png' % dst), optimize=True)
    sheet = Image.new('RGBA', (215, 39 * len(STATES)), (0, 0, 0, 0))
    for i, s in enumerate(STATES):
        sheet.alpha_composite(Image.open(png(AW + s + '.bmp')).convert('RGBA').crop((0, 0, 215, 39)), (0, i * 39))
    sheet.save(out('ui/army/state.png'), optimize=True)
    meta = dict(icons=index, cell=list(CELL), cols=COLS, count=len(files), states=list(STATES),
                files=[os.path.basename(f) for f in files])
    json.dump(meta, open(out('data/army_ui.json'), 'w', encoding='utf-8'), ensure_ascii=False, indent=1)
    print('иконок %d на %d отрядов' % (len(files), len(index)))


if __name__ == '__main__':
    main()
