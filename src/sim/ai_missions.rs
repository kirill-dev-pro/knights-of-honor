//! Миссии армий ИИ (Q40, `x:7100a0`): раз в военный ход держава проверяет старые миссии, посылает армии в
//! угрожаемые провинции, потом четыре раза обходит врагов и каждому даёт по армии; остальные набирают войска.
//! Миссия вторжения — против **державы**: в какую её провинцию идти, маршал решает заново каждый раз, когда
//! выбирает поход ([`SimWorld::ai_invade_target`], `x:706e80`).

use std::collections::BTreeMap;

use crate::data::politmap::ProvinceId;

use super::ai::{AiDifficulty, Mission};
use super::ai_battle::pair_hash;
use super::army::{Army, ArmyId, BattleKind, RebelTag, Squad, Target};
use super::army_map::{REL_LAND, REL_LAND2, REL_SEA, REL_SEA_FAR, REL_SEA2, Routes, dist_mpx};
use super::army_world::{RecruitBlock, RecruitInto};
use super::rng::SimRng;
use super::tables::SimTables;
use super::world::SimWorld;

/// `AI_INVADERS`: сколько раз за ход держава обходит врагов, посылая каждому по армии (`x:70ffd0`).
pub const AI_INVADE_ROUNDS: usize = 4;
/// На оборону провинции идут армии хотя бы из стольких отрядов (`x:70f7e0`: `4 <`).
const DEFEND_SQUADS: usize = 5;
/// Сколько мест в армии ИИ до предела, чтобы чужие армии в провинции манили её (`x:702700`: 10 − 2 с гвардией).
const FULL_ARMY: usize = 8;

/// Силы у провинции глазами державы (`x:5f7580`): свои и вражеские.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RealmForces {
    pub ours: i64,
    pub theirs: i64,
    /// Враг стоит в самой провинции.
    pub inside: bool,
}

impl SimWorld {
    /// Ближайшая своя провинция с замком (по прямой от армии), кроме `except`.
    pub(super) fn ai_nearest_own(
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

    /// Сила отрядов для миссий (`x:55a1d0`, `x:691440`): бойцы × больший CTK × (ступень + 5) × 20 %.
    fn mission_strength(t: &SimTables, squads: &[Squad]) -> i64 {
        (squads.iter())
            .map(|s| {
                let u = t.army.def(s.unit);
                let level = t.battle.xp.level(s.xp) as i64;
                s.men as i64 * u.ctk_melee.max(u.ctk_ranged) * (level + 5) * 20 / 100
            })
            .sum()
    }

    fn army_strength(t: &SimTables, a: &Army) -> i64 {
        let g = t.army.def(t.army.guard);
        Self::mission_strength(t, &a.squads) + a.guard as i64 * g.ctk_melee.max(g.ctk_ranged)
    }

    /// Провинция, к которой приписана армия (`+0x100`, `x:55df80`): куда идёт, а стоит — где стоит.
    fn bound_for(a: &Army) -> ProvinceId {
        match a.target {
            Some(
                Target::Province(p)
                | Target::Point(p, _)
                | Target::Town(p)
                | Target::Siege(p)
                | Target::Zone(p, _)
                | Target::Quay(p),
            ) if a.is_marching() => p,
            _ if a.is_marching() => a.path.last().map_or(a.province, |h| h.to),
            _ => a.province,
        }
    }

    /// Силы у провинции `p` для державы `k` (`x:5f7580`): гарнизон и приписанные к ней армии. Своя армия, которая
    /// ещё в соседней провинции, — вполовину; вражеские считают только на своей (`k`) земле — чужих армий в чужой
    /// стране держава не видит.
    pub fn realm_forces(&self, t: &SimTables, k: usize, p: ProvinceId) -> RealmForces {
        let mut f = RealmForces::default();
        let owner = self.province(p).and_then(|x| x.owner);
        let garrison =
            (self.armies.garrison(p)).map_or(0, |g| Self::mission_strength(t, &g.squads));
        match owner {
            Some(o) if o == k => f.ours += garrison,
            Some(o) if self.at_war(k, o) => f.theirs += garrison,
            _ => {}
        }
        for a in self.armies.armies.values().filter(|a| !a.at_sea) {
            let here = a.province == p;
            if Self::bound_for(a) != p || !here && !self.ai_adjacent(p).contains(&a.province) {
                continue;
            }
            let power = Self::army_strength(t, a) / if here { 1 } else { 2 };
            if a.owner == Some(k) {
                f.ours += power;
                continue;
            }
            let hostile = match a.owner {
                Some(o) => self.at_war(k, o),
                None => a.rebel.is_some_and(|r| r.against == k),
            };
            if hostile {
                f.inside |= here;
                if self.province(a.province).and_then(|x| x.owner) == Some(k) {
                    f.theirs += power;
                }
            }
        }
        f
    }

    /// Запомнить силы врагов в их провинциях: держава помнит наибольшую (`x:5f7580`), своя — сбрасывается.
    fn ai_scout(&mut self, t: &SimTables, k: usize) {
        let enemies = self.enemies_of(k);
        let mut now: Vec<(ProvinceId, i64)> = Vec::new();
        for &e in &enemies {
            for &p in &self.kingdoms[e].provinces {
                now.push((p, self.realm_forces(t, k, p).theirs));
            }
        }
        let own = self.kingdoms[k].provinces.clone();
        let seen = &mut self.ai.kingdoms[k].seen;
        seen.retain(|x| !own.contains(&x.0));
        for (p, f) in now {
            match seen.iter_mut().find(|x| x.0 == p) {
                Some(x) => x.1 = x.1.max(f),
                None => seen.push((p, f)),
            }
        }
    }

    /// Куда идти армии вторжения (`x:706e80`, миссия 2) — `None`, если некуда. Уже на земле врага — в соседнюю (или
    /// заморскую соседнюю) его провинцию, вес притягательность × ценность. Иначе — в любую достижимую: тот же вес / 100,
    /// плюс пятая часть за каждую нашу соседнюю провинцию, × соотношение сил там (без вражеских войск — втрое, а
    /// без наших — почти ничего), вполовину, если город осаждает кто-то третий. Расстояние не в счёт. Выбирает не
    /// жребий, а хеш армии и провинции (`x:7022e0`): пока армия стоит, цель одна и та же.
    pub fn ai_invade_target(
        &self,
        t: &SimTables,
        k: usize,
        id: ArmyId,
        enemy: usize,
    ) -> Option<ProvinceId> {
        let a = self.armies.get(id)?;
        let owner = |p| self.province(p).and_then(|x| x.owner);
        let there = !a.at_sea && owner(a.province) == Some(enemy);
        let lands = &self.kingdoms.get(enemy)?.provinces;
        if there && lands.len() == 1 {
            return None;
        }
        let want =
            |p| self.realm_attraction(k, enemy, p) * self.realm_value(t, k, p).total().max(1);
        let mut opts: Vec<(i64, ProvinceId)> = Vec::new();
        if there {
            let seas = self.army_map().seas.get(a.province as usize);
            let near = self.ai_adjacent(a.province).into_iter();
            opts = (near.chain(seas.into_iter().flatten().map(|l| l.to)))
                .filter(|&p| owner(p) == Some(enemy))
                .map(|p| (want(p), p))
                .collect();
        }
        if opts.is_empty() {
            let routes = self.ai_army_routes(t, k, id)?;
            for &p in lands {
                if !a.at_sea && p == a.province || routes.cost(p).is_none() {
                    continue;
                }
                let mut w = want(p) / 100;
                let ours = (self.ai_adjacent(p).into_iter())
                    .filter(|&q| owner(q) == Some(k))
                    .count() as i64;
                w += ours * w / 5;
                let f = self.realm_forces(t, k, p);
                let seen = (self.ai.kingdoms.get(k))
                    .and_then(|x| x.seen.iter().find(|x| x.0 == p))
                    .map_or(f.theirs, |x| x.1);
                let ratio = match seen {
                    0 => 300,
                    s => (f.ours * 100 / s).min(300),
                };
                w = (w * ratio / 100).max(w.signum());
                if self.armies.battles.values().any(|b| {
                    b.province == p
                        && b.kind == BattleKind::Siege
                        && b.attacker_kingdom != Some(k)
                        && b.defender_kingdom != Some(k)
                }) {
                    w /= 2;
                }
                opts.push((w, p));
            }
        }
        let total: i64 = opts.iter().map(|x| x.0).sum();
        if total <= 0 {
            return None;
        }
        let mut roll = pair_hash(id, a.province as u32) as i64 % total;
        (opts.iter())
            .find(|&&(w, _)| {
                let hit = roll < w;
                roll -= w;
                hit
            })
            .map(|x| x.1)
    }

    /// Чем провинция хороша для набора (`x:702700`): еда на складе / 25, жители × 3, отряды гарнизона × 4 и отряды,
    /// которые там есть кому нанять: 3 — сейчас, 2 — за шесть тактов дохода; своя нынешняя — ещё 6. Почти полную
    /// армию манят и чужие армии в провинции: 5 за отряд, 7 — если держава не в ладах.
    pub(super) fn ai_recruit_value(
        &self,
        t: &SimTables,
        k: usize,
        id: ArmyId,
        p: ProvinceId,
    ) -> i64 {
        let Some(a) = self.armies.get(id) else {
            return 0;
        };
        let mut v = 0;
        if a.squads.len() >= FULL_ARMY {
            for b in self.armies.in_province(p).filter(|b| b.owner != Some(k)) {
                let bad = b.owner.is_none_or(|o| self.relation(k, o) < 0);
                v += b.squads.len() as i64 * if bad { 7 } else { 5 };
            }
        }
        if self.town_fought(p) {
            return v;
        }
        v += self.ai_muster_base(t, k, p, RecruitInto::Army(id));
        v + if !a.at_sea && a.province == p { 6 } else { 0 }
    }

    /// То же для маршала, которого ещё не наняли (`x:702700` без армии).
    pub(super) fn ai_muster_value(&self, t: &SimTables, k: usize, p: ProvinceId) -> i64 {
        if self.town_fought(p) {
            return 0;
        }
        self.ai_muster_base(t, k, p, RecruitInto::Garrison)
    }

    fn ai_muster_base(&self, t: &SimTables, k: usize, p: ProvinceId, into: RecruitInto) -> i64 {
        let Some(ps) = self.province(p) else { return 0 };
        let mut v = ps.town.food / 25 + ps.town.population() * 3;
        v += (self.armies.garrison(p)).map_or(0, |g| g.squads.len() as i64) * 4;
        let kd = &self.kingdoms[k];
        let purse = kd.treasury.gold + 6 * (kd.balance.total + kd.balance.ai_bonus);
        for o in self.recruit_options(t, k, p, into) {
            if t.army.def(o.unit).siege {
                continue;
            }
            let free = |b: &RecruitBlock| matches!(b, RecruitBlock::Full);
            if o.blocks.iter().all(free) {
                v += 3;
            } else if (o.blocks.iter()).all(|b| free(b) || matches!(b, RecruitBlock::NoGold))
                && o.gold <= purse
            {
                v += 2;
            }
        }
        v
    }

    /// Бьются ли за город провинции (`+0xe4` замка).
    pub(super) fn town_fought(&self, p: ProvinceId) -> bool {
        (self.armies.battles.values()).any(|b| {
            b.province == p && matches!(b.kind, BattleKind::Siege | BattleKind::TownAssault)
        })
    }

    /// Куда идти набирать войска (`x:706e80`, миссия 1). На чужой земле — в ближайшую свою; на своей — жребий по
    /// [`Self::ai_recruit_value`] между нынешней провинцией и своими соседними, поэтому армии набора кочуют по стране
    /// и собирают солдат со всех городов. Выпала нынешняя — никуда.
    pub(super) fn ai_recruit_march(
        &self,
        t: &SimTables,
        k: usize,
        id: ArmyId,
        rng: &mut SimRng,
    ) -> Option<ProvinceId> {
        let a = self.armies.get(id)?;
        let own = |p| self.province(p).and_then(|x| x.owner) == Some(k);
        if a.at_sea || !own(a.province) {
            return self.ai_nearest_own(k, a.pos, None);
        }
        let mut near = self.ai_adjacent(a.province);
        near.retain(|&p| own(p) && !self.town_fought(p));
        if !near.is_empty() {
            let routes = self.ai_army_routes(t, k, id)?;
            near.retain(|&p| routes.cost(p).is_some());
        }
        near.push(a.province);
        let w: Vec<u64> = (near.iter())
            .map(|&p| self.ai_recruit_value(t, k, id, p).max(0) as u64)
            .collect();
        if w.iter().sum::<u64>() == 0 {
            return None;
        }
        Some(near[rng.weighted(&w)]).filter(|&p| p != a.province)
    }

    /// Раздать миссии армиям `ids` (`x:7100a0`).
    pub(super) fn ai_assign_missions(
        &mut self,
        t: &SimTables,
        d: &AiDifficulty,
        k: usize,
        ids: &[ArmyId],
    ) {
        self.ai_scout(t, k);
        for &id in ids {
            if !self.ai_mission_holds(t, d, k, id) {
                self.ai.set_mission(k, id, Mission::Recruit);
            }
        }
        let mut routes: BTreeMap<ArmyId, Routes> = BTreeMap::new();
        self.ai_send_defenders(t, d, k, ids, &mut routes);
        self.ai_send_invaders(t, d, k, ids, &mut routes);
    }

    /// Годится ли ещё миссия армии (`x:7051e0`): вторжение — пока война, до врага дотягиваемся и отрядов не меньше
    /// `min_recall_army_squads` (в море — пока война); оборона — пока враг в провинции или не слабее нас.
    fn ai_mission_holds(&self, t: &SimTables, d: &AiDifficulty, k: usize, id: ArmyId) -> bool {
        let Some(a) = self.armies.get(id) else {
            return false;
        };
        match self.ai.mission(k, id) {
            Some(Mission::Invade { enemy, .. }) => {
                self.at_war(k, enemy)
                    && self.war_reach(k, enemy)
                    && (a.at_sea || Self::ai_muster(t, &a.squads) >= d.min_recall_army_squads)
            }
            Some(Mission::Defend(p)) => {
                self.province(p).and_then(|x| x.owner) == Some(k) && {
                    let f = self.realm_forces(t, k, p);
                    f.inside || f.theirs >= f.ours
                }
            }
            Some(Mission::Rebels(p)) => self.rebels_at(k, p),
            Some(Mission::Recruit) => true,
            Some(Mission::Recall) | None => false,
        }
    }

    fn rebels_at(&self, k: usize, p: ProvinceId) -> bool {
        let mine = |r: RebelTag| r.against == k;
        (self.armies.in_province(p)).any(|b| b.owner.is_none() && b.rebel.is_some_and(mine))
    }

    /// Дорога армии `id` до любой из провинций, переходов.
    fn ai_hops(
        &self,
        t: &SimTables,
        k: usize,
        id: ArmyId,
        to: &[ProvinceId],
        routes: &mut BTreeMap<ArmyId, Routes>,
    ) -> Option<i64> {
        if let std::collections::btree_map::Entry::Vacant(v) = routes.entry(id) {
            v.insert(self.ai_army_routes(t, k, id)?);
        }
        let r = &routes[&id];
        (to.iter().filter_map(|&p| r.cost(p))).min().map(i64::from)
    }

    /// Оборона (`x:70f620`, `x:70ff60`): в провинцию, где враг или где наших меньше двух третей вражеских, армии идут,
    /// пока не наберётся перевес; снимают и с вторжения.
    fn ai_send_defenders(
        &mut self,
        t: &SimTables,
        d: &AiDifficulty,
        k: usize,
        ids: &[ArmyId],
        routes: &mut BTreeMap<ArmyId, Routes>,
    ) {
        for p in self.kingdoms[k].provinces.clone() {
            let f = self.realm_forces(t, k, p);
            if !(f.inside || f.ours * 3 < f.theirs * 2) {
                continue;
            }
            let rebels = self.rebels_at(k, p);
            let (m, min) = match rebels {
                true => (Mission::Rebels(p), d.min_defend_army_squads),
                false => (Mission::Defend(p), DEFEND_SQUADS),
            };
            let mut near: Vec<((i64, i64), ArmyId)> = Vec::new();
            for &id in ids {
                let Some(a) = self.armies.get(id) else {
                    continue;
                };
                let settled = match self.ai.mission(k, id) {
                    Some(x) if x == m => 100,
                    Some(Mission::Defend(_) | Mission::Rebels(_)) => continue,
                    Some(Mission::Invade { .. }) => 70,
                    _ => 80,
                };
                if a.at_sea || Self::ai_muster(t, &a.squads) < min {
                    continue;
                }
                let power = Self::army_strength(t, a);
                if let Some(h) = self.ai_hops(t, k, id, &[p], routes) {
                    near.push((((-100 * h - settled) / 500, power), id));
                }
            }
            near.sort_unstable();
            let mut sum = 0;
            for ((_, power), id) in near {
                self.ai.set_mission(k, id, m);
                sum += power;
                if sum >= f.theirs - f.ours {
                    break;
                }
            }
        }
    }

    /// Вторжение (`x:70ffd0`, `x:70f7e0`): [`AI_INVADE_ROUNDS`] раза по всем врагам, до кого дотягиваемся; каждому —
    /// одна армия, что ещё набирает или уже идёт на него: сперва дальние (по пять переходов), из них — слабейшая.
    /// Против игрока — пока есть место в `invade_levels`.
    fn ai_send_invaders(
        &mut self,
        t: &SimTables,
        d: &AiDifficulty,
        k: usize,
        ids: &[ArmyId],
        routes: &mut BTreeMap<ArmyId, Routes>,
    ) {
        let mut ready: Vec<(ArmyId, i64)> = (ids.iter())
            .filter_map(|&id| {
                let a = self.armies.get(id)?;
                let fit = !a.at_sea && Self::ai_muster(t, &a.squads) >= d.min_invade_army_squads;
                fit.then(|| (id, Self::army_strength(t, a)))
            })
            .collect();
        if ready.is_empty() {
            return;
        }
        let mut enemies = self.enemies_of(k);
        enemies.retain(|&e| self.war_reach(k, e));
        for _ in 0..AI_INVADE_ROUNDS {
            for &e in &enemies {
                if Some(e) == self.player
                    && self.ai_invasions_vs_player()
                        >= d.invade_cap(self.kingdoms[e].provinces.len())
                {
                    continue;
                }
                let mut best: Option<((i64, i64), usize)> = None;
                for (i, &(id, power)) in ready.iter().enumerate() {
                    let settled = match self.ai.mission(k, id) {
                        Some(Mission::Invade { enemy, .. }) if enemy == e => 100,
                        Some(Mission::Recruit | Mission::Recall) | None => 50,
                        _ => continue,
                    };
                    let Some(h) = self.ai_hops(t, k, id, &self.kingdoms[e].provinces, routes)
                    else {
                        continue;
                    };
                    let key = ((-100 * h - settled) / 500, power);
                    if best.is_none_or(|b| key < b.0) {
                        best = Some((key, i));
                    }
                }
                let Some((_, i)) = best else { continue };
                let (id, _) = ready.remove(i);
                if !matches!(self.ai.mission(k, id), Some(Mission::Invade { .. })) {
                    let target = (self.ai_invade_target(t, k, id, e))
                        .unwrap_or(self.kingdoms[e].provinces[0]);
                    self.ai
                        .set_mission(k, id, Mission::Invade { enemy: e, target });
                }
            }
        }
    }
}
