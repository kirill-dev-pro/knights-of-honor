# Вера (Q12): как устроено ядро

Код:
- `src/sim/religion.rs`: таблицы `RelTables`, чистые формулы, состояние и события.
- `src/sim/religion_world.rs`: действия на `SimWorld`, такт и хуки.
- Тесты: `src/sim/religion_tests.rs`.

UI: `src/game/religion.rs`. Окно «Церковь» открывается клавишей C. Религиозный вид (Num4) окрашивает
карту по живой вере держав. У столиц отлучённых и автокефальных держав горит пламя; значок рисуется
процедурно.

Состояние хранится в поле `SimWorld::religion` (`#[serde(default)]`) и сохраняется вместе с миром.
Старые сохранения читаются: вера заводится на первом такте (`init_religion`). Случайность берётся только
из потока `Stream::Religion` (11), поэтому ход игры зависит только от зерна.

## Откуда числа

Ключи берутся из `docs/data/json-full/constants.json` (`econst`, версия **1.05**). Модификаторы вер
(золото, книги, благочестие, мораль) читаются из `religion/modifiers.in2` через `SimTables::religion_mod`.
Имена пап лежат в `religion.json` → `pope_names` (`SimTables::pope_names`). Смысл ключей взят из раздела
разбора «Четыре веры…» (строки 564–627).

Значения модификаторов соответствуют 1.05, а не демо:
- зависимое православие даёт +10 % золота, а не +20;
- язычники получают мораль +2;
- отлучённые получают мораль −2.

| Ключ | Значение | Где используется |
|---|---|---|
| MissionaryPiety / GoldPerTownLevel / GoldPerMonastery | 1000 / 1000 / 2000 | `convert_cost` |
| MissionaryTimePerTownLevel / TimePerMonastery | 10 000 / 10 000 мс | срок обращения |
| MissionaryFailBase / PerStar / PerKingStar | 75 / 10 / 5 | `convert_fail_pct` |
| MissionaryKillBase / PerStar / PerKingStar | 80 / 10 / 10 | `convert_kill_pct` |
| MissionaryAdoptBooksPerNostalgy | 100 | `adopt_cost` |
| PopConvertTime | 1 800 000 мс | срок лоялистов (бунт); «взятие власти» короче — 5 минут (`AUTHORITY_MS`, `x:665750`, Q38) |
| RealmConvertGold / RealmConvertPiety | 6000 / 1000 | «Взять власть» (`take_authority`): золото — за вычетом прошедшего (`x:65c3c0`) |
| ChangeRelPiety | 1000 | смена государственной веры |
| ChangeRelNonPaganRealmsNum / PaganRealmsNum | 30 % / 1 | `change_need` |
| ChangeRelNonPaganGoldPerLevel / PaganGoldPerLevel | 100 / 20 | `change_cost`, × Σ уровней городов |
| ChangeRelNonPaganPercPerKingSkill | 30 | откол: 100 − 30 × талант |
| ChangeRelPaganPercPerPaganRealm / PerPaganKingSkill | 10 / 20 | откол у язычника |
| ChangeRelNonPaganOldRelRelation / NewRelRelation | −500 / +300 | прежние и новые единоверцы |
| ChangeRelPaganNewRelRelation | +500 | новые единоверцы язычника |
| ChangeRelKPDrop | −5 | Сила при смене веры |
| CathDonatePiety / PopeRel / NERel | 1000 / +200 / +50 | «Пожертвовать» |
| CathAskPiety / PopeRel / NERel | 1000 / +1000 / +100 | «Просить прощения» |
| cexThreshold / cexRestoreThreshold | −5 / −2 | отлучение и прощение |
| cexKRelDiv / cexKRelBonusMul | 100 / 1 | `excom_score`: отношение к папе ÷ 100 |
| cexStartedWarsMul / cexCathedralBonus | −2 / +5 | войны против католиков, соборы |
| cexCathErrExpTime / cexCathErrExpVal | 300 000 мс / 1 | «ошибки» тают к нулю |
| cexCheckTime{Min,Max} / cexRestoreCheckTime{Min,Max} | 20–40 мин / 5–10 мин | таймеры проверки |
| cCrusadeThreshold / cCrusadeCheckTime{Min,Max} | 10 / 5–10 мин | счёт похода |
| cCatholicExValue / cMuslimValue / cPaganValue | 2 / 5 / 5 | `crusade_base` |
| cOrthodoxDepValue / cOrthodoxIndepValue | 2 / 0 | `crusade_base` |
| cCatholicRealmUnder{Muslim,Pagan,Orthodox} / cOrthodoxRealmUnderIslam | 3 / 3 / 1 / 1 | `crusade_province` |
| cWarsAgainstCatholic | 3 | счёт похода за войну против католика |
| cPlayerCrusadePiety | 1000 | папа зовёт игрока вести поход |
| cCathPlayerAgreeRelNE / RefuseRelNE / RefuseErrPoints / RefuseRelTarget | +100 / −100 / −3 / 500 | ответ на просьбу |
| ccConvPercPerKingSkill / ccTime{Min,Max} | 20 / 10–30 мин | собор обращает свою провинцию |
| PaganJoinBasePerc / PercPerKingStar / RecalcTime{Min,Max} | 30 / 10 / 3–5 мин | язычники принимают веру |
| rc_pne_p / rc_pne_c | 1000 / 200 | новый папа: держава и католики |
| rc_pe_gnfp_lpr_p / rc_pe_gnfp_lpr_c | 1000 / 200 | Рим возвращён папе |
| rc_pe_gfp_lpr | −800 | папство уничтожено: католики к захватчику |
| OrthodoxChurchIndPiety / IndGoldPerRealm | 1000 / 1000 | `autocephaly_cost` |
| OrthodoxChurchIndSubordKingdomsRel / DepSubordKingdomsRel | −500 / +300 | автокефалия и «преклонить колено» |
| OrthodoxChurchIndByzantiaWarThreshold | 500 | Византия объявляет войну |
| MuslimJihadPiety / MuslimJihadGold | 1000 / 1000 | объявление джихада |
| JihadLFE{Min,Max}Time / JihadLFERange | 7–15 с / 700 | воин в поле |
| JihadMosqueLFE{Min,Max}Time | 60–120 с | воин из мечети |

`cexCathDifRel` и `OrthodoxHQTotalIncPerc` (10 %, доход Византии от зависимых)
не используются: из разбора не ясно, на что влияют первые два, а доход по державам считается в экономике
(хук на потом).

## Формулы

- **Обращение клириком-наместником** (`start_conversion`):
  - Цена: благочестие `MissionaryPiety`. Золото: 1000 × уровень города + 2000 × (монастыри + иноверные церкви).
  - Срок: 10 с × уровень + 10 с × те же постройки.
  - По окончании бросается провал: `75 − 10★ − 5 × талант «Вера» короля`.
  - При провале бросается гибель клирика: `80 − 10★ − 10 × талант`. Причина смерти — `DeathCause::Martyred`.
- **Ассимиляция** (`adopt_population`): 100 книг за каждое очко ностальгии. Ностальгия снимается.
- **Взять власть** (`take_authority`): 6000 золота + 1000 благочестия; доступно, пока идут лоялисты
  (`loyalists_ms > 0`).
- **Смена государственной веры** (`change_religion`):
  - Новой вере нужно ⌈30 % провинций⌉; язычнику хватает одной.
  - Цена: 1000 благочестия + золото за уровни городов.
  - Сила −5. Прежние единоверцы −500, новые +300 (у язычника +500).
  - Каждая провинция иной веры, кроме столицы, откалывается с шансом `change_spin_pct`. В ней поднимается
    `RebelArmy` и приходит событие `RebelsRose`.
- **Счёт отлучения** (`excom_score`): `отношение к папе ÷ 100 − 2 × войны против католиков + 5 × соборы + ошибки`.
  - Отлучение при счёте ≤ −5, прощение при ≥ −2.
  - Отлучённая держава получает мораль −2 (модификатор) и пламя на карте.
- **Счёт похода** (`crusade_score`): вес веры цели + Σ провинций под «чужой» верой + 3 × войны против католиков.
  - Поход объявляется при ≥ 10. Его ведёт сильнейший неотлучённый католик (`crusade_leader`).
- **Выборы папы** (`elect_pope`):
  - Кандидаты — клирики 5★ при дворах неотлучённых католиков.
  - Вес кандидата: рейтинг Силы его державы + 10 за звезду.
  - Если кандидатов нет, папу назначает Ватикан (имя берётся из `pope_names`).
- **Автокефалия** (`declare_autocephaly`): 1000 благочестия + 1000 золота × провинции. Клирик становится патриархом.
- **Собор** (`cathedral_tick`): обращает свою провинцию с шансом 20 × талант раз в 10–30 мин.
- **Языческие провинции** (`cathedral_tick`): принимают веру владельца с шансом 30 + 10 × талант раз в 3–5 мин.
- **Джихад** (`declare_jihad`):
  - Объявить можно только в обороте от иноверца (`defending_from_infidel`).
  - Цена: 1000 благочестия + 1000 золота.
  - Пока идёт джихад, благочестие не копится.
  - Воины копятся в очереди `take_jihad_spawns`.

## Флаги: решения, для которых нет данных

| Флаг | Решение |
|---|---|
| `FLAG_POPE_LIFE` | Папа и патриарх живут 30–60 мин игрового времени: последняя треть жизни члена семьи (90 мин) |
| `FLAG_CRUSADE_TIME` | Поход длится 30 мин (1 800 000 — первый параметр чуда `crusade` в `religion.in2`) |
| `FLAG_JIHAD_KP` | Джихад отнимает Силу: −1 при объявлении и −1 каждые 10 мин |
| `FLAG_JIHAD_CAP` | В очереди на появление копится не больше 40 воинов |
| `FLAG_CRUSADE_OFFER_TTL` | Просьба папы ждёт ответа 2 мин, по истечении считается отказом |
| `FLAG_FOREIGN_CHURCH` | Иноверная церковь, мечеть или собор удорожает обращение так же, как монастырь |
| `FLAG_ADOPT_CLERIC` | Ассимиляцию, как и обращение, проводит клирик-наместник |
| `FLAG_ADOPT_CULTURE` | Ассимиляция снимает ностальгию; культура жителей не меняется |
| — | «Взять власть» — уже не флаг: 5 минут после взятия, и всё это время провинция не даёт ничего (`x:665750`, `x:65d2e0`, Q38) |
| `FLAG_PAGAN_SPIN` | Откол у язычника: языческие провинции × 10 − 20 × талант |
| `FLAG_SPIN_OFF` | Откол означает мятеж за независимость; столица не откалывается |
| `FLAG_ASK_NOW` | После просьбы о прощении счёт проверяется сразу |
| `FLAG_EXCOM_COST` | Отлучение через своего папу стоит 1000 благочестия (цена чуда `excommunication`) |
| `FLAG_ABUSE` | Отлучение цели, чей счёт ≥ `cexRestoreThreshold`, — злоупотребление: папа выходит из-под контроля и отлучает самого отлучающего |
| `FLAG_POPE_WEIGHT` | Вес кандидата в папы: рейтинг Силы + 10 за звезду |
| `FLAG_REFUSE_FRIEND` | Если отношение с целью ≥ 500, отказ вести поход обходится без «ошибок» |
| `FLAG_AI_CRUSADE` | ИИ всегда соглашается вести поход; характеры веры появятся в Q21 |
| `FLAG_BYZ_WAR` | Византия объявляет войну автокефалисту, если её отношение к нему ниже 500 |

Ещё два решения без данных:
- Язычники не копят благочестие. Для этого в `refresh` стоит хук `piety_stopped`; он же останавливает
  благочестие на время джихада.
- Византия — владелец Фракии (`orthodox_hq_province`), но только если он православный. В Высоком периоде
  Фракия у католиков-латинян, и Византии нет.

## Хуки

- `SimWorld::tick` вызывает `religion_tick` после `diplomacy_tick`. Внутри идут обращение, собор, язычники,
  папа, отлучение, поход, патриарх и джихад.
- `refresh`: при `piety_stopped(k)` благочестие державы равно 0.
- `declare_war` → `religion_on_war`: война против католика считается в счёте отлучения; война самого
  похода не считается.
- `make_peace` → `religion_on_peace`.
- `conquer` → `religion_on_capture`. Захват Рима разрушает папство (католики −800); `return_rome`
  возвращает Рим.
- Новое событие `SimEvent::Religion(ReligionEvent)` и новая причина смерти `DeathCause::Martyred`.
- Polit-вид: `game/polit.rs` перекрашивает LUT через `religion::recolor_lut`, когда фильтр — «Религии».

## Что оставлено на потом

- Бои похода и джихада. Поход — это война лидера с целью, но армий у похода нет: это Q14, Q15 и Q21.
  Q14 забирает воинов джихада через `take_jihad_spawns`. Q15 берёт мораль веры через `religion_morale`.
- Правило «отлучённого можно атаковать без потерь отношения» пока только опрашивается через
  `excommunicated()`. Его применение — на стороне дипломатии и ИИ (Q18, Q21).
- Характеры веры у ИИ: согласие на поход, просьбы о прощении, решение об автокефалии (Q21).
- Временные флаги стоит сверить с исходными данными (Q23d).
