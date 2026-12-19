//! Геометрия экрана и камеры карты — чистая математика без ECS, покрыта тестами.
//!
//! Системы координат:
//! * **физические пиксели окна/канваса** (`Window::physical_cursor_position`), y вниз;
//! * **виртуальный экран 1024×768** — база, под которую свёрстан весь интерфейс оригинала, y вниз;
//!   виртуальный экран масштабируется в окно целым множителем (`Letterbox`);
//! * **пиксели политкарты 1400×1400**, y вниз (`MapView` переводит виртуальный экран ↔ карта);
//! * мир Bevy: начало в центре виртуального экрана, y вверх (`virtual_to_world`).

pub mod atmosphere;
pub mod letterbox;
pub mod map_view;
pub mod minimap;
pub mod polit_lut;
pub mod raster;
pub mod sound;
pub mod strat;
pub mod strat_tex;

pub use letterbox::{BASE_H, BASE_W, Letterbox};
pub use map_view::MapView;

use bevy::math::Vec2;

/// Точка виртуального экрана (y вниз, начало в левом верхнем углу) → координаты мира Bevy
/// (начало в центре экрана, y вверх) для камеры с фиксированной проекцией 1024×768.
pub fn virtual_to_world(v: Vec2) -> Vec2 {
    Vec2::new(v.x - BASE_W / 2.0, BASE_H / 2.0 - v.y)
}
