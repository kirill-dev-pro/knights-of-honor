//! Камера, виртуальный экран на всё окно (целый множитель) и места панелей интерфейса по его краям.

use bevy::camera::{ScalingMode, Viewport};
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::view::{BASE_H, BASE_W, Letterbox, Place};

/// Текущее вписывание экрана; обновляется при изменении размера окна.
#[derive(Resource, Debug, Clone, Copy)]
pub struct ScreenFit(pub Letterbox);

#[derive(Component)]
pub struct MainCamera;

pub fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        Camera2d,
        MainCamera,
        Projection::Orthographic(OrthographicProjection {
            // размер виртуального экрана; под окно его ставит `fit_viewport`
            scaling_mode: ScalingMode::Fixed {
                width: BASE_W,
                height: BASE_H,
            },
            ..OrthographicProjection::default_2d()
        }),
        Msaa::Off,
    ));
}

/// Держит виртуальный экран по размеру окна: вьюпорт, проекцию камеры, вид карты и доски панелей.
pub fn fit_viewport(
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&mut Camera, &mut Projection), With<MainCamera>>,
    mut fit: ResMut<ScreenFit>,
    cam: Option<ResMut<super::map::MapCam>>,
    mut boards: Query<(&Board, &mut Transform)>,
) {
    let (mut camera, mut projection) = camera.into_inner();
    let lb = Letterbox::fit(window.physical_size());
    if let Some(mut cam) = cam
        && cam.0.screen != lb.screen
    {
        cam.0.resize(lb.screen);
    }
    if lb == fit.0 && camera.viewport.is_some() {
        return;
    }
    fit.0 = lb;
    camera.viewport = Some(Viewport {
        physical_position: lb.offset,
        physical_size: lb.size,
        ..default()
    });
    if let Projection::Orthographic(o) = &mut *projection {
        o.scaling_mode = ScalingMode::Fixed {
            width: lb.screen.x,
            height: lb.screen.y,
        };
    }
    for (b, mut t) in &mut boards {
        t.translation = board_offset(b.0, lb.screen).extend(0.0);
    }
    info!("экран: {}×{} ×{}", lb.screen.x, lb.screen.y, lb.scale);
}

/// Доска 1024×768 места [`Place`]: панели — её дети в прежних координатах.
#[derive(Component)]
pub struct Board(pub Place);

/// Панель на этом месте экрана; без компонента — по центру.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub struct At(pub Place);

/// Сдвиг доски относительно доски по центру (координаты Bevy, y вверх).
fn board_offset(p: Place, screen: Vec2) -> Vec2 {
    let o = p.origin(screen) - Place::Center.origin(screen);
    Vec2::new(o.x, -o.y)
}

pub fn spawn_boards(mut commands: Commands) {
    for p in Place::ALL {
        commands.spawn((Board(p), Transform::default(), Visibility::Inherited));
    }
}

/// Ставит панели с [`At`] на их доски.
pub fn place_panels(
    mut commands: Commands,
    moved: Query<(Entity, &At), Changed<At>>,
    boards: Query<(Entity, &Board)>,
) {
    for (e, at) in &moved {
        if let Some((b, _)) = boards.iter().find(|(_, b)| b.0 == at.0) {
            commands.entity(e).insert(ChildOf(b));
        }
    }
}

/// Курсор в координатах виртуального экрана (y вниз) или `None`, если он вне экрана/в полях.
pub fn cursor_virtual(window: &Window, fit: &ScreenFit) -> Option<Vec2> {
    canvas_cursor(window).and_then(|p| fit.0.physical_to_virtual(p))
}

/// Курсор в пикселях буфера канваса — в тех же, что `Window::physical_size` и [`Letterbox`].
///
/// На вебе `Window::cursor_position`/`physical_cursor_position` ненадёжны: winit отдаёт курсор как
/// CSS × devicePixelRatio, а буфер канваса бывает не увеличен на DPR (Retina, DPR 2: буфер 1512 при
/// CSS-ширине 1512, scale_factor 2). Bevy тогда считает курсор вдвое дальше и вдобавок обрезает его по
/// размеру буфера — правая половина экрана остаётся без курсора, клики по армии и кнопкам дипломатии мимо.
/// Поэтому на вебе — необрезанный `CursorMoved` (логические = CSS-пиксели), пересчитанный по фактическому
/// отношению буфер / CSS-размер канваса.
pub fn canvas_cursor(window: &Window) -> Option<Vec2> {
    #[cfg(target_arch = "wasm32")]
    {
        let css = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id("koh-canvas"))
            .map(|c| Vec2::new(c.client_width() as f32, c.client_height() as f32))
            .filter(|s| s.x > 0.0 && s.y > 0.0);
        if let Some(css) = css {
            let phys = window.physical_size().as_vec2();
            return RAW_CURSOR.with(|r| r.get()).map(|c| c * phys / css);
        }
    }
    window.physical_cursor_position()
}

#[cfg(target_arch = "wasm32")]
thread_local! {
    /// Последний курсор из `CursorMoved` в CSS-пикселях канваса, без обрезки по размеру окна.
    static RAW_CURSOR: std::cell::Cell<Option<Vec2>> = const { std::cell::Cell::new(None) };
}

/// Запоминает необрезанный курсор (см. [`canvas_cursor`]); на нативе ничего не делает.
pub fn track_cursor(
    mut moved: MessageReader<bevy::window::CursorMoved>,
    mut left: MessageReader<bevy::window::CursorLeft>,
) {
    let last = moved.read().last().map(|m| m.position);
    let gone = left.read().count() > 0;
    #[cfg(target_arch = "wasm32")]
    RAW_CURSOR.with(|r| {
        if let Some(p) = last {
            r.set(Some(p));
        } else if gone {
            r.set(None);
        }
    });
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (last, gone);
}

/// HD-масштаб (Q25): картинки интерфейса при целом множителе > 1 — без сглаживания (иначе билинейный
/// фильтр на ×2 размывает рамку, таблички, окна и текст). Карта масштабируется дробно — ей сглаживание
/// нужно, её текстуры не трогаем.
pub fn hd_nearest(path: &str) -> bool {
    let p = path.replace('\\', "/");
    p.starts_with("ui/") || p.starts_with("cursors/") || p == "maps/minimap_mini.png"
}

/// Всем загруженным картинкам интерфейса, у которых сэмплер по умолчанию, — `nearest`. Явные настройки
/// (линейные текстуры карты, `with_settings`) не трогаются.
pub fn hd_samplers(
    mut events: MessageReader<AssetEvent<Image>>,
    server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
) {
    for e in events.read() {
        let AssetEvent::LoadedWithDependencies { id } = e else {
            continue;
        };
        let ui = server
            .get_path(*id)
            .is_some_and(|p| hd_nearest(&p.path().to_string_lossy()));
        if ui
            && images
                .get(*id)
                .is_some_and(|i| matches!(i.sampler, ImageSampler::Default))
            && let Some(mut img) = images.get_mut(*id)
        {
            img.sampler = ImageSampler::nearest();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hd_nearest_only_for_interface_art() {
        for p in [
            "ui/hud_frame.png",
            "ui/events/back.png",
            "ui/hud/power_pointer.png",
            "cursors/hand.bmp",
            "maps/minimap_mini.png",
        ] {
            assert!(hd_nearest(p), "{p}");
        }
        for p in ["maps/politmap_base.png", "strat/objects.png", "atmo/wv_fog.png"] {
            assert!(!hd_nearest(p), "{p}");
        }
    }

    #[test]
    fn integer_scale_keeps_hud_pixels_whole() {
        // 2048×1536 (Retina 1024×768): каждый пиксель рамки — ровно 2×2 физических
        let fit = ScreenFit(Letterbox::fit(UVec2::new(2048, 1536)));
        assert_eq!(fit.0.scale, 2.0);
        // 3840×2160 (4K): ×2 на весь экран, а не дробные 2,8
        let fit = ScreenFit(Letterbox::fit(UVec2::new(3840, 2160)));
        assert_eq!(fit.0.scale, 2.0);
        assert_eq!(fit.0.size, UVec2::new(3840, 2160));
        let fit = ScreenFit(Letterbox::fit(UVec2::new(3072, 2304)));
        assert_eq!(fit.0.scale, 3.0);
    }
}
