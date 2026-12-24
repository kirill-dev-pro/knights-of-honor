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
  data/battle_pass.json     непроходимые клетки 32 px полей (дома, скалы, озёра — `.pass`): серии по строкам
  data/battle_water.json    переправа: клетки воды 32 px (серии), места высадки [вода x, y, суша x, y]
  data/battle_castles.json  кольца стен шаблонов `castle assault`: центр, куски [вид, сторона, x, y]
  data/battle_fine.json     те же клетки по 8 px, как в игре, и земля выше 176 — только открытые поля: по ним ищут прямой путь
  data/battle_tents.json    палатки лагерей: [маршальская, x, y] — вход (`entry` из `tents/*.pass`), от середины поля
  battle/castle.png|json    атлас кусков стены: ступени разрушения, зубцы, створки ворот — частокол / камень / вал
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
# какие шаблоны рисует порт; остальным (гавань) — только строка в battle_maps.json
DRAWN = ('open field', 'camp attack', 'fortified camp attack', 'river crossing', 'castle assault')
CELL = 32  # клетка проходимости, px
# куски стены: виды `ccastle.group` и коды сторон наружу
KINDS = ('wall', 'roundtower', 'tower', 'corner', 'gate', 'smallgate', 'platform')
SIDES = dict(hd=1, udd=2, vl=4, duu=8, hu=16, udu=32, vr=64, dud=128)
WATER = {87: 'water deep', 88: 'water medium', 89: 'water med-sh', 90: 'water shallow', 92: 'river deep', 93: 'river middle'}
WATER_FRAMES = 6
ATLAS_W, GROUND_W = 4096, 3072
FILES = ('trees', 'bushes', 'grobj', 'structs')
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


def tree(path):
    """Вложенные секции [a] … [/a] → словарь (повтор ключа — первый)."""
    root = {}
    st = [root]
    for line in text(path).split('\n'):
        line = line.split(';')[0].strip()
        if line.startswith('[/'):
            st.pop()
        elif line.startswith('['):
            n = {}
            st[-1].setdefault(line[1:-1].lower(), n)
            st.append(n)
        elif '=' in line:
            k, v = line.split('=', 1)
            st[-1].setdefault(k.strip().lower(), v.strip())
    return root


def object_defs():
    """id (и `id@уровень` домов) → .img; id → .pass."""
    res, passes = {}, {}
    for dp, _, fs in sorted(os.walk(os.path.join(FULL, 'Defs'))):
        rel = os.path.relpath(dp, FULL).lower()
        if not rel.startswith(('defs/trees', 'defs/ground', 'defs/structures', 'defs/units/military/tents')) or 'backup' in rel:
            continue
        if rel.endswith('/edits'):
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
            oid = oid.group(1).lower()
            if p:
                res.setdefault(oid, p)
            if f.lower().endswith('.house'):
                o = tree(os.path.join(dp, f)).get('object', {})
                for k in range(1, 4):
                    i = o.get('level%d' % k, {}).get('sublevel0', {}).get('image')
                    p = pa.real_path(i) if i else None
                    if p:
                        res.setdefault('%s@%d' % (oid, k), p)
            f = os.path.join(dp, os.path.splitext(f)[0] + '.pass')
            if os.path.isfile(f):
                passes.setdefault(oid, f)
    return res, passes


def objects(path):
    """[N] … id, pos, level; вложенные секции — части дома (колодец, будка, забор) со своими местами. Стены
    замка — отдельно (`castle`)."""
    res = []

    def walk(n):
        for k in n.values():
            if not isinstance(k, dict):
                continue
            if 'id' in k and 'pos' in k and not k['id'].startswith('castle_wall'):
                x, y = [int(v) for v in k['pos'].split(',')[:2]]
                res.append((k['id'].lower(), x, y, int(k.get('level', 0))))
            walk(k)

    walk(tree(path))
    return res


def castle(path):
    """Кольцо стен шаблона: центр (цитадель) и куски [вид, сторона наружу, x, y]."""
    c = next(v for v in tree(path).values() if isinstance(v, dict) and v.get('id', '').startswith('castle'))
    cx, cy = [int(v) for v in c['pos'].split(',')]
    ps = [(p['id'][len('castle_wall_'):], *[int(v) for v in p['pos'].split(',')])
          for p in c.values() if isinstance(p, dict) and p.get('id', '').startswith('castle_wall_')]
    at = {(x, y) for _, x, y in ps}
    out = []
    for name, x, y in ps:
        w = name.replace('_arab', '').replace('_lv3', '').split('_')
        if w[0] in SIDES or w[-1] in SIDES:
            kind, side = w[0], SIDES[w[-1]]
        elif w[0] == 'vert':
            kind, side = 'wall', 4 if x < cx else 64
        elif w[0] == 'horz':
            kind, side = 'wall', 16 if y < cy else 1
        elif w[0] == 'diag':
            # наклон «/» — сосед справа вверху; у куска между башнями — по следующему через клетку
            near = [(d, u) for d in (48, 96, 144) for s in (1, -1) for u in (True, False)
                    if (x + s * d, y - s * d if u else y + s * d) in at]
            up = min(near, key=lambda n: n[0])[1]
            if up:
                kind, side = 'wall', 8 if (x - cx) + (y - cy) < 0 else 128
            else:
                kind, side = 'wall', 32 if (x - cx) - (y - cy) > 0 else 2
        elif w[0] == 'corner':
            kind, side = 'corner', 0
        else:
            kind, side = 'roundtower' if w[1] == 'r' else 'tower', dict(r=0, h=85, d=170)[w[1]]
        out.append([KINDS.index(kind), side, x, y])
    out.sort(key=lambda p: (p[3], p[2]))
    return dict(center=[cx, cy], arab=int('arab' in c['id']), pieces=out)


def tents(path, size, passes):
    """Палатки карты: [маршальская 0/1, x, y входа], ближние к середине поля — первыми (`x:566690`)."""
    res = []
    for oid, x, y, _ in objects(path):
        if oid.startswith('tent_'):
            v = tree(passes[oid])['refpoint_0']['points'].split(',')
            dx, dy = np.frombuffer(bytes(int(b) for b in v[:8]), '<i4')
            res.append([int(oid == 'tent_noble'), x + int(dx) * 8, y + int(dy) * 8])
    return sorted(res, key=lambda t: ((t[1] - size // 2) ** 2 + (t[2] - size // 2) ** 2, t))


def water(tex, structs, busy):
    """Вода карты: клетки CELL и места высадки — у объектов `toilet 1` ближние вода и свободная суша не дальше
    200 px (`x:57ac60`)."""
    wet = np.isin(tex[:-1, :-1], list(WATER))
    n = len(wet)
    y, x = np.mgrid[:n, :n]
    in_field = abs(2 * x + 1 - n) + abs(2 * y + 1 - n) <= n
    land = ~wet & ~busy & in_field
    spots = []
    for oid, px, py, _ in objects(structs):
        if oid != 'toilet 1':
            continue
        d = (x * CELL + CELL // 2 - px) ** 2 + (y * CELL + CELL // 2 - py) ** 2
        ends = []
        for m in (wet & in_field, land):
            k = np.argmin(np.where(m, d, 1 << 40))
            if m.flat[k] and d.flat[k] <= 200 ** 2:
                ends += [int(k % n) * CELL + CELL // 2, int(k // n) * CELL + CELL // 2]
        if len(ends) == 4:
            spots.append(ends)
    return dict(cells=series(wet), landings=sorted(spots))


def runs(fine):
    """Клетки 8 px → клетки CELL, занятые наполовину и больше: серии «пусто, занято, пусто…» по строкам."""
    k = CELL // 8
    n = len(fine) // k
    g = fine.reshape(n, k, n, k).sum((1, 3)) * 2 >= k * k
    return series(g)


def high(t, n):
    """Клетки 8 px, куда не взойти: высота вершины (terrain.dt b2) от 0xB0 (`x:639ec0`, `61a000`)."""
    v = np.arange(n) // 4
    return (t[..., 2] >= 0xB0)[np.ix_(v, v)]


def series(g):
    """Маска → длины серий «нет, да, нет…» по строкам."""
    res, cur, left = [], False, 0
    for v in g.ravel():
        if v == cur:
            left += 1
        else:
            res.append(left)
            cur, left = v, 1
    return res + [left]


def wall_atlas(rings):
    """Куски стены всех видов, какие есть на картах, в наборах w (частокол), s (камень), b (вал), as / ab — арабские.
    json: sets[набор]["вид_сторона"] = steps [[порог %, спрайт]…], caps, door [закрыта, выбита]."""
    houses = {}
    base = os.path.join(FULL, 'Defs', 'Structures', 'Castle')
    for d in (base, os.path.join(base, 'arab')):
        for f in sorted(os.listdir(d)):
            if f.endswith('.house'):
                o = tree(os.path.join(d, f)).get('object', {})
                if 'id' in o:
                    houses[o['id']] = o
    items, org, sets = [], {}, {}

    def sprite(rel):
        p = pa.real_path(rel)
        if p not in org:
            im, o = pa.flatten(pa.img_layers(p))
            if im is None:
                im, o = Image.new('RGBA', (1, 1)), (0, 0)
            org[p] = o
            items.append((p, im))
        return p

    for arab in (0, 1):
        need = sorted({(p[0], p[1]) for r in rings.values() if r['arab'] == arab for p in r['pieces']})
        group = tree(os.path.join(base, 'arab' if arab else '', 'ccastle.group'))
        for level, name in ((1, 'w'), (2, 's'), (3, 'b')):
            res = sets.setdefault('a' * arab + name, {})
            for kind, side in need:
                table = group['pieces_%d' % level][KINDS[kind]]
                hid = next(v for k, v in table.items() if k.isdigit() and int(k) & (side or 255) == (side or int(k) & 255))
                h = houses[hid]
                lv = h.get('level1') if level == 3 and 'level1' in h else h['level0']
                steps = [[int(v['healthpercentage']), sprite(v['image'])]
                         for k, v in sorted(lv.items()) if k.startswith('sublevel') and 'image' in v]
                d = dict(steps=steps)
                side_def = h.get('dir_%d' % side, {})
                if h.get('wall_drawcaps') and 'caps' in side_def:
                    d['caps'] = sprite(side_def['caps'])
                if 'gate_image' in lv:
                    d['door'] = [sprite(lv['gate_image']), sprite(lv['gate_destr_image'])]
                res['%d_%d' % (kind, side)] = d
    atlas, pos = pack(items, ATLAS_W)
    atlas.save(out('battle/castle.png'), optimize=True)
    ids = sorted(pos)
    num = {k: i for i, k in enumerate(ids)}
    for v in sets.values():
        for d in v.values():
            d['steps'] = [[a, num[k]] for a, k in d['steps']]
            if 'caps' in d:
                d['caps'] = num[d['caps']]
            if 'door' in d:
                d['door'] = [num[k] for k in d['door']]
    json.dump(dict(size=list(atlas.size), rects=[pos[k] + [-org[k][0], -org[k][1]] for k in ids], sets=sets),
              open(out('battle/castle.json'), 'w'), separators=(',', ':'))
    print('атлас стен', atlas.size, 'спрайтов', len(ids))


def pass_cells(path):
    """Клетки 8 px, где стоять нельзя (`[passinfo_0] [level_0] points` — пары int32 LE от места объекта)."""
    v = tree(path).get('passinfo_0', {}).get('level_0', {}).get('points')
    if not v:
        return np.zeros((0, 2), int)
    b = np.array([int(x) for x in v.split(',') if x.strip()], np.uint8)
    return np.frombuffer(b[:len(b) // 8 * 8].tobytes(), '<i4').reshape(-1, 2)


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
    odefs, passes = object_defs()
    names, lost, per, cells, rings, camps, waters, exact = {}, {}, {}, {}, {}, {}, {}, {}
    for m, d in drawn:
        res = []
        fine = np.zeros((m['size'] // 8, m['size'] // 8), bool)
        for f in FILES:
            p = os.path.join(d, f + '.ini')
            if not os.path.exists(p):
                continue
            for oid, x, y, level in objects(p):
                if oid in passes:
                    c = pass_cells(passes[oid]) + [x // 8, y // 8]
                    c = c[((c >= 0) & (c < len(fine))).all(1)]
                    fine[c[:, 1], c[:, 0]] = True
                if '%s@%d' % (oid, level) in odefs:
                    oid = '%s@%d' % (oid, level)
                if oid not in odefs:
                    lost[oid] = lost.get(oid, 0) + 1
                    continue
                res.append((oid, x, y))
                names[oid] = names.get(oid, 0) + 1
        per[m['slug']] = res
        cells[m['slug']] = runs(fine)
        if m['kind'] == 'open field':
            exact[m['slug']] = series(fine | high(grids[m['slug']][1], len(fine)))
        if m['kind'] == 'river crossing':
            k = CELL // 8
            busy = fine.reshape(len(fine) // k, k, -1, k).any((1, 3))
            waters[m['slug']] = water(grids[m['slug']][0], os.path.join(d, 'structs.ini'), busy)
        if m['kind'] == 'castle assault':
            rings[m['slug']] = castle(os.path.join(d, 'structs.ini'))
        elif m['kind'].endswith('camp attack'):
            camps[m['slug']] = tents(os.path.join(d, 'structs.ini'), m['size'], passes)
    json.dump(cells, open(out('data/battle_pass.json'), 'w'), separators=(',', ':'))
    json.dump(exact, open(out('data/battle_fine.json'), 'w'), separators=(',', ':'))
    json.dump(waters, open(out('data/battle_water.json'), 'w'), separators=(',', ':'))
    json.dump(rings, open(out('data/battle_castles.json'), 'w'), separators=(',', ':'))
    json.dump(camps, open(out('data/battle_tents.json'), 'w'), separators=(',', ':'))
    print('палатки:', {k: len(v) for k, v in camps.items()})
    print('кольца стен:', {k: len(v['pieces']) for k, v in rings.items()})
    wall_atlas(rings)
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
