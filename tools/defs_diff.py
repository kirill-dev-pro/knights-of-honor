#!/usr/bin/env python3
"""Сравнивает два дерева данных Knights of Honor (дефы, тексты, карты).

    python3 -I tools/defs_diff.py <A> <B> [--sub Defs --sub Maps ...]
                                  [--format md|json] [--out FILE]
                                  [--max-keys N] [--max-files N]
                                  [--enc-a cp1252] [--enc-b cp1251] [--overlay]

<A> и <B> — корни распаковки (например, extracted/demo и extracted/full).
Пути сравниваются без учёта регистра (паки полной игры пишут `defs/`, демо —
`Defs/`).

Что выводится:
  * по каждой верхней папке: сколько файлов в A и в B, добавлено, удалено,
    изменено, совпало;
  * списки добавленных и удалённых файлов;
  * для каждого изменённого текстового файла — разница ключей и значений:
      - деф-файлы (`[секция]`, `ключ = значение`, вложенность `[/секция]`)
        раскладываются в плоские ключи `секция/подсекция :: ключ`; одноимённые
        секции-соседи получают суффикс `#2`, `#3`...; повторённые ключи
        склеиваются через ` | `; строки-элементы без `=` — ключ `[]`;
      - таблицы (TSV/CSV: `Units.txt`, `TrainUnits.txt`, `morale.csv`) —
        по строкам (ключ — первая ячейка) и по столбцам заголовка;
      - прочий текст — построчно (множество строк);
    комментарии `;` (строкой целиком или ` ;` после значения) отбрасываются,
    пробелы схлопываются, так что правка одного комментария не считается
    изменением; `;`, приклеенная к тексту (`units;militia`), — это ссылка на
    строку, она сохраняется;
  * бинарные файлы сравниваются байтами (размер A → B).

`--overlay`: B — мод россыпью поверх A (только изменённые файлы). Файлы,
которые есть только в A, тогда не считаются удалёнными, а попадают в счётчик
«не перекрыто».

Код возврата: 0 — деревья совпали, 1 — есть разница.

Кодировка 8-битных текстов: по умолчанию определяется по
`<корень>/Texts/settings.ini` (`texts = ...RUS` → cp1251, иначе cp1252).

Только стандартная библиотека; файлы деревьев читаются как данные, ничего из
них не импортируется и не исполняется.
"""
import argparse
import csv
import hashlib
import io
import json
import os
import re
import sys
from collections import OrderedDict, defaultdict

TEXT_EXT = {'.in2', '.ini', '.def', '.unit', '.house', '.menu', '.txt', '.tsv', '.csv',
            '.ext', '.pass', '.social', '.s', '.bat', '.cfg', '.lst', '.inc', '.dat_txt'}
SECTION_RE = re.compile(r'^\s*\[(/?)([^\]]*)\]\s*$')
KV_RE = re.compile(r'^\s*([^=]+?)\s*=\s*(.*?)\s*$')


# --------------------------------------------------------------------------- чтение

def legacy_encoding(root):
    p = find_ci(root, 'Texts/settings.ini')
    if p:
        try:
            s = open(p, 'rb').read().decode('latin-1')
            m = re.search(r'texts\s*=\s*([^\r\n]*)', s, re.I)
            if m and 'RUS' in m.group(1).upper():
                return 'cp1251'
        except OSError:
            pass
    return 'cp1252'


def find_ci(root, rel):
    cur = root
    for comp in rel.split('/'):
        try:
            names = {n.lower(): n for n in os.listdir(cur)}
        except OSError:
            return None
        if comp.lower() not in names:
            return None
        cur = os.path.join(cur, names[comp.lower()])
    return cur


def decode(raw, enc8):
    if raw[:2] in (b'\xff\xfe', b'\xfe\xff'):
        t = raw.decode('utf-16', 'replace')
    elif raw[:3] == b'\xef\xbb\xbf':
        t = raw[3:].decode('utf-8', 'replace')
    else:
        try:
            t = raw.decode('utf-8')
        except UnicodeDecodeError:
            t = raw.decode(enc8, 'replace')
    return t.replace('\r\n', '\n').replace('\r', '\n')


def is_text(path, raw):
    ext = os.path.splitext(path)[1].lower()
    if ext in TEXT_EXT:
        return True
    if raw[:2] in (b'\xff\xfe', b'\xfe\xff'):
        return True
    return False


def walk(root, subs):
    """{lower relpath: real relpath}."""
    out = {}
    tops = []
    if subs:
        for s in subs:
            p = find_ci(root, s)
            if p:
                tops.append(p)
    else:
        tops = [root]
    for top in tops:
        for r, _d, fs in os.walk(top):
            for f in fs:
                if f.startswith('_manifest') or f == '.DS_Store':
                    continue
                full = os.path.join(r, f)
                rel = os.path.relpath(full, root).replace(os.sep, '/')
                out[rel.lower()] = rel
    return out


# --------------------------------------------------------------------------- разбор

def strip_comment(line):
    s = line.strip()
    if s.startswith(';') or s.startswith('//'):
        return ''
    m = re.search(r'\s;', line)
    if m:
        return line[:m.start()].rstrip()
    return line.rstrip()


def norm_val(v):
    """Схлопывает пробелы; `a, b` и `a,b` считаются одним значением."""
    v = re.sub(r'\s+', ' ', v.strip())
    v = re.sub(r'\s*,\s*', ', ', v)
    return v.rstrip(', ').rstrip() if v.endswith(',') else v


def looks_like_def(lines):
    for ln in lines:
        b = strip_comment(ln)
        if b.strip() and SECTION_RE.match(b):
            return True
    return False


def looks_like_table(path, lines):
    ext = os.path.splitext(path)[1].lower()
    body = [ln for ln in lines if ln.strip()]
    if not body:
        return None
    if ext == '.csv':
        return ','
    tabbed = sum(1 for ln in body if '\t' in ln)
    if ext in ('.tsv', '.txt') and tabbed >= max(2, len(body) // 2):
        return '\t'
    return None


def flatten_def(text):
    """Плоский словарь 'секция/подсекция :: ключ' -> значение."""
    lines = text.split('\n')
    closed = defaultdict(int)
    for ln in lines:
        m = SECTION_RE.match(strip_comment(ln))
        if m and m.group(1) == '/':
            closed[m.group(2).strip().lower()] += 1
    flat = OrderedDict()
    # стек: [имя_с_индексом, явная?, счётчик_детей]
    stack = [['', True, defaultdict(int)]]

    def path():
        return '/'.join(s[0] for s in stack[1:])

    def put(key, val):
        k = (path() + ' :: ' + key) if len(stack) > 1 else (':: ' + key)
        if k in flat:
            flat[k] = flat[k] + ' | ' + val
        else:
            flat[k] = val

    for ln in lines:
        b = strip_comment(ln)
        if not b.strip():
            continue
        m = SECTION_RE.match(b)
        if m:
            name = m.group(2).strip()
            lname = name.lower()
            if m.group(1) == '/':
                for j in range(len(stack) - 1, 0, -1):
                    if stack[j][0].split('#')[0].lower() == lname:
                        del stack[j:]
                        break
                continue
            explicit = closed[lname] > 0
            while len(stack) > 1 and not stack[-1][1]:
                stack.pop()
            parent = stack[-1]
            parent[2][lname] += 1
            n = parent[2][lname]
            label = lname if n == 1 else '%s#%d' % (lname, n)
            stack.append([label, explicit, defaultdict(int)])
            # пустая секция тоже значима
            k = path() + ' :: '
            flat.setdefault(k + '[section]', '')
            continue
        m = KV_RE.match(b)
        if m:
            put(m.group(1).strip().lower(), norm_val(m.group(2)))
        else:
            put('[]', norm_val(b))
    return flat


def flatten_table(text, delim):
    rows = [r for r in csv.reader(io.StringIO(text), delimiter=delim)]
    rows = [[c.strip() for c in r] for r in rows]
    rows = [r for r in rows if any(c for c in r)]
    if not rows:
        return OrderedDict()
    header = rows[0]
    cols = []
    seen = defaultdict(int)
    for i, h in enumerate(header):
        h = h or 'col%d' % (i + 1)
        seen[h.lower()] += 1
        cols.append(h if seen[h.lower()] == 1 else '%s#%d' % (h, seen[h.lower()]))
    flat = OrderedDict()
    keyseen = defaultdict(int)
    for r in rows[1:]:
        key = r[0] if r and r[0] else '(пусто)'
        keyseen[key.lower()] += 1
        rk = key if keyseen[key.lower()] == 1 else '%s#%d' % (key, keyseen[key.lower()])
        for i, c in enumerate(r[1:], 1):
            col = cols[i] if i < len(cols) else 'col%d' % (i + 1)
            if c:
                flat['%s :: %s' % (rk, col)] = norm_val(c)
        flat.setdefault('%s :: [row]' % rk, '')
    return flat


def flatten_lines(text):
    flat = OrderedDict()
    seen = defaultdict(int)
    for ln in text.split('\n'):
        b = strip_comment(ln)
        if not b.strip():
            continue
        v = norm_val(b)
        seen[v] += 1
        flat['line :: %s%s' % (v, '' if seen[v] == 1 else ' #%d' % seen[v])] = ''
    return flat


def flatten(path, text):
    lines = text.split('\n')
    if looks_like_def(lines):
        return 'def', flatten_def(text)
    d = looks_like_table(path, lines)
    if d:
        return 'table', flatten_table(text, d)
    return 'lines', flatten_lines(text)


def diff_flat(fa, fb):
    la = {k.lower(): k for k in fa}
    lb = {k.lower(): k for k in fb}
    added = [(lb[k], fb[lb[k]]) for k in lb if k not in la]
    removed = [(la[k], fa[la[k]]) for k in la if k not in lb]
    changed = []
    for k in la:
        if k in lb:
            va, vb = fa[la[k]], fb[lb[k]]
            if va != vb:
                changed.append((lb[k], va, vb))
    return added, removed, changed


# --------------------------------------------------------------------------- сравнение

def compare(a, b, subs, enc_a, enc_b, overlay=False):
    wa, wb = walk(a, subs), walk(b, subs)
    res = {'a': a, 'b': b, 'enc_a': enc_a, 'enc_b': enc_b, 'subs': subs or [],
           'overlay': overlay, 'added': [], 'removed': [], 'changed': [], 'identical': 0,
           'not_overridden': 0, 'by_top': {}}
    tops = defaultdict(lambda: {'a': 0, 'b': 0, 'added': 0, 'removed': 0,
                                'changed': 0, 'identical': 0, 'changed_comments_only': 0})
    top_name = {}

    def top(rel):
        t = rel.split('/')[0]
        return top_name.setdefault(t.lower(), t)

    for k, rel in wa.items():
        tops[top(rel)]['a'] += 1
    for k, rel in wb.items():
        tops[top(rel)]['b'] += 1
    for k in sorted(set(wa) | set(wb)):
        if k not in wa:
            res['added'].append(wb[k])
            tops[top(wb[k])]['added'] += 1
            continue
        if k not in wb:
            if overlay:
                # B — оверлей (мод из россыпи файлов поверх паков): файл A просто не перекрыт
                res['not_overridden'] += 1
                continue
            res['removed'].append(wa[k])
            tops[top(wa[k])]['removed'] += 1
            continue
        pa, pb = os.path.join(a, wa[k]), os.path.join(b, wb[k])
        ra, rb = open(pa, 'rb').read(), open(pb, 'rb').read()
        t = top(wa[k])
        if ra == rb:
            res['identical'] += 1
            tops[t]['identical'] += 1
            continue
        rec = {'path': wb[k], 'size_a': len(ra), 'size_b': len(rb)}
        if is_text(wa[k], ra) and is_text(wb[k], rb):
            ta, tb = decode(ra, enc_a), decode(rb, enc_b)
            kind_a, fa = flatten(wa[k], ta)
            kind_b, fb = flatten(wb[k], tb)
            added, removed, changed = diff_flat(fa, fb)
            rec.update({'kind': kind_b if kind_a == kind_b else '%s->%s' % (kind_a, kind_b),
                        'keys_a': len(fa), 'keys_b': len(fb),
                        'added': added, 'removed': removed, 'changed': changed})
            if not (added or removed or changed):
                rec['comments_or_format_only'] = True
                tops[t]['changed_comments_only'] += 1
        else:
            rec['kind'] = 'binary'
            rec['md5_a'] = hashlib.md5(ra).hexdigest()
            rec['md5_b'] = hashlib.md5(rb).hexdigest()
        res['changed'].append(rec)
        tops[t]['changed'] += 1
    res['by_top'] = OrderedDict(sorted(tops.items(), key=lambda kv: kv[0].lower()))
    return res


# --------------------------------------------------------------------------- вывод

def md_escape(s):
    s = str(s).replace('|', '\\|').replace('\n', ' ')
    return s if len(s) <= 160 else s[:157] + '...'


def to_markdown(res, max_keys, max_files):
    out = []
    w = out.append
    w('# Дифф деревьев: `%s` → `%s`\n' % (res['a'], res['b']))
    if res['subs']:
        w('Папки: %s.\n' % ', '.join('`%s`' % s for s in res['subs']))
    w('Кодировка 8-битных текстов: A — %s, B — %s.\n' % (res['enc_a'], res['enc_b']))
    if res.get('overlay'):
        w('Режим оверлея: B перекрывает A частично; %d файлов A не перекрыты (не считаются удалёнными).\n'
          % res['not_overridden'])
    w('| Папка | файлов A | файлов B | добавлено | удалено | изменено | (из них только комментарии) | совпало |')
    w('|---|---:|---:|---:|---:|---:|---:|---:|')
    tot = defaultdict(int)
    for t, c in res['by_top'].items():
        w('| `%s` | %d | %d | %d | %d | %d | %d | %d |' % (t, c['a'], c['b'], c['added'], c['removed'],
                                                       c['changed'], c['changed_comments_only'], c['identical']))
        for k, v in c.items():
            tot[k] += v
    w('| **всего** | %d | %d | %d | %d | %d | %d | %d |\n' % (tot['a'], tot['b'], tot['added'], tot['removed'],
                                                            tot['changed'], tot['changed_comments_only'],
                                                            tot['identical']))

    def file_list(title, items):
        w('## %s (%d)\n' % (title, len(items)))
        if not items:
            w('—\n')
            return
        by_dir = defaultdict(list)
        for p in items:
            by_dir[os.path.dirname(p)].append(os.path.basename(p))
        shown = 0
        for d in sorted(by_dir, key=str.lower):
            names = sorted(by_dir[d], key=str.lower)
            if shown >= max_files:
                w('- … ещё %d папок' % (len(by_dir) - shown))
                break
            if len(names) > 12:
                w('- `%s/` — %d файлов: %s, …' % (d, len(names), ', '.join('`%s`' % n for n in names[:8])))
            else:
                w('- `%s/` — %s' % (d, ', '.join('`%s`' % n for n in names)))
            shown += 1
        w('')

    file_list('Добавлены в B', res['added'])
    file_list('Удалены в B', res['removed'])
    w('## Изменённые файлы (%d)\n' % len(res['changed']))
    for rec in res['changed']:
        if rec.get('kind') == 'binary':
            w('### `%s` (бинарный: %d → %d байт)\n' % (rec['path'], rec['size_a'], rec['size_b']))
            continue
        if rec.get('comments_or_format_only'):
            w('### `%s` — только комментарии/форматирование\n' % rec['path'])
            continue
        w('### `%s` (%s; ключей %d → %d; +%d −%d ~%d)\n' % (
            rec['path'], rec['kind'], rec['keys_a'], rec['keys_b'],
            len(rec['added']), len(rec['removed']), len(rec['changed'])))
        rows = [('~', k, va, vb) for k, va, vb in rec['changed']]
        rows += [('+', k, '', v) for k, v in rec['added']]
        rows += [('−', k, v, '') for k, v in rec['removed']]
        w('| | ключ | A | B |')
        w('|---|---|---|---|')
        for i, (op, k, va, vb) in enumerate(rows):
            if i >= max_keys:
                w('| … | ещё %d строк | | |' % (len(rows) - max_keys))
                break
            w('| %s | `%s` | %s | %s |' % (op, md_escape(k), md_escape(va), md_escape(vb)))
        w('')
    return '\n'.join(out) + '\n'


def main(argv=None):
    ap = argparse.ArgumentParser(description='Дифф двух деревьев данных KoH')
    ap.add_argument('a')
    ap.add_argument('b')
    ap.add_argument('--sub', action='append', help='сравнивать только эту папку (можно несколько)')
    ap.add_argument('--format', choices=('md', 'json'), default='md')
    ap.add_argument('--out')
    ap.add_argument('--max-keys', type=int, default=200)
    ap.add_argument('--max-files', type=int, default=400)
    ap.add_argument('--enc-a')
    ap.add_argument('--enc-b')
    ap.add_argument('--overlay', action='store_true',
                    help='B — оверлей поверх A (мод россыпью): файлы только в A не считаются удалёнными')
    a = ap.parse_args(argv)
    enc_a = a.enc_a or legacy_encoding(a.a)
    enc_b = a.enc_b or legacy_encoding(a.b)
    res = compare(a.a, a.b, a.sub, enc_a, enc_b, a.overlay)
    if a.format == 'json':
        s = json.dumps(res, ensure_ascii=False, indent=1)
    else:
        s = to_markdown(res, a.max_keys, a.max_files)
    if a.out:
        with open(a.out, 'w', encoding='utf-8') as f:
            f.write(s)
    else:
        sys.stdout.write(s)
    n = len(res['added']) + len(res['removed']) + len(res['changed'])
    print('A=%d B=%d: +%d −%d ~%d =%d' % (sum(c['a'] for c in res['by_top'].values()),
                                          sum(c['b'] for c in res['by_top'].values()),
                                          len(res['added']), len(res['removed']),
                                          len(res['changed']), res['identical']), file=sys.stderr)
    return 1 if n else 0


if __name__ == '__main__':
    sys.exit(main())
