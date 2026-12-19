//! Knights of Honor (Black Sea Studios, 2004) — личный preservation-ремейк в браузере.
//!
//! * [`data`] — декодеры форматов игры и таблицы (чистые функции, без Bevy);
//! * [`sim`] — экономическое ядро (headless, детерминированное; `docs/SIM.md`);
//! * [`view`] — геометрия экрана 1024×768 и камеры карты (чистая математика);
//! * [`game`] — Bevy-слой: плагин, системы, ассеты.
//!
//! План и вехи — `PLAN.md`, сборка — `docs/ENGINE.md`.

pub mod data;
pub mod game;
pub mod sim;
pub mod view;

use bevy::asset::AssetMetaCheck;
use bevy::prelude::*;
use bevy::window::WindowResolution;

/// Папка ассетов: на вебе trunk кладёт `web/assets` в `dist/assets` (URL `assets/...`),
/// нативно Bevy читает её относительно корня крейта.
const ASSET_DIR: &str = if cfg!(target_arch = "wasm32") {
    "assets"
} else {
    "web/assets"
};

pub fn app() -> App {
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Knights of Honor — remake".into(),
                    resolution: WindowResolution::new(1024, 768),
                    canvas: Some("#koh-canvas".into()),
                    fit_canvas_to_parent: true,
                    // колесо и правая кнопка не должны скроллить страницу/открывать меню браузера
                    prevent_default_event_handling: true,
                    ..default()
                }),
                ..default()
            })
            .set(AssetPlugin {
                file_path: ASSET_DIR.into(),
                // на вебе не запрашивать `*.meta` (иначе 404 на каждый файл)
                meta_check: AssetMetaCheck::Never,
                ..default()
            }),
    )
    .add_plugins(game::KohPlugin);
    app
}

pub fn run() {
    app().run();
}
