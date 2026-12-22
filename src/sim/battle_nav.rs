//! Проходимость поля боя (Q28): клетки 32 px, стены города с проходами, поиск пути.
//!
//! Дома, скалы и озёра мешают ходу — маски `.pass` оригинала, сведённые к клеткам
//! (`data/battle_pass.json`); деревья — нет, масок у них нет и в оригинале. Кольцо стен — шаблоны
//! `castle assault` (`data/battle_castles.json`), проходы в нём — ворота, проломы и лестницы [`Wall`].
//! Всё целочисленно и выводится из карты и стены, поэтому в сохранение не входит.

use std::collections::{BTreeMap, BinaryHeap};
use std::sync::OnceLock;

use super::battle_rt::{DIR, OpeningKind, P, PX, Wall};

/// Клетка проходимости.
pub const CELL: i64 = 32 * PX;
/// Кусок стены (`grid_size`), px.
pub const PIECE: i64 = 48;

const FREE: u8 = 0;
const HOUSE: u8 = 1;
const WALL: u8 = 2;
const LADDER: u8 = 3;
/// Целые ворота: открываются только своим.
const GATE: u8 = 4;

/// Кто идёт: от этого зависит, что для него проход.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pass {
    /// Пеший штурмующий: проломы, выбитые ворота, лестницы.
    Foot,
    /// Конница и машины: без лестниц.
    Heavy,
    /// Свои в городе: ворота им открывают.
    Town,
}

impl Pass {
    fn ok(self, c: u8) -> bool {
        match c {
            FREE => true,
            LADDER => self == Pass::Foot,
            GATE => self == Pass::Town,
            _ => false,
        }
    }
}

// ---------------------------------------------------------------------------------------------
// кольцо стен
// ---------------------------------------------------------------------------------------------

/// Вид куска стены (`ccastle.group`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PieceKind {
    Wall,
    RoundTower,
    Tower,
    Corner,
    Gate,
    SmallGate,
    Platform,
}

/// Кусок стены: `side` — код стороны наружу (1 — юг, 2 — юго-запад … 128 — юго-восток).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Piece {
    pub kind: PieceKind,
    pub side: u8,
    pub pos: P,
}

impl Piece {
    /// Наружу от города, вектор [`DIR`]; у башен — ноль.
    pub fn out(&self) -> P {
        let v = match self.side {
            1 => (0, 1),
            2 => (-1, 1),
            4 => (-1, 0),
            8 => (-1, -1),
            16 => (0, -1),
            32 => (1, -1),
            64 => (1, 0),
            128 => (1, 1),
            _ => (0, 0),
        };
        P::px(v.0, v.1).unit().unwrap_or_default()
    }

    /// Вдоль стены: сдвиг к соседнему куску, px.
    fn along(&self) -> P {
        match self.side {
            1 | 16 => P::px(PIECE, 0),
            4 | 64 => P::px(0, PIECE),
            2 | 32 => P::px(PIECE, PIECE),
            8 | 128 => P::px(PIECE, -PIECE),
            _ => P::default(),
        }
    }

    pub fn is_gate(&self) -> bool {
        matches!(self.kind, PieceKind::Gate | PieceKind::SmallGate)
    }
}

/// Город карты-шаблона.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Castle {
    pub center: P,
    pub arab: bool,
    pub pieces: Vec<Piece>,
    /// Ворота, на которые идёт штурм (штурмующие — с запада).
    pub gate: usize,
    /// Места проломов — тройки кусков, ближние к воротам первыми.
    pub breaches: Vec<[usize; 3]>,
    /// Куски стены к штурмующим, ближние к воротам первыми: лестницы и стрелки на стене.
    pub front: Vec<usize>,
}

impl Castle {
    fn new(center: P, arab: bool, pieces: Vec<Piece>, mid: i64) -> Self {
        let west = |p: &Piece| p.out().x < 0;
        let gate = (0..pieces.len())
            .filter(|&i| pieces[i].is_gate() && west(&pieces[i]))
            .min_by_key(|&i| ((pieces[i].pos.y - mid).abs(), i))
            .unwrap_or(0);
        let g = pieces[gate].pos;
        let mut front: Vec<usize> = (0..pieces.len())
            .filter(|&i| pieces[i].kind == PieceKind::Wall && west(&pieces[i]))
            .collect();
        front.sort_by_key(|&i| (pieces[i].pos.dist(g), i));
        let at = |p: P| {
            front
                .iter()
                .copied()
                .find(|&i| pieces[i].pos.dist(p) < 2 * PX)
        };
        // шесть участков Q17: места проломов не ближе пяти кусков, где стена коротка — теснее
        let pick = |gap: i64| {
            let mut out: Vec<[usize; 3]> = Vec::new();
            for &i in &front {
                let p = pieces[i];
                if out
                    .iter()
                    .any(|b| pieces[b[1]].pos.dist(p.pos) < gap * PIECE * PX)
                {
                    continue;
                }
                if let (Some(a), Some(b)) = (at(p.pos - p.along()), at(p.pos + p.along())) {
                    out.push([a, i, b]);
                }
            }
            out
        };
        let breaches = [5, 4, 3]
            .into_iter()
            .map(pick)
            .find(|b| b.len() >= 6)
            .unwrap_or_else(|| pick(3));
        Self {
            center,
            arab,
            pieces,
            gate,
            breaches,
            front,
        }
    }

    pub fn gate_piece(&self) -> &Piece {
        &self.pieces[self.gate]
    }

    /// Самый западный край стен.
    pub fn west(&self) -> i64 {
        self.pieces.iter().map(|p| p.pos.x).min().unwrap_or(0)
    }

    /// Башни и площадки для метателей, ближние к воротам первыми.
    pub fn towers(&self, platform: bool) -> Vec<usize> {
        let g = self.gate_piece().pos;
        let mut v: Vec<usize> = (0..self.pieces.len())
            .filter(|&i| match self.pieces[i].kind {
                PieceKind::Platform => platform,
                PieceKind::RoundTower | PieceKind::Tower | PieceKind::Corner => !platform,
                _ => false,
            })
            .collect();
        v.sort_by_key(|&i| (self.pieces[i].pos.dist(g), i));
        v
    }
}

/// Город карты `slug` (`None` — карта без стен).
pub fn castle(slug: &str) -> Option<&'static Castle> {
    #[derive(serde::Deserialize)]
    struct Raw {
        center: [i64; 2],
        arab: u8,
        pieces: Vec<[i64; 4]>,
    }
    static V: OnceLock<BTreeMap<String, Castle>> = OnceLock::new();
    V.get_or_init(|| {
        let raw: BTreeMap<String, Raw> =
            serde_json::from_str(include_str!("../../web/assets/data/battle_castles.json"))
                .expect("battle_castles.json");
        raw.into_iter()
            .map(|(k, r)| {
                let kinds = [
                    PieceKind::Wall,
                    PieceKind::RoundTower,
                    PieceKind::Tower,
                    PieceKind::Corner,
                    PieceKind::Gate,
                    PieceKind::SmallGate,
                    PieceKind::Platform,
                ];
                let pieces = r
                    .pieces
                    .iter()
                    .map(|p| Piece {
                        kind: kinds[p[0] as usize],
                        side: p[1] as u8,
                        pos: P::px(p[2], p[3]),
                    })
                    .collect();
                let center = P::px(r.center[0], r.center[1]);
                // поле шаблонов — 10240 px
                (k, Castle::new(center, r.arab == 1, pieces, 5120 * PX))
            })
            .collect()
    })
    .get(slug)
}

/// Палатка лагеря: вход, где встаёт отряд.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tent {
    /// Маршальская (`tent_noble`): маршал со свитой ночует только в такой.
    pub noble: bool,
    pub pos: P,
}

/// Палатки карты лагеря, ближние к середине поля — первыми; на прочих картах пусто.
pub fn tents(slug: &str) -> &'static [Tent] {
    static V: OnceLock<BTreeMap<String, Vec<Tent>>> = OnceLock::new();
    V.get_or_init(|| {
        let raw: BTreeMap<String, Vec<[i64; 3]>> =
            serde_json::from_str(include_str!("../../web/assets/data/battle_tents.json"))
                .expect("battle_tents.json");
        let tent = |t: [i64; 3]| Tent {
            noble: t[0] == 1,
            pos: P::px(t[1], t[2]),
        };
        raw.into_iter()
            .map(|(k, v)| (k, v.into_iter().map(tent).collect()))
            .collect()
    })
    .get(slug)
    .map_or(&[], Vec::as_slice)
}

// ---------------------------------------------------------------------------------------------
// сетка
// ---------------------------------------------------------------------------------------------

/// Маски карт: занятые клетки построчно.
fn mask(slug: &str) -> Option<&'static [bool]> {
    static V: OnceLock<BTreeMap<String, Vec<bool>>> = OnceLock::new();
    V.get_or_init(|| {
        let raw: BTreeMap<String, Vec<u32>> =
            serde_json::from_str(include_str!("../../web/assets/data/battle_pass.json"))
                .expect("battle_pass.json");
        raw.into_iter()
            .map(|(k, runs)| {
                let mut v = Vec::new();
                for (i, n) in runs.into_iter().enumerate() {
                    v.resize(v.len() + n as usize, i % 2 == 1);
                }
                (k, v)
            })
            .collect()
    })
    .get(slug)
    .map(Vec::as_slice)
}

/// К куску стены подойдёшь с обеих сторон: дома к нему не прижаты.
pub fn bare(slug: &str, p: &Piece) -> bool {
    let Some(m) = mask(slug) else { return true };
    let n = (m.len() as i64).isqrt();
    [-130, -90, 90, 130].iter().all(|&d| {
        let q = p.pos + p.out().along(d * PX);
        !m[(q.y / CELL * n + q.x / CELL) as usize]
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nav {
    n: i64,
    cell: Vec<u8>,
    /// Связные области для каждого [`Pass`]: 0 — прохода нет.
    zone: [Vec<u16>; 3],
    /// Внутри кольца стен (стена и ворота — нет).
    inner: Vec<bool>,
}

/// Дальше скольких клеток не ищем свободное место рядом.
const NEAR: i64 = 14;

impl Nav {
    /// Сетка карты; карты нет в данных (голое поле тестов) — `None`.
    pub fn build(slug: &str, wall: Option<&Wall>) -> Option<Self> {
        let m = mask(slug)?;
        let n = (m.len() as i64).isqrt();
        let mut cell: Vec<u8> = m.iter().map(|&b| if b { HOUSE } else { FREE }).collect();
        let mut inner = Vec::new();
        if let Some(wall) = wall
            && let Some(c) = castle(slug)
        {
            raise(&mut cell, n, c);
            inner = flood(&cell, n, c.center);
            for o in &wall.openings {
                carve(
                    &mut cell,
                    n,
                    o.pos,
                    o.out,
                    o.half,
                    match o.kind {
                        OpeningKind::Ladder => LADDER,
                        _ => FREE,
                    },
                );
            }
        }
        let zone = [Pass::Foot, Pass::Heavy, Pass::Town].map(|p| zones(&cell, n, p));
        Some(Self {
            n,
            cell,
            zone,
            inner,
        })
    }

    fn at(&self, p: P) -> Option<usize> {
        let (x, y) = (p.x.div_euclid(CELL), p.y.div_euclid(CELL));
        (x >= 0 && y >= 0 && x < self.n && y < self.n).then(|| (y * self.n + x) as usize)
    }

    fn mid(&self, i: usize) -> P {
        let i = i as i64;
        P::new(i % self.n * CELL + CELL / 2, i / self.n * CELL + CELL / 2)
    }

    pub fn free(&self, p: P, who: Pass) -> bool {
        self.at(p).is_none_or(|i| who.ok(self.cell[i]))
    }

    pub fn zone(&self, p: P, who: Pass) -> u16 {
        self.at(p).map_or(0, |i| self.zone[who as usize][i])
    }

    /// Внутри города.
    pub fn inside(&self, p: P) -> bool {
        self.at(p)
            .is_some_and(|i| self.inner.get(i).copied().unwrap_or(false))
    }

    /// На стене (на настиле, в воротах или на лестнице).
    pub fn on_wall(&self, p: P) -> bool {
        self.at(p)
            .is_some_and(|i| matches!(self.cell[i], WALL | LADDER | GATE))
    }

    pub fn gate(&self, p: P) -> bool {
        self.at(p).is_some_and(|i| self.cell[i] == GATE)
    }

    pub fn ladder(&self, p: P) -> bool {
        self.at(p).is_some_and(|i| self.cell[i] == LADDER)
    }

    /// Прямая без препятствий (проба каждые 8 px).
    pub fn clear(&self, a: P, b: P, who: Pass) -> bool {
        let d = b - a;
        let n = d.x.abs().max(d.y.abs()) / (8 * PX) + 1;
        (0..=n).all(|k| self.free(P::new(a.x + d.x * k / n, a.y + d.y * k / n), who))
    }

    /// Ближайшее к `p` свободное место области `zone` (0 — любой); `inner` — лишь внутри города или лишь
    /// снаружи.
    pub fn near(&self, p: P, who: Pass, zone: u16, inner: Option<bool>) -> Option<P> {
        let fits = |i: usize| {
            let z = self.zone[who as usize][i];
            z != 0
                && (zone == 0 || z == zone)
                && inner.is_none_or(|v| v == self.inner.get(i).copied().unwrap_or(false))
        };
        if self.at(p).is_some_and(fits) {
            return Some(p);
        }
        let (cx, cy) = (p.x.div_euclid(CELL), p.y.div_euclid(CELL));
        let mut best: Option<(i64, usize)> = None;
        for r in 1..=NEAR {
            for y in (cy - r).max(0)..=(cy + r).min(self.n - 1) {
                let edge = (y - cy).abs() == r;
                let step = if edge { 1 } else { 2 * r };
                let mut x = cx - r;
                while x <= cx + r {
                    if x >= 0 && x < self.n {
                        let i = (y * self.n + x) as usize;
                        if fits(i) {
                            let d = self.mid(i).dist(p);
                            if best.is_none_or(|b| (d, i) < b) {
                                best = Some((d, i));
                            }
                        }
                    }
                    x += step;
                }
            }
            // следующее кольцо не ближе r клеток
            if best.is_some_and(|b| b.0 <= r * CELL) {
                break;
            }
        }
        best.map(|b| self.mid(b.1))
    }

    /// Путь по клеткам (A*, шаг 5 / 7, угол дома не срезается), спрямлённый до точек поворота; последняя —
    /// `b`. `cap` — сколько клеток раскрыть, пусто — пути нет.
    pub fn path(&self, a: P, b: P, who: Pass, cap: usize) -> Vec<P> {
        let (Some(s), Some(t)) = (self.at(a), self.at(b)) else {
            return Vec::new();
        };
        let n = self.n;
        let h = |i: usize| {
            let (dx, dy) = (
                (i as i64 % n - t as i64 % n).abs(),
                (i as i64 / n - t as i64 / n).abs(),
            );
            5 * dx.max(dy) + 2 * dx.min(dy)
        };
        let mut cost = vec![u32::MAX; self.cell.len()];
        let mut back = vec![u32::MAX; self.cell.len()];
        let mut heap = BinaryHeap::new();
        cost[s] = 0;
        heap.push(std::cmp::Reverse((h(s), h(s), s)));
        let mut done = 0;
        let mut found = false;
        while let Some(std::cmp::Reverse((f, hi, i))) = heap.pop() {
            if i == t {
                found = true;
                break;
            }
            let g = cost[i] as i64;
            if f - hi > g {
                continue;
            }
            done += 1;
            if done > cap {
                return Vec::new();
            }
            let (x, y) = (i as i64 % n, i as i64 / n);
            let ok = |x: i64, y: i64| {
                x >= 0 && y >= 0 && x < n && y < n && who.ok(self.cell[(y * n + x) as usize])
            };
            for (dx, dy) in [
                (1, 0),
                (0, 1),
                (-1, 0),
                (0, -1),
                (1, 1),
                (-1, 1),
                (-1, -1),
                (1, -1),
            ] {
                if !ok(x + dx, y + dy) || dx * dy != 0 && (!ok(x + dx, y) || !ok(x, y + dy)) {
                    continue;
                }
                let j = ((y + dy) * n + x + dx) as usize;
                let c = g + if dx * dy != 0 { 7 } else { 5 };
                if c < cost[j] as i64 {
                    cost[j] = c as u32;
                    back[j] = i as u32;
                    let hj = h(j);
                    heap.push(std::cmp::Reverse((c + hj, hj, j)));
                }
            }
        }
        if !found {
            return Vec::new();
        }
        let mut cells = vec![t];
        let mut i = t;
        while i != s {
            i = back[i] as usize;
            cells.push(i);
        }
        cells.reverse();
        // спрямить: от точки — к самой дальней видимой
        let pts: Vec<P> = cells
            .iter()
            .enumerate()
            .map(|(k, &c)| if k + 1 == cells.len() { b } else { self.mid(c) })
            .collect();
        let mut out = Vec::new();
        let (mut from, mut k) = (a, 0);
        while k < pts.len() {
            let mut far = k;
            while far + 1 < pts.len() && self.clear(from, pts[far + 1], who) {
                far += 1;
            }
            out.push(pts[far]);
            from = pts[far];
            k = far + 1;
        }
        out
    }
}

/// Поставить кольцо: стена — свой квадрат, башни — 3 × 3 куска, ворота — вдоль стены.
fn raise(cell: &mut [u8], n: i64, c: &Castle) {
    let mut block = |p: P, half: i64| {
        let lo = |v: i64| (v - half * PX).div_euclid(CELL).max(0);
        let hi = |v: i64| (v + half * PX - 1).div_euclid(CELL).min(n - 1);
        for y in lo(p.y)..=hi(p.y) {
            for x in lo(p.x)..=hi(p.x) {
                cell[(y * n + x) as usize] = WALL;
            }
        }
    };
    for p in &c.pieces {
        let (half, reach) = match p.kind {
            PieceKind::Wall => (24, 0),
            PieceKind::RoundTower | PieceKind::Tower | PieceKind::Corner => (72, 0),
            PieceKind::Gate => (24, 2),
            PieceKind::SmallGate | PieceKind::Platform => (24, 1),
        };
        let s = p.along();
        for k in -reach..=reach {
            block(P::new(p.pos.x + s.x * k, p.pos.y + s.y * k), half);
        }
    }
    for p in c.pieces.iter().filter(|p| p.is_gate()) {
        carve(cell, n, p.pos, p.out(), 24 * PX, GATE);
    }
}

/// Проход сквозь стену: полоса `half` в обе стороны от оси `out`.
fn carve(cell: &mut [u8], n: i64, pos: P, out: P, half: i64, what: u8) {
    let r = 5;
    let (cx, cy) = (pos.x / CELL, pos.y / CELL);
    for y in (cy - r).max(0)..=(cy + r).min(n - 1) {
        for x in (cx - r).max(0)..=(cx + r).min(n - 1) {
            let d = P::new(x * CELL + CELL / 2, y * CELL + CELL / 2) - pos;
            let i = (y * n + x) as usize;
            if (d.dot(out.right()) / DIR).abs() <= half + 16 * PX
                && (d.dot(out) / DIR).abs() <= 110 * PX
                && matches!(cell[i], WALL | GATE | LADDER)
                // пролом и ворота шире лестницы: её полоса их не сужает
                && !(what == LADDER && cell[i] == GATE)
            {
                cell[i] = what;
            }
        }
    }
}

/// Клетки внутри кольца: заливка от центра, дома не мешают.
fn flood(cell: &[u8], n: i64, from: P) -> Vec<bool> {
    let mut inner = vec![false; cell.len()];
    let wall = |i: usize| matches!(cell[i], WALL | GATE | LADDER);
    let s = (from.y / CELL * n + from.x / CELL) as usize;
    let mut stack = vec![s];
    inner[s] = true;
    while let Some(i) = stack.pop() {
        let (x, y) = (i as i64 % n, i as i64 / n);
        for (dx, dy) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
            let (x, y) = (x + dx, y + dy);
            if x < 0 || y < 0 || x >= n || y >= n {
                continue;
            }
            let j = (y * n + x) as usize;
            if !inner[j] && !wall(j) {
                inner[j] = true;
                stack.push(j);
            }
        }
    }
    inner
}

/// Связные области (4 соседа: наискось мимо угла не ходят). Крохотные — дворы внутри домов — не в счёт.
fn zones(cell: &[u8], n: i64, who: Pass) -> Vec<u16> {
    let mut zone = vec![0u16; cell.len()];
    let mut next = 1;
    let mut stack = Vec::new();
    for s in 0..cell.len() {
        if zone[s] != 0 || !who.ok(cell[s]) {
            continue;
        }
        let mut all = vec![s];
        zone[s] = next;
        stack.push(s);
        while let Some(i) = stack.pop() {
            let (x, y) = (i as i64 % n, i as i64 / n);
            for (dx, dy) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
                let (x, y) = (x + dx, y + dy);
                if x < 0 || y < 0 || x >= n || y >= n {
                    continue;
                }
                let j = (y * n + x) as usize;
                if zone[j] == 0 && who.ok(cell[j]) {
                    zone[j] = next;
                    stack.push(j);
                    all.push(j);
                }
            }
        }
        if all.len() < 40 {
            all.into_iter().for_each(|i| zone[i] = 0);
        } else {
            next += 1;
        }
    }
    zone
}
