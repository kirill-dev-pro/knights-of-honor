//! Подсветка провинции под курсором: рисует/стирает провинцию в RGBA-оверлее размером с политкарту.
//! Чистая функция над байтами — тестируется без GPU.

use crate::data::politmap::{PoliticalMap, ProvinceId};

/// Заливка провинции (позолота текста интерфейса `#ffc85a`, полупрозрачная).
pub const FILL: [u8; 4] = [255, 200, 90, 70];
/// Контур провинции.
pub const EDGE: [u8; 4] = [255, 226, 150, 255];

/// Закрашивает (`on = true`) или стирает провинцию `id` в оверлее `rgba` (строки сверху вниз,
/// 4 байта на пиксель, размер как у карты). `bbox` — её `[x0, y0, x1, y1]` из
/// [`PoliticalMap::bounding_boxes`], чтобы не обходить всю карту.
pub fn paint_province(
    rgba: &mut [u8],
    map: &PoliticalMap,
    id: ProvinceId,
    bbox: [u32; 4],
    on: bool,
) {
    let w = map.width() as usize;
    debug_assert_eq!(rgba.len(), w * map.height() as usize * 4);
    let ids = map.ids();
    let [x0, y0, x1, y1] = bbox.map(|v| v as usize);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let i = y * w + x;
            if ids[i] != id {
                continue;
            }
            let px = &mut rgba[i * 4..i * 4 + 4];
            if !on {
                px.copy_from_slice(&[0; 4]);
                continue;
            }
            let at = |xx: i64, yy: i64| map.province_at(xx, yy);
            let (xi, yi) = (x as i64, y as i64);
            let edge = [(-1, 0), (1, 0), (0, -1), (0, 1)]
                .iter()
                .any(|(dx, dy)| at(xi + dx, yi + dy) != Some(id));
            px.copy_from_slice(if edge { &EDGE } else { &FILL });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny_map() -> PoliticalMap {
        // 4×3, провинция 5 — квадрат 3×3 слева, справа море
        let (w, h) = (4u32, 3u32);
        let mut b = vec![0u8; 54 + 8 + 4 * 3];
        b[0..2].copy_from_slice(b"BM");
        b[10..14].copy_from_slice(&62u32.to_le_bytes());
        b[14..18].copy_from_slice(&40u32.to_le_bytes());
        b[18..22].copy_from_slice(&w.to_le_bytes());
        b[22..26].copy_from_slice(&(-(h as i32)).to_le_bytes());
        b[28..30].copy_from_slice(&8u16.to_le_bytes());
        b[46..50].copy_from_slice(&2u32.to_le_bytes());
        b[58] = 5; // палитра[1].B = 5
        for y in 0..3 {
            for x in 0..3 {
                b[62 + y * 4 + x] = 1;
            }
        }
        PoliticalMap::from_bmp(&b).unwrap()
    }

    #[test]
    fn paints_edge_and_fill_then_clears() {
        let m = tiny_map();
        let bbox = m.bounding_boxes()[5].unwrap();
        let mut rgba = vec![0u8; 4 * 3 * 4];
        paint_province(&mut rgba, &m, 5, bbox, true);
        let px = |x: usize, y: usize| &rgba[(y * 4 + x) * 4..][..4];
        assert_eq!(px(1, 1), FILL); // середина
        assert_eq!(px(0, 0), EDGE); // край карты
        assert_eq!(px(2, 1), EDGE); // граница с морем
        assert_eq!(px(3, 1), [0; 4]); // море не трогаем
        paint_province(&mut rgba, &m, 5, bbox, false);
        assert!(rgba.iter().all(|&v| v == 0));
    }
}
