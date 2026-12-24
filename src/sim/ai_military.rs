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
    ARMY_SQUADS, Army, ArmyId, ArmyState, Battle, BattleId, BattleKind, CampId, GARRISON_SLOTS,
    MPX, Order, Side, Squad, Target, UnitId,
};
use super::army_map::dist_mpx;
use super::army_world::{RecruitBlock, RecruitInto, SquadRef};
use super::knights::Skill;
use super::knights_skills::UnitClass;
use super::rng::SimRng;
use super::tables::SimTables;
use super::world::SimWorld;
use super::zones::ZoneKind;

/// `AI_CAMP`: лагерь держат столько мс, потом решают заново (`x:705390`).
pub const AI_CAMP_MS: u64 = 60_000;
/// `AI_FIGHT_RADIUS`: на вражескую армию идут с этого расстояния, мировые px (`x:7083c0`: 300).
pub const AI_FIGHT_RADIUS: i64 = 300;
/// `AI_RECRUITS`: отрядов за один приказ «набрать» (`x:7088b0`: до 8 выборов подряд).
pub const AI_RECRUITS_PER_ORDER: usize = 8;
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
    Assault(ProvinceId),
    Siege(ProvinceId),
    /// Набрать отряды в городе здесь.
    Recruit,
    /// Перейти в город другой своей провинции и набрать там (приказ 0x39).
    Drill(ProvinceId),
    /// Нанять отряды лагеря наёмников этой провинции (приказ 0x4d).
    Hire(CampId),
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
        self.ai_court_turn(t, k, now, rng);
        self.ai_raise_armies(t, k, now);
        let ids: Vec<ArmyId> = self.armies.of_kingdom(k).map(|a| a.id).collect();
        let kd = &mut self.ai.kingdoms[k];
        kd.missions.retain(|(a, _)| ids.contains(a));
        kd.trips.retain(|(a, _)| ids.contains(a));
        kd.recruiting.retain(|a| ids.contains(a));
        // бегущая армия приказов не слушает, пока не добежит (Q32)
        let free = |w: &Self, id| {
            (w.armies.get(id)).is_some_and(|a| a.in_battle().is_none() && !a.is_fleeing())
        };
        let ids: Vec<ArmyId> = ids.into_iter().filter(|&id| free(self, id)).collect();
        self.ai_assign_missions(t, d, k, &ids);
        for id in ids {
            if !free(self, id) {
                continue;
            }
            // на корабле маршал ИИ не голодает (`x:708a90`)
            let a = self.armies.armies.get_mut(&id).unwrap();
            if a.at_sea && a.food() * 100 < d.army_low_food_treshold * t.army.c.max_food {
                a.food_milli = t.army.c.max_food * 1000;
                a.hungry = false;
            }
            self.ai_continue_trip(t, k, id);
            if self.ai_drill(t, d, k, id, rng) {
                continue;
            }
            if let Some(act) = self.ai_marshal_choice(t, d, k, id, rng) {
                self.ai_do(t, d, k, id, act, now, rng);
            } else if self
                .armies
                .get(id)
                .is_some_and(|a| Self::camp_is_over(a, now))
            {
                let _ = self.stop_army(id);
            }
        }
    }

    /// Маршалы двора и король выводят армии ([`SimWorld::raise_armies`]).
    fn ai_raise_armies(&mut self, t: &SimTables, k: usize, now: u64) {
        let Some(kt) = self.ai.kt.0.clone() else {
            return;
        };
        for id in self.raise_armies(t, &kt, k) {
            self.ai.stats.armies += 1;
            self.ai.set_mission(k, id, Mission::Recruit);
            let home = self.armies.get(id).map_or(0, |a| a.province);
            self.ai
                .note(now, k, format!("армия {id} у {}", self.ai_pkey(home)));
        }
    }

    /// Армия отстояла в лагере [`AI_CAMP_MS`] (`x:705390`): снимается, если не выберет дела сразу.
    fn camp_is_over(a: &Army, now: u64) -> bool {
        matches!(a.state, ArmyState::Camping { since_ms } | ArmyState::Fortified { since_ms }
            if now >= since_ms + AI_CAMP_MS)
    }

    /// Чем можно перебить нынешний приказ армии (`x:704a30`): 0 — любым вариантом, 1 (поход) — лагерем и дальше,
    /// 2 (лагерь, поход за войсками или едой) — замком, грабежом, боем, 3 (грабёж, осада) — боем, 4 (атака армии) —
    /// только подкреплением, 5 (на подмогу) — ничем. Штурм — 0: по дороге к замку маршал каждый ход решает заново.
    pub(super) fn ai_order_level(&self, a: &Army) -> u8 {
        match self.order_code(a) {
            _ if a.camp_since().is_some() => 2,
            1 | 0x36 => 1,
            0x39 | 0x3a | 0x4d => 2,
            0x21 | 0x2e => 3,
            2 => 4,
            0x2f | 0x34 => 5,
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
        let level = self.ai_order_level(a);
        let owner = self.province(here).and_then(|p| p.owner);
        // армия вторжения на земле того врага, на которого послана
        let in_target = ashore
            && matches!(mission, Mission::Invade { enemy, .. } if owner == Some(enemy) && self.at_war(k, enemy));
        let defending = matches!(mission, Mission::Defend(_) | Mission::Rebels(_));
        let at_target =
            ashore && matches!(mission, Mission::Defend(p) | Mission::Rebels(p) if p == here);
        if level == 0 {
            // поход (`x:706e80`): за войсками — в город другой своей провинции, во вторжение, на оборону
            if mission == Mission::Recruit || mission == Mission::Recall {
                if let Some(p) = self.ai_recruit_march(t, k, id, rng) {
                    let w = match self.ai_recruit_value(t, k, id, here) {
                        0 => d.enter_realm_weight_no_rec,
                        v => d.enter_realm_weight_recruit * self.ai_recruit_value(t, k, id, p) / v,
                    };
                    opts.push((w, MarshalAct::Drill(p)));
                }
            } else {
                let to = match mission {
                    Mission::Invade { enemy, .. } => (self.ai_invade_target(t, k, id, enemy))
                        // в море и плыть некуда — домой
                        .or_else(|| self.ai_nearest_own(k, a.pos, None).filter(|_| !ashore)),
                    Mission::Defend(p) | Mission::Rebels(p) => {
                        Some(p).filter(|&p| p != here || !ashore)
                    }
                    _ => None,
                };
                if let Some(p) = to {
                    opts.push((d.enter_realm_weight, MarshalAct::GoTo(p)));
                }
            }
            let town = own_here && (!defending || at_target) && !self.town_fought(here);
            // за едой — в город своей провинции
            if low && town {
                let w = d.buy_food_weight + (1 - d.buy_food_weight) * food_pct / thr;
                opts.push((w, MarshalAct::GoTo(here)));
            }
            // набор здесь (`x:566490`): армия с миссией «набор» набирает и полная — меняет крестьян на солдат; прочие —
            // пока есть место или отряд меньше половины. `recruit_weight_deployed` в exe мёртвый: бит 0x10 поля `+0xe2`,
            // при котором его берут, никто не ставит
            let drill = matches!(mission, Mission::Recruit | Mission::Recall);
            let weak = (a.squads.iter()).any(|s| s.men * 2 < t.army.def(s.unit).size);
            if town && (drill || squads < ARMY_SQUADS || weak) {
                let w = if drill {
                    d.recruit_weight
                } else {
                    d.recruit_weight_per_slot * ARMY_SQUADS.saturating_sub(squads).max(1) as i64
                };
                opts.push((w, MarshalAct::Recruit));
            }
            if ashore
                && (drill || squads < ARMY_SQUADS)
                && let Some(c) = self.ai_merc_camp(t, k, a)
            {
                let free = ARMY_SQUADS.saturating_sub(squads).max(1) as i64;
                let w = if drill {
                    d.recruit_weight
                } else {
                    d.recruit_weight_per_slot * free
                };
                opts.push((w, MarshalAct::Hire(c)));
            }
        }

        // лагерь и укрепиться: не голодной армии хотя бы из одного отряда сверх гвардии — и из города: встаёт под
        // стенами (`x:706320`). Лагерем не встают, пока держится прошлый отдых ([`CampRest`]), — разве что через раз на
        // земле врага; армия обороны лагерем не встаёт вовсе, а укрепляется только на месте
        if level <= 1 && ashore && !low && squads > 0 {
            if !defending && (a.camp_rest.is_none() || in_target && rng.chance_pct(50)) {
                opts.push((d.camp_weight, MarshalAct::Camp));
            }
            if a.bonus.can_fortify && (!defending || at_target) {
                opts.push((d.fortify_weight, MarshalAct::Fortify));
            }
        }

        // замок провинции, где стоим; со стенами — осада, без — штурм
        if level <= 2 && in_target {
            let def = self.ai_castle_defence(t, here);
            let mut w = if def == 0 {
                d.empty_castle_weight
            } else {
                Self::ai_strength(t, &a.squads) * d.attack_castle_weight / def
            };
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

        // грабёж одной целой зоны врага здесь (в exe — ближайшей, `x:705520`; у нас зоны без своих точек:
        // голодным — ферма, иначе первая)
        if level <= 2
            && in_target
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
            if !(close || at_target && b.province == here) || !self.hostile(a, b) {
                continue;
            }
            let bp = army_power(t, b).max(1);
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
        // подкрепление боёв в этой провинции
        let r = d.reinforce_radius * MPX;
        for b in self.armies.battles.values() {
            if b.province != here
                || self.combat.sealed.contains(&b.id)
                || (b.kind == BattleKind::Sea) == ashore
                || level > 4
                || !at_target && dist_mpx(b.pos, a.pos) > r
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

    /// Армия идёт в город за войсками (приказ 0x39).
    fn ai_recruiting(&self, a: &Army) -> bool {
        (a.owner.and_then(|k| self.ai.kingdoms.get(k)))
            .is_some_and(|x| x.recruiting.contains(&a.id))
    }

    /// Код нынешнего приказа (`+0xcc`, ставит `x:5699c0`, разбирает `x:56af00`): 1 — поход, 2 — на армию,
    /// 0x1b — лагерь, 0x30 — укреплённый, 0x39 — в город за войсками, 0x3a — в город за едой, 0x21 — грабёж, 0x2e — осада, 0x2f — на подмогу, 0x33 — штурм, 0x34 — на выручку
    /// осаждённым, 0x36 — посадка; стоит или отстояла в лагере своё — 0.
    pub(crate) fn order_code(&self, a: &Army) -> u32 {
        if let Some(since) = a.camp_since() {
            return match a.state {
                _ if self.armies.time_ms >= since + AI_CAMP_MS => 0,
                ArmyState::Camping { .. } => 0x1b,
                _ => 0x30,
            };
        }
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
            Some(Target::Province(_)) if self.ai_recruiting(a) => 0x39,
            Some(Target::Province(p))
                if p == a.province && self.province(p).and_then(|x| x.owner) == a.owner =>
            {
                0x3a
            }
            Some(Target::Camp(_)) => 0x4d,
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
        rng: &mut SimRng,
    ) -> Option<MarshalAct> {
        let opts: Vec<(u64, MarshalAct)> = self
            .ai_marshal_options(t, d, k, id, rng)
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

    /// Лагерь наёмников для маршала (`x:7060b0`): ближайший в провинции, где хоть один отряд дешевле казны.
    fn ai_merc_camp(&self, t: &SimTables, k: usize, a: &Army) -> Option<CampId> {
        let gold = self.kingdoms[k].treasury.gold;
        (self.armies.camps.iter())
            .filter(|c| c.province == a.province)
            .filter(|c| c.squads.iter().any(|s| self.merc_price(t, s) < gold))
            .min_by_key(|c| (dist_mpx(c.pos, a.pos), c.id))
            .map(|c| c.id)
    }

    /// Отряды лагеря наёмников, что подходят армии и дешевле казны (`x:707b10`); `garrison` — место в лагере.
    fn ai_merc_opts(
        &self,
        t: &SimTables,
        k: usize,
        id: ArmyId,
        camp: CampId,
    ) -> Vec<(u64, ArmyPick)> {
        let (Some(a), Some(c)) = (self.armies.get(id), self.armies.camp(camp)) else {
            return Vec::new();
        };
        let gold = self.kingdoms[k].treasury.gold;
        let mut opts: Vec<ArmyPick> = Vec::new();
        for (i, s) in c.squads.iter().enumerate() {
            if self.merc_price(t, s) < gold
                && let Some(instead) = Self::ai_squad_slot(t, &a.squads, ARMY_SQUADS, s.unit)
                && opts.iter().all(|o| o.unit != s.unit)
            {
                opts.push(ArmyPick {
                    unit: s.unit,
                    garrison: Some(i),
                    instead,
                });
            }
        }
        self.ai_weigh_picks(t, k, a, opts)
    }

    /// Что армия может взять в городе `p` (`x:707b10`): отряды гарнизона (не стражу) и наём — что по средствам прямо
    /// сейчас (`x:586f50`) и по карману — казна с доходом за 6 тактов (`x:7037e0`). Машины — если отрядов больше `min_squads_for_siege_equipment`. Крестьяне —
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
            let free = (o.blocks.iter()).all(|b| !siege && matches!(b, RecruitBlock::Full));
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
        self.ai_weigh_picks(t, k, a, opts)
    }

    fn ai_weigh_picks(
        &self,
        t: &SimTables,
        k: usize,
        a: &Army,
        mut opts: Vec<ArmyPick>,
    ) -> Vec<(u64, ArmyPick)> {
        let at = &t.army;
        let kd = &self.kingdoms[k];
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

    /// Армия пришла за войсками. В город (приказ 0x39, `x:56af00`) — набирает сразу по приходу, а ход её впереди; у
    /// лагеря наёмников (состояние 0x11, `x:708a90`) — нанимает на своём ходу, и он на этом кончен.
    fn ai_drill(
        &mut self,
        t: &SimTables,
        d: &AiDifficulty,
        k: usize,
        id: ArmyId,
        rng: &mut SimRng,
    ) -> bool {
        let Some(a) = self.armies.get(id).filter(|a| self.ai_recruiting(a)) else {
            return false;
        };
        if a.is_marching() || self.ai_trip(k, id).is_some() {
            return false;
        }
        let (there, here, at) = (a.in_town, a.province, a.pos);
        self.ai.kingdoms[k].recruiting.retain(|&x| x != id);
        if there {
            self.ai_fill(t, d, k, id, rng);
            return false;
        }
        let camp = (self.armies.camps.iter())
            .filter(|c| c.province == here && dist_mpx(c.pos, at) <= t.army.c.plunder_radius * MPX)
            .min_by_key(|c| (dist_mpx(c.pos, at), c.id))
            .map(|c| c.id);
        if let Some(c) = camp {
            self.ai_hire_mercs(t, k, id, c, rng);
        }
        camp.is_some()
    }

    /// Наём в лагере наёмников (`x:7088b0`): до [`AI_RECRUITS_PER_ORDER`] отрядов; вытесненный расходится.
    fn ai_hire_mercs(
        &mut self,
        t: &SimTables,
        k: usize,
        id: ArmyId,
        camp: CampId,
        rng: &mut SimRng,
    ) {
        for _ in 0..AI_RECRUITS_PER_ORDER {
            let opts = self.ai_merc_opts(t, k, id, camp);
            let Some(o) = pick(rng, &opts) else { break };
            if let Some(i) = o.instead {
                self.armies.armies.get_mut(&id).unwrap().squads.remove(i);
            }
            if self
                .hire_mercenary(t, id, camp, o.garrison.unwrap())
                .is_err()
            {
                break;
            }
            self.ai.stats.recruits += 1;
        }
    }

    /// Набор на месте (`x:7088b0`): сперва пополнить отряды, где меньше 3/4 состава, потом — до
    /// [`AI_RECRUITS_PER_ORDER`] отрядов.
    fn ai_fill(&mut self, t: &SimTables, d: &AiDifficulty, k: usize, id: ArmyId, rng: &mut SimRng) {
        let Some(a) = self.armies.get(id) else { return };
        let here = a.province;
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
        if !matches!(act, MarshalAct::Drill(_) | MarshalAct::GoTo(_)) {
            self.ai_set_trip(k, id, None);
        }
        let recruiting = &mut self.ai.kingdoms[k].recruiting;
        recruiting.retain(|&x| x != id);
        if matches!(
            act,
            MarshalAct::Drill(_) | MarshalAct::Recruit | MarshalAct::Hire(_)
        ) {
            recruiting.push(id);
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
            MarshalAct::Drill(p) | MarshalAct::GoTo(p) => {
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
                if let Some(Mission::Invade { enemy, .. }) = self.ai.mission(k, id) {
                    let m = Mission::Invade { enemy, target: p };
                    self.ai.set_mission(k, id, m);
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
                self.ai.kingdoms[k].recruiting.retain(|&x| x != id);
                self.ai_fill(t, d, k, id, rng);
                Ok(())
            }
            MarshalAct::Hire(c) => {
                if same(Target::Camp(c)) {
                    return;
                }
                self.order_army(t, id, Order::March, Some(Target::Camp(c)))
            }
            MarshalAct::Camp => self.camp_army(id, false),
            MarshalAct::Fortify => self.camp_army(id, true),
        };
        let _ = res;
    }
}
