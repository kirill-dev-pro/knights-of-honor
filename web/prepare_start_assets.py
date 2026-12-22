#!/usr/bin/env python3
"""Ассеты старта кампании (Q4) в web/assets/ — отдельно от prepare_assets.py (Q3/Q3b), тот же принцип:
источник — extracted/full/ (ванильные паки RUS 1.05) и art/full/ (PNG-зеркало tools/render_art.py), результат
коммитится, чтобы чистый клон запускался без extracted/ и art/.

  ui/front/main_back.png     фон главного меню (Images/Screens/back.bmp: замок и водопад)
  ui/front/alone_back.png    фон меню «Один игрок» (alone-back.bmp: рыцарь на коне)
  ui/front/prefs.in2         окно «Настройки» (CPrefsWnd) — байт в байт
  ui/front/prefs_*.png       фон окна, радио-кнопка, полоса и стрелки ползунка, закрыть
  ui/start/start_europe.in2  экран выбора эпохи и державы (CEuroMapWnd) — байт в байт
  ui/start/*.png             фон экрана и кнопки: эпохи (3×2 кадра), карта/список (3×2), радио (1×2),
                             «Начать игру»/«Назад» (2×1), стрелки и ползунок описания
  strat/pop_icons.png        фигурки населения над городом на карте: 0 — спокойный, 1 — с вилами (недовольный),
                             2 — контур пустого места (Images/World_icons/empty-pop)
  data/campaign.json         титулы государств по эпохам (kingdoms_<год>.ini: title, king_title, queen_title)
                             и их RU-перевод, описания государств (Texts/map/eu_kingdomdescr.txt), строки
                             меню (mainwnd, singlewnd, prefs, save_dlg, load_dlg), порог сложности
                             (diff_levels.ini)

Запуск из корня:  venv/bin/python web/prepare_start_assets.py [--check]
"""
import json
import os
import re
import shutil
import sys

from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FULL = os.path.join(ROOT, 'extracted', 'full')
PNG = os.path.join(ROOT, 'art', 'full', 'png')
OUT = os.path.join(ROOT, 'web', 'assets')
sys.path.insert(0, os.path.join(ROOT, 'tools'))

SE = 'Images/Screens/PlayWnd/Start Europe'
PREFS = 'Images/Screens/PlayWnd/prefs'
START = {
    'background': SE + '/background.bmp',
    'period_button': SE + '/period_button.rle',
    'but_map': SE + '/but_map.rle',
    'but_kingdoms': SE + '/but_kingdoms.rle',
    'small_radio': SE + '/small_radio.rle',
    'big_radio': SE + '/big_radio.rle',
    'button_play': SE + '/button_play.rle',
    'button_back': SE + '/button_back.rle',
    'arrow_up': SE + '/arrow_up.rle',
    'arrow_down': SE + '/arrow_down.rle',
    'slider': SE + '/slider.rle',
}
FRONT = {
    'main_back': 'Images/Screens/back.bmp',
    'alone_back': 'Images/Screens/alone-back.bmp',
    'prefs_back': PREFS + '/back.rle',
    'prefs_radio': PREFS + '/small_radio.rle',
    'prefs_scroll': PREFS + '/scroll_back.rle',
    'prefs_left': PREFS + '/slider_arrow_left.rle',
    'prefs_right': PREFS + '/slider_arrow_right.rle',
    'prefs_thumb': PREFS + '/slider_butt.rle',
    'prefs_close': PREFS + '/but_close.rle',
}
POP = ('Images/Screens/PlayWnd/pop_idle.rle', 'Images/Screens/PlayWnd/pop_angry.rle',
       'Images/World_icons/empty-pop.rle')
PERIODS = (800, 1000, 1200)
STRING_TABLES = ('mainwnd', 'singlewnd', 'prefs', 'save_dlg', 'load_dlg')

OUTPUTS = (['ui/front/prefs.in2', 'ui/start/start_europe.in2', 'strat/pop_icons.png', 'data/campaign.json']
           + ['ui/front/cover_%s.png' % k for k in ('main', 'alone', 'select')]
           + ['ui/start/%s.png' % k for k in START] + ['ui/front/%s.png' % k for k in FRONT])


def covers():
    """Задники экранов вне партии на окно больше 1024×768: размытые и притемнённые 64×48."""
    from PIL import ImageEnhance, ImageFilter
    for key, src in (('main', 'ui/front/main_back.png'), ('alone', 'ui/front/alone_back.png'),
                     ('select', 'ui/start/background.png')):
        im = Image.open(out(src)).convert('RGB').filter(ImageFilter.GaussianBlur(24))
        im = ImageEnhance.Brightness(im.resize((64, 48), Image.LANCZOS)).enhance(0.55)
        im.save(out('ui/front/cover_%s.png' % key), optimize=True)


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


def save(im, rel):
    # фоны (.bmp) без прозрачности — RGB-PNG заметно легче
    if im.getextrema()[3] == (255, 255):
        im = im.convert('RGB')
    im.save(out(rel), optimize=True)


def build_images():
    for key, rel in START.items():
        save(png(rel), 'ui/start/%s.png' % key)
    for key, rel in FRONT.items():
        save(png(rel), 'ui/front/%s.png' % key)
    covers()
    # фигурки населения: у pop_idle/pop_angry два кадра по вертикали (30×78 → 30×39), берём первый;
    # пустое место 14×29 ставится по центру ячейки 30×39, низом к низу
    frames = []
    for rel in POP:
        im = png(rel)
        w, h = im.size
        if h > 60:
            im = im.crop((0, 0, w, h // 2))
        cell = Image.new('RGBA', (30, 39), (0, 0, 0, 0))
        cell.paste(im, ((30 - im.size[0]) // 2, 39 - im.size[1]))
        frames.append(cell)
    sheet = Image.new('RGBA', (30 * len(frames), 39), (0, 0, 0, 0))
    for i, f in enumerate(frames):
        sheet.paste(f, (i * 30, 0))
    sheet.save(out('strat/pop_icons.png'), optimize=True)


def read_ini(path):
    """Секции `[n]` → {ключ: значение} (kingdoms_<год>.ini, diff_levels.ini); ключи — в нижнем регистре."""
    with open(path, 'rb') as fh:
        text = fh.read().decode('cp1251')
    sections, cur = {}, None
    for line in text.splitlines():
        line = line.split(';;')[0].strip()
        m = re.match(r'^\[([^\]]+)\]', line)
        if m:
            cur = sections.setdefault(m.group(1).strip(), {})
        elif cur is not None and '=' in line:
            k, v = line.split('=', 1)
            cur[k.strip().lower()] = v.strip()
    return sections


def read_descriptions():
    """Texts/map/eu_kingdomdescr.txt (UTF-16): `[Ключ]` + текст. В заголовке бывает мусор после `]`
    («[Epir] ВЫ НАХОДИТЕСЬ ЗДЕСЬ») — отбрасывается; буквица `%5Г%` → «Г» (флаг drop_cap — у всех)."""
    with open(os.path.join(FULL, 'Texts', 'map', 'eu_kingdomdescr.txt'), 'rb') as fh:
        text = fh.read().decode('utf-16')
    out_, key, buf = {}, None, []

    def flush():
        if key is not None:
            body = ' '.join(s.strip() for s in buf if s.strip())
            body = re.sub(r'%\d+(.)%', r'\1', body)
            out_[key.lower()] = body
    for line in text.splitlines():
        m = re.match(r'^\s*\[([^\]]+)\]', line)
        if m:
            flush()
            key, buf = m.group(1).strip(), []
        else:
            buf.append(line)
    flush()
    return out_


def build_campaign():
    import defs_to_json as D
    D.LEGACY_ENCODING = 'cp1251'
    ru = D.Texts(os.path.join(FULL, 'Texts'))
    kingdom_titles = ru.tables.get('kingdoms') or {}
    ruler_titles = ru.tables.get('titles') or {}

    def ru_of(table, v):
        return table.get(v.lower()) if v else None

    titles = {}
    for year in PERIODS:
        secs = read_ini(os.path.join(FULL, 'Maps', 'Europe', 'map', 'kingdoms_%d.ini' % year))
        per = {}
        for sec, kv in secs.items():
            if not sec.isdigit() or 'name' not in kv:
                continue
            title = kv.get('title', 'Kingdom')
            king = kv.get('king_title', 'King')
            queen = kv.get('queen_title', 'Queen')
            per[kv['name'].lower()] = dict(
                title=title, king_title=king, queen_title=queen,
                title_ru=ru_of(kingdom_titles, title), king_title_ru=ru_of(ruler_titles, king),
                queen_title_ru=ru_of(ruler_titles, queen))
        titles[str(year)] = dict(sorted(per.items()))
    diff = read_ini(os.path.join(FULL, 'Maps', 'Europe', 'map', 'diff_levels.ini'))
    normal = [int(x) for x in diff['levels']['normal'].split(',')]
    strings = {}
    for t in STRING_TABLES:
        for k, v in (ru.tables.get(t) or {}).items():
            if isinstance(v, str):
                strings['%s;%s' % (t, k.lower())] = v.replace('&', '')
    descr = read_descriptions()
    doc = dict(
        _source='extracted/full (RU 1.05): Maps/Europe/map/kingdoms_{800,1000,1200}.ini (title, king_title, '
                'queen_title), Texts (kingdoms, titles, ' + ', '.join(STRING_TABLES) + '), '
                'Texts/map/eu_kingdomdescr.txt, Maps/Europe/map/diff_levels.ini',
        difficulty_normal=normal,
        titles=titles,
        descriptions=dict(sorted(descr.items())),
        strings=dict(sorted(strings.items())),
    )
    with open(out('data/campaign.json'), 'w', encoding='utf-8') as fh:
        json.dump(doc, fh, ensure_ascii=False, indent=0)
    return sum(len(v) for v in titles.values()), len(descr), len(strings)


def main():
    if '--check' in sys.argv:
        missing = [r for r in OUTPUTS if not os.path.isfile(os.path.join(OUT, r))]
        if missing:
            raise SystemExit('нет: ' + ', '.join(missing))
        print('ok: %d файлов старта кампании' % len(OUTPUTS))
        return
    shutil.copyfile(os.path.join(FULL, 'Defs', 'Screens', 'PlayWnd', 'start_europe.in2'),
                    out('ui/start/start_europe.in2'))
    shutil.copyfile(os.path.join(FULL, 'Defs', 'Screens', 'Prefs', 'prefs.in2'), out('ui/front/prefs.in2'))
    build_images()
    t, d, s = build_campaign()
    total = sum(os.path.getsize(os.path.join(OUT, r)) for r in OUTPUTS)
    print('старт кампании: %d титулов, %d описаний, %d строк, %d файлов, %.2f МБ' % (t, d, s, len(OUTPUTS),
                                                                                    total / 1e6))


if __name__ == '__main__':
    main()
