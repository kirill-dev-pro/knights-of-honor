//! Религия (Q12) на [`SimWorld`]: обращение, ассимиляция, взятие власти, смена веры, папство (пожертвование,
//! прощение, счёт отлучения, походы, выборы папы, Рим), автокефалия, джихад; такт и хуки ядра.
//! Формулы и ключи — [`super::religion`], устройство — `docs/SIM-RELIGION.md`.

use crate::data::politmap::ProvinceId;

use super::court::{KnightId, Special, Task};
use super::diplomacy::DiplTables;
use super::family::Talent;
use super::happiness::rebel_squads;
use super::knights_world::DeathCause;
use super::religion::*;
use super::rng::{SimRng, Stream};
use super::tables::{Faith, Profession, ReligionState, SimTables};
use super::world::{SimEvent, SimWorld};
use super::zones::ZoneKind;

/// Сводка смены государственной веры для окна.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeQuote {
    pub to: Faith,
    pub have: usize,
    pub need: usize,
    pub piety: i64,
    pub gold: i64,
    pub spin_pct: i64,
    /// Провинции, которые могут отколоться (чужой веры, кроме столицы).
    pub at_risk: usize,
}

/// Сводка обращения провинции для окна.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConvertQuote {
    pub cost: ConvertCost,
    pub fail_pct: i64,
    pub kill_pct: i64,
    pub knight: KnightId,
}

fn idx(id: ProvinceId) -> usize {
    (id as usize).saturating_sub(1)
}

fn wants(st: ReligionState) -> bool {
    matches!(
        st,
        ReligionState::Catholic | ReligionState::CatholicExcommunicated
    )
}

impl SimWorld {
    // -----------------------------------------------------------------------------------------
    // справки
    // -----------------------------------------------------------------------------------------

    /// Держава папы (`Papacy`), если жива.
    pub fn papacy(&self) -> Option<usize> {
        self.kingdom_index(PAPACY_KEY).filter(|&k| self.alive(k))
    }

    /// Отношение державы к папе (= к державе `Papacy`).
    pub fn pope_relation(&self, k: usize) -> i32 {
        match self.kingdom_index(PAPACY_KEY) {
            Some(p) => self.relation(k, p),
            None => 0,
        }
    }

    pub fn religion_state(&self, k: usize) -> ReligionState {
        self.kingdoms[k].religion
    }

    pub fn excommunicated(&self, k: usize) -> bool {
        self.kingdoms[k].religion == ReligionState::CatholicExcommunicated
    }

    /// Католическая держава, не папство (у неё есть счёт отлучения).
    pub fn catholic_realm(&self, k: usize) -> bool {
        wants(self.kingdoms[k].religion) && Some(k) != self.kingdom_index(PAPACY_KEY)
    }

    /// Византия — православный владелец престола православия (`SimConfig::orthodox_hq_province`, Фракия;
    /// в эпохе, где Фракия у латинян, главы церкви нет).
    pub fn byzantium(&self) -> Option<usize> {
        self.province_by_key(self.config.orthodox_hq_province)
            .and_then(|p| p.owner)
            .filter(|&k| self.kingdoms[k].religion.faith() == Faith::Orthodox)
    }

    fn king_religion(&self, k: usize) -> u8 {
        self.king_talent(k, Talent::Religion)
    }

    fn rel_rng(&mut self, salt: u64) -> SimRng {
        self.religion.rolls += 1;
        SimRng::stream(
            self.seed,
            Stream::Religion,
            self.religion.rolls << 20 ^ salt,
        )
    }

    fn rel_event(&mut self, e: ReligionEvent) {
        self.events.push(SimEvent::Religion(e));
    }

    pub fn monasteries(&self, id: ProvinceId) -> u32 {
        self.province(id).map_or(0, |p| {
            p.zones
                .iter()
                .filter(|z| z.kind == ZoneKind::Monastery)
                .count() as u32
        })
    }

    /// Иноверные храмы в городе для веры `faith`: церковь и собор (католики/православные), мечеть и
    /// Великая мечеть (мусульмане).
    pub fn foreign_churches(&self, t: &SimTables, id: ProvinceId, faith: Faith) -> u32 {
        let Some(p) = self.province(id) else { return 0 };
        let christ = matches!(faith, Faith::Catholic | Faith::Orthodox);
        let mut n = 0;
        for (b, of_christ) in [
            ("church", true),
            ("cathedral", true),
            ("mosque", false),
            ("grand mosque", false),
        ] {
            let Some(b) = t.building(b) else { continue };
            let foreign = if of_christ {
                !christ
            } else {
                faith != Faith::Muslim
            };
            if foreign && p.town.has(b) {
                n += 1;
            }
        }
        n
    }

    /// Собор своей веры (собор — христианам, Великая мечеть — мусульманам).
    pub fn has_cathedral(&self, t: &SimTables, id: ProvinceId, faith: Faith) -> bool {
        let key = match faith {
            Faith::Catholic | Faith::Orthodox => "cathedral",
            Faith::Muslim => "grand mosque",
            Faith::Pagan => return false,
        };
        let Some(b) = t.building(key) else {
            return false;
        };
        self.province(id).is_some_and(|p| p.town.has(b))
    }

    fn has_mosque(&self, t: &SimTables, id: ProvinceId) -> bool {
        let p = self.province(id);
        ["mosque", "grand mosque"]
            .iter()
            .filter_map(|b| t.building(b))
            .any(|b| p.is_some_and(|p| p.town.has(b)))
    }

    pub fn cathedrals_of(&self, t: &SimTables, k: usize) -> usize {
        let f = self.kingdoms[k].religion.faith();
        self.kingdoms[k]
            .provinces
            .iter()
            .filter(|&&id| self.has_cathedral(t, id, f))
            .count()
    }

    /// Провинции державы по вере жителей: [католики, православные, мусульмане, язычники].
    pub fn faith_counts(&self, k: usize) -> [usize; 4] {
        let mut n = [0; 4];
        for &id in &self.kingdoms[k].provinces {
            if let Some(p) = self.province(id) {
                n[p.faith as usize] += 1;
            }
        }
        n
    }

    /// Идёт ли война, начатая `a` против `b`.
    pub fn war_started_by(&self, a: usize, b: usize) -> bool {
        self.religion.war_starters.contains(&(a, b))
    }

    fn wars_started(&self, k: usize) -> usize {
        self.religion
            .war_starters
            .iter()
            .filter(|&&(a, b)| a == k && self.at_war(a, b))
            // Q12/Q18: «отлучённого можно бить без штрафа» — война с отлучённой державой не
            // считается в счёте отлучения атакующего (штраф −2 × войны)
            .filter(|&&(_, b)| !self.excommunicated(b))
            .count()
    }

    /// Счёт отлучения католической державы (см. [`excom_score`]).
    pub fn excom_score_of(&self, t: &SimTables, k: usize) -> i64 {
        let rt = RelTables::from_sim(t);
        let errors = self.religion.cex.get(k).map_or(0, |c| c.errors);
        excom_score(
            &rt,
            self.pope_relation(k),
            self.wars_started(k),
            self.cathedrals_of(t, k),
            errors,
        )
    }

    /// Очки похода против `target` (порог `cCrusadeThreshold` 10).
    pub fn crusade_score(&self, t: &SimTables, target: usize) -> i64 {
        let rt = RelTables::from_sim(t);
        let st = self.kingdoms[target].religion;
        if st == ReligionState::Catholic || !self.alive(target) {
            return 0;
        }
        let of = st.faith();
        let mut s = crusade_base(&rt, st);
        for &id in &self.kingdoms[target].provinces {
            if let Some(p) = self.province(id) {
                s += crusade_province(&rt, p.faith, of);
            }
        }
        let wars = self
            .wars
            .iter()
            .filter(|&&(a, b)| {
                let o = if a == target {
                    b
                } else if b == target {
                    a
                } else {
                    return false;
                };
                self.catholic_realm(o) && !self.excommunicated(o)
            })
            .count() as i64;
        s + rt.c_wars_vs_cath * wars
    }

    /// Мораль веры (`religion/modifiers.in2`, 4-й параметр) — для авторасчёта боя (Q15).
    pub fn religion_morale(&self, t: &SimTables, k: usize) -> i64 {
        t.religion_mod(self.kingdoms[k].religion).morale
    }

    /// Приход благочестия остановлен: язычники (у них благочестия нет) и держава в джихаде.
    pub fn piety_stopped(&self, k: usize) -> bool {
        self.kingdoms[k].religion == ReligionState::Pagan || self.religion.jihads.contains_key(&k)
    }

    // -----------------------------------------------------------------------------------------
    // заведение
    // -----------------------------------------------------------------------------------------

    /// Таймеры, счета, первый папа (НИП Ватикана). Зовётся из первого такта или из UI.
    pub fn init_religion(&mut self, t: &SimTables) {
        let rt = RelTables::from_sim(t);
        let now = self.tick_time_ms();
        let nk = self.kingdoms.len();
        let np = self.provinces.len();
        self.religion.cex = vec![CexState::default(); nk];
        for k in 0..nk {
            let mut r = self.rel_rng(k as u64);
            self.religion.cex[k].next_check_ms =
                now + r.range(rt.cex_check_ms.0, rt.cex_check_ms.1);
            self.religion.cex[k].err_next_ms = now + rt.cex_err_ms;
        }
        self.religion.cc_next_ms = vec![0; np];
        self.religion.pagan_next_ms = vec![0; np];
        let mut r = self.rel_rng(0xC0);
        self.religion.crusade_next_ms = now + r.range(rt.c_check_ms.0, rt.c_check_ms.1);
        self.religion.ready = true;
        self.religion.papacy_destroyed =
            self.kingdom_index(PAPACY_KEY).is_some() && self.papacy().is_none();
        if self.religion.pope.name.is_empty() {
            self.npc_pope(t, now);
        }
    }

    fn npc_pope(&mut self, t: &SimTables, now: u64) {
        let mut r = self.rel_rng(0xB0);
        let n = t.pope_names.len().max(1) as u64;
        let name = t
            .pope_names
            .get(r.below(n) as usize)
            .cloned()
            .unwrap_or_else(|| "Pope".into());
        let number = self.religion.pope.number + 1;
        self.religion.pope = Pope {
            name,
            holder: None,
            elected_ms: now,
            die_ms: now + r.range(ELDER_LIFE_MS.0, ELDER_LIFE_MS.1),
            number,
        };
    }

    // -----------------------------------------------------------------------------------------
    // обращение, ассимиляция, власть
    // -----------------------------------------------------------------------------------------

    /// Цена, срок и шансы обращения провинции её клириком-наместником.
    pub fn convert_quote(&self, t: &SimTables, id: ProvinceId) -> Result<ConvertQuote, RelError> {
        let p = self.province(id).ok_or(RelError::NoProvince)?;
        let k = p.owner.ok_or(RelError::NotOwner)?;
        let faith = self.kingdoms[k].religion.faith();
        if faith == Faith::Pagan {
            return Err(RelError::WrongFaith);
        }
        if p.faith == faith {
            return Err(RelError::SameFaith);
        }
        let g = p.governor.ok_or(RelError::NoCleric)?;
        let kn = self.kingdoms[k].court.get(g).ok_or(RelError::NoCleric)?;
        if kn.profession != Profession::Cleric {
            return Err(RelError::NoCleric);
        }
        let rt = RelTables::from_sim(t);
        let cost = convert_cost(
            &rt,
            p.town.level,
            self.monasteries(id),
            self.foreign_churches(t, id, faith),
        );
        let s = self.king_religion(k);
        Ok(ConvertQuote {
            cost,
            fail_pct: convert_fail_pct(&rt, kn.stars, s),
            kill_pct: convert_kill_pct(&rt, kn.stars, s),
            knight: g,
        })
    }

    pub fn conversion_of(&self, id: ProvinceId) -> Option<&Conversion> {
        self.religion
            .conversions
            .iter()
            .find(|c| c.province == id as u16)
    }

    /// Начать обращение (Convert province): плата вперёд, исход — по сроку в такте.
    pub fn start_conversion(
        &mut self,
        t: &SimTables,
        id: ProvinceId,
    ) -> Result<ConvertCost, RelError> {
        if self.conversion_of(id).is_some() {
            return Err(RelError::Busy);
        }
        let q = self.convert_quote(t, id)?;
        let k = self
            .province(id)
            .and_then(|p| p.owner)
            .ok_or(RelError::NotOwner)?;
        let tr = &mut self.kingdoms[k].treasury;
        if tr.piety < q.cost.piety {
            return Err(RelError::NoPiety(q.cost.piety));
        }
        if tr.gold < q.cost.gold {
            return Err(RelError::NoGold(q.cost.gold));
        }
        tr.try_spend(q.cost.gold, q.cost.piety, 0);
        let now = self.tick_time_ms();
        let faith = self.kingdoms[k].religion.faith();
        self.religion.conversions.push(Conversion {
            province: id as u16,
            kingdom: k,
            knight: q.knight,
            started_ms: now,
            done_ms: now + q.cost.ms,
            faith,
        });
        self.provinces[idx(id)].mood.converting = true;
        self.rel_event(ReligionEvent::ConversionStarted {
            kingdom: k,
            province: id as u16,
        });
        self.refresh(t);
        Ok(q.cost)
    }

    /// Цена ассимиляции (Adopt population) в книгах; `FLAG_ADOPT_CLERIC` — как и обращение, приказ
    /// клирика-наместника (`menu.in2`: «adopt» — в меню клирика и патриарха).
    pub fn adopt_quote(&self, t: &SimTables, id: ProvinceId) -> Result<i64, RelError> {
        let p = self.province(id).ok_or(RelError::NoProvince)?;
        let k = p.owner.ok_or(RelError::NotOwner)?;
        let g = p.governor.ok_or(RelError::NoCleric)?;
        if self.kingdoms[k].court.get(g).map(|kn| kn.profession) != Some(Profession::Cleric) {
            return Err(RelError::NoCleric);
        }
        if p.mood.nostalgia.value == 0 {
            return Err(RelError::NothingToDo);
        }
        Ok(adopt_cost(&RelTables::from_sim(t), p.mood.nostalgia.value))
    }

    /// Ассимиляция: книги → ностальгия по прежнему владельцу снимается (`FLAG_ADOPT_CULTURE`: культура
    /// жителей не меняется — данных нет).
    pub fn adopt_population(&mut self, t: &SimTables, id: ProvinceId) -> Result<i64, RelError> {
        let books = self.adopt_quote(t, id)?;
        let k = self.provinces[idx(id)].owner.ok_or(RelError::NotOwner)?;
        if !self.kingdoms[k].treasury.try_spend(0, 0, books) {
            return Err(RelError::NoBooks(books));
        }
        self.provinces[idx(id)].mood.nostalgia.set(0);
        self.rel_event(ReligionEvent::Adopted {
            kingdom: k,
            province: id as u16,
        });
        self.refresh(t);
        Ok(books)
    }

    /// Город ещё не под нашей властью (фиолетовый): 5 минут после завоевания (`x:665750`, Q38). Лоялисты живут
    /// дольше — 30 минут.
    pub fn authority_pending(&self, id: ProvinceId) -> bool {
        self.province(id).is_some_and(|p| p.mood.authority_ms > 0)
    }

    /// Цена власти сейчас (`x:65c3c0`): `RealmConvertGold` 6000 за вычетом уже взятого и `RealmConvertPiety` 1000.
    pub fn authority_price(&self, t: &SimTables, id: ProvinceId) -> (i64, i64) {
        let rt = RelTables::from_sim(t);
        let left = self.province(id).map_or(0, |p| p.mood.authority_ms) as i64;
        let all = super::happiness::AUTHORITY_MS as i64;
        (rt.realm_convert_gold * left / all, rt.realm_convert_piety)
    }

    /// Немедленное взятие власти за [`Self::authority_price`]: провинция наша по праву.
    pub fn take_authority(&mut self, t: &SimTables, id: ProvinceId) -> Result<(), RelError> {
        let p = self.province(id).ok_or(RelError::NoProvince)?;
        let k = p.owner.ok_or(RelError::NotOwner)?;
        if p.mood.authority_ms == 0 {
            return Err(RelError::NothingToDo);
        }
        let (gold, piety) = self.authority_price(t, id);
        self.spend(k, gold, piety)?;
        self.dipl_rightful(id);
        self.rel_event(ReligionEvent::AuthorityTaken {
            kingdom: k,
            province: id as u16,
        });
        self.refresh(t);
        Ok(())
    }

    fn spend(&mut self, k: usize, gold: i64, piety: i64) -> Result<(), RelError> {
        let tr = &mut self.kingdoms[k].treasury;
        if tr.piety < piety {
            return Err(RelError::NoPiety(piety));
        }
        if tr.gold < gold {
            return Err(RelError::NoGold(gold));
        }
        tr.try_spend(gold, piety, 0);
        Ok(())
    }

    fn set_faith(&mut self, t: &SimTables, id: ProvinceId, f: Faith, by: ConvertedBy) {
        let i = idx(id);
        let Some(k) = self.provinces[i].owner else {
            return;
        };
        self.provinces[i].faith = f;
        self.rel_event(ReligionEvent::Converted {
            kingdom: k,
            province: id as u16,
            by,
        });
        self.refresh(t);
    }

    // -----------------------------------------------------------------------------------------
    // смена государственной веры
    // -----------------------------------------------------------------------------------------

    pub fn change_quote(
        &self,
        t: &SimTables,
        k: usize,
        to: Faith,
    ) -> Result<ChangeQuote, RelError> {
        if to == Faith::Pagan {
            return Err(RelError::PaganForbidden);
        }
        let from = self.kingdoms[k].religion.faith();
        if from == to {
            return Err(RelError::SameFaith);
        }
        let rt = RelTables::from_sim(t);
        let pagan = from == Faith::Pagan;
        let counts = self.faith_counts(k);
        let n = self.kingdoms[k].provinces.len();
        let levels: i64 = self.kingdoms[k]
            .provinces
            .iter()
            .filter_map(|&id| self.province(id))
            .map(|p| p.town.level as i64)
            .sum();
        let (piety, gold) = change_cost(&rt, pagan, levels);
        let cap = self.kingdoms[k].capital;
        let at_risk = self.kingdoms[k]
            .provinces
            .iter()
            .filter(|&&id| Some(id) != cap)
            .filter(|&&id| self.province(id).is_some_and(|p| p.faith != to))
            .count();
        Ok(ChangeQuote {
            to,
            have: counts[to as usize],
            need: change_need(&rt, pagan, n),
            piety,
            gold,
            spin_pct: change_spin_pct(
                &rt,
                pagan,
                self.king_religion(k),
                counts[Faith::Pagan as usize],
            ),
            at_risk,
        })
    }

    /// Сменить государственную веру. Сила `ChangeRelKPDrop`; отношения: прежние единоверцы
    /// `ChangeRelNonPaganOldRelRelation`, новые `…NewRelRelation` (язычник — `ChangeRelPaganNewRelRelation`);
    /// провинции иной веры откалываются с шансом [`change_spin_pct`] — в них поднимаются бунтовщики
    /// (`FLAG_SPIN_OFF`: откол = мятеж за независимость; столица не откалывается). Возвращает откололовшиеся.
    pub fn change_religion(
        &mut self,
        t: &SimTables,
        k: usize,
        to: Faith,
    ) -> Result<Vec<u16>, RelError> {
        let q = self.change_quote(t, k, to)?;
        if q.have < q.need {
            return Err(RelError::FewProvinces(q.have, q.need));
        }
        self.spend(k, q.gold, q.piety)?;
        let rt = RelTables::from_sim(t);
        let from_st = self.kingdoms[k].religion;
        let from = from_st.faith();
        let to_st = ReligionState::initial(to);
        self.leave_church(t, k);
        self.kingdoms[k].religion = to_st;
        self.add_kp(k, rt.change_kp);
        let new_rel = if from == Faith::Pagan {
            rt.change_new_rel_pagan
        } else {
            rt.change_new_rel
        };
        for o in 0..self.kingdoms.len() {
            if o == k || !self.alive(o) {
                continue;
            }
            let of = self.kingdoms[o].religion.faith();
            if of == from && from != Faith::Pagan {
                self.diplomacy.relations.add(k, o, rt.change_old_rel);
            } else if of == to {
                self.diplomacy.relations.add(k, o, new_rel);
            }
        }
        // откол
        let cap = self.kingdoms[k].capital;
        let risky: Vec<ProvinceId> = self.kingdoms[k]
            .provinces
            .iter()
            .copied()
            .filter(|&id| Some(id) != cap)
            .filter(|&id| self.province(id).is_some_and(|p| p.faith != to))
            .collect();
        let mut spun = Vec::new();
        let r_tab = t.rebels.clone();
        for id in risky {
            let mut r = self.rel_rng(id as u64);
            if !r.chance_pct(q.spin_pct) {
                continue;
            }
            let risk = self.province(id).map_or(0, |p| p.risk).max(1);
            let squads = rebel_squads(&r_tab, risk).unwrap_or(1).max(1);
            // Q18: запись учёта + армия на карте (+ событие `RebelsRose`)
            self.rebels_spawn(t, id as u16, k, squads, false, false);
            spun.push(id as u16);
        }
        self.rel_event(ReligionEvent::ReligionChanged {
            kingdom: k,
            from: from_st,
            to: to_st,
            spun_off: spun.clone(),
        });
        self.refresh(t);
        Ok(spun)
    }

    /// Держава уходит из своей церкви (смена веры): свой папа уходит в Ватикан, патриарх исчезает,
    /// джихад кончается, счёт отлучения обнуляется.
    fn leave_church(&mut self, t: &SimTables, k: usize) {
        if self.religion.pope.holder.map(|h| h.0) == Some(k) {
            self.pope_leaves(t);
        }
        if let Some((id, _)) = self.religion.patriarchs.remove(&k) {
            self.kingdoms[k].court.remove(id);
        }
        self.religion.jihads.remove(&k);
        if let Some(c) = self.religion.cex.get_mut(k) {
            c.errors = 0;
        }
    }

    // -----------------------------------------------------------------------------------------
    // папство
    // -----------------------------------------------------------------------------------------

    fn catholics_add(&mut self, from: usize, amount: i64, excommunicated_too: bool) {
        let pa = self.kingdom_index(PAPACY_KEY);
        for o in 0..self.kingdoms.len() {
            if o == from || Some(o) == pa || !self.alive(o) || !wants(self.kingdoms[o].religion) {
                continue;
            }
            if !excommunicated_too && self.excommunicated(o) {
                continue;
            }
            self.diplomacy.relations.add(from, o, amount);
        }
    }

    fn pope_add(&mut self, k: usize, amount: i64) {
        if let Some(pa) = self.kingdom_index(PAPACY_KEY) {
            self.diplomacy.relations.add(k, pa, amount);
        }
    }

    /// Пожертвование папе: `CathDonatePiety` → папа +`CathDonatePopeRel`, неотлучённые католики +`CathDonateNERel`.
    pub fn donate_to_pope(&mut self, t: &SimTables, k: usize) -> Result<(), RelError> {
        if self.papacy().is_none() {
            return Err(RelError::NoPapacy);
        }
        if !self.catholic_realm(k) {
            return Err(RelError::WrongFaith);
        }
        let rt = RelTables::from_sim(t);
        self.spend(k, 0, rt.donate_piety)?;
        self.pope_add(k, rt.donate_pope_rel);
        self.catholics_add(k, rt.donate_ne_rel, false);
        Ok(())
    }

    /// Просьба о прощении (отлучённым): `CathAskPiety` → папа +`CathAskPopeRel`, католики +`CathAskNERel`;
    /// счёт проверяется сразу (`FLAG_ASK_NOW`), дальше — по таймеру прощения.
    pub fn ask_forgiveness(&mut self, t: &SimTables, k: usize) -> Result<bool, RelError> {
        if self.papacy().is_none() {
            return Err(RelError::NoPapacy);
        }
        if !self.excommunicated(k) {
            return Err(RelError::NotExcommunicated);
        }
        let rt = RelTables::from_sim(t);
        self.spend(k, 0, rt.ask_piety)?;
        self.pope_add(k, rt.ask_pope_rel);
        self.catholics_add(k, rt.ask_ne_rel, true);
        let forgiven = self.excom_score_of(t, k) >= rt.cex_restore;
        if forgiven {
            self.forgive(t, k);
        }
        Ok(forgiven)
    }

    fn excommunicate_now(&mut self, t: &SimTables, k: usize, abuse: bool) {
        if !self.catholic_realm(k) || self.excommunicated(k) {
            return;
        }
        if self.religion.pope.holder.map(|h| h.0) == Some(k) {
            self.pope_leaves(t);
        }
        self.kingdoms[k].religion = ReligionState::CatholicExcommunicated;
        let rt = RelTables::from_sim(t);
        let now = self.tick_time_ms();
        let mut r = self.rel_rng(k as u64 ^ 0xE0);
        if let Some(c) = self.religion.cex.get_mut(k) {
            c.next_check_ms = now + r.range(rt.cex_restore_ms.0, rt.cex_restore_ms.1);
        }
        self.rel_event(ReligionEvent::Excommunicated { kingdom: k, abuse });
        self.refresh(t);
    }

    fn forgive(&mut self, t: &SimTables, k: usize) {
        if !self.excommunicated(k) {
            return;
        }
        self.kingdoms[k].religion = ReligionState::Catholic;
        let rt = RelTables::from_sim(t);
        let now = self.tick_time_ms();
        let mut r = self.rel_rng(k as u64 ^ 0xF0);
        if let Some(c) = self.religion.cex.get_mut(k) {
            c.next_check_ms = now + r.range(rt.cex_check_ms.0, rt.cex_check_ms.1);
        }
        self.rel_event(ReligionEvent::Forgiven { kingdom: k });
        self.refresh(t);
    }

    /// Папа при нашем дворе.
    pub fn own_pope(&self, k: usize) -> Option<KnightId> {
        self.religion.pope.holder.filter(|h| h.0 == k).map(|h| h.1)
    }

    /// Отлучить через своего папу (`FLAG_EXCOM_COST`: 1000 благочестия — цена чуда `excommunication` из
    /// `religion.in2`). Злоупотребление (`FLAG_ABUSE`): цель не «разругалась» с Ватиканом (её счёт выше
    /// `cexRestoreThreshold`) — папа уходит из-под контроля и отлучает нас. Возвращает `true`, если отлучена цель.
    pub fn excommunicate(
        &mut self,
        t: &SimTables,
        k: usize,
        target: usize,
    ) -> Result<bool, RelError> {
        if self.papacy().is_none() {
            return Err(RelError::NoPapacy);
        }
        if self.own_pope(k).is_none() {
            return Err(RelError::NoPope);
        }
        if target == k || !self.catholic_realm(target) || self.excommunicated(target) {
            return Err(RelError::NoTarget);
        }
        self.spend(k, 0, RelTables::from_sim(t).c_player_piety)?;
        let rt = RelTables::from_sim(t);
        if self.excom_score_of(t, target) < rt.cex_restore {
            self.excommunicate_now(t, target, false);
            Ok(true)
        } else {
            self.excommunicate_now(t, k, true);
            Ok(false)
        }
    }

    /// Папа уходит в Ватикан (рыцарь покидает двор): злоупотребление, отлучение, смена веры.
    fn pope_leaves(&mut self, t: &SimTables) {
        let Some((k, id)) = self.religion.pope.holder.take() else {
            return;
        };
        if let Some(mut kn) = self.kingdoms[k].court.remove(id) {
            kn.special = Special::None;
        }
        for p in &mut self.provinces {
            if p.owner == Some(k) && p.governor == Some(id) {
                p.governor = None;
            }
        }
        self.rel_event(ReligionEvent::PopeLost { kingdom: k });
        self.refresh(t);
    }

    /// Выборы папы: клирики 5★ при дворах неотлучённых католиков; вес — рейтинг Силы державы + 10 за звезду
    /// (`FLAG_POPE_WEIGHT`). Никого — папа из Ватикана.
    fn elect_pope(&mut self, t: &SimTables) {
        let dt = DiplTables::from_sim(t);
        let now = self.tick_time_ms();
        let mut cands: Vec<(usize, KnightId, i64)> = Vec::new();
        for k in 0..self.kingdoms.len() {
            if !self.alive(k) || !self.catholic_realm(k) || self.excommunicated(k) {
                continue;
            }
            let rating = self.power_rating(&dt, k).max(1);
            for (&id, kn) in &self.kingdoms[k].court.knights {
                if kn.profession == Profession::Cleric
                    && kn.stars >= 5
                    && kn.special == Special::None
                    && kn.member.is_none()
                    && kn.task == Task::Court
                {
                    cands.push((k, id, rating + 10 * kn.stars as i64));
                }
            }
        }
        let total: i64 = cands.iter().map(|c| c.2).sum();
        if total <= 0 {
            self.npc_pope(t, now);
            let name = self.religion.pope.name.clone();
            self.rel_event(ReligionEvent::PopeElected { name, holder: None });
            return;
        }
        let mut r = self.rel_rng(0xE1);
        let mut x = r.below(total as u64) as i64;
        let pick = cands
            .iter()
            .copied()
            .find(|c| {
                x -= c.2;
                x < 0
            })
            .unwrap_or(cands[0]);
        let (k, id, _) = pick;
        let life = r.range(ELDER_LIFE_MS.0, ELDER_LIFE_MS.1);
        let name = match self.kingdoms[k].court.get_mut(id) {
            Some(kn) => {
                kn.special = Special::Pope;
                kn.born_ms = Some(now);
                kn.name.clone()
            }
            None => String::new(),
        };
        let number = self.religion.pope.number + 1;
        self.religion.pope = Pope {
            name: name.clone(),
            holder: Some((k, id)),
            elected_ms: now,
            die_ms: now + life,
            number,
        };
        self.rel_event(ReligionEvent::PopeElected {
            name,
            holder: Some(k),
        });
    }

    fn pope_tick(&mut self, t: &SimTables, now: u64) {
        if self.papacy().is_none() {
            return;
        }
        // свой папа пропал со двора (изгнан, уволен, погиб) — считается смертью
        let gone = self.religion.pope.holder.is_some_and(|(k, id)| {
            self.kingdoms[k]
                .court
                .get(id)
                .is_none_or(|kn| kn.special != Special::Pope)
        });
        if gone {
            self.religion.pope.holder = None;
        }
        if now < self.religion.pope.die_ms && !gone {
            return;
        }
        let name = self.religion.pope.name.clone();
        if let Some((k, id)) = self.religion.pope.holder.take() {
            self.knight_killed(t, k, id, DeathCause::Age);
        }
        self.rel_event(ReligionEvent::PopeDied { name });
        self.elect_pope(t);
    }

    /// Счёт отлучения: «ошибки» тают, проверка раз в 20–40 мин (прощение — 5–10 мин).
    fn excom_tick(&mut self, t: &SimTables, now: u64) {
        let rt = RelTables::from_sim(t);
        if self.religion.cex.len() < self.kingdoms.len() {
            self.religion
                .cex
                .resize(self.kingdoms.len(), CexState::default());
        }
        for k in 0..self.kingdoms.len() {
            let c = &mut self.religion.cex[k];
            while c.err_next_ms <= now {
                c.err_next_ms += rt.cex_err_ms;
                c.errors = if c.errors > 0 {
                    (c.errors - rt.cex_err_val).max(0)
                } else {
                    (c.errors + rt.cex_err_val).min(0)
                };
            }
        }
        if self.papacy().is_none() {
            return;
        }
        for k in 0..self.kingdoms.len() {
            if !self.alive(k) || !self.catholic_realm(k) || now < self.religion.cex[k].next_check_ms
            {
                continue;
            }
            let score = self.excom_score_of(t, k);
            let mut r = self.rel_rng(k as u64 ^ 0xD0);
            if self.excommunicated(k) {
                self.religion.cex[k].next_check_ms =
                    now + r.range(rt.cex_restore_ms.0, rt.cex_restore_ms.1);
                if score >= rt.cex_restore {
                    self.forgive(t, k);
                }
            } else {
                self.religion.cex[k].next_check_ms =
                    now + r.range(rt.cex_check_ms.0, rt.cex_check_ms.1);
                if score <= rt.cex_threshold {
                    self.excommunicate_now(t, k, false);
                }
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // крестовые походы
    // -----------------------------------------------------------------------------------------

    /// Самый сильный неотлучённый католик (кроме папства и цели) — кого папа просит вести поход.
    fn crusade_leader(&self, t: &SimTables, target: usize) -> Option<usize> {
        let dt = DiplTables::from_sim(t);
        (0..self.kingdoms.len())
            .filter(|&k| {
                k != target && self.alive(k) && self.catholic_realm(k) && !self.excommunicated(k)
            })
            .filter(|&k| !self.is_vassal(k))
            .max_by_key(|&k| (self.power_rating(&dt, k), std::cmp::Reverse(k)))
    }

    /// Поход через своего папу: `cPlayerCrusadePiety` 1000, ведём сами.
    pub fn call_crusade(&mut self, t: &SimTables, k: usize, target: usize) -> Result<(), RelError> {
        if self.papacy().is_none() {
            return Err(RelError::NoPapacy);
        }
        if self.own_pope(k).is_none() {
            return Err(RelError::NoPope);
        }
        if self.religion.crusade.is_some() {
            return Err(RelError::Busy);
        }
        if target == k
            || !self.alive(target)
            || self.kingdoms[target].religion == ReligionState::Catholic
        {
            return Err(RelError::NoTarget);
        }
        self.spend(k, 0, RelTables::from_sim(t).c_player_piety)?;
        self.start_crusade(t, k, target);
        Ok(())
    }

    fn start_crusade(&mut self, t: &SimTables, leader: usize, target: usize) {
        let now = self.tick_time_ms();
        let crusader = self.kingdoms[leader]
            .court
            .knights
            .iter()
            .find(|(_, kn)| {
                kn.profession == Profession::Marshal
                    && kn.special == Special::None
                    && kn.member.is_none()
                    && kn.task == Task::Court
            })
            .map(|(&id, _)| id);
        if let Some(id) = crusader
            && let Some(kn) = self.kingdoms[leader].court.get_mut(id)
        {
            kn.special = Special::Crusader;
        }
        self.religion.crusade = Some(Crusade {
            target,
            leader,
            crusader,
            since_ms: now,
            until_ms: now + CRUSADE_MS,
        });
        if !self.at_war(leader, target) {
            self.declare_war(t, leader, target);
        }
        self.rel_event(ReligionEvent::CrusadeStarted { leader, target });
    }

    /// Ответ игрока на просьбу папы вести поход. Согласие: католики +`cCathPlayerAgreeRelNE`. Отказ:
    /// «ошибки» `cCathPlayerRefuseErrPoints`, католики `cCathPlayerRefuseRelNE`; `FLAG_REFUSE_FRIEND` —
    /// с другом цели (отношение ≥ `cCathPlayerRefuseRelTarget` 500) отказ без «ошибок».
    pub fn answer_crusade(&mut self, t: &SimTables, accept: bool) -> Result<(), RelError> {
        let o = self
            .religion
            .crusade_offer
            .take()
            .ok_or(RelError::NothingToDo)?;
        let rt = RelTables::from_sim(t);
        if accept {
            self.catholics_add(o.kingdom, rt.c_agree_rel_ne, false);
            self.start_crusade(t, o.kingdom, o.target);
        } else {
            self.refuse_crusade(&rt, o);
        }
        Ok(())
    }

    fn refuse_crusade(&mut self, rt: &RelTables, o: CrusadeOffer) {
        if (self.relation(o.kingdom, o.target) as i64) < rt.c_refuse_rel_target
            && let Some(c) = self.religion.cex.get_mut(o.kingdom)
        {
            c.errors += rt.c_refuse_err;
        }
        self.catholics_add(o.kingdom, rt.c_refuse_rel_ne, false);
        self.rel_event(ReligionEvent::CrusadeRefused {
            kingdom: o.kingdom,
            target: o.target,
        });
    }

    fn end_crusade(&mut self) {
        let Some(c) = self.religion.crusade.take() else {
            return;
        };
        if let Some(id) = c.crusader
            && let Some(kn) = self.kingdoms[c.leader].court.get_mut(id)
            && kn.special == Special::Crusader
        {
            kn.special = Special::None;
        }
        self.rel_event(ReligionEvent::CrusadeEnded {
            leader: c.leader,
            target: c.target,
        });
    }

    fn crusade_tick(&mut self, t: &SimTables, now: u64) {
        if let Some(c) = self.religion.crusade.clone() {
            let over = now >= c.until_ms
                || !self.alive(c.target)
                || !self.alive(c.leader)
                || !self.at_war(c.leader, c.target)
                || self.kingdoms[c.target].religion == ReligionState::Catholic;
            if over {
                self.end_crusade();
            }
        }
        if let Some(o) = self.religion.crusade_offer.clone()
            && now >= o.until_ms
        {
            self.religion.crusade_offer = None;
            self.refuse_crusade(&RelTables::from_sim(t), o);
        }
        if self.papacy().is_none()
            || now < self.religion.crusade_next_ms
            || self.religion.crusade.is_some()
            || self.religion.crusade_offer.is_some()
        {
            return;
        }
        let rt = RelTables::from_sim(t);
        let mut r = self.rel_rng(0xC1);
        self.religion.crusade_next_ms = now + r.range(rt.c_check_ms.0, rt.c_check_ms.1);
        let pa = self.kingdom_index(PAPACY_KEY);
        let best = (0..self.kingdoms.len())
            .filter(|&k| Some(k) != pa && self.alive(k))
            .map(|k| (self.crusade_score(t, k), k))
            .filter(|&(s, _)| s >= rt.c_threshold)
            .max_by_key(|&(s, k)| (s, std::cmp::Reverse(k)));
        let Some((_, target)) = best else { return };
        let Some(leader) = self.crusade_leader(t, target) else {
            return;
        };
        if self.player == Some(leader) {
            self.religion.crusade_offer = Some(CrusadeOffer {
                kingdom: leader,
                target,
                until_ms: now + CRUSADE_OFFER_MS,
            });
            self.rel_event(ReligionEvent::CrusadeOffered {
                kingdom: leader,
                target,
            });
        } else {
            // `FLAG_AI_CRUSADE`: ИИ соглашается всегда (характеры веры — Q21)
            self.catholics_add(leader, rt.c_agree_rel_ne, false);
            self.start_crusade(t, leader, target);
        }
    }

    // -----------------------------------------------------------------------------------------
    // Рим
    // -----------------------------------------------------------------------------------------

    /// Вернуть Рим (столицу папства) папе: католики +`rc_pe_gnfp_lpr_c`, папа +`rc_pe_gnfp_lpr_p`;
    /// если папство было уничтожено — восстановлено (`rc_pne_*` — те же 200 / 1000).
    pub fn return_rome(&mut self, t: &SimTables, k: usize) -> Result<(), RelError> {
        let pa = self.kingdom_index(PAPACY_KEY).ok_or(RelError::NoPapacy)?;
        let rome = self
            .province_by_key("Rome")
            .map(|p| (p.id, p.owner))
            .ok_or(RelError::NoProvince)?;
        if rome.1 != Some(k) {
            return Err(RelError::NotOwner);
        }
        let rt = RelTables::from_sim(t);
        let destroyed = self.religion.papacy_destroyed;
        self.conquer(t, rome.0, pa)
            .map_err(|_| RelError::NothingToDo)?;
        self.provinces[idx(rome.0)].mood.loyalists_ms = 0;
        self.dipl_rightful(rome.0);
        self.provinces[idx(rome.0)].mood.nostalgia.set(0);
        if destroyed {
            self.religion.papacy_destroyed = false;
            self.catholics_add(k, rt.restore_cath, true);
            self.pope_add(k, rt.restore_pope);
            if self.religion.pope.name.is_empty()
                || self.tick_time_ms() >= self.religion.pope.die_ms
            {
                self.elect_pope(t);
            }
        } else {
            self.catholics_add(k, rt.rome_back_cath, true);
            self.pope_add(k, rt.rome_back_pope);
        }
        self.rel_event(ReligionEvent::RomeReturned { by: k });
        Ok(())
    }

    // -----------------------------------------------------------------------------------------
    // православная церковь
    // -----------------------------------------------------------------------------------------

    /// Клирик 5★ не королевской крови при дворе (будущий патриарх).
    pub fn patriarch_candidate(&self, k: usize) -> Option<KnightId> {
        self.kingdoms[k]
            .court
            .knights
            .iter()
            .filter(|(_, kn)| {
                kn.profession == Profession::Cleric
                    && kn.stars >= 5
                    && !kn.royal_blood
                    && kn.member.is_none()
                    && kn.special == Special::None
                    && kn.task == Task::Court
            })
            .map(|(&id, _)| id)
            .next()
    }

    pub fn autocephaly_quote(
        &self,
        k: usize,
        t: &SimTables,
    ) -> Result<(i64, i64, KnightId), RelError> {
        if self.kingdoms[k].religion != ReligionState::OrthodoxDependent {
            return Err(RelError::WrongFaith);
        }
        if self.byzantium() == Some(k) {
            return Err(RelError::IsHeadOfChurch);
        }
        let id = self
            .patriarch_candidate(k)
            .ok_or(RelError::NoPatriarchCandidate)?;
        let (piety, gold) =
            autocephaly_cost(&RelTables::from_sim(t), self.kingdoms[k].provinces.len());
        Ok((piety, gold, id))
    }

    /// Автокефалия: клирик становится патриархом (стареет); остальные подчинённые православные
    /// `OrthodoxChurchIndSubordKingdomsRel`; Византия объявляет войну (`FLAG_BYZ_WAR`: если отношение с ней
    /// ниже `OrthodoxChurchIndByzantiaWarThreshold` 500).
    pub fn declare_autocephaly(&mut self, t: &SimTables, k: usize) -> Result<(), RelError> {
        let (piety, gold, id) = self.autocephaly_quote(k, t)?;
        self.spend(k, gold, piety)?;
        let rt = RelTables::from_sim(t);
        let now = self.tick_time_ms();
        let mut r = self.rel_rng(k as u64 ^ 0xA0);
        let die = now + r.range(ELDER_LIFE_MS.0, ELDER_LIFE_MS.1);
        self.make_patriarch(k, id, die);
        self.kingdoms[k].religion = ReligionState::OrthodoxIndependent;
        for o in 0..self.kingdoms.len() {
            if o != k
                && self.alive(o)
                && self.kingdoms[o].religion == ReligionState::OrthodoxDependent
            {
                self.diplomacy.relations.add(k, o, rt.orth_ind_rel);
            }
        }
        if let Some(byz) = self.byzantium()
            && byz != k
            && !self.at_war(byz, k)
            && (self.relation(byz, k) as i64) < rt.orth_byz_war
        {
            self.declare_war(t, byz, k);
        }
        self.rel_event(ReligionEvent::Autocephaly { kingdom: k });
        self.refresh(t);
        Ok(())
    }

    fn make_patriarch(&mut self, k: usize, id: KnightId, die_ms: u64) {
        let now = self.tick_time_ms();
        if let Some(kn) = self.kingdoms[k].court.get_mut(id) {
            kn.special = Special::Patriarch;
            kn.born_ms = Some(now);
        }
        self.religion.patriarchs.insert(k, (id, die_ms));
    }

    /// «Преклонить колено»: снова подчинённая церковь, мир с Византией, патриарх исчезает;
    /// подчинённые православные +`OrthodoxChurchDepSubordKingdomsRel`.
    pub fn kneel(&mut self, t: &SimTables, k: usize) -> Result<(), RelError> {
        if self.kingdoms[k].religion != ReligionState::OrthodoxIndependent {
            return Err(RelError::WrongFaith);
        }
        let rt = RelTables::from_sim(t);
        if let Some((id, _)) = self.religion.patriarchs.remove(&k) {
            self.kingdoms[k].court.remove(id);
            for p in &mut self.provinces {
                if p.owner == Some(k) && p.governor == Some(id) {
                    p.governor = None;
                }
            }
        }
        self.kingdoms[k].religion = ReligionState::OrthodoxDependent;
        for o in 0..self.kingdoms.len() {
            if o != k
                && self.alive(o)
                && self.kingdoms[o].religion == ReligionState::OrthodoxDependent
            {
                self.diplomacy.relations.add(k, o, rt.orth_dep_rel);
            }
        }
        if let Some(byz) = self.byzantium()
            && self.at_war(byz, k)
        {
            self.make_peace(t, byz, k);
        }
        self.rel_event(ReligionEvent::Knelt { kingdom: k });
        self.refresh(t);
        Ok(())
    }

    fn patriarch_tick(&mut self, t: &SimTables, now: u64) {
        let list: Vec<(usize, (KnightId, u64))> = self
            .religion
            .patriarchs
            .iter()
            .map(|(&k, &v)| (k, v))
            .collect();
        for (k, (id, die)) in list {
            let present = self.kingdoms[k]
                .court
                .get(id)
                .is_some_and(|kn| kn.special == Special::Patriarch);
            if present && now < die {
                continue;
            }
            self.religion.patriarchs.remove(&k);
            if present {
                self.knight_killed(t, k, id, DeathCause::Age);
            }
            let next = self.patriarch_candidate(k);
            if let Some(nid) = next {
                let mut r = self.rel_rng(k as u64 ^ 0xA1);
                let d = now + r.range(ELDER_LIFE_MS.0, ELDER_LIFE_MS.1);
                self.make_patriarch(k, nid, d);
            } else if self.kingdoms[k].religion == ReligionState::OrthodoxIndependent {
                self.kingdoms[k].religion = ReligionState::OrthodoxDependent;
                self.refresh(t);
            }
            self.rel_event(ReligionEvent::PatriarchDied {
                kingdom: k,
                replaced: next.is_some(),
            });
        }
    }

    // -----------------------------------------------------------------------------------------
    // джихад
    // -----------------------------------------------------------------------------------------

    /// Джихад — мусульманам и только для обороны: война с неверным, начатая им (или без записи о начале).
    pub fn jihad_allowed(&self, k: usize) -> Result<(), RelError> {
        if self.kingdoms[k].religion != ReligionState::Muslim {
            return Err(RelError::WrongFaith);
        }
        if self.religion.jihads.contains_key(&k) {
            return Err(RelError::Busy);
        }
        if self.defending_from_infidel(k) {
            Ok(())
        } else {
            Err(RelError::NotDefending)
        }
    }

    fn defending_from_infidel(&self, k: usize) -> bool {
        self.wars.iter().any(|&(a, b)| {
            let o = if a == k {
                b
            } else if b == k {
                a
            } else {
                return false;
            };
            self.kingdoms[o].religion.faith() != Faith::Muslim && !self.war_started_by(k, o)
        })
    }

    /// Объявить джихад: `MuslimJihadPiety` + `MuslimJihadGold`; благочестие перестаёт приходить, Сила −1.
    pub fn declare_jihad(&mut self, t: &SimTables, k: usize) -> Result<(), RelError> {
        self.jihad_allowed(k)?;
        let rt = RelTables::from_sim(t);
        self.spend(k, rt.jihad_gold, rt.jihad_piety)?;
        let now = self.tick_time_ms();
        let mut r = self.rel_rng(k as u64 ^ 0x90);
        let j = Jihad {
            since_ms: now,
            next_spawn_ms: now + r.range(rt.jihad_ms.0, rt.jihad_ms.1),
            next_mosque_ms: now + r.range(rt.jihad_mosque_ms.0, rt.jihad_mosque_ms.1),
            next_kp_ms: now + JIHAD_KP_EVERY_MS,
            spawned: 0,
        };
        self.religion.jihads.insert(k, j);
        self.add_kp(k, -1);
        self.rel_event(ReligionEvent::JihadDeclared { kingdom: k });
        self.refresh(t);
        Ok(())
    }

    pub fn end_jihad(&mut self, t: &SimTables, k: usize) {
        if self.religion.jihads.remove(&k).is_some() {
            self.rel_event(ReligionEvent::JihadEnded { kingdom: k });
            self.refresh(t);
        }
    }

    /// Воины джихада для армейского слоя (Q14 забирает и ставит отряды на карту).
    pub fn take_jihad_spawns(&mut self) -> Vec<JihadSpawn> {
        std::mem::take(&mut self.religion.jihad_spawns)
    }

    /// Провинция, где «неверные на нашей земле»: граничит с землёй неверного врага; иначе любая своя.
    fn jihad_province(&self, k: usize, roll: u64) -> Option<ProvinceId> {
        let own = &self.kingdoms[k].provinces;
        if own.is_empty() {
            return None;
        }
        let enemy = |o: usize| {
            o != k && self.at_war(k, o) && self.kingdoms[o].religion.faith() != Faith::Muslim
        };
        let adj = &self.diplomacy.adjacency;
        let front: Vec<ProvinceId> = own
            .iter()
            .copied()
            .filter(|&id| {
                adj.get(idx(id)).is_some_and(|ns| {
                    ns.iter().any(|&n| {
                        self.province(n as ProvinceId)
                            .and_then(|p| p.owner)
                            .is_some_and(enemy)
                    })
                })
            })
            .collect();
        let pool = if front.is_empty() { own.clone() } else { front };
        Some(pool[(roll % pool.len() as u64) as usize])
    }

    fn jihad_tick(&mut self, t: &SimTables, now: u64) {
        let rt = RelTables::from_sim(t);
        let keys: Vec<usize> = self.religion.jihads.keys().copied().collect();
        for k in keys {
            if !self.alive(k)
                || self.kingdoms[k].religion != ReligionState::Muslim
                || !self.defending_from_infidel(k)
            {
                self.end_jihad(t, k);
                continue;
            }
            let mut j = self.religion.jihads[&k].clone();
            let mut r = self.rel_rng(k as u64 ^ 0x91);
            while j.next_spawn_ms <= now {
                j.next_spawn_ms += r.range(rt.jihad_ms.0, rt.jihad_ms.1).max(1);
                if let Some(id) = self.jihad_province(k, r.next_u64()) {
                    self.push_spawn(JihadSpawn {
                        kingdom: k,
                        province: id as u16,
                        at_mosque: false,
                        radius_px: rt.jihad_range,
                        at_ms: now,
                    });
                    j.spawned += 1;
                }
            }
            while j.next_mosque_ms <= now {
                j.next_mosque_ms += r.range(rt.jihad_mosque_ms.0, rt.jihad_mosque_ms.1).max(1);
                let mosques: Vec<ProvinceId> = self.kingdoms[k]
                    .provinces
                    .iter()
                    .copied()
                    .filter(|&id| self.has_mosque(t, id))
                    .collect();
                for id in mosques {
                    self.push_spawn(JihadSpawn {
                        kingdom: k,
                        province: id as u16,
                        at_mosque: true,
                        radius_px: 0,
                        at_ms: now,
                    });
                    j.spawned += 1;
                }
            }
            while j.next_kp_ms <= now {
                j.next_kp_ms += JIHAD_KP_EVERY_MS;
                self.add_kp(k, -1);
            }
            self.religion.jihads.insert(k, j);
        }
    }

    fn push_spawn(&mut self, s: JihadSpawn) {
        if self.religion.jihad_spawns.len() < JIHAD_PENDING_CAP as usize {
            self.religion.jihad_spawns.push(s);
        }
    }

    // -----------------------------------------------------------------------------------------
    // хуки ядра
    // -----------------------------------------------------------------------------------------

    /// `declare_war`: запомнить, кто начал (кроме войны похода — она «по благословению»).
    pub(crate) fn religion_on_war(&mut self, a: usize, b: usize) {
        let crusade = self
            .religion
            .crusade
            .as_ref()
            .is_some_and(|c| c.leader == a && c.target == b);
        if !crusade {
            self.religion.war_starters.insert((a, b));
        }
    }

    /// `make_peace`: запись о начале войны снимается.
    pub(crate) fn religion_on_peace(&mut self, a: usize, b: usize) {
        self.religion.war_starters.remove(&(a, b));
        self.religion.war_starters.remove(&(b, a));
    }

    /// `conquer`: обращение в провинции прерывается; взят последний город папства — папство уничтожено,
    /// католики к захватчику `rc_pe_gfp_lpr` (−800).
    pub(crate) fn religion_on_capture(
        &mut self,
        t: &SimTables,
        id: ProvinceId,
        new_owner: usize,
        old: Option<usize>,
    ) {
        self.religion
            .conversions
            .retain(|c| c.province != id as u16);
        if let Some(p) = self.provinces.get_mut(idx(id)) {
            p.mood.converting = false;
        }
        let pa = self.kingdom_index(PAPACY_KEY);
        if old.is_some()
            && old == pa
            && pa.is_some_and(|p| !self.alive(p))
            && !self.religion.papacy_destroyed
        {
            self.religion.papacy_destroyed = true;
            let rt = RelTables::from_sim(t);
            self.catholics_add(new_owner, rt.rome_destroyed, true);
            self.religion.crusade = None;
            self.religion.crusade_offer = None;
            self.rel_event(ReligionEvent::PapacyDestroyed { by: new_owner });
        }
    }

    // -----------------------------------------------------------------------------------------
    // такт
    // -----------------------------------------------------------------------------------------

    /// Такт веры (из `SimWorld::tick`): обращения, соборы, язычники, счёт отлучения, папа, походы,
    /// патриархи, джихады.
    pub fn religion_tick(&mut self, t: &SimTables) {
        if !self.religion.ready {
            self.init_religion(t);
        }
        let now = self.tick_time_ms();
        self.conversion_tick(t, now);
        self.cathedral_tick(t, now);
        self.excom_tick(t, now);
        self.pope_tick(t, now);
        self.crusade_tick(t, now);
        self.patriarch_tick(t, now);
        self.jihad_tick(t, now);
    }

    fn conversion_tick(&mut self, t: &SimTables, now: u64) {
        let rt = RelTables::from_sim(t);
        let due: Vec<Conversion> = self
            .religion
            .conversions
            .iter()
            .filter(|c| c.done_ms <= now)
            .cloned()
            .collect();
        self.religion.conversions.retain(|c| c.done_ms > now);
        for c in due {
            let id = c.province as ProvinceId;
            let i = idx(id);
            self.provinces[i].mood.converting = false;
            let p = &self.provinces[i];
            if p.owner != Some(c.kingdom) || p.governor != Some(c.knight) {
                self.refresh(t);
                continue;
            }
            let Some(stars) = self.kingdoms[c.kingdom]
                .court
                .get(c.knight)
                .map(|k| k.stars)
            else {
                continue;
            };
            let s = self.king_religion(c.kingdom);
            let mut r = self.rel_rng(c.province as u64);
            if !r.chance_pct(convert_fail_pct(&rt, stars, s)) {
                if let Some(kn) = self.kingdoms[c.kingdom].court.get_mut(c.knight) {
                    kn.stars = (kn.stars + 1).min(5);
                }
                self.set_faith(t, id, c.faith, ConvertedBy::Cleric);
                continue;
            }
            let died = r.chance_pct(convert_kill_pct(&rt, stars, s));
            if died {
                self.knight_killed(t, c.kingdom, c.knight, DeathCause::Martyred);
            }
            self.rel_event(ReligionEvent::ConversionFailed {
                kingdom: c.kingdom,
                province: c.province,
                cleric_died: died,
            });
            self.refresh(t);
        }
    }

    /// Собор обращает свою провинцию (раз в 10–30 мин, 20 % за звезду таланта); языческая провинция
    /// принимает веру владельца (раз в 3–5 мин, 30 % + 10 % за звезду).
    fn cathedral_tick(&mut self, t: &SimTables, now: u64) {
        let rt = RelTables::from_sim(t);
        let np = self.provinces.len();
        if self.religion.cc_next_ms.len() < np {
            self.religion.cc_next_ms.resize(np, 0);
            self.religion.pagan_next_ms.resize(np, 0);
        }
        for i in 0..np {
            let p = &self.provinces[i];
            let Some(k) = p.owner else { continue };
            let id = p.id;
            let f = self.kingdoms[k].religion.faith();
            if p.faith == f || self.conversion_of(id).is_some() {
                continue;
            }
            let pagan_province = p.faith == Faith::Pagan;
            if self.has_cathedral(t, id, f) {
                if self.religion.cc_next_ms[i] == 0 {
                    let mut r = self.rel_rng(i as u64 ^ 0x10_000);
                    self.religion.cc_next_ms[i] = now + r.range(rt.cc_ms.0, rt.cc_ms.1);
                } else if now >= self.religion.cc_next_ms[i] {
                    let mut r = self.rel_rng(i as u64 ^ 0x11_000);
                    self.religion.cc_next_ms[i] = now + r.range(rt.cc_ms.0, rt.cc_ms.1);
                    if r.chance_pct(cathedral_pct(&rt, self.king_religion(k))) {
                        self.set_faith(t, id, f, ConvertedBy::Cathedral);
                        continue;
                    }
                }
            } else {
                self.religion.cc_next_ms[i] = 0;
            }
            if pagan_province && f != Faith::Pagan {
                if self.religion.pagan_next_ms[i] == 0 {
                    let mut r = self.rel_rng(i as u64 ^ 0x20_000);
                    self.religion.pagan_next_ms[i] = now + r.range(rt.pagan_ms.0, rt.pagan_ms.1);
                } else if now >= self.religion.pagan_next_ms[i] {
                    let mut r = self.rel_rng(i as u64 ^ 0x21_000);
                    self.religion.pagan_next_ms[i] = now + r.range(rt.pagan_ms.0, rt.pagan_ms.1);
                    if r.chance_pct(pagan_join_pct(&rt, self.king_religion(k))) {
                        self.set_faith(t, id, f, ConvertedBy::PaganJoin);
                    }
                }
            }
        }
    }
}
