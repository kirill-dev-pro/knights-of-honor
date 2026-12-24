//! Морской бой (Q30): удары кораблей в авторасчёте Q15.
//!
//! В оригинале морской бой идёт только на карте мира (`docs/BATTLE-SEA-SPEC.md`): войти в него нельзя, у
//! отрядов на корабле своя ветка урона (`x:5768e0` → `5766f0`, псевдоцель `SHIP`). Отсюда берёт удары раунд
//! [`SimWorld::fight_round`], когда бой — [`BattleKind::Sea`]; мораль, бегство, судьба маршалов, опыт и исход
//! остаются общими.
//!
//! * раз в [`SEA_ROUND_MS`] каждый отряд бьёт на `люди × (10 + 2 × уровень) × множитель стороны / 100` единиц,
//!   [`SEA_UNITS`] единиц — один убитый, остаток — ещё один с шансом `остаток` ‰;
//! * род войск, защита, бонусы, натиск, построения, ночь и погода на урон не влияют;
//! * первые [`SEA_GRACE_MS`] боя потерь нет; предела времени (`BATTLE_MAX`) у морского боя тоже нет;
//! * цель — одна из вражеских армий, внутри неё урон ложится вразброс ([`spread`]), гвардия маршала — первый
//!   отряд списка и попадает под удар последней.

use super::army::{ArmyId, Battle, BattleKind, Side};
use super::battle::{FState, Fight, Fighter, Note, Src, other, side_index};
use super::rng::{SimRng, Stream};
use super::tables::SimTables;
use super::world::SimWorld;

/// Такт урона: 5 тиков боя карты мира по 100 мс (`x:57f610`).
pub const SEA_ROUND_MS: u64 = 500;
/// Фаза 0 боя карты мира: накопленный урон обнуляется, потерь нет (`x:57f610`, `572550`).
pub const SEA_GRACE_MS: u64 = 10_000;
/// Единиц урона на одного убитого (`x:69c460`).
pub const SEA_UNITS: u64 = 1000;

/// Урон бойца на море за такт: `(уровень + 5) × 10 × 20 / 100` (`x:5ced80`; 10 — «урон по кораблю», одинаковый
/// у всех родов войск).
pub fn ship_eff(level: u8) -> u64 {
    (level as u64 + 5) * 10 * 20 / 100
}

/// Урон отряда за такт, единицы.
pub fn squad_damage(men: u32, level: u8, side_pct: i64) -> u64 {
    men as u64 * ship_eff(level) * side_pct.max(0) as u64 / 100
}

/// Отряд под обстрелом: людей и сколько единиц урона он уже принял за такт.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hull {
    pub men: u32,
    pub taken: u64,
}

impl Hull {
    fn left(&self) -> u64 {
        (self.men as u64 * SEA_UNITS).saturating_sub(self.taken)
    }
}

/// Разложить `damage` по отрядам армии (`x:55e0f0`): начало — случайная точка в сумме их остатков, дальше
/// первого отряда; за проход отряд принимает не больше половины своих людей. Возвращает, сколько легло на
/// каждый отряд.
pub fn spread(mut damage: u64, hulls: &mut [Hull], rng: &mut SimRng) -> Vec<u64> {
    let mut dealt = vec![0; hulls.len()];
    let mut pool: u64 = hulls.iter().map(Hull::left).sum();
    while damage > 0 && pool > 0 {
        let first = hulls[0].left();
        let from = if first + 1 >= pool { 0 } else { first };
        let mut offset = if pool < 2 {
            0
        } else {
            from + rng.below(pool - from)
        };
        for (h, d) in hulls.iter_mut().zip(&mut dealt) {
            let left = h.left();
            if left == 0 || left < offset {
                offset -= left;
                continue;
            }
            let hit = damage.min(left).min(h.men as u64 * SEA_UNITS / 2);
            h.taken += hit;
            *d += hit;
            damage -= hit;
            pool -= hit;
            if damage == 0 || pool == 0 {
                break;
            }
        }
    }
    dealt
}

/// Убитых от `damage` единиц (`x:69c460`): целые тысячи и ещё один с шансом `остаток` ‰.
fn killed(damage: u64, men: u32, rng: &mut SimRng) -> u32 {
    let damage = damage.min(men as u64 * SEA_UNITS);
    let whole = (damage / SEA_UNITS) as u32;
    let rest = damage % SEA_UNITS;
    whole + (whole < men && rest > 0 && rng.below(SEA_UNITS) < rest) as u32
}

impl SimWorld {
    /// Такт морского боя: удары обеих сторон и потери разом.
    /// Возвращает номера армий, чья гвардия перебита (маршал пал), как `resolve_strikes` суши.
    pub(crate) fn sea_strikes(
        &self,
        t: &SimTables,
        b: &Battle,
        f: &mut Fight,
        salt: u64,
    ) -> Vec<usize> {
        debug_assert_eq!(b.kind, BattleKind::Sea);
        if self.armies.time_ms < f.started_ms + SEA_GRACE_MS {
            return Vec::new();
        }
        let mut rng = SimRng::stream(
            self.seed,
            Stream::Battle,
            (f.battle as u64) << 24 ^ salt.wrapping_mul(0x9e37) ^ 0x5ea0,
        );
        // Адмирал нападающего усиливает его удары, Адмирал защитника — ослабляет чужие (`x:574030`)
        let mults = self.side_mults_in(t, b, &|a| f.army(a).is_some_and(|x| x.fallen));
        let pct = [Side::Attacker, Side::Defender].map(|s| mults.pct(s));
        let target = |x: &Fighter| x.state == FState::Fighting && x.men > 0 && x.src.targetable();
        // отряды армий, которые ещё дерутся, в порядке списка (гвардия — первая)
        let crews: Vec<(ArmyId, Side, Vec<usize>)> = f
            .armies
            .iter()
            .map(|a| {
                let own = |x: &Fighter| x.src.army() == Some(a.army) && target(x);
                let crew = (0..f.fighters.len()).filter(|&i| own(&f.fighters[i]));
                (a.army, a.side, crew.collect::<Vec<_>>())
            })
            .filter(|c| !c.2.is_empty())
            .collect();
        let mut taken = vec![0u64; f.fighters.len()];
        // чей урон лёг на отряд, в порядке ударов: (кто, единиц)
        let mut shares: Vec<Vec<(usize, u64)>> = vec![Vec::new(); f.fighters.len()];
        for (by, x) in f.fighters.iter().enumerate() {
            if x.state != FState::Fighting || x.men == 0 || x.src.army().is_none() {
                continue;
            }
            // каждая следующая армия врага перебивает выбранную с шансом 50 % (`Random(0,100) ≥ 50`)
            let mut aim: Option<&Vec<usize>> = None;
            for (_, _, crew) in crews.iter().filter(|c| c.1 == other(x.side)) {
                if aim.is_none() || rng.below(101) >= 50 {
                    aim = Some(crew);
                }
            }
            let Some(crew) = aim else { continue };
            let mut hulls: Vec<Hull> = crew
                .iter()
                .map(|&i| Hull {
                    men: f.fighters[i].men,
                    taken: taken[i],
                })
                .collect();
            let damage = squad_damage(x.men, x.level, pct[side_index(x.side)]);
            for (&at, d) in crew.iter().zip(spread(damage, &mut hulls, &mut rng)) {
                if d > 0 {
                    taken[at] += d;
                    shares[at].push((by, d));
                }
            }
        }
        Self::settle_damage(t, f, &taken, &shares, self.armies.time_ms, &mut rng)
    }

    /// Потери такта разом: убитых от накопленного урона делим между бившими по доле. Возвращает номера армий, чья
    /// гвардия перебита.
    pub(super) fn settle_damage(
        t: &SimTables,
        f: &mut Fight,
        taken: &[u64],
        shares: &[Vec<(usize, u64)>],
        now: u64,
        rng: &mut SimRng,
    ) -> Vec<usize> {
        let xp = &t.battle.xp;
        let mut fallen = Vec::new();
        for at in 0..f.fighters.len() {
            let dead = killed(taken[at], f.fighters[at].men, rng);
            if dead == 0 {
                continue;
            }
            let side = f.fighters[at].side;
            f.kills[side_index(other(side))] += dead;
            let (mut sum, mut given) = (0, 0);
            for &(by, d) in &shares[at] {
                sum += d;
                let upto = (dead as u64 * sum / taken[at]) as u32;
                let x = &mut f.fighters[by];
                x.kills += upto - given;
                x.kill_xp += (upto - given) * xp.kill;
                given = upto;
            }
            let x = &mut f.fighters[at];
            x.men -= dead;
            x.losses.push((now, dead));
            if x.men > 0 {
                continue;
            }
            x.state = FState::Dead;
            let (unit, src) = (x.unit, x.src);
            f.notes.push((f.round, Note::Destroyed { side, unit }));
            // гвардия перебита: последний удар — убийство рыцаря / принца / короля
            if let Src::Guard(army) = src
                && let Some(ai) = f.armies.iter().position(|a| a.army == army)
                && f.armies[ai].marshal.is_some()
                && !f.armies[ai].fallen
            {
                let a = &f.armies[ai];
                let prize = if a.king {
                    xp.king
                } else if a.prince {
                    xp.prince
                } else {
                    xp.noble
                };
                if let Some(&(by, _)) = shares[at].last() {
                    f.fighters[by].kill_xp += prize;
                }
                fallen.push(ai);
            }
        }
        fallen
    }
}
