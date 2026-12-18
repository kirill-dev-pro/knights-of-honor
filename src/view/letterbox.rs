//! Вписывание виртуального экрана 1024×768 в окно: целый множитель, остальное — поля.

use bevy::math::{UVec2, Vec2};

pub const BASE_W: f32 = 1024.0;
pub const BASE_H: f32 = 768.0;

/// Где на физическом канвасе лежит виртуальный экран 1024×768 и во сколько раз он увеличен.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Letterbox {
    /// Физических пикселей на виртуальный пиксель: целое ≥ 1, если окно вмещает 1024×768,
    /// иначе дробное < 1 (окно меньше базы — уменьшаем, чтобы был виден весь экран).
    pub scale: f32,
    /// Левый верхний угол виртуального экрана на канвасе, физические пиксели.
    pub offset: UVec2,
    /// Размер виртуального экрана на канвасе, физические пиксели.
    pub size: UVec2,
}

impl Letterbox {
    /// `physical` — размер канваса в физических пикселях.
    pub fn fit(physical: UVec2) -> Self {
        let (w, h) = (physical.x.max(1) as f32, physical.y.max(1) as f32);
        let fit = (w / BASE_W).min(h / BASE_H);
        let scale = if fit >= 1.0 { fit.floor() } else { fit };
        let size = UVec2::new(
            ((BASE_W * scale).round() as u32).clamp(1, physical.x.max(1)),
            ((BASE_H * scale).round() as u32).clamp(1, physical.y.max(1)),
        );
        let offset = (physical.max(UVec2::ONE) - size) / 2;
        Self {
            scale,
            offset,
            size,
        }
    }

    /// Физическая точка канваса → виртуальный экран; `None`, если точка в полях.
    pub fn physical_to_virtual(&self, p: Vec2) -> Option<Vec2> {
        let v = (p - self.offset.as_vec2()) / self.scale;
        (v.x >= 0.0 && v.y >= 0.0 && v.x < BASE_W && v.y < BASE_H).then_some(v)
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
    }

    #[test]
    fn integer_scale_with_bars() {
        // 2560×1600 (Retina 1280×800 логических): по ширине 2.5, по высоте 2.08 → 2
        let lb = Letterbox::fit(UVec2::new(2560, 1600));
        assert_eq!(lb.scale, 2.0);
        assert_eq!(lb.size, UVec2::new(2048, 1536));
        assert_eq!(lb.offset, UVec2::new(256, 32));
        assert_eq!(
            lb.physical_to_virtual(Vec2::new(256.0, 32.0)),
            Some(Vec2::ZERO)
        );
        assert_eq!(
            lb.physical_to_virtual(Vec2::new(1280.0, 800.0)),
            Some(Vec2::new(512.0, 384.0))
        );
        assert_eq!(lb.physical_to_virtual(Vec2::new(100.0, 800.0)), None);
    }

    #[test]
    fn small_window_scales_down() {
        let lb = Letterbox::fit(UVec2::new(800, 600));
        assert!((lb.scale - 0.78125).abs() < 1e-6);
        assert_eq!(lb.size, UVec2::new(800, 600));
        assert_eq!(
            lb.physical_to_virtual(Vec2::new(400.0, 300.0)),
            Some(Vec2::new(512.0, 384.0))
        );
    }

    #[test]
    fn degenerate_window_does_not_panic() {
        let lb = Letterbox::fit(UVec2::ZERO);
        assert!(lb.scale > 0.0);
        assert!(lb.size.x >= 1 && lb.size.y >= 1);
    }
}
