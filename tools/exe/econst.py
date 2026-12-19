#!/usr/bin/env python3
"""Map the fields of KoH.exe's global constants object to econst.in2 keys.

The loader FUN_005cc6c0 reads every key of Defs/Misc/econst.in2 and stores it
at a fixed offset of the object behind DAT_00914298:

    uVar2 = FUN_00403300(iVar1,L"Farmer5SiegeTime",0);
    *(undefined4 *)(param_1 + 0xd88c) = uVar2;

Usage:
    econst.py offsets koh_all.c > econst_offsets.txt
        Find the loader in Ghidra's C export and print "offset<TAB>key".
    econst.py annotate koh_all.c econst_offsets.txt > koh_ann.c
        Replace "DAT_00914298 + 0xNNNN" with "EC_<Key>" everywhere.
"""
import re
import sys

LOADER = "FUN_005cc6c0("
KEY = re.compile(r'FUN_00403300\([^,]+,L"([^"]+)"')
STORE = re.compile(r"\(param_1 \+ (0x[0-9a-f]+)\) = ")


def loader_body(lines):
    start = next(i for i, l in enumerate(lines) if LOADER in l and not l.startswith(" "))
    body = []
    for l in lines[start:]:
        body.append(l)
        if l == "}":
            break
    return body


def offsets(path):
    lines = open(path, encoding="utf-8", errors="surrogateescape").read().split("\n")
    body = loader_body(lines)
    key = None
    for l in body:
        m = KEY.search(l)
        if m:
            key = m.group(1)
            continue
        m = STORE.search(l)
        if m and key:
            print(f"{m.group(1)}\t{key}")
            key = None


def annotate(path, table):
    names = {}
    for l in open(table, encoding="utf-8"):
        off, key = l.rstrip("\n").split("\t")
        names[int(off, 16)] = key
    pat = re.compile(r"DAT_00914298 \+ (0x[0-9a-f]+)")

    def sub(m):
        off = int(m.group(1), 16)
        return "EC_" + names[off] if off in names else m.group(0)

    out = sys.stdout.buffer
    for l in open(path, encoding="utf-8", errors="surrogateescape"):
        out.write(pat.sub(sub, l).encode("utf-8", errors="surrogateescape"))


if __name__ == "__main__":
    if sys.argv[1] == "offsets":
        offsets(sys.argv[2])
    elif sys.argv[1] == "annotate":
        annotate(sys.argv[2], sys.argv[3])
    else:
        sys.exit(__doc__)
