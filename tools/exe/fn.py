#!/usr/bin/env python3
"""Look up functions in Ghidra's C export of KoH.exe.

A function in the export starts with its signature, then "{" on its own line
after a blank line, and ends with "}" on its own line.

Usage:
    fn.py koh_ann.c grep <regex>       signatures of functions whose body matches
    fn.py koh_ann.c show FUN_xxxxxxxx  print whole functions
    fn.py koh_ann.c at <line>          the function that contains a line (1-based)
"""
import bisect
import re
import sys


def load(path):
    src = open(path, encoding="utf-8", errors="replace").read().split("\n")
    starts = [i - 2 for i, l in enumerate(src) if l == "{" and i >= 2 and src[i - 1] == ""]
    return src, starts


def func_of(starts, line):
    k = bisect.bisect_right(starts, line) - 1
    return starts[k] if k >= 0 else None


def body(src, st):
    out = []
    for l in src[st:]:
        out.append(l)
        if l == "}":
            break
    return "\n".join(out)


def main():
    path, mode = sys.argv[1], sys.argv[2]
    src, starts = load(path)
    if mode == "grep":
        pat = re.compile(sys.argv[3])
        seen = []
        for i, l in enumerate(src):
            if pat.search(l):
                f = func_of(starts, i)
                if f is not None and f not in seen:
                    seen.append(f)
        for f in seen:
            print(f + 1, src[f])
    elif mode == "show":
        for name in sys.argv[3:]:
            for st in starts:
                if re.search(r"\b" + name + r"\(", src[st]):
                    print(body(src, st))
                    print()
    elif mode == "at":
        f = func_of(starts, int(sys.argv[3]) - 1)
        print(f + 1, src[f])
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
