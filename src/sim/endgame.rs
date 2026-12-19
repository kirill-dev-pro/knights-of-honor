//! Концовки и счёт партии (Q22): условия победы и поражения, «Отставка», статистика `CGameStatistic`
//! и очки окна «Счёт игры» (`CScoreWnd`). Устройство, источники и флаги — `docs/ENDGAMES.md`.
//!
//! * **Концовки** ([`EndKind`]): военная победа (все провинции — игрока), императорская (титул Q19),
//!   малая (десять преимуществ Q8 — игрок принимает в диалоге), военное поражение (нет провинций),
//!   признание чужого императора (Q19), отставка (меню, в любой момент). У каждой — картина и текст
//!   `Images/Screens/ScoreWnd/end_*.bmp` + `Texts/ui/endgamewnd.txt`.
//! * **Статистика** ([`GameStats`]) — счётчики с именами словаря `CGameStatistic` (exe `FUN_006a3c90`,
//!   приёмник событий 0…13): бои, золото/набожность/книги, предложения, договоры, вассалы, шпионы, вера,
//!   беспорядки, знать. Здесь их кормят события мира ([`SimEvent`]), слухи дипломатии (`rumors_total`) и
//!   разность казны за такт — одним проходом ([`SimWorld::endgame_observe`]).
//! * **Очки** ([`ScoreCard`]) — формулы exe `FUN_006a48a0` (семь сумм в `CGameStatistic`+0x60…+0x98) и
//!   рейтинги держав по армии / экономике / дипломатии (`FUN_006a2a40` / `FUN_006a2d00` / `FUN_006a2e90`,
//!   упрощены — флаги `RATING_*`).
//! * **Автосохранение** — срок по игровому времени ([`SimWorld::autosave_due`]): таймер «autosave» у
//!   оригинала — объект партии, пишется в сохранение (exe `FUN_005c0f70`), т. е. идёт игровым временем.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::army::{ArmyEvent, BattleKind, Side};
use super::battle::{LeadChoice, side_index};
use super::court::KnightId;
use super::diplomacy::RumorKind;
use super::family::FamilyEvent;
use super::knights_world::CourtEvent;
use super::religion::ReligionEvent;
use super::siege::SiegeEvent;
use super::spies::Outcome as SpyOutcome;
use super::spies_world::SpyEvent;
use super::tables::{Profession, SimTables};
use super::world::{SimEvent, SimWorld};

// ---------------------------------------------------------------------------------------------
// флаги
// ---------------------------------------------------------------------------------------------

/// Военная победа засчитывается, когда **все** провинции карты у игрока (`false`) или у игрока и его
/// вассалов (`true`). Текст `end_militaryvictory` — «ваши флаги парят над всеми замками»: берём строгое.
pub const CONQUEST_VASSALS_COUNT: bool = false;
/// Веса профессий в очках «Знать» (exe `DAT_008679a8`, 16 слотов: Marshal 5, Builder 1, Spy 2, Trader 1,
/// Missionary 2, Prisoner 1, Farmer 1, Pope 8, Patriarch 10). Папа и патриарх у нас не рыцари двора —
/// их слотов нет (флаг `NOBLES_POPE`).
pub const NOBLE_WEIGHT: [i64; 6] = [
    5, // Marshal
    1, // Merchant (Trader)
    2, // Cleric (Missionary)
    1, // Landlord (Farmer)
    1, // Builder
    2, // Spy
];
/// Рейтинг армии (exe `FUN_006a2a40`): армии в поле ×2, в городе ×1, плюс 8000 за каждый город с замком
/// (второй цикл exe по провинциям; что именно он считает — не разобрано до конца, флаг `RATING_MIL`).
pub const RATING_MIL_FIELD_MUL: i64 = 2;
pub const RATING_MIL_TOWN: i64 = 8000;
/// Рейтинг экономики (exe `FUN_006a2d00`): казна + (Σ по городам (12 + уровень замка + построек) +
/// (доход + население) × 10) × 10 (поля +0x130 провинции и +0xec державы не опознаны — доход и
/// население вместо них, флаг `RATING_ECON`).
pub const RATING_ECON_TOWN_BASE: i64 = 12;
/// Рейтинг дипломатии (exe `FUN_006a2e90`): по каждой живой державе `(вес + 5) × множитель договора`,
/// взвешенный отношением: `> 0` → × (1000 + отн.) / 100, `≤ 0` → × (1000 − отн.) / 100. Множители exe:
/// нет договора — 1 (×2 с торговлей), война −8, пакт ×4, союз ×12 (case 0/1/2/4 по типу договора).
/// «Вес» державы (+0x24 vfunc 0x48) — у нас число её провинций (флаг `RATING_DIPL`).
pub const RATING_DIPL_WAR: i64 = -8;
pub const RATING_DIPL_TRADE: i64 = 2;
pub const RATING_DIPL_NAP: i64 = 4;
pub const RATING_DIPL_ALLIANCE: i64 = 12;

/// Интервалы автосохранения окна настроек (`prefs.txt`: выкл / 15 / 30 / 60 мин).
pub const AUTOSAVE_MINUTES: [u32; 4] = [0, 15, 30, 60];

// ---------------------------------------------------------------------------------------------
// концовки
// ---------------------------------------------------------------------------------------------

/// Как кончилась партия.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EndKind {
    /// Все провинции Европы — ваши (`end_militaryvictory`).
    MilitaryVictory,
    /// Выборщики провозгласили вас императором (`end_becomeemperor`, Q19).
    Emperor,
    /// Все десять преимуществ, игрок принял «малую победу» (Q8, `advantagescomplete`).
    Minor,
    /// Потеряна последняя провинция (`end_militarydefeat`).
    MilitaryDefeat,
    /// Игрок признал чужого императора (`end_otheremperor`, Q19).
    OtherEmperor,
    /// «Отставка» из меню (`end_retire`, «Вы уверены, что хотите сложить корону?»).
    Retirement,
}

/// Заголовок экрана концовки (`endgamewnd;victory` / `defeat` / `retire`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndTitle {
    Victory,
    Defeat,
    Retire,
}

impl EndKind {
    pub const ALL: [EndKind; 6] = [
        EndKind::MilitaryVictory,
        EndKind::Emperor,
        EndKind::Minor,
        EndKind::MilitaryDefeat,
        EndKind::OtherEmperor,
        EndKind::Retirement,
    ];

    pub fn title(self) -> EndTitle {
        match self {
            EndKind::MilitaryVictory | EndKind::Emperor | EndKind::Minor => EndTitle::Victory,
            EndKind::MilitaryDefeat | EndKind::OtherEmperor => EndTitle::Defeat,
            EndKind::Retirement => EndTitle::Retire,
        }
    }

    /// Картина `Images/Screens/ScoreWnd/<имя>.bmp`. У малой победы своей картины в `ScoreWnd` нет —
    /// берём `end_castleprotect` («победа осталась за вами», флаг `MINOR_PICTURE`), текст — из
    /// `Texts/newsf/advantagescomplete`.
    pub fn picture(self) -> &'static str {
        match self {
            EndKind::MilitaryVictory => "end_militaryvictory",
            EndKind::Emperor => "end_becomeemperor",
            EndKind::Minor => "end_castleprotect",
            EndKind::MilitaryDefeat => "end_militarydefeat",
            EndKind::OtherEmperor => "end_otheremperor",
            EndKind::Retirement => "end_retire",
        }
    }

    pub fn victory(self) -> bool {
        self.title() == EndTitle::Victory
    }
}

/// Итог партии: что и когда.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ending {
    pub kind: EndKind,
    pub at_ms: u64,
    pub ticks: u64,
}

// ---------------------------------------------------------------------------------------------
// статистика
// ---------------------------------------------------------------------------------------------

/// Счётчики `CGameStatistic` (имена словаря exe в комментариях). Только держава игрока.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GameStats {
    // армия
    /// `Battles` — бои, где игрок нападал или защищался.
    pub battles: i64,
    /// `BattlesWon`.
    pub battles_won: i64,
    /// `BattlesClose` — бой вёл сам («Веду сам», боевой вид Q16).
    pub battles_close: i64,
    /// `BattlesTurned` — личный бой, исход которого против оценки сил (exe: и выигранный при перевесе
    /// врага, и проигранный при своём перевесе; оценка — у нас отношение людей на начало боя).
    pub battles_turned: i64,
    /// `BattlesPlunder` — грабёж, игрок нападал.
    pub battles_plunder: i64,
    /// `BattlesConquest` — штурм/осада, игрок нападал и победил.
    pub battles_conquest: i64,
    /// `BattlesCitiesLost` — штурм/осада, игрок защищался и проиграл.
    pub battles_cities_lost: i64,
    // экономика
    pub gold_earned: i64,
    pub gold_spent: i64,
    pub piety_earned: i64,
    pub piety_spent: i64,
    pub books_earned: i64,
    pub books_spent: i64,
    /// `EconBuildingsFinished`.
    pub buildings: i64,
    /// `DiplVassalInc` / `DiplVassalExp` — дань от вассалов и сюзерену (золото).
    pub vassal_income: i64,
    pub vassal_expenses: i64,
    // дипломатия
    pub props: i64,
    pub props_accepted: i64,
    pub props_rcvd: i64,
    pub props_rcvd_accepted: i64,
    pub wars: i64,
    pub peaces: i64,
    pub trades: i64,
    pub break_trades: i64,
    pub pacts: i64,
    pub break_pacts: i64,
    pub dishonor_alliance: i64,
    pub vassals_got: i64,
    pub vassals_lost: i64,
    pub became_vassal: i64,
    pub ceased_vassal: i64,
    pub marriages: i64,
    /// `DiplRelation` — сумма средних отношений по пробам (делится на `probes`).
    pub relation_sum: i64,
    // шпионаж
    pub spy_infiltrated: i64,
    pub spy_succ_infiltrated: i64,
    pub spied_infiltrated: i64,
    pub spied_succ_infiltrated: i64,
    /// `SpyGold` / `SpySuccessGold` — цены миссий в данных нет (флаг `SPY_GOLD`), остаются 0.
    pub spy_gold: i64,
    pub spy_success_gold: i64,
    pub spy_actions: i64,
    pub spy_success: i64,
    pub spied_actions: i64,
    pub spied_success: i64,
    /// `SpyImprison` — чужих шпионов поймал игрок; `SpiedImprison` — наших поймали.
    pub spy_imprison: i64,
    pub spied_imprison: i64,
    // держава и вера
    pub disorders: i64,
    pub rebels: i64,
    /// `Happiness` / `HapPower` — суммы проб (средние = / `probes`).
    pub happiness_sum: i64,
    pub power_sum: i64,
    pub quests: i64,
    pub quests_succeeded: i64,
    /// `DiplImprison` — чужие рыцари в плену у игрока; `DiplImprisoned` — наши в плену.
    pub imprison: i64,
    pub imprisoned: i64,
    pub realms_converted: i64,
    pub religion_changed: i64,
    pub popes: i64,
    pub crusades: i64,
    // знать
    /// `Nobles<проф>` / `NoblesLost<проф>` в порядке [`Profession::ALL`].
    pub nobles: [i64; 6],
    pub nobles_lost: [i64; 6],
    pub kings_died: i64,
    pub princes_died: i64,
    pub family_hired: i64,
    /// `Probes` — число проб средних величин (раз в такт казны).
    pub probes: i64,
}

/// Состояние концовок партии (`SimWorld::endgame`, сохраняется).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Endgame {
    /// Партия окончена — мир стоит, UI показывает картину и счёт.
    pub over: Option<Ending>,
    pub stats: GameStats,
    /// Игровое время последнего автосохранения (или старта / загрузки).
    pub autosave_ms: u64,
    /// Двор игрока на прошлом такте: новые рыцари — «нанято», ушедшие — «потеряно».
    pub court_seen: BTreeMap<KnightId, (Profession, bool)>,
    /// Казна на прошлом такте: (золото, набожность, книги).
    pub treasury_seen: Option<[i64; 3]>,
    /// Сколько слухов дипломатии уже учтено (`Diplomacy::rumors_total`).
    pub rumors_seen: u64,
    /// Учтённые бои (отчёт мог прийти раньше события).
    pub battles_seen: Vec<u32>,
    /// Задания планировщика событий (Q20, живёт вне ядра): принятые и выполненные — по id события.
    pub quests_seen: Vec<u32>,
    pub quests_won: Vec<u32>,
    /// Сколько событий `SimWorld::events` уже просмотрено (очередь забирает UI — сброс в `take_events`).
    #[serde(skip)]
    pub cursor: usize,
}

// ---------------------------------------------------------------------------------------------
// очки
// ---------------------------------------------------------------------------------------------

/// Категории окна «Счёт игры» (`scorewnd;btn_0…5`, `btn_big_pic`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScoreCat {
    Military,
    Economy,
    Diplomacy,
    Espionage,
    /// «Держава»: держава + вера (exe: кнопка 4 = +0x88 + +0x78).
    Kingdom,
    /// «Знать».
    Knights,
    Total,
}

impl ScoreCat {
    pub const ALL: [ScoreCat; 7] = [
        ScoreCat::Military,
        ScoreCat::Economy,
        ScoreCat::Diplomacy,
        ScoreCat::Espionage,
        ScoreCat::Kingdom,
        ScoreCat::Knights,
        ScoreCat::Total,
    ];
}

/// Очки и места в рейтингах.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScoreCard {
    pub military: i64,
    pub economy: i64,
    pub diplomacy: i64,
    pub espionage: i64,
    /// Держава без веры (+0x88) и вера (+0x78).
    pub kingdom: i64,
    pub religion: i64,
    pub knights: i64,
    pub total: i64,
    /// Рейтинги всех держав (индекс — держава; мёртвые — 0).
    pub rating_mil: Vec<i64>,
    pub rating_econ: Vec<i64>,
    pub rating_dipl: Vec<i64>,
    /// Живые державы по убыванию рейтинга: армия, экономика, дипломатия, общий («Престиж в Европе»).
    pub rank_mil: Vec<usize>,
    pub rank_econ: Vec<usize>,
    pub rank_dipl: Vec<usize>,
    pub rank_total: Vec<usize>,
}

impl ScoreCard {
    pub fn get(&self, c: ScoreCat) -> i64 {
        match c {
            ScoreCat::Military => self.military,
            ScoreCat::Economy => self.economy,
            ScoreCat::Diplomacy => self.diplomacy,
            ScoreCat::Espionage => self.espionage,
            ScoreCat::Kingdom => self.kingdom + self.religion,
            ScoreCat::Knights => self.knights,
            ScoreCat::Total => self.total,
        }
    }

    /// Место державы `k` в рейтинге (1 — первое; `None` — нет в списке).
    pub fn place(rank: &[usize], k: usize) -> Option<usize> {
        rank.iter().position(|&x| x == k).map(|i| i + 1)
    }
}

/// Доля от лидера рейтинга: `мой × 100 / max(лидер, 1)` (exe — к каждой из трёх первых сумм).
fn share(rating: &[i64], rank: &[usize], k: usize) -> i64 {
    let top = rank.first().map_or(1, |&t| rating[t]).max(1);
    rating.get(k).copied().unwrap_or(0) * 100 / top
}

/// Очки по счётчикам (exe `FUN_006a48a0`; доли от лидеров рейтингов — отдельно, в [`SimWorld::score_card`]).
pub fn category_scores(s: &GameStats, court_value: i64) -> [i64; 7] {
    let probes = s.probes.max(1);
    // армия: (((Conquest − CitiesLost + Turned)·2 + Won + Close)·2 + Battles + Plunder
    let mil = ((s.battles_conquest - s.battles_cities_lost + s.battles_turned) * 2
        + s.battles_won
        + s.battles_close)
        * 2
        + s.battles
        + s.battles_plunder;
    // экономика: золото /5000, набожность /500, книги /100 (и получено, и потрачено) + постройки
    let econ = s.gold_earned / 5000
        + s.gold_spent / 5000
        + s.piety_earned / 500
        + s.piety_spent / 500
        + s.books_earned / 100
        + s.books_spent / 100
        + s.buildings;
    // дипломатия: вложенные удвоения exe, затем (отн./пробы + 1000)/10, браки ×5, дань
    let a = (s.ceased_vassal - s.became_vassal) * 2;
    let b = (a - s.vassals_lost) * 2;
    let c = (b - s.dishonor_alliance + s.vassals_got) * 2;
    let d = (c - s.wars - s.break_pacts - s.break_trades + s.props_accepted) * 2;
    let e = (d + s.props_rcvd_accepted + s.props + s.pacts) * 2;
    let dipl = e + (s.relation_sum / probes + 1000) / 10 + s.marriages * 5
        - s.vassal_expenses / 1000
        + s.vassal_income / 5000
        + s.peaces
        + s.props_rcvd
        + s.trades;
    // шпионаж
    let esp = (s.spy_actions - s.spied_success - s.spied_imprison - s.spied_succ_infiltrated) * 2
        + ((s.spy_success - s.spied_actions) * 2 + s.spy_succ_infiltrated) * 5
        + s.spy_success_gold / 2500
        - s.spy_gold / 5000
        + s.spy_imprison * 3
        - s.spied_infiltrated
        + s.spy_infiltrated;
    // вера (+0x78)
    let rel = ((s.crusades + s.popes) * 2 + s.religion_changed) * 5
        + s.realms_converted * 2
        + s.piety_spent / 50
        + s.piety_earned / 100;
    // держава (+0x88)
    let kd = ((10 - s.disorders) * 5 + s.quests_succeeded * 2 - s.imprisoned + s.imprison) * 2
        + s.power_sum * 5 / probes
        + s.happiness_sum / probes
        - s.rebels * 3
        + s.quests;
    // знать (+0x90): Σ вес × (нанято − потеряно) + семья − короли×5 − принцы + текущий двор
    let mut kn: i64 = (0..6)
        .map(|i| NOBLE_WEIGHT[i] * (s.nobles[i] - s.nobles_lost[i]))
        .sum();
    kn += s.family_hired - s.kings_died * 5 - s.princes_died + court_value;
    [mil, econ, dipl, esp, kd, kn, rel]
}

/// Итог (+0x98): (дипломатия + знать + шпионаж)·2 + армия·5 + экономика·3 + держава + вера.
pub fn total_score(mil: i64, econ: i64, dipl: i64, esp: i64, kd: i64, kn: i64, rel: i64) -> i64 {
    (dipl + kn + esp) * 2 + mil * 5 + econ * 3 + kd + rel
}

/// Срок автосохранения: прошло `minutes` игровых минут с прошлого (0 — выключено).
pub fn autosave_due(last_ms: u64, now_ms: u64, minutes: u32) -> bool {
    minutes > 0 && now_ms >= last_ms + minutes as u64 * 60_000
}

fn prof_index(p: Profession) -> usize {
    Profession::ALL.iter().position(|&x| x == p).unwrap_or(0)
}

// ---------------------------------------------------------------------------------------------
// мир
// ---------------------------------------------------------------------------------------------

impl SimWorld {
    /// Партия окончена.
    pub fn game_over(&self) -> Option<Ending> {
        self.endgame.over
    }

    /// Закончить партию (концовка из условия, малая победа, отставка). Часы не трогает — мир останавливает
    /// слой игры (экран концовки); ядро дальше счётчиков и условий не ведёт, а прогоны тактов в тестах и
    /// ИИ-партиях без игрока идут как шли.
    pub fn end_game(&mut self, kind: EndKind) {
        if self.endgame.over.is_some() {
            return;
        }
        // время конца отыгранного такта: часы между тактами у пакетного прогона и у покадрового разные
        self.endgame.over = Some(Ending {
            kind,
            at_ms: self.tick_time_ms(),
            ticks: self.ticks_done,
        });
    }

    /// Условие концовки на текущем мире (без малой победы и отставки — их решает игрок).
    pub fn ending_check(&self) -> Option<EndKind> {
        let p = self.player?;
        if self.kingdoms.get(p).is_none_or(|k| k.provinces.is_empty()) {
            return Some(EndKind::MilitaryDefeat);
        }
        if self.elections.player_recognized.is_some() {
            return Some(EndKind::OtherEmperor);
        }
        if self.elections.emperor == Some(p) {
            return Some(EndKind::Emperor);
        }
        let ours = |o: Option<usize>| match o {
            Some(k) if k == p => true,
            Some(k) if CONQUEST_VASSALS_COUNT => self.kingdoms[k].suzerain == Some(p),
            _ => false,
        };
        if !self.provinces.is_empty() && self.provinces.iter().all(|pr| ours(pr.owner)) {
            return Some(EndKind::MilitaryVictory);
        }
        None
    }

    /// Пора автосохраняться (`minutes` — интервал окна настроек; 0 — выкл).
    pub fn autosave_due(&self, minutes: u32) -> bool {
        self.endgame.over.is_none()
            && autosave_due(self.endgame.autosave_ms, self.clock.game_ms, minutes)
    }

    pub fn mark_autosaved(&mut self) {
        self.endgame.autosave_ms = self.clock.game_ms;
    }

    /// Задание планировщика событий (хук слоя игры — планировщик Q20 вне ядра): `id` принято
    /// (`success = false`) или выполнено (`true`). Каждое `id` считается один раз.
    pub fn stat_quest(&mut self, id: u32, success: bool) {
        let e = &mut self.endgame;
        if !e.quests_seen.contains(&id) {
            e.quests_seen.push(id);
            e.stats.quests += 1;
        }
        if success && !e.quests_won.contains(&id) {
            e.quests_won.push(id);
            e.stats.quests_succeeded += 1;
        }
    }

    /// Предложение дипломатии (хук `propose` / `answer_offer`): `accepted` — `None`, пока ждёт ответа.
    pub(crate) fn stat_proposal(
        &mut self,
        from: usize,
        to: usize,
        accepted: Option<bool>,
        answer: bool,
    ) {
        let Some(p) = self.player else { return };
        let s = &mut self.endgame.stats;
        if from == p && !answer {
            s.props += 1;
            if accepted == Some(true) {
                s.props_accepted += 1;
            }
        } else if to == p {
            if !answer {
                s.props_rcvd += 1;
            } else if accepted == Some(true) {
                s.props_rcvd_accepted += 1;
            }
        }
    }

    /// Такт концовок: учесть события и разность казны, пробы средних, проверить условия. Зовётся из
    /// `tick` (до среза очереди событий).
    pub(crate) fn endgame_tick(&mut self, t: &SimTables) {
        if self.player.is_none() || self.endgame.over.is_some() {
            return;
        }
        self.endgame_observe(t);
        self.endgame_money();
        self.endgame_probe();
        if let Some(k) = self.ending_check() {
            self.end_game(k);
        }
    }

    /// Разность казны игрока за такт: приход — «получено», расход — «потрачено» (exe: приёмник 1–3 зовётся
    /// на каждое изменение казны со знаком). Сальдо такта делится на валовой доход и расходы книги.
    fn endgame_money(&mut self) {
        let Some(p) = self.player else { return };
        let Some(kd) = self.kingdoms.get(p) else {
            return;
        };
        let now = [kd.treasury.gold, kd.treasury.piety, kd.treasury.books];
        let b = &kd.balance;
        let (income, net) = (b.income + b.ai_bonus, b.total + b.ai_bonus);
        let (vass_in, vass_out) = (b.vassals, b.tribute_out);
        let s = &mut self.endgame.stats;
        if let Some(prev) = self.endgame.treasury_seen {
            // золото: такт — валовой доход и расходы книги; остальное (стройка, найм, подарки, грабёж) — по знаку
            s.gold_earned += income.max(0);
            s.gold_spent += (income - net).max(0);
            let other = now[0] - prev[0] - net;
            if other > 0 {
                s.gold_earned += other;
            } else {
                s.gold_spent -= other;
            }
            // набожность и книги копятся до потолка казны: по знаку разности (траты между тактами
            // сальдируются с приходом такта — флаг `PIETY_NET`)
            for (d, earn, spent) in [
                (now[1] - prev[1], &mut s.piety_earned, &mut s.piety_spent),
                (now[2] - prev[2], &mut s.books_earned, &mut s.books_spent),
            ] {
                if d > 0 {
                    *earn += d;
                } else {
                    *spent -= d;
                }
            }
            s.vassal_income += vass_in.max(0);
            s.vassal_expenses += vass_out.max(0);
        }
        self.endgame.treasury_seen = Some(now);
    }

    /// Пробы средних: настроение провинций, Сила державы, отношения с живыми державами.
    fn endgame_probe(&mut self) {
        let Some(p) = self.player else { return };
        let kd = &self.kingdoms[p];
        let n = kd.provinces.len().max(1) as i64;
        let hap: i64 = kd
            .provinces
            .iter()
            .filter_map(|&id| self.province(id))
            .map(|pr| pr.happiness.total())
            .sum::<i64>()
            / n;
        let power = kd.power;
        let others: Vec<usize> = (0..self.kingdoms.len())
            .filter(|&k| k != p && self.alive(k))
            .collect();
        let rel = if others.is_empty() {
            0
        } else {
            others
                .iter()
                .map(|&k| self.diplomacy.relations.get(p, k) as i64)
                .sum::<i64>()
                / others.len() as i64
        };
        let s = &mut self.endgame.stats;
        s.happiness_sum += hap;
        s.power_sum += power;
        s.relation_sum += rel;
        s.probes += 1;
    }

    /// Просмотреть новые события мира, слухи и двор игрока (зовётся из такта и после шагов армий —
    /// события боёв приходят между тактами и уходят в UI в том же кадре).
    pub(crate) fn endgame_observe(&mut self, _t: &SimTables) {
        let Some(p) = self.player else { return };
        if self.endgame.over.is_some() {
            return;
        }
        let start = self.endgame.cursor.min(self.events.len());
        let fresh: Vec<SimEvent> = self.events[start..].to_vec();
        self.endgame.cursor = self.events.len();
        for e in &fresh {
            self.endgame_event(p, e);
        }
        self.endgame_rumors(p);
        self.endgame_court(p);
    }

    fn endgame_event(&mut self, p: usize, e: &SimEvent) {
        let owner_is_p = |w: &SimWorld, id| w.province(id).and_then(|pr| pr.owner) == Some(p);
        match e {
            SimEvent::Army(ArmyEvent::BattleEnded { battle, .. }) => {
                self.endgame_battle(p, *battle)
            }
            SimEvent::BuildingDone { province, .. } if owner_is_p(self, *province) => {
                self.endgame.stats.buildings += 1;
            }
            SimEvent::DisorderStarted { kingdom, .. } if *kingdom == p => {
                self.endgame.stats.disorders += 1;
            }
            SimEvent::RebelsRose { kingdom, .. } if *kingdom == p => {
                self.endgame.stats.rebels += 1;
            }
            SimEvent::Court(c) => {
                let s = &mut self.endgame.stats;
                match c {
                    CourtEvent::Captured { kingdom, by, .. } => {
                        if *kingdom == p {
                            s.imprisoned += 1;
                        } else if *by == p {
                            s.imprison += 1;
                        }
                    }
                    CourtEvent::SpyPlaced {
                        kingdom, target, ..
                    } => {
                        if *kingdom == p {
                            s.spy_infiltrated += 1;
                            s.spy_succ_infiltrated += 1;
                        } else if *target == p {
                            s.spied_infiltrated += 1;
                            s.spied_succ_infiltrated += 1;
                        }
                    }
                    CourtEvent::SpyCaught { kingdom, .. } if *kingdom == p => s.spied_imprison += 1,
                    CourtEvent::CaughtSpy { kingdom } if *kingdom == p => s.spy_imprison += 1,
                    _ => {}
                }
            }
            SimEvent::Spy(SpyEvent::Mission {
                kingdom,
                target,
                outcome,
                ..
            }) => {
                let s = &mut self.endgame.stats;
                let ok = *outcome == SpyOutcome::Success;
                if *kingdom == p {
                    s.spy_actions += 1;
                    s.spy_success += ok as i64;
                } else if *target == p {
                    s.spied_actions += 1;
                    s.spied_success += ok as i64;
                }
            }
            SimEvent::Spy(SpyEvent::Rearrested { kingdom, .. }) if *kingdom == p => {
                // попытка внедрения, кончившаяся тюрьмой
                self.endgame.stats.spy_infiltrated += 1;
            }
            SimEvent::Family(f) => {
                let s = &mut self.endgame.stats;
                match f {
                    FamilyEvent::KingDied { kingdom, .. } if *kingdom == p => s.kings_died += 1,
                    FamilyEvent::ChildDied { kingdom, .. } if *kingdom == p => s.princes_died += 1,
                    _ => {}
                }
            }
            SimEvent::Religion(r) => {
                let s = &mut self.endgame.stats;
                match r {
                    ReligionEvent::Converted { kingdom, .. } if *kingdom == p => {
                        s.realms_converted += 1
                    }
                    ReligionEvent::ReligionChanged { kingdom, .. } if *kingdom == p => {
                        s.religion_changed += 1
                    }
                    ReligionEvent::PopeElected {
                        holder: Some(h), ..
                    } if *h == p => s.popes += 1,
                    ReligionEvent::CrusadeStarted { leader, .. } if *leader == p => s.crusades += 1,
                    ReligionEvent::JihadDeclared { kingdom } if *kingdom == p => s.crusades += 1,
                    _ => {}
                }
            }
            // город, взятый голодом (без боя): тоже взятие / потеря города
            SimEvent::Siege(SiegeEvent::TownTaken {
                kingdom,
                by_siege: true,
                ..
            }) if *kingdom == p => {
                self.endgame.stats.battles_conquest += 1;
            }
            _ => {}
        }
    }

    /// Бой окончен: статистика по отчёту Q15 (стороны, люди на начало, свиток «Веду сам»).
    fn endgame_battle(&mut self, p: usize, battle: u32) {
        if self.endgame.battles_seen.contains(&battle) {
            return;
        }
        let Some(r) = self
            .combat
            .reports
            .iter()
            .rev()
            .find(|r| r.battle == battle)
        else {
            return;
        };
        let side = match (r.sides[0].kingdom, r.sides[1].kingdom) {
            (Some(a), _) if a == p => Side::Attacker,
            (_, Some(d)) if d == p => Side::Defender,
            _ => return,
        };
        let me = &r.sides[side_index(side)];
        let foe = &r.sides[1 - side_index(side)];
        let won = r.winner == side;
        let close = self.combat.lead.get(&battle) == Some(&LeadChoice::Lead);
        let kind = r.kind;
        let (my_men, foe_men) = (me.men_start, foe.men_start);
        self.endgame.battles_seen.push(battle);
        if self.endgame.battles_seen.len() > 64 {
            self.endgame.battles_seen.remove(0);
        }
        let s = &mut self.endgame.stats;
        s.battles += 1;
        s.battles_won += won as i64;
        if close {
            s.battles_close += 1;
            // оценка exe (+0xa4) со стороны игрока; у нас — перевес людей на начало боя
            let estimate = my_men as i64 - foe_men as i64;
            if (won && estimate < 0) || (!won && estimate > 0) {
                s.battles_turned += 1;
            }
        }
        if kind == BattleKind::Plunder && side == Side::Attacker {
            s.battles_plunder += 1;
        }
        // exe: типы боя 1/4/5 — штурм города, осада, штурм укреплённого лагеря
        if matches!(
            kind,
            BattleKind::TownAssault | BattleKind::Siege | BattleKind::FortifiedCampAssault
        ) {
            if side == Side::Attacker && won {
                s.battles_conquest += 1;
            }
            if side == Side::Defender && !won {
                s.battles_cities_lost += 1;
            }
        }
    }

    /// Новые слухи дипломатии: войны, мир, договоры и их разрывы, вассалитет, браки, бесчестье.
    fn endgame_rumors(&mut self, p: usize) {
        let total = self.diplomacy.rumors_total;
        let new = total.saturating_sub(self.endgame.rumors_seen) as usize;
        self.endgame.rumors_seen = total;
        let n = new.min(self.diplomacy.rumors.len());
        let from = self.diplomacy.rumors.len() - n;
        let s = &mut self.endgame.stats;
        for r in &self.diplomacy.rumors[from..] {
            let mine = r.a == p || r.b == p;
            match r.kind {
                RumorKind::War if mine => s.wars += 1,
                RumorKind::Peace if mine => s.peaces += 1,
                RumorKind::Trade if mine => s.trades += 1,
                RumorKind::BreakTrade if r.a == p => s.break_trades += 1,
                RumorKind::NonAggression | RumorKind::Alliance if mine => s.pacts += 1,
                RumorKind::BreakNap | RumorKind::BreakAlliance if r.a == p => s.break_pacts += 1,
                RumorKind::Vassal if r.b == p => s.vassals_got += 1,
                RumorKind::Vassal if r.a == p => s.became_vassal += 1,
                RumorKind::Independence if r.b == p => s.vassals_lost += 1,
                RumorKind::Independence if r.a == p => s.ceased_vassal += 1,
                RumorKind::Marriage if mine => s.marriages += 1,
                RumorKind::Dishonor if r.a == p => s.dishonor_alliance += 1,
                _ => {}
            }
        }
    }

    /// Двор игрока против прошлого такта: новые — нанято (королевская семья — ещё и «семья»), ушедшие —
    /// потеряно (смерть, плен, увольнение — exe считает потерю по событию ухода со двора).
    fn endgame_court(&mut self, p: usize) {
        let now: BTreeMap<KnightId, (Profession, bool)> = self.kingdoms[p]
            .court
            .knights
            .iter()
            .map(|(&id, k)| (id, (k.profession, k.royal)))
            .collect();
        let first = self.endgame.court_seen.is_empty() && self.endgame.stats.probes == 0;
        if !first {
            let s = &mut self.endgame.stats;
            for (id, &(prof, royal)) in &now {
                if !self.endgame.court_seen.contains_key(id) {
                    s.nobles[prof_index(prof)] += 1;
                    s.family_hired += royal as i64;
                }
            }
            for (id, &(prof, _)) in &self.endgame.court_seen {
                if !now.contains_key(id) {
                    s.nobles_lost[prof_index(prof)] += 1;
                }
            }
        }
        self.endgame.court_seen = now;
    }

    /// Текущий двор (exe vfunc +0x14): Σ вес профессии × (звёзды + 1).
    pub fn court_value(&self, k: usize) -> i64 {
        self.kingdoms[k]
            .court
            .knights
            .values()
            .map(|kn| NOBLE_WEIGHT[prof_index(kn.profession)] * (kn.stars as i64 + 1))
            .sum()
    }

    /// Рейтинг армии державы `k` (`RATING_MIL`).
    pub fn rating_military(&self, t: &SimTables, k: usize) -> i64 {
        if !self.alive(k) {
            return 0;
        }
        let field: i64 = self
            .armies
            .armies
            .values()
            .filter(|a| a.owner == Some(k))
            .map(|a| super::ai_eval::army_power(t, a))
            .sum();
        let mut towns = 0;
        let mut garrison = 0;
        for &id in &self.kingdoms[k].provinces {
            if let Some(pr) = self.province(id)
                && pr.town.castle_level() > 0
            {
                towns += 1;
            }
            if let Some(g) = self.armies.garrisons.get(id as usize - 1) {
                garrison += g
                    .squads
                    .iter()
                    .map(|s| super::ai_eval::squad_power(t, s))
                    .sum::<i64>();
            }
        }
        field * RATING_MIL_FIELD_MUL + garrison + towns * RATING_MIL_TOWN
    }

    /// Рейтинг экономики (`RATING_ECON`).
    pub fn rating_economy(&self, k: usize) -> i64 {
        if !self.alive(k) {
            return 0;
        }
        let kd = &self.kingdoms[k];
        let mut towns = 0;
        let mut pop = 0;
        for &id in &kd.provinces {
            if let Some(pr) = self.province(id) {
                towns += RATING_ECON_TOWN_BASE
                    + pr.town.castle_level() as i64
                    + pr.town.built.len() as i64;
                pop += pr.town.population();
            }
        }
        kd.treasury.gold.max(0) + (towns + (kd.balance.income.max(0) + pop) * 10) * 10
    }

    /// Рейтинг дипломатии (`RATING_DIPL`).
    pub fn rating_diplomacy(&self, k: usize) -> i64 {
        if !self.alive(k) {
            return 0;
        }
        let mut v = 0;
        for o in 0..self.kingdoms.len() {
            if o == k || !self.alive(o) {
                continue;
            }
            let base = self.kingdoms[o].provinces.len() as i64 + 5;
            let mul = if self.at_war(k, o) {
                RATING_DIPL_WAR
            } else if self.allied(k, o) {
                RATING_DIPL_ALLIANCE
            } else if self.has_nap(k, o) {
                RATING_DIPL_NAP
            } else if self.has_trade(k, o) {
                RATING_DIPL_TRADE
            } else {
                1
            };
            let x = base * mul;
            let rel = self.diplomacy.relations.get(k, o) as i64;
            v += if x < 1 {
                (1000 - rel) * x / 100
            } else {
                (rel + 1000) * x / 100
            };
        }
        v
    }

    /// Очки игрока и рейтинги держав (окно «Счёт игры»).
    pub fn score_card(&self, t: &SimTables) -> ScoreCard {
        let n = self.kingdoms.len();
        let alive: Vec<usize> = (0..n).filter(|&k| self.alive(k)).collect();
        let rating_mil: Vec<i64> = (0..n).map(|k| self.rating_military(t, k)).collect();
        let rating_econ: Vec<i64> = (0..n).map(|k| self.rating_economy(k)).collect();
        let rating_dipl: Vec<i64> = (0..n).map(|k| self.rating_diplomacy(k)).collect();
        let rank = |r: &[i64]| {
            let mut v = alive.clone();
            v.sort_by_key(|&k| (std::cmp::Reverse(r[k]), k));
            v
        };
        let rank_mil = rank(&rating_mil);
        let rank_econ = rank(&rating_econ);
        let rank_dipl = rank(&rating_dipl);
        // «Престиж в Европе»: сумма мест в трёх рейтингах (меньше — выше; флаг `RANK_TOTAL`)
        let mut rank_total = alive.clone();
        let pos = |rank: &[usize], k| rank.iter().position(|&x| x == k).unwrap_or(n);
        rank_total.sort_by_key(|&k| {
            (
                pos(&rank_mil, k) + pos(&rank_econ, k) + pos(&rank_dipl, k),
                k,
            )
        });
        let mut card = ScoreCard {
            rating_mil,
            rating_econ,
            rating_dipl,
            rank_mil,
            rank_econ,
            rank_dipl,
            rank_total,
            ..ScoreCard::default()
        };
        let Some(p) = self.player else { return card };
        let [mil, econ, dipl, esp, kd, kn, rel] =
            category_scores(&self.endgame.stats, self.court_value(p));
        card.military = mil + share(&card.rating_mil, &card.rank_mil, p);
        card.economy = econ + share(&card.rating_econ, &card.rank_econ, p);
        card.diplomacy = dipl + share(&card.rating_dipl, &card.rank_dipl, p);
        card.espionage = esp;
        card.kingdom = kd;
        card.religion = rel;
        card.knights = kn;
        card.total = total_score(
            card.military,
            card.economy,
            card.diplomacy,
            card.espionage,
            card.kingdom,
            card.knights,
            card.religion,
        );
        card
    }
}
