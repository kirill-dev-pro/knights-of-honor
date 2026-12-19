//! Миникарта `Maps/Europe/minimap/mini.bmp` 225×123 и рамка видимой области.
//!
//! Что она покрывает (проверено в Q3): `mini.bmp` — **весь мир**, тот же квадрат 1400×1400, что
//! политкарта и `big.bmp` (700×700), сжатый неравномерно: по X в 1400/225 ≈ 6.22 раза, по Y в
//! 1400/123 ≈ 11.38. Корреляция `big.bmp`, ужатого до 225×123, с `mini.bmp` — 0.967, лучшая
//! обрезка — без обрезки; суша/море `big.bmp` совпадает с политкартой на 94.7 % при нулевом сдвиге.
//! Поэтому mini = politmap × (225/1400, 123/1400), без смещения.

use bevy::math::{Rect, Vec2};

use super::map_view::MapView;

/// Размер `mini.bmp`.
pub const MINIMAP_SIZE: Vec2 = Vec2::new(225.0, 123.0);

/// Пиксель политкарты → пиксель миникарты.
pub fn map_to_minimap(p: Vec2, map_size: Vec2) -> Vec2 {
    p * MINIMAP_SIZE / map_size
}

/// Пиксель миникарты → пиксель политкарты.
pub fn minimap_to_map(m: Vec2, map_size: Vec2) -> Vec2 {
    m * map_size / MINIMAP_SIZE
}

/// Видимая часть карты (весь виртуальный экран 1024×768) в пикселях миникарты, обрезанная её краями.
pub fn viewport_frame(view: &MapView) -> Rect {
    let (min, max) = view.visible_rect();
    let a = map_to_minimap(min, view.map_size).max(Vec2::ZERO);
    let b = map_to_minimap(max, view.map_size).min(MINIMAP_SIZE);
    Rect::from_corners(a, b.max(a))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_and_round_trip() {
        let s = Vec2::splat(1400.0);
        assert_eq!(map_to_minimap(Vec2::ZERO, s), Vec2::ZERO);
        assert_eq!(map_to_minimap(s, s), MINIMAP_SIZE);
        let p = Vec2::new(752.0, 648.0); // Богемия
        assert!((minimap_to_map(map_to_minimap(p, s), s) - p).length() < 1e-3);
    }

    #[test]
    fn frame_follows_view_and_is_clamped() {
        let mut v = MapView::new(Vec2::splat(1400.0));
        // старт: карта во всю ширину экрана — рамка во всю ширину миникарты
        let f = viewport_frame(&v);
        assert!(
            f.min.x.abs() < 0.5 && (f.max.x - 225.0).abs() < 0.5,
            "{f:?}"
        );
        assert!(f.height() > 10.0 && f.height() < 123.0);
        // приблизили в 4 раза к центру — рамка в 4 раза уже и по центру
        v.zoom_at(Vec2::new(512.0, 384.0), 4.0);
        let g = viewport_frame(&v);
        assert!((g.width() - 225.0 / 4.0).abs() < 1.0, "{g:?}");
        assert!((g.center() - MINIMAP_SIZE / 2.0).length() < 1.0, "{g:?}");
        assert!(g.min.x >= 0.0 && g.max.y <= 123.0);
    }
}
