//! Геометрия экрана и камеры карты — чистая математика без ECS, покрыта тестами.
//!
//! Системы координат:
//! * **физические пиксели окна/канваса** (`Window::physical_cursor_position`), y вниз;
//! * **виртуальный экран** `W×H` ≥ 1024×768, y вниз: занимает всё окно с целым множителем (`Letterbox`);
//!   по нему ходит карта;
//! * **доска 1024×768** — база, под которую свёрстан весь интерфейс оригинала, y вниз; каждая панель
//!   прижата вместе со своей доской к краю экрана (`Place`);
//! * **пиксели политкарты 1400×1400**, y вниз (`MapView` переводит виртуальный экран ↔ карта);
//! * мир Bevy: начало в центре виртуального экрана, y вверх (`virtual_to_world`).

pub mod atmosphere;
pub mod letterbox;
pub mod map_view;
pub mod minimap;
pub mod polit_lut;
pub mod polit_paint;
pub mod raster;
pub mod sound;
pub mod strat;
pub mod strat_tex;

pub use letterbox::{BASE_H, BASE_W, Letterbox, Place};
pub use map_view::MapView;

use bevy::math::Vec2;

/// Точка доски интерфейса 1024×768 (y вниз, начало в левом верхнем углу) → координаты Bevy относительно
/// середины доски (y вверх). Доски стоят по местам [`Place`]; у [`Place::Center`] это координаты мира.
pub fn virtual_to_world(v: Vec2) -> Vec2 {
    Vec2::new(v.x - BASE_W / 2.0, BASE_H / 2.0 - v.y)
}

/// Точка виртуального экрана размером `screen` → координаты мира Bevy (начало в центре экрана, y вверх).
pub fn screen_to_world(v: Vec2, screen: Vec2) -> Vec2 {
    Vec2::new(v.x - screen.x / 2.0, screen.y / 2.0 - v.y)
}
