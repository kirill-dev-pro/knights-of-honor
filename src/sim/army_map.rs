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
    pub terrain: Vec<Terrain>,
    /// Сетка путей: армии идут по земле к любой точке; `None` — только от замка к замку.
    pub nav: Option<super::army_nav::NavGrid>,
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
            terrain: vec![Terrain::Plain; n],
            nav: None,
        }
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

    pub fn is_coastal(&self, p: ProvinceId) -> bool {
        self.coastal.get(p as usize).copied().unwrap_or(false)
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
