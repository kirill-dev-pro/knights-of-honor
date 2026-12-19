//! Армии на стратегической карте — заглушка до Q14 (приказы, скорость, снабжение там).
//!
//! Фигура армии — лист `Images/Units/Army/army_walk|idle` (8 сторон из 16, 73 × 73 px), перекрашенный
//! по карте веса W в рампу `color1` государства; знамя — `Images/Flags/World` (поле `color1`,
//! фигура `ornament` в `color2`). Армия стоит у замка провинции; поход — по соседним (по суше)
//! провинциям от замка к замку с интерполяцией. ЛКМ по армии — выбрать, ПКМ по провинции — идти туда.
//! Для показа по карте ходит армия соседнего государства (дозор по трём своим провинциям).

use std::collections::VecDeque;

use bevy::prelude::*;

use super::load::{GameData, Politmap, Session};
use super::map::{ClickTaken, MapCam};
use super::strat::{
    FLAG_FPS, FrameAnim, KingdomArt, StratRoot, StratWorld, Z_DEPTH, Z_OBJECT, anchor, sprite_image,
};
use super::ui::UiPointer;
use crate::data::politmap::ProvinceId;
use crate::view::raster::{Rgba, recolor};
use crate::view::strat::{
    castle_world, depth, dir8, lerp_path, path_len, strat_local, world_to_strat,
};

/// Скорость похода, страт-px в секунду (заглушка: настоящая — Q14).
const SPEED: f32 = 90.0;
/// Кадров в секунду: ходьба (14 кадров) и стоянка (7).
const WALK_FPS: f32 = 14.0;
const IDLE_FPS: f32 = 7.0;
/// Где армия стоит у замка (страт-px от точки замка): чуть ниже ворот, как на скриншоте 22.
const CAMP_OFFSET: Vec2 = Vec2::new(0.0, 100.0);
/// Радиус «попадания» по армии, страт-px.
const PICK_RADIUS: f32 = 30.0;
const CLICK_SLOP: f32 = 4.0;

#[derive(Component)]
pub struct Army {
    pub kingdom: usize,
    pub province: ProvinceId,
    /// Точки пути (страт-px) и провинции, в которые они ведут.
    pub path: Vec<Vec2>,
    pub stops: Vec<ProvinceId>,
    pub travelled: f32,
    pub pos: Vec2,
    pub dir: u8,
    /// Дозор: провинции по кругу (армия ИИ для показа).
    pub patrol: Vec<ProvinceId>,
    pub anim: f32,
}

/// Выбранная армия.
#[derive(Resource, Default)]
pub struct SelectedArmy(pub Option<Entity>);

/// Точка стоянки у замка провинции (страт-px).
pub fn camp_point(data: &GameData, id: ProvinceId) -> Option<Vec2> {
    data.world
        .province(id)
        .map(|p| world_to_strat(castle_world(p.castle_pt)) + CAMP_OFFSET)
}

/// Кратчайший путь по соседству провинций (суша), без начальной провинции.
pub fn land_path(
    adjacency: &[Vec<ProvinceId>],
    from: ProvinceId,
    to: ProvinceId,
) -> Option<Vec<ProvinceId>> {
    if from == to {
        return Some(Vec::new());
    }
    let n = adjacency.len();
    let mut prev = vec![u16::MAX; n];
    let mut q = VecDeque::from([from]);
    prev[from as usize] = from as u16;
    while let Some(p) = q.pop_front() {
        for &nb in adjacency.get(p as usize).map(Vec::as_slice).unwrap_or(&[]) {
            if prev[nb as usize] != u16::MAX {
                continue;
            }
            prev[nb as usize] = p as u16;
            if nb == to {
                let mut path = vec![to];
                let mut cur = to;
                while prev[cur as usize] as ProvinceId != from {
                    cur = prev[cur as usize] as ProvinceId;
                    path.push(cur);
                }
                path.reverse();
                return Some(path);
            }
            q.push_back(nb);
        }
    }
    None
}

fn kingdom_army_image(
    images: &mut Assets<Image>,
    sheets: &(Rgba, Rgba),
    ramps: &[Vec<[u8; 3]>],
    color: u8,
) -> Handle<Image> {
    let recolored = recolor(&sheets.0, &sheets.1, &ramps[color as usize % ramps.len()]);
    images.add(sprite_image(recolored))
}

/// Армия игрока у столицы и армия соседа в дозоре — когда стратегическая карта готова.
#[allow(clippy::too_many_arguments)]
pub fn spawn_armies(
    mut commands: Commands,
    data: Res<GameData>,
    pm: Res<Politmap>,
    session: Res<Session>,
    strat: Res<StratWorld>,
    mut art: ResMut<KingdomArt>,
    mut images: ResMut<Assets<Image>>,
    root: Single<Entity, With<StratRoot>>,
) {
    let setup = data.world.period(session.period);
    let Some(player) = session.player else { return };
    let Some(capital) = setup.kingdoms[player].capital else {
        return;
    };
    let art = &mut *art;
    let Some(sheets) = art.army_sheets.as_ref() else {
        warn!("армии: нет листа strat/army.png");
        return;
    };
    // сосед: владелец провинции, граничащей с землями игрока, не вассал и не сюзерен
    let neighbour = setup.kingdoms[player]
        .provinces
        .iter()
        .flat_map(|&p| pm.adjacency.get(p as usize).cloned().unwrap_or_default())
        .filter_map(|p| setup.owner_index(p))
        .find(|&k| {
            k != player
                && setup.kingdoms[k].suzerain != Some(player)
                && setup.kingdoms[player].suzerain != Some(k)
        });
    let mut todo = vec![(player, capital, Vec::new())];
    if let Some(n) = neighbour {
        // дозор — до трёх провинций, связанных по суше (столица и её соседи)
        let start = setup.kingdoms[n]
            .capital
            .unwrap_or(setup.kingdoms[n].provinces[0]);
        let mut provs = setup.kingdoms[n].provinces.clone();
        provs.retain(|&p| {
            p == start
                || pm
                    .adjacency
                    .get(start as usize)
                    .is_some_and(|a| a.contains(&p))
        });
        provs.truncate(3);
        if provs.len() >= 2 {
            todo.push((n, start, provs));
        }
    }
    let a = &strat.defs.army;
    let f = &strat.defs.flags.army;
    for (kingdom, at, patrol) in todo {
        let Some(pos) = camp_point(&data, at) else {
            continue;
        };
        let color = setup.kingdoms[kingdom].color1;
        let image = match art.armies.get(&kingdom) {
            Some(h) => h.clone(),
            None => {
                let h = kingdom_army_image(&mut images, sheets, &art.ramps, color);
                art.armies.insert(kingdom, h.clone());
                h
            }
        };
        let layout = art.army_layout.clone().unwrap_or_default();
        let army = commands
            .spawn((
                ChildOf(*root),
                Army {
                    kingdom,
                    province: at,
                    path: Vec::new(),
                    stops: Vec::new(),
                    travelled: 0.0,
                    pos,
                    dir: 0,
                    patrol,
                    anim: 0.0,
                },
                Sprite::from_atlas_image(image, TextureAtlas { layout, index: 0 }),
                anchor(a.origin, [0, 0, a.frame[0], a.frame[1]]),
                Transform::from_translation(
                    strat_local(pos).extend(Z_OBJECT + depth(pos) * Z_DEPTH + 0.0002),
                ),
            ))
            .id();
        if let (Some(banner), Some(layout)) =
            (art.army_flags.get(&kingdom), art.banner_layout.clone())
        {
            commands.spawn((
                ChildOf(army),
                Sprite::from_atlas_image(banner.clone(), TextureAtlas { layout, index: 0 }),
                anchor(f.origin, [0, 0, f.frame[0], f.frame[1]]),
                FrameAnim {
                    frames: f.frames as usize,
                    fps: FLAG_FPS,
                    phase: kingdom as f32 * 0.13,
                },
                // знамя над всадником, чуть сзади
                Transform::from_xyz(10.0, 14.0, -0.00001),
            ));
        }
    }
    commands.init_resource::<SelectedArmy>();
    info!(
        "армии: игрок {} у столицы, дозор: {}",
        setup.kingdoms[player].name.ru,
        neighbour.map_or("—".into(), |n| setup.kingdoms[n].name.ru.clone())
    );
}

/// Выбор армии ЛКМ и поход ПКМ (без сдвига мыши) по провинции под курсором.
#[allow(clippy::too_many_arguments)]
pub fn army_input(
    pointer: Res<UiPointer>,
    buttons: Res<ButtonInput<MouseButton>>,
    cam: Res<MapCam>,
    session: Option<Res<Session>>,
    strat: Option<Res<StratWorld>>,
    data: Option<Res<GameData>>,
    pm: Option<Res<Politmap>>,
    selected: Option<ResMut<SelectedArmy>>,
    mut taken: ResMut<ClickTaken>,
    mut armies: Query<(Entity, &mut Army)>,
    mut press: Local<[Option<(Vec2, f32)>; 2]>,
) {
    let (Some(session), Some(strat), Some(data), Some(pm), Some(mut selected)) =
        (session, strat, data, pm, selected)
    else {
        return;
    };
    if session.political {
        return;
    }
    let over_map = pointer.cursor.filter(|_| !pointer.over_ui);
    for (i, b) in [MouseButton::Left, MouseButton::Right]
        .into_iter()
        .enumerate()
    {
        if buttons.just_pressed(b) {
            press[i] = over_map.map(|v| (v, 0.0));
        }
        if let (Some((start, moved)), Some(v)) = (press[i].as_mut(), pointer.cursor) {
            *moved = moved.max((v - *start).length());
        }
    }
    if buttons.just_released(MouseButton::Left)
        && let Some((v, moved)) = press[0].take()
        && moved < CLICK_SLOP
    {
        let s = cam.0.virtual_to_map(v);
        // фигура стоит над точкой армии: проверяем область чуть выше неё
        let hit = armies
            .iter()
            .filter(|(_, a)| (a.pos - Vec2::new(0.0, 18.0) - s).length() < PICK_RADIUS)
            .min_by(|a, b| (a.1.pos - s).length().total_cmp(&(b.1.pos - s).length()))
            .map(|(e, _)| e);
        if let Some(e) = hit {
            selected.0 = Some(e);
            taken.0 = true;
        }
    }
    if buttons.just_released(MouseButton::Right)
        && let Some((v, moved)) = press[1].take()
        && moved < CLICK_SLOP
        && let Some(e) = selected.0
        && let Ok((_, mut army)) = armies.get_mut(e)
        && let Some(target) = strat.province_at(cam.0.virtual_to_map(v))
    {
        order_march(&mut army, target, &data, &pm);
    }
}

/// Поход в провинцию: по соседям от замка к замку (нет пути по суше — напрямую).
pub fn order_march(army: &mut Army, target: ProvinceId, data: &GameData, pm: &Politmap) {
    let from = army
        .stops
        .get(army.stops.len().saturating_sub(1))
        .copied()
        .unwrap_or(army.province);
    let hops = land_path(&pm.adjacency, army.province, target)
        .or_else(|| land_path(&pm.adjacency, from, target))
        .unwrap_or_else(|| vec![target]);
    let mut path = vec![army.pos];
    let mut stops = Vec::new();
    for p in hops {
        if let Some(pt) = camp_point(data, p) {
            path.push(pt);
            stops.push(p);
        }
    }
    army.path = path;
    army.stops = stops;
    army.travelled = 0.0;
}

/// Движение по пути, направление и кадр анимации; дозорные армии сами берут следующую цель.
#[allow(clippy::type_complexity)]
pub fn move_armies(
    time: Res<Time>,
    data: Option<Res<GameData>>,
    pm: Option<Res<Politmap>>,
    strat: Option<Res<StratWorld>>,
    selected: Option<Res<SelectedArmy>>,
    mut armies: Query<(Entity, &mut Army, &mut Transform, &mut Sprite)>,
) {
    let (Some(data), Some(pm), Some(strat)) = (data, pm, strat) else {
        return;
    };
    let dt = time.delta_secs();
    let a = &strat.defs.army;
    for (e, mut army, mut t, mut sprite) in &mut armies {
        let walking = army.path.len() >= 2;
        if walking {
            army.travelled += SPEED * dt;
            let total = path_len(&army.path);
            let travelled = army.travelled;
            let (pos, dir) = lerp_path(&army.path, travelled);
            army.pos = pos;
            if dir.length_squared() > 0.0 {
                army.dir = dir8(dir);
            }
            // пройденные замки — армия «в провинции»
            let mut acc = 0.0;
            for (i, w) in army.path.clone().windows(2).enumerate() {
                acc += (w[1] - w[0]).length();
                if travelled >= acc {
                    army.province = army.stops[i];
                }
            }
            if travelled >= total {
                army.path.clear();
                army.stops.clear();
                army.anim = 0.0;
            }
        } else if !army.patrol.is_empty() {
            // дозор: постоять у замка и идти к следующей провинции круга
            army.anim += dt;
            if army.anim > 3.0 {
                let i = army
                    .patrol
                    .iter()
                    .position(|&p| p == army.province)
                    .unwrap_or(0);
                let next = army.patrol[(i + 1) % army.patrol.len()];
                order_march(&mut army, next, &data, &pm);
            }
        }
        if walking {
            army.anim += dt;
        }
        let (rows, fps, row0) = if army.path.len() >= 2 {
            (a.walk_rows, WALK_FPS, 0)
        } else {
            (a.idle_rows, IDLE_FPS, a.walk_rows)
        };
        let frame = ((time.elapsed_secs() * fps) as u32 + e.to_bits() as u32) % rows.max(1);
        if let Some(atlas) = sprite.texture_atlas.as_mut() {
            atlas.index = ((row0 + frame) * a.dirs + army.dir as u32) as usize;
        }
        // выбранная армия чуть светлее
        let sel = selected.as_ref().is_some_and(|s| s.0 == Some(e));
        sprite.color = if sel {
            Color::srgb(1.25, 1.2, 1.0)
        } else {
            Color::WHITE
        };
        t.translation = strat_local(army.pos).extend(Z_OBJECT + depth(army.pos) * Z_DEPTH + 0.0002);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bfs_over_neighbours() {
        // 1 — 2 — 3, 4 отдельно
        let mut adj = vec![Vec::new(); 5];
        adj[1] = vec![2];
        adj[2] = vec![1, 3];
        adj[3] = vec![2];
        assert_eq!(land_path(&adj, 1, 3), Some(vec![2, 3]));
        assert_eq!(land_path(&adj, 1, 1), Some(vec![]));
        assert_eq!(land_path(&adj, 1, 4), None);
    }
}
