# Дифф деревьев: `extracted/full` → `extracted/full-installer/Knights Of Honor`

Папки: `Defs`, `Texts`, `Maps`, `Images`.

Кодировка 8-битных текстов: A — cp1251, B — cp1252.

Режим оверлея: B перекрывает A частично; 20559 файлов A не перекрыты (не считаются удалёнными).

| Папка | файлов A | файлов B | добавлено | удалено | изменено | (из них только комментарии) | совпало |
|---|---:|---:|---:|---:|---:|---:|---:|
| `Defs` | 1840 | 1840 | 0 | 0 | 26 | 0 | 1814 |
| `Images` | 18832 | 0 | 0 | 0 | 0 | 0 | 0 |
| `Maps` | 1179 | 0 | 0 | 0 | 0 | 0 | 0 |
| `Texts` | 548 | 0 | 0 | 0 | 0 | 0 | 0 |
| **всего** | 22399 | 1840 | 0 | 0 | 26 | 0 | 1814 |

## Добавлены в B (0)

—

## Удалены в B (0)

—

## Изменённые файлы (26)

### `defs/Knights/kingskills.in2` (def; ключей 11 → 11; +0 −0 ~1)

| | ключ | A | B |
|---|---|---|---|
| ~ | `economy :: params` | 10, 20, 30, 1, 2, 3, 10, 20, 30 | 10, 20, 30, 1, 3, 5, 10, 20, 30 |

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
| ~ | `excomunicate :: a2` | 5 | 10 |
| ~ | `excomunicate :: c2` | 5 | 6 |
| ~ | `preach_crusade :: a2` | 5 | 10 |
| ~ | `preach_crusade :: c2` | 5 | 6 |
| ~ | `divert_crusade :: a2` | 5 | 10 |
| ~ | `divert_crusade :: c2` | 5 | 6 |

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

