//! Сила державы (Kingdom Power): −5…+5.
//!
//! * Диапазон в данных не записан: руководство −5…+5; согласуются `RRKPMinCap/MaxCap` = −5/5 и
//!   `ChangeRelKPDrop` = −5.
//! * Цена ступени (`KPI*`, интерпретация разбора): благочестие = 100 × провинции + 50 × иноверные + 50 ×
//!   инокультурные; золото = 400 × провинции + 500 × иноверные + 200 × инокультурные; число провинций
//!   зажато в 1…30 (`KPIMinRealms`/`KPIMaxRealms`); талант «Экономика» снижает цену на 10/20/30 %.
//!   От текущей ступени цена не зависит. `KPIMinTime`/`KPIMaxTime` (300/1800) — вероятно, время подъёма;
//!   пока подъём мгновенный (флаг `KP_RAISE_TIME`).
//! * Доход: +`KPProdMod` = 10 % базового дохода за каждую ступень (GRY: +185 за такт при +5); счастье:
//!   ×3 за плюс, ×1 за минус (`hconst kingdompowerpos/neg`).
//! * Потери (`KPD*` 1.05): военный налог 1, бесчестье союза 2, разрыв торговли 1, пакта 2, союза 3, …

use super::tables::SimTables;

pub const KP_MIN: i64 = -5;
pub const KP_MAX: i64 = 5;

/// Поводы потерять Силу (`econst KPD*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KpLoss {
    DishonorAlliance,
    DishonorMarriage,
    WarTax,
    KillUnhappy,
    KingKilled,
    NoHeirs,
    BreakTrade,
    BreakNap,
    BreakAlliance,
    AttackRelative,
    AttackFriend,
    AttackSoon,
    GrantIndependence,
    VassalClaimIndependence,
    BossClaimIndependence,
}

impl KpLoss {
    pub fn key(self) -> &'static str {
        match self {
            KpLoss::DishonorAlliance => "KPDDishonorAlliance",
            KpLoss::DishonorMarriage => "KPDDishonorMarriage",
            KpLoss::WarTax => "KPDWarTax",
            KpLoss::KillUnhappy => "KPDKillUnhappy",
            KpLoss::KingKilled => "KPDKingKilled",
            KpLoss::NoHeirs => "KPDNoHeirs",
            KpLoss::BreakTrade => "KPDBreakTrade",
            KpLoss::BreakNap => "KPDBreakNAP",
            KpLoss::BreakAlliance => "KPDBreakAlliance",
            KpLoss::AttackRelative => "KPDAttackRelative",
            KpLoss::AttackFriend => "KPDAttackFriend",
            KpLoss::AttackSoon => "KPDAttackSoon",
            KpLoss::GrantIndependence => "KPDGrantIndependence",
            KpLoss::VassalClaimIndependence => "KPDVassClaimIndependence",
            KpLoss::BossClaimIndependence => "KPDBossClaimIndependence",
        }
    }

    pub fn amount(self, t: &SimTables) -> i64 {
        t.econst_raw.get(self.key()).copied().unwrap_or(0)
    }
}

/// Цена следующей ступени Силы: (благочестие, золото).
pub fn raise_cost(
    t: &SimTables,
    realms: i64,
    other_religion: i64,
    other_culture: i64,
    economy_stars: u8,
) -> (i64, i64) {
    let e = &t.econ;
    let n = realms.clamp(e.kpi_min_realms, e.kpi_max_realms);
    let (r, c) = (other_religion.clamp(0, n), other_culture.clamp(0, n));
    let piety = e.kpi_piety_base
        + n * e.kpi_piety_realm_base
        + r * e.kpi_piety_religion_add
        + c * e.kpi_piety_culture_add;
    let gold = e.kpi_gold_base
        + n * e.kpi_gold_realm_base
        + r * e.kpi_gold_religion_add
        + c * e.kpi_gold_culture_add;
    let disc = 100 - t.king_economy.kp_discount(economy_stars);
    (piety * disc / 100, gold * disc / 100)
}

/// Прибавка к доходу от Силы, % базового дохода.
pub fn income_pct(t: &SimTables, kp: i64) -> i64 {
    kp * t.econ.kp_prod_mod
}

/// Вклад Силы в счастье провинций.
pub fn happiness(t: &SimTables, kp: i64) -> i64 {
    let h = &t.happiness;
    if !h.kingdom_power {
        0
    } else if kp > 0 {
        kp * h.kingdom_power_pos
    } else {
        kp * h.kingdom_power_neg
    }
}
