//! Выборы императора на мире кампании (Q19): срок по рейтингу Силы Q11, отбор кандидатов и выборщиков,
//! голоса, подсчёт, коронация, признание или война, заявка на титул.
//!
//! Входы Q11: `power_board` (рейтинг последнего пересчёта), `elections_due`, `vote_relation` (`RelVoteFor`
//! 300 / `RelVoteAgainst` 500), `allied`, `vassal_pair`, `enemies_of`, `dipl_declare_war`; Q10 — `kin`.
//! Хук ядра: `SimWorld::tick` → [`SimWorld::elections_tick`] после такта дипломатии.

use super::diplomacy::DiplTables;
use super::elections::*;
use super::tables::SimTables;
use super::world::SimWorld;

impl SimWorld {
    // -----------------------------------------------------------------------------------------
    // чтение
    // -----------------------------------------------------------------------------------------

    /// Живые державы по рейтингу Силы (`power_board`), сильнейшие первыми; при равенстве — по индексу.
    pub fn power_ranking(&self, t: &SimTables) -> Vec<usize> {
        let mut v: Vec<(i64, usize)> = (0..self.kingdoms.len())
            .filter(|&k| self.alive(k))
            .map(|k| (self.power_board(t, k), k))
            .collect();
        v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        v.into_iter().map(|(_, k)| k).collect()
    }

    pub fn same_faith(&self, a: usize, b: usize) -> bool {
        self.kingdoms[a].religion.faith() == self.kingdoms[b].religion.faith()
    }

    /// Что выборщик `voter` знает о кандидате `cand` (вход [`VoteFacts::score`]).
    pub fn vote_facts(&self, t: &SimTables, voter: usize, cand: usize) -> VoteFacts {
        let mut f = VoteFacts {
            kin: self.kin(voter, cand),
            allied: self.allied(voter, cand),
            same_faith: self.same_faith(voter, cand),
            vassal: self.kingdoms[voter].suzerain == Some(cand),
            at_war: self.at_war(voter, cand),
            relation: self.relation(voter, cand) as i64,
            cand_power: self.power_board(t, cand),
            voter_power: self.power_board(t, voter),
            cand_realms: self.kingdoms[cand].provinces.len() as i64,
            voter_realms: self.kingdoms[voter].provinces.len() as i64,
            ..VoteFacts::default()
        };
        for o in self.enemies_of(cand) {
            if o == voter {
                continue;
            }
            f.war_coreligionists += self.same_faith(voter, o) as i64;
            f.war_allies += self.allied(voter, o) as i64;
            f.war_vassals += (self.kingdoms[o].suzerain == Some(voter)) as i64;
        }
        f
    }

    pub fn vote_score(&self, t: &SimTables, voter: usize, cand: usize) -> VoteScore {
        self.vote_facts(t, voter, cand)
            .score(&ElectTables::from_sim(t))
    }

    pub fn is_emperor(&self, k: usize) -> bool {
        self.elections.emperor == Some(k)
    }

    /// Можно ли державе заявить права на титул сейчас (кнопка окна семьи).
    pub fn can_claim_title(&self, k: usize) -> Result<(), ElectError> {
        if !self.alive(k) {
            return Err(ElectError::Gone);
        }
        if self.is_emperor(k) {
            return Err(ElectError::AlreadyEmperor);
        }
        if self.is_vassal(k) {
            return Err(ElectError::Vassal);
        }
        if self.elections.current.is_some() {
            return Err(ElectError::Busy);
        }
        let now = self.tick_time_ms();
        if now < self.elections.claim_ready_ms {
            return Err(ElectError::Cooldown(self.elections.claim_ready_ms - now));
        }
        Ok(())
    }

    // -----------------------------------------------------------------------------------------
    // такт
    // -----------------------------------------------------------------------------------------

    /// Такт выборов (из `SimWorld::tick`): ушедший с карты император теряет титул; наступил срок
    /// (`elections_due`, раз на пересчёт) и императора нет — плановые выборы (`TITLE_FINAL`: при живом
    /// императоре — только заявка); игрок молчит дольше `PLAYER_WAIT_MS` — выдвинуться / воздержаться.
    pub fn elections_tick(&mut self, t: &SimTables) {
        if let Some(e) = self.elections.emperor
            && !self.alive(e)
        {
            self.elections.emperor = None;
        }
        let now = self.tick_time_ms();
        if let Some(e) = &self.elections.current {
            if now.saturating_sub(e.wait_since_ms) >= PLAYER_WAIT_MS {
                match e.stage {
                    Stage::Nomination => {
                        let _ = self.election_nominate(t, true);
                    }
                    Stage::Voting => {
                        let _ = self.election_vote(t, Vote::Abstain);
                    }
                    _ => {}
                }
            }
            return;
        }
        let recalcs = self.diplomacy.power.recalcs;
        if self.elections.emperor.is_none()
            && self.elections_due(t)
            && self.elections.held_at != recalcs
        {
            self.elections.held_at = recalcs;
            let _ = self.start_election(t);
        }
    }

    // -----------------------------------------------------------------------------------------
    // плановые выборы
    // -----------------------------------------------------------------------------------------

    /// Плановые выборы сейчас (срок — `elections_tick`; отладка и smoke зовут напрямую). Кандидаты — два
    /// сильнейших по `power_board` не-вассала (`CANDIDATES_RULE`), выборщики — пять следующих по рейтингу
    /// (вассалы тоже голосуют). Кандидаты не голосуют (1.05, IGN).
    pub fn start_election(&mut self, t: &SimTables) -> Result<(), ElectError> {
        if self.elections.current.is_some() {
            return Err(ElectError::Busy);
        }
        let now = self.tick_time_ms();
        let mut e = Election {
            kind: ElectionKind::Planned,
            started_ms: now,
            wait_since_ms: now,
            candidates: Vec::new(),
            declined: Vec::new(),
            ballots: Vec::new(),
            stage: Stage::Voting,
            tally: Vec::new(),
            winner: None,
            outcome: None,
        };
        self.seat_planned(t, &mut e);
        if e.candidates.len() < CANDIDATES || e.ballots.is_empty() {
            return Err(ElectError::NoElectors);
        }
        e.stage = if self.player.is_some_and(|p| e.candidates.contains(&p)) {
            Stage::Nomination
        } else {
            Stage::Voting
        };
        self.elections.current = Some(e);
        self.election_step(t);
        Ok(())
    }

    /// Рассадка: кандидаты и выборщики по рейтингу без отказавшихся, голоса ИИ.
    fn seat_planned(&self, t: &SimTables, e: &mut Election) {
        let et = ElectTables::from_sim(t);
        let ranking = self.power_ranking(t);
        e.candidates = ranking
            .iter()
            .copied()
            .filter(|&k| !self.is_vassal(k) && !e.declined.contains(&k))
            .take(CANDIDATES)
            .collect();
        let cands = e.candidates.clone();
        e.ballots = ranking
            .iter()
            .copied()
            .filter(|k| !cands.contains(k))
            .take(PLANNED_ELECTORS)
            .map(|v| {
                let scores: Vec<VoteScore> =
                    cands.iter().map(|&c| self.vote_score(t, v, c)).collect();
                let vote = if self.player == Some(v) {
                    None
                } else {
                    Some(decide(
                        &et,
                        scores[0].total(),
                        scores.get(1).map_or(i64::MIN / 2, |s| s.total()),
                    ))
                };
                Ballot {
                    voter: v,
                    scores,
                    vote,
                }
            })
            .collect();
    }

    /// Игрок-кандидат выдвигается или отказывается (на его место — следующий по рейтингу).
    pub fn election_nominate(&mut self, t: &SimTables, accept: bool) -> Result<(), ElectError> {
        let p = self.player.ok_or(ElectError::NotYou)?;
        let mut e = self
            .elections
            .current
            .take()
            .ok_or(ElectError::NoElection)?;
        if e.stage != Stage::Nomination || !e.candidates.contains(&p) {
            self.elections.current = Some(e);
            return Err(ElectError::NotYou);
        }
        if !accept {
            e.declined.push(p);
            self.seat_planned(t, &mut e);
        }
        e.stage = Stage::Voting;
        e.wait_since_ms = self.tick_time_ms();
        let short = e.candidates.len() < CANDIDATES || e.ballots.is_empty();
        self.elections.current = Some(e);
        if short {
            self.finish_election(Outcome::NoWinner);
            return Ok(());
        }
        self.election_step(t);
        Ok(())
    }

    /// Голос игрока-выборщика: за кандидата `For(i)` или воздержаться.
    pub fn election_vote(&mut self, t: &SimTables, vote: Vote) -> Result<(), ElectError> {
        let p = self.player.ok_or(ElectError::NotYou)?;
        let e = self
            .elections
            .current
            .as_mut()
            .ok_or(ElectError::NoElection)?;
        if e.stage != Stage::Voting {
            return Err(ElectError::NoElection);
        }
        let n = e.candidates.len();
        let b = e
            .ballots
            .iter_mut()
            .find(|b| b.voter == p && b.vote.is_none())
            .ok_or(ElectError::NotYou)?;
        b.vote = Some(match vote {
            Vote::For(i) if (i as usize) < n => vote,
            _ => Vote::Abstain,
        });
        self.election_step(t);
        Ok(())
    }

    /// Двигает выборы, пока не нужен игрок: все голоса поданы → подсчёт.
    fn election_step(&mut self, t: &SimTables) {
        let Some(e) = &self.elections.current else {
            return;
        };
        if e.stage == Stage::Voting && e.ballots.iter().all(|b| b.vote.is_some()) {
            self.count_votes(t);
        }
    }

    /// Подсчёт: `RelVoteFor` / `RelVoteAgainst` кандидатам через API Q11, победитель — две трети;
    /// проигравший ИИ решает сам (`AI_REFUSE`), игрока спрашивают.
    fn count_votes(&mut self, t: &SimTables) {
        let Some(mut e) = self.elections.current.take() else {
            return;
        };
        let n = e.candidates.len();
        e.tally = (0..n)
            .map(|i| {
                e.ballots
                    .iter()
                    .filter(|b| b.vote == Some(Vote::For(i as u8)))
                    .count()
            })
            .collect();
        for b in &e.ballots {
            match b.vote {
                Some(Vote::For(i)) => {
                    for (j, &c) in e.candidates.iter().enumerate() {
                        self.vote_relation(t, b.voter, c, j == i as usize);
                    }
                }
                Some(Vote::Against) => {
                    for &c in &e.candidates {
                        self.vote_relation(t, b.voter, c, false);
                    }
                }
                _ => {}
            }
        }
        let electors = e.ballots.len();
        let won = (0..n).find(|&i| enough(e.kind, e.tally[i], electors));
        let Some(wi) = won else {
            self.elections.current = Some(e);
            self.finish_election(Outcome::NoWinner);
            return;
        };
        let emperor = e.candidates[wi];
        e.winner = Some(emperor);
        self.crown(emperor);
        let loser = (0..n).find(|&i| i != wi).map(|i| e.candidates[i]);
        match loser {
            Some(l) if self.player == Some(l) => {
                e.stage = Stage::Answer;
                e.wait_since_ms = self.tick_time_ms();
                self.elections.current = Some(e);
            }
            Some(l) => {
                let refuse = self.power_board(t, l) >= self.power_board(t, emperor);
                self.elections.current = Some(e);
                self.loser_answers(t, l, !refuse);
            }
            None => {
                self.elections.current = Some(e);
                self.finish_election(Outcome::Crowned {
                    emperor,
                    loser: None,
                    refused: false,
                    wars: Vec::new(),
                });
            }
        }
    }

    /// Ответ игрока, проигравшего выборы: признать императора (поражение — Q22) или отказаться —
    /// война со всеми, кто голосовал против.
    pub fn election_answer(&mut self, t: &SimTables, recognize: bool) -> Result<(), ElectError> {
        let p = self.player.ok_or(ElectError::NotYou)?;
        let e = self
            .elections
            .current
            .as_ref()
            .ok_or(ElectError::NoElection)?;
        if e.stage != Stage::Answer || !e.candidates.contains(&p) || e.winner == Some(p) {
            return Err(ElectError::NotYou);
        }
        self.loser_answers(t, p, recognize);
        Ok(())
    }

    fn loser_answers(&mut self, t: &SimTables, loser: usize, recognize: bool) {
        let Some(e) = &self.elections.current else {
            return;
        };
        let emperor = e.winner.unwrap_or(loser);
        let li = e.candidates.iter().position(|&c| c == loser).unwrap_or(0);
        let against = e.voted_against(li);
        let mut wars = Vec::new();
        if recognize {
            if self.player == Some(loser) {
                self.elections.player_recognized = Some(emperor);
            }
        } else {
            for v in against {
                if self.alive(v)
                    && !self.at_war(loser, v)
                    && self.dipl_declare_war(t, loser, v).is_ok()
                {
                    wars.push(v);
                }
            }
        }
        self.finish_election(Outcome::Crowned {
            emperor,
            loser: Some(loser),
            refused: !recognize,
            wars,
        });
    }

    fn crown(&mut self, k: usize) {
        self.elections.emperor = Some(k);
        self.elections.crowned_ms = self.tick_time_ms();
    }

    fn finish_election(&mut self, outcome: Outcome) {
        if let Some(mut e) = self.elections.current.take() {
            e.stage = Stage::Done;
            e.outcome = Some(outcome);
            self.elections.last = Some(e);
            self.elections.finished += 1;
        }
    }

    // -----------------------------------------------------------------------------------------
    // заявка на титул
    // -----------------------------------------------------------------------------------------

    /// «Заявить о своих правах» (окно семьи): семь сильнейших держав, кроме заявителя, голосуют «за»
    /// (нравится, ≥ `VoteLikeThreshold`) или «против»; нужно единогласие. Успех — корона (и у прежнего
    /// императора тоже). Провал — войну заявителю объявляют выборщики (`CLAIM_WAR_ALL`: все, кто может —
    /// вассалы войн не объявляют). Повторить — через `PowerRecalcInGame` (`CLAIM_COOLDOWN`).
    pub fn claim_title(&mut self, t: &SimTables, k: usize) -> Result<bool, ElectError> {
        self.can_claim_title(k)?;
        let et = ElectTables::from_sim(t);
        let now = self.tick_time_ms();
        let ballots: Vec<Ballot> = self
            .power_ranking(t)
            .into_iter()
            .filter(|&v| v != k)
            .take(CLAIM_ELECTORS)
            .map(|v| {
                let s = self.vote_score(t, v, k);
                Ballot {
                    voter: v,
                    scores: vec![s],
                    vote: Some(decide_claim(&et, s.total())),
                }
            })
            .collect();
        if ballots.is_empty() {
            return Err(ElectError::NoElectors);
        }
        let tally = ballots
            .iter()
            .filter(|b| b.vote == Some(Vote::For(0)))
            .count();
        for b in &ballots {
            self.vote_relation(t, b.voter, k, b.vote == Some(Vote::For(0)));
        }
        let ok = enough(ElectionKind::Claim, tally, ballots.len());
        self.elections.claim_ready_ms = now + DiplTables::from_sim(t).power_recalc_ms;
        // CLAIM_WAR_ALL: войну объявляют все выборщики (бриф Q19, «крупные королевства… объявили вам войну»);
        // иначе — только голосовавшие против
        let electors: Vec<usize> = ballots
            .iter()
            .filter(|b| CLAIM_WAR_ALL || b.vote != Some(Vote::For(0)))
            .map(|b| b.voter)
            .collect();
        self.elections.current = Some(Election {
            kind: ElectionKind::Claim,
            started_ms: now,
            wait_since_ms: now,
            candidates: vec![k],
            declined: Vec::new(),
            ballots,
            stage: Stage::Done,
            tally: vec![tally],
            winner: ok.then_some(k),
            outcome: None,
        });
        if ok {
            self.crown(k);
            self.finish_election(Outcome::Crowned {
                emperor: k,
                loser: None,
                refused: false,
                wars: Vec::new(),
            });
        } else {
            let mut wars = Vec::new();
            for v in electors {
                if self.alive(v) && !self.at_war(v, k) && self.dipl_declare_war(t, v, k).is_ok() {
                    wars.push(v);
                }
            }
            self.finish_election(Outcome::ClaimFailed { wars });
        }
        Ok(ok)
    }
}
