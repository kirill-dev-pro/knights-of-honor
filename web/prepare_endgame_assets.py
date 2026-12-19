#!/usr/bin/env python3
"""Ассеты концовок, счёта партии и окна сохранения (Q22) в web/assets/ — тот же принцип, что у
prepare_start_assets.py: источник — extracted/full/ (ванильные паки RUS 1.05) и art/full/ (PNG-зеркало
tools/render_art.py), результат коммитится.

  ui/endgame/end_<картина>.png   картины концовок (Images/Screens/ScoreWnd/end_*.bmp, 1024×768): победа
                                 военная, императором, малая (замок устоял), поражение военное, чужой
                                 император, отставка — те, что показывает ремейк
  ui/endgame/end_frame.png       рамка поверх картины (end_transparent.rle: чёрные поля и золотые полосы)
  ui/endgame/cont_button.png     кнопка «Далее...» (cont_button.rle)
  ui/endgame/score_back.png      фон окна счёта (stats/background.bmp)
  ui/endgame/score_buttons.png   круглые кнопки категорий: 8 кнопок stats/button1..8 по 3×2 кадра 85×85,
                                 сложены в столбец (строка = кнопка, 6 кадров по горизонтали)
  ui/endgame/score_row.png       подсветка строки списка (stats/frame2_over.bmp, 546×85)
  ui/endgame/save_back.png       фон окна «Сохранить игру» (PlayWnd/Save Dlg/back.rle, 428×369)
  ui/endgame/load_back.png       фон окна «Сохраненные игры» (PlayWnd/Load Dlg/back.rle)
  ui/endgame/save_close.png      «закрыть» (but_close.rle, 2 кадра 35×34)
  ui/endgame/save_delete.png     «удалить» (delete.rle, 2 кадра 35×34)
  ui/endgame/save_row.png        выбранная строка списка (selected_row.bmp, 392×21)
  ui/endgame/confirm_back.png    окно подтверждения (Dialogs/ConfirmDlg/back.rle, 297×171): отставка,
                                 перезапись и удаление сохранения
  ui/endgame/endgamewnd.in2      раскладка экрана концовки (CEndGameWnd) — байт в байт
  ui/endgame/save_dlg.in2        окно сохранения (CSaveGameDlg) — байт в байт
  ui/endgame/load_dlg.in2        окно загрузки (CLoadGameDlg) — байт в байт
  ui/endgame/confirm_dlg.in2     окно подтверждения — байт в байт
  data/endgame.json              строки: endgamewnd (заголовки, тексты картин), scorewnd (счёт партии, все
                                 строки разделов), confirmation (отставка, перезапись, удаление),
                                 menu_dlg, save_dlg, load_dlg, advantagescomplete, prefs (автосохранение)

Источник по умолчанию — корень репозитория; рабочему дереву без extracted/ и art/ — KOH_SRC=<корень
основного клона>.  Запуск:  venv/bin/python web/prepare_endgame_assets.py [--check]
"""
import json
import os
import shutil
import sys

from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.environ.get('KOH_SRC', ROOT)
FULL = os.path.join(SRC, 'extracted', 'full')
PNG = os.path.join(SRC, 'art', 'full', 'png')
OUT = os.path.join(ROOT, 'web', 'assets')
sys.path.insert(0, os.path.join(ROOT, 'tools'))

SW = 'Images/Screens/ScoreWnd'
PICTURES = ('end_militaryvictory', 'end_becomeemperor', 'end_castleprotect', 'end_militarydefeat',
            'end_otheremperor', 'end_retire')
PALETTED = dict({p: SW + '/' + p + '.bmp' for p in PICTURES}, score_back=SW + '/stats/background.bmp')
IMAGES = {
    'end_frame': SW + '/end_transparent.rle',
    'cont_button': SW + '/cont_button.rle',
    'score_row': SW + '/stats/frame2_over.bmp',
    'save_back': 'Images/Screens/PlayWnd/Save Dlg/back.rle',
    'load_back': 'Images/Screens/PlayWnd/Load Dlg/back.rle',
    'save_close': 'Images/Screens/PlayWnd/Load Dlg/but_close.rle',
    'save_delete': 'Images/Screens/PlayWnd/Load Dlg/delete.rle',
    'save_row': 'Images/Screens/PlayWnd/Load Dlg/selected_row.bmp',
    'confirm_back': 'Images/Screens/Dialogs/ConfirmDlg/back.rle',
}
LAYOUTS = {
    'endgamewnd.in2': 'Defs/Screens/ScoreWnd/endgamewnd.in2',
    'save_dlg.in2': 'Defs/Screens/PlayWnd/save_dlg.in2',
    'load_dlg.in2': 'Defs/Screens/PlayWnd/load_dlg.in2',
    'confirm_dlg.in2': 'Defs/Screens/Dialogs/confirm_dlg.in2',
}
STRING_TABLES = ('endgamewnd', 'scorewnd', 'confirmation', 'menu_dlg', 'save_dlg', 'load_dlg',
                 'advantagescomplete', 'prefs')

OUTPUTS = (['ui/endgame/%s.png' % p for p in PALETTED] + ['ui/endgame/%s.png' % k for k in IMAGES]
           + ['ui/endgame/score_buttons.png'] + ['ui/endgame/%s' % k for k in LAYOUTS]
           + ['data/endgame.json'])


def out(rel):
    p = os.path.join(OUT, rel)
    os.makedirs(os.path.dirname(p), exist_ok=True)
    return p


def png(rel):
    p = os.path.join(PNG, rel + '.png')
    if not os.path.isfile(p):
        raise SystemExit('нет %s — сначала tools/render_art.py (или KOH_SRC=<основной клон>)' % p)
    return Image.open(p).convert('RGBA')


def save(im, rel):
    if im.getextrema()[3] == (255, 255):
        im = im.convert('RGB')
    im.save(out(rel), optimize=True)


def build_images():
    for name, rel in PALETTED.items():
        # картины 1024×768: 256 цветов с рассеиванием — ~270 КБ вместо ~800 КБ (JPEG у Bevy сборки ремейка
        # не включён: фича `jpeg` тянет новый декодер в wasm)
        im = png(rel).convert('RGB').quantize(256, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.FLOYDSTEINBERG)
        im.save(out('ui/endgame/%s.png' % name), optimize=True)
    for key, rel in IMAGES.items():
        save(png(rel), 'ui/endgame/%s.png' % key)
    sheet = Image.new('RGBA', (85 * 3 * 2, 85 * 8), (0, 0, 0, 0))
    for i in range(8):
        b = png(SW + '/stats/button%d.rle' % (i + 1))
        # 255×170: 3×2 кадра → строка из 6 кадров
        for row in range(2):
            sheet.paste(b.crop((0, row * 85, 255, row * 85 + 85)), (row * 255, i * 85))
    sheet.save(out('ui/endgame/score_buttons.png'), optimize=True)


def build_texts():
    import defs_to_json as D
    D.LEGACY_ENCODING = 'cp1251'
    ru = D.Texts(os.path.join(FULL, 'Texts'))
    strings = {}
    for t in STRING_TABLES:
        for k, v in (ru.tables.get(t) or {}).items():
            if isinstance(v, str):
                # `&` — выделение в оригинале (шрифт не меняется), `@@` — перевод строки
                strings['%s;%s' % (t, k.lower())] = v.replace('&', '').replace('@@', '\n')
    doc = dict(
        _source='extracted/full (RU 1.05): Texts (' + ', '.join(STRING_TABLES) + ')',
        strings=dict(sorted(strings.items())),
    )
    with open(out('data/endgame.json'), 'w', encoding='utf-8') as fh:
        json.dump(doc, fh, ensure_ascii=False, indent=0)
    return len(strings)


def main():
    if '--check' in sys.argv:
        missing = [r for r in OUTPUTS if not os.path.isfile(os.path.join(OUT, r))]
        if missing:
            raise SystemExit('нет: ' + ', '.join(missing))
        print('ok: %d файлов концовок' % len(OUTPUTS))
        return
    for name, rel in LAYOUTS.items():
        shutil.copyfile(os.path.join(FULL, rel), out('ui/endgame/' + name))
    build_images()
    n = build_texts()
    total = sum(os.path.getsize(os.path.join(OUT, r)) for r in OUTPUTS)
    print('концовки: %d строк, %d файлов, %.2f МБ' % (n, len(OUTPUTS), total / 1e6))


if __name__ == '__main__':
    main()
