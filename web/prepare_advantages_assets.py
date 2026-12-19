#!/usr/bin/env python3
"""Ассеты окна «Преимущества державы» (F7) и импорта редких товаров (Q8).

Отдельно от web/prepare_assets.py (Q3/Q3b) и web/prepare_town_assets.py (Q6), чтобы задачи не правили один файл.
Источники (read-only, gitignored): extracted/full/ (RUS 1.05, Q2) и art/full/png/ (PNG-зеркало tools/render_art.py).
Результат коммитится:

  ui/advantages/cards.png      (палитра 256) 10 картин преимуществ Images/Screens/PlayWnd/economy/icons/advantages/<id>.bmp,
                               123×292 = 2 кадра по 146 (цвет / сепия-«силуэт»), в ряд в порядке
                               sim::tables::Advantage::ALL (= economy/advantages.in2)
  ui/advantages/goods.png      26 значков товаров 30×60 (цвет / сепия): 19 ходовых icons/valuables/<id>.bmp в порядке
                               goods.json goods, затем 7 редких icons/exotics/<id>.bmp (жёлтая подложка) — индекс
                               = sim::tables::GoodId
  ui/advantages/goods_l.png    (палитра 256) те же 26 больших картинок 136×136 (<id>_l.rle) — подсказка товара ([roll_image]),
                               13 в ряд
  ui/advantages/exotics_sw.png 7 значков ячейки импорта 32×64 (<id>_sw.bmp: цвет / серый) в порядке exotics
  ui/advantages/advselect.png  золотая рамка выбранной картины 148×169
  ui/advantages/tick.png       зелёная галочка 18×17 (PolitmapAssets/tick.rle) — «есть»
  ui/advantages/exotics_table.png    табличка «Импорт редких товаров» 143×96 (Castle interface/last/exoticsimport)
  ui/advantages/exotics_rollover.png рамка ячейки импорта 3 кадра 32×32 (N R S)
  ui/advantages/complete_back.png    картина «Малая победа» 613×430 (advantagescomplete/back.rle)
  ui/advantages/advcomplete.in2   раскладка message_advcomplete.in2 — байт в байт
  ui/advantages/importexotics.in2 раскладка bottom_wnd_importexotics_world.in2 — байт в байт
  data/advantages_texts.json   RU-строки: advantages (имена и _desc с разметкой %4…%), valuables/valuablesdesc,
                               exotics/exoticsdesc, advantagescomplete, exoticswnd, advantages_dlg, ui_help (импорт),
                               статьи библиотеки о преимуществах и редких товарах; порядок атласов (goods_order,
                               advantages_order) для проверки тестом; requires (порядок значков), en (имена EN)

Запуск из корня репозитория:  venv/bin/python web/prepare_advantages_assets.py [--check]
"""
import json
import os
import shutil
import sys

from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FULL = os.path.join(ROOT, 'extracted', 'full')
PNG = os.path.join(ROOT, 'art', 'full', 'png')
JSON_FULL = os.path.join(ROOT, 'docs', 'data', 'json-full')
OUT = os.path.join(ROOT, 'web', 'assets')
sys.path.insert(0, os.path.join(ROOT, 'tools'))

PLAY = 'Images/Screens/PlayWnd'
ICONS = PLAY + '/economy/icons'
# порядок sim::tables::Advantage::ALL
ADVANTAGES = ('glorious conquest', 'secret order', 'great cathedral', 'silk route', 'age of discoveries',
              'age of enlightment', 'great fortress', 'crop rotation', 'urbanization', 'spring festival')
SINGLE = {
    'advselect': PLAY + '/advantages/advselect.rle',
    'tick': PLAY + '/PolitmapAssets/tick.rle',
    'exotics_table': PLAY + '/Castle interface/last/exoticsimport/exotics_table.rle',
    'exotics_rollover': PLAY + '/Castle interface/last/exoticsimport/exotics_rollover.rle',
    'complete_back': PLAY + '/advantagescomplete/back.rle',
}
LAYOUTS = {'advcomplete': 'message_advcomplete.in2', 'importexotics': 'bottom_wnd_importexotics_world.in2'}
TABLES = ('advantages', 'valuables', 'valuablesdesc', 'exotics', 'exoticsdesc', 'advantagescomplete', 'exoticswnd',
          'advantages_dlg')
UI_HELP = ('worldviewbottom_importing_empty', 'worldviewbottom_importing_empty_d', 'btn_advantages_close',
           'btn_advantages_close_d')
ARTICLES = ('what is a kingdom advantage', 'how to gain an advantage', 'what is an exotic good',
            'what is a trade good')

OUTPUTS = (['ui/advantages/%s.png' % k for k in ('cards', 'goods', 'goods_l', 'exotics_sw')]
           + ['ui/advantages/%s.png' % k for k in SINGLE]
           + ['ui/advantages/%s.in2' % k for k in LAYOUTS]
           + ['data/advantages_texts.json'])


def out(rel):
    p = os.path.join(OUT, rel)
    os.makedirs(os.path.dirname(p), exist_ok=True)
    return p


def png(rel):
    """PNG-зеркало art/full/png/<путь>.<ext>.png (регистр имени файла — как получится: Honey.bmp, Wax.bmp)."""
    p = os.path.join(PNG, rel + '.png')
    if not os.path.isfile(p):
        d, name = os.path.split(p)
        if os.path.isdir(d):
            for f in os.listdir(d):
                if f.lower() == name.lower():
                    p = os.path.join(d, f)
                    break
    if not os.path.isfile(p):
        raise SystemExit('нет %s — сначала tools/render_art.py' % p)
    return Image.open(p).convert('RGBA')


def atlas(images, cols):
    w, h = images[0].size
    rows = (len(images) + cols - 1) // cols
    sheet = Image.new('RGBA', (w * cols, h * rows), (0, 0, 0, 0))
    for i, im in enumerate(images):
        assert im.size == (w, h), (im.size, (w, h))
        sheet.paste(im, ((i % cols) * w, (i // cols) * h))
    return sheet


def goods_order():
    with open(os.path.join(JSON_FULL, 'goods.json'), encoding='utf-8') as fh:
        g = json.load(fh)
    return [x['id'] for x in g['goods']], [x['id'] for x in g['exotics']]


def build_images():
    goods, exotics = goods_order()
    assert (len(goods), len(exotics)) == (19, 7), (len(goods), len(exotics))
    cards = [png('%s/advantages/%s.bmp' % (ICONS, a)) for a in ADVANTAGES]
    # палитра 256 цветов (как портреты двора): картины 24-битные, но на экране 1:1 разницы не видно, а вес втрое меньше
    atlas(cards, 10).convert('RGB').quantize(256, method=Image.Quantize.MEDIANCUT).save(
        out('ui/advantages/cards.png'), optimize=True)
    small = ([png('%s/valuables/%s.bmp' % (ICONS, g)) for g in goods]
             + [png('%s/exotics/%s.bmp' % (ICONS, g)) for g in exotics])
    atlas(small, 26).convert('RGB').save(out('ui/advantages/goods.png'), optimize=True)
    large = ([png('%s/valuables/%s_l.rle' % (ICONS, g)) for g in goods]
             + [png('%s/exotics/%s_l.rle' % (ICONS, g)) for g in exotics])
    atlas(large, 13).quantize(256, method=Image.Quantize.FASTOCTREE).save(out('ui/advantages/goods_l.png'),
                                                                         optimize=True)
    sw = [png('%s/exotics/%s_sw.bmp' % (ICONS, g)) for g in exotics]
    atlas(sw, 7).convert('RGB').save(out('ui/advantages/exotics_sw.png'), optimize=True)
    for key, rel in SINGLE.items():
        png(rel).save(out('ui/advantages/%s.png' % key), optimize=True)
    for key, name in LAYOUTS.items():
        shutil.copyfile(os.path.join(FULL, 'Defs', 'Screens', 'PlayWnd', name), out('ui/advantages/%s.in2' % key))
    return goods, exotics


def build_texts(goods, exotics):
    import defs_to_json as D
    D.LEGACY_ENCODING = 'cp1251'
    ru = D.Texts(os.path.join(FULL, 'Texts'))
    strings = {}
    for t in TABLES:
        table = ru.tables.get(t)
        if not isinstance(table, dict):
            raise SystemExit('нет таблицы строк %s' % t)
        for k, v in table.items():
            if isinstance(v, str):
                strings['%s;%s' % (t, k.lower())] = v
    for k in UI_HELP:
        v = ru.get('ui_help', k)
        if v is not None:
            strings['ui_help;%s' % k] = v
    for a in ARTICLES:
        art = ru.tables.get(a) or {}
        for k in ('title', 'body'):
            if isinstance(art.get(k), str):
                strings['%s;%s' % (a, k)] = art[k]
    # требования — в порядке файла (так значки стоят над картиной в оригинале), EN-имена — из руководства
    with open(os.path.join(JSON_FULL, 'advantages.json'), encoding='utf-8') as fh:
        requires = {a['id']: a['requires'] for a in json.load(fh)['advantages']}
    with open(os.path.join(OUT, 'data', 'names_en_ru.json'), encoding='utf-8') as fh:
        names = json.load(fh)
    en = {g: (names['goods'].get(g) or names['exotics'].get(g) or {}).get('en', g) for g in goods + exotics}
    en.update({a: names['advantages'].get(a, {}).get('en', a) for a in ADVANTAGES})
    data = dict(
        _source='extracted/full/Texts (RU 1.05): ' + ', '.join(TABLES) + ', ui_help (импорт), статьи '
                + ', '.join(ARTICLES) + '; порядок атласов — docs/data/json-full/goods.json, advantages.in2; '
                'requires — docs/data/json-full/advantages.json (порядок файла); en — data/names_en_ru.json',
        goods_order=goods + exotics,
        advantages_order=list(ADVANTAGES),
        requires={a: requires[a] for a in ADVANTAGES},
        en=en,
        strings=dict(sorted(strings.items())),
    )
    with open(out('data/advantages_texts.json'), 'w', encoding='utf-8') as fh:
        json.dump(data, fh, ensure_ascii=False, indent=0)
    return len(strings)


def main():
    if '--check' in sys.argv:
        missing = [r for r in OUTPUTS if not os.path.isfile(os.path.join(OUT, r))]
        if missing:
            raise SystemExit('нет: ' + ', '.join(missing))
        print('ok: %d файлов окна преимуществ' % len(OUTPUTS))
        return
    goods, exotics = build_images()
    n = build_texts(goods, exotics)
    total = sum(os.path.getsize(os.path.join(OUT, r)) for r in OUTPUTS)
    print('преимущества: 10 картин, %d товаров, %d строк, %d файлов, %.2f МБ'
          % (len(goods) + len(exotics), n, len(OUTPUTS), total / 1e6))


if __name__ == '__main__':
    main()
