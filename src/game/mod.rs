//! Bevy-слой: плагин ремейка, камера, карта, политический слой, HUD, окна.

#![allow(clippy::type_complexity, clippy::too_many_arguments)]

pub mod advantages;
pub mod ai;
pub mod army;
pub mod army_map;
pub mod army_ui;
pub mod assets;
mod audience;
pub mod atmosphere;
pub mod battle_rt_view;
pub mod battle_ui;
pub mod battle_view;
pub mod campaign;
pub mod castle;
pub mod court;
pub mod cursor;
pub mod diplomacy;
pub mod elections;
pub mod endgame;
pub mod events;
pub mod family;
pub mod foreign;
pub mod front;
pub mod hud;
pub mod load;
pub mod map;
pub mod map_layers;
pub mod news;
pub mod noble_menu;
pub mod orig;
pub mod parts;
pub mod polit;
pub mod polit_ui;
pub mod polit_view;
pub mod rebels;
pub mod religion;
pub mod screen;
pub mod q32_debug;
pub mod q34_debug;
pub mod q36_debug;
pub mod q38_debug;
pub mod ship;
pub mod siege_ui;
pub mod sim;
pub mod sound;
pub mod start;
pub mod strat;
pub mod tablets;
pub mod text;
pub mod town;
pub mod ui;
pub mod windows;
pub mod zones_ui;

use bevy::prelude::*;
use bevy::sprite_render::Material2dPlugin;

use crate::view::Letterbox;

/// Всё, что относится к ремейку, поверх `DefaultPlugins`.
pub struct KohPlugin;

impl Plugin for KohPlugin {
    fn build(&self, app: &mut App) {
        app.init_asset::<assets::RawBytes>()
            .init_asset_loader::<assets::RawBytesLoader>()
            // экономическое ядро (Q5) и окно города (Q6)
            .add_plugins((
                orig::OrigPlugin,
                sim::SimPlugin,
                town::TownPlugin,
                (castle::CastlePlugin, zones_ui::ZonesUiPlugin),
            ))
            .add_plugins(news::NewsPlugin)
            // двор (Q9)
            .add_plugins((court::CourtPlugin, noble_menu::NobleMenuPlugin))
            .add_plugins(court::spies::SpiesPlugin)
            // дипломатия: аудиенция D, слухи Shift+F7, значки договоров (Q11)
            .add_plugins((diplomacy::DiplomacyPlugin, audience::AudiencePlugin))
            // выборы императора: окно Y, заявка на титул из окна семьи, строка императора (Q19)
            .add_plugins(elections::ElectionsPlugin)
            // вера: окно «Церковь» (C), религиозный вид Num4 (Q12)
            .add_plugins(religion::ReligionPlugin)
            // королевская семья: окно F5, претензии, вести (Q10)
            .add_plugins(family::FamilyPlugin)
            // товары, редкости и преимущества державы (Q8)
            .add_plugins(advantages::AdvantagesPlugin)
            // события: планировщик, свитки, журнал (Q20)
            .add_plugins(events::EventsPlugin)
            // армии на карте: граф, фигуры, панель армии и найм (Q14)
            .add_plugins(army_ui::ArmyUiPlugin)
            // чужая провинция и держава: панель внизу, свитки, аудиенция по портрету короля
            .add_plugins(foreign::ForeignPlugin)
            .add_plugins(polit_view::PolitViewPlugin)
            .add_plugins(polit_ui::PolitUiPlugin)
            // бой на карте: панель, табличка исхода, вести, знаки боёв, Shift+B (Q15)
            .add_plugins(battle_ui::BattleUiPlugin)
            // боевой вид: свиток «I'll Lead», сцена, построения, фильтры, медальоны (Q16)
            .add_plugins(battle_view::BattleViewPlugin)
            // realtime-поле боя, который ведёт игрок: бойцы, приказы, камера, миникарта (Q28)
            .add_plugins(battle_rt_view::BattleRtViewPlugin)
            // бунтовщики и лоялисты: отладочные клавиши Shift+N / Shift+L (Q18)
            .add_plugins(rebels::RebelsPlugin)
            // осады и штурм: слой стен и машин в боевом виде, взятие власти, Shift+S (Q17)
            .add_plugins(siege_ui::SiegeUiPlugin)
            .add_plugins(ai::AiPlugin)
            // атмосфера карты: погода, дождь/снег, туман, прибой, блик, Shift+W (Q26)
            .add_plugins(atmosphere::AtmospherePlugin)
            // звук: музыка по состояниям, эффекты, голоса, громкости окна настроек (Q24)
            .add_plugins(sound::SoundPlugin)
            // старт кампании, меню, сохранения (Q4)
            .add_plugins((front::FrontPlugin, campaign::CampaignPlugin))
            // концовки, счёт партии, окна сохранения, автосохранение, Shift+Z / Shift+A (Q22)
            .add_plugins(endgame::EndgamePlugin)
            // HUD-рама: таблички Силы/казны, кнопки миникарты, курсоры .ani, HD-сэмплеры (Q25)
            .add_plugins((tablets::TabletsPlugin, cursor::CursorPlugin))
            // слои карты «Портреты / Значки / Названия» (кнопки миникарты)
            .add_plugins(map_layers::MapLayersPlugin)
            .add_plugins(Material2dPlugin::<polit::PolitMaterial>::default())
            .add_plugins(Material2dPlugin::<strat::GroundMaterial>::default())
            .add_plugins(Material2dPlugin::<strat::TreesMaterial>::default())
            // поля вокруг экрана 1024×768 и море за краем карты — тёмный сланец интерфейса
            .insert_resource(ClearColor(Color::srgb_u8(0x1c, 0x1d, 0x1a)))
            .insert_resource(screen::ScreenFit(Letterbox::fit(UVec2::new(1024, 768))))
            .init_resource::<ui::UiPointer>()
            .init_resource::<ui::OpenWindows>()
            .init_resource::<ship::ShipArt>()
            .add_systems(PreUpdate, screen::track_cursor)
            .add_systems(
                PostUpdate,
                screen::place_panels.before(bevy::transform::TransformSystems::Propagate),
            )
            .add_systems(
                Startup,
                (
                    screen::spawn_camera,
                    screen::spawn_boards,
                    map::setup_map,
                    polit::load_base,
                    hud::spawn_hud,
                    load::start_loading,
                    strat::start_strat_loading,
                    army::load_path_art,
                ),
            )
            .add_systems(
                Update,
                (
                    screen::fit_viewport,
                    (hud::build_hud_mask, hud::stretch_fill, ui::place_windows),
                    load::finish_loading,
                    (
                        polit::build_ids,
                        ui::spawn_ui,
                    )
                        .run_if(resource_added::<load::GameData>),
                    strat::strat_loading,
                    army::army_keys,
                    ui::update_pointer,
                    ui::hotkeys,
                    ui::ui_clicks,
                    strat::sync_view,
                    hud::minimap_input,
                    army::army_input,
                    map::map_input,
                    map::apply_map_view,
                    map::hover_province,
                )
                    .chain(),
            )
            .add_systems(
                Update,
                (
                    strat::scale_markers,
                    hud::hide_minimap,
                    hud::update_minimap_frame,
                    ui::hud_buttons_hover,
                    ui::refresh_windows,
                    text::layout_bitmap_text,
                )
                    .chain()
                    .after(map::hover_province),
            )
            .add_systems(
                Update,
                (
                    strat::update_strat_layer,
                    strat::animate_frames,
                    strat::drift_clouds,
                    (ship::debug_sea_battle, q32_debug::debug_q32, q34_debug::debug_q34, q36_debug::debug_q36, q38_debug::debug_q38, army::sync_armies, army::draw_path).chain(),
                )
                    .after(map::hover_province),
            );
    }
}
