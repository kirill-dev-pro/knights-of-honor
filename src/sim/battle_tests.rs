//! Тесты авторасчёта боя (Q15): таблицы `bonuses.ini` / `morale.in2` / `morale.csv` / `econst Experience*`,
//! формула убийства exe, живой бой на `SimWorld` (раунды, мораль, бегство и сдача, гибель маршала, опыт,
//! подкрепления и отступление, штурм с гарнизоном и башнями, сдача осаждённого города голодом), детерминизм
//! и сохранение.

use super::army::{
    ArmyEvent, ArmyId, ArmyState, BattleId, BattleKind, Fate, Side, Squad, Terrain, Weather,
};
use super::army_tests::{add_squads, army_events, kt, war_line};
use super::army_world::ArmyError;
use super::battle::{
    ArmyMod, Density, FState, FormKind, Formation, LeadChoice, MoraleKind, Note, ROUT_MS, Src,
    TimedMod, charge_pct, kill_eff, level_chance,
};
use super::save::SaveGame;
use super::tables::{Profession, SimTables};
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
fn equal_armies_fight_half_a_minute() {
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
    // 20 с сближения без потерь (`x:6926f0`), дальше рубка по одному отряду
    assert!((25..=60).contains(&secs), "равный бой длился {secs} с");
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
    let now = w.armies.time_ms;
    f.fighters[i].men = 12;
    f.fighters[i].losses.push((now, 18));
    assert_eq!(w.fighter_morale(t, &bt, &f, i), 4);
    // −90 % людей и сдача соседа −2 (range: только своя армия) → 0: сдаётся
    f.fighters[j].men = 3;
    f.fighters[j].losses.push((now, 27));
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
    assert_eq!(f.fighters[i].state, FState::Fighting, "с поля не ушёл");
    assert!(f.fighters[i].routed());
    assert_eq!(f.fighters[i].rout_until, w.armies.time_ms + ROUT_MS);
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
fn retreat_is_not_pursued_and_loses_the_battle() {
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
    // стоит, пока бой не закроется (Q36)
    for _ in 0..11 {
        w.advance(t, 100);
    }
    // атакующий был один — бой проигран, армия цела и отходит
    assert!(!w.armies.battles.contains_key(&id));
    let r = w.combat.reports.last().unwrap().clone();
    assert_eq!(r.winner, Side::Defender);
    let army = w.armies.get(a).expect("армия ушла");
    assert!(army.in_battle().is_none());
    assert_eq!(army.men(), before, "вдогонку не бьют");
    assert!(army.is_fleeing());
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
    {
        let c = w.armies.armies.get_mut(&c).unwrap();
        c.in_town = false;
        c.pos[0] += 70 * crate::sim::army::MPX;
    }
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
    let guard = w.guard_squads(t, paris);
    w.armies.garrisons[paris as usize - 1].squads =
        vec![Squad::full(&t.army, t.army.u("swordsman"))];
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
    let watch = f.fighters.iter().filter(|x| x.src == Src::TownGuard);
    assert!(guard >= 2 && watch.count() == guard, "стража — отрядами");
    // Q17: башни штурма — по постройкам замка (`BUILDING_TOWERS`, exe-notes §17)
    assert_eq!(towers, w.fortification(t, paris).towers.len());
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
    // осада до голода, затем штурм: голод в штурме −4 (−6 — лишь пока идёт осада, `x:5639d0`)
    let (mut w, k, paris, id) = {
        let (mut w, k, _, _, paris, a, b) = live_war();
        w.disband_army(b).unwrap();
        let town = &mut w.provinces[paris as usize - 1].town;
        if !town.has_id(t, "palisade") {
            town.complete(t, t.b("palisade"));
        }
        town.food = 1;
        // силы почти равны (гвардия + отряды против отряда гарнизона и стражи): outnumber не мешает
        let guard = w.guard_squads(t, paris);
        add_squads(&mut w, a, &vec!["swordsman"; guard]);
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
    // гарнизон на 6: в строю, но держится хуже — город взят
    let f = &w.combat.fights[&id];
    let mut g = (f.fighters.iter()).filter(|x| matches!(x.src, Src::Garrison(..)));
    assert!(g.clone().count() > 0);
    assert!(g.all(|x| x.state == FState::Fighting && !x.routed() && x.morale == 6));
    let secs = run_battle(&mut w, t, id, 300);
    assert!(secs < 300, "{secs}");
    let r = w.combat.reports.last().unwrap();
    assert_eq!(
        (r.kind, r.winner),
        (BattleKind::TownAssault, Side::Attacker)
    );
    assert!(r.conquered);
    assert_eq!(w.provinces[paris as usize - 1].owner, Some(k));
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
    // сближение: с 10-й секунды бьют только стрелки, врукопашную — с 20-й
    w.advance(t, 100);
    for _ in 0..9 {
        w.advance(t, 1000);
    }
    let f = &w.combat.fights[&id];
    assert!(
        f.fighters.iter().all(|x| x.men == x.men0),
        "первые 10 с потерь нет"
    );
    for _ in 0..8 {
        w.advance(t, 1000);
    }
    let f = &w.combat.fights[&id];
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

// ---------------------------------------------------------------------------------------------
// боевой вид (Q16): построения, местность, ночь и погода, развёртывание
// ---------------------------------------------------------------------------------------------

/// Бой в поле с заданными отрядами сторон (по отряду на сторону) — для проверок построений.
fn field_pair(
    w: &mut SimWorld,
    t: &SimTables,
    cap: ProvinceId,
    a: ArmyId,
    b: ArmyId,
    ua: &str,
    ub: &str,
) -> BattleId {
    let at = &t.army;
    // предыдущий бой на этих армиях закрыт: иначе его раунды пишут потери поверх
    for old in w.armies.battles.keys().copied().collect::<Vec<_>>() {
        w.armies.battles.remove(&old);
        w.combat.fights.remove(&old);
        w.combat.joining.retain(|j| j.1 != old);
    }
    for army in [a, b] {
        if let Some(x) = w.armies.armies.get_mut(&army) {
            x.state = ArmyState::Idle;
        }
    }
    for (id, u) in [(a, ua), (b, ub)] {
        let army = w.armies.armies.get_mut(&id).unwrap();
        army.squads = vec![Squad::full(at, at.u(u))];
    }
    w.combat.rules.live = true;
    open_field(w, t, cap, a, b)
}

/// Построение бойца `i` (по индексу в раунде боя).
fn form(w: &mut SimWorld, id: BattleId, i: usize, f: Formation) {
    w.combat.fights.get_mut(&id).unwrap().fighters[i].formation = f;
}

#[test]
fn formations_change_strike_chance() {
    let (mut w, _, _, cap, _, a, b) = war_line();
    let t = t();
    // атакующая конница против защищающихся мечников
    let id = field_pair(&mut w, t, cap, a, b, "cavalry", "swordsman");
    let _ = &mut w;
    w.advance(t, 100);
    let (by, at) = (1, 3); // гвардия сторон — бойцы 0 и 2
    let s = |ranged: bool| super::battle_world::Strike {
        by,
        at,
        ranged,
        rank_pct: 100,
    };
    let mut plain = w.armies.battles[&id].clone();
    // небо и погода — управляемые: сравнения идут по чистому бою
    plain.night = false;
    plain.weather = Weather::Clear;
    let chance = |w: &SimWorld,
                  b: &super::army::Battle,
                  fa: Formation,
                  ft: Formation,
                  charge: Option<i64>| {
        let mut w = w.clone();
        form(&mut w, id, by, fa);
        form(&mut w, id, at, ft);
        let f = w.combat.fights[&id].clone();
        w.strike_chance(t, b, &f, &s(false), charge)
    };
    let lin = Formation::default();
    let sq = Formation {
        kind: FormKind::Square,
        ..Default::default()
    };
    let wedge = Formation {
        kind: FormKind::Wedge,
        ..Default::default()
    };
    // Square против конницы: натиск мечников гасится (SQUARE_CAV)
    let line = chance(&w, &plain, lin, lin, None);
    let square = chance(&w, &plain, lin, sq, None);
    assert!(square < line, "квадрат гасит конницу: {line} → {square}");
    // Square защищает фланги: удар по квадрту не получает фланговый бонус цели... (rank — в
    // plan_strikes); здесь — сам квадрат
    let wedge_c = chance(&w, &plain, wedge, lin, Some(500));
    let line_c = chance(&w, &plain, lin, lin, Some(500));
    assert!(
        wedge_c > line_c,
        "клин получает натиск: {line_c} → {wedge_c}"
    );
    // плотность: часто строже в ближнему бою
    let narrow = Formation {
        density: Density::Narrow,
        ..Default::default()
    };
    let wide = Formation {
        density: Density::Wide,
        ..Default::default()
    };
    let n = chance(&w, &plain, narrow, lin, None);
    let d = chance(&w, &plain, wide, lin, None);
    assert!(n > line && d < line, "плотность: {d} < {line} < {n}");
    // стрелы: по частой цели попадают лучше
    let ranged_of = |w: &SimWorld, b: &super::army::Battle, ft: Formation| {
        let mut w = w.clone();
        w.combat.fights.get_mut(&id).unwrap().fighters[by].unit = t.army.u("archer");
        form(&mut w, id, at, ft);
        let f = w.combat.fights[&id].clone();
        w.strike_chance(t, b, &f, &s(true), None)
    };
    let ra = ranged_of(&w, &plain, lin);
    let rn = ranged_of(&w, &plain, narrow);
    let rw = ranged_of(&w, &plain, wide);
    assert!(rn > ra && rw < ra, "плотность и стрелы: {rw} < {ra} < {rn}");
    // лес губителен для конницы (FOREST_MOUNTED)
    let mut forest = plain.clone();
    forest.terrain = Terrain::Forest;
    let ff = chance(&w, &forest, lin, lin, None);
    assert!(ff < line, "конница в лесу: {line} → {ff}");
    // ночь и погода режут стрьбу и ближний бой (NIGHT_*, WEATHER_RANGED)
    let mut night = plain.clone();
    night.night = true;
    let nm = chance(&w, &night, lin, lin, None);
    assert!(nm < line, "ночью ближний бой: {line} → {nm}");
    let nr = ranged_of(&w, &night, lin);
    assert!(nr < ra, "ночью стрелы: {ra} → {nr}");
    let mut wet = plain.clone();
    wet.weather = Weather::Rain;
    let wr = ranged_of(&w, &wet, lin);
    assert!(wr < ra, "дождь режет стрьбу: {ra} → {wr}");
    // шеренги копий бьют лучше (LINE_SPEAR)
    let sp = plain.clone();
    let spear_of = |kind: FormKind| {
        let mut w = w.clone();
        w.combat.fights.get_mut(&id).unwrap().fighters[by].unit = t.army.u("spearman");
        form(
            &mut w,
            id,
            by,
            Formation {
                kind,
                ..Default::default()
            },
        );
        let f = w.combat.fights[&id].clone();
        w.strike_chance(t, &sp, &f, &s(false), None)
    };
    let sl = spear_of(FormKind::Line);
    let ss = spear_of(FormKind::Square);
    assert!(sl > ss, "шеренги копий: {ss} → {sl}");
}

#[test]
fn wedge_breaks_morale_and_decays() {
    let (mut w, _, _, cap, _, a, b) = war_line();
    w.combat.rules.map_rules = false; // раунды Q16 с построениями
    let t = t();
    let id = field_pair(&mut w, t, cap, a, b, "cavalry", "swordsman");
    w.advance(t, 100);
    form(
        &mut w,
        id,
        1,
        Formation {
            kind: FormKind::Wedge,
            ..Default::default()
        },
    );
    // мораль цели до и после слома
    let b0 = w.armies.battles[&id].clone();
    let before = {
        let f = w.combat.fights[&id].clone();
        w.fighter_morale(t, &b0, &f, 3)
    };
    w.advance(t, 2100);
    let f = &w.combat.fights[&id];
    assert!(f.fighters[3].shock < 0, "клин сломал мораль");
    let after = w.fighter_morale(t, &b0, f, 3);
    assert!(after < before, "слом морали: {before} → {after}");
    // за раунд без ударов слом восстанавливается на 1
    w.combat.fights.get_mut(&id).unwrap().fighters[3].shock = -2;
    w.combat.fights.get_mut(&id).unwrap().fighters[1].men = 0;
    w.advance(t, 1000);
    let f = &w.combat.fights[&id];
    assert_eq!(f.fighters[3].shock, -1, "слом восстанавливается");
}

/// Боец `i` только что потерял `n` человек.
fn lose(w: &mut SimWorld, id: BattleId, i: usize, n: u32) {
    let now = w.armies.time_ms;
    let x = &mut w.combat.fights.get_mut(&id).unwrap().fighters[i];
    x.men -= n;
    x.losses.push((now, n));
}

/// Мораль автобоя по `x:691650` и `x:5639d0`: сумма без потолка, потери — лишь за последние 30 с против полного
/// отряда, перевес — плавно по полным отрядам, вождь в строю сам ничего не добавляет.
#[test]
fn round_morale_is_the_one_of_the_exe() {
    let (mut w, _, _, cap, _, a, b) = war_line();
    let t = t();
    let id = field_pair(&mut w, t, cap, a, b, "swordsman", "swordsman");
    w.advance(t, 100);
    let b0 = w.armies.battles[&id].clone();
    let m = |w: &SimWorld| w.fighter_morale(t, &b0, &w.combat.fights[&id], 3);
    assert_eq!(m(&w), 10, "маршал в строю, база 10");
    // шесть пунктов сверху: 16 — запас поверх 10
    w.combat.army_mods.entry(b).or_default().push(ArmyMod {
        kind: MoraleKind::BattleWon,
        value: 6,
        until_ms: u64::MAX,
    });
    let now = w.armies.time_ms;
    let x = |w: &mut SimWorld, at: u64| {
        w.combat.fights.get_mut(&id).unwrap().fighters[3].losses = vec![(at, 27)];
    };
    x(&mut w, now);
    assert_eq!(m(&w), 7, "16 − 9, а не 10 − 9");
    w.armies.time_ms = now + 30_000;
    assert_eq!(m(&w), 10, "через 30 с потери забыты");
}

#[test]
fn stand_ground_holds_when_morale_low() {
    let (mut w, _, _, cap, _, a, b) = war_line();
    let t = t();
    // бегство при морали ≤ 4: потери двух третей роняют мораль до порога
    let id = field_pair(&mut w, t, cap, a, b, "swordsman", "swordsman");
    w.advance(t, 100);
    lose(&mut w, id, 3, 20);
    w.advance(t, 1000);
    let f = &w.combat.fights[&id];
    assert!(
        f.fighters[3].morale <= 4,
        "мораль упала: {}",
        f.fighters[3].morale
    );
    assert!(f.fighters[3].routed(), "отряд бежит");
    // «Стоять насмерть» (G): тот же отряд стоит
    let id2 = field_pair(&mut w, t, cap, a, b, "swordsman", "swordsman");
    w.advance(t, 100);
    lose(&mut w, id2, 3, 20);
    form(
        &mut w,
        id2,
        3,
        Formation {
            stand_ground: true,
            ..Default::default()
        },
    );
    w.advance(t, 1000);
    let f = &w.combat.fights[&id2];
    assert!(!f.fighters[3].routed(), "стоит насмерть");
}

/// Бегство по морали временное (`x:69c3e0`, `x:5768e0`, `x:6926f0`, `x:691f00`): бежавший не бьёт, но остаётся
/// целью и держит сторону в бою; удар врукопашную возвращает его раньше минуты.
#[test]
fn rout_is_temporary() {
    let (mut w, _, _, cap, _, a, b) = war_line();
    let t = t();
    let id = field_pair(&mut w, t, cap, a, b, "swordsman", "swordsman");
    w.advance(t, 100);
    // гвардию — прочь: бьются отряды 1 и 3
    let fight = |w: &SimWorld| w.combat.fights[&id].clone();
    {
        let f = w.combat.fights.get_mut(&id).unwrap();
        f.round = 10;
        f.fighters[0].men = 1;
        f.fighters[2].men = 1;
        f.fighters[0].state = FState::Left;
        f.fighters[2].state = FState::Left;
        f.fighters[3].rout_until = w.armies.time_ms + ROUT_MS;
    }
    let b_ = w.armies.battles[&id].clone();
    let plan = w.plan_strikes(t, &b_, &fight(&w));
    assert_eq!(plan.len(), 1, "бьёт один");
    assert_eq!((plan[0].by, plan[0].at), (1, 3), "бежавший — цель");
    // стрела бегства не снимает, удар врукопашную — снимает, даже если никого не убил
    let now = w.armies.time_ms;
    for (ranged, left) in [(true, ROUT_MS), (false, 0)] {
        let mut f = fight(&w);
        let mut s = plan[0];
        s.ranged = ranged;
        w.resolve_strikes(t, &b_, &mut f, &[s], 1);
        assert_eq!(f.fighters[3].rout_until, now + left);
        assert_eq!(w.plan_strikes(t, &b_, &f).len(), 2 - ranged as usize);
    }
    // никто не бьёт — сторона беглецов не разбита, через минуту они снова в строю
    w.combat.fights.get_mut(&id).unwrap().fighters[1].rout_until = now + 2 * ROUT_MS;
    w.advance(t, ROUT_MS - 2_000);
    let f = fight(&w);
    assert!(f.fighters[3].routed());
    assert_eq!(f.fighters[3].men, f.fighters[3].men0);
    w.advance(t, 5_000);
    let f = fight(&w);
    assert!(!f.fighters[3].routed());
    assert!(f.fighters[1].men < f.fighters[1].men0, "снова бьёт");
}

/// `enemy_teritory`: на земле врага мораль ниже на уровень цитадели от нуля (0…3); своим — нет.
#[test]
fn enemy_citadel_lowers_morale() {
    let (mut w, us, foe, _, paris, a, b) = war_line();
    let t = t();
    let id = field_pair(&mut w, t, paris, a, b, "swordsman", "swordsman");
    w.advance(t, 100);
    assert_eq!(w.province(paris).unwrap().owner, Some(foe));
    let mut at = |level: u32, war: bool| {
        w.province_mut(paris).unwrap().town.level = level;
        let pair = (us.min(foe), us.max(foe));
        if war {
            w.wars.insert(pair);
        } else {
            w.wars.remove(&pair);
        }
        let (b, f) = (&w.armies.battles[&id], &w.combat.fights[&id]);
        [1, 3].map(|i| w.morale_standing(t, b, f, i))
    };
    let [us0, foe0] = at(1, true);
    for (level, less) in [(3, 0), (4, 1), (9, 2), (12, 3)] {
        assert_eq!(at(level, true), [us0 - less, foe0], "город {level}");
    }
    assert_eq!(at(12, false), [us0, foe0], "без войны — просто чужая земля");
    // маршал без отрядов — ещё −8, и только на земле врага; рыцарь иного дела — нет
    let marshal = w.armies.armies[&a].marshal.unwrap();
    let guard = |w: &SimWorld| {
        let (b, f) = (&w.armies.battles[&id], &w.combat.fights[&id]);
        let i = f
            .fighters
            .iter()
            .position(|x| x.src == Src::Guard(a))
            .unwrap();
        w.morale_standing(t, b, f, i)
    };
    let home = guard(&w);
    let squads = std::mem::take(&mut w.armies.armies.get_mut(&a).unwrap().squads);
    w.kingdoms[us].court.get_mut(marshal).unwrap().profession = Profession::Marshal;
    assert_eq!(guard(&w), home);
    w.wars.insert((us.min(foe), us.max(foe)));
    assert_eq!(guard(&w), home - 3 - 8);
    w.kingdoms[us].court.get_mut(marshal).unwrap().profession = Profession::Merchant;
    assert_eq!(guard(&w), home - 3);
    w.kingdoms[us].court.get_mut(marshal).unwrap().profession = Profession::Marshal;
    w.armies.armies.get_mut(&a).unwrap().squads = squads;
    assert_eq!(guard(&w), home - 3);
}

/// Великая держава ИИ держит удар лучше и в бою карты; игрок в пятёрке места не занимает.
#[test]
fn great_nation_defends_in_rounds() {
    let (mut w, us, foe, cap, _, a, b) = war_line();
    let t = t();
    w.player = Some(us);
    let id = field_pair(&mut w, t, cap, a, b, "swordsman", "swordsman");
    w.advance(t, 100);
    let bonus = w.ai_difficulty(t).great_nation_defence_bonus;
    assert!(bonus > 0);
    // четверо ИИ и игрок сильнее: противник пятый среди ИИ — ещё великий
    let n = w.kingdoms.len();
    let others: Vec<usize> = (0..n).filter(|&k| k != foe && w.is_ai(k)).collect();
    let rank = |w: &mut SimWorld, stronger: usize| {
        let r = &mut w.diplomacy.power.ratings;
        *r = vec![0; n];
        r[us] = 9_000;
        r[foe] = 100;
        for &k in &others[..stronger] {
            r[k] = 1_000;
        }
    };
    let hit = |w: &SimWorld, by, at| {
        let s = super::battle_world::Strike {
            by,
            at,
            ranged: false,
            rank_pct: 100,
        };
        w.strike_chance(t, &w.armies.battles[&id], &w.combat.fights[&id], &s, None)
    };
    rank(&mut w, 5);
    let (plain, back) = (hit(&w, 1, 3), hit(&w, 3, 1));
    rank(&mut w, 4);
    let (b_, near) = (w.armies.battles[&id].clone(), hit(&w, 1, 3));
    assert_eq!(w.side_guard_pct(t, &b_, Side::Defender), bonus);
    assert_eq!(w.side_guard_pct(t, &b_, Side::Attacker), 0, "игрок — нет");
    assert!(
        (near * (100 + bonus) / 100 - plain).abs() <= 3,
        "{near} из {plain}"
    );
    assert_eq!(hit(&w, 3, 1), back);
}

#[test]
fn hold_fire_stops_arrows() {
    let (mut w, _, _, cap, _, a, b) = war_line();
    w.combat.rules.map_rules = false; // раунды Q16 с построениями
    let t = t();
    // сближение: бьют только стрелки — залпы атакующих лучников
    let id = field_pair(&mut w, t, cap, a, b, "archer", "swordsman");
    w.advance(t, 100);
    w.advance(t, 1000);
    let f = &w.combat.fights[&id];
    assert!(
        f.fighters[3].men < f.fighters[3].men0,
        "стрелы ложатся на врага"
    );
    let id2 = field_pair(&mut w, t, cap, a, b, "archer", "swordsman");
    w.advance(t, 100);
    let m = w.combat.fights[&id2].fighters[3].men;
    form(
        &mut w,
        id2,
        1,
        Formation {
            hold_fire: true,
            ..Default::default()
        },
    );
    // один раунд сближения: залпов нет (ближний бой пойдёт со второго раунда)
    w.advance(t, 1000);
    let f = &w.combat.fights[&id2];
    assert_eq!(f.fighters[3].men, m, "не стреляют");
}

#[test]
fn lead_scroll_deploys_and_saves() {
    let (mut w, _, _, cap, _, a, b) = war_line();
    let t = t();
    let id = field_pair(&mut w, t, cap, a, b, "swordsman", "swordsman");
    // «Наблюдать»: раунды идут сразу
    w.battle_lead(id, LeadChoice::Watch);
    w.advance(t, 1000);
    assert!(w.combat.fights[&id].round > 0);
    assert!(w.combat.fights[&id].deployed);
    // «Веду сам»: развёртывание держит раунды, `fight_deploy` начинает бой
    let id2 = field_pair(&mut w, t, cap, a, b, "swordsman", "swordsman");
    w.battle_lead(id2, LeadChoice::Lead);
    w.advance(t, 100);
    assert!(
        !w.combat.fights[&id2].deployed,
        "свиток держит развёртывание"
    );
    w.advance(t, 5000);
    assert_eq!(w.combat.fights[&id2].round, 0, "развёртывание держит бой");
    w.fight_deploy(id2);
    w.advance(t, 2000);
    assert!(
        w.combat.fights[&id2].round > 0,
        "после развёртывания раунды идут"
    );
    // выбор и построение переживают сохранение
    form(
        &mut w,
        id2,
        1,
        Formation {
            kind: FormKind::Wedge,
            hold_fire: true,
            ..Default::default()
        },
    );
    let json = SaveGame::capture(&w, "q16", false).to_json();
    let mut w2 = SaveGame::from_json(&json).unwrap().world;
    w2.set_army_map(w.army_map().clone());
    assert_eq!(w2.combat.lead[&id2], LeadChoice::Lead);
    assert_eq!(w2.combat.fights[&id2].round, w.combat.fights[&id2].round);
    let f2 = &w2.combat.fights[&id2];
    assert_eq!(f2.fighters[1].formation.kind, FormKind::Wedge);
    assert!(f2.fighters[1].formation.hold_fire);
    // построение меняется из боевого вида
    w2.battle_formation(id2, 1).unwrap().density = Density::Narrow;
    assert_eq!(
        w2.combat.fights[&id2].fighters[1].formation.density,
        Density::Narrow
    );
}

#[test]
fn night_and_weather_roll_per_battle() {
    let t = t();
    let (mut w, _, _, cap, _, a, b) = war_line();
    w.combat.rules.live = true;
    let mut rolls: Vec<(bool, Weather)> = Vec::new();
    for _ in 0..24 {
        let id = open_field(&mut w, t, cap, a, b);
        let bt = &w.armies.battles[&id];
        rolls.push((bt.night, bt.weather));
        w.combat.fights.remove(&id);
        w.armies.battles.remove(&id);
        for army in [a, b] {
            if let Some(x) = w.armies.armies.get_mut(&army) {
                x.state = ArmyState::Idle;
            }
        }
    }
    let nights = rolls.iter().filter(|&&(n, _)| n).count();
    let rains = rolls.iter().filter(|&&(_, wt)| wt == Weather::Rain).count();
    assert!(nights > 0, "ночные бои встречаются: {nights} из 24");
    assert!(rains > 0, "дожди встречаются: {rains} из 24");
    // детерминизм: то же зерно — те же броски ночи и погоды
    let (mut w2, _, _, cap2, _, a2, b2) = war_line();
    w2.combat.rules.live = true;
    let id = open_field(&mut w2, t, cap2, a2, b2);
    let bt = &w2.armies.battles[&id];
    assert_eq!((bt.night, bt.weather), rolls[0]);
}

// ---------------------------------------------------------------------------------------------
// бой с мятежниками: сторона и исход (табличка «Победа» / «Поражение» и «Победил:»)
// ---------------------------------------------------------------------------------------------

/// Мятежники против Англии `k` у её столицы (в пользу Англии или нет — по числу отрядов).
fn rebels_vs(w: &mut SimWorld, t: &SimTables, k: usize, cap: ProvinceId, squads: u32) -> ArmyId {
    w.spawn_rebel_army(
        t,
        cap,
        squads,
        super::army::RebelTag {
            against: k,
            loyalist: false,
            famous: false,
            patron: None,
        },
    )
    .unwrap()
}

/// Сторона отчёта, которую табличка считает стороной игрока (как `battle_ui::report_lines`).
fn player_side(r: &super::battle::BattleReport, k: usize) -> Option<usize> {
    [0, 1].into_iter().find(|&i| r.sides[i].kingdom == Some(k))
}

#[test]
fn rebels_attack_side_has_no_kingdom_and_player_wins() {
    let t = t();
    let (mut w, k, _, cap, _, a, _) = live_war();
    w.player = Some(k);
    add_squads(&mut w, a, &["feudal knight"; 6]);
    let r = rebels_vs(&mut w, t, k, cap, 1);
    let id = w
        .request_battle(t, BattleKind::OpenField, cap, vec![r], vec![a])
        .unwrap();
    let b = &w.armies.battles[&id];
    assert_eq!(b.attacker_kingdom, None, "мятежники — сторона без державы");
    assert_eq!(b.defender_kingdom, Some(k));
    // подкрепление игрока встаёт к своей армии, а не к мятежникам (`rebel.against` больше не
    // делает сторону мятежников английской)
    w.kingdoms[k].treasury.gold = 100_000;
    let m = w.hire(t, k, super::tables::Profession::Marshal, 0).unwrap();
    let c = w.create_army(t, kt(), k, m, cap).unwrap();
    assert_eq!(w.battle_side_for(id, c), Some(Side::Defender));
    run_battle(&mut w, t, id, 200);
    let rep = w.combat.reports.last().unwrap().clone();
    assert_eq!(rep.battle, id);
    assert!(rep.sides[0].rebels && rep.sides[0].kingdom.is_none());
    assert_eq!(rep.winner, Side::Defender, "рыцари разбили мятежников");
    // табличка и «Победил:» сходятся: сторона игрока — победитель, и это сторона Англии
    let mine = player_side(&rep, k).expect("сторона игрока в отчёте");
    assert_eq!(mine, super::battle::side_index(rep.winner));
    assert_eq!(rep.sides[mine].kingdom, Some(k));
}

#[test]
fn rebels_beat_player_army_report_says_rebels_won() {
    let t = t();
    let (mut w, k, _, cap, _, a, _) = live_war();
    w.player = Some(k);
    let r = rebels_vs(&mut w, t, k, cap, 9);
    add_squads(&mut w, r, &["feudal knight"; 9]);
    let id = w
        .request_battle(t, BattleKind::OpenField, cap, vec![r], vec![a])
        .unwrap();
    run_battle(&mut w, t, id, 300);
    let rep = w.combat.reports.last().unwrap().clone();
    assert_eq!(rep.battle, id);
    assert_eq!(rep.winner, Side::Attacker, "мятежники разбили армию");
    // «Победил:» — мятежники (сторона без державы), табличка игрока — «Поражение»
    let win = &rep.sides[super::battle::side_index(rep.winner)];
    assert!(win.rebels && win.kingdom.is_none());
    let mine = player_side(&rep, k).expect("сторона игрока в отчёте");
    assert_ne!(mine, super::battle::side_index(rep.winner));
    // игрок напал сам и проиграл: та же картина с другой стороны
    let (mut w, k, _, cap, _, a, _) = live_war();
    w.player = Some(k);
    let r = rebels_vs(&mut w, t, k, cap, 9);
    add_squads(&mut w, r, &["feudal knight"; 9]);
    let id = w
        .request_battle(t, BattleKind::OpenField, cap, vec![a], vec![r])
        .unwrap();
    assert_eq!(w.armies.battles[&id].defender_kingdom, None);
    run_battle(&mut w, t, id, 300);
    let rep = w.combat.reports.last().unwrap().clone();
    assert_eq!(rep.winner, Side::Defender);
    assert_eq!(player_side(&rep, k), Some(0));
    assert!(rep.sides[1].rebels && rep.sides[1].kingdom.is_none());
}

#[test]
fn rebels_without_their_first_squad_lose_the_rounds() {
    // `x:57b2f0`: армия без маршала проиграла, когда перебит первый отряд; остальные уходят живыми
    let t = t();
    // (чей отряд перебит, его номер, кончился ли бой): у армии с маршалом голова — гвардия
    for (rebels, i, over) in [(true, 0, true), (true, 1, false), (false, 0, false)] {
        let (mut w, k, _, cap, _, a, _) = live_war();
        add_squads(&mut w, a, &["feudal knight"; 6]);
        let r = rebels_vs(&mut w, t, k, cap, 6);
        let id = w
            .request_battle(t, BattleKind::OpenField, cap, vec![r], vec![a])
            .unwrap();
        run_battle(&mut w, t, id, 2);
        let f = w.combat.fights.get_mut(&id).unwrap();
        let src = Src::Squad(if rebels { r } else { a }, i);
        let x = f.fighters.iter_mut().find(|x| x.src == src).unwrap();
        (x.men, x.state) = (0, FState::Dead);
        run_battle(&mut w, t, id, 2);
        assert_eq!(!w.armies.battles.contains_key(&id), over, "{src:?}");
        if over {
            assert_eq!(w.combat.reports.last().unwrap().winner, Side::Defender);
            let army = w.armies.get(r).unwrap();
            assert_eq!(army.squads.len(), 5);
            assert!(army.in_battle().is_none());
        }
    }
}

// ---------------------------------------------------------------------------------------------
// свиток «Веду сам» / «Наблюдать»: раунды ждут ответа
// ---------------------------------------------------------------------------------------------

/// Шагать мир по 100 мс `ms` миллисекунд (бой может и кончиться).
fn steps(w: &mut SimWorld, t: &SimTables, ms: u64) {
    for _ in 0..ms / 100 {
        w.advance(t, 100);
    }
}

#[test]
fn rounds_wait_for_the_lead_scroll_answer() {
    let t = t();
    let (mut w, k, _, cap, _, a, b) = live_war();
    w.player = Some(k);
    w.combat.lead_scroll = true;
    // «Наблюдать»: без ответа раунды стоят, после — идут
    let id = open_field(&mut w, t, cap, a, b);
    assert!(w.lead_pending(id));
    steps(&mut w, t, 5000);
    assert_eq!(
        w.combat.fights[&id].round, 0,
        "свиток не отвечен — раунды ждут"
    );
    w.battle_lead(id, LeadChoice::Watch);
    assert!(!w.lead_pending(id));
    steps(&mut w, t, 2000);
    assert!(w.combat.fights[&id].round > 0, "после ответа раунды идут");
    // «Веду сам»: ждут и ответа, и развёртывания
    let (mut w, k, _, cap, _, a, b) = live_war();
    w.player = Some(k);
    w.combat.lead_scroll = true;
    let id = open_field(&mut w, t, cap, a, b);
    steps(&mut w, t, 3000);
    assert_eq!(w.combat.fights[&id].round, 0);
    w.battle_lead(id, LeadChoice::Lead);
    steps(&mut w, t, 3000);
    assert_eq!(w.combat.fights[&id].round, 0, "развёртывание держит");
    w.fight_deploy(id);
    steps(&mut w, t, 2000);
    assert!(w.combat.fights[&id].round > 0);
    // без свитка (headless) и в чужом бою — не ждут
    let (mut w, k, _, cap, _, a, b) = live_war();
    w.player = Some(k);
    let id = open_field(&mut w, t, cap, a, b);
    assert!(!w.lead_pending(id), "свиток не показывают — бой не ждёт");
    steps(&mut w, t, 2000);
    assert!(w.combat.fights[&id].round > 0);
    let (mut w, k, fr, cap, _, a, b) = live_war();
    let other = (0..w.kingdoms.len()).find(|&x| x != k && x != fr).unwrap();
    w.player = Some(other);
    w.combat.lead_scroll = true;
    let id = open_field(&mut w, t, cap, a, b);
    assert!(!w.lead_pending(id), "бой без армии игрока не ждёт");
    steps(&mut w, t, 2000);
    assert!(w.combat.fights[&id].round > 0);
}

#[test]
fn assault_gate_holds_until_the_scroll_is_answered() {
    let t = t();
    let (mut w, k, _, _, paris, a, b) = live_war();
    w.player = Some(k);
    w.combat.lead_scroll = true;
    w.disband_army(b).unwrap();
    if !w.provinces[paris as usize - 1].town.has_id(t, "palisade") {
        w.provinces[paris as usize - 1]
            .town
            .complete(t, t.b("palisade"));
    }
    // гарнизон держит стену, пока таран подходит: штурм не кончается за пару раундов
    let g = &mut w.armies.garrisons[paris as usize - 1].squads;
    g.clear();
    for _ in 0..6 {
        g.push(Squad::full(&t.army, t.army.u("feudal knight")));
    }
    add_squads(&mut w, a, &["swordsman"; 6]);
    w.armies
        .armies
        .get_mut(&a)
        .unwrap()
        .engines
        .push(Squad::full(&t.army, t.army.u("battering ram")));
    let id = w
        .request_battle(t, BattleKind::TownAssault, paris, vec![a], vec![])
        .unwrap();
    let gate0 = w.siege_works(id).unwrap().gate;
    // свиток висит: ни раундов, ни тарана у ворот (`RAM_APPROACH` считает раунды)
    steps(&mut w, t, 10_000);
    assert_eq!(w.combat.fights[&id].round, 0);
    assert_eq!(w.siege_works(id).unwrap().gate, gate0, "ворота целы");
    w.battle_lead(id, LeadChoice::Watch);
    let approach = w.sieges.rules.ram_approach_rounds;
    let ms = (approach as u64 + 2) * w.combat.rules.round_ms + 100;
    steps(&mut w, t, ms);
    assert!(w.armies.battles.contains_key(&id), "штурм идёт");
    assert!(w.combat.fights[&id].round >= approach);
    assert!(
        w.siege_works(id).unwrap().gate < gate0,
        "после ответа таран у ворот"
    );
}
