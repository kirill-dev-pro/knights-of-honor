#!/usr/bin/env python3
"""Ассеты окна города (Q6) в web/assets/ — отдельно от prepare_assets.py (Q3/Q3b), тот же принцип:
источник — extracted/full/ (ванильные паки RUS 1.05) и art/full/ (PNG-зеркало tools/render_art.py), результат
коммитится, чтобы чистый клон запускался без extracted/ и art/.

  ui/town/elui.in2           попап «Доступные улучшения» (CELHolder) — байт в байт
  ui/town/happiness.in2      колонка «Настроения в …» (CHappinessHolder) — байт в байт
                             (сама колонка построек buildings.in2 уже лежит там от Q3)
  ui/town/buildings.png      68 иконок построек 66×205 (5 кадров по 41: обычная, стройка, нельзя пока, не хватает
                             золота, никогда), атлас 17×4 в порядке docs/data/json-full/buildings.json
  ui/town/buildings_l.png    те же 68 больших иконок 89×56 (полоса стройки), атлас 17×4
  ui/town/features.png       8 особенностей провинции 58×58 в порядке sim::tables::Feature::ALL
  ui/town/castle.png         12 значков уровня города 42×21 (Realm Icons/castle/castle1…12)
  ui/town/symbols.png        10 строчных символов 18×16 (Text Symbols: золото, еда, рабочие, книги, 4 благочестия,
                             люди, очко навыка) — для подсказок «(500 [зол], 200 [раб])»
  ui/town/*.png              фоны и кнопки: попап (eui/back), вкладки (3×2 кадра), рамка выбора, закрыть (3 кадра),
                             купить/отменить (4 кадра N R S D), улучшить (4 кадра), полоса стройки, фон «Настроений»,
                             12 значков факторов (2×2 кадра 42×30), лица, маркер, разделитель
  data/town_texts.json       строки RU: happiness.ini (+ newsf), assets.ini, ui_help (цена/требует/бонус, наместник,
                             склад, население), castle_world_view, obj_zone

Запуск из корня:  venv/bin/python web/prepare_town_assets.py [--check]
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

ECON = 'Images/Screens/PlayWnd/economy'
FEATURES = ('fish', 'game', 'pasture', 'marble deposits', 'silver deposits', 'sal', 'fertile soil', 'minerals')
SYMBOLS = ('gold', 'food', 'serfs', 'books', 'piety_cat', 'piety_ort', 'piety_mus', 'piety_pag', 'pipl', 'skill_pt')
HAP_ICONS = ('kingdom', 'dynasty', 'rebels', 'townimp', 'religion_c', 'religion_ce', 'religion_od', 'religion_oi',
             'religion_m', 'religion_p', 'taxes', 'wars')
SINGLE = {
    'eui_back': ECON + '/ui/eui/back.rle',
    'tab_left': ECON + '/ui/eui/left_button.bmp',
    'tab_middle': ECON + '/ui/eui/middle_button.bmp',
    'tab_right': ECON + '/ui/eui/right_button.bmp',
    'sel_frame': ECON + '/ui/eui/sel_frame.rle',
    'close': 'Images/Screens/PlayWnd/Castle interface/last/buy_army/close.rle',
    'buy': ECON + '/ui/Buildings/buy.rle',
    'cancel': ECON + '/ui/Buildings/cancel.rle',
    'upg': ECON + '/ui/Buildings/upg.rle',
    'pbar_back': ECON + '/ui/Buildings/pbar_back_b.rle',
    'pbar_full': ECON + '/ui/Buildings/pbar_full_b.rle',
    'happiness_back': 'Images/Screens/PlayWnd/Happiness/back.rle',
    'small_bullet': 'Images/Screens/PlayWnd/Happiness/small_bullet.rle',
    'separator': 'Images/Screens/PlayWnd/Happiness/separator.rle',
    'face_happy': 'Images/Screens/PlayWnd/Realm Icons/hap/happy_face_b.rle',
    'face_sad': 'Images/Screens/PlayWnd/Realm Icons/hap/sad_face_b.rle',
    'pbar_food_back': ECON + '/ui/pbar_back_b.rle',
}
SINGLE.update({'hap_' + k: 'Images/Screens/PlayWnd/Happiness/ico_%s.rle' % k for k in HAP_ICONS})

OUTPUTS = (['ui/town/elui.in2', 'ui/town/happiness.in2', 'ui/town/buildings.png', 'ui/town/buildings_l.png',
            'ui/town/features.png', 'ui/town/castle.png', 'ui/town/symbols.png', 'data/town_texts.json']
           + ['ui/town/%s.png' % k for k in SINGLE])

# строки ui_help, нужные окну (подсказки цены/требований/бонусов, наместник, склад, население, риск)
UI_HELP = ('cost', 'require', 'produce', 'bonuses', 'base_bonus', 'zones_bonus', 'villages_bonus', 'farms_bonus',
           'monasteries_bonus', 'harbours_bonus', 'happiness_bonus', 'foodstorage_bonus', 'attrition_bonus',
           'siegedefence_bonus', 'assign_governor', 'assign_governor_d', 'take_governor', 'take_governor_d',
           'worldviewbottom_food_storage', 'worldviewbottom_food_storage_d', 'worldviewbottom_ri_food',
           'worldviewbottom_ri_food_d', 'worldviewbottom_ri_emptygovernor', 'worldviewbottom_ri_emptygovernor_d',
           'erinfo_resfood', 'erinfo_resserfs', 'erinfo_townlevel', 'erinfo_townlevel_d', 'erinfo_revoltrisk',
           'erinfo_revoltrisk_d', 'happinesswnd_progress_building_icon_d', 'happinesswnd_progress_building_text',
           'happinesswnd_progress_building_text_d', 'happinesswnd_progress_building_serfs',
           'happinesswnd_progress_building_serfs_d', 'happiness_local', 'happiness_local_disabled',
           'happiness_loyalists', 'happiness_loyalists_disabled')
TABLES = ('happiness', 'assets', 'obj_zone', 'castle_world_view', 'castle_world', 'list assets', 'eu_towns')


def out(rel):
    p = os.path.join(OUT, rel)
    os.makedirs(os.path.dirname(p), exist_ok=True)
    return p


def png(rel):
    """PNG-зеркало art/full/png/<путь>.<ext>.png; без него — ошибка (нужен tools/render_art.py)."""
    p = os.path.join(PNG, rel + '.png')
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


def build_icons():
    with open(os.path.join(JSON_FULL, 'buildings.json'), encoding='utf-8') as fh:
        ids = [b['id'] for b in json.load(fh)['buildings']]
    icons = [png('%s/icons/buildings/%s.bmp' % (ECON, i)) for i in ids]
    large = [png('%s/icons/buildings/%s_l.bmp' % (ECON, i)) for i in ids]
    # исходники — 24-битные .bmp без прозрачности: RGB-PNG заметно легче
    atlas(icons, 17).convert('RGB').save(out('ui/town/buildings.png'), optimize=True)
    atlas(large, 17).convert('RGB').save(out('ui/town/buildings_l.png'), optimize=True)
    features = atlas([png('%s/icons/assets/%s.bmp' % (ECON, f)) for f in FEATURES], 8)
    features.convert('RGB').save(out('ui/town/features.png'), optimize=True)
    castles = [png('Images/Screens/PlayWnd/Realm Icons/castle/castle%d.rle' % n) for n in range(1, 13)]
    atlas(castles, 12).save(out('ui/town/castle.png'))
    atlas([png('Images/Screens/Text Symbols/%s.rle' % s) for s in SYMBOLS], 10).save(out('ui/town/symbols.png'))
    for key, rel in SINGLE.items():
        png(rel).save(out('ui/town/%s.png' % key))
    return len(ids)


def build_texts():
    import defs_to_json as D
    D.LEGACY_ENCODING = 'cp1251'
    ru = D.Texts(os.path.join(FULL, 'Texts'))
    strings = {}
    for t in TABLES:
        for k, v in (ru.tables.get(t) or {}).items():
            if isinstance(v, str):
                strings['%s;%s' % (t, k.lower())] = v
    for k in UI_HELP:
        v = ru.get('ui_help', k)
        if v is not None:
            strings['ui_help;%s' % k] = v
    with open(out('data/town_texts.json'), 'w', encoding='utf-8') as fh:
        json.dump(dict(_source='extracted/full/Texts (RU 1.05): ' + ', '.join(TABLES) + ', ui_help (выборка)',
                       strings=dict(sorted(strings.items()))), fh, ensure_ascii=False, indent=0)
    return len(strings)


def main():
    if '--check' in sys.argv:
        missing = [r for r in OUTPUTS if not os.path.isfile(os.path.join(OUT, r))]
        if missing:
            raise SystemExit('нет: ' + ', '.join(missing))
        print('ok: %d файлов окна города' % len(OUTPUTS))
        return
    for name in ('elui', 'happiness'):
        shutil.copyfile(os.path.join(FULL, 'Defs', 'Screens', 'PlayWnd', name + '.in2'), out('ui/town/%s.in2' % name))
    n = build_icons()
    s = build_texts()
    total = sum(os.path.getsize(os.path.join(OUT, r)) for r in OUTPUTS)
    print('окно города: %d построек, %d строк, %d файлов, %.2f МБ' % (n, s, len(OUTPUTS), total / 1e6))


if __name__ == '__main__':
    main()
