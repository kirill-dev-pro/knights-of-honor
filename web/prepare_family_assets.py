#!/usr/bin/env python3
"""Ассеты королевской семьи (Q10): окно «Правящая династия», свиток семейных вестей, таблица претензий.

Отдельно от prepare_assets.py (Q3b) и prepare_court_assets.py (Q9), чтобы задачи не правили чужой файл.
Источники (read-only, gitignored): extracted/full/ (RUS 1.05), art/full/png/ (PNG-зеркало render_art).
Результат коммитится:

  ui/family/kingframe.png      рамка портрета короля и королевы 123×147 (royalfamily/kingframe.rle)
  ui/family/king_crown.png     корона наследника 56×47 (royalfamily/king_crown.rle), prince_crown.png — тусклая
  ui/family/baby.png           младенец 42×51 (royalfamily/baby.rle) — вместо портрета до совершеннолетия
  ui/family/ico_nojob.png      «без профессии» 33×33, ico_prisoner.png — 4 кадра 33×33 (в плену)
  ui/family/button.png         кнопка 324×32 (royalfamily/button.rle; 3 кадра по вертикали не нарезаны в 1.05)
  ui/family/claim_but.png      плашка «Заявить о своих правах» 849×53: кадры N/R/S по 283 (royalfamily/claim_but.rle)
  ui/family/msg_back.png       свиток вестей 514×500 (Messages/msg_back.rle), seal.png — печать
  ui/family/ill_*.png          иллюстрации вестей 212×299: born_child, grown_prince, grown_princess,
                               king_killed_in_battle, king_marries, declare_war, rebel_appear, lost_castle
  data/family.json             строки RU (окно, вести семьи, претензии, подсказки), возрасты (kage.tsv),
                               таланты (king_info.ini + ui_help;05RoyalFamily.ini), титулы держав по эпохам
                               (kingdoms_<эпоха>.ini: title / king_title / queen_title) и их падежи (titles*.tsv,
                               Texts/map/kingdoms.tsv), таблица претензий Defs/Misc/claim.in2

Запуск из корня репозитория:  venv/bin/python web/prepare_family_assets.py
"""
import csv
import glob
import io
import json
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FULL = os.path.join(ROOT, 'extracted', 'full')
PNG = os.path.join(ROOT, 'art', 'full', 'png')
OUT = os.path.join(ROOT, 'web', 'assets')

PERIODS = ('800', '1000', '1200')
RF = 'Images/Screens/PlayWnd/royalfamily'
ART = {
    'kingframe': RF + '/kingframe.rle',
    'king_crown': RF + '/king_crown.rle',
    'prince_crown': RF + '/prince_crown.rle',
    'baby': RF + '/baby.rle',
    'button': RF + '/button.rle',
    'claim_but': RF + '/claim_but.rle',
    'ico_nojob': RF + '/ico_nojob.bmp',
    'ico_prisoner': RF + '/ico_prisoner.bmp',
    'msg_back': 'Images/Screens/PlayWnd/Messages/msg_back.rle',
    'seal': 'Images/Screens/PlayWnd/Messages/seal.rle',
}
ILLUSTRATIONS = ('born_child', 'grown_prince', 'grown_princess', 'king_killed_in_battle', 'king_marries',
                 'declare_war', 'rebel appear', 'lost_castle')
# строки: файл → префикс таблицы
TEXT_FILES = {
    'Texts/ui/RoyalFamilyWnd.txt': 'royalfamilywnd',
    'Texts/knights/family.ini': 'family',
    'Texts/knights/family;2.ini': 'family',
    'Texts/diplomacy/claim.ini': 'claim',
    'Texts/diplomacy/claim;2.ini': 'claim',
    'Texts/help/ui_help;05RoyalFamily.ini': 'ui_help',
    'Texts/knights/king_info.ini': 'king_info',
}
TITLE_FILES = ('Texts/knights/titles.tsv', 'Texts/knights/titles;more.tsv')


def out(rel):
    p = os.path.join(OUT, rel)
    os.makedirs(os.path.dirname(p), exist_ok=True)
    return p


def read_text(path):
    raw = open(path, 'rb').read()
    if raw[:2] in (b'\xff\xfe', b'\xfe\xff'):
        return raw.decode('utf-16')
    try:
        return raw.decode('utf-8')
    except UnicodeDecodeError:
        return raw.decode('cp1251')


def ini_sections(text):
    """[ключ] → варианты строки. `1 = текст` (ini) или голые строки (txt). Комментарий — строка с `;` в начале
    (внутри текста `;` не режем)."""
    res, cur = {}, None
    for ln in text.splitlines():
        s = ln.strip()
        if not s or s.startswith(';'):
            continue
        m = re.match(r'^\[(.+)\]$', s)
        if m:
            cur = m.group(1).strip().lower()
            res.setdefault(cur, [])
            continue
        if cur is None:
            continue
        m = re.match(r'^\d+\s*=\s*(.*)$', s)
        res[cur].append((m.group(1) if m else s).strip())
    return {k: v for k, v in res.items() if v}


def tsv_forms(path):
    rows = list(csv.reader(io.StringIO(read_text(path)), delimiter='\t'))
    head = [x.strip().lstrip('\ufeff') for x in rows[0]]
    res = {}
    for r in rows[1:]:
        if not r or not r[0].strip() or r[0].strip() == 'default':
            continue
        res[r[0].strip()] = {head[i]: c.strip() for i, c in enumerate(r) if 0 < i < len(head) and c.strip()}
    return res


def in2_blocks(text):
    """Вложенные [секция]…[/секция] → dict; `ключ = значение` → int, если число."""
    root = {}
    stack = [root]
    for ln in text.splitlines():
        s = ln.split(';', 1)[0].strip()
        if not s:
            continue
        m = re.match(r'^\[(/?)([^\]]+)\]$', s)
        if m:
            if m.group(1):
                stack.pop()
            else:
                node = {}
                stack[-1][m.group(2).strip().lower()] = node
                stack.append(node)
            continue
        if '=' in s:
            k, v = (x.strip() for x in s.split('=', 1))
            stack[-1][k.lower()] = int(v) if re.match(r'^-?\d+$', v) else v
    return root


def build_claims():
    """claim.in2 → {ai|player: {war|peace|nap|alliance: {pairs…, chance}}}. Пара — действие (`war`/`peace`)
    и прибавка к отношениям; отсутствующая пара — ничего."""
    src = in2_blocks(read_text(os.path.join(FULL, 'Defs', 'Misc', 'claim.in2')))
    res = {}
    for side, key in (('ai', 'ai_claims'), ('player', 'player_claims')):
        res[side] = {}
        for stance, row in src[key].items():
            r = {'chance': row.get('chance', 0)}
            for pair in ('player_yes', 'player_no', 'ai_yes', 'ai_no'):
                p = row.get(pair, {})
                act = 'war' if p.get('war') else 'peace' if p.get('peace') else None
                r[pair] = {'action': act, 'relation': p.get('relation', 0)}
            res[side][stance] = r
    return res


def build_titles():
    """Титулы держав по эпохам: ключ державы (нижний регистр) → title/king/queen (ключи titles.tsv)."""
    res = {}
    for period in PERIODS:
        text = read_text(os.path.join(FULL, 'Maps', 'Europe', 'map', 'kingdoms_%s.ini' % period))
        cur, m = None, {}
        for ln in text.splitlines():
            s = ln.split(';', 1)[0].strip()
            if re.match(r'^\[\d+\]$', s):
                cur = {}
                continue
            if cur is None or '=' not in s:
                continue
            k, v = (x.strip() for x in s.split('=', 1))
            cur[k.lower()] = v
            if k.lower() == 'name':
                m[v.lower()] = cur
        res[period] = {
            k: {'title': v.get('title', 'Kingdom'), 'king': v.get('king_title', 'King'),
                'queen': v.get('queen_title', 'Queen')}
            for k, v in sorted(m.items())
            if any(x in v for x in ('title', 'king_title', 'queen_title'))
        }
    return res


def build_json():
    texts = {}
    for rel, table in TEXT_FILES.items():
        for k, v in ini_sections(read_text(os.path.join(FULL, rel))).items():
            texts['%s;%s' % (table, k)] = v
    ages = tsv_forms(os.path.join(FULL, 'Texts', 'knights', 'kage.tsv'))
    title_forms = {}
    for rel in TITLE_FILES:
        for k, v in tsv_forms(os.path.join(FULL, rel)).items():
            title_forms[k.lower()] = v
    kinghood = {k.lower(): v for k, v in tsv_forms(os.path.join(FULL, 'Texts', 'map', 'kingdoms.tsv')).items()}
    talents = []
    for i in range(1, 6):
        talents.append({
            'name': texts['king_info;ks_%d' % i][0],
            'tip': texts['ui_help;btn_rfw_skill_%d' % i][0],
            'descr': texts['ui_help;btn_rfw_skill_%d_d' % i][0],
        })
    return {
        '_source': 'web/prepare_family_assets.py: Texts/ui/RoyalFamilyWnd.txt, Texts/knights/family*.ini, '
                   'Texts/diplomacy/claim*.ini, Texts/help/ui_help;05RoyalFamily.ini, Texts/knights/kage.tsv, '
                   'king_info.ini, titles*.tsv, Texts/map/kingdoms.tsv, Maps/Europe/map/kingdoms_<эпоха>.ini, '
                   'Defs/Misc/claim.in2 (RUS 1.05)',
        'texts': texts,
        'ages': [ages['age%d' % i] for i in range(8)],
        'talents': talents,
        'titles': build_titles(),
        'title_forms': title_forms,
        'kinghood': kinghood,
        'claims': build_claims(),
    }


def build_art():
    from PIL import Image
    for key, rel in ART.items():
        im = Image.open(os.path.join(PNG, rel + '.png')).convert('RGBA')
        if rel.endswith('.bmp'):
            # BMP 1.05: прозрачность — пурпур 255,0,255
            px = im.load()
            for y in range(im.height):
                for x in range(im.width):
                    r, g, b, _ = px[x, y]
                    if (r, g, b) == (255, 0, 255):
                        px[x, y] = (0, 0, 0, 0)
        im.save(out('ui/family/%s.png' % key), optimize=True)
    for name in ILLUSTRATIONS:
        src = os.path.join(PNG, 'Images/Screens/PlayWnd/Messages/Illustrations/%s.bmp.png' % name)
        im = Image.open(src).convert('RGB')
        im = im.quantize(colors=256, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE)
        im.save(out('ui/family/ill_%s.png' % name.replace(' ', '_')), optimize=True)


def main():
    data = build_json()
    with open(out('data/family.json'), 'w', encoding='utf-8') as f:
        json.dump(data, f, ensure_ascii=False, separators=(',', ':'), sort_keys=True)
    build_art()
    size = sum(os.path.getsize(p) for p in glob.glob(os.path.join(OUT, 'ui', 'family', '*.png')))
    print('family.json: %d строк, %d титулов, эпох %d; ui/family: %d файлов, %.0f КБ' % (
        len(data['texts']), len(data['title_forms']), len(data['titles']),
        len(glob.glob(os.path.join(OUT, 'ui', 'family', '*.png'))), size / 1024))


if __name__ == '__main__':
    sys.exit(main())
