//! Геометрия стратегической карты и стартовая расстановка — чистая математика, покрыта тестами.
//!
//! Системы координат стратегического вида:
//! * **мировые px** — 0…28 672 по обеим осям (позиции в `*.ini`, клетка 16 px);
//! * **px стратегической карты** («страт-px») — мир, сжатый по вертикали 9/16 (вид сверху под углом):
//!   x = мир.x, y = мир.y × 9/16; карта 28 672 × 16 128. В них же рисуют все спрайты оригинала
//!   (текстуры 320 × 180, клетка 16 × 9), и в них работает [`super::MapView`] стратегического вида.

use bevy::math::Vec2;

use crate::data::strat::DevLevels;
use crate::data::worldmap::CELL_PX;

/// Ширина мира, px.
pub const WORLD_PX: f32 = 28_672.0;
/// Размер стратегической карты в страт-px.
pub const STRAT_SIZE: Vec2 = Vec2::new(WORLD_PX, WORLD_PX * 9.0 / 16.0);
/// Клетка в страт-px.
pub const CELL_STRAT: Vec2 = Vec2::new(CELL_PX as f32, CELL_PX as f32 * 9.0 / 16.0);
/// Масштабы стратегического вида: от 1/8 (≈ 8 000 px мира на экране) до 2.
pub const MIN_ZOOM: f32 = 0.125;
pub const MAX_ZOOM: f32 = 2.0;
/// Зум при переходе с политкарты и на старте — 1:1, как в оригинале.
pub const DEFAULT_ZOOM: f32 = 1.0;

pub fn world_to_strat(w: Vec2) -> Vec2 {
    Vec2::new(w.x, w.y * 9.0 / 16.0)
}

pub fn strat_to_world(s: Vec2) -> Vec2 {
    Vec2::new(s.x, s.y * 16.0 / 9.0)
}

/// Точка политкарты 1400 × 1400 ↔ страт-px (одна Европа в разных масштабах).
pub fn polit_to_strat(p: Vec2, polit_size: f32) -> Vec2 {
    world_to_strat(p * (WORLD_PX / polit_size))
}

pub fn strat_to_polit(s: Vec2, polit_size: f32) -> Vec2 {
    strat_to_world(s) * (polit_size / WORLD_PX)
}

/// Точка замка (`castle_pt`, сетка 1792) → мировые px (центр клетки).
pub fn castle_world(castle_pt: [u32; 2]) -> Vec2 {
    Vec2::new(castle_pt[0] as f32, castle_pt[1] as f32) * CELL_PX as f32
        + Vec2::splat(CELL_PX as f32 / 2.0)
}

/// Страт-px (y вниз) → локальные координаты корня стратегической карты (центр, y вверх).
pub fn strat_local(s: Vec2) -> Vec2 {
    Vec2::new(s.x - STRAT_SIZE.x / 2.0, STRAT_SIZE.y / 2.0 - s.y)
}

/// Порядок отрисовки по глубине: ниже на экране — ближе (z растёт с y).
pub fn depth(s: Vec2) -> f32 {
    s.y / STRAT_SIZE.y
}

/// Уровень мипа текстур для зума (виртуальных px на страт-px) и целого масштаба экрана.
pub fn mip_lod(zoom: f32, screen_scale: f32) -> f32 {
    (-(zoom * screen_scale.max(1.0)).log2()).max(0.0)
}

/// Направление армии (8 сторон листа `army_walk`): 0 — на зрителя (юг), дальше по часовой
/// на экране: 1 — юго-запад, 2 — запад, 3 — северо-запад, 4 — север, 5 — северо-восток, 6 — восток, 7 — юго-восток.
pub fn dir8(v: Vec2) -> u8 {
    if v.length_squared() < 1e-6 {
        return 0;
    }
    let a = (-v.x).atan2(v.y); // 0 — вниз, π/2 — влево
    let step = std::f32::consts::FRAC_PI_4;
    ((a / step).round() as i32).rem_euclid(8) as u8
}

/// Хеш для стартовой расстановки (провинция/зона + «соль»): 0…99.
pub fn percent_hash(id: u32, salt: u32) -> u32 {
    let mut h = id.wrapping_mul(0x9E37_79B9) ^ salt.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h % 100
}

/// Выбор по долям (проценты, сумма ~100): индекс доли, в которую попал `p` (0…99).
pub fn pick_share(shares: &[u32], p: u32) -> usize {
    let mut acc = 0;
    for (i, &s) in shares.iter().enumerate() {
        acc += s;
        if p < acc {
            return i;
        }
    }
    shares.len().saturating_sub(1)
}

/// Набор замков по вере провинции (`Defs/Structures/Castle/wcastle{1..5}.house`): 1 и 4 — католики и
/// язычники, 3 и 5 — православные, 2 — мусульмане. Из двух наборов игра берёт случайный при создании
/// партии; здесь — по номеру провинции.
pub fn castle_culture(religion: &str, province: u32) -> u8 {
    let second = (province.wrapping_mul(2_654_435_761) >> 16) & 1 == 1;
    match (religion, second) {
        ("muslim", _) => 2,
        ("orthodox", false) => 3,
        ("orthodox", true) => 5,
        (_, false) => 1,
        (_, true) => 4,
    }
}

/// Архитектура зон: `arab` у мусульман, у язычников — свои святилища (`stonehenge_1`), иначе `euro`.
pub fn zone_culture(religion: &str) -> &'static str {
    match religion {
        "muslim" => "arab",
        "pagan" => "pagan",
        _ => "euro",
    }
}

/// Стартовый уровень города 0…11 (`town1_lvl_<размер 1–4>-<укрепления 1–3>`).
///
/// Приближение до Q4 (там уровень даст симуляция): размер — по долям `castle_levels` эпохи,
/// стены — `castle_wall`, башни — `castle_towers` (`devlevels.ini`), выбор детерминирован по id провинции.
pub fn town_level(province: u32, dev: &DevLevels) -> u8 {
    let size = pick_share(&dev.castle_levels, percent_hash(province, 1)).min(3) as u8;
    let walls = percent_hash(province, 2) < dev.castle_wall;
    let towers =
        walls && percent_hash(province, 3) < dev.castle_towers * 100 / dev.castle_wall.max(1);
    size * 3 + walls as u8 + towers as u8
}

/// Стартовый уровень зоны 0…2 по долям `zone_levels` (детерминированно по номеру зоны).
pub fn zone_level(zone: u32, dev: &DevLevels) -> u8 {
    pick_share(&dev.zone_levels, percent_hash(zone, 7)).min(2) as u8
}

/// Положение на отрезке пути: `t` — пройденная доля 0…1 между двумя точками.
pub fn lerp_path(points: &[Vec2], travelled: f32) -> (Vec2, Vec2) {
    let mut left = travelled.max(0.0);
    for w in points.windows(2) {
        let seg = w[1] - w[0];
        let len = seg.length();
        if left <= len && len > 0.0 {
            return (w[0] + seg * (left / len), seg);
        }
        left -= len;
    }
    let last = points.last().copied().unwrap_or(Vec2::ZERO);
    let dir = match points {
        [.., a, b] => *b - *a,
        _ => Vec2::ZERO,
    };
    (last, dir)
}

/// Длина ломаной.
pub fn path_len(points: &[Vec2]) -> f32 {
    points.windows(2).map(|w| (w[1] - w[0]).length()).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev() -> DevLevels {
        DevLevels {
            villages: 55,
            zone_levels: vec![50, 40, 10],
            castle_levels: vec![30, 40, 20, 10],
            castle_wall: 30,
            castle_buildings: 20,
            castle_towers: 20,
        }
    }

    #[test]
    fn projection_round_trip() {
        let w = Vec2::new(6560.0, 16976.0);
        let s = world_to_strat(w);
        assert_eq!(s, Vec2::new(6560.0, 9549.0));
        assert!((strat_to_world(s) - w).length() < 1e-3);
        assert_eq!(STRAT_SIZE, Vec2::new(28672.0, 16128.0));
        let p = Vec2::new(700.0, 700.0);
        assert!((strat_to_polit(polit_to_strat(p, 1400.0), 1400.0) - p).length() < 1e-3);
        assert_eq!(polit_to_strat(Vec2::splat(1400.0), 1400.0), STRAT_SIZE);
        assert_eq!(castle_world([410, 1061]), Vec2::new(6568.0, 16984.0));
        assert_eq!(strat_local(Vec2::ZERO), Vec2::new(-14336.0, 8064.0));
    }

    #[test]
    fn eight_directions() {
        assert_eq!(dir8(Vec2::new(0.0, 1.0)), 0); // вниз по экрану — на зрителя
        assert_eq!(dir8(Vec2::new(-1.0, 1.0)), 1);
        assert_eq!(dir8(Vec2::new(-1.0, 0.0)), 2);
        assert_eq!(dir8(Vec2::new(0.0, -1.0)), 4);
        assert_eq!(dir8(Vec2::new(1.0, 0.0)), 6);
        assert_eq!(dir8(Vec2::new(1.0, 0.9)), 7);
        assert_eq!(dir8(Vec2::ZERO), 0);
    }

    #[test]
    fn mip_levels() {
        assert_eq!(mip_lod(1.0, 1.0), 0.0);
        assert_eq!(mip_lod(2.0, 1.0), 0.0);
        assert_eq!(mip_lod(0.125, 1.0), 3.0);
        assert_eq!(mip_lod(0.25, 2.0), 1.0);
    }

    #[test]
    fn shares_and_levels() {
        assert_eq!(pick_share(&[30, 40, 20, 10], 0), 0);
        assert_eq!(pick_share(&[30, 40, 20, 10], 30), 1);
        assert_eq!(pick_share(&[30, 40, 20, 10], 99), 3);
        assert_eq!(pick_share(&[50, 40], 99), 1);
        let d = dev();
        let levels: Vec<u8> = (1..=168).map(|p| town_level(p, &d)).collect();
        assert!(levels.iter().all(|&l| l < 12));
        // распределение размеров близко к долям эпохи: малых и средних больше, чем крупнейших
        let tier = |t: u8| levels.iter().filter(|&&l| l / 3 == t).count();
        assert!(tier(1) > tier(3) && tier(0) > tier(3), "{levels:?}");
        // детерминизм
        assert_eq!(town_level(34, &d), town_level(34, &d));
        assert!((0..1015).all(|z| zone_level(z, &d) <= 2));
        assert_eq!(castle_culture("muslim", 7), 2);
        assert!([1, 4].contains(&castle_culture("pagan", 7)));
        assert_eq!(zone_culture("muslim"), "arab");
    }

    #[test]
    fn path_interpolation() {
        let pts = [Vec2::ZERO, Vec2::new(10.0, 0.0), Vec2::new(10.0, 10.0)];
        assert_eq!(path_len(&pts), 20.0);
        assert_eq!(lerp_path(&pts, 5.0).0, Vec2::new(5.0, 0.0));
        let (p, d) = lerp_path(&pts, 15.0);
        assert_eq!(p, Vec2::new(10.0, 5.0));
        assert_eq!(dir8(d), 0);
        assert_eq!(lerp_path(&pts, 99.0).0, Vec2::new(10.0, 10.0));
    }
}
