//! Бой на суше, который игрок не ведёт (Q40): удары авторасчёта по `KoH.exe` (`x:5768e0` → `x:6926f0`, `x:68d310`).
//!
//! Такт — [`SEA_ROUND_MS`], в секунде их два; раунд [`SimWorld::fight_round`] — секунда: сверка морали, исход и оба такта.
//!
//! * Первые [`LAND_GRACE_MS`] потерь нет; врукопашную бьют только с [`MELEE_FROM_MS`]: до того — одни стрелки. Кому бой
//!   не по силам, успевает уйти без потерь, а соседи — подойти.
//! * Цель — отряд врага с наименьшим местом в строю (`battle_pos`: пехота, стрелки, машины, гвардия), из таких — по кому
//!   удар сильнее; поровну — последний. Поэтому все бьют в одного, пока накопленного урона не хватит на всех его людей.
//! * Врукопашную за такт бьют не больше [`MELEE_FRONT`] человек отряда, залп — весь отряд раз в [`FIRE_MS`], пока
//!   есть стрелы и отряд не били врукопашную последние [`PRESSED_MS`].
//! * Урон — `шанс убить с уровнями × люди × множитель стороны / 100` ‰ человека, по бегущему вдвое. Местность, построения,
//!   натиск, фланги, погода не в счёт; ночь, лагерь, стены и навыки — в множителе стороны ([`SimWorld::side_mults`]).
//! * Гвардия маршала не бьёт, пока в его армии есть хоть один отряд.
//! * Удар врукопашную возвращает бегущего в бой.

use super::army::{Battle, Side};
use super::battle::{FState, Fight, Fighter, Src, level_chance, side_index};
use super::battle_rt::{FIRE_MS, QUIVER};
use super::battle_sea::SEA_ROUND_MS;
use super::rng::{SimRng, Stream};
use super::tables::SimTables;
use super::world::SimWorld;

/// Фаза 0: потерь нет (`x:57f610`).
pub const LAND_GRACE_MS: u64 = 10_000;
/// С этой мс боя бьют врукопашную (`x:6926f0`).
pub const MELEE_FROM_MS: u64 = 20_000;
/// Сколько человек отряда бьют врукопашную за такт (`x:576f4d`).
pub const MELEE_FRONT: u32 = 10;
/// Столько после удара врукопашную стрелки отбиваются, а не стреляют (`x:6929e0`).
pub const PRESSED_MS: u64 = 3000;
/// Единиц урона на одного убитого (`x:68d540`).
const MAN: u64 = 1000;

impl SimWorld {
    /// Два такта наземного боя: удары обеих сторон и потери. Возвращает номера армий, чья гвардия перебита.
    pub(crate) fn land_strikes(
        &self,
        t: &SimTables,
        b: &Battle,
        f: &mut Fight,
        salt: u64,
    ) -> Vec<usize> {
        let mut rng = SimRng::stream(
            self.seed,
            Stream::Battle,
            (f.battle as u64) << 24 ^ salt.wrapping_mul(0x9e37) ^ 0x1a4d,
        );
        let mut fallen = Vec::new();
        for half in 0..2 {
            let now = self.armies.time_ms + half * SEA_ROUND_MS;
            fallen.extend(self.land_tick(t, b, f, now, &mut rng));
        }
        fallen
    }

    fn land_tick(
        &self,
        t: &SimTables,
        b: &Battle,
        f: &mut Fight,
        now: u64,
        rng: &mut SimRng,
    ) -> Vec<usize> {
        if now < f.started_ms + LAND_GRACE_MS {
            return Vec::new();
        }
        let bt = &t.battle;
        let mults = self.side_mults_in(t, b, &|a| f.army(a).is_some_and(|x| x.fallen));
        let pct = [Side::Attacker, Side::Defender].map(|s| mults.pct(s).max(0));
        let up = |x: &Fighter| x.state == FState::Fighting && x.men > 0;
        let mut taken = vec![0u64; f.fighters.len()];
        let mut shares: Vec<Vec<(usize, u64)>> = vec![Vec::new(); f.fighters.len()];
        for by in 0..f.fighters.len() {
            let x = &f.fighters[by];
            if !up(x) || matches!(x.src, Src::Tower(_)) || now < x.rout_until {
                continue;
            }
            let edge = x.src.army().map(|a| self.edge(a)).unwrap_or_default();
            let quiver = x.men0 * QUIVER as u32 * (100 + edge.arrows_pct.max(0)) as u32 / 100;
            let shoots = bt.unit(x.unit).ranged
                && x.shot < quiver
                && (x.pressed_ms == 0 || now >= x.pressed_ms + PRESSED_MS);
            let ready = if shoots {
                now >= x.next_shot
            } else {
                now >= f.started_ms + MELEE_FROM_MS && !self.guard_waits(f, x)
            };
            if !ready {
                continue;
            }
            let eff = |to: &Fighter| {
                let m = if shoots {
                    &bt.eff_ranged
                } else {
                    &bt.eff_melee
                };
                level_chance(m[x.unit as usize][to.unit as usize], x.level, to.level)
            };
            // (место в строю, −шанс, −номер): наименьшее
            let aim = (f.fighters.iter().enumerate())
                .filter(|(j, y)| {
                    y.side != x.side
                        && up(y)
                        && y.src.targetable()
                        && taken[*j] < y.men as u64 * MAN
                        && eff(y) > 0
                })
                .min_by_key(|(j, y)| {
                    (
                        bt.unit(y.unit).place,
                        std::cmp::Reverse(eff(y)),
                        std::cmp::Reverse(*j),
                    )
                });
            let Some((at, y)) = aim else { continue };
            let mut hit = eff(y);
            if now < y.rout_until {
                hit *= 2;
            }
            if matches!(x.src, Src::Guard(_)) {
                hit = hit * (100 + edge.guard_attack_pct) / 100;
            }
            let men = if shoots {
                x.men
            } else {
                x.men.min(MELEE_FRONT)
            };
            let dmg = (hit * men as i64 * pct[side_index(x.side)] / 100).max(0) as u64;
            taken[at] += dmg;
            if dmg > 0 {
                shares[at].push((by, dmg));
            }
            if shoots {
                let x = &mut f.fighters[by];
                x.next_shot = now + FIRE_MS;
                x.shot += x.men;
            } else {
                let y = &mut f.fighters[at];
                y.pressed_ms = now;
                y.rout_until = y.rout_until.min(now);
            }
        }
        Self::settle_damage(t, f, &taken, &shares, now, rng)
    }

    /// Гвардия маршала стоит, пока в его армии есть кому драться, кроме неё (`x:55a330`).
    fn guard_waits(&self, f: &Fight, x: &Fighter) -> bool {
        let Src::Guard(a) = x.src else { return false };
        (f.fighters.iter()).any(|y| {
            y.src != x.src && y.src.army() == Some(a) && y.men > 0 && y.state == FState::Fighting
        })
    }
}
