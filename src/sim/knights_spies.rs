//! Миссии шпионов (`Defs/Knights/spies.ini` → `spies.json`): данные и типы. Исполнение миссий — Q13.
//!
//! У каждой миссии шанс провала «c1 − звёзды × c2» проверяется раз в `check_interval` мс;
//! формулы успеха (a1…a10, r1…r4, p1/p2, ai1…ai4) разобраны в `formula_comments` и пока не
//! исполняются — флаг `SPY_MISSIONS` (Q13).

use std::collections::BTreeMap;

use serde_json::Value;

use super::court::{Knight, Special};
use super::tables::Profession;

/// Роль внедрённого шпиона при чужом дворе: от неё зависит список миссий (`available_when_spy_is`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SpyRole {
    Marshal,
    Spy,
    Cleric,
    Trader,
    Farmer,
    Builder,
    Rebel,
    Pope,
    Crusader,
    King,
}

impl SpyRole {
    pub fn key(self) -> &'static str {
        match self {
            SpyRole::Marshal => "marshal",
            SpyRole::Spy => "spy",
            SpyRole::Cleric => "cleric",
            SpyRole::Trader => "trader",
            SpyRole::Farmer => "farmer",
            SpyRole::Builder => "builder",
            SpyRole::Rebel => "rebel",
            SpyRole::Pope => "pope",
            SpyRole::Crusader => "crusader",
            SpyRole::King => "king",
        }
    }

    pub fn parse(s: &str) -> Option<SpyRole> {
        [
            SpyRole::Marshal,
            SpyRole::Spy,
            SpyRole::Cleric,
            SpyRole::Trader,
            SpyRole::Farmer,
            SpyRole::Builder,
            SpyRole::Rebel,
            SpyRole::Pope,
            SpyRole::Crusader,
            SpyRole::King,
        ]
        .into_iter()
        .find(|r| r.key() == s)
    }

    /// Роль по рыцарю, чьё место занял шпион (его «кукла» при чужом дворе).
    pub fn of(puppet: &Knight) -> SpyRole {
        match puppet.special {
            Special::Pope | Special::Patriarch => return SpyRole::Pope,
            Special::Crusader => return SpyRole::Crusader,
            Special::None => {}
        }
        if puppet.royal_role == Some(super::court::RoyalRole::King) {
            return SpyRole::King;
        }
        match puppet.profession {
            Profession::Marshal => SpyRole::Marshal,
            Profession::Merchant => SpyRole::Trader,
            Profession::Cleric => SpyRole::Cleric,
            Profession::Landlord => SpyRole::Farmer,
            Profession::Builder => SpyRole::Builder,
            Profession::Spy => SpyRole::Spy,
        }
    }

    /// Раздел `menu.in2` с приказами шпиона в этой роли (`spy_marshal`…).
    pub fn menu_key(self) -> String {
        format!("spy_{}", self.key())
    }
}

/// Миссия шпиона.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpyMission {
    pub id: String,
    /// Шанс попасться за проверку: `c1 − звёзды × c2`, %.
    pub c1: i64,
    pub c2: i64,
    pub check_interval_ms: u64,
    /// Базовая вероятность, с которой ИИ берётся за миссию.
    pub basic_chance: i64,
    /// Прочие параметры формул: `a1`…`a10`, `r1`…`r4`, `p1`, `p2`, `ai1`…`ai4`.
    pub params: BTreeMap<String, i64>,
    pub roles: Vec<SpyRole>,
    pub name: String,
    pub tooltip: String,
    pub comments: Vec<String>,
}

impl SpyMission {
    pub fn from_json(v: &Value) -> Result<Self, String> {
        let id = v["id"]
            .as_str()
            .ok_or("spies.json: миссия без id")?
            .to_owned();
        let int = |k: &str| v[k].as_i64().unwrap_or(0);
        let mut params = BTreeMap::new();
        if let Some(o) = v.as_object() {
            for (k, x) in o {
                let is_param = k.len() >= 2
                    && (k.starts_with('a') || k.starts_with('r') || k.starts_with('p'))
                    && k[1..].chars().all(|c| c.is_ascii_digit() || c == 'i')
                    && k != "c1"
                    && k != "c2";
                if is_param && let Some(n) = x.as_i64() {
                    params.insert(k.clone(), n);
                }
            }
        }
        let roles = v["available_when_spy_is"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|r| r.as_str().and_then(SpyRole::parse))
                    .collect()
            })
            .unwrap_or_default();
        Ok(Self {
            c1: int("c1"),
            c2: int("c2"),
            check_interval_ms: v["check_interval"].as_u64().unwrap_or(60_000),
            basic_chance: int("basic_chance"),
            params,
            roles,
            name: v["name"].as_str().unwrap_or(&id).to_owned(),
            tooltip: v["tooltip"].as_str().unwrap_or("").to_owned(),
            comments: v["formula_comments"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|c| c.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default(),
            id,
        })
    }

    /// Шанс попасться за одну проверку, % (не меньше 0).
    pub fn catch_pct(&self, stars: u8) -> i64 {
        (self.c1 - self.c2 * stars as i64).max(0)
    }

    pub fn param(&self, key: &str) -> i64 {
        self.params.get(key).copied().unwrap_or(0)
    }

    pub fn available_for(&self, role: SpyRole) -> bool {
        self.roles.contains(&role)
    }
}

/// Миссии для роли, в порядке файла.
pub fn missions_for(missions: &[SpyMission], role: SpyRole) -> Vec<&SpyMission> {
    missions.iter().filter(|m| m.available_for(role)).collect()
}
