//! Что ИИ строит в провинции (Q40): у каждой провинции с начала партии — «Building plan» (`x:665c60`), на ход —
//! случайная из доступных построек (`x:703c00`), лишь бы свободных мест хватало на оставшийся план (`x:65c1b0`).

use crate::data::politmap::ProvinceId;

use super::ai::AiState;
use super::army::Req;
use super::rng::SimRng;
use super::tables::{BuildingId, FeatureSet, GoodId, SimTables};
use super::town::{Availability, Lock, TOWN_SLOTS};
use super::world::SimWorld;

/// Тактов дохода, которые ИИ засчитывает в казну, прицениваясь (`x:7037e0`, 0x1e / 5).
pub const AI_PURSE_TICKS: i64 = 6;

/// Род плана (`+0x1d8` провинции).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanKind {
    /// Много местных отрядов: всё, что нужно им и отрядам державы.
    Army = 1,
    /// Есть место собору, гильдии или университету (или просто много мирных построек): все мирные постройки.
    Town = 2,
    /// Ни особенностей, ни отрядов: крепость.
    Fort = 3,
    /// Плана нет — строят что придётся.
    None = 4,
}

/// Бывает ли постройка в провинции с особенностями `f`: хватает их ей и всем, кого она требует (`x:65c010`).
fn possible(t: &SimTables, f: FeatureSet, b: BuildingId) -> bool {
    let d = &t.buildings[b];
    d.requires_features.iter().all(|&x| f.has(x))
        && (d.requires.iter().chain(&d.upgrade_of)).all(|&r| possible(t, f, r))
}

/// Товар, который провинция может делать сама.
fn good_makers(t: &SimTables, f: FeatureSet, g: GoodId) -> Vec<BuildingId> {
    (t.goods[g as usize].produced_by.iter().copied())
        .filter(|&b| possible(t, f, b))
        .collect()
}

/// Вписать в план постройку и всё, что она требует; улучшение — его основу (`x:65c0e0`).
fn add(t: &SimTables, f: FeatureSet, plan: &mut Vec<BuildingId>, b: BuildingId) {
    if !possible(t, f, b) {
        return;
    }
    let d = &t.buildings[b];
    if d.upgrade_of.is_none() && !plan.contains(&b) {
        plan.push(b);
    }
    for &r in d.requires.iter().chain(&d.upgrade_of) {
        add(t, f, plan, r);
    }
}

impl SimWorld {
    /// Планы всех провинций: раз за партию, по хозяевам на её начало (`x:58bd40`).
    pub(super) fn ai_make_plans(&mut self, t: &SimTables) {
        let plans = (self.provinces.iter())
            .map(|p| self.ai_town_plan(t, p.id).1)
            .collect();
        self.ai.plans = plans;
    }

    /// Род и список плана провинции (`x:665c60`).
    pub fn ai_town_plan(&self, t: &SimTables, p: ProvinceId) -> (PlanKind, Vec<BuildingId>) {
        let Some(ps) = self.province(p) else {
            return (PlanKind::None, Vec::new());
        };
        let (at, f) = (&t.army, ps.features);
        let mut plan = Vec::new();
        let group = |b: BuildingId| t.buildings[t.buildings[b].upgrade_of.unwrap_or(b)].ui_group;
        let can = |id: &str| t.building(id).is_some_and(|b| possible(t, f, b));
        let mut local = at.local_list(&ps.key);
        for u in at.local_special_list(&ps.key) {
            if !local.contains(&u) {
                local.push(u);
            }
        }
        let peaceful =
            |g| (0..t.buildings.len()).filter(move |&b| possible(t, f, b) && group(b) == g);
        let great = ["cathedral", "grand mosque", "merchant guild", "university"];
        let kind = if great.iter().any(|b| can(b)) {
            PlanKind::Town
        } else if local.len() > 7 || local.len() == 7 && f.len() < 3 {
            PlanKind::Army
        } else if peaceful(1).count() >= 6 {
            PlanKind::Town
        } else if f.is_empty() {
            PlanKind::Fort
        } else {
            PlanKind::None
        };
        let mut want: Vec<BuildingId> = Vec::new();
        let ids = |want: &mut Vec<BuildingId>, l: &[&str]| {
            want.extend(l.iter().filter_map(|b| t.building(b)))
        };
        match kind {
            PlanKind::Army => {
                let own = ps
                    .owner
                    .map_or(Vec::new(), |k| at.kingdom_list(&self.kingdoms[k].key));
                for u in local.into_iter().chain(own) {
                    let need = &at.def(u).requires;
                    // чего в провинции не бывает (лошадей без пастбища), то закрывает и весь отряд
                    let ok = need.iter().all(|r| match *r {
                        Req::Building(b) => possible(t, f, b),
                        Req::Good(g) => !good_makers(t, f, g).is_empty(),
                    });
                    for r in need.iter().filter(|_| ok) {
                        match *r {
                            Req::Building(b) => want.push(b),
                            Req::Good(g) => want.extend(good_makers(t, f, g)),
                        }
                    }
                }
                ids(&mut want, &["bulwark"]);
            }
            PlanKind::Town => {
                ids(
                    &mut want,
                    &["palisade", "town watch", "fletcher", "swordsmith"],
                );
                ids(&mut want, &great);
                want.extend(peaceful(1));
                want.extend(peaceful(0));
            }
            PlanKind::Fort => ids(
                &mut want,
                &[
                    "pickler",
                    "hostel",
                    "toolsmith",
                    "bulwark",
                    "ballista towers",
                    "corner towers",
                    "trench",
                    "cauldrons",
                    "church",
                    "mosque",
                    "town watch",
                    "fletcher",
                    "swordsmith",
                ],
            ),
            PlanKind::None => {}
        }
        if f.has(super::tables::Feature::Fish) {
            ids(&mut want, &["admiralty"]);
        }
        for b in want {
            add(t, f, &mut plan, b);
        }
        (kind, plan)
    }

    /// Может ли провинция сама делать товар, теперь или со временем (`x:65c0b0`).
    pub(super) fn ai_makes_good(&self, t: &SimTables, p: ProvinceId, g: GoodId) -> bool {
        self.province(p)
            .is_some_and(|p| !good_makers(t, p.features, g).is_empty())
    }

    /// Хватит ли места: постройка из плана и улучшение годятся всегда, прочая — пока свободных мест больше, чем
    /// осталось построить по плану (`x:65c1b0`).
    fn ai_plan_allows(&self, t: &SimTables, p: ProvinceId, b: BuildingId) -> bool {
        let (Some(ps), Some(plan)) = (self.province(p), self.ai.plans.get(p as usize - 1)) else {
            return true;
        };
        if t.buildings[b].upgrade_of.is_some() || plan.contains(&b) {
            return true;
        }
        // в плане — основы: улучшенная постройка держит место, но сама в нём не числится
        let done = ps.town.built.iter().filter(|b| plan.contains(b)).count();
        plan.len() - done < TOWN_SLOTS.saturating_sub(ps.town.built.len())
    }

    /// Что заложить в провинции (`x:703c00`): любая из доступных, поровну; по карману — с доходом за
    /// [`AI_PURSE_TICKS`] тактов. Конный завод — вне очереди, если у державы нет лошадей.
    pub(super) fn ai_build_pick(
        &self,
        t: &SimTables,
        k: usize,
        p: ProvinceId,
        rng: &mut SimRng,
    ) -> Option<BuildingId> {
        let town = &self.province(p)?.town;
        if town.construction.is_some() || town.level == 0 {
            return None;
        }
        let kd = &self.kingdoms[k];
        let purse = kd.treasury.gold + AI_PURSE_TICKS * kd.balance.total;
        let can = |b: BuildingId| {
            t.buildings[b].cost_gold <= purse
                && match self.build_availability(t, p, b) {
                    Availability::Available => true,
                    Availability::Blocked(l) => l.iter().all(|x| *x == Lock::NoGold),
                    _ => false,
                }
        };
        let stud = t.building("horse breed").filter(|&b| can(b));
        if stud.is_some() && !t.good("horses").is_some_and(|g| kd.goods.has(g)) {
            return stud;
        }
        let opts: Vec<BuildingId> = (0..t.buildings.len())
            .filter(|&b| can(b) && (Some(b) == stud || self.ai_plan_allows(t, p, b)))
            .collect();
        (!opts.is_empty()).then(|| opts[rng.below(opts.len() as u64) as usize])
    }
}

impl AiState {
    /// План провинции (отладка и тесты).
    pub fn plan(&self, p: ProvinceId) -> &[BuildingId] {
        self.plans.get(p as usize - 1).map_or(&[], |v| v)
    }
}
