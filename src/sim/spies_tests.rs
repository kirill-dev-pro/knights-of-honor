//! Тесты Q13: миссии шпионов. Числа — `spies.json` (формулы `spies.ini`), замеры Q23e
//! (`docs/calibration/exe-notes.md` §16): пытка 10/101 и 30/101, 10-я пытка смертельна, выкуп 3400 при
//! доходе 60, повторная засылка — арест 74 %.

use std::sync::OnceLock;

use super::court::{RoyalRole, Task};
use super::family::{ESPIONAGE_PCT_PER_STAR, Talent};
use super::knights::{KnightSources, KnightTables};
use super::knights_spies::SpyRole;
use super::knights_world::DeathCause;
use super::spies::{
    MissionId, MissionInputs, Outcome, SPY_READY_MS, caught_pct, map_range, pkey, ransom_grade,
    skey, success_pct,
};
use super::spies_world::SpyEvent;
use super::tables::{Faith, Profession, SimTables};
use super::tests::{high, kingdom, read, t, wd};
use super::world::{ActionError, SimEvent, SimWorld};

fn kt() -> &'static KnightTables {
    static K: OnceLock<KnightTables> = OnceLock::new();
    K.get_or_init(|| {
        let b: Vec<Vec<u8>> = KnightSources::FILES
            .iter()
            .map(|f| read(&format!("web/assets/data/{f}")))
            .collect();
        let mut k = KnightTables::from_sources(&KnightSources {
            skills: &b[0],
            constants: &b[1],
            spies: &b[2],
            court: &b[3],
        })
        .expect("KnightTables");
        // внедрение — механика Q9; здесь нужен гарантированно внедрённый шпион
        k.rules.infiltrate_base_pct = 100;
        k.rules.infiltrate_min_wait_ms = 0;
        k
    })
}

fn world() -> SimWorld {
    let mut w = high();
    w.init_families(t(), kt(), wd());
    w.diplomacy.ai_paused = true;
    w.take_events();
    w
}

fn rich(w: &mut SimWorld, k: usize) {
    w.kingdoms[k].treasury.gold = 100_000;
    w.kingdoms[k].treasury.books = 100_000;
}

/// Шпионаж короля — прибавка 5 × талант: при 20 шанс почти любой миссии упирается в 100 %.
fn set_espionage(w: &mut SimWorld, k: usize, v: u8) {
    w.kingdoms[k]
        .court
        .family
        .king
        .as_mut()
        .expect("король")
        .talents[Talent::Espionage.index()] = v;
}

fn mission(id: MissionId) -> &'static super::knights_spies::SpyMission {
    kt().missions.iter().find(|m| m.id == id.key()).unwrap()
}

/// Англия (`e`) и Франция (`f`); шпион Франции внедрён к английскому двору под личиной профессии `prof`.
fn placed(prof: Profession) -> (SimWorld, usize, usize, u32, u32) {
    let t = t();
    let k = kt();
    let mut w = world();
    let e = kingdom(&w, "England");
    let f = kingdom(&w, "France");
    rich(&mut w, e);
    rich(&mut w, f);
    let spy = w.hire_knight(t, k, f, Profession::Spy, 0, None).unwrap();
    // первый маршал кампании всегда чист — нанимаем его до засылки
    if prof == Profession::Marshal {
        w.hire_knight(t, k, e, Profession::Marshal, 0, None)
            .unwrap();
    }
    w.infiltrate(f, spy, e).unwrap();
    let puppet = w.hire_knight(t, k, e, prof, 0, None).unwrap();
    assert_eq!(
        w.kingdoms[e].court.get(puppet).unwrap().spy_of,
        Some((f, spy))
    );
    assert_eq!(w.spy_cover(f, spy), Some((e, puppet)));
    w.take_events();
    (w, e, f, spy, puppet)
}

fn spy_events(w: &mut SimWorld) -> Vec<SpyEvent> {
    w.take_events()
        .into_iter()
        .filter_map(|e| match e {
            SimEvent::Spy(s) => Some(s),
            _ => None,
        })
        .collect()
}

/// Повторять попытку (раз в минуту игры), пока не выпадет нужный исход.
fn try_until(
    w: &mut SimWorld,
    f: usize,
    spy: u32,
    m: MissionId,
    third: Option<usize>,
    want: Outcome,
) -> usize {
    for i in 0..200 {
        w.clock.game_ms += SPY_READY_MS;
        if w.spy_mission(t(), kt(), f, spy, m, third).unwrap() == want {
            return i;
        }
    }
    panic!("{m:?}: исход {want:?} не выпал за 200 попыток");
}

// ---------------------------------------------------------------------------------------------
// данные и формулы
// ---------------------------------------------------------------------------------------------

#[test]
fn twenty_missions_match_spies_json_and_menus() {
    let k = kt();
    assert_eq!(k.missions.len(), 20);
    for id in MissionId::ALL {
        assert!(
            k.missions.iter().any(|m| m.id == id.key()),
            "{id:?} нет в spies.json"
        );
    }
    // каждый приказ разделов spy_<роль>, кроме «Идти» (Q14), — миссия
    for (key, orders) in &k.menus {
        if !key.starts_with("spy_") {
            continue;
        }
        for o in orders {
            assert!(o == "goto" || MissionId::parse(o).is_some(), "{key}: {o}");
        }
    }
    // поимка: 30 − 5★, аннексия и убийство члена семьи 40 − 5★, убийство короля 50 − 5★, у марионетки — 0
    assert_eq!(caught_pct(mission(MissionId::StealTreasury), 2), 20);
    assert_eq!(caught_pct(mission(MissionId::ArrangeAnexion), 1), 35);
    assert_eq!(caught_pct(mission(MissionId::KillPrince), 0), 40);
    assert_eq!(caught_pct(mission(MissionId::KillKing), 2), 40);
    assert_eq!(caught_pct(mission(MissionId::KillKing), 5), 25);
    assert_eq!(caught_pct(mission(MissionId::DeclareWar), 0), 0);
    assert_eq!(caught_pct(mission(MissionId::Defect), 6), 0);
}

#[test]
fn success_formulas_follow_spies_ini() {
    use MissionId as M;
    let base = MissionInputs {
        stars: 2,
        all_stars: 3,
        num_spies: 2,
        num_marshals: 1,
        king_skill: 2,
        ..Default::default()
    };
    // 20 × маршалов + 5 × все звёзды + 5 × талант
    assert_eq!(
        success_pct(M::SignPeace, mission(M::SignPeace), &base),
        20 + 15 + 10
    );
    assert_eq!(
        success_pct(M::ArmyRevolt, mission(M::ArmyRevolt), &base),
        45
    );
    // 10 × шпионов + … (кража), 20 × шпионов + … (сплетня), 30 × шпионов + … (папа)
    assert_eq!(
        success_pct(M::StealTreasury, mission(M::StealTreasury), &base),
        20 + 25
    );
    assert_eq!(
        success_pct(M::NastyGossips, mission(M::NastyGossips), &base),
        40 + 25
    );
    assert_eq!(
        success_pct(M::Excomunicate, mission(M::Excomunicate), &base),
        60 + 25
    );
    // крестоносец: 20 + …
    assert_eq!(
        success_pct(M::DivertCrusade, mission(M::DivertCrusade), &base),
        20 + 25
    );
    // убийство короля: − 5 × талант жертвы
    let kk = MissionInputs {
        victim_king_skill: 3,
        ..base
    };
    assert_eq!(
        success_pct(M::KillKing, mission(M::KillKing), &kk),
        20 + 25 - 15
    );
    // аннексия: + MAP(отношение, −1000…1000 → 0…40)
    let an = MissionInputs {
        relation: 0,
        ..base
    };
    assert_eq!(
        success_pct(M::ArrangeAnexion, mission(M::ArrangeAnexion), &an),
        40 + 25 + 20
    );
    assert_eq!(map_range(1000, -1000, 1000, 0, 40), 40);
    assert_eq!(map_range(-5000, -1000, 1000, 0, 40), 0);
    // сдать город: 10 + … +10 несчастье < 0, +5 мир, +10 ностальгия, −10 отношения < 500, −10 иная вера
    let town = MissionInputs {
        happiness: -1,
        in_peace: true,
        nostalgia: true,
        relation: 400,
        different_religion: true,
        ..base
    };
    assert_eq!(
        success_pct(M::HandTownKeys, mission(M::HandTownKeys), &town),
        10 + 25 + 10 + 5 + 10 - 10 - 10
    );
    let happy = MissionInputs {
        happiness: 0,
        relation: 600,
        ..base
    };
    assert_eq!(
        success_pct(M::HandTownKeys, mission(M::HandTownKeys), &happy),
        35
    );
    // отложиться: +20 при несчастье < −5, + 5 × (4 − уровень замка)
    let ind = MissionInputs {
        happiness: -6,
        castle_level: 1,
        ..base
    };
    assert_eq!(
        success_pct(M::RaiseIndependance, mission(M::RaiseIndependance), &ind),
        10 + 25 + 20 + 15
    );
    // король-марионетка: 5 / 3 × (звёзды шпиона − звёзды личины), без поимки
    let king = MissionInputs {
        stars: 4,
        king_stars: 1,
        ..base
    };
    assert_eq!(
        success_pct(M::DeclareWar, mission(M::DeclareWar), &king),
        15
    );
    assert_eq!(success_pct(M::HandCrown, mission(M::HandCrown), &king), 9);
    let weak = MissionInputs {
        stars: 0,
        king_stars: 3,
        ..base
    };
    assert_eq!(success_pct(M::HandCrown, mission(M::HandCrown), &weak), 0);
    // Тайный орден и прочие прибавки; потолок 100
    let order = MissionInputs {
        bonus_pct: 10,
        ..base
    };
    assert_eq!(success_pct(M::SignPeace, mission(M::SignPeace), &order), 55);
    let max = MissionInputs {
        king_skill: 50,
        ..base
    };
    assert_eq!(success_pct(M::SignPeace, mission(M::SignPeace), &max), 100);
}

#[test]
fn ransom_grade_and_price_match_q23e() {
    assert_eq!(ransom_grade(true, false, 0, 0), 3);
    assert_eq!(ransom_grade(false, true, 4, 0), 1);
    assert_eq!(ransom_grade(false, true, 5, 0), 2);
    assert_eq!(ransom_grade(false, true, 13, 0), 3);
    assert_eq!(ransom_grade(false, false, 0, 1), 1);
    assert_eq!(ransom_grade(false, false, 0, 3), 2);
    assert_eq!(ransom_grade(false, false, 0, 4), 3);
    // кадр `126`: маркиз Паскаль, маршал ур. ≤ 4 Наварры, доход Наварры 60 → 3400
    let t = t();
    let (mut w, e, f, spy, _) = placed(Profession::Marshal);
    w.kingdoms[f].balance.income = 60;
    w.spy_caught(t, f, spy);
    let p = w.kingdoms[e].court.prisoners[0].clone();
    assert_eq!(w.prisoner_grade(kt(), &p), 1);
    assert_eq!(w.spy_ransom_price(t, kt(), &p), 3400);
}

// ---------------------------------------------------------------------------------------------
// роли, готовность, условия
// ---------------------------------------------------------------------------------------------

#[test]
fn role_menus_and_readiness() {
    let t = t();
    let (mut w, e, f, spy, _) = placed(Profession::Marshal);
    assert_eq!(w.spy_role(f, spy), Some(SpyRole::Marshal));
    assert_eq!(
        w.spy_missions(kt(), f, spy),
        [
            MissionId::SignPeace,
            MissionId::ArmyRevolt,
            MissionId::Defect
        ]
    );
    // готовность: 60 с после внедрения
    w.spies_update(t, kt());
    assert_eq!(w.spy_ready_in_ms(f, spy), SPY_READY_MS);
    assert!(matches!(
        w.spy_mission(t, kt(), f, spy, MissionId::ArmyRevolt, None),
        Err(ActionError::Cooldown { .. })
    ));
    w.clock.game_ms += SPY_READY_MS;
    // мир — только на войне
    assert_eq!(
        w.spy_mission(t, kt(), f, spy, MissionId::SignPeace, None),
        Err(ActionError::NothingToDo)
    );
    // чужая миссия роли
    assert_eq!(
        w.spy_mission(t, kt(), f, spy, MissionId::StealTreasury, None),
        Err(ActionError::WrongProfession)
    );
    // после попытки — снова 60 с
    w.spy_mission(t, kt(), f, spy, MissionId::ArmyRevolt, None)
        .unwrap();
    if w.spy_cover(f, spy).is_some() {
        assert_eq!(w.spy_ready_in_ms(f, spy), SPY_READY_MS);
    }
    let _ = e;
}

#[test]
fn odds_count_all_spies_and_king_espionage() {
    let t = t();
    let (mut w, e, f, spy, _) = placed(Profession::Spy);
    w.kingdoms[f].court.get_mut(spy).unwrap().stars = 2;
    set_espionage(&mut w, f, 1);
    // второй наш шпион при том же дворе (под личиной зодчего)
    let spy2 = w.hire_knight(t, kt(), f, Profession::Spy, 0, None).unwrap();
    w.kingdoms[f].court.get_mut(spy2).unwrap().stars = 3;
    w.infiltrate(f, spy2, e).unwrap();
    w.hire_knight(t, kt(), e, Profession::Builder, 0, None)
        .unwrap();
    assert!(w.spy_cover(f, spy2).is_some());
    let (s, c) = w
        .mission_odds(t, kt(), f, spy, MissionId::NastyGossips, None)
        .unwrap();
    // 20 × 2 шпиона + 5 × (2 + 3) звёзд + 5 × 1 Шпионаж
    assert_eq!(s, 40 + 25 + ESPIONAGE_PCT_PER_STAR);
    assert_eq!(c, 30 - 5 * 2);
}

// ---------------------------------------------------------------------------------------------
// последствия миссий
// ---------------------------------------------------------------------------------------------

#[test]
fn sign_peace_and_army_revolt_then_invade() {
    let t = t();
    let (mut w, e, f, spy, _) = placed(Profession::Marshal);
    set_espionage(&mut w, f, 20);
    w.declare_war(t, e, f);
    assert_eq!(
        w.spy_mission(t, kt(), f, spy, MissionId::SignPeace, None),
        Ok(Outcome::Success)
    );
    assert!(!w.at_war(e, f));
    w.clock.game_ms += SPY_READY_MS;
    assert_eq!(
        w.spy_mission(t, kt(), f, spy, MissionId::ArmyRevolt, None),
        Ok(Outcome::Success)
    );
    assert!(spy_events(&mut w).contains(&SpyEvent::ArmiesRevolt { kingdom: e, by: f }));
    assert_eq!(w.take_army_revolts(), [(e, f)]);
    // личина — маршал мятежной армии: доступно вторжение
    assert_eq!(w.spy_role(f, spy), Some(SpyRole::Rebel));
    assert!(w.spy_missions(kt(), f, spy).contains(&MissionId::Invade));
    w.clock.game_ms += SPY_READY_MS;
    let scot = kingdom(&w, "Scotland");
    assert_eq!(
        w.spy_mission(t, kt(), f, spy, MissionId::Invade, Some(scot)),
        Ok(Outcome::Success)
    );
    assert_eq!(w.take_invasions(), [(f, e, scot)]);
}

#[test]
fn gossip_breaks_treaties_and_costs_500() {
    let t = t();
    let (mut w, e, f, spy, _) = placed(Profession::Spy);
    set_espionage(&mut w, f, 20);
    w.sign_trade_agreement(t, e, f).unwrap();
    w.diplomacy.relations.set(e, f, 800);
    assert_eq!(
        w.spy_mission(t, kt(), f, spy, MissionId::NastyGossips, None),
        Ok(Outcome::Success)
    );
    assert!(!w.has_trade(e, f));
    // 800 − 500 = 300, затем «разорвать отношения» — не выше `RelBreakRelationsCap` (0)
    assert!(w.relation(e, f) <= 0);
}

#[test]
fn steal_gold_moves_five_to_ten_percent() {
    let t = t();
    let (mut w, e, f, spy, _) = placed(Profession::Merchant);
    assert_eq!(w.spy_role(f, spy), Some(SpyRole::Trader));
    set_espionage(&mut w, f, 20);
    w.kingdoms[e].treasury.gold = 10_000;
    let before = w.kingdoms[f].treasury.gold;
    assert_eq!(
        w.spy_mission(t, kt(), f, spy, MissionId::StealTreasury, None),
        Ok(Outcome::Success)
    );
    // 0★: 50 ‰
    assert_eq!(w.kingdoms[e].treasury.gold, 9_500);
    assert_eq!(w.kingdoms[f].treasury.gold, before + 500);
}

#[test]
fn hand_over_town_and_spy_comes_home() {
    let t = t();
    let (mut w, e, f, spy, puppet) = placed(Profession::Merchant);
    set_espionage(&mut w, f, 20);
    // без наместничества сдавать нечего
    assert_eq!(
        w.spy_mission(t, kt(), f, spy, MissionId::HandTownKeys, None),
        Err(ActionError::NothingToDo)
    );
    let pid = *w.kingdoms[e]
        .provinces
        .iter()
        .find(|&&p| Some(p) != w.kingdoms[e].capital)
        .unwrap();
    w.appoint_governor(t, pid, Some(puppet)).unwrap();
    let occ = w.kingdoms[e].court.occupied();
    assert_eq!(
        w.spy_mission(t, kt(), f, spy, MissionId::HandTownKeys, None),
        Ok(Outcome::Success)
    );
    assert_eq!(w.province(pid).unwrap().owner, Some(f));
    assert!(w.kingdoms[f].court.get(spy).unwrap().at_court());
    assert_eq!(w.kingdoms[e].court.occupied(), occ - 1);
    assert!(spy_events(&mut w).contains(&SpyEvent::TownHanded {
        province: pid,
        from: e,
        to: f
    }));
}

#[test]
fn independence_makes_puppet_king_who_hands_over_crown() {
    let t = t();
    let (mut w, e, f, spy, puppet) = placed(Profession::Builder);
    set_espionage(&mut w, f, 20);
    let pid = *w.kingdoms[e]
        .provinces
        .iter()
        .find(|&&p| Some(p) != w.kingdoms[e].capital)
        .unwrap();
    w.appoint_governor(t, pid, Some(puppet)).unwrap();
    assert_eq!(
        w.spy_mission(t, kt(), f, spy, MissionId::RaiseIndependance, None),
        Ok(Outcome::Success)
    );
    let n = w.province(pid).unwrap().owner.unwrap();
    assert!(n != e && n != f);
    assert_eq!(w.kingdoms[n].capital, Some(pid));
    let (host, face) = w.spy_cover(f, spy).unwrap();
    assert_eq!(host, n);
    assert_eq!(
        w.kingdoms[n].court.get(face).unwrap().royal_role,
        Some(RoyalRole::King)
    );
    assert_eq!(w.spy_role(f, spy), Some(SpyRole::King));
    assert!(spy_events(&mut w).contains(&SpyEvent::PuppetKing {
        kingdom: n,
        owner: f
    }));
    // корона: (звёзды шпиона − звёзды личины) × 3 — нужны звёзды
    w.kingdoms[f].court.get_mut(spy).unwrap().stars = 5;
    w.clock.game_ms += SPY_READY_MS;
    let (s, c) = w
        .mission_odds(t, kt(), f, spy, MissionId::HandCrown, None)
        .unwrap();
    assert_eq!((s, c), (15, 0), "Шпионаж короля в формулу короны не входит");
    w.clock.game_ms -= SPY_READY_MS;
    try_until(&mut w, f, spy, MissionId::HandCrown, None, Outcome::Success);
    assert_eq!(w.province(pid).unwrap().owner, Some(f));
    assert!(!w.alive(n));
    assert!(w.kingdoms[f].court.get(spy).unwrap().at_court());
}

#[test]
fn kill_king_queues_assassination_for_family() {
    let t = t();
    let (mut w, e, f, spy, _) = placed(Profession::Spy);
    set_espionage(&mut w, f, 30);
    let king = w.kingdoms[e].court.family.king.as_ref().unwrap().id;
    assert_eq!(
        w.spy_mission(t, kt(), f, spy, MissionId::KillKing, None),
        Ok(Outcome::Success)
    );
    assert!(
        w.kingdoms[e]
            .court
            .family
            .deaths
            .contains(&(king, DeathCause::Assassinated))
    );
}

#[test]
fn heresy_religion_and_culture() {
    let t = t();
    let (mut w, e, f, spy, _) = placed(Profession::Cleric);
    assert_eq!(w.spy_role(f, spy), Some(SpyRole::Cleric));
    set_espionage(&mut w, f, 20);
    let cap = w.kingdoms[e].capital.unwrap();
    assert_eq!(
        w.spy_mission(t, kt(), f, spy, MissionId::SpreadHeresy, None),
        Ok(Outcome::Success)
    );
    assert_eq!(w.province(cap).unwrap().faith, Faith::Pagan);
    w.clock.game_ms += SPY_READY_MS;
    assert_eq!(
        w.spy_mission(t, kt(), f, spy, MissionId::SpreadReligion, None),
        Ok(Outcome::Success)
    );
    assert_eq!(
        w.province(cap).unwrap().faith,
        w.kingdoms[f].religion.faith()
    );
    w.clock.game_ms += SPY_READY_MS;
    let n = w.kingdoms[e].provinces.len() as i64;
    w.kingdoms[e].treasury.books = 100 * n + 7;
    assert_eq!(
        w.spy_mission(t, kt(), f, spy, MissionId::PropagadeCulture, None),
        Ok(Outcome::Success)
    );
    assert_eq!(w.kingdoms[e].treasury.books, 7);
    assert_eq!(w.province(cap).unwrap().mood.nostalgia.value, -5);
}

#[test]
fn failed_mission_can_get_spy_caught_and_burned() {
    let t = t();
    let (mut w, e, f, spy, puppet) = placed(Profession::Spy);
    // жертва-король с Шпионажем 30: успех 0, поимка 50 %
    set_espionage(&mut w, e, 30);
    let (s, c) = w
        .mission_odds(t, kt(), f, spy, MissionId::KillKing, None)
        .unwrap();
    assert_eq!((s, c), (0, 50));
    try_until(&mut w, f, spy, MissionId::KillKing, None, Outcome::Caught);
    assert_eq!(
        w.kingdoms[f].court.get(spy).unwrap().task,
        Task::Imprisoned { by: e }
    );
    assert!(w.kingdoms[f].court.get(spy).unwrap().burned.contains(&e));
    assert!(w.kingdoms[e].court.get(puppet).is_none());
    let p = &w.kingdoms[e].court.prisoners[0];
    assert_eq!(p.origin, Some((f, spy)));
    assert!(w.prisoner_is_disguise(p));
    assert!(w.spies.log.iter().any(|l| matches!(
        l.kind,
        super::spies::LogKind::Mission {
            outcome: Outcome::Caught,
            ..
        }
    )));
}

#[test]
fn defect_brings_spy_home() {
    let t = t();
    let (mut w, e, f, spy, puppet) = placed(Profession::Builder);
    w.kingdoms[f].court.get_mut(spy).unwrap().stars = 5;
    assert_eq!(
        w.mission_odds(t, kt(), f, spy, MissionId::Defect, None),
        Ok((100, 5))
    );
    try_until(&mut w, f, spy, MissionId::Defect, None, Outcome::Success);
    assert!(w.kingdoms[f].court.get(spy).unwrap().at_court());
    assert!(w.kingdoms[e].court.get(puppet).is_none());
}

#[test]
fn annexation_of_smaller_kingdom_and_host_gone() {
    let t = t();
    let (mut w, e, f, spy, _) = placed(Profession::Merchant);
    set_espionage(&mut w, f, 20);
    // Англия меньше Франции?
    while w.kingdoms[e].provinces.len() >= w.kingdoms[f].provinces.len() {
        let pid = w.kingdoms[e].provinces[0];
        w.conquer(t, pid, f).unwrap();
    }
    assert_eq!(
        w.spy_mission(t, kt(), f, spy, MissionId::ArrangeAnexion, None),
        Ok(Outcome::Success)
    );
    assert!(!w.alive(e));
    // двор цели погиб — шпион возвращается
    w.spies_update(t, kt());
    assert!(w.kingdoms[f].court.get(spy).unwrap().at_court());
}

// ---------------------------------------------------------------------------------------------
// пленники: пытка, признание, выкуп
// ---------------------------------------------------------------------------------------------

#[test]
fn torture_measured_numbers() {
    let t = t();
    let (mut w, e, f, spy, _) = placed(Profession::Marshal);
    w.spy_caught(t, f, spy);
    let kp = w.kingdoms[e].power;
    let rel = w.relation(f, e);
    // 9 пыток уже было — 10-я смертельна
    w.spies.tortures.insert(pkey(e, f, spy), 9);
    assert_eq!(w.spy_torture(t, e, 0), Ok((true, false)));
    assert!(w.kingdoms[f].court.get(spy).is_none());
    assert!(w.kingdoms[e].court.prisoners.is_empty());
    assert_eq!(w.kingdoms[e].power, (kp - 1).max(super::power::KP_MIN));
    assert_eq!(w.relation(f, e) as i64, (rel as i64 - 300).max(-1000));
}

#[test]
fn torture_death_and_confession_rates() {
    // 2000 пыток первой ступени: смерть ≈ 9,9 %, признание личины ≈ 29,7 % от выживших
    let t = t();
    let (w0, e, f, spy, _) = placed(Profession::Marshal);
    let mut w0 = w0;
    w0.spy_caught(t, f, spy);
    let (mut died, mut confessed) = (0, 0);
    for i in 0..2000u64 {
        let mut w = w0.clone();
        w.clock.game_ms += i * 1000;
        let (d, c) = w.spy_torture(t, e, 0).unwrap();
        died += d as u32;
        confessed += c as u32;
    }
    assert!((140..260).contains(&died), "смертей {died} из 2000");
    assert!(
        (470..720).contains(&confessed),
        "признаний {confessed} из 2000"
    );
    // шпион из очереди (не личина) не признаётся никогда
    let (mut w, e, f, _, _) = placed(Profession::Marshal);
    let s2 = w.hire_knight(t, kt(), f, Profession::Spy, 0, None).unwrap();
    w.infiltrate(f, s2, e).unwrap();
    let face = w.kingdoms[f].court.get(s2).cloned().unwrap();
    w.kingdoms[e].court.infiltrators.clear();
    w.jail_spy(t, e, f, s2, face, 0);
    let pi = w.kingdoms[e].court.prisoners.len() - 1;
    assert!(!w.prisoner_is_disguise(&w.kingdoms[e].court.prisoners[pi]));
    for i in 0..30u64 {
        w.clock.game_ms += 1000 + i;
        w.spies.tortures.clear();
        match w.spy_torture(t, e, pi) {
            Ok((true, _)) | Err(_) => break,
            Ok((false, c)) => assert!(!c),
        }
    }
}

#[test]
fn ransom_by_q23e_price() {
    let t = t();
    let (mut w, e, f, spy, _) = placed(Profession::Marshal);
    w.kingdoms[f].balance.income = 60;
    w.spy_caught(t, f, spy);
    // нераскрытому хозяину выкуп не предложить
    assert_eq!(
        w.spy_ask_ransom(t, kt(), e, 0),
        Err(ActionError::NothingToDo)
    );
    w.kingdoms[e].court.prisoners[0].revealed = true;
    let (ge, gf) = (w.kingdoms[e].treasury.gold, w.kingdoms[f].treasury.gold);
    assert_eq!(w.spy_ask_ransom(t, kt(), e, 0), Ok(3400));
    assert_eq!(w.kingdoms[e].treasury.gold, ge + 3400);
    assert_eq!(w.kingdoms[f].treasury.gold, gf - 3400);
    assert!(w.kingdoms[f].court.get(spy).unwrap().at_court());
}

#[test]
fn reinfiltration_arrested_74_percent_with_player() {
    let t = t();
    let (mut w0, e, f, spy, _) = placed(Profession::Marshal);
    w0.player = Some(f);
    w0.spy_caught(t, f, spy);
    w0.free_prisoner(t, e, 0).unwrap();
    assert!(w0.kingdoms[f].court.get(spy).unwrap().burned.contains(&e));
    let mut arrested = 0;
    for i in 0..400u64 {
        let mut w = w0.clone();
        w.clock.game_ms += i * 1000;
        if !w.send_spy(t, f, spy, e).unwrap() {
            arrested += 1;
            assert_eq!(
                w.kingdoms[f].court.get(spy).unwrap().task,
                Task::Imprisoned { by: e }
            );
        }
    }
    assert!((260..330).contains(&arrested), "арестов {arrested} из 400");
    // без игрока — проверки нет
    let mut w = w0.clone();
    w.player = None;
    assert_eq!(w.send_spy(t, f, spy, e), Ok(true));
}

// ---------------------------------------------------------------------------------------------
// ИИ
// ---------------------------------------------------------------------------------------------

#[test]
fn ai_mission_chances() {
    let t = t();
    let (mut w, e, f, _, _) = placed(Profession::Marshal);
    w.diplomacy.relations.set(f, e, 0);
    let rev = mission(MissionId::ArmyRevolt);
    // 5 % = 50 ‰; на войне +50 % → 75 ‰ (отношение 0 — без поправки)
    assert_eq!(w.ai_mission_chance(t, rev, MissionId::ArmyRevolt, f, e), 50);
    w.declare_war(t, e, f);
    let rel = w.relation(f, e) as i64;
    let rel_mod = map_range(rel, -1000, 1000, 50, -50);
    assert_eq!(
        w.ai_mission_chance(t, rev, MissionId::ArmyRevolt, f, e),
        50 * (100 + 50 + rel_mod) / 100
    );
    // мир — только на войне; бегство ИИ не пробует; вторжение — всегда
    let peace = mission(MissionId::SignPeace);
    assert!(w.ai_mission_chance(t, peace, MissionId::SignPeace, f, e) >= 50);
    assert_eq!(
        w.ai_mission_chance(t, mission(MissionId::Defect), MissionId::Defect, f, e),
        0
    );
    assert_eq!(
        w.ai_mission_chance(t, mission(MissionId::Invade), MissionId::Invade, f, e),
        1000
    );
    // аннексия — только вассала
    let an = mission(MissionId::ArrangeAnexion);
    assert_eq!(
        w.ai_mission_chance(t, an, MissionId::ArrangeAnexion, f, e),
        0
    );
}

#[test]
fn ai_spy_tries_missions_once_a_minute() {
    let t = t();
    let (mut w, e, f, spy, _) = placed(Profession::Marshal);
    w.player = Some(e);
    w.declare_war(t, e, f);
    let mut tries = 0;
    for _ in 0..240 {
        w.clock.game_ms += 30_000;
        w.spies_update(t, kt());
        tries += spy_events(&mut w)
            .iter()
            .filter(|x| matches!(x, SpyEvent::Mission { kingdom, .. } if *kingdom == f))
            .count();
        if w.spy_cover(f, spy).is_none() {
            break;
        }
    }
    assert!(
        tries >= 1,
        "ИИ ни разу не попробовал миссию за 2 часа войны"
    );
    assert!(tries <= 120, "не чаще раза в минуту: {tries}");
}

#[test]
fn ai_spy_at_player_court_tries_once_after_4_to_7_minutes() {
    let t = t();
    let mut w = world();
    let e = kingdom(&w, "England");
    let f = kingdom(&w, "France");
    rich(&mut w, e);
    rich(&mut w, f);
    w.player = Some(e);
    let mason = w
        .hire_knight(t, kt(), e, Profession::Builder, 0, None)
        .unwrap();
    let spy = w.hire_knight(t, kt(), f, Profession::Spy, 0, None).unwrap();
    // (★5 + Шпионаж 20) × 5 + 20 ≥ 100
    w.kingdoms[f].court.get_mut(spy).unwrap().stars = 5;
    set_espionage(&mut w, f, 20);
    w.infiltrate(f, spy, e).unwrap();
    w.clock.game_ms += 239_000;
    w.spies_update(t, kt());
    assert!(w.is_waiting_spy(f, spy), "раньше 4 минут — не пробует");
    w.clock.game_ms += 181_000;
    w.spies_update(t, kt());
    let (host, face) = w.spy_cover(f, spy).expect("подменил рыцаря игрока");
    assert_eq!(host, e);
    assert_eq!(face, mason);
    assert_eq!(
        w.kingdoms[e].court.get(mason).unwrap().spy_of,
        Some((f, spy))
    );
}

#[test]
fn ai_owner_abandons_or_buys_back_prisoner() {
    let t = t();
    let (mut w, e, f, spy, _) = placed(Profession::Marshal);
    // оба ИИ: за пару часов пленник так или иначе уходит из тюрьмы
    w.player = None;
    w.spy_caught(t, f, spy);
    for _ in 0..240 {
        w.clock.game_ms += 30_000;
        w.spies_update(t, kt());
        if w.kingdoms[e].court.prisoners.is_empty() {
            break;
        }
    }
    assert!(w.kingdoms[e].court.prisoners.is_empty());
    assert!(w.spies.prisoner_ai.is_empty());
}

// ---------------------------------------------------------------------------------------------
// сохранение и детерминизм
// ---------------------------------------------------------------------------------------------

#[test]
fn spy_book_survives_save_and_is_deterministic() {
    let t = t();
    let (mut w, e, f, spy, _) = placed(Profession::Marshal);
    w.spies_update(t, kt());
    w.spy_caught(t, f, spy);
    w.spies.tortures.insert(pkey(e, f, spy), 3);
    let json = serde_json::to_string(&w).unwrap();
    let back: SimWorld = serde_json::from_str(&json).unwrap();
    assert_eq!(back.spies, w.spies);
    // старое сохранение без поля `spies`
    let mut v: serde_json::Value = serde_json::from_str(&json).unwrap();
    v.as_object_mut().unwrap().remove("spies");
    let old: SimWorld = serde_json::from_value(v).unwrap();
    assert_eq!(old.spies, Default::default());
    // одно зерно — один исход
    let (mut a, _, fa, sa, _) = placed(Profession::Spy);
    let mut b = a.clone();
    let ra = a.spy_mission(t, kt(), fa, sa, MissionId::KillKing, None);
    let rb = b.spy_mission(t, kt(), fa, sa, MissionId::KillKing, None);
    assert_eq!(ra, rb);
    let _ = skey(0, 0);
    let _: &SimTables = t;
}
