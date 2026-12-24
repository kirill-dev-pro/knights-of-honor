//! Сетка путей армий: клетка [`NAV_PX`] мировых px, суша/вода/скалы и провинция клетки. Армия идёт к
//! любой точке карты, как в оригинале (ПКМ по полю): A* по 8 соседям, затем путь спрямляется и режется
//! на отрезки по границам провинций и берегам больших рек.
//!
//! Сетку строит Bevy-слой (`game::army_map`) из тех же `.dt`, что и граф; без неё (маленькие тесты)
//! армии ходят по графу «замок → замок».
//!
//! Такая же сетка есть у моря (`ArmyMap::water`, Q32): вода — [`NO_PROVINCE`], суша — [`BLOCKED`], клетка
//! с берегом помечена как река, поэтому корабли держатся открытой воды и заходят в неё только в проливах.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::army::{Hop, MPX};
use super::army_map::{LinkKind, dist_mpx};
use crate::data::politmap::ProvinceId;

/// Сторона клетки, мировые px.
pub const NAV_PX: i64 = 64;
/// Клетка непроходима: море, скалы, край мира.
pub const BLOCKED: u8 = 0;
/// Суша без провинции.
pub const NO_PROVINCE: u8 = 255;
/// Во сколько раз дороже идти через большую реку: брод ищем там, где она у́же.
const RIVER_COST: u32 = 4;
/// Как далеко (в клетках) искать проходимую клетку, если точка стоит на скале или у воды.
const SNAP_CELLS: i64 = 12;

/// Сколько ближайших к рейду клеток земли проверить, ища причал: дальше — островки и скалы у берега.
const SHORE_TRIES: usize = 40;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NavGrid {
    pub side: usize,
    /// Провинция клетки, [`NO_PROVINCE`] или [`BLOCKED`].
    pub prov: Vec<u8>,
    /// Клетка большой реки (переправа).
    pub river: Vec<bool>,
}

type Cell = (i64, i64);

/// Крупная клетка дальних путей (`x:6445e0`), в клетках сетки: 256 px.
const BLOCK_CELLS: i64 = 4;

/// Вода крупными клетками: связный кусок воды в клетке [`BLOCK_CELLS`] — вершина, соседние куски — рёбра.
/// Так exe меряет морской путь (`x:644d10`): не длиной, а числом клеток по 256 px, наискось — тоже одна.
pub struct SeaBlocks<'a> {
    grid: &'a NavGrid,
    /// Вершина клетки сетки; `u32::MAX` — суша.
    node: Vec<u32>,
    /// Крупная клетка вершины.
    at: Vec<Cell>,
    ties: Vec<Vec<u32>>,
    /// Море вершины: у вершин одного моря номер один.
    basin: Vec<u32>,
}

impl<'a> SeaBlocks<'a> {
    pub fn new(grid: &'a NavGrid) -> Self {
        let n = grid.side as i64;
        let cell = |i: usize| (i as i64 % n, i as i64 / n);
        let block = |c: Cell| (c.0 / BLOCK_CELLS, c.1 / BLOCK_CELLS);
        let open = |c: Cell| grid.idx(c).filter(|&i| grid.prov[i] != BLOCKED);
        let mut node = vec![u32::MAX; grid.prov.len()];
        let mut at = Vec::new();
        for i in 0..node.len() {
            if grid.prov[i] == BLOCKED || node[i] != u32::MAX {
                continue;
            }
            let (id, home) = (at.len() as u32, block(cell(i)));
            at.push(home);
            node[i] = id;
            let mut todo = vec![cell(i)];
            while let Some(c) = todo.pop() {
                for (dx, dy) in AROUND {
                    let q = (c.0 + dx, c.1 + dy);
                    if let Some(j) = open(q).filter(|&j| node[j] == u32::MAX && block(q) == home) {
                        node[j] = id;
                        todo.push(q);
                    }
                }
            }
        }
        let mut ties = vec![Vec::new(); at.len()];
        for i in (0..node.len()).filter(|&i| node[i] != u32::MAX) {
            let c = cell(i);
            for (dx, dy) in AROUND {
                if let Some(j) = open((c.0 + dx, c.1 + dy)).filter(|&j| node[j] != node[i]) {
                    ties[node[i] as usize].push(node[j]);
                }
            }
        }
        for t in &mut ties {
            t.sort_unstable();
            t.dedup();
        }
        let mut basin = vec![u32::MAX; at.len()];
        for i in 0..at.len() {
            let mut todo = vec![i];
            while let Some(j) = todo.pop() {
                if basin[j] == u32::MAX {
                    basin[j] = i as u32;
                    todo.extend(ties[j].iter().map(|&x| x as usize));
                }
            }
        }
        Self {
            grid,
            node,
            at,
            ties,
            basin,
        }
    }

    fn find(&self, p: [i64; 2]) -> Option<usize> {
        let c = (self.grid).snap(NavGrid::cell_of(p), &|c| self.grid.code(c) != BLOCKED)?;
        Some(self.node[self.grid.idx(c)?] as usize)
    }

    /// Номер моря, в котором лежит точка.
    pub fn basin(&self, p: [i64; 2]) -> Option<u32> {
        self.find(p).map(|i| self.basin[i])
    }

    /// Длина пути по воде, мировые px: число крупных клеток на кратчайшем пути × 256.
    pub fn sail_px(&self, from: [i64; 2], to: [i64; 2]) -> Option<i64> {
        let (s, g) = (self.find(from)?, self.find(to)?);
        // (цена, клеток, вершина)
        let mut best = vec![u32::MAX; self.at.len()];
        let mut heap = BinaryHeap::from([Reverse((0u32, 1i64, s))]);
        best[s] = 0;
        while let Some(Reverse((d, steps, i))) = heap.pop() {
            if i == g {
                return Some(steps * BLOCK_CELLS * NAV_PX);
            }
            if d > best[i] {
                continue;
            }
            for &j in &self.ties[i] {
                let j = j as usize;
                let (a, b) = (self.at[i], self.at[j]);
                let diag = a.0 != b.0 && a.1 != b.1;
                let next = d + if diag { 14 } else { 10 };
                if next < best[j] {
                    best[j] = next;
                    heap.push(Reverse((next, steps + 1, j)));
                }
            }
        }
        None
    }
}

/// Восемь соседей клетки: сперва прямые.
const AROUND: [Cell; 8] = [
    (1, 0),
    (-1, 0),
    (0, 1),
    (0, -1),
    (1, 1),
    (1, -1),
    (-1, 1),
    (-1, -1),
];

impl NavGrid {
    fn idx(&self, (x, y): Cell) -> Option<usize> {
        let n = self.side as i64;
        (x >= 0 && y >= 0 && x < n && y < n).then(|| (y * n + x) as usize)
    }

    fn cell_of(p: [i64; 2]) -> Cell {
        let c = NAV_PX * MPX;
        (p[0].div_euclid(c), p[1].div_euclid(c))
    }

    fn center((x, y): Cell) -> [i64; 2] {
        let c = NAV_PX * MPX;
        [x * c + c / 2, y * c + c / 2]
    }

    fn code(&self, c: Cell) -> u8 {
        self.idx(c).map_or(BLOCKED, |i| self.prov[i])
    }

    /// Провинция в точке (мировые px × [`MPX`]).
    pub fn province_at(&self, p: [i64; 2]) -> Option<ProvinceId> {
        match self.code(Self::cell_of(p)) {
            BLOCKED | NO_PROVINCE => None,
            c => Some(ProvinceId::from(c)),
        }
    }

    fn is_river(&self, c: Cell) -> bool {
        self.idx(c).is_some_and(|i| self.river[i])
    }

    /// Ближайшая проходимая клетка (по кольцам вокруг `c`).
    fn snap(&self, c: Cell, open: &dyn Fn(Cell) -> bool) -> Option<Cell> {
        if open(c) {
            return Some(c);
        }
        (1..=SNAP_CELLS).find_map(|r| {
            (-r..=r)
                .flat_map(|dy| (-r..=r).map(move |dx| (dx, dy)))
                .filter(|(dx, dy)| dx.abs().max(dy.abs()) == r)
                .map(|(dx, dy)| (dx * dx + dy * dy, (c.0 + dx, c.1 + dy)))
                .filter(|&(_, q)| open(q))
                .min()
                .map(|(_, q)| q)
        })
    }

    /// Ближайшая к точке проходимая земля: сама точка или центр клетки рядом, и чья она провинция.
    pub fn nearest_land(&self, p: [i64; 2]) -> Option<(Option<ProvinceId>, [i64; 2])> {
        let at = Self::cell_of(p);
        let c = self.snap(at, &|c| self.code(c) != BLOCKED)?;
        let p = if c == at { p } else { Self::center(c) };
        Some((self.province_at(p), p))
    }

    /// Центр ближайшей проходимой клетки, до края которой от точки не больше `within`.
    pub fn nearest_open(&self, p: [i64; 2], within: i64) -> Option<[i64; 2]> {
        let c = NAV_PX * MPX;
        let (x, y) = Self::cell_of(p);
        let r = within / c + 1;
        let edge = |v: i64, i: i64| (i * c - v).max(v - (i + 1) * c).max(0);
        (-r..=r)
            .flat_map(|dy| (-r..=r).map(move |dx| (x + dx, y + dy)))
            .filter(|&q| self.code(q) != BLOCKED)
            .map(|q| (dist_mpx([edge(p[0], q.0), edge(p[1], q.1)], [0, 0]), q))
            .filter(|&(d, _)| d <= within)
            .min()
            .map(|(_, q)| Self::center(q))
    }

    /// Путь по суше из `from` (провинция `start`) в `to`. `allowed(p)` — можно ли идти по провинции;
    /// начальная и ничья земля проходимы всегда. Последний отрезок кончается точно в `to`, если точка
    /// на проходимой клетке или это `exact` (стоянка у замка), иначе — на ближайшей проходимой.
    pub fn path(
        &self,
        from: [i64; 2],
        start: ProvinceId,
        to: [i64; 2],
        dest: ProvinceId,
        exact: bool,
        allowed: &dyn Fn(ProvinceId) -> bool,
    ) -> Option<Vec<Hop>> {
        let mut ok = [false; 256];
        ok[NO_PROVINCE as usize] = true;
        for p in 1..NO_PROVINCE {
            let id = ProvinceId::from(p);
            ok[p as usize] = id == start || allowed(id);
        }
        let open = |c: Cell| ok[self.code(c) as usize];
        let (a, goal_cell) = (Self::cell_of(from), Self::cell_of(to));
        let s = self.snap(a, &open)?;
        // цель в запретной провинции — пути нет, а не «встать на границе»
        if !matches!(self.code(goal_cell), BLOCKED) && !open(goal_cell) {
            return None;
        }
        let g = self.snap(goal_cell, &open)?;
        let cells = self.astar(s, g, &open)?;
        let end = if exact || g == goal_cell {
            to
        } else {
            Self::center(g)
        };
        // ломаная: начало, центры клеток, конец
        let mut pts: Vec<[i64; 2]> = cells.iter().map(|&c| Self::center(c)).collect();
        if s == a && !pts.is_empty() {
            pts.remove(0);
        }
        pts.insert(0, from);
        if g == goal_cell && pts.len() > 1 {
            pts.pop();
        }
        pts.push(end);
        Some(self.hops(&self.straighten(&pts, &open), start, dest))
    }

    /// Земля провинции `p` ближе всего к точке моря `at`, до которой можно дойти от `from` (Q32).
    pub fn shore(&self, p: ProvinceId, at: [i64; 2], from: [i64; 2]) -> Option<[i64; 2]> {
        let n = self.side as i64;
        let mut cells: Vec<(i64, [i64; 2])> = (self.prov.iter().enumerate())
            .filter(|x| ProvinceId::from(*x.1) == p)
            .map(|(i, _)| Self::center((i as i64 % n, i as i64 / n)))
            .map(|c| (dist_mpx(c, at), c))
            .collect();
        cells.sort_unstable();
        (cells.into_iter().take(SHORE_TRIES))
            .map(|x| x.1)
            .find(|&c| self.path(from, p, c, p, false, &|_| true).is_some())
    }

    /// Путь корабля (Q32): точки поворота от `from` до `to` по воде, без начальной. `None` — воды рядом нет
    /// или моря не соединяются.
    pub fn sail(&self, from: [i64; 2], to: [i64; 2]) -> Option<Vec<[i64; 2]>> {
        let open = |c: Cell| self.code(c) != BLOCKED;
        let s = self.snap(Self::cell_of(from), &open)?;
        let g = self.snap(Self::cell_of(to), &open)?;
        let mut pts: Vec<[i64; 2]> = (self.astar(s, g, &open)?.iter())
            .map(|&c| Self::center(c))
            .collect();
        pts[0] = from;
        if pts.len() > 1 {
            pts.pop();
        }
        pts.push(to);
        let mut out = self.straighten(&pts, &open);
        out.remove(0);
        Some(out)
    }

    fn astar(&self, s: Cell, g: Cell, open: &dyn Fn(Cell) -> bool) -> Option<Vec<Cell>> {
        let (si, gi) = (self.idx(s)?, self.idx(g)?);
        let n = self.side as i64;
        let cell = |i: usize| (i as i64 % n, i as i64 / n);
        let h = |c: Cell| {
            let (dx, dy) = ((c.0 - g.0).unsigned_abs(), (c.1 - g.1).unsigned_abs());
            (10 * dx.max(dy) + 4 * dx.min(dy)) as u32
        };
        let mut best = vec![u32::MAX; self.prov.len()];
        let mut prev = vec![u32::MAX; self.prov.len()];
        let mut heap = BinaryHeap::new();
        best[si] = 0;
        heap.push(Reverse((h(s), 0u32, si)));
        while let Some(Reverse((_, d, i))) = heap.pop() {
            if d > best[i] {
                continue;
            }
            if i == gi {
                break;
            }
            let c = cell(i);
            for (dx, dy) in AROUND {
                let q = (c.0 + dx, c.1 + dy);
                if !open(q) {
                    continue;
                }
                let diag = dx != 0 && dy != 0;
                // угол скалы или берега не срезаем
                if diag && !(open((q.0, c.1)) && open((c.0, q.1))) {
                    continue;
                }
                let Some(j) = self.idx(q) else { continue };
                let step = if diag { 14 } else { 10 };
                let nd = d + step * if self.river[j] { RIVER_COST } else { 1 };
                if nd < best[j] {
                    best[j] = nd;
                    prev[j] = i as u32;
                    heap.push(Reverse((nd + h(q), nd, j)));
                }
            }
        }
        if best[gi] == u32::MAX {
            return None;
        }
        let mut out = vec![g];
        let mut i = gi;
        while i != si {
            i = prev[i] as usize;
            out.push(cell(i));
        }
        out.reverse();
        Some(out)
    }

    /// Точки отрезка через полклетки (без начала, с концом).
    fn samples(a: [i64; 2], b: [i64; 2]) -> impl Iterator<Item = [i64; 2]> {
        let n = (dist_mpx(a, b) / (NAV_PX * MPX / 2)).max(1);
        (1..=n).map(move |i| [a[0] + (b[0] - a[0]) * i / n, a[1] + (b[1] - a[1]) * i / n])
    }

    /// Убирает лишние точки: пока отрезок идёт по проходимым клеткам и не меняет реку на сушу.
    fn straighten(&self, pts: &[[i64; 2]], open: &dyn Fn(Cell) -> bool) -> Vec<[i64; 2]> {
        let river = |p: [i64; 2]| self.is_river(Self::cell_of(p));
        let clear = |a: [i64; 2], b: [i64; 2]| {
            Self::samples(a, b).all(|p| {
                let c = Self::cell_of(p);
                open(c) && !self.is_river(c)
            })
        };
        let mut out = vec![pts[0]];
        let mut i = 0;
        while i + 1 < pts.len() {
            let mut j = i + 1;
            if !river(pts[i]) {
                // далеко вперёд не смотрим: длинный путь спрямляется кусками
                let far = (i + 64).min(pts.len() - 1);
                if let Some(k) = (i + 2..=far).rev().find(|&k| clear(pts[i], pts[k])) {
                    j = k;
                }
            }
            out.push(pts[j]);
            i = j;
        }
        out
    }

    /// Отрезки пути: новый — на каждой границе провинций и на входе в реку и выходе из неё.
    fn hops(&self, pts: &[[i64; 2]], start: ProvinceId, dest: ProvinceId) -> Vec<Hop> {
        let mut out: Vec<Hop> = Vec::new();
        let mut cur = start;
        let mut in_river = false;
        let link = |r: bool| if r { LinkKind::River } else { LinkKind::Land };
        for w in pts.windows(2) {
            let mut last = w[0];
            for p in Self::samples(w[0], w[1]) {
                let prov = self.province_at(p).unwrap_or(cur);
                let r = self.is_river(Self::cell_of(p));
                if prov != cur || r != in_river {
                    // вход в провинцию (на берег) — точка сразу за границей
                    out.push(Hop {
                        to: prov,
                        pt: p,
                        link: link(in_river || r),
                    });
                    cur = prov;
                    in_river = r;
                }
                last = p;
            }
            if out.last().is_none_or(|h| h.pt != last) {
                out.push(Hop {
                    to: cur,
                    pt: last,
                    link: link(in_river),
                });
            }
        }
        // цель приказа — в провинции `dest`, даже если клетка на границе записана соседу
        if let Some(h) = out.last_mut() {
            h.to = dest;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Карта из строк: `#` — нельзя, `~` — река в провинции 1, цифра — провинция.
    fn grid(rows: &[&str]) -> NavGrid {
        let side = rows.len();
        let (mut prov, mut river) = (Vec::new(), Vec::new());
        for r in rows {
            assert_eq!(r.len(), side);
            for c in r.chars() {
                river.push(c == '~');
                prov.push(match c {
                    '#' => BLOCKED,
                    '~' => 1,
                    d => d.to_digit(10).unwrap() as u8,
                });
            }
        }
        NavGrid { side, prov, river }
    }

    fn at(x: i64, y: i64) -> [i64; 2] {
        NavGrid::center((x, y))
    }

    #[test]
    fn straight_line_inside_province_is_one_hop() {
        let g = grid(&["1111", "1111", "1111", "1111"]);
        let to = [at(3, 2)[0] + 5000, at(3, 2)[1]];
        let p = g.path(at(0, 0), 1, to, 1, false, &|_| true).unwrap();
        assert_eq!(p.len(), 1);
        assert_eq!((p[0].to, p[0].pt), (1, to));
    }

    #[test]
    fn goes_round_rocks_and_splits_at_border() {
        let g = grid(&["11#22", "11#22", "11#22", "11122", "11#22"]);
        let p = g.path(at(0, 0), 1, at(4, 0), 2, false, &|_| true).unwrap();
        assert!(p.iter().all(|h| g.code(NavGrid::cell_of(h.pt)) != BLOCKED));
        assert!(p.iter().any(|h| NavGrid::cell_of(h.pt).1 == 3), "{p:?}");
        assert_eq!(p[0].to, 1);
        let last = p.last().unwrap();
        assert_eq!((last.to, last.pt), (2, at(4, 0)));
        // в чужую провинцию нельзя — пути нет
        assert!(
            g.path(at(0, 0), 1, at(4, 0), 2, false, &|q| q == 1)
                .is_none()
        );
    }

    #[test]
    fn river_crossing_is_its_own_hop() {
        let g = grid(&["11~11", "11~11", "11~11", "11~11", "11~11"]);
        let p = g.path(at(0, 2), 1, at(4, 2), 1, false, &|_| true).unwrap();
        let links: Vec<LinkKind> = p.iter().map(|h| h.link).collect();
        assert!(links.contains(&LinkKind::River), "{links:?}");
        assert_eq!(links.last(), Some(&LinkKind::Land));
    }

    #[test]
    fn target_on_rock_snaps_to_nearest_land() {
        let g = grid(&["111", "11#", "11#"]);
        let p = g.path(at(0, 0), 1, at(2, 2), 1, false, &|_| true).unwrap();
        assert_eq!(p.last().unwrap().pt, at(1, 2));
    }

    /// Море (Q32): `.` — вода, `#` — суша, `~` — вода у берега.
    fn water(rows: &[&str]) -> NavGrid {
        let cells = || rows.iter().flat_map(|r| r.chars());
        NavGrid {
            side: rows.len(),
            prov: cells()
                .map(|c| if c == '#' { BLOCKED } else { NO_PROVINCE })
                .collect(),
            river: cells().map(|c| c == '~').collect(),
        }
    }

    #[test]
    fn ship_sails_round_the_cape() {
        let g = water(&["..#..", "..#..", "..#..", ".....", "....."]);
        let p = g.sail(at(0, 0), at(4, 0)).unwrap();
        assert_eq!(p.last(), Some(&at(4, 0)));
        assert!(p.len() > 1);
        let mut a = at(0, 0);
        for &b in &p {
            for q in NavGrid::samples(a, b) {
                assert_ne!(g.code(NavGrid::cell_of(q)), BLOCKED, "{p:?}");
            }
            a = b;
        }
    }

    #[test]
    fn separate_seas_have_no_way() {
        let g = water(&[".#.", ".#.", ".#."]);
        assert!(g.sail(at(0, 0), at(2, 0)).is_none());
        assert_eq!(SeaBlocks::new(&g).sail_px(at(0, 0), at(2, 0)), None);
    }

    /// Морской путь меряют клетками по 256 px, обе крайние в счёт, наискось — одна (`x:644d10`).
    #[test]
    fn sea_way_is_counted_in_blocks() {
        let row = ".".repeat(16);
        let open = water(&vec![row.as_str(); 16]);
        let px = |a, b| SeaBlocks::new(&open).sail_px(a, b);
        assert_eq!(px(at(0, 0), at(3, 3)), Some(256));
        assert_eq!(px(at(0, 0), at(15, 0)), Some(4 * 256));
        assert_eq!(px(at(0, 0), at(15, 15)), Some(4 * 256));
        // мыс делит клетку надвое: вокруг него — через клетку ниже
        let cape = "..#.............";
        let mut rows = vec![row.as_str(); 16];
        rows[..4].fill(cape);
        let g = water(&rows);
        assert_eq!(SeaBlocks::new(&g).sail_px(at(0, 0), at(3, 0)), Some(3 * 256));
    }

    #[test]
    fn open_water_is_one_straight_leg() {
        let g = water(&["....", "....", "....", "...."]);
        let to = [at(3, 2)[0] + 777, at(3, 2)[1]];
        assert_eq!(g.sail(at(0, 0), to).unwrap(), [to]);
    }
}
