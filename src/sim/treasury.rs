//! Казна державы и инфляция.
//!
//! * Золото без потолка (может уйти в минус — что делает оригинал при банкротстве, не замерено: флаг
//!   `BANKRUPTCY`); благочестие и книги упираются в `MaxPiety`/`MaxBooks` = 1000 (в `econst` пометка
//!   «not used for now», но обучение и HUD Q23a показывают потолок).
//! * Инфляция (`inflation.in2`, формула Q23b — сходится на шести точках):
//!   потолок = кусочно-линейная интерполяция `[caps]` по **общему доходу** за такт;
//!   r = ⌊100 × казна / потолок⌋ (целый шаг важен: точка B даёт 26 %, а не 27 %);
//!   инфляция % = интерполяция `[inflation]` по r = clamp((r − 50) × 2, 0, 100);
//!   строка «Инфляция» = ⌊инфляция % × общий доход / 100⌋ — от дохода, а не от сальдо.
//!   Сверка с GRY: «≈ 28 000» = половина потолка при доходе ≈ 750 (55 714 → 27 857).

use super::tables::SimTables;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Treasury {
    pub gold: i64,
    pub piety: i64,
    pub books: i64,
    pub max_piety: i64,
    pub max_books: i64,
}

impl Treasury {
    /// Старт кампании: `StartGold` 1000, `StartFaith` 0.
    pub fn new(t: &SimTables) -> Self {
        Self {
            gold: t.econ.start_gold,
            piety: t.econ.start_faith,
            books: 0,
            max_piety: t.econ.max_piety,
            max_books: t.econ.max_books,
        }
    }

    /// Добавить благочестие с потолком (возвращает, сколько реально легло).
    pub fn add_piety(&mut self, n: i64) -> i64 {
        let before = self.piety;
        self.piety = (self.piety + n).clamp(0, self.max_piety);
        self.piety - before
    }

    pub fn add_books(&mut self, n: i64) -> i64 {
        let before = self.books;
        self.books = (self.books + n).clamp(0, self.max_books);
        self.books - before
    }

    /// Списать, если хватает.
    pub fn try_spend(&mut self, gold: i64, piety: i64, books: i64) -> bool {
        if self.gold < gold || self.piety < piety || self.books < books {
            return false;
        }
        self.gold -= gold;
        self.piety -= piety;
        self.books -= books;
        true
    }
}

/// Линейная интерполяция по отсортированной таблице (x, y); за краями — крайние значения.
fn lerp_table(table: &[(i64, i64)], x: i64) -> i64 {
    let (first, last) = (table[0], table[table.len() - 1]);
    if x <= first.0 {
        return first.1;
    }
    if x >= last.0 {
        return last.1;
    }
    for w in table.windows(2) {
        let ((x0, y0), (x1, y1)) = (w[0], w[1]);
        if x <= x1 {
            return y0 + (y1 - y0) * (x - x0) / (x1 - x0);
        }
    }
    last.1
}

/// Потолок казны при валовом доходе `gross` за такт.
pub fn treasury_cap(t: &SimTables, gross: i64) -> i64 {
    lerp_table(&t.inflation_caps, gross.max(0))
}

/// Инфляция, % (0…100) при казне `gold` и общем доходе `gross` (Q23b).
pub fn inflation_pct(t: &SimTables, gold: i64, gross: i64) -> i64 {
    let cap = treasury_cap(t, gross);
    if cap <= 0 || gold <= 0 {
        return 0;
    }
    let r = gold.saturating_mul(100) / cap;
    lerp_table(&t.inflation_curve, r).clamp(0, 100)
}

/// Строка «Инфляция»: ⌊инфляция % × общий доход / 100⌋ (Q23b: точка A — 8 % от 66 = 5).
pub fn inflation_deduction(gross: i64, infl_pct: i64) -> i64 {
    if gross <= 0 {
        0
    } else {
        gross * infl_pct / 100
    }
}
