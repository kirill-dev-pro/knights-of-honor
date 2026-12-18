#!/usr/bin/env python3
"""Словарь EN↔RU игровых названий: английское демо против русского диска.

    python3 -I tools/names_en_ru.py extracted/demo extracted/full
            [--json-demo docs/data/json] [--json-full docs/data/json-full]
            [--out docs/data/json-full/names_en_ru.json]
            [--report "reports/Разбор Knights of Honor.md" --md-out FILE.md]

Берёт имена из JSON-таблиц, собранных defs_to_json.py (`name` у построек,
юнитов, навыков, товаров, заморских товаров, особенностей, преимуществ,
шпионских миссий, религий, талантов короля, провинций и государств), и строки
UI прямо из `Texts/` обоих деревьев (таблицы из `Texts/ui/`, `titles`,
`relig`). Ключ сопоставления — id из дефов или пара (таблица, ключ) из Texts,
так что EN и RU гарантированно описывают один объект.

С `--report` сверяет русские названия из таблиц отчёта разбора (колонка
«X (EN / RU)»; курсив в отчёте — перевод автора, а не «Игромании») с
названиями на диске и пишет markdown-таблицу расхождений.

Читает файлы деревьев только как текст; использует загрузчик Texts из
соседнего defs_to_json.py (наш код, не данные игры).
"""
import argparse
import json
import os
import re
import sys
import unicodedata
from collections import OrderedDict

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import defs_to_json as D  # noqa: E402


def load(d, f):
    with open(os.path.join(d, f), encoding='utf-8') as fh:
        return json.load(fh)


def texts(root):
    tdir = os.path.join(root, 'Texts')
    D.LEGACY_ENCODING = D.detect_legacy_encoding(tdir)
    return D.Texts(tdir)


def pairs_from_list(en_list, ru_list, key='id', field='name'):
    ru = {str(x[key]).lower(): x for x in ru_list}
    out = OrderedDict()
    for x in en_list:
        k = str(x[key])
        y = ru.get(k.lower())
        out[k] = OrderedDict([('en', x.get(field)), ('ru', y.get(field) if y else None)])
    for k, y in ru.items():
        if k not in {str(x[key]).lower() for x in en_list}:
            out[str(y[key])] = OrderedDict([('en', None), ('ru', y.get(field))])
    return out


def build(a):
    jd, jf = a.json_demo, a.json_full
    cats = OrderedDict()
    b0, b1 = load(jd, 'buildings.json'), load(jf, 'buildings.json')
    cats['buildings'] = pairs_from_list(b0['buildings'], b1['buildings'])
    u0, u1 = load(jd, 'units.json'), load(jf, 'units.json')
    cats['units'] = pairs_from_list(u0['units'], u1['units'])
    s0, s1 = load(jd, 'skills.json'), load(jf, 'skills.json')
    cats['marshal_skills'] = pairs_from_list(s0['marshal_skills'], s1['marshal_skills'])
    cats['king_skills'] = pairs_from_list(s0['king_skills'], s1['king_skills'])
    g0, g1 = load(jd, 'goods.json'), load(jf, 'goods.json')
    cats['goods'] = pairs_from_list(g0['goods'], g1['goods'])
    cats['exotics'] = pairs_from_list(g0['exotics'], g1['exotics'])
    cats['province_features'] = pairs_from_list(g0['province_features'], g1['province_features'])
    a0, a1 = load(jd, 'advantages.json'), load(jf, 'advantages.json')
    cats['advantages'] = pairs_from_list(a0['advantages'], a1['advantages'])
    p0, p1 = load(jd, 'spies.json'), load(jf, 'spies.json')
    cats['spy_actions'] = pairs_from_list(p0['actions'], p1['actions'])
    r0, r1 = load(jd, 'religion.json'), load(jf, 'religion.json')
    cats['religions'] = OrderedDict(
        (k, OrderedDict([('en', v.get('name')), ('ru', r1['modifiers'].get(k, {}).get('name'))]))
        for k, v in r0['modifiers'].items())
    k0, k1 = load(jd, 'kingdoms_provinces.json'), load(jf, 'kingdoms_provinces.json')
    cats['provinces'] = pairs_from_list(k0['realms'], k1['realms'], key='name', field='display_name')
    kd = OrderedDict()
    for per in ('800', '1000', '1200'):
        for x in k0['periods'][per]['kingdoms']:
            kd.setdefault(x['name'], OrderedDict([('en', x.get('display_name')), ('ru', None)]))
        for x in k1['periods'][per]['kingdoms']:
            kd.setdefault(x['name'], OrderedDict([('en', None), ('ru', None)]))['ru'] = x.get('display_name')
    cats['kingdoms'] = kd
    cats['periods'] = OrderedDict(
        (per, OrderedDict([('en', '%s %s' % (v['ui_name'], v['ui_date'])),
                           ('ru', '%s %s' % (k1['period_labels'][per]['ui_name'],
                                             k1['period_labels'][per]['ui_date']))]))
        for per, v in k0['period_labels'].items())
    # UI-строки прямо из Texts
    te, tr = texts(a.demo), texts(a.full)
    ui = OrderedDict()
    for table in sorted(set(te.tables) | set(tr.tables)):
        for key in sorted(set(te.tables.get(table, {})) | set(tr.tables.get(table, {}))):
            src = tr.source(table, key) or te.source(table, key) or ''
            if not (src.startswith('Texts/ui/') or table in ('titles', 'relig')):
                continue
            en, ru = te.get(table, key), tr.get(table, key)
            if (en and len(en) > 100) or (ru and len(ru) > 100):
                continue
            ui['%s;%s' % (table, key)] = OrderedDict([('en', en), ('ru', ru), ('src', src)])
    cats['ui_strings'] = ui
    # профессии рыцарей: id из econst/menu.in2 -> ключ таблицы titles
    prof = OrderedDict()
    for pid, tkey in (('marshal', 'marshal'), ('trader', 'trader'), ('cleric', 'missionary'),
                      ('farmer', 'farmer'), ('builder', 'builder'), ('spy', 'spy')):
        prof[pid] = OrderedDict([('en', te.get('titles', tkey)), ('ru', tr.get('titles', tkey)),
                                 ('src', 'titles;' + tkey)])
    cats['knight_professions'] = prof
    return cats


# --------------------------------------------------------------------------- сверка с отчётом

def norm(s):
    s = unicodedata.normalize('NFC', (s or '').strip().lower()).replace('ё', 'е')
    s = re.sub(r'<[^>]*>', '', s)          # <COST>, <PLAYERRELIGION>
    s = re.sub(r'%\d?', '', s)              # цветовая разметка %1...%
    s = re.sub(r'[«»"*.]', '', s)
    return re.sub(r'\s+', ' ', s).strip()


def similar(a, b):
    import difflib
    return difflib.SequenceMatcher(None, a, b).ratio()


HEAD_CATS = [('Постройка', 'buildings'), ('Особенность', 'province_features'), ('Товар', 'goods'),
             ('Преимущество', 'advantages'), ('Состояние', 'religions'), ('Навык', 'marshal_skills'),
             ('Миссия', 'spy_actions'), ('Отряд', 'units'), ('Машина', 'units'),
             ('Профессия', 'knight_professions')]


def report_rows(path):
    rows = []
    cat = None
    for i, ln in enumerate(open(path, encoding='utf-8').read().split('\n'), 1):
        if not ln.startswith('|'):
            cat = None
            continue
        cells = [c.strip() for c in ln.strip().strip('|').split('|')]
        if '(EN / RU)' in cells[0]:
            cat = next((c for h, c in HEAD_CATS if cells[0].startswith(h)), None)
            continue
        if not cat or set(cells[0]) <= set('-: '):
            continue
        if ' / ' not in cells[0]:
            continue
        en, ru = cells[0].split(' / ', 1)
        rid = cells[1].strip('`') if len(cells) > 1 and cells[1].startswith('`') else None
        rows.append({'line': i, 'cat': cat, 'en': en.strip(), 'ru': ru.strip(), 'id': rid,
                     'italic': ru.strip().startswith('*')})
    return rows


def compare_report(cats, rows):
    out = []
    for r in rows:
        table = cats.get(r['cat'], {})
        hit = None
        if r['id'] and r['id'] in table:
            hit = (r['id'], table[r['id']])
        else:
            want = norm(r['en'])
            best = None
            for k, v in table.items():
                en = norm(v.get('en'))
                if en == want or norm(k) == want:
                    hit = (k, v)
                    break
                score = similar(en, want)
                if en.startswith(want + ' ') or want.startswith(en + ' '):
                    score = max(score, 0.9)
                if score >= 0.8 and (best is None or score > best[0]):
                    best = (score, k, v)
            if hit is None and best:
                hit = (best[1], best[2])
        disc = hit[1]['ru'] if hit else None
        a, b = norm(r['ru']), norm(disc)
        if not disc:
            status = 'нет на диске'
        elif a == b:
            status = 'совпадает'
        elif a and b and (a in b or b in a):
            status = 'близко'
        else:
            status = 'другое'
        out.append(dict(r, id=hit[0] if hit else r['id'], disc=disc, status=status))
    return out


def to_md(cmp):
    from collections import Counter
    lines = ['# Русские названия: отчёт разбора против диска «Нового Диска»', '',
             'Колонка «отчёт» — название из таблиц `reports/Разбор Knights of Honor.md` '
             '(курсив = перевод автора разбора, остальное — «Игромания» / posmotreli.su). '
             'Колонка «диск» — строка из `Texts/` русской версии 1.05 (`texts = 5.00.RUS`).', '']
    c = Counter((x['cat'], x['status']) for x in cmp)
    cats = sorted({x['cat'] for x in cmp})
    lines.append('| Категория | строк | совпадает | близко | другое | нет на диске |')
    lines.append('|---|---:|---:|---:|---:|---:|')
    for k in cats:
        n = sum(v for (a, _), v in c.items() if a == k)
        lines.append('| %s | %d | %d | %d | %d | %d |' % (k, n, c[(k, 'совпадает')], c[(k, 'близко')],
                                                       c[(k, 'другое')], c[(k, 'нет на диске')]))
    lines += ['', '## Расхождения', '',
              '| Категория | id | EN | отчёт | диск | |', '|---|---|---|---|---|---|']
    for x in cmp:
        if x['status'] == 'совпадает':
            continue
        lines.append('| %s | `%s` | %s | %s%s | %s | %s |' % (
            x['cat'], x['id'] or '', x['en'], x['ru'].strip('*'), ' (курсив)' if x['italic'] else '',
            x['disc'] or '—', x['status']))
    return '\n'.join(lines) + '\n'


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('demo')
    ap.add_argument('full')
    ap.add_argument('--json-demo', default='docs/data/json')
    ap.add_argument('--json-full', default='docs/data/json-full')
    ap.add_argument('--out', default='docs/data/json-full/names_en_ru.json')
    ap.add_argument('--report')
    ap.add_argument('--md-out')
    a = ap.parse_args()
    cats = build(a)
    res = OrderedDict([('_source', 'EN: %s + %s; RU: %s + %s' % (a.demo, a.json_demo, a.full, a.json_full)),
                       ('_counts', OrderedDict((k, len(v)) for k, v in cats.items()))])
    res.update(cats)
    if a.report:
        cmp = compare_report(cats, report_rows(a.report))
        res['report_check'] = cmp
        if a.md_out:
            with open(a.md_out, 'w', encoding='utf-8') as fh:
                fh.write(to_md(cmp))
    with open(a.out, 'w', encoding='utf-8') as fh:
        json.dump(res, fh, ensure_ascii=False, indent=1)
        fh.write('\n')
    print(json.dumps(res['_counts'], ensure_ascii=False))
    if a.report:
        from collections import Counter
        print(Counter(x['status'] for x in res['report_check']))


if __name__ == '__main__':
    main()
