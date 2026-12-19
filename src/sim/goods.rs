//! Товары, заморские товары, торговые пути и преимущества.
//!
//! * Товары — флажки «есть / нет» на всё королевство: хватает одной производящей постройки, торговца,
//!   который ввозит товар партнёра, или адмиралтейства с импортом. Постройки товары не потребляют;
//!   исключение — лошади для найма конницы (`units_needing_horses`).
//! * Заморский товар (1.05): 3000 золота при заказе, приходит через 30 с игрового времени, один товар на
//!   адмиралтейство (или его улучшение — береговую охрану). Содержание: по брифу **100 за товар за такт**
//!   (`UpkeepExotic`); в 1.05 появились ключи `ExoticUpkeep1…7Plus` = 10/30/50/150/300/500/1000 —
//!   вероятно, новая лестница за N товаров (Readme: другие числа). Модель выбирается в конфиге, флаг
//!   `EXOTIC_UPKEEP` (Q23b). Талант «Экономика» снижает содержание на 10/20/30 %.
//! * Торговый путь (1.05, Readme + `econst`): доход купца у партнёра =
//!   (`GoldBase` 10 + `GoldPerTownLevel` 1 × средний уровень городов партнёра + `GoldPerMarket` 5 × рынки +
//!   `GoldPerMerchants` 30 × гильдии) × (100 % + `TraderBonusPerLevel` 10 % × уровень купца); ×2 со
//!   «Шёлковым путём». Товары в формуле больше не участвуют. Порядок округления — флаг `TRADE_FORMULA`.

use super::court::KnightId;
use super::tables::{Advantage, AdvantageSet, BuildingId, GoodId, GoodSet, SimTables};
use super::world::{SimEvent, SimWorld};
use crate::data::politmap::ProvinceId;

/// Режим торговца: возит золото или ввозит один товар партнёра (не то и другое сразу).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TradeMode {
    Gold,
    Import(GoodId),
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TradeRoute {
    /// Индекс государства-партнёра.
    pub partner: usize,
    pub merchant: KnightId,
    pub mode: TradeMode,
}

/// Заказ заморского товара через адмиралтейство провинции.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ExoticImport {
    pub good: GoodId,
    pub province: u16,
    /// Сколько игровых мс до прихода первой партии (0 — товар есть).
    pub remaining_ms: u64,
    /// Q8: игровое время прихода (`clock.game_ms` заказа + `import_time_ms`). Товар приходит ровно через
    /// 30 с ([`SimWorld::settle_imports`] — каждый кадр), а не на такте после них; такт пересчитывает
    /// `remaining_ms` от него же. 0 — сохранения до Q8: счёт по тактам, как в Q5.
    #[serde(default)]
    pub due_ms: u64,
}

impl ExoticImport {
    pub fn active(&self) -> bool {
        self.remaining_ms == 0
    }
}

/// Модель содержания заморских товаров.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum ExoticUpkeepModel {
    /// `UpkeepExotic` × число товаров (бриф Q5, разбор).
    #[default]
    PerGood,
    /// `ExoticUpkeepN` — суммарно за N товаров (новые ключи 1.05).
    Ladder,
}

/// Содержание `n` активных заморских товаров за такт, со скидкой таланта короля.
pub fn exotic_upkeep(t: &SimTables, n: usize, model: ExoticUpkeepModel, economy_stars: u8) -> i64 {
    if n == 0 {
        return 0;
    }
    let base = match model {
        ExoticUpkeepModel::PerGood => t.econ.upkeep_exotic * n as i64,
        ExoticUpkeepModel::Ladder => t.econ.exotic_upkeep_ladder[n.min(7) - 1],
    };
    base * (100 - t.king_economy.import_discount(economy_stars)) / 100
}

/// Что о партнёре нужно формуле торговли.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PartnerStats {
    pub towns: i64,
    pub town_levels_sum: i64,
    pub markets: i64,
    pub guilds: i64,
}

/// Доход одного торгового пути за такт (формула-кандидат 1.05, флаг `TRADE_FORMULA`).
pub fn trade_income(t: &SimTables, p: PartnerStats, merchant_level: u8, silk_route: bool) -> i64 {
    let e = &t.econ;
    let avg_level_part = if p.towns > 0 {
        e.gold_per_town_level * p.town_levels_sum / p.towns
    } else {
        0
    };
    let potential = e.gold_base
        + avg_level_part
        + e.gold_per_market * p.markets
        + e.gold_per_merchants * p.guilds;
    let mut income = potential * (100 + e.trader_bonus_per_level * merchant_level as i64) / 100;
    if silk_route {
        let pct = t
            .advantage(Advantage::SilkRoute)
            .params
            .first()
            .copied()
            .unwrap_or(200);
        income = income * pct / 100;
    }
    income
}

/// Преимущества, которые даёт набор товаров.
pub fn advantages_for(t: &SimTables, goods: GoodSet) -> AdvantageSet {
    let mut set = AdvantageSet::default();
    for a in &t.advantages {
        if goods.contains_all(a.requires) {
            set.insert(a.kind);
        }
    }
    set
}

/// Можно ли нанимать конницу (нужен товар «Лошади»).
pub fn can_recruit_cavalry(t: &SimTables, goods: GoodSet) -> bool {
    t.good("horses").is_some_and(|h| goods.has(h))
}

// ---------------------------------------------------------------------------------------------
// Q8: эффекты преимуществ, источники товаров, жизнь заморского ввоза
// ---------------------------------------------------------------------------------------------

/// Числа действующих преимуществ державы — одна точка чтения для окон и будущих потребителей
/// (бой Q15, шпионы Q13, осада Q17). Нейтральные значения: множители 100 %, прибавки 0.
///
/// Экономику уже двигает ядро Q5 (`economy::province_output`, `SimWorld::refresh`, `trade_income`) —
/// тест `advantage_effects_match_core` сверяет, что числа здесь и там одни. Три эффекта ждут своих
/// систем: мораль (`ADV_MORALE`, Q15), шансы шпионов (`ADV_SPIES`, Q13), время осады (`ADV_SIEGE`, Q17).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdvantageEffects {
    /// «Великое завоевание»: +3 к морали всех отрядов (шкала 0–10; подсказка пишет «+3»).
    pub army_morale: i64,
    /// «Тайный орден»: +10 % к шансу успеха тайных операций.
    pub spy_success_pct: i64,
    /// «Великолепный собор»: бонусы собора и Великой мечети, %.
    pub cathedral_pct: i64,
    /// «Шёлковый путь»: доход торговых путей, %.
    pub trade_pct: i64,
    /// «Эпоха открытий»: +5 золота с каждой прибрежной деревни.
    pub coastal_gold: i64,
    /// «Просвещение»: бонусы университета, %.
    pub university_pct: i64,
    /// «Крепость»: время осады обороняющегося города, %.
    pub siege_time_pct: i64,
    /// «Севооборот»: +1 еды с каждой фермы…
    pub farm_food: i64,
    /// …и +100 к складу (`CROP_ROTATION_STORAGE`).
    pub food_storage: i64,
    /// «Урбанизация»: максимум населения, %.
    pub max_pop_pct: i64,
    /// «Празднества»: +2 к настроению с таверной…
    pub inn_happiness: i64,
    /// …и +5 с гостиницей.
    pub hostel_happiness: i64,
}

impl Default for AdvantageEffects {
    fn default() -> Self {
        Self {
            army_morale: 0,
            spy_success_pct: 0,
            cathedral_pct: 100,
            trade_pct: 100,
            coastal_gold: 0,
            university_pct: 100,
            siege_time_pct: 100,
            farm_food: 0,
            food_storage: 0,
            max_pop_pct: 100,
            inn_happiness: 0,
            hostel_happiness: 0,
        }
    }
}

/// Эффекты набора преимуществ по `params` из `advantages.json` (запасные числа — из файла 1.05).
pub fn advantage_effects(t: &SimTables, set: AdvantageSet) -> AdvantageEffects {
    let p = |a: Advantage, i: usize, default: i64| -> i64 {
        t.advantage(a).params.get(i).copied().unwrap_or(default)
    };
    let mut e = AdvantageEffects::default();
    for a in Advantage::ALL {
        if !set.has(a) {
            continue;
        }
        match a {
            Advantage::GloriousConquest => e.army_morale = p(a, 0, 3),
            Advantage::SecretOrder => e.spy_success_pct = p(a, 0, 10),
            Advantage::GreatCathedral => e.cathedral_pct = p(a, 0, 200),
            Advantage::SilkRoute => e.trade_pct = p(a, 0, 200),
            Advantage::AgeOfDiscoveries => e.coastal_gold = p(a, 0, 5),
            Advantage::AgeOfEnlightenment => e.university_pct = p(a, 0, 200),
            Advantage::GreatFortress => e.siege_time_pct = p(a, 0, 130),
            Advantage::CropRotation => {
                e.farm_food = p(a, 0, 1);
                e.food_storage = p(a, 1, 100);
            }
            Advantage::Urbanization => e.max_pop_pct = p(a, 0, 130),
            Advantage::SpringFestival => {
                e.inn_happiness = p(a, 0, 2);
                e.hostel_happiness = p(a, 1, 5);
            }
        }
    }
    e
}

/// Откуда у державы товар (подсказка «кто производит» в окне преимуществ).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoodSource {
    /// Своя постройка-производитель в провинции.
    Built {
        province: ProvinceId,
        building: BuildingId,
    },
    /// Торговец ввозит товар партнёра по торговому соглашению.
    Route { partner: usize },
    /// Заморский ввоз через адмиралтейство провинции (`arrived` — первая партия пришла).
    Import { province: ProvinceId, arrived: bool },
}

impl SimWorld {
    /// Эффекты действующих преимуществ державы `k`.
    pub fn advantage_effects(&self, t: &SimTables, k: usize) -> AdvantageEffects {
        advantage_effects(t, self.kingdoms[k].advantages)
    }

    /// Все источники товара `g` у державы `k`: постройки по провинциям, пути, заморский ввоз (в пути — тоже).
    pub fn good_sources(&self, t: &SimTables, k: usize, g: GoodId) -> Vec<GoodSource> {
        let mut out = Vec::new();
        let Some(def) = t.goods.get(g as usize) else {
            return out;
        };
        for p in self.provinces.iter().filter(|p| p.owner == Some(k)) {
            for &b in &p.town.built {
                if def.produced_by.contains(&b) {
                    out.push(GoodSource::Built {
                        province: p.id,
                        building: b,
                    });
                }
            }
        }
        for r in &self.kingdoms[k].routes {
            if r.mode == TradeMode::Import(g)
                && self
                    .trade_agreements
                    .contains(&(k.min(r.partner), k.max(r.partner)))
                && self.provinces.iter().any(|p| {
                    p.owner == Some(r.partner)
                        && p.town.built.iter().any(|b| def.produced_by.contains(b))
                })
            {
                out.push(GoodSource::Route { partner: r.partner });
            }
        }
        for i in self.kingdoms[k].imports.iter().filter(|i| i.good == g) {
            out.push(GoodSource::Import {
                province: i.province as ProvinceId,
                arrived: i.active(),
            });
        }
        out
    }

    /// Есть ли в провинции адмиралтейство или его улучшение — береговая охрана (Q8: в Q5 после улучшения
    /// ввоз был невозможен — `upgrade` заменяет постройку в слоте).
    pub fn has_admiralty(&self, t: &SimTables, id: ProvinceId) -> bool {
        let Some(adm) = t.building("admiralty") else {
            return false;
        };
        self.province(id)
            .is_some_and(|p| p.town.has_or_upgrade(t, adm))
    }

    /// Ввоз через адмиралтейство провинции (одно адмиралтейство — один товар).
    pub fn import_at(&self, k: usize, id: ProvinceId) -> Option<&ExoticImport> {
        self.kingdoms
            .get(k)?
            .imports
            .iter()
            .find(|i| i.province as ProvinceId == id)
    }

    /// Сколько ввоза прошло: (прошло мс, всего мс) по часам игры — полоса в ячейке импорта.
    pub fn import_progress(&self, t: &SimTables, i: &ExoticImport) -> (u64, u64) {
        let total = t
            .goods
            .get(i.good as usize)
            .map_or(0, |g| g.import_ms)
            .max(1);
        if i.active() {
            return (total, total);
        }
        let left = if i.due_ms > 0 {
            i.due_ms.saturating_sub(self.clock.game_ms)
        } else {
            i.remaining_ms
        };
        (total.saturating_sub(left.min(total)), total)
    }

    /// Каждый кадр (после тактов): товары, чей срок по часам игры вышел, приходят сразу, не дожидаясь
    /// такта. Возвращает `true`, если что-то пришло (мир пересчитан, события `ImportArrived` в очереди).
    pub fn settle_imports(&mut self, t: &SimTables) -> bool {
        let now = self.clock.game_ms;
        let mut arrived = false;
        for (k, kd) in self.kingdoms.iter_mut().enumerate() {
            for i in &mut kd.imports {
                if i.remaining_ms > 0 && i.due_ms > 0 && now >= i.due_ms {
                    i.remaining_ms = 0;
                    self.events.push(SimEvent::ImportArrived {
                        kingdom: k,
                        good: i.good,
                    });
                    arrived = true;
                }
            }
        }
        if arrived {
            self.refresh(t);
        }
        arrived
    }

    /// Начало `refresh`: ввоз живёт, пока провинция с адмиралтейством (или береговой охраной) принадлежит
    /// державе — потеря провинции сразу снимает товар и преимущества (руководство EN, с. 46 и 48; флаг
    /// `EXOTIC_LOST_WITH_PROVINCE`: в Q5 ввоз переживал завоевание).
    pub(super) fn prune_imports(&mut self, t: &SimTables) {
        for k in 0..self.kingdoms.len() {
            if self.kingdoms[k].imports.is_empty() {
                continue;
            }
            let imports = std::mem::take(&mut self.kingdoms[k].imports);
            let (keep, lost): (Vec<_>, Vec<_>) = imports.into_iter().partition(|i| {
                let id = i.province as ProvinceId;
                self.province(id).is_some_and(|p| p.owner == Some(k)) && self.has_admiralty(t, id)
            });
            self.kingdoms[k].imports = keep;
            for i in lost {
                self.events.push(SimEvent::ImportLost {
                    kingdom: k,
                    good: i.good,
                    province: i.province as ProvinceId,
                });
            }
        }
    }

    /// Конец пересчёта товаров державы: события о полученных и утраченных преимуществах и о малой победе.
    pub(super) fn advantage_events(&mut self, k: usize, before: AdvantageSet, after: AdvantageSet) {
        if before == after {
            return;
        }
        for a in Advantage::ALL {
            match (before.has(a), after.has(a)) {
                (false, true) => self.events.push(SimEvent::AdvantageGained {
                    kingdom: k,
                    advantage: a,
                }),
                (true, false) => self.events.push(SimEvent::AdvantageLost {
                    kingdom: k,
                    advantage: a,
                }),
                _ => {}
            }
        }
        if after.all_ten() && !before.all_ten() {
            self.events.push(SimEvent::MinorVictory { kingdom: k });
        }
    }

    // ---- отладка и кадры smoke (`Shift+V` / `Shift+I` в игре): мимо цены, времени и требований ----

    /// Отладка: достроить в провинциях державы `k` производителей недостающих товаров из `goods` (каждый —
    /// в провинции с самым коротким списком построек). Заморские не трогает — их ввозят через адмиралтейство.
    /// Возвращает, что и где достроено; товары и преимущества пересчитаны.
    pub fn debug_build_producers(
        &mut self,
        t: &SimTables,
        k: usize,
        goods: GoodSet,
    ) -> Vec<(ProvinceId, BuildingId)> {
        let mut done = Vec::new();
        for g in goods.iter() {
            if t.goods[g as usize].exotic || self.kingdoms[k].goods.has(g) {
                continue;
            }
            let Some(b) = (0..t.buildings.len()).find(|&b| t.buildings[b].produces == Some(g))
            else {
                continue;
            };
            let Some(p) = self
                .provinces
                .iter_mut()
                .filter(|p| p.owner == Some(k))
                .min_by_key(|p| p.town.built.len())
            else {
                break;
            };
            p.town.complete(t, b);
            done.push((p.id, b));
        }
        self.refresh(t);
        done
    }

    /// Отладка: достроить в своей провинции `id` адмиралтейство со всей цепочкой требований и пополнить казну
    /// владельца до цены самой дорогой редкости. `false` — провинция ничья или адмиралтейства нет в таблицах.
    pub fn debug_admiralty(&mut self, t: &SimTables, id: ProvinceId) -> bool {
        fn with_requirements(town: &mut super::town::Town, t: &SimTables, b: BuildingId) {
            for &r in &t.buildings[b].requires {
                if !town.has_or_upgrade(t, r) {
                    with_requirements(town, t, r);
                }
            }
            town.complete(t, b);
        }
        let (Some(adm), Some(k)) = (
            t.building("admiralty"),
            self.province(id).and_then(|p| p.owner),
        ) else {
            return false;
        };
        if let Some(p) = self.provinces.iter_mut().find(|p| p.id == id)
            && !p.town.has_or_upgrade(t, adm)
        {
            with_requirements(&mut p.town, t, adm);
        }
        let price = t
            .goods
            .iter()
            .filter(|g| g.exotic)
            .map(|g| g.cost_gold)
            .max()
            .unwrap_or(0);
        let gold = &mut self.kingdoms[k].treasury.gold;
        *gold = (*gold).max(price);
        self.refresh(t);
        true
    }
}

#[cfg(test)]
#[path = "goods_tests.rs"]
mod tests;
