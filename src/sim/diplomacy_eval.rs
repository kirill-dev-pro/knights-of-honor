//! Оценка держав ИИ-дипломатией (Q35, порт `diplomacy.cpp`): доводы за войну и за мир (`x:5a53a0`), чего стоит
//! предложение (`x:5a98a0`), мир с уступками (`x:5ab320`) и как поступки меняют отношения пары и соседей
//! (`x:5a7440`).
//!
//! **Две чаши.** Держава `a` смотрит на `b` и складывает доводы за войну `wp` и за мир `pp`; каждое решение —
//! сравнение чаш с порогом ([`Eval::war`], [`Eval::peace`], [`Eval::trade`], [`Eval::nap`],
//! [`Eval::alliance`]). Доводы названы, как в журнале exe (`rel`, `sta`, `rr`, `pac`, `dip`, `rlg`, `nos`,
//! `cst`, `str`) — [`Terms`].
//!
//! **Рядом** (`x:658460`) — общая сухопутная граница или морской путь короче 5000 px; державы не рядом меряются
//! только договорами и отношением.

use crate::data::politmap::ProvinceId;

use super::army::{Battle, BattleKind, Side, Squad};
use super::army_map::{REL_LAND, SEA_COST_PX};
use super::diplomacy::*;
use super::family::{MemberId, Sex, Talent};
use super::rng::{SimRng, Stream};
use super::tables::{Difficulty, Feature, ReligionState, SimTables};
use super::world::SimWorld;

/// Морская соседка не дальше этого — держава рядом (`x:658460`).
const NEAR_SEA_PX: i64 = 5000;

/// Состояние пары (`+0x10`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairState {
    /// Мир после войны или разрыва; с начала партии — внутри вассального блока.
    Cold,
    War,
    Nap,
    /// Ничего не было.
    Neutral,
    Ally,
}

/// Доводы оценки, как их пишет журнал exe. Плюс — за мир, минус — за войну; `nos` — всегда за войну.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Terms {
    /// Отношение.
    pub rel: i64,
    /// Состояние: свежая война или мир, договоры.
    pub sta: i64,
    /// Недовольство в державе (война, налог, династия).
    pub rr: i64,
    /// Миролюбие: сколько войн уже идёт.
    pub pac: i64,
    /// Что скажут соседи.
    pub dip: i64,
    /// Вера: отлучённый, враг папы, хозяин Рима.
    pub rlg: i64,
    /// Наши земли у них.
    pub nos: i64,
    /// Замки.
    pub cst: i64,
    /// Армии.
    pub str: i64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Eval {
    /// За войну.
    pub wp: i64,
    /// За мир.
    pub pp: i64,
    pub terms: Terms,
}

impl Eval {
    /// Минус — на чашу войны, плюс — на чашу мира.
    fn put(&mut self, v: i64) {
        if v < 0 {
            self.wp -= v;
        } else {
            self.pp += v;
        }
    }

    /// Объявить войну (`x:5a4670`).
    pub fn war(&self) -> bool {
        self.wp >= self.war_need()
    }

    pub fn war_need(&self) -> i64 {
        (2 * self.pp).max(10)
    }

    /// Сколько нужно доводов за мир: мир (`x:5a4690`), торговля (`x:5a46b0`), пакт (`x:5a46d0`), союз
    /// (`x:5a46f0`).
    pub fn peace_need(&self) -> i64 {
        (3 * self.wp / 2).max(5)
    }

    pub fn trade_need(&self) -> i64 {
        (5 * self.wp / 2).max(5)
    }

    pub fn nap_need(&self) -> i64 {
        (4 * self.wp).max(15)
    }

    pub fn alliance_need(&self) -> i64 {
        (6 * self.wp).max(20)
    }

    /// Вступить в чужую войну как условие договора (`x:5a4650`).
    pub fn join_need(&self) -> i64 {
        (2 * self.pp).max(5)
    }

    /// Разорвать договор (`x:5a6c00`): за мир меньше порога.
    pub fn breaks(&self) -> bool {
        self.pp < self.peace_need()
    }
}

/// Что спрашивают у оценки.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// Просто смотрит: мир, торговля, пакт, союз.
    Look,
    /// Не напасть ли самому.
    War,
    /// Третья держава зовёт на войну.
    Join(usize),
    /// Не натравить ли третью.
    Provoke(usize),
}

/// Снимок карты для оценок одного такта: кто с кем рядом, чьи провинции с кем граничат, силы.
pub(crate) struct View {
    n: usize,
    near: Vec<bool>,
    /// `[провинция × n + держава]`: провинция граничит с державой (`x:669720`).
    borders: Vec<bool>,
    kin: Vec<bool>,
    /// Полевые армии держав: провинция и сила.
    pub field: Vec<Vec<(ProvinceId, i64)>>,
    /// Сила гарнизона провинции (индекс = id).
    pub garrison: Vec<i64>,
    pub wars: Vec<usize>,
    papacy: Option<usize>,
    rome: Option<usize>,
    byzantium: Option<usize>,
}

impl View {
    pub fn near(&self, a: usize, b: usize) -> bool {
        self.near[a * self.n + b]
    }

    pub fn borders(&self, p: ProvinceId, k: usize) -> bool {
        self.borders[p as usize * self.n + k]
    }

    fn kin(&self, a: usize, b: usize) -> bool {
        self.kin[a * self.n + b]
    }
}

/// Линейно между концами (`x:46f240`).
fn lerp(v: i64, a: i64, b: i64, from: i64, to: i64) -> i64 {
    if b <= a {
        return to;
    }
    from + (v.clamp(a, b) - a) * (to - from) / (b - a)
}

/// Сила отрядов в глазах дипломатии (`x:55a1d0`): бойцы × лучший из ударов × (5 + звёзды) / 5.
fn squads_strength(t: &SimTables, squads: &[Squad]) -> i64 {
    squads
        .iter()
        .map(|s| {
            let d = t.army.def(s.unit);
            let stars = t.battle.xp.level(s.xp) as i64;
            s.men as i64 * d.ctk_melee.max(d.ctk_ranged) * (stars + 5) * 20 / 100
        })
        .sum()
}

/// Перевес сил в доводы (`str`, `cst`): слабее — до `max` за мир, сильнее — до `max` за войну.
fn weight(ratio: i64, max: i64, soften: bool, rel: i64) -> i64 {
    let (lo, hi) = (10_000 / agree::FEAR_MAX_RATIO, agree::ARROG_MAX_RATIO);
    let r = ratio.clamp(lo, hi);
    let mut v = if r < 100 {
        (r - 100) * max / (lo - 100)
    } else {
        (100 - r) * max / (hi - 100)
    };
    if soften {
        v /= 5;
    }
    if v < 0 && rel > 0 {
        v -= rel * v / 10;
    }
    v
}

impl SimWorld {
    // -----------------------------------------------------------------------------------------
    // карта
    // -----------------------------------------------------------------------------------------

    /// Соседство провинций глазами дипломатии: (рядом, граничит). Граница — сухопутная или короткий морской
    /// путь без общей соседки по суше (`x:669720`).
    fn province_ties(&self, p: ProvinceId) -> Vec<(ProvinceId, bool)> {
        let map = self.army_map();
        if map.is_empty() {
            return self.ai_adjacent(p).into_iter().map(|q| (q, true)).collect();
        }
        let land = |a: ProvinceId, b: ProvinceId| map.relation(a, b) & REL_LAND != 0;
        let all = || self.provinces.iter().map(|x| x.id);
        all()
            .filter(|&q| q != p)
            .filter_map(|q| {
                // море меряют напрямую (`x:66a5f0`), даже если по суше через соседку ближе
                let seas = map.seas.get(p as usize).into_iter().flatten();
                let sea = seas.filter(|l| l.to == q).map(|l| l.cost).min();
                let strait = || sea == Some(1) && !all().any(|x| land(p, x) && land(q, x));
                (land(p, q) || sea.is_some_and(|c| c as i64 * SEA_COST_PX <= NEAR_SEA_PX))
                    .then(|| (q, land(p, q) || strait()))
            })
            .collect()
    }

    /// Державы рядом с `k` (`x:658460`); без карты — все.
    pub fn near_kingdoms(&self, k: usize) -> Vec<bool> {
        let n = self.kingdoms.len();
        if self.army_map().is_empty() && self.diplomacy.adjacency.is_empty() {
            return (0..n).map(|o| o != k).collect();
        }
        let mut v = vec![false; n];
        for &p in &self.kingdoms[k].provinces {
            for (q, _) in self.province_ties(p) {
                if let Some(o) = self.province(q).and_then(|x| x.owner) {
                    v[o] = o != k;
                }
            }
        }
        v
    }

    pub(crate) fn ai_view(&self, t: &SimTables) -> View {
        let n = self.kingdoms.len();
        let np = self.provinces.iter().map(|p| p.id as usize + 1).max();
        let np = np.unwrap_or(1);
        let mapless = self.army_map().is_empty() && self.diplomacy.adjacency.is_empty();
        let mut v = View {
            n,
            near: vec![mapless; n * n],
            borders: vec![mapless; np * n],
            kin: vec![false; n * n],
            field: vec![Vec::new(); n],
            garrison: vec![0; np],
            wars: vec![0; n],
            papacy: self.papacy(),
            rome: self.province_by_key("Rome").and_then(|p| p.owner),
            byzantium: self.byzantium(),
        };
        let guard_ctk = (t.army.unit("castle guard")).map_or(0, |u| t.army.def(u).ctk_melee);
        for ps in &self.provinces {
            let p = ps.id as usize;
            v.garrison[p] = (self.armies.garrisons.get(p - 1))
                .map_or(0, |g| squads_strength(t, &g.squads))
                + self.town_guard(t, ps.id) * guard_ctk;
            if mapless {
                continue;
            }
            for (q, border) in self.province_ties(ps.id) {
                let Some(o) = self.province(q).and_then(|x| x.owner) else {
                    continue;
                };
                v.borders[p * n + o] |= border;
                if let Some(a) = ps.owner.filter(|&a| a != o) {
                    v.near[a * n + o] = true;
                    v.near[o * n + a] = true;
                }
            }
        }
        for a in 0..n {
            for b in a + 1..n {
                let k = self.kin(a, b);
                v.kin[a * n + b] = k;
                v.kin[b * n + a] = k;
                if self.at_war(a, b) && self.alive(a) && self.alive(b) {
                    v.wars[a] += 1;
                    v.wars[b] += 1;
                }
            }
        }
        let guard = t.army.def(t.army.guard);
        for a in self.armies.armies.values() {
            if let Some(k) = a.owner.filter(|&k| k < n) {
                let s = squads_strength(t, &a.squads)
                    + a.guard as i64 * guard.ctk_melee.max(guard.ctk_ranged);
                v.field[k].push((a.province, s));
            }
        }
        v
    }

    // -----------------------------------------------------------------------------------------
    // пара
    // -----------------------------------------------------------------------------------------

    pub fn pair_state(&self, a: usize, b: usize) -> PairState {
        if self.at_war(a, b) {
            return PairState::War;
        }
        match self.diplomacy.relations.pact(a, b) {
            Some(Pact::Alliance) => PairState::Ally,
            Some(Pact::NonAggression) => PairState::Nap,
            None => {
                let boss = |k: usize| self.kingdoms[k].suzerain;
                let block = self.vassal_pair(a, b) || (boss(a).is_some() && boss(a) == boss(b));
                let m = &self.diplomacy.memory;
                if block || m.settled || m.since.contains_key(&pair(a, b)) {
                    PairState::Cold
                } else {
                    PairState::Neutral
                }
            }
        }
    }

    /// Состояние пары сменилось сейчас.
    pub(crate) fn mark_state(&mut self, a: usize, b: usize) {
        let now = self.tick_time_ms();
        self.diplomacy.memory.since.insert(pair(a, b), now);
    }

    fn pair_age(&self, a: usize, b: usize) -> Option<i64> {
        let since = *self.diplomacy.memory.since.get(&pair(a, b))?;
        Some(self.tick_time_ms().saturating_sub(since) as i64)
    }

    /// Пропустит ли `host` войска `guest` (`x:6591b0`): свой, вассал, союзник, родня; у нас ещё и право прохода.
    fn lets_pass(&self, host: usize, guest: usize) -> bool {
        host == guest
            || self.kingdoms[host].suzerain == Some(guest)
            || self.allied(host, guest)
            || self.kin(host, guest)
            || (self.diplomacy).has_passage(host, guest, self.tick_time_ms())
    }

    /// Насколько `x` привязан к `y` (`x:5a4a30`), −1000…1000: союзник, родня и вассал — весь, враг — против.
    pub fn attachment(&self, x: usize, y: usize) -> i64 {
        self.attached(x, y, self.kin(x, y), self.papacy(), self.byzantium())
    }

    fn attached(
        &self,
        x: usize,
        y: usize,
        kin: bool,
        papacy: Option<usize>,
        byzantium: Option<usize>,
    ) -> i64 {
        if x == y || !self.alive(x) || !self.alive(y) {
            return 0;
        }
        let faith = match self.kingdoms[y].religion {
            ReligionState::OrthodoxDependent => byzantium == Some(x),
            ReligionState::Catholic => papacy == Some(x),
            _ => false,
        };
        let v = if faith { 500 } else { 0 };
        let state = self.pair_state(x, y);
        if state == PairState::War {
            return v - 500;
        }
        if state == PairState::Ally || kin || self.kingdoms[x].suzerain == Some(y) {
            return 1000;
        }
        if self.kingdoms[y].suzerain == Some(x) {
            return v - 500;
        }
        if state == PairState::Nap {
            v + 500
        } else if self.has_trade(x, y) {
            v + 250
        } else {
            v
        }
    }

    /// Чего стоит в отношениях напасть (`x:5a4c20`), со знаком минус: поверх договора и сразу после мира —
    /// `RelWarMax`, без прошлого и после долгого мира — `RelWarMin`.
    pub(crate) fn war_cost(&self, dt: &DiplTables, a: usize, b: usize) -> i64 {
        let (min, max) = dt.rel_war;
        if self.at_war(a, b) {
            return 0;
        }
        if self.has_nap(a, b) || self.kin(a, b) {
            return -max;
        }
        match self.pair_age(a, b) {
            None => -min,
            Some(age) => -lerp(age, dt.nap_ms as i64, dt.long_peace_ms as i64, max, min),
        }
    }

    // -----------------------------------------------------------------------------------------
    // оценка
    // -----------------------------------------------------------------------------------------

    /// Что скажут соседи (`x:5a4d30`), если отношение к `b` сдвинуть на `val`: друзья тех, кто за нас, и враги
    /// тех, кто против, — `[за нас и за них, за нас и против, против нас и за них, против обоих]`.
    fn gossip(&self, v: &View, a: usize, b: usize, val: i64, out: &mut [i64; 4]) {
        if val == 0 {
            return;
        }
        for x in 0..v.n {
            if x == a || x == b || !self.alive(x) || !(v.near(x, a) || v.near(x, b)) {
                continue;
            }
            let att = |p, q| self.attached(p, q, v.kin(p, q), v.papacy, v.byzantium);
            let ours = att(x, a);
            if ours == 0 {
                continue;
            }
            let theirs = att(b, x) * val / 1000;
            let i = (ours <= 0) as usize * 2 + (theirs <= 0) as usize;
            out[i] += (ours * theirs / 1000).abs();
        }
    }

    /// Земли `b`, законный хозяин которых `a` (`x:5a2b70`): 2 за каждую, у наших границ вдвое.
    fn nostalgia(&self, v: &View, a: usize, b: usize) -> i64 {
        let ours = |p: &&ProvinceId| self.home_of(**p) == Some(a);
        (self.kingdoms[b].provinces.iter().filter(ours))
            .map(|&p| if v.borders(p, a) { 4 } else { 2 })
            .sum()
    }

    /// Законный хозяин провинции.
    pub fn home_of(&self, p: ProvinceId) -> Option<usize> {
        let home = &self.diplomacy.memory.home;
        match home.get(p as usize - 1) {
            Some(&h) => h,
            None => self.province(p).and_then(|x| x.owner),
        }
    }

    /// Сколько процентов власти взято в провинции (`+0x34` из `RealmConvertGold`): 100 — она наша по праву.
    pub fn assimilated_pct(&self, p: ProvinceId) -> i64 {
        let left = self.province(p).map_or(0, |x| x.mood.authority_ms);
        100 - (left * 100 / super::happiness::AUTHORITY_MS) as i64
    }

    /// Провинция принадлежит хозяину по праву (`+0x2c`): отдана миром, вернулась или обжита.
    pub(crate) fn dipl_rightful(&mut self, p: ProvinceId) {
        let i = p as usize - 1;
        let owner = self.provinces[i].owner;
        self.provinces[i].mood.authority_ms = 0;
        if let Some(h) = self.diplomacy.memory.home.get_mut(i) {
            *h = owner;
        }
    }

    /// Законные хозяева на начало партии — нынешние.
    pub(crate) fn dipl_homes(&mut self) {
        if self.diplomacy.memory.home.len() == self.provinces.len() {
            return;
        }
        let mut home = vec![None; self.provinces.len()];
        for p in &self.provinces {
            if let Some(h) = home.get_mut(p.id as usize - 1) {
                *h = p.owner;
            }
        }
        self.diplomacy.memory.home = home;
    }

    /// Армии `a` против армий `b`, % (`x:5a4e70`): полевые — на земле противника вчетверо, у его границ вдвое, —
    /// и слабейший гарнизон на границе; у каждой стороны есть запас 30 000.
    pub(crate) fn army_ratio(&self, v: &View, a: usize, b: usize) -> i64 {
        let side = |k: usize, foe: usize| {
            let field: i64 = (v.field[k].iter())
                .map(|&(p, s)| {
                    if self.province(p).and_then(|x| x.owner) == Some(foe) {
                        4 * s
                    } else if v.borders(p, foe) {
                        2 * s
                    } else {
                        s
                    }
                })
                .sum();
            let gate = (self.kingdoms[k].provinces.iter())
                .filter(|&&p| v.borders(p, foe))
                .map(|&p| v.garrison[p as usize])
                .min();
            30_000 + field + gate.unwrap_or(0)
        };
        (side(a, b) * 100 / side(b, a)).max(1)
    }

    /// Замки `a` против замков `b`, % (`x:5a5170`): 12 + уровень города (на границе вдвое), у защитника на
    /// уровень больше; запас 60.
    pub(crate) fn castle_ratio(&self, v: &View, a: usize, b: usize) -> i64 {
        let side = |k: usize, foe: usize, bonus: i64| {
            let castles = self.kingdoms[k].provinces.iter().map(|&p| {
                let town = self.province(p).map_or(1, |x| x.town.level);
                let lvl = town.saturating_sub(1) as i64 + bonus;
                12 + if v.borders(p, foe) { 2 * lvl } else { lvl }
            });
            60 + castles.sum::<i64>()
        };
        (side(a, b, 0) * 100 / side(b, a, 1)).max(1)
    }

    /// Счёт войны пары глазами `a` (`x:5a2be0`): ×5, вперёд не дальше чем на 30.
    pub fn war_score(&self, a: usize, b: usize) -> (i64, i64) {
        let s = self.diplomacy.memory.score.get(&pair(a, b));
        let [lo, hi] = s.copied().unwrap_or_default();
        let (x, y) = if a < b { (lo, hi) } else { (hi, lo) };
        let (x, y) = (5 * x, 5 * y);
        (x.min(y + 30), y.min(x + 30))
    }

    /// Доводы державы `a` о державе `b` (`x:5a53a0`). `gift` — прибавка к отношению с просителем, будто подарок
    /// уже дан: с `b`, а когда на войну зовёт третий — с ним.
    pub(crate) fn ai_eval(
        &self,
        t: &SimTables,
        dt: &DiplTables,
        v: &View,
        (a, b): (usize, usize),
        ask: Ask,
        gift: i64,
    ) -> Eval {
        let mut e = Eval::default();
        // нрав у всех держав один — `[default]`: exe берёт первый профиль списка, а `[default]` кладут последним
        // и в голову (`x:5cf7a0`, `x:5cf5b0`, `x:5c9250`); черты короля в доводах не участвуют
        let sc = Profile::Default.scales();
        let pacifism = sc.pacifism.max(1);
        let state = self.pair_state(a, b);
        let war = state == PairState::War;
        let near = v.near(a, b);
        let (asked, provoke, third) = match ask {
            Ask::Look => (false, false, None),
            Ask::War => (true, false, None),
            Ask::Join(c) => (true, false, Some(c)),
            Ask::Provoke(c) => (true, true, Some(c)),
        };
        let (nap, long) = (dt.nap_ms as i64, dt.long_peace_ms as i64);

        // миролюбие: войн больше, чем держава готова вести
        let mut pac = 0;
        if !provoke && (asked || war) {
            let wars = v.wars[a] as i64 + (!war && near) as i64;
            pac += 10 * (wars - 50 / pacifism).max(0);
        }
        // игрок: дипломат на троне, лёгкая игра; разросся — соседи злее к нему и мягче друг к другу
        if let Some(me) = self.player {
            if b == me {
                let stars = self.king_talent(me, Talent::Diplomacy) as i64;
                if stars > 0 {
                    pac += 2 * stars - 1;
                }
                if self.config.difficulty == Difficulty::Easy {
                    pac += 3;
                }
            }
            let d = self.ai_difficulty(t);
            let threat = self.player_threat_pct(&d);
            if near && b == me {
                pac -= d.player_threat_max_militarism * threat / 100;
            } else if near && (v.near(a, me) || v.near(b, me)) {
                pac += d.player_threat_max_pacifism * threat / 100;
            }
        }
        if v.papacy == Some(a) {
            e.pp += 50;
        }
        e.put(pac);
        e.terms.pac = pac;

        // недовольство дома
        if !provoke && (asked || war) {
            let m = &self.kingdoms[a].mood;
            let mood = m.war_exhaustion.value + m.war_tax.value + m.dynasty_total();
            if mood < 0 {
                e.terms.rr = -mood * sc.humanism / 50;
                e.pp += e.terms.rr;
            }
        }

        // состояние пары и молва
        let mut sta = 0;
        let mut said = [0; 4];
        let age = self.pair_age(a, b);
        if provoke {
            self.gossip(v, a, b, dt.rel_provoke_war, &mut said);
            if let Some(c) = third {
                self.gossip(v, a, c, dt.rel_join_war, &mut said);
            }
        } else if asked {
            if let Some(c) = third {
                self.gossip(v, a, c, dt.rel_join_war, &mut said);
            }
            self.gossip(v, a, b, self.war_cost(dt, a, b), &mut said);
            if !war && state != PairState::Neutral {
                if state != PairState::Cold || v.kin(a, b) {
                    sta += 20;
                }
                let land = |p: ProvinceId| self.province(p).and_then(|x| x.owner) == Some(b);
                if v.field[a].iter().any(|&(p, _)| land(p)) {
                    sta += if self.lets_pass(b, a) { 5 } else { 2 };
                }
                sta = sta * sc.honor / 100;
                if let Some(age) = age.filter(|&g| g <= long) {
                    let (ours, theirs) = self.war_score(a, b);
                    let sore = 30 + (theirs - ours).max(0);
                    sta += lerp(age, nap, long, sore, 0);
                }
                let age = age.unwrap_or(self.tick_time_ms() as i64);
                if self.kingdoms[a].suzerain == Some(b) && age > nap {
                    sta -= ((age - nap) / 60_000).min(30);
                }
                if self.kingdoms[b].suzerain == Some(a) {
                    sta += 30;
                }
            }
        } else if war {
            let age = age.unwrap_or(self.tick_time_ms() as i64);
            if age <= nap {
                sta += age * 30 / nap.max(1) - 30;
            } else if !near {
                sta += (age - nap) * 20 / (long - nap).max(1) + 10;
            }
            self.gossip(v, a, b, dt.rel_peace, &mut said);
        }
        // тот, кто зовёт, — союзник или родня
        if let Some(c) = third {
            let ally = self.allied(a, c);
            let bound = if provoke { war } else { self.at_war(c, b) };
            if bound && (ally || v.kin(a, c)) {
                sta -= if ally { 40 } else { 20 };
            }
        }
        e.put(sta);
        let [both, us, them, none] = said;
        let mut dip = (none - them) * 50 / pacifism + (both - us) * pacifism / 50;
        if provoke || !war {
            dip = -dip;
        }
        dip = (dip * sc.diplomacy / 2500).clamp(-10, 10);
        e.put(dip);
        e.terms.dip = dip;
        if state == PairState::Ally || (!war && v.kin(a, b)) {
            let bond = if state == PairState::Ally { 40 } else { 30 };
            sta += bond;
            e.pp += bond;
        }
        e.terms.sta = sta;

        // наши земли
        if !war {
            e.terms.nos = self.nostalgia(v, a, b) * sc.humanism / 50;
            e.wp += e.terms.nos;
        }
        // вера
        if self.kingdoms[a].religion == ReligionState::Catholic {
            let mut rlg = 0;
            if self.excommunicated(b) {
                rlg -= 10;
            }
            if v.papacy.is_some_and(|p| self.at_war(b, p)) {
                rlg -= 10;
            }
            if v.rome == Some(b) && v.papacy != Some(b) {
                rlg -= if v.papacy.is_some() { 5 } else { 10 };
            }
            if !near {
                rlg /= 2;
            }
            e.put(rlg);
            e.terms.rlg = rlg;
        }

        // силы
        let raise = |k: usize, on: bool| {
            let v = self.relation(a, k) as i64;
            if on {
                (v + gift).min(REL_MAX as i64)
            } else {
                v
            }
        };
        let mut rel = raise(b, third.is_none()) / 100;
        if near {
            let soften = provoke && !war;
            let turn = |r: i64| if provoke { 10_000 / r } else { r };
            e.terms.str = weight(turn(self.army_ratio(v, a, b)), 10, soften, rel);
            e.put(e.terms.str);
            e.terms.cst = weight(turn(self.castle_ratio(v, a, b)), 5, soften, rel);
            e.put(e.terms.cst);
        } else if provoke {
            e.wp /= 2;
        }

        // отношение — тем весомее, чем больше прочих доводов на той же чаше
        if let Some(c) = third {
            if !provoke {
                rel -= raise(c, true) / 4 / 100;
            }
            if war {
                rel /= 2;
            }
        }
        let pan = if rel < 0 { e.wp - rel } else { e.pp + rel };
        rel += pan * rel * 2 / 10;
        if asked && !near {
            rel /= 2;
        }
        e.put(rel);
        e.terms.rel = rel;
        e
    }

    // -----------------------------------------------------------------------------------------
    // цена предложений
    // -----------------------------------------------------------------------------------------

    /// Насколько выгодно державе `to` предложение державы `from` (`x:5a98a0`); согласна от
    /// [`Self::offer_need`]. `gift` — прибавка к отношению от приложенного золота.
    pub(crate) fn offer_value(
        &self,
        t: &SimTables,
        dt: &DiplTables,
        v: &View,
        (from, to): (usize, usize),
        p: &Proposal,
        gift: i64,
    ) -> i64 {
        let look = || self.ai_eval(t, dt, v, (to, from), Ask::Look, gift);
        let price = |e: Eval, need: i64, under: i64, over: i64| {
            let d = e.pp - need;
            d * if d < 0 { under } else { over }
        };
        match *p {
            Proposal::Trade => {
                let e = look();
                price(e, e.trade_need(), 500, 250)
            }
            Proposal::NonAggression => {
                let e = look();
                price(e, e.nap_need(), 1000, 500)
            }
            Proposal::Alliance => {
                let e = look();
                price(e, e.alliance_need(), 1000, 500)
            }
            Proposal::Peace(_) => {
                let e = look();
                let (theirs, ours) = self.war_score(from, to);
                let x = price(e, e.peace_need(), 1000, 1000) + (theirs - ours) * 1000;
                // усталость: полчаса без боёв — и мир ничего не стоит
                let min = self.quiet_minutes(from, to);
                if min > 5 { x - x * min.min(30) / 30 } else { x }
            }
            Proposal::CallToArms(x) | Proposal::AttackOn(x) => {
                self.join_value(t, dt, v, (from, to), x, gift)
            }
            Proposal::BreakWith(x) => self.join_value(t, dt, v, (from, to), x, gift),
            Proposal::Gift(Gift::Gold(i)) => self.gift_cost(t, from, i),
            Proposal::Gift(Gift::Province(p)) => self.land_price(t, to, p),
            Proposal::Demand(g) => self.demand_value(t, dt, (from, to), g),
            Proposal::Marriage => match self.wedding_pair(from, to) {
                Some(w) => self.bride_price((from, to), w, gift),
                None => 0,
            },
            Proposal::Wedding(a, b) => self.bride_price((from, to), (a, b), gift),
            // прохода войск среди предложений exe нет: меряем как пакт
            Proposal::Passage => {
                let e = look();
                price(e, e.nap_need(), 1000, 500)
            }
        }
    }

    /// Чего стоит адресату требование (`x:5a98a0`, 0xb и 0xc): золото — в очках отношения, земля — в её цене.
    fn demand_value(
        &self,
        t: &SimTables,
        dt: &DiplTables,
        (from, to): (usize, usize),
        g: Gift,
    ) -> i64 {
        -match g {
            Gift::Gold(i) => self.gift_weight(t, to, from, dt.gift_rel(i as usize)),
            Gift::Province(p) => self.land_price(t, to, p),
        }
    }

    /// Чего стоит адресату свадьба (`x:5a98a0`, 7): отдать невесту тем убыточнее, чем хуже отношения; женить своего
    /// принца — 10 000, короля — 15 000.
    fn bride_price(
        &self,
        (from, to): (usize, usize),
        (ours, theirs): (MemberId, MemberId),
        gift: i64,
    ) -> i64 {
        let member = |k: usize, id: MemberId| {
            let f = &self.kingdoms[k].court.family;
            f.king.iter().chain(&f.children).find(|m| m.id == id)
        };
        if member(from, ours).is_none_or(|m| m.sex == Sex::Male) {
            let rel = (self.relation(from, to) as i64 + gift).min(REL_MAX as i64);
            return (rel + 1000) * 10 - 20_000;
        }
        let king = &self.kingdoms[to].court.family.king;
        if king.as_ref().is_some_and(|k| k.id == theirs) {
            15_000
        } else {
            10_000
        }
    }

    /// Пара для свадьбы домов (`x:5a3820`): сперва наш жених и их невеста, потом наша невеста и их жених.
    pub fn wedding_pair(&self, a: usize, b: usize) -> Option<(MemberId, MemberId)> {
        let f = &self.kingdoms[a].court.family;
        let all = || f.king.iter().chain(&f.children);
        [Sex::Male, Sex::Female].into_iter().find_map(|sex| {
            all().filter(|m| m.sex == sex).find_map(|m| {
                let c = self.marriage_candidates(a, m.id);
                Some((m.id, c.into_iter().find(|&(o, _)| o == b)?.1))
            })
        })
    }

    /// Пара для свадьбы-прибавки: её ищут со стороны того, кто просит. Кто женится у `payer` и кто у `other`.
    pub fn deal_pair(&self, payer: usize, other: usize) -> Option<(MemberId, MemberId)> {
        self.wedding_pair(other, payer).map(|(b, a)| (a, b))
    }

    /// Чего стоит адресату условие мира или прибавка: платит `payer`. Требование (`claim`) — то же со знаком минус,
    /// а войны и разрывы по требованию исполняет сам адресат.
    #[allow(clippy::too_many_arguments)]
    fn item_value(
        &self,
        t: &SimTables,
        dt: &DiplTables,
        v: &View,
        (from, to): (usize, usize),
        main: &Proposal,
        item: PeaceItem,
        claim: bool,
        gift: i64,
    ) -> i64 {
        let ask = |p: Proposal| self.offer_value(t, dt, v, (from, to), &p, gift);
        match item {
            PeaceItem::Gold(i) if claim => self.demand_value(t, dt, (from, to), Gift::Gold(i)),
            PeaceItem::Gold(i) => {
                let rel = self.gift_weight(t, from, to, dt.gift_rel(i as usize));
                let base = PeaceTerms::White;
                // золото меряют тем, насколько с ним милее само предложение
                let main = match main {
                    Proposal::Peace(_) => Proposal::Peace(base),
                    p => *p,
                };
                self.offer_value(t, dt, v, (from, to), &main, gift + rel) - ask(main)
            }
            PeaceItem::Land(p) if claim => -self.land_price(t, to, p),
            PeaceItem::Land(p) => self.land_price(t, to, p),
            PeaceItem::Marriage => ask(Proposal::Marriage),
            PeaceItem::Vassal => {
                let (small, big) = if claim { (to, from) } else { (from, to) };
                let x = self.vassal_price(small, big);
                if claim { -x } else { x }
            }
            PeaceItem::BreakWith(x) if claim => ask(Proposal::BreakWith(x)),
            PeaceItem::Attack(x) if claim => ask(Proposal::AttackOn(x)),
            PeaceItem::BreakWith(x) | PeaceItem::Attack(x) => {
                let e = self.ai_eval(t, dt, v, (to, x), Ask::Provoke(from), gift);
                let d = e.wp - e.join_need();
                d * if d < 0 { 1000 } else { 500 }
            }
            PeaceItem::Trade => ask(Proposal::Trade),
            PeaceItem::NonAggression => ask(Proposal::NonAggression),
            PeaceItem::Alliance => ask(Proposal::Alliance),
        }
    }

    /// Чего стоит присяга державы `small` (`x:5a98a0`, 0x14): доля земель в exe считается нацело и упирается в
    /// нижний предел 50.
    fn vassal_price(&self, small: usize, big: usize) -> i64 {
        let lands = |k: usize| self.kingdoms[k].provinces.len() as i64;
        let pct = (lands(big) / lands(small).max(1)).clamp(50, 200);
        lands(small) * 100_000 / pct + 10_000
    }

    /// Условия мира по одному: кто платит и что.
    pub(crate) fn peace_items(terms: PeaceTerms) -> (bool, PeaceDeal) {
        let one = |i: PeaceItem| PeaceDeal([Some(i), None, None, None]);
        let gift = |g: Gift| match g {
            Gift::Gold(i) => one(PeaceItem::Gold(i)),
            Gift::Province(p) => one(PeaceItem::Land(p)),
        };
        match terms {
            PeaceTerms::White => (false, PeaceDeal::default()),
            PeaceTerms::Give(g) => (false, gift(g)),
            PeaceTerms::Demand(g) => (true, gift(g)),
            PeaceTerms::Marriage => (false, one(PeaceItem::Marriage)),
            PeaceTerms::BecomeVassal => (false, one(PeaceItem::Vassal)),
            PeaceTerms::DemandVassal => (true, one(PeaceItem::Vassal)),
            PeaceTerms::Offer(d) => (false, d),
            PeaceTerms::Claim(d) => (true, d),
        }
    }

    /// Чего стоит предложение целиком — само, условия мира, прибавка (`x:5aaea0`).
    fn whole_value(
        &self,
        t: &SimTables,
        dt: &DiplTables,
        v: &View,
        (from, to): (usize, usize),
        p: &Proposal,
        (extra, gift): (Option<PeaceItem>, i64),
    ) -> i64 {
        let mut x = self.offer_value(t, dt, v, (from, to), p, gift);
        if let Proposal::Peace(terms) = *p {
            let (claim, d) = Self::peace_items(terms);
            x += (d.items())
                .map(|i| self.item_value(t, dt, v, (from, to), p, i, claim, gift))
                .sum::<i64>();
        }
        let add = extra.map(|i| self.item_value(t, dt, v, (from, to), p, i, false, gift));
        x + add.unwrap_or(0)
    }

    /// Насколько ИИ `to` мягче к игроку в переговорах (`x:5a97f0`): дипломат на троне, лёгкая игра, благодарность.
    fn talk_bonus(&self, t: &SimTables, dt: &DiplTables, from: usize, to: usize) -> i64 {
        if self.player != Some(from) {
            return 0;
        }
        let stars = self.king_talent(from, Talent::Diplomacy);
        let mut v = 0;
        if stars > 0 {
            v += self.gift_weight(t, from, to, dt.gift_rel(stars as usize - 1));
        }
        if self.config.difficulty == Difficulty::Easy {
            v += 100;
        }
        let m = &self.diplomacy.memory;
        v += m.bonus.get(&pair(from, to)).copied().unwrap_or(0);
        v.min(REL_MAX as i64 - self.relation(from, to) as i64)
    }

    /// Ответ державы `to` на предложение `from` (`x:5ac390`): дары берут не глядя, прочее — если стоит не меньше
    /// нужного; нужное гуляет на ±2500 от раза к разу. Недостаёт — может попросить прибавки: её не просят за мир и
    /// за помощь на войне (`conv_layout.in2`).
    pub fn dipl_answer(&self, t: &SimTables, from: usize, to: usize, p: &Proposal) -> Answer {
        if matches!(p, Proposal::Gift(_)) {
            return Answer::Yes;
        }
        let dt = DiplTables::from_sim(t);
        let bonus = self.talk_bonus(t, &dt, from, to);
        let rel = self.relation(from, to) as i64 + bonus;
        let gold = matches!(p, Proposal::Demand(Gift::Gold(_)));
        if gold {
            let state = self.pair_state(from, to);
            let near = state == PairState::Cold || self.has_trade(from, to) || self.kin(from, to);
            if rel < 500 || state == PairState::War || !near {
                return Answer::No;
            }
        }
        let v = self.ai_view(t);
        let x = self.whole_value(t, &dt, &v, (from, to), p, (None, bonus));
        let seed = ((from as u64) << 32 | to as u64) ^ (self.tick_time_ms() << 8);
        let mut rng = SimRng::stream(self.seed ^ seed, Stream::Diplomacy, 0x5ac3);
        let need = if gold {
            -rel
        } else if self.at_war(from, to) {
            0
        } else {
            -(rel / 100) * 200 + 2500 - rng.below(5000) as i64
        };
        if x >= need {
            return Answer::Yes;
        }
        if gold || matches!(p, Proposal::Peace(_) | Proposal::CallToArms(_)) {
            return Answer::No;
        }
        let opts = self.sweeteners(t, &dt, &v, (from, to), p, need - x, bonus);
        match opts.is_empty() {
            true => Answer::No,
            false => Answer::More(opts[rng.below(opts.len() as u64) as usize].1),
        }
    }

    /// Чем ИИ `from` подсластит предложение, от которого игрок `to` отмахнулся (`x:5ac7d0`): одной прибавкой, если
    /// по его расчёту игроку и правда невыгодно. Мира и призыва не подслащивает.
    pub(crate) fn dipl_sweeten(
        &self,
        t: &SimTables,
        from: usize,
        to: usize,
        p: &Proposal,
    ) -> Option<PeaceItem> {
        if matches!(p, Proposal::Peace(_) | Proposal::CallToArms(_)) {
            return None;
        }
        let dt = DiplTables::from_sim(t);
        let v = self.ai_view(t);
        let mut rng = SimRng::stream(self.seed ^ self.tick_time_ms(), Stream::Diplomacy, 0x5ac7);
        let x = self.offer_value(t, &dt, &v, (from, to), p, 0);
        let need = self.offer_need(from, to) + 2500 - rng.below(5000) as i64;
        if x >= need {
            return None;
        }
        let opts = self.sweeteners(t, &dt, &v, (from, to), p, need - x, 0);
        (!opts.is_empty()).then(|| opts[rng.below(opts.len() as u64) as usize].1)
    }

    /// Чего стоит державе `to` вступить в войну с `x` по зову `from` (`x:5a98a0`, 0xd…0xf); вассал за сюзереном
    /// идёт всегда.
    fn join_value(
        &self,
        t: &SimTables,
        dt: &DiplTables,
        v: &View,
        (from, to): (usize, usize),
        x: usize,
        gift: i64,
    ) -> i64 {
        if self.kingdoms[to].suzerain == Some(from) && self.at_war(from, x) {
            return 10_000;
        }
        let e = self.ai_eval(t, dt, v, (to, x), Ask::Join(from), gift);
        let d = e.wp - e.war_need();
        d * if d < 0 { 1000 } else { 500 }
    }

    /// Минут пары без боёв и перемен.
    fn quiet_minutes(&self, a: usize, b: usize) -> i64 {
        let m = &self.diplomacy.memory;
        let at = |x: Option<&u64>| x.copied().unwrap_or(0);
        let last = at(m.since.get(&pair(a, b))).max(at(m.last_battle.get(&pair(a, b))));
        (self.tick_time_ms().saturating_sub(last) / 60_000) as i64
    }

    /// Сколько надо, чтобы согласиться (`x:5a3ea0`): на войне 0, в мире — по отношению.
    pub(crate) fn offer_need(&self, a: usize, b: usize) -> i64 {
        if self.at_war(a, b) {
            0
        } else {
            -(self.relation(a, b) as i64) / 100 * 200
        }
    }

    /// Цена провинции для державы `to` (`x:702490`): жители, особенности, которых у неё мало, и выработка ×300; своя
    /// по праву — +10 %, взятая, но ещё не своя — от −10 % до полной, чужой веры — −10 %.
    pub(crate) fn land_price(&self, t: &SimTables, to: usize, p: ProvinceId) -> i64 {
        let Some(ps) = self.province(p) else { return 0 };
        let ours = ps.owner == Some(to);
        let have = |f: Feature| {
            let lands = self.kingdoms[to].provinces.iter();
            lands
                .filter(|&&q| self.province(q).is_some_and(|x| x.features.has(f)))
                .count() as i64
                + !ours as i64
        };
        let res: i64 = (Feature::ALL.into_iter())
            .filter(|&f| ps.features.has(f))
            .map(|f| match have(f).max(1) {
                n @ 1..=4 => 10 / n * 1000,
                _ => 0,
            })
            .sum();
        let max = ps
            .output
            .max_pop
            .max(super::town::base_max_pop(t, ps.town.level));
        let y = &ps.output.yield_;
        let mut v = (max + 200 + 2 * ps.town.population()) * 100
            + res
            + 300 * (y.gold + y.workers)
            + 300 * y.food / 2;
        if self.home_of(p) == Some(to) {
            if !ours {
                v = v * 110 / 100;
            }
        } else if ours {
            v = v * (90 + 10 * self.assimilated_pct(p) / 100) / 100;
        }
        if ps.faith != self.kingdoms[to].religion.faith() {
            v = v * 90 / 100;
        }
        v
    }

    /// Во сколько отношений обойдётся получателю золото дарителя (`x:5a47b0`): бедному от богатого — до
    /// полутора, богатому от бедного — меньше.
    pub(crate) fn gift_weight(&self, t: &SimTables, giver: usize, taker: usize, rel: i64) -> i64 {
        let cap =
            |k: usize| super::treasury::treasury_cap(t, self.kingdoms[k].balance.income).max(1);
        let (g, k) = (cap(giver), cap(taker));
        let (d, base) = if g < k {
            (g - k.min(3 * g), g)
        } else {
            (g.min(3 * k) - k, k)
        };
        (d * 50 / (base * 2) + 100) * rel / 100
    }

    /// Мир с уступками (`x:5ab320`): `payer` подбирает до четырёх условий, чтобы `other` согласился на мир.
    pub(crate) fn bargain(
        &self,
        t: &SimTables,
        dt: &DiplTables,
        v: &View,
        (payer, other): (usize, usize),
        rng: &mut SimRng,
    ) -> Option<PeaceDeal> {
        let white = Proposal::Peace(PeaceTerms::White);
        let base = self.offer_value(t, dt, v, (payer, other), &white, 0);
        let need = -base;
        if need <= 0 {
            return None;
        }
        let cap = need + 100_000;
        let mut opts = self.bargain_items(t, dt, v, (payer, other), &white, (0, cap), 0);

        let mut deal = PeaceDeal::default();
        let mut sum = 0;
        for slot in &mut deal.0 {
            if opts.is_empty() {
                break;
            }
            let (x, item) = opts[rng.below(opts.len() as u64) as usize];
            if sum + x > cap {
                break;
            }
            sum += x;
            *slot = Some(item);
            opts.retain(|&(_, i)| i != item);
        }
        (sum >= need).then_some(deal)
    }

    /// Прибавки, каждая из которых одна закрывает нехватку `lack`.
    #[allow(clippy::too_many_arguments)]
    fn sweeteners(
        &self,
        t: &SimTables,
        dt: &DiplTables,
        v: &View,
        (payer, other): (usize, usize),
        main: &Proposal,
        lack: i64,
        gift: i64,
    ) -> Vec<(i64, PeaceItem)> {
        self.bargain_items(t, dt, v, (payer, other), main, (lack, lack + 100_000), gift)
    }

    /// Что `payer` может добавить к предложению `main` для `other` (`x:5ab320`) ценой от `least` до `cap`: землю,
    /// войну или разрыв с третьей, свадьбу, следующий договор, золото, а за мир — и присягу.
    #[allow(clippy::too_many_arguments)]
    fn bargain_items(
        &self,
        t: &SimTables,
        dt: &DiplTables,
        v: &View,
        (payer, other): (usize, usize),
        main: &Proposal,
        (least, cap): (i64, i64),
        gift: i64,
    ) -> Vec<(i64, PeaceItem)> {
        let price = |i: PeaceItem| self.item_value(t, dt, v, (payer, other), main, i, false, gift);
        let peace = matches!(main, Proposal::Peace(_));
        let mut opts: Vec<(i64, PeaceItem)> = Vec::new();
        if *main != Proposal::Trade {
            for &p in &self.kingdoms[payer].provinces {
                if self.kingdoms[payer].capital != Some(p)
                    && (self.home_of(p) == Some(other) || v.borders(p, other))
                {
                    opts.push((price(PeaceItem::Land(p)), PeaceItem::Land(p)));
                }
            }
        }
        let me = self.player;
        for x in 0..v.n {
            let boss = self.kingdoms[x].suzerain;
            if x == payer
                || x == other
                || me == Some(x)
                || !self.alive(x)
                || boss == Some(payer)
                || boss == Some(other)
                || self.at_war(x, payer)
                || !v.near(x, payer)
                || !v.near(x, other)
            {
                continue;
            }
            let tied = self.has_trade(x, payer) || self.pair_state(x, payer) != PairState::Cold;
            // напасть на третьего ради мира ИИ друг друга не просят, только игрока или по просьбе игрока
            if peace && !tied && me != Some(payer) && me != Some(other) {
                continue;
            }
            let item = if tied {
                PeaceItem::BreakWith(x)
            } else {
                PeaceItem::Attack(x)
            };
            opts.push((price(item), item));
        }
        // пару exe ищет со стороны того, кто просит: сперва его жених и наша невеста
        if !matches!(main, Proposal::Marriage | Proposal::Wedding(..))
            && !v.kin(payer, other)
            && let Some((ours, theirs)) = self.deal_pair(payer, other)
        {
            let x = self.bride_price((payer, other), (ours, theirs), gift);
            opts.push((x, PeaceItem::Marriage));
        }
        let ladder = matches!(
            main,
            Proposal::Peace(_) | Proposal::Trade | Proposal::NonAggression | Proposal::Alliance
        );
        if !ladder {
            let next = match self.pair_state(payer, other) {
                PairState::Nap => Some(PeaceItem::Alliance),
                PairState::Cold | PairState::Neutral if self.has_trade(payer, other) => {
                    Some(PeaceItem::NonAggression)
                }
                PairState::Cold | PairState::Neutral => Some(PeaceItem::Trade),
                PairState::War | PairState::Ally => None,
            };
            opts.extend(next.map(|i| (price(i), i)));
        }
        let mut gold: Option<(i64, u8)> = None;
        for tier in 0..4u8 {
            if self.gift_cost(t, payer, tier) > self.kingdoms[payer].treasury.gold {
                break;
            }
            let x = price(PeaceItem::Gold(tier));
            if x < least {
                continue;
            }
            if x > cap || gold.is_some_and(|(g, _)| x <= g) {
                break;
            }
            gold = Some((x, tier));
        }
        if let Some((x, tier)) = gold {
            opts.push((x, PeaceItem::Gold(tier)));
        }
        let lands = |k: usize| self.kingdoms[k].provinces.len() as i64;
        if peace
            && !self.is_vassal(payer)
            && !self.is_vassal(other)
            && v.near(payer, other)
            && lands(payer) <= lands(other)
        {
            opts.push((self.vassal_price(payer, other), PeaceItem::Vassal));
        }
        opts.retain(|&(x, _)| (least..=cap).contains(&x));
        opts
    }

    // -----------------------------------------------------------------------------------------
    // поступки и отношения
    // -----------------------------------------------------------------------------------------

    /// Поступок `a` перед `b` меняет их отношение на `v`, а отношения соседей — по их привязанности (`x:5a7440`):
    /// друзья `b` рады добру и помнят зло, враги `b` — наоборот. Договор (`mutual`) — дело обоих: каждому
    /// половина молвы. Обиды игрока ИИ не считает: он помнит их сам.
    pub(crate) fn pair_event(&mut self, a: usize, b: usize, v: i64, mutual: bool, deed: Deed) {
        if v == 0 || self.diplomacy.memory.warming || (self.player == Some(b) && !mutual) {
            return;
        }
        let (va, vb) = if mutual { (v - v / 2, v / 2) } else { (v, 0) };
        self.diplomacy.relations.add(a, b, v);
        self.note_deed(a, b, va, deed, None);
        self.note_deed(b, a, vb, deed, None);
        for x in self.witnesses(a, b) {
            let (da, db) = (
                self.attachment(b, x) * va / 1000,
                self.attachment(a, x) * vb / 1000,
            );
            self.diplomacy.relations.add(a, x, da);
            self.diplomacy.relations.add(b, x, db);
            self.note_deed(a, x, da, deed, Some(b));
            self.note_deed(b, x, db, deed, Some(a));
        }
    }

    /// Бесчестье `a` перед `b` (коды `0x1e…0x27`): отношение ко всем соседям обоих падает поровну.
    pub(crate) fn pair_shame(&mut self, a: usize, b: usize, amount: i64, deed: Deed) {
        if self.player == Some(b) || self.diplomacy.memory.warming {
            return;
        }
        self.diplomacy.relations.add(a, b, -amount);
        self.note_deed(a, b, -amount, deed, None);
        for x in self.witnesses(a, b) {
            self.diplomacy.relations.add(a, x, -amount);
            self.note_deed(a, x, -amount, deed, Some(b));
        }
    }

    /// Запомнить поступок игрока: держава `to` может отозваться на него письмом.
    fn note_deed(&mut self, who: usize, to: usize, v: i64, deed: Deed, about: Option<usize>) {
        if self.player != Some(who) || v == 0 || deed.key().is_none() {
            return;
        }
        let at_ms = self.tick_time_ms();
        let deeds = &mut self.diplomacy.memory.deeds;
        deeds.retain(|d| d.at_ms + DEED_TTL_MS >= at_ms);
        deeds.push(PlayerDeed {
            at_ms,
            to,
            v,
            deed,
            about,
            place: self.diplomacy.memory.place,
        });
    }

    /// Живые державы рядом с `a` или `b`.
    fn witnesses(&self, a: usize, b: usize) -> Vec<usize> {
        let (na, nb) = (self.near_kingdoms(a), self.near_kingdoms(b));
        (0..self.kingdoms.len())
            .filter(|&x| x != a && x != b && self.alive(x) && (na[x] || nb[x]))
            .collect()
    }

    /// Нападение в глазах соседей (`x:5a7440`, код 6): цена [`Self::war_cost`], гнев единоверцев, попранные
    /// договор и родство, войска, уже стоящие на чужой земле.
    pub(crate) fn rel_war_event(&mut self, dt: &DiplTables, a: usize, b: usize) {
        if self.player == Some(b) || self.diplomacy.memory.warming {
            return;
        }
        let cost = self.war_cost(dt, a, b);
        let rel = self.relation(a, b) as i64;
        let faith = |w: &SimWorld, x: usize| w.same_faith(x, b);
        let n = self.kingdoms.len();
        let mut flock: Vec<usize> = Vec::new();
        let mut wrath = 0;
        if self.same_faith(a, b) {
            wrath = rel.max(0) / 2;
            flock.extend((0..n).filter(|&x| faith(self, x)));
        } else if self.kingdoms[b].religion != ReligionState::Pagan {
            let kin = (0..n).filter(|&x| x != b && self.alive(x) && faith(self, x));
            let rels: Vec<i64> = kin.map(|x| self.relation(b, x) as i64).collect();
            wrath = (rels.iter().sum::<i64>() / (rels.len() as i64).max(1)).max(0) / 4;
            flock.extend((0..n).filter(|&x| faith(self, x) && self.relation(x, b) > 0));
        }
        let land = |p: ProvinceId| self.province(p).and_then(|x| x.owner) == Some(b);
        let inside = self.armies.of_kingdom(a).any(|x| land(x.province));
        let shame = [
            (
                self.allied(a, b),
                dt.rel_alliance_break,
                Deed::BreakAlliance,
            ),
            (
                !self.allied(a, b) && self.kin(a, b),
                dt.rel_break_marriage,
                Deed::BrokenMarriage,
            ),
            (
                !self.allied(a, b) && !self.kin(a, b) && self.has_nap(a, b),
                dt.rel_na_not_keep,
                Deed::NotKeptNap,
            ),
            (inside, dt.rel_abuse_passage, Deed::AbusePassage),
        ];
        let near = self.witnesses(a, b);
        self.pair_event(a, b, cost, false, Deed::War);
        for x in near {
            if flock.contains(&x) {
                self.diplomacy.relations.add(a, x, -wrath);
            }
        }
        for (_, amount, deed) in shame.into_iter().filter(|s| s.0) {
            self.pair_shame(a, b, amount, deed);
        }
    }

    /// Такт памяти: законные хозяева, войска на чужой земле (`RelInvadeFirst`, `RelInvadeLong`), идущие бои.
    pub(crate) fn dipl_memory_tick(&mut self, dt: &DiplTables) {
        let now = self.tick_time_ms();
        self.dipl_homes();
        let fights: Vec<_> = (self.armies.battles.values())
            .filter_map(|b| Some(pair(b.attacker_kingdom?, b.defender_kingdom?)))
            .collect();
        for p in fights {
            self.diplomacy.memory.last_battle.insert(p, now);
        }
        let m = &mut self.diplomacy.memory;
        m.bonus.values_mut().for_each(|v| *v -= 3);
        m.bonus.retain(|_, v| *v > 0);
        let step = self.clock.tick_ms;
        let mut inside = std::collections::BTreeMap::new();
        let mut hurt = Vec::new();
        for a in self.armies.armies.values() {
            let host = self.province(a.province).and_then(|p| p.owner);
            let (Some(k), Some(host)) = (a.owner, host) else {
                continue;
            };
            if a.at_sea || self.lets_pass(host, k) {
                continue;
            }
            let was = self.diplomacy.memory.invaders.get(&a.id);
            let since = was.filter(|w| w.0 == a.province).map_or(now, |w| w.1);
            inside.insert(a.id, (a.province, since));
            let stay = now - since;
            let passed = |every: u64| stay / every != stay.saturating_sub(step) / every;
            if stay >= dt.invade_ms.0 && stay < dt.invade_ms.0 + step {
                hurt.push((k, host, dt.rel_invade.0));
            } else if !self.at_war(k, host) && passed(dt.invade_ms.1) {
                hurt.push((k, host, dt.rel_invade.1));
            }
        }
        self.diplomacy.memory.invaders = inside;
        for (k, host, v) in hurt {
            self.pair_event(k, host, -v, false, Deed::Invade);
        }
    }

    /// Начался бой двух держав: `RelAttack` / `RelHarass` / `RelSiege`, и место, где игрок это сделал.
    pub(crate) fn dipl_battle_started(&mut self, t: &SimTables, b: &Battle) {
        let (Some(a), Some(d)) = (b.attacker_kingdom, b.defender_kingdom) else {
            return;
        };
        if a == d {
            return;
        }
        let dt = DiplTables::from_sim(t);
        let (v, deed) = match b.kind {
            BattleKind::Siege | BattleKind::TownAssault => (dt.rel_siege, Deed::Besiege),
            BattleKind::Plunder => (dt.rel_harass, Deed::Plunder),
            _ => (dt.rel_attack, Deed::Fight),
        };
        self.diplomacy.memory.place = Some(b.province);
        self.pair_event(a, d, -v, false, deed);
        self.diplomacy.memory.place = None;
    }

    /// Армия третьей державы вступила в бой (`x:5a7440`, код 1 → 2): союзник одной стороны и враг другой вступился
    /// за союзника — `RelDefend`.
    pub(crate) fn dipl_battle_joined(&mut self, t: &SimTables, battle: u32, k: usize) {
        let Some(b) = self.armies.battles.get(&battle) else {
            return;
        };
        let (Some(a), Some(d)) = (b.attacker_kingdom, b.defender_kingdom) else {
            return;
        };
        if k == a || k == d {
            return;
        }
        for (friend, foe) in [(a, d), (d, a)] {
            if self.allied(friend, k) && self.at_war(foe, k) {
                let v = DiplTables::from_sim(t).rel_defend;
                self.pair_event(k, friend, v, false, Deed::DefendAlly);
                return;
            }
        }
    }

    /// Бой кончен (`x:572220`): победителю в счёт войны — боевой опыт его стороны / 250: по очку за убитого,
    /// прибавки за знатных, `ExperienceBattle` 300 за победу, нападавшему ещё за осаду 200 или штурм 500; и сверх
    /// того 10 — за город.
    pub(crate) fn dipl_battle_ended(&mut self, t: &SimTables, b: &Battle, winner: Side) {
        let spoils = self.combat.spoils.take().filter(|s| s.0 == b.id);
        let (Some(a), Some(d)) = (b.attacker_kingdom, b.defender_kingdom) else {
            return;
        };
        let xp = &t.battle.xp;
        let town = winner == Side::Attacker;
        let (win, storm) = match (winner, b.kind) {
            (Side::Defender, _) => (d, 0),
            (_, BattleKind::Siege) => (a, xp.siege),
            (_, BattleKind::TownAssault) => (a, xp.assault),
            _ => (a, 0),
        };
        let town = town && matches!(b.kind, BattleKind::Siege | BattleKind::TownAssault);
        let killed = spoils.map_or(0, |s| s.1[(winner == Side::Defender) as usize]);
        let points = ((killed + xp.battle + storm) / 250) as i64 + if town { 10 } else { 0 };
        let i = (win == a.max(d)) as usize;
        self.diplomacy.memory.score.entry(pair(a, d)).or_default()[i] += points;
    }

    /// Каким тоном `a` говорит с игроком `me` (`x:5a6ad0`, пороги `[default]` из `personalities.in2`): сильный по
    /// войскам и крепостям — свысока, слабый — робко; дружба сглаживает.
    pub fn dipl_tone(&self, t: &SimTables, a: usize, me: usize) -> Tone {
        let v = self.ai_view(t);
        let mut r = self.army_ratio(&v, a, me) * self.castle_ratio(&v, a, me) / 100;
        let rel = self.relation(a, me) as i64 / 100;
        if r > 100 && rel > 0 {
            r += (100 - r) * rel / 10;
        }
        match r {
            ..75 => Tone::Weak,
            75..125 => Tone::Normal,
            _ => Tone::Strong,
        }
    }
}
