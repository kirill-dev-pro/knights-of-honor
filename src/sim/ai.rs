//! ИИ королевств (Q21): все державы, кроме игрока, строят, нанимают, торгуют, воюют и мирятся сами.
//!
//! Слой стоит поверх готовых API (стройка Q5/Q6, двор Q9, дипломатия Q11, армии Q14) и ничего не делает
//! в обход них: ИИ — такой же «игрок», только решения принимает по числам `difficulty.in2` и
//! `personalities.in2`.
//!
//! | Файл | Что |
//! |---|---|
//! | `ai.rs` | таблицы ([`AiDifficulty`] — 45 ключей уровня, веса `personalities.in2`, списки `ai_build.in2`), состояние ([`AiState`]), расписание тактов |
//! | `ai_eval.rs` | оценка провинций (`Realm*Mod` × шкалы правителя), сила армий и замков, угроза игрока |
//! | `ai_econ.rs` | экономический такт: двор (найм по чертам), наместники, торговые пути, стройка, гарнизоны, дипломатия войны и мира |
//! | `ai_military.rs` | военный такт: армии маршалов, миссии (набор / оборона / вторжение / отзыв), веса решений маршала |
//! | `ai_tests.rs` | тесты |
//!
//! **Время.** У каждой державы два своих таймера игрового времени: экономический (`economy_tick`
//! 60 000 / 45 000 / 30 000 мс) и военный (`military_tick` 6 000 / 5 000 / 3 000 мс) — **1.05**; в разборе
//! (§«Сложность ИИ», 12 000/7 500/5 000 и 10 000/6 000/5 000) — числа демо. Державы разнесены по фазе
//! (`k / n` такта), чтобы не ходить разом. Ходы встают между шагами армий ([`SimWorld::ai_armies_to`]):
//! сперва армии до момента хода, затем ход — результат не зависит от нарезки кадров.
//!
//! **Пауза.** `diplomacy.ai_paused` останавливает **все** ходы ИИ (экономику, армии, дипломатию) — тесты
//! слоёв, которые проверяют мир без чужих войн, его ставят.
//!
//! Всё целое и детерминировано зерном мира: поток [`Stream::Ai`], номер хода — в состоянии.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::data::politmap::ProvinceId;

use super::army::ArmyId;
use super::knights::KnightTables;
use super::rng::{SimRng, Stream};
use super::tables::{Difficulty, SimTables};
use super::world::SimWorld;

// ---------------------------------------------------------------------------------------------
// personalities.in2 — веса оценки провинции (`[default]`, у evil/good не переопределены)
// ---------------------------------------------------------------------------------------------

/// `Defs/Misc/personalities.in2 [default]` (в JSON не выгружен): веса, которыми ИИ оценивает провинцию.
pub mod realm_mod {
    /// `RealmSurfaceMod` — площадь (в ремейке — число сельских зон, флаг `EVAL_SURFACE`).
    pub const SURFACE: i64 = 500;
    /// `RealmPopMod` — за жителя.
    pub const POP: i64 = 2000;
    /// `RealmBuiltMod` — за постройку.
    pub const BUILT: i64 = 100;
    /// `RealmResMod` — за ресурс (особенность провинции).
    pub const RES: i64 = 100;
    /// `RealmProdMod` — за единицу производства (золото + еда + молоты за такт).
    pub const PROD: i64 = 1000;
    /// `RealmNeighboursMod` — за каждую нашу провинцию по соседству.
    pub const NEIGHBOURS: i64 = 100_000;
    /// `RealmHarbourMod` — провинция у моря.
    pub const HARBOUR: i64 = 100_000;
    /// `GoldCost`, `RelCost` — цена золота и отношения для торга (Q11 считает подарки сам; здесь —
    /// для справки).
    pub const GOLD_COST: i64 = 100;
    pub const REL_COST: i64 = 1000;
}

// ---------------------------------------------------------------------------------------------
// ai_build.in2 — что ИИ строит для армии и обороны
// ---------------------------------------------------------------------------------------------

/// `Defs/economy/ai_build.in2`: «списки стройки» (до 5 ступеней, до 10 построек в ступени). Остальные
/// постройки — «обычные», их ИИ строит в мирное развитие города. `[development]` в файле помечен
/// «UNUSED AT PRESENT» — обычные постройки выбираются оценкой выхода ([`super::ai_econ`]).
pub mod ai_build {
    /// `[army]`: ступени 1–3 — замок 2, 4–5 — замок 3.
    pub const ARMY: [&[&str]; 5] = [
        &["training grounds"],
        &["swordsmith", "fletcher", "spear master"],
        &["chain mail", "siege workshop", "axes master"],
        &["stable", "swords master", "halberd master"],
        &["plate armor", "scale armor"],
    ];
    /// `[fortifications]`: 1 — замок 1; 2 — замок 2 (только частокол) и 3; 3 — замок 4.
    pub const FORTIFICATIONS: [&[&str]; 3] = [
        &["town watch"],
        &[
            "palisade",
            "stone wall",
            "gate towers",
            "corner towers",
            "wall platforms",
            "trench",
        ],
        &["bulwark", "ballista towers", "catapults", "cauldrons"],
    ];
    /// `[development]` (не используется движком 1.05; ремейк — тоже, только для справки и теста ключей).
    pub const DEVELOPMENT: [&[&str]; 1] = [&[
        "inn",
        "quarry",
        "taxcollector's office",
        "hunters huts",
        "sheep farm",
        "silver mine",
        "vineyard",
    ]];
}

// ---------------------------------------------------------------------------------------------
// difficulty.in2 — все ключи уровня
// ---------------------------------------------------------------------------------------------

/// Уровень `Defs/difficulty.in2` 1.05 (45 ключей × 3 уровня = 135, `constants.json difficulty`).
/// Комментарии — из шапки файла.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiDifficulty {
    // strategical AI
    /// `military_tick`: мс между военными ходами.
    pub military_tick: u64,
    /// `min_invade_army_squads`: армия уходит во вторжение с этого числа отрядов.
    pub min_invade_army_squads: usize,
    /// `min_recall_army_squads`: меньше — армию вторжения отзывают пополниться.
    pub min_recall_army_squads: usize,
    /// `min_defend_army_squads`: армия идёт оборонять провинцию с этого числа отрядов.
    pub min_defend_army_squads: usize,
    /// `max_invade_armies`: всего армий всех ИИ, нападающих на игрока.
    pub max_invade_armies: usize,
    /// `invade_levels`: пары (провинций у игрока не больше, армий вторжения не больше).
    pub invade_levels: Vec<(usize, usize)>,
    /// `great_nation_defence_bonus`: скрытая прибавка обороны пятёрке сильнейших ИИ на своей земле, %.
    pub great_nation_defence_bonus: i64,
    // economical AI
    /// `economy_tick`: мс между экономическими ходами.
    pub economy_tick: u64,
    pub ai_income_modifier: i64,
    pub player_income_modifier: i64,
    // diplomacy AI
    pub player_threat_min_realms: i64,
    pub player_threat_max_realms: i64,
    pub player_threat_max_militarism: i64,
    pub player_threat_max_pacifism: i64,
    // marshal AI
    /// `min_squads_for_siege_equipment`: машины — когда в армии столько обычных отрядов.
    pub min_squads_for_siege_equipment: usize,
    /// `army_low_food_treshold`: обоз ниже этого % — грабить фермы / идти за едой.
    pub army_low_food_treshold: i64,
    /// `conquer_last_realm`: модификатор (%) веса осады / штурма последнего замка игрока.
    pub conquer_last_realm: i64,
    /// `reinforce_radius`: радиус (мировые px), в котором маршал смотрит бои для подкрепления.
    pub reinforce_radius: i64,
    // marshal decision weights
    pub reinforce_weight_losing: i64,
    pub reinforce_weight_balanced: i64,
    pub reinforce_weight_winning: i64,
    pub reinforce_losing_threshold: i64,
    pub reinforce_losing_point: i64,
    pub reinforce_winning_point: i64,
    pub reinforce_winning_threshold: i64,
    pub reinforce_bonus_castle: i64,
    pub join_plunder_weight: i64,
    pub join_plunder_weight_hungry: i64,
    pub plunder_weight: i64,
    pub plunder_weight_hungry: i64,
    pub camp_weight: i64,
    pub fortify_weight: i64,
    pub fight_enemy_weight: i64,
    pub fight_rebel_weight: i64,
    pub avoid_enemy_weight: i64,
    pub recruit_weight: i64,
    pub recruit_weight_deployed: i64,
    pub recruit_weight_per_slot: i64,
    pub buy_food_weight: i64,
    pub enter_realm_weight: i64,
    pub enter_realm_weight_recruit: i64,
    pub enter_realm_weight_no_rec: i64,
    /// `primary_target_weight` описан в шапке, но в уровнях 1.05 не задан — флаг `PRIMARY_TARGET`.
    pub primary_target_weight: i64,
    pub attack_castle_weight: i64,
    pub empty_castle_weight: i64,
}

/// `PRIMARY_TARGET`: вес главной цели миссии, когда ключа нет (в 1.05 его нет ни на одном уровне).
pub const PRIMARY_TARGET_DEFAULT: i64 = 500;

impl AiDifficulty {
    /// Уровень из `SimTables::difficulty_raw`; нет ключа — значение `[normal]` 1.05.
    pub fn of(t: &SimTables, d: Difficulty) -> Self {
        let empty = Default::default();
        let raw = t.difficulty_raw.get(&d).unwrap_or(&empty);
        let g = |k: &str, def: i64| -> i64 {
            raw.get(k).and_then(|v| v.first().copied()).unwrap_or(def)
        };
        let levels = raw
            .get("invade_levels")
            .map(|v| {
                v.chunks(2)
                    .filter(|c| c.len() == 2)
                    .map(|c| (c[0].max(0) as usize, c[1].max(0) as usize))
                    .collect()
            })
            .unwrap_or_else(|| vec![(1, 5), (3, 12), (10, 40)]);
        Self {
            military_tick: g("military_tick", 5000).max(500) as u64,
            min_invade_army_squads: g("min_invade_army_squads", 7).max(1) as usize,
            min_recall_army_squads: g("min_recall_army_squads", 6).max(0) as usize,
            min_defend_army_squads: g("min_defend_army_squads", 5).max(0) as usize,
            max_invade_armies: g("max_invade_armies", 20).max(0) as usize,
            invade_levels: levels,
            great_nation_defence_bonus: g("great_nation_defence_bonus", 10),
            economy_tick: g("economy_tick", 45_000).max(1000) as u64,
            ai_income_modifier: g("ai_income_modifier", 125),
            player_income_modifier: g("player_income_modifier", 100),
            player_threat_min_realms: g("player_threat_min_realms", 10),
            player_threat_max_realms: g("player_threat_max_realms", 15),
            player_threat_max_militarism: g("player_threat_max_militarism", 5),
            player_threat_max_pacifism: g("player_threat_max_pacifism", 5),
            min_squads_for_siege_equipment: g("min_squads_for_siege_equipment", 5).max(0) as usize,
            army_low_food_treshold: g("army_low_food_treshold", 30),
            conquer_last_realm: g("conquer_last_realm", 50),
            reinforce_radius: g("reinforce_radius", 700),
            reinforce_weight_losing: g("reinforce_weight_losing", 200),
            reinforce_weight_balanced: g("reinforce_weight_balanced", 400),
            reinforce_weight_winning: g("reinforce_weight_winning", 200),
            reinforce_losing_threshold: g("reinforce_losing_threshold", -85),
            reinforce_losing_point: g("reinforce_losing_point", -50),
            reinforce_winning_point: g("reinforce_winning_point", 50),
            reinforce_winning_threshold: g("reinforce_winning_threshold", 85),
            reinforce_bonus_castle: g("reinforce_bonus_castle", 100),
            join_plunder_weight: g("join_plunder_weight", 100),
            join_plunder_weight_hungry: g("join_plunder_weight_hungry", 200),
            plunder_weight: g("plunder_weight", 30),
            plunder_weight_hungry: g("plunder_weight_hungry", 150),
            camp_weight: g("camp_weight", 100),
            fortify_weight: g("fortify_weight", 100),
            fight_enemy_weight: g("fight_enemy_weight", 100),
            fight_rebel_weight: g("fight_rebel_weight", 100),
            avoid_enemy_weight: g("avoid_enemy_weight", 50),
            recruit_weight: g("recruit_weight", 100),
            recruit_weight_deployed: g("recruit_weight_deployed", 1000),
            recruit_weight_per_slot: g("recruit_weight_per_slot", 20),
            buy_food_weight: g("buy_food_weight", 200),
            enter_realm_weight: g("enter_realm_weight", 10),
            enter_realm_weight_recruit: g("enter_realm_weight_recruit", 100),
            enter_realm_weight_no_rec: g("enter_realm_weight_no_rec", 500),
            primary_target_weight: g("primary_target_weight", PRIMARY_TARGET_DEFAULT),
            attack_castle_weight: g("attack_castle_weight", 100),
            empty_castle_weight: g("empty_castle_weight", 1000),
        }
    }

    /// Предел армий вторжения против игрока с `realms` провинциями: первая пара `invade_levels`, где
    /// `realms ≤ порог`, иначе `max_invade_armies`; не больше `max_invade_armies` (флаг `INVADE_LEVELS`).
    pub fn invade_cap(&self, realms: usize) -> usize {
        let lvl = self
            .invade_levels
            .iter()
            .find(|&&(r, _)| realms <= r)
            .map_or(self.max_invade_armies, |&(_, n)| n);
        lvl.min(self.max_invade_armies)
    }

    /// Вес подкрепления боя по оценке исхода `est` (−100 поражение … 0 равновесие … 100 разгром):
    /// кусочно-линейно по пяти точкам шапки `difficulty.in2`.
    pub fn reinforce_weight(&self, est: i64) -> i64 {
        let lerp = |x: i64, x0: i64, y0: i64, x1: i64, y1: i64| -> i64 {
            if x1 == x0 {
                y1
            } else {
                y0 + (y1 - y0) * (x - x0) / (x1 - x0)
            }
        };
        let (lt, lp, wp, wt) = (
            self.reinforce_losing_threshold,
            self.reinforce_losing_point,
            self.reinforce_winning_point,
            self.reinforce_winning_threshold,
        );
        if est <= lt || est >= wt {
            0
        } else if est <= lp {
            lerp(est, lt, 0, lp, self.reinforce_weight_losing)
        } else if est <= 0 {
            lerp(
                est,
                lp,
                self.reinforce_weight_losing,
                0,
                self.reinforce_weight_balanced,
            )
        } else if est <= wp {
            lerp(
                est,
                0,
                self.reinforce_weight_balanced,
                wp,
                self.reinforce_weight_winning,
            )
        } else {
            lerp(est, wp, self.reinforce_weight_winning, wt, 0)
        }
    }

    /// Вес нападения на армию по соотношению сил `ratio` (%): ≤ 50 — 0; 50…100 — от 0 до `base`;
    /// ≥ 100 — `base × ratio / 100`.
    pub fn fight_weight(base: i64, ratio: i64) -> i64 {
        if ratio <= 50 {
            0
        } else if ratio < 100 {
            base * (ratio - 50) / 50
        } else {
            base * ratio / 100
        }
    }
}

// ---------------------------------------------------------------------------------------------
// состояние
// ---------------------------------------------------------------------------------------------

/// Таблицы двора для найма и армий ИИ (Bevy держит их отдельным ресурсом): ставит
/// [`SimWorld::set_knight_tables`]. Не сохраняется — это данные.
#[derive(Debug, Clone, Default)]
pub struct KtRef(pub Option<Arc<KnightTables>>);

impl PartialEq for KtRef {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for KtRef {}

/// Миссия армии ИИ (`difficulty.in2`: «conquest / defence / suppress rebelions / recruit»).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mission {
    /// Набрать отряды у своего замка.
    Recruit,
    /// Оборонять свою провинцию.
    Defend(ProvinceId),
    /// Вторжение: взять провинцию державы `enemy`.
    Invade { enemy: usize, target: ProvinceId },
    /// Отозвана пополниться (меньше `min_recall_army_squads`).
    Recall,
    /// Подавить бунтовщиков в своей провинции.
    Rebels(ProvinceId),
}

/// Таймеры и память державы ИИ.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiKingdom {
    pub next_econ_ms: u64,
    pub next_mil_ms: u64,
    /// Миссии армий державы.
    pub missions: Vec<(ArmyId, Mission)>,
    /// Поездки армий с морем: куда едут ([`SimWorld::ai_trip`], Q32).
    #[serde(default)]
    pub trips: Vec<(ArmyId, ProvinceId)>,
    /// Армии, что идут в город за войсками (приказ 0x39, Q40): придут — сразу наберут.
    #[serde(default)]
    pub recruiting: Vec<ArmyId>,
    /// Наибольшие силы врагов, которые держава помнит в их провинциях (Q40, [`SimWorld::realm_forces`]).
    ///
    /// [`SimWorld::realm_forces`]: super::world::SimWorld::realm_forces
    #[serde(default)]
    pub seen: Vec<(ProvinceId, i64)>,
}

/// Счётчики ходов (отладка, смоук, тесты).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AiStats {
    pub econ_turns: u64,
    pub mil_turns: u64,
    pub builds: u64,
    pub hires: u64,
    pub governors: u64,
    pub routes: u64,
    pub armies: u64,
    pub recruits: u64,
    pub garrison_recruits: u64,
    pub wars: u64,
    pub peace_offers: u64,
    pub ally_calls: u64,
    pub attacks: u64,
    pub sieges: u64,
    pub plunders: u64,
    pub fights: u64,
    pub reinforcements: u64,
    pub food_trips: u64,
    /// Армии, которых ИИ увёл из проигранного боя (Q32).
    pub retreats: u64,
    /// Посадок на корабль и высадок (Q32).
    pub boardings: u64,
    pub landings: u64,
}

/// Одна запись журнала ходов (последние [`AI_LOG_CAP`]; флаг отладки «AI tick»).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiNote {
    pub at_ms: u64,
    pub kingdom: usize,
    pub what: String,
}

pub const AI_LOG_CAP: usize = 64;

/// Состояние ИИ (поле `SimWorld::ai`, сохраняется вместе с миром; старые сохранения — пустое, заводится
/// на первом ходе).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiState {
    pub ready: bool,
    pub kingdoms: Vec<AiKingdom>,
    /// Номер хода (индекс потока RNG).
    pub turns: u64,
    pub stats: AiStats,
    pub log: Vec<AiNote>,
    /// Планы стройки провинций, по номеру − 1 ([`super::ai_plan`], Q40).
    #[serde(default)]
    pub plans: Vec<Vec<super::tables::BuildingId>>,
    #[serde(skip)]
    pub kt: KtRef,
}

impl AiState {
    pub fn mission(&self, k: usize, army: ArmyId) -> Option<Mission> {
        self.kingdoms
            .get(k)?
            .missions
            .iter()
            .find(|(a, _)| *a == army)
            .map(|&(_, m)| m)
    }

    pub(crate) fn set_mission(&mut self, k: usize, army: ArmyId, m: Mission) {
        let Some(kd) = self.kingdoms.get_mut(k) else {
            return;
        };
        match kd.missions.iter_mut().find(|(a, _)| *a == army) {
            Some(slot) => slot.1 = m,
            None => kd.missions.push((army, m)),
        }
    }

    pub(crate) fn note(&mut self, at_ms: u64, kingdom: usize, what: String) {
        if self.log.len() >= AI_LOG_CAP {
            self.log.remove(0);
        }
        self.log.push(AiNote {
            at_ms,
            kingdom,
            what,
        });
    }
}

// ---------------------------------------------------------------------------------------------
// расписание
// ---------------------------------------------------------------------------------------------

impl SimWorld {
    /// Таблицы двора для ИИ (найм с кандидатами и внедрением шпионов, армии маршалов). Без них ИИ нанимает
    /// «голых» рыцарей (`hire`) и не выводит армий.
    pub fn set_knight_tables(&mut self, kt: Arc<KnightTables>) {
        self.ai.kt = KtRef(Some(kt));
    }

    pub fn ai_difficulty(&self, t: &SimTables) -> AiDifficulty {
        AiDifficulty::of(t, self.config.difficulty)
    }

    /// Держава ходит сама: не игрок и жива.
    /// Ключ провинции для журнала ИИ.
    pub(crate) fn ai_pkey(&self, p: crate::data::politmap::ProvinceId) -> &str {
        self.province(p).map_or("?", |s| s.key.as_str())
    }

    /// Ключ державы для журнала ИИ.
    pub(crate) fn ai_kkey(&self, k: usize) -> &str {
        self.kingdoms.get(k).map_or("?", |s| s.key.as_str())
    }

    pub fn is_ai(&self, k: usize) -> bool {
        self.player != Some(k) && self.alive(k)
    }

    /// Таймеры (`x:5ff2ce`, Q40): первый ход, экономический и военный, — в случайный миг первого же такта, дальше раз в
    /// такт. Поэтому к концу первых 45 с каждая держава уже потратилась на стройку.
    fn ai_init(&mut self, t: &SimTables, now: u64) {
        let d = self.ai_difficulty(t);
        let mut rng = SimRng::stream(self.seed, Stream::Ai, 3);
        self.ai
            .kingdoms
            .resize_with(self.kingdoms.len(), Default::default);
        for a in &mut self.ai.kingdoms {
            a.next_econ_ms = now + rng.range(1, d.economy_tick);
            a.next_mil_ms = now + rng.range(1, d.military_tick);
        }
        self.ai.ready = true;
    }

    /// Ближайший ход ИИ (игровые мс); `None` — ИИ на паузе.
    fn ai_next_due(&self) -> Option<u64> {
        if self.diplomacy.ai_paused || !self.ai.ready {
            return None;
        }
        self.ai
            .kingdoms
            .iter()
            .enumerate()
            .filter(|&(k, _)| self.is_ai(k))
            .map(|(_, a)| a.next_econ_ms.min(a.next_mil_ms))
            .min()
    }

    /// Армии до `until_ms` вперемешку с ходами ИИ (хук `SimWorld::ticks_with_armies`).
    pub(crate) fn ai_armies_to(&mut self, t: &SimTables, until_ms: u64) {
        if !self.ai.ready && !self.diplomacy.ai_paused {
            let now = self.armies.time_ms;
            self.ai_init(t, now);
        }
        if self.ai.kingdoms.len() < self.kingdoms.len() {
            self.ai
                .kingdoms
                .resize_with(self.kingdoms.len(), Default::default);
        }
        if self.ai.plans.is_empty() && !self.diplomacy.ai_paused {
            self.ai_make_plans(t);
        }
        // ход на момент `due`: армии сперва дошагивают до него (`ARMY_STEP_MS`)
        let mut guard = 0;
        while let Some(due) = self.ai_next_due() {
            if due > until_ms || guard > 10_000 {
                break;
            }
            guard += 1;
            self.armies_step_to(t, due);
            self.ai_run_due(t, due);
        }
        self.armies_step_to(t, until_ms);
    }

    /// Все ходы, назначенные на `now` и раньше. Часы на время хода стоят на `now` (`AI_CLOCK`): API двора
    /// (найм, внедрение шпиона) берут время из `clock.game_ms`, а `run_ticks` переводит часы вперёд
    /// сразу на все такты — без этого история ИИ зависела бы от нарезки времени.
    fn ai_run_due(&mut self, t: &SimTables, now: u64) {
        let saved = self.clock.game_ms;
        self.clock.game_ms = now;
        self.ai_run_due_at(t, now);
        self.clock.game_ms = saved;
    }

    fn ai_run_due_at(&mut self, t: &SimTables, now: u64) {
        let d = self.ai_difficulty(t);
        for k in 0..self.kingdoms.len() {
            let ai = self.is_ai(k);
            let (econ, mil) = {
                let a = &mut self.ai.kingdoms[k];
                let econ = a.next_econ_ms <= now;
                let mil = a.next_mil_ms <= now;
                if econ {
                    a.next_econ_ms = now.max(a.next_econ_ms) + d.economy_tick;
                }
                if mil {
                    a.next_mil_ms = now.max(a.next_mil_ms) + d.military_tick;
                }
                (econ, mil)
            };
            if !ai {
                continue;
            }
            if econ {
                self.ai.turns += 1;
                self.ai.stats.econ_turns += 1;
                let mut rng = SimRng::stream(self.seed, Stream::Ai, self.ai.turns << 8 | 1);
                self.ai_economy_turn(t, k, now, &mut rng);
            }
            if mil && self.alive(k) {
                self.ai.turns += 1;
                self.ai.stats.mil_turns += 1;
                let mut rng = SimRng::stream(self.seed, Stream::Ai, self.ai.turns << 8 | 2);
                self.ai_military_turn(t, &d, k, now, &mut rng);
            }
        }
    }
}
