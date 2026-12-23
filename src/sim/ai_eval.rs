//! Оценка ИИ (Q21): ценность провинции (`personalities.in2 Realm*Mod` × шкалы правителя), сила армий и
//! замков (та же мера, что у заглушки авторасчёта Q14), угроза игрока (`player_threat_*`).

use crate::data::politmap::ProvinceId;

use super::ai::{AiDifficulty, realm_mod};
use super::army::{Army, Battle, Side, Squad};
use super::diplomacy::Personality;
use super::tables::{BonusSite, SimTables};
use super::world::SimWorld;

/// Части оценки провинции (для подсказок и тестов).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RealmValue {
    pub surface: i64,
    pub pop: i64,
    pub built: i64,
    pub res: i64,
    pub prod: i64,
    pub neighbours: i64,
    pub harbour: i64,
}

impl RealmValue {
    pub fn total(&self) -> i64 {
        self.surface + self.pop + self.built + self.res + self.prod + self.neighbours + self.harbour
    }
}

/// Сила отряда — как у заглушки авторасчёта (`stub_resolve`): бойцы × (max CTK + защита).
pub fn squad_power(t: &SimTables, s: &Squad) -> i64 {
    let d = t.army.def(s.unit);
    s.men as i64 * (d.ctk_melee.max(d.ctk_ranged) + d.defence).max(1)
}

/// Сила армии: отряды + гвардия маршала.
pub fn army_power(t: &SimTables, a: &Army) -> i64 {
    let at = &t.army;
    let g = at.def(at.guard);
    a.squads.iter().map(|s| squad_power(t, s)).sum::<i64>()
        + a.guard as i64 * (g.ctk_melee + g.defence)
}

impl SimWorld {
    /// Ценность провинции `p` для державы `k` (`EVAL_SCALES`): площадь, жители, постройки, ресурсы,
    /// производство и соседство/гавань по весам `Realm*Mod`; производство × (50 + Жадность) / 100,
    /// жители × (50 + Гуманизм) / 100, соседство × (50 + Экспансия) / 100.
    pub fn realm_value(&self, _t: &SimTables, k: usize, p: ProvinceId) -> RealmValue {
        let Some(ps) = self.province(p) else {
            return RealmValue::default();
        };
        let sc = self.diplomacy.ruler(k).scales();
        let y = &ps.output.yield_;
        let prod = (y.gold + y.food + y.workers).max(0);
        let neighbours = self.army_map().links.get(p as usize).map_or(0, |l| {
            l.iter()
                .filter(|x| self.province(x.to).and_then(|q| q.owner) == Some(k))
                .count()
        }) as i64;
        let neighbours = if self.army_map().is_empty() {
            // без графа (тесты, до карты) — соседство по смежности Q11
            self.diplomacy.adjacency.get(p as usize - 1).map_or(0, |l| {
                l.iter()
                    .filter(|&&q| self.province(q as _).and_then(|x| x.owner) == Some(k))
                    .count()
            }) as i64
        } else {
            neighbours
        };
        let harbour = self.army_map().is_coastal(p) as i64;
        RealmValue {
            surface: ps.zones.len() as i64 * realm_mod::SURFACE,
            pop: ps.town.population() * realm_mod::POP * (50 + sc.humanism) / 100,
            built: ps.town.built.len() as i64 * realm_mod::BUILT,
            res: ps.features.0.count_ones() as i64 * realm_mod::RES,
            prod: prod * realm_mod::PROD * (50 + sc.greed) / 100,
            neighbours: neighbours * realm_mod::NEIGHBOURS * (50 + sc.expansionism) / 100,
            harbour: harbour * realm_mod::HARBOUR,
        }
    }

    /// Сила замка провинции: гарнизон + стража дозорной башни × 120 (как в `stub_resolve`) + стоящие
    /// у замка армии хозяина.
    pub fn castle_power(&self, t: &SimTables, p: ProvinceId) -> i64 {
        let Some(owner) = self.province(p).and_then(|x| x.owner) else {
            return 0;
        };
        let g = self
            .armies
            .garrison(p)
            .map_or(0, |g| g.squads.iter().map(|s| squad_power(t, s)).sum());
        let armies: i64 = self
            .armies
            .in_province(p)
            .filter(|a| a.owner == Some(owner) && !a.at_sea && !a.is_marching())
            .map(|a| army_power(t, a))
            .sum();
        g + self.town_guard(t, p) * 120 + armies
    }

    /// Пустой ли замок: без гарнизона и без армий хозяина.
    pub fn castle_empty(&self, p: ProvinceId) -> bool {
        let owner = self.province(p).and_then(|x| x.owner);
        self.armies.garrison(p).is_none_or(|g| g.squads.is_empty())
            && !self
                .armies
                .in_province(p)
                .any(|a| a.owner.is_some() && a.owner == owner && !a.at_sea)
    }

    /// Угроза игрока (`player_threat_*`): доля 0…100 % между `min` и `max` провинций игрока.
    pub fn player_threat_pct(&self, d: &AiDifficulty) -> i64 {
        let Some(p) = self.player else { return 0 };
        let realms = self.kingdoms[p].provinces.len() as i64;
        let (lo, hi) = (d.player_threat_min_realms, d.player_threat_max_realms);
        if realms < lo {
            0
        } else if realms >= hi || hi <= lo {
            100
        } else {
            (realms - lo) * 100 / (hi - lo)
        }
    }

    /// Шкалы правителя `k` в отношении к `other` с поправкой на угрозу игрока: соседу игрока к игроку —
    /// Миролюбие − `player_threat_max_militarism` × доля, к прочим — + `player_threat_max_pacifism` × доля.
    pub fn ai_scales_towards(&self, d: &AiDifficulty, k: usize, other: usize) -> Personality {
        let mut sc = self.diplomacy.ruler(k).scales();
        let Some(p) = self.player else { return sc };
        if k == p || !self.neighbours(k).contains(&p) {
            return sc;
        }
        let f = self.player_threat_pct(d);
        if f == 0 {
            return sc;
        }
        if other == p {
            sc.pacifism -= d.player_threat_max_militarism * f / 100;
        } else {
            sc.pacifism += d.player_threat_max_pacifism * f / 100;
        }
        sc.pacifism = sc.pacifism.clamp(0, 100);
        sc
    }

    /// Скрытая прибавка обороны (`great_nation_defence_bonus`, %) державе `k`, если это ИИ из пятёрки сильнейших
    /// (`x:65ef00`, поле +0x324): в любом бою, где бы он ни шёл, — её отряды получают удар × 100 / (100 + %)
    /// (`x:574030`, `x:5722f0`).
    ///
    /// Место считают среди живых держав ИИ: игрок в пятёрке места не занимает, как бы силён ни был.
    pub fn great_nation_defence_bonus(&self, t: &SimTables, k: usize) -> i64 {
        if !self.is_ai(k) {
            return 0;
        }
        let r = &self.diplomacy.power.ratings;
        let of = |k: usize| r.get(k).copied().unwrap_or(0);
        let above = (0..self.kingdoms.len())
            .filter(|&o| o != k && of(o) > of(k) && self.is_ai(o))
            .count();
        if above < 5 {
            self.ai_difficulty(t).great_nation_defence_bonus
        } else {
            0
        }
    }

    /// Прибавка обороны стороны `side` боя `b`, %: удар по ней делится на `1 + %`. Один множитель на все бои —
    /// раунды карты, море и боевой вид.
    pub fn side_guard_pct(&self, t: &SimTables, b: &Battle, side: Side) -> i64 {
        let k = match side {
            // у бунтовщиков здесь держава, против которой восстали
            Side::Attacker => b.attacker_kingdom.filter(|_| {
                !b.attackers
                    .iter()
                    .any(|&id| self.armies.get(id).is_some_and(|a| a.rebel.is_some()))
            }),
            Side::Defender => b.defender_kingdom,
        };
        k.map_or(0, |k| self.great_nation_defence_bonus(t, k))
    }

    /// Ценность постройки для мирного развития: выход за такт по всем местам (золото × (50 + Жадность)/50)
    /// на 1000 золота цены (`AI_BUILD_SCORE`).
    pub(crate) fn building_score(t: &SimTables, b: usize, sc: &Personality) -> i64 {
        let def = &t.buildings[b];
        let mut v = 0;
        for site in BonusSite::ALL {
            let y = def.bonus_at(site);
            v += y.gold * (50 + sc.greed) / 50 + y.food + y.workers + y.piety + y.books;
        }
        v += def.happiness.max(0) * 2 + def.food_storage / 100;
        if def.produces.is_some() {
            v += 3;
        }
        v * 1000 / def.cost_gold.max(100)
    }
}
