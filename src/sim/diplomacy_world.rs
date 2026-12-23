//! Дипломатия на мире кампании (Q11): проверки лестницы договоров, оценка предложений ИИ, действия
//! аудиенции (предложить / потребовать / подарить / мир / война / разрыв / призыв союзника), вассалы,
//! штрафы Силы `KPD*`, рейтинг `Power*`, такт (сроки договоров, смерть и восшествие королей, ИИ).
//!
//! Формулы и числа — [`super::diplomacy`]; ИИ держав между собой — [`super::diplomacy_ai`].
//! Хуки ядра: `SimWorld::tick` → [`SimWorld::diplomacy_tick`], `declare_war` / `make_peace` / `conquer` →
//! `diplomacy_on_*`, `family_event` → отношения и короли.

use crate::data::politmap::ProvinceId;

use super::diplomacy::*;
use super::family::{Stance, Talent};
use super::power::{KP_MAX, KP_MIN, KpLoss};
use super::rng::{SimRng, Stream};
use super::tables::SimTables;
use super::treasury::treasury_cap;
use super::world::SimWorld;

/// Ответ на предложение.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reply {
    Accepted,
    Refused,
    /// Адресат — игрок: предложение ждёт его ответа (`Diplomacy::offers`).
    Queued,
}

/// Усталость от войны в оценке мира: +20 за минуту войны, не больше 400 (`WAR_WEARINESS`).
const WEARINESS_PER_MIN: i64 = 20;
const WEARINESS_MAX: i64 = 400;
/// Талант «Дипломатия» короля-просителя: +50 к оценке за звезду (`DIPLOMACY_TALENT`).
const TALENT_SCORE: i64 = 50;
/// Порог согласия на пакт — середина между миром и союзом (`AGREE_NAP`).
const NAP_BASE: i64 = (agree::PEACE_BASE + agree::ALLIANCE_BASE) / 2;
/// Проход войск: порог как у пакта.
const PASSAGE_BASE: i64 = NAP_BASE;
/// Вассалитет без боя стоит «1000 отношений» — нужен сильный страх (`VASSAL_PRICE`).
const VASSAL_PRICE: i64 = 1000;
/// Сила армий в рейтинге: 10 за маршала, в пределах `PowerArmyMin…Max` (`POWER_ARMY_STUB`, армии — Q14).
const ARMY_POWER_PER_MARSHAL: i64 = 10;

impl SimWorld {
    // -----------------------------------------------------------------------------------------
    // старт
    // -----------------------------------------------------------------------------------------

    /// Правители (черта и профиль от зерна мира), рейтинг Силы; стартовые отношения — нули
    /// (`kingdoms_*.ini [N,M] relation = 0` у всех пар 1.05; `state = 0` — пары внутри вассальных
    /// блоков, их несёт `suzerain`). Повторный вызов ничего не делает.
    pub fn init_diplomacy(&mut self, t: &SimTables) {
        if self.diplomacy.ready {
            return;
        }
        let n = self.kingdoms.len();
        self.diplomacy.rulers = (0..n).map(|k| self.roll_ruler(k, 0)).collect();
        let dt = DiplTables::from_sim(t);
        self.diplomacy.power = PowerBoard {
            ratings: (0..n).map(|k| self.power_rating(&dt, k)).collect(),
            next_ms: self.tick_time_ms() + dt.power_recalc_beg_ms,
            recalcs: 0,
        };
        self.diplomacy.ready = true;
        self.dipl_memory_tick(&dt);
    }

    fn roll_ruler(&self, k: usize, salt: u64) -> Ruler {
        let mut rng = SimRng::stream(
            self.seed,
            Stream::Diplomacy,
            (k as u64) << 40 ^ salt << 8 ^ 0x7275,
        );
        Ruler::roll(rng.next_u64(), rng.next_u64())
    }

    /// Смежность провинций (индекс = id − 1) — соседи для ИИ (`Politmap::adjacency`).
    pub fn set_adjacency(&mut self, adj: Vec<Vec<u16>>) {
        self.diplomacy.adjacency = adj;
    }

    // -----------------------------------------------------------------------------------------
    // чтение
    // -----------------------------------------------------------------------------------------

    pub fn relation(&self, a: usize, b: usize) -> i32 {
        self.diplomacy.relations.get(a, b)
    }

    pub fn rel_level(&self, a: usize, b: usize) -> RelLevel {
        RelLevel::of(self.relation(a, b))
    }

    pub fn alive(&self, k: usize) -> bool {
        k < self.kingdoms.len() && !self.kingdoms[k].provinces.is_empty()
    }

    pub fn has_trade(&self, a: usize, b: usize) -> bool {
        self.trade_agreements.contains(&(a.min(b), a.max(b)))
    }

    /// Пакт о ненападении (союз его включает).
    pub fn has_nap(&self, a: usize, b: usize) -> bool {
        self.diplomacy.relations.pact(a, b).is_some()
    }

    pub fn allied(&self, a: usize, b: usize) -> bool {
        self.diplomacy.relations.pact(a, b) == Some(Pact::Alliance)
    }

    pub fn is_vassal(&self, k: usize) -> bool {
        self.kingdoms[k].suzerain.is_some()
    }

    /// Вассал / сюзерен друг другу.
    pub fn vassal_pair(&self, a: usize, b: usize) -> bool {
        self.kingdoms[a].suzerain == Some(b) || self.kingdoms[b].suzerain == Some(a)
    }

    pub fn allies_of(&self, k: usize) -> Vec<usize> {
        (0..self.kingdoms.len())
            .filter(|&o| o != k && self.alive(o) && self.allied(k, o))
            .collect()
    }

    pub fn enemies_of(&self, k: usize) -> Vec<usize> {
        (0..self.kingdoms.len())
            .filter(|&o| o != k && self.at_war(k, o))
            .collect()
    }

    /// Отношение для таблицы претензий `claim.in2` (Q10): война, мир, пакт, союз.
    pub fn diplomatic_stance(&self, a: usize, b: usize) -> Stance {
        if self.at_war(a, b) {
            Stance::War
        } else {
            match self.diplomacy.relations.pact(a, b) {
                Some(Pact::Alliance) => Stance::Alliance,
                Some(Pact::NonAggression) => Stance::Nap,
                None => Stance::Peace,
            }
        }
    }

    /// Державы с общей границей (по смежности провинций); без смежности — все живые.
    pub fn neighbours(&self, k: usize) -> Vec<usize> {
        let adj = &self.diplomacy.adjacency;
        let mut v: Vec<usize> = Vec::new();
        if adj.is_empty() {
            v = (0..self.kingdoms.len())
                .filter(|&o| o != k && self.alive(o))
                .collect();
            return v;
        }
        for &pid in &self.kingdoms[k].provinces {
            let Some(list) = adj.get(pid as usize - 1) else {
                continue;
            };
            for &q in list {
                if let Some(o) = self.province(q as _).and_then(|p| p.owner)
                    && o != k
                    && !v.contains(&o)
                {
                    v.push(o);
                }
            }
        }
        v.sort_unstable();
        v
    }

    /// Рейтинг державы по `Power*` (вход выборов Q19 и соотношение сил ИИ, `POWER_RATING`):
    /// Σ `PowerCL<уровень замка>` по городам + население × `PopMul/PopDiv` + золото × `GoldMul/GoldDiv`
    /// + армия в пределах `PowerArmyMin…Max`.
    pub fn power_rating(&self, dt: &DiplTables, k: usize) -> i64 {
        if !self.alive(k) {
            return 0;
        }
        let kd = &self.kingdoms[k];
        let mut castles = 0;
        let mut pop = 0;
        for &pid in &kd.provinces {
            if let Some(p) = self.province(pid) {
                let cl = p.town.castle_level() as usize;
                if cl > 0 {
                    castles += dt.power_cl[cl.min(4) - 1];
                }
                pop += p.town.population();
            }
        }
        let gold = kd.treasury.gold.max(0) * dt.power_gold.0 / dt.power_gold.1;
        let marshals = kd
            .court
            .knights
            .values()
            .filter(|kn| kn.profession == super::tables::Profession::Marshal)
            .count() as i64;
        let army = (marshals * ARMY_POWER_PER_MARSHAL).clamp(dt.power_army.0, dt.power_army.1);
        castles + pop * dt.power_pop.0 / dt.power_pop.1 + gold + army
    }

    /// Рейтинг последнего пересчёта (Q19); до первого — живой.
    pub fn power_board(&self, t: &SimTables, k: usize) -> i64 {
        match self.diplomacy.power.ratings.get(k) {
            Some(&r) if self.diplomacy.power.recalcs > 0 => r,
            _ => self.power_rating(&DiplTables::from_sim(t), k),
        }
    }

    /// Пора показать выборы (Q19): пересчётов Силы набралось кратно `PowerShowElections`.
    pub fn elections_due(&self, t: &SimTables) -> bool {
        let n = self.diplomacy.power.recalcs;
        n > 0 && n.is_multiple_of(DiplTables::from_sim(t).power_show_elections)
    }

    /// Соотношение сил `a` к `b`, % (100 — равны).
    pub fn strength_ratio(&self, dt: &DiplTables, a: usize, b: usize) -> i64 {
        let (sa, sb) = (
            self.power_rating(dt, a).max(1),
            self.power_rating(dt, b).max(1),
        );
        sa * 100 / sb
    }

    /// Цена золотого подарка сорта `tier` для державы `k` (потолок казны по её доходу).
    pub fn gift_cost(&self, t: &SimTables, k: usize, tier: u8) -> i64 {
        let cap = treasury_cap(t, self.kingdoms[k].balance.income);
        gift_price(&DiplTables::from_sim(t), tier as usize, cap)
    }

    /// Первая подходящая пара для свадьбы домов `a` и `b` (король/дети `a` × король/дети `b`).
    pub fn marriage_pair(
        &self,
        a: usize,
        b: usize,
    ) -> Option<(super::family::MemberId, super::family::MemberId)> {
        let f = &self.kingdoms[a].court.family;
        for m in f.king.iter().chain(f.children.iter()) {
            if let Some(&(_, mb)) = self
                .marriage_candidates(a, m.id)
                .iter()
                .find(|(o, _)| *o == b)
            {
                return Some((m.id, mb));
            }
        }
        None
    }

    // -----------------------------------------------------------------------------------------
    // проверки
    // -----------------------------------------------------------------------------------------

    fn check_gift(&self, t: &SimTables, giver: usize, g: Gift) -> Result<(), DiplError> {
        match g {
            Gift::Gold(i) => {
                let need = self.gift_cost(t, giver, i);
                if self.kingdoms[giver].treasury.gold < need {
                    return Err(DiplError::NoGold { need });
                }
            }
            Gift::Province(id) => {
                let p = self.province(id).ok_or(DiplError::BadProvince)?;
                if p.owner != Some(giver) {
                    return Err(DiplError::BadProvince);
                }
                if self.kingdoms[giver].capital == Some(id) {
                    return Err(DiplError::Capital);
                }
                if self.kingdoms[giver].provinces.len() <= 1 {
                    return Err(DiplError::BadProvince);
                }
            }
        }
        Ok(())
    }

    /// Условия мира, которые исполняет `payer` в пользу `other`.
    fn check_deal(
        &self,
        t: &SimTables,
        payer: usize,
        other: usize,
        d: PeaceDeal,
    ) -> Result<(), DiplError> {
        let mut gold = 0;
        let mut lands = 0;
        for i in d.items() {
            match i {
                PeaceItem::Gold(g) => gold += self.gift_cost(t, payer, g),
                PeaceItem::Land(p) => {
                    self.check_gift(t, payer, Gift::Province(p))?;
                    lands += 1;
                }
                PeaceItem::Marriage => {
                    if self.marriage_pair(payer, other).is_none() {
                        return Err(DiplError::NoMarriage);
                    }
                }
                PeaceItem::Vassal => {}
                PeaceItem::BreakWith(x) | PeaceItem::Attack(x) => {
                    if x == payer || x == other || !self.alive(x) {
                        return Err(DiplError::BadThird);
                    }
                }
            }
        }
        if self.kingdoms[payer].treasury.gold < gold {
            return Err(DiplError::NoGold { need: gold });
        }
        if lands >= self.kingdoms[payer].provinces.len() {
            return Err(DiplError::BadProvince);
        }
        Ok(())
    }

    /// Прибавка, за которую ИИ согласится на `p` (`C:AskMore`, «за скромное подношение в 3600 золотых
    /// монет»): наименьший сорт золота, по карману просителю и покрывающий нехватку оценки.
    pub fn ask_more(&self, t: &SimTables, from: usize, to: usize, p: &Proposal) -> Option<u8> {
        if matches!(p, Proposal::Demand(Gift::Gold(_)) | Proposal::Peace(_)) {
            return None;
        }
        let v = self.dipl_verdict(t, from, to, p);
        let dt = DiplTables::from_sim(t);
        let pct = self.diplomacy.ruler(to).gift_pct();
        (0..5).find(|&i| {
            v.score + dt.gift_rel(i as usize) * pct / 100 >= v.threshold
                && self.check_gift(t, from, Gift::Gold(i)).is_ok()
        })
    }

    /// Согласиться на прибавку [`SimWorld::ask_more`]: заплатить, и предложение принято.
    pub fn propose_paid(
        &mut self,
        t: &SimTables,
        from: usize,
        to: usize,
        p: Proposal,
        tier: u8,
    ) -> Result<Reply, DiplError> {
        self.dipl_check(t, from, to, &p)?;
        self.check_gift(t, from, Gift::Gold(tier))?;
        self.give(t, from, to, Gift::Gold(tier));
        self.stat_proposal(from, to, Some(true), false);
        self.apply_proposal(t, from, to, p);
        Ok(Reply::Accepted)
    }

    fn apply_deal(&mut self, t: &SimTables, payer: usize, other: usize, d: PeaceDeal) {
        for i in d.items() {
            match i {
                PeaceItem::Gold(g) => self.give(t, payer, other, Gift::Gold(g)),
                PeaceItem::Land(p) => self.give(t, payer, other, Gift::Province(p)),
                PeaceItem::Marriage => {
                    if let Some((a, b)) = self.marriage_pair(payer, other) {
                        let _ = self.marry(t, payer, a, other, b);
                    }
                }
                PeaceItem::Vassal => self.make_vassal(t, payer, other),
                PeaceItem::BreakWith(x) => self.break_all(t, payer, x),
                PeaceItem::Attack(x) => {
                    let _ = self.dipl_declare_war(t, payer, x);
                }
            }
        }
    }

    /// Можно ли предложить (лестница, война, вассалы, столица, деньги).
    pub fn dipl_check(
        &self,
        t: &SimTables,
        from: usize,
        to: usize,
        p: &Proposal,
    ) -> Result<(), DiplError> {
        if from == to {
            return Err(DiplError::SameKingdom);
        }
        if !self.alive(from) || !self.alive(to) {
            return Err(DiplError::Gone);
        }
        // вассал торгует, дарит, женит и мирится сам (кадр 137: Москва под Ордой на аудиенции у Ливонии);
        // союзы и войны — дело сюзерена
        let bound = match *p {
            Proposal::Alliance
            | Proposal::CallToArms(_)
            | Proposal::Peace(PeaceTerms::BecomeVassal | PeaceTerms::DemandVassal) => {
                self.is_vassal(from) || self.is_vassal(to)
            }
            Proposal::Peace(PeaceTerms::Offer(d) | PeaceTerms::Claim(d))
                if d.items().any(|i| i == PeaceItem::Vassal) =>
            {
                self.is_vassal(from) || self.is_vassal(to)
            }
            Proposal::AttackOn(x) => self.is_vassal(to) || self.is_vassal(x),
            _ => false,
        };
        if bound {
            return Err(DiplError::Vassal);
        }
        let war = self.at_war(from, to);
        if war && !matches!(p, Proposal::Peace(_)) {
            return Err(DiplError::AtWar);
        }
        if self
            .diplomacy
            .offers
            .iter()
            .any(|o| o.from == from && self.player == Some(to) && o.proposal == *p)
        {
            return Err(DiplError::Pending);
        }
        match *p {
            Proposal::Trade => {
                if self.has_trade(from, to) {
                    return Err(DiplError::AlreadyHave);
                }
            }
            Proposal::NonAggression => {
                if !self.has_trade(from, to) {
                    return Err(DiplError::NeedTrade);
                }
                if self.has_nap(from, to) {
                    return Err(DiplError::AlreadyHave);
                }
            }
            Proposal::Alliance => {
                if !self.has_trade(from, to) || !self.has_nap(from, to) {
                    return Err(DiplError::NeedNap);
                }
                if self.allied(from, to) {
                    return Err(DiplError::AlreadyHave);
                }
            }
            Proposal::Passage => {
                if self.diplomacy.has_passage(to, from, self.tick_time_ms()) {
                    return Err(DiplError::AlreadyHave);
                }
            }
            Proposal::Gift(g) => self.check_gift(t, from, g)?,
            Proposal::Demand(g) => match g {
                Gift::Gold(i) => {
                    let need = self.gift_cost(t, to, i);
                    if self.kingdoms[to].treasury.gold < need {
                        return Err(DiplError::NoGold { need });
                    }
                }
                Gift::Province(_) => self.check_gift(t, to, g)?,
            },
            Proposal::BreakWith(x) | Proposal::AttackOn(x) => {
                if x == from || x == to || !self.alive(x) {
                    return Err(DiplError::BadThird);
                }
                if matches!(p, Proposal::AttackOn(_)) && self.at_war(to, x) {
                    return Err(DiplError::AlreadyHave);
                }
                if matches!(p, Proposal::BreakWith(_))
                    && !self.has_trade(to, x)
                    && !self.has_nap(to, x)
                {
                    return Err(DiplError::BadThird);
                }
            }
            Proposal::Marriage => {
                if self.marriage_pair(from, to).is_none() {
                    return Err(DiplError::NoMarriage);
                }
            }
            Proposal::Wedding(a, b) => {
                if self.check_marriage(from, a, to, b).is_err() {
                    return Err(DiplError::NoMarriage);
                }
            }
            Proposal::Peace(terms) => {
                if !war {
                    return Err(DiplError::NotAtWar);
                }
                match terms {
                    PeaceTerms::Give(g) => self.check_gift(t, from, g)?,
                    PeaceTerms::Demand(Gift::Gold(i)) => {
                        let need = self.gift_cost(t, to, i);
                        if self.kingdoms[to].treasury.gold < need {
                            return Err(DiplError::NoGold { need });
                        }
                    }
                    PeaceTerms::Demand(g) => self.check_gift(t, to, g)?,
                    PeaceTerms::Marriage => {
                        if self.marriage_pair(from, to).is_none() {
                            return Err(DiplError::NoMarriage);
                        }
                    }
                    PeaceTerms::White | PeaceTerms::BecomeVassal | PeaceTerms::DemandVassal => {}
                    PeaceTerms::Offer(d) => self.check_deal(t, from, to, d)?,
                    PeaceTerms::Claim(d) => self.check_deal(t, to, from, d)?,
                }
            }
            Proposal::CallToArms(enemy) => {
                if !self.at_war(from, enemy) || enemy == to {
                    return Err(DiplError::BadThird);
                }
                if self.at_war(to, enemy) {
                    return Err(DiplError::AlreadyHave);
                }
                if !self.allied(from, to) && !self.kin(from, to) {
                    return Err(DiplError::NeedAlliance);
                }
            }
        }
        Ok(())
    }

    // -----------------------------------------------------------------------------------------
    // оценка ИИ
    // -----------------------------------------------------------------------------------------

    /// Как держава `to` оценит предложение `from` (`AGREE_MODEL`, по `personalities.in2`):
    ///
    /// ```text
    /// оценка = отношение(to, from) + страх − надменность + 50 × талант «Дипломатия» короля from
    ///          (+ усталость от войны для мира, + ценность того, что получает to)
    /// страх       = AgrFearMaxEffect × min(сила_from/сила_to − 100 %, FearMaxRatio − 100) / (FearMaxRatio − 100)
    /// надменность = AgrArrogMaxEffect × (то же для сила_to/сила_from) × Arrogance / 50
    /// порог: торговля/мир AgrPeaceBase 0, пакт 250, союз AgrAllianceBase 500, …
    /// ```
    pub fn dipl_verdict(&self, t: &SimTables, from: usize, to: usize, p: &Proposal) -> Verdict {
        let dt = DiplTables::from_sim(t);
        let ruler = self.diplomacy.ruler(to);
        let sc = ruler.scales();
        let ratio = self.strength_ratio(&dt, from, to);
        let span = |max: i64| (max - 100).max(1);
        let fear = if ratio > 100 {
            agree::FEAR_MAX_EFFECT * (ratio - 100).min(span(agree::FEAR_MAX_RATIO))
                / span(agree::FEAR_MAX_RATIO)
        } else {
            0
        };
        let back = if ratio > 0 { 10_000 / ratio } else { 10_000 };
        let arrog = if back > 100 {
            agree::ARROG_MAX_EFFECT * (back - 100).min(span(agree::ARROG_MAX_RATIO))
                / span(agree::ARROG_MAX_RATIO)
                * sc.arrogance
                / 50
        } else {
            0
        };
        let talent = TALENT_SCORE * self.king_talent(from, Talent::Diplomacy) as i64;
        let rel = self.relation(to, from) as i64;
        let base = rel + fear - arrog + talent;
        let gift_value = |g: Gift, payer: usize| match g {
            Gift::Gold(i) => dt.gift_rel(i as usize) * self.diplomacy.ruler(payer).gift_pct() / 100,
            Gift::Province(_) => dt.rel_realm_tribute,
        };
        let greed_pct = sc.greed * 2; // 50 → 100 %
        let (score, threshold) = match *p {
            Proposal::Trade => (base, agree::PEACE_BASE - (sc.greed - 50) * 2),
            Proposal::NonAggression => (base, NAP_BASE - (sc.pacifism - 50) * 2),
            Proposal::Alliance => (base, agree::ALLIANCE_BASE - (sc.diplomacy - 50) * 2),
            Proposal::Passage => (base, PASSAGE_BASE),
            Proposal::Gift(_) => (1, 0),
            Proposal::Demand(g) => (
                base + fear,
                gift_value(g, to) * greed_pct / 100 + agree::PEACE_BASE,
            ),
            Proposal::BreakWith(x) => {
                let tie = if self.allied(to, x) {
                    agree::ALLIANCE_BASE
                } else if self.has_nap(to, x) {
                    NAP_BASE
                } else {
                    0
                };
                (
                    base - self.relation(to, x) as i64,
                    tie + (sc.honor - 50) * 4,
                )
            }
            Proposal::AttackOn(x) => (
                base - self.relation(to, x) as i64,
                agree::ALLIANCE_BASE + (sc.pacifism - 50) * 4,
            ),
            Proposal::Marriage | Proposal::Wedding(..) => (
                base + if self.marriage_accepted(from, to) {
                    0
                } else {
                    -1000
                },
                agree::PEACE_BASE,
            ),
            Proposal::Peace(terms) => {
                let since = self
                    .diplomacy
                    .war_since
                    .get(&pair(from, to))
                    .copied()
                    .unwrap_or(self.tick_time_ms());
                let minutes = (self.tick_time_ms().saturating_sub(since) / 60_000) as i64;
                let weary =
                    (minutes * WEARINESS_PER_MIN).min(WEARINESS_MAX) + (sc.pacifism - 50) * 4;
                // на войне отношение не выше RelWarCap: мир оценивается от нуля
                let s = rel.max(0) + fear - arrog + talent + weary;
                let extra = match terms {
                    PeaceTerms::White => 0,
                    PeaceTerms::Give(g) => gift_value(g, to).min(agree::GRAT_MAX * 2),
                    PeaceTerms::Demand(g) => -gift_value(g, to) * greed_pct / 100,
                    PeaceTerms::Marriage => dt.rel_marriage,
                    PeaceTerms::BecomeVassal => VASSAL_PRICE,
                    PeaceTerms::DemandVassal => -VASSAL_PRICE - (sc.arrogance - 50) * 4,
                    PeaceTerms::Offer(d) | PeaceTerms::Claim(d) => {
                        let claim = matches!(terms, PeaceTerms::Claim(_));
                        let payer = if claim { to } else { from };
                        let sign = if claim { -greed_pct } else { 100 };
                        d.items()
                            .map(|i| match i {
                                PeaceItem::Gold(g) => gift_value(Gift::Gold(g), payer) * sign / 100,
                                PeaceItem::Land(_) => dt.rel_realm_tribute * sign / 100,
                                PeaceItem::Marriage => dt.rel_marriage,
                                PeaceItem::Vassal => VASSAL_PRICE * sign.signum(),
                                PeaceItem::BreakWith(x) => {
                                    -(self.relation(payer, x) as i64).max(0) - NAP_BASE
                                }
                                PeaceItem::Attack(x) => {
                                    -(self.relation(payer, x) as i64) - agree::ALLIANCE_BASE
                                }
                            })
                            .sum()
                    }
                };
                (s + extra, agree::PEACE_BASE)
            }
            Proposal::CallToArms(enemy) => {
                // честь велит помочь; помеха — дружба с врагом союзника и свой пакт с ним
                let friend = self.relation(to, enemy) as i64 >= dt.friendship_by_war;
                let pact = self.has_nap(to, enemy);
                let s = (sc.honor - 50) * 4 + rel / 2
                    - if friend { dt.friendship_by_war } else { 0 }
                    - if pact { NAP_BASE } else { 0 };
                (s, agree::PEACE_BASE - 100)
            }
        };
        Verdict { score, threshold }
    }

    // -----------------------------------------------------------------------------------------
    // предложения
    // -----------------------------------------------------------------------------------------

    /// Предложить: проверка; подарок принимается всегда; игроку — в очередь ответа; ИИ решает по
    /// [`SimWorld::dipl_verdict`]. Отказ: `RelDiplDecline` (0 в 1.05).
    pub fn propose(
        &mut self,
        t: &SimTables,
        from: usize,
        to: usize,
        p: Proposal,
    ) -> Result<Reply, DiplError> {
        self.dipl_check(t, from, to, &p)?;
        if matches!(p, Proposal::Gift(_)) {
            self.apply_proposal(t, from, to, p);
            return Ok(Reply::Accepted);
        }
        // Q22: счёт предложений (exe `CGameStatistic` 5/6: `DiplProps`, `DiplPropsRcvd`)
        let queued = self.player == Some(to);
        let yes = !queued && self.dipl_verdict(t, from, to, &p).yes();
        self.stat_proposal(from, to, (!queued).then_some(yes), false);
        if self.player == Some(to) {
            if self.diplomacy.offers.len() >= OFFERS_CAP {
                self.diplomacy.offers.remove(0);
            }
            let until_ms = self.tick_time_ms() + OFFER_TTL_MS;
            self.diplomacy.offers.push(IncomingOffer {
                from,
                proposal: p,
                until_ms,
            });
            return Ok(Reply::Queued);
        }
        if yes {
            self.apply_proposal(t, from, to, p);
            Ok(Reply::Accepted)
        } else {
            self.refused(t, from, to, p);
            Ok(Reply::Refused)
        }
    }

    /// Ответ игрока на предложение ИИ `idx` из `Diplomacy::offers`.
    pub fn answer_offer(
        &mut self,
        t: &SimTables,
        idx: usize,
        yes: bool,
    ) -> Result<Reply, DiplError> {
        let p = self.player.ok_or(DiplError::Gone)?;
        if idx >= self.diplomacy.offers.len() {
            return Err(DiplError::Gone);
        }
        let o = self.diplomacy.offers.remove(idx);
        self.stat_proposal(o.from, p, Some(yes), true);
        if yes {
            // за время ожидания мир мог измениться
            self.dipl_check_skip_pending(t, o.from, p, &o.proposal)?;
            self.apply_proposal(t, o.from, p, o.proposal);
            Ok(Reply::Accepted)
        } else {
            self.refused(t, o.from, p, o.proposal);
            Ok(Reply::Refused)
        }
    }

    fn dipl_check_skip_pending(
        &self,
        t: &SimTables,
        from: usize,
        to: usize,
        p: &Proposal,
    ) -> Result<(), DiplError> {
        match self.dipl_check(t, from, to, p) {
            Err(DiplError::Pending) | Ok(()) => Ok(()),
            Err(e) => Err(e),
        }
    }

    /// Отказ: на призыв союзника — бесчестье (`KPDDishonorAlliance` / `KPDDishonorMarriage`,
    /// `RelDishonorAlliance` / `RelDishonorMarriage` к просившему).
    fn refused(&mut self, t: &SimTables, from: usize, to: usize, p: Proposal) {
        let dt = DiplTables::from_sim(t);
        if let Proposal::CallToArms(_) = p {
            let now = self.tick_time_ms();
            if self.allied(from, to) {
                self.lose_power(t, to, KpLoss::DishonorAlliance);
                self.diplomacy
                    .relations
                    .add(from, to, -dt.rel_dishonor_alliance);
            } else {
                self.lose_power(t, to, KpLoss::DishonorMarriage);
                self.diplomacy
                    .relations
                    .add(from, to, -dt.rel_dishonor_marriage);
            }
            self.diplomacy.rumor(now, RumorKind::Dishonor, to, from);
        }
        let decline = t.econst_raw.get("RelDiplDecline").copied().unwrap_or(0);
        if decline != 0 {
            self.diplomacy.relations.add(from, to, -decline);
        }
    }

    fn give(&mut self, t: &SimTables, giver: usize, taker: usize, g: Gift) {
        match g {
            Gift::Gold(i) => {
                let cost = self.gift_cost(t, giver, i);
                let paid = cost.min(self.kingdoms[giver].treasury.gold.max(0));
                self.kingdoms[giver].treasury.gold -= paid;
                self.kingdoms[taker].treasury.gold += paid;
            }
            Gift::Province(id) => {
                let _ = self.conquer(t, id, taker);
                // Q35: переданное миром — уже законно их (`+0x2c`)
                if let Some(h) = self.diplomacy.memory.home.get_mut(id as usize - 1) {
                    *h = Some(taker);
                }
            }
        }
    }

    /// Применить принятое предложение.
    pub(crate) fn apply_proposal(&mut self, t: &SimTables, from: usize, to: usize, p: Proposal) {
        let dt = DiplTables::from_sim(t);
        let now = self.tick_time_ms();
        let rel = |w: &mut SimWorld, d: i64| {
            w.diplomacy.relations.add(from, to, d);
        };
        match p {
            Proposal::Trade => {
                let _ = self.sign_trade_agreement(t, from, to);
                self.pair_event(from, to, dt.rel_trade_sign, true);
                self.diplomacy.rumor(now, RumorKind::Trade, from, to);
            }
            Proposal::NonAggression => {
                self.diplomacy
                    .relations
                    .set_pact(from, to, Some(Pact::NonAggression));
                self.diplomacy
                    .nap_until
                    .insert(pair(from, to), now + dt.nap_ms);
                self.mark_state(from, to);
                self.pair_event(from, to, dt.rel_na_sign, true);
                self.diplomacy
                    .rumor(now, RumorKind::NonAggression, from, to);
            }
            Proposal::Alliance => {
                self.diplomacy
                    .relations
                    .set_pact(from, to, Some(Pact::Alliance));
                // союз включает ненападение: срока у него нет
                self.diplomacy.nap_until.remove(&pair(from, to));
                self.mark_state(from, to);
                self.pair_event(from, to, dt.rel_alliance_sign, true);
                self.diplomacy.rumor(now, RumorKind::Alliance, from, to);
            }
            Proposal::Passage => {
                self.diplomacy
                    .passage
                    .insert((to as u16, from as u16), now + dt.passage_ms);
            }
            Proposal::Gift(g) => {
                self.give(t, from, to, g);
                let v = match g {
                    Gift::Gold(i) => {
                        dt.gift_rel(i as usize) * self.diplomacy.ruler(to).gift_pct() / 100
                    }
                    Gift::Province(_) => dt.rel_realm_tribute,
                };
                rel(self, v);
                let kind = if matches!(g, Gift::Province(_)) {
                    RumorKind::Province
                } else {
                    RumorKind::Gift
                };
                self.diplomacy.rumor(now, kind, from, to);
            }
            Proposal::Demand(g) => {
                self.give(t, to, from, g);
                let agree = t.econst_raw.get("RelDiplAgree").copied().unwrap_or(0);
                rel(self, agree);
                if matches!(g, Gift::Province(_)) {
                    self.diplomacy.rumor(now, RumorKind::Province, to, from);
                }
            }
            Proposal::BreakWith(x) => {
                self.break_all(t, to, x);
            }
            Proposal::AttackOn(x) => {
                let _ = self.dipl_declare_war(t, to, x);
                rel(self, dt.rel_join_war);
            }
            Proposal::Marriage => {
                if let Some((ma, mb)) = self.marriage_pair(from, to) {
                    let _ = self.marry(t, from, ma, to, mb);
                }
            }
            Proposal::Wedding(ma, mb) => {
                let _ = self.marry(t, from, ma, to, mb);
            }
            Proposal::Peace(terms) => {
                match terms {
                    PeaceTerms::White => {}
                    PeaceTerms::Give(g) => self.give(t, from, to, g),
                    PeaceTerms::Demand(g) => self.give(t, to, from, g),
                    PeaceTerms::Marriage => {}
                    PeaceTerms::BecomeVassal => {}
                    PeaceTerms::DemandVassal => {}
                    PeaceTerms::Offer(_) | PeaceTerms::Claim(_) => {}
                }
                self.make_peace(t, from, to);
                match terms {
                    PeaceTerms::Marriage => {
                        if let Some((ma, mb)) = self.marriage_pair(from, to) {
                            let _ = self.marry(t, from, ma, to, mb);
                        }
                    }
                    PeaceTerms::BecomeVassal => self.make_vassal(t, from, to),
                    PeaceTerms::DemandVassal => self.make_vassal(t, to, from),
                    PeaceTerms::Offer(d) => self.apply_deal(t, from, to, d),
                    PeaceTerms::Claim(d) => self.apply_deal(t, to, from, d),
                    _ => {}
                }
                self.diplomacy.rumor(now, RumorKind::Peace, from, to);
            }
            Proposal::CallToArms(enemy) => {
                // союзник честно вступает в войну
                let honor = if self.allied(from, to) {
                    dt.rel_honor_alliance
                } else {
                    dt.rel_honor_marriage
                };
                let _ = self.dipl_declare_war(t, to, enemy);
                rel(self, honor + dt.rel_join_war);
                self.diplomacy.rumor(now, RumorKind::JoinWar, to, from);
            }
        }
        self.refresh(t);
    }

    // -----------------------------------------------------------------------------------------
    // односторонние действия
    // -----------------------------------------------------------------------------------------

    /// Разорвать торговый договор: Сила −`KPDBreakTrade`, отношение −|`TPKS<талант>`|.
    pub fn break_trade(&mut self, t: &SimTables, a: usize, b: usize) -> Result<(), DiplError> {
        if !self.has_trade(a, b) {
            return Err(DiplError::NeedTrade);
        }
        let dt = DiplTables::from_sim(t);
        let stars = self.king_talent(a, Talent::Diplomacy);
        self.trade_agreements.remove(&(a.min(b), a.max(b)));
        self.kingdoms[a].routes.retain(|r| r.partner != b);
        self.kingdoms[b].routes.retain(|r| r.partner != a);
        self.lose_power(t, a, KpLoss::BreakTrade);
        self.diplomacy
            .relations
            .add(a, b, dt.trade_break_rel(stars).min(0));
        self.diplomacy
            .rumor(self.tick_time_ms(), RumorKind::BreakTrade, a, b);
        self.refresh(t);
        Ok(())
    }

    /// Разорвать пакт (и союз, если есть — он держится на пакте).
    pub fn break_nap(&mut self, t: &SimTables, a: usize, b: usize) -> Result<(), DiplError> {
        match self.diplomacy.relations.pact(a, b) {
            None => Err(DiplError::NeedTrade),
            Some(Pact::Alliance) => {
                self.break_alliance(t, a, b)?;
                self.break_nap(t, a, b)
            }
            Some(Pact::NonAggression) => {
                let dt = DiplTables::from_sim(t);
                let now = self.tick_time_ms();
                self.diplomacy.clear_pacts(a, b);
                self.mark_state(a, b);
                self.lose_power(t, a, KpLoss::BreakNap);
                self.pair_shame(a, b, dt.rel_na_break);
                self.diplomacy.rumor(now, RumorKind::BreakNap, a, b);
                Ok(())
            }
        }
    }

    /// Разорвать союз: остаётся пакт с новым сроком; Сила −`KPDBreakAlliance`, для всех −`RelAllianceBreak`.
    pub fn break_alliance(&mut self, t: &SimTables, a: usize, b: usize) -> Result<(), DiplError> {
        if !self.allied(a, b) {
            return Err(DiplError::NeedAlliance);
        }
        let dt = DiplTables::from_sim(t);
        let now = self.tick_time_ms();
        self.diplomacy
            .relations
            .set_pact(a, b, Some(Pact::NonAggression));
        self.diplomacy.nap_until.insert(pair(a, b), now + dt.nap_ms);
        self.mark_state(a, b);
        self.lose_power(t, a, KpLoss::BreakAlliance);
        self.pair_shame(a, b, dt.rel_alliance_break);
        self.diplomacy.rumor(now, RumorKind::BreakAlliance, a, b);
        Ok(())
    }

    /// «Разорвать отношения» (`x:5a9fd0`): союз, пакт и торговля уходят разом, Сила платит за каждый договор,
    /// а позор один — за старший; отношение не выше `RelBreakRelationsCap`.
    pub fn break_all(&mut self, t: &SimTables, a: usize, b: usize) {
        let dt = DiplTables::from_sim(t);
        let shame = match self.diplomacy.relations.pact(a, b) {
            Some(Pact::Alliance) => dt.rel_alliance_break,
            Some(Pact::NonAggression) => dt.rel_na_break,
            None => 0,
        };
        self.break_relations(t, a, b, shame);
        self.diplomacy
            .rumor(self.tick_time_ms(), RumorKind::BrokeAll, a, b);
    }

    /// Разрыв с позором `shame` перед соседями; без пакта — обида за торговлю.
    pub(crate) fn break_relations(&mut self, t: &SimTables, a: usize, b: usize, shame: i64) {
        let dt = DiplTables::from_sim(t);
        let trade = self.has_trade(a, b);
        let pact = self.diplomacy.relations.pact(a, b);
        if pact.is_none() && !trade {
            return;
        }
        self.pay_for_treaties(t, a, b);
        if shame > 0 {
            self.pair_shame(a, b, shame);
        } else {
            let stars = self.king_talent(a, Talent::Diplomacy);
            self.diplomacy
                .relations
                .add(a, b, dt.trade_break_rel(stars).min(0));
        }
        self.trade_agreements.remove(&(a.min(b), a.max(b)));
        self.kingdoms[a].routes.retain(|r| r.partner != b);
        self.kingdoms[b].routes.retain(|r| r.partner != a);
        self.diplomacy.clear_pacts(a, b);
        self.mark_state(a, b);
        self.diplomacy
            .relations
            .cap(a, b, dt.rel_break_relations_cap);
        self.refresh(t);
    }

    /// Сила за попранные договоры (`x:5a9fd0`): торговля, пакт (он есть и под союзом), союз.
    fn pay_for_treaties(&mut self, t: &SimTables, a: usize, b: usize) {
        for (yes, loss) in [
            (self.has_trade(a, b), KpLoss::BreakTrade),
            (self.has_nap(a, b), KpLoss::BreakNap),
            (self.allied(a, b), KpLoss::BreakAlliance),
        ] {
            if yes {
                self.lose_power(t, a, loss);
            }
        }
    }

    /// Объявить войну (кнопка аудиенции, голосования, шпионы): вассалы войн не ведут. Союзники жертвы сами не
    /// вступают: их зовёт жертва — игрок с аудиенции, ИИ на своём ходу (`x:5aba10`, Q35).
    pub fn dipl_declare_war(&mut self, t: &SimTables, a: usize, b: usize) -> Result<(), DiplError> {
        if a == b {
            return Err(DiplError::SameKingdom);
        }
        if !self.alive(a) || !self.alive(b) {
            return Err(DiplError::Gone);
        }
        if self.is_vassal(a) || self.is_vassal(b) {
            return Err(DiplError::Vassal);
        }
        if self.at_war(a, b) {
            return Err(DiplError::AlreadyHave);
        }
        self.start_war(t, a, b);
        Ok(())
    }

    /// Война с расчётом чести (`x:5a9fd0`): Сила — за договоры, родню (`KPDAttackRelative`), друга (отношение ≥
    /// `FriendshipByWar` → `KPDAttackFriend`) и долгий мир (`KPDAttackSoon`); отношения — [`Self::rel_war_event`].
    /// Вассал, напавший на сюзерена, объявляет независимость; сюзерен, напавший на вассала, его теряет.
    /// Напасть без объявления войны нельзя — армии Q14 спрашивают `at_war`.
    pub(crate) fn start_war(&mut self, t: &SimTables, a: usize, b: usize) {
        if a == b || self.at_war(a, b) {
            return;
        }
        if self.kingdoms[a].suzerain == Some(b) {
            let _ = self.claim_independence(t, a);
            return;
        }
        if self.kingdoms[b].suzerain == Some(a) {
            self.kingdoms[b].suzerain = None;
        }
        let dt = DiplTables::from_sim(t);
        let now = self.tick_time_ms();
        if self.diplomacy.truce_left_ms(a, b, now).is_some() {
            self.lose_power(t, a, KpLoss::AttackSoon);
        }
        if self.kin(a, b) {
            self.lose_power(t, a, KpLoss::AttackRelative);
        }
        if self.relation(a, b) as i64 >= dt.friendship_by_war {
            self.lose_power(t, a, KpLoss::AttackFriend);
        }
        self.pay_for_treaties(t, a, b);
        self.rel_war_event(&dt, a, b);
        self.declare_war(t, a, b);
        self.diplomacy.rumor(now, RumorKind::War, a, b);
    }

    /// Сделать `v` вассалом `boss`: войны и договоры `v` кончаются.
    pub fn make_vassal(&mut self, t: &SimTables, v: usize, boss: usize) {
        if v == boss {
            return;
        }
        for o in 0..self.kingdoms.len() {
            if o != v && self.at_war(v, o) {
                self.make_peace(t, v, o);
            }
            if o != v {
                self.diplomacy.clear_pacts(v, o);
            }
        }
        self.kingdoms[v].suzerain = Some(boss);
        self.diplomacy
            .rumor(self.tick_time_ms(), RumorKind::Vassal, v, boss);
        self.refresh(t);
    }

    /// Вассал объявляет независимость — это война с сюзереном. Сила: вассал −`KPDVassClaimIndependence`,
    /// сюзерен −`KPDBossClaimIndependence` (`INDEPENDENCE_KP`: кто теряет, по именам ключей).
    pub fn claim_independence(&mut self, t: &SimTables, v: usize) -> Result<usize, DiplError> {
        let boss = self.kingdoms[v].suzerain.ok_or(DiplError::BadThird)?;
        self.kingdoms[v].suzerain = None;
        self.lose_power(t, v, KpLoss::VassalClaimIndependence);
        self.lose_power(t, boss, KpLoss::BossClaimIndependence);
        self.declare_war(t, v, boss);
        self.diplomacy
            .rumor(self.tick_time_ms(), RumorKind::Independence, v, boss);
        Ok(boss)
    }

    /// Сюзерен отпускает вассала миром: Сила сюзерена −`KPDGrantIndependence`.
    pub fn grant_independence(
        &mut self,
        t: &SimTables,
        boss: usize,
        v: usize,
    ) -> Result<(), DiplError> {
        if self.kingdoms[v].suzerain != Some(boss) {
            return Err(DiplError::BadThird);
        }
        self.kingdoms[v].suzerain = None;
        self.lose_power(t, boss, KpLoss::GrantIndependence);
        self.diplomacy
            .rumor(self.tick_time_ms(), RumorKind::Independence, v, boss);
        self.refresh(t);
        Ok(())
    }

    /// Голос на выборах (Q19): `RelVoteFor` / −`RelVoteAgainst` к кандидату.
    pub fn vote_relation(&mut self, t: &SimTables, voter: usize, candidate: usize, for_: bool) {
        let dt = DiplTables::from_sim(t);
        let d = if for_ {
            dt.rel_vote_for
        } else {
            -dt.rel_vote_against
        };
        self.diplomacy.relations.add(voter, candidate, d);
    }

    /// Сила державы ±n напрямую (для API Q19/Q12; потери — `lose_power`).
    pub fn add_kp(&mut self, k: usize, delta: i64) {
        let kd = &mut self.kingdoms[k];
        kd.power = (kd.power + delta).clamp(KP_MIN, KP_MAX);
    }

    // -----------------------------------------------------------------------------------------
    // хуки ядра
    // -----------------------------------------------------------------------------------------

    /// `declare_war`: договоры пары рвутся, отношение не выше `RelWarCap`, отметка начала войны.
    pub(crate) fn diplomacy_on_war(&mut self, t: &SimTables, a: usize, b: usize) {
        let cap = DiplTables::from_sim(t).rel_war_cap;
        self.diplomacy.clear_pacts(a, b);
        self.diplomacy.relations.cap(a, b, cap);
        self.diplomacy
            .war_since
            .insert(pair(a, b), self.tick_time_ms());
        self.mark_state(a, b);
        self.diplomacy.memory.score.remove(&pair(a, b));
    }

    /// `make_peace`: `RelPeace`, «долгий мир» на `LongPeaceTime`.
    pub(crate) fn diplomacy_on_peace(&mut self, t: &SimTables, a: usize, b: usize) {
        let dt = DiplTables::from_sim(t);
        self.mark_state(a, b);
        self.diplomacy.memory.score.remove(&pair(a, b));
        self.pair_event(a, b, dt.rel_peace, true);
        self.diplomacy.war_since.remove(&pair(a, b));
        self.diplomacy
            .truce_until
            .insert(pair(a, b), self.tick_time_ms() + dt.long_peace_ms);
    }

    /// `conquer`: взятие провинции силой (стороны воюют) — отношение прежнего владельца −`RelCapture`.
    /// Передачи миром (дар, дань, претензии, события) — без штрафа (`CAPTURE_AT_WAR`).
    pub(crate) fn diplomacy_on_capture(
        &mut self,
        t: &SimTables,
        id: ProvinceId,
        new_owner: usize,
        old: usize,
    ) {
        if self.at_war(new_owner, old) {
            // Q35 (`x:5a7440`, код 5): `RelCapture` за каждый уровень взятого города
            let level = self.province(id).map_or(1, |p| p.town.level.max(1));
            let d = DiplTables::from_sim(t).rel_capture * level as i64;
            self.pair_event(new_owner, old, -d, false);
            // Q21: взятие города на войне — слух (бегущая строка)
            let now = self.tick_time_ms();
            self.diplomacy
                .rumor(now, RumorKind::Captured, new_owner, old);
        }
        if !self.alive(old) {
            self.diplomacy.relations.forget_pacts(old);
        }
    }

    // -----------------------------------------------------------------------------------------
    // такт
    // -----------------------------------------------------------------------------------------

    /// Такт дипломатии (из `SimWorld::tick`): сроки пактов, долгого мира и прохода, предложения игроку,
    /// смерть и восшествие королей, пересчёт Силы, ходы ИИ.
    pub fn diplomacy_tick(&mut self, t: &SimTables) {
        if !self.diplomacy.ready {
            self.init_diplomacy(t);
        }
        let dt = DiplTables::from_sim(t);
        let now = self.tick_time_ms();
        // пакты: истёк → обычные отношения; друзья (≥ FriendshipByNonAggression) продлевают (`NAP_RENEW`)
        let expired: Vec<(u16, u16)> = self
            .diplomacy
            .nap_until
            .iter()
            .filter(|&(_, &u)| u <= now)
            .map(|(&p, _)| p)
            .collect();
        for (a, b) in expired {
            let (a, b) = (a as usize, b as usize);
            // Q35: в exe срок пакта видит только окно, сам пакт не истекает; у пар ИИ — так же
            if self.player != Some(a) && self.player != Some(b) {
                self.diplomacy.nap_until.insert(pair(a, b), now + dt.nap_ms);
                continue;
            }
            if self.relation(a, b) as i64 >= dt.friendship_by_nap && self.alive(a) && self.alive(b)
            {
                self.diplomacy.nap_until.insert(pair(a, b), now + dt.nap_ms);
            } else {
                self.diplomacy.nap_until.remove(&pair(a, b));
                if self.diplomacy.relations.pact(a, b) == Some(Pact::NonAggression) {
                    self.diplomacy.relations.set_pact(a, b, None);
                    self.mark_state(a, b);
                    self.diplomacy.rumor(now, RumorKind::NapExpired, a, b);
                }
            }
        }
        self.diplomacy.truce_until.retain(|_, u| *u > now);
        self.diplomacy.passage.retain(|_, u| *u > now);
        self.diplomacy.offers.retain(|o| o.until_ms > now);
        // короли: смерть тянет отношения к нулю, новый король — новая черта
        for k in std::mem::take(&mut self.diplomacy.pending_deaths) {
            for o in 0..self.kingdoms.len() {
                if o != k {
                    let r = self.relation(k, o);
                    self.diplomacy.relations.set(k, o, dt.king_death_rel(r));
                }
            }
        }
        for k in std::mem::take(&mut self.diplomacy.pending_crowned) {
            let salt = self.ticks_done;
            let r = self.roll_ruler(k, salt);
            if let Some(slot) = self.diplomacy.rulers.get_mut(k) {
                *slot = r;
            }
        }
        // ушедшие с карты держав — без договоров
        for k in 0..self.kingdoms.len() {
            if !self.alive(k) {
                self.diplomacy.relations.forget_pacts(k);
            }
        }
        // рейтинг Силы (Q19)
        if now >= self.diplomacy.power.next_ms {
            let n = self.kingdoms.len();
            self.diplomacy.power.ratings = (0..n).map(|k| self.power_rating(&dt, k)).collect();
            self.diplomacy.power.recalcs += 1;
            self.diplomacy.power.next_ms = now + dt.power_recalc_ms;
        }
        self.dipl_memory_tick(&dt);
        if !self.diplomacy.ai_paused {
            self.diplomacy_ai(t, &dt);
        }
    }

    /// Хук `family_event`: отношения от семьи (браки, претензии), смерть и восшествие королей.
    pub(crate) fn diplomacy_family_hook(&mut self, e: &super::family::FamilyEvent) {
        use super::family::FamilyEvent as F;
        match e {
            F::Relation { a, b, delta } => {
                self.diplomacy.relations.add(*a, *b, *delta);
            }
            F::KingDied { kingdom, .. } => self.diplomacy.pending_deaths.push(*kingdom),
            F::Crowned { kingdom, .. } => self.diplomacy.pending_crowned.push(*kingdom),
            F::Married { a, b: Some(b), .. } => {
                let now = self.tick_time_ms();
                self.diplomacy.rumor(now, RumorKind::Marriage, *a, *b);
            }
            _ => {}
        }
    }
}
