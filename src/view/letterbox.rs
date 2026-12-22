//! Виртуальный экран на канвасе: целый множитель, экран не меньше 1024×768 и занимает всё окно.

use bevy::math::{UVec2, Vec2};

pub const BASE_W: f32 = 1024.0;
pub const BASE_H: f32 = 768.0;

/// Как виртуальный экран лежит на канвасе: он занимает всю вкладку, целый множитель, не меньше 1024×768.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Letterbox {
    /// Физических пикселей на виртуальный пиксель: целое ≥ 1, если окно вмещает 1024×768,
    /// иначе дробное < 1 (окно меньше базы — уменьшаем, чтобы был виден весь интерфейс).
    pub scale: f32,
    /// Левый верхний угол виртуального экрана на канвасе, физические пиксели (остаток от деления).
    pub offset: UVec2,
    /// Размер виртуального экрана на канвасе, физические пиксели.
    pub size: UVec2,
    /// Размер виртуального экрана, виртуальные пиксели (чётный, чтобы середина была целой).
    pub screen: Vec2,
}

impl Letterbox {
    /// `physical` — размер канваса в физических пикселях.
    pub fn fit(physical: UVec2) -> Self {
        let phys = physical.max(UVec2::ONE);
        let fit = (phys.x as f32 / BASE_W).min(phys.y as f32 / BASE_H);
        let scale = if fit >= 1.0 { fit.floor() } else { fit };
        let even = |p: u32, base: f32| ((p as f32 / scale + 1e-3) as u32 / 2 * 2).max(base as u32);
        let screen = UVec2::new(even(phys.x, BASE_W), even(phys.y, BASE_H)).as_vec2();
        let size = (screen * scale)
            .round()
            .as_uvec2()
            .clamp(UVec2::ONE, phys);
        Self {
            scale,
            offset: (phys - size) / 2,
            size,
            screen,
        }
    }

    /// Физическая точка канваса → виртуальный экран; `None`, если точка вне его.
    pub fn physical_to_virtual(&self, p: Vec2) -> Option<Vec2> {
        let v = (p - self.offset.as_vec2()) / self.scale;
        (v.x >= 0.0 && v.y >= 0.0 && v.x < self.screen.x && v.y < self.screen.y).then_some(v)
    }
}

/// Место панели на экране больше 1024×768. Раскладки оригинала свёрстаны под 1024×768; каждая панель
/// остаётся в этих координатах, а сдвигается вся доска 1024×768, прижатая к своему краю.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Place {
    TopLeft,
    Top,
    TopRight,
    Center,
    BottomLeft,
    BottomRight,
}

impl Place {
    pub const ALL: [Place; 6] = [
        Place::TopLeft,
        Place::Top,
        Place::TopRight,
        Place::Center,
        Place::BottomLeft,
        Place::BottomRight,
    ];

    /// Левый верхний угол доски 1024×768 на виртуальном экране.
    pub fn origin(self, screen: Vec2) -> Vec2 {
        let free = screen - Vec2::new(BASE_W, BASE_H);
        let k = match self {
            Place::TopLeft => Vec2::ZERO,
            Place::Top => Vec2::new(0.5, 0.0),
            Place::TopRight => Vec2::new(1.0, 0.0),
            Place::Center => Vec2::splat(0.5),
            Place::BottomLeft => Vec2::new(0.0, 1.0),
            Place::BottomRight => Vec2::ONE,
        };
        (free * k).floor()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_base_is_scale_one() {
        let lb = Letterbox::fit(UVec2::new(1024, 768));
        assert_eq!(lb.scale, 1.0);
        assert_eq!(lb.offset, UVec2::ZERO);
        assert_eq!(lb.size, UVec2::new(1024, 768));
        assert_eq!(lb.screen, Vec2::new(1024.0, 768.0));
        for p in Place::ALL {
            assert_eq!(p.origin(lb.screen), Vec2::ZERO);
        }
    }

    #[test]
    fn fills_the_whole_canvas_with_integer_scale() {
        let lb = Letterbox::fit(UVec2::new(2560, 1600));
        assert_eq!(lb.scale, 2.0);
        assert_eq!(lb.screen, Vec2::new(1280.0, 800.0));
        assert_eq!((lb.offset, lb.size), (UVec2::ZERO, UVec2::new(2560, 1600)));
        assert_eq!(
            lb.physical_to_virtual(Vec2::new(1280.0, 800.0)),
            Some(Vec2::new(640.0, 400.0))
        );
        let lb = Letterbox::fit(UVec2::new(1513, 801));
        assert_eq!(lb.screen, Vec2::new(1512.0, 800.0));
        assert_eq!(Place::BottomRight.origin(lb.screen), Vec2::new(488.0, 32.0));
        assert_eq!(Place::Center.origin(lb.screen), Vec2::new(244.0, 16.0));
        // остаток меньше двух пикселей
        assert!((UVec2::new(1513, 801) - lb.size).max_element() < 2);
    }

    #[test]
    fn small_window_scales_down_and_still_fills() {
        let lb = Letterbox::fit(UVec2::new(1000, 600));
        assert!((lb.scale - 0.78125).abs() < 1e-6);
        assert_eq!(lb.screen, Vec2::new(1280.0, 768.0));
        assert_eq!(lb.size, UVec2::new(1000, 600));
    }

    #[test]
    fn degenerate_window_does_not_panic() {
        let lb = Letterbox::fit(UVec2::ZERO);
        assert!(lb.scale > 0.0);
        assert!(lb.size.x >= 1 && lb.size.y >= 1);
    }
}
