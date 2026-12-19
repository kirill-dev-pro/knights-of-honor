//! Миссии шпионов (Q13): 20 миссий `spies.json`, формулы успеха и поимки, состояние шпионской службы.
//!
//! Данные миссий (`c1`, `c2`, `a1…a10`, `p1/p2`, `ai1…ai4`, `basic_chance`, роли) грузит Q9 в
//! [`super::knights_spies::SpyMission`]; здесь — чистые формулы, без мира. Действия на мире —
//! [`super::spies_world`], ИИ — [`super::spies_ai`]. Справка и флаги — `docs/SIM-SPIES.md`.
//!
//! Обозначения формул (`spies.ini`, разбор §795–816):
//! * «звёзды» — звёзды шпиона;
//! * «все звёзды» (`all_stars`) — сумма звёзд всех наших шпионов, внедрённых к этому двору;
//! * `num_spies` / `num_marshals` — сколько их всего / сколько из них под личиной маршала;
//! * «талант» (`king_skill`) — Шпионаж нашего короля (Q10, `Talent::Espionage`).

use std::collections::{BTreeMap, BTreeSet};

use super::court::KnightId;
use super::knights_spies::{SpyMission, SpyRole};

/// Готовность шпиона к следующей миссии после внедрения и после каждой попытки, мс
/// (`spyreadytime` = 60 с, exe-notes §16).
pub const SPY_READY_MS: u64 = 60_000;
/// ИИ проверяет миссии каждого своего шпиона раз в игровую минуту (`check_interval` всех миссий).
pub const AI_CHECK_MS: u64 = 60_000;
/// Повторная засылка ко двору, где шпион уже попадался: арест при `Random(0, 100) < 75` (74 %, exe-notes §16).
pub const REINFILTRATE_ARREST_OF_101: u64 = 75;
/// Шпион ИИ ко двору игрока: одна попытка через `Random(240 000, 420 000)` мс после засылки (exe-notes §16).
pub const AI_VS_PLAYER_MS: (u64, u64) = (240_000, 420_000);
/// Пытка (exe-notes §16): смерть при `Random(0, 100) < 10` (10/101), на 10-й пытке — наверняка; признание
/// при `Random(0, 100) < 30` (30/101), только у личины; тюремщику −1 Сила, отношение хозяина −50 / −300.
pub const TORTURE_DEATH_OF_101: u64 = 10;
pub const TORTURE_CONFESS_OF_101: u64 = 30;
pub const TORTURE_MAX: u32 = 10;
pub const TORTURE_KP: i64 = 1;
pub const TORTURE_REL: i64 = 50;
pub const TORTURE_DEATH_REL: i64 = 300;
/// Решения ИИ о пленниках — раз в 5–10 мин (`Random(300 000, 600 000)`, noble.cpp 0x7a9/0x7aa); тюремщик,
/// когда хозяин — ИИ, решает раз в 3–5 мин (exe-notes §16).
pub const AI_PRISONER_MS: (u64, u64) = (300_000, 600_000);
pub const AI_JAILER_VS_AI_MS: (u64, u64) = (180_000, 300_000);
/// Отказ ИИ-хозяина от пленника: 15 / 10 / 5 % по сорту + 5 % за каждую прошлую попытку.
pub const AI_ABANDON_PCT: [i64; 3] = [15, 10, 5];
pub const AI_ABANDON_STEP_PCT: i64 = 5;
/// `STEAL_AMOUNT`: кража золота уносит (50 + 10 × ★) ‰ казны цели — 5…10 % (legacy `steal_gold.in2`
/// `amount = 50, 100` на 0★…5★; в 1.05 формулы доли нет).
pub const STEAL_PER_MILLE: (i64, i64) = (50, 10);
/// `GOSSIP_RATIO`: ИИ пробует сплетню, только если его рейтинг Силы не меньше 150 % рейтинга цели
/// («WP:PP ratio is sufficient to threaten» — порога в данных нет).
pub const GOSSIP_RATIO_PCT: i64 = 150;
/// `AI_WAR_BONUS`: на войне шанс ИИ взяться за миссию +50 % (относительно `basic_chance`).
pub const AI_WAR_BONUS_PCT: i64 = 50;
/// Сколько записей хранит журнал шпионов.
pub const LOG_CAP: usize = 200;

/// 20 миссий `spies.ini` (ключ — `id` в `spies.json` и имя приказа в `menu.in2`).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum MissionId {
    SignPeace,
    ArmyRevolt,
    Defect,
    HandTownKeys,
    RaiseIndependance,
    KillPrince,
    KillKing,
    NastyGossips,
    SpreadHeresy,
    SpreadReligion,
    PropagadeCulture,
    StealTreasury,
    TradeScandal,
    ArrangeAnexion,
    Invade,
    Excomunicate,
    PreachCrusade,
    DivertCrusade,
    DeclareWar,
    HandCrown,
}

impl MissionId {
    pub const ALL: [MissionId; 20] = [
        MissionId::SignPeace,
        MissionId::ArmyRevolt,
        MissionId::Defect,
        MissionId::HandTownKeys,
        MissionId::RaiseIndependance,
        MissionId::KillPrince,
        MissionId::KillKing,
        MissionId::NastyGossips,
        MissionId::SpreadHeresy,
        MissionId::SpreadReligion,
        MissionId::PropagadeCulture,
        MissionId::StealTreasury,
        MissionId::TradeScandal,
        MissionId::ArrangeAnexion,
        MissionId::Invade,
        MissionId::Excomunicate,
        MissionId::PreachCrusade,
        MissionId::DivertCrusade,
        MissionId::DeclareWar,
        MissionId::HandCrown,
    ];

    pub fn key(self) -> &'static str {
        match self {
            MissionId::SignPeace => "sign_peace",
            MissionId::ArmyRevolt => "army_revolt",
            MissionId::Defect => "defect",
            MissionId::HandTownKeys => "hand_town_keys",
            MissionId::RaiseIndependance => "raise_independance",
            MissionId::KillPrince => "kill_prince",
            MissionId::KillKing => "kill_king",
            MissionId::NastyGossips => "nasty_gossips",
            MissionId::SpreadHeresy => "spread_heresy",
            MissionId::SpreadReligion => "spread_religion",
            MissionId::PropagadeCulture => "propagade_culture",
            MissionId::StealTreasury => "steal_treasury",
            MissionId::TradeScandal => "trade_scandal",
            MissionId::ArrangeAnexion => "arrange_anexion",
            MissionId::Invade => "invade",
            MissionId::Excomunicate => "excomunicate",
            MissionId::PreachCrusade => "preach_crusade",
            MissionId::DivertCrusade => "divert_crusade",
            MissionId::DeclareWar => "declare_war",
            MissionId::HandCrown => "hand_crown",
        }
    }

    pub fn parse(s: &str) -> Option<MissionId> {
        Self::ALL.into_iter().find(|m| m.key() == s)
    }

    /// Нужна ли третья держава (выбранная на карте провинция): война марионетки, отлучение, поход.
    pub fn needs_third(self) -> bool {
        matches!(
            self,
            MissionId::DeclareWar | MissionId::Excomunicate | MissionId::PreachCrusade
        )
    }

    /// Шпион после успеха возвращается домой (личина при чужом дворе исчезает).
    pub fn ends_cover(self) -> bool {
        matches!(
            self,
            MissionId::Defect | MissionId::HandTownKeys | MissionId::HandCrown
        )
    }

    /// Короткое русское название (своё; полное имя и подсказка — `spies.json` `name`/`tooltip`).
    pub fn label_ru(self) -> &'static str {
        match self {
            MissionId::SignPeace => "Склонить к миру",
            MissionId::ArmyRevolt => "Мятеж армий",
            MissionId::Defect => "Бежать домой",
            MissionId::HandTownKeys => "Сдать город",
            MissionId::RaiseIndependance => "Отложиться",
            MissionId::KillPrince => "Убить члена семьи",
            MissionId::KillKing => "Убить короля",
            MissionId::NastyGossips => "Злая сплетня",
            MissionId::SpreadHeresy => "Ересь",
            MissionId::SpreadReligion => "Своя вера",
            MissionId::PropagadeCulture => "Сеять культуру",
            MissionId::StealTreasury => "Украсть золото",
            MissionId::TradeScandal => "Сорвать торговлю",
            MissionId::ArrangeAnexion => "Аннексия",
            MissionId::Invade => "Вторжение",
            MissionId::Excomunicate => "Отлучить",
            MissionId::PreachCrusade => "Объявить поход",
            MissionId::DivertCrusade => "Отвести поход",
            MissionId::DeclareWar => "Объявить войну",
            MissionId::HandCrown => "Передать корону",
        }
    }
}

/// Всё, от чего зависят формулы одной попытки.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MissionInputs {
    /// Звёзды шпиона.
    pub stars: u8,
    /// Сумма звёзд наших шпионов при этом дворе (`all_stars`).
    pub all_stars: i64,
    pub num_spies: i64,
    pub num_marshals: i64,
    /// Шпионаж нашего короля (`king_skill`, `spy_king_skill`).
    pub king_skill: i64,
    /// Шпионаж короля-жертвы (`victim_king_skill`, убийство короля).
    pub victim_king_skill: i64,
    /// Прибавки сверх формулы, %: Тайный орден (+10), наша принцесса при этом дворе (+10, Q10).
    pub bonus_pct: i64,
    /// Сдача города и отложение: настроение провинции, мир с нами, ностальгия, отношение цели к нам,
    /// иная вера, уровень замка.
    pub happiness: i64,
    pub in_peace: bool,
    pub nostalgia: bool,
    pub relation: i64,
    pub different_religion: bool,
    pub castle_level: i64,
    /// Король-марионетка: звёзды личины, под которой сидит на троне шпион (`king_stars`, флаг
    /// `PUPPET_KING_STARS`).
    pub king_stars: i64,
}

/// `MAP(v, lo, hi, a, b)`: линейно, с упором в края.
pub fn map_range(v: i64, lo: i64, hi: i64, a: i64, b: i64) -> i64 {
    let v = v.clamp(lo, hi);
    a + (b - a) * (v - lo) / (hi - lo).max(1)
}

/// Шанс успеха попытки, % (0…100), по комментариям `spies.ini` и параметрам миссии.
/// `Defect` и `Invade` формулы успеха не имеют — 100.
pub fn success_pct(id: MissionId, m: &SpyMission, i: &MissionInputs) -> i64 {
    let a = |k: &str| m.param(k);
    let common = i.all_stars * a("a2") + i.king_skill * a("a3");
    use MissionId as M;
    let raw = match id {
        M::Defect | M::Invade => return 100,
        M::SignPeace | M::ArmyRevolt => i.num_marshals * a("a1") + common,
        M::DivertCrusade => a("a1") + common,
        M::HandTownKeys => {
            let mut v = a("a1") + common;
            if i.happiness < a("a4") {
                v += a("a5");
            }
            if i.in_peace {
                v += a("a6");
            }
            if i.nostalgia {
                v += a("a7");
            }
            if i.relation < a("a8") {
                v += a("a9");
            }
            if i.different_religion {
                v += a("a10");
            }
            v
        }
        M::RaiseIndependance => {
            let mut v = a("a1") + common;
            if i.happiness < a("a4") {
                v += a("a5");
            }
            v + (a("a6") - i.castle_level) * a("a7")
        }
        M::KillKing => i.num_spies * a("a1") + common + i.victim_king_skill * a("a4"),
        M::ArrangeAnexion => {
            i.num_spies * a("a1") + common + map_range(i.relation, -1000, 1000, 0, a("a4"))
        }
        M::DeclareWar | M::HandCrown => (i.stars as i64 - i.king_stars) * a("a1"),
        M::KillPrince
        | M::NastyGossips
        | M::SpreadHeresy
        | M::SpreadReligion
        | M::PropagadeCulture
        | M::StealTreasury
        | M::TradeScandal
        | M::Excomunicate
        | M::PreachCrusade => i.num_spies * a("a1") + common,
    };
    (raw + i.bonus_pct).clamp(0, 100)
}

/// Шанс попасться при провале, % (`c1 − звёзды × c2`; у войны и короны марионетки, у вторжения — 0).
/// В 1.05 держава ловит чужих шпионов только на проваленных миссиях (exe-notes §16, строки `spy;caught`).
pub fn caught_pct(m: &SpyMission, stars: u8) -> i64 {
    m.catch_pct(stars).min(100)
}

/// Сорт пленника для выкупа (exe `FUN_0062d850`): член семьи — 3; маршал ур. ≤ 4 → 1, 5–12 → 2, ≥ 13 → 3;
/// прочие ★0–1 → 1, ★2–3 → 2, ★4+ → 3.
pub fn ransom_grade(family: bool, marshal: bool, level: u32, stars: u8) -> u8 {
    if family {
        3
    } else if marshal {
        match level {
            0..=4 => 1,
            5..=12 => 2,
            _ => 3,
        }
    } else {
        match stars {
            0..=1 => 1,
            2..=3 => 2,
            _ => 3,
        }
    }
}

/// Ключ (держава, рыцарь) в картах [`SpyBook`] (числовые ключи сохраняются в JSON строкой).
pub fn skey(k: usize, id: KnightId) -> u64 {
    ((k as u64) << 32) | id as u64
}

pub fn unkey(x: u64) -> (usize, KnightId) {
    ((x >> 32) as usize, x as u32)
}

/// Ключ пленника: тюремщик, держава-хозяин, рыцарь хозяина.
pub fn pkey(jailer: usize, owner: usize, id: KnightId) -> u64 {
    ((jailer as u64) << 48) | ((owner as u64) << 32) | id as u64
}

/// Чем кончилась попытка.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Outcome {
    Success,
    /// Провал, шпион не раскрыт.
    Failed,
    /// Провал, шпион схвачен (в тюрьме цели или убит, если мест нет).
    Caught,
}

/// Запись журнала шпионов.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LogEntry {
    pub at_ms: u64,
    /// Чей шпион.
    pub owner: usize,
    /// Двор, при котором он действовал.
    pub target: usize,
    pub kind: LogKind,
    /// Имя шпиона (ключ `eu_knights`) и личины.
    pub spy_name: String,
    pub puppet_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LogKind {
    Mission {
        mission: MissionId,
        outcome: Outcome,
        success_pct: i64,
        caught_pct: i64,
    },
    /// Схвачен при засылке «за прежние преступления».
    Rearrested,
    /// Шпион ИИ подменил рыцаря при дворе игрока (одна попытка через 4–7 мин).
    PlacedByAi,
    /// Двор цели погиб — шпион вернулся.
    HostGone,
    /// Пытка: умер ли, признался ли (хозяин раскрыт).
    Tortured { died: bool, confessed: bool },
}

/// Состояние шпионской службы (поле `SimWorld::spies`, сохраняется целиком).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SpyBook {
    /// Шпион → игровое время, с которого готов к миссии ([`SPY_READY_MS`]).
    #[serde(default)]
    pub ready_ms: BTreeMap<u64, u64>,
    /// Шпион ИИ → следующая проверка миссий ([`AI_CHECK_MS`]).
    #[serde(default)]
    pub ai_next_ms: BTreeMap<u64, u64>,
    /// Шпион ИИ в очереди игрока → время единственной попытки ([`AI_VS_PLAYER_MS`]).
    #[serde(default)]
    pub vs_player_ms: BTreeMap<u64, u64>,
    /// Шпионы, чья личина — маршал взбунтовавшейся армии (роль `rebel`: доступно «Вторжение»).
    #[serde(default)]
    pub rebels: BTreeSet<u64>,
    /// Сколько раз пытали пленника ([`pkey`]): на 10-й — смерть.
    #[serde(default)]
    pub tortures: BTreeMap<u64, u32>,
    /// Решения ИИ о пленниках: [`pkey`] → (решение тюремщика, решение хозяина, попыток хозяина).
    #[serde(default)]
    pub prisoner_ai: BTreeMap<u64, (u64, u64, u32)>,
    /// Следующая минута ИИ-засылки по державам.
    #[serde(default)]
    pub ai_dispatch_ms: BTreeMap<u64, u64>,
    /// Входы для Q14 (армии): державы, чьи армии взбунтовались (`take_army_revolts`), и вторжения
    /// мятежных маршалов (хозяин шпиона, держава мятежа, цель).
    #[serde(default)]
    pub army_revolts: Vec<(usize, usize)>,
    #[serde(default)]
    pub invasions: Vec<(usize, usize, usize)>,
    /// Входы для Q12 (религия): призывы к походу (папство, против кого, по чьей воле) и отведённые походы.
    #[serde(default)]
    pub crusade_calls: Vec<(usize, usize, usize)>,
    #[serde(default)]
    pub crusades_diverted: Vec<(usize, usize)>,
    #[serde(default)]
    pub log: Vec<LogEntry>,
}

impl SpyBook {
    pub fn push_log(&mut self, e: LogEntry) {
        self.log.push(e);
        if self.log.len() > LOG_CAP {
            let n = self.log.len() - LOG_CAP;
            self.log.drain(..n);
        }
    }

    /// Забыть всё про шпиона (вернулся, погиб, отозван).
    pub fn forget(&mut self, k: usize, id: KnightId) {
        let key = skey(k, id);
        self.ready_ms.remove(&key);
        self.ai_next_ms.remove(&key);
        self.vs_player_ms.remove(&key);
        self.rebels.remove(&key);
    }
}

/// Роль шпиона с учётом мятежа армии (мятежный маршал — `rebel`).
pub fn effective_role(book: &SpyBook, k: usize, id: KnightId, base: SpyRole) -> SpyRole {
    if base == SpyRole::Marshal && book.rebels.contains(&skey(k, id)) {
        SpyRole::Rebel
    } else {
        base
    }
}
