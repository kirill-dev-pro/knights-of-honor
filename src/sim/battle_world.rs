//! Авторасчёт боя (Q15) — действия на [`SimWorld`]: раунды ударов, мораль, бегство и сдача, гибель и плен
//! маршалов, конец боя, опыт отрядов и маршалов, подкрепления и отступление, выход осады. Типы и таблицы —
//! [`super::battle`]; входы Q14 — `docs/ARMY.md`; описание — `docs/BATTLE.md`.
//!
//! Бой идёт раундами по [`CombatRules::round_ms`] игрового времени (по умолчанию 1000 мс) внутри шага армий
//! Q14 (`battles_step`, 100 мс): каждый раунд — мораль всех бойцов → бегство (≤ 4) и сдача (≤ 0) →
//! проверка конца → удары (стрелки, затем ближний бой) → потери в отряды армий сразу (панель и фигуры
//! видят живые числа). Бой равных армий длится 10–20 раундов — «от равенства до разгрома 10–15 с».

use std::collections::BTreeMap;

use super::army::{
    ArmyId, Battle, BattleId, BattleKind, Fate, MPX, Side, Target, Terrain, Weather,
};
use super::army_map::dist_mpx;
use super::army_world::ArmyError;
use super::battle::{
    ArmyMod, BattleReport, Density, Edge, FState, Fight, FightArmy, Fighter, FormKind, Formation,
    LeadChoice, MoraleKind, Note, REPORTS_CAP, ROUT_MS, SideReport, Src, TimedMod, charge_pct,
    level_chance, other, side_index,
};
use super::battle_sea::SEA_ROUND_MS;
use super::court::RoyalRole;
use super::knights::KnightTables;
use super::knights_skills::BattleContext;
use super::rng::{SimRng, Stream};
use super::tables::{Profession, SimTables};
use super::world::SimWorld;

/// Удар: кто, по кому, дальний ли, множитель позиции (фронт 100, фланг 110, тыл 120).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Strike {
    pub by: usize,
    pub at: usize,
    pub ranged: bool,
    pub rank_pct: i64,
}

impl SimWorld {
    // -----------------------------------------------------------------------------------------
    // снимки навыков и опыт маршалов (нужны KnightTables)
    // -----------------------------------------------------------------------------------------

    /// Снимки боевых навыков маршалов армий ([`Edge`]) и начисление отложенного опыта маршалам
    /// (`add_marshal_xp`, Q9). Bevy зовёт каждый кадр вместе с `refresh_army_bonuses`.
    pub fn refresh_battle_edges(&mut self, kt: &KnightTables) {
        let mut edges = BTreeMap::new();
        for a in self.armies.armies.values() {
            if let (Some(k), Some(m)) = (a.owner, a.marshal)
                && let Some(b) = self.marshal_bonuses(kt, k, m)
            {
                edges.insert(a.id, Edge::of(&b));
            }
        }
        self.combat.edges = edges;
        for (k, id, xp) in std::mem::take(&mut self.combat.pending_xp) {
            self.add_marshal_xp(kt, k, id, xp);
        }
    }

    // -----------------------------------------------------------------------------------------
    // точки входа из шага армий Q14 (`battles_step`)
    // -----------------------------------------------------------------------------------------

    /// Уборка: бои, закрытые путями Q14 (грабёж без защитника, снятая осада, `retreat`), и отряды
    /// без бойцов у армий вне боя.
    pub(crate) fn combat_gc(&mut self) {
        let alive = &self.armies.battles;
        self.combat.fights.retain(|id, _| alive.contains_key(id));
        let now = self.armies.time_ms;
        self.combat
            .joining
            .retain(|&(_, b, _)| alive.contains_key(&b));
        self.combat.held.retain(|b, _| alive.contains_key(b));
        self.combat.leaving.retain(|x| alive.contains_key(&x.1));
        self.combat
            .coming
            .retain(|c| alive.contains_key(&c.battle));
        for a in self.armies.armies.values_mut() {
            if a.in_battle().is_none() {
                a.squads.retain(|s| s.men > 0);
                a.engines.retain(|s| s.men > 0);
            }
        }
        self.combat.ai.retain(|id, _| alive.contains_key(id));
        let armies = &self.armies.armies;
        self.combat.fled.retain(|id, list| {
            list.retain(|x| now < x.0 + super::ai_battle::FLED_MS);
            !list.is_empty() && armies.contains_key(id)
        });
        self.combat.army_mods.retain(|id, mods| {
            mods.retain(|m| m.until_ms > now);
            !mods.is_empty() && armies.contains_key(id)
        });
    }

    /// Шаг боя (не осада): подход подкреплений, раунд, когда пришло его время. Фаза
    /// развёртывания боевого вида (`deployed = false` после свитка «I'll Lead») раунды держит.
    pub(crate) fn combat_step(&mut self, t: &SimTables, bid: BattleId) {
        self.combat_joining(t, bid);
        let now = self.armies.time_ms;
        if !self.combat.fights.contains_key(&bid) {
            self.fight_open(bid, false);
            // бойцы видны сразу: развёртывание боевого вида ставит их на поле (Q16)
            if let Some(b) = self.armies.battles.get(&bid).cloned() {
                let mut f = self.combat.fights.remove(&bid).unwrap();
                self.fight_sync(t, &b, &mut f);
                self.combat.fights.insert(bid, f);
            }
        }
        // бой, который ведёт игрок, идёт тиками realtime-движка (Q28)
        if self.rt_step(t, bid) || self.step_closing(t, bid) {
            return;
        }
        // свиток боя игрока не отвечен — раунды (и с ними ворота `RAM_APPROACH`) ждут ответа
        let waiting = self.lead_pending(bid);
        let due = self
            .combat
            .fights
            .get(&bid)
            .is_some_and(|f| f.deployed && !waiting && now >= f.next_ms);
        if due {
            self.fight_round(t, bid);
            // Q17: стена, ворота, машины и башни — после раунда штурма
            self.siege_assault_round(t, bid);
        }
    }

    // -----------------------------------------------------------------------------------------
    // боевой вид (Q16): свиток «I'll Lead», развёртывание, построения
    // -----------------------------------------------------------------------------------------

    /// Бой игрока ждёт ответа на свиток «Веду сам» / «Наблюдать»: свиток показывают
    /// (`Combat.lead_scroll`), в бою армия игрока, ответа (`Combat.lead`) нет, бой — не гонка
    /// осады (свиток там не показывают, Q17) и не морской бой (вести его нельзя, Q30). Пока ждёт,
    /// раунды стоят: иначе бой шёл бы, пока свиток висит, и «Веду сам» открывал бы бой с середины
    /// (тараны у ворот после `RAM_APPROACH`). Это же условие показывает свиток (`battle_view`).
    pub fn lead_pending(&self, bid: BattleId) -> bool {
        let (Some(k), Some(b)) = (self.player, self.armies.battles.get(&bid)) else {
            return false;
        };
        self.combat.lead_scroll
            && b.kind != BattleKind::Siege
            && !b.kind.auto_only()
            && !self.combat.lead.contains_key(&bid)
            && b.attackers
                .iter()
                .chain(&b.defenders)
                .any(|a| self.armies.get(*a).is_some_and(|x| x.owner == Some(k)))
    }

    /// Ответ на свиток боя (отчёт 957): «Наблюдать» — авторасчёт на карте, «Веду сам» —
    /// боевой вид: раунды ждут [`fight_deploy`]. Выбор один на бой — вернуться нельзя.
    pub fn battle_lead(&mut self, bid: BattleId, lead: LeadChoice) {
        // морской бой не ведут (Q30)
        let sea = (self.armies.battles.get(&bid)).is_some_and(|b| b.kind.auto_only());
        let lead = if sea { LeadChoice::Watch } else { lead };
        self.combat.lead.insert(bid, lead);
        if lead == LeadChoice::Lead
            && let Some(f) = self.combat.fights.get_mut(&bid)
        {
            f.deployed = false;
        }
    }

    /// Развёртывание кончено: раунды пошли от текущего времени.
    pub fn fight_deploy(&mut self, bid: BattleId) {
        if let Some(f) = self.combat.fights.get_mut(&bid) {
            f.deployed = true;
            f.next_ms = self.armies.time_ms;
        }
    }

    /// Построение бойца `i` (боевой вид: I / Q / W, N / D, E / R, G, F); `None` — бойца нет.
    pub fn battle_formation(&mut self, bid: BattleId, i: usize) -> Option<&mut Formation> {
        self.combat
            .fights
            .get_mut(&bid)?
            .fighters
            .get_mut(i)
            .map(|x| &mut x.formation)
    }

    /// Осада (гонку запасов ведёт Q14/Q17): у голодающего города вторая фаза — запас
    /// `Random(SiegeEndMin…Max) × 100` (exe §3), после неё город сдаётся.
    pub(crate) fn combat_siege_step(&mut self, t: &SimTables, bid: BattleId) {
        let Some(b) = self.armies.battles.get(&bid) else {
            return;
        };
        let Some(s) = b.siege.as_ref() else { return };
        if !s.starving {
            return;
        }
        let supply = s.supply;
        if !self.combat.fights.contains_key(&bid) {
            self.fight_open(bid, true);
        }
        let seed = self.seed;
        let (lo, hi) = t.army.c.siege_end;
        let f = self.combat.fights.get_mut(&bid).unwrap();
        f.starving = true;
        let end = *f.siege_end.get_or_insert_with(|| {
            let mut rng = SimRng::stream(seed, Stream::Battle, (bid as u64) << 24 | 0xff_ffff);
            -(rng.range(lo.max(0) as u64, hi.max(lo).max(0) as u64) as i64 * 100)
        });
        if supply <= end {
            self.fight_finish(t, bid, Side::Attacker);
        }
    }

    /// Штурм из осады (атакующий может штурмовать в любой момент): бой становится `TownAssault` —
    /// гарнизон, стража и башни стен; голод города остаётся в морали защитника.
    pub fn assault_siege(&mut self, t: &SimTables, bid: BattleId) -> Result<(), ArmyError> {
        let guard = {
            let b = self.armies.battles.get(&bid).ok_or(ArmyError::NoBattle)?;
            if b.kind != BattleKind::Siege {
                return Err(ArmyError::NothingToDo);
            }
            self.town_guard(t, b.province)
        };
        let b = self.armies.battles.get_mut(&bid).unwrap();
        let starving = b.siege.as_ref().is_some_and(|s| s.starving);
        b.kind = BattleKind::TownAssault;
        b.town_guard = guard;
        b.siege = None;
        if !self.combat.fights.contains_key(&bid) {
            self.fight_open(bid, true);
        }
        let now = self.armies.time_ms;
        let f = self.combat.fights.get_mut(&bid).unwrap();
        f.starving |= starving;
        f.next_ms = now;
        Ok(())
    }

    // -----------------------------------------------------------------------------------------
    // подкрепления и отступление
    // -----------------------------------------------------------------------------------------

    /// На чьей стороне армия может вступить в бой (своя держава, бунтовщики к бунтовщикам).
    pub fn battle_side_for(&self, bid: BattleId, army: ArmyId) -> Option<Side> {
        let b = self.armies.battles.get(&bid)?;
        let a = self.armies.get(army)?;
        let same = |ids: &[ArmyId]| {
            ids.iter()
                .filter_map(|x| self.armies.get(*x))
                .any(|x| x.owner.is_some() && x.owner == a.owner)
        };
        if a.owner.is_some() && (b.attacker_kingdom == a.owner || same(&b.attackers)) {
            Some(Side::Attacker)
        } else if a.owner.is_some() && (b.defender_kingdom == a.owner || same(&b.defenders)) {
            Some(Side::Defender)
        } else {
            None
        }
    }

    /// Свободные свои армии, которые могут прийти подкреплением в бой `bid` (по расстоянию).
    pub fn reinforcements_for(&self, bid: BattleId, k: usize) -> Vec<ArmyId> {
        let Some(b) = self.armies.battles.get(&bid) else {
            return Vec::new();
        };
        let r = self.combat.rules.reinforce_radius * MPX;
        // к морскому бою — только корабли, к наземному — только с суши (Q30)
        let sea = b.kind == BattleKind::Sea;
        let mut v: Vec<(i64, ArmyId)> = self
            .armies
            .of_kingdom(k)
            .filter(|a| a.in_battle().is_none() && a.men() > 0 && a.at_sea == sea)
            .filter(|a| !self.combat.joining.iter().any(|j| j.0 == a.id))
            .map(|a| (dist_mpx(a.pos, b.pos), a.id))
            .filter(|&(d, _)| d <= r)
            .collect();
        v.sort();
        v.into_iter().map(|(_, a)| a).collect()
    }

    /// «Подкрепления»: армия идёт к бою и вступает, дойдя (рядом — сразу). Дальше
    /// [`CombatRules::reinforce_radius`] — `NoPath`.
    pub fn battle_reinforce(
        &mut self,
        t: &SimTables,
        bid: BattleId,
        army: ArmyId,
    ) -> Result<(), ArmyError> {
        let side = self.battle_side_for(bid, army).ok_or(ArmyError::NotOwner)?;
        let a = self.armies.get(army).ok_or(ArmyError::NoArmy)?;
        if a.in_battle().is_some() {
            return Err(ArmyError::InBattle);
        }
        let d = dist_mpx(a.pos, self.armies.battles[&bid].pos);
        if d > self.combat.rules.reinforce_radius * MPX {
            return Err(ArmyError::NoPath);
        }
        self.march_to_battle(t, bid, army, side)
    }

    /// Армия идёт к бою и вступает за `side`, дойдя (рядом — сразу): приказ игрока «Подкрепления» и ИИ
    /// (exe — приказ 0x2f, `a_fight.s`). Другой приказ по дороге подмогу отменяет.
    pub(crate) fn march_to_battle(
        &mut self,
        t: &SimTables,
        bid: BattleId,
        army: ArmyId,
        side: Side,
    ) -> Result<(), ArmyError> {
        let b = self.armies.battles.get(&bid).ok_or(ArmyError::NoBattle)?;
        let a = self.armies.get(army).ok_or(ArmyError::NoArmy)?;
        if dist_mpx(a.pos, b.pos) <= self.armies.rules.meet_radius * MPX * 3 {
            return self.join_battle(t, bid, army, side);
        }
        let to = Target::Point(b.province, b.pos);
        self.march(t, army, to)?;
        self.combat.joining.retain(|j| j.0 != army);
        self.combat.joining.push((army, bid, side));
        Ok(())
    }

    /// Армия вступает в бой. Пришла к защитникам — бой меняется (`x:57ee70`, `x:5754c0`): осада становится
    /// прорывом (Q36: выручка дерётся вместе с гарнизоном у стен — та же вылазка), грабёж — боем.
    pub(crate) fn join_battle(
        &mut self,
        t: &SimTables,
        bid: BattleId,
        army: ArmyId,
        side: Side,
    ) -> Result<(), ArmyError> {
        self.reinforce(bid, army, side)?;
        if let Some(k) = self.armies.get(army).and_then(|a| a.owner) {
            self.dipl_battle_joined(t, bid, k);
        }
        let b = self.armies.battles.get_mut(&bid).unwrap();
        if side == Side::Defender && b.kind == BattleKind::Plunder {
            // защитник подошёл — грабёж больше не кончается сам
            b.ends_ms = None;
        }
        let siege = b.kind == BattleKind::Siege;
        self.combat.joining.retain(|j| j.0 != army);
        if side == Side::Defender && siege {
            self.sally_siege(t, bid)?;
        }
        Ok(())
    }

    /// Армии на подходе: дошли до боя — вступают; свернувшие с дороги больше не подмога.
    pub(crate) fn combat_joining(&mut self, t: &SimTables, bid: BattleId) {
        let Some(pos) = self.armies.battles.get(&bid).map(|b| b.pos) else {
            return;
        };
        let near = self.armies.rules.meet_radius * MPX * 3;
        let list: Vec<(ArmyId, Side)> = self
            .combat
            .joining
            .iter()
            .filter(|j| j.1 == bid)
            .map(|j| (j.0, j.2))
            .collect();
        for (a, side) in list {
            let Some(x) = self.armies.get(a) else {
                self.combat.joining.retain(|j| j.0 != a);
                continue;
            };
            if x.in_battle().is_some() {
                self.combat.joining.retain(|j| j.0 != a);
                continue;
            }
            if dist_mpx(x.pos, pos) <= near {
                let _ = self.join_battle(t, bid, a, side);
            } else if !x.is_marching()
                || !matches!(x.target, Some(Target::Point(_, at)) if at == pos)
            {
                self.combat.joining.retain(|j| j.0 != a);
            }
        }
    }

    /// «Отступить»: армия больше не дерётся и уходит, когда бой закроется (куда — `fall_back`): одна — через
    /// секунду, а пока дерутся союзники — после них (Q36, `stand_to_leave`). Свои рядом теряют дух
    /// (`retreat_friend`), враги воодушевлены (`retreat_enemy`); вдогонку не бьют: удар получают только те, кто
    /// ещё дерётся (`x:5766f0`, Q32). Если на стороне никого не осталось — бой проигран.
    pub fn battle_retreat(&mut self, t: &SimTables, army: ArmyId) -> Result<(), ArmyError> {
        let bid = self
            .armies
            .get(army)
            .ok_or(ArmyError::NoArmy)?
            .in_battle()
            .ok_or(ArmyError::NoBattle)?;
        self.in_battle_time(bid, |w| w.retreat_from(t, bid, army))
    }

    fn retreat_from(
        &mut self,
        t: &SimTables,
        bid: BattleId,
        army: ArmyId,
    ) -> Result<(), ArmyError> {
        if self.is_leaving(army) {
            return Ok(());
        }
        self.note_fled(bid, army);
        if !self.combat.rules.live {
            return self.retreat(t, army);
        }
        let b = self.armies.battles.get(&bid).ok_or(ArmyError::NoBattle)?;
        // из города и из-под его стен защитник выходит сразу: в exe ему отступать не дают
        if b.garrison && b.defenders.contains(&army) && self.rt_battle(bid).is_none() {
            return self.retreat(t, army);
        }
        if !self.combat.fights.contains_key(&bid) {
            self.stand_to_leave(bid, army);
            return Ok(());
        }
        // realtime-бой: армия бежит к своему краю, из боя выходит, когда уйдёт с поля (Q28)
        if let Some(r) = self.rt_retreat(t, bid, army) {
            return r;
        }
        let b = self.armies.battles[&bid].clone();
        let mut f = self.combat.fights.remove(&bid).unwrap();
        let Some(side) = f.army(army).map(|a| a.side) else {
            self.combat.fights.insert(bid, f);
            self.stand_to_leave(bid, army);
            return Ok(());
        };
        let now = self.armies.time_ms;
        for x in &mut f.fighters {
            if x.src.army() == Some(army) && x.state == FState::Fighting {
                x.state = FState::Left;
            }
        }
        let re_f = t.battle.ev(MoraleKind::RetreatFriend);
        let re_e = t.battle.ev(MoraleKind::RetreatEnemy);
        f.mods.push(TimedMod {
            kind: MoraleKind::RetreatFriend,
            side,
            army: None,
            value: re_f.value(),
            until_ms: now + re_f.time_ms,
        });
        f.mods.push(TimedMod {
            kind: MoraleKind::RetreatEnemy,
            side: other(side),
            army: None,
            value: re_e.value(),
            until_ms: now + re_e.time_ms,
        });
        f.notes.push((f.round, Note::Retreated { side, army }));
        self.write_back(&b, &f);
        self.combat.fights.insert(bid, f);
        self.stand_to_leave(bid, army);
        Ok(())
    }

    // -----------------------------------------------------------------------------------------
    // бойцы
    // -----------------------------------------------------------------------------------------

    pub(crate) fn fight_open(&mut self, bid: BattleId, siege: bool) {
        let now = self.armies.time_ms;
        let started = self.armies.battles.get(&bid).map_or(now, |b| b.started_ms);
        // свиток «I'll Lead» до первого раунда: бой открывается в развёртывании
        let deployed = self.combat.lead.get(&bid) != Some(&LeadChoice::Lead);
        self.combat.fights.insert(
            bid,
            Fight {
                battle: bid,
                round: 0,
                next_ms: now,
                started_ms: started,
                fighters: Vec::new(),
                armies: Vec::new(),
                mods: Vec::new(),
                kills: [0, 0],
                notes: Vec::new(),
                siege_end: None,
                towers: false,
                garrison: false,
                starving: false,
                was_siege: siege,
                deployed,
                rt: None,
            },
        );
    }

    /// Сверить бойцов с армиями боя: новые армии (подкрепления) встают в строй, ушедшие — `Left`;
    /// гарнизон, стража и башни — один раз.
    pub(crate) fn fight_sync(&self, t: &SimTables, b: &Battle, f: &mut Fight) {
        let bt = &t.battle;
        let now = self.armies.time_ms;
        let present: Vec<(ArmyId, Side)> = b
            .attackers
            .iter()
            .map(|&a| (a, Side::Attacker))
            .chain(b.defenders.iter().map(|&a| (a, Side::Defender)))
            .collect();
        for x in &mut f.fighters {
            if let Some(a) = x.src.army()
                && !present.iter().any(|p| p.0 == a)
                && matches!(x.state, FState::Fighting)
            {
                x.state = FState::Left;
            }
        }
        for &(id, side) in &present {
            // ушедшая из прошлого боя у стен (осада → штурм) в строй не вернётся
            if f.armies.iter().any(|a| a.army == id) || self.is_leaving(id) {
                continue;
            }
            let Some(a) = self.armies.get(id) else {
                continue;
            };
            let (king, prince) = match (a.owner, a.marshal) {
                (Some(k), Some(m)) => {
                    let r = self.kingdoms[k].court.get(m).and_then(|kn| kn.royal_role);
                    (
                        r == Some(RoyalRole::King),
                        matches!(r, Some(RoyalRole::Prince(_))),
                    )
                }
                _ => (false, false),
            };
            let camp_ms = a.camp_rest.map_or(0, |c| c.value_ms(now));
            f.armies.push(FightArmy {
                army: id,
                side,
                kingdom: a.owner,
                marshal: a.marshal,
                king,
                prince,
                fallen: false,
                fate: None,
                camp_ms,
                hungry: a.hungry,
            });
            if f.round > 0 {
                f.notes.push((f.round, Note::Reinforced { side, army: id }));
            }
            let mk = |src: Src, unit, men: u32, xp: u32| Fighter {
                side,
                src,
                unit,
                men,
                men0: men,
                losses: Vec::new(),
                level: bt.xp.level(xp),
                state: FState::Fighting,
                morale: bt.levels.base,
                kills: 0,
                kill_xp: 0,
                charged: false,
                joined_round: f.round,
                formation: Formation::default(),
                shock: 0,
                rout_until: 0,
                next_shot: 0,
                pressed_ms: 0,
                shot: 0,
            };
            if a.guard > 0 {
                f.fighters
                    .push(mk(Src::Guard(id), t.army.guard, a.guard, 0));
            }
            for (i, s) in a.squads.iter().enumerate() {
                let d = t.army.def(s.unit);
                if s.men > 0 && (d.ctk_melee > 0 || d.ctk_ranged > 0) {
                    f.fighters
                        .push(mk(Src::Squad(id, i as u16), s.unit, s.men, s.xp));
                }
            }
            for (i, s) in a.engines.iter().enumerate() {
                if s.men > 0 && t.army.def(s.unit).ctk_ranged > 0 {
                    f.fighters
                        .push(mk(Src::Engine(id, i as u16), s.unit, s.men, s.xp));
                }
            }
        }
        // гарнизон и стража (штурм), башни (укреплённый лагерь, переправа, стены города)
        let assault = b.kind == BattleKind::TownAssault;
        if b.garrison && assault && !f.garrison {
            f.garrison = true;
            if let Some(g) = self.armies.garrison(b.province) {
                for (i, s) in g.squads.iter().enumerate() {
                    if s.men > 0 {
                        f.fighters.push(Fighter {
                            side: Side::Defender,
                            src: Src::Garrison(b.province, i as u16),
                            unit: s.unit,
                            men: s.men,
                            men0: s.men,
                            losses: Vec::new(),
                            level: bt.xp.level(s.xp),
                            state: FState::Fighting,
                            morale: bt.levels.base,
                            kills: 0,
                            kill_xp: 0,
                            charged: false,
                            joined_round: f.round,
                            formation: Formation::default(),
                            shock: 0,
                            rout_until: 0,
                            next_shot: 0,
                            pressed_ms: 0,
                            shot: 0,
                        });
                    }
                }
            }
            if b.town_guard > 0
                && let Some(u) = bt.castle_guard
            {
                // Q38: отрядами по полному составу, как в гарнизоне игры
                let size = t.army.def(u).size.max(1);
                let mut left = b.town_guard as u32;
                while left > 0 {
                    let men = left.min(size);
                    left -= men;
                    f.fighters.push(Fighter {
                        side: Side::Defender,
                        src: Src::TownGuard,
                        unit: u,
                        men,
                        men0: men,
                        losses: Vec::new(),
                        level: 0,
                        state: FState::Fighting,
                        morale: bt.levels.base,
                        kills: 0,
                        kill_xp: 0,
                        charged: false,
                        joined_round: f.round,
                        formation: Formation::default(),
                        shock: 0,
                        rout_until: 0,
                        next_shot: 0,
                        pressed_ms: 0,
                        shot: 0,
                    });
                }
            }
        }
        let towers = matches!(
            b.kind,
            BattleKind::FortifiedCampAssault | BattleKind::RiverCross
        ) || (assault && self.has_walls(t, b.province));
        if towers && !f.towers {
            f.towers = true;
            // Q17: башни штурма — по постройкам замка (`BUILDING_TOWERS`), иначе `TOWERS` Q15
            let units = self.siege_towers(t, b).unwrap_or_else(|| {
                bt.tower
                    .map(|u| vec![u; self.combat.rules.towers as usize])
                    .unwrap_or_default()
            });
            {
                for (i, &u) in units.iter().enumerate() {
                    f.fighters.push(Fighter {
                        side: Side::Defender,
                        src: Src::Tower(i as u16),
                        unit: u,
                        men: 1,
                        men0: 1,
                        losses: Vec::new(),
                        level: 0,
                        state: FState::Fighting,
                        morale: bt.levels.max,
                        kills: 0,
                        kill_xp: 0,
                        charged: false,
                        joined_round: f.round,
                        formation: Formation::default(),
                        shock: 0,
                        rout_until: 0,
                        next_shot: 0,
                        pressed_ms: 0,
                        shot: 0,
                    });
                }
            }
        }
    }

    /// Потери бойцов — в отряды армий и гарнизона (живые числа для панели и фигур).
    pub(crate) fn write_back(&mut self, b: &Battle, f: &Fight) {
        for x in &f.fighters {
            let men = if x.state == FState::Surrendered {
                0
            } else {
                x.men
            };
            match x.src {
                Src::Squad(a, i) => {
                    if let Some(s) = self
                        .armies
                        .armies
                        .get_mut(&a)
                        .and_then(|a| a.squads.get_mut(i as usize))
                    {
                        s.men = men;
                    }
                }
                Src::Engine(a, i) => {
                    if let Some(s) = self
                        .armies
                        .armies
                        .get_mut(&a)
                        .and_then(|a| a.engines.get_mut(i as usize))
                    {
                        s.men = men;
                    }
                }
                Src::Guard(a) => {
                    if let Some(a) = self.armies.armies.get_mut(&a) {
                        a.guard = men;
                    }
                }
                Src::Garrison(p, i) => {
                    if let Some(s) = self
                        .armies
                        .garrisons
                        .get_mut(p as usize - 1)
                        .and_then(|g| g.squads.get_mut(i as usize))
                    {
                        s.men = men;
                    }
                }
                Src::TownGuard | Src::Tower(_) => {}
            }
        }
        let _ = b;
    }

    // -----------------------------------------------------------------------------------------
    // мораль
    // -----------------------------------------------------------------------------------------

    /// Держава бойца (гарнизон и стража — защитник).
    fn fighter_kingdom(&self, b: &Battle, f: &Fight, x: &Fighter) -> Option<usize> {
        match x.src.army() {
            Some(a) => f.army(a).and_then(|a| a.kingdom),
            None => b.defender_kingdom,
        }
    }

    /// Обстоятельства боя для навыков маршала армии `a` (Q9 `BattleContext`).
    pub(crate) fn battle_ctx(&self, b: &Battle, f: &Fight, a: &FightArmy) -> BattleContext {
        let enemy = other(a.side);
        let enemy_rebels = f
            .armies
            .iter()
            .any(|e| e.side == enemy && e.kingdom.is_none());
        let enemy_kingdom = match enemy {
            Side::Attacker => b.attacker_kingdom,
            Side::Defender => b.defender_kingdom,
        };
        let faith = |k: Option<usize>| k.map(|k| self.kingdoms[k].religion.faith());
        BattleContext {
            enemy_territory: self.on_hostile_land(b, a.kingdom),
            at_sea: b.kind == BattleKind::Sea,
            vs_other_religion: !enemy_rebels
                && faith(a.kingdom).is_some()
                && faith(enemy_kingdom).is_some()
                && faith(a.kingdom) != faith(enemy_kingdom),
            // ночной бой (Q16): Ночной охотник маршала получает свой процент
            night: b.night,
            vs_rebels: enemy_rebels,
            tactical: matches!(
                b.kind,
                BattleKind::CampAssault | BattleKind::FortifiedCampAssault | BattleKind::RiverCross
            ),
        }
    }

    /// Земля державы, с которой `k` воюет (`x:5f4970`: просто чужой мало).
    fn on_hostile_land(&self, b: &Battle, k: Option<usize>) -> bool {
        let owner = self.province(b.province).and_then(|p| p.owner);
        k.zip(owner)
            .is_some_and(|(k, o)| k != o && self.at_war(k, o))
    }

    /// Страх маршала, от чьей армии осталась одна гвардия (`x:5639d0`); прочие рыцари и бунтовщики — 0.
    fn lone_marshal_dread(&self, a: ArmyId) -> i64 {
        let lone = self.armies.get(a).is_some_and(|a| {
            a.squads.is_empty()
                && a.engines.is_empty()
                && (a.owner.zip(a.marshal))
                    .and_then(|(k, m)| self.kingdoms[k].court.get(m))
                    .is_some_and(|m| m.profession == Profession::Marshal)
        });
        if lone { 8 } else { 0 }
    }

    pub(crate) fn edge(&self, a: ArmyId) -> Edge {
        self.combat.edges.get(&a).copied().unwrap_or_default()
    }

    /// Постоянная часть морали бойца `i` без перевеса сил: база 10, юнит, вожди и навыки маршалов, вера,
    /// преимущества, Стратегия короля, голод, море, лагерь, недавние победы. Общая для раундов Q15 и
    /// realtime-боя Q28.
    pub(crate) fn morale_standing(&self, t: &SimTables, b: &Battle, f: &Fight, i: usize) -> i64 {
        let bt = &t.battle;
        let ev = |k| bt.ev(k);
        let x = &f.fighters[i];
        let now = self.armies.time_ms;
        let side = x.side;
        let mut m = bt.levels.base;
        // юнит (−2…+2 по строке unit_type)
        m += ev(MoraleKind::UnitType).clamp(t.army.def(x.unit).morale);
        // гвардия маршала (knight 3…5: король — верхний край)
        let own_army = x.src.army().and_then(|a| f.army(a));
        if let Src::Guard(_) = x.src {
            let e = ev(MoraleKind::Knight);
            m += if own_army.is_some_and(|a| a.king) {
                e.max
            } else {
                e.min
            };
        }
        // маршалы на ногах: с живой гвардией
        let alive = |s: Side| f.chiefs(s);
        // навыки: Отец солдатам / Завоеватель / Адмирал / Фанатик — лучший маршал стороны; Грозный врага
        let lead = alive(side)
            .map(|a| {
                self.edge(a.army)
                    .bonuses()
                    .morale_in(self.battle_ctx(b, f, a))
            })
            .max()
            .unwrap_or(0);
        let dread = alive(other(side))
            .map(|a| self.edge(a.army).enemy_morale)
            .min()
            .unwrap_or(0)
            .min(0);
        m += lead + dread;
        // держава: вера (modifiers.in2 morale), «Великое завоевание», Стратегия короля (exe §5)
        if let Some(k) = self.fighter_kingdom(b, f, x) {
            m += t.religion_mod(self.kingdoms[k].religion).morale;
            m += self.advantage_effects(t, k).army_morale;
            m += self.army_morale_bonus(k);
        }
        // `enemy_teritory`: на земле врага — минус уровень его цитадели от нуля, 0…3 (`x:5639d0`, `x:581960`)
        if let Some(k) = own_army.and_then(|a| a.kingdom)
            && self.on_hostile_land(b, Some(k))
            && let Some(p) = self.province(b.province)
        {
            m -= p.town.castle_level() as i64 - 1;
            // маршал без единого отряда на земле врага — ещё −8 (`x:55ed90`: класс вождя 1, отрядов < 2 с гвардией)
            m -= own_army.map_or(0, |a| self.lone_marshal_dread(a.army));
        }
        // голод −4: и армии без еды, и гарнизону голодного города; −6 — лишь пока идёт сама осада, а там мораль ничего
        // не решает (`x:5639d0`, `x:698cf0`)
        let town = side == Side::Defender && f.starving && x.src.army().is_none();
        if town || own_army.is_some_and(|a| a.hungry) {
            m += ev(MoraleKind::Hunger).min;
        }
        // на море
        if b.kind == BattleKind::Sea {
            m += ev(MoraleKind::InSea).max;
        }
        // лагерь (camping 0…5 за 300 с стоянки)
        if let Some(a) = own_army
            && a.camp_ms > 0
        {
            let c = ev(MoraleKind::Camping);
            let full = c.time_ms.max(1);
            m += c.clamp(c.max * a.camp_ms.min(full) as i64 / full as i64);
        }
        // вне боя: победы (battle_won до +6) и взятие замка (+3) за 10 минут
        let army = x.src.army();
        let mut by_kind: BTreeMap<MoraleKind, i64> = BTreeMap::new();
        if let Some(a) = army {
            for md in self.combat.army_mods.get(&a).into_iter().flatten() {
                if md.until_ms > now {
                    *by_kind.entry(md.kind).or_default() += md.value;
                }
            }
        }
        for (k, sum) in by_kind {
            m += ev(k).capped(sum);
        }
        m
    }

    /// Вождь стороны дерётся сам: `king_fight` +5 или `knight_fight` +3 всей стороне. Только realtime: вне тактического
    /// боя условие «у гвардии здоровья меньше, чем у одного бойца» не выполняется никогда (`x:563d77`).
    pub(crate) fn morale_chief(&self, t: &SimTables, f: &Fight, side: Side) -> i64 {
        if f.chiefs(side).any(|a| a.king) {
            t.battle.ev(MoraleKind::KingFight).max
        } else if f.chiefs(side).next().is_some() {
            t.battle.ev(MoraleKind::KnightFight).max
        } else {
            0
        }
    }

    /// Мораль бойца `i` сейчас: база 10 + события `morale.csv` + юнит, вера, преимущества, Стратегия
    /// короля, навыки маршалов; итог — в `0…10` (`morale.in2`).
    pub fn fighter_morale(&self, t: &SimTables, b: &Battle, f: &Fight, i: usize) -> i64 {
        let bt = &t.battle;
        let ev = |k| bt.ev(k);
        let x = &f.fighters[i];
        let now = self.armies.time_ms;
        let side = x.side;
        let army = x.src.army();
        let mut m = self.morale_standing(t, b, f, i);
        // перевес: полные отряды обеих сторон, линейно 100 % → 300 % в 0 → ±2 с округлением (`x:5639d0`, `x:4d9d70`)
        let full = |s: Side| -> i64 {
            f.fighters
                .iter()
                .filter(|x| x.side == s && x.state == FState::Fighting && x.src.targetable())
                .map(|x| x.men as i64 * 100 / t.army.def(x.unit).size.max(1) as i64)
                .sum()
        };
        let (mine, theirs) = (full(side), full(other(side)));
        if mine > 0 && theirs > 0 {
            let o = ev(MoraleKind::Outnumber);
            let (pct, edge) = if mine >= theirs {
                (mine * 100 / theirs, o.max)
            } else {
                (theirs * 100 / mine, o.min)
            };
            let d = edge * (pct.min(300) - 100);
            m += (d + 100 * d.signum()) / 200;
        }
        // потери за последние 30 с против полного отряда (loses 0…−10, `x:691650`)
        let l = ev(MoraleKind::Loses);
        let lost: u32 = (x.losses.iter())
            .filter(|(at, _)| at + l.time_ms > now)
            .map(|(_, n)| n)
            .sum();
        m += l.clamp(l.max * lost as i64 / t.army.def(x.unit).size.max(1) as i64);
        // события боя: бегство, сдача, отступление, гибель маршала / короля
        let mut by_kind: BTreeMap<MoraleKind, i64> = BTreeMap::new();
        for md in &f.mods {
            if md.side == side && md.until_ms > now && (md.army.is_none() || md.army == army) {
                *by_kind.entry(md.kind).or_default() += md.value;
            }
        }
        for (k, sum) in by_kind {
            m += ev(k).capped(sum);
        }
        // слом морали клином (Wedge, Q16): −2 на удар, восстанавливается по 1 за раунд
        m += x.shock;
        m.clamp(bt.levels.min, bt.levels.max)
    }

    // -----------------------------------------------------------------------------------------
    // раунд
    // -----------------------------------------------------------------------------------------

    fn approach_rounds(&self, b: &Battle) -> u32 {
        let r = &self.combat.rules;
        match b.kind {
            BattleKind::RiverCross => r.river_approach_rounds,
            // лагерь застигнут врасплох, на море корабли сцепляются сразу
            BattleKind::CampAssault | BattleKind::Sea => 0,
            _ => r.approach_rounds,
        }
    }

    /// Один раунд боя `bid`.
    fn fight_round(&mut self, t: &SimTables, bid: BattleId) {
        let Some(b) = self.armies.battles.get(&bid).cloned() else {
            return;
        };
        let mut f = self.combat.fights.remove(&bid).unwrap();
        self.fight_sync(t, &b, &mut f);
        let now = self.armies.time_ms;
        let bt = &t.battle;
        // слом морали клином восстанавливается по 1 за раунд (Q16)
        for x in &mut f.fighters {
            if x.shock < 0 {
                x.shock += 1;
            }
            x.losses
                .retain(|(at, _)| at + bt.ev(MoraleKind::Loses).time_ms > now);
        }
        // 1. мораль, бегство и сдача (решения по морали начала раунда — порядок обхода не важен)
        let morale: Vec<i64> = (0..f.fighters.len())
            .map(|i| self.fighter_morale(t, &b, &f, i))
            .collect();
        let mut mods = Vec::new();
        for (i, &m) in morale.iter().enumerate() {
            let x = &mut f.fighters[i];
            x.morale = m;
            if x.state != FState::Fighting || !x.src.targetable() {
                continue;
            }
            // с корабля не бегут и не сдаются: на море мораль ничего не решает (Q30, `x:698cf0`)
            if b.kind == BattleKind::Sea {
                continue;
            }
            let (side, unit, army) = (x.side, x.unit, x.src.army());
            let ev = |k: MoraleKind| bt.ev(k);
            // бегство кончилось (минута прошла или отряд достали врукопашную). Мораль сверяют раз в секунду, удары —
            // дважды (`x:56b6d0`, `x:57f610`): половина настигнутых успевает ответить до новой сверки. У
            // `map_rules` оба удара секунды идут подряд, и отвечает настигнутый первым
            let again = x.routed();
            if again && x.rout_until <= now {
                if !self.combat.rules.map_rules
                    && m > bt.levels.surrender
                    && !(f.round as usize + i).is_multiple_of(2)
                {
                    continue;
                }
                x.rout_until = 0;
            }
            if m <= bt.levels.surrender {
                x.state = FState::Surrendered;
                f.notes.push((f.round, Note::Surrendered { side, unit }));
                let (sf, se) = (
                    ev(MoraleKind::SurrenderFriend),
                    ev(MoraleKind::SurrenderEnemy),
                );
                mods.push(TimedMod {
                    kind: MoraleKind::SurrenderFriend,
                    side,
                    army,
                    value: sf.value(),
                    until_ms: now + sf.time_ms,
                });
                mods.push(TimedMod {
                    kind: MoraleKind::SurrenderEnemy,
                    side: other(side),
                    army: None,
                    value: se.value(),
                    until_ms: now + se.time_ms,
                });
            } else if m <= bt.levels.retreat
                && !x.routed()
                // «Стоять насмерть» (G, Q16): отказ от отступления — бегства нет, сдача есть
                && !x.formation.stand_ground
            {
                x.rout_until = now + ROUT_MS;
                // тот же отряд дрогнул снова — в ход боя второй раз не пишем
                if !again {
                    f.notes.push((f.round, Note::Fled { side, unit }));
                }
                let (ff, fe) = (ev(MoraleKind::FleeFriend), ev(MoraleKind::FleeEnemy));
                mods.push(TimedMod {
                    kind: MoraleKind::FleeFriend,
                    side,
                    army: None,
                    value: ff.value(),
                    until_ms: now + ff.time_ms,
                });
                mods.push(TimedMod {
                    kind: MoraleKind::FleeEnemy,
                    side: other(side),
                    army: None,
                    value: fe.value(),
                    until_ms: now + fe.time_ms,
                });
            }
        }
        f.mods.extend(mods);
        f.mods.retain(|m| m.until_ms > now);
        // гвардия сдалась — маршал в плену, его армия бежит
        let mut rng = SimRng::stream(
            self.seed,
            Stream::Battle,
            (bid as u64) << 24 | f.round as u64,
        );
        for ai in 0..f.armies.len() {
            let a = f.armies[ai].clone();
            if a.marshal.is_none() || a.fallen {
                continue;
            }
            let guard = f.fighters.iter().find(|x| x.src == Src::Guard(a.army));
            if guard.is_some_and(|g| g.state == FState::Surrendered) {
                self.marshal_falls(t, &mut f, ai, Fate::Captured, now);
            }
        }
        // 2. конец боя?
        let (att, def) = (f.stands(Side::Attacker), f.stands(Side::Defender));
        // у морского боя предела времени нет (Q30)
        let timeout = b.kind != BattleKind::Sea && now >= f.started_ms + self.combat.rules.max_ms;
        let winner = match (att, def) {
            (true, true) if !timeout => None,
            (true, false) => Some(Side::Attacker),
            _ => Some(Side::Defender),
        };
        if let Some(w) = winner {
            self.write_back(&b, &f);
            self.combat.fights.insert(bid, f);
            self.fight_finish(t, bid, w);
            return;
        }
        // 3. удары (на море — своя формула и такт, Q30: `battle_sea`)
        let salt = f.round as u64;
        let (fallen, round_ms) = if b.kind == BattleKind::Sea {
            (self.sea_strikes(t, &b, &mut f, salt), SEA_ROUND_MS)
        } else if self.combat.rules.map_rules {
            let fallen = self.land_strikes(t, &b, &mut f, salt);
            (fallen, self.combat.rules.round_ms)
        } else {
            let strikes = self.plan_strikes(t, &b, &f);
            let fallen = self.resolve_strikes(t, &b, &mut f, &strikes, salt);
            (fallen, self.combat.rules.round_ms)
        };
        for ai in fallen {
            let fate = if rng.chance_pct(self.combat.rules.capture_pct) {
                Fate::Captured
            } else {
                Fate::Killed
            };
            self.marshal_falls(t, &mut f, ai, fate, now);
        }
        self.write_back(&b, &f);
        f.round += 1;
        f.next_ms = now + round_ms;
        self.combat.fights.insert(bid, f);
    }

    /// Маршал пал (`fate`): армия бежит, своя сторона — `knight_death` −3 на 3 мин (король —
    /// `king_death` −7 на 5 мин). Второй маршал стороны дерётся дальше.
    pub(crate) fn marshal_falls(
        &self,
        t: &SimTables,
        f: &mut Fight,
        ai: usize,
        fate: Fate,
        now: u64,
    ) {
        let a = &mut f.armies[ai];
        if a.fallen {
            return;
        }
        a.fallen = true;
        a.fate = Some(fate);
        let (id, side, king) = (a.army, a.side, a.king);
        if fate != Fate::Survives {
            let k = if king {
                MoraleKind::KingDeath
            } else {
                MoraleKind::KnightDeath
            };
            let e = t.battle.ev(k);
            f.mods.push(TimedMod {
                kind: k,
                side,
                army: None,
                value: e.value(),
                until_ms: now + e.time_ms,
            });
        }
        f.notes.push((
            f.round,
            Note::MarshalFell {
                side,
                army: id,
                fate,
                king,
            },
        ));
        for x in &mut f.fighters {
            if x.src.army() == Some(id) && x.state == FState::Fighting {
                x.state = FState::Fled;
            }
        }
    }

    /// Кто кого бьёт в этом раунде: ближний бой по «полосам» (k-й отряд — k-й цели врага, лишние —
    /// во фланг ×1,1 и тыл ×1,2), стрелки — по самому многочисленному врагу; стрелки под ударом —
    /// врукопашную. В раунды сближения бьют только стрелки (на переправе атакующий на плотах не стреляет).
    pub(crate) fn plan_strikes(&self, t: &SimTables, b: &Battle, f: &Fight) -> Vec<Strike> {
        let bt = &t.battle;
        let at = &t.army;
        let melee_phase = f.round >= self.approach_rounds(b);
        let now = self.armies.time_ms;
        // бежавший по морали — цель, но сам не бьёт (`x:5768e0`: время удара впереди; `x:6926f0`: статус цели не важен)
        let fighting = |i: &usize| f.fighters[*i].state == FState::Fighting;
        let strikes = |i: &usize| fighting(i) && f.fighters[*i].rout_until <= now;
        let is_ranged = |i: usize| {
            let x = &f.fighters[i];
            !x.src.targetable() || (bt.unit(x.unit).ranged && at.def(x.unit).ctk_ranged > 0)
        };
        let mut out = Vec::new();
        let mut engaged = vec![None::<usize>; f.fighters.len()];
        for side in [Side::Attacker, Side::Defender] {
            let enemy = other(side);
            let mut targets: Vec<usize> = (0..f.fighters.len())
                .filter(fighting)
                .filter(|&i| f.fighters[i].side == enemy && f.fighters[i].src.targetable())
                .collect();
            targets.sort_by_key(|&i| (is_ranged(i), i));
            if targets.is_empty() || !melee_phase {
                continue;
            }
            // гвардия за строем (`GUARD_BEHIND`): до неё доходят ударные отряды сверх фронта, фланга и
            // тыла каждого отряда строя; строя нет — бьют гвардию
            let is_guard = |i: &usize| matches!(f.fighters[*i].src, Src::Guard(_));
            let (guards, line): (Vec<usize>, Vec<usize>) = if self.combat.rules.guard_behind {
                targets.iter().partition(|i| is_guard(i))
            } else {
                (Vec::new(), targets.clone())
            };
            let strikers: Vec<usize> = (0..f.fighters.len())
                .filter(strikes)
                .filter(|&i| {
                    let x = &f.fighters[i];
                    x.side == side && !is_ranged(i) && at.def(x.unit).ctk_melee > 0
                })
                .collect();
            let mut hits = vec![0i64; f.fighters.len()];
            for (k, &s) in strikers.iter().enumerate() {
                let tg = if line.is_empty() {
                    guards[k % guards.len()]
                } else if guards.is_empty() || k < line.len() * 3 {
                    line[k % line.len()]
                } else {
                    guards[(k - line.len() * 3) % guards.len()]
                };
                let rank = hits[tg];
                hits[tg] += 1;
                if engaged[tg].is_none() {
                    engaged[tg] = Some(s);
                }
                let mut rank_pct = match rank {
                    0 => 100,
                    1 => 110,
                    _ => 120,
                };
                // Square защищает фланги и тыл (руководство с. 41, Q16)
                if f.fighters[tg].formation.kind == FormKind::Square {
                    rank_pct -= self.combat.rules.square_flank_pct;
                }
                out.push(Strike {
                    by: s,
                    at: tg,
                    ranged: false,
                    rank_pct: rank_pct.max(100),
                });
            }
        }
        for i in (0..f.fighters.len()).filter(strikes) {
            if !is_ranged(i) {
                continue;
            }
            let x = &f.fighters[i];
            if !melee_phase && b.kind == BattleKind::RiverCross && x.side == Side::Attacker {
                continue; // на плотах
            }
            if let Some(by) = engaged[i]
                && at.def(x.unit).ctk_melee > 0
            {
                out.push(Strike {
                    by: i,
                    at: by,
                    ranged: false,
                    rank_pct: 100,
                });
                continue;
            }
            // «Не стрелять» (F, Q16): залпов нет — врукопашную отбитое выше
            if x.formation.hold_fire {
                continue;
            }
            let enemy = other(x.side);
            let tg = (0..f.fighters.len())
                .filter(fighting)
                .filter(|&j| f.fighters[j].side == enemy && f.fighters[j].src.targetable())
                .max_by_key(|&j| (f.fighters[j].men, std::cmp::Reverse(j)));
            if let Some(tg) = tg {
                out.push(Strike {
                    by: i,
                    at: tg,
                    ranged: true,
                    rank_pct: 100,
                });
            }
        }
        out
    }

    /// Шанс одного удара, ‰ (exe-notes §1): `eff` × уровни × бонусы стороны × позиция × натиск × лес /
    /// высота / стена.
    pub(crate) fn strike_chance(
        &self,
        t: &SimTables,
        b: &Battle,
        f: &Fight,
        s: &Strike,
        charge: Option<i64>,
    ) -> i64 {
        let Strike {
            by,
            at: at_i,
            ranged,
            rank_pct,
        } = *s;
        let bt = &t.battle;
        let (a, tg) = (&f.fighters[by], &f.fighters[at_i]);
        let eff = if ranged {
            bt.eff_ranged[a.unit as usize][tg.unit as usize]
        } else {
            bt.eff_melee[a.unit as usize][tg.unit as usize]
        };
        let mut c = level_chance(eff, a.level, tg.level);
        // навыки маршала армии: Ночной охотник, Железный кулак, Тактика, Адмирал; гвардия — Турниры
        if let Some(id) = a.src.army()
            && let Some(fa) = f.army(id)
        {
            let e = self.edge(id);
            let mut pct = e.bonuses().attack_pct_in(self.battle_ctx(b, f, fa));
            // Q18: звёздный бонус знаменитого мятежника (вместо навыков маршала)
            if let Some(x) = self.armies.armies.get(&id) {
                pct += x.attack_pct;
            }
            if matches!(a.src, Src::Guard(_)) {
                pct += e.guard_attack_pct;
            }
            if ranged {
                pct += e.ranged_damage_pct + e.arrows_pct;
            }
            c = c * (100 + pct) / 100;
        }
        // великая держава держит удар лучше
        c = c * 100 / (100 + self.side_guard_pct(t, b, tg.side));
        let ua = bt.unit(a.unit);
        let ut = bt.unit(tg.unit);
        let forest = b.terrain == Terrain::Forest;
        let r = &self.combat.rules;
        let (fa, ft) = (a.formation, tg.formation);
        if ranged {
            if forest {
                c /= 2;
            }
            // обычные стрелки на высоте (exe: ±150, вверх до ×1,5, вниз до ×0,75); защитник выше
            let d = match b.terrain {
                Terrain::Hills => self.combat.rules.hill_height,
                Terrain::Mountains => self.combat.rules.mountain_height,
                _ => 0,
            };
            if d > 0 && ua.ranged && !ua.machine {
                let d = d.min(150);
                c = if a.side == Side::Defender {
                    c * (100 + d / 3).min(150) / 100
                } else {
                    c * (100 - d / 6).max(75) / 100
                };
            }
            let on_wall = matches!(tg.src, Src::Garrison(..) | Src::TownGuard)
                && b.kind == BattleKind::TownAssault
                && self.has_walls(t, b.province)
                && !self.siege_sally(b.id);
            if on_wall {
                c = c * self.combat.rules.wall_ranged_pct / 100;
            }
            // построения и небо (Q16): шеренги стрелков, плотность цели, ночь, погода
            if fa.kind == FormKind::Line {
                c = c * (100 + r.line_arrow_pct) / 100;
            }
            c = c * match ft.density {
                Density::Narrow => 100 + r.density_arrow_pct,
                Density::Wide => 100 - r.density_arrow_pct,
                Density::Normal => 100,
            } / 100;
            if b.night {
                c = c * r.night_ranged_pct / 100;
            }
            if b.weather != Weather::Clear {
                c = c * (100 - r.weather_ranged_pct) / 100;
            }
        } else {
            c = c * rank_pct / 100;
            // Q17: через целые стены — бой у ворот или по лестницам (`WALL_ACCESS` / `LADDER_ACCESS`)
            let mounted = if a.side == Side::Attacker {
                ua.mounted
            } else {
                ut.mounted
            };
            c = c * self.siege_melee_pct(t, b, mounted) / 100;
            if let Some(v) = charge {
                let share = self.combat.rules.charge_share_pct.clamp(0, 100);
                c = c * (100 + (charge_pct(v) - 100) * share / 100) / 100;
            }
            if forest {
                if ut.special.defence_low_in_forest {
                    c = c * 13 / 10;
                }
                if ut.special.defence_hi_in_forest {
                    c = c * 10 / 13;
                }
                if ua.special.attack_hi_in_forest {
                    c = c * 13 / 10;
                }
                if ua.special.attack_low_in_forest {
                    c = c * 10 / 13;
                }
            }
            // построения и небо (Q16): плотность, шеренги копий, квадрат против конницы,
            // натиск клина, конница в лесу, ночь
            c = c * match fa.density {
                Density::Narrow => 100 + r.density_melee_pct,
                Density::Wide => 100 - r.density_melee_pct,
                Density::Normal => 100,
            } / 100;
            if fa.kind == FormKind::Line && ua.spear {
                c = c * (100 + r.line_spear_pct) / 100;
            }
            if (ua.mounted || ua.special.autocharge) && ft.kind == FormKind::Square {
                c = c * (100 - r.square_cav_pct) / 100;
            }
            if charge.is_some() && fa.kind == FormKind::Wedge {
                c = c * (100 + r.wedge_charge_pct) / 100;
            }
            if forest && ua.mounted {
                c = c * (100 - r.forest_mounted_pct) / 100;
            }
            if b.night {
                c = c * r.night_melee_pct / 100;
            }
        }
        c.max(0)
    }

    /// Бросить удары (каждый боец отряда — один бросок `Random(0..999) < шанс`), вычесть убитых
    /// одновременно. Возвращает армии, чья гвардия перебита в этом раунде (маршал пал).
    pub(crate) fn resolve_strikes(
        &self,
        t: &SimTables,
        b: &Battle,
        f: &mut Fight,
        strikes: &[Strike],
        salt: u64,
    ) -> Vec<usize> {
        let bt = &t.battle;
        let now = self.armies.time_ms;
        let mut rng = SimRng::stream(
            self.seed,
            Stream::Battle,
            (f.battle as u64) << 24 ^ salt.wrapping_mul(0x9e37) ^ 0x5a5a,
        );
        let mut dealt = vec![0u32; f.fighters.len()];
        let mut by_hits: Vec<(usize, usize, u32, bool)> = Vec::new();
        for s in strikes {
            let (unit, men, form, charged) = {
                let a = &f.fighters[s.by];
                (a.unit, a.men, a.formation, a.charged)
            };
            let charge = (!s.ranged
                && !charged
                && (bt.unit(unit).mounted || bt.unit(unit).special.autocharge))
                .then(|| rng.below(1001) as i64);
            let c = self.strike_chance(t, b, f, s, charge);
            let mut k = 0u32;
            for _ in 0..men {
                if (rng.below(1000) as i64) < c {
                    k += 1;
                }
            }
            if charge.is_some() {
                f.fighters[s.by].charged = true;
            }
            // удар врукопашную, даже мимо, возвращает бегущих в бой (`x:691f00`)
            let hit = &mut f.fighters[s.at];
            if !s.ranged && hit.rout_until > now {
                hit.rout_until = now;
            }
            if k > 0 {
                // клин (W, Q16): конница ломает мораль цели
                let wedge = !s.ranged && bt.unit(unit).mounted && form.kind == FormKind::Wedge;
                by_hits.push((s.by, s.at, k, wedge));
            }
        }
        // одновременно: каждой цели — не больше её бойцов, в порядке ударов
        let mut fallen = Vec::new();
        for (by, at_i, k, wedge) in by_hits {
            let room = f.fighters[at_i].men.saturating_sub(dealt[at_i]);
            let k = k.min(room);
            if k == 0 {
                continue;
            }
            dealt[at_i] += k;
            if wedge && f.fighters[at_i].src.targetable() {
                let shock = -self.combat.rules.wedge_shock;
                f.fighters[at_i].shock = f.fighters[at_i].shock.min(shock);
            }
            let side = f.fighters[by].side;
            f.kills[side_index(side)] += k;
            let x = &mut f.fighters[by];
            x.kills += k;
            x.kill_xp += k * bt.xp.kill;
            if dealt[at_i] == f.fighters[at_i].men
                && let Src::Guard(army) = f.fighters[at_i].src
                && let Some(ai) = f.armies.iter().position(|a| a.army == army)
            {
                // последний удар по гвардии — убийство рыцаря / принца / короля
                let fa = &f.armies[ai];
                let bonus = if fa.king {
                    bt.xp.king
                } else if fa.prince {
                    bt.xp.prince
                } else {
                    bt.xp.noble
                };
                if fa.marshal.is_some() && !fa.fallen {
                    f.fighters[by].kill_xp += bonus;
                    fallen.push(ai);
                }
            }
        }
        for (i, d) in dealt.into_iter().enumerate() {
            if d == 0 {
                continue;
            }
            let x = &mut f.fighters[i];
            let d = d.min(x.men);
            x.men -= d;
            x.losses.push((now, d));
            if x.men == 0 && x.state == FState::Fighting {
                x.state = FState::Dead;
                let (side, unit) = (x.side, x.unit);
                f.notes.push((f.round, Note::Destroyed { side, unit }));
            }
        }
        fallen
    }

    // -----------------------------------------------------------------------------------------
    // исход
    // -----------------------------------------------------------------------------------------

    /// Закрыть бой Q15: Лекарь, опыт отрядов (бой 300 / штурм 500 / осада 200 + убитые, Мастерства),
    /// опыт маршалов (в очередь `pending_xp`), поправки морали победителям, отчёт, затем
    /// `finish_battle` Q14 (судьбы маршалов, взятие города, грабёж, счастье провинции, отход).
    pub(crate) fn fight_finish(&mut self, t: &SimTables, bid: BattleId, winner: Side) {
        let secs = self.battle_secs(bid);
        self.settle_hold(bid);
        let Some(b) = self.armies.battles.get(&bid).cloned() else {
            self.combat.fights.remove(&bid);
            return;
        };
        let mut f = self.combat.fights.remove(&bid).unwrap_or(Fight {
            battle: bid,
            round: 0,
            next_ms: 0,
            started_ms: b.started_ms,
            fighters: Vec::new(),
            armies: Vec::new(),
            mods: Vec::new(),
            kills: [0, 0],
            notes: Vec::new(),
            siege_end: None,
            towers: false,
            garrison: false,
            starving: false,
            was_siege: b.kind == BattleKind::Siege,
            deployed: true,
            rt: None,
        });
        let bt = &t.battle;
        let now = self.armies.time_ms;
        let rules = self.combat.rules.clone();
        // судьбы: павшие — по броску; гвардия сдалась — плен; армии без гвардии на проигравшей
        // стороне, перебитые целиком, — маршал погиб с ними
        let mut fates = Vec::new();
        for a in &f.armies {
            if a.marshal.is_none() {
                continue;
            }
            let fate = a.fate.unwrap_or(Fate::Survives);
            fates.push((a.army, fate));
        }
        // Лекарь: доля потерь победителя возвращается
        let mut healed = [0u32; 2];
        for x in &mut f.fighters {
            if x.side != winner || matches!(x.state, FState::Surrendered) || !x.src.targetable() {
                continue;
            }
            let Some(a) = x.src.army() else { continue };
            let pct = self.combat.edges.get(&a).map_or(0, |e| e.recover_pct);
            if pct > 0 && x.men0 > x.men {
                let back = (x.men0 - x.men) * pct.clamp(0, 100) as u32 / 100;
                x.men += back;
                healed[side_index(winner)] += back;
                if x.men > 0 && x.state == FState::Dead {
                    x.state = FState::Fighting;
                }
            }
        }
        // опыт отрядов
        let base = if b.kind == BattleKind::TownAssault {
            bt.xp.assault
        } else if b.kind == BattleKind::Siege || (f.was_siege && f.fighters.is_empty()) {
            bt.xp.siege
        } else {
            bt.xp.battle
        };
        let mut xp_sum = [0u32; 2];
        let mut promoted = [0u32; 2];
        let mut army_kill_xp: BTreeMap<ArmyId, u32> = BTreeMap::new();
        let mut gains: Vec<(Src, u32)> = Vec::new();
        for x in &f.fighters {
            if let Some(a) = x.src.army() {
                *army_kill_xp.entry(a).or_default() += x.kill_xp;
            }
            if x.men == 0 || matches!(x.state, FState::Surrendered) {
                continue;
            }
            if !matches!(x.src, Src::Squad(..) | Src::Garrison(..) | Src::Engine(..)) {
                continue;
            }
            let mut g = x.kill_xp;
            if rules.xp_both_sides || x.side == winner {
                g += base;
            }
            if let Some(a) = x.src.army()
                && let Some(cls) = bt.unit(x.unit).class
            {
                let m = self.edge(a).bonuses().unit_xp_pct(cls);
                g = (g as i64 * (100 + m.max(0)) / 100) as u32;
            }
            gains.push((x.src, g));
        }
        // осада, сданная голодом: отряды осаждающих не дрались — опыт осады каждому
        if f.fighters.is_empty() && winner == Side::Attacker {
            for &a in &b.attackers {
                if let Some(army) = self.armies.get(a) {
                    for i in 0..army.squads.len() {
                        gains.push((Src::Squad(a, i as u16), bt.xp.siege));
                    }
                }
            }
        }
        let cap = bt.xp.cap();
        for (src, g) in gains {
            let side = match src {
                Src::Garrison(..) => Side::Defender,
                _ => {
                    let a = src.army().unwrap();
                    if b.attackers.contains(&a) {
                        Side::Attacker
                    } else {
                        Side::Defender
                    }
                }
            };
            let sq = match src {
                Src::Squad(a, i) => self
                    .armies
                    .armies
                    .get_mut(&a)
                    .and_then(|a| a.squads.get_mut(i as usize)),
                Src::Engine(a, i) => self
                    .armies
                    .armies
                    .get_mut(&a)
                    .and_then(|a| a.engines.get_mut(i as usize)),
                Src::Garrison(p, i) => self
                    .armies
                    .garrisons
                    .get_mut(p as usize - 1)
                    .and_then(|g| g.squads.get_mut(i as usize)),
                _ => None,
            };
            if let Some(s) = sq {
                let before = bt.xp.level(s.xp);
                s.xp = (s.xp + g).min(cap);
                xp_sum[side_index(side)] += g;
                if bt.xp.level(s.xp) > before {
                    promoted[side_index(side)] += 1;
                }
            }
        }
        // Лекарь и сданные — в отряды; пустые отряды — вон (кроме гвардии: её считает `men()`)
        self.write_back(&b, &f);
        for &a in b.attackers.iter().chain(&b.defenders) {
            if let Some(x) = self.armies.armies.get_mut(&a) {
                x.squads.retain(|s| s.men > 0);
                x.engines.retain(|s| s.men > 0);
            }
        }
        if let Some(g) = self.armies.garrisons.get_mut(b.province as usize - 1) {
            g.squads.retain(|s| s.men > 0);
        }
        // опыт маршалам: бой + убитые армией (+ рыцари); ждёт KnightTables
        if rules.marshal_xp {
            for a in &f.armies {
                if let (Some(k), Some(m)) = (a.kingdom, a.marshal)
                    && a.fate.is_none_or(|x| x == Fate::Survives)
                {
                    let xp = base + army_kill_xp.get(&a.army).copied().unwrap_or(0);
                    self.combat.pending_xp.push((k, m, xp));
                }
            }
        }
        // мораль победителям на 10 минут: battle_won +2, взятие замка +3
        let win_ids = match winner {
            Side::Attacker => &b.attackers,
            Side::Defender => &b.defenders,
        };
        for &a in win_ids.iter().filter(|a| !self.combat.leaving.iter().any(|x| x.0 == **a)) {
            let mods = self.combat.army_mods.entry(a).or_default();
            let e = bt.ev(MoraleKind::BattleWon);
            // событие вида у армии одно: новая победа продлевает срок, а не копит (`x:559700`)
            mods.retain(|m| m.kind != MoraleKind::BattleWon);
            mods.push(ArmyMod {
                kind: MoraleKind::BattleWon,
                value: e.value(),
                until_ms: now + e.time_ms,
            });
            if winner == Side::Attacker && b.kind == BattleKind::TownAssault {
                let e = bt.ev(MoraleKind::CastleCaptured);
                mods.retain(|m| m.kind != MoraleKind::CastleCaptured);
                mods.push(ArmyMod {
                    kind: MoraleKind::CastleCaptured,
                    value: e.value(),
                    until_ms: now + e.time_ms,
                });
            }
        }
        // отчёт
        let side_report = |w: &SimWorld, s: Side| -> SideReport {
            let ids = match s {
                Side::Attacker => &b.attackers,
                Side::Defender => &b.defenders,
            };
            let mine = |x: &&Fighter| x.side == s && x.src.targetable();
            let marshals = f
                .armies
                .iter()
                .filter(|a| a.side == s)
                .filter_map(|a| {
                    Some((
                        a.kingdom?,
                        a.marshal?,
                        a.fate.unwrap_or(Fate::Survives),
                        a.king,
                    ))
                })
                .collect();
            SideReport {
                kingdom: match s {
                    Side::Attacker => b.attacker_kingdom,
                    Side::Defender => b.defender_kingdom,
                },
                rebels: f.armies.iter().any(|a| a.side == s && a.kingdom.is_none())
                    || ids
                        .iter()
                        .any(|a| w.armies.get(*a).is_some_and(|x| x.rebel.is_some())),
                armies: ids.clone(),
                marshals,
                men_start: f.fighters.iter().filter(mine).map(|x| x.men0).sum(),
                men_end: f
                    .fighters
                    .iter()
                    .filter(mine)
                    .filter(|x| x.state != FState::Surrendered)
                    .map(|x| x.men)
                    .sum(),
                killed: f.kills[side_index(other(s))],
                fled: f
                    .fighters
                    .iter()
                    .filter(mine)
                    .filter(|x| x.state == FState::Fled || x.routed())
                    .count() as u32,
                surrendered: f
                    .fighters
                    .iter()
                    .filter(mine)
                    .filter(|x| x.state == FState::Surrendered)
                    .count() as u32,
                xp: xp_sum[side_index(s)],
                promoted: promoted[side_index(s)],
                healed: healed[side_index(s)],
            }
        };
        let sides = [
            side_report(self, Side::Attacker),
            side_report(self, Side::Defender),
        ];
        let owner = self.province(b.province).and_then(|p| p.owner);
        let owner_side = if owner.is_some() && b.defender_kingdom == owner {
            Some(Side::Defender)
        } else if owner.is_some() && b.attacker_kingdom == owner {
            Some(Side::Attacker)
        } else {
            None
        };
        let happiness = match owner_side {
            Some(s) if b.kind != BattleKind::Plunder => {
                if s == winner {
                    t.happiness.battle_win
                } else {
                    t.happiness.battle_lost
                }
            }
            _ if b.kind == BattleKind::Plunder && winner == Side::Attacker => {
                t.happiness.plunder_val
            }
            _ => 0,
        };
        // Q14: судьбы, грабёж, взятие, счастье, отход, роспуск пустых
        let sally = self.siege_sally(bid);
        let mut spoils = [0; 2];
        for x in &f.fighters {
            spoils[side_index(x.side)] += x.kill_xp;
        }
        self.combat.spoils = Some((bid, spoils));
        let _ = self.finish_battle(t, bid, winner, &fates);
        let conquered = matches!(b.kind, BattleKind::TownAssault | BattleKind::Siege)
            && winner == Side::Attacker
            && b.attacker_kingdom.is_some()
            && self.province(b.province).and_then(|p| p.owner) == b.attacker_kingdom;
        self.combat.next_report += 1;
        self.combat.reports.push(BattleReport {
            battle: bid,
            kind: b.kind,
            province: b.province,
            winner,
            ended_ms: now,
            secs,
            sides,
            happiness,
            conquered,
            plundered: b.kind == BattleKind::Plunder && winner == Side::Attacker,
            sally,
        });
        if self.combat.reports.len() > REPORTS_CAP {
            let extra = self.combat.reports.len() - REPORTS_CAP;
            self.combat.reports.drain(..extra);
        }
        self.combat.joining.retain(|j| j.1 != bid);
    }
}
