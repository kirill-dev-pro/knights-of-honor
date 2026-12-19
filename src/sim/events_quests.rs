//! 13 квест-событий `questinfo.ini`: готовность (кто, где, условия), кнопки свитка и их эффекты, ход
//! заданий `CQuest` и их итоги.
//!
//! Условия и эффекты взяты из RU-текстов свитков 1.05 (`Texts/quests/event_*.ini`,
//! `Texts/_DEV_/quest_*.ini`: описание каждой кнопки — `button_descN`) и из `questinfo.ini` (цены).
//! Ветки `CanStart` в exe, кроме общей проверки таймера, не разобраны (exe-notes §7), поэтому выбор
//! «кто и где» — по смыслу текста и помечен флагами (сводка — `docs/EVENTS.md`):
//!
//! * `EVENT_AFFORD` — комментарий `questinfo.ini`: «золото/благочестие игрока проверяются в начале» —
//!   событие с платной главной кнопкой не стартует, если её не оплатить (чума, мятеж, голод, приданое);
//! * `EVENT_REL` — какое `Rel*` стоит за `<REL>` (см. [`super::events::RelConst`]);
//! * `EVENT_FAMILY_STUB` — принцы и принцессы из стартовых семей `kings.json` (династии нет до Q10);
//! * `MINORITY_CLAIM` — «бывшая наша» = когда-то принадлежала игроку или той же культуры, что держава игрока;
//! * `REVOLT_INDEPENDENCE` — независимость = провинция уходит к безземельной державе (своя столица — первой);
//! * `KILLKING_AUTO` — до шпионских миссий Q13 шпион задания сам покушается в середине срока, шанс 50 %;
//! * `STOPTRADE_ASSASSIN` — месть за отказ: покушение через 2 мин, шанс 30 %;
//! * `RELIGIONWAR_DONEGOLD` — вторая выплата = 2 × первая; `KILLKING_MOREGOLD` — торг = 2 × цена, согласие 50 %;
//! * `FAMINE_EFFECT` — голод вдвое урезает склады еды; «достаточно быстро» = в первые `init_time` (1 мин).

use super::court::KnightId;
use super::events::{
    ActiveEvent, Assassination, ChoiceResult, EventEngine, EventError, EventKind, EventTables,
    JournalWhat, Outcome, Phase,
};
use super::events_rel::Pact;
use super::happiness::{DynastyEvent, RebelArmy};
use super::power::{KP_MAX, KP_MIN};
use super::rng::SimRng;
use super::tables::{Faith, Profession, SimTables};
use super::world::{SimEvent, SimWorld};

/// «Изгнанный рыцарь» — прославленный полководец: звёзды (`EXILED_STARS`).
pub const EXILED_STARS: u8 = 2;
/// Монах «Грааля» — клирик (`GRAIL_MONK_STARS`).
pub const GRAIL_MONK_STARS: u8 = 2;
/// Шпион «Убийства короля» — «опытный» (`KILLKING_SPY_STARS`).
pub const KILLKING_SPY_STARS: u8 = 2;
/// `KILLKING_AUTO`: шанс покушения шпиона задания, %.
pub const KILLKING_CHANCE_PCT: i64 = 50;
/// `STOPTRADE_ASSASSIN`: через сколько и с каким шансом мстят за отказ.
pub const STOPTRADE_ASSASSIN_MS: u64 = 2 * 60_000;
pub const STOPTRADE_ASSASSIN_PCT: i64 = 30;
/// `REVOLT_RISK_MIN`: мятеж предлагают в провинции с риском не ниже, %.
pub const REVOLT_RISK_MIN: i64 = 1;
/// Повстанцы «Мятежа» (`REVOLT_SQUADS`).
pub const REVOLT_SQUADS: u32 = 3;

// ---------------------------------------------------------------------------------------------
// запросы к миру
// ---------------------------------------------------------------------------------------------

pub(super) fn alive(w: &SimWorld, k: usize) -> bool {
    !w.kingdoms[k].provinces.is_empty()
}

pub(super) fn faith(w: &SimWorld, k: usize) -> Faith {
    w.kingdoms[k].religion.faith()
}

pub(super) fn christian(f: Faith) -> bool {
    matches!(f, Faith::Catholic | Faith::Orthodox)
}

/// Вера для «Религиозной войны»: в текстах только `religion0` = Ислам и `religion1` = Христианство
/// (`quest_misc.ini`), католики и православные — одна сторона, язычники не участвуют
/// (`RELIGIONWAR_GROUPS`).
pub fn faith_group(f: Faith) -> Option<u8> {
    match f {
        Faith::Muslim => Some(0),
        Faith::Catholic | Faith::Orthodox => Some(1),
        Faith::Pagan => None,
    }
}

/// Противники державы по войнам.
pub(super) fn enemies(w: &SimWorld, k: usize) -> Vec<usize> {
    w.wars
        .iter()
        .filter_map(|&(a, b)| {
            if a == k {
                Some(b)
            } else if b == k {
                Some(a)
            } else {
                None
            }
        })
        .collect()
}

fn trading(w: &SimWorld, a: usize, b: usize) -> bool {
    w.trade_agreements.contains(&(a.min(b), a.max(b)))
}

fn trade_partners(w: &SimWorld, k: usize) -> Vec<usize> {
    w.trade_agreements
        .iter()
        .filter_map(|&(a, b)| {
            if a == k {
                Some(b)
            } else if b == k {
                Some(a)
            } else {
                None
            }
        })
        .collect()
}

fn owner(w: &SimWorld, id: u16) -> Option<usize> {
    w.province(id as _).and_then(|p| p.owner)
}

/// Провинции державы без столицы (их отдают в приданое, в обмен на помощь и т. п.).
fn non_capital(w: &SimWorld, k: usize) -> Vec<u16> {
    let kd = &w.kingdoms[k];
    kd.provinces
        .iter()
        .filter(|&&id| Some(id) != kd.capital)
        .map(|&id| id as u16)
        .collect()
}

fn court_full(w: &SimWorld, k: usize) -> bool {
    w.kingdoms[k].court.is_full()
}

fn pick<T: Clone>(rng: &mut SimRng, v: &[T]) -> Option<T> {
    (!v.is_empty()).then(|| v[rng.below(v.len() as u64) as usize].clone())
}

/// Передать провинцию (завоевание без боя: ностальгия и лоялисты — как у `conquer`).
fn transfer(t: &SimTables, w: &mut SimWorld, id: u16, to: usize) -> bool {
    w.conquer(t, id as _, to).is_ok()
}

/// Рыцарь в подарок (изгнанник, монах, шпион): найм без платы — казна пополняется на цену найма.
fn gift_knight(
    t: &SimTables,
    w: &mut SimWorld,
    k: usize,
    prof: Profession,
    stars: u8,
) -> Option<KnightId> {
    if court_full(w, k) {
        return None;
    }
    let cost = super::court::hire_cost(t, prof);
    w.kingdoms[k].treasury.gold += cost;
    match w.hire(t, k, prof, stars) {
        Ok(id) => Some(id),
        Err(_) => {
            w.kingdoms[k].treasury.gold -= cost;
            None
        }
    }
}

fn has_knight(w: &SimWorld, k: usize, id: Option<KnightId>) -> bool {
    id.is_some_and(|id| w.kingdoms[k].court.get(id).is_some())
}

fn drop_knight(t: &SimTables, w: &mut SimWorld, k: usize, id: Option<KnightId>) {
    if let Some(id) = id {
        let _ = w.dismiss(t, k, id);
    }
}

/// Сила державы ±n (действия `KPD*` и награды событий).
pub(super) fn add_power(t: &SimTables, w: &mut SimWorld, k: usize, delta: i64) {
    let kd = &mut w.kingdoms[k];
    kd.power = (kd.power + delta).clamp(KP_MIN, KP_MAX);
    w.refresh(t);
}

fn spend(w: &mut SimWorld, k: usize, gold: i64, piety: i64) -> bool {
    w.kingdoms[k].treasury.try_spend(gold, piety, 0)
}

impl EventEngine {
    pub(super) fn war(&mut self, t: &SimTables, w: &mut SimWorld, a: usize, b: usize) {
        if a != b && !w.at_war(a, b) && alive(w, a) && alive(w, b) {
            w.declare_war(t, a, b);
            w.diplomacy.relations.set_pact(a, b, None);
            self.war_dirty = true;
        }
    }

    pub(super) fn peace(&mut self, t: &SimTables, w: &mut SimWorld, a: usize, b: usize) {
        if w.at_war(a, b) {
            w.make_peace(t, a, b);
            self.war_dirty = true;
        }
    }

    fn break_trade(&mut self, t: &SimTables, w: &mut SimWorld, a: usize, b: usize) {
        w.trade_agreements.remove(&(a.min(b), a.max(b)));
        w.kingdoms[a].routes.retain(|r| r.partner != b);
        w.kingdoms[b].routes.retain(|r| r.partner != a);
        w.refresh(t);
    }

    fn rel_all(&mut self, w: &mut SimWorld, k: usize, f: impl Fn(Faith) -> bool, delta: i64) {
        for j in 0..w.kingdoms.len() {
            if j != k && alive(w, j) && f(faith(w, j)) {
                w.diplomacy.relations.add(k, j, delta);
            }
        }
    }

    fn spouses(&self, rng: &mut SimRng, p: usize, k: usize, variant: u8) -> Vec<String> {
        let (a, b) = if variant == 0 {
            (&self.family[p].princes, &self.family[k].princesses)
        } else {
            (&self.family[p].princesses, &self.family[k].princes)
        };
        vec![
            pick(rng, a).unwrap_or_default(),
            pick(rng, b).unwrap_or_default(),
        ]
    }

    /// Пары детей для брака: 0 — наш принц и их принцесса, 1 — наша принцесса и их принц.
    fn marriage_variants(&self, p: usize, k: usize) -> Vec<u8> {
        let (o, f) = (&self.family[p], &self.family[k]);
        let mut v = Vec::new();
        if !o.princes.is_empty() && !f.princesses.is_empty() {
            v.push(0);
        }
        if !o.princesses.is_empty() && !f.princes.is_empty() {
            v.push(1);
        }
        v
    }

    // -----------------------------------------------------------------------------------------
    // готовность (`CanStart`) и параметры свитка
    // -----------------------------------------------------------------------------------------

    /// Кандидат события игроку или `None`, если сейчас не к кому/не к чему.
    pub(super) fn prepare(
        &mut self,
        kind: EventKind,
        _t: &SimTables,
        et: &EventTables,
        w: &mut SimWorld,
        rng: &mut SimRng,
        at: u64,
    ) -> Option<ActiveEvent> {
        let p = w.player?;
        if !alive(w, p) {
            return None;
        }
        let q = et.quest(kind);
        let kd = &w.kingdoms[p];
        let (gold, piety) = (kd.treasury.gold, kd.treasury.piety);
        let g = q.gold_for(gold, kd.balance.total);
        let pi = q.piety_for(piety, kd.piety.total);
        let rel = &et.rel;
        let nk = w.kingdoms.len();
        let mut ev = ActiveEvent::blank(kind, p, at);
        ev.gold = g;
        ev.piety = pi;
        match kind {
            EventKind::Plague => {
                if gold < g {
                    return None;
                }
                let partners: Vec<usize> = trade_partners(w, p)
                    .into_iter()
                    .filter(|&k| alive(w, k))
                    .collect();
                ev.other = Some(pick(rng, &partners)?);
                ev.rel = rel.gold_help;
            }
            EventKind::Marriage => {
                let mut c = Vec::new();
                for k in 0..nk {
                    if k == p || !alive(w, k) || w.at_war(p, k) {
                        continue;
                    }
                    for v in self.marriage_variants(p, k) {
                        // m2f платит компенсацию — без денег остаётся только f2m
                        if v == 1 || gold >= g {
                            c.push((k, v));
                        }
                    }
                }
                let (k, v) = pick(rng, &c)?;
                ev.other = Some(k);
                ev.variant = v;
                ev.names = self.spouses(rng, p, k, v);
                ev.rel = rel.dishonor_marriage;
                ev.rel2 = rel.gold_help;
            }
            EventKind::LosingWar => {
                let mut c = Vec::new();
                for &(a, b) in &w.wars {
                    for (k, e) in [(a, b), (b, a)] {
                        if k == p || e == p || w.at_war(p, k) {
                            continue;
                        }
                        let (pk, pe) =
                            (w.kingdoms[k].provinces.len(), w.kingdoms[e].provinces.len());
                        if pk >= 2 && pe >= 2 * pk {
                            c.push((k, e));
                        }
                    }
                }
                let (k, e) = pick(rng, &c)?;
                ev.other = Some(k);
                ev.enemy = Some(e);
                ev.realm = Some(pick(rng, &non_capital(w, k))?);
                ev.rel = rel.join_war;
            }
            EventKind::GetRealm => {
                let mut c = Vec::new();
                for k in 0..nk {
                    if k == p || !alive(w, k) || w.at_war(p, k) {
                        continue;
                    }
                    for e in enemies(w, k) {
                        if e != p && w.kingdoms[e].provinces.len() >= 2 {
                            c.push((k, e));
                        }
                    }
                }
                let (k, e) = pick(rng, &c)?;
                ev.other = Some(k);
                ev.enemy = Some(e);
                ev.realm = Some(pick(rng, &non_capital(w, e))?);
                ev.rel = rel.dishonor;
                ev.rel2 = rel.honor;
            }
            EventKind::ExiledKnight => {
                let foes: Vec<usize> = enemies(w, p)
                    .into_iter()
                    .filter(|&e| w.kingdoms[e].provinces.len() >= 2)
                    .collect();
                let pool: Vec<usize> = if foes.is_empty() {
                    (0..nk)
                        .filter(|&k| k != p && w.kingdoms[k].provinces.len() >= 2)
                        .collect()
                } else {
                    foes
                };
                let e = pick(rng, &pool)?;
                ev.enemy = Some(e);
                ev.realm = Some(pick(rng, &non_capital(w, e))?);
                ev.rel = rel.capture;
            }
            EventKind::Dowry => {
                if gold < g || piety < pi {
                    return None;
                }
                let mut c = Vec::new();
                for k in 0..nk {
                    if k == p || w.at_war(p, k) || w.kingdoms[k].provinces.len() < 3 {
                        continue;
                    }
                    let foes: Vec<usize> = enemies(w, k).into_iter().filter(|&e| e != p).collect();
                    if foes.is_empty() {
                        continue;
                    }
                    for v in self.marriage_variants(p, k) {
                        c.push((k, v));
                    }
                }
                let (k, v) = pick(rng, &c)?;
                let mut land = non_capital(w, k);
                let n = (w.kingdoms[k].provinces.len() / 3).max(1);
                // треть страны: детерминированно — по порядку id после перемешивания потоком проверки
                for i in (1..land.len()).rev() {
                    land.swap(i, rng.below(i as u64 + 1) as usize);
                }
                land.truncate(n);
                land.sort_unstable();
                ev.other = Some(k);
                ev.variant = v;
                ev.names = self.spouses(rng, p, k, v);
                ev.realms = land;
                ev.enemies = enemies(w, k).into_iter().filter(|&e| e != p).collect();
                ev.rel = rel.marriage;
                ev.rel2 = rel.break_marriage;
            }
            EventKind::KillKing => {
                let mut c = Vec::new();
                for s in 0..nk {
                    if s == p || !alive(w, s) || w.at_war(p, s) {
                        continue;
                    }
                    for kk in 0..nk {
                        if kk == p || kk == s || !alive(w, kk) {
                            continue;
                        }
                        if self.family.get(kk).is_some_and(|f| f.king.is_some()) {
                            c.push((s, kk));
                        }
                    }
                }
                let (s, kk) = pick(rng, &c)?;
                ev.other = Some(s);
                ev.enemy = Some(kk);
                ev.gold2 = g * 2;
                ev.names = vec![
                    self.family[kk].king.clone().unwrap_or_default(),
                    pick(rng, &self.family[s].princes).unwrap_or_default(),
                    pick(rng, &self.family[kk].princesses).unwrap_or_default(),
                ];
                ev.rel = rel.honor;
                ev.rel2 = rel.dishonor;
            }
            EventKind::MinorityPay => {
                let culture = w.kingdoms[p].culture;
                let c: Vec<(u16, usize)> = w
                    .provinces
                    .iter()
                    .filter_map(|pr| {
                        let k = pr.owner?;
                        let ours = self.held_by_player.contains(&(pr.id as u16))
                            || (culture.is_some() && pr.culture == culture);
                        (k != p && ours).then_some((pr.id as u16, k))
                    })
                    .collect();
                let (r, k) = pick(rng, &c)?;
                ev.realm = Some(r);
                ev.other = Some(k);
            }
            EventKind::Revolt => {
                if gold < g {
                    return None;
                }
                let c: Vec<(u16, usize)> = w
                    .provinces
                    .iter()
                    .filter_map(|pr| {
                        let k = pr.owner?;
                        let kd = &w.kingdoms[k];
                        (k != p
                            && kd.provinces.len() >= 2
                            && kd.capital != Some(pr.id)
                            && pr.risk >= REVOLT_RISK_MIN)
                            .then_some((pr.id as u16, k))
                    })
                    .collect();
                let (r, k) = pick(rng, &c)?;
                ev.realm = Some(r);
                ev.other = Some(k);
                ev.rel = rel.peace;
            }
            EventKind::Grail => {
                if !christian(faith(w, p)) {
                    return None;
                }
                let c: Vec<usize> = (0..nk)
                    .filter(|&k| k != p && alive(w, k) && faith(w, k) == Faith::Pagan)
                    .collect();
                ev.other = Some(pick(rng, &c)?);
                ev.variant = rng.below(5) as u8;
                ev.rel = rel.honor;
            }
            EventKind::ReligionWar => {
                let pf = faith_group(faith(w, p))?;
                let mut c = Vec::new();
                for k in 0..nk {
                    let kf = faith_group(faith(w, k));
                    if k == p || !alive(w, k) || kf.is_none() || kf == Some(pf) || w.at_war(p, k) {
                        continue;
                    }
                    let foes: Vec<usize> = enemies(w, k)
                        .into_iter()
                        .filter(|&e| e != p && alive(w, e) && faith_group(faith(w, e)) == Some(pf))
                        .collect();
                    if foes.len() >= 2 {
                        for e in foes {
                            if !w.at_war(p, e) {
                                c.push((k, e));
                            }
                        }
                    }
                }
                let (k, e) = pick(rng, &c)?;
                ev.other = Some(k);
                ev.enemy = Some(e);
                ev.gold2 = 2 * g;
                ev.rel = rel.honor;
                ev.rel2 = rel.honor;
            }
            EventKind::Famine => {
                if gold < g {
                    return None;
                }
                ev.phase = Phase::Running;
                ev.variant = rng.below(4) as u8;
            }
            EventKind::StopTrade => {
                let mut c = Vec::new();
                for k in 0..nk {
                    if k == p || !alive(w, k) || w.at_war(p, k) {
                        continue;
                    }
                    let foes: Vec<usize> = enemies(w, k)
                        .into_iter()
                        .filter(|&e| e != p && trading(w, p, e))
                        .collect();
                    if !foes.is_empty() {
                        c.push((k, foes));
                    }
                }
                let (k, foes) = pick(rng, &c)?;
                ev.other = Some(k);
                ev.enemies = foes;
                ev.rel = rel.trade_break;
                ev.rel2 = rel.trade_sign;
            }
            EventKind::UniteRegion | EventKind::DiplomacyShift => return None,
        }
        Some(ev)
    }

    /// Отладка и кадры smoke (`Shift+E` / `Shift+U` в игре): предложить игроку событие `kind` сейчас,
    /// минуя бросок, паузы и `CanStart`. Не готово по условиям — «мешок» из первых подходящих держав (текст
    /// и кнопки свитка всё равно проверяемы). У воссоединения `variant` — номер `unite_*.ini`, а держава —
    /// игрок, если он в `calc_for_kingdoms`, иначе первая живая оттуда (принять — переименовать её).
    pub fn debug_offer(
        &mut self,
        t: &SimTables,
        et: &EventTables,
        w: &mut SimWorld,
        kind: EventKind,
        variant: usize,
    ) -> Option<u32> {
        let p = w.player?;
        let at = w.clock.game_ms;
        let mut rng = super::events::events_rng(self.seed ^ 0xDEB6_0000, self.next_id as u64);
        let mut ev = if kind == EventKind::UniteRegion {
            let ui = variant % et.unite.len();
            let def = &et.unite[ui];
            let mut ev = ActiveEvent::blank(kind, p, at);
            let cands: Vec<usize> = def
                .calc_for
                .iter()
                .filter_map(|n| self.find_kingdom(w, n))
                .filter(|&k| alive(w, k))
                .collect();
            let k = if cands.contains(&p) {
                p
            } else {
                cands.first().copied().unwrap_or(p)
            };
            ev.unite = Some(ui);
            ev.other = Some(k);
            ev.gold = def.add_gold;
            ev.piety = def.add_piety;
            ev.names = vec![self.display_key(w, k).to_owned()];
            ev.realms = def
                .join_realms
                .iter()
                .filter_map(|r| w.province_by_key(r).map(|p| p.id as u16))
                .collect();
            ev
        } else if let Some(ev) = self.prepare(kind, t, et, w, &mut rng, at) {
            ev
        } else {
            let alive_k: Vec<usize> = (0..w.kingdoms.len())
                .filter(|&k| k != p && w.kingdoms[k].provinces.len() >= 2)
                .collect();
            let other = *alive_k.get(variant % alive_k.len().max(1))?;
            let enemy = *alive_k.iter().find(|&&k| k != other)?;
            let q = et.quest(kind);
            let kd = &w.kingdoms[p];
            let mut ev = ActiveEvent::blank(kind, p, at);
            ev.gold = q.gold_for(kd.treasury.gold, kd.balance.total);
            ev.piety = q.piety_for(kd.treasury.piety, kd.piety.total);
            ev.gold2 = 2 * ev.gold;
            ev.other = Some(other);
            ev.enemy = Some(enemy);
            ev.realm = non_capital(w, enemy).first().copied();
            ev.realms = non_capital(w, other).into_iter().take(2).collect();
            ev.enemies = vec![enemy];
            ev.rel = et.rel.honor;
            ev.rel2 = et.rel.gold_help;
            ev.variant = (variant % 2) as u8;
            if kind == EventKind::Famine {
                ev.phase = Phase::Running;
            }
            let fam = |k: usize| self.family.get(k).cloned().unwrap_or_default();
            ev.names = match kind {
                EventKind::KillKing => vec![
                    fam(enemy).king.unwrap_or_default(),
                    fam(other).princes.first().cloned().unwrap_or_default(),
                    fam(enemy).princesses.first().cloned().unwrap_or_default(),
                ],
                EventKind::Marriage | EventKind::Dowry => vec![
                    fam(p).princes.first().cloned().unwrap_or_default(),
                    fam(other).princesses.first().cloned().unwrap_or_default(),
                ],
                _ => Vec::new(),
            };
            ev
        };
        ev.id = self.alloc_id();
        ev.started_ms = at;
        ev.debug = true;
        let q = et.quest(kind);
        ev.deadline_ms = at
            + match ev.phase {
                Phase::Running => q.running_ms,
                Phase::Offer => q.init_ms.max(60_000),
                Phase::Notice(_) => super::events::NOTICE_TTL_MS,
            };
        self.log(at, &ev, JournalWhat::Offered);
        let id = ev.id;
        self.active.push(ev);
        Some(id)
    }

    // -----------------------------------------------------------------------------------------
    // кнопки
    // -----------------------------------------------------------------------------------------

    /// Почему кнопка сейчас недоступна (`None` — можно жать).
    pub fn button_disabled(
        &self,
        _t: &SimTables,
        et: &EventTables,
        w: &SimWorld,
        ev: &ActiveEvent,
        button: u8,
    ) -> Option<&'static str> {
        let p = ev.kingdom;
        let tr = &w.kingdoms[p].treasury;
        let no_gold = tr.gold < ev.gold;
        let no_piety = tr.piety < ev.piety;
        use EventKind as K;
        match (ev.kind, ev.phase, button) {
            (K::Plague, Phase::Offer, 0) if no_gold => Some("не хватает золота"),
            (K::Marriage, Phase::Offer, 0) if ev.variant == 0 && no_gold => {
                Some("не хватает золота")
            }
            (K::Dowry, Phase::Offer, 1) if no_gold || no_piety => {
                Some("не хватает золота или благочестия")
            }
            (K::Revolt, Phase::Offer, 0) if no_gold => Some("не хватает золота"),
            (K::Revolt, Phase::Offer, 1) if no_piety => Some("не хватает благочестия"),
            (K::Famine, Phase::Running, 0) if no_gold => Some("не хватает золота"),
            (K::Famine, Phase::Running, 1) if no_piety => Some("не хватает благочестия"),
            (K::ExiledKnight | K::Grail, Phase::Offer, 0) if court_full(w, p) => {
                Some("при дворе нет места")
            }
            (K::GetRealm, Phase::Running, 0) if ev.realm.and_then(|r| owner(w, r)) != Some(p) => {
                Some("провинция ещё не ваша")
            }
            (K::UniteRegion, Phase::Offer, 0) if !self.unite_still_ready(et, w, ev) => {
                Some("условия воссоединения больше не выполнены")
            }
            _ => None,
        }
    }

    /// Номер кнопки «Повременить» / «Закрыть» стадии (свиток уходит, событие ждёт).
    pub fn defer_button(ev: &ActiveEvent) -> Option<u8> {
        use EventKind as K;
        match (ev.kind, ev.phase) {
            (K::GetRealm | K::Grail | K::ReligionWar, Phase::Offer) => Some(1),
            (K::ExiledKnight | K::KillKing, Phase::Offer) => Some(2),
            (K::GetRealm, Phase::Running) => Some(1),
            (K::Famine, Phase::Running) => Some(2),
            (_, Phase::Running) => Some(0),
            _ => None,
        }
    }

    /// Число кнопок стадии (по текстам 1.05).
    pub fn button_count(ev: &ActiveEvent) -> u8 {
        use EventKind as K;
        match (ev.kind, ev.phase) {
            (_, Phase::Notice(_)) => 1,
            (K::Marriage, Phase::Offer) => {
                if ev.variant == 0 {
                    3
                } else {
                    2
                }
            }
            (K::Dowry | K::Revolt | K::ExiledKnight | K::KillKing, Phase::Offer) => 3,
            (K::Famine, Phase::Running) => 3,
            (K::GetRealm, Phase::Running) => 2,
            (_, Phase::Running) => 1,
            _ => 2,
        }
    }

    // -----------------------------------------------------------------------------------------
    // выбор
    // -----------------------------------------------------------------------------------------

    pub(super) fn apply_choice(
        &mut self,
        t: &SimTables,
        et: &EventTables,
        w: &mut SimWorld,
        pos: usize,
        button: u8,
        now: u64,
    ) -> Result<ChoiceResult, EventError> {
        let ev = self.active[pos].clone();
        if button >= Self::button_count(&ev) {
            return Err(EventError::BadButton);
        }
        if Self::defer_button(&ev) == Some(button) {
            return Ok(ChoiceResult::Deferred);
        }
        let p = ev.kingdom;
        let k = ev.other.unwrap_or(p);
        let q = et.quest(ev.kind);
        use EventKind as K;
        // события с одним выбором: эффект и уход свитка
        let done = |s: &mut Self| -> Result<ChoiceResult, EventError> {
            s.active.retain(|e| e.id != ev.id);
            Ok(ChoiceResult::Done)
        };
        let run = |s: &mut Self, ev2: ActiveEvent| -> Result<ChoiceResult, EventError> {
            if let Some(e) = s.active.iter_mut().find(|e| e.id == ev2.id) {
                *e = ev2;
                e.phase = Phase::Running;
                e.deadline_ms = now + q.running_ms;
                e.seen = true;
            }
            Ok(ChoiceResult::Running)
        };
        match (ev.kind, ev.phase) {
            (K::Plague, Phase::Offer) => {
                if button == 0 {
                    spend(w, p, ev.gold, 0);
                    w.diplomacy.relations.add(p, k, ev.rel);
                } else {
                    self.break_trade(t, w, p, k);
                }
                done(self)
            }
            (K::Marriage, Phase::Offer) => {
                match (ev.variant, button) {
                    (0, 0) => {
                        spend(w, p, ev.gold, 0);
                        w.diplomacy.relations.add(p, k, ev.rel2);
                    }
                    (1, 0) => {
                        let paid = ev.gold.min(w.kingdoms[k].treasury.gold.max(0));
                        w.kingdoms[k].treasury.gold -= paid;
                        w.kingdoms[p].treasury.gold += ev.gold;
                        w.diplomacy.relations.add(p, k, -ev.rel);
                    }
                    (_, 1) => self.wedding(t, et, w, p, k),
                    _ => {
                        w.diplomacy.relations.add(p, k, -ev.rel);
                    }
                }
                done(self)
            }
            (K::LosingWar, Phase::Offer) => {
                if button == 0 {
                    if let Some(r) = ev.realm
                        && owner(w, r) == Some(k)
                    {
                        transfer(t, w, r, p);
                    }
                    w.diplomacy.relations.add(p, k, ev.rel);
                    if let Some(e) = ev.enemy {
                        self.war(t, w, p, e);
                    }
                } else {
                    w.diplomacy.relations.add(p, k, -ev.rel);
                }
                done(self)
            }
            (K::Dowry, Phase::Offer) => {
                match button {
                    0 | 1 => {
                        if button == 1 {
                            spend(w, p, ev.gold, ev.piety);
                        }
                        self.wedding(t, et, w, p, k);
                        for &r in &ev.realms {
                            if owner(w, r) == Some(k) {
                                transfer(t, w, r, p);
                            }
                        }
                        let foes: Vec<usize> = ev
                            .enemies
                            .iter()
                            .copied()
                            .filter(|&e| alive(w, e))
                            .collect();
                        let calm = if button == 1 { foes.len() * 2 / 3 } else { 0 };
                        for (i, &e) in foes.iter().enumerate() {
                            if i < calm {
                                self.peace(t, w, k, e);
                            } else {
                                self.war(t, w, p, e);
                            }
                        }
                    }
                    _ => {
                        w.diplomacy.relations.add(p, k, -ev.rel2);
                        self.war(t, w, p, k);
                    }
                }
                done(self)
            }
            (K::MinorityPay, Phase::Offer) => {
                if button == 0 {
                    w.kingdoms[p].treasury.gold += ev.gold;
                    self.war(t, w, p, k);
                } else {
                    add_power(t, w, p, -1);
                    if let Some(r) = ev.realm {
                        self.held_by_player.remove(&r);
                    }
                }
                done(self)
            }
            (K::Revolt, Phase::Offer) => {
                let r = ev.realm.unwrap_or(0);
                match button {
                    0 => {
                        spend(w, p, ev.gold, 0);
                        self.raise_rebels(w, r, k);
                    }
                    1 => {
                        spend(w, p, 0, ev.piety);
                        if !self.independence(t, w, r, p, ev.rel) {
                            self.raise_rebels(w, r, k);
                        }
                    }
                    _ => add_power(t, w, p, -1),
                }
                w.refresh(t);
                done(self)
            }
            (K::StopTrade, Phase::Offer) => {
                if button == 0 {
                    for &e in &ev.enemies {
                        self.break_trade(t, w, p, e);
                    }
                    if w.sign_trade_agreement(t, p, k).is_ok() {
                        w.diplomacy.relations.set_double_trade(p, k);
                    }
                    w.diplomacy.relations.add(p, k, ev.rel2);
                } else {
                    w.diplomacy.relations.add(p, k, -ev.rel);
                    self.assassinations.push(Assassination {
                        at_ms: now + STOPTRADE_ASSASSIN_MS,
                        by: k,
                        target: p,
                        chance: STOPTRADE_ASSASSIN_PCT,
                        quest: None,
                    });
                }
                done(self)
            }
            // задания: предложение
            (K::GetRealm, Phase::Offer) => run(self, ev),
            (K::ExiledKnight, Phase::Offer) => {
                if button == 0 {
                    let mut ev2 = ev.clone();
                    ev2.knight = gift_knight(t, w, p, Profession::Marshal, EXILED_STARS);
                    if ev2.knight.is_none() {
                        return Err(EventError::Disabled("при дворе нет места"));
                    }
                    run(self, ev2)
                } else {
                    if let Some(e) = ev.enemy {
                        w.diplomacy.relations.add(p, e, ev.rel);
                    }
                    add_power(t, w, p, -1);
                    self.active.retain(|e| e.id != ev.id);
                    self.notice(&ev, Outcome::Cancel, now);
                    self.log(now, &ev, JournalWhat::Finished(Outcome::Cancel));
                    Ok(ChoiceResult::Done)
                }
            }
            (K::KillKing, Phase::Offer) => {
                let mut ev2 = ev.clone();
                if button == 1 {
                    // торг: заказчик соглашается на двойную цену с шансом 50 % (`KILLKING_MOREGOLD`)
                    let mut rng = super::events::events_rng(self.seed, 0x4B49_4C4C ^ ev.id as u64);
                    if !rng.chance_pct(50) {
                        self.active.retain(|e| e.id != ev.id);
                        self.notice(&ev, Outcome::NotTaken, now);
                        return Ok(ChoiceResult::Done);
                    }
                    ev2.gold = ev.gold2;
                }
                w.kingdoms[p].treasury.gold += ev2.gold;
                ev2.knight = gift_knight(t, w, p, Profession::Spy, KILLKING_SPY_STARS);
                if let Some(target) = ev.enemy {
                    self.assassinations.push(Assassination {
                        at_ms: now + q.running_ms / 2,
                        by: p,
                        target,
                        chance: KILLKING_CHANCE_PCT,
                        quest: Some(ev.id),
                    });
                }
                run(self, ev2)
            }
            (K::Grail, Phase::Offer) => {
                let mut ev2 = ev.clone();
                ev2.knight = gift_knight(t, w, p, Profession::Cleric, GRAIL_MONK_STARS);
                if ev2.knight.is_none() {
                    return Err(EventError::Disabled("при дворе нет места"));
                }
                self.war(t, w, p, k);
                run(self, ev2)
            }
            (K::ReligionWar, Phase::Offer) => {
                w.kingdoms[p].treasury.gold += ev.gold;
                if let Some(e) = ev.enemy {
                    self.war(t, w, p, e);
                }
                run(self, ev)
            }
            // задания: ход
            (K::GetRealm, Phase::Running) => {
                let r = ev.realm.unwrap_or(0);
                transfer(t, w, r, k);
                w.kingdoms[p].treasury.gold += ev.gold;
                let ev = self.active.remove(pos);
                self.finish(t, et, w, ev, Outcome::Success, now);
                Ok(ChoiceResult::Done)
            }
            (K::Famine, Phase::Running) => {
                if button == 0 {
                    spend(w, p, ev.gold, 0);
                    if now.saturating_sub(ev.started_ms) <= q.init_ms {
                        add_power(t, w, p, 1);
                    }
                } else {
                    spend(w, p, 0, ev.piety);
                }
                self.active.retain(|e| e.id != ev.id);
                self.log(now, &ev, JournalWhat::Finished(Outcome::Success));
                Ok(ChoiceResult::Done)
            }
            _ => Ok(ChoiceResult::Deferred),
        }
    }

    /// Свадьба детей двух домов: отношения `RelMarriage`, счастье `dynpm` обоим (Q10 — заглушка).
    fn wedding(&mut self, t: &SimTables, et: &EventTables, w: &mut SimWorld, a: usize, b: usize) {
        w.diplomacy.relations.marry(a, b);
        w.diplomacy.relations.add(a, b, et.rel.marriage);
        w.dynasty_event(t, a, DynastyEvent::ChildMarried);
        w.dynasty_event(t, b, DynastyEvent::ChildMarried);
    }

    fn raise_rebels(&mut self, w: &mut SimWorld, r: u16, k: usize) {
        w.rebels.spawn(RebelArmy {
            province: r,
            kingdom: k,
            squads: REVOLT_SQUADS,
            loyalist: false,
            famous: false,
        });
        w.events.push(SimEvent::RebelsRose {
            province: r as _,
            kingdom: k,
            squads: REVOLT_SQUADS,
        });
    }

    /// `REVOLT_INDEPENDENCE`: провинция отходит безземельной державе (чья столица — она, иначе первой
    /// по порядку); с игроком — «в друзьях». `false` — свободной державы нет.
    fn independence(
        &mut self,
        t: &SimTables,
        w: &mut SimWorld,
        r: u16,
        p: usize,
        rel: i64,
    ) -> bool {
        let free: Vec<usize> = (0..w.kingdoms.len())
            .filter(|&k| w.kingdoms[k].provinces.is_empty())
            .collect();
        let Some(&k) = free
            .iter()
            .find(|&&k| w.kingdoms[k].capital == Some(r as _))
            .or(free.first())
        else {
            return false;
        };
        if !transfer(t, w, r, k) {
            return false;
        }
        w.kingdoms[k].capital = Some(r as _);
        w.diplomacy.relations.add(p, k, rel);
        w.diplomacy.relations.set_pact(p, k, Some(Pact::NonAggression));
        true
    }

    /// `FAMINE_EFFECT`: склады еды провинций игрока — вдвое.
    pub(super) fn famine_begins(&mut self, _t: &SimTables, w: &mut SimWorld, ev: &ActiveEvent) {
        for pr in &mut w.provinces {
            if pr.owner == Some(ev.kingdom) {
                pr.town.food /= 2;
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // ход заданий и итоги
    // -----------------------------------------------------------------------------------------

    /// Проверка идущих заданий: успех/провал по состоянию мира.
    pub(super) fn progress(&mut self, t: &SimTables, et: &EventTables, w: &mut SimWorld, now: u64) {
        let running: Vec<u32> = self
            .active
            .iter()
            .filter(|e| e.phase == Phase::Running)
            .map(|e| e.id)
            .collect();
        for id in running {
            let Some(pos) = self.active.iter().position(|e| e.id == id) else {
                continue;
            };
            let ev = &self.active[pos];
            let p = ev.kingdom;
            let k = ev.other.unwrap_or(p);
            use EventKind as K;
            let outcome = match ev.kind {
                K::GetRealm if !alive(w, k) || w.at_war(p, k) => Some(Outcome::Fail),
                K::ExiledKnight => {
                    if !has_knight(w, p, ev.knight) {
                        Some(Outcome::Fail)
                    } else if ev.realm.and_then(|r| owner(w, r)) == Some(p) {
                        Some(Outcome::Success)
                    } else {
                        None
                    }
                }
                K::KillKing if ev.enemy.is_none_or(|kk| !alive(w, kk)) => Some(Outcome::Fail),
                K::Grail => {
                    if !has_knight(w, p, ev.knight) {
                        Some(Outcome::Fail)
                    } else if !alive(w, k) {
                        Some(Outcome::Success)
                    } else {
                        None
                    }
                }
                K::ReligionWar => {
                    if ev.enemy.is_some_and(|e| !alive(w, e)) {
                        Some(Outcome::Success)
                    } else if !alive(w, k) {
                        Some(Outcome::Fail)
                    } else {
                        None
                    }
                }
                _ => None,
            };
            if let Some(o) = outcome {
                let ev = self.active.remove(pos);
                self.finish(t, et, w, ev, o, now);
            }
        }
    }

    /// Итог задания: эффекты, итоговый свиток (если у задания есть такой текст), запись в журнал.
    pub(super) fn finish(
        &mut self,
        t: &SimTables,
        _et: &EventTables,
        w: &mut SimWorld,
        ev: ActiveEvent,
        o: Outcome,
        now: u64,
    ) {
        let p = ev.kingdom;
        let k = ev.other.unwrap_or(p);
        use EventKind as K;
        match (ev.kind, o) {
            (K::GetRealm, Outcome::Success) => {
                w.diplomacy.relations.add(p, k, ev.rel2);
            }
            (K::GetRealm, _) => {
                w.diplomacy.relations.add(p, k, -ev.rel);
            }
            (K::ExiledKnight, Outcome::Success) => add_power(t, w, p, 1),
            (K::ExiledKnight, Outcome::Expire) => drop_knight(t, w, p, ev.knight),
            (K::KillKing, Outcome::Success) => {
                if let Some(kk) = ev.enemy
                    && alive(w, kk)
                {
                    let land = non_capital(w, kk);
                    let mut rng = super::events::events_rng(self.seed, 0x4B4B_0000 ^ ev.id as u64);
                    let r = pick(&mut rng, &land)
                        .or_else(|| w.kingdoms[kk].provinces.first().map(|&x| x as u16));
                    if let Some(r) = r {
                        transfer(t, w, r, p);
                    }
                }
                w.diplomacy.relations.add(p, k, ev.rel);
            }
            (K::KillKing, Outcome::Expire) => {
                drop_knight(t, w, p, ev.knight);
                self.war(t, w, p, k);
            }
            (K::KillKing, _) => {
                drop_knight(t, w, p, ev.knight);
                w.diplomacy.relations.add(p, k, -ev.rel2);
            }
            (K::Grail, Outcome::Success) => {
                // «+<PIETY> набожности»: сумма свитка, посчитанная при предложении (база 200 + 30 %)
                w.kingdoms[p].treasury.add_piety(ev.piety);
                self.rel_all(w, p, christian, ev.rel);
            }
            (K::Grail, Outcome::Expire) => drop_knight(t, w, p, ev.knight),
            (K::ReligionWar, Outcome::Success) => {
                w.kingdoms[p].treasury.gold += ev.gold2;
                let theirs = faith_group(faith(w, k));
                let ours = faith_group(faith(w, p));
                self.rel_all(w, p, |f| faith_group(f) == theirs, ev.rel);
                self.rel_all(w, p, |f| faith_group(f) == ours, -ev.rel2);
            }
            (K::ReligionWar, _) => {
                let theirs = faith_group(faith(w, k));
                self.rel_all(w, p, |f| faith_group(f) == theirs, -ev.rel);
            }
            _ => {}
        }
        self.log(now, &ev, JournalWhat::Finished(o));
        let has_text = match ev.kind {
            K::Famine => o == Outcome::Expire,
            k => k.is_quest(),
        };
        if has_text {
            self.notice(&ev, o, now);
        }
        w.refresh(t);
    }
}
