//! Декодер политической карты `Maps/Europe/politmap/realms.bmp`.
//!
//! Формат (разобран в Q0 по файлам демо):
//! * обычный Windows BMP 1400×1400, 8 бит на пиксель, без сжатия, строки сверху вниз
//!   (высота в заголовке отрицательная), палитра 173 записи по 4 байта `B, G, R, 0`;
//! * **значение пикселя — индекс палитры, а номер провинции — синий байт записи палитры.**
//!   Порядок индексов палитры с id провинций не совпадает (индекс 129 → Granada, id 1);
//!   индекс 0 — море (синий = 0); у Epirus (32) и Corsica (41) есть второй индекс палитры (63 и 65),
//!   которым нарисовано по одному «шальному» пикселю далеко от провинции — артефакт данных, не ошибка декодера;
//! * проверка: `castle_pt` всех 168 провинций из `realms.ini` (сетка 1792×1792, пиксель = ×1400/1792)
//!   попадает в свою провинцию; `wcenters.dat` (168 пар u32 в пикселях политкарты) — тоже, кроме Крыма,
//!   чей центр лежит в Азовском море.
//!
//! Модуль не зависит от Bevy: это чистые функции, тестируемые `cargo test` без окна и GPU.

use std::fmt;

/// Номер провинции, как в `realms.ini` (`[1]` Granada … `[168]` Hordaland). Море не провинция.
pub type ProvinceId = u8;

/// Ширина мира в пикселях (`Maps/Europe/map/map.ini`: `sizepels = 28672`).
pub const WORLD_SIZE_PELS: u32 = 28_672;
/// Сетка `realms.ini` (`bounds`, `castle_pt`): 1792×1792 клеток по 16 px мира.
pub const REALMS_GRID: u32 = 1_792;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PolitmapError {
    TooShort,
    NotBmp,
    Unsupported(&'static str),
    Truncated { needed: usize, got: usize },
}

impl fmt::Display for PolitmapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooShort => write!(f, "файл короче заголовка BMP"),
            Self::NotBmp => write!(f, "нет сигнатуры BM"),
            Self::Unsupported(what) => write!(f, "неподдерживаемый BMP: {what}"),
            Self::Truncated { needed, got } => {
                write!(f, "BMP обрезан: нужно {needed} байт, есть {got}")
            }
        }
    }
}

impl std::error::Error for PolitmapError {}

/// Раскодированная политкарта: id провинции для каждого пикселя (0 — море).
#[derive(Clone)]
pub struct PoliticalMap {
    width: u32,
    height: u32,
    /// `ids[y * width + x]`, строки сверху вниз.
    ids: Vec<ProvinceId>,
}

impl fmt::Debug for PoliticalMap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PoliticalMap")
            .field("width", &self.width)
            .field("height", &self.height)
            .finish_non_exhaustive()
    }
}

fn u16_at(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}
fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

impl PoliticalMap {
    /// Разбирает 8-битный BMP политкарты. Номер провинции берётся из синего канала палитры.
    pub fn from_bmp(bytes: &[u8]) -> Result<Self, PolitmapError> {
        if bytes.len() < 54 {
            return Err(PolitmapError::TooShort);
        }
        if &bytes[0..2] != b"BM" {
            return Err(PolitmapError::NotBmp);
        }
        let pixel_offset = u32_at(bytes, 10) as usize;
        let dib_size = u32_at(bytes, 14) as usize;
        if dib_size < 40 {
            return Err(PolitmapError::Unsupported(
                "заголовок DIB короче BITMAPINFOHEADER",
            ));
        }
        let width = u32_at(bytes, 18) as i32;
        let raw_height = u32_at(bytes, 22) as i32;
        let bpp = u16_at(bytes, 28);
        let compression = u32_at(bytes, 30);
        let colors_used = u32_at(bytes, 46) as usize;
        if bpp != 8 {
            return Err(PolitmapError::Unsupported("ожидается 8 бит на пиксель"));
        }
        if compression != 0 {
            return Err(PolitmapError::Unsupported("сжатие RLE не поддерживается"));
        }
        if width <= 0 || raw_height == 0 {
            return Err(PolitmapError::Unsupported("нулевой размер"));
        }
        let top_down = raw_height < 0;
        let width = width as u32;
        let height = raw_height.unsigned_abs();

        // Палитра: до 256 записей B,G,R,0 сразу после DIB-заголовка.
        let palette_offset = 14 + dib_size;
        let palette_len = if colors_used == 0 {
            256
        } else {
            colors_used.min(256)
        };
        let palette_end = palette_offset + palette_len * 4;
        if bytes.len() < palette_end {
            return Err(PolitmapError::Truncated {
                needed: palette_end,
                got: bytes.len(),
            });
        }
        // Индексы вне палитры — по стандарту BMP не определены; считаем их морем.
        let mut index_to_id = [0 as ProvinceId; 256];
        for (i, slot) in index_to_id.iter_mut().enumerate().take(palette_len) {
            *slot = bytes[palette_offset + i * 4]; // синий байт = номер провинции
        }

        let stride = (width as usize + 3) & !3; // строки выровнены на 4 байта
        let needed = pixel_offset + stride * height as usize;
        if bytes.len() < needed {
            return Err(PolitmapError::Truncated {
                needed,
                got: bytes.len(),
            });
        }
        let mut ids = Vec::with_capacity(width as usize * height as usize);
        for y in 0..height as usize {
            let src_row = if top_down { y } else { height as usize - 1 - y };
            let row = &bytes[pixel_offset + src_row * stride..][..width as usize];
            ids.extend(row.iter().map(|&idx| index_to_id[idx as usize]));
        }
        Ok(Self { width, height, ids })
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    /// Id провинции в пикселе `(x, y)` политкарты; `None` — море или вне карты.
    pub fn province_at(&self, x: i64, y: i64) -> Option<ProvinceId> {
        if x < 0 || y < 0 || x >= self.width as i64 || y >= self.height as i64 {
            return None;
        }
        match self.ids[y as usize * self.width as usize + x as usize] {
            0 => None,
            id => Some(id),
        }
    }

    /// То же для дробной точки (например, курсора, пересчитанного в пиксели карты).
    pub fn province_at_f32(&self, x: f32, y: f32) -> Option<ProvinceId> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        self.province_at(x.floor() as i64, y.floor() as i64)
    }

    /// Точка сетки `realms.ini` (1792×1792) → пиксель политкарты.
    pub fn grid_to_pixel(&self, gx: u32, gy: u32) -> (u32, u32) {
        (
            (gx as u64 * self.width as u64 / REALMS_GRID as u64) as u32,
            (gy as u64 * self.height as u64 / REALMS_GRID as u64) as u32,
        )
    }

    /// Сырые id по пикселям (строки сверху вниз).
    pub fn ids(&self) -> &[ProvinceId] {
        &self.ids
    }

    /// Ограничивающие прямоугольники провинций `[x0, y0, x1, y1]` (включительно), индекс = id.
    pub fn bounding_boxes(&self) -> Vec<Option<[u32; 4]>> {
        let mut boxes: Vec<Option<[u32; 4]>> = vec![None; 256];
        for (i, &id) in self.ids.iter().enumerate() {
            if id == 0 {
                continue;
            }
            let (x, y) = (
                (i % self.width as usize) as u32,
                (i / self.width as usize) as u32,
            );
            let b = boxes[id as usize].get_or_insert([x, y, x, y]);
            b[0] = b[0].min(x);
            b[1] = b[1].min(y);
            b[2] = b[2].max(x);
            b[3] = b[3].max(y);
        }
        boxes
    }

    /// Площадь провинций в пикселях, индекс = id (0 — море).
    pub fn pixel_counts(&self) -> Vec<u32> {
        let mut counts = vec![0u32; 256];
        for &id in &self.ids {
            counts[id as usize] += 1;
        }
        counts
    }

    /// Сухопутные соседи: пары провинций, у которых не меньше `min_edge` общих рёбер пикселей
    /// (по 4-соседству). Порог отсекает касание углом и «шальные» пиксели. Индекс = id,
    /// списки отсортированы. Нужно туману войны (видны свои земли и соседи) и позже — ИИ.
    pub fn adjacency(&self, min_edge: u32) -> Vec<Vec<ProvinceId>> {
        let mut edges: std::collections::HashMap<(ProvinceId, ProvinceId), u32> =
            std::collections::HashMap::new();
        let (w, h) = (self.width as usize, self.height as usize);
        let mut bump = |a: ProvinceId, b: ProvinceId| {
            if a != 0 && b != 0 && a != b {
                *edges.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        };
        for y in 0..h {
            for x in 0..w {
                let a = self.ids[y * w + x];
                if x + 1 < w {
                    bump(a, self.ids[y * w + x + 1]);
                }
                if y + 1 < h {
                    bump(a, self.ids[(y + 1) * w + x]);
                }
            }
        }
        let mut adj: Vec<Vec<ProvinceId>> = vec![Vec::new(); 256];
        for ((a, b), n) in edges {
            if n >= min_edge {
                adj[a as usize].push(b);
                adj[b as usize].push(a);
            }
        }
        for v in &mut adj {
            v.sort_unstable();
        }
        adj
    }

    /// Морские соседи: пары провинций, берега которых делят не шире `max_px` пикселей
    /// воды — проливы и короткие проходы; открытое море отсекается порогом. Обход в
    /// ширину по воде (`ids == 0`) от всего берега провинции; суша, до которой обход
    /// доходит через ≤ `max_px` пикселей воды, — морская соседка. Нужно дипломатии:
    /// без него островная держава (Англия) не имеет ни одной державы-соседки, ИИ её
    /// никогда не выбирает целью и не предлагает мир. «Шальные» пиксели Epirus (32)
    /// и Corsica (41) дают им по ложной морской связи — терпимо (две провинции из 168).
    pub fn sea_adjacency(&self, max_px: u32) -> Vec<Vec<ProvinceId>> {
        let (w, h) = (self.width as usize, self.height as usize);
        let mut adj: Vec<Vec<ProvinceId>> = vec![Vec::new(); 256];
        let mut dist: Vec<u32> = vec![u32::MAX; w * h];
        let mut queue: Vec<usize> = Vec::new();
        let mut visited: Vec<usize> = Vec::new();
        // берега: вода, 4-соседняя с сушей каждой провинции
        let mut coast: Vec<Vec<usize>> = vec![Vec::new(); 256];
        for (i, &id) in self.ids.iter().enumerate() {
            if id == 0 {
                continue;
            }
            let (x, y) = (i % w, i / w);
            for (dx, dy) in [(1i32, 0), (-1, 0), (0, 1), (0, -1)] {
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                if nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h {
                    let j = ny as usize * w + nx as usize;
                    if self.ids[j] == 0 {
                        coast[id as usize].push(j);
                    }
                }
            }
        }
        for s in 1..=255u8 {
            let sources = std::mem::take(&mut coast[s as usize]);
            if sources.is_empty() {
                continue;
            }
            queue.clear();
            visited.clear();
            for &p in &sources {
                if dist[p] == u32::MAX {
                    dist[p] = 1;
                    queue.push(p);
                    visited.push(p);
                }
            }
            let mut head = 0;
            while head < queue.len() {
                let p = queue[head];
                head += 1;
                let d = dist[p];
                let (x, y) = (p % w, p / w);
                for (dx, dy) in [(1i32, 0), (-1, 0), (0, 1), (0, -1)] {
                    let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                    if nx < 0 || ny < 0 || (nx as usize) >= w || (ny as usize) >= h {
                        continue;
                    }
                    let j = ny as usize * w + nx as usize;
                    let q = self.ids[j];
                    if q != 0 && q != s {
                        if d <= max_px {
                            adj[s as usize].push(q);
                        }
                    } else if q == 0 && d < max_px && dist[j] > d + 1 {
                        dist[j] = d + 1;
                        queue.push(j);
                        visited.push(j);
                    }
                }
            }
            for &p in &visited {
                dist[p] = u32::MAX;
            }
        }
        for v in &mut adj {
            v.sort_unstable();
            v.dedup();
        }
        adj
    }

    /// Смежность для ядра дипломатии: **«индекс = id − 1»** (так читают `neighbours`
    /// и `ai_eval`), сухопутная + морская. `Politmap::adjacency` индексирована id,
    /// поэтому сдвиг на один — без сдвига ядро читало соседей *предыдущей* провинции
    /// (off-by-one; прятался тем, что `ai_tests::real_map` сдвигает сам). Морская
    /// смежность (`sea_adjacency`) доливается поверх, тоже со сдвигом.
    pub fn diplomacy_adjacency(
        &self,
        land: &[Vec<ProvinceId>],
        sea_px: u32,
    ) -> Vec<Vec<ProvinceId>> {
        let mut adj: Vec<Vec<ProvinceId>> = (1..land.len())
            .map(|p| land.get(p).cloned().unwrap_or_default())
            .collect();
        for (a, list) in self.sea_adjacency(sea_px).iter().enumerate() {
            if a == 0 {
                continue;
            }
            let slot = a - 1;
            if slot >= adj.len() {
                continue;
            }
            for &b in list {
                if b != 0 && !adj[slot].contains(&b) {
                    adj[slot].push(b);
                }
            }
            adj[slot].sort_unstable();
        }
        adj
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Минимальный 8-битный BMP: `rows` сверху вниз, палитра `blue[i]` в синем канале.
    fn bmp(width: u32, rows: &[&[u8]], blue: &[u8], top_down: bool) -> Vec<u8> {
        let height = rows.len() as u32;
        let stride = (width as usize + 3) & !3;
        let pal_off = 54;
        let pix_off = pal_off + blue.len() * 4;
        let mut b = vec![0u8; pix_off + stride * height as usize];
        b[0..2].copy_from_slice(b"BM");
        let file_len = b.len() as u32;
        b[2..6].copy_from_slice(&file_len.to_le_bytes());
        b[10..14].copy_from_slice(&(pix_off as u32).to_le_bytes());
        b[14..18].copy_from_slice(&40u32.to_le_bytes());
        b[18..22].copy_from_slice(&width.to_le_bytes());
        let h: i32 = if top_down {
            -(height as i32)
        } else {
            height as i32
        };
        b[22..26].copy_from_slice(&h.to_le_bytes());
        b[26..28].copy_from_slice(&1u16.to_le_bytes());
        b[28..30].copy_from_slice(&8u16.to_le_bytes());
        b[46..50].copy_from_slice(&(blue.len() as u32).to_le_bytes());
        for (i, &v) in blue.iter().enumerate() {
            b[pal_off + i * 4] = v;
            b[pal_off + i * 4 + 1] = 0x55;
            b[pal_off + i * 4 + 2] = 0xAA;
        }
        for (y, row) in rows.iter().enumerate() {
            let file_row = if top_down { y } else { height as usize - 1 - y };
            b[pix_off + file_row * stride..][..row.len()].copy_from_slice(row);
        }
        b
    }

    #[test]
    fn palette_blue_is_province_id_top_down() {
        // индекс 2 → провинция 7, индекс 1 → провинция 3; ширина 5 даёт выравнивание строки до 8
        let data = bmp(5, &[&[0, 1, 1, 2, 2], &[2, 2, 0, 0, 1]], &[0, 3, 7], true);
        let m = PoliticalMap::from_bmp(&data).unwrap();
        assert_eq!((m.width(), m.height()), (5, 2));
        assert_eq!(m.province_at(0, 0), None);
        assert_eq!(m.province_at(1, 0), Some(3));
        assert_eq!(m.province_at(4, 0), Some(7));
        assert_eq!(m.province_at(0, 1), Some(7));
        assert_eq!(m.province_at(4, 1), Some(3));
        assert_eq!(m.province_at(5, 0), None);
        assert_eq!(m.province_at(-1, 0), None);
        assert_eq!(m.province_at_f32(1.9, 0.2), Some(3));
        assert_eq!(m.province_at_f32(f32::NAN, 0.0), None);
    }

    #[test]
    fn bottom_up_rows_are_flipped() {
        let data = bmp(3, &[&[1, 1, 1], &[2, 2, 2]], &[0, 10, 20], false);
        let m = PoliticalMap::from_bmp(&data).unwrap();
        assert_eq!(m.province_at(0, 0), Some(10));
        assert_eq!(m.province_at(0, 1), Some(20));
    }

    #[test]
    fn boxes_and_counts() {
        let data = bmp(
            4,
            &[&[0, 1, 0, 0], &[0, 1, 1, 0], &[2, 0, 0, 0]],
            &[0, 5, 9],
            true,
        );
        let m = PoliticalMap::from_bmp(&data).unwrap();
        let b = m.bounding_boxes();
        assert_eq!(b[5], Some([1, 0, 2, 1]));
        assert_eq!(b[9], Some([0, 2, 0, 2]));
        assert_eq!(b[1], None);
        let c = m.pixel_counts();
        assert_eq!((c[0], c[5], c[9]), (8, 3, 1));
    }

    #[test]
    fn adjacency_counts_shared_edges() {
        // 5 и 9 делят два ребра, 9 и 4 — одно, 5 и 4 касаются только углом
        let data = bmp(
            3,
            &[&[1, 1, 2], &[1, 1, 2], &[0, 0, 3]],
            &[0, 5, 9, 4],
            true,
        );
        let m = PoliticalMap::from_bmp(&data).unwrap();
        let a = m.adjacency(1);
        assert_eq!(a[5], vec![9]);
        assert_eq!(a[9], vec![4, 5]);
        assert_eq!(a[4], vec![9]);
        let strict = m.adjacency(2);
        assert_eq!(strict[9], vec![5]);
        assert!(strict[4].is_empty());
    }

    #[test]
    fn sea_adjacency_crosses_straits() {
        // 5 |~~3 px~~| 9 |~~~~5 px~~~~| 4 — три суши через проливы разной ширины
        let data = bmp(
            13,
            &[
                &[1, 1, 0, 0, 0, 2, 2, 0, 0, 0, 0, 0, 3],
                &[1, 1, 0, 0, 0, 2, 2, 0, 0, 0, 0, 0, 3],
            ],
            &[0, 5, 9, 4],
            true,
        );
        let m = PoliticalMap::from_bmp(&data).unwrap();
        let tight = m.sea_adjacency(2);
        assert!(tight[5].is_empty() && tight[9].is_empty() && tight[4].is_empty());
        let three = m.sea_adjacency(3);
        assert_eq!(three[5], vec![9]);
        assert_eq!(three[9], vec![5]);
        assert!(three[4].is_empty());
        let five = m.sea_adjacency(5);
        assert_eq!(five[5], vec![9]);
        assert_eq!(five[9], vec![4, 5]);
        assert_eq!(five[4], vec![9]);
    }

    #[test]
    fn diplomacy_adjacency_shifts_and_merges_sea() {
        // 5 |—суша—| 9 |~~2 px воды~~| 4: сухопутная пара 5↔9 и морская 9↔4
        let data = bmp(
            7,
            &[&[1, 1, 2, 2, 0, 0, 3], &[1, 1, 2, 2, 0, 0, 3]],
            &[0, 5, 9, 4],
            true,
        );
        let m = PoliticalMap::from_bmp(&data).unwrap();
        let land = m.adjacency(1);
        // ядро читает «индекс = id − 1»: сосед провинции 5 лежит в слоте 4
        let two = m.diplomacy_adjacency(&land, 2);
        assert_eq!(two[4], vec![9]); // провинция 5 → её сухопутный сосед 9
        assert_eq!(two[8], vec![4, 5]); // провинция 9 → сухопутный 5 + морской 4
        assert_eq!(two[3], vec![9]); // провинция 4 → морская 9
        let one = m.diplomacy_adjacency(&land, 1);
        assert_eq!(one[4], vec![9]);
        assert_eq!(one[8], vec![5]); // пролив 2 px при пороге 1 не смыкается
        assert!(one[3].is_empty());
    }

    #[test]
    fn rejects_garbage() {
        assert_eq!(
            PoliticalMap::from_bmp(b"BM").unwrap_err(),
            PolitmapError::TooShort
        );
        assert_eq!(
            PoliticalMap::from_bmp(&[0u8; 64]).unwrap_err(),
            PolitmapError::NotBmp
        );
        let mut data = bmp(4, &[&[0, 1, 0, 0]], &[0, 5], true);
        data[28] = 24;
        assert!(matches!(
            PoliticalMap::from_bmp(&data),
            Err(PolitmapError::Unsupported(_))
        ));
        let data = bmp(4, &[&[0, 1, 0, 0]], &[0, 5], true);
        assert!(matches!(
            PoliticalMap::from_bmp(&data[..data.len() - 1]),
            Err(PolitmapError::Truncated { .. })
        ));
    }
}
