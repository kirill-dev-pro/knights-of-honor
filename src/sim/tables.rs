//! `SimTables` — все числа экономики 1.05 из таблиц Q2 (`docs/data/json-full/`, копии в `web/assets/data/`).
//!
//! | JSON | что берём |
//! |---|---|
//! | `constants.json` | `econst` (налоги, торговля, жалованье, Сила державы, население, наместники, чудеса), `inflation`, `difficulty`, `globals [realm]/[CCastle]` |
//! | `buildings.json` | 68 построек, 12 уровней города, шаблоны стартовых городов (`town templates.ini`) |
//! | `goods.json` | 19 товаров, 7 заморских, 8 особенностей провинций |
//! | `advantages.json` | 10 преимуществ: наборы товаров и `params` |
//! | `happiness_rebels.json` | `hconst` (живая часть) и `rconst` |
//! | `religion.json` | модификаторы вер 1.05 (золото/книги/благочестие %, мораль) |
//! | `skills.json` | `kingskills [economy]` — талант короля 1.05: 10/20/30, 1/2/3, 10/20/30 |
//! | `units.json` | кому нужны лошади (`Horses`); культуры провинций и государств (`TrainUnits.txt`) |
//! | `kingdoms_provinces.json` | `devlevels.ini` по эпохам, `devlevel` шапок `kingdoms_<эпоха>.ini` |
//!
//! Чистые типы без Bevy. Ошибка загрузки называет файл и ключ.

use std::collections::{BTreeMap, HashMap};
use std::ops::{Add, AddAssign, Mul};

use serde_json::Value;

use crate::data::world::Period;

/// Байты JSON-таблиц.
pub struct SimSources<'a> {
    pub constants: &'a [u8],
    pub buildings: &'a [u8],
    pub goods: &'a [u8],
    pub advantages: &'a [u8],
    pub happiness_rebels: &'a [u8],
    pub religion: &'a [u8],
    pub skills: &'a [u8],
    pub units: &'a [u8],
    pub kingdoms_provinces: &'a [u8],
}

impl SimSources<'_> {
    /// Имена файлов в том порядке, в каком их ждёт [`SimSources`] (для загрузчиков и `prepare_assets.py`).
    pub const FILES: [&'static str; 9] = [
        "constants.json",
        "buildings.json",
        "goods.json",
        "advantages.json",
        "happiness_rebels.json",
        "religion.json",
        "skills.json",
        "units.json",
        "kingdoms_provinces.json",
    ];
}

#[derive(Debug)]
pub struct TableError(pub String);

impl std::fmt::Display for TableError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for TableError {}

fn err<T>(s: impl Into<String>) -> Result<T, TableError> {
    Err(TableError(s.into()))
}

// ---------------------------------------------------------------------------------------------
// Ресурсы и выход за такт
// ---------------------------------------------------------------------------------------------

/// Выход за экономический такт (или цена). Буквы дефов: `g` золото, `f` еда, `s` рабочие («молоты»),
/// `a` благочестие, `w` книги. Слава (`m`) в экономике 1.05 не участвует.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Yield {
    pub gold: i64,
    pub food: i64,
    pub workers: i64,
    pub piety: i64,
    pub books: i64,
}

impl Yield {
    pub const ZERO: Yield = Yield {
        gold: 0,
        food: 0,
        workers: 0,
        piety: 0,
        books: 0,
    };

    pub fn is_zero(&self) -> bool {
        *self == Self::ZERO
    }

    fn from_json(v: &Value) -> Yield {
        let g = |k: &str| v.get(k).and_then(Value::as_i64).unwrap_or(0);
        Yield {
            gold: g("gold"),
            food: g("food"),
            workers: g("workers"),
            piety: g("piety"),
            books: g("books"),
        }
    }
}

impl Add for Yield {
    type Output = Yield;
    fn add(self, o: Yield) -> Yield {
        Yield {
            gold: self.gold + o.gold,
            food: self.food + o.food,
            workers: self.workers + o.workers,
            piety: self.piety + o.piety,
            books: self.books + o.books,
        }
    }
}

impl AddAssign for Yield {
    fn add_assign(&mut self, o: Yield) {
        *self = *self + o;
    }
}

impl Mul<i64> for Yield {
    type Output = Yield;
    fn mul(self, k: i64) -> Yield {
        Yield {
            gold: self.gold * k,
            food: self.food * k,
            workers: self.workers * k,
            piety: self.piety * k,
            books: self.books * k,
        }
    }
}

/// Где действует бонус постройки (`buildings.in2`: `base_bonus`, `villages_bonus`, …).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BonusSite {
    /// `base_bonus` — в городе.
    Town,
    /// `villages_bonus` — «во всех деревнях».
    Villages,
    /// `farms_bonus` — на всех фермах.
    Farms,
    /// `monasteries_bonus` — в монастырях.
    Monasteries,
    /// `harbours_bonus` — в прибрежной деревне.
    Coastal,
    /// `zones_bonus` — во всех сельских районах.
    AllRural,
}

impl BonusSite {
    pub const ALL: [BonusSite; 6] = [
        BonusSite::Town,
        BonusSite::Villages,
        BonusSite::Farms,
        BonusSite::Monasteries,
        BonusSite::Coastal,
        BonusSite::AllRural,
    ];

    /// Ключ в `buildings.json` (`bonus`).
    pub fn json_key(self) -> &'static str {
        match self {
            BonusSite::Town => "town",
            BonusSite::Villages => "villages",
            BonusSite::Farms => "farms",
            BonusSite::Monasteries => "monasteries",
            BonusSite::Coastal => "coastal_villages",
            BonusSite::AllRural => "all_rural_areas",
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Особенности провинций, веры, культуры
// ---------------------------------------------------------------------------------------------

/// 8 особенностей провинции (`assets.in2`). В данных карты их раскладки нет — раздаёт движок (`features.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Feature {
    Fish,
    Game,
    Pasture,
    Marble,
    Silver,
    Salt,
    FertileSoil,
    Minerals,
}

impl Feature {
    pub const ALL: [Feature; 8] = [
        Feature::Fish,
        Feature::Game,
        Feature::Pasture,
        Feature::Marble,
        Feature::Silver,
        Feature::Salt,
        Feature::FertileSoil,
        Feature::Minerals,
    ];

    /// id в `assets.in2` / `buildings.in2 req`.
    pub fn id(self) -> &'static str {
        match self {
            Feature::Fish => "fish",
            Feature::Game => "game",
            Feature::Pasture => "pasture",
            Feature::Marble => "marble deposits",
            Feature::Silver => "silver deposits",
            Feature::Salt => "sal",
            Feature::FertileSoil => "fertile soil",
            Feature::Minerals => "minerals",
        }
    }

    pub fn from_id(id: &str) -> Option<Feature> {
        Feature::ALL.into_iter().find(|f| f.id() == id)
    }

    pub fn bit(self) -> u8 {
        1 << (self as u8)
    }
}

/// Набор особенностей провинции (биты [`Feature`]).
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct FeatureSet(pub u8);

impl FeatureSet {
    pub fn has(self, f: Feature) -> bool {
        self.0 & f.bit() != 0
    }
    pub fn insert(&mut self, f: Feature) {
        self.0 |= f.bit();
    }
    pub fn remove(&mut self, f: Feature) {
        self.0 &= !f.bit();
    }
    pub fn len(self) -> u32 {
        self.0.count_ones()
    }
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
    pub fn iter(self) -> impl Iterator<Item = Feature> {
        Feature::ALL.into_iter().filter(move |f| self.has(*f))
    }
}

/// Вера (id в `realms_religion.ini`/`kingdoms_*.ini`: 0 orthodox, 1 catholic, 2 muslim, 3 pagan).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum Faith {
    Catholic,
    Orthodox,
    Muslim,
    Pagan,
}

impl Faith {
    pub fn parse(s: &str) -> Option<Faith> {
        match s.trim().to_ascii_lowercase().as_str() {
            "catholic" => Some(Faith::Catholic),
            "orthodox" => Some(Faith::Orthodox),
            "muslim" => Some(Faith::Muslim),
            "pagan" => Some(Faith::Pagan),
            _ => None,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Faith::Catholic => "catholic",
            Faith::Orthodox => "orthodox",
            Faith::Muslim => "muslim",
            Faith::Pagan => "pagan",
        }
    }
}

/// Состояние веры государства — ключ `religion/modifiers.in2`.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum ReligionState {
    Catholic,
    CatholicExcommunicated,
    OrthodoxDependent,
    OrthodoxIndependent,
    Muslim,
    Pagan,
}

impl ReligionState {
    pub const ALL: [ReligionState; 6] = [
        ReligionState::Catholic,
        ReligionState::CatholicExcommunicated,
        ReligionState::OrthodoxDependent,
        ReligionState::OrthodoxIndependent,
        ReligionState::Muslim,
        ReligionState::Pagan,
    ];

    pub fn key(self) -> &'static str {
        match self {
            ReligionState::Catholic => "catholic",
            ReligionState::CatholicExcommunicated => "catholic_excommunicated",
            ReligionState::OrthodoxDependent => "orthodox_dependent",
            ReligionState::OrthodoxIndependent => "orthodox_independent",
            ReligionState::Muslim => "muslim",
            ReligionState::Pagan => "pagan",
        }
    }

    pub fn faith(self) -> Faith {
        match self {
            ReligionState::Catholic | ReligionState::CatholicExcommunicated => Faith::Catholic,
            ReligionState::OrthodoxDependent | ReligionState::OrthodoxIndependent => {
                Faith::Orthodox
            }
            ReligionState::Muslim => Faith::Muslim,
            ReligionState::Pagan => Faith::Pagan,
        }
    }

    /// Стартовое состояние для веры из данных: православные — под Константинополем, католики — не отлучены.
    pub fn initial(f: Faith) -> ReligionState {
        match f {
            Faith::Catholic => ReligionState::Catholic,
            Faith::Orthodox => ReligionState::OrthodoxDependent,
            Faith::Muslim => ReligionState::Muslim,
            Faith::Pagan => ReligionState::Pagan,
        }
    }
}

/// Модификатор веры (`modifiers.in2 params = gold %, books %, piety %, morale`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ReligionModifier {
    pub gold_pct: i64,
    pub books_pct: i64,
    pub piety_pct: i64,
    pub morale: i64,
}

/// Семья культур: общий знаменатель словарей `TrainUnits.txt` для провинций (`hi brit`) и государств
/// (`English`). **Интерпретация** (флаг `CULTURE_FAMILIES`): в дефах «культура» есть только как таблица найма;
/// её же берём для «инокультурной провинции» (KPI*, `RRDifCulture`).
pub fn culture_family(raw: &str) -> Option<&'static str> {
    let s = raw.trim().to_ascii_lowercase();
    if s.is_empty() {
        return None;
    }
    // государства
    let k = match s.as_str() {
        "balkans" => Some("south slav"),
        "berberic" => Some("berber"),
        "caucas" => Some("caucasian"),
        "czech" | "magyar" | "poland" => Some("ce"),
        "english" => Some("brit"),
        "french" => Some("french"),
        "german" | "to" => Some("german"),
        "hi arabian" | "low arabian" => Some("arab"),
        "hi byzantine" | "lo byzantine" => Some("byz"),
        "hi spanish" | "lo spanish" => Some("spain"),
        "hi turkish" | "lo turkish" => Some("turk"),
        "ireland" => Some("irish"),
        "italian" | "lo italian" | "pope" => Some("italy"),
        "lithuania" => Some("baltic"),
        "mongols" | "steppe" => Some("steppe"),
        "norse" => Some("nord"),
        "russian" => Some("russ"),
        "scottish" => Some("scot"),
        "swiss" => Some("swiss"),
        "wales" => Some("welsh"),
        "crusader" => None,
        _ => None,
    };
    if k.is_some() {
        return k;
    }
    // провинции: «hi brit», «low french», «mid russ», «poor steppe», «lo ce»
    let base = ["hi ", "low ", "lo ", "mid ", "poor "]
        .iter()
        .find_map(|p| s.strip_prefix(p))
        .unwrap_or(&s);
    const FAMILIES: [&str; 20] = [
        "baltic",
        "brit",
        "byz",
        "ce",
        "french",
        "german",
        "italy",
        "nord",
        "russ",
        "scot",
        "south slav",
        "spain",
        "turk",
        "arab",
        "steppe",
        "berber",
        "caucasian",
        "irish",
        "swiss",
        "welsh",
    ];
    FAMILIES.into_iter().find(|f| *f == base)
}

// ---------------------------------------------------------------------------------------------
// Постройки, уровни города, шаблоны
// ---------------------------------------------------------------------------------------------

pub type BuildingId = usize;

/// Постройка (`buildings.in2`, 68 секций).
#[derive(Debug, Clone, PartialEq)]
pub struct BuildingDef {
    pub id: String,
    /// RU-имя с диска 1.05.
    pub name: String,
    /// Уровень замка 1…4 (`;castle Level N` в файле).
    pub castle_level: u32,
    pub cost_gold: i64,
    /// Цена в «молотах» (рабочих): столько рабочих-тактов уходит на стройку.
    pub cost_workers: i64,
    pub requires: Vec<BuildingId>,
    pub requires_features: Vec<Feature>,
    /// `relreq`: допустимые веры (None — любая).
    pub religion: Option<Vec<Faith>>,
    /// `override`: какую постройку заменяет на её же месте (слот не занимает).
    pub upgrade_of: Option<BuildingId>,
    /// `produce`: индекс товара в [`SimTables::goods`].
    pub produces: Option<GoodId>,
    /// Бонус за такт по местам действия (`base_bonus`, `villages_bonus`, …).
    pub bonus: BTreeMap<BonusSite, Yield>,
    /// `happiness` — в провинции.
    pub happiness: i64,
    pub food_storage: i64,
    /// `siegedefencebonus` / `attritionbonus` — хранятся для M5 (осады).
    pub siege_defence: i64,
    pub siege_attrition: i64,
    pub ui_group: u32,
    pub ui_index: u32,
    /// RU-описание (`buildings.json description`, разметка `%1…%` 1.05 сохранена) — единственный
    /// источник текста постройки для окна города (Q5b: раньше Q6 читал `buildings.json` сам).
    pub description: String,
}

impl BuildingDef {
    pub fn bonus_at(&self, site: BonusSite) -> Yield {
        self.bonus.get(&site).copied().unwrap_or_default()
    }
}

/// Уровень города (`townlevels.in2`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TownLevelDef {
    /// 1…12.
    pub level: u32,
    pub castle_level: u32,
    pub cost_gold: i64,
    pub cost_food: i64,
    pub bonus: Yield,
    pub food_storage: i64,
}

/// Шаблон стартового города (`town templates.ini`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TownTemplate {
    pub key: String,
    /// `weight`; у `small poor` ключ записан с опечаткой `iweight` — движок его не читает, вес 0.
    pub weight: u64,
    /// `structures` — сколько случайных построек добавить (варианты через запятую).
    pub structures: Vec<u32>,
    /// `add` — обязательные постройки (имена переведены в id: `pallisade` → `palisade`, `tax office` → …).
    pub add: Vec<BuildingId>,
    /// `template` — ссылка на другие шаблоны по эпохам (`small good, medium, medium` = 800/1000/1200).
    pub template: Vec<String>,
}

// ---------------------------------------------------------------------------------------------
// Товары, заморские товары, преимущества
// ---------------------------------------------------------------------------------------------

/// Индекс товара: 0…18 — 19 производимых (`valuables.in2`), 19…25 — 7 заморских (`exotics.in2`).
pub type GoodId = u8;

pub const GOODS_COUNT: usize = 19;
pub const EXOTICS_COUNT: usize = 7;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoodDef {
    pub id: String,
    pub name: String,
    pub exotic: bool,
    /// Цена заказа (заморские: `cost.gold` 3000), 0 у производимых.
    pub cost_gold: i64,
    /// Время в пути, мс (заморские: `import_time_ms` 30000).
    pub import_ms: u64,
    /// Постройки, которые его производят (для заморских пусто).
    pub produced_by: Vec<BuildingId>,
}

/// Набор товаров королевства — флажки «есть / нет» (биты [`GoodId`]).
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct GoodSet(pub u32);

impl GoodSet {
    pub fn has(self, g: GoodId) -> bool {
        self.0 & (1 << g) != 0
    }
    pub fn insert(&mut self, g: GoodId) {
        self.0 |= 1 << g;
    }
    pub fn contains_all(self, other: GoodSet) -> bool {
        self.0 & other.0 == other.0
    }
    pub fn len(self) -> u32 {
        self.0.count_ones()
    }
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
    pub fn iter(self) -> impl Iterator<Item = GoodId> {
        (0..(GOODS_COUNT + EXOTICS_COUNT) as u8).filter(move |g| self.has(*g))
    }
}

/// 10 преимуществ державы (`economy/advantages.in2`), порядок — как в файле.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Advantage {
    GloriousConquest,
    SecretOrder,
    GreatCathedral,
    SilkRoute,
    AgeOfDiscoveries,
    AgeOfEnlightenment,
    GreatFortress,
    CropRotation,
    Urbanization,
    SpringFestival,
}

impl Advantage {
    pub const ALL: [Advantage; 10] = [
        Advantage::GloriousConquest,
        Advantage::SecretOrder,
        Advantage::GreatCathedral,
        Advantage::SilkRoute,
        Advantage::AgeOfDiscoveries,
        Advantage::AgeOfEnlightenment,
        Advantage::GreatFortress,
        Advantage::CropRotation,
        Advantage::Urbanization,
        Advantage::SpringFestival,
    ];

    /// id в данных (с опечаткой `age of enlightment`, как в файле).
    pub fn id(self) -> &'static str {
        match self {
            Advantage::GloriousConquest => "glorious conquest",
            Advantage::SecretOrder => "secret order",
            Advantage::GreatCathedral => "great cathedral",
            Advantage::SilkRoute => "silk route",
            Advantage::AgeOfDiscoveries => "age of discoveries",
            Advantage::AgeOfEnlightenment => "age of enlightment",
            Advantage::GreatFortress => "great fortress",
            Advantage::CropRotation => "crop rotation",
            Advantage::Urbanization => "urbanization",
            Advantage::SpringFestival => "spring festival",
        }
    }

    pub fn bit(self) -> u16 {
        1 << (self as u16)
    }
}

/// Набор действующих преимуществ (биты [`Advantage`]).
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct AdvantageSet(pub u16);

impl AdvantageSet {
    pub fn has(self, a: Advantage) -> bool {
        self.0 & a.bit() != 0
    }
    pub fn insert(&mut self, a: Advantage) {
        self.0 |= a.bit();
    }
    pub fn len(self) -> u32 {
        self.0.count_ones()
    }
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
    /// «Малая победа» — все десять (`Texts/newsf/advantagescomplete.ini`).
    pub fn all_ten(self) -> bool {
        self.len() == Advantage::ALL.len() as u32
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdvantageDef {
    pub kind: Advantage,
    pub name: String,
    pub requires: GoodSet,
    pub params: Vec<i64>,
}

// ---------------------------------------------------------------------------------------------
// Константы
// ---------------------------------------------------------------------------------------------

/// Профессии рыцарей (`Defs/Knights/menu.in2`; id в `econst`: Marshal, Trader, Cleric, Farmer, Builder, Spy).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum Profession {
    Marshal,
    Merchant,
    Cleric,
    Landlord,
    Builder,
    Spy,
}

impl Profession {
    pub const ALL: [Profession; 6] = [
        Profession::Marshal,
        Profession::Merchant,
        Profession::Cleric,
        Profession::Landlord,
        Profession::Builder,
        Profession::Spy,
    ];

    /// Корень ключей `econst` (`UpkeepMarshal1`, `HireTrader`, `Farmer3Farms`…).
    pub fn econst_root(self) -> &'static str {
        match self {
            Profession::Marshal => "Marshal",
            Profession::Merchant => "Trader",
            Profession::Cleric => "Cleric",
            Profession::Landlord => "Farmer",
            Profession::Builder => "Builder",
            Profession::Spy => "Spy",
        }
    }
}

/// Нужное ядру из `econst.in2` 1.05 (имена полей — ключи файла в snake_case).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EconConst {
    // торговля
    pub gold_base: i64,
    pub gold_per_town_level: i64,
    pub gold_per_market: i64,
    pub gold_per_merchants: i64,
    pub trader_bonus_per_level: i64,
    // налоги
    /// `Tax0…Tax4` (на 100 жителей); живые ставки — 0, 1, 4.
    pub tax: [i64; 5],
    pub war_taxes_per_villager: i64,
    pub war_taxes_recovery_time: u64,
    // рыцари
    /// `Upkeep<Профессия>1…9` — по [`Profession::ALL`].
    pub upkeep: [[i64; 9]; 6],
    pub hire: [i64; 6],
    pub upkeep_exotic: i64,
    /// `ExoticUpkeep1…6`, `ExoticUpkeep7Plus` (новые ключи 1.05).
    pub exotic_upkeep_ladder: [i64; 7],
    // Сила державы
    pub kpi_piety_base: i64,
    pub kpi_piety_realm_base: i64,
    pub kpi_piety_religion_add: i64,
    pub kpi_piety_culture_add: i64,
    pub kpi_gold_base: i64,
    pub kpi_gold_realm_base: i64,
    pub kpi_gold_religion_add: i64,
    pub kpi_gold_culture_add: i64,
    pub kpi_min_realms: i64,
    pub kpi_max_realms: i64,
    pub kpi_min_time: i64,
    pub kpi_max_time: i64,
    pub kp_prod_mod: i64,
    // казна
    pub max_piety: i64,
    pub max_books: i64,
    pub start_gold: i64,
    pub start_faith: i64,
    // население: максимум `PopBase + PopInc × L` (L — уровень города, town1 = 0; exe `FUN_00665610`),
    // рост `GrowthRate` в накопитель раз в секунду, при `GrowthScale` — +1 житель (`FUN_0066fb70`)
    pub growth_rate: i64,
    pub growth_scale: i64,
    pub pop_base: i64,
    pub pop_inc: i64,
    // чудеса
    pub cath_count: u32,
    pub merch_count: u32,
    pub univ_count: u32,
    // религия
    pub orthodox_hq_total_inc_perc: i64,
    // наместники (по звёздам 0…5)
    pub farmer3_farms: i64,
    pub farmer3_birth: i64,
    pub farmer4_farms: i64,
    pub farmer4_max_pop: i64,
    pub farmer5_siege_time: i64,
    pub builder2_zones_upgrade: i64,
    pub builder3_villages: i64,
    pub builder3_zones_upgrade: i64,
    pub builder5_villages: i64,
    pub trader3_villages: i64,
    pub trader5_zones: i64,
    pub trader5_valuables: i64,
    pub cleric0_books: i64,
    pub cleric2_library: i64,
    pub cleric3_monast: i64,
    pub cleric4_happiness: i64,
    pub cleric5_monast: i64,
    pub cleric5_university: i64,
    /// `<Профессия><звезда>Base` для звёзд 0…5 (0, если ключа нет): Farmer/Builder/Trader/Cleric.
    pub governor_base: [[i64; 6]; 4],
}

/// Живая часть `hconst.in2` (до метки `;----obsolete`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HappinessConst {
    pub warexh_val: i64,
    pub warexh_time: u64,
    pub warexh_cap: i64,
    pub peaceexh_val: i64,
    pub peaceexh_time: u64,
    pub plunder_val: i64,
    pub peacepl_val: i64,
    pub peacepl_time: u64,
    pub battle_win: i64,
    pub battle_lost: i64,
    pub peacebattle_val: i64,
    pub peacebattle_time: u64,
    pub nostalgy_val: i64,
    pub peacenostalgy_val: i64,
    pub peacenostalgy_time: u64,
    pub tax_none: i64,
    pub tax_fair: i64,
    pub tax_tyrannical: i64,
    pub war_tax_val: i64,
    pub war_tax_expire: i64,
    pub war_tax_time: u64,
    pub rel_different: i64,
    pub rel_converting: i64,
    /// Династия: (значение, шаг возврата, период мс) для смерти короля, свадьбы короля, смерти ребёнка,
    /// свадьбы принца/принцессы, рождения наследника (`dynkd`, `dynkm`, `dynpd`, `dynpm`, `dynbb`).
    pub dynasty: [(i64, i64, u64); 5],
    pub kingdom_power: bool,
    pub kingdom_power_pos: i64,
    pub kingdom_power_neg: i64,
}

/// `rconst.in2`: риск мятежа, бунтовщики и лоялисты (Q18). Поля `rr_*` — ключи `RR*`, которые 1.05
/// не читает (Q23d): риск — просто −Σ факторов настроения ([`super::happiness::revolt_risk`]);
/// ремейк применяет их потолки под флагом `REVOLT_RISK_RCONST`
/// ([`super::happiness::revolt_risk_capped`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RebelConst {
    pub rr_happiness_min: i64,
    pub rr_happiness_max: i64,
    pub rr_kp_min: i64,
    pub rr_kp_max: i64,
    pub rr_dif_religion: i64,
    pub rr_dif_culture: i64,
    pub rr_loyalists: i64,
    pub max_rebels_per_realm: u32,
    pub max_loyalists_per_realm: u32,
    pub max_rebels_per_kingdom: u32,
    pub next_rebels_kill_time: u64,
    pub local_max: u32,
    pub loyalists_max: u32,
    pub famous_max: u32,
    /// (риск ≤ %, отрядов) — `SpawnPerc1…4`, `SpawnCount1…4`.
    pub spawn: [(i64, u32); 4],
    pub spawn_loyalists: [(i64, u32); 4],
    pub realms_check_min: u64,
    pub realms_check_max: u64,
    // ----- Q18: опыт бунтовщиков (`Exp*`; знаменитым быть надо с `ExpNeededForLeavingKingdom` 800 —
    // он в [`super::unrest::UnrestConst::famous_exp`]) -----
    /// Полевой бой (`ExpOpenField` 100).
    pub exp_open_field: u32,
    /// Осада (`ExpSiege` 100).
    pub exp_siege: u32,
    /// Штурм города (`ExpCastle` 100).
    pub exp_castle: u32,
    /// Бой в лагере (`ExpCamp` 100).
    pub exp_camp: u32,
    /// Бой в укреплённом лагере (`ExpFort` 100).
    pub exp_fort: u32,
    /// Переправа (`ExpRiver` 50).
    pub exp_river: u32,
    /// Грабёж (`ExpPlunder` 50).
    pub exp_plunder: u32,
    /// Сожжение зоны (`ExpBurn` 50).
    pub exp_burn: u32,
    /// Зона (`ExpZone` 25 — смысл не раскрыт, флаг `REBEL_EXP_ZONE`).
    pub exp_zone: u32,
    // ----- Q18: лоялисты (`rconst Loyalists*`) -----
    /// `LoyalistsRRNostalgyDiv` 20: «RevoltRisk / div → additional multiplicand».
    pub loyalists_rr_div: i64,
    /// `LoyalistsNoRealmsNostalgyMult` 8: у старого королевства нет земель.
    pub loyalists_no_realms_mult: i64,
    /// `LoyalistsBaseNostalgyMult` / `Wars` / `Rel` / `Army` (в данных все 1).
    pub loyalists_base_mult: i64,
    pub loyalists_wars_mult: i64,
    pub loyalists_rel_mult: i64,
    pub loyalists_army_mult: i64,
    /// `RealmsLoyalistsTimeMin/Max` — проверка лоялистов 10…30 мин.
    pub loyal_check_min: u64,
    pub loyal_check_max: u64,
    // ----- Q18: знаменитые мятежники (звёзды, элита, пороги ИИ) -----
    /// `RefillEliteSquadsPerStar` 2: пополнить столько отрядов за звезду.
    pub elite_refill_per_star: u32,
    /// `AddEliteSquadsPerStar` 1: добавить один элитный отряд за звезду.
    pub elite_add_per_star: u32,
    /// `ThresholdStars1` 4: укрепляется и нападает на армии.
    pub threshold_stars1: u32,
    /// `ThresholdStars2` 6: осаждает города.
    pub threshold_stars2: u32,
    /// `SiegePoss` 50: шанс осады города.
    pub siege_poss: i64,
    /// `HealthNeededForAttackArmy` 50: здоровье для атаки армии.
    pub health_attack_army: i64,
    /// `HealthNeededForSiege` 70: здоровье для осады.
    pub health_siege: i64,
    /// `RebelsCampMinHealth` 30: в лагерь при меньшем здоровье.
    pub camp_min_health: i64,
    // ----- Q18: исчезновение (`LocalRebelDissapear*`, `FamousExtraChance`) -----
    pub disappear_base: i64,
    pub disappear_per_star: i64,
    pub famous_extra_chance: i64,
    // ----- Q18: таймеры мыслей бунтовщиков -----
    /// `RThinkMin/Max` 60…180 с — новая мысль.
    pub think_min: u64,
    pub think_max: u64,
    /// `FortifyTimeMin/Max` 120…240 с — укрепление.
    pub fortify_min: u64,
    pub fortify_max: u64,
    /// `CampTimeMin/Max` 180…420 с — лагерь.
    pub camp_min: u64,
    pub camp_max: u64,
    /// `CampPoss` 20: шанс camps.
    pub camp_poss: i64,
    /// `FightSightRadius` 400: радиус зрения бунтовщика (мировые px).
    pub fight_sight_radius: i64,
}

/// Талант короля «Экономика» (`kingskills.in2 [economy] params`, 1.05: 10,20,30, 1,2,3, 10,20,30).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KingEconomy {
    /// Скидка на ступень Силы державы, % (1…3★).
    pub kp_discount_pct: [i64; 3],
    /// Золото за такт с каждого города.
    pub gold_per_town: [i64; 3],
    /// Скидка на содержание импорта, %.
    pub import_discount_pct: [i64; 3],
}

impl KingEconomy {
    fn at(a: &[i64; 3], stars: u8) -> i64 {
        if stars == 0 {
            0
        } else {
            a[(stars.min(3) - 1) as usize]
        }
    }
    pub fn kp_discount(&self, stars: u8) -> i64 {
        Self::at(&self.kp_discount_pct, stars)
    }
    pub fn town_gold(&self, stars: u8) -> i64 {
        Self::at(&self.gold_per_town, stars)
    }
    pub fn import_discount(&self, stars: u8) -> i64 {
        Self::at(&self.import_discount_pct, stars)
    }
}

/// Уровень сложности (`difficulty.in2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Difficulty {
    Easy,
    Normal,
    Hard,
}

impl Difficulty {
    pub fn key(self) -> &'static str {
        match self {
            Difficulty::Easy => "easy",
            Difficulty::Normal => "normal",
            Difficulty::Hard => "hard",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DifficultyDef {
    pub ai_income_modifier: i64,
    pub player_income_modifier: i64,
    /// Такт решений ИИ, мс (это **не** такт казны — Q23a).
    pub ai_economy_tick: u64,
    pub great_nation_defence_bonus: i64,
}

/// Строка `devlevels.ini` (`<эпоха>.<0…3>`), проценты.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DevLevel {
    pub villages: u64,
    pub zone_levels: [u64; 3],
    pub castle_levels: [u64; 4],
    pub castle_wall: u64,
    pub castle_buildings: u64,
    pub castle_towers: u64,
}

// ---------------------------------------------------------------------------------------------
// SimTables
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct SimTables {
    /// Сырые `econst` — для справки и тестов (`econst["Tax1"]`).
    pub econst_raw: BTreeMap<String, i64>,
    pub econ: EconConst,
    /// `[caps]`: (валовой доход за такт, потолок казны), по возрастанию дохода.
    pub inflation_caps: Vec<(i64, i64)>,
    /// `[inflation]`: (% потолка, % инфляции), по возрастанию.
    pub inflation_curve: Vec<(i64, i64)>,
    pub difficulty: HashMap<Difficulty, DifficultyDef>,
    /// Q21: все ключи `difficulty.in2` уровня (45 × 3 = 135) как есть: число → `[n]`, список → `[a, b, …]`
    /// (`invade_levels`). Типизирует их `ai::AiDifficulty`.
    pub difficulty_raw: HashMap<Difficulty, BTreeMap<String, Vec<i64>>>,
    /// `globals.in2 [realm] pop_level_0…3`: (мин, макс) стартового населения по цитадели ⌊L/3⌋
    /// (exe 0x663f84: индекс — виртуальная +0x28c замка `FUN_00581960`). Максимум — не отсюда.
    pub pop_levels: [(i64, i64); 4],
    /// `[CCastle] castle_guard_cap_0…3`.
    pub castle_guard_caps: [i64; 4],
    pub buildings: Vec<BuildingDef>,
    pub building_index: HashMap<String, BuildingId>,
    pub town_levels: Vec<TownLevelDef>,
    pub town_templates: Vec<TownTemplate>,
    pub goods: Vec<GoodDef>,
    /// RU-имена особенностей в порядке [`Feature::ALL`].
    pub feature_names: Vec<String>,
    pub advantages: Vec<AdvantageDef>,
    pub happiness: HappinessConst,
    pub rebels: RebelConst,
    /// Беспорядки в городе и знаменитые бунтари (Q5b, [`super::unrest`]).
    pub unrest: super::unrest::UnrestConst,
    pub religion: HashMap<ReligionState, ReligionModifier>,
    /// Имена пап (`religion.json` `pope_names` ← `Defs/Knights/popes.ini`; Q12).
    pub pope_names: Vec<String>,
    pub king_economy: KingEconomy,
    /// Отряды, которым нужен товар `horses` (`units.in2` / `Units.txt require`).
    pub units_needing_horses: Vec<String>,
    /// Культура провинции по ключу (`Acquitaine` → `low french`), сырое значение.
    pub province_culture: HashMap<String, String>,
    /// Культура государства по ключу (`England` → `English`).
    pub kingdom_culture: HashMap<String, String>,
    /// `devlevels.ini`: `1000.2` → строка.
    pub devlevels: HashMap<String, DevLevel>,
    /// `devlevel` шапки `kingdoms_<эпоха>.ini` (25/50/75).
    pub period_devlevel: HashMap<Period, u64>,
    /// Армии (Q14): типы отрядов, списки найма по культурам, `ArmyMaxFood` и прочее.
    pub army: super::army::ArmyTables,
    /// Бой (Q15): группы и бонусы `bonuses.ini`, шансы `eff`, мораль `morale.in2` / `morale.csv`, опыт.
    pub battle: super::battle::BattleTables,
}

fn parse(file: &str, b: &[u8]) -> Result<Value, TableError> {
    serde_json::from_slice(b).map_err(|e| TableError(format!("{file}: {e}")))
}

fn obj<'a>(v: &'a Value, path: &str) -> Result<&'a serde_json::Map<String, Value>, TableError> {
    let mut cur = v;
    for p in path.split('/') {
        cur = cur
            .get(p)
            .ok_or_else(|| TableError(format!("нет ключа {path}")))?;
    }
    cur.as_object()
        .ok_or_else(|| TableError(format!("{path}: не объект")))
}

fn arr<'a>(v: &'a Value, key: &str) -> Result<&'a Vec<Value>, TableError> {
    v.get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| TableError(format!("нет массива {key}")))
}

fn int(m: &serde_json::Map<String, Value>, file: &str, key: &str) -> Result<i64, TableError> {
    m.get(key)
        .and_then(Value::as_i64)
        .ok_or_else(|| TableError(format!("{file}: нет числа {key}")))
}

fn str_list(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// Имена построек в `town templates.ini`, не совпадающие с id (`pallisade`, `drum towers`, `tax office`).
fn template_building_alias(name: &str) -> &str {
    match name {
        "pallisade" => "palisade",
        "drum towers" => "wall platforms",
        "tax office" => "taxcollector's office",
        other => other,
    }
}

impl SimTables {
    pub fn from_sources(src: &SimSources) -> Result<Self, TableError> {
        let constants = parse("constants.json", src.constants)?;
        let buildings_v = parse("buildings.json", src.buildings)?;
        let goods_v = parse("goods.json", src.goods)?;
        let adv_v = parse("advantages.json", src.advantages)?;
        let hr = parse("happiness_rebels.json", src.happiness_rebels)?;
        let rel = parse("religion.json", src.religion)?;
        let skills = parse("skills.json", src.skills)?;
        let units = parse("units.json", src.units)?;
        let kp = parse("kingdoms_provinces.json", src.kingdoms_provinces)?;

        // --- econst ---
        let e = obj(&constants, "econst")?;
        let mut econst_raw = BTreeMap::new();
        for (k, v) in e {
            if let Some(n) = v.as_i64() {
                econst_raw.insert(k.clone(), n);
            }
        }
        let c = |k: &str| int(e, "econst", k);
        let opt = |k: &str| e.get(k).and_then(Value::as_i64).unwrap_or(0);
        let mut upkeep = [[0i64; 9]; 6];
        let mut hire = [0i64; 6];
        for (pi, p) in Profession::ALL.iter().enumerate() {
            for n in 1..=9 {
                upkeep[pi][n - 1] = c(&format!("Upkeep{}{n}", p.econst_root()))?;
            }
            hire[pi] = c(&format!("Hire{}", p.econst_root()))?;
        }
        let mut exotic_upkeep_ladder = [0i64; 7];
        for n in 1..=6 {
            exotic_upkeep_ladder[n - 1] = c(&format!("ExoticUpkeep{n}"))?;
        }
        exotic_upkeep_ladder[6] = c("ExoticUpkeep7Plus")?;
        let mut governor_base = [[0i64; 6]; 4];
        for (gi, root) in ["Farmer", "Builder", "Trader", "Cleric"].iter().enumerate() {
            for (s, slot) in governor_base[gi].iter_mut().enumerate() {
                *slot = opt(&format!("{root}{s}Base"));
            }
        }
        let econ = EconConst {
            gold_base: c("GoldBase")?,
            gold_per_town_level: c("GoldPerTownLevel")?,
            gold_per_market: c("GoldPerMarket")?,
            gold_per_merchants: c("GoldPerMerchants")?,
            trader_bonus_per_level: c("TraderBonusPerLevel")?,
            tax: [c("Tax0")?, c("Tax1")?, c("Tax2")?, c("Tax3")?, c("Tax4")?],
            war_taxes_per_villager: c("WarTaxesPerVillager")?,
            war_taxes_recovery_time: c("WarTaxesRecoveryTime")? as u64,
            upkeep,
            hire,
            upkeep_exotic: c("UpkeepExotic")?,
            exotic_upkeep_ladder,
            kpi_piety_base: c("KPIPietyBase")?,
            kpi_piety_realm_base: c("KPIPietyRealmBase")?,
            kpi_piety_religion_add: c("KPIPietyReligionAdd")?,
            kpi_piety_culture_add: c("KPIPietyCultureAdd")?,
            kpi_gold_base: c("KPIGoldBase")?,
            kpi_gold_realm_base: c("KPIGoldRealmBase")?,
            kpi_gold_religion_add: c("KPIGoldReligionAdd")?,
            kpi_gold_culture_add: c("KPIGoldCultureAdd")?,
            kpi_min_realms: c("KPIMinRealms")?,
            kpi_max_realms: c("KPIMaxRealms")?,
            kpi_min_time: c("KPIMinTime")?,
            kpi_max_time: c("KPIMaxTime")?,
            kp_prod_mod: c("KPProdMod")?,
            max_piety: c("MaxPiety")?,
            max_books: c("MaxBooks")?,
            start_gold: c("StartGold")?,
            start_faith: c("StartFaith")?,
            growth_rate: c("GrowthRate")?,
            growth_scale: c("GrowthScale")?,
            pop_base: c("PopBase")?,
            pop_inc: c("PopInc")?,
            cath_count: c("CathCount")? as u32,
            merch_count: c("MerchCount")? as u32,
            univ_count: c("UnivCount")? as u32,
            orthodox_hq_total_inc_perc: c("OrthodoxHQTotalIncPerc")?,
            farmer3_farms: c("Farmer3Farms")?,
            farmer3_birth: c("Farmer3Birth")?,
            farmer4_farms: c("Farmer4Farms")?,
            farmer4_max_pop: c("Farmer4MaxPop")?,
            farmer5_siege_time: c("Farmer5SiegeTime")?,
            builder2_zones_upgrade: c("Builder2ZonesUpgrade")?,
            builder3_villages: c("Builder3Villages")?,
            builder3_zones_upgrade: c("Builder3ZonesUpgrade")?,
            builder5_villages: c("Builder5Villages")?,
            trader3_villages: c("Trader3Villages")?,
            trader5_zones: c("Trader5Zones")?,
            trader5_valuables: c("Trader5Valuables")?,
            cleric0_books: c("Cleric0Books")?,
            cleric2_library: c("Cleric2Library")?,
            cleric3_monast: c("Cleric3Monast")?,
            cleric4_happiness: c("Cleric4Happiness")?,
            cleric5_monast: c("Cleric5Monast")?,
            cleric5_university: c("Cleric5University")?,
            governor_base,
        };

        // --- инфляция ---
        let infl = obj(&constants, "inflation")?;
        let pairs = |key: &str| -> Result<Vec<(i64, i64)>, TableError> {
            let a = infl
                .get(key)
                .and_then(Value::as_array)
                .ok_or_else(|| TableError(format!("inflation: нет {key}")))?;
            let mut v: Vec<(i64, i64)> = a
                .iter()
                .filter_map(|p| Some((p.get(0)?.as_i64()?, p.get(1)?.as_i64()?)))
                .collect();
            v.sort();
            Ok(v)
        };
        let inflation_caps = pairs("caps_income_to_target_treasury")?;
        let inflation_curve = pairs("inflation_pct_of_cap_to_inflation_pct")?;
        if inflation_caps.len() < 2 || inflation_curve.len() < 2 {
            return err("inflation: таблица короче двух строк");
        }

        // --- сложность ---
        let d = obj(&constants, "difficulty")?;
        let mut difficulty = HashMap::new();
        let mut difficulty_raw = HashMap::new();
        for lvl in [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard] {
            let m = d
                .get(lvl.key())
                .and_then(Value::as_object)
                .ok_or_else(|| TableError(format!("difficulty: нет {}", lvl.key())))?;
            let raw: BTreeMap<String, Vec<i64>> = m
                .iter()
                .filter_map(|(k, v)| {
                    let n = match v {
                        Value::Array(a) => a.iter().filter_map(Value::as_i64).collect(),
                        _ => vec![v.as_i64()?],
                    };
                    Some((k.clone(), n))
                })
                .collect();
            difficulty_raw.insert(lvl, raw);
            difficulty.insert(
                lvl,
                DifficultyDef {
                    ai_income_modifier: int(m, "difficulty", "ai_income_modifier")?,
                    player_income_modifier: int(m, "difficulty", "player_income_modifier")?,
                    ai_economy_tick: int(m, "difficulty", "economy_tick")? as u64,
                    great_nation_defence_bonus: int(m, "difficulty", "great_nation_defence_bonus")?,
                },
            );
        }

        // --- globals ---
        let realm = obj(&constants, "globals/realm")?;
        let mut pop_levels = [(0i64, 0i64); 4];
        for (i, slot) in pop_levels.iter_mut().enumerate() {
            let a = realm
                .get(&format!("pop_level_{i}"))
                .and_then(Value::as_array)
                .ok_or_else(|| TableError(format!("globals realm: нет pop_level_{i}")))?;
            *slot = (
                a.first().and_then(Value::as_i64).unwrap_or(0),
                a.get(1).and_then(Value::as_i64).unwrap_or(0),
            );
        }
        let castle = obj(&constants, "globals/CCastle")?;
        let mut castle_guard_caps = [0i64; 4];
        for (i, slot) in castle_guard_caps.iter_mut().enumerate() {
            *slot = int(castle, "globals", &format!("castle_guard_cap_{i}"))?;
        }

        // --- товары (нужны раньше построек: produce) ---
        let mut goods = Vec::new();
        for (list, exotic) in [("goods", false), ("exotics", true)] {
            for g in arr(&goods_v, list)? {
                goods.push(GoodDef {
                    id: g["id"].as_str().unwrap_or_default().to_owned(),
                    name: g["name"].as_str().unwrap_or_default().to_owned(),
                    exotic,
                    cost_gold: g["cost"]["gold"].as_i64().unwrap_or(0),
                    import_ms: g["import_time_ms"].as_u64().unwrap_or(0),
                    produced_by: Vec::new(),
                });
            }
        }
        if goods.iter().filter(|g| !g.exotic).count() != GOODS_COUNT
            || goods.iter().filter(|g| g.exotic).count() != EXOTICS_COUNT
        {
            return err("goods.json: ожидалось 19 товаров и 7 заморских");
        }
        let good_index: HashMap<String, GoodId> = goods
            .iter()
            .enumerate()
            .map(|(i, g)| (g.id.clone(), i as GoodId))
            .collect();
        let mut feature_names = vec![String::new(); Feature::ALL.len()];
        for f in arr(&goods_v, "province_features")? {
            let id = f["id"].as_str().unwrap_or_default();
            let feat = Feature::from_id(id)
                .ok_or_else(|| TableError(format!("goods.json: неизвестная особенность {id}")))?;
            feature_names[feat as usize] = f["name"].as_str().unwrap_or_default().to_owned();
        }

        // --- постройки ---
        let blist = arr(&buildings_v, "buildings")?;
        let building_index: HashMap<String, BuildingId> = blist
            .iter()
            .enumerate()
            .filter_map(|(i, b)| Some((b.get("id")?.as_str()?.to_owned(), i)))
            .collect();
        let bid = |name: &str| -> Result<BuildingId, TableError> {
            building_index
                .get(name)
                .copied()
                .ok_or_else(|| TableError(format!("buildings.json: нет постройки {name}")))
        };
        let mut buildings = Vec::with_capacity(blist.len());
        for b in blist {
            let id = b["id"].as_str().unwrap_or_default().to_owned();
            let cost = &b["cost"];
            let mut bonus = BTreeMap::new();
            for site in BonusSite::ALL {
                if let Some(y) = b["bonus"].get(site.json_key()) {
                    bonus.insert(site, Yield::from_json(y));
                }
            }
            if let Some(o) = b["bonus"].as_object() {
                for k in o.keys() {
                    if !BonusSite::ALL.iter().any(|s| s.json_key() == k) {
                        return err(format!(
                            "buildings.json: {id}: неизвестное место бонуса {k}"
                        ));
                    }
                }
            }
            let mut requires = Vec::new();
            for r in str_list(b.get("requires_buildings")) {
                requires.push(bid(&r)?);
            }
            let mut requires_features = Vec::new();
            for r in str_list(b.get("requires_feature")) {
                requires_features.push(
                    Feature::from_id(&r)
                        .ok_or_else(|| TableError(format!("{id}: неизвестная особенность {r}")))?,
                );
            }
            let religion = b.get("religion").and_then(Value::as_array).map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().and_then(Faith::parse))
                    .collect::<Vec<_>>()
            });
            let upgrade_of = match b.get("upgrade_of").and_then(Value::as_str) {
                Some(u) => Some(bid(u)?),
                None => None,
            };
            let produces = match b.get("produces_good").and_then(Value::as_str) {
                Some(g) => Some(
                    *good_index
                        .get(g)
                        .ok_or_else(|| TableError(format!("{id}: неизвестный товар {g}")))?,
                ),
                None => None,
            };
            let gi = |k: &str| b.get(k).and_then(Value::as_i64).unwrap_or(0);
            buildings.push(BuildingDef {
                name: b["name"].as_str().unwrap_or_default().to_owned(),
                castle_level: b["castle_level"].as_u64().unwrap_or(1) as u32,
                cost_gold: cost.get("gold").and_then(Value::as_i64).unwrap_or(0),
                cost_workers: cost.get("workers").and_then(Value::as_i64).unwrap_or(0),
                requires,
                requires_features,
                religion,
                upgrade_of,
                produces,
                bonus,
                happiness: gi("happiness"),
                food_storage: gi("food_storage"),
                siege_defence: gi("siege_defence"),
                siege_attrition: gi("siege_attrition"),
                ui_group: gi("ui_group") as u32,
                ui_index: gi("ui_index") as u32,
                description: b["description"].as_str().unwrap_or_default().to_owned(),
                id,
            });
        }
        for (bi, b) in buildings.iter().enumerate() {
            if let Some(g) = b.produces {
                goods[g as usize].produced_by.push(bi);
            }
        }

        // --- уровни города ---
        let mut town_levels = Vec::new();
        for (i, t) in arr(&buildings_v, "town_levels")?.iter().enumerate() {
            let cost = &t["cost"];
            town_levels.push(TownLevelDef {
                level: i as u32 + 1,
                castle_level: t["castle_level"].as_u64().unwrap_or(1) as u32,
                cost_gold: cost.get("gold").and_then(Value::as_i64).unwrap_or(0),
                cost_food: cost.get("food").and_then(Value::as_i64).unwrap_or(0),
                bonus: Yield::from_json(&t["town_bonus"]),
                food_storage: t["food_storage"].as_i64().unwrap_or(0),
            });
        }
        if town_levels.len() != 12 {
            return err(format!(
                "buildings.json: уровней города {} вместо 12",
                town_levels.len()
            ));
        }

        // --- шаблоны городов ---
        let mut town_templates = Vec::new();
        for (key, t) in obj(&buildings_v, "town_templates")? {
            let s = |k: &str| t.get(k).and_then(Value::as_str).unwrap_or("");
            let list = |k: &str| -> Vec<String> {
                s(k).split(',')
                    .map(|x| x.trim().to_owned())
                    .filter(|x| !x.is_empty())
                    .collect()
            };
            let mut add = Vec::new();
            for name in list("add") {
                add.push(bid(template_building_alias(&name))?);
            }
            town_templates.push(TownTemplate {
                key: key.clone(),
                // `iweight` (опечатка в `small poor`) движок не читает
                weight: s("weight").parse().unwrap_or(0),
                structures: list("structures")
                    .iter()
                    .filter_map(|x| x.parse().ok())
                    .collect(),
                add,
                template: list("template"),
            });
        }
        town_templates.sort_by(|a, b| a.key.cmp(&b.key));

        // --- преимущества ---
        let mut advantages = Vec::new();
        for a in arr(&adv_v, "advantages")? {
            let id = a["id"].as_str().unwrap_or_default();
            let kind = Advantage::ALL
                .into_iter()
                .find(|k| k.id() == id)
                .ok_or_else(|| TableError(format!("advantages.json: неизвестное {id}")))?;
            let mut requires = GoodSet::default();
            for g in str_list(a.get("requires")) {
                requires.insert(
                    *good_index
                        .get(&g)
                        .ok_or_else(|| TableError(format!("{id}: неизвестный товар {g}")))?,
                );
            }
            advantages.push(AdvantageDef {
                kind,
                name: a["name"].as_str().unwrap_or_default().to_owned(),
                requires,
                params: a["params"]
                    .as_array()
                    .map(|p| p.iter().filter_map(Value::as_i64).collect())
                    .unwrap_or_default(),
            });
        }
        if advantages.len() != 10 {
            return err("advantages.json: ожидалось 10 преимуществ");
        }

        // --- счастье и бунтовщики ---
        let h = obj(&hr, "happiness_live")?;
        let hi = |k: &str| int(h, "hconst", k);
        let dyn_row = |p: &str| -> Result<(i64, i64, u64), TableError> {
            Ok((
                hi(&format!("{p}val"))?,
                hi(&format!("{p}expireval"))?,
                hi(&format!("{p}time"))? as u64,
            ))
        };
        let happiness = HappinessConst {
            warexh_val: hi("warexhexpireval")?,
            warexh_time: hi("warexhtime")? as u64,
            warexh_cap: hi("warexhcap")?,
            peaceexh_val: hi("peaceexhexpireval")?,
            peaceexh_time: hi("peaceexhtime")? as u64,
            plunder_val: hi("plVal")?,
            peacepl_val: hi("peaceplexpireval")?,
            peacepl_time: hi("peacepltime")? as u64,
            battle_win: hi("battlewinval")?,
            battle_lost: hi("battlelostval")?,
            peacebattle_val: hi("peacebattleexpireval")?,
            peacebattle_time: hi("peacebattletime")? as u64,
            nostalgy_val: hi("nostalgyval")?,
            peacenostalgy_val: hi("peacenostalgyexpireval")?,
            peacenostalgy_time: hi("peacenostalgytime")? as u64,
            tax_none: hi("taxesratenone")?,
            tax_fair: hi("taxesratefair")?,
            tax_tyrannical: hi("taxesratetyrannical")?,
            war_tax_val: hi("wartaxesval")?,
            war_tax_expire: hi("wartaxesexpireval")?,
            war_tax_time: hi("wartaxestime")? as u64,
            rel_different: hi("reldifferent")?,
            rel_converting: hi("relconverting")?,
            dynasty: [
                dyn_row("dynkd")?,
                dyn_row("dynkm")?,
                dyn_row("dynpd")?,
                dyn_row("dynpm")?,
                dyn_row("dynbb")?,
            ],
            kingdom_power: hi("kingdompower")? != 0,
            kingdom_power_pos: hi("kingdompowerpos")?,
            kingdom_power_neg: hi("kingdompowerneg")?,
        };
        let r = obj(&hr, "rebels")?;
        let ri = |k: &str| int(r, "rconst", k);
        let spawn_row = |p: &str, cnt: &str, i: u32| -> Result<(i64, u32), TableError> {
            Ok((ri(&format!("{p}{i}"))?, ri(&format!("{cnt}{i}"))? as u32))
        };
        let mut spawn = [(0i64, 0u32); 4];
        let mut spawn_loyalists = [(0i64, 0u32); 4];
        for i in 0..4 {
            spawn[i] = spawn_row("SpawnPerc", "SpawnCount", i as u32 + 1)?;
            spawn_loyalists[i] =
                spawn_row("SpawnLoyalistsPerc", "SpawnLoyalistsCount", i as u32 + 1)?;
        }
        let rebels = RebelConst {
            rr_happiness_min: ri("RRHappinessMinCap")?,
            rr_happiness_max: ri("RRHappinessMaxCap")?,
            rr_kp_min: ri("RRKPMinCap")?,
            rr_kp_max: ri("RRKPMaxCap")?,
            rr_dif_religion: ri("RRDifReligion")?,
            rr_dif_culture: ri("RRDifCulture")?,
            rr_loyalists: ri("RRLoyalists")?,
            max_rebels_per_realm: ri("MaxRebelsPerRealm")? as u32,
            max_loyalists_per_realm: ri("MaxLoyalistsRebelsPerRealm")? as u32,
            max_rebels_per_kingdom: ri("MaxRebelsPerKingdom")? as u32,
            next_rebels_kill_time: ri("NextRebelsKillTime")? as u64,
            local_max: ri("LocalMaxRebels")? as u32,
            loyalists_max: ri("LoyalistsMaxRebels")? as u32,
            famous_max: ri("FamousMaxRebels")? as u32,
            spawn,
            spawn_loyalists,
            realms_check_min: ri("RealmsCheckTimeMin")? as u64,
            realms_check_max: ri("RealmsCheckTimeMax")? as u64,
            exp_open_field: ri("ExpOpenField")? as u32,
            exp_siege: ri("ExpSiege")? as u32,
            exp_castle: ri("ExpCastle")? as u32,
            exp_camp: ri("ExpCamp")? as u32,
            exp_fort: ri("ExpFort")? as u32,
            exp_river: ri("ExpRiver")? as u32,
            exp_plunder: ri("ExpPlunder")? as u32,
            exp_burn: ri("ExpBurn")? as u32,
            exp_zone: ri("ExpZone")? as u32,
            loyalists_rr_div: ri("LoyalistsRRNostalgyDiv")?,
            loyalists_no_realms_mult: ri("LoyalistsNoRealmsNostalgyMult")?,
            loyalists_base_mult: ri("LoyalistsBaseNostalgyMult")?,
            loyalists_wars_mult: ri("LoyalistsWarsNostalgyMult")?,
            loyalists_rel_mult: ri("LoyalistsRelNostalgyMult")?,
            loyalists_army_mult: ri("LoyalistsArmyNostalgyMult")?,
            loyal_check_min: ri("RealmsLoyalistsTimeMin")? as u64,
            loyal_check_max: ri("RealmsLoyalistsTimeMax")? as u64,
            elite_refill_per_star: ri("RefillEliteSquadsPerStar")? as u32,
            elite_add_per_star: ri("AddEliteSquadsPerStar")? as u32,
            threshold_stars1: ri("ThresholdStars1")? as u32,
            threshold_stars2: ri("ThresholdStars2")? as u32,
            siege_poss: ri("SiegePoss")?,
            health_attack_army: ri("HealthNeededForAttackArmy")?,
            health_siege: ri("HealthNeededForSiege")?,
            camp_min_health: ri("RebelsCampMinHealth")?,
            disappear_base: ri("LocalRebelDissapearBase")?,
            disappear_per_star: ri("LocalRebelDissapearPerStar")?,
            famous_extra_chance: ri("FamousExtraChance")?,
            think_min: ri("RThinkMin")? as u64,
            think_max: ri("RThinkMax")? as u64,
            fortify_min: ri("FortifyTimeMin")? as u64,
            fortify_max: ri("FortifyTimeMax")? as u64,
            camp_min: ri("CampTimeMin")? as u64,
            camp_max: ri("CampTimeMax")? as u64,
            camp_poss: ri("CampPoss")?,
            fight_sight_radius: ri("FightSightRadius")?,
        };

        let unrest = super::unrest::UnrestConst::from_json(&hr).map_err(TableError)?;

        // --- религия ---
        let mods = obj(&rel, "modifiers")?;
        let mut religion = HashMap::new();
        for st in ReligionState::ALL {
            let m = mods
                .get(st.key())
                .and_then(Value::as_object)
                .ok_or_else(|| TableError(format!("religion.json: нет {}", st.key())))?;
            religion.insert(
                st,
                ReligionModifier {
                    gold_pct: int(m, "religion", "gold_pct")?,
                    books_pct: int(m, "religion", "books_pct")?,
                    piety_pct: int(m, "religion", "piety_pct")?,
                    morale: int(m, "religion", "morale")?,
                },
            );
        }

        let pope_names: Vec<String> = rel
            .get("pope_names")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();

        // --- талант короля ---
        let econ_params: Vec<i64> = arr(&skills, "king_skills")?
            .iter()
            .find(|s| s["id"] == "economy")
            .and_then(|s| s["params"].as_array())
            .map(|p| p.iter().filter_map(Value::as_i64).collect())
            .unwrap_or_default();
        if econ_params.len() != 9 {
            return err("skills.json: king_skills[economy].params — ожидалось 9 чисел");
        }
        let three = |o: usize| [econ_params[o], econ_params[o + 1], econ_params[o + 2]];
        let king_economy = KingEconomy {
            kp_discount_pct: three(0),
            gold_per_town: three(3),
            import_discount_pct: three(6),
        };

        // --- лошади и культуры ---
        let mut units_needing_horses = Vec::new();
        for u in arr(&units, "units")? {
            let mut req = str_list(u.get("economy_units_in2_req"));
            req.extend(str_list(u["design_table"].get("require")));
            if req.iter().any(|r| r == "horses") {
                units_needing_horses.push(u["id"].as_str().unwrap_or_default().to_owned());
            }
        }
        let tu = units
            .get("train_units")
            .ok_or_else(|| TableError("units.json: нет train_units".into()))?;
        let culture_map = |key: &str| -> HashMap<String, String> {
            tu.get(key)
                .and_then(Value::as_object)
                .map(|m| {
                    m.iter()
                        .map(|(k, v)| {
                            (
                                k.clone(),
                                v["culture"].as_str().unwrap_or_default().to_owned(),
                            )
                        })
                        .collect()
                })
                .unwrap_or_default()
        };
        let province_culture = culture_map("provinces");
        let kingdom_culture = culture_map("kingdoms");

        // --- devlevels ---
        let mut devlevels = HashMap::new();
        for (key, d) in obj(&kp, "devlevels")? {
            let a = |k: &str| -> Vec<u64> {
                d.get(k)
                    .and_then(Value::as_array)
                    .map(|v| v.iter().filter_map(Value::as_u64).collect())
                    .unwrap_or_default()
            };
            let first = |k: &str| a(k).first().copied().unwrap_or(0);
            let zl = a("zone_levels");
            let cl = a("castle_levels");
            if zl.len() != 3 || cl.len() != 4 {
                return err(format!(
                    "devlevels {key}: zone_levels/castle_levels не 3/4 числа"
                ));
            }
            devlevels.insert(
                key.clone(),
                DevLevel {
                    villages: first("villages"),
                    zone_levels: [zl[0], zl[1], zl[2]],
                    castle_levels: [cl[0], cl[1], cl[2], cl[3]],
                    castle_wall: first("castle_wall"),
                    castle_buildings: first("castle_buildings"),
                    castle_towers: first("castle_towers"),
                },
            );
        }
        let mut period_devlevel = HashMap::new();
        for p in Period::ALL {
            let dl = kp["periods"][p.key()]["header"]["devlevel"]
                .as_str()
                .and_then(|s| s.trim().parse().ok())
                .ok_or_else(|| TableError(format!("kingdoms_{}.ini: нет devlevel", p.key())))?;
            period_devlevel.insert(p, dl);
        }

        // --- армии (Q14) ---
        let army = super::army::ArmyTables::from_values(
            &units,
            &constants,
            &|id| building_index.get(id).copied(),
            &|id| {
                goods
                    .iter()
                    .position(|g: &GoodDef| g.id == id)
                    .map(|i| i as GoodId)
            },
        )?;
        // --- бой (Q15) ---
        let battle = super::battle::BattleTables::from_values(&units, &constants, &army);

        Ok(Self {
            econst_raw,
            econ,
            inflation_caps,
            inflation_curve,
            difficulty,
            difficulty_raw,
            pop_levels,
            castle_guard_caps,
            buildings,
            building_index,
            town_levels,
            town_templates,
            goods,
            feature_names,
            advantages,
            happiness,
            rebels,
            unrest,
            religion,
            pope_names,
            king_economy,
            units_needing_horses,
            province_culture,
            kingdom_culture,
            devlevels,
            period_devlevel,
            army,
            battle,
        })
    }

    pub fn building(&self, id: &str) -> Option<BuildingId> {
        self.building_index.get(id).copied()
    }

    /// Индекс постройки по id; паника с понятным текстом — для тестов и констант кода.
    pub fn b(&self, id: &str) -> BuildingId {
        self.building(id)
            .unwrap_or_else(|| panic!("нет постройки {id}"))
    }

    pub fn good(&self, id: &str) -> Option<GoodId> {
        self.goods
            .iter()
            .position(|g| g.id == id)
            .map(|i| i as GoodId)
    }

    pub fn advantage(&self, a: Advantage) -> &AdvantageDef {
        self.advantages
            .iter()
            .find(|d| d.kind == a)
            .expect("все 10 преимуществ загружены")
    }

    pub fn religion_mod(&self, st: ReligionState) -> ReligionModifier {
        self.religion.get(&st).copied().unwrap_or_default()
    }

    pub fn difficulty(&self, d: Difficulty) -> DifficultyDef {
        self.difficulty[&d]
    }

    /// Строка `devlevels.ini` эпохи. Подуровень `.0….3` = `devlevel / 25` шапки `kingdoms_<эпоха>.ini`
    /// (25/50/75 → `800.1`, `1000.2`, `1200.3`). **Интерпретация**, флаг `DEVLEVEL_SUBLEVEL`.
    pub fn devlevel(&self, p: Period) -> &DevLevel {
        let sub = (self.period_devlevel.get(&p).copied().unwrap_or(0) / 25).min(3);
        self.devlevels
            .get(&format!("{}.{sub}", p.key()))
            .or_else(|| self.devlevels.get(&format!("{}.0", p.key())))
            .expect("devlevels.ini есть для всех эпох")
    }

    pub fn town_template(&self, key: &str) -> Option<&TownTemplate> {
        self.town_templates
            .iter()
            .find(|t| t.key.eq_ignore_ascii_case(key))
    }

    /// Нужен ли отряду товар `horses`.
    pub fn unit_needs_horses(&self, unit: &str) -> bool {
        self.units_needing_horses.iter().any(|u| u == unit)
    }
}
