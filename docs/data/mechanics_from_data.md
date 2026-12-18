# Knights of Honor demo: mechanics from the data files

This is a dissection of the mechanics and numbers in the Knights of Honor demo data (English demo v1.06b, 13/09/04; `extracted/demo/`). Every number is quoted from a file and key. Where the data only lists a constant and the formula that uses it lives in the (packed) executable, the formula is marked **interpretation**. Text that appears only in a designer comment inside a def file is quoted as a comment. The file map and syntax are in [README.md](README.md). Machine-readable copies of every table are in [json/](json/).

**Abbreviations used for sources**

| Short | File |
|---|---|
| `econst` | `Defs/Misc/econst.in2` `[constants]` |
| `relation.ini` | `Defs/Misc/relation.ini` `[constants]` |
| `hconst` | `Defs/Happiness/hconst.in2` `[constants]` |
| `rconst` | `Defs/Rebels/rconst.in2` `[constants]` |
| `buildings` | `Defs/economy/buildings.in2` |
| `townlevels` | `Defs/economy/townlevels.in2` |
| `Units.txt` | `Defs/Units/Military/Units.txt` (tab-separated export of `Units.xls`) |
| `army_units` | `Defs/Units/Military/army_units.in2` |
| `spies.ini` | `Defs/Knights/spies.ini` |
| `skills` | `Defs/Knights/skills.in2` |
| `modifiers` | `Defs/religion/modifiers.in2` |
| `MAN`, `GRY`, `IGRO`, `IGN`, `FAQ`, `POSM`, `Castellon` | the guide sources as abbreviated in `research_notes/Разбор Knights of Honor/*.md` |

**Units of measure.** Times are in milliseconds unless noted. `questinfo.ini` uses minutes. Gold/food/worker rates are "per economy tick"; the data never states the tick length. GRY measured 5 real seconds, but that number is not in the data.

**Liveness.** Several systems exist twice in the data: a live version that `Texts/` and `Images/` support, and an older one. This document describes the live version and lists the legacy one separately (README §2.1).

---

## 1. Resources, treasury and the economy tick

| Item | Value | Source |
|---|---|---|
| Kingdom-wide stocks | gold, piety, books | resource letters `g`, `a`, `w` (README §3) |
| Town-local stocks | food, workers ("serfs", `s`), population | `townlevels`, `buildings`; `Texts/help/ui_help;10TownInterface.ini` `worldviewbottom_ri_surfs` "Workers" |
| Piety cap / books cap | 1000 / 1000, but the file says ";resource cap (not used for now)" | `econst` `MaxPiety`, `MaxBooks`. The tutorial text says the caps apply: "The total amount of piety cannot rise higher than 1000." (`Texts/tutorial/ceconomy_piety.ini`) |
| Starting gold / piety (campaign) | 1000 / 0 | `econst` `StartGold`, `StartFaith` |
| Starting gold (multiplayer) | 200 | `econst` `StartGoldMP` |
| Market batch | 10 | `econst` `MarketBatch` (meaning not documented) |
| AI exotics gold threshold | 7500 (probably the treasury above which the AI imports exotics) | `Defs/globals.in2` `[AI] exotics_gold_threshold` |
| Fame (`m`) costs | Honest Word 2000 fame; skill thresholds `fame = 2,6,12` | `hconst` `TDHWPrice = 2000m` (obsolete block); `skills` `[common] fame` |

### 1.1 Taxes and town tributes

| Tax level (UI) | Gold per 100 population | Happiness | Source |
|---|---|---|---|
| No Taxes | 0 | +5 | `econst` `Tax0`; `hconst` `taxesratenone` |
| Normal Taxes | 50 | 0 | `econst` `Tax1`; `hconst` `taxesratefair` |
| (unused) | 0, 0 | – | `econst` `Tax2`, `Tax3` |
| Double Taxes | 100 | −5 | `econst` `Tax4`; `hconst` `taxesratetyrannical` |
| War Tax (one-off) | 50 gold per villager; −5 happiness recovering +1 per 60000 ms; recovery time 300000 ms; −1 Kingdom Power | `econst` `WarTaxesPerVillager`, `WarTaxesRecoveryTime`, `KPDWarTax`; `hconst` `wartaxesval`, `wartaxesexpireval`, `wartaxestime` |

UI names: `Texts/ui/taxratedlg.ini` `[notax]` "No Taxes", `[nortax]` "Normal Taxes", `[tyrtax]` "Double Taxes". The tax rate is "per 100 population" by the comment `; tax rates (per 100 population)`. **Interpretation:** tax gold = rate × population / 100, and the manual's "happy citizens pay taxes" suggests only happy population counts.

"Town Tributes" (`Texts/ui/taxratedlg.ini` `towns_desc`: "Total income from your merchants and craftsmen in all towns. It is affected by the town level and structures built") are, by **interpretation**, the `g` amounts produced by town levels and buildings (§2, §3).

### 1.2 Trade

`econst` `; trade` block:

| Key | Value |
|---|---|
| `GoldPerTownLevel` | 1 |
| `GoldPerMarket` | 2 |
| `GoldPerMerchants` | 10 |
| `GoldPerValuable` | 2 |
| `GoldPerExotic` | 10 |
| `WVSpeedRatio` | 60 |
| `SquadsNearbyRange` | 1000 |

**Interpretation:** these are the weights of a kingdom's trade value ("Trade Potential"): +1 per town level, +2 per Market, +10 per merchant (guild), +2 per trade good, +10 per exotic good. The keys sit under `; trade`, but the formula itself is not in the data. The Silk Route advantage doubles merchant income (`Defs/economy/advantages.in2` `[silk route] params = 200`, comment "Trade profit doubled in %"). King's Economy talent: `Defs/Knights/kingskills.in2` `[economy] params = 10, 20, 30, 1, 3, 5, 10, 20, 30` with the comment "KP improve price bonus (%), add. gold in towns, import upkeep bonus". That reads as −10/20/30% Kingdom Power price, +1/3/5 gold in towns, and −10/20/30% exotic import upkeep at 1/2/3 stars. A Merchant governor adds "+3 for each valuable made in town" at 5 stars (§8.4).

### 1.3 Inflation

`Defs/Misc/inflation.in2`:

| `[caps]`: gross income → target treasury | |
|---|---|
| 0 | 2,000 |
| 10 | 3,000 |
| 20 | 5,000 |
| 50 | 10,000 |
| 100 | 20,000 |
| 300 | 30,000 |
| 1,000 | 70,000 |
| 2,000 | 120,000 |
| 5,000 | 150,000 |

`[inflation]` ("% from cap = inflation %"): treasury at 50% of the cap → 0% inflation; at 100% of the cap → 100% inflation.

So inflation is relative to income: it starts when the treasury exceeds half the income-dependent cap and reaches 100% at the cap. **Interpretation:** the engine interpolates linearly between table rows. The tutorial says what the percentage does: "As long as inflation is at 0% there is no problem. The closer inflation gets to 100%, the smaller your total balance will be." (`Texts/tutorial/ceconomy_gold.ini`). The balance window line is "Inflation Deduction" (`Texts/ui/taxratedlg.ini` `[inflation]`).

### 1.4 Knight hire, upkeep and exotic upkeep

| Item | Value | Source |
|---|---|---|
| Hire any knight (Marshal, Builder, Landlord, Spy, Cleric, Merchant) | 1000 gold | `econst` `HireMarshal`, `HireBuilder`, `HireFarmer`, `HireSpy`, `HireCleric`, `HireTrader` |
| Hire a mercenary | 1000 | `econst` `HireMercenary` (unit of the price not stated) |
| Exotic import upkeep | 100 per exotic | `econst` `UpkeepExotic` |
| Governor install / deinstall costs | install 0 / 0 / 0; deinstall 0, upkeep 100, force 2400 | `econst` `GovernorInstall*`, `GovernorDeinstall*` (meaning of "upkeep" and "force" not documented) |

Knight upkeep by the number of knights of that profession (`econst` `Upkeep<Profession><n>`):

| n-th knight of a profession | Marshal | Spy | Cleric | Merchant (Trader) | Landlord (Farmer) | Builder |
|---|---|---|---|---|---|---|
| 1 | 10 | 10 | 10 | 10 | 10 | 10 |
| 2 | 30 | 30 | 30 | 30 | 30 | 30 |
| 3 | 50 | 50 | 50 | 50 | 50 | 50 |
| 4 | 100 | 100 | 100 | 100 | 100 | 100 |
| 5 | 150 | 150 | 150 | 150 | 150 | 150 |
| 6 | 300 | 300 | 300 | 300 | 300 | 300 |
| 7 | 500 | 500 | 500 | 500 | 500 | 500 |
| 8 | 1000 | 1000 | 1000 | 1000 | 1000 | 1000 |
| 9 | 2000 | 2000 | 2000 | 2000 | 2000 | 2000 |

All six professions use the same ladder. The data includes Merchants (`UpkeepTrader1..9`), although the manual says Merchants have no upkeep (see Guides vs data). **Interpretation:** `UpkeepMarshal<n>` is the total wage for n knights of that profession, not the n-th knight's wage. This reading fits both the manual's "three Marshals will cost almost twice as much as having a Marshal, a Cleric and a Spy" (50 vs 10+10+10) and POSM's "one Marshal 10, two Marshals 30 in total".

### 1.5 Population and food

| Item | Value | Source |
|---|---|---|
| Max realm population | `PopBase = 3`, `PopInc = 3` ("; max realm population") | `econst` |
| Population per castle level (pairs) | level 0: 2,3; level 1: 3,5; level 2: 5,7; level 3: 7,10 | `Defs/globals.in2` `[realm] pop_level_0..3` |
| Min/max pop | `MinPop = 10`, `MaxPop = 10` | `econst` |
| Growth | `GrowthRate = 100`, `GrowthScale = 10000` | `econst` |
| Population conversion time | 1,800,000 ms (30 min) | `econst` `PopConvertTime` |
| Villagers per job | 5 | `econst` `MaxVillagerPerJob` |
| Occupation weights | default 1, farmer 3, carpenter 3, stonecutter 3, ironcutter 3 | `econst` `DefVillagerWeight`, `FarmerWeight`... |
| Idle villager mature time; job change time | 600,000; 300,000 ms | `econst` |
| Army food | `ArmyEatTime = 60`, `ArmyMaxFood = 100` (wagon size), `FoodCost = 0`, `SurfCost = 30` | `econst` `; upkeeps` |
| Plunder / siege speed | `PlunderSpeed = 50`, `SiegeSpeed = 50`, `SiegeEndMin = 10`, `SiegeEndMax = 120` | `econst` `; battle params` |
| Plunder radius / duration | 750 px / 120,000 ms | `Defs/globals.in2` `[Army]` |
| Workers per field / quarry | 3-4 | `Defs/globals.in2` `[CField]`, `[CQuarry]` |
| Trader spawn interval | 15,000 ms | `Defs/globals.in2` `[Traders]` |
| Town Guard cap by castle level 0-3 | 10, 20, 30, 40 | `Defs/globals.in2` `[CCastle] castle_guard_cap_0..3` |

The data has no wagon refill rate and no food consumption per squad other than these keys.

---

## 2. Towns and town levels

A province has one town. The town is upgraded through 12 **town levels**, bought with food and gold (`townlevels`). They are grouped into 4 **castle levels** of 3 town levels each by the `;castle Level N` comments. The online help says food "is the basis for increasing the level of your towns" (`Texts/online help/WhatIs/What is a Landlord.txt`) and "when you upgrade the town all rural areas will upgrade automatically in due course" (`.../FAQ/Can I change my rural areas.txt`).

| section | castle level | gold | food | town bonus | food storage |
|---|---|---|---|---|---|
| town1 | 1 | 300 | 50 | +1 food (town); +1 piety (town); +1 workers (town); +1 gold (town) | 100 |
| town2 | 1 | 500 | 100 | - | - |
| town3 | 1 | 700 | 100 | - | - |
| town4 | 2 | 1000 | 100 | +1 gold (town) | - |
| town5 | 2 | 1200 | 100 | - | - |
| town6 | 2 | 1400 | 100 | - | - |
| town7 | 3 | 2000 | 200 | +1 gold (town) | - |
| town8 | 3 | 2200 | 200 | - | - |
| town9 | 3 | 2400 | 200 | - | - |
| town10 | 4 | 3000 | 400 | +1 gold (town) | - |
| town11 | 4 | 3500 | 400 | - | - |
| town12 | 4 | 4000 | 400 | +2 gold (town); +2 food (town); +2 piety (town) | - |

So a fully developed town (`town12`) has paid 2,350 food and 22,200 gold in total. Its base production from levels alone is +3 food, +3 piety, +1 workers and +6 gold, plus 100 food storage (sum of `base_bonus` and `foodstoragebonus` over the 12 sections). Buildings are grouped under the same `;castle Level 1..4` headers (§3). **Interpretation:** a building can be built only when the town has reached its castle level.

Garrison squads that guard each town at game start are in `Maps/Europe/map/realms.ini` `[castle] [army]`: every one of the 168 provinces has `type = 2, level = 0, count = 10` (one squad of unit slot 2, which is `swordsman` in `army_units [unit_2]`). Starting castle levels in `realms.ini` are 3 for 94 provinces, 0 for 73 and 2 for one (`[castle] level`).

`Maps/Europe/map/diff_levels.ini`: "specify min & max realms count for normal difficult level; less then min means hard level; more then max means easy level", `normal = 3,4`. A kingdom's difficulty label at selection therefore follows its province count: fewer than 3 is hard, 3-4 normal, more than 4 easy. Both demo kingdoms (Scotland and Bohemia, 2 provinces each) count as hard.

---

## 3. Buildings

68 buildings in `buildings`; 66 if Church/Mosque and Cathedral/Holy Mosque are counted once. Costs are gold and workers (`cost = <n>s, <n>g`). Bonus locations: `base_bonus` = in the town, `villages_bonus`, `farms_bonus`, `monasteries_bonus`, `harbours_bonus` (coastal villages) and `zones_bonus` (all rural areas), as rendered by `Texts/help/ui_help;07CostBonus.ini`. `siegedefencebonus` = "siege defence for the town", `attritionbonus` = "siege attrition for the town", `foodstoragebonus` = food storage, `happiness` = "happiness in the province". "Replaces" means the `override` key: the building upgrades the named one in place.

| id | in-game name | castle lvl | gold | workers | requires | replaces (upgrade of) | produces | production bonus | other effects | religion |
|---|---|---|---|---|---|---|---|---|---|---|
| `town watch` | Town Watch House | 1 | 300 | 100 | - | - | - | - | - | - |
| `granary` | Granary | 1 | 300 | 200 | - | - | - | +1 food (town) | food storage +100 | - |
| `inn` | Inn | 1 | 300 | 100 | - | - | - | +1 workers (town) | happiness +2 | - |
| `taxcollector's office` | Tax Collector's Office | 1 | 800 | 200 | - | - | - | +1 gold (villages) | happiness -1 | - |
| `toolsmith` | Tool Smithy | 1 | 500 | 200 | - | - | - | +1 workers (town) | - | - |
| `fisherman` | Fishmonger | 1 | 300 | 200 | feature: fish | - | - | +1 food (coastal villages) | - | - |
| `hunters huts` | Hunter's Huts | 1 | 300 | 200 | feature: game | - | hides | +1 gold (town) | - | - |
| `sheep farm` | Sheep Farm | 1 | 800 | 200 | feature: pasture | - | - | +1 food (farms) | - | - |
| `cattle farm` | Cattle Farm | 1 | 1000 | 200 | feature: pasture | - | meat | +1 food (town) | - | - |
| `horse breed` | Stud Farm | 1 | 1000 | 200 | feature: pasture | - | horses | +1 workers (town) | - | - |
| `quarry` | Quarry | 1 | 1000 | 200 | toolsmith, feature: marble deposits | - | - | +1 workers (villages) | happiness -2 | - |
| `silver mine` | Silver Mine | 1 | 3000 | 400 | toolsmith, feature: silver deposits | - | silver | +5 gold (town) | happiness -2 | - |
| `brinepit mine` | Salt Mine | 1 | 500 | 200 | toolsmith, feature: sal | - | salt | - | food storage +100 | - |
| `hemp field` | Hemp Field | 1 | 2000 | 200 | feature: fertile soil | - | - | - | - | - |
| `vineyard` | Vineyard | 1 | 2000 | 200 | feature: fertile soil | - | - | +1 food (farms) | - | - |
| `hives` | Apiary | 1 | 1000 | 200 | feature: fertile soil | - | honey | - | - | - |
| `training grounds` | Training Grounds | 2 | 500 | 200 | - | - | - | - | - | - |
| `bakery` | Bakery | 2 | 2000 | 500 | granary | - | - | +1 food (town); +1 food (farms) | food storage +200 | - |
| `fletcher` | Fletcher | 2 | 1000 | 300 | training grounds | - | - | - | - | - |
| `swordsmith` | Swordsmith | 2 | 1000 | 300 | training grounds | - | - | - | - | - |
| `spear master` | Spear Maker | 2 | 1000 | 300 | training grounds | - | - | - | - | - |
| `chain mail` | Chain Mail Workshop | 2 | 2000 | 300 | armory | - | - | - | - | - |
| `armory` | Armoury | 2 | 2000 | 300 | training grounds | - | - | - | - | - |
| `axes master` | Axe Smith | 2 | 1000 | 300 | training grounds | - | - | +1 workers (town) | - | - |
| `palisade` | Palisade | 2 | 4000 | 600 | - | - | - | - | - | - |
| `hostel` | Hostel | 2 | 2000 | 500 | inn | inn | - | +2 workers (villages) | happiness +3 | - |
| `market` | Market | 2 | 3000 | 400 | taxcollector's office | - | - | +1 gold (town); +1 gold (villages) | - | - |
| `library` | Library | 2 | 5000 | 1500 | parchment maker | - | - | +1 books (town) | - | - |
| `siege workshop` | Siege Workshop | 2 | 3000 | 700 | training grounds, toolsmith | - | - | - | - | - |
| `church` | Church | 2 | 3000 | 700 | - | - | - | +1 books (town); +1 piety (monasteries) | - | catholic, orthodox |
| `mosque` | Mosque | 2 | 3000 | 500 | - | - | - | +1 books (town); +1 piety (monasteries) | - | muslim |
| `docks` | Docks | 2 | 2000 | 500 | fisherman | fisherman | - | +1 gold (coastal villages); +2 food (coastal villages) | - | - |
| `harbour` | Harbour | 2 | 3000 | 800 | docks | - | - | +3 gold (coastal villages) | - | - |
| `pickler` | Pickler | 2 | 1000 | 500 | fisherman, brinepit mine | - | - | +3 food (coastal villages) | food storage +100 | - |
| `parchment maker` | Parchment Maker | 2 | 1000 | 500 | sheep farm | - | parchment | - | - | - |
| `spinnig-wheel` | Spinning Mill | 2 | 1000 | 500 | sheep farm | - | wool | - | - | - |
| `butcher` | Butcher | 2 | 2000 | 500 | brinepit mine, cattle farm | - | - | +1 food (town); +2 food (farms) | food storage +200 | - |
| `tannery` | Tannery | 2 | 2000 | 500 | cattle farm, toolsmith | - | leather | - | - | - |
| `sculptors guild` | Sculptors Guild | 2 | 3000 | 500 | quarry | - | statues | - | happiness +2 | - |
| `stonemason` | Stonemason | 2 | 3000 | 500 | quarry | - | columns | +1 workers (town) | siege defence +10 | - |
| `weaver` | Weaving Mill | 2 | 3000 | 500 | hemp field, toolsmith | - | linen | - | - | - |
| `tackling maker` | Rigger's Store | 2 | 3000 | 500 | hemp field, wax maker, toolsmith | - | tackling | +2 gold (coastal villages) | - | - |
| `dyes workshop` | Dyes Workshop | 2 | 2000 | 500 | toolsmith, feature: minerals | - | dyes | - | - | - |
| `ink maker` | Ink Maker | 2 | 2000 | 500 | feature: minerals | - | ink | - | - | - |
| `winery` | Winery | 2 | 3000 | 500 | vineyard | - | wine | - | happiness +5 | - |
| `wax maker` | Wax Maker | 2 | 2000 | 500 | hives | - | wax | - | - | - |
| `stable` | Stable | 2 | 2000 | 500 | granary | - | - | - | - | - |
| `swords master` | Sword Mastersmithy | 3 | 5000 | 500 | swordsmith | swordsmith | - | - | siege defence +5 | - |
| `halberd master` | Halberd Mastersmithy | 3 | 5000 | 500 | spear master | spear master | - | - | siege defence +5 | - |
| `scale armor` | Scale Armourer | 3 | 3000 | 500 | armory | - | - | - | siege defence +5 | - |
| `plate armor` | Plate Armourer | 3 | 5000 | 500 | armory | - | - | - | siege defence +5 | - |
| `stone wall` | Stone Wall | 3 | 5000 | 1500 | palisade | palisade | - | - | siege defence +10 | - |
| `corner towers` | Corner Towers | 3 | 8000 | 1200 | stone wall | - | - | - | siege attrition +700 | - |
| `ballista towers` | Ballista Towers | 3 | 5000 | 1200 | stone wall | - | - | - | siege attrition +1000 | - |
| `gate towers` | Gate Towers | 3 | 8000 | 1500 | stone wall | - | - | - | siege attrition +500 | - |
| `wall platforms` | Drum Towers | 3 | 3000 | 1200 | stone wall | - | - | - | siege defence +5 | - |
| `trench` | Moat | 3 | 3000 | 1000 | - | - | - | - | siege defence +20 | - |
| `admiralty` | Admiralty | 3 | 6000 | 1500 | harbour | harbour | - | +5 gold (coastal villages) | - | - |
| `tailor` | Tailor | 3 | 3000 | 500 | weaver, dyes workshop | - | clothes | - | - | - |
| `scribe` | Scribe's Office | 3 | 3000 | 800 | ink maker, parchment maker | - | - | - | - | - |
| `bulwark` | Bulwark | 4 | 8000 | 3000 | stone wall | stone wall | - | - | siege defence +20 | - |
| `merchant guild` | Merchant Guild | 4 | 10000 | 3000 | market, tailor, winery | market | - | +2 gold (town); +2 gold (all rural areas) | - | - |
| `cauldrons` | Cauldrons | 4 | 3000 | 1000 | gate towers, toolsmith | gate towers | - | - | siege defence +5 | - |
| `catapults` | Catapults | 4 | 8000 | 1000 | wall platforms, toolsmith | wall platforms | - | - | siege attrition +2000 | - |
| `university` | University | 4 | 10000 | 2000 | library, scribe | library | books | +1 books (town); +3 books (monasteries) | - | - |
| `cathedral` | Cathedral | 4 | 10000 | 3000 | church, wax maker, dyes workshop, sculptors guild | church | - | +2 piety (town); +3 piety (monasteries); +3 gold (monasteries) | happiness +10; siege defence +20 | - |
| `coast guard` | Coast Guard | 4 | 5000 | 2000 | admiralty, town watch, stonemason | admiralty | - | +5 gold (coastal villages) | - | - |
| `grand mosque` | Holy Mosque | 4 | 10000 | 3000 | mosque, wax maker, dyes workshop, sculptors guild | mosque | - | +2 piety (town); +3 piety (monasteries); +3 gold (monasteries) | happiness +10; siege defence +20 | - |

Notes on the table:

- **Wonder caps.** `econst` `CathCount = 5`, `MerchCount = 5`, `UnivCount = 5`. **Interpretation:** at most 5 Cathedrals, Merchant Guilds and Universities can exist. This matches IGRO's "only about 4-5 can be built across all of Europe".
- **Religion.** Church needs `relreq = catholic,orthodox`; Mosque needs `relreq = muslim`. Both have the same effect. Cathedral (from Church) and Holy Mosque (`[grand mosque]`, from Mosque) are identical too.
- **Required trade goods.** No building needs a trade good. Unit recruitment does: Horses for cavalry (§6.2).
- **AI build order** (`Defs/economy/ai_build.in2`):
  - `[army]` levels 1-5: training grounds → swordsmith, fletcher, spear master → chain mail, siege workshop, axes master → stable, swords master, halberd master → plate armor, scale armor.
  - `[fortifications]` levels 1-3: town watch → palisade, stone wall, gate towers, corner towers, wall platforms, trench → bulwark, ballista towers, catapults, cauldrons.
  - `[development]` is marked "UNUSED AT PRESENT".
- **Start-of-game town presets** (`Defs/economy/town templates.ini`): `misery` (weight 200, 0 structures), `small poor` (`iweight = 400`, a typo of `weight`, 2 structures), `small good` (400, 3, adds town watch), `medium` (100, 3, adds pallisade, training grounds, town watch), plus named presets for Rome, Thrace, Paris, Orlean, Anglia, Venice, Genoa, Nassau, Pfalz, Wurtemberg, Alexandria and Palestina. Some preset names (`drum towers`, `tax office`, `pallisade`) do not match building ids.

Rush-building (force-complete for gold) and demolition refunds have no constants in the data.

---

## 4. Rural settlements (zones)

Rural areas are `CHouseDef` objects in `Defs/Structures/Zones/{euro,arab,others}/*.house`. Each has a `produce_res` code and a `religion` (1 Christian, 2 Muslim, 3 pagan):

| Zone id (examples) | `name` | `produce_res` | Variants |
|---|---|---|---|
| `village_zone`, `village_zone_2..9`, `village_zone_arab..` | houses;village | 0 | 9 euro, 6 arab |
| `quarry_zone` | houses;quarry | 1 | 1 |
| `forest_zone`, `_2.._4` | houses;forest huts | 2 | 4 |
| `farm_zone`, `_2`, `_3`, `_arab..` | houses;farm | 3 | 3 euro, 3 arab |
| `foundry_zone`, `_2` | houses;foundry | 4 | 2 |
| `monastery_zone`, `_2`, `_3`; `monastery_zone_arab` (mosque); `monastery_zone_pagan` (`stonehenge_1.house`) | houses;monastery | 5 | 3 euro, 3 arab, 6 mixed, 1 pagan |
| `harbor_zone`, `harbor_zone_arab` | houses;harbor | 0 | 1 + 1 |
| `outpost_zone..` (`*.house.1`, not loaded by the `*.house` glob) | houses;outpost | – | 3 |

What each zone produces comes from the online help and the building bonus keys, not from a number in the zone files:

- Villages give workers ("Villages provide the towns with workers", `Texts/online help/WhatIs/What is a village.txt`).
- Farms give food (`What is a farm.txt`).
- Monasteries give piety (`What is a monastery.txt`).
- Coastal villages ("harbours") give gold and food (`harbours_bonus` of Fishmonger, Docks, Harbour, Admiralty).

Forest huts, quarries and foundries have no matching bonus key in `buildings.in2` (no `forests_bonus`). They look like leftovers of the older wood/stone/iron economy (`Zone Price.txt`, `tm.in2`, legacy "Great Mine" advantage).

`Defs/Structures/Zone Price.txt` (design note, older notation: w = wood, s = stone, p = population, t = time) gives three zone levels: "Build", "Upgrade 1", "Upgrade 2". The castle row reads `100f 100w 100s 60t` / `150f 150w 150s 60t` / `200f 200w 200s 60t`, "Repair 2000*(L-1)+1000". It is not used by the live rules.

`Builder` governors speed up zone upgrades ×120% at 2 stars and ×150% at 3 stars (`econst` `Builder2ZonesUpgrade`, `Builder3ZonesUpgrade`).

**Rural areas per province.** `Maps/Europe/map/zones.ini` places 1,015 zone objects over the 168 provinces: 617 villages, 200 farms, 98 harbours, 47 monasteries, 29 forests, 12 foundries and 12 quarries. Most provinces have 5-7. `Maps/Europe/map/devlevels.ini` has, per period and sub-level `.0`-`.3`:

- `villages` (%)
- `zone_levels` (%, 3 values)
- `castle_levels` (%, 4 values)
- `castle_wall`, `castle_buildings`, `castle_towers` (%)

Two examples: `1000.0`: villages 65, zone_levels 50,40,10, castle_levels 30,40,20,10, castle_wall 20. `1200.3`: villages 20, castle_wall 80. The kingdom file headers carry `devlevel = 25 / 50 / 75` for periods 800 / 1000 / 1200. **Interpretation:** the start-of-game development is rolled from these percentages, so the zone types in `zones.ini` may not be final. The data does not prove this.

Province features (fish, game, pasture, marble deposits, silver deposits, brine "sal", fertile soil, minerals) are **not** assigned in any plain-text map file. They are probably in the binary `realms.dt`. "Each province can have up to three landscape features" (`Texts/online help/WhatIs/What is a Province Feature.txt`).

---

## 5. Trade goods, exotic goods, province features, Kingdom Advantages

### 5.1 Province features (`Defs/economy/assets.in2`)

| id | in-game name | enables |
|---|---|---|
| `fish` | Fishery | Fishmonger |
| `game` | Gameland | Hunter's Huts |
| `pasture` | Pasture | Sheep Farm, Cattle Farm, Stud Farm |
| `marble deposits` | Marble Deposits | Quarry |
| `silver deposits` | Silver Ore | Silver Mine |
| `sal` | Brine Deposits | Salt Mine |
| `fertile soil` | Fertile Soil | Hemp Field, Vineyard, Apiary |
| `minerals` | Mineral Deposits | Dyes Workshop, Ink Maker |

### 5.2 Trade goods (`Defs/economy/valuables.in2`, 19)

| id | in-game name | produced by | needed by advantages |
|---|---|---|---|
| `wax` | Wax | Wax Maker | great cathedral, silk route, age of discoveries, crop rotation, urbanization |
| `honey` | Honey | Apiary | silk route, spring festival |
| `wine` | Wine | Winery | secret order, spring festival |
| `ink` | Ink | Ink Maker | secret order, age of enlightment |
| `linen` | Linen | Weaving Mill | silk route, age of discoveries, urbanization |
| `salt` | Salt | Salt Mine | age of discoveries, crop rotation, urbanization |
| `silver` | Silver | Silver Mine | glorious conquest, secret order, great cathedral, great fortress, spring festival |
| `hides` | Hides | Hunter's Huts | silk route |
| `parchment` | Parchment | Parchment Maker | secret order, age of enlightment |
| `books` | Illustrated Books | University | great cathedral, age of enlightment |
| `wool` | Wool | Spinning Mill | silk route |
| `meat` | Meat | Cattle Farm | age of discoveries, urbanization, spring festival |
| `leather` | Leather | Tannery | glorious conquest, crop rotation |
| `horses` | Horses | Stud Farm | glorious conquest, silk route, crop rotation |
| `statues` | Statues | Sculptors Guild | great cathedral, great fortress, spring festival |
| `columns` | Columns | Stonemason | great fortress |
| `clothes` | Clothes | Tailor | secret order, age of discoveries, urbanization |
| `tackling` | Tackling | Rigger's Store | age of discoveries |
| `dyes` | Dyes | Dyes Workshop | glorious conquest, great cathedral, great fortress |

### 5.3 Exotic goods (`Defs/economy/exotics.in2`, 7)

| id | in-game name | cost | import time | requires | needed by advantages |
|---|---|---|---|---|---|
| `gems` | Gemstones | 5000 gold | 120000 ms | admiralty | secret order, great cathedral |
| `silk` | Silk | 5000 gold | 120000 ms | admiralty | glorious conquest, silk route, age of enlightment |
| `ebony` | Ebony | 5000 gold | 120000 ms | admiralty | great fortress |
| `ivory` | Ivory | 5000 gold | 120000 ms | admiralty | silk route, age of enlightment, great fortress |
| `spices` | Spices | 5000 gold | 120000 ms | admiralty | urbanization |
| `sugar` | Sugar | 5000 gold | 120000 ms | admiralty | spring festival |
| `amber` | Amber | 5000 gold | 120000 ms | admiralty | great cathedral |

`exotics.in2` also has a commented-out `;[dyes]` exotic. Running cost: `econst` `UpkeepExotic = 100` per imported exotic (**interpretation**). The King's Economy talent lowers it by 10/20/30% (`kingskills` comment "import upkeep bonus").

### 5.4 Kingdom Advantages (`Defs/economy/advantages.in2`, 10)

An advantage is active while the kingdom has every listed good (`req`). `params` holds the effect value; the meaning is from the in-file comment.

| id | in-game name | required goods | params | designer comment (in file) | tooltip text (Texts/economy/advantages.ini) |
|---|---|---|---|---|---|
| `glorious conquest` | Glorious Conquest | leather, horses, silver, dyes, silk | 3 | army morale bonus | Creation of the Glorious Conquest will improve your military ability immensely. It causes all of your units to fight even more bravely and have a higher morale of +3%. |
| `secret order` | Secret Order | silver, parchment, ink, wine, clothes, gems | 10 | Espionage chances to success += % | Establishing the Secret Order gives your spies a significant advantage in espionage. Your spies get better training and gain more knowledge, this will improve their chance of success by 10%. |
| `great cathedral` | Grand Cathedral | books, statues, silver, wax, dyes, amber, gems | 200 | Cathedral bonuses doubled (in %) | The main achievement of the Grand Cathedral is to increase the faith within your kingdom. Visitors to your cathedrals will be awed and the bonus of all Cathedrals is doubled. |
| `silk route` | Silk Route | horses, wool, hides, honey, wax, linen, silk, ivory | 200 | Trade profit doubled in % | Discovery of the famous Silk Route grants you access to previously unknown precious goods. The demand for these goods is so high that the income of all your merchants is doubled. |
| `age of discoveries` | Age Of Discoveries | meat, salt, tackling, linen, wax, clothes | 5 | Harbors +5 gold | Entering the Age of Discoveries will allow you to access never before seen riches. Your ships return fully loaded from the New World and cause all your coastal villages to raise +5 gold. |
| `age of enlightment` | Age Of Enlightenment | books, ink, parchment, ivory, silk | 200 | Universities bonus doubled (in %) | Accessing the Age of Enlightenment will allow you to hire the most respected scientists, doctors and philosophers to teach at your universities. The written books in your universities are doubled. |
| `great fortress` | Grand Fortress | columns, statues, silver, dyes, ebony, ivory | 130 | Siege times when defending +30% | Creating the Grand Fortress makes your population feel safer because of your protection. During sieges, your towns stand 30% longer against the besieging enemy. |
| `crop rotation` | Crop Rotation | leather, wax, salt, horses | 1, 100 | +1 food all farms; +100 food storage | The Crop Rotation is an outstanding achievement of farming. It enables your farmers to exploit your farmlands even more and it increases the food output by +1% and grants +100% additional storage within your towns. |
| `urbanization` | Urbanisation | meat, clothes, wax, linen, salt, spices | 130 | +1, 2, 3, 4 max population for castles 0,4,8,12 / +30% max pop (in %) | Starting the Urbanisation of your kingdom attracts more serfs from other kingdoms to move into your towns. Your population increases by 30%. |
| `spring festival` | Spring Festivals | wine, honey, meat, silver, statues, sugar | 2, 5 | All Inns give +2 and hostels +5 happiness additionally | Granting the Spring Festivals to your citizens is a welcome alternative from their daily hard work. The ale consumption increases and famous performing bards entertain the people. It increases the happiness in towns that have an inn by +2% and happiness in those that have a hostel by +5%. |

The tooltips render `params` as percentages in places where the effect is a flat value. For example Glorious Conquest is "+3%" in the tooltip, while the comment says morale +3 and the morale scale is 0-10 (§7). Urbanisation's comment keeps an older idea ("+1, 2, 3, 4 max population for castles 0,4,8,12"), but the live parameter is `130` ("+30% max pop (in %)").

The 10 advantages use all 19 goods and all 7 exotics. Silver is needed by 5 advantages and Wax by 5.

**Legacy design** (`Defs/Misc/advantages.in2`, no icons and no texts in the demo): 12 advantages over 16 different goods (copper, tin, marble, sheep, herbs, sulphur, glass...).

| id (Defs/Misc/advantages.in2) | req | params | group |
|---|---|---|---|
| Royal Nobility | copper, glass, marble, silver | 3 | 0 |
| Code Of Chivalry | silk, tin, marble, silver |  | 0 |
| Cornucopia | silver, wax, tin, wine | 1, 1 | 0 |
| Round Table | sulphur, glass, salt, herbs | 100 | 1 |
| Grand Cathedral | sheep, hides, marble, parchment | 1, 4, 50 | 1 |
| Secret Order | sulphur, hides, salt, silver | 25, 50 | 1 |
| Iron Fist | sheep, honey, wax, herbs | 75 | 2 |
| Great Mine | honey, wine, tin, copper | 1, 1 | 2 |
| Glorious Conquest | copper, linen, salt, herbs | 2, 150 | 2 |
| Age Of Exploration | parchment, ink, silver, hides | 4, 150 | 3 |
| Free Ale | tin, linen, wine, ink | 5 | 3 |
| Tree Of Life | copper, salt, tin, glass | 5 | 3 |

---

## 6. Units

### 6.1 Unit statistics (`Units.txt`)

`Units.txt` is the only file with combat numbers. The `.unit` object files carry flags and sprites only. Column headers in the file are: `UNIT ID, HP, DFNCE (m,r), CTK melee, CTK ranged, DMG melee, DMG ranged, ATTRN (d,a), SQUAD SIZE, GOLD COST, FOOD COST, EXP COST, MP COST, RANGE, WALK SPEED, RUN SPEED, STMNA, MRL, REQUIRE, ENG. LVL, SPECIAL, Voice`. The stamina column `STMNA` is empty for every unit.

**Interpretation of the columns**

| Column | Reading |
|---|---|
| CTK | Chance-to-kill rating; can exceed 100 (Knight 250). The manual says units have no hit points ("one life"). |
| DFNCE | Defence, subtracted against CTK (hypothesis; no formula in the data). |
| DMG | Damage to objects that have health: siege engines (`HP` 300-1000) and buildings. Example: Battering Ram `DMG melee 200`. |
| ATTRN (d,a) | Siege attrition when defending and attacking. `bonuses.ini` defines the pseudo-target "ATTRITION - siege attrition damage". |
| EXP COST | 100/150/200% experience-requirement multiplier. |
| MP COST | Multiplayer army-picker price. |
| RANGE | Min,max range in pixels. |
| ENG. LVL | The Marshal's Engineering level needed to carry the unit. |

| id | name | men | gold | food | CTK melee | CTK ranged | def | DMG melee | DMG ranged | ATTRN | range (min,max) | walk/run | morale | HP | EXP cost | MP cost | eng. lvl | special | .unit flags |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `militia` | Peasants | 40 | 50 | 20 | 20 | 0 | - | 10 | 0 | 10 | - | 30/60 | -2 | - | 100% | 100 | - | - | - |
| `swordsman` | Swordsmen | 30 | 300 | 50 | 60 | 0 | - | 15 | 0 | 20 | - | 30/60 | - | - | 100% | 200 | - | - | - |
| `man at arms` | Men-At-Arms | 30 | 500 | 50 | 80 | 0 | 5 | 15 | 0 | 20 | - | 30/60 | - | - | 100% | 300 | - | - | - |
| `templar` | Templars | 20 | 1000 | 50 | 140 | 0 | 10 | 15 | 0 | 50 | - | 30/60 | +3 | - | 200% | 800 | - | require_catholic | - |
| `highlander` | Highlanders | 30 | 300 | 50 | 70 | 0 | - | 15 | 0 | 20 | - | 40/60 | - | - | 200% | 300 | - | - | - |
| `norman` | Normans | 30 | 500 | 50 | 65 | 0 | - | 15 | 0 | 20 | - | 30/60 | - | - | 200% | 400 | - | - | - |
| `teutonic champion` | Teutonic Knights | 20 | 1000 | 50 | 120 | 0 | 40 | 40 | 0 | 50 | - | 20/50 | +5 | - | 200% | 800 | - | require_catholic | - |
| `viking` | Vikings | 30 | 300 | 70 | 70 | 0 | - | 40 | 0 | 20 | - | 30/60 | +3 | - | 200% | 300 | - | - | - |
| `saracen` | Saracens | 30 | 200 | 50 | 60 | 0 | - | 15 | 0 | 20 | - | 30/60 | - | - | 200% | 300 | - | require_muslim | - |
| `spearman` | Spearmen | 30 | 300 | 50 | 45 | 0 | - | 20 | 0 | 20 | - | 30/60 | - | - | 100% | 200 | - | - | spear |
| `halberdier` | Halberdiers | 30 | 500 | 50 | 55 | 0 | 20 | 20 | 0 | 50 | - | 30/60 | - | - | 200% | 500 | - | - | spear |
| `archer` | Archers | 20 | 500 | 50 | 30 | 80 | - | 15 | 5 | 200,100 | 250,700 | 30/60 | - | - | 100% | 400 | - | - | archer |
| `crossbowman` | Crossbowmen | 20 | 800 | 50 | 35 | 100 | - | 15 | 5 | 300,150 | 250,600 | 30/60 | - | - | 200% | 600 | - | - | archer |
| `longbowman` | Longbowmen | 20 | 1000 | 50 | 30 | 140 | - | 15 | 5 | 500,300 | 300,900 | 30/60 | - | - | 200% | 700 | - | - | archer |
| `janissary` | Janissaries | 30 | 400 | 50 | 80 | 80 | - | 20 | 5 | 300,200 | 250,700 | 40/60 | - | - | 200% | 500 | - | - | archer |
| `cavalry` | Light Cavalry | 15 | 1000 | 100 | 120 | 0 | - | 20 | 0 | 10 | - | 70/120 | - | - | 100% | 700 | - | - | mounted |
| `hobilar` | Hobilars | 15 | 800 | 70 | 140 | 0 | - | 20 | 0 | 10 | - | 70/120 | - | - | 200% | 800 | - | - | mounted |
| `mongol` | Mongolian Cavalry | 20 | 600 | 100 | 100 | 100 | - | 20 | 10 | 200,80 | 300,700 | 70/120 | - | - | 200% | 800 | - | - | mounted, archer |
| `horse archer` | Horse Archers | 15 | 900 | 100 | 80 | 60 | - | 15 | 5 | 100,40 | 300,700 | 70/120 | - | - | 100% | 600 | - | - | mounted, archer |
| `cataphract` | Cataphracts | 10 | 1800 | 200 | 250 | 0 | 30 | 30 | 0 | 20 | - | 60/100 | - | - | 200% | 1000 | - | - | mounted |
| `feudal knight` | Feudal Knights | 10 | 2000 | 150 | 220 | 0 | 50 | 30 | 0 | 50 | - | 70/120 | +3 | - | 200% | 1000 | - | autocharge | mounted |
| `boyar` | Boyars | 15 | 1500 | 100 | 170 | 0 | 20 | 30 | 0 | 30 | - | 70/120 | - | - | 200% | 900 | - | - | mounted |
| `camel rider` | Camel Riders | 20 | 700 | 70 | 80 | 0 | - | 20 | 0 | 10 | - | 60/100 | - | - | 200% | 600 | - | - | mounted, spear |
| `ladderman` | Laddermen | 8 | 800 | 50 | 0 | 0 | - | 0 | 0 | 0 | - | 20/50 | - | - | 100% | 100 | 0 | - | siege, nomorale |
| `castle guard` | Town Guards | 20 | 0 | 0 | 120 | 0 | - | 20 | 0 | n | - | 30/60 | - | - | 100% | - | - | - | spear |
| `knight guard` | - | 10 | 0 | 0 | 250 | 0 | 30 | 30 | 0 | 0 | - | 70/120 | - | - | 100% | - | - | - | mounted |
| `knight` | Knight | 10 | 0 | 0 | 250 | 0 | 30 | 40 | 0 | 0 | - | 70/120 | +5 | - | 100% | - | - | - | mounted |
| `ballista` | Ballistas | 1 | 1200 | 0 | 0 | 800 | - | 0 | 40 | 100,80 | - | -/- | - | 300 | 100% | 500 | 1 | - | siege, hashealth, nomorale |
| `catapult` | Catapult | 1 | 2000 | 0 | 0 | 400 | - | 0 | 20 | 200,300 | 400,800 | -/- | - | 300 | 100% | 500 | 2 | - | siege, hashealth, nomorale |
| `trebuchet` | Trebuchet | 1 | 5000 | 0 | 0 | 200 | - | 0 | 50 | 500,800 | 400,1000 | -/- | - | 500 | 100% | 800 | 3 | - | siege, hashealth, nomorale |
| `catapult tower` | - | 1 | 0 | 0 | 0 | 800 | - | 0 | 70 | 0 | - | -/- | - | - | 100% | - | - | - | hashealth |
| `battering ram` | Battering Ram | 1 | 1000 | 0 | 0 | 0 | - | 200 | 0 | 0 | - | -/- | - | 1000 | 100% | 300 | 1 | - | siege, hashealth, nomorale |
| `ballista tower` | - | 1 | 0 | 0 | 0 | 600 | - | 0 | 20 | 0 | 300,900 | -/- | - | - | 100% | - | - | - | hashealth |
| `guard_towerunit` | - | 1 | 0 | 0 | 0 | 400 | - | 0 | 50 | 0 | 300,700 | -/- | - | - | 100% | - | - | - | hashealth |
| `desert archer` | Desert Archers | 20 | 500 | 50 | 30 | 80 | - | 15 | 5 | 200,150 | - | -/- | - | - | 100% | 300 | - | - | archer |
| `desert cavalry` | Desert Cavalry | 15 | 1000 | 100 | 120 | 0 | - | 20 | 0 | 30 | - | -/- | - | - | 100% | 500 | - | - | mounted |
| `varangian` | Varangians | 25 | 800 | 100 | 100 | 0 | 20 | 40 | 0 | 20 | - | 30/60 | - | - | 200% | 700 | - | - | - |
| `pronoi` | Pronoias | 15 | 800 | 70 | 150 | 0 | - | 20 | 0 | 40 | - | -/- | - | - | 200% | 800 | - | - | mounted |
| `steppe cavalry` | Steppe Cavalry | 20 | 800 | 100 | 120 | 80 | - | 20 | 10 | 200,120 | - | 70/120 | - | - | 200% | 900 | - | - | mounted, archer |
| `ghulam cavalry` | Ghulam Cavalry | 10 | 1200 | 200 | 180 | 0 | 20 | 30 | 5 | 20 | - | 70/120 | - | - | 200% | 900 | - | - | mounted |
| `desert spearman` | Desert Spearmen | 30 | 300 | 50 | 45 | 0 | - | 20 | 0 | 20 | - | 30/60 | - | - | 100% | 200 | - | - | spear |
| `slav bowman` | Slavonic Bowmen | 30 | 80 | 20 | 30 | 50 | - | 15 | 5 | 200,200 | 250,700 | 30/60 | -2 | - | 100% | 100 | - | - | archer |
| `slav axeman` | Slavonic Axemen | 30 | 100 | 20 | 50 | 0 | - | 30 | 0 | 30 | - | 30/60 | -2 | - | 100% | 100 | - | - | - |
| `roman infantry` | Roman Infantry | 40 | 600 | 70 | 60 | 0 | 20 | 15 | 0 | 20 | - | 30/60 | - | - | 200% | 400 | - | - | - |
| `heavy crossbow` | Heavy Crossbowmen | 20 | 800 | 50 | 35 | 150 | 20 | 20 | 10 | 400,100 | 200,700 | 30/60 | - | - | 200% | 1000 | - | - | archer |
| `jinetes` | Jinetes | 15 | 700 | 70 | 140 | 0 | - | 20 | 0 | 20 | - | 70/120 | - | - | 200% | 700 | - | - | mounted |
| `heavy archer` | Heavy Archers | 20 | 700 | 50 | 30 | 80 | 5 | 15 | 5 | 400,300 | 250,700 | 30/60 | - | - | 150% | 500 | - | - | archer |
| `heavy swordsman` | Heavy Swordsmen | 30 | 400 | 50 | 65 | 0 | 5 | 15 | 0 | 20 | - | 30/60 | - | - | 150% | 500 | - | - | - |
| `spahia` | Spahis | 20 | 1200 | 200 | 160 | 0 | 20 | 30 | 5 | 20 | - | 70/120 | - | - | 200% | 600 | - | - | mounted |
| `akyndjia` | Akyndji | 30 | 300 | 50 | 30 | 0 | - | 20 | 0 | 20 | - | 30/60 | - | - | 100% | 200 | - | - | spear |
| `bowman` | Bowmen | 20 | 80 | 20 | 30 | 40 | - | 15 | 5 | 200,200 | 250,700 | 30/60 | -2 | - | 100% | 100 | - | - | archer |
| `axeman` | Axemen | 20 | 100 | 20 | 50 | 0 | - | 30 | 0 | 30 | - | 30/60 | -2 | - | 100% | 100 | - | - | - |
| `crusader cavalry` | Crusader Cavalry | 15 | 2000 | 150 | 240 | 0 | 50 | 30 | 0 | 60 | - | 70/120 | +3 | - | 200% | 1000 | - | - | mounted |
| `crusader infantry` | Crusader Infantry | 20 | 1000 | 50 | 120 | 0 | 10 | 15 | 0 | 80 | - | 30/60 | +3 | - | 200% | 800 | - | - | - |
| `crusader crossbow` | Crusader Crossbowmen | 20 | 800 | 50 | 35 | 150 | 20 | 20 | 10 | 500,400 | 200,700 | 30/60 | - | - | 200% | 1000 | - | - | archer |
| `mameluk` | Mameluks | 20 | 500 | 50 | 120 | 0 | - | 15 | 0 | 60 | - | 70/120 | - | - | 100% | 800 | - | - | mounted |

`.unit flags` come from the `.unit` files (`mounted = 1` and so on). `Units.txt` speeds are battle walk/run values. `.unit` `walk_speed` is a separate per-sprite value: 30-40 for infantry and siege engines, 80 for Feudal Knights, Crusader Cavalry and Camel Riders, 100 for other cavalry, 120 for Steppe and Mongol riders, and 200 for the strategic army (`army.unit`). `mameluk.unit` has 40 despite `mounted = 1`. Ranged `.unit` files give `minrange = 300`, `maxrange = 800` for bows and crossbows, and `128`/`1024` for the trebuchet. `castle guard` has `n` in `ATTRN`; `ladderman` engineering level is `0`. Ballista, catapult, trebuchet and battering ram have `nomorale = 1` and `hashealth = 1`; Laddermen have `nomorale = 1` only.

Units with a `.unit` file but no `Units.txt` row: `turkic archer`, `turkic swordsman` (names "Turkic Archers", "Turkic Swordsmen" in `Texts/help/ui_help;01unitdescr.ini`), the four peasant variants `militia_club`, `militia_club&shield`, `militia_sword`, `militia_sword&shield` (unused `choice_1..4` of `army_units [unit_1]`), `test_unit`, `wagon`, `prisoner`, `squad`, `army`.

### 6.2 Recruitment requirements and costs

Three files give requirements. `Defs/economy/units.in2` uses the live building ids and includes Training Grounds. `Units.txt` `REQUIRE` is the design sheet. `army_units.in2` uses an older category scheme (`barracks`, `archery`, `stable`, `workshop`, `siege workshop`, `inn`) and older costs.

| id | name | Defs/economy/units.in2 req (building/good) | Units.txt REQUIRE column | army_units.in2 slot (cost, add, req) | TrainUnits.txt culture lists |
|---|---|---|---|---|---|
| `militia` | Peasants |  |  | unit_1: 50 gold, 20 food, add=50, req=- | province culture 'berber'; province culture 'caucasian'; province culture 'hi arab'; province culture 'hi baltic'; province culture 'hi brit'; province culture 'hi byz'; province culture 'hi ce'; province culture 'hi french'; province culture 'hi german'; province culture 'hi italy'; province culture 'hi nord'; province culture 'hi russ'; province culture 'hi scot'; province culture 'hi south slav'; province culture 'hi spain'; province culture 'hi turk'; province culture 'irish'; province culture 'lo baltic'; province culture 'lo ce'; province culture 'lo turk'; province culture 'low arab'; province culture 'low brit'; province culture 'low byz'; province culture 'low french'; province culture 'low german'; province culture 'low italy'; province culture 'low nord'; province culture 'low russ'; province culture 'low scot'; province culture 'low south slav'; province culture 'low spain'; province culture 'mid arab'; province culture 'mid byz'; province culture 'mid nord'; province culture 'mid russ'; province culture 'poor steppe'; province culture 'swiss'; province culture 'welsh' |
| `swordsman` | Swordsmen | training grounds, swordsmith | swordsmith | unit_2: 200 gold, 50 food, add=30, req=barracks | kingdom culture 'Crusader'; kingdom culture 'Lithuania'; province culture 'caucasian'; province culture 'hi baltic'; province culture 'hi brit'; province culture 'hi french'; province culture 'hi german'; province culture 'hi italy'; province culture 'hi russ'; province culture 'hi scot'; province culture 'hi south slav'; province culture 'hi spain'; province culture 'hi turk'; province culture 'irish'; province culture 'lo baltic'; province culture 'lo ce'; province culture 'low brit'; province culture 'low byz'; province culture 'low french'; province culture 'low german'; province culture 'low italy'; province culture 'low spain'; province culture 'mid byz'; province culture 'mid nord'; province culture 'mid russ'; province culture 'swiss'; province culture 'welsh' |
| `man at arms` | Men-At-Arms | training grounds, chain mail, armory, swordsmith | chain mail, swordsmith | unit_3: 200 gold, 50 food, add=30, req=barracks | kingdom culture 'Czech'; kingdom culture 'English'; kingdom culture 'French'; kingdom culture 'Magyar'; kingdom culture 'Pope'; province culture 'hi ce'; province culture 'hi french'; province culture 'hi german'; province culture 'hi italy'; province culture 'hi nord'; province culture 'hi russ'; province culture 'low french'; province culture 'swiss' |
| `templar` | Templars | training grounds, church, chain mail, armory, swords master | church, chain mail, swords master | unit_4: 300 gold, 50 food, add=20, req=barracks | kingdom culture 'Crusader' |
| `highlander` | Highlanders | training grounds, swordsmith | swordsmith | unit_5: 100 gold, 50 food, add=30, req=barracks | kingdom culture 'Scottish'; province culture 'hi scot'; province culture 'low scot' |
| `norman` | Normans | training grounds, chain mail, swordsmith | chain mail, swordsmith | unit_6: 300 gold, 50 food, add=30, req=barracks | - |
| `teutonic champion` | Teutonic Knights | training grounds, church, plate armor, swords master | church, plate armor, swords master | unit_7: 400 gold, 50 food, add=20, req=barracks | kingdom culture 'Pope'; kingdom culture 'TO' |
| `viking` | Vikings | training grounds, axes master | axes master | unit_37: 100 gold, 20 food, add=30, req=barracks | kingdom culture 'Norse'; province culture 'hi nord'; province culture 'low nord'; province culture 'mid nord' |
| `saracen` | Saracens | training grounds, swordsmith, armory | swordsmith | unit_8: 200 gold, 50 food, add=30, req=barracks | kingdom culture 'Hi Arabian'; kingdom culture 'Low Arabian'; province culture 'hi arab'; province culture 'mid arab' |
| `spearman` | Spearmen | training grounds, spear master | spear master | unit_9: 200 gold, 50 food, add=30, req=barracks | kingdom culture 'Crusader'; province culture 'caucasian'; province culture 'hi baltic'; province culture 'hi brit'; province culture 'hi byz'; province culture 'hi ce'; province culture 'hi french'; province culture 'hi german'; province culture 'hi italy'; province culture 'hi nord'; province culture 'hi russ'; province culture 'hi scot'; province culture 'hi south slav'; province culture 'hi spain'; province culture 'irish'; province culture 'lo baltic'; province culture 'lo ce'; province culture 'low brit'; province culture 'low byz'; province culture 'low german'; province culture 'low italy'; province culture 'low russ'; province culture 'low south slav'; province culture 'low spain'; province culture 'mid byz'; province culture 'mid russ'; province culture 'swiss'; province culture 'welsh' |
| `halberdier` | Halberdiers | training grounds, halberd master | halberd master, plate armor | unit_10: 300 gold, 50 food, add=30, req=barracks | kingdom culture 'Crusader'; kingdom culture 'Pope'; kingdom culture 'Swiss'; province culture 'swiss' |
| `archer` | Archers | training grounds, fletcher | fletcher | unit_11: 400 gold, 50 food, add=20, req=archery | province culture 'caucasian'; province culture 'hi baltic'; province culture 'hi brit'; province culture 'hi byz'; province culture 'hi ce'; province culture 'hi french'; province culture 'hi german'; province culture 'hi nord'; province culture 'hi russ'; province culture 'hi scot'; province culture 'hi south slav'; province culture 'hi spain'; province culture 'hi turk'; province culture 'lo baltic'; province culture 'lo ce'; province culture 'low french'; province culture 'low german'; province culture 'low italy'; province culture 'low spain'; province culture 'mid byz'; province culture 'mid nord'; province culture 'mid russ'; province culture 'poor steppe'; province culture 'swiss' |
| `crossbowman` | Crossbowmen | training grounds, fletcher, armory | fletcher, armory | unit_12: 500 gold, 50 food, add=20, req=archery | kingdom culture 'Hi Spanish'; kingdom culture 'Italian'; kingdom culture 'Lo Italian'; kingdom culture 'Lo Spanish'; kingdom culture 'TO'; province culture 'hi french'; province culture 'hi italy'; province culture 'swiss' |
| `longbowman` | Longbowmen | training grounds, fletcher | fletcher | unit_13: 600 gold, 50 food, add=20, req=archery | kingdom culture 'Wales'; province culture 'welsh' |
| `janissary` | Janissaries | training grounds, fletcher, swordsmith | fletcher, swordsmith | unit_14: 100 gold, 50 food, add=30, req=barracks | kingdom culture 'Hi Turkish'; province culture 'hi turk' |
| `cavalry` | Light Cavalry | training grounds, stable, horses, swordsmith | stable, horses, swordsmith | unit_15: 800 gold, 100 food, add=15, req=stable | kingdom culture 'Czech'; kingdom culture 'Lithuania'; kingdom culture 'Lo Spanish'; province culture 'caucasian'; province culture 'hi baltic'; province culture 'hi brit'; province culture 'hi byz'; province culture 'hi ce'; province culture 'hi french'; province culture 'hi german'; province culture 'hi italy'; province culture 'hi nord'; province culture 'hi russ'; province culture 'hi scot'; province culture 'hi south slav'; province culture 'hi turk'; province culture 'low french'; province culture 'low italy'; province culture 'low spain'; province culture 'mid byz'; province culture 'mid nord'; province culture 'mid russ'; province culture 'welsh' |
| `hobilar` | Hobilars | training grounds, stable, horses, spear master, armory | stable, horses, spear master | unit_16: 300 gold, 70 food, add=15, req=stable | kingdom culture 'Ireland'; province culture 'irish' |
| `mongol` | Mongolian Cavalry | (not listed) | stable, horses, fletcher, swordsmith | - | kingdom culture 'Mongols' |
| `horse archer` | Horse Archers | training grounds, stable, fletcher, horses | stable, fletcher, horses | unit_18: 500 gold, 100 food, add=15, req=stable;archery | kingdom culture 'Caucas'; kingdom culture 'Magyar'; province culture 'hi russ'; province culture 'hi turk' |
| `cataphract` | Cataphracts | training grounds, stable, scale armor, armory, swords master, horses | stable, scale armor, swords master, horses, spear master | unit_19: 1200 gold, 200 food, add=10, req=stable | kingdom culture 'Hi Byzantine' |
| `feudal knight` | Feudal Knights | training grounds, plate armor, armory, swords master, horses | plate armor, swords master, horses, stable | unit_20: 1500 gold, 150 food, add=10, req=stable | kingdom culture 'French'; kingdom culture 'German'; kingdom culture 'Hi Spanish'; kingdom culture 'Italian'; kingdom culture 'Lo Italian'; kingdom culture 'Pope'; kingdom culture 'TO' |
| `boyar` | Boyars | training grounds, stable, chain mail, armory, spear master, horses | stable, scale armor, armory, spear master, horses | unit_21: 900 gold, 100 food, add=15, req=stable | kingdom culture 'Russian' |
| `camel rider` | Camel Riders | training grounds, swordsmith, armory | swordsmith, armory, stable | unit_22: 500 gold, 70 food, add=30, req=stable | kingdom culture 'Berberic'; province culture 'berber' |
| `ladderman` | Laddermen | (not listed) | siege workshop | unit_29: 60 gold, 50 food, add=8, req=siege workshop | - |
| `castle guard` | Town Guards | town watch |  | unit_30: -, add=20, req=-, hidden | - |
| `knight guard` | - | (not listed) |  | unit_31: -, add=10, req=-, hidden | - |
| `knight` | Knight | (not listed) |  | unit_32: -, add=10, req=inn | - |
| `ballista` | Ballistas | (not listed) | siege workshop | unit_23: 300 gold, add=1, req=workshop | - |
| `catapult` | Catapult | (not listed) | siege workshop | unit_24: 300 gold, add=1, req=siege workshop, hidden | - |
| `trebuchet` | Trebuchet | (not listed) | siege workshop | unit_25: 2000 gold, add=1, req=siege workshop | - |
| `catapult tower` | - | (not listed) |  | - | - |
| `battering ram` | Battering Ram | (not listed) | siege workshop | unit_27: 300 gold, add=1, req=siege workshop | - |
| `ballista tower` | - | (not listed) |  | - | - |
| `guard_towerunit` | - | (not listed) |  | unit_38: -, add=1, req=-, hidden | - |
| `desert archer` | Desert Archers | training grounds, fletcher | fletcher | - | kingdom culture 'Berberic'; kingdom culture 'Hi Arabian'; kingdom culture 'Low Arabian'; province culture 'hi arab'; province culture 'mid arab' |
| `desert cavalry` | Desert Cavalry | training grounds, stable, horses, spear master, armory | stable, horses, spear master, armory | - | kingdom culture 'Hi Arabian'; kingdom culture 'Low Arabian'; province culture 'hi arab' |
| `varangian` | Varangians | training grounds, town watch, chain mail, armory, axes master | town watch, chain mail, axes master | - | - |
| `pronoi` | Pronoias | training grounds, stable, horses, scale armor, armory, swordsmith | stable, horses, scale armor, spear master | - | kingdom culture 'Balkans'; kingdom culture 'Caucas'; kingdom culture 'Hi Byzantine'; kingdom culture 'Lo Byzantine'; province culture 'hi byz' |
| `steppe cavalry` | Steppe Cavalry | training grounds, stable, horses, fletcher, swordsmith | stable, horses, fletcher, swordsmith, chain mail | unit_17: 400 gold, 100 food, add=20, req=stable | kingdom culture 'Mongols'; kingdom culture 'Steppe' |
| `ghulam cavalry` | Ghulam Cavalry | (not listed) | stable, scale armor, halberd master, horses | - | kingdom culture 'Hi Turkish' |
| `desert spearman` | Desert Spearmen | (not listed) | spear master | - | kingdom culture 'Berberic'; kingdom culture 'Hi Arabian'; kingdom culture 'Low Arabian'; province culture 'hi arab'; province culture 'mid arab' |
| `slav bowman` | Slavonic Bowmen | (not listed) | fletcher | - | kingdom culture 'Poland'; province culture 'hi south slav'; province culture 'lo ce'; province culture 'low russ'; province culture 'low south slav'; province culture 'mid russ'; province culture 'poor steppe' |
| `slav axeman` | Slavonic Axemen | (not listed) | axes master | - | kingdom culture 'Poland'; province culture 'hi ce'; province culture 'hi south slav'; province culture 'lo ce'; province culture 'low russ'; province culture 'low south slav'; province culture 'mid russ'; province culture 'poor steppe' |
| `roman infantry` | Roman Infantry | (not listed) | chain mail, swordsmith | - | kingdom culture 'Hi Byzantine'; kingdom culture 'Lo Byzantine'; province culture 'hi byz' |
| `heavy crossbow` | Heavy Crossbowmen | (not listed) | fletcher, plate armor | - | kingdom culture 'Crusader'; kingdom culture 'Italian'; kingdom culture 'Pope' |
| `jinetes` | Jinetes | (not listed) | stable, horses, spear master, armory | - | kingdom culture 'Hi Spanish'; kingdom culture 'Lo Spanish'; province culture 'hi spain' |
| `heavy archer` | Heavy Archers | (not listed) | fletcher, chain mail | - | kingdom culture 'German'; province culture 'hi italy' |
| `heavy swordsman` | Heavy Swordsmen | (not listed) | chain mail, swordsmith | - | kingdom culture 'German'; province culture 'hi french' |
| `spahia` | Spahis | training grounds, horses, spear master, armory, chain mail | stable, chain mail, spear master, horses | - | kingdom culture 'Hi Turkish'; kingdom culture 'Lo Turkish'; province culture 'hi turk'; province culture 'lo turk' |
| `akyndjia` | Akyndji | (not listed) | spear master | - | kingdom culture 'Hi Turkish'; kingdom culture 'Lo Turkish'; province culture 'hi turk'; province culture 'lo turk' |
| `bowman` | Bowmen | (not listed) | fletcher | - | province culture 'berber'; province culture 'hi spain'; province culture 'irish'; province culture 'lo turk'; province culture 'low arab'; province culture 'low brit'; province culture 'low byz'; province culture 'low nord'; province culture 'low scot' |
| `axeman` | Axemen | (not listed) | axes master | - | kingdom culture 'Berberic'; kingdom culture 'Norse'; province culture 'berber'; province culture 'hi baltic'; province culture 'lo baltic'; province culture 'lo turk'; province culture 'low arab'; province culture 'low nord'; province culture 'low scot' |
| `crusader cavalry` | Crusader Cavalry | (not listed) | plate armor, swords master, horses, stable | - | - |
| `crusader infantry` | Crusader Infantry | (not listed) | church, chain mail, swords master | - | kingdom culture 'Crusader' |
| `crusader crossbow` | Crusader Crossbowmen | (not listed) | fletcher, chain mail | - | - |
| `mameluk` | Mameluks | (not listed) | stable, chain mail, horses, swords master | - | kingdom culture 'Hi Arabian' |
| `mangonel` | - | (not listed) | (no row) | unit_26: 300 gold, add=1, req=siege workshop | - |
| `siege tower` | - | (not listed) | (no row) | unit_28: 300 gold, add=1, req=siege workshop | - |
| `arab_archer` | - | (not listed) | (no row) | unit_39: 200 gold, 50 food, add=30, req=archery | - |
| `arab_spearman` | - | (not listed) | (no row) | unit_40: 200 gold, 50 food, add=30, req=barracks | - |
| `arab_horseman` | - | (not listed) | (no row) | unit_41: 300 gold, 200 food, add=30, req=stable | - |
| `arab_ghazavid` | - | (not listed) | (no row) | unit_42: 300 gold, 200 food, add=30, req=stable | - |
| `militia_club&shield` | - | (not listed) | (no row) | - | - |
| `militia_club` | - | (not listed) | (no row) | - | - |
| `militia_sword&shield` | - | (not listed) | (no row) | - | - |
| `militia_sword` | - | (not listed) | (no row) | - | - |
| `turkic archer` | Turkic Archers | (not listed) | (no row) | - | - |
| `turkic swordsman` | Turkic Swordsmen | (not listed) | (no row) | - | - |
| `cuman rider` | - | training grounds, stable, horses, fletcher, swordsmith, armory, chain mail | (no row) | - | - |
| `jihad warrior` | - | training grounds, swordsmith | (no row) | - | - |

- **Peasants** (`militia`) have no requirement in `economy/units.in2`. Every other unit there needs `training grounds`.
- Mounted units list the good `horses` (Light Cavalry, Hobilar, Feudal Knight, Boyar, Cataphract, Steppe/Horse Archer, Spahi, Desert Cavalry, Pronoia, Cuman rider). Feudal Knight needs horses but not a stable in `economy/units.in2`; `Units.txt` adds `stable`.
- Religion: `Units.txt` `SPECIAL` marks Templar and Teutonic Knight `require_catholic` and Saracen `require_muslim`. `Texts/objects/unit specials.txt` has strings "Requires the Catholic/Orthodox/Muslim religion" and "Requires the Trade Good Horses". Feudal Knight is `autocharge`.
- **Costs disagree between files.** `army_units.in2` gives Swordsman 200g 50f, Teutonic 400g, Feudal Knight 1500g 150f, Trebuchet 2000g. `Units.txt` gives 300/50, 1000/50, 2000/150, 5000. The guides (Castellon, Igromania) match `Units.txt`, so `army_units.in2` costs look like an older balance pass. The demo binary could not be checked.
- `army_units.in2` `add` is the number of men per recruited squad. It equals `Units.txt` `SQUAD SIZE` for most units; exceptions: Peasants 50 vs 40, Camel Rider 30 vs 20.
- `army_units.in2` also defines slots with no `.unit` file: `mangonel`, `siege tower`, `arab_archer`, `arab_spearman`, `arab_horseman`, `arab_ghazavid`, `nobletent`, `reserved*`. `economy/units.in2` lists `cuman rider` and `jihad warrior`, which have no stats anywhere.

### 6.3 Who can recruit what (`Maps/Europe/map/TrainUnits.txt`)

Each kingdom has a **kingdom culture** (special units recruitable everywhere it rules) and each province a **province culture** (local units), plus per-province extra units. The kingdom and province rows also list the owner in periods 800/1000/1200.

Kingdom cultures:

| kingdom culture | special units |
|---|---|
| Wales | longbowman |
| Scottish | highlander |
| French | man at arms, feudal knight |
| Lo Italian | feudal knight, crossbowman |
| Italian | feudal knight, crossbowman, heavy crossbow |
| German | heavy swordsman, heavy archer, feudal knight |
| Lo Byzantine | pronoi, roman infantry |
| Hi Byzantine | pronoi, roman infantry, cataphract |
| Low Arabian | desert archer, desert spearman, saracen, desert cavalry |
| Hi Arabian | desert archer, desert spearman, saracen, desert cavalry, mameluk |
| Balkans | pronoi |
| Swiss | halberdier |
| Russian | boyar |
| Norse | axeman, viking |
| Ireland | hobilar |
| English | man at arms |
| Steppe | steppe cavalry |
| Caucas | horse archer, pronoi |
| Mongols | steppe cavalry, mongol |
| Lithuania | swordsman, cavalry |
| Poland | slav axeman, slav bowman |
| Czech | cavalry, man at arms |
| Magyar | man at arms, horse archer |
| Berberic | axeman, desert archer, desert spearman, camel rider |
| Pope | feudal knight, halberdier, heavy crossbow, teutonic champion, man at arms |
| Lo Spanish | cavalry, crossbowman, jinetes |
| Hi Spanish | jinetes, crossbowman, feudal knight |
| TO | feudal knight, crossbowman, teutonic champion |
| Hi Turkish | ghulam cavalry, spahia, akyndjia, janissary |
| Lo Turkish | akyndjia, spahia |
| Crusader | crusader infantry, spearman, swordsman, halberdier, templar, heavy crossbow |

Province cultures:

| province culture | units |
|---|---|
| low russ | militia, slav axeman, slav bowman, spearman |
| mid russ | militia, swordsman, archer, spearman, cavalry, slav axeman, slav bowman |
| hi russ | militia, swordsman, archer, spearman, cavalry, man at arms, horse archer |
| low nord | militia, axeman, bowman, viking |
| mid nord | militia, viking, archer, swordsman, cavalry |
| hi nord | militia, viking, archer, spearman, cavalry, man at arms |
| low scot | militia, highlander, bowman, axeman |
| hi scot | militia, highlander, archer, swordsman, spearman, cavalry |
| irish | militia, swordsman, bowman, spearman, hobilar |
| low brit | militia, swordsman, bowman, spearman |
| hi brit | militia, swordsman, archer, spearman, cavalry |
| welsh | militia, swordsman, longbowman, spearman, cavalry |
| low south slav | militia, slav axeman, slav bowman, spearman |
| hi south slav | militia, swordsman, archer, spearman, cavalry, slav bowman, slav axeman |
| poor steppe | militia, slav axeman, archer, slav bowman |
| caucasian | militia, swordsman, archer, spearman, cavalry |
| hi baltic | militia, axeman, swordsman, archer, cavalry, spearman |
| lo baltic | militia, axeman, swordsman, archer, spearman |
| lo ce | militia, slav axeman, slav bowman, archer, swordsman, spearman |
| hi ce | militia, archer, man at arms, slav axeman, spearman, cavalry |
| swiss | militia, swordsman, archer, spearman, halberdier, crossbowman, man at arms |
| low byz | militia, swordsman, bowman, spearman |
| mid byz | militia, swordsman, archer, spearman, cavalry |
| hi byz | militia, roman infantry, archer, spearman, cavalry, pronoi |
| low arab | militia, axeman, bowman |
| mid arab | militia, saracen, desert archer, desert spearman |
| hi arab | militia, saracen, desert archer, desert spearman, desert cavalry |
| berber | militia, axeman, bowman, camel rider |
| low italy | militia, swordsman, archer, spearman, cavalry, archer |
| hi italy | militia, man at arms, crossbowman, spearman, cavalry, swordsman, heavy archer |
| low french | militia, swordsman, archer, man at arms, cavalry |
| hi french | militia, man at arms, crossbowman, spearman, cavalry, swordsman, archer, heavy swordsman |
| low spain | militia, swordsman, archer, spearman, cavalry |
| hi spain | militia, swordsman, archer, spearman, bowman, jinetes |
| low german | militia, swordsman, archer, spearman |
| hi german | militia, swordsman, archer, spearman, man at arms, cavalry |
| hi turk | militia, swordsman, archer, akyndjia, spahia, horse archer, cavalry, janissary |
| lo turk | militia, axeman, bowman, akyndjia, spahia |

Examples of extras: the kingdoms Kiev and Ukraine add `varangian` and Trebizond adds `heavy archer`; the province of Bohemia adds `teutonic champion` and `feudal knight`, Alexandria adds `camel rider` and `mameluk`, Alsace adds `halberdier`, and Anjou adds `feudal knight`. The full list is in `units.json` → `train_units.provinces`.

**Multiplayer** (`mp_metagroups.ini`): 12 culture groups (French, British, Germanic, Byzantium, Balkan, Italian, Norse, Russian, Arabian, Spanish, Turkic, Central European). The demo uses only `[groups] Demo = militia, archer, swordsman, man at arms, halberdier, spearman, cavalry, feudal knight, slav bowman, slav axeman, MP_SIEGE` (`mp_metagroupsdemo.ini`), where `MP_SIEGE = ballista, catapult, trebuchet, battering ram, ladderman` (`bonuses.ini`).

### 6.4 Combat bonuses (`Defs/Units/Military/bonuses.ini`)

Groups:

| group | definition |
|---|---|
| InfMelee | MELEE * INFANTRY |
| Knights | knight, knight guard |
| Cavalry | MOUNTED - Knights |
| InfMeleeNoSpear | InfMelee - SPEAR |
| InfNoSpear | INFANTRY - SPEAR |
| HeavyArmor | feudal knight, teutonic champion, cataphract, knight, knight guard, castle guard |
| Bolt | crossbowman |
| RealArrow | ARROW - Bolt |
| MP_SIEGE | ballista, catapult, trebuchet, battering ram, ladderman |
| Ballista | ballista |
| Ram | battering ram |

Bonuses (`m` = melee, `r` = ranged):

| attacker group | target group | bonus | kind (m/r) |
|---|---|---|---|
| SPEAR | Cavalry | +100% | melee |
| InfMeleeNoSpear | spearman | +150% | melee |
| InfMeleeNoSpear | halberdier | +70% | melee |
| Bolt | HeavyArmor | +100% | ranged |
| RealArrow | HeavyArmor | -50% | ranged |
| MOUNTED | InfNoSpear | +150% | melee |
| Ballista | BUILDINGS | -100% | ranged |
| ARROW | Ram | -80% | ranged |

So spears get +100% melee against cavalry. Swords and axes get +150% against spearmen and +70% against halberdiers. Crossbow bolts get +100% against heavy armour, while ordinary arrows get −50% against it. Mounted units get +150% against non-spear infantry. Ballistas get −100% against buildings, and arrows −80% against rams.

### 6.5 Squad experience

| Key | Value | Source |
|---|---|---|
| Rookie / Regular / Elite / Veteran thresholds | 5,000 / 15,000 / 30,000 / 50,000 | `econst` `ExperienceRookie`, `ExperienceRegular`, `ExperienceElite`, `ExperienceVeteran` (in this order in the file) |
| XP for a battle / siege / assault | 300 / 200 / 500 | `econst` `ExperienceBattle`, `ExperienceSiege`, `ExperienceAssault` |
| XP per kill / noble kill / prince kill / king kill | 1 / 300 / 500 / 1,000 | `econst` `ExperienceKill`, `ExperienceNobleKill`, `ExperiencePrinceKill`, `ExperienceKingKill` |

The data does not give the stat gain per experience level.

### 6.6 Siege engines and fortifications

| Engine | HP | CTK ranged | DMG | ATTRN | Range | Gold | Eng. level |
|---|---|---|---|---|---|---|---|
| Ballista | 300 | 800 | 40 | 100,80 | (300-800 in `.unit`) | 1200 | 1 |
| Catapult | 300 | 400 | 20 | 200,300 | 400,800 | 2000 | 2 |
| Trebuchet | 500 | 200 | 50 | 500,800 | 400,1000 | 5000 | 3 |
| Battering Ram | 1000 | 0 (DMG melee 200) | 200 | 0 | – | 1000 | 1 |
| Laddermen (8 men) | – | 0 | 0 | 0 | – | 800 | 0 |

Source: `Units.txt`. Tower units used by town defences: `catapult tower` CTK 800 DMG 70; `ballista tower` CTK 600 DMG 20 range 300,900; `guard_towerunit` CTK 400 DMG 50 range 300,700. Town fortifications give `siegedefencebonus` and `attritionbonus` (§3): Moat +20, Bulwark +20, Stone Wall +10, Stonemason +10, Cathedral +20, armourers and mastersmithies +5. Attrition: Catapults 2000, Ballista Towers 1000, Corner Towers 700, Gate Towers 500. `Defs/globals.in2` `[CStructDef]`: `max_health = 1000`, `fire_threshold = 100`, `fire_time = 1000`, `fire_damage_amount = 10`. Castle objects (`Defs/Structures/Castle/wcastle*.house`) have `max_health = 1000`, `door_health = 0`.

---

## 7. Morale

`Defs/Misc/morale.in2` `[levels]`: min 0, max 10, base 10, surrender 0, retreat 4. Bands: terrible 2, low 5, average 8, high `10d` (sic). `[distances]`: sight 1000, retreat_dist 600.

Morale events (`Defs/Misc/morale.csv`; the right column shows where the alternative `Defs/Misc/-morale.csv` differs). Columns are `event, scope, min, max, cap, time`; time is probably seconds.

| event | scope | min | max | cap | time (s?) | `-morale.csv` differs |
|---|---|---|---|---|---|---|
| loses | squad | 0 | -10 |  | 30 | - |
| leadership | battle |  |  |  |  | - |
| dread | battle |  |  |  |  | - |
| retreat_friend | range | -1 | -1 | -2 | 30 | min -1 max -1 cap -3 |
| retreat_enemy | range | 1 | 1 | 1 | 30 | min 1 max 1 cap 3 |
| flee_friend | battle | -2 | -2 | -2 | 180 | min -3 max -3 cap -3 |
| flee_enemy | battle | 1 | 1 | 1 | 180 | min 3 max 3 cap 3 |
| surrender_friend | range | 0 | -2 | -3 | 30 | min 0 max -2 cap -5 |
| surrender_enemy | range | 1 | 1 | 1 | 30 | min 0 max 2 cap 5 |
| knight_fight | battle | 0 | 3 | 3 | 30 | - |
| knight_death | battle | 0 | -3 | -3 | 180 | - |
| king_fight | battle | 0 | 5 | 5 | 30 | min 0 max 7 cap 7 |
| king_death | battle | 0 | -7 | -7 | 300 | - |
| unit_type | squad | -2 | 2 |  |  | - |
| hunger | battle | -4 | -6 |  |  | - |
| outnumber | battle | -2 | 2 |  |  | - |
| battle_won | battle | 0 | 2 | 6 | 600 | - |
| castle_captured | battle | 0 | 3 | 3 | 600 | - |
| nightmarch | army | 0 | -3 | -3 | 300 | - |
| running | squad | -1 | -1 | -1 | 30 | - |
| in_sea | battle | -3 | -3 |  |  | - |
| enemy_teritory | battle | 0 | 0 |  |  | - |
| camping | army | 0 | 5 | 5 | 300 | - |
| knight | squad | 3 | 5 |  |  | - |
| religion | battle | 0 | 0 |  |  | - |
| advantages | battle | 0 | 0 |  |  | - |
| kingskill | battle | 0 | 0 |  |  | - |
| tactical | squad | 0 | 0 |  |  | - |

Other morale sources:

| Source | Value | File and key |
|---|---|---|
| Unit base morale (`MRL`) | −2 (levies) to +5 | `Units.txt` |
| Religion | Muslim +3, Dependent Orthodox −3 | `modifiers` |
| Leadership skill | +1/2/3 | `skills` |
| Dread skill | −1/2/3 to the enemy | `skills` |
| Conqueror skill | +1/2/3 on enemy territory | `skills` |
| Fanatic skill | +1/3/6 against other religions | `skills` |
| Admiral skill | +2/3/4 at sea | `skills` |
| Glorious Conquest advantage | +3 | `advantages.in2` |
| Hunger and dread misery | 3 and 1 | `econst` `HungerMisery`, `DreadMisery` |

---

## 8. Knights, skills, education, King and family

### 8.1 Professions and orders (`Defs/Knights/menu.in2`)

Internal ids and names (`Texts` table `titles`): `marshal` Marshal, `trader` Merchant, `cleric` Cleric, `farmer` Landlord, `builder` Builder, `spy` Spy.

| Profession | Orders |
|---|---|
| Marshal | preach_crusade, goto, imprison, exile, back_to_court |
| Landlord, Builder | assign_governor, take_governor, educate, imprison, exile, back_to_court |
| Merchant | the governor orders + trade, stop_trade |
| Cleric | the governor orders + convert, adopt |
| Patriarch | assign/take governor, convert, adopt, exile, back_to_court |
| Pope | excomunicate, get_out_of_my_court |
| Spy | infiltrate_spy, defiltrate_spy, educate, imprison, exile, back_to_court |
| Prisoner (held by you) | torture, declare war, ask ransom, free, execute |
| Prisoner (held by them) | abandon, offer ransom |

The court-size limit (9 knights in the manual) is not in the data.

### 8.2 Hire, upkeep, education

Hire costs 1000 gold for every profession (§1.4). Upkeep is the 10…2000 ladder (§1.4). Education costs 1000 books per level, 5 levels, for spy, trader, farmer, builder and cleric (`Defs/Knights/educatecosts.in2` `[costs]`). Marshals have no education row.

### 8.3 Marshal skills and experience (`skills`)

23 skills, 3 levels each. Names are in `Texts/knights/skills.tsv`; the tooltip templates in `Texts/knights/skillsdescr.ini` show `<P1>`..`<P7>` from these `params`.

| id | in-game name | params (L1, L2, L3, ...) | designer comment in skills.in2 |
|---|---|---|---|
| `leadership_m` | Leadership | 1, 2, 3 | Friendy morale up |
| `dread_m` | Dread | -1, -2, -3 | Enemy morale down in battle |
| `swordsman_m` | Sword Mastery | 50, 100, 200 | Sword units learn faster / XP bonus to swordsmen |
| `archer_m` | Archery Mastery | 50, 100, 200, 20, 30, 50 | Archers learn faster / Experience penalty when refilling decreased / More arrows / At 3rd level, archers do not harm friendly units / XP bonus to archers,     # of arrows bonus in % |
| `spearman_m` | Spear Mastery | 50, 100, 200 | Spear units learn faster / Experience penalty when refilling decreased / XP bonus to spearman |
| `cavalry_m` | Cavalry Mastery | 50, 100, 200 | Cavalry learns faster / Experience penalty when refilling decreased / XP bonus to cavalry |
| `learning_m` | Learning | 20, 50, 100 | Faster gaining experience for the knight / XP bonus in %, |
| `ballistics_m` | Ballistics | 25, 50, 100 | Siege machines damege up / Fire particles / Fire Arrows |
| `strategist_m` | Strategist | 10, 20, 50 | Marching 10,20,50% faster in WV |
| `healer_m` | Healer | 20, 40, 70 | Percent of the units lost during battle are recovered if victorious |
| `conqueror_m` | Conqueror | 1, 2, 3 | Morale bonus on enemy territory |
| `admiral_m` | Admiral | 25, 50, 100, 2, 3, 4 | Morale bonus when in sea / Speed up in sea (params taken from strategist skill) / Sea Battles bonus damage,    morale bonus in sea |
| `enforcer_m` | Enforcer | 20, 50, 100, 300, 700, 1000, 2000 | More gold plindered / Plunder Speed,         Plunder gold per skill level (0-3) |
| `tactics_m` | Tactics | 50, 100, 200 | Can fortify / Attack / defence bonuses for camp assault, forified camp assault, landing and river cross battles |
| `logistics_m` | Logistics | 10, 20, 50 | Siege speedup / slowdown / Eat less food |
| `siegecraft_m` | Siegecraft | 10, 20, 50 | Reduces siege attrition damage |
| `engineering_m` | Engineering | - | Can carry siege mashinery |
| `joustling_m` | Jousting | 10, 30, 50 | Attack Bonus for the Knight squad |
| `endurance_m` | Endurance | 10, 20, 30 | 10,20,30% more stamina for all squads |
| `stalker_m` | Night Stalker | 10, 30, 50 | Attack bonus during night |
| `ironfist_m` | Iron Fist | 10, 30, 50 | Attack bonus vs. rebels |
| `manuvers_m` | Manoeuvre | 5, 8, 12 | +5,8,12 pix/sec CV |
| `fanatic_m` | Fanatic | 1, 3, 6 | +1,3,6 morale when fight against differnet religion |

- Enforcer's last four params are "Plunder gold per skill level (0-3)": 300 gold at level 0, then 700/1000/2000.
- Manoeuvre: the comment says "+5,8,12 pix/sec CV", but the tooltip renders it as "squad movement increases by <P1>%".
- Engineering has no params. The tooltip gives the levels: L1 ballistas and rams, L2 catapults, L3 trebuchets.
- `[common] governor = 100,300,500` and `fame = 2,6,12` are not explained in the file.

Marshal level-up experience: `econst` `MXPBase = 500`, `MXPInc = 250` ("; marshal experience needed per level"). **Interpretation:** level n needs 500 + 250·(n−1) XP, i.e. 500, 750, 1000, …. Battle XP awards are in §6.5.

### 8.4 Governors (`econst`, per star level 0-5)

| Star | Landlord (`Farmer*`) | Builder (`Builder*`) | Merchant (`Trader*`) | Cleric (`Cleric*`, "adds books") |
|---|---|---|---|---|
| 0 | +1 base | +1 base | +1 base | +1 base, +1 books (`Cleric0Books`) |
| 1 | +1 base | +1 base | +1 base | +1 base |
| 2 | +1 base | +1 base; zone upgrades ×120% | +1 base | +1 base; +3 if a Library is built |
| 3 | +1 all farms; birth rate ×200% | +1 all villages; zone upgrades ×150% | +1 all villages | +1 all monasteries |
| 4 | +2 all farms; max population ×150% ("if MAX pop = 36 will be -> 48") | +1 base | +1 base | +1 base; happiness +20 |
| 5 | siege ×200% ("twice longer to take city") | +2 all villages ("additional bonus TBD") | +1 all zones; +3 for each trade good made in the town | +1 all monasteries; +10 if a University is built |

The bonuses add up across stars (comments: "0 +1 base, 1 +1 base, 2 +1 base ..."). The resource is food for Landlords, workers for Builders and gold for Merchants. For Clerics the file header says "adds books", while the guides give piety for `Base`; the key names do not settle it.

### 8.5 King talents (`Defs/Knights/kingskills.in2`)

The five talents are Economy, Diplomacy, Warfare, Espionage and Religion (`Texts/knights/king_info.ini` `ks_1..ks_5`). Each has `king = 1`. Only Economy has params: `10, 20, 30, 1, 3, 5, 10, 20, 30`, commented "KP improve price bonus (%), add. gold in towns, import upkeep bonus".

The other talents act through formulas elsewhere:

- `spies.ini` `king_skill * a3`: +5% per star for most actions.
- `MissionaryFailPerKingStar`, `MissionaryKillPerKingStar`: conversions.
- `ccConvPercPerKingSkill = 20`: Cathedral conversion.
- `ChangeRelNonPaganPercPerKingSkill = 30`: change of religion.
- `PaganJoinPercPerKingStar = 10`.

King personalities (Texts table `pers`): Militarist, Pacifist, Religious, Greedy, Expansionist, Timid, Arrogant, Grateful, Ungrateful, Ruthless, Honourable. The data has no numbers for them; the AI weights are in §12.4.

### 8.6 Royal family

The starting families are in `Maps/Europe/kings/<kingdom>;<period>.txt`, with roles `king`, `queen`, `prince_N`, `princess_N`, optional `age`, `icon`, and starting skills `s_1 = [level,]skill` and `s_k = level,skill`. In the Late (1200) files, 29 kings start with `s_k = 2,dread`. Several skill ids there (`craftsman`, `taxman`, `blacksmith`, `piety`, `farmer`) are not Marshal skills in `skills.in2`; they look like an older skill list. Demo kingdoms in the High period: Scotland (`scotland;1000.txt`) has King Duncan, Queen Helen and Prince Malcolm; Bohemia (`Bohemia;1000.txt`) has King Ottakar I, Queen Anna and Prince Ladislav. No starting skills are given for either.

Happiness effects of dynasty events are in §11. Kingdom Power losses (`econst`): `KPDKingKilled = 2`, `KPDNoHeirs = 3`. Marriage: `RelMarriage = 100` relation; `VoteMarriageVal = 5` in elections.

**Legacy perks** (`Defs/Misc/perks.in2`, no texts): beautiful/ugly (marry ±50%), brave/coward (morale ±50), dreadful, learned, fat, builder (build time −20%), greedy/generous (taxes ±10%, happiness ∓20), meek/stoneface, devil/angel (reputation ±20%), fox (spies +20%), charming (loyalty +20%).

---

## 9. Espionage (`Defs/Knights/spies.ini`)

Each action is unlocked by the profession your spy was hired into (`menu.in2` `[spy_<profession>]`). Display names are from `Texts/help/ui_help;03RoyalCourt.ini` and `ui_help;19WORKFILE.ini`. The formulas are the file's own comments; `stars` is the spy's level, `all_stars` the sum over your spies in that court, and `king_skill` your King's Espionage talent.

| Action (UI name) | Spy hired as | Success % (formula and constants) | Caught % = c1 − stars × c2 |
|---|---|---|---|
| `sign_peace` (Peace Persuasion) | Marshal | num_marshals×20 + all_stars×5 + king_skill×5. Random event: if relation > 500 and no fight for > 10 min, 10% chance every 3 min | 30 − 5·stars |
| `army_revolt` (Instigate Army Revolt) | Marshal | num_marshals×20 + all_stars×5 + king_skill×5 | 30 − 5·stars |
| `defect` (Desert) | any | – | 30 − 5·stars |
| `hand_town_keys` (Hand over Town) | governor (Cleric, Merchant, Landlord, Builder) | 10 + all_stars×5 + king_skill×5 + (happiness < 0 ? 10) + (at peace with us ? 5) + (nostalgia ? 10) + (relationship < 500 ? −10) + (different religion ? −10) | 30 − 5·stars |
| `raise_independance` (Claim Independency) | governor | 10 + all_stars×5 + king_skill×5 + (happiness < −5 ? 20) + (4 − town_level)×5 | 30 − 5·stars |
| `kill_prince` (Assassinate Royal Family) | Spy | num_spies×10 + all_stars×5 + king_skill×5 | 40 − 5·stars |
| `kill_king` (Assassinate King) | Spy | num_spies×10 + all_stars×5 + spy_king_skill×5 − victim_king_skill×5 | 50 − 5·stars |
| `nasty_gossips` (Nasty Gossips) | Spy | num_spies×20 + all_stars×5 + king_skill×5; relation += −500 (`p1`) | 30 − 5·stars |
| `spread_heresy` (Spread Heresy) | Cleric | num_spies×20 + all_stars×5 + king_skill×5 | 30 − 5·stars |
| `spread_religion` (Spread religion) | Cleric | num_spies×20 + all_stars×5 + king_skill×5 | 30 − 5·stars |
| `propagade_culture` (Propagate Culture) | Cleric | num_spies×20 + all_stars×5 + king_skill×5; "add −5 to nostalgy and take 100 books per realm" (`p1`, `p2`) | 30 − 5·stars |
| `steal_treasury` (Steal Gold) | Merchant | num_spies×10 + all_stars×5 + king_skill×5 | 30 − 5·stars |
| `trade_scandal` (Sabotage Trade Route) | Merchant | num_spies×20 + all_stars×5 + king_skill×5 | 30 − 5·stars |
| `arrange_anexion` (Arrange Annexation) | Merchant | num_spies×20 + all_stars×5 + king_skill×5 + MAP(relation, −1000..1000 → 0..40); cost mapped between 2 and 10 "realms ratio" (`p1`, `p2`) | 40 − 5·stars |
| `invade` (Invade Kingdom) | rebel Marshal | – (AI: always, on "the most hateful target") | – |
| `excomunicate` (Excommunicate) | Pope | num_spies×30 + all_stars×5 + king_skill×5 | 30 − 5·stars |
| `preach_crusade` (Call for a crusade) | Pope | num_spies×30 + all_stars×5 + king_skill×5 | 30 − 5·stars |
| `divert_crusade` (Divert Crusade) | Crusader | 20 + all_stars×5 + king_skill×5 | 30 − 5·stars |
| `declare_war` (Declare war) | puppet King | (spy_stars − king_stars) × 5 | – |
| `hand_crown` (Hand over Crown) | puppet King | (spy_stars − king_stars) × 3 | – |

AI use: every action is checked every 60,000 ms (`check_interval`) with `basic_chance` 5%. The exceptions are `nasty_gossips`, `arrange_anexion` and `invade`, at 100%. AI weights (`ai1..ai4`) add +50% at war and map relationship −1000..1000 to +50…−50%. `kill_prince`/`kill_king` add +80% when a claim or marriage claim can be made, and `sign_peace` maps peace benefit 0…10000 to the basic…100% range.

- Infiltration: the "chance that this knight will be your Spy" when the target hires is not in the data.
- The Secret Order advantage adds +10 to success (`advantages.in2` `[secret order] params = 10`, "Espionage chances to success += %").
- Married princesses and queens give espionage bonuses in the manual; the data has no constant for them.

**Legacy spy design** (`Defs/Spies/*.in2`): 24 actions with `cost = 1000`, a `prob = min,max` range and spy skills (`spy_thief`, `spy_assassin`, `spy_diplomat`, `spy_persuader`, `spy_protector`). Examples: kill_king `prob = 2,20`, steal_gold `prob = 10,60`, `interval = 30,30`, `amount = 50,100`, counterspy `prob = 10,50`. `Defs/Spies/general.in2` has `hire_gold = 2000`. None of these ids appear in `menu.in2` or `Texts/`.

---

## 10. Religion, Pope, Patriarch, Jihad

### 10.1 Religion modifiers (`modifiers`, params = gold %, books %, piety %, morale)

| state | in-game name | gold % | books % | piety % | morale |
|---|---|---|---|---|---|
| orthodox_dependent | Dependent Orthodox | 20 | 0 | 30 | -3 |
| orthodox_independent | Indipendent Orthodox | 0 | 30 | 0 | 0 |
| catholic | Catholic | 30 | 0 | 0 | 0 |
| catholic_excommunicated | Excommunicated Catholic | 0 | 0 | 0 | 0 |
| muslim | Muslim | 0 | 0 | 0 | 3 |
| pagan | Pagan | -30 | 0 | 0 | 0 |

Religion ids in map files: 0 orthodox, 1 catholic, 2 muslim, 3 pagan (order of `Texts/religion/relig.tsv`; `Maps/Europe/map/realms_religion.ini` overrides provinces with these codes). Kingdom entries carry `religion = <id>,<n>`, where the second number is 6 for most kingdoms and 1 for a few. In High-period data the `,1` kingdoms are Armenia, Georgia, Epir and Trebizond; in the Late data, Armenia and Bohemia. Its meaning is not documented.

### 10.2 Conversion, adoption, change of religion

Province conversion by a Cleric governor ("Missionary"), from `econst`:

| Key | Value |
|---|---|
| `MissionaryPiety` | 1000 piety |
| `MissionaryGoldPerTownLevel` | 1000 gold per town level |
| `MissionaryGoldPerMonastery` | 2000 gold per monastery |
| `MissionaryTimePerTownLevel`, `MissionaryTimePerMonastery` | 10,000 ms each |
| `MissionaryFailBase`, `MissionaryFailPerStar`, `MissionaryFailPerKingStar` | 75, 10, 5 |
| `MissionaryKillBase`, `MissionaryKillPerStar`, `MissionaryKillPerKingStar` | 80, 10, 10 |

**Interpretation:** fail % = 75 − 10·cleric_stars − 5·king_religion. On failure, the cleric dies with % = 80 − 10·cleric_stars − 10·king_religion.

| Item | Value | Source |
|---|---|---|
| Adopt population | 100 books per nostalgia point (`MissionaryAdoptBooksPerNostalgy`). Conquest nostalgia is −10 (`hconst` `nostalgyval`), so a fresh conquest costs 1000 books, and less once nostalgia has decayed. | `econst`, `hconst` |
| Take over a conquered town at once (probable meaning of "realm conversion") | 6000 gold + 1000 piety, upkeep 100 | `econst` `RealmConvertGold`, `RealmConvertPiety`, `RealmConvertUpkeep` |
| Cathedral converts its province by itself | every 600,000-1,800,000 ms, 20% per King Religion star | `econst` `ccTimeMin`, `ccTimeMax`, `ccConvPercPerKingSkill` |
| Pagan provinces joining | base 30% + 10% per King star, rechecked every 180,000-300,000 ms | `econst` `PaganJoin*` |

Change of state religion (`econst` `; Change religion consts`):

| Key | Value |
|---|---|
| `ChangeRelPiety` | 1000 piety |
| `ChangeRelPaganGoldPerLevel` | 20 gold per town level, from pagan |
| `ChangeRelNonPaganGoldPerLevel` | 100 gold per town level, from another religion |
| `ChangeRelPaganRealmsNum` | 1 province of the target religion needed, from pagan |
| `ChangeRelNonPaganRealmsNum` | 30 (%) of provinces needed, from another religion |
| `ChangeRelKPDrop` | Kingdom Power −5 |
| `ChangeRelNonPaganOldRelRelation`, `ChangeRelNonPaganNewRelRelation` | −500 with old-religion kingdoms, +300 with new-religion kingdoms |
| `ChangeRelPaganNewRelRelation` | +500 with new-religion kingdoms (pagan convert) |
| `ChangeRelNonPaganPercPerKingSkill` | "(100% − KingSkill(religion) × 30) perc to spin off" (provinces break away) |
| `ChangeRelPaganPercPerPaganRealm`, `ChangeRelPaganPercPerPaganKingSkill` | pagan: pagan provinces × 10 − King skill × 20 |

### 10.3 Catholic church

| Item | Value | Source |
|---|---|---|
| Donate to the Pope | 1000 piety; +200 relation with the Pope, +50 with non-excommunicated Catholics | `econst` `CathDonatePiety`, `CathDonatePopeRel`, `CathDonateNERel` |
| Ask forgiveness | 1000 piety; +1000 with the Pope, +100 with Catholics | `econst` `CathAskPiety`, `CathAskPopeRel`, `CathAskNERel` |

Excommunication score (`econst` `cex*`):

| Key | Value |
|---|---|
| `cexKRelDiv` | 100 |
| `cexStartedWarsMul` | −2 |
| `cexCathedralBonus` | 5 |
| `cexCathDifRel` | −1 |
| `cexKRelBonusMul` | 1 |
| `cexThreshold` | −5 (excommunicate at or below) |
| `cexRestoreThreshold` | −2 |
| `cexCathErrExpTime`, `cexCathErrExpVal` | error points decay by 1 every 300,000 ms |
| `cexCheckTimeMin`, `cexCheckTimeMax` | checks every 1,200,000-2,400,000 ms |
| `cexRestoreCheckTimeMin`, `cexRestoreCheckTimeMax` | restore checks every 300,000-600,000 ms |

**Interpretation** (from the key names only): each Catholic kingdom has a standing score made of relation ÷ `cexKRelDiv`, −2 per war it started (`cexStartedWarsMul`), +5 per Cathedral, −1 per … (`cexCathDifRel`), plus error points that decay. At −5 or below it is excommunicated; at −2 or above it is restored.

Crusade trigger (`econst` `c*`): the Pope calls a crusade when a target's score reaches `cCrusadeThreshold = 10`, checked every 300,000-600,000 ms. Score components:

| Key | Value |
|---|---|
| `cCatholicExValue` | 2 (excommunicated Catholic) |
| `cMuslimValue` | 5 |
| `cPaganValue` | 5 |
| `cOrthodoxDepValue` | 2 (dependent Orthodox) |
| `cOrthodoxIndepValue` | 0 (independent Orthodox) |
| `cCatholicRealmUnderMuslim` | 3 per Catholic province held by Muslims |
| `cCatholicRealmUnderPagan` | 3 per Catholic province held by pagans |
| `cCatholicRealmUnderOrthodox` | 1 per Catholic province held by Orthodox |
| `cOrthodoxRealmUnderIslam` | 1 |
| `cWarsAgainstCatholic` | 3 |

Other crusade constants:

| Key | Value |
|---|---|
| `cPlayerCrusadePiety` | 1000 (cost of calling a crusade via your Pope) |
| `cCathPlayerRefuseErrPoints` | −3 (refusing to lead) |
| `cCathPlayerRefuseRelTarget` | 500 (relation with the target when you refuse) |
| `cCathPlayerRefuseRelNE` | −100 (relation with Catholics when you refuse) |
| `cCathPlayerAgreeRelNE` | +100 (relation with Catholics when you agree) |
| `CrusaderRefillTime` | 120,000 ms |
| `PillageCrusadeRecoverTime` | 120,000 ms |

Rome captured (`econst` `rc_*`, texts in `Texts/religion/pope.ini`):

| Key | Case | Value |
|---|---|---|
| `rc_pe_gfp_lpr` | destroying the Papacy (taking its last province) | −800 with all Catholics |
| `rc_pe_gnfp_lpr_c` | handing Rome back to the Pope | +200 with Catholics |
| `rc_pe_gnfp_lpr_p` | handing Rome back to the Pope | +1000 with the Pope |
| `rc_pne_c` / `rc_pne_p` | restoring the Papacy | +200 with Catholics / +1000 with the Pope |

Pope names: 36 entries in `Defs/Knights/popes.ini`.

### 10.4 Orthodox church

| Key | Value |
|---|---|
| `OrthodoxChurchIndPiety` | 1000 piety to declare independence |
| `OrthodoxChurchIndGoldPerRealm` | 1000 gold per province |
| `OrthodoxChurchIndByzantiaWarThreshold` | 500 |
| `OrthodoxChurchIndSubordKingdomsRel` | −500 with subordinate kingdoms |
| `OrthodoxChurchDepSubordKingdomsRel` | +300 |
| `OrthodoxHQTotalIncPerc` | 10 (**interpretation:** the head of the Orthodox church gets 10% of the subordinate churches' income) |

### 10.5 Muslim Jihad

| Item | Value | Source |
|---|---|---|
| Declare Jihad | 1000 piety + 1000 gold | `econst` `MuslimJihadPiety`, `MuslimJihadGold` |
| Jihad warrior spawns | every 7,000-15,000 ms within 700 px; at Mosques every 60,000-120,000 ms | `econst` `JihadLFEMinTime`, `JihadLFEMaxTime`, `JihadLFERange`, `JihadMosqueLFEMinTime`, `JihadMosqueLFEMaxTime` |

**Legacy Pope "miracles"** (`Defs/Misc/religion.in2`, no texts): crusade, summit, excommunication, saint, witchhunt and churchlevy, each 1000 piety.

---

## 11. Happiness, rebellion risk and rebels

### 11.1 Happiness factors (`hconst`, live part)

Names come from `Texts/economy/happiness.ini`. "expireval/time" is the drift back toward 0: the value changes by `expireval` every `time` ms.

| Factor (UI) | Value | Recovery | Keys |
|---|---|---|---|
| Exhausted by War | −1 every 300,000 ms of war, cap −20 | +2 per 60,000 ms at peace | `warexh*`, `peaceexh*` |
| Plundering in Province | −1 per plunder | +1 per 180,000 ms | `plVal`, `peaceplexpireval`, `peacepltime` |
| Battles in Province | won +1, lost −2 | 1 per 180,000 ms | `battlewinval`, `battlelostval`, `peacebattle*` |
| Nostalgia | −10 after conquest | +1 per 300,000 ms at peace | `nostalgyval`, `peacenostalgy*` |
| Tax Rate | +5 / 0 / −5 | – | `taxesrate*` |
| Increased War Tax | −5 | +1 per 60,000 ms | `wartaxes*` |
| Different Religion | −5 | – | `reldifferent` |
| Religious Conversion | −5 | – | `relconverting` |
| Dead King | −10 | +1 per 60,000 ms | `dynkd*` |
| King's Wedding | +10 | −1 per 60,000 ms | `dynkm*` |
| Death of King's child | −5 | +1 per 60,000 ms | `dynpd*` |
| Royal Wedding | +10 | −1 per 60,000 ms | `dynpm*` |
| Royal Offspring | +5 | −1 per 60,000 ms | `dynbb*` |
| Kingdom Power | KP × 3 if positive, KP × 1 if negative | – | `kingdompower = 1`, `kingdompowerpos = 3`, `kingdompowerneg = 1` |
| Town Development | building `happiness` values | – | `buildings` (§3) |
| Spring Festivals | Inn +2, Hostel +5 | – | `advantages.in2` |
| Cleric governor 4★ | +20 | – | `econst` `Cleric4Happiness` |

`econst` happiness scale: `MaxHappiness = 1000`, `HappyStep = 2`, `HappyScale = 10`.

The obsolete block of `hconst` (after the `;----------------------obsolete` comment) holds an older model: tax levels None/Fair/Hard/Greedy/Tyrannical +5/0/−1/−3/−5, hunger −1…−5, timed effects (battle won +3 for 540,000 ms, king married +8 for 1,200,000 ms...), and town-disorder remedies. The remedies are: Kill Unhappy (+5 for 300,000 ms, kills 50% of the people, −3 in neighbour provinces), Buy Beer (`TDBBPrice = 5000g`, +5), Honest Word (`TDHWPrice = 2000m`, i.e. fame, +5), and demolished-zone penalties. Rebel attraction thresholds are also there: `RIRebelOwnHap = −7`, `RIRebelEnemyHap = −9`, `RIPrinceOwnHap = −5`. Some may still be read; `KPDKillUnhappy = 1` in `econst` shows that "kill unhappy" exists.

### 11.2 Rebellion risk (`rconst`)

| Key | Value |
|---|---|
| `RRHappinessMinCap`, `RRHappinessMaxCap` | −10..10 |
| `RRKPMinCap`, `RRKPMaxCap` | −5..5 |
| `RRDifReligion` | −3 |
| `RRDifCulture` | −1 |
| `RRLoyalists` | −5 ("Appear after conquest (only if different country), drops for 30 minutes to 0, new conquest are reseting the counter") |
| `LoyalistsRRNostalgyDiv` | 20 ("RevoltRisk / LoyalistsRRNostalgyDiv -> additional multiplicand") |
| `LoyalistsNoRealmsNostalgyMult` | 8 (when the old kingdom has no provinces left) |
| Other loyalist multipliers (base, wars, religion, army) | 1 |

### 11.3 Rebels and loyalists (`rconst`)

| Item | Value |
|---|---|
| Rebel spawn: risk % → squads | ≤5% → 3, ≤10% → 5, ≤20% → 7, ≤100% → 9 (`SpawnPerc1..4`, `SpawnCount1..4`) |
| Loyalist spawn: % → squads | 10 → 3, 20 → 5, 30 → 7, 100 → 9 (`SpawnLoyalistsPerc*`, `SpawnLoyalistsCount*`) |
| Caps | 1 rebel army per province, 1 loyalist army per province, 5 rebel armies per kingdom; next rebels after 300,000 ms (`MaxRebelsPerRealm`, `MaxLoyalistsRebelsPerRealm`, `MaxRebelsPerKingdom`, `NextRebelsKillTime`) |
| Global caps | 50 local rebels, 50 loyalist rebels, 20 famous rebels (`LocalMaxRebels`, `LoyalistsMaxRebels`, `FamousMaxRebels`) |
| Famous rebel | needs 800 XP (`ExpNeededForLeavingKingdom`) |
| Rebel XP per event | open field 100, siege 100, plunder 50, burn 50, castle 100, break siege 100, camp 100, fort 100, zone 25, river 50, landing 100, ambush 0, bridge 0 (`Exp*`) |
| Disappearing | local rebels: 50 − 5 × stars %; famous: (number − 20) × 20 % (`LocalRebelDissapear*`, `FamousExtraChance`) |
| Elite squads | refill 2, add 1 per star (`RefillEliteSquadsPerStar`, `AddEliteSquadsPerStar`) |
| AI thresholds | ≥4 stars to fortify or attack armies, ≥6 stars to siege (50% chance); health ≥50 to attack an army, ≥70 to siege; camp below 30 health (`ThresholdStars1`, `ThresholdStars2`, `SiegePoss`, `HealthNeeded*`, `RebelsCampMinHealth`) |
| Timers | province checks every 600,000-1,800,000 ms; loyalist checks 600,000-1,800,000 (`rconst`) and 300,000-600,000 ms (`econst` `LoyalistsMin`, `LoyalistsMax`); think every 60,000-180,000; fortify 120,000-240,000; camp 180,000-420,000 (20% chance) |

---

## 12. Diplomacy

### 12.1 Relationship constants

Two files define the `Rel*` keys with different values; nothing in the data says which one the engine loads. `econst` is the main constants file, and its claim chances (`ClaimAI*Chance`, `ClaimPlayer*Chance`) match `claim.in2`.

| key | econst.in2 | relation.ini |
|---|---|---|
| RelDefend | 100 | 100 |
| RelAttack | 50 | 30 |
| RelHarass | 50 | 50 |
| RelSiege | 100 | 100 |
| RelCapture | 300 | 25 |
| RelWarMax | 600 | 400 |
| RelWarMin | 300 | 100 |
| RelPeace | 100 | 200 |
| RelTradeSign | 1 | 100 |
| RelTradeBreak | 200 | 200 |
| RelNASign | 50 | 100 |
| RelAllianceSign | 50 | 100 |
| RelMarriage | 100 | 100 |
| RelJoinWar | 200 | 200 |
| RelProvokeWar | 0 | 0 |
| RelDiplAgree | 0 | 50 |
| RelDiplDecline | 0 | 50 |
| RelInsult | 0 | 50 |
| RelInvadeFirst | 10 | 10 |
| RelInvadeLong | 50 | 20 |
| RelHonorAlliance | 200 | 50 |
| RelHonorMarriage | 50 | 50 |
| RelVoteFor | 300 | 50 |
| RelVoteAgainst | 500 | 200 |
| RelWarCap | -200 | -500 |
| RelBreakRelationsCap | 0 | 0 |
| RelRealmTribute | 1500 | 1500 |
| RelGoldTribute1 | 50 | 50 |
| RelGoldTribute2 | 100 | 100 |
| RelGoldTribute3 | 250 | 250 |
| RelGoldTribute4 | 500 | 500 |
| RelGoldTribute5 | 1000 | 1000 |
| RelCostBase | 80 | 80 |
| RelCostGoldTribute1 | 180 | 180 |
| RelCostGoldTribute2 | 160 | 160 |
| RelCostGoldTribute3 | 140 | 140 |
| RelCostGoldTribute4 | 120 | 120 |
| RelCostGoldTribute5 | 100 | 100 |
| RelNABreak | 100 | 100 |
| RelNANotKeep | 200 | 200 |
| RelLateWar | 100 | 100 |
| RelAbusePassage | 100 | 100 |
| RelAllianceBreak | 200 | 200 |
| RelDishonorAlliance | 300 | 300 |
| RelDishonorMarriage | 100 | 100 |
| RelBreakMarriage | 200 | 200 |

Gold gifts: `RelGoldTribute1..5` are the five gift sizes (50…1000). `RelCostGoldTribute1..5` are "tribute modifiers (in % from base)", where `RelCostBase = 80` is "% of 'inflation' target for 1000 relationship". **Interpretation:** buying +1000 relation costs 80% of your inflation cap (§1.3) in gold, with small gifts 180% as expensive as large ones. Ceding a province is worth `RelRealmTribute = 1500`. The block "fixed-amount relation changes (spread equal to all)" (`RelNABreak`...`RelBreakMarriage`) is applied to every kingdom.

Treaty timers (`econst`):

| Key | Value |
|---|---|
| `NonAggressionTime` | 600,000 ms |
| `LongPeaceTime` | 1,800,000 ms |
| `PassageTime` | 1,200,000 ms |
| `InvadeFirstTime` | 10,000 ms |
| `InvadeLongTime` | 60,000 ms |
| `FriendshipByWar` | 500 |
| `FriendshipByNonAggression` | 500 |

### 12.2 Kingdom Power

Losses per action (`econst` `; kingdom power decreases`):

| key | KP lost |
|---|---|
| KPDDishonorAlliance | 2 |
| KPDDishonorMarriage | 2 |
| KPDWarTax | 1 |
| KPDKillUnhappy | 1 |
| KPDKingKilled | 2 |
| KPDNoHeirs | 3 |
| KPDBreakTrade | 1 |
| KPDBreakNAP | 1 |
| KPDBreakAlliance | 1 |
| KPDAttackRelative | 3 |
| KPDAttackFriend | 1 |
| KPDAttackSoon | 3 |
| KPDGrantIndependence | 5 |
| KPDVassClaimIndependence | 3 |
| KPDBossClaimIndependence | 1 |

Raising Kingdom Power (`econst` `; kingdom power increase costs`):

| key | value |
|---|---|
| KPIPietyBase | 0 |
| KPIPietyRealmBase | 100 |
| KPIPietyReligionAdd | 50 |
| KPIPietyCultureAdd | 50 |
| KPIGoldBase | 0 |
| KPIGoldRealmBase | 400 |
| KPIGoldReligionAdd | 500 |
| KPIGoldCultureAdd | 200 |
| KPIMinRealms | 1 |
| KPIMaxRealms | 30 |
| KPIMinTime | 300 |
| KPIMaxTime | 1800 |
| KPProdMod | 10 |

**Interpretation:**
- piety = 100 per province + 50 per province of another religion + 50 per province of another culture;
- gold = 400 per province + 500 per other-religion province + 200 per other-culture province;
- the province count is clamped to 1-30;
- the King's Economy talent lowers the price 10/20/30%.

`KPProdMod = 10` is probably the gold-production % per KP point. The data does not state the KP range (−5..+5 in the manual); `RRKPMinCap/MaxCap = −5/5` and `ChangeRelKPDrop = −5` are consistent with it.

### 12.3 Land claims (`Defs/Misc/claim.in2`)

| Claimant → target | Claim type | Chance | Outcomes |
|---|---|---|---|
| AI → player (`[ai_claims]`) | war | 100 | AI drops it: relation +500; player yes: peace; player no: relation −1000 |
| AI → player | peace | 80 | AI drops it: +500; player yes: +500; player no: war |
| AI → player | nap | 65 | AI drops it: +500; player yes: +500; player no: war |
| AI → player | alliance | 50 | AI drops it: +500; player yes: +1000; player no: war |
| player → AI (`[player_claims]`) | war | 70 | AI yes: peace; AI no: relation −500; player drops it: peace |
| player → AI | peace | 70 | AI yes: −500; AI no: war; player drops it: +500 |
| player → AI | nap | 70 | AI yes: −500; AI no: war; player drops it: +500 |
| player → AI | alliance | 50 | AI yes: −1000; AI no: war; player drops it: +1000 |

The same chances appear in `econst` (`ClaimAIWarChance = 100` … `ClaimPlayerAllianceChance = 50`). The stance names are the stance between the two kingdoms when the claim arises.

### 12.4 AI personalities (`Defs/Misc/personalities.in2`)

| Trait | default | evil | good |
|---|---|---|---|
| Pacifism | 50 | 25 | 75 |
| Diplomacy | 50 | 50 | 75 |
| Expansionism | 50 | 75 | 50 |
| Espionage | 50 | 75 | 50 |
| Humanism | 50 | 25 | 75 |
| Honor | 50 | 25 | 75 |
| Greed | 50 | 75 | 25 |
| Arrogance | 50 | 75 | 25 |
| Tongue weak max / neutral min-max / strong min | 85 / 75-150 / 125 | 50 / 40-110 / 100 | 125 / 100-175 / 150 |

`[default]` also holds the AI's valuation weights:

| Key | Value |
|---|---|
| `RealmSurfaceMod` | 500 |
| `RealmPopMod` | 2000 |
| `RealmBuiltMod` | 100 |
| `RealmResMod` | 100 |
| `RealmProdMod` | 1000 |
| `RealmNeighboursMod` | 100000 |
| `RealmHarbourMod` | 100000 |
| `FearMaxRatio`, `ArrogMaxRatio` | 200, 200 |
| `AgrPeaceBase`, `AgrAllianceBase` | 0, 500 |
| `AgrFearMaxEffect`, `AgrArrogMaxEffect` | 250, 250 |
| `RelCost` | 1000 |
| `GratMaxFear`, `GratArrogMax` | 500, 500 |
| `GoldCost` | 100 |

The 11 named King personalities (§8.5) have no numeric table in the demo data.

### 12.5 Vassals

Start vassals per period are in `Maps/Europe/map/vassals.ini`. High period (`[1000_vassal_of]`): Brittany→France, Wales→England, Pomerania→Germany, Bohemia→Germany, Croatia→Hungary, Athens→Latins, Saloniki→Latins, Kazan→Golden Horde, Ryazan→Golden Horde, Muscovy→Golden Horde, Serbia→Bulgaria, Switzerland→Germany, Italy→Germany. So the demo's Bohemia starts as Germany's vassal.

In `kingdoms_<period>.ini` the overlord/vassal pairs (and co-vassal pairs) have relation `state = 0`; every other pair has `state = 3`, `relation = 0`, `trade = 0`. Exception: the Late file lists Kazan and Muscovy as Golden Horde vassals, but no state-0 pair exists for them. The data has no vassal tribute percentage (the manual says 50%). Related constants: `KPDGrantIndependence = 5`, `KPDVassClaimIndependence = 3`, `KPDBossClaimIndependence = 1`, `VoteVassalVal = 10`.

---

## 13. Election, claiming the title, victory

| Item | Value | Source |
|---|---|---|
| Kingdom strength used for rankings | castle level 1-4 worth 10/20/50/100; population × 1/1; gold × 1/100; army scaled 0-100 | `econst` `PowerCL1..4`, `PowerPopMul/Div`, `PowerGoldMul/Div`, `PowerArmyMin/Max` |
| Recalculation | first after 300,000 ms, then every 1,800,000 ms (300,000 in close view) | `econst` `PowerRecalcBeg`, `PowerRecalcInGame`, `PowerRecalcCloseView` |
| Election timing | "The election is shown when lPowerShowElections times the power of all kingdoms are calculated": every 3rd recalculation | `econst` `PowerShowElections = 3` (a commented-out alternative is 2) |
| Scheduled election | 2 candidates and 5 electors on screen | `Defs/Screens/PlayWnd/Election.in2` (`left_king`, `right_king`, `elector_1..5`) |
| Claim election | 7 electors on screen | `Defs/Screens/PlayWnd/ElectionClaim.in2` (`elector_1..7`, `vote_yes_1..7`) |
| Win a scheduled election | "two thirds of the overall votes" | `Texts/ui/Election.ini` `plr_win`, `ai_win`, `no_winner` |
| Win a claim | "voted ... unanimously"; failure: "the major kingdoms are angry ... and have declared war against you!" | `Texts/ui/Election.ini` `plr_win_claim`, `plr_lose_claim` |
| Relation effect of votes | `RelVoteFor = 300`, `RelVoteAgainst = 500` in `econst`; 50 / 200 in `relation.ini` (direction not documented) | `econst`, `relation.ini` |

Vote scoring (`econst` `;emperor voting`):

| key | value |
|---|---|
| VoteMarriageVal | 5 |
| VoteAllianceVal | 2 |
| VoteSameReligionVal | 3 |
| VoteWarVal | -20 |
| VoteVassalVal | 10 |
| VoteWarReligion | -1 |
| VoteWarAlly | -3 |
| VoteWarVassal | -5 |
| VoteRelationThresholdLow | 0 |
| VoteRelationThresholdHigh | 500 |
| VoteRelationInc | 100 |
| VoteRelationIncVal | 1 |
| VoteStrengthRatio | 5 |
| VoteStrengthMaxVal | 5 |
| VoteTerRatio | 5 |
| VoteTerMaxVal | 5 |
| VoteLikeThreshold | 12 |
| VoteDecideThershold | 5 |

**Interpretation:**
- An elector adds +5 for kin (marriage), +2 for alliance, +3 for the same religion, +10 if he is your vassal, and −20 if at war with you.
- He subtracts 1/3/5 if you are at war with his co-religionists, allies or vassals.
- He adds +1 per 100 relation between 0 and 500.
- He adds up to +5 for relative strength and +5 for relative territory (ratios 5).
- He "likes" a candidate at 12 or more and decides at a difference of 5.

The in-game help contradicts itself on the electors:

- "you will be one of the chosen kingdoms that can be voted for by the other electors (ten most powerful kingdoms)" (`Texts/online help/FAQ/Do I need to play until I get the last province.txt`).
- "the electors (the five strongest kingdoms in the world)" (`Texts/online help/HowTo/How to claim my title.txt`).

The screen layouts support 5 for scheduled elections and 7 for claims.

Total conquest and the "minor victory" for all 10 advantages are not represented by any constant. `Texts/newsf/advantagescomplete.ini` holds the message shown when all advantages are complete.

---

## 14. Difficulty

`Defs/difficulty.in2` (AI only; the file's own comments define the keys):

| Key | easy | normal | hard |
|---|---|---|---|
| `economy_tick` (ms between economy AI ticks) | 12000 | 7500 | 5000 |
| `military_tick` (ms between strategic military AI ticks) | 10000 | 6000 | 5000 |
| `min_invade_army_squads` | 4 | 7 | 8 |
| `min_defend_army_squads` | 3 | 4 | 5 |
| `max_invade_armies` (all AI against the player) | 3 | 5 | 7 |
| `invade_levels` (max realm count → max invading armies) | 2→1, 10→2 | 3→2, 5→3, 7→4 | 1→2, 3→4, 5→6 |
| `conquer_last_realm` (% chance to siege/assault the player's last castle) | 3 | 10 | 20 |

There are no AI income multipliers (IGN's 125%/150%) or AI defence bonuses in the demo data. Per-kingdom difficulty labels come from province counts (§2).

---

## 15. Random events, quests and "unite" events

`Defs/Quests/questinfo.ini`. Probability is per 1000 per check; times are in minutes; gold/piety amounts are `base + percent × (player gold + 2 minutes of income)`, per the file's comment.

| class | probability (1/1000) | spawn_time (min) | first_time | init_time | running_time | gold_base | gold_% | piety_base | piety_% |
|---|---|---|---|---|---|---|---|---|---|
| CQEPlague | 1 | 8 | 8 | - | - | 100 | 10 | - | - |
| CQEMarriage | 1 | 8 | 60 | - | - | 100 | 20 | - | - |
| CQELosingWar | 20 | 45 | 45 | - | - | - | - | - | - |
| CQGetRealm | 20 | 30 | 30 | 3 | 15 | 500 | 20 | - | - |
| CQExiledKnight | 20 | 30 | 30 | 3 | 10 | - | - | - | - |
| CQEDowry | 20 | 20 | 20 | - | - | 200 | 20 | 100 | 20 |
| CQKillKing | 20 | 30 | 30 | 1 | 7 | 300 | 20 | - | - |
| CQEMinorityPay | 20 | 10 | 10 | - | - | 100 | 40 | - | - |
| CQERevolt | 20 | 10 | 10 | - | - | 200 | 50 | 100 | 10 |
| CQGrail | 20 | 45 | 45 | 3 | 15 | - | - | 200 | 30 |
| CQReligionWar | 20 | 40 | 40 | 2 | 12 | 800 | 20 | - | - |
| CQFamine | 20 | 30 | 30 | 1 | 10 | 8000 | 0 | 500 | 20 |
| CQEStopTrade | 20 | 15 | 15 | - | - | - | - | - | - |
| CQEUniteRegion | 1000 | 0 | 0 | - | - | - | - | - | - |
| CQEDiplomacyShift | 1000 | 0 | 0 | - | - | - | - | - | - |

In-game texts for these events are in `Texts/quests/` (marriage, revolt, dowry, stop trade, losing war, plague, minority pay, unite) and `Texts/_DEV_/quest_*` (famine, grail, kill king, get realm, exiled knight, religion war). Examples:

- **Plague** is a *foreign* event: "Rumours ... say that the black death is running rampart there". You may "Give <G> gold, improve relationship" or "Break Trade Agreement" (`Texts/quests/event_plague.ini`).
- **Minority pay**: refusing costs "Decrease of kingdom power by -1" (`event_minoritypay.ini`).

**Unite events** (`Defs/Quests/unite_*.ini`, `CQEUniteRegion`). When a kingdom of `calc_for_kingdoms` owns all `has_realms` (and the other conditions hold), it may be renamed, gain provinces and gold, and get a flag and colour. `stance` codes per the file: "0 - peace, 1 - war, 2 - non-agression, 4 - alliance, -1 - leave as it is". `periods` uses early/high/late = files 800/1000/1200.

| file | periods | for kingdoms | must own provinces | kingdoms must not exist | religion | renamed to | provinces granted | rewards | relation change |
|---|---|---|---|---|---|---|---|---|---|
| unite_almohads.ini | early | Zenata, Zirid, Cordoba | Fez, Oran, Al Djazair, Tunisia, Tangiers, Granada, Andalucia | - | muslim | Almohads | Marakesh, Toledo, Valencia | add_gold=5000 | - |
| unite_aragon.ini | early | Spain | Sardenia, Valencia | - | catholic | Aragon | Sicily | add_gold=5000 | Cordoba -500, stance 1 |
| unite_bulgaria.ini | late, high, early | Bdin, Dobrudzha, Turnovo | Bdin, Moesia, Karvuna | Bulgaria, Dobrudzha, Turnovo, Bdin, Moesia, Karvuna | Ortodox, Catholic | Bulgaria | Macedonia | add_gold=10000 | Serbia -200 |
| unite_burgundy.ini | early | Burgundy | Auvergne, Alsace | - | - | - | Flanders, Lorraine | add_gold=5000 | - |
| unite_byzantia.ini | high | Epir, Nicaea, Trebizond | Epirus, Hellas, Solun, Thrace, Nicaea, Anatolia, Antalya, Trebizond | Saloniki, Athens, Latins | othodox | Byzantia | Cyprus, Cappadocia, Rum, Kilikia, Crete | add_gold=20000 add_piety=1000 add_books=500 add_power=3 | - |
| unite_england.ini | early | Normandy | Kent, Cornwall, Anglia, Mercia | Wessex, Anglia | Catholic | England | Kent, Cornwall, Anglia, Mercia, York | add_gold=10000 | France -500, stance 1 |
| unite_france.ini | late | France | Acquitaine, Burgundy, Flanders | Burgundy | catholic | - | Bretagne, Provence | add_gold=5000 add_power=1 | - |
| unite_germany.ini | late | Germany | Frieseland, Tyrolia, Franconia | - | catholic | - | Hannover, Brandenburg, Pfalz | add_gold=5000 add_power=2 | - |
| unite_golden horde.ini | early | Khazars | Perjaslavl, Voronezh, Yedisan, Crimea | - | - | Golden Horde | - | add_gold=5000 | - |
| unite_ireland.ini | early, late | Ulster, Leinster, Munster | Ulster, Leinster, Munster | Ulster, Leinster, Munster | - | Ireland | - | add_gold=7500 | - |
| unite_italy.ini | late | Tuscany, Savoy, Lombardy | Tuscany, Savoy, Lombardy | Tuscany, Savoy, Lombardy | catholic | Italy | Corsica | add_gold=5000 add_power=1 | Genoa -300, stance 1 |
| unite_ottomans.ini | high | Seljuks | Kilikia, Trebizond, Antioch | - | muslim | Ottomans | Sinope, Anatolia, Antalya | add_gold=5000 add_power=1 | - |
| unite_russia.ini | late, high, early | Novgorod, Suzdal, Kazan, Muscovy, Kiev, Ryazan, Ukraine | Novgorod, Tver, Vladimir, Kazan, Muscovy, Ryazan, Chernigov, Kiev, Voronezh, Saratov, Smolensk | - | Ortodox | Russia | Nyland, Olonets, Karelia, Vladimir, Polotsk, Volgograd, Lugansk, Perjaslavl, Yedisan, Lviv, Turov | add_gold=20000 add_piety=100 add_books=500 add_power=2 | Khazars -500, stance 1 |
| unite_scotland.ini | early | Highlands, Lothian | Highlands, Strathclyde | Highlands, Lothian | - | Scotland | - | add_gold=5000 | - |
| unite_serbia.ini | early | Zeta | Raska, Macedonia | - | orthodox | Serbia | Epirus | add_gold=5000 add_piety=500 | Bulgaria -500, stance 1 |
| unite_spain.ini | high, late | Castilia, Navarra, Leon, Aragon | Leon, Castilia, Navarra, Catalonia, Saragossa, Toledo, Valencia | - | Catholic | Spain | Andalucia | add_gold=10000 add_piety=1000 add_power=1 | Almohads -500, stance 1 |

---

## 16. The demo map

### 16.1 Periods

| Internal key | UI name | Date | Kingdoms in file | Source |
|---|---|---|---|---|
| `800` | Early Medieval | around 1000 AD | 50 (header `count = 65`) | `Maps/Europe/map/kingdoms_800.ini`; `Texts/help/ui_help;11KingdomSelec.ini` `euromapwnd_800`; `Texts/ui/start_europe.txt` `map_title_0` |
| `1000` | High Medieval | around 1200 AD | 57 (header `count = 67`) | `kingdoms_1000.ini`; `euromapwnd_1000`; `map_title_1` |
| `1200` | Late Medieval | around 1350 AD | 69 (header `count = 72`) | `kingdoms_1200.ini`; `euromapwnd_1200`; `map_title_2` |

The demo allows "only ... Scotland or Bohemia in High Period" (`Texts/newsf/demo.ini`), i.e. the `1000` files. Multiplayer is limited to "Open Battlefield or King Of Towers" modes, and leading battles to "open field battles". The map has 168 provinces (ids 1-168 in `realms.ini`; its header says `count = 169`, `seas = 48`), shared by all periods; `map.ini` gives `sizepels = 28672`.

### 16.2 High Medieval start (`kingdoms_1000.ini`), the demo's period

| id | internal name | display name | religion | raw `religion` | capital | provinces | provinces at start |
|---|---|---|---|---|---|---|---|
| 1 | England | England | catholic | 1,6 | Acquitaine | 8 | Kent, Cornwall, Ulster, York, Anglia, Normandy, Mercia, Acquitaine |
| 3 | Scotland | Scotland | catholic | 1,6 | Strathclyde | 2 | Highlands, Strathclyde |
| 4 | Ireland | Ireland | catholic | 1,6 | Leinster | 2 | Munster, Leinster |
| 5 | Castilia | Castilia | catholic | 1,6 | Castilia | 3 | Saragosa, Toledo, Castilia |
| 6 | Aragon | Aragon | catholic | 1,6 | Catalonia | 1 | Catalonia |
| 8 | France | France | catholic | 1,6 | Champagne | 7 | Auvergne, Anjou, Burgundy, Languedoc, Orlean, Provence, Champagne |
| 9 | Germany | Germany | catholic | 1,6 | Salzburg | 17 | Helvetia, Carinthia, Nassau, Wurtemberg, Pfalz, Hannover, Alsace, Franconia, Frieseland, Lorraine, Austria, Saxony, Bavaria, Flanders, Tyrolia, Brandenburg, Salzburg |
| 10 | Italy | Italy | catholic | 1,6 | Tuscany | 4 | Lombardy, Sardenia, Savoy, Tuscany |
| 11 | Papacy | Papacy | catholic | 1,6 | Rome | 1 | Rome |
| 13 | Danemark | Denmark | catholic | 1,6 | Zealand | 4 | Skaane, Estonia, Jutland, Zealand |
| 14 | Norway | Norway | catholic | 1,6 | Oslo | 3 | Hordaland, Trondelag, Oslo |
| 15 | Switzerland | Switzerland | catholic | 1,6 | - | 0 | (none at start) |
| 16 | Croatia | Croatia | catholic | 1,6 | Dalmatia | 2 | Istria, Dalmatia |
| 17 | Serbia | Serbia | orthodox | 0,6 | Raska | 2 | Zeta, Raska |
| 20 | Nicaea | Nicaea | orthodox | 0,6 | Anatolia | 3 | Nicaea, Antalya, Anatolia |
| 21 | Poland | Poland | catholic | 1,6 | Krakow | 6 | Galicia, Sylezia, Turov, Volhynia, Mazovia, Krakow |
| 22 | Hungary | Hungary | catholic | 1,6 | Buda | 7 | Hungaria, Bosnia, Transylvania, Panonia, Banat, Carpatia, Buda |
| 23 | Muscovy | Muscovy | orthodox | 0,6 | Polotsk | 8 | Voronezh, Iaroslavl, Tver, Vladimir, Muscovy, Smolensk, Chernigov, Polotsk |
| 25 | Kiev | Kiev | orthodox | 0,6 | Podole | 3 | Lviv, Kiev, Podole |
| 27 | Almohads | Almohads | muslim | 2,6 | Granada | 8 | Marakesh, Tangiers, Fez, Oran, Al Djazair, Andalucia, Valencia, Granada |
| 28 | Teuton order | Teutonic Order | catholic | 1,6 | Prussia | 3 | Kurland, Livonia, Prussia |
| 29 | Naples | Naples | catholic | 1,6 | Napoli | 1 | Napoli |
| 30 | Portugal | Portugal | catholic | 1,6 | Tago | 2 | Lisbon, Tago |
| 31 | Leon | Leon | catholic | 1,6 | Leon | 1 | Leon |
| 32 | Tunisia | Tunis | muslim | 2,6 | Tunisia | 2 | Tripoli, Tunisia |
| 33 | Bulgaria | Bulgaria | orthodox | 0,6 | Moesia | 4 | Macedonia, Bdin, Karvuna, Moesia |
| 34 | Berbers | Berbers | muslim | 2,6 | West Sahara | 2 | East Sahara, West Sahara |
| 35 | Fatimids | Fatimids | muslim | 2,6 | Benghazi | 6 | Sinai, Alexandria, Cairo, Al Alamein, Cyrenaica, Benghazi |
| 36 | Jerusalem | Jerusalem | catholic | 1,6 | Palestina | 1 | Palestina |
| 37 | Cyprus | Cyprus | catholic | 1,6 | Cyprus | 1 | Cyprus |
| 38 | Damask | Damask | catholic | 1,6 | - | 0 | (none at start) |
| 39 | Antioch | Antioch | catholic | 1,6 | Antioch | 1 | Antioch |
| 40 | Armenia | Armenia | orthodox | 0,1 | Kilikia | 1 | Kilikia |
| 42 | Seljuks | Seljuks | muslim | 2,6 | Armenia | 4 | Cappadocia, Kurdistan, Rum, Armenia |
| 43 | Lithuania | Lithuania | pagan | 3,6 | Samogita | 2 | Vilnus, Samogita |
| 44 | Novgorod | Novgorod | orthodox | 0,6 | Nyland | 5 | Karelia, Olonets, Arkhangelsk, Novgorod, Nyland |
| 45 | Golden Horde | Golden Horde | pagan | 3,6 | Saratov | 5 | Azov, Perjaslavl, Lugansk, Volgograd, Saratov |
| 46 | Ryazan | Ryazan | orthodox | 0,6 | Ryazan | 3 | Tambov, Ufa, Ryazan |
| 47 | Kazan | Kazan | muslim | 2,6 | Kazan | 1 | Kazan |
| 48 | Bagdad | Baghdad | muslim | 2,6 | Arabia | 4 | Syria, Jordan, Lebanon, Arabia |
| 49 | Georgia | Georgia | orthodox | 0,1 | Georgia | 2 | Kuban, Georgia |
| 50 | Syria | Syria | muslim | 2,6 | - | 0 | (none at start) |
| 51 | Cumans | Cumans | pagan | 3,6 | Moldavia | 4 | Crimea, Dacia, Yedisan, Moldavia |
| 52 | Brittany | Brittany | catholic | 1,6 | Bretagne | 1 | Bretagne |
| 53 | Wales | Wales | catholic | 1,6 | Cambria | 1 | Cambria |
| 54 | Pomerania | Pomerania | catholic | 1,6 | Pomerania | 1 | Pomerania |
| 55 | Sweden | Sweden | catholic | 1,6 | Norrland | 4 | Svealand, Finland, Gotland, Norrland |
| 56 | Epir | Epir | orthodox | 0,1 | Epirus | 1 | Epirus |
| 57 | Latins | Latins | catholic | 1,6 | Thrace | 1 | Thrace |
| 58 | Saloniki | Saloniki | catholic | 1,6 | Solun | 1 | Solun |
| 59 | Athens | Athens | catholic | 1,6 | Hellas | 1 | Hellas |
| 60 | Bohemia | Bohemia | catholic | 1,6 | Bohemia | 2 | Moravia, Bohemia |
| 61 | Trebizond | Trebizond | orthodox | 0,1 | Sinope | 2 | Trebizond, Sinope |
| 62 | Venice | Venice | catholic | 1,6 | Crete | 2 | Venice, Crete |
| 63 | Genoa | Genoa | catholic | 1,6 | Genoa | 2 | Corsica, Genoa |
| 64 | Sicily | Sicily | catholic | 1,6 | Sicily | 2 | Appulia, Sicily |
| 65 | Navarra | Navarre | catholic | 1,6 | Navarra | 1 | Navarra |

Kingdoms with no provinces at start (Switzerland, Damask, Syria) exist for later events.

**The two demo kingdoms:**

| | Scotland (id 3) | Bohemia (id 60) |
|---|---|---|
| Provinces (town) | Highlands (Inverness), Strathclyde (Edinborough, capital) | Moravia (Olomouc), Bohemia (Praha, capital) |
| Province culture | Highlands `low scot`: militia, highlander, bowman, axeman. Strathclyde `hi scot`: militia, highlander, archer, swordsman, spearman, cavalry | Moravia `lo ce`: militia, slav axeman, slav bowman, archer, swordsman, spearman. Bohemia `hi ce`: militia, archer, man at arms, slav axeman, spearman, cavalry, + teutonic champion, feudal knight |
| Kingdom culture | `Scottish`: highlander | `Czech`: cavalry, man at arms |
| Zones in `zones.ini` | Highlands: 3 villages, 1 farm, 1 harbour. Strathclyde: 3 villages, 1 harbour | Moravia: 4 villages. Bohemia: 6 villages |
| Royal family | King Duncan, Queen Helen, Prince Malcolm | King Ottakar I, Queen Anna, Prince Ladislav |
| Status | independent | vassal of Germany (`vassals.ini [1000_vassal_of]`) |
| Difficulty label (2 provinces) | hard (`diff_levels.ini`) | hard |

Sources: `kingdoms_1000.ini`, `towns.ini`, `TrainUnits.txt`, `zones.ini`, `kings/scotland;1000.txt`, `kings/Bohemia;1000.txt`.

### 16.3 Other periods (kingdom (start provinces))

- **Early (`800`):** England (0), Ireland (0), Spain (1), France (6), Germany (14), Italy (7), Papacy (1), Danemark (4), Norway (2), Croatia (2), Bulgaria (6), Byzantia (17), Poland (6), Hungary (6), Lithuania (5), Kiev (9), Cordoba (7), Leon (2), Fatimids (8), Abassids (3), Berbers (2), Georgia (1), Pechenegs (3), Kazan (4), Khazars (5), Wessex (2), York (2), Normandy (1), Wales (1), Brittany (1), Armenia (2), Lotharingia (3), Pamplona (2), Burgundy (2), Ulster (1), Lothian (1), Highlands (1), Sicily (1), Bohemia (2), Zeta (1), Bosnia (1), Zirid (3), Zenata (3), Anglia (1), Muscovy (3), Novgorod (3), Suzdal (5), Leinster (1), Munster (1), Sweden (3)
- **Late (`1200`):** England (6), Wales (1), Scotland (2), Ulster (1), Castilia (4), Aragon (5), Portugal (2), France (7), Germany (5), Tuscany (1), Papacy (1), Naples (2), Danemark (2), Norway (3), Switzerland (1), Croatia (2), Serbia (4), Turnovo (1), Byzantia (3), Poland (6), Hungary (7), Muscovy (8), Lithuania (7), Moldavia (1), Wallachia (1), Teuton order (5), Epirus (0), Latins (0), Navarra (1), Granada (1), Morocco (3), Fez (0), Algeires (4), Tunisia (3), Mameluks (8), Ilkhanids (3), Cyprus (1), Venice (3), Trebizond (1), Karaman (1), Ottomans (4), Armenia (1), Seljuks (2), Georgia (2), Golden Horde (7), Smolensk (0), Novgorod (6), Finland (0), Kazan (0), Hannover (1), Brandenburg (1), Bohemia (2), Austria (3), Burgundy (1), Bdin (1), Dobrudzha (1), Genoa (3), Savoy (1), Lombardy (1), Gelre (2), Bosnia (0), Palatinat (2), Syria (0), Brittany (1), Munster (1), Leinster (1), Sweden (5), Athens (1), Provance (1)

### 16.4 Provinces

All 168 provinces with town name, starting castle level, climate, religion override and zone counts:

<details><summary>Province table (168 rows)</summary>

| id | province | town (towns.ini) | castle lvl (realms.ini) | climate | religion override | zones in zones.ini |
|---|---|---|---|---|---|---|
| 1 | Granada | - | 3 | palms | muslim | farm 2, harbor 1, monastery 1, village 3 |
| 2 | Navarra | Pamplona | 3 | - | - | harbor 1, monastery 1, village 5 |
| 3 | Norrland | Ostersund | 0 | snow | - | farm 3, forest 3, foundry 1, harbor 1, quarry 1 |
| 4 | Salzburg | Innsbruck | 0 | snow | catholic | forest 2, village 3 |
| 5 | Moesia | Tarnovo | 3 | - | orthodox | village 6 |
| 6 | Polotsk | - | 3 | - | orthodox | village 5 |
| 7 | Podole | Kamenec | 3 | - | orthodox | monastery 1, village 5 |
| 8 | Pomerania | Sczieczin | 3 | - | - | farm 2, harbor 1, village 4 |
| 9 | Oslo | - | 3 | - | - | foundry 1, harbor 1, monastery 1, quarry 1, village 5 |
| 10 | Champagne | Reims | 3 | - | - | forest 1, village 5 |
| 11 | Brandenburg | Potsdam | 3 | snow | - | monastery 1, village 6 |
| 12 | Genoa | - | 3 | - | - | farm 1, harbor 1, village 3 |
| 13 | Solun | - | 3 | - | orthodox | harbor 1, village 4 |
| 14 | Trondelag | - | 0 | snow | - | farm 2, forest 2, foundry 1, harbor 1, quarry 1, village 1 |
| 15 | Tyrolia | Salzburg | 0 | snow | - | farm 2, forest 2, foundry 1, quarry 1 |
| 16 | Castilia | Burgos | 3 | - | - | forest 1, harbor 1, village 5 |
| 17 | Dalmatia | Zadar | 3 | - | - | harbor 1, monastery 1, village 5 |
| 18 | Buda | - | 3 | - | - | quarry 1, village 7 |
| 19 | Krakow | - | 3 | - | - | village 5 |
| 20 | Prussia | Marienburg | 3 | - | - | forest 1, harbor 1, village 6 |
| 21 | Anatolia | Ankara | 3 | desert | muslim | farm 1, monastery 2, village 5 |
| 22 | Samogita | Medvegalis | 0 | - | - | village 7 |
| 23 | Carpatia | Kosice | 3 | - | orthodox | foundry 1, village 3 |
| 24 | Istria | Zagreb | 3 | snow | - | forest 1, harbor 1, monastery 1, village 5 |
| 25 | Raska | - | 3 | - | orthodox | farm 1, village 2 |
| 26 | Kiev | Kiiv | 3 | - | orthodox | monastery 1, village 5 |
| 27 | Flanders | Brugge | 3 | snow | - | farm 1, harbor 1, village 3 |
| 28 | Napoli | - | 3 | - | - | farm 1, harbor 1, village 5 |
| 29 | Provence | Arles | 3 | - | - | farm 1, harbor 1, monastery 3, village 2 |
| 30 | Bavaria | Regensburg | 3 | snow | - | village 6 |
| 31 | Leinster | Dublin | 3 | - | - | harbor 1, village 6 |
| 32 | Epirus | Dyrrhachion | 3 | - | orthodox | village 5 |
| 33 | Bohemia | Praha | 3 | - | - | village 6 |
| 34 | Acquitaine | Bordeaux | 3 | - | - | farm 1, harbor 1, monastery 1, village 2 |
| 35 | Strathclyde | Edinborough | 3 | - | - | harbor 1, village 3 |
| 36 | Toledo | Toledo | 3 | - | - | foundry 1, monastery 1, village 5 |
| 37 | Helvetia | Bern | 3 | snow | - | monastery 1, village 6 |
| 38 | Mazovia | Warsawa | 3 | - | - | monastery 1, village 4 |
| 39 | Karvuna | - | 3 | - | orthodox | harbor 1, village 6 |
| 40 | Banat | Severin | 3 | - | orthodox | farm 1, monastery 1, village 3 |
| 41 | Corsica | Ajaccio | 3 | - | - | forest 1, harbor 1, village 2 |
| 42 | Saxony | Bremen | 3 | - | - | farm 1, harbor 1, village 5 |
| 43 | Sinope | - | 3 | - | orthodox | monastery 1, village 3 |
| 44 | Thrace | Constantinople | 3 | - | orthodox | farm 1, harbor 1, village 6 |
| 45 | Saragosa | - | 3 | - | - | village 5 |
| 46 | Nyland | Wiborg | 3 | snow | orthodox | harbor 1, village 4 |
| 47 | Chernigov | - | 3 | - | orthodox | village 6 |
| 48 | Volhynia | Lutzk | 3 | - | - | farm 2, village 3 |
| 49 | Austria | Vienna | 3 | snow | - | farm 1, monastery 1, village 6 |
| 50 | Mercia | Lincoln | 3 | - | - | forest 1, harbor 2, village 4 |
| 51 | Turov | Pinsk | 3 | - | orthodox | farm 1, village 6 |
| 52 | Zealand | Odense | 0 | - | - | farm 1, forest 2, harbor 1 |
| 53 | Crete | Iraklis | 3 | palms | orthodox | farm 2, forest 1, harbor 1, village 1 |
| 54 | Jutland | Viborg | 3 | - | - | farm 1, harbor 1, monastery 2, village 3 |
| 55 | Moldavia | Suceava | 3 | - | orthodox | harbor 1, village 5 |
| 56 | Tago | - | 3 | palms | muslim | harbor 1, monastery 2, village 4 |
| 57 | Sicily | Palermo | 3 | palms | - | harbor 1, quarry 1, village 5 |
| 58 | Orlean | Paris | 3 | - | catholic | monastery 2, village 6 |
| 59 | Livonia | Riga | 3 | - | orthodox | harbor 1, village 6 |
| 60 | Yedisan | Odessa | 3 | - | orthodox | farm 1, harbor 1, village 4 |
| 61 | Moravia | Olomouc | 3 | - | - | village 4 |
| 62 | Lorraine | Cologne | 3 | - | - | monastery 1, quarry 1, village 5 |
| 63 | Valencia | Valencia | 3 | palms | muslim | harbor 1, monastery 1, village 5 |
| 64 | Tuscany | Pisa | 3 | - | - | farm 1, foundry 1, harbor 1, village 3 |
| 65 | Novgorod | - | 3 | - | orthodox | farm 1, harbor 1, monastery 1, village 5 |
| 66 | Savoy | Torino | 3 | - | - | foundry 1, monastery 1, village 1 |
| 67 | Panonia | Pecs | 3 | - | - | village 4 |
| 68 | Catalonia | Barcelona | 3 | - | - | harbor 1, monastery 1, village 6 |
| 69 | Sylezia | Wroclaw | 3 | - | - | village 6 |
| 70 | Normandy | Rouen | 3 | - | - | farm 2, harbor 1, village 5 |
| 71 | Cambria | Caernarvon | 3 | - | - | forest 1, harbor 1, village 5 |
| 72 | Arabia | Tebuk | 0 | desert | - | farm 5, harbor 1 |
| 73 | Transylvania | Klausenburg | 2 | - | catholic | village 6 |
| 74 | Appulia | Bari | 3 | palms | - | farm 1, harbor 1, village 6 |
| 75 | Dacia | Bucharest | 3 | - | orthodox | farm 1, quarry 1, village 5 |
| 76 | Venice | Venice | 3 | - | - | harbor 1, village 5 |
| 77 | Sardenia | Cagliari | 3 | - | - | harbor 1, monastery 1, village 3 |
| 78 | Rome | - | 3 | - | - | foundry 1, harbor 2, village 6 |
| 79 | Antalya | - | 3 | palms | muslim | farm 1, harbor 1, monastery 1, village 4 |
| 80 | Bosnia | Sarajevo | 3 | - | orthodox | village 6 |
| 81 | Anglia | London | 3 | - | - | farm 1, forest 1, harbor 1, monastery 1, village 5 |
| 82 | Languedoc | Tolouse | 3 | - | - | farm 1, harbor 1, monastery 2, village 2 |
| 83 | Frieseland | Utrecht | 3 | snow | - | farm 2, village 4 |
| 84 | Nicaea | - | 3 | palms | orthodox | harbor 1, village 6 |
| 85 | Gotland | Kalmar | 3 | snow | - | harbor 1, monastery 1, village 5 |
| 86 | Franconia | Bamberg | 3 | snow | - | village 6 |
| 87 | York | - | 3 | - | - | harbor 1, monastery 1, village 4 |
| 88 | Smolensk | - | 3 | - | orthodox | village 6 |
| 89 | Andalucia | Cordoba | 3 | palms | muslim | monastery 2, village 3 |
| 90 | Bdin | - | 3 | - | orthodox | village 5 |
| 91 | Ulster | Derry | 3 | - | - | harbor 1, village 6 |
| 92 | Burgundy | Dijon | 3 | - | - | monastery 1, village 7 |
| 93 | Leon | - | 0 | - | - | village 6 |
| 94 | Macedonia | Ochrid | 3 | - | orthodox | farm 1, village 5 |
| 95 | Cornwall | Exeter | 3 | - | - | harbor 1, village 5 |
| 96 | Highlands | Inverness | 3 | - | - | farm 1, harbor 1, village 3 |
| 97 | Kent | Cantenbury | 3 | - | - | forest 1, harbor 1, monastery 2, village 4 |
| 98 | Anjou | Angers | 3 | - | - | farm 1, monastery 2, village 5 |
| 99 | Munster | Cork | 3 | - | - | harbor 1, village 7 |
| 100 | Alsace | Strassbourg | 3 | - | - | monastery 1, village 4 |
| 101 | Hellas | Athens | 3 | palms | orthodox | harbor 1, village 6 |
| 102 | Lombardy | Milan | 3 | - | - | village 5 |
| 103 | Muscovy | Moskva | 0 | - | orthodox | farm 8 |
| 104 | Bretagne | Rennes | 3 | - | - | forest 1, harbor 1, village 6 |
| 105 | Arkhangelsk | - | 0 | snow | orthodox | farm 4 |
| 106 | Olonets | - | 0 | - | orthodox | harbor 5 |
| 107 | Vladimir | - | 0 | - | orthodox | farm 5 |
| 108 | Tver | - | 0 | - | orthodox | farm 6 |
| 109 | Kazan | - | 0 | - | orthodox | farm 3, foundry 2 |
| 110 | Iaroslavl | - | 0 | - | orthodox | farm 6 |
| 111 | Ryazan | Tula | 0 | - | orthodox | farm 5 |
| 112 | Ufa | - | 0 | - | orthodox | farm 5 |
| 113 | Tambov | - | 0 | - | orthodox | farm 5 |
| 114 | Voronezh | - | 0 | - | orthodox | farm 5 |
| 115 | Saratov | - | 0 | - | catholic | farm 4 |
| 116 | Volgograd | - | 0 | - | orthodox | farm 5 |
| 117 | Lugansk | - | 0 | - | orthodox | farm 5 |
| 118 | Perjaslavl | - | 0 | - | orthodox | farm 3, forest 2 |
| 119 | Azov | - | 0 | - | orthodox | farm 4, harbor 1, quarry 1 |
| 120 | Crimea | Cherson | 0 | - | orthodox | farm 5, forest 1, harbor 1 |
| 121 | Georgia | Suchumi | 0 | - | orthodox | farm 3, quarry 1 |
| 122 | Kuban | Altariga | 0 | - | orthodox | farm 4, foundry 1, harbor 1 |
| 123 | Armenia | Ani | 0 | - | orthodox | farm 4, forest 1, harbor 1 |
| 124 | Rum | - | 0 | desert | muslim | farm 5, harbor 1 |
| 125 | Kurdistan | - | 0 | desert | - | farm 5 |
| 126 | Cappadocia | Malatya | 0 | desert | muslim | farm 3, quarry 1, village 3 |
| 127 | Antioch | Antiocheia | 0 | palms | muslim | farm 6, harbor 1 |
| 128 | Kilikia | Tarsus | 0 | palms | muslim | farm 3, harbor 1 |
| 129 | Cyprus | Leukosia | 0 | palms | muslim | farm 2, forest 1, harbor 1, quarry 1 |
| 130 | Tunisia | - | 0 | desert | - | harbor 1, village 7 |
| 131 | Lebanon | - | 0 | palms | - | farm 3, harbor 1 |
| 132 | Al Djazair | - | 0 | desert | - | harbor 1, village 6 |
| 133 | Oran | - | 0 | desert | - | harbor 1, village 7 |
| 134 | Fez | - | 0 | palms | - | harbor 1, village 6 |
| 135 | Tangiers | - | 0 | palms | - | harbor 1, village 5 |
| 136 | Jordan | - | 0 | desert | - | farm 7 |
| 137 | Tripoli | - | 0 | desert | - | harbor 1, village 6 |
| 138 | Palestina | Jerusalem | 0 | desert | - | farm 3, harbor 1 |
| 139 | Benghazi | - | 0 | snow | - | harbor 1, village 6 |
| 140 | West Sahara | Figuig | 0 | desert | - | village 6 |
| 141 | Cyrenaica | - | 0 | desert | - | harbor 1, village 5 |
| 142 | East Sahara | Wargla | 0 | desert | - | village 6 |
| 143 | Al Alamein | - | 0 | desert | - | harbor 1, village 5 |
| 144 | Cairo | - | 0 | palms | - | harbor 2, village 6 |
| 145 | Alexandria | - | 0 | palms | - | harbor 1, village 5 |
| 146 | Sinai | - | 0 | desert | - | farm 4, harbor 1 |
| 147 | Marakesh | - | 0 | desert | - | harbor 1, village 5 |
| 148 | Estonia | Reval | 0 | - | orthodox | harbor 1, village 5 |
| 149 | Finland | Turku | 0 | snow | - | farm 4, harbor 1 |
| 150 | Svealand | Uppsala | 0 | - | - | farm 3, harbor 1 |
| 151 | Zeta | - | 0 | - | orthodox | harbor 1, village 5 |
| 152 | Hannover | Stralsund | 0 | - | - | village 3 |
| 153 | Hungaria | Esztergom | 0 | - | orthodox | monastery 1, village 1 |
| 154 | Trebizond | Trapezunt | 0 | - | orthodox | harbor 1, village 4 |
| 155 | Lisbon | Lisaboa | 0 | palms | - | harbor 1, village 5 |
| 156 | Auvergne | Clermont | 0 | - | - | village 5 |
| 157 | Pfalz | Mainz | 0 | - | - | village 6 |
| 158 | Wurtemberg | Ulm | 0 | - | - | village 6 |
| 159 | Nassau | Aachen | 0 | - | - | village 6 |
| 160 | Kurland | Mitau | 0 | - | - | harbor 1, village 6 |
| 161 | Vilnus | - | 0 | - | - | village 4 |
| 162 | Galicia | Halicz | 0 | - | - | village 5 |
| 163 | Carinthia | Klagenfurt | 0 | - | - | harbor 1, village 5 |
| 164 | Lviv | - | 0 | - | orthodox | farm 3, forest 2 |
| 165 | Karelia | Kirilov | 0 | snow | orthodox | farm 3, harbor 1 |
| 166 | Syria | Damascus | 0 | desert | - | village 6 |
| 167 | Skaane | Lund | 0 | - | - | farm 4, harbor 1 |
| 168 | Hordaland | - | 0 | - | - | farm 4, harbor 1 |

</details>

---

## 17. Guides vs data

The research notes in `research_notes/Разбор Knights of Honor/` collected the guides' numbers and flagged conflicts. The demo data is a pre-release build (13 Sep 2004), so where it differs from patched-retail guides (IGN describes v1.05), both can be right for their versions. "Confirms" below means the demo data has the same value.

### 17.1 Conflicts the notes flagged

| Topic | Guides | Demo data | Verdict |
|---|---|---|---|
| Building bonuses: manual vs GRY (Polish guide) | MAN and GRY differ on Inn, Hostel, Tax Collector, Silver Mine, Quarry, Church, Cathedral, University, Bakery, Butcher, Pickler, Moat, Stable, Training Grounds | See §17.2 | GRY matches the data in most rows (it was read off tooltips generated from these files); the manual is wrong in most of the disputed rows. Exceptions: Tax Collector (data −1 = MAN), Silver Mine (data −2 = MAN), Quarry (data −2: neither), Cathedral siege defence (data 20: Castellon, not GRY 10), Stable (no bonus, needs Granary: MAN). |
| Secret Order goods | Wikipedia: columns, statues, silver, dyes, ebony, ivory; Russian guides: silver, parchment, ink, wine, clothes, gems | `[secret order] req = silver,parchment,ink,wine,clothes,gems` | Russian guides confirmed. The Wikipedia list is Grand Fortress (`[great fortress] req = columns,statues,silver,dyes,ebony,ivory`). |
| Grand Cathedral goods: Statues (IGRO) vs Columns (POSM) | – | `[great cathedral] req = books,statues,silver,wax,dyes,amber,gems` | IGRO confirmed; POSM wrong. Effect: "Cathedral bonuses doubled" (`params = 200`): FAQ/GRY confirmed, IGRO/POSM "doubles piety" only partly. |
| Inflation trigger: relative (MAN) vs ≈28,000 ±2,000 (GRY) | – | `inflation.in2` caps by income: 0%→100% between 50% and 100% of a cap that grows from 2,000 (income 0) to 150,000 (income 5,000) | Manual confirmed. GRY's 28k is one observation: half the cap at an income of roughly 700-800 (interpolated). |
| Tax formula | Rates none/normal/double; no numbers | 0 / 50 / 100 gold per 100 population; happiness +5/0/−5; war tax 50 per villager, −5 happiness, −1 KP | Filled from data (`econst` `Tax0/1/4`, `WarTaxesPerVillager`; `hconst`). |
| Trade formula | Unknown | Weights per town level 1, market 2, merchants 10, trade good 2, exotic 10 (`econst` `GoldPer*`); Silk Route ×2 | Constants found; the combining formula is not in the data. |
| Knight wages | "several dozen" (GRY); 10 → 30 for two Marshals (POSM); progressive (MAN) | 10, 30, 50, 100, 150, 300, 500, 1000, 2000 for 1…9 knights of a profession | POSM confirmed (reading the value as the total for n knights). |
| Merchants pay no upkeep (MAN) vs scaling (Gaming Nexus) | – | `UpkeepTrader1..9` exist with the same ladder | Contradicts the manual for the demo data; whether the engine charges it is unverified. |
| Hire cost 1000 (guides) | – | `Hire*` = 1000 for all professions | Confirmed. The legacy `Defs/Spies/general.in2` says `hire_gold = 2000`. |
| Spy success | Only qualitative; Secret Order +10% | Full per-action formulas (§9). Base caught chance 30% (40% royal family/annexation, 50% king) − 5% per star; Secret Order `params = 10`. The legacy design said +25%. | +10% confirmed; formulas filled. Assassinating a King is hardest (base 50% caught, victim's talent subtracts) = FAQ "extremely hard". |
| Relationship numbers | None published | Two tables (`econst` vs `relation.ini`, §12.1) | Numbers found; which table is live is unprovable from the data. |
| Mameluks: mounted (Castellon, Igromania) vs "foot soldiers" (manual) | – | `mameluk.unit` `mounted = 1`, `Units.txt` speeds 70/120; help text "lightly armoured cavalry units, armed with shields and spears" (`ui_help;01unitdescr.ini`) | Cavalry confirmed; the manual's text is wrong. Stats differ from Castellon (data CTK 120, def 0, 20 men vs 140, 20, 15) but match Igromania's "2× cheaper and 5 more men than Light Cavalry" (500 vs 1000 gold, 20 vs 15 men). |
| Pronoias speed 70/120 (Castellon) vs walk 100 / run 150 (FAQ) | – | `Units.txt` speed cells empty for `pronoi`; `pronoi.unit` `walk_speed = 100`, the same as every cavalry `.unit` | Not settled. The FAQ's "100" may be the `.unit` sprite speed that all cavalry share. |
| Spahis size 15 (Castellon) vs 20 (Igromania) | – | `Units.txt` `spahia` 20 men, 1200g/200f | Igromania confirmed. |
| Moat +5 (manual) vs +20 (Castellon) | – | `[trench]` (UI "Moat") `siegedefencebonus = 20` | Castellon confirmed. |
| Learning +20/50/100% (IGRO/GRY) vs +50/100/200% (IGN) | – | `[learning_m] params = 20,50,100` | Pre-1.05 values confirmed. |
| Ballistics +25/50/100% vs +10/20/40% (IGN 1.05) | – | `[ballistics_m] params = 25,50,100` | Pre-1.05 values confirmed. |
| Enforcer loot +700/1000/2000 | – | `[enforcer_m] params = 20,50,100, 300,700,1000,2000` (gold per level 0-3; plunder speed +20/50/100%) | Confirmed (+300 at level 0). |
| Election: 2 candidates + 5 voters (MAN) vs "6 kings vote, need 4" or "7 electors" (players) | – | Scheduled: 5 elector slots, two-thirds rule. Claim: 7 elector slots, unanimous rule (screens, `Election.ini`). Help texts say "ten" and "five". | MAN right for scheduled elections; the "7 electors" player right for claims. |
| Adopt Population: −10 nostalgia erased (IGN) vs −20 (GRY) vs "a few points" (VOJ) | – | 100 books per nostalgia point; conquest nostalgia −10, decays +1 per 5 min at peace | IGN/IGRO confirmed: 1000 books at −10, cheaper later. |
| Religion modifiers | IGN: Dependent Orthodox +10% gold; Excommunicated −2 morale; Pagan +2 morale | `modifiers`: Dependent Orthodox +20% gold, +30% piety, −3 morale; Excommunicated 0; Pagan −30% gold, 0 morale | IGN differs on three values (demo vs 1.05). Catholic +30% gold, Independent Orthodox +30% books, Muslim +3 morale confirmed. |
| Change religion needs ≥30% of provinces (IGRO) | – | `ChangeRelNonPaganRealmsNum = 30`, KP −5, 1000 piety + 100 gold per town level | Confirmed. |
| Exotic price | 5000 prepaid (IGRO, POSM); "2000 per time unit for 7" (POSM) | `cost = 5000g`, `importtime = 120000`; `UpkeepExotic = 100` | 5000 confirmed; POSM's running cost does not match 7 × 100 = 700. |
| Urbanisation: +30% population (FAQ/GRY) vs +1..+4 per town tier (IGRO) | – | `params = 130` ("+30% max pop (in %)"); the comment above it keeps the tiered idea | FAQ/GRY confirmed. IGRO's tiers were an earlier design. |
| Training Grounds needed for Peasants (GRY) vs not (MAN) | – | `[militia]` has no `req`; all other units need `training grounds` | Manual confirmed. |
| Number of town levels (12, implied by IGRO) | – | `townlevels.in2` `town1`..`town12` in 4 castle levels | Confirmed. |
| Town Watch House guards 1-4 squads (POSM) | – | `castle_guard_cap_0..3 = 10,20,30,40`; Town Guard squad 20 men | Consistent with 1-4 squads of 10, unproven. |
| Pickler storage +50 (MAN) vs +100 (Castellon/GRY) | – | `foodstoragebonus = 100` | Castellon/GRY confirmed. |
| King Warfare talent: all armies (MAN) vs only when the King leads (GRY) | – | No Warfare parameters in `kingskills.in2` | Not in the data. |
| KP lost for refusing an ally (IGRO: up to 8 at once) | – | `KPDDishonorAlliance = 2` per event, `RelDishonorAlliance = 300` | Several events at once could add up to 8; not verifiable. |
| Plague, famine and random events "not in the game" (notes §10) | – | `questinfo.ini` defines `CQEPlague`, `CQFamine`, `CQGrail`, `CQKillKing`, `CQReligionWar`... with texts | Contradicted: the demo has 13 random events/quests. "Plague" is a diplomatic event about a foreign kingdom. |
| Reunification sets and rewards unknown | – | 16 `unite_*.ini` (§15) | Filled. |

### 17.2 Buildings: manual, GRY and data

Only rows where the guides disagree are listed. Data values come from `buildings`.

| Building | MAN | GRY | Data |
|---|---|---|---|
| Granary | +100 storage | +1 food town, +100 | +1 food town, +100 (GRY) |
| Inn | +1 worker all villages, +1 happiness | +1 worker, +2 happiness | +1 worker town, +2 happiness (GRY) |
| Hostel | +2 workers town, +1 all villages, +1 happiness | +2 workers per village, +3 happiness | +2 workers all villages, +3 happiness (GRY) |
| Tax Collector | −1 happiness | −3 happiness | −1 (MAN) |
| Merchant Guild | +2 gold town, +1 all rural | +2 town, +2 rural | +2 town, +2 all rural (GRY) |
| Church/Mosque | +1 piety town, +1 piety monasteries | +1 book town, +1 piety monasteries | +1 book town, +1 piety monasteries (GRY) |
| Cathedral | +2 piety town, +3 piety monasteries | +2 piety town and monasteries, +3 gold, +10 happiness, +10 siege defence | +2 piety town; +3 piety +3 gold monasteries; +10 happiness; +20 siege defence (mixed; siege value = Castellon) |
| University | +3 books town, +3 all rural | +1 book town, +3 per monastery | +1 book town, +3 books monasteries, produces Illustrated Books (GRY) |
| Silver Mine | −2 happiness | −5 | −2 (MAN) |
| Quarry | −1 happiness | −5 | −2 (neither) |
| Stonemason | +1 worker | +1 worker, +10 siege defence | +1 worker, +10 siege defence (GRY) |
| Sculptors Guild | – | +2 happiness | +2 (GRY) |
| Salt Mine | – | +100 food storage | +100 (GRY) |
| Rigger's Store | – | +2 gold coastal | +2 gold coastal (GRY) |
| Sheep Farm | (copy-paste error) | +1 food farms | +1 food all farms (GRY) |
| Cattle Farm | – | +1 food | +1 food town (GRY) |
| Butcher | +2 food town, +1 farms, +200 | +1 town, +2 farms, +200 | +1 town, +2 farms, +200 (GRY) |
| Stud Farm | – | +1 worker | +1 worker town (GRY) |
| Admiralty | (import) | +5 gold coastal | +5 gold coastal (GRY) |
| Pickler | +2 food town, +50 storage | +3 food coastal, +100 | +3 food coastal, +100 (GRY) |
| Axe Smith | – | +1 worker | +1 worker town (GRY) |
| Stable | needs Granary | no req; +2 workers (Castellon) | needs Granary; no bonus (MAN) |
| Bulwark | – | +20 siege defence | +20 (GRY) |
| Moat | +5 | +20 | +20 (GRY/Castellon) |
| Siege Workshop cost | – | 500 gold / 200 workers (GRY, Castellon) | 3000 gold / 700 workers (demo differs from both) |

### 17.3 Unit stats: Castellon (retail list) vs demo `Units.txt`

31 of 47 rows differ in at least one field. The data mostly agrees on costs and squad sizes. It differs most in ranged chance-to-kill (the demo has much higher ranged values, e.g. Longbowman 140 vs 70, Heavy Crossbowman 150 vs 80) and in a few cavalry prices. Castellon describes the patched retail game, so these differences are a balance pass between the demo and retail, not an error in either.

| unit (notes) | data id | cost gold-food (Castellon / data) | % to kill m-r (Castellon / data CTK) | def | size | walk/run | morale | differs in |
|---|---|---|---|---|---|---|---|---|
| Peasant | `militia` | 50–20 / 50-20 | 20–0 / 20-0 | 0 / 0 | 40 / 40 | 30/60 / 30/60 | −2 / -2 | same |
| Axeman | `axeman` | 100–20 / 100-20 | 50–0 / 50-0 | 0 / 0 | 20 / 20 | 30/60 / 30/60 | −2 / -2 | same |
| Slavonic Axeman | `slav axeman` | 100–20 / 100-20 | 50–0 / 50-0 | 0 / 0 | 30 / 30 | 30/60 / 30/60 | −2 / -2 | same |
| Viking | `viking` | 300–70 / 300-70 | 70–0 / 70-0 | 0 / 0 | 30 / 30 | 30/60 / 30/60 | +3 / +3 | same |
| Varangians | `varangian` | 800–100 / 800-100 | 100–0 / 100-0 | 40 / 20 | 25 / 25 | 30/60 / 30/60 | 0 / 0 | def |
| Akyndji | `akyndjia` | 300–50 / 300-50 | 30–0 / 30-0 | 0 / 0 | 30 / 30 | 30/60 / 30/60 | 0 / 0 | same |
| Spearman | `spearman` | 300–50 / 300-50 | 45–0 / 45-0 | 0 / 0 | 30 / 30 | 30/60 / 30/60 | 0 / 0 | same |
| Desert Spearman | `desert spearman` | 300–50 / 300-50 | 45–0 / 45-0 | 0 / 0 | 30 / 30 | 30/60 / 30/60 | 0 / 0 | same |
| Halberdier | `halberdier` | 500–50 / 500-50 | 55–0 / 55-0 | 20 / 20 | 30 / 30 | 30/60 / 30/60 | 0 / 0 | same |
| Swordsman | `swordsman` | 300–50 / 300-50 | 60–0 / 60-0 | 0 / 0 | 30 / 30 | 30/60 / 30/60 | 0 / 0 | same |
| Saracens | `saracen` | 200–50 / 200-50 | 60–0 / 60-0 | 0 / 0 | 30 / 30 | 30/60 / 30/60 | 0 / 0 | same |
| Highlanders | `highlander` | 300–50 / 300-50 | 80–0 / 70-0 | 0 / 0 | 30 / 30 | 40/70 / 40/60 | 0 / 0 | CTK, speed |
| Heavy Swordsman | `heavy swordsman` | 500–50 / 400-50 | 65–0 / 65-0 | 5 / 5 | 30 / 30 | 30/60 / 30/60 | 0 / 0 | cost |
| Men-at-Arms | `man at arms` | 500–50 / 500-50 | 70–0 / 80-0 | 5 / 5 | 30 / 30 | 30/60 / 30/60 | 0 / 0 | CTK |
| Normans | `norman` | 500–50 / 500-50 | 65–0 / 65-0 | 0 / 0 | 40 / 30 | 30/60 / 30/60 | +3 / 0 | size, morale |
| Roman Infantry | `roman infantry` | 600–70 / 600-70 | 60–0 / 60-0 | 20 / 20 | 40 / 40 | 30/60 / 30/60 | 0 / 0 | same |
| Town Guard | `castle guard` | 0–0 / 0-0 | 120–0 / 120-0 | 0 / 0 | 20 / 20 | 30/60 / 30/60 | 0 / 0 | same |
| Crusader Infantry | `crusader infantry` | 1000–50 / 1000-50 | 120–0 / 120-0 | 10 / 10 | 20 / 20 | 30/60 / 30/60 | +3 / +3 | same |
| Teutonic Knights | `teutonic champion` | 1000–50 / 1000-50 | 140–0 / 120-0 | 60 / 40 | 20 / 20 | 30/60 / 20/50 | +5 / +5 | CTK, def, speed |
| Templar | `templar` | 1000–50 / 1000-50 | 160–0 / 140-0 | 30 / 10 | 20 / 20 | 30/60 / 30/60 | +5 / +3 | CTK, def, morale |
| Janissary | `janissary` | 400–50 / 400-50 | 80–70 / 80-80 | 0 / 0 | 30 / 30 | 40/60 / 40/60 | 0 / 0 | CTK |
| Bowman | `bowman` | 80–20 / 80-20 | 30–35 / 30-40 | 0 / 0 | 20 / 20 | 30/60 / 30/60 | −2 / -2 | CTK |
| Slavonic Bowman | `slav bowman` | 80–20 / 80-20 | 30–35 / 30-50 | 0 / 0 | 30 / 30 | 30/60 / 30/60 | −2 / -2 | CTK |
| Archer | `archer` | 500–50 / 500-50 | 30–60 / 30-80 | 0 / 0 | 20 / 20 | 30/60 / 30/60 | 0 / 0 | CTK |
| Desert Archer | `desert archer` | 500–50 / 500-50 | 30–60 / 30-80 | 0 / 0 | 20 / 20 | 30/60 / -/- | 0 / 0 | CTK, speed |
| Heavy Archer | `heavy archer` | 700–50 / 700-50 | 30–70 / 30-80 | 5 / 5 | 20 / 20 | 30/60 / 30/60 | 0 / 0 | CTK |
| Crossbowman | `crossbowman` | 800–50 / 800-50 | 35–75 / 35-100 | 0 / 0 | 20 / 20 | 30/60 / 30/60 | 0 / 0 | CTK |
| Crusader Crossbowman | `crusader crossbow` | 800–50 / 800-50 | 35–100 / 35-150 | 20 / 20 | 20 / 20 | 30/60 / 30/60 | +3 / 0 | CTK, morale |
| Heavy Crossbowman | `heavy crossbow` | 800–50 / 800-50 | 35–80 / 35-150 | 20 / 20 | 20 / 20 | 30/60 / 30/60 | 0 / 0 | CTK |
| Longbowman | `longbowman` | 1000–50 / 1000-50 | 30–70 / 30-140 | 0 / 0 | 20 / 20 | 30/60 / 30/60 | 0 / 0 | CTK |
| Horse Archer | `horse archer` | 900–100 / 900-100 | 80–60 / 80-60 | 0 / 0 | 15 / 15 | 70/120 / 70/120 | 0 / 0 | same |
| Steppe Cavalry | `steppe cavalry` | 800–100 / 800-100 | 120–70 / 120-80 | 0 / 0 | 20 / 20 | 70/140 / 70/120 | 0 / 0 | CTK, speed |
| Mongolian Cavalry | `mongol` | 600–100 / 600-100 | 100–75 / 100-100 | 0 / 0 | 20 / 20 | 70/140 / 70/120 | 0 / 0 | CTK, speed |
| Camel Rider | `camel rider` | 700–70 / 700-70 | 80–0 / 80-0 | 0 / 0 | 15 / 20 | 60/110 / 60/100 | 0 / 0 | size, speed |
| Light Cavalry | `cavalry` | 800–100 / 1000-100 | 120–0 / 120-0 | 0 / 0 | 15 / 15 | 70/120 / 70/120 | 0 / 0 | cost |
| Desert Cavalry | `desert cavalry` | 700–100 / 1000-100 | 120–0 / 120-0 | 0 / 0 | 20 / 15 | 70/140 / -/- | 0 / 0 | cost, size, speed |
| Hobilars | `hobilar` | 800–70 / 800-70 | 140–0 / 140-0 | 0 / 0 | 15 / 15 | 70/120 / 70/120 | 0 / 0 | same |
| Mameluks | `mameluk` | 500–50 / 500-50 | 140–0 / 120-0 | 20 / 0 | 15 / 20 | 70/120 / 70/120 | 0 / 0 | CTK, def, size |
| Jinetes | `jinetes` | 900–70 / 700-70 | 140–0 / 140-0 | 0 / 0 | 15 / 15 | 70/120 / 70/120 | 0 / 0 | cost |
| Pronoias | `pronoi` | 900–70 / 800-70 | 150–0 / 150-0 | 0 / 0 | 15 / 15 | 70/120 / -/- | 0 / 0 | cost, speed |
| Spahis | `spahia` | 800–200 / 1200-200 | 160–0 / 160-0 | 20 / 20 | 15 / 20 | 70/120 / 70/120 | 0 / 0 | cost, size |
| Boyar | `boyar` | 1200–100 / 1500-100 | 170–0 / 170-0 | 20 / 20 | 15 / 15 | 70/120 / 70/120 | 0 / 0 | cost |
| Ghulam Cavalry | `ghulam cavalry` | 1000–200 / 1200-200 | 200–0 / 180-0 | 20 / 20 | 10 / 10 | 70/120 / 70/120 | 0 / 0 | cost, CTK |
| Cataphract | `cataphract` | 1500–200 / 1800-200 | 240–0 / 250-0 | 30 / 30 | 10 / 10 | 60/110 / 60/100 | 0 / 0 | cost, CTK, speed |
| Feudal Knights | `feudal knight` | 1800–150 / 2000-150 | 220–0 / 220-0 | 50 / 50 | 10 / 10 | 70/120 / 70/120 | +3 / +3 | cost |
| Crusader Cavalry | `crusader cavalry` | 2000–150 / 2000-150 | 240–0 / 240-0 | 30 / 50 | 15 / 15 | 70/120 / 70/120 | +3 / +3 | def |
| Knights (Marshal's guard) | `knight` | 0–0 / 0-0 | 250–0 / 250-0 | 30 / 30 | 10 / 10 | 70/120 / 70/120 | +5 / +5 | same |

### 17.4 Facts in the data that the notes list as gaps

- Marshal XP per level (`MXPBase = 500`, `MXPInc = 250`) and battle XP awards (`Experience*`).
- Squad veterancy thresholds (5,000 / 15,000 / 30,000 / 50,000).
- Governor tables (§8.4); IGN's "(?)" on the Cleric's +20 happiness at 4★ is confirmed by `Cleric4Happiness = 20`.
- Kingdom Power penalties per action (§12.2) and KP raise cost components.
- Wonder caps of 5 (`CathCount`, `MerchCount`, `UnivCount`).
- Rebel spawn tables and caps (§11.3).
- Vote weights (§13).
- Excommunication and crusade scores (§10.3).
- The real period mapping. Internal `1000` is the High period, so the demo uses `kingdoms_1000.ini`.

---

## 18. Not in the demo data

These were searched for and are not present in plain-text form in `Defs/`, `Texts/`, `Maps/`, `Scripts/` or `Tutorial/`:

- **Formulas.** Only constants and designer comments exist; the formulas are in the packed executable. This covers how CTK and defence produce a kill, the trade income formula, tax collection, Kingdom Power gold, and the pass from happiness to rebellion risk.
- **Economy tick length** (GRY's 5 s). Rush-build price. Demolition refund. Vassal tribute percentage (manual: 50%). Food consumption per squad other than `ArmyEatTime`/`ArmyMaxFood`.
- **Court size of 9 knights**, the army limit of 9 squads + 4 siege engines, and the 6 garrison slots per town.
- **Infiltration chance** when the target hires a knight; princess/queen espionage bonus; torture KP cost.
- **Province features per province.** Possibly in the binary `Maps/Europe/map/realms.dt`, not decoded here.
- **Stat effect of each veterancy level**; the unit stamina column (`STMNA`) is empty.
- **AI income multipliers** by difficulty and the AI's home-defence bonus (IGN).
- **King personalities' numbers** (Ruthless, Honourable...); King talents other than Economy have no parameters.
- **Victory and scoring.** Total-conquest victory, minor victory and the score screen have only texts.
- **Mongol/Golden Horde invasion scripts.** The Golden Horde is an ordinary kingdom in the High and Late start files.
- **Kingdoms outside the demo.** All three start periods and all kingdoms ship in the data, but the demo UI allows only Scotland and Bohemia in the High period. Many unit name strings in `Texts/_DEV_/units.ini` are empty in the demo; `Texts/help/ui_help;01unitdescr.ini` has them.
