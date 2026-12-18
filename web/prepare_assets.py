#!/usr/bin/env python3
"""Сборка курируемых ассетов ремейка в web/assets/ из распакованного демо.

Источники (read-only, gitignored): extracted/demo/ (паки демо) и art/ (рендер tools/render_art.py).
Результат (коммитится в git, чтобы чистый клон запускался без extracted/ и art/):

  web/assets/maps/politmap_base.png  — нарисованный атлас Европы 1400×1400 (politmap/base.bmp, 16-бит → PNG)
  web/assets/maps/realms.bmp         — индексная карта провинций 1400×1400, 8 бит, КОПИЯ БАЙТ В БАЙТ
                                       (декодирует src/data/politmap.rs; номер провинции = синий канал палитры)
  web/assets/maps/minimap_mini.png   — миникарта 225×123 (Maps/Europe/minimap/mini.bmp) для окна миникарты HUD
  web/assets/ui/hud_frame.png        — каменная рамка HUD 1024×768 с ПРОЗРАЧНЫМ центром
                                       (top_toolbar + main_world + square_minimap из Defs/Screens/PlayWnd)
  web/assets/data/provinces.json     — 168 провинций: id, имя, отображаемое имя, bounds, castle_pt, surface

Запуск из корня репозитория (нужны Pillow; numpy не нужен):
    python3 web/prepare_assets.py            # всё
    python3 web/prepare_assets.py --check    # только проверить, что ассеты на месте
"""
import json
import os
import re
import shutil
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DEMO = os.path.join(ROOT, 'extracted', 'demo')
ART = os.path.join(ROOT, 'art')
OUT = os.path.join(ROOT, 'web', 'assets')

OUTPUTS = ['maps/politmap_base.png', 'maps/realms.bmp', 'maps/minimap_mini.png', 'ui/hud_frame.png',
           'data/provinces.json']


def out(rel):
    p = os.path.join(OUT, rel)
    os.makedirs(os.path.dirname(p), exist_ok=True)
    return p


def realms_ini():
    """realms.ini → {id: {name, bounds, castle_pt, surface}} для провинций 1..168 (моря 61440+ пропускаются)."""
    path = os.path.join(DEMO, 'Maps', 'Europe', 'map', 'realms.ini')
    txt = open(path, encoding='latin-1').read()
    res = {}
    for m in re.finditer(r'^\[(\d+)\]\s*$', txt, re.M):
        rid = int(m.group(1))
        if rid > 1000:  # морские зоны
            continue
        body = txt[m.end():txt.index('[/%d]' % rid, m.end())]

        def ints(key):
            mm = re.search(r'^\s*%s\s*=\s*([-\d, ]+)$' % key, body, re.M)
            return [int(v) for v in mm.group(1).split(',')] if mm else None

        res[rid] = dict(
            name=re.search(r'^\s*name\s*=\s*(.+?)\s*$', body, re.M).group(1),
            bounds=ints('bounds'),
            castle_pt=ints('castle_pt'),
            surface=(ints('surface') or [0])[0],
        )
    return res


def build_provinces():
    ini = realms_ini()
    kp = json.load(open(os.path.join(ROOT, 'docs', 'data', 'json', 'kingdoms_provinces.json'), encoding='utf-8'))
    display = {r['id']: r.get('display_name') or r['name'] for r in kp['realms']}
    provinces = []
    for rid in sorted(ini):
        r = ini[rid]
        provinces.append(dict(id=rid, name=r['name'], display_name=display.get(rid, r['name']),
                              bounds=r['bounds'], castle_pt=r['castle_pt'], surface=r['surface']))
    doc = dict(
        _source='extracted/demo/Maps/Europe/map/realms.ini + docs/data/json/kingdoms_provinces.json '
                '(web/prepare_assets.py)',
        _coords='bounds и castle_pt — в сетке 1792×1792 (16 px мира на клетку; мир 28672 px, map.ini sizepels). '
                'Политкарта 1400×1400: px = grid × 1400/1792.',
        grid_size=1792,
        world_size_pels=28672,
        provinces=provinces,
    )
    with open(out('data/provinces.json'), 'w', encoding='utf-8') as fh:
        json.dump(doc, fh, ensure_ascii=False, indent=1)
    return len(provinces)


def build_hud():
    """HUD 1024×768 на прозрачном фоне: тот же композитор, что и art/screens, но без фона-заглушки."""
    from PIL import Image
    sys.path.insert(0, os.path.join(ROOT, 'tools'))
    import render_art  # noqa: E402
    import koh_screens  # noqa: E402
    ctx = render_art.Ctx(DEMO, os.path.join(ROOT, 'art'))
    comp = koh_screens.Compositor(ctx)
    canvas = Image.new('RGBA', (1024, 768), (0, 0, 0, 0))
    pw = os.path.join(DEMO, 'Defs', 'Screens', 'PlayWnd')
    for f in ('top_toolbar.in2', 'main_world.in2', 'square_minimap.in2'):
        im, _ = comp.render_file(os.path.join(pw, f), full_screen=True)
        if im is not None:
            canvas.alpha_composite(im)
    canvas.save(out('ui/hud_frame.png'), optimize=True)


def main():
    if '--check' in sys.argv:
        missing = [r for r in OUTPUTS if not os.path.isfile(os.path.join(OUT, r))]
        if missing:
            print('нет ассетов: %s — запустите python3 web/prepare_assets.py' % ', '.join(missing))
            sys.exit(1)
        print('ассеты на месте')
        return
    if not os.path.isdir(DEMO):
        sys.exit('нет extracted/demo/ — сначала распакуйте паки (см. README.md, tools/kapb_unpack.py)')
    shutil.copyfile(os.path.join(DEMO, 'Maps', 'Europe', 'politmap', 'realms.bmp'), out('maps/realms.bmp'))
    base_png = os.path.join(ART, 'maps', 'europe_politmap_base.png')
    if os.path.isfile(base_png):
        shutil.copyfile(base_png, out('maps/politmap_base.png'))
    else:
        from PIL import Image
        Image.open(os.path.join(DEMO, 'Maps', 'Europe', 'politmap', 'base.bmp')).convert('RGB').save(
            out('maps/politmap_base.png'), optimize=True)
    from PIL import Image
    Image.open(os.path.join(DEMO, 'Maps', 'Europe', 'minimap', 'mini.bmp')).convert('RGB').save(
        out('maps/minimap_mini.png'), optimize=True)
    n = build_provinces()
    build_hud()
    for r in OUTPUTS:
        print('%-26s %9d байт' % (r, os.path.getsize(os.path.join(OUT, r))))
    print('провинций: %d' % n)


if __name__ == '__main__':
    main()
