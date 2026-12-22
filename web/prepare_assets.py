#!/usr/bin/env python3
"""Сборка курируемых ассетов ремейка в web/assets/ из распакованной полной игры (RUS 1.05).

Источники (read-only, gitignored): extracted/full/ (ванильные паки 1.05, Q2), docs/data/json-full/ (таблицы Q2),
art/full/ (PNG-зеркало tools/render_art.py — ускоряет, но не обязательно), extracted/demo/ (EN-строки для пары EN/RU).
Результат (коммитится в git, чтобы чистый клон запускался без extracted/ и art/):

  maps/politmap_base.png    нарисованный атлас Европы 1400×1400 (politmap/base.bmp, 16-бит → PNG)
  maps/realms.bmp           индексная карта провинций 1400×1400, 8 бит, КОПИЯ БАЙТ В БАЙТ (src/data/politmap.rs)
  maps/minimap_mini.png     миникарта 225×123 (весь мир 1400×1400, сжатый неравномерно: 225/1400 × 123/1400)
  ui/hud_frame.png          каменная рамка HUD 1024×768 с прозрачным центром
  ui/buttons/*.png          полосы состояний (N, R, S) шести+ кнопок нижней панели (Main menu/*.rle)
  ui/windows/*.png          фоны окон (графика из Defs/Screens/**/*.in2, без текста), RGBA
  ui/screens/*.in2          сами раскладки окон байт в байт (их разбирает src/data/screens.rs)
  ui/shields_big.png        атлас гербов 67×83 (Images/Shields/Size 0), ячейка на уникальную тройку цветов/фигуры
  ui/shields_small.png      то же 27×33 (Size 1) — для щитов у замков на карте
  fonts/fonts.dat           растровые шрифты .bft RU 1.05 одним файлом (см. FONTS)
  data/provinces.json       168 провинций: id, имя, EN-имя, bounds, castle_pt, surface (realms.ini)
  data/kingdoms_provinces.json, data/names_en_ru.json, data/buildings.json — копии docs/data/json-full/ (Q2)
  data/constants.json, goods.json, advantages.json, happiness_rebels.json, religion.json, skills.json,
  data/units.json           копии docs/data/json-full/ для экономического ядра src/sim (Q5)
  data/heraldry.json        то, чего нет в JSON Q2: color1/color2/ornament/polit_color государств по эпохам,
                            палитра политкарты (Images/kingdom colors.bmp, 256), рампы colorization.bmp (16)
  data/kings.json           королевские семьи Maps/Europe/kings/<государство>;<эпоха>.txt
  data/ui_texts.json        RU/EN-строки интерфейса: все `text = таблица;ключ` из окон выше + словарные таблицы

Запуск из корня репозитория (нужны Pillow и numpy — их ставит venv из art/README.md):
    venv/bin/python web/prepare_assets.py            # всё
    venv/bin/python web/prepare_assets.py --check    # только проверить, что ассеты на месте
"""
import glob
import json
import os
import re
import shutil
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FULL = os.path.join(ROOT, 'extracted', 'full')
DEMO = os.path.join(ROOT, 'extracted', 'demo')
ART_FULL = os.path.join(ROOT, 'art', 'full')
JSON_FULL = os.path.join(ROOT, 'docs', 'data', 'json-full')
OUT = os.path.join(ROOT, 'web', 'assets')
sys.path.insert(0, os.path.join(ROOT, 'tools'))

PERIODS = ('800', '1000', '1200')

# Окна, которые ремейк открывает сейчас: ключ → (раскладка в Defs/Screens, дочерние узлы, которые не рисовать в фоне).
WINDOWS = {
    'province': ('PlayWnd/kingdom_info.in2', ('tab_piety', 'tab_books', 'tab_taxes')),  # панель провинции
    'kingdom_info': ('PlayWnd/kingdom_info.in2', ()),          # F6 «Казна державы», F8 «Обзор провинций»
    # F5 «Правящая династия»; строки навыков короля со звёздами рисует игра (по уровню), не фон
    'royal_family': ('PlayWnd/Royal_family.in2', ('king_skills',)),
    'advantages': ('PlayWnd/advantages.in2', ()),              # F7 «Преимущества державы»
    'ranking': ('PlayWnd/ranking_dlg.in2', ()),                # F9 «Ранжир держав»
    'menu': ('PlayWnd/menu_dlg.in2', ()),                      # Esc
    'buildings': ('PlayWnd/buildings.in2', ()),                # окно города (заглушка под Q6)
    # свиток сообщения: двор (заглушка под Q9) и F1 «Королевская библиотека» (заглушка).
    # knights_info_dlg рисуется пустым, Online help/Help.in2 — рамками с прозрачными дырами
    'court': ('PlayWnd/message_dlg.in2', ('goto',)),
    'legend': ('PlayWnd/politmaplegendvassals.in2', ()),       # легенда политкарты (государства/вассалы)
    'legend_religion': ('PlayWnd/politmaplegendreligion.in2', ()),
}
# Кнопки нижней панели (main_world.in2): полосы N/R/S.
BUTTONS = ('menu', 'help', 'dynasty', 'economy', 'advantages', 'realms', 'ranking', 'polit map')
# Шрифты Fonts/fonts.in2: ключ (`FONT_KEYS` в src/game/text.rs) → файл .bft. Лежат одной картинкой
# fonts/fonts.dat (серые пиксели = байты; PNG сжимает их вдесятеро): u32 число, на шрифт — 24 байта имени,
# u32 смещение, u32 длина.
FONTS = {
    'arial_6': 'Arial 6', 'arial_6b': 'Arial 6b', 'arial_8': 'Arial 8a', 'arial_8b': 'Arial 8ab',
    'arial_8i': 'Arial 8ai', 'arial_10': 'Arial 10a', 'arial_10b': 'Arial 10ab', 'arial_10i': 'Arial 10i',
    'arial_12': 'Arial 12a', 'verdana_8': 'Verdana 8', 'verdana_10b': 'Verdana 10b',
    'mon_cor_10': 'Monotype Corsiva 10ai', 'mon_cor_12': 'Monotype Corsiva 12ai',
    'mon_cor_13': 'Monotype Corsiva 13ai', 'mon_cor_13b': 'Monotype Corsiva 13abi',
    'mon_cor_14': 'Monotype Corsiva 14ai', 'mon_cor_14b': 'Monotype Corsiva 14abi',
    'mon_cor_16': 'Monotype Corsiva 16ai', 'mon_cor_17': 'Monotype Corsiva 17ai',
    'mon_cor_18': 'Monotype Corsiva 18ai', 'mon_cor_18b': 'Monotype Corsiva 18abi',
    'mon_cor_20': 'Monotype Corsiva 20ai', 'mon_cor_24': 'Monotype Corsiva 24ai',
    'old_eng_12': 'Old English Text MT 12a', 'old_eng_14': 'Old English Text MT 14a',
    'old_eng_16': 'Old English Text MT 16a', 'old_eng_18': 'Old English Text MT 18a',
    'old_eng_20': 'Old English Text MT 20a', 'old_eng_22': 'Old English Text MT 22a',
    'morpheus_16': 'Morpheus 16ab', 'morpheus_20': 'Morpheus 20ab', 'merced_14': 'Merced 14a',
    'gill_10': 'Gill Sans MT 10ab', 'cel_gara_11': 'Celtic Garamond the 2nd 11a',
    'cel_gara_14': 'Celtic Garamond the 2nd 14a',
}
# Таблицы строк, которые нужны целиком (помимо ссылок из окон).
TEXT_TABLES = ('main_game_toolbar', 'politicallegend', 'relig', 'titles', 'zone_village', 'royalfamilywnd',
               'onlinehelpwnd', 'top_toolbar', 'buildingsui', 'rankingdlg', 'kingdominfodlg', 'menu_dlg',
               'advantages_dlg', 'castle_world_view', 'start_europe')

# таблицы 1.05 для экономического ядра (src/sim, Q5) — копии байт в байт
SIM_TABLES = ('constants.json', 'goods.json', 'advantages.json', 'happiness_rebels.json', 'religion.json',
              'skills.json', 'units.json')

OUTPUTS = ['maps/politmap_base.png', 'maps/realms.bmp', 'maps/minimap_mini.png', 'ui/hud_frame.png',
           'ui/shields_big.png', 'ui/shields_small.png', 'ui/star.png',
           'data/provinces.json', 'data/kingdoms_provinces.json', 'data/names_en_ru.json', 'data/buildings.json',
           'data/heraldry.json', 'data/kings.json', 'data/ui_texts.json', 'data/declension.json'] + \
          ['ui/windows/%s.png' % k for k in WINDOWS] + ['ui/screens/%s.in2' % k for k in WINDOWS] + \
          ['ui/buttons/%s.png' % b.replace(' ', '_') for b in BUTTONS] + ['fonts/fonts.dat']
OUTPUTS += ['data/%s' % f for f in SIM_TABLES]


def out(rel):
    p = os.path.join(OUT, rel)
    os.makedirs(os.path.dirname(p), exist_ok=True)
    return p


def dump(obj, rel, indent=None):
    with open(out(rel), 'w', encoding='utf-8') as fh:
        json.dump(obj, fh, ensure_ascii=False, indent=indent, separators=(',', ':') if indent is None else None)


def read_latin(path):
    with open(path, 'rb') as fh:
        return fh.read().decode('cp1252', 'replace').replace('\r\n', '\n').replace('\r', '\n')


def sections(txt):
    """Плоские секции `[name] … [/name]` верхнего уровня ini → {name: {key: value}}."""
    res = {}
    for m in re.finditer(r'^\[([^\]/]+)\]\s*$(.*?)(?=^\[[^\]/]+\]\s*$|\Z)', txt, re.M | re.S):
        kv = {}
        for k, v in re.findall(r'^\s*([^;=\[\s][^=]*?)\s*=\s*(.*?)\s*$', m.group(2), re.M):
            kv[k.strip().lower()] = v.strip()
        res[m.group(1).strip()] = kv
    return res


# ------------------------------------------------------------------ провинции

def realms_ini():
    """realms.ini → {id: {name, bounds, castle_pt, surface}} для провинций 1..168 (моря 61440+ пропускаются)."""
    txt = read_latin(os.path.join(FULL, 'Maps', 'Europe', 'map', 'realms.ini'))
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


def build_provinces(names):
    ini = realms_ini()
    en = names['provinces']
    provinces = []
    for rid in sorted(ini):
        r = ini[rid]
        provinces.append(dict(id=rid, name=r['name'], display_name=en.get(r['name'], {}).get('en', r['name']),
                              bounds=r['bounds'], castle_pt=r['castle_pt'], surface=r['surface']))
    doc = dict(
        _source='extracted/full/Maps/Europe/map/realms.ini + names_en_ru.json provinces.en (web/prepare_assets.py)',
        _coords='bounds и castle_pt — в сетке 1792×1792 (16 px мира на клетку; мир 28672 px, map.ini sizepels). '
                'Политкарта 1400×1400: px = grid × 1400/1792.',
        grid_size=1792,
        world_size_pels=28672,
        provinces=provinces,
    )
    dump(doc, 'data/provinces.json', indent=1)
    return len(provinces)


# ------------------------------------------------------------------ геральдика

def kingdoms_ini(period):
    txt = read_latin(os.path.join(FULL, 'Maps', 'Europe', 'map', 'kingdoms_%s.ini' % period))
    res = []
    for sid, kv in sections(txt).items():
        if not sid.isdigit():
            continue
        res.append(dict(id=int(sid), name=kv['name'], color1=int(kv['color1']), color2=int(kv['color2']),
                        ornament=int(kv['ornament']), polit_color=int(kv['polit_color'])))
    return sorted(res, key=lambda k: k['id'])


def build_heraldry():
    """heraldry.json + атласы гербов. Герб = shieldbase.rle в рампе color1 + shape<ornament + 1>.rle в рампе color2
    (ornament — с нуля: Германия 12 → 13 орёл, Московия 24 → 25 корона, как в оригинале 1.05)
    + frame.rle (рамка), как в списке выбора державы. Цвет государства на политкарте — polit_color, индекс
    палитры Images/kingdom colors.bmp (256 цветов), а не 16 цветов colorization."""
    import numpy as np
    from PIL import Image
    import koh_rle
    import render_art

    colz = render_art.Colorizer(FULL)
    ramps_mid = [[int(c) for c in colz.ramps[i][128]] for i in range(len(colz.ramps))]
    pal_im = Image.open(os.path.join(FULL, 'Images', 'kingdom colors.bmp'))
    pal = pal_im.getpalette()
    polit_palette = [pal[i * 3:i * 3 + 3] for i in range(256)]

    periods = {p: kingdoms_ini(p) for p in PERIODS}
    combos = []
    index = {}
    for p in PERIODS:
        for k in periods[p]:
            key = (k['color1'], k['color2'], k['ornament'])
            if key not in index:
                index[key] = len(combos)
                combos.append(key)
            k['shield'] = index[key]

    cols = 16
    rows = (len(combos) + cols - 1) // cols
    sh_dir = os.path.join(FULL, 'Images', 'Shields')

    def rle(path, ramp):
        arr, _ = koh_rle.decode_file(path, colz.fn(ramp) if ramp is not None else None)
        return Image.fromarray(np.asarray(arr))

    atlases = {}
    # ячейка — вся рамка; поле и фигура лежат в ней со сдвигом: (9, 5) — разность [left_shield]
    # (7,93) и [left_frame] (-2,88) в enemy_kingdom.in2, (3, 2) — где поле целиком закрывает просвет рамки
    for size, (cw, ch), at in (('big', (67, 83), (9, 5)), ('small', (27, 33), (3, 2))):
        folder = os.path.join(sh_dir, 'Size 0' if size == 'big' else 'Size 1')
        sheet = Image.new('RGBA', (cols * cw, rows * ch), (0, 0, 0, 0))
        frame = rle(os.path.join(folder, 'frame.rle'), None)
        for i, (c1, c2, orn) in enumerate(combos):
            cell = Image.new('RGBA', (cw, ch), (0, 0, 0, 0))
            for path, ramp in ((os.path.join(folder, 'shieldbase.rle'), c1),
                               (os.path.join(folder, 'shape%d.rle' % (orn + 1)), c2)):
                if not os.path.isfile(path):
                    continue
                im = rle(path, ramp)
                cell.alpha_composite(im, at)
            cell.alpha_composite(frame.crop((0, 0, cw, ch)))
            sheet.alpha_composite(cell, ((i % cols) * cw, (i // cols) * ch))
        sheet.save(out('ui/shields_%s.png' % size), optimize=True)
        atlases[size] = dict(file='ui/shields_%s.png' % size, cell=[cw, ch], cols=cols, count=len(combos))

    doc = dict(
        _source='extracted/full/Maps/Europe/map/kingdoms_{800,1000,1200}.ini (color1, color2, ornament, '
                'polit_color); Images/kingdom colors.bmp (палитра 256); Images/colorization/colorization.bmp '
                '(16 рамп, середина — столбец 128 строки i*8+4); гербы — Images/Shields/Size 0|1',
        _note='Герб: поле shieldbase в рампе color1, фигура shape<ornament + 1> в рампе color2 (0-based). '
              'Цвет на политкарте: polit_palette[polit_color].',
        polit_palette=polit_palette,
        colorization_ramps=ramps_mid,
        shield_atlas=atlases,
        periods=periods,
    )
    dump(doc, 'data/heraldry.json')
    return len(combos)


def build_kings():
    """Maps/Europe/kings/<государство>;<эпоха>.txt → {эпоха: {государство: {king, queen, princes, princesses}}}."""
    res = {p: {} for p in PERIODS}
    for path in sorted(glob.glob(os.path.join(FULL, 'Maps', 'Europe', 'kings', '*.txt'))):
        stem = os.path.splitext(os.path.basename(path))[0]
        if ';' not in stem:
            continue
        kingdom, period = stem.rsplit(';', 1)
        fam = dict(king=None, queen=None, princes=[], princesses=[])
        for sec, kv in sections(read_latin(path)).items():
            person = dict(name=kv.get('name', ''))
            skills = []
            for k in sorted(k for k in kv if k.startswith('s_')):
                v = kv[k]
                lvl, _, sk = v.rpartition(',')
                skills.append(dict(slot=k[2:], skill=sk.strip().lower(), level=int(lvl) if lvl else 1))
            if skills:
                person['skills'] = skills
            if 'icon' in kv:
                person['icon'] = int(kv['icon'])
            s = sec.lower()
            if s == 'king':
                fam['king'] = person
            elif s == 'queen':
                fam['queen'] = person
            elif s.startswith('prince_'):
                fam['princes'].append(person)
            elif s.startswith('princess_'):
                fam['princesses'].append(person)
        res.setdefault(period, {})[kingdom.lower()] = fam  # имена файлов в разном регистре (england;1000.txt)
    dump(dict(_source='extracted/full/Maps/Europe/kings/<государство>;<эпоха>.txt (s_1 — навык, s_k — навык '
                      'короля; «2,conqueror» = уровень 2); ключ — имя государства в нижнем регистре',
              periods=res), 'data/kings.json')
    return sum(len(v) for v in res.values())


# ------------------------------------------------------------------ окна, кнопки, шрифты, строки

def node_filter(node, skip):
    node = dict(node)
    node['children'] = [node_filter(c, skip) for c in node['children'] if c['name'].lower() not in skip]
    return node


def build_windows():
    from PIL import Image
    import koh_rle
    import koh_screens
    import render_art

    ctx = render_art.Ctx(FULL, ART_FULL)
    comp = koh_screens.Compositor(ctx)
    scr = os.path.join(FULL, 'Defs', 'Screens')
    refs = set()
    for key, (rel, skip) in WINDOWS.items():
        src = os.path.join(scr, rel)
        shutil.copyfile(src, out('ui/screens/%s.in2' % key))
        text = koh_rle.read_text(src)
        refs.update(re.findall(r'^\s*(?:text|tt_text)\s*=\s*([^;\s][^;]*;[^\s;]+)\s*$', text, re.M))
        tree = koh_rle.parse_tree(text)
        win = [c for c in tree['children'] if c['name'].lower() == 'window'][0]
        win = node_filter(win, set(skip))
        x, y, w, h = koh_screens._rect(win)
        win['keys'] = [(k, v) for k, v in win['keys'] if k != 'wndrectwh'] + [('wndrectwh', '0,0,%d,%d' % (w, h))]
        canvas = Image.new('RGBA', (w, h), (0, 0, 0, 0))
        comp.draw(canvas, win, 0, 0, w, h, 0, dict(drawn=0, hidden=0))
        canvas.save(out('ui/windows/%s.png' % key), optimize=True)

    # HUD целиком, как в Q0 (top_toolbar + main_world + square_minimap)
    canvas = Image.new('RGBA', (1024, 768), (0, 0, 0, 0))
    pw = os.path.join(scr, 'PlayWnd')
    for f in ('top_toolbar.in2', 'main_world.in2', 'square_minimap.in2'):
        # указатель Силы державы рисует HUD сам (Q25, `prepare_hud_assets.py`) — в раму не запекается
        tree = koh_rle.parse_tree(koh_rle.read_text(os.path.join(pw, f)))
        win = [c for c in tree['children'] if c['name'].lower() == 'window'][0]
        comp.draw(canvas, node_filter(win, {'power_pointer'}), 0, 0, 1024, 768, 0, dict(drawn=0, hidden=0))
        refs.update(re.findall(r'^\s*(?:text|tt_text)\s*=\s*([^;\s][^;]*;[^\s;]+)\s*$',
                               koh_rle.read_text(os.path.join(pw, f)), re.M))
    canvas.save(out('ui/hud_frame.png'), optimize=True)
    shutil.copyfile(os.path.join(pw, 'main_world.in2'), out('ui/screens/main_world.in2'))
    shutil.copyfile(os.path.join(pw, 'top_toolbar.in2'), out('ui/screens/top_toolbar.in2'))

    # звезда навыка (royal_family [skill_N] [star_K]): 13×24, кадр 0 — пустая, 1 — золотая
    render_art.load_any(os.path.join(FULL, 'Images', 'Screens', 'PlayWnd', 'royalfamily', 'star.rle')).save(
        out('ui/star.png'), optimize=True)

    for b in BUTTONS:
        p = os.path.join(FULL, 'Images', 'Screens', 'PlayWnd', 'Main menu', b + '.rle')
        render_art.load_any(p).save(out('ui/buttons/%s.png' % b.replace(' ', '_')), optimize=True)
    return refs


def build_fonts():
    import struct
    from PIL import Image
    files = [(k, open(os.path.join(FULL, 'Fonts', f + '.bft'), 'rb').read()) for k, f in FONTS.items()]
    head, body, at = struct.pack('<I', len(files)), b'', 4 + 32 * len(files)
    for k, b in files:
        head += k.encode().ljust(24, b'\0') + struct.pack('<II', at + len(body), len(b))
        body += b
    raw = head + body
    w = 2048
    raw += b'\0' * (-len(raw) % w)
    Image.frombytes('L', (w, len(raw) // w), raw).save(out('fonts/fonts.dat'), 'PNG', optimize=True)


def build_declension():
    """Падежные формы RU 1.05 для подстановок `<KINGDOM:gen>`, `<REALM:prep>` в строках:
    Texts/map/eu_realms.tsv (+ `;2` — дополнения патча) — области и государства (base ish acc gen prep
    inst dat). Ключи — в нижнем регистре. Титулы (kingdoms.tsv) пока не нужны: в части строк там лишний
    столбец (у Kingdom 8 форм на 7 заголовков), разбирать — когда понадобятся (Q4)."""
    def tsv(name):
        path = os.path.join(FULL, 'Texts', 'map', name)
        rows = [l.split('\t') for l in open(path, 'rb').read().decode('utf-16').replace('\r', '').split('\n')
                if l.strip()]
        head = [h.strip() for h in rows[0]][1:]
        table = {}
        for r in rows[1:]:
            key = r[0].strip().lower()
            if not key or key == 'default':
                continue
            table[key] = {h: v.strip() for h, v in zip(head, r[1:]) if v.strip()}
        return table
    realms = tsv('eu_realms.tsv')
    realms.update(tsv('eu_realms;2.tsv'))
    dump({'_source': 'Texts/map/eu_realms.tsv, eu_realms;2.tsv (RU 1.05)', 'realms': realms},
         'data/declension.json')
    return len(realms)


def build_texts(refs):
    import defs_to_json as D
    D.LEGACY_ENCODING = 'cp1251'
    ru = D.Texts(os.path.join(FULL, 'Texts'))
    en = None
    if os.path.isdir(os.path.join(DEMO, 'Texts')):
        D.LEGACY_ENCODING = 'cp1252'
        en = D.Texts(os.path.join(DEMO, 'Texts'))
    strings = {}

    def put(table, key):
        r = ru.get(table, key)
        if r is None:
            return
        e = en.get(table, key) if en else None
        strings['%s;%s' % (table.lower(), key.lower())] = dict(ru=r, en=e) if e is not None else dict(ru=r)

    for t in TEXT_TABLES:
        for k in (ru.tables.get(t) or {}):
            put(t, k)
    for ref in refs:
        t, k = ref.split(';', 1)
        put(t.strip(), k.strip())
    dump(dict(_source='extracted/full/Texts (RU, cp1251/UTF-16) + extracted/demo/Texts (EN); ключ — «таблица;ключ»',
              strings=dict(sorted(strings.items()))), 'data/ui_texts.json', indent=0)
    return len(strings)


# ------------------------------------------------------------------ стратегическая карта (Q3b)
#
# Мир 28 672 px показан «сверху под углом»: экранный px по X = мировой px, по Y = мировой × 9/16
# (клетка 16 px мира = 16×9 px экрана, маски переходов Images/Terrain/mask/world — 16×9, текстуры 320×180).
# Сетки мира кладутся БАЙТ В БАЙТ (форматы — docs/ENGINE.md «Стратегическая карта», декодеры — src/data/worldmap.rs);
# из terrain.dt (13,6 МБ) берётся только карта освещения — в том же блочном формате, 1 байт на вершину.

WORLD_DT = ('textures.dt', 'realms.dt', 'wtrees.dt', 'wroads.dt', 'wshores.dt', 'wrivers.dt')
# Деревья: младшие 3 бита клетки wtrees.dt → набор (по географии: 1 — Европа, 2 — север, 4 — крайний север, 5 — Африка).
TREE_TYPES = {1: 'decid', 2: 'pine', 3: 'decidpine', 4: 'snowpine', 5: 'palms'}
# Наборы замков `religion`: 1 и 4 — католики и язычники (1), 3 и 5 — православные (0), 2 — мусульмане (2).
CASTLE_SETS = (1, 2, 3, 4, 5)
# Зоны на карте (zones.ini id → файл .house); у мусульманских провинций — arab/ (если есть такой же файл).
ZONE_HOUSES = {
    'village_zone': 'village_1', 'village_zone_2': 'village_2', 'village_zone_3': 'village_3',
    'village_zone_4': 'village_4', 'village_zone_5': 'village_5', 'village_zone_6': 'village_6',
    'village_zone_7': 'village_7', 'village_zone_8': 'village_8', 'village_zone_9': 'village_9',
    'farm_zone': 'farm_1', 'farm_zone_2': 'farm_2', 'farm_zone_3': 'farm_3',
    'monastery_zone': 'monastery_1', 'harbor_zone': 'harbor_1',
    'forest_zone': 'forest_1', 'forest_zone_2': 'forest_2', 'forest_zone_3': 'forest_3', 'forest_zone_4': 'forest_4',
    'quarry_zone': 'quarry_1', 'foundry_zone': 'foundry_1', 'foundry_zone_2': 'foundry_2',
}
STRAT_OUTPUTS = ['maps/world/%s' % f for f in WORLD_DT] + ['maps/world/light.dt', 'strat/objects.png',
                                                           'strat/towns.png', 'strat/zones.png',
                                                           'strat/army.png', 'strat/army_w.png',
                                                           'strat/flags.png', 'strat/flags_w.png',
                                                           'strat/clouds.png', 'strat/colorization.png',
                                                           'data/strat.json']
OUTPUTS += STRAT_OUTPUTS

_FILES = None


def real_path(rel):
    """Путь из дефов (Windows, без учёта регистра, `images/…` или `./x.rle` уже разрешён) → настоящий файл."""
    global _FILES
    if _FILES is None:
        _FILES = {}
        for dp, _, fs in os.walk(FULL):
            for f in fs:
                p = os.path.join(dp, f)
                _FILES[os.path.relpath(p, FULL).replace('\\', '/').lower()] = p
    rel = os.path.normpath(rel.replace('\\', '/')).replace('\\', '/')
    if os.path.isabs(rel):
        rel = os.path.relpath(rel, FULL)
    return _FILES.get(rel.lower())


def img_layers(img_path):
    """.img → слои [(rle/bmp путь, origin, offset, layer, cols, rows, colorization)] в порядке рисования."""
    import koh_rle
    tree = koh_rle.parse_tree(koh_rle.read_text(img_path))
    base = os.path.dirname(img_path)
    res = []

    def walk(node, order):
        img = koh_rle.node_get(node, 'image')
        if img and koh_rle.node_get(node, 'class', '').lower() != 'ccompimagedef':
            img = img.strip()
            if img.startswith('./') or img.startswith('.\\'):
                p = real_path(os.path.join(os.path.relpath(base, FULL), img[2:]))
            else:
                p = real_path(img)
            if p:
                o = koh_rle.ints(koh_rle.node_get(node, 'origin'), 2) or [0, 0]
                off = koh_rle.ints(koh_rle.node_get(node, 'offset'), 2) or [0, 0]
                lay = (koh_rle.ints(koh_rle.node_get(node, 'layer')) or [0])[0]
                cols = (koh_rle.ints(koh_rle.node_get(node, 'cols')) or [1])[0]
                rows = (koh_rle.ints(koh_rle.node_get(node, 'rows')) or [1])[0]
                name = (koh_rle.node_get(node, 'id') or os.path.basename(p)).lower()
                res.append(dict(path=p, origin=o, offset=off, layer=lay, cols=cols, rows=rows, order=order,
                                back='back' in name or 'background' in name,
                                colz=koh_rle.node_get(node, 'colorization')))
        for i, c in enumerate(node['children']):
            walk(c, order * 100 + i)
    walk(tree, 0)
    # порядок: слой, «задники» раньше, затем порядок в файле
    res.sort(key=lambda l: (l['layer'], not l['back'], l['order']))
    return res


def load_frame(path, cols=1, rows=1, col=0, row=0):
    import render_art
    im = render_art.load_any(path)
    if path.lower().endswith('.bmp'):
        im = render_art.colorkey(im)
    fw, fh = im.width // cols, im.height // rows
    return im.crop((col * fw, row * fh, (col + 1) * fw, (row + 1) * fh))


def flatten(layers, trim=True):
    """Слои .img (кадр 0) → одна RGBA-картинка и точка привязки (origin) в ней: слой рисуется в pos + offset − origin."""
    from PIL import Image
    ims = []
    for l in layers:
        im = load_frame(l['path'], l['cols'], l['rows'])
        x0 = l['offset'][0] - l['origin'][0]
        y0 = l['offset'][1] - l['origin'][1]
        ims.append((im, x0, y0))
    if not ims:
        return None, (0, 0)
    minx = min(x for _, x, _ in ims)
    miny = min(y for _, _, y in ims)
    maxx = max(x + im.width for im, x, _ in ims)
    maxy = max(y + im.height for im, _, y in ims)
    canvas = Image.new('RGBA', (maxx - minx, maxy - miny), (0, 0, 0, 0))
    for im, x, y in ims:
        canvas.alpha_composite(im, (x - minx, y - miny))
    ox, oy = -minx, -miny
    if trim:
        bb = canvas.getbbox()
        if bb:
            canvas = canvas.crop(bb)
            ox, oy = ox - bb[0], oy - bb[1]
    return canvas, (ox, oy)


def pack(items, width, align=8, gap=8):
    """Полочная упаковка: items = [(key, PIL)] → (атлас, {key: [x, y, w, h]}). Координаты кратны align (LOD до 1/8)."""
    from PIL import Image
    order = sorted(items, key=lambda kv: -kv[1].height)
    up = lambda v: (v + align - 1) // align * align
    x = y = shelf = 0
    pos = {}
    for key, im in order:
        w, h = up(im.width + gap), up(im.height + gap)
        if x + w > width:
            x, y, shelf = 0, y + shelf, 0
        pos[key] = [x, y, im.width, im.height]
        x += w
        shelf = max(shelf, h)
    height = up(y + shelf)
    atlas = Image.new('RGBA', (width, height), (0, 0, 0, 0))
    for key, im in items:
        p = pos[key]
        atlas.paste(im, (p[0], p[1]))
    return atlas, pos


def light_dt():
    """terrain.dt (56×56 блоков 33×33 вершин × 4 байта) → light.dt того же блочного формата, 1 байт на вершину.
    Освещённость вершины — u16 = (b1 & 31) << 8 | b0 (7680 — ровная земля, холмы 6000…8100); в файл — u16 / 32
    (240 — норма). Старшие биты b1 и байты b2 (высота), b3 (флаги) ремейку пока не нужны."""
    import numpy as np
    t = np.fromfile(os.path.join(FULL, 'Maps', 'Europe', 'map', 'terrain.dt'), np.uint8).reshape(-1, 4)
    v = ((t[:, 1].astype(np.uint32) & 31) << 8) | t[:, 0]
    np.clip((v + 16) // 32, 0, 255).astype(np.uint8).tofile(out('maps/world/light.dt'))


def ground_defs():
    """id объекта/пятна мира (Defs/Ground/**) → путь .img."""
    import koh_rle
    res = {}
    for dp, _, fs in os.walk(os.path.join(FULL, 'Defs', 'Ground')):
        for f in fs:
            if not f.lower().endswith(('.in2', '.def')):
                continue
            tree = koh_rle.parse_tree(koh_rle.read_text(os.path.join(dp, f)))
            for obj in tree['children']:
                if obj['name'].lower() != 'object':
                    continue
                oid, img = koh_rle.node_get(obj, 'id'), koh_rle.node_get(obj, 'image')
                if not oid or not img:
                    continue
                world = (koh_rle.node_get(obj, 'maps') or '').strip().lower().startswith('w')
                key = oid.lower()
                if key not in res or world:
                    p = real_path(img)
                    if p:
                        res[key] = p
    return res


def ini_objects(name):
    """grobj.ini/grpat.ini/zones.ini/miscobj.ini → [{id, pos, realm, level}] (вложенные ext_* пропускаются)."""
    txt = read_latin(os.path.join(FULL, 'Maps', 'Europe', 'map', name))
    res = []
    # секция [N] на краю строки (в grobj/grpat без закрывающего [/N]); вложенные [k] … [/k] (ext_*) вырезаются
    for m in re.finditer(r'^\[(\d+)\]\s*\n(.*?)(?=^\[\d+\]\s*$|\Z)', txt, re.M | re.S):
        body = re.sub(r'^\s+\[(\d+)\].*?^\s+\[/\1\]', '', m.group(2), flags=re.M | re.S)
        kv = dict(re.findall(r'^\s*(\w+)\s*=\s*(.*?)\s*$', body, re.M))
        if 'id' not in kv or 'pos' not in kv:
            continue
        x, y = [int(v) for v in kv['pos'].split(',')[:2]]
        res.append(dict(id=kv['id'].lower(), x=x, y=y, realm=int(kv.get('realm', 0) or 0),
                        level=int(kv.get('level', 0) or 0)))
    return res


def house_levels(path, sub='sublevel0'):
    """.house → (уровни [img], pad img): level0..N, sublevel0 — целое здание, sublevel1 — разорённое (d/)."""
    import koh_rle
    tree = koh_rle.parse_tree(koh_rle.read_text(path))
    obj = tree['children'][0] if tree['children'] else tree
    levels = []
    pad = koh_rle.node_get(obj, 'pad_image')
    for c in obj['children']:
        if re.fullmatch(r'level\d+', c['name'].lower()):
            subs = [s for s in c['children'] if s['name'].lower() == sub]
            if subs:
                levels.append(koh_rle.node_get(subs[0], 'image'))
                pad = pad or koh_rle.node_get(subs[0], 'pad_image')
    return levels, pad


def colorizable_sheet(paths_cols, frame_cols=None):
    """Спрайты с перекраской (палитра B,G,R,W): RGBA без перекраски + карта W (R=G=B=W) той же раскладки."""
    import numpy as np
    from PIL import Image
    import koh_rle
    rgb, wmap = [], []
    for p in paths_cols:
        d = open(p, 'rb').read()
        arr, hdr = koh_rle.decode(d)
        # карта W: тот же декодер, палитра → (W, W, W)
        def wfn(pal, weight):
            return np.repeat(weight.reshape(-1, 1), 3, 1).astype(np.uint8)
        warr, _ = koh_rle.decode(d, wfn)
        warr = warr.copy()
        warr[..., 3] = arr[..., 3]
        rgb.append(Image.fromarray(arr))
        wmap.append(Image.fromarray(warr))
    return rgb, wmap


def build_strat():
    import numpy as np
    from PIL import Image
    import koh_rle
    import render_art

    mapdir = os.path.join(FULL, 'Maps', 'Europe', 'map')
    for f in WORLD_DT:
        shutil.copyfile(os.path.join(mapdir, f), out('maps/world/' + f))
    light_dt()

    # --- текстуры земли (Defs/Terrain/World/*.in2: idx → картинка); вода — первый кадр анимации
    terrain = {}
    for f in sorted(glob.glob(os.path.join(FULL, 'Defs', 'Terrain', 'World', '*.in2'))):
        txt = koh_rle.read_text(f)
        mi = re.search(r'^\s*idx\s*=\s*(\d+)', txt, re.M)
        mg = re.search(r'^\s*image\s*=\s*(\S.*?\.bmp)', txt, re.M)
        if not mi or not mg:
            continue
        idx = int(mi.group(1))
        p = real_path(mg.group(1))
        if not p or idx in (91, 99):  # небо и анимация рек — служебные
            continue
        im = Image.open(p).convert('RGB')
        # вода (87 — глубокая, 90 — мелкая): 30 кадров анимации столбиком — кладём все
        frames = re.search(r'^\s*frames\s*=\s*(\d+)', txt, re.M)
        n = int(frames.group(1)) if frames else 1
        rel = 'strat/terrain/t%d.png' % idx
        im.save(out(rel), optimize=True)
        terrain[idx] = dict(file=rel, size=[im.width, im.height // n], frames=n, name=os.path.basename(p))

    # --- атлас объектов для компоновщика (CPU): деревья, горы, пятна, озёра, дороги, реки, берега
    gdefs = ground_defs()
    grobj = ini_objects('grobj.ini')
    grpat = ini_objects('grpat.ini')
    items, sprites = [], {}

    def add(key, im, origin, extra=None):
        items.append((key, im))
        sprites[key] = dict(origin=list(origin), **(extra or {}))

    for t, name in TREE_TYPES.items():
        for k in range(5):
            img = os.path.join(FULL, 'Images', 'Trees', 'world', '%s%s.img' % (name, '' if k == 0 else k))
            ly = img_layers(img)[0]
            im = render_art.load_any(ly['path'])
            add('tree_%d_%d' % (t, k), im, ly['origin'], dict(cols=ly['cols'], rows=ly['rows']))
    used = sorted({o['id'] for o in grobj + grpat})
    missing = []
    for oid in used:
        if oid not in gdefs:
            missing.append(oid)
            continue
        im, origin = flatten(img_layers(gdefs[oid]))
        if im is not None:
            add('obj_' + oid, im, origin)
    tiles = {}
    for v in range(1, 34):
        tiles['road_%d' % v] = os.path.join('roads', '%02d.rle' % v)
    for v in range(1, 25):
        tiles['shore_%d' % v] = os.path.join('shores', 'shore%02d.rle' % v)
    river_sets = (('thin', 16), ('medium', 12), ('forks', 12), ('forks2', 12))
    v = 1
    for folder, n in river_sets:
        for k in range(1, n + 1):
            tiles['river_%d' % v] = os.path.join('rivers', folder, 'river%02d.rle' % k)
            v += 1
    for key, rel in tiles.items():
        p = real_path(os.path.join('Images', 'Terrain', 'world', rel))
        if p:
            add(key, render_art.load_any(p), (0, 0))
    atlas, pos = pack(items, 2048)
    atlas.save(out('strat/objects.png'), optimize=True)
    for k, p in pos.items():
        sprites[k]['rect'] = p

    # объекты и пятна на карте: [номер спрайта, x, y, 1 — пятно (grpat: лежит на земле, под деревьями)]
    names = sorted(k for k in sprites if k.startswith('obj_'))
    nidx = {n: i for i, n in enumerate(names)}
    placed = [[nidx['obj_' + o['id']], o['x'], o['y'], int(o in grpat)] for o in grobj + grpat
              if 'obj_' + o['id'] in nidx]

    # --- города (GPU): 3 культуры × 12 уровней (подложка + замок + задний план), подписи и флаги из .house
    town_items, towns = [], {}
    for c in CASTLE_SETS:
        house = os.path.join(FULL, 'Defs', 'Structures', 'Castle', 'wcastle%d.house' % c)
        tree = koh_rle.parse_tree(koh_rle.read_text(house))
        obj = tree['children'][0]
        for lv in range(12):
            node = [n for n in obj['children'] if n['name'].lower() == 'level%d' % lv][0]
            sub = [s for s in node['children'] if s['name'].lower() == 'sublevel0'][0]
            p = real_path(koh_rle.node_get(sub, 'image'))
            im, origin = flatten(img_layers(p))
            flags = []
            for fl in [n for n in node['children'] if n['name'].lower() == 'flags']:
                for k, val in fl['keys']:
                    vals = koh_rle.ints(val)
                    if vals and len(vals) >= 3:
                        flags.append(vals[:3])
            title = koh_rle.ints(koh_rle.node_get(node, 'title_offs'), 2) or [0, -120]
            key = 'castle_%d_%d' % (c, lv)
            town_items.append((key, im))
            towns[key] = dict(origin=list(origin), flags=flags, title=title)
    atlas, pos = pack(town_items, 4096)
    atlas.save(out('strat/towns.png'), optimize=True)
    for k, p in pos.items():
        towns[k]['rect'] = p

    # --- зоны (GPU): подложка + постройки уровня (1–3 у ферм, монастырей, гаваней…); arab/ — для мусульман
    zone_items, zones = [], {}
    for culture in ('euro', 'arab', 'pagan'):
        for zid, house in ZONE_HOUSES.items():
            sub, name = culture, house
            if culture == 'arab' and zid == 'monastery_zone':
                name = 'mosque_1'
            if culture == 'pagan':
                if zid != 'monastery_zone':
                    continue
                sub, name = 'others', 'stonehenge_1'
            hp = os.path.join(FULL, 'Defs', 'Structures', 'Zones', sub, name + '.house')
            if not os.path.isfile(hp):
                continue
            tree = koh_rle.parse_tree(koh_rle.read_text(hp))
            title = koh_rle.ints(koh_rle.node_get(tree['children'][0], 'title_offs'), 2) or [0, -50]
            for state, sublevel in (('', 'sublevel0'), ('d', 'sublevel1')):
                levels, pad = house_levels(hp, sublevel)
                for lv, img in enumerate(levels):
                    p = real_path(img) if img else None
                    if not p:
                        continue
                    layers = img_layers(p)
                    padp = real_path(pad) if pad else None
                    if padp:
                        for l in img_layers(padp):
                            l['layer'] = -10
                            layers.append(l)
                        layers.sort(key=lambda l: (l['layer'], not l['back'], l['order']))
                    im, origin = flatten(layers)
                    if im is None:
                        continue
                    key = '%s_%s_%s%d' % (culture, zid, state, lv)
                    zone_items.append((key, im))
                    zones[key] = dict(origin=list(origin), title=title)
    atlas, pos = pack(zone_items, 4096)
    atlas.save(out('strat/zones.png'), optimize=True)
    for k, p in pos.items():
        zones[k]['rect'] = p
    zlist = [[o['id'], o['x'], o['y'], o['realm']] for o in ini_objects('zones.ini') if o['id'] in ZONE_HOUSES]

    # --- армия (16 направлений: берём чётные — 8) и флаги: RGBA без перекраски + карта W
    army_dir = os.path.join(FULL, 'Images', 'Units', 'Army')
    sheets = {}
    rgb, wm = colorizable_sheet([os.path.join(army_dir, 'army_walk.rle'), os.path.join(army_dir, 'army_idle.rle')])
    fw, fh = 1168 // 16, 73
    walk_rows, idle_rows = 1022 // fh, 511 // fh

    def eight(im, rows):
        res = Image.new('RGBA', (8 * fw, rows * fh), (0, 0, 0, 0))
        for d in range(8):
            res.paste(im.crop((2 * d * fw, 0, (2 * d + 1) * fw, rows * fh)), (d * fw, 0))
        return res
    army = Image.new('RGBA', (8 * fw, (walk_rows + idle_rows) * fh), (0, 0, 0, 0))
    army_w = army.copy()
    army.paste(eight(rgb[0], walk_rows), (0, 0))
    army.paste(eight(rgb[1], idle_rows), (0, walk_rows * fh))
    army_w.paste(eight(wm[0], walk_rows), (0, 0))
    army_w.paste(eight(wm[1], idle_rows), (0, walk_rows * fh))
    army.save(out('strat/army.png'), optimize=True)
    army_w.save(out('strat/army_w.png'), optimize=True)
    walk_img = koh_rle.parse_tree(koh_rle.read_text(os.path.join(army_dir, 'army_walk.img')))
    army_origin = koh_rle.ints(koh_rle.node_get(walk_img['children'][0], 'origin'), 2)

    # флаги: строка 0 — знамёна армий (Flags/World closesquadmain + closesquadshape1..N, 18×54 × 15 кадров),
    # строка 1 — флаги замков (Flags/Castle/World flagmain + flagstamp1..N, 34×29 × 15 кадров)
    fdir = os.path.join(FULL, 'Images', 'Flags')
    army_flags = [os.path.join(fdir, 'World', 'closesquadmain.rle')] + sorted(
        glob.glob(os.path.join(fdir, 'World', 'closesquadshape*.rle')),
        key=lambda s: int(re.search(r'(\d+)\.rle$', s).group(1)))
    castle_flags = [os.path.join(fdir, 'Castle', 'World', 'flagmain.rle')] + sorted(
        glob.glob(os.path.join(fdir, 'Castle', 'World', 'flagstamp*.rle')),
        key=lambda s: int(re.search(r'(\d+)\.rle$', s).group(1)))
    ar, aw = colorizable_sheet(army_flags)
    cr, cw = colorizable_sheet(castle_flags)
    fl_w = max(len(ar) * ar[0].width, len(cr) * cr[0].width)
    fl_h = ar[0].height + cr[0].height
    flags_rgb = Image.new('RGBA', (fl_w, fl_h), (0, 0, 0, 0))
    flags_w = flags_rgb.copy()
    for i, (a, b) in enumerate(zip(ar, aw)):
        flags_rgb.paste(a, (i * a.width, 0))
        flags_w.paste(b, (i * b.width, 0))
    for i, (a, b) in enumerate(zip(cr, cw)):
        flags_rgb.paste(a, (i * a.width, ar[0].height))
        flags_w.paste(b, (i * b.width, ar[0].height))
    flags_rgb.save(out('strat/flags.png'), optimize=True)
    flags_w.save(out('strat/flags_w.png'), optimize=True)

    # рампы перекраски: 16 × 256 (Images/colorization/colorization.bmp, строка i*8+4 — как в гербах)
    colz = render_art.Colorizer(FULL)
    Image.fromarray(colz.ramps.astype(np.uint8)).save(out('strat/colorization.png'), optimize=True)

    # облака: облако и его тень (Images/Air/sky1, cl2 + *.sh.rle), в одном атласе по горизонтали
    cl_items, clouds = [], {}
    for name in ('cloud1', 'cloud2'):
        layers = img_layers(os.path.join(FULL, 'Images', 'Air', name + '.img'))
        for l in layers:
            im = load_frame(l['path'])
            kind = 'shadow' if '.sh.' in os.path.basename(l['path']) else 'cloud'
            key = '%s_%s' % (name, kind)
            cl_items.append((key, im))
            clouds[key] = dict(origin=l['origin'], offset=l['offset'])
    atlas, pos = pack(cl_items, 1024)
    atlas.save(out('strat/clouds.png'), optimize=True)
    for k, p in pos.items():
        clouds[k]['rect'] = p

    banners = [[o['x'], o['y'], o['realm']] for o in ini_objects('miscobj.ini') if o['id'] == 'border_banner']
    # стартовое развитие по эпохам (devlevels.ini, вариант .1): доли уровней замков и зон, %
    dev = {}
    for name, kv in sections(read_latin(os.path.join(mapdir, 'devlevels.ini'))).items():
        era, _, var = name.partition('.')
        if var == '1':
            dev[era] = {k: [int(x) for x in v.split(',')] if ',' in v else int(v) for k, v in kv.items()}
    doc = dict(
        _source='extracted/full: Defs/Terrain/World (текстуры по idx), Images/Trees/world, Defs/Ground/** + '
                'Maps/Europe/map/grobj.ini, grpat.ini (горы, пятна, озёра), Images/Terrain/world/{roads,shores,'
                'rivers} (тайлы), Defs/Structures/Castle/wcastle{1,2,3}.house (12 уровней города), '
                'Defs/Structures/Zones/{euro,arab}/*.house + zones.ini, Images/Units/Army, Images/Flags, Images/Air',
        _coords='мировые px (0…28672); экран: x = мир.x, y = мир.y × 9/16; origin — точка привязки в картинке; '
                'rect — [x, y, w, h] в атласе',
        world=dict(size=28672, cell=16, blocks=56, block_cells=32, squash=[9, 16]),
        terrain=terrain,
        tree_types={str(k): v for k, v in TREE_TYPES.items()},
        objects_atlas='strat/objects.png',
        sprites=sprites,
        object_names=names,
        objects=placed,
        missing_objects=missing,
        towns_atlas='strat/towns.png',
        towns=towns,
        zones_atlas='strat/zones.png',
        zones=zones,
        zone_list=zlist,
        army=dict(file='strat/army.png', w='strat/army_w.png', frame=[fw, fh], dirs=8, walk_rows=walk_rows,
                  idle_rows=idle_rows, origin=army_origin),
        flags=dict(file='strat/flags.png', w='strat/flags_w.png',
                   army=dict(y=0, frame=[ar[0].width, ar[0].height // 15], frames=15, count=len(ar),
                             origin=[9, 61]),
                   castle=dict(y=ar[0].height, frame=[cr[0].width, cr[0].height // 15], frames=15, count=len(cr),
                               origin=[30, 26])),
        clouds_atlas='strat/clouds.png',
        clouds=clouds,
        border_banners=banners,
        devlevels=dev,
    )
    dump(doc, 'data/strat.json')
    return len(terrain), len(sprites), len(placed), len(towns), len(zones), len(zlist), missing


def main():
    if '--strat' in sys.argv:  # только стратегическая карта (быстрее)
        print(build_strat())
        return
    if '--check' in sys.argv:
        missing = [r for r in OUTPUTS if not os.path.isfile(os.path.join(OUT, r))]
        if missing:
            print('нет ассетов: %s — запустите venv/bin/python web/prepare_assets.py' % ', '.join(missing))
            sys.exit(1)
        print('ассеты на месте')
        return
    if not os.path.isdir(FULL):
        sys.exit('нет extracted/full/ — сначала распакуйте полную игру (Q2, reports/full-vs-demo.md)')
    from PIL import Image
    pm = os.path.join(FULL, 'Maps', 'Europe', 'politmap')
    shutil.copyfile(os.path.join(pm, 'realms.bmp'), out('maps/realms.bmp'))
    base_png = os.path.join(ART_FULL, 'maps', 'europe_politmap_base.png')
    if os.path.isfile(base_png):
        shutil.copyfile(base_png, out('maps/politmap_base.png'))
    else:
        Image.open(os.path.join(pm, 'base.bmp')).convert('RGB').save(out('maps/politmap_base.png'), optimize=True)
    Image.open(os.path.join(FULL, 'Maps', 'Europe', 'minimap', 'mini.bmp')).convert('RGB').save(
        out('maps/minimap_mini.png'), optimize=True)
    for f in ('kingdoms_provinces.json', 'names_en_ru.json', 'buildings.json') + SIM_TABLES:
        shutil.copyfile(os.path.join(JSON_FULL, f), out('data/' + f))
    names = json.load(open(os.path.join(JSON_FULL, 'names_en_ru.json'), encoding='utf-8'))
    n = build_provinces(names)
    shields = build_heraldry()
    kings = build_kings()
    refs = build_windows()
    build_fonts()
    texts = build_texts(refs)
    print('склонение: форм названий %d' % build_declension())
    st = build_strat()
    print('стратегическая карта: текстур %d, спрайтов %d, объектов %d, городов %d, зон %d (на карте %d); '
          'без картинки: %s' % st)
    total = 0
    for r in OUTPUTS:
        size = os.path.getsize(os.path.join(OUT, r))
        total += size
    print('ассетов: %d файлов, %.1f МБ' % (len(OUTPUTS), total / 1e6))
    print('провинций: %d, гербов: %d, семей: %d, строк UI: %d, окон: %d' % (n, shields, kings, texts, len(WINDOWS)))


if __name__ == '__main__':
    main()
