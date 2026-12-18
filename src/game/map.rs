//! Просмотрщик политической карты Европы: текстура атласа, пан/зум, подсветка провинции под курсором.

use bevy::asset::{LoadState, RenderAssetUsages};
use bevy::input::mouse::{AccumulatedMouseScroll, MouseScrollUnit};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::window::PrimaryWindow;

use super::assets::RawBytes;
use super::hud::{HoverLabel, HudMask, Z_MAP};
use super::screen::{ScreenFit, cursor_virtual};
use crate::data::politmap::{PoliticalMap, ProvinceId};
use crate::data::provinces::ProvinceTable;
use crate::view::highlight::paint_province;
use crate::view::{BASE_H, BASE_W, MapView, virtual_to_world};

/// Размер политкарты (`realms.bmp`, `base.bmp`): 1400×1400. Уточняется по загруженному файлу.
pub const POLITMAP_SIZE: f32 = 1400.0;
/// Скорость прокрутки стрелками, виртуальных пикселей в секунду.
const KEY_PAN_SPEED: f32 = 700.0;

#[derive(Component)]
pub struct MapRoot;

#[derive(Resource)]
pub struct PendingData {
    realms: Handle<RawBytes>,
    provinces: Handle<RawBytes>,
}

#[derive(Resource)]
pub struct Politmap {
    pub map: PoliticalMap,
    pub boxes: Vec<Option<[u32; 4]>>,
}

#[derive(Resource)]
pub struct Provinces(pub ProvinceTable);

#[derive(Resource)]
pub struct MapCam(pub MapView);

/// Провинция под курсором (то, что сейчас нарисовано в оверлее).
#[derive(Resource, Default)]
pub struct Hovered(pub Option<ProvinceId>);

#[derive(Resource)]
pub struct Overlay(Handle<Image>);

pub fn spawn_map(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn((
        MapRoot,
        Sprite {
            image: assets.load("maps/politmap_base.png"),
            custom_size: Some(Vec2::splat(POLITMAP_SIZE)),
            ..default()
        },
        Transform::from_xyz(0.0, 0.0, Z_MAP),
    ));
    commands.insert_resource(PendingData {
        realms: assets.load("maps/realms.bmp"),
        provinces: assets.load("data/provinces.json"),
    });
    commands.insert_resource(MapCam(MapView::new(Vec2::splat(POLITMAP_SIZE))));
    commands.init_resource::<Hovered>();
}

/// Ждёт `realms.bmp` и `provinces.json`, декодирует, создаёт оверлей подсветки.
pub fn finish_loading(
    mut commands: Commands,
    pending: Option<Res<PendingData>>,
    assets: Res<AssetServer>,
    raw: Res<Assets<RawBytes>>,
    mut images: ResMut<Assets<Image>>,
    root: Single<Entity, With<MapRoot>>,
    mut label: Single<&mut Text2d, With<HoverLabel>>,
) {
    let Some(pending) = pending else { return };
    for h in [&pending.realms, &pending.provinces] {
        if let Some(LoadState::Failed(err)) = assets.get_load_state(h) {
            error!("не загрузились данные карты: {err}");
            label.0 = format!("Failed to load map data: {err}");
            commands.remove_resource::<PendingData>();
            return;
        }
    }
    let (Some(realms), Some(provinces)) = (raw.get(&pending.realms), raw.get(&pending.provinces))
    else {
        return;
    };
    let parsed = PoliticalMap::from_bmp(&realms.0)
        .map_err(|e| format!("realms.bmp: {e}"))
        .and_then(|m| {
            Ok((
                m,
                ProvinceTable::from_json(&provinces.0)
                    .map_err(|e| format!("provinces.json: {e}"))?,
            ))
        });
    commands.remove_resource::<PendingData>();
    let (map, table) = match parsed {
        Ok(v) => v,
        Err(e) => {
            error!("{e}");
            label.0 = e;
            return;
        }
    };
    let size = UVec2::new(map.width(), map.height());
    let overlay = images.add(Image::new_fill(
        Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[0, 0, 0, 0],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(), // данные остаются на CPU: перерисовываем при смене провинции
    ));
    commands.spawn((
        ChildOf(*root),
        Sprite {
            image: overlay.clone(),
            custom_size: Some(Vec2::splat(POLITMAP_SIZE)),
            ..default()
        },
        Transform::from_xyz(0.0, 0.0, 0.1),
    ));
    info!(
        "политкарта {}×{}, провинций в таблице: {}",
        size.x,
        size.y,
        table.provinces.len()
    );
    label.0 = format!("Europe: {} provinces", table.provinces.len());
    commands.insert_resource(Overlay(overlay));
    commands.insert_resource(Politmap {
        boxes: map.bounding_boxes(),
        map,
    });
    commands.insert_resource(Provinces(table));
}

/// Перетаскивание (любая кнопка мыши), колесо (зум к курсору), стрелки/WASD, `+`/`-`.
#[allow(clippy::too_many_arguments)]
pub fn map_input(
    window: Single<&Window, With<PrimaryWindow>>,
    fit: Res<ScreenFit>,
    mask: Option<Res<HudMask>>,
    buttons: Res<ButtonInput<MouseButton>>,
    scroll: Res<AccumulatedMouseScroll>,
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut drag: Local<Option<Vec2>>,
    mut cam: ResMut<MapCam>,
) {
    let cursor = cursor_virtual(&window, &fit);
    let over_map = cursor.filter(|v| !mask.as_ref().is_some_and(|m| m.covers(*v)));
    let drag_buttons = [MouseButton::Left, MouseButton::Middle, MouseButton::Right];

    if buttons.any_just_pressed(drag_buttons) && over_map.is_some() {
        *drag = over_map;
    }
    if !buttons.any_pressed(drag_buttons) {
        *drag = None;
    }
    if let (Some(last), Some(now)) = (*drag, cursor)
        && now != last
    {
        cam.0.drag(now - last);
        *drag = Some(now);
    }

    if let Some(v) = over_map
        && scroll.delta.y != 0.0
    {
        let notches = match scroll.unit {
            MouseScrollUnit::Line => scroll.delta.y,
            MouseScrollUnit::Pixel => scroll.delta.y / 100.0, // браузер: ~100 px на щелчок колеса
        };
        cam.0
            .zoom_at(v, MapView::WHEEL_STEP.powf(notches.clamp(-4.0, 4.0)));
    }

    let mut dir = Vec2::ZERO;
    for (codes, d) in [
        ([KeyCode::ArrowLeft, KeyCode::KeyA], Vec2::NEG_X),
        ([KeyCode::ArrowRight, KeyCode::KeyD], Vec2::X),
        ([KeyCode::ArrowUp, KeyCode::KeyW], Vec2::NEG_Y),
        ([KeyCode::ArrowDown, KeyCode::KeyS], Vec2::Y),
    ] {
        if keys.any_pressed(codes) {
            dir += d;
        }
    }
    if dir != Vec2::ZERO {
        // стрелка «вправо» показывает то, что правее: карта едет влево
        cam.0
            .drag(-dir.normalize() * KEY_PAN_SPEED * time.delta_secs());
    }
    let center = Vec2::new(BASE_W, BASE_H) / 2.0;
    if keys.any_just_pressed([KeyCode::Equal, KeyCode::NumpadAdd]) {
        cam.0.zoom_at(center, MapView::WHEEL_STEP);
    }
    if keys.any_just_pressed([KeyCode::Minus, KeyCode::NumpadSubtract]) {
        cam.0.zoom_at(center, 1.0 / MapView::WHEEL_STEP);
    }
}

/// Переносит состояние камеры карты в Transform спрайта карты.
pub fn apply_map_view(cam: Res<MapCam>, mut root: Single<&mut Transform, With<MapRoot>>) {
    if !cam.is_changed() {
        return;
    }
    let v = cam.0;
    let center_on_screen = v.map_to_virtual(v.map_size / 2.0);
    root.translation = virtual_to_world(center_on_screen).extend(Z_MAP);
    root.scale = Vec3::new(v.zoom, v.zoom, 1.0);
}

/// Провинция под курсором: декодер пикселя → id → подсветка + подпись.
#[allow(clippy::too_many_arguments)]
pub fn hover_province(
    window: Single<&Window, With<PrimaryWindow>>,
    fit: Res<ScreenFit>,
    mask: Option<Res<HudMask>>,
    cam: Res<MapCam>,
    politmap: Option<Res<Politmap>>,
    provinces: Option<Res<Provinces>>,
    overlay: Option<Res<Overlay>>,
    mut images: ResMut<Assets<Image>>,
    mut hovered: ResMut<Hovered>,
    mut label: Single<&mut Text2d, With<HoverLabel>>,
) {
    let (Some(pm), Some(provinces), Some(overlay)) = (politmap, provinces, overlay) else {
        return;
    };
    let id = cursor_virtual(&window, &fit)
        .filter(|v| !mask.as_ref().is_some_and(|m| m.covers(*v)))
        .map(|v| cam.0.virtual_to_map(v))
        .and_then(|m| pm.map.province_at_f32(m.x, m.y));
    if id == hovered.0 {
        return;
    }
    if let Some(mut img) = images.get_mut(&overlay.0)
        && let Some(data) = img.data.as_mut()
    {
        for (pid, on) in [(hovered.0, false), (id, true)] {
            if let Some(pid) = pid
                && let Some(bbox) = pm.boxes[pid as usize]
            {
                paint_province(data, &pm.map, pid, bbox, on);
            }
        }
    }
    hovered.0 = id;
    label.0 = match id {
        Some(pid) => match provinces.0.get(pid) {
            Some(p) if p.name != p.display_name => {
                format!("#{pid}  {} ({})", p.display_name, p.name)
            }
            Some(p) => format!("#{pid}  {}", p.display_name),
            None => format!("#{pid}"),
        },
        None => format!("Europe: {} provinces", provinces.0.provinces.len()),
    };
    debug!("hover: {}", label.0);
}
