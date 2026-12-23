//! Тесты дипломатии Q11 на таблицах 1.05 (`docs/data/json-full/constants.json` → `econst`).

use crate::data::world::Period;

use super::diplomacy::*;
use super::diplomacy_eval::{Ask, Eval, PairState};
use super::diplomacy_world::Reply;
use super::economy::SimConfig;
use super::family::{FamilyEvent, Stance};
use super::power::KP_MIN;
use super::rng::{SimRng, Stream};
use super::save::SaveGame;
use super::tests::{kingdom, t, wd};
use super::world::SimWorld;

fn world(seed: u64, player: Option<&str>) -> SimWorld {
    let mut w = SimWorld::new(wd(), t(), Period::High, seed, SimConfig::default());
    w.player = player.map(|p| kingdom(&w, p));
    w.refresh(t());
    w.init_diplomacy(t());
    w
}

fn dt() -> DiplTables {
    DiplTables::from_sim(t())
}

#[test]
fn econst_105_values() {
    let d = dt();
    // 1.05, не демо (разбор §«Дипломатия» снят с демо: 1 / 300 / 200 / 200)
    assert_eq!(d.rel_trade_sign, 10);
    assert_eq!(d.rel_capture, 100);
    assert_eq!(d.rel_join_war, 100);
    assert_eq!(d.rel_honor_alliance, 100);
    assert_eq!(
        (d.rel_peace, d.rel_na_sign, d.rel_alliance_sign),
        (100, 50, 50)
    );
    assert_eq!(d.rel_gold_tribute, [50, 100, 250, 500, 1000]);
    assert_eq!(d.rel_cost_base, 80);
    assert_eq!(
        (d.nap_ms, d.long_peace_ms, d.passage_ms),
        (600_000, 1_800_000, 1_200_000)
    );
    assert_eq!(d.tpks, [-200, -150, -100, -50]);
    assert_eq!(d.power_cl, [10, 20, 50, 100]);
    assert_eq!(d.claim_ai, [100, 80, 65, 50]);
    assert_eq!(d.rel_war_cap, -200);
}

#[test]
fn start_rulers_vassals_and_zero_relations() {
    let w = world(7, Some("England"));
    assert_eq!(w.diplomacy.rulers.len(), w.kingdoms.len());
    assert!(w.diplomacy.relations.iter().next().is_none());
    // vassals.ini 1000: Богемия → Германия, Уэльс → Англия
    let (bo, de) = (kingdom(&w, "Bohemia"), kingdom(&w, "Germany"));
    assert_eq!(w.kingdoms[bo].suzerain, Some(de));
    let w2 = world(7, Some("England"));
    assert_eq!(w.diplomacy.rulers, w2.diplomacy.rulers);
    let w3 = world(8, Some("England"));
    assert_ne!(w.diplomacy.rulers, w3.diplomacy.rulers);
}

#[test]
fn treaty_ladder() {
    let mut w = world(1, Some("England"));
    let (en, fr) = (kingdom(&w, "England"), kingdom(&w, "France"));
    let tt = t();
    assert_eq!(
        w.dipl_check(tt, en, fr, &Proposal::NonAggression),
        Err(DiplError::NeedTrade)
    );
    assert_eq!(
        w.dipl_check(tt, en, fr, &Proposal::Alliance),
        Err(DiplError::NeedNap)
    );
    w.diplomacy.relations.set(en, fr, 900);
    assert_eq!(w.propose(tt, en, fr, Proposal::Trade), Ok(Reply::Accepted));
    assert!(w.has_trade(en, fr));
    assert_eq!(w.relation(en, fr), 910);
    assert_eq!(
        w.propose(tt, en, fr, Proposal::NonAggression),
        Ok(Reply::Accepted)
    );
    assert_eq!(w.diplomatic_stance(en, fr), Stance::Nap);
    assert_eq!(w.claim_stance(en, fr), Stance::Nap);
    assert_eq!(
        w.propose(tt, en, fr, Proposal::Alliance),
        Ok(Reply::Accepted)
    );
    assert!(w.allied(en, fr));
    assert_eq!(w.relation(en, fr), 1000);
    assert_eq!(
        w.dipl_check(tt, en, fr, &Proposal::Alliance),
        Err(DiplError::AlreadyHave)
    );
    let kinds: Vec<RumorKind> = w.diplomacy.rumors.iter().map(|r| r.kind).collect();
    assert_eq!(
        kinds,
        [
            RumorKind::Trade,
            RumorKind::NonAggression,
            RumorKind::Alliance
        ]
    );
}

#[test]
fn ai_refuses_from_hatred() {
    let mut w = world(1, Some("England"));
    let (en, fr) = (kingdom(&w, "England"), kingdom(&w, "France"));
    w.diplomacy.relations.set(en, fr, -900);
    let v = w.dipl_verdict(t(), en, fr, &Proposal::Trade);
    assert!(!v.yes(), "{v:?}");
    assert_eq!(w.propose(t(), en, fr, Proposal::Trade), Ok(Reply::Refused));
    assert!(!w.has_trade(en, fr));
}

#[test]
fn nap_expires_unless_friends() {
    let mut w = world(2, Some("England"));
    let (en, fr) = (kingdom(&w, "England"), kingdom(&w, "France"));
    let (sc, ir) = (kingdom(&w, "Scotland"), kingdom(&w, "Ireland"));
    for k in [en, fr, sc, ir] {
        w.diplomacy.rulers[k] = Ruler::default();
    }
    w.diplomacy.ai_paused = true;
    for (a, b, r) in [(en, fr, 300), (sc, ir, 900)] {
        w.diplomacy.relations.set(a, b, r);
        w.propose(t(), a, b, Proposal::Trade).unwrap();
        assert_eq!(
            w.propose(t(), a, b, Proposal::NonAggression),
            Ok(Reply::Accepted)
        );
    }
    let left = w.diplomacy.nap_left_ms(en, fr, w.clock.game_ms).unwrap();
    assert_eq!(left, 600_000);
    w.run_ticks(t(), 600_000 / w.clock.tick_ms + 1);
    // с игроком: 360 < FriendshipByNonAggression 500 — пакт истёк; у пар ИИ, как в exe, сам не истекает (Q35)
    assert!(!w.has_nap(en, fr));
    assert!(w.has_trade(en, fr));
    assert!(
        w.diplomacy
            .rumors
            .iter()
            .any(|r| r.kind == RumorKind::NapExpired && (r.a, r.b) == (en.min(fr), en.max(fr)))
    );
    assert!(w.has_nap(sc, ir));
    assert_eq!(
        w.diplomacy.nap_left_ms(sc, ir, w.tick_time_ms()),
        Some(600_000 - 5_000)
    );
}

#[test]
fn gold_gift_price_and_gratitude() {
    let mut w = world(3, Some("England"));
    let (en, fr) = (kingdom(&w, "England"), kingdom(&w, "France"));
    w.kingdoms[en].treasury.gold = 100_000;
    let cost = w.gift_cost(t(), en, 2);
    let cap = super::treasury::treasury_cap(t(), w.kingdoms[en].balance.income);
    assert_eq!(cost, gift_price(&dt(), 2, cap));
    assert!(cost > 0);
    let fr_gold = w.kingdoms[fr].treasury.gold;
    w.diplomacy.rulers[fr] = Ruler {
        profile: Profile::Default,
        trait_: Trait::Grateful,
        more: [None; 2],
    };
    assert_eq!(
        w.propose(t(), en, fr, Proposal::Gift(Gift::Gold(2))),
        Ok(Reply::Accepted)
    );
    assert_eq!(w.kingdoms[en].treasury.gold, 100_000 - cost);
    assert_eq!(w.kingdoms[fr].treasury.gold, fr_gold + cost);
    assert_eq!(w.relation(en, fr), 250 * 150 / 100);
    // мелкие подарки дороже за единицу отношений
    let c1 = w.gift_cost(t(), en, 0) * 1000 / 50;
    let c5 = w.gift_cost(t(), en, 4);
    assert!(c1 > c5, "{c1} vs {c5}");
    w.kingdoms[en].treasury.gold = 0;
    assert!(matches!(
        w.propose(t(), en, fr, Proposal::Gift(Gift::Gold(4))),
        Err(DiplError::NoGold { .. })
    ));
}

#[test]
fn province_gift_not_capital() {
    let mut w = world(4, Some("England"));
    let (en, fr) = (kingdom(&w, "England"), kingdom(&w, "France"));
    let cap = w.kingdoms[en].capital.unwrap();
    assert_eq!(
        w.dipl_check(t(), en, fr, &Proposal::Gift(Gift::Province(cap))),
        Err(DiplError::Capital)
    );
    assert_eq!(
        w.dipl_check(t(), fr, en, &Proposal::Demand(Gift::Province(cap))),
        Err(DiplError::Capital)
    );
    let other = *w.kingdoms[en]
        .provinces
        .iter()
        .find(|&&p| p != cap)
        .unwrap();
    assert_eq!(
        w.propose(t(), en, fr, Proposal::Gift(Gift::Province(other))),
        Ok(Reply::Accepted)
    );
    assert_eq!(w.province(other).unwrap().owner, Some(fr));
    // RelRealmTribute 1500 упирается в потолок; взятие провинции миром — без RelCapture
    assert_eq!(w.relation(en, fr), 1000);
}

#[test]
fn war_breaks_treaties_with_kp() {
    let mut w = world(5, Some("England"));
    let (en, fr, ca) = (
        kingdom(&w, "England"),
        kingdom(&w, "France"),
        kingdom(&w, "Castilia"),
    );
    w.diplomacy.relations.set(en, fr, 900);
    w.propose(t(), en, fr, Proposal::Trade).unwrap();
    w.propose(t(), en, fr, Proposal::NonAggression).unwrap();
    // Кастилия — союзница Франции, честная
    w.diplomacy.relations.set(fr, ca, 1000);
    w.propose(t(), fr, ca, Proposal::Trade).unwrap();
    w.propose(t(), fr, ca, Proposal::NonAggression).unwrap();
    w.propose(t(), fr, ca, Proposal::Alliance).unwrap();
    w.diplomacy.rulers[ca] = Ruler {
        profile: Profile::Good,
        trait_: Trait::Honourable,
        more: [None; 2],
    };
    let kp0 = w.kingdoms[en].power;
    let others0 = w.relation(en, ca);
    w.dipl_declare_war(t(), en, fr).unwrap();
    assert!(w.at_war(en, fr));
    assert!(!w.has_nap(en, fr) && !w.has_trade(en, fr));
    // пакт −2, торговля −1, нападение на друга (≥ 500) −1
    assert_eq!(w.kingdoms[en].power, (kp0 - 4).max(KP_MIN));
    assert_eq!(w.relation(en, fr), dt().rel_war_cap as i32);
    // вероломство помнят и соседи; союзницу сама война не втягивает — её зовут (Q35, `x:5aba10`)
    assert!(w.relation(en, ca) <= others0 - dt().rel_na_break as i32);
    assert!(!w.at_war(en, ca));
}

#[test]
fn dishonor_ally_costs_power() {
    let mut w = world(5, Some("England"));
    let (en, fr, ca) = (
        kingdom(&w, "England"),
        kingdom(&w, "France"),
        kingdom(&w, "Castilia"),
    );
    w.diplomacy.relations.set(fr, ca, 1000);
    w.propose(t(), fr, ca, Proposal::Trade).unwrap();
    w.propose(t(), fr, ca, Proposal::NonAggression).unwrap();
    w.propose(t(), fr, ca, Proposal::Alliance).unwrap();
    w.diplomacy.relations.set(ca, en, 900);
    w.kingdoms[ca].power = 5;
    w.dipl_declare_war(t(), en, fr).unwrap();
    // Франция зовёт, Кастилия отказывает (`x:5ab240`): союз рухнул; Сила — за
    // бесчестье 2, союз 3, пакт 2 и торговлю 1
    w.ai_let_down(t(), &dt(), fr, ca, &Proposal::CallToArms(en), en);
    assert!(!w.at_war(en, ca) && !w.allied(fr, ca));
    assert_eq!(w.kingdoms[ca].power, 5 - 8);
    assert!(
        w.diplomacy
            .rumors
            .iter()
            .any(|r| r.kind == RumorKind::Dishonor && r.a == ca)
    );
}

#[test]
fn peace_truce_and_attack_soon() {
    let mut w = world(6, Some("England"));
    let (en, sc) = (kingdom(&w, "England"), kingdom(&w, "Scotland"));
    w.dipl_declare_war(t(), en, sc).unwrap();
    assert_eq!(
        w.dipl_check(t(), en, sc, &Proposal::Trade),
        Err(DiplError::AtWar)
    );
    // белый мир от Англии: Шотландия решает; заставляем согласиться дружбой
    w.make_peace(t(), en, sc);
    assert!(w.diplomacy.truce_left_ms(en, sc, w.clock.game_ms).is_some());
    assert_eq!(w.relation(en, sc), -200 + 100);
    w.kingdoms[en].power = 0;
    w.dipl_declare_war(t(), en, sc).unwrap();
    assert_eq!(w.kingdoms[en].power, -5);
}

#[test]
fn peace_terms_tribute_and_vassal() {
    let mut w = world(9, Some("England"));
    let (en, sc) = (kingdom(&w, "England"), kingdom(&w, "Scotland"));
    w.declare_war(t(), en, sc);
    // Англия игрок: Шотландия предлагает мир → в очередь
    assert_eq!(
        w.propose(t(), sc, en, Proposal::Peace(PeaceTerms::BecomeVassal)),
        Ok(Reply::Queued)
    );
    assert_eq!(w.diplomacy.offers.len(), 1);
    assert_eq!(w.answer_offer(t(), 0, true), Ok(Reply::Accepted));
    assert!(!w.at_war(en, sc));
    assert_eq!(w.kingdoms[sc].suzerain, Some(en));
    // вассал торгует сам, но союзы и войны — дело сюзерена
    let fr = kingdom(&w, "France");
    assert_eq!(w.dipl_check(t(), sc, fr, &Proposal::Trade), Ok(()));
    assert_eq!(
        w.dipl_check(t(), sc, fr, &Proposal::Alliance),
        Err(DiplError::Vassal)
    );
    assert_eq!(w.dipl_declare_war(t(), sc, fr), Err(DiplError::Vassal));
    // независимость = война; Сила обоим
    w.kingdoms[en].power = 0;
    w.kingdoms[sc].power = 0;
    assert_eq!(w.claim_independence(t(), sc), Ok(en));
    assert!(w.at_war(en, sc));
    assert_eq!((w.kingdoms[sc].power, w.kingdoms[en].power), (-3, -1));
}

#[test]
fn capture_and_votes_change_relations() {
    let mut w = world(10, None);
    let (en, fr) = (kingdom(&w, "England"), kingdom(&w, "France"));
    let p = *w.kingdoms[fr]
        .provinces
        .iter()
        .find(|&&p| Some(p) != w.kingdoms[fr].capital)
        .unwrap();
    w.diplomacy.ai_paused = true;
    w.declare_war(t(), en, fr);
    // война: не выше RelWarCap −200; взятие силой −RelCapture 100 за уровень города; мир +RelPeace 100
    let level = w.province(p).unwrap().town.level.max(1) as i32;
    w.conquer(t(), p, en).unwrap();
    let after = -200 - 100 * level;
    assert_eq!(w.relation(en, fr), after);
    w.make_peace(t(), en, fr);
    assert_eq!(w.relation(en, fr), after + 100);
    w.vote_relation(t(), en, fr, true);
    assert_eq!(w.relation(en, fr), after + 400);
    w.vote_relation(t(), en, fr, false);
    assert_eq!(w.relation(en, fr), (after - 100).max(-1000));
}

#[test]
fn family_hook_relations_and_king_death() {
    let mut w = world(11, None);
    let (en, fr) = (kingdom(&w, "England"), kingdom(&w, "France"));
    w.diplomacy_family_hook(&FamilyEvent::Relation {
        a: en,
        b: fr,
        delta: 1000,
    });
    assert_eq!(w.relation(en, fr), 1000);
    w.diplomacy_family_hook(&FamilyEvent::KingDied {
        kingdom: fr,
        king: "x".into(),
        cause: super::knights_world::DeathCause::Age,
    });
    w.run_ticks(t(), 1);
    // KDRelHiPer 25 %: 1000 → 750 (ИИ за такт мог добавить свои шаги, но не к этой паре — она уже союз-кандидат)
    assert!(
        w.relation(en, fr) <= 760 && w.relation(en, fr) >= 700,
        "{}",
        w.relation(en, fr)
    );
}

#[test]
fn ai_diplomacy_signs_treaties_deterministically() {
    let run = |seed| {
        let mut w = world(seed, None);
        w.run_ticks(t(), 12 * 30); // 30 минут игрового времени
        (
            w.trade_agreements.len(),
            w.diplomacy.relations.pacts().count(),
            w.wars.len(),
            w.diplomacy.rumors.len(),
            w.diplomacy.rumors.clone(),
        )
    };
    let a = run(21);
    assert!(a.0 > 0, "ИИ не заключил ни одного торгового договора");
    assert!(a.3 > 0);
    assert_eq!(a, run(21));
}

#[test]
fn ai_offers_reach_player_queue() {
    let mut w = world(22, Some("France"));
    let fr = w.player.unwrap();
    for _ in 0..40 {
        w.run_ticks(t(), 12);
        if !w.diplomacy.offers.is_empty() {
            break;
        }
    }
    assert!(
        w.diplomacy.offers.iter().all(|o| o.from != fr),
        "{:?}",
        w.diplomacy.offers
    );
}

#[test]
fn power_board_and_elections() {
    let mut w = world(12, None);
    let d = dt();
    let fr = kingdom(&w, "France");
    let r = w.power_rating(&d, fr);
    assert!(r > 0);
    assert_eq!(w.diplomacy.power.recalcs, 0);
    assert!(!w.elections_due(t()));
    // PowerRecalcBeg 5 мин, затем раз в 30 мин; выборы — каждый 3-й пересчёт
    w.run_ticks(t(), 300_000 / w.clock.tick_ms);
    assert_eq!(w.diplomacy.power.recalcs, 1);
    w.run_ticks(t(), 2 * 1_800_000 / w.clock.tick_ms);
    assert_eq!(w.diplomacy.power.recalcs, 3);
    assert!(w.elections_due(t()));
}

#[test]
fn diplomacy_survives_save() {
    let mut w = world(13, Some("England"));
    let (en, fr) = (kingdom(&w, "England"), kingdom(&w, "France"));
    w.diplomacy.relations.set(en, fr, 900);
    w.propose(t(), en, fr, Proposal::Trade).unwrap();
    w.propose(t(), en, fr, Proposal::NonAggression).unwrap();
    w.run_ticks(t(), 5);
    let s = SaveGame::capture(&w, "q11", false).to_json();
    let back = SaveGame::from_json(&s).unwrap();
    assert_eq!(back.world.diplomacy, w.diplomacy);
    assert!(back.world.has_nap(en, fr));
}

#[test]
fn rumor_text() {
    let r = Rumor {
        at_ms: 0,
        kind: RumorKind::NonAggression,
        a: 0,
        b: 1,
    };
    assert_eq!(
        r.text_ru("Швеция", "Новгород"),
        "Швеция и Новгород подписывают пакт о ненападении."
    );
}

// ---------------------------------------------------------------------------------------------
// Q35: оценка держав ИИ и начало партии
// ---------------------------------------------------------------------------------------------

/// Пороги решений (`x:5a4650`…`x:5a46f0`).
#[test]
fn eval_thresholds() {
    let e = |wp, pp| Eval {
        wp,
        pp,
        ..Eval::default()
    };
    assert!(e(10, 5).war() && !e(9, 0).war() && !e(10, 6).war());
    let need = |x: Eval| {
        (
            x.peace_need(),
            x.trade_need(),
            x.nap_need(),
            x.alliance_need(),
        )
    };
    assert_eq!(need(e(0, 0)), (5, 5, 15, 20));
    assert_eq!(need(e(10, 0)), (15, 25, 40, 60));
    assert!(e(10, 14).breaks() && !e(10, 15).breaks());
}

/// Ненависть соседа — довод за войну, дружба — против; свежий мир удерживает, вассала годы тянут к независимости.
#[test]
fn eval_reads_relation_peace_and_vassalage() {
    let mut w = world(3, None);
    let (en, sc, wa) = (
        kingdom(&w, "England"),
        kingdom(&w, "Scotland"),
        kingdom(&w, "Wales"),
    );
    let d = dt();
    let ask = |w: &SimWorld, a, b| {
        let v = w.ai_view(t());
        w.ai_eval(t(), &d, &v, (a, b), Ask::War, 0)
    };
    w.diplomacy.relations.set(en, sc, -500);
    let hate = ask(&w, en, sc);
    w.diplomacy.relations.set(en, sc, 500);
    let love = ask(&w, en, sc);
    assert!(hate.war() && hate.terms.rel < 0, "{hate:?}");
    assert!(!love.war() && love.terms.rel > 0, "{love:?}");
    // свежий мир: +30 за мир, через `LongPeaceTime` — ничего
    w.diplomacy.relations.set(en, sc, -500);
    w.clock.game_ms = 60_000;
    w.ticks_done = 12;
    w.declare_war(t(), en, sc);
    w.make_peace(t(), en, sc);
    w.diplomacy.relations.set(en, sc, -500);
    assert!(ask(&w, en, sc).terms.sta >= 30);
    assert!(!ask(&w, en, sc).war());
    // вассал: спустя `NonAggressionTime` — по доводу за минуту, до 30
    let sta = |w: &mut SimWorld, min: u64| {
        w.clock.game_ms = min * 60_000;
        w.ticks_done = min * 12;
        ask(w, wa, en).terms.sta
    };
    assert_eq!(
        [5, 20, 60].map(|m| sta(&mut w, m)),
        [0, -10, -30],
        "Уэльс — вассал Англии"
    );
}

/// `x:6584c0`: к началу партии отношения соседей — −500…500 через 250, дальних — 0, а войны, торговля и пакты уже есть —
/// и у державы игрока; вассалы с сюзеренами не ссорятся.
#[test]
fn europe_is_settled_before_the_first_tick() {
    let settle = |player| {
        let mut w = world(4, player);
        // без карты соседи — все: смежность не нужна, проверяем саму раздачу
        w.settle_europe(t());
        w
    };
    let w = settle(None);
    assert!(w.wars.len() > 5 && w.trade_agreements.len() > 5);
    let n = w.kingdoms.len();
    for a in 0..n {
        for b in a + 1..n {
            if w.vassal_pair(a, b) {
                assert!(!w.at_war(a, b) && w.relation(a, b) == 0);
            } else if !w.at_war(a, b) {
                assert_eq!(w.relation(a, b) % 250, 0);
            }
            assert_ne!(w.pair_state(a, b), PairState::Neutral);
        }
    }
    assert!(w.diplomacy.rumors.is_empty());
    // держава игрока — такая же, как все: выбор её Европу не меняет
    let en = settle(Some("England"));
    assert_eq!(en.wars, w.wars);
    assert_eq!(en.trade_agreements, w.trade_agreements);
    assert!(en.player.is_some());
    // и переживает сохранение
    let s = SaveGame::capture(&w, "q35", false).to_json();
    assert_eq!(
        SaveGame::from_json(&s).unwrap().world.diplomacy,
        w.diplomacy
    );
}

/// Проигравший торгуется (`x:5ab320`): уступает ровно столько, чтобы победитель согласился, — и свой белый мир
/// победителю не навязать.
#[test]
fn the_loser_pays_for_peace() {
    let mut w = world(8, None);
    let (en, sc) = (kingdom(&w, "England"), kingdom(&w, "Scotland"));
    w.declare_war(t(), en, sc);
    // четверть часа войны: первый запал прошёл
    w.clock.game_ms = 900_000;
    w.ticks_done = 180;
    let p = pair(en, sc);
    let score = if en < sc { [2, 0] } else { [0, 2] };
    w.diplomacy.memory.score.insert(p, score);
    let (d, v) = (dt(), w.ai_view(t()));
    let white = Proposal::Peace(PeaceTerms::White);
    assert!(w.offer_value(t(), &d, &v, (sc, en), &white, 0) < w.offer_need(en, sc));
    // условия берутся наугад, но сделка — только если победителю хватает: за сто попыток она находится, и не пустая
    let deals: Vec<_> = (0..100)
        .filter_map(|i| {
            let mut rng = SimRng::stream(8, Stream::Diplomacy, i);
            w.bargain(t(), &d, &v, (sc, en), &mut rng)
        })
        .collect();
    assert!(!deals.is_empty() && deals.iter().all(|x| x.items().count() > 0));
    // побеждающей Англии просить мира не за что: Шотландия и так согласна
    let mut rng = SimRng::stream(8, Stream::Diplomacy, 1);
    assert!(w.offer_value(t(), &d, &v, (en, sc), &white, 0) >= 0);
    assert!(w.bargain(t(), &d, &v, (en, sc), &mut rng).is_none());
}
