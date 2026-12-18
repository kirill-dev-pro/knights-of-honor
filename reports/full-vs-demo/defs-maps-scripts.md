# Дифф деревьев: `extracted/demo` → `extracted/full`

Папки: `Defs`, `Maps`, `Scripts`, `Tutorial`.

Кодировка 8-битных текстов: A — cp1252, B — cp1251.

| Папка | файлов A | файлов B | добавлено | удалено | изменено | (из них только комментарии) | совпало |
|---|---:|---:|---:|---:|---:|---:|---:|
| `Defs` | 1579 | 1840 | 264 | 3 | 49 | 0 | 1527 |
| `Maps` | 280 | 1179 | 925 | 26 | 17 | 0 | 237 |
| `Scripts` | 78 | 118 | 40 | 0 | 2 | 0 | 76 |
| `Tutorial` | 126 | 126 | 0 | 0 | 1 | 0 | 125 |
| **всего** | 2063 | 3263 | 1229 | 29 | 69 | 0 | 1965 |

## Добавлены в B (1229)

- `Defs/Ground/cliffs/` — `cliff_1.def`, `cliff_2.def`, `cliff_3.def`, `cliff_4.def`
- `Defs/Ground/mines/` — `quarry.def`, `quarry.pass`
- `Defs/Screens/PlayWnd/` — `chat.in2`, `gametime_wnd.in2`, `realmpopup.in2`
- `Defs/Screens/TileWnd/old/` — `TaxRateDlg.in2`
- `Defs/Structures/` — `Prices.xls`
- `Defs/Structures/Castle/` — 95 файлов: `cauldron.house`, `ccastle.group`, `ccastle0.anim`, `ccastle0.group`, `ccastle0.house`, `ccastle0.pass`, `corner.house`, `corner.pass`, …
- `Defs/Structures/Castle/arab/` — 77 файлов: `ccastle.group`, `ccastle0.anim`, `ccastle0.group`, `ccastle0.house`, `ccastle0.pass`, `corner.house`, `corner.pass`, `crash.log`, …
- `Defs/Structures/Castle/east/` — `ccastle0.anim`, `ccastle0.house`, `ccastle0.pass`, `crash.log`
- `Defs/Structures/Castle/edits/` — 31 файлов: `catapult_dud.def`, `catapult_duu.def`, `catapult_udd.def`, `catapult_udu.def`, `cauldron_dud.def`, `cauldron_dud_h.def`, `cauldron_duu.def`, `cauldron_duu_h.def`, …
- `Defs/Structures/Houses/Backup hovels/` — `hovel_1.house`, `hovel_2.house`, `hovel_3.house`, `hovel_4.house`, `hovel_5.house`, `hovel_6.house`
- `Defs/Structures/Mansion/` — `m_church.house`, `m_farm.house`, `m_iron.house`, `m_lumber.house`, `m_stone.house`, `m_tavern.house`
- `Defs/Trees/palms/` — `palm1.tree`, `palm2.tree`, `palm3.tree`, `palm4.tree`, `palm5.tree`, `palm6.tree`, `palm7.tree`, `palm8.tree`
- `Defs/Units/Civilian/` — `BACKUP priest.__Unit`, `sailor1.unit`, `sailor2.unit`, `sailor3.unit`
- `Defs/Units/Military/` — `king.unit.old`, `knight2.unit.old`, `knight3.unit.old`, `knight4.unit.old`
- `Defs/Units/Military/tents(backup)/` — 18 файлов: `archer_1.tent`, `archer_2.tent`, `archer_3.tent`, `horseArcher_1.tent`, `horseArcher_2.tent`, `horseArcher_3.tent`, `horseman_1.tent`, `ladderman.tent`, …
- `Maps/Europe/minimap/` — `cas_big.rle`, `cas_big_mine.rle`, `cas_big_mine_over.rle`, `cas_big_over.rle`, `cas_med.rle`, `cas_med_mine.rle`, `cas_med_mine_over.rle`, `cas_med_over.rle`, `cas_small.rle`, `cas_small_mine.rle`, `cas_small_mine_over.rle`, `cas_small_over.rle`
- `Maps/historical/Bannockburn 1314/map/` — 14 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `map.rle`, `miscobj.ini`, `movs.ini`, …
- `Maps/historical/Hastings 1066/map/` — `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `map.rle`, `movs.ini`, `realms.dt`, `realms.ini`, `terrain.dt`, `textures.dt`, `trees.ini`
- `Maps/historical/Hattin 1187/map/` — `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `map.rle`, `miscobj.ini`, `realms.dt`, `realms.ini`, `structs.ini`, `terrain.dt`, `textures.dt`, `trees.ini`
- `Maps/historical/Lake Peipus 1242/map/` — `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `map.rle`, `movs.ini`, `realms.dt`, `realms.ini`, `terrain.dt`, `textures.dt`, `trees.ini`
- `Maps/historical/Lechfeld 955/map/` — `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `map.rle`, `movs.ini`, `realms.dt`, `realms.ini`, `terrain.dt`, `textures.dt`, `trees.ini`
- `Maps/historical/Nikopol 1396/map/` — 14 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `map.rle`, `miscobj.ini`, `movs.ini`, …
- `Maps/Multiplayer/Arabia/map/` — 13 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, …
- `Maps/Multiplayer/cold winter/map/` — 14 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `movs.ini`, `realms.dt`, `realms.ini`, …
- `Maps/Multiplayer/cold winter/minimap/` — `minimap.rle`
- `Maps/Multiplayer/Green Heaven/map/` — 13 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, …
- `Maps/Multiplayer/Green Heaven/minimap/` — `minimap.rle`
- `Maps/Multiplayer/Little Wood/map/` — 13 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, …
- `Maps/Multiplayer/Little Wood/minimap/` — `minimap.rle`
- `Maps/Multiplayer/Old Town/map/` — 13 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, …
- `Maps/Multiplayer/Poor Hills/map/` — 13 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, …
- `Maps/Multiplayer/Poor Hills/minimap/` — `minimap.rle`
- `Maps/Multiplayer/Rocky Village/map/` — 14 файлов: `BatkatA.lock`, `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, …
- `Maps/Multiplayer/Rocky Village/minimap/` — `minimap.rle`
- `Maps/Multiplayer/Sand Sea/map/` — 13 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, …
- `Maps/Multiplayer/Sand Sea/minimap/` — `minimap.rle`
- `Maps/Multiplayer/Small Desert/map/` — 13 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, …
- `Maps/Multiplayer/Small Desert/minimap/` — `minimap.rle`
- `Maps/Multiplayer/Small Lake/map/` — 13 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, …
- `Maps/Templates/camp attack1_1/map/` — 14 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `map.rle`, `miscobj.ini`, `movs.ini`, …
- `Maps/Templates/camp attack1_12/map/` — 14 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `map.rle`, `miscobj.ini`, `movs.ini`, …
- `Maps/Templates/camp attack1_5/map/` — 14 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `map.rle`, `miscobj.ini`, `movs.ini`, …
- `Maps/Templates/camp attack1_9/map/` — 14 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `map.rle`, `miscobj.ini`, `movs.ini`, …
- `Maps/Templates/camp attack2_9/map/` — 13 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, …
- `Maps/Templates/castle 1/map/` — 14 файлов: `bushes.ini`, `castlewall.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, …
- `Maps/Templates/castle 2_12/map/` — 14 файлов: `bushes.ini`, `castlewall.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, …
- `Maps/Templates/castle 2_2/map/` — 14 файлов: `bushes.ini`, `castlewall.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, …
- `Maps/Templates/castle 2_4/map/` — 14 файлов: `bushes.ini`, `castlewall.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, …
- `Maps/Templates/castle 2_6/map/` — 15 файлов: `bushes.ini`, `castlewall.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `Mishony.lock`, …
- `Maps/Templates/castle 2_8/map/` — 14 файлов: `bushes.ini`, `castlewall.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, …
- `Maps/Templates/castle arab 1/map/` — 14 файлов: `bushes.ini`, `castlewall.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, …
- `Maps/Templates/field 1/map/` — `Mishony.lock`
- `Maps/Templates/field 1/minimap/` — `minimap.rle`
- `Maps/Templates/field 10 arab/map/` — 13 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, …
- `Maps/Templates/field 10 arab/minimap/` — `minimap.rle`
- `Maps/Templates/field 100/map/` — 13 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, …
- `Maps/Templates/field 100/minimap/` — `minimap.rle`
- `Maps/Templates/field 101/map/` — 13 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, …
- `Maps/Templates/field 101/minimap/` — `minimap.rle`
- `Maps/Templates/field 11 arab/map/` — `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `realms.dt`, `realms.ini`, `structs.ini`, `terrain.dt`, `textures.dt`, `trees.ini`
- `Maps/Templates/field 11 arab/minimap/` — `minimap.rle`
- `Maps/Templates/field 12 arab/map/` — 13 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, …
- `Maps/Templates/field 12 arab/minimap/` — `minimap.rle`
- `Maps/Templates/field 13 arab/map/` — 13 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, …
- `Maps/Templates/field 13 arab/minimap/` — `minimap.rle`
- `Maps/Templates/field 14 arab/map/` — `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, `realms.ini`, `structs.ini`, `terrain.dt`, `textures.dt`, `trees.ini`
- `Maps/Templates/field 14 arab/minimap/` — `minimap.rle`
- `Maps/Templates/field 15 arab/map/` — 13 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, …
- `Maps/Templates/field 15 arab/minimap/` — `minimap.rle`
- `Maps/Templates/field 16/map/` — `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, `realms.ini`, `structs.ini`, `terrain.dt`, `textures.dt`, `trees.ini`
- `Maps/Templates/field 16/minimap/` — `minimap.rle`
- `Maps/Templates/field 17/map/` — 13 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, …
- `Maps/Templates/field 17/minimap/` — `minimap.rle`
- `Maps/Templates/field 18 plain/map/` — 13 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, …
- `Maps/Templates/field 18 plain/minimap/` — `minimap.rle`
- `Maps/Templates/field 19 plain/map/` — 13 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, …
- `Maps/Templates/field 19 plain/minimap/` — `minimap.rle`
- `Maps/Templates/field 2/map/` — 14 файлов: `BatkatA.lock`, `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, …
- `Maps/Templates/field 2/minimap/` — `minimap.rle`
- `Maps/Templates/field 20 plain/map/` — 13 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, …
- `Maps/Templates/field 21 plain/map/` — 13 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, …
- `Maps/Templates/field 22 plain/map/` — 13 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, …
- `Maps/Templates/field 23 plain/map/` — `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `movs.ini`, `realms.dt`, `realms.ini`, `structs.ini`, `terrain.dt`, `textures.dt`, `trees.ini`
- `Maps/Templates/field 24 plain/map/` — 13 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, …
- `Maps/Templates/field 25 plain/map/` — `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, `realms.ini`, `structs.ini`, `terrain.dt`, `textures.dt`, `trees.ini`
- `Maps/Templates/field 26 plain/map/` — `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `movs.ini`, `realms.dt`, `realms.ini`, `structs.ini`, `terrain.dt`, `textures.dt`, `trees.ini`
- `Maps/Templates/field 27 arab palms/map/` — `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `realms.dt`, `realms.ini`, `structs.ini`, `terrain.dt`, `textures.dt`, `trees.ini`
- `Maps/Templates/field 28 arab palms/map/` — `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `realms.dt`, `realms.ini`, `structs.ini`, `terrain.dt`, `textures.dt`, `trees.ini`
- `Maps/Templates/field 29 arab palms/map/` — `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `realms.dt`, `realms.ini`, `structs.ini`, `terrain.dt`, `textures.dt`, `trees.ini`
- `Maps/Templates/field 3/map/` — 13 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, …
- `Maps/Templates/field 3/minimap/` — `minimap.rle`
- `Maps/Templates/field 4/map/` — 14 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `Mishony.lock`, `movs.ini`, …
- `Maps/Templates/field 4/minimap/` — `minimap.rle`
- `Maps/Templates/field 5/map/` — 13 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, …
- `Maps/Templates/field 5/minimap/` — `minimap.rle`
- `Maps/Templates/field 6/map/` — 14 файлов: `bushes.ini`, `castlewall.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, …
- `Maps/Templates/field 6/minimap/` — `minimap.rle`
- `Maps/Templates/field 7/map/` — 13 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, …
- `Maps/Templates/field 7/minimap/` — `minimap.rle`
- `Maps/Templates/field 8 arab/map/` — `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `realms.dt`, `realms.ini`, `structs.ini`, `terrain.dt`, `textures.dt`, `trees.ini`
- `Maps/Templates/field 8 arab/minimap/` — `minimap.rle`
- `Maps/Templates/field 9 arab/map/` — 13 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, …
- `Maps/Templates/field 9 arab/minimap/` — `minimap.rle`
- `Maps/Templates/fortified camp attack1/map/` — 14 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `map.rle`, `miscobj.ini`, `movs.ini`, …
- `Maps/Templates/fortified camp attack2/map/` — 13 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, …
- `Maps/Templates/harbor 1/map/` — 13 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, …
- `Maps/Templates/harbor 2/map/` — `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, `realms.ini`, `structs.ini`, `terrain.dt`, `textures.dt`, `trees.ini`
- `Maps/Templates/harbor 3/map/` — `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `movs.ini`, `realms.dt`, `realms.ini`, `structs.ini`, `terrain.dt`, `textures.dt`, `trees.ini`
- `Maps/Templates/harbor 4 arab/map/` — `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, `realms.ini`, `structs.ini`, `terrain.dt`, `textures.dt`, `trees.ini`
- `Maps/Templates/harbor 5 arab/map/` — 13 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, …
- `Maps/Templates/harbor 6 arab/map/` — 14 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `Mishony.lock`, `movs.ini`, …
- `Maps/Templates/river crossing 1/map/` — `kingdoms.ini`, `map.dt`, `map.ini`, `map.rle`, `movs.ini`, `realms.dt`, `realms.ini`, `structs.ini`, `terrain.dt`, `textures.dt`
- `Maps/Templates/river crossing 2/map/` — 13 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, …
- `Scripts/Old/` — 40 файлов: `a_burn.s`, `a_camp.s`, `a_fight.s`, `a_lift.s`, `a_march.s`, `a_plunder.s`, `herd.s`, `melee_idle.s`, …

## Удалены в B (29)

- `Defs/economy/` — `BALANCE 1 - ask Veso.in2`
- `Defs/Misc/` — `relation.ini`
- `Defs/Units/Military/` — `mp_metagroupsdemo.ini`
- `Maps/Multiplayer/old town demo/map/` — 13 файлов: `bushes.ini`, `grobj.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `miscobj.ini`, `movs.ini`, `realms.dt`, …
- `Maps/Temps/otto/map/` — 13 файлов: `grpat.ini`, `kingdoms.ini`, `map.dt`, `map.ini`, `Otto.lock`, `realms.dt`, `realms.ini`, `relations.ini`, …

## Изменённые файлы (69)

### `Defs/difficulty.in2` (def; ключей 24 → 135; +111 −0 ~19)

| | ключ | A | B |
|---|---|---|---|
| ~ | `easy :: economy_tick` | 12000 | 60000 |
| ~ | `easy :: military_tick` | 10000 | 6000 |
| ~ | `easy :: min_invade_army_squads` | 4 | 6 |
| ~ | `easy :: min_defend_army_squads` | 3 | 4 |
| ~ | `easy :: max_invade_armies` | 3 | 10 |
| ~ | `easy :: invade_levels` | 2, 1, 10, 2 | 2, 5, 5, 8, 12, 30 |
| ~ | `easy :: conquer_last_realm` | 3 | 20 |
| ~ | `normal :: economy_tick` | 7500 | 45000 |
| ~ | `normal :: military_tick` | 6000 | 5000 |
| ~ | `normal :: min_defend_army_squads` | 4 | 5 |
| ~ | `normal :: max_invade_armies` | 5 | 20 |
| ~ | `normal :: invade_levels` | 3, 2, 5, 3, 7, 4 | 1, 5, 3, 12, 10, 40 |
| ~ | `normal :: conquer_last_realm` | 10 | 50 |
| ~ | `hard :: economy_tick` | 5000 | 30000 |
| ~ | `hard :: military_tick` | 5000 | 3000 |
| ~ | `hard :: min_defend_army_squads` | 5 | 6 |
| ~ | `hard :: max_invade_armies` | 7 | 50 |
| ~ | `hard :: invade_levels` | 1, 2, 3, 4, 5, 6 | 1, 5, 5, 20, 20, 40 |
| ~ | `hard :: conquer_last_realm` | 20 | 90 |
| + | `easy :: min_recall_army_squads` |  | 5 |
| + | `easy :: great_nation_defence_bonus` |  | 0 |
| + | `easy :: ai_income_modifier` |  | 100 |
| + | `easy :: player_income_modifier` |  | 100 |
| + | `easy :: player_threat_min_realms` |  | 15 |
| + | `easy :: player_threat_max_realms` |  | 25 |
| + | `easy :: player_threat_max_militarism` |  | 0 |
| + | `easy :: player_threat_max_pacifism` |  | 0 |
| + | `easy :: min_squads_for_siege_equipment` |  | 5 |
| + | `easy :: army_low_food_treshold` |  | 30 |
| + | `easy :: reinforce_radius` |  | 600 |
| + | `easy :: reinforce_weight_losing` |  | 200 |
| + | `easy :: reinforce_weight_balanced` |  | 400 |
| + | `easy :: reinforce_weight_winning` |  | 200 |
| + | `easy :: reinforce_losing_threshold` |  | -85 |
| + | `easy :: reinforce_losing_point` |  | -50 |
| + | `easy :: reinforce_winning_point` |  | 50 |
| + | `easy :: reinforce_winning_threshold` |  | 85 |
| + | `easy :: reinforce_bonus_castle` |  | 100 |
| + | `easy :: join_plunder_weight` |  | 100 |
| + | `easy :: join_plunder_weight_hungry` |  | 200 |
| + | `easy :: plunder_weight` |  | 30 |
| + | `easy :: plunder_weight_hungry` |  | 150 |
| + | `easy :: camp_weight` |  | 100 |
| + | `easy :: fortify_weight` |  | 100 |
| + | `easy :: fight_enemy_weight` |  | 100 |
| + | `easy :: fight_rebel_weight` |  | 100 |
| + | `easy :: avoid_enemy_weight` |  | 50 |
| + | `easy :: recruit_weight` |  | 100 |
| + | `easy :: recruit_weight_deployed` |  | 1000 |
| + | `easy :: recruit_weight_per_slot` |  | 20 |
| + | `easy :: buy_food_weight` |  | 200 |
| + | `easy :: enter_realm_weight` |  | 10 |
| + | `easy :: enter_realm_weight_recruit` |  | 100 |
| + | `easy :: enter_realm_weight_no_rec` |  | 500 |
| + | `easy :: attack_castle_weight` |  | 100 |
| + | `easy :: empty_castle_weight` |  | 1000 |
| + | `normal :: min_recall_army_squads` |  | 6 |
| + | `normal :: great_nation_defence_bonus` |  | 10 |
| + | `normal :: ai_income_modifier` |  | 125 |
| + | `normal :: player_income_modifier` |  | 100 |
| + | `normal :: player_threat_min_realms` |  | 10 |
| + | `normal :: player_threat_max_realms` |  | 15 |
| + | `normal :: player_threat_max_militarism` |  | 5 |
| + | `normal :: player_threat_max_pacifism` |  | 5 |
| + | `normal :: min_squads_for_siege_equipment` |  | 5 |
| + | `normal :: army_low_food_treshold` |  | 30 |
| + | `normal :: reinforce_radius` |  | 700 |
| + | `normal :: reinforce_weight_losing` |  | 200 |
| + | `normal :: reinforce_weight_balanced` |  | 400 |
| + | `normal :: reinforce_weight_winning` |  | 200 |
| + | `normal :: reinforce_losing_threshold` |  | -85 |
| + | `normal :: reinforce_losing_point` |  | -50 |
| + | `normal :: reinforce_winning_point` |  | 50 |
| + | `normal :: reinforce_winning_threshold` |  | 85 |
| + | `normal :: reinforce_bonus_castle` |  | 100 |
| + | `normal :: join_plunder_weight` |  | 100 |
| + | `normal :: join_plunder_weight_hungry` |  | 200 |
| + | `normal :: plunder_weight` |  | 30 |
| + | `normal :: plunder_weight_hungry` |  | 150 |
| + | `normal :: camp_weight` |  | 100 |
| + | `normal :: fortify_weight` |  | 100 |
| + | `normal :: fight_enemy_weight` |  | 100 |
| + | `normal :: fight_rebel_weight` |  | 100 |
| + | `normal :: avoid_enemy_weight` |  | 50 |
| + | `normal :: recruit_weight` |  | 100 |
| + | `normal :: recruit_weight_deployed` |  | 1000 |
| + | `normal :: recruit_weight_per_slot` |  | 20 |
| + | `normal :: buy_food_weight` |  | 200 |
| + | `normal :: enter_realm_weight` |  | 10 |
| + | `normal :: enter_realm_weight_recruit` |  | 100 |
| + | `normal :: enter_realm_weight_no_rec` |  | 500 |
| + | `normal :: attack_castle_weight` |  | 100 |
| + | `normal :: empty_castle_weight` |  | 1000 |
| + | `hard :: min_recall_army_squads` |  | 7 |
| + | `hard :: great_nation_defence_bonus` |  | 20 |
| + | `hard :: ai_income_modifier` |  | 150 |
| + | `hard :: player_income_modifier` |  | 100 |
| + | `hard :: player_threat_min_realms` |  | 5 |
| + | `hard :: player_threat_max_realms` |  | 10 |
| + | `hard :: player_threat_max_militarism` |  | 10 |
| + | `hard :: player_threat_max_pacifism` |  | 10 |
| + | `hard :: min_squads_for_siege_equipment` |  | 5 |
| + | `hard :: army_low_food_treshold` |  | 30 |
| + | `hard :: reinforce_radius` |  | 800 |
| + | `hard :: reinforce_weight_losing` |  | 200 |
| + | `hard :: reinforce_weight_balanced` |  | 600 |
| + | `hard :: reinforce_weight_winning` |  | 200 |
| + | `hard :: reinforce_losing_threshold` |  | -85 |
| + | `hard :: reinforce_bonus_castle` |  | 200 |
| + | `hard :: reinforce_losing_point` |  | -50 |
| + | `hard :: reinforce_winning_point` |  | 50 |
| + | `hard :: reinforce_winning_threshold` |  | 85 |
| + | `hard :: join_plunder_weight` |  | 100 |
| + | `hard :: join_plunder_weight_hungry` |  | 200 |
| + | `hard :: plunder_weight` |  | 30 |
| + | `hard :: plunder_weight_hungry` |  | 150 |
| + | `hard :: camp_weight` |  | 100 |
| + | `hard :: fortify_weight` |  | 100 |
| + | `hard :: fight_enemy_weight` |  | 100 |
| + | `hard :: fight_rebel_weight` |  | 100 |
| + | `hard :: avoid_enemy_weight` |  | 50 |
| + | `hard :: recruit_weight` |  | 100 |
| + | `hard :: recruit_weight_deployed` |  | 1000 |
| + | `hard :: recruit_weight_per_slot` |  | 20 |
| + | `hard :: buy_food_weight` |  | 200 |
| + | `hard :: enter_realm_weight` |  | 10 |
| + | `hard :: enter_realm_weight_recruit` |  | 100 |
| + | `hard :: enter_realm_weight_no_rec` |  | 500 |
| + | `hard :: attack_castle_weight` |  | 100 |
| + | `hard :: empty_castle_weight` |  | 2000 |

### `Defs/economy/buildings.in2` (def; ключей 416 → 416; +1 −1 ~17)

| | ключ | A | B |
|---|---|---|---|
| ~ | `taxcollector's office :: happiness` | -1 | -3 |
| ~ | `quarry :: happiness` | -2 | -5 |
| ~ | `silver mine :: happiness` | -2 | -5 |
| ~ | `siege workshop :: cost` | 700s, 3000g | 200s, 500g |
| ~ | `swords master :: cost` | 500s, 5000g | 500s, 4000g |
| ~ | `halberd master :: cost` | 500s, 5000g | 500s, 4000g |
| ~ | `plate armor :: cost` | 500s, 5000g | 500s, 4000g |
| ~ | `stone wall :: cost` | 1500s, 5000g | 1500s, 4000g |
| ~ | `corner towers :: cost` | 1200s, 8000g | 1200s, 5000g |
| ~ | `gate towers :: cost` | 1500s, 8000g | 1500s, 5000g |
| ~ | `admiralty :: cost` | 1500s, 6000g | 1500s, 4000g |
| ~ | `merchant guild :: base_bonus` | 2g | 10g |
| ~ | `merchant guild :: zones_bonus` | 2g | 3g |
| ~ | `merchant guild :: cost` | 3000s, 10000g | 3000s, 8000g |
| ~ | `university :: cost` | 2000s, 10000g | 2000s, 8000g |
| ~ | `cathedral :: cost` | 3000s, 10000g | 3000s, 8000g |
| ~ | `grand mosque :: cost` | 3000s, 10000g | 3000s, 8000g |
| + | `stable :: base_bonus` |  | 2s |
| − | `stable :: req` | granary |  |

### `Defs/economy/exotics.in2` (def; ключей 36 → 36; +0 −0 ~14)

| | ключ | A | B |
|---|---|---|---|
| ~ | `gems :: cost` | 5000g | 3000g |
| ~ | `gems :: importtime` | 120000 | 30000 |
| ~ | `silk :: cost` | 5000g | 3000g |
| ~ | `silk :: importtime` | 120000 | 30000 |
| ~ | `ebony :: cost` | 5000g | 3000g |
| ~ | `ebony :: importtime` | 120000 | 30000 |
| ~ | `ivory :: cost` | 5000g | 3000g |
| ~ | `ivory :: importtime` | 120000 | 30000 |
| ~ | `spices :: cost` | 5000g | 3000g |
| ~ | `spices :: importtime` | 120000 | 30000 |
| ~ | `sugar :: cost` | 5000g | 3000g |
| ~ | `sugar :: importtime` | 120000 | 30000 |
| ~ | `amber :: cost` | 5000g | 3000g |
| ~ | `amber :: importtime` | 120000 | 30000 |

### `Defs/globals.in2` (def; ключей 37 → 43; +6 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `ai :: exotics_gold_threshold` | 7500 | 4500 |
| + | `ai :: max_marshal_count` |  | 8 |
| + | `ai :: max_builder_count` |  | 1 |
| + | `ai :: max_landlord_count` |  | 1 |
| + | `ai :: max_spy_count` |  | 4 |
| + | `ai :: max_cleric_count` |  | 4 |
| + | `ai :: max_trader_count` |  | 4 |

### `Defs/Knights/kingskills.in2` (def; ключей 11 → 11; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `economy :: params` | 10, 20, 30, 1, 3, 5, 10, 20, 30 | 10, 20, 30, 1, 2, 3, 10, 20, 30 |

### `Defs/Knights/skills.in2` (def; ключей 48 → 48; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `ballistics_m :: params` | 25, 50, 100 | 10, 20, 40 |

### `Defs/Misc/econst.in2` (def; ключей 388 → 425; +39 −2 ~22)

| | ключ | A | B |
|---|---|---|---|
| ~ | `constants :: goldpermarket` | 2 | 5 |
| ~ | `constants :: goldpermerchants` | 10 | 30 |
| ~ | `constants :: relattack` | 50 | 10 |
| ~ | `constants :: relharass` | 50 | 10 |
| ~ | `constants :: relsiege` | 100 | 50 |
| ~ | `constants :: relcapture` | 300 | 100 |
| ~ | `constants :: relwarmax` | 600 | 500 |
| ~ | `constants :: relwarmin` | 300 | 200 |
| ~ | `constants :: reltradesign` | 1 | 10 |
| ~ | `constants :: reljoinwar` | 200 | 100 |
| ~ | `constants :: relinvadefirst` | 10 | 50 |
| ~ | `constants :: relinvadelong` | 50 | 10 |
| ~ | `constants :: relhonoralliance` | 200 | 100 |
| ~ | `constants :: governordeinstallforce` | 2400 | 800 |
| ~ | `constants :: kpdkingkilled` | 2 | 1 |
| ~ | `constants :: kpdnoheirs` | 3 | 2 |
| ~ | `constants :: kpdbreaknap` | 1 | 2 |
| ~ | `constants :: kpdbreakalliance` | 1 | 3 |
| ~ | `constants :: kpdattacksoon` | 3 | 5 |
| ~ | `constants :: kpdgrantindependence` | 5 | 2 |
| ~ | `constants :: tax1` | 50 | 5 |
| ~ | `constants :: tax4` | 100 | 10 |
| + | `constants :: goldbase` |  | 10 |
| + | `constants :: traderbonusperlevel` |  | 10 |
| + | `constants :: kdrelhirel` |  | 1000 |
| + | `constants :: kdrelhiper` |  | 25 |
| + | `constants :: kdrellorel` |  | 100 |
| + | `constants :: kdrelloper` |  | 100 |
| + | `constants :: tpks0` |  | -200 |
| + | `constants :: tpks1` |  | -150 |
| + | `constants :: tpks2` |  | -100 |
| + | `constants :: tpks3` |  | -50 |
| + | `constants :: exoticupkeep1` |  | 10 |
| + | `constants :: exoticupkeep2` |  | 30 |
| + | `constants :: exoticupkeep3` |  | 50 |
| + | `constants :: exoticupkeep4` |  | 150 |
| + | `constants :: exoticupkeep5` |  | 300 |
| + | `constants :: exoticupkeep6` |  | 500 |
| + | `constants :: exoticupkeep7plus` |  | 1000 |
| + | `constants :: mpcost1group` |  | 300 |
| + | `constants :: mpcost2group` |  | 600 |
| + | `constants :: mp1s1cost` |  | 50 |
| + | `constants :: mp1s2cost` |  | 100 |
| + | `constants :: mp1s3cost` |  | 150 |
| + | `constants :: mp2s1cost` |  | 100 |
| + | `constants :: mp2s2cost` |  | 200 |
| + | `constants :: mp2s3cost` |  | 300 |
| + | `constants :: mp3s1cost` |  | 200 |
| + | `constants :: mp3s2cost` |  | 300 |
| + | `constants :: mp3s3cost` |  | 400 |
| + | `constants :: mpg1` |  | 2 |
| + | `constants :: mpg2` |  | 4 |
| + | `constants :: mpg3` |  | 6 |
| + | `constants :: mpg4` |  | 8 |
| + | `constants :: mpg5` |  | 10 |
| + | `constants :: mpg1m` |  | 100 |
| + | `constants :: mpg2m` |  | 110 |
| + | `constants :: mpg3m` |  | 125 |
| + | `constants :: mpg4m` |  | 150 |
| + | `constants :: mpg5m` |  | 200 |
| + | `constants :: mpg6m` |  | 400 |
| − | `constants :: goldpervaluable` | 2 |  |
| − | `constants :: goldperexotic` | 10 |  |

### `Defs/Misc/exotics.in2` (def; ключей 39 → 39; +0 −0 ~16)

| | ключ | A | B |
|---|---|---|---|
| ~ | `gems :: cost` | 5000g | 3000g |
| ~ | `gems :: importtime` | 120000 | 30000 |
| ~ | `silk :: cost` | 5000g | 3000g |
| ~ | `silk :: importtime` | 120000 | 30000 |
| ~ | `ebony :: cost` | 5000g | 3000g |
| ~ | `ebony :: importtime` | 120000 | 30000 |
| ~ | `ivory :: cost` | 5000g | 3000g |
| ~ | `ivory :: importtime` | 120000 | 30000 |
| ~ | `spices :: cost` | 5000g | 3000g |
| ~ | `spices :: importtime` | 120000 | 30000 |
| ~ | `sugar :: cost` | 5000g | 3000g |
| ~ | `sugar :: importtime` | 120000 | 30000 |
| ~ | `amber :: cost` | 5000g | 3000g |
| ~ | `amber :: importtime` | 120000 | 30000 |
| ~ | `dyes :: cost` | 5000g | 3000g |
| ~ | `dyes :: importtime` | 120000 | 30000 |

### `Defs/Misc/morale.csv` (table; ключей 139 → 139; +0 −0 ~2)

| | ключ | A | B |
|---|---|---|---|
| ~ | `nightmarch :: max` | -3 | 0 |
| ~ | `nightmarch :: cap` | -3 | 0 |

### `Defs/Quests/unite_bulgaria.ini` (def; ключей 19 → 22; +3 −0 ~0)

| | ключ | A | B |
|---|---|---|---|
| + | `answer_1 :: rename_kingdom_type` |  | Empire |
| + | `answer_1 :: rename_king_title` |  | Tzar |
| + | `answer_1 :: rename_queen_title` |  | Tzarina |

### `Defs/Quests/unite_england.ini` (def; ключей 21 → 24; +3 −0 ~0)

| | ключ | A | B |
|---|---|---|---|
| + | `answer_1 :: rename_kingdom_type` |  | Kingdom |
| + | `answer_1 :: rename_king_title` |  | King |
| + | `answer_1 :: rename_queen_title` |  | Queen |

### `Defs/religion/modifiers.in2` (def; ключей 33 → 33; +0 −0 ~3)

| | ключ | A | B |
|---|---|---|---|
| ~ | `orthodox_dependent :: params` | 20, 0, 30, -3 | 10, 0, 30, -3 |
| ~ | `catholic_excommunicated :: params` | 0, 0, 0, 0 | 0, 0, 0, -2 |
| ~ | `pagan :: params` | -30, 0, 0, 0 | -30, 0, 0, 2 |

### `Defs/Screens/Login/create_user.in2` (def; ключей 58 → 58; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `window/title :: style` | WL_TRANSPARENT\|BL_NOAUTOBACK\|BL_DRAWSHADOW | WL_TRANSPARENT\|BL_NOAUTOBACK\|BL_DRAWSHADOW\|WL_NOMOUSETARGET |

### `Defs/Screens/Login/curr_user.in2` (def; ключей 52 → 52; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `window/title :: style` | WL_TRANSPARENT\|BL_NOAUTOBACK\|BL_DRAWSHADOW | WL_TRANSPARENT\|BL_NOAUTOBACK\|BL_DRAWSHADOW\|WL_NOMOUSETARGET |

### `Defs/Screens/Login/edit_user.in2` (def; ключей 58 → 58; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `window/title :: style` | WL_TRANSPARENT\|BL_NOAUTOBACK\|BL_DRAWSHADOW | WL_TRANSPARENT\|BL_NOAUTOBACK\|BL_DRAWSHADOW\|WL_NOMOUSETARGET |

### `Defs/Screens/Login/pick_user.in2` (def; ключей 60 → 60; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `window/dlg_title :: style` | WL_TRANSPARENT\|BL_NOAUTOBACK\|BL_DRAWSHADOW | WL_TRANSPARENT\|BL_NOAUTOBACK\|BL_DRAWSHADOW\|WL_NOMOUSETARGET |

### `Defs/Screens/Multiplayer/entry_gamespy_wnd.in2` (def; ключей 194 → 194; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `window/games_list_title :: style` | WL_TRANSPARENT\|BL_NOAUTOBACK\|BL_DRAWSHADOW | WL_TRANSPARENT\|BL_NOAUTOBACK\|BL_DRAWSHADOW\|WL_NOMOUSETARGET |

### `Defs/Screens/Multiplayer/entry_local_wnd.in2` (def; ключей 161 → 161; +0 −0 ~2)

| | ключ | A | B |
|---|---|---|---|
| ~ | `window/user_ip :: style` | WL_TRANSPARENT\|BL_NOAUTOBACK | WL_TRANSPARENT\|BL_NOAUTOBACK\|WL_NOMOUSETARGET |
| ~ | `window/games_list_title :: style` | WL_TRANSPARENT\|BL_NOAUTOBACK\|BL_DRAWSHADOW | WL_TRANSPARENT\|BL_NOAUTOBACK\|BL_DRAWSHADOW\|WL_NOMOUSETARGET |

### `Defs/Screens/Multiplayer/entry_tcpip_wnd.in2` (def; ключей 127 → 127; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `window/user_ip :: style` | WL_TRANSPARENT\|BL_NOAUTOBACK | WL_TRANSPARENT\|BL_NOAUTOBACK\|WL_NOMOUSETARGET |

### `Defs/Screens/Multiplayer/plr_panel_left.in2` (def; ключей 67 → 67; +0 −0 ~2)

| | ключ | A | B |
|---|---|---|---|
| ~ | `window/plr_title :: wndrectwh` | 48, 15, 150, 25 | 74, 13, 150, 25 |
| ~ | `window/plr_name :: wndrectwh` | 48, 32, 150, 25 | 74, 31, 150, 25 |

### `Defs/Screens/Multiplayer/plr_panel_right.in2` (def; ключей 67 → 67; +0 −0 ~2)

| | ключ | A | B |
|---|---|---|---|
| ~ | `window/plr_title :: wndrectwh` | 56, 15, 150, 25 | 34, 15, 150, 25 |
| ~ | `window/plr_name :: wndrectwh` | 56, 32, 150, 25 | 34, 32, 150, 25 |

### `Defs/Screens/Multiplayer/selectarmy.in2` (def; ключей 103 → 103; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `window :: wndrectwh` | 255, 169, 522, 378 | 255, 130, 522, 378 |

### `Defs/Screens/PlayWnd/bottom_wnd_castle_world.in2` (def; ключей 509 → 511; +2 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `window/nomarshal :: style` | WL_TRANSPARENT\|BL_NOAUTOBACK\|BL_DRAWSHADOW\|BL_MULTILINE | WL_TRANSPARENT\|BL_NOAUTOBACK\|BL_DRAWSHADOW\|BL_MULTILINE\|WL_NOMOUSETARGET |
| + | `window :: nm_red` |  | 255, 0, 0, 255 |
| + | `window :: nm_green` |  | 255, 255, 255, 255 |

### `Defs/Screens/PlayWnd/enemy_stats_econ.in2` (def; ключей 161 → 161; +0 −0 ~3)

| | ключ | A | B |
|---|---|---|---|
| ~ | `window/power :: id` | 15103 | 15104 |
| ~ | `window/provinces :: id` | 15104 | 15105 |
| ~ | `window/trade :: id` | 15105 | 15106 |

### `Defs/Screens/PlayWnd/pause_wnd.in2` (def; ключей 17 → 17; +0 −0 ~4)

| | ключ | A | B |
|---|---|---|---|
| ~ | `window :: pos_world` | 824, 42 | 805, 56 |
| ~ | `window :: pos_battle` | 770, 70 | 770, 80 |
| ~ | `window :: pos_election` | 824, 0 | 824, 8 |
| ~ | `window/pause_txt :: font` | playwnd | arial_12 |

### `Defs/Screens/PlayWnd/pick_mercenary_squad.in2` (def; ключей 24 → 24; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `window :: wndrectwh` | 201, 414, 441, 258 | 201, 415, 441, 258 |

### `Defs/Screens/PlayWnd/politmaplegendassets.in2` (def; ключей 76 → 76; +0 −0 ~5)

| | ключ | A | B |
|---|---|---|---|
| ~ | `window :: wndrectwh` | 663, 303, 348, 250 | 600, 303, 348, 250 |
| ~ | `window/assets_assets :: wndrectwh` | 66, 57, 260, 30 | 66, 54, 260, 30 |
| ~ | `window/assets_val :: wndrectwh` | 66, 99, 260, 30 | 66, 96, 260, 30 |
| ~ | `window/assets_val_stripe :: wndrectwh` | 66, 141, 260, 30 | 66, 137, 260, 30 |
| ~ | `window/assets_exo :: wndrectwh` | 67, 183, 260, 30 | 67, 179, 260, 30 |

### `Defs/Screens/PlayWnd/politmaplegendbuildings.in2` (def; ключей 87 → 87; +0 −0 ~6)

| | ключ | A | B |
|---|---|---|---|
| ~ | `window :: wndrectwh` | 663, 217, 348, 336 | 600, 217, 348, 336 |
| ~ | `window/buildings_avail :: wndrectwh` | 66, 57, 260, 30 | 66, 54, 260, 30 |
| ~ | `window/buildings_can :: wndrectwh` | 67, 100, 260, 30 | 67, 96, 260, 30 |
| ~ | `window/buildings_enemy_avail :: wndrectwh` | 68, 141, 260, 30 | 68, 138, 260, 30 |
| ~ | `window/buildings_enemy_can :: wndrectwh` | 69, 184, 260, 30 | 69, 179, 260, 30 |
| ~ | `window/buildings_progress :: wndrectwh` | 79, 262, 260, 30 | 79, 254, 260, 30 |

### `Defs/Screens/PlayWnd/politmaplegendrelation.in2` (def; ключей 141 → 141; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `window :: wndrectwh` | 663, 177, 348, 376 | 600, 177, 348, 376 |

### `Defs/Screens/PlayWnd/politmaplegendreligion.in2` (def; ключей 120 → 120; +0 −0 ~8)

| | ключ | A | B |
|---|---|---|---|
| ~ | `window :: wndrectwh` | 663, 127, 348, 426 | 600, 127, 348, 426 |
| ~ | `window/religion_cat :: wndrectwh` | 66, 57, 260, 30 | 66, 55, 260, 30 |
| ~ | `window/religion_cat_ex :: wndrectwh` | 66, 99, 260, 30 | 66, 96, 260, 30 |
| ~ | `window/religion_ort :: wndrectwh` | 66, 141, 260, 30 | 66, 139, 260, 30 |
| ~ | `window/religion_ort_ind :: wndrectwh` | 66, 184, 260, 30 | 66, 181, 260, 30 |
| ~ | `window/religion_muslim :: wndrectwh` | 66, 226, 260, 30 | 66, 223, 260, 30 |
| ~ | `window/religion_pagan :: wndrectwh` | 67, 269, 260, 30 | 66, 264, 260, 30 |
| ~ | `window/religion_realm :: style` | WL_TRANSPARENT\|BL_NOAUTOBACK\|BL_DRAWSHADOW\|BL_MULTILINE | WL_TRANSPARENT\|BL_NOAUTOBACK\|BL_DRAWSHADOW\|BL_MULTILINE\|WL_NOMOUSETARGET |

### `Defs/Screens/PlayWnd/politmaplegendrevolt.in2` (def; ключей 74 → 74; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `window :: wndrectwh` | 663, 281, 348, 272 | 600, 281, 348, 272 |

### `Defs/Screens/PlayWnd/politmaplegendstance.in2` (def; ключей 87 → 87; +0 −0 ~6)

| | ключ | A | B |
|---|---|---|---|
| ~ | `window :: wndrectwh` | 663, 246, 348, 307 | 600, 246, 348, 307 |
| ~ | `window/stance_war :: wndrectwh` | 66, 57, 260, 30 | 66, 53, 260, 30 |
| ~ | `window/stance_peace :: wndrectwh` | 67, 100, 260, 30 | 66, 95, 260, 30 |
| ~ | `window/stance_trade :: wndrectwh` | 66, 141, 260, 30 | 66, 137, 260, 30 |
| ~ | `window/stance_na :: wndrectwh` | 67, 182, 260, 30 | 66, 179, 260, 30 |
| ~ | `window/stance_alliance :: wndrectwh` | 67, 223, 260, 30 | 66, 222, 260, 30 |

### `Defs/Screens/PlayWnd/politmaplegendunits.in2` (def; ключей 87 → 87; +0 −0 ~4)

| | ключ | A | B |
|---|---|---|---|
| ~ | `window :: wndrectwh` | 663, 217, 348, 336 | 600, 217, 348, 336 |
| ~ | `window/units_avail :: wndrectwh` | 66, 57, 260, 30 | 66, 55, 260, 30 |
| ~ | `window/units_can :: wndrectwh` | 67, 100, 260, 30 | 67, 96, 260, 30 |
| ~ | `window/units_unavail :: wndrectwh` | 72, 260, 260, 30 | 72, 253, 260, 30 |

### `Defs/Screens/PlayWnd/politmaplegendvassals.in2` (def; ключей 109 → 109; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `window :: wndrectwh` | 663, 127, 348, 426 | 600, 127, 348, 426 |

### `Defs/Screens/PlayWnd/realmicons.in2` (def; ключей 53 → 54; +1 −0 ~0)

| | ключ | A | B |
|---|---|---|---|
| + | `realms :: harbour2` |  | Images/Screens/PlayWnd/Realm Icons/realms/harbour2.rle |

### `Defs/Screens/PlayWnd/rollassets.in2` (def; ключей 23 → 23; +0 −0 ~2)

| | ключ | A | B |
|---|---|---|---|
| ~ | `window/child_0 :: wndrectwh` | 5, 10, 58, 58 | 5, 5, 58, 58 |
| ~ | `window/child_1 :: wndrectwh` | 80, 10, 350, 300 | 80, 5, 350, 300 |

### `Defs/Screens/PlayWnd/rollbuildings.in2` (def; ключей 23 → 23; +0 −0 ~2)

| | ключ | A | B |
|---|---|---|---|
| ~ | `window/child_0 :: wndrectwh` | 5, 10, 66, 42 | 5, 5, 66, 42 |
| ~ | `window/child_1 :: wndrectwh` | 80, 10, 350, 300 | 80, 5, 350, 300 |

### `Defs/Screens/PlayWnd/start_europe.in2` (def; ключей 255 → 255; +0 −0 ~3)

| | ключ | A | B |
|---|---|---|---|
| ~ | `window/easy :: wndrectwh` | 860, 390, 100, 23 | 860, 385, 100, 33 |
| ~ | `window/normal :: wndrectwh` | 860, 430, 100, 23 | 860, 425, 100, 33 |
| ~ | `window/hard :: wndrectwh` | 860, 471, 100, 23 | 860, 466, 100, 33 |

### `Defs/Terrain/Close/87-water deep.in2` (def; ключей 8 → 9; +1 −0 ~0)

| | ключ | A | B |
|---|---|---|---|
| + | `texture :: type` |  | anim |

### `Defs/Terrain/Close/88-water medium.in2` (def; ключей 8 → 9; +1 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `texture :: image` | images/terrain/close/water/water deep.bmp | images/terrain/close/water/water medium.bmp |
| + | `texture :: type` |  | anim |

### `Defs/Terrain/Close/89-water med-sh.in2` (def; ключей 8 → 9; +1 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `texture :: image` | images/terrain/close/water/water deep.bmp | images/terrain/close/water/water med sh.bmp |
| + | `texture :: type` |  | anim |

### `Defs/Terrain/Close/90-water shallow.in2` (def; ключей 8 → 9; +1 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `texture :: image` | images/terrain/close/water/water deep.bmp | images/terrain/close/water/water shallow.bmp |
| + | `texture :: type` |  | anim |

### `Defs/Terrain/Close/92-river deep.in2` (def; ключей 7 → 8; +1 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `texture :: image` | images/terrain/close/water/water deep.bmp | images/terrain/close/river/river_deep.bmp |
| + | `texture :: type` |  | anim |

### `Defs/Terrain/Close/93-river middle.in2` (def; ключей 8 → 9; +1 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `texture :: image` | images/terrain/close/water/water deep.bmp | images/terrain/close/river/river_middle.bmp |
| + | `texture :: type` |  | anim |

### `Defs/Units/Military/bonuses.ini` (def; ключей 29 → 31; +3 −1 ~4)

| | ключ | A | B |
|---|---|---|---|
| ~ | `groups :: bolt` | crossbowman | crossbowman, heavy crossbow |
| ~ | `spear :: cavalry` | 100m | 200m |
| ~ | `infmeleenospear :: halberdier` | 70m | 100m |
| ~ | `bolt :: heavyarmor` | 100r | 150r |
| + | `groups :: camel` |  | camel rider |
| + | `camel :: [section]` |  |  |
| + | `camel :: cavalry` |  | 300m |
| − | `dump :: []` | InfNoSpear |  |

### `Defs/Units/Military/knight1.unit` (def; ключей 40 → 43; +3 −0 ~0)

| | ключ | A | B |
|---|---|---|---|
| + | `object/sounds :: sq_march` |  | sounds/squad loops/cavalry/march/ |
| + | `object/sounds :: sq_run` |  | sounds/squad loops/cavalry/run/ |
| + | `object/sounds :: sq_charge` |  | sounds/squad loops/cavalry/charge/ |

### `Defs/Units/Military/mp_metagroups.ini` (def; ключей 13 → 13; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `groups :: british` | militia, swordsman, man at arms, archer, longbowman, hobilar, feudal knight, spearman, highlander, MP_SIEGE | militia, swordsman, man at arms, archer, longbowman, hobilar, spearman, highlander, MP_SIEGE |

### `Defs/Units/Military/Units.txt` (table; ключей 863 → 899; +36 −0 ~74)

| | ключ | A | B |
|---|---|---|---|
| ~ | `man at arms :: CTK melee` | 80 | 70 |
| ~ | `templar :: DFNCE (m,r)` | 10 | 30 |
| ~ | `templar :: CTK melee` | 140 | 160 |
| ~ | `templar :: MP  COST` | 800 | 700 |
| ~ | `templar :: MRL` | +3 | +5 |
| ~ | `highlander :: CTK melee` | 70 | 80 |
| ~ | `highlander :: RUN SPEED` | 60 | 70 |
| ~ | `norman :: SQUAD SIZE` | 30 | 40 |
| ~ | `teutonic champion :: CTK melee` | 120 | 140 |
| ~ | `teutonic champion :: SQUAD SIZE` | 20 | 25 |
| ~ | `teutonic champion :: MP  COST` | 800 | 700 |
| ~ | `teutonic champion :: WALK SPEED` | 20 | 30 |
| ~ | `teutonic champion :: RUN SPEED` | 50 | 60 |
| ~ | `teutonic champion :: MRL` | +5 | +3 |
| ~ | `halberdier :: MP  COST` | 500 | 600 |
| ~ | `archer :: CTK ranged` | 80 | 50 |
| ~ | `crossbowman :: CTK ranged` | 100 | 70 |
| ~ | `crossbowman :: RANGE` | 250, 600 | 200, 600 |
| ~ | `longbowman :: CTK ranged` | 140 | 60 |
| ~ | `longbowman :: RANGE` | 300, 900 | 300, 800 |
| ~ | `janissary :: CTK ranged` | 80 | 50 |
| ~ | `cavalry :: GOLD  COST` | 1000 | 800 |
| ~ | `mongol :: CTK ranged` | 100 | 65 |
| ~ | `mongol :: RUN SPEED` | 120 | 140 |
| ~ | `horse archer :: CTK ranged` | 60 | 50 |
| ~ | `cataphract :: CTK melee` | 250 | 240 |
| ~ | `cataphract :: GOLD  COST` | 1800 | 1500 |
| ~ | `cataphract :: RUN SPEED` | 100 | 110 |
| ~ | `feudal knight :: GOLD  COST` | 2000 | 1800 |
| ~ | `feudal knight :: SPECIAL` | autocharge | autocharge, defence_low_in_forest, attack_low_in_forest |
| ~ | `boyar :: GOLD  COST` | 1500 | 1200 |
| ~ | `boyar :: MP  COST` | 900 | 800 |
| ~ | `camel rider :: SQUAD SIZE` | 20 | 15 |
| ~ | `camel rider :: RUN SPEED` | 100 | 110 |
| ~ | `ladderman :: WALK SPEED` | 20 | 30 |
| ~ | `castle guard :: ATTRN (d,a)` | n | 0 |
| ~ | `ballista :: HP` | 300 | 600 |
| ~ | `ballista :: CTK ranged` | 800 | 700 |
| ~ | `catapult :: HP` | 300 | 1000 |
| ~ | `catapult :: RANGE` | 400, 800 | 400, 850 |
| ~ | `trebuchet :: HP` | 500 | 2000 |
| ~ | `trebuchet :: RANGE` | 400, 1000 | 400, 1100 |
| ~ | `battering ram :: HP` | 1000 | 4000 |
| ~ | `battering ram :: DMG melee` | 200 | 500 |
| ~ | `guard_towerunit :: CTK ranged` | 400 | 600 |
| ~ | `desert archer :: CTK ranged` | 80 | 50 |
| ~ | `desert cavalry :: SQUAD SIZE` | 15 | 20 |
| ~ | `desert cavalry :: GOLD  COST` | 1000 | 700 |
| ~ | `varangian :: DFNCE (m,r)` | 20 | 40 |
| ~ | `pronoi :: GOLD  COST` | 800 | 900 |
| ~ | `steppe cavalry :: CTK ranged` | 80 | 60 |
| ~ | `steppe cavalry :: RUN SPEED` | 120 | 140 |
| ~ | `ghulam cavalry :: CTK melee` | 180 | 200 |
| ~ | `ghulam cavalry :: GOLD  COST` | 1200 | 1000 |
| ~ | `ghulam cavalry :: MP  COST` | 900 | 800 |
| ~ | `slav bowman :: CTK ranged` | 50 | 30 |
| ~ | `slav bowman :: RANGE` | 250, 700 | 250, 600 |
| ~ | `roman infantry :: MP  COST` | 400 | 500 |
| ~ | `heavy crossbow :: CTK ranged` | 150 | 70 |
| ~ | `heavy crossbow :: MP  COST` | 1000 | 800 |
| ~ | `heavy crossbow :: RANGE` | 200, 700 | 200, 600 |
| ~ | `jinetes :: GOLD  COST` | 700 | 900 |
| ~ | `heavy archer :: CTK ranged` | 80 | 60 |
| ~ | `heavy swordsman :: GOLD  COST` | 400 | 500 |
| ~ | `spahia :: SQUAD SIZE` | 20 | 15 |
| ~ | `spahia :: GOLD  COST` | 1200 | 800 |
| ~ | `spahia :: MP  COST` | 600 | 700 |
| ~ | `bowman :: CTK ranged` | 40 | 30 |
| ~ | `bowman :: RANGE` | 250, 700 | 250, 600 |
| ~ | `crusader cavalry :: DFNCE (m,r)` | 50 | 30 |
| ~ | `crusader crossbow :: CTK ranged` | 150 | 80 |
| ~ | `mameluk :: CTK melee` | 120 | 140 |
| ~ | `mameluk :: SQUAD SIZE` | 20 | 15 |
| ~ | `mameluk :: MP  COST` | 800 | 700 |
| + | `swordsman :: SPECIAL` |  | attack_hi_in_forest |
| + | `highlander :: SPECIAL` |  | attack_hi_in_forest |
| + | `norman :: MRL` |  | +3 |
| + | `viking :: SPECIAL` |  | attack_hi_in_forest |
| + | `cavalry :: SPECIAL` |  | defence_low_in_forest, attack_low_in_forest |
| + | `hobilar :: SPECIAL` |  | defence_low_in_forest, attack_low_in_forest |
| + | `mongol :: SPECIAL` |  | defence_low_in_forest, attack_low_in_forest |
| + | `horse archer :: SPECIAL` |  | defence_low_in_forest, attack_low_in_forest |
| + | `cataphract :: SPECIAL` |  | defence_low_in_forest, attack_low_in_forest |
| + | `boyar :: SPECIAL` |  | defence_low_in_forest, attack_low_in_forest |
| + | `camel rider :: SPECIAL` |  | defence_low_in_forest, attack_low_in_forest |
| + | `ladderman :: DFNCE (m,r)` |  | 80 |
| + | `ballista :: RANGE` |  | 300, 700 |
| + | `catapult tower :: HP` |  | 2000 |
| + | `desert archer :: RANGE` |  | 250, 700 |
| + | `desert archer :: WALK SPEED` |  | 30 |
| + | `desert archer :: RUN SPEED` |  | 60 |
| + | `desert cavalry :: WALK SPEED` |  | 70 |
| + | `desert cavalry :: RUN SPEED` |  | 140 |
| + | `desert cavalry :: SPECIAL` |  | defence_low_in_forest, attack_low_in_forest |
| + | `pronoi :: WALK SPEED` |  | 70 |
| + | `pronoi :: RUN SPEED` |  | 120 |
| + | `pronoi :: SPECIAL` |  | defence_low_in_forest, attack_low_in_forest |
| + | `steppe cavalry :: RANGE` |  | 250, 700 |
| + | `steppe cavalry :: SPECIAL` |  | defence_low_in_forest, attack_low_in_forest |
| + | `ghulam cavalry :: SPECIAL` |  | defence_low_in_forest, attack_low_in_forest |
| + | `slav bowman :: SPECIAL` |  | defence_hi_in_forest |
| + | `slav axeman :: SPECIAL` |  | attack_hi_in_forest, defence_hi_in_forest |
| + | `jinetes :: SPECIAL` |  | defence_low_in_forest, attack_low_in_forest |
| + | `spahia :: SPECIAL` |  | defence_low_in_forest, attack_low_in_forest |
| + | `bowman :: SPECIAL` |  | defence_hi_in_forest |
| + | `axeman :: SPECIAL` |  | attack_hi_in_forest, defence_hi_in_forest |
| + | `crusader cavalry :: SPECIAL` |  | defence_low_in_forest, attack_low_in_forest |
| + | `crusader crossbow :: MRL` |  | +3 |
| + | `mameluk :: DFNCE (m,r)` |  | 20 |
| + | `mameluk :: SPECIAL` |  | defence_low_in_forest, attack_low_in_forest |

### `Defs/Units/Military/Units.xls` (бинарный: 26112 → 26112 байт)

### `Maps/Europe/kings/hungary;1000.txt` (def; ключей 15 → 15; +2 −2 ~0)

| | ключ | A | B |
|---|---|---|---|
| + | `princess_2 :: [section]` |  |  |
| + | `princess_2 :: name` |  | Judit |
| − | `princess_1#2 :: [section]` |  |  |
| − | `princess_1#2 :: name` | Judit |  |

### `Maps/Europe/map/realms_climate.ini` (def; ключей 56 → 56; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `climate :: nicaea` | palms | snow |

### `Maps/Europe/map/TrainUnits.xls` (бинарный: 86016 → 86016 байт)

### `Maps/Europe/minimap/big.bmp` (бинарный: 980066 → 980066 байт)

### `Maps/Europe/minimap/mid.bmp` (бинарный: 245066 → 245066 байт)

### `Maps/Europe/minimap/mini.bmp` (бинарный: 55662 → 55662 байт)

### `Maps/Templates/field 1/map/bushes.ini` (def; ключей 224 → 255; +216 −185 ~20)

| | ключ | A | B |
|---|---|---|---|
| ~ | `46 :: id` | bush6 | bush14 |
| ~ | `46 :: pos` | 5417, 2621 | 6254, 1521 |
| ~ | `121 :: id` | bush2 | bush13 |
| ~ | `121 :: pos` | 8459, 4152 | 7127, 3449 |
| ~ | `122 :: id` | bush12 | bush13 |
| ~ | `122 :: pos` | 8708, 4544 | 7240, 3421 |
| ~ | `123 :: id` | bush14 | bush12 |
| ~ | `123 :: pos` | 8899, 4392 | 7182, 3530 |
| ~ | `289 :: id` | bush4 | bush12 |
| ~ | `289 :: pos` | 3162, 6271 | 6268, 4679 |
| ~ | `290 :: id` | bush4 | bush13 |
| ~ | `290 :: pos` | 3111, 6234 | 8041, 4905 |
| ~ | `295 :: id` | bush4 | bush10 |
| ~ | `295 :: pos` | 7651, 6380 | 9514, 4665 |
| ~ | `296 :: id` | bush14 | bush10 |
| ~ | `296 :: pos` | 7843, 6540 | 9247, 4648 |
| ~ | `297 :: id` | bush14 | bush17 |
| ~ | `297 :: pos` | 7978, 6464 | 9484, 4833 |
| ~ | `298 :: id` | bush16 | bush17 |
| ~ | `298 :: pos` | 7910, 6338 | 9218, 4761 |
| + | `26 :: [section]` |  |  |
| + | `26 :: id` |  | bush10 |
| + | `26 :: pos` |  | 5331, 781 |
| + | `26 :: realm` |  | 1 |
| + | `28 :: [section]` |  |  |
| + | `28 :: id` |  | bush1 |
| + | `28 :: pos` |  | 5284, 984 |
| + | `28 :: realm` |  | 1 |
| + | `47 :: [section]` |  |  |
| + | `47 :: id` |  | bush14 |
| + | `47 :: pos` |  | 3872, 1592 |
| + | `47 :: realm` |  | 1 |
| + | `48 :: [section]` |  |  |
| + | `48 :: id` |  | bush9 |
| + | `48 :: pos` |  | 3980, 1568 |
| + | `48 :: realm` |  | 1 |
| + | `49 :: [section]` |  |  |
| + | `49 :: id` |  | bush13 |
| + | `49 :: pos` |  | 4001, 1598 |
| + | `49 :: realm` |  | 1 |
| + | `50 :: [section]` |  |  |
| + | `50 :: id` |  | bush13 |
| + | `50 :: pos` |  | 3929, 1585 |
| + | `50 :: realm` |  | 1 |
| + | `51 :: [section]` |  |  |
| + | `51 :: id` |  | bush16 |
| + | `51 :: pos` |  | 3909, 1669 |
| + | `51 :: realm` |  | 1 |
| + | `52 :: [section]` |  |  |
| + | `52 :: id` |  | bush10 |
| + | `52 :: pos` |  | 3962, 1611 |
| + | `52 :: realm` |  | 1 |
| + | `53 :: [section]` |  |  |
| + | `53 :: id` |  | bush8 |
| + | `53 :: pos` |  | 3962, 1686 |
| + | `53 :: realm` |  | 1 |
| + | `63 :: [section]` |  |  |
| + | `63 :: id` |  | bush12 |
| + | `63 :: pos` |  | 4087, 2337 |
| + | `63 :: realm` |  | 1 |
| + | `77 :: [section]` |  |  |
| + | `77 :: id` |  | bush4 |
| + | `77 :: pos` |  | 5585, 2100 |
| + | `77 :: realm` |  | 1 |
| + | `155 :: [section]` |  |  |
| + | `155 :: id` |  | bush4 |
| + | `155 :: pos` |  | 3142, 3717 |
| + | `155 :: realm` |  | 1 |
| + | `156 :: [section]` |  |  |
| + | `156 :: id` |  | bush4 |
| + | `156 :: pos` |  | 3197, 3770 |
| + | `156 :: realm` |  | 1 |
| + | `157 :: [section]` |  |  |
| + | `157 :: id` |  | bush4 |
| + | `157 :: pos` |  | 3100, 3764 |
| + | `157 :: realm` |  | 1 |
| + | `158 :: [section]` |  |  |
| + | `158 :: id` |  | bush4 |
| + | `158 :: pos` |  | 3160, 3816 |
| + | `158 :: realm` |  | 1 |
| + | `159 :: [section]` |  |  |
| + | `159 :: id` |  | bush4 |
| + | `159 :: pos` |  | 3166, 3752 |
| + | `159 :: realm` |  | 1 |
| + | `160 :: [section]` |  |  |
| + | `160 :: id` |  | bush4 |
| + | `160 :: pos` |  | 3128, 3797 |
| + | `160 :: realm` |  | 1 |
| + | `221 :: [section]` |  |  |
| + | `221 :: id` |  | bush4 |
| + | `221 :: pos` |  | 2866, 4225 |
| + | `221 :: realm` |  | 1 |
| + | `222 :: [section]` |  |  |
| + | `222 :: id` |  | bush4 |
| + | `222 :: pos` |  | 2889, 4175 |
| + | `222 :: realm` |  | 1 |
| + | `223 :: [section]` |  |  |
| + | `223 :: id` |  | bush4 |
| + | `223 :: pos` |  | 2939, 4176 |
| + | `223 :: realm` |  | 1 |
| + | `252 :: [section]` |  |  |
| + | `252 :: id` |  | bush13 |
| + | `252 :: pos` |  | 9398, 4422 |
| + | `252 :: realm` |  | 1 |
| + | `253 :: [section]` |  |  |
| + | `253 :: id` |  | bush13 |
| + | `253 :: pos` |  | 9234, 4576 |
| + | `253 :: realm` |  | 1 |
| + | `254 :: [section]` |  |  |
| + | `254 :: id` |  | bush14 |
| + | `254 :: pos` |  | 9407, 4544 |
| + | `254 :: realm` |  | 1 |
| + | `255 :: [section]` |  |  |
| + | `255 :: id` |  | bush10 |
| + | `255 :: pos` |  | 9305, 4498 |
| + | `255 :: realm` |  | 1 |
| + | `256 :: [section]` |  |  |
| + | `256 :: id` |  | bush17 |
| + | `256 :: pos` |  | 9365, 4584 |
| + | `256 :: realm` |  | 1 |
| + | `257 :: [section]` |  |  |
| + | `257 :: id` |  | bush17 |
| + | `257 :: pos` |  | 9546, 4568 |
| + | `257 :: realm` |  | 1 |
| + | `279 :: [section]` |  |  |
| + | `279 :: id` |  | bush4 |
| + | `279 :: pos` |  | 4979, 5086 |
| + | `279 :: realm` |  | 1 |
| + | `280 :: [section]` |  |  |
| + | `280 :: id` |  | bush4 |
| + | `280 :: pos` |  | 5046, 5046 |
| + | `280 :: realm` |  | 1 |
| + | `281 :: [section]` |  |  |
| + | `281 :: id` |  | bush4 |
| + | `281 :: pos` |  | 5048, 5119 |
| + | `281 :: realm` |  | 1 |
| + | `284 :: [section]` |  |  |
| + | `284 :: id` |  | bush13 |
| + | `284 :: pos` |  | 5985, 4641 |
| + | `284 :: realm` |  | 1 |
| + | `285 :: [section]` |  |  |
| + | `285 :: id` |  | bush6 |
| + | `285 :: pos` |  | 6104, 4787 |
| + | `285 :: realm` |  | 1 |
| + | `291 :: [section]` |  |  |
| + | `291 :: id` |  | bush13 |
| + | `291 :: pos` |  | 8064, 4898 |
| + | `291 :: realm` |  | 1 |
| + | `292 :: [section]` |  |  |
| + | `292 :: id` |  | bush12 |
| + | `292 :: pos` |  | 8024, 4880 |
| + | `292 :: realm` |  | 1 |
| + | `293 :: [section]` |  |  |
| + | `293 :: id` |  | bush8 |
| + | `293 :: pos` |  | 8392, 5092 |
| + | `293 :: realm` |  | 1 |
| + | `294 :: [section]` |  |  |
| + | `294 :: id` |  | bush12 |
| + | `294 :: pos` |  | 9375, 4661 |
| + | `294 :: realm` |  | 1 |
| + | `299 :: [section]` |  |  |
| + | `299 :: id` |  | bush17 |
| + | `299 :: pos` |  | 9316, 4874 |
| + | `299 :: realm` |  | 1 |
| + | `300 :: [section]` |  |  |
| + | `300 :: id` |  | bush2 |
| + | `300 :: pos` |  | 9518, 4759 |
| + | `300 :: realm` |  | 1 |
| + | `301 :: [section]` |  |  |
| + | `301 :: id` |  | bush7 |
| + | `301 :: pos` |  | 9380, 4797 |
| + | `301 :: realm` |  | 1 |
| + | `302 :: [section]` |  |  |
| + | `302 :: id` |  | bush10 |
| + | `302 :: pos` |  | 9449, 4909 |
| + | `302 :: realm` |  | 1 |
| + | `303 :: [section]` |  |  |
| + | `303 :: id` |  | bush7 |
| + | `303 :: pos` |  | 9557, 4865 |
| + | `303 :: realm` |  | 1 |
| + | `304 :: [section]` |  |  |
| + | `304 :: id` |  | bush7 |
| + | `304 :: pos` |  | 9624, 4682 |
| + | `304 :: realm` |  | 1 |
| + | `305 :: [section]` |  |  |
| + | `305 :: id` |  | bush8 |
| + | `305 :: pos` |  | 9447, 4646 |
| + | `305 :: realm` |  | 1 |
| + | `326 :: [section]` |  |  |
| + | `326 :: id` |  | bush10 |
| + | `326 :: pos` |  | 8382, 5145 |
| + | `326 :: realm` |  | 1 |
| + | `327 :: [section]` |  |  |
| + | `327 :: id` |  | bush14 |
| + | `327 :: pos` |  | 8460, 5142 |
| + | `327 :: realm` |  | 1 |
| + | `328 :: [section]` |  |  |
| + | `328 :: id` |  | bush11 |
| + | `328 :: pos` |  | 8439, 5200 |
| + | `328 :: realm` |  | 1 |
| … | ещё 221 строк | | |

### `Maps/Templates/field 1/map/grobj.ini` (def; ключей 336 → 368; +332 −300 ~18)

| | ключ | A | B |
|---|---|---|---|
| ~ | `2 :: id` | cftree2 | cftree3 |
| ~ | `2 :: pos` | 4862, 917 | 4565, 720 |
| ~ | `10 :: id` | papur6 | dry_pine1 |
| ~ | `10 :: pos` | 5043, 958 | 4801, 623 |
| ~ | `11 :: id` | papur9 | dry_pine3 |
| ~ | `11 :: pos` | 5067, 973 | 4692, 682 |
| ~ | `161 :: id` | apple_tree | cstone8 |
| ~ | `161 :: pos` | 7328, 5024 | 3246, 4057 |
| ~ | `162 :: id` | apple_tree | cstone5 |
| ~ | `162 :: pos` | 7616, 5088 | 3219, 4090 |
| ~ | `188 :: id` | papur1 | cftree7 |
| ~ | `188 :: pos` | 1348, 5269 | 8827, 3953 |
| ~ | `325 :: id` | cftree2 | rock17 |
| ~ | `325 :: pos` | 5915, 7060 | 7417, 5628 |
| ~ | `344 :: id` | dry_pine4 | rock20 |
| ~ | `344 :: pos` | 3471, 7563 | 2011, 5967 |
| ~ | `350 :: id` | dry_pine1 | bigrock1 |
| ~ | `350 :: pos` | 3845, 7451 | 7298, 5669 |
| + | `27 :: [section]` |  |  |
| + | `27 :: id` |  | dry_pine1 |
| + | `27 :: pos` |  | 5153, 828 |
| + | `27 :: realm` |  | 1 |
| + | `29 :: [section]` |  |  |
| + | `29 :: id` |  | rock22 |
| + | `29 :: pos` |  | 5716, 866 |
| + | `29 :: realm` |  | 1 |
| + | `30 :: [section]` |  |  |
| + | `30 :: id` |  | rock5 |
| + | `30 :: pos` |  | 5674, 852 |
| + | `30 :: realm` |  | 1 |
| + | `68 :: [section]` |  |  |
| + | `68 :: id` |  | cftree9 |
| + | `68 :: pos` |  | 4521, 2339 |
| + | `68 :: realm` |  | 1 |
| + | `73 :: [section]` |  |  |
| + | `73 :: id` |  | grave8 |
| + | `73 :: pos` |  | 5608, 2150 |
| + | `73 :: realm` |  | 1 |
| + | `82 :: [section]` |  |  |
| + | `82 :: id` |  | papstone4 |
| + | `82 :: pos` |  | 3289, 2890 |
| + | `82 :: realm` |  | 1 |
| + | `83 :: [section]` |  |  |
| + | `83 :: id` |  | cstone7 |
| + | `83 :: pos` |  | 3321, 2928 |
| + | `83 :: realm` |  | 1 |
| + | `84 :: [section]` |  |  |
| + | `84 :: id` |  | quarry_3 |
| + | `84 :: pos` |  | 5455, 2721 |
| + | `84 :: realm` |  | 1 |
| + | `107 :: [section]` |  |  |
| + | `107 :: id` |  | rock16 |
| + | `107 :: pos` |  | 2618, 3546 |
| + | `107 :: realm` |  | 1 |
| + | `108 :: [section]` |  |  |
| + | `108 :: id` |  | rock5 |
| + | `108 :: pos` |  | 2642, 3525 |
| + | `108 :: realm` |  | 1 |
| + | `170 :: [section]` |  |  |
| + | `170 :: id` |  | dry_pine2 |
| + | `170 :: pos` |  | 3787, 3889 |
| + | `170 :: realm` |  | 1 |
| + | `171 :: [section]` |  |  |
| + | `171 :: id` |  | dry_pine3 |
| + | `171 :: pos` |  | 3836, 3909 |
| + | `171 :: realm` |  | 1 |
| + | `172 :: [section]` |  |  |
| + | `172 :: id` |  | dry_pine4 |
| + | `172 :: pos` |  | 3750, 3939 |
| + | `172 :: realm` |  | 1 |
| + | `173 :: [section]` |  |  |
| + | `173 :: id` |  | cftree2 |
| + | `173 :: pos` |  | 3820, 3949 |
| + | `173 :: realm` |  | 1 |
| + | `174 :: [section]` |  |  |
| + | `174 :: id` |  | dry_pine3 |
| + | `174 :: pos` |  | 3777, 3914 |
| + | `174 :: realm` |  | 1 |
| + | `175 :: [section]` |  |  |
| + | `175 :: id` |  | cftree2 |
| + | `175 :: pos` |  | 8640, 3953 |
| + | `175 :: realm` |  | 1 |
| + | `176 :: [section]` |  |  |
| + | `176 :: id` |  | cftree3 |
| + | `176 :: pos` |  | 8464, 3809 |
| + | `176 :: realm` |  | 1 |
| + | `177 :: [section]` |  |  |
| + | `177 :: id` |  | cftree1 |
| + | `177 :: pos` |  | 8415, 3963 |
| + | `177 :: realm` |  | 1 |
| + | `178 :: [section]` |  |  |
| + | `178 :: id` |  | cftree1 |
| + | `178 :: pos` |  | 8527, 3856 |
| + | `178 :: realm` |  | 1 |
| + | `179 :: [section]` |  |  |
| + | `179 :: id` |  | cftree1 |
| + | `179 :: pos` |  | 8689, 3865 |
| + | `179 :: realm` |  | 1 |
| + | `180 :: [section]` |  |  |
| + | `180 :: id` |  | cftree1 |
| + | `180 :: pos` |  | 8610, 4055 |
| + | `180 :: realm` |  | 1 |
| + | `181 :: [section]` |  |  |
| + | `181 :: id` |  | cftree9 |
| + | `181 :: pos` |  | 8545, 3649 |
| + | `181 :: realm` |  | 1 |
| + | `182 :: [section]` |  |  |
| + | `182 :: id` |  | cftree5 |
| + | `182 :: pos` |  | 8460, 3677 |
| + | `182 :: realm` |  | 1 |
| + | `185 :: [section]` |  |  |
| + | `185 :: id` |  | cftree6 |
| + | `185 :: pos` |  | 8575, 3774 |
| + | `185 :: realm` |  | 1 |
| + | `186 :: [section]` |  |  |
| + | `186 :: id` |  | cftree1 |
| + | `186 :: pos` |  | 8907, 3924 |
| + | `186 :: realm` |  | 1 |
| + | `187 :: [section]` |  |  |
| + | `187 :: id` |  | cftree1 |
| + | `187 :: pos` |  | 8834, 4069 |
| + | `187 :: realm` |  | 1 |
| + | `189 :: [section]` |  |  |
| + | `189 :: id` |  | cftree5 |
| + | `189 :: pos` |  | 8775, 3756 |
| + | `189 :: realm` |  | 1 |
| + | `190 :: [section]` |  |  |
| + | `190 :: id` |  | cftree1 |
| + | `190 :: pos` |  | 8724, 4080 |
| + | `190 :: realm` |  | 1 |
| + | `191 :: [section]` |  |  |
| + | `191 :: id` |  | apple_tree |
| + | `191 :: pos` |  | 1952, 4576 |
| + | `191 :: realm` |  | 1 |
| + | `192 :: [section]` |  |  |
| + | `192 :: id` |  | apple_tree |
| + | `192 :: pos` |  | 1952, 4352 |
| + | `192 :: realm` |  | 1 |
| + | `193 :: [section]` |  |  |
| + | `193 :: id` |  | apple_tree |
| + | `193 :: pos` |  | 1856, 4448 |
| + | `193 :: realm` |  | 1 |
| + | `195 :: [section]` |  |  |
| + | `195 :: id` |  | apple_tree |
| + | `195 :: pos` |  | 2144, 4320 |
| + | `195 :: realm` |  | 1 |
| + | `196 :: [section]` |  |  |
| + | `196 :: id` |  | apple_tree |
| + | `196 :: pos` |  | 2240, 4448 |
| + | `196 :: realm` |  | 1 |
| + | `197 :: [section]` |  |  |
| + | `197 :: id` |  | apple_tree |
| + | `197 :: pos` |  | 2336, 4576 |
| + | `197 :: realm` |  | 1 |
| + | `198 :: [section]` |  |  |
| + | `198 :: id` |  | apple_tree |
| + | `198 :: pos` |  | 2048, 4448 |
| + | `198 :: realm` |  | 1 |
| + | `199 :: [section]` |  |  |
| + | `199 :: id` |  | apple_tree |
| + | `199 :: pos` |  | 2144, 4576 |
| + | `199 :: realm` |  | 1 |
| + | `200 :: [section]` |  |  |
| + | `200 :: id` |  | apple_tree |
| + | `200 :: pos` |  | 2048, 4256 |
| + | `200 :: realm` |  | 1 |
| + | `246 :: [section]` |  |  |
| + | `246 :: id` |  | rock16 |
| + | `246 :: pos` |  | 7527, 4292 |
| + | `246 :: realm` |  | 1 |
| + | `247 :: [section]` |  |  |
| + | `247 :: id` |  | rock18 |
| + | `247 :: pos` |  | 7535, 4231 |
| + | `247 :: realm` |  | 1 |
| + | `248 :: [section]` |  |  |
| + | `248 :: id` |  | rock17 |
| + | `248 :: pos` |  | 7648, 4319 |
| + | `248 :: realm` |  | 1 |
| + | `249 :: [section]` |  |  |
| + | `249 :: id` |  | cftree9 |
| + | `249 :: pos` |  | 8674, 4113 |
| + | `249 :: realm` |  | 1 |
| + | `250 :: [section]` |  |  |
| + | `250 :: id` |  | cftree4 |
| + | `250 :: pos` |  | 8575, 4135 |
| + | `250 :: realm` |  | 1 |
| + | `266 :: [section]` |  |  |
| + | `266 :: id` |  | apple_tree |
| + | `266 :: pos` |  | 2240, 4704 |
| + | `266 :: realm` |  | 1 |
| + | `267 :: [section]` |  |  |
| + | `267 :: id` |  | apple_tree |
| + | `267 :: pos` |  | 2048, 4704 |
| + | `267 :: realm` |  | 1 |
| + | `268 :: [section]` |  |  |
| + | `268 :: id` |  | apple_tree |
| + | `268 :: pos` |  | 2144, 4800 |
| + | `268 :: realm` |  | 1 |
| + | `322 :: [section]` |  |  |
| + | `322 :: id` |  | papstone4 |
| … | ещё 450 строк | | |

### `Maps/Templates/field 1/map/kingdoms.ini` (def; ключей 42 → 42; +0 −0 ~5)

| | ключ | A | B |
|---|---|---|---|
| ~ | `1 :: color1` | 2 | 4 |
| ~ | `1 :: color2` | 12 | 3 |
| ~ | `1 :: ornament` | 5 | 2 |
| ~ | `2 :: color1` | 15 | 12 |
| ~ | `2 :: color2` | 7 | 5 |

### `Maps/Templates/field 1/map/map.dt` (бинарный: 292023 → 325441 байт)

### `Maps/Templates/field 1/map/map.ini` (def; ключей 7 → 7; +0 −0 ~3)

| | ключ | A | B |
|---|---|---|---|
| ~ | `map :: name` | field 3 | field 1 |
| ~ | `map :: seed` | 49886 | 77956 |
| ~ | `map :: timestamp` | 64432668286693 | 64422593076281 |

### `Maps/Templates/field 1/map/miscobj.ini` (def; ключей 24 → 16; +16 −24 ~0)

| | ключ | A | B |
|---|---|---|---|
| + | `421 :: [section]` |  |  |
| + | `421 :: id` |  | field |
| + | `421 :: pos` |  | 5519, 7087 |
| + | `421 :: realm` |  | 1 |
| + | `430 :: [section]` |  |  |
| + | `430 :: id` |  | field |
| + | `430 :: pos` |  | 5903, 7087 |
| + | `430 :: realm` |  | 1 |
| + | `431 :: [section]` |  |  |
| + | `431 :: id` |  | field |
| + | `431 :: pos` |  | 5711, 6895 |
| + | `431 :: realm` |  | 1 |
| + | `481 :: [section]` |  |  |
| + | `481 :: id` |  | field |
| + | `481 :: pos` |  | 5711, 7279 |
| + | `481 :: realm` |  | 1 |
| − | `133 :: [section]` |  |  |
| − | `133 :: id` | field |  |
| − | `133 :: pos` | 3567, 5039 |  |
| − | `133 :: realm` | 1 |  |
| − | `139 :: [section]` |  |  |
| − | `139 :: id` | field |  |
| − | `139 :: pos` | 3983, 5039 |  |
| − | `139 :: realm` | 1 |  |
| − | `140 :: [section]` |  |  |
| − | `140 :: id` | field |  |
| − | `140 :: pos` | 3759, 4815 |  |
| − | `140 :: realm` | 1 |  |
| − | `170 :: [section]` |  |  |
| − | `170 :: id` | field |  |
| − | `170 :: pos` | 8239, 4943 |  |
| − | `170 :: realm` | 1 |  |
| − | `222 :: [section]` |  |  |
| − | `222 :: id` | field |  |
| − | `222 :: pos` | 3759, 5231 |  |
| − | `222 :: realm` | 1 |  |
| − | `244 :: [section]` |  |  |
| − | `244 :: id` | field |  |
| − | `244 :: pos` | 8079, 5167 |  |
| − | `244 :: realm` | 1 |  |

### `Maps/Templates/field 1/map/movs.ini` (def; ключей 108 → 144; +140 −104 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `205 :: pos` | 3484, 5409 | 2773, 4551 |
| + | `126 :: [section]` |  |  |
| + | `126 :: id` |  | pig |
| + | `126 :: pos` |  | 2411, 3774 |
| + | `126 :: realm` |  | 1 |
| + | `127 :: [section]` |  |  |
| + | `127 :: id` |  | pig |
| + | `127 :: pos` |  | 2476, 3776 |
| + | `127 :: realm` |  | 1 |
| + | `128 :: [section]` |  |  |
| + | `128 :: id` |  | pig |
| + | `128 :: pos` |  | 2451, 3845 |
| + | `128 :: realm` |  | 1 |
| + | `129 :: [section]` |  |  |
| + | `129 :: id` |  | pig |
| + | `129 :: pos` |  | 2482, 3813 |
| + | `129 :: realm` |  | 1 |
| + | `130 :: [section]` |  |  |
| + | `130 :: id` |  | pig |
| + | `130 :: pos` |  | 2437, 3821 |
| + | `130 :: realm` |  | 1 |
| + | `206 :: [section]` |  |  |
| + | `206 :: id` |  | sheep |
| + | `206 :: pos` |  | 2847, 4387 |
| + | `206 :: realm` |  | 1 |
| + | `207 :: [section]` |  |  |
| + | `207 :: id` |  | sheep |
| + | `207 :: pos` |  | 2819, 4417 |
| + | `207 :: realm` |  | 1 |
| + | `208 :: [section]` |  |  |
| + | `208 :: id` |  | sheep |
| + | `208 :: pos` |  | 2706, 4535 |
| + | `208 :: realm` |  | 1 |
| + | `209 :: [section]` |  |  |
| + | `209 :: id` |  | sheep |
| + | `209 :: pos` |  | 2746, 4437 |
| + | `209 :: realm` |  | 1 |
| + | `210 :: [section]` |  |  |
| + | `210 :: id` |  | sheep |
| + | `210 :: pos` |  | 2978, 4451 |
| + | `210 :: realm` |  | 1 |
| + | `211 :: [section]` |  |  |
| + | `211 :: id` |  | sheep |
| + | `211 :: pos` |  | 3021, 4411 |
| + | `211 :: realm` |  | 1 |
| + | `241 :: [section]` |  |  |
| + | `241 :: id` |  | deer |
| + | `241 :: pos` |  | 5362, 4468 |
| + | `241 :: realm` |  | 1 |
| + | `242 :: [section]` |  |  |
| + | `242 :: id` |  | deer |
| + | `242 :: pos` |  | 5216, 4525 |
| + | `242 :: realm` |  | 1 |
| + | `243 :: [section]` |  |  |
| + | `243 :: id` |  | deer |
| + | `243 :: pos` |  | 5177, 4423 |
| + | `243 :: realm` |  | 1 |
| + | `244 :: [section]` |  |  |
| + | `244 :: id` |  | deer |
| + | `244 :: pos` |  | 5139, 4537 |
| + | `244 :: realm` |  | 1 |
| + | `354 :: [section]` |  |  |
| + | `354 :: id` |  | deer |
| + | `354 :: pos` |  | 8171, 5702 |
| + | `354 :: realm` |  | 1 |
| + | `355 :: [section]` |  |  |
| + | `355 :: id` |  | deer |
| + | `355 :: pos` |  | 8135, 5829 |
| + | `355 :: realm` |  | 1 |
| + | `356 :: [section]` |  |  |
| + | `356 :: id` |  | deer |
| + | `356 :: pos` |  | 8299, 5678 |
| + | `356 :: realm` |  | 1 |
| + | `357 :: [section]` |  |  |
| + | `357 :: id` |  | deer |
| + | `357 :: pos` |  | 8227, 5815 |
| + | `357 :: realm` |  | 1 |
| + | `365 :: [section]` |  |  |
| + | `365 :: id` |  | deer |
| + | `365 :: pos` |  | 3543, 6647 |
| + | `365 :: realm` |  | 1 |
| + | `366 :: [section]` |  |  |
| + | `366 :: id` |  | deer |
| + | `366 :: pos` |  | 3425, 6602 |
| + | `366 :: realm` |  | 1 |
| + | `407 :: [section]` |  |  |
| + | `407 :: id` |  | deer |
| + | `407 :: pos` |  | 3521, 6791 |
| + | `407 :: realm` |  | 1 |
| + | `408 :: [section]` |  |  |
| + | `408 :: id` |  | deer |
| + | `408 :: pos` |  | 3475, 6720 |
| + | `408 :: realm` |  | 1 |
| + | `417 :: [section]` |  |  |
| + | `417 :: id` |  | deer |
| + | `417 :: pos` |  | 3651, 6734 |
| + | `417 :: realm` |  | 1 |
| + | `473 :: [section]` |  |  |
| + | `473 :: id` |  | sheep |
| + | `473 :: pos` |  | 6003, 7454 |
| + | `473 :: realm` |  | 1 |
| + | `474 :: [section]` |  |  |
| + | `474 :: id` |  | sheep |
| + | `474 :: pos` |  | 6061, 7453 |
| + | `474 :: realm` |  | 1 |
| + | `475 :: [section]` |  |  |
| + | `475 :: id` |  | sheep |
| + | `475 :: pos` |  | 6030, 7525 |
| + | `475 :: realm` |  | 1 |
| + | `476 :: [section]` |  |  |
| + | `476 :: id` |  | sheep |
| + | `476 :: pos` |  | 5977, 7539 |
| + | `476 :: realm` |  | 1 |
| + | `477 :: [section]` |  |  |
| + | `477 :: id` |  | sheep |
| + | `477 :: pos` |  | 6096, 7543 |
| + | `477 :: realm` |  | 1 |
| + | `478 :: [section]` |  |  |
| + | `478 :: id` |  | sheep |
| + | `478 :: pos` |  | 6057, 7498 |
| + | `478 :: realm` |  | 1 |
| + | `539 :: [section]` |  |  |
| + | `539 :: id` |  | deer |
| + | `539 :: pos` |  | 5548, 9152 |
| + | `539 :: realm` |  | 1 |
| + | `541 :: [section]` |  |  |
| + | `541 :: id` |  | deer |
| + | `541 :: pos` |  | 5688, 9209 |
| + | `541 :: realm` |  | 1 |
| + | `542 :: [section]` |  |  |
| + | `542 :: id` |  | deer |
| + | `542 :: pos` |  | 5655, 9021 |
| + | `542 :: realm` |  | 1 |
| + | `559 :: [section]` |  |  |
| + | `559 :: id` |  | deer |
| + | `559 :: pos` |  | 5572, 9311 |
| + | `559 :: realm` |  | 1 |
| + | `560 :: [section]` |  |  |
| + | `560 :: id` |  | deer |
| + | `560 :: pos` |  | 5504, 9370 |
| + | `560 :: realm` |  | 1 |
| − | `41 :: [section]` |  |  |
| − | `41 :: id` | deer |  |
| − | `41 :: pos` | 5297, 2757 |  |
| − | `41 :: realm` | 1 |  |
| − | `42 :: [section]` |  |  |
| − | `42 :: id` | deer |  |
| − | `42 :: pos` | 5395, 2768 |  |
| − | `42 :: realm` | 1 |  |
| − | `43 :: [section]` |  |  |
| − | `43 :: id` | deer |  |
| − | `43 :: pos` | 5345, 2662 |  |
| − | `43 :: realm` | 1 |  |
| − | `44 :: [section]` |  |  |
| − | `44 :: id` | deer |  |
| − | `44 :: pos` | 5357, 2738 |  |
| − | `44 :: realm` | 1 |  |
| − | `176 :: [section]` |  |  |
| − | `176 :: id` | deer |  |
| − | `176 :: pos` | 9488, 4687 |  |
| − | `176 :: realm` | 1 |  |
| − | `177 :: [section]` |  |  |
| − | `177 :: id` | deer |  |
| − | `177 :: pos` | 9553, 4798 |  |
| − | `177 :: realm` | 1 |  |
| − | `178 :: [section]` |  |  |
| − | `178 :: id` | deer |  |
| − | `178 :: pos` | 9570, 4656 |  |
| − | `178 :: realm` | 1 |  |
| − | `179 :: [section]` |  |  |
| − | `179 :: id` | deer |  |
| − | `179 :: pos` | 9482, 4744 |  |
| − | `179 :: realm` | 1 |  |
| − | `180 :: [section]` |  |  |
| − | `180 :: id` | deer |  |
| − | `180 :: pos` | 9580, 4851 |  |
| − | `180 :: realm` | 1 |  |
| − | `202 :: [section]` |  |  |
| − | `202 :: id` | sheep |  |
| − | `202 :: pos` | 3450, 5395 |  |
| − | `202 :: realm` | 1 |  |
| − | `203 :: [section]` |  |  |
| − | `203 :: id` | sheep |  |
| − | `203 :: pos` | 3430, 5426 |  |
| − | `203 :: realm` | 1 |  |
| − | `204 :: [section]` |  |  |
| − | `204 :: id` | sheep |  |
| − | `204 :: pos` | 3536, 5403 |  |
| − | `204 :: realm` | 1 |  |
| − | `226 :: [section]` |  |  |
| − | `226 :: id` | deer |  |
| − | `226 :: pos` | 5294, 5264 |  |
| − | `226 :: realm` | 1 |  |
| − | `227 :: [section]` |  |  |
| − | `227 :: id` | deer |  |
| − | `227 :: pos` | 5203, 5363 |  |
| − | `227 :: realm` | 1 |  |
| − | `228 :: [section]` |  |  |
| − | `228 :: id` | deer |  |
| − | `228 :: pos` | 5299, 5363 |  |
| … | ещё 45 строк | | |

### `Maps/Templates/field 1/map/structs.ini` (def; ключей 435 → 830; +720 −325 ~53)

| | ключ | A | B |
|---|---|---|---|
| ~ | `33 :: id` | shed 5 | cart |
| ~ | `33 :: pos` | 3284, 2788 | 4252, 1276 |
| ~ | `36 :: id` | stonestaging3 | foundry_warehouse1 |
| ~ | `36 :: pos` | 3108, 2948 | 4420, 1236 |
| ~ | `39 :: id` | quarry_bigstones2 | dog house |
| ~ | `39 :: pos` | 3468, 2788 | 4540, 1172 |
| ~ | `40 :: id` | quarry_bigstones1 | cuted_woods |
| ~ | `40 :: pos` | 3540, 2860 | 4340, 1236 |
| ~ | `131 :: id` | jug 2 | pig farm |
| ~ | `131 :: pos` | 1804, 5044 | 2316, 3860 |
| ~ | `131 :: level` | 0 | 1 |
| ~ | `135 :: id` | haycock 3 | coop |
| ~ | `135 :: pos` | 3444, 5108 | 2356, 3756 |
| ~ | `135 :: level` | 0 | 1 |
| ~ | `141 :: id` | haycock 3 | toilet 1 |
| ~ | `141 :: pos` | 3724, 4964 | 2572, 3924 |
| ~ | `142 :: id` | haycock 3 | wall_right |
| ~ | `142 :: pos` | 3748, 4996 | 2612, 3732 |
| ~ | `143 :: id` | haycock 1 | inn_masa5 |
| ~ | `143 :: pos` | 3764, 4964 | 2820, 4084 |
| ~ | `144 :: id` | bakery | inn_masa1 |
| ~ | `144 :: pos` | 4060, 4692 | 2612, 4076 |
| ~ | `144 :: level` | 3 | 0 |
| ~ | `145 :: id` | bucket | wall_right |
| ~ | `145 :: pos` | 3788, 5004 | 2572, 3772 |
| ~ | `146 :: id` | inn_buchwi1 | water well |
| ~ | `146 :: pos` | 3948, 4732 | 3004, 3876 |
| ~ | `149 :: id` | market | wall_right |
| ~ | `149 :: pos` | 4348, 4964 | 3124, 3708 |
| ~ | `149 :: level` | 3 | 0 |
| ~ | `164 :: id` | haycock 3 | wall_left |
| ~ | `164 :: pos` | 8052, 4956 | 3348, 4044 |
| ~ | `165 :: id` | haycock 4 | wall_left |
| ~ | `165 :: pos` | 7996, 4988 | 3316, 4012 |
| ~ | `166 :: id` | windmill | wall_left |
| ~ | `166 :: pos` | 7900, 4932 | 3284, 3972 |
| ~ | `166 :: level` | 1 | 0 |
| ~ | `194 :: id` | ext_bush3 | harbor house 3 |
| ~ | `194 :: pos` | 1908, 5164 | 2500, 4284 |
| ~ | `194 :: level` | 0 | 1 |
| ~ | `201 :: id` | net 1 | table 1 |
| ~ | `201 :: pos` | 1564, 5156 | 2364, 4252 |
| ~ | `217 :: id` | wagon 2 | ext_bush6 |
| ~ | `217 :: pos` | 3436, 5156 | 2740, 4580 |
| ~ | `218 :: id` | farm | jug 2 |
| ~ | `218 :: pos` | 4004, 5372 | 2836, 4580 |
| ~ | `218 :: level` | 3 | 0 |
| ~ | `219 :: id` | wall_set2 | ext_bush7 |
| ~ | `219 :: pos` | 3972, 5548 | 2804, 4532 |
| ~ | `219 :: level` | 1 | 0 |
| ~ | `220 :: id` | wall_left | dog house |
| ~ | `220 :: pos` | 3892, 5476 | 2580, 4204 |
| ~ | `220 :: level` | 1 | 0 |
| + | `6 :: [section]` |  |  |
| + | `6/0 :: [section]` |  |  |
| + | `6/0 :: id` |  | sawhorse1 |
| + | `6/0 :: pos` |  | 4908, 668 |
| + | `6/0 :: realm` |  | 1 |
| + | `6/0 :: level` |  | 0 |
| + | `6/1 :: [section]` |  |  |
| + | `6/1 :: id` |  | joists5 |
| + | `6/1 :: pos` |  | 4884, 636 |
| + | `6/1 :: realm` |  | 1 |
| + | `6/1 :: level` |  | 0 |
| + | `6/2 :: [section]` |  |  |
| + | `6/2 :: id` |  | joists8 |
| + | `6/2 :: pos` |  | 4844, 668 |
| + | `6/2 :: realm` |  | 1 |
| + | `6/2 :: level` |  | 0 |
| + | `6/3 :: [section]` |  |  |
| + | `6/3 :: id` |  | joists3 |
| + | `6/3 :: pos` |  | 4868, 644 |
| + | `6/3 :: realm` |  | 1 |
| + | `6/3 :: level` |  | 0 |
| + | `6/4 :: [section]` |  |  |
| + | `6/4 :: id` |  | sawhorse2 |
| + | `6/4 :: pos` |  | 4996, 924 |
| + | `6/4 :: realm` |  | 1 |
| + | `6/4 :: level` |  | 0 |
| + | `6 :: id` |  | forest huts |
| + | `6 :: pos` |  | 4812, 900 |
| + | `6 :: realm` |  | 1 |
| + | `6 :: level` |  | 1 |
| + | `7 :: [section]` |  |  |
| + | `7/0 :: [section]` |  |  |
| + | `7/0 :: id` |  | cart1 |
| + | `7/0 :: pos` |  | 5044, 908 |
| + | `7/0 :: realm` |  | 1 |
| + | `7/0 :: level` |  | 0 |
| + | `7/1 :: [section]` |  |  |
| + | `7/1 :: id` |  | penthouse1 |
| + | `7/1 :: pos` |  | 4732, 860 |
| + | `7/1 :: realm` |  | 1 |
| + | `7/1 :: level` |  | 0 |
| + | `7/2 :: [section]` |  |  |
| + | `7/2 :: id` |  | joists2 |
| + | `7/2 :: pos` |  | 4876, 964 |
| + | `7/2 :: realm` |  | 1 |
| + | `7/2 :: level` |  | 0 |
| + | `7/3 :: [section]` |  |  |
| + | `7/3 :: id` |  | machine_tool2 |
| + | `7/3 :: pos` |  | 4708, 884 |
| + | `7/3 :: realm` |  | 1 |
| + | `7/3 :: level` |  | 0 |
| + | `7/4 :: [section]` |  |  |
| + | `7/4 :: id` |  | joists4 |
| + | `7/4 :: pos` |  | 4988, 644 |
| + | `7/4 :: realm` |  | 1 |
| + | `7/4 :: level` |  | 0 |
| + | `7 :: id` |  | shed5 |
| + | `7 :: pos` |  | 5028, 860 |
| + | `7 :: realm` |  | 1 |
| + | `7 :: level` |  | 0 |
| + | `13 :: [section]` |  |  |
| + | `13 :: id` |  | bucket&woods |
| + | `13 :: pos` |  | 4740, 916 |
| + | `13 :: realm` |  | 1 |
| + | `13 :: level` |  | 0 |
| + | `14 :: [section]` |  |  |
| + | `14 :: id` |  | fire place |
| + | `14 :: pos` |  | 4676, 948 |
| + | `14 :: realm` |  | 1 |
| + | `14 :: level` |  | 0 |
| + | `15 :: [section]` |  |  |
| + | `15 :: id` |  | jug 1 |
| + | `15 :: pos` |  | 4684, 884 |
| + | `15 :: realm` |  | 1 |
| + | `15 :: level` |  | 0 |
| + | `16 :: [section]` |  |  |
| + | `16 :: id` |  | table 1 |
| + | `16 :: pos` |  | 4724, 1004 |
| + | `16 :: realm` |  | 1 |
| + | `16 :: level` |  | 0 |
| + | `17 :: [section]` |  |  |
| + | `17 :: id` |  | chair |
| + | `17 :: pos` |  | 4748, 980 |
| + | `17 :: realm` |  | 1 |
| + | `17 :: level` |  | 0 |
| + | `18 :: [section]` |  |  |
| + | `18 :: id` |  | cut pine |
| + | `18 :: pos` |  | 4972, 724 |
| + | `18 :: realm` |  | 1 |
| + | `18 :: level` |  | 0 |
| + | `36/0 :: [section]` |  |  |
| + | `36/0 :: id` |  | shed 7 |
| + | `36/0 :: pos` |  | 4500, 1164 |
| + | `36/0 :: realm` |  | 1 |
| + | `36/0 :: level` |  | 0 |
| + | `36/1 :: [section]` |  |  |
| + | `36/1 :: id` |  | wheel barrow 5 |
| + | `36/1 :: pos` |  | 4332, 1284 |
| + | `36/1 :: realm` |  | 1 |
| + | `36/1 :: level` |  | 0 |
| + | `36/2 :: [section]` |  |  |
| + | `36/2 :: id` |  | bellows |
| + | `36/2 :: pos` |  | 4380, 1244 |
| + | `36/2 :: realm` |  | 1 |
| + | `36/2 :: level` |  | 0 |
| + | `36/3 :: [section]` |  |  |
| + | `36/3 :: id` |  | shed 8 |
| + | `36/3 :: pos` |  | 4508, 1316 |
| + | `36/3 :: realm` |  | 1 |
| + | `36/3 :: level` |  | 0 |
| + | `36/4 :: [section]` |  |  |
| + | `36/4 :: id` |  | shed 3 |
| + | `36/4 :: pos` |  | 4308, 1244 |
| + | `36/4 :: realm` |  | 1 |
| + | `36/4 :: level` |  | 0 |
| + | `36/5 :: [section]` |  |  |
| + | `36/5 :: id` |  | jug 1 |
| + | `36/5 :: pos` |  | 4492, 1332 |
| + | `36/5 :: realm` |  | 1 |
| + | `36/5 :: level` |  | 0 |
| + | `36/6 :: [section]` |  |  |
| + | `36/6 :: id` |  | jug 2 |
| + | `36/6 :: pos` |  | 4524, 1300 |
| + | `36/6 :: realm` |  | 1 |
| + | `36/6 :: level` |  | 0 |
| + | `37 :: [section]` |  |  |
| + | `37 :: id` |  | cuted_woods 2 |
| + | `37 :: pos` |  | 4236, 1156 |
| + | `37 :: realm` |  | 1 |
| + | `37 :: level` |  | 0 |
| + | `38 :: [section]` |  |  |
| + | `38 :: id` |  | cut joist |
| + | `38 :: pos` |  | 4244, 1220 |
| + | `38 :: realm` |  | 1 |
| + | `38 :: level` |  | 0 |
| + | `44 :: [section]` |  |  |
| + | `44 :: id` |  | toilet 2 |
| + | `44 :: pos` |  | 4660, 1060 |
| + | `44 :: realm` |  | 1 |
| + | `44 :: level` |  | 0 |
| + | `72 :: [section]` |  |  |
| + | `72 :: id` |  | quarry_palet1 |
| + | `72 :: pos` |  | 5180, 2508 |
| + | `72 :: realm` |  | 1 |
| + | `72 :: level` |  | 0 |
| + | `74 :: [section]` |  |  |
| + | `74 :: id` |  | wall_right |
| … | ещё 898 строк | | |

### `Maps/Templates/field 1/map/terrain.dt` (бинарный: 254320 → 254320 байт)

### `Maps/Templates/field 1/map/textures.dt` (бинарный: 63580 → 63580 байт)

### `Maps/Templates/field 1/map/trees.ini` (def; ключей 616 → 972; +730 −374 ~111)

| | ключ | A | B |
|---|---|---|---|
| ~ | `0 :: id` | pine1 | decid1 |
| ~ | `0 :: pos` | 5412, 501 | 5148, 369 |
| ~ | `1 :: id` | pine6 | pine3 |
| ~ | `1 :: pos` | 5343, 435 | 5292, 428 |
| ~ | `5 :: id` | decid6 | pine4 |
| ~ | `5 :: pos` | 4895, 567 | 5102, 846 |
| ~ | `24 :: id` | pine6 | pine2 |
| ~ | `24 :: pos` | 3116, 2398 | 5299, 943 |
| ~ | `25 :: id` | pine3 | dead1 |
| ~ | `25 :: pos` | 3224, 2384 | 5362, 852 |
| ~ | `54 :: id` | decid4 | decid1 |
| ~ | `54 :: pos` | 2263, 3492 | 4874, 1540 |
| ~ | `55 :: id` | decid7 | decid6 |
| ~ | `55 :: pos` | 2200, 3577 | 6347, 1551 |
| ~ | `56 :: id` | decid7 | decid3 |
| ~ | `56 :: pos` | 2346, 3365 | 6190, 1705 |
| ~ | `57 :: id` | decid7 | pine1 |
| ~ | `57 :: pos` | 2188, 3369 | 6341, 1759 |
| ~ | `64 :: pos` | 5351, 3193 | 4473, 2172 |
| ~ | `65 :: id` | decid1 | decid4 |
| ~ | `65 :: pos` | 5275, 3482 | 4120, 2359 |
| ~ | `67 :: id` | decid1 | decid6 |
| ~ | `67 :: pos` | 5419, 3462 | 4592, 2341 |
| ~ | `69 :: pos` | 5120, 3325 | 4536, 2238 |
| ~ | `70 :: pos` | 5363, 3366 | 4648, 2167 |
| ~ | `71 :: id` | pine1 | decid1 |
| ~ | `71 :: pos` | 6399, 3252 | 4669, 2309 |
| ~ | `78 :: id` | pine2 | pine4 |
| ~ | `78 :: pos` | 7865, 3459 | 2760, 2806 |
| ~ | `79 :: id` | pine5 | pine2 |
| ~ | `79 :: pos` | 7742, 3378 | 2604, 2874 |
| ~ | `80 :: id` | decid4 | pine5 |
| ~ | `80 :: pos` | 2265, 3699 | 2645, 2793 |
| ~ | `81 :: id` | decid4 | pine5 |
| ~ | `81 :: pos` | 2113, 3624 | 2699, 2724 |
| ~ | `100 :: id` | decid6 | pine1 |
| ~ | `100 :: pos` | 5300, 3787 | 7706, 2955 |
| ~ | `101 :: id` | pine2 | pine5 |
| ~ | `101 :: pos` | 7568, 3631 | 7845, 3052 |
| ~ | `102 :: pos` | 7628, 3650 | 7785, 2935 |
| ~ | `103 :: id` | pine1 | decid7 |
| ~ | `103 :: pos` | 7699, 3667 | 2096, 3552 |
| ~ | `104 :: id` | pine2 | decid1 |
| ~ | `104 :: pos` | 7848, 3666 | 2283, 3425 |
| ~ | `113 :: id` | pine1 | decid5 |
| ~ | `113 :: pos` | 8720, 4009 | 3123, 3548 |
| ~ | `114 :: id` | pine5 | decid5 |
| ~ | `114 :: pos` | 8805, 4017 | 3234, 3527 |
| ~ | `125 :: id` | pine3 | pine1 |
| ~ | `125 :: pos` | 8759, 4106 | 7941, 3171 |
| ~ | `132 :: id` | dead1 | decid1 |
| ~ | `132 :: pos` | 2545, 5096 | 2419, 3650 |
| ~ | `136 :: id` | decid7 | decid6 |
| ~ | `136 :: pos` | 3455, 4703 | 2274, 3648 |
| ~ | `137 :: pos` | 3351, 4748 | 2102, 3832 |
| ~ | `138 :: pos` | 3271, 5022 | 2198, 3608 |
| ~ | `183 :: id` | pine6 | dead1 |
| ~ | `183 :: pos` | 9857, 5071 | 8612, 3672 |
| ~ | `251 :: id` | pine5 | dead1 |
| ~ | `251 :: pos` | 9838, 5212 | 8749, 4197 |
| ~ | `258 :: id` | decid6 | decid1 |
| ~ | `258 :: pos` | 4229, 5787 | 9319, 4559 |
| ~ | `259 :: id` | pine5 | pine1 |
| ~ | `259 :: pos` | 5113, 5846 | 364, 4999 |
| ~ | `260 :: id` | pine5 | pine1 |
| ~ | `260 :: pos` | 5070, 5762 | 466, 5016 |
| ~ | `261 :: pos` | 5255, 5996 | 613, 4981 |
| ~ | `262 :: id` | pine5 | pine1 |
| ~ | `262 :: pos` | 5198, 5871 | 689, 4805 |
| ~ | `263 :: pos` | 5177, 5773 | 536, 5044 |
| ~ | `264 :: pos` | 5311, 5887 | 697, 4894 |
| ~ | `265 :: id` | decid6 | pine5 |
| ~ | `265 :: pos` | 8496, 5841 | 766, 4804 |
| ~ | `269 :: id` | decid1 | pine6 |
| ~ | `269 :: pos` | 8394, 5977 | 2527, 5102 |
| ~ | `271 :: id` | decid4 | pine3 |
| ~ | `271 :: pos` | 8929, 6132 | 2677, 5096 |
| ~ | `306 :: id` | decid1 | decid6 |
| ~ | `306 :: pos` | 8821, 6178 | 9320, 4690 |
| ~ | `310 :: pos` | 2792, 6933 | 9764, 5030 |
| ~ | `316 :: id` | decid4 | pine6 |
| ~ | `316 :: pos` | 4748, 6932 | 2702, 5242 |
| ~ | `317 :: id` | decid4 | pine3 |
| ~ | `317 :: pos` | 4854, 6948 | 3017, 5120 |
| ~ | `318 :: id` | decid7 | pine4 |
| ~ | `318 :: pos` | 4736, 6823 | 3055, 5347 |
| ~ | `319 :: id` | decid7 | pine3 |
| ~ | `319 :: pos` | 4790, 7085 | 2802, 5309 |
| ~ | `320 :: id` | decid5 | pine3 |
| ~ | `320 :: pos` | 4808, 6841 | 3163, 5225 |
| ~ | `329 :: id` | decid5 | decid1 |
| ~ | `329 :: pos` | 6188, 6775 | 9600, 5173 |
| ~ | `332 :: id` | pine6 | decid5 |
| ~ | `332 :: pos` | 6493, 6851 | 9689, 5553 |
| ~ | `333 :: id` | pine1 | decid1 |
| ~ | `333 :: pos` | 6878, 7004 | 9784, 5161 |
| ~ | `334 :: id` | pine6 | decid5 |
| ~ | `334 :: pos` | 6935, 7046 | 9870, 5254 |
| ~ | `358 :: id` | pine3 | pine1 |
| ~ | `358 :: pos` | 7113, 7274 | 8417, 6093 |
| ~ | `360 :: id` | dead1 | pine5 |
| ~ | `360 :: pos` | 3722, 7908 | 8571, 5970 |
| ~ | `361 :: pos` | 6073, 8146 | 8658, 6114 |
| ~ | `363 :: id` | pine1 | decid4 |
| ~ | `363 :: pos` | 6149, 8111 | 2985, 6619 |
| ~ | `375 :: id` | decid7 | pine1 |
| ~ | `375 :: pos` | 4588, 8797 | 4263, 6593 |
| ~ | `376 :: id` | decid7 | pine1 |
| ~ | `376 :: pos` | 4727, 8780 | 4145, 6374 |
| ~ | `377 :: id` | decid5 | pine6 |
| ~ | `377 :: pos` | 4729, 8899 | 4151, 6632 |
| + | `3 :: [section]` |  |  |
| + | `3 :: id` |  | decid1 |
| + | `3 :: pos` |  | 5061, 612 |
| + | `3 :: realm` |  | 1 |
| + | `4 :: [section]` |  |  |
| + | `4 :: id` |  | pine1 |
| + | `4 :: pos` |  | 5043, 801 |
| + | `8 :: [section]` |  |  |
| + | `8 :: id` |  | pine5 |
| + | `8 :: pos` |  | 4901, 601 |
| + | `8 :: realm` |  | 1 |
| + | `9 :: [section]` |  |  |
| + | `9 :: id` |  | pine5 |
| + | `9 :: pos` |  | 4952, 567 |
| + | `9 :: realm` |  | 1 |
| + | `12 :: [section]` |  |  |
| + | `12 :: id` |  | decid7 |
| + | `12 :: pos` |  | 4755, 712 |
| + | `12 :: realm` |  | 1 |
| + | `19 :: [section]` |  |  |
| + | `19 :: id` |  | decid5 |
| + | `19 :: pos` |  | 5296, 719 |
| + | `20 :: [section]` |  |  |
| + | `20 :: id` |  | pine4 |
| + | `20 :: pos` |  | 5325, 754 |
| + | `21 :: [section]` |  |  |
| + | `21 :: id` |  | decid1 |
| + | `21 :: pos` |  | 5359, 754 |
| + | `22 :: [section]` |  |  |
| + | `22 :: id` |  | decid1 |
| + | `22 :: pos` |  | 5265, 783 |
| + | `23 :: [section]` |  |  |
| + | `23 :: id` |  | pine6 |
| + | `23 :: pos` |  | 5203, 792 |
| + | `31 :: [section]` |  |  |
| + | `31 :: id` |  | dead1 |
| + | `31 :: pos` |  | 4023, 1303 |
| + | `31 :: realm` |  | 1 |
| + | `32 :: [section]` |  |  |
| + | `32 :: id` |  | decid7 |
| + | `32 :: pos` |  | 4289, 1059 |
| + | `32 :: realm` |  | 1 |
| + | `34 :: [section]` |  |  |
| + | `34 :: id` |  | decid3 |
| + | `34 :: pos` |  | 4378, 1214 |
| + | `34 :: realm` |  | 1 |
| + | `35 :: [section]` |  |  |
| + | `35 :: id` |  | decid4 |
| + | `35 :: pos` |  | 4280, 1194 |
| + | `35 :: realm` |  | 1 |
| + | `41 :: [section]` |  |  |
| + | `41 :: id` |  | decid4 |
| + | `41 :: pos` |  | 4878, 1439 |
| + | `41 :: realm` |  | 1 |
| + | `42 :: [section]` |  |  |
| + | `42 :: id` |  | decid1 |
| + | `42 :: pos` |  | 4996, 1379 |
| + | `42 :: realm` |  | 1 |
| + | `43 :: [section]` |  |  |
| + | `43 :: id` |  | decid1 |
| + | `43 :: pos` |  | 4966, 1515 |
| + | `43 :: realm` |  | 1 |
| + | `45 :: [section]` |  |  |
| + | `45 :: id` |  | decid6 |
| + | `45 :: pos` |  | 6141, 1446 |
| + | `45 :: realm` |  | 1 |
| + | `58 :: [section]` |  |  |
| + | `58 :: id` |  | pine5 |
| + | `58 :: pos` |  | 6246, 1576 |
| + | `58 :: realm` |  | 1 |
| + | `59 :: [section]` |  |  |
| + | `59 :: id` |  | pine1 |
| + | `59 :: pos` |  | 3383, 2115 |
| + | `59 :: realm` |  | 1 |
| + | `60 :: [section]` |  |  |
| + | `60 :: id` |  | pine5 |
| + | `60 :: pos` |  | 3454, 2090 |
| + | `60 :: realm` |  | 1 |
| + | `61 :: [section]` |  |  |
| + | `61 :: id` |  | pine6 |
| + | `61 :: pos` |  | 3405, 2226 |
| + | `61 :: realm` |  | 1 |
| + | `62 :: [section]` |  |  |
| + | `62 :: id` |  | pine1 |
| + | `62 :: pos` |  | 3257, 2120 |
| + | `62 :: realm` |  | 1 |
| + | `66 :: [section]` |  |  |
| + | `66 :: id` |  | decid3 |
| + | `66 :: pos` |  | 4479, 2320 |
| … | ещё 1015 строк | | |

### `Scripts/sq_flee.s` (lines; ключей 15 → 19; +4 −0 ~0)

| | ключ | A | B |
|---|---|---|---|
| + | `line :: if (!x && !y) {` |  |  |
| + | `line :: this->Sleep(3000);` |  |  |
| + | `line :: } else {` |  |  |
| + | `line :: } #2` |  |  |

### `Scripts/sq_idle.s` (lines; ключей 72 → 74; +4 −2 ~0)

| | ключ | A | B |
|---|---|---|---|
| + | `line :: if (psq->m_hTent)` |  |  |
| + | `line :: else if (bStandGround \|\| lTime < lStandGroundTime)` |  |  |
| + | `line :: lRange = 0; #2` |  |  |
| + | `line :: if (hEnemy && !psq->m_hTent) {` |  |  |
| − | `line :: if (bStandGround \|\| lTime < lStandGroundTime)` |  |  |
| − | `line :: if (hEnemy) {` |  |  |

### `Tutorial/chapterdefs/cwarfare/Close View Fighting.ini` (def; ключей 332 → 332; +0 −0 ~25)

| | ключ | A | B |
|---|---|---|---|
| ~ | `1/pointer 0 :: point` | 69, 385 | 71, 422 |
| ~ | `1 :: vactiverect` | 24, 401, 212, 519 | 22, 397, 210, 593 |
| ~ | `1 :: vactivepoint` | 115, 460 | 124, 484 |
| ~ | `3/pointer 0 :: point` | 158, 200 | 146, 223 |
| ~ | `3 :: vactiverect` | 89, 137, 305, 292 | 89, 107, 305, 262 |
| ~ | `3 :: vactivepoint` | 208, 202 | 190, 170 |
| ~ | `5/pointer 0 :: point` | 785, 477 | 767, 466 |
| ~ | `5 :: vactiverect` | 737, 481, 912, 641 | 747, 498, 922, 658 |
| ~ | `5 :: vactivepoint` | 809, 541 | 819, 558 |
| ~ | `9/pointer 0 :: point` | 190, 209 | 206, 193 |
| ~ | `9 :: vactiverect` | 100, 130, 318, 281 | 104, 96, 322, 247 |
| ~ | `9 :: vactivepoint` | 216, 231 | 215, 207 |
| ~ | `11/pointer 0 :: point` | 452, 412 | 436, 468 |
| ~ | `11 :: vactiverect` | 397, 405, 578, 583 | 405, 476, 586, 654 |
| ~ | `11 :: vactivepoint` | 480, 489 | 488, 560 |
| ~ | `11 :: vwndpoint` | 275, 255 | 276, 290 |
| ~ | `12 :: vwndpoint` | 276, 220 | 276, 290 |
| ~ | `14/pointer 0 :: point` | 613, 159 | 609, 146 |
| ~ | `14 :: vactiverect` | 602, 97, 791, 240 | 610, 57, 799, 200 |
| ~ | `14 :: vactivepoint` | 695, 152 | 703, 112 |
| ~ | `14 :: vwndpoint` | 274, 248 | 276, 290 |
| ~ | `16/pointer 0 :: point` | 242, 368 | 244, 428 |
| ~ | `16 :: vwndpoint` | 280, 170 | 280, 197 |
| ~ | `17 :: vpos` | 3802, 7018 | 3802, 7017 |
| ~ | `18 :: vpos` | 3802, 7018 | 3802, 7017 |

