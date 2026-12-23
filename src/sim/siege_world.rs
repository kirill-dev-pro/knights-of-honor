//! Осады и штурм в мире (Q17): потребитель шага осады Q14 (`battles_step`), атрит exe §17, стены,
//! ворота и пролом в штурме Q15, машины с прочностью, вылазки, ИИ осады (Q21, мятежники Q18), взятие
//! города и «взятие власти». Таблицы и формулы — [`super::siege`], флаги — `docs/SIEGES.md`.

use std::collections::BTreeMap;

use crate::data::politmap::ProvinceId;

use super::ai_eval::{army_power, squad_power};
use super::army::{
    ARMY_STEP_MS, ArmyId, Battle, BattleId, BattleKind, SIEGE_STEP_MS, Side, UnitId,
};
use super::army_world::ArmyError;
use super::battle::{FState, Src};
use super::battle_rt_world::{rt_at_gate, rt_rams_ready};
use super::rng::{SimRng, Stream};
use super::siege::{
    EngineHp, Fortification, SiegeEvent, SiegeWorks, TAKEN_CAP, Taken, WallLevel, side_mult,
    spread_damage, squad_attrition, steps_to_hunger,
};
use super::tables::SimTables;
use super::world::{SimEvent, SimWorld};

/// Цель атрита на стороне защитника: армия или гарнизон замка.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Tgt {
    Army(ArmyId),
    Garrison,
}

impl SimWorld {
    fn siege_event(&mut self, e: SiegeEvent) {
        self.events.push(SimEvent::Siege(e));
    }

    // -----------------------------------------------------------------------------------------
    // укрепления и работы
    // -----------------------------------------------------------------------------------------

    /// Укрепления города: стены, Σ осадной защиты и атрита, башни штурма по постройкам (exe §17:
    /// баллистные и угловые → «баллистная башня», котлы и катапульты → «башня с катапультой»).
    pub fn fortification(&self, t: &SimTables, p: ProvinceId) -> Fortification {
        let Some(pr) = self.province(p) else {
            return Fortification::default();
        };
        let town = &pr.town;
        let walls = if town.has_id(t, "bulwark") {
            WallLevel::Bulwark
        } else if town.has_id(t, "stone wall") {
            WallLevel::Stone
        } else if town.has_id(t, "palisade") {
            WallLevel::Palisade
        } else {
            WallLevel::None
        };
        let (defence, attrition) = town.siege_points(t);
        let mut towers = Vec::new();
        for (b, u) in [
            ("ballista towers", "ballista tower"),
            ("corner towers", "ballista tower"),
            ("cauldrons", "catapult tower"),
            ("catapults", "catapult tower"),
        ] {
            if town.has_id(t, b)
                && let Some(u) = t.army.unit(u)
            {
                towers.push(u);
            }
        }
        Fortification {
            walls,
            defence,
            attrition,
            towers,
            cauldrons: town.has_id(t, "cauldrons"),
            food_storage: pr.output.food_storage,
        }
    }

    pub fn siege_works(&self, bid: BattleId) -> Option<&SiegeWorks> {
        self.sieges.works.get(&bid)
    }

    /// Открыть осадные работы боя (осада или штурм города): стены и ворота по постройкам
    /// (прочность `WALL_HP` × (100 + осадная защита) / 100), машины осаждающих с их `HP`.
    pub(crate) fn siege_open(&mut self, t: &SimTables, bid: BattleId) {
        let Some(b) = self.armies.battles.get(&bid) else {
            return;
        };
        if !matches!(b.kind, BattleKind::Siege | BattleKind::TownAssault) {
            return;
        }
        let fort = self.fortification(t, b.province);
        let r = &self.sieges.rules;
        let max = if r.siege_defence {
            r.wall_hp * (100 + fort.defence.max(0)) / 100
        } else {
            r.wall_hp
        };
        let walled = fort.walls != WallLevel::None;
        let mut w = SiegeWorks {
            province: b.province,
            walls: fort.walls,
            segments: if walled {
                vec![max; r.wall_segments.max(1) as usize]
            } else {
                Vec::new()
            },
            segment_max: max,
            gate: if walled { max } else { 0 },
            gate_max: if walled { max } else { 0 },
            ..Default::default()
        };
        let attackers = b.attackers.clone();
        self.sync_engines(t, &attackers, &mut w);
        self.sieges.works.insert(bid, w);
    }

    /// Машины осаждающих с прочностью (новые — подкрепления) в работах.
    fn sync_engines(&self, t: &SimTables, attackers: &[ArmyId], w: &mut SiegeWorks) {
        for &a in attackers {
            let Some(army) = self.armies.get(a) else {
                continue;
            };
            for (i, s) in army.engines.iter().enumerate() {
                let Some(hp) = t.army.def(s.unit).hp else {
                    continue;
                };
                if s.men == 0 || w.engines.iter().any(|e| e.army == a && e.slot == i as u16) {
                    continue;
                }
                w.engines.push(EngineHp {
                    army: a,
                    slot: i as u16,
                    unit: s.unit,
                    hp,
                    max: hp,
                });
            }
        }
    }

    /// Машин данного вида у осаждающих (живых).
    pub fn siege_engines_of(&self, t: &SimTables, bid: BattleId, id: &str) -> u32 {
        let Some(b) = self.armies.battles.get(&bid) else {
            return 0;
        };
        let Some(u) = t.army.unit(id) else { return 0 };
        b.attackers
            .iter()
            .filter_map(|a| self.armies.get(*a))
            .flat_map(|a| a.engines.iter())
            .filter(|s| s.unit == u && s.men > 0)
            .count() as u32
    }

    /// Сколько ещё городу до голода, мс игрового времени (задержка `SIEGE_DELAY` + шаги по 0,5 с).
    pub fn siege_eta_ms(&self, bid: BattleId) -> Option<u64> {
        let b = self.armies.battles.get(&bid)?;
        let s = b.siege.as_ref()?;
        let wait = (b.started_ms + self.sieges.rules.delay_ms).saturating_sub(self.armies.time_ms);
        Some(
            wait + steps_to_hunger(s.supply, s.step) as u64 * SIEGE_STEP_MS
                - s.acc_ms.min(SIEGE_STEP_MS),
        )
    }

    // -----------------------------------------------------------------------------------------
    // шаг осады (потребитель `battles_step`)
    // -----------------------------------------------------------------------------------------

    /// Шаг армий 100 мс для осады: с `SIEGE_DELAY` — запас −шаг раз в 0,5 с, еда города = запас / 100,
    /// атрит раз в `ATTRITION_EVERY` шагов (раз в игровую секунду). Возвращает, сколько списаний атрита
    /// пришло на этот шаг.
    pub(crate) fn siege_tick(&mut self, bid: BattleId) -> u32 {
        let now = self.armies.time_ms;
        let r = self.sieges.rules.clone();
        let Some(b) = self.armies.battles.get_mut(&bid) else {
            return 0;
        };
        let province = b.province;
        if now < b.started_ms + r.delay_ms {
            return 0;
        }
        let Some(s) = b.siege.as_mut() else { return 0 };
        s.acc_ms += ARMY_STEP_MS;
        let mut steps = 0;
        while s.acc_ms >= SIEGE_STEP_MS {
            s.acc_ms -= SIEGE_STEP_MS;
            s.supply -= s.step;
            steps += 1;
        }
        let supply = s.supply;
        if r.town_food
            && let Some(p) = self.provinces.get_mut(province as usize - 1)
        {
            p.town.food = (supply / 100).max(0);
        }
        let w = self.sieges.works.entry(bid).or_default();
        let mut due = 0;
        for _ in 0..steps {
            w.steps += 1;
            if r.attrition && w.steps.is_multiple_of(r.attrition_every.max(1) as u64) {
                due += 1;
            }
        }
        due
    }

    /// Атрит за игровую секунду (exe §17): Σ `attritionbonus` построек — сырыми HP одной случайной
    /// армии осаждающих; каждый отряд обеих сторон бьёт случайную армию противника на `max(1, солдаты ×
    /// ATTRN × (5 + ур.) / 5 / размер) × множитель / 100` HP. `ATTRN` защитника — колонка d, атакующего —
    /// a. Siegecraft врага режет урон стороны на 9/17/33 % (`side_mult`); осадная защита города режет
    /// урон осаждающих (`SIEGE_DEFENCE`). Урон разносится по отрядам армии (`spread_damage`).
    pub(crate) fn siege_attrition(&mut self, t: &SimTables, bid: BattleId) {
        let Some(b) = self.armies.battles.get(&bid).cloned() else {
            return;
        };
        let steps = self.sieges.works.get(&bid).map_or(0, |w| w.steps);
        let mut rng = SimRng::stream(self.seed, Stream::Sieges, (bid as u64) << 32 | steps);
        let fort = self.fortification(t, b.province);
        let at = &t.army;
        let xp = &t.battle.xp;
        let alive = |ids: &[ArmyId]| -> Vec<ArmyId> {
            ids.iter()
                .copied()
                .filter(|a| self.armies.get(*a).is_some_and(|x| x.men() > 0))
                .collect()
        };
        let att = alive(&b.attackers);
        let defs = alive(&b.defenders);
        if att.is_empty() {
            return;
        }
        let mut def_tg: Vec<Tgt> = defs.iter().map(|&a| Tgt::Army(a)).collect();
        let garrison = self
            .armies
            .garrison(b.province)
            .map(|g| g.squads.clone())
            .unwrap_or_default();
        if garrison.iter().any(|s| s.men > 0) {
            def_tg.push(Tgt::Garrison);
        }
        let cut = |ids: &[ArmyId]| {
            ids.iter()
                .filter_map(|a| self.armies.get(*a))
                .map(|a| a.bonus.siege_attrition_cut_pct)
                .max()
                .unwrap_or(0)
        };
        let (att_sc, def_sc) = (cut(&att), cut(&defs));
        let mut to_att: BTreeMap<ArmyId, i64> = BTreeMap::new();
        let mut to_def: BTreeMap<Tgt, i64> = BTreeMap::new();
        let mut tower_hp = 0;
        // постройки: одна армия — первый кандидат, каждый следующий заменяет его при Random(0,100) ≥ 50
        if fort.attrition > 0 {
            let mut pick = att[0];
            for &a in &att[1..] {
                if rng.range(0, 100) >= 50 {
                    pick = a;
                }
            }
            *to_att.entry(pick).or_default() += fort.attrition;
            tower_hp = fort.attrition;
        }
        // отряды защитника → случайная армия осаждающих
        let mult_d = side_mult(att_sc);
        let mut def_squads: Vec<_> = garrison.clone();
        for &a in &defs {
            def_squads.extend(self.armies.get(a).unwrap().squads.iter().cloned());
        }
        for s in def_squads.iter().filter(|s| s.men > 0) {
            let d = at.def(s.unit);
            let tt = d.attrition.first().copied().unwrap_or(0);
            let hp = squad_attrition(s.men, tt, xp.level(s.xp), d.size, mult_d);
            let a = att[rng.below(att.len() as u64) as usize];
            *to_att.entry(a).or_default() += hp;
        }
        // отряды и машины осаждающих → случайная армия защитника или гарнизон
        if !def_tg.is_empty() {
            let mut mult_a = side_mult(def_sc);
            if self.sieges.rules.siege_defence {
                mult_a = mult_a * 100 / (100 + fort.defence.max(0));
            }
            for &a in &att {
                let x = self.armies.get(a).unwrap();
                for s in x.squads.iter().chain(&x.engines).filter(|s| s.men > 0) {
                    let d = at.def(s.unit);
                    let tt = d
                        .attrition
                        .get(1)
                        .or(d.attrition.first())
                        .copied()
                        .unwrap_or(0);
                    let hp = squad_attrition(s.men, tt, xp.level(s.xp), d.size, mult_a);
                    let g = def_tg[rng.below(def_tg.len() as u64) as usize];
                    *to_def.entry(g).or_default() += hp;
                }
            }
        }
        // списание
        let mut lost = [0u32; 2];
        for (a, hp) in to_att {
            let Some(x) = self.armies.armies.get_mut(&a) else {
                continue;
            };
            let men: Vec<u32> = x.squads.iter().map(|s| s.men).collect();
            for (s, k) in x.squads.iter_mut().zip(spread_damage(&men, hp, &mut rng)) {
                s.men -= k;
                lost[0] += k;
            }
        }
        for (g, hp) in to_def {
            let squads = match g {
                Tgt::Army(a) => self.armies.armies.get_mut(&a).map(|x| &mut x.squads),
                Tgt::Garrison => self
                    .armies
                    .garrisons
                    .get_mut(b.province as usize - 1)
                    .map(|g| &mut g.squads),
            };
            let Some(squads) = squads else { continue };
            let men: Vec<u32> = squads.iter().map(|s| s.men).collect();
            for (s, k) in squads.iter_mut().zip(spread_damage(&men, hp, &mut rng)) {
                s.men -= k;
                lost[1] += k;
            }
        }
        if let Some(w) = self.sieges.works.get_mut(&bid) {
            w.lost[0] += lost[0];
            w.lost[1] += lost[1];
            w.tower_hp += tower_hp;
        }
        if lost != [0, 0] {
            self.siege_event(SiegeEvent::Attrition {
                battle: bid,
                attacker: lost[0],
                defender: lost[1],
            });
        }
        // машины бьют стены и в осаде (`SIEGE_BOMBARD`, выкл.)
        if self.sieges.rules.bombard {
            self.siege_bombard(t, bid, 0);
        }
        // осаждающих не осталось — осада снята
        if att
            .iter()
            .all(|a| self.armies.get(*a).is_none_or(|x| x.men() == 0))
        {
            let _ = self.finish_battle(t, bid, Side::Defender, &[]);
        }
    }

    // -----------------------------------------------------------------------------------------
    // стены, ворота, пролом (штурм)
    // -----------------------------------------------------------------------------------------

    /// Доля ударов ближнего боя через стены, % (`WALL_ACCESS` / `LADDER_ACCESS`): нет стен, пролом,
    /// выбитые ворота или вылазка — 100; иначе лестницы (только пехота) или бой у ворот.
    pub(crate) fn siege_melee_pct(&self, t: &SimTables, b: &Battle, mounted: bool) -> i64 {
        if b.kind != BattleKind::TownAssault {
            return 100;
        }
        let Some(w) = self.sieges.works.get(&b.id) else {
            return 100;
        };
        if w.sally.is_some() || w.open() {
            return 100;
        }
        let r = &self.sieges.rules;
        if !mounted && self.siege_engines_of(t, b.id, "ladderman") > 0 {
            r.ladder_access_pct
        } else {
            r.base_access_pct
        }
    }

    /// Идёт вылазка гарнизона (стены не защищают).
    pub fn siege_sally(&self, bid: BattleId) -> bool {
        self.sieges
            .works
            .get(&bid)
            .is_some_and(|w| w.sally.is_some())
    }

    /// Башни штурма по постройкам замка (`BUILDING_TOWERS`), иначе `None` — правило Q15.
    pub(crate) fn siege_towers(&self, t: &SimTables, b: &Battle) -> Option<Vec<UnitId>> {
        if !self.sieges.rules.building_towers || b.kind != BattleKind::TownAssault {
            return None;
        }
        Some(self.fortification(t, b.province).towers)
    }

    /// Машины бьют стену (катапульта, требюше: `DMG` дальний × `WALL_DMG`) — в одно место, пока не
    /// пролом. `round` — раунд штурма (0 — бомбардировка в осаде).
    fn siege_bombard(&mut self, t: &SimTables, bid: BattleId, round: u32) {
        let Some(b) = self.armies.battles.get(&bid) else {
            return;
        };
        let (province, attackers) = (b.province, b.attackers.clone());
        let fights = self.combat.fights.get(&bid);
        let mult = self.sieges.rules.wall_dmg_mult;
        let mut dmg = 0;
        for &a in &attackers {
            let Some(x) = self.armies.get(a) else {
                continue;
            };
            for (i, s) in x.engines.iter().enumerate() {
                let d = t.army.def(s.unit);
                if s.men == 0 || d.id == "ballista" || d.id == "battering ram" {
                    continue;
                }
                // в бою — только живая машина в строю
                let fighting = fights.is_none_or(|f| {
                    f.fighters
                        .iter()
                        .any(|y| y.src == Src::Engine(a, i as u16) && y.state == FState::Fighting)
                });
                if fighting {
                    dmg += d.dmg_ranged * mult;
                }
            }
        }
        let Some(w) = self.sieges.works.get_mut(&bid) else {
            return;
        };
        if dmg <= 0 || w.open() {
            return;
        }
        let Some(seg) = w.target_segment() else {
            return;
        };
        w.segments[seg] -= dmg;
        if w.segments[seg] <= 0 {
            w.segments[seg] = 0;
            w.breach_round = Some(round);
            self.siege_event(SiegeEvent::Breach {
                battle: bid,
                province,
                segment: seg,
            });
        }
    }

    /// Раунд штурма (после раунда Q15): катапульты и требюше бьют стену, тараны — ворота, пехота без
    /// доступа рубит ворота (`GATE_MELEE`), башни бьют машины (`TOWER_VS_ENGINES`; котлы — таран у ворот).
    pub(crate) fn siege_assault_round(&mut self, t: &SimTables, bid: BattleId) {
        let Some(b) = self.armies.battles.get(&bid).cloned() else {
            return;
        };
        if b.kind != BattleKind::TownAssault || self.siege_sally(bid) {
            return;
        }
        if !self.sieges.works.contains_key(&bid) {
            self.siege_open(t, bid);
        }
        let Some(mut w) = self.sieges.works.remove(&bid) else {
            return;
        };
        self.sync_engines(t, &b.attackers, &mut w);
        self.sieges.works.insert(bid, w);
        let round = self.combat.fights.get(&bid).map_or(0, |f| f.round);
        // 1. стена
        self.siege_bombard(t, bid, round);
        // 2. ворота: тараны и пехота у ворот
        let at = &t.army;
        let r = self.sieges.rules.clone();
        let rams: i64 = self
            .sieges
            .works
            .get(&bid)
            .map(|w| {
                w.engines
                    .iter()
                    .filter(|e| e.hp > 0 && at.def(e.unit).id == "battering ram")
                    .map(|e| at.def(e.unit).dmg_melee)
                    .sum()
            })
            .unwrap_or(0);
        // realtime-бой (Q28): к воротам надо дойти
        let rt = self.combat.fights.get(&bid).and_then(|f| f.rt.as_deref());
        let rams = if rt.is_none_or(rt_rams_ready) {
            rams
        } else {
            0
        };
        let chop: i64 = self.combat.fights.get(&bid).map_or(0, |f| {
            f.fighters
                .iter()
                .enumerate()
                .filter(|&(i, _)| rt.is_none_or(|rt| rt_at_gate(rt, i)))
                .filter(|(_, x)| {
                    x.side == Side::Attacker
                        && x.state == FState::Fighting
                        && x.src.targetable()
                        && at.def(x.unit).ctk_melee > 0
                        && !t.battle.unit(x.unit).ranged
                })
                .count() as i64
                * r.gate_melee
        });
        let w = self.sieges.works.get_mut(&bid).unwrap();
        if w.walls != WallLevel::None && !w.open() && round >= r.ram_approach_rounds {
            w.gate -= rams + chop;
            if w.gate <= 0 {
                w.gate = 0;
                w.gate_round = Some(round);
                let province = w.province;
                self.siege_event(SiegeEvent::GateDown {
                    battle: bid,
                    province,
                });
            }
        }
        // 3. башни по машинам
        let towers: Vec<UnitId> = self.combat.fights.get(&bid).map_or(Vec::new(), |f| {
            f.fighters
                .iter()
                .filter(|x| matches!(x.src, Src::Tower(_)) && x.state == FState::Fighting)
                .map(|x| x.unit)
                .collect()
        });
        if towers.is_empty() {
            return;
        }
        let mut rng = SimRng::stream(
            self.seed,
            Stream::Sieges,
            (bid as u64) << 32 | 0x8000_0000 | round as u64,
        );
        let mut broken = Vec::new();
        {
            let w = self.sieges.works.get_mut(&bid).unwrap();
            for u in towers {
                let live: Vec<usize> = (0..w.engines.len())
                    .filter(|&i| w.engines[i].hp > 0)
                    .collect();
                if live.is_empty() {
                    break;
                }
                let i = live[rng.below(live.len() as u64) as usize];
                let e = &mut w.engines[i];
                let mut d = at.def(u).dmg_ranged * r.tower_engine_mult;
                if at.def(e.unit).id == "battering ram" && at.def(u).id != "catapult tower" {
                    d = d * 20 / 100; // стрелы по тарану −80 % (`bonuses.ini [ARROW] Ram`)
                }
                e.hp -= d;
                if e.hp <= 0 {
                    e.hp = 0;
                    broken.push((e.army, e.slot, e.unit));
                }
            }
        }
        for (a, slot, unit) in broken {
            if let Some(s) = self
                .armies
                .armies
                .get_mut(&a)
                .and_then(|x| x.engines.get_mut(slot as usize))
            {
                s.men = 0;
            }
            if let Some(f) = self.combat.fights.get_mut(&bid)
                && let Some(y) = f
                    .fighters
                    .iter_mut()
                    .find(|y| y.src == Src::Engine(a, slot))
            {
                y.men = 0;
                y.state = FState::Dead;
            }
            self.siege_event(SiegeEvent::EngineDestroyed {
                battle: bid,
                army: a,
                unit,
            });
        }
    }

    // -----------------------------------------------------------------------------------------
    // вылазка
    // -----------------------------------------------------------------------------------------

    /// Вылазка защитника (руководство с. 38): бой у стен — «Town Assault», стены не защищают, башни
    /// стреляют. Победа защитника снимает осаду; отбитая вылазка возвращает гонку запасов.
    pub fn sally_siege(&mut self, t: &SimTables, bid: BattleId) -> Result<(), ArmyError> {
        let (province, defenders) = {
            let b = self.armies.battles.get(&bid).ok_or(ArmyError::NoBattle)?;
            if b.kind != BattleKind::Siege {
                return Err(ArmyError::NothingToDo);
            }
            (b.province, b.defenders.clone())
        };
        let garrison = self
            .armies
            .garrison(province)
            .is_some_and(|g| g.squads.iter().any(|s| s.men > 0));
        let armies = defenders
            .iter()
            .any(|a| self.armies.get(*a).is_some_and(|x| x.men() > 0));
        if !garrison && !armies {
            return Err(ArmyError::NothingToDo);
        }
        if !self.sieges.works.contains_key(&bid) {
            self.siege_open(t, bid);
        }
        let guard = self.town_guard(t, province);
        let b = self.armies.battles.get_mut(&bid).unwrap();
        let saved = b.siege.take().unwrap_or_default();
        let starving = saved.starving;
        b.kind = BattleKind::TownAssault;
        b.town_guard = guard;
        let w = self.sieges.works.get_mut(&bid).unwrap();
        w.sally = Some(saved);
        w.sallies += 1;
        self.combat.fights.remove(&bid);
        self.fight_open(bid, true);
        let now = self.armies.time_ms;
        let f = self.combat.fights.get_mut(&bid).unwrap();
        f.starving = starving;
        f.next_ms = now;
        self.siege_event(SiegeEvent::SallyStarted {
            battle: bid,
            province,
        });
        Ok(())
    }

    /// Вылазку отбили (у защитника в строю никого): гарнизон за стенами, осада идёт дальше с прежним
    /// запасом. Зовёт раунд Q15 вместо победы атакующего.
    pub(crate) fn siege_sally_back(&mut self, bid: BattleId) -> bool {
        let Some(saved) = self.sieges.works.get_mut(&bid).and_then(|w| w.sally.take()) else {
            return false;
        };
        self.settle_hold(bid);
        let Some(b) = self.armies.battles.get_mut(&bid) else {
            return false;
        };
        b.kind = BattleKind::Siege;
        b.siege = Some(saved);
        b.town_guard = 0;
        let province = b.province;
        self.combat.fights.remove(&bid);
        self.siege_event(SiegeEvent::SallyRepulsed {
            battle: bid,
            province,
        });
        true
    }

    // -----------------------------------------------------------------------------------------
    // ИИ осады (Q21, мятежники Q18)
    // -----------------------------------------------------------------------------------------

    /// ИИ пересматривает осаду раз в `AI_SIEGE_CHECK` (exe `x:57c280`): через `ai_after_ms` от начала
    /// осаждающий (ИИ или мятежники) при оценке исхода `est` > 30 штурмует с вероятностью `est × 5` ‰ за
    /// проверку, защитник-ИИ при `est` < 0 выходит на вылазку с вероятностью `|est| / 2` ‰. Оценка
    /// (`x:5768e0`): −1000…1000, перевес сил в %. Игрока не трогает.
    pub(crate) fn siege_ai(&mut self, t: &SimTables, bid: BattleId) {
        let now = self.armies.time_ms;
        // `ai_paused` останавливает все ходы ИИ (Q21)
        if self.diplomacy.ai_paused {
            return;
        }
        let r = self.sieges.rules.clone();
        let Some(b) = self.armies.battles.get(&bid) else {
            return;
        };
        if b.kind != BattleKind::Siege || now < b.started_ms + r.ai_after_ms {
            return;
        }
        let Some(w) = self.sieges.works.get_mut(&bid) else {
            return;
        };
        if now < w.next_ai_ms {
            return;
        }
        w.next_ai_ms = now + r.ai_check_ms;
        let (kd, province) = (b.defender_kingdom, b.province);
        let att_ai = b
            .attackers
            .first()
            .and_then(|a| self.armies.get(*a))
            .is_some_and(|a| a.owner.is_none_or(|k| self.is_ai(k)));
        let def_ai = kd.is_some_and(|k| self.is_ai(k));
        let est = self.siege_estimate(t, bid);
        let mut rng = SimRng::stream(self.seed, Stream::Sieges, (bid as u64) << 40 | now);
        if def_ai && est < 0 {
            if rng.chance_per_mille(-est / r.ai_sally_div) {
                let _ = self.sally_siege(t, bid);
            }
        } else if att_ai
            && est > r.ai_assault_est
            && rng.chance_per_mille(est * r.ai_assault_pm)
            && self.assault_siege(t, bid).is_ok()
        {
            self.siege_event(SiegeEvent::AiAssault {
                battle: bid,
                province,
            });
        }
    }

    /// Оценка исхода осады со стороны осаждающих, % перевеса: 0 — силы равны, 100 — вдвое сильнее,
    /// −100 — вдвое слабее (`x:5768e0`); великие державы — со своей прибавкой обороны.
    pub fn siege_estimate(&self, t: &SimTables, bid: BattleId) -> i64 {
        let Some(b) = self.armies.battles.get(&bid) else {
            return 0;
        };
        let armies = |ids: &[ArmyId]| -> i64 {
            ids.iter()
                .filter(|a| !self.is_leaving(**a))
                .filter_map(|a| self.armies.get(*a))
                .map(|a| army_power(t, a))
                .sum()
        };
        let great = |k: Option<usize>| 100 + k.map_or(0, |k| self.great_nation_defence_bonus(t, k));
        let garrison: i64 = self
            .armies
            .garrison(b.province)
            .map_or(0, |g| g.squads.iter().map(|s| squad_power(t, s)).sum());
        let att = armies(&b.attackers) * great(b.attacker_kingdom) / 100;
        let def = (armies(&b.defenders) + garrison) * great(b.defender_kingdom) / 100;
        if att >= def {
            ((att * 100 / def.max(1)) - 100).min(1000)
        } else {
            (100 - def * 100 / att.max(1)).max(-1000)
        }
    }

    // -----------------------------------------------------------------------------------------
    // конец боя
    // -----------------------------------------------------------------------------------------

    /// Бой у города закрыт (`finish_battle`): работы сняты; если город сменил хозяина — «взятие
    /// власти» (фиолетовый город, `loyalists_ms`, Q12/Q18) и запись для таблички и полит-карты.
    pub(crate) fn siege_closed(&mut self, b: &Battle, winner: Side) {
        self.sieges.works.remove(&b.id);
        if !matches!(b.kind, BattleKind::Siege | BattleKind::TownAssault)
            || winner != Side::Attacker
        {
            return;
        }
        let Some(p) = self.province(b.province) else {
            return;
        };
        let Some(o) = p.owner else { return };
        if Some(o) == b.defender_kingdom {
            return;
        }
        let authority_ms = p.mood.loyalists_ms;
        let by_siege = b.kind == BattleKind::Siege;
        self.sieges.taken.push(Taken {
            province: b.province,
            kingdom: o,
            by_siege,
            at_ms: self.armies.time_ms,
        });
        if self.sieges.taken.len() > TAKEN_CAP {
            self.sieges.taken.remove(0);
        }
        self.siege_event(SiegeEvent::TownTaken {
            province: b.province,
            kingdom: o,
            by_siege,
            authority_ms,
        });
    }

    // -----------------------------------------------------------------------------------------
    // отладка (Shift+S, смоук Q17)
    // -----------------------------------------------------------------------------------------

    /// Отладочная осада: армия `army` получает отряды и машины (лестницы, таран, катапульта,
    /// требюше), ближайший чужой город — частокол, каменную стену, угловые башни и гарнизон (≥ 4 отрядов); война
    /// объявляется, армия встаёт у замка, живой бой включён — бой «Осада» открыт. Бой закрыт для подмоги ИИ
    /// ([`Combat::sealed`](super::battle::Combat::sealed), Q33): сценарий меряет штурм, а не то, кто проходил мимо.
    pub fn debug_siege(&mut self, t: &SimTables, army: ArmyId) -> Result<BattleId, String> {
        let a = self.armies.get(army).ok_or("нет армии")?;
        let k = a.owner.ok_or("армия без державы")?;
        if a.in_battle().is_some() {
            return Err("армия уже в бою".into());
        }
        let pos = a.pos;
        let busy: Vec<ProvinceId> = self.armies.battles.values().map(|b| b.province).collect();
        let target = self
            .provinces
            .iter()
            .filter(|p| p.owner.is_some_and(|o| o != k) && !busy.contains(&p.id))
            .filter_map(|p| {
                let c = self.army_map().camp_of(p.id)?;
                Some((super::army_map::dist_mpx(pos, c), p.id, c))
            })
            .min_by_key(|x| (x.0, x.1));
        let (_, p, camp) = target.ok_or("нет чужого города рядом")?;
        let o = self.province(p).and_then(|x| x.owner).unwrap();
        if !self.at_war(k, o) {
            self.declare_war(t, k, o);
        }
        // укрепления: стена и башни, если их нет
        let fort = self.fortification(t, p);
        let mut add: Vec<&str> = Vec::new();
        if fort.walls == WallLevel::None {
            add.extend(["palisade", "stone wall"]);
        }
        if fort.towers.is_empty() {
            add.push("corner towers");
        }
        let i = p as usize - 1;
        for id in add {
            if let Some(b) = t.building(id) {
                self.provinces[i].town.complete(t, b);
            }
        }
        // гарнизон не меньше четырёх отрядов (штурм не кончается за раунд)
        let at = &t.army;
        if let (Some(g), Some(m)) = (self.armies.garrisons.get_mut(i), at.unit("militia")) {
            g.squads.retain(|s| s.men > 0);
            while g.squads.len() < 4 {
                g.squads.push(super::army::Squad::full(at, m));
            }
        }
        // армия: пехота, лучники и машины штурма
        let a = self.armies.armies.get_mut(&army).unwrap();
        for id in [
            "swordsman",
            "swordsman",
            "spearman",
            "archer",
            "swordsman",
            "swordsman",
            "archer",
            "spearman",
        ] {
            if a.squads.len() >= 8 {
                break;
            }
            if let Some(u) = at.unit(id) {
                a.squads.push(super::army::Squad::full(at, u));
            }
        }
        // бывалые: смоук проверяет взятый город, а к осаждённым подходит подмога
        for s in &mut a.squads {
            s.xp = t.battle.xp.cap();
        }
        a.engines.clear();
        for id in ["ladderman", "battering ram", "catapult", "trebuchet"] {
            if let Some(u) = at.unit(id) {
                a.engines.push(super::army::Squad::full(at, u));
            }
        }
        a.path.clear();
        a.target = None;
        a.state = super::army::ArmyState::Idle;
        a.province = p;
        a.pos = [camp[0] - 40 * super::army::MPX, camp[1]];
        self.combat.rules.live = true;
        let bid = self
            .request_battle(t, BattleKind::Siege, p, vec![army], Vec::new())
            .map_err(|e| format!("{e:?}"))?;
        self.combat.sealed.insert(bid);
        Ok(bid)
    }
}
