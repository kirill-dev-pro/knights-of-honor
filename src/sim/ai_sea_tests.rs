//! ИИ на море (Q32): морские соседки на настоящей карте, дорога «суша — корабль — суша», поездка армии ИИ
//! со своего берега на свой и на вражеский, пристани, поведение на корабле.

use super::SimEvent;
use super::ai::{AiDifficulty, AiKingdom, Mission};
use super::ai_military::MarshalAct;
use super::ai_tests::{live, real_map, run_min};
use super::army::{ArmyEvent, Order, Target};
use super::army_map::{
    LinkKind, REL_LAND, REL_LAND2, REL_SEA, REL_SEA2, SEA_NEAR_PX, SeaLink, dist_mpx,
};
use super::army_tests::{add_squads, line_map, war_line};
use super::army_world::ArmyError;
use super::rng::SimRng;
use super::tables::Difficulty;
use super::tests::t;
use super::world::SimWorld;
use super::zones::{Zone, ZoneKind};
use crate::data::politmap::ProvinceId;
use crate::data::world::Period;

const KENT: ProvinceId = 97;
const FLANDERS: ProvinceId = 27;

/// Два берега: Англия на одном, Франция на другом, по суше не дойти. Пристань есть у обоих.
fn two_shores() -> (SimWorld, usize, usize, ProvinceId, ProvinceId, u32) {
    let (mut w, k, fr, cap, paris, a, b) = war_line();
    w.disband_army(b).unwrap();
    w.player = None;
    let mut map = line_map(&w, &[cap, paris], 3000);
    for (p, q) in [(cap, paris), (paris, cap)] {
        map.links[p as usize].clear();
        map.coastal[p as usize] = true;
        let at = map.camp[p as usize].unwrap();
        map.berth[p as usize] = Some([at[0], at[1] + 500 * super::army::MPX]);
        map.seas[p as usize].push(SeaLink { to: q, cost: 2 });
    }
    w.set_army_map(map);
    for p in [cap, paris] {
        let zones = &mut w.provinces[p as usize - 1].zones;
        zones.retain(|z| z.kind != ZoneKind::Harbor);
        zones.push(Zone::new(ZoneKind::Harbor, 1));
    }
    w.ai.kingdoms = vec![AiKingdom::default(); w.kingdoms.len()];
    (w, k, fr, cap, paris, a)
}

/// Ход ИИ раз в пять секунд, пока армия `a` едет; возвращает события армии.
fn travel(w: &mut SimWorld, k: usize, a: u32, secs: u64) -> Vec<ArmyEvent> {
    let mut out = Vec::new();
    for _ in 0..secs / 5 {
        w.ai_continue_trip(t(), k, a);
        super::army_tests::run_secs(w, 5);
        out.extend(w.take_events().into_iter().filter_map(|e| match e {
            SimEvent::Army(e) => Some(e),
            _ => None,
        }));
        if w.ai_trip(k, a).is_none() {
            break;
        }
    }
    out
}

#[test]
fn sea_neighbours_of_the_real_map() {
    let (map, _) = real_map();
    let mut n = 0;
    for (p, seas) in map.seas.iter().enumerate() {
        for l in seas {
            let q = l.to as usize;
            assert!(map.coastal[p] && map.coastal[q]);
            assert!(map.seas[q].contains(&SeaLink {
                to: p as ProvinceId,
                cost: l.cost
            }));
            let (a, b) = (map.camp[p].unwrap(), map.camp[q].unwrap());
            assert!(dist_mpx(a, b) <= (SEA_NEAR_PX + 1) * super::army::MPX);
            n += 1;
        }
    }
    println!("морских соседств {}", n / 2);
    assert!(n / 2 > 300, "{n}");
    // Ла-Манш — короткое море, Корсика — остров: только морем
    let link = |a: ProvinceId, b| map.seas[a as usize].iter().find(|l| l.to == b).copied();
    // причал — своя земля у самого рейда; дальше — лишь пять провинций с узким выходом к воде
    let mut far = 0;
    for (p, q) in map.quay.iter().enumerate() {
        let Some(q) = q else { continue };
        let nav = map.nav.as_ref().unwrap();
        assert_eq!(nav.province_at(*q), Some(p as ProvinceId));
        let px = dist_mpx(*q, map.berth[p].unwrap()) / super::army::MPX;
        far += (px > 400) as u32;
        assert!(px < 2500, "{p}: {px}");
    }
    assert!(map.quay.iter().flatten().count() > 90);
    assert!(far <= 5, "{far}");
    assert!(link(KENT, FLANDERS).unwrap().cost < 3);
    assert!(map.links[41].is_empty() && !map.seas[41].is_empty());
}

#[test]
fn relation_matrix_is_floyd_with_first_hop_flags() {
    let (w, ..) = war_line();
    let ps: Vec<ProvinceId> = (1..=5).collect();
    let mut map = line_map(&w, &ps, 2000);
    // 1 — 2 — 3 по суше, 3 ~ 4 коротким морем, 4 ~ 5 дальним
    for (a, b, cost) in [(3, 4, 2), (4, 5, 6)] {
        for (p, q) in [(a, b), (b, a)] {
            map.links[p as usize].retain(|l| l.to != q);
            map.seas[p as usize].push(SeaLink { to: q, cost });
        }
    }
    map.finish();
    assert_eq!(map.relation(1, 2), REL_LAND);
    assert_eq!(map.relation(1, 3), REL_LAND2);
    assert_eq!(map.relation(3, 4), REL_SEA);
    assert_eq!(map.relation(4, 3), REL_SEA);
    assert_eq!(map.relation(2, 4), REL_SEA2);
    // через две и дальнее море — никак
    assert_eq!(map.relation(1, 4), 0);
    assert_eq!(map.relation(4, 5), 0);
    assert_eq!(map.relation(3, 5), 0);
}

#[test]
fn route_takes_the_ship_where_it_is_cheaper() {
    let (w, ..) = war_line();
    let ps: Vec<ProvinceId> = (1..=5).collect();
    let mut map = line_map(&w, &ps, 2000);
    for (p, q) in [(1, 5), (5, 1)] {
        map.seas[p].push(SeaLink { to: q, cost: 3 });
    }
    let all = |_| true;
    let r = map.routes(1, false, &all, &all);
    assert_eq!((r.cost(5), r.cost(4)), (Some(3), Some(3)));
    assert_eq!(r.to(5).unwrap(), [(5, LinkKind::Sea)]);
    // при равной цене — короче: 4 — по суше, а не через 5
    assert_eq!(r.to(4).unwrap().len(), 3);
    // пристани нет — пешком, а с корабля она не нужна
    let r = map.routes(1, false, &all, &|_| false);
    assert_eq!((r.cost(5), r.to(5).unwrap().len()), (Some(4), 4));
    let r = map.routes(1, true, &all, &|_| false);
    assert_eq!(r.to(5).unwrap(), [(5, LinkKind::Sea)]);
    // чужой берег закрыт
    let r = map.routes(1, false, &|p| p != 5, &all);
    assert!(r.to(5).is_none());
}

#[test]
fn ai_ferries_army_to_the_other_shore_and_back() {
    let (mut w, k, fr, cap, paris, a) = two_shores();
    w.ai.kingdoms[k].missions = vec![(
        a,
        Mission::Invade {
            enemy: fr,
            target: paris,
        },
    )];
    w.ai_go(t(), k, a, paris).unwrap();
    let x = w.armies.get(a).unwrap();
    assert!(x.at_sea && x.is_marching());
    assert_eq!(w.ai_trip(k, a), Some(paris));
    let ev = travel(&mut w, k, a, 400);
    assert!(ev.contains(&ArmyEvent::Embarked { army: a }), "{ev:?}");
    assert!(ev.contains(&ArmyEvent::Landed {
        army: a,
        province: paris
    }));
    let x = w.armies.get(a).unwrap();
    assert_eq!((x.at_sea, x.province), (false, paris));
    assert_eq!((w.ai.stats.boardings, w.ai.stats.landings), (1, 1));
    // домой: своя пристань не нужна, хватает чужой прибрежной деревни
    w.ai.set_mission(k, a, Mission::Recall);
    w.ai_go(t(), k, a, cap).unwrap();
    travel(&mut w, k, a, 400);
    let x = w.armies.get(a).unwrap();
    assert_eq!((x.at_sea, x.province), (false, cap));
}

#[test]
fn trip_ends_when_the_target_is_lost() {
    let (mut w, k, fr, _, paris, a) = two_shores();
    w.ai.set_mission(
        k,
        a,
        Mission::Invade {
            enemy: fr,
            target: paris,
        },
    );
    w.ai_go(t(), k, a, paris).unwrap();
    // провинцию взял кто-то третий
    let other = (0..w.kingdoms.len()).find(|&x| x != k && x != fr).unwrap();
    w.provinces[paris as usize - 1].owner = Some(other);
    w.ai_continue_trip(t(), k, a);
    assert_eq!(w.ai_trip(k, a), None);
}

#[test]
fn boarding_needs_harbour_village_or_port() {
    let (mut w, _, _, cap, _, a) = two_shores();
    let town = &mut w.provinces[cap as usize - 1].town;
    town.built.retain(|&b| {
        !super::army::PORTS
            .iter()
            .any(|n| t().building(n) == Some(b))
    });
    let village = |w: &mut SimWorld| {
        w.provinces[cap as usize - 1]
            .zones
            .last_mut()
            .unwrap()
            .ruin();
    };
    let mut ruined = w.clone();
    village(&mut ruined);
    assert_eq!(
        ruined.order_army(t(), a, Order::BoardShip, None),
        Err(ArmyError::NeedPort)
    );
    w.order_army(t(), a, Order::BoardShip, None).unwrap();
}

#[test]
fn aboard_ai_neither_camps_nor_recruits() {
    let (mut w, k, fr, _, paris, a) = two_shores();
    add_squads(&mut w, a, &["swordsman", "swordsman"]);
    let d = AiDifficulty::of(t(), Difficulty::Normal);
    let mut rng = SimRng::new(1);
    w.ai.set_mission(
        k,
        a,
        Mission::Invade {
            enemy: fr,
            target: paris,
        },
    );
    w.order_army(t(), a, Order::BoardShip, None).unwrap();
    let opts = w.ai_marshal_options(t(), &d, k, a, &mut rng);
    assert!(!opts.is_empty());
    for (_, act) in &opts {
        assert!(matches!(act, MarshalAct::GoTo(_)), "{act:?}");
    }
    assert!(opts.iter().any(|x| x.1 == MarshalAct::GoTo(paris)));
}

/// Корабль огибает сушу и приходит точно на рейд (настоящая карта: Корсика — Венеция вокруг Италии).
#[test]
fn ship_order_goes_round_italy() {
    let mut w = live(Period::High, 1, Difficulty::Normal);
    let k = w.player.unwrap();
    let a = w.armies.of_kingdom(k).next().map(|a| a.id);
    let a = a.unwrap_or_else(|| {
        let marshal = w.kingdoms[k].court.first_marshal().unwrap();
        let cap = w.kingdoms[k].capital.unwrap();
        w.create_army(t(), &super::ai_tests::kt(), k, marshal, cap)
            .unwrap()
    });
    let map = w.army_map().clone();
    let venice = w.provinces.iter().find(|p| p.key == "Venice").unwrap().id;
    let x = w.armies.armies.get_mut(&a).unwrap();
    (x.at_sea, x.in_town, x.province) = (true, false, 41);
    x.pos = map.berth[41].unwrap();
    w.order_army(t(), a, Order::March, Some(Target::Province(venice)))
        .unwrap();
    let x = w.armies.get(a).unwrap();
    assert!(x.path.len() > 3, "{:?}", x.path);
    assert!(x.path.iter().all(|h| h.link == LinkKind::Sea));
    assert_eq!(
        x.path.last().unwrap().pt,
        map.berth[venice as usize].unwrap()
    );
    let len: i64 = (std::iter::once(x.pos).chain(x.path.iter().map(|h| h.pt)))
        .collect::<Vec<_>>()
        .windows(2)
        .map(|s| dist_mpx(s[0], s[1]))
        .sum();
    let straight = dist_mpx(x.pos, map.berth[venice as usize].unwrap());
    assert!(len > 2 * straight, "{len} против {straight}");
}

/// За час кампании корабли ИИ ходят, и никто не остаётся в море без дела.
#[test]
fn ai_fleets_sail_in_a_campaign() {
    let mut w = live(Period::High, 3, Difficulty::Normal);
    w.player = None;
    let mut idle = std::collections::BTreeMap::new();
    let mut worst = 0;
    for _ in 0..60 {
        run_min(&mut w, 1);
        idle.retain(|a, _| w.armies.get(*a).is_some_and(|a| a.at_sea));
        for a in w.armies.armies.values().filter(|a| a.at_sea) {
            let n: &mut u32 = idle.entry(a.id).or_default();
            *n = if a.is_marching() || a.in_battle().is_some() {
                0
            } else {
                *n + 1
            };
            worst = worst.max(*n);
        }
    }
    let s = &w.ai.stats;
    println!(
        "посадок {}, высадок {}, без дела до {worst} мин",
        s.boardings, s.landings
    );
    assert!(s.boardings > 3 && s.landings > 3, "{s:?}");
    assert!(worst <= 2, "армия стоит в море {worst} мин");
}
