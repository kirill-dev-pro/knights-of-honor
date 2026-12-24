//! Экономический ход ИИ (раз в `economy_tick`, `x:704640`, Q40): Сила державы, ход провинций — случайная стройка, гарнизон
//! или выжидание, — заморские товары, налог, церковь. Двор — [`super::ai_court`], планы стройки — [`super::ai_plan`].

use crate::data::politmap::ProvinceId;

use super::army::{GARRISON_SLOTS, Squad, UnitId};
use super::army_world::{RecruitBlock, RecruitInto};
use super::happiness::TaxRate;
use super::rng::SimRng;
use super::tables::{GoodId, Profession, SimTables};
use super::world::SimWorld;

/// С такой казны держава выписывает заморский товар (`globals.in2 [AI] exotics_gold_threshold`).
pub const AI_EXOTIC_GOLD: i64 = 4500;
/// Средний риск мятежа, до которого ИИ берёт обычный налог (`x:703590`: 0x23).
const TAX_RISK: i64 = 35;

impl SimWorld {
    /// Экономический ход (`x:704640`): Сила, провинции, заморские товары, налог, церковь. Двор — в военном ходе
    /// ([`super::ai_court`]).
    pub(crate) fn ai_economy_turn(&mut self, t: &SimTables, k: usize, now: u64, rng: &mut SimRng) {
        // Силу поднимают, если на это уйдёт не больше двух третей казны
        if self.power_cost(t, k).1 * 3 <= self.kingdoms[k].treasury.gold * 2 {
            let _ = self.raise_power(t, k);
        }
        self.ai_provinces(t, k, now, rng);
        self.ai_exotics(t, k, now, rng);
        self.ai_taxes(t, k);
        self.ai_church(t, k);
    }

    /// Шпион ИИ встаёт в очередь при дворе главного врага (иначе — сильнейшего соседа); миссии — Q13.
    pub(super) fn ai_send_spy(&mut self, k: usize, id: super::court::KnightId) {
        let target = self.enemies_of(k).first().copied().or_else(|| {
            self.neighbours(k)
                .into_iter()
                .filter(|&o| self.alive(o))
                .max_by_key(|&o| (self.diplomacy.power.ratings.get(o).copied().unwrap_or(0), o))
        });
        if let Some(target) = target {
            let _ = self.infiltrate(k, id, target);
        }
    }

    /// Заморский товар (`x:7042b0`): при богатой казне и доходе выше содержания — случайный из недостающих
    /// преимуществам державы, чаще — нужный нескольким; через первое свободное адмиралтейство.
    fn ai_exotics(&mut self, t: &SimTables, k: usize, now: u64, rng: &mut SimRng) {
        let kd = &self.kingdoms[k];
        if kd.treasury.gold < AI_EXOTIC_GOLD
            || kd.balance.total + kd.balance.inflation <= t.econ.upkeep_exotic
        {
            return;
        }
        let have =
            |g: usize| kd.goods.has(g as GoodId) || kd.imports.iter().any(|i| i.good as usize == g);
        let w: Vec<u64> = (t.goods.iter().enumerate())
            .map(|(g, d)| {
                let need = t.advantages.iter().filter(|a| a.requires.has(g as GoodId));
                if d.exotic && !have(g) {
                    need.count() as u64
                } else {
                    0
                }
            })
            .collect();
        if w.iter().sum::<u64>() == 0 {
            return;
        }
        let g = rng.weighted(&w) as GoodId;
        for p in self.kingdoms[k].provinces.clone() {
            if self.order_exotic(t, k, g, p).is_ok() {
                self.ai.note(
                    now,
                    k,
                    format!("заморский товар: {}", t.goods[g as usize].id),
                );
                return;
            }
        }
    }

    /// Налог (`x:703590`): тиранический, если и с ним провинции в среднем спокойны; обычный, пока средний риск
    /// меньше [`TAX_RISK`]; иначе никакого.
    fn ai_taxes(&mut self, t: &SimTables, k: usize) {
        let rate = self.ai_tax_rate(t, k);
        if rate != self.kingdoms[k].tax {
            self.set_tax_rate(t, k, rate);
        }
    }

    pub fn ai_tax_rate(&self, t: &SimTables, k: usize) -> TaxRate {
        let kd = &self.kingdoms[k];
        let now = kd.tax.happiness(&t.happiness);
        let n = kd.provinces.len().max(1) as i64;
        let risk = |rate: TaxRate| -> i64 {
            let d = now - rate.happiness(&t.happiness);
            (kd.provinces.iter().filter_map(|&p| self.province(p)))
                .map(|p| (p.risk + d).max(0))
                .sum::<i64>()
                / n
        };
        match (kd.tax, risk(kd.tax)) {
            (TaxRate::Double, ..=4) | (TaxRate::Normal, 5..TAX_RISK) => kd.tax,
            _ if risk(TaxRate::Double) == 0 => TaxRate::Double,
            _ if risk(TaxRate::Normal) < TAX_RISK => TaxRate::Normal,
            _ => TaxRate::None,
        }
    }

    // -----------------------------------------------------------------------------------------
    // стройка
    // -----------------------------------------------------------------------------------------

    /// Граничит ли провинция с землёй врага (войны державы).
    pub fn ai_border_enemy(&self, k: usize, p: ProvinceId) -> bool {
        let enemies = self.enemies_of(k);
        if enemies.is_empty() {
            return false;
        }
        self.ai_adjacent(p).into_iter().any(|q| {
            self.province(q)
                .and_then(|x| x.owner)
                .is_some_and(|o| enemies.contains(&o))
        })
    }

    /// Соседи провинции: граф армий, без него — смежность Q11.
    pub fn ai_adjacent(&self, p: ProvinceId) -> Vec<ProvinceId> {
        let map = self.army_map();
        if !map.is_empty() {
            return map
                .links
                .get(p as usize)
                .map(|l| l.iter().map(|x| x.to).collect())
                .unwrap_or_default();
        }
        self.diplomacy
            .adjacency
            .get((p as usize).wrapping_sub(1))
            .map(|l| l.iter().map(|&q| q as ProvinceId).collect())
            .unwrap_or_default()
    }

    /// Ход провинций (`x:704640` → `x:703e80`): каждая провинция державы за экономический ход делает что-то одно —
    /// закладывает постройку (вес 2), пополняет гарнизон (вес 1) или ждёт ([`SimWorld::ai_spend_pct`]).
    pub(super) fn ai_provinces(&mut self, t: &SimTables, k: usize, now: u64, rng: &mut SimRng) {
        for p in self.kingdoms[k].provinces.clone() {
            let spend = self.ai_spend_pct(k);
            let build = self.ai_build_pick(t, k, p, rng);
            let garrison = self.ai_garrison_wants(t, k, p, rng);
            let w = [2 * build.is_some() as i64, garrison as i64];
            let wait = (100 - spend) * (w[0] + w[1]) / spend;
            if w == [0, 0] {
                continue;
            }
            match rng.weighted(&[w[0] as u64, w[1] as u64, wait as u64]) {
                0 => {
                    let b = build.expect("вес постройки");
                    if self.start_building(t, p, b).is_ok() {
                        self.ai.stats.builds += 1;
                        let line = format!("стройка: {} в {}", t.buildings[b].id, self.ai_pkey(p));
                        self.ai.note(now, k, line);
                    }
                }
                1 => self.ai_garrison(t, k, p, rng),
                _ => {}
            }
        }
        // подъём уровня города — только если ремейк его разрешил (в 1.05 ручного подъёма нет)
        if self.config.manual_town_upgrade {
            for p in self.kingdoms[k].provinces.clone() {
                let _ = self.upgrade_town(t, p);
            }
        }
    }

    /// Шанс (%), что провинция тратит, а не копит (`x:703e80`): P = 50 + казна × 50 / 7500 (до 100), и
    /// 100 − (100 − P)^(1/провинций) — чем больше держава, тем смелее каждая. Без маршала и с казной меньше
    /// дохода + 1000 — 1 %: копят на маршала.
    pub fn ai_spend_pct(&self, k: usize) -> i64 {
        let kd = &self.kingdoms[k];
        let gold = kd.treasury.gold;
        if kd.court.paid_count(Profession::Marshal) == 0
            && gold < kd.balance.total + kd.balance.ai_bonus + 1000
        {
            return 1;
        }
        let keep = 100 - (50 + gold * 50 / 7500).clamp(50, 100);
        let n = kd.provinces.len().max(1) as u32;
        // ⌈корень⌉ целыми: игра отбрасывает дробь у «100 − корень»
        100 - (0..=keep)
            .find(|r: &i64| r.saturating_pow(n) >= keep)
            .unwrap_or(keep)
    }

    // -----------------------------------------------------------------------------------------
    // гарнизоны (`x:7036c0`, `x:703740`, `x:707b10`)
    // -----------------------------------------------------------------------------------------

    /// Хочет ли провинция ещё отряд: есть кого нанять, хоть крестьян (`x:703730`, Q38: так гарнизоны игры ими
    /// и полнятся); полный гарнизон без крестьян меняют нечасто — 1/3 ходов, а если есть отряд дешевле типа 7 — 2/3.
    fn ai_garrison_wants(&self, t: &SimTables, k: usize, p: ProvinceId, rng: &mut SimRng) -> bool {
        let at = &t.army;
        let militia = at.unit("militia");
        if self.ai_garrison_pick(t, k, p, rng).is_none() {
            return false;
        }
        let g = &self.armies.garrisons[p as usize - 1].squads;
        if g.len() < GARRISON_SLOTS || g.iter().any(|s| Some(s.unit) == militia) {
            return true;
        }
        let bar = at.slot_unit.get(&7).map_or(0, |&u| at.def(u).gold);
        let cheap = g.iter().any(|s| at.def(s.unit).gold < bar);
        rng.below(101) >= if cheap { 0x21 } else { 0x42 }
    }

    /// Отряд в гарнизон (`x:707b10`): случайный с весом бойцы × больший CTK, × 3/2 — такого типа ещё нет.
    /// Крестьян берут, лишь когда больше некого. По карману — казна с доходом за 6 тактов (`x:7037e0`).
    /// Отдаёт отряд, цену и место, которое он займёт (нет — свободное).
    fn ai_garrison_pick(
        &self,
        t: &SimTables,
        k: usize,
        p: ProvinceId,
        rng: &mut SimRng,
    ) -> Option<(UnitId, i64, Option<usize>)> {
        let at = &t.army;
        let kd = &self.kingdoms[k];
        let purse = kd.treasury.gold + 6 * (kd.balance.total + kd.balance.ai_bonus);
        let g = &self.armies.garrison(p)?.squads;
        let militia = at.unit("militia");
        let mut opts: Vec<_> = self
            .recruit_options(t, k, p, RecruitInto::Garrison)
            .into_iter()
            .filter(|o| {
                o.gold <= purse
                    && (o.blocks.iter())
                        .all(|b| matches!(b, RecruitBlock::NoGold | RecruitBlock::Full))
            })
            .filter_map(|o| {
                Some((
                    o.unit,
                    o.gold,
                    Self::ai_squad_slot(t, g, GARRISON_SLOTS, o.unit)?,
                ))
            })
            .collect();
        if opts.iter().any(|o| Some(o.0) != militia) {
            opts.retain(|o| Some(o.0) != militia);
        }
        let weights: Vec<u64> = (opts.iter())
            .map(|&(u, ..)| {
                let d = at.def(u);
                let w = d.size as i64 * d.ctk_melee.max(d.ctk_ranged);
                let fresh = !g.iter().any(|s| s.unit == u);
                (if fresh { w * 3 / 2 } else { w }) as u64
            })
            .collect();
        if weights.iter().sum::<u64>() == 0 {
            return None;
        }
        Some(opts[rng.weighted(&weights)])
    }

    /// Место из `slots` в гарнизоне или в армии под отряд `u` (`x:7058e0`, `x:705700`): свободное (`Some(None)`) или самого дешёвого
    /// отряда — крестьян меняют на любых, прочих на более дорогих того же рода, иного рода — на вдвое дороже.
    pub(super) fn ai_squad_slot(
        t: &SimTables,
        g: &[Squad],
        slots: usize,
        u: UnitId,
    ) -> Option<Option<usize>> {
        let at = &t.army;
        if g.len() < slots {
            return Some(None);
        }
        let (i, old) = (g.iter().enumerate()).min_by_key(|(_, s)| (at.def(s.unit).gold, s.men))?;
        let militia = at.unit("militia");
        if Some(u) == militia || old.unit == u {
            return None;
        }
        let (a, b) = (at.def(old.unit), at.def(u));
        let kin = a.mounted == b.mounted && (a.ctk_ranged > 0) == (b.ctk_ranged > 0);
        let better = Some(old.unit) == militia || b.gold > if kin { a.gold } else { a.gold * 2 };
        better.then_some(Some(i))
    }

    /// Наём в гарнизон (`x:703740`): отряд и, пока есть места или крестьяне, ещё до двух. Не по карману — ждут.
    fn ai_garrison(&mut self, t: &SimTables, k: usize, p: ProvinceId, rng: &mut SimRng) {
        let militia = t.army.unit("militia");
        let mut first = None;
        for i in 0..3 {
            let g = &self.armies.garrisons[p as usize - 1].squads;
            let room = g.len() < GARRISON_SLOTS
                || first != militia && g.iter().any(|s| Some(s.unit) == militia);
            if i > 0 && !room {
                return;
            }
            let Some((u, gold, slot)) = self.ai_garrison_pick(t, k, p, rng) else {
                return;
            };
            if gold > self.kingdoms[k].treasury.gold {
                return;
            }
            first = first.or(Some(u));
            if let Some(i) = slot {
                self.armies.garrisons[p as usize - 1].squads.remove(i);
            }
            if self.recruit(t, k, p, u, RecruitInto::Garrison).is_err() {
                return;
            }
            self.ai.stats.garrison_recruits += 1;
        }
    }
}
