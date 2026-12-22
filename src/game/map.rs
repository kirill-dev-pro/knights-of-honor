//! Камера карты (общая для политического и стратегического видов): пан/зум, провинция под курсором,
//! выбор кликом. Раскраска политкарты — шейдер в [`super::polit`], стратегическая карта — [`super::strat`].

use bevy::input::mouse::{AccumulatedMouseScroll, MouseScrollUnit};
use bevy::prelude::*;

use super::cursor::{ZONE_RADIUS, ZoneTargets};
use super::foreign::ForeignUi;
use super::hud::Z_MAP;
use super::load::{GameData, Politmap, Session};
use super::sim::SimWorldRes;
use super::strat::{StratRoot, StratWorld};
use super::ui::{OpenWindows, UiPointer, WinKind};
use super::zones_ui::ZoneUi;
use crate::data::politmap::ProvinceId;
use crate::data::world::ProvinceInfo;
use crate::view::strat::{castle_world, world_to_strat};
use crate::view::{MapView, screen_to_world};

/// Размер политкарты (`realms.bmp`, `base.bmp`): 1400×1400.
pub const POLITMAP_SIZE: f32 = 1400.0;
/// Скорость прокрутки стрелками, виртуальных пикселей в секунду.
const KEY_PAN_SPEED: f32 = 700.0;
/// Курсор у самого края экрана двигает карту: полоса, px, и скорость политической карты (15 × 8 px карты
/// за такт прокрутки оригинала, 30 тактов в секунду).
const EDGE: f32 = 4.0;
const POLIT_EDGE_SPEED: Vec2 = Vec2::new(450.0, 240.0);
/// Сдвиг мыши (виртуальные px), после которого нажатие — перетаскивание, а не клик.
const CLICK_SLOP: f32 = 4.0;
/// Полуоси города на стратегической карте (страт-px): щелчок по нему открывает провинцию.
const TOWN_AXES: Vec2 = Vec2::new(125.0, 90.0);

#[derive(Resource)]
pub struct MapCam(pub MapView);

/// Провинция под курсором.
#[derive(Resource, Default, PartialEq)]
pub struct Hovered(pub Option<ProvinceId>);

/// Клик уже обработан (выбрана армия) — карта его не трогает.
#[derive(Resource, Default)]
pub struct ClickTaken(pub bool);

/// Провинция в точке виртуального экрана для текущего вида (политкарта или стратегическая).
pub fn province_under(
    v: Vec2,
    cam: &MapView,
    political: bool,
    pm: &Politmap,
    strat: Option<&StratWorld>,
) -> Option<ProvinceId> {
    let m = cam.virtual_to_map(v);
    if political {
        pm.map.province_at_f32(m.x, m.y)
    } else {
        strat.and_then(|s| s.province_at(m))
    }
}

/// Точка замка провинции в координатах карты текущего вида.
pub fn province_point(p: &ProvinceInfo, political: bool, pm: &Politmap) -> Vec2 {
    if political {
        super::polit::castle_px(pm, p.castle_pt)
    } else {
        world_to_strat(castle_world(p.castle_pt))
    }
}

pub fn setup_map(mut commands: Commands) {
    commands.insert_resource(MapCam(MapView::tilted(Vec2::splat(POLITMAP_SIZE))));
    commands.init_resource::<Hovered>();
    commands.init_resource::<ClickTaken>();
}

/// Перетаскивание (любая кнопка мыши), колесо (зум к курсору), стрелки/WASD, `+`/`-`.
/// Клик левой без сдвига — выбор провинции: её город открывает панель, поле и море закрывают.
#[allow(clippy::too_many_arguments)]
pub fn map_input(
    pointer: Res<UiPointer>,
    buttons: Res<ButtonInput<MouseButton>>,
    scroll: Res<AccumulatedMouseScroll>,
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    pm: Option<Res<Politmap>>,
    strat: Option<Res<StratWorld>>,
    session: Option<ResMut<Session>>,
    scene: Option<Res<super::battle_view::Scene>>,
    mut windows: ResMut<OpenWindows>,
    mut taken: ResMut<ClickTaken>,
    mut drag: Local<Option<Vec2>>,
    mut press: Local<Option<(Vec2, f32)>>,
    mut cam: ResMut<MapCam>,
    (world, data): (Option<Res<SimWorldRes>>, Option<Res<GameData>>),
    (mut foreign_ui, mut zone_ui, zones): (ResMut<ForeignUi>, ResMut<ZoneUi>, Res<ZoneTargets>),
) {
    // боевой вид занимает мышь целиком (Q16)
    if scene.is_some_and(|s| s.battle.is_some()) {
        return;
    }
    let cursor = pointer.screen;
    let over_map = cursor.filter(|_| !pointer.over_ui);
    let drag_buttons = [MouseButton::Left, MouseButton::Middle, MouseButton::Right];

    if buttons.any_just_pressed(drag_buttons) && over_map.is_some() {
        *drag = over_map;
        if buttons.just_pressed(MouseButton::Left) {
            *press = over_map.map(|v| (v, 0.0));
        }
    }
    if !buttons.any_pressed(drag_buttons) {
        *drag = None;
    }
    if let (Some(last), Some(now)) = (*drag, cursor)
        && now != last
    {
        cam.0.drag(now - last);
        if let Some((_, moved)) = press.as_mut() {
            *moved += (now - last).length();
        }
        *drag = Some(now);
    }
    if buttons.just_released(MouseButton::Left) {
        if let (Some((_, moved)), Some(v), Some(pm), Some(mut session)) =
            (press.take(), cursor, pm, session)
            && moved < CLICK_SLOP
            && !std::mem::take(&mut taken.0)
        {
            let id = province_under(v, &cam.0, session.political, &pm, strat.as_deref());
            if session.selected != id {
                session.selected = id;
            }
            let owner = id.and_then(|p| match &world {
                Some(w) => w.province(p).and_then(|x| x.owner),
                None => None,
            });
            let me = world.as_ref().and_then(|w| w.player);
            let foreign = owner.is_some() && owner != me;
            // на стратегической карте провинцию открывает её город, а щелчок по полю закрывает панели
            // (как в оригинале); на политической — любая земля
            let in_town = session.political
                || id
                    .and_then(|p| data.as_ref()?.world.province(p))
                    .is_some_and(|p| {
                        let d = cam.0.virtual_to_map(v) - world_to_strat(castle_world(p.castle_pt));
                        (d / TOWN_AXES).length() < 1.0
                    });
            // деревня, ферма, гавань, монастырь — своя панель (`zone.in2`)
            let zone = (!session.political && !in_town)
                .then(|| {
                    let s = cam.0.virtual_to_map(v);
                    zones
                        .0
                        .iter()
                        .map(|z| (z.at.distance(s), z))
                        .filter(|(d, _)| *d < ZONE_RADIUS)
                        .min_by(|a, b| a.0.total_cmp(&b.0))
                        .map(|(_, z)| (z.province, z.index))
                })
                .flatten();
            if let Some(z) = zone {
                zone_ui.0 = Some(z);
                windows.open(WinKind::Zone);
                *press = None;
                return;
            }
            match id.filter(|_| in_town) {
                Some(_) if foreign => {
                    foreign_ui.reset(session.political);
                    windows.open(WinKind::Foreign);
                }
                Some(_) if owner.is_some() => windows.open(WinKind::Castle),
                _ => {
                    for k in [
                        WinKind::Castle,
                        WinKind::Foreign,
                        WinKind::Town,
                        WinKind::Camp,
                        WinKind::Zone,
                    ] {
                        windows.close(k);
                    }
                }
            }
        }
        *press = None;
    }

    if over_map.is_some() && scroll.delta.y != 0.0 {
        let notches = match scroll.unit {
            MouseScrollUnit::Line => scroll.delta.y,
            MouseScrollUnit::Pixel => scroll.delta.y / 100.0, // браузер: ~100 px на щелчок колеса
        };
        if let Some(v) = over_map {
            cam.0
                .zoom_at(v, MapView::WHEEL_STEP.powf(notches.clamp(-4.0, 4.0)));
        }
    }

    let mut dir = Vec2::ZERO;
    // Shift+буква — отладочные клавиши (Shift+W — погода Q26): WASD тогда не двигают карту
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    for (codes, d) in [
        ([KeyCode::ArrowLeft, KeyCode::KeyA], Vec2::NEG_X),
        // D занята аудиенцией (Q11), поэтому вправо — только стрелка (дубликат безвреден)
        ([KeyCode::ArrowRight, KeyCode::ArrowRight], Vec2::X),
        ([KeyCode::ArrowUp, KeyCode::KeyW], Vec2::NEG_Y),
        ([KeyCode::ArrowDown, KeyCode::KeyS], Vec2::Y),
    ] {
        let codes = if shift { [codes[0], codes[0]] } else { codes };
        if keys.any_pressed(codes) {
            dir += d;
        }
    }
    // курсор у края экрана — прокрутка, как в оригинале
    if let Some(v) = cursor.filter(|_| !buttons.any_pressed(drag_buttons)) {
        let size = cam.0.screen;
        let side = |p: f32, max: f32| {
            if p < EDGE {
                -1.0
            } else if p >= max - EDGE {
                1.0
            } else {
                0.0
            }
        };
        let e = Vec2::new(side(v.x, size.x), side(v.y, size.y));
        if e != Vec2::ZERO && cam.0.tilt {
            cam.0.center += e * POLIT_EDGE_SPEED * time.delta_secs();
            cam.0.clamp();
        } else {
            dir += e;
        }
    }
    if dir != Vec2::ZERO {
        // стрелка «вправо» показывает то, что правее: карта едет влево
        cam.0
            .drag(-dir.normalize() * KEY_PAN_SPEED * time.delta_secs());
    }
    let center = cam.0.screen / 2.0;
    if keys.any_just_pressed([KeyCode::Equal, KeyCode::NumpadAdd]) {
        cam.0.zoom_at(center, MapView::WHEEL_STEP);
    }
    if keys.any_just_pressed([KeyCode::Minus, KeyCode::NumpadSubtract]) {
        cam.0.zoom_at(center, 1.0 / MapView::WHEEL_STEP);
    }
}

/// Переносит камеру в Transform корня стратегической карты (политическую рисует её шейдер).
pub fn apply_map_view(
    cam: Res<MapCam>,
    session: Option<Res<Session>>,
    mut roots: Query<&mut Transform, With<StratRoot>>,
) {
    if session.as_ref().is_none_or(|s| s.political)
        || (!cam.is_changed() && !session.is_some_and(|s| s.is_changed()))
    {
        return;
    }
    let v = cam.0;
    let center_on_screen = v.map_to_virtual(v.map_size / 2.0);
    for mut t in &mut roots {
        t.translation = screen_to_world(center_on_screen, v.screen).extend(Z_MAP);
        t.scale = Vec3::new(v.zoom, v.zoom, 1.0);
    }
}

/// Провинция под курсором в текущем виде; пока мышь над интерфейсом — никакой.
pub fn hover_province(
    pointer: Res<UiPointer>,
    cam: Res<MapCam>,
    pm: Option<Res<Politmap>>,
    strat: Option<Res<StratWorld>>,
    session: Option<Res<Session>>,
    mut hovered: ResMut<Hovered>,
) {
    let Some(pm) = pm else { return };
    let political = session.is_none_or(|s| s.political);
    let id = pointer
        .screen
        .filter(|_| !pointer.over_ui)
        .and_then(|v| province_under(v, &cam.0, political, &pm, strat.as_deref()));
    hovered.set_if_neq(Hovered(id));
}
