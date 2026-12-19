# Концовки, счёт партии и сохранения (Q22)

Ядро — `src/sim/endgame.rs` (без Bevy, поле мира `SimWorld.endgame`, `#[serde(default)]`), тесты — `src/sim/endgame_tests.rs`.
Экраны — `src/game/endgame.rs` (плагин `EndgamePlugin`), хранилище и запросы — `src/game/campaign.rs`, переключатели
автосохранения — `src/game/front.rs`. Ассеты — `web/prepare_endgame_assets.py` → `web/assets/ui/endgame/`,
`web/assets/data/endgame.json`. Смоук — `web/smoke_q22.cjs` → `docs/smoke/q22/`.

Источники: отчёт «Разбор Knights of Honor» (концовки и Game Scoring, стр. 1045–1052), тексты RU 1.05 (`Texts/ui/scorewnd.ini`,
`endgamewnd.txt`, `menu_dlg.txt`, `save_dlg.txt`, `load_dlg.txt`, `prefs.txt`, `newsf/confirmation.txt`), раскладки
(`Defs/Screens/ScoreWnd/endgamewnd.in2`, `stats.in2`, `PlayWnd/save_dlg.in2`, `load_dlg.in2`, `Dialogs/confirm_dlg.in2`,
`Prefs/prefs.in2`) и разбор `KoH.exe` (Ghidra): окно счёта `CScoreWnd` `FUN_005196d0` с разделами `FUN_005174f0`…`FUN_00518ab0`,
приёмник статистики `CGameStatistic` `FUN_006a3c90`, очки `FUN_006a48a0`, рейтинги `FUN_006a2a40`/`FUN_006a2d00`/`FUN_006a2e90`,
таймер автосохранения в сохранении `FUN_005c0f70`.

## Концовки

| `EndKind` | Условие | Заголовок | Картина (`Images/Screens/ScoreWnd/`) |
|---|---|---|---|
| `MilitaryVictory` | все провинции карты — у игрока (`CONQUEST_VASSALS_COUNT = false`: вассалы не в счёт) | «Победа!» | `end_militaryvictory.bmp` |
| `Emperor` | игрок — император (`elections.emperor`, Q19) | «Победа!» | `end_becomeemperor.bmp` |
| `Minor` | десять преимуществ державы (Q8), игрок принял «Малую победу» в диалоге | «Победа!» | `end_castleprotect.bmp` (флаг `MINOR_PICTURE`: своей картины нет) |
| `MilitaryDefeat` | у державы игрока не осталось провинций | «Поражение!» | `end_militarydefeat.bmp` |
| `OtherEmperor` | игрок признал чужого императора (`elections.player_recognized`, Q19) | «Поражение!» | `end_otheremperor.bmp` |
| `Retirement` | Esc-меню → «Отставка» → «Вы уверены, что хотите сложить корону?» → «Да» | «Отставка!» | `end_retire.bmp` |

* Проверка — `SimWorld::ending_check` в каждом такте (`endgame_tick`, из `tick` до среза очереди событий), порядок:
  поражение → чужой император → свой титул → все провинции. Малую победу и отставку решает игрок
  (`SimWorld::end_game(kind)`).
* `end_game` пишет `Ending { kind, at_ms, ticks }` один раз (`at_ms` — конец отыгранного такта, `tick_time_ms`: пакетный
  и покадровый прогон дают одно и то же). Часы ядро **не** останавливает (иначе прогоны тестов и ИИ-партии без игрока
  зависали бы на паузе) — мир ставит на паузу слой игры (`watch_ending`). После концовки счётчики и условия стоят.
* Неиспользованные картины оригинала (`end_battlewon/battlelost`, `castletaken/castlelost/castleassaultfail`) — концовки
  отдельных сражений (быстрый бой / мультиплеер), в кампании ремейка не нужны; в `web/assets` не копируются.
* Экран (`Screen::End`, `endgamewnd.in2`): картина 1024×768, рамка `end_transparent.rle`, заголовок 364,78 (old_eng_22 →
  old_eng_18, цвет 217,189,131), текст картины (`endgamewnd;end_<картина>.bmp`, белый с тенью, по центру поля
  0,128,1024,512), «Далее...» (`cont_button.rle` 465,662) / Enter / пробел / Esc → счёт.

## Статистика (`GameStats`, словарь `CGameStatistic`)

Счётчики — имена exe (`Battles`, `BattlesWon`, `GoldEarned`, `DiplProps`…). Источник в ремейке:

| Раздел | Счётчики | Откуда |
|---|---|---|
| Бои | `battles`, `won`, `close` («лично» = свиток «Веду сам» Q16), `turned` (лично и исход против оценки: перевес людей на начало, exe +0xa4), `plunder` (грабёж, нападающий), `conquest` (типы 1/4/5 exe — штурм города, осада, штурм лагеря — выигранные нападающим; и город, взятый голодом `SiegeEvent::TownTaken by_siege`), `cities_lost` | `ArmyEvent::BattleEnded` + `combat.reports` (Q15), без повторов (`battles_seen`) |
| Казна | `gold/piety/books earned/spent` | разность казны за такт: валовой доход и расходы книги + прочее по знаку (exe зовёт приёмник 1–3 на каждое изменение казны со знаком); набожность и книги — по знаку разности (флаг `PIETY_NET`) |
| Вассалы | `vassal_income`, `vassal_expenses` | `balance.vassals`, `balance.tribute_out` за такт |
| Постройки | `buildings` | `SimEvent::BuildingDone` в провинции игрока |
| Дипломатия | `props`/`props_accepted` (свои), `props_rcvd`/`props_rcvd_accepted` (чужие) | хуки `propose` / `answer_offer` (`stat_proposal`) |
| | `wars`, `peaces`, `trades`, `break_trades`, `pacts` (пакт + союз), `break_pacts`, `dishonor_alliance`, `vassals_got/lost`, `became_vassal`, `ceased_vassal`, `marriages` | слухи Q11 (`Diplomacy::rumors_total` — новый монотонный счётчик) |
| | `relation_sum` | проба в такт: среднее отношение к живым державам |
| Шпионы | `spy_actions/success`, `spied_actions/success`, `spy_infiltrated` (Rearrested), `spied_imprison`, `spy_imprison` | `SpyEvent`, `CourtEvent::SpyCaught/CaughtSpy` (Q13); золото шпионов не ведётся (флаг `SPY_GOLD`: 0) |
| Держава | `disorders`, `rebels`, `happiness_sum`, `power_sum`, `imprison`, `imprisoned`, `quests`, `quests_succeeded` | `DisorderStarted`, `RebelsRose`, пробы (среднее настроение провинций, Сила), `CourtEvent::Captured`; задания — планировщик событий Q20 (слой игры `count_quests` → `SimWorld::stat_quest(id, success)`: стадия `Running` — принято, `Notice(Success)` — выполнено, каждое id один раз) |
| Вера | `realms_converted`, `religion_changed`, `popes`, `crusades` (и джихады) | `ReligionEvent` (Q12) |
| Знать | `nobles[6]`, `nobles_lost[6]`, `kings_died`, `princes_died`, `family_hired` | двор против прошлого такта (`court_seen`), `FamilyEvent` (Q10) |
| | `probes` | число проб (делитель средних) |

## Очки (`category_scores`, `total_score`, `SimWorld::score_card`) — exe `FUN_006a48a0`

```
Армия      = (((Conquest − CitiesLost + Turned)·2 + Won + Close)·2 + Battles + Plunder) + доля(армия)
Экономика  = GoldE/5000 + GoldS/5000 + PietyE/500 + PietyS/500 + BooksE/100 + BooksS/100 + Buildings + доля(экономика)
Дипломатия = e + (Relation/Probes + 1000)/10 + Marriages·5 − VassalExp/1000 + VassalInc/5000 + Peaces + PropsRcvd + Trades
             + доля(дипломатия), где
             a = (CeasedVassal − BecameVassal)·2;  b = (a − VassalsLost)·2;  c = (b − Dishonor + VassalsGot)·2;
             d = (c − Wars − BreakPacts − BreakTrades + PropsAccepted)·2;  e = (d + PropsRcvdAccepted + Props + Pacts)·2
Шпионаж    = (SpyActions − SpiedSuccess − SpiedImprison − SpiedSuccInf)·2 + ((SpySuccess − SpiedActions)·2 + SpySuccInf)·5
             + SpySuccessGold/2500 − SpyGold/5000 + SpyImprison·3 − SpiedInf + SpyInf
Вера       = ((Crusades + Popes)·2 + ReligionChanged)·5 + RealmsConverted·2 + PietyS/50 + PietyE/100
Держава    = ((10 − Disorders)·5 + QuestsOk·2 − Imprisoned + Imprison)·2 + Power·5/Probes + Happiness/Probes − Rebels·3 + Quests
Знать      = Σ вес·(нанято − потеряно) + FamilyHired − KingsDied·5 − PrincesDied + двор(Σ вес·(звёзды+1))
Всего      = (Дипломатия + Знать + Шпионаж)·2 + Армия·5 + Экономика·3 + Держава + Вера
доля(x)    = рейтинг_игрока·100 / рейтинг_лидера
```

* Кнопка «Держава» (`btn_4`) показывает держава + вера (exe: +0x88 + +0x78); в разделе — строки `kingdom_*` и `rel_*`.
* Веса знати `NOBLE_WEIGHT` (exe `DAT_008679a8`): полководец 5, торговец 1, миссионер 2, мажордом 1, зодчий 1, шпион 2;
  слоты «Папа» 8 и «Патриарх» 10 у нас не рыцари двора (флаг `NOBLES_POPE`).
* Рейтинги (упрощены, флаги `RATING_*`): армия — сила армий в поле ×2 + гарнизоны + 8000 за город с замком
  (`RATING_MIL_FIELD_MUL`, `RATING_MIL_TOWN`); экономика — казна + (Σ(12 + замок + постройки) + (доход + население)·10)·10
  (`RATING_ECON_TOWN_BASE`); дипломатия — по живым державам (провинции + 5) × множитель договора (война −8, торговля ×2,
  пакт ×4, союз ×12) × (1000 ± отношение)/100. Места — по убыванию рейтинга; «Престиж в Европе» — по сумме трёх мест
  (флаг `RANK_TOTAL`: в exe четвёртый список +0x58 не разобран).
* Места печатаются с 1 (`POSITION_ONE_BASED`; exe печатает индекс с 0). Строка `dipl_eval` («Хорошо/Средне/Плохо») в exe
  не выводится — и у нас нет.

## Окно «Счёт игры» (`Screen::Score`)

Фон `stats/background.bmp` (1024×768), круглые кнопки `stats/button1…8.rle` (3×2 кадра 85×85: 0 — обычный, 2 —
выбранный) на местах `stats.in2` (x 102 / 844, y 187 + 110·i): слева Армия (мечи), Экономика (монеты), Дипломатия (рука),
Шпионаж (маски); справа Держава (сокровища), Знать (мешок), Всего (пустая); подпись «Армия / 50» (`scorewnd;btn_0…5`,
`btn_big_pic`) — у края экрана. Список 240,99,546,595: заголовок раздела и строки `scorewnd;*` в порядке exe; «Всего» —
четыре десятки (армия, экономика, дипломатия, престиж), своя держава золотом с «(вы)», вне десятки — отдельной строкой.
Внизу — держава, концовка и игровое время. «Выход» (стрелка 861,687) / Esc → главное меню. Соответствие кнопок и
картинок — интерпретация (в exe окно `CScoreWnd` строит кнопки кодом).

## Сохранение и загрузка

* Формат — свой JSON (`sim/save.rs`, `docs/ENGINE.md` «Старт кампании и сохранения»): сохранения оригинала `.save` —
  двоичный дамп объектов движка, читать их ремейк не будет (флаг решения: свой формат). Новое поле мира `endgame`
  (`#[serde(default)]`): старые сохранения читаются, концовки в них нет (тест).
* Окно «Сохранить игру» (`save_dlg.in2`, 299,163): список (дата, название; колесо — прокрутка), поле названия (`maxchars
  60`, по умолчанию «держава, эпоха — такт N»), «Сохранить» / Enter — новый слот или выбранный (перезапись с
  `confirmation;msg_overwrite_save_game`), «удалить» (`msg_delete_save_game`), «закрыть» / Esc. Окно «Сохраненные игры» в
  партии (`load_dlg.in2`) — то же без поля, загрузка с `msg_sure_load`. С главного меню — прежний список на камне
  «Одного игрока». Подтверждения — `confirm_dlg.in2` (297×171 по центру, «Да» / «Нет», Enter / Esc). Пока открыты окна
  сохранения и подтверждение отставки, мир стоит (`dialog_pause`), закрыли — как было.
* Хранилище (`campaign::storage`): `save_to(save, data, slot)` (переписать слот — запись оглавления встаёт новейшей),
  `delete(slot)`, `get_raw`/`set_raw`; запись оглавления — `saved_at` (местное время браузера через `js_sys::Date`, на
  нативе UTC). Запросы: `Request::SaveAs { name, slot }`, `Request::Autosave`, прежние `Save`/`Load`/`ToMenu`.
* **Автосохранение** — игровое время: у оригинала таймер `autosave` — объект партии, пишется в сохранение (exe
  `FUN_005c0f70`). Интервал — переключатели окна «Настройки» `autosave_none` / `autosave_int_1…3` = выкл. / 15 / 30 / 60
  мин (`prefs.txt`); выбор хранится **отдельно от сохранений** — `localStorage` `koh.prefs` (`{"minutes":15}`), умолчание —
  выкл. (`AUTOSAVE_DEFAULT_MINUTES`; умолчание оригинала не установлено). Срок — `SimWorld::autosave_due(minutes)`
  (`endgame.autosave_ms` — последнее автосохранение / загрузка), слот `koh.save.auto` переписывается, сообщение внизу
  «Автосохранение: …». Вне партии и после концовки не срабатывает.

## Флаги

| Флаг | Значение | Смысл |
|---|---|---|
| `CONQUEST_VASSALS_COUNT` | `false` | земли вассалов не засчитываются в военную победу |
| `MINOR_PICTURE` (док.) | `end_castleprotect` | картина малой победы |
| `NOBLE_WEIGHT` | 5,1,2,1,1,2 | веса профессий (exe) |
| `NOBLES_POPE` (док.) | — | слоты Папы/Патриарха exe не ведутся |
| `RATING_MIL_FIELD_MUL`, `RATING_MIL_TOWN` | 2, 8000 | рейтинг армии |
| `RATING_ECON_TOWN_BASE` | 12 | рейтинг экономики |
| `RATING_DIPL_WAR/TRADE/NAP/ALLIANCE` | −8, 2, 4, 12 | рейтинг дипломатии |
| `RANK_TOTAL` (док.) | сумма мест | «Престиж в Европе» |
| `SPY_GOLD`, `PIETY_NET` (док.) | — | золото шпионов = 0; набожность/книги по знаку разности за такт |
| `AUTOSAVE_MINUTES` | 0, 15, 30, 60 | интервалы окна настроек |
| `AUTOSAVE_DEFAULT_MINUTES` | 0 | автосохранение по умолчанию выкл. |
| `POSITION_ONE_BASED` | `true` | места с 1 (exe — с 0) |

## Хуки

* Ядро: `SimWorld::end_game(kind)`, `ending_check()`, `game_over()`, `score_card(t)`, `court_value(k)`, `rating_*`,
  `autosave_due(minutes)`, `mark_autosaved()`, `stat_quest(id, success)`; `pub(crate) stat_proposal` (из
  `diplomacy_world::propose` / `answer_offer`), `endgame_tick` (из `tick`), `endgame_observe` (из `ticks_with_armies`).
  Курсор событий `Endgame.cursor` сбрасывает `take_events`.
* Игра: `endgame::own_screen`, `AutosavePrefs::{radio_minutes, set}`, `campaign::{save_name, toast}`,
  `MinorVictory.accepted` (Q8) → `end_game(Minor)`; `Screen::{End, Score, Save, LoadDlg, Retire}` в `front.rs`.
* Отладка: **Shift+Z** — все провинции игроку (`conquer`) → военная победа; **Shift+A** — автосохранение сейчас (если
  включено в настройках). Лог для смоука: «концовка: …», «счёт: …», «автосохранение в koh.save.auto», «сохранено в …»,
  «загружено …», «счёт: выход в главное меню».

## Смоук

`python3 web/serve.py 8123 web/dist` + `URL=http://127.0.0.1:8123 node web/smoke_q22.cjs docs/smoke/q22` (22 кадра): старт →
«Сохранить игру» (название с клавиатуры) → перезапись слота с подтверждением → «Сохраненные игры» в партии (загрузка с
подтверждением) → «Настройки»: автосохранение 15 мин → Shift+A → окно сохранений с автосохранением → «Отставка» →
картина «Отставка!» → «Далее...» → «Счёт игры» (Всего, Армия, Знать) → главное меню → загрузка автосохранения со
стартового экрана → Shift+Z → «Победа!» → счёт (Всего, Экономика, Держава) → главное меню.

## Открыто

* Рейтинги exe упрощены (поля провинции +0x130 и державы +0xec не опознаны) — калибровка в VM.
* «Оценка» перед боем (+0xa4) для «безнадёжных сражений» — перевес людей на начало боя.
* Золото шпионов, Папа/Патриарх из рыцарей, малая победа своей картиной — нет данных.
* Окно «Сохраненные игры» с главного меню — прежний список Q4 на камне (окно `load_dlg.in2` у оригинала там же,
  `outgame_pos 181,183`).
