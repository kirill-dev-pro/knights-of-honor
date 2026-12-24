//! Корабли армий на стратегической карте (Q30): `Images/Units/Army/army_ShipSailing` на ходу и
//! `army_ShipAnchored`, когда армия стоит или в бою (`army.unit [images_sailing]`; отдельного листа боя у
//! корабля в оригинале нет). Лист собирает `web/prepare_sea_assets.py`.
//!
//! Вымпел перекрашивается в `color1` державы, как фигура армии; перекрашенный лист — один на цвет. Листы
//! грузятся, когда в море вышла первая армия: до готовности на карте остаётся фигура всадника.
//!
//! **Alt+Shift+B** — отладочный морской бой (смоук Q30): своя армия и армия другой державы выходят в море,
//! враг идёт к нам под парусом, встреча начинает бой сама.

use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use super::army::{SelectedArmy, err_text, strat_of};
use super::court::KnightTablesRes;
use super::map::MapCam;
use super::sim::{SimTablesRes, SimWorldRes};
use super::strat::{load_image, rgba, sprite_image};
use super::ui::{OpenWindows, WinKind};
use crate::sim::army::{ArmyId, MPX, Order, Squad, Target};
use crate::sim::army_map::dist_mpx;
use crate::sim::{KnightTables, SimTables, SimWorld};
use crate::view::raster::recolor;

/// Клетка листа и точка корабля в ней (`FRAME` и `ORIGIN` скрипта).
pub const FRAME: [u32; 2] = [104, 110];
pub const ORIGIN: [i32; 2] = [61, 88];
/// Столбцы: 8 сторон на ходу, затем 8 на якоре; ряды — кадры.
const DIRS: u32 = 8;
const ROWS: u32 = 20;
/// `animtime = 100` мс.
const FPS: f32 = 10.0;

#[derive(Resource, Default)]
pub struct ShipArt {
    /// Лист без перекраски и карта веса W (только на CPU).
    sheets: Option<[Handle<Image>; 2]>,
    layout: Handle<TextureAtlasLayout>,
    by_color: HashMap<u8, Handle<Image>>,
}

impl ShipArt {
    /// Лист корабля в цвете `color` и его раскладка; `None`, пока лист грузится.
    pub fn sheet(
        &mut self,
        assets: &AssetServer,
        images: &mut Assets<Image>,
        layouts: &mut Assets<TextureAtlasLayout>,
        ramps: &[Vec<[u8; 3]>],
        color: u8,
    ) -> Option<(Handle<Image>, Handle<TextureAtlasLayout>)> {
        if let Some(h) = self.by_color.get(&color) {
            return Some((h.clone(), self.layout.clone()));
        }
        let [sheet, weight] = self.sheets.get_or_insert_with(|| {
            self.layout = layouts.add(TextureAtlasLayout::from_grid(
                UVec2::from(FRAME),
                2 * DIRS,
                ROWS,
                None,
                None,
            ));
            ["strat/ship.png", "strat/ship_w.png"].map(|p| load_image(assets, p, true))
        });
        let (sheet, weight) = (rgba(images, sheet)?, rgba(images, weight)?);
        let ramp = &ramps[color as usize % ramps.len()];
        let h = images.add(sprite_image(recolor(&sheet, &weight, ramp)));
        info!("корабли Q30: лист цвета {color} готов");
        self.by_color.insert(color, h.clone());
        Some((h, self.layout.clone()))
    }
}

/// Кадр листа: сторона `dir` (как у армии, `dir8`), на ходу или на якоре.
pub fn frame(dir: u8, sailing: bool, secs: f32, phase: u32) -> usize {
    let row = ((secs * FPS) as u32).wrapping_add(phase) % ROWS;
    let col = dir as u32 % DIRS + if sailing { 0 } else { DIRS };
    (row * 2 * DIRS + col) as usize
}

/// Alt+Shift+B — два корабля навстречу друг другу; дальше всё делает ядро.
pub fn debug_sea_battle(
    keys: Res<ButtonInput<KeyCode>>,
    tables: Option<Res<SimTablesRes>>,
    knights: Option<Res<KnightTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    mut selected: ResMut<SelectedArmy>,
    mut open: ResMut<OpenWindows>,
    mut cam: ResMut<MapCam>,
) {
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let alt = keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    if !(shift && alt && keys.just_pressed(KeyCode::KeyB)) {
        return;
    }
    let (Some(tables), Some(knights), Some(mut world)) = (tables, knights, world) else {
        return;
    };
    match set_sail(&mut world.0, &tables, &knights) {
        Ok((own, foe)) => {
            info!("морской бой Q30: корабль {foe} идёт к кораблю {own}");
            selected.0 = Some(own);
            open.open(WinKind::Army);
            cam.0
                .center_on(strat_of(world.armies.get(own).unwrap().pos));
        }
        Err(e) => warn!("морской бой Q30: {e}"),
    }
}

/// Своя армия — на ближайший рейд; король ближайшего чужого берега не ближе 600 px от неё — на свой рейд и в
/// поход на нас.
pub(super) fn set_sail(
    w: &mut SimWorld,
    t: &SimTables,
    kt: &KnightTables,
) -> Result<(ArmyId, ArmyId), String> {
    let k = w.player.ok_or("нет игрока")?;
    let (own, from) = w
        .armies
        .of_kingdom(k)
        .find(|a| a.marshal.is_some() && a.in_battle().is_none() && a.pos != [0, 0])
        .map(|a| (a.id, a.pos))
        .ok_or("нет своей армии")?;
    // рейды по расстоянию от точки: (расстояние, провинция, рейд)
    let berths = |w: &SimWorld, at: [i64; 2]| {
        let map = w.army_map();
        let mut v: Vec<_> = (0..=u8::MAX)
            .filter(|&p| map.is_coastal(p))
            .filter_map(|p| map.berth_of(p).map(|b| (dist_mpx(at, b), p, b)))
            .collect();
        v.sort();
        v
    };
    let (_, home, berth) = *berths(w, from).first().ok_or("нет побережья")?;
    let mut found = None;
    for (d, start, sea) in berths(w, berth) {
        let owner = w.province(start).and_then(|p| p.owner);
        let Some(other) = owner.filter(|&o| o != k && d >= 600 * MPX) else {
            continue;
        };
        let Some(marshal) = w.kingdoms[other].court.first_marshal() else {
            continue;
        };
        let led = w.armies.led_by(other, marshal).map(|a| a.id);
        let foe = led.or_else(|| w.create_army(t, kt, other, marshal, start).ok());
        if let Some(foe) = foe {
            found = Some((foe, other, start, sea));
            break;
        }
    }
    let (foe, other, start, sea) = found.ok_or("некому выйти навстречу")?;
    for (id, province, pos) in [(own, home, berth), (foe, start, sea)] {
        let a = w.armies.armies.get_mut(&id).unwrap();
        (a.province, a.pos, a.at_sea, a.in_town) = (province, pos, true, false);
        a.path.clear();
        a.target = None;
        a.state = default();
        if a.squads.is_empty() {
            a.squads = ["swordsman", "swordsman", "spearman", "archer"]
                .iter()
                .filter_map(|u| t.army.unit(u))
                .map(|u| Squad::full(&t.army, u))
                .collect();
        }
    }
    if !w.at_war(k, other) {
        w.declare_war(t, k, other);
    }
    w.order_army(t, foe, Order::Attack, Some(Target::Army(own)))
        .map_err(|e| err_text(&e))?;
    Ok((own, foe))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sheet_files_match_layout() {
        for f in ["ship", "ship_w"] {
            let p = format!("{}/web/assets/strat/{f}.png", env!("CARGO_MANIFEST_DIR"));
            let b = std::fs::read(p).unwrap();
            let at = |i: usize| u32::from_be_bytes(b[i..i + 4].try_into().unwrap());
            assert_eq!([at(16), at(20)], [2 * DIRS * FRAME[0], ROWS * FRAME[1]]);
        }
    }

    #[test]
    fn frame_picks_side_and_state() {
        assert_eq!(frame(3, true, 0.0, 0), 3);
        assert_eq!(frame(3, false, 0.0, 0), 11);
        assert_eq!(frame(0, true, 0.25, 0), 32);
        assert_eq!(frame(7, false, 1.95, 1), 15); // 20-й кадр — снова первый
        assert!(frame(7, false, 1e6, u32::MAX) < 320);
    }
}
