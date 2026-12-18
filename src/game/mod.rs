//! Bevy-слой: плагин ремейка, камера, карта, HUD.

pub mod assets;
pub mod hud;
pub mod map;
pub mod screen;

use bevy::prelude::*;

use crate::view::Letterbox;

/// Всё, что относится к ремейку, поверх `DefaultPlugins`.
pub struct KohPlugin;

impl Plugin for KohPlugin {
    fn build(&self, app: &mut App) {
        app.init_asset::<assets::RawBytes>()
            .init_asset_loader::<assets::RawBytesLoader>()
            // поля вокруг экрана 1024×768 и море за краем карты — тёмный сланец интерфейса
            .insert_resource(ClearColor(Color::srgb_u8(0x1c, 0x1d, 0x1a)))
            .insert_resource(screen::ScreenFit(Letterbox::fit(UVec2::new(1024, 768))))
            .add_systems(
                Startup,
                (screen::spawn_camera, map::spawn_map, hud::spawn_hud),
            )
            .add_systems(
                Update,
                (
                    screen::fit_viewport,
                    hud::build_hud_mask,
                    map::finish_loading,
                    map::map_input,
                    map::apply_map_view,
                    map::hover_province,
                )
                    .chain(),
            );
    }
}
