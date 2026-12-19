//! Время шпионской службы и ИИ (Q13): готовность шпионов, возврат с погибшего двора, одна попытка
//! шпиона ИИ при дворе игрока, проверки миссий ИИ раз в минуту, засылка шпионов ИИ, решения ИИ о
//! пленниках. Звать после тактов ядра и `court_update` ([`SimWorld::spies_update`]).

use super::court::{KnightId, Task};
use super::diplomacy::{DiplTables, Profile};
use super::family::Talent;
use super::knights::KnightTables;
use super::knights_spies::SpyMission;
use super::rng::{SimRng, Stream};
use super::spies::{
    AI_ABANDON_PCT, AI_ABANDON_STEP_PCT, AI_CHECK_MS, AI_JAILER_VS_AI_MS, AI_PRISONER_MS,
    AI_VS_PLAYER_MS, AI_WAR_BONUS_PCT, GOSSIP_RATIO_PCT, LogEntry, LogKind, MissionId,
    SPY_READY_MS, map_range, pkey, skey, unkey,
};
use super::tables::{Profession, ReligionState, SimTables};
use super::world::SimWorld;

/// Засылка ИИ: шанс отправить свободного шпиона за минуту, % (`AI_DISPATCH`; в 1.05 ИИ сам засылает,
/// частота не мерилась — берём `basic_chance` миссий).
pub const AI_DISPATCH_PCT: i64 = 5;

impl SimWorld {
    /// Время шпионов: звать после тактов (Bevy — каждый кадр, после `court_update`).
    pub fn spies_update(&mut self, t: &SimTables, kt: &KnightTables) {
        let now = self.clock.game_ms;
        let mut changed = false;
        changed |= self.spies_housekeeping(now);
        changed |= self.ai_vs_player(t, now);
        changed |= self.ai_missions(t, kt, now);
        changed |= self.ai_dispatch(t, now);
        changed |= self.ai_prisoners(t, kt, now);
        if changed {
            self.refresh(t);
        }
    }

    /// Готовность новых внедрённых, возврат с погибших дворов, чистка записей.
    fn spies_housekeeping(&mut self, now: u64) -> bool {
        let mut changed = false;
        let mut placed = Vec::new();
        let mut orphans = Vec::new();
        for (k, kd) in self.kingdoms.iter().enumerate() {
            for (&id, kn) in &kd.court.knights {
                match kn.task {
                    Task::Infiltrated { target, puppet } => {
                        let host_gone = !self.alive(target)
                            || self.kingdoms[target].court.get(puppet).is_none();
                        if host_gone {
                            orphans.push((k, id, target));
                        } else if !self.spies.ready_ms.contains_key(&skey(k, id)) {
                            placed.push(skey(k, id));
                        }
                    }
                    Task::Infiltrating { target, .. } if !self.alive(target) => {
                        orphans.push((k, id, target));
                    }
                    _ => {}
                }
            }
        }
        for key in placed {
            self.spies.ready_ms.insert(key, now + SPY_READY_MS);
        }
        for (k, id, target) in orphans {
            let name = self.kingdoms[k]
                .court
                .get(id)
                .map_or_else(String::new, |kn| kn.name.clone());
            self.spy_home(k, id);
            self.spies.push_log(LogEntry {
                at_ms: now,
                owner: k,
                target,
                kind: LogKind::HostGone,
                spy_name: name.clone(),
                puppet_name: name,
            });
            changed = true;
        }
        let exists = |w: &SimWorld, key: u64| {
            let (k, id) = unkey(key);
            k < w.kingdoms.len() && w.kingdoms[k].court.get(id).is_some()
        };
        let dead: Vec<u64> = self
            .spies
            .ready_ms
            .keys()
            .chain(self.spies.ai_next_ms.keys())
            .chain(self.spies.vs_player_ms.keys())
            .copied()
            .filter(|&key| !exists(self, key))
            .collect();
        for key in dead {
            let (k, id) = unkey(key);
            self.spies.forget(k, id);
        }
        changed
    }

    /// Шпион ИИ в очереди двора игрока: одна попытка через 4–7 мин — (★ + Шпионаж) × 5 % (× 10 при
    /// браке) + 20 %. Удача — он подменяет рыцаря двора игрока (`AI_VS_PLAYER_PLACE`: личиной становится
    /// случайный не королевский рыцарь при дворе); неудача — ждёт найма, как все.
    fn ai_vs_player(&mut self, t: &SimTables, now: u64) -> bool {
        let _ = t;
        let Some(p) = self.player else {
            return false;
        };
        let mut changed = false;
        for inf in self.kingdoms[p].court.infiltrators.clone() {
            if Some(inf.kingdom) == self.player {
                continue;
            }
            let key = skey(inf.kingdom, inf.knight);
            let due = *self.spies.vs_player_ms.entry(key).or_insert_with(|| {
                let mut r = SimRng::stream(self.seed, Stream::SpyMissions, (5 << 60) ^ key);
                inf.since_ms + r.range(AI_VS_PLAYER_MS.0, AI_VS_PLAYER_MS.1)
            });
            if due == u64::MAX || now < due {
                continue;
            }
            self.spies.vs_player_ms.insert(key, u64::MAX);
            let Some(spy) = self.kingdoms[inf.kingdom].court.get(inf.knight).cloned() else {
                continue;
            };
            let per =
                if self.diplomacy.relations.married(inf.kingdom, p) || self.kin(inf.kingdom, p) {
                    10
                } else {
                    5
                };
            let pct = (spy.stars as i64 + self.king_talent(inf.kingdom, Talent::Espionage) as i64)
                * per
                + 20;
            let mut rng = SimRng::stream(self.seed, Stream::SpyMissions, (6 << 60) ^ key ^ now);
            if !rng.chance_pct(pct) {
                continue;
            }
            let faces: Vec<KnightId> = self.kingdoms[p]
                .court
                .knights
                .iter()
                .filter(|(_, kn)| !kn.royal && kn.at_court() && kn.spy_of.is_none())
                .map(|(&id, _)| id)
                .collect();
            if faces.is_empty() {
                continue;
            }
            let face = faces[rng.below(faces.len() as u64) as usize];
            self.kingdoms[p]
                .court
                .infiltrators
                .retain(|i| !(i.kingdom == inf.kingdom && i.knight == inf.knight));
            self.kingdoms[p].court.get_mut(face).unwrap().spy_of = Some((inf.kingdom, inf.knight));
            let spy_name = spy.name.clone();
            let puppet_name = self.kingdoms[p].court.get(face).unwrap().name.clone();
            self.kingdoms[inf.kingdom]
                .court
                .get_mut(inf.knight)
                .unwrap()
                .task = Task::Infiltrated {
                target: p,
                puppet: face,
            };
            self.spies.push_log(LogEntry {
                at_ms: now,
                owner: inf.kingdom,
                target: p,
                kind: LogKind::PlacedByAi,
                spy_name,
                puppet_name,
            });
            changed = true;
        }
        changed
    }

    /// Шанс ИИ взяться за миссию за проверку, ‰ (`spies.ini`, раздел «AI:»; `AI_MISSION_CHANCE`: «+X %»
    /// читаем как поправку к `basic_chance` в процентах от него).
    pub fn ai_mission_chance(
        &self,
        t: &SimTables,
        m: &SpyMission,
        id: MissionId,
        k: usize,
        e: usize,
    ) -> i64 {
        let base = m.basic_chance * 10;
        let war = self.at_war(k, e);
        let rel = self.relation(k, e) as i64;
        let p = |key: &str| m.param(key);
        let rel_map = |amp: i64| map_range(rel, -1000, 1000, amp, -amp);
        use MissionId as M;
        let mods = match id {
            M::Defect => return 0,
            M::SignPeace => {
                // «MUST be at war»; выгода мира — по длительности войны: 0…ai1 очков ↦ basic…100 %
                if !war {
                    return 0;
                }
                let since = self
                    .diplomacy
                    .war_since
                    .get(&(k.min(e) as u16, k.max(e) as u16))
                    .copied()
                    .unwrap_or(self.tick_time_ms());
                let minutes = (self.tick_time_ms().saturating_sub(since) / 60_000) as i64;
                let benefit = (minutes * 100).min(p("ai1").max(1));
                return base + (1000 - base) * benefit / p("ai1").max(1);
            }
            M::NastyGossips => {
                let dt = DiplTables::from_sim(t);
                return if self.strength_ratio(&dt, k, e) >= GOSSIP_RATIO_PCT {
                    base
                } else {
                    0
                };
            }
            M::ArrangeAnexion => {
                return if self.kingdoms[e].suzerain == Some(k) {
                    base
                } else {
                    0
                };
            }
            M::Invade => return base,
            M::HandTownKeys => {
                let adjacent = self.neighbours(k).contains(&e);
                (if war { p("ai1") } else { 0 })
                    + (if adjacent { p("ai2") } else { 0 })
                    + rel_map(p("ai3"))
            }
            M::ArmyRevolt
            | M::RaiseIndependance
            | M::SpreadHeresy
            | M::SpreadReligion
            | M::PropagadeCulture => (if war { p("ai1") } else { 0 }) + rel_map(p("ai2")),
            M::KillPrince | M::KillKing => {
                (if self.kin(k, e) { p("ai1") } else { 0 })
                    + (if rel < 0 { p("ai2") } else { 0 })
                    + (if war { p("ai3") } else { 0 })
                    + rel_map(p("ai4"))
            }
            _ => {
                if war {
                    AI_WAR_BONUS_PCT
                } else {
                    0
                }
            }
        };
        (base * (100 + mods).max(0) / 100).min(1000)
    }

    /// Третья держава для миссии ИИ: враг (война марионетки, поход), католик (отлучение).
    fn ai_third(&self, id: MissionId, k: usize, e: usize) -> Option<usize> {
        match id {
            MissionId::Excomunicate => (0..self.kingdoms.len())
                .filter(|&o| {
                    o != k
                        && o != e
                        && self.alive(o)
                        && self.kingdoms[o].religion == ReligionState::Catholic
                })
                .min_by_key(|&o| (self.relation(k, o), o)),
            MissionId::DeclareWar | MissionId::PreachCrusade | MissionId::Invade => {
                self.most_hated(k, &[e])
            }
            _ => None,
        }
    }

    /// ИИ проверяет миссии каждого своего внедрённого шпиона раз в минуту; за проверку — одна попытка.
    fn ai_missions(&mut self, t: &SimTables, kt: &KnightTables, now: u64) -> bool {
        let mut changed = false;
        let mut due = Vec::new();
        for (k, kd) in self.kingdoms.iter().enumerate() {
            if Some(k) == self.player {
                continue;
            }
            for (&id, kn) in &kd.court.knights {
                if matches!(kn.task, Task::Infiltrated { .. }) {
                    due.push((k, id));
                }
            }
        }
        for (k, id) in due {
            let key = skey(k, id);
            let next = *self
                .spies
                .ai_next_ms
                .entry(key)
                .or_insert(now + AI_CHECK_MS);
            if now < next {
                continue;
            }
            self.spies.ai_next_ms.insert(key, now + AI_CHECK_MS);
            if self.spy_ready_in_ms(k, id) > 0 {
                continue;
            }
            let Some((e, _)) = self.spy_cover(k, id) else {
                continue;
            };
            let mut rng = SimRng::stream(
                self.seed,
                Stream::SpyMissions,
                (7 << 60) ^ (key << 8) ^ (now / 1000),
            );
            for mission in self.spy_missions(kt, k, id) {
                let Some(m) = kt.missions.iter().find(|m| m.id == mission.key()) else {
                    continue;
                };
                let pm = self.ai_mission_chance(t, m, mission, k, e);
                if !rng.chance_per_mille(pm) {
                    continue;
                }
                let third = self.ai_third(mission, k, e);
                if self.mission_inputs(t, kt, k, id, mission, third).is_err() {
                    continue;
                }
                let _ = self.spy_mission(t, kt, k, id, mission, third);
                changed = true;
                break;
            }
        }
        changed
    }

    /// ИИ засылает свободных шпионов к самой ненавистной державе (`AI_DISPATCH`), раз в минуту.
    fn ai_dispatch(&mut self, t: &SimTables, now: u64) -> bool {
        let mut changed = false;
        for k in 0..self.kingdoms.len() {
            if Some(k) == self.player || !self.alive(k) {
                continue;
            }
            let idle: Vec<KnightId> = self.kingdoms[k]
                .court
                .knights
                .iter()
                .filter(|(_, kn)| {
                    kn.profession == Profession::Spy
                        && !kn.royal
                        && kn.at_court()
                        && kn.spy_of.is_none()
                })
                .map(|(&id, _)| id)
                .collect();
            if idle.is_empty() {
                continue;
            }
            let key = k as u64;
            let next = *self
                .spies
                .ai_dispatch_ms
                .entry(key)
                .or_insert(now + AI_CHECK_MS);
            if now < next {
                continue;
            }
            self.spies.ai_dispatch_ms.insert(key, now + AI_CHECK_MS);
            let mut rng = SimRng::stream(
                self.seed,
                Stream::SpyMissions,
                (8 << 60) ^ (key << 32) ^ (now / 1000),
            );
            if !rng.chance_pct(AI_DISPATCH_PCT) {
                continue;
            }
            let Some(target) = self.most_hated(k, &[]) else {
                continue;
            };
            if self.send_spy(t, k, idle[0], target).is_ok() {
                changed = true;
            }
        }
        changed
    }

    /// Решения ИИ о пленниках (exe-notes §16): хозяин-ИИ раз в 5–10 мин отказывается (15/10/5 % + 5 % за
    /// попытку) или предлагает выкуп тюремщику-ИИ; тюремщик-ИИ раз в 5–10 мин (3–5, если хозяин — ИИ)
    /// пытает нераскрытого шпиона, иначе по профилю правителя казнит (злой), отпускает (добрый) или
    /// требует выкуп (`AI_JAILER`).
    fn ai_prisoners(&mut self, t: &SimTables, kt: &KnightTables, now: u64) -> bool {
        let mut changed = false;
        let mut list = Vec::new();
        for (j, kd) in self.kingdoms.iter().enumerate() {
            for p in &kd.court.prisoners {
                if let Some((o, id)) = p.origin {
                    list.push((j, o, id));
                }
            }
        }
        for (j, o, id) in list {
            let key = pkey(j, o, id);
            let mut rng = SimRng::stream(
                self.seed,
                Stream::SpyMissions,
                (9 << 60) ^ key ^ (now / 1000),
            );
            let owner_ai = Some(o) != self.player;
            let jailer_ai = Some(j) != self.player;
            let jail_span = if owner_ai {
                AI_JAILER_VS_AI_MS
            } else {
                AI_PRISONER_MS
            };
            let entry = *self.spies.prisoner_ai.entry(key).or_insert_with(|| {
                (
                    now + rng.range(jail_span.0, jail_span.1),
                    now + rng.range(AI_PRISONER_MS.0, AI_PRISONER_MS.1),
                    0,
                )
            });
            let (mut jail_next, mut owner_next, mut tries) = entry;
            let find = |w: &SimWorld| {
                w.kingdoms[j]
                    .court
                    .prisoners
                    .iter()
                    .position(|p| p.origin == Some((o, id)))
            };
            // хозяин-ИИ
            if owner_ai && now >= owner_next {
                owner_next = now + rng.range(AI_PRISONER_MS.0, AI_PRISONER_MS.1);
                if let Some(pi) = find(self) {
                    let grade = self.prisoner_grade(kt, &self.kingdoms[j].court.prisoners[pi]);
                    let pct = AI_ABANDON_PCT[(grade as usize).clamp(1, 3) - 1]
                        + AI_ABANDON_STEP_PCT * tries as i64;
                    tries += 1;
                    if rng.chance_pct(pct) {
                        let _ = self.abandon_prisoner(t, o, id);
                        self.spies.prisoner_ai.remove(&key);
                        changed = true;
                        continue;
                    } else if jailer_ai && self.spy_offer_ransom(t, kt, o, id).is_ok() {
                        self.spies.prisoner_ai.remove(&key);
                        changed = true;
                        continue;
                    }
                }
            }
            // тюремщик-ИИ
            if jailer_ai && now >= jail_next {
                jail_next = now + rng.range(jail_span.0, jail_span.1);
                if let Some(pi) = find(self) {
                    let p = self.kingdoms[j].court.prisoners[pi].clone();
                    changed = true;
                    if p.spy && !p.revealed {
                        let _ = self.spy_torture(t, j, pi);
                    } else {
                        match self.diplomacy.ruler(j).profile {
                            Profile::Evil => {
                                let _ = self.execute_prisoner(t, j, pi);
                            }
                            Profile::Good => {
                                let _ = self.free_prisoner(t, j, pi);
                            }
                            Profile::Default => {
                                if self.spy_ask_ransom(t, kt, j, pi).is_err() {
                                    let _ = self.execute_prisoner(t, j, pi);
                                }
                            }
                        }
                    }
                    if find(self).is_none() {
                        self.spies.prisoner_ai.remove(&key);
                        continue;
                    }
                }
            }
            if find(self).is_some() {
                self.spies
                    .prisoner_ai
                    .insert(key, (jail_next, owner_next, tries));
            } else {
                self.spies.prisoner_ai.remove(&key);
            }
        }
        changed
    }
}
