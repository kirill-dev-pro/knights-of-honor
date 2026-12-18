# Дифф деревьев: `extracted/full` → `extracted/full-installer/Knights Of Honor1`

Папки: `Defs`.

Кодировка 8-битных текстов: A — cp1251, B — cp1252.

Режим оверлея: B перекрывает A частично; 0 файлов A не перекрыты (не считаются удалёнными).

| Папка | файлов A | файлов B | добавлено | удалено | изменено | (из них только комментарии) | совпало |
|---|---:|---:|---:|---:|---:|---:|---:|
| `Defs` | 1840 | 1848 | 8 | 0 | 68 | 1 | 1772 |
| **всего** | 1840 | 1848 | 8 | 0 | 68 | 1 | 1772 |

## Добавлены в B (8)

- `defs/Quests/` — `unite_csa.ini`, `unite_ussr.ini`
- `defs/Units/Military/` — `ballistaMP.unit`, `catapult assault.unit`, `catapult field.unit`, `catapultMP.unit`, `trebuchet assault.unit`, `trebuchet field.unit`

## Удалены в B (0)

—

## Изменённые файлы (68)

### `defs/difficulty.in2` (def; ключей 135 → 135; +0 −0 ~60)

| | ключ | A | B |
|---|---|---|---|
| ~ | `easy :: military_tick` | 6000 | 3000 |
| ~ | `easy :: min_invade_army_squads` | 6 | 8 |
| ~ | `easy :: min_recall_army_squads` | 5 | 7 |
| ~ | `easy :: min_defend_army_squads` | 4 | 6 |
| ~ | `easy :: max_invade_armies` | 10 | 50 |
| ~ | `easy :: invade_levels` | 2, 5, 5, 8, 12, 30 | 1, 5, 5, 20, 20, 40 |
| ~ | `easy :: economy_tick` | 60000 | 30000 |
| ~ | `easy :: ai_income_modifier` | 100 | 300 |
| ~ | `easy :: player_threat_min_realms` | 15 | 1 |
| ~ | `easy :: player_threat_max_realms` | 25 | 5 |
| ~ | `easy :: player_threat_max_militarism` | 0 | 20 |
| ~ | `easy :: player_threat_max_pacifism` | 0 | 20 |
| ~ | `easy :: conquer_last_realm` | 20 | 90 |
| ~ | `easy :: reinforce_radius` | 600 | 800 |
| ~ | `easy :: reinforce_weight_losing` | 200 | 20 |
| ~ | `easy :: reinforce_weight_balanced` | 400 | 40 |
| ~ | `easy :: reinforce_weight_winning` | 200 | 20 |
| ~ | `easy :: join_plunder_weight_hungry` | 200 | 20 |
| ~ | `easy :: recruit_weight_deployed` | 1000 | 100 |
| ~ | `easy :: buy_food_weight` | 200 | 20 |
| ~ | `easy :: enter_realm_weight_no_rec` | 500 | 50 |
| ~ | `easy :: empty_castle_weight` | 1000 | 100 |
| ~ | `normal :: military_tick` | 5000 | 3000 |
| ~ | `normal :: min_invade_army_squads` | 7 | 8 |
| ~ | `normal :: min_recall_army_squads` | 6 | 7 |
| … | ещё 35 строк | | |

### `defs/economy/advantages.in2` (def; ключей 35 → 35; +0 −0 ~3)

| | ключ | A | B |
|---|---|---|---|
| ~ | `silk route :: params` | 200 | 150 |
| ~ | `age of discoveries :: params` | 5 | 3 |
| ~ | `urbanization :: params` | 130 | 60 |

### `defs/economy/ai_build.in2` (def; ключей 12 → 12; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `fortifications :: level2` | palisade, stone wall, gate towers, corner towers, wall platforms, trench | palisade, stone wall, gate towers, corner towers, wall platforms |

### `defs/economy/buildings.in2` (def; ключей 416 → 423; +39 −32 ~23)

| | ключ | A | B |
|---|---|---|---|
| ~ | `vineyard :: group` | 0 | 1 |
| ~ | `church :: monasteries_bonus` | 1a | 1a, 1w |
| ~ | `church :: group` | 0 | 1 |
| ~ | `mosque :: monasteries_bonus` | 1a | 1a, 1w |
| ~ | `mosque :: group` | 0 | 1 |
| ~ | `harbour :: harbours_bonus` | 3g | 2g |
| ~ | `tackling maker :: req` | hemp field, wax maker, toolsmith | fish, hemp field, wax maker, toolsmith |
| ~ | `scale armor :: siegedefencebonus` | 5 | 2 |
| ~ | `plate armor :: siegedefencebonus` | 5 | 3 |
| ~ | `stone wall :: siegedefencebonus` | 10 | 3 |
| ~ | `corner towers :: req` | stone wall | ballista towers |
| ~ | `corner towers :: attritionbonus` | 700 | 200 |
| ~ | `ballista towers :: req` | stone wall | catapults, axes master |
| ~ | `ballista towers :: attritionbonus` | 1000 | 600 |
| ~ | `gate towers :: req` | stone wall | stone wall, zawiya |
| ~ | `wall platforms :: req` | stone wall | cauldrons |
| ~ | `wall platforms :: siegedefencebonus` | 5 | 3 |
| ~ | `admiralty :: harbours_bonus` | 5g | 3g |
| ~ | `bulwark :: siegedefencebonus` | 20 | 6 |
| ~ | `cauldrons :: req` | gate towers, toolsmith | gate towers |
| ~ | `catapults :: req` | wall platforms, toolsmith | wall platforms |
| ~ | `catapults :: attritionbonus` | 2000 | 800 |
| ~ | `coast guard :: req` | admiralty, town watch, stonemason | admiralty, stonemason |
| + | `granary :: farms_bonus` |  | 1f |
| + | `cattle farm :: farms_bonus` |  | 1f |
| … | ещё 69 строк | | |

### `defs/economy/town templates.ini` (def; ключей 58 → 62; +39 −35 ~2)

| | ключ | A | B |
|---|---|---|---|
| ~ | `rome :: add` | bulwark, gate towers, drum towers, town watch, training grounds, swordsmith, church, tax office | bulwark, siege workshops, town watch, training grounds, swordsmith, church, tax office |
| ~ | `alexandria :: add` | stone wall, gate towers, town watch, training grounds, swordsmith, market, tax office | stone wall, siege workshop, town watch, training grounds, swordsmith, market, tax office |
| + | `small poor :: weight` |  | 400 |
| + | `dimashq :: [section]` |  |  |
| + | `dimashq :: weight` |  | 0 |
| + | `dimashq :: structures` |  | 10, 11, 12 |
| + | `dimashq :: add` |  | bulwark, siege workshop, town watch, training grounds, swordsmith, church, tax office |
| + | `edessa :: [section]` |  |  |
| + | `edessa :: weight` |  | 0 |
| + | `edessa :: template` |  | medium |
| + | `sidon :: [section]` |  |  |
| + | `sidon :: weight` |  | 0 |
| + | `sidon :: template` |  | medium |
| + | `famagusta :: [section]` |  |  |
| + | `famagusta :: weight` |  | 0 |
| + | `famagusta :: template` |  | small good, medium, medium |
| + | `tyre :: [section]` |  |  |
| + | `tyre :: weight` |  | 0 |
| + | `tyre :: template` |  | small good, medium, medium |
| + | `tyre :: add` |  | market |
| + | `antioch :: [section]` |  |  |
| + | `antioch :: weight` |  | 0 |
| + | `antioch :: template` |  | small good, medium, medium |
| + | `antioch :: add` |  | market |
| + | `tripoli :: [section]` |  |  |
| … | ещё 51 строк | | |

### `defs/economy/townlevels.in2` (def; ключей 55 → 51; +0 −4 ~0)

| | ключ | A | B |
|---|---|---|---|
| − | `town4 :: base_bonus` | 1g |  |
| − | `town7 :: base_bonus` | 1g |  |
| − | `town10 :: base_bonus` | 1g |  |
| − | `town12 :: base_bonus` | 2g, 2f, 2a |  |

### `defs/globals.in2` (def; ключей 43 → 43; +0 −0 ~6)

| | ключ | A | B |
|---|---|---|---|
| ~ | `ai :: max_marshal_count` | 8 | 1 |
| ~ | `ai :: max_builder_count` | 1 | 2 |
| ~ | `ai :: max_landlord_count` | 1 | 2 |
| ~ | `ai :: max_spy_count` | 4 | 1 |
| ~ | `ai :: max_cleric_count` | 4 | 1 |
| ~ | `ai :: max_trader_count` | 4 | 2 |

### `defs/Happiness/hconst.in2` (def; ключей 118 → 118; +0 −0 ~7)

| | ключ | A | B |
|---|---|---|---|
| ~ | `constants :: plval` | -1 | -3 |
| ~ | `constants :: taxesratenone` | 5 | -5 |
| ~ | `constants :: taxesratefair` | 0 | 5 |
| ~ | `constants :: taxesratetyrannical` | -5 | 5 |
| ~ | `constants :: taxnone` | 5 | -5 |
| ~ | `constants :: taxfair` | 0 | 5 |
| ~ | `constants :: taxtyrannical` | -5 | 5 |

### `defs/Knights/kingskills.in2` (def; ключей 11 → 11; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `economy :: params` | 10, 20, 30, 1, 2, 3, 10, 20, 30 | 10, 20, 30, 1, 3, 5, 10, 20, 30 |

### `defs/Knights/menu.in2` (def; ключей 45 → 45; +0 −0 ~8)

| | ключ | A | B |
|---|---|---|---|
| ~ | `marshal :: []` | preach_crusade \| goto \| imprison \| exile \| back_to_court | preach_crusade \| goto \| imprison \| exile |
| ~ | `farmer :: []` | assign_governor \| take_governor \| educate \| imprison \| exile \| back_to_court | assign_governor \| take_governor \| educate \| imprison \| exile |
| ~ | `builder :: []` | assign_governor \| take_governor \| educate \| imprison \| exile \| back_to_court | assign_governor \| take_governor \| educate \| imprison \| exile |
| ~ | `trader :: []` | assign_governor \| take_governor \| trade \| stop_trade \| educate \| imprison \| exile \| back_to_court | assign_governor \| take_governor \| trade \| stop_trade \| educate \| imprison \| exile |
| ~ | `cleric :: []` | assign_governor \| take_governor \| convert \| adopt \| educate \| imprison \| exile \| back_to_court | assign_governor \| take_governor \| convert \| adopt \| educate \| imprison \| exile |
| ~ | `patriarch :: []` | assign_governor \| take_governor \| convert \| adopt \| exile \| back_to_court | assign_governor \| take_governor \| convert \| adopt \| exile |
| ~ | `spy :: []` | infiltrate_spy \| defiltrate_spy \| educate \| imprison \| exile \| back_to_court | infiltrate_spy \| defiltrate_spy \| educate \| imprison \| exile |
| ~ | `prisoner_here :: []` | torture_prisoner \| declare_war_prisoner \| ask_ransom_prisoner \| free_prisoner \| execute_prisoner | torture_prisoner \| declare_war_prisoner \| ask_ransom_prisoner \| execute_prisoner |

### `defs/Knights/skills.in2` (def; ключей 48 → 48; +0 −0 ~24)

| | ключ | A | B |
|---|---|---|---|
| ~ | `common :: fame` | 2, 6, 12 | 4, 8, 16 |
| ~ | `common :: governor` | 100, 300, 500 | 300, 600, 900 |
| ~ | `leadership_m :: params` | 1, 2, 3 | 2, 4, 7 |
| ~ | `dread_m :: params` | -1, -2, -3 | -2, -4, -7 |
| ~ | `swordsman_m :: params` | 50, 100, 200 | 150, 300, 600 |
| ~ | `archer_m :: params` | 50, 100, 200, 20, 30, 50 | 150, 300, 600, 40, 70, 100 |
| ~ | `spearman_m :: params` | 50, 100, 200 | 150, 300, 600 |
| ~ | `cavalry_m :: params` | 50, 100, 200 | 150, 300, 600 |
| ~ | `learning_m :: params` | 20, 50, 100 | 200, 400, 800 |
| ~ | `ballistics_m :: params` | 10, 20, 40 | 250, 500, 1000 |
| ~ | `strategist_m :: params` | 10, 20, 50 | 500, 1000, 2000 |
| ~ | `healer_m :: params` | 20, 40, 70 | 40, 70, 100 |
| ~ | `conqueror_m :: params` | 1, 2, 3 | 2, 4, 7 |
| ~ | `admiral_m :: params` | 25, 50, 100, 2, 3, 4 | 200, 400, 800, 4, 8, 14 |
| ~ | `enforcer_m :: params` | 20, 50, 100, 300, 700, 1000, 2000 | 30, 60, 100, 800, 1600, 3200, 6400 |
| ~ | `tactics_m :: params` | 50, 100, 200 | 400, 800, 1200 |
| ~ | `logistics_m :: params` | 10, 20, 50 | 40, 70, 100 |
| ~ | `siegecraft_m :: params` | 10, 20, 50 | 30, 60, 90 |
| ~ | `joustling_m :: params` | 10, 30, 50 | 300, 600, 900 |
| ~ | `endurance_m :: params` | 10, 20, 30 | 50, 100, 200 |
| ~ | `stalker_m :: params` | 10, 30, 50 | 400, 1000, 1600 |
| ~ | `ironfist_m :: params` | 10, 30, 50 | 200, 400, 800 |
| ~ | `manuvers_m :: params` | 5, 8, 12 | 40, 70, 100 |
| ~ | `fanatic_m :: params` | 1, 3, 6 | 4, 10, 18 |

### `defs/Knights/spies.ini` (def; ключей 188 → 188; +0 −0 ~31)

| | ключ | A | B |
|---|---|---|---|
| ~ | `sign_peace :: c2` | 5 | 6 |
| ~ | `sign_peace :: a1` | 20 | 25 |
| ~ | `sign_peace :: a2` | 5 | 10 |
| ~ | `sign_peace :: a3` | 5 | 10 |
| ~ | `army_revolt :: a1` | 20 | 25 |
| ~ | `army_revolt :: a2` | 5 | 10 |
| ~ | `army_revolt :: a3` | 5 | 10 |
| ~ | `defect :: c2` | 5 | 6 |
| ~ | `hand_town_keys :: a2` | 5 | 10 |
| ~ | `raise_independance :: c2` | 5 | 6 |
| ~ | `raise_independance :: a2` | 5 | 10 |
| ~ | `kill_prince :: c2` | 5 | 6 |
| ~ | `kill_prince :: a2` | 5 | 10 |
| ~ | `kill_king :: c2` | 5 | 6 |
| ~ | `kill_king :: a2` | 5 | 10 |
| ~ | `nasty_gossips :: a2` | 5 | 10 |
| ~ | `nasty_gossips :: c2` | 5 | 6 |
| ~ | `spread_heresy :: a2` | 5 | 10 |
| ~ | `spread_heresy :: c2` | 5 | 6 |
| ~ | `spread_religion :: a2` | 5 | 10 |
| ~ | `propagade_culture :: c2` | 5 | 6 |
| ~ | `steal_treasury :: a2` | 5 | 10 |
| ~ | `trade_scandal :: a2` | 5 | 10 |
| ~ | `trade_scandal :: c2` | 5 | 6 |
| ~ | `arrange_anexion :: a2` | 5 | 10 |
| … | ещё 6 строк | | |

### `defs/Misc/econst.in2` (def; ключей 425 → 425; +1 −1 ~98)

| | ключ | A | B |
|---|---|---|---|
| ~ | `constants :: goldpermarket` | 5 | 3 |
| ~ | `constants :: goldpermerchants` | 30 | 10 |
| ~ | `constants :: relrealmtribute` | 1500 | 150 |
| ~ | `constants :: relgoldtribute1` | 50 | 5 |
| ~ | `constants :: relgoldtribute2` | 100 | 10 |
| ~ | `constants :: relgoldtribute3` | 250 | 25 |
| ~ | `constants :: relgoldtribute4` | 500 | 50 |
| ~ | `constants :: relgoldtribute5` | 1000 | 100 |
| ~ | `constants :: relcostbase` | 80 | 100 |
| ~ | `constants :: relcostgoldtribute1` | 180 | 200 |
| ~ | `constants :: relcostgoldtribute2` | 160 | 180 |
| ~ | `constants :: relcostgoldtribute3` | 140 | 160 |
| ~ | `constants :: relcostgoldtribute4` | 120 | 140 |
| ~ | `constants :: relcostgoldtribute5` | 100 | 120 |
| ~ | `constants :: farmer1base` | 1 | 2 |
| ~ | `constants :: farmer2base` | 1 | 3 |
| ~ | `constants :: builder1base` | 1 | 2 |
| ~ | `constants :: builder2base` | 1 | 3 |
| ~ | `constants :: builder4base` | 1 | 4 |
| ~ | `constants :: trader1base` | 1 | 2 |
| ~ | `constants :: trader2base` | 1 | 3 |
| ~ | `constants :: trader4base` | 1 | 4 |
| ~ | `constants :: trader5zones` | 1 | 2 |
| ~ | `constants :: cleric1base` | 1 | 2 |
| ~ | `constants :: cleric3monast` | 1 | 2 |
| … | ещё 75 строк | | |

### `defs/Misc/morale.csv` (table; ключей 139 → 139; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `enemy_teritory :: max` | 0 | 7 |

### `defs/Quests/unite_almohads.ini` (def; ключей 15 → 15; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `info :: periods` | early | late |

### `defs/Quests/unite_aragon.ini` (def; ключей 19 → 19; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `info :: periods` | early | late |

### `defs/Quests/unite_bulgaria.ini` (def; ключей 22 → 22; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `info :: periods` | late, high, early | late |

### `defs/Quests/unite_burgundy.ini` (def; ключей 11 → 11; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `info :: periods` | early | late |

### `defs/Quests/unite_byzantia.ini` (def; ключей 19 → 19; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `info :: periods` | high | late |

### `defs/Quests/unite_england.ini` (def; ключей 24 → 24; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `info :: periods` | early | late |

### `defs/Quests/unite_golden horde.ini` (def; ключей 13 → 13; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `info :: periods` | early | late |

### `defs/Quests/unite_ireland.ini` (def; ключей 14 → 14; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `info :: periods` | early, late | late |

### `defs/Quests/unite_ottomans.ini` (def; ключей 16 → 16; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `info :: periods` | high | late |

### `defs/Quests/unite_russia.ini` (def; ключей 20 → 20; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `info :: periods` | late, high, early | late |

### `defs/Quests/unite_scotland.ini` (def; ключей 14 → 14; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `info :: periods` | early | late |

### `defs/Quests/unite_serbia.ini` (def; ключей 20 → 20; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `info :: periods` | early | late |

### `defs/Quests/unite_spain.ini` (def; ключей 21 → 21; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `info :: periods` | high, late | late |

### `defs/Rebels/rconst.in2` (def; ключей 80 → 80; +0 −0 ~25)

| | ключ | A | B |
|---|---|---|---|
| ~ | `constants :: expopenfield` | 100 | 200 |
| ~ | `constants :: expsiege` | 100 | 200 |
| ~ | `constants :: expplunder` | 50 | 100 |
| ~ | `constants :: expburn` | 50 | 100 |
| ~ | `constants :: expcastle` | 100 | 200 |
| ~ | `constants :: expbreaksiege` | 100 | 200 |
| ~ | `constants :: expcamp` | 100 | 200 |
| ~ | `constants :: expfort` | 100 | 200 |
| ~ | `constants :: expzone` | 25 | 50 |
| ~ | `constants :: expriver` | 50 | 100 |
| ~ | `constants :: explanding` | 100 | 200 |
| ~ | `constants :: maxrebelsperrealm` | 1 | 2 |
| ~ | `constants :: maxloyalistsrebelsperrealm` | 1 | 2 |
| ~ | `constants :: maxrebelsperkingdom` | 5 | 10 |
| ~ | `constants :: refillelitesquadsperstar` | 2 | 9 |
| ~ | `constants :: addelitesquadsperstar` | 1 | 4 |
| ~ | `constants :: spawncount1` | 3 | 18 |
| ~ | `constants :: spawncount2` | 5 | 15 |
| ~ | `constants :: spawncount3` | 7 | 12 |
| ~ | `constants :: spawnloyalistsperc1` | 10 | 5 |
| ~ | `constants :: spawnloyalistscount1` | 3 | 18 |
| ~ | `constants :: spawnloyalistscount2` | 5 | 15 |
| ~ | `constants :: spawnloyalistscount3` | 7 | 12 |
| ~ | `constants :: thresholdstars2` | 6 | 4 |
| ~ | `constants :: siegeposs` | 50 | 100 |

### `defs/religion/modifiers.in2` (def; ключей 33 → 33; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `catholic_excommunicated :: params` | 0, 0, 0, -2 | 0, 0, 0, -3 |

### `defs/Screens/PlayWnd/kingdom_info.in2` (def; ключей 751 → 750; +0 −1 ~6)

| | ключ | A | B |
|---|---|---|---|
| ~ | `window/taxes_wnd/title/notaxes :: wndrectwh` | 43, 310, 53, 56 | 43, 319, 48, 52 |
| ~ | `window/taxes_wnd/title/notaxes :: image` | Images/Screens/PlayWnd/Taxes/tax_notax.rle | Images/Screens/PlayWnd/Taxes/tax_normal.rle |
| ~ | `window/taxes_wnd/title/nortaxes :: wndrectwh` | 121, 319, 48, 52 | 121, 314, 74, 68 |
| ~ | `window/taxes_wnd/title/nortaxes :: image` | Images/Screens/PlayWnd/Taxes/tax_normal.rle | Images/Screens/PlayWnd/Taxes/tax_double.rle |
| ~ | `window/taxes_wnd/title/tyrtaxes :: wndrectwh` | 197, 314, 74, 68 | 197, 310, 53, 56 |
| ~ | `window/taxes_wnd/title/tyrtaxes :: style` | WL_TRANSPARENT\|BL_NOAUTOBACK\|BL_SOLID | WL_TRANSPARENT\|BL_NOAUTOBACK\|WL_NOMOUSETARGET |
| − | `window/taxes_wnd/title/tyrtaxes :: image` | Images/Screens/PlayWnd/Taxes/tax_double.rle |  |

### `defs/Screens/PlayWnd/menu_royal_members.in2` (def; ключей 79 → 37; +0 −42 ~0)

| | ключ | A | B |
|---|---|---|---|
| − | `window/prince_1 :: [section]` |  |  |
| − | `window/prince_1 :: class` | CRoyalMBtn |  |
| − | `window/prince_1 :: wndrectwh` | 47, 94, 28, 34 |  |
| − | `window/prince_1 :: style` | WL_TRANSPARENT\|BL_SOLID |  |
| − | `window/prince_1 :: image` | images/screens/playwnd/noblemenu/sel_frame.rle |  |
| − | `window/prince_1 :: imagesize` | 4, 2 |  |
| − | `window/prince_1 :: stateorder` | NRSD |  |
| − | `window/prince_1 :: id` | 11 |  |
| − | `window/prince_2 :: [section]` |  |  |
| − | `window/prince_2 :: class` | CRoyalMBtn |  |
| − | `window/prince_2 :: wndrectwh` | 80, 94, 28, 34 |  |
| − | `window/prince_2 :: style` | WL_TRANSPARENT\|BL_SOLID |  |
| − | `window/prince_2 :: image` | images/screens/playwnd/noblemenu/sel_frame.rle |  |
| − | `window/prince_2 :: imagesize` | 4, 2 |  |
| − | `window/prince_2 :: stateorder` | NRSD |  |
| − | `window/prince_2 :: id` | 12 |  |
| − | `window/prince_3 :: [section]` |  |  |
| − | `window/prince_3 :: class` | CRoyalMBtn |  |
| − | `window/prince_3 :: wndrectwh` | 113, 94, 28, 34 |  |
| − | `window/prince_3 :: style` | WL_TRANSPARENT\|BL_SOLID |  |
| − | `window/prince_3 :: image` | images/screens/playwnd/noblemenu/sel_frame.rle |  |
| − | `window/prince_3 :: imagesize` | 4, 2 |  |
| − | `window/prince_3 :: stateorder` | NRSD |  |
| − | `window/prince_3 :: id` | 13 |  |
| − | `window/crown_2 :: [section]` |  |  |
| … | ещё 17 строк | | |

### `defs/Screens/PlayWnd/start_europe.in2` (def; ключей 255 → 174; +0 −81 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `window :: listrectwh` | 244, 67, 600, 500 | 244, 67, 600, 705 |
| − | `window/title :: [section]` |  |  |
| − | `window/title :: class` | CBButton |  |
| − | `window/title :: wndrectwh` | 369, 2, 275, 30 |  |
| − | `window/title :: style` | WL_TRANSPARENT\|BL_NOAUTOBACK\|BL_DRAWSHADOW\|WL_NOMOUSETARGET |  |
| − | `window/title :: textcolor` | 0, 0, 0, 255 |  |
| − | `window/title :: shadowcolor` | 180, 180, 180, 80 |  |
| − | `window/title :: shadowoffset` | 1, 1 |  |
| − | `window/title :: font` | old_eng_18 |  |
| − | `window/title :: text` | start_europe;wnd_title |  |
| − | `window/high :: [section]` |  |  |
| − | `window/high :: class` | CBButton |  |
| − | `window/high :: wndrectwh` | 27, 199, 149, 53 |  |
| − | `window/high :: font` | old_eng_14 |  |
| − | `window/high :: style` | WL_TRANSPARENT\|BL_NOAUTOBACK\|BL_SOLID\|BL_DRAWSHADOW |  |
| − | `window/high :: shadowcolor` | 0, 0, 0, 80 |  |
| − | `window/high :: shadowoffset` | 1, 1 |  |
| − | `window/high :: imagesize` | 3, 2 |  |
| − | `window/high :: image` | Images/Screens/PlayWnd/Start Europe/period_button.rle |  |
| − | `window/high :: stateorder` | NRS |  |
| − | `window/high :: textoffset` | -1, 6 |  |
| − | `window/high :: textcolor` | 217, 189, 131, 255 |  |
| − | `window/high :: textpushed` | 217, 189, 131, 255 |  |
| − | `window/high :: texthigh` | 217, 189, 131, 255 |  |
| − | `window/high :: text` | start_europe;high |  |
| … | ещё 57 строк | | |

### `defs/Spies/bribe_knight.in2` (def; ключей 7 → 7; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `action :: prob` | 10, 30 | 25, 30 |

### `defs/Spies/bribe_town.in2` (def; ключей 7 → 7; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `action :: prob` | 5, 30 | 20, 30 |

### `defs/Spies/counterspy.in2` (def; ключей 7 → 7; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `action :: prob` | 10, 50 | 25, 50 |

### `defs/Spies/decrease_happiness.in2` (def; ключей 8 → 8; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `action :: prob` | 5, 50 | 20, 50 |

### `defs/Spies/espionage.in2` (def; ключей 6 → 6; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `action :: prob` | 30, 70 | 45, 70 |

### `defs/Spies/impel_war.in2` (def; ключей 7 → 7; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `action :: prob` | 5, 30 | 20, 30 |

### `defs/Spies/improve_relation.in2` (def; ключей 7 → 7; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `action :: prob` | 5, 50 | 20, 50 |

### `defs/Spies/incite_disorder.in2` (def; ключей 6 → 6; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `action :: prob` | 5, 30 | 20, 30 |

### `defs/Spies/incite_revolt.in2` (def; ключей 5 → 5; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `action :: prob` | 5, 30 | 20, 30 |

### `defs/Spies/increase_happiness.in2` (def; ключей 8 → 8; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `action :: prob` | 5, 50 | 20, 50 |

### `defs/Spies/kill_king.in2` (def; ключей 5 → 5; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `action :: prob` | 2, 20 | 17, 20 |

### `defs/Spies/kill_knight.in2` (def; ключей 6 → 6; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `action :: prob` | 5, 20 | 20, 20 |

### `defs/Spies/kill_prince.in2` (def; ключей 6 → 6; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `action :: prob` | 2, 30 | 17, 30 |

### `defs/Spies/kill_rebel.in2` (def; ключей 7 → 7; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `action :: prob` | 10, 60 | 35, 60 |

### `defs/Spies/look_for_peace.in2` (def; ключей 6 → 6; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `action :: prob` | 5, 30 | 20, 30 |

### `defs/Spies/protect_family.in2` (def; ключей 7 → 7; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `action :: prob` | 10, 50 | 25, 50 |

### `defs/Spies/protect_king.in2` (def; ключей 7 → 7; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `action :: prob` | 10, 50 | 25, 50 |

### `defs/Spies/protect_knight.in2` (def; ключей 8 → 8; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `action :: prob` | 10, 50 | 25, 50 |

### `defs/Spies/protect_treasury.in2` (def; ключей 7 → 7; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `action :: prob` | 30, 70 | 45, 70 |

### `defs/Spies/ruin_relation.in2` (def; ключей 7 → 7; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `action :: prob` | 5, 50 | 20, 50 |

### `defs/Spies/rumours.in2` (def; ключей 6 → 6; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `action :: prob` | 30, 60 | 45, 60 |

### `defs/Spies/steal_gold.in2` (def; ключей 7 → 7; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `action :: prob` | 10, 60 | 25, 60 |

### `defs/Spies/troops_movement.in2` (def; ключей 7 → 7; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `action :: prob` | 30, 70 | 45, 70 |

### `defs/Units/Military/army_units.in2` (def; ключей 340 → 354; +17 −3 ~14)

| | ключ | A | B |
|---|---|---|---|
| ~ | `unit_23 :: cost` | 300g | 300 |
| ~ | `unit_23 :: require` | workshop | siege workshop |
| ~ | `unit_25 :: typeid` | trebuchet | trebuchet assault |
| ~ | `unit_25 :: label` | units;trebuchet | units;trebuchet assault |
| ~ | `unit_25 :: choice_0` | trebuchet | trebuchet assault |
| ~ | `unit_36 :: typeid` | catapult_siege | catapult assault |
| ~ | `unit_36 :: label` | units;catapult_siege | units;catapult assault |
| ~ | `unit_36 :: choice_0` | catapult_siege | catapult assault |
| ~ | `unit_49 :: typeid` | reserved | siegeTower |
| ~ | `unit_49 :: label` | units;reserved | units;siegeTower |
| ~ | `unit_49 :: def_id` |  | siegeTower |
| ~ | `unit_49 :: add` | 30 | 1 |
| ~ | `unit_49 :: cost` | 300g 200f | 600g |
| ~ | `unit_49 :: require` |  | siege workshop |
| + | `unit_23 :: choice_0` |  | ballista |
| + | `unit_29 :: def_id` |  | ladderman |
| + | `unit_36 :: listinui` |  | 0 |
| + | `unit_50 :: [section]` |  |  |
| + | `unit_50 :: typeid` |  | catapult field |
| + | `unit_50 :: label` |  | units;catapult field |
| + | `unit_50 :: def_id` |  | catapult field |
| + | `unit_50 :: add` |  | 1 |
| + | `unit_50 :: cost` |  | 500g |
| + | `unit_50 :: require` |  | siege workshop |
| + | `unit_51 :: [section]` |  |  |
| … | ещё 9 строк | | |

### `defs/Units/Military/ballista.unit` (def; ключей 42 → 41; +0 −1 ~2)

| | ключ | A | B |
|---|---|---|---|
| ~ | `object :: shootdispersion` | 16 | 32 |
| ~ | `object :: archer` | 0 | 1 |
| − | `object :: battle_pos` | 2 |  |

### `defs/Units/Military/boats/boat.unit` (def; ключей 24 → 25; +1 −0 ~0)

| | ключ | A | B |
|---|---|---|---|
| + | `object :: attackable` |  | 0 |

### `defs/Units/Military/bonuses.ini` (def; ключей 31 → 31; +0 −0 ~3)

| | ключ | A | B |
|---|---|---|---|
| ~ | `groups :: heavyarmor` | feudal knight, teutonic champion, cataphract, knight, knight guard, castle guard | feudal knight, teutonic champion, cataphract, knight guard, heavy crossbow, halberdier |
| ~ | `groups :: bolt` | crossbowman, heavy crossbow | crossbowman, heavy crossbow, longbowman |
| ~ | `groups :: mp_siege` | ballista, catapult, trebuchet, battering ram, ladderman | trebuchet assault, battering ram, ladderman |

### `defs/Units/Military/catapult.unit` (def; ключей 35 → 35; +0 −0 ~3)

| | ключ | A | B |
|---|---|---|---|
| ~ | `object :: shootdispersion` | 32 | 128 |
| ~ | `object :: min_projectiles` | 3 | 1 |
| ~ | `object :: max_projectiles` | 6 | 3 |

### `defs/Units/Military/crusader infantry.unit` — только комментарии/форматирование

### `defs/Units/Military/guard_tower.unit` (def; ключей 27 → 27; +0 −0 ~2)

| | ключ | A | B |
|---|---|---|---|
| ~ | `object :: shootdispersion` | 16 | 64 |
| ~ | `object :: projectileid` | arrow_ballista | arrow_archer |

### `defs/Units/Military/ladderman.unit` (def; ключей 34 → 42; +9 −1 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `object :: nomorale` | 1 | 0 |
| + | `object :: capture` |  | 0 |
| + | `object :: canattack` |  | 1 |
| + | `object :: mounted` |  | 0 |
| + | `object :: nocommand` |  | 0 |
| + | `object :: noselect` |  | 0 |
| + | `object :: noplace` |  | 0 |
| + | `object :: hashealth` |  | 0 |
| + | `object :: archer` |  | 0 |
| + | `object :: spear` |  | 0 |
| − | `object :: battle_pos` | 2 |  |

### `defs/Units/Military/mp_metagroups.ini` (def; ключей 13 → 13; +0 −0 ~12)

| | ключ | A | B |
|---|---|---|---|
| ~ | `groups :: french` | militia, norman, man at arms, swordsman, archer, cavalry, templar, feudal knight, crossbowman, spearman, MP_SIEGE | militia, norman, man at arms, swordsman, archer, cavalry, templar, feudal knight, crossbowman, spearman, ballistaMP, catapultMP, MP_SIEGE |
| ~ | `groups :: british` | militia, swordsman, man at arms, archer, longbowman, hobilar, spearman, highlander, MP_SIEGE | militia, swordsman, man at arms, archer, longbowman, hobilar, spearman, highlander, ballistaMP, catapultMP, MP_SIEGE |
| ~ | `groups :: germanic` | militia, man at arms, swordsman, archer, cavalry, teutonic champion, crossbowman, spearman, feudal knight, MP_SIEGE | militia, man at arms, swordsman, archer, cavalry, teutonic champion, crossbowman, spearman, feudal knight, ballistaMP, catapultMP, MP_SIEGE |
| ~ | `groups :: byzantium` | militia, varangian, roman infantry, archer, pronoi, cataphract, swordsman, spearman, heavy archer, MP_SIEGE | militia, varangian, roman infantry, archer, pronoi, cataphract, swordsman, spearman, heavy archer, ballistaMP, catapultMP, MP_SIEGE |
| ~ | `groups :: balkan` | militia, slav axeman, slav bowman, steppe cavalry, pronoi, cavalry, spearman, archer, swordsman, MP_SIEGE | militia, slav axeman, slav bowman, steppe cavalry, pronoi, cavalry, spearman, archer, swordsman, ballistaMP, catapultMP, MP_SIEGE |
| ~ | `groups :: italian` | militia, swordsman, archer, cavalry, feudal knight, crossbowman, spearman, halberdier, heavy crossbow, MP_SIEGE | militia, swordsman, archer, cavalry, feudal knight, crossbowman, spearman, halberdier, heavy crossbow, ballistaMP, catapultMP, MP_SIEGE |
| ~ | `groups :: norse` | militia, axeman, archer, swordsman, viking, cavalry, spearman, feudal knight, varangian, MP_SIEGE | militia, axeman, archer, swordsman, viking, cavalry, spearman, feudal knight, varangian, ballistaMP, catapultMP, MP_SIEGE |
| ~ | `groups :: ruissian` | militia, slav axeman, slav bowman, swordsman, archer, cavalry, steppe cavalry, spearman, boyar, MP_SIEGE | militia, slav axeman, slav bowman, swordsman, archer, cavalry, steppe cavalry, spearman, boyar, ballistaMP, catapultMP, MP_SIEGE |
| ~ | `groups :: arabian` | militia, saracen, bowman, desert archer, desert cavalry, mameluk, desert spearman, camel rider, MP_SIEGE | militia, saracen, bowman, desert archer, desert cavalry, mameluk, desert spearman, camel rider, ballistaMP, catapultMP, MP_SIEGE |
| ~ | `groups :: spanish` | militia, swordsman, archer, spearman, jinetes, horse archer, crossbowman, heavy swordsman, heavy archer, MP_SIEGE | militia, swordsman, archer, spearman, jinetes, horse archer, crossbowman, heavy swordsman, heavy archer, ballistaMP, catapultMP, MP_SIEGE |
| ~ | `groups :: turkic` | militia, bowman, swordsman, akyndjia, spahia, janissary, ghulam cavalry, axeman, MP_SIEGE | militia, bowman, swordsman, akyndjia, spahia, janissary, ghulam cavalry, axeman, ballistaMP, catapultMP, MP_SIEGE |
| ~ | `groups :: central european` | militia, slav axeman, slav bowman, swordsman, archer, cavalry, horse archer, spearman, heavy swordsman, MP_SIEGE | militia, slav axeman, slav bowman, swordsman, archer, cavalry, horse archer, spearman, heavy swordsman, ballistaMP, catapultMP, MP_SIEGE |

### `defs/Units/Military/tower.unit` (def; ключей 27 → 27; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `object :: shootdispersion` | 16 | 64 |

### `defs/Units/Military/Units.txt` (table; ключей 899 → 915; +22 −6 ~116)

| | ключ | A | B |
|---|---|---|---|
| ~ | `militia :: MP  COST` | 100 | 50 |
| ~ | `swordsman :: MP  COST` | 200 | 300 |
| ~ | `man at arms :: DFNCE (m,r)` | 5 | 20 |
| ~ | `man at arms :: GOLD  COST` | 500 | 700 |
| ~ | `man at arms :: MP  COST` | 300 | 700 |
| ~ | `templar :: DFNCE (m,r)` | 30 | 20 |
| ~ | `templar :: MP  COST` | 700 | 1000 |
| ~ | `highlander :: CTK melee` | 80 | 70 |
| ~ | `highlander :: GOLD  COST` | 300 | 400 |
| ~ | `highlander :: MP  COST` | 300 | 400 |
| ~ | `highlander :: SPECIAL` | attack_hi_in_forest | attack_hi_in_forest, require_catholic |
| ~ | `norman :: SQUAD SIZE` | 40 | 30 |
| ~ | `norman :: MP  COST` | 400 | 500 |
| ~ | `teutonic champion :: SQUAD SIZE` | 25 | 20 |
| ~ | `teutonic champion :: MP  COST` | 700 | 1000 |
| ~ | `viking :: SPECIAL` | attack_hi_in_forest | attack_hi_in_forest, defence_hi_in_forest |
| ~ | `saracen :: MP  COST` | 300 | 200 |
| ~ | `spearman :: MP  COST` | 200 | 300 |
| ~ | `halberdier :: DFNCE (m,r)` | 20 | 40 |
| ~ | `halberdier :: MP  COST` | 600 | 500 |
| ~ | `archer :: MP  COST` | 400 | 500 |
| ~ | `crossbowman :: GOLD  COST` | 800 | 1000 |
| ~ | `crossbowman :: MP  COST` | 600 | 1000 |
| ~ | `crossbowman :: RANGE` | 200, 600 | 300, 800 |
| ~ | `crossbowman :: REQUIRE` | fletcher, armory | axes master, armory |
| … | ещё 119 строк | | |

### `defs/Units/Military/Units.xls` (бинарный: 26112 → 23552 байт)

### `defs/Units/UTF.view` (бинарный: 323 → 326 байт)

