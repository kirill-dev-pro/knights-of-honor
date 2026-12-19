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
use super::tables::{Advantage, AdvantageSet, GoodId, GoodSet, SimTables};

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
