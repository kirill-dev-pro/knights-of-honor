//! Камера карты: центр (в пикселях политкарты) и зум, с клампами.

use bevy::math::Vec2;

use super::letterbox::{BASE_H, BASE_W};

/// Вид на карту размером `map_size`, показанную на виртуальном экране 1024×768.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapView {
    /// Точка карты в центре экрана, пиксели карты.
    pub center: Vec2,
    /// Виртуальных пикселей экрана на пиксель карты.
    pub zoom: f32,
    pub map_size: Vec2,
    pub min_zoom: f32,
    pub max_zoom: f32,
}

impl MapView {
    /// Шаг зума на одно деление колеса.
    pub const WHEEL_STEP: f32 = 1.25;

    /// Минимальный зум — вся карта по высоте экрана (Европа целиком), максимальный — 4×.
    /// Старт — карта во всю ширину экрана, по центру.
    pub fn new(map_size: Vec2) -> Self {
        let min_zoom = (BASE_H / map_size.y).min(BASE_W / map_size.x);
        let mut v = Self {
            center: map_size / 2.0,
            zoom: BASE_W / map_size.x,
            map_size,
            min_zoom,
            max_zoom: 4.0,
        };
        v.clamp();
        v
    }

    /// Виртуальный экран → пиксели карты.
    pub fn virtual_to_map(&self, v: Vec2) -> Vec2 {
        (v - Vec2::new(BASE_W, BASE_H) / 2.0) / self.zoom + self.center
    }

    /// Пиксели карты → виртуальный экран.
    pub fn map_to_virtual(&self, m: Vec2) -> Vec2 {
        (m - self.center) * self.zoom + Vec2::new(BASE_W, BASE_H) / 2.0
    }

    /// Сдвиг вида на `delta` виртуальных пикселей (перетаскивание: карта едет за мышью).
    pub fn drag(&mut self, delta: Vec2) {
        self.center -= delta / self.zoom;
        self.clamp();
    }

    /// Зум в `factor` раз так, чтобы точка карты под `anchor` (виртуальный экран) осталась на месте.
    pub fn zoom_at(&mut self, anchor: Vec2, factor: f32) {
        let before = self.virtual_to_map(anchor);
        self.zoom = (self.zoom * factor).clamp(self.min_zoom, self.max_zoom);
        let after = self.virtual_to_map(anchor);
        self.center += before - after;
        self.clamp();
    }

    /// Зум в пределах `[min_zoom, max_zoom]`; карта не уезжает с экрана: если она шире
    /// экрана — край карты не заходит внутрь экрана, если уже — карта по центру.
    pub fn clamp(&mut self) {
        self.zoom = self.zoom.clamp(self.min_zoom, self.max_zoom);
        let half = Vec2::new(BASE_W, BASE_H) / 2.0 / self.zoom;
        for axis in 0..2 {
            let (size, h) = (self.map_size[axis], half[axis]);
            self.center[axis] = if size >= 2.0 * h {
                self.center[axis].clamp(h, size - h)
            } else {
                size / 2.0
            };
        }
    }

    /// Поставить точку карты в центр экрана (клик по миникарте, переход к провинции).
    pub fn center_on(&mut self, p: Vec2) {
        self.center = p;
        self.clamp();
    }

    /// Видимая часть карты `[min, max]` в пикселях карты (может выходить за карту при малом зуме).
    pub fn visible_rect(&self) -> (Vec2, Vec2) {
        (
            self.virtual_to_map(Vec2::ZERO),
            self.virtual_to_map(Vec2::new(BASE_W, BASE_H)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: Vec2, b: Vec2) -> bool {
        (a - b).length() < 1e-3
    }

    #[test]
    fn round_trip() {
        let mut v = MapView::new(Vec2::splat(1400.0));
        v.zoom_at(Vec2::new(300.0, 200.0), 2.0);
        let m = Vec2::new(640.0, 777.0);
        assert!(approx(v.virtual_to_map(v.map_to_virtual(m)), m));
    }

    #[test]
    fn zoom_keeps_anchor_and_clamps() {
        let mut v = MapView::new(Vec2::splat(1400.0));
        v.zoom = 1.0;
        v.clamp();
        let anchor = Vec2::new(512.0, 384.0);
        let before = v.virtual_to_map(anchor);
        v.zoom_at(anchor, MapView::WHEEL_STEP);
        assert!(approx(v.virtual_to_map(anchor), before));
        for _ in 0..50 {
            v.zoom_at(anchor, MapView::WHEEL_STEP);
        }
        assert_eq!(v.zoom, v.max_zoom);
        for _ in 0..50 {
            v.zoom_at(anchor, 1.0 / MapView::WHEEL_STEP);
        }
        assert_eq!(v.zoom, v.min_zoom);
        // на минимальном зуме карта 768×768 по центру: центр закреплён
        assert!(approx(v.center, Vec2::splat(700.0)));
    }

    #[test]
    fn drag_is_clamped_to_map_edges() {
        let mut v = MapView::new(Vec2::splat(1400.0));
        v.zoom = 2.0;
        v.clamp();
        v.drag(Vec2::new(1.0e6, 1.0e6)); // тянем карту вправо-вниз — видим левый верхний угол
        let (min, _) = v.visible_rect();
        assert!(approx(min, Vec2::ZERO));
        v.drag(Vec2::new(-1.0e6, -1.0e6));
        let (_, max) = v.visible_rect();
        assert!(approx(max, Vec2::splat(1400.0)));
    }

    #[test]
    fn drag_moves_map_with_cursor() {
        let mut v = MapView::new(Vec2::splat(1400.0));
        v.zoom = 2.0;
        v.clamp();
        let grab = Vec2::new(500.0, 400.0);
        let under = v.virtual_to_map(grab);
        v.drag(Vec2::new(30.0, -20.0));
        assert!(approx(
            v.virtual_to_map(grab + Vec2::new(30.0, -20.0)),
            under
        ));
    }
}
