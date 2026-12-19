# Knights of Honor 1.05.1532 RUS — in-game screenshot set

Own screenshots of the full game, taken in the VM «Windows VM 2» (Win11 ARM, VMPal) on 2026-12-18/19, task Q23a.
Build: the RUS 1.05 repack (`koh_mod_sfx.exe`), **vanilla only** — `KoH.exe` + `packs/` + system DLLs, no loose `defs/ Texts/ maps/ images/` on top (see `reports/full-vs-demo.md` §2.4, §10). The main menu shows `1.05.1532` in the bottom-right corner; the Readme says «Версия 01.05, 01/25/07».
Launched with `__COMPAT_LAYER=16BITCOLOR` (see `docs/VM.md`), game mode 1024×768, VM display fixed to 1024×768@1x, so **screenshot pixels = game pixels**: every PNG is 1024×768, a lossless grab via `vmpal ui … screenshot --png`.
All on-screen text is Russian (the localisation by «Новый Диск»), unless noted.

Campaign shots (22–67) are one game: **England, Высокое Средневековье (1200 era), medium difficulty**, king Ричард I, start in Bordeaux / Аквитания. The save is `save\1\save_1.save` named «231» in the guest (`%APPDATA%\Black Sea Studios\Knights Of Honor\`); it was overwritten right before shot 68.

Q23b (2026-12-19, calibration runs) added 76–96: two fresh campaigns (Serbia on high difficulty, Wales on low) and a continuation of «231» saved as «232»/«233» in the guest; see the last section and `docs/calibration.md`.

Q23c (2026-12-19, calibration-2) added 120–122 and the branch «234»; its answers come mostly from the exe (`docs/calibration/exe-notes.md`).

The checklist is the table «Каждый экран игры» in `reports/Разбор Knights of Honor.md`. Not captured: Emperor election (needs a long game), Rumours («Ценные слухи», need a spy), the marshal skill tooltip with skills (the marshal had none yet), a strategic-map siege (only its assault prompt, `92`, from Q23b), GameSpy / TCP-IP lobbies (no server; the LAN path is shown).

`_mod-a/` — 26 earlier shots of the same screens taken by mistake on **mod «А»** (the repack's `Knights Of Honor/` folder with loose `defs/`): kept only for comparison (e.g. Bordeaux shows Fish only there, Barracks/Palisade costs differ). Do not use them as vanilla reference.

Total: 110 files here (00–75 from Q23a, 76–96 from Q23b, 120–122 from Q23c) + 26 in `_mod-a/`. The PNG/JPGs are git-ignored (`screenshots/*`); only this INDEX is tracked.

## Front end

| File | Shows | Notes |
|---|---|---|
| `00_launcher-settings-dialog.png` | KoH.exe start dialog: video mode «1024 × 768, 120 Гц», Играть | Without the 16-bit compat layer the dialog says «Подходящий режим видео не найден» (the VirtIO GPU offers 32 bpp only) |
| `00_intro_01_frame-i03.jpg` … `00_intro_08_frame-i60.jpg` | 8 frames from the start-up Bink movies: Sunflowers, EA, the CG intro (army on the march), game logo | Grabbed from a timed screenshot loop, JPEG |
| `01_main-menu.png` | Main menu: castle over the waterfall, stone tablet «Один игрок / Игра по сети / Обучение / Настройки / Авторы / Выход», player profile «Рыцарь / Новый игрок», version `1.05.1532` bottom right | Mod-A session, but front end comes from the packs = vanilla |
| `02_main-menu_portrait-picker.png` | Profile portrait picker | |
| `03_preferences.png` | Настройки from the main menu: music / effects sliders, «Переключить колонки», autosave, graphics toggles | |
| `04_credits_throne-room.png` | Авторы: throne-room backdrop | |
| `05_credits_scroll-black-sea.jpg`, `06_credits_scroll-ea-localization.jpg` | Credits scroll: Black Sea Studios; EA / GameSpy / localisation block | No «Новый Диск» block in the credits |
| `07_play-alone-menu.png` | Один игрок: Игра на карте Европы / Быстрая битва / Назад | |
| `71_multiplayer-menu_gamespy-tcpip-lan.png` | Игра по сети: GAMESPY / INTERNET TCP/IP / LAN / Назад | |
| `72_multiplayer-lan_open-games-list.png` | LAN: «Открытые игры» list (empty), «Ваш IP 192.168.128.3», Создать игру | Clicking LAN raises a Windows Firewall prompt for KoH.exe — it was cancelled |
| `73_multiplayer-lan_create-game-dialog.png` | «Игра по локальной сети»: game name, Закрыто, map carousel «Чистое поле», 2 / 4 / 6 players | |
| `74_multiplayer-lobby_open-field_teams.png` | Lobby: 6 player slots, two team shields, «Сменить команду», ready button, chat line, Отменить / Старт | |
| `75_tutorial_ireland-ulster_welcome.png` | Обучение: Ireland, Ulster, tutorial text «Добро пожаловать в обучающую миссию игры „Рыцари чести“»; the full strategic map (not political) with the bottom HUD bar | |

## Quick battle and battle view

| File | Shows | Notes |
|---|---|---|
| `08_quick-battle_01_open-field.png` | Быстрая битва carousel: «Битва на открытой местности» | |
| `08_quick-battle_02_town-assault-attacker.png` | «Штурм города», attacker side | |
| `08_quick-battle_03_town-assault-defender.png` | «Штурм города», defender side | |
| `09_battle-view_town-assault_deployment.png` | Town assault at start: walls, gate, squads, full battle HUD | |
| `10_battle-view_unit-card-tooltip_knights.png` | Unit card tooltip «Рыцари»: melee 250, defence 30, size 10, speed 70/120, morale 5 | Vanilla 1.05 values |
| `11_battle-view_unit-tooltip_trebuchet.png` | «Требюше»: ranged 200, size 1, speed 30/45 | |
| `12_battle-view_town-assault_defenders-town-keep.png` | Defenders around the keep | |
| `13_battle-view_town-assault_walls-gate-defenders.png` | Walls, gatehouse, defenders on the wall | |
| `14_battle-view_town-assault_ladders-at-wall_equal.png` | Ladders on the wall; header «равные силы» | |
| `15_battle-view_town-assault_massed-at-tower.png` | Attackers massed at a tower | |
| `16_battle-outcome_victory-town-assault.png` | «Победа!» outcome painting after the town assault | |
| `17_battle-outcome_defeat_open-field.png` | «Поражение» outcome painting | Copied from the mod-A run (outcome art is in the packs) |

## Campaign start

| File | Shows | Notes |
|---|---|---|
| `18_kingdom-select_list_dark-ages.png` | Kingdom selection, list mode, Раннее Средневековье | |
| `19_kingdom-select_list_high-middle-ages.png` | Same, Высокое Средневековье | |
| `20_kingdom-select_list_late-middle-ages.png` | Same, Позднее Средневековье | |
| `21_kingdom-select_map_england-high-middle-ages.png` | «Средневековая Европа», map mode: England in red, era buttons (Возрождение / Средневековье / Темные века), difficulty Низкая / Средняя / Высокая, «Боевая пауза», kingdom history text | |
| `22_strategic-view_hud_aquitaine-start.png` | Strategic view at the start: top bar (Сила державы / Придворные рыцари Англии / Сокровищница), bottom HUD, event log, minimap | |

## Town window

| File | Shows | Notes |
|---|---|---|
| `23_town-window_improvements-column_bordeaux.png` | Bordeaux: «Городские постройки» column, feature and building slots | |
| `24_town-window_province-feature-tooltip_salt.png` | Province feature tooltip «Соль» | Vanilla Bordeaux has Fish **and** Salt; mod-A had Fish only |
| `25_town_happiness-revolt-risk_aquitaine.png` | Happiness and revolt-risk factors: risk 3 % («Городские здания −3») | |
| `26_town-window_available-improvements_military_barracks-tooltip.png` | Available improvements, military tab: «Казармы» 500 gold + 200 hammers | |
| `27_town-window_available-improvements_military_palisade-unaffordable.png` | «Частокол» 4000 gold + 600 hammers, unaffordable (red) | |
| `28_town-window_available-improvements_civil_saltworks-tooltip.png` | Civil tab: «Солеварня» 500 + 200, needs Salt + Workshop, +100 food | |
| `29_town-window_available-improvements_advanced_harbor-tooltip.png` | Advanced tab: «Гавань» 3000 + 800, needs Docks, +3 gold per coastal village | |
| `30_town-window_force-build-tooltip_barracks.png` | Force-build (instant build) tooltip on Barracks under construction, with its gold price | Price falls as hammers accumulate — see `docs/calibration.md` Q15 |

## In-game system screens

| File | Shows | Notes |
|---|---|---|
| `31_ingame-menu_paused.png` | Esc menu: Настройки / Сохранить игру / Восстановить игру / Сложить корону / Назад; «ПАУЗА» | |
| `32_preferences_ingame.png` | In-game Настройки: Музыка, Звуковые эффекты, Переключить колонки, Автосохранение Выкл/15/30/60, 6 graphics toggles | |
| `33_save-game-dialog_overwrite-confirm.png` | «Сохранить игру» list (date, name) and «Подтверждение» overwrite prompt | |
| `34_load-game-dialog.png` | «Восстановить игру» | |

## Court, army, family

| File | Shows | Notes |
|---|---|---|
| `35_royal-court_hire-knight_marshal-tooltip.png` | Empty court slot → hire menu (marshal / merchant / spy / cleric / steward / builder), «Полководец» tooltip | Every knight costs 1000 gold |
| `36_royal-court_hire-marshal_choose-province.png` | Choose the province where the new marshal appears | |
| `37_royal-court_marshal-hired_army-panel.png` | Marshal hired: army panel bottom-left | |
| `38_buy-army_peasants-tooltip.png` | Buy Army: «Крестьяне» 1 manpower, 50 gold | |
| `66_strategic-view_marshal-army-on-map_panel.png` | Marshal (граф Джехан) selected: army figure on the political map, portrait, 9 empty skill slots, empty unit slots «Солдат нет», army orders, food 86/100 | |
| `39_royal-family_F5_richard-i.png` | F5 «Правящая династия»: Ричард I (Экономика 2★, Политика 3★, Стратегия 2★, Разведка 1★, Религия 1★), queen Марфа, princess Алиса, «Заявить о своих правах» | |
| `40_royal-family_economy-talent-tooltip.png` | «Экономический талант» tooltip (more town income, more merchant profit, cheaper Kingdom Power) | No numbers in the tooltip |

## Kingdom books (F1, F6–F9)

| File | Shows | Notes |
|---|---|---|
| `41_kingdom-wealth_F6_balance-england.png` | F6 «Торговый баланс Англии»: income Налоги 2, Дань с городов 21, Торговые маршруты –, Вассальные подношения 12, Бонусы короля 16, Религия (+30 %) 15, Сила державы (0) –; total 66; expenses Отчисления полководцам 30; balance 36; Военный налог 2150 | Key for calibration Q2/Q4/Q6 |
| `42_kingdom-wealth_books-england.png` | Books page: 0 | |
| `43_kingdom-wealth_piety-catholic.png` | Piety page: level 27 = monasteries 18 + towns 8 + clergy 1; cap 1000 | |
| `44_kingdom-advantages_F7.png` | F7 «Преимущества державы»: ten painted cards, all still unearned (sepia), goods icons above and below each | |
| `45_kingdom-advantages_great-conquest-tooltip.png` | One advantage card tooltip | |
| `46_province-overview_F8_england.png` | F8 province overview list | |
| `47_rankings_F9_most-powerful.png` | F9 rankings «Самые могущественные»: Германия 361, Англия 191, Франция 142… | |
| `48_rankings_most-hated.png` | «Самые ненавидимые державы» | |
| `49_rankings_happiest.png` | «Самое счастливое население» | |
| `50_royal-library_F1_contents.png` | F1 royal library: Научите как / Что такое / Частые вопросы / Таблицы | |
| `51_royal-library_how-to-list.png` | «Научите как» article list | |
| `52_royal-library_article_build-faster.png` | Article «Как быстрее возводить здания?» (mentions the instant-build button) | |

## Political view (F10) and diplomacy

| File | Shows | Notes |
|---|---|---|
| `53_political-view_F10_kingdoms.png` | Political map, filter Державы | |
| `54_political-view_diplomacy-relations.png` | Filter Дип. отношения | |
| `55_political-view_alliances-groupings.png` | Filter Группировки | |
| `56_political-view_religion.png` | Filter Религия | |
| `57_political-view_rebellion-risk.png` | Filter Риск восстания | |
| `58_political-view_features-goods_panel.png` | Filter Ресурсы / Ходовые / Редкие товары: goods panel | |
| `59_political-view_feature-filter_salt_start1.png` | Salt filter at game start #1: Аквитания, Анжу, Lisbon area, Кембрия, Тироль, Venice area green | Baseline for calibration Q12 |
| `60_political-view_units-filter.jpg` | Filter Доступные отряды | JPEG |
| `61_political-view_buildings-filter.png` | Filter Постройки | |
| `62_audience_D_france_main.png` | D → audience with France (Филипп I, «жадный захватчик»): Предложить / Попросить / Применить союз / Разорвать отношения / Объявить войну / Завершить | |
| `63_audience_offer-menu.png` | Предложить…: Дар / Пакт о ненападении / Брак / Извините | |
| `64_audience_non-aggression-pact-accepted.png` | «Прекрасно! … король Франции согласился подписать пакт о ненападении с Англией» | |
| `65_audience_ask-menu.png` | Попросить…: Золотые монеты / Процветающие земли / Порвать отношения с… / Напасть на… / Извините | |
| `67_event-scroll_aragon-offers-trade-agreement.png` | Incoming proposal scroll: король Арагона Санчо offers a trade agreement (Принять / Отказать), relation bar «Нейтралитет» | Accepted; income stayed +36 (no merchant yet) |

## End of game

| File | Shows | Notes |
|---|---|---|
| `68_game-outcome_retirement.png` | «Сложить корону» → «Отставка!» painting: «Вы покидаете нас, мой господин? Что же, идите. Мы будем ждать вашего возвращения.», Далее… | |
| `69_game-scoring_rule-statistics_kingdom-power.png` | «Статистика правления — Сила державы»: Германия 404, Англия 218, Египет 183, Франция 166… with 7 filter medallions | Game Scoring screen |
| `70_game-scoring_richest-kingdoms.png` | «Самые богатые державы»: Англия 6578, Арагон 1956, Генуя 1284, Дания 1026… | AI treasuries are small next to the player's |

## Calibration runs (Q23b)

Three campaigns, all Высокое Средневековье, vanilla 1.05. «Serbia» = a new game on **high** difficulty (start #2), «Wales» = a new game on **low** difficulty (start #3), «England» = save «231» (medium) continued; the branch is saved as «232» (`save_2.save`, 3 marshals, 2 merchants, a spy, king as marshal) and «233» (`save_3.save`, after the 8× run, new king).

| File | Shows | Notes |
|---|---|---|
| `76_serbia-hard_F6_balance_orthodox-10pct_vassal-tribute.png` | Serbia (a vassal at start) F6: Дань с городов 5, «Религия (+10%)» –, income 5; expense «Вассальные подношения» 2 | Orthodox dependent = +10 % (calibration Q6); tribute 2 = floor(5 / 2) |
| `77_political-view_feature-filter_salt_start2-serbia.png` | Salt filter, start #2: Аквитания, Прованс, Андалусия/Толедо area green; Анжу and Lisbon not | Compare `59`, `82` — layout differs per game (Q12) |
| `78_strategic-view_game-speed-2.0_numpad-plus.png` | Label «Скорость: 2.0» top-left after Numpad + | Steps 0.5 / 1 / 2 / 4 / 8 (Q14) |
| `79_game-outcome_kingdom-destroyed_serbia-hard.png` | «Поражение!» — Serbia destroyed by Hungary at 0:11.42 game time | End-of-game screen for a lost kingdom |
| `80_wales-easy_F6_balance_vassal-tribute-50pct.png` | Wales (England's vassal) F6: Дань с городов 2, Бонусы короля 3, Религия 1, income 6; «Вассальные подношения» 3 | Tribute = 50 % of gross income (Q6) |
| `81_wales-easy_F5_llywelyn-ii_economy-3star.png` | F5 royal family: Llywelyn II, Экономика 3★ | King bonus 3 = 1 town × 3 (Q18) |
| `82_political-view_feature-filter_salt_start3-wales.png` | Salt filter, start #3: Бретань, Анжу, Аквитания, Кастилия, Пфальц, Мекленбург, Манстер | Third different layout (Q12) |
| `83_england-medium_F6_balance_inflation-8pct_2-marshals.png` | England F6, treasury 7163: income 66 (Налоги 2, Дань с городов 21, Вассальные подношения 12, Бонусы короля 16, Религия 15); expenses Отчисления полководцам 30, «Инфляция (8%)» 5; balance 31 | Inflation check point A: floor(100·7163/13200) = 54 → (54−50)·2 = 8 % |
| `84_england-medium_F6_3-marshals-wages-50_inflation-0.png` | After hiring a 3rd marshal: Отчисления полководцам 50; «Инфляция (0%)» at treasury 6395; balance 16 | Wage ladder 10 → 30 → 50 is cumulative (Q4) |
| `85_england-medium_F6_2-merchants-at-court_no-wage-line.png` | Two merchants hired: no new expense line, marshal wages still 50 | Merchants pay no wage (Q4) |
| `86_merchant_trade-partner-list_profit-aragon6-germany11-france11.png` | Merchant level 0 → «Торговать с…» list with expected profit: Арагон 6, Германия 11, Франция 11 | Q3 |
| `87_england-medium_F6_trade-routes-11-germany_religion-18.png` | Merchant 1 in Germany: Торговые маршруты 11; religion 18 (base 62) | Religion bonus counts trade (Q3) |
| `88_england-medium_F6_trade-17-germany11-aragon6_religion-20.png` | Merchant 2 in Aragon: Торговые маршруты 17 = 11 + 6; religion 20 (base 68) | Trade is the sum of the list values; still no merchant wage |
| `89_town-window_force-build-tooltip_stable-14880-at-4of500.png` | «Форсировать строительство» tooltip: Конюшня (2000 gold + 500 hammers) at 4/500 → 14880 | = 30 × 496; the building's gold price is not in the formula (Q15) |
| `90_england-medium_F6_king-as-marshal-no-extra-wage_trade-18.png` | King Richard I appointed marshal: Отчисления полководцам stays 50; trade 18 | The king is not counted in the marshal ladder |
| `91_england-medium_F6_spy-wage-10_separate-ladder.png` | One spy hired: new line «Отчисления шпионам» 10 | Separate ladder = `UpkeepSpy1` (Q8) |
| `92_assault-scroll_enemy-storms-mercia.png` | «Штурм в Мерсии»: «Господин! Враг штурмует город. Прикажете приступить к обороне?» — Где? / Оборонять / За мной! | Strategic-map siege, the assault prompt (Q19); used as the auto-defend template |
| `93_england-medium_F6_inflation-26pct_7-towns-king-bonus-14.png` | After losing Mercia, treasury 8423: income 66 (Налоги 2, Дань с городов 17, Торговые маршруты 18, Бонусы короля 14, Религия 15); expenses полководцам 50, шпионам 10, «Инфляция (26%)» 17; balance −11 | Inflation point B: floor(100·8423/13200) = 63 → 26 %; king bonus 14 = 7 towns × 2★ (Q18) |
| `94_king-died_no-heir_knight-usurps-throne.png` | «король Англии умер!»: Ричард I «был заколот во сне»; no lawful heir, so граф Джехан seized the throne | At 1:22 game time; `events.htm` says only «умер от старости» |
| `95_numpad-multiply_resets-speed-to-1.0.png` | Stacked labels «Скорость: 2.0 / 4.0 / 8.0 / 1.0»: three Numpad + then Numpad * | Numpad * resets speed to 1.0 (Q14) |
| `96_spy-tooltip_still-infiltrating-aragon.png` | Spy tooltip: «Ваш шпион, граф Тевенин, пытается устроиться при дворе Арагона» | Still infiltrating after the 8× run (Q8) |

## Calibration-2 (Q23c)

Same VM and build. `KoH.exe` was started again, so `logs\events.htm` restarted (copy: `docs/calibration/events/04_q23c-quickbattle-232.htm`). Branch «234» (`save_4.save`) = «232» + two peasant units hired for marshal Jehan at Bordeaux. Most Q23c answers come from the exe, not from frames: see `docs/calibration/exe-notes.md`.

| File | Shows | Notes |
|---|---|---|
| `120_quick-battle_town-assault_wall-tower-hp-bar.png` | Quick battle «Штурм города» → «Городские бои (преимущество)», 11 vs 9 units: a round wall tower with its HP bar, the wall and red defenders behind it; our Knights selected (unit card «Рыцари» bottom-left) | Towers and walls have HP bars on the battle map (Q19). The two battle types in the menu are «Битва на открытой местности» and «Штурм города»; armies are random («равны по силам»), so the kill formula was taken from the exe, not from controlled battles (Q1) |
| `121_numpad-multiply_toggles-speed-10.0.png` | Esc menu over the map, label «Скорость: 10.0» top-left after one Numpad * at speed 1.0 | Numpad * toggles 1.0 ↔ 10.0, it is not only a reset (Q14; compare `95`). Converted from a JPEG grab, not lossless |
| `122_handover_save-234_paused-speed-1.0.png` | Hand-off state: Esc menu, «ПАУЗА», «Скорость: 1.0», marshal Jehan with two peasant units, treasury 8449 (+41) | VM left like this after Q23c |

## Calibration-3 (Q23d)

Same VM and build. `KoH.exe` was not running at the start of Q23d and was launched again, so `logs\events.htm` restarted (copy: `docs/calibration/events/05_q23d-235-and-new-236.htm`). Saves: «235» (`save_5.save`) = «234» played on to ~0:42 (siege and assaults at Bordeaux); «236» (`save_6.save`) = a new campaign, England, High Middle Ages, medium. Most Q23d numbers come from the exe and from reading the live process memory (`tools/mem/`), see `docs/calibration.md`, section «Калибровка-3 (Q23d)». Frames are JPEG data in `.png` files, like most frames here.

| File | Shows | Notes |
|---|---|---|
| `123_aquitaine-mood_risk-13pct_wars-expanded.png` | «Настроения в Аквитании», «Риск восстания 13%»: Городские здания −3; Войны −10 expanded into Бои в провинции −1, Грабежи −1, Усталость от войны −8. All seven groups listed: Держава, Династия, Мятежники, Городские здания, Религия, Налоги, Войны. Save «235» | Risk = −(sum of factors), no clamp; the −3 is the tax office. Memory dump `d3` holds the same factors by type (10 = −8, 11 = −1, 12 = −1) |
| `124_new-campaign_bordeaux-mood_risk-minus5_no-taxes.png` | New campaign, Esc menu with «ПАУЗА»; Aquitaine mood with taxes off: «Риск восстания. −5%» in green, Налоги +5 / Уровень налогов +5 with green faces; the risk badge at the bottom reads −5% in green | Negative revolt risk is shown as is (Q5b #9). Memory `n2`: Aquitaine `+0xec` = +5 |
| `125_handover_save-236_new-campaign_paused.png` | Hand-off state: Esc menu, «ПАУЗА», new campaign saved as «236»; Bordeaux «Улучшения города» shows only Fish; treasury 2566 (+29), risk badge 0 % | VM left like this after Q23d (speed 1.0, taxes back to normal). Bordeaux starts at town1 with no buildings in this game (most likely template `misery`) |

## Calibration-4 (Q23e)

Same VM and build. `KoH.exe` was started again, so `logs\events.htm` restarted at 0:47.12 (copy: `docs/calibration/events/06_q23e-235-to-240.htm`). Save «235» was loaded, played on at speeds 1–8 to ~1:13 and saved as **«240»** (`save_7.save`); «231»…«236» were not overwritten. Most Q23e answers come from the exe and from memory dumps (`tools/mem/spies.py`), see `docs/calibration.md`, section «Калибровка-4 (Q23e)». Frames 126–130 are lossless grabs (`vmpal ui … screenshot --png`).

| File | Shows | Notes |
|---|---|---|
| `126_prisoner-ransom-tooltip_3400-gold_formula-match.png` | Prisoner menu over a caged portrait; tooltip «Выкуп»: «…отправить в Наварру письмо с требованием заплатить выкуп в 3400 золотых, если они желают, чтобы маркиз Паскаль был освобожден!» | The price matches the code formula exactly: Navarra income 60 → cap 12000; sort 1 (marshal level ≤ 4) → ⌈140·80/100·12000/100·250/1000⌉ = 3400 (`tools/mem/spies.py`, Q8) |
| `127_spy-hired-1000g_infiltrating-aragon.png` | A newly hired spy (1000 gold) sent «Заслать лазутчиком» to Aragon; tooltip «граф Жак… пытается устроиться при дворе Арагона» | Start of the infiltration test (Q8). In memory the spy sits in Aragon's queue `+0x34c` |
| `128_pick-skill_marshal-lv2_23-skills-offered.png` | Marshal Jehan (★2, six empty skill cells) after a level-up: the pick-skill grid holds **23 icons** (6 × 4, one cell empty) next to a close button | `SKILL_OFFER`: the window offers every marshal skill of `skills.in2` (23 `_m` sections), not «own upgrades + 3 new» |
| `129_spy-infiltrated-aragon_puppet-is-spy.png` | Spy tooltip: «Ваш шпион, граф Жак, успешно устроился при дворе Арагона. Его должность - шпион.»; marshal now ★3 with the same portrait frame as at ★2 | Aragon's first hire after the spy arrived went to him (memory: Aragon hires 1, by a spy 1, puppet id 0x242). `FRAME_GRADE`: the frame does not change with level |
| `130_handover_save-240_paused-speed-1.0.png` | Hand-off state: Esc menu, «ПАУЗА», save «240», speed reset to 1.0 (Numpad \*), treasury 9939 | VM left like this after Q23e; `C:\koh\mem\` deleted |
