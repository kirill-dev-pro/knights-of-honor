//! Город провинции: 12 уровней (4 уровня замка по 3), 18 слотов, 68 построек, стройка, склад еды, население.
//!
//! * Уровень замка = ⌈уровень города / 3⌉ (`;castle Level N` в `townlevels.in2`/`buildings.in2`).
//! * Постройка доступна, если: уровень замка ≥ её; есть все требуемые постройки (или их улучшения);
//!   есть особенности провинции (`req = fish`…); вера государства в `relreq`; свободен слот (улучшение
//!   слот не занимает — `override`); для собора/великой мечети, гильдии купцов и университета — не больше
//!   5 на Европу (`CathCount`, `MerchCount`, `UnivCount`; великая мечеть считается собором — флаг
//!   `WONDER_MOSQUE`).
//! * «Никогда» (серый камень) — нет особенности или чужая вера; «пока нет» (затемнена) — остальное.
//! * Стройка — одна за раз: золото списывается при закладке, каждый такт в неё идут все рабочие города.
//!   Мгновенная постройка = **30 золота × недостающие молоты**, цена постройки в золоте не входит
//!   (Q23a/Q23b: казармы 4/200 → 5880, конюшня 4/500 → 14880). Отмена стройки возвращает всё золото,
//!   молоты теряются; сноса готовой постройки в 1.05 нет (Q23b, вопрос 15).
//! * Уровень города — 1 + ⌊11 × построек / 18⌋, меняется сразу с постройкой и сносом ([`grown_level`], Q23e,
//!   внедрено Q40); цены `townlevels.in2` не платятся.
//! * Ручной подъём (Q5b) — **удобство ремейка**, в 1.05 его нет. По `SimConfig::manual_town_upgrade`:
//!   золото из казны + еда со склада при заказе (цены `townlevels.in2`), новый уровень — через
//!   `SimConfig::town_upgrade_ticks` тактов ([`TownUpgrade`]), флаг `TOWN_UPGRADE_TIME`.
//! * Население — запас призывников. Максимум — `PopBase + PopInc × L` = 3 + 3L (L = уровень − 1; Q23d,
//!   [`base_max_pop`]); сверка Q23a: военный налог Англии 2150 = 50 × 43 жителя — это **сумма по 8
//!   провинциям державы**. Старт (exe `0x663f84`): `population` из `realms.ini` (везде 0) → случайное в
//!   `[min, max]` `pop_level_<⌊L/3⌋>` ([`start_pop_range`]); рост — +1 житель за 100 с игры
//!   (`GrowthRate`/`GrowthScale` раз в секунду, флаг `POP_GROWTH` — замерено).
//! * Цитадель: отдельного поля нет, exe считает её из уровня города — ⌊L/3⌋ (виртуальная +0x28c замка
//!   `FUN_00581960`), то есть уровень замка `townlevels.in2` минус 1: 1,1,1,2,2,2,3,3,3,4,4,4.

use super::tables::{BuildingId, Faith, Feature, FeatureSet, SimTables, TownLevelDef, Yield};

pub const TOWN_SLOTS: usize = 18;
pub const MAX_TOWN_LEVEL: u32 = 12;
/// Q23a: мгновенная постройка — 30 золота за каждый недостающий молот.
pub const INSTANT_BUILD_GOLD_PER_WORKER: i64 = 30;
/// Население хранится в тысячных долях человека (рост за такт дробный).
pub const POP_SCALE: i64 = 1000;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Construction {
    pub building: BuildingId,
    /// Вложено молотов.
    pub progress: i64,
}

/// Идущий подъём уровня города (Q5b).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TownUpgrade {
    /// Уровень, который будет.
    pub to: u32,
    /// Сколько тактов уже прошло.
    pub ticks: u64,
    /// Сколько нужно (`SimConfig::town_upgrade_ticks` на момент заказа).
    pub need: u64,
    /// Уплачено — вернётся при отмене.
    pub paid_gold: i64,
    pub paid_food: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Town {
    /// 0 — города нет (не бывает на старте), 1…12.
    pub level: u32,
    /// Готовые постройки (улучшение стоит на месте предшественника).
    pub built: Vec<BuildingId>,
    pub construction: Option<Construction>,
    /// Еда на складе.
    pub food: i64,
    /// Население × [`POP_SCALE`].
    pub pop_milli: i64,
    /// Идущий подъём уровня (Q5b).
    pub upgrade: Option<TownUpgrade>,
}

/// Почему постройку нельзя заложить.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lock {
    CastleLevel(u32),
    Building(BuildingId),
    Feature(Feature),
    Religion,
    SlotsFull,
    /// Лимит чудес на Европу (5).
    WonderCap,
    /// Уже идёт другая стройка.
    Busy,
    /// В казне меньше цены постройки.
    NoGold,
}

/// Состояние постройки в окне города (попап Available Improvements).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Availability {
    Built,
    UnderConstruction,
    /// Заменена своим улучшением.
    Upgraded,
    Available,
    /// Затемнена: станет доступна (уровень замка, другие постройки, слоты, лимит чудес).
    Locked(Vec<Lock>),
    /// Серый камень: в этой провинции никогда (нет особенности, чужая вера).
    Never(Vec<Lock>),
    /// Q5b: по требованиям можно, но сейчас не заложить — [`Lock::Busy`] (идёт другая стройка) и/или
    /// [`Lock::NoGold`]. Отдаёт только `SimWorld::build_availability` (окно города, закладка).
    Blocked(Vec<Lock>),
}

/// Внешний контекст проверки: что знает о провинции и Европе мир.
pub struct BuildCtx<'a> {
    pub features: FeatureSet,
    pub faith: Faith,
    /// Сколько собор/гильдия/университет уже построено и строится по Европе.
    pub wonders_in_europe: &'a dyn Fn(BuildingId) -> u32,
}

/// Лимит чудес для постройки (None — не чудо).
pub fn wonder_cap(t: &SimTables, b: BuildingId) -> Option<u32> {
    match t.buildings[b].id.as_str() {
        "cathedral" | "grand mosque" => Some(t.econ.cath_count),
        "merchant guild" => Some(t.econ.merch_count),
        "university" => Some(t.econ.univ_count),
        _ => None,
    }
}

/// Группа чуда (собор и великая мечеть — одна).
pub fn wonder_group(t: &SimTables, b: BuildingId) -> Option<&'static str> {
    match t.buildings[b].id.as_str() {
        "cathedral" | "grand mosque" => Some("cathedral"),
        "merchant guild" => Some("merchant guild"),
        "university" => Some("university"),
        _ => None,
    }
}

impl Town {
    pub fn new(level: u32) -> Self {
        Self {
            level,
            built: Vec::new(),
            construction: None,
            food: 0,
            pop_milli: 0,
            upgrade: None,
        }
    }

    pub fn castle_level(&self) -> u32 {
        castle_level_of(self.level)
    }

    pub fn has(&self, b: BuildingId) -> bool {
        self.built.contains(&b)
    }

    /// Есть сама постройка или её улучшение (по цепочке `override`): так закрывается `req`.
    pub fn has_or_upgrade(&self, t: &SimTables, b: BuildingId) -> bool {
        self.built.iter().any(|&x| is_same_or_upgrade(t, x, b))
    }

    pub fn has_id(&self, t: &SimTables, id: &str) -> bool {
        t.building(id).is_some_and(|b| self.has(b))
    }

    pub fn slots_used(&self, t: &SimTables) -> usize {
        self.built.len()
            + self
                .construction
                .as_ref()
                .filter(|c| t.buildings[c.building].upgrade_of.is_none())
                .map_or(0, |_| 1)
    }

    /// Бонусы уровней города (сумма `base_bonus` по 1…level).
    pub fn level_bonus(&self, t: &SimTables) -> Yield {
        t.town_levels
            .iter()
            .take(self.level as usize)
            .fold(Yield::ZERO, |a, l| a + l.bonus)
    }

    /// Склад еды: уровни + постройки (+ доп. от преимуществ/наместников — их добавляет вызывающий).
    pub fn base_food_storage(&self, t: &SimTables) -> i64 {
        let lv: i64 = t
            .town_levels
            .iter()
            .take(self.level as usize)
            .map(|l| l.food_storage)
            .sum();
        lv + self
            .built
            .iter()
            .map(|&b| t.buildings[b].food_storage)
            .sum::<i64>()
    }

    pub fn happiness_from_buildings(&self, t: &SimTables) -> i64 {
        self.built.iter().map(|&b| t.buildings[b].happiness).sum()
    }

    /// Осадная защита и осадный урон города (для M5).
    pub fn siege_points(&self, t: &SimTables) -> (i64, i64) {
        self.built.iter().fold((0, 0), |(d, a), &b| {
            (
                d + t.buildings[b].siege_defence,
                a + t.buildings[b].siege_attrition,
            )
        })
    }

    /// Следующий уровень города (если есть). Во время подъёма — тот, что строится.
    pub fn next_level<'t>(&self, t: &'t SimTables) -> Option<&'t TownLevelDef> {
        t.town_levels.get(self.level as usize)
    }

    /// Такт подъёма уровня: `Some(новый уровень)`, когда готово.
    pub fn advance_upgrade(&mut self) -> Option<u32> {
        let u = self.upgrade.as_mut()?;
        u.ticks += 1;
        if u.ticks < u.need {
            return None;
        }
        let to = u.to;
        self.upgrade = None;
        self.level = to;
        Some(to)
    }

    /// Проверка постройки `b` (без проверки золота — её делает закладка).
    pub fn availability(&self, t: &SimTables, b: BuildingId, ctx: &BuildCtx) -> Availability {
        if self.has(b) {
            return Availability::Built;
        }
        if self.construction.as_ref().is_some_and(|c| c.building == b) {
            return Availability::UnderConstruction;
        }
        if self
            .built
            .iter()
            .any(|&x| x != b && is_same_or_upgrade(t, x, b))
        {
            return Availability::Upgraded;
        }
        let def = &t.buildings[b];
        let mut never = Vec::new();
        for f in &def.requires_features {
            if !ctx.features.has(*f) {
                never.push(Lock::Feature(*f));
            }
        }
        if let Some(rel) = &def.religion
            && !rel.contains(&ctx.faith)
        {
            never.push(Lock::Religion);
        }
        if !never.is_empty() {
            return Availability::Never(never);
        }
        let mut locks = Vec::new();
        if self.castle_level() < def.castle_level {
            locks.push(Lock::CastleLevel(def.castle_level));
        }
        for &r in &def.requires {
            if !self.has_or_upgrade(t, r) {
                locks.push(Lock::Building(r));
            }
        }
        if def.upgrade_of.is_none() && self.built.len() >= TOWN_SLOTS {
            locks.push(Lock::SlotsFull);
        }
        if let Some(cap) = wonder_cap(t, b)
            && (ctx.wonders_in_europe)(b) >= cap
        {
            locks.push(Lock::WonderCap);
        }
        if locks.is_empty() {
            Availability::Available
        } else {
            Availability::Locked(locks)
        }
    }

    /// Закончить стройку: улучшение встаёт на место предшественника.
    pub fn complete(&mut self, t: &SimTables, b: BuildingId) {
        if let Some(prev) = t.buildings[b].upgrade_of
            && let Some(slot) = self.built.iter().position(|&x| x == prev)
        {
            self.built[slot] = b;
            return;
        }
        if !self.built.contains(&b) {
            self.built.push(b);
            self.regrow(self.built.len() - 1);
        }
    }

    /// Построек стало больше или меньше — город растёт или падает (`x:65c270`). Разницей, а не заново: в ремейке
    /// уровни ещё и покупают.
    fn regrow(&mut self, before: usize) {
        let level = self.level + grown_level(self.built.len());
        self.level = (level.saturating_sub(grown_level(before))).clamp(1, MAX_TOWN_LEVEL);
    }

    /// Вложить молоты в текущую стройку. Возвращает постройку, если она закончена.
    pub fn work(&mut self, t: &SimTables, workers: i64) -> Option<BuildingId> {
        let c = self.construction.as_mut()?;
        c.progress += workers.max(0);
        if c.progress >= t.buildings[c.building].cost_workers {
            let b = c.building;
            self.construction = None;
            self.complete(t, b);
            return Some(b);
        }
        None
    }

    /// Цена мгновенной постройки (Q23a: 30 × недостающие молоты).
    pub fn instant_cost(&self, t: &SimTables) -> Option<i64> {
        let c = self.construction.as_ref()?;
        let missing = (t.buildings[c.building].cost_workers - c.progress).max(0);
        Some(INSTANT_BUILD_GOLD_PER_WORKER * missing)
    }

    /// Убрать постройку из города (игроку в 1.05 сноса нет — Q23b; для разорения и событий, M5).
    pub fn demolish(&mut self, b: BuildingId) -> bool {
        let before = self.built.len();
        self.built.retain(|&x| x != b);
        self.regrow(before);
        before != self.built.len()
    }

    pub fn population(&self) -> i64 {
        self.pop_milli / POP_SCALE
    }
}

/// Уровень города при `built` постройках: 1 + ⌊11 × N / 18⌋ (`x:65c270`, Q23e: 168 из 168 городов в четырёх дампах).
pub fn grown_level(built: usize) -> u32 {
    (1 + 11 * built as u32 / TOWN_SLOTS as u32).min(MAX_TOWN_LEVEL)
}

pub fn castle_level_of(town_level: u32) -> u32 {
    town_level.div_ceil(3)
}

/// `x` — это `target` или его улучшение (по цепочке `upgrade_of`).
pub fn is_same_or_upgrade(t: &SimTables, x: BuildingId, target: BuildingId) -> bool {
    let mut cur = Some(x);
    let mut guard = 0;
    while let Some(c) = cur {
        if c == target {
            return true;
        }
        cur = t.buildings[c].upgrade_of;
        guard += 1;
        if guard > 16 {
            break;
        }
    }
    false
}

/// Максимум населения при уровне города, до множителей: `PopBase + PopInc × L`, L = уровень − 1
/// (town1 → 3, town4 → 12, town12 → 36; Q23d, exe `FUN_00665610`).
pub fn base_max_pop(t: &SimTables, town_level: u32) -> i64 {
    t.econ.pop_base + t.econ.pop_inc * town_level.saturating_sub(1) as i64
}

/// Стартовое население: `[min, max]` `pop_level_<цитадель>`, цитадель = ⌊L/3⌋ = замок − 1 (exe
/// `0x663f84`: при `population = 0` в `realms.ini` — везде 0 — `min + rand % (max − min + 1)`, индекс —
/// виртуальная +0x28c замка `FUN_00581960`; без замка — 1…2). town1–3 → 2…3, town4–6 → 3…5.
pub fn start_pop_range(t: &SimTables, town_level: u32) -> (i64, i64) {
    let c = castle_level_of(town_level);
    if c == 0 {
        return (1, 2);
    }
    t.pop_levels[(c as usize - 1).min(3)]
}
