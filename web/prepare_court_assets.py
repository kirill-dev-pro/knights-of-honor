#!/usr/bin/env python3
"""Ассеты двора (Q9): портреты, рамки профессий, иконки приказов и навыков, тексты и имена рыцарей.

Отдельно от web/prepare_assets.py (его ведёт стратегическая карта Q3b), чтобы задачи не правили один файл.
Источники (read-only, gitignored): extracted/full/ (RUS 1.05, Q2), art/full/png/ (PNG-зеркало render_art),
docs/data/json-full/spies.json. Результат коммитится:

  ui/court/portraits_normal.png  538 лиц 50×63 (Nobles/Portraits/<раса>/normal), 32 в ряд, палитра 256 цветов
  ui/court/portraits_large.png   те же 538 лиц 86×106 (normal+) — карточка рыцаря
                                 порядок: Euro noble 0…307, Arab noble 308…407, Euro lady 408…507, Arab lady 508…537
  ui/court/frames.png            рамки профессий Screens/PlayWnd/Marshals/<prof>.rle (лист 177×132 = 3×2 ячейки 59×66)
                                 построчно: marshal trader cleric farmer builder spy pope patriarch crusader empty
  ui/court/actions.png           иконки приказов NobleMenu/actions/*.bmp (полоса 4 кадра 33×33), по строке на приказ
  ui/court/skills.png            23 навыка + no_skill: Nobles/Skills/*_small.bmp (69×57 × 3 уровня), по столбцу на навык
  ui/court/icons.png             звёзды, короны, глаз внедрения, клетка, замок наместника, рамки портретов
  ui/court/back.png              фон окна двора 760×540 (камень + пергамент: у knights_info_dlg в 1.05 фона нет)
  data/court.json                раскладка атласов, имена рыцарей по регионам (Maps/Europe/knights), RU-формы имён
                                 (Texts/knights/eu_knights*.tsv), титулы с падежами (titles.tsv), строки двора
  data/spies.json                копия docs/data/json-full/spies.json (миссии шпионов, Q13) байт в байт

Запуск из корня репозитория:  venv/bin/python web/prepare_court_assets.py
"""
import csv
import glob
import io
import json
import os
import re
import shutil
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FULL = os.path.join(ROOT, 'extracted', 'full')
PNG = os.path.join(ROOT, 'art', 'full', 'png')
JSON_FULL = os.path.join(ROOT, 'docs', 'data', 'json-full')
OUT = os.path.join(ROOT, 'web', 'assets')
sys.path.insert(0, os.path.join(ROOT, 'tools'))

PORTRAIT_SETS = (('Euro', 'noble'), ('Arab', 'noble'), ('Euro', 'lady'), ('Arab', 'lady'))
PORTRAIT_COLS = 32
FRAMES = ('marshal', 'trader', 'cleric', 'farmer', 'builder', 'spy', 'pope', 'patriarch', 'crusader', 'empty')
SKILLS = ('leadership_m', 'dread_m', 'swordsman_m', 'archer_m', 'spearman_m', 'cavalry_m', 'learning_m',
          'ballistics_m', 'strategist_m', 'healer_m', 'conqueror_m', 'admiral_m', 'enforcer_m', 'tactics_m',
          'logistics_m', 'siegecraft_m', 'engineering_m', 'joustling_m', 'endurance_m', 'stalker_m', 'ironfist_m',
          'manuvers_m', 'fanatic_m', 'no_skill')
# имя файла иконки навыка, если отличается от id
SKILL_FILE = {'engineering_m': 'engineer_m'}
# строки, нужные двору: таблица → ключи (None — вся таблица)
TEXT_TABLES = {
    'skills': None, 'skillsdescr': None, 'cmddescr': None, 'prisoners': None, 'spy': None, 'titlesfmt': None,
    'kage': None, 'popes': None, 'eu_towns': None,
}
UI_HELP_FILES = ('03RoyalCourt.ini', '19WORKFILE.ini', 'new.ini')
POPE_KEYS = ('preach_crusade', 'excomunicate', 'get_out_of_my_court', 'withdraw')
BACK_SIZE = (760, 540)


def out(rel):
    p = os.path.join(OUT, rel)
    os.makedirs(os.path.dirname(p), exist_ok=True)
    return p


def png(rel):
    return os.path.join(PNG, rel + '.png')


def read_text(path):
    raw = open(path, 'rb').read()
    if raw[:2] in (b'\xff\xfe', b'\xfe\xff'):
        return raw.decode('utf-16')
    try:
        return raw.decode('utf-8')
    except UnicodeDecodeError:
        return raw.decode('cp1251')


def sections(text):
    """[секция] → список непустых строк без комментариев."""
    res, cur = {}, None
    for ln in text.splitlines():
        s = ln.split(';', 1)[0].strip()
        if not s:
            continue
        m = re.match(r'^\[(.+)\]$', s)
        if m:
            cur = m.group(1).strip().lower()
            res.setdefault(cur, [])
        elif cur is not None:
            res[cur].append(s)
    return res


# ------------------------------------------------------------------ портреты

def build_portraits(Image):
    meta = {}
    for size, key, (w, h) in (('normal', 'normal', (50, 63)), ('normal+', 'large', (86, 106))):
        files = []
        ranges = {}
        for race, kind in PORTRAIT_SETS:
            fs = sorted(glob.glob(os.path.join(PNG, 'Images', 'Nobles', 'Portraits', race, size, kind + '_*.bmp.png')))
            ranges['%s_%s' % (race.lower(), kind)] = [len(files), len(fs)]
            files += fs
        n = len(files)
        rows = (n + PORTRAIT_COLS - 1) // PORTRAIT_COLS
        atlas = Image.new('RGB', (PORTRAIT_COLS * w, rows * h))
        for i, f in enumerate(files):
            im = Image.open(f).convert('RGB').crop((0, 0, w, h))
            atlas.paste(im, ((i % PORTRAIT_COLS) * w, (i // PORTRAIT_COLS) * h))
        q = atlas.quantize(colors=256, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.FLOYDSTEINBERG)
        q.save(out('ui/court/portraits_%s.png' % key), optimize=True)
        meta[key] = dict(cell=[w, h], cols=PORTRAIT_COLS, count=n)
        meta['sets'] = ranges
    return meta


# ------------------------------------------------------------------ рамки, иконки, приказы, навыки

def build_frames(Image):
    sheet = Image.new('RGBA', (177, 132 * len(FRAMES)), (0, 0, 0, 0))
    for i, f in enumerate(FRAMES):
        im = Image.open(png('Images/Screens/PlayWnd/Marshals/%s.rle' % f)).convert('RGBA')
        sheet.alpha_composite(im, (0, i * 132))
    sheet.save(out('ui/court/frames.png'), optimize=True)
    return dict(kinds=list(FRAMES), cell=[59, 66], cols=3, rows=2)


def build_actions(Image):
    adir = os.path.join(PNG, 'Images', 'Screens', 'PlayWnd', 'NobleMenu', 'actions')
    names = sorted(os.path.basename(p)[:-len('.bmp.png')] for p in glob.glob(os.path.join(adir, '*.bmp.png')))
    sheet = Image.new('RGBA', (132, 33 * len(names)), (0, 0, 0, 0))
    for i, n in enumerate(names):
        im = Image.open(png('Images/Screens/PlayWnd/NobleMenu/actions/%s.bmp' % n)).convert('RGBA')
        sheet.alpha_composite(im.crop((0, 0, 132, 33)), (0, i * 33))
    sheet.save(out('ui/court/actions.png'), optimize=True)
    return dict(names=names, cell=[33, 33], states=['normal', 'hover', 'pressed', 'disabled'])


def build_skills(Image):
    sheet = Image.new('RGBA', (69 * len(SKILLS) + 35 * len(SKILLS), 171), (0, 0, 0, 0))
    for i, s in enumerate(SKILLS):
        f = SKILL_FILE.get(s, s)
        im = Image.open(png('Images/Nobles/Skills/%s_small.bmp' % f)).convert('RGBA')
        sheet.alpha_composite(im.crop((0, 0, 69, 171)), (i * 69, 0))
        tiny = png('Images/Nobles/Skills/tiny/%s.bmp' % f)
        if os.path.isfile(tiny):
            t = Image.open(tiny).convert('RGBA').crop((0, 0, 35, 87))
            sheet.alpha_composite(t, (69 * len(SKILLS) + i * 35, 0))
    # иконки навыков непрозрачные: палитра 256 цветов (как портреты) — втрое легче
    sheet.convert('RGB').quantize(colors=256, method=Image.Quantize.MEDIANCUT).save(out('ui/court/skills.png'),
                                                                                  optimize=True)
    return dict(ids=list(SKILLS), cell=[69, 57], tiny_x=69 * len(SKILLS), tiny_cell=[35, 29], levels=3)


ICONS = (
    ('star_gold', 'Images/Screens/PlayWnd/star_gold.rle', None),
    ('star_grey', 'Images/Screens/PlayWnd/star_grey.rle', None),
    ('king_crown', 'Images/Screens/PlayWnd/Noble Info/king_crown.rle', None),
    ('prince_crown', 'Images/Screens/PlayWnd/Noble Info/prince_crown.rle', None),
    ('pope_crown', 'Images/Screens/PlayWnd/Noble Info/pope_crown.rle', None),
    ('patr_crown', 'Images/Screens/PlayWnd/Noble Info/patr_crown.rle', None),
    ('puppet_king_crown', 'Images/Screens/PlayWnd/Noble Info/puppet_king_crown.rle', None),
    ('marshal_died', 'Images/Screens/PlayWnd/Noble Info/marshal_died.rle', None),
    ('governor', 'Images/Screens/PlayWnd/Marshals/governor_castle.rle', None),
    ('prisoner', 'Images/Screens/PlayWnd/Marshals/prisoner.rle', None),
    ('cage', 'Images/Screens/PlayWnd/Marshals/cage.rle', (0, 432, 53, 486)),   # последний кадр — решётка опущена
    ('infiltrating', 'Images/Screens/PlayWnd/Spies/infiltrating.rle', None),
    ('spy_work', 'Images/Screens/PlayWnd/Spies/spy_work.rle', None),
    ('inf_marshal', 'Images/Screens/PlayWnd/Spies/inf_marshal.rle', None),
    ('inf_trader', 'Images/Screens/PlayWnd/Spies/inf_trader.rle', None),
    ('inf_cleric', 'Images/Screens/PlayWnd/Spies/inf_cleric.rle', None),
    ('inf_farmer', 'Images/Screens/PlayWnd/Spies/inf_farmer.rle', None),
    ('inf_builder', 'Images/Screens/PlayWnd/Spies/inf_builder.rle', None),
    ('inf_spy', 'Images/Screens/PlayWnd/Spies/inf_spy.rle', None),
    ('frame_large', 'Images/Nobles/Portraits/Euro/Big/frame.rle', None),
    ('frame_small', 'Images/Nobles/Portraits/small_frame.rle', (0, 0, 42, 54)),
    ('skill_border', 'Images/Nobles/Skills/borders_small.rle', (0, 0, 80, 67)),
    ('skill_border_sel', 'Images/Nobles/Skills/borders_small.rle', (0, 201, 80, 268)),
    ('missing_spy', 'Images/Nobles/Portraits/missing_spy.bmp', None),
    ('missing_general', 'Images/Nobles/Portraits/missing_general.bmp', None),
)


def build_icons(Image):
    from prepare_assets import pack  # noqa: E402 — полочная упаковка из основного сборщика
    items = []
    for key, rel, crop in ICONS:
        p = png(rel)
        im = Image.open(p).convert('RGBA')
        if crop:
            im = im.crop(crop)
        items.append((key, im))
    atlas, pos = pack(items, 512, align=1, gap=2)
    atlas.save(out('ui/court/icons.png'), optimize=True)
    return pos


def build_back(Image, ImageDraw):
    """Фон окна двора: каменная рама с золотой нитью, внутри — пергамент свитка сообщения."""
    w, h = BACK_SIZE
    back = Image.new('RGBA', (w, h), (0, 0, 0, 0))
    stone = Image.open(png('Images/Screens/PlayWnd/NobleMenu/back_6.rle')).convert('RGBA')
    # камень: внутренняя часть полосы меню рыцаря (228×56) плиткой — та же фактура, что на верхней панели
    tile = stone.crop((10, 10, 218, 46))
    for ty in range(0, h, tile.height):
        for tx in range(0, w, tile.width):
            back.alpha_composite(tile, (tx, ty))
    parch = Image.open(png('Images/Screens/PlayWnd/Messages/msg_back.rle')).convert('RGBA')
    inner = parch.crop((70, 80, parch.width - 70, parch.height - 90)).resize((w - 24, h - 58))
    back.alpha_composite(inner, (12, 46))
    d = ImageDraw.Draw(back)
    gold, dark = (168, 156, 118, 255), (28, 29, 26, 255)
    d.rectangle((0, 0, w - 1, h - 1), outline=dark, width=2)
    d.rectangle((3, 3, w - 4, h - 4), outline=gold, width=1)
    d.rectangle((11, 45, w - 12, h - 12), outline=gold, width=1)
    d.rectangle((10, 44, w - 11, h - 11), outline=dark, width=1)
    back.convert('RGB').quantize(colors=256, method=Image.Quantize.MEDIANCUT).save(out('ui/court/back.png'),
                                                                                optimize=True)
    return dict(size=[w, h])


# ------------------------------------------------------------------ имена, титулы, тексты

def tsv_forms(path):
    rows = list(csv.reader(io.StringIO(read_text(path)), delimiter='\t'))
    head = [x.strip().lstrip('\ufeff') for x in rows[0]]
    res = {}
    for r in rows[1:]:
        if not r or not r[0].strip() or r[0].strip() == 'default':
            continue
        rec = {head[i]: c.strip() for i, c in enumerate(r) if i < len(head) and i > 0 and c.strip()}
        res[r[0].strip()] = rec
    return res


def build_names():
    kdir = os.path.join(FULL, 'Maps', 'Europe', 'knights')
    regions = {}
    for f in sorted(glob.glob(os.path.join(kdir, '*.in2'))):
        key = os.path.splitext(os.path.basename(f))[0].lower()
        s = sections(read_text(f))
        rules = dict(l.split('=', 1) for l in s.get('rules', []) if '=' in l)
        rules = {k.strip().lower(): v.strip() for k, v in rules.items()}
        regions[key] = dict(title=rules.get('title', 'Count').lower(), arab=rules.get('race', '').lower() == 'arab',
                            male=s.get('male', []), female=s.get('female', []))
    # запасной набор (Defs/Knights/def_names.in2) — Count, болгарские имена разработчиков
    s = sections(read_text(os.path.join(FULL, 'Defs', 'Knights', 'def_names.in2')))
    regions['default'] = dict(title='count', arab=False, male=s.get('male', []), female=s.get('female', []))
    provinces = {}
    for period in ('800', '1000', '1200'):
        s = sections(read_text(os.path.join(kdir, 'regions_%s.ini' % period)))
        m = {}
        for reg in regions:
            for p in s.get(reg, []):
                m[p.lower()] = reg
        provinces[period] = dict(sorted(m.items()))
    tdir = os.path.join(FULL, 'Texts', 'knights')
    forms = tsv_forms(os.path.join(tdir, 'eu_knights.tsv'))
    forms.update(tsv_forms(os.path.join(tdir, 'eu_knights;2.tsv')))
    titles = tsv_forms(os.path.join(tdir, 'titles.tsv'))
    titles = {k.lower(): v for k, v in titles.items()}
    return regions, provinces, forms, titles


def build_texts():
    import defs_to_json as D
    D.LEGACY_ENCODING = 'cp1251'
    t = D.Texts(os.path.join(FULL, 'Texts'))
    texts = {}
    for table, keys in TEXT_TABLES.items():
        for k, v in (t.tables.get(table) or {}).items():
            if isinstance(v, str) and (keys is None or k in keys):
                texts['%s;%s' % (table, k)] = v
    for k, v in (t.tables.get('ui_help') or {}).items():
        src = t.src.get(('ui_help', k), '')
        if isinstance(v, str) and (src.endswith(UI_HELP_FILES) or k.split('_d')[0] in POPE_KEYS):
            texts['ui_help;%s' % k] = v
    for k in ('kn_knightsof', 'kn_name', 'kn_loyalty', 'kn_state', 'kn_location', 'close'):
        v = (t.tables.get('knights_info_dlg') or {}).get(k)
        if isinstance(v, str):
            texts['knights_info_dlg;%s' % k] = v
    return dict(sorted(texts.items()))


def main():
    if not os.path.isdir(FULL) or not os.path.isdir(PNG):
        sys.exit('нужны extracted/full/ (Q2) и art/full/png/ (tools/render_art.py)')
    from PIL import Image, ImageDraw
    atlas = dict(portraits=build_portraits(Image), frames=build_frames(Image), actions=build_actions(Image),
                 skills=build_skills(Image), icons=build_icons(Image), back=build_back(Image, ImageDraw))
    regions, provinces, forms, titles = build_names()
    used = set()
    for r in regions.values():
        used.update('%s.m' % n for n in r['male'])
        used.update('%s.f' % n for n in r['female'])
    name_ru = {k: v for k, v in sorted(forms.items()) if k in used or k.endswith(('.m', '.f'))}
    texts = build_texts()
    data = dict(_source='web/prepare_court_assets.py: Maps/Europe/knights, Texts/knights, Texts/help (RU 1.05)',
                atlas=atlas, regions=regions, region_provinces=provinces, name_ru=name_ru, titles=titles,
                texts=texts)
    with open(out('data/court.json'), 'w', encoding='utf-8') as fh:
        json.dump(data, fh, ensure_ascii=False, separators=(',', ':'))
    shutil.copyfile(os.path.join(JSON_FULL, 'spies.json'), out('data/spies.json'))
    total = sum(os.path.getsize(p) for p in glob.glob(out('ui/court/*.png')))
    print('портретов %d, регионов %d, имён RU %d, титулов %d, строк %d, ui/court %.1f МБ' % (
        atlas['portraits']['normal']['count'], len(regions), len(name_ru), len(titles), len(texts), total / 1e6))


if __name__ == '__main__':
    main()
