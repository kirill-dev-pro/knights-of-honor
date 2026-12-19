//! Тесты авторасчёта боя (Q15): таблицы `bonuses.ini` / `morale.in2` / `morale.csv` / `econst Experience*`,
//! формула убийства exe, живой бой на `SimWorld` (раунды, мораль, бегство и сдача, гибель маршала, опыт,
//! подкрепления и отступление, штурм с гарнизоном и башнями, сдача осаждённого города голодом), детерминизм
//! и сохранение.

use super::army::{ArmyEvent, ArmyId, ArmyState, BattleId, BattleKind, Fate, Side, Squad};
use super::army_tests::{add_squads, army_events, kt, war_line};
use super::army_world::ArmyError;
use super::battle::{FState, MoraleKind, Note, Src, TimedMod, charge_pct, kill_eff, level_chance};
use super::save::SaveGame;
use super::tables::SimTables;
use super::tests::t;
use super::world::SimWorld;
use crate::data::politmap::ProvinceId;

/// Англия против Франции (граф-линия Лондон — Париж), живой бой включён.
fn live_war() -> (
    SimWorld,
    usize,
    usize,
    ProvinceId,
    ProvinceId,
    ArmyId,
    ArmyId,
) {
    let (mut w, k, fr, cap, paris, a, b) = war_line();
    w.combat.rules.live = true;
    (w, k, fr, cap, paris, a, b)
}

/// Шагать армии по 100 мс, пока бой `id` идёт (не дольше `secs`). Вернуть прошедшие секунды.
fn run_battle(w: &mut SimWorld, t: &SimTables, id: BattleId, secs: u64) -> u64 {
    for i in 0..secs * 10 {
        if !w.armies.battles.contains_key(&id) {
            return i / 10;
        }
        w.advance(t, 100);
    }
    secs
}

fn open_field(w: &mut SimWorld, t: &SimTables, p: ProvinceId, a: ArmyId, b: ArmyId) -> BattleId {
    w.request_battle(t, BattleKind::OpenField, p, vec![a], vec![b])
        .unwrap()
}

fn u(id: &str) -> usize {
    t().army.u(id) as usize
}

// ---------------------------------------------------------------------------------------------
// таблицы и формулы
// ---------------------------------------------------------------------------------------------

#[test]
fn bonuses_ini_groups_and_bonuses() {
    let bt = &t().battle;
    let at = &t().army;
    let g = |name: &str, id: &str| bt.in_group(name, at.u(id));
    // предопределённые группы и выражения [groups]
    assert!(g("SPEAR", "spearman") && g("SPEAR", "halberdier"));
    assert!(g("MOUNTED", "knight") && g("MOUNTED", "cavalry"));
    assert!(
        g("Knights", "knight") && !g("Cavalry", "knight"),
        "Cavalry = MOUNTED - Knights"
    );
    assert!(g("Cavalry", "cavalry") && g("Cavalry", "feudal knight"));
    assert!(g("InfMeleeNoSpear", "swordsman") && !g("InfMeleeNoSpear", "spearman"));
    assert!(g("ARROW", "archer") && g("RealArrow", "longbowman") && !g("RealArrow", "crossbowman"));
    assert!(g("HeavyArmor", "knight") && g("HeavyArmor", "castle guard"));
    // бонусы: копья ↔ конница, мечники по копейщикам, конница по пехоте, стрелы по доспеху
    assert_eq!(bt.bonus_melee[u("spearman")][u("cavalry")], 200);
    assert_eq!(bt.bonus_melee[u("spearman")][u("knight")], 0);
    assert_eq!(bt.bonus_melee[u("swordsman")][u("spearman")], 150);
    assert_eq!(bt.bonus_melee[u("swordsman")][u("halberdier")], 100);
    assert_eq!(bt.bonus_melee[u("knight")][u("militia")], 150);
    assert_eq!(bt.bonus_ranged[u("longbowman")][u("knight")], -50);
    assert_eq!(bt.bonus_ranged[u("crossbowman")][u("knight")], 150);
    // род войск для мастерств маршала
    use super::knights_skills::UnitClass;
    assert_eq!(bt.unit(at.u("swordsman")).class, Some(UnitClass::Sword));
    assert_eq!(bt.unit(at.u("spearman")).class, Some(UnitClass::Spear));
    assert_eq!(bt.unit(at.u("archer")).class, Some(UnitClass::Archer));
    assert_eq!(bt.unit(at.u("cavalry")).class, Some(UnitClass::Cavalry));
    assert!(bt.unit(at.u("catapult")).machine);
    assert!(bt.unit(at.u("swordsman")).special.attack_hi_in_forest);
    assert!(bt.tower.is_some() && bt.castle_guard.is_some());
}

#[test]
fn kill_formula_matches_exe_examples() {
    // exe-notes §1, «Примеры для ремейка»: равные уровни, без натиска
    let e = &t().battle.eff_melee;
    assert_eq!(e[u("knight")][u("militia")], 625);
    assert_eq!(e[u("knight")][u("spearman")], 250);
    assert_eq!(e[u("spearman")][u("cavalry")], 135);
    assert_eq!(e[u("spearman")][u("knight")], 31);
    assert_eq!(e[u("spearman")][u("feudal knight")], 67);
    assert_eq!(e[u("swordsman")][u("spearman")], 150);
    assert_eq!(e[u("swordsman")][u("halberdier")], 96);
    let r = &t().battle.eff_ranged;
    assert_eq!(r[u("crossbowman")][u("knight")], 122);
    assert_eq!(r[u("longbowman")][u("knight")], 21);
    // защита — процент, бонус «+200» — ×3
    assert_eq!(kill_eff(60, 0, 30), 42);
    assert_eq!(kill_eff(45, 200, 0), 135);
    assert_eq!(kill_eff(10, -100, 0), 0);
    // уровни: ±20 % за ступень разницы; 3★ рыцари по ополчению — каждый удар
    assert_eq!(level_chance(100, 0, 0), 100);
    assert_eq!(level_chance(100, 3, 0), 160);
    assert_eq!(level_chance(100, 0, 3), 40);
    assert!(level_chance(625, 3, 0) >= 1000);
    // натиск: ×(100 + 2v) до середины разгона, пик ×11
    assert_eq!(charge_pct(0), 100);
    assert_eq!(charge_pct(250), 600);
    assert_eq!(charge_pct(500), 1100);
    assert_eq!(charge_pct(1000), 100);
}

#[test]
fn morale_and_experience_from_data() {
    let bt = &t().battle;
    let l = bt.levels;
    assert_eq!(
        (l.min, l.max, l.base, l.retreat, l.surrender),
        (0, 10, 10, 4, 0)
    );
    assert_eq!((l.terrible, l.low, l.average), (2, 5, 8));
    let e = bt.ev(MoraleKind::KnightDeath);
    assert_eq!((e.value(), e.time_ms), (-3, 180_000));
    let e = bt.ev(MoraleKind::KingDeath);
    assert_eq!((e.value(), e.time_ms), (-7, 300_000));
    let e = bt.ev(MoraleKind::BattleWon);
    assert_eq!((e.value(), e.cap, e.time_ms), (2, Some(6), 600_000));
    assert_eq!(e.capped(8), 6);
    assert_eq!(bt.ev(MoraleKind::FleeFriend).capped(-6), -2);
    assert_eq!(bt.ev(MoraleKind::UnitType).clamp(5), 2);
    assert_eq!(bt.ev(MoraleKind::Loses).clamp(-15), -10);
    // опыт: пороги 5k/15k/30k/50k, «строго меньше», потолок 50k
    let x = bt.xp;
    assert_eq!(x.thresholds, [5000, 15000, 30000, 50000]);
    assert_eq!((x.battle, x.siege, x.assault), (300, 200, 500));
    assert_eq!((x.kill, x.noble, x.prince, x.king), (1, 300, 500, 1000));
    assert_eq!(x.level(5000), 0);
    assert_eq!(x.level(5001), 1);
    assert_eq!(x.level(15001), 2);
    assert_eq!(x.level(30001), 3);
    assert_eq!(x.level(1_000_000), 3);
    assert_eq!(x.cap(), 50000);
}

// ---------------------------------------------------------------------------------------------
// живой бой
// ---------------------------------------------------------------------------------------------

#[test]
fn equal_armies_fight_ten_to_twenty_seconds() {
    let t = t();
    let (mut w, _, _, _, paris, a, b) = live_war();
    add_squads(&mut w, a, &["swordsman"; 5]);
    add_squads(&mut w, b, &["swordsman"; 5]);
    let id = open_field(&mut w, t, paris, a, b);
    // первые раунды — сближение: стрелков нет, никто не гибнет
    w.advance(t, 100);
    let f = &w.combat.fights[&id];
    assert_eq!(f.fighters.len(), 12, "2 гвардии + 10 отрядов");
    assert_eq!(f.side_men(Side::Attacker), 160);
    let secs = run_battle(&mut w, t, id, 120);
    assert!((6..=25).contains(&secs), "равный бой длился {secs} с");
    let r = w.combat.reports.last().expect("отчёт").clone();
    assert_eq!(
        (r.battle, r.kind, r.province),
        (id, BattleKind::OpenField, paris)
    );
    for s in &r.sides {
        assert_eq!(s.men_start, 160);
        assert!(s.men_end < s.men_start && s.killed > 0);
    }
    let loser = &r.sides[1 - super::battle::side_index(r.winner)];
    assert!(
        loser.fled > 0 || loser.men_end == 0,
        "проигравший бежал или перебит"
    );
    assert!(army_events(&mut w).iter().any(|e| matches!(
        e,
        ArmyEvent::BattleEnded { battle, .. } if *battle == id
    )));
    assert!(w.combat.fights.is_empty());
}

#[test]
fn stronger_army_wins_gains_xp_and_morale() {
    let t = t();
    let (mut w, k, _, _, paris, a, b) = live_war();
    add_squads(&mut w, a, &["swordsman"; 9]);
    add_squads(&mut w, b, &["swordsman"]);
    let king = w.armies.get(a).unwrap().marshal.unwrap();
    let mxp = w.kingdoms[k].court.get(king).unwrap().xp;
    let id = open_field(&mut w, t, paris, a, b);
    run_battle(&mut w, t, id, 120);
    let r = w.combat.reports.last().unwrap().clone();
    assert_eq!(r.winner, Side::Attacker);
    // опыт отрядов: 300 за бой + 1 за убитого каждому выжившему
    let army = w.armies.get(a).unwrap();
    assert_eq!(army.state, ArmyState::Idle);
    assert!(army.squads.iter().all(|s| s.xp >= 300));
    assert!(r.sides[0].xp >= 9 * 300);
    // мораль победителя: battle_won +2 на 10 минут
    let mods = &w.combat.army_mods[&a];
    assert!(
        mods.iter()
            .any(|m| m.kind == MoraleKind::BattleWon && m.value == 2)
    );
    // опыт маршалу ждёт KnightTables
    assert!(
        w.combat
            .pending_xp
            .iter()
            .any(|&(kk, m, _)| kk == k && m == king)
    );
    w.refresh_battle_edges(kt());
    assert!(w.combat.pending_xp.is_empty());
    let after = w.kingdoms[k].court.get(king).unwrap();
    assert!(after.xp > mxp, "маршал получил опыт");
    assert!(w.combat.edges.contains_key(&a));
}

#[test]
fn spears_hold_against_cavalry() {
    let t = t();
    let mut wins = 0;
    for salt in 0..4u64 {
        let (mut w, _, _, _, paris, a, b) = live_war();
        w.seed ^= salt.wrapping_mul(0x9e37_79b9);
        add_squads(&mut w, a, &["cavalry"; 4]);
        add_squads(&mut w, b, &["spearman"; 4]);
        let id = open_field(&mut w, t, paris, a, b);
        run_battle(&mut w, t, id, 120);
        if w.combat.reports.last().unwrap().winner == Side::Defender {
            wins += 1;
        }
    }
    assert!(wins >= 3, "копейщики выиграли {wins} из 4 против конницы");
}

#[test]
fn squads_flee_at_four_and_surrender_at_zero() {
    let t = t();
    let (mut w, _, _, _, paris, a, b) = live_war();
    add_squads(&mut w, a, &["swordsman"; 3]);
    add_squads(&mut w, b, &["swordsman"; 3]);
    let id = open_field(&mut w, t, paris, a, b);
    w.advance(t, 100);
    let bt = w.armies.battles[&id].clone();
    let mut f = w.combat.fights.remove(&id).unwrap();
    let i = f
        .fighters
        .iter()
        .position(|x| x.src == Src::Squad(b, 0))
        .unwrap();
    let j = f
        .fighters
        .iter()
        .position(|x| x.src == Src::Squad(b, 1))
        .unwrap();
    // нетронутый отряд — 10
    assert_eq!(w.fighter_morale(t, &bt, &f, i), 10);
    // −60 % людей → loses −6 → 4: бежит
    f.fighters[i].men = 12;
    assert_eq!(w.fighter_morale(t, &bt, &f, i), 4);
    // −90 % людей и сдача соседа −2 (range: только своя армия) → 0: сдаётся
    f.fighters[j].men = 3;
    let now = w.armies.time_ms;
    f.mods.push(TimedMod {
        kind: MoraleKind::SurrenderFriend,
        side: Side::Defender,
        army: Some(b),
        value: -2,
        until_ms: now + 30_000,
    });
    assert_eq!(w.fighter_morale(t, &bt, &f, j), 0);
    f.next_ms = now;
    w.combat.fights.insert(id, f);
    w.advance(t, 100);
    let f = &w.combat.fights[&id];
    assert_eq!(f.fighters[i].state, FState::Fled);
    assert_eq!(f.fighters[j].state, FState::Surrendered);
    assert!(f.notes.iter().any(|(_, n)| matches!(
        n,
        Note::Fled {
            side: Side::Defender,
            ..
        }
    )));
    assert!(
        f.mods
            .iter()
            .any(|m| m.kind == MoraleKind::FleeFriend && m.side == Side::Defender)
    );
    assert!(
        f.mods
            .iter()
            .any(|m| m.kind == MoraleKind::FleeEnemy && m.side == Side::Attacker)
    );
    // сдавшийся отряд потерян, бежавший цел
    let army = w.armies.get(b).unwrap();
    assert_eq!(army.squads[1].men, 0);
    assert!(army.squads[0].men > 0);
}

#[test]
fn marshal_falls_when_guard_destroyed() {
    let t = t();
    let (mut w, _, fr, _, paris, a, b) = live_war();
    add_squads(&mut w, a, &["swordsman"; 9]);
    // у французского короля только гвардия: строя нет — бьют гвардию
    let king_fr = w.armies.get(b).unwrap().marshal.unwrap();
    let id = open_field(&mut w, t, paris, a, b);
    run_battle(&mut w, t, id, 120);
    let r = w.combat.reports.last().unwrap().clone();
    assert_eq!(r.winner, Side::Attacker);
    let (_, m, fate, king) = r.sides[1].marshals[0];
    assert_eq!(m, king_fr);
    assert!(king, "маршал Франции — король");
    assert_ne!(fate, Fate::Survives);
    // XP за короля — тому отряду, что добил гвардию
    assert!(r.sides[0].xp >= 9 * 300 + 1000);
    match fate {
        Fate::Captured => assert!(matches!(
            w.kingdoms[fr].court.get(king_fr).map(|k| k.task),
            Some(super::court::Task::Imprisoned { .. })
        )),
        _ => assert!(
            w.kingdoms[fr].court.get(king_fr).is_none(),
            "погибший король ушёл из двора"
        ),
    }
}

#[test]
fn retreat_costs_a_pursuit_round_and_loses_the_battle() {
    let t = t();
    let (mut w, _, _, _, paris, a, b) = live_war();
    add_squads(&mut w, a, &["swordsman"; 4]);
    add_squads(&mut w, b, &["swordsman"; 4]);
    let id = open_field(&mut w, t, paris, a, b);
    // до ближнего боя: 2 раунда сближения + 1 раунд
    for _ in 0..30 {
        w.advance(t, 100);
    }
    let before = w.armies.get(a).unwrap().men();
    w.battle_retreat(t, a).unwrap();
    // атакующий был один — бой проигран, армия цела и отходит
    assert!(!w.armies.battles.contains_key(&id));
    let r = w.combat.reports.last().unwrap().clone();
    assert_eq!(r.winner, Side::Defender);
    let army = w.armies.get(a).expect("армия ушла");
    assert!(army.in_battle().is_none());
    assert!(army.men() < before, "преследование: удар без ответа");
    // не в бою — `NoBattle`
    assert_eq!(w.battle_retreat(t, a), Err(ArmyError::NoBattle));
}

#[test]
fn reinforcements_join_the_battle() {
    let t = t();
    let (mut w, k, _, cap, paris, a, b) = live_war();
    add_squads(&mut w, a, &["swordsman"; 2]);
    add_squads(&mut w, b, &["swordsman"; 6]);
    w.kingdoms[k].treasury.gold = 100_000;
    let m = w.hire(t, k, super::tables::Profession::Marshal, 0).unwrap();
    let c = w.create_army(t, kt(), k, m, cap).unwrap();
    add_squads(&mut w, c, &["swordsman"; 4]);
    let id = open_field(&mut w, t, paris, a, b);
    w.advance(t, 100);
    assert_eq!(w.reinforcements_for(id, k), vec![c]);
    // дальше радиуса — нельзя
    w.combat.rules.reinforce_radius = 1;
    assert_eq!(w.battle_reinforce(t, id, c), Err(ArmyError::NoPath));
    w.combat.rules.reinforce_radius = 4000;
    // чужая армия — нельзя
    assert_eq!(w.battle_reinforce(t, id, b), Err(ArmyError::InBattle));
    w.battle_reinforce(t, id, c).unwrap();
    for _ in 0..600 {
        if w.armies
            .battles
            .get(&id)
            .is_none_or(|x| x.attackers.contains(&c))
        {
            break;
        }
        w.advance(t, 100);
    }
    let bt = w.armies.battles.get(&id).expect("бой идёт");
    assert_eq!(bt.attackers, vec![a, c]);
    w.advance(t, 1000);
    if let Some(f) = w.combat.fights.get(&id) {
        assert!(f.army(c).is_some_and(|x| x.side == Side::Attacker));
        assert!(f.fighters.iter().any(|x| x.src == Src::Squad(c, 0)));
    }
}

#[test]
fn town_assault_with_garrison_guard_and_towers() {
    let t = t();
    let (mut w, k, _, _, paris, a, b) = live_war();
    w.disband_army(b).unwrap();
    if !w.provinces[paris as usize - 1].town.has_id(t, "palisade") {
        w.provinces[paris as usize - 1]
            .town
            .complete(t, t.b("palisade"));
    }
    assert!(w.has_walls(t, paris));
    add_squads(&mut w, a, &["feudal knight"; 9]);
    let id = w
        .request_battle(t, BattleKind::TownAssault, paris, vec![a], vec![])
        .unwrap();
    w.advance(t, 100);
    let f = &w.combat.fights[&id];
    let garrison = f
        .fighters
        .iter()
        .filter(|x| matches!(x.src, Src::Garrison(..)))
        .count();
    let towers = f
        .fighters
        .iter()
        .filter(|x| matches!(x.src, Src::Tower(_)))
        .count();
    assert!(garrison > 0, "гарнизон Парижа в бою");
    assert!(f.fighters.iter().any(|x| x.src == Src::TownGuard));
    assert_eq!(towers, w.combat.rules.towers as usize);
    run_battle(&mut w, t, id, 200);
    let r = w.combat.reports.last().unwrap().clone();
    assert_eq!(r.kind, BattleKind::TownAssault);
    if r.winner == Side::Attacker {
        assert!(r.conquered);
        assert_eq!(w.provinces[paris as usize - 1].owner, Some(k));
        // штурм: 500 опыта каждому выжившему
        assert!(w.armies.get(a).unwrap().squads.iter().all(|s| s.xp >= 500));
        assert!(
            w.combat.army_mods[&a]
                .iter()
                .any(|m| m.kind == MoraleKind::CastleCaptured)
        );
    } else {
        assert!(!r.conquered);
    }
}

#[test]
fn starving_siege_ends_in_surrender() {
    let t = t();
    let (mut w, k, _, _, paris, a, b) = live_war();
    w.disband_army(b).unwrap();
    let town = &mut w.provinces[paris as usize - 1].town;
    if !town.has_id(t, "palisade") {
        town.complete(t, t.b("palisade"));
    }
    town.food = 2;
    add_squads(&mut w, a, &["swordsman"; 2]);
    let id = w
        .request_battle(t, BattleKind::Siege, paris, vec![a], vec![])
        .unwrap();
    let secs = run_battle(&mut w, t, id, 600);
    assert!(secs < 600, "осада не кончилась");
    let r = w.combat.reports.last().unwrap().clone();
    assert_eq!((r.kind, r.winner), (BattleKind::Siege, Side::Attacker));
    assert!(r.conquered);
    assert_eq!(w.provinces[paris as usize - 1].owner, Some(k));
    // осада: 200 опыта каждому отряду осаждающих
    assert!(w.armies.get(a).unwrap().squads.iter().all(|s| s.xp == 200));
}

#[test]
fn assault_from_starving_siege_breaks_defender_morale() {
    let t = t();
    // осада до голода, затем штурм; `starving_worst` — hunger −6 (иначе −4)
    let run = |worst: bool| {
        let (mut w, k, _, _, paris, a, b) = live_war();
        w.combat.rules.starving_worst = worst;
        w.disband_army(b).unwrap();
        let town = &mut w.provinces[paris as usize - 1].town;
        if !town.has_id(t, "palisade") {
            town.complete(t, t.b("palisade"));
        }
        town.food = 1;
        // силы почти равны (гвардия + отряд против отряда гарнизона и стражи): outnumber не мешает
        add_squads(&mut w, a, &["swordsman"]);
        let g = &mut w.armies.garrisons[paris as usize - 1].squads;
        g.clear();
        g.push(Squad::full(&t.army, t.army.u("swordsman")));
        let id = w
            .request_battle(t, BattleKind::Siege, paris, vec![a], vec![])
            .unwrap();
        for _ in 0..600 {
            if w.armies.battles[&id]
                .siege
                .as_ref()
                .is_some_and(|s| s.starving)
            {
                break;
            }
            w.advance(t, 100);
        }
        w.advance(t, 100);
        assert!(
            w.combat.fights[&id].starving,
            "вторая фаза осады завела бой"
        );
        w.assault_siege(t, id).unwrap();
        assert_eq!(w.armies.battles[&id].kind, BattleKind::TownAssault);
        assert_eq!(w.assault_siege(t, id), Err(ArmyError::NothingToDo));
        w.advance(t, 100);
        (w, k, paris, id)
    };
    // −6: голодный гарнизон на 4 — бежит в первом же раунде, город взят
    let (w, k, paris, id) = run(true);
    assert!(!w.armies.battles.contains_key(&id));
    let r = w.combat.reports.last().unwrap();
    assert_eq!(
        (r.kind, r.winner),
        (BattleKind::TownAssault, Side::Attacker)
    );
    assert!(r.conquered && r.sides[1].fled > 0);
    assert_eq!(w.provinces[paris as usize - 1].owner, Some(k));
    // −4: гарнизон на 6 держится
    let (w, _, _, id) = run(false);
    let f = &w.combat.fights[&id];
    let g: Vec<_> = f
        .fighters
        .iter()
        .filter(|x| matches!(x.src, Src::Garrison(..)))
        .collect();
    assert!(!g.is_empty());
    assert!(
        g.iter()
            .all(|x| x.state == FState::Fighting && x.morale == 6)
    );
}

// ---------------------------------------------------------------------------------------------
// детерминизм, сохранение, флаг
// ---------------------------------------------------------------------------------------------

#[test]
fn battle_is_deterministic_and_survives_save() {
    let t = t();
    let mk = || {
        let (mut w, _, _, _, paris, a, b) = live_war();
        add_squads(&mut w, a, &["swordsman", "spearman", "archer", "cavalry"]);
        add_squads(&mut w, b, &["swordsman", "spearman", "archer", "cavalry"]);
        let id = open_field(&mut w, t, paris, a, b);
        (w, id)
    };
    let (mut w1, id) = mk();
    let (mut w2, _) = mk();
    for _ in 0..40 {
        w1.advance(t, 100);
        w2.advance(t, 100);
    }
    assert_eq!(w1.combat, w2.combat);
    // сохранение посреди боя
    let json = SaveGame::capture(&w1, "q15", false).to_json();
    let back = SaveGame::from_json(&json).unwrap();
    assert_eq!(back.world.combat, w1.combat);
    let mut w3 = back.world;
    w3.set_army_map(w1.army_map().clone());
    run_battle(&mut w1, t, id, 120);
    run_battle(&mut w3, t, id, 120);
    assert_eq!(w1.combat.reports, w3.combat.reports);
    assert_eq!(w1.armies.armies, w3.armies.armies);
    // старое сохранение без поля `combat` грузится с правилами по умолчанию
    let mut v: serde_json::Value = serde_json::from_str(&json).unwrap();
    v["world"].as_object_mut().unwrap().remove("combat");
    let old = SaveGame::from_json(&v.to_string()).unwrap();
    assert!(old.world.combat.rules.live && old.world.combat.fights.is_empty());
}

#[test]
fn rebels_and_ranged_support() {
    let t = t();
    let (mut w, k, _, cap, _, a, _) = live_war();
    add_squads(&mut w, a, &["archer"; 3]);
    add_squads(&mut w, a, &["swordsman"; 3]);
    let r = w
        .spawn_rebel_army(
            t,
            cap,
            3,
            super::army::RebelTag {
                against: k,
                loyalist: false,
                famous: false,
                patron: None,
            },
        )
        .unwrap();
    let id = w
        .request_battle(t, BattleKind::OpenField, cap, vec![a], vec![r])
        .unwrap();
    // сближение: бьют только стрелки
    w.advance(t, 100);
    w.advance(t, 1000);
    let f = &w.combat.fights[&id];
    assert!(f.round >= 1 && f.round < 3);
    let archers_kills: u32 = f
        .fighters
        .iter()
        .filter(|x| x.side == Side::Attacker && t.battle.unit(x.unit).ranged)
        .map(|x| x.kills)
        .sum();
    let melee_kills: u32 = f
        .fighters
        .iter()
        .filter(|x| x.side == Side::Attacker && !t.battle.unit(x.unit).ranged)
        .map(|x| x.kills)
        .sum();
    assert_eq!(melee_kills, 0, "до ближнего боя рукопашные не бьют");
    assert!(archers_kills > 0, "стрелки бьют на сближении");
    run_battle(&mut w, t, id, 120);
    let rep = w.combat.reports.last().unwrap().clone();
    assert!(rep.sides[1].rebels);
    assert_eq!(rep.winner, Side::Attacker);
}
