//! ИИ ходит морем (Q32): дорога армии — по суше и на кораблях, одним правилом с сушей (`x:706b20`,
//! `x:706790`, скрипты `a_board.s` и `a_land.s`).
//!
//! Приказ «войти в провинцию» в exe — поездка: армия помнит цель (`+0xfe`, флаг `+0xe2 & 0x80`), а каждый
//! ход маршал выполняет следующую часть маршрута — дойти до провинции, сесть на корабль у пристани,
//! доплыть и высадиться. Маршрут — самый дешёвый по матрице провинций ([`ArmyMap::routes`]): переход по суше
//! стоит 1, морем — длина пути / 1000 px + 1, поэтому ИИ плывёт и тогда, когда по суше дальше.
//! Поездку прерывают другой приказ, бой и потеря цели: враг лишился провинции вторжения или мы — своей.

use crate::data::politmap::ProvinceId;

use super::ai::Mission;
use super::army::{ArmyId, Order, Target};
use super::army_map::{LinkKind, Routes};
use super::army_world::ArmyError;
use super::tables::SimTables;
use super::world::SimWorld;

impl SimWorld {
    /// Дороги армии державы `k` по суше и морю: земля — по мирным правилам прохода, на корабль — у пристани
    /// ([`Self::has_harbour`]) или на свой.
    pub(super) fn ai_army_routes(&self, t: &SimTables, k: usize, id: ArmyId) -> Option<Routes> {
        let a = self.armies.get(id)?;
        Some(
            self.army_map()
                .routes(a.province, a.at_sea, &|p| self.passable(Some(k), p), &|p| {
                    a.has_ship && self.army_map().is_coastal(p) || self.has_harbour(t, Some(k), p)
                }),
        )
    }

    /// Куда армия едет: цель поездки с морем, пока она не закончена.
    pub fn ai_trip(&self, k: usize, id: ArmyId) -> Option<ProvinceId> {
        (self.ai.kingdoms.get(k)?.trips.iter())
            .find(|x| x.0 == id)
            .map(|x| x.1)
    }

    pub(super) fn ai_set_trip(&mut self, k: usize, id: ArmyId, to: Option<ProvinceId>) {
        let trips = &mut self.ai.kingdoms[k].trips;
        trips.retain(|x| x.0 != id);
        trips.extend(to.map(|p| (id, p)));
    }

    /// Дать армии миссию и отправить её к цели сразу, не дожидаясь жребия маршала (отладка Q32).
    pub fn ai_send(
        &mut self,
        t: &SimTables,
        k: usize,
        id: ArmyId,
        m: Mission,
    ) -> Result<(), ArmyError> {
        let to = match m {
            Mission::Invade { target: p, .. } | Mission::Defend(p) | Mission::Rebels(p) => p,
            Mission::Recruit | Mission::Recall => return Err(ArmyError::NothingToDo),
        };
        if self.ai.kingdoms.len() <= k {
            return Err(ArmyError::NoArmy);
        }
        self.ai.set_mission(k, id, m);
        self.ai_go(t, k, id, to)
    }

    /// Следующая часть дороги в `dest` (`x:706b20`): поход по суше, посадка и плавание или высадка.
    pub(super) fn ai_go(
        &mut self,
        t: &SimTables,
        k: usize,
        id: ArmyId,
        dest: ProvinceId,
    ) -> Result<(), ArmyError> {
        self.ai_set_trip(k, id, None);
        let a = self.armies.get(id).ok_or(ArmyError::NoArmy)?;
        let (here, marching) = (a.province, a.is_marching());
        let route = (self.ai_army_routes(t, k, id))
            .and_then(|r| r.to(dest))
            .ok_or(ArmyError::NoPath)?;
        let go = |w: &mut Self, p| w.order_army(t, id, Order::March, Some(Target::Province(p)));
        let ship = route.iter().position(|x| x.1 == LinkKind::Sea);
        if self.armies.get(id).is_some_and(|a| a.at_sea) {
            if ship == Some(0) {
                go(self, route[0].0)?;
            } else if !self.at_berth(id) {
                go(self, here)?;
            } else {
                if marching {
                    self.order_army(t, id, Order::Stop, None)?;
                }
                self.order_army(t, id, Order::Land, None)?;
                self.ai.stats.landings += 1;
                let now = self.armies.time_ms;
                let what = format!("высадка у {}", self.ai_pkey(here));
                self.ai.note(now, k, what);
                // дальше — пешком; свой город — войти, у чужого на месте решит маршал
                if here != dest {
                    return self.ai_go(t, k, id, dest);
                }
                if self.province(here).and_then(|p| p.owner) == Some(k) {
                    return go(self, here);
                }
                return Ok(());
            }
        } else {
            match ship {
                None => return go(self, dest),
                Some(0) => {
                    if marching {
                        self.order_army(t, id, Order::Stop, None)?;
                    }
                    self.order_army(t, id, Order::BoardShip, None)?;
                    // у причала — сразу в море, иначе — когда дойдёт
                    if self.armies.get(id).is_some_and(|a| a.at_sea) {
                        go(self, route[0].0)?;
                    }
                }
                Some(i) => go(self, route[i - 1].0)?,
            }
        }
        self.ai_set_trip(k, id, Some(dest));
        Ok(())
    }

    /// Продолжить поездку, если прошлая её часть закончена (`x:708a90`, флаг `+0xe2 & 0x80`).
    pub(super) fn ai_continue_trip(&mut self, t: &SimTables, k: usize, id: ArmyId) {
        let Some(dest) = self.ai_trip(k, id) else {
            return;
        };
        let Some(a) = self.armies.get(id) else {
            return self.ai_set_trip(k, id, None);
        };
        let owner = self.province(dest).and_then(|p| p.owner);
        // цель ещё нужна (`x:705390`): провинция врага для вторжения, своя — для остальных миссий
        let wanted = match self.ai.mission(k, id) {
            Some(Mission::Invade { enemy, .. }) => owner == Some(enemy),
            _ => owner == Some(k),
        };
        if !wanted || !a.at_sea && a.province == dest {
            return self.ai_set_trip(k, id, None);
        }
        if !a.is_marching() {
            let _ = self.ai_go(t, k, id, dest);
        }
    }
}
