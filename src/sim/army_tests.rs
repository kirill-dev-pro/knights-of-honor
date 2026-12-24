//! Тесты армий (Q14): таблицы отрядов из `units.json`, стартовые гарнизоны, армия маршала, найм по
//! трём вкладкам и требованиям, пополнение, гарнизон, скорость самого медленного, движение по графу,
//! обоз и голод, приказы, корабли, наёмники, триггеры и входы боя (заглушка), бунтовщики, сохранение.

use std::sync::OnceLock;

use super::army::{
    ARMY_ENGINES, ARMY_SQUADS, ArmyEvent, ArmyState, BattleKind, Fate, GARRISON_SLOTS, MPX, Order,
    RebelTag, Side, Squad, Target, Terrain,
};
use super::army_map::{ArmyMap, LinkKind};
use super::army_world::{ArmyError, RecruitBlock, RecruitInto, RecruitTab, SquadRef};
use super::court::{KnightId, RoyalRole};
use super::knights::{KnightSources, KnightTables};
use super::knights_world::DeathCause;
use super::save::SaveGame;
use super::tables::{Advantage, Faith, SimTables};
use super::tests::{high, kingdom, read, t, wd};
use super::world::{SimEvent, SimWorld};
use crate::data::politmap::{PoliticalMap, ProvinceId};

pub(super) fn kt() -> &'static KnightTables {
    static K: OnceLock<KnightTables> = OnceLock::new();
    K.get_or_init(|| {
        let b: Vec<Vec<u8>> = KnightSources::FILES
            .iter()
            .map(|f| read(&format!("web/assets/data/{f}")))
            .collect();
        KnightTables::from_sources(&KnightSources {
            skills: &b[0],
            constants: &b[1],
            spies: &b[2],
            court: &b[3],
        })
        .expect("KnightTables")
    })
}

pub(super) fn pid(w: &SimWorld, key: &str) -> ProvinceId {
    w.province_by_key(key)
        .unwrap_or_else(|| panic!("нет провинции {key}"))
        .id
}

pub(super) fn army_events(w: &mut SimWorld) -> Vec<ArmyEvent> {
    w.take_events()
        .into_iter()
        .filter_map(|e| match e {
            SimEvent::Army(a) => Some(a),
            _ => None,
        })
        .collect()
}

/// Город со всеми постройками армии (казарма, кузни, конюшня, мастерская…), полный склад и люди.
pub(super) fn arm_town(w: &mut SimWorld, t: &SimTables, p: ProvinceId) {
    let town = &mut w.provinces[p as usize - 1].town;
    let level = town.level;
    for b in [
        "training grounds",
        "swordsmith",
        "spear master",
        "fletcher",
        "axes master",
        "chain mail",
        "armory",
        "stable",
        "swords master",
        "halberd master",
        "plate armor",
        "scale armor",
        "siege workshop",
        "town watch",
        "church",
    ] {
        if !town.has_id(t, b) {
            town.complete(t, t.b(b));
        }
    }
    town.level = level;
    town.food = 10_000;
    town.pop_milli = 30 * super::town::POP_SCALE;
}

/// Король — маршал вместо стартового: у него навыки, на которых стоят замеры боёв.
pub(super) fn seat_king(w: &mut SimWorld, k: usize) -> KnightId {
    let c = &mut w.kingdoms[k].court;
    if let Some(id) = c.king() {
        return id;
    }
    c.knights.clear();
    let i = (c.reserve.iter()).position(|x| x.royal_role == Some(RoyalRole::King));
    let king = c.reserve.remove(i.unwrap());
    c.add(king).unwrap()
}

/// Высокое Средневековье: Англия богата, король ведёт армию из столицы.
pub(super) fn england() -> (SimWorld, usize, ProvinceId, super::army::ArmyId) {
    let t = t();
    let mut w = high();
    w.init_courts(kt(), wd());
    let k = kingdom(&w, "England");
    w.kingdoms[k].treasury.gold = 1_000_000;
    let cap = w.kingdoms[k].capital.unwrap();
    arm_town(&mut w, t, cap);
    let king = seat_king(&mut w, k);
    let a = w.create_army(t, kt(), k, king, cap).expect("армия короля");
    // встаёт у ворот; в город входит по приказу
    assert!(!w.armies.get(a).unwrap().in_town && w.enter_town(a));
    (w, k, cap, a)
}

/// Граф-линия: провинции по оси x через `step` мировых px, соседи по порядку.
pub(super) fn line_map(w: &SimWorld, provs: &[ProvinceId], step: i64) -> ArmyMap {
    let n = w.provinces.len() + 1;
    let mut adj = vec![Vec::new(); n];
    let mut camp = vec![None; n];
    for (i, &p) in provs.iter().enumerate() {
        camp[p as usize] = Some([1000 + step * i as i64, 2000]);
        if i > 0 {
            adj[p as usize].push(provs[i - 1]);
            adj[provs[i - 1] as usize].push(p);
        }
    }
    ArmyMap::from_points(&adj, &camp)
}

/// Настоящий граф: соседство по политкарте `realms.bmp`, стоянки у замков (`castle_pt` × 16 + 8).
pub(super) fn real_map(w: &SimWorld) -> ArmyMap {
    let pm = PoliticalMap::from_bmp(&read("web/assets/maps/realms.bmp")).expect("realms.bmp");
    let adj = pm.adjacency(3);
    let n = adj.len().max(w.provinces.len() + 1);
    let mut camp = vec![None; n];
    for p in &wd().provinces {
        camp[p.id as usize] = Some([
            p.castle_pt[0] as i64 * 16 + 8,
            p.castle_pt[1] as i64 * 16 + 8 + 178,
        ]);
    }
    ArmyMap::from_points(&adj, &camp)
}

pub(super) fn run_secs(w: &mut SimWorld, s: u64) {
    w.clock.advance_game(0);
    let t = t();
    // как Bevy: реальные кадры по 50 мс при скорости 1,0
    for _ in 0..(s * 20) {
        w.advance(t, 50);
    }
}

pub(super) fn add_squads(w: &mut SimWorld, a: super::army::ArmyId, ids: &[&str]) {
    let at = &t().army;
    let army = w.armies.armies.get_mut(&a).unwrap();
    for id in ids {
        army.squads.push(Squad::full(at, at.u(id)));
    }
}

// ---------------------------------------------------------------------------------------------
// таблицы
// ---------------------------------------------------------------------------------------------

#[test]
fn army_tables_from_units_json() {
    let at = &t().army;
    assert_eq!(at.units.len(), 70);
    let knight = at.def(at.guard);
    assert_eq!(
        (knight.id.as_str(), knight.size, knight.walk),
        ("knight", 10, 70)
    );
    assert!(!knight.recruitable);
    let sw = at.def(at.u("swordsman"));
    assert_eq!((sw.size, sw.gold, sw.food, sw.walk), (30, 300, 50, 30));
    let militia = at.def(at.u("militia"));
    assert_eq!((militia.size, militia.gold, militia.food), (40, 50, 20));
    assert!(militia.requires.is_empty(), "крестьянам казарма не нужна");
    assert!(
        sw.requires
            .contains(&super::army::Req::Building(t().b("training grounds")))
    );
    let cav = at.def(at.u("cavalry"));
    let horses = t().good("horses").unwrap();
    assert!(cav.requires.contains(&super::army::Req::Good(horses)));
    assert!(
        cav.requires
            .contains(&super::army::Req::Building(t().b("stable")))
    );
    assert_eq!(cav.walk, 70);
    let cat = at.def(at.u("catapult"));
    assert!(cat.siege && cat.recruitable);
    assert_eq!((cat.engineering, cat.gold), (Some(2), 2000));
    assert_eq!(at.def(at.u("ladderman")).engineering, Some(0));
    assert_eq!(at.def(at.u("trebuchet")).engineering, Some(3));
    assert_eq!(at.def(at.u("saracen")).faith, Some(Faith::Muslim));
    assert_eq!(at.def(at.u("templar")).faith, Some(Faith::Catholic));
    assert!(!at.def(at.u("castle guard")).recruitable);
    // константы
    assert_eq!(at.c.max_food, 100);
    assert_eq!(at.c.eat_time_ms, 60_000);
    assert_eq!((at.c.plunder_radius, at.c.plunder_time_ms), (750, 120_000));
    assert_eq!(at.c.guard_caps, [10, 20, 30, 40]);
    assert_eq!(at.c.hire_mercenary, 1000);
    assert_eq!(at.slot_unit[&2], at.u("swordsman"));
}

#[test]
fn recruit_lists_by_culture_train_units() {
    let at = &t().army;
    let names = |v: Vec<u16>| -> Vec<String> { v.iter().map(|&u| at.def(u).id.clone()).collect() };
    assert_eq!(names(at.kingdom_list("Wales")), ["longbowman"]);
    assert!(names(at.kingdom_list("Kiev")).contains(&"varangian".to_owned()));
    assert_eq!(
        names(at.local_special_list("Bohemia")),
        ["teutonic champion", "feudal knight"]
    );
    assert_eq!(
        names(at.local_special_list("Alexandria")),
        ["camel rider", "mameluk"]
    );
    assert_eq!(
        names(at.local_list("Muscovy")).first().map(String::as_str),
        Some("militia")
    );
    assert!(names(at.kingdom_list("Golden Horde")).contains(&"mongol".to_owned()));
}

#[test]
fn garrisons_start_empty() {
    // Q38: `realms.ini [castle][army]` (тип 2, 10 бойцов) — гвардия маршала, которому дают армию в этом замке; в живой
    // игре гарнизоны к 2-й секунде пусты, стоит только стража
    let w = high();
    assert_eq!(w.armies.garrisons.len(), 168);
    assert!(w.armies.garrisons.iter().all(|g| g.squads.is_empty()));
}

#[test]
fn town_guard_is_squads_of_twenty() {
    let (mut w, _, cap, _) = england();
    let t = t();
    let lvl = w.provinces[cap as usize - 1].town.castle_level();
    // `x:586c40`: отряд всегда, с дозорной башней — ещё по одному за уровень замка
    assert_eq!(w.town_guard(t, cap), 20 * (lvl as i64 + 1));
    let other = pid(&w, "Cornwall");
    let town = &mut w.provinces[other as usize - 1].town;
    town.built.retain(|&b| b != t.b("town watch"));
    assert_eq!(w.town_guard(t, other), 20);
}

#[test]
fn orders_keys_letter_and_numpad() {
    for (o, c, n) in [
        (Order::March, 'W', 7),
        (Order::Stop, 'T', 8),
        (Order::Camp, 'C', 9),
        (Order::Fortify, 'F', 4),
        (Order::Attack, 'A', 5),
        (Order::Siege, 'I', 6),
        (Order::BoardShip, 'O', 1),
        (Order::Land, 'N', 2),
        (Order::BuildShip, 'U', 3),
    ] {
        assert_eq!(o.keys(), (c, n));
        assert_eq!(Order::from_key(c.to_ascii_lowercase()), Some(o));
        assert_eq!(Order::from_numpad(n), Some(o));
    }
}

// ---------------------------------------------------------------------------------------------
// армия маршала и найм
// ---------------------------------------------------------------------------------------------

#[test]
fn marshal_leads_army_guard_and_full_wagon() {
    let (mut w, k, cap, a) = england();
    let army = w.armies.get(a).unwrap();
    assert_eq!(army.guard, 10);
    assert_eq!(army.food(), 100);
    assert_eq!(army.province, cap);
    assert!(army.squads.is_empty());
    let king = seat_king(&mut w, k);
    assert_eq!(
        w.create_army(t(), kt(), k, king, cap),
        Err(ArmyError::MarshalBusy)
    );
    assert!(army_events(&mut w).contains(&ArmyEvent::Created {
        army: a,
        kingdom: k
    }));
    // чужая провинция
    let fr = kingdom(&w, "France");
    let paris = w.kingdoms[fr].capital.unwrap();
    w.kingdoms[k].treasury.gold = 10_000;
    let m = w
        .hire(t(), k, super::tables::Profession::Marshal, 0)
        .unwrap();
    assert_eq!(
        w.create_army(t(), kt(), k, m, paris),
        Err(ArmyError::NotOwner)
    );
    assert!(w.create_army(t(), kt(), k, m, cap).is_ok());
}

#[test]
fn recruit_costs_gold_food_and_one_villager() {
    let (mut w, k, cap, a) = england();
    let t = t();
    let sw = t.army.u("swordsman");
    let gold = w.kingdoms[k].treasury.gold;
    let food = w.provinces[cap as usize - 1].town.food;
    let pop = w.provinces[cap as usize - 1].town.population();
    w.recruit(t, k, cap, sw, RecruitInto::Army(a)).unwrap();
    assert_eq!(w.kingdoms[k].treasury.gold, gold - 300);
    assert_eq!(w.provinces[cap as usize - 1].town.food, food - 50);
    assert_eq!(w.provinces[cap as usize - 1].town.population(), pop - 1);
    let army = w.armies.get(a).unwrap();
    assert_eq!(
        army.squads,
        vec![Squad {
            unit: sw,
            men: 30,
            xp: 0
        }]
    );
}

#[test]
fn army_holds_nine_squads_and_four_engines() {
    let (mut w, k, cap, a) = england();
    let t = t();
    let militia = t.army.u("militia");
    for _ in 0..ARMY_SQUADS {
        w.recruit(t, k, cap, militia, RecruitInto::Army(a)).unwrap();
    }
    assert_eq!(
        w.recruit(t, k, cap, militia, RecruitInto::Army(a)),
        Err(ArmyError::ArmyFull)
    );
    // машины: Инженерия маршала
    let cat = t.army.u("catapult");
    let opt = w
        .recruit_options(t, k, cap, RecruitInto::Army(a))
        .into_iter()
        .find(|o| o.unit == cat)
        .unwrap();
    assert!(
        opt.blocks.contains(&RecruitBlock::NeedEngineering(2)),
        "{:?}",
        opt.blocks
    );
    w.armies.armies.get_mut(&a).unwrap().bonus.engineering = 2;
    for _ in 0..ARMY_ENGINES {
        w.recruit(t, k, cap, cat, RecruitInto::Army(a)).unwrap();
    }
    assert_eq!(
        w.recruit(t, k, cap, cat, RecruitInto::Army(a)),
        Err(ArmyError::EnginesFull)
    );
    let army = w.armies.get(a).unwrap();
    assert_eq!((army.squads.len(), army.engines.len()), (9, 4));
}

#[test]
fn garrison_six_slots_no_engines() {
    let (mut w, k, cap, _) = england();
    let t = t();
    let militia = t.army.u("militia");
    let have = w.armies.garrison(cap).unwrap().squads.len();
    for _ in have..GARRISON_SLOTS {
        w.recruit(t, k, cap, militia, RecruitInto::Garrison)
            .unwrap();
    }
    assert_eq!(
        w.recruit(t, k, cap, militia, RecruitInto::Garrison),
        Err(ArmyError::GarrisonFull)
    );
    let opts = w.recruit_options(t, k, cap, RecruitInto::Garrison);
    assert!(
        opts.iter().all(|o| !t.army.def(o.unit).siege),
        "машин в гарнизоне нет"
    );
}

#[test]
fn recruit_requirements_buildings_horses_faith() {
    let t = t();
    let mut w = high();
    let k = kingdom(&w, "England");
    w.kingdoms[k].treasury.gold = 1_000_000;
    let cap = w.kingdoms[k].capital.unwrap();
    w.provinces[cap as usize - 1].town.built.clear();
    w.provinces[cap as usize - 1].town.food = 10_000;
    w.provinces[cap as usize - 1].town.pop_milli = 20 * super::town::POP_SCALE;
    let opts = w.recruit_options(t, k, cap, RecruitInto::Garrison);
    let get = |id: &str| opts.iter().find(|o| o.unit == t.army.u(id)).cloned();
    // крестьяне — без казармы
    assert!(get("militia").unwrap().ok());
    let sw = get("swordsman").unwrap();
    assert!(
        sw.blocks
            .contains(&RecruitBlock::NeedBuilding(t.b("training grounds")))
    );
    assert!(
        sw.blocks
            .contains(&RecruitBlock::NeedBuilding(t.b("swordsmith")))
    );
    // с постройками — конница ждёт лошадей
    arm_town(&mut w, t, cap);
    w.refresh(t);
    let horses = t.good("horses").unwrap();
    let opts = w.recruit_options(t, k, cap, RecruitInto::Garrison);
    let cav = opts.iter().find(|o| o.unit == t.army.u("cavalry"));
    if let Some(cav) = cav {
        assert_eq!(
            cav.blocks.contains(&RecruitBlock::NeedGood(horses)),
            !w.kingdoms[k].goods.has(horses)
        );
    }
    w.kingdoms[k].goods.insert(horses);
    let opts = w.recruit_options(t, k, cap, RecruitInto::Garrison);
    if let Some(cav) = opts.iter().find(|o| o.unit == t.army.u("cavalry")) {
        assert!(cav.ok(), "{:?}", cav.blocks);
    }
    // вера: в Антиохии сарацины — местные особые, но держава католическая
    let ant = pid(&w, "Antioch");
    let owner = w.provinces[ant as usize - 1].owner.unwrap();
    w.provinces[ant as usize - 1].owner = Some(k);
    let opts = w.recruit_options(t, k, ant, RecruitInto::Garrison);
    let sar = opts.iter().find(|o| o.unit == t.army.u("saracen")).unwrap();
    assert_eq!(sar.tab, RecruitTab::LocalSpecial);
    assert!(sar.blocks.contains(&RecruitBlock::NeedFaith(Faith::Muslim)));
    w.provinces[ant as usize - 1].owner = Some(owner);
}

#[test]
fn three_tabs_and_double_price_for_local_special() {
    let t = t();
    let mut w = high();
    let boh = pid(&w, "Bohemia");
    let k = w.provinces[boh as usize - 1].owner.unwrap();
    arm_town(&mut w, t, boh);
    w.kingdoms[k].treasury.gold = 1_000_000;
    let opts = w.recruit_options(t, k, boh, RecruitInto::Garrison);
    let tc = opts
        .iter()
        .find(|o| o.unit == t.army.u("teutonic champion"))
        .unwrap();
    assert_eq!(tc.tab, RecruitTab::LocalSpecial);
    assert_eq!(tc.gold, 2 * t.army.def(tc.unit).gold);
    assert_eq!(tc.food, 2 * t.army.def(tc.unit).food);
    let militia = opts.iter().find(|o| o.unit == t.army.u("militia")).unwrap();
    assert_eq!(militia.tab, RecruitTab::Local);
    assert_eq!(militia.gold, 50);
    let tabs: std::collections::BTreeSet<_> = opts.iter().map(|o| o.tab).collect();
    assert!(tabs.contains(&RecruitTab::Local) && tabs.contains(&RecruitTab::LocalSpecial));
    // особые отряды державы — в любом её городе
    let fr = kingdom(&w, "France");
    let paris = w.kingdoms[fr].capital.unwrap();
    arm_town(&mut w, t, paris);
    let opts = w.recruit_options(t, fr, paris, RecruitInto::Garrison);
    let maa = opts
        .iter()
        .find(|o| o.unit == t.army.u("man at arms"))
        .unwrap();
    assert_eq!(maa.tab, RecruitTab::Kingdom);
    assert_eq!(maa.gold, 500);
}

#[test]
fn refill_dilutes_experience_and_doubles_for_foreign() {
    let (mut w, k, cap, a) = england();
    let t = t();
    let sw = t.army.u("swordsman");
    w.recruit(t, k, cap, sw, RecruitInto::Army(a)).unwrap();
    {
        let s = &mut w.armies.armies.get_mut(&a).unwrap().squads[0];
        s.men = 15;
        s.xp = 1000;
    }
    let (gold, food, double) = w.refill_cost(t, k, cap, SquadRef::Army(a, 0)).unwrap();
    assert_eq!((gold, food, double), (150, 25, false));
    let before = w.kingdoms[k].treasury.gold;
    w.refill(t, k, cap, SquadRef::Army(a, 0)).unwrap();
    let s = &w.armies.get(a).unwrap().squads[0];
    assert_eq!((s.men, s.xp), (30, 500));
    assert_eq!(w.kingdoms[k].treasury.gold, before - 150);
    assert_eq!(
        w.refill(t, k, cap, SquadRef::Army(a, 0)),
        Err(ArmyError::NothingToDo)
    );
    // «неродной» отряд (сарацины в Англии) — вдвое
    w.armies.armies.get_mut(&a).unwrap().squads.push(Squad {
        unit: t.army.u("saracen"),
        men: 10,
        xp: 0,
    });
    let (gold, _, double) = w.refill_cost(t, k, cap, SquadRef::Army(a, 1)).unwrap();
    assert!(double);
    assert_eq!(gold, 200 * 20 * 2 / 30 + 1);
}

#[test]
fn garrison_transfers_both_ways() {
    let (mut w, _, cap, a) = england();
    let t = t();
    let g = &mut w.armies.garrisons[cap as usize - 1].squads;
    g.push(Squad::full(&t.army, t.army.u("swordsman")));
    let n = g.len();
    w.from_garrison(a, 0).unwrap();
    assert_eq!(w.armies.get(a).unwrap().squads.len(), 1);
    assert_eq!(w.armies.garrison(cap).unwrap().squads.len(), n - 1);
    w.to_garrison(a, 0).unwrap();
    assert_eq!(w.armies.garrison(cap).unwrap().squads.len(), n);
    assert_eq!(w.to_garrison(a, 0), Err(ArmyError::NoSquad));
}

// ---------------------------------------------------------------------------------------------
// движение
// ---------------------------------------------------------------------------------------------

#[test]
fn speed_is_slowest_squad_and_strategist() {
    let (mut w, _, _, a) = england();
    let t = t();
    let r = w.armies.rules.clone();
    let army = w.armies.get(a).unwrap();
    assert_eq!(army.slowest_walk(&t.army), 70, "гвардия рыцарей");
    add_squads(&mut w, a, &["cavalry"]);
    assert_eq!(w.armies.get(a).unwrap().slowest_walk(&t.army), 70);
    add_squads(&mut w, a, &["militia"]);
    let army = w.armies.get(a).unwrap();
    assert_eq!(army.slowest_walk(&t.army), 30);
    assert_eq!(army.map_speed(&t.army, &r), 30 * r.map_speed_pct / 100);
    w.armies.armies.get_mut(&a).unwrap().bonus.map_speed_pct = 50;
    let army = w.armies.get(a).unwrap();
    assert_eq!(
        army.map_speed(&t.army, &r),
        30 * r.map_speed_pct / 100 * 150 / 100
    );
}

#[test]
fn march_along_line_takes_distance_over_speed() {
    let (mut w, k, cap, a) = england();
    let t = t();
    let provs: Vec<ProvinceId> = w.kingdoms[k].provinces.iter().copied().take(3).collect();
    assert!(provs.contains(&cap) || provs.len() == 3);
    let mut line = vec![cap];
    line.extend(provs.iter().copied().filter(|&p| p != cap).take(2));
    w.set_army_map(line_map(&w, &line, 6000));
    add_squads(&mut w, a, &["militia"]);
    let speed = w.armies.get(a).unwrap().map_speed(&t.army, &w.armies.rules);
    assert_eq!(speed, 60);
    w.order_army(t, a, Order::March, Some(Target::Province(line[2])))
        .unwrap();
    assert_eq!(w.armies.get(a).unwrap().path.len(), 2);
    // 6000 px за 100 с: через 99 с ещё в пути к первой, через 101 с — во второй провинции
    run_secs(&mut w, 99);
    assert_eq!(w.armies.get(a).unwrap().province, cap);
    run_secs(&mut w, 2);
    assert_eq!(w.armies.get(a).unwrap().province, line[1]);
    run_secs(&mut w, 100);
    let army = w.armies.get(a).unwrap();
    assert_eq!(army.province, line[2]);
    assert_eq!(army.state, ArmyState::Idle);
    assert_eq!(army.pos, [(1000 + 12_000) * MPX, 2000 * MPX]);
    let ev = army_events(&mut w);
    assert!(ev.contains(&ArmyEvent::Arrived {
        army: a,
        province: line[2]
    }));
}

#[test]
fn stepping_does_not_depend_on_frame_size() {
    let (mut w1, k, cap, a) = england();
    let t = t();
    let mut line = vec![cap];
    line.extend(
        w1.kingdoms[k]
            .provinces
            .iter()
            .copied()
            .filter(|&p| p != cap)
            .take(2),
    );
    w1.set_army_map(line_map(&w1, &line, 5000));
    w1.order_army(t, a, Order::March, Some(Target::Province(line[2])))
        .unwrap();
    let mut w2 = w1.clone();
    for _ in 0..(40 * 60) {
        w1.advance(t, 16);
    }
    for _ in 0..24 {
        w2.advance(t, 1600);
    }
    w1.take_events();
    w2.take_events();
    assert_eq!(w1.clock.game_ms, w2.clock.game_ms);
    assert_eq!(w1.armies, w2.armies);
}

#[test]
fn mountains_impassable_and_foreign_land_needs_war() {
    let (mut w, k, cap, a) = england();
    let t = t();
    let fr = kingdom(&w, "France");
    let paris = w.kingdoms[fr].capital.unwrap();
    let own2 = w.kingdoms[k]
        .provinces
        .iter()
        .copied()
        .find(|&p| p != cap)
        .unwrap();
    let own3 = w.kingdoms[k]
        .provinces
        .iter()
        .copied()
        .filter(|&p| p != cap)
        .nth(1)
        .unwrap();
    // cap — own2 — paris — own3, и обход cap — own3 через горы
    let mut map = line_map(&w, &[cap, own2, paris, own3], 3000);
    map.links[cap as usize].push(super::army_map::Link {
        to: own3,
        kind: LinkKind::Land,
    });
    map.links[own3 as usize].push(super::army_map::Link {
        to: cap,
        kind: LinkKind::Land,
    });
    map.set_link(cap, own3, LinkKind::Mountain);
    w.set_army_map(map);
    // державе ИИ через Францию без войны нельзя, через горы — тоже
    w.player = None;
    assert_eq!(
        w.order_army(t, a, Order::March, Some(Target::Province(own3))),
        Err(ArmyError::NoPassage)
    );
    w.declare_war(t, k, fr);
    w.order_army(t, a, Order::March, Some(Target::Province(own3)))
        .unwrap();
    let hops: Vec<ProvinceId> = w.armies.get(a).unwrap().path.iter().map(|h| h.to).collect();
    assert_eq!(hops, vec![own2, paris, own3]);
}

#[test]
fn real_politmap_path_two_hops_by_land() {
    let t = t();
    let mut w = high();
    w.init_courts(kt(), wd());
    w.set_army_map(real_map(&w));
    // держава с провинцией в двух и более переходах по своей земле
    let (k, cap, far) = (0..w.kingdoms.len())
        .find_map(|k| {
            let cap = w.kingdoms[k].capital?;
            let far = w.kingdoms[k].provinces.iter().copied().find(|&p| {
                w.army_map()
                    .land_path(cap, p, &|q| w.passable(Some(k), q))
                    .is_some_and(|r| r.len() >= 2)
            })?;
            Some((k, cap, far))
        })
        .expect("держава с провинцией в двух переходах");
    // армию ведёт тест, а не ИИ державы
    w.diplomacy.ai_paused = true;
    let king = seat_king(&mut w, k);
    let a = w.create_army(t, kt(), k, king, cap).unwrap();
    w.order_army(t, a, Order::March, Some(Target::Province(far)))
        .unwrap();
    assert!(w.armies.get(a).unwrap().path.len() >= 2);
    run_secs(&mut w, 900);
    assert_eq!(w.armies.get(a).unwrap().province, far);
}

// ---------------------------------------------------------------------------------------------
// обоз
// ---------------------------------------------------------------------------------------------

#[test]
fn wagon_eats_outside_refills_home_camp_halves() {
    let (mut w, k, cap, a) = england();
    let t = t();
    let fr = kingdom(&w, "France");
    let paris = w.kingdoms[fr].capital.unwrap();
    w.declare_war(t, k, fr);
    w.set_army_map(line_map(&w, &[cap, paris], 600));
    add_squads(&mut w, a, &["swordsman"]);
    w.order_army(t, a, Order::March, Some(Target::Province(paris)))
        .unwrap();
    run_secs(&mut w, 10);
    assert_eq!(w.armies.get(a).unwrap().province, paris);
    let f0 = w.armies.get(a).unwrap().food();
    // отряд + гвардия = 2 едока: единица на отряд за 60 с → 2 за минуту
    run_secs(&mut w, 60);
    assert_eq!(w.armies.get(a).unwrap().food(), f0 - 2);
    w.order_army(t, a, Order::Camp, None).unwrap();
    run_secs(&mut w, 120);
    assert_eq!(
        w.armies.get(a).unwrap().food(),
        f0 - 4,
        "в лагере вдвое меньше"
    );
    // голод
    w.armies.armies.get_mut(&a).unwrap().food_milli = 1000;
    run_secs(&mut w, 60);
    let army = w.armies.get(a).unwrap();
    assert!(army.hungry && army.food() == 0);
    assert!(army_events(&mut w).contains(&ArmyEvent::Starving { army: a }));
    // домой — обоз полон со склада города
    w.order_army(t, a, Order::March, Some(Target::Province(cap)))
        .unwrap();
    let store = w.provinces[cap as usize - 1].town.food;
    run_secs(&mut w, 15);
    assert!(w.armies.get(a).unwrap().in_town, "вошла в свой город");
    w.refill_food(t, a).unwrap();
    let army = w.armies.get(a).unwrap();
    assert_eq!(army.food(), 100);
    assert!(!army.hungry);
    // склад отдал недостающее (такты тем временем доливают урожай)
    assert!(w.provinces[cap as usize - 1].town.food < store);
}

/// `x:5fb4f0`, запись Q38: король (и игрока тоже) с первых секунд стоит армией из одной гвардии у ворот столицы, не
/// внутри; следующие маршалы — рядом, а не на нём.
#[test]
fn realms_start_with_a_marshal_at_the_gate() {
    let t = t();
    let mut w = high();
    w.init_courts(kt(), wd());
    let k = kingdom(&w, "England");
    w.player = Some(k);
    let cap = w.kingdoms[k].capital.unwrap();
    w.set_army_map(line_map(&w, &[cap], 600));
    let ids = w.raise_armies(t, kt(), k);
    assert_eq!(ids.len(), 1, "маршал один");
    let a = w.armies.get(ids[0]).unwrap();
    assert_eq!(a.marshal, w.kingdoms[k].court.first_marshal());
    assert_eq!((a.guard, a.squads.len(), a.engines.len()), (10, 0, 0));
    assert_eq!((a.province, a.in_town), (cap, false));
    let pos = a.pos;
    assert!(w.raise_armies(t, kt(), k).is_empty());
    w.kingdoms[k].treasury.gold = 100_000;
    for _ in 0..2 {
        w.hire(t, k, super::tables::Profession::Marshal, 0).unwrap();
    }
    let more = w.raise_armies(t, kt(), k);
    let mut at: Vec<_> = more.iter().map(|&x| w.armies.get(x).unwrap().pos).collect();
    at.push(pos);
    at.sort();
    at.dedup();
    assert_eq!(at.len(), 3, "никто ни на ком не стоит: {at:?}");
}

#[test]
fn army_enters_and_leaves_own_town() {
    let (mut w, k, cap, a) = england();
    let t = t();
    w.player = Some(k);
    w.kingdoms[k].treasury.gold = 100_000;
    let other = *w.kingdoms[k].provinces.iter().find(|&&p| p != cap).unwrap();
    w.set_army_map(line_map(&w, &[cap, other], 600));
    // в городе маршал нанимает, в поле — нет
    assert_eq!(w.town_visitor(cap), Some(a));
    let sw = w.recruit_options(t, k, cap, RecruitInto::Army(a));
    let sw = sw.iter().find(|o| o.ok()).unwrap().unit;
    w.recruit(t, k, cap, sw, RecruitInto::Army(a)).unwrap();
    let here = w.armies.get(a).unwrap().pos;
    w.order_army(
        t,
        a,
        Order::March,
        Some(Target::Point(cap, [here[0] + 200 * MPX, here[1]])),
    )
    .unwrap();
    assert!(!w.armies.get(a).unwrap().in_town);
    run_secs(&mut w, 30);
    assert_eq!(
        w.recruit(t, k, cap, sw, RecruitInto::Army(a)),
        Err(ArmyError::NotHere)
    );
    // ячейка гостя одна: вторая армия игрока ждёт у ворот
    w.order_army(t, a, Order::March, Some(Target::Province(cap)))
        .unwrap();
    run_secs(&mut w, 30);
    assert_eq!(w.town_visitor(cap), Some(a));
    let m = w.hire(t, k, super::tables::Profession::Marshal, 0).unwrap();
    let b = w.create_army(t, kt(), k, m, cap).unwrap();
    assert!(!w.armies.get(b).unwrap().in_town);
    // в городе обоз не тратится
    let food = w.armies.get(a).unwrap().food_milli;
    run_secs(&mut w, 130);
    assert_eq!(w.armies.get(a).unwrap().food_milli, food);
}

// ---------------------------------------------------------------------------------------------
// приказы, корабли
// ---------------------------------------------------------------------------------------------

#[test]
fn fortify_needs_tactics_ship_needs_admiral_or_port() {
    let (mut w, k, cap, a) = england();
    let t = t();
    assert_eq!(
        w.order_army(t, a, Order::Fortify, None),
        Err(ArmyError::NeedTactics)
    );
    w.armies.armies.get_mut(&a).unwrap().bonus.can_fortify = true;
    w.order_army(t, a, Order::Fortify, None).unwrap();
    assert!(matches!(
        w.armies.get(a).unwrap().state,
        ArmyState::Fortified { .. }
    ));
    w.order_army(t, a, Order::Stop, None).unwrap();
    // корабли
    let other = w.kingdoms[k]
        .provinces
        .iter()
        .copied()
        .find(|&p| p != cap)
        .unwrap();
    let mut map = line_map(&w, &[cap, other], 4000);
    map.coastal[cap as usize] = true;
    map.coastal[other as usize] = true;
    w.set_army_map(map);
    assert_eq!(
        w.order_army(t, a, Order::BuildShip, None),
        Err(ArmyError::NeedAdmiral)
    );
    // ни прибрежной деревни, ни порта
    w.provinces[cap as usize - 1]
        .zones
        .retain(|z| z.kind != super::zones::ZoneKind::Harbor);
    w.provinces[cap as usize - 1].town.built.retain(|&b| {
        !["docks", "harbour", "admiralty"]
            .iter()
            .any(|n| t.building(n) == Some(b))
    });
    assert_eq!(
        w.order_army(t, a, Order::BoardShip, None),
        Err(ArmyError::NeedPort)
    );
    w.armies.armies.get_mut(&a).unwrap().bonus.can_build_ships = true;
    assert_eq!(
        w.order_army(t, a, Order::BuildShip, None),
        Err(ArmyError::NeedCamp)
    );
    w.order_army(t, a, Order::Camp, None).unwrap();
    // построен и занят в тот же миг
    w.order_army(t, a, Order::BuildShip, None).unwrap();
    assert!(w.armies.get(a).unwrap().at_sea);
    w.order_army(t, a, Order::March, Some(Target::Province(other)))
        .unwrap();
    assert_eq!(w.armies.get(a).unwrap().path[0].link, LinkKind::Sea);
    run_secs(&mut w, 40);
    assert_eq!(w.armies.get(a).unwrap().province, other);
    w.order_army(t, a, Order::Land, None).unwrap();
    assert!(!w.armies.get(a).unwrap().at_sea);
    let ev = army_events(&mut w);
    assert!(ev.contains(&ArmyEvent::Landed {
        army: a,
        province: other
    }));
}

// ---------------------------------------------------------------------------------------------
// бой: триггеры и входы
// ---------------------------------------------------------------------------------------------

/// Англия против Франции на графе-линии: армия Англии в столице, французская — в Париже.
pub(super) fn war_line() -> (SimWorld, usize, usize, ProvinceId, ProvinceId, u32, u32) {
    let (mut w, k, cap, a) = england();
    let t = t();
    let fr = kingdom(&w, "France");
    let paris = w.kingdoms[fr].capital.unwrap();
    arm_town(&mut w, t, paris);
    w.declare_war(t, k, fr);
    w.set_army_map(line_map(&w, &[cap, paris], 3000));
    let king = seat_king(&mut w, fr);
    let b = w.create_army(t, kt(), fr, king, paris).unwrap();
    // обе армии — за воротами: гость города с встречными не воюет
    for x in [a, b] {
        w.armies.armies.get_mut(&x).unwrap().in_town = false;
    }
    w.armies.rules.auto_resolve_ms = None;
    // Q21: армия Франции — ИИ; ходы ИИ выключены, чтобы проверять бои по приказам теста
    w.diplomacy.ai_paused = true;
    // Q14 проверяет точки входа боя без расчёта: живой бой Q15 выключен
    w.combat.rules.live = false;
    (w, k, fr, cap, paris, a, b)
}

pub(super) fn battles(w: &SimWorld) -> Vec<(BattleKind, ProvinceId)> {
    w.armies
        .battles
        .values()
        .map(|b| (b.kind, b.province))
        .collect()
}

#[test]
fn meeting_enemy_starts_open_field_battle() {
    let (mut w, _, _, _, paris, a, b) = war_line();
    let t = t();
    w.order_army(t, a, Order::Attack, Some(Target::Army(b)))
        .unwrap();
    run_secs(&mut w, 60);
    assert_eq!(battles(&w), vec![(BattleKind::OpenField, paris)]);
    let bt = w.armies.battles.values().next().unwrap();
    assert_eq!(
        (bt.attackers.clone(), bt.defenders.clone()),
        (vec![a], vec![b])
    );
    assert_eq!(bt.terrain, Terrain::Plain);
    assert!(matches!(
        w.armies.get(a).unwrap().state,
        ArmyState::InBattle(_)
    ));
}

#[test]
fn camp_river_and_sea_battle_kinds() {
    let t = t();
    // лагерь
    let (mut w, _, _, _, _, a, b) = war_line();
    w.order_army(t, b, Order::Camp, None).unwrap();
    w.order_army(t, a, Order::Attack, Some(Target::Army(b)))
        .unwrap();
    run_secs(&mut w, 60);
    assert_eq!(battles(&w)[0].0, BattleKind::CampAssault);
    // укреплённый лагерь
    let (mut w, _, _, _, _, a, b) = war_line();
    w.armies.armies.get_mut(&b).unwrap().bonus.can_fortify = true;
    w.order_army(t, b, Order::Fortify, None).unwrap();
    w.order_army(t, a, Order::Attack, Some(Target::Army(b)))
        .unwrap();
    run_secs(&mut w, 60);
    assert_eq!(battles(&w)[0].0, BattleKind::FortifiedCampAssault);
    // река
    let (mut w, _, _, cap, paris, a, _) = war_line();
    let mut map = w.army_map().clone();
    map.set_link(cap, paris, LinkKind::River);
    w.set_army_map(map);
    w.order_army(t, a, Order::March, Some(Target::Province(paris)))
        .unwrap();
    run_secs(&mut w, 60);
    assert_eq!(battles(&w)[0].0, BattleKind::RiverCross);
    // застигнутый в реке выходит из неё, даже если напали на него (`x:57e850`)
    let (mut w, _, _, cap, paris, a, b) = war_line();
    let mut map = w.army_map().clone();
    map.set_link(cap, paris, LinkKind::River);
    w.set_army_map(map);
    w.order_army(t, a, Order::Attack, Some(Target::Army(b)))
        .unwrap();
    w.order_army(t, b, Order::Attack, Some(Target::Army(a)))
        .unwrap();
    w.armies.armies.get_mut(&a).unwrap().path[0].link = LinkKind::Land;
    run_secs(&mut w, 60);
    let bt = w.armies.battles.values().next().unwrap();
    assert_eq!(bt.kind, BattleKind::RiverCross);
    assert_eq!((&bt.attackers, &bt.defenders), (&vec![b], &vec![a]));
    // море — только автоматически
    let (mut w, _, _, cap, paris, a, b) = war_line();
    let mut map = w.army_map().clone();
    map.coastal[cap as usize] = true;
    map.coastal[paris as usize] = true;
    w.set_army_map(map);
    for x in [a, b] {
        let army = w.armies.armies.get_mut(&x).unwrap();
        army.at_sea = true;
    }
    w.order_army(t, a, Order::March, Some(Target::Province(paris)))
        .unwrap();
    run_secs(&mut w, 60);
    assert_eq!(battles(&w)[0].0, BattleKind::Sea);
    assert!(BattleKind::Sea.auto_only());
}

#[test]
fn town_assault_with_garrison_guard_and_conquest() {
    let (mut w, k, fr, _, paris, a, b) = war_line();
    let t = t();
    // французская армия уходит, Англия штурмует Париж
    w.disband_army(b).unwrap();
    for p in ["stone wall", "palisade", "bulwark"] {
        if let Some(id) = t.building(p) {
            w.provinces[paris as usize - 1]
                .town
                .built
                .retain(|&x| x != id);
        }
    }
    add_squads(&mut w, a, &["swordsman"; 9]);
    w.order_army(t, a, Order::Attack, Some(Target::Province(paris)))
        .unwrap();
    run_secs(&mut w, 60);
    let bt = w.armies.battles.values().next().cloned().expect("штурм");
    assert_eq!(bt.kind, BattleKind::TownAssault);
    assert!(bt.garrison);
    let lvl = w.provinces[paris as usize - 1].town.castle_level();
    assert_eq!(bt.town_guard, 20 * (lvl as i64 + 1));
    assert_eq!(bt.defender_kingdom, Some(fr));
    // заглушка авторасчёта: 9 отрядов мечников сильнее гарнизона
    let winner = w.stub_resolve(t, bt.id).unwrap();
    assert_eq!(winner, Side::Attacker);
    assert_eq!(w.provinces[paris as usize - 1].owner, Some(k));
    assert!(w.armies.garrison(paris).unwrap().squads.is_empty());
    assert!(w.armies.battles.is_empty());
    assert_eq!(w.armies.get(a).unwrap().state, ArmyState::Idle);
}

#[test]
fn siege_needs_walls_and_runs_food_race() {
    let (mut w, _, _, _, paris, a, b) = war_line();
    let t = t();
    w.disband_army(b).unwrap();
    let town = &mut w.provinces[paris as usize - 1].town;
    if !town.has_id(t, "palisade") {
        town.complete(t, t.b("palisade"));
    }
    town.food = 40;
    w.provinces[paris as usize - 1].zones.clear();
    w.order_army(t, a, Order::Siege, Some(Target::Province(paris)))
        .unwrap();
    run_secs(&mut w, 60);
    let bt = w.armies.battles.values().next().cloned().expect("осада");
    assert_eq!(bt.kind, BattleKind::Siege);
    let s = bt.siege.clone().unwrap();
    assert_eq!(s.step, 25, "SiegeSpeed / 2");
    // запас = 40 × 100 = 4000, шаг −25 раз в 0,5 с → 80 с до голода
    assert!(s.supply <= 4000 && s.supply > 0);
    run_secs(&mut w, 85);
    let s = w.armies.battles[&bt.id].siege.clone().unwrap();
    assert!(s.starving);
    assert!(
        army_events(&mut w)
            .iter()
            .any(|e| matches!(e, ArmyEvent::SiegeStarving { .. }))
    );
}

#[test]
fn siege_step_modifiers_fortress_and_logistics() {
    let (mut w, _, fr, _, paris, a, b) = war_line();
    let t = t();
    w.disband_army(b).unwrap();
    let id = w
        .request_battle(t, BattleKind::Siege, paris, vec![a], vec![])
        .unwrap();
    assert_eq!(w.siege_step(t, id), 25);
    w.kingdoms[fr].advantages.insert(Advantage::GreatFortress);
    assert_eq!(w.siege_step(t, id), 25 * 100 / 130);
    w.armies.armies.get_mut(&a).unwrap().bonus.food_use_cut_pct = 50;
    assert_eq!(w.siege_step(t, id), 25 * 150 / 100 * 100 / 130);
}

#[test]
fn plunder_zone_burns_after_plunder_time() {
    let (mut w, k, _, _, paris, a, b) = war_line();
    let t = t();
    w.disband_army(b).unwrap();
    let zi = w.provinces[paris as usize - 1].zones.len();
    assert!(zi > 0);
    w.provinces[paris as usize - 1].zones[0].level = 3;
    w.provinces[paris as usize - 1].zones[0].ruined = 0;
    w.armies.armies.get_mut(&a).unwrap().bonus.plunder_gold = 300;
    let gold = w.kingdoms[k].treasury.gold;
    w.order_army(t, a, Order::Attack, Some(Target::Zone(paris, 0)))
        .unwrap();
    run_secs(&mut w, 60);
    let bt = w.armies.battles.values().next().cloned().expect("грабёж");
    assert_eq!(bt.kind, BattleKind::Plunder);
    assert_eq!(bt.ends_ms, Some(bt.started_ms + 120_000));
    run_secs(&mut w, 125);
    assert!(w.armies.battles.is_empty());
    assert!(w.provinces[paris as usize - 1].zones[0].is_ruined());
    assert!(w.kingdoms[k].treasury.gold >= gold + 300 - 10_000);
    let ev = army_events(&mut w);
    assert!(
        ev.iter()
            .any(|e| matches!(e, ArmyEvent::ZonePlundered { zone: 0, .. }))
    );
}

#[test]
fn reinforce_retreat_and_finish_with_fates() {
    let (mut w, k, fr, cap, paris, a, b) = war_line();
    let t = t();
    let id = w
        .request_battle(t, BattleKind::OpenField, paris, vec![a], vec![b])
        .unwrap();
    // подкрепление
    w.kingdoms[k].treasury.gold = 100_000;
    let m = w.hire(t, k, super::tables::Profession::Marshal, 0).unwrap();
    let c = w.create_army(t, kt(), k, m, cap).unwrap();
    w.reinforce(id, c, Side::Attacker).unwrap();
    assert_eq!(w.armies.battles[&id].attackers, vec![a, c]);
    // отступление одного не кончает бой
    w.retreat(t, c).unwrap();
    assert!(w.armies.battles.contains_key(&id));
    // исход Q15: защитник проиграл, маршал Франции в плену
    let king_fr = w.armies.get(b).unwrap().marshal.unwrap();
    w.finish_battle(t, id, Side::Attacker, &[(b, Fate::Captured)])
        .unwrap();
    assert!(w.armies.battles.is_empty());
    assert!(matches!(
        w.kingdoms[fr].court.get(king_fr).map(|kn| kn.task),
        Some(super::court::Task::Imprisoned { by }) if by == k
    ));
    // армия без маршала — на следующем шаге лагерь наёмников (без отрядов — просто исчезает)
    run_secs(&mut w, 1);
    assert!(w.armies.get(b).is_none());
}

#[test]
fn stub_auto_resolve_after_delay() {
    let (mut w, _, _, _, _, a, b) = war_line();
    let t = t();
    w.armies.rules.auto_resolve_ms = Some(12_000);
    w.combat.rules.live = false;
    add_squads(&mut w, a, &["swordsman"; 3]);
    w.order_army(t, a, Order::Attack, Some(Target::Army(b)))
        .unwrap();
    run_secs(&mut w, 75);
    assert!(w.armies.battles.is_empty());
    assert!(w.armies.get(b).is_none(), "слабейший разбит");
    let ev = army_events(&mut w);
    assert!(ev.iter().any(|e| matches!(
        e,
        ArmyEvent::BattleEnded {
            winner: Side::Attacker,
            ..
        }
    )));
}

// ---------------------------------------------------------------------------------------------
// наёмники, бунтовщики
// ---------------------------------------------------------------------------------------------

#[test]
fn dead_marshal_army_becomes_mercenary_camp() {
    let (mut w, k, cap, a) = england();
    let t = t();
    w.kingdoms[k].treasury.gold = 1_000_000;
    let m = w.hire(t, k, super::tables::Profession::Marshal, 0).unwrap();
    let b = w.create_army(t, kt(), k, m, cap).unwrap();
    add_squads(&mut w, b, &["swordsman", "spearman"]);
    w.set_army_map(line_map(&w, &[cap], 1000));
    w.knight_killed(t, k, m, DeathCause::Battle);
    run_secs(&mut w, 1);
    assert!(w.armies.get(b).is_none());
    // Лагерь мёртвого маршала у столицы. На сшитом потоке (тег `Armies` 10 → 11 при мерже
    // Q14 и Q11) рядом может вырасти и случайный лагерь — берём маршалов по провинции.
    let i = w
        .armies
        .camps
        .iter()
        .position(|c| c.province == cap)
        .expect("лагерь мёртвого маршала не у столицы");
    let camp = w.armies.camps[i].clone();
    assert_eq!(camp.squads.len(), 2);
    // маршал нанимает — только золото, дешевле своей армии
    let gold = w.kingdoms[k].treasury.gold;
    let food = w.provinces[cap as usize - 1].town.food;
    let price = w.hire_mercenary(t, a, camp.id, 0).unwrap();
    assert_eq!(price, 300 * w.armies.rules.merc_price_pct / 100);
    assert_eq!(w.kingdoms[k].treasury.gold, gold - price);
    assert_eq!(w.provinces[cap as usize - 1].town.food, food);
    w.hire_mercenary(t, a, camp.id, 0).unwrap();
    assert!(
        !w.armies.camps.iter().any(|c| c.id == camp.id),
        "лагерь маршала выкуплен"
    );
    assert_eq!(w.armies.get(a).unwrap().squads.len(), 2);
}

#[test]
fn random_mercenary_camps_deterministic() {
    let t = t();
    let mk = || {
        let mut w = high();
        let map = real_map(&w);
        w.set_army_map(map);
        w.armies.rules.merc_spawn_pct = 100;
        w.armies.rules.merc_check_ms = 30_000;
        w
    };
    let mut w1 = mk();
    let mut w2 = mk();
    w1.run_ticks(t, 12);
    w2.run_ticks(t, 12);
    assert!(!w1.armies.camps.is_empty());
    assert_eq!(w1.armies.camps, w2.armies.camps);
    let c = &w1.armies.camps[0];
    assert!((2..=5).contains(&c.squads.len()));
}

#[test]
fn rebel_army_without_marshal_hostile_to_its_kingdom() {
    let (mut w, k, cap, a) = england();
    let t = t();
    let r = w
        .spawn_rebel_army(
            t,
            cap,
            5,
            RebelTag {
                against: k,
                loyalist: false,
                famous: false,
                patron: None,
            },
        )
        .unwrap();
    let rebels = w.armies.get(r).unwrap().clone();
    assert_eq!(
        (rebels.owner, rebels.marshal, rebels.squads.len()),
        (None, None, 5)
    );
    assert_eq!(rebels.guard, 0);
    let mine = w.armies.get(a).unwrap();
    assert!(w.hostile(mine, &rebels));
    let fr = kingdom(&w, "France");
    let paris = w.kingdoms[fr].capital.unwrap();
    let king = seat_king(&mut w, fr);
    let f = w.create_army(t, kt(), fr, king, paris).unwrap();
    assert!(!w.hostile(w.armies.get(f).unwrap(), &rebels));
    // бунтовщики не «осиротеют» — маршала у них нет по определению
    run_secs(&mut w, 1);
    assert!(w.armies.get(r).is_some());
}

// ---------------------------------------------------------------------------------------------
// сохранение
// ---------------------------------------------------------------------------------------------

#[test]
fn armies_survive_save_and_load() {
    let (mut w, _, _, a) = war_line_moving();
    let t = t();
    run_secs(&mut w, 5);
    let json = SaveGame::capture(&w, "q14", false).to_json();
    let back = SaveGame::from_json(&json).unwrap();
    assert_eq!(back.world.armies, w.armies);
    let mut w2 = back.world;
    w2.set_army_map(w.army_map().clone());
    run_secs(&mut w, 30);
    run_secs(&mut w2, 30);
    w.take_events();
    w2.take_events();
    assert_eq!(w2.armies.get(a), w.armies.get(a));
    let _ = t;
}

fn war_line_moving() -> (SimWorld, usize, ProvinceId, u32) {
    let (mut w, k, cap, a) = england();
    let t = t();
    let mut line = vec![cap];
    line.extend(
        w.kingdoms[k]
            .provinces
            .iter()
            .copied()
            .filter(|&p| p != cap)
            .take(1),
    );
    w.set_army_map(line_map(&w, &line, 4000));
    add_squads(&mut w, a, &["swordsman"]);
    w.order_army(t, a, Order::March, Some(Target::Province(line[1])))
        .unwrap();
    (w, k, cap, a)
}

/// Сетка 40 × 4: слева провинция `a`, справа `b` (граница на клетке 20).
fn two_province_nav(a: ProvinceId, b: ProvinceId) -> super::army_nav::NavGrid {
    let side = 40;
    super::army_nav::NavGrid {
        side,
        prov: (0..side * side)
            .map(|i| if i % side < 20 { a } else { b })
            .collect(),
        river: vec![false; side * side],
    }
}

/// Корабль Адмирала (`x:5620a0`, приказ 0x4e): из лагеря не дальше 64 px от воды, где угодно на берегу.
#[test]
fn admirals_build_ships_only_beside_the_water() {
    let t = t();
    let (mut w, _, cap, a) = england();
    let mut map = line_map(&w, &[cap], 1000);
    // суша — столбцы 0…19, море — с 20-го
    map.nav = Some(two_province_nav(cap, super::army_nav::BLOCKED as ProvinceId));
    map.water = Some(two_province_nav(
        super::army_nav::BLOCKED as ProvinceId,
        super::army_nav::NO_PROVINCE as ProvinceId,
    ));
    w.set_army_map(map);
    let shore = 20 * super::army_nav::NAV_PX;
    let mut at = |x: i64| {
        let m = w.armies.armies.get_mut(&a).unwrap();
        (m.pos, m.at_sea, m.in_town) = ([x * MPX, 640 * MPX], false, false);
        m.bonus.can_build_ships = true;
        w.order_army(t, a, Order::Camp, None).unwrap();
        w.order_army(t, a, Order::BuildShip, None)
            .map(|()| w.armies.get(a).unwrap().pos)
    };
    assert_eq!(at(shore - 65), Err(ArmyError::NoWater));
    let ship = at(shore - 64).unwrap();
    assert_eq!(ship[0], (shore + super::army_nav::NAV_PX / 2) * MPX);
    // ушли на берег — корабля больше нет: строить снова
    w.order_army(t, a, Order::Land, None).unwrap();
    assert!(!w.armies.get(a).unwrap().at_sea);
    assert_eq!(
        w.order_army(t, a, Order::BuildShip, None),
        Err(ArmyError::NeedCamp)
    );
}

/// ПКМ по полю: армия доходит до самой точки — в своей провинции и в чужой мирной (игрок).
#[test]
fn player_marches_to_any_point_even_in_neutral_land() {
    let t = t();
    let (mut w, k, cap, a) = england();
    let fr = kingdom(&w, "France");
    let paris = w.kingdoms[fr].capital.unwrap();
    let mut map = line_map(&w, &[cap, paris], 1000);
    map.nav = Some(two_province_nav(cap, paris));
    w.set_army_map(map);
    w.player = Some(k);
    w.armies.armies.get_mut(&a).unwrap().pos = [1000 * MPX, 1000 * MPX];
    let here = Target::Point(cap, [700 * MPX, 640 * MPX]);
    w.order_army(t, a, Order::March, Some(here)).unwrap();
    let from = w.armies.get(a).unwrap().pos;
    run_secs(&mut w, 1);
    assert_ne!(w.armies.get(a).unwrap().pos, from, "армия пошла сразу");
    run_secs(&mut w, 60);
    let x = w.armies.get(a).unwrap();
    assert_eq!((x.pos, x.province), ([700 * MPX, 640 * MPX], cap));
    assert_eq!(x.state, ArmyState::Idle);

    // мирная Франция: игрока пускают, провинция армии меняется на границе
    let there = Target::Point(paris, [2000 * MPX, 640 * MPX]);
    w.order_army(t, a, Order::March, Some(there)).unwrap();
    let hops: Vec<_> = w.armies.get(a).unwrap().path.iter().map(|h| h.to).collect();
    assert_eq!(hops, vec![paris, paris]);
    run_secs(&mut w, 200);
    let x = w.armies.get(a).unwrap();
    assert_eq!((x.pos, x.province), ([2000 * MPX, 640 * MPX], paris));

    // держава ИИ чужую мирную землю не топчет
    w.player = None;
    assert!(!w.at_war(k, fr));
    let x = w.armies.armies.get_mut(&a).unwrap();
    (x.pos, x.province) = ([700 * MPX, 640 * MPX], cap);
    assert_eq!(
        w.order_army(t, a, Order::March, Some(there)),
        Err(ArmyError::NoPassage)
    );
}
