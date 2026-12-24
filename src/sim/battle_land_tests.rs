//! Авторасчёт боя на суше по exe (Q40, `battle_land.rs`): кто, когда и в кого бьёт.

use super::army::{ArmyId, BattleId, BattleKind, Side, Squad};
use super::army_tests::war_line;
use super::battle::{FState, Fight, Src};
use super::battle_land::{LAND_GRACE_MS, MELEE_FROM_MS};
use super::tests::t;
use super::world::SimWorld;

/// Бой в поле армий с отрядами `a` и `b`; гвардия — по маршалу с каждой стороны.
fn field(a: &[&str], b: &[&str]) -> (SimWorld, BattleId, ArmyId) {
    let t = t();
    let (mut w, _, _, cap, _, x, y) = war_line();
    w.combat.rules.live = true;
    for (id, units) in [(x, a), (y, b)] {
        w.armies.armies.get_mut(&id).unwrap().squads = units
            .iter()
            .map(|u| Squad::full(&t.army, t.army.u(u)))
            .collect();
    }
    let id = w
        .request_battle(t, BattleKind::OpenField, cap, vec![x], vec![y])
        .unwrap();
    w.advance(t, 100);
    (w, id, x)
}

fn until(w: &mut SimWorld, id: BattleId, ms: u64) -> &Fight {
    while w.combat.fights[&id].started_ms + ms > w.armies.time_ms {
        w.advance(t(), 100);
    }
    &w.combat.fights[&id]
}

/// Потери стороны: отряд (без гвардии) → сколько людей нет.
fn lost(f: &Fight, side: Side) -> Vec<(&'static str, u32)> {
    (f.fighters.iter())
        .filter(|x| x.side == side && !matches!(x.src, Src::Guard(_)))
        .map(|x| (t().army.def(x.unit).id.as_str(), x.men0 - x.men))
        .collect()
}

/// `x:57f610`, `x:6926f0`: первые 10 с потерь нет, до 20-й бьют одни стрелки.
#[test]
fn arrows_from_the_tenth_second_swords_from_the_twentieth() {
    let (mut w, id, _) = field(&["archer"; 3], &["swordsman"; 3]);
    let f = until(&mut w, id, LAND_GRACE_MS - 200);
    assert!(f.fighters.iter().all(|x| x.men == x.men0), "ещё сходятся");
    let f = until(&mut w, id, MELEE_FROM_MS - 200);
    assert!(
        lost(f, Side::Defender).iter().any(|x| x.1 > 0),
        "залпы легли"
    );
    assert!(
        lost(f, Side::Attacker).iter().all(|x| x.1 == 0),
        "мечники ещё не дошли"
    );
    let shot: Vec<_> = (f.fighters.iter())
        .filter(|x| x.shot > 0)
        .map(|x| x.shot / x.men0)
        .collect();
    assert_eq!(
        shot,
        [4, 4, 4],
        "залп раз в 3 с: на 10-й, 13-й, 16-й и 19-й"
    );
    // мечники дошли: лучников бьют, и те отбиваются — колчан больше не тратят
    let f = until(&mut w, id, MELEE_FROM_MS + 3000);
    assert!(lost(f, Side::Attacker).iter().any(|x| x.1 > 0));
    let pressed = f.fighters.iter().filter(|x| x.shot > 0 && x.pressed_ms > 0);
    assert!(pressed.clone().count() > 0);
}

/// `x:6926f0`: бьют в отряд первого ряда, по кому удар сильнее, — всей армией, пока хватает людей; стрелки за
/// спинами пехоты целы, пока та стоит.
#[test]
fn everyone_strikes_the_front_row_one_squad_at_a_time() {
    let (mut w, id, _) = field(
        &["swordsman"; 6],
        &["archer", "swordsman", "swordsman", "swordsman"],
    );
    let mut seen = 0;
    for s in 20..28 {
        let f = until(&mut w, id, s * 1000);
        let l = lost(f, Side::Defender);
        let front = &l[1..];
        if front.iter().any(|x| x.1 < 30) {
            // добитых и сдавшихся — сколько угодно, начатых — не больше двух: остаток урона такта уходит следующему
            let begun = (f.fighters.iter())
                .filter(|x| x.side == Side::Defender && x.state == FState::Fighting)
                .filter(|x| !matches!(x.src, Src::Guard(_)) && x.men > 0 && x.men < x.men0)
                .count();
            assert!(begun <= 2, "{s} с: {l:?}");
            seen += begun;
        }
        if front.iter().all(|x| x.1 == 0) {
            assert_eq!(l[0].1, 0, "{s} с: лучники за пехотой");
        }
    }
    assert!(seen > 0);
}

/// `x:55a330`: гвардия маршала стоит, пока в армии есть хоть один отряд, а без отрядов дерётся сама.
#[test]
fn guard_waits_while_the_army_has_squads() {
    let kills = |f: &Fight, a: ArmyId| {
        let g = f.fighters.iter().find(|x| x.src == Src::Guard(a)).unwrap();
        (g.men, g.kills)
    };
    let (mut w, id, a) = field(&["swordsman"; 3], &["swordsman"; 3]);
    let f = until(&mut w, id, MELEE_FROM_MS + 3000);
    assert_eq!(kills(f, a).1, 0);
    let (mut w, id, a) = field(&[], &["militia"]);
    let f = until(&mut w, id, MELEE_FROM_MS + 3000);
    assert!(kills(f, a).1 > 0, "гвардия без армии бьётся");
}

/// `x:691f00`: удар врукопашную возвращает бегущего в бой, стрела — нет.
#[test]
fn a_melee_hit_ends_the_rout() {
    let run = |unit: &str| {
        let (mut w, id, _) = field(&[unit; 4], &["swordsman"; 2]);
        let far = w.armies.time_ms + 100_000;
        until(&mut w, id, LAND_GRACE_MS - 200);
        for x in &mut w.combat.fights.get_mut(&id).unwrap().fighters {
            if x.side == Side::Defender {
                x.rout_until = far;
            }
        }
        let ms = if unit == "archer" {
            MELEE_FROM_MS - 200
        } else {
            MELEE_FROM_MS + 600
        };
        let f = until(&mut w, id, ms);
        let hit = (f.fighters.iter()).filter(|x| x.side == Side::Defender && x.men < x.men0);
        hit.map(|x| x.rout_until == far).collect::<Vec<_>>()
    };
    let (arrows, swords) = (run("archer"), run("swordsman"));
    assert!(
        !arrows.is_empty() && arrows.iter().all(|x| *x),
        "{arrows:?}"
    );
    assert!(
        !swords.is_empty() && swords.iter().all(|x| !*x),
        "{swords:?}"
    );
}
