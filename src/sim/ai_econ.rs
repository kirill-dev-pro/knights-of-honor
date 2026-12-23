//! Экономический ход ИИ (Q21, раз в `economy_tick`): двор (найм по чертам), наместники, торговые пути,
//! ход провинций — стройка по спискам `ai_build.in2`, гарнизон или выжидание, решения войны и мира.

use crate::data::politmap::ProvinceId;

use super::ai::{AiDifficulty, ai_build};
use super::army::{GARRISON_SLOTS, Squad, UnitId};
use super::army_map::REL_SEA;
use super::army_world::{RecruitBlock, RecruitInto};
use super::court::{hire_cost, wage_for};
use super::diplomacy::{DiplTables, Gift, PeaceTerms, Personality, Proposal, Trait};
use super::goods::TradeMode;
use super::rng::SimRng;
use super::tables::{Profession, SimTables};
use super::town::Availability;
use super::world::SimWorld;

/// `AI_RESERVE`: золото, которое ИИ держит в казне сверх цены (+ Жадность × 10).
pub const AI_RESERVE: i64 = 500;
/// `AI_WAGE`: прибавку жалованья найма ИИ покрывает сальдо такта плюс казна / столько тактов (≈ 17 мин).
pub const AI_WAGE_TICKS: i64 = 200;
/// `AI_HIRES`: рыцарей за ход не больше.
pub const AI_HIRES_PER_TURN: usize = 1;
/// `AI_WAR_GOAL`: делитель шанса войны за провинцию (`ClaimAIWarChance` × желание / 100 / это).
pub const AI_WAR_GOAL_DAMP: i64 = 4;
/// `AI_WAR_WEARY`: после стольких мс войны без перевеса ИИ ищет мира.
pub const AI_WAR_WEARY_MS: u64 = 1_200_000;

impl SimWorld {
    /// Резерв казны державы (`AI_RESERVE`).
    pub fn ai_reserve(&self, k: usize) -> i64 {
        AI_RESERVE + self.diplomacy.ruler(k).scales().greed * 10
    }

    pub(crate) fn ai_economy_turn(
        &mut self,
        t: &SimTables,
        d: &AiDifficulty,
        k: usize,
        now: u64,
        rng: &mut SimRng,
    ) {
        self.ai_hire(t, k, now, rng);
        self.ai_governors(t, k, now);
        self.ai_routes(t, k, now);
        self.ai_provinces(t, k, now, rng);
        self.ai_war_and_peace(t, d, k, now, rng);
    }

    // -----------------------------------------------------------------------------------------
    // двор
    // -----------------------------------------------------------------------------------------

    /// Сколько рыцарей каждой профессии хочет держава (`AI_COURT`, порядок [`Profession::ALL`]): маршалы
    /// по числу провинций и черте (воинственный / захватчик +1, миролюбивый −1), купцы по договорам и
    /// Жадности, клирик набожному, управляющий и зодчий — с 3 и 5 провинций, шпион при Шпионаже ≥ 75.
    pub fn ai_court_plan(&self, k: usize) -> [usize; 6] {
        let r = self.diplomacy.ruler(k);
        let sc = r.scales();
        let n = self.kingdoms[k].provinces.len();
        let mut marshals = 1 + (n >= 4) as usize + (n >= 8) as usize;
        if sc.expansionism >= 75 || r.trait_ == Trait::Militarist {
            marshals += 1;
        }
        if r.trait_ == Trait::Pacifist && marshals > 1 {
            marshals -= 1;
        }
        let trades = self
            .trade_agreements
            .iter()
            .filter(|&&(a, b)| a == k || b == k)
            .count();
        let merchants = trades.min(1 + sc.greed as usize / 40).min(3);
        let cleric = (r.trait_ == Trait::Religious || sc.humanism >= 75) as usize;
        let landlord = (n >= 3) as usize;
        let builder = (n >= 5) as usize;
        let spy = (sc.espionage >= 75) as usize;
        [marshals.min(4), merchants, cleric, landlord, builder, spy]
    }

    fn ai_hire(&mut self, t: &SimTables, k: usize, now: u64, rng: &mut SimRng) {
        let plan = self.ai_court_plan(k);
        let at_war = !self.enemies_of(k).is_empty();
        // порядок: маршал (на войне или без маршалов — первым), купец, остальные
        let mut order: Vec<usize> = vec![0, 1, 3, 4, 2, 5];
        let marshals = self.kingdoms[k].court.paid_count(Profession::Marshal);
        if !at_war && marshals > 0 {
            order = vec![1, 0, 3, 4, 2, 5];
        }
        let mut hired = 0;
        for pi in order {
            if hired >= AI_HIRES_PER_TURN || self.kingdoms[k].court.is_full() {
                break;
            }
            let prof = Profession::ALL[pi];
            let have = self.kingdoms[k].court.paid_count(prof);
            if have >= plan[pi] {
                continue;
            }
            let kd = &self.kingdoms[k];
            let cost = hire_cost(t, prof);
            let wage_up = wage_for(t, prof, have + 1) - wage_for(t, prof, have);
            // жалованье: сальдо (с прибавкой ИИ) плюс казна на `AI_WAGE_TICKS` тактов вперёд
            let can_pay = kd.balance.total + kd.balance.ai_bonus + kd.treasury.gold / AI_WAGE_TICKS;
            if kd.treasury.gold < cost + self.ai_reserve(k) || can_pay < wage_up {
                continue;
            }
            // с таблицами двора — кандидат окна найма (имя, лицо, внедрение чужого шпиона); нет кандидатов
            // или таблиц — «голый» рыцарь
            let res = match self.ai.kt.0.clone() {
                Some(kt) => {
                    let n = self.hire_candidates(&kt, k, prof, None).len();
                    if n > 0 {
                        let pick = rng.below(n as u64) as usize;
                        self.hire_knight(t, &kt, k, prof, pick, None)
                    } else {
                        self.hire(t, k, prof, 0)
                    }
                }
                None => self.hire(t, k, prof, 0),
            };
            if let Ok(id) = res {
                hired += 1;
                self.ai.stats.hires += 1;
                self.ai.note(now, k, format!("найм: {prof:?}"));
                if prof == Profession::Spy {
                    self.ai_send_spy(k, id);
                }
            }
        }
    }

    /// Шпион ИИ встаёт в очередь при дворе главного врага (иначе — сильнейшего соседа); миссии — Q13.
    fn ai_send_spy(&mut self, k: usize, id: super::court::KnightId) {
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

    /// Свободные рыцари (не маршалы и не шпионы) — наместниками самых ценных провинций.
    fn ai_governors(&mut self, t: &SimTables, k: usize, now: u64) {
        let free: Vec<_> = self
            .governor_candidates(k)
            .into_iter()
            .filter(|&id| self.governed_by(k, id).is_none())
            .filter(|&id| !self.kingdoms[k].routes.iter().any(|r| r.merchant == id))
            .filter(|&id| {
                self.kingdoms[k]
                    .court
                    .get(id)
                    .is_some_and(|kn| !kn.royal && kn.profession != Profession::Merchant)
            })
            .collect();
        if free.is_empty() {
            return;
        }
        let mut provs: Vec<(i64, ProvinceId)> = self.kingdoms[k]
            .provinces
            .iter()
            .filter(|&&p| self.province(p).is_some_and(|x| x.governor.is_none()))
            .map(|&p| (self.realm_value(t, k, p).total(), p))
            .collect();
        provs.sort_by(|a, b| b.cmp(a));
        for (id, (_, p)) in free.into_iter().zip(provs) {
            if self.appoint_governor(t, p, Some(id)).is_ok() {
                self.ai.stats.governors += 1;
                self.ai
                    .note(now, k, format!("наместник в {}", self.ai_pkey(p)));
            }
        }
    }

    /// Купцы без пути — к партнёру по договору (сначала к тому, с кем пути ещё нет).
    fn ai_routes(&mut self, t: &SimTables, k: usize, now: u64) {
        let merchants: Vec<_> = self.kingdoms[k]
            .court
            .knights
            .iter()
            .filter(|(_, kn)| kn.profession == Profession::Merchant && kn.at_court())
            .map(|(&id, _)| id)
            .filter(|id| !self.kingdoms[k].routes.iter().any(|r| r.merchant == *id))
            .filter(|&id| self.governed_by(k, id).is_none())
            .collect();
        for m in merchants {
            let mut partners: Vec<(usize, usize, usize)> = self
                .trade_agreements
                .iter()
                .filter_map(|&(a, b)| match (a == k, b == k) {
                    (true, _) => Some(b),
                    (_, true) => Some(a),
                    _ => None,
                })
                .filter(|&o| self.alive(o) && !self.at_war(k, o))
                .map(|o| {
                    let used = self.kingdoms[k]
                        .routes
                        .iter()
                        .filter(|r| r.partner == o)
                        .count();
                    (used, usize::MAX - self.kingdoms[o].provinces.len(), o)
                })
                .collect();
            partners.sort_unstable();
            let Some(&(_, _, partner)) = partners.first() else {
                return;
            };
            if self
                .open_trade_route(t, k, partner, m, TradeMode::Gold)
                .is_ok()
            {
                self.ai.stats.routes += 1;
                self.ai
                    .note(now, k, format!("торговый путь → {}", self.ai_kkey(partner)));
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // стройка
    // -----------------------------------------------------------------------------------------

    /// Очередь построек провинции (`AI_BUILD_ORDER`): на войне и у границы с врагом — укрепления, потом
    /// армия; воинственным (Миролюбие < 50) — первые ступени армии раньше развития; прочее — обычные
    /// постройки по выходу на золото ([`SimWorld::building_score`]).
    pub fn ai_build_order(&self, t: &SimTables, k: usize, p: ProvinceId) -> Vec<usize> {
        let sc = self.diplomacy.ruler(k).scales();
        let ids = |lists: &[&[&str]]| -> Vec<usize> {
            lists
                .iter()
                .flat_map(|l| l.iter())
                .filter_map(|id| t.building(id))
                .collect()
        };
        let army = ids(&ai_build::ARMY);
        let fort = ids(&ai_build::FORTIFICATIONS);
        let listed: Vec<usize> = army.iter().chain(&fort).copied().collect();
        let mut ordinary: Vec<(i64, usize)> = (0..t.buildings.len())
            .filter(|b| !listed.contains(b))
            .map(|b| (Self::building_score(t, b, &sc), b))
            .collect();
        ordinary.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let ordinary: Vec<usize> = ordinary.into_iter().map(|(_, b)| b).collect();
        let threatened = self.ai_border_enemy(k, p);
        let mut out = Vec::new();
        if threatened {
            out.extend(&fort);
            out.extend(&army);
            out.extend(&ordinary);
        } else if sc.pacifism < 50 {
            out.extend(army.iter().take(4));
            out.extend(&ordinary);
            out.extend(fort.iter().take(2));
            out.extend(army.iter().skip(4));
            out.extend(fort.iter().skip(2));
        } else {
            out.extend(&ordinary);
            out.extend(fort.iter().take(1));
            out.extend(&army);
            out.extend(fort.iter().skip(1));
        }
        out
    }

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
    /// закладывает постройку (вес 2), пополняет гарнизон (вес 1) или ждёт ([`SimWorld::ai_spend_pct`]). Пустой
    /// гарнизон — прежде всего.
    pub(super) fn ai_provinces(&mut self, t: &SimTables, k: usize, now: u64, rng: &mut SimRng) {
        for p in self.kingdoms[k].provinces.clone() {
            let spend = self.ai_spend_pct(k);
            let build = self.ai_build_pick(t, k, p);
            let empty = (self.armies.garrison(p)).is_some_and(|g| g.squads.is_empty());
            let garrison = empty || self.ai_garrison_wants(t, k, p, rng);
            let w = [2 * (build.is_some() && !empty) as i64, garrison as i64];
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

    /// Что заложить в провинции: первая доступная по [`SimWorld::ai_build_order`], чтобы осталось `AI_RESERVE`.
    fn ai_build_pick(&self, t: &SimTables, k: usize, p: ProvinceId) -> Option<usize> {
        let gold = self.kingdoms[k].treasury.gold - self.ai_reserve(k);
        let town = &self.province(p)?.town;
        if gold < 0 || town.construction.is_some() || town.level == 0 {
            return None;
        }
        self.ai_build_order(t, k, p).into_iter().find(|&b| {
            t.buildings[b].cost_gold <= gold
                && self.build_availability(t, p, b) == Availability::Available
        })
    }

    // -----------------------------------------------------------------------------------------
    // гарнизоны (`x:7036c0`, `x:703740`, `x:707b10`)
    // -----------------------------------------------------------------------------------------

    /// Хочет ли провинция ещё отряд: есть кого нанять лучше крестьян; полный гарнизон без крестьян меняют
    /// нечасто — 1/3 ходов, а если есть отряд дешевле типа 7 — 2/3.
    fn ai_garrison_wants(&self, t: &SimTables, k: usize, p: ProvinceId, rng: &mut SimRng) -> bool {
        let at = &t.army;
        let militia = at.unit("militia");
        if self
            .ai_garrison_pick(t, k, p, rng)
            .is_none_or(|(u, ..)| Some(u) == militia)
        {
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
            .filter_map(|o| Some((o.unit, o.gold, Self::ai_garrison_slot(t, g, o.unit)?)))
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

    /// Место в гарнизоне под отряд `u` (`x:7058e0`, `x:705700`): свободное (`Some(None)`) или самого дешёвого
    /// отряда — крестьян меняют на любых, прочих на более дорогих того же рода, иного рода — на вдвое дороже.
    fn ai_garrison_slot(t: &SimTables, g: &[Squad], u: UnitId) -> Option<Option<usize>> {
        let at = &t.army;
        if g.len() < GARRISON_SLOTS {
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
        for i in 0..3 {
            let g = &self.armies.garrisons[p as usize - 1].squads;
            let room = g.len() < GARRISON_SLOTS || g.iter().any(|s| Some(s.unit) == militia);
            if i > 0 && !room {
                return;
            }
            let Some((u, gold, slot)) = self.ai_garrison_pick(t, k, p, rng) else {
                return;
            };
            if gold > self.kingdoms[k].treasury.gold {
                return;
            }
            if let Some(i) = slot {
                self.armies.garrisons[p as usize - 1].squads.remove(i);
            }
            if self.recruit(t, k, p, u, RecruitInto::Garrison).is_err() {
                return;
            }
            self.ai.stats.garrison_recruits += 1;
        }
    }

    // -----------------------------------------------------------------------------------------
    // война и мир
    // -----------------------------------------------------------------------------------------

    /// Лучшая чужая провинция у наших границ для войны (`AI_WAR_GOAL`): по [`SimWorld::realm_value`], за
    /// коротким морем (Q32) — в долю [`SimWorld::realm_attraction`];
    /// хозяин — не союзник, не родня, не вассал/сюзерен, без «долгого мира»; честный (Честь ≥ 50) не рвёт
    /// пакт.
    pub fn ai_war_target(&self, t: &SimTables, k: usize) -> Option<(ProvinceId, usize, i64)> {
        let sc = self.diplomacy.ruler(k).scales();
        let now = self.tick_time_ms();
        let mut seen = Vec::new();
        let mut best: Option<(i64, ProvinceId, usize)> = None;
        for &mine in &self.kingdoms[k].provinces {
            let map = self.army_map();
            let seas = map.seas.get(mine as usize).into_iter().flatten();
            let by_sea = seas
                .map(|l| l.to)
                .filter(|&q| map.relation(mine, q) == REL_SEA);
            for q in self.ai_adjacent(mine).into_iter().chain(by_sea) {
                if seen.contains(&q) {
                    continue;
                }
                seen.push(q);
                let Some(b) = self.province(q).and_then(|x| x.owner) else {
                    continue;
                };
                if b == k
                    || !self.alive(b)
                    || self.is_vassal(b)
                    || self.vassal_pair(k, b)
                    || self.allied(k, b)
                    || self.kin(k, b)
                    || self.diplomacy.truce_left_ms(k, b, now).is_some()
                    || (self.has_nap(k, b) && sc.honor >= 50)
                {
                    continue;
                }
                let mut v = self.realm_value(t, k, q).total();
                if map.link(mine, q).is_none() && !map.is_empty() {
                    v = v * self.realm_attraction(k, b, q) / 100;
                }
                if best.is_none_or(|(bv, bp, _)| v > bv || (v == bv && q < bp)) {
                    best = Some((v, q, b));
                }
            }
        }
        best.map(|(v, p, b)| (p, b, v))
    }

    fn ai_war_and_peace(
        &mut self,
        t: &SimTables,
        d: &AiDifficulty,
        k: usize,
        now: u64,
        rng: &mut SimRng,
    ) {
        if !self.diplomacy.ready || self.is_vassal(k) {
            return;
        }
        let dt = DiplTables::from_sim(t);
        let enemies = self.enemies_of(k);
        // союзников — на войну (по разу на врага)
        for &b in &enemies {
            if self.ai.kingdoms[k].called.contains(&b) {
                continue;
            }
            self.ai.kingdoms[k].called.push(b);
            for ally in self.allies_of(k) {
                if ally != b && !self.at_war(ally, b) {
                    let _ = self.propose(t, k, ally, Proposal::CallToArms(b));
                    self.ai.stats.ally_calls += 1;
                }
            }
        }
        self.ai.kingdoms[k].called.retain(|b| enemies.contains(b));
        // мир
        for &b in &enemies {
            let sc = self.ai_scales_towards(d, k, b);
            let ratio = self.strength_ratio(&dt, k, b);
            let since = self
                .diplomacy
                .war_since
                .get(&((k.min(b)) as u16, (k.max(b)) as u16))
                .copied()
                .unwrap_or(now);
            let weary = now.saturating_sub(since) > AI_WAR_WEARY_MS && ratio < 150;
            let mine = self.kingdoms[k].provinces.len();
            let theirs = self.kingdoms[b].provinces.len();
            if (ratio < 60 || weary) && rng.chance_pct(25 + sc.pacifism / 2) {
                let terms = if ratio < 30 && mine <= 2 && theirs >= 3 * mine {
                    PeaceTerms::BecomeVassal
                } else if ratio < 60 {
                    PeaceTerms::Give(Gift::Gold(0))
                } else {
                    PeaceTerms::White
                };
                let p = Proposal::Peace(terms);
                let p = if self.dipl_check(t, k, b, &p).is_ok() {
                    p
                } else {
                    Proposal::Peace(PeaceTerms::White)
                };
                if self.propose(t, k, b, p).is_ok() {
                    self.ai.stats.peace_offers += 1;
                    self.ai.note(
                        now,
                        k,
                        format!("мир → {}: {}", self.ai_kkey(b), p.name_ru()),
                    );
                }
            } else if ratio > 300 && theirs <= 2 && rng.chance_pct(sc.arrogance / 4) {
                let p = Proposal::Peace(PeaceTerms::DemandVassal);
                if self.propose(t, k, b, p).is_ok() {
                    self.ai.stats.peace_offers += 1;
                }
            }
        }
        // война за провинцию
        let enemies = self.enemies_of(k);
        let sc0 = self.diplomacy.ruler(k).scales();
        let max_wars = 1 + (sc0.expansionism >= 75) as usize;
        if enemies.len() >= max_wars {
            return;
        }
        let ready = self
            .armies
            .of_kingdom(k)
            .filter(|a| a.squads.len() >= d.min_invade_army_squads)
            .count();
        if ready == 0 {
            return;
        }
        let Some((p, b, value)) = self.ai_war_target(t, k) else {
            return;
        };
        let sc: Personality = self.ai_scales_towards(d, k, b);
        let ratio = self.strength_ratio(&dt, k, b);
        if ratio < 100 + sc.pacifism {
            return;
        }
        let rel = self.relation(k, b) as i64;
        let desire = (sc.expansionism - sc.pacifism / 2 + (ratio - 100) / 10 + value / 50_000
            - rel / 20)
            .clamp(0, 100);
        let chance = desire * dt.claim_ai[0] / 100 / AI_WAR_GOAL_DAMP;
        if rng.chance_pct(chance) && self.dipl_declare_war(t, k, b).is_ok() {
            self.ai.kingdoms[k].war_goal = Some(p);
            self.ai.stats.wars += 1;
            self.ai.note(
                now,
                k,
                format!("война → {} за {}", self.ai_kkey(b), self.ai_pkey(p)),
            );
        }
    }
}
