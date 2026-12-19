#!/usr/bin/env python3
"""Атмосфера (Q26): частицы дождя и снега, дальний туман, морская пена, блик солнца, заставка и ролики.

Отдельно от web/prepare_assets.py (стратегическая карта Q3b), чтобы параллельные задачи не правили один
файл. Источники (read-only, gitignored): extracted/full/ (RUS 1.05, Q2). Результат коммитится:

  data/particles.json      Defs/Misc/particles.in2 — INI-текст, не бинарь: `[images]` 0…5 (капли и снежинки
                           в воздухе), `[drop_images]` 0…3 (всплески на земле и на воде) → дескрипторы
                           Images/Air/*.img (CDrawSourceImageDef: лист .bmp, cols × rows, drawmode translu
                           + drawmodepercent); плюс дальний туман `images/wv_fog.rle` (строка в KoH.exe рядом
                           с `distant_fog`), пена прибоя `Images/Ground/Waves/worldwaves.img`
                           (CUniformAnimationDef, 32 направления × 29 кадров, animtime 100 мс, через
                           `Defs/Ground/wave emitter_w.in2`), блик солнца `Images/sunshine_way.msk.world.bmp`
                           (`Defs/Terrain/World/91-sky.in2`) и переключатели графики из `prefs.in2`
  data/movies.json         ролики по порядку показа: logos/sf, logos/ea, cuts/intro, logos/bss (.bik → .webm)
  atmo/*.png               листы капель/снежинок/всплесков (ключ (0,250,0) → прозрачность), туман, пена, блик
  ui/front/title.jpg       заставка `Images/Screens/main preview.bmp` (замок, логотип, копирайт) — пока грузится игра
  movies/*.webm            VP9 + Opus (ffmpeg; Bink-звук есть у intro и bss, у sf и ea — нет)

Запуск из корня репозитория:  venv/bin/python -I web/prepare_atmosphere_assets.py [--no-movies]
"""
import json
import os
import re
import shutil
import subprocess
import sys

import numpy as np
from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, 'tools'))
import koh_rle  # noqa: E402

FULL = os.path.join(ROOT, 'extracted', 'full')
OUT = os.path.join(ROOT, 'web', 'assets')

# ключ прозрачности листов Images/Air/*.bmp (16 бит 565: 0,31·8,0 → 0,250,0 после декодера Pillow)
KEY = (0, 250, 0)

# порядок показа: кадры VM 00_intro_01…08 (Sunflowers → EA → интро с логотипом игры); BSS в той серии кадров
# между EA и интро не видна — ставим после интро, перед меню (гипотеза, docs/ATMOSPHERE.md)
MOVIES = [
    ('sf', 'Movies/logos/sf.bik', 34),
    ('ea', 'Movies/logos/ea.bik', 34),
    ('intro', 'Movies/cuts/intro.bik', 46),
    ('bss', 'Movies/logos/bss.bik', 34),
]

# переключатели «Графики» в окне настроек (prefs.in2; `particles` закомментирован в 1.05)
PREFS = ['distant_fog', 'clouds_rain', 'sea_waves', 'water_anim', 'water_light', 'cl_shades']


def find_ci(base, rel):
    """Путь без учёта регистра (в данных `images/air/…`, на диске `Images/Air/…`)."""
    cur = base
    for part in re.split(r'[\\/]+', rel):
        if part in ('', '.'):
            continue
        names = {n.lower(): n for n in os.listdir(cur)}
        if part.lower() not in names:
            raise FileNotFoundError(os.path.join(cur, part))
        cur = os.path.join(cur, names[part.lower()])
    return cur


def parse_ini(path):
    """Плоский INI: {секция: [(ключ, значение)]} в порядке файла."""
    out, sec = {}, None
    with open(path, encoding='latin-1') as f:
        for line in f:
            line = line.split(';', 1)[0].strip()
            if not line:
                continue
            m = re.match(r'^\[(.+)\]$', line)
            if m:
                sec = m.group(1).strip().lower()
                out.setdefault(sec, [])
                continue
            if '=' in line and sec is not None:
                k, v = line.split('=', 1)
                out[sec].append((k.strip().lower(), v.strip()))
    return out


def sheet(img_rel, name):
    """CDrawSourceImageDef → PNG с альфой и описание листа."""
    img_path = find_ci(FULL, img_rel)
    d = dict(parse_ini(img_path)['image'])
    bmp = find_ci(os.path.dirname(img_path), d['image'])
    a = np.array(Image.open(bmp).convert('RGB'))
    alpha = np.where(np.all(a == KEY, axis=-1), 0, 255).astype(np.uint8)
    rgba = np.dstack([a, alpha])
    rgba[alpha == 0, :3] = 0
    h, w = a.shape[:2]
    cols, rows = int(d.get('cols', 1)), int(d.get('rows', 1))
    assert w % cols == 0 and h % rows == 0, (img_rel, w, h, cols, rows)
    file = f'atmo/{name}.png'
    Image.fromarray(rgba).save(os.path.join(OUT, file), optimize=True)
    translu = d.get('drawmode', '').lower() == 'translu'
    return {
        'img': img_rel.replace('\\', '/').lower(),
        'bmp': os.path.basename(bmp),
        'file': file,
        'size': [w, h],
        'cols': cols,
        'rows': rows,
        'frame': [w // cols, h // rows],
        # drawmode translu: непрозрачность листа в процентах; без него — 100
        'opacity_pct': int(d.get('drawmodepercent', 100)) if translu else 100,
        'layer': int(d.get('layer', 0)),
    }


def rle_png(rel, file):
    rgba, hdr = koh_rle.decode_file(find_ci(FULL, rel))
    Image.fromarray(rgba).save(os.path.join(OUT, file), optimize=True)
    return hdr['width'], hdr['height']


def particles():
    src = find_ci(FULL, 'Defs/Misc/particles.in2')
    ini = parse_ini(src)
    images = []
    for k, v in ini['images']:
        name = os.path.splitext(os.path.basename(v))[0].lower()
        s = sheet(v, name)
        s['slot'] = int(k)
        s['name'] = name
        s['kind'] = 'snow' if name.startswith('snow') else 'rain'
        images.append(s)
    drops = []
    for k, v in ini['drop_images']:
        name = os.path.splitext(os.path.basename(v))[0].lower()
        s = sheet(v, name)
        s['slot'] = int(k)
        s['name'] = name
        s['on_water'] = name.endswith('_water')
        drops.append(s)

    fog_w, fog_h = rle_png('Images/wv_fog.rle', 'atmo/wv_fog.png')

    waves = dict(parse_ini(find_ci(FULL, 'Images/Ground/Waves/worldwaves.img'))['image'])
    foam_w, foam_h = rle_png('Images/Ground/Waves/worldfoam.rle', 'atmo/worldfoam.png')
    cols, rows = int(waves['cols']), int(waves['rows'])
    ox, oy = (int(x) for x in waves['origin'].split(','))

    sun = Image.open(find_ci(FULL, 'Images/sunshine_way.msk.world.bmp')).convert('L')
    sun.save(os.path.join(OUT, 'atmo/sunshine.png'), optimize=True)

    return {
        'source': 'Defs/Misc/particles.in2',
        'images': images,
        'drop_images': drops,
        'fog': {
            'source': 'images/wv_fog.rle',
            'file': 'atmo/wv_fog.png',
            'size': [fog_w, fog_h],
        },
        'foam': {
            'source': 'images/ground/waves/worldwaves.img',
            'file': 'atmo/worldfoam.png',
            'size': [foam_w, foam_h],
            'cols': cols,
            'rows': rows,
            'frame': [foam_w // cols, foam_h // rows],
            'origin': [ox, oy],
            'animtime_ms': int(waves['animtime']),
        },
        'sunshine': {
            'source': 'images/sunshine_way.msk.world.bmp',
            'file': 'atmo/sunshine.png',
            'size': list(sun.size),
        },
        'prefs': PREFS,
    }


def probe(path):
    r = subprocess.run(['ffprobe', '-v', 'error', '-show_entries',
                        'stream=codec_type,width,height:format=duration', '-of', 'json', path],
                       check=True, capture_output=True, text=True)
    j = json.loads(r.stdout)
    v = next(s for s in j['streams'] if s['codec_type'] == 'video')
    audio = any(s['codec_type'] == 'audio' for s in j['streams'])
    return v['width'], v['height'], round(float(j['format']['duration']), 2), audio


def movies(convert):
    os.makedirs(os.path.join(OUT, 'movies'), exist_ok=True)
    out = []
    for name, rel, crf in MOVIES:
        src = find_ci(FULL, rel)
        file = f'movies/{name}.webm'
        dst = os.path.join(OUT, file)
        w, h, secs, audio = probe(src)
        if convert or not os.path.exists(dst):
            if not shutil.which('ffmpeg'):
                sys.exit('нужен ffmpeg (brew install ffmpeg)')
            cmd = ['ffmpeg', '-nostdin', '-y', '-v', 'error', '-i', src,
                   '-c:v', 'libvpx-vp9', '-crf', str(crf), '-b:v', '0', '-row-mt', '1',
                   '-deadline', 'good', '-cpu-used', '4']
            cmd += ['-c:a', 'libopus', '-b:a', '80k'] if audio else ['-an']
            subprocess.run(cmd + [dst], check=True)
        out.append({
            'name': name,
            'source': rel.lower(),
            'file': file,
            'size': [w, h],
            'secs': secs,
            'audio': audio,
            'bytes': os.path.getsize(dst),
        })
    return out


def main():
    os.makedirs(os.path.join(OUT, 'atmo'), exist_ok=True)
    p = particles()
    with open(os.path.join(OUT, 'data', 'particles.json'), 'w', encoding='utf-8') as f:
        json.dump(p, f, ensure_ascii=False, indent=1)
        f.write('\n')

    title = Image.open(find_ci(FULL, 'Images/Screens/main preview.bmp')).convert('RGB')
    title.save(os.path.join(OUT, 'ui', 'front', 'title.jpg'), quality=88, optimize=True)

    m = movies('--no-movies' not in sys.argv)
    with open(os.path.join(OUT, 'data', 'movies.json'), 'w', encoding='utf-8') as f:
        json.dump({'title': 'ui/front/title.jpg', 'title_size': list(title.size), 'movies': m},
                  f, ensure_ascii=False, indent=1)
        f.write('\n')
    print('particles:', len(p['images']), 'в воздухе,', len(p['drop_images']), 'всплесков;',
          'ролики:', ', '.join(f"{x['name']} {x['bytes'] // 1024} КБ" for x in m))


if __name__ == '__main__':
    main()
