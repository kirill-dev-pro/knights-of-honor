"""Q34: сверка записи retreat.ps1 с правилом отступления ИИ (x:57c280, src/sim/ai_battle.rs).

python3 tools/mem/retreat.py docs/calibration/q34/retreat.jsonl.gz [-v]

По каждой армии ИИ с маршалом: решение (+0xe3) против хеша боя и армии и памяти о бегстве, перевес и потери стороны
в миг ухода, сколько людей армия потеряла после него, куда отошла.
"""
import gzip
import json
import math
import sys
from collections import Counter, defaultdict

BOTH = {0, 8, 13}  # в поле, за деревню и на море уходят обе стороны, иначе — только нападающие
KIND = {0: "поле", 1: "осада", 2: "взятие власти", 4: "штурм", 5: "вылазка", 6: "лагерь", 7: "переправа",
        8: "деревня", 10: "тип 10", 12: "тип 12", 13: "море"}
FLED_MS = 600_000


def pair_hash(a, b):  # x:412a00
    x = ((b * 0x343FD + 0x269EC3) & 0xFFFFFFFF) ^ a
    return ((x * (-0x13F8769B & 0xFFFFFFFF)) & 0xFFFFFFFF) >> 16 & 0x7FFF


def chance(level, royal, player):
    base = (75 if royal else 50) if player else (90 if royal else 75)
    return base + level * (100 - base) // 9


def load(path):
    me, rows, away = None, [], defaultdict(list)
    with (gzip.open if path.endswith(".gz") else open)(path, "rt") as f:
        for line in f:
            if not line.endswith("}\n"):
                continue
            r = json.loads(line)
            if "me" in r:
                me = r["me"]
            elif "b" in r:
                rows.append(r)
            else:
                away[r["a"]].append(r)
    return me, rows, away


def main(path, verbose):
    me, rows, away = load(path)
    types, rolls, out, stood = {}, Counter(), [], defaultdict(list)
    prev, decided, fled = {}, set(), defaultdict(dict)
    for r in rows:
        bid = r["b"]
        types[bid] = r["type"]
        # замок игрока в осаде или его армия (местность боя в записи не видна)
        player = any(a["k"] == me for a in r["armies"]) or r["type"] in (1, 4) and r["k"][1] == me
        for a in r["armies"]:
            aid, key = a["id"], (bid, a["id"])
            att = a["side"] == r["k"][0]
            lost, guards = r["lost"][0:2] if att else r["lost"][2:4]
            own = r["adv"] if att else -r["adv"]
            h = pair_hash(int(bid, 16), int(aid, 16))
            foes = [x["id"] for x in r["armies"] if x["side"] != a["side"]]
            ai = a["marshal"] and a["k"] != me and a["kind"] == 0
            if ai and a["e3"] & 6 and key not in decided:
                decided.add(key)
                royal, level = a["marshal"]
                go = chance(level, royal, player) >= h % 100
                again = not royal and any(r["game"] - fled[aid].get(x, -FLED_MS) < FLED_MS for x in foes)
                fact = bool(a["e3"] & 4)
                rolls[("уйдёт" if fact else "останется") + (", уже бежал от этого врага" if go and again else "")
                      + ("" if fact == (go and not again) else " — НЕ СОШЛОСЬ")] += 1
            p = prev.get(key)
            if p and p["state"] == 8 and a["state"] == 10:
                for x in r["armies"]:
                    if x["side"] != a["side"] and x["state"] == 8:
                        fled[aid][x["id"]] = r["game"]
                if ai:
                    out.append(dict(game=r["game"], b=bid, id=aid, type=r["type"], att=att, own=own, lost=lost,
                                    guards=guards, need=h % 9 + 1, e2=a["e2"], e3=a["e3"], n=len(a["sq"]),
                                    men=p["men"], x=a["x"], y=a["y"]))
            prev[key] = a
            if (ai and a["state"] == 8 and a["e2"] & 0x40 and r["phase"] < 2 and (r["type"] in BOTH or att)
                    and (lost >= 20 or guards >= h % 9 + 1 or len(a["sq"]) == 1)):
                stood[key, a["e3"] & 6].append(r["game"])

    kinds = Counter(types.values())
    print(f"боёв {len(types)}: " + ", ".join(f"{KIND.get(k, k)} {n}" for k, n in kinds.most_common()))
    print("решения:", ", ".join(f"{k} {n}" for k, n in rolls.most_common()))
    ok = [x for x in out if x["e3"] & 4 and x["e2"] & 0x40 and (x["type"] in BOTH or x["att"])
          and (x["lost"] >= 20 or x["guards"] >= x["need"] or x["n"] == 1)]
    print(f"уходов {len(out)}, по правилу {len(ok)}: "
          + ", ".join(f"{KIND.get(k, k)} {n}" for k, n in Counter(x["type"] for x in out).most_common()))
    print("перевес в миг ухода:", sorted((x["own"] for x in out), reverse=True))
    ends = []
    for x in out:
        way = [p for p in away[x["id"]] if p["game"] >= x["game"] - 200]
        cut = next((j for j, p in enumerate(way) if p["state"] not in (10, 16)), len(way) - 1)
        way = way[: cut + 1]
        walk = [p for p in way if p["state"] == 16]
        x["walk"] = walk[0]["game"] - x["game"] if walk else None
        x["dist"] = round(math.hypot(walk[-1]["x"] - x["x"], walk[-1]["y"] - x["y"])) if walk else None
        x["next"] = way[-1]["state"] if way else None
        x["after"] = [a["men"] for r in rows if r["b"] == x["b"] and r["game"] >= x["game"]
                      for a in r["armies"] if a["id"] == x["id"]][-1]
        ends.append(x)
        if verbose:
            print(f"  {x['game']} {x['b']} {x['id']} {KIND.get(x['type'], x['type']):9} {'нап' if x['att'] else 'защ'}"
                  f" перевес {x['own']:>5}, потери {x['lost']}/{x['guards']} (гвардия {x['need']}), отрядов {x['n']},"
                  f" людей {x['men']} → {x['after']}, из боя через {x['walk']} мс, отошла на {x['dist']} px,"
                  f" дальше состояние {x['next']}")
    print("людей потеряно после ухода:", sorted(x["men"] - x["after"] for x in ends))
    print("отошли, px:", sorted(x["dist"] for x in ends if x["dist"] is not None))
    late = {k[0]: v[-1] - v[0] for k, v in stood.items() if k[1] == 4 and v[-1] - v[0] > 1500}
    stay = {k[0]: v[-1] - v[0] for k, v in stood.items() if k[1] == 2}
    print("условия выполнены, «уйдёт», а дерётся дольше 1,5 с:", late or "нет")
    print("проигрывают с битом «останется» и стоят, мс:", sorted(stay.values()))


if __name__ == "__main__":
    main(sys.argv[1], "-v" in sys.argv)
