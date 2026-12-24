"""(Q38) Снимки `armies.ps1` подряд (jsonl или jsonl.gz) → сила гарнизонов и полевых армий по времени, как `army_growth`.

armies.py docs/calibration/q38/armies.jsonl.gz
"""
import collections
import gzip
import json
import sys


def hist(v):
    return " ".join(f"{k}:{n}" for k, n in sorted(collections.Counter(v).items()))


def show(head, armies):
    ctk = {t: max(melee, ranged) for t, melee, ranged in head["ctk"]}
    town, field = [], []
    for a in armies:
        # сила: бойцы × больший CTK × опыт (x:55a1d0)
        st = sum(n * ctk.get(t, 0) * (1 if not lv else (lv + 5) / 5) for t, n, lv in a["sq"])
        types = [t for t, _, _ in a["sq"]]
        # тип 2 первым — гвардия маршала: полевая армия; 4 — стража замка, 1 — крестьяне
        if types[:1] == [2]:
            field.append((st, len(types)))
        else:
            town.append((st, types.count(4), len(types) - types.count(4)))
    mean = lambda v: sum(x[0] for x in v) // max(1, len(v))
    print(
        f"{head['game'] / 1000:6.0f} с  гарнизоны {len(town)} по {mean(town):.0f}, стражи {{{hist(x[1] for x in town)}}}, "
        f"нанято {{{hist(x[2] for x in town)}}} | поле {len(field)} по {mean(field):.0f} {{{hist(x[1] for x in field)}}}"
    )


head, armies = None, []
path = sys.argv[1]
for line in (gzip.open if path.endswith(".gz") else open)(path, "rt"):
    r = json.loads(line)
    if "ctk" in r:
        if head:
            show(head, armies)
        head, armies = r, []
    else:
        armies.append(r)
if head:
    show(head, armies)
