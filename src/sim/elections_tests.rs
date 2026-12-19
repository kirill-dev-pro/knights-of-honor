//! Тесты выборов императора Q19 на таблицах 1.05 (`econst` `;emperor voting`, `Power*`).

use crate::data::world::Period;

use super::diplomacy::Pact;
use super::economy::SimConfig;
use super::elections::*;
use super::save::SaveGame;
use super::tests::{kingdom, t, wd};
use super::world::SimWorld;

/// Мир без ходов ИИ (чужие войны не мешают подсчёту), рейтинг Силы уже пересчитан.
fn world(seed: u64) -> SimWorld {
    let mut w = SimWorld::new(wd(), t(), Period::High, seed, SimConfig::default());
    w.refresh(t());
    w.init_diplomacy(t());
    w.diplomacy.ai_paused = true;
    // стартовая держава по умолчанию — снимаем: игрока задают сами тесты
    w.player = None;
    w
}

fn et() -> ElectTables {
    ElectTables::from_sim(t())
}

/// Мир, где игрок — `rank`-я по Силе держава.
fn world_with_player_rank(seed: u64, rank: usize) -> (SimWorld, Vec<usize>) {
    let mut w = world(seed);
    let r = w.power_ranking(t());
    w.player = Some(r[rank]);
    (w, r)
}

#[test]
fn econst_105_vote_values() {
    let e = et();
    assert_eq!(
        (e.marriage, e.alliance, e.same_religion, e.vassal, e.war),
        (5, 2, 3, 10, -20)
    );
    assert_eq!((e.war_religion, e.war_ally, e.war_vassal), (-1, -3, -5));
    assert_eq!(
        (e.rel_low, e.rel_high, e.rel_inc, e.rel_inc_val),
        (0, 500, 100, 1)
    );
    assert_eq!(
        (e.strength_ratio, e.strength_max, e.ter_ratio, e.ter_max),
        (5, 5, 5, 5)
    );
    assert_eq!((e.like, e.decide), (12, 5));
}

#[test]
fn score_factors_from_report_table() {
    let e = et();
    let base = VoteFacts {
        cand_power: 0,
        voter_power: 100,
        ..Default::default()
    };
    assert_eq!(base.score(&e).total(), 0);
    let one = |f: VoteFacts| f.score(&e).total();
    assert_eq!(one(VoteFacts { kin: true, ..base }), 5);
    assert_eq!(
        one(VoteFacts {
            allied: true,
            ..base
        }),
        2
    );
    assert_eq!(
        one(VoteFacts {
            same_faith: true,
            ..base
        }),
        3
    );
    assert_eq!(
        one(VoteFacts {
            vassal: true,
            ..base
        }),
        10
    );
    assert_eq!(
        one(VoteFacts {
            at_war: true,
            ..base
        }),
        -20
    );
    let third = VoteFacts {
        war_coreligionists: 2,
        war_allies: 1,
        war_vassals: 1,
        ..base
    };
    assert_eq!(third.score(&e).war_third, -2 - 3 - 5);
    // отношения: +1 за каждые 100 в 0…500
    for (r, pts) in [
        (-800, 0),
        (0, 0),
        (99, 0),
        (100, 1),
        (450, 4),
        (500, 5),
        (1000, 5),
    ] {
        assert_eq!(
            one(VoteFacts {
                relation: r,
                ..base
            }),
            pts,
            "отношение {r}"
        );
    }
    // сила и земли: до +5 по соотношению к выборщику
    let s = |c: i64, v: i64| {
        VoteFacts {
            cand_power: c,
            voter_power: v,
            ..Default::default()
        }
        .score(&e)
        .strength
    };
    assert_eq!(
        (s(100, 100), s(300, 100), s(50, 100), s(10, 100)),
        (5, 5, 2, 0)
    );
    let ter = VoteFacts {
        cand_realms: 3,
        voter_realms: 5,
        voter_power: 1,
        ..Default::default()
    };
    assert_eq!(ter.score(&e).territory, 3);
    // вассал с хорошими отношениями и сильным сюзереном — верный голос
    let liege = VoteFacts {
        vassal: true,
        relation: 300,
        cand_power: 200,
        voter_power: 40,
        ..Default::default()
    };
    assert!(liege.score(&e).total() >= e.like);
}

#[test]
fn like_threshold_and_decisive_margin() {
    let e = et();
    assert_eq!(decide(&e, 13, 5), Vote::For(0));
    assert_eq!(decide(&e, 5, 12), Vote::For(1));
    assert_eq!(decide(&e, 20, 15), Vote::For(0), "оба нравятся, перевес 5");
    assert_eq!(decide(&e, 16, 12), Vote::Abstain, "оба нравятся, перевес 4");
    assert_eq!(decide(&e, 11, 0), Vote::Abstain, "никто не нравится");
    assert_eq!(decide_claim(&e, 12), Vote::For(0));
    assert_eq!(decide_claim(&e, 11), Vote::Against);
}

#[test]
fn two_thirds_and_unanimity() {
    assert!(enough(ElectionKind::Planned, 4, 5));
    assert!(!enough(ElectionKind::Planned, 3, 5));
    assert!(enough(ElectionKind::Claim, 7, 7));
    assert!(!enough(ElectionKind::Claim, 6, 7));
    assert!(!enough(ElectionKind::Planned, 0, 0));
}

#[test]
fn vote_facts_read_world_diplomacy() {
    let mut w = world(3);
    let (en, fr, sc) = (
        kingdom(&w, "England"),
        kingdom(&w, "France"),
        kingdom(&w, "Scotland"),
    );
    w.wars.clear();
    let f0 = w.vote_facts(t(), sc, en);
    w.diplomacy.relations.set_pact(sc, en, Some(Pact::Alliance));
    w.diplomacy.relations.set(sc, en, 320);
    let f = w.vote_facts(t(), sc, en);
    assert!(f.allied && !f0.allied);
    let s = w.vote_score(t(), sc, en);
    assert_eq!((s.alliance, s.relation), (2, 3));
    assert_eq!(s.faith, if w.same_faith(sc, en) { 3 } else { 0 });
    // Англия воюет с союзником Шотландии: −3
    w.diplomacy.relations.set_pact(sc, fr, Some(Pact::Alliance));
    w.declare_war(t(), en, fr);
    let s = w.vote_score(t(), sc, en);
    assert!(s.war_third <= -3, "{s:?}");
    // и с самой Шотландией: −20
    w.declare_war(t(), en, sc);
    assert_eq!(w.vote_score(t(), sc, en).war, -20);
    // вассал (Уэльс → Англия по vassals.ini 1000): +10
    let wa = kingdom(&w, "Wales");
    if w.kingdoms[wa].suzerain == Some(en) {
        assert_eq!(w.vote_score(t(), wa, en).vassal, 10);
    }
}

#[test]
fn schedule_every_third_power_recalc() {
    let mut w = world(12);
    let tick = w.clock.tick_ms;
    // PowerRecalcBeg 5 мин + 2 × PowerRecalcInGame 30 мин = третий пересчёт
    w.run_ticks(t(), 300_000 / tick + 2 * 1_800_000 / tick - 1);
    assert_eq!(w.elections.finished, 0);
    assert!(w.elections.current.is_none());
    w.run_ticks(t(), 1);
    assert_eq!(w.diplomacy.power.recalcs, 3);
    // игрока нет: ИИ голосуют сразу, выборы кончаются на том же такте
    assert_eq!(w.elections.finished, 1);
    let e = w.elections.last.as_ref().unwrap();
    assert_eq!(e.kind, ElectionKind::Planned);
    assert_eq!(e.candidates.len(), CANDIDATES);
    assert_eq!(e.ballots.len(), PLANNED_ELECTORS);
    assert!(e.ballots.iter().all(|b| !e.candidates.contains(&b.voter)));
    // раз на срок: до шестого пересчёта новых выборов нет
    w.run_ticks(t(), 2 * 1_800_000 / tick);
    assert_eq!(w.diplomacy.power.recalcs, 5);
    assert_eq!(w.elections.finished, 1);
    let crowned = w.elections.emperor.is_some();
    w.run_ticks(t(), 1_800_000 / tick);
    assert_eq!(w.diplomacy.power.recalcs, 6);
    // TITLE_FINAL: при императоре плановых выборов нет
    assert_eq!(w.elections.finished, if crowned { 1 } else { 2 });
}

#[test]
fn candidates_are_two_strongest_non_vassals_electors_next_five() {
    let mut w = world(4);
    let r = w.power_ranking(t());
    // очки — до подсчёта (голоса сдвигают отношения на RelVoteFor / RelVoteAgainst)
    let before = w.clone();
    w.start_election(t()).unwrap();
    let e = w.elections.last.clone().unwrap();
    let non_vassal: Vec<usize> = r.iter().copied().filter(|&k| !w.is_vassal(k)).collect();
    assert_eq!(e.candidates, non_vassal[..2].to_vec());
    let rest: Vec<usize> = r
        .iter()
        .copied()
        .filter(|k| !e.candidates.contains(k))
        .take(5)
        .collect();
    assert_eq!(e.electors().collect::<Vec<_>>(), rest);
    // голос ИИ — по формуле
    for b in &e.ballots {
        let a = before.vote_score(t(), b.voter, e.candidates[0]);
        assert_eq!(b.scores[0].total(), a.total());
        assert_eq!(
            b.vote,
            Some(decide(&et(), b.scores[0].total(), b.scores[1].total()))
        );
    }
}

#[test]
fn player_elector_votes_and_relations_move() {
    let (mut w, _) = world_with_player_rank(5, 2);
    let p = w.player.unwrap();
    w.start_election(t()).unwrap();
    let e = w.elections.current.clone().expect("ждём голос игрока");
    assert_eq!(e.stage, Stage::Voting);
    assert!(e.ballots.iter().any(|b| b.voter == p && b.vote.is_none()));
    let (c0, c1) = (e.candidates[0], e.candidates[1]);
    let (r0, r1) = (w.relation(p, c0), w.relation(p, c1));
    w.election_vote(t(), Vote::For(0)).unwrap();
    // RelVoteFor 300 / RelVoteAgainst 500 (через `vote_relation` Q11; упор ±1000)
    assert_eq!(w.relation(p, c0), (r0 + 300).min(1000));
    assert_eq!(w.relation(p, c1), (r1 - 500).max(-1000));
    let last = w.elections.last.as_ref().unwrap();
    assert_eq!(last.stage, Stage::Done);
    assert!(w.elections.current.is_none());
    assert_eq!(
        last.tally.iter().sum::<usize>(),
        last.ballots
            .iter()
            .filter(|b| matches!(b.vote, Some(Vote::For(_))))
            .count()
    );
}

#[test]
fn player_candidate_may_decline() {
    let (mut w, r) = world_with_player_rank(6, 0);
    let p = w.player.unwrap();
    if w.is_vassal(p) {
        return;
    }
    w.start_election(t()).unwrap();
    assert_eq!(
        w.elections.current.as_ref().unwrap().stage,
        Stage::Nomination
    );
    assert_eq!(
        w.election_vote(t(), Vote::Abstain),
        Err(ElectError::NoElection)
    );
    w.election_nominate(t(), false).unwrap();
    let e = w
        .elections
        .current
        .as_ref()
        .or(w.elections.last.as_ref())
        .unwrap();
    assert!(!e.candidates.contains(&p));
    assert_eq!(e.declined, vec![p]);
    let next: Vec<usize> = r
        .iter()
        .copied()
        .filter(|&k| k != p && !w.is_vassal(k))
        .take(2)
        .collect();
    assert_eq!(e.candidates, next);
}

/// Игрок — второй кандидат, все выборщики голосуют за первого.
fn player_loses(seed: u64) -> (SimWorld, usize, usize, Vec<usize>) {
    let (mut w, _) = world_with_player_rank(seed, 1);
    w.wars.clear();
    let p = w.player.unwrap();
    w.start_election(t()).unwrap();
    let e = w.elections.current.as_mut().unwrap();
    assert_eq!(e.stage, Stage::Nomination);
    assert_eq!(e.candidates[1], p);
    for b in &mut e.ballots {
        b.vote = Some(Vote::For(0));
    }
    let emperor = e.candidates[0];
    let voters: Vec<usize> = e.electors().collect();
    w.election_nominate(t(), true).unwrap();
    let e = w.elections.current.as_ref().unwrap();
    assert_eq!(e.stage, Stage::Answer);
    assert_eq!(e.tally, vec![5, 0]);
    assert_eq!(w.elections.emperor, Some(emperor), "две трети — коронация");
    (w, p, emperor, voters)
}

#[test]
fn loser_recognizes_emperor() {
    let (mut w, p, emperor, _) = player_loses(7);
    w.election_answer(t(), true).unwrap();
    assert_eq!(w.elections.player_recognized, Some(emperor));
    match &w.elections.last.as_ref().unwrap().outcome {
        Some(Outcome::Crowned {
            emperor: e,
            loser,
            refused,
            wars,
        }) => {
            assert_eq!((*e, *loser, *refused), (emperor, Some(p), false));
            assert!(wars.is_empty());
        }
        o => panic!("{o:?}"),
    }
}

#[test]
fn loser_refuses_and_fights_all_who_voted_against() {
    let (mut w, p, _, voters) = player_loses(7);
    w.election_answer(t(), false).unwrap();
    assert_eq!(w.elections.player_recognized, None);
    let Some(Outcome::Crowned {
        refused: true,
        wars,
        ..
    }) = w.elections.last.as_ref().unwrap().outcome.clone()
    else {
        panic!("{:?}", w.elections.last);
    };
    // вассалы войн не ведут (`dipl_declare_war` Q11): война — с остальными голосовавшими против
    let expected: Vec<usize> = voters
        .iter()
        .copied()
        .filter(|&v| !w.is_vassal(v) && !w.is_vassal(p))
        .collect();
    assert_eq!(wars, expected);
    assert!(wars.iter().all(|&v| w.at_war(p, v)));
}

#[test]
fn ai_loser_answers_itself() {
    let mut w = world(8);
    w.wars.clear();
    w.start_election(t()).unwrap();
    // без игрока выборы кончились сразу; при коронации проигравший ИИ решил сам
    assert!(w.elections.current.is_none());
    if let Some(Outcome::Crowned {
        emperor,
        loser: Some(l),
        refused,
        wars,
    }) = &w.elections.last.as_ref().unwrap().outcome
    {
        let stronger = w.power_board(t(), *l) >= w.power_board(t(), *emperor);
        assert_eq!(*refused, stronger);
        assert!(wars.iter().all(|&v| w.at_war(*l, v)));
    }
}

#[test]
fn claim_fails_without_unanimity_and_brings_war() {
    let (mut w, r) = world_with_player_rank(9, 12);
    let p = w.player.unwrap();
    if w.is_vassal(p) {
        assert_eq!(w.can_claim_title(p), Err(ElectError::Vassal));
        return;
    }
    w.wars.clear();
    for &k in &r {
        if k != p {
            w.diplomacy.relations.set(k, p, -1000);
        }
    }
    assert_eq!(w.claim_title(t(), p), Ok(false));
    let e = w.elections.last.clone().unwrap();
    assert_eq!(e.kind, ElectionKind::Claim);
    assert_eq!(e.ballots.len(), CLAIM_ELECTORS);
    assert_eq!(e.needed(), 7);
    assert_eq!(
        e.electors().collect::<Vec<_>>(),
        r.iter()
            .copied()
            .filter(|&k| k != p)
            .take(7)
            .collect::<Vec<_>>()
    );
    let Some(Outcome::ClaimFailed { wars }) = e.outcome else {
        panic!("{:?}", e.outcome);
    };
    assert!(!wars.is_empty());
    assert!(wars.iter().all(|&v| w.at_war(v, p) && !w.is_vassal(v)));
    assert_eq!(w.elections.emperor, None);
    // повторить можно через PowerRecalcInGame
    assert!(matches!(w.can_claim_title(p), Err(ElectError::Cooldown(ms)) if ms == 1_800_000));
}

#[test]
fn unanimous_claim_crowns() {
    let (mut w, r) = world_with_player_rank(10, 0);
    let p = w.player.unwrap();
    if w.is_vassal(p) {
        return;
    }
    w.wars.clear();
    for &k in r.iter().filter(|&&k| k != p).take(7) {
        // отношения +5, союз +2, сила (сильнейший) +5 — порог 12
        w.diplomacy.relations.set(k, p, 1000);
        w.diplomacy.relations.set_pact(k, p, Some(Pact::Alliance));
    }
    assert_eq!(w.claim_title(t(), p), Ok(true));
    assert_eq!(w.elections.emperor, Some(p));
    assert_eq!(w.can_claim_title(p), Err(ElectError::AlreadyEmperor));
    let e = w.elections.last.as_ref().unwrap();
    assert_eq!(e.tally, vec![7]);
    // RelVoteFor +300 — упор 1000
    assert!(e.electors().all(|v| w.relation(v, p) == 1000));
}

#[test]
fn player_silence_times_out_to_abstain() {
    let (mut w, _) = world_with_player_rank(11, 3);
    let p = w.player.unwrap();
    w.start_election(t()).unwrap();
    assert!(w.elections.current.is_some());
    w.run_ticks(t(), PLAYER_WAIT_MS / w.clock.tick_ms);
    assert!(w.elections.current.is_none());
    let e = w.elections.last.as_ref().unwrap();
    let b = e.ballots.iter().find(|b| b.voter == p).unwrap();
    assert_eq!(b.vote, Some(Vote::Abstain));
}

#[test]
fn dead_emperor_loses_title() {
    let mut w = world(14);
    let Some(dead) = (0..w.kingdoms.len()).find(|&k| !w.alive(k)) else {
        return;
    };
    w.elections.emperor = Some(dead);
    w.run_ticks(t(), 1);
    assert_eq!(w.elections.emperor, None);
}

#[test]
fn elections_survive_save_and_are_deterministic() {
    let (mut w, _, _, _) = player_loses(13);
    w.run_ticks(t(), 3);
    let s = SaveGame::capture(&w, "q19", false).to_json();
    let back = SaveGame::from_json(&s).unwrap();
    assert_eq!(back.world.elections, w.elections);
    let mut back = back.world;
    back.election_answer(t(), false).unwrap();
    w.election_answer(t(), false).unwrap();
    assert_eq!(back.elections, w.elections);
    // старое сохранение без поля — пустые выборы
    let mut v: serde_json::Value = serde_json::from_str(&s).unwrap();
    v["world"].as_object_mut().unwrap().remove("elections");
    let old = SaveGame::from_json(&v.to_string()).unwrap();
    assert_eq!(old.world.elections, Elections::default());
}
