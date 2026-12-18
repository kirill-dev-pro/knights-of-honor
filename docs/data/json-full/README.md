# `json-full/`: Knights of Honor 1.05 (Russian retail) as JSON

These tables are the full game counterpart of [`../json/`](../json/), which holds the English demo 1.06b.

- **Input:** `extracted/full/`, the vanilla packs only. The installer's loose `defs/` folders are mods and are not included; see [`reports/full-vs-demo.md`](../../../reports/full-vs-demo.md) §2.4.
- **Generator:** [`tools/defs_to_json.py`](../../../tools/defs_to_json.py) with the same code path as the demo.
- **Layout:** the same 13 tables, file names and structure as `json/`, so loaders can switch folders. There is one extra file, `names_en_ru.json`.
- **Patch notes:** the full list of value changes is in [`reports/full-vs-demo.md`](../../../reports/full-vs-demo.md) §4. That report also covers which numbers the patch changed and what that means for the open questions.

```sh
python3 -I tools/defs_to_json.py extracted/full --out docs/data/json-full
python3 -I tools/names_en_ru.py extracted/demo extracted/full \
    --report "reports/Разбор Knights of Honor.md" --md-out reports/full-vs-demo/names-ru-check.md
```

## What differs from `json/`

**Strings are Russian.**
- Every `name`, `display_name` and text lookup comes from the Russian `Texts/`.
- Most text files are UTF-16LE. The 8-bit ones (29 in `Texts/`, 3 `.unit` files) are cp1251, not the demo's cp1252.
- The generator picks the encoding from `Texts/settings.ini` (`texts = 5.00.RUS`). Override it with `--encoding`.

**`constants.json`:**
- `relation_ini` is `{"_source": "Defs/Misc/relation.ini [constants]", "_absent": true}`. Patch 1.05 no longer ships `relation.ini`, so `econst` is the only live set of `Rel*` constants.
- `econst` has 425 keys instead of 388:
  - new keys include `GoldBase`, `TraderBonusPerLevel`, `ExoticUpkeep1..7Plus`, `TPKS0..3`, `KDRel*`, and the multiplayer `MP*` cost tables;
  - `GoldPerValuable` and `GoldPerExotic` are commented out in the source, so they are missing here.
- `difficulty` has 44 keys per level instead of 7: AI income multipliers (`ai_income_modifier` 100/125/150), the hidden defence bonus for the top five AI nations, the `player_threat_*` keys and about 30 AI army weights.
- `globals` gains six AI court caps (`max_*_count`).

**`kingdoms_provinces.json`:** `demo_period_key` and `demo_playable_kingdoms` are `null`. The full game has no `Texts/newsf/demo.ini` restriction. Provinces (168) and kingdoms (50/57/69) are identical to the demo.

**`units.json`:**
- `mp_groups` lost the demo-only `mp_metagroupsdemo.ini`;
- `unit_groups` gains `Camel`, the camel rider bonus group;
- the unit set is the same 70 records, but many values differ (1.05 ranged CTK, siege HP, gold costs, forest `SPECIAL` modifiers).

**`texts_index.json`** lists 455 tables instead of 452:
- added `patch01`, `localformats`, `cwarfare_camp`, `open_town_gate` and renamed help articles;
- removed `demo` and `_DEV_/units`.

**Other tables:** `buildings`, `goods`, `skills`, `religion`, `advantages`, `quests`, `spies`, `diplomacy` and `happiness_rebels` have the same keys as the demo. Some values differ: building costs and happiness, exotic cost and import time, the king's economy talent, `ballistics_m`, and the Orthodox and pagan modifiers.

## `names_en_ru.json`

This file pairs English (demo) and Russian (1.05) names by game id. It is built by [`tools/names_en_ru.py`](../../../tools/names_en_ru.py).

| Category | Entries |
|---|---:|
| Buildings | 68 |
| Units | 70 |
| Marshal skills | 23 |
| King talents | 5 |
| Goods | 19 |
| Exotic goods | 7 |
| Province features | 8 |
| Kingdom advantages | 10 |
| Spy actions | 20 |
| Religions | 6 |
| Provinces | 168 |
| Kingdoms (all three periods) | 105 |
| Periods | 3 |
| UI strings (`Texts/ui/*`, `titles`, `relig`) | 648 |
| Knight professions | 6 |

Each entry is `{"en": …, "ru": …}` under the game id (UI strings: `table;key`, plus `src`, the `Texts/` file), so EN and RU are guaranteed to describe the same object. Use these strings for the Russian UI instead of the names in the teardown report: 39 of the report's 210 Russian names differ from the disc (see [`reports/full-vs-demo/names-ru-check.md`](../../../reports/full-vs-demo/names-ru-check.md)).
