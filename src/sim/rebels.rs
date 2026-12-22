//! Бунтовщики и лоялисты (Q18): записи учёта [`RebelLedger`] → армии на карте, риск мятежа с
//! потолками `rconst RR*`, знаменитые мятежники (опыт → звёзды → элита → государство), лоялисты
//! прежних хозяев, грабёж и сожжение зон, входы Q13 (мятежи армий и вторжения) и хуки Q15 (опыт).
//!
//! **Кто где** (отчёт 540–562, mechanics §11.2–11.3, `rconst.in2`):
//!
//! * **Риск мятежа** — [`super::happiness::revolt_risk_capped`] (флаг `REVOLT_RISK_RCONST`):
//!   счастье ±10, Сила ±5, иная вера −3, иная культура −1, лоялисты −5. Legacy-пороги притяжения
//!   `hconst` (`RIRebelOwnHap` −7, `RIRebelEnemyHap` −9; флаг `REBEL_LEGACY`) — дополнительный
//!   триггер броска: даже при неудаче `(риск + 1)/101` бунтуют провинции с настроением ≤ порога.
//! * **Отряды** — 3/5/7/9 по риску (`SpawnPerc/Count`) и по «силе ностальгии» лоялистов
//!   (`SpawnLoyalists*`: 10/20/30/100 → 3/5/7/9).
//! * **Лимиты** — одна армия бунтовщиков и одна лоялистов на провинцию, пять на королевство,
//!   следующие не раньше чем через 5 мин после разгрома (`NextRebelsKillTime`), на Европу 50
//!   местных / 50 лоялистских / 20 знаменитых (счётчики — живое число записей [`RebelLedger`],
//!   в сохранении).
//! * **Обычные бунтовщики** — крестьяне в белом, без знамени, жгут деревни: мышь раз в
//!   `RThinkMin…Max` (60…180 с) грабит и сжигает сельские зоны своей (или соседней своей же)
//!   провинции; сожжение — `ExpBurn` 50 опыта, грабёж — `ExpPlunder` 50.
//! * **Знаменитые мятежники** — 800 опыта (`ExpNeededForLeavingKingdom`): полевой бой 100, осада
//!   100, штурм 100, лагерь 100, крепость 100, переправа 50, грабёж 50, сожжение 50. Звёзды — по
//!   800 опыта за звезду (не больше 10, флаг `REBEL_STARS`): за звезду — элитный отряд из лучших
//!   юнитов королевства + пополнение 2 отрядов + бонус к атаке **вместо навыков** (1…3★ → 10 %,
//!   4…6★ → 30 %, 7+ → 50 %, флаг `REBEL_STAR_ATTACK`). С 4★ укрепляется и нападает на армии
//!   (`ThresholdStars1`, здоровье ≥ 50), с 6★ осаждает города с шансом 50 % (`ThresholdStars2`,
//!   `SiegePoss`, здоровье ≥ 70); при здоровье < 30 уходит в лагерь (`RebelsCampMinHealth`).
//!   **Взял город — основывает государство с именем этой провинции** (отчёт 556): свободный слот
//!   державы (без земель) или новый конец массива; вождь — маршал-рыцарь; армия становится его
//!   армией; держava без династии, если слота не было (flag `REBEL_KINGDOM`).
//! * **Лоялисты** — белый флаг и знамя прежнего хозяина (`patron`): появляются в провинции,
//!   которую только что потерял прежний владелец (окно 30 мин `loyalists_ms`), сила —
//!   `|ностальгия| × риск / LoyalistsRRNostalgyDiv (20)` × множители (в данных все 1) × 8, если у
//!   старого королевства не осталось земель (`LoyalistsNoRealmsNostalgyMult`). Воюют **за** прежнего
//!   хозяина (враждебны завоевателю) и исчезают, когда провинцию вернули (хук `conquer`).
//! * **Исчезновение** — на проверке провинции: местные `50 − 5 × звёзды` %, знаменитые
//!   `(число − 20) × 20 %` (обычно 0 — исчезают только в бою).
//! * **Входы Q13** — `take_army_revolts`: все армии державы становятся мятежными (маршал остаётся —
//!   «маршал-мятежник»); `take_invasions`: мятежные армии с маршалом идут вторгаться в «самую
//!   ненавистную цель» державы-нанимателя (цель вторжения заменяет державу мятежа).
//! * **Хуки Q15** — опыт за бой в `finish_battle`; **Q9** — Iron Fist уже работает через
//!   `vs_rebels` (армии бунтовщиков — `kingdom: None`); **Q12** — «отлучённого можно бить без
//!   штрафа» в `wars_started` (religion_world); **Q14** — `spawn_rebel_army`得到 потребитель.
//!
//! Поток зерна — [`Stream::Rebels`] (существующий): проверки провинций, исчезновение, мысли
//! бунтовщиков, имена вождя.
//!
//! Флаги ([`RebelsConfig`], `docs/REBELS.md`): `REVOLT_RISK_RCONST`, `REBEL_LEGACY`,
//! `REBEL_DISAPPEAR`, `REBELS_OFF`, `REBEL_STARS`, `REBEL_STAR_ATTACK`, `REBEL_KINGDOM`.

use super::army::{
    ARMY_SQUADS, ArmyId, ArmyState, Battle, BattleKind, MPX, Order, RebelTag, Target, UnitId,
};
use super::army_map::dist_mpx;
use super::court::{Court, Knight, KnightId};
use super::happiness::{
    KingdomMood, RebelArmy, loyalist_squads, rebel_squads, rebel_stars, rebels_roll,
};
use super::rng::{SimRng, Stream};
use super::tables::{Difficulty, Faith, Profession, ReligionState, SimTables};
use super::treasury::Treasury;
use super::world::{KingdomState, SimEvent, SimWorld};
use super::zones::{ZONE_MAX_LEVEL, ZoneKind};
use crate::data::politmap::ProvinceId;

/// Переключатели бунтовщиков и лоялистов (флаги `REBELS_*`, `docs/REBELS.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RebelsConfig {
    /// Потолки `rconst RR*` в риске мятежа (счастье ±10, Сила ±5, вера −3, культура −1, лоялисты
    /// −5). Выключено — формула Q23d (−Σ факторов без потолков).
    pub risk_caps: bool,
    /// Legacy-пороги притяжения `hconst` (`RIRebelOwnHap` −7, `RIRebelEnemyHap` −9): бунт и при
    /// неудаче броска, если настроение провинции ≤ порога.
    pub legacy_triggers: bool,
    /// Исчезновение бунтовщиков на проверках провинций (50 − 5 × звёзды %).
    pub disappear: bool,
    /// Чит `bsnorebels` — бунты выключены (существующие бунтовщики живут).
    pub disabled: bool,
}

impl Default for RebelsConfig {
    fn default() -> Self {
        Self {
            risk_caps: true,
            legacy_triggers: true,
            disappear: true,
            disabled: false,
        }
    }
}

/// Бонус к атаке знаменитого мятежника за звёзды, % (вместо навыков маршала; флаг
/// `REBEL_STAR_ATTACK`, лестница как у Iron Fist — отчёт 690).
pub fn star_attack_pct(stars: u32) -> i64 {
    match stars {
        0 => 0,
        1..=3 => 10,
        4..=6 => 30,
        _ => 50,
    }
}

impl SimWorld {
    // -----------------------------------------------------------------------------------------
    // спавн: запись учёта + армия на карте
    // -----------------------------------------------------------------------------------------

    /// Потребитель входов бунтов (Q5b беспорядки, Q10 братья короля, Q12 откол, Q20 квесты, Q23d
    /// риск): запись [`RebelLedger`] + армия [`SimWorld::spawn_rebel_army`] (Q14) + событие.
    pub(crate) fn rebels_spawn(
        &mut self,
        t: &SimTables,
        province: u16,
        kingdom: usize,
        squads: u32,
        loyalist: bool,
        famous: bool,
    ) -> Option<ArmyId> {
        // чит `bsnorebels`: бунты выключены у всех источников (риск, беспорядки, откол, квесты,
        // братья короля)
        if self.config.rebels.disabled {
            return None;
        }
        let pid = province as ProvinceId;
        let patron = if loyalist {
            self.province(pid).and_then(|p| p.mood.loyal_patron)
        } else {
            None
        };
        let tag = RebelTag {
            against: kingdom,
            loyalist,
            famous,
            patron,
        };
        let id = self.spawn_rebel_army(t, pid, squads, tag);
        let ev = if loyalist {
            SimEvent::LoyalistsRose {
                province: pid,
                kingdom,
                patron,
                squads,
            }
        } else {
            SimEvent::RebelsRose {
                province: pid,
                kingdom,
                squads,
            }
        };
        self.rebels.spawn(RebelArmy {
            province,
            kingdom,
            squads,
            loyalist,
            famous,
            army: id,
        });
        self.events.push(ev);
        id
    }

    /// Запись учёта разгромлена (армия на карте исчезла): пауза 5 минут в провинции.
    pub(crate) fn rebels_kill_army(&mut self, t: &SimTables, id: ArmyId) {
        if self.rebels.index_of_army(id).is_some() {
            let _ = self.rebels.kill_by_army(&t.rebels, id, self.armies.time_ms);
        }
    }

    // -----------------------------------------------------------------------------------------
    // такт: проверки провинций, лоялисты, мысли, входы Q13
    // -----------------------------------------------------------------------------------------

    /// Такт бунтовщиков (из [`SimWorld::tick`], после беспорядков): проверка риска по провинциям,
    /// исчезновение, лоялисты, «мысли» армий на карте и входы Q13. События бунтов
    /// ([`SimEvent::RebelsRose`] / [`SimEvent::LoyalistsRose`]) кладёт [`SimWorld::rebels_spawn`].
    pub(crate) fn rebels_tick(&mut self, t: &SimTables, now: u64) {
        let cfg = self.config.rebels;
        self.rebels.ensure_loyal(self.provinces.len());
        let r = &t.rebels;
        let hard = self.config.difficulty == Difficulty::Hard;

        // 1. проверки провинций: исчезновение, бросок риска (+ legacy-пороги), бунт
        for pi in 0..self.provinces.len() {
            let Some(k) = self.provinces[pi].owner else {
                continue;
            };
            if now < self.rebels.next_check_ms[pi] {
                continue;
            }
            let id = self.provinces[pi].id;
            let mut rng = SimRng::stream(
                self.seed,
                Stream::Rebels,
                (pi as u64) << 40 | self.ticks_done,
            );
            let span = rng.range(r.realms_check_min, r.realms_check_max);
            self.rebels.next_check_ms[pi] = now + span;
            if cfg.disappear {
                self.rebels_disappear(t, id as u16, &mut rng);
            }
            let risk = self.provinces[pi].risk;
            let mut rose = !cfg.disabled && rebels_roll(&mut rng, risk);
            if !rose && cfg.legacy_triggers && !cfg.disabled {
                // «чаще всего смерть монарха и вступление в новую войну — даже в довольных
                // провинциях» (560): настроение ≤ RIRebelOwnHap — своё, ≤ RIRebelEnemyHap — враг в войне
                let hap = self.provinces[pi].happiness.total();
                let u = &t.unrest;
                rose = hap <= u.ri_rebel_own_hap
                    || (self.in_any_war(k) && hap <= u.ri_rebel_enemy_hap);
            }
            if !rose {
                continue;
            }
            if hard && self.player != Some(k) && rng.below(101) <= 49 {
                continue;
            }
            if self
                .rebels
                .spawn_block(r, id as u16, k, false, now)
                .is_some()
            {
                continue;
            }
            let Some(squads) = rebel_squads(r, risk) else {
                continue;
            };
            self.rebels_spawn(t, id as u16, k, squads, false, false);
        }

        // 2. лоялисты: провинции с окном 30 мин после завоевания
        for pi in 0..self.provinces.len() {
            let Some(k) = self.provinces[pi].owner else {
                continue;
            };
            let id = self.provinces[pi].id;
            if self.provinces[pi].mood.loyalists_ms == 0 {
                continue;
            }
            if now < self.rebels.loyal_next_ms[pi] {
                continue;
            }
            let mut rng = SimRng::stream(
                self.seed,
                Stream::Rebels,
                (pi as u64) << 40 | self.ticks_done | (1 << 63),
            );
            let span = rng.range(r.loyal_check_min, r.loyal_check_max);
            self.rebels.loyal_next_ms[pi] = now + span;
            if cfg.disabled {
                continue;
            }
            let Some(patron) = self.provinces[pi].mood.loyal_patron else {
                continue;
            };
            let nost = self.provinces[pi].mood.nostalgia.value;
            if nost >= 0 {
                continue;
            }
            let risk = self.provinces[pi].risk.max(0);
            let mut pct = (-nost) * risk / r.loyalists_rr_div.max(1);
            pct = pct
                * r.loyalists_base_mult
                * r.loyalists_wars_mult
                * r.loyalists_rel_mult
                * r.loyalists_army_mult;
            if self.kingdoms[patron].provinces.is_empty() {
                pct *= r.loyalists_no_realms_mult;
            }
            if self
                .rebels
                .spawn_block(r, id as u16, k, true, now)
                .is_some()
            {
                continue;
            }
            let Some(squads) = loyalist_squads(r, pct) else {
                continue;
            };
            self.rebels_spawn(t, id as u16, k, squads, true, false);
        }

        // 3. мысли бунтовщиков на карте + 4. входы Q13
        self.rebel_brains(t, now);
        self.rebel_spies_consumers(t);
    }

    /// Исчезновение бунтовщиков провинции на проверке: местные `50 − 5 × звёзды` %, знаменитые
    /// `(число − 20) × 20 %` (при ≤ 20 знаменитых на Европе — 0: исчезают только в бою).
    fn rebels_disappear(&mut self, t: &SimTables, province: u16, rng: &mut SimRng) {
        let r = &t.rebels;
        let famous_n = self.rebels.armies.iter().filter(|a| a.famous).count() as i64;
        let extra = (famous_n - r.famous_max as i64).max(0) * r.famous_extra_chance;
        let mut i = 0;
        while i < self.rebels.armies.len() {
            let (prov, id) = (self.rebels.armies[i].province, self.rebels.armies[i].army);
            if prov != province {
                i += 1;
                continue;
            }
            let stars = rebel_stars(self.rebels.experience_of(i), t.unrest.famous_exp) as i64;
            let chance = if self.rebels.armies[i].famous {
                extra
            } else {
                (r.disappear_base - r.disappear_per_star * stars).max(0)
            };
            if rng.chance_pct(chance) {
                if let Some(id) = id {
                    self.armies.armies.remove(&id);
                }
                let _ = self.rebels.disappear(i);
            } else {
                i += 1;
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // мысли бунтовщиков (RThinkMin…Max)
    // -----------------------------------------------------------------------------------------

    /// «Мысли» армий бунтовщиков: раз в `RThinkMin…Max` — грабёж зон, лагерь, укрепление, attack
    /// армии или осада города (звёзды знаменитого).
    fn rebel_brains(&mut self, t: &SimTables, now: u64) {
        let r = &t.rebels;
        let ids: Vec<ArmyId> = self
            .armies
            .armies
            .values()
            .filter(|a| a.rebel.is_some())
            .map(|a| a.id)
            .collect();
        for id in ids {
            if now < *self.rebels.think_ms.get(&id).unwrap_or(&0) {
                continue;
            }
            let mut rng = SimRng::stream(
                self.seed,
                Stream::Rebels,
                ((id as u64) << 32) | (now / r.think_max.max(1)),
            );
            let span = rng.range(r.think_min, r.think_max);
            self.rebels.think_ms.insert(id, now + span);
            self.rebel_think(t, id, now, &mut rng);
        }
        self.rebels
            .think_ms
            .retain(|id, _| self.armies.armies.contains_key(id));
    }

    fn rebel_think(&mut self, t: &SimTables, id: ArmyId, now: u64, rng: &mut SimRng) {
        let Some(a) = self.armies.get(id) else {
            return;
        };
        let Some(tag) = a.rebel else {
            return;
        };
        if a.is_marching() || a.in_battle().is_some() {
            return;
        }
        let r = &t.rebels;
        let stars = self.rebel_stars_of(t, id);
        let health = self.rebel_health(id);
        // 1. ранил или голоден — в лагерь
        if health < r.camp_min_health {
            self.rebel_rest(id, now, false, r.camp_min, r.camp_max, rng);
            return;
        }
        // 2. знаменитый 6★+: осада города (шанс SiegePoss, здоровье ≥ HealthNeededForSiege)
        if tag.famous
            && stars >= r.threshold_stars2
            && health >= r.health_siege
            && rng.chance_pct(r.siege_poss)
            && let Some(p) = self.rebel_siege_target(id, tag)
        {
            let _ = self.order_army(t, id, Order::March, Some(Target::Siege(p)));
            return;
        }
        // 3. знаменитый 4★+: напасть на армии или укрепиться
        if tag.famous && stars >= r.threshold_stars1 {
            if health >= r.health_attack_army
                && let Some(e) = self.rebel_army_target(t, id)
            {
                let _ = self.order_army(t, id, Order::Attack, Some(Target::Army(e)));
                return;
            }
            self.rebel_rest(id, now, true, r.fortify_min, r.fortify_max, rng);
            return;
        }
        // 4. лоялисты: бьют армии завоевателя (у них нет звёзд — но это ополчение прежнего хозяина)
        if tag.loyalist
            && health >= r.health_attack_army
            && let Some(e) = self.rebel_army_target(t, id)
        {
            let _ = self.order_army(t, id, Order::Attack, Some(Target::Army(e)));
            return;
        }
        // 5. грабёж и сожжение зон (своя провинция, затем соседние своей державы)
        if let Some((p, z)) = self.rebel_zone_target(id) {
            let _ = self.order_army(t, id, Order::March, Some(Target::Zone(p, z)));
            return;
        }
        // 6. лагерь (CampPoss 20 %)
        if rng.chance_pct(r.camp_poss) {
            self.rebel_rest(id, now, false, r.camp_min, r.camp_max, rng);
        }
    }

    /// Лагерь (C) или укрепление (F — бунтовщики укрепляются без Тактики) + срок до новой мысли.
    fn rebel_rest(
        &mut self,
        id: ArmyId,
        now: u64,
        fortify: bool,
        min: u64,
        max: u64,
        rng: &mut SimRng,
    ) {
        let Some(a) = self.armies.armies.get_mut(&id) else {
            return;
        };
        a.path.clear();
        a.target = None;
        a.state = if fortify {
            ArmyState::Fortified { since_ms: now }
        } else {
            ArmyState::Camping { since_ms: now }
        };
        let span = rng.range(min, max);
        self.rebels.think_ms.insert(id, now + span);
    }

    /// Враждебная армия в провинции или в радиусе зрения (`FightSightRadius`).
    fn rebel_army_target(&self, t: &SimTables, id: ArmyId) -> Option<ArmyId> {
        let a = self.armies.get(id)?;
        let r = (t.rebels.fight_sight_radius.max(1) * MPX).max(self.armies.rules.meet_radius * MPX);
        self.armies
            .armies
            .values()
            .filter(|b| b.id != id && !b.at_sea && b.in_battle().is_none())
            .filter(|b| self.hostile(a, b))
            .filter(|b| b.province == a.province || dist_mpx(a.pos, b.pos) <= r)
            .map(|b| (dist_mpx(a.pos, b.pos), b.id))
            .min()
            .map(|(_, id)| id)
    }

    /// Город знаменитого мятежника: своя провинция (державы `against`) или ближайшая её провинция.
    fn rebel_siege_target(&self, id: ArmyId, tag: RebelTag) -> Option<ProvinceId> {
        let a = self.armies.get(id)?;
        if self.hostile_province(None, Some(tag), a.province) {
            return Some(a.province);
        }
        let map = self.army_map();
        self.kingdoms
            .get(tag.against)
            .into_iter()
            .flat_map(|kd| kd.provinces.iter().copied())
            .filter(|&p| p != a.province)
            .filter_map(|p| map.camp_of(p).map(|c| (dist_mpx(a.pos, c), p)))
            .min()
            .map(|(_, p)| p)
    }

    /// Сельская зона под грабёж: своя провинция (фермы, деревни), затем соседние своей державы.
    fn rebel_zone_target(&self, id: ArmyId) -> Option<(ProvinceId, u16)> {
        let a = self.armies.get(id)?;
        let tag = a.rebel;
        let here = a.province;
        let free = |w: &SimWorld, p: ProvinceId| -> Option<u16> {
            let pr = w.province(p)?;
            if !w.hostile_province(None, tag, p) {
                return None;
            }
            let busy = |z: u16| {
                w.armies
                    .battles
                    .values()
                    .any(|b| b.province == p && b.zone == Some(z))
            };
            let mut best: Option<(u8, u8, u16)> = None;
            for (zi, z) in pr.zones.iter().enumerate() {
                if busy(zi as u16) || z.is_ruined() {
                    continue;
                }
                let prio = match z.kind {
                    ZoneKind::Farm => 0,
                    ZoneKind::Village => 1,
                    ZoneKind::Harbor => 2,
                    _ => 3,
                };
                let cand = (prio, ZONE_MAX_LEVEL - z.level, zi as u16);
                if best.is_none_or(|b| cand < b) {
                    best = Some(cand);
                }
            }
            best.map(|(_, _, z)| z)
        };
        if let Some(z) = free(self, here) {
            return Some((here, z));
        }
        // соседние провинции (рёбра графа): hostile_province решит, чья это земля
        let map = self.army_map();
        for pi in 0..self.provinces.len() {
            let q = self.provinces[pi].id;
            if q == here || map.link(here, q).is_none() {
                continue;
            }
            if let Some(z) = free(self, q) {
                return Some((q, z));
            }
        }
        None
    }

    // -----------------------------------------------------------------------------------------
    // опыт, звёзды, элита
    // -----------------------------------------------------------------------------------------

    /// Звёзды знаменитого мятежника (по опыту его записи учёта).
    pub fn rebel_stars_of(&self, t: &SimTables, id: ArmyId) -> u32 {
        let Some(i) = self.rebels.index_of_army(id) else {
            return 0;
        };
        rebel_stars(self.rebels.experience_of(i), t.unrest.famous_exp)
    }

    /// Здоровье армии бунтовщиков, %: бойцы от стартового числа (при появлении).
    pub fn rebel_health(&self, id: ArmyId) -> i64 {
        let Some(a) = self.armies.get(id) else {
            return 100;
        };
        if a.max_men == 0 {
            return 100;
        }
        (a.men() as i64 * 100 / a.max_men as i64).min(100)
    }

    /// Опыт бунтовщику за армию на карте: запись учёта, знаменитость (800), звёзды и элита.
    /// Возвращает `true`, если армия стала знаменитой.
    pub fn rebels_gain_xp_for_army(&mut self, t: &SimTables, id: ArmyId, xp: u32) -> bool {
        let Some(i) = self.rebels.index_of_army(id) else {
            return false;
        };
        let need = t.unrest.famous_exp;
        let before = rebel_stars(self.rebels.experience_of(i), need);
        let became = self.rebels.add_experience(t, i, xp);
        let after = rebel_stars(self.rebels.experience_of(i), need);
        if became {
            if let Some(a) = self.armies.armies.get_mut(&id)
                && let Some(tag) = &mut a.rebel
            {
                tag.famous = true;
            }
            self.refresh(t);
        }
        if after > before {
            let delta = (after - before).min(255) as u8;
            self.rebels.elite_stars[i] = after.min(255) as u8;
            self.rebel_elite_up(t, id, i, delta);
        }
        became
    }

    /// За звезду: пополнить `RefillEliteSquadsPerStar` отрядов, добавить `AddEliteSquadsPerStar`
    /// элитный отряд из лучших юнитов королевства и бонус к атаке вместо навыков.
    fn rebel_elite_up(&mut self, t: &SimTables, id: ArmyId, i: usize, delta: u8) {
        let r = &t.rebels;
        let stars = rebel_stars(self.rebels.experience_of(i), t.unrest.famous_exp);
        let unit = self.elite_unit(t, id);
        if let Some(a) = self.armies.armies.get_mut(&id) {
            a.attack_pct = star_attack_pct(stars);
            for _ in 0..delta {
                let mut refilled = 0;
                for s in a.squads.iter_mut() {
                    if refilled >= r.elite_refill_per_star {
                        break;
                    }
                    let size = t.army.def(s.unit).size;
                    if s.men < size {
                        s.men = size;
                        refilled += 1;
                    }
                }
                if a.squads.len() < ARMY_SQUADS
                    && let Some(u) = unit
                {
                    let size = t.army.def(u).size;
                    a.squads.push(super::army::Squad::full(&t.army, u));
                    a.max_men += size;
                }
            }
        }
    }

    /// Лучший юнит державы (её культура + добавки; иначе местный список края): максимум
    /// `CTK + защита` среди наймных неосадных.
    fn elite_unit(&self, t: &SimTables, id: ArmyId) -> Option<UnitId> {
        let a = self.armies.get(id)?;
        let at = &t.army;
        let owner = a.owner.or_else(|| a.rebel.map(|r| r.against));
        let mut pool: Vec<UnitId> = Vec::new();
        if let Some(k) = owner {
            pool.extend(at.kingdom_list(&self.kingdoms[k].key));
        }
        if let Some(p) = self.province(a.province) {
            pool.extend(at.local_list(&p.key));
        }
        let mut best: Option<(i64, UnitId)> = None;
        for u in pool {
            let d = at.def(u);
            if !d.recruitable || d.siege {
                continue;
            }
            let score = d.ctk_melee.max(d.ctk_ranged) + d.defence;
            if best.is_none_or(|(bs, _)| score > bs) {
                best = Some((score, u));
            }
        }
        best.map(|(_, u)| u)
    }

    /// Опыт бунтовщикам за только что кончившийся бой (`finish_battle`, Q15/Q14): поле 100, осада
    /// 100, штурм 100, лагерь 100, крепость 100, переправа 50, грабёж 50 (`Exp*`).
    pub(crate) fn rebel_battle_xp(&mut self, t: &SimTables, b: &Battle) {
        let r = &t.rebels;
        let ids: Vec<ArmyId> = b.attackers.iter().chain(&b.defenders).copied().collect();
        for id in ids {
            let rebel = self.armies.get(id).is_some_and(|a| a.rebel.is_some());
            if !rebel {
                continue;
            }
            let xp = match b.kind {
                BattleKind::OpenField => r.exp_open_field,
                BattleKind::RiverCross => r.exp_river,
                BattleKind::CampAssault => r.exp_camp,
                BattleKind::FortifiedCampAssault => r.exp_fort,
                BattleKind::Plunder => r.exp_plunder,
                BattleKind::TownAssault => r.exp_castle,
                BattleKind::Siege => r.exp_siege,
                BattleKind::Sea => r.exp_open_field,
            };
            self.rebels_gain_xp_for_army(t, id, xp);
        }
    }

    // -----------------------------------------------------------------------------------------
    // знаменитый мятежник основывает государство (отчёт 556)
    // -----------------------------------------------------------------------------------------

    /// Знаменитый мятежник взял город: основывает государство с именем провинции. Слот — свободная
    /// держава (без земель, место во дворе; preferred — с этой столицей) или новый конец массива;
    /// вождь — маршал-рыцарь (имя и лицо от зерна); армия становится его армией; провинция —
    /// через [`SimWorld::conquer`] (дипломатия, ностальгия, лоялисты прежнего хозяина).
    pub fn found_rebel_kingdom(
        &mut self,
        t: &SimTables,
        province: ProvinceId,
        army_id: ArmyId,
    ) -> Option<usize> {
        let a = self.armies.get(army_id)?;
        let tag = a.rebel?;
        if !tag.famous {
            return None;
        }
        let xp = self
            .rebels
            .index_of_army(army_id)
            .map_or(0, |i| self.rebels.experience_of(i));
        let faith = self.province(province)?.faith;
        let key = self.province(province)?.key.clone();
        let culture = self.province(province)?.culture;
        let k = self.rebel_kingdom_slot(t, province)?;
        // держава: имя провинции, вера и культура ProvinceState
        {
            let kd = &mut self.kingdoms[k];
            kd.key = key;
            kd.religion = ReligionState::initial(faith);
            kd.culture = culture;
            kd.capital = Some(province);
            kd.treasury = Treasury::new(t);
            kd.tax = super::happiness::TaxRate::Normal;
            kd.power = 0;
            kd.king_economy = 0;
            kd.mood = KingdomMood::default();
            kd.war_tax_ready_ms = 0;
            kd.routes.clear();
            kd.imports.clear();
            kd.books = 0;
        }
        let leader = self.rebel_leader(k, army_id, xp);
        let _ = self.conquer(t, province, k);
        // запись учёта больше не нужна — армия ушла державе
        if let Some(i) = self.rebels.index_of_army(army_id) {
            let _ = self.rebels.disappear(i);
        }
        if let Some(a) = self.armies.armies.get_mut(&army_id) {
            a.owner = Some(k);
            a.rebel = None;
            a.marshal = leader;
        }
        self.events.push(SimEvent::RebelKingdom {
            province,
            kingdom: k,
            army: army_id,
        });
        Some(k)
    }

    /// Слот державы для мятежного государства: свободная держава (без земель, не полный двор;
    /// сначала с этой столицей) или новый конец массива (rulers и ИИ догоняют).
    fn rebel_kingdom_slot(&mut self, t: &SimTables, province: ProvinceId) -> Option<usize> {
        let free: Vec<usize> = (0..self.kingdoms.len())
            .filter(|&k| {
                self.kingdoms[k].provinces.is_empty() && self.kingdoms[k].court.occupied() < 9
            })
            .collect();
        if let Some(k) = free
            .iter()
            .copied()
            .find(|&k| self.kingdoms[k].capital == Some(province))
            .or(free.first().copied())
        {
            return Some(k);
        }
        let k = self.kingdoms.len();
        self.kingdoms.push(KingdomState {
            key: String::new(),
            suzerain: None,
            religion: ReligionState::Catholic,
            culture: None,
            capital: None,
            provinces: Vec::new(),
            treasury: Treasury::new(t),
            court: Court::default(),
            tax: super::happiness::TaxRate::Normal,
            power: 0,
            king_economy: 0,
            mood: KingdomMood::default(),
            war_tax_ready_ms: 0,
            routes: Vec::new(),
            imports: Vec::new(),
            goods: Default::default(),
            advantages: Default::default(),
            balance: Default::default(),
            piety: Default::default(),
            books: 0,
        });
        self.diplomacy
            .rulers
            .resize_with(self.kingdoms.len(), Default::default);
        self.ai
            .kingdoms
            .resize_with(self.kingdoms.len(), Default::default);
        Some(k)
    }

    /// Вождь мятежников: маршал без навыков (звёзды — бонус атаки [`star_attack_pct`]), имя и лицо
    /// от зерна, опыт — опыт бунтовщика.
    fn rebel_leader(&mut self, k: usize, army_id: ArmyId, xp: u32) -> Option<KnightId> {
        let mut kn = Knight::new(Profession::Marshal, 0);
        kn.xp = xp;
        kn.title = "king".into();
        if let Some(kt) = self.ai.kt.0.clone() {
            let mut rng = SimRng::stream(self.seed, Stream::Rebels, 0x5EAF << 32 | army_id as u64);
            let names: Vec<&String> = kt.name_ru.keys().collect();
            if let Some(n) = names
                .first()
                .map(|_| names[rng.below(names.len() as u64) as usize])
            {
                kn.name = (*n).clone();
            }
            let arab = self.kingdoms[k].religion.faith() == Faith::Muslim;
            kn.portrait = kt.portrait_for(arab, rng.next_u64());
        }
        self.kingdoms[k].court.add(kn).ok()
    }

    // -----------------------------------------------------------------------------------------
    // входы Q13: мятежи армий и вторжения мятежных маршалов
    // -----------------------------------------------------------------------------------------

    /// `take_army_revolts`: все армии державы `e` становятся мятежными (маршал остаётся — личина
    /// шпиона, роль `rebel`). `take_invasions`: мятежные армии с маршалом державы `e` идут
    /// вторгаться в `against` — «самую ненавистную цель» державы-нанимателя (цель заменяет державу
    /// мятежа).
    pub(crate) fn rebel_spies_consumers(&mut self, t: &SimTables) {
        let revolts = std::mem::take(&mut self.spies.army_revolts);
        for (e, _by) in revolts {
            let ids: Vec<ArmyId> = self
                .armies
                .of_kingdom(e)
                .filter(|a| a.in_battle().is_none())
                .map(|a| a.id)
                .collect();
            for id in ids {
                if let Some(a) = self.armies.armies.get_mut(&id) {
                    a.owner = None;
                    a.rebel = Some(RebelTag {
                        against: e,
                        loyalist: false,
                        famous: false,
                        patron: None,
                    });
                    if a.is_marching() {
                        a.path.clear();
                        a.target = None;
                        a.state = ArmyState::Idle;
                    }
                }
            }
        }
        let invasions = std::mem::take(&mut self.spies.invasions);
        for (_by, e, against) in invasions {
            if self
                .kingdoms
                .get(against)
                .is_none_or(|kd| kd.provinces.is_empty())
            {
                continue;
            }
            let ids: Vec<ArmyId> = self
                .armies
                .armies
                .values()
                .filter(|a| {
                    a.owner.is_none()
                        && a.in_battle().is_none()
                        && a.marshal.is_some()
                        && a.rebel.is_some_and(|r| r.against == e && !r.loyalist)
                })
                .map(|a| a.id)
                .collect();
            for id in ids {
                if let Some(a) = self.armies.armies.get_mut(&id)
                    && let Some(tag) = &mut a.rebel
                {
                    tag.against = against;
                }
                if let Some(p) = self.rebel_invade_target(id, against) {
                    let _ = self.order_army(t, id, Order::March, Some(Target::Siege(p)));
                }
            }
        }
    }

    /// Цель вторжения: своя провинция (державы `against`) или ближайшая её провинция.
    fn rebel_invade_target(&self, id: ArmyId, against: usize) -> Option<ProvinceId> {
        let a = self.armies.get(id)?;
        let kd = self.kingdoms.get(against)?;
        if kd.provinces.contains(&a.province) {
            return Some(a.province);
        }
        let map = self.army_map();
        kd.provinces
            .iter()
            .copied()
            .filter(|&p| p != a.province)
            .filter_map(|p| map.camp_of(p).map(|c| (dist_mpx(a.pos, c), p)))
            .min()
            .map(|(_, p)| p)
    }

    // -----------------------------------------------------------------------------------------
    // лоялисты: исчезновение при смене владельца (хук `conquer`)
    // -----------------------------------------------------------------------------------------

    /// Лоялисты исчезают, когда провинция сменила владельца: их завоевавший ушёл (`against == old`)
    /// или провинцию вернули покровителю (`patron == old`).
    pub(crate) fn rebels_dismiss_loyalists(
        &mut self,
        province: ProvinceId,
        old_owner: Option<usize>,
    ) {
        let Some(old) = old_owner else {
            return;
        };
        let ids: Vec<ArmyId> = self
            .armies
            .armies
            .values()
            .filter(|a| {
                a.province == province
                    && a.rebel
                        .is_some_and(|r| r.loyalist && (r.against == old || r.patron == Some(old)))
            })
            .map(|a| a.id)
            .collect();
        for id in ids {
            self.armies.armies.remove(&id);
            self.rebels.think_ms.remove(&id);
            if let Some(i) = self.rebels.index_of_army(id) {
                let _ = self.rebels.disappear(i);
            }
            self.events
                .push(SimEvent::Army(super::army::ArmyEvent::Disbanded {
                    army: id,
                }));
        }
    }

    // -----------------------------------------------------------------------------------------
    // отладка (Shift+N / Shift+L, `game/rebels.rs`)
    // -----------------------------------------------------------------------------------------

    /// Shift+N: мятеж в провинции — есть бунтовщики (не лоялисты) → `+800` опыта каждому (звёзды,
    /// знаменитость); нет → принудительный бунт по таблице риска. Возвращает строку для журнала.
    pub fn debug_rebels(&mut self, t: &SimTables, province: ProvinceId) -> String {
        let key = self
            .province(province)
            .map(|p| p.key.clone())
            .unwrap_or_default();
        let Some(k) = self.province(province).and_then(|p| p.owner) else {
            return "q18: без владельца — бунта нет".into();
        };
        let ids: Vec<ArmyId> = self
            .armies
            .armies
            .values()
            .filter(|a| a.province == province && a.rebel.is_some_and(|r| !r.loyalist))
            .map(|a| a.id)
            .collect();
        if !ids.is_empty() {
            let n = ids.len();
            let mut stars = 0;
            for id in ids {
                self.rebels_gain_xp_for_army(t, id, t.unrest.famous_exp);
                stars = stars.max(self.rebel_stars_of(t, id));
            }
            return format!(
                "q18: опыт +{} в {key} — бунтовщиков {n}, звёзд {stars}",
                t.unrest.famous_exp
            );
        }
        let r = &t.rebels;
        let now = self.armies.time_ms;
        if let Some(block) = self.rebels.spawn_block(r, province as u16, k, false, now) {
            return format!("q18: лимит в {key} — {block:?}");
        }
        let risk = self.province(province).map_or(0, |p| p.risk);
        let squads = rebel_squads(r, risk.max(1)).unwrap_or(3);
        self.rebels_spawn(t, province as u16, k, squads, false, false);
        format!("q18: бунт в {key} — риск {risk} %, отрядов {squads}")
    }

    /// Shift+L: лоялисты в провинции — окно 30 мин, покровитель — владелец (отладка), 3 отряда.
    pub fn debug_loyalists(&mut self, t: &SimTables, province: ProvinceId) -> String {
        let key = self
            .province(province)
            .map(|p| p.key.clone())
            .unwrap_or_default();
        let Some(k) = self.province(province).and_then(|p| p.owner) else {
            return "q18: без владельца".into();
        };
        let r = &t.rebels;
        let now = self.armies.time_ms;
        if let Some(block) = self.rebels.spawn_block(r, province as u16, k, true, now) {
            return format!("q18: лимит лоялистов в {key} — {block:?}");
        }
        let Some(squads) = loyalist_squads(r, 10) else {
            return "q18: отрядов нет".into();
        };
        if let Ok(p) = self.province_mut(province) {
            p.mood.loyalists_ms = super::happiness::LOYALISTS_MS;
            p.mood.loyal_patron = Some(k);
        }
        let patron = self.kingdoms[k].key.clone();
        self.rebels_spawn(t, province as u16, k, squads, true, false);
        format!("q18: лоялисты в {key} — отрядов {squads}, за {patron}")
    }
}
