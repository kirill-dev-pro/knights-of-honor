//! Тесты осад и штурма (Q17): восемь типов боя, укрепления из построек, формулы атрита exe §17, задержка
//! и шаг гонки, атрит башен и отрядов с Siegecraft, стены / ворота / пролом, лестницы, башни по машинам,
//! вылазки, ИИ осады (Q21, мятежники Q18), взятие города и «взятие власти», сохранение.

use super::ai_military::MarshalAct;
use super::army::{ArmyId, ArmyState, BattleId, BattleKind, MPX, RebelTag, Side, Squad};
use super::army_tests::{add_squads, war_line};
use super::army_world::ArmyError;
use super::battle::{FState, Src};
use super::diplomacy::Pact;
use super::rng::{SimRng, Stream};
use super::save::SaveGame;
use super::siege::{
    KINDS, SiegeEvent, TowerSource, WallLevel, kind_profile, side_mult, spread_damage,
    squad_attrition, steps_to_hunger,
};
use super::tables::SimTables;
use super::tests::{kingdom, t};
use super::world::{SimEvent, SimWorld};
use crate::data::politmap::ProvinceId;

/// Англия осаждает Париж: армия Франции распущена, живой бой, стены и гарнизон по списку.
fn siege_setup(walls: &[&str], garrison: &[&str]) -> (SimWorld, usize, ProvinceId, ArmyId) {
    let t = t();
    let (mut w, k, _, _, paris, a, b) = war_line();
    w.combat.rules.live = true;
    w.disband_army(b).unwrap();
    let town = &mut w.provinces[paris as usize - 1].town;
    // уровень города и стража — прежние: на них стоят замеры
    let level = town.level;
    for id in walls {
        town.complete(t, t.b(id));
    }
    town.level = level;
    town.food = 100;
    let g = &mut w.armies.garrisons[paris as usize - 1].squads;
    g.clear();
    for id in garrison {
        g.push(Squad::full(&t.army, t.army.u(id)));
    }
    (w, k, paris, a)
}

fn add_engines(w: &mut SimWorld, a: ArmyId, ids: &[&str]) {
    let at = &t().army;
    let army = w.armies.armies.get_mut(&a).unwrap();
    for id in ids {
        army.engines.push(Squad::full(at, at.u(id)));
    }
}

fn run(w: &mut SimWorld, t: &SimTables, ms: u64) {
    for _ in 0..ms / 100 {
        w.advance(t, 100);
    }
}

fn siege_events(w: &mut SimWorld) -> Vec<SiegeEvent> {
    w.take_events()
        .into_iter()
        .filter_map(|e| match e {
            SimEvent::Siege(s) => Some(s),
            _ => None,
        })
        .collect()
}

const FULL_WALLS: [&str; 8] = [
    "palisade",
    "stone wall",
    "corner towers",
    "gate towers",
    "ballista towers",
    "wall platforms",
    "catapults",
    "cauldrons",
];

// ---------------------------------------------------------------------------------------------
// таблицы и формулы
// ---------------------------------------------------------------------------------------------

#[test]
fn eight_battle_kinds_have_profiles() {
    assert_eq!(KINDS.len(), 8);
    for (i, k) in KINDS.iter().enumerate() {
        assert!(!KINDS[..i].contains(k), "тип {k:?} дважды");
        assert_eq!(kind_profile(*k).auto_only, k.auto_only());
    }
    let s = kind_profile(BattleKind::Siege);
    assert!(s.race && s.town && s.walls && s.towers == TowerSource::Castle);
    assert!(!kind_profile(BattleKind::TownAssault).race);
    assert_eq!(
        kind_profile(BattleKind::FortifiedCampAssault).towers,
        TowerSource::Rules
    );
    assert_eq!(
        kind_profile(BattleKind::RiverCross).towers,
        TowerSource::Rules
    );
    assert_eq!(
        kind_profile(BattleKind::CampAssault).towers,
        TowerSource::None
    );
    assert!(kind_profile(BattleKind::Sea).auto_only);
}

#[test]
fn engines_from_data() {
    let at = &t().army;
    let d = |id: &str| at.def(at.u(id));
    // Units.txt: HP машин, урон тарана, Инженерия 0–3
    assert_eq!(
        (d("battering ram").hp, d("battering ram").dmg_melee),
        (Some(4000), 500)
    );
    assert_eq!(
        (d("catapult").hp, d("catapult").dmg_ranged),
        (Some(1000), 20)
    );
    assert_eq!(
        (d("trebuchet").hp, d("trebuchet").dmg_ranged),
        (Some(2000), 50)
    );
    assert_eq!(d("ballista").hp, Some(600));
    assert_eq!(
        [
            "ladderman",
            "battering ram",
            "ballista",
            "catapult",
            "trebuchet"
        ]
        .map(|u| d(u).engineering),
        [Some(0), Some(1), Some(1), Some(2), Some(3)]
    );
    // ATTRN (d, a): катапульта 200/300, требюше 500/800, крестьяне 10
    assert_eq!(d("catapult").attrition, vec![200, 300]);
    assert_eq!(d("trebuchet").attrition, vec![500, 800]);
    assert_eq!(d("militia").attrition, vec![10]);
}

#[test]
fn attrition_formulas_match_exe() {
    // max(1, солдаты × T × (5 + ур.) / 5 / размер) × множитель / 100
    assert_eq!(squad_attrition(40, 10, 0, 40, 100), 10);
    assert_eq!(squad_attrition(40, 0, 0, 40, 100), 1, "max(1, …)");
    assert_eq!(squad_attrition(30, 200, 2, 30, 100), 280);
    assert_eq!(squad_attrition(0, 200, 0, 30, 100), 0);
    // Siegecraft противника 10/20/50 → 91/83/67 % (exe: целое деление → 90/83/66)
    assert_eq!([0, 10, 20, 50].map(side_mult), [100, 90, 83, 66]);
    assert_eq!(squad_attrition(40, 10, 0, 40, side_mult(20)), 8);
    // разнос: 2500 HP по одному отряду — 2 убитых и ещё один с шансом 500/1000
    let mut rng = SimRng::stream(1, Stream::Sieges, 0);
    let k = spread_damage(&[30], 2500, &mut rng);
    assert!(k[0] == 2 || k[0] == 3);
    // не больше людей; урон раскладывается по всем
    let k = spread_damage(&[1, 1, 1], 10_000, &mut rng);
    assert_eq!(k, vec![1, 1, 1]);
    // (E + A) × 4 шага до голода
    assert_eq!(steps_to_hunger(100 * 100, 25), 400);
    assert_eq!(steps_to_hunger(0, 25), 0);
}

#[test]
fn fortification_from_castle_buildings() {
    let t = t();
    let (w, _, paris, _) = siege_setup(&FULL_WALLS, &[]);
    let f = w.fortification(t, paris);
    assert_eq!(f.walls, WallLevel::Stone);
    // постройки-улучшения встают на место предшественника: котлы — вместо надвратных, катапульты —
    // вместо круглых башен; остаются угловые 700, баллистные 1000, катапульты 2000
    assert_eq!(f.attrition, 700 + 1000 + 2000);
    // осадная защита: стена 10 + котлы 5 + прочие постройки арсенала Парижа (`arm_town`)
    let (d, _) = w.provinces[paris as usize - 1].town.siege_points(t);
    assert_eq!(f.defence, d);
    assert!(d >= 10 + 5);
    assert!(f.cauldrons);
    // башни штурма: баллистные + угловые → «баллистная башня», котлы + катапульты → «с катапультой»
    let at = &t.army;
    let ids: Vec<&str> = f.towers.iter().map(|&u| at.def(u).id.as_str()).collect();
    assert_eq!(
        ids,
        vec![
            "ballista tower",
            "ballista tower",
            "catapult tower",
            "catapult tower"
        ]
    );
    let (w2, _, p2, _) = siege_setup(&["palisade", "stone wall", "bulwark"], &[]);
    let f2 = w2.fortification(t, p2);
    assert_eq!(
        (f2.walls, f2.attrition, f2.towers.len()),
        (WallLevel::Bulwark, 0, 0)
    );
}

// ---------------------------------------------------------------------------------------------
// гонка и атрит
// ---------------------------------------------------------------------------------------------

#[test]
fn siege_waits_ten_seconds_then_steps_and_feeds_town() {
    let t = t();
    let (mut w, _, paris, a) = siege_setup(&["palisade"], &["militia"]);
    add_squads(&mut w, a, &["swordsman"; 3]);
    let id = w
        .request_battle(t, BattleKind::Siege, paris, vec![a], vec![])
        .unwrap();
    let s0 = w.armies.battles[&id].siege.clone().unwrap();
    assert_eq!(s0.supply, 100 * 100);
    assert!(w.siege_works(id).is_some(), "работы открыты");
    run(&mut w, t, 9_900);
    assert_eq!(
        w.armies.battles[&id].siege.as_ref().unwrap().supply,
        s0.supply
    );
    // 10-я секунда: шаг раз в 0,5 с
    run(&mut w, t, 1_100);
    let s = w.armies.battles[&id].siege.clone().unwrap();
    assert_eq!(s.supply, s0.supply - 2 * s0.step);
    assert_eq!(w.provinces[paris as usize - 1].town.food, s.supply / 100);
    let eta = w.siege_eta_ms(id).unwrap();
    assert!(
        eta > 100_000 && eta < 200_000,
        "до голода ≈ 400 шагов: {eta}"
    );
}

#[test]
fn tower_attrition_hits_one_army_each_second() {
    let t = t();
    let (mut w, _, paris, a) = siege_setup(&FULL_WALLS, &[]);
    add_squads(&mut w, a, &["swordsman"; 9]);
    let men0 = w.armies.get(a).unwrap().men();
    let id = w
        .request_battle(t, BattleKind::Siege, paris, vec![a], vec![])
        .unwrap();
    run(&mut w, t, 30_000);
    let works = w.siege_works(id).unwrap().clone();
    // 20 секунд атрита (с 10-й по 30-ю): 3700 HP в секунду → ≈ 3,7 солдата в секунду
    let secs = works.tower_hp / 3700;
    assert!((19..=20).contains(&secs), "секунд атрита: {secs}");
    let lost = men0 - w.armies.get(a).unwrap().men();
    assert_eq!(lost, works.lost[0]);
    assert!((60..=85).contains(&lost), "потери от башен {lost}");
    // Siegecraft атрит построек не трогает
    let (mut w2, _, p2, a2) = siege_setup(&FULL_WALLS, &[]);
    add_squads(&mut w2, a2, &["swordsman"; 9]);
    w2.armies
        .armies
        .get_mut(&a2)
        .unwrap()
        .bonus
        .siege_attrition_cut_pct = 50;
    let id2 = w2
        .request_battle(t, BattleKind::Siege, p2, vec![a2], vec![])
        .unwrap();
    run(&mut w2, t, 30_000);
    assert_eq!(w2.siege_works(id2).unwrap().tower_hp, works.tower_hp);
}

#[test]
fn garrison_attrition_and_siegecraft() {
    let t = t();
    // гарнизон лучников бьёт осаждающих (ATTRN d = 200), Siegecraft 50 режет это до 66 %
    let lost = |cut: i64| {
        let (mut w, _, paris, a) = siege_setup(&["palisade"], &["archer"; 6]);
        add_squads(&mut w, a, &["swordsman"; 9]);
        w.armies
            .armies
            .get_mut(&a)
            .unwrap()
            .bonus
            .siege_attrition_cut_pct = cut;
        let id = w
            .request_battle(t, BattleKind::Siege, paris, vec![a], vec![])
            .unwrap();
        run(&mut w, t, 70_000);
        w.siege_works(id).unwrap().lost
    };
    let plain = lost(0);
    let craft = lost(50);
    assert!(
        plain[0] > 0 && plain[1] > 0,
        "атрит обеих сторон: {plain:?}"
    );
    assert!(craft[0] < plain[0], "Siegecraft: {craft:?} < {plain:?}");
}

#[test]
fn attackers_wiped_by_attrition_lift_the_siege() {
    let t = t();
    let (mut w, _, paris, a) = siege_setup(&FULL_WALLS, &["archer"; 9]);
    {
        let x = w.armies.armies.get_mut(&a).unwrap();
        x.guard = 0;
        x.squads = vec![Squad {
            unit: t.army.u("militia"),
            men: 3,
            xp: 0,
        }];
    }
    let id = w
        .request_battle(t, BattleKind::Siege, paris, vec![a], vec![])
        .unwrap();
    run(&mut w, t, 20_000);
    assert!(!w.armies.battles.contains_key(&id), "осада снята");
    let r = w.combat.reports.last();
    assert!(r.is_none_or(|r| r.winner == Side::Defender));
    assert!(w.siege_works(id).is_none(), "работы закрыты");
}

// ---------------------------------------------------------------------------------------------
// штурм: стены, ворота, пролом, лестницы, башни
// ---------------------------------------------------------------------------------------------

fn assault(w: &mut SimWorld, t: &SimTables, paris: ProvinceId, a: ArmyId) -> BattleId {
    let id = w
        .request_battle(t, BattleKind::Siege, paris, vec![a], vec![])
        .unwrap();
    w.assault_siege(t, id).unwrap();
    id
}

#[test]
fn walls_block_melee_until_breach_ladders_help_infantry() {
    let t = t();
    let (mut w, _, paris, a) = siege_setup(&["palisade", "stone wall"], &["militia"]);
    add_squads(&mut w, a, &["swordsman"]);
    let id = assault(&mut w, t, paris, a);
    let b = w.armies.battles[&id].clone();
    let r = w.sieges.rules.clone();
    assert_eq!(w.siege_melee_pct(t, &b, false), r.base_access_pct);
    add_engines(&mut w, a, &["ladderman"]);
    assert_eq!(w.siege_melee_pct(t, &b, false), r.ladder_access_pct);
    assert_eq!(
        w.siege_melee_pct(t, &b, true),
        r.base_access_pct,
        "конница по лестницам не лезет"
    );
    // пролом: доступ полный
    w.sieges.works.get_mut(&id).unwrap().segments[2] = 0;
    assert_eq!(w.siege_melee_pct(t, &b, true), 100);
    // прочность стены: 1000 × (100 + осадная защита) / 100
    let def = w.fortification(t, paris).defence;
    let works = w.siege_works(id).unwrap();
    let max = 1000 * (100 + def) / 100;
    assert_eq!((works.segment_max, works.gate_max), (max, max));
    assert_eq!(works.segments.len(), r.wall_segments as usize);
}

#[test]
fn catapults_breach_and_ram_breaks_gate() {
    let t = t();
    // две катапульты: 2 × 20 × 4 = 160 HP за раунд по одному участку (1300 HP) → пролом за 9 раундов
    let (mut w, _, paris, a) = siege_setup(&["palisade", "stone wall"], &["militia"; 2]);
    add_squads(&mut w, a, &["archer"; 4]);
    add_engines(&mut w, a, &["catapult", "catapult"]);
    let id = assault(&mut w, t, paris, a);
    let mut breach = None;
    for _ in 0..200 {
        w.advance(t, 100);
        if let Some(r) = w.siege_works(id).and_then(|x| x.breach_round) {
            breach = Some(r);
            break;
        }
        if !w.armies.battles.contains_key(&id) {
            break;
        }
    }
    let ev = siege_events(&mut w);
    assert!(
        ev.iter()
            .any(|e| matches!(e, SiegeEvent::Breach { battle, .. } if *battle == id)),
        "пролом: {ev:?}"
    );
    let seg = w.siege_works(id).map_or(1300, |x| x.segment_max);
    let need = (seg + 159) / 160;
    assert!(
        breach.is_some_and(|r| r as i64 <= need + 1),
        "раунд пролома {breach:?}"
    );
    // таран: 500 за раунд по воротам (1300) → три раунда после подхода (`RAM_APPROACH`)
    let (mut w, _, paris, a) = siege_setup(&["palisade", "stone wall"], &["militia"]);
    add_squads(&mut w, a, &["archer"]);
    add_engines(&mut w, a, &["battering ram"]);
    let id = assault(&mut w, t, paris, a);
    let mut gate_round = None;
    for _ in 0..80 {
        w.advance(t, 100);
        gate_round = gate_round.or(w.siege_works(id).and_then(|x| x.gate_round));
        if w.siege_works(id).is_none_or(|x| x.gate_down()) {
            break;
        }
    }
    let approach = w.sieges.rules.ram_approach_rounds;
    assert!(
        gate_round.is_some_and(|r| r >= approach),
        "таран у ворот не раньше раунда {approach}: {gate_round:?}"
    );
    let ev = siege_events(&mut w);
    assert!(
        ev.iter().any(|e| matches!(e, SiegeEvent::GateDown { .. })),
        "{ev:?}"
    );
}

#[test]
fn infantry_chops_the_gate_without_engines() {
    let t = t();
    let (mut w, _, paris, a) = siege_setup(&["palisade"], &["archer"]);
    add_squads(&mut w, a, &["swordsman"; 6]);
    let id = assault(&mut w, t, paris, a);
    let gate0 = w.siege_works(id).unwrap().gate_max;
    run(&mut w, t, 5_000);
    if let Some(x) = w.siege_works(id) {
        assert!(x.gate < gate0, "ворота рубят: {} / {gate0}", x.gate);
    }
}

#[test]
fn castle_towers_shoot_engines() {
    let t = t();
    let (mut w, _, paris, a) = siege_setup(&FULL_WALLS, &["militia"; 2]);
    add_squads(&mut w, a, &["swordsman"; 2]);
    add_engines(&mut w, a, &["catapult", "ballista"]);
    let id = assault(&mut w, t, paris, a);
    w.advance(t, 100);
    let towers = w.combat.fights[&id]
        .fighters
        .iter()
        .filter(|x| matches!(x.src, Src::Tower(_)))
        .count();
    assert_eq!(towers, 4, "башни по постройкам");
    for _ in 0..400 {
        if !w.armies.battles.contains_key(&id) {
            break;
        }
        w.advance(t, 100);
        let ev = siege_events(&mut w);
        if ev
            .iter()
            .any(|e| matches!(e, SiegeEvent::EngineDestroyed { .. }))
        {
            // разбитая машина — 0 людей у армии и мёртвый боец
            let x = w.armies.get(a).unwrap();
            assert!(x.engines.iter().any(|s| s.men == 0));
            if let Some(f) = w.combat.fights.get(&id) {
                assert!(
                    f.fighters
                        .iter()
                        .any(|y| matches!(y.src, Src::Engine(..)) && y.state == FState::Dead)
                );
            }
            return;
        }
    }
    let hp: Vec<i64> = w
        .siege_works(id)
        .map(|x| x.engines.iter().map(|e| e.hp).collect())
        .unwrap_or_default();
    assert!(hp.iter().any(|&h| h < 1000), "башни бьют машины: {hp:?}");
}

#[test]
fn assault_through_breach_takes_town_and_starts_authority() {
    let t = t();
    let (mut w, k, paris, a) = siege_setup(&["palisade", "stone wall"], &["militia"]);
    add_squads(&mut w, a, &["feudal knight"; 6]);
    add_engines(&mut w, a, &["trebuchet", "catapult"]);
    let id = assault(&mut w, t, paris, a);
    for _ in 0..1500 {
        if !w.armies.battles.contains_key(&id) {
            break;
        }
        w.advance(t, 100);
    }
    let ev = siege_events(&mut w);
    let r = w.combat.reports.last().unwrap().clone();
    assert_eq!(
        (r.kind, r.winner),
        (BattleKind::TownAssault, Side::Attacker)
    );
    assert!(r.conquered);
    assert_eq!(w.provinces[paris as usize - 1].owner, Some(k));
    // взятие власти: город фиолетовый, лоялисты 30 минут
    assert!(w.authority_pending(paris));
    let taken = w.sieges.taken.last().unwrap();
    assert_eq!(
        (taken.province, taken.kingdom, taken.by_siege),
        (paris, k, false)
    );
    assert!(ev.iter().any(|e| matches!(
        e,
        SiegeEvent::TownTaken { province, authority_ms, .. } if *province == paris && *authority_ms > 0
    )));
    assert!(w.sieges.works.is_empty());
}

// ---------------------------------------------------------------------------------------------
// вылазка
// ---------------------------------------------------------------------------------------------

/// Проигранная вылазка — это взятый замок (`x:57b2f0`): в осаду бой не возвращается.
#[test]
fn lost_sally_costs_the_town() {
    let t = t();
    let (mut w, k, paris, a) = siege_setup(&["palisade"], &["militia"]);
    add_squads(&mut w, a, &["swordsman"; 6]);
    let id = w
        .request_battle(t, BattleKind::Siege, paris, vec![a], vec![])
        .unwrap();
    run(&mut w, t, 12_000);
    w.sally_siege(t, id).unwrap();
    assert_eq!(w.armies.battles[&id].kind, BattleKind::TownAssault);
    assert!(w.siege_sally(id));
    assert_eq!(w.sally_siege(t, id), Err(ArmyError::NothingToDo));
    until_closed(&mut w, t, id);
    let r = w.combat.reports.last().unwrap();
    assert_eq!((r.winner, r.conquered), (Side::Attacker, true));
    assert!(r.sally);
    assert_eq!(w.provinces[paris as usize - 1].owner, Some(k));
    let x = w.sieges.taken.last().unwrap();
    assert_eq!((x.province, x.by_siege, x.by_sally), (paris, false, true));
    assert!(!w.sieges.works.contains_key(&id));
}

fn until_closed(w: &mut SimWorld, t: &SimTables, id: BattleId) {
    for _ in 0..1500 {
        if !w.armies.battles.contains_key(&id) {
            return;
        }
        w.advance(t, 100);
    }
    panic!("бой {id} не кончился");
}

#[test]
fn winning_sally_lifts_the_siege() {
    let t = t();
    let (mut w, _, paris, a) = siege_setup(&["palisade"], &["feudal knight"; 6]);
    {
        let x = w.armies.armies.get_mut(&a).unwrap();
        x.squads.clear();
        x.squads.push(Squad::full(&t.army, t.army.u("militia")));
    }
    let id = w
        .request_battle(t, BattleKind::Siege, paris, vec![a], vec![])
        .unwrap();
    w.sally_siege(t, id).unwrap();
    until_closed(&mut w, t, id);
    let r = w.combat.reports.last().unwrap();
    assert_eq!(r.winner, Side::Defender);
    assert!(!r.conquered);
    assert_eq!(w.provinces[paris as usize - 1].owner, r.sides[1].kingdom);
}

// ---------------------------------------------------------------------------------------------
// ИИ осады (Q21, Q18)
// ---------------------------------------------------------------------------------------------

/// Две минуты проверок ИИ осады (раз в секунду), остальной мир стоит.
fn ai_minutes(w: &mut SimWorld, t: &SimTables, id: BattleId) {
    for _ in 0..120 {
        w.armies.time_ms += 1000;
        w.siege_ai(t, id);
        if w.armies.battles[&id].kind != BattleKind::Siege || w.siege_sally(id) {
            break;
        }
    }
}

/// Шансы exe (`x:57c280`): до 20-й секунды ИИ не решает; при оценке 31…: `оценка × 5` ‰ в секунду, при
/// перевесе ≤ 30 % — никогда.
#[test]
fn ai_assault_waits_twenty_seconds_and_needs_an_edge() {
    let t = t();
    let (mut w, _, paris, a) = siege_setup(&["palisade"], &["swordsman"; 6]);
    w.armies.armies.get_mut(&a).unwrap().squads.clear();
    // у замка ещё и стража (`guard_squads`)
    add_squads(&mut w, a, &["swordsman"; 8]);
    w.player = None;
    let id = w
        .request_battle(t, BattleKind::Siege, paris, vec![a], vec![])
        .unwrap();
    let est = w.siege_estimate(t, id);
    assert!((0..=30).contains(&est), "равные силы: {est}");
    w.diplomacy.ai_paused = false;
    ai_minutes(&mut w, t, id);
    assert_eq!(w.armies.battles[&id].kind, BattleKind::Siege);
    // гарнизон почти выбит — штурм, но не раньше 20-й секунды
    for s in &mut w.armies.garrisons[paris as usize - 1].squads {
        s.men = 1;
    }
    let from = w.armies.time_ms;
    w.armies.battles.get_mut(&id).unwrap().started_ms = from;
    w.sieges.works.get_mut(&id).unwrap().next_ai_ms = 0;
    ai_minutes(&mut w, t, id);
    assert_eq!(w.armies.battles[&id].kind, BattleKind::TownAssault);
    assert!(w.armies.time_ms - from >= 20_000);
}

#[test]
fn ai_besieger_assaults_with_engines_and_ai_defender_sallies() {
    let t = t();
    // осаждающий-ИИ с тараном и перевесом — штурм
    let (mut w, _, paris, a) = siege_setup(&["palisade"], &["militia"]);
    add_squads(&mut w, a, &["swordsman"; 6]);
    add_engines(&mut w, a, &["battering ram"]);
    let id = w
        .request_battle(t, BattleKind::Siege, paris, vec![a], vec![])
        .unwrap();
    run(&mut w, t, 10_500);
    assert_eq!(
        w.armies.battles[&id].kind,
        BattleKind::Siege,
        "пауза ИИ держит осаду"
    );
    w.player = None;
    w.diplomacy.ai_paused = false;
    ai_minutes(&mut w, t, id);
    assert_eq!(w.armies.battles[&id].kind, BattleKind::TownAssault);
    assert!(
        siege_events(&mut w)
            .iter()
            .any(|e| matches!(e, SiegeEvent::AiAssault { .. }))
    );
    // игрок-осаждающий: ИИ не штурмует за него
    let (mut w, k, paris, a) = siege_setup(&["palisade"], &["militia"]);
    add_squads(&mut w, a, &["swordsman"; 6]);
    add_engines(&mut w, a, &["battering ram"]);
    let id = w
        .request_battle(t, BattleKind::Siege, paris, vec![a], vec![])
        .unwrap();
    run(&mut w, t, 10_500);
    w.player = Some(k);
    w.diplomacy.ai_paused = false;
    ai_minutes(&mut w, t, id);
    assert_eq!(w.armies.battles[&id].kind, BattleKind::Siege);
    // защитник-ИИ сильнее вдвое — вылазка
    let (mut w, k, paris, a) = siege_setup(&["palisade"], &["feudal knight"; 6]);
    add_squads(&mut w, a, &["militia"]);
    let id = w
        .request_battle(t, BattleKind::Siege, paris, vec![a], vec![])
        .unwrap();
    run(&mut w, t, 10_500);
    w.player = Some(k);
    w.diplomacy.ai_paused = false;
    ai_minutes(&mut w, t, id);
    assert!(w.siege_sally(id), "вылазка ИИ");
}

#[test]
fn famous_rebels_siege_runs_through_q17() {
    let t = t();
    let (mut w, k, paris, a) = siege_setup(&["palisade"], &["militia"]);
    let fr = w.provinces[paris as usize - 1].owner.unwrap();
    w.disband_army(a).unwrap();
    let tag = RebelTag {
        against: fr,
        loyalist: false,
        famous: true,
        patron: None,
    };
    let r = w.spawn_rebel_army(t, paris, 8, tag).unwrap();
    add_engines(&mut w, r, &["ladderman"]);
    let id = w
        .request_battle(t, BattleKind::Siege, paris, vec![r], vec![])
        .unwrap();
    assert!(w.siege_works(id).is_some());
    run(&mut w, t, 10_500);
    w.diplomacy.ai_paused = false;
    w.player = Some(k);
    ai_minutes(&mut w, t, id);
    assert_eq!(
        w.armies.battles[&id].kind,
        BattleKind::TownAssault,
        "мятежники с лестницами идут на штурм"
    );
}

// ---------------------------------------------------------------------------------------------
// восемь типов боя и сохранение
// ---------------------------------------------------------------------------------------------

#[test]
fn all_eight_battle_kinds_resolve() {
    let t = t();
    for kind in KINDS {
        let (mut w, _, paris, a) = siege_setup(&["palisade"], &["militia"]);
        add_squads(&mut w, a, &["swordsman"; 4]);
        let fr = w.provinces[paris as usize - 1].owner.unwrap();
        let tag = RebelTag {
            against: fr,
            loyalist: false,
            famous: false,
            patron: None,
        };
        let defenders = if matches!(
            kind,
            BattleKind::TownAssault | BattleKind::Siege | BattleKind::Plunder
        ) {
            vec![]
        } else {
            vec![w.spawn_rebel_army(t, paris, 2, tag).unwrap()]
        };
        let id = w
            .request_battle(t, kind, paris, vec![a], defenders)
            .unwrap();
        if kind == BattleKind::Siege {
            w.provinces[paris as usize - 1].town.food = 1;
            w.armies
                .battles
                .get_mut(&id)
                .unwrap()
                .siege
                .as_mut()
                .unwrap()
                .supply = 100;
        }
        for _ in 0..6000 {
            if !w.armies.battles.contains_key(&id) {
                break;
            }
            w.advance(t, 100);
        }
        assert!(
            !w.armies.battles.contains_key(&id),
            "бой {kind:?} не кончился"
        );
        assert!(w.sieges.works.is_empty(), "{kind:?}: работы закрыты");
    }
}

#[test]
fn sieges_survive_save_and_old_saves_load() {
    let t = t();
    let (mut w, _, paris, a) = siege_setup(&FULL_WALLS, &["archer"; 3]);
    add_squads(&mut w, a, &["swordsman"; 6]);
    add_engines(&mut w, a, &["catapult", "battering ram"]);
    let id = w
        .request_battle(t, BattleKind::Siege, paris, vec![a], vec![])
        .unwrap();
    run(&mut w, t, 14_000);
    w.sally_siege(t, id).unwrap();
    w.advance(t, 100);
    let json = SaveGame::capture(&w, "q17", false).to_json();
    let back = SaveGame::from_json(&json).unwrap();
    assert_eq!(back.world.sieges, w.sieges);
    assert!(back.world.siege_sally(id));
    let mut w2 = back.world;
    w2.set_army_map(w.army_map().clone());
    run(&mut w, t, 20_000);
    run(&mut w2, t, 20_000);
    assert_eq!(w.sieges, w2.sieges);
    assert_eq!(w.armies.battles, w2.armies.battles);
    // старое сохранение без поля `sieges` и без Siegecraft в бонусе армии
    let mut v: serde_json::Value = serde_json::from_str(&json).unwrap();
    v["world"].as_object_mut().unwrap().remove("sieges");
    let old = SaveGame::from_json(&v.to_string()).unwrap();
    assert!(old.world.sieges.works.is_empty() && old.world.sieges.rules.attrition);
}

/// Отладочный бой закрыт для подмоги ИИ (Q33), обычный — нет.
#[test]
fn debug_siege_is_sealed_from_ai_reinforcements() {
    let t = t();
    let (mut w, _, fr, _, paris, a, b) = war_line();
    let bid = w.debug_siege(t, a).unwrap();
    let bt = &w.armies.battles[&bid];
    assert_eq!((bt.province, bt.defenders.len()), (paris, 0));
    let pos = bt.pos;
    let x = w.armies.armies.get_mut(&b).unwrap();
    (x.province, x.pos, x.state) = (paris, pos, ArmyState::Idle);
    let d = w.ai_difficulty(t).clone();
    let joins = |w: &SimWorld| {
        let mut rng = SimRng::stream(1, Stream::Ai, 0);
        (w.ai_marshal_options(t, &d, fr, b, &mut rng).iter())
            .any(|x| x.1 == MarshalAct::Reinforce(bid, Side::Defender))
    };
    assert!(!joins(&w), "в отладочную осаду подмога не идёт");
    w.combat.sealed.clear();
    assert!(joins(&w), "в обычную — идёт");
}

#[test]
fn debug_siege_arms_the_army_and_the_town_and_assault_takes_it() {
    let t = t();
    let (mut w, k, fr, _, paris, a, b) = war_line();
    w.disband_army(b).unwrap();
    w.make_peace(t, k, fr);
    let bid = w.debug_siege(t, a).unwrap();
    assert!(w.at_war(k, fr), "отладочная осада объявляет войну");
    let bt = &w.armies.battles[&bid];
    assert_eq!((bt.kind, bt.province), (BattleKind::Siege, paris));
    let x = w.siege_works(bid).unwrap();
    assert_ne!(x.walls, WallLevel::None);
    assert!(!w.fortification(t, paris).towers.is_empty());
    for id in ["ladderman", "battering ram", "catapult", "trebuchet"] {
        assert_eq!(w.siege_engines_of(t, bid, id), 1, "{id}");
    }
    let g = w.armies.garrison(paris).unwrap();
    assert!(g.squads.iter().filter(|s| s.men > 0).count() >= 4);
    assert!(w.debug_siege(t, a).is_err(), "армия уже в бою");
    // смоук: атрит после 10 с, затем штурм — пролом или ворота и город взят
    run(&mut w, t, 12_000);
    assert!(w.siege_works(bid).unwrap().lost != [0, 0]);
    w.assault_siege(t, bid).unwrap();
    let mut opened = false;
    for _ in 0..1200 {
        w.advance(t, 100);
        opened |= w.siege_works(bid).is_some_and(|x| x.open());
        if !w.armies.battles.contains_key(&bid) {
            break;
        }
    }
    assert!(opened, "машины открыли стены");
    assert!(!w.armies.battles.contains_key(&bid), "штурм закончен");
    assert_eq!(w.province(paris).unwrap().owner, Some(k));
    assert!(w.authority_pending(paris));
    assert_eq!(w.sieges.taken.last().unwrap().province, paris);
}

#[test]
fn towers_are_rare_in_the_start_world() {
    // calibration.md: на 1:12 `attritionbonus` есть у 6 провинций из 168 (снимок VM после стройки ИИ);
    // в стартовых постройках карты — у трёх во всех эпохах: Фракия, Рим, Александрия
    use crate::data::world::Period;
    let t = t();
    for period in [Period::Early, Period::High, Period::Late] {
        let w = SimWorld::new(
            super::tests::wd(),
            t,
            period,
            0,
            super::economy::SimConfig::default(),
        );
        let towers: Vec<ProvinceId> = w
            .provinces
            .iter()
            .filter(|p| w.fortification(t, p.id).attrition > 0)
            .map(|p| p.id)
            .collect();
        // Александрия и Фракия случайным улучшением могут сменить надвратные башни на котлы
        assert!(
            towers.contains(&78) && towers.iter().all(|p| [44, 78, 145].contains(p)),
            "{period:?} {towers:?}"
        );
        // Рим: надвратные 500 + угловые 700 + баллистные 1000
        assert_eq!(w.fortification(t, 78).attrition, 2200);
    }
}

// ---------------------------------------------------------------------------------------------
// выручка осаждённых (Q36, exe: приказ 0x34, `x:57ee70`)
// ---------------------------------------------------------------------------------------------

/// Осада Парижа и свободная армия Франции в `dx` px от него.
fn relief_setup(dx: i64) -> (SimWorld, usize, usize, BattleId, ArmyId, ArmyId) {
    let t = t();
    let (mut w, k, fr, _, paris, a, b) = war_line();
    w.combat.rules.live = true;
    w.provinces[paris as usize - 1]
        .town
        .complete(t, t.b("palisade"));
    w.armies.garrisons[paris as usize - 1].squads = vec![Squad::full(&t.army, t.army.u("militia"))];
    add_squads(&mut w, a, &["swordsman"; 4]);
    add_squads(&mut w, b, &["swordsman"; 4]);
    let bid = w
        .request_battle(t, BattleKind::Siege, paris, vec![a], vec![])
        .unwrap();
    let pos = w.armies.battles[&bid].pos;
    let x = w.armies.armies.get_mut(&b).unwrap();
    (x.province, x.pos, x.state) = (paris, [pos[0] + dx * MPX, pos[1]], ArmyState::Idle);
    x.in_town = false;
    (w, k, fr, bid, a, b)
}

#[test]
fn relief_turns_the_siege_into_a_battle_with_the_garrison() {
    let t = t();
    let (mut w, _, fr, bid, a, b) = relief_setup(600);
    // приказ маршала и игрока — один и тот же поход к бою
    assert_eq!(w.reinforcements_for(bid, fr), vec![b]);
    w.battle_reinforce(t, bid, b).unwrap();
    assert_eq!(w.combat.joining, vec![(b, bid, Side::Defender)]);
    assert_eq!(w.order_code(w.armies.get(b).unwrap()), 0x34);
    run(&mut w, t, 1000);
    assert_eq!(w.armies.battles[&bid].kind, BattleKind::Siege, "ещё в пути");
    for _ in 0..600 {
        if w.siege_sally(bid) {
            break;
        }
        w.advance(t, 100);
    }
    let bt = &w.armies.battles[&bid];
    assert_eq!(
        (bt.kind, bt.attackers.as_slice(), bt.defenders.as_slice()),
        (BattleKind::TownAssault, &[a][..], &[b][..])
    );
    assert!(w.siege_sally(bid), "бой у стен, а не за ними");
    w.advance(t, 100);
    let f = &w.combat.fights[&bid];
    assert!(f.army(b).is_some());
    assert!(
        f.fighters
            .iter()
            .any(|x| matches!(x.src, Src::Garrison(..))),
        "гарнизон дерётся вместе с выручкой"
    );
}

/// Выручка проиграла: осаждающие остались нападающими, и город их (`x:57e850` сторон не меняет).
#[test]
fn lost_relief_costs_the_town() {
    let t = t();
    let (mut w, k, _, bid, a, b) = relief_setup(60);
    add_squads(&mut w, a, &["feudal knight"; 4]);
    // в авторасчёте все бьют в одного (`x:6926f0`): против стражи города новобранцев мало
    for s in &mut w.armies.armies.get_mut(&a).unwrap().squads {
        s.xp = t.battle.xp.cap();
    }
    w.armies.armies.get_mut(&b).unwrap().squads.truncate(1);
    w.battle_reinforce(t, bid, b).unwrap();
    for _ in 0..600 {
        if w.siege_sally(bid) {
            break;
        }
        w.advance(t, 100);
    }
    assert!(w.siege_sally(bid));
    let paris = w.armies.battles[&bid].province;
    until_closed(&mut w, t, bid);
    assert_eq!(w.combat.reports.last().unwrap().winner, Side::Attacker);
    assert_eq!(w.provinces[paris as usize - 1].owner, Some(k));
    assert!(w.sieges.taken.last().unwrap().by_sally);
}

/// Все армии выручки отступили, гарнизона в поле нет: город тоже взят.
#[test]
fn relief_that_leaves_an_empty_town_loses_it() {
    let t = t();
    let (mut w, k, _, bid, _, b) = relief_setup(60);
    let paris = w.armies.battles[&bid].province;
    w.battle_reinforce(t, bid, b).unwrap();
    for _ in 0..600 {
        if w.siege_sally(bid) {
            break;
        }
        w.advance(t, 100);
    }
    assert!(w.siege_sally(bid));
    w.armies.garrisons[paris as usize - 1].squads.clear();
    if let Some(f) = w.combat.fights.get_mut(&bid) {
        f.fighters.retain(|x| !matches!(x.src, Src::Garrison(..)));
    }
    w.stand_to_leave(bid, b);
    until_closed(&mut w, t, bid);
    assert_eq!(w.provinces[paris as usize - 1].owner, Some(k));
}

#[test]
fn help_to_the_besiegers_keeps_the_siege() {
    let t = t();
    let (mut w, k, _, bid, a, b) = relief_setup(600);
    // та же армия, но английская: осада остаётся осадой
    let marshal = w.armies.get(a).unwrap().marshal;
    let m = w.armies.armies.get_mut(&b).unwrap();
    (m.owner, m.marshal) = (Some(k), marshal);
    w.battle_reinforce(t, bid, b).unwrap();
    assert_eq!(w.order_code(w.armies.get(b).unwrap()), 0x2f);
    for _ in 0..600 {
        if w.armies.battles[&bid].attackers.len() == 2 {
            break;
        }
        w.advance(t, 100);
    }
    let bt = &w.armies.battles[&bid];
    assert_eq!((bt.kind, bt.attackers.len()), (BattleKind::Siege, 2));
}

/// Маршал ИИ помогает только в войне своей державы: союзник, которого в бою нет, не придёт (`x:704fd0`).
#[test]
fn marshals_help_only_where_their_realm_is_involved() {
    let t = t();
    let (mut w, k, fr, bid, _, b) = relief_setup(300);
    let d = w.ai_difficulty(t).clone();
    let joins = |w: &SimWorld, k: usize| {
        let mut rng = SimRng::stream(1, Stream::Ai, 0);
        (w.ai_marshal_options(t, &d, k, b, &mut rng).iter())
            .any(|x| matches!(x.1, MarshalAct::Reinforce(..)))
    };
    assert!(joins(&w, fr));
    let sc = kingdom(&w, "Scotland");
    w.declare_war(t, sc, k);
    w.diplomacy.relations.set_pact(sc, fr, Some(Pact::Alliance));
    w.armies.armies.get_mut(&b).unwrap().owner = Some(sc);
    assert_eq!(w.side_to_help(bid, b), Some(Side::Defender));
    assert!(!joins(&w, sc));
}

/// Грабителям, которым никто не мешает, помощь не идёт, а хозяину земли — идёт с весом `join_plunder_weight`.
#[test]
fn marshals_come_to_stop_a_raid_not_to_join_it() {
    let t = t();
    let (mut w, k, fr, bid, a, b) = relief_setup(300);
    let paris = w.armies.battles[&bid].province;
    w.armies.battles.clear();
    w.armies.armies.get_mut(&a).unwrap().state = ArmyState::Idle;
    let bid = w
        .request_battle(t, BattleKind::Plunder, paris, vec![a], vec![])
        .unwrap();
    let d = w.ai_difficulty(t).clone();
    let help = |w: &SimWorld, k: usize| {
        let mut rng = SimRng::stream(1, Stream::Ai, 0);
        (w.ai_marshal_options(t, &d, k, b, &mut rng).into_iter())
            .find(|x| matches!(x.1, MarshalAct::Reinforce(..)))
    };
    assert_eq!(
        help(&w, fr),
        Some((
            d.join_plunder_weight,
            MarshalAct::Reinforce(bid, Side::Defender)
        ))
    );
    w.armies.armies.get_mut(&b).unwrap().owner = Some(k);
    assert_eq!(help(&w, k), None);
}
