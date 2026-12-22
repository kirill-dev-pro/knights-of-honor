//! Сельские зоны: 1015 штук из `zones.ini` (617 деревень, 200 ферм, 98 прибрежных деревень, 47 монастырей,
//! 29 лесов, 12 литейных, 12 каменоломен), 3 уровня. Всё — по коду 1.05.
//!
//! * Место зоны и гавани с монастырями — из `zones.ini`; остальные места при старте партии становятся
//!   деревней с вероятностью `devlevels.ini villages` % (`1000.2` — 45), иначе фермой. Видно по
//!   Аквитании: на месте `village_zone_5` в кадре `22` ферма, на месте `farm_zone` — деревня, а в
//!   новой партии (кадр `124`) обе деревни — фермы (молотов 1, еды 4).
//! * Стартовый уровень бросается по `zone_levels` эпохи (`1000.2`: 50/40/10 %).
//! * Базовый выход (`CHouse` +0x260, ресурс — `CHouseDef` +0x1e2): по единице за уровень; ферма — еда,
//!   прибрежная деревня — **золото**, монастырь — благочестие, остальные — молоты. Поле `produce_res`
//!   из `*.house` игра не читает. Разорённая зона не даёт ничего, даже бонусов построек и наместника.
//! * Рост (`FUN_0065b750`): раз в 180 с провинция поднимает **одну** зону, пока её уровень ниже размера
//!   замка; разорённая зона заселяется через 1500 с. Зодчий 2★ — в 1,2 раза быстрее, 3★ — ещё в 1,5.

use std::collections::BTreeMap;

use super::rng::SimRng;
use super::tables::{BonusSite, DevLevel, Yield};

pub const ZONE_MAX_LEVEL: u8 = 3;
/// Игровых мс между подъёмами зон в провинции при скорости 100 %.
pub const ZONE_GROW_MS: u64 = 180_000;
/// Игровых мс до заселения разорённой зоны при скорости 100 %.
pub const ZONE_RESETTLE_MS: u64 = 1_500_000;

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

    /// Базовый выход за такт зоны уровня `level` (см. шапку модуля).
    pub fn base_yield(self, level: u8) -> Yield {
        let l = level as i64;
        match self {
            ZoneKind::Farm => Yield {
                food: l,
                ..Yield::ZERO
            },
            ZoneKind::Harbor => Yield {
                gold: l,
                ..Yield::ZERO
            },
            ZoneKind::Monastery => Yield {
                piety: l,
                ..Yield::ZERO
            },
            ZoneKind::Village | ZoneKind::Forest | ZoneKind::Foundry | ZoneKind::Quarry => Yield {
                workers: l,
                ..Yield::ZERO
            },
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
    /// Разорена: сколько игровых мс × скорость осталось до заселения; 0 — обжита.
    #[serde(default)]
    pub ruined: u64,
}

impl Zone {
    pub fn new(kind: ZoneKind, level: u8) -> Self {
        Self {
            kind,
            level,
            ruined: 0,
        }
    }

    pub fn is_ruined(&self) -> bool {
        self.ruined > 0
    }

    pub fn ruin(&mut self) {
        self.ruined = ZONE_RESETTLE_MS * 100;
    }
}

/// Стартовые зоны провинции — по местам `zones.ini`, в порядке [`ZoneKind::ALL`] и файла.
pub fn start_zones(rural: &BTreeMap<String, u32>, dev: &DevLevel, rng: &mut SimRng) -> Vec<Zone> {
    let mut zones = Vec::new();
    for site in ZoneKind::ALL {
        let n = rural.get(site.key()).copied().unwrap_or(0);
        for _ in 0..n {
            let kind = match site {
                ZoneKind::Harbor | ZoneKind::Monastery => site,
                _ if rng.below(100) < dev.villages => ZoneKind::Village,
                _ => ZoneKind::Farm,
            };
            zones.push(Zone::new(kind, rng.weighted(&dev.zone_levels) as u8 + 1));
        }
    }
    zones
}

/// Число обжитых зон под место бонуса.
pub fn count_for(zones: &[Zone], site: BonusSite, villages_include_coastal: bool) -> i64 {
    zones
        .iter()
        .filter(|z| !z.is_ruined() && z.kind.matches(site, villages_include_coastal))
        .count() as i64
}

/// Сколько обжитых зон этого типа.
pub fn count_kind(zones: &[Zone], kind: ZoneKind) -> i64 {
    zones.iter().filter(|z| !z.is_ruined() && z.kind == kind).count() as i64
}

/// Уровень, к которому тянутся зоны при уровне замка 0…4.
pub fn target_level(castle_level: u32) -> u8 {
    (castle_level.clamp(1, ZONE_MAX_LEVEL as u32)) as u8
}

/// Рост зон провинции за `dt_ms` игрового времени; `speed_pct` — 100, 120 (зодчий 2★) или 180 (3★).
/// `since` — накопленное с прошлого подъёма (мс × скорость). Возвращает, сколько зон выросло или заселено.
pub fn grow(
    zones: &mut [Zone],
    since: &mut u64,
    castle_level: u32,
    dt_ms: u64,
    speed_pct: u64,
) -> u32 {
    let step = dt_ms * speed_pct;
    let mut changed = 0;
    for z in zones.iter_mut().filter(|z| z.is_ruined()) {
        z.ruined = z.ruined.saturating_sub(step);
        changed += !z.is_ruined() as u32;
    }
    *since = (*since + step).min(ZONE_GROW_MS * 100);
    if *since >= ZONE_GROW_MS * 100 {
        let target = target_level(castle_level);
        if let Some(z) = zones
            .iter_mut()
            .find(|z| !z.is_ruined() && z.level < target)
        {
            z.level += 1;
            *since = 0;
            changed += 1;
        }
    }
    changed
}
