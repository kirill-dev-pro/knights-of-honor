//! Тесты «Боевой паузы» и подмоги к бою игрока (Q34): мир стоит, бой идёт, кто и когда вступает.

use super::army::{ArmyId, ArmyState, BattleId, BattleKind, MPX, Side, Target};
use super::army_tests::{add_squads, kt, war_line};
use super::battle::{CombatRules, LeadChoice};
use super::battle_hold::{HELP_GRACE_TICKS, HELP_PLAYER_TICK, HELPERS_MAX};
use super::diplomacy::Pact;
use super::tables::Profession;
use super::tests::{kingdom, t};
use super::world::SimWorld;

/// Игрок (Англия) ведёт бой в поле у Парижа, мир стоит; бой ещё не начат («В бой!» впереди).
fn held() -> (SimWorld, BattleId, ArmyId, ArmyId) {
    let (mut w, _, _, _, paris, a, b) = war_line();
    w.combat.rules = CombatRules::default();
    w.diplomacy.ai_paused = false;
    add_squads(&mut w, a, &["swordsman"; 6]);
    add_squads(&mut w, b, &["swordsman"; 6]);
    let id = w
        .request_battle(t(), BattleKind::OpenField, paris, vec![a], vec![b])
        .unwrap();
    w.battle_lead(id, LeadChoice::Lead);
    w.combat.hold = Some(id);
    w.advance(t(), 100);
    assert!(w.rt_battle(id).is_some());
    (w, id, a, b)
}

/// Свободная армия державы `k` в `dx` px от боя.
fn army_near(w: &mut SimWorld, k: usize, id: BattleId, dx: i64) -> ArmyId {
    w.kingdoms[k].treasury.gold = 100_000;
    let m = w.hire(t(), k, Profession::Marshal, 0).unwrap();
    let home = w.kingdoms[k].capital.unwrap();
    let x = w.create_army(t(), kt(), k, m, home).unwrap();
    add_squads(w, x, &["swordsman"; 4]);
    let (p, pos) = (w.armies.battles[&id].province, w.armies.battles[&id].pos);
    let a = w.armies.armies.get_mut(&x).unwrap();
    a.in_town = false;
    a.province = p;
    a.pos = [pos[0] + dx * MPX, pos[1]];
    x
}

/// Шагать, пока бой не дойдёт до шага `tick`.
fn to_tick(w: &mut SimWorld, id: BattleId, tick: u64) {
    for _ in 0..100_000 {
        if w.rt_battle(id).is_none_or(|r| r.tick >= tick) {
            return;
        }
        w.advance(t(), 100);
    }
}

/// Все отряды стоят и не стреляют: бой длится сколько нужно тесту.
fn peace(w: &mut SimWorld, id: BattleId) {
    w.fight_deploy(id);
    for s in &mut w
        .combat
        .fights
        .get_mut(&id)
        .unwrap()
        .rt
        .as_mut()
        .unwrap()
        .squads
    {
        s.pos.y += if s.side == Side::Attacker { 0 } else { 1 };
    }
}

fn side_of(w: &SimWorld, id: BattleId, a: ArmyId) -> Option<Side> {
    let b = &w.armies.battles[&id];
    if b.attackers.contains(&a) {
        Some(Side::Attacker)
    } else {
        b.defenders.contains(&a).then_some(Side::Defender)
    }
}

#[test]
fn the_world_stands_while_the_battle_goes() {
    let (mut w, id, _, _) = held();
    let (ms, game, gold) = (
        w.armies.time_ms,
        w.clock.game_ms,
        w.kingdoms[0].treasury.gold,
    );
    peace(&mut w, id);
    for _ in 0..150 {
        assert_eq!(w.advance(t(), 100), 0);
    }
    assert_eq!((w.armies.time_ms, w.clock.game_ms), (ms, game));
    assert_eq!(w.kingdoms[0].treasury.gold, gold);
    assert_eq!(w.rt_battle(id).unwrap().tick, 150);
    assert!(w.battle_secs(id) >= 15);
    // пауза и скорость действуют и на бой
    w.clock.paused = true;
    w.advance(t(), 1000);
    assert_eq!(w.rt_battle(id).unwrap().tick, 150);
}

#[test]
fn without_the_view_the_world_runs() {
    let (mut w, id, _, _) = held();
    peace(&mut w, id);
    let game = w.clock.game_ms;
    w.advance(t(), 5000);
    let held = w.combat.held[&id];
    assert!(held >= 5000);
    // вышли из вида: мир пошёл, бой продолжается со своего места
    w.combat.hold = None;
    let tick = w.rt_battle(id).unwrap().tick;
    for _ in 0..20 {
        w.advance(t(), 100);
    }
    assert_eq!(w.clock.game_ms, game + 2000);
    assert_eq!(w.rt_battle(id).unwrap().tick, tick + 20);
    assert_eq!(w.combat.held[&id], held);
    assert_eq!(w.combat.shift, 0);
}

#[test]
fn a_finished_battle_returns_to_world_time() {
    let (mut w, id, _, _) = held();
    peace(&mut w, id);
    let ms = w.armies.time_ms;
    for _ in 0..40_000 {
        if !w.armies.battles.contains_key(&id) {
            break;
        }
        w.advance(t(), 100);
    }
    let r = w.combat.reports.last().expect("бой кончился");
    assert_eq!(r.battle, id);
    assert_eq!((r.ended_ms, w.armies.time_ms), (ms, ms), "время мира");
    assert!(r.secs > 10, "длительность боя — {} с", r.secs);
    assert!(w.combat.held.is_empty() && w.combat.coming.is_empty());
    // и мир пошёл
    let game = w.clock.game_ms;
    w.advance(t(), 100);
    assert_eq!(w.clock.game_ms, game + 100);
}

#[test]
fn held_battle_survives_a_save() {
    let (mut w, id, _, _) = held();
    peace(&mut w, id);
    w.advance(t(), 3000);
    let json = serde_json::to_string(&w).unwrap();
    let mut w2: SimWorld = serde_json::from_str(&json).unwrap();
    assert_eq!(w2.combat.held, w.combat.held);
    assert_eq!(w2.battle_secs(id), w.battle_secs(id));
    // вид боя не сохраняется — мир идёт
    assert_eq!(w2.battle_held(), None);
    w2.refresh(t());
    w2.advance(t(), 100);
    assert_eq!(w2.clock.game_ms, w.clock.game_ms + 100);
}

#[test]
fn ai_side_calls_help_one_at_a_time_and_only_two() {
    let (mut w, id, _, b) = held();
    let fr = kingdom(&w, "France");
    let x = army_near(&mut w, fr, id, 900);
    let y = army_near(&mut w, fr, id, 800);
    assert_eq!(w.side_to_help(id, x), Some(Side::Defender));
    // пока расставляются — никого не зовут
    for _ in 0..200 {
        w.advance(t(), 100);
    }
    assert!(w.combat.coming.is_empty());
    peace(&mut w, id);
    to_tick(&mut w, id, HELP_GRACE_TICKS - 1);
    assert!(w.combat.coming.is_empty(), "первые 10 секунд — никого");
    to_tick(&mut w, id, HELP_GRACE_TICKS + 1);
    let c = w.combat.coming.clone();
    // король и одна подмога — уже двое
    assert_eq!(c.len(), HELPERS_MAX - 1);
    assert_eq!((c[0].army, c[0].side), (x, Side::Defender));
    // дойдёт за длину пути / скорость карты, а до того стоит, где стояла
    let speed = (w.armies.get(x).unwrap()).map_speed(&t().army, &w.armies.rules);
    let now = w.armies.time_ms + w.combat.held[&id];
    let left = c[0].at_ms - now;
    assert!(left.abs_diff((900_000 / speed) as u64) < 1000, "{left} мс");
    assert_ne!(w.armies.get(x).unwrap().pos, w.armies.battles[&id].pos);
    let tick = w.rt_battle(id).unwrap().tick;
    to_tick(&mut w, id, tick + left / 100 + 11);
    if w.armies.battles.contains_key(&id) {
        assert_eq!(side_of(&w, id, x), Some(Side::Defender));
        assert_eq!(side_of(&w, id, b), Some(Side::Defender));
        assert!(w.combat.fights[&id].army(x).is_some(), "вышла на поле");
        assert_eq!(side_of(&w, id, y), None, "третьей не место");
    }
}

#[test]
fn the_players_allies_come_once_by_a_roll() {
    let (mut came, n) = (0, 24);
    for seed in 0..n {
        let (mut w, id, _, _) = held();
        w.seed = seed * 7919 + 1;
        let (en, fr, sc) = (
            w.player.unwrap(),
            kingdom(&w, "France"),
            kingdom(&w, "Scotland"),
        );
        w.diplomacy.relations.set_pact(sc, en, Some(Pact::Alliance));
        let x = army_near(&mut w, sc, id, 900);
        // союзник без войны с врагом в стороне
        assert_eq!(w.side_to_help(id, x), None);
        w.declare_war(t(), sc, fr);
        w.diplomacy.relations.set_pact(sc, en, Some(Pact::Alliance));
        assert_eq!(w.side_to_help(id, x), Some(Side::Attacker));
        peace(&mut w, id);
        let at = HELP_GRACE_TICKS + HELP_PLAYER_TICK;
        // только решение: сам бой теста не касается
        let f = w.combat.fights.get_mut(&id).unwrap();
        f.rt.as_mut().unwrap().tick = at - 11;
        to_tick(&mut w, id, at - 1);
        assert!(w.combat.coming.is_empty(), "до 20-й секунды своих не зовут");
        to_tick(&mut w, id, at + 30);
        came += w.combat.coming.iter().filter(|c| c.army == x).count() as u64;
    }
    // 70 %
    assert!((n / 2..n).contains(&came), "пришли {came} из {n}");
}

#[test]
fn who_does_not_help() {
    let (mut w, id, _, _) = held();
    let fr = kingdom(&w, "France");
    let far = army_near(&mut w, fr, id, 1100);
    peace(&mut w, id);
    to_tick(&mut w, id, HELP_GRACE_TICKS + 21);
    assert!(w.combat.coming.is_empty(), "дальше 1000 px");
    let _ = far;
    // без флага «Боевая пауза» армии ходят сами: правило не действует
    let (mut w, id, _, _) = held();
    let x = army_near(&mut w, fr, id, 900);
    w.combat.hold = None;
    w.diplomacy.ai_paused = true;
    peace(&mut w, id);
    to_tick(&mut w, id, HELP_GRACE_TICKS + 21);
    assert!(w.combat.coming.is_empty());
    assert_eq!(side_of(&w, id, x), None);
}

#[test]
fn leaving_the_view_sends_the_help_on_foot() {
    let (mut w, id, _, _) = held();
    let fr = kingdom(&w, "France");
    let x = army_near(&mut w, fr, id, 900);
    peace(&mut w, id);
    to_tick(&mut w, id, HELP_GRACE_TICKS + 1);
    assert_eq!(w.combat.coming.len(), 1);
    w.diplomacy.ai_paused = true;
    w.combat.hold = None;
    w.advance(t(), 200);
    assert!(w.combat.coming.is_empty());
    assert_eq!(w.combat.joining, vec![(x, id, Side::Defender)]);
    assert!(w.armies.get(x).unwrap().is_marching());
}

/// Подмога ИИ в обычном бою идёт по карте, а не появляется в нём; свернула — больше не подмога.
#[test]
fn help_marches_and_may_turn_away() {
    let (mut w, id, _, _) = held();
    w.combat.hold = None;
    w.diplomacy.ai_paused = true;
    let fr = kingdom(&w, "France");
    let x = army_near(&mut w, fr, id, 600);
    w.march_to_battle(t(), id, x, Side::Defender).unwrap();
    w.advance(t(), 1000);
    assert_eq!(side_of(&w, id, x), None, "ещё в пути");
    assert_eq!(w.combat.joining.len(), 1);
    let paris = w.armies.battles[&id].province;
    let to = [
        w.armies.battles[&id].pos[0] + 700 * MPX,
        w.armies.battles[&id].pos[1],
    ];
    w.march(t(), x, Target::Point(paris, to)).unwrap();
    w.advance(t(), 200);
    assert!(w.combat.joining.is_empty());
    // а дошедшая — вступает
    w.march_to_battle(t(), id, x, Side::Defender).unwrap();
    for _ in 0..600 {
        w.advance(t(), 100);
    }
    assert_eq!(side_of(&w, id, x), Some(Side::Defender));
    assert_eq!(w.armies.get(x).unwrap().state, ArmyState::InBattle(id));
}

/// Кто уже шёл к бою, когда игрок его повёл, доходит и при стоящем мире — и свой, и чужой.
#[test]
fn help_on_the_road_arrives_while_the_world_stands() {
    let (mut w, id, _, _) = held();
    w.diplomacy.ai_paused = true;
    w.combat.hold = None;
    let en = w.player.unwrap();
    let x = army_near(&mut w, en, id, 700);
    w.battle_reinforce(t(), id, x).unwrap();
    w.advance(t(), 100);
    assert_eq!(w.combat.joining.len(), 1);
    w.combat.hold = Some(id);
    w.advance(t(), 100);
    assert!(w.combat.joining.is_empty());
    assert_eq!(w.combat.coming.len(), 1);
    for _ in 0..600 {
        w.advance(t(), 100);
    }
    assert_eq!(side_of(&w, id, x), Some(Side::Attacker));
    assert!(w.combat.fights[&id].army(x).is_some());
}

/// Штурм, который ведёт игрок: ко второй стороне подмога приходит так же, как к нападающим (приказ 0x2f
/// разрешён обеим), и шаги считаются с десятой секунды (`x:57f610`, Q36).
#[test]
fn the_garrison_of_a_stormed_town_gets_help() {
    let (mut w, _, _, _, paris, a, b) = war_line();
    w.combat.rules = CombatRules::default();
    w.diplomacy.ai_paused = false;
    w.disband_army(b).unwrap();
    add_squads(&mut w, a, &["swordsman"; 6]);
    let id = w
        .request_battle(t(), BattleKind::TownAssault, paris, vec![a], vec![])
        .unwrap();
    w.battle_lead(id, LeadChoice::Lead);
    w.combat.hold = Some(id);
    w.advance(t(), 100);
    let fr = kingdom(&w, "France");
    let x = army_near(&mut w, fr, id, 900);
    peace(&mut w, id);
    to_tick(&mut w, id, HELP_GRACE_TICKS - 1);
    assert!(w.combat.coming.is_empty(), "первые 10 секунд — никого");
    to_tick(&mut w, id, HELP_GRACE_TICKS + 1);
    let c = &w.combat.coming;
    assert_eq!(c.len(), 1);
    assert_eq!((c[0].army, c[0].side), (x, Side::Defender));
}
