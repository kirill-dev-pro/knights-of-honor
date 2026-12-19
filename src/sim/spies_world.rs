//! Миссии шпионов на мире кампании (Q13): попытка миссии, её последствия, поимка, повторная засылка,
//! пытка и выкуп по замерам Q23e. ИИ и таймеры — [`super::spies_ai`]. Формулы — [`super::spies`].
//!
//! Попытка идёт сразу по приказу (`MISSION_TIMING`): бросок успеха, при провале — бросок поимки
//! `c1 − звёзды × c2` (в 1.05 ИИ ловит чужих шпионов только на проваленных миссиях, exe-notes §16).
//! После каждой попытки и после внедрения шпион 60 с не готов к новой (`spyreadytime`).

use crate::data::politmap::ProvinceId;

use super::court::{KnightId, Prisoner, RoyalRole, Task};
use super::diplomacy::{DiplTables, gift_price};
use super::family::MemberId;
use super::family_world::Post;
use super::knights::KnightTables;
use super::knights_spies::{SpyMission, SpyRole};
use super::knights_world::{CourtEvent, DeathCause};
use super::rng::{SimRng, Stream};
use super::spies::{
    LogEntry, LogKind, MissionId, MissionInputs, Outcome, REINFILTRATE_ARREST_OF_101, SPY_READY_MS,
    STEAL_PER_MILLE, TORTURE_CONFESS_OF_101, TORTURE_DEATH_OF_101, TORTURE_DEATH_REL, TORTURE_KP,
    TORTURE_MAX, TORTURE_REL, caught_pct, effective_role, pkey, ransom_grade, skey, success_pct,
};
use super::tables::{Faith, Profession, ReligionState, SimTables};
use super::treasury::treasury_cap;
use super::world::{ActionError, SimEvent, SimWorld};

/// События шпионской службы (в общий поток [`SimEvent::Spy`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpyEvent {
    /// Попытка миссии нашего шпиона `knight` при дворе `target`.
    Mission {
        kingdom: usize,
        knight: KnightId,
        target: usize,
        mission: MissionId,
        outcome: Outcome,
    },
    /// Шпиона схватили при засылке ко двору, где он уже попадался.
    Rearrested {
        kingdom: usize,
        knight: KnightId,
        target: usize,
    },
    /// Вход Q14: все армии державы `kingdom` взбунтовались (шпион державы `by`).
    ArmiesRevolt {
        kingdom: usize,
        by: usize,
    },
    /// Вход Q14: мятежный маршал-шпион державы `owner` (мятеж в `host`) вторгается в `against`.
    Invasion {
        owner: usize,
        host: usize,
        against: usize,
    },
    /// Вход Q12: папа-марионетка (держава `pope_of`) зовёт в поход против `against` по воле `by`.
    CrusadeCalled {
        pope_of: usize,
        against: usize,
        by: usize,
    },
    /// Вход Q12: крестоносец-шпион увёл поход державы `kingdom`.
    CrusadeDiverted {
        kingdom: usize,
        by: usize,
    },
    Excommunicated {
        kingdom: usize,
        by: usize,
    },
    /// Шпион державы `owner` стал королём-марионеткой державы `kingdom`.
    PuppetKing {
        kingdom: usize,
        owner: usize,
    },
    /// Город (провинция) перешёл к хозяину шпиона.
    TownHanded {
        province: ProvinceId,
        from: usize,
        to: usize,
    },
    /// Марионетка отдала все земли хозяину (корона или аннексия).
    LandsHanded {
        from: usize,
        to: usize,
    },
}

impl SimWorld {
    pub(crate) fn spy_event(&mut self, e: SpyEvent) {
        self.events.push(SimEvent::Spy(e));
    }

    // -----------------------------------------------------------------------------------------
    // чтение
    // -----------------------------------------------------------------------------------------

    /// Личина шпиона: двор и рыцарь, под которым он служит.
    pub fn spy_cover(&self, k: usize, id: KnightId) -> Option<(usize, KnightId)> {
        match self.kingdoms.get(k)?.court.get(id)?.task {
            Task::Infiltrated { target, puppet } => Some((target, puppet)),
            _ => None,
        }
    }

    /// Роль внедрённого шпиона (по личине; мятежный маршал — `rebel`).
    pub fn spy_role(&self, k: usize, id: KnightId) -> Option<SpyRole> {
        let (target, puppet) = self.spy_cover(k, id)?;
        let face = self.kingdoms[target].court.get(puppet)?;
        Some(effective_role(&self.spies, k, id, SpyRole::of(face)))
    }

    /// Приказы внедрённого шпиона: раздел `spy_<роль>` `menu.in2` (вместе с «Идти» — Q14).
    pub fn spy_orders<'a>(&self, kt: &'a KnightTables, k: usize, id: KnightId) -> &'a [String] {
        self.spy_role(k, id)
            .and_then(|r| kt.menus.get(&r.menu_key()))
            .map_or(&[], |v| v.as_slice())
    }

    /// Миссии внедрённого шпиона в порядке `menu.in2`.
    pub fn spy_missions(&self, kt: &KnightTables, k: usize, id: KnightId) -> Vec<MissionId> {
        self.spy_orders(kt, k, id)
            .iter()
            .filter_map(|o| MissionId::parse(o))
            .collect()
    }

    /// Наши шпионы под личиной при дворе `target`.
    pub fn spies_at(&self, k: usize, target: usize) -> Vec<KnightId> {
        self.kingdoms[k]
            .court
            .knights
            .iter()
            .filter(|(_, kn)| matches!(kn.task, Task::Infiltrated { target: t, .. } if t == target))
            .map(|(&id, _)| id)
            .collect()
    }

    /// Сколько ещё ждать готовности шпиона, мс (0 — готов).
    pub fn spy_ready_in_ms(&self, k: usize, id: KnightId) -> u64 {
        self.spies
            .ready_ms
            .get(&skey(k, id))
            .map_or(0, |&r| r.saturating_sub(self.clock.game_ms))
    }

    /// Чужие шпионы, о которых держава `k` знает: раскрытые пленники и чьи шпионы у неё в тюрьме.
    pub fn known_spy_prisoners(&self, k: usize) -> Vec<usize> {
        self.kingdoms[k]
            .court
            .prisoners
            .iter()
            .enumerate()
            .filter(|(_, p)| p.spy)
            .map(|(i, _)| i)
            .collect()
    }

    fn mission_def(kt: &KnightTables, id: MissionId) -> Result<&SpyMission, ActionError> {
        kt.missions
            .iter()
            .find(|m| m.id == id.key())
            .ok_or(ActionError::NothingToDo)
    }

    /// Провинция, с которой работает шпион-наместник (сдать город, отложиться) или клирик (ересь,
    /// своя вера): управляемая личиной, иначе для веры — столица цели (`HERESY_PROVINCE`).
    pub fn spy_province(
        &self,
        id: MissionId,
        target: usize,
        puppet: KnightId,
    ) -> Option<ProvinceId> {
        let gov = self.governed_by(target, puppet);
        match id {
            MissionId::HandTownKeys | MissionId::RaiseIndependance => gov,
            MissionId::SpreadHeresy | MissionId::SpreadReligion => gov.or_else(|| {
                self.kingdoms[target]
                    .capital
                    .filter(|c| self.province(*c).is_some_and(|p| p.owner == Some(target)))
                    .or_else(|| self.kingdoms[target].provinces.first().copied())
            }),
            _ => None,
        }
    }

    fn free_kingdom_for(&self, pid: ProvinceId) -> Option<usize> {
        let free: Vec<usize> = (0..self.kingdoms.len())
            .filter(|&k| {
                self.kingdoms[k].provinces.is_empty() && self.kingdoms[k].court.occupied() < 9
            })
            .collect();
        free.iter()
            .copied()
            .find(|&k| self.kingdoms[k].capital == Some(pid))
            .or(free.first().copied())
    }

    /// Жертва «Убить члена семьи»: старший сын, иначе первый ребёнок, иначе королева.
    pub fn assassination_target(&self, e: usize) -> Option<MemberId> {
        let f = &self.kingdoms[e].court.family;
        f.children
            .iter()
            .find(|c| c.sex == super::family::Sex::Male)
            .or(f.children.first())
            .map(|c| c.id)
            .or(f.queen.as_ref().map(|q| q.id))
    }

    /// Проверка условий миссии и входы формул. `third` — третья держава (выбранная на карте).
    pub fn mission_inputs(
        &self,
        t: &SimTables,
        kt: &KnightTables,
        k: usize,
        id: KnightId,
        mission: MissionId,
        third: Option<usize>,
    ) -> Result<MissionInputs, ActionError> {
        let spy = self.kingdoms[k]
            .court
            .get(id)
            .ok_or(ActionError::NoKnight)?;
        let (e, puppet) = self.spy_cover(k, id).ok_or(ActionError::Busy)?;
        let face = self.kingdoms[e]
            .court
            .get(puppet)
            .ok_or(ActionError::NoKnight)?;
        if !self.spy_missions(kt, k, id).contains(&mission) {
            return Err(ActionError::WrongProfession);
        }
        let ready = self.spy_ready_in_ms(k, id);
        if ready > 0 {
            return Err(ActionError::Cooldown {
                ready_ms: self.clock.game_ms + ready,
            });
        }
        Self::mission_def(kt, mission)?;
        let alive_third = |x: Option<usize>| -> Result<usize, ActionError> {
            match x {
                Some(o) if self.alive(o) && o != e => Ok(o),
                _ => Err(ActionError::NoProvince),
            }
        };
        use MissionId as M;
        match mission {
            M::SignPeace if !self.at_war(k, e) => return Err(ActionError::NothingToDo),
            M::HandTownKeys | M::RaiseIndependance => {
                let pid = self
                    .spy_province(mission, e, puppet)
                    .ok_or(ActionError::NothingToDo)?;
                if mission == M::RaiseIndependance && self.free_kingdom_for(pid).is_none() {
                    return Err(ActionError::NothingToDo);
                }
            }
            M::SpreadHeresy | M::SpreadReligion => {
                let pid = self
                    .spy_province(mission, e, puppet)
                    .ok_or(ActionError::NoProvince)?;
                let f = self
                    .province(pid)
                    .map(|p| p.faith)
                    .ok_or(ActionError::NoProvince)?;
                let want = if mission == M::SpreadHeresy {
                    Faith::Pagan
                } else {
                    self.kingdoms[k].religion.faith()
                };
                if f == want {
                    return Err(ActionError::AlreadyHave);
                }
            }
            M::KillPrince if self.assassination_target(e).is_none() => {
                return Err(ActionError::NothingToDo);
            }
            M::KillKing
                if self.kingdoms[e].court.family.king.is_none()
                    && self.kingdoms[e].court.king().is_none() =>
            {
                return Err(ActionError::NothingToDo);
            }
            M::ArrangeAnexion => {
                let smaller = self.kingdoms[e].provinces.len() < self.kingdoms[k].provinces.len();
                if !(smaller || self.kingdoms[e].suzerain == Some(k)) {
                    return Err(ActionError::NothingToDo);
                }
            }
            M::StealTreasury if self.kingdoms[e].treasury.gold <= 0 => {
                return Err(ActionError::NothingToDo);
            }
            M::TradeScandal if self.kingdoms[e].routes.is_empty() => {
                return Err(ActionError::NothingToDo);
            }
            M::Excomunicate => {
                let o = alive_third(third)?;
                if self.kingdoms[o].religion != ReligionState::Catholic {
                    return Err(ActionError::NothingToDo);
                }
            }
            M::PreachCrusade => {
                alive_third(third)?;
            }
            M::DeclareWar => {
                let o = alive_third(third)?;
                if o == k || self.at_war(e, o) || self.is_vassal(e) || self.is_vassal(o) {
                    return Err(ActionError::NothingToDo);
                }
            }
            M::HandCrown if face.royal_role != Some(RoyalRole::King) => {
                return Err(ActionError::WrongProfession);
            }
            _ => {}
        }

        let ours = self.spies_at(k, e);
        let court = &self.kingdoms[k].court;
        let all_stars: i64 = ours
            .iter()
            .filter_map(|&s| court.get(s))
            .map(|s| s.stars as i64)
            .sum();
        let num_marshals = ours
            .iter()
            .filter(|&&s| self.spy_role(k, s) == Some(SpyRole::Marshal))
            .count() as i64;
        let fam_bonus = self.espionage_bonus_pct(k, Some(e))
            - super::family::ESPIONAGE_PCT_PER_STAR
                * self.king_talent(k, super::family::Talent::Espionage) as i64;
        let mut inp = MissionInputs {
            stars: spy.stars,
            all_stars,
            num_spies: ours.len() as i64,
            num_marshals,
            king_skill: self.king_talent(k, super::family::Talent::Espionage) as i64,
            victim_king_skill: self.king_talent(e, super::family::Talent::Espionage) as i64,
            bonus_pct: self.advantage_effects(t, k).spy_success_pct + fam_bonus,
            in_peace: !self.at_war(k, e),
            relation: self.relation(e, k) as i64,
            king_stars: face.stars as i64,
            ..Default::default()
        };
        if let Some(pid) = self.spy_province(mission, e, puppet)
            && let Some(p) = self.province(pid)
        {
            inp.happiness = p.happiness.total();
            inp.nostalgia = p.mood.nostalgia.value > 0;
            inp.different_religion = p.faith != self.kingdoms[k].religion.faith();
            inp.castle_level = p.town.castle_level() as i64;
        }
        Ok(inp)
    }

    /// Шансы попытки: (успех %, поимка при провале %).
    pub fn mission_odds(
        &self,
        t: &SimTables,
        kt: &KnightTables,
        k: usize,
        id: KnightId,
        mission: MissionId,
        third: Option<usize>,
    ) -> Result<(i64, i64), ActionError> {
        let inp = self.mission_inputs(t, kt, k, id, mission, third)?;
        let m = Self::mission_def(kt, mission)?;
        Ok((success_pct(mission, m, &inp), caught_pct(m, inp.stars)))
    }

    // -----------------------------------------------------------------------------------------
    // попытка миссии
    // -----------------------------------------------------------------------------------------

    /// Приказ шпиону: попытка миссии. Успех — последствия сразу; провал — шанс поимки.
    pub fn spy_mission(
        &mut self,
        t: &SimTables,
        kt: &KnightTables,
        k: usize,
        id: KnightId,
        mission: MissionId,
        third: Option<usize>,
    ) -> Result<Outcome, ActionError> {
        let inp = self.mission_inputs(t, kt, k, id, mission, third)?;
        let m = Self::mission_def(kt, mission)?.clone();
        let (e, puppet) = self.spy_cover(k, id).unwrap();
        let now = self.clock.game_ms;
        let succ = success_pct(mission, &m, &inp);
        let catch = caught_pct(&m, inp.stars);
        let mi = MissionId::ALL.iter().position(|x| *x == mission).unwrap() as u64;
        let mut rng = SimRng::stream(
            self.seed,
            Stream::SpyMissions,
            ((k as u64) << 48) ^ ((id as u64) << 32) ^ (mi << 24) ^ (now / 1000),
        );
        let spy_name = self.kingdoms[k].court.get(id).unwrap().name.clone();
        let puppet_name = self.kingdoms[e].court.get(puppet).unwrap().name.clone();
        let success = mission != MissionId::Defect && rng.chance_pct(succ);
        let outcome = if success {
            Outcome::Success
        } else if rng.chance_pct(catch) {
            Outcome::Caught
        } else if mission == MissionId::Defect {
            Outcome::Success
        } else {
            Outcome::Failed
        };
        self.spies.push_log(LogEntry {
            at_ms: now,
            owner: k,
            target: e,
            kind: LogKind::Mission {
                mission,
                outcome,
                success_pct: if mission == MissionId::Defect {
                    100 - catch
                } else {
                    succ
                },
                caught_pct: catch,
            },
            spy_name,
            puppet_name,
        });
        self.spy_event(SpyEvent::Mission {
            kingdom: k,
            knight: id,
            target: e,
            mission,
            outcome,
        });
        match outcome {
            Outcome::Caught => self.spy_caught(t, k, id),
            Outcome::Failed => {
                self.spies.ready_ms.insert(skey(k, id), now + SPY_READY_MS);
            }
            Outcome::Success => {
                self.spies.ready_ms.insert(skey(k, id), now + SPY_READY_MS);
                self.mission_effect(t, &m, mission, k, id, e, puppet, third, &mut rng);
                if mission.ends_cover() {
                    self.spy_home(k, id);
                }
            }
        }
        self.refresh(t);
        Ok(outcome)
    }

    /// Шпион возвращается ко двору хозяина; личина при чужом дворе исчезает.
    pub(crate) fn spy_home(&mut self, k: usize, id: KnightId) {
        self.leave_abroad(k, id);
        if let Some(kn) = self.kingdoms[k].court.get_mut(id) {
            kn.task = Task::Court;
        }
        self.spies.forget(k, id);
    }

    /// Провал с поимкой: личина снимается, шпион — в тюрьму двора (или смерть, если мест нет).
    pub(crate) fn spy_caught(&mut self, t: &SimTables, k: usize, id: KnightId) {
        let Some((e, puppet)) = self.spy_cover(k, id) else {
            return;
        };
        let now = self.clock.game_ms;
        let face = self.kingdoms[e]
            .court
            .remove(puppet)
            .unwrap_or_else(|| self.kingdoms[k].court.get(id).cloned().unwrap_or_default());
        self.release_duties(e, puppet);
        self.spies.forget(k, id);
        self.jail_spy(t, e, k, id, face, now);
    }

    #[allow(clippy::too_many_arguments)]
    fn mission_effect(
        &mut self,
        t: &SimTables,
        m: &SpyMission,
        mission: MissionId,
        k: usize,
        id: KnightId,
        e: usize,
        puppet: KnightId,
        third: Option<usize>,
        rng: &mut SimRng,
    ) {
        use MissionId as M;
        let _ = rng;
        match mission {
            M::SignPeace => {
                if self.at_war(k, e) {
                    self.make_peace(t, k, e);
                }
            }
            M::ArmyRevolt => {
                self.spies.rebels.insert(skey(k, id));
                self.spies.army_revolts.push((e, k));
                self.spy_event(SpyEvent::ArmiesRevolt { kingdom: e, by: k });
            }
            M::Defect => {}
            M::HandTownKeys => {
                if let Some(pid) = self.spy_province(mission, e, puppet)
                    && self.conquer(t, pid, k).is_ok()
                {
                    self.spy_event(SpyEvent::TownHanded {
                        province: pid,
                        from: e,
                        to: k,
                    });
                }
            }
            M::RaiseIndependance => {
                let Some(pid) = self.spy_province(mission, e, puppet) else {
                    return;
                };
                let Some(n) = self.free_kingdom_for(pid) else {
                    return;
                };
                if self.conquer(t, pid, n).is_err() {
                    return;
                }
                self.kingdoms[n].capital = Some(pid);
                // личина уходит со двора цели и садится на трон новой державы
                let Some(mut face) = self.kingdoms[e].court.remove(puppet) else {
                    return;
                };
                self.release_duties(e, puppet);
                face.royal = true;
                face.royal_role = Some(RoyalRole::King);
                face.task = Task::Court;
                face.spy_of = Some((k, id));
                let Ok(new_id) = self.kingdoms[n].court.add(face) else {
                    return;
                };
                if let Some(kn) = self.kingdoms[k].court.get_mut(id) {
                    kn.task = Task::Infiltrated {
                        target: n,
                        puppet: new_id,
                    };
                }
                self.spy_event(SpyEvent::PuppetKing {
                    kingdom: n,
                    owner: k,
                });
            }
            M::KillPrince => {
                if let Some(mid) = self.assassination_target(e) {
                    self.assassinate(t, e, mid);
                }
            }
            M::KillKing => {
                if let Some(mid) = self.kingdoms[e].court.family.king.as_ref().map(|m| m.id) {
                    self.assassinate(t, e, mid);
                } else if let Some(kid) = self.kingdoms[e].court.king() {
                    self.knight_killed(t, e, kid, DeathCause::Assassinated);
                }
            }
            M::NastyGossips => {
                self.diplomacy.relations.add(e, k, m.param("p1"));
                self.break_all(t, e, k);
            }
            M::SpreadHeresy | M::SpreadReligion => {
                let faith = if mission == M::SpreadHeresy {
                    Faith::Pagan
                } else {
                    self.kingdoms[k].religion.faith()
                };
                if let Some(pid) = self.spy_province(mission, e, puppet)
                    && let Some(p) = self.provinces.get_mut(pid as usize - 1)
                {
                    p.faith = faith;
                }
            }
            M::PropagadeCulture => {
                let (p1, p2) = (m.param("p1"), m.param("p2"));
                let n = self.kingdoms[e].provinces.len() as i64;
                for pid in self.kingdoms[e].provinces.clone() {
                    if let Some(p) = self.provinces.get_mut(pid as usize - 1) {
                        p.mood.nostalgia.add(p1);
                    }
                }
                let tr = &mut self.kingdoms[e].treasury;
                tr.books = (tr.books - p2 * n).max(0);
            }
            M::StealTreasury => {
                let stars = self.kingdoms[k].court.get(id).map_or(0, |s| s.stars) as i64;
                let gold = self.kingdoms[e].treasury.gold.max(0);
                let amount = gold * (STEAL_PER_MILLE.0 + STEAL_PER_MILLE.1 * stars) / 1000;
                self.kingdoms[e].treasury.gold -= amount;
                self.kingdoms[k].treasury.gold += amount;
            }
            M::TradeScandal => {
                self.kingdoms[e].routes.clear();
            }
            M::ArrangeAnexion => {
                for pid in self.kingdoms[e].provinces.clone() {
                    let _ = self.conquer(t, pid, k);
                }
                self.spy_event(SpyEvent::LandsHanded { from: e, to: k });
            }
            M::Invade => {
                let against = third
                    .filter(|&o| self.alive(o) && o != k)
                    .or_else(|| self.most_hated(k, &[e]))
                    .unwrap_or(e);
                self.spies.invasions.push((k, e, against));
                self.spy_event(SpyEvent::Invasion {
                    owner: k,
                    host: e,
                    against,
                });
            }
            M::Excomunicate => {
                if let Some(o) = third {
                    self.kingdoms[o].religion = ReligionState::CatholicExcommunicated;
                    self.spy_event(SpyEvent::Excommunicated { kingdom: o, by: k });
                }
            }
            M::PreachCrusade => {
                if let Some(o) = third {
                    self.spies.crusade_calls.push((e, o, k));
                    self.spy_event(SpyEvent::CrusadeCalled {
                        pope_of: e,
                        against: o,
                        by: k,
                    });
                }
            }
            M::DivertCrusade => {
                self.spies.crusades_diverted.push((e, k));
                self.spy_event(SpyEvent::CrusadeDiverted { kingdom: e, by: k });
            }
            M::DeclareWar => {
                if let Some(o) = third {
                    let _ = self.dipl_declare_war(t, e, o);
                }
            }
            M::HandCrown => {
                for pid in self.kingdoms[e].provinces.clone() {
                    let _ = self.conquer(t, pid, k);
                }
                self.spy_event(SpyEvent::LandsHanded { from: e, to: k });
            }
        }
    }

    /// Убить члена семьи `m` державы `e`: рыцарь — через двор, иначе — в очередь смертей семьи
    /// (наследование и траур — `family_update`, Q10).
    pub(crate) fn assassinate(&mut self, t: &SimTables, e: usize, m: MemberId) {
        match self.member_post(e, m) {
            Some(Post::Court(kid)) => {
                self.knight_killed(t, e, kid, DeathCause::Assassinated);
            }
            Some(Post::Reserve(i)) => {
                self.kingdoms[e].court.reserve.remove(i);
                self.kingdoms[e]
                    .court
                    .family
                    .deaths
                    .push((m, DeathCause::Assassinated));
            }
            None => {
                let f = &mut self.kingdoms[e].court.family;
                if f.queen.as_ref().is_some_and(|q| q.id == m) {
                    f.queen = None;
                } else {
                    f.deaths.push((m, DeathCause::Assassinated));
                }
            }
        }
    }

    /// Самая ненавистная живая держава для `k` (сначала враги по войне), кроме `skip`.
    pub fn most_hated(&self, k: usize, skip: &[usize]) -> Option<usize> {
        (0..self.kingdoms.len())
            .filter(|&o| o != k && self.alive(o) && !skip.contains(&o))
            .min_by_key(|&o| (!self.at_war(k, o), self.relation(k, o), o))
    }

    // -----------------------------------------------------------------------------------------
    // засылка с проверкой «прежних преступлений»
    // -----------------------------------------------------------------------------------------

    /// Заслать шпиона (`infiltrate`, Q9) с проверкой Q23e: ко двору, где шпион уже попадался, при
    /// участии игрока — арест 74 % «за прежние преступления». `Ok(false)` — схвачен.
    pub fn send_spy(
        &mut self,
        t: &SimTables,
        k: usize,
        id: KnightId,
        target: usize,
    ) -> Result<bool, ActionError> {
        let kn = self.kingdoms[k]
            .court
            .get(id)
            .ok_or(ActionError::NoKnight)?;
        let burned = kn.burned.contains(&target);
        let involves_player = self.player == Some(k) || self.player == Some(target);
        self.infiltrate(k, id, target)?;
        if burned && involves_player {
            let now = self.clock.game_ms;
            let mut rng = SimRng::stream(
                self.seed,
                Stream::SpyMissions,
                (3 << 60) ^ ((k as u64) << 40) ^ ((id as u64) << 20) ^ (now / 1000),
            );
            if rng.below(101) < REINFILTRATE_ARREST_OF_101 {
                let face = self.kingdoms[k].court.get(id).cloned().unwrap_or_default();
                self.kingdoms[target]
                    .court
                    .infiltrators
                    .retain(|i| !(i.kingdom == k && i.knight == id));
                let spy_name = face.name.clone();
                self.jail_spy(t, target, k, id, face, now);
                self.spies.push_log(LogEntry {
                    at_ms: now,
                    owner: k,
                    target,
                    kind: LogKind::Rearrested,
                    spy_name: spy_name.clone(),
                    puppet_name: spy_name,
                });
                self.spy_event(SpyEvent::Rearrested {
                    kingdom: k,
                    knight: id,
                    target,
                });
                self.refresh(t);
                return Ok(false);
            }
        }
        Ok(true)
    }

    // -----------------------------------------------------------------------------------------
    // пленники: пытка и выкуп по замерам Q23e
    // -----------------------------------------------------------------------------------------

    /// Пленник сидит под чужой личиной (подменённый рыцарь нашего двора), а не как сам шпион из очереди.
    pub fn prisoner_is_disguise(&self, p: &Prisoner) -> bool {
        p.spy
            && p.origin.is_some_and(|(o, id)| {
                self.kingdoms[o]
                    .court
                    .get(id)
                    .is_some_and(|kn| kn.name != p.knight.name || kn.portrait != p.knight.portrait)
            })
    }

    /// Сколько раз уже пытали пленника `pi` тюрьмы `k`.
    pub fn tortures_of(&self, k: usize, pi: usize) -> u32 {
        self.kingdoms[k]
            .court
            .prisoners
            .get(pi)
            .and_then(|p| p.origin)
            .and_then(|(o, id)| self.spies.tortures.get(&pkey(k, o, id)).copied())
            .unwrap_or(0)
    }

    /// Пытка (exe `FUN_0064a710`, Q23e): смерть 10/101, на 10-й пытке наверняка; признание 30/101 — только
    /// у личины; тюремщику −1 Сила; отношение хозяина к тюремщику −50, при смерти −300.
    /// Возвращает (умер, признался).
    pub fn spy_torture(
        &mut self,
        t: &SimTables,
        k: usize,
        pi: usize,
    ) -> Result<(bool, bool), ActionError> {
        let p = self.kingdoms[k]
            .court
            .prisoners
            .get(pi)
            .cloned()
            .ok_or(ActionError::NoKnight)?;
        let disguise = self.prisoner_is_disguise(&p);
        let now = self.clock.game_ms;
        let n = match p.origin {
            Some((o, id)) => {
                let c = self.spies.tortures.entry(pkey(k, o, id)).or_insert(0);
                *c += 1;
                *c
            }
            None => 1,
        };
        let mut rng = SimRng::stream(
            self.seed,
            Stream::SpyMissions,
            (4 << 60)
                ^ ((k as u64) << 40)
                ^ ((pi as u64) << 32)
                ^ ((n as u64) << 24)
                ^ (now / 1000),
        );
        self.add_kp(k, -TORTURE_KP);
        let died = n >= TORTURE_MAX || rng.below(101) < TORTURE_DEATH_OF_101;
        let confessed = !died && disguise && !p.revealed && rng.below(101) < TORTURE_CONFESS_OF_101;
        if let Some((o, _)) = p.origin {
            let d = if died { TORTURE_DEATH_REL } else { TORTURE_REL };
            self.diplomacy.relations.add(o, k, -d);
        }
        if confessed {
            self.kingdoms[k].court.prisoners[pi].revealed = true;
        }
        if died {
            self.kingdoms[k].court.prisoners.remove(pi);
            match p.origin {
                Some((o, id)) => {
                    self.spies.tortures.remove(&pkey(k, o, id));
                    self.knight_killed(t, o, id, DeathCause::Tortured);
                }
                None => self.court_event(CourtEvent::Died {
                    kingdom: k,
                    name: p.knight.name.clone(),
                    cause: DeathCause::Tortured,
                }),
            }
        }
        if let Some((o, id)) = p.origin {
            let spy_name = self.kingdoms[o]
                .court
                .get(id)
                .map_or_else(|| p.knight.name.clone(), |kn| kn.name.clone());
            self.spies.push_log(LogEntry {
                at_ms: now,
                owner: o,
                target: k,
                kind: LogKind::Tortured { died, confessed },
                spy_name,
                puppet_name: p.knight.name.clone(),
            });
        }
        self.court_event(CourtEvent::Tortured {
            kingdom: k,
            died,
            confessed: if confessed {
                p.origin.map(|(o, _)| o)
            } else {
                None
            },
        });
        self.refresh(t);
        Ok((died, confessed))
    }

    /// Сорт пленника для выкупа (1…3).
    pub fn prisoner_grade(&self, kt: &KnightTables, p: &Prisoner) -> u8 {
        let kn = &p.knight;
        ransom_grade(
            kn.member.is_some() || kn.royal,
            kn.profession == Profession::Marshal,
            kt.level_for_xp(kn.xp),
            kn.stars,
        )
    }

    /// Выкуп (exe `FUN_0062d910` → `FUN_005a4710`, Q23e): цена подарка сорта (сорт + 2) по потолку казны
    /// хозяина ≈ потолок × 0,28 / 0,48 / 0,8. Наварра, доход 60, сорт 1 → 3400.
    pub fn spy_ransom_price(&self, t: &SimTables, kt: &KnightTables, p: &Prisoner) -> i64 {
        let grade = self.prisoner_grade(kt, p) as usize;
        let income = p.origin.map_or(0, |(o, _)| self.kingdoms[o].balance.income);
        gift_price(&DiplTables::from_sim(t), grade + 1, treasury_cap(t, income))
    }

    /// Потребовать выкуп у раскрытого хозяина (платит, если может — `RANSOM_AI`).
    pub fn spy_ask_ransom(
        &mut self,
        t: &SimTables,
        kt: &KnightTables,
        k: usize,
        pi: usize,
    ) -> Result<i64, ActionError> {
        let p = self.kingdoms[k]
            .court
            .prisoners
            .get(pi)
            .ok_or(ActionError::NoKnight)?;
        let owner = match (p.revealed, p.origin) {
            (true, Some((o, _))) => o,
            _ => return Err(ActionError::NothingToDo),
        };
        let price = self.spy_ransom_price(t, kt, p);
        if !self.kingdoms[owner].treasury.try_spend(price, 0, 0) {
            return Err(ActionError::NoGold { need: price });
        }
        self.kingdoms[k].treasury.gold += price;
        let p = self.release_prisoner(k, pi);
        if let Some((o, id)) = p.origin {
            self.spies.tortures.remove(&pkey(k, o, id));
        }
        self.court_event(CourtEvent::Ransomed {
            kingdom: k,
            owner,
            gold: price,
        });
        self.refresh(t);
        Ok(price)
    }

    /// Где сидит наш рыцарь: тюрьма и номер пленника.
    pub fn jail_of_knight(&self, k: usize, id: KnightId) -> Option<(usize, usize)> {
        let Task::Imprisoned { by } = self.kingdoms[k].court.get(id)?.task else {
            return None;
        };
        let pi = self.kingdoms[by]
            .court
            .prisoners
            .iter()
            .position(|p| p.origin == Some((k, id)))?;
        Some((by, pi))
    }

    /// Выкупить своего пленника по цене Q23e (тюремщик-ИИ соглашается — `RANSOM_AI`).
    pub fn spy_offer_ransom(
        &mut self,
        t: &SimTables,
        kt: &KnightTables,
        k: usize,
        id: KnightId,
    ) -> Result<i64, ActionError> {
        let (by, pi) = self.jail_of_knight(k, id).ok_or(ActionError::NothingToDo)?;
        let price = self.spy_ransom_price(t, kt, &self.kingdoms[by].court.prisoners[pi]);
        if !self.kingdoms[k].treasury.try_spend(price, 0, 0) {
            return Err(ActionError::NoGold { need: price });
        }
        self.kingdoms[by].treasury.gold += price;
        self.release_prisoner(by, pi);
        self.spies.tortures.remove(&pkey(by, k, id));
        self.court_event(CourtEvent::Ransomed {
            kingdom: by,
            owner: k,
            gold: price,
        });
        self.refresh(t);
        Ok(price)
    }

    /// Вход Q14: забрать державы с взбунтовавшимися армиями (держава, чей шпион).
    pub fn take_army_revolts(&mut self) -> Vec<(usize, usize)> {
        std::mem::take(&mut self.spies.army_revolts)
    }

    /// Вход Q14: забрать вторжения мятежных маршалов (хозяин шпиона, держава мятежа, цель).
    pub fn take_invasions(&mut self) -> Vec<(usize, usize, usize)> {
        std::mem::take(&mut self.spies.invasions)
    }

    /// Вход Q12: забрать призывы к походу (папство, против кого, по чьей воле) и отведённые походы.
    pub fn take_crusade_calls(&mut self) -> Vec<(usize, usize, usize)> {
        std::mem::take(&mut self.spies.crusade_calls)
    }
}
