//! Сетки стратегической карты мира 28 672 × 28 672 px (`Maps/Europe/map/*.dt`, лежат в
//! `web/assets/maps/world/` байт в байт).
//!
//! Мир разбит на 56 × 56 блоков по 32 × 32 клетки, клетка — 16 × 16 мировых px (1792 клетки на сторону).
//! Форматы (разобраны в Q3b, подробности — `docs/ENGINE.md`, «Стратегическая карта»):
//!
//! * **вершинные** (`textures.dt`, `light.dt`): 56 × 56 блоков (строка блоков, затем столбец),
//!   в каждом 33 × 33 вершины по байту; соседние блоки делят край, общая сетка — 1793 × 1793;
//! * **разреженные** (`wtrees.dt`, `wroads.dt` — 32 × 32 на блок; `wshores.dt`, `wrivers.dt` — 8 × 8,
//!   клетка 64 px): на каждый блок байт-флаг, при ненулевом — n × n байт;
//! * **`realms.dt`** — id провинции по клеткам: заголовок `u32 1793, u32 1, u32 1793`, затем строки
//!   `u32 a, u32 b` и (a − 1) отрезков `u16 id, u16 длина, u16 суша`; море — `0xF000 + k`;
//!   последняя строка (1791) пустая (`a = 1`) — повторяем предыдущую.

use super::politmap::ProvinceId;

/// Блоков на сторону мира.
pub const BLOCKS: usize = 56;
/// Клеток на сторону блока.
pub const BLOCK_CELLS: usize = 32;
/// Клеток на сторону мира.
pub const CELLS: usize = BLOCKS * BLOCK_CELLS;
/// Вершин на сторону мира (клетки + 1).
pub const VERTS: usize = CELLS + 1;
/// Мировых px на клетку.
pub const CELL_PX: u32 = 16;
/// Код «моря» в [`RealmGrid`]: `SEA_BASE + k` для моря `k` (0…47); суша — id провинции (0 — ничья).
pub const SEA_BASE: u8 = 200;

/// Вершинная сетка 1793 × 1793 (строка за строкой).
#[derive(Debug, Clone)]
pub struct VertexGrid {
    pub data: Vec<u8>,
}

impl VertexGrid {
    /// Разбирает блочный файл (56 × 56 × 33 × 33 байт).
    pub fn from_blocks(bytes: &[u8]) -> Result<Self, String> {
        let bn = BLOCK_CELLS + 1;
        let need = BLOCKS * BLOCKS * bn * bn;
        if bytes.len() != need {
            return Err(format!(
                "вершинная сетка: {} байт, ждали {need}",
                bytes.len()
            ));
        }
        let mut data = vec![0u8; VERTS * VERTS];
        for by in 0..BLOCKS {
            for bx in 0..BLOCKS {
                let block = &bytes[(by * BLOCKS + bx) * bn * bn..][..bn * bn];
                for j in 0..bn {
                    let row = (by * BLOCK_CELLS + j) * VERTS + bx * BLOCK_CELLS;
                    data[row..row + bn].copy_from_slice(&block[j * bn..(j + 1) * bn]);
                }
            }
        }
        Ok(Self { data })
    }

    pub fn get(&self, vx: usize, vy: usize) -> u8 {
        self.data[vy.min(VERTS - 1) * VERTS + vx.min(VERTS - 1)]
    }
}

/// Разреженная сетка: `n` клеток на сторону блока, `side = 56 n` на сторону мира.
#[derive(Debug, Clone)]
pub struct SparseGrid {
    pub n: usize,
    pub side: usize,
    pub data: Vec<u8>,
    /// Блоков с данными.
    pub filled_blocks: usize,
}

impl SparseGrid {
    pub fn from_bytes(bytes: &[u8], n: usize) -> Result<Self, String> {
        let side = BLOCKS * n;
        let mut data = vec![0u8; side * side];
        let mut off = 0;
        let mut filled = 0;
        for by in 0..BLOCKS {
            for bx in 0..BLOCKS {
                let flag = *bytes
                    .get(off)
                    .ok_or_else(|| format!("разреженная сетка: обрыв на блоке {bx},{by}"))?;
                off += 1;
                if flag == 0 {
                    continue;
                }
                let block = bytes
                    .get(off..off + n * n)
                    .ok_or_else(|| format!("разреженная сетка: обрыв данных блока {bx},{by}"))?;
                off += n * n;
                filled += 1;
                for j in 0..n {
                    let row = (by * n + j) * side + bx * n;
                    data[row..row + n].copy_from_slice(&block[j * n..(j + 1) * n]);
                }
            }
        }
        if off != bytes.len() {
            return Err(format!(
                "разреженная сетка: лишние {} байт в конце",
                bytes.len() - off
            ));
        }
        Ok(Self {
            n,
            side,
            data,
            filled_blocks: filled,
        })
    }

    pub fn get(&self, x: usize, y: usize) -> u8 {
        if x >= self.side || y >= self.side {
            return 0;
        }
        self.data[y * self.side + x]
    }

    /// Непустых клеток.
    pub fn count_nonzero(&self) -> usize {
        self.data.iter().filter(|&&v| v != 0).count()
    }
}

/// Провинции по клеткам 1792 × 1792: [`RealmGrid::code`] — id провинции (суша) или `SEA_BASE + k`.
#[derive(Debug, Clone)]
pub struct RealmGrid {
    pub data: Vec<u8>,
    /// Строк с данными в файле (1791: последняя строка — копия предыдущей).
    pub file_rows: usize,
}

fn rd_u32(b: &[u8], off: &mut usize) -> Result<u32, String> {
    let v = b
        .get(*off..*off + 4)
        .ok_or("realms.dt: неожиданный конец файла")?;
    *off += 4;
    Ok(u32::from_le_bytes([v[0], v[1], v[2], v[3]]))
}

fn rd_u16(b: &[u8], off: &mut usize) -> Result<u16, String> {
    let v = b
        .get(*off..*off + 2)
        .ok_or("realms.dt: неожиданный конец файла")?;
    *off += 2;
    Ok(u16::from_le_bytes([v[0], v[1]]))
}

impl RealmGrid {
    pub fn from_bytes(b: &[u8]) -> Result<Self, String> {
        let mut off = 0;
        let (w, one, h) = (
            rd_u32(b, &mut off)?,
            rd_u32(b, &mut off)?,
            rd_u32(b, &mut off)?,
        );
        if (w, one, h) != (VERTS as u32, 1, VERTS as u32) {
            return Err(format!("realms.dt: заголовок {w},{one},{h}"));
        }
        let mut data = vec![0u8; CELLS * CELLS];
        let mut file_rows = CELLS;
        for y in 0..CELLS {
            if off >= b.len() {
                return Err(format!("realms.dt: нет строки {y}"));
            }
            let a = rd_u32(b, &mut off)?;
            let _b = rd_u32(b, &mut off)?;
            let row = y * CELLS;
            if a <= 1 {
                // пустая строка (последняя в файле) — как предыдущая
                if y == 0 {
                    return Err("realms.dt: пустая первая строка".into());
                }
                data.copy_within(row - CELLS..row, row);
                file_rows = file_rows.min(y);
                continue;
            }
            let mut x = 0usize;
            for _ in 0..a - 1 {
                let id = rd_u16(b, &mut off)?;
                let len = rd_u16(b, &mut off)? as usize;
                let _land = rd_u16(b, &mut off)?;
                if x + len > CELLS {
                    return Err(format!("realms.dt: строка {y} длиннее {CELLS}"));
                }
                let code = if id >= 0xF000 {
                    SEA_BASE.saturating_add((id - 0xF000).min(55) as u8)
                } else if id < SEA_BASE as u16 {
                    id as u8
                } else {
                    return Err(format!("realms.dt: id {id} вне диапазона"));
                };
                data[row + x..row + x + len].fill(code);
                x += len;
            }
            if x != CELLS {
                return Err(format!("realms.dt: строка {y}: {x} клеток"));
            }
        }
        Ok(Self { data, file_rows })
    }

    /// Код клетки (за краем мира — море 0).
    pub fn code(&self, cx: i64, cy: i64) -> u8 {
        if cx < 0 || cy < 0 || cx >= CELLS as i64 || cy >= CELLS as i64 {
            return SEA_BASE;
        }
        self.data[cy as usize * CELLS + cx as usize]
    }

    /// Провинция в клетке (море и ничья суша — нет).
    pub fn province(&self, cx: i64, cy: i64) -> Option<ProvinceId> {
        match self.code(cx, cy) {
            0 => None,
            c if c >= SEA_BASE => None,
            c => Some(c),
        }
    }

    /// Провинция в точке мира (мировые px).
    pub fn province_at_world(&self, x: f32, y: f32) -> Option<ProvinceId> {
        if x < 0.0 || y < 0.0 {
            return None;
        }
        self.province((x / CELL_PX as f32) as i64, (y / CELL_PX as f32) as i64)
    }

    pub fn is_sea(&self, cx: i64, cy: i64) -> bool {
        self.code(cx, cy) >= SEA_BASE
    }

    /// Клеток у каждого кода (индекс — код) по строкам из файла — так считает `surface` в `realms.ini`.
    pub fn histogram(&self) -> [u32; 256] {
        let mut h = [0u32; 256];
        for &c in &self.data[..self.file_rows * CELLS] {
            h[c as usize] += 1;
        }
        h
    }
}

/// Все сетки мира, нужные стратегическому виду.
#[derive(Debug, Clone)]
pub struct WorldGrids {
    /// Номер текстуры земли в вершине (`Defs/Terrain/World/*.in2`, ключ `idx`).
    pub textures: VertexGrid,
    /// Освещённость вершины, 240 — ровная земля (выведено из `terrain.dt`, см. prepare_assets.py).
    pub light: VertexGrid,
    pub realms: RealmGrid,
    /// Деревья (клетка 16 px): младшие 3 бита — набор, биты 5–7 — размер.
    pub trees: SparseGrid,
    /// Дороги (клетка 16 px): 1…33 — тайл `roads/NN`.
    pub roads: SparseGrid,
    /// Берега (клетка 64 px): 1…24 — тайл `shores/shoreNN`.
    pub shores: SparseGrid,
    /// Реки (клетка 64 px): 1…52 — тайлы thin/medium/forks/forks2.
    pub rivers: SparseGrid,
}

/// Файлы `web/assets/maps/world/` по порядку полей [`WorldGrids::from_files`].
pub const WORLD_FILES: [&str; 7] = [
    "textures", "light", "realms", "wtrees", "wroads", "wshores", "wrivers",
];

impl WorldGrids {
    /// Байты файлов в порядке [`WORLD_FILES`].
    pub fn from_files(f: [&[u8]; 7]) -> Result<Self, String> {
        fn ctx(name: &'static str) -> impl Fn(String) -> String {
            move |e| format!("{name}.dt: {e}")
        }
        Ok(Self {
            textures: VertexGrid::from_blocks(f[0]).map_err(ctx("textures"))?,
            light: VertexGrid::from_blocks(f[1]).map_err(ctx("light"))?,
            realms: RealmGrid::from_bytes(f[2]).map_err(ctx("realms"))?,
            trees: SparseGrid::from_bytes(f[3], 32).map_err(ctx("wtrees"))?,
            roads: SparseGrid::from_bytes(f[4], 32).map_err(ctx("wroads"))?,
            shores: SparseGrid::from_bytes(f[5], 8).map_err(ctx("wshores"))?,
            rivers: SparseGrid::from_bytes(f[6], 8).map_err(ctx("wrivers"))?,
        })
    }
}

/// Дерево в клетке (как его ставит компоновщик: тот же расчёт в `shaders/strat_trees.wgsl`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TreePlacement {
    /// Набор 1…5 (`decid`, `pine`, `decidpine`, `snowpine`, `palms`).
    pub kind: u8,
    /// Вариант картинки 0…4 (`decid`, `decid1` … `decid4`).
    pub variant: u8,
    /// Кадр в листе 5 × 3: столбец (случайный) и строка (размер).
    pub col: u8,
    pub row: u8,
    /// Точка привязки на экране стратегической карты (px; y уже сжат 9/16).
    pub x: i32,
    pub y: i32,
}

/// Псевдослучайное число клетки (16 бит): разброс деревьев без хранения состояния.
pub fn cell_hash(cx: u32, cy: u32) -> u32 {
    (cx.wrapping_mul(73_856_093) ^ cy.wrapping_mul(19_349_663)) & 0xffff
}

/// Дерево клетки `(cx, cy)` со значением `v` из `wtrees.dt` (None — пусто или неизвестный набор).
pub fn tree_at(cx: u32, cy: u32, v: u8) -> Option<TreePlacement> {
    let kind = v & 7;
    if !(1..=5).contains(&kind) {
        return None;
    }
    let h = cell_hash(cx, cy);
    let size = v >> 5;
    let row = match size {
        0..=3 => 0,
        4..=5 => 1,
        _ => 2,
    };
    Some(TreePlacement {
        kind,
        variant: (h % 5) as u8,
        col: ((h >> 3) % 5) as u8,
        row,
        x: (cx * 16 + 8) as i32 + ((h >> 8) % 7) as i32 - 3,
        y: (cy * 9 + 4) as i32 + ((h >> 11) % 5) as i32 - 2,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertex_blocks_share_edges() {
        let bn = BLOCK_CELLS + 1;
        let mut bytes = vec![0u8; BLOCKS * BLOCKS * bn * bn];
        // блок (bx, by) заполнен числом (bx + by) % 256, угол (32, 32) блока (0,0) = 7
        for by in 0..BLOCKS {
            for bx in 0..BLOCKS {
                let base = (by * BLOCKS + bx) * bn * bn;
                bytes[base..base + bn * bn].fill(((bx + by) % 256) as u8);
            }
        }
        let g = VertexGrid::from_blocks(&bytes).unwrap();
        assert_eq!(g.get(0, 0), 0);
        assert_eq!(g.get(33, 0), 1); // блок (1, 0)
        assert_eq!(g.get(0, 33), 1); // блок (0, 1)
        assert_eq!(g.get(VERTS - 1, VERTS - 1), 110);
        assert!(VertexGrid::from_blocks(&bytes[1..]).is_err());
    }

    #[test]
    fn sparse_blocks() {
        let n = 2;
        let mut bytes = Vec::new();
        for b in 0..BLOCKS * BLOCKS {
            if b == 57 {
                // блок (1, 1)
                bytes.extend([1, 1, 2, 3, 4]);
            } else {
                bytes.push(0);
            }
        }
        let g = SparseGrid::from_bytes(&bytes, n).unwrap();
        assert_eq!(g.side, 112);
        assert_eq!(g.filled_blocks, 1);
        assert_eq!(
            (g.get(2, 2), g.get(3, 2), g.get(2, 3), g.get(3, 3)),
            (1, 2, 3, 4)
        );
        assert_eq!(g.count_nonzero(), 4);
        bytes.push(9);
        assert!(SparseGrid::from_bytes(&bytes, n).is_err());
    }

    fn realms_bytes(rows: &[Vec<(u16, u16)>]) -> Vec<u8> {
        let mut b = Vec::new();
        for v in [VERTS as u32, 1, VERTS as u32] {
            b.extend(v.to_le_bytes());
        }
        for r in rows {
            if r.is_empty() {
                b.extend(1u32.to_le_bytes());
                b.extend((VERTS as u32).to_le_bytes());
                continue;
            }
            b.extend((r.len() as u32 + 1).to_le_bytes());
            b.extend(1u32.to_le_bytes());
            for &(id, len) in r {
                b.extend(id.to_le_bytes());
                b.extend(len.to_le_bytes());
                b.extend(u16::from(id < 0xF000).to_le_bytes());
            }
        }
        b
    }

    #[test]
    fn realms_runs_and_last_row() {
        let mut rows = vec![vec![(0xF003u16, 100u16), (34, 1692)]; CELLS - 1];
        rows.push(Vec::new());
        let g = RealmGrid::from_bytes(&realms_bytes(&rows)).unwrap();
        assert!(g.is_sea(0, 0));
        assert_eq!(g.code(99, 5), SEA_BASE + 3);
        assert_eq!(g.province(100, 5), Some(34));
        assert_eq!(g.province(100, CELLS as i64 - 1), Some(34));
        assert_eq!(g.province_at_world(100.0 * 16.0 + 3.0, 8.0), Some(34));
        assert_eq!(g.province(-1, 0), None);
        assert_eq!(g.file_rows, CELLS - 1);
        assert_eq!(g.histogram()[34], 1692 * (CELLS as u32 - 1));
        // строка короче мира — ошибка
        rows[3] = vec![(5, 10)];
        assert!(RealmGrid::from_bytes(&realms_bytes(&rows)).is_err());
    }

    #[test]
    fn tree_placement_matches_prototype() {
        // значения из прототипа на numpy (scratchpad Q3b, сверка со скриншотом 22)
        let h = cell_hash(410, 1061);
        assert_eq!(
            h,
            ((410u64 * 73_856_093) ^ (1061u64 * 19_349_663)) as u32 & 0xffff
        );
        assert_eq!(tree_at(1, 1, 0), None);
        assert_eq!(tree_at(1, 1, 6), None);
        let t = tree_at(410, 1061, 0b1010_0001).unwrap();
        assert_eq!((t.kind, t.row), (1, 1));
        assert!((410 * 16 + 5..=410 * 16 + 11).contains(&t.x));
        assert!((1061 * 9 + 2..=1061 * 9 + 6).contains(&t.y));
        assert_eq!(tree_at(0, 0, 0b1110_0010).unwrap().row, 2);
    }
}
