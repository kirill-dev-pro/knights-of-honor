//! Двор: ровно столько, сколько нужно экономике (жалованье, наместники, торговцы). Полный двор — Q9.
//!
//! **Жалованье — кумулятивная лестница** (Q23b, вопрос 4, закрыт): `Upkeep<Класс>N` = **суммарное**
//! жалованье при N рыцарях одного класса (10, 30, 50, 100, 150, 300, 500, 1000, 2000), а не цена N-го:
//! маршалы 10 → 30 → 50. Классы считаются отдельно (шпион начинает свою лестницу с 10). Король не
//! считается (при короле-полководце сумма та же). **Торговцы бесплатны**: строки в книге для них нет,
//! `UpkeepTrader*` в 1.05 мёртвы ([`super::economy::SimConfig::traders_pay_wages`] = false). Клир,
//! управляющие и зодчие — платные по своим лестницам (строки в книге есть; суммы не мерились).

use std::collections::BTreeMap;

use super::tables::{Profession, SimTables};

pub type KnightId = u32;

/// Максимум рыцарей при дворе (руководство: 9 слотов; в данных числа нет).
pub const COURT_SLOTS: usize = 9;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Knight {
    pub profession: Profession,
    /// Звёзды 0…5 (наместники; у маршала — уровень).
    pub stars: u8,
    /// Член королевской семьи — без жалованья.
    pub royal: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Court {
    pub knights: BTreeMap<KnightId, Knight>,
    next_id: KnightId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CourtError {
    Full,
    NoGold,
}

impl Court {
    pub fn add(&mut self, k: Knight) -> Result<KnightId, CourtError> {
        if self.knights.len() >= COURT_SLOTS {
            return Err(CourtError::Full);
        }
        let id = self.next_id;
        self.next_id += 1;
        self.knights.insert(id, k);
        Ok(id)
    }

    pub fn remove(&mut self, id: KnightId) -> Option<Knight> {
        self.knights.remove(&id)
    }

    pub fn get(&self, id: KnightId) -> Option<&Knight> {
        self.knights.get(&id)
    }

    /// Платных рыцарей профессии (без королевской семьи).
    pub fn paid_count(&self, p: Profession) -> usize {
        self.knights
            .values()
            .filter(|k| k.profession == p && !k.royal)
            .count()
    }

    /// Жалованье за такт по всем профессиям.
    pub fn wages(&self, t: &SimTables, traders_pay: bool) -> i64 {
        Profession::ALL
            .iter()
            .filter(|p| traders_pay || **p != Profession::Merchant)
            .map(|p| wage_for(t, *p, self.paid_count(*p)))
            .sum()
    }
}

/// Суммарное жалованье за такт при `n` платных рыцарях профессии (лестница кумулятивная).
/// Больше девяти не бывает (9 слотов двора); на всякий случай — значение девятой ступени.
pub fn wage_for(t: &SimTables, p: Profession, n: usize) -> i64 {
    if n == 0 {
        return 0;
    }
    let pi = Profession::ALL.iter().position(|x| *x == p).unwrap();
    t.econ.upkeep[pi][n.min(9) - 1]
}

/// Цена найма (`Hire<Профессия>` = 1000 у всех).
pub fn hire_cost(t: &SimTables, p: Profession) -> i64 {
    let pi = Profession::ALL.iter().position(|x| *x == p).unwrap();
    t.econ.hire[pi]
}
