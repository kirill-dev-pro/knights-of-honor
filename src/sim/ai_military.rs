//! Военный ход ИИ (Q21, раз в `military_tick`): маршалы двора выводят армии, армиям раздаются миссии
//! (набор / оборона / вторжение / отзыв / бунтовщики), затем каждый маршал взвешивает действия по
//! `difficulty.in2 [marshal decision weights]` и делает лучшее через приказы Q14.
//!
//! Веса (шапка `difficulty.in2`): подкрепление боя по оценке исхода (5 точек), грабёж (голодным — ферма
//! дороже), присоединиться к грабежу, лагерь, укрепиться, атака армии по соотношению сил (≤ 50 % — 0,
//! 50…100 % — 0…вес, ≥ 100 % — вес × соотношение), бунтовщики, уклониться от сильного врага (не
//! вторжению), набор (на месте — `recruit_weight_deployed`, иначе за пустое место), за едой (от 0 у порога
//! `army_low_food_treshold` до `buy_food_weight` у пустого обоза), войти в соседнюю провинцию,
//! главная цель миссии, осада/штурм замка (× сила армии / сила замка, глубже во вражескую землю — меньше),
//! пустой замок, последний замок игрока × `conquer_last_realm` %.

use crate::data::politmap::ProvinceId;

use super::ai::{AiDifficulty, Mission};
use super::ai_eval::army_power;
use super::army::{ARMY_SQUADS, ArmyId, ArmyState, BattleId, BattleKind, MPX, Order, Side, Target};
use super::army_map::dist_mpx;
use super::army_world::RecruitInto;
use super::court::Task;
use super::rng::SimRng;
use super::tables::{Profession, SimTables};
use super::world::SimWorld;
use super::zones::ZoneKind;

/// `AI_ASSAULT`: штурм, если армия сильнее замка на столько %; иначе — осада (с `AI_SIEGE` %).
pub const AI_ASSAULT_RATIO: i64 = 120;
pub const AI_SIEGE_RATIO: i64 = 50;
/// `AI_RECRUITS`: отрядов за ход на армию.
pub const AI_RECRUITS_PER_TURN: usize = 2;
/// `AI_DEFENDERS`: армий на одну угрожаемую провинцию.
pub const AI_DEFENDERS_PER_PROVINCE: usize = 2;
/// `AI_PEACE_ARMY`: в мирное время армия набирается до `min_invade_army_squads` и держит в казне
/// резерв + столько.
pub const AI_PEACE_ARMY_RESERVE: i64 = 1500;
/// `AI_SIEGE_FOOD`: осаду начинают с обозом не меньше этого %.
pub const AI_SIEGE_FOOD_PCT: i64 = 50;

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
        self.ai.kingdoms[k]
            .missions
            .retain(|(a, _)| ids.contains(a));
        for id in ids {
            if self.armies.get(id).is_none_or(|a| a.in_battle().is_some()) {
                continue;
            }
            self.ai_assign_mission(t, d, k, id);
            if let Some(act) = self.ai_marshal_choice(t, d, k, id) {
                self.ai_do(t, d, k, id, act, now, rng);
            }
        }
    }

    /// Маршалы при дворе без армии (кроме короля, `AI_KING_HOME`) выводят армию у столицы.
    fn ai_raise_armies(&mut self, t: &SimTables, k: usize, now: u64) {
        let Some(kt) = self.ai.kt.0.clone() else {
            return;
        };
        let marshals: Vec<_> = self.kingdoms[k]
            .court
            .knights
            .iter()
            .filter(|(_, kn)| {
                kn.profession == Profession::Marshal && kn.task == Task::Court && !kn.royal
            })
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

    /// Число переходов по суше от `from` до `to` (проходимость — для державы `k`).
    fn ai_hops(&self, k: usize, from: ProvinceId, to: ProvinceId) -> Option<usize> {
        let map = self.army_map();
        let pass = |p: ProvinceId| self.passable(Some(k), p);
        map.land_path(from, to, &pass).map(|v| v.len())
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

    /// Цель вторжения для армии: вражеская провинция, достижимая по суше, с наибольшей
    /// `ценность / (1 + переходы)`; пустой замок × 2, цель войны × 3, последний замок игрока ×
    /// `conquer_last_realm` %. Против игрока — пока армий вторжения меньше предела `invade_levels`.
    pub fn ai_invasion_target(
        &self,
        t: &SimTables,
        d: &AiDifficulty,
        k: usize,
        army: ArmyId,
    ) -> Option<(usize, ProvinceId)> {
        let a = self.armies.get(army)?;
        let enemies = self.enemies_of(k);
        let player_ok = self.player.is_none_or(|p| {
            !enemies.contains(&p)
                || self.ai_invasions_vs_player() < d.invade_cap(self.kingdoms[p].provinces.len())
        });
        let goal = self.ai.kingdoms.get(k).and_then(|x| x.war_goal);
        let mut best: Option<(i64, usize, ProvinceId)> = None;
        for &e in &enemies {
            if Some(e) == self.player && !player_ok {
                continue;
            }
            let last = Some(e) == self.player && self.kingdoms[e].provinces.len() == 1;
            for &p in &self.kingdoms[e].provinces {
                let Some(hops) = self.ai_hops(k, a.province, p) else {
                    continue;
                };
                let mut v = self.realm_value(t, k, p).total().max(1) / (1 + hops as i64);
                if self.castle_empty(p) {
                    v *= 2;
                }
                if goal == Some(p) {
                    v *= 3;
                }
                if last {
                    v = v * d.conquer_last_realm / 100;
                }
                if best.is_none_or(|(bv, _, bp)| v > bv || (v == bv && p < bp)) {
                    best = Some((v, e, p));
                }
            }
        }
        best.map(|(_, e, p)| (e, p))
    }

    /// Пересмотр миссии армии.
    fn ai_assign_mission(&mut self, t: &SimTables, d: &AiDifficulty, k: usize, id: ArmyId) {
        let Some(a) = self.armies.get(id) else { return };
        let squads = a.squads.len();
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
            && let Some((enemy, target)) = self.ai_invasion_target(t, d, k, id)
        {
            next = Mission::Invade { enemy, target };
        }
        self.ai.set_mission(k, id, next);
    }

    /// Варианты маршала с весами; лучший (при равенстве — первый).
    pub fn ai_marshal_options(
        &self,
        t: &SimTables,
        d: &AiDifficulty,
        k: usize,
        id: ArmyId,
    ) -> Vec<(i64, MarshalAct)> {
        let mut opts: Vec<(i64, MarshalAct)> = Vec::new();
        let Some(a) = self.armies.get(id) else {
            return opts;
        };
        if a.at_sea || a.in_battle().is_some() {
            return opts;
        }
        let here = a.province;
        let own_here = self.province(here).and_then(|p| p.owner) == Some(k);
        let power = army_power(t, a).max(1);
        let max_food = t.army.c.max_food.max(1);
        let food_pct = a.food() * 100 / max_food;
        let thr = d.army_low_food_treshold.max(1);
        let low = food_pct < thr;
        let mission = self.ai.mission(k, id).unwrap_or(Mission::Recruit);
        let squads = a.squads.len();
        let friend = |o: Option<usize>| o.is_some_and(|o| o == k || self.allied(k, o));

        // подкрепление боёв в этой провинции
        let r = d.reinforce_radius * MPX;
        for b in self.armies.battles.values() {
            if b.province != here || dist_mpx(b.pos, a.pos) > r {
                continue;
            }
            let side = if friend(b.attacker_kingdom) {
                Side::Attacker
            } else if friend(b.defender_kingdom) {
                Side::Defender
            } else {
                continue;
            };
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
            let mut w = if b.kind == BattleKind::Plunder && side == Side::Attacker {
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

        // грабёж зон врага здесь
        if self.hostile_province(Some(k), None, here)
            && let Some(p) = self.province(here)
        {
            for (zi, z) in p.zones.iter().enumerate() {
                let busy = self
                    .armies
                    .battles
                    .values()
                    .any(|b| b.province == here && b.zone == Some(zi as u16));
                if busy || z.is_ruined() {
                    continue;
                }
                let w = if low && z.kind == ZoneKind::Farm {
                    d.plunder_weight_hungry
                } else {
                    d.plunder_weight
                };
                opts.push((w, MarshalAct::Plunder(here, zi as u16)));
            }
        }

        // враги здесь и по соседству
        let near: Vec<ProvinceId> = std::iter::once(here)
            .chain(self.ai_adjacent(here))
            .collect();
        let mut strongest_here = 0;
        for b in self.armies.armies.values() {
            if b.id == id || b.at_sea || b.in_battle().is_some() || !near.contains(&b.province) {
                continue;
            }
            if b.in_town || !self.hostile(a, b) {
                continue;
            }
            let bp = army_power(t, b).max(1);
            if b.province == here {
                strongest_here = strongest_here.max(bp);
            }
            let ratio = power * 100 / bp;
            let base = if b.owner.is_none() {
                d.fight_rebel_weight
            } else {
                d.fight_enemy_weight
            };
            let mut w = AiDifficulty::fight_weight(base, ratio);
            if b.province != here {
                w /= 2;
            }
            opts.push((w, MarshalAct::Fight(b.id)));
        }
        // уклониться от сильного (не вторжению)
        if strongest_here > 0
            && power * 100 / strongest_here <= 50
            && !matches!(mission, Mission::Invade { .. })
            && let Some(home) = self.ai_nearest_own(k, a.pos, Some(here))
        {
            opts.push((d.avoid_enemy_weight, MarshalAct::Retreat(home)));
        }

        // замки: здесь и цель вторжения
        let mut castles: Vec<ProvinceId> = Vec::new();
        if self.hostile_province(Some(k), None, here) {
            castles.push(here);
        }
        if let Mission::Invade { target, .. } = mission
            && !castles.contains(&target)
        {
            castles.push(target);
        }
        for p in castles {
            if !self.hostile_province(Some(k), None, p) {
                continue;
            }
            let empty = self.castle_empty(p);
            let cs = self.castle_power(t, p).max(1);
            let ratio = power * 100 / cs;
            if !empty && ratio < AI_SIEGE_RATIO {
                continue;
            }
            let mut w = if empty {
                d.empty_castle_weight
            } else {
                d.attack_castle_weight * ratio.min(300) / 100
            };
            if p != here {
                let depth = self.ai_hops(k, here, p).unwrap_or(9) as i64;
                w /= 1 + depth;
            }
            let owner = self.province(p).and_then(|x| x.owner);
            if owner.is_some()
                && owner == self.player
                && self.kingdoms[owner.unwrap()].provinces.len() == 1
            {
                w = w * d.conquer_last_realm / 100;
            }
            if matches!(mission, Mission::Invade { target, .. } if target == p) {
                w = w.max(d.primary_target_weight);
            }
            let assault = empty || ratio >= AI_ASSAULT_RATIO || !self.has_walls(t, p);
            if assault {
                opts.push((w, MarshalAct::Assault(p)));
            } else if food_pct >= AI_SIEGE_FOOD_PCT {
                opts.push((w, MarshalAct::Siege(p)));
            }
        }

        // набор
        let can_here =
            own_here && !a.is_marching() && self.ai_recruit_picks(t, d, k, id, here, 1).len() == 1;
        let peace = self.enemies_of(k).is_empty();
        let want = if peace {
            squads < d.min_invade_army_squads
        } else {
            squads < ARMY_SQUADS
        };
        if want {
            if can_here {
                opts.push((d.recruit_weight_deployed, MarshalAct::Recruit));
            } else if let Some(p) = self.ai_recruit_site(t, d, k, id) {
                let w = if matches!(mission, Mission::Recruit | Mission::Recall) {
                    d.recruit_weight
                } else {
                    d.recruit_weight_per_slot * (ARMY_SQUADS - squads) as i64
                };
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
            Mission::Defend(p) | Mission::Rebels(p) if p != here => {
                opts.push((d.primary_target_weight, MarshalAct::GoTo(p)));
            }
            Mission::Defend(_) | Mission::Rebels(_) => {
                if a.bonus.can_fortify {
                    opts.push((d.fortify_weight, MarshalAct::Fortify));
                } else {
                    opts.push((d.camp_weight, MarshalAct::Camp));
                }
            }
            Mission::Recruit | Mission::Recall if !own_here => {
                if let Some(home) = self.ai_nearest_own(k, a.pos, None) {
                    let w = if self.hostile_province(Some(k), None, here) {
                        d.enter_realm_weight_no_rec
                    } else {
                        d.enter_realm_weight_recruit
                    };
                    opts.push((w, MarshalAct::GoTo(home)));
                }
            }
            Mission::Invade { target, .. } => {
                // к цели, если до замка не дотянуться (сила мала) — хотя бы войти в соседнюю провинцию
                if !opts
                    .iter()
                    .any(|(_, x)| matches!(x, MarshalAct::Assault(_) | MarshalAct::Siege(_)))
                {
                    opts.push((d.enter_realm_weight, MarshalAct::GoTo(target)));
                }
            }
            _ => {
                if !a.is_marching() && !matches!(a.state, ArmyState::Camping { .. }) {
                    opts.push((d.camp_weight / 10, MarshalAct::Camp));
                }
            }
        }
        opts
    }

    pub fn ai_marshal_choice(
        &self,
        t: &SimTables,
        d: &AiDifficulty,
        k: usize,
        id: ArmyId,
    ) -> Option<MarshalAct> {
        let opts = self.ai_marshal_options(t, d, k, id);
        let mut best: Option<(i64, MarshalAct)> = None;
        for (w, act) in opts {
            if w > 0 && best.is_none_or(|(bw, _)| w > bw) {
                best = Some((w, act));
            }
        }
        best.map(|(_, a)| a)
    }

    /// До `n` лучших по силе за золото отрядов, которые армия может нанять в `p` сейчас (резерв казны:
    /// в мире — + `AI_PEACE_ARMY_RESERVE`, на войне — половина). Машины — с `min_squads_for_siege_equipment`
    /// отрядов, одна.
    fn ai_recruit_picks(
        &self,
        t: &SimTables,
        d: &AiDifficulty,
        k: usize,
        id: ArmyId,
        p: ProvinceId,
        n: usize,
    ) -> Vec<super::army::UnitId> {
        let Some(a) = self.armies.get(id) else {
            return Vec::new();
        };
        let peace = self.enemies_of(k).is_empty();
        let reserve = if peace {
            self.ai_reserve(k) + AI_PEACE_ARMY_RESERVE
        } else {
            self.ai_reserve(k) / 2
        };
        let gold = self.kingdoms[k].treasury.gold - reserve;
        if gold <= 0 {
            return Vec::new();
        }
        let want_engine =
            a.squads.len() >= d.min_squads_for_siege_equipment && a.engines.is_empty();
        let at = &t.army;
        let mut opts: Vec<(i64, super::army::UnitId, bool, i64)> = self
            .recruit_options(t, k, p, RecruitInto::Army(id))
            .into_iter()
            .filter(|o| o.ok() && o.gold <= gold)
            .filter(|o| !at.def(o.unit).siege || want_engine)
            .map(|o| {
                let def = at.def(o.unit);
                let score =
                    (def.ctk_melee.max(def.ctk_ranged) + def.defence).max(1) * o.men as i64 * 1000
                        / o.gold.max(1);
                (-score, o.unit, def.siege, o.gold)
            })
            .collect();
        opts.sort_unstable();
        let mut out = Vec::new();
        let mut left = gold;
        let mut engine = false;
        for (_, u, siege, g) in opts {
            if out.len() >= n {
                break;
            }
            if siege && engine {
                continue;
            }
            if g <= left {
                left -= g;
                engine |= siege;
                out.push(u);
            }
        }
        out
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
        provs
            .into_iter()
            .take(4)
            .map(|(_, p)| p)
            .find(|&p| p != a.province && !self.ai_recruit_picks(t, d, k, id, p, 1).is_empty())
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
        _rng: &mut SimRng,
    ) {
        let Some(a) = self.armies.get(id) else { return };
        let target = a.target;
        let marching = a.is_marching();
        let same = |x: Target| marching && target == Some(x);
        let own = |p: ProvinceId| self.province(p).and_then(|x| x.owner) == Some(k);
        let res = match act {
            MarshalAct::Reinforce(b, side) => {
                self.ai.stats.reinforcements += 1;
                self.reinforce(b, id, side)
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
                    || (!marching && a.province == p && (a.in_town || !own(p)))
                {
                    return;
                }
                let a = self.armies.get(id).unwrap();
                if a.food() * 100 / t.army.c.max_food.max(1) < d.army_low_food_treshold {
                    self.ai.stats.food_trips += 1;
                }
                self.order_army(t, id, Order::March, Some(Target::Province(p)))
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
                let picks = self.ai_recruit_picks(t, d, k, id, here, AI_RECRUITS_PER_TURN);
                for u in picks {
                    if self.recruit(t, k, here, u, RecruitInto::Army(id)).is_ok() {
                        self.ai.stats.recruits += 1;
                    }
                }
                Ok(())
            }
            MarshalAct::Camp => {
                if a.in_town
                    || matches!(
                    a.state,
                    ArmyState::Camping { .. } | ArmyState::Fortified { .. }
                ) {
                    return;
                }
                self.camp_army(id, false)
            }
            MarshalAct::Fortify => {
                if matches!(a.state, ArmyState::Fortified { .. }) {
                    return;
                }
                self.camp_army(id, true)
            }
        };
        let _ = res;
    }
}
