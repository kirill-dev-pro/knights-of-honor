//! Религия (Q12): ключи `econst` 1.05, формулы и состояние партии. Действия, такт и хуки —
//! [`super::religion_world`], тесты — `religion_tests.rs`, устройство — `docs/SIM-RELIGION.md`.
//!
//! Все числа — из `docs/data/json-full/constants.json` (`econst.in2` **1.05**) и `religion.json`
//! (`religion/modifiers.in2`); разбор §«Четыре веры…» (строки 564–627) — толкование ключей. Решения без
//! данных помечены флагами (`FLAG_*` в комментариях, таблица в `docs/SIM-RELIGION.md`).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::court::KnightId;
use super::family::econst;
use super::tables::{Faith, ReligionState, SimTables};

/// Ключ державы папы в `kingdoms_*.ini` (`Papacy`, «Ватикан», столица — Рим).
pub const PAPACY_KEY: &str = "Papacy";

/// `FLAG_POPE_LIFE`: сколько живёт избранный папа / патриарх (игровые мс). Данных нет: старый клирик
/// «начинает стареть» — берём последнюю треть жизни члена семьи (`LIFE_BASE_MS` 90 мин): 30…60 мин.
pub const ELDER_LIFE_MS: (u64, u64) = (1_800_000, 3_600_000);
/// `FLAG_CRUSADE_TIME`: поход длится 30 мин — первый параметр чуда `crusade` (`religion.in2`, 1 800 000).
pub const CRUSADE_MS: u64 = 1_800_000;
/// `FLAG_JIHAD_KP`: «Сила падает» — −1 при объявлении и −1 каждые 10 мин джихада.
pub const JIHAD_KP_EVERY_MS: u64 = 600_000;
/// `FLAG_JIHAD_CAP`: больше воинов в очереди на появление не копим (их забирает армейский слой Q14).
pub const JIHAD_PENDING_CAP: u32 = 40;
/// `FLAG_CRUSADE_OFFER_TTL`: просьба папы возглавить поход ждёт ответа игрока 2 мин, потом — отказ.
pub const CRUSADE_OFFER_MS: u64 = 120_000;

/// Ключи веры из `econst` 1.05.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelTables {
    // обращение клириком (Missionary*)
    pub missionary_piety: i64,
    pub missionary_gold_level: i64,
    pub missionary_gold_monastery: i64,
    pub missionary_time_level: i64,
    pub missionary_time_monastery: i64,
    pub fail_base: i64,
    pub fail_star: i64,
    pub fail_king: i64,
    pub kill_base: i64,
    pub kill_star: i64,
    pub kill_king: i64,
    pub adopt_books: i64,
    // взятие власти (RealmConvert*), обращение жителей (PopConvertTime)
    pub realm_convert_gold: i64,
    pub realm_convert_piety: i64,
    pub pop_convert_ms: u64,
    // собор и язычники
    pub cc_ms: (u64, u64),
    pub cc_pct_king: i64,
    pub pagan_ms: (u64, u64),
    pub pagan_base: i64,
    pub pagan_king: i64,
    // смена веры (ChangeRel*)
    pub change_piety: i64,
    pub change_gold_pagan: i64,
    pub change_gold_other: i64,
    pub change_realms_pagan: i64,
    pub change_realms_other_pct: i64,
    pub change_kp: i64,
    pub change_old_rel: i64,
    pub change_new_rel: i64,
    pub change_new_rel_pagan: i64,
    pub change_spin_king: i64,
    pub change_pagan_per_realm: i64,
    pub change_pagan_king: i64,
    // папа (Cath*)
    pub donate_piety: i64,
    pub donate_pope_rel: i64,
    pub donate_ne_rel: i64,
    pub ask_piety: i64,
    pub ask_pope_rel: i64,
    pub ask_ne_rel: i64,
    // отлучение (cex*)
    pub cex_rel_div: i64,
    pub cex_rel_mul: i64,
    pub cex_wars_mul: i64,
    pub cex_cathedral: i64,
    pub cex_threshold: i64,
    pub cex_restore: i64,
    pub cex_err_ms: u64,
    pub cex_err_val: i64,
    pub cex_check_ms: (u64, u64),
    pub cex_restore_ms: (u64, u64),
    // поход (c*)
    pub c_cath_ex: i64,
    pub c_muslim: i64,
    pub c_pagan: i64,
    pub c_orth_dep: i64,
    pub c_orth_indep: i64,
    pub c_under_muslim: i64,
    pub c_under_pagan: i64,
    pub c_under_orth: i64,
    pub c_orth_under_islam: i64,
    pub c_wars_vs_cath: i64,
    pub c_threshold: i64,
    pub c_player_piety: i64,
    pub c_refuse_err: i64,
    pub c_refuse_rel_target: i64,
    pub c_refuse_rel_ne: i64,
    pub c_agree_rel_ne: i64,
    pub c_check_ms: (u64, u64),
    // Рим (rc_*)
    pub rome_destroyed: i64,
    pub rome_back_cath: i64,
    pub rome_back_pope: i64,
    pub restore_cath: i64,
    pub restore_pope: i64,
    // православие (Orthodox*)
    pub orth_ind_piety: i64,
    pub orth_ind_gold_realm: i64,
    pub orth_byz_war: i64,
    pub orth_ind_rel: i64,
    pub orth_dep_rel: i64,
    pub orth_hq_pct: i64,
    // джихад (Jihad*, MuslimJihad*)
    pub jihad_piety: i64,
    pub jihad_gold: i64,
    pub jihad_ms: (u64, u64),
    pub jihad_range: i64,
    pub jihad_mosque_ms: (u64, u64),
}

impl RelTables {
    pub fn from_sim(t: &SimTables) -> Self {
        let c = |k: &str| econst(t, k);
        let ms = |a: &str, b: &str| (c(a).max(0) as u64, c(b).max(0) as u64);
        Self {
            missionary_piety: c("MissionaryPiety"),
            missionary_gold_level: c("MissionaryGoldPerTownLevel"),
            missionary_gold_monastery: c("MissionaryGoldPerMonastery"),
            missionary_time_level: c("MissionaryTimePerTownLevel"),
            missionary_time_monastery: c("MissionaryTimePerMonastery"),
            fail_base: c("MissionaryFailBase"),
            fail_star: c("MissionaryFailPerStar"),
            fail_king: c("MissionaryFailPerKingStar"),
            kill_base: c("MissionaryKillBase"),
            kill_star: c("MissionaryKillPerStar"),
            kill_king: c("MissionaryKillPerKingStar"),
            adopt_books: c("MissionaryAdoptBooksPerNostalgy"),
            realm_convert_gold: c("RealmConvertGold"),
            realm_convert_piety: c("RealmConvertPiety"),
            pop_convert_ms: c("PopConvertTime").max(0) as u64,
            cc_ms: ms("ccTimeMin", "ccTimeMax"),
            cc_pct_king: c("ccConvPercPerKingSkill"),
            pagan_ms: ms("PaganJoinRecalcMinTime", "PaganJoinRecalcMaxTime"),
            pagan_base: c("PaganJoinBasePerc"),
            pagan_king: c("PaganJoinPercPerKingStar"),
            change_piety: c("ChangeRelPiety"),
            change_gold_pagan: c("ChangeRelPaganGoldPerLevel"),
            change_gold_other: c("ChangeRelNonPaganGoldPerLevel"),
            change_realms_pagan: c("ChangeRelPaganRealmsNum"),
            change_realms_other_pct: c("ChangeRelNonPaganRealmsNum"),
            change_kp: c("ChangeRelKPDrop"),
            change_old_rel: c("ChangeRelNonPaganOldRelRelation"),
            change_new_rel: c("ChangeRelNonPaganNewRelRelation"),
            change_new_rel_pagan: c("ChangeRelPaganNewRelRelation"),
            change_spin_king: c("ChangeRelNonPaganPercPerKingSkill"),
            change_pagan_per_realm: c("ChangeRelPaganPercPerPaganRealm"),
            change_pagan_king: c("ChangeRelPaganPercPerPaganKingSkill"),
            donate_piety: c("CathDonatePiety"),
            donate_pope_rel: c("CathDonatePopeRel"),
            donate_ne_rel: c("CathDonateNERel"),
            ask_piety: c("CathAskPiety"),
            ask_pope_rel: c("CathAskPopeRel"),
            ask_ne_rel: c("CathAskNERel"),
            cex_rel_div: c("cexKRelDiv").max(1),
            cex_rel_mul: c("cexKRelBonusMul"),
            cex_wars_mul: c("cexStartedWarsMul"),
            cex_cathedral: c("cexCathedralBonus"),
            cex_threshold: c("cexThreshold"),
            cex_restore: c("cexRestoreThreshold"),
            cex_err_ms: c("cexCathErrExpTime").max(1) as u64,
            cex_err_val: c("cexCathErrExpVal"),
            cex_check_ms: ms("cexCheckTimeMin", "cexCheckTimeMax"),
            cex_restore_ms: ms("cexRestoreCheckTimeMin", "cexRestoreCheckTimeMax"),
            c_cath_ex: c("cCatholicExValue"),
            c_muslim: c("cMuslimValue"),
            c_pagan: c("cPaganValue"),
            c_orth_dep: c("cOrthodoxDepValue"),
            c_orth_indep: c("cOrthodoxIndepValue"),
            c_under_muslim: c("cCatholicRealmUnderMuslim"),
            c_under_pagan: c("cCatholicRealmUnderPagan"),
            c_under_orth: c("cCatholicRealmUnderOrthodox"),
            c_orth_under_islam: c("cOrthodoxRealmUnderIslam"),
            c_wars_vs_cath: c("cWarsAgainstCatholic"),
            c_threshold: c("cCrusadeThreshold"),
            c_player_piety: c("cPlayerCrusadePiety"),
            c_refuse_err: c("cCathPlayerRefuseErrPoints"),
            c_refuse_rel_target: c("cCathPlayerRefuseRelTarget"),
            c_refuse_rel_ne: c("cCathPlayerRefuseRelNE"),
            c_agree_rel_ne: c("cCathPlayerAgreeRelNE"),
            c_check_ms: ms("cCrusadeCheckTimeMin", "cCrusadeCheckTimeMax"),
            rome_destroyed: c("rc_pe_gfp_lpr"),
            rome_back_cath: c("rc_pe_gnfp_lpr_c"),
            rome_back_pope: c("rc_pe_gnfp_lpr_p"),
            restore_cath: c("rc_pne_c"),
            restore_pope: c("rc_pne_p"),
            orth_ind_piety: c("OrthodoxChurchIndPiety"),
            orth_ind_gold_realm: c("OrthodoxChurchIndGoldPerRealm"),
            orth_byz_war: c("OrthodoxChurchIndByzantiaWarThreshold"),
            orth_ind_rel: c("OrthodoxChurchIndSubordKingdomsRel"),
            orth_dep_rel: c("OrthodoxChurchDepSubordKingdomsRel"),
            orth_hq_pct: c("OrthodoxHQTotalIncPerc"),
            jihad_piety: c("MuslimJihadPiety"),
            jihad_gold: c("MuslimJihadGold"),
            jihad_ms: ms("JihadLFEMinTime", "JihadLFEMaxTime"),
            jihad_range: c("JihadLFERange"),
            jihad_mosque_ms: ms("JihadMosqueLFEMinTime", "JihadMosqueLFEMaxTime"),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// формулы
// ---------------------------------------------------------------------------------------------

/// Цена и срок обращения провинции клириком-наместником.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ConvertCost {
    pub piety: i64,
    pub gold: i64,
    pub ms: u64,
}

/// `MissionaryPiety` + `MissionaryGoldPerTownLevel` × уровень + `MissionaryGoldPerMonastery` × монастыри;
/// срок `MissionaryTimePerTownLevel` × уровень + `MissionaryTimePerMonastery` × монастыри.
/// `FLAG_FOREIGN_CHURCH`: «церкви другой веры удорожают обращение» (разбор) — числа нет, считаем каждую
/// иноверную церковь/мечеть (и её собор) как монастырь: +2000 золота, +10 с.
pub fn convert_cost(rt: &RelTables, town_level: u32, monasteries: u32, foreign_churches: u32) -> ConvertCost {
    let (l, m) = (town_level as i64, (monasteries + foreign_churches) as i64);
    ConvertCost {
        piety: rt.missionary_piety,
        gold: rt.missionary_gold_level * l + rt.missionary_gold_monastery * m,
        ms: (rt.missionary_time_level * l + rt.missionary_time_monastery * m).max(0) as u64,
    }
}

/// Шанс провала: `MissionaryFailBase` − `MissionaryFailPerStar` × ★ − `MissionaryFailPerKingStar` × талант.
pub fn convert_fail_pct(rt: &RelTables, cleric_stars: u8, king_religion: u8) -> i64 {
    (rt.fail_base - rt.fail_star * cleric_stars as i64 - rt.fail_king * king_religion as i64).clamp(0, 100)
}

/// Гибель клирика при провале: `MissionaryKillBase` − `…PerStar` × ★ − `…PerKingStar` × талант.
pub fn convert_kill_pct(rt: &RelTables, cleric_stars: u8, king_religion: u8) -> i64 {
    (rt.kill_base - rt.kill_star * cleric_stars as i64 - rt.kill_king * king_religion as i64).clamp(0, 100)
}

/// Ассимиляция: `MissionaryAdoptBooksPerNostalgy` книг за очко ностальгии (свежее завоевание −10 → 1000).
pub fn adopt_cost(rt: &RelTables, nostalgia: i64) -> i64 {
    rt.adopt_books * nostalgia.abs()
}

/// Сколько провинций нужно новой вере, чтобы её принять: язычнику — `ChangeRelPaganRealmsNum` (1),
/// прочим — `ChangeRelNonPaganRealmsNum` % (30) провинций державы, вверх.
pub fn change_need(rt: &RelTables, from_pagan: bool, provinces: usize) -> usize {
    if from_pagan {
        rt.change_realms_pagan.max(1) as usize
    } else {
        ((provinces as i64 * rt.change_realms_other_pct + 99) / 100).max(1) as usize
    }
}

/// Цена смены веры: `ChangeRelPiety` + (`ChangeRelPaganGoldPerLevel` | `…NonPaganGoldPerLevel`) × Σ уровней городов.
pub fn change_cost(rt: &RelTables, from_pagan: bool, town_levels: i64) -> (i64, i64) {
    let per = if from_pagan {
        rt.change_gold_pagan
    } else {
        rt.change_gold_other
    };
    (rt.change_piety, per * town_levels)
}

/// Риск откола провинции при смене веры. Не язычник: 100 − `ChangeRelNonPaganPercPerKingSkill` × талант
/// (комментарий ключа: «(100% − KingSkill × 30) perc to spin off»). Язычник (`FLAG_PAGAN_SPIN`):
/// языческие провинции × `ChangeRelPaganPercPerPaganRealm` − талант × `…PerPaganKingSkill`.
pub fn change_spin_pct(rt: &RelTables, from_pagan: bool, king_religion: u8, pagan_realms: usize) -> i64 {
    let s = king_religion as i64;
    if from_pagan {
        (pagan_realms as i64 * rt.change_pagan_per_realm - s * rt.change_pagan_king).clamp(0, 100)
    } else {
        (100 - s * rt.change_spin_king).clamp(0, 100)
    }
}

/// Счёт отлучения: отношение к папе ÷ `cexKRelDiv` × `cexKRelBonusMul` + `cexStartedWarsMul` × начатые войны +
/// `cexCathedralBonus` × соборы + «ошибки».
pub fn excom_score(rt: &RelTables, rel_pope: i32, wars_started: usize, cathedrals: usize, errors: i64) -> i64 {
    rel_pope as i64 / rt.cex_rel_div * rt.cex_rel_mul
        + rt.cex_wars_mul * wars_started as i64
        + rt.cex_cathedral * cathedrals as i64
        + errors
}

/// Вес веры цели похода (`cCatholicExValue`, `cMuslimValue`, `cPaganValue`, `cOrthodox{Dep,Indep}Value`).
pub fn crusade_base(rt: &RelTables, st: ReligionState) -> i64 {
    match st {
        ReligionState::Catholic => 0,
        ReligionState::CatholicExcommunicated => rt.c_cath_ex,
        ReligionState::OrthodoxDependent => rt.c_orth_dep,
        ReligionState::OrthodoxIndependent => rt.c_orth_indep,
        ReligionState::Muslim => rt.c_muslim,
        ReligionState::Pagan => rt.c_pagan,
    }
}

/// За каждую провинцию веры `province` под державой веры `owner`: католическая под мусульманами /
/// язычниками / православными — `cCatholicRealmUnder*`, православная под мусульманами — `cOrthodoxRealmUnderIslam`.
pub fn crusade_province(rt: &RelTables, province: Faith, owner: Faith) -> i64 {
    match (province, owner) {
        (Faith::Catholic, Faith::Muslim) => rt.c_under_muslim,
        (Faith::Catholic, Faith::Pagan) => rt.c_under_pagan,
        (Faith::Catholic, Faith::Orthodox) => rt.c_under_orth,
        (Faith::Orthodox, Faith::Muslim) => rt.c_orth_under_islam,
        _ => 0,
    }
}

/// Цена автокефалии: `OrthodoxChurchIndPiety` + `OrthodoxChurchIndGoldPerRealm` × провинции.
pub fn autocephaly_cost(rt: &RelTables, provinces: usize) -> (i64, i64) {
    (rt.orth_ind_piety, rt.orth_ind_gold_realm * provinces as i64)
}

/// Шанс собора обратить свою провинцию за проверку: `ccConvPercPerKingSkill` × талант.
pub fn cathedral_pct(rt: &RelTables, king_religion: u8) -> i64 {
    (rt.cc_pct_king * king_religion as i64).clamp(0, 100)
}

/// Шанс языческой провинции принять веру владельца: `PaganJoinBasePerc` + `PaganJoinPercPerKingStar` × талант.
pub fn pagan_join_pct(rt: &RelTables, king_religion: u8) -> i64 {
    (rt.pagan_base + rt.pagan_king * king_religion as i64).clamp(0, 100)
}

// ---------------------------------------------------------------------------------------------
// состояние
// ---------------------------------------------------------------------------------------------

/// Обращение провинции клириком (идёт).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Conversion {
    pub province: u16,
    pub kingdom: usize,
    pub knight: KnightId,
    pub started_ms: u64,
    pub done_ms: u64,
    /// В какую веру (вера державы на момент начала).
    pub faith: Faith,
}

/// Счёт отлучения католической державы.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CexState {
    /// «Ошибки»: отказ вести поход (−3) и т. п.; тают к нулю на `cexCathErrExpVal` раз в `cexCathErrExpTime`.
    pub errors: i64,
    pub err_next_ms: u64,
    /// Следующая проверка отлучения (20–40 мин) / прощения (5–10 мин).
    pub next_check_ms: u64,
}

/// Папа: сидит при дворе католической державы (`holder`, «свой папа») или в Ватикане (`None`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pope {
    pub name: String,
    pub holder: Option<(usize, KnightId)>,
    pub elected_ms: u64,
    pub die_ms: u64,
    /// Сколько пап сменилось (номер потока RNG выборов).
    pub number: u32,
}

/// Крестовый поход.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Crusade {
    pub target: usize,
    pub leader: usize,
    /// Маршал-крестоносец (`Special::Crusader`) при дворе ведущего, если есть.
    pub crusader: Option<KnightId>,
    pub since_ms: u64,
    pub until_ms: u64,
}

/// Папа просит державу игрока возглавить поход.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrusadeOffer {
    pub kingdom: usize,
    pub target: usize,
    pub until_ms: u64,
}

/// Джихад державы.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Jihad {
    pub since_ms: u64,
    pub next_spawn_ms: u64,
    pub next_mosque_ms: u64,
    pub next_kp_ms: u64,
    /// Воины, появившиеся за джихад (всего).
    pub spawned: u32,
}

/// Воины джихада, ждущие армейский слой (Q14): точка входа — [`super::world::SimWorld::take_jihad_spawns`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct JihadSpawn {
    pub kingdom: usize,
    pub province: u16,
    /// У мечети (раз в 1–2 мин) или в поле у неверных (каждые 7–15 с, радиус `JihadLFERange` px).
    pub at_mosque: bool,
    pub radius_px: i64,
    pub at_ms: u64,
}

/// Религиозное состояние партии (поле `SimWorld::religion`, сохраняется с миром).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Religion {
    pub ready: bool,
    pub cex: Vec<CexState>,
    pub conversions: Vec<Conversion>,
    /// Следующая проверка собора / языческой провинции (индекс = id − 1).
    pub cc_next_ms: Vec<u64>,
    pub pagan_next_ms: Vec<u64>,
    pub pope: Pope,
    pub crusade: Option<Crusade>,
    pub crusade_next_ms: u64,
    pub crusade_offer: Option<CrusadeOffer>,
    /// Патриархи автокефальных церквей: держава → клирик её двора.
    pub patriarchs: BTreeMap<usize, (KnightId, u64)>,
    pub jihads: BTreeMap<usize, Jihad>,
    pub jihad_spawns: Vec<JihadSpawn>,
    /// Кто начал идущую войну: (нападавший, жертва) — `cexStartedWarsMul`, джихад «только для обороны».
    pub war_starters: BTreeSet<(usize, usize)>,
    /// Папство уничтожено (взят последний город Ватикана).
    pub papacy_destroyed: bool,
    /// Номер броска (поток RNG `Religion`).
    pub rolls: u64,
}

/// События веры (в общий поток [`super::world::SimEvent::Religion`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReligionEvent {
    ConversionStarted { kingdom: usize, province: u16 },
    Converted { kingdom: usize, province: u16, by: ConvertedBy },
    ConversionFailed { kingdom: usize, province: u16, cleric_died: bool },
    Adopted { kingdom: usize, province: u16 },
    AuthorityTaken { kingdom: usize, province: u16 },
    ReligionChanged { kingdom: usize, from: ReligionState, to: ReligionState, spun_off: Vec<u16> },
    Excommunicated { kingdom: usize, abuse: bool },
    Forgiven { kingdom: usize },
    PopeDied { name: String },
    PopeElected { name: String, holder: Option<usize> },
    PopeLost { kingdom: usize },
    CrusadeOffered { kingdom: usize, target: usize },
    CrusadeStarted { leader: usize, target: usize },
    CrusadeRefused { kingdom: usize, target: usize },
    CrusadeEnded { leader: usize, target: usize },
    Autocephaly { kingdom: usize },
    Knelt { kingdom: usize },
    PatriarchDied { kingdom: usize, replaced: bool },
    JihadDeclared { kingdom: usize },
    JihadEnded { kingdom: usize },
    PapacyDestroyed { by: usize },
    RomeReturned { by: usize },
}

/// Как провинция приняла веру.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConvertedBy {
    Cleric,
    Cathedral,
    PaganJoin,
}

/// Почему действие веры невозможно.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelError {
    NoProvince,
    NotOwner,
    NoCleric,
    SameFaith,
    Busy,
    NoGold(i64),
    NoPiety(i64),
    NoBooks(i64),
    NothingToDo,
    /// Нужна другая вера державы.
    WrongFaith,
    /// Мало провинций новой веры: (есть, нужно).
    FewProvinces(usize, usize),
    NoPapacy,
    NotExcommunicated,
    NoPope,
    NoTarget,
    NoPatriarchCandidate,
    IsHeadOfChurch,
    NotDefending,
    PaganForbidden,
}

impl RelError {
    pub fn text_ru(&self) -> String {
        match self {
            RelError::NoProvince => "Нет такой провинции.".into(),
            RelError::NotOwner => "Это не наша провинция.".into(),
            RelError::NoCleric => "Нужен клирик-наместник этой провинции.".into(),
            RelError::SameFaith => "Жители уже нашей веры.".into(),
            RelError::Busy => "Уже идёт.".into(),
            RelError::NoGold(n) => format!("Не хватает золота: нужно {n}."),
            RelError::NoPiety(n) => format!("Не хватает благочестия: нужно {n}."),
            RelError::NoBooks(n) => format!("Не хватает книг: нужно {n}."),
            RelError::NothingToDo => "Сейчас это не нужно.".into(),
            RelError::WrongFaith => "Нашей вере это недоступно.".into(),
            RelError::FewProvinces(h, n) => format!("Провинций этой веры {h}, нужно {n}."),
            RelError::NoPapacy => "Папства больше нет.".into(),
            RelError::NotExcommunicated => "Мы не отлучены.".into(),
            RelError::NoPope => "Папа не наш.".into(),
            RelError::NoTarget => "Выберите державу-цель.".into(),
            RelError::NoPatriarchCandidate => "Нужен клирик 5★ не королевской крови при дворе.".into(),
            RelError::IsHeadOfChurch => "Мы сами глава церкви.".into(),
            RelError::NotDefending => "Джихад — только для обороны от неверных.".into(),
            RelError::PaganForbidden => "Язычество принять нельзя.".into(),
        }
    }
}

/// Цвет веры на политкарте (разбор §579–588): католики синий, отлучённые серый, зависимые православные
/// розовый, автокефальные бордовый, мусульмане зелёный, язычники оранжевый. Палитра — та же, что у
/// статического фильтра Q3 и его легенды (`view::polit_lut::religion_rgb`).
pub fn religion_rgb(st: ReligionState) -> [u8; 3] {
    match st {
        ReligionState::Catholic => [0, 0, 255],
        ReligionState::CatholicExcommunicated => [150, 110, 160],
        ReligionState::OrthodoxDependent => [255, 0, 200],
        ReligionState::OrthodoxIndependent => [230, 90, 90],
        ReligionState::Muslim => [5, 153, 15],
        ReligionState::Pagan => [255, 200, 140],
    }
}

/// Горящая иконка у столицы: отлучённые и автокефальные.
pub fn burning_icon(st: ReligionState) -> bool {
    matches!(
        st,
        ReligionState::CatholicExcommunicated | ReligionState::OrthodoxIndependent
    )
}

pub fn state_ru(st: ReligionState) -> &'static str {
    match st {
        ReligionState::Catholic => "католики",
        ReligionState::CatholicExcommunicated => "отлучённые католики",
        ReligionState::OrthodoxDependent => "православные (подчинённая церковь)",
        ReligionState::OrthodoxIndependent => "православные (автокефалия)",
        ReligionState::Muslim => "мусульмане",
        ReligionState::Pagan => "язычники",
    }
}

pub fn faith_ru(f: Faith) -> &'static str {
    match f {
        Faith::Catholic => "католическая",
        Faith::Orthodox => "православная",
        Faith::Muslim => "мусульманская",
        Faith::Pagan => "языческая",
    }
}
