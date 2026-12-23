//! ИИ уводит проигрывающую армию из боя (Q32, exe `x:57c280`) — одно правило на сушу и на море.
//!
//! Раз в [`AI_RETREAT_CHECK_MS`] по каждой армии боя:
//!
//! * **перевес** ([`SimWorld::battle_advantage`], `x:5768e0`): люди × лучший «шанс убить» рода войск × уровень,
//!   по сторонам, с множителями сторон ([`SideMults`], `x:574030` / `x:5722f0`). Свой перевес ≤ −50 — армия
//!   «проигрывает», ≥ −25 — уже нет, между ними остаётся как было;
//! * уходят только армии ИИ с живым маршалом (мятежники — никогда); в осаде, штурме, у лагеря и на переправе —
//!   только нападающие, в поле, за сельскую зону и на море — обе стороны;
//! * **бросок** один на армию и бой: уйти готовы 75 % (член королевской семьи — 90 %), а если в бою игрок — 50 %
//!   (75 %), к 9-му уровню маршала — все. Некоролевский маршал остаётся и тогда, когда среди врагов тот, от кого
//!   он уже ушёл в последние [`FLED_MS`]: второй раз от одного врага не бегут;
//! * **потери**: пока сторона не потеряла 20 человек или 1…9 гвардейцев (хеш боя и армии), отряды держатся;
//!   армия из одной гвардии уходит сразу.
//!
//! Отступающих не преследуют: удар получают только армии, которые ещё дерутся (`x:5766f0`). Куда уходит армия —
//! `SimWorld::fall_back`.

use std::collections::BTreeMap;

use super::army::{ARMY_STEP_MS, ArmyId, Battle, BattleId, BattleKind, Side};
use super::army_world::ArmyError;
use super::battle::{Edge, FState, Src, other, side_index};
use super::tables::SimTables;
use super::world::SimWorld;

/// Проверка в бою, игровые мс: каждый десятый тик по 100 мс (`x:57f610`).
pub const AI_RETREAT_CHECK_MS: u64 = 1000;
/// Свой перевес, с которого армия «проигрывает», и с которого снова нет (`x:57c280`).
pub const LOSING_FROM: i64 = -50;
pub const LOSING_UNTIL: i64 = -25;
/// Сколько армия помнит, от кого ушла (`+0xe8`, `x:705140`).
pub const FLED_MS: u64 = 600_000;
/// Потери стороны, после которых уже можно уйти.
pub const RETREAT_LOSSES: u32 = 20;

/// Хеш пары, которым exe решает «случайное, но одинаковое» (`x:412a00`).
pub fn pair_hash(a: u32, b: u32) -> u32 {
    let x = b.wrapping_mul(0x343fd).wrapping_add(0x269ec3) ^ a;
    (x.wrapping_mul(0x13f8_769b_u32.wrapping_neg()) >> 16) & 0x7fff
}

/// Готова ли армия уходить, % (`x:57c280`): `level` — уровень маршала 0…18.
pub fn retreat_chance(level: u32, royal: bool, player: bool) -> i64 {
    let base = match (player, royal) {
        (true, false) => 50,
        (true, true) => 75,
        (false, false) => 75,
        (false, true) => 90,
    };
    base + level as i64 * (100 - base) / 9
}

/// Множители сторон [нападающий, защитник], %: свой урон и то, на что делится урон врага.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SideMults {
    /// `+0x8c` / `+0x94`.
    pub hit: [i64; 2],
    /// `+0x90` / `+0x98` плюс надбавка великой державы `+0x84` / `+0x88`.
    pub guard: [i64; 2],
}

impl SideMults {
    /// Множитель урона стороны, % (`x:5722f0`).
    pub fn pct(&self, side: Side) -> i64 {
        self.hit[side_index(side)] * 100 / self.guard[side_index(other(side))].max(1)
    }
}

/// Армия в памятке боя: люди при вступлении и сейчас, «проигрывает», решение уйти.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ArmyWatch {
    pub side: Side,
    pub men0: u32,
    pub guard0: u32,
    pub men: u32,
    pub guard: u32,
    pub losing: bool,
    /// Бросок сделан: уйдёт (`true`) или стоит до конца.
    pub leaves: Option<bool>,
}

/// Памятка ИИ по бою (`Combat::ai`).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct AiBattle {
    pub next_ms: u64,
    pub armies: BTreeMap<ArmyId, ArmyWatch>,
}

/// Перевес `a` над `d`, %: 0 — поровну, 100 — вдвое сильнее, −100 — вдвое слабее; пустая сторона — ±1000.
pub fn advantage(a: i64, d: i64) -> i64 {
    match (a > 0, d > 0) {
        (false, false) => 0,
        (true, false) => 1000,
        (false, true) => -1000,
        _ if a >= d => a * 100 / d - 100,
        _ => 100 - d * 100 / a,
    }
}

impl SimWorld {
    /// Множители сторон боя (`x:574030`): навыки лучшего живого маршала, звёзды мятежника, лагерь, стены,
    /// осада, великая держава. Навык нападающего усиливает его урон, тот же навык защитника (Адмирал, Тактика)
    /// ослабляет урон врага.
    pub fn side_mults(&self, t: &SimTables, b: &Battle) -> SideMults {
        let fight = self.combat.fights.get(&b.id);
        self.side_mults_in(t, b, &|a| {
            fight.is_some_and(|f| f.army(a).is_some_and(|x| x.fallen))
        })
    }

    /// То же, когда бой вынут из `combat.fights`: `fallen` — пал ли маршал армии.
    pub(crate) fn side_mults_in(
        &self,
        t: &SimTables,
        b: &Battle,
        fallen: &dyn Fn(ArmyId) -> bool,
    ) -> SideMults {
        let ids = |s: Side| match s {
            Side::Attacker => &b.attackers,
            Side::Defender => &b.defenders,
        };
        let armies = |s: Side| ids(s).iter().filter_map(|&a| self.armies.get(a));
        let led =
            |s: Side| armies(s).filter(|a| a.marshal.is_some() && a.guard > 0 && !fallen(a.id));
        let best = |s: Side, pick: fn(&Edge) -> i64| {
            led(s).map(|a| pick(&self.edge(a.id))).max().unwrap_or(0)
        };
        let mut m = SideMults {
            hit: [100; 2],
            guard: [100; 2],
        };
        let add = |x: &mut i64, pct: i64| *x = *x * (100 + pct) / 100;
        let (att, def) = (side_index(Side::Attacker), side_index(Side::Defender));
        for s in [Side::Attacker, Side::Defender] {
            let i = side_index(s);
            if armies(other(s)).any(|a| a.rebel.is_some()) {
                add(&mut m.hit[i], best(s, |e| e.rebels_attack_pct));
            }
            if b.night {
                add(&mut m.hit[i], best(s, |e| e.night_attack_pct));
            }
            add(
                &mut m.hit[i],
                armies(s).map(|a| a.attack_pct).max().unwrap_or(0),
            );
        }
        match b.kind {
            BattleKind::Sea => {
                add(&mut m.hit[att], best(Side::Attacker, |e| e.sea_battle_pct));
                add(
                    &mut m.guard[def],
                    best(Side::Defender, |e| e.sea_battle_pct),
                );
            }
            BattleKind::CampAssault | BattleKind::FortifiedCampAssault | BattleKind::RiverCross => {
                add(&mut m.hit[att], best(Side::Attacker, |e| e.tactics_pct));
                add(&mut m.guard[def], best(Side::Defender, |e| e.tactics_pct));
                match b.kind {
                    BattleKind::CampAssault => add(&mut m.hit[att], 50),
                    BattleKind::FortifiedCampAssault => add(&mut m.guard[def], 50),
                    _ => {}
                }
            }
            BattleKind::TownAssault => {
                if !self.siege_sally(b.id) && self.has_walls(t, b.province) {
                    add(&mut m.guard[def], 10);
                }
            }
            BattleKind::Siege => {
                let craft = |s: Side| {
                    led(s)
                        .map(|a| a.bonus.siege_attrition_cut_pct)
                        .max()
                        .unwrap_or(0)
                };
                add(&mut m.guard[att], craft(Side::Attacker));
                add(&mut m.guard[def], craft(Side::Defender));
                add(
                    &mut m.guard[def],
                    self.fortification(t, b.province).defence.max(0),
                );
            }
            BattleKind::OpenField | BattleKind::Plunder => {}
        }
        for (s, k) in [
            (Side::Attacker, b.attacker_kingdom),
            (Side::Defender, b.defender_kingdom),
        ] {
            m.guard[side_index(s)] += k.map_or(0, |k| self.great_nation_defence_bonus(t, k));
        }
        m
    }

    /// Перевес нападающих, % (`x:5768e0`): кто ещё дерётся — армии, гарнизон и стража штурма.
    pub fn battle_advantage(&self, t: &SimTables, bid: BattleId) -> i64 {
        let Some(b) = self.armies.battles.get(&bid) else {
            return 0;
        };
        let mut sum = [0i64; 2];
        let mut count = |side: Side, unit, men: u32, level: u8| {
            let d = t.army.def(unit);
            let hit = d.ctk_melee.max(d.ctk_ranged);
            sum[side_index(side)] += men as i64 * hit * (level as i64 + 5) * 20 / 100;
        };
        match self.combat.fights.get(&bid) {
            Some(f) if !f.fighters.is_empty() => {
                for x in &f.fighters {
                    if x.state == FState::Fighting && !matches!(x.src, Src::Tower(_)) {
                        count(x.side, x.unit, x.men, x.level);
                    }
                }
            }
            // гонка осады: бойцов ещё нет
            _ => {
                let lv = |xp| t.battle.xp.level(xp);
                for (side, ids) in [
                    (Side::Attacker, &b.attackers),
                    (Side::Defender, &b.defenders),
                ] {
                    let up = ids.iter().filter(|&&a| !self.is_leaving(a));
                    for a in up.filter_map(|&a| self.armies.get(a)) {
                        count(side, t.army.guard, a.guard, 0);
                        for s in a.squads.iter().chain(&a.engines) {
                            count(side, s.unit, s.men, lv(s.xp));
                        }
                    }
                }
                if b.garrison
                    && let Some(g) = self.armies.garrison(b.province)
                {
                    for s in &g.squads {
                        count(Side::Defender, s.unit, s.men, lv(s.xp));
                    }
                }
            }
        }
        let m = self.side_mults(t, b);
        advantage(
            sum[0] * m.pct(Side::Attacker) / 100,
            sum[1] * m.pct(Side::Defender) / 100,
        )
    }

    /// Дерётся ли ещё армия (состояние 8 в exe): не ушла, маршал жив.
    fn still_fights(&self, bid: BattleId, id: ArmyId) -> bool {
        let led = (self.armies.get(id)).is_some_and(|a| a.marshal.is_some() && a.guard > 0);
        let up = |f: &super::battle::Fight| {
            f.army(id).is_none_or(|x| !x.fallen)
                && f.fighters
                    .iter()
                    .filter(|x| x.src == Src::Guard(id))
                    .all(|x| x.state == FState::Fighting)
        };
        led && !self.is_leaving(id) && self.combat.fights.get(&bid).is_none_or(up)
    }

    // -----------------------------------------------------------------------------------------
    // стоянка перед уходом (Q36)
    // -----------------------------------------------------------------------------------------

    /// Армия отступает, но бой ещё не закрыт.
    pub fn is_leaving(&self, id: ArmyId) -> bool {
        self.combat.leaving.iter().any(|x| x.0 == id)
    }

    /// Сколько мс от `now` до следующей целой секунды боя.
    fn to_beat(&self, b: &Battle, now: u64) -> u64 {
        AI_RETREAT_CHECK_MS - now.saturating_sub(b.started_ms) % AI_RETREAT_CHECK_MS
    }

    /// Армия `id` отступает (`x:568590`): в бою она больше не дерётся, а уйдёт, когда он закроется.
    pub(crate) fn stand_to_leave(&mut self, bid: BattleId, id: ArmyId) {
        if !self.is_leaving(id) {
            self.combat.leaving.push((id, bid, self.armies.time_ms));
        }
    }

    /// Когда бой закроется, если на одной из сторон остались только уходящие: ближайшая проверка раз в секунду
    /// это заметит, следующий шаг бой уберёт (`x:57b2f0`, `x:579e40`). `None` — ещё есть кому драться.
    fn closes_at(&self, bid: BattleId) -> Option<(u64, Side)> {
        let last = (self.combat.leaving.iter()).filter(|x| x.1 == bid).max_by_key(|x| x.2)?;
        let b = self.armies.battles.get(&bid)?;
        let f = self.combat.fights.get(&bid);
        // у realtime-боя свой конец: отряды сперва уходят с поля
        if f.is_some_and(|f| f.rt.is_some()) {
            return None;
        }
        let up = |side: Side, ids: &[ArmyId]| match f.filter(|f| !f.fighters.is_empty()) {
            Some(f) => (f.fighters.iter())
                .any(|x| x.side == side && x.state == FState::Fighting && x.src.targetable()),
            None => side == Side::Defender && b.garrison || ids.iter().any(|&a| !self.is_leaving(a)),
        };
        // пришла новая армия, а в строй ещё не встала
        let fresh = |ids: &[ArmyId]| {
            ids.iter()
                .any(|&a| !self.is_leaving(a) && f.is_some_and(|f| f.army(a).is_none()))
        };
        let loser = if !up(Side::Attacker, &b.attackers) && !fresh(&b.attackers) {
            Side::Attacker
        } else if !up(Side::Defender, &b.defenders) && !fresh(&b.defenders) {
            Side::Defender
        } else {
            return None;
        };
        Some((last.2 + self.to_beat(b, last.2) + ARMY_STEP_MS, loser))
    }

    /// Бой, в котором одна сторона уходит: стоит до закрытия (`true` — раундов больше нет).
    pub(crate) fn step_closing(&mut self, t: &SimTables, bid: BattleId) -> bool {
        let Some((at, loser)) = self.closes_at(bid) else {
            return false;
        };
        if self.armies.time_ms < at {
            return true;
        }
        if loser == Side::Defender && self.siege_sally_back(bid) {
            return true;
        }
        let siege = (self.armies.battles.get(&bid)).is_some_and(|b| b.siege.is_some());
        if siege {
            let _ = self.finish_battle(t, bid, other(loser), &[]);
        } else {
            self.fight_finish(t, bid, other(loser));
        }
        true
    }

    /// Помнит ли армия `id`, что недавно ушла от `foe`.
    pub fn fled_from(&self, id: ArmyId, foe: ArmyId) -> bool {
        let now = self.armies.time_ms;
        (self.combat.fled.get(&id))
            .is_some_and(|v| v.iter().any(|&(at, x)| x == foe && now < at + FLED_MS))
    }

    /// Запомнить, от кого уходит армия `id`: враги в этом бою, которые ещё дерутся (`x:561b50`).
    pub(crate) fn note_fled(&mut self, bid: BattleId, id: ArmyId) {
        let Some(b) = self.armies.battles.get(&bid) else {
            return;
        };
        let foes = if b.attackers.contains(&id) {
            &b.defenders
        } else {
            &b.attackers
        };
        // время мира, а не боя: память переживёт бой
        let now = self.armies.time_ms - self.combat.shift;
        let foes: Vec<ArmyId> = foes
            .iter()
            .copied()
            .filter(|&x| self.still_fights(bid, x))
            .collect();
        let list = self.combat.fled.entry(id).or_default();
        list.retain(|x| now < x.0 + FLED_MS && !foes.contains(&x.1));
        list.extend(foes.into_iter().map(|x| (now, x)));
    }

    /// Проверка ИИ в бою `bid`; ушедшие армии выводит `battle_retreat`. Пока бой игрока ждёт ответа на
    /// свиток или стоит в расстановке, никто не уходит.
    pub(crate) fn ai_retreats(&mut self, t: &SimTables, bid: BattleId) {
        let now = self.armies.time_ms;
        let paused = self.lead_pending(bid)
            || (self.combat.fights.get(&bid))
                .is_some_and(|f| !f.deployed || f.rt.as_ref().is_some_and(|r| r.ended.is_some()));
        if self.diplomacy.ai_paused || paused || self.closes_at(bid).is_some() {
            return;
        }
        let Some(b) = self.armies.battles.get(&bid).cloned() else {
            return;
        };
        let memo = self.combat.ai.entry(bid).or_default();
        if now < memo.next_ms {
            return;
        }
        let mut memo = std::mem::take(memo);
        // проверки — на целых секундах боя (`x:57f610`)
        memo.next_ms = now + self.to_beat(&b, now);
        let adv = self.battle_advantage(t, bid);
        let sides = (b.attackers.iter().map(|&a| (a, Side::Attacker)))
            .chain(b.defenders.iter().map(|&a| (a, Side::Defender)));
        let ids: Vec<(ArmyId, Side)> = sides.collect();
        for &(id, side) in &ids {
            let Some(a) = self.armies.get(id) else {
                continue;
            };
            let m = memo.armies.entry(id).or_insert(ArmyWatch {
                side,
                men0: a.men(),
                guard0: a.guard,
                men: 0,
                guard: 0,
                losing: false,
                leaves: None,
            });
            (m.men, m.guard) = (a.men(), a.guard);
            let own = if side == Side::Attacker { adv } else { -adv };
            if own <= LOSING_FROM {
                m.losing = true;
            } else if own >= LOSING_UNTIL {
                m.losing = false;
            }
        }
        // потери сторон: люди и гвардия маршалов
        let mut lost = [[0u32; 2]; 2];
        for m in memo.armies.values() {
            let l = &mut lost[side_index(m.side)];
            l[0] += m.men0.saturating_sub(m.men);
            l[1] += m.guard0.saturating_sub(m.guard);
        }
        let owner = self.province(b.province).and_then(|p| p.owner);
        let player = self.player.is_some()
            && (owner == self.player
                || (ids.iter()).any(|&(a, _)| {
                    self.armies.get(a).is_some_and(|x| x.owner == self.player)
                        && self.still_fights(bid, a)
                }));
        let mut go = Vec::new();
        for &(id, side) in &ids {
            let Some(a) = self.armies.get(id) else {
                continue;
            };
            let (Some(k), Some(knight)) = (a.owner, a.marshal) else {
                continue;
            };
            if !self.is_ai(k) || !self.still_fights(bid, id) {
                continue;
            }
            let both = matches!(
                b.kind,
                BattleKind::OpenField | BattleKind::Plunder | BattleKind::Sea
            );
            if side == Side::Defender && !both {
                continue;
            }
            let m = memo.armies.get_mut(&id).unwrap();
            let roll = pair_hash(bid, id);
            let leaves = *m.leaves.get_or_insert_with(|| {
                let royal = (self.kingdoms[k].court.get(knight)).is_some_and(|x| x.royal);
                let level =
                    (self.ai.kt.0.as_ref()).map_or(0, |kt| self.knight_level(kt, k, knight));
                let again = !royal && ids.iter().any(|&(x, _)| self.fled_from(id, x));
                (roll % 100) as i64 <= retreat_chance(level, royal, player) && !again
            });
            let l = lost[side_index(side)];
            let bled = l[0] >= RETREAT_LOSSES || l[1] > roll % 9;
            if leaves && m.losing && (a.squads.iter().all(|s| s.men == 0) || bled) {
                go.push(id);
            }
        }
        self.combat.ai.insert(bid, memo);
        for id in go {
            if self.battle_retreat(t, id) != Err(ArmyError::NoBattle) {
                self.ai.stats.retreats += 1;
            }
        }
    }
}
