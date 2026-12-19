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
  ui/shields_big.png        атлас гербов 57×80 (Images/Shields/Size 0), ячейка на уникальную тройку цветов/фигуры
  ui/shields_small.png      то же 17×24 (Size 1) — для щитов у замков на карте
  fonts/*.bft               растровые шрифты RU 1.05 байт в байт, под логическими именами из Fonts/fonts.in2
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
    'royal_family': ('PlayWnd/Royal_family.in2', ()),          # F5 «Правящая династия»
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
# Логическое имя (Fonts/fonts.in2) → файл .bft; заголовочный каллиграфический, основной, мелкий.
FONTS = {
    'old_eng_14': 'Old English Text MT 14a.bft',   # заголовки окон (kingdom_info [title], knights_kingdom)
    'old_eng_18': 'Old English Text MT 18a.bft',   # крупный заголовок панели
    'mon_cor_14': 'Monotype Corsiva 14ai.bft',     # proposal/msg_body — текст на пергаменте
    'mon_cor_18': 'Monotype Corsiva 18ai.bft',     # имя провинции на пергаменте
    'tooltips': 'Arial 10ab.bft',                  # подсказки, подписи HUD (toolbar)
    'arial_10': 'Arial 10a.bft',                   # мелкий текст, tut_desc
    'polit_realm': 'Arial 6.bft',                  # подписи государств на политкарте
    'polit_highlight': 'Arial 6b.bft',             # подпись под курсором / выбранная
}
# Таблицы строк, которые нужны целиком (помимо ссылок из окон).
TEXT_TABLES = ('main_game_toolbar', 'politicallegend', 'relig', 'titles', 'zone_village', 'royalfamilywnd',
               'onlinehelpwnd', 'top_toolbar', 'buildingsui', 'rankingdlg', 'kingdominfodlg', 'menu_dlg',
               'advantages_dlg', 'castle_world_view', 'start_europe')

# таблицы 1.05 для экономического ядра (src/sim, Q5) — копии байт в байт
SIM_TABLES = ('constants.json', 'goods.json', 'advantages.json', 'happiness_rebels.json', 'religion.json',
              'skills.json', 'units.json')

OUTPUTS = ['maps/politmap_base.png', 'maps/realms.bmp', 'maps/minimap_mini.png', 'ui/hud_frame.png',
           'ui/shields_big.png', 'ui/shields_small.png',
           'data/provinces.json', 'data/kingdoms_provinces.json', 'data/names_en_ru.json', 'data/buildings.json',
           'data/heraldry.json', 'data/kings.json', 'data/ui_texts.json'] + \
          ['ui/windows/%s.png' % k for k in WINDOWS] + ['ui/screens/%s.in2' % k for k in WINDOWS] + \
          ['ui/buttons/%s.png' % b.replace(' ', '_') for b in BUTTONS] + ['fonts/%s.bft' % k for k in FONTS]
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
    """heraldry.json + атласы гербов. Герб = shieldbase.rle в рампе color1 + shape<ornament>.rle в рампе color2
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
    for size, (cw, ch) in (('big', (57, 80)), ('small', (17, 24))):
        folder = os.path.join(sh_dir, 'Size 0' if size == 'big' else 'Size 1')
        sheet = Image.new('RGBA', (cols * cw, rows * ch), (0, 0, 0, 0))
        frame = rle(os.path.join(folder, 'frame.rle'), None)
        for i, (c1, c2, orn) in enumerate(combos):
            cell = Image.new('RGBA', (cw, ch), (0, 0, 0, 0))
            for path, ramp in ((os.path.join(folder, 'shieldbase.rle'), c1),
                               (os.path.join(folder, 'shape%d.rle' % orn), c2)):
                if not os.path.isfile(path):  # ornament = 0 (Смоленск, 1200): чистое поле без фигуры
                    continue
                im = rle(path, ramp)
                cell.alpha_composite(im.crop((0, 0, cw, ch)))
            cell.alpha_composite(frame.crop((0, 0, cw, ch)))
            sheet.alpha_composite(cell, ((i % cols) * cw, (i // cols) * ch))
        sheet.save(out('ui/shields_%s.png' % size), optimize=True)
        atlases[size] = dict(file='ui/shields_%s.png' % size, cell=[cw, ch], cols=cols, count=len(combos))

    doc = dict(
        _source='extracted/full/Maps/Europe/map/kingdoms_{800,1000,1200}.ini (color1, color2, ornament, '
                'polit_color); Images/kingdom colors.bmp (палитра 256); Images/colorization/colorization.bmp '
                '(16 рамп, середина — столбец 128 строки i*8+4); гербы — Images/Shields/Size 0|1',
        _note='Герб: поле shieldbase в рампе color1, фигура shape<ornament> в рампе color2 (0-based). '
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
        im, _ = comp.render_file(os.path.join(pw, f), full_screen=True)
        if im is not None:
            canvas.alpha_composite(im)
        refs.update(re.findall(r'^\s*(?:text|tt_text)\s*=\s*([^;\s][^;]*;[^\s;]+)\s*$',
                               koh_rle.read_text(os.path.join(pw, f)), re.M))
    canvas.save(out('ui/hud_frame.png'), optimize=True)
    shutil.copyfile(os.path.join(pw, 'main_world.in2'), out('ui/screens/main_world.in2'))
    shutil.copyfile(os.path.join(pw, 'top_toolbar.in2'), out('ui/screens/top_toolbar.in2'))

    for b in BUTTONS:
        p = os.path.join(FULL, 'Images', 'Screens', 'PlayWnd', 'Main menu', b + '.rle')
        render_art.load_any(p).save(out('ui/buttons/%s.png' % b.replace(' ', '_')), optimize=True)
    return refs


def build_fonts():
    for key, fname in FONTS.items():
        shutil.copyfile(os.path.join(FULL, 'Fonts', fname), out('fonts/%s.bft' % key))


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


def main():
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
    total = 0
    for r in OUTPUTS:
        size = os.path.getsize(os.path.join(OUT, r))
        total += size
    print('ассетов: %d файлов, %.1f МБ' % (len(OUTPUTS), total / 1e6))
    print('провинций: %d, гербов: %d, семей: %d, строк UI: %d, окон: %d' % (n, shields, kings, texts, len(WINDOWS)))


if __name__ == '__main__':
    main()
