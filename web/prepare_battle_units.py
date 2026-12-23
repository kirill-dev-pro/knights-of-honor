#!/usr/bin/env python3
"""Бойцы realtime-боя (Q28): числа для сима и листы спрайтов.

Источники (read-only, gitignored): extracted/full/ (RUS 1.05, Q2). В отдельном worktree их нет — тогда KOH_SRC
(по умолчанию основной checkout). Результат коммитится:

  data/battle_units.json   числа по unit id: скорости, строй, дальность, снаряд, тайминги анимаций (для сима)
  units/<лист>.png         атлас кадров юнита, PNG «LA»: L — индекс палитры, A — альфа (перекраска = 256 цветов)
  units/<лист>.json        кадры [x, y, w, h, ox, oy] (ox, oy — от точки ног до левого верхнего угла), анимации
                           (первый кадр, рядов, времена), палитры анимаций (hex RGBW, W — вес перекраски)
  units/arrows.png|json    снаряды: стрела, болт, камень (той же раскладки)
  units/raft.png|json      плот отряда на переправе (`squad_boat`)

Кадр анимации = ряд × 8 направлений: индекс `first + ряд * 8 + направление`.
Числа: Units.txt (design_table) поверх .unit — как в движке (docs/BATTLE-RT-SPEC.md §3, §6).

Запуск из корня репозитория:  venv/bin/python web/prepare_battle_units.py [--no-sprites]   (Pillow, numpy)
"""
import json
import os
import re
import sys

import numpy as np

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.environ.get('KOH_SRC', '/Users/kirill/Projects/games/knights-of-honor')
sys.path.insert(0, os.path.join(ROOT, 'tools'))
import koh_rle  # noqa: E402

FULL = os.path.join(ROOT, 'extracted', 'full')
if not os.path.isdir(FULL):
    FULL = os.path.join(SRC, 'extracted', 'full')
if not os.path.isdir(FULL):
    sys.exit('нет extracted/full (KOH_SRC)')
OUT = os.path.join(ROOT, 'web', 'assets')
# анимации, которые рисует бой; остальные (idle1, idle2, taunt, chop…) движку порта не нужны
SHOWN = ('idle', 'walk', 'run', 'charge', 'fight', 'fight1', 'shoot', 'die')
DIRS = 8
ATLAS_W = 2048
# площадь листа исходных кадров; больше — прореживаем ряды (требюше: кадр 403×437)
BUDGET = 14_000_000
# кадры трупа в конце `die` почти одинаковы (по 3000 мс, тело гаснет): оставляем столько
CORPSES = 2

INDEX = {}
for _d, _, _fs in os.walk(FULL):
    for _f in _fs:
        _p = os.path.join(_d, _f)
        INDEX[os.path.relpath(_p, FULL).replace(os.sep, '/').lower()] = _p


def out(rel):
    p = os.path.join(OUT, rel)
    os.makedirs(os.path.dirname(p), exist_ok=True)
    return p


def text(path):
    return koh_rle.read_text(path).replace('\0', '')


def anim_layers(img_rel):
    """`.img` → слои: файл .rle, origin, cols, rows, времена кадров, кадр действия."""
    path = INDEX.get(img_rel.replace('\\', '/').strip().lower())
    if not path:
        return []
    res = []

    def walk(node):
        image = koh_rle.node_get(node, 'image')
        if image:
            rel = os.path.normpath(os.path.join(os.path.dirname(path), image.strip().replace('\\', '/')))
            f = INDEX.get(os.path.relpath(rel, FULL).replace(os.sep, '/').lower())
            if f and f.lower().endswith('.rle'):
                # node_get режет значение по «;» — список времён берём из текста
                m = re.search(r'(?im)^\s*animtime\s*=\s*([\d;. ]+)', text(path))
                times = [int(float(t)) for t in m.group(1).split(';') if t.strip()] if m else [100]
                one = lambda k, d: (koh_rle.ints(koh_rle.node_get(node, k)) or [d])[0]
                res.append(dict(file=f, origin=koh_rle.ints(koh_rle.node_get(node, 'origin'), 2) or [0, 0],
                                cols=one('cols', 1), rows=one('rows', 1), startcol=one('startcol', 0),
                                action=one('action_frame', None), color=one('colorization', 0),
                                times=times))
        for c in node['children']:
            walk(c)
    walk(koh_rle.parse_tree(text(path)))
    return res


def unit_images(unit_file):
    m = re.search(r'(?is)\[images\](.*?)\[/images\]', text(os.path.join(FULL, unit_file)))
    res = {}
    for k, v in re.findall(r'(?m)^\s*(\w+)\s*=\s*([^;\r\n]*?)\s*(?:;.*)?$', m.group(1) if m else ''):
        res[k.lower()] = v
    return res


def times_of(layer):
    t, n = layer['times'], layer['rows']
    return (t + [t[-1]] * n)[:n]


def decode_index(path):
    """RLE → (индексы, альфа, палитра RGBW)."""
    d = open(path, 'rb').read()
    pal_w = {}

    def mark(pal, weight):
        pal_w['p'] = np.concatenate([pal, weight.reshape(-1, 1)], 1).astype(np.uint8)
        n = len(pal)
        idx = np.zeros((n, 3), np.uint8)
        idx[:, 0] = np.arange(n) & 0xff
        return idx
    arr, hdr = koh_rle.decode(d, mark)
    if 'p' in pal_w:
        return arr[..., 0], arr[..., 3], pal_w['p']
    # тень и RGB565 — без палитры: собираем её из цветов
    flat = (arr[..., :3] >> 3 << 3).reshape(-1, 3)
    cols, inv, cnt = np.unique(flat, axis=0, return_inverse=True, return_counts=True)
    pal = np.concatenate([cols, np.zeros((len(cols), 1), np.uint8)], 1)
    pal, m = reduce_palette(pal, cnt)
    return m[inv.reshape(-1)].reshape(arr.shape[:2]).astype(np.uint8), arr[..., 3], pal


def reduce_palette(pal, cnt, n=256):
    if len(pal) <= n:
        return pal, np.arange(len(pal))
    keep = np.sort(np.argsort(-cnt, kind='stable')[:n])
    dist = ((pal[:, None, :].astype(int) - pal[None, keep].astype(int)) ** 2).sum(2)
    return pal[keep], dist.argmin(1)


def kept_rows(layer, step):
    t = times_of(layer)
    live = [r for r in range(layer['rows']) if t[r] < 1000]
    dead = [r for r in range(layer['rows']) if t[r] >= 1000]
    every = -(-len(dead) // CORPSES) if dead else 1
    return live[::step] + dead[::every]


def load_anim(layers, step, dirs=DIRS):
    """Слои → (кадры [ряд][направление] = (индексы, альфа, ox, oy), палитра RGBW)."""
    dec = [decode_index(la['file']) for la in layers]
    if len(dec) == 1:
        idx, alpha, pal = dec[0]
        maps, pals = [None], pal
    else:
        allp = np.concatenate([d[2] for d in dec])
        cnt = np.concatenate([np.bincount(d[0][d[1] > 0].ravel(), minlength=len(d[2]))[:len(d[2])] for d in dec])
        pals, m = reduce_palette(allp, cnt)
        maps, at = [], 0
        for d in dec:
            maps.append(m[at:at + len(d[2])])
            at += len(d[2])
    base = layers[0]
    rows = kept_rows(base, step)
    frames = []
    for r in rows:
        for dr in range(dirs):
            parts = []
            for la, (idx, alpha, _), mp in zip(layers, dec, maps):
                fw, fh = idx.shape[1] // la['cols'], idx.shape[0] // la['rows']
                c = (dr * la['cols'] // dirs + la['startcol']) % la['cols'] if la['cols'] >= dirs else 0
                rr = min(r, la['rows'] - 1)
                i = idx[rr * fh:(rr + 1) * fh, c * fw:(c + 1) * fw]
                a = alpha[rr * fh:(rr + 1) * fh, c * fw:(c + 1) * fw]
                parts.append((i if mp is None else mp[i].astype(np.uint8), a, la['origin']))
            frames.append(merge(parts))
    return frames, pals, rows


def merge(parts):
    if len(parts) == 1:
        i, a, (ox, oy) = parts[0]
        return trim(i, a, -ox, -oy)
    x0 = min(-p[2][0] for p in parts)
    y0 = min(-p[2][1] for p in parts)
    x1 = max(p[0].shape[1] - p[2][0] for p in parts)
    y1 = max(p[0].shape[0] - p[2][1] for p in parts)
    idx = np.zeros((y1 - y0, x1 - x0), np.uint8)
    alp = np.zeros_like(idx)
    for i, a, (ox, oy) in parts:
        v = (slice(-oy - y0, -oy - y0 + i.shape[0]), slice(-ox - x0, -ox - x0 + i.shape[1]))
        on = a >= np.maximum(alp[v], 1)
        idx[v][on] = i[on]
        alp[v][on] = a[on]
    return trim(idx, alp, x0, y0)


def trim(i, a, ox, oy):
    ys, xs = np.nonzero(a)
    if not len(ys):
        return i[:1, :1] * 0, a[:1, :1] * 0, ox, oy
    y0, y1, x0, x1 = ys.min(), ys.max() + 1, xs.min(), xs.max() + 1
    return i[y0:y1, x0:x1], a[y0:y1, x0:x1], ox + int(x0), oy + int(y0)


def pack(frames, width):
    """Полками по убыванию высоты; одинаковые кадры — один прямоугольник."""
    uniq, ref = {}, []
    for i, a, ox, oy in frames:
        k = (i.shape, i.tobytes(), a.tobytes())
        ref.append(uniq.setdefault(k, (len(uniq), i, a))[0])
    items = sorted(uniq.values(), key=lambda t: (-t[1].shape[0], -t[1].shape[1], t[0]))
    pos, x, y, h = {}, 0, 0, 0
    for n, i, _ in items:
        fh, fw = i.shape
        if x + fw > width:
            x, y, h = 0, y + h + 1, 0
        pos[n] = (x, y, fw, fh)
        x += fw + 1
        h = max(h, fh)
    idx = np.zeros((y + h, width), np.uint8)
    alp = np.zeros_like(idx)
    for n, i, a in items:
        px, py, fw, fh = pos[n]
        idx[py:py + fh, px:px + fw] = i
        alp[py:py + fh, px:px + fw] = a
    return idx, alp, [list(pos[r]) + [f[2], f[3]] for r, f in zip(ref, frames)]


def build_sheet(name, anims, dirs=DIRS):
    """anims: имя → слои. Пишет units/<name>.png|json."""
    from PIL import Image
    px = sum(_area(la) for la in anims.values())
    step = 1
    while px / step > BUDGET:
        step += 1
    frames, meta, pals = [], {}, []
    for a, layers in anims.items():
        fr, pal, rows = load_anim(layers, step, dirs)
        t = times_of(layers[0])
        ends = rows[1:] + [len(t)]
        times = [sum(t[r:e]) for r, e in zip(rows, ends)]
        key = np.vstack([pal, np.zeros((256 - len(pal), 4), np.uint8)]).tobytes().hex()
        if key not in pals:
            pals.append(key)
        meta[a] = dict(first=len(frames), rows=len(rows), times=times, pal=pals.index(key))
        frames += fr
    big = max(f[0].shape[1] for f in frames)
    idx, alp, rects = pack(frames, max(ATLAS_W if dirs == DIRS else 512, big))
    Image.fromarray(np.dstack([idx, alp])).save(out('units/%s.png' % name), optimize=True)
    with open(out('units/%s.json' % name), 'w') as f:
        json.dump(dict(size=[idx.shape[1], idx.shape[0]], anims=meta, palettes=pals, frames=rects), f,
                  separators=(',', ':'))
    return idx.shape, step


def _area(layers):
    la = layers[0]
    d = open(la['file'], 'rb').read(18)
    w, h = int.from_bytes(d[6:10], 'little'), int.from_bytes(d[10:14], 'little')
    return w * h * DIRS // max(la['cols'], DIRS)


def projectiles():
    res = {}
    for p in sorted(os.listdir(os.path.join(FULL, 'Defs', 'Air'))):
        if not p.endswith('.def') or 'projectile' not in p:
            continue
        t = text(os.path.join(FULL, 'Defs', 'Air', p))
        one = lambda k, d: (re.findall(r'(?im)^\s*%s\s*=\s*([^\s;]+(?: [^\s;]+)*)' % k, t) or [d])[0]
        res[one('id', p)] = dict(image=one('image', ''), speed=int(one('lPixPerSec', 350)),
                                 height=int(one('lInitialHeight', 0)), radius=int(one('lExplosionRadius', 0)))
    return res


def main():
    sprites = '--no-sprites' not in sys.argv
    units = json.load(open(os.path.join(OUT, 'data', 'units.json'), encoding='utf-8'))['units']
    proj = projectiles()
    res, sheets, shared, total = {}, {}, {}, 0
    for u in units:
        uf, dt = u.get('unit_file') or {}, u.get('design_table') or {}
        if not uf.get('file'):
            continue
        raw = text(os.path.join(FULL, uf['file']))
        num = lambda k, d: (lambda m: int(m.group(1)) if m else d)(re.search(r'(?im)^\s*%s\s*=\s*(-?\d+)' % k, raw))
        images = unit_images(uf['file'])
        layers = {a: anim_layers(images[a]) for a in SHOWN if images.get(a)}
        layers = {a: v for a, v in layers.items() if v}
        if not layers:
            continue
        mounted = num('mounted', 0)
        walk = dt.get('walk_speed') or num('walk_speed', 40)
        run = dt.get('run_speed') or num('run_speed', walk * 3 // 2)
        # натиск = бег × 4/3, если скорости заданы таблицей (x:5d6030), иначе `.unit` или бег
        charge = run * 4 // 3 if dt.get('walk_speed') else num('charge_speed', run)
        rng = dt.get('range') or ([uf['minrange'], uf['maxrange']] if uf.get('maxrange') else [0, 0])
        ranged = 1 if uf.get('class') == 'CRangedUnitDef' or uf.get('projectileid') else 0
        pr = proj.get(uf.get('projectileid') or '', None) if ranged else None
        anim = {}
        for a, la in layers.items():
            t = times_of(la[0])
            act = la[0]['action']
            anim[a] = dict(ms=sum(t), hit=sum(t[:min(act, len(t))]) if act else sum(t) // 2)
        sheet = os.path.basename(uf['file']).rsplit('.', 1)[0].lower().replace(' ', '_').replace('&', '_')
        res[u['id']] = dict(
            sheet=sheet, walk=walk, run=run, charge=charge, mounted=mounted, siege=num('siege', 0),
            spacing=num('spacing', 40 if mounted else 28), form=num('battle_form', 1), form_rnd=num('form_rnd', 4),
            battle_pos=num('battle_pos', 0), hashealth=num('hashealth', 0), hp=dt.get('hp') or 0,
            ranged=ranged, min_range=rng[0] if ranged else 0, max_range=rng[1] if ranged else 0,
            dispersion=num('shootdispersion', 0) if ranged else 0, projectile=uf.get('projectileid') if ranged else None,
            shot_speed=pr['speed'] if pr else 0, shot_radius=max(pr['radius'], 16) if pr else 0,
            shots=[num('min_projectiles', 1), num('max_projectiles', 1)], anims=anim)
        same = tuple(sorted((a, v[0]['file']) for a, v in layers.items()))
        sheet = shared.setdefault(same, sheet)
        res[u['id']]['sheet'] = sheet
        if sprites and sheet not in sheets:
            sheets[sheet], step = build_sheet(sheet, layers)
            n = os.path.getsize(out('units/%s.png' % sheet)) + os.path.getsize(out('units/%s.json' % sheet))
            total += n
            print('%-24s %5dx%-5d %6d КБ%s' % (sheet, sheets[sheet][1], sheets[sheet][0], n // 1024,
                                               ' (ряды через %d)' % step if step > 1 else ''))
    if sprites:
        arrows = {k: anim_layers(proj[k]['image'])[:1] for k in ('arrow_archer', 'arrow_ballista', 'treb_projectile')}
        build_sheet('arrows', dict(arrows, hit=anim_layers('images/units/arrows/treb_groundhit.img')), 1)
        build_sheet('raft', dict(idle=anim_layers('images/units/boats/boat.img')))
    json.dump(res, open(out('data/battle_units.json'), 'w', encoding='utf-8'), ensure_ascii=False, indent=1)
    print('юнитов %d, листов %d, %.1f МБ' % (len(res), len(sheets), total / 1e6))


if __name__ == '__main__':
    main()
