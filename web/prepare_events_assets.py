#!/usr/bin/env python3
"""Данные и арт событий (Q20): questinfo.ini, 16 unite_*.ini, RU-тексты свитков, свиток с печатью, иконки.

Отдельно от web/prepare_assets.py (его ведёт стратегическая карта Q3b) и от скриптов двора/города,
чтобы параллельные задачи не правили один файл. Источники (read-only, gitignored): extracted/full/
(RUS 1.05, Q2), art/full/png/ (PNG-зеркало render_art). Результат коммитится:

  data/events.json            15 записей questinfo.ini (порядок секций = тип движка 0…14, exe-notes §4),
                              16 unite_*.ini (условия и награды), RU-тексты свитков (Texts/quests,
                              Texts/newsf/event_unite*.ini, Texts/_DEV_/quest_*.ini — UTF-16),
                              типы держав по эпохам (kingdoms_*.ini `title`) и их падежи (Texts/map/kingdoms.tsv),
                              раскладка свитков (questevent_dlg.in2 / message_pic_dlg.in2)
  ui/events/msg_back.png      пергамент свитка 514×432 (Messages/msg_back.rle)
  ui/events/seal.png          красная восковая печать 121×129 (Messages/seal.rle)
  ui/events/icons.png         старые иконки 82×35 (quest_init, quest_run, _message, spy, battle, frame — в 1.05
                              заглушки с надписями «Quest proposal»; оставлены для справки)
  ui/events/msg_icons.png     иконки сообщений справа 1.05 (Event Icons/NEW ICONS/Messages + message.rle):
                              76×104 = верх 76×52 «прочитано», низ 76×52 с красной печатью «новое»
  ui/events/ill_<имя>.png     сепиевые иллюстрации 212×299 с мягким краем (Messages/Illustrations/*.bmp)

Запуск из корня репозитория:  venv/bin/python web/prepare_events_assets.py
"""
import glob
import json
import os
import re

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FULL = os.path.join(ROOT, 'extracted', 'full')
PNG = os.path.join(ROOT, 'art', 'full', 'png')
OUT = os.path.join(ROOT, 'web', 'assets')

PERIOD_KEYS = {'early': '800', 'high': '1000', 'late': '1200'}

# порядок секций questinfo.ini = тип CQuestEvent (exe-notes §4: 0 Plague, 1 Marriage, 2 LosingWar, 5 Dowry,
# 6 KillKing, 7 MinorityPay, 8 Revolt, 12 StopTrade, 13 UniteRegion, 14 DiplomacyShift — сходится)
# умолчания загрузчика FUN_0064ba60
DEFAULTS = dict(probability=20, check_time=1, init_time=3, running_time=15,
                gold_base=1000, gold_percent=50, piety_base=1000, piety_percent=80)

# иллюстрация свитка по событию (в 1.05 у квестов своих картинок нет — подобраны из Messages/Illustrations)
ILLUSTRATIONS = {
    'plague': 'misery',
    'marriage': 'king_marries',
    'losingwar': 'declare_war',
    'getrealm': 'lost_castle',
    'exiledknight': 'advisor bad',
    'dowry': 'king_marries',
    'killking': 'successful_spy',
    'minoritypay': 'trader',
    'revolt': 'rebel want',
    'grail': 'advisor good',
    'religionwar': 'declare_war',
    'famine': 'hunger',
    'stoptrade': 'trader',
    'unite': 'biggest_kingom',
}
# задания `CQuest` (фазы init → run → success/fail/expire); остальные — события `CQE*` с одним выбором.
# Префикс имени не годится: `CQExiledKnight` начинается с «CQE».
QUEST_CLASSES = {'CQGetRealm', 'CQExiledKnight', 'CQKillKing', 'CQGrail', 'CQReligionWar', 'CQFamine'}
ICONS = ['quest_init', 'quest_run', '_message', 'spy', 'battle', 'frame']
MSG_ICONS = ['message', 'army', 'catholic', 'dinasty', 'diplomacy', 'muslim', 'pagan', 'pravoslavie',
             'rebels_appear', 'rebels_withdrew', 'spy']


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


def strip_comment(v):
    return v.split(';', 1)[0].strip()


def ini_sections(text):
    """[name] ... — словарь секций (ключи в нижнем регистре), значения без комментариев."""
    out_, cur = {}, None
    for line in text.replace('\r', '').split('\n'):
        s = line.strip()
        if not s or s.startswith(';'):
            continue
        m = re.match(r'^\[(/?)([^\]]+)\]', s)
        if m:
            cur = None if m.group(1) else m.group(2).strip()
            if cur is not None:
                out_.setdefault(cur, {})
            continue
        if cur is None or '=' not in s:
            continue
        k, v = s.split('=', 1)
        out_[cur][k.strip().lower()] = strip_comment(v)
    return out_


def ints(v):
    m = re.match(r'^-?\d+', v.strip())
    return int(m.group(0)) if m else 0


def lst(v):
    return [x.strip() for x in v.split(',') if x.strip()]


def build_questinfo():
    text = read_text(os.path.join(FULL, 'Defs', 'Quests', 'questinfo.ini'))
    order = re.findall(r'^\s*\[(C\w+)\]', text, re.M)
    secs = ini_sections(text)
    quests = []
    for i, cls in enumerate(order):
        s = secs[cls]
        q = {'class': cls, 'type': i}
        for k, d in DEFAULTS.items():
            q[k] = ints(s[k]) if k in s else d
        # spawn_time по умолчанию: 5 у событий CQE*, 30 у заданий CQ* (загрузчик)
        q['quest'] = cls in QUEST_CLASSES
        q['spawn_time'] = ints(s['spawn_time']) if 'spawn_time' in s else (30 if q['quest'] else 5)
        ft = ints(s['first_time']) if 'first_time' in s else 0
        q['first_time'] = ft if ft else q['spawn_time']
        quests.append(q)
    return quests


def build_unite():
    res = []
    for f in sorted(glob.glob(os.path.join(FULL, 'Defs', 'Quests', 'unite_*.ini'))):
        secs = ini_sections(read_text(f))
        info, cond, ans = secs.get('info', {}), secs.get('conditions', {}), secs.get('answer_1', {})
        key = os.path.basename(f)[len('unite_'):-len('.ini')]
        rels = []
        for name, s in secs.items():
            if name.startswith('relation_'):
                rels.append({'with': s.get('with_kingdom', ''), 'delta': ints(s.get('delta', '0')),
                             'stance': ints(s['stance']) if 'stance' in s else -1})
        rel_cond = lst(cond.get('religion_is', ''))
        rel_info = lst(info.get('religion_is', ''))
        res.append({
            'key': key,
            'file': 'Defs/Quests/' + os.path.basename(f),
            'event_id': info.get('event_id', 'event_unite'),
            'affect': lst(info.get('affect', '')),
            'periods': [PERIOD_KEYS[p.lower()] for p in lst(info.get('periods', ''))],
            'calc_for': lst(info.get('calc_for_kingdoms', '')),
            'has_realms': lst(cond.get('has_realms', '')),
            'kingdoms_not_exist': lst(cond.get('kingdoms_not_exist', '')),
            'religion': rel_cond or rel_info,
            # `religion_is` в [info], а не в [conditions] (byzantia, france, germany, italy, ottomans)
            'religion_in_info': bool(rel_info and not rel_cond),
            'rename': ans.get('rename_kingdom'),
            'rename_type': ans.get('rename_kingdom_type'),
            'rename_king': ans.get('rename_king'),
            'rename_king_title': ans.get('rename_king_title'),
            'rename_queen_title': ans.get('rename_queen_title'),
            'add_gold': ints(ans.get('add_gold', '0')),
            'add_piety': ints(ans.get('add_piety', '0')),
            'add_books': ints(ans.get('add_books', '0')),
            'add_power': ints(ans.get('add_power', '0')),
            'join_realms': lst(ans.get('join_realms', '')),
            'flag': ints(ans['change_flag']) if 'change_flag' in ans else None,
            'politcolor': ints(ans['change_politcolor']) if 'change_politcolor' in ans else None,
            'relations': rels,
        })
    return res


def text_file(path):
    secs = ini_sections_ordered(read_text(path))
    t = {}
    buttons = []
    for name, val in secs:
        if name in ('title', 'msg', 'title_info', 'msg_info', 'name'):
            t[name] = val
        elif name.startswith('button_desc'):
            i = int(name[len('button_desc'):])
            while len(buttons) <= i:
                buttons.append({'text': '', 'desc': ''})
            buttons[i]['desc'] = val
        elif name.startswith('button'):
            i = int(name[len('button'):])
            while len(buttons) <= i:
                buttons.append({'text': '', 'desc': ''})
            buttons[i]['text'] = val
        else:
            t[name] = val
    if buttons:
        t['buttons'] = buttons
    return t


def ini_sections_ordered(text):
    """Секции текстов: [name] и строки `N = …` (склеиваются через пробел). Без комментариев."""
    res, cur, lines = [], None, []
    for line in text.replace('\r', '').split('\n'):
        s = line.strip()
        m = re.match(r'^\[([^\]]+)\]\s*$', s)
        if m:
            if cur is not None:
                res.append((cur, ' '.join(lines).strip()))
            cur, lines = m.group(1).strip().lower(), []
            continue
        mm = re.match(r'^\d+\s*=\s*(.*)$', s)
        if cur is not None and mm:
            lines.append(mm.group(1).strip())
    if cur is not None:
        res.append((cur, ' '.join(lines).strip()))
    return res


def build_texts():
    texts = {}
    tx = os.path.join(FULL, 'Texts')
    for f in sorted(glob.glob(os.path.join(tx, 'quests', 'event_*.ini'))):
        texts[os.path.basename(f)[:-4]] = text_file(f)
    for f in sorted(glob.glob(os.path.join(tx, 'newsf', 'event_unite*.ini'))):
        texts[os.path.basename(f)[:-4]] = text_file(f)
    for f in sorted(glob.glob(os.path.join(tx, '_DEV_', 'quest_*.ini'))):
        name = os.path.basename(f)[:-4]
        t = text_file(f)
        if name == 'quest_grail_success':
            # список реликвий — отдельно
            pass
        texts[name] = t
    # реликвии Грааля: [relics] 1…5 — построчно
    rel = read_text(os.path.join(tx, '_DEV_', 'quest_grail_success.ini')).replace('\r', '')
    m = re.search(r'\[relics\](.*)', rel, re.S)
    relics = [mm.group(1).strip() for mm in re.finditer(r'^\d+\s*=\s*(.*)$', m.group(1), re.M)] if m else []
    texts['quest_grail_success'].pop('relics', None)
    texts['relics'] = relics
    return texts


def build_kinghood():
    path = os.path.join(FULL, 'Texts', 'map', 'kingdoms.tsv')
    rows = [l.split('\t') for l in read_text(path).replace('\r', '').split('\n') if l.strip()]
    head = rows[0]
    cases = head[1:]
    res = {}
    for r in rows[1:]:
        key = r[0].strip()
        vals = [v.strip() for v in r[1:]]
        if not key or not any(vals):
            continue
        # у «Kingdom» в 1.05 лишняя колонка (дат. падеж повторён): берём последние значения как dat
        if len(vals) > len(cases):
            vals = vals[:len(cases) - 1] + [vals[-1]]
        res[key] = dict(zip(cases, vals))
    return res


def build_titles():
    res = {}
    for pk in ('800', '1000', '1200'):
        secs = ini_sections(read_text(os.path.join(FULL, 'Maps', 'Europe', 'map', f'kingdoms_{pk}.ini')))
        res[pk] = {s['name']: s['title'] for s in secs.values() if 'name' in s and 'title' in s}
    return res


def build_art():
    from PIL import Image, ImageFilter
    msgs = os.path.join(PNG, 'Images', 'Screens', 'PlayWnd', 'Messages')
    Image.open(os.path.join(msgs, 'msg_back.rle.png')).convert('RGBA').save(out('ui/events/msg_back.png'), optimize=True)
    Image.open(os.path.join(msgs, 'seal.rle.png')).convert('RGBA').save(out('ui/events/seal.png'), optimize=True)
    # иконки событий: полоса 82 × (35·n), рамка frame.rle (82×70) — последней
    icons_dir = os.path.join(PNG, 'Images', 'Screens', 'PlayWnd', 'Event Icons')
    ims = []
    for n in ICONS:
        f = os.path.join(icons_dir, n + ('.rle.png' if n == 'frame' else '.bmp.png'))
        ims.append(Image.open(f).convert('RGBA'))
    h = sum(i.size[1] for i in ims)
    sheet = Image.new('RGBA', (82, h))
    y, atlas = 0, {}
    for n, im in zip(ICONS, ims):
        sheet.paste(im, (0, y))
        atlas[n] = [0, y, im.size[0], im.size[1]]
        y += im.size[1]
    sheet.save(out('ui/events/icons.png'), optimize=True)
    # иконки сообщений 1.05: столбцом 76×104
    msg_atlas = {}
    mims = []
    for n in MSG_ICONS:
        f = os.path.join(icons_dir, 'message.rle.png') if n == 'message' else \
            os.path.join(icons_dir, 'NEW ICONS', 'Messages', n + '.rle.png')
        mims.append(Image.open(f).convert('RGBA'))
    msheet = Image.new('RGBA', (max(i.size[0] for i in mims), sum(i.size[1] for i in mims)))
    y = 0
    for n, im in zip(MSG_ICONS, mims):
        msheet.paste(im, (0, y))
        msg_atlas[n] = [0, y, im.size[0], im.size[1]]
        y += im.size[1]
    msheet.save(out('ui/events/msg_icons.png'), optimize=True)
    # иллюстрации: сепия на пергаменте — мягкий край 14 px через альфу
    ill = {}
    for ev, name in ILLUSTRATIONS.items():
        src = os.path.join(msgs, 'Illustrations', name + '.bmp.png')
        im = Image.open(src).convert('RGBA')
        w, hh = im.size
        mask = Image.new('L', (w, hh), 0)
        inner = Image.new('L', (w - 28, hh - 28), 255)
        mask.paste(inner, (14, 14))
        mask = mask.filter(ImageFilter.GaussianBlur(7))
        im.putalpha(mask)
        rel = 'ui/events/ill_' + name.replace(' ', '_') + '.png'
        im.save(out(rel), optimize=True)
        ill[ev] = rel
    return {'back': 'ui/events/msg_back.png', 'seal': 'ui/events/seal.png', 'icons': 'ui/events/icons.png',
            'icon_rects': atlas, 'msg_icons': 'ui/events/msg_icons.png', 'msg_icon_rects': msg_atlas,
            'illustrations': ill}


def build_layouts():
    """Прямоугольники свитков (x, y, w, h относительно окна 514×500)."""
    res = {}
    for name in ('questevent_dlg', 'message_pic_dlg'):
        secs = ini_sections(read_text(os.path.join(FULL, 'Defs', 'Screens', 'PlayWnd', name + '.in2')))
        res[name] = {k: [ints(x) for x in v['wndrectwh'].split(',')] for k, v in secs.items() if 'wndrectwh' in v}
    return res


def main():
    data = {
        '_source': 'Defs/Quests/questinfo.ini, Defs/Quests/unite_*.ini, Texts/quests, Texts/newsf/event_unite*.ini, '
                   'Texts/_DEV_/quest_*.ini, Texts/map/kingdoms.tsv, Maps/Europe/map/kingdoms_*.ini (RUS 1.05); '
                   'web/prepare_events_assets.py',
        'quests': build_questinfo(),
        'unite': build_unite(),
        'texts': build_texts(),
        'kinghood': build_kinghood(),
        'kingdom_titles': build_titles(),
        'layouts': build_layouts(),
        'art': build_art(),
    }
    with open(out('data/events.json'), 'w', encoding='utf-8') as f:
        json.dump(data, f, ensure_ascii=False, indent=1, sort_keys=True)
        f.write('\n')
    print('events.json:', len(data['quests']), 'quests,', len(data['unite']), 'unite,', len(data['texts']), 'texts')


if __name__ == '__main__':
    main()
