//! Выход провинций за такт и книга баланса державы (F6 «Казна державы»).
//!
//! **Книга баланса** (строки как в 1.05, кадр Q23a `41`):
//!
//! | Строка | Формула |
//! |---|---|
//! | Налоги | ⌊Σ платящих жителей × ставка / 100⌋; платят «довольные»: население × (100 − риск⁺) % (флаг `TAX_PAYERS`) |
//! | Дань с городов | золото уровней города + построек (в городе и × число зон) + базовое зон + наместники-купцы |
//! | Торговые маршруты | Σ путей в режиме «золото» (`goods::trade_income`) |
//! | Вассальные подношения | Σ дани вассалов |
//! | Бонусы короля | талант «Экономика» 1/2/3 × число городов (Q23a: Англия 2★ × 8 = 16) |
//! | Религия (±N %) | ⌊база × золото % веры⌋, база = налоги + дань + торговля + вассалы + король (Q23a/Q23b: 51 × 30 % = 15, 62 → 18, 68 → 20) |
//! | Сила державы (N) | ⌊база × N × `KPProdMod` %⌋ |
//! | **Доход** | сумма строк |
//! | Отчисления полководцам / шпионам / клиру … | жалованье: кумулятивная лестница своего класса (Q23b) |
//! | Заморские товары | содержание импорта |
//! | Дань сюзерену | ⌊50 % общего дохода вассала⌋ (Q23b: Уэльс 6 → 3, Сербия 5 → 2) |
//! | Инфляция | ⌊общий доход × инфляция %⌋ (Q23b, `treasury`) |
//! | **Сальдо** | доход − расходы |
//!
//! Q23a, Англия на старте: 2 + 21 + 12 + 16 + 15 = 66, жалованье 30, сальдо 36 — тест
//! `balance_matches_q23a_england_book`.

use super::court::Knight;
use super::features::FeatureMode;
use super::goods::ExoticUpkeepModel;
use super::happiness::Q23A_CLERGY_PIETY;
use super::tables::{Advantage, AdvantageSet, BonusSite, Difficulty, Profession, SimTables, Yield};
use super::town::{Town, base_max_pop};
use super::zones::{Zone, ZoneKind, count_for, count_kind};

/// Настройки ядра: всё, что не записано в данных и ждёт калибровки Q23b, переключается здесь.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SimConfig {
    /// Длина экономического такта, игровые мс (Q23d: 5000 по коду; 5870 Q23b — часы VM).
    pub tick_ms: u64,
    pub difficulty: Difficulty,
    /// Платят ли торговцы жалованье (Q23b: **нет**, `UpkeepTrader*` в 1.05 мёртвы).
    pub traders_pay_wages: bool,
    /// Содержание заморских товаров (`EXOTIC_UPKEEP`).
    pub exotic_upkeep: ExoticUpkeepModel,
    /// Дань вассала, % его общего дохода (Q23b: ⌊50 %⌋; в данных доли нет — константа кода).
    pub vassal_tribute_pct: i64,
    /// Считать ли прибрежные деревни «деревнями» для `villages_bonus` (`VILLAGES_COASTAL`).
    pub villages_include_coastal: bool,
    /// Раскладка особенностей (Q23b: случайная на каждую партию → по зерну мира).
    pub features: FeatureMode,
    /// «Священнослужители 1» без клириков (Q23a, `CLERGY_BASE`).
    pub clergy_base_piety: i64,
    /// Провинция престола православной церкви (Константинополь = `Thrace`): её владелец получает
    /// `OrthodoxHQTotalIncPerc` % базы подчинённых церквей (флаг `ORTHODOX_HQ`).
    /// В сохранение не пишется: в ремейке одно значение (`Thrace`), при загрузке — оно же.
    #[serde(skip, default = "super::save::orthodox_hq")]
    pub orthodox_hq_province: &'static str,
    /// Ручной подъём уровня города (Q5b, флаг `TOWN_UPGRADE_TIME`). В 1.05 его нет — город растёт сам
    /// по мере построек (Q23d; правило ищет Q23e), поэтому по умолчанию выключен: окно города показывает
    /// следующий уровень и его цену. Включённый — удобство ремейка.
    pub manual_town_upgrade: bool,
    /// Ручной подъём, тактов: 0 — мгновенно (как в Q5), кандидат 1.
    pub town_upgrade_ticks: u64,
    /// Беспорядки в городе (Q5b, `DISORDER_*`).
    pub unrest: super::unrest::UnrestConfig,
    /// Бунтовщики и лоялисты (Q18, `REBELS_*`).
    #[serde(default)]
    pub rebels: super::rebels::RebelsConfig,
}

/// Кандидат `TOWN_UPGRADE_TIME` для ручного подъёма: один такт.
pub const TOWN_UPGRADE_TICKS_DEFAULT: u64 = 1;

impl Default for SimConfig {
    fn default() -> Self {
        Self {
            tick_ms: super::clock::TICK_MS_DEFAULT,
            difficulty: Difficulty::Normal,
            traders_pay_wages: false,
            exotic_upkeep: ExoticUpkeepModel::PerGood,
            vassal_tribute_pct: 50,
            villages_include_coastal: false,
            features: FeatureMode::Seeded,
            clergy_base_piety: Q23A_CLERGY_PIETY,
            orthodox_hq_province: "Thrace",
            manual_town_upgrade: false,
            town_upgrade_ticks: TOWN_UPGRADE_TICKS_DEFAULT,
            unrest: super::unrest::UnrestConfig::default(),
            rebels: super::rebels::RebelsConfig::default(),
        }
    }
}

/// Книга благочестия (кадр Q23a `43`: Церкви, Соборы, Монастыри, Города, Священнослужители, Религия %).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PietyBook {
    pub churches: i64,
    pub cathedrals: i64,
    pub monasteries: i64,
    pub towns: i64,
    pub clerics: i64,
    pub religion_pct: i64,
    pub religion: i64,
    /// Прирост за такт.
    pub total: i64,
}

impl PietyBook {
    pub fn add(&mut self, o: &PietyBook) {
        self.churches += o.churches;
        self.cathedrals += o.cathedrals;
        self.monasteries += o.monasteries;
        self.towns += o.towns;
        self.clerics += o.clerics;
    }

    pub fn base(&self) -> i64 {
        self.churches + self.cathedrals + self.monasteries + self.towns + self.clerics
    }
}

/// Выход провинции за такт.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ProvinceOutput {
    /// gold → «Дань с городов», food → склад, workers → стройка, piety/books → казна.
    pub yield_: Yield,
    pub piety: PietyBook,
    pub food_storage: i64,
    pub max_pop: i64,
    /// Рост населения, % от обычного (управляющий 3★ — 200).
    pub birth_pct: i64,
    /// Скорость роста зон, % (зодчий 2★ — 120, 3★ — 150).
    pub zone_growth_pct: u64,
    pub governor_happiness: i64,
    /// Товары, которые делает город (для купца 5★ и набора королевства).
    pub goods_made: u32,
}

fn sum_stars(row: &[i64; 6], stars: u8) -> i64 {
    row.iter().take(stars.min(5) as usize + 1).sum()
}

/// Бонусы наместника по звёздам (`econst Farmer*/Builder*/Trader*/Cleric*`, бонусы складываются).
/// Клирик (код `FUN_00669ae0`): «base», библиотека и университет → книги, `Monast` → благочестие с
/// каждого монастыря; `Cleric0Books` игра не использует.
fn governor(
    t: &SimTables,
    k: &Knight,
    town: &Town,
    zones: &[Zone],
    coastal_villages: bool,
    out: &mut ProvinceOutput,
) {
    let e = &t.econ;
    let s = k.stars;
    let villages = count_for(zones, BonusSite::Villages, coastal_villages);
    match k.profession {
        Profession::Landlord => {
            out.yield_.food += sum_stars(&e.governor_base[0], s);
            let farms = count_kind(zones, ZoneKind::Farm);
            if s >= 3 {
                out.yield_.food += e.farmer3_farms * farms;
                out.birth_pct = e.farmer3_birth;
            }
            if s >= 4 {
                out.yield_.food += e.farmer4_farms * farms;
                out.max_pop = out.max_pop * e.farmer4_max_pop / 100;
            }
        }
        Profession::Builder => {
            out.yield_.workers += sum_stars(&e.governor_base[1], s);
            if s >= 3 {
                out.yield_.workers += e.builder3_villages * villages;
            }
            if s >= 5 {
                out.yield_.workers += e.builder5_villages * villages;
            }
            out.zone_growth_pct = if s >= 3 {
                (e.builder2_zones_upgrade * e.builder3_zones_upgrade / 100) as u64
            } else if s >= 2 {
                e.builder2_zones_upgrade as u64
            } else {
                100
            };
        }
        Profession::Merchant => {
            out.yield_.gold += sum_stars(&e.governor_base[2], s);
            if s >= 3 {
                out.yield_.gold += e.trader3_villages * villages;
            }
            if s >= 5 {
                out.yield_.gold += e.trader5_zones * zones.iter().filter(|z| !z.is_ruined()).count() as i64
                    + e.trader5_valuables * out.goods_made as i64;
            }
        }
        Profession::Cleric => {
            let base = sum_stars(&e.governor_base[3], s);
            out.yield_.books += base;
            let monast = count_kind(zones, ZoneKind::Monastery);
            if s >= 2 && town.has_or_upgrade(t, t.b("library")) {
                out.yield_.books += e.cleric2_library;
            }
            if s >= 3 {
                out.piety.clerics += e.cleric3_monast * monast;
            }
            if s >= 4 {
                out.governor_happiness += e.cleric4_happiness;
            }
            if s >= 5 {
                out.piety.clerics += e.cleric5_monast * monast;
                if town.has(t.b("university")) {
                    out.yield_.books += e.cleric5_university;
                }
            }
        }
        Profession::Marshal | Profession::Spy => {}
    }
}

/// Выход провинции за такт.
pub fn province_output(
    t: &SimTables,
    cfg: &SimConfig,
    town: &Town,
    zones: &[Zone],
    advantages: AdvantageSet,
    gov: Option<&Knight>,
) -> ProvinceOutput {
    let mut out = ProvinceOutput {
        birth_pct: 100,
        zone_growth_pct: 100,
        ..Default::default()
    };
    let lv = town.level_bonus(t);
    out.piety.towns += lv.piety;
    out.yield_ += Yield { piety: 0, ..lv };

    let cathedral_x = if advantages.has(Advantage::GreatCathedral) {
        t.advantage(Advantage::GreatCathedral)
            .params
            .first()
            .copied()
            .unwrap_or(200)
    } else {
        100
    };
    let university_x = if advantages.has(Advantage::AgeOfEnlightenment) {
        t.advantage(Advantage::AgeOfEnlightenment)
            .params
            .first()
            .copied()
            .unwrap_or(200)
    } else {
        100
    };
    let (cath, mosque_hi, univ) = (t.b("cathedral"), t.b("grand mosque"), t.b("university"));
    let (church, mosque) = (t.b("church"), t.b("mosque"));
    for &b in &town.built {
        let def = &t.buildings[b];
        if def.produces.is_some() {
            out.goods_made += 1;
        }
        let mut y = def.bonus_at(BonusSite::Town);
        for site in [
            BonusSite::Villages,
            BonusSite::Farms,
            BonusSite::Monasteries,
            BonusSite::Coastal,
            BonusSite::AllRural,
        ] {
            let n = count_for(zones, site, cfg.villages_include_coastal);
            y += def.bonus_at(site) * n;
        }
        let mul = if b == cath || b == mosque_hi {
            cathedral_x
        } else if b == univ {
            university_x
        } else {
            100
        };
        y = y * mul;
        y = Yield {
            gold: y.gold / 100,
            food: y.food / 100,
            workers: y.workers / 100,
            piety: y.piety / 100,
            books: y.books / 100,
        };
        if b == cath || b == mosque_hi {
            out.piety.cathedrals += y.piety;
        } else if b == church || b == mosque {
            out.piety.churches += y.piety;
        } else {
            out.piety.towns += y.piety;
        }
        out.yield_ += Yield { piety: 0, ..y };
    }
    for z in zones.iter().filter(|z| !z.is_ruined()) {
        let base = z.kind.base_yield(z.level);
        out.piety.monasteries += base.piety;
        out.yield_ += Yield { piety: 0, ..base };
    }
    out.food_storage = town.base_food_storage(t);
    if advantages.has(Advantage::AgeOfDiscoveries) {
        let p = t
            .advantage(Advantage::AgeOfDiscoveries)
            .params
            .first()
            .copied()
            .unwrap_or(5);
        out.yield_.gold += p * count_kind(zones, ZoneKind::Harbor);
    }
    if advantages.has(Advantage::CropRotation) {
        let p = &t.advantage(Advantage::CropRotation).params;
        out.yield_.food += p.first().copied().unwrap_or(1) * count_kind(zones, ZoneKind::Farm);
        // «+100 food storage» (комментарий файла; подсказка рисует «+100 %») — флаг `CROP_ROTATION_STORAGE`
        out.food_storage += p.get(1).copied().unwrap_or(100);
    }
    out.max_pop = base_max_pop(t, town.level);
    if advantages.has(Advantage::Urbanization) {
        let p = t
            .advantage(Advantage::Urbanization)
            .params
            .first()
            .copied()
            .unwrap_or(130);
        out.max_pop = out.max_pop * p / 100;
    }
    if let Some(k) = gov {
        governor(t, k, town, zones, cfg.villages_include_coastal, &mut out);
    }
    out.yield_.piety = out.piety.base();
    out
}

/// Выход одной зоны (`CHouse` +0x264): базовый и прибавки (постройки города, преимущества, наместник) —
/// из них складываются значки над зоной.
pub fn zone_yield(
    t: &SimTables,
    cfg: &SimConfig,
    town: &Town,
    z: &Zone,
    advantages: AdvantageSet,
    gov: Option<&Knight>,
) -> (Yield, Yield) {
    if z.is_ruined() {
        return (Yield::ZERO, Yield::ZERO);
    }
    let mut add = Yield::ZERO;
    for &b in &town.built {
        for site in [
            BonusSite::Villages,
            BonusSite::Farms,
            BonusSite::Monasteries,
            BonusSite::Coastal,
            BonusSite::AllRural,
        ] {
            if z.kind.matches(site, cfg.villages_include_coastal) {
                add += t.buildings[b].bonus_at(site);
            }
        }
    }
    let param = |a: Advantage, d: i64| t.advantage(a).params.first().copied().unwrap_or(d);
    if z.kind == ZoneKind::Harbor && advantages.has(Advantage::AgeOfDiscoveries) {
        add.gold += param(Advantage::AgeOfDiscoveries, 5);
    }
    if z.kind == ZoneKind::Farm && advantages.has(Advantage::CropRotation) {
        add.food += param(Advantage::CropRotation, 1);
    }
    if let Some(k) = gov {
        let e = &t.econ;
        let (s3, s4, s5) = (k.stars >= 3, k.stars >= 4, k.stars >= 5);
        let on = |c: bool, v: i64| if c { v } else { 0 };
        match (k.profession, z.kind) {
            (Profession::Landlord, ZoneKind::Farm) => {
                add.food += on(s3, e.farmer3_farms) + on(s4, e.farmer4_farms);
            }
            (Profession::Builder, ZoneKind::Village) => {
                add.workers += on(s3, e.builder3_villages) + on(s5, e.builder5_villages);
            }
            (Profession::Merchant, kind) => {
                add.gold += on(s5, e.trader5_zones)
                    + on(s3 && kind == ZoneKind::Village, e.trader3_villages);
            }
            (Profession::Cleric, ZoneKind::Monastery) => {
                add.piety += on(s3, e.cleric3_monast) + on(s5, e.cleric5_monast);
            }
            _ => {}
        }
    }
    (z.kind.base_yield(z.level), add)
}

/// Книга баланса державы за такт (строки F6).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Balance {
    pub taxes: i64,
    pub town_tributes: i64,
    pub trade: i64,
    pub vassals: i64,
    pub king: i64,
    pub religion_pct: i64,
    pub religion: i64,
    pub power_level: i64,
    pub power: i64,
    /// Прибавка ИИ при зачислении такта в казну: положительное сальдо × (`ai_income_modifier` − 100) %
    /// (100/125/150 по сложности; у игрока 0). Q23d: не строка книги — в доход, дань и инфляцию не входит.
    pub ai_bonus: i64,
    /// Доход (валовой).
    pub income: i64,
    pub wages: i64,
    pub exotics: i64,
    pub tribute_out: i64,
    pub inflation_pct: i64,
    pub inflation: i64,
    /// Сальдо за такт.
    pub total: i64,
}

impl Balance {
    /// База для процентных строк: налоги + дань + торговля + вассалы + король.
    pub fn base(&self) -> i64 {
        self.taxes + self.town_tributes + self.trade + self.vassals + self.king
    }

    /// Досчитать процентные строки и доход от уже заполненных базовых.
    pub fn finish_income(&mut self, religion_pct: i64, power_level: i64, kp_prod_mod: i64) {
        let b = self.base();
        self.religion_pct = religion_pct;
        self.religion += (b * religion_pct).div_euclid(100);
        self.power_level = power_level;
        self.power = (b * power_level * kp_prod_mod).div_euclid(100);
        self.income = b + self.religion + self.power;
    }

    pub fn expenses(&self) -> i64 {
        self.wages + self.exotics + self.tribute_out
    }

    /// Досчитать инфляцию (от общего дохода, Q23b) и сальдо.
    pub fn finish(&mut self, inflation_pct: i64) {
        self.inflation_pct = inflation_pct;
        self.inflation = super::treasury::inflation_deduction(self.income, inflation_pct);
        self.total = self.income - self.expenses() - self.inflation;
    }
}
