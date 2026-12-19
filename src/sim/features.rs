//! Раскладка 8 особенностей провинций при старте.
//!
//! В данных её нет: `realms.dt` — растр id провинций и морей, других файлов с особенностями нет
//! (`reports/full-vs-demo.md` §8, вопрос 12) — значит, особенности раздаёт движок. Справка: «до трёх
//! особенностей на провинцию». **Q23b (вопрос 12): раскладка случайная на каждую партию** — три старта,
//! три разных набора солёных провинций (6–7 из 168). Поэтому раздаём **генератором по зерну мира**;
//! веса — интерим (флаг `FEATURE_WEIGHTS`), соль подогнана под 6–7 на старт:
//!
//! * рыба — только у приморских провинций (есть прибрежная деревня), почти у всех (85 %): «Fishery есть
//!   почти у всех приморских провинций»;
//! * остальные семь — базовый шанс + поправки по составу округи и климату (пастбища и плодородная земля —
//!   с фермами; мрамор, серебро, минералы — с каменоломнями и литейными; дичь — с лесами; в снегах и
//!   пустынях меньше плодородной земли и пастбищ);
//! * не больше трёх: рыба остаётся, лишние отбрасываются с конца порядка `assets.in2`.
//!
//! **Старт № 1 Q23a** (режим [`FeatureMode::Anchored`], для сверки с кадрами): кадр `59` — фильтр «Соль»:
//! соль у Аквитании, Анжу, Лиссабона, Камбрии, Тироля и Венеции, у остальных видимых на кадре провинций
//! её нет; кадр `24` — у Бордо (Аквитания) Рыба и Соль. Аквитания солёная во всех трёх стартах Q23b —
//! совпадение или привязка, не проверено (флаг `AQUITAINE_SALT`).

use super::rng::{SimRng, Stream};
use super::tables::{Feature, FeatureSet};
use crate::data::world::ProvinceInfo;

pub const MAX_FEATURES: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum FeatureMode {
    /// Только сид (по умолчанию: Q23b — раскладка случайная на каждую партию).
    #[default]
    Seeded,
    /// Сид + старт № 1 Q23a поверх (для сверки с кадрами `24`, `59`).
    Anchored,
}

/// Провинции с солью на кадре Q23a `59` (старт № 1, Высокое Средневековье, Англия).
pub const Q23A_SALT: [&str; 6] = [
    "Acquitaine",
    "Anjou",
    "Lisbon",
    "Cambria",
    "Tyrolia",
    "Venice",
];

/// Провинции, целиком видимые на том же кадре и **без** соли.
pub const Q23A_NO_SALT: [&str; 39] = [
    "Leinster",
    "Munster",
    "Mercia",
    "Anglia",
    "Kent",
    "Cornwall",
    "Normandy",
    "Bretagne",
    "Orlean",
    "Champagne",
    "Flanders",
    "Lorraine",
    "Nassau",
    "Wurtemberg",
    "Franconia",
    "Pfalz",
    "Alsace",
    "Helvetia",
    "Bavaria",
    "Burgundy",
    "Savoy",
    "Auvergne",
    "Languedoc",
    "Provence",
    "Genoa",
    "Tuscany",
    "Corsica",
    "Sardenia",
    "Leon",
    "Castilia",
    "Navarra",
    "Saragosa",
    "Catalonia",
    "Tago",
    "Andalucia",
    "Lombardy",
    "Frieseland",
    "Saxony",
    "Hannover",
];

/// Кадр Q23a `24`: особенности Бордо в ванили.
pub const Q23A_ACQUITAINE: [Feature; 2] = [Feature::Fish, Feature::Salt];

fn has_zone(p: &ProvinceInfo, key: &str) -> bool {
    p.rural.get(key).copied().unwrap_or(0) > 0
}

/// Приморская ли провинция: есть прибрежная деревня (`harbor` в `zones.ini`).
pub fn is_coastal(p: &ProvinceInfo) -> bool {
    has_zone(p, "harbor")
}

/// Шанс особенности у провинции, ‰.
fn chance_per_mille(p: &ProvinceInfo, f: Feature) -> i64 {
    let climate = p.climate.as_deref().unwrap_or("");
    let (snow, desert, palms) = (climate == "snow", climate == "desert", climate == "palms");
    let farms = has_zone(p, "farm");
    let mining = has_zone(p, "quarry") || has_zone(p, "foundry");
    let w = |c: bool, v: i64| if c { v } else { 0 };
    match f {
        Feature::Fish => w(is_coastal(p), 850),
        Feature::Game => 150 + w(has_zone(p, "forest"), 150) - w(desert, 100),
        Feature::Pasture => 150 + w(farms, 100) - w(snow, 50) - w(desert, 100),
        Feature::Marble => 70 + w(has_zone(p, "quarry"), 250),
        Feature::Silver => 50 + w(has_zone(p, "foundry"), 250),
        Feature::Salt => 40 + w(desert, 40),
        Feature::FertileSoil => 150 + w(farms, 100) + w(palms, 50) - w(snow, 100) - w(desert, 120),
        Feature::Minerals => 70 + w(mining, 150),
    }
}

/// Обрезать до трёх: рыба остаётся, лишние — с конца порядка `assets.in2`.
fn trim(mut set: FeatureSet) -> FeatureSet {
    while set.len() > MAX_FEATURES {
        let drop = Feature::ALL
            .into_iter()
            .rev()
            .find(|f| set.has(*f) && *f != Feature::Fish && *f != Feature::Salt)
            .or_else(|| Feature::ALL.into_iter().rev().find(|f| set.has(*f)))
            .unwrap();
        set.remove(drop);
    }
    set
}

/// Раскладка для всех провинций (индекс = id − 1).
pub fn allocate(provinces: &[ProvinceInfo], seed: u64, mode: FeatureMode) -> Vec<FeatureSet> {
    let mut out: Vec<FeatureSet> = provinces
        .iter()
        .map(|p| {
            let mut rng = SimRng::stream(seed, Stream::Features, p.id as u64);
            let mut set = FeatureSet::default();
            for f in Feature::ALL {
                if rng.chance_per_mille(chance_per_mille(p, f).max(0)) {
                    set.insert(f);
                }
            }
            trim(set)
        })
        .collect();
    if mode == FeatureMode::Anchored {
        for p in provinces {
            let set = &mut out[p.id as usize - 1];
            if Q23A_SALT.contains(&p.key.as_str()) {
                set.insert(Feature::Salt);
            }
            if Q23A_NO_SALT.contains(&p.key.as_str()) {
                set.remove(Feature::Salt);
            }
            if p.key == "Acquitaine" {
                for f in Q23A_ACQUITAINE {
                    set.insert(f);
                }
            }
            *set = trim(*set);
        }
    }
    out
}
