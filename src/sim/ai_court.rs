//! Двор ИИ (Q40, `x:70c0d0`): каждый военный ход держава нанимает, кого потянет, рассылает купцов по всем договорам,
//! ставит наместников и увольняет, когда разоряется; по разу за ход её рыцари учатся (`x:70abb0`).

use crate::data::politmap::ProvinceId;

use super::ai::Mission;
use super::court::{KnightId, RoyalRole, Task, hire_cost, wage_for};
use super::economy::province_output;
use super::goods::TradeMode;
use super::knights::{KnightTables, MAX_SKILL_LEVEL, MAX_SKILLS, Skill};
use super::rng::SimRng;
use super::tables::{Faith, Profession, ReligionState, SimTables};
use super::world::SimWorld;

/// Сколько рыцарей профессии ИИ держит, вместе с королевской семьёй, и какую долю дохода (%) не должно превысить её
/// жалованье после найма (`x:70b4a0`).
pub fn ai_court_limit(p: Profession) -> (usize, i64) {
    match p {
        Profession::Marshal => (5, 50),
        Profession::Merchant => (4, 20),
        _ => (1, 10),
    }
}

/// Меньше стольких молотов, еды или золота за такт — провинции нужен зодчий, управляющий или купец. Смотрят на это
/// лишь державы меньше чем из [`SMALL_REALMS`] провинций.
const POOR_YIELD: i64 = 3;
const SMALL_REALMS: usize = 3;

impl SimWorld {
    pub(super) fn ai_court_turn(&mut self, t: &SimTables, k: usize, now: u64, rng: &mut SimRng) {
        let Some(kt) = self.ai.kt.0.clone() else {
            return;
        };
        self.ai_train(t, &kt, k, rng);
        self.ai_hire_first(t, &kt, k, now, rng);
        self.ai_send_merchants(t, &kt, k, now, rng);
        self.ai_fill_needs(t, &kt, k, now, rng);
        self.ai_place_idle(t, k, now);
        self.ai_dismiss_broke(t, k, now);
    }

    fn ai_knights(&self, k: usize, p: Profession) -> usize {
        let kn = &self.kingdoms[k].court.knights;
        kn.values().filter(|kn| kn.profession == p).count()
    }

    /// По средствам ли ещё один рыцарь профессии (`x:70b4a0`): место, золото на наём и доля жалованья в доходе без
    /// инфляции.
    pub fn ai_can_hire(&self, t: &SimTables, k: usize, p: Profession) -> bool {
        let kd = &self.kingdoms[k];
        let (max, pct) = ai_court_limit(p);
        // купец в пути жалованья не получает и в счёт не идёт (`x:5f3500`)
        let away = |id| p == Profession::Merchant && kd.routes.iter().any(|r| r.merchant == id);
        let paid = (kd.court.knights.iter())
            .filter(|(id, kn)| kn.profession == p && !kn.royal && !away(**id))
            .count();
        let wage = wage_for(t, p, paid + 1);
        let income = kd.balance.income - kd.balance.inflation;
        !kd.court.is_full()
            && !(p == Profession::Cleric && kd.religion.faith() == Faith::Pagan)
            && self.ai_knights(k, p) < max
            && kd.treasury.gold >= hire_cost(t, p)
            // при убытке дробь отрицательна, и проверка проходит, как в exe
            && (income < 0 || wage * 100 <= income * pct)
    }

    /// Нанять, а не по средствам — позвать принца (лучшего в деле); короля без места — первым.
    fn ai_enlist(
        &mut self,
        t: &SimTables,
        kt: &KnightTables,
        k: usize,
        p: Profession,
        now: u64,
        rng: &mut SimRng,
    ) -> Option<KnightId> {
        if let Some(id) = self.ai_hire(t, kt, k, p, now, rng) {
            return Some(id);
        }
        let court = &self.kingdoms[k].court;
        if court.is_full()
            || self.ai_knights(k, p) >= ai_court_limit(p).0
            || p == Profession::Cleric && self.kingdoms[k].religion.faith() == Faith::Pagan
        {
            return None;
        }
        let i = (court.reserve.iter().enumerate())
            .max_by_key(|(i, kn)| {
                let king = kn.royal_role == Some(RoyalRole::King);
                (king, kn.stars, kn.xp, std::cmp::Reverse(*i))
            })?
            .0;
        let id = self.assign_royal(t, k, i, p).ok()?;
        self.ai.note(now, k, format!("принц при дворе: {p:?}"));
        Some(id)
    }

    fn ai_hire(
        &mut self,
        t: &SimTables,
        kt: &KnightTables,
        k: usize,
        p: Profession,
        now: u64,
        rng: &mut SimRng,
    ) -> Option<KnightId> {
        if !self.ai_can_hire(t, k, p) {
            return None;
        }
        // маршал появляется там, где легче набрать войско
        let home = (p == Profession::Marshal)
            .then(|| self.ai_muster_place(t, k))
            .flatten();
        let n = self.hire_candidates(kt, k, p, home).len();
        let id = if n > 0 {
            let pick = rng.below(n as u64) as usize;
            self.hire_knight(t, kt, k, p, pick, home)
        } else {
            self.hire(t, k, p, 0)
        }
        .ok()?;
        self.ai.stats.hires += 1;
        self.ai.note(now, k, format!("найм: {p:?}"));
        match p {
            Profession::Spy => self.ai_send_spy(k, id),
            Profession::Marshal => {
                if let Some(home) = home
                    && let Ok(a) = self.create_army(t, kt, k, id, home)
                {
                    self.ai.stats.armies += 1;
                    self.ai.set_mission(k, a, Mission::Recruit);
                }
            }
            _ => {}
        }
        Some(id)
    }

    /// Провинция, где новому маршалу собирать войско (`x:70a7f0`): лучшая по [`SimWorld::ai_muster_value`].
    fn ai_muster_place(&self, t: &SimTables, k: usize) -> Option<ProvinceId> {
        (self.kingdoms[k].provinces.iter().copied())
            .max_by_key(|&p| (self.ai_muster_value(t, k, p), std::cmp::Reverse(p)))
    }

    /// Начало хода двора: без маршала — маршал; потом шпион и маршал в случайном порядке; клирик христианам, пока
    /// его нет и нет иноверных провинций без наместника (те возьмут своего).
    fn ai_hire_first(
        &mut self,
        t: &SimTables,
        kt: &KnightTables,
        k: usize,
        now: u64,
        rng: &mut SimRng,
    ) {
        if self.ai_knights(k, Profession::Marshal) == 0 {
            self.ai_enlist(t, kt, k, Profession::Marshal, now, rng);
        }
        let mut two = [Profession::Spy, Profession::Marshal];
        if rng.below(2) == 1 {
            two.reverse();
        }
        for p in two {
            self.ai_hire(t, kt, k, p, now, rng);
        }
        let faith = self.kingdoms[k].religion.faith();
        let heathens = (self.kingdoms[k]
            .provinces
            .iter()
            .filter_map(|&p| self.province(p)))
        .any(|p| p.faith != faith && p.governor.is_none());
        if matches!(faith, Faith::Orthodox | Faith::Catholic)
            && !heathens
            && self.ai_knights(k, Profession::Cleric) == 0
        {
            self.ai_hire(t, kt, k, Profession::Cleric, now, rng);
        }
    }

    /// Партнёры по договору, где нет нашего купца, — от самых доходных (`x:70afc0`).
    fn ai_free_partners(&self, t: &SimTables, k: usize) -> Vec<usize> {
        let mut v: Vec<(i64, usize)> = (self.trade_agreements.iter())
            .filter_map(|&(a, b)| match (a == k, b == k) {
                (true, _) => Some(b),
                (_, true) => Some(a),
                _ => None,
            })
            .filter(|&o| self.alive(o) && !self.at_war(k, o))
            .filter(|&o| !self.kingdoms[k].routes.iter().any(|r| r.partner == o))
            .map(|o| (self.trade_potential(t, o), o))
            .collect();
        v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        v.into_iter().map(|x| x.1).collect()
    }

    /// Купцы: за лошадьми, если своих нет и не будет, затем — ко всем партнёрам подряд, пока их не четверо. Нанимают
    /// сразу по нескольку за ход: в живой партии за первые пять секунд — 57 на 53 державы.
    fn ai_send_merchants(
        &mut self,
        t: &SimTables,
        kt: &KnightTables,
        k: usize,
        now: u64,
        rng: &mut SimRng,
    ) {
        let mut partners = self.ai_free_partners(t, k);
        let mut import = None;
        if let Some(h) = t.good("horses")
            && !self.kingdoms[k].goods.has(h)
            && !self.kingdoms[k]
                .provinces
                .iter()
                .any(|&p| self.ai_makes_good(t, p, h))
        {
            let from = |&o: &usize| self.kingdoms[o].goods.has(h);
            if let Some(&o) = partners.iter().rfind(|o| from(o)) {
                import = Some((o, h));
            }
            partners.retain(|o| !from(o));
        }
        let first = import.map(|(o, h)| (o, TradeMode::Import(h)));
        for (o, mode) in first
            .into_iter()
            .chain(partners.into_iter().map(|o| (o, TradeMode::Gold)))
        {
            let Some(id) = self.ai_enlist(t, kt, k, Profession::Merchant, now, rng) else {
                return;
            };
            self.ai_route(t, k, o, id, mode, now);
        }
    }

    fn ai_route(
        &mut self,
        t: &SimTables,
        k: usize,
        o: usize,
        id: KnightId,
        mode: TradeMode,
        now: u64,
    ) {
        if self.open_trade_route(t, k, o, id, mode).is_ok() {
            self.ai.stats.routes += 1;
            let line = format!("торговый путь → {}", self.ai_kkey(o));
            self.ai.note(now, k, line);
        }
    }

    /// Свободные рыцари профессии: при дворе, без провинции и без пути.
    fn ai_idle(&self, k: usize, p: Profession) -> Vec<KnightId> {
        let kd = &self.kingdoms[k];
        (kd.court.knights.iter())
            .filter(|(_, kn)| kn.profession == p && kn.at_court())
            .map(|(&id, _)| id)
            .filter(|&id| self.governed_by(k, id).is_none())
            .filter(|&id| !kd.routes.iter().any(|r| r.merchant == id))
            .collect()
    }

    /// Кто нужен провинции без наместника (`x:70c0d0`): иноверной — клирик, а в малой державе — зодчий, управляющий,
    /// купец, где не хватает молотов, еды, золота. Никто не нужен — `None`.
    fn ai_town_need(&self, k: usize, p: ProvinceId) -> Option<(Profession, i64)> {
        let (kd, ps) = (&self.kingdoms[k], self.province(p)?);
        if ps.faith != kd.religion.faith() {
            return Some((Profession::Cleric, 1));
        }
        let y = &ps.output.yield_;
        [
            (Profession::Builder, y.workers),
            (Profession::Landlord, y.food),
            (Profession::Merchant, y.gold),
        ]
        .into_iter()
        .filter(|_| kd.provinces.len() < SMALL_REALMS)
        .find(|&(_, v)| v < POOR_YIELD)
        .map(|(p, v)| (p, POOR_YIELD - v))
    }

    /// Наместники туда, где без них никак (`x:70bac0`): сначала свободный рыцарь, потом наём или принц; клирика и
    /// зодчего снимают и с провинции, которой он не нужен.
    fn ai_fill_needs(
        &mut self,
        t: &SimTables,
        kt: &KnightTables,
        k: usize,
        now: u64,
        rng: &mut SimRng,
    ) {
        let mut needs: Vec<(Profession, i64, ProvinceId)> = (self.kingdoms[k].provinces.iter())
            .filter(|&&p| self.province(p).is_some_and(|x| x.governor.is_none()))
            .filter_map(|&p| self.ai_town_need(k, p).map(|(prof, v)| (prof, v, p)))
            .collect();
        needs.sort_by_key(|&(_, v, p)| (std::cmp::Reverse(v), p));
        for prof in [
            Profession::Builder,
            Profession::Cleric,
            Profession::Landlord,
            Profession::Merchant,
        ] {
            for &(_, _, p) in needs.iter().filter(|n| n.0 == prof) {
                let id = match self.ai_idle(k, prof).first() {
                    Some(&id) => Some(id),
                    None => self.ai_enlist(t, kt, k, prof, now, rng),
                };
                if let Some(id) = id {
                    self.ai_govern(t, k, p, id, now);
                } else if matches!(prof, Profession::Cleric | Profession::Builder) {
                    self.ai_free_governor(t, k, prof);
                }
            }
        }
    }

    /// Снять лучшего наместника профессии с провинции, которой он не нужен: ставят его уже следующим ходом.
    fn ai_free_governor(&mut self, t: &SimTables, k: usize, prof: Profession) {
        let kd = &self.kingdoms[k];
        let faith = kd.religion.faith();
        let spare = (kd.provinces.iter().filter_map(|&p| self.province(p)))
            .filter(|p| {
                p.faith == faith
                    && (prof != Profession::Builder
                        || p.output.yield_.workers >= POOR_YIELD
                        || kd.provinces.len() >= SMALL_REALMS)
            })
            .filter_map(|p| {
                let kn = kd.court.get(p.governor?)?;
                (kn.profession == prof).then_some((kn.stars, p.id))
            })
            .max();
        if let Some((_, p)) = spare {
            let _ = self.appoint_governor(t, p, None);
        }
    }

    fn ai_govern(&mut self, t: &SimTables, k: usize, p: ProvinceId, id: KnightId, now: u64) {
        if self.appoint_governor(t, p, Some(id)).is_ok() {
            self.ai.stats.governors += 1;
            let line = format!("наместник в {}", self.ai_pkey(p));
            self.ai.note(now, k, line);
        }
    }

    /// Прочих свободных — наместниками туда, где от них больше проку (`x:70bcc0`, `x:7023e0`); купца — к партнёру,
    /// если путь доходнее.
    fn ai_place_idle(&mut self, t: &SimTables, k: usize, now: u64) {
        for prof in [
            Profession::Cleric,
            Profession::Merchant,
            Profession::Builder,
            Profession::Landlord,
        ] {
            for id in self.ai_idle(k, prof) {
                let best = (self.kingdoms[k].provinces.iter().copied())
                    .filter(|&p| self.province(p).is_some_and(|x| x.governor.is_none()))
                    .filter(|&p| self.ai_town_need(k, p).is_none())
                    .map(|p| (self.ai_governor_value(t, k, p, id), std::cmp::Reverse(p)))
                    .filter(|x| x.0 > 0)
                    .max();
                let gain = best.map_or(0, |b| b.0);
                if prof == Profession::Merchant
                    && let Some(&o) = self.ai_free_partners(t, k).first()
                    && self.trade_potential(t, o) > gain
                {
                    self.ai_route(t, k, o, id, TradeMode::Gold, now);
                } else if let Some((_, std::cmp::Reverse(p))) = best {
                    self.ai_govern(t, k, p, id, now);
                }
            }
        }
    }

    /// Что наместник прибавит провинции за такт (`x:7023e0`: основа по звёздам и прибавки зон и построек).
    fn ai_governor_value(&self, t: &SimTables, k: usize, p: ProvinceId, id: KnightId) -> i64 {
        let (kd, Some(ps)) = (&self.kingdoms[k], self.province(p)) else {
            return 0;
        };
        let of = |g| {
            let y = province_output(t, &self.config, &ps.town, &ps.zones, kd.advantages, g).yield_;
            y.gold + y.food + y.workers + y.piety + y.books
        };
        of(kd.court.get(id)) - of(None)
    }

    /// Разорение: сальдо без инфляции не выше нуля и казны с ним не хватит на шесть тактов — увольняют по одному из
    /// профессии, где жалованье платят большему числу, наименее искусного (маршала — по трети уровня). Не трогают
    /// семью, пленных, шпионов в деле и купцов в пути.
    fn ai_dismiss_broke(&mut self, t: &SimTables, k: usize, now: u64) {
        for _ in 0..super::court::COURT_SLOTS {
            let kd = &self.kingdoms[k];
            let net = kd.balance.total + kd.balance.inflation;
            if net > 0 || kd.treasury.gold + 6 * net >= 0 {
                return;
            }
            let kt = self.ai.kt.0.clone();
            let idle_merchant = |id| !kd.routes.iter().any(|r| r.merchant == id);
            let worst = (kd.court.knights.iter())
                .filter(|(_, kn)| !kn.royal && kn.task == Task::Court)
                .filter(|(id, kn)| kn.profession != Profession::Merchant || idle_merchant(**id))
                .max_by_key(|(id, kn)| {
                    let skill = if kn.profession == Profession::Marshal {
                        kt.as_ref().map_or(0, |kt| kt.level_for_xp(kn.xp)) / 3
                    } else {
                        kn.stars as u32
                    };
                    let paid = kd.court.paid_count(kn.profession);
                    (paid, std::cmp::Reverse((skill, **id)))
                })
                .map(|(&id, kn)| (id, kn.profession));
            let Some((id, p)) = worst else { return };
            if self.exile(t, k, id).is_err() {
                return;
            }
            self.ai.note(now, k, format!("увольнение: {p:?}"));
        }
    }

    // -----------------------------------------------------------------------------------------
    // учёба (`x:70abb0`, `x:70aa40`)
    // -----------------------------------------------------------------------------------------

    /// Маршалы сразу тратят заслуженный уровень; из прочих один случайный учится за книги (вдвое охотнее — со
    /// второй и четвёртой звезды и клирик).
    fn ai_train(&mut self, t: &SimTables, kt: &KnightTables, k: usize, rng: &mut SimRng) {
        let ready: Vec<KnightId> = (self.kingdoms[k].court.knights.iter())
            .filter(|(_, kn)| kn.profession == Profession::Marshal)
            .map(|(&id, _)| id)
            .filter(|&id| self.skill_points(kt, k, id) > 0)
            .collect();
        for id in ready {
            self.ai_learn_skill(k, id, rng);
        }
        let (ids, w): (Vec<KnightId>, Vec<u64>) = (self.kingdoms[k].court.knights.iter())
            .filter(|(_, kn)| kn.profession != Profession::Marshal)
            .map(|(&id, kn)| {
                let w = if matches!(kn.stars, 2 | 4) { 20 } else { 10 };
                (
                    id,
                    if kn.profession == Profession::Cleric {
                        2 * w
                    } else {
                        w
                    },
                )
            })
            .unzip();
        if !ids.is_empty() {
            let _ = self.educate(t, kt, k, ids[rng.weighted(&w)]);
        }
    }

    /// Навык маршалу ИИ — любой из 23, не из предложенных трёх (`x:70aa40`): Предводитель и Ужас втрое охотнее,
    /// Учёность — впятеро первой, вдесятеро второй и обязательно третьей.
    fn ai_learn_skill(&mut self, k: usize, id: KnightId, rng: &mut SimRng) {
        let Some(kn) = self.kingdoms[k].court.get_mut(id) else {
            return;
        };
        let (n, learned) = (kn.skills.len(), kn.skill_level(Skill::Learning));
        let mut w: Vec<u64> = (Skill::ALL.iter())
            .map(|&s| {
                let l = kn.skill_level(s);
                let open = l < MAX_SKILL_LEVEL && (l > 0 || n < MAX_SKILLS);
                let m = match s {
                    Skill::Leadership | Skill::Dread => 3,
                    Skill::Learning if learned > 0 => 3,
                    Skill::Learning if n == 0 => 5,
                    Skill::Learning if n == 1 => 10,
                    _ => 1,
                };
                if open { m } else { 0 }
            })
            .collect();
        if learned == 0 && n == 2 {
            w = Skill::ALL
                .iter()
                .map(|&s| (s == Skill::Learning) as u64)
                .collect();
        }
        if w.iter().sum::<u64>() == 0 {
            return;
        }
        let s = Skill::ALL[rng.weighted(&w)];
        match kn.skills.iter_mut().find(|x| x.0 == s) {
            Some(x) => x.1 += 1,
            None => kn.skills.push((s, 1)),
        }
    }

    // -----------------------------------------------------------------------------------------
    // церковь (`x:70e4a0`)
    // -----------------------------------------------------------------------------------------

    /// Православные заводят своего патриарха, как только потянут; наместник-клирик в провинции своей веры снимает
    /// тоску по прежнему хозяину, в чужой — обращает её. Джихад и крещение язычников ИИ не перенесены.
    pub(super) fn ai_church(&mut self, t: &SimTables, k: usize) {
        if self.kingdoms[k].religion == ReligionState::OrthodoxDependent {
            let _ = self.declare_autocephaly(t, k);
        }
        let faith = self.kingdoms[k].religion.faith();
        for p in self.kingdoms[k].provinces.clone() {
            let Some(ps) = self.province(p) else { continue };
            let cleric = (ps.governor.and_then(|g| self.kingdoms[k].court.get(g)))
                .is_some_and(|kn| kn.profession == Profession::Cleric);
            if !cleric {
                continue;
            }
            if ps.faith == faith {
                let _ = self.adopt_population(t, p);
            } else {
                let _ = self.start_conversion(t, p);
            }
        }
    }
}
