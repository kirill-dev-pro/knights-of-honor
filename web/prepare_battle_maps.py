#!/usr/bin/env python3
"""Поля боя (Q28): карты-шаблоны оригинала для сима и боевого вида.

Источник (read-only, gitignored) — extracted/full/Maps/Templates (RUS 1.05); в отдельном worktree — KOH_SRC
(по умолчанию основной checkout). Результат коммитится:

  data/battle_maps.json     шаблоны: name, kind (template), arg, region, climate, level, size (map.ini) — для сима;
                            climate: провинции с климатом palms / desert (realms_climate.ini)
  battle/maps/<slug>.png    сетка вершин (16N+1)²: R — ячейка атласа земли, G — свет (240 — ровно), B — высота
  battle/maps/<slug>.json   объекты карты: [номер спрайта, x, y] в px поля
  battle/ground.png|json    атлас текстур земли (ячейки разного размера; вода — 6 кадров)
  battle/objects.png|json   атлас объектов: деревья, кусты, камни, дома, палатки, стены: [x, y, w, h, ox, oy, пятно]
  battle/flags.png|flags_w  знамёна отрядов: полотнище и 31 узор (столбцы 40 px) × 15 кадров, _w — вес перекраски
  battle/icons.png|json     значки отрядов боя (Units/Icons/battle_view, из PNG-зеркала art/full/png): 16 в ряд,
                            верхняя половина листа — 41×41 (middle_size), нижняя — 31×31 (small_size)

Формат textures.dt и terrain.dt (docs/BATTLE-RT.md «Карта»): поле — ромб в квадрате N×N блоков по 512 px,
в строке r лежат 2·(min(r, N−1−r)+1) блоков по центру; блок — 17×17 вершин (клетка 32 px), края общие.
terrain.dt — 4 байта на вершину, как у мира: свет u16 = (b1 & 31) << 8 | b0 (7680 — ровно), b2 — высота.

Запуск из корня репозитория:  venv/bin/python web/prepare_battle_maps.py   (Pillow, numpy)
"""
import glob
import json
import os
import re
import sys

import numpy as np
from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.environ.get('KOH_SRC', '/Users/kirill/Projects/games/knights-of-honor')
sys.path[:0] = [os.path.join(ROOT, 'tools'), os.path.join(ROOT, 'web')]
import koh_rle  # noqa: E402
import prepare_assets as pa  # noqa: E402
import render_art  # noqa: E402

FULL = os.path.join(ROOT, 'extracted', 'full')
if not os.path.isdir(FULL):
    FULL = os.path.join(SRC, 'extracted', 'full')
if not os.path.isdir(FULL):
    sys.exit('нет extracted/full (KOH_SRC)')
pa.FULL = FULL
OUT = os.path.join(ROOT, 'web', 'assets')
TEMPLATES = os.path.join(FULL, 'Maps', 'Templates')
# какие шаблоны рисует порт; остальным (замок, гавань) — только строка в battle_maps.json
DRAWN = ('open field', 'camp attack', 'fortified camp attack', 'river crossing')
WATER = {87: 'water deep', 88: 'water medium', 89: 'water med-sh', 90: 'water shallow', 92: 'river deep', 93: 'river middle'}
WATER_FRAMES = 6
ATLAS_W, GROUND_W = 2048, 3072
FILES = ('trees', 'bushes', 'grobj', 'structs')
# объекты, которых нет в картах полей, но рисует осада
EXTRA = ('castle_wall_tower_r',)
FLAT = ('papur', 'papstone')


def out(rel):
    p = os.path.join(OUT, rel)
    os.makedirs(os.path.dirname(p), exist_ok=True)
    return p


def text(path):
    return koh_rle.read_text(path).replace('\0', '').replace('\r', '')


def slug(name):
    return re.sub(r'[^a-z0-9]+', '_', name.lower())


def ini(path):
    return dict(re.findall(r'^\s*(\w+)\s*=\s*(.*?)\s*$', text(path), re.M))


def grid(path, depth):
    """Блоки ромба → (квадрат (16N+1)² × depth, маска)."""
    b = np.fromfile(path, np.uint8).reshape(-1, 17, 17, depth)
    n = next(k for k in range(2, 64, 2) if k * (k + 2) // 2 == len(b))
    g = np.zeros((n * 16 + 1, n * 16 + 1, depth), np.uint8)
    done = np.zeros(g.shape[:2], bool)
    i = 0
    for r in range(n):
        half = min(r, n - 1 - r) + 1
        for c in range(n // 2 - half, n // 2 + half):
            s = (slice(r * 16, r * 16 + 17), slice(c * 16, c * 16 + 17))
            g[s] = b[i]
            done[s] = True
            i += 1
    return g, done


def fill(g, done):
    """Углы квадрата вне ромба — ближайшая вершина той же строки (за край поля видно землю, не пустоту)."""
    for y in range(g.shape[0]):
        x = np.where(done[y])[0]
        g[y, :x[0]] = g[y, x[0]]
        g[y, x[-1] + 1:] = g[y, x[-1]]


def ground_defs():
    res = {}
    for f in sorted(glob.glob(os.path.join(FULL, 'Defs', 'Terrain', 'Close', '*.in2'))):
        kv = ini(f)
        p = pa.real_path(kv.get('image', '')) if kv.get('image') else None
        if p:
            res[int(kv['idx'])] = (p, int(kv.get('frames', 1)))
    return res


def object_defs():
    """id → (.img, пятно ли)."""
    res = {}
    for dp, _, fs in sorted(os.walk(os.path.join(FULL, 'Defs'))):
        rel = os.path.relpath(dp, FULL).lower()
        if not rel.startswith(('defs/trees', 'defs/ground', 'defs/structures', 'defs/units/military/tents')) or 'backup' in rel:
            continue
        for f in sorted(fs):
            if not f.lower().endswith(('.in2', '.def', '.tree', '.bush', '.house', '.ext', '.group', '.tent')):
                continue
            t = text(os.path.join(dp, f))
            oid = re.search(r'^(?:  )?id\s*=\s*(.+?)\s*$', t, re.M)
            if not oid:
                continue
            m = re.search(r'^\s*image\s*=\s*(\S.*?\.img)', t, re.M | re.I)
            d = re.search(r'^\s*images\s*=\s*(\S.*?)/?\s*$', t, re.M)
            p = pa.real_path(m.group(1)) if m else pa.real_path(d.group(1) + '/tree.img') if d else None
            if p:
                res.setdefault(oid.group(1).lower(), p)
    return res


def objects(path):
    """[N] … id, pos (вложенные секции — части дома — пропускаем)."""
    res = []
    for m in re.finditer(r'^\[(\d+)\]\s*\n(.*?)(?=^\[\d+\]\s*$|\Z)', text(path), re.M | re.S):
        kv = {}
        for k, v in re.findall(r'^\s*(\w+)\s*=\s*(.*?)\s*$', re.sub(r'^    .*$', '', m.group(2), flags=re.M), re.M):
            kv.setdefault(k, v)
        if 'id' in kv and 'pos' in kv:
            x, y = [int(v) for v in kv['pos'].split(',')[:2]]
            res.append((kv['id'].lower(), x, y))
    return res


def pack(items, width):
    """Полочная упаковка с просветом 1 px: [(ключ, картинка)] → (атлас, {ключ: [x, y, w, h]})."""
    x = y = shelf = 0
    pos = {}
    for key, im in sorted(items, key=lambda kv: (-kv[1].height, str(kv[0]))):
        if x + im.width > width:
            x, y, shelf = 0, y + shelf, 0
        pos[key] = [x, y, im.width, im.height]
        x += im.width + 1
        shelf = max(shelf, im.height + 1)
    atlas = Image.new(items[0][1].mode, (width, y + shelf))
    for key, im in items:
        atlas.paste(im, tuple(pos[key][:2]))
    return atlas, pos


def flags():
    """Знамёна отрядов (Images/Flags/Close): столбец 0 — полотнище, k — узор flag_k.img; 40×80 × 15 кадров."""
    d = 'Images/Flags/Close/'
    paths = [pa.real_path(d + 'closesquadmain.rle')]
    for k in range(1, 32):
        im = re.findall(r'^\s*image\s*=\s*\./(\S+)', text(pa.real_path(d + 'flag_%d.img' % k)), re.M)
        paths.append(pa.real_path(d + next(i for i in im if i != 'closesquadmain.rle')))
    rgb, w = pa.colorizable_sheet(paths)
    for name, sheet in (('flags', rgb), ('flags_w', w)):
        res = Image.new('RGBA', (40 * len(sheet), 1200))
        for i, im in enumerate(sheet):
            assert im.size == (40, 1200), im.size
            res.paste(im, (i * 40, 0))
        res.save(out('battle/%s.png' % name), optimize=True)


def icons():
    """Значки отрядов боевого вида: имя файла — имя отряда; у ополчения с оружием своих картинок нет."""
    base = os.path.join(ROOT, 'art', 'full', 'png')
    if not os.path.isdir(base):
        base = os.path.join(SRC, 'art', 'full', 'png')
    base = os.path.join(base, 'Images', 'Units', 'Icons', 'battle_view')
    units = json.load(open(out('data/units.json'), encoding='utf-8'))['units']
    index, names = {}, []
    for u in (u['id'] for u in units):
        name = 'militia' if u.startswith('militia_') else u
        if any(os.path.isfile(os.path.join(base, 'middle_size', name + e)) for e in ('.rle.png', '.bmp.png')):
            if name not in names:
                names.append(name)
            index[u] = names.index(name)
    rows = (len(names) + 15) // 16
    res = Image.new('RGBA', (16 * 41, rows * 82))
    for i, name in enumerate(names):
        for d, c, y0 in (('middle_size', 41, 0), ('small_size', 31, rows * 41)):
            f = next(f for f in (os.path.join(base, d, name + e) for e in ('.rle.png', '.bmp.png')) if os.path.isfile(f))
            res.paste(Image.open(f).convert('RGBA').crop((0, 0, c, c)), (i % 16 * 41, y0 + i // 16 * 41))
    res.save(out('battle/icons.png'), optimize=True)
    json.dump(dict(rows=rows, icons=index), open(out('battle/icons.json'), 'w'), separators=(',', ':'))
    print('значков', len(names), res.size)


def main():
    maps, drawn = [], []
    for name in sorted(os.listdir(TEMPLATES)):
        d = os.path.join(TEMPLATES, name, 'map')
        kv = ini(os.path.join(d, 'map.ini'))
        if 'template' not in kv:  # `;template` — карта выключена (river crossing 1)
            print('выключена:', name, kv['sizepels'])
            continue
        kind, _, arg = kv['template'].partition(',')
        maps.append(dict(name=name, slug=slug(name), kind=kind.strip(), arg=arg.strip(), region=kv.get('region', ''),
                         climate=kv.get('climate', ''), level=int(kv.get('level', 0)), size=int(kv['sizepels']),
                         drawn=kind.strip() in DRAWN))
        if maps[-1]['drawn']:
            drawn.append((maps[-1], d))
    realms = json.load(open(out('data/kingdoms_provinces.json'), encoding='utf-8'))['realms']
    realms = realms.values() if isinstance(realms, dict) else realms
    climate = {r['name']: r['climate'] for r in realms if r['climate'] in ('palms', 'desert')}
    with open(out('data/battle_maps.json'), 'w', encoding='utf-8') as f:
        json.dump(dict(maps=maps, climate=climate), f, ensure_ascii=False, indent=1)

    # --- земля: какие текстуры встречаются, атлас, сетки
    tdefs = ground_defs()
    grids = {}
    used = {0, 84, 86, 92, 93}
    for m, d in drawn:
        g, done = grid(os.path.join(d, 'textures.dt'), 1)
        t, _ = grid(os.path.join(d, 'terrain.dt'), 4)
        fill(g, done)
        fill(t, done)
        assert (g.shape[0] - 1) * 32 == m['size'], m
        grids[m['slug']] = (g[..., 0], t)
        used |= set(np.unique(g).tolist())
    missing = sorted(i for i in used if i not in tdefs)
    print('земля: текстур', len(used), 'нет:', missing)
    items, order, first = [], [], {}
    for idx in sorted(used - set(missing)):
        path, frames = tdefs[idx]
        im = Image.open(path).convert('RGB')
        h = im.height // frames
        keep = WATER_FRAMES if frames > 1 else 1
        first[idx] = len(order)
        for k in range(keep):
            f = k * frames // keep
            items.append((len(order), im.crop((0, f * h, im.width, (f + 1) * h))))
            order.append(idx)
    atlas, pos = pack(items, GROUND_W)
    atlas.save(out('battle/ground.png'), optimize=True)
    json.dump(dict(size=list(atlas.size), cells=[pos[i] for i in range(len(order))], first={str(k): v for k, v in first.items()},
                   water=sorted(first[i] for i in WATER if i in first), frames=WATER_FRAMES),
              open(out('battle/ground.json'), 'w'), separators=(',', ':'))
    print('атлас земли', atlas.size, 'ячеек', len(order))
    lut = np.zeros(256, np.uint8)
    for k, v in first.items():
        lut[k] = v
    for s, (g, t) in grids.items():
        light = ((t[..., 1].astype(np.uint32) & 31) << 8) | t[..., 0]
        rgb = np.dstack([lut[g], np.clip((light + 16) // 32, 0, 255).astype(np.uint8), t[..., 2]])
        Image.fromarray(rgb).save(out('battle/maps/%s.png' % s), optimize=True)

    # --- объекты
    odefs = object_defs()
    names, lost, per = {}, {}, {}
    for m, d in drawn:
        res = []
        for f in FILES:
            p = os.path.join(d, f + '.ini')
            if not os.path.exists(p):
                continue
            for oid, x, y in objects(p):
                if oid not in odefs:
                    lost[oid] = lost.get(oid, 0) + 1
                    continue
                res.append((oid, x, y))
                names[oid] = names.get(oid, 0) + 1
        per[m['slug']] = res
    for e in EXTRA:
        if e in odefs:
            names.setdefault(e, 0)
        else:
            lost[e] = 0
    print('объектов', sum(names.values()), 'видов', len(names), 'нет картинки:', lost)
    items, org = [], {}
    for oid in sorted(names):
        im, o = pa.flatten(pa.img_layers(odefs[oid]))
        if im is None:
            continue
        items.append((oid, im))
        org[oid] = o
    big = sorted(((im.width * im.height, k, im.size) for k, im in items), reverse=True)
    print('площадь', sum(b[0] for b in big) / 1e6, 'Мпкс; крупные:', big[:12])
    for key, f in (('sel_battle', 'battle'), ('sel_treb', 'treb_sel')):
        im, o = pa.flatten(pa.img_layers(pa.real_path('Images/Units/selection/%s.img' % f)), trim=False)
        items.append((key, im))
        org[key] = o
    # стена штурма — вертикаль castle_wall(_wood)_vert: ступени разрушения (wallw_v / wallv / wallv_lv3.house),
    # настил с зубцами (`caps`) — только у целой каменной
    wall = 'Images/Structures/Castle/wall/'
    pieces = {'wall_1_%d' % k: 'vert/level_1/dl_%d/wall.img' % k for k in range(4)}
    pieces.update({'wall_2_%d' % k: 'vert/level_2/dl_%d/wallv.img' % k for k in range(7)})
    pieces.update(wall_3_0='vert/level_3/dl_0/wallv.img', wall_cap_2='caps/vl.img', wall_cap_3='caps_lv3/vl.img')
    pieces.update({'wall_capr_2': 'caps/vr.img', 'wall_capr_3': 'caps_lv3/vr.img'})
    for key, f in pieces.items():
        im, o = pa.flatten(pa.img_layers(pa.real_path(wall + f)))
        items.append((key, im))
        org[key] = o
    atlas, pos = pack(items, ATLAS_W)
    atlas.save(out('battle/objects.png'), optimize=True)
    ids = sorted(pos)
    num = {k: i for i, k in enumerate(ids)}
    json.dump(dict(size=list(atlas.size), names=ids,
                   rects=[pos[k] + [-org[k][0], -org[k][1], int(k.startswith(FLAT))] for k in ids]),
              open(out('battle/objects.json'), 'w'), separators=(',', ':'))
    print('атлас объектов', atlas.size)
    flags()
    icons()
    for s, res in per.items():
        json.dump([[num[o], x, y] for o, x, y in sorted(res, key=lambda r: (r[2], r[1])) if o in num],
                  open(out('battle/maps/%s.json' % s), 'w'), separators=(',', ':'))


if __name__ == '__main__':
    main()
