//! Армии (Q14) — действия на [`SimWorld`]: армия маршала, найм (три вкладки), пополнение, гарнизон,
//! наёмники, приказы, шаг времени (движение, обоз, лагерь, корабли), триггеры боя и точки входа для
//! Q15–Q18. Поверхность — `docs/ARMY.md`.

use super::army::{
    ARMY_ENGINES, ARMY_SQUADS, ARMY_STEP_MS, Army, ArmyBonus, ArmyEvent, ArmyId, ArmyState, Battle,
    BattleId, BattleKind, CampRest, CampId, Fate, GARRISON_SLOTS, Garrison, Hop, MPX, MercCamp, Order, PORTS,
    RebelTag, Req, Side, SiegeState, Squad, Target, Terrain, UnitId, WALLS, Weather,
};
use super::army_map::{ArmyMap, LinkKind, MapRef, dist_mpx};
use super::court::{KnightId, Task};
use super::knights::KnightTables;
use super::knights_skills::MarshalBonuses;
use super::knights_world::DeathCause;
use super::rng::{SimRng, Stream};
use super::tables::{Advantage, BuildingId, Faith, GoodId, Profession, SimTables};
use super::town::POP_SCALE;
use super::world::{SimEvent, SimWorld};
use super::zones::ZoneKind;
use crate::data::politmap::ProvinceId;
use std::sync::Arc;

/// Не дальше этого от причала, мировые px, — уже на нём (Q32).
const QUAY_PX: i64 = 100;
/// Корабль строят, когда вода не дальше, мировые px (`x:5620a0`, Q36).
pub const SHIP_WATER_PX: i64 = 64;

/// Почему действие с армией не выполнено.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArmyError {
    NoArmy,
    NoProvince,
    /// Нужен маршал при дворе.
    NotMarshal,
    /// Маршал уже ведёт армию / не при дворе.
    MarshalBusy,
    NotOwner,
    ArmyFull,
    EnginesFull,
    GarrisonFull,
    /// Машины — только в армию (с маршалом).
    EnginesNeedArmy,
    Blocked(Vec<RecruitBlock>),
    NoGold {
        need: i64,
    },
    NoFood {
        need: i64,
    },
    NoPeople,
    /// Армия не в этой провинции / не стоит.
    NotHere,
    Busy,
    InBattle,
    NoPath,
    /// Чужая земля без войны.
    NoPassage,
    NeedTactics,
    NeedAdmiral,
    /// Корабль строят из лагеря.
    NeedCamp,
    /// До воды дальше [`SHIP_WATER_PX`].
    NoWater,
    NeedPort,
    NotCoastal,
    AtSea,
    NotAtSea,
    NotHostile,
    NoSquad,
    NothingToDo,
    NoBattle,
}

/// Вкладка окна найма.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RecruitTab {
    /// Особые отряды королевства — по всей державе.
    Kingdom,
    /// Местные отряды региона.
    Local,
    /// Местные особые отряды провинции — двойная цена.
    LocalSpecial,
}

/// Что мешает нанять (серые/красные причины окна найма).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecruitBlock {
    NeedBuilding(BuildingId),
    NeedGood(GoodId),
    NeedFaith(Faith),
    /// Только державам культуры (Орда).
    CultureOnly,
    /// Нужна Инженерия маршала этого уровня.
    NeedEngineering(u8),
    /// Машины — только в армию.
    EngineNeedsArmy,
    NoGold,
    NoFood,
    NoPeople,
    Full,
}

impl RecruitBlock {
    /// Постоянная причина (серым) или временная — деньги, еда, люди, места (красным).
    pub fn is_hard(self) -> bool {
        !matches!(
            self,
            RecruitBlock::NoGold
                | RecruitBlock::NoFood
                | RecruitBlock::NoPeople
                | RecruitBlock::Full
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecruitOption {
    pub unit: UnitId,
    pub tab: RecruitTab,
    pub gold: i64,
    pub food: i64,
    pub men: u32,
    pub blocks: Vec<RecruitBlock>,
}

impl RecruitOption {
    pub fn ok(&self) -> bool {
        self.blocks.is_empty()
    }
}

/// Куда нанимать.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecruitInto {
    Army(ArmyId),
    Garrison,
}

/// Отряд для пополнения.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SquadRef {
    Army(ArmyId, usize),
    /// Машина армии.
    Engine(ArmyId, usize),
    Garrison(ProvinceId, usize),
}

fn ev(e: ArmyEvent) -> SimEvent {
    SimEvent::Army(e)
}

/// Бегство после боя (`x:56bc70`, Q32), мировые px: до своего города, от врага не дальше, на сколько отбегают.
pub const HOME_REACH: i64 = 500;
pub const FLEE_SIGHT: i64 = 75;
pub const FLEE_DIST: i64 = 300;

impl SimWorld {
    // -----------------------------------------------------------------------------------------
    // граф, гарнизоны, бонусы
    // -----------------------------------------------------------------------------------------

    /// Поставить граф карты (Bevy-слой; после загрузки сохранения — снова).
    pub fn set_army_map(&mut self, mut map: ArmyMap) {
        map.finish();
        self.army_map = MapRef(Arc::new(map));
        // армиям без позиции — точку стоянки
        let map = self.army_map.0.clone();
        for a in self.armies.armies.values_mut() {
            if a.pos == [0, 0]
                && let Some(c) = map.camp_of(a.province)
            {
                a.pos = c;
            }
        }
    }

    pub fn army_map(&self) -> &ArmyMap {
        &self.army_map.0
    }

    /// Стартовые гарнизоны: нанятых отрядов нет, только стража замка ([`Self::guard_squads`]). `[castle][army]`
    /// из `realms.ini` (тип 2, 10 бойцов) — гвардия маршала в поле, а не гарнизон (память игры, Q38).
    pub(crate) fn init_garrisons(&mut self) {
        self.armies.garrisons = vec![Garrison::default(); self.provinces.len()];
    }

    /// Снимок бонусов маршалов (Стратег, Снабженец, Грабитель, Тактика, Адмирал, Инженерия).
    pub fn refresh_army_bonuses(&mut self, kt: &KnightTables) {
        for a in self.armies.armies.values_mut() {
            let (Some(k), Some(m)) = (a.owner, a.marshal) else {
                continue;
            };
            if let Some(kn) = self.kingdoms[k].court.get(m) {
                a.bonus = ArmyBonus::of(&MarshalBonuses::of(kt, kn));
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // армия маршала
    // -----------------------------------------------------------------------------------------

    /// Маршал при дворе `k` выводит армию в своей провинции: гвардия 10 рыцарей, полный обоз. Встаёт у ворот, а не
    /// в городе (`x:5fb4f0` → `x:55eaa0`: точка «entry» замка, Q38): в записи так стоит и король игрока.
    pub fn create_army(
        &mut self,
        t: &SimTables,
        kt: &KnightTables,
        k: usize,
        marshal: KnightId,
        province: ProvinceId,
    ) -> Result<ArmyId, ArmyError> {
        let kn = self.kingdoms[k]
            .court
            .get(marshal)
            .ok_or(ArmyError::NotMarshal)?;
        if kn.profession != Profession::Marshal {
            return Err(ArmyError::NotMarshal);
        }
        if kn.task != Task::Court || self.armies.led_by(k, marshal).is_some() {
            return Err(ArmyError::MarshalBusy);
        }
        let p = self.province(province).ok_or(ArmyError::NoProvince)?;
        if p.owner != Some(k) {
            return Err(ArmyError::NotOwner);
        }
        let bonus = ArmyBonus::of(&MarshalBonuses::of(kt, kn));
        let id = self.spawn_army(t, Some(k), None, Some(marshal), province, Vec::new());
        // место у ворот, не занятое своими: +70, −70, +140… px
        let gate = self.army_map().camp_of(province).unwrap_or([0, 0]);
        let taken = |x: i64| {
            let near = |a: &Army| !a.in_town && !a.at_sea && (a.pos[0] - x).abs() < 35 * MPX;
            (self.armies.armies.values())
                .any(|a| a.id != id && a.province == province && a.pos[1] == gate[1] && near(a))
        };
        let x = (1..)
            .flat_map(|i| [gate[0] + i * 70 * MPX, gate[0] - i * 70 * MPX])
            .find(|&x| !taken(x))
            .unwrap_or(gate[0]);
        let a = self.armies.armies.get_mut(&id).unwrap();
        a.bonus = bonus;
        if gate != [0, 0] {
            a.pos = [x, gate[1]];
        }
        self.events.push(ev(ArmyEvent::Created {
            army: id,
            kingdom: k,
        }));
        Ok(id)
    }

    /// Маршалы двора `k` без армии выводят армии у столицы, а нет её — в первой своей провинции (`x:5fb4f0`, Q38): в
    /// памяти игры у каждой державы с первых секунд в поле армия её маршала, у игрока тоже.
    pub fn raise_armies(&mut self, t: &SimTables, kt: &KnightTables, k: usize) -> Vec<ArmyId> {
        let kd = &self.kingdoms[k];
        let home = (kd.capital)
            .filter(|&c| self.province(c).and_then(|p| p.owner) == Some(k))
            .or_else(|| kd.provinces.first().copied());
        let Some(home) = home else { return Vec::new() };
        let marshals: Vec<KnightId> = (kd.court.knights.iter())
            .filter(|(_, kn)| kn.profession == Profession::Marshal && kn.task == Task::Court)
            // чужой шпион под видом маршала у игрока армии не выводит, как и было
            .filter(|(_, kn)| kn.spy_of.is_none() || Some(k) != self.player)
            .filter(|&(&id, _)| self.armies.led_by(k, id).is_none())
            .map(|(&id, _)| id)
            .collect();
        (marshals.into_iter())
            .filter_map(|m| self.create_army(t, kt, k, m, home).ok())
            .collect()
    }

    pub(super) fn spawn_army(
        &mut self,
        t: &SimTables,
        owner: Option<usize>,
        rebel: Option<RebelTag>,
        marshal: Option<KnightId>,
        province: ProvinceId,
        squads: Vec<Squad>,
    ) -> ArmyId {
        self.armies.next_army += 1;
        let id = self.armies.next_army;
        // вторая и следующие армии у того же замка — рядом, по ±70 px в стороны (чтобы не слиться)
        let mut pos = self.army_map().camp_of(province).unwrap_or([0, 0]);
        if pos != [0, 0] {
            let here = self
                .armies
                .armies
                .values()
                .filter(|a| a.province == province && !a.is_marching())
                .count() as i64;
            let side = if here % 2 == 1 { 1 } else { -1 };
            pos[0] += side * ((here + 1) / 2) * 70 * MPX;
        }
        let guard = if marshal.is_some() {
            t.army.def(t.army.guard).size
        } else {
            0
        };
        // Q18: стартовое число бойцов — здоровье бунтовщиков
        let max_men = guard + squads.iter().map(|s| s.men).sum::<u32>();
        self.armies.armies.insert(
            id,
            Army {
                id,
                owner,
                rebel,
                marshal,
                guard,
                squads,
                engines: Vec::new(),
                province,
                pos,
                heading: [0, MPX],
                food_milli: t.army.c.max_food * 1000,
                eat_acc: 0,
                hungry: false,
                state: ArmyState::Idle,
                path: Vec::new(),
                target: None,
                at_sea: false,
                bonus: ArmyBonus::default(),
                attack_pct: 0,
                max_men,
                in_town: false,
                fleeing: false,
                camp_rest: None,
            },
        );
        id
    }

    /// Распустить армию (маршал вернулся ко двору): отряды уходят в гарнизон своей провинции,
    /// сколько влезет, остальные распущены.
    pub fn disband_army(&mut self, id: ArmyId) -> Result<(), ArmyError> {
        let a = self.armies.get(id).ok_or(ArmyError::NoArmy)?;
        if a.in_battle().is_some() {
            return Err(ArmyError::InBattle);
        }
        let a = self.armies.armies.remove(&id).unwrap();
        if let Some(p) = self.province(a.province)
            && p.owner.is_some()
            && p.owner == a.owner
            && !a.at_sea
            && let Some(g) = self.armies.garrisons.get_mut(a.province as usize - 1)
        {
            for s in a.squads {
                if g.squads.len() < GARRISON_SLOTS {
                    g.squads.push(s);
                }
            }
        }
        self.events.push(ev(ArmyEvent::Disbanded { army: id }));
        Ok(())
    }

    /// Гость города: маршал, что стоит в нём (ячейка одна).
    pub fn town_visitor(&self, province: ProvinceId) -> Option<ArmyId> {
        self.armies
            .armies
            .values()
            .find(|a| a.in_town && a.province == province)
            .map(|a| a.id)
    }

    /// Войти в свой город, у ворот которого стоит армия (`CArmy::Deploy`). Занято — остаётся
    /// снаружи; маршалы ИИ уступают место друг другу.
    pub fn enter_town(&mut self, id: ArmyId) -> bool {
        let Some(a) = self.armies.get(id) else {
            return false;
        };
        let (p, owner) = (a.province, a.owner);
        if a.in_town {
            return true;
        }
        if a.at_sea
            || a.in_battle().is_some()
            || owner.is_none()
            || self.province(p).and_then(|x| x.owner) != owner
        {
            return false;
        }
        if let Some(other) = self.town_visitor(p) {
            let busy = self.armies.get(other).is_some_and(|o| o.in_battle().is_some());
            if owner == self.player || busy {
                return false;
            }
            self.leave_town(other);
        }
        let camp = self.army_map().camp_of(p);
        let a = self.armies.armies.get_mut(&id).unwrap();
        a.in_town = true;
        a.path.clear();
        a.target = None;
        a.state = ArmyState::Idle;
        if let Some(c) = camp {
            a.pos = c;
        }
        true
    }

    /// Вывести армию за ворота.
    fn leave_town(&mut self, id: ArmyId) {
        if let Some(a) = self.armies.armies.get_mut(&id)
            && a.in_town
        {
            a.in_town = false;
            a.pos[0] += 70 * MPX;
        }
    }

    /// Пополнить обоз со склада города (щелчок по значку обоза): даром, сколько есть на складе
    /// (`econst FoodCost` = 0). Возвращает, сколько взято.
    pub fn refill_food(&mut self, t: &SimTables, id: ArmyId) -> Result<i64, ArmyError> {
        let a = self.armies.get(id).ok_or(ArmyError::NoArmy)?;
        if !a.in_town {
            return Err(ArmyError::NotHere);
        }
        let pi = a.province as usize - 1;
        let max = t.army.c.max_food * 1000;
        let need = (max - a.food_milli + 999) / 1000;
        let take = need.min(self.provinces[pi].town.food).max(0);
        if take == 0 {
            return Err(ArmyError::NothingToDo);
        }
        self.provinces[pi].town.food -= take;
        let a = self.armies.armies.get_mut(&id).unwrap();
        a.food_milli = (a.food_milli + take * 1000).min(max);
        if a.hungry {
            a.hungry = false;
            self.events.push(ev(ArmyEvent::Fed { army: id }));
        }
        Ok(take)
    }

    /// Армия в городе провинции.
    fn standing_in(&self, id: ArmyId, province: ProvinceId) -> Result<&Army, ArmyError> {
        let a = self.armies.get(id).ok_or(ArmyError::NoArmy)?;
        if a.in_battle().is_some() {
            return Err(ArmyError::InBattle);
        }
        if a.province != province || !a.in_town {
            return Err(ArmyError::NotHere);
        }
        if a.at_sea {
            return Err(ArmyError::AtSea);
        }
        Ok(a)
    }

    // -----------------------------------------------------------------------------------------
    // найм
    // -----------------------------------------------------------------------------------------

    /// Окно найма в городе провинции `province` державы `k`: три вкладки, цена, причины.
    /// `into` — армия (машины доступны по Инженерии маршала) или гарнизон.
    pub fn recruit_options(
        &self,
        t: &SimTables,
        k: usize,
        province: ProvinceId,
        into: RecruitInto,
    ) -> Vec<RecruitOption> {
        let at = &t.army;
        let Some(p) = self.province(province) else {
            return Vec::new();
        };
        let kd = &self.kingdoms[k];
        let mut tabs: Vec<(UnitId, RecruitTab)> = Vec::new();
        let mut push = |u: UnitId, tab| {
            if !tabs.iter().any(|&(x, _)| x == u) {
                tabs.push((u, tab));
            }
        };
        for u in at.kingdom_list(&kd.key) {
            push(u, RecruitTab::Kingdom);
        }
        for u in at.local_list(&p.key) {
            push(u, RecruitTab::Local);
        }
        for u in at.local_special_list(&p.key) {
            push(u, RecruitTab::LocalSpecial);
        }
        // машины — по осадной мастерской и Инженерии (не из списков культур)
        if let RecruitInto::Army(_) = into {
            for (i, d) in at.units.iter().enumerate() {
                if d.siege && d.recruitable {
                    push(i as UnitId, RecruitTab::Kingdom);
                }
            }
        }
        let (army, full_squads, full_engines) = match into {
            RecruitInto::Army(id) => match self.armies.get(id) {
                Some(a) => (
                    Some(a),
                    a.squads.len() >= ARMY_SQUADS,
                    a.engines.len() >= ARMY_ENGINES,
                ),
                None => (None, true, true),
            },
            RecruitInto::Garrison => (
                None,
                self.armies
                    .garrison(province)
                    .is_none_or(|g| g.squads.len() >= GARRISON_SLOTS),
                true,
            ),
        };
        let mut out = Vec::new();
        for (u, tab) in tabs {
            let d = at.def(u);
            if !d.recruitable {
                continue;
            }
            let mul = if tab == RecruitTab::LocalSpecial {
                2
            } else {
                1
            };
            let (gold, food) = (d.gold * mul, d.food * mul);
            let mut blocks = Vec::new();
            for r in &d.requires {
                match *r {
                    Req::Building(b) if !p.town.has_or_upgrade(t, b) => {
                        blocks.push(RecruitBlock::NeedBuilding(b))
                    }
                    Req::Good(g) if !kd.goods.has(g) => blocks.push(RecruitBlock::NeedGood(g)),
                    _ => {}
                }
            }
            if let Some(f) = d.faith
                && kd.religion.faith() != f
            {
                blocks.push(RecruitBlock::NeedFaith(f));
            }
            if let Some(c) = &d.culture_only
                && at.kingdom_culture.get(&kd.key) != Some(c)
            {
                blocks.push(RecruitBlock::CultureOnly);
            }
            if d.siege {
                match army {
                    Some(a) => {
                        let need = d.engineering.unwrap_or(0);
                        if a.bonus.engineering < need {
                            blocks.push(RecruitBlock::NeedEngineering(need));
                        }
                    }
                    None => blocks.push(RecruitBlock::EngineNeedsArmy),
                }
            }
            if kd.treasury.gold < gold {
                blocks.push(RecruitBlock::NoGold);
            }
            if p.town.food < food {
                blocks.push(RecruitBlock::NoFood);
            }
            if p.town.population() < 1 {
                blocks.push(RecruitBlock::NoPeople);
            }
            if (d.siege && full_engines) || (!d.siege && full_squads) {
                blocks.push(RecruitBlock::Full);
            }
            out.push(RecruitOption {
                unit: u,
                tab,
                gold,
                food,
                men: d.size,
                blocks,
            });
        }
        out.sort_by_key(|o| (o.tab, o.unit));
        out
    }

    /// Нанять отряд: золото из казны, еда со склада города и один житель провинции.
    pub fn recruit(
        &mut self,
        t: &SimTables,
        k: usize,
        province: ProvinceId,
        unit: UnitId,
        into: RecruitInto,
    ) -> Result<(), ArmyError> {
        let p = self.province(province).ok_or(ArmyError::NoProvince)?;
        if p.owner != Some(k) {
            return Err(ArmyError::NotOwner);
        }
        if let RecruitInto::Army(id) = into {
            let a = self.standing_in(id, province)?;
            if a.owner != Some(k) {
                return Err(ArmyError::NotOwner);
            }
        }
        let opt = self
            .recruit_options(t, k, province, into)
            .into_iter()
            .find(|o| o.unit == unit)
            .ok_or(ArmyError::Blocked(Vec::new()))?;
        if let Some(&b) = opt.blocks.first() {
            return Err(match b {
                RecruitBlock::NoGold => ArmyError::NoGold { need: opt.gold },
                RecruitBlock::NoFood => ArmyError::NoFood { need: opt.food },
                RecruitBlock::NoPeople => ArmyError::NoPeople,
                RecruitBlock::Full => match into {
                    RecruitInto::Garrison => ArmyError::GarrisonFull,
                    _ if t.army.def(unit).siege => ArmyError::EnginesFull,
                    _ => ArmyError::ArmyFull,
                },
                RecruitBlock::EngineNeedsArmy => ArmyError::EnginesNeedArmy,
                _ => ArmyError::Blocked(opt.blocks.clone()),
            });
        }
        self.kingdoms[k].treasury.gold -= opt.gold;
        let pi = province as usize - 1;
        self.provinces[pi].town.food -= opt.food;
        self.provinces[pi].town.pop_milli -= POP_SCALE;
        let squad = Squad::full(&t.army, unit);
        match into {
            RecruitInto::Army(id) => {
                let a = self.armies.armies.get_mut(&id).unwrap();
                if t.army.def(unit).siege {
                    a.engines.push(squad);
                } else {
                    a.squads.push(squad);
                }
            }
            RecruitInto::Garrison => self.armies.garrisons[pi].squads.push(squad),
        }
        self.refresh(t);
        Ok(())
    }

    pub fn squad_ref(&self, r: SquadRef) -> Option<&Squad> {
        match r {
            SquadRef::Army(a, i) => self.armies.get(a)?.squads.get(i),
            SquadRef::Engine(a, i) => self.armies.get(a)?.engines.get(i),
            SquadRef::Garrison(p, i) => self.armies.garrison(p)?.squads.get(i),
        }
    }

    /// «Родной» ли отряд для города провинции (есть в списках держави и региона).
    pub fn is_native(&self, t: &SimTables, k: usize, province: ProvinceId, unit: UnitId) -> bool {
        let at = &t.army;
        if at.def(unit).siege {
            return true;
        }
        let Some(p) = self.province(province) else {
            return false;
        };
        at.kingdom_list(&self.kingdoms[k].key).contains(&unit)
            || at.local_list(&p.key).contains(&unit)
    }

    /// Цена пополнения (R) в городе провинции: доля цены за недостающих; «неродные» — вдвое.
    pub fn refill_cost(
        &self,
        t: &SimTables,
        k: usize,
        province: ProvinceId,
        r: SquadRef,
    ) -> Option<(i64, i64, bool)> {
        let s = self.squad_ref(r)?;
        let d = t.army.def(s.unit);
        let missing = d.size.saturating_sub(s.men) as i64;
        let size = d.size.max(1) as i64;
        let double = !self.is_native(t, k, province, s.unit);
        let mul = if double { 2 } else { 1 };
        Some((
            (d.gold * missing * mul + size - 1) / size,
            (d.food * missing * mul + size - 1) / size,
            double,
        ))
    }

    /// Пополнить отряд в своём городе: новобранцы размывают опыт (опыт × было / стало).
    /// Гвардия маршала доливается бесплатно (флаг `GUARD_REFILL`).
    pub fn refill(
        &mut self,
        t: &SimTables,
        k: usize,
        province: ProvinceId,
        r: SquadRef,
    ) -> Result<(), ArmyError> {
        let p = self.province(province).ok_or(ArmyError::NoProvince)?;
        if p.owner != Some(k) {
            return Err(ArmyError::NotOwner);
        }
        match r {
            SquadRef::Army(a, _) | SquadRef::Engine(a, _) => {
                self.standing_in(a, province)?;
            }
            SquadRef::Garrison(gp, _) if gp != province => return Err(ArmyError::NotHere),
            _ => {}
        }
        let s = self.squad_ref(r).ok_or(ArmyError::NoSquad)?;
        let size = t.army.def(s.unit).size;
        if s.men >= size {
            return Err(ArmyError::NothingToDo);
        }
        let (gold, food, _) = self.refill_cost(t, k, province, r).unwrap();
        if self.kingdoms[k].treasury.gold < gold {
            return Err(ArmyError::NoGold { need: gold });
        }
        let pi = province as usize - 1;
        if self.provinces[pi].town.food < food {
            return Err(ArmyError::NoFood { need: food });
        }
        let people = self.armies.rules.refill_people;
        if self.provinces[pi].town.population() < people {
            return Err(ArmyError::NoPeople);
        }
        self.kingdoms[k].treasury.gold -= gold;
        self.provinces[pi].town.food -= food;
        self.provinces[pi].town.pop_milli -= people * POP_SCALE;
        let guard_size = t.army.def(t.army.guard).size;
        let s: &mut Squad = match r {
            SquadRef::Army(a, i) => {
                let a = self.armies.armies.get_mut(&a).unwrap();
                a.guard = guard_size;
                &mut a.squads[i]
            }
            SquadRef::Engine(a, i) => &mut self.armies.armies.get_mut(&a).unwrap().engines[i],
            SquadRef::Garrison(_, i) => &mut self.armies.garrisons[pi].squads[i],
        };
        s.xp = (s.xp as u64 * s.men as u64 / size.max(1) as u64) as u32;
        s.men = size;
        self.refresh(t);
        Ok(())
    }

    /// Расформировать отряд (`wa_disband_squad`): люди расходятся, денег не возвращают.
    pub fn disband_squad(&mut self, r: SquadRef) -> Result<(), ArmyError> {
        self.squad_ref(r).ok_or(ArmyError::NoSquad)?;
        match r {
            SquadRef::Army(id, i) | SquadRef::Engine(id, i) => {
                let a = self.armies.armies.get_mut(&id).ok_or(ArmyError::NoArmy)?;
                if a.in_battle().is_some() {
                    return Err(ArmyError::InBattle);
                }
                if matches!(r, SquadRef::Army(..)) {
                    a.squads.remove(i);
                } else {
                    a.engines.remove(i);
                }
            }
            SquadRef::Garrison(p, i) => {
                self.armies.garrisons[p as usize - 1].squads.remove(i);
            }
        }
        Ok(())
    }

    /// Отряд из армии — в гарнизон города, где она стоит.
    pub fn to_garrison(&mut self, army: ArmyId, squad: usize) -> Result<(), ArmyError> {
        let a = self.armies.get(army).ok_or(ArmyError::NoArmy)?;
        let p = a.province;
        self.standing_in(army, p)?;
        if self.province(p).and_then(|x| x.owner) != a.owner || a.owner.is_none() {
            return Err(ArmyError::NotOwner);
        }
        if squad >= a.squads.len() {
            return Err(ArmyError::NoSquad);
        }
        let g = &mut self.armies.garrisons[p as usize - 1];
        if g.squads.len() >= GARRISON_SLOTS {
            return Err(ArmyError::GarrisonFull);
        }
        let s = self
            .armies
            .armies
            .get_mut(&army)
            .unwrap()
            .squads
            .remove(squad);
        self.armies.garrisons[p as usize - 1].squads.push(s);
        Ok(())
    }

    /// Отряд гарнизона — в армию, что стоит в городе.
    pub fn from_garrison(&mut self, army: ArmyId, slot: usize) -> Result<(), ArmyError> {
        let a = self.armies.get(army).ok_or(ArmyError::NoArmy)?;
        let p = a.province;
        self.standing_in(army, p)?;
        if self.province(p).and_then(|x| x.owner) != a.owner || a.owner.is_none() {
            return Err(ArmyError::NotOwner);
        }
        if a.squads.len() >= ARMY_SQUADS {
            return Err(ArmyError::ArmyFull);
        }
        let g = &mut self.armies.garrisons[p as usize - 1];
        if slot >= g.squads.len() {
            return Err(ArmyError::NoSquad);
        }
        let s = g.squads.remove(slot);
        self.armies.armies.get_mut(&army).unwrap().squads.push(s);
        Ok(())
    }

    /// Отряды стражи замка (`castle guard`) сверх шести нанятых (`x:586c40`, Q38): один есть всегда, с
    /// «Дозорной башней» — уровень замка + 1 (2…5).
    pub fn guard_squads(&self, t: &SimTables, province: ProvinceId) -> usize {
        self.province(province).map_or(0, |p| {
            if p.town.has_id(t, "town watch") {
                p.town.castle_level().max(1) as usize + 1
            } else {
                1
            }
        })
    }

    /// Бойцов стражи замка: отряды [`Self::guard_squads`] в полном составе (`x:586c40` пополняет их).
    pub fn town_guard(&self, t: &SimTables, province: ProvinceId) -> i64 {
        let size = (t.army.unit("castle guard")).map_or(0, |u| t.army.def(u).size as i64);
        self.guard_squads(t, province) as i64 * size
    }

    pub fn has_walls(&self, t: &SimTables, province: ProvinceId) -> bool {
        self.province(province)
            .is_some_and(|p| WALLS.iter().any(|w| p.town.has_id(t, w)))
    }

    // -----------------------------------------------------------------------------------------
    // наёмники
    // -----------------------------------------------------------------------------------------

    /// Цена отряда наёмников: только золото, `MERC_PRICE` % цены своего за наличных бойцов.
    pub fn merc_price(&self, t: &SimTables, s: &Squad) -> i64 {
        let d = t.army.def(s.unit);
        d.gold * s.men as i64 / d.size.max(1) as i64 * self.armies.rules.merc_price_pct / 100
    }

    /// Маршал нанимает отряд лагеря наёмников, у которого стоит (без еды и жителей).
    pub fn hire_mercenary(
        &mut self,
        t: &SimTables,
        army: ArmyId,
        camp: CampId,
        squad: usize,
    ) -> Result<i64, ArmyError> {
        let a = self.armies.get(army).ok_or(ArmyError::NoArmy)?;
        let k = a.owner.ok_or(ArmyError::NotOwner)?;
        if a.marshal.is_none() {
            return Err(ArmyError::NotMarshal);
        }
        let c = self.armies.camp(camp).ok_or(ArmyError::NoArmy)?;
        if c.province != a.province && dist_mpx(c.pos, a.pos) > t.army.c.plunder_radius * MPX {
            return Err(ArmyError::NotHere);
        }
        if a.is_marching() || a.in_battle().is_some() {
            return Err(ArmyError::Busy);
        }
        if a.squads.len() >= ARMY_SQUADS {
            return Err(ArmyError::ArmyFull);
        }
        let s = c.squads.get(squad).ok_or(ArmyError::NoSquad)?;
        let price = self.merc_price(t, s);
        if self.kingdoms[k].treasury.gold < price {
            return Err(ArmyError::NoGold { need: price });
        }
        self.kingdoms[k].treasury.gold -= price;
        let ci = self.armies.camps.iter().position(|c| c.id == camp).unwrap();
        let s = self.armies.camps[ci].squads.remove(squad);
        self.armies.armies.get_mut(&army).unwrap().squads.push(s);
        if self.armies.camps[ci].squads.is_empty() {
            self.armies.camps.remove(ci);
            self.events.push(ev(ArmyEvent::CampGone { camp }));
        }
        Ok(price)
    }

    pub(super) fn add_camp(
        &mut self,
        province: ProvinceId,
        pos: [i64; 2],
        squads: Vec<Squad>,
    ) -> CampId {
        self.armies.next_camp += 1;
        let id = self.armies.next_camp;
        let until_ms = self.armies.time_ms + self.armies.rules.merc_lifetime_ms;
        self.armies.camps.push(MercCamp {
            id,
            province,
            pos,
            squads,
            until_ms,
        });
        self.events
            .push(ev(ArmyEvent::CampAppeared { camp: id, province }));
        id
    }

    // -----------------------------------------------------------------------------------------
    // враждебность и проходимость
    // -----------------------------------------------------------------------------------------

    /// Враги ли армии: державы в войне; бунтовщики — против своей державы.
    pub fn hostile(&self, a: &Army, b: &Army) -> bool {
        match (a.owner, b.owner) {
            (Some(x), Some(y)) => x != y && self.at_war(x, y),
            (Some(x), None) => b.rebel.is_some_and(|r| r.against == x),
            (None, Some(y)) => a.rebel.is_some_and(|r| r.against == y),
            (None, None) => false,
        }
    }

    /// Враждебна ли держава `k` провинции `p` (можно грабить, штурмовать).
    pub fn hostile_province(
        &self,
        owner: Option<usize>,
        rebel: Option<RebelTag>,
        p: ProvinceId,
    ) -> bool {
        let Some(o) = self.province(p).and_then(|x| x.owner) else {
            return false;
        };
        match owner {
            Some(k) => k != o && self.at_war(k, o),
            None => rebel.is_some_and(|r| r.against == o),
        }
    }

    /// Можно ли армии державы входить в провинцию: своя, ничья, вассал/сюзерен, враг.
    pub fn passable(&self, owner: Option<usize>, p: ProvinceId) -> bool {
        let Some(k) = owner else { return true };
        let Some(o) = self.province(p).and_then(|x| x.owner) else {
            return true;
        };
        o == k
            || self.at_war(k, o)
            || self.kingdoms[o].suzerain == Some(k)
            || self.kingdoms[k].suzerain == Some(o)
    }

    /// Куда может идти армия по приказу. Игрок ходит и по нейтральной земле, как в оригинале (1.05
    /// ведёт армию Москвы через мирную Ливонию); ИИ чужие границы без войны не нарушает.
    fn may_enter(&self, owner: Option<usize>, p: ProvinceId) -> bool {
        (owner.is_some() && owner == self.player) || self.passable(owner, p)
    }

    // -----------------------------------------------------------------------------------------
    // приказы
    // -----------------------------------------------------------------------------------------

    /// Приказ армии (буква / цифра). `target` нужен March / Attack / Siege.
    pub fn order_army(
        &mut self,
        t: &SimTables,
        army: ArmyId,
        order: Order,
        target: Option<Target>,
    ) -> Result<(), ArmyError> {
        match order {
            Order::March | Order::Attack | Order::Siege => {
                let target = target.ok_or(ArmyError::NothingToDo)?;
                let target = match (order, target) {
                    (Order::Siege, Target::Town(p) | Target::Province(p)) => Target::Siege(p),
                    (Order::Attack, Target::Province(p)) => Target::Town(p),
                    (_, x) => x,
                };
                self.march(t, army, target)
            }
            Order::Stop => self.stop_army(army),
            Order::Camp => self.camp_army(army, false),
            Order::Fortify => self.camp_army(army, true),
            Order::BoardShip => self.board_ship(t, army),
            Order::Land => self.land_army(army),
            Order::BuildShip => self.build_ship(army),
        }
    }

    fn army_ready(&self, army: ArmyId) -> Result<&Army, ArmyError> {
        let a = self.armies.get(army).ok_or(ArmyError::NoArmy)?;
        if a.in_battle().is_some() {
            return Err(ArmyError::InBattle);
        }
        Ok(a)
    }

    /// Поход к цели: путь по суше (скалы, море — в обход; для ИИ чужая земля — только на войне);
    /// на море — по воде к рейду или вражескому кораблю (Q32).
    pub fn march(&mut self, _t: &SimTables, army: ArmyId, target: Target) -> Result<(), ArmyError> {
        let hops = self.way_to(army, target)?;
        let a = self.armies.armies.get_mut(&army).unwrap();
        a.path = hops;
        a.target = Some(target);
        a.state = ArmyState::Marching;
        a.fleeing = false;
        a.in_town = false;
        Ok(())
    }

    /// Дорога армии к цели; ошибка — туда нельзя или нет пути.
    pub(crate) fn way_to(&self, army: ArmyId, target: Target) -> Result<Vec<Hop>, ArmyError> {
        let a = self.army_ready(army)?;
        let (owner, rebel) = (a.owner, a.rebel);
        let map = self.army_map.0.clone();
        let (dest, end_pt) = match target {
            Target::Province(p) | Target::Town(p) | Target::Siege(p) | Target::Zone(p, _) => {
                (p, map.camp_of(p))
            }
            Target::Point(p, at) => (p, Some(at)),
            Target::Army(id) => {
                let b = self.armies.get(id).ok_or(ArmyError::NoArmy)?;
                if b.in_town || !self.hostile(a, b) {
                    return Err(ArmyError::NotHostile);
                }
                (b.province, Some(b.pos))
            }
            Target::Quay(p) => (p, map.quay_of(p)),
            Target::Camp(c) => {
                let c = self.armies.camp(c).ok_or(ArmyError::NoArmy)?;
                (c.province, Some(c.pos))
            }
        };
        match target {
            Target::Town(p) | Target::Siege(p) | Target::Zone(p, _)
                if !self.hostile_province(owner, rebel, p) =>
            {
                return Err(ArmyError::NotHostile);
            }
            Target::Zone(p, z)
                if self
                    .province(p)
                    .is_none_or(|x| x.zones.get(z as usize).is_none_or(|z| z.is_ruined())) =>
            {
                return Err(ArmyError::NothingToDo);
            }
            _ => {}
        }
        let end_pt = end_pt.ok_or(ArmyError::NoPath)?;
        if a.at_sea {
            if !map.is_coastal(dest) {
                return Err(ArmyError::NotCoastal);
            }
            // к берегу — на рейд, к чужому кораблю — прямо к нему (Q30)
            let pt = match target {
                Target::Army(_) => end_pt,
                Target::Point(_, at) if self.sea_battle_at(at) => end_pt,
                _ => map.berth_of(dest).unwrap_or(end_pt),
            };
            let way = match &map.water {
                Some(w) => w.sail(a.pos, pt).ok_or(ArmyError::NoPath)?,
                None => vec![pt],
            };
            let last = way.len() - 1;
            Ok((way.into_iter().enumerate())
                .map(|(i, pt)| Hop {
                    to: if i == last { dest } else { a.province },
                    pt,
                    link: LinkKind::Sea,
                })
                .collect())
        } else {
            let field = matches!(target, Target::Point(..) | Target::Quay(_));
            self.land_hops(a, dest, end_pt, field)
        }
    }

    /// Идёт ли в этой точке морской бой: подмога плывёт прямо к нему, а не на рейд (Q34).
    fn sea_battle_at(&self, at: [i64; 2]) -> bool {
        (self.armies.battles.values()).any(|b| b.kind == BattleKind::Sea && b.pos == at)
    }

    /// Путь по суше до точки `end_pt` провинции `dest`: по сетке, а где её нет — от замка к замку.
    fn land_hops(
        &self,
        a: &Army,
        dest: ProvinceId,
        end_pt: [i64; 2],
        field: bool,
    ) -> Result<Vec<Hop>, ArmyError> {
        let map = self.army_map();
        let owner = a.owner;
        let pass = |p: ProvinceId| self.may_enter(owner, p);
        let mine = owner.is_some() && owner == self.player;
        let route = map.land_path(a.province, dest, &pass);
        if let Some(nav) = &map.nav {
            let find = |ok: &dyn Fn(ProvinceId) -> bool| {
                nav.path(a.pos, a.province, end_pt, dest, !field, ok)
            };
            // ИИ ищет в коридоре графа (быстро), игрок — по всей карте
            let found = if mine {
                find(&pass)
            } else {
                route
                    .as_ref()
                    .and_then(|r| find(&|p| r.iter().any(|&(q, _)| q == p)))
            };
            if let Some(hops) = found {
                return Ok(hops);
            }
            if mine {
                return Err(ArmyError::NoPath);
            }
        }
        let route = route.ok_or_else(|| {
            if map.land_path(a.province, dest, &|_| true).is_some() {
                ArmyError::NoPassage
            } else {
                ArmyError::NoPath
            }
        })?;
        let mut hops: Vec<Hop> = route
            .into_iter()
            .filter_map(|(p, link)| map.camp_of(p).map(|pt| Hop { to: p, pt, link }))
            .collect();
        // последняя точка — сама цель (армия, лагерь)
        match hops.last_mut() {
            Some(h) => h.pt = end_pt,
            None => hops.push(Hop {
                to: dest,
                pt: end_pt,
                link: LinkKind::Land,
            }),
        }
        Ok(hops)
    }

    pub fn stop_army(&mut self, army: ArmyId) -> Result<(), ArmyError> {
        self.army_ready(army)?;
        let a = self.armies.armies.get_mut(&army).unwrap();
        a.path.clear();
        a.target = None;
        a.state = ArmyState::Idle;
        Ok(())
    }

    /// Лагерь (C) или укреплённый лагерь (F, нужен Tactics).
    pub fn camp_army(&mut self, army: ArmyId, fortify: bool) -> Result<(), ArmyError> {
        let a = self.army_ready(army)?;
        if a.at_sea {
            return Err(ArmyError::AtSea);
        }
        if fortify && !a.bonus.can_fortify {
            return Err(ArmyError::NeedTactics);
        }
        let now = self.armies.time_ms;
        self.leave_town(army);
        let a = self.armies.armies.get_mut(&army).unwrap();
        a.path.clear();
        a.target = None;
        a.state = if fortify {
            ArmyState::Fortified { since_ms: now }
        } else {
            ArmyState::Camping { since_ms: now }
        };
        Ok(())
    }

    /// Есть ли в провинции где сесть на корабль армии державы `k` (подсказка `army_board_d`: «в любой
    /// гавани или прибрежной деревне»): обжитая прибрежная деревня — чья угодно (`x:55e900`), порт — в своём
    /// городе.
    pub fn has_harbour(&self, t: &SimTables, k: Option<usize>, p: ProvinceId) -> bool {
        self.army_map().is_coastal(p)
            && self.province(p).is_some_and(|x| {
                (x.zones.iter()).any(|z| z.kind == ZoneKind::Harbor && !z.is_ruined())
                    || k.is_some()
                        && x.owner == k
                        && PORTS.iter().any(|b| x.town.has_id(t, b))
            })
    }

    /// На корабль (O): где есть пристань ([`Self::has_harbour`]). Армия идёт к причалу провинции и садится там
    /// (`a_board.s`, Q32); корабль Адмирала — [`Self::build_ship`].
    pub fn board_ship(&mut self, t: &SimTables, army: ArmyId) -> Result<(), ArmyError> {
        let a = self.army_ready(army)?;
        if a.at_sea {
            return Err(ArmyError::AtSea);
        }
        if a.is_marching() {
            return Err(ArmyError::Busy);
        }
        if !self.army_map().is_coastal(a.province) {
            return Err(ArmyError::NotCoastal);
        }
        if !self.has_harbour(t, a.owner, a.province) {
            return Err(ArmyError::NeedPort);
        }
        let (p, pos) = (a.province, a.pos);
        let quay = self.army_map().quay.get(p as usize).copied().flatten();
        if quay.is_some_and(|q| dist_mpx(q, pos) > QUAY_PX * MPX) {
            return self.march(t, army, Target::Quay(p));
        }
        self.embark(army, None);
        Ok(())
    }

    /// Корабль стоит на рейде своей провинции.
    pub(super) fn at_berth(&self, army: ArmyId) -> bool {
        self.armies.get(army).is_some_and(|a| {
            let berth = self.army_map().berth_of(a.province);
            a.at_sea && berth.is_none_or(|b| dist_mpx(b, a.pos) <= 2 * QUAY_PX * MPX)
        })
    }

    /// Армия на корабле: он встаёт в точке `at`, а без неё — на рейде провинции (Q30).
    fn embark(&mut self, army: ArmyId, at: Option<[i64; 2]>) {
        let Some(a) = self.armies.get(army) else {
            return;
        };
        let at = at.or_else(|| self.army_map().berth_of(a.province));
        let a = self.armies.armies.get_mut(&army).unwrap();
        a.pos = at.unwrap_or(a.pos);
        a.at_sea = true;
        a.in_town = false;
        a.state = ArmyState::Idle;
        a.target = None;
        if a.owner.is_some() && a.owner != self.player {
            self.ai.stats.boardings += 1;
        }
        self.events.push(ev(ArmyEvent::Embarked { army }));
    }

    /// Высадка (N): с рейда — на причал провинции, посреди пути — на ближайший берег (Q32), а в открытом море
    /// негде.
    pub fn land_army(&mut self, army: ArmyId) -> Result<(), ArmyError> {
        let a = self.army_ready(army)?;
        if !a.at_sea {
            return Err(ArmyError::NotAtSea);
        }
        if a.is_marching() {
            return Err(ArmyError::Busy);
        }
        let map = self.army_map();
        let (mut p, mut to) = (a.province, map.quay_of(a.province));
        if let Some(nav) = &map.nav
            && !self.at_berth(army)
        {
            let (q, pt) = nav.nearest_land(a.pos).ok_or(ArmyError::NotCoastal)?;
            (p, to) = (q.unwrap_or(p), Some(pt));
        }
        let a = self.armies.armies.get_mut(&army).unwrap();
        a.pos = to.unwrap_or(a.pos);
        a.province = p;
        a.at_sea = false;
        a.state = ArmyState::Idle;
        self.events
            .push(ev(ArmyEvent::Landed { army, province: p }));
        Ok(())
    }

    /// Где встал бы корабль, который армия построит (U): вода у лагеря Адмирала (`x:5620a0`, приказ 0x4e, Q36).
    pub fn ship_site(&self, army: ArmyId) -> Result<[i64; 2], ArmyError> {
        let a = self.army_ready(army)?;
        if !a.bonus.can_build_ships {
            return Err(ArmyError::NeedAdmiral);
        }
        if a.at_sea {
            return Err(ArmyError::AtSea);
        }
        if !matches!(
            a.state,
            ArmyState::Camping { .. } | ArmyState::Fortified { .. }
        ) {
            return Err(ArmyError::NeedCamp);
        }
        self.army_map()
            .water_near(a.pos, a.province, SHIP_WATER_PX)
            .ok_or(ArmyError::NoWater)
    }

    /// Строить корабль (U): армия сразу на нём, на ближайшей воде (`a_board.s` без цели, `x:56a250`). Времени
    /// постройка не занимает, и на берегу корабль не остаётся.
    pub fn build_ship(&mut self, army: ArmyId) -> Result<(), ArmyError> {
        let at = self.ship_site(army)?;
        self.armies.armies.get_mut(&army).unwrap().path.clear();
        self.events.push(ev(ArmyEvent::ShipBuilt { army }));
        self.embark(army, Some(at));
        Ok(())
    }

    // -----------------------------------------------------------------------------------------
    // бунтовщики (Q18)
    // -----------------------------------------------------------------------------------------

    /// Армия без маршала и державы (бунтовщики, лоялисты): `squads` отрядов из местного списка
    /// провинции (Q18: 3/5/7/9 по риску мятежа — `happiness::rebel_squads`).
    pub fn spawn_rebel_army(
        &mut self,
        t: &SimTables,
        province: ProvinceId,
        squads: u32,
        tag: RebelTag,
    ) -> Option<ArmyId> {
        let p = self.province(province)?;
        let at = &t.army;
        let pool: Vec<UnitId> = at
            .local_list(&p.key)
            .into_iter()
            .filter(|&u| at.def(u).recruitable && !at.def(u).siege)
            .collect();
        let pool = if pool.is_empty() {
            vec![at.unit("militia")?]
        } else {
            pool
        };
        let mut rng = SimRng::stream(
            self.seed,
            Stream::Armies,
            (province as u64) << 32 | self.armies.next_army as u64,
        );
        let list: Vec<Squad> = (0..squads.min(ARMY_SQUADS as u32))
            .map(|_| Squad::full(at, pool[rng.below(pool.len() as u64) as usize]))
            .collect();
        Some(self.spawn_army(t, None, Some(tag), None, province, list))
    }

    // -----------------------------------------------------------------------------------------
    // бой: точки входа (Q15–Q17)
    // -----------------------------------------------------------------------------------------

    /// Запрос боя: армии сторон, тип, провинция (местность — из графа). Армии встают в бой.
    pub fn request_battle(
        &mut self,
        t: &SimTables,
        kind: BattleKind,
        province: ProvinceId,
        attackers: Vec<ArmyId>,
        defenders: Vec<ArmyId>,
    ) -> Result<BattleId, ArmyError> {
        let first = attackers
            .first()
            .and_then(|&a| self.armies.get(a))
            .ok_or(ArmyError::NoArmy)?;
        let pos = first.pos;
        // мятежники держав не держат: сторона без державы (`None`), как у защитника-мятежника ниже.
        // `rebel.against` здесь давал стороне мятежников державу их цели — игрока, — и табличка
        // исхода читала сторону мятежников как державу игрока («Поражение» при «Победил: Франция»)
        let attacker_kingdom = first.owner;
        let plunder_bonus = first.bonus.plunder_speed_pct;
        let defender_kingdom = match defenders.first().and_then(|&d| self.armies.get(d)) {
            Some(d) => d.owner,
            None => self.province(province).and_then(|p| p.owner),
        };
        let town = matches!(kind, BattleKind::TownAssault | BattleKind::Siege);
        self.armies.next_battle += 1;
        let id = self.armies.next_battle;
        let now = self.armies.time_ms;
        let siege = (kind == BattleKind::Siege).then(|| {
            let food: i64 = self.province(province).map_or(0, |p| p.town.food)
                + defenders
                    .iter()
                    .filter_map(|d| self.armies.get(*d))
                    .map(Army::food)
                    .sum::<i64>();
            SiegeState {
                supply: food * 100,
                step: 0,
                acc_ms: 0,
                starving: false,
            }
        });
        let ends_ms = (kind == BattleKind::Plunder && defenders.is_empty())
            .then(|| now + t.army.c.plunder_time_ms * 100 / (100 + plunder_bonus.max(0)) as u64);
        // ночь и погода (Q16): бросок от зерна боя — ночь 20 %, дождь 15 %, снег в горах 10 %
        let (night, weather) = {
            let mut rng = SimRng::stream(self.seed, Stream::BattleView, id as u64);
            let r = &self.combat.rules;
            let night = rng.chance_pct(r.night_pct as i64);
            let weather = if self.army_map().terrain_of(province) == Terrain::Mountains
                && rng.chance_pct(r.snow_pct as i64)
            {
                Weather::Snow
            } else if rng.chance_pct(r.rain_pct as i64) {
                Weather::Rain
            } else {
                Weather::Clear
            };
            (night, weather)
        };
        let battle = Battle {
            id,
            kind,
            province,
            pos,
            terrain: self.army_map().terrain_of(province),
            night,
            weather,
            attackers: attackers.clone(),
            defenders: defenders.clone(),
            attacker_kingdom,
            defender_kingdom,
            garrison: town,
            town_guard: if kind == BattleKind::TownAssault {
                self.town_guard(t, province)
            } else {
                0
            },
            zone: None,
            started_ms: now,
            ends_ms,
            siege,
        };
        self.armies.battles.insert(id, battle);
        for a in attackers.iter().chain(&defenders) {
            if let Some(a) = self.armies.armies.get_mut(a) {
                a.state = ArmyState::InBattle(id);
                a.path.clear();
            }
        }
        // Q17: осадные работы (стены, ворота, машины) у осады и штурма города
        self.siege_open(t, id);
        if let Some(b) = self.armies.battles.get_mut(&id)
            && b.siege.is_some()
        {
            let step = self.siege_step(t, id);
            self.armies
                .battles
                .get_mut(&id)
                .unwrap()
                .siege
                .as_mut()
                .unwrap()
                .step = step;
        }
        if let Some(b) = self.armies.battles.get(&id).cloned() {
            self.dipl_battle_started(t, &b);
        }
        self.events.push(ev(ArmyEvent::BattleStarted {
            battle: id,
            kind,
            province,
        }));
        Ok(id)
    }

    /// Подкрепление: армия вступает в идущий бой на стороне `side`.
    pub fn reinforce(
        &mut self,
        battle: BattleId,
        army: ArmyId,
        side: Side,
    ) -> Result<(), ArmyError> {
        self.army_ready(army)?;
        self.leave_town(army);
        let b = self
            .armies
            .battles
            .get_mut(&battle)
            .ok_or(ArmyError::NoBattle)?;
        match side {
            Side::Attacker => b.attackers.push(army),
            Side::Defender => b.defenders.push(army),
        }
        let a = self.armies.armies.get_mut(&army).unwrap();
        a.state = ArmyState::InBattle(battle);
        a.path.clear();
        Ok(())
    }

    /// Отступление из боя: армия выходит и идёт к ближайшей своей провинции. Сторона без армий
    /// и без гарнизона проигрывает.
    pub fn retreat(&mut self, t: &SimTables, army: ArmyId) -> Result<(), ArmyError> {
        let a = self.armies.get(army).ok_or(ArmyError::NoArmy)?;
        let bid = a.in_battle().ok_or(ArmyError::NoBattle)?;
        let b = self
            .armies
            .battles
            .get_mut(&bid)
            .ok_or(ArmyError::NoBattle)?;
        b.attackers.retain(|&x| x != army);
        b.defenders.retain(|&x| x != army);
        let (att_empty, def_empty, garrison) =
            (b.attackers.is_empty(), b.defenders.is_empty(), b.garrison);
        self.armies.armies.get_mut(&army).unwrap().state = ArmyState::Idle;
        self.fall_back(t, army);
        if att_empty {
            self.finish_battle(t, bid, Side::Defender, &[])?;
        } else if def_empty && !garrison {
            self.finish_battle(t, bid, Side::Attacker, &[])?;
        }
        Ok(())
    }

    /// Куда уходит армия после поражения или отступления (`x:56bc70`): в свой город, если он в этой провинции
    /// ближе [`HOME_REACH`] и место гостя свободно, иначе [`FLEE_DIST`] прочь от ближайшего врага. На море —
    /// остаётся, где была.
    fn fall_back(&mut self, t: &SimTables, army: ArmyId) {
        let Some(a) = self.armies.get(army) else {
            return;
        };
        if a.at_sea {
            return;
        }
        let (from, start) = (a.pos, a.province);
        let map = self.army_map.0.clone();
        let home = a.owner.is_some()
            && self.province(start).and_then(|p| p.owner) == a.owner
            && self.town_visitor(start).is_none()
            && (map.camp_of(start)).is_some_and(|c| dist_mpx(c, from) < HOME_REACH * MPX);
        if home && self.march(t, army, Target::Province(start)).is_ok() {
            self.armies.armies.get_mut(&army).unwrap().fleeing = true;
            return;
        }
        let a = self.armies.get(army).unwrap();
        let foe = (self.armies.armies.values())
            .filter(|b| b.id != army && !b.at_sea && !b.in_town && self.hostile(a, b))
            .map(|b| (dist_mpx(b.pos, from), b.pos))
            .filter(|x| x.0 <= FLEE_SIGHT * MPX)
            .min();
        // от врага, а если его не видно — назад по своему следу
        let away = match foe {
            Some((d, p)) if d > 0 => [from[0] - p[0], from[1] - p[1]],
            _ if dist_mpx(a.heading, [0, 0]) > 0 => [-a.heading[0], -a.heading[1]],
            _ => [0, MPX],
        };
        let len = dist_mpx(away, [0, 0]).max(1);
        let to = [0, 1].map(|i| from[i] + away[i] * (FLEE_DIST * MPX) / len);
        let hops = match &map.nav {
            Some(nav) => (nav.nearest_land(to))
                .and_then(|(p, to)| nav.path(from, start, to, p.unwrap_or(start), false, &|_| true)),
            None => Some(vec![Hop {
                to: start,
                pt: to,
                link: LinkKind::Land,
            }]),
        };
        let Some(hops) = hops else { return };
        let a = self.armies.armies.get_mut(&army).unwrap();
        a.path = hops;
        a.target = None;
        a.state = ArmyState::Marching;
        a.in_town = false;
        a.fleeing = true;
    }

    /// Шаг осады защитника (exe-notes §13): `SiegeSpeed` / 2 = 25; наместник 5★ → × 100 / 200;
    /// Снабженец осаждающего × (100 + b) / 100, защитника × 100 / (100 + b); «Великая крепость» ×
    /// 100 / 130. Q17 владеет самой гонкой.
    pub fn siege_step(&self, t: &SimTables, battle: BattleId) -> i64 {
        let Some(b) = self.armies.battles.get(&battle) else {
            return 0;
        };
        let c = &t.army.c;
        let mut s = c.siege_speed / 2 * 1000;
        if let Some(p) = self.province(b.province)
            && let (Some(o), Some(g)) = (p.owner, p.governor)
            && self.kingdoms[o].court.get(g).is_some_and(|kn| kn.stars > 4)
        {
            s = s * 100 / c.farmer5_siege_time.max(1);
        }
        let logi = |ids: &[ArmyId]| {
            ids.iter()
                .filter_map(|a| self.armies.get(*a))
                .map(|a| a.bonus.food_use_cut_pct)
                .max()
                .unwrap_or(0)
        };
        s = s * (100 + logi(&b.attackers)) / 100;
        s = s * 100 / (100 + logi(&b.defenders));
        if let Some(o) = b.defender_kingdom
            && self.kingdoms[o].advantages.has(Advantage::GreatFortress)
        {
            let pct = t
                .advantage(Advantage::GreatFortress)
                .params
                .first()
                .copied()
                .unwrap_or(130)
                .max(100);
            s = s * 100 / pct;
        }
        (s / 1000).max(1)
    }

    /// Заглушка авторасчёта (до Q15): сила стороны = Σ бойцов × (CTK + защита); победила большая
    /// (ничья — защитник). Проигравшие армии гибнут, победители теряют треть силы противника
    /// поровну по отрядам. Маршалы проигравших возвращаются ко двору.
    pub fn stub_resolve(&mut self, t: &SimTables, battle: BattleId) -> Result<Side, ArmyError> {
        let b = self
            .armies
            .battles
            .get(&battle)
            .ok_or(ArmyError::NoBattle)?
            .clone();
        let at = &t.army;
        let power = |s: &Squad| {
            let d = at.def(s.unit);
            s.men as i64 * (d.ctk_melee.max(d.ctk_ranged) + d.defence).max(1)
        };
        let army_power = |id: &ArmyId| -> i64 {
            self.armies.get(*id).map_or(0, |a| {
                a.squads.iter().map(power).sum::<i64>()
                    + a.guard as i64 * (at.def(at.guard).ctk_melee + at.def(at.guard).defence)
            })
        };
        let att: i64 = b.attackers.iter().map(army_power).sum();
        let mut def: i64 = b.defenders.iter().map(army_power).sum();
        if b.garrison {
            def += self
                .armies
                .garrison(b.province)
                .map_or(0, |g| g.squads.iter().map(power).sum())
                + b.town_guard * 120;
        }
        let winner = if att > def {
            Side::Attacker
        } else {
            Side::Defender
        };
        let (win_ids, lose_ids, win_p, lose_p) = match winner {
            Side::Attacker => (&b.attackers, &b.defenders, att, def),
            Side::Defender => (&b.defenders, &b.attackers, def, att),
        };
        // потери победителя: доля lose/(3·win) от каждого отряда
        let cut = |men: u32| -> u32 {
            (men as i64 - men as i64 * lose_p / (3 * win_p.max(1))).max(1) as u32
        };
        for id in win_ids {
            if let Some(a) = self.armies.armies.get_mut(id) {
                for s in &mut a.squads {
                    s.men = cut(s.men);
                }
            }
        }
        if winner == Side::Defender && b.garrison {
            let pi = b.province as usize - 1;
            for s in &mut self.armies.garrisons[pi].squads {
                s.men = cut(s.men);
            }
        }
        for id in lose_ids {
            if let Some(a) = self.armies.armies.get_mut(id) {
                a.squads.clear();
                a.engines.clear();
                a.guard = 0;
            }
        }
        if winner == Side::Attacker && b.garrison {
            self.armies.garrisons[b.province as usize - 1]
                .squads
                .clear();
        }
        self.finish_battle(t, battle, winner, &[])?;
        Ok(winner)
    }

    /// Закрыть бой (Q15 решил исход, потери уже вычтены из отрядов): судьбы маршалов (`Fate`),
    /// грабёж зоны, взятие города, настроение провинции, армии без бойцов распущены, проигравшие
    /// отходят. Армии без маршала (погиб, в плену) станут лагерями наёмников на ближайшем шаге.
    pub fn finish_battle(
        &mut self,
        t: &SimTables,
        battle: BattleId,
        winner: Side,
        fates: &[(ArmyId, Fate)],
    ) -> Result<(), ArmyError> {
        self.settle_hold(battle);
        let b = self
            .armies
            .battles
            .remove(&battle)
            .ok_or(ArmyError::NoBattle)?;
        // Q35: счёт войны — до того, как погибших и пленных уберут с карты
        self.dipl_battle_ended(t, &b, winner);
        let (win_ids, lose_ids) = match winner {
            Side::Attacker => (&b.attackers, &b.defenders),
            Side::Defender => (&b.defenders, &b.attackers),
        };
        let gone: Vec<ArmyId> = (self.combat.leaving)
            .extract_if(.., |x| x.1 == battle)
            .map(|x| x.0)
            .collect();
        let win_kingdom = match winner {
            Side::Attacker => b.attacker_kingdom,
            Side::Defender => b.defender_kingdom,
        };
        for &(id, fate) in fates {
            let Some(a) = self.armies.get(id) else {
                continue;
            };
            let (Some(k), Some(m)) = (a.owner, a.marshal) else {
                continue;
            };
            match fate {
                Fate::Survives => {}
                Fate::Killed => {
                    self.knight_killed(t, k, m, DeathCause::Battle);
                }
                Fate::Captured => match win_kingdom {
                    Some(by) if by != k => {
                        self.capture_knight(t, k, m, by);
                    }
                    _ => {
                        self.knight_killed(t, k, m, DeathCause::Battle);
                    }
                },
            }
        }
        for id in b.attackers.iter().chain(&b.defenders) {
            if let Some(a) = self.armies.armies.get_mut(id) {
                a.state = ArmyState::Idle;
                a.target = None;
            }
        }
        let attacker_won = winner == Side::Attacker;
        match b.kind {
            BattleKind::Plunder if attacker_won => {
                if let Some(z) = b.zone {
                    self.plunder_zone(t, b.province, z, b.attackers.first().copied());
                }
            }
            BattleKind::TownAssault | BattleKind::Siege if attacker_won => {
                if let Some(k) = b.attacker_kingdom
                    && b.attackers
                        .iter()
                        .any(|a| self.armies.get(*a).is_some_and(|x| x.owner == Some(k)))
                {
                    self.armies.garrisons[b.province as usize - 1]
                        .squads
                        .clear();
                    let _ = self.conquer(t, b.province, k);
                } else if let Some(id) = b.attackers.iter().copied().find(|&a| {
                    self.armies
                        .get(a)
                        .is_some_and(|x| x.rebel.is_some_and(|r| r.famous))
                }) {
                    // Q18 (отчёт 556): знаменитый мятежник, взявший город, основывает государство
                    // с именем этой провинции
                    let _ = self.found_rebel_kingdom(t, b.province, id);
                }
            }
            _ => {}
        }
        // Q18: опыт бунтовщикам за бой (поле 100, осада 100, штурм 100, лагерь/крепость 100,
        // переправа 50, грабёж 50 — `rconst Exp*`)
        self.rebel_battle_xp(t, &b);
        // настроение провинции: победа или поражение её владельца
        if let Some(o) = self.province(b.province).and_then(|p| p.owner) {
            let owner_side = if b.defender_kingdom == Some(o) {
                Some(Side::Defender)
            } else if b.attacker_kingdom == Some(o) {
                Some(Side::Attacker)
            } else {
                None
            };
            if let Some(s) = owner_side
                && b.kind != BattleKind::Plunder
            {
                let _ = self.battle(t, b.province, s == winner);
            }
        }
        // пустые армии распущены
        let empty: Vec<ArmyId> = b
            .attackers
            .iter()
            .chain(&b.defenders)
            .copied()
            .filter(|id| self.armies.get(*id).is_some_and(|a| a.men() == 0))
            .collect();
        for id in empty {
            self.armies.armies.remove(&id);
            self.events.push(ev(ArmyEvent::Disbanded { army: id }));
            // Q18: разгромленный бунтовщик — запись учёта уходит, в провинции пауза 5 минут
            self.rebels_kill_army(t, id);
        }
        // уходят проигравшие и те, кто отступил раньше, чем свои победили
        for &id in lose_ids.iter().chain(win_ids.iter().filter(|a| gone.contains(a))) {
            if self.armies.get(id).is_some() {
                self.fall_back(t, id);
            }
        }
        // Q17: работы у стен сняты, взятый город — «взятие власти»
        self.siege_closed(&b, winner);
        self.events.push(ev(ArmyEvent::BattleEnded {
            battle,
            winner,
            province: b.province,
        }));
        Ok(())
    }

    /// Разграбленная зона разорена (`zones::Zone::ruin`), добыча Грабителя в казну, обоз полон (флаг
    /// `PLUNDER_ZONE`), «грабёж» в настроение провинции.
    fn plunder_zone(&mut self, t: &SimTables, province: ProvinceId, zone: u16, by: Option<ArmyId>) {
        let pi = province as usize - 1;
        if let Some(z) = self.provinces[pi].zones.get_mut(zone as usize) {
            z.ruin();
        }
        let mut gold = 0;
        let mut owner = None;
        if let Some(a) = by.and_then(|id| self.armies.armies.get_mut(&id)) {
            gold = a.bonus.plunder_gold;
            owner = a.owner;
            if self.armies.rules.plunder_fills_wagon {
                a.food_milli = t.army.c.max_food * 1000;
                a.hungry = false;
            }
        }
        if let Some(k) = owner {
            self.kingdoms[k].treasury.gold += gold;
        }
        // Q18: сожжение зоны — 50 опыта бунтовщику (`rconst ExpBurn`)
        if let Some(id) = by
            && self.armies.get(id).is_some_and(|a| a.rebel.is_some())
        {
            self.rebels_gain_xp_for_army(t, id, t.rebels.exp_burn);
        }
        let _ = self.plunder(t, province);
        self.events.push(ev(ArmyEvent::ZonePlundered {
            province,
            zone,
            by: owner,
            gold,
        }));
    }

    // -----------------------------------------------------------------------------------------
    // время
    // -----------------------------------------------------------------------------------------

    /// Шаги армий до игрового времени `until_ms` (кратно [`ARMY_STEP_MS`]).
    pub(crate) fn armies_step_to(&mut self, t: &SimTables, until_ms: u64) {
        if self.armies.armies.is_empty()
            && self.armies.camps.is_empty()
            && self.armies.battles.is_empty()
            && self.army_map().is_empty()
        {
            // нечему шагать — время всё равно идёт, чтобы шаг не зависел от того, когда появилась карта
            self.armies.time_ms = self
                .armies
                .time_ms
                .max(until_ms / ARMY_STEP_MS * ARMY_STEP_MS);
            return;
        }
        while self.armies.time_ms + ARMY_STEP_MS <= until_ms {
            self.armies.time_ms += ARMY_STEP_MS;
            self.army_step(t);
        }
    }

    /// Один шаг армий: маршалы, движение, встречи, обоз, корабли, бои, наёмники.
    fn army_step(&mut self, t: &SimTables) {
        self.prune_orphans();
        // город сменил хозяина — гость за воротами
        let out: Vec<ArmyId> = self
            .armies
            .armies
            .values()
            .filter(|a| a.in_town && a.in_battle().is_none())
            .filter(|a| self.province(a.province).and_then(|p| p.owner) != a.owner)
            .map(|a| a.id)
            .collect();
        for id in out {
            self.leave_town(id);
        }
        let ids: Vec<ArmyId> = self.armies.armies.keys().copied().collect();
        for id in ids {
            self.move_army(t, id);
            self.feed_army(t, id);
            if let Some(a) = self.armies.armies.get_mut(&id)
                && matches!(a.state, ArmyState::BuildingShip { .. })
            {
                a.state = ArmyState::Idle;
            }
        }
        self.meetings(t);
        self.battles_step(t);
        self.camps_step(t);
    }

    /// Армия без маршала (погиб, в плену, ушёл со двора, стал не маршалом) — лагерь наёмников.
    fn prune_orphans(&mut self) {
        let orphans: Vec<ArmyId> = self
            .armies
            .armies
            .values()
            .filter(|a| a.in_battle().is_none())
            .filter(|a| match (a.owner, a.marshal) {
                (Some(k), Some(m)) => self.kingdoms[k].court.get(m).is_none_or(|kn| {
                    kn.profession != Profession::Marshal || kn.task != Task::Court
                }),
                (Some(_), None) => true,
                _ => false,
            })
            .map(|a| a.id)
            .collect();
        for id in orphans {
            let a = self.armies.armies.remove(&id).unwrap();
            let camp = (!a.squads.is_empty() && !a.at_sea)
                .then(|| self.add_camp(a.province, a.pos, a.squads.clone()));
            self.events.push(ev(ArmyEvent::Orphaned { army: id, camp }));
        }
    }

    fn move_army(&mut self, t: &SimTables, id: ArmyId) {
        let rules = self.armies.rules.clone();
        let Some(a) = self.armies.armies.get_mut(&id) else {
            return;
        };
        if !a.is_marching() {
            return;
        }
        let mut budget = a.map_speed(&t.army, &rules) * MPX * ARMY_STEP_MS as i64 / 1000;
        // (провинция, переправа, событие «пришли»: новая провинция или конец пути)
        let mut arrived: Vec<(ProvinceId, LinkKind, bool)> = Vec::new();
        while budget > 0 && !a.path.is_empty() {
            let h = a.path[0];
            let d = dist_mpx(a.pos, h.pt);
            if d <= budget {
                budget -= d;
                if d > 0 {
                    a.heading = [h.pt[0] - a.pos[0], h.pt[1] - a.pos[1]];
                }
                a.pos = h.pt;
                let entered = a.province != h.to;
                a.province = h.to;
                a.path.remove(0);
                arrived.push((h.to, h.link, entered || a.path.is_empty()));
            } else {
                let (dx, dy) = (h.pt[0] - a.pos[0], h.pt[1] - a.pos[1]);
                a.pos[0] += dx * budget / d.max(1);
                a.pos[1] += dy * budget / d.max(1);
                a.heading = [dx, dy];
                budget = 0;
            }
        }
        let done = a.path.is_empty();
        let target = a.target;
        let fleeing = a.fleeing;
        if done {
            a.state = ArmyState::Idle;
            a.fleeing = false;
        }
        for &(p, link, news) in &arrived {
            if news {
                self.events.push(ev(ArmyEvent::Arrived {
                    army: id,
                    province: p,
                }));
            }
            // враг там, куда пришли: бой (на переправе — River Cross); бегущие боя не ищут
            if !fleeing && self.engage_at(t, id, p, link) {
                return;
            }
        }
        if done && let Some(target) = target {
            self.arrive_target(t, id, target);
        }
    }

    /// Враждебная армия у точки прихода — бой. Возвращает, начался ли бой.
    fn engage_at(&mut self, t: &SimTables, id: ArmyId, p: ProvinceId, link: LinkKind) -> bool {
        let Some(a) = self.armies.get(id) else {
            return false;
        };
        let r = self.armies.rules.meet_radius * MPX;
        let enemy = self
            .armies
            .armies
            .values()
            .filter(|b| b.id != id && b.province == p && b.in_battle().is_none() && !b.in_town)
            .filter(|b| b.at_sea == a.at_sea && self.hostile(a, b))
            .filter(|b| !b.is_fleeing() || self.may_catch(a, b))
            .filter(|b| dist_mpx(a.pos, b.pos) <= r * 2)
            .map(|b| (b.id, b.state))
            .next();
        let Some((e, state)) = enemy else {
            return false;
        };
        let kind = if a.at_sea {
            BattleKind::Sea
        } else {
            match state {
                ArmyState::Camping { .. } => BattleKind::CampAssault,
                ArmyState::Fortified { .. } => BattleKind::FortifiedCampAssault,
                _ if link == LinkKind::River => BattleKind::RiverCross,
                _ => BattleKind::OpenField,
            }
        };
        self.request_battle(t, kind, p, vec![id], vec![e]).is_ok()
    }

    /// Цель похода достигнута: штурм, осада, грабёж, лагерь, погоня.
    fn arrive_target(&mut self, t: &SimTables, id: ArmyId, target: Target) {
        let Some(a) = self.armies.get(id) else { return };
        let (owner, rebel, pos) = (a.owner, a.rebel, a.pos);
        let r = self.armies.rules.meet_radius * MPX;
        // `inside` — с гостем города: за стенами он защищает город, а не зоны
        let defenders_at = |w: &SimWorld, p: ProvinceId, inside: bool| -> Vec<ArmyId> {
            let Some(o) = w.province(p).and_then(|x| x.owner) else {
                return Vec::new();
            };
            w.armies
                .armies
                .values()
                .filter(|b| b.owner == Some(o) && b.province == p && !b.at_sea)
                .filter(|b| b.in_battle().is_none() && !b.is_marching())
                .filter(|b| inside || !b.in_town)
                .filter(|b| dist_mpx(b.pos, pos) <= r * 3)
                .map(|b| b.id)
                .collect()
        };
        match target {
            Target::Town(p) if self.hostile_province(owner, rebel, p) => {
                let d = defenders_at(self, p, true);
                let _ = self.request_battle(t, BattleKind::TownAssault, p, vec![id], d);
            }
            Target::Siege(p) if self.hostile_province(owner, rebel, p) => {
                let d = defenders_at(self, p, true);
                let kind = if self.has_walls(t, p) {
                    BattleKind::Siege
                } else {
                    BattleKind::TownAssault
                };
                let _ = self.request_battle(t, kind, p, vec![id], d);
            }
            Target::Zone(p, z) if self.hostile_province(owner, rebel, p) => {
                let d = defenders_at(self, p, false);
                if let Ok(b) = self.request_battle(t, BattleKind::Plunder, p, vec![id], d) {
                    self.armies.battles.get_mut(&b).unwrap().zone = Some(z);
                }
            }
            Target::Quay(p) => {
                if let Some(a) = self.armies.armies.get_mut(&id) {
                    a.target = None;
                }
                // деревню могли разорить, пока шли
                if self.has_harbour(t, owner, p) {
                    self.embark(id, None);
                }
            }
            // свой город — войти (`a_deploy.s`)
            Target::Province(_) if self.enter_town(id) => {}
            Target::Army(e) => {
                // погоня: если враг ушёл — идём за ним
                if let Some(b) = self.armies.get(e)
                    && b.in_battle().is_none()
                    && !b.in_town
                    && dist_mpx(b.pos, pos) > r
                {
                    let _ = self.march(t, id, Target::Army(e));
                }
            }
            _ => {
                if let Some(a) = self.armies.armies.get_mut(&id) {
                    a.target = None;
                }
            }
        }
    }

    /// Напасть на бегущую армию можно только приказом «атаковать» её, на бегущую армию игрока — нельзя (Q32).
    fn may_catch(&self, a: &Army, b: &Army) -> bool {
        a.target == Some(Target::Army(b.id)) && (b.owner.is_none() || b.owner != self.player)
    }

    /// Встречи в пути: враждебные армии ближе `MEET_RADIUS` — бой (в поле или морской).
    fn meetings(&mut self, t: &SimTables) {
        let r = self.armies.rules.meet_radius * MPX;
        let free: Vec<&Army> = self
            .armies
            .armies
            .values()
            .filter(|a| a.in_battle().is_none() && !a.in_town)
            .collect();
        let mut pairs = Vec::new();
        for (i, a) in free.iter().enumerate() {
            for b in &free[i + 1..] {
                if a.at_sea == b.at_sea
                    && (a.is_marching() || b.is_marching())
                    && self.hostile(a, b)
                    && dist_mpx(a.pos, b.pos) <= r
                {
                    let over = |x: &Army| {
                        x.is_marching()
                            && a.province != b.province
                            && x.path.first().is_some_and(|h| h.link == LinkKind::River)
                    };
                    // атакует тот, кто идёт (оба идут — меньший id), но не бегущий
                    let (mut att, mut def) =
                        if a.is_marching() && !a.is_fleeing() || b.is_fleeing() {
                            (*a, *b)
                        } else {
                            (*b, *a)
                        };
                    // На переправе (`x:57e850`): кого застали в реке, тот и выходит из неё,
                    // кто бы ни напал, — у нас это атакующий
                    if over(def) && !over(att) {
                        std::mem::swap(&mut att, &mut def);
                    }
                    if att.is_fleeing() || def.is_fleeing() && !self.may_catch(att, def) {
                        continue;
                    }
                    let crossing = over(att);
                    let kind = if a.at_sea {
                        BattleKind::Sea
                    } else {
                        match def.state {
                            ArmyState::Camping { .. } => BattleKind::CampAssault,
                            ArmyState::Fortified { .. } => BattleKind::FortifiedCampAssault,
                            _ if crossing => BattleKind::RiverCross,
                            _ => BattleKind::OpenField,
                        }
                    };
                    // бой там, где стоит защитник (атакующий ещё не дошёл до его замка)
                    pairs.push((kind, def.province, att.id, def.id));
                }
            }
        }
        for (kind, p, a, d) in pairs {
            let free = |w: &SimWorld, x| w.armies.get(x).is_some_and(|a| a.in_battle().is_none());
            if free(self, a) && free(self, d) {
                let _ = self.request_battle(t, kind, p, vec![a], vec![d]);
            }
        }
    }

    /// Обоз: отряд (и гвардия) съедает по единице за `ArmyEatTime` с, пока армия не в городе
    /// (`army.cpp`, FUN_00564b50); в лагере `CAMP_FOOD` %, Снабженец режет расход. В городе обоз
    /// наполняют щелчком ([`Self::refill_food`]), ИИ — сразу (`a_buy_food.s`).
    fn feed_army(&mut self, t: &SimTables, id: ArmyId) {
        let c = &t.army.c;
        let rules = &self.armies.rules;
        let Some(a) = self.armies.armies.get(&id) else {
            return;
        };
        let now = self.armies.time_ms;
        let camp_since = match a.state {
            ArmyState::Camping { since_ms } => Some(since_ms),
            _ => None,
        };
        let rest = CampRest::step(a.camp_rest, camp_since, now);
        if rest != a.camp_rest {
            self.armies.armies.get_mut(&id).unwrap().camp_rest = rest;
        }
        let a = &self.armies.armies[&id];
        if a.in_town && a.in_battle().is_none() {
            if a.owner != self.player && a.food_milli < c.max_food * 1000 {
                let _ = self.refill_food(t, id);
            }
            return;
        }
        let eaters = a.squads.len() as i64 + i64::from(a.guard > 0 && rules.guard_eats);
        if eaters == 0 {
            return;
        }
        let camp = matches!(
            a.state,
            ArmyState::Camping { .. } | ArmyState::Fortified { .. }
        );
        let pct = if camp { rules.camp_food_pct } else { 100 }
            * (100 - a.bonus.food_use_cut_pct.clamp(0, 100))
            / 100;
        let threshold = c.eat_time_ms as i64 * 100;
        let a = self.armies.armies.get_mut(&id).unwrap();
        a.eat_acc += ARMY_STEP_MS as i64 * eaters * pct;
        while a.eat_acc >= threshold {
            a.eat_acc -= threshold;
            a.food_milli = (a.food_milli - 1000).max(0);
        }
        if a.food_milli == 0 && !a.hungry {
            a.hungry = true;
            self.events.push(ev(ArmyEvent::Starving { army: id }));
        }
    }

    /// Ход боёв: грабёж без защитника кончается сам; гонка осады; заглушка авторасчёта (до Q15:
    /// `ArmyRules::auto_resolve_ms`).
    fn battles_step(&mut self, t: &SimTables) {
        let now = self.armies.time_ms;
        let live = self.combat.rules.live;
        if live {
            // Q15: забыть бои, которые закрылись мимо боя (отступление, приказ), и довести подкрепления
            self.combat_gc();
            self.hold_released(t);
        }
        let ids: Vec<BattleId> = self.armies.battles.keys().copied().collect();
        for id in ids {
            let Some(b) = self.armies.battles.get(&id) else {
                continue;
            };
            if let Some(end) = b.ends_ms {
                if now >= end {
                    let _ = self.finish_battle(t, id, Side::Attacker, &[]);
                }
                continue;
            }
            if b.siege.is_some() {
                // подмога на подходе: к осаждающим — в осаду, к осаждённым — прорыв (Q36)
                self.combat_joining(t, id);
                if (self.armies.battles.get(&id)).is_none_or(|b| b.siege.is_none()) {
                    continue;
                }
                // осаждающие отступили и стоят последнюю секунду (Q36)
                if live && self.step_closing(t, id) {
                    continue;
                }
                let Some(b) = self.armies.battles.get(&id) else {
                    continue;
                };
                // осаждающий без еды уходит
                let att_hungry = b
                    .attackers
                    .iter()
                    .filter_map(|a| self.armies.get(*a))
                    .all(|a| a.food_milli == 0);
                if att_hungry {
                    let _ = self.finish_battle(t, id, Side::Defender, &[]);
                    continue;
                }
                // Q17: шаг гонки (с 10-й секунды, раз в 0,5 с), еда города, атрит раз в секунду
                let due = self.siege_tick(id);
                for _ in 0..due {
                    if self.armies.battles.contains_key(&id) {
                        self.siege_attrition(t, id);
                    }
                }
                let Some(b) = self.armies.battles.get_mut(&id) else {
                    continue;
                };
                let Some(s) = b.siege.as_mut() else { continue };
                if s.supply <= 0 && !s.starving {
                    s.starving = true;
                    let province = b.province;
                    self.events.push(ev(ArmyEvent::SiegeStarving {
                        battle: id,
                        province,
                    }));
                    if self.armies.rules.auto_resolve_ms.is_some() && !live {
                        // до Q17: город сдаётся сразу, как кончился запас
                        let _ = self.finish_battle(t, id, Side::Attacker, &[]);
                    }
                }
                if live {
                    // Q15: голод гарнизона, отсчёт `SiegeEnd*`, сдача города
                    self.combat_siege_step(t, id);
                }
                // Q32: осаждающий ИИ уходит от безнадёжной осады
                self.ai_retreats(t, id);
                // Q17: ИИ осады — штурм с машинами / в пролом, вылазка защитника
                self.siege_ai(t, id);
                continue;
            }
            if live {
                // Q15: живой бой вместо заглушки
                self.in_battle_time(id, |w| {
                    w.combat_step(t, id);
                    w.ai_retreats(t, id);
                });
            } else if let Some(after) = self.armies.rules.auto_resolve_ms
                && now >= b.started_ms + after
            {
                let _ = self.stub_resolve(t, id);
            }
        }
    }

    /// Лагеря наёмников: срок жизни; время от времени новый лагерь у случайного города (`MERC_SPAWN`).
    fn camps_step(&mut self, t: &SimTables) {
        let now = self.armies.time_ms;
        let gone: Vec<CampId> = self
            .armies
            .camps
            .iter()
            .filter(|c| now >= c.until_ms)
            .map(|c| c.id)
            .collect();
        if !gone.is_empty() {
            self.armies.camps.retain(|c| now < c.until_ms);
            for camp in gone {
                self.events.push(ev(ArmyEvent::CampGone { camp }));
            }
        }
        if now < self.armies.next_merc_check_ms || self.army_map().is_empty() {
            return;
        }
        let rules = self.armies.rules.clone();
        self.armies.next_merc_check_ms = now + rules.merc_check_ms;
        let mut rng = SimRng::stream(self.seed, Stream::Armies, now);
        if !rng.chance_pct(rules.merc_spawn_pct) {
            return;
        }
        let owned: Vec<ProvinceId> = self
            .provinces
            .iter()
            .filter(|p| p.owner.is_some() && self.army_map().camp_of(p.id).is_some())
            .map(|p| p.id)
            .collect();
        if owned.is_empty() {
            return;
        }
        let p = owned[rng.below(owned.len() as u64) as usize];
        let at = &t.army;
        let pool: Vec<UnitId> = at
            .local_list(&self.provinces[p as usize - 1].key)
            .into_iter()
            .filter(|&u| at.def(u).recruitable && !at.def(u).siege)
            .collect();
        if pool.is_empty() {
            return;
        }
        let n = rng.range(rules.merc_squads.0, rules.merc_squads.1);
        let squads = (0..n)
            .map(|_| Squad::full(at, pool[rng.below(pool.len() as u64) as usize]))
            .collect();
        let c = self.army_map().camp_of(p).unwrap();
        // лагерь чуть в стороне от стоянки у замка
        let pos = [c[0] + 260 * MPX, c[1] + 120 * MPX];
        self.add_camp(p, pos, squads);
    }
}
