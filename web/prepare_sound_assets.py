#!/usr/bin/env python3
"""Звук (Q24): музыка по состояниям, эффекты, голоса шести групп → web/assets/sound + data/sounds.json.

Отдельно от остальных prepare_*.py (параллельные задачи не правят один файл). Источники (read-only,
gitignored): extracted/full/ (RUS 1.05, Q2) — каталоги `Sounds/` (79 МБ), `Voice/` (161 МБ) и
`Defs/Sounds/`. Результат коммитится:

  data/sounds.json   `Defs/Sounds/sounds.in2` — текстовый INI (4 строки, не бинарь): `[music]` menu / world /
                     battle → каталоги `sounds/music/<state>`, трек — случайный файл каталога; `channels.ini` —
                     `[number]` число одновременных голосов по каналам (interface 2, work 2, attacks 4, army 3,
                     feedback 2, nature 2, voice 1); `Sounds/struct/*/*.in2` — `CIniSoundDef` (волны с весами
                     `prob`, пауза `times = min,max` мс); `Voice/BIS/BIS.in2` — вступление к бою
                     ([Attacker]/[Defender] → ситуация → `order` и части ES1/ES2/PS1/PS2/CS/WL/TW → k/r/f/l/p →
                     `snd` каталог + `txt`); остальное — по каталогам.
  sound/music/<state>/*.ogg     18 треков, Vorbis ≈ 75 кбит/с стерео (исходник ≈ 160)
  sound/sfx/<каталог>/*.ogg     .wav → Vorbis (интерфейс, природа, армии, отряды, постройки, деревья)
  sound/voice/<банк>.vbank      голоса моно 22 кГц ≈ 36 кбит/с (исходник ≈ 60), упакованные в банки: заголовки
                     Vorbis у всех клипов байт в байт одинаковы (≈ 3,4 КБ — 42 % веса коротких реплик), банк —
                     заголовок один раз + аудиостраницы клипов подряд (serial 0x4B6F4824, CRC пересчитан);
                     клип = заголовок + его страницы (`banks` в sounds.json: смещения), 27 МБ вместо 41:
      confirm     подтверждения отрядов (Confirmation/squads, без «(unused)»)
      knights     рыцари (Personalities/<N>/<профессия>/<событие>) — только голоса PERSONALITIES
      commentary  комментатор боя (battle commentary/<событие>/<N>) — те же голоса (это голос маршала)
      herald      вестник (Messages/<событие>)
      bis         вступление к бою (BIS)
      mentor      наставник (tutorial/mentor) — первые страницы глав (MENTOR_PAGES)

Пережатие — libsndfile (pip `soundfile`, Vorbis): в ffmpeg 9 из brew нет libvorbis, а Opus Bevy (rodio/lewton)
не декодирует. Имена файлов — латиница без пробелов (`slug`).

Запуск из корня репозитория:  venv/bin/python -I web/prepare_sound_assets.py [--full PATH] [--jobs N]
"""
import argparse
import json
import os
import re
import shutil
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor

import numpy as np
import soundfile as sf

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, 'web', 'assets')
SOUND = os.path.join(OUT, 'sound')

# голоса рыцарей и комментатора: 15 в оригинале (по 7 МБ), берём четыре — вес диста (docs/SOUND.md)
PERSONALITIES = [1, 2, 3, 4]
# наставник: обучения в ремейке нет — только вступления глав (первая страница) для подсказок окон
MENTOR_PAGES = 1
# compression_level libsndfile для Vorbis (0 — лучшее качество, 1 — худшее)
LEVEL_MUSIC = 0.9
LEVEL_SFX = 0.7
LEVEL_VOICE = 0.85


def slug(s):
    s = s.lower().replace('&', 'and').replace("'", '')
    s = re.sub(r'[^a-z0-9.]+', '_', s).strip('_')
    return s


def read_text(path):
    with open(path, 'rb') as f:
        return f.read().decode('cp1251').replace('\r', '')


def parse_flat_ini(text):
    """`[секция]` + `ключ = значение` (sounds.in2, channels.ini)."""
    out, sec = {}, None
    for line in text.splitlines():
        line = line.split(';', 1)[0].strip()
        if not line:
            continue
        m = re.fullmatch(r'\[([^/\]][^\]]*)\]', line)
        if m:
            sec = m.group(1).strip()
            out.setdefault(sec, {})
            continue
        if '=' in line and sec is not None:
            k, v = line.split('=', 1)
            out[sec][k.strip()] = v.strip()
    return out


def parse_nested_in2(text):
    """Вложенный INI KoH: `[имя]` … `[/имя]`, внутри `ключ = значение` (BIS.in2, CIniSoundDef).
    Повторяющиеся ключи (`file = …`) собираются списком."""
    root = {}
    stack = [root]
    for line in text.splitlines():
        line = line.strip()
        if not line or line.startswith(';'):
            continue
        if line.startswith('[/'):
            if len(stack) > 1:
                stack.pop()
            continue
        m = re.fullmatch(r'\[([^\]]+)\]', line)
        if m:
            node = {}
            stack[-1][m.group(1).strip()] = node
            stack.append(node)
            continue
        if '=' in line:
            k, v = line.split('=', 1)
            k, v = k.strip(), v.strip()
            cur = stack[-1]
            if k in cur:
                cur[k] = cur[k] if isinstance(cur[k], list) else [cur[k]]
                cur[k].append(v)
            else:
                cur[k] = v
    return root


def find_ci(base, rel):
    """Путь без учёта регистра (`sounds/music/menu` → `Sounds/music/menu`)."""
    cur = base
    for part in re.split(r'[\\/]+', rel):
        if part in ('', '.'):
            continue
        if not os.path.isdir(cur):
            return None
        hit = next((e for e in os.listdir(cur) if e.lower() == part.lower()), None)
        if hit is None:
            return None
        cur = os.path.join(cur, hit)
    return cur


def audio_files(d, recursive=False):
    if not d or not os.path.isdir(d):
        return []
    if not recursive:
        return sorted(
            os.path.join(d, f) for f in os.listdir(d)
            if f.lower().endswith(('.ogg', '.wav')) and os.path.isfile(os.path.join(d, f))
        )
    out = []
    for r, _, fs in os.walk(d):
        out += [os.path.join(r, f) for f in fs if f.lower().endswith(('.ogg', '.wav'))]
    return sorted(out)


# CRC страницы Ogg: полином 0x04c11db7, без отражения, начальное 0 (таблица)
_CRC = []
for _i in range(256):
    _c = _i << 24
    for _ in range(8):
        _c = ((_c << 1) ^ 0x04C11DB7) if _c & 0x80000000 else (_c << 1)
        _c &= 0xFFFFFFFF
    _CRC.append(_c)


def ogg_crc_fast(data):
    crc = 0
    for b in data:
        crc = ((crc << 8) & 0xFFFFFFFF) ^ _CRC[((crc >> 24) ^ b) & 0xFF]
    return crc


# серийный номер потока у всех страниц банка (заголовок одного клипа + звук другого = один поток)
BANK_SERIAL = 0x4B6F4824


def ogg_pages(b):
    """Страницы Ogg: (байты страницы с серийным BANK_SERIAL и пересчитанным CRC, гранула)."""
    out, i = [], 0
    while i < len(b):
        if b[i:i + 4] != b'OggS':
            raise ValueError(f'не Ogg на {i}')
        nseg = b[i + 26]
        size = 27 + nseg + sum(b[i + 27:i + 27 + nseg])
        page = bytearray(b[i:i + size])
        page[14:18] = BANK_SERIAL.to_bytes(4, 'little')
        page[22:26] = b'\0\0\0\0'
        page[22:26] = ogg_crc_fast(page).to_bytes(4, 'little')
        out.append((bytes(page), int.from_bytes(b[i + 6:i + 14], 'little', signed=True)))
        i += size
    return out


class Encoder:
    """Очередь пережатия: (источник, выход, уровень, моно 22 кГц?) → параллельно в потоках.

    Голоса — в банки (`*.vbank`): у всех клипов Vorbis моно 22 кГц одного уровня заголовки (id, комментарий,
    кодбуки ≈ 3,4 КБ) байт-в-байт одинаковы, поэтому банк = страницы заголовка один раз + звуковые страницы
    клипов подряд; клип в игре = заголовок + его страницы (`src/data/sounds.rs`, `Bank::clip`)."""

    def __init__(self):
        self.jobs = []
        self.seen = {}
        self.banks = {}

    def add(self, src, rel_out, level, voice):
        rel_out = rel_out.replace(os.sep, '/')
        if rel_out in self.seen:
            # одно имя у двух исходников — добавим индекс
            stem, ext = os.path.splitext(rel_out)
            n = 2
            while f'{stem}_{n}{ext}' in self.seen:
                n += 1
            rel_out = f'{stem}_{n}{ext}'
        self.seen[rel_out] = src
        self.jobs.append((src, rel_out, level, voice))
        return 'sound/' + rel_out

    def add_voice(self, src, bank):
        """Клип голоса в банк `bank` → ссылка `bank:индекс`."""
        clips = self.banks.setdefault(bank, [])
        rel = f'.tmp/{bank}/{len(clips)}.ogg'
        self.add(src, rel, LEVEL_VOICE, True)
        clips.append(rel)
        return f'{bank}:{len(clips) - 1}'

    def run(self, jobs):
        def one(job):
            src, rel, level, voice = job
            dst = os.path.join(SOUND, rel)
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            probe = subprocess.run(
                ['ffprobe', '-v', 'error', '-show_entries', 'stream=sample_rate,channels', '-of', 'csv=p=0', src],
                capture_output=True, text=True, check=True,
            ).stdout.strip().split('\n')[0].split(',')
            sr, ch = int(probe[0]), int(probe[1])
            if voice:
                sr, ch = 22050, 1
            pcm = subprocess.run(
                ['ffmpeg', '-v', 'error', '-i', src, '-ar', str(sr), '-ac', str(ch), '-f', 'f32le', '-'],
                capture_output=True, check=True,
            ).stdout
            data = np.frombuffer(pcm, dtype='<f4').reshape(-1, ch)
            # libsndfile падает на больших блоках Vorbis — пишем кусками
            with sf.SoundFile(dst, 'w', sr, ch, format='OGG', subtype='VORBIS', compression_level=level) as f:
                for i in range(0, len(data), 8192):
                    f.write(data[i:i + 8192])
            return os.path.getsize(dst)

        with ThreadPoolExecutor(jobs) as ex:
            list(ex.map(one, self.jobs))
        return self.pack()

    def pack(self):
        """Банки голосов: `voice/<bank>.vbank` + индекс {path, header, clips: [[смещение, длина]]}."""
        index = {}
        header_ref = None
        for bank, clips in sorted(self.banks.items()):
            out = bytearray()
            spans = []
            for n, rel in enumerate(clips):
                with open(os.path.join(SOUND, rel), 'rb') as f:
                    pages = ogg_pages(f.read())
                # заголовок: страницы с гранулой 0 в начале (id + комментарий/кодбуки)
                k = 0
                while k < len(pages) and pages[k][1] == 0:
                    k += 1
                head = b''.join(p for p, _ in pages[:k])
                if header_ref is None:
                    header_ref = head
                if head != header_ref:
                    raise ValueError(f'{rel}: заголовок Vorbis отличается — банк невозможен')
                if n == 0:
                    out += head
                body = b''.join(p for p, _ in pages[k:])
                spans.append([len(out), len(body)])
                out += body
            path = f'voice/{bank}.vbank'
            dst = os.path.join(SOUND, path)
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            with open(dst, 'wb') as f:
                f.write(out)
            index[bank] = {'path': 'sound/' + path, 'header': len(header_ref), 'clips': spans}
        shutil.rmtree(os.path.join(SOUND, '.tmp'), ignore_errors=True)
        self.bank_index = index
        total = 0
        for r, _, fs in os.walk(SOUND):
            total += sum(os.path.getsize(os.path.join(r, f)) for f in fs)
        return total


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--full', default=os.environ.get('KOH_FULL') or os.path.join(ROOT, 'extracted', 'full'))
    ap.add_argument('--jobs', type=int, default=os.cpu_count() or 4)
    args = ap.parse_args()
    full = args.full
    if not os.path.isdir(os.path.join(full, 'Sounds')):
        sys.exit(f'нет {full}/Sounds — укажите --full путь к extracted/full')

    if os.path.isdir(SOUND):
        shutil.rmtree(SOUND)
    enc = Encoder()
    cat = {'source': 'KoH 1.05 RUS: Defs/Sounds/sounds.in2, channels.ini, Sounds/, Voice/ (web/prepare_sound_assets.py)'}

    # --- музыка: sounds.in2 [music] state = каталог
    sounds_in2 = parse_flat_ini(read_text(os.path.join(full, 'Defs', 'Sounds', 'sounds.in2')))
    cat['sounds_in2'] = sounds_in2
    music = {}
    for state, rel in sounds_in2.get('music', {}).items():
        tracks = []
        for f in audio_files(find_ci(full, rel)):
            name = os.path.splitext(os.path.basename(f))[0]
            title = re.sub(r'^\d+\s*-\s*', '', name)
            path = enc.add(f, f'music/{state}/{slug(name)}.ogg', LEVEL_MUSIC, False)
            tracks.append({'path': path, 'title': title})
        music[state] = tracks
    cat['music'] = music

    # --- каналы
    channels = parse_flat_ini(read_text(os.path.join(full, 'Defs', 'Sounds', 'channels.ini')))
    cat['channels'] = {k: int(v) for k, v in channels.get('number', {}).items()}

    # --- эффекты: каждый каталог Sounds/* (кроме music) с файлами — ключ «путь в slug»
    sfx = {}
    loops = {}
    sroot = os.path.join(full, 'Sounds')
    for r, dirs, fs in os.walk(sroot):
        dirs.sort()
        rel = os.path.relpath(r, sroot)
        if rel.split(os.sep)[0].lower() == 'music':
            continue
        key = '/'.join(slug(p) for p in rel.split(os.sep))
        files = audio_files(r)
        if files:
            sfx[key] = [enc.add(f, f'sfx/{key}/{slug(os.path.splitext(os.path.basename(f))[0])}.ogg', LEVEL_SFX, False)
                        for f in files]
        for f in fs:
            if not f.lower().endswith('.in2'):
                continue
            obj = parse_nested_in2(read_text(os.path.join(r, f))).get('object', {})
            if obj.get('class') != 'CIniSoundDef':
                continue
            waves = [v for k, v in sorted(obj.items()) if k.startswith('wave_') and isinstance(v, dict)]
            files_, probs = [], []
            for w in waves:
                src = os.path.join(r, w.get('file', '').lstrip('./'))
                if not os.path.isfile(src):
                    continue
                p = f'sound/sfx/{key}/{slug(os.path.splitext(os.path.basename(src))[0])}.ogg'
                files_.append(p)
                probs.append(int(w.get('prob', '100')))
            if files_:
                lo, hi = (int(x) for x in obj.get('times', '5000,20000').split(','))
                loops[f'{key}/{slug(os.path.splitext(f)[0])}'] = {'files': files_, 'probs': probs, 'times': [lo, hi]}
    cat['sfx'] = sfx
    cat['loops'] = loops

    # --- звуки отрядов: `.unit` [sounds] (die / fight / shoot / sq_march / sq_run / sq_charge / sq_melee_fight)
    with open(os.path.join(OUT, 'data', 'units.json'), encoding='utf-8') as f:
        units = json.load(f)['units']
    unit_sfx = {}
    for u in units:
        uf = (u.get('unit_file') or {}).get('file')
        path = find_ci(full, uf) if uf else None
        if not path:
            continue
        tree = parse_nested_in2(read_text(path))
        snd = tree.get('object', tree).get('sounds', {})
        keys = {}
        for k, v in snd.items():
            if not isinstance(v, str) or not v:
                continue
            rel = re.sub(r'^sounds[\\/]', '', v.strip().strip('/'), flags=re.I)
            d = find_ci(sroot, rel)
            if d:
                key = '/'.join(slug(p) for p in os.path.relpath(d, sroot).split(os.sep))
                if key in sfx:
                    keys[k] = key
        if keys:
            unit_sfx[u['id']] = keys
    cat['unit_sfx'] = unit_sfx

    vroot = os.path.join(full, 'Voice')

    # --- подтверждения отрядов
    confirm = {}
    croot = os.path.join(vroot, 'Confirmation', 'squads')
    for squad in sorted(os.listdir(croot)):
        sd = os.path.join(croot, squad)
        if not os.path.isdir(sd):
            continue
        acks = {}
        for ack in sorted(os.listdir(sd)):
            ad = os.path.join(sd, ack)
            if ack.startswith('(') or not os.path.isdir(ad):
                continue
            files = audio_files(ad)
            if files:
                acks[ack] = [enc.add_voice(f, f'confirm/{slug(squad)}') for f in files]
        confirm[squad] = acks
    cat['confirm'] = confirm
    # голос отряда — колонка `Voice` в `Defs/Units/Military/Units.txt` (имя каталога подтверждений)
    rows = [r.split('\t') for r in read_text(os.path.join(full, 'Defs', 'Units', 'Military', 'Units.txt')).splitlines()]
    col = [c.strip().lower() for c in rows[0]].index('voice')
    by_lower = {k.lower(): k for k in confirm}
    unit_voice = {}
    for r in rows[1:]:
        if len(r) > col and r[0].strip() and r[col].strip().lower() in by_lower:
            unit_voice[r[0].strip()] = by_lower[r[col].strip().lower()]
    cat['unit_voice'] = unit_voice

    # --- рыцари (личности) и комментатор
    knights, commentary = {}, {}
    proot = os.path.join(vroot, 'Personalities')
    broot = os.path.join(vroot, 'battle commentary')
    for n in PERSONALITIES:
        roles = {}
        for role in sorted(os.listdir(os.path.join(proot, str(n)))):
            rd = os.path.join(proot, str(n), role)
            if not os.path.isdir(rd):
                continue
            evs = {}
            for ev in sorted(os.listdir(rd)):
                files = audio_files(os.path.join(rd, ev))
                if files:
                    evs[ev] = [enc.add_voice(f, f'knights/{n}') for f in files]
            roles[role] = evs
        knights[str(n)] = roles
        evs = {}
        for ev in sorted(os.listdir(broot)):
            files = audio_files(os.path.join(broot, ev, str(n)))
            if files:
                evs[ev] = [enc.add_voice(f, f'commentary/{n}') for f in files]
        commentary[str(n)] = evs
    cat['personalities'] = PERSONALITIES
    cat['knights'] = knights
    cat['commentary'] = commentary
    cat['commentary_events'] = sorted(e for e in os.listdir(broot) if os.path.isdir(os.path.join(broot, e)))

    # --- вестник
    herald = {}
    mroot = os.path.join(vroot, 'Messages')
    for ev in sorted(os.listdir(mroot)):
        files = audio_files(os.path.join(mroot, ev))
        if files:
            herald[ev] = [enc.add_voice(f, 'herald') for f in files]
    cat['herald'] = herald

    # --- вступление к бою (BIS.in2)
    bis_root = os.path.join(vroot, 'BIS')
    tree = parse_nested_in2(read_text(os.path.join(bis_root, 'BIS.in2')))
    bis = {}
    bis_files = {}

    def resolve(snd):
        if not snd:
            return []
        d = find_ci(bis_root, snd)
        out = []
        for f in audio_files(d):
            rel = os.path.relpath(f, bis_root)
            if rel not in bis_files:
                bis_files[rel] = enc.add_voice(f, 'bis')
            out.append(bis_files[rel])
        return out

    for role, sits in tree.items():
        for sit, node in sits.items():
            if not isinstance(node, dict):
                continue
            order = [o.strip() for o in node.get('order', '').split(',') if o.strip()]
            parts = {}
            for part, pn in node.items():
                if not isinstance(pn, dict):
                    continue
                if 'snd' in pn or 'txt' in pn:
                    parts[part] = {'files': resolve(pn.get('snd')), 'txt': pn.get('txt', '')}
                for who, wn in pn.items():
                    if isinstance(wn, dict):
                        parts[f'{part}/{who}'] = {'files': resolve(wn.get('snd')), 'txt': wn.get('txt', '')}
            bis[f'{role}/{sit}'] = {'order': order, 'parts': parts}
    cat['bis'] = bis

    # --- наставник: первые страницы глав
    mentor = {}
    tdir = os.path.join(vroot, 'tutorial', 'mentor')
    for f in audio_files(tdir):
        name = os.path.splitext(os.path.basename(f))[0]
        m = re.fullmatch(r'(.+?)[ -]+p(\d+)', name)
        topic, page = (m.group(1), int(m.group(2))) if m else (name, 1)
        if page > MENTOR_PAGES:
            continue
        mentor.setdefault(topic.replace('-', ' '), []).append(
            enc.add_voice(f, 'mentor'))
    cat['mentor'] = mentor

    print(f'пережатие: {len(enc.jobs)} файлов, потоков {args.jobs}…', flush=True)
    total = enc.run(args.jobs)
    cat['banks'] = enc.bank_index

    sizes = {}
    for r, _, fs in os.walk(SOUND):
        rel = os.path.relpath(r, SOUND).split(os.sep)
        key = '/'.join(rel[:2]) if rel[0] == 'voice' else rel[0]
        sizes[key] = sizes.get(key, 0) + sum(os.path.getsize(os.path.join(r, f)) for f in fs)
    cat['stats'] = {
        'files': len(enc.jobs),
        'bytes': total,
        'by_group_kb': {k: v // 1024 for k, v in sorted(sizes.items())},
        'counts': {
            'music': sum(len(v) for v in music.values()),
            'sfx': sum(len(v) for v in sfx.values()),
            'confirm': sum(len(f) for a in confirm.values() for f in a.values()),
            'knights': sum(len(f) for r in knights.values() for e in r.values() for f in e.values()),
            'commentary': sum(len(f) for e in commentary.values() for f in e.values()),
            'herald': sum(len(v) for v in herald.values()),
            'bis': len(bis_files),
            'mentor': sum(len(v) for v in mentor.values()),
        },
    }
    with open(os.path.join(OUT, 'data', 'sounds.json'), 'w', encoding='utf-8') as f:
        json.dump(cat, f, ensure_ascii=False, indent=1, sort_keys=True)
        f.write('\n')
    print(json.dumps(cat['stats'], ensure_ascii=False, indent=1))
    print(f'итого {total / 1e6:.1f} МБ → web/assets/sound, data/sounds.json')


if __name__ == '__main__':
    main()
