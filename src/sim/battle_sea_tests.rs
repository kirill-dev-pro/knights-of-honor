//! Тесты морского боя (Q30): формула `SHIP`, фаза без потерь, такт 500 мс, Адмирал, равенство родов войск,
//! исход, отступление, детерминизм и сохранение. Числа — `docs/BATTLE-SEA-SPEC.md` §3.

use super::army::{ArmyId, ArmyState, BattleId, BattleKind, Side};
use super::army_tests::{add_squads, war_line};
use super::battle::{Edge, FState, LeadChoice, MoraleKind, TimedMod, side_index};
use super::battle_sea::{Hull, SEA_GRACE_MS, SEA_UNITS, ship_eff, spread, squad_damage};
use super::rng::{SimRng, Stream};
use super::save::SaveGame;
use super::tests::t;
use super::world::SimWorld;

/// Английский и французский корабли сошлись: отряды сторон и бой.
fn sea_battle(att: &[&str], def: &[&str]) -> (SimWorld, ArmyId, ArmyId, BattleId) {
    let (mut w, _, _, _, paris, a, b) = war_line();
    w.combat.rules.live = true;
    add_squads(&mut w, a, att);
    add_squads(&mut w, b, def);
    for x in [a, b] {
        w.armies.armies.get_mut(&x).unwrap().at_sea = true;
    }
    let id = w
        .request_battle(t(), BattleKind::Sea, paris, vec![a], vec![b])
        .unwrap();
    // день: Ночной охотник маршалов множитель не трогает
    w.armies.battles.get_mut(&id).unwrap().night = false;
    (w, a, b, id)
}

fn men(w: &SimWorld) -> u32 {
    w.armies.armies.values().map(|a| a.men()).sum()
}

fn run_ms(w: &mut SimWorld, ms: u64) {
    for _ in 0..ms / 100 {
        w.advance(t(), 100);
    }
}

/// До конца боя; сколько он шёл, игровые мс.
fn run_out(w: &mut SimWorld, id: BattleId) -> u64 {
    for i in 0..6000 {
        if !w.armies.battles.contains_key(&id) {
            return i * 100;
        }
        w.advance(t(), 100);
    }
    panic!("морской бой не кончился за 10 минут");
}

#[test]
fn ship_formula_matches_exe() {
    assert_eq!([0, 1, 2, 3].map(ship_eff), [10, 12, 14, 16]);
    // 300 человек без опыта — 3000 единиц, трое убитых за такт
    assert_eq!(squad_damage(300, 0, 100), 3 * SEA_UNITS);
    // Адмирал 5★ — вдвое
    assert_eq!(squad_damage(300, 0, 200), 6 * SEA_UNITS);
    assert_eq!(squad_damage(30, 3, 125), 600);
}

#[test]
fn spread_keeps_damage_and_half_cap() {
    for seed in 0..200 {
        let mut rng = SimRng::stream(seed, Stream::Battle, 1);
        let mut hulls: Vec<Hull> = [10, 30, 40, 20].map(|men| Hull { men, taken: 0 }).to_vec();
        let dealt = spread(9_000, &mut hulls, &mut rng);
        assert_eq!(dealt.iter().sum::<u64>(), 9_000, "урон не теряется");
        assert_eq!(
            dealt[0], 0,
            "гвардия — первая в списке, под удар идёт последней"
        );
        assert!(hulls.iter().zip(&dealt).all(|(h, d)| h.taken == *d));
        // больше, чем людей, не убить
        let dealt = spread(1_000_000, &mut hulls, &mut rng);
        assert_eq!(dealt.iter().sum::<u64>(), 91_000);
    }
}

#[test]
fn no_losses_for_ten_seconds_then_every_half_second() {
    let (mut w, _, _, id) = sea_battle(&["swordsman"; 6], &["swordsman"; 6]);
    let start = men(&w);
    run_ms(&mut w, SEA_GRACE_MS - 100);
    assert_eq!(men(&w), start, "первые 10 с потерь нет");
    let round = w.combat.fights[&id].round;
    run_ms(&mut w, 1_000);
    assert_eq!(w.combat.fights[&id].round, round + 2, "такт — 500 мс");
    run_ms(&mut w, 4_000);
    // 190 человек стороны (гвардия 10 + 6 × 30) → 1,9 за такт; за 9–10 тактов обе теряют 30…40
    let lost = start - men(&w);
    assert!((25..=45).contains(&lost), "потери за 5 с: {lost}");
}

#[test]
fn unit_kind_does_not_matter_at_sea() {
    // на суше рыцари рубят ополчение десятками, на море решает число людей
    let (mut w, _, _, id) = sea_battle(&["cavalry"; 4], &["spearman"; 4]);
    run_ms(&mut w, SEA_GRACE_MS + 5_000);
    let f = &w.combat.fights[&id];
    let (a, d) = (f.side_start(Side::Attacker), f.side_start(Side::Defender));
    // убито стороной на тысячу своих людей — у обеих сторон почти поровну
    let rate = |s: Side, men: u32| f.kills[side_index(s)] as i64 * 1000 / men as i64;
    let (ra, rd) = (rate(Side::Attacker, a), rate(Side::Defender, d));
    assert!((ra - rd).abs() <= 45, "{ra} против {rd}");
}

/// Адмирал нападающего усиливает его удары, Адмирал защитника — делит на себя удары врага (`x:574030`).
#[test]
fn admiral_strikes_for_attacker_and_shields_defender() {
    let (mut w, a, d, id) = sea_battle(&["swordsman"; 4], &["swordsman"; 4]);
    set_power(&mut w, id, 0);
    w.advance(t(), 100);
    let pct = |w: &SimWorld, s| w.side_mults(t(), &w.armies.battles[&id]).pct(s);
    let base = Edge::default();
    for (skill, hit, shield) in [(0, 100, 100), (25, 125, 80), (50, 150, 66), (100, 200, 50)] {
        let e = Edge {
            sea_battle_pct: skill,
            night_attack_pct: 50,
            tactics_pct: 40,
            ..base
        };
        // ночи нет, Тактика в море не считается
        w.combat.edges = [(a, e)].into();
        assert_eq!(pct(&w, Side::Attacker), hit);
        assert_eq!(pct(&w, Side::Defender), 100);
        w.combat.edges = [(d, e)].into();
        assert_eq!(pct(&w, Side::Attacker), shield);
        assert_eq!(pct(&w, Side::Defender), 100);
    }
    // ночью поправки перемножаются
    let e = w.combat.edges[&d];
    w.combat.edges = [(a, e)].into();
    w.armies.battles.get_mut(&id).unwrap().night = true;
    assert_eq!(pct(&w, Side::Attacker), 300);
    // маршал пал — его навыков нет
    w.combat.fights.get_mut(&id).unwrap().armies[0].fallen = true;
    assert_eq!(pct(&w, Side::Attacker), 100);
}

/// Сила держав: у сторон боя `own`, у прочих ИИ — 100 (стороны выше или ниже пятёрки великих).
fn set_power(w: &mut SimWorld, id: BattleId, own: i64) {
    let b = &w.armies.battles[&id];
    let sides = [b.attacker_kingdom, b.defender_kingdom];
    let n = w.kingdoms.len();
    w.diplomacy.power.ratings.resize(n, 0);
    for (k, r) in w.diplomacy.power.ratings.iter_mut().enumerate() {
        *r = if sides.contains(&Some(k)) { own } else { 100 };
    }
}

#[test]
fn great_nation_defends_at_sea() {
    let (mut w, _, _, id) = sea_battle(&["swordsman"; 4], &["swordsman"; 4]);
    let bonus = w.ai_difficulty(t()).great_nation_defence_bonus;
    let guard = |w: &SimWorld, s| {
        w.side_mults(t(), &w.armies.battles[&id]).guard[side_index(s)] - 100
    };
    set_power(&mut w, id, 1_000);
    // игрок (нападает) великим не считается, ИИ на первом месте — да
    assert_eq!(w.armies.battles[&id].attacker_kingdom, w.player);
    assert_eq!(guard(&w, Side::Attacker), 0);
    assert_eq!(guard(&w, Side::Defender), bonus);
    // надбавка складывается с Адмиралом защитника, а не перемножается (`x:5722f0`)
    let admiral = Edge {
        sea_battle_pct: 50,
        ..Default::default()
    };
    let d = w.armies.battles[&id].defenders[0];
    w.combat.edges = [(d, admiral)].into();
    assert_eq!(guard(&w, Side::Defender), 50 + bonus);
    w.combat.edges.clear();
    set_power(&mut w, id, 0);
    assert_eq!(guard(&w, Side::Defender), 0);
}

/// Бои из живой игры (`KoH.exe` 1.05.1532, `docs/calibration/q30/`): отряды сторон, кто победил, сколько людей у
/// него осталось, когда кончились потери. Поправок у сторон нет.
#[test]
fn recorded_battles_match() {
    type Rec = (&'static [u32], &'static [u32], Side, u32, u64);
    let recs: [Rec; 2] = [
        (
            &[18, 30, 30, 20, 20, 30, 30, 30, 30],
            &[40; 7],
            Side::Defender,
            151,
            78_000,
        ),
        (
            &[40; 5],
            &[29, 20, 30, 30, 30, 20, 20, 20, 40],
            Side::Defender,
            131,
            72_700,
        ),
    ];
    for (att, def, winner, left, end) in recs {
        let (mut men_sum, mut ms_sum) = (0, 0);
        const N: u64 = 12;
        for seed in 0..N {
            let (mut w, a, b, id) =
                sea_battle(&vec!["swordsman"; att.len()], &vec!["swordsman"; def.len()]);
            w.seed = 1_000 + seed;
            set_power(&mut w, id, 0);
            for (x, crews) in [(a, att), (b, def)] {
                let x = w.armies.armies.get_mut(&x).unwrap();
                assert_eq!(x.guard, 10);
                for (s, &m) in x.squads.iter_mut().zip(crews) {
                    s.men = m;
                }
            }
            ms_sum += run_out(&mut w, id);
            let r = w.combat.reports.last().unwrap();
            assert_eq!(r.winner, winner);
            men_sum += men(&w) as u64;
        }
        let (men, ms) = ((men_sum / N) as u32, ms_sum / N);
        println!("{men} за {ms} мс; в игре {left} за {end}");
        assert!(men.abs_diff(left) <= 20, "осталось {men}, в игре {left}");
        assert!(
            ms.abs_diff(end) <= 12_000,
            "кончился на {ms} мс, в игре {end}"
        );
    }
}

#[test]
fn stronger_fleet_wins_and_stays_at_sea() {
    let (mut w, a, _, id) = sea_battle(&["swordsman"; 8], &["swordsman"; 3]);
    let ms = run_out(&mut w, id);
    assert!(ms >= SEA_GRACE_MS, "{ms}");
    let r = w.combat.reports.last().unwrap();
    assert_eq!(
        (r.battle, r.kind, r.winner),
        (id, BattleKind::Sea, Side::Attacker)
    );
    let x = w.armies.get(a).unwrap();
    assert!(x.at_sea && x.in_battle().is_none());
    assert!(r.sides[0].xp > 0);
}

#[test]
fn long_sea_battle_has_no_timeout() {
    // наземный бой в `max_ms` закрывается победой защитника, морской идёт дальше
    let (mut w, _, _, id) = sea_battle(&["swordsman"; 2], &["swordsman"; 2]);
    w.combat.rules.max_ms = 5_000;
    run_ms(&mut w, 9_000);
    let f = &w.combat.fights[&id];
    assert!(f.fighters.iter().all(|x| x.state == FState::Fighting));
}

#[test]
fn crews_never_flee_or_surrender_at_sea() {
    let (mut w, a, b, id) = sea_battle(&["swordsman"; 4], &["swordsman"; 4]);
    // мораль ниже порога сдачи: на суше отряды сложили бы оружие сразу
    run_ms(&mut w, 100);
    for side in [Side::Attacker, Side::Defender] {
        w.combat.fights.get_mut(&id).unwrap().mods.push(TimedMod {
            kind: MoraleKind::FleeFriend,
            side,
            army: None,
            value: -20,
            until_ms: u64::MAX,
        });
    }
    let mut low = false;
    while let Some(f) = w.combat.fights.get(&id) {
        let ok = |s| matches!(s, FState::Fighting | FState::Dead);
        assert!(f.fighters.iter().all(|x| ok(x.state)));
        low |= f
            .fighters
            .iter()
            .any(|x| x.morale <= t().battle.levels.surrender);
        w.advance(t(), 100);
    }
    assert!(low, "мораль должна была упасть до порога сдачи");
    // бой до последнего: у проигравшего никого
    assert!(
        [a, b]
            .iter()
            .any(|&x| w.armies.get(x).is_none_or(|x| x.men() == 0))
    );
}

#[test]
fn retreat_at_sea_leaves_the_battle() {
    let (mut w, a, _, id) = sea_battle(&["swordsman"; 6], &["swordsman"; 6]);
    // до конца первой фазы корабли расходятся без потерь
    let start = w.armies.get(a).unwrap().men();
    run_ms(&mut w, 3_000);
    let mut early = SaveGame::from_json(&SaveGame::capture(&w, "q30", false).to_json())
        .unwrap()
        .world;
    early.set_army_map(w.army_map().clone());
    early.battle_retreat(t(), a).unwrap();
    // стоит, пока бой не закроется (Q36)
    run_ms(&mut early, 1_100);
    assert!(!early.armies.battles.contains_key(&id));
    assert_eq!(early.armies.get(a).unwrap().men(), start);
    // и позже вдогонку не бьют: под ударом только те, кто ещё дерётся
    run_ms(&mut w, 8_000);
    let (before, at) = (w.armies.get(a).unwrap().men(), w.armies.get(a).unwrap().pos);
    assert!(before < start);
    w.battle_retreat(t(), a).unwrap();
    run_ms(&mut w, 1_100);
    let x = w.armies.get(a).unwrap();
    assert!(x.at_sea && x.state == ArmyState::Idle);
    assert_eq!((x.men(), x.pos), (before, at), "корабль остаётся, где был");
}

#[test]
fn sea_battle_is_never_led_by_the_player() {
    let (mut w, a, _, id) = sea_battle(&["swordsman"; 2], &["swordsman"; 2]);
    assert_eq!(w.armies.get(a).unwrap().owner, w.player);
    w.combat.lead_scroll = true;
    assert!(!w.lead_pending(id), "свитка «Веду сам» нет");
    run_ms(&mut w, 200);
    w.battle_lead(id, LeadChoice::Lead);
    run_ms(&mut w, 1_000);
    let f = &w.combat.fights[&id];
    assert!(f.deployed && f.rt.is_none() && f.round >= 2);
}

#[test]
fn only_ships_reinforce_a_sea_battle() {
    let (mut w, a, _, id) = sea_battle(&["swordsman"; 2], &["swordsman"; 2]);
    let k = w.player.unwrap();
    let pos = w.armies.get(a).unwrap().pos;
    let mut extra = w.armies.get(a).unwrap().clone();
    extra.id = 9_000;
    extra.marshal = None;
    extra.state = ArmyState::Idle;
    (extra.pos, extra.at_sea) = (pos, false);
    w.armies.armies.insert(extra.id, extra);
    assert!(w.reinforcements_for(id, k).is_empty(), "с суши не подойти");
    w.armies.armies.get_mut(&9_000).unwrap().at_sea = true;
    assert_eq!(w.reinforcements_for(id, k), vec![9_000]);
}

#[test]
fn sea_battle_is_deterministic_and_survives_save() {
    let mk = || {
        sea_battle(
            &["swordsman", "archer", "cavalry"],
            &["spearman", "archer", "militia"],
        )
    };
    let ((mut w1, _, _, id), (mut w2, ..)) = (mk(), mk());
    run_ms(&mut w1, 13_300);
    run_ms(&mut w2, 13_300);
    assert_eq!(w1.combat, w2.combat);
    let json = SaveGame::capture(&w1, "q30", false).to_json();
    let mut w3 = SaveGame::from_json(&json).unwrap().world;
    w3.set_army_map(w1.army_map().clone());
    run_out(&mut w1, id);
    run_out(&mut w3, id);
    assert_eq!(w1.combat.reports, w3.combat.reports);
    assert_eq!(w1.armies.armies, w3.armies.armies);
}
