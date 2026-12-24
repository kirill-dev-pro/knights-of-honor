//! Граф карты для армий (Q14): точки стоянки у замков, переходы между соседними провинциями (суша,
//! переправа через большую реку, горы), побережья и местность провинций.
//!
//! Граф строит Bevy-слой (`game::army_map`) из политкарты (соседство `PoliticalMap::adjacency`) и сеток
//! `.dt` (реки `wrivers`, скальные текстуры `textures`, берега `wshores`, деревья `wtrees`) и ставит в
//! `SimWorld::army_map` (не сохраняется: это данные карты, не состояние). Без графа армии стоят — тесты
//! собирают маленький граф сами ([`ArmyMap::from_points`]).

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::sync::Arc;

use super::army::{MPX, Terrain};
use crate::data::politmap::ProvinceId;

/// Как армия переходит в соседнюю провинцию.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum LinkKind {
    #[default]
    Land,
    /// Большая река между замками: враг на том берегу — бой на переправе (River Cross).
    River,
    /// Горы: непроходимо (отчёт §«Армия»).
    Mountain,
    /// Морем (на корабле, `Board Ship`).
    Sea,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Link {
    pub to: ProvinceId,
    pub kind: LinkKind,
}

/// Морская соседка (`x:6694b0`): провинция того же моря, замки не дальше [`SEA_NEAR_PX`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeaLink {
    pub to: ProvinceId,
    /// Цена перехода: длина пути по воде / [`SEA_COST_PX`] + 1 (переход по суше — 1).
    pub cost: u8,
}

/// Дальше этого (по прямой между замками, мировые px) провинции морем не соседи (`x:6684d0`).
pub const SEA_NEAR_PX: i64 = 5120;
/// Морской путь этой длины стоит как переход в соседнюю провинцию (`x:66b4e0`).
pub const SEA_COST_PX: i64 = 1000;

/// Отношение провинций ([`ArmyMap::relation`]): соседи по суше.
pub const REL_LAND: u8 = 1;
/// Соседи морем, путь короче 2000 px.
pub const REL_SEA: u8 = 2;
/// Через одну по суше.
pub const REL_LAND2: u8 = 4;
/// Через одну, хотя бы раз морем.
pub const REL_SEA2: u8 = 8;
/// Соседи морем, путь 2000…4999 px.
pub const REL_SEA_FAR: u8 = 0x10;

/// Граф. Индексы векторов = id провинции (0 — пусто).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ArmyMap {
    /// Точка стоянки армии у замка, мировые px × [`MPX`].
    pub camp: Vec<Option<[i64; 2]>>,
    pub links: Vec<Vec<Link>>,
    /// Провинция у моря (есть береговые клетки): можно садиться на корабль и высаживаться.
    pub coastal: Vec<bool>,
    /// Рейд прибрежной провинции: вода у берега, где стоят её корабли, мировые px × [`MPX`] (Q30).
    pub berth: Vec<Option<[i64; 2]>>,
    /// Причал: земля провинции у рейда, где садятся на корабль и сходят на берег, мировые px × [`MPX`] (Q32).
    pub quay: Vec<Option<[i64; 2]>>,
    pub terrain: Vec<Terrain>,
    /// Сетка путей: армии идут по земле к любой точке; `None` — только от замка к замку.
    pub nav: Option<super::army_nav::NavGrid>,
    /// Сетка моря для кораблей (Q32); `None` — корабли идут по прямой.
    pub water: Option<super::army_nav::NavGrid>,
    /// Морские соседки провинций (Q32).
    pub seas: Vec<Vec<SeaLink>>,
    /// Матрица отношений провинций, считает [`Self::finish`].
    rel: Vec<u8>,
}

impl ArmyMap {
    /// Граф из соседства и точек стоянки (мировые px): все переходы — по суше.
    pub fn from_points(adjacency: &[Vec<ProvinceId>], camp_px: &[Option<[i64; 2]>]) -> Self {
        let n = adjacency.len().max(camp_px.len());
        let mut links = vec![Vec::new(); n];
        for (p, nb) in adjacency.iter().enumerate() {
            for &q in nb {
                links[p].push(Link {
                    to: q,
                    kind: LinkKind::Land,
                });
            }
        }
        let mut camp = vec![None; n];
        for (i, c) in camp_px.iter().enumerate() {
            camp[i] = c.map(|[x, y]| [x * MPX, y * MPX]);
        }
        Self {
            camp,
            links,
            coastal: vec![false; n],
            berth: vec![None; n],
            quay: vec![None; n],
            terrain: vec![Terrain::Plain; n],
            nav: None,
            water: None,
            seas: vec![Vec::new(); n],
            rel: Vec::new(),
        }
    }

    /// Морские соседки (`x:6694b0`, `x:6684d0`): замки не дальше [`SEA_NEAR_PX`], путь — между точками берегов,
    /// ближайшими к середине между замками (`x:667e20`: наименьшая сумма квадратов расстояний до обоих).
    /// `castles` — замки, `shores` — вода у берега каждой провинции, мировые px. Берег — того моря, где рейд: у
    /// провинций Суэца и Леванта берега двух морей, а корабли стоят в одном.
    pub fn link_seas(&mut self, castles: &[Option<[i64; 2]>], shores: &[Vec<[i64; 2]>]) {
        let Some(water) = &self.water else { return };
        let blocks = super::army_nav::SeaBlocks::new(water);
        let mut near: Vec<Vec<[i64; 2]>> = vec![Vec::new(); shores.len()];
        for (p, s) in shores.iter().enumerate() {
            let home = self
                .berth
                .get(p)
                .copied()
                .flatten()
                .and_then(|b| blocks.basin(b));
            if home.is_some() {
                let same = |v: &&[i64; 2]| blocks.basin(v.map(|x| x * MPX)) == home;
                near[p] = s.iter().filter(same).copied().collect();
            }
        }
        let shores = &near;
        let ports: Vec<(usize, [i64; 2])> = (0..self.berth.len())
            .filter(|&p| self.berth[p].is_some() && !shores[p].is_empty())
            .filter_map(|p| Some((p, castles[p]?)))
            .collect();
        let d2 = |a: [i64; 2], b: [i64; 2]| sq(a[0] - b[0]) + sq(a[1] - b[1]);
        self.seas = vec![Vec::new(); self.links.len()];
        for (i, &(a, ca)) in ports.iter().enumerate() {
            for &(b, cb) in &ports[i + 1..] {
                if d2(ca, cb) > sq(SEA_NEAR_PX) {
                    continue;
                }
                let mid = [(ca[0] + cb[0]) / 2, (ca[1] + cb[1]) / 2];
                let [from, to] = [a, b].map(|p| {
                    let at = shores[p].iter().min_by_key(|&&s| d2(s, mid)).unwrap();
                    at.map(|v| v * MPX)
                });
                let Some(px) = blocks.sail_px(from, to) else {
                    continue;
                };
                let cost = (px / SEA_COST_PX + 1).min(254) as u8;
                self.seas[a].push(SeaLink {
                    to: b as ProvinceId,
                    cost,
                });
                self.seas[b].push(SeaLink {
                    to: a as ProvinceId,
                    cost,
                });
            }
        }
    }

    /// Матрица отношений провинций — Флойд — Уоршелл `x:66b4e0` + `x:66b710`: переход по суше стоит 1,
    /// морем — [`SeaLink::cost`]; «через одну» — только если так дешевле, чем напрямую.
    pub(super) fn finish(&mut self) {
        let n = self.links.len();
        let mut cost = vec![u8::MAX; n * n];
        self.rel = vec![0; n * n];
        for p in 0..n {
            cost[p * n + p] = 0;
            for l in &self.links[p] {
                let i = p * n + l.to as usize;
                cost[i] = 1;
                self.rel[i] = if l.kind == LinkKind::Sea {
                    REL_SEA
                } else {
                    REL_LAND
                };
            }
            for l in self.seas.get(p).into_iter().flatten() {
                let i = p * n + l.to as usize;
                if l.cost < cost[i] {
                    cost[i] = l.cost;
                    self.rel[i] = match l.cost {
                        ..3 => REL_SEA,
                        3..=5 => REL_SEA_FAR,
                        _ => 0,
                    };
                }
            }
        }
        for k in 0..n {
            let row: Vec<(u8, u8)> = (0..n)
                .map(|j| (cost[k * n + j], self.rel[k * n + j]))
                .collect();
            for i in 0..n {
                let (ci, ri) = (cost[i * n + k], self.rel[i * n + k]);
                if ci == u8::MAX || i == k {
                    continue;
                }
                for (j, &(ck, rk)) in row.iter().enumerate() {
                    let c = ci.saturating_add(ck);
                    if c < cost[i * n + j] {
                        cost[i * n + j] = c;
                        self.rel[i * n + j] = match ((ri | rk) & !(REL_LAND | REL_SEA), ri, rk) {
                            (0, REL_LAND, REL_LAND) => REL_LAND2,
                            (0, 1.., 1..) => REL_SEA2,
                            _ => 0,
                        };
                    }
                }
            }
        }
    }

    /// Как провинции относятся друг к другу (`x:66ee40`): один из `REL_*` или 0 — далеко.
    pub fn relation(&self, a: ProvinceId, b: ProvinceId) -> u8 {
        let i = a as usize * self.links.len() + b as usize;
        self.rel.get(i).copied().unwrap_or(0)
    }

    /// Дороги из `from` по суше и морю (Q32, маршрут ИИ `x:66eda0`): дешевле — по ценам [`Self::finish`],
    /// при равных — короче. Сесть на корабль можно там, где `embark(p)`, а `afloat` — армия уже на воде у
    /// `from`.
    pub fn routes(
        &self,
        from: ProvinceId,
        afloat: bool,
        passable: &dyn Fn(ProvinceId) -> bool,
        embark: &dyn Fn(ProvinceId) -> bool,
    ) -> Routes {
        let n = self.links.len();
        let mut r = Routes {
            from,
            cost: vec![None; n],
            prev: vec![None; n],
        };
        if from as usize >= n {
            return r;
        }
        let mut open: Vec<Option<bool>> = vec![None; n];
        let mut heap = BinaryHeap::new();
        r.cost[from as usize] = Some((0, 0));
        heap.push(Reverse(((0u32, 0i64), from)));
        while let Some(Reverse((c, p))) = heap.pop() {
            if r.cost[p as usize] != Some(c) {
                continue;
            }
            let land = (self.links[p as usize].iter())
                .filter(|l| !matches!(l.kind, LinkKind::Mountain | LinkKind::Sea))
                .map(|l| (l.to, l.kind, 1));
            let ship = !self.seas[p as usize].is_empty() && (afloat && p == from || embark(p));
            let sea = (self.seas[p as usize].iter())
                .filter(|_| ship)
                .map(|l| (l.to, LinkKind::Sea, l.cost as u32));
            for (q, kind, step) in land.chain(sea) {
                let i = q as usize;
                let nc = (c.0 + step, c.1 + self.dist(p, q));
                if r.cost[i].is_some_and(|x| x <= nc)
                    || !*open[i].get_or_insert_with(|| passable(q))
                {
                    continue;
                }
                r.cost[i] = Some(nc);
                r.prev[i] = Some((p, kind));
                heap.push(Reverse((nc, q)));
            }
        }
        r
    }

    pub fn is_empty(&self) -> bool {
        self.camp.iter().all(Option::is_none)
    }

    pub fn camp_of(&self, p: ProvinceId) -> Option<[i64; 2]> {
        self.camp.get(p as usize).copied().flatten()
    }

    /// Где стоят корабли провинции: рейд, а без него — точка стоянки армий.
    pub fn berth_of(&self, p: ProvinceId) -> Option<[i64; 2]> {
        (self.berth.get(p as usize).copied().flatten()).or_else(|| self.camp_of(p))
    }

    /// Где садятся и сходят: причал, а без него — точка стоянки армий.
    pub fn quay_of(&self, p: ProvinceId) -> Option<[i64; 2]> {
        (self.quay.get(p as usize).copied().flatten()).or_else(|| self.camp_of(p))
    }

    /// Причалы — по рейдам и сетке путей.
    pub fn find_quays(&mut self) {
        let Some(nav) = &self.nav else { return };
        for p in 0..self.quay.len() {
            if let (Some(b), Some(c)) = (self.berth[p], self.camp[p]) {
                self.quay[p] = nav.shore(p as ProvinceId, b, c);
            }
        }
    }

    pub fn is_coastal(&self, p: ProvinceId) -> bool {
        self.coastal.get(p as usize).copied().unwrap_or(false)
    }

    /// Ближайшая к точке вода не дальше `px`: центр клетки моря. Без сетки моря — рейд прибрежной провинции.
    pub fn water_near(&self, at: [i64; 2], p: ProvinceId, px: i64) -> Option<[i64; 2]> {
        match &self.water {
            Some(w) => w.nearest_open(at, px * MPX),
            None => self.is_coastal(p).then(|| self.berth_of(p)).flatten(),
        }
    }

    pub fn terrain_of(&self, p: ProvinceId) -> Terrain {
        self.terrain.get(p as usize).copied().unwrap_or_default()
    }

    pub fn link(&self, a: ProvinceId, b: ProvinceId) -> Option<LinkKind> {
        self.links
            .get(a as usize)?
            .iter()
            .find(|l| l.to == b)
            .map(|l| l.kind)
    }

    /// Поставить тип перехода в обе стороны.
    pub fn set_link(&mut self, a: ProvinceId, b: ProvinceId, kind: LinkKind) {
        for (x, y) in [(a, b), (b, a)] {
            if let Some(l) = self
                .links
                .get_mut(x as usize)
                .and_then(|v| v.iter_mut().find(|l| l.to == y))
            {
                l.kind = kind;
            }
        }
    }

    fn dist(&self, a: ProvinceId, b: ProvinceId) -> i64 {
        match (self.camp_of(a), self.camp_of(b)) {
            (Some(p), Some(q)) => isqrt(sq(p[0] - q[0]) + sq(p[1] - q[1])) / MPX + 1,
            _ => 1_000_000,
        }
    }

    /// Кратчайший путь по суше (Дейкстра по расстоянию между замками) без начальной провинции.
    /// Горы непроходимы; `passable(p)` — можно ли входить в провинцию (война, свои, вассалы).
    pub fn land_path(
        &self,
        from: ProvinceId,
        to: ProvinceId,
        passable: &dyn Fn(ProvinceId) -> bool,
    ) -> Option<Vec<(ProvinceId, LinkKind)>> {
        if from == to {
            return Some(Vec::new());
        }
        let n = self.links.len();
        if from as usize >= n || to as usize >= n {
            return None;
        }
        let mut best = vec![i64::MAX; n];
        let mut prev: Vec<Option<(ProvinceId, LinkKind)>> = vec![None; n];
        let mut heap = BinaryHeap::new();
        best[from as usize] = 0;
        heap.push(Reverse((0i64, from)));
        while let Some(Reverse((d, p))) = heap.pop() {
            if d > best[p as usize] {
                continue;
            }
            if p == to {
                break;
            }
            for l in &self.links[p as usize] {
                if matches!(l.kind, LinkKind::Mountain | LinkKind::Sea) {
                    continue;
                }
                if l.to != to && !passable(l.to) {
                    continue;
                }
                if l.to == to && !passable(to) {
                    continue;
                }
                let nd = d + self.dist(p, l.to);
                let i = l.to as usize;
                if nd < best[i] {
                    best[i] = nd;
                    prev[i] = Some((p, l.kind));
                    heap.push(Reverse((nd, l.to)));
                }
            }
        }
        prev[to as usize]?;
        let mut out = Vec::new();
        let mut cur = to;
        while cur != from {
            let (p, kind) = prev[cur as usize]?;
            out.push((cur, kind));
            cur = p;
        }
        out.reverse();
        Some(out)
    }
}

/// Дороги из одной провинции во все ([`ArmyMap::routes`]).
#[derive(Debug, Clone)]
pub struct Routes {
    from: ProvinceId,
    /// (цена, длина в px).
    cost: Vec<Option<(u32, i64)>>,
    prev: Vec<Option<(ProvinceId, LinkKind)>>,
}

impl Routes {
    pub fn cost(&self, to: ProvinceId) -> Option<u32> {
        self.cost.get(to as usize).copied().flatten().map(|c| c.0)
    }

    /// Провинции по пути и как в них входят, без начальной.
    pub fn to(&self, to: ProvinceId) -> Option<Vec<(ProvinceId, LinkKind)>> {
        self.cost(to)?;
        let mut out = Vec::new();
        let mut cur = to;
        while cur != self.from {
            let (p, kind) = self.prev[cur as usize]?;
            out.push((cur, kind));
            cur = p;
        }
        out.reverse();
        Some(out)
    }
}

/// Граф в мире: `Arc` — один на все копии мира; не сохраняется и в сравнении миров не участвует
/// (это данные карты, а не состояние кампании).
#[derive(Debug, Clone, Default)]
pub struct MapRef(pub Arc<ArmyMap>);

impl PartialEq for MapRef {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for MapRef {}

pub fn sq(x: i64) -> i64 {
    x.saturating_mul(x)
}

/// Целый квадратный корень (Ньютон).
pub fn isqrt(n: i64) -> i64 {
    if n <= 0 {
        return 0;
    }
    let mut x = (n as f64).sqrt() as i64;
    while x > 0 && x.saturating_mul(x) > n {
        x -= 1;
    }
    while (x + 1).saturating_mul(x + 1) <= n {
        x += 1;
    }
    x
}

/// Расстояние в мировых px × MPX.
pub fn dist_mpx(a: [i64; 2], b: [i64; 2]) -> i64 {
    // делим до квадрата, чтобы не переполнить: точность до 1/16 px нам хватает
    let dx = (a[0] - b[0]) / 16;
    let dy = (a[1] - b[1]) / 16;
    isqrt(sq(dx) + sq(dy)) * 16
}
