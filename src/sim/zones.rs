//! Сельские зоны: 1015 штук из `zones.ini` (617 деревень, 200 ферм, 98 прибрежных деревень, 47 монастырей,
//! 29 лесов, 12 литейных, 12 каменоломен), 3 уровня.
//!
//! * Тип зоны берём из `zones.ini` как есть (процент `villages` в `devlevels.ini` не используем —
//!   флаг `DEVLEVEL_VILLAGES`).
//! * Стартовый уровень бросается по `devlevels.ini zone_levels` эпохи (`1000.2`: 50/40/10 %).
//! * Базовый выход зоны **в данных не записан** (флаг `ZONE_BASE_YIELD`). Ресурс — по `produce_res`
//!   в `*.house`: 0 — деревня и прибрежная деревня (рабочие), 3 — ферма (еда), 5 — монастырь
//!   (благочестие); 1/2/4 — каменоломня/лес/литейная — остатки старой экономики «камень/дерево/железо»,
//!   выхода нет. Величина (интерим): деревня/ферма — «уровень зоны»; монастырь — уровень + 2.
//!   Сверка Q23a: Бордо (2 деревни + прибрежная) строит по +4 молота = 1 (город) + 3 (зоны уровня 1);
//!   книга благочестия Англии «Монастыри 18» при 5 монастырях и раскладке уровней 1000.2 (50/40/10 %:
//!   ожидание Σ уровней = 8) → 8 + 2 × 5 = 18.
//! * Рост: зона тянется к уровню замка (не выше 3), один уровень за `ZONE_GROW_MS` (интерим 5 мин,
//!   флаг `ZONE_GROWTH_TIME`); наместник-зодчий 2★/3★ ускоряет ×120 %/×150 % (`Builder2/3ZonesUpgrade`).

use std::collections::BTreeMap;

use super::rng::SimRng;
use super::tables::{BonusSite, DevLevel, Yield};

pub const ZONE_MAX_LEVEL: u8 = 3;
/// Интерим: игровых мс на один уровень роста зоны при скорости 100 %.
pub const ZONE_GROW_MS: u64 = 300_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum ZoneKind {
    Village,
    Farm,
    /// Прибрежная деревня (`harbor`).
    Harbor,
    Monastery,
    Forest,
    Foundry,
    Quarry,
}

impl ZoneKind {
    pub const ALL: [ZoneKind; 7] = [
        ZoneKind::Village,
        ZoneKind::Farm,
        ZoneKind::Harbor,
        ZoneKind::Monastery,
        ZoneKind::Forest,
        ZoneKind::Foundry,
        ZoneKind::Quarry,
    ];

    /// Ключ в `kingdoms_provinces.json rural_areas` / `zones.ini`.
    pub fn key(self) -> &'static str {
        match self {
            ZoneKind::Village => "village",
            ZoneKind::Farm => "farm",
            ZoneKind::Harbor => "harbor",
            ZoneKind::Monastery => "monastery",
            ZoneKind::Forest => "forest",
            ZoneKind::Foundry => "foundry",
            ZoneKind::Quarry => "quarry",
        }
    }

    pub fn from_key(k: &str) -> Option<ZoneKind> {
        ZoneKind::ALL.into_iter().find(|z| z.key() == k)
    }

    /// Базовый выход за такт зоны уровня `level` (интерим, см. шапку модуля).
    pub fn base_yield(self, level: u8) -> Yield {
        let l = level as i64;
        match self {
            ZoneKind::Village | ZoneKind::Harbor => Yield {
                workers: l,
                ..Yield::ZERO
            },
            ZoneKind::Farm => Yield {
                food: l,
                ..Yield::ZERO
            },
            ZoneKind::Monastery => Yield {
                piety: l + 2,
                ..Yield::ZERO
            },
            ZoneKind::Forest | ZoneKind::Foundry | ZoneKind::Quarry => Yield::ZERO,
        }
    }

    /// Подходит ли зона под место бонуса постройки.
    /// `villages_include_coastal` — считать ли прибрежные деревни «деревнями» (флаг `VILLAGES_COASTAL`).
    pub fn matches(self, site: BonusSite, villages_include_coastal: bool) -> bool {
        match site {
            BonusSite::Town => false,
            BonusSite::Villages => {
                self == ZoneKind::Village || (villages_include_coastal && self == ZoneKind::Harbor)
            }
            BonusSite::Farms => self == ZoneKind::Farm,
            BonusSite::Monasteries => self == ZoneKind::Monastery,
            BonusSite::Coastal => self == ZoneKind::Harbor,
            BonusSite::AllRural => true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Zone {
    pub kind: ZoneKind,
    /// 1…3.
    pub level: u8,
    /// Накопленный «прогресс роста», игровые мс × скорость (100 = обычная).
    pub growth: u64,
}

/// Стартовая раскладка зон провинции: типы из `zones.ini`, уровни — по `zone_levels` эпохи.
pub fn start_zones(rural: &BTreeMap<String, u32>, dev: &DevLevel, rng: &mut SimRng) -> Vec<Zone> {
    let mut zones = Vec::new();
    for kind in ZoneKind::ALL {
        let n = rural.get(kind.key()).copied().unwrap_or(0);
        for _ in 0..n {
            let level = rng.weighted(&dev.zone_levels) as u8 + 1;
            zones.push(Zone {
                kind,
                level,
                growth: 0,
            });
        }
    }
    zones
}

/// Число зон под место бонуса.
pub fn count_for(zones: &[Zone], site: BonusSite, villages_include_coastal: bool) -> i64 {
    zones
        .iter()
        .filter(|z| z.kind.matches(site, villages_include_coastal))
        .count() as i64
}

/// Сколько зон этого типа.
pub fn count_kind(zones: &[Zone], kind: ZoneKind) -> i64 {
    zones.iter().filter(|z| z.kind == kind).count() as i64
}

/// Уровень, к которому тянутся зоны при уровне замка 0…4.
pub fn target_level(castle_level: u32) -> u8 {
    (castle_level.clamp(1, ZONE_MAX_LEVEL as u32)) as u8
}

/// Рост зон за `dt_ms` игрового времени; `speed_pct` — 100, 120 (зодчий 2★) или 150 (3★).
/// Возвращает, сколько зон выросло.
pub fn grow(zones: &mut [Zone], castle_level: u32, dt_ms: u64, speed_pct: u64) -> u32 {
    let target = target_level(castle_level);
    let mut grown = 0;
    for z in zones.iter_mut() {
        if z.level >= target {
            z.growth = 0;
            continue;
        }
        z.growth += dt_ms * speed_pct;
        if z.growth >= ZONE_GROW_MS * 100 {
            z.growth -= ZONE_GROW_MS * 100;
            z.level += 1;
            grown += 1;
        }
    }
    grown
}
