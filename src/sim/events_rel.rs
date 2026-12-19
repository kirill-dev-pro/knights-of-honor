//! Минимальные парные отношения держав −1000…1000 и договоры, которых нет в ядре Q5 (флаг
//! `RELATIONS_MINIMAL`). Ядро Q5 знает только войны (`SimWorld::wars`) и торговые договоры
//! (`SimWorld::trade_agreements`). Событиям Q20 нужны ещё:
//!
//! * число отношения пары — «улучшить отношения с <KINGDOM> на +<REL>» (`econst Rel*`);
//! * пакт о ненападении и союз — `stance = 2 / 4` в `unite_*.ini [relation_N]`;
//! * браки домов — свадьбы событий «Брак» и «Приданое» (до Q10 династии нет);
//! * «удвоенная торговля» — уступка в «Прекращении торговли» (до Q8/Q11 в доход не входит).
//!
//! Q11 (дипломатия) заменит это хранилище своим: формат пар и пределы те же (`RelWarMax`, `KDRel*`), а
//! стартовые значения из `kingdoms_provinces.json relations_non_default` сюда пока не грузятся.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

/// Пределы отношения (руководство и `econst`: «от ненависти −1000 до гармонии 1000»).
pub const REL_MIN: i32 = -1000;
pub const REL_MAX: i32 = 1000;

/// Договор пары сверх войны и торговли (`stance` в `unite_*.ini`: 0 мир, 1 война, 2 пакт, 4 союз).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pact {
    NonAggression,
    Alliance,
}

fn pair(a: usize, b: usize) -> (u16, u16) {
    (a.min(b) as u16, a.max(b) as u16)
}

/// Отношения, договоры и браки по парам держав (индексы `SimWorld::kingdoms`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Relations {
    /// Пары с ненулевым отношением.
    #[serde(with = "pair_map")]
    values: BTreeMap<(u16, u16), i32>,
    #[serde(with = "pair_map")]
    pacts: BTreeMap<(u16, u16), Pact>,
    /// Браки домов (событие «Брак», «Приданое»).
    pub marriages: BTreeSet<(u16, u16)>,
    /// Пары с удвоенной торговлей («Прекращение торговли»: согласие).
    pub double_trade: BTreeSet<(u16, u16)>,
}

impl Relations {
    pub fn get(&self, a: usize, b: usize) -> i32 {
        if a == b {
            return REL_MAX;
        }
        self.values.get(&pair(a, b)).copied().unwrap_or(0)
    }

    pub fn set(&mut self, a: usize, b: usize, v: i32) {
        if a == b {
            return;
        }
        let v = v.clamp(REL_MIN, REL_MAX);
        if v == 0 {
            self.values.remove(&pair(a, b));
        } else {
            self.values.insert(pair(a, b), v);
        }
    }

    /// Изменить отношение на `delta` с потолком ±1000; возвращает новое значение.
    pub fn add(&mut self, a: usize, b: usize, delta: i64) -> i32 {
        let v = (self.get(a, b) as i64 + delta).clamp(REL_MIN as i64, REL_MAX as i64) as i32;
        self.set(a, b, v);
        v
    }

    pub fn pact(&self, a: usize, b: usize) -> Option<Pact> {
        self.pacts.get(&pair(a, b)).copied()
    }

    pub fn set_pact(&mut self, a: usize, b: usize, p: Option<Pact>) {
        match p {
            Some(p) if a != b => {
                self.pacts.insert(pair(a, b), p);
            }
            _ => {
                self.pacts.remove(&pair(a, b));
            }
        }
    }

    pub fn marry(&mut self, a: usize, b: usize) {
        if a != b {
            self.marriages.insert(pair(a, b));
        }
    }

    pub fn married(&self, a: usize, b: usize) -> bool {
        self.marriages.contains(&pair(a, b))
    }

    pub fn set_double_trade(&mut self, a: usize, b: usize) {
        self.double_trade.insert(pair(a, b));
    }

    /// Все пары с ненулевым отношением: ((a, b), значение).
    pub fn iter(&self) -> impl Iterator<Item = ((usize, usize), i32)> + '_ {
        self.values
            .iter()
            .map(|(&(a, b), &v)| ((a as usize, b as usize), v))
    }

    /// Держава ушла с карты: договоры с ней теряют смысл (отношения остаются — она может вернуться).
    pub fn forget_pacts(&mut self, k: usize) {
        self.pacts
            .retain(|&(a, b), _| a as usize != k && b as usize != k);
    }
}

/// JSON не знает ключей-кортежей: пары пишутся списком `[a, b, значение]`.
mod pair_map {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer, V: Serialize>(
        m: &BTreeMap<(u16, u16), V>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        s.collect_seq(m.iter().map(|(&(a, b), v)| (a, b, v)))
    }

    pub fn deserialize<'de, D: Deserializer<'de>, V: Deserialize<'de>>(
        d: D,
    ) -> Result<BTreeMap<(u16, u16), V>, D::Error> {
        let v: Vec<(u16, u16, V)> = Vec::deserialize(d)?;
        Ok(v.into_iter().map(|(a, b, x)| ((a, b), x)).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relations_clamp_and_pairs() {
        let mut r = Relations::default();
        assert_eq!(r.add(3, 1, 700), 700);
        assert_eq!(r.add(1, 3, 700), REL_MAX);
        assert_eq!(r.get(3, 1), 1000);
        assert_eq!(r.add(1, 3, -2500), REL_MIN);
        r.set(1, 3, 0);
        assert_eq!(r.iter().count(), 0);
        r.set_pact(5, 2, Some(Pact::Alliance));
        assert_eq!(r.pact(2, 5), Some(Pact::Alliance));
        r.forget_pacts(5);
        assert_eq!(r.pact(2, 5), None);
        assert_eq!(r.get(4, 4), REL_MAX);
        r.set(7, 2, -300);
        r.set_pact(2, 7, Some(Pact::NonAggression));
        let j = serde_json::to_string(&r).unwrap();
        assert_eq!(serde_json::from_str::<Relations>(&j).unwrap(), r);
    }
}
