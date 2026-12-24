"""Turn a battle_rt.ps1 recording into a replay fixture for src/sim/battle_rt_tests.rs (Q28).

  python3 battle_rt_fixture.py start.bin [rest.bin ...] > docs/calibration/battle-rt/NAME.json

The first sample gives both armies (type, men, level, morale, position; `face` in degrees, y down; `target` is the index
of the enemy squad or null), the last created squad first. A recording made with `-Wait 1` starts while the armies are
still being made: its first 600 ms are skipped (morale is final from about 200 ms) but count: nobody moves yet. Creation order: the memory order is not the creation order, and the AI takes
its tasks by the latter. The whole
recording gives the curve [game seconds since the first sample, men of army A, men of army B].
"""
import json, math, struct, sys
from battle_rt import samples

TYPES = {1: 'militia', 2: 'knight', 3: 'knight guard', 4: 'castle guard', 6: 'ladderman', 7: 'swordsman', 8: 'archer',
         9: 'spearman', 10: 'cavalry', 11: 'horse archer', 12: 'man at arms', 13: 'trebuchet', 14: 'catapult tower',
         15: 'ballista tower', 18: 'saracen', 19: 'desert archer', 20: 'desert cavalry', 21: 'desert spearman',
         22: 'crusader cavalry', 23: 'crusader infantry', 24: 'crusader crossbow', 25: 'templar', 26: 'highlander',
         27: 'norman', 28: 'teutonic champion', 29: 'viking', 30: 'halberdier', 31: 'crossbowman', 32: 'longbowman',
         33: 'janissary', 34: 'hobilar', 35: 'mongol', 36: 'cataphract', 37: 'feudal knight', 38: 'boyar',
         39: 'camel rider', 40: 'ballista', 41: 'catapult', 42: 'battering ram', 43: 'varangian', 44: 'pronoi',
         45: 'steppe cavalry', 46: 'ghulam cavalry', 47: 'slav bowman', 48: 'slav axeman', 49: 'roman infantry',
         50: 'heavy crossbow', 51: 'jinetes', 52: 'heavy archer', 53: 'heavy swordsman', 54: 'spahia', 55: 'akyndjia',
         56: 'bowman', 57: 'axeman', 58: 'mameluk'}


def main():
    armies, squads, curve, t0, last, home, fresh = [], [], [], None, -10**9, {}, None
    for path in sys.argv[1:]:
        for _, g, sq, _ in samples(path):
            if t0 is None:
                if fresh is None: fresh = g < 600
                if fresh and g < 600: continue
                t0 = 0 if fresh else g
                armies = sorted({s.army for s in sq if s.army})
                made = sorted(sq, key=lambda s: -s.h)
                at = {s.h: i for i, s in enumerate(made)}
                for s in made:
                    home[s.a] = armies.index(s.army)
                    squads.append(dict(army=armies.index(s.army), unit=TYPES[s.type], men=s.n, level=s.lvl & 255,
                                       morale=s.morale, marshal=s.type in (2, 3), x=s.x, y=s.y, face=-round(math.degrees(struct.unpack_from('<f', s.b, 0x60)[0])), layer=s.k,
                                       target=at.get(s.enemy)))
            if g - last < 5000: continue
            last = g; men = [0, 0]
            for s in sq:
                if s.army and s.a in home: men[home[s.a]] += s.n
            curve.append([(g - t0) // 1000] + men)
    # 'curve' counts men still under command: surrendered and fleeing squads lose their army handle
    print(json.dumps(dict(source='KoH.exe 1.05.1532, VM, battle_rt.ps1', squads=squads, curve=curve), indent=None))


if __name__ == '__main__': main()
