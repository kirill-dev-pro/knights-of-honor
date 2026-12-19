//! `WorldData` — стартовые данные Европы для всех трёх эпох, собранные из таблиц 1.05.
//!
//! | JSON (`web/assets/data/`) | откуда | что берём |
//! |---|---|---|
//! | `kingdoms_provinces.json` | `docs/data/json-full/` (Q2), копия | провинции (RU-имя, замок, гарнизон, климат, вера, сельские зоны), государства ×3 эпохи (столица, вера, слава, владения), вассалы |
//! | `names_en_ru.json` | то же | пары EN/RU: провинции, государства, эпохи, профессии, веры, постройки… |
//! | `buildings.json` | то же | постройки (уровень замка, RU-имена) — для панели провинции и окна города |
//! | `provinces.json` | `realms.ini` (prepare_assets) | геометрия: bounds, castle_pt в сетке 1792 |
//! | `heraldry.json` | `kingdoms_*.ini`, `kingdom colors.bmp`, `colorization.bmp` (prepare_assets) | polit_color, color1/2, ornament, индекс герба в атласе |
//! | `kings.json` | `Maps/Europe/kings/*.txt` (prepare_assets) | король, королева, принцы, принцессы, навыки |
//! | `ui_texts.json` | `Texts/` RU + демо EN (prepare_assets) | строки интерфейса `таблица;ключ` |
//!
//! Внутренние ключи эпох — `800`/`1000`/`1200` (Раннее/Высокое/Позднее Средневековье; в RU 1.05 —
//! «Темные века», «Средневековье», «Возрождение»). Чистые типы без Bevy, тестируются headless.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use super::campaign::{FamilySource, resolve_family};
use super::politmap::ProvinceId;

/// Число провинций (`realms.ini`: `count = 169`, из них 168 настоящих, id 1…168).
pub const PROVINCE_COUNT: usize = 168;

/// Пара названий EN/RU. EN — из английского демо (у части строк его нет), RU — с диска 1.05.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct LocalName {
    #[serde(default)]
    pub en: String,
    pub ru: String,
}

impl LocalName {
    pub fn new(en: &str, ru: &str) -> Self {
        Self {
            en: en.to_owned(),
            ru: ru.to_owned(),
        }
    }
}

/// Эпоха старта.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Period {
    /// Ключ `800`: Раннее Средневековье (≈1000 г.), RU «Темные века».
    Early,
    /// Ключ `1000`: Высокое Средневековье (≈1200 г.), RU «Средневековье».
    High,
    /// Ключ `1200`: Позднее Средневековье (≈1350 г.), RU «Возрождение».
    Late,
}

impl Period {
    pub const ALL: [Period; 3] = [Period::Early, Period::High, Period::Late];

    pub fn key(self) -> &'static str {
        match self {
            Period::Early => "800",
            Period::High => "1000",
            Period::Late => "1200",
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }
}

/// Отряд гарнизона замка на старте (`realms.ini [castle][army][squad N]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct Squad {
    #[serde(rename = "type")]
    pub unit_type: u32,
    pub level: u32,
    pub count: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProvinceInfo {
    pub id: ProvinceId,
    /// Внутренний ключ (`Navarra`) — по нему ссылаются `kingdoms_*.ini` и строки.
    pub key: String,
    pub name: LocalName,
    /// `[x0, y0, x1, y1]` в сетке 1792×1792.
    pub bounds: [u32; 4],
    /// Точка замка в сетке 1792×1792.
    pub castle_pt: [u32; 2],
    pub surface: u32,
    /// `[castle] level` из `realms.ini` (0, 2 или 3).
    pub castle_level: u32,
    pub garrison: Vec<Squad>,
    /// Город провинции (`towns.ini`), латиницей; у 58 провинций не задан.
    pub town: Option<String>,
    /// `realms_climate.ini`: `snow`, `palms`, `desert` или `None` (умеренный).
    pub climate: Option<String>,
    /// `realms_religion.ini`: вера провинции, если отлична от веры владельца.
    pub religion: Option<String>,
    /// Сельские зоны по типам (`zones.ini`): `village`, `farm`, `harbor`, `monastery`, `forest`, `quarry`, `foundry`.
    pub rural: BTreeMap<String, u32>,
}

/// Человек королевской семьи (`kings/<государство>;<эпоха>.txt`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Person {
    pub name: String,
    #[serde(default)]
    pub skills: Vec<PersonSkill>,
    #[serde(default)]
    pub icon: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct PersonSkill {
    /// `1`, `2` — слоты навыков, `k` — навык короля.
    pub slot: String,
    pub skill: String,
    pub level: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct RoyalFamily {
    pub king: Option<Person>,
    pub queen: Option<Person>,
    #[serde(default)]
    pub princes: Vec<Person>,
    #[serde(default)]
    pub princesses: Vec<Person>,
}

/// Государство в стартовом раскладе эпохи.
#[derive(Debug, Clone, PartialEq)]
pub struct Kingdom {
    /// Номер в `kingdoms_<эпоха>.ini` (не сквозной между эпохами).
    pub id: u32,
    /// Внутренний ключ (`Golden Horde`).
    pub key: String,
    pub name: LocalName,
    pub capital: Option<ProvinceId>,
    /// `catholic`, `orthodox`, `muslim`, `pagan`.
    pub religion: String,
    pub fame: i32,
    /// `human = 1` в данных (государство по умолчанию для игрока).
    pub human: bool,
    pub provinces: Vec<ProvinceId>,
    /// Индекс сюзерена в [`PeriodSetup::kingdoms`] (`vassals.ini`).
    pub suzerain: Option<usize>,
    /// Цвет на политкарте: палитра `Images/kingdom colors.bmp`, индекс `polit_color`.
    pub polit_color: [u8; 3],
    pub polit_color_index: u8,
    /// Рампы `colorization.bmp` (0…15): поле герба и фигура.
    pub color1: u8,
    pub color2: u8,
    pub ornament: u8,
    /// Ячейка атласов `ui/shields_{big,small}.png`.
    pub shield: usize,
    pub family: Option<RoyalFamily>,
    /// Откуда семья: файлы `kings/` названы не всегда как государства (`crate::data::campaign`).
    pub family_source: FamilySource,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PeriodSetup {
    pub period: Period,
    pub label: LocalName,
    pub kingdoms: Vec<Kingdom>,
    /// Владелец провинции: индекс в `kingdoms`, индекс массива = id провинции (0 не используется).
    pub owner: Vec<Option<usize>>,
}

impl PeriodSetup {
    pub fn owner_of(&self, id: ProvinceId) -> Option<&Kingdom> {
        self.owner_index(id).map(|i| &self.kingdoms[i])
    }

    pub fn owner_index(&self, id: ProvinceId) -> Option<usize> {
        self.owner.get(id as usize).copied().flatten()
    }

    pub fn kingdom(&self, key: &str) -> Option<&Kingdom> {
        self.kingdoms
            .iter()
            .find(|k| k.key.eq_ignore_ascii_case(key))
    }

    pub fn kingdom_index(&self, key: &str) -> Option<usize> {
        self.kingdoms
            .iter()
            .position(|k| k.key.eq_ignore_ascii_case(key))
    }

    /// Государства, у которых на старте есть земля.
    pub fn landed(&self) -> impl Iterator<Item = &Kingdom> {
        self.kingdoms.iter().filter(|k| !k.provinces.is_empty())
    }

    /// Вассалы: (вассал, сюзерен).
    pub fn vassal_pairs(&self) -> Vec<(&Kingdom, &Kingdom)> {
        self.kingdoms
            .iter()
            .filter_map(|k| k.suzerain.map(|s| (k, &self.kingdoms[s])))
            .collect()
    }

    /// Государство, за которое по умолчанию играет человек (`human = 1`; в Ранней их два — берём первое).
    pub fn default_player(&self) -> Option<usize> {
        self.kingdoms.iter().position(|k| k.human)
    }
}

/// Словари EN/RU по категориям `names_en_ru.json` (`buildings`, `units`, `knight_professions`, …).
#[derive(Debug, Clone, Default)]
pub struct Names {
    pub categories: HashMap<String, HashMap<String, LocalName>>,
}

impl Names {
    pub fn get(&self, category: &str, id: &str) -> Option<&LocalName> {
        self.categories.get(category)?.get(id)
    }
}

/// Строки интерфейса `таблица;ключ` → EN/RU.
#[derive(Debug, Clone, Default)]
pub struct UiTexts(pub HashMap<String, LocalName>);

impl UiTexts {
    /// RU-строка по ссылке; `&` (акселераторы Windows) убираются.
    pub fn ru(&self, reference: &str) -> Option<String> {
        self.0
            .get(&reference.trim().to_ascii_lowercase())
            .map(|n| n.ru.replace('&', ""))
    }
}

/// Постройка (`buildings.json`), нужное интерфейсу сейчас.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct BuildingInfo {
    pub id: String,
    /// RU-имя с диска.
    pub name: String,
    #[serde(default)]
    pub castle_level: Option<u32>,
    #[serde(default)]
    pub upgrade_of: Option<String>,
}

/// Все стартовые данные.
#[derive(Debug, Clone)]
pub struct WorldData {
    /// Индекс = id − 1.
    pub provinces: Vec<ProvinceInfo>,
    pub periods: Vec<PeriodSetup>,
    pub names: Names,
    pub texts: UiTexts,
    pub buildings: Vec<BuildingInfo>,
    /// Палитра политкарты (256 цветов `kingdom colors.bmp`).
    pub polit_palette: Vec<[u8; 3]>,
    /// Средние цвета 16 рамп `colorization.bmp` (цвета королевств для гербов и фигурок).
    pub colorization: Vec<[u8; 3]>,
    pub shield_atlas: ShieldAtlas,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct AtlasGrid {
    pub cell: [u32; 2],
    pub cols: u32,
    pub count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct ShieldAtlas {
    pub big: AtlasGrid,
    pub small: AtlasGrid,
}

/// Байты JSON-файлов из `web/assets/data/`.
pub struct WorldSources<'a> {
    pub kingdoms_provinces: &'a [u8],
    pub names_en_ru: &'a [u8],
    pub buildings: &'a [u8],
    pub provinces: &'a [u8],
    pub heraldry: &'a [u8],
    pub kings: &'a [u8],
    pub ui_texts: &'a [u8],
}

#[derive(Debug)]
pub enum WorldError {
    Json(&'static str, serde_json::Error),
    Data(String),
}

impl std::fmt::Display for WorldError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Json(file, e) => write!(f, "{file}: {e}"),
            Self::Data(s) => write!(f, "{s}"),
        }
    }
}

impl std::error::Error for WorldError {}

// --- сырые формы JSON ---

#[derive(Deserialize)]
struct RawKp {
    realms: Vec<RawRealm>,
    periods: HashMap<String, RawPeriod>,
}

#[derive(Deserialize)]
struct RawRealm {
    id: ProvinceId,
    name: String,
    display_name: String,
    castle_level: u32,
    #[serde(default)]
    start_garrison_squads: Vec<Squad>,
    surface: u32,
    town_name: Option<String>,
    climate: Option<String>,
    religion_override: Option<String>,
    #[serde(default)]
    rural_areas: BTreeMap<String, u32>,
}

#[derive(Deserialize)]
struct RawPeriod {
    kingdoms: Vec<RawKingdom>,
    #[serde(default)]
    vassals: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct RawKingdom {
    id: u32,
    name: String,
    display_name: String,
    capital_realm: u32,
    religion: String,
    fame: i32,
    human_flag: u32,
    realm_ids: Vec<ProvinceId>,
}

#[derive(Deserialize)]
struct RawGeom {
    provinces: Vec<RawGeomProvince>,
}

#[derive(Deserialize)]
struct RawGeomProvince {
    id: ProvinceId,
    display_name: String,
    bounds: [u32; 4],
    castle_pt: [u32; 2],
}

#[derive(Deserialize)]
struct RawHeraldry {
    polit_palette: Vec<[u8; 3]>,
    colorization_ramps: Vec<[u8; 3]>,
    shield_atlas: ShieldAtlas,
    periods: HashMap<String, Vec<RawArms>>,
}

#[derive(Deserialize)]
struct RawArms {
    name: String,
    color1: u8,
    color2: u8,
    ornament: u8,
    polit_color: u8,
    shield: usize,
}

#[derive(Deserialize)]
struct RawKings {
    periods: HashMap<String, HashMap<String, RoyalFamily>>,
}

#[derive(Deserialize)]
struct RawTexts {
    strings: HashMap<String, LocalName>,
}

#[derive(Deserialize)]
struct RawBuildings {
    buildings: Vec<BuildingInfo>,
}

fn json<T: for<'de> Deserialize<'de>>(file: &'static str, b: &[u8]) -> Result<T, WorldError> {
    serde_json::from_slice(b).map_err(|e| WorldError::Json(file, e))
}

impl WorldData {
    pub fn from_sources(src: &WorldSources) -> Result<Self, WorldError> {
        let kp: RawKp = json("kingdoms_provinces.json", src.kingdoms_provinces)?;
        let names_raw: HashMap<String, serde_json::Value> =
            json("names_en_ru.json", src.names_en_ru)?;
        let geom: RawGeom = json("provinces.json", src.provinces)?;
        let her: RawHeraldry = json("heraldry.json", src.heraldry)?;
        let kings: RawKings = json("kings.json", src.kings)?;
        let texts: RawTexts = json("ui_texts.json", src.ui_texts)?;
        let buildings: RawBuildings = json("buildings.json", src.buildings)?;

        let mut names = Names::default();
        for (cat, v) in &names_raw {
            if cat.starts_with('_') {
                continue;
            }
            let Some(obj) = v.as_object() else { continue };
            let mut m = HashMap::new();
            for (id, pair) in obj {
                if let Ok(n) = serde_json::from_value::<LocalName>(pair.clone()) {
                    m.insert(id.clone(), n);
                }
            }
            names.categories.insert(cat.clone(), m);
        }

        let geom_by_id: HashMap<ProvinceId, &RawGeomProvince> =
            geom.provinces.iter().map(|p| (p.id, p)).collect();
        let mut provinces = Vec::with_capacity(kp.realms.len());
        for (i, r) in kp.realms.iter().enumerate() {
            if r.id as usize != i + 1 {
                return Err(WorldError::Data(format!(
                    "провинции не по порядку: на месте {} стоит id {}",
                    i + 1,
                    r.id
                )));
            }
            let g = geom_by_id
                .get(&r.id)
                .ok_or_else(|| WorldError::Data(format!("нет геометрии провинции {}", r.id)))?;
            let en = names
                .get("provinces", &r.name)
                .map(|n| n.en.clone())
                .unwrap_or_else(|| g.display_name.clone());
            provinces.push(ProvinceInfo {
                id: r.id,
                key: r.name.clone(),
                name: LocalName {
                    en,
                    ru: r.display_name.clone(),
                },
                bounds: g.bounds,
                castle_pt: g.castle_pt,
                surface: r.surface,
                castle_level: r.castle_level,
                garrison: r.start_garrison_squads.clone(),
                town: r.town_name.clone(),
                climate: r.climate.clone(),
                religion: r.religion_override.clone(),
                rural: r.rural_areas.clone(),
            });
        }

        let mut periods = Vec::new();
        for period in Period::ALL {
            let raw = kp.periods.get(period.key()).ok_or_else(|| {
                WorldError::Data(format!(
                    "нет эпохи {} в kingdoms_provinces.json",
                    period.key()
                ))
            })?;
            let arms: HashMap<String, &RawArms> = her
                .periods
                .get(period.key())
                .map(|v| v.iter().map(|a| (a.name.to_ascii_lowercase(), a)).collect())
                .unwrap_or_default();
            let mut kingdoms = Vec::with_capacity(raw.kingdoms.len());
            for k in &raw.kingdoms {
                let a = arms.get(&k.name.to_ascii_lowercase()).ok_or_else(|| {
                    WorldError::Data(format!("нет герба у {} ({})", k.name, period.key()))
                })?;
                let en = names
                    .get("kingdoms", &k.name)
                    .map(|n| n.en.clone())
                    .unwrap_or_else(|| k.name.clone());
                let (family, family_source) = resolve_family(&kings.periods, period, &k.name);
                kingdoms.push(Kingdom {
                    id: k.id,
                    key: k.name.clone(),
                    name: LocalName {
                        en,
                        ru: k.display_name.clone(),
                    },
                    capital: (k.capital_realm != 0).then_some(k.capital_realm as ProvinceId),
                    religion: k.religion.clone(),
                    fame: k.fame,
                    human: k.human_flag != 0,
                    provinces: k.realm_ids.clone(),
                    suzerain: None,
                    polit_color: her.polit_palette[a.polit_color as usize],
                    polit_color_index: a.polit_color,
                    color1: a.color1,
                    color2: a.color2,
                    ornament: a.ornament,
                    shield: a.shield,
                    family,
                    family_source,
                });
            }
            for (vassal, lord) in &raw.vassals {
                let find = |key: &str| {
                    kingdoms
                        .iter()
                        .position(|k| k.key.eq_ignore_ascii_case(key))
                        .ok_or_else(|| {
                            WorldError::Data(format!("vassals.ini: нет государства {key}"))
                        })
                };
                let (v, l) = (find(vassal)?, find(lord)?);
                kingdoms[v].suzerain = Some(l);
            }
            let mut owner = vec![None; PROVINCE_COUNT + 1];
            for (ki, k) in kingdoms.iter().enumerate() {
                for &p in &k.provinces {
                    let slot = owner
                        .get_mut(p as usize)
                        .ok_or_else(|| WorldError::Data(format!("{}: провинции {p} нет", k.key)))?;
                    if let Some(prev) = slot.replace(ki) {
                        return Err(WorldError::Data(format!(
                            "провинция {p} у двух государств: {} и {}",
                            kingdoms[prev].key, k.key
                        )));
                    }
                }
            }
            let label = names
                .get("periods", period.key())
                .cloned()
                .unwrap_or_else(|| LocalName::new(period.key(), period.key()));
            periods.push(PeriodSetup {
                period,
                label,
                kingdoms,
                owner,
            });
        }

        Ok(Self {
            provinces,
            periods,
            names,
            texts: UiTexts(
                texts
                    .strings
                    .into_iter()
                    .map(|(k, v)| (k.to_ascii_lowercase(), v))
                    .collect(),
            ),
            buildings: buildings.buildings,
            polit_palette: her.polit_palette,
            colorization: her.colorization_ramps,
            shield_atlas: her.shield_atlas,
        })
    }

    pub fn province(&self, id: ProvinceId) -> Option<&ProvinceInfo> {
        (id as usize)
            .checked_sub(1)
            .and_then(|i| self.provinces.get(i))
    }

    pub fn province_by_key(&self, key: &str) -> Option<&ProvinceInfo> {
        self.provinces
            .iter()
            .find(|p| p.key.eq_ignore_ascii_case(key))
    }

    pub fn period(&self, p: Period) -> &PeriodSetup {
        &self.periods[p.index()]
    }

    /// Постройки, которые разрешает уровень замка (`castle_level` постройки ≤ уровня), без улучшений.
    pub fn buildings_for_castle_level(&self, level: u32) -> impl Iterator<Item = &BuildingInfo> {
        self.buildings
            .iter()
            .filter(move |b| b.upgrade_of.is_none() && b.castle_level.is_some_and(|l| l <= level))
    }
}
