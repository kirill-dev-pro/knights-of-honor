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
/// Клетка проходимости оригинала (`x:63a580`): [`Nav::straight`].
const FINE: i64 = 8 * PX;
/// Кусок стены (`grid_size`), px.
pub const PIECE: i64 = 48;

const FREE: u8 = 0;
const HOUSE: u8 = 1;
const WALL: u8 = 2;
/// Целые ворота: открываются только своим.
const GATE: u8 = 4;
/// Река: по ней ходят только плоты.
const WATER: u8 = 8;

/// Кто идёт: от этого зависит, что для него проход.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pass {
    /// Пеший штурмующий: проломы, выбитые ворота, лестницы, настил.
    Foot,
    /// Конница и машины: только по земле.
    Heavy,
    /// Свои пешие в городе: ворота им открывают, на стену — ходами башен.
    Town,
    /// Своя конница: ворота открывают, на стену не поднимается.
    Ride,
    /// Отряд на плоту: только по воде.
    Raft,
}

impl Pass {
    fn ok(self, c: u8) -> bool {
        match c {
            WATER => self == Pass::Raft,
            _ if self == Pass::Raft => false,
            FREE => true,
            GATE => matches!(self, Pass::Town | Pass::Ride),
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
    pub fn along(&self) -> P {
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

/// Серии «нет, да, нет…» → клетки.
fn series(runs: &[u32]) -> Vec<bool> {
    let mut v = Vec::new();
    for (i, &n) in runs.iter().enumerate() {
        v.resize(v.len() + n as usize, i % 2 == 1);
    }
    v
}

/// Река карты переправы (`data/battle_water.json`).
pub struct Water {
    wet: Vec<bool>,
    /// Места высадки: точка на воде и точка на суше (`land_spots`, `x:57ac60`).
    pub landings: Vec<(P, P)>,
}

pub fn water(slug: &str) -> Option<&'static Water> {
    #[derive(serde::Deserialize)]
    struct Raw {
        cells: Vec<u32>,
        landings: Vec<[i64; 4]>,
    }
    static V: OnceLock<BTreeMap<String, Water>> = OnceLock::new();
    V.get_or_init(|| {
        let raw: BTreeMap<String, Raw> =
            serde_json::from_str(include_str!("../../web/assets/data/battle_water.json"))
                .expect("battle_water.json");
        raw.into_iter()
            .map(|(k, r)| {
                let ends = |l: [i64; 4]| (P::px(l[0], l[1]), P::px(l[2], l[3]));
                let w = Water {
                    wet: series(&r.cells),
                    landings: r.landings.into_iter().map(ends).collect(),
                };
                (k, w)
            })
            .collect()
    })
    .get(slug)
}

/// Маски карт: занятые клетки построчно.
fn mask(slug: &str) -> Option<&'static [bool]> {
    static V: OnceLock<BTreeMap<String, Vec<bool>>> = OnceLock::new();
    V.get_or_init(|| {
        let raw: BTreeMap<String, Vec<u32>> =
            serde_json::from_str(include_str!("../../web/assets/data/battle_pass.json"))
                .expect("battle_pass.json");
        raw.into_iter()
            .map(|(k, runs)| (k, series(&runs)))
            .collect()
    })
    .get(slug)
    .map(Vec::as_slice)
}

/// Занятые клетки открытых полей по [`FINE`] px, как в оригинале: концы серий «нет, да, нет…» по строкам.
fn fine(slug: &str) -> &'static [u32] {
    static V: OnceLock<BTreeMap<String, Vec<u32>>> = OnceLock::new();
    V.get_or_init(|| {
        let mut raw: BTreeMap<String, Vec<u32>> =
            serde_json::from_str(include_str!("../../web/assets/data/battle_fine.json"))
                .expect("battle_fine.json");
        for runs in raw.values_mut() {
            let mut end = 0;
            for r in runs {
                end += *r;
                *r = end;
            }
        }
        raw
    })
    .get(slug)
    .map_or(&[], Vec::as_slice)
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

/// Место на поле: точка и слой — `false` земля, `true` настил стен и башен (слои 1 и 2 оригинала).
pub type Spot = (P, bool);

/// Ход между слоями (`[portal_N]` кусков `.pass`): лестница штурмующих или внутренний ход башни.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Link {
    pub low: P,
    pub high: P,
    pub ladder: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nav {
    n: i64,
    cell: Vec<u8>,
    /// Настил: по стенам, башням и воротам ходят; в проломе его нет.
    deck: Vec<bool>,
    links: Vec<Link>,
    /// Концы ходов по узлам (клетка + слой · n²): куда и каким ходом.
    ends: BTreeMap<usize, Vec<(usize, usize)>>,
    /// Где на настиле стоят: сетка 16 px (`CFixedForm`; в VM — 40 бойцов на башне).
    spots: Vec<P>,
    /// Связные области для каждого [`Pass`] по узлам обоих слоёв: 0 — прохода нет.
    zone: [Vec<u16>; 5],
    /// Внутри кольца стен (стена и ворота — нет).
    inner: Vec<bool>,
    /// Места высадки: вода, суша; пусто — реки нет.
    pub landings: &'static [(P, P)],
    /// [`fine`]; пусто — сетки нет.
    fine: &'static [u32],
}

/// Дальше скольких клеток не ищем свободное место рядом.
const NEAR: i64 = 14;
/// Шаг мест на настиле, px.
const DECK_STEP: i64 = 16;
/// Соседние клетки: сперва прямые, потом наискось.
const AROUND: [(i64, i64); 8] = [
    (1, 0),
    (0, 1),
    (-1, 0),
    (0, -1),
    (1, 1),
    (-1, 1),
    (-1, -1),
    (1, -1),
];

impl Nav {
    /// Сетка карты; карты нет в данных (голое поле тестов) — `None`.
    pub fn build(slug: &str, wall: Option<&Wall>) -> Option<Self> {
        let m = mask(slug)?;
        let n = (m.len() as i64).isqrt();
        let cell: Vec<u8> = m.iter().map(|&b| if b { HOUSE } else { FREE }).collect();
        let nn = cell.len();
        let mut g = Self {
            n,
            cell,
            deck: vec![false; nn],
            links: Vec::new(),
            ends: BTreeMap::new(),
            spots: Vec::new(),
            zone: Default::default(),
            inner: Vec::new(),
            landings: &[],
            fine: fine(slug),
        };
        if let Some(w) = water(slug) {
            g.landings = &w.landings;
            for (c, _) in g.cell.iter_mut().zip(&w.wet).filter(|(_, w)| **w) {
                *c = WATER;
            }
        }
        if let Some(wall) = wall
            && let Some(c) = castle(slug)
        {
            raise(&mut g.cell, n, c);
            g.deck = g.cell.iter().map(|&c| matches!(c, WALL | GATE)).collect();
            g.inner = flood(&g.cell, n, c.center);
            for o in &wall.openings {
                match o.kind {
                    OpeningKind::Ladder => {}
                    // ворота выбиты, а настил над ними цел
                    OpeningKind::Gate => {
                        carve(&mut g.cell, n, o.pos, o.out, o.half, FREE);
                    }
                    OpeningKind::Breach => {
                        for i in carve(&mut g.cell, n, o.pos, o.out, o.half, FREE) {
                            g.deck[i] = false;
                        }
                    }
                }
            }
            g.climbs(c, wall);
            g.spots = c
                .pieces
                .iter()
                .flat_map(stands)
                .filter(|&p| g.at((p, true)).is_some_and(|i| g.deck[i - nn]))
                .collect();
            g.spots.sort_unstable_by_key(|p| (p.y, p.x));
            g.spots.dedup();
        }
        g.zone = [Pass::Foot, Pass::Heavy, Pass::Town, Pass::Ride, Pass::Raft].map(|p| g.zones(p));
        Some(g)
    }

    /// Ходы наверх: внутренние — у башен, ворот и площадок со стороны города, лестницы — у своих кусков.
    fn climbs(&mut self, c: &Castle, wall: &Wall) {
        let nn = self.cell.len();
        let ladders = wall
            .openings
            .iter()
            .filter(|o| o.kind == OpeningKind::Ladder)
            .map(|o| (o.pos, o.out, true));
        let stairs = c
            .pieces
            .iter()
            .filter(|p| !matches!(p.kind, PieceKind::Wall | PieceKind::SmallGate))
            .map(|p| {
                let out = p.out();
                let out = if out == P::default() {
                    (p.pos - c.center).unit().unwrap_or(P::new(0, DIR))
                } else {
                    out
                };
                (p.pos, P::default() - out, false)
            });
        for (pos, dir, ladder) in ladders.chain(stairs).collect::<Vec<_>>() {
            // выход на землю: первая свободная клетка по эту сторону стены
            let low = (5..=25).map(|k| pos + dir.along(k * 8 * PX)).find(|&p| {
                self.at((p, false)).is_some_and(|i| {
                    self.cell[i] == FREE && self.inner.get(i).copied().unwrap_or(false) != ladder
                })
            });
            let (Some(low), Some(high)) = (low, self.at((pos, true))) else {
                continue;
            };
            if !self.deck[high - nn] {
                continue;
            }
            let at = self.at((low, false)).unwrap_or_default();
            let k = self.links.len();
            self.links.push(Link {
                low,
                high: pos,
                ladder,
            });
            self.ends.entry(at).or_default().push((high, k));
            self.ends.entry(high).or_default().push((at, k));
        }
    }

    /// Ходы, открытые для `who` из узла `i`.
    fn ends_of(&self, i: usize, who: Pass) -> impl Iterator<Item = (usize, usize)> + '_ {
        self.ends
            .get(&i)
            .into_iter()
            .flatten()
            .copied()
            .filter(move |&(_, k)| match who {
                Pass::Foot => true,
                Pass::Town => !self.links[k].ladder,
                Pass::Heavy | Pass::Ride | Pass::Raft => false,
            })
    }

    pub fn links(&self) -> &[Link] {
        &self.links
    }

    fn node_ok(&self, i: usize, who: Pass) -> bool {
        match i.checked_sub(self.cell.len()) {
            Some(d) => matches!(who, Pass::Foot | Pass::Town) && self.deck[d],
            None => who.ok(self.cell[i]),
        }
    }

    /// Узел места: клетка, на настиле — со сдвигом на слой.
    fn at(&self, (p, up): Spot) -> Option<usize> {
        let (x, y) = (p.x.div_euclid(CELL), p.y.div_euclid(CELL));
        (x >= 0 && y >= 0 && x < self.n && y < self.n)
            .then(|| (y * self.n + x) as usize + if up { self.cell.len() } else { 0 })
    }

    fn mid(&self, i: usize) -> P {
        let i = (i % self.cell.len()) as i64;
        P::new(i % self.n * CELL + CELL / 2, i / self.n * CELL + CELL / 2)
    }

    pub fn free(&self, p: Spot, who: Pass) -> bool {
        self.at(p).map_or(!p.1, |i| self.node_ok(i, who))
    }

    pub fn zone(&self, p: Spot, who: Pass) -> u16 {
        self.at(p).map_or(0, |i| self.zone[who as usize][i])
    }

    /// Внутри города.
    pub fn inside(&self, p: P) -> bool {
        self.at((p, false))
            .is_some_and(|i| self.inner.get(i).copied().unwrap_or(false))
    }

    /// Точка под стеной: на земле здесь не стоят.
    pub fn on_wall(&self, p: P) -> bool {
        self.at((p, false))
            .is_some_and(|i| matches!(self.cell[i], WALL | GATE))
    }

    /// Точка на воде; край поля — по крайней клетке.
    pub fn wet(&self, p: P) -> bool {
        let far = self.n * CELL - 1;
        let p = P::new(p.x.clamp(0, far), p.y.clamp(0, far));
        self.at((p, false)).is_some_and(|i| self.cell[i] == WATER)
    }

    /// Настил над точкой цел.
    pub fn deck(&self, p: P) -> bool {
        self.at((p, false)).is_some_and(|i| self.deck[i])
    }

    pub fn gate(&self, p: P) -> bool {
        self.at((p, false)).is_some_and(|i| self.cell[i] == GATE)
    }

    /// Места `n` бойцов на настиле вокруг `at` — ближайшие связанные с ним, кроме занятых.
    pub fn stand(&self, at: P, n: usize, busy: impl Fn(P) -> bool) -> Vec<P> {
        let zone = self.zone((at, true), Pass::Town);
        let mut v: Vec<(i64, P)> = self
            .spots
            .iter()
            .filter(|&&p| zone == 0 || self.zone((p, true), Pass::Town) == zone)
            .map(|&p| (p.dist(at) + if busy(p) { 1000 * PX } else { 0 }, p))
            .collect();
        v.sort_unstable_by_key(|&(d, p)| (d, p.y, p.x));
        v.truncate(n);
        v.into_iter().map(|(_, p)| p).collect()
    }

    /// Прямая без препятствий на своём слое (проба каждые 8 px).
    pub fn clear(&self, a: P, b: P, up: bool, who: Pass) -> bool {
        let d = b - a;
        let n = d.x.abs().max(d.y.abs()) / (8 * PX) + 1;
        (0..=n).all(|k| self.free((P::new(a.x + d.x * k / n, a.y + d.y * k / n), up), who))
    }

    /// Прямой путь по земле, как его пробует оригинал (`x:63f080`): отрезок по клеткам 8 px, и при шаге наискось
    /// свободна должна быть ещё и клетка сбоку. Одно дерево на дороге — и отряд идёт в обход, по блокам.
    pub fn straight(&self, a: P, b: P, who: Pass) -> bool {
        if self.fine.is_empty() {
            return self.clear(a, b, false, who);
        }
        let n = self.n * CELL / FINE;
        let cell = |p: P| (p.x.div_euclid(FINE), p.y.div_euclid(FINE));
        let ok = |(x, y): (i64, i64)| {
            let i = (y * n + x) as u32;
            (0..n).contains(&x)
                && (0..n).contains(&y)
                && self.fine.partition_point(|&e| e <= i) % 2 == 0
        };
        let ((x, y), (tx, ty)) = (cell(a), cell(b));
        let (dx, dy) = ((tx - x).abs(), (ty - y).abs());
        let steep = dy > dx;
        let (long, wide) = if steep { (dy, dx) } else { (dx, dy) };
        let (sx, sy) = (if tx < x { -1 } else { 1 }, if ty < y { -1 } else { 1 });
        // клетка на шаге `k` вдоль длинной оси и `m` вдоль короткой
        let at = |k: i64, m: i64| match steep {
            true => (x + sx * m, y + sy * k),
            false => (x + sx * k, y + sy * m),
        };
        let (mut m, mut was) = (0, long);
        ok(at(0, 0))
            && (1..=long).all(|k| {
                let mut now = was + 2 * wide;
                let mut free = true;
                if now > 2 * long {
                    now -= 2 * long;
                    // вбок задело клетку до шага, после него или, ровно по углу, обе
                    free = (was + now > 2 * long || ok(at(k, m)))
                        && (was + now < 2 * long || ok(at(k - 1, m + 1)));
                    m += 1;
                }
                was = now;
                free && ok(at(k, m))
            })
    }

    /// Ближайшее к `p` свободное место того же слоя в области `zone` (0 — любой); `inner` — на земле лишь
    /// внутри города или лишь снаружи.
    pub fn near(&self, p: Spot, who: Pass, zone: u16, inner: Option<bool>) -> Option<P> {
        let up = p.1;
        let nn = self.cell.len();
        let fits = |i: usize| {
            let z = self.zone[who as usize][i];
            z != 0
                && (zone == 0 || z == zone)
                && (up || inner.is_none_or(|v| v == self.inner.get(i).copied().unwrap_or(false)))
        };
        if self.at(p).is_some_and(fits) {
            return Some(p.0);
        }
        let p = p.0;
        let (cx, cy) = (p.x.div_euclid(CELL), p.y.div_euclid(CELL));
        let mut best: Option<(i64, usize)> = None;
        for r in 1..=NEAR {
            for y in (cy - r).max(0)..=(cy + r).min(self.n - 1) {
                let edge = (y - cy).abs() == r;
                let step = if edge { 1 } else { 2 * r };
                let mut x = cx - r;
                while x <= cx + r {
                    if x >= 0 && x < self.n {
                        let i = (y * self.n + x) as usize + if up { nn } else { 0 };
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

    /// Соседи узла: по земле угол дома не срезают, по настилу наискось можно.
    fn next(&self, i: usize, who: Pass, mut f: impl FnMut(usize, i64)) {
        let nn = self.cell.len();
        let (c, up) = (i % nn, i >= nn);
        let (x, y) = (c as i64 % self.n, c as i64 / self.n);
        let node = |x: i64, y: i64| {
            (x >= 0 && y >= 0 && x < self.n && y < self.n)
                .then(|| (y * self.n + x) as usize + if up { nn } else { 0 })
                .filter(|&j| self.node_ok(j, who))
        };
        for (dx, dy) in AROUND {
            let Some(j) = node(x + dx, y + dy) else {
                continue;
            };
            let slant = dx * dy != 0;
            if slant && !up && (node(x + dx, y).is_none() || node(x, y + dy).is_none()) {
                continue;
            }
            f(j, if slant { 7 } else { 5 });
        }
    }

    /// Путь (A*, шаг 5 / 7) по обоим слоям, спрямлённый до точек поворота; последняя — `b`. Смена слоя между
    /// соседними точками — ход: лестница или башня. `cap` — сколько клеток раскрыть, пусто — пути нет.
    pub fn path(&self, a: Spot, b: Spot, who: Pass, cap: usize) -> Vec<Spot> {
        let (Some(s), Some(t)) = (self.at(a), self.at(b)) else {
            return Vec::new();
        };
        let nn = self.cell.len();
        let n = self.n;
        let (tx, ty) = ((t % nn) as i64 % n, (t % nn) as i64 / n);
        let h = |i: usize| {
            let c = (i % nn) as i64;
            let (dx, dy) = ((c % n - tx).abs(), (c / n - ty).abs());
            5 * dx.max(dy) + 2 * dx.min(dy)
        };
        let mut cost = vec![u32::MAX; 2 * nn];
        let mut back = vec![u32::MAX; 2 * nn];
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
            let mut go = |j: usize, c: i64| {
                let c = g + c;
                if c < cost[j] as i64 {
                    cost[j] = c as u32;
                    back[j] = i as u32;
                    let hj = h(j);
                    heap.push(std::cmp::Reverse((c + hj, hj, j)));
                }
            };
            self.next(i, who, &mut go);
            for (j, k) in self.ends_of(i, who) {
                let l = &self.links[k];
                // по лестнице лезут втрое медленнее
                let d = l.low.dist(l.high) * 5 / CELL + 2;
                go(j, d.max(h(i) - h(j)) * if l.ladder { 3 } else { 1 });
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
        // точки: середины клеток, у хода — его концы
        let link = |i: usize, j: usize| {
            (i >= nn) != (j >= nn)
                && self
                    .ends
                    .get(&i)
                    .is_some_and(|v| v.iter().any(|e| e.0 == j))
        };
        let pts: Vec<Spot> = (0..cells.len())
            .map(|k| {
                let c = cells[k];
                let hop = |a: usize, b: usize| {
                    let l = self.ends[&a]
                        .iter()
                        .find(|e| e.0 == b)
                        .map(|e| self.links[e.1]);
                    l.map(|l| if c >= nn { l.high } else { l.low })
                };
                let at = if k + 1 < cells.len() && link(c, cells[k + 1]) {
                    hop(c, cells[k + 1])
                } else if k > 0 && link(cells[k - 1], c) {
                    hop(cells[k - 1], c)
                } else {
                    None
                };
                let end = k + 1 == cells.len();
                (at.unwrap_or(if end { b.0 } else { self.mid(c) }), c >= nn)
            })
            .collect();
        let hops: Vec<bool> = (0..pts.len())
            .map(|k| {
                k + 1 < pts.len() && pts[k].1 != pts[k + 1].1 || k > 0 && pts[k].1 != pts[k - 1].1
            })
            .collect();
        // спрямить: от точки — к самой дальней видимой того же слоя, концы ходов — на месте
        let mut out: Vec<Spot> = Vec::new();
        let (mut from, mut k) = (a, 0);
        while k < pts.len() {
            let mut far = k;
            while !hops[far]
                && far + 1 < pts.len()
                && from.1 == pts[far + 1].1
                && self.clear(from.0, pts[far + 1].0, from.1, who)
            {
                far += 1;
            }
            out.push(pts[far]);
            from = pts[far];
            k = far + 1;
        }
        // последняя точка — сама цель, даже если путь кончился ходом
        if out.last().is_some_and(|l| l.0 != b.0) {
            out.push(b);
        }
        out
    }

    /// Связные области обоих слоёв (на земле 4 соседа: наискось мимо угла не ходят). Крохотные — дворы внутри
    /// домов — не в счёт.
    fn zones(&self, who: Pass) -> Vec<u16> {
        let nn = self.cell.len();
        let mut zone = vec![0u16; 2 * nn];
        let mut next = 1;
        let mut stack = Vec::new();
        for s in 0..2 * nn {
            if zone[s] != 0 || !self.node_ok(s, who) {
                continue;
            }
            let mut all = vec![s];
            zone[s] = next;
            stack.push(s);
            while let Some(i) = stack.pop() {
                let mut go = |j: usize| {
                    if zone[j] == 0 {
                        zone[j] = next;
                        stack.push(j);
                        all.push(j);
                    }
                };
                self.next(i, who, |j, c| {
                    if c == 5 || i >= nn {
                        go(j);
                    }
                });
                for (j, _) in self.ends_of(i, who) {
                    go(j);
                }
            }
            if all.len() < 40 && all.iter().all(|&i| i < nn) {
                all.into_iter().for_each(|i| zone[i] = 0);
            } else {
                next += 1;
            }
        }
        zone
    }
}

/// Места бойцов на куске, шаг 16 px: стена — вдоль и поперёк, башня — круг.
fn stands(p: &Piece) -> Vec<P> {
    let mut v = Vec::new();
    let o = p.out();
    if o == P::default() || matches!(p.kind, PieceKind::Corner) {
        for y in -3..=3 {
            for x in -3..=3 {
                if x * x + y * y <= 12 {
                    v.push(p.pos + P::px(x * DECK_STEP, y * DECK_STEP));
                }
            }
        }
        return v;
    }
    let half = match p.kind {
        PieceKind::Gate => 120,
        PieceKind::SmallGate | PieceKind::Platform => 72,
        // наклонный кусок длиннее: 48·√2
        _ if p.side & 0xaa != 0 => 34,
        _ => 24,
    };
    let r = o.right();
    let mut a = -half + DECK_STEP / 2;
    while a < half {
        for b in [-DECK_STEP, 0, DECK_STEP] {
            v.push(p.pos + r.along(a * PX) + o.along(b * PX));
        }
        a += DECK_STEP;
    }
    v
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
        // наклонная стена касается соседей углом — закрыть стык: по настилу идут подряд
        if s.x != 0 && s.y != 0 {
            for k in [-1, 1] {
                block(P::new(p.pos.x + s.x * k / 2, p.pos.y + s.y * k / 2), 16);
            }
        }
    }
    for p in c.pieces.iter().filter(|p| p.is_gate()) {
        carve(cell, n, p.pos, p.out(), 24 * PX, GATE);
    }
}

/// Проход сквозь стену: полоса `half` в обе стороны от оси `out`; вернёт пробитые клетки.
fn carve(cell: &mut [u8], n: i64, pos: P, out: P, half: i64, what: u8) -> Vec<usize> {
    let r = 5;
    let mut hit = Vec::new();
    let (cx, cy) = (pos.x / CELL, pos.y / CELL);
    for y in (cy - r).max(0)..=(cy + r).min(n - 1) {
        for x in (cx - r).max(0)..=(cx + r).min(n - 1) {
            let d = P::new(x * CELL + CELL / 2, y * CELL + CELL / 2) - pos;
            let i = (y * n + x) as usize;
            if (d.dot(out.right()) / DIR).abs() <= half + 16 * PX
                && (d.dot(out) / DIR).abs() <= 110 * PX
                && matches!(cell[i], WALL | GATE)
            {
                cell[i] = what;
                hit.push(i);
            }
        }
    }
    hit
}

/// Клетки внутри кольца: заливка от центра, дома не мешают.
fn flood(cell: &[u8], n: i64, from: P) -> Vec<bool> {
    let mut inner = vec![false; cell.len()];
    let wall = |i: usize| matches!(cell[i], WALL | GATE);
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
