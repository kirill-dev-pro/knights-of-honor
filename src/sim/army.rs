//! Армии на карте (Q14): состав, найм, гарнизоны, обоз, приказы, наёмники и точки входа боя.
//!
//! Сим headless и целочисленный. Таблицы — [`ArmyTables`] (из `units.json` и `constants.json`, строятся
//! внутри [`super::SimTables::from_sources`] и лежат в `SimTables::army`); состояние — [`ArmyWorld`] в
//! `SimWorld::armies`; граф карты — [`super::army_map::ArmyMap`] (ставит Bevy-слой из политкарты и сеток
//! `.dt`); действия и шаг времени — [`super::army_world`]. Поверхность для Q15–Q18 — `docs/ARMY.md`.
//!
//! **Лимиты движка** (в данных их нет, руководство с. 34): маршал + гвардия 10 рыцарей (`knight`) +
//! до [`ARMY_SQUADS`] отрядов + до [`ARMY_ENGINES`] машин; у города [`GARRISON_SLOTS`] слотов гарнизона.
//! Скорость армии — скорость самого медленного отряда (`Units.txt WALK`).

use std::collections::{BTreeMap, HashMap};

use serde_json::Value;

use super::court::KnightId;
use super::knights_skills::MarshalBonuses;
use super::tables::{BuildingId, Faith, GoodId, TableError};
use crate::data::politmap::ProvinceId;

pub type UnitId = u16;
pub type ArmyId = u32;
pub type CampId = u32;
pub type BattleId = u32;

/// Отрядов в армии (руководство с. 34; в данных нет).
pub const ARMY_SQUADS: usize = 9;
/// Осадных машин в армии.
pub const ARMY_ENGINES: usize = 4;
/// Слотов гарнизона у города (руководство; маршал не нужен).
pub const GARRISON_SLOTS: usize = 6;
/// Гвардия маршала: юнит `knight`, 10 человек (`Units.txt SQUAD SIZE`).
pub const GUARD_UNIT: &str = "knight";
/// Шаг времени армий, игровые мс. Кратен такту 5000 мс — шаг не зависит от того, как кадры режут время.
pub const ARMY_STEP_MS: u64 = 100;
/// Позиции армий — мировые px × 1000 (мир 28 672 × 16 128, `castle_pt`).
pub const MPX: i64 = 1000;

/// Вера, без которой отряд не нанять (отчёт §«Армия»: сарацины — мусульмане, тевтонцы и храмовники —
/// католики). В `units.json` поля нет — правило движка, флаг `UNIT_FAITH`.
pub const UNIT_FAITH: [(&str, Faith); 3] = [
    ("saracen", Faith::Muslim),
    ("teutonic champion", Faith::Catholic),
    ("templar", Faith::Catholic),
];
/// «Только Орда» (отчёт): монгольская конница — только у держав культуры `Mongols` (`TrainUnits.txt`).
/// Списки культур это и так дают; правило держим явно, флаг `HORDE_ONLY`.
pub const HORDE_ONLY: [(&str, &str); 1] = [("mongol", "Mongols")];
/// Постройки, которые делают город «со стенами» — тогда возможна осада (отчёт: частокол, стена или вал).
pub const WALLS: [&str; 3] = ["palisade", "stone wall", "bulwark"];
/// Постройки, в городе с которыми армия садится на корабль (`BoardShip`).
pub const PORTS: [&str; 3] = ["docks", "harbour", "admiralty"];

// ---------------------------------------------------------------------------------------------
// таблицы
// ---------------------------------------------------------------------------------------------

/// Требование найма: постройка в городе провинции или товар державы (`horses`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Req {
    Building(BuildingId),
    Good(GoodId),
}

/// Тип отряда или машины (`units.json`: `design_table` = `Units.txt`, `unit_file` = `.unit`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitDef {
    pub id: String,
    /// RU-имя из `units.json` (`Texts/units`).
    pub name: String,
    /// `SQUAD SIZE`.
    pub size: u32,
    /// `GOLD` / `FOOD` (`Units.txt`; при пустом — `army_units.in2 cost`).
    pub gold: i64,
    pub food: i64,
    /// `WALK` / `RUN` (`Units.txt`); у машин без них — `.unit walk_speed` × 3/4 (флаг `ENGINE_SPEED`).
    pub walk: i64,
    pub run: i64,
    pub mounted: bool,
    /// Осадная машина (`.unit siege = 1`): идёт в слоты машин, не в отряды.
    pub siege: bool,
    /// `ENGINEERING` — нужный уровень Инженерии маршала (лестницы 0, таран/баллиста 1, катапульта 2,
    /// требюше 3).
    pub engineering: Option<u8>,
    /// Постройки и товары (`Defs/economy/units.in2`, иначе `Units.txt REQUIRE` + Training Grounds).
    pub requires: Vec<Req>,
    pub faith: Option<Faith>,
    /// Только державам этой культуры `TrainUnits.txt`.
    pub culture_only: Option<String>,
    /// Нанимается (есть цена; не гвардия, не стража, не башня).
    pub recruitable: bool,
    // ----- для боя Q15 (здесь только хранятся) -----
    pub ctk_melee: i64,
    pub ctk_ranged: i64,
    pub defence: i64,
    pub morale: i64,
    /// `ATTRN` (d, a) — атрит при осаде (Q17, `docs/calibration.md` §19).
    pub attrition: Vec<i64>,
    /// `HP` у машин.
    pub hp: Option<i64>,
    /// `DMG` ближний / дальний (`Units.txt`): Q17 — урон машин по стенам и воротам.
    pub dmg_melee: i64,
    pub dmg_ranged: i64,
}

/// Константы и правила армий.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArmyConst {
    /// `econst ArmyMaxFood` = 100 — обоз армии.
    pub max_food: i64,
    /// `econst ArmyEatTime` = 60 — секунд на единицу еды отряда (флаг `ARMY_FOOD_RATE`).
    pub eat_time_ms: u64,
    /// `econst HireMercenary` = 1000 (смысл не раскрыт, флаг `MERC_PRICE`).
    pub hire_mercenary: i64,
    /// `econst PlunderSpeed` / `SiegeSpeed` = 50; `SiegeEndMin/Max` = 10/120.
    pub plunder_speed: i64,
    pub siege_speed: i64,
    pub siege_end: (i64, i64),
    /// `econst Farmer5SiegeTime` = 200 — наместник 5★ (exe-notes §13).
    pub farmer5_siege_time: i64,
    /// `globals [Army] plunder_radius` = 750 px, `plunder_time` = 120 000 мс.
    pub plunder_radius: i64,
    pub plunder_time_ms: u64,
    /// `globals [CCastle] castle_guard_cap_0…3` = 10/20/30/40.
    pub guard_caps: [i64; 4],
}

/// Кандидаты, которых нет в данных (флаги — в `docs/ARMY.md`). Числа — интерим до калибровки в VM.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ArmyRules {
    /// `MAP_SPEED`: страт-скорость, мировые px/с = `WALK` самого медленного × % / 100.
    pub map_speed_pct: i64,
    /// `SEA_SPEED`: скорость корабля, мировые px/с.
    pub sea_speed: i64,
    /// `MEET_RADIUS`: враждебные армии ближе этого (мировые px) вступают в бой.
    pub meet_radius: i64,
    /// `CAMP_FOOD`: в лагере обоз тратится на этот % от обычного.
    pub camp_food_pct: i64,
    /// `GUARD_EATS`: гвардия ест как отряд.
    pub guard_eats: bool,
    /// `MERC_PRICE`: цена отряда наёмников, % цены своего (только золото).
    pub merc_price_pct: i64,
    /// `MERC_SPAWN`: проверка появления лагеря раз в N мс, шанс %, отрядов от/до, срок жизни.
    pub merc_check_ms: u64,
    pub merc_spawn_pct: i64,
    pub merc_squads: (u64, u64),
    pub merc_lifetime_ms: u64,
    /// `REFILL_PEOPLE`: пополнение стоит одного жителя, как найм.
    pub refill_people: i64,
    /// `PLUNDER_LOOT_FOOD`: грабёж фермы наполняет обоз до полного.
    pub plunder_fills_wagon: bool,
    /// `AUTO_RESOLVE`: до Q15 бой решает заглушка через N мс игрового времени («от равенства до
    /// разгрома 10–15 с»); осада — как только у города кончился запас. `None` — бой ждёт Q15.
    pub auto_resolve_ms: Option<u64>,
}

impl Default for ArmyRules {
    fn default() -> Self {
        Self {
            map_speed_pct: 200,
            sea_speed: 150,
            meet_radius: 160,
            camp_food_pct: 50,
            guard_eats: true,
            merc_price_pct: 50,
            merc_check_ms: 300_000,
            merc_spawn_pct: 25,
            merc_squads: (2, 5),
            merc_lifetime_ms: 1_200_000,
            refill_people: 1,
            plunder_fills_wagon: true,
            auto_resolve_ms: Some(12_000),
        }
    }
}

/// Таблицы армий: типы отрядов, списки найма по культурам, константы.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArmyTables {
    pub units: Vec<UnitDef>,
    pub index: HashMap<String, UnitId>,
    /// Особые отряды культуры державы (`TrainUnits.txt` `kingdom_cultures`).
    pub kingdom_units: HashMap<String, Vec<UnitId>>,
    /// Местные отряды культуры провинции (`province_cultures`, `low russ` … `hi french`).
    pub province_units: HashMap<String, Vec<UnitId>>,
    /// Добавки державы и провинции (`extra_units`: Киев → варяги, Александрия → верблюды, мамелюки).
    pub kingdom_extra: HashMap<String, Vec<UnitId>>,
    pub province_extra: HashMap<String, Vec<UnitId>>,
    /// Культура по ключу державы / провинции (`TrainUnits.txt`).
    pub kingdom_culture: HashMap<String, String>,
    pub province_culture: HashMap<String, String>,
    /// `army_units.in2 [unit_N]` → тип (стартовые гарнизоны `realms.ini [castle][army] type`).
    pub slot_unit: BTreeMap<u32, UnitId>,
    pub guard: UnitId,
    pub c: ArmyConst,
}

fn num(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_f64().map(|f| f as i64))
}

fn strs(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

impl ArmyTables {
    /// `units` — `units.json`, `constants` — `constants.json`; `building`/`good` — индексы `SimTables`.
    pub fn from_values(
        units: &Value,
        constants: &Value,
        building: &dyn Fn(&str) -> Option<BuildingId>,
        good: &dyn Fn(&str) -> Option<GoodId>,
    ) -> Result<Self, TableError> {
        let list = units
            .get("units")
            .and_then(Value::as_array)
            .ok_or_else(|| TableError("units.json: нет units".into()))?;
        let mut defs = Vec::new();
        let mut index = HashMap::new();
        let mut slot_unit = BTreeMap::new();
        for u in list {
            let Some(id) = u["id"].as_str() else { continue };
            let d = &u["design_table"];
            let f = &u["unit_file"];
            let au = &u["army_units_in2"];
            let size = num(&d["squad_size"])
                .or_else(|| num(&au["add"]))
                .unwrap_or(0)
                .max(0) as u32;
            let gold = num(&d["gold"])
                .or_else(|| num(&au["cost"]["gold"]))
                .unwrap_or(0);
            let food = num(&d["food"])
                .or_else(|| num(&au["cost"]["food"]))
                .unwrap_or(0);
            let siege = num(&f["siege"]) == Some(1);
            // машины без `WALK`: `.unit walk_speed` (30/40) в масштабе `Units.txt` (пехота 40 → 30)
            let walk = num(&d["walk_speed"])
                .or_else(|| num(&f["walk_speed"]).map(|w| w * 3 / 4))
                .unwrap_or(30);
            let run = num(&d["run_speed"]).unwrap_or(walk);
            let mut req_names = strs(u.get("economy_units_in2_req"));
            if req_names.is_empty() {
                req_names = strs(d.get("require"));
                if !req_names.is_empty() && !siege {
                    req_names.insert(0, "training grounds".into());
                }
            }
            let mut requires = Vec::new();
            for r in &req_names {
                if let Some(b) = building(r) {
                    requires.push(Req::Building(b));
                } else if let Some(g) = good(r) {
                    requires.push(Req::Good(g));
                }
            }
            let faith = UNIT_FAITH.iter().find(|(u, _)| *u == id).map(|&(_, f)| f);
            let culture_only = HORDE_ONLY
                .iter()
                .find(|(u, _)| *u == id)
                .map(|&(_, c)| c.to_owned());
            let no_ui = num(&au["list_in_ui"]) == Some(0) && !siege;
            let recruitable = size > 0
                && gold > 0
                && !no_ui
                && !matches!(id, "knight" | "knight guard" | "castle guard")
                && !id.contains("tower");
            let uid = defs.len() as UnitId;
            if let Some(slot) = au["slot"]
                .as_str()
                .and_then(|s| s.strip_prefix("unit_"))
                .and_then(|n| n.parse::<u32>().ok())
            {
                slot_unit.entry(slot).or_insert(uid);
            }
            index.insert(id.to_owned(), uid);
            defs.push(UnitDef {
                id: id.to_owned(),
                name: u["name"].as_str().unwrap_or(id).to_owned(),
                size,
                gold,
                food,
                walk,
                run,
                mounted: num(&f["mounted"]) == Some(1),
                siege,
                engineering: num(&d["engineering_level"]).map(|n| n.clamp(0, 3) as u8),
                requires,
                faith,
                culture_only,
                recruitable,
                ctk_melee: num(&d["ctk_melee"]).unwrap_or(0),
                ctk_ranged: num(&d["ctk_ranged"]).unwrap_or(0),
                defence: num(&d["defence"]).unwrap_or(0),
                morale: num(&d["morale"]).unwrap_or(0),
                attrition: d["attrition"]
                    .as_array()
                    .map(|a| a.iter().filter_map(num).collect())
                    .unwrap_or_default(),
                hp: num(&d["hp"]),
                dmg_melee: num(&d["dmg_melee"]).unwrap_or(0),
                dmg_ranged: num(&d["dmg_ranged"]).unwrap_or(0),
            });
        }
        let guard = *index
            .get(GUARD_UNIT)
            .ok_or_else(|| TableError("units.json: нет knight".into()))?;
        let tu = units
            .get("train_units")
            .ok_or_else(|| TableError("units.json: нет train_units".into()))?;
        let ids = |v: Option<&Value>| -> Vec<UnitId> {
            strs(v)
                .iter()
                .filter_map(|s| index.get(s).copied())
                .collect()
        };
        let lists = |key: &str| -> HashMap<String, Vec<UnitId>> {
            tu.get(key)
                .and_then(Value::as_object)
                .map(|m| {
                    m.iter()
                        .map(|(k, v)| (k.clone(), ids(v.get("units"))))
                        .collect()
                })
                .unwrap_or_default()
        };
        let owners = |key: &str| -> (HashMap<String, String>, HashMap<String, Vec<UnitId>>) {
            let mut cult = HashMap::new();
            let mut extra = HashMap::new();
            if let Some(m) = tu.get(key).and_then(Value::as_object) {
                for (k, v) in m {
                    cult.insert(k.clone(), v["culture"].as_str().unwrap_or("").to_owned());
                    let e = ids(v.get("extra_units"));
                    if !e.is_empty() {
                        extra.insert(k.clone(), e);
                    }
                }
            }
            (cult, extra)
        };
        let (kingdom_culture, kingdom_extra) = owners("kingdoms");
        let (province_culture, province_extra) = owners("provinces");
        let kingdom_units = lists("kingdom_cultures");
        let province_units = lists("province_cultures");

        let e = &constants["econst"];
        let g = &constants["globals"];
        let ci = |v: &Value, k: &str, d: i64| num(&v[k]).unwrap_or(d);
        let c = ArmyConst {
            max_food: ci(e, "ArmyMaxFood", 100),
            eat_time_ms: ci(e, "ArmyEatTime", 60).max(1) as u64 * 1000,
            hire_mercenary: ci(e, "HireMercenary", 1000),
            plunder_speed: ci(e, "PlunderSpeed", 50),
            siege_speed: ci(e, "SiegeSpeed", 50),
            siege_end: (ci(e, "SiegeEndMin", 10), ci(e, "SiegeEndMax", 120)),
            farmer5_siege_time: ci(e, "Farmer5SiegeTime", 200),
            plunder_radius: ci(&g["Army"], "plunder_radius", 750),
            plunder_time_ms: ci(&g["Army"], "plunder_time", 120_000).max(1) as u64,
            guard_caps: std::array::from_fn(|i| {
                ci(
                    &g["CCastle"],
                    &format!("castle_guard_cap_{i}"),
                    10 * (i as i64 + 1),
                )
            }),
        };
        Ok(Self {
            units: defs,
            index,
            kingdom_units,
            province_units,
            kingdom_extra,
            province_extra,
            kingdom_culture,
            province_culture,
            slot_unit,
            guard,
            c,
        })
    }

    pub fn unit(&self, id: &str) -> Option<UnitId> {
        self.index.get(id).copied()
    }

    /// Индекс типа по id; паника с понятным текстом — для тестов.
    pub fn u(&self, id: &str) -> UnitId {
        self.unit(id).unwrap_or_else(|| panic!("нет отряда {id}"))
    }

    pub fn def(&self, u: UnitId) -> &UnitDef {
        &self.units[u as usize]
    }

    /// Особые отряды державы (вкладка 1): культура державы + её добавки.
    pub fn kingdom_list(&self, kingdom_key: &str) -> Vec<UnitId> {
        let mut v = self
            .kingdom_culture
            .get(kingdom_key)
            .and_then(|c| self.kingdom_units.get(c))
            .cloned()
            .unwrap_or_default();
        for &u in self.kingdom_extra.get(kingdom_key).into_iter().flatten() {
            if !v.contains(&u) {
                v.push(u);
            }
        }
        v
    }

    /// Местные отряды региона (вкладка 2): культура провинции.
    pub fn local_list(&self, province_key: &str) -> Vec<UnitId> {
        self.province_culture
            .get(province_key)
            .and_then(|c| self.province_units.get(c))
            .cloned()
            .unwrap_or_default()
    }

    /// Местные особые отряды провинции (вкладка 3, двойная цена): `extra_units` провинции.
    pub fn local_special_list(&self, province_key: &str) -> Vec<UnitId> {
        self.province_extra
            .get(province_key)
            .cloned()
            .unwrap_or_default()
    }

    /// Потолок городской стражи по уровню замка 1…4 (`castle_guard_cap_0…3`).
    pub fn guard_cap(&self, castle_level: u32) -> i64 {
        self.c.guard_caps[(castle_level.clamp(1, 4) - 1) as usize]
    }
}

// ---------------------------------------------------------------------------------------------
// состояние
// ---------------------------------------------------------------------------------------------

/// Отряд (и машина): тип, бойцы, опыт (пороги ступеней — Q15).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Squad {
    pub unit: UnitId,
    pub men: u32,
    pub xp: u32,
}

impl Squad {
    pub fn full(t: &ArmyTables, unit: UnitId) -> Self {
        Self {
            unit,
            men: t.def(unit).size,
            xp: 0,
        }
    }
}

/// Приказы на карте (руководство с. 36–37, 65): буква / цифровой блок.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Order {
    March,
    Stop,
    Camp,
    Fortify,
    Attack,
    Siege,
    BoardShip,
    Land,
    BuildShip,
}

impl Order {
    pub const ALL: [Order; 9] = [
        Order::March,
        Order::Stop,
        Order::Camp,
        Order::Fortify,
        Order::Attack,
        Order::Siege,
        Order::BoardShip,
        Order::Land,
        Order::BuildShip,
    ];

    /// Клавиши: буква и цифра цифрового блока.
    pub fn keys(self) -> (char, u8) {
        match self {
            Order::March => ('W', 7),
            Order::Stop => ('T', 8),
            Order::Camp => ('C', 9),
            Order::Fortify => ('F', 4),
            Order::Attack => ('A', 5),
            Order::Siege => ('I', 6),
            Order::BoardShip => ('O', 1),
            Order::Land => ('N', 2),
            Order::BuildShip => ('U', 3),
        }
    }

    pub fn from_key(c: char) -> Option<Order> {
        let c = c.to_ascii_uppercase();
        Order::ALL.into_iter().find(|o| o.keys().0 == c)
    }

    pub fn from_numpad(n: u8) -> Option<Order> {
        Order::ALL.into_iter().find(|o| o.keys().1 == n)
    }
}

/// Куда идёт армия (цель приказа March / Attack / Siege).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Target {
    /// Просто дойти до провинции (к её замку).
    Province(ProvinceId),
    /// Дойти до точки поля (провинция точки, мировые px × [`MPX`]) и встать там.
    Point(ProvinceId, [i64; 2]),
    /// Атаковать армию.
    Army(ArmyId),
    /// Штурм города провинции.
    Town(ProvinceId),
    /// Осада города провинции.
    Siege(ProvinceId),
    /// Грабёж сельской зоны (индекс в `ProvinceState::zones`).
    Zone(ProvinceId, u16),
    /// Наём лагеря наёмников — подойти к нему.
    Camp(CampId),
    /// Дойти до причала провинции и сесть на корабль (`a_board.s`, Q32).
    Quay(ProvinceId),
}

/// Ребро пути: куда и как (суша, переправа, море).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Hop {
    pub to: ProvinceId,
    /// Точка прихода, мировые px × [`MPX`].
    pub pt: [i64; 2],
    pub link: super::army_map::LinkKind,
}

/// Что делает армия.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ArmyState {
    #[default]
    Idle,
    Marching,
    /// Лагерь (C): мораль восстанавливается (Q15), расход еды ниже.
    Camping {
        since_ms: u64,
    },
    /// Укреплённый лагерь (F, нужен Tactics).
    Fortified {
        since_ms: u64,
    },
    /// Только в старых сохранениях: корабль строился минуту (до Q36). Читается как «стоит».
    BuildingShip {
        ready_ms: u64,
    },
    /// В бою или осаде (`ArmyWorld::battles`).
    InBattle(BattleId),
}

/// Бунтовщики / лоялисты (Q18): армия без державы-хозяина и без маршала.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RebelTag {
    /// Против какой державы восстали (лоялисты — за кого воюют: прежний хозяин).
    pub against: usize,
    pub loyalist: bool,
    pub famous: bool,
    /// За кого лоялисты (прежний владелец провинции) — знамя и цвет державы; у бунтовщиков `None`.
    #[serde(default)]
    pub patron: Option<usize>,
}

/// Бонусы маршала, нужные карте (снимок [`MarshalBonuses`]; обновляет `refresh_army_bonuses`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ArmyBonus {
    pub map_speed_pct: i64,
    pub sea_speed_pct: i64,
    pub food_use_cut_pct: i64,
    pub plunder_speed_pct: i64,
    pub plunder_gold: i64,
    pub can_fortify: bool,
    pub can_build_ships: bool,
    /// Уровень Инженерии 0…3 (машины: [`super::knights_skills::SiegeEngines::for_level`]).
    pub engineering: u8,
    /// Осадное дело (Siegecraft) 10/20/50: Q17 — атрит по армии ×100/(100 + b) (exe-notes §17).
    #[serde(default)]
    pub siege_attrition_cut_pct: i64,
}

impl ArmyBonus {
    pub fn of(b: &MarshalBonuses) -> Self {
        let e = &b.engines;
        Self {
            map_speed_pct: b.map_speed_pct,
            sea_speed_pct: b.sea_speed_pct,
            food_use_cut_pct: b.food_use_cut_pct,
            plunder_speed_pct: b.plunder_speed_pct,
            plunder_gold: b.plunder_gold,
            can_fortify: b.can_fortify,
            can_build_ships: b.can_build_ships,
            engineering: if e.trebuchet {
                3
            } else if e.catapult {
                2
            } else if e.ram || e.ballista {
                1
            } else {
                0
            },
            siege_attrition_cut_pct: b.siege_attrition_cut_pct,
        }
    }
}

/// Армия на карте.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Army {
    pub id: ArmyId,
    /// Держава; у бунтовщиков — `None` и [`Army::rebel`].
    pub owner: Option<usize>,
    pub rebel: Option<RebelTag>,
    /// Маршал при дворе `owner` (у бунтовщиков нет).
    pub marshal: Option<KnightId>,
    /// Бойцов гвардии маршала (из 10).
    pub guard: u32,
    pub squads: Vec<Squad>,
    pub engines: Vec<Squad>,
    /// Где армия (последний пройденный замок).
    pub province: ProvinceId,
    /// Мировые px × [`MPX`].
    pub pos: [i64; 2],
    /// Направление последнего шага (мировые px × MPX) — для фигуры.
    pub heading: [i64; 2],
    /// Обоз, единицы еды × 1000 (потолок — `ArmyMaxFood` × 1000).
    pub food_milli: i64,
    /// Накопитель расхода, мс × отряды × %.
    pub eat_acc: i64,
    pub hungry: bool,
    pub state: ArmyState,
    pub path: Vec<Hop>,
    /// Цель похода — что начать по приходу.
    pub target: Option<Target>,
    pub at_sea: bool,
    pub bonus: ArmyBonus,
    /// Q18: бонус к атаке всех отрядов, % — звёзды знаменитого мятежника (вместо навыков маршала,
    /// флаг `REBEL_STAR_ATTACK`); у прочих армий 0.
    #[serde(default)]
    pub attack_pct: i64,
    /// Q18: бойцов при появлении (здоровье бунтовщиков `RebelsCampMinHealth` и порогов атаки);
    /// 0 — не следится (старое сохранение).
    #[serde(default)]
    pub max_men: u32,
    /// Маршал в своём городе (`CArmy::Deploy`, ячейка гостя — одна): фигуры на карте нет, обоз не
    /// тратится, можно нанимать, пополнять отряды и меняться с гарнизоном.
    #[serde(default)]
    pub in_town: bool,
    /// Бежит после проигранного боя (состояние 0x10 в exe, Q32): до конца пути боя не ищет, напасть на неё
    /// можно только приказом, на армию игрока — нельзя.
    #[serde(default)]
    pub fleeing: bool,
    /// Событие «лагерь» (Q40, [`CampRest`]).
    #[serde(default)]
    pub camp_rest: Option<CampRest>,
}

/// Событие морали «лагерь» (строка 23 `morale.csv`, `x:5639d0`): за [`CampRest::FULL_MS`] в простом лагере
/// растёт от 0 до полного, после ухода столько же спадает и лишь тогда исчезает. Укреплённый лагерь его не даёт
/// (`x:559a30` = 3). Пока оно есть, маршал ИИ снова лагерем не встаёт (`x:708a90`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CampRest {
    /// С какого времени растёт или спадает.
    pub since_ms: u64,
    /// В лагере — растёт.
    pub in_camp: bool,
    /// Сколько отдыха набрано к уходу, мс.
    pub from_ms: u64,
}

impl CampRest {
    pub const FULL_MS: u64 = 300_000;

    /// Отдых сейчас, 0…[`Self::FULL_MS`].
    pub fn value_ms(&self, now: u64) -> u64 {
        let dt = now.saturating_sub(self.since_ms).min(Self::FULL_MS);
        if self.in_camp {
            dt
        } else {
            self.from_ms * (Self::FULL_MS - dt) / Self::FULL_MS
        }
    }

    /// Следующее состояние: `camp` — с какого времени армия в простом лагере.
    pub fn step(cur: Option<Self>, camp: Option<u64>, now: u64) -> Option<Self> {
        match (cur, camp) {
            (Some(c), Some(_)) if c.in_camp => Some(c),
            (_, Some(since_ms)) => Some(Self {
                since_ms,
                in_camp: true,
                from_ms: 0,
            }),
            (Some(c), None) if c.in_camp => Some(Self {
                since_ms: now,
                in_camp: false,
                from_ms: c.value_ms(now),
            }),
            (c, None) => c.filter(|c| now < c.since_ms + Self::FULL_MS),
        }
    }
}

impl Army {
    pub fn kingdom(&self) -> Option<usize> {
        self.owner
    }

    /// Все отряды с гвардией (гвардия — отдельно).
    pub fn men(&self) -> u32 {
        self.guard + self.squads.iter().map(|s| s.men).sum::<u32>()
    }

    pub fn food(&self) -> i64 {
        self.food_milli / 1000
    }

    pub fn is_marching(&self) -> bool {
        matches!(self.state, ArmyState::Marching) && !self.path.is_empty()
    }

    /// С какого времени в лагере — простом или укреплённом.
    pub fn camp_since(&self) -> Option<u64> {
        match self.state {
            ArmyState::Camping { since_ms } | ArmyState::Fortified { since_ms } => Some(since_ms),
            _ => None,
        }
    }

    pub fn is_fleeing(&self) -> bool {
        self.fleeing && self.is_marching()
    }

    pub fn in_battle(&self) -> Option<BattleId> {
        match self.state {
            ArmyState::InBattle(b) => Some(b),
            _ => None,
        }
    }

    /// Скорость самого медленного (гвардия, отряды, машины), `Units.txt WALK`.
    pub fn slowest_walk(&self, t: &ArmyTables) -> i64 {
        let mut w = if self.guard > 0 || self.marshal.is_some() {
            t.def(t.guard).walk
        } else {
            i64::MAX
        };
        for s in self.squads.iter().chain(&self.engines) {
            w = w.min(t.def(s.unit).walk);
        }
        if w == i64::MAX { 30 } else { w }
    }

    /// Скорость самого быстрого (гвардия, отряды) — так армия бежит (`x:56bc70`).
    pub fn fastest_walk(&self, t: &ArmyTables) -> i64 {
        let guard = (self.guard > 0 || self.marshal.is_some()).then_some(t.guard);
        (self.squads.iter().map(|s| s.unit))
            .chain(guard)
            .map(|u| t.def(u).walk)
            .max()
            .unwrap_or(30)
    }

    /// Скорость на карте, мировые px/с: самый медленный (в бегстве — самый быстрый) × `MAP_SPEED` × (100 + Стратег) %; на море —
    /// `SEA_SPEED` × (100 + Адмирал) %.
    pub fn map_speed(&self, t: &ArmyTables, r: &ArmyRules) -> i64 {
        if self.at_sea {
            r.sea_speed * (100 + self.bonus.sea_speed_pct) / 100
        } else {
            let walk = if self.fleeing {
                self.fastest_walk(t)
            } else {
                self.slowest_walk(t)
            };
            walk * r.map_speed_pct / 100 * (100 + self.bonus.map_speed_pct) / 100
        }
    }
}

/// Гарнизон города: до 6 отрядов без маршала; стража из дозорной башни появляется при штурме.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Garrison {
    pub squads: Vec<Squad>,
}

/// Лагерь наёмников у города: отряды бывшей армии (или случайный набор), только за золото.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MercCamp {
    pub id: CampId,
    pub province: ProvinceId,
    pub pos: [i64; 2],
    pub squads: Vec<Squad>,
    pub until_ms: u64,
}

/// Восемь типов боя (отчёт §«Бой», таблица `Запуск боя`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum BattleKind {
    OpenField,
    Plunder,
    TownAssault,
    Siege,
    RiverCross,
    CampAssault,
    FortifiedCampAssault,
    Sea,
}

impl BattleKind {
    /// Морские бои — только автоматически.
    pub fn auto_only(self) -> bool {
        self == BattleKind::Sea
    }
}

/// Местность боя (руководство с. 40): равнины, лес, холмы, горы, вода.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Terrain {
    #[default]
    Plain,
    Forest,
    Hills,
    Mountains,
    Water,
}

/// Погода боя (частицы дождя и снега — `Defs/Misc/particles.in2`, отчёт §«Погода и время суток»):
/// ясных данных о влиянии нет, штраф стрелкам — флаг `WEATHER_RANGED`.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Weather {
    #[default]
    Clear,
    Rain,
    Snow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Side {
    Attacker,
    Defender,
}

/// Гонка продовольствия осады (Q17): запас защитника и шаг (`docs/calibration/exe-notes.md` §13–14).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SiegeState {
    /// Запас = (еда города + еда армий защитника) × 100.
    pub supply: i64,
    /// Шаг −25 × множители, раз в 0,5 с игрового времени (`SIEGE_STEP_MS`).
    pub step: i64,
    pub acc_ms: u64,
    /// Город голодает — Q17 решает сдачу (`SiegeEndMin…Max` × 100 и бросок).
    pub starving: bool,
}

/// Шаг осады, мс игрового времени (Q23d: обновление `CBattle` раз в 100 мс, шаг — каждый 5-й).
pub const SIEGE_STEP_MS: u64 = 500;

/// Бой (запрос и ход): армии сторон, гарнизон, тип, местность. Исход решает Q15 (или заглушка
/// [`super::army_world`]`::stub_resolve`) и закрывает [`super::SimWorld::finish_battle`].
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Battle {
    pub id: BattleId,
    pub kind: BattleKind,
    pub province: ProvinceId,
    pub pos: [i64; 2],
    pub terrain: Terrain,
    /// Ночной бой (отчёт §«Погода и время суток», ночной штурм лагеря): бросок от зерна боя,
    /// штраф стрелкам и ближнему бою — флаги `NIGHT_*`; Ночной охотник маршала — `night_attack_pct`.
    pub night: bool,
    /// Погода (дождь / снег — частицы `particles.in2`); штраф стрелкам — флаг `WEATHER_RANGED`.
    pub weather: Weather,
    pub attackers: Vec<ArmyId>,
    pub defenders: Vec<ArmyId>,
    /// Держава-атакующий (у бунтовщиков — та, против которой восстали, со знаком `rebel`).
    pub attacker_kingdom: Option<usize>,
    pub defender_kingdom: Option<usize>,
    /// Гарнизон города провинции защищается (штурм, осада).
    pub garrison: bool,
    /// Стража замка (штурм), бойцов: отряды по 20 (`guard_squads`, Q38).
    pub town_guard: i64,
    /// Грабёж: индекс зоны.
    pub zone: Option<u16>,
    pub started_ms: u64,
    /// Грабёж без защитника кончается сам к этому времени (`plunder_time` × 100 / (100 + Грабитель)).
    pub ends_ms: Option<u64>,
    pub siege: Option<SiegeState>,
}

/// Чем кончился бой — для `finish_battle`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Fate {
    Survives,
    Captured,
    Killed,
}

/// События армий (в общий поток `SimEvent::Army`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArmyEvent {
    Created {
        army: ArmyId,
        kingdom: usize,
    },
    Disbanded {
        army: ArmyId,
    },
    Arrived {
        army: ArmyId,
        province: ProvinceId,
    },
    BattleStarted {
        battle: BattleId,
        kind: BattleKind,
        province: ProvinceId,
    },
    BattleEnded {
        battle: BattleId,
        winner: Side,
        province: ProvinceId,
    },
    /// Обоз пуст — голод (мораль −4…−6, Q15).
    Starving {
        army: ArmyId,
    },
    Fed {
        army: ArmyId,
    },
    /// Маршала нет (погиб, в плену, ушёл со двора) — армия стала лагерем наёмников.
    Orphaned {
        army: ArmyId,
        camp: Option<CampId>,
    },
    CampAppeared {
        camp: CampId,
        province: ProvinceId,
    },
    CampGone {
        camp: CampId,
    },
    ZonePlundered {
        province: ProvinceId,
        zone: u16,
        by: Option<usize>,
        gold: i64,
    },
    /// Запас осаждённого города кончился (Q17 решает сдачу).
    SiegeStarving {
        battle: BattleId,
        province: ProvinceId,
    },
    ShipBuilt {
        army: ArmyId,
    },
    Embarked {
        army: ArmyId,
    },
    Landed {
        army: ArmyId,
        province: ProvinceId,
    },
}

/// Состояние всех армий мира (`SimWorld::armies`).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ArmyWorld {
    pub armies: BTreeMap<ArmyId, Army>,
    /// По провинциям: индекс = id − 1.
    pub garrisons: Vec<Garrison>,
    pub camps: Vec<MercCamp>,
    pub battles: BTreeMap<BattleId, Battle>,
    pub next_army: ArmyId,
    pub next_camp: CampId,
    pub next_battle: BattleId,
    /// Игровое время, до которого армии отшагали.
    pub time_ms: u64,
    pub next_merc_check_ms: u64,
    pub rules: ArmyRules,
}

impl ArmyWorld {
    pub fn get(&self, id: ArmyId) -> Option<&Army> {
        self.armies.get(&id)
    }

    pub fn of_kingdom(&self, k: usize) -> impl Iterator<Item = &Army> + '_ {
        self.armies.values().filter(move |a| a.owner == Some(k))
    }

    /// Армия маршала `id` державы `k`.
    pub fn led_by(&self, k: usize, id: KnightId) -> Option<&Army> {
        self.armies
            .values()
            .find(|a| a.owner == Some(k) && a.marshal == Some(id))
    }

    pub fn garrison(&self, p: ProvinceId) -> Option<&Garrison> {
        self.garrisons.get((p as usize).checked_sub(1)?)
    }

    pub fn in_province(&self, p: ProvinceId) -> impl Iterator<Item = &Army> + '_ {
        self.armies.values().filter(move |a| a.province == p)
    }

    pub fn camp(&self, id: CampId) -> Option<&MercCamp> {
        self.camps.iter().find(|c| c.id == id)
    }
}
