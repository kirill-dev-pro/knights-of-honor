//! Граф карты для армий (Q14): из соседства политкарты и сеток `.dt` стратегической карты строит
//! [`ArmyMap`] ядра и ставит его в мир (каждый раз, когда у мира графа нет: новая партия, загрузка).
//!
//! * точка стоянки — у ворот замка: `castle_pt × 16 + 8` и на 178 мировых px ниже (страт-px 100,
//!   как у заглушки Q3b и на скриншоте 22);
//! * переход между соседями — отрезок «замок → замок», по нему шаг в 16 px:
//!   * **горы** (флаг `MOUNTAIN_LINKS`): ≥ 60 % точек на скальных / снежных текстурах — переход
//!     непроходим (армия идёт в обход; отчёт §«Армия»: «горы непроходимы»);
//!   * **большая река** (флаг `RIVER_BIG`): отрезок пересекает клетку `wrivers` medium / forks
//!     (тайлы 17…52; thin 1…16 — броды) — переход `River`, враг на том берегу даёт бой на переправе;
//! * сетка путей (`ArmyMap::nav`, клетка 64 px): вода (≥ половины клетки) скалы и пики (`obj_wmount*`) непроходимы, большие
//!   реки — переправа, остальное — провинция клетки; по ней армия идёт к любой точке карты;
//! * море (Q32): такая же сетка для кораблей (`ArmyMap::water`) и морские соседки провинций (`ArmyMap::seas`);
//! * побережье — провинция, у которой есть клетка `wshores` (клетка 64 px) в пределах соседних 16-px
//!   клеток суши;
//! * местность провинции (для типа боя) — по текстурам и деревьям в квадрате 41 × 41 клетки у замка.

use bevy::prelude::*;

use super::load::{GameData, Politmap};
use super::sim::SimWorldRes;
use super::strat::StratWorld;
use crate::data::politmap::ProvinceId;
use crate::data::strat::StratDefs;
use crate::data::worldmap::{CELL_PX, CELLS, WorldGrids};
use crate::sim::army::{MPX, Terrain};
use crate::sim::army_map::{ArmyMap, LinkKind};
use crate::sim::army_nav::{BLOCKED, NAV_PX, NO_PROVINCE, NavGrid};
use crate::view::strat::castle_world;

/// Смещение стоянки от точки замка, мировые px (страт-px 100 × 16 / 9).
pub const CAMP_DY: f32 = 178.0;
/// Доля скальных точек отрезка, с которой переход — горы.
const MOUNTAIN_SHARE_PCT: usize = 60;
/// Тайлы `wrivers` больших рек (medium 17…28, forks 29…52).
const RIVER_BIG: std::ops::RangeInclusive<u8> = 17..=52;

/// Доля скальных вершин, с которой клетка сетки путей непроходима.
const ROCK_CELL_PCT: usize = 60;

/// Радиус подошвы нарисованной горы, мировые px (спрайт ≈ 130 страт-px шириной).
const PEAK_R: f32 = 60.0;

/// Корабль на рейде: сколько клеток воды вокруг и как далеко от стоянки его ищут, клетки 16 px (Q30).
const BERTH_CLEAR: i64 = 4;
const BERTH_REACH: i64 = 300;

/// Готовый граф (строится один раз на карту).
#[derive(Resource, Clone)]
pub struct ArmyMapRes(pub ArmyMap);

/// Номера скальных и снежных текстур (`strat.json` `terrain[].name`).
fn rock_textures(defs: &StratDefs) -> Vec<u8> {
    defs.terrain
        .iter()
        .filter(|(_, t)| {
            let n = t.name.to_ascii_lowercase();
            (n.contains("rock") && !n.contains("grass")) || n.starts_with("snow")
        })
        .filter_map(|(k, _)| k.parse().ok())
        .collect()
}

/// Нарисованные горы (`obj_wmount*`): точки объектов, мировые px.
fn peaks(defs: &StratDefs) -> Vec<Vec2> {
    let mount: Vec<bool> = defs
        .object_names
        .iter()
        .map(|n| n.starts_with("obj_wmount"))
        .collect();
    defs.objects
        .iter()
        .filter(|o| mount.get(o[0] as usize).copied().unwrap_or(false))
        .map(|o| Vec2::new(o[1] as f32, o[2] as f32))
        .collect()
}

/// Точка стоянки у замка (мировые px).
pub fn camp_world(data: &GameData, id: ProvinceId) -> Option<Vec2> {
    data.world
        .province(id)
        .map(|p| castle_world(p.castle_pt) + Vec2::new(0.0, CAMP_DY))
}

/// Граф армий по данным карты.
pub fn build(data: &GameData, pm: &Politmap, grids: &WorldGrids, defs: &StratDefs) -> ArmyMap {
    let n = pm.adjacency.len();
    let camps: Vec<Option<[i64; 2]>> = (0..n)
        .map(|i| camp_world(data, i as ProvinceId).map(|v| [v.x as i64, v.y as i64]))
        .collect();
    let castles: Vec<Option<Vec2>> = (0..n)
        .map(|i| {
            data.world
                .province(i as ProvinceId)
                .map(|p| castle_world(p.castle_pt))
        })
        .collect();
    let mut map = ArmyMap::from_points(&pm.adjacency, &camps);
    let rock = rock_textures(defs);
    for (a, nb) in pm.adjacency.iter().enumerate() {
        for &b in nb {
            if (b as usize) <= a {
                continue;
            }
            let (Some(pa), Some(pb)) = (castles[a], castles.get(b as usize).copied().flatten())
            else {
                continue;
            };
            let kind = link_kind(grids, &rock, pa, pb);
            if kind != LinkKind::Land {
                map.set_link(a as ProvinceId, b, kind);
            }
        }
    }
    let px: Vec<_> = castles
        .iter()
        .map(|c| c.map(|v| [v.x as i64, v.y as i64]))
        .collect();
    add_sea(&mut map, grids, &px);
    for (p, castle) in castles.iter().enumerate() {
        if let Some(c) = castle {
            map.terrain[p] = terrain_at(grids, &rock, *c);
        }
    }
    map.nav = Some(nav_grid(grids, &rock, &peaks(defs)));
    map.find_quays();
    map
}

/// Побережья, рейды, сетка моря и морские соседки; `castles` — замки, мировые px.
pub(crate) fn add_sea(map: &mut ArmyMap, grids: &WorldGrids, castles: &[Option<[i64; 2]>]) {
    // побережье: клетки берега (64 px) → провинции суши под ними и рядом
    let side = grids.shores.side;
    for sy in 0..side {
        for sx in 0..side {
            if grids.shores.get(sx, sy) == 0 {
                continue;
            }
            for dy in -1..5i64 {
                for dx in -1..5i64 {
                    let (cx, cy) = (sx as i64 * 4 + dx, sy as i64 * 4 + dy);
                    if let Some(p) = grids.realms.province(cx, cy)
                        && let Some(c) = map.coastal.get_mut(p as usize)
                    {
                        *c = true;
                    }
                }
            }
        }
    }
    for p in 0..map.camp.len() {
        if map.coastal[p]
            && let Some(camp) = map.camp[p]
        {
            map.berth[p] = berth(grids, camp.map(|v| v / MPX / CELL_PX as i64))
                .map(|c| c.map(|v| (v * CELL_PX as i64 + CELL_PX as i64 / 2) * MPX));
        }
    }
    map.water = Some(water_grid(grids));
    // вода у берега каждой провинции
    let mut shores = vec![Vec::new(); map.camp.len()];
    let half = CELL_PX as i64 / 2;
    for y in 0..CELLS as i64 {
        for x in 0..CELLS as i64 {
            if !grids.realms.is_sea(x, y) {
                continue;
            }
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                if let Some(p) = grids.realms.province(x + dx, y + dy)
                    && let Some(s) = shores.get_mut(p as usize)
                {
                    s.push([x, y].map(|v| v * CELL_PX as i64 + half));
                }
            }
        }
    }
    map.link_seas(castles, &shores);
}

/// Рейд провинции: ближайшая к стоянке клетка моря, вокруг которой на [`BERTH_CLEAR`] клеток — вода (Q30).
fn berth(grids: &WorldGrids, camp: [i64; 2]) -> Option<[i64; 2]> {
    let clear = |x: i64, y: i64| {
        let k = BERTH_CLEAR;
        // за краем мира — тоже «море», но кораблям там не место
        let inside = k..CELLS as i64 - k;
        inside.contains(&x)
            && inside.contains(&y)
            && (-k..=k).step_by(k as usize).all(|dy| {
                (-k..=k)
                    .step_by(k as usize)
                    .all(|dx| grids.realms.is_sea(x + dx, y + dy))
            })
    };
    let mut best: Option<(i64, [i64; 2])> = None;
    for r in 0..BERTH_REACH {
        // кольца растут, пока на них может найтись клетка ближе найденной
        if best.is_some_and(|(d, _)| r * r > d) {
            break;
        }
        for i in -r..=r {
            for [dx, dy] in [[i, -r], [i, r], [-r, i], [r, i]] {
                let (d, at) = (dx * dx + dy * dy, [camp[0] + dx, camp[1] + dy]);
                if best.is_none_or(|(b, _)| d < b) && clear(at[0], at[1]) {
                    best = Some((d, at));
                }
            }
        }
    }
    best.map(|(_, at)| at)
}

/// Сетка путей для тестов ядра: скалы и пики — из `strat.json`.
#[cfg(test)]
pub(crate) fn test_nav(grids: &WorldGrids, strat: &[u8]) -> NavGrid {
    let defs = StratDefs::from_json(strat).unwrap();
    nav_grid(grids, &rock_textures(&defs), &peaks(&defs))
}

/// Сетка путей: клетка 64 px = 4 × 4 клетки провинций, клетка `wrivers` той же стороны.
fn nav_grid(grids: &WorldGrids, rock: &[u8], peaks: &[Vec2]) -> NavGrid {
    let k = NAV_PX as usize / CELL_PX as usize;
    let side = CELLS / k;
    let mut prov = Vec::with_capacity(side * side);
    let mut river = Vec::with_capacity(side * side);
    for y in 0..side {
        for x in 0..side {
            let (mut sea, mut rocky) = (0, 0);
            let mut land: Vec<(ProvinceId, u32)> = Vec::new();
            for dy in 0..k {
                for dx in 0..k {
                    let (cx, cy) = (x * k + dx, y * k + dy);
                    if grids.realms.is_sea(cx as i64, cy as i64) {
                        sea += 1;
                    } else if let Some(p) = grids.realms.province(cx as i64, cy as i64) {
                        match land.iter_mut().find(|l| l.0 == p) {
                            Some(l) => l.1 += 1,
                            None => land.push((p, 1)),
                        }
                    }
                    if rock.contains(&grids.textures.get(cx, cy)) {
                        rocky += 1;
                    }
                }
            }
            let all = k * k;
            prov.push(if sea * 2 >= all || rocky * 100 >= all * ROCK_CELL_PCT {
                BLOCKED
            } else {
                land.iter()
                    .max_by_key(|l| (l.1, std::cmp::Reverse(l.0)))
                    .map_or(NO_PROVINCE, |l| l.0)
            });
            river.push(RIVER_BIG.contains(&grids.rivers.get(x, y)));
        }
    }
    // нарисованные горы: клетки под подошвой пика
    let cell = NAV_PX as f32;
    let reach = (PEAK_R / cell).ceil() as i64;
    for &c in peaks {
        let (px, py) = ((c.x / cell) as i64, (c.y / cell) as i64);
        for y in py - reach..=py + reach {
            for x in px - reach..=px + reach {
                let mid = (Vec2::new(x as f32, y as f32) + 0.5) * cell;
                let inside = (0..side as i64).contains(&x) && (0..side as i64).contains(&y);
                if inside && mid.distance(c) < PEAK_R {
                    prov[y as usize * side + x as usize] = BLOCKED;
                }
            }
        }
    }
    NavGrid { side, prov, river }
}

/// Сетка моря (Q32): вода — клетка, где моря не меньше половины; где есть и суша — «река» (дороже,
/// срезать по ней нельзя).
pub fn water_grid(grids: &WorldGrids) -> NavGrid {
    let k = NAV_PX as usize / CELL_PX as usize;
    let side = CELLS / k;
    let sea: Vec<usize> = (0..side * side)
        .map(|i| {
            let (x, y) = (i % side * k, i / side * k);
            (0..k * k)
                .filter(|j| grids.realms.is_sea((x + j % k) as i64, (y + j / k) as i64))
                .count()
        })
        .collect();
    NavGrid {
        side,
        prov: (sea.iter())
            .map(|&s| if s * 2 >= k * k { NO_PROVINCE } else { BLOCKED })
            .collect(),
        river: sea.iter().map(|&s| s < k * k).collect(),
    }
}

/// Тип перехода по отрезку между замками.
fn link_kind(grids: &WorldGrids, rock: &[u8], a: Vec2, b: Vec2) -> LinkKind {
    let len = (b - a).length();
    let steps = ((len / CELL_PX as f32) as usize).max(1);
    let mut rocky = 0;
    let mut big_river = false;
    for i in 0..=steps {
        let p = a + (b - a) * (i as f32 / steps as f32);
        let (vx, vy) = (
            (p.x / CELL_PX as f32).round() as usize,
            (p.y / CELL_PX as f32).round() as usize,
        );
        if rock.contains(&grids.textures.get(vx, vy)) {
            rocky += 1;
        }
        let r = grids
            .rivers
            .get((p.x / 64.0) as usize, (p.y / 64.0) as usize);
        if RIVER_BIG.contains(&r) {
            big_river = true;
        }
    }
    if rocky * 100 >= (steps + 1) * MOUNTAIN_SHARE_PCT {
        LinkKind::Mountain
    } else if big_river {
        LinkKind::River
    } else {
        LinkKind::Land
    }
}

/// Местность у замка: скалы → горы, лес (деревья в ≥ 30 % клеток) → лес, иначе равнина.
fn terrain_at(grids: &WorldGrids, rock: &[u8], c: Vec2) -> Terrain {
    let (cx, cy) = ((c.x / CELL_PX as f32) as i64, (c.y / CELL_PX as f32) as i64);
    let (mut rocky, mut trees, mut all) = (0, 0, 0);
    for dy in -20..=20i64 {
        for dx in -20..=20i64 {
            let (x, y) = (cx + dx, cy + dy);
            if x < 0 || y < 0 || x >= CELLS as i64 || y >= CELLS as i64 {
                continue;
            }
            all += 1;
            if rock.contains(&grids.textures.get(x as usize, y as usize)) {
                rocky += 1;
            }
            if grids.trees.get(x as usize, y as usize) != 0 {
                trees += 1;
            }
        }
    }
    if all == 0 {
        Terrain::Plain
    } else if rocky * 100 >= all * 30 {
        Terrain::Mountains
    } else if rocky * 100 >= all * 10 {
        Terrain::Hills
    } else if trees * 100 >= all * 30 {
        Terrain::Forest
    } else {
        Terrain::Plain
    }
}

/// Строит граф, когда готовы данные и стратегическая карта, и ставит его в мир без графа.
pub fn install_army_map(
    mut commands: Commands,
    data: Option<Res<GameData>>,
    pm: Option<Res<Politmap>>,
    strat: Option<Res<StratWorld>>,
    built: Option<Res<ArmyMapRes>>,
    world: Option<ResMut<SimWorldRes>>,
) {
    let Some(mut world) = world else { return };
    let Some(built) = built else {
        if let (Some(data), Some(pm), Some(strat)) = (data, pm, strat) {
            let started = bevy::platform::time::Instant::now();
            let map = build(&data, &pm, &strat.grids, &strat.defs);
            let count =
                |k: LinkKind| map.links.iter().flatten().filter(|l| l.kind == k).count() / 2;
            info!(
                "армии: граф карты — {} переходов, рек {}, гор {}, побережий {} (рейдов {}), морских соседств {}, {:.0} мс",
                map.links.iter().map(Vec::len).sum::<usize>() / 2,
                count(LinkKind::River),
                count(LinkKind::Mountain),
                map.coastal.iter().filter(|&&c| c).count(),
                map.berth.iter().flatten().count(),
                map.seas.iter().map(Vec::len).sum::<usize>() / 2,
                started.elapsed().as_secs_f64() * 1000.0
            );
            commands.insert_resource(ArmyMapRes(map));
        }
        return;
    };
    if world.bypass_change_detection().army_map().is_empty() {
        world.set_army_map(built.0.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rock_textures_from_strat_json() {
        let bytes = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/web/assets/data/strat.json"
        ))
        .unwrap();
        let defs = StratDefs::from_json(&bytes).unwrap();
        let mut rock = rock_textures(&defs);
        rock.sort();
        // Gray Rock, yellow rock, snow1…6; «… rock grass» — трава с камнями, проходима
        assert_eq!(rock, vec![13, 17, 51, 52, 53, 54, 55, 56]);
    }

    /// Настоящая карта: рейд — открытая вода, клетки вокруг тоже.
    #[test]
    fn berths_lie_in_open_water() {
        let read = |rel: &str| {
            std::fs::read(format!("{}/web/assets/{rel}", env!("CARGO_MANIFEST_DIR"))).unwrap()
        };
        let files: Vec<Vec<u8>> = crate::data::worldmap::WORLD_FILES
            .iter()
            .map(|f| read(&format!("maps/world/{f}.dt")))
            .collect();
        let grids = WorldGrids::from_files(std::array::from_fn(|i| files[i].as_slice())).unwrap();
        let provs: serde_json::Value =
            serde_json::from_slice(&read("data/provinces.json")).unwrap();
        let mut found = 0;
        for p in provs["provinces"].as_array().unwrap() {
            let camp = [0, 1].map(|i| p["castle_pt"][i].as_i64().unwrap() + 11 * i as i64);
            if let Some([x, y]) = berth(&grids, camp) {
                found += 1;
                for (dx, dy) in [(0, 0), (-4, 0), (4, 0), (0, -4), (0, 4), (4, 4), (-4, -4)] {
                    assert!(grids.realms.is_sea(x + dx, y + dy), "{} {x},{y}", p["id"]);
                }
            }
        }
        assert!(found >= 108, "рейдов {found}");
    }

    /// Настоящая карта: по сетке путей доходят от замка к соседнему замку.
    #[test]
    fn nav_grid_joins_neighbour_castles() {
        let read = |rel: &str| {
            std::fs::read(format!("{}/web/assets/{rel}", env!("CARGO_MANIFEST_DIR")))
                .unwrap_or_else(|e| panic!("{rel}: {e}"))
        };
        let files: Vec<Vec<u8>> = crate::data::worldmap::WORLD_FILES
            .iter()
            .map(|f| read(&format!("maps/world/{f}.dt")))
            .collect();
        let grids = WorldGrids::from_files(std::array::from_fn(|i| files[i].as_slice())).unwrap();
        let defs = StratDefs::from_json(&read("data/strat.json")).unwrap();
        let rock = rock_textures(&defs);
        let nav = nav_grid(&grids, &rock, &peaks(&defs));
        let pm = crate::data::politmap::PoliticalMap::from_bmp(&read("maps/realms.bmp")).unwrap();
        let provs: serde_json::Value =
            serde_json::from_slice(&read("data/provinces.json")).unwrap();
        let mut castle = std::collections::HashMap::new();
        for p in provs["provinces"].as_array().unwrap() {
            let g = |i: usize| p["castle_pt"][i].as_i64().unwrap() * 16 + 8;
            castle.insert(p["id"].as_u64().unwrap() as ProvinceId, [g(0), g(1)]);
        }
        let m = crate::sim::army::MPX;
        let camp = |p: ProvinceId| castle.get(&p).map(|c| [c[0] * m, (c[1] + 178) * m]);
        let (mut all, mut lost) = (0, Vec::new());
        for (a, nb) in pm.adjacency(3).iter().enumerate() {
            for &b in nb.iter().filter(|&&b| b as usize > a) {
                let (Some(pa), Some(pb)) = (camp(a as ProvinceId), camp(b)) else {
                    continue;
                };
                all += 1;
                match nav.path(pa, a as ProvinceId, pb, b, true, &|_| true) {
                    Some(h) => {
                        let last = h.last().unwrap();
                        assert_eq!((last.to, last.pt), (b, pb));
                    }
                    None => lost.push((a, b)),
                }
            }
        }
        println!("пар {all}, без пути {}: {lost:?}", lost.len());
        assert!(all > 300, "{all}");
        assert!(lost.is_empty(), "{lost:?}");
    }

    /// Настоящая карта: от рейда к рейду корабли идут по воде, а не напрямик через полуострова.
    #[test]
    fn ships_keep_to_the_water() {
        let read = |rel: &str| {
            std::fs::read(format!("{}/web/assets/{rel}", env!("CARGO_MANIFEST_DIR"))).unwrap()
        };
        let files: Vec<Vec<u8>> = crate::data::worldmap::WORLD_FILES
            .iter()
            .map(|f| read(&format!("maps/world/{f}.dt")))
            .collect();
        let grids = WorldGrids::from_files(std::array::from_fn(|i| files[i].as_slice())).unwrap();
        let provs: serde_json::Value =
            serde_json::from_slice(&read("data/provinces.json")).unwrap();
        let water = water_grid(&grids);
        let c = CELL_PX as i64;
        let ports: Vec<[i64; 2]> = (provs["provinces"].as_array().unwrap().iter())
            .filter_map(|p| {
                let camp = [0, 1].map(|i| p["castle_pt"][i].as_i64().unwrap() + 11 * i as i64);
                Some(berth(&grids, camp)?.map(|v| (v * c + c / 2) * MPX))
            })
            .collect();
        let (mut ways, mut all, mut dry, mut worst, mut straight) = (0, 0u64, 0u64, 0, 0);
        for (i, a) in ports.iter().enumerate() {
            // каждая десятая пара: все одиннадцать тысяч — полминуты
            for b in ports[i + 1..].iter().skip(i % 10).step_by(10) {
                let Some(way) = water.sail(*a, *b) else {
                    continue;
                };
                ways += 1;
                straight += (way.len() == 1) as u32;
                let mut from = *a;
                let mut run = 0;
                for to in way {
                    let n = crate::sim::army_map::dist_mpx(from, to) / (8 * MPX) + 1;
                    for s in 0..=n {
                        let p = [0, 1].map(|i| from[i] + (to[i] - from[i]) * s / n);
                        all += 1;
                        if grids.realms.is_sea(p[0] / MPX / c, p[1] / MPX / c) {
                            run = 0;
                        } else {
                            dry += 1;
                            run += 1;
                            worst = worst.max(run);
                        }
                    }
                    from = to;
                }
            }
        }
        println!(
            "путей {ways}, напрямик {straight}, посуху {dry} из {all}, подряд до {worst} × 8 px"
        );
        assert!(ways > 900, "{ways}");
        assert!(dry * 1000 < all, "посуху {dry} из {all}");
        assert!(worst * 8 <= 64, "по суше подряд {} px", worst * 8);
    }

    /// Два коротких отхода из записи живого exe (`docs/calibration/q34/`, армии `817b` и `8636`): 300 px прочь от
    /// врага — уже море, и армия встаёт на берегу. В порте берег тот же, с точностью до клетки сетки.
    #[test]
    fn fleeing_army_stops_at_the_shore_like_the_exe() {
        let read = |rel: &str| {
            std::fs::read(format!("{}/web/assets/{rel}", env!("CARGO_MANIFEST_DIR"))).unwrap()
        };
        let files: Vec<Vec<u8>> = crate::data::worldmap::WORLD_FILES
            .iter()
            .map(|f| read(&format!("maps/world/{f}.dt")))
            .collect();
        let grids = WorldGrids::from_files(std::array::from_fn(|i| files[i].as_slice())).unwrap();
        let defs = StratDefs::from_json(&read("data/strat.json")).unwrap();
        let nav = nav_grid(&grids, &rock_textures(&defs), &peaks(&defs));
        for (from, foe, stood) in [
            ([19886, 23799], [19885, 23852], [19896, 23720]),
            ([7192, 23864], [7186, 23909], [7228, 23720]),
        ] {
            let away = [0, 1].map(|i| (from[i] - foe[i]) as f64);
            let len = away[0].hypot(away[1]);
            let to = [0, 1].map(|i| from[i] + (away[i] * 300.0 / len) as i64);
            let c = CELL_PX as i64;
            assert!(grids.realms.is_sea(to[0] / c, to[1] / c));
            let (_, at) = nav.nearest_land(to.map(|v| v * MPX)).unwrap();
            let off = [0, 1].map(|i| (at[i] / MPX - stood[i]).abs());
            println!("{from:?} → {:?}, в exe {stood:?}", at.map(|v| v / MPX));
            assert!(off.iter().all(|&d| d <= NAV_PX), "{off:?}");
        }
    }
}
