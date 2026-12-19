//! Камера и вписывание виртуального экрана 1024×768 в окно целым множителем.

use bevy::camera::{ScalingMode, Viewport};
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::view::{BASE_H, BASE_W, Letterbox};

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
            // ровно 1024×768 единиц мира на вьюпорт; вьюпорт = 1024k × 768k физических пикселей
            scaling_mode: ScalingMode::Fixed {
                width: BASE_W,
                height: BASE_H,
            },
            ..OrthographicProjection::default_2d()
        }),
        Msaa::Off,
    ));
}

/// Держит вьюпорт камеры по центру канваса с целым масштабом (поля — цвет `ClearColor`).
pub fn fit_viewport(
    window: Single<&Window, With<PrimaryWindow>>,
    mut camera: Single<&mut Camera, With<MainCamera>>,
    mut fit: ResMut<ScreenFit>,
) {
    let lb = Letterbox::fit(window.physical_size());
    if lb == fit.0 && camera.viewport.is_some() {
        return;
    }
    fit.0 = lb;
    camera.viewport = Some(Viewport {
        physical_position: lb.offset,
        physical_size: lb.size,
        ..default()
    });
}

/// Курсор в координатах виртуального экрана (y вниз) или `None`, если он вне экрана/в полях.
pub fn cursor_virtual(window: &Window, fit: &ScreenFit) -> Option<Vec2> {
    window
        .physical_cursor_position()
        .and_then(|p| fit.0.physical_to_virtual(p))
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
        // 3840×2160 (4K): ×2 с полями, а не дробные 2,8
        let fit = ScreenFit(Letterbox::fit(UVec2::new(3840, 2160)));
        assert_eq!(fit.0.scale, 2.0);
        assert_eq!(fit.0.size, UVec2::new(2048, 1536));
        let fit = ScreenFit(Letterbox::fit(UVec2::new(3072, 2304)));
        assert_eq!(fit.0.scale, 3.0);
    }
}
