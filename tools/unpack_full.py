"""Распаковывает все паки Knights of Honor (KAPB) одной папки packs/ в одно дерево.

Порядок наложения: сначала все *.pak (по алфавиту), затем патч-паки *.pk1, *.pk2...
(более поздний пак перекрывает файл с тем же путём, как это делает игра после
патча 1.04). Файлы, которые не являются KAPB (например, `screens.pk2` с
текстом "Patch 1.04" — маркер установленного патча), пропускаются и
отмечаются в манифесте.

Пути внутри паков полной игры записаны в нижнем регистре (`defs/...`,
`maps/europe/...`), а дерево демо — с заглавными (`Defs/`, `Maps/Europe/`).
С `--case-ref DIR` каждый компонент пути, который есть в DIR без учёта регистра,
пишется в регистре DIR: так `extracted/full/` повторяет раскладку
`extracted/demo/` и их можно сравнивать путями.

Формат KAPB описан в kapb_unpack.py (заголовок 0x80 байт, записи подряд,
индекс в конце повторяет заголовки записей без данных). Скрипт сверяет число
записей с индексом.

Ничего не импортирует и не запускает из распаковываемых данных.

Использование:
  python3 -I tools/unpack_full.py <packs-dir> <out-dir> [--case-ref DIR] [--manifest FILE.json]
"""
import json
import os
import struct
import sys
import zlib


def read_entries(path):
    """Возвращает (entries, index_count): entries = [(name, flag, data)]."""
    d = open(path, 'rb').read()
    if d[:4] != b'KAPB':
        return None, None
    index_off, index_size = struct.unpack_from('<II', d, 4)
    entries = []
    pos = 0x80
    while pos + 14 <= min(index_off, len(d)):
        entry_size = struct.unpack_from('<I', d, pos)[0]
        flag = d[pos + 8]
        data_size = struct.unpack_from('<I', d, pos + 9)[0]
        name_len = d[pos + 13]
        name = d[pos + 14:pos + 14 + 2 * name_len].decode('utf-16le')
        data_at = pos + 14 + 2 * name_len
        data = d[data_at:data_at + data_size]
        if flag != 1:
            try:
                data = zlib.decompress(data)
            except zlib.error:
                pass
        entries.append((name.replace('\\', '/'), flag, data))
        if entry_size == 0:
            break
        pos += entry_size
    # сверка с индексом
    n_index = 0
    pos = index_off
    while pos + 14 <= index_off + index_size:
        name_len = d[pos + 13]
        pos += 14 + 2 * name_len
        n_index += 1
    return entries, n_index


class CaseMapper:
    """Отображает путь из пака на регистр эталонного дерева (если там есть такой компонент)."""

    def __init__(self, ref):
        self.ref = ref
        self.cache = {}  # нижний регистр префикса -> выбранный префикс

    def _listing(self, real_dir):
        try:
            return {n.lower(): n for n in os.listdir(real_dir)}
        except OSError:
            return {}

    def map(self, rel):
        parts = rel.split('/')
        out = []
        for i, comp in enumerate(parts):
            key = '/'.join(p.lower() for p in parts[:i + 1])
            if key in self.cache:
                out.append(self.cache[key])
                continue
            chosen = comp
            if self.ref:
                ref_dir = os.path.join(self.ref, *out)
                chosen = self._listing(ref_dir).get(comp.lower(), comp)
            self.cache[key] = chosen
            out.append(chosen)
        return '/'.join(out)


def main():
    args = sys.argv[1:]
    if len(args) < 2:
        print(__doc__)
        sys.exit(2)
    packs_dir, out = args[0], args[1]
    ref = args[args.index('--case-ref') + 1] if '--case-ref' in args else None
    manifest_path = args[args.index('--manifest') + 1] if '--manifest' in args else None

    names = sorted(os.listdir(packs_dir))
    order = [n for n in names if n.lower().endswith('.pak')]
    order += sorted((n for n in names if n.lower()[-4:-1] == '.pk' and not n.lower().endswith('.pak')),
                    key=lambda n: (n.lower()[-1], n.lower()))
    mapper = CaseMapper(ref)
    files = {}      # нижний регистр пути -> запись манифеста
    packs = []
    for pack in order:
        p = os.path.join(packs_dir, pack)
        entries, n_index = read_entries(p)
        if entries is None:
            raw = open(p, 'rb').read(64)
            packs.append({'pack': pack, 'size': os.path.getsize(p), 'kapb': False,
                          'content': raw.decode('latin-1', 'replace')})
            print(f'{pack}: не KAPB, пропущен ({raw[:32]!r})', file=sys.stderr)
            continue
        replaced = 0
        total = 0
        for name, flag, data in entries:
            rel = mapper.map(name)
            dst = os.path.join(out, *rel.split('/'))
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            with open(dst, 'wb') as f:
                f.write(data)
            key = rel.lower()
            rec = {'path': rel, 'pack': pack, 'size': len(data),
                   'crc32': '%08X' % zlib.crc32(data), 'flag': flag}
            if key in files:
                rec['replaces'] = {'pack': files[key]['pack'], 'size': files[key]['size'],
                                   'crc32': files[key]['crc32']}
                replaced += 1
            files[key] = rec
            total += len(data)
        packs.append({'pack': pack, 'size': os.path.getsize(p), 'kapb': True,
                      'entries': len(entries), 'index_entries': n_index,
                      'bytes_unpacked': total, 'replaced_earlier': replaced})
        status = 'OK' if n_index == len(entries) else f'ИНДЕКС {n_index}!'
        print(f'{pack}: {len(entries)} записей ({status}), {total} байт, перекрыто {replaced}',
              file=sys.stderr)
    if manifest_path:
        with open(manifest_path, 'w', encoding='utf-8') as f:
            json.dump({'packs_dir': os.path.basename(os.path.normpath(packs_dir)),
                       'order': order, 'packs': packs,
                       'files': sorted(files.values(), key=lambda r: r['path'].lower())},
                      f, ensure_ascii=False, indent=1)
    print(f'итого: {len(files)} файлов', file=sys.stderr)


if __name__ == '__main__':
    main()
