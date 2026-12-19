//! Bevy-слой: плагин ремейка, камера, карта, политический слой, HUD, окна.

pub mod assets;
pub mod hud;
pub mod load;
pub mod map;
pub mod polit;
pub mod screen;
pub mod text;
pub mod ui;
pub mod windows;

use bevy::prelude::*;
use bevy::sprite_render::Material2dPlugin;

use crate::view::Letterbox;

/// Всё, что относится к ремейку, поверх `DefaultPlugins`.
pub struct KohPlugin;

impl Plugin for KohPlugin {
    fn build(&self, app: &mut App) {
        app.init_asset::<assets::RawBytes>()
            .init_asset_loader::<assets::RawBytesLoader>()
            .add_plugins(Material2dPlugin::<polit::PolitMaterial>::default())
            // поля вокруг экрана 1024×768 и море за краем карты — тёмный сланец интерфейса
            .insert_resource(ClearColor(Color::srgb_u8(0x1c, 0x1d, 0x1a)))
            .insert_resource(screen::ScreenFit(Letterbox::fit(UVec2::new(1024, 768))))
            .init_resource::<ui::UiPointer>()
            .init_resource::<ui::OpenWindows>()
            .add_systems(
                Startup,
                (
                    screen::spawn_camera,
                    map::spawn_map,
                    hud::spawn_hud,
                    load::start_loading,
                ),
            )
            .add_systems(
                Update,
                (
                    screen::fit_viewport,
                    hud::build_hud_mask,
                    load::finish_loading,
                    (polit::spawn_polit_layer, polit::spawn_markers, ui::spawn_ui)
                        .run_if(resource_added::<load::GameData>),
                    ui::update_pointer,
                    ui::hotkeys,
                    ui::ui_clicks,
                    hud::minimap_input,
                    map::map_input,
                    map::apply_map_view,
                    map::hover_province,
                )
                    .chain(),
            )
            .add_systems(
                Update,
                (
                    polit::update_polit_layer,
                    polit::scale_markers,
                    polit::update_hover_name,
                    hud::update_minimap_frame,
                    hud::update_info_line,
                    ui::hud_buttons_hover,
                    ui::refresh_windows,
                    text::layout_bitmap_text,
                )
                    .chain()
                    .after(map::hover_province),
            );
    }
}
