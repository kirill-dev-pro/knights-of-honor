//! Тесты ухода ИИ из боя (Q32): перевес, бросок, потери, кто не уходит, бегство после боя. Правило и числа —
//! `x:57c280`, `docs/SIM-AI.md`.

use super::ai_battle::{FLED_MS, advantage, pair_hash, retreat_chance};
use super::army::{ArmyId, ArmyState, BattleId, BattleKind, MPX, Order, Side, Squad, Target};
use super::army_map::dist_mpx;
use super::army_tests::{add_squads, england, war_line};
use super::army_world::{FLEE_DIST, HOME_REACH};
use super::battle::CombatRules;
use super::tests::t;
use super::world::SimWorld;

/// Номер боя, при котором бросок армии `a` выпадает из `want` (для порога потерь — `hash % 9`).
fn battle_id(a: ArmyId, want: impl Fn(u32) -> bool) -> BattleId {
    (1..100_000).find(|&b| want(pair_hash(b, a))).unwrap()
}

/// Игрок нападает на Францию (ИИ), отряды сторон; бросок французов `want`. ИИ ходит только в бою.
fn battle(
    kind: BattleKind,
    att: &[&str],
    def: &[&str],
    want: impl Fn(u32) -> bool,
) -> (SimWorld, ArmyId, ArmyId, BattleId) {
    let (mut w, _, _, _, paris, a, b) = war_line();
    w.combat.rules = CombatRules::default();
    w.diplomacy.ai_paused = false;
    // очередь ходов ИИ — далеко за тестом
    w.ai.ready = true;
    w.ai.kingdoms
        .resize_with(w.kingdoms.len(), Default::default);
    for k in &mut w.ai.kingdoms {
        (k.next_econ_ms, k.next_mil_ms) = (u64::MAX, u64::MAX);
    }
    add_squads(&mut w, a, att);
    add_squads(&mut w, b, def);
    for x in [a, b] {
        w.armies.armies.get_mut(&x).unwrap().at_sea = kind == BattleKind::Sea;
    }
    w.armies.next_battle = battle_id(b, want) - 1;
    let id = w
        .request_battle(t(), kind, paris, vec![a], vec![b])
        .unwrap();
    w.armies.battles.get_mut(&id).unwrap().night = false;
    // Франция — не из пятёрки великих
    w.diplomacy.power.ratings = vec![100; w.kingdoms.len()];
    w.diplomacy.power.ratings[w.armies.battles[&id].defender_kingdom.unwrap()] = 0;
    (w, a, b, id)
}

fn run_ms(w: &mut SimWorld, ms: u64) {
    for _ in 0..ms / 100 {
        w.advance(t(), 100);
    }
}

/// Армия отступает и дожидается закрытия боя (Q36): стоит от 100 до 1100 мс.
fn leave(w: &mut SimWorld, a: ArmyId) {
    w.battle_retreat(t(), a).unwrap();
    assert!(w.is_leaving(a) && w.armies.get(a).unwrap().in_battle().is_some());
    let from = w.armies.time_ms;
    while w.is_leaving(a) {
        w.advance(t(), 100);
    }
    assert!((200..=1_100).contains(&(w.armies.time_ms - from)));
}

fn men(w: &SimWorld, a: ArmyId) -> u32 {
    w.armies.get(a).map_or(0, |x| x.men())
}

#[test]
fn hash_is_the_exe_one() {
    // (b × 0x343fd + 0x269ec3) ^ a, × −0x13f8769b, старшие биты
    let by_hand = |a: i64, b: i64| {
        let x = ((b * 0x343fd + 0x269ec3) & 0xffff_ffff) ^ a;
        (((x as i128 * -0x13f8769b_i128) as u32) >> 16) & 0x7fff
    };
    for (a, b) in [(1, 1), (0x84d9, 0x8714), (77, 500_000), (0, 0)] {
        assert_eq!(pair_hash(a as u32, b as u32), by_hand(a, b));
    }
    // хеш разбрасывает: сотые доли почти поровну
    let low = (0..10_000).filter(|&b| pair_hash(b, 7) % 100 < 50).count();
    assert!((4_500..5_500).contains(&low), "{low}");
}

#[test]
fn chance_grows_with_level_and_royal_blood() {
    assert_eq!(retreat_chance(0, false, false), 75);
    assert_eq!(retreat_chance(0, true, false), 90);
    assert_eq!(retreat_chance(0, false, true), 50);
    assert_eq!(retreat_chance(0, true, true), 75);
    assert_eq!(retreat_chance(3, false, true), 66);
    for (royal, player) in [(false, false), (true, true), (false, true)] {
        assert_eq!(retreat_chance(9, royal, player), 100);
        assert!(retreat_chance(18, royal, player) >= 100);
    }
}

#[test]
fn advantage_matches_the_recorded_battle() {
    assert_eq!(
        [(1, 0), (0, 1), (0, 0)].map(|(a, d)| advantage(a, d)),
        [1000, -1000, 0]
    );
    assert_eq!((advantage(300, 100), advantage(100, 300)), (200, -200));
    // sea.jsonl.gz, бой t0 = 4844644: игра показала перевес 55
    let att: [(&str, u32); 9] = [
        ("archer", 18),
        ("slav bowman", 30),
        ("slav axeman", 30),
        ("archer", 20),
        ("archer", 20),
        ("slav bowman", 30),
        ("slav bowman", 30),
        ("slav axeman", 30),
        ("slav axeman", 30),
    ];
    let names = att.map(|x| x.0);
    let (mut w, a, b, id) = battle(BattleKind::Sea, &names, &["militia"; 7], |_| true);
    for (s, m) in (w.armies.armies.get_mut(&a).unwrap().squads.iter_mut()).zip(att) {
        s.men = m.1;
    }
    for s in &mut w.armies.armies.get_mut(&b).unwrap().squads {
        s.men = 40;
    }
    assert_eq!(w.battle_advantage(t(), id), 55);
    w.advance(t(), 100);
    assert_eq!(w.battle_advantage(t(), id), 55, "по бойцам боя — то же");
}

/// Французский флот втрое слабее: держится, пока потери малы, уходит при 20 убитых — цел и на месте.
#[test]
fn losing_fleet_sails_off_after_twenty_losses() {
    let (mut w, a, b, id) = battle(BattleKind::Sea, &["swordsman"; 9], &["swordsman"; 4], |h| {
        h % 100 < 50
    });
    let (start, at) = (men(&w, b), w.armies.get(b).unwrap().pos);
    run_ms(&mut w, 10_000);
    assert_eq!(men(&w, b), start);
    assert!(w.combat.ai[&id].armies[&b].losing, "проигрывает с начала");
    let mut last = start;
    while w.armies.battles.contains_key(&id) {
        last = men(&w, b);
        w.advance(t(), 100);
    }
    let lost = start - men(&w, b);
    assert!((20..=30).contains(&lost), "потери {lost}");
    assert!(last - men(&w, b) <= 5, "вдогонку не бьют");
    assert_eq!(w.combat.reports.last().unwrap().winner, Side::Attacker);
    assert_eq!(w.ai.stats.retreats, 1);
    let x = w.armies.get(b).unwrap();
    assert_eq!((x.pos, x.state, x.at_sea), (at, ArmyState::Idle, true));
    assert!(w.fled_from(b, a) && !w.fled_from(a, b));
    run_ms(&mut w, 10_000);
    assert!(w.armies.battles.is_empty(), "бой заново не начался");
}

/// Бросок выпал «стоять» — флот дерётся до последнего; так же — во второй раз от того же врага.
#[test]
fn stubborn_or_already_fled_army_stays() {
    let (mut w, _, b, id) = battle(BattleKind::Sea, &["swordsman"; 9], &["swordsman"; 4], |h| {
        h % 100 > 90
    });
    while w.armies.battles.contains_key(&id) {
        w.advance(t(), 100);
    }
    assert_eq!((w.ai.stats.retreats, men(&w, b)), (0, 0));

    let mk = |royal: bool, ago: u64| {
        let (mut w, a, b, id) =
            battle(BattleKind::Sea, &["swordsman"; 9], &["swordsman"; 4], |h| {
                h % 100 < 50
            });
        w.armies.time_ms += FLED_MS * 2;
        let now = w.armies.time_ms;
        w.combat.fled.insert(b, vec![(now - ago, a)]);
        let (k, m) = (
            w.armies.get(b).unwrap().owner.unwrap(),
            w.armies.get(b).unwrap().marshal,
        );
        w.kingdoms[k].court.get_mut(m.unwrap()).unwrap().royal = royal;
        w.ai_retreats(t(), id);
        w.combat.ai[&id].armies[&b].leaves
    };
    assert_eq!(mk(false, 1_000), Some(false), "от этого врага уже уходил");
    assert_eq!(mk(false, FLED_MS + 1_000), Some(true), "10 минут прошли");
    assert_eq!(
        mk(true, 1_000),
        Some(true),
        "королевская семья уходит и второй раз"
    );
}

#[test]
fn losing_flag_has_hysteresis() {
    let (mut w, a, b, id) = battle(BattleKind::Sea, &["swordsman"; 9], &["swordsman"; 9], |h| {
        h % 100 > 90
    });
    let check = |w: &mut SimWorld, att: u32| {
        for s in &mut w.armies.armies.get_mut(&a).unwrap().squads {
            s.men = att;
        }
        w.combat.fights.clear();
        w.combat.ai.get_mut(&id).unwrap().next_ms = 0;
        w.ai_retreats(t(), id);
        w.combat.ai[&id].armies[&b].losing
    };
    w.ai_retreats(t(), id);
    // отряд защитника — 30 мечников: перевес нападающих ≈ люди / 30
    assert!(!check(&mut w, 38), "−20: нет");
    assert!(!check(&mut w, 42), "−30: ещё нет");
    assert!(check(&mut w, 60), "−80: да");
    assert!(check(&mut w, 42), "−30: всё ещё да");
    assert!(!check(&mut w, 32), "почти поровну: уже нет");
}

/// Лагерь и переправу обороняют до конца, поле — нет; игрока ИИ не уводит.
#[test]
fn only_open_battles_let_the_defender_go() {
    for (kind, goes) in [
        (BattleKind::OpenField, true),
        (BattleKind::Sea, true),
        (BattleKind::CampAssault, false),
        (BattleKind::FortifiedCampAssault, false),
        (BattleKind::RiverCross, false),
    ] {
        let (mut w, _, b, id) = battle(kind, &["swordsman"; 9], &["swordsman"; 2], |_| true);
        w.combat.ai.entry(id).or_default();
        let has = |w: &SimWorld| w.combat.ai[&id].armies[&b].leaves.is_some();
        w.ai_retreats(t(), id);
        assert_eq!(has(&w), goes, "{kind:?}");
    }
    // слабая сторона — игрок
    let (mut w, a, _, id) = battle(
        BattleKind::Sea,
        &["swordsman"; 2],
        &["swordsman"; 9],
        |_| true,
    );
    run_ms(&mut w, 15_000);
    let m = &w.combat.ai[&id].armies[&a];
    assert!(m.losing && m.leaves.is_none());
}

/// Армия из одной гвардии потерь не ждёт.
#[test]
fn lone_guard_leaves_at_once() {
    let (mut w, _, b, id) = battle(BattleKind::Sea, &["swordsman"; 9], &[], |h| h % 100 < 50);
    run_ms(&mut w, 200);
    assert!(w.is_leaving(b), "решила, но бой ещё не закрыт");
    run_ms(&mut w, 1_000);
    assert!(!w.armies.battles.contains_key(&id));
    assert_eq!(men(&w, b), 10);
}

/// После боя на суше: до своего города рукой подать — в город, иначе 300 px прочь от врага; бегущую армию
/// встречный враг не трогает, пока не прикажут.
#[test]
fn beaten_army_runs_home_or_away() {
    let (mut w, a, b, id) = battle(
        BattleKind::OpenField,
        &["swordsman"; 4],
        &["swordsman"; 4],
        |_| true,
    );
    let (paris, castle) = (
        w.armies.get(b).unwrap().province,
        w.armies.get(b).unwrap().pos,
    );
    assert!(w.town_visitor(paris).is_none());
    leave(&mut w, b);
    assert!(!w.armies.battles.contains_key(&id));
    assert!(w.armies.get(b).unwrap().is_fleeing());
    run_ms(&mut w, 5_000);
    assert!(w.armies.get(b).unwrap().in_town, "свой город рядом");

    // город далеко: бежит от англичан, те стоят в 50 px западнее
    let (mut w, a2, b2, _) = battle(
        BattleKind::OpenField,
        &["swordsman"; 4],
        &["swordsman"; 4],
        |_| true,
    );
    assert_eq!((a, b), (a2, b2));
    let at = [castle[0] + (HOME_REACH + 200) * MPX, castle[1]];
    w.armies.armies.get_mut(&b).unwrap().pos = at;
    w.armies.armies.get_mut(&a).unwrap().pos = [at[0] - 50 * MPX, at[1]];
    leave(&mut w, b);
    let k = w.player.unwrap();
    assert_eq!(w.armies.get(a).unwrap().owner, Some(k));
    // игрок идёт рядом по своим делам — бегущую не задевает
    let by = Target::Point(paris, [at[0] + 50 * MPX, at[1]]);
    w.order_army(t(), a, Order::March, Some(by)).unwrap();
    run_ms(&mut w, 1_000);
    assert!(w.armies.battles.is_empty());
    run_ms(&mut w, 60_000);
    let x = w.armies.get(b).unwrap();
    assert!(!x.is_marching() && !x.fleeing);
    assert_eq!(x.pos[1], at[1]);
    assert!(
        (x.pos[0] - at[0] - FLEE_DIST * MPX).abs() <= MPX,
        "{:?}",
        x.pos
    );
    assert!(dist_mpx(x.pos, at) > 0);
}

#[test]
fn fleeing_ai_army_can_be_caught_by_order_only() {
    let mk = || {
        let (mut w, a, b, _) = battle(
            BattleKind::OpenField,
            &["swordsman"; 4],
            &["swordsman"; 4],
            |_| true,
        );
        let at = w.armies.get(b).unwrap().pos;
        let far = [at[0] + 900 * MPX, at[1]];
        for x in [a, b] {
            w.armies.armies.get_mut(&x).unwrap().pos = far;
        }
        (w, a, b)
    };
    // бежит ИИ: приказ «атаковать» начинает бой
    let (mut w, a, b) = mk();
    leave(&mut w, b);
    w.order_army(t(), a, Order::Attack, Some(Target::Army(b)))
        .unwrap();
    run_ms(&mut w, 500);
    assert_eq!(w.armies.battles.len(), 1);
    // бежит игрок: ИИ его не догонит
    let (mut w, a, b) = mk();
    leave(&mut w, a);
    assert!(w.armies.get(a).unwrap().is_fleeing());
    let _ = w.order_army(t(), b, Order::Attack, Some(Target::Army(a)));
    run_ms(&mut w, 500);
    assert!(w.armies.battles.is_empty());
}

#[test]
fn fleeing_army_is_as_fast_as_its_fastest_squad() {
    let (mut w, _, _, a) = england();
    add_squads(&mut w, a, &["militia", "cavalry"]);
    let r = w.armies.rules.clone();
    let x = w.armies.armies.get_mut(&a).unwrap();
    let slow = x.map_speed(&t().army, &r);
    x.fleeing = true;
    assert!(x.map_speed(&t().army, &r) > slow);
}

/// Живой exe (Q34, `docs/calibration/q34/`): бой, армия, маршал [королевский, уровень], игрок в бою, ушла ли бы.
/// Взяты самые близкие к порогу решения и все виды маршалов.
#[test]
fn live_exe_decisions() {
    for (battle, army, royal, level, player, goes) in [
        (0x87f1, 0x774b, false, 2, false, true), // 80 из 80: порог включён
        (0x8903, 0x80e7, false, 4, false, true),
        (0x89e6, 0x7757, false, 6, false, false),
        (0x8a12, 0x855c, false, 2, false, false),
        (0x87a7, 0x7ff6, true, 4, false, false),
        (0x87a6, 0x7ff6, true, 4, false, true),
        (0x896a, 0x7da3, true, 0, false, true),
        (0x88c0, 0x87fc, false, 0, true, true),
        (0x86ed, 0x8538, false, 1, true, false),
        (0x87bf, 0x8538, false, 2, true, false),
        (0x87da, 0x8538, false, 2, true, true),
    ] {
        let roll = (pair_hash(battle, army) % 100) as i64;
        assert_eq!(
            roll <= retreat_chance(level, royal, player),
            goes,
            "{battle:x} {army:x}"
        );
    }
}

/// Стоянка перед уходом (Q36, `x:57f610`): бой закрывается через шаг после целой секунды, а пока дерётся союзник,
/// отступившая армия стоит у боя и уходит вместе со всеми — кто бы ни победил.
#[test]
fn a_leaving_army_stands_until_the_battle_closes() {
    let (mut w, a, b, id) = battle(
        BattleKind::OpenField,
        &["swordsman"; 4],
        &["swordsman"; 4],
        |h| h % 100 > 90,
    );
    run_ms(&mut w, 1_300);
    let (from, at) = (w.armies.time_ms, w.armies.get(a).unwrap().pos);
    w.battle_retreat(t(), a).unwrap();
    let start = w.armies.battles[&id].started_ms;
    while w.armies.battles.contains_key(&id) {
        assert_eq!(w.armies.get(a).unwrap().pos, at);
        w.advance(t(), 100);
    }
    assert_eq!(w.armies.time_ms - start, (from - start) / 1000 * 1000 + 1_100);
    assert!(w.armies.get(a).unwrap().is_fleeing());
    assert_eq!(w.combat.reports.last().unwrap().winner, Side::Defender);

    // вдвоём: ушёл один, второй добивает французов
    let (mut w, a, b2, id) = battle(
        BattleKind::OpenField,
        &["swordsman"; 4],
        &["swordsman"; 5],
        |h| h % 100 > 90,
    );
    assert_eq!(b, b2);
    let (k, marshal) = (w.player, w.armies.get(a).unwrap().marshal);
    let squads = vec![Squad::full(&t().army, t().army.u("swordsman")); 9];
    let p = w.armies.battles[&id].province;
    let ally = w.spawn_army(t(), k, None, marshal, p, squads);
    w.join_battle(t(), id, ally, Side::Attacker).unwrap();
    run_ms(&mut w, 1_300);
    w.battle_retreat(t(), a).unwrap();
    let left = men(&w, a);
    run_ms(&mut w, 3_000);
    assert!(w.is_leaving(a), "{:?}", w.combat.reports.last());
    while w.armies.battles.contains_key(&id) {
        w.advance(t(), 100);
    }
    assert_eq!(w.combat.reports.last().unwrap().winner, Side::Attacker);
    assert_eq!(men(&w, a), left, "её больше не бьют");
    assert!(w.armies.get(a).unwrap().is_fleeing(), "уходит и от победы");
    assert!(!w.armies.get(ally).unwrap().is_fleeing());
    assert!(w.combat.leaving.is_empty());
}

/// Осаждающий отступил: осада ещё секунду стоит, затем снята.
#[test]
fn besiegers_stand_before_they_go() {
    let (mut w, a, _, id) = battle(BattleKind::Siege, &["swordsman"; 4], &[], |_| true);
    run_ms(&mut w, 2_000);
    w.battle_retreat(t(), a).unwrap();
    run_ms(&mut w, 1_000);
    assert!(w.armies.battles.contains_key(&id));
    run_ms(&mut w, 100);
    assert!(!w.armies.battles.contains_key(&id));
    assert!(w.armies.get(a).unwrap().is_fleeing());
}
