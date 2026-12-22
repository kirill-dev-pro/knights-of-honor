//! Камера карты: центр (в пикселях карты) и зум, с клампами; политическая карта — в перспективе.

use bevy::math::Vec2;

use super::letterbox::{BASE_H, BASE_W};

/// Политическая карта оригинала (`params.in2`): в виде `viewtexlen` = 836 px карты по глубине, половина
/// ширины у ближнего края — 240, у дальнего — 502; вокруг карты 200 px полей по бокам и 150 сверху и снизу.
const TILT_LEN: f32 = 836.0;
const TILT_NEAR: f32 = 240.0;
const TILT_FAR: f32 = 502.0;
const TILT_BORDER: Vec2 = Vec2::new(200.0, 150.0);
/// Точка, на которой открывается вид, лежит на две пятых глубины выше ближнего края.
const TILT_FOCUS: f32 = TILT_LEN * 2.0 / 5.0;

/// Вид на карту размером `map_size`, показанную на виртуальном экране `screen`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapView {
    /// Точка карты в центре экрана, пиксели карты; в перспективе — точка у ближнего (нижнего) края.
    pub center: Vec2,
    /// Виртуальных пикселей экрана на пиксель карты (в перспективе не меняется).
    pub zoom: f32,
    pub map_size: Vec2,
    pub min_zoom: f32,
    pub max_zoom: f32,
    /// Размер виртуального экрана.
    pub screen: Vec2,
    /// Наклонная политическая карта.
    pub tilt: bool,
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
            screen: Vec2::new(BASE_W, BASE_H),
            tilt: false,
        };
        v.clamp();
        v
    }

    /// Политическая карта в перспективе оригинала.
    pub fn tilted(map_size: Vec2) -> Self {
        let mut v = Self {
            tilt: true,
            zoom: 1.0,
            min_zoom: 1.0,
            max_zoom: 1.0,
            ..Self::new(map_size)
        };
        v.center_on(map_size / 2.0);
        v
    }

    /// Экран сменил размер: вид остаётся на той же точке.
    pub fn resize(&mut self, screen: Vec2) {
        if self.screen != screen {
            self.screen = screen;
            self.clamp();
        }
    }

    /// Увеличение перспективы: по высоте экрана видно столько же карты, сколько в оригинале.
    fn tilt_scale(&self) -> f32 {
        self.screen.y / BASE_H
    }

    /// Полуширина вида (px карты, как на экране 1024) на глубине `t`: 0 — дальний край, 1 — ближний.
    fn tilt_half(t: f32) -> f32 {
        TILT_FAR + (TILT_NEAR - TILT_FAR) * t
    }

    /// Виртуальный экран → пиксели карты.
    pub fn virtual_to_map(&self, v: Vec2) -> Vec2 {
        if !self.tilt {
            return (v - self.screen / 2.0) / self.zoom + self.center;
        }
        let s = v.y / self.screen.y;
        let t = 2.0 * s / (1.0 + s);
        let dx = (v.x - self.screen.x / 2.0) / self.tilt_scale();
        Vec2::new(
            self.center.x + dx / 512.0 * Self::tilt_half(t),
            self.center.y - TILT_LEN + TILT_LEN * t,
        )
    }

    /// Пиксели карты → виртуальный экран.
    pub fn map_to_virtual(&self, m: Vec2) -> Vec2 {
        if !self.tilt {
            return (m - self.center) * self.zoom + self.screen / 2.0;
        }
        // за ближним краем вида перспектива вырождается (t → 2): дальше 1.5 точка всё равно за экраном
        let t = ((m.y - (self.center.y - TILT_LEN)) / TILT_LEN).min(1.5);
        let dx = (m.x - self.center.x) / Self::tilt_half(t).max(1.0) * 512.0;
        Vec2::new(
            self.screen.x / 2.0 + dx * self.tilt_scale(),
            t / (2.0 - t) * self.screen.y,
        )
    }

    /// Виртуальных пикселей на пиксель карты по горизонтали в точке `m`.
    pub fn scale_at(&self, m: Vec2) -> f32 {
        if !self.tilt {
            return self.zoom;
        }
        let t = ((m.y - (self.center.y - TILT_LEN)) / TILT_LEN).min(1.5);
        512.0 / Self::tilt_half(t).max(1.0) * self.tilt_scale()
    }

    /// Сдвиг вида на `delta` виртуальных пикселей (перетаскивание: карта едет за мышью).
    pub fn drag(&mut self, delta: Vec2) {
        let k = if self.tilt {
            // середина экрана: t = 2/3
            let t = 2.0 / 3.0;
            Vec2::new(
                Self::tilt_half(t) / 512.0,
                TILT_LEN / BASE_H * (2.0 - t) * (2.0 - t) / 2.0,
            ) / self.tilt_scale()
        } else {
            Vec2::splat(1.0 / self.zoom)
        };
        self.center -= delta * k;
        self.clamp();
    }

    /// Зум в `factor` раз так, чтобы точка карты под `anchor` (виртуальный экран) осталась на месте.
    pub fn zoom_at(&mut self, anchor: Vec2, factor: f32) {
        if self.tilt {
            return;
        }
        let before = self.virtual_to_map(anchor);
        self.zoom = (self.zoom * factor).clamp(self.min_zoom, self.max_zoom);
        let after = self.virtual_to_map(anchor);
        self.center += before - after;
        self.clamp();
    }

    /// Зум в пределах `[min_zoom, max_zoom]`; карта не уезжает с экрана: если она шире
    /// экрана — край карты не заходит внутрь экрана, если уже — карта по центру.
    pub fn clamp(&mut self) {
        if self.tilt {
            let half = TILT_FAR * self.screen.x / (BASE_W * self.tilt_scale());
            let lo = half - TILT_BORDER.x;
            let hi = self.map_size.x - lo - 1.0;
            self.center.x = if lo < hi {
                self.center.x.clamp(lo, hi)
            } else {
                self.map_size.x / 2.0
            };
            self.center.y = self
                .center
                .y
                .clamp(TILT_LEN - TILT_BORDER.y, self.map_size.y + TILT_BORDER.y - 1.0);
            return;
        }
        self.zoom = self.zoom.clamp(self.min_zoom, self.max_zoom);
        let half = self.screen / 2.0 / self.zoom;
        for axis in 0..2 {
            let (size, h) = (self.map_size[axis], half[axis]);
            self.center[axis] = if size >= 2.0 * h {
                self.center[axis].clamp(h, size - h)
            } else {
                size / 2.0
            };
        }
    }

    /// Поставить точку карты в центр внимания (клик по миникарте, переход к провинции).
    pub fn center_on(&mut self, p: Vec2) {
        self.center = if self.tilt {
            p + Vec2::new(0.0, TILT_FOCUS)
        } else {
            p
        };
        self.clamp();
    }

    /// Точка внимания вида: обратное к [`Self::center_on`].
    pub fn focus(&self) -> Vec2 {
        if self.tilt {
            self.center - Vec2::new(0.0, TILT_FOCUS)
        } else {
            self.center
        }
    }

    /// Видимая часть карты `[min, max]` в пикселях карты (может выходить за карту при малом зуме).
    pub fn visible_rect(&self) -> (Vec2, Vec2) {
        (
            self.virtual_to_map(Vec2::ZERO),
            self.virtual_to_map(self.screen),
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

    /// Перспектива снята с кадра оригинала: cx = 1097 — крайнее правое положение, поля 200 px.
    #[test]
    fn tilt_matches_original_params() {
        let mut v = MapView::tilted(Vec2::splat(1400.0));
        v.center = Vec2::new(5000.0, 5000.0);
        v.clamp();
        assert_eq!(v.center, Vec2::new(1097.0, 1549.0));
        v.center = Vec2::ZERO;
        v.clamp();
        assert_eq!(v.center, Vec2::new(302.0, 686.0));
        let (min, max) = v.visible_rect();
        assert!(approx(min, Vec2::new(-200.0, -150.0)), "{min}");
        assert!(approx(max, Vec2::new(542.0, 686.0)), "{max}");
        for m in [Vec2::new(300.0, 0.0), Vec2::new(100.0, 400.0)] {
            assert!((v.virtual_to_map(v.map_to_virtual(m)) - m).length() < 0.01);
        }
        v.center_on(Vec2::new(700.0, 700.0));
        assert!(approx(v.focus(), Vec2::new(700.0, 700.0)));
        let was = v;
        v.zoom_at(Vec2::new(10.0, 10.0), 2.0);
        assert_eq!(v, was);
    }

    #[test]
    fn wide_screen_shows_more_of_the_map() {
        let mut v = MapView::new(Vec2::splat(1400.0));
        v.zoom = 1.0;
        let (a, b) = v.visible_rect();
        v.resize(Vec2::new(1280.0, 900.0));
        let (c, d) = v.visible_rect();
        assert_eq!((b - a, d - c), (Vec2::new(1024.0, 768.0), Vec2::new(1280.0, 900.0)));
        assert!(approx((c + d) / 2.0, v.center));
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
