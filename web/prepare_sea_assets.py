#!/usr/bin/env python3
"""Ассеты морского боя (Q30): корабли армий на стратегической карте и фон окна боя.

Источник (read-only, gitignored) — extracted/full/ (RUS 1.05, Q2); в отдельном worktree его нет — тогда
KOH_SRC (по умолчанию основной checkout). Результат коммитится:

  strat/ship.png, strat/ship_w.png   Images/Units/Army/army_ShipSailing.rle (на ходу) и army_ShipAnchored.rle
                                     (стоит и в бою): RGBA без перекраски и карта веса W. Из 16 сторон — чётные 8,
                                     как у strat/army.png; столбцы 0…7 — на ходу, 8…15 — на якоре, 20 рядов —
                                     кадры по 100 мс. Клетка 154×150 обрезана до FRAME
  ui/battle/sea.png                  Images/Screens/PlayWnd/World battle/backs/sea.bmp (638×93)

Размеры клетки и точка ORIGIN повторены в src/game/ship.rs.
Запуск из корня репозитория:  venv/bin/python web/prepare_sea_assets.py  (нужны Pillow и numpy)
"""
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.environ.get('KOH_SRC', '/Users/kirill/Projects/games/knights-of-honor')
OUT = os.path.join(ROOT, 'web', 'assets')
sys.path[:0] = [os.path.join(ROOT, 'web'), os.path.join(ROOT, 'tools')]

CELL = (154, 150)     # клетка листа (army_ShipSailing.img: 2464×3000, 16 × 20)
IMG_ORIGIN = (85, 101)
FRAME = (24, 13, 128, 123)  # обрезка клетки: рамка всех кадров обоих листов с запасом
ROWS, DIRS = 20, 8


def full():
    for base in (ROOT, SRC):
        p = os.path.join(base, 'extracted', 'full')
        if os.path.isdir(p):
            return p
    sys.exit('нет extracted/full (KOH_SRC)')


def out(rel):
    p = os.path.join(OUT, rel)
    os.makedirs(os.path.dirname(p), exist_ok=True)
    return p


def main():
    from PIL import Image
    from prepare_assets import colorizable_sheet
    src = full()
    army = os.path.join(src, 'Images', 'Units', 'Army')
    rgb, weight = colorizable_sheet([os.path.join(army, 'army_%s.rle' % n) for n in ('ShipSailing', 'ShipAnchored')])
    w, h = FRAME[2] - FRAME[0], FRAME[3] - FRAME[1]
    for sheets, name in ((rgb, 'ship'), (weight, 'ship_w')):
        res = Image.new('RGBA', (2 * DIRS * w, ROWS * h), (0, 0, 0, 0))
        for s, im in enumerate(sheets):
            assert im.size == (CELL[0] * 16, CELL[1] * ROWS), im.size
            for row in range(ROWS):
                for d in range(DIRS):
                    x, y = 2 * d * CELL[0], row * CELL[1]
                    cell = im.crop((x, y, x + CELL[0], y + CELL[1]))
                    box = cell.getchannel('A').getbbox()
                    assert box and box[0] >= FRAME[0] and box[1] >= FRAME[1] and box[2] <= FRAME[2] and box[3] <= FRAME[3], box
                    res.paste(cell.crop(FRAME), ((s * DIRS + d) * w, row * h))
        res.save(out('strat/%s.png' % name), optimize=True)
        print(name, res.size)
    print('клетка %d×%d, origin %d,%d' % (w, h, IMG_ORIGIN[0] - FRAME[0], IMG_ORIGIN[1] - FRAME[1]))
    back = os.path.join(src, 'Images', 'Screens', 'PlayWnd', 'World battle', 'backs', 'sea.bmp')
    Image.open(back).convert('RGB').save(out('ui/battle/sea.png'), optimize=True)


if __name__ == '__main__':
    main()
