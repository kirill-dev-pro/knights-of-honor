#!/usr/bin/env python3
"""Картинки и тексты оригинальных панелей (src/game/orig.rs).

Источник — extracted/full/ (RUS 1.05, Q2) и extracted/utf8/Texts. Результат коммитится:

  ui/orig/<группа>/<имя>.png   картинки окон под именами файлов оригинала (строчными, пробел → _); листы
                               кадров (N, R, S, D) — как есть, режет их код по `imagesize` раскладки
  data/orig_texts.json         «таблица;ключ» → [варианты]: таблицы Texts/{help,ui,diplomacy,knights,objects,msg}

Запуск из корня репозитория:  venv/bin/python web/prepare_orig_assets.py  (нужен Pillow)
"""
import glob
import json
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, 'tools'))
FULL = os.path.join(ROOT, 'extracted', 'full', 'Images')
TEXTS = os.path.join(ROOT, 'extracted', 'utf8', 'Texts')
ASSETS = os.path.join(ROOT, 'web', 'assets')
OUT = os.path.join(ASSETS, 'ui', 'orig')
PW = 'Screens/PlayWnd/'
# группа → (папка, что пропустить)
GROUPS = {
    'castle': (PW + 'Castle interface/last', r'cas16|castle-preview|\.old'),
    'castle_c': (PW + 'Castle interface/Common', r'^(?!new_|pipl)'),
    'castle_a': (PW + 'Castle interface/Army', r'army_'),
    'castle_r': (PW + 'Castle interface/Religion', r'temp'),
    'skill': ('Nobles/Skills/tiny', r'^$'),
    'zones': (PW + 'Zones', r'common/(toolbar|burn|farm|forester|foundry|harbor|monastery|outpost|quarry|village)|demolished|/mosque'),
    'noble': (PW + 'NobleMenu', r'backup|_u$'),
    'faces': ('Nobles/Portraits', r'/|^(?!normal_absent|big_absent)'),
    'evlog': (PW + 'Event List Wnd', r'^$'),
    'crown': (PW + 'Noble Info', r'^$'),
    'marshals': (PW + 'Marshals', r'mask|plochka'),
    'ricons': (PW + 'Realm Icons', r'wvi|/castle'),
    'wvi': (PW + 'Realm Icons/religion/WVI', r'old_iko'),
    'dipl': (PW + 'Dipl', r'/|sheet'),
    'msgi': (PW + 'Event Icons/NEW ICONS/Messages', r'^$'),
    'aud': (PW + 'Dipl/audience', r'^$'),
    'pr': (PW + 'Dipl/peace resolution', r'^$'),
    'army': (PW + 'Army world', r'enemy|backup'),
    'army_e': (PW + 'Army world/Enemy army', r'^$'),
    'sel': (PW + 'BattleView/selection', r'^$'),
    'order': ('Inscribe/UI', r'^$'),
    'unit_s': ('Units/Icons/battle_view/small_size', r'_multiple'),
    'unit_m': ('Units/Icons/battle_view/middle_size', r'_multiple'),
    'world': ('World_icons', r'exotics|valuables|assets|allowed|pop_|swords16|arrow'),
    'exotics': ('World_icons/exotics', r'^$'),
    'tile': ('Screens/TileWnd', r'^$'),
    'pbtn': (PW + 'PolitmapBtnsWnd', r'bottom_bar|kingdoms|provinces|temp'),
    'pleg_vassals': (PW + 'PolitmapLegendVassals', r'^$'),
    'pleg_relation': (PW + 'PolitmapLegendRelation', r'^$'),
    'pleg_stance': (PW + 'PolitmapLegendStance', r'^$'),
    'pleg_religion': (PW + 'PolitmapLegendReligion', r'^$'),
    'pleg_revolt': (PW + 'PolitmapLegendRevolt', r'^$'),
    'pleg_assets': (PW + 'PolitmapLegendAssets', r'^$'),
    'pleg_units': (PW + 'PolitmapLegendUnits', r'^$'),
    'pleg_buildings': (PW + 'PolitmapLegendBuildings', r'^$'),
    'ranking': (PW + 'Ranking', r'^(?!close)'),
    'passets': (PW + 'PolitmapAssets', r'^$'),
    'punits': (PW + 'PolitmapUnits', r'^$'),
    'pbuildings': (PW + 'PolitmapBuildings', r'preview'),
    'eco': (PW + 'economy/icons', r'backup|^(?!(assets|valuables|exotics)/small/)'),
    'pmap': ('3dmapicons', r'_smoke'),
    'pcastle': (PW + 'Realm Icons/castle', r'^$'),
}
TABLE_DIRS = ('help', 'ui', 'diplomacy', 'knights', 'objects', 'msg', 'rebels', 'religion', 'spy')


def load(p):
    import numpy as np
    from PIL import Image
    import koh_rle
    if p.endswith('.bmp'):
        im = Image.open(p).convert('RGBA')
        a = np.array(im)
        # ключ прозрачности BMP — чистый пурпур
        a[(a[..., 0] == 255) & (a[..., 1] == 0) & (a[..., 2] == 255)] = 0
        return Image.fromarray(a)
    return Image.fromarray(np.asarray(koh_rle.decode_file(p)[0]))


def unit_weights():
    """`unit_w/<имя>.png` — вес перекраски отрядов панели «Отряды» (колонка X палитры .rle)."""
    import numpy as np
    from PIL import Image
    import koh_rle
    n = 0
    os.makedirs(os.path.join(OUT, 'unit_w'), exist_ok=True)
    for p in sorted(glob.glob(os.path.join(FULL, GROUPS['unit_s'][0], '*.rle'))):
        slug = os.path.basename(p)[:-4].lower().replace(' ', '_')
        if slug.startswith('_'):
            continue
        a = np.asarray(koh_rle.decode_file(p, lambda c, w: np.repeat(np.asarray(w).reshape(-1, 1), 3, 1))[0])
        Image.fromarray(a[..., :3].astype('uint8')).save(os.path.join(OUT, 'unit_w', slug + '.png'), optimize=True)
        n += 1
    return n


def images():
    n = unit_weights()
    for g, (d, skip) in GROUPS.items():
        base = os.path.join(FULL, d)
        found = {}
        for p in sorted(glob.glob(os.path.join(glob.escape(base), '**', '*'), recursive=True)):
            stem, ext = os.path.splitext(os.path.relpath(p, base))
            ext, slug = ext.lower(), stem.lower().replace(os.sep, '/')
            if ext not in ('.rle', '.bmp') or re.search(skip, slug):
                continue
            # .rle рядом с .bmp того же имени: у отрядов и приказов кадры в разных файлах, .bmp — под именем _bmp
            found.setdefault(slug.replace(' ', '_'), {})[ext] = p
        for slug, by in found.items():
            for ext, p in by.items():
                if g.startswith('unit') and ext == '.bmp' and '.rle' in by:
                    continue
                name = slug + ('_bmp' if ext == '.bmp' and '.rle' in by else '')
                q = os.path.join(OUT, g, name + '.png')
                os.makedirs(os.path.dirname(q), exist_ok=True)
                try:
                    load(p).save(q, optimize=True)
                    n += 1
                except Exception as e:  # noqa: BLE001 — битый файл диска не должен ронять остальные
                    print('пропуск', p, e)
    return n


def parse(path):
    """Файл текстов → [(ключ, вариант)]: `[ключ]` + `N = текст` либо строки как есть; вложенность — `a/b`."""
    res, stack = [], []
    plain = []

    def flush():
        s = '\n'.join(plain).strip()
        if s and stack:
            res.append(('/'.join(stack), s))
        plain.clear()
    lines = open(path, encoding='utf-8').read().replace('\r', '').split('\n')
    closers = {m.group(1).strip().lower() for l in lines for m in [re.match(r'\s*\[/([^\]]+)\]', l)] if m}
    for l in lines:
        s = l.strip()
        if s.startswith(';') or s.startswith('#i '):
            continue
        m = re.match(r'\[(/?)([^\]]+)\]\s*$', s)
        if m:
            flush()
            k = m.group(2).strip().lower()
            if m.group(1):
                while stack and stack.pop() != k:
                    pass
            else:
                if stack and stack[-1] not in closers:
                    stack.pop()
                stack.append(k)
            continue
        m = re.match(r'([0-9]+(?:\.[0-9]+)*|[A-Za-z_][\w]*)\s*=\s*(.*)$', s)
        if m and stack:
            if m.group(1)[0].isdigit():
                res.append(('/'.join(stack), m.group(2).strip()))
            else:
                res.append(('/'.join(stack) + '/' + m.group(1).lower(), m.group(2).strip()))
            continue
        plain.append(s)
    flush()
    return res


def texts():
    out = {}
    # `newsf` и `newpatch1` — поздние дополнения: только ключи, которых нет в основных таблицах (из патча — подсказки)
    late = ('newsf', 'newpatch1')
    for d in TABLE_DIRS + late:
        base = set(out) if d in late else ()
        for p in sorted(glob.glob(os.path.join(TEXTS, d, '*'))):
            name = os.path.basename(p)
            if not re.search(r'\.(ini|txt|in2)$', name, re.I) or name.startswith('all AI') or 'layout' in name or name.startswith(('dump', 'mp')):
                continue
            table = os.path.splitext(name)[0].split(';')[0].strip().lower()
            if d == 'newpatch1' and table != 'ui_help':
                continue
            for k, v in parse(p):
                v = v.replace('\\n', '\n').strip().strip('"')
                if v and '%s;%s' % (table, k) not in base:
                    out.setdefault('%s;%s' % (table, k), []).append(v)
    with open(os.path.join(ASSETS, 'data', 'orig_texts.json'), 'w', encoding='utf-8') as fh:
        json.dump(out, fh, ensure_ascii=False, separators=(',', ':'), sort_keys=True)
    return len(out)


if __name__ == '__main__':
    print('ui/orig: %d картинок, тексты: %d ключей' % (images(), texts()))
