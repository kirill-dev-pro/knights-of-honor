//! Камера и вписывание виртуального экрана 1024×768 в окно целым множителем.

use bevy::camera::{ScalingMode, Viewport};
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
