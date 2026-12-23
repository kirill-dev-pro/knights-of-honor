//! «Боевая пауза» и подмога к бою, который ведёт игрок (Q34, exe `x:57c280`, `x:574ec0`, `x:573c70`).
//!
//! Флаг `pause_world_in_battle` на экране новой партии (по умолчанию включён): пока игрок смотрит на бой в боевом
//! виде, главный цикл (`x:5c1ee0`) пропускает экономику, карту мира и скрипты и ведёт один этот бой. Вид говорит,
//! какой бой он держит ([`Combat::hold`](super::battle::Combat::hold)); без вида (тесты, автопрогон) мир не стоит.
//!
//! **Время.** Часы мира стоят, а бой живёт в своём времени: оно ушло вперёд на `held[бой]` мс. Любой шаг боя
//! идёт через [`SimWorld::in_battle_time`]; когда бой кончился, сдвиг снимается ([`SimWorld::settle_hold`]), и всё,
//! что бой пишет в мир, получает время мира. Вышли из вида до конца — мир пошёл, бой доигрывается со своим сдвигом.
//!
//! **Подмога** — в такт раз в секунду, только пока мир стоит: иначе армии мира ходят сами, и помощь выбирает
//! маршал (`ai_military`). Свободная армия ИИ ближе [`HELP_RADIUS`] вступает, если ей есть за кого
//! ([`SimWorld::side_to_help`]) и на стороне ещё не [`HELPERS_MAX`] армии:
//!
//! * за сторону **ИИ** — сразу, по одной армии в секунду;
//! * за сторону **игрока** (и бунтовщиков) — один раз, на [`HELP_PLAYER_TICK`]-м шаге боя, каждая с вероятностью
//!   [`HELP_PLAYER_PCT`] %.
//!
//! Армия по карте не идёт — мир стоит: она появляется на поле через столько, сколько шла бы (`x:56af00`,
//! состояние 9; `x:55fac0`).

use super::army::{ARMY_STEP_MS, Army, ArmyId, ArmyState, BattleId, BattleKind, MPX, Side, Target};
use super::army_map::dist_mpx;
use super::battle::{Coming, LeadChoice, side_index};
use super::rng::{SimRng, Stream};
use super::tables::SimTables;
use super::world::SimWorld;

/// Откуда приходит подмога, px карты: квадрат ±1000 вокруг боя (`x:57c280`).
pub const HELP_RADIUS: i64 = 1000;
/// Армий с маршалом на стороне, при которых новые уже не идут (`x:574ec0`).
pub const HELPERS_MAX: usize = 2;
/// Шаг боя (по 100 мс), на котором решают помощники игрока, и их вероятность, % (`x:57c280`).
pub const HELP_PLAYER_TICK: u64 = 200;
pub const HELP_PLAYER_PCT: i64 = 70;
/// Бой в поле и у лагеря считает шаги с десятой секунды, грабёж и штурм — сразу (`x:57f610`).
pub const HELP_GRACE_TICKS: u64 = 100;

impl SimWorld {
    /// Бой, ради которого стоит мир: на него смотрят, игрок его ведёт, и он ещё идёт.
    pub fn battle_held(&self) -> Option<BattleId> {
        let bid = self.combat.hold?;
        let b = self.armies.battles.get(&bid)?;
        let led = self.combat.lead.get(&bid) == Some(&LeadChoice::Lead);
        (led && self.combat.rules.live && b.siege.is_none() && b.ends_ms.is_none()).then_some(bid)
    }

    /// Прошло `ms` игрового времени, а мир стоит: шагает один бой.
    pub(crate) fn hold_advance(&mut self, t: &SimTables, bid: BattleId, ms: u64) {
        self.combat.hold_carry += ms;
        self.in_battle_time(bid, |w| w.hold_joining(t, bid));
        while self.combat.hold_carry >= ARMY_STEP_MS && self.battle_held() == Some(bid) {
            self.combat.hold_carry -= ARMY_STEP_MS;
            *self.combat.held.entry(bid).or_default() += ARMY_STEP_MS;
            self.in_battle_time(bid, |w| {
                w.combat_step(t, bid);
                w.ai_retreats(t, bid);
                w.hold_help(t, bid);
            });
        }
        if self.battle_held() != Some(bid) {
            self.combat.hold_carry = 0;
        }
    }

    /// Выполнить `f` во времени боя: пока мир стоял, бой ушёл вперёд на `held[bid]`.
    pub(crate) fn in_battle_time<R>(&mut self, bid: BattleId, f: impl FnOnce(&mut Self) -> R) -> R {
        // уже внутри шага боя
        if self.combat.shift > 0 {
            return f(self);
        }
        self.combat.shift = self.combat.held.get(&bid).copied().unwrap_or(0);
        self.armies.time_ms += self.combat.shift;
        let r = f(self);
        // бой мог кончиться внутри: тогда сдвиг уже снят
        self.armies.time_ms -= std::mem::take(&mut self.combat.shift);
        r
    }

    /// Бой кончается: время мира — снова своё, сдвиг забыт.
    pub(crate) fn settle_hold(&mut self, bid: BattleId) {
        self.armies.time_ms -= std::mem::take(&mut self.combat.shift);
        self.combat.held.remove(&bid);
        self.combat.coming.retain(|c| c.battle != bid);
    }

    /// Сколько секунд идёт бой, по его времени.
    pub fn battle_secs(&self, bid: BattleId) -> u64 {
        let held = self.combat.held.get(&bid).copied().unwrap_or(0);
        (self.armies.battles.get(&bid)).map_or(0, |b| {
            (self.armies.time_ms - self.combat.shift + held).saturating_sub(b.started_ms) / 1000
        })
    }

    /// Часы боевого вида: время для анимаций и доля пройденного шага, мс (0…100).
    pub fn battle_view_ms(&self, bid: BattleId) -> (u64, u64) {
        let held = self.combat.held.get(&bid).copied().unwrap_or(0);
        let into = if self.battle_held() == Some(bid) {
            self.combat.hold_carry
        } else {
            self.clock.game_ms.saturating_sub(self.armies.time_ms)
        };
        (self.armies.time_ms + held + into, into.min(ARMY_STEP_MS))
    }

    // -----------------------------------------------------------------------------------------
    // подмога
    // -----------------------------------------------------------------------------------------

    /// За кого армия вступила бы в чужой бой (`x:573c70`): сторона своя, союзная или вассальная, а с другой
    /// у державы армии война; против бунтовщиков войны не нужно.
    pub fn side_to_help(&self, bid: BattleId, army: ArmyId) -> Option<Side> {
        let b = self.armies.battles.get(&bid)?;
        let k = self.armies.get(army)?.owner?;
        let friend = |o: Option<usize>| {
            o.is_some_and(|o| o == k || self.allied(k, o) || self.vassal_pair(k, o))
        };
        let (side, foe) = if friend(b.attacker_kingdom) {
            (Side::Attacker, b.defender_kingdom)
        } else if friend(b.defender_kingdom) {
            (Side::Defender, b.attacker_kingdom)
        } else {
            return None;
        };
        foe.is_none_or(|f| self.at_war(k, f)).then_some(side)
    }

    /// Есть ли на стороне место помощнику: армий с маршалом (или бунтовщиков) меньше [`HELPERS_MAX`], считая
    /// тех, кто уже в пути (`x:574ec0`).
    pub fn room_to_help(&self, bid: BattleId, side: Side) -> bool {
        let Some(b) = self.armies.battles.get(&bid) else {
            return false;
        };
        let there = match side {
            Side::Attacker => &b.attackers,
            Side::Defender => &b.defenders,
        };
        let coming = (self.combat.coming.iter())
            .filter(|c| c.battle == bid && c.side == side)
            .map(|c| c.army);
        (there.iter().copied().chain(coming))
            .filter_map(|a| self.armies.get(a))
            .filter(|a| a.marshal.is_some() || a.rebel.is_some())
            .count()
            < HELPERS_MAX
    }

    /// Свободная армия ИИ, которой можно приказать «вступить в бой» (`x:5620a0`, приказ 0x2f).
    fn can_help(&self, a: &Army) -> bool {
        a.owner.is_some_and(|k| self.is_ai(k))
            && a.marshal.is_some()
            && !a.at_sea
            && !a.is_fleeing()
            && a.men() > 0
            && !matches!(
                a.state,
                ArmyState::InBattle(_) | ArmyState::BuildingShip { .. }
            )
            && !self.combat.coming.iter().any(|c| c.army == a.id)
    }

    /// Подмога к бою, на который смотрит игрок; зовётся каждый шаг, решает раз в секунду.
    fn hold_help(&mut self, t: &SimTables, bid: BattleId) {
        self.hold_arrivals(bid);
        if self.diplomacy.ai_paused || self.combat.sealed.contains(&bid) {
            return;
        }
        let Some(b) = self.armies.battles.get(&bid) else {
            return;
        };
        let Some(f) = self.combat.fights.get(&bid).filter(|f| f.deployed) else {
            return;
        };
        let tick = match &f.rt {
            Some(rt) if rt.ended.is_some() => return,
            Some(rt) => rt.tick,
            None => f.round as u64 * self.combat.rules.round_ms / ARMY_STEP_MS,
        };
        let grace = match b.kind {
            BattleKind::TownAssault | BattleKind::Plunder => 0,
            _ => HELP_GRACE_TICKS,
        };
        if !tick.is_multiple_of(10) || tick < grace {
            return;
        }
        let tick = tick - grace;
        let (pos, province, kind) = (b.pos, b.province, b.kind);
        let kingdoms = [b.attacker_kingdom, b.defender_kingdom];
        let r = HELP_RADIUS * MPX;
        let near: Vec<ArmyId> = (self.armies.armies.values())
            .filter(|a| (a.pos[0] - pos[0]).abs() <= r && (a.pos[1] - pos[1]).abs() <= r)
            .filter(|a| self.can_help(a))
            .map(|a| a.id)
            .collect();
        for id in near {
            let Some(side) = self.side_to_help(bid, id) else {
                continue;
            };
            // в осаждённый город снаружи не войти
            if kind == BattleKind::TownAssault && side == Side::Defender {
                continue;
            }
            let of_ai = kingdoms[side_index(side)].is_some_and(|k| self.is_ai(k));
            if !self.room_to_help(bid, side) || !of_ai && tick != HELP_PLAYER_TICK {
                continue;
            }
            let Some(way_ms) = self.way_ms(t, id, Target::Point(province, pos)) else {
                continue;
            };
            if !of_ai {
                let mut rng = SimRng::stream(
                    self.seed,
                    Stream::Battle,
                    (bid as u64) << 32 | 0xe000_0000 | id as u64,
                );
                if !rng.chance_pct(HELP_PLAYER_PCT) {
                    continue;
                }
            }
            self.combat.coming.push(Coming {
                army: id,
                battle: bid,
                side,
                at_ms: self.armies.time_ms + way_ms,
            });
            if of_ai {
                break;
            }
        }
    }

    /// Подмога, которая уже шла к бою, когда мир встал, доходит в свой час.
    fn hold_joining(&mut self, t: &SimTables, bid: BattleId) {
        let on_way: Vec<(ArmyId, Side)> = (self.combat.joining.iter())
            .filter(|j| j.1 == bid)
            .map(|j| (j.0, j.2))
            .collect();
        let Some(b) = self.armies.battles.get(&bid) else {
            return;
        };
        let to = Target::Point(b.province, b.pos);
        for (army, side) in on_way {
            self.combat.joining.retain(|j| j.0 != army);
            if let Some(way_ms) = self.way_ms(t, army, to) {
                self.combat.coming.push(Coming {
                    army,
                    battle: bid,
                    side,
                    at_ms: self.armies.time_ms + way_ms,
                });
            }
        }
    }

    /// Дошедшие вступают в бой.
    fn hold_arrivals(&mut self, bid: BattleId) {
        let Some(b) = self.armies.battles.get(&bid) else {
            return;
        };
        let (pos, province, now) = (b.pos, b.province, self.armies.time_ms);
        let due: Vec<Coming> = (self.combat.coming.iter())
            .filter(|c| c.battle == bid && c.at_ms <= now)
            .cloned()
            .collect();
        self.combat
            .coming
            .retain(|c| c.battle != bid || c.at_ms > now);
        for c in due {
            if self.join_battle(bid, c.army, c.side).is_ok()
                && let Some(a) = self.armies.armies.get_mut(&c.army)
            {
                (a.pos, a.province) = (pos, province);
            }
        }
    }

    /// Мир пошёл, а бой ещё идёт: кто был в пути — идёт по карте.
    pub(crate) fn hold_released(&mut self, t: &SimTables) {
        if self.combat.coming.is_empty() || self.battle_held().is_some() {
            return;
        }
        for c in std::mem::take(&mut self.combat.coming) {
            let _ = self.march_to_battle(t, c.battle, c.army, c.side);
        }
    }

    /// Сколько армия шла бы до цели, мс; `None` — дороги нет.
    fn way_ms(&self, t: &SimTables, army: ArmyId, to: Target) -> Option<u64> {
        let a = self.armies.get(army)?;
        let way = self.way_to(army, to).ok()?;
        let mut from = a.pos;
        let len: i64 = (way.iter())
            .map(|h| dist_mpx(std::mem::replace(&mut from, h.pt), h.pt))
            .sum();
        let speed = a.map_speed(&t.army, &self.armies.rules).max(1);
        Some((len / speed) as u64)
    }
}
