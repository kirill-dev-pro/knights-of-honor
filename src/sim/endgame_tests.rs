//! Тесты концовок и счёта Q22: условия, статистика по событиям, формулы exe `FUN_006a48a0`, автосохранение,
//! сохранение и загрузка.

use crate::data::world::Period;

use super::army::{ArmyEvent, BattleKind, Side};
use super::battle::{BattleReport, LeadChoice, SideReport};
use super::court::Knight;
use super::diplomacy::RumorKind;
use super::economy::SimConfig;
use super::endgame::*;
use super::save::SaveGame;
use super::tables::Profession;
use super::tests::{kingdom, t, wd};
use super::world::{SimEvent, SimWorld};

fn world(player: &str) -> SimWorld {
    let mut w = SimWorld::new(wd(), t(), Period::High, 5, SimConfig::default());
    w.player = Some(kingdom(&w, player));
    w.refresh(t());
    w.init_diplomacy(t());
    // без ходов ИИ: проверяем условия и счётчики, а не чужие войны
    w.diplomacy.ai_paused = true;
    w
}

#[test]
fn no_ending_at_start_and_ticks_run() {
    let mut w = world("England");
    w.run_ticks(t(), 3);
    assert_eq!(w.game_over(), None);
    assert_eq!(w.ending_check(), None);
    assert!(w.endgame.stats.probes >= 2);
}

#[test]
fn military_defeat_when_last_province_lost() {
    let mut w = world("England");
    let p = w.player.unwrap();
    let fr = kingdom(&w, "France");
    for id in w.kingdoms[p].provinces.clone() {
        w.conquer(t(), id, fr).unwrap();
    }
    assert_eq!(w.ending_check(), Some(EndKind::MilitaryDefeat));
    w.run_ticks(t(), 1);
    let e = w.game_over().expect("партия окончена");
    assert_eq!(e.kind, EndKind::MilitaryDefeat);
    assert_eq!(e.kind.title(), EndTitle::Defeat);
    assert_eq!(e.kind.picture(), "end_militarydefeat");
    // счётчики стоят: дальнейшие такты концовку не меняют
    let stats = w.endgame.stats.clone();
    w.run_ticks(t(), 2);
    assert_eq!(w.game_over(), Some(e));
    assert_eq!(w.endgame.stats, stats);
}

#[test]
fn military_victory_needs_every_province() {
    let mut w = world("England");
    let p = w.player.unwrap();
    let ids: Vec<_> = w.provinces.iter().map(|pr| pr.id).collect();
    // все, кроме одной — ещё не победа
    for &id in &ids[..ids.len() - 1] {
        let _ = w.conquer(t(), id, p);
    }
    let last = *ids.last().unwrap();
    if w.province(last).unwrap().owner != Some(p) {
        assert_eq!(w.ending_check(), None);
    }
    let _ = w.conquer(t(), last, p);
    assert_eq!(w.ending_check(), Some(EndKind::MilitaryVictory));
    w.run_ticks(t(), 1);
    assert_eq!(w.game_over().unwrap().kind, EndKind::MilitaryVictory);
    assert!(EndKind::MilitaryVictory.victory());
}

#[test]
fn vassal_lands_do_not_count_for_conquest_by_default() {
    const { assert!(!CONQUEST_VASSALS_COUNT) };
    let mut w = world("England");
    let p = w.player.unwrap();
    let fr = kingdom(&w, "France");
    for id in w.provinces.iter().map(|pr| pr.id).collect::<Vec<_>>() {
        let _ = w.conquer(t(), id, p);
    }
    // одну провинцию — вассалу
    let id = w.provinces[0].id;
    w.conquer(t(), id, fr).unwrap();
    w.kingdoms[fr].suzerain = Some(p);
    assert_eq!(w.ending_check(), None);
}

#[test]
fn emperor_title_wins_recognition_loses() {
    let mut w = world("France");
    let p = w.player.unwrap();
    w.elections.emperor = Some(p);
    assert_eq!(w.ending_check(), Some(EndKind::Emperor));

    let mut w = world("France");
    let hre = kingdom(&w, "England");
    w.elections.emperor = Some(hre);
    assert_eq!(
        w.ending_check(),
        None,
        "чужой император без признания — не конец"
    );
    w.elections.player_recognized = Some(hre);
    assert_eq!(w.ending_check(), Some(EndKind::OtherEmperor));
    w.run_ticks(t(), 1);
    assert_eq!(w.game_over().unwrap().kind, EndKind::OtherEmperor);
    assert_eq!(EndKind::OtherEmperor.picture(), "end_otheremperor");
}

#[test]
fn retirement_and_minor_end_once() {
    let mut w = world("England");
    w.run_ticks(t(), 2);
    w.end_game(EndKind::Retirement);
    let e = w.game_over().unwrap();
    assert_eq!(e.kind, EndKind::Retirement);
    assert_eq!(e.kind.title(), EndTitle::Retire);
    assert_eq!(e.ticks, 2);
    // повторная концовка не перебивает первую, статистика после конца не идёт
    w.end_game(EndKind::Minor);
    assert_eq!(w.game_over().unwrap().kind, EndKind::Retirement);
    let probes = w.endgame.stats.probes;
    w.run_ticks(t(), 2);
    assert_eq!(w.endgame.stats.probes, probes);
    assert_eq!(w.game_over().unwrap().at_ms, e.at_ms);
}

#[test]
fn every_kind_has_picture_and_title() {
    let pics: std::collections::BTreeSet<_> = EndKind::ALL.iter().map(|k| k.picture()).collect();
    assert_eq!(pics.len(), 6);
    assert_eq!(EndKind::Emperor.picture(), "end_becomeemperor");
    assert_eq!(EndKind::Retirement.picture(), "end_retire");
    assert_eq!(EndKind::Minor.title(), EndTitle::Victory);
}

#[test]
fn category_formulas_match_exe() {
    let mut s = GameStats {
        battles: 10,
        battles_won: 6,
        battles_close: 2,
        battles_turned: 1,
        battles_plunder: 3,
        battles_conquest: 4,
        battles_cities_lost: 1,
        ..GameStats::default()
    };
    // армия: (((4 − 1 + 1)·2 + 6 + 2)·2 + 10 + 3 = (8 + 8)·2 + 13 = 45
    assert_eq!(category_scores(&s, 0)[0], 45);

    s.gold_earned = 50_000;
    s.gold_spent = 25_000;
    s.piety_earned = 1000;
    s.piety_spent = 500;
    s.books_earned = 300;
    s.books_spent = 100;
    s.buildings = 7;
    // экономика: 10 + 5 + 2 + 1 + 3 + 1 + 7 = 29
    assert_eq!(category_scores(&s, 0)[1], 29);
    // вера: piety 500/50 + 1000/100 = 20 (+ ничего)
    assert_eq!(category_scores(&s, 0)[6], 20);

    let d = GameStats {
        props: 3,
        props_accepted: 2,
        props_rcvd: 4,
        props_rcvd_accepted: 1,
        wars: 2,
        peaces: 1,
        trades: 2,
        break_trades: 1,
        pacts: 1,
        break_pacts: 0,
        dishonor_alliance: 1,
        vassals_got: 2,
        vassals_lost: 1,
        became_vassal: 0,
        ceased_vassal: 1,
        marriages: 1,
        relation_sum: 2000,
        probes: 10,
        vassal_income: 10_000,
        vassal_expenses: 3000,
        ..GameStats::default()
    };
    // a = (1−0)·2 = 2; b = (2−1)·2 = 2; c = (2−1+2)·2 = 6; d = (6−2−0−1+2)·2 = 10;
    // e = (10+1+3+1)·2 = 30; + (200+1000)/10 = 120; + 5 − 3 + 2 + 1 + 4 + 2 = 161
    assert_eq!(category_scores(&d, 0)[2], 161);

    let e = GameStats {
        spy_actions: 5,
        spy_success: 3,
        spied_actions: 1,
        spied_success: 1,
        spy_infiltrated: 2,
        spy_succ_infiltrated: 2,
        spied_infiltrated: 1,
        spied_succ_infiltrated: 1,
        spy_imprison: 2,
        spied_imprison: 1,
        ..GameStats::default()
    };
    // (5−1−1−1)·2 = 4; ((3−1)·2 + 2)·5 = 30; + 2·3 = 6; −1 + 2 → 41
    assert_eq!(category_scores(&e, 0)[3], 41);

    let k = GameStats {
        disorders: 2,
        rebels: 1,
        quests: 3,
        quests_succeeded: 2,
        imprison: 1,
        imprisoned: 2,
        happiness_sum: 50,
        power_sum: 20,
        probes: 10,
        ..GameStats::default()
    };
    // ((10−2)·5 + 2·2 − 2 + 1)·2 = 86; + 20·5/10 = 10; + 50/10 = 5; − 3 + 3 = 101
    assert_eq!(category_scores(&k, 0)[4], 101);

    let n = GameStats {
        nobles: [3, 1, 1, 0, 2, 1],
        nobles_lost: [1, 0, 0, 0, 0, 1],
        family_hired: 2,
        kings_died: 1,
        princes_died: 1,
        ..GameStats::default()
    };
    // 5·2 + 1 + 2 + 0 + 1·2 + 0 = 15; + 2 − 5 − 1 = 11; + двор 20 = 31
    assert_eq!(category_scores(&n, 20)[5], 31);
    // итог: (дипл + знать + шпионаж)·2 + армия·5 + экономика·3 + держава + вера
    assert_eq!(
        total_score(1, 2, 3, 4, 5, 6, 7),
        (3 + 6 + 4) * 2 + 5 + 6 + 5 + 7
    );
}

#[test]
fn noble_weights_from_exe_table() {
    // exe DAT_008679a8: Marshal 5, Trader 1, Missionary 2, Farmer 1, Builder 1, Spy 2
    let idx = |p| Profession::ALL.iter().position(|&x| x == p).unwrap();
    assert_eq!(NOBLE_WEIGHT[idx(Profession::Marshal)], 5);
    assert_eq!(NOBLE_WEIGHT[idx(Profession::Merchant)], 1);
    assert_eq!(NOBLE_WEIGHT[idx(Profession::Cleric)], 2);
    assert_eq!(NOBLE_WEIGHT[idx(Profession::Landlord)], 1);
    assert_eq!(NOBLE_WEIGHT[idx(Profession::Builder)], 1);
    assert_eq!(NOBLE_WEIGHT[idx(Profession::Spy)], 2);
}

fn report(
    battle: u32,
    kind: BattleKind,
    att: usize,
    def: usize,
    winner: Side,
    men: [u32; 2],
) -> BattleReport {
    BattleReport {
        battle,
        kind,
        province: 1,
        winner,
        ended_ms: 0,
        secs: 10,
        sides: [
            SideReport {
                kingdom: Some(att),
                men_start: men[0],
                ..SideReport::default()
            },
            SideReport {
                kingdom: Some(def),
                men_start: men[1],
                ..SideReport::default()
            },
        ],
        happiness: 0,
        conquered: false,
        plundered: false,
        sally: false,
    }
}

fn ended(battle: u32) -> SimEvent {
    SimEvent::Army(ArmyEvent::BattleEnded {
        battle,
        winner: Side::Attacker,
        province: 1,
    })
}

#[test]
fn battle_stats_from_reports() {
    let mut w = world("England");
    let p = w.player.unwrap();
    let fr = kingdom(&w, "France");
    // 1: наш штурм, вели сами, людей меньше — победа «вопреки» и взятие
    w.combat.reports.push(report(
        1,
        BattleKind::TownAssault,
        p,
        fr,
        Side::Attacker,
        [100, 300],
    ));
    w.combat.lead.insert(1, LeadChoice::Lead);
    // 2: нас ограбили — бой, поражение защитника, не наш грабёж
    w.combat.reports.push(report(
        2,
        BattleKind::Plunder,
        fr,
        p,
        Side::Attacker,
        [200, 50],
    ));
    // 3: наш грабёж, победа
    w.combat.reports.push(report(
        3,
        BattleKind::Plunder,
        p,
        fr,
        Side::Attacker,
        [200, 50],
    ));
    // 4: осада нашего города — проиграли, город потерян
    w.combat.reports.push(report(
        4,
        BattleKind::Siege,
        fr,
        p,
        Side::Attacker,
        [500, 100],
    ));
    // 5: чужой бой
    let de = kingdom(&w, "Scotland");
    w.combat.reports.push(report(
        5,
        BattleKind::OpenField,
        fr,
        de,
        Side::Defender,
        [1, 1],
    ));
    for b in 1..=5 {
        w.events.push(ended(b));
    }
    // повтор события — не считается дважды
    w.events.push(ended(1));
    w.endgame_observe(t());
    let s = &w.endgame.stats;
    assert_eq!(s.battles, 4);
    assert_eq!(s.battles_won, 2);
    assert_eq!(s.battles_close, 1);
    assert_eq!(s.battles_turned, 1);
    assert_eq!(s.battles_plunder, 1);
    assert_eq!(s.battles_conquest, 1);
    assert_eq!(s.battles_cities_lost, 1);
    // уже просмотренные события не идут второй раз
    w.endgame_observe(t());
    assert_eq!(w.endgame.stats.battles, 4);
    // UI забрал очередь — курсор с нуля
    let _ = w.take_events();
    assert_eq!(w.endgame.cursor, 0);
}

#[test]
fn rumors_feed_diplomacy_stats() {
    let mut w = world("England");
    let p = w.player.unwrap();
    let fr = kingdom(&w, "France");
    let sc = kingdom(&w, "Scotland");
    w.run_ticks(t(), 1);
    let now = w.clock.game_ms;
    let d = &mut w.diplomacy;
    d.rumor(now, RumorKind::War, p, fr);
    d.rumor(now, RumorKind::Peace, fr, p);
    d.rumor(now, RumorKind::Trade, p, sc);
    d.rumor(now, RumorKind::BreakTrade, p, sc);
    d.rumor(now, RumorKind::Alliance, sc, p);
    d.rumor(now, RumorKind::Vassal, sc, p);
    d.rumor(now, RumorKind::Independence, sc, p);
    d.rumor(now, RumorKind::Marriage, p, fr);
    d.rumor(now, RumorKind::Dishonor, p, sc);
    d.rumor(now, RumorKind::War, fr, sc); // не наша
    w.endgame_observe(t());
    let s = &w.endgame.stats;
    assert_eq!((s.wars, s.peaces, s.trades, s.break_trades), (1, 1, 1, 1));
    assert_eq!((s.pacts, s.vassals_got, s.vassals_lost), (1, 1, 1));
    assert_eq!((s.marriages, s.dishonor_alliance), (1, 1));
    assert_eq!(w.endgame.rumors_seen, w.diplomacy.rumors_total);
    // объявление войны через дипломатию — слух и счётчик
    let wars = w.endgame.stats.wars;
    w.dipl_declare_war(t(), p, sc).unwrap();
    w.endgame_observe(t());
    assert_eq!(w.endgame.stats.wars, wars + 1);
}

#[test]
fn proposals_counted() {
    let mut w = world("England");
    let p = w.player.unwrap();
    w.stat_proposal(p, 3, Some(true), false);
    w.stat_proposal(p, 3, Some(false), false);
    w.stat_proposal(3, p, None, false);
    w.stat_proposal(3, p, Some(true), true);
    w.stat_proposal(3, p, Some(false), true);
    let s = &w.endgame.stats;
    assert_eq!((s.props, s.props_accepted), (2, 1));
    assert_eq!((s.props_rcvd, s.props_rcvd_accepted), (1, 1));
}

#[test]
fn treasury_changes_split_into_earned_and_spent() {
    let mut w = world("England");
    let p = w.player.unwrap();
    w.run_ticks(t(), 3);
    let s0 = w.endgame.stats.clone();
    assert!(s0.gold_earned > 0, "доход тактов — «поступило»");
    // трата между тактами — «потрачено»
    w.kingdoms[p].treasury.gold -= 700;
    w.run_ticks(t(), 1);
    let s1 = &w.endgame.stats;
    assert!(
        s1.gold_spent >= s0.gold_spent + 700,
        "{} → {}",
        s0.gold_spent,
        s1.gold_spent
    );
}

#[test]
fn court_changes_count_hired_and_lost() {
    let mut w = world("England");
    let p = w.player.unwrap();
    w.run_ticks(t(), 1);
    let base = w.endgame.stats.nobles;
    let id = w.kingdoms[p]
        .court
        .add(Knight::new(Profession::Merchant, 0))
        .unwrap();
    w.run_ticks(t(), 1);
    let mi = Profession::ALL
        .iter()
        .position(|&x| x == Profession::Merchant)
        .unwrap();
    assert_eq!(w.endgame.stats.nobles[mi], base[mi] + 1);
    w.kingdoms[p].court.remove(id);
    w.run_ticks(t(), 1);
    assert_eq!(w.endgame.stats.nobles_lost[mi], 1);
    // двор: король-маршал (5 × (звёзды + 1)) входит в «знать»
    assert!(w.court_value(p) >= 5);
}

#[test]
fn autosave_interval_in_game_minutes() {
    assert!(!autosave_due(0, 10_000_000, 0), "выкл");
    assert!(!autosave_due(0, 15 * 60_000 - 1, 15));
    assert!(autosave_due(0, 15 * 60_000, 15));
    assert!(autosave_due(60_000, 31 * 60_000, 30));
    assert_eq!(AUTOSAVE_MINUTES, [0, 15, 30, 60]);
    let mut w = world("England");
    w.clock.game_ms = 16 * 60_000;
    assert!(w.autosave_due(15));
    w.mark_autosaved();
    assert!(!w.autosave_due(15));
    w.clock.game_ms += 15 * 60_000;
    assert!(w.autosave_due(15));
    w.end_game(EndKind::Retirement);
    assert!(!w.autosave_due(15), "после концовки не сохраняемся");
}

#[test]
fn score_card_ranks_alive_kingdoms() {
    let mut w = world("England");
    w.run_ticks(t(), 2);
    let p = w.player.unwrap();
    let c = w.score_card(t());
    let alive = (0..w.kingdoms.len()).filter(|&k| w.alive(k)).count();
    for r in [&c.rank_mil, &c.rank_econ, &c.rank_dipl, &c.rank_total] {
        assert_eq!(r.len(), alive);
        assert!(ScoreCard::place(r, p).is_some());
    }
    // рейтинги по убыванию
    assert!(
        c.rank_econ
            .windows(2)
            .all(|x| c.rating_econ[x[0]] >= c.rating_econ[x[1]])
    );
    // доля от лидера — не больше 100 у каждой из трёх
    let lead = c.rank_mil[0];
    assert!(c.rating_mil[lead] >= c.rating_mil[p]);
    assert_eq!(c.get(ScoreCat::Kingdom), c.kingdom + c.religion);
    assert_eq!(
        c.total,
        total_score(
            c.military,
            c.economy,
            c.diplomacy,
            c.espionage,
            c.kingdom,
            c.knights,
            c.religion
        )
    );
}

#[test]
fn save_load_keeps_endgame_and_old_saves_load() {
    let mut w = world("England");
    w.run_ticks(t(), 3);
    w.endgame.stats.battles = 7;
    w.mark_autosaved();
    w.end_game(EndKind::Minor);
    let json = SaveGame::capture(&w, "q22", true).to_json();
    let back = SaveGame::from_json(&json).unwrap();
    assert_eq!(back.world.endgame.over, w.endgame.over);
    assert_eq!(back.world.endgame.stats, w.endgame.stats);
    assert_eq!(back.world.endgame.autosave_ms, w.endgame.autosave_ms);
    assert_eq!(back.world.diplomacy.rumors_total, w.diplomacy.rumors_total);
    // сохранение до Q22: без поля `endgame` и счётчика слухов — грузится, концовки нет
    let mut v: serde_json::Value = serde_json::from_str(&json).unwrap();
    v["world"].as_object_mut().unwrap().remove("endgame");
    v["world"]["diplomacy"]
        .as_object_mut()
        .unwrap()
        .remove("rumors_total");
    let old = SaveGame::from_json(&v.to_string()).unwrap();
    assert_eq!(old.world.endgame, Endgame::default());
    assert_eq!(old.world.diplomacy.rumors_total, 0);
}

#[test]
fn quests_counted_once_per_event() {
    let mut w = world("England");
    w.stat_quest(4, false);
    w.stat_quest(4, false);
    w.stat_quest(9, false);
    w.stat_quest(4, true);
    w.stat_quest(4, true);
    let s = &w.endgame.stats;
    assert_eq!((s.quests, s.quests_succeeded), (2, 1));
    // выполнено без «принято» (итог пришёл первым) — тоже задание
    w.stat_quest(11, true);
    assert_eq!(
        (w.endgame.stats.quests, w.endgame.stats.quests_succeeded),
        (3, 2)
    );
}
