//! События (Q20, веха M6): свой планировщик, 13 квест-событий `Quests/questinfo.ini`, 16
//! «воссоединений» `Quests/unite_*.ini`, отношения — дипломатия Q11 ([`super::diplomacy`]), журнал.
//!
//! **Почему свой планировщик.** В 1.05.1532 менеджер заданий заводит таймер `id 11000` на 5000 мс
//! игрового времени, бросает `r = Random(1, 1000)` и смотрит только тип 13 `CQEUniteRegion`
//! (`cmp edi, 0xd`): остальные 14 типов не запускаются никогда, отсюда 0 из 13 за 69 минут Q23b
//! (`docs/calibration/exe-notes.md` §4). Код готовности (`CanStart`) у событий в exe есть, отключён только
//! запуск. Ремейк снимает фильтр `тип == 13` и в остальном повторяет обработчик `FUN_0064bdc0`:
//!
//! ```text
//! раз в 5000 мс игрового времени:
//!     r = Random(1, 1000)                       — одно число на все типы
//!     для каждого типа: если now − последняя_проверка ≥ check_time и r ≤ probability
//!         последняя_проверка = now
//!         если now − последний_запуск ≥ spawn_time и готово(тип): кандидат
//!     из кандидатов — один равновероятно; запуск; последний_запуск = now
//! старт партии: последний_запуск = first_time − spawn_time (первое — не раньше first_time)
//! ```
//!
//! Цена/награда свитка — `FUN_0064fc90` / `FUN_0064fd50`:
//! `⌊(percent × (запас + 15 × прирост за такт) / 100 + base) / 100⌋ × 100` (доход учитывается, если ≥ 1).
//!
//! Готовность каждого из 13 событий, кандидаты и эффекты выборов — [`super::events_quests`],
//! воссоединения — [`super::events_unite`], тексты свитков и журнал по-русски — [`super::events_text`].
//! Всё состояние — [`EventEngine`] (serde: сохраняется и грузится отдельно от `SimWorld`), RNG — свой
//! поток от зерна мира и номера проверки: один `seed` и одни действия дают одни события.
//!
//! Решения, которых нет ни в данных, ни в exe, помечены флагами (`ЗАГЛАВНЫЕ`, сводка — `docs/EVENTS.md`).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::data::world::{Period, WorldData};

use super::court::KnightId;
use super::rng::SimRng;
use super::tables::{Faith, SimTables};
use super::world::SimWorld;

/// Период таймера менеджера заданий (exe: `FUN_0064b950`, таймер `id 11000`, 5000 мс игрового времени).
pub const CHECK_PERIOD_MS: u64 = 5_000;
/// «Доход за две минуты» = 15 тактов (exe: `gold + 15 × income`; комментарий `questinfo.ini`).
pub const INCOME_TICKS: i64 = 15;
/// Больше стольких проверок за один вызов не догоняем (вкладка в фоне).
const MAX_CHECKS_PER_UPDATE: u64 = 4_000;
/// Итоговые свитки (успех, провал, «воссоединение состоялось») сами гаснут через 5 мин (`NOTICE_TTL`).
pub const NOTICE_TTL_MS: u64 = 5 * 60_000;
/// Отклонённое воссоединение снова предлагается не раньше чем через 30 мин (`UNITE_REOFFER`).
pub const UNITE_REOFFER_MS: u64 = 30 * 60_000;
/// Журнал хранит столько последних записей.
const JOURNAL_CAP: usize = 2_000;

// ---------------------------------------------------------------------------------------------
// типы событий
// ---------------------------------------------------------------------------------------------

/// Тип события = порядок секций `questinfo.ini` = тип движка (виртуальная +0xc, exe-notes §4: 0, 1, 2, 5,
/// 6, 7, 8, 12, 13, 14 сверены по коду, остальные — по порядку секций).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum EventKind {
    Plague = 0,
    Marriage = 1,
    LosingWar = 2,
    GetRealm = 3,
    ExiledKnight = 4,
    Dowry = 5,
    KillKing = 6,
    MinorityPay = 7,
    Revolt = 8,
    Grail = 9,
    ReligionWar = 10,
    Famine = 11,
    StopTrade = 12,
    UniteRegion = 13,
    DiplomacyShift = 14,
}

impl EventKind {
    pub const ALL: [EventKind; 15] = [
        EventKind::Plague,
        EventKind::Marriage,
        EventKind::LosingWar,
        EventKind::GetRealm,
        EventKind::ExiledKnight,
        EventKind::Dowry,
        EventKind::KillKing,
        EventKind::MinorityPay,
        EventKind::Revolt,
        EventKind::Grail,
        EventKind::ReligionWar,
        EventKind::Famine,
        EventKind::StopTrade,
        EventKind::UniteRegion,
        EventKind::DiplomacyShift,
    ];

    /// 13 квест-событий игрока (без `UniteRegion` и `DiplomacyShift`).
    pub const QUESTS: [EventKind; 13] = [
        EventKind::Plague,
        EventKind::Marriage,
        EventKind::LosingWar,
        EventKind::GetRealm,
        EventKind::ExiledKnight,
        EventKind::Dowry,
        EventKind::KillKing,
        EventKind::MinorityPay,
        EventKind::Revolt,
        EventKind::Grail,
        EventKind::ReligionWar,
        EventKind::Famine,
        EventKind::StopTrade,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    /// Имя секции `questinfo.ini` (= класс движка).
    pub fn class(self) -> &'static str {
        match self {
            EventKind::Plague => "CQEPlague",
            EventKind::Marriage => "CQEMarriage",
            EventKind::LosingWar => "CQELosingWar",
            EventKind::GetRealm => "CQGetRealm",
            EventKind::ExiledKnight => "CQExiledKnight",
            EventKind::Dowry => "CQEDowry",
            EventKind::KillKing => "CQKillKing",
            EventKind::MinorityPay => "CQEMinorityPay",
            EventKind::Revolt => "CQERevolt",
            EventKind::Grail => "CQGrail",
            EventKind::ReligionWar => "CQReligionWar",
            EventKind::Famine => "CQFamine",
            EventKind::StopTrade => "CQEStopTrade",
            EventKind::UniteRegion => "CQEUniteRegion",
            EventKind::DiplomacyShift => "CQEDiplomacyShift",
        }
    }

    pub fn from_class(c: &str) -> Option<EventKind> {
        EventKind::ALL.into_iter().find(|k| k.class() == c)
    }

    /// Ключ текстов (`Texts/quests/event_<key>.ini`, `Texts/_DEV_/quest_<key>_*.ini`) и иллюстрации.
    pub fn key(self) -> &'static str {
        match self {
            EventKind::Plague => "plague",
            EventKind::Marriage => "marriage",
            EventKind::LosingWar => "losingwar",
            EventKind::GetRealm => "getrealm",
            EventKind::ExiledKnight => "exiledknight",
            EventKind::Dowry => "dowry",
            EventKind::KillKing => "killking",
            EventKind::MinorityPay => "minoritypay",
            EventKind::Revolt => "revolt",
            EventKind::Grail => "grail",
            EventKind::ReligionWar => "religionwar",
            EventKind::Famine => "famine",
            EventKind::StopTrade => "stoptrade",
            EventKind::UniteRegion => "unite",
            EventKind::DiplomacyShift => "diplomacyshift",
        }
    }

    /// Задание `CQuest` (предложение → выполнение → итог), а не событие `CQE*` с одним выбором.
    pub fn is_quest(self) -> bool {
        matches!(
            self,
            EventKind::GetRealm
                | EventKind::ExiledKnight
                | EventKind::KillKing
                | EventKind::Grail
                | EventKind::ReligionWar
                | EventKind::Famine
        )
    }

    /// События войны: готовность зависит от состояния войн, а смена войн (объявление, мир, потеря
    /// провинции на войне) пропускает бросок `r ≤ probability` на ближайшей проверке (`WAR_DRIVEN`).
    pub fn war_driven(self) -> bool {
        matches!(
            self,
            EventKind::LosingWar | EventKind::ReligionWar | EventKind::StopTrade
        )
    }
}

// ---------------------------------------------------------------------------------------------
// таблицы
// ---------------------------------------------------------------------------------------------

/// Запись `questinfo.ini` (загрузчик `FUN_0064ba60`; умолчания — его же). Время — в мс.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestInfo {
    pub kind: EventKind,
    /// ‰ на бросок `Random(1, 1000)`.
    pub probability: i64,
    pub check_ms: u64,
    /// Пауза после запуска (`spawn_time`, мин).
    pub spawn_ms: u64,
    /// Сколько предложение ждёт ответа (`init_time`, мин).
    pub init_ms: u64,
    /// Срок задания после согласия (`running_time`, мин).
    pub running_ms: u64,
    /// Не раньше этой минуты партии (`first_time`; 0 = `spawn_time`).
    pub first_ms: u64,
    pub gold_base: i64,
    pub gold_percent: i64,
    pub piety_base: i64,
    pub piety_percent: i64,
}

impl QuestInfo {
    /// Цена/награда золотом (`FUN_0064fc90`).
    pub fn gold_for(&self, gold: i64, income_per_tick: i64) -> i64 {
        stake(self.gold_percent, self.gold_base, gold, income_per_tick)
    }

    /// Цена/награда благочестием (`FUN_0064fd50`).
    pub fn piety_for(&self, piety: i64, piety_per_tick: i64) -> i64 {
        stake(self.piety_percent, self.piety_base, piety, piety_per_tick)
    }
}

/// `⌊(percent × (запас + 15 × прирост) / 100 + base) / 100⌋ × 100`; прирост < 1 не учитывается, запас < 0
/// считается нулём (`STAKE_NEGATIVE`).
pub fn stake(percent: i64, base: i64, stock: i64, per_tick: i64) -> i64 {
    let inc = if per_tick >= 1 {
        INCOME_TICKS * per_tick
    } else {
        0
    };
    let v = percent * (stock.max(0) + inc) / 100 + base;
    v.max(0) / 100 * 100
}

/// Отношение из `unite_*.ini [relation_N]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UniteRelation {
    pub with: String,
    pub delta: i64,
    /// 0 мир, 1 война, 2 пакт, 4 союз, −1 не трогать.
    pub stance: i64,
}

/// `unite_*.ini`: кто, где и при каких условиях объединяет регион и что получает.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UniteDef {
    pub key: String,
    pub file: String,
    /// Текст свитка: `event_unite` или `event_unite_fr` (Франция, Германия, Бургундия — «восстановить»).
    pub event_id: String,
    pub periods: Vec<Period>,
    pub calc_for: Vec<String>,
    pub has_realms: Vec<String>,
    pub kingdoms_not_exist: Vec<String>,
    /// Пусто — вера любая.
    pub religion: Vec<Faith>,
    /// `religion_is` записан в `[info]`, а не в `[conditions]` (`UNITE_RELIGION_INFO`: считаем условием).
    pub religion_in_info: bool,
    pub rename: Option<String>,
    pub rename_type: Option<String>,
    pub rename_king: Option<String>,
    pub rename_king_title: Option<String>,
    pub rename_queen_title: Option<String>,
    pub add_gold: i64,
    pub add_piety: i64,
    pub add_books: i64,
    pub add_power: i64,
    pub join_realms: Vec<String>,
    pub flag: Option<u32>,
    pub politcolor: Option<u8>,
    pub relations: Vec<UniteRelation>,
}

/// Отношения событий (`econst Rel*`). Какое `Rel*` стоит за `<REL>` каждого свитка, в данных не сказано —
/// выбор по смыслу строки, флаг `EVENT_REL` (таблица — `docs/EVENTS.md`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelConst {
    /// `RelMarriage` 100: свадьба, приданое.
    pub marriage: i64,
    /// `RelBreakMarriage` 200: отказ в приданом.
    pub break_marriage: i64,
    /// `RelDishonorMarriage` 100: скандал, требование компенсации.
    pub dishonor_marriage: i64,
    /// `RelGoldTribute2` 100: помощь золотом (чума, компенсация).
    pub gold_help: i64,
    /// `RelJoinWar` 100: вступление в чужую войну и отказ в нём.
    pub join_war: i64,
    /// `RelTradeSign` 10 / `RelTradeBreak` 200.
    pub trade_sign: i64,
    pub trade_break: i64,
    /// `RelHonorAlliance` 100 / `RelDishonorAlliance` 300: выполненное и сорванное обещание.
    pub honor: i64,
    pub dishonor: i64,
    /// `RelCapture` 100: голова изгнанника.
    pub capture: i64,
    /// `RelPeace` 100: независимость провинции «в друзьях».
    pub peace: i64,
}

impl RelConst {
    fn from_econst(t: &SimTables) -> Self {
        let g = |k: &str, d: i64| t.econst_raw.get(k).copied().unwrap_or(d);
        Self {
            marriage: g("RelMarriage", 100),
            break_marriage: g("RelBreakMarriage", 200),
            dishonor_marriage: g("RelDishonorMarriage", 100),
            gold_help: g("RelGoldTribute2", 100),
            join_war: g("RelJoinWar", 100),
            trade_sign: g("RelTradeSign", 10),
            trade_break: g("RelTradeBreak", 200),
            honor: g("RelHonorAlliance", 100),
            dishonor: g("RelDishonorAlliance", 300),
            capture: g("RelCapture", 100),
            peace: g("RelPeace", 100),
        }
    }
}

/// Таблицы событий: `questinfo.ini` (15 типов по порядку) и 16 `unite_*.ini` из `data/events.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventTables {
    /// По [`EventKind::index`].
    pub quests: Vec<QuestInfo>,
    pub unite: Vec<UniteDef>,
    pub rel: RelConst,
}

/// Вера из `unite_*.ini`: в файлах встречаются `Ortodox`, `othodox`, `Catholic`, `muslim`.
pub fn parse_faith_loose(s: &str) -> Option<Faith> {
    let l = s.trim().to_ascii_lowercase();
    if let Some(f) = Faith::parse(&l) {
        return Some(f);
    }
    if l.starts_with("ort") || l.starts_with("oth") {
        return Some(Faith::Orthodox);
    }
    if l.starts_with("cath") {
        return Some(Faith::Catholic);
    }
    if l.starts_with("mus") || l.starts_with("isl") {
        return Some(Faith::Muslim);
    }
    if l.starts_with("pag") {
        return Some(Faith::Pagan);
    }
    None
}

fn period_from_key(k: &str) -> Option<Period> {
    [Period::Early, Period::High, Period::Late]
        .into_iter()
        .find(|p| p.key() == k)
}

impl EventTables {
    /// `events` — `data/events.json` (`web/prepare_events_assets.py`); `Rel*` — из уже загруженного `econst`.
    pub fn from_json(events: &[u8], t: &SimTables) -> Result<Self, String> {
        let v: Value = serde_json::from_slice(events).map_err(|e| format!("events.json: {e}"))?;
        let i = |o: &Value, k: &str| o.get(k).and_then(Value::as_i64).unwrap_or(0);
        let s = |o: &Value, k: &str| o.get(k).and_then(Value::as_str).map(str::to_owned);
        let strs = |o: &Value, k: &str| -> Vec<String> {
            o.get(k)
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default()
        };
        let mut quests: Vec<QuestInfo> = Vec::new();
        for q in v["quests"].as_array().ok_or("events.json: нет quests")? {
            let class = q["class"].as_str().unwrap_or_default();
            let kind = EventKind::from_class(class)
                .ok_or_else(|| format!("events.json: неизвестный класс {class}"))?;
            let min = |k: &str| i(q, k).max(0) as u64 * 60_000;
            quests.push(QuestInfo {
                kind,
                probability: i(q, "probability"),
                check_ms: i(q, "check_time").max(0) as u64,
                spawn_ms: min("spawn_time"),
                init_ms: min("init_time"),
                running_ms: min("running_time"),
                first_ms: min("first_time"),
                gold_base: i(q, "gold_base"),
                gold_percent: i(q, "gold_percent"),
                piety_base: i(q, "piety_base"),
                piety_percent: i(q, "piety_percent"),
            });
        }
        quests.sort_by_key(|q| q.kind.index());
        if quests.len() != EventKind::ALL.len()
            || quests.iter().enumerate().any(|(n, q)| q.kind.index() != n)
        {
            return Err(format!(
                "events.json: нужно 15 записей questinfo по типам, есть {}",
                quests.len()
            ));
        }
        let mut unite = Vec::new();
        for u in v["unite"].as_array().ok_or("events.json: нет unite")? {
            let relations = u["relations"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .map(|r| UniteRelation {
                            with: s(r, "with").unwrap_or_default(),
                            delta: i(r, "delta"),
                            stance: r.get("stance").and_then(Value::as_i64).unwrap_or(-1),
                        })
                        .collect()
                })
                .unwrap_or_default();
            unite.push(UniteDef {
                key: s(u, "key").unwrap_or_default(),
                file: s(u, "file").unwrap_or_default(),
                event_id: s(u, "event_id").unwrap_or_else(|| "event_unite".into()),
                periods: strs(u, "periods")
                    .iter()
                    .filter_map(|p| period_from_key(p))
                    .collect(),
                calc_for: strs(u, "calc_for"),
                has_realms: strs(u, "has_realms"),
                kingdoms_not_exist: strs(u, "kingdoms_not_exist"),
                religion: strs(u, "religion")
                    .iter()
                    .filter_map(|f| parse_faith_loose(f))
                    .collect(),
                religion_in_info: u["religion_in_info"].as_bool().unwrap_or(false),
                rename: s(u, "rename"),
                rename_type: s(u, "rename_type"),
                rename_king: s(u, "rename_king"),
                rename_king_title: s(u, "rename_king_title"),
                rename_queen_title: s(u, "rename_queen_title"),
                add_gold: i(u, "add_gold"),
                add_piety: i(u, "add_piety"),
                add_books: i(u, "add_books"),
                add_power: i(u, "add_power"),
                join_realms: strs(u, "join_realms"),
                flag: u["flag"].as_u64().map(|x| x as u32),
                politcolor: u["politcolor"].as_u64().map(|x| x as u8),
                relations,
            });
        }
        Ok(Self {
            quests,
            unite,
            rel: RelConst::from_econst(t),
        })
    }

    pub fn quest(&self, k: EventKind) -> &QuestInfo {
        &self.quests[k.index()]
    }
}

// ---------------------------------------------------------------------------------------------
// состояние
// ---------------------------------------------------------------------------------------------

/// Стадия события.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    /// Свиток ждёт выбора (события `CQE*`, предложение задания). Истекает через `init_time`.
    Offer,
    /// Задание принято и идёт (`running_time`).
    Running,
    /// Итоговый свиток с одной кнопкой «Закрыть».
    Notice(Outcome),
}

/// Итог задания: суффикс текста `quest_<key>_<итог>.ini`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    Success,
    Fail,
    Expire,
    /// Предложение отозвано: игрок не ответил вовремя.
    NotTaken,
    /// «Изгнанный рыцарь»: казнён (`quest_exiledknight_cancel`).
    Cancel,
    /// Воссоединение у другой державы (`title_info`/`msg_info`).
    Info,
}

impl Outcome {
    pub fn suffix(self) -> &'static str {
        match self {
            Outcome::Success => "success",
            Outcome::Fail => "fail",
            Outcome::Expire => "expire",
            Outcome::NotTaken => "nottaken",
            Outcome::Cancel => "cancel",
            Outcome::Info => "info",
        }
    }
}

/// Одно событие или задание партии. Поля — «мешок» параметров свитка (кто, где, сколько).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveEvent {
    pub id: u32,
    pub kind: EventKind,
    pub phase: Phase,
    /// Кому адресовано (держава игрока; у воссоединения ИИ — сама держава ИИ).
    pub kingdom: usize,
    pub started_ms: u64,
    /// Срок текущей стадии (предложение / задание / итоговый свиток).
    pub deadline_ms: u64,
    /// `<KINGDOM>`: держава-отправитель (у «Изгнанного рыцаря» и «Убийства» — см. `enemy`).
    pub other: Option<usize>,
    /// `<ENEMY>` / `<ENEMYKINGDOM>` / `<KINGKINGDOM>`.
    pub enemy: Option<usize>,
    /// `<REALM>`.
    pub realm: Option<u16>,
    /// `<REALMS>` (приданое).
    pub realms: Vec<u16>,
    /// `<ENEMIES>` (приданое; прекращение торговли — с кем рвётся торговля).
    pub enemies: Vec<usize>,
    /// `<G>`, `<GOLD>`, `<FRONTGOLD>`.
    pub gold: i64,
    /// `<MOREGOLD>`, `<DONEGOLD>`.
    pub gold2: i64,
    pub piety: i64,
    /// `<REL>` (и `<REL1>` там, где одно число).
    pub rel: i64,
    /// `<REL2>` (второе число отношений свитка).
    pub rel2: i64,
    /// Рыцарь задания: изгнанник, монах, шпион.
    pub knight: Option<KnightId>,
    /// Вариант: «Брак» 0 = m2f, 1 = f2m; «Голод» — причина 0…3; «Грааль» — реликвия 0…4.
    pub variant: u8,
    /// Воссоединение: индекс в [`EventTables::unite`].
    pub unite: Option<usize>,
    /// Имена для свитка (супруги, король-цель, шпион) — из стартовой семьи до Q10 (`EVENT_PERSON_NAMES`).
    pub names: Vec<String>,
    /// Игрок уже видел свиток (иконка справа перестаёт мигать).
    pub seen: bool,
    /// Отладочный вызов (`debug_offer`, `Shift+E` / `Shift+U`): воссоединение принимается без проверки
    /// условий.
    #[serde(default)]
    pub debug: bool,
}

/// Новое имя державы после воссоединения (флаг, цвет политкарты, титулы).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KingdomRename {
    /// Ключ имени (`Scotland`) — падежи из `declension.json`.
    pub name: String,
    pub kingdom_type: Option<String>,
    pub king_title: Option<String>,
    pub queen_title: Option<String>,
    pub king_name: Option<String>,
    pub flag: Option<u32>,
    pub politcolor: Option<u8>,
    pub unite: String,
}

/// Что произошло — для журнала (`events.htm`-подход) и сверок Q23.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum JournalWhat {
    /// Событие предложено (свиток).
    Offered,
    /// Игрок выбрал кнопку.
    Chosen(u8),
    /// Задание завершилось итогом.
    Finished(Outcome),
    /// Предложение не дождалось ответа.
    Ignored,
    /// Воссоединение состоялось (у кого — `kingdom`).
    United,
    /// Убийство короля (`kingdom`) по заказу/мести `other`.
    KingKilled,
    /// Покушение не удалось.
    AssassinationFailed,
}

/// Запись журнала: когда, что и снимок «мешка» события (из него журнал пишет строку по-русски).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalEntry {
    pub at_ms: u64,
    pub what: JournalWhat,
    pub ev: ActiveEvent,
}

/// Отложенное покушение (месть за отказ в «Прекращении торговли», шпион «Убийства короля»).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Assassination {
    pub at_ms: u64,
    pub by: usize,
    pub target: usize,
    /// Шанс, %.
    pub chance: i64,
    /// Чьё задание закрывает (id события «Убийство короля»).
    pub quest: Option<u32>,
}

/// Дети стартовой семьи (`kings.json`) — заглушка династии до Q10 (`EVENT_FAMILY_STUB`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FamilyStub {
    pub king: Option<String>,
    pub princes: Vec<String>,
    pub princesses: Vec<String>,
}

/// Состояние событий партии: планировщик, активные события, отношения, переименования, журнал.
/// Сериализуется целиком (`to_json` / `from_json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventEngine {
    pub seed: u64,
    /// Выключатель (отладка, быстрый бой).
    pub enabled: bool,
    /// Игровое время следующей проверки.
    pub next_check_ms: u64,
    /// Сколько проверок прошло (номер потока RNG).
    pub checks: u64,
    /// Последний запуск по типу (может быть < 0: `first_time − spawn_time`).
    pub last_spawn_ms: Vec<i64>,
    pub last_check_ms: Vec<u64>,
    pub active: Vec<ActiveEvent>,
    pub next_id: u32,
    pub unite_done: BTreeSet<String>,
    /// Отклонённые воссоединения: ключ → когда можно снова.
    pub unite_declined: BTreeMap<String, u64>,
    // Q11: отношения держав живут в `SimWorld::diplomacy` (поле `relations` старых сохранений
    // игнорируется при чтении)
    pub renames: BTreeMap<usize, KingdomRename>,
    /// Провинции, которыми держава игрока когда-либо владела («бывшая наша»).
    pub held_by_player: BTreeSet<u16>,
    /// Войны на прошлой проверке: смена → `war_dirty`.
    pub last_wars: BTreeSet<(usize, usize)>,
    pub war_dirty: bool,
    pub assassinations: Vec<Assassination>,
    pub family: Vec<FamilyStub>,
    pub journal: Vec<JournalEntry>,
}

/// Ошибка выбора в свитке.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventError {
    NoEvent,
    BadButton,
    /// Кнопка недоступна (нет денег, места при дворе, провинции…).
    Disabled(&'static str),
}

/// Что сделал выбор.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChoiceResult {
    /// Выбор применён, свиток закрыт и событие ушло.
    Done,
    /// Задание принято или продолжено — свиток закрыт, иконка «задание идёт» осталась.
    Running,
    /// «Повременить» / «Закрыть»: свиток закрыт, событие ждёт (иконка справа).
    Deferred,
}

impl EventEngine {
    /// Состояние на старт партии: таймеры по `first_time`, дети стартовых семей (заглушка Q10).
    pub fn new(et: &EventTables, w: &SimWorld, wd: Option<&WorldData>) -> Self {
        let last_spawn_ms = et
            .quests
            .iter()
            .map(|q| q.first_ms as i64 - q.spawn_ms as i64)
            .collect();
        let family = w
            .kingdoms
            .iter()
            .enumerate()
            .map(|(k, _)| {
                wd.and_then(|wd| wd.period(w.period).kingdoms.get(k))
                    .and_then(|kd| kd.family.as_ref())
                    .map(|f| FamilyStub {
                        king: f.king.as_ref().map(|p| p.name.clone()),
                        princes: f.princes.iter().map(|p| p.name.clone()).collect(),
                        princesses: f.princesses.iter().map(|p| p.name.clone()).collect(),
                    })
                    .unwrap_or_default()
            })
            .collect();
        let mut e = Self {
            seed: w.seed,
            enabled: true,
            next_check_ms: CHECK_PERIOD_MS,
            checks: 0,
            last_spawn_ms,
            last_check_ms: vec![0; EventKind::ALL.len()],
            active: Vec::new(),
            next_id: 1,
            unite_done: BTreeSet::new(),
            unite_declined: BTreeMap::new(),
            renames: BTreeMap::new(),
            held_by_player: BTreeSet::new(),
            last_wars: w.wars.clone(),
            war_dirty: false,
            assassinations: Vec::new(),
            family,
            journal: Vec::new(),
        };
        e.track_player(w);
        e
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("EventEngine сериализуется")
    }

    pub fn from_json(s: &str) -> Result<Self, String> {
        serde_json::from_str(s).map_err(|e| format!("EventEngine: {e}"))
    }

    pub fn get(&self, id: u32) -> Option<&ActiveEvent> {
        self.active.iter().find(|e| e.id == id)
    }

    /// События игрока для иконок справа (новые — внизу стека).
    pub fn for_kingdom(&self, k: usize) -> impl Iterator<Item = &ActiveEvent> + '_ {
        self.active.iter().filter(move |e| e.kingdom == k)
    }

    /// Ключ имени державы с учётом воссоединения (`Highlands` → `Scotland`).
    pub fn display_key<'a>(&'a self, w: &'a SimWorld, k: usize) -> &'a str {
        self.renames
            .get(&k)
            .map(|r| r.name.as_str())
            .unwrap_or(&w.kingdoms[k].key)
    }

    /// Держава по имени `unite_*.ini`: сначала новые имена воссоединений, затем ключи мира.
    pub fn find_kingdom(&self, w: &SimWorld, name: &str) -> Option<usize> {
        self.renames
            .iter()
            .find(|(_, r)| r.name.eq_ignore_ascii_case(name))
            .map(|(&k, _)| k)
            .or_else(|| w.kingdom_index(name))
    }

    fn rng(&self, index: u64) -> SimRng {
        events_rng(self.seed, index)
    }

    pub(super) fn alloc_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub(super) fn log(&mut self, at_ms: u64, ev: &ActiveEvent, what: JournalWhat) {
        self.journal.push(JournalEntry {
            at_ms,
            what,
            ev: ev.clone(),
        });
        if self.journal.len() > JOURNAL_CAP {
            self.journal.drain(..self.journal.len() - JOURNAL_CAP);
        }
    }

    fn track_player(&mut self, w: &SimWorld) {
        if let Some(p) = w.player {
            for &id in &w.kingdoms[p].provinces {
                self.held_by_player.insert(id as u16);
            }
        }
    }

    /// Сменились войны: события войны пропустят бросок на ближайшей проверке. Вызывают объявление
    /// войны, мир и завоевание на войне (M5); `update` замечает смену и сам.
    pub fn on_war_changed(&mut self) {
        self.war_dirty = true;
    }

    // -----------------------------------------------------------------------------------------
    // время
    // -----------------------------------------------------------------------------------------

    /// Догнать игровое время мира: сроки стадий, ход заданий, покушения, проверки планировщика раз
    /// в 5 с. Возвращает число новых свитков игрока.
    pub fn update(&mut self, t: &SimTables, et: &EventTables, w: &mut SimWorld) -> usize {
        if !self.enabled {
            return 0;
        }
        let now = w.clock.game_ms;
        let before = self.offers_for_player(w);
        self.track_player(w);
        if w.wars != self.last_wars {
            self.last_wars = w.wars.clone();
            self.war_dirty = true;
        }
        self.run_assassinations(t, et, w, now);
        self.progress(t, et, w, now);
        self.expire(t, et, w, now);
        let mut n = 0;
        while self.next_check_ms <= now && n < MAX_CHECKS_PER_UPDATE {
            let at = self.next_check_ms;
            self.check(t, et, w, at);
            self.next_check_ms += CHECK_PERIOD_MS;
            n += 1;
        }
        if n == MAX_CHECKS_PER_UPDATE {
            // догонять дальше бессмысленно: следующая проверка — от текущего времени
            self.next_check_ms = (now / CHECK_PERIOD_MS + 1) * CHECK_PERIOD_MS;
        }
        self.offers_for_player(w).saturating_sub(before)
    }

    fn offers_for_player(&self, w: &SimWorld) -> usize {
        w.player
            .map_or(0, |p| self.active.iter().filter(|e| e.kingdom == p).count())
    }

    /// Одна проверка планировщика (обработчик таймера `FUN_0064bdc0` без фильтра `тип == 13`).
    pub fn check(&mut self, t: &SimTables, et: &EventTables, w: &mut SimWorld, at: u64) {
        self.checks += 1;
        let mut rng = self.rng(self.checks);
        let r = rng.range(1, 1000) as i64;
        let forced = std::mem::take(&mut self.war_dirty);
        let mut candidates: Vec<ActiveEvent> = Vec::new();
        for kind in EventKind::ALL {
            if kind == EventKind::DiplomacyShift {
                // нет ни текстов, ни разобранного `CanStart` (`FUN_00650b10`) — `DIPLOMACY_SHIFT`
                continue;
            }
            let q = et.quest(kind);
            let i = kind.index();
            if at.saturating_sub(self.last_check_ms[i]) < q.check_ms {
                continue;
            }
            if !(r <= q.probability || (forced && kind.war_driven())) {
                continue;
            }
            self.last_check_ms[i] = at;
            if (at as i64) - self.last_spawn_ms[i] < q.spawn_ms as i64 {
                continue;
            }
            // одно событие типа за раз (кроме воссоединений — у них свой учёт)
            if kind != EventKind::UniteRegion && self.active.iter().any(|e| e.kind == kind) {
                continue;
            }
            let ev = if kind == EventKind::UniteRegion {
                self.prepare_unite(t, et, w, at)
            } else {
                self.prepare(kind, t, et, w, &mut rng, at)
            };
            if let Some(ev) = ev {
                candidates.push(ev);
            }
        }
        if candidates.is_empty() {
            return;
        }
        let pick = rng.below(candidates.len() as u64) as usize;
        let ev = candidates.swap_remove(pick);
        self.last_spawn_ms[ev.kind.index()] = at as i64;
        self.start(t, et, w, ev, at);
    }

    /// Запуск выбранного кандидата.
    fn start(
        &mut self,
        t: &SimTables,
        et: &EventTables,
        w: &mut SimWorld,
        mut ev: ActiveEvent,
        at: u64,
    ) {
        ev.id = self.alloc_id();
        ev.started_ms = at;
        if ev.kind == EventKind::UniteRegion && Some(ev.kingdom) != w.player {
            // ИИ соглашается сразу; игроку — свиток «воссоединение состоялось» (`msg_info`)
            self.apply_unite(t, et, w, &ev, at);
            if let Some(p) = w.player {
                let mut info = ev.clone();
                info.kingdom = p;
                info.other = Some(ev.kingdom);
                info.phase = Phase::Notice(Outcome::Info);
                info.deadline_ms = at + NOTICE_TTL_MS;
                self.active.push(info);
            }
            return;
        }
        let q = et.quest(ev.kind);
        ev.deadline_ms = at
            + match ev.phase {
                Phase::Running => q.running_ms,
                Phase::Notice(_) => NOTICE_TTL_MS,
                Phase::Offer => q.init_ms,
            };
        self.log(at, &ev, JournalWhat::Offered);
        if ev.kind == EventKind::Famine {
            self.famine_begins(t, w, &ev);
        }
        self.active.push(ev);
    }

    /// Сроки: предложение без ответа уходит («отозвано» у заданий), задание истекает, итоговый свиток гаснет.
    fn expire(&mut self, t: &SimTables, et: &EventTables, w: &mut SimWorld, now: u64) {
        let due: Vec<u32> = self
            .active
            .iter()
            .filter(|e| e.deadline_ms <= now)
            .map(|e| e.id)
            .collect();
        for id in due {
            let Some(pos) = self.active.iter().position(|e| e.id == id) else {
                continue;
            };
            let ev = self.active.remove(pos);
            match ev.phase {
                Phase::Notice(_) => {}
                Phase::Offer => {
                    self.log(now, &ev, JournalWhat::Ignored);
                    if ev.kind == EventKind::UniteRegion {
                        if let Some(u) = ev.unite {
                            self.unite_declined
                                .insert(et.unite[u].key.clone(), now + UNITE_REOFFER_MS);
                        }
                    } else if ev.kind.is_quest() {
                        self.notice(&ev, Outcome::NotTaken, now);
                    }
                }
                Phase::Running => self.finish(t, et, w, ev, Outcome::Expire, now),
            }
        }
    }

    /// Итоговый свиток задания.
    pub(super) fn notice(&mut self, ev: &ActiveEvent, o: Outcome, now: u64) {
        let mut n = ev.clone();
        n.id = self.alloc_id();
        n.phase = Phase::Notice(o);
        n.deadline_ms = now + NOTICE_TTL_MS;
        n.seen = false;
        self.active.push(n);
    }

    // -----------------------------------------------------------------------------------------
    // выбор в свитке
    // -----------------------------------------------------------------------------------------

    /// Игрок нажал кнопку `button` свитка `id` (номер — как `[buttonN]` текста).
    pub fn choose(
        &mut self,
        t: &SimTables,
        et: &EventTables,
        w: &mut SimWorld,
        id: u32,
        button: u8,
    ) -> Result<ChoiceResult, EventError> {
        let now = w.clock.game_ms;
        let pos = self
            .active
            .iter()
            .position(|e| e.id == id)
            .ok_or(EventError::NoEvent)?;
        let ev = self.active[pos].clone();
        if let Phase::Notice(_) = ev.phase {
            self.active.remove(pos);
            return Ok(ChoiceResult::Done);
        }
        if let Some(reason) = self.button_disabled(t, et, w, &ev, button) {
            return Err(EventError::Disabled(reason));
        }
        let mark = self.journal.len();
        let res = if ev.kind == EventKind::UniteRegion {
            self.choose_unite(t, et, w, pos, button, now)?
        } else {
            self.apply_choice(t, et, w, pos, button, now)?
        };
        if res != ChoiceResult::Deferred {
            // выбор — раньше своих последствий (итог, «воссоединение»), с надписью кнопки предложения
            let at = mark.min(self.journal.len());
            self.journal.insert(
                at,
                JournalEntry {
                    at_ms: now,
                    what: JournalWhat::Chosen(button),
                    ev,
                },
            );
            if self.journal.len() > JOURNAL_CAP {
                self.journal.drain(..self.journal.len() - JOURNAL_CAP);
            }
        } else if let Some(e) = self.active.iter_mut().find(|e| e.id == id) {
            e.seen = true;
        }
        Ok(res)
    }

    /// Свиток открыт — иконка больше не новая.
    pub fn mark_seen(&mut self, id: u32) {
        if let Some(e) = self.active.iter_mut().find(|e| e.id == id) {
            e.seen = true;
        }
    }

    // -----------------------------------------------------------------------------------------
    // хуки других систем
    // -----------------------------------------------------------------------------------------

    /// Смерть короля державы `k` (Q10 — заглушка: счастье `dynkd` −10 и `KPDKingKilled`). Закрывает
    /// «Убийство короля», если целью был он (`KILLKING_ANY_DEATH`: любая смерть засчитывается).
    pub fn king_died(
        &mut self,
        t: &SimTables,
        et: &EventTables,
        w: &mut SimWorld,
        k: usize,
        by: Option<usize>,
    ) {
        let now = w.clock.game_ms;
        w.dynasty_event(t, k, super::happiness::DynastyEvent::KingDied);
        w.lose_power(t, k, super::power::KpLoss::KingKilled);
        let marker = ActiveEvent::blank(EventKind::KillKing, k, now);
        let mut m = marker;
        m.other = by;
        self.log(now, &m, JournalWhat::KingKilled);
        let hits: Vec<u32> = self
            .active
            .iter()
            .filter(|e| {
                e.kind == EventKind::KillKing && e.phase == Phase::Running && e.enemy == Some(k)
            })
            .map(|e| e.id)
            .collect();
        for id in hits {
            if let Some(pos) = self.active.iter().position(|e| e.id == id) {
                let ev = self.active.remove(pos);
                self.finish(t, et, w, ev, Outcome::Success, now);
            }
        }
    }

    fn run_assassinations(&mut self, t: &SimTables, et: &EventTables, w: &mut SimWorld, now: u64) {
        if !self.assassinations.iter().any(|a| a.at_ms <= now) {
            return;
        }
        let due: Vec<Assassination> = self
            .assassinations
            .iter()
            .filter(|a| a.at_ms <= now)
            .cloned()
            .collect();
        self.assassinations.retain(|a| a.at_ms > now);
        for (n, a) in due.into_iter().enumerate() {
            let mut rng = self.rng(0xA55A_0000_0000_0000 ^ (a.at_ms << 4) ^ n as u64);
            let target_alive = !w.kingdoms[a.target].provinces.is_empty();
            if target_alive && rng.chance_pct(a.chance) {
                // итог задания «Убийство короля» закрывает `king_died`
                self.king_died(t, et, w, a.target, Some(a.by));
                continue;
            }
            let mut m = ActiveEvent::blank(EventKind::KillKing, a.target, now);
            m.other = Some(a.by);
            self.log(now, &m, JournalWhat::AssassinationFailed);
            if let Some(q) = a.quest
                && let Some(pos) = self.active.iter().position(|e| e.id == q)
            {
                let ev = self.active.remove(pos);
                self.finish(t, et, w, ev, Outcome::Fail, now);
            }
        }
    }
}

impl ActiveEvent {
    /// Пустой «мешок» параметров.
    pub fn blank(kind: EventKind, kingdom: usize, at: u64) -> Self {
        Self {
            id: 0,
            kind,
            phase: Phase::Offer,
            kingdom,
            started_ms: at,
            deadline_ms: at,
            other: None,
            enemy: None,
            realm: None,
            realms: Vec::new(),
            enemies: Vec::new(),
            gold: 0,
            gold2: 0,
            piety: 0,
            rel: 0,
            rel2: 0,
            knight: None,
            variant: 0,
            unite: None,
            names: Vec::new(),
            seen: false,
            debug: false,
        }
    }

    /// Ключ текста в `events.json texts` для текущей стадии.
    pub fn text_key(&self, et: &EventTables) -> String {
        match (self.kind, self.phase) {
            (EventKind::UniteRegion, _) => self
                .unite
                .map(|u| et.unite[u].event_id.clone())
                .unwrap_or_else(|| "event_unite".into()),
            (EventKind::Marriage, _) => {
                if self.variant == 0 {
                    "event_marriage_m2f".into()
                } else {
                    "event_marriage_f2m".into()
                }
            }
            (k, Phase::Offer) if k.is_quest() => format!("quest_{}_init", k.key()),
            (k, Phase::Running) => format!("quest_{}_run", k.key()),
            (k, Phase::Notice(o)) if k.is_quest() => format!("quest_{}_{}", k.key(), o.suffix()),
            (k, _) => format!("event_{}", k.key()),
        }
    }
}

/// Поток RNG событий: (зерно мира, номер проверки). Свой хеш, чтобы не трогать метки `rng::Stream`.
pub fn events_rng(seed: u64, index: u64) -> SimRng {
    let mut h = SimRng::new(seed ^ 0x6576_656e_7473_5132); // «eventsQ2»
    let a = h.next_u64() ^ index.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    let mut h2 = SimRng::new(a);
    SimRng::new(h2.next_u64())
}
