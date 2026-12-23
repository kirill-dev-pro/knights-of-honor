//! Осады и штурм (Q17): гонка продовольствия, атрит башен и отрядов, стены, ворота и пролом, машины
//! (лестницы, тараны, баллисты, катапульты, требюше), вылазки, взятие города и фаза «взятия власти».
//!
//! Формулы — из разбора exe (`docs/calibration/exe-notes.md` §3 и §17, `docs/calibration.md` вопрос 19):
//! шаг осады раз в 0,5 с игрового времени, начиная с 10-й секунды; запас `(еда города + еда защитника)
//! × 100`, шаг `SiegeSpeed / 2 = 25` × множители; атрит — раз в игровую секунду: постройки Σ
//! `attritionbonus` HP одной армии осаждающих, отряды `max(1, солдаты × T × (5 + ур.) / 5 / размер) ×
//! множитель стороны / 100`. Чего нет ни в данных, ни в коде exe — флаги [`SiegeRules`] (таблица —
//! `docs/SIEGES.md`). Мир — [`super::siege_world`], без Bevy.

use std::collections::BTreeMap;

use crate::data::politmap::ProvinceId;

use super::army::{ArmyId, BattleId, BattleKind, SiegeState, UnitId};
use super::rng::SimRng;

/// Все восемь типов боя (отчёт 960–968) в порядке таблицы.
pub const KINDS: [BattleKind; 8] = [
    BattleKind::OpenField,
    BattleKind::Plunder,
    BattleKind::TownAssault,
    BattleKind::Siege,
    BattleKind::RiverCross,
    BattleKind::CampAssault,
    BattleKind::FortifiedCampAssault,
    BattleKind::Sea,
];

/// Чем тип боя отличается (отчёт 960–968): кто защищает, есть ли стены и башни, как идёт бой.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KindProfile {
    pub kind: BattleKind,
    /// Гарнизон и стража города в бою.
    pub town: bool,
    /// Стены могут стоять (штурм / осада города со стенами).
    pub walls: bool,
    /// Откуда башни: постройки замка (`BUILDING_TOWERS`) или `TOWERS` лагеря / переправы.
    pub towers: TowerSource,
    /// Гонка продовольствия и атрит (только осада).
    pub race: bool,
    /// Только автоматически (морской бой).
    pub auto_only: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TowerSource {
    None,
    /// Башни построек замка: баллистные и угловые → «баллистная башня», котлы и катапульты →
    /// «башня с катапультой» (exe-notes §17, штурм).
    Castle,
    /// `CombatRules::towers` башен `guard_towerunit` (укреплённый лагерь, переправа — Q15).
    Rules,
}

pub fn kind_profile(kind: BattleKind) -> KindProfile {
    let p = |town, walls, towers, race, auto_only| KindProfile {
        kind,
        town,
        walls,
        towers,
        race,
        auto_only,
    };
    match kind {
        BattleKind::OpenField | BattleKind::Plunder | BattleKind::CampAssault => {
            p(false, false, TowerSource::None, false, false)
        }
        BattleKind::TownAssault => p(true, true, TowerSource::Castle, false, false),
        BattleKind::Siege => p(true, true, TowerSource::Castle, true, false),
        BattleKind::RiverCross | BattleKind::FortifiedCampAssault => {
            p(false, false, TowerSource::Rules, false, false)
        }
        BattleKind::Sea => p(false, false, TowerSource::None, false, true),
    }
}

// ---------------------------------------------------------------------------------------------
// правила (флаги — `docs/SIEGES.md`)
// ---------------------------------------------------------------------------------------------

/// Кандидаты, которых нет в данных и коде exe (интерим до калибровки в VM).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SiegeRules {
    /// `SIEGE_DELAY`: шаги осады идут с этой секунды боя (exe: счётчик вызовов растёт с
    /// `начало + 10 000 мс`, `FUN_0057f610`).
    pub delay_ms: u64,
    /// `SIEGE_ATTRITION`: атрит построек и отрядов (exe §17); выключен — только гонка запасов.
    pub attrition: bool,
    /// `ATTRITION_EVERY`: потери списываются на каждом N-м шаге (exe: `счётчик % 10`, шаг — каждый
    /// 5-й вызов → раз в 2 шага = раз в игровую секунду).
    pub attrition_every: u32,
    /// `SIEGE_TOWN_FOOD`: еда города = запас / 100 на каждом шаге (exe §3: ресурс 3).
    pub town_food: bool,
    /// `SIEGE_DEFENCE`: осадная защита построек (`siegedefencebonus`: стена 10, вал 20, ров 20…)
    /// прибавляет % к прочности стен и ворот и режет атрит отрядов осаждающих по гарнизону до
    /// × 100 / (100 + защита) («уменьшает ущерб, наносимый защитникам», описание вала). В exe не найдено.
    pub siege_defence: bool,
    /// `WALL_SEGMENTS`: участков стены (каждый — `CStructDef max_health` = 1000 HP).
    pub wall_segments: u32,
    /// `WALL_HP`: прочность участка стены и ворот (`globals.in2 [CStructDef] max_health`).
    pub wall_hp: i64,
    /// `WALL_DMG`: урон машины по стене за раунд штурма = `DMG` дальний × этот множитель
    /// (катапульта 20 → 80, требюше 50 → 200; баллиста по постройкам −100 % — `bonuses.ini`).
    pub wall_dmg_mult: i64,
    /// `GATE_MELEE`: отряд ближнего боя без доступа на стену рубит ворота, HP за раунд.
    pub gate_melee: i64,
    /// `RAM_APPROACH`: раунд штурма, с которого тараны и пехота дошли до ворот (под огнём башен);
    /// машины бьют стену с первого раунда.
    pub ram_approach_rounds: u32,
    /// `WALL_ACCESS`: доля ударов ближнего боя через целые стены и ворота, % (бой у ворот).
    pub base_access_pct: i64,
    /// `LADDER_ACCESS`: с лестницами пехота лезет на стены — доля ударов ближнего боя, %.
    pub ladder_access_pct: i64,
    /// `TOWER_VS_ENGINES`: башня бьёт машину осаждающих за раунд = `DMG` дальний × этот множитель
    /// (стрелы по тарану −80 % — `bonuses.ini [ARROW] Ram`).
    pub tower_engine_mult: i64,
    /// `BUILDING_TOWERS`: башни штурма — по постройкам замка (exe §17); иначе `CombatRules::towers`.
    pub building_towers: bool,
    /// `SIEGE_BOMBARD`: машины бьют стены и в осаде (до штурма). В exe шаг осады стен не трогает.
    pub bombard: bool,
    /// `AI_SIEGE_AFTER`: ИИ решает о штурме и вылазке с этой мс осады (exe `x:57c280`: 20 000).
    pub ai_after_ms: u64,
    /// `AI_SALLY`: шанс вылазки ИИ-защитника за проверку, ‰ = перевес, % / это число (exe: / 2).
    pub ai_sally_div: i64,
    /// `AI_SIEGE_ASSAULT`: ИИ-осаждающий штурмует, когда перевес больше этого % (exe: 30)…
    pub ai_assault_est: i64,
    /// …с шансом за проверку, ‰ = перевес, % × это число (exe: × 5).
    pub ai_assault_pm: i64,
    /// `AI_SIEGE_CHECK`: как часто ИИ пересматривает осаду, мс (exe: раз в секунду).
    pub ai_check_ms: u64,
}

impl Default for SiegeRules {
    fn default() -> Self {
        Self {
            delay_ms: 10_000,
            attrition: true,
            attrition_every: 2,
            town_food: true,
            siege_defence: true,
            wall_segments: 6,
            wall_hp: 1000,
            wall_dmg_mult: 4,
            gate_melee: 20,
            ram_approach_rounds: 3,
            base_access_pct: 10,
            ladder_access_pct: 50,
            tower_engine_mult: 10,
            building_towers: true,
            bombard: false,
            ai_after_ms: 20_000,
            ai_sally_div: 2,
            ai_assault_est: 30,
            ai_assault_pm: 5,
            ai_check_ms: 1000,
        }
    }
}

// ---------------------------------------------------------------------------------------------
// укрепления
// ---------------------------------------------------------------------------------------------

/// Ступень стен (`WALLS`): частокол → каменная стена → вал.
#[derive(
    Debug,
    Clone,
    Copy,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    serde::Serialize,
    serde::Deserialize,
)]
pub enum WallLevel {
    #[default]
    None,
    Palisade,
    Stone,
    Bulwark,
}

impl WallLevel {
    pub fn name_ru(self) -> &'static str {
        match self {
            WallLevel::None => "нет стен",
            WallLevel::Palisade => "частокол",
            WallLevel::Stone => "каменная стена",
            WallLevel::Bulwark => "вал",
        }
    }
}

/// Укрепления города (из построек замка): стены, осадная защита, атрит и башни штурма.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Fortification {
    pub walls: WallLevel,
    /// Σ `siegedefencebonus`, %.
    pub defence: i64,
    /// Σ `attritionbonus`, HP в игровую секунду по одной армии осаждающих.
    pub attrition: i64,
    /// Башни штурма: юниты `ballista tower` / `catapult tower` по постройкам.
    pub towers: Vec<UnitId>,
    /// Котлы над воротами (бьют таран у ворот).
    pub cauldrons: bool,
    /// Склад еды города (`foodstoragebonus` + уровни) — потолок запаса.
    pub food_storage: i64,
}

// ---------------------------------------------------------------------------------------------
// состояние
// ---------------------------------------------------------------------------------------------

/// Машина осаждающих с прочностью (`HP` из `Units.txt`): армия, слот машины, HP сейчас / полное.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct EngineHp {
    pub army: ArmyId,
    pub slot: u16,
    pub unit: UnitId,
    pub hp: i64,
    pub max: i64,
}

/// Осадные работы одного боя (осада или штурм города): стены, ворота, машины, атрит, вылазка.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SiegeWorks {
    pub province: ProvinceId,
    pub walls: WallLevel,
    /// Участки стены, HP.
    pub segments: Vec<i64>,
    pub segment_max: i64,
    pub gate: i64,
    pub gate_max: i64,
    /// Шагов осады после `SIEGE_DELAY` (атрит — на каждом `attrition_every`-м).
    pub steps: u64,
    /// Атрит: потери [атакующий, защитник] (солдат).
    pub lost: [u32; 2],
    /// HP атрита построек всего (отчёт).
    pub tower_hp: i64,
    pub engines: Vec<EngineHp>,
    /// Вылазка идёт: гонка осады на её начало. Назад в осаду бой не вернётся: проигранная вылазка стоит города
    /// (`x:57b2f0`).
    pub sally: Option<SiegeState>,
    pub sallies: u32,
    /// Раунд штурма, когда стена проломлена / ворота выбиты (для боевого вида и отчёта).
    pub breach_round: Option<u32>,
    pub gate_round: Option<u32>,
    pub next_ai_ms: u64,
}

impl SiegeWorks {
    pub fn breached(&self) -> bool {
        self.segments.iter().any(|&h| h <= 0)
    }

    pub fn gate_down(&self) -> bool {
        self.walls != WallLevel::None && self.gate <= 0
    }

    /// Стены не держат: их нет, пролом или выбиты ворота.
    pub fn open(&self) -> bool {
        self.walls == WallLevel::None || self.breached() || self.gate_down()
    }

    pub fn wall_hp(&self) -> i64 {
        self.segments.iter().map(|h| h.max(&0)).sum()
    }

    pub fn wall_max(&self) -> i64 {
        self.segment_max * self.segments.len() as i64
    }

    /// Участок под огнём: самый слабый живой (машины бьют в одно место — пролом).
    pub fn target_segment(&self) -> Option<usize> {
        self.segments
            .iter()
            .enumerate()
            .filter(|(_, h)| **h > 0)
            .min_by_key(|(i, h)| (**h, *i))
            .map(|(i, _)| i)
    }
}

/// Город взят (событие таблички и полит-карты).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Taken {
    pub province: ProvinceId,
    pub kingdom: usize,
    pub by_siege: bool,
    /// Осаждённые проиграли вылазку или бой с подошедшей выручкой.
    #[serde(default)]
    pub by_sally: bool,
    pub at_ms: u64,
}

/// Осады в мире (`SimWorld::sieges`, сохраняется).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Sieges {
    pub rules: SiegeRules,
    pub works: BTreeMap<BattleId, SiegeWorks>,
    /// Последние взятые города (новые в конце, не больше [`TAKEN_CAP`]).
    pub taken: Vec<Taken>,
}

pub const TAKEN_CAP: usize = 16;

/// События осад (в общий поток `SimEvent::Siege`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SiegeEvent {
    /// Атрит за секунду: потери осаждающих (башни и отряды) и гарнизона.
    Attrition {
        battle: BattleId,
        attacker: u32,
        defender: u32,
    },
    /// Стена проломлена.
    Breach {
        battle: BattleId,
        province: ProvinceId,
        segment: usize,
    },
    /// Ворота выбиты.
    GateDown {
        battle: BattleId,
        province: ProvinceId,
    },
    /// Машина осаждающих разбита.
    EngineDestroyed {
        battle: BattleId,
        army: ArmyId,
        unit: UnitId,
    },
    SallyStarted {
        battle: BattleId,
        province: ProvinceId,
    },
    /// ИИ пошёл на штурм из осады.
    AiAssault {
        battle: BattleId,
        province: ProvinceId,
    },
    /// Город взят: дальше «взятие власти» (фиолетовый) — `authority_ms` лоялистов.
    TownTaken {
        province: ProvinceId,
        kingdom: usize,
        by_siege: bool,
        authority_ms: u64,
    },
}

// ---------------------------------------------------------------------------------------------
// формулы (exe-notes §17)
// ---------------------------------------------------------------------------------------------

/// Атрит отряда за игровую секунду, HP: `max(1, солдаты × T × (5 + ур.) / 5 / размер) × mult / 100`.
pub fn squad_attrition(men: u32, t: i64, level: u8, size: u32, mult_pct: i64) -> i64 {
    if men == 0 {
        return 0;
    }
    let raw = (men as i64 * t * (5 + level as i64) / 5 / size.max(1) as i64).max(1);
    raw * mult_pct / 100
}

/// Множитель стороны: Siegecraft противника режет урон стороны (exe: `100 × [+0x94] / ([+0x90] +
/// [+0x84])`, `[+0x90]` = 100 + 10/20/50 → 91/83/67 %).
pub fn side_mult(enemy_siegecraft: i64) -> i64 {
    100 * 100 / (100 + enemy_siegecraft.max(0))
}

/// Разнос урона `hp` по отрядам (exe `FUN_0055e0f0`): со случайного отряда, за проход каждый берёт не
/// больше половины своего полного HP (солдаты × 1000 / 2); потери — `⌊D / 1000⌋` и ещё один при
/// `Random(0, 999) < D mod 1000` (`FUN_0069c460`). Возвращает убитых по отрядам.
pub fn spread_damage(men: &[u32], hp: i64, rng: &mut SimRng) -> Vec<u32> {
    let n = men.len();
    let mut took = vec![0i64; n];
    if n == 0 || hp <= 0 {
        return vec![0; n];
    }
    let start = rng.below(n as u64) as usize;
    let mut left = hp;
    loop {
        let mut moved = false;
        for k in 0..n {
            let i = (start + k) % n;
            let full = men[i] as i64 * 1000;
            let room = full - took[i];
            if room <= 0 || left <= 0 {
                continue;
            }
            let bite = (full / 2).max(1).min(room).min(left);
            took[i] += bite;
            left -= bite;
            moved = true;
        }
        if left <= 0 || !moved {
            break;
        }
    }
    took.iter()
        .zip(men)
        .map(|(&d, &m)| {
            let extra = (rng.below(1000) as i64) < d % 1000;
            ((d / 1000) as u32 + extra as u32).min(m)
        })
        .collect()
}

/// Сколько шагов (по 0,5 с) городу до голода: `запас / шаг`.
pub fn steps_to_hunger(supply: i64, step: i64) -> i64 {
    if supply <= 0 {
        0
    } else {
        (supply + step.max(1) - 1) / step.max(1)
    }
}
