//! Авторасчёт боя (Q15): живая симуляция на стратегической карте поверх входов Q14 (`docs/ARMY.md`).
//!
//! Сим headless и целочисленный, детерминирован зерном мира (`Stream::Battle`). Здесь — таблицы и типы:
//! [`BattleTables`] (группы и бонусы `bonuses.ini` из `units.json`, мораль `morale.in2` / `morale.csv` из
//! `constants.json`, пороги и награды опыта `econst Experience*`), правила-флаги [`CombatRules`], состояние
//! [`Combat`] (`SimWorld::combat`): идущие бои [`Fight`] с бойцами [`Fighter`], поправки морали, отчёты
//! [`BattleReport`]. Ход боя, мораль, исход и опыт — [`super::battle_world`]. Описание — `docs/BATTLE.md`.
//!
//! **Формула убийства** (`docs/calibration/exe-notes.md` §1, Q23c, код `KoH.exe`):
//! `eff = max(0, ⌊(100 − DFNCE_T) · ⌊(100 + бонус) · CTK_A / 100⌋ / 100⌋)` — защита в процентах;
//! шанс на удар `(ур_A − ур_T + 5) · eff · 20 / 100` (±20 % за уровень разницы); удар убивает, если
//! `Random(0..999) < шанс` (CTK — промилле).

use std::collections::{BTreeMap, HashMap, HashSet};

use serde_json::Value;

use super::ai_battle::AiBattle;
use super::army::{ArmyId, ArmyTables, BattleId, BattleKind, Fate, Side, UnitId};
use super::battle_rt::{RtBattle, RtUnit, rt_unit};
use super::court::KnightId;
use super::knights_skills::{MarshalBonuses, UnitClass};
use crate::data::politmap::ProvinceId;

// ---------------------------------------------------------------------------------------------
// таблицы
// ---------------------------------------------------------------------------------------------

/// Особенности отряда (`Units.txt SPECIAL`, разбор флагов — exe-notes §1, смещение +0xe0).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct UnitSpecial {
    pub defence_low_in_forest: bool,
    pub defence_hi_in_forest: bool,
    pub attack_low_in_forest: bool,
    pub attack_hi_in_forest: bool,
    pub autocharge: bool,
}

/// Боевые свойства типа отряда для авторасчёта (из `units.json`: `unit_file` + `design_table`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CombatUnit {
    pub mounted: bool,
    /// Стрелок (`.unit archer = 1` или класс `CRangedUnitDef`).
    pub ranged: bool,
    pub spear: bool,
    /// Осадная машина или башня (есть HP): в поле не цель (флаг `ENGINES_IN_FIELD`).
    pub machine: bool,
    /// Место в строю (`.unit battle_pos`): 0 — пехота и конница, 1 — стрелки, 2 — машины, 3 — гвардия маршала. В
    /// авторасчёте бьют сперва передних (`x:6926f0`).
    pub place: u8,
    pub special: UnitSpecial,
    /// Род войск для «мастерств» маршала (мечники, лучники, копейщики, конница).
    pub class: Option<UnitClass>,
}

/// Событие морали (`Misc/morale.csv`: scope, min, max, cap, time в секундах).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MoraleEvent {
    pub min: i64,
    pub max: i64,
    pub cap: Option<i64>,
    pub time_ms: u64,
}

impl MoraleEvent {
    /// Значение события: `max` (у «падающих» событий max — худший край: `loses 0…−10`).
    pub fn value(&self) -> i64 {
        self.max
    }

    /// Ограничить сумму однотипных поправок потолком `cap` (знак — как у поправки).
    pub fn capped(&self, sum: i64) -> i64 {
        match self.cap {
            Some(c) if c < 0 => sum.max(c),
            Some(c) => sum.min(c),
            None => sum,
        }
    }

    /// Привести значение фактора к диапазону `min…max` строки (как бы они ни были упорядочены).
    pub fn clamp(&self, v: i64) -> i64 {
        v.clamp(self.min.min(self.max), self.min.max(self.max))
    }
}

/// Шкала морали (`Misc/morale.in2 [levels]`): 0…10, база 10, бегство при 4, сдача при 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MoraleLevels {
    pub min: i64,
    pub max: i64,
    pub base: i64,
    pub surrender: i64,
    pub retreat: i64,
    /// Пороги цвета полоски (`terrible`, `low`, `average`): красный ≤ 2, оранжевый ≤ 5, жёлтый ≤ 8.
    pub terrible: i64,
    pub low: i64,
    pub average: i64,
}

/// Виды событий морали, которые сим применяет (имена строк `morale.csv`).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum MoraleKind {
    Loses,
    RetreatFriend,
    RetreatEnemy,
    FleeFriend,
    FleeEnemy,
    SurrenderFriend,
    SurrenderEnemy,
    KnightFight,
    KnightDeath,
    KingFight,
    KingDeath,
    UnitType,
    Hunger,
    Outnumber,
    BattleWon,
    CastleCaptured,
    Nightmarch,
    Running,
    InSea,
    Camping,
    Knight,
}

impl MoraleKind {
    pub const ALL: [MoraleKind; 21] = [
        MoraleKind::Loses,
        MoraleKind::RetreatFriend,
        MoraleKind::RetreatEnemy,
        MoraleKind::FleeFriend,
        MoraleKind::FleeEnemy,
        MoraleKind::SurrenderFriend,
        MoraleKind::SurrenderEnemy,
        MoraleKind::KnightFight,
        MoraleKind::KnightDeath,
        MoraleKind::KingFight,
        MoraleKind::KingDeath,
        MoraleKind::UnitType,
        MoraleKind::Hunger,
        MoraleKind::Outnumber,
        MoraleKind::BattleWon,
        MoraleKind::CastleCaptured,
        MoraleKind::Nightmarch,
        MoraleKind::Running,
        MoraleKind::InSea,
        MoraleKind::Camping,
        MoraleKind::Knight,
    ];

    pub fn key(self) -> &'static str {
        match self {
            MoraleKind::Loses => "loses",
            MoraleKind::RetreatFriend => "retreat_friend",
            MoraleKind::RetreatEnemy => "retreat_enemy",
            MoraleKind::FleeFriend => "flee_friend",
            MoraleKind::FleeEnemy => "flee_enemy",
            MoraleKind::SurrenderFriend => "surrender_friend",
            MoraleKind::SurrenderEnemy => "surrender_enemy",
            MoraleKind::KnightFight => "knight_fight",
            MoraleKind::KnightDeath => "knight_death",
            MoraleKind::KingFight => "king_fight",
            MoraleKind::KingDeath => "king_death",
            MoraleKind::UnitType => "unit_type",
            MoraleKind::Hunger => "hunger",
            MoraleKind::Outnumber => "outnumber",
            MoraleKind::BattleWon => "battle_won",
            MoraleKind::CastleCaptured => "castle_captured",
            MoraleKind::Nightmarch => "nightmarch",
            MoraleKind::Running => "running",
            MoraleKind::InSea => "in_sea",
            MoraleKind::Camping => "camping",
            MoraleKind::Knight => "knight",
        }
    }

    /// Запасное значение, если строки нет в данных (то же, что в `morale.csv` 1.05).
    fn fallback(self) -> MoraleEvent {
        let e = |min, max, cap, s: u64| MoraleEvent {
            min,
            max,
            cap,
            time_ms: s * 1000,
        };
        match self {
            MoraleKind::Loses => e(0, -10, None, 30),
            MoraleKind::RetreatFriend => e(-1, -1, Some(-2), 30),
            MoraleKind::RetreatEnemy => e(1, 1, Some(1), 30),
            MoraleKind::FleeFriend => e(-2, -2, Some(-2), 180),
            MoraleKind::FleeEnemy => e(1, 1, Some(1), 180),
            MoraleKind::SurrenderFriend => e(0, -2, Some(-3), 30),
            MoraleKind::SurrenderEnemy => e(1, 1, Some(1), 30),
            MoraleKind::KnightFight => e(0, 3, Some(3), 30),
            MoraleKind::KnightDeath => e(0, -3, Some(-3), 180),
            MoraleKind::KingFight => e(0, 5, Some(5), 30),
            MoraleKind::KingDeath => e(0, -7, Some(-7), 300),
            MoraleKind::UnitType => e(-2, 2, None, 0),
            MoraleKind::Hunger => e(-4, -6, None, 0),
            MoraleKind::Outnumber => e(-2, 2, None, 0),
            MoraleKind::BattleWon => e(0, 2, Some(6), 600),
            MoraleKind::CastleCaptured => e(0, 3, Some(3), 600),
            MoraleKind::Nightmarch => e(0, 0, Some(0), 300),
            MoraleKind::Running => e(-1, -1, Some(-1), 30),
            MoraleKind::InSea => e(-3, -3, None, 0),
            MoraleKind::Camping => e(0, 5, Some(5), 300),
            MoraleKind::Knight => e(3, 5, None, 0),
        }
    }
}

/// Опыт отрядов (`econst Experience*`, exe-notes §2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XpConst {
    /// Пороги ступеней `ExperienceRookie/Regular/Elite/Veteran` = 5000 / 15000 / 30000 / 50000;
    /// последний — потолок суммы.
    pub thresholds: [u32; 4],
    /// `ExperienceBattle` 300, `ExperienceSiege` 200, `ExperienceAssault` 500.
    pub battle: u32,
    pub siege: u32,
    pub assault: u32,
    /// `ExperienceKill` 1, `ExperienceNobleKill` 300, `ExperiencePrinceKill` 500, `ExperienceKingKill` 1000.
    pub kill: u32,
    pub noble: u32,
    pub prince: u32,
    pub king: u32,
}

impl XpConst {
    /// Ступень 0…3: сколько порогов строго меньше опыта (exe `FUN_0055b910`), не больше 3.
    pub fn level(&self, xp: u32) -> u8 {
        let xp = xp.min(self.thresholds[3]);
        (self.thresholds.iter().filter(|&&t| t < xp).count() as u8).min(3)
    }

    pub fn cap(&self) -> u32 {
        self.thresholds[3]
    }
}

/// Таблицы боя: свойства отрядов, бонусы `bonuses.ini`, шансы `eff`, мораль, опыт.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BattleTables {
    pub units: Vec<CombatUnit>,
    /// Группы `bonuses.ini` (предопределённые и `[groups]`): член ли отряд группы.
    pub groups: BTreeMap<String, Vec<bool>>,
    /// Сумма бонусов, %: `[атакующий][цель]`, ближний и дальний.
    pub bonus_melee: Vec<Vec<i64>>,
    pub bonus_ranged: Vec<Vec<i64>>,
    /// `eff` — шанс на удар при равных уровнях, ‰ (бонус × CTK, затем защита в процентах).
    pub eff_melee: Vec<Vec<i64>>,
    pub eff_ranged: Vec<Vec<i64>>,
    pub levels: MoraleLevels,
    pub events: BTreeMap<MoraleKind, MoraleEvent>,
    pub xp: XpConst,
    /// `econst SquadsNearbyRange` = 1000 — «соседние отряды» для событий range (мировые px).
    pub nearby_range: i64,
    /// Башня укреплений (`guard_towerunit`): стреляет при штурме укреплённого лагеря и на переправе.
    pub tower: Option<UnitId>,
    pub castle_guard: Option<UnitId>,
    /// Числа realtime-боя Q28 (`battle_units.json`) по номеру отряда.
    pub rt: Vec<RtUnit>,
}

fn num(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_f64().map(|f| f as i64))
}

/// Предопределённые группы `bonuses.ini` (шапка файла: ALL, MELEE, RANGED, MOUNTED, INFANTRY, SIEGE,
/// SWORD, SPEAR, ARROW, STONE, HEALTH, NOHEALTH, NOATTACK) по флагам `.unit` и `Units.txt`.
fn predefined(u: &Value) -> Vec<(&'static str, bool)> {
    let f = &u["unit_file"];
    let d = &u["design_table"];
    let flag = |k: &str| num(&f[k]) == Some(1);
    let ranged = flag("archer") || f["class"].as_str() == Some("CRangedUnitDef");
    let siege = flag("siege");
    let health = flag("hashealth") || num(&d["hp"]).is_some();
    let mounted = flag("mounted");
    let spear = flag("spear");
    let ctk_m = num(&d["ctk_melee"]).unwrap_or(0);
    let ctk_r = num(&d["ctk_ranged"]).unwrap_or(0);
    let melee = !ranged && !siege && !health && ctk_m > 0;
    let id = u["id"].as_str().unwrap_or("");
    vec![
        ("ALL", true),
        ("MELEE", melee),
        ("RANGED", ranged),
        ("MOUNTED", mounted),
        ("INFANTRY", !mounted && !siege && !health),
        ("SIEGE", siege),
        ("SWORD", melee && !spear),
        ("SPEAR", spear),
        ("ARROW", ranged && !siege && !health),
        (
            "STONE",
            id.contains("catapult") || id.contains("trebuchet") || id.contains("mangonel"),
        ),
        ("HEALTH", health),
        ("NOHEALTH", !health),
        ("NOATTACK", ctk_m == 0 && ctk_r == 0),
    ]
}

/// Разбор выражения группы `bonuses.ini`: `A * B` — пересечение, `A - B` — разность, `a, b` —
/// объединение; имена — группы или id отрядов.
struct GroupEval<'a> {
    n: usize,
    index: &'a HashMap<String, UnitId>,
    defs: &'a BTreeMap<String, String>,
    done: BTreeMap<String, Vec<bool>>,
    busy: HashSet<String>,
}

impl GroupEval<'_> {
    fn name(&mut self, s: &str) -> Vec<bool> {
        let s = s.trim();
        if let Some(v) = self.done.get(s) {
            return v.clone();
        }
        if let Some(e) = self.defs.get(s).cloned()
            && self.busy.insert(s.to_owned())
        {
            let v = self.expr(&e);
            self.busy.remove(s);
            self.done.insert(s.to_owned(), v.clone());
            return v;
        }
        let mut v = vec![false; self.n];
        if let Some(&u) = self.index.get(s) {
            v[u as usize] = true;
        }
        v
    }

    fn expr(&mut self, e: &str) -> Vec<bool> {
        if e.contains(',') {
            let mut v = vec![false; self.n];
            for part in e.split(',') {
                for (x, y) in v.iter_mut().zip(self.expr(part)) {
                    *x |= y;
                }
            }
            return v;
        }
        // левоассоциативно: последний оператор делит выражение
        let minus = e.rfind(" - ");
        let times = e.rfind(" * ");
        let at = match (minus, times) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        };
        if let Some(i) = at {
            let (l, r) = (&e[..i], &e[i + 3..]);
            let op_minus = minus == Some(i);
            let a = self.expr(l);
            let b = self.expr(r);
            return a
                .into_iter()
                .zip(b)
                .map(|(x, y)| if op_minus { x && !y } else { x && y })
                .collect();
        }
        self.name(e)
    }
}

impl BattleTables {
    /// `units` — `units.json` (`units`, `unit_groups`, `bonuses`), `constants` — `constants.json`
    /// (`morale`, `morale_events_live`, `econst`), `army` — уже построенные таблицы Q14 (индексы отрядов).
    pub fn from_values(units: &Value, constants: &Value, army: &ArmyTables) -> Self {
        let n = army.units.len();
        let list: Vec<&Value> = units["units"]
            .as_array()
            .map(|a| a.iter().filter(|u| u["id"].as_str().is_some()).collect())
            .unwrap_or_default();
        // предопределённые группы
        let mut done: BTreeMap<String, Vec<bool>> = BTreeMap::new();
        let mut cu = vec![CombatUnit::default(); n];
        for u in &list {
            let Some(&uid) = u["id"].as_str().and_then(|id| army.index.get(id)) else {
                continue;
            };
            for (g, on) in predefined(u) {
                done.entry(g.to_owned()).or_insert_with(|| vec![false; n])[uid as usize] = on;
            }
            let sp = u["design_table"]["special"].as_str().unwrap_or("");
            let has = |k: &str| sp.split(',').any(|s| s.trim() == k);
            let f = &u["unit_file"];
            cu[uid as usize] = CombatUnit {
                mounted: num(&f["mounted"]) == Some(1),
                ranged: num(&f["archer"]) == Some(1)
                    || f["class"].as_str() == Some("CRangedUnitDef"),
                spear: num(&f["spear"]) == Some(1),
                machine: num(&f["siege"]) == Some(1)
                    || num(&f["hashealth"]) == Some(1)
                    || num(&u["design_table"]["hp"]).is_some(),
                place: num(&f["battle_pos"]).unwrap_or(0) as u8,
                special: UnitSpecial {
                    defence_low_in_forest: has("defence_low_in_forest"),
                    defence_hi_in_forest: has("defence_hi_in_forest"),
                    attack_low_in_forest: has("attack_low_in_forest"),
                    attack_hi_in_forest: has("attack_hi_in_forest"),
                    autocharge: has("autocharge"),
                },
                class: None,
            };
        }
        let defs: BTreeMap<String, String> = units["unit_groups"]
            .as_object()
            .map(|o| {
                o.iter()
                    .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned())))
                    .collect()
            })
            .unwrap_or_default();
        let mut ev = GroupEval {
            n,
            index: &army.index,
            defs: &defs,
            done,
            busy: HashSet::new(),
        };
        for k in defs.keys() {
            ev.name(k);
        }
        // бонусы
        let mut bonus_melee = vec![vec![0i64; n]; n];
        let mut bonus_ranged = vec![vec![0i64; n]; n];
        for b in units["bonuses"].as_array().into_iter().flatten() {
            let (Some(ag), Some(tg), Some(pct)) = (
                b["attacker_group"].as_str(),
                b["target_group"].as_str(),
                num(&b["percent"]),
            ) else {
                continue;
            };
            let a = ev.expr(ag);
            let tt = ev.expr(tg);
            let table = if b["kind"].as_str() == Some("ranged") {
                &mut bonus_ranged
            } else {
                &mut bonus_melee
            };
            for (ai, _) in a.iter().enumerate().filter(|(_, x)| **x) {
                for (ti, _) in tt.iter().enumerate().filter(|(_, x)| **x) {
                    table[ai][ti] += pct;
                }
            }
        }
        let groups = ev.done;
        let member = |g: &str, u: usize| groups.get(g).is_some_and(|v| v[u]);
        // род войск для мастерств: конница, копейщики, лучники, мечники (пехота ближнего боя без копий)
        for (u, c) in cu.iter_mut().enumerate() {
            c.class = if member("MOUNTED", u) {
                Some(UnitClass::Cavalry)
            } else if member("ARROW", u) {
                Some(UnitClass::Archer)
            } else if member("SPEAR", u) && member("INFANTRY", u) {
                Some(UnitClass::Spear)
            } else if member("MELEE", u) && member("INFANTRY", u) {
                Some(UnitClass::Sword)
            } else {
                None
            };
        }
        let eff = |bonus: &Vec<Vec<i64>>, ranged: bool| -> Vec<Vec<i64>> {
            (0..n)
                .map(|a| {
                    let d = &army.units[a];
                    let ctk = if ranged { d.ctk_ranged } else { d.ctk_melee };
                    (0..n)
                        .map(|tg| kill_eff(ctk, bonus[a][tg], army.units[tg].defence))
                        .collect()
                })
                .collect()
        };
        let eff_melee = eff(&bonus_melee, false);
        let eff_ranged = eff(&bonus_ranged, true);

        let lv = &constants["morale"]["levels"];
        let li = |k: &str, d: i64| num(&lv[k]).unwrap_or(d);
        let levels = MoraleLevels {
            min: li("min", 0),
            max: li("max", 10),
            base: li("base", 10),
            surrender: li("surrender", 0),
            retreat: li("retreat", 4),
            terrible: li("terrible", 2),
            low: li("low", 5),
            average: li("average", 8),
        };
        let rows = constants["morale_events_live"]["rows"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let events = MoraleKind::ALL
            .iter()
            .map(|&k| {
                let fb = k.fallback();
                let e = rows
                    .iter()
                    .find(|r| r["event"].as_str() == Some(k.key()))
                    .map(|r| MoraleEvent {
                        min: num(&r["min"]).unwrap_or(fb.min),
                        max: num(&r["max"]).unwrap_or(fb.max),
                        cap: num(&r["cap"]),
                        time_ms: num(&r["time"]).map_or(fb.time_ms, |s| s.max(0) as u64 * 1000),
                    })
                    .unwrap_or(fb);
                (k, e)
            })
            .collect();
        let e = &constants["econst"];
        let ei = |k: &str, d: i64| num(&e[k]).unwrap_or(d).max(0) as u32;
        let xp = XpConst {
            thresholds: [
                ei("ExperienceRookie", 5000),
                ei("ExperienceRegular", 15000),
                ei("ExperienceElite", 30000),
                ei("ExperienceVeteran", 50000),
            ],
            battle: ei("ExperienceBattle", 300),
            siege: ei("ExperienceSiege", 200),
            assault: ei("ExperienceAssault", 500),
            kill: ei("ExperienceKill", 1),
            noble: ei("ExperienceNobleKill", 300),
            prince: ei("ExperiencePrinceKill", 500),
            king: ei("ExperienceKingKill", 1000),
        };
        Self {
            units: cu,
            groups,
            bonus_melee,
            bonus_ranged,
            eff_melee,
            eff_ranged,
            levels,
            events,
            xp,
            nearby_range: num(&e["SquadsNearbyRange"]).unwrap_or(1000),
            tower: army.unit("guard_towerunit"),
            castle_guard: army.unit("castle guard"),
            rt: army
                .units
                .iter()
                .map(|u| RtUnit {
                    force: u.ctk_melee.max(u.ctk_ranged),
                    ..rt_unit(&u.id)
                })
                .collect(),
        }
    }

    pub fn ev(&self, k: MoraleKind) -> MoraleEvent {
        self.events.get(&k).copied().unwrap_or_else(|| k.fallback())
    }

    pub fn in_group(&self, g: &str, u: UnitId) -> bool {
        self.groups.get(g).is_some_and(|v| v[u as usize])
    }

    /// Числа юнита в realtime-бою Q28.
    pub fn rt(&self, u: UnitId) -> &RtUnit {
        &self.rt[u as usize]
    }

    pub fn unit(&self, u: UnitId) -> &CombatUnit {
        &self.units[u as usize]
    }
}

/// `eff` без уровней (exe-notes §1): бонус «200m» — ×3, защита — процент снижения.
pub fn kill_eff(ctk: i64, bonus_pct: i64, defence: i64) -> i64 {
    let e = (100 + bonus_pct) * ctk / 100;
    ((100 - defence) * e / 100).max(0)
}

/// Шанс на удар с уровнями опыта 0…3 (exe `FUN_005ced80`): `(ур_A − ур_T + 5) · eff · 20 / 100`.
pub fn level_chance(eff: i64, lv_a: u8, lv_t: u8) -> i64 {
    (lv_a as i64 - lv_t as i64 + 5) * eff * 20 / 100
}

/// Натиск (exe `FUN_006bd140`): прогресс разгона `v` 0…1000 → множитель `(100 + c) / 100`,
/// `c = 2v` до середины и `2(1000 − v)` после; пик — ×11.
pub fn charge_pct(v: i64) -> i64 {
    let v = v.clamp(0, 1000);
    100 + if v <= 500 { 2 * v } else { 2 * (1000 - v) }
}

// ---------------------------------------------------------------------------------------------
// правила (флаги — `docs/BATTLE.md`)
// ---------------------------------------------------------------------------------------------

/// Кандидаты, которых нет в данных и коде exe (интерим до калибровки в VM).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct CombatRules {
    /// `LIVE_BATTLE`: бой ведёт Q15 (иначе — заглушка Q14 `auto_resolve_ms` или ожидание).
    pub live: bool,
    /// `BATTLE_ROUND`: раунд обмена ударами, игровые мс — каждый боец бьёт раз за раунд.
    pub round_ms: u64,
    /// `MAP_RULES`: бой, который игрок не ведёт, считается по-exe (Q40, [`super::battle_land`]); иначе — раундами
    /// Q15 с построениями и местностью.
    pub map_rules: bool,
    /// `APPROACH`: раундов сближения, когда бьют только стрелки (на переправе — `river_approach`).
    pub approach_rounds: u32,
    pub river_approach_rounds: u32,
    /// `BATTLE_MAX`: дольше этого бой не идёт — атакующий отходит, побеждает защитник. В оригинале предела нет
    /// (`x:57b2f0`), это страховка: бегство на [`ROUT_MS`] растягивает бой.
    pub max_ms: u64,
    /// `MARSHAL_CAPTURE`: гвардия перебита — маршал в плену с этим шансом %, иначе погиб.
    pub capture_pct: i64,
    /// `OUTNUMBER`: перевес в числе ≥ этого % — ±1, ≥ `outnumber_2_pct` — ±2 (`morale.csv outnumber`).
    pub outnumber_1_pct: i64,
    pub outnumber_2_pct: i64,
    /// `TOWERS`: башен у защитника укреплённого лагеря / переправы / города со стенами.
    pub towers: u32,
    /// `WALL_ARROWS`: стрелы по гарнизону на стене — % (exe: цель на стене × 40 %).
    pub wall_ranged_pct: i64,
    /// `HILL_HEIGHT`: перепад высот стрелков (exe ±150) на холмах и в горах: защитник выше.
    pub hill_height: i64,
    pub mountain_height: i64,
    /// `REINFORCE_RADIUS`: армия ближе этого (мировые px) может прийти подкреплением.
    pub reinforce_radius: i64,
    /// `HUNGER_STARVING`: у осаждённых в голод — худший край `hunger` (−6), иначе −4.
    pub starving_worst: bool,
    /// `MARSHAL_XP`: маршал получает опыт боя и убитых своей армии (как отряды).
    pub marshal_xp: bool,
    /// `XP_BOTH_SIDES`: опыт боя получают выжившие обеих сторон.
    pub xp_both_sides: bool,
    /// `CHARGE_SHARE`: доля прибавки натиска exe (до +1000 %) в раунде авторасчёта, % — в поле натиск
    /// бьёт лишь первыми ударами, здесь же бросок — каждому бойцу отряда (10 → пик ×2, в среднем ×1,5).
    pub charge_share_pct: i64,
    /// `GUARD_BEHIND`: гвардия маршала стоит за отрядами — её бьют лишние ударные отряды и после строя.
    pub guard_behind: bool,
    /// `MORALE_STANDING_CAP`: постоянная часть морали (база, юнит, вожди, вера, голод, перевес, лагерь,
    /// победы) сначала ограничена 0…10, потери и события боя — поверх: отряд без поправок бежит,
    /// потеряв 60 % людей, а вожди не делают его бессмертным.
    pub standing_cap: bool,
    // --- построения и боевой вид (Q16; флаги до калибровки в VM) ---
    /// `SQUARE_CAV`: конница бьёт по квадрату хуже на этот % (руководство с. 41: Square —
    /// основное построение мечников, ломает натиск).
    pub square_cav_pct: i64,
    /// `SQUARE_FLANK`: фланг / тыл по квадрату хуже на этот % (Square «защищает фланги»).
    pub square_flank_pct: i64,
    /// `WEDGE_CHARGE`: клин с конницей получает плюс к натиску, % (клин ломает строй).
    pub wedge_charge_pct: i64,
    /// `WEDGE_SHOCK`: слом морали цели от клина (клин «lower their morale»), пунктов морали.
    pub wedge_shock: i64,
    /// `LINE_SPEAR`: шеренги копий бьют лучше на этот % (задние ряды бьют вместе с передними).
    pub line_spear_pct: i64,
    /// `LINE_ARROW`: шеренги стрелков бьют лучше на этот % (построение «good for ranged units»).
    pub line_arrow_pct: i64,
    /// `DENSITY_MELEE`: плотная застройка + этот % ближнего боя, редкая − (с. 41).
    pub density_melee_pct: i64,
    /// `DENSITY_ARROW`: по плотной цели стрелы попадают лучше на этот %, по редкой хуже.
    pub density_arrow_pct: i64,
    /// `FOREST_MOUNTED`: конница в лесу бьёт хуже на этот % («forests are a serious hurdle
    /// for all mounted units», с. 40).
    pub forest_mounted_pct: i64,
    /// `NIGHT_RANGED` / `NIGHT_MELEE`: ночью стрелки и ближний бой бьют с этими % (Ночной
    /// охотник маршала — сверху, `night_attack_pct`).
    pub night_ranged_pct: i64,
    pub night_melee_pct: i64,
    /// `WEATHER_RANGED`: дождь и снег (частицы `particles.in2`) режут стрельбу на этот %.
    pub weather_ranged_pct: i64,
    /// `NIGHT_PCT` / `RAIN_PCT` / `SNOW_PCT`: шансы ночи, дождя и снега при начале боя
    /// (бросок от `Stream::BattleView`; снег — только горы).
    pub night_pct: u32,
    pub rain_pct: u32,
    pub snow_pct: u32,
    /// `REALTIME_LEAD` (Q28): бой, который игрок ведёт сам, идёт realtime-движком; иначе — раундами Q15.
    pub realtime_lead: bool,
}

impl Default for CombatRules {
    fn default() -> Self {
        Self {
            live: true,
            round_ms: 1000,
            map_rules: true,
            approach_rounds: 2,
            river_approach_rounds: 4,
            max_ms: 600_000,
            capture_pct: 50,
            outnumber_1_pct: 150,
            outnumber_2_pct: 200,
            towers: 2,
            wall_ranged_pct: 40,
            hill_height: 75,
            mountain_height: 150,
            reinforce_radius: 4000,
            starving_worst: true,
            marshal_xp: true,
            xp_both_sides: true,
            charge_share_pct: 10,
            guard_behind: true,
            standing_cap: true,
            square_cav_pct: 30,
            square_flank_pct: 5,
            wedge_charge_pct: 25,
            wedge_shock: 2,
            line_spear_pct: 10,
            line_arrow_pct: 10,
            density_melee_pct: 10,
            density_arrow_pct: 10,
            forest_mounted_pct: 30,
            night_ranged_pct: 75,
            night_melee_pct: 90,
            weather_ranged_pct: 20,
            night_pct: 20,
            rain_pct: 15,
            snow_pct: 10,
            realtime_lead: true,
        }
    }
}

// ---------------------------------------------------------------------------------------------
// состояние
// ---------------------------------------------------------------------------------------------

/// Снимок боевых навыков маршала (из [`MarshalBonuses`], Q9). Обновляется вместе с бонусами карты
/// (`SimWorld::refresh_battle_edges`, нужны `KnightTables`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Edge {
    pub morale: i64,
    pub enemy_morale: i64,
    pub morale_enemy_land: i64,
    pub morale_at_sea: i64,
    pub morale_vs_infidels: i64,
    pub sea_battle_pct: i64,
    pub night_attack_pct: i64,
    pub rebels_attack_pct: i64,
    pub tactics_pct: i64,
    pub guard_attack_pct: i64,
    pub ranged_damage_pct: i64,
    pub arrows_pct: i64,
    pub recover_pct: i64,
    pub unit_xp_pct: [i64; 4],
}

impl Edge {
    pub fn of(b: &MarshalBonuses) -> Self {
        Self {
            morale: b.morale,
            enemy_morale: b.enemy_morale,
            morale_enemy_land: b.morale_enemy_land,
            morale_at_sea: b.morale_at_sea,
            morale_vs_infidels: b.morale_vs_infidels,
            sea_battle_pct: b.sea_battle_pct,
            night_attack_pct: b.night_attack_pct,
            rebels_attack_pct: b.rebels_attack_pct,
            tactics_pct: b.tactics_pct,
            guard_attack_pct: b.guard_attack_pct,
            ranged_damage_pct: b.ranged_damage_pct,
            arrows_pct: b.arrows_pct,
            recover_pct: b.recover_pct,
            unit_xp_pct: b.unit_xp_pct,
        }
    }

    /// Обратно в [`MarshalBonuses`] — чтобы звать крючки Q9 `morale_in` / `attack_pct_in`.
    pub fn bonuses(&self) -> MarshalBonuses {
        MarshalBonuses {
            morale: self.morale,
            enemy_morale: self.enemy_morale,
            morale_enemy_land: self.morale_enemy_land,
            morale_at_sea: self.morale_at_sea,
            morale_vs_infidels: self.morale_vs_infidels,
            sea_battle_pct: self.sea_battle_pct,
            night_attack_pct: self.night_attack_pct,
            rebels_attack_pct: self.rebels_attack_pct,
            tactics_pct: self.tactics_pct,
            guard_attack_pct: self.guard_attack_pct,
            ranged_damage_pct: self.ranged_damage_pct,
            arrows_pct: self.arrows_pct,
            recover_pct: self.recover_pct,
            unit_xp_pct: self.unit_xp_pct,
            ..Default::default()
        }
    }
}

/// Откуда боец: отряд армии, гвардия маршала, машина, отряд гарнизона, стража, башня.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Src {
    Squad(ArmyId, u16),
    Guard(ArmyId),
    Engine(ArmyId, u16),
    Garrison(ProvinceId, u16),
    TownGuard,
    Tower(u16),
}

impl Src {
    pub fn army(self) -> Option<ArmyId> {
        match self {
            Src::Squad(a, _) | Src::Guard(a) | Src::Engine(a, _) => Some(a),
            _ => None,
        }
    }

    /// Можно ли бить этого бойца (машины и башни в поле — не цели).
    pub fn targetable(self) -> bool {
        !matches!(self, Src::Engine(..) | Src::Tower(_))
    }
}

/// Вид построения (руководство с. 40–41, отчёт 972): шеренги, квадрат, клин.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum FormKind {
    /// Line (I): 2–3 шеренги — копья и стрелки; задние ряды бьют вместе с передними.
    #[default]
    Line,
    /// Square (Q): мечники; защищает фланги и тыл, ломает натиск конницы.
    Square,
    /// Wedge (W): клин — конница и тевтонцы; ломает строй и мораль врага.
    Wedge,
}

/// Плотность построения (руководство с. 41): «Narrow / Widen» (N / D).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum Density {
    /// Плотная: лучше в ближнему бою, уязвимее для стрел.
    Narrow,
    #[default]
    Normal,
    /// Редкая: хуже в ближнему бою, труднее попасть стрелами.
    Wide,
}

/// Построение отряда (боевой вид Q16): вид, плотность, разворот (E / R), особые приказы
/// «Стоять насмерть» (G) и «Не стрелять» (F). В бой входит через [`super::battle_world`]:
/// Square против конницы и флангов, Wedge — натиск и слом морали, шеренги Line — копья и стрелы,
/// плотность — ближний бой и стрелы, Hold Fire — залпы, Stand Ground — отказ от отступления.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Formation {
    pub kind: FormKind,
    pub density: Density,
    /// Сторона строя (0…8): разворот E / R в боевом виде.
    pub facing: u8,
    /// «Стоять насмерть» (G): при морали ≤ `retreat` не бежит (сдаётся по-прежнему при ≤ 0).
    pub stand_ground: bool,
    /// «Не стрелять» (F): стрелки не бьют залпами (врукопашную — да).
    pub hold_fire: bool,
}

impl Default for Formation {
    fn default() -> Self {
        Self {
            kind: FormKind::Line,
            density: Density::Normal,
            facing: 0,
            stand_ground: false,
            hold_fire: false,
        }
    }
}

/// Бегство по морали длится столько, если отряд не вернут в бой раньше (`x:69c3e0`).
pub const ROUT_MS: u64 = 60_000;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum FState {
    #[default]
    Fighting,
    /// Ушёл с поля: маршал пал, армия разбежалась — в бою больше не участвует, люди целы. Бегство по морали —
    /// временное, см. [`Fighter::rout_until`].
    Fled,
    /// Мораль ≤ `surrender` (0): сдался — отряд потерян.
    Surrendered,
    /// Перебит.
    Dead,
    /// Ушёл с армией (отступление).
    Left,
}

/// Боец авторасчёта — отряд целиком.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Fighter {
    pub side: Side,
    pub src: Src,
    pub unit: UnitId,
    pub men: u32,
    /// Бойцов при вступлении в бой (для фактора потерь `loses`).
    pub men0: u32,
    pub level: u8,
    pub state: FState,
    /// Текущая мораль 0…10 (последний раунд).
    pub morale: i64,
    pub kills: u32,
    /// Опыт за убийства в этом бою (рыцари, принцы, короли — по своей цене).
    pub kill_xp: u32,
    /// Натиск уже был (конница бьёт с разгона в первом раунде ближнего боя).
    pub charged: bool,
    /// Номер раунда, с которого боец в бою (подкрепления подходят позже).
    pub joined_round: u32,
    /// Построение (боевой вид Q16; по умолчанию шеренги).
    #[serde(default)]
    pub formation: Formation,
    /// Слом морали клином (Wedge): ≤ 0, каждый раунд восстанавливается на 1.
    #[serde(default)]
    pub shock: i64,
    /// Бегство по морали (статус 6 оригинала, `x:69c3e0`): до этой мс отряд не бьёт, но остаётся на поле — целью и
    /// в счёте своей стороны. Удар врукопашную возвращает его в строй раньше (`x:691f00`). 0 — не бежит.
    #[serde(default)]
    pub rout_until: u64,
    /// Авторасчёт (`battle_land`): следующий залп, мс.
    #[serde(default)]
    pub next_shot: u64,
    /// Авторасчёт: когда отряд последний раз били врукопашную, мс.
    #[serde(default)]
    pub pressed_ms: u64,
    /// Авторасчёт: выпущено стрел.
    #[serde(default)]
    pub shot: u32,
}

impl Fighter {
    /// Бежит по морали, но с поля не ушёл.
    pub fn routed(&self) -> bool {
        self.state == FState::Fighting && self.rout_until > 0
    }
}

/// Временная поправка морали стороны (события `battle` / `range` из `morale.csv`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TimedMod {
    pub kind: MoraleKind,
    pub side: Side,
    /// `range`: только отряды этой армии (соседи), иначе вся сторона.
    pub army: Option<ArmyId>,
    pub value: i64,
    pub until_ms: u64,
}

/// Поправка морали армии вне боя (`battle_won`, `castle_captured`: до 10 минут).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ArmyMod {
    pub kind: MoraleKind,
    pub value: i64,
    pub until_ms: u64,
}

/// Армия в бою: кто ведёт, пал ли маршал.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FightArmy {
    pub army: ArmyId,
    pub side: Side,
    pub kingdom: Option<usize>,
    pub marshal: Option<KnightId>,
    pub king: bool,
    pub prince: bool,
    /// Маршал пал (гвардия перебита / сдалась): армия бежит, судьба — в `fate`.
    pub fallen: bool,
    pub fate: Option<Fate>,
    /// В лагере: минут стоянки (фактор `camping`, 0…5).
    pub camp_ms: u64,
    pub hungry: bool,
}

/// Заметка хода боя (для панели): бегство, сдача, гибель маршала, подход подкреплений.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Note {
    Fled {
        side: Side,
        unit: UnitId,
    },
    Surrendered {
        side: Side,
        unit: UnitId,
    },
    Destroyed {
        side: Side,
        unit: UnitId,
    },
    MarshalFell {
        side: Side,
        army: ArmyId,
        fate: Fate,
        king: bool,
    },
    Reinforced {
        side: Side,
        army: ArmyId,
    },
    Retreated {
        side: Side,
        army: ArmyId,
    },
}

/// Идущий бой авторасчёта.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Fight {
    pub battle: BattleId,
    pub round: u32,
    pub next_ms: u64,
    pub started_ms: u64,
    pub fighters: Vec<Fighter>,
    pub armies: Vec<FightArmy>,
    pub mods: Vec<TimedMod>,
    /// Убито врагов стороной: [атакующий, защитник].
    pub kills: [u32; 2],
    pub notes: Vec<(u32, Note)>,
    /// Осада: город сдаётся, когда запас опустится до этого (вторая фаза голода, exe §3).
    pub siege_end: Option<i64>,
    /// Башни уже поставлены (их не добавляют дважды).
    pub towers: bool,
    /// Гарнизон и стража уже в бою.
    pub garrison: bool,
    /// Город голодал в осаде (штурм после голода — мораль защитника `hunger` −6).
    pub starving: bool,
    /// Бой начался осадой (опыт `ExperienceSiege` при сдаче).
    pub was_siege: bool,
    /// Фаза развёртывания (боевой вид Q16): раунды идут только после `fight_deploy`.
    /// Свиток «I'll Lead» ставит `false`; авторасчёт — сразу `true`.
    #[serde(default = "default_deployed")]
    pub deployed: bool,
    /// Realtime-бой Q28: есть у боя, который игрок ведёт сам («I'll Lead»), — тогда вместо раундов идут
    /// тики движка ([`super::battle_rt`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rt: Option<Box<RtBattle>>,
}

fn default_deployed() -> bool {
    true
}

/// Как бой ведётся — ответ на свиток боя (отчёт 957): «Assault» — авторасчёт на карте (панель Q15),
/// «I'll Lead» — боевой вид с развёртыванием. Вернуться в боевой вид нельзя: один выбор на бой.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LeadChoice {
    /// Наблюдать: живой бой на стратегической карте.
    #[default]
    Watch,
    /// Вести самому: боевой вид (фаза развёртывания до `fight_deploy`).
    Lead,
}

impl Fight {
    /// Армия без маршала (бунтовщики, ополчение), у которой перебит первый отряд, стороны не держит:
    /// `x:57b2f0` смотрит на людей головного отряда. Сдавшийся головной людей не теряет — не в счёт.
    pub fn headless(&self, army: ArmyId) -> bool {
        self.armies
            .iter()
            .any(|a| a.army == army && a.marshal.is_none())
            && self
                .fighters
                .iter()
                .any(|x| x.src == Src::Squad(army, 0) && x.state == FState::Dead)
    }

    /// Стороне `s` есть кем драться (`x:57b2f0`): боец на ногах в армии, не потерявшей голову ([`Self::headless`]).
    pub fn stands(&self, s: Side) -> bool {
        self.fighters.iter().any(|x| {
            x.side == s
                && x.state == FState::Fighting
                && x.src.targetable()
                && !x.src.army().is_some_and(|a| self.headless(a))
        })
    }

    pub fn side_men(&self, s: Side) -> u32 {
        self.fighters
            .iter()
            .filter(|f| f.side == s && f.state == FState::Fighting && f.src.targetable())
            .map(|f| f.men)
            .sum()
    }

    pub fn side_start(&self, s: Side) -> u32 {
        self.fighters
            .iter()
            .filter(|f| f.side == s && f.src.targetable())
            .map(|f| f.men0)
            .sum()
    }

    pub fn army(&self, id: ArmyId) -> Option<&FightArmy> {
        self.armies.iter().find(|a| a.army == id)
    }
}

/// Итог боя одной стороны — для таблички.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SideReport {
    pub kingdom: Option<usize>,
    pub rebels: bool,
    pub armies: Vec<ArmyId>,
    /// Маршалы: (держава, рыцарь, судьба, король ли).
    pub marshals: Vec<(usize, KnightId, Fate, bool)>,
    pub men_start: u32,
    pub men_end: u32,
    pub killed: u32,
    pub fled: u32,
    pub surrendered: u32,
    /// Опыт отрядам (сумма) и сколько отрядов поднялось на ступень.
    pub xp: u32,
    pub promoted: u32,
    /// Вернул Лекарь.
    pub healed: u32,
}

/// Табличка исхода боя.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BattleReport {
    pub battle: BattleId,
    pub kind: BattleKind,
    pub province: ProvinceId,
    pub winner: Side,
    pub ended_ms: u64,
    pub secs: u64,
    pub sides: [SideReport; 2],
    /// Изменение счастья провинции (`hconst` победа / поражение её владельца; грабёж — `plunder`).
    pub happiness: i64,
    pub conquered: bool,
    pub plundered: bool,
    /// Осаждённые дрались у стен: вылазка или выручка («Снятие осады», Q36).
    #[serde(default)]
    pub sally: bool,
}

/// Армия на пути к бою, пока мир стоит: `at_ms` — когда дойдёт, по времени боя.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Coming {
    pub army: ArmyId,
    pub battle: BattleId,
    pub side: Side,
    pub at_ms: u64,
}

/// Бой Q15 в мире (`SimWorld::combat`).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Combat {
    pub rules: CombatRules,
    pub fights: BTreeMap<BattleId, Fight>,
    pub army_mods: BTreeMap<ArmyId, Vec<ArmyMod>>,
    pub edges: BTreeMap<ArmyId, Edge>,
    /// Армии на подходе подкреплением: (армия, бой, сторона).
    pub joining: Vec<(ArmyId, BattleId, Side)>,
    /// Подмога к бою, ради которого стоит мир: появится на поле в свой час (Q34, `battle_hold`).
    pub coming: Vec<Coming>,
    /// На сколько мс бой ушёл вперёд мира, пока мир стоял («Боевая пауза», Q34).
    pub held: BTreeMap<BattleId, u64>,
    /// Бой, на который смотрит игрок: мир стоит (`SimWorld::battle_held`). Ставит вид, не сохраняется.
    #[serde(skip)]
    pub hold: Option<BattleId>,
    /// Остаток времени до следующего шага боя, пока мир стоит, мс.
    #[serde(skip)]
    pub hold_carry: u64,
    /// Сдвиг времени внутри шага боя (`SimWorld::in_battle_time`); между шагами — 0.
    #[serde(skip)]
    pub shift: u64,
    /// Опыт маршалам ждёт `KnightTables` (`refresh_battle_edges`): (держава, рыцарь, опыт).
    pub pending_xp: Vec<(usize, KnightId, u32)>,
    /// Боевой опыт сторон в бою, который сейчас закрывают, — из него счёт войны (Q38, `x:572220`).
    #[serde(skip)]
    pub spoils: Option<(BattleId, [u32; 2])>,
    /// Последние исходы (новые в конце).
    pub reports: Vec<BattleReport>,
    /// Памятки ИИ по боям: потери сторон, кто проигрывает, кто решил уйти (Q32).
    pub ai: BTreeMap<BattleId, AiBattle>,
    /// От кого армии недавно ушли из боя: (когда, враг) — [`super::ai_battle::FLED_MS`].
    pub fled: BTreeMap<ArmyId, Vec<(u64, ArmyId)>>,
    /// Отступающие армии (состояние 10 в exe): не дерутся, но стоят у боя, пока он не закроется, — (армия,
    /// бой, когда приказано по времени боя). Q36, `ai_battle`.
    pub leaving: Vec<(ArmyId, BattleId, u64)>,
    pub next_report: u64,
    /// Ответ на свиток боя по каждому бою игрока (свиток «Assault» / «I'll Lead»).
    #[serde(default)]
    pub lead: BTreeMap<BattleId, LeadChoice>,
    /// Есть кому отвечать на свиток: боевой вид (Q16) ставит флаг, и бой игрока ждёт ответа
    /// (`SimWorld::lead_pending`). Не сохраняется: headless-сим (тесты, автопрогон) свитка не
    /// показывает и не ждёт; после загрузки вид ставит флаг снова.
    #[serde(skip)]
    pub lead_scroll: bool,
    /// Отладка (Q33): бои, куда маршалы ИИ не приходят подмогой, — сценарий смоука ждёт исхода своего штурма,
    /// а не гадает, чья армия бродит рядом. Ставит только `SimWorld::debug_siege`; в обычной игре пусто.
    #[serde(skip)]
    pub sealed: std::collections::BTreeSet<BattleId>,
}

/// Сколько отчётов хранить.
pub const REPORTS_CAP: usize = 16;

pub fn side_index(s: Side) -> usize {
    match s {
        Side::Attacker => 0,
        Side::Defender => 1,
    }
}

pub fn other(s: Side) -> Side {
    match s {
        Side::Attacker => Side::Defender,
        Side::Defender => Side::Attacker,
    }
}
