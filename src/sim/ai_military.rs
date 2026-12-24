//! Военный ход ИИ (Q21, раз в `military_tick`): маршалы двора выводят армии, армиям раздаются миссии
//! (набор / оборона / вторжение / отзыв / бунтовщики), затем каждый маршал взвешивает действия по
//! `difficulty.in2 [marshal decision weights]` и делает лучшее через приказы Q14.
//!
//! Маршал — по exe (`x:708a90`, Q29): приказ держится, пока выполним; каждый ход из вариантов, которые
//! могут его перебить ([`SimWorld::ai_order_level`]), один выбирается **случайно с весом** (`x:701ea0`), а не
//! самый тяжёлый. Поэтому армия вторжения подолгу стоит лагерем (`camp_weight` 100 против
//! `enter_realm_weight` 10) — отсюда темп войн оригинала (~провинция за 4–5 минут на завоевателя).
//!
//! Веса (шапка `difficulty.in2`): подкрепление боя по оценке исхода (5 точек), грабёж ближайшей зоны
//! (голодным — ферма дороже), лагерь, укрепиться, атака армии по соотношению сил (≤ 50 % — 0, 50…100 % —
//! 0…вес, ≥ 100 % — вес × соотношение), бунтовщики, уклониться от сильного врага (не вторжению), набор
//! (на месте — `recruit_weight_deployed`, иначе за пустое место), за едой, войти в соседнюю провинцию,
//! замок **провинции, где стоит армия** (сила армии / (3 за стены + гарнизон)), пустой замок, последний замок
//! игрока (в `conquer_last_realm` % ходов не трогают). Со стенами — осада, без стен — штурм (`x:5620a0`).

use crate::data::politmap::ProvinceId;

use super::ai::{AiDifficulty, Mission};
use super::ai_battle::pair_hash;
use super::ai_eval::army_power;
use super::army::{
    ARMY_SQUADS, Army, ArmyId, ArmyState, Battle, BattleId, BattleKind, GARRISON_SLOTS, MPX, Order,
    Side, Squad, Target, UnitId,
};
use super::army_map::{REL_LAND, REL_LAND2, REL_SEA, REL_SEA_FAR, REL_SEA2, dist_mpx};
use super::army_world::{RecruitBlock, RecruitInto, SquadRef};
use super::court::Task;
use super::knights::Skill;
use super::knights_skills::UnitClass;
use super::rng::SimRng;
use super::tables::{Profession, SimTables};
use super::world::SimWorld;
use super::zones::ZoneKind;

/// `AI_INVADERS`: армий вторжения на одну вражескую державу (`x:70ffd0`: 4 прохода по врагам).
pub const AI_INVADERS_PER_ENEMY: usize = 4;
/// `AI_CAMP`: лагерь держат столько мс, потом решают заново (`x:705390`).
pub const AI_CAMP_MS: u64 = 60_000;
/// `AI_FIGHT_RADIUS`: на вражескую армию идут с этого расстояния, мировые px (`x:7083c0`: 300).
pub const AI_FIGHT_RADIUS: i64 = 300;
/// `AI_RECRUITS`: отрядов за один приказ «набрать» (`x:7088b0`: до 8 выборов подряд).
pub const AI_RECRUITS_PER_ORDER: usize = 8;
/// `AI_DEFENDERS`: армий на одну угрожаемую провинцию.
pub const AI_DEFENDERS_PER_PROVINCE: usize = 2;
/// Отряд, который армия ИИ берёт в городе (`x:707b10`): нанять или забрать из гарнизона, на какое место.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ArmyPick {
    unit: UnitId,
    /// Место в гарнизоне, если такой отряд там стоит (`x:705aa0` берёт его, а не нанимает).
    garrison: Option<usize>,
    /// Чьё место в армии он займёт (`x:705700`); нет — свободное.
    instead: Option<usize>,
}

/// Действие маршала.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarshalAct {
    Reinforce(BattleId, Side),
    Plunder(ProvinceId, u16),
    Fight(ArmyId),
    Retreat(ProvinceId),
    Assault(ProvinceId),
    Siege(ProvinceId),
    Recruit,
    GoTo(ProvinceId),
    Camp,
    Fortify,
}

/// Случайный вариант с вероятностью по весу; все веса 0 — ничего.
fn pick<T: Copy>(rng: &mut SimRng, opts: &[(u64, T)]) -> Option<T> {
    let w: Vec<u64> = opts.iter().map(|x| x.0).collect();
    (w.iter().sum::<u64>() > 0).then(|| opts[rng.weighted(&w)].1)
}

impl SimWorld {
    pub(crate) fn ai_military_turn(
        &mut self,
        t: &SimTables,
        d: &AiDifficulty,
        k: usize,
        now: u64,
        rng: &mut SimRng,
    ) {
        if self.army_map().is_empty() {
            return;
        }
        self.ai_raise_armies(t, k, now);
        let ids: Vec<ArmyId> = self.armies.of_kingdom(k).map(|a| a.id).collect();
        let kd = &mut self.ai.kingdoms[k];
        kd.missions.retain(|(a, _)| ids.contains(a));
        kd.trips.retain(|(a, _)| ids.contains(a));
        for id in ids {
            // бегущая армия приказов не слушает, пока не добежит (Q32)
            if (self.armies.get(id)).is_none_or(|a| a.in_battle().is_some() || a.is_fleeing()) {
                continue;
            }
            self.ai_assign_mission(t, d, k, id, rng);
            self.ai_continue_trip(t, k, id);
            if let Some(act) = self.ai_marshal_choice(t, d, k, id, now, rng) {
                self.ai_do(t, d, k, id, act, now, rng);
            }
        }
    }

    /// Маршалы при дворе без армии, и король тоже, выводят армию у столицы: в памяти игры у каждой державы с
    /// первых секунд в поле армия короля, через 5 с — и нанятых маршалов (Q38).
    fn ai_raise_armies(&mut self, t: &SimTables, k: usize, now: u64) {
        let Some(kt) = self.ai.kt.0.clone() else {
            return;
        };
        let marshals: Vec<_> = self.kingdoms[k]
            .court
            .knights
            .iter()
            .filter(|(_, kn)| kn.profession == Profession::Marshal && kn.task == Task::Court)
            .map(|(&id, _)| id)
            .filter(|&id| self.armies.led_by(k, id).is_none())
            .collect();
        for m in marshals {
            let home = self.kingdoms[k]
                .capital
                .filter(|&c| self.province(c).and_then(|p| p.owner) == Some(k))
                .or_else(|| self.kingdoms[k].provinces.first().copied());
            let Some(home) = home else { return };
            if let Ok(id) = self.create_army(t, &kt, k, m, home) {
                self.ai.stats.armies += 1;
                self.ai.set_mission(k, id, Mission::Recruit);
                self.ai
                    .note(now, k, format!("армия {id} у {}", self.ai_pkey(home)));
            }
        }
    }

    /// Свои провинции под угрозой: враг в провинции (не в море) или бой у нашего замка.
    pub fn ai_threatened(&self, k: usize) -> Vec<ProvinceId> {
        let mut v: Vec<ProvinceId> = Vec::new();
        for a in self.armies.armies.values() {
            if a.at_sea || a.owner == Some(k) {
                continue;
            }
            let p = a.province;
            if self.province(p).and_then(|x| x.owner) != Some(k) || v.contains(&p) {
                continue;
            }
            let hostile = match a.owner {
                Some(o) => self.at_war(k, o),
                None => a.rebel.is_some_and(|r| r.against == k),
            };
            if hostile {
                v.push(p);
            }
        }
        for b in self.armies.battles.values() {
            if b.defender_kingdom == Some(k) && !v.contains(&b.province) {
                v.push(b.province);
            }
        }
        v.sort_unstable();
        v
    }

    /// Ближайшая своя провинция с замком (по прямой от армии), кроме `except`.
    fn ai_nearest_own(
        &self,
        k: usize,
        pos: [i64; 2],
        except: Option<ProvinceId>,
    ) -> Option<ProvinceId> {
        let map = self.army_map();
        self.kingdoms[k]
            .provinces
            .iter()
            .copied()
            .filter(|&p| Some(p) != except)
            .filter_map(|p| map.camp_of(p).map(|c| (dist_mpx(pos, c), p)))
            .min()
            .map(|(_, p)| p)
    }

    /// Армий всех ИИ во вторжении против игрока.
    pub fn ai_invasions_vs_player(&self) -> usize {
        let Some(p) = self.player else { return 0 };
        self.ai
            .kingdoms
            .iter()
            .flat_map(|a| a.missions.iter())
            .filter(|(_, m)| matches!(m, Mission::Invade { enemy, .. } if *enemy == p))
            .count()
    }

    /// Как провинция `p` граничит с державой `k` (`x:66ee40`): ИЛИ [`ArmyMap::relation`] по всем её провинциям.
    ///
    /// [`ArmyMap::relation`]: super::army_map::ArmyMap::relation
    fn realm_relation(&self, k: usize, p: ProvinceId) -> u8 {
        let map = self.army_map();
        (self.kingdoms[k].provinces.iter()).fold(0, |r, &q| r | map.relation(p, q))
    }

    /// Дотягивается ли держава `k` до `e` (`x:7047e0`): хоть одна пара провинций граничит по суше или морем,
    /// напрямую или через одну.
    fn war_reach(&self, k: usize, e: usize) -> bool {
        (self.kingdoms[e].provinces.iter()).any(|&p| self.realm_relation(k, p) != 0)
    }

    /// Насколько держава `k` хочет провинцию `p` врага `e` (`x:7048c0`), 0…100: есть с врагом общая
    /// сухопутная граница — только приграничные (100), заморские соседние (30); нет — заморские соседние
    /// (10, а если и через одну по суше — 100) и через одну (10); ни того, ни другого — через одну морем, а
    /// за неимением и таких — дальние заморские (100). Меньше 2 — замок не штурмуют и не
    /// осаждают: завоеватель берёт провинции по кромке, а не вглубь.
    pub fn realm_attraction(&self, k: usize, e: usize, p: ProvinceId) -> i64 {
        let whole = self.kingdoms[e]
            .provinces
            .iter()
            .fold(0, |r, &q| r | self.realm_relation(k, q));
        let r = self.realm_relation(k, p);
        let has = |b: u8| r & b != 0;
        if whole & REL_LAND != 0 {
            match () {
                _ if has(REL_LAND) => 100,
                _ if has(REL_SEA) => 30,
                _ => has(REL_LAND2) as i64,
            }
        } else if whole & (REL_SEA | REL_LAND2) != 0 {
            match () {
                _ if has(REL_SEA) => 10 + 90 * has(REL_LAND2) as i64,
                _ if has(REL_LAND2) => 10,
                _ => has(REL_SEA2) as i64,
            }
        } else if whole & REL_SEA2 != 0 {
            100 * has(REL_SEA2) as i64
        } else {
            100 * has(REL_SEA_FAR) as i64
        }
    }

    /// Цель вторжения для армии (`x:706e80`): случайная с весом провинция врага. Армия уже на земле врага —
    /// из соседних (и заморских) провинций той же державы, иначе из всех достижимых по суше и морю (Q32), вес
    /// `ценность × притягательность / (1 + цена дороги)` ([`Self::realm_attraction`]); где уже
    /// дерётся третий — вдвое меньше. Враг — только тот, до кого
    /// дотягиваемся ([`Self::war_reach`]), на каждого — не больше [`AI_INVADERS_PER_ENEMY`] армий; против
    /// игрока — ещё и предел `invade_levels` на всех ИИ.
    pub fn ai_invasion_target(
        &self,
        t: &SimTables,
        d: &AiDifficulty,
        k: usize,
        army: ArmyId,
        rng: &mut SimRng,
    ) -> Option<(usize, ProvinceId)> {
        let a = self.armies.get(army)?;
        let missions = &self.ai.kingdoms.get(k)?.missions;
        let sent = |e: usize| {
            missions
                .iter()
                .filter(|(x, m)| {
                    *x != army && matches!(m, Mission::Invade { enemy, .. } if *enemy == e)
                })
                .count()
        };
        let mut enemies = self.enemies_of(k);
        enemies.retain(|&e| {
            self.war_reach(k, e)
                && sent(e) < AI_INVADERS_PER_ENEMY
                && (Some(e) != self.player
                    || self.ai_invasions_vs_player()
                        < d.invade_cap(self.kingdoms[e].provinces.len()))
        });
        let here = self.province(a.province).and_then(|p| p.owner);
        let here = here.filter(|_| !a.at_sea);
        let mut around = self.ai_adjacent(a.province);
        let seas = self.army_map().seas.get(a.province as usize);
        around.extend(seas.into_iter().flatten().map(|l| l.to));
        if enemies.is_empty() {
            return None;
        }
        let routes = self.ai_army_routes(t, k, army)?;
        let mut opts: Vec<(u64, (usize, ProvinceId))> = Vec::new();
        // сперва — соседние провинции державы, на чьей земле стоим, потом — любые
        for step in [true, false] {
            for &e in &enemies {
                for &p in &self.kingdoms[e].provinces {
                    if step && !(here == Some(e) && (p == a.province || around.contains(&p))) {
                        continue;
                    }
                    let Some(hops) = routes.cost(p) else {
                        continue;
                    };
                    let want = self.realm_attraction(k, e, p);
                    if want < 2 {
                        continue;
                    }
                    let mut v = self.realm_value(t, k, p).total().max(1) * want / (1 + hops as i64);
                    if self.armies.battles.values().any(|b| {
                        b.province == p
                            && b.attacker_kingdom != Some(k)
                            && b.defender_kingdom != Some(k)
                    }) {
                        v /= 2;
                    }
                    opts.push((v.max(1) as u64, (e, p)));
                }
            }
            if !opts.is_empty() {
                break;
            }
        }
        pick(rng, &opts)
    }

    /// Пересмотр миссии армии.
    fn ai_assign_mission(
        &mut self,
        t: &SimTables,
        d: &AiDifficulty,
        k: usize,
        id: ArmyId,
        rng: &mut SimRng,
    ) {
        let Some(a) = self.armies.get(id) else { return };
        let squads = Self::ai_muster(t, &a.squads);
        let cur = self.ai.mission(k, id).unwrap_or(Mission::Recruit);
        let threatened = self.ai_threatened(k);
        let keep = match cur {
            Mission::Invade { enemy, target } => {
                self.at_war(k, enemy)
                    && self.province(target).and_then(|p| p.owner) == Some(enemy)
                    && squads >= d.min_recall_army_squads
            }
            Mission::Defend(p) => threatened.contains(&p),
            Mission::Rebels(p) => self
                .armies
                .in_province(p)
                .any(|b| b.rebel.is_some_and(|r| r.against == k)),
            Mission::Recall => squads < d.min_invade_army_squads,
            Mission::Recruit => false,
        };
        if keep {
            return;
        }
        let was_invading = matches!(cur, Mission::Invade { .. });
        let mut next = if was_invading && squads < d.min_recall_army_squads {
            Mission::Recall
        } else {
            Mission::Recruit
        };
        if squads >= d.min_defend_army_squads {
            let pos = a.pos;
            let map = self.army_map();
            let defend = threatened
                .iter()
                .copied()
                .filter(|&p| {
                    self.ai.kingdoms[k]
                        .missions
                        .iter()
                        .filter(|(x, m)| *x != id && *m == Mission::Defend(p))
                        .count()
                        < AI_DEFENDERS_PER_PROVINCE
                })
                .filter_map(|p| map.camp_of(p).map(|c| (dist_mpx(pos, c), p)))
                .min()
                .map(|(_, p)| p);
            if let Some(p) = defend {
                let rebels = self
                    .armies
                    .in_province(p)
                    .any(|b| b.owner.is_none() && b.rebel.is_some_and(|r| r.against == k));
                next = if rebels {
                    Mission::Rebels(p)
                } else {
                    Mission::Defend(p)
                };
            }
        }
        if matches!(next, Mission::Recruit | Mission::Recall)
            && squads >= d.min_invade_army_squads
            && let Some((enemy, target)) = self.ai_invasion_target(t, d, k, id, rng)
        {
            next = Mission::Invade { enemy, target };
        }
        self.ai.set_mission(k, id, next);
    }

    /// Чем можно перебить нынешний приказ армии (`x:704a30`): 0 — любым вариантом, 1 (поход в провинцию) —
    /// лагерем и дальше, 2 (лагерь) — замком, грабежом, боем, 3 (грабёж, осада) — боем, 4 (атака армии) —
    /// только подкреплением. Лагерь через [`AI_CAMP_MS`] — снова 0. Штурм в exe — 0 (там выбор по хешу
    /// армии и приказа не меняется сам собой), у нас — 3.
    fn ai_order_level(a: &Army, now: u64) -> u8 {
        match a.state {
            ArmyState::Camping { since_ms } | ArmyState::Fortified { since_ms } => {
                if now < since_ms + AI_CAMP_MS { 2 } else { 0 }
            }
            _ if a.is_marching() => match a.target {
                Some(Target::Zone(..) | Target::Siege(_) | Target::Town(_)) => 3,
                Some(Target::Army(_)) => 4,
                Some(Target::Camp(_)) => 2,
                _ => 1,
            },
            _ => 0,
        }
    }

    /// Сила отрядов для весов боя и замка (`x:55a390` с 0): (ступень + 2) × (бойцы + 1) / полный состав, крестьяне —
    /// вполовину; гвардия маршала и машины не в счёт.
    fn ai_strength(t: &SimTables, squads: &[Squad]) -> i64 {
        Self::ai_count(t, squads, |s| {
            let level = t.battle.xp.level(s.xp) as i64;
            (level + 2) * (s.men as i64 + 1) / t.army.def(s.unit).size.max(1) as i64
        })
    }

    /// Сколько в армии отрядов для похода и обороны (`x:55a390` с 1, Q38): где больше половины бойцов, крестьяне —
    /// за полотряда. Армия из одних крестьян в поход не идёт: 9 таких отрядов — это 4.
    pub fn ai_muster(t: &SimTables, squads: &[Squad]) -> usize {
        Self::ai_count(t, squads, |s| (s.men > t.army.def(s.unit).size / 2) as i64) as usize
    }

    fn ai_count(t: &SimTables, squads: &[Squad], one: impl Fn(&Squad) -> i64) -> i64 {
        let militia = t.army.unit("militia");
        let line = (squads.iter()).filter(|s| s.men > 0 && !t.army.def(s.unit).siege);
        line.map(|s| one(s) * if Some(s.unit) == militia { 1 } else { 2 })
            .sum::<i64>()
            / 2
    }

    /// Оборона замка для веса осады / штурма: 3 за уровень замка сверх первого, 3 за каменные стены, сила
    /// гарнизона, стражи и армий в городе (`x:708a90`).
    fn ai_castle_defence(&self, t: &SimTables, p: ProvinceId) -> i64 {
        let owner = self.province(p).and_then(|x| x.owner);
        let g = self
            .armies
            .garrison(p)
            .map_or(0, |g| Self::ai_strength(t, &g.squads));
        let watch = t.army.unit("castle guard").map_or(0, |u| {
            let s = Squad::full(&t.army, u);
            Self::ai_strength(t, &vec![s; self.guard_squads(t, p)])
        });
        let inside: i64 = self
            .armies
            .in_province(p)
            .filter(|a| a.in_town && a.owner == owner)
            .map(|a| Self::ai_strength(t, &a.squads))
            .sum();
        let town = self.province(p).map(|x| &x.town);
        let level = town.map_or(0, |x| x.castle_level().max(1) as i64 - 1);
        let stone =
            town.is_some_and(|x| x.has_id(t, "stone wall") || x.has_id(t, "bulwark")) as i64;
        3 * (level + stone) + g + watch + inside
    }

    /// Варианты маршала с весами — только те, что могут перебить нынешний приказ.
    pub fn ai_marshal_options(
        &self,
        t: &SimTables,
        d: &AiDifficulty,
        k: usize,
        id: ArmyId,
        now: u64,
        rng: &mut SimRng,
    ) -> Vec<(i64, MarshalAct)> {
        let mut opts: Vec<(i64, MarshalAct)> = Vec::new();
        let Some(a) = self.armies.get(id) else {
            return opts;
        };
        if a.in_battle().is_some() {
            return opts;
        }
        // на корабле — только бой, дорога и уход от врага: лагеря, набора, грабежа и осад нет (`x:55a110`)
        let ashore = !a.at_sea;
        let here = a.province;
        let own_here = ashore && self.province(here).and_then(|p| p.owner) == Some(k);
        let power = army_power(t, a).max(1);
        let max_food = t.army.c.max_food.max(1);
        let food_pct = a.food() * 100 / max_food;
        let thr = d.army_low_food_treshold.max(1);
        let low = food_pct < thr;
        let mission = self.ai.mission(k, id).unwrap_or(Mission::Recruit);
        let squads = a.squads.len();
        let level = Self::ai_order_level(a, now);
        let invading = matches!(mission, Mission::Invade { .. });
        let abroad = ashore && self.hostile_province(Some(k), None, here);
        // подкрепление боёв в этой провинции
        let r = d.reinforce_radius * MPX;
        for b in self.armies.battles.values() {
            if b.province != here
                || self.combat.sealed.contains(&b.id)
                || (b.kind == BattleKind::Sea) == ashore
                || dist_mpx(b.pos, a.pos) > r
            {
                continue;
            }
            // в чужую войну маршал не ходит: держава уже в бою или бой на её земле (`x:704fd0`, Q36)
            if !self.involved(b, k) {
                continue;
            }
            // своим, пока на стороне меньше двух армий (`x:573c70`, `x:574ec0`, Q34)
            let Some(side) = self
                .side_to_help(b.id, id)
                .filter(|&s| self.room_to_help(b.id, s))
            else {
                continue;
            };
            // грабёж, которому никто не мешает: грабителям помощь не нужна (`x:704fd0`)
            let raid = b.kind == BattleKind::Plunder && b.ends_ms.is_some();
            if raid && side == Side::Attacker {
                continue;
            }
            // от кого недавно ушли, против тех не помогаем (`x:704fd0`, Q32)
            let foes = match side {
                Side::Attacker => &b.defenders,
                Side::Defender => &b.attackers,
            };
            if foes.iter().any(|&x| self.fled_from(id, x)) {
                continue;
            }
            let sum = |ids: &[ArmyId]| -> i64 {
                ids.iter()
                    .filter_map(|x| self.armies.get(*x))
                    .map(|x| army_power(t, x))
                    .sum()
            };
            let mut att = sum(&b.attackers);
            let mut def = sum(&b.defenders);
            if b.garrison {
                def += self.castle_power(t, b.province)
                    - self
                        .armies
                        .in_province(b.province)
                        .filter(|x| b.defenders.contains(&x.id))
                        .map(|x| army_power(t, x))
                        .sum::<i64>();
            }
            if side == Side::Defender {
                std::mem::swap(&mut att, &mut def);
            }
            let est = (att - def) * 100 / (att + def).max(1);
            let mut w = if raid {
                if low {
                    d.join_plunder_weight_hungry
                } else {
                    d.join_plunder_weight
                }
            } else {
                d.reinforce_weight(est)
            };
            if matches!(b.kind, BattleKind::TownAssault | BattleKind::Siege) && w > 0 {
                w += d.reinforce_bonus_castle;
            }
            opts.push((w, MarshalAct::Reinforce(b.id, side)));
        }

        // грабёж одной целой зоны врага здесь (в exe — ближайшей, `x:705520`; у нас зоны без своих точек:
        // голодным — ферма, иначе первая)
        if level <= 2
            && abroad
            && (invading || low)
            && let Some(p) = self.province(here)
        {
            let near = p
                .zones
                .iter()
                .enumerate()
                .filter(|(zi, z)| {
                    !z.is_ruined()
                        && !self
                            .armies
                            .battles
                            .values()
                            .any(|b| b.province == here && b.zone == Some(*zi as u16))
                })
                .map(|(zi, z)| (!(low && z.kind == ZoneKind::Farm), zi, z.kind))
                .min_by_key(|&(other, zi, _)| (other, zi));
            if let Some((_, zi, kind)) = near {
                let w = if low && kind == ZoneKind::Farm {
                    d.plunder_weight_hungry
                } else {
                    d.plunder_weight
                };
                opts.push((w, MarshalAct::Plunder(here, zi as u16)));
            }
        }

        // враги рядом (`x:7083c0`: 300 px; армия обороны — по всей своей провинции)
        let guards =
            ashore && matches!(mission, Mission::Defend(p) | Mission::Rebels(p) if p == here);
        let mut strongest = 0;
        for b in self.armies.armies.values() {
            if level > 3 || b.id == id || b.at_sea == ashore || b.in_battle().is_some() || b.in_town
            {
                continue;
            }
            // бегущего игрока не догнать, от кого недавно ушли — не ищем боя (`x:705140`, Q32)
            if b.is_fleeing() && b.owner == self.player || self.fled_from(id, b.id) {
                continue;
            }
            let close = dist_mpx(b.pos, a.pos) <= AI_FIGHT_RADIUS * MPX;
            if !(close || guards && b.province == here) || !self.hostile(a, b) {
                continue;
            }
            let bp = army_power(t, b).max(1);
            strongest = strongest.max(bp);
            let ratio = power * 100 / bp;
            // армия набора лезет в бой только при полуторном перевесе
            if matches!(mission, Mission::Recruit | Mission::Recall) && ratio < 150 {
                continue;
            }
            let base = if b.owner.is_none() {
                d.fight_rebel_weight
            } else {
                d.fight_enemy_weight
            };
            opts.push((
                AiDifficulty::fight_weight(base, ratio),
                MarshalAct::Fight(b.id),
            ));
        }
        // уклониться от сильного (не вторжению)
        if strongest > 0
            && power * 100 / strongest <= 50
            && !invading
            && let Some(home) = self.ai_nearest_own(k, a.pos, Some(here))
        {
            opts.push((d.avoid_enemy_weight, MarshalAct::Retreat(home)));
        }

        // замок провинции, где стоим; со стенами — осада, без — штурм
        if level <= 2 && abroad && invading {
            let def = self.ai_castle_defence(t, here);
            let mut w = if def == 0 {
                d.empty_castle_weight
            } else {
                Self::ai_strength(t, &a.squads) * d.attack_castle_weight / def
            };
            let owner = self.province(here).and_then(|x| x.owner);
            if def > 0 && owner.is_some_and(|e| self.realm_attraction(k, e, here) < 2) {
                w = 0;
            }
            if owner.is_some()
                && owner == self.player
                && self.kingdoms[owner.unwrap()].provinces.len() == 1
                && rng.chance_pct(d.conquer_last_realm)
            {
                w = 0;
            }
            opts.push((
                w,
                if self.has_walls(t, here) {
                    MarshalAct::Siege(here)
                } else {
                    MarshalAct::Assault(here)
                },
            ));
        }

        // лагерь и укрепиться: не голодной армии хотя бы из одного отряда сверх гвардии; на ходу — только на земле врага
        // и через раз
        if level <= 1
            && ashore
            && !low
            && !a.in_town
            && squads > 0
            && (!a.is_marching() || (invading && abroad && rng.chance_pct(50)))
        {
            opts.push((d.camp_weight, MarshalAct::Camp));
            if a.bonus.can_fortify {
                opts.push((d.fortify_weight, MarshalAct::Fortify));
            }
        }
        if level > 0 {
            return opts;
        }

        // набор — и в мире, и на войне (`x:708a90`): условия «воюем» там нет (Q38)
        let can_here =
            own_here && !a.is_marching() && !self.ai_army_opts(t, d, k, id, here).is_empty();
        // армия с миссией «набор» набирает и полная — меняет крестьян на солдат; прочие — пока есть место или отряд
        // меньше половины (`x:566490`)
        let drill = matches!(mission, Mission::Recruit | Mission::Recall);
        let weak = (a.squads.iter()).any(|s| s.men * 2 < t.army.def(s.unit).size);
        if drill || squads < ARMY_SQUADS || weak {
            let w = if drill {
                d.recruit_weight
            } else {
                d.recruit_weight_per_slot * ARMY_SQUADS.saturating_sub(squads).max(1) as i64
            };
            if can_here {
                // уже в городе с другой миссией — добирает почти наверняка
                let w = if a.in_town && !drill {
                    d.recruit_weight_deployed
                } else {
                    w
                };
                opts.push((w, MarshalAct::Recruit));
            } else if (own_here || !invading)
                && let Some(p) = self.ai_recruit_site(t, d, k, id)
            {
                opts.push((w, MarshalAct::GoTo(p)));
            }
        }

        // за едой — к своему замку (обоз пополняется со склада)
        if low
            && !own_here
            && let Some(home) = self.ai_nearest_own(k, a.pos, None)
        {
            let w = d.buy_food_weight * (thr - food_pct).max(0) / thr;
            opts.push((w.max(1), MarshalAct::GoTo(home)));
        }

        // миссия: оборона, бунтовщики, домой
        match mission {
            Mission::Defend(p) | Mission::Rebels(p) if p != here || !ashore => {
                opts.push((d.primary_target_weight, MarshalAct::GoTo(p)));
            }
            Mission::Recruit | Mission::Recall if !own_here => {
                if let Some(home) = self.ai_nearest_own(k, a.pos, None) {
                    let w = if abroad {
                        d.enter_realm_weight_no_rec
                    } else {
                        d.enter_realm_weight_recruit
                    };
                    opts.push((w, MarshalAct::GoTo(home)));
                }
            }
            Mission::Invade { target, .. } if target != here || !ashore => {
                opts.push((d.enter_realm_weight, MarshalAct::GoTo(target)));
            }
            _ => {}
        }
        opts
    }

    /// Держава участвует в бою: её сторона, её армия в строю или бой на её земле (`x:574a00`, биты 1, 2, 4).
    fn involved(&self, b: &Battle, k: usize) -> bool {
        b.attacker_kingdom == Some(k)
            || b.defender_kingdom == Some(k)
            || self.province(b.province).and_then(|p| p.owner) == Some(k)
            || (b.attackers.iter().chain(&b.defenders))
                .any(|x| self.armies.get(*x).is_some_and(|x| x.owner == Some(k)))
    }

    /// Код нынешнего приказа (`+0xcc`, ставит `x:5699c0`, разбирает `x:56af00`): 1 — поход, 2 — на армию,
    /// 0x1c — в город, 0x21 — грабёж, 0x2e — осада, 0x2f — на подмогу, 0x33 — штурм, 0x34 — на выручку
    /// осаждённым, 0x36 — посадка; стоит или в лагере — 0.
    pub(crate) fn order_code(&self, a: &Army) -> u32 {
        if !a.is_marching() {
            return 0;
        }
        // идущий на подмогу — приказ 0x2f, а не обычный поход; к осаждённым — 0x34 (`x:708a90`, Q36)
        if let Some(j) = self.combat.joining.iter().find(|x| x.0 == a.id) {
            let siege = (self.armies.battles.get(&j.1)).is_some_and(|b| b.kind == BattleKind::Siege);
            return if siege && j.2 == Side::Defender {
                0x34
            } else {
                0x2f
            };
        }
        match a.target {
            Some(Target::Province(p)) if self.province(p).and_then(|x| x.owner) == a.owner => 0x1c,
            Some(Target::Army(_)) => 2,
            Some(Target::Zone(..)) => 0x21,
            Some(Target::Siege(_)) => 0x2e,
            Some(Target::Town(_)) => 0x33,
            Some(Target::Quay(_)) => 0x36,
            _ => 1,
        }
    }

    /// Выбор маршала: вариант с вероятностью по весу (`x:701ea0`), бросок — хеш армии и кода её приказа
    /// (`x:412a00`): пока приказ и веса те же, ответ не меняется. Нечего — приказ остаётся.
    pub fn ai_marshal_choice(
        &self,
        t: &SimTables,
        d: &AiDifficulty,
        k: usize,
        id: ArmyId,
        now: u64,
        rng: &mut SimRng,
    ) -> Option<MarshalAct> {
        let opts: Vec<(u64, MarshalAct)> = self
            .ai_marshal_options(t, d, k, id, now, rng)
            .into_iter()
            .map(|(w, x)| (w.max(0) as u64, x))
            .collect();
        let total: u64 = opts.iter().map(|x| x.0).sum();
        let mut roll = pair_hash(id, self.order_code(self.armies.get(id)?)) as u64 % total.max(1);
        opts.into_iter()
            .find(|&(w, _)| {
                let hit = roll < w;
                roll = roll.saturating_sub(w);
                hit
            })
            .map(|x| x.1)
    }

    /// Что армия может взять в городе `p` (`x:707b10`): отряды гарнизона (не стражу) и наём по карману — казна с
    /// доходом за 6 тактов (`x:7037e0`). Машины — если отрядов больше `min_squads_for_siege_equipment`. Крестьяне —
    /// лишь когда больше некого. Вес — бойцы × больший CTK × (звёзды маршала по роду войск + 1), × 3/2 — такого ещё нет.
    fn ai_army_opts(
        &self,
        t: &SimTables,
        d: &AiDifficulty,
        k: usize,
        id: ArmyId,
        p: ProvinceId,
    ) -> Vec<(u64, ArmyPick)> {
        let (Some(a), Some(g)) = (self.armies.get(id), self.armies.garrison(p)) else {
            return Vec::new();
        };
        let at = &t.army;
        let kd = &self.kingdoms[k];
        let purse = kd.treasury.gold + 6 * (kd.balance.total + kd.balance.ai_bonus);
        let engines = a.squads.len() > d.min_squads_for_siege_equipment;
        let mut opts: Vec<ArmyPick> = Vec::new();
        for (i, s) in g.squads.iter().enumerate() {
            if let Some(instead) = Self::ai_squad_slot(t, &a.squads, ARMY_SQUADS, s.unit)
                && opts.iter().all(|o| o.unit != s.unit)
            {
                opts.push(ArmyPick {
                    unit: s.unit,
                    garrison: Some(i),
                    instead,
                });
            }
        }
        for o in self.recruit_options(t, k, p, RecruitInto::Army(id)) {
            let siege = at.def(o.unit).siege;
            let free = (o.blocks.iter()).all(|b| {
                matches!(b, RecruitBlock::NoGold) || !siege && matches!(b, RecruitBlock::Full)
            });
            if !free || o.gold > purse || siege && !engines || opts.iter().any(|x| x.unit == o.unit)
            {
                continue;
            }
            let instead = if siege {
                Some(None)
            } else {
                Self::ai_squad_slot(t, &a.squads, ARMY_SQUADS, o.unit)
            };
            if let Some(instead) = instead {
                opts.push(ArmyPick {
                    unit: o.unit,
                    garrison: None,
                    instead,
                });
            }
        }
        let militia = at.unit("militia");
        if (opts.iter()).any(|o| Some(o.unit) != militia && !at.def(o.unit).siege) {
            opts.retain(|o| Some(o.unit) != militia);
        }
        let knight = a.marshal.and_then(|m| kd.court.get(m));
        let base = militia.map_or(1, |m| at.def(m).size as i64 * at.def(m).ctk_melee);
        (opts.into_iter())
            .map(|o| {
                let u = at.def(o.unit);
                let mut w = u.size as i64 * u.ctk_melee.max(u.ctk_ranged);
                if w == 0 && u.siege {
                    w = base;
                }
                let skill = (t.battle.units[o.unit as usize].class).map(|c| match c {
                    UnitClass::Sword => Skill::Swordsman,
                    UnitClass::Archer => Skill::Archer,
                    UnitClass::Spear => Skill::Spearman,
                    UnitClass::Cavalry => Skill::Cavalry,
                });
                if let (Some(kn), Some(s)) = (knight, skill) {
                    w *= kn.skill_level(s) as i64 + 1;
                }
                let have = (a.squads.iter().chain(&a.engines)).any(|s| s.unit == o.unit);
                (if have { w } else { w * 3 / 2 }.max(0) as u64, o)
            })
            .collect()
    }

    /// Взять отряд (`x:705aa0`): из гарнизона или нанять; вытесненный из армии — в гарнизон, если там есть место,
    /// иначе расходится (`x:705a00`). Не по карману — ничего.
    fn ai_take(&mut self, t: &SimTables, k: usize, id: ArmyId, p: ProvinceId, o: ArmyPick) -> bool {
        let gold = (self.recruit_options(t, k, p, RecruitInto::Army(id)).iter())
            .find(|x| x.unit == o.unit)
            .map_or(i64::MAX, |x| x.gold);
        if o.garrison.is_none() && gold > self.kingdoms[k].treasury.gold {
            return false;
        }
        let gi = p as usize - 1;
        let taken = (o.garrison).map(|i| self.armies.garrisons[gi].squads.remove(i));
        let Some(a) = self.armies.armies.get_mut(&id) else {
            return false;
        };
        let old = o.instead.map(|i| a.squads.remove(i));
        let moved = taken.is_some();
        a.squads.extend(taken);
        let g = &mut self.armies.garrisons[gi].squads;
        if g.len() < GARRISON_SLOTS {
            g.extend(old);
        }
        moved || self.recruit(t, k, p, o.unit, RecruitInto::Army(id)).is_ok()
    }

    /// Ближайшая (до 4 по прямой) своя провинция, где армия могла бы набрать отряд.
    fn ai_recruit_site(
        &self,
        t: &SimTables,
        d: &AiDifficulty,
        k: usize,
        id: ArmyId,
    ) -> Option<ProvinceId> {
        let a = self.armies.get(id)?;
        let map = self.army_map();
        let mut provs: Vec<(i64, ProvinceId)> = self.kingdoms[k]
            .provinces
            .iter()
            .filter_map(|&p| map.camp_of(p).map(|c| (dist_mpx(a.pos, c), p)))
            .collect();
        provs.sort_unstable();
        provs.into_iter().take(4).map(|(_, p)| p).find(|&p| {
            (a.at_sea || p != a.province) && !self.ai_army_opts(t, d, k, id, p).is_empty()
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn ai_do(
        &mut self,
        t: &SimTables,
        d: &AiDifficulty,
        k: usize,
        id: ArmyId,
        act: MarshalAct,
        now: u64,
        rng: &mut SimRng,
    ) {
        let trip = self.ai_trip(k, id);
        // всё, кроме дороги, поездку прерывает
        if !matches!(act, MarshalAct::Retreat(_) | MarshalAct::GoTo(_)) {
            self.ai_set_trip(k, id, None);
        }
        let Some(a) = self.armies.get(id) else { return };
        let target = a.target;
        let marching = a.is_marching();
        let same = |x: Target| marching && target == Some(x);
        let own = |p: ProvinceId| self.province(p).and_then(|x| x.owner) == Some(k);
        let ashore = !a.at_sea;
        let res = match act {
            MarshalAct::Reinforce(b, side) => {
                if marching && self.combat.joining.contains(&(id, b, side)) {
                    return;
                }
                self.ai.stats.reinforcements += 1;
                self.march_to_battle(t, b, id, side)
            }
            MarshalAct::Plunder(p, z) => {
                if same(Target::Zone(p, z)) {
                    return;
                }
                self.ai.stats.plunders += 1;
                self.order_army(t, id, Order::March, Some(Target::Zone(p, z)))
            }
            MarshalAct::Fight(e) => {
                if same(Target::Army(e)) {
                    return;
                }
                self.ai.stats.fights += 1;
                self.order_army(t, id, Order::Attack, Some(Target::Army(e)))
            }
            MarshalAct::Assault(p) => {
                if same(Target::Town(p)) {
                    return;
                }
                self.ai.stats.attacks += 1;
                self.ai.note(now, k, format!("штурм {}", self.ai_pkey(p)));
                self.order_army(t, id, Order::Attack, Some(Target::Town(p)))
            }
            MarshalAct::Siege(p) => {
                if same(Target::Siege(p)) {
                    return;
                }
                self.ai.stats.sieges += 1;
                self.ai.note(now, k, format!("осада {}", self.ai_pkey(p)));
                self.order_army(t, id, Order::Siege, Some(Target::Siege(p)))
            }
            MarshalAct::Retreat(p) | MarshalAct::GoTo(p) => {
                if same(Target::Province(p))
                    || marching && trip == Some(p)
                    || (!marching && ashore && a.province == p && (a.in_town || !own(p)))
                {
                    return;
                }
                let a = self.armies.get(id).unwrap();
                if a.food() * 100 / t.army.c.max_food.max(1) < d.army_low_food_treshold {
                    self.ai.stats.food_trips += 1;
                }
                self.ai_go(t, k, id, p)
            }
            MarshalAct::Recruit => {
                let here = a.province;
                // `a_recruit.s`: сперва войти в город
                if !a.in_town {
                    if !same(Target::Province(here)) {
                        let _ = self.order_army(t, id, Order::March, Some(Target::Province(here)));
                    }
                    return;
                }
                // `x:7088b0`: сперва пополнить отряды, где меньше 3/4 состава, потом — до 8 отрядов
                for i in 0..a.squads.len() {
                    let s = &self.armies.get(id).unwrap().squads[i];
                    if s.men < t.army.def(s.unit).size * 3 / 4 {
                        let _ = self.refill(t, k, here, SquadRef::Army(id, i));
                    }
                }
                for _ in 0..AI_RECRUITS_PER_ORDER {
                    let opts = self.ai_army_opts(t, d, k, id, here);
                    let Some(o) = pick(rng, &opts) else { break };
                    if !self.ai_take(t, k, id, here, o) {
                        break;
                    }
                    self.ai.stats.recruits += 1;
                }
                Ok(())
            }
            MarshalAct::Camp => self.camp_army(id, false),
            MarshalAct::Fortify => self.camp_army(id, true),
        };
        let _ = res;
    }
}
