# Knights of Honor demo: map of the game data

This folder documents the game-data files of the **Knights of Honor demo** (Black Sea Studios, 2004). The data was extracted from the official English demo (`Readme.txt`: "Playable DEMO Documentation, Version 1.06b, 13/09/04"). The demo lets you play only Scotland or Bohemia in the High Medieval period (`Texts/newsf/demo.ini`, key `playeurope_trailer`).

- Input: `extracted/demo/` (unpacked from the demo's `packs/*.pak`). These docs never modify it.
- [`mechanics_from_data.md`](mechanics_from_data.md): the mechanics and numbers, system by system, with file and key citations, plus "Guides vs data".
- [`json/`](json/): machine-readable dumps, produced by [`../../tools/defs_to_json.py`](../../tools/defs_to_json.py).

A path written as `Defs/...`, `Texts/...` or `Maps/...` is relative to `extracted/demo/`.

---

## 1. Top-level folders

| Folder | Files | What it holds |
|---|---|---|
| `Defs/` | 1,579 | All rules and object definitions: economy, units, knights, spies, religion, AI, UI layouts and graphics objects. See §2. |
| `Texts/` | 536 | English strings: names, tooltips and descriptions, keyed by the ids used in `Defs/`. Mixed UTF-16LE (BOM) and ASCII/cp1252 files. See §4. |
| `Maps/Europe/` | 241 | The campaign map: provinces (`realms.ini`), kingdoms per start period (`kingdoms_<period>.ini`), vassals, rural zones, royal families (`kings/`), knight name pools (`knights/`), per-province recruitable units (`TrainUnits.txt`) and binary terrain (`*.dt`). |
| `Maps/Multiplayer/old town demo`, `Maps/Templates/field 1`, `Maps/Temps/otto` | – | A multiplayer town map, a battle-field template and a test map. |
| `Scripts/` | 70 `.s` + 8 in `Old/` | C-like behaviour scripts (`module x; void main(...)`) for AI and animation: army actions (`a_*.s`), squad states (`sq_*.s`), unit animations (`u_*.s`) and townsfolk/animals (`farmer.s`, `villager.s`...). They call engine functions (for example `pArmy->ExecuteAction(AC_AI_BUY_FOOD, h)` in `a_buy_food.s`) and contain no balance numbers. `Scripts/Old/` holds older AI loops (`k_strategy.s` re-plans every 5000 ms). |
| `Tutorial/` | 70 | Tutorial chapter definitions (`chapterdefs/`), a small Ireland map (`maps/Ireland`, period 800) and tutorial defs. The tutorial *text* is in `Texts/tutorial/`. |
| `Images/`, `Sounds/`, `Voice/`, `Fonts/`, `Movies/`, `EndScreens/` | – | Assets referenced by path from the defs (`.bmp`, `.rle`, `.img`, `.ogg`/`.wav`, `.bik`). |

The game executable (`KoHDemo.exe`, outside `extracted/`) is packed: its strings show no file names. So which of two competing def files the engine reads cannot be proved from the binary. Where the data contains duplicates, these docs mark the copy that `Texts/` and `Images/` actually support as **live** and the other as **legacy**, and say why.

---

## 2. What each `Defs/` file or folder controls

### 2.1 Rules and balance (the files that matter for mechanics)

| File | Controls | JSON |
|---|---|---|
| `Defs/Misc/econst.in2` `[constants]` | The main constants table: trade weights, relationship deltas, governor bonuses per star, happiness scale, population, army food, knight hire and upkeep, Kingdom Power cost and penalties, marshal XP, tax rates, treaty timers, squad experience, kingdom-strength ("power") for rankings and elections, conversion, Jihad, Orthodox independence, change of religion, Catholic donations, voting weights, excommunication and crusade triggers. | `constants.json` → `econst` |
| `Defs/Misc/relation.ini` `[constants]` | A second, different set of the `Rel*` relationship constants. Which copy the engine uses is not provable (see mechanics §10). | `constants.json` → `relation_ini` |
| `Defs/Misc/inflation.in2` | Inflation: income → target treasury cap, and % of cap → inflation %. | `constants.json` → `inflation` |
| `Defs/Misc/morale.in2`, `Defs/Misc/morale.csv` | Battle morale scale (0-10, retreat at 4) and morale events (min/max/cap/duration). `Defs/Misc/-morale.csv` is a variant with stronger values; the leading `-` suggests a disabled copy. | `constants.json` → `morale*` |
| `Defs/Misc/claim.in2` | Outcome table for land claims (AI claims on the player and player claims on the AI): chance and relation/war results. | `diplomacy.json` |
| `Defs/Misc/personalities.in2` | AI ruler personalities `default`/`evil`/`good`: Pacifism, Diplomacy, Expansionism, Espionage, Humanism, Honor, Greed, Arrogance (0-100), valuation weights and "tongue" (tone) thresholds. | `skills.json` → `ai_personalities` |
| `Defs/Misc/uiconst.in2`, `zonetypes.ini`, `particles.in2`, `conv_layout.in2` | UI timer, rural-zone decoration density, weather particles, conversation layout. | – |
| `Defs/economy/buildings.in2` | All 68 town buildings: cost, prerequisites, upgrade (`override`), product, bonuses, siege values, religion. Grouped by `;castle Level N` comments. | `buildings.json` |
| `Defs/economy/townlevels.in2` | 12 town levels (`town1`..`town12`): cost in food and gold, base production. | `buildings.json` → `town_levels` |
| `Defs/economy/units.in2` | Building and good prerequisites for each recruitable unit. | `units.json` → `economy_units_in2_req` |
| `Defs/economy/valuables.in2`, `exotics.in2`, `assets.in2`, `advantages.in2` | The 19 trade goods, 7 exotic goods (5000 gold, 120000 ms import), 8 province features, and the 10 Kingdom Advantages with their goods and parameters. **Live** (match `Texts/economy/*` and the `Images/Screens/PlayWnd/economy/icons/*` icons). | `goods.json`, `advantages.json` |
| `Defs/economy/town templates.ini` | Starting town presets (`misery`, `small poor`, `small good`, `medium`) and named presets (Rome, Thrace, Paris...). | `buildings.json` → `town_templates` |
| `Defs/economy/ai_build.in2` | AI build order lists: `[army]` (5 levels), `[fortifications]` (3 levels), `[development]` ("UNUSED AT PRESENT"). | `buildings.json` → `ai_build_lists` |
| `Defs/economy/BALANCE 1 - ask Veso.in2` | An older copy of `buildings.in2` (`harbor_bonus` spellings, no `[grand mosque]`). Legacy. | `buildings.json` → `balance_copy` |
| `Defs/economy/tm.in2` | An abandoned "manufactures" design (smelter, iron, tools, swords, frames, icons, candles...). No `Texts/` strings use its ids. Legacy. | `buildings.json` → `legacy_manufactures_tm_in2` |
| `Defs/Misc/advantages.in2`, `valuables.in2`, `exotics.in2`, `assets.in2`, `perks.in2`, `religion.in2` | An older design: 12 advantages (Royal Nobility, Iron Fist, Tree of Life...), 16 goods (copper, tin, herbs, sulphur...), "perks" (beautiful, fat, greedy...), and Pope "miracles" (crusade, summit, saint...). Their icon folders (`Images/Screens/PlayWnd/advantages/*_icons/`) do not exist and no `Texts/` string uses their ids. Legacy. | `advantages.json` → `legacy_misc_advantages`; `goods.json` → `legacy_misc_design`; `religion.json` |
| `Defs/Knights/skills.in2` | The 23 Marshal skills (parameters per level) plus `[common]` `fame`/`governor` triples. | `skills.json` |
| `Defs/Knights/kingskills.in2` | The 5 King talents; only `[economy]` has parameters. | `skills.json` → `king_skills` |
| `Defs/Knights/educatecosts.in2` | Book cost of each education level per profession (all 1000). | `skills.json` → `education_costs_books` |
| `Defs/Knights/spies.ini` | **Live** spy actions: caught chance, success formula, AI weights. Ids match `Defs/Knights/menu.in2` and `Texts/spy/*.ini`. | `spies.json` → `actions` |
| `Defs/Knights/menu.in2` | Which orders each knight profession has, and which spy actions are available per host profession (`spy_marshal`, `spy_trader`...). | `skills.json` → `knight_menus` |
| `Defs/Knights/popes.ini` | Pope name pool. | `religion.json` |
| `Defs/Knights/def_names.in2`, `def_rgn.in2`/`.ini` | Fallback knight names and region table. | – |
| `Defs/Spies/*.in2` | An older spy design (bribe, counterspy, protect treasury, spy skills `spy_thief`/`spy_assassin`...). Not referenced by `menu.in2` or `Texts/`. Legacy. | `spies.json` → `legacy_defs_spies` |
| `Defs/Happiness/hconst.in2` | Province happiness factors (war exhaustion, plunder, battles, nostalgia, tax rate, war tax, religion, dynasty events, Kingdom Power). Everything after the `;----------------------obsolete` comment is an older block. | `happiness_rebels.json` |
| `Defs/Rebels/rconst.in2` | Rebels and loyalists: spawn tables, caps, experience, AI thresholds, rebellion-risk caps. | `happiness_rebels.json` → `rebels` |
| `Defs/religion/modifiers.in2` | Gold/books/piety % and morale per religion state. | `religion.json` → `modifiers` |
| `Defs/Quests/questinfo.ini`, `unite_*.ini` | Random event/quest timers and rewards; the 16 "unite" events that rename kingdoms. | `quests.json` |
| `Defs/difficulty.in2` | AI tick rates, invasion sizes and caps per difficulty (easy/normal/hard). | `constants.json` → `difficulty` |
| `Defs/globals.in2` | Engine globals: structure fire, castle-guard caps per castle level, workers per field/quarry, trader spawn, plunder radius/time, realm population levels, AI exotic threshold. | `constants.json` → `globals` |
| `Defs/defs.in2` | `[files]`: the glob list of object-definition files the engine loads (`defs/units/military/*.unit`, `defs/structures/houses/*.house`...). | `constants.json` → `defs_in2_file_globs` |
| `Defs/Units/Military/Units.txt` | The unit balance sheet (tab-separated export of `Units.xls`): HP, defence, chance-to-kill, damage, attrition, squad size, gold, food, XP cost, multiplayer cost, range, speeds, morale, requirements, engineering level. The only place with unit combat numbers. | `units.json` → `design_table` |
| `Defs/Units/Military/army_units.in2` | Unit slot table (`[unit_N]`, ids hard-coded in the engine's `army.h`): type id, label, men added (`add`), an older cost and an older `require` category (barracks/archery/stable/workshop). | `units.json` → `army_units_in2` |
| `Defs/Units/Military/*.unit` | One object per unit: class, flags (`mounted`, `archer`, `spear`, `siege`, `nomorale`, `hashealth`), ranged min/max range and projectile, battle position, sprites and sounds. | `units.json` → `unit_file` |
| `Defs/Units/Military/bonuses.ini` | Unit groups (set algebra) and the rock-paper-scissors bonuses (`[SPEAR] Cavalry = 100m`). | `units.json` → `unit_groups`, `bonuses` |
| `Defs/Units/Military/mp_metagroups.ini`, `mp_metagroupsdemo.ini` | Multiplayer army-picker culture groups; the demo restricts MP to the `Demo` group. | `units.json` → `mp_groups` |
| `Defs/Units/Civilian/*.unit`, `*.social` | Townsfolk, animals, traders, ships, social animations. | – |
| `Defs/Structures/` | Buildings as map objects: castles (`Castle/wcastle1-5.house`), rural zones (`Zones/{euro,arab,others}/*.house` with `produce_res`), houses, extensions, staging. `Structure Price.txt` and `Zone Price.txt` are design notes in an older resource notation. | – |
| `Maps/Europe/map/*.ini` | Provinces, start kingdoms per period, vassals, religion and climate overrides, development levels, difficulty by province count, rural zones, towns. | `kingdoms_provinces.json` |
| `Maps/Europe/map/TrainUnits.txt` | Which units each kingdom culture and province culture can recruit, and province owners per period. | `units.json` → `train_units` |
| `Maps/Europe/kings/<kingdom>;<period>.txt` | Starting royal families (names, ages, starting skills `s_1`, `s_k`). | `skills.json` → `royal_families_by_period` |

### 2.2 Presentation and engine objects (summarised only)

| Folder | Content |
|---|---|
| `Defs/Screens/` (254 `.in2`) | Window layouts: `PlayWnd/` (161 in-game windows: `Election.in2`, `ElectionClaim.in2`, `buildings.in2`, `audience_dlg.in2`, `SpyParam_*.in2`...), `MapEdit/`, `Multiplayer/`, `ObjProps/`, `Dialogs/`, `Login/`... Each is a tree of `[window]`/`[child_N]` blocks with `class` (`CHolderWnd`, `CBListBox`...), `wndrectwh`, `font`, `style`, `id`. `apprects.in2` sets the 1024×768 screen rects. Useful facts: the election window has 2 candidate slots and 5 elector slots (`elector_1`..`elector_5`), while the claim window has 7 (`elector_1`..`elector_7`). |
| `Defs/Menus/` (19 `.menu`) | Right-click command menus for map objects (`army.menu`, `squad.menu`, `wall_gate.menu`, `trebuchet.menu`...). |
| `Defs/Ground`, `Trees`, `Terrain`, `Air`, `Fire`, `Smoke`, `PathArrows`, `PathArrows2`, `Sounds` | Map decoration and effects: ground objects and graves, camps/forts (`camp.def`, `fort.def`), projectiles (`Air/archer_projectile.def`: `lPixPerSec = 350`), tree and bush sprites, terrain textures, weather, fire, smoke, path arrows, sound channels and music folders. |

---

## 3. Def file syntax

All def files are plain text, CRLF, ASCII or cp1252. One grammar covers `.in2`, `.ini`, `.def`, `.unit`, `.house`, `.menu`, `.ext`, `.pass` and the rest:

```
; a comment line                       (also: text after " ;" on a line)
[section]                              opens a section
key = value                            key/value; keys may contain spaces ("Pacifism     = 50", "5000 = 150000")
key = 1, 2, 3                          lists are comma-separated
bare line                              a list item (popes.ini [names], def_names.in2 [male])
[/section]                             optional explicit close
```

- **Sections without a close tag** end at the next `[header]`. Examples: `buildings.in2`, `econst.in2`, `kingdoms_<period>.ini`.
- **Sections with `[/name]`** nest. Examples: `claim.in2` `[ai_claims] [war] [ai_no] ... [/ai_no] ... [/war] [/ai_claims]`, every `.unit`/`.house` `[object] [icons] ... [/icons] ... [/object]`, and `realms.ini` `[1] [castle] [army] [squad 0]`.
- **Comments.** A `;` at the start of a line, or ` ;` after a value (`stance = 1    ; 0 - peace, 1 - war, ...`), starts a comment. A `;` glued to text is not a comment but a text reference: `name = units;swordsman`, `desc = buildings;%s_desc`.
- **Comments carry information.** The designers documented formulas in comments: `spies.ini` ("num_marshals * a1 + all_stars * a2 + king_skill * a3"), `econst.in2` (governor tables), `advantages.in2` (what each param means), `skills.in2`. `buildings.in2` and `townlevels.in2` group sections under `;castle Level 1..4` comment headers; `defs_to_json.py` keeps that as `castle_level`.
- **Numbers with a unit letter** give resource amounts: `cost = 200s, 300g`, `base_bonus = 1f, 1a, 1s, 1g`, unit `cost = 50g 20f`, `TDBBPrice = 5000g`, `TDHWPrice = 2000m`. The letters are `g` gold, `f` food, `s` workers ("serfs"; the engine says `SurfCost`, `worldviewbottom_ri_surfs`), `a` piety, `w` books, `m` fame (`hconst.in2` comment ";m = fame"). The data never spells out `a` = piety and `w` = books. They are inferred: Church `monasteries_bonus = 1a` is "+1 piety in monasteries" in every guide, and Library `base_bonus = 1w` is "+1 book". The `s` = workers reading matches all 66 worker costs that the Polish GRY guide lists.
- **Unit-bonus letters** in `bonuses.ini`: `100m` = +100% melee, `-50r` = −50% ranged.
- **Times** are milliseconds unless a comment says otherwise (`importtime = 120000`, `NonAggressionTime = 600000`). `questinfo.ini` uses minutes ("spawn_time ... (in minutes)").
- **CSV/TSV.** `Defs/Misc/morale.csv` is comma-separated with a header. `Units.txt` and `TrainUnits.txt` are tab-separated spreadsheet exports (`Units.xls`, `TrainUnits.xls` sit next to them); `TrainUnits.txt` has quoted cells and several sub-tables stacked vertically.

### 3.1 Includes, references and inheritance

There is no `#include`. Files are linked in these ways:

| Mechanism | Where | Meaning |
|---|---|---|
| File globs | `Defs/defs.in2` `[files]` | The engine loads every object def matching these globs (`defs/units/military/*.unit`, `defs/structures/zones/euro/*.house`...). The rule files (`econst.in2`, `buildings.in2`...) are not in the list; the engine opens them by name. |
| `[format]` templates | top of `buildings.in2`, `valuables.in2`, `advantages.in2`, `religion/modifiers.in2`... | `%s` is replaced by the section id to find the icon and text: `icon = images/screens/PlayWnd/economy/icons/buildings/%s.bmp`, `iconl` (large), `icons` (small), `worldicon`, `desc = buildings;%s_desc`, `descs = buildings;%s` (short name). Example: `[granary]` → `Images/Screens/PlayWnd/economy/icons/buildings/granary.bmp`, `granary_l.bmp`, `granary_s.rle`, and string `buildings;granary` = "Granary". |
| `req =` | buildings, units, advantages, exotics | Prerequisites. One flat namespace: a building id (`toolsmith`), a province feature (`fertile soil`), a trade good (`horses`) or an exotic (`silk`). |
| `override =` | buildings, town levels | Upgrade: the new building replaces the named one in the same slot (`[hostel] override = inn`, `[town5] override = town4`). |
| `produce =` | buildings | The trade good this building gives the kingdom (`[winery] produce = wine`). |
| `def_id =`, `choice_N =` | `army_units.in2` | Links a unit slot to a `.unit` object id (`choice_0 = knight1 ... choice_4 = king`). |
| `name = table;key`, `label = table;key` | `.unit`, `.house`, `army_units.in2`, `personalities.in2` | A string reference into `Texts/`. |
| `template =` | `town templates.ini` (`template = small good, medium, medium`), castles (`template = castle assault`, a battle-map template) | Composition: a preset built from other presets. The zone `.house` files carry it only commented out (`;  template = zone;village`). |
| `usedef = 1` | `Defs/Menus/*.menu` | A menu item uses the default definition. |
| Set algebra | `bonuses.ini` `[groups]` | `InfMelee = MELEE * INFANTRY` (intersection), `Cavalry = MOUNTED - Knights` (difference), comma = union. Built-in groups: ALL, MELEE, RANGED, MOUNTED, INFANTRY, SIEGE, SWORD, SPEAR, ARROW, STONE, HEALTH, NOHEALTH, NOATTACK. Pseudo targets: BUILDINGS, FORT, SHIP, ATTRITION. |
| Section names as ids | everywhere | The section header is the id: `[taxcollector's office]`, `[great cathedral]`. Ids may contain spaces and apostrophes. Spelling is not always consistent: the quest files write `Ortodox`, `othodox`, `orthodox` and `Catholic`/`catholic`, so the engine either matches loosely or some of those conditions never fire. |

---

## 4. How ids link to `Texts/` and `Images/`

**String tables.** A text table is named after its file, minus extension and minus anything after `;`. So `Texts/economy/buildings.ini`, `Texts/economy/buildings;2.ini` and `Texts/newsf/buildings;3.ini` all add to table `buildings`. `Texts/settings.ini` `[dirs]` lists the folders in load order: `_DEV_, diplomacy, economy, help, knights, map, msg, objects, sys, ui, rebels, religion, spy, quests, Historical Maps, tutorial, new, newsf`. `newsf` ("new strings") comes last. `defs_to_json.py` lets a later file override an earlier one; that the engine does the same is an assumption. The texts version is `texts = 4.00.UK`.

Three text formats are used:

| Format | Example | Notes |
|---|---|---|
| `[key]` + `1 = text` | `Texts/economy/buildings.ini`: `[granary]` / `1 = Granary`, `[granary_desc]` / `1 = The %1Granary% ...` | Most `.ini`. Some keys have variants `2 =`, `3 =`. |
| `[key]` + raw lines | `Texts/_DEV_/houses.txt`: `[farm]` / `Farm` | Most `.txt`. |
| TSV with header | `Texts/knights/skills.tsv`: `key base small`; `Texts/map/eu_realms.tsv`: `key base ish anish gen` | The `base` column is the display name; other columns are grammatical forms (adjective `ish`, genitive `gen`). |

Markup inside strings: `%1...%`/`%4...%` are colour codes, `@@` is a line break, `&` marks a hotkey letter, `<P1>`..`<P7>` are filled from a def's `params` (`Texts/knights/skillsdescr.ini` uses them for the Marshal skill parameters), and `<KINGDOM>`, `<TITLE:cap>`, `<REALM>` are runtime variables.

**Where the names of each id live**

| Id kind | Def | Text table (file) |
|---|---|---|
| Buildings | `economy/buildings.in2` | `buildings` (`Texts/economy/buildings*.ini`, `Texts/newsf/buildings;3.ini`) |
| Trade goods / exotics / features | `economy/valuables|exotics|assets.in2` | `valuables` (`.tsv`), `valuablesdesc`, `exotics` (`.tsv`), `exoticsdesc`, `assets` |
| Advantages | `economy/advantages.in2` | `advantages` |
| Units | `.unit` `name = units;<id>` | `units` (`Texts/_DEV_/units.ini`; in the demo many entries are empty, `knight guard` is "BUG") and `ui_help` (`Texts/help/ui_help;01unitdescr.ini`, complete). `defs_to_json.py` prefers `ui_help`. |
| Marshal skills | `Knights/skills.in2` | `skills` (`.tsv`), `skillsdescr` (tooltips with `<P1>`..) |
| King talents | `Knights/kingskills.in2` | `king_info` (`ks_1`..`ks_5`) |
| Spy actions | `Knights/spies.ini` | `ui_help` (`Texts/help/ui_help;03RoyalCourt.ini`, `ui_help;19WORKFILE.ini`), message texts in `Texts/spy/<action>.ini` |
| Knight professions | `econst.in2` (`Farmer`, `Trader`...) | `titles`: farmer = Landlord, trader = Merchant, builder = Builder |
| Religions | `religion/modifiers.in2` | `relig` (`.tsv`); ids `orthodox`, `catholic`, `muslim`, `pagan`, `orthodox_dependent`, `orthodox_independent`, `catholic_excommunicated` |
| Provinces, kingdoms | `Maps/Europe/map/realms.ini`, `kingdoms_<period>.ini` | `eu_realms` (`.tsv`, both kingdom and province names), `eu_towns`, `eu_kingdomdescr` |
| Happiness factors | `Happiness/hconst.in2` | `happiness` (`wndtxt0101` "Exhausted by War" ... `wndtxt0701` "Kingdom Power") |
| Start periods | file suffix `800`/`1000`/`1200` | `ui_help` `euromapwnd_800/1000/1200` = Early/High/Late Medieval; `start_europe` `map_title_0..2` = around 1000/1200/1350 AD |

The period ids are a trap: the internal file suffixes **800, 1000 and 1200 are the Early (c. 1000 AD), High (c. 1200 AD) and Late (c. 1350 AD) periods**. The demo's High period is therefore `kingdoms_1000.ini` and `kings/<kingdom>;1000.txt`, not the `1200` files.

**Images.** Paths are built from the `[format]` templates (§3.1). Variants are suffixes: `_l` large, `_s` small, `_w` world-map, `_sw` small world. `.rle` and `.img` are the engine's own sprite formats; `.bmp` is standard. Unit sprites are named in each `.unit` `[images]` block (`images/units/swordsman/swordsman_Walk.img`).

---

## 5. The JSON dumps

Produced by:

```
python3 -I tools/defs_to_json.py extracted/demo            # writes docs/data/json/
python3 -I tools/defs_to_json.py extracted/demo --out DIR  # elsewhere
```

The script uses only the standard library, opens input files as text, and never imports or runs anything from the extracted folder. It keeps values as written, converts numbers and `200s, 300g` amounts, and adds a `_source` (file and section) to each record.

| File | Content |
|---|---|
| `constants.json` | `econst` (every key of `econst.in2`), `relation_ini`, `inflation`, `globals`, `difficulty`, `morale`, `morale_events_live` (`morale.csv`) and `morale_events_alt_dash_file` (`-morale.csv`), `defs_in2_file_globs`, `uiconst`, `spies_general_legacy`. |
| `buildings.json` | 68 buildings (`id`, in-game `name`, `description`, `castle_level`, `cost`, `requires_buildings`/`requires_feature`/`requires_good`, `upgrade_of`, `upgrades_to`, `allows`, `produces_good`, `bonus` by location, `happiness`, `food_storage`, `siege_defence`, `siege_attrition`, `religion`, `unlocks_units`), `town_levels`, `town_templates`, `ai_build_lists`, legacy `tm.in2`, and the BALANCE-copy diff. |
| `units.json` | Units merged from `Units.txt` (`design_table`), `army_units.in2`, `economy/units.in2` (via an alias table for differing ids: `steppe horseman`→`steppe cavalry`, `sipahi`→`spahia`, `pronoi cavalry`→`pronoi`), `.unit` flags, culture lists and MP groups; `bonuses`, `unit_groups`, `train_units` (TrainUnits.txt parsed into `kingdom_cultures`, `province_cultures`, `kingdoms`, `provinces`). |
| `goods.json` | 19 trade goods (producer building, advantages that need them), 7 exotics, 8 province features (buildings they enable), legacy `Defs/Misc` lists. |
| `advantages.json` | 10 live advantages with goods, params, designer comment and tooltip; the 12 legacy ones. |
| `skills.json` | 23 Marshal skills (params, tooltip template, designer comment), `[common]`, King talents, education costs, King personality names, legacy perks, AI personalities, knight command menus, starting royal families for every kingdom and period. |
| `spies.json` | 20 live spy actions (constants, formula comments, display name, tooltip, host professions); the legacy `Defs/Spies` actions. |
| `religion.json` | Religion modifiers, legacy Pope "miracles", Pope names. |
| `diplomacy.json` | `claim.in2` as a tree. |
| `quests.json` | Quest/event timers (`questinfo.ini`) and the 16 unite events. |
| `happiness_rebels.json` | `hconst.in2` live and obsolete blocks, factor names, `rconst.in2`. |
| `kingdoms_provinces.json` | 168 provinces (`realms`: castle level, garrison, town, climate, religion override, zone counts); for each period `800`/`1000`/`1200` the kingdoms (capital, religion, provinces), start relations summary, non-default relation pairs and vassals; `period_labels`, `demo_period_key` = `"1000"`; `devlevels`; map and difficulty ini. |
| `texts_index.json` | Every text table name with its entry count (452 tables, 8,202 entries). |

### Known parsing limits
- `Units.txt` is read by column position. Empty cells stay `null`. `ATTRN` and `RANGE` hold pairs (`200,100`). `castle guard` has the literal value `n` in `ATTRN`.
- `TrainUnits.txt` is a hand-edited sheet. A few rows are shifted (for example `"B" "Sicily"` and `"Normandy" "cavalry" "axeman" "norman"`); they are kept with their `row_tag`.
- Rural `zones.ini` lists the zone objects placed by the map editor. The demo may re-roll zone types and levels at game start from `devlevels.ini`; that is not modelled.
