# Дипломатия (Q11) — устройство ядра

Код: `src/sim/diplomacy.rs` (данные, формулы), `src/sim/diplomacy_world.rs` (действия на `SimWorld`, такт,
хуки), `src/sim/diplomacy_ai.rs` (ИИ держав между собой), тесты — `src/sim/diplomacy_tests.rs`.
UI: `src/game/diplomacy.rs` (аудиенция, слухи, значки договоров на политкарте).

Состояние — поле `SimWorld::diplomacy` (`#[serde(default)]`): сохраняется вместе с миром, старые сохранения
читаются с пустой дипломатией (заводится на первом такте).

## Источник чисел

Ключи читаются из `SimTables::econst_raw` (`docs/data/json-full/constants.json` = `econst.in2` **1.05**).
Таблица `Rel*` в разделе разбора «Дипломатия» (строки 744–753) снята с **демо**; в 1.05 значения другие
(`reports/full-vs-demo.md`), `relation.ini` в 1.05 отсутствует (`constants.json relation_ini._absent`).

| Ключ (1.05) | Значение | Где |
|---|---|---|
| RelPeace / RelTradeSign / RelNASign / RelAllianceSign | 100 / 10 / 50 / 50 | `apply_proposal`, `diplomacy_on_peace` |
| RelMarriage | 100 | Q10 `marry` → `FamilyEvent::Relation` → хук |
| RelJoinWar / RelHonorAlliance / RelHonorMarriage | 100 / 100 / 50 | призыв союзника принят |
| RelDishonorAlliance / RelDishonorMarriage | 300 / 100 | призыв отклонён (к просившему) |
| RelCapture | 100 | `conquer` во время войны сторон |
| RelWarCap | −200 | отношение воюющих не выше |
| RelBreakRelationsCap | 0 | «Разорвать отношения» |
| RelVoteFor / RelVoteAgainst | 300 / 500 | `vote_relation` (API Q19) |
| RelNABreak / RelAllianceBreak / RelBreakMarriage | 100 / 200 / 200 | «для всех»: каждая держава к нарушителю |
| TPKS0…3 | −200 / −150 / −100 / −50 | разрыв торговли по таланту «Дипломатия» |
| RelRealmTribute | 1500 | провинция в дар (упор в 1000) |
| RelGoldTribute1…5 / RelCostGoldTribute1…5 / RelCostBase | 50…1000 / 180…100 / 80 | подарки |
| NonAggressionTime / LongPeaceTime / PassageTime | 600 000 / 1 800 000 / 1 200 000 мс | сроки |
| FriendshipByWar / FriendshipByNonAggression | 500 / 500 | «нападение на друга», продление пакта |
| KDRelHiRel/HiPer/LoRel/LoPer | 1000 / 25 / 100 / 100 | смерть короля тянет отношения к нулю |
| KPD* | см. `power.rs` (1.05: торговля 1, пакт 2, союз 3, родня 3, друг 1, «рано» 5, …) | `lose_power` |
| PowerCL1…4, PowerPop*, PowerGold*, PowerArmy*, PowerRecalc*, PowerShowElections | 10/20/50/100, 1/1, 1/100, 0…100, 5 мин / 30 мин, 3 | рейтинг для Q19 |
| ClaimAI{War,Peace,NAP,Alliance}Chance | 100 / 80 / 65 / 50 | готовность ИИ к шагу |

`personalities.in2` (профили default/evil/good, `AgrPeaceBase` 0, `AgrAllianceBase` 500, `AgrFear/ArrogMaxEffect`
250, `Fear/ArrogMaxRatio` 200, `Tongue*`) — в коде константами (`diplomacy::agree`, `Profile::scales`): в JSON
этот деф не выгружен.

## Формулы

* **Цена подарка** (exe `FUN_005a4710`, exe-notes §16 — та же функция, что выкуп пленника):
  `вверх(RelCostGoldTribute_i × RelCostBase / 100 × потолок / 100 × RelGoldTribute_i / 1000)`, потолок — `treasury_cap`
  по общему доходу дарителя, «вверх» — шаг 10 до 1000, 100 до 10 000, дальше 1000. +1000 ≈ 80 % потолка;
  сорт 1 — в 1,8 раза дороже за единицу отношения.
* **Оценка ИИ** (`dipl_verdict`): `отношение + страх − надменность + 50 × талант «Дипломатия»` против порога
  (торговля/мир 0, пакт 250, союз 500; сдвиг шкалами характера). Страх и надменность — по соотношению рейтингов
  Силы, до 250 при перевесе 200 %.
* **Состояния отношений**: 8 полос по 250 (ненависть, вражда, неприязнь, холодность, безразличие, приязнь,
  дружба, гармония).
* **Рейтинг Силы** (`power_rating`): Σ `PowerCL[уровень замка]` + население × PopMul/PopDiv + золото × GoldMul/GoldDiv +
  армия (10 за маршала в пределах 0…100 до Q14). Пересчёт через 5 мин, затем раз в 30 мин; `elections_due` — каждый
  третий пересчёт.

## Флаги (решения, которых нет в данных)

| Флаг | Решение |
|---|---|
| `REL_BANDS` | 8 состояний — равные полосы по 250 |
| `AGREE_MODEL`, `AGREE_NAP`, `AGREE_TRADE` | порог пакта — середина `AgrPeaceBase`…`AgrAllianceBase`; торговля — как мир |
| `WAR_WEARINESS` | мир: +20 к оценке за минуту войны, до 400 |
| `DIPLOMACY_TALENT` | +50 к оценке за звезду таланта просителя |
| `NAP_RENEW` | истёкший пакт продлевается, если отношение ≥ `FriendshipByNonAggression` |
| `TRUCE` | `LongPeaceTime` — «долгий мир» после мирного договора; война раньше — `KPDAttackSoon` |
| `CAPTURE_AT_WAR` | `RelCapture` — только взятие во время войны сторон |
| `INDEPENDENCE_KP` | `KPDVassClaimIndependence` — вассалу, `KPDBossClaimIndependence` — сюзерену, `KPDGrantIndependence` — отпустившему |
| `TRAIT_PROFILE`, `TRAIT_SCALES`, `RULER_ROLL`, `GIFT_GRATITUDE` | черты тянут к профилю, сдвигают шкалы на ±25; благодарный ценит подарки ×1,5, неблагодарный ×0,5 |
| `AI_CHANCES`, `AI_DAMP`, `AI_WAR` | ИИ: 4 державы за такт, шансы `ClaimAI*` / 2, желание войны / 8 |
| `POWER_RATING`, `POWER_ARMY_STUB` | толкование `Power*`; армия — маршалы до Q14 |
| `OFFER_TTL` | предложение ИИ игроку гаснет через 2 мин |

## Хуки в чужих файлах

* `world.rs`: поле `diplomacy`; `tick` → `diplomacy_tick`; `declare_war` → `diplomacy_on_war`; `make_peace` →
  `diplomacy_on_peace`; `conquer` → `diplomacy_on_capture`.
* `family_world.rs`: `family_event` → `diplomacy_family_hook` (отношения Q10 наконец применяются, смерть/восшествие
  королей); `claim_stance` → `diplomatic_stance` (пакт и союз для `claim.in2`).
* `events*.rs` (Q20): `EventEngine::relations` убрано — события пишут в `SimWorld::diplomacy.relations`;
  `events_rel.rs` — реэкспорт.
* `rng.rs`: поток `Stream::Diplomacy`.
* `game/ui.rs`: `WinKind::Diplomacy` (D) и `WinKind::Rumors` (Shift+F7) — свои окна, `spawn_ui` их пропускает;
  F7 с Shift не открывает «Преимущества». `game/windows.rs` — пустая ветка. `game/load.rs`: фильтры Num8/Num9
  больше не «ждут Q11». `game/polit.rs`: `update_polit_layer` при Num8/Num9 перекрашивает строку 0 LUT
  (`diplomacy::recolor_lut`) и на каждом шаге мира. `game/mod.rs`: `DiplomacyPlugin`.
* Тесты Q5/Q20, которые проверяют мир без чужих войн, выключают ходы ИИ (`diplomacy.ai_paused`).

## UI (`src/game/diplomacy.rs`)

Своё оформление: тёмная панель с золотой рамкой, текстовые кнопки, свои русские строки; значки договоров —
процедурные картинки 18×18 (война — скрещённые мечи, долгий мир — голубь, торговля — монеты, пакт — параллельные
мечи, союз — свиток с лентой) на тёмном круге у столицы державы, только в политическом виде.

* **D** — аудиенция 700×560: слева державы (сначала войны, союзы, потом по отношению; цвет — отношение,
  метка состояния), справа карточка: правитель (профиль/черта), шкала −1000…1000 из 8 полос, состояние
  (война N мин / долгий мир mm:ss / вассал / родство / проход), лестница Торговля → Пакт (таймер) → Союз,
  Сила и рейтинг. Режимы: «Предложить…» (договоры, проход, свадьба, дар провинции — выбранной на карте,
  5 даров золотом с ценой `gift_cost` и +отношением), «Потребовать…» (золото, провинция, разрыв с третьей,
  нападение на третью), «Предложить мир…» (белый, дань, провинция, брак, вассалитет — в обе стороны),
  «Призвать союзника…», разрывы договоров с подсказкой штрафов, «Объявить войну»; для вассала —
  только «Объявить независимость», сюзерену — «Даровать независимость». Подсказка кнопки — оценка ИИ
  («Скорее всего согласятся (оценка 400 при пороге 50)») или причина запрета. Внизу — входящие предложения ИИ
  с «Принять/Отказать». В окне города `D` занят беспорядками; на карте `D` открывает аудиенцию (панорама — стрелки и перетаскивание; `KeyD` из WASD-панорамы в `map.rs` убран, fix оркестратора).
* **Shift+F7** — журнал слухов (30 последних), бегущая строка внизу карты — слухи последней игровой минуты.
* **Num8** — раскраска по отношению к игроку (красный → зелёный), **Num9** — по договору (война, союз, пакт,
  торговля, долгий мир); свои земли и вассалы — отдельные цвета.
* Smoke: `web/smoke_q11.cjs` → `docs/smoke/q11/` (старт → D → торговый договор с Шотландией → значок на карте).

## Оставлено

* **Q19**: `power_board`, `elections_due`, `vote_relation`, `kin`, `allied`, `vassal_pair` — входы выборов.
* **Q21**: полный ИИ королевств (оценка провинций весами `personalities`, вторжения, сложность).
* **Q14**: проход войск (`has_passage`, `RelAbusePassage`), `RelInvadeFirst/Long`, «напасть без объявления войны нельзя»
  — армии спрашивают `at_war`.
* **Q13**: «Злая сплетня» — `break_all` от лица цели.
