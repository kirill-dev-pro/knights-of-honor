"""Q30: сверка записей sea.ps1 с формулой морского боя (docs/BATTLE-SEA-SPEC.md §3).

python3 tools/mem/sea.py docs/calibration/q30/sea.jsonl.gz

По каждому бою: фаза без потерь, потери сторон против формулы (пока у обеих сторон ≥ 70 человек), исход, статусы.
"""
import gzip
import json
import sys

LADDERMEN = 6  # canattack в ladderman.unit не задан: под удар попадают, сами не бьют


def load(path):
    op = gzip.open if path.endswith(".gz") else open
    fights = {}
    with op(path, "rt") as f:
        for line in f:
            if not line.endswith("}\n"):
                continue
            r = json.loads(line)
            fights.setdefault((r["b"], r["t0"]), []).append(r)
    return fights


def side_pct(mult, attacker):
    """x:5722f0; mult — поля +0x84…+0x98."""
    great_a, great_d, a, a_div, d, d_div = mult
    # множители сторон: числитель бьющего / (свой знаменатель + «великая держава» врага)
    return a * 100 // (d_div + great_d) if attacker else d * 100 // (a_div + great_a)


def main(path):
    total_fact = total_want = 0
    for (addr, t0), rows in load(path).items():
        a, d = rows[0]["k"]
        ids = len(rows[0]["armies"])
        # армия без флага «на море» пришла с суши (постановка -Stage): дальше бой уже не морской
        rows = [r for r in rows if len(r["armies"]) == ids and all(x["sea"] for x in r["armies"])]
        fight = [r for r in rows if r["phase"] == 1]
        if not fight:
            continue
        crews = lambda r, s: [q for x in r["armies"] if x["side"] == s for q in x["sq"]]
        men = lambda r, s: sum(q[1] for q in crews(r, s))
        calm = [r for r in rows if r["phase"] == 0]
        start = calm[-1]
        status = {q[4] for r in rows for x in r["armies"] for q in x["sq"]}
        low = min(q[3] for r in rows for x in r["armies"] for q in x["sq"])
        print(f"{addr} {a} -> {d}: первые {fight[0]['t1'] - t0} мс потерь {men(calm[0], a) + men(calm[0], d) - men(start, a) - men(start, d)}; "
              f"{men(rows[0], a)} / {men(rows[0], d)} -> {men(rows[-1], a)} / {men(rows[-1], d)} за {rows[-1]['game'] - t0} мс; "
              f"статусы {sorted(status)}, мораль до {low}")
        for me, foe in ((a, d), (d, a)):
            cur, want = start, 0.0
            for r in fight:
                ticks = r["cnt"] // 5 - max(cur["cnt"], fight[0]["cnt"]) // 5
                units = sum(q[1] * (10 + 2 * q[2]) for q in crews(cur, foe) if q[0] != LADDERMEN)
                want += ticks * units * side_pct(r["mult"], foe == a) / 100 / 1000
                cur = r
                if min(men(r, me), men(r, foe)) < 70:
                    break
            fact = men(start, me) - men(cur, me)
            total_fact += fact
            total_want += want
            print(f"    теряет {me}: {fact}, по формуле {want:.1f} (множитель врага {side_pct(fight[0]['mult'], foe == a)} %)")
    print(f"всего {total_fact}, по формуле {total_want:.1f}: {total_fact / total_want:.3f}")


main(sys.argv[1])
