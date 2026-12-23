//! ИИ-дипломатия держав (Q35, порт `diplomacy.cpp` exe 1.05): кто кому объявит войну, предложит мир, договор
//! или позовёт третьего.
//!
//! **Ход** (`x:5acd40`, таймер 100 мс игрового времени). Один указатель идёт по державам ИИ, у каждой свой —
//! по остальным державам. За шаг держава `a` смотрит на одну державу `b`; дошла до конца списка или что-то
//! сделала — очередь следующей. Полный круг полусотни держав — около четырёх минут.
//!
//! **Что делает `a`** (`x:5acc40`): предложение ([`SimWorld::ai_offer`]), потом — натравить третьего
//! ([`SimWorld::ai_provoke`]), потом — война или разрыв ([`SimWorld::ai_break_or_war`]). Перед каждым — бросок:
//! чаще всего держава проходит мимо. Решают доводы [`super::diplomacy_eval`]; «цели войны» — провинции, ради
//! которой воюют, — в exe нет.
//!
//! Всё детерминировано зерном мира и номером такта.

use super::diplomacy::*;
use super::diplomacy_eval::{Ask, Eval, PairState, View};
use super::rng::{SimRng, Stream};
use super::tables::SimTables;
use super::world::SimWorld;

/// Шаг хода (`x:658d00`, таймер `0x1b5d`).
pub const THINK_MS: u64 = 100;
/// Союзов у державы — меньше стольких, чтобы предложить ещё один (`x:5ac880`).
pub const ALLIES_MAX: usize = 3;
/// Войн, с которыми державу уже не зовут и не натравливают на неё других (`x:5aba10`).
pub const WARS_MAX: usize = 4;
/// Торг о мире — не раньше стольких мс войны (`x:5ac880`).
pub const BARGAIN_AFTER_MS: u64 = 300_000;
/// Предложения игроку от всех держав — не чаще (`x:5ac880`).
pub const PLAYER_OFFER_MS: u64 = 600_000;
/// Минут между обращениями одной державы к игроку: столько + до десяти (`x:5a2a10`).
pub const PLAYER_PAIR_MIN: u64 = 10;

/// Чем кончился взгляд на соседа.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Step {
    /// Прошла мимо.
    Pass,
    /// Подумала и отложила: очередь следующей державы.
    Thought,
    /// Мир изменился.
    Done,
}

impl SimWorld {
    /// Европа к началу партии (`x:6584c0`, пока грузится карта): соседям — случайное отношение, −500…500 через
    /// 250, дальним — ноль; потом каждая пара по разу думает друг о друге, без бросков «пройти мимо» и без
    /// просьб к третьим. Отсюда войны, торговля и пакты, которые в партии уже есть на первой секунде. Игрок ещё
    /// не выбран: за его державу думали так же.
    pub fn settle_europe(&mut self, t: &SimTables) {
        let dt = DiplTables::from_sim(t);
        let mut rng = SimRng::stream(self.seed, Stream::Diplomacy, 0x5e77);
        let player = self.player.take();
        self.diplomacy.memory.warming = true;
        let mut v = self.ai_view(t);
        let n = self.kingdoms.len();
        let mut pairs: Vec<_> = (0..n)
            .flat_map(|a| (a + 1..n).map(move |b| (a, b)))
            .collect();
        pairs.retain(|&(a, b)| {
            self.alive(a) && self.alive(b) && self.pair_state(a, b) == PairState::Neutral
        });
        for &(a, b) in &pairs {
            let rel = if v.near(a, b) {
                (rng.below(5) as i32 - 2) * 250
            } else {
                0
            };
            self.diplomacy.relations.set(a, b, rel);
        }
        for (a, b) in pairs {
            for (x, y) in [(a, b), (b, a)] {
                if self.pair_state(a, b) == PairState::Neutral
                    && self.ai_think(t, &dt, &v, x, y, &mut rng) == Step::Done
                {
                    v = self.ai_view(t);
                }
            }
        }
        let m = &mut self.diplomacy.memory;
        m.warming = false;
        m.settled = true;
        m.since.clear();
        self.player = player;
    }

    pub(crate) fn diplomacy_ai(&mut self, t: &SimTables, dt: &DiplTables) {
        let n = self.kingdoms.len();
        if n < 2 {
            return;
        }
        self.diplomacy.ai_turns += 1;
        let mut rng = SimRng::stream(
            self.seed,
            Stream::Diplomacy,
            self.diplomacy.ai_turns << 8 | 1,
        );
        let mut v = self.ai_view(t);
        for _ in 0..(self.clock.tick_ms / THINK_MS).max(1) {
            self.diplomacy
                .memory
                .looks_at
                .resize(self.kingdoms.len(), 0);
            let Some((a, b)) = self.ai_next_pair() else {
                continue;
            };
            let step = self.ai_think(t, dt, &v, a, b, &mut rng);
            if step != Step::Pass {
                self.diplomacy.ai_cursor = a + 1;
            }
            if step == Step::Done {
                v = self.ai_view(t);
            }
        }
    }

    /// Следующая пара «кто думает — о ком». Список кончился — указатель уходит к следующей державе.
    fn ai_next_pair(&mut self) -> Option<(usize, usize)> {
        let n = self.kingdoms.len();
        let from = self.diplomacy.ai_cursor % n;
        let a = (0..n).map(|i| (from + i) % n).find(|&k| self.is_ai(k))?;
        self.diplomacy.ai_cursor = a;
        let b = (self.diplomacy.memory.looks_at[a]..n).find(|&b| b != a && self.alive(b));
        self.diplomacy.memory.looks_at[a] = b.map_or(0, |b| b + 1);
        if b.is_none() {
            self.diplomacy.ai_cursor = a + 1;
        }
        Some((a, b?))
    }

    /// Держава `a` думает о `b` (`x:5acc40`).
    fn ai_think(
        &mut self,
        t: &SimTables,
        dt: &DiplTables,
        v: &View,
        a: usize,
        b: usize,
        rng: &mut SimRng,
    ) -> Step {
        let fresh = matches!(self.pair_state(a, b), PairState::War | PairState::Neutral);
        let offer = self.ai_offer(t, dt, v, a, b, rng);
        if offer == Step::Done || (offer != Step::Pass && !fresh) {
            return offer;
        }
        if !self.diplomacy.memory.warming {
            let provoked = self.ai_provoke(t, dt, v, a, b, rng);
            if provoked != Step::Pass || offer != Step::Pass {
                return provoked.max(offer);
            }
        }
        self.ai_break_or_war(t, dt, v, a, b, rng)
    }

    /// Рано ли обращаться к игроку: своя пауза у каждой пары (`x:5a2a10`, 10…20 минут) от последнего обращения
    /// или перемены.
    fn ai_too_soon(&self, a: usize, me: usize) -> bool {
        let m = &self.diplomacy.memory;
        let p = pair(a, me);
        let last = m.contact.get(&p).max(m.since.get(&p)).copied().unwrap_or(0);
        let wait = PLAYER_PAIR_MIN + (p.0 as u64 * 31 + p.1 as u64) % 11;
        self.tick_time_ms() < last + wait * 60_000
    }

    fn ai_contacted(&mut self, a: usize, me: usize) {
        let now = self.tick_time_ms();
        self.diplomacy.memory.contact.insert(pair(a, me), now);
        self.diplomacy.memory.contact_any = Some(now);
    }

    /// Предложение следующей ступени (`x:5ac880`): торговля → пакт → союз, на войне — мир. Сначала выгода
    /// своя, потом — адресата; мир ему можно подсластить ([`SimWorld::bargain`]).
    fn ai_offer(
        &mut self,
        t: &SimTables,
        dt: &DiplTables,
        v: &View,
        a: usize,
        b: usize,
        rng: &mut SimRng,
    ) -> Step {
        let state = self.pair_state(a, b);
        if state == PairState::Ally {
            return Step::Pass;
        }
        if state != PairState::War && !self.diplomacy.memory.warming {
            let skip = if v.near(a, b) { 30 } else { 50 };
            if (rng.below(101) as i64) < skip {
                return Step::Pass;
            }
        }
        let now = self.tick_time_ms();
        let human = self.player == Some(b);
        if human {
            let last = self.diplomacy.memory.contact_any;
            if self.ai_too_soon(a, b) || last.is_some_and(|x| now < x + PLAYER_OFFER_MS) {
                return Step::Pass;
            }
        }
        let mut p = match state {
            PairState::War => Proposal::Peace(PeaceTerms::White),
            PairState::Nap => {
                if [a, b]
                    .iter()
                    .any(|&k| self.allies_of(k).len() >= ALLIES_MAX)
                {
                    return Step::Pass;
                }
                Proposal::Alliance
            }
            _ if self.has_trade(a, b) => Proposal::NonAggression,
            _ => Proposal::Trade,
        };
        if self.offer_value(t, dt, v, (b, a), &p, 0) < self.offer_need(b, a) {
            return Step::Thought;
        }
        let peace = state == PairState::War;
        if human {
            if peace && let Some(d) = self.bargain(t, dt, v, (a, b), rng) {
                p = Proposal::Peace(PeaceTerms::Offer(d));
            }
            if self.propose(t, a, b, p).is_err() {
                return Step::Thought;
            }
            self.ai_contacted(a, b);
        } else {
            if self.offer_value(t, dt, v, (a, b), &p, 0) < self.offer_need(a, b) {
                let since = self.diplomacy.memory.since.get(&pair(a, b));
                if !peace || now < since.copied().unwrap_or(0) + BARGAIN_AFTER_MS {
                    return Step::Thought;
                }
                let Some(d) = self.bargain(t, dt, v, (a, b), rng) else {
                    return Step::Thought;
                };
                p = Proposal::Peace(PeaceTerms::Offer(d));
            }
            self.apply_proposal(t, a, b, p);
        }
        if peace {
            self.ai.stats.peace_offers += 1;
            let what = match p {
                Proposal::Peace(PeaceTerms::Offer(d)) => {
                    format!("{:?}", d.items().collect::<Vec<_>>())
                }
                _ => "белый".into(),
            };
            let note = format!("мир → {}: {what}", self.ai_kkey(b));
            self.ai.note(now, a, note);
        }
        Step::Done
    }

    /// Натравить на `b` третью державу (`x:5aba10`): расположенную к нам (отношение ≥ 100), соседку `b`. Идёт
    /// война — просим помочь, нет — просим напасть или хотя бы порвать с `b`. Отказ союзнику и родне в беде —
    /// бесчестье.
    fn ai_provoke(
        &mut self,
        t: &SimTables,
        dt: &DiplTables,
        v: &View,
        a: usize,
        b: usize,
        rng: &mut SimRng,
    ) -> Step {
        let me = self.player;
        let war = self.at_war(a, b);
        if self.kingdoms[b].suzerain == Some(a) || (me != Some(b) && v.wars[b] >= WARS_MAX) {
            return Step::Pass;
        }
        let mut skip = if v.near(a, b) { 10 } else { 35 };
        if !war {
            skip += 25;
        }
        if (rng.below(101) as i64) < skip {
            return Step::Pass;
        }
        for c in 0..self.kingdoms.len() {
            if c == a || c == b || !self.alive(c) || self.relation(c, a) < 100 {
                continue;
            }
            let human = me == Some(c);
            if (human && self.ai_too_soon(a, c)) || (!human && v.wars[c] >= WARS_MAX) {
                continue;
            }
            if self.at_war(c, b) || !v.near(c, b) {
                continue;
            }
            if !self.ai_eval(t, dt, v, (a, b), Ask::Provoke(c), 0).war() {
                continue;
            }
            let ally = war && self.allied(a, c);
            let tied = self.has_trade(c, b) || self.pair_state(c, b) != PairState::Cold;
            let p = if tied && me != Some(b) {
                Proposal::BreakWith(b)
            } else if ally {
                Proposal::CallToArms(b)
            } else {
                Proposal::AttackOn(b)
            };
            self.ai.stats.ally_calls += 1;
            if human {
                if self.propose(t, a, c, p).is_err() {
                    continue;
                }
                self.ai_contacted(a, c);
                return Step::Done;
            }
            if self.offer_value(t, dt, v, (a, c), &p, 0) < self.offer_need(a, c) {
                self.ai_let_down(t, dt, a, c, &p, b);
            } else {
                self.ai_join(t, dt, a, c, &p, b);
            }
            return Step::Done;
        }
        Step::Pass
    }

    /// `c` согласилась на просьбу `a` против `b` (`x:5aaf30`, 0xd…0xf).
    fn ai_join(
        &mut self,
        t: &SimTables,
        dt: &DiplTables,
        a: usize,
        c: usize,
        p: &Proposal,
        b: usize,
    ) {
        let now = self.tick_time_ms();
        if matches!(p, Proposal::BreakWith(_)) {
            self.break_all(t, c, b);
            return;
        }
        self.start_war(t, c, b);
        let thanks = if self.allied(a, c) && self.at_war(a, b) {
            dt.rel_honor_alliance
        } else if self.kin(a, c) {
            dt.rel_honor_marriage
        } else {
            dt.rel_join_war
        };
        self.pair_event(c, a, thanks, false);
        self.diplomacy.rumor(now, RumorKind::JoinWar, c, a);
        self.ai.stats.wars += 1;
        let note = format!("война → {} по зову {}", self.ai_kkey(b), self.ai_kkey(a));
        self.ai.note(now, c, note);
    }

    /// `c` отказала `a`, воюющей с `b` (`x:5ab240`): союз рушится, родство запятнано; прочим отказ сходит.
    pub(crate) fn ai_let_down(
        &mut self,
        t: &SimTables,
        dt: &DiplTables,
        a: usize,
        c: usize,
        p: &Proposal,
        b: usize,
    ) {
        use super::power::KpLoss;
        if matches!(p, Proposal::BreakWith(_)) || !self.at_war(a, b) {
            return;
        }
        let ally = self.allied(a, c);
        if self.kin(a, c) && !ally {
            self.lose_power(t, c, KpLoss::DishonorMarriage);
            self.pair_shame(c, a, dt.rel_dishonor_marriage);
        }
        if ally {
            self.lose_power(t, c, KpLoss::DishonorAlliance);
            self.break_relations(t, c, a, dt.rel_dishonor_alliance);
        }
        if ally || self.kin(a, c) {
            let now = self.tick_time_ms();
            self.diplomacy.rumor(now, RumorKind::Dishonor, c, a);
        }
    }

    /// Объявить войну или порвать (`x:5a6c00`). Мимо проходят чаще, чем в предложениях: 20 из 100 соседям, 40
    /// дальним, +20 — если есть договор или торговля, +30 — игроку.
    fn ai_break_or_war(
        &mut self,
        t: &SimTables,
        dt: &DiplTables,
        v: &View,
        a: usize,
        b: usize,
        rng: &mut SimRng,
    ) -> Step {
        let state = self.pair_state(a, b);
        if state == PairState::War {
            return Step::Pass;
        }
        let human = self.player == Some(b);
        let trade = self.has_trade(a, b);
        let mut skip = if v.near(a, b) { 20 } else { 40 };
        if state != PairState::Cold || trade {
            skip += 20;
        }
        if human {
            skip += 30;
        }
        if !self.diplomacy.memory.warming && (rng.below(101) as i64) < skip {
            return Step::Pass;
        }
        let e = self.ai_eval(t, dt, v, (a, b), Ask::War, 0);
        if e.war() {
            let now = self.tick_time_ms();
            let note = format!("война → {}: {}", self.ai_kkey(b), journal(&e));
            self.start_war(t, a, b);
            self.ai.stats.wars += 1;
            self.ai.note(now, a, note);
            return Step::Done;
        }
        // игроку exe ещё грозит, когда до войны (или разрыва) не хватает двух доводов, — окна угроз у нас нет
        if e.wp >= e.war_need() - 2 {
            return Step::Pass;
        }
        let breaks = match state {
            PairState::Cold => trade && e.pp < e.peace_need() - 2,
            PairState::Nap | PairState::Ally => e.breaks(),
            _ => false,
        };
        if !breaks || (human && self.ai_too_soon(a, b)) {
            return Step::Pass;
        }
        self.break_all(t, a, b);
        if human {
            self.ai_contacted(a, b);
        }
        Step::Done
    }
}

/// Доводы одной строкой, как журнал exe («`>>> WAR: … WP-PP: … | rel …`»).
fn journal(e: &Eval) -> String {
    let t = &e.terms;
    format!(
        "{}-{} | rel {} sta {} rr {} pac {} dip {} rlg {} nos {} cst {} str {}",
        e.wp, e.pp, t.rel, t.sta, t.rr, t.pac, t.dip, t.rlg, t.nos, t.cst, t.str
    )
}
