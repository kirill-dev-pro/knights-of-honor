//! Тесты экономического ядра на числах 1.05 (`docs/data/json-full/`) и замерах Q23a/Q23b
//! (`docs/calibration.md`). Headless: таблицы и мир читаются с диска, Bevy не нужен.

use std::path::Path;
use std::sync::OnceLock;

use crate::data::world::{Period, WorldData, WorldSources};

use super::clock::{SimClock, SpeedKey, TICK_MS_CALIBRATED_Q23A, TICK_MS_DEFAULT, TICK_MS_PLAN};
use super::court::{Court, Knight, wage_for};
use super::economy::{Balance, SimConfig, province_output};
use super::features::{FeatureMode, Q23A_NO_SALT, Q23A_SALT, allocate};
use super::goods::{
    ExoticUpkeepModel, PartnerStats, TradeMode, advantages_for, can_recruit_cavalry, exotic_upkeep,
    trade_income,
};
use super::happiness::{
    RebelArmy, RebelLedger, TaxRate, loyalist_squads, rebel_squads, revolt_risk,
};
use super::power::{self, KP_MAX, KP_MIN, KpLoss};
use super::tables::{
    Advantage, AdvantageSet, BonusSite, EXOTICS_COUNT, Faith, Feature, FeatureSet, GOODS_COUNT,
    GoodSet, Profession, ReligionState, SimSources, SimTables,
};
use super::town::{Availability, BuildCtx, Construction, Lock, TOWN_SLOTS, Town};
use super::treasury::{Treasury, inflation_deduction, inflation_pct, treasury_cap};
use super::world::{ActionError, SimEvent, SimWorld};
use super::zones::{ZONE_GROW_MS, ZONE_RESETTLE_MS, Zone, ZoneKind, grow};

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

pub(super) fn read(rel: &str) -> Vec<u8> {
    let p = Path::new(ROOT).join(rel);
    std::fs::read(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

fn sources(dir: &str) -> Vec<Vec<u8>> {
    SimSources::FILES
        .iter()
        .map(|f| read(&format!("{dir}/{f}")))
        .collect()
}

fn load_tables(dir: &str) -> SimTables {
    let b = sources(dir);
    SimTables::from_sources(&SimSources {
        constants: &b[0],
        buildings: &b[1],
        goods: &b[2],
        advantages: &b[3],
        happiness_rebels: &b[4],
        religion: &b[5],
        skills: &b[6],
        units: &b[7],
        kingdoms_provinces: &b[8],
    })
    .expect("SimTables")
}

pub(super) fn t() -> &'static SimTables {
    static T: OnceLock<SimTables> = OnceLock::new();
    T.get_or_init(|| load_tables("docs/data/json-full"))
}

pub(super) fn wd() -> &'static WorldData {
    static W: OnceLock<WorldData> = OnceLock::new();
    W.get_or_init(|| {
        let f = |n: &str| read(&format!("web/assets/data/{n}.json"));
        let (kp, names, b, pr, her, kings, texts) = (
            f("kingdoms_provinces"),
            f("names_en_ru"),
            f("buildings"),
            f("provinces"),
            f("heraldry"),
            f("kings"),
            f("ui_texts"),
        );
        WorldData::from_sources(&WorldSources {
            kingdoms_provinces: &kp,
            names_en_ru: &names,
            buildings: &b,
            provinces: &pr,
            heraldry: &her,
            kings: &kings,
            ui_texts: &texts,
        })
        .expect("WorldData")
    })
}

pub(super) fn high() -> SimWorld {
    SimWorld::new(wd(), t(), Period::High, 0, SimConfig::default())
}

/// Сколько тактов покрывают `ms` игрового времени.
fn ticks(w: &SimWorld, ms: u64) -> u64 {
    ms.div_ceil(w.clock.tick_ms)
}

pub(super) fn kingdom(w: &SimWorld, key: &str) -> usize {
    w.kingdom_index(key)
        .unwrap_or_else(|| panic!("нет государства {key}"))
}

// ---------------------------------------------------------------------------------------------
// таблицы 1.05
// ---------------------------------------------------------------------------------------------

#[test]
fn tables_load_1_05_counts() {
    let t = t();
    assert_eq!(t.buildings.len(), 68);
    assert_eq!(t.town_levels.len(), 12);
    assert_eq!(t.goods.iter().filter(|g| !g.exotic).count(), GOODS_COUNT);
    assert_eq!(t.goods.iter().filter(|g| g.exotic).count(), EXOTICS_COUNT);
    assert_eq!(t.advantages.len(), 10);
    assert_eq!(t.feature_names.len(), 8);
    assert_eq!(t.town_templates.len(), 16);
    assert_eq!(t.devlevels.len(), 12);
    assert_eq!(t.religion.len(), 6);
    // опечатка `iweight` в `small poor` — вес 0
    assert_eq!(t.town_template("small poor").unwrap().weight, 0);
    assert_eq!(t.town_template("small good").unwrap().weight, 400);
}

#[test]
fn econst_1_05_values() {
    let e = &t().econ;
    assert_eq!(e.tax, [0, 5, 0, 0, 10]);
    assert_eq!(
        (
            e.gold_base,
            e.gold_per_town_level,
            e.gold_per_market,
            e.gold_per_merchants
        ),
        (10, 1, 5, 30)
    );
    assert_eq!(e.trader_bonus_per_level, 10);
    assert_eq!(e.upkeep_exotic, 100);
    assert_eq!((e.max_piety, e.max_books, e.start_gold), (1000, 1000, 1000));
    assert_eq!(e.kp_prod_mod, 10);
    assert_eq!(e.orthodox_hq_total_inc_perc, 10);
    assert_eq!(
        (e.war_taxes_per_villager, e.war_taxes_recovery_time),
        (50, 300_000)
    );
    assert_eq!((e.kpi_min_realms, e.kpi_max_realms), (1, 30));
    assert_eq!((e.cath_count, e.merch_count, e.univ_count), (5, 5, 5));
    let gems = &t().goods[t().good("gems").unwrap() as usize];
    assert!(gems.exotic);
    assert_eq!((gems.cost_gold, gems.import_ms), (3000, 30_000));
    assert_eq!(t().king_economy.gold_per_town, [1, 2, 3]);
    assert_eq!(t().king_economy.kp_discount_pct, [10, 20, 30]);
}

#[test]
fn web_copies_identical_to_docs() {
    for f in SimSources::FILES {
        assert_eq!(
            read(&format!("web/assets/data/{f}")),
            read(&format!("docs/data/json-full/{f}")),
            "{f}: копия в web/assets/data расходится с docs/data/json-full"
        );
    }
}

// ---------------------------------------------------------------------------------------------
// город
// ---------------------------------------------------------------------------------------------

#[test]
fn town_levels_total_cost_22200_gold_2350_food() {
    let t = t();
    let gold: i64 = t.town_levels.iter().map(|l| l.cost_gold).sum();
    let food: i64 = t.town_levels.iter().map(|l| l.cost_food).sum();
    assert_eq!((gold, food), (22_200, 2_350));
    let castle: Vec<u32> = t.town_levels.iter().map(|l| l.castle_level).collect();
    assert_eq!(castle, [1, 1, 1, 2, 2, 2, 3, 3, 3, 4, 4, 4]);
    let top = Town::new(12).level_bonus(t);
    assert_eq!((top.gold, top.food, top.piety, top.workers), (6, 3, 3, 1));
    assert_eq!(Town::new(12).castle_level(), 4);
    assert_eq!(Town::new(1).base_food_storage(t), 100);
}

fn ctx_all<'a>(f: FeatureSet, faith: Faith, wonders: &'a dyn Fn(usize) -> u32) -> BuildCtx<'a> {
    BuildCtx {
        features: f,
        faith,
        wonders_in_europe: wonders,
    }
}

#[test]
fn building_requirements_override_slots_and_wonders() {
    let t = t();
    let zero = |_: usize| 0u32;
    let ctx = ctx_all(FeatureSet::default(), Faith::Catholic, &zero);
    let (market, tax, guild) = (
        t.b("market"),
        t.b("taxcollector's office"),
        t.b("merchant guild"),
    );

    let mut town = Town::new(1);
    let Availability::Locked(locks) = town.availability(t, market, &ctx) else {
        panic!("рынок на уровне 1 закрыт")
    };
    assert!(locks.contains(&Lock::CastleLevel(2)));
    assert!(locks.contains(&Lock::Building(tax)));

    town.level = 4;
    town.complete(t, tax);
    assert_eq!(town.availability(t, market, &ctx), Availability::Available);
    town.complete(t, market);
    // гильдия — улучшение рынка: встаёт на его место, мест не прибавляется
    let slots = town.slots_used(t);
    town.level = 12;
    for b in ["tailor", "winery"] {
        town.built.push(t.b(b));
    }
    let slots = slots + 2;
    assert_eq!(town.availability(t, guild, &ctx), Availability::Available);
    town.complete(t, guild);
    assert_eq!(town.slots_used(t), slots);
    assert!(!town.has(market) && town.has(guild));
    assert!(
        town.has_or_upgrade(t, market),
        "гильдия закрывает требование «рынок»"
    );
    assert_eq!(town.availability(t, market, &ctx), Availability::Upgraded);

    // особенность и вера — «никогда»
    let mine = t.b("brinepit mine");
    assert_eq!(
        Town::new(3).availability(t, mine, &ctx),
        Availability::Never(vec![Lock::Feature(Feature::Salt)])
    );
    assert_eq!(
        Town::new(6).availability(t, t.b("mosque"), &ctx),
        Availability::Never(vec![Lock::Religion])
    );
    // чудо: 5 соборов на Европу
    let five = |_: usize| 5u32;
    let mut big = Town::new(12);
    for b in ["church", "wax maker", "dyes workshop", "sculptors guild"] {
        big.built.push(t.b(b));
    }
    let ctx5 = ctx_all(FeatureSet::default(), Faith::Catholic, &five);
    let Availability::Locked(locks) = big.availability(t, t.b("cathedral"), &ctx5) else {
        panic!("шестой собор закрыт")
    };
    assert_eq!(locks, vec![Lock::WonderCap]);
    // 18 мест: девятнадцатая постройка (не улучшение) закрыта
    let granary = t.b("granary");
    let mut full = Town::new(12);
    full.built = (0..t.buildings.len())
        .filter(|&b| b != granary && t.buildings[b].upgrade_of.is_none())
        .take(TOWN_SLOTS)
        .collect();
    assert_eq!(full.slots_used(t), TOWN_SLOTS);
    let Availability::Locked(locks) = full.availability(t, granary, &ctx) else {
        panic!("19-я постройка закрыта")
    };
    assert!(locks.contains(&Lock::SlotsFull));
}

#[test]
fn instant_build_is_30_gold_per_missing_hammer() {
    // Q23a: казармы (500 золота + 200 молотов) на 4/200 → 5880 = 30 × 196
    let t = t();
    let barracks = t.b("training grounds");
    assert_eq!(
        (
            t.buildings[barracks].cost_gold,
            t.buildings[barracks].cost_workers
        ),
        (500, 200)
    );
    let mut town = Town::new(4);
    town.construction = Some(Construction {
        building: barracks,
        progress: 4,
    });
    assert_eq!(town.instant_cost(t), Some(5880));
    town.construction.as_mut().unwrap().progress = 32;
    assert_eq!(town.instant_cost(t), Some(5040));
    // +4 молота за такт (Бордо) → −120 за такт
    town.work(t, 4);
    assert_eq!(town.instant_cost(t), Some(4920));
    // Q23b: конюшня (2000 + 500) на 4/500 → 14880 = 30 × 496, цена в золоте не входит
    let stable = t.b("stable");
    assert_eq!(
        (
            t.buildings[stable].cost_gold,
            t.buildings[stable].cost_workers
        ),
        (2000, 500)
    );
    let mut town = Town::new(6);
    town.construction = Some(Construction {
        building: stable,
        progress: 4,
    });
    assert_eq!(town.instant_cost(t), Some(14_880));
}

#[test]
fn zone_bonus_is_multiplied_by_zone_count() {
    let t = t();
    let cfg = SimConfig::default();
    let mut town = Town::new(1);
    town.complete(t, t.b("taxcollector's office")); // +1 золота с каждой деревни
    let village = |l| Zone {
        kind: ZoneKind::Village,
        level: l,
        ruined: 0,
    };
    let zones = vec![village(1), village(2), village(1)];
    let out = province_output(t, &cfg, &town, &zones, AdvantageSet::default(), None);
    // уровень города 1: +1 золото; сборщик: 1 × 3 деревни
    assert_eq!(out.yield_.gold, 1 + 3);
    // деревни дают молоты по уровню: 1 + 2 + 1, плюс +1 уровня города
    assert_eq!(out.yield_.workers, 4 + 1);
    let harbor = Zone {
        kind: ZoneKind::Harbor,
        level: 1,
        ruined: 0,
    };
    let mut z2 = zones.clone();
    z2.push(harbor);
    let out2 = province_output(t, &cfg, &town, &z2, AdvantageSet::default(), None);
    assert_eq!(
        out2.yield_.gold, 5,
        "+1 базового золота гавани; прибрежная деревня — не «деревня» (VILLAGES_COASTAL)"
    );
    let coastal_cfg = SimConfig {
        villages_include_coastal: true,
        ..SimConfig::default()
    };
    let out3 = province_output(t, &coastal_cfg, &town, &z2, AdvantageSet::default(), None);
    assert_eq!(out3.yield_.gold, 6);
    assert_eq!(
        t.buildings[t.b("market")]
            .bonus_at(BonusSite::Villages)
            .gold,
        1
    );
}

#[test]
fn zone_growth_builder_120_and_150_percent() {
    let t = t();
    let mk = || {
        vec![Zone {
            kind: ZoneKind::Farm,
            level: 1,
            ruined: 0,
        }]
    };
    let ms = |speed: u64| {
        let mut z = mk();
        let (mut ms, mut since) = (0, 0);
        while z[0].level == 1 {
            grow(&mut z, &mut since, 3, 1000, speed);
            ms += 1000;
        }
        ms
    };
    assert_eq!(ms(100), ZONE_GROW_MS);
    assert_eq!(ms(120), 150_000);
    assert_eq!(ms(180), 100_000);
    // уровень замка 1 — зоны не растут выше 1
    let mut z = mk();
    assert_eq!(grow(&mut z, &mut 0, 1, 10 * ZONE_GROW_MS, 100), 0);
    // разорённая зона не даёт ничего и заселяется через 25 минут
    z[0].ruin();
    let cfg = SimConfig::default();
    let y = province_output(t, &cfg, &Town::new(1), &z, AdvantageSet::default(), None);
    let y0 = province_output(t, &cfg, &Town::new(1), &[], AdvantageSet::default(), None);
    assert_eq!(y.yield_, y0.yield_);
    assert_eq!(grow(&mut z, &mut 0, 1, ZONE_RESETTLE_MS - 1000, 100), 0);
    assert_eq!(grow(&mut z, &mut 0, 1, 1000, 100), 1);
    assert!(!z[0].is_ruined());
    // зодчий 2★ / 3★
    let cfg = SimConfig::default();
    let town = Town::new(4);
    for (stars, pct) in [(1, 100), (2, 120), (3, 180), (5, 180)] {
        let k = Knight {
            profession: Profession::Builder,
            stars,
            royal: false,
            ..Knight::default()
        };
        let out = province_output(t, &cfg, &town, &mk(), AdvantageSet::default(), Some(&k));
        assert_eq!(out.zone_growth_pct, pct, "зодчий {stars}★");
    }
}

// ---------------------------------------------------------------------------------------------
// казна, инфляция, жалованье, налоги
// ---------------------------------------------------------------------------------------------

#[test]
fn inflation_caps_table_and_curve() {
    let t = t();
    assert_eq!(
        t.inflation_caps,
        vec![
            (0, 2000),
            (10, 3000),
            (20, 5000),
            (50, 10_000),
            (100, 20_000),
            (300, 30_000),
            (1000, 70_000),
            (2000, 120_000),
            (5000, 150_000),
        ]
    );
    assert_eq!(t.inflation_curve, vec![(50, 0), (100, 100)]);
    assert_eq!(treasury_cap(t, 0), 2000);
    assert_eq!(treasury_cap(t, 5000), 150_000);
    assert_eq!(treasury_cap(t, 99_999), 150_000);
    // разбор (GRY): доход 750 → потолок 55714, инфляция начинается с половины — 27857
    assert_eq!(treasury_cap(t, 750), 55_714);
    assert_eq!(inflation_pct(t, 27_857, 750), 0);
    assert_eq!(inflation_pct(t, 55_714, 750), 100);
    assert_eq!(inflation_pct(t, 1_000_000, 750), 100);
    // Q23b, точки A–F: (казна, общий доход) → (потолок, инфляция %, строка «Инфляция»)
    for (gold, gross, cap, pct, ded) in [
        (7163, 66, 13_200, 8, 5),
        (8423, 66, 13_200, 26, 17),
        (7000, 66, 13_200, 6, 3),
        (6395, 66, 13_200, 0, 0),
        (7324, 89, 17_800, 0, 0),
        (783, 6, 2600, 0, 0),
    ] {
        assert_eq!(treasury_cap(t, gross), cap);
        assert_eq!(
            inflation_pct(t, gold, gross),
            pct,
            "казна {gold}, доход {gross}"
        );
        assert_eq!(inflation_deduction(gross, pct), ded);
    }
    assert_eq!(inflation_deduction(-20, 100), 0);
}

#[test]
fn wage_ladder_is_cumulative() {
    let t = t();
    let ladder: Vec<i64> = (1..=9)
        .map(|n| wage_for(t, Profession::Marshal, n))
        .collect();
    assert_eq!(ladder, [10, 30, 50, 100, 150, 300, 500, 1000, 2000]);
    let mut c = Court::default();
    c.add(Knight {
        profession: Profession::Marshal,
        stars: 0,
        royal: true,
        ..Knight::default()
    })
    .unwrap();
    assert_eq!(c.wages(t, true), 0, "король служит бесплатно");
    let m = Knight {
        profession: Profession::Marshal,
        stars: 0,
        royal: false,
        ..Knight::default()
    };
    c.add(m.clone()).unwrap();
    assert_eq!(c.wages(t, true), 10);
    c.add(m.clone()).unwrap();
    assert_eq!(c.wages(t, true), 30, "Q23a: второй маршал — сальдо −20");
    c.add(m).unwrap();
    assert_eq!(c.wages(t, true), 50);
    c.add(Knight {
        profession: Profession::Merchant,
        stars: 0,
        royal: false,
        ..Knight::default()
    })
    .unwrap();
    assert_eq!(c.wages(t, true), 60, "если бы торговцы платили");
    assert_eq!(c.wages(t, false), 50, "Q23b: торговцы бесплатны");
    assert!(!SimConfig::default().traders_pay_wages);
    c.add(Knight {
        profession: Profession::Spy,
        stars: 0,
        royal: false,
        ..Knight::default()
    })
    .unwrap();
    assert_eq!(c.wages(t, false), 60, "Q23b: шпион — своя лестница, 10");
}

#[test]
fn tax_rates_0_5_10_per_100_people() {
    let t = t();
    assert_eq!(TaxRate::None.gold_per_100(t), 0);
    assert_eq!(TaxRate::Normal.gold_per_100(t), 5);
    assert_eq!(TaxRate::Double.gold_per_100(t), 10);
    let h = &t.happiness;
    assert_eq!(
        (
            TaxRate::None.happiness(h),
            TaxRate::Normal.happiness(h),
            TaxRate::Double.happiness(h)
        ),
        (5, 0, -5)
    );
    // Q23a: 43 жителя Англии → налоги 2, военный налог 2150
    assert_eq!(43 * TaxRate::Normal.gold_per_100(t) / 100, 2);
    assert_eq!(43 * t.econ.war_taxes_per_villager, 2150);
}

#[test]
fn piety_and_books_capped_at_1000() {
    let t = t();
    let mut tr = Treasury::new(t);
    assert_eq!((tr.gold, tr.piety, tr.books), (1000, 0, 0));
    assert_eq!(tr.add_piety(5000), 1000);
    assert_eq!(tr.add_piety(1), 0);
    assert_eq!(tr.add_books(2500), 1000);
    assert_eq!(tr.piety, 1000);
    assert_eq!(tr.books, 1000);
    tr.add_books(-3000);
    assert_eq!(tr.books, 0);
    // в мире: благочестие у потолка не переливается
    let mut w = high();
    let e = kingdom(&w, "England");
    w.kingdoms[e].treasury.piety = 995;
    w.kingdoms[e].treasury.books = 999;
    w.run_ticks(t, 5);
    assert_eq!(w.kingdoms[e].treasury.piety, 1000);
    assert!(w.kingdoms[e].treasury.books <= 1000);
}

#[test]
fn balance_matches_q23a_england_book() {
    // Q23a, Англия, Высокое Средневековье: 2 + 21 + – + 12 + 16 → религия (+30 %) 15, Сила 0 → 66;
    // жалованье двух маршалов −30 → сальдо 36
    let t = t();
    let mut b = Balance {
        taxes: 2,
        town_tributes: 21,
        trade: 0,
        vassals: 12,
        king: 16,
        ..Balance::default()
    };
    let catholic = t.religion_mod(ReligionState::Catholic).gold_pct;
    assert_eq!(catholic, 30);
    b.finish_income(catholic, 0, t.econ.kp_prod_mod);
    assert_eq!(b.religion, 15);
    assert_eq!(b.income, 66);
    b.wages = 30;
    // казна 1000 при доходе 66: потолок ≈ 2000 + … → инфляции нет
    b.finish(inflation_pct(t, 1000, b.income));
    assert_eq!(b.inflation, 0);
    assert_eq!(b.total, 36);
    // Q23b, точка A (кадр `83`): казна 7163 → «Инфляция (8%)» 5 — от дохода 66, не от сальдо
    b.finish(inflation_pct(t, 7163, b.income));
    assert_eq!((b.inflation_pct, b.inflation, b.total), (8, 5, 31));
    // Сила +2 → +20 % базы
    let mut b2 = Balance {
        taxes: 2,
        town_tributes: 21,
        vassals: 12,
        king: 16,
        ..Balance::default()
    };
    b2.finish_income(30, 2, 10);
    assert_eq!(b2.power, 10);
    assert_eq!(b2.income, 76);
}

#[test]
fn king_economy_bonus_16_for_8_towns() {
    let t = t();
    assert_eq!(t.king_economy.town_gold(2) * 8, 16);
    let mut w = high();
    let e = kingdom(&w, "England");
    assert_eq!(w.kingdoms[e].provinces.len(), 8);
    assert_eq!(
        w.kingdoms[e].balance.king, 0,
        "на старте талантов нет (KING_TALENTS_START)"
    );
    w.kingdoms[e].king_economy = 2;
    w.refresh(t);
    assert_eq!(w.kingdoms[e].balance.king, 16);
}

#[test]
fn england_start_book_structure() {
    let t = t();
    let mut w = high();
    let e = kingdom(&w, "England");
    w.kingdoms[e].king_economy = 2;
    w.kingdoms[e].treasury.gold = 10_000;
    w.hire(t, e, Profession::Marshal, 0).unwrap();
    w.hire(t, e, Profession::Marshal, 0).unwrap();
    let b = w.kingdoms[e].balance;
    assert_eq!(b.wages, 30);
    assert_eq!(b.king, 16);
    assert_eq!(b.religion_pct, 30);
    assert_eq!(b.religion, b.base() * 30 / 100);
    assert_eq!(b.ai_bonus, 0, "Англия — держава игрока по умолчанию");
    assert_eq!(b.income, b.base() + b.religion + b.power);
    assert_eq!(b.total, b.income - b.expenses() - b.inflation);
    // налоги: 5 на 100 платящих
    let pop = w.population(e);
    assert!(b.taxes <= pop * 5 / 100);
    assert_eq!(w.war_tax_amount(t, e), pop * 50);
    // книга благочестия: 5 монастырей Англии, «Священнослужители 1», города — по +1 за уровень 1
    let pb = w.kingdoms[e].piety;
    let monasteries: Vec<&Zone> = w
        .provinces
        .iter()
        .filter(|p| p.owner == Some(e))
        .flat_map(|p| p.zones.iter())
        .filter(|z| z.kind == ZoneKind::Monastery)
        .collect();
    assert_eq!(monasteries.len(), 5);
    let want: i64 = monasteries.iter().map(|z| z.level as i64).sum();
    assert_eq!(pb.monasteries, want);
    assert!((5..=15).contains(&pb.monasteries));
    assert_eq!(pb.clerics, 1);
    assert!(pb.towns >= 8, "8 городов × уровень 1");
    assert_eq!(pb.total, pb.base());
    // население на старте — по 2…5 на город (Q23d: бросок `pop_level` по цитадели); 43 Q23a — уже после
    // роста (+1 за 100 с в каждой провинции)
    assert!((16..=40).contains(&pop), "население Англии {pop}");
}

#[test]
fn tax_change_recalculates_income() {
    let t = t();
    let mut w = high();
    let e = kingdom(&w, "England");
    let normal = w.kingdoms[e].balance;
    w.set_tax_rate(t, e, TaxRate::None);
    let none = w.kingdoms[e].balance;
    assert_eq!(none.taxes, 0);
    assert_eq!(
        normal.income - none.income,
        normal.taxes + (normal.religion - none.religion)
    );
    let any = w.provinces.iter().find(|p| p.owner == Some(e)).unwrap();
    assert_eq!(any.happiness.tax, 5);
    w.set_tax_rate(t, e, TaxRate::Double);
    let double = w.kingdoms[e].balance;
    assert!(double.taxes >= 2 * normal.taxes && double.taxes <= 2 * normal.taxes + 1);
    let any = w.provinces.iter().find(|p| p.owner == Some(e)).unwrap();
    assert_eq!(any.happiness.tax, -5);
}

#[test]
fn war_tax_one_off_with_mood_power_and_cooldown() {
    let t = t();
    let mut w = high();
    let e = kingdom(&w, "England");
    let gold = w.kingdoms[e].treasury.gold;
    let amount = w.war_tax_amount(t, e);
    assert_eq!(w.levy_war_tax(t, e), Ok(amount));
    assert_eq!(w.kingdoms[e].treasury.gold, gold + amount);
    assert_eq!(w.kingdoms[e].power, -1);
    assert_eq!(w.kingdoms[e].mood.war_tax.value, -5);
    assert!(matches!(
        w.levy_war_tax(t, e),
        Err(ActionError::Cooldown { .. })
    ));
    // +1 в минуту
    w.run_ticks(t, ticks(&w, 60_000));
    assert_eq!(w.kingdoms[e].mood.war_tax.value, -4);
    w.run_ticks(t, ticks(&w, 240_000));
    assert!(w.levy_war_tax(t, e).is_ok(), "через 5 минут снова можно");
    assert_eq!(w.kingdoms[e].power, -2);
}

#[test]
fn vassal_tribute_flows_to_suzerain() {
    let t = t();
    let w = high();
    let (e, wales) = (kingdom(&w, "England"), kingdom(&w, "Wales"));
    assert_eq!(w.vassals_of(e), vec![wales]);
    let wb = w.kingdoms[wales].balance;
    assert!(wb.income > 0);
    assert_eq!(wb.tribute_out, wb.income * 50 / 100);
    assert_eq!(w.kingdoms[e].balance.vassals, wb.tribute_out);
    // Q23b, кадр `80`: книга Уэльса — Дань с городов 2 + Бонусы короля 3 (3★) + Религия 1 = 6 → дань 3.
    // Дань 2 = город 1 + прибрежная деревня 1-го уровня.
    let mut w = w;
    let cumbria = w.kingdoms[wales].provinces[0];
    for z in &mut w.provinces[cumbria as usize - 1].zones {
        z.level = 1;
    }
    w.kingdoms[wales].king_economy = 3;
    w.refresh(t);
    let wb = w.kingdoms[wales].balance;
    assert_eq!((wb.town_tributes, wb.king, wb.religion), (2, 3, 1));
    assert_eq!(wb.income, 6);
    assert_eq!(wb.tribute_out, 3);
    assert_eq!(
        w.kingdoms[e].balance.vassals, 3,
        "Q23a видела 12 — флаг VASSAL_TRIBUTE_AI"
    );
    // 13 вассалов Высокого Средневековья: у кого есть земля — платит половину дохода
    let vassals: Vec<usize> = (0..w.kingdoms.len())
        .filter(|&k| w.kingdoms[k].suzerain.is_some())
        .collect();
    assert_eq!(vassals.len(), 13);
    let landed: Vec<usize> = vassals
        .iter()
        .copied()
        .filter(|&v| !w.kingdoms[v].provinces.is_empty())
        .collect();
    assert!(landed.len() >= 10, "{landed:?}");
    for &v in &landed {
        let b = w.kingdoms[v].balance;
        assert_eq!(b.tribute_out, b.income * 50 / 100, "{}", w.kingdoms[v].key);
    }
    for s in 0..w.kingdoms.len() {
        let due: i64 = vassals
            .iter()
            .filter(|&&v| w.kingdoms[v].suzerain == Some(s))
            .map(|&v| w.kingdoms[v].balance.tribute_out)
            .sum();
        assert_eq!(w.kingdoms[s].balance.vassals, due, "{}", w.kingdoms[s].key);
    }
    let _ = t;
}

#[test]
fn high_period_13_vassals_by_name() {
    let w = high();
    let mut pairs: Vec<(&str, &str)> = w
        .kingdoms
        .iter()
        .filter_map(|k| {
            k.suzerain
                .map(|s| (k.key.as_str(), w.kingdoms[s].key.as_str()))
        })
        .collect();
    pairs.sort();
    let mut want = vec![
        ("Brittany", "France"),
        ("Wales", "England"),
        ("Pomerania", "Germany"),
        ("Bohemia", "Germany"),
        ("Switzerland", "Germany"),
        ("Italy", "Germany"),
        ("Croatia", "Hungary"),
        ("Athens", "Latins"),
        ("Saloniki", "Latins"),
        ("Kazan", "Golden Horde"),
        ("Ryazan", "Golden Horde"),
        ("Muscovy", "Golden Horde"),
        ("Serbia", "Bulgaria"),
    ];
    want.sort();
    assert_eq!(pairs, want);
}

#[test]
fn granada_is_province_1() {
    let w = high();
    let g = w.province(1).unwrap();
    assert_eq!(g.key, "Granada");
    assert_eq!(g.faith, Faith::Muslim);
    let count = |k| g.zones.iter().filter(|z| z.kind == k).count();
    // 5 мест деревень и ферм (жребий `devlevels.ini villages`), гавань и монастырь — где в `zones.ini`
    assert_eq!(count(ZoneKind::Farm) + count(ZoneKind::Village), 5);
    assert_eq!((count(ZoneKind::Harbor), count(ZoneKind::Monastery)), (1, 1));
    let free = |k| w.provinces.iter().flat_map(|p| &p.zones).filter(|z| z.kind == k).count();
    let (v, f) = (free(ZoneKind::Village), free(ZoneKind::Farm));
    assert!((38..=52).contains(&(100 * v / (v + f))), "45 %: {v}/{f}");
    assert_eq!(w.provinces.len(), 168);
}

// ---------------------------------------------------------------------------------------------
// торговля, товары, преимущества
// ---------------------------------------------------------------------------------------------

#[test]
fn trade_route_formula_candidate() {
    let t = t();
    let p = PartnerStats {
        towns: 4,
        town_levels_sum: 20,
        markets: 2,
        guilds: 1,
    };
    // (10 + 1 × 20/4 + 5 × 2 + 30 × 1) × (100 + 10 × 2) % = 55 × 120 % = 66
    assert_eq!(trade_income(t, p, 2, false), 66);
    assert_eq!(trade_income(t, p, 2, true), 132, "Шёлковый путь ×200 %");
    assert_eq!(trade_income(t, PartnerStats::default(), 0, false), 10);

    let mut w = high();
    let (e, f) = (kingdom(&w, "England"), kingdom(&w, "France"));
    w.kingdoms[e].treasury.gold = 10_000;
    let m = w.hire(t, e, Profession::Merchant, 1).unwrap();
    assert_eq!(
        w.open_trade_route(t, e, f, m, TradeMode::Gold),
        Err(ActionError::NoAgreement)
    );
    w.sign_trade_agreement(t, e, f).unwrap();
    w.open_trade_route(t, e, f, m, TradeMode::Gold).unwrap();
    assert!(w.kingdoms[e].balance.trade >= 11);
    assert_eq!(
        w.open_trade_route(t, e, f, m, TradeMode::Gold),
        Err(ActionError::Busy),
        "один купец — один путь"
    );
    w.declare_war(t, e, f);
    assert_eq!(w.kingdoms[e].balance.trade, 0);
    assert!(w.kingdoms[e].routes.is_empty());
}

#[test]
fn advantages_by_name_and_minor_victory() {
    let t = t();
    let ids: Vec<&str> = t.advantages.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(ids.len(), 10);
    let keys: Vec<&str> = Advantage::ALL.iter().map(|a| a.id()).collect();
    assert_eq!(
        keys,
        [
            "glorious conquest",
            "secret order",
            "great cathedral",
            "silk route",
            "age of discoveries",
            "age of enlightment",
            "great fortress",
            "crop rotation",
            "urbanization",
            "spring festival"
        ]
    );
    let p = |a| t.advantage(a).params.clone();
    assert_eq!(p(Advantage::GloriousConquest), [3]);
    assert_eq!(p(Advantage::SecretOrder), [10]);
    assert_eq!(p(Advantage::GreatCathedral), [200]);
    assert_eq!(p(Advantage::SilkRoute), [200]);
    assert_eq!(p(Advantage::AgeOfDiscoveries), [5]);
    assert_eq!(p(Advantage::AgeOfEnlightenment), [200]);
    assert_eq!(p(Advantage::GreatFortress), [130]);
    assert_eq!(p(Advantage::CropRotation), [1, 100]);
    assert_eq!(p(Advantage::Urbanization), [130]);
    assert_eq!(p(Advantage::SpringFestival), [2, 5]);
    for a in &t.advantages {
        assert!(!a.requires.is_empty(), "{}: нужны товары", a.name);
    }
    let all = GoodSet((1u32 << (GOODS_COUNT + EXOTICS_COUNT)) - 1);
    assert!(
        advantages_for(t, all).all_ten(),
        "все десять — малая победа"
    );
    assert_eq!(advantages_for(t, GoodSet::default()).len(), 0);
    let mut most = AdvantageSet::default();
    for a in &Advantage::ALL[..9] {
        most.insert(*a);
    }
    assert!(!most.all_ten());
}

#[test]
fn horses_gate_cavalry() {
    let t = t();
    let horses = t.good("horses").unwrap();
    assert_eq!(
        t.goods[horses as usize].produced_by,
        vec![t.b("horse breed")]
    );
    assert!(!can_recruit_cavalry(t, GoodSet::default()));
    let mut g = GoodSet::default();
    g.insert(horses);
    assert!(can_recruit_cavalry(t, g));
    assert!(!t.units_needing_horses.is_empty());
}

#[test]
fn exotic_import_3000_gold_30s_upkeep_100() {
    let t = t();
    assert_eq!(exotic_upkeep(t, 1, ExoticUpkeepModel::PerGood, 0), 100);
    assert_eq!(exotic_upkeep(t, 2, ExoticUpkeepModel::PerGood, 0), 200);
    assert_eq!(exotic_upkeep(t, 2, ExoticUpkeepModel::Ladder, 0), 30);
    assert_eq!(exotic_upkeep(t, 9, ExoticUpkeepModel::Ladder, 0), 1000);
    assert_eq!(exotic_upkeep(t, 1, ExoticUpkeepModel::PerGood, 3), 70);

    let mut w = high();
    let e = kingdom(&w, "England");
    let cap = w.kingdoms[e].capital.unwrap();
    let gems = t.good("gems").unwrap();
    w.kingdoms[e].treasury.gold = 10_000;
    assert_eq!(
        w.order_exotic(t, e, gems, cap),
        Err(ActionError::NeedAdmiralty)
    );
    let adm = t.b("admiralty");
    w.provinces[cap as usize - 1].town.built.push(adm);
    assert_eq!(
        w.order_exotic(t, e, t.good("horses").unwrap(), cap),
        Err(ActionError::NotExotic)
    );
    assert_eq!(w.order_exotic(t, e, gems, cap), Ok(3000));
    assert_eq!(w.kingdoms[e].treasury.gold, 7000);
    assert_eq!(w.order_exotic(t, e, gems, cap), Err(ActionError::Busy));
    assert!(!w.kingdoms[e].goods.has(gems));
    assert_eq!(w.kingdoms[e].balance.exotics, 0, "в пути — без содержания");
    w.run_ticks(t, 6); // 30 с
    assert!(w.take_events().contains(&SimEvent::ImportArrived {
        kingdom: e,
        good: gems
    }));
    w.refresh(t);
    assert!(w.kingdoms[e].goods.has(gems));
    assert_eq!(w.kingdoms[e].balance.exotics, 100);
}

// ---------------------------------------------------------------------------------------------
// настроение, мятежи, Сила
// ---------------------------------------------------------------------------------------------

#[test]
fn happiness_factors_1_05() {
    let h = &t().happiness;
    assert_eq!(
        (h.warexh_val, h.warexh_time, h.warexh_cap),
        (-1, 300_000, -20)
    );
    assert_eq!((h.peaceexh_val, h.peaceexh_time), (2, 60_000));
    assert_eq!(
        (h.plunder_val, h.peacepl_val, h.peacepl_time),
        (-1, 1, 180_000)
    );
    assert_eq!((h.battle_win, h.battle_lost), (1, -2));
    assert_eq!(
        (h.nostalgy_val, h.peacenostalgy_val, h.peacenostalgy_time),
        (-10, 1, 300_000)
    );
    assert_eq!((h.tax_none, h.tax_fair, h.tax_tyrannical), (5, 0, -5));
    assert_eq!(
        (h.war_tax_val, h.war_tax_expire, h.war_tax_time),
        (-5, 1, 60_000)
    );
    assert_eq!((h.rel_different, h.rel_converting), (-5, -5));
    let vals: Vec<i64> = h.dynasty.iter().map(|d| d.0).collect();
    assert_eq!(vals, [-10, 10, -5, 10, 5]);
    assert!(h.kingdom_power);
    assert_eq!((h.kingdom_power_pos, h.kingdom_power_neg), (3, 1));
    assert_eq!(power::happiness(t(), 2), 6);
    assert_eq!(power::happiness(t(), -2), -2);
}

#[test]
fn war_exhaustion_accumulates_and_recovers() {
    let t = t();
    let mut w = high();
    // Q11: без ходов ИИ — иначе Франция предложит мир раньше, чем накопится усталость
    w.diplomacy.ai_paused = true;
    let (e, f) = (kingdom(&w, "England"), kingdom(&w, "France"));
    w.declare_war(t, e, f);
    w.run_ticks(t, ticks(&w, 3_600_000)); // час войны: −12
    assert_eq!(w.kingdoms[e].mood.war_exhaustion.value, -12);
    w.run_ticks(t, ticks(&w, 7_200_000)); // ещё два часа: упор в −20
    assert_eq!(w.kingdoms[e].mood.war_exhaustion.value, -20);
    w.make_peace(t, e, f);
    w.run_ticks(t, ticks(&w, 300_000)); // 5 минут мира: +2 в минуту
    assert_eq!(w.kingdoms[e].mood.war_exhaustion.value, -10);
}

#[test]
fn revolt_risk_has_no_rconst_caps() {
    // Q23d: ключи RR* в rconst есть, но 1.05 их не читает — риск = −Σ факторов, без потолков
    let r = &t().rebels;
    assert_eq!((r.rr_happiness_min, r.rr_happiness_max), (-10, 10));
    assert_eq!(revolt_risk(50), -50);
    assert_eq!(revolt_risk(-50), 50);
    assert_eq!(revolt_risk(0), 0);
    assert_eq!(revolt_risk(-3), 3); // Аквитания Q23d: сборщик податей −3 → 3 %
}

#[test]
fn rebel_squads_3_5_7_9_by_risk() {
    let r = &t().rebels;
    let got: Vec<Option<u32>> = [0, 1, 5, 6, 10, 11, 20, 21, 100, 150]
        .iter()
        .map(|&x| rebel_squads(r, x))
        .collect();
    assert_eq!(
        got,
        [
            None,
            Some(3),
            Some(3),
            Some(5),
            Some(5),
            Some(7),
            Some(7),
            Some(9),
            Some(9),
            Some(9)
        ]
    );
    assert_eq!(loyalist_squads(r, 10), Some(3));
    assert_eq!(loyalist_squads(r, 25), Some(7));
}

#[test]
fn rebel_limits_province_kingdom_europe_and_pause() {
    let r = &t().rebels;
    assert_eq!((r.max_rebels_per_realm, r.max_loyalists_per_realm), (1, 1));
    assert_eq!(r.max_rebels_per_kingdom, 5);
    assert_eq!((r.local_max, r.loyalists_max, r.famous_max), (50, 50, 20));
    assert_eq!(r.next_rebels_kill_time, 300_000);
    assert_eq!(
        (r.realms_check_min, r.realms_check_max),
        (600_000, 1_800_000)
    );
    let mut l = RebelLedger::new(168, r, 0);
    assert!(
        l.next_check_ms
            .iter()
            .all(|&c| (600_000..1_800_000).contains(&c))
    );
    let army = |p: u16| RebelArmy {
        province: p,
        kingdom: 7,
        squads: 3,
        loyalist: false,
        famous: false,
        army: None,
    };
    assert!(l.can_spawn(r, 10, 7, false, 0));
    l.spawn(army(10));
    assert!(
        !l.can_spawn(r, 10, 7, false, 0),
        "одна армия бунтовщиков на провинцию"
    );
    assert!(
        l.can_spawn(r, 10, 7, true, 0),
        "и отдельно — одна лоялистов"
    );
    for p in 11..15 {
        l.spawn(army(p));
    }
    assert!(!l.can_spawn(r, 20, 7, false, 0), "пять на королевство");
    assert!(l.can_spawn(r, 20, 8, false, 0));
    l.kill(r, 0, 1000);
    assert!(
        !l.can_spawn(r, 10, 7, false, 1000 + 299_999),
        "пауза 5 минут после разгрома"
    );
    assert!(l.can_spawn(r, 10, 7, false, 1000 + 300_000));
}

#[test]
fn rebels_rise_in_unhappy_provinces_within_limits() {
    let t = t();
    let mut w = high();
    let e = kingdom(&w, "England");
    let own: Vec<u8> = w.kingdoms[e].provinces.clone();
    for &p in &own {
        w.provinces[p as usize - 1].mood.plunder.set(-60);
    }
    w.refresh(t);
    for &p in &own {
        assert!(w.province(p).unwrap().risk >= 10);
    }
    w.run_ticks(t, ticks(&w, 3 * 3_600_000));
    let rose = w
        .take_events()
        .iter()
        .filter(|ev| matches!(ev, SimEvent::RebelsRose { kingdom, .. } if *kingdom == e))
        .count();
    assert!(rose > 0, "за три часа при риске 10+ % бунт случается");
    assert!(w.rebels.in_kingdom(e) <= 5);
    for &p in &own {
        assert!(w.rebels.in_province(p as u16, false) <= 1);
    }
}

#[test]
fn kingdom_power_cost_clamps_realms_1_to_30() {
    let t = t();
    let e = &t.econ;
    let (p1, g1) = power::raise_cost(t, 1, 0, 0, 0);
    assert_eq!(power::raise_cost(t, 0, 0, 0, 0), (p1, g1));
    assert_eq!(
        (p1, g1),
        (
            e.kpi_piety_base + e.kpi_piety_realm_base,
            e.kpi_gold_base + e.kpi_gold_realm_base
        )
    );
    let p30 = power::raise_cost(t, 30, 0, 0, 0);
    assert_eq!(power::raise_cost(t, 100, 0, 0, 0), p30);
    assert_eq!(p30, (30 * 100, 30 * 400));
    // иная вера / культура: +50 / +50 благочестия, +500 / +200 золота за провинцию
    assert_eq!(
        power::raise_cost(t, 10, 2, 1, 0),
        (1000 + 100 + 50, 4000 + 1000 + 200)
    );
    // «Экономика» 2★ — скидка 20 %
    assert_eq!(power::raise_cost(t, 10, 0, 0, 2), (800, 3200));
}

#[test]
fn kingdom_power_range_and_income() {
    let t = t();
    let mut w = high();
    let e = kingdom(&w, "England");
    for _ in 0..10 {
        w.lose_power(t, e, KpLoss::BreakAlliance);
    }
    assert_eq!(w.kingdoms[e].power, KP_MIN);
    let (piety, gold) = w.power_cost(t, e);
    assert!(matches!(
        w.raise_power(t, e),
        Err(ActionError::NoPiety { .. })
    ));
    w.kingdoms[e].treasury.piety = 1000;
    w.kingdoms[e].treasury.gold = 1_000_000;
    assert_eq!(w.raise_power(t, e), Ok((piety, gold)));
    w.kingdoms[e].power = KP_MAX;
    assert_eq!(w.raise_power(t, e), Err(ActionError::MaxLevel));
    assert_eq!(power::income_pct(t, 5), 50);
    w.refresh(t);
    let b = w.kingdoms[e].balance;
    assert_eq!(b.power, b.base() * 50 / 100);
    assert_eq!(KpLoss::WarTax.amount(t), 1);
    assert_eq!(KpLoss::AttackSoon.amount(t), 5);
}

#[test]
fn religion_modifiers_1_05() {
    let t = t();
    let m = |s| {
        let r = t.religion_mod(s);
        (r.gold_pct, r.books_pct, r.piety_pct, r.morale)
    };
    assert_eq!(m(ReligionState::Catholic), (30, 0, 0, 0));
    assert_eq!(m(ReligionState::CatholicExcommunicated), (0, 0, 0, -2));
    assert_eq!(m(ReligionState::OrthodoxDependent), (10, 0, 30, -3));
    assert_eq!(m(ReligionState::OrthodoxIndependent), (0, 30, 0, 0));
    assert_eq!(m(ReligionState::Muslim), (0, 0, 0, 3));
    assert_eq!(m(ReligionState::Pagan), (-30, 0, 0, 2));
}

// ---------------------------------------------------------------------------------------------
// особенности, часы
// ---------------------------------------------------------------------------------------------

#[test]
fn features_deterministic_and_anchored() {
    let ps = &wd().provinces;
    // Q23b: раскладка случайная на каждую партию, соль — у 6–7 провинций из 168
    assert_eq!(SimConfig::default().features, FeatureMode::Seeded);
    for seed in 0..8 {
        let salt = allocate(ps, seed, FeatureMode::Seeded)
            .iter()
            .filter(|s| s.has(Feature::Salt))
            .count();
        assert!((2..=14).contains(&salt), "сид {seed}: соль у {salt}");
    }
    let a = allocate(ps, 0, FeatureMode::Anchored);
    assert_eq!(a, allocate(ps, 0, FeatureMode::Anchored));
    assert_eq!(a.len(), 168);
    assert!(a.iter().all(|s| s.len() <= 3));
    let by_key = |k: &str| a[ps.iter().position(|p| p.key == k).unwrap()];
    for k in Q23A_SALT {
        assert!(by_key(k).has(Feature::Salt), "{k}: соль по Q23a");
    }
    for k in Q23A_NO_SALT {
        assert!(!by_key(k).has(Feature::Salt), "{k}: без соли по Q23a");
    }
    let aq = by_key("Acquitaine");
    assert!(aq.has(Feature::Fish) && aq.has(Feature::Salt));
    // другое зерно — другая раскладка, но якоря те же
    let s0 = allocate(ps, 0, FeatureMode::Seeded);
    let s1 = allocate(ps, 1, FeatureMode::Seeded);
    assert_ne!(s0, s1);
    // рыба — только у приморских
    for (p, s) in ps.iter().zip(&s0) {
        if s.has(Feature::Fish) {
            assert!(p.rural.get("harbor").copied().unwrap_or(0) > 0, "{}", p.key);
        }
    }
}

#[test]
fn clock_tick_and_speed_keys() {
    // Q23d: такт 5000 мс игрового времени при ×1 (5,87 с Q23b — часы VM), ×2 — вдвое короче
    let mut c = SimClock::default();
    assert_eq!(c.tick_ms, TICK_MS_DEFAULT);
    assert_eq!(TICK_MS_DEFAULT, 5000);
    assert_eq!(c.speed_pct(), 100);
    assert_eq!(c.advance_real(4999), 0);
    assert_eq!(c.advance_real(1), 1);
    c.press(SpeedKey::Faster);
    assert_eq!(c.speed_pct(), 200);
    assert_eq!(c.advance_real(2500), 1);
    // ступени Numpad −/+ : 0,5 / 1 / 2 / 4 / 8, Numpad * — 1,0
    for _ in 0..5 {
        c.press(SpeedKey::Faster);
    }
    assert_eq!(c.speed_pct(), 800);
    for _ in 0..6 {
        c.press(SpeedKey::Slower);
    }
    assert_eq!(c.speed_pct(), 50);
    c.press(SpeedKey::Normal);
    assert_eq!(c.speed_pct(), 100);
    c.paused = true;
    assert_eq!(c.advance_real(60_000), 0);
    let mut p = SimClock::new(TICK_MS_PLAN);
    assert_eq!(p.advance_real(12_000), 2);
    assert_eq!(p.until_next_tick(), 3_000);
    assert_eq!(p.per_minute(50), 600);
    assert_eq!(SimClock::new(TICK_MS_CALIBRATED_Q23A).per_minute(55), 600);
}

// ---------------------------------------------------------------------------------------------
// мир: стройка, улучшение города, прогон кампании
// ---------------------------------------------------------------------------------------------

#[test]
fn start_towns_follow_devlevels() {
    let t = t();
    for period in Period::ALL {
        let w = SimWorld::new(wd(), t, period, 0, SimConfig::default());
        for p in w.provinces.iter().filter(|p| p.owner.is_some()) {
            assert!((1..=12).contains(&p.town.level), "{}", p.key);
            assert_eq!(
                p.town.population(),
                p.output.max_pop.min(p.town.population())
            );
            assert!(p.town.slots_used(t) <= TOWN_SLOTS);
            assert!(p.town.food >= 0);
        }
    }
    // Рим — именной шаблон с бастионом
    let w = high();
    let rome = w.province_by_key("Rome").unwrap();
    assert!(rome.town.built.len() >= 3, "Рим: {:?}", rome.town.built);
}

#[test]
fn construction_progresses_with_workers() {
    let t = t();
    let mut w = high();
    let e = kingdom(&w, "England");
    let cap = w.kingdoms[e].capital.unwrap();
    let b = (0..t.buildings.len())
        .find(|&b| w.availability(t, cap, b) == Availability::Available)
        .expect("в столице есть что строить");
    w.kingdoms[e].treasury.gold = 100_000;
    w.start_building(t, cap, b).unwrap();
    assert_eq!(
        w.kingdoms[e].treasury.gold,
        100_000 - t.buildings[b].cost_gold
    );
    assert_eq!(w.start_building(t, cap, b), Err(ActionError::Busy));
    // Q23b: отмена стройки возвращает всё золото
    assert_eq!(w.cancel_building(t, cap), Ok(t.buildings[b].cost_gold));
    assert_eq!(w.kingdoms[e].treasury.gold, 100_000);
    w.start_building(t, cap, b).unwrap();
    let per_tick = w.province(cap).unwrap().output.yield_.workers;
    assert!(per_tick > 0);
    let need = (t.buildings[b].cost_workers + per_tick - 1) / per_tick;
    w.run_ticks(t, need as u64);
    assert!(w.province(cap).unwrap().town.has(b));
    assert!(w.take_events().contains(&SimEvent::BuildingDone {
        province: cap,
        building: b
    }));
}

#[test]
fn upgrade_town_costs_gold_and_food() {
    let t = t();
    let mut w = high();
    let e = kingdom(&w, "England");
    let cap = w.kingdoms[e].capital.unwrap();
    // Q5b: ручной подъём — удобство ремейка (в 1.05 его нет), включается флагом
    w.config.manual_town_upgrade = true;
    let lvl = w.province(cap).unwrap().town.level;
    let next = t.town_levels[lvl as usize].clone();
    w.provinces[cap as usize - 1].town.food = 0;
    assert_eq!(
        w.upgrade_town(t, cap),
        Err(ActionError::NoFood {
            need: next.cost_food
        })
    );
    w.provinces[cap as usize - 1].town.food = next.cost_food;
    w.kingdoms[e].treasury.gold = next.cost_gold;
    assert_eq!(w.upgrade_town(t, cap), Ok(lvl + 1));
    assert_eq!(w.kingdoms[e].treasury.gold, 0);
    assert_eq!(w.province(cap).unwrap().town.food, 0);
}

#[test]
fn campaign_runs_headless_and_deterministic() {
    let t = t();
    for period in Period::ALL {
        let mut a = SimWorld::new(wd(), t, period, 7, SimConfig::default());
        let mut b = SimWorld::new(wd(), t, period, 7, SimConfig::default());
        assert_eq!(a, b);
        let start: i64 = a.kingdoms.iter().map(|k| k.treasury.gold).sum();
        let hour = ticks(&a, 3_600_000);
        a.run_ticks(t, hour); // час игрового времени
        let mut real = 0;
        while b.ticks_done < hour {
            b.advance(t, b.clock.tick_ms);
            real += 1;
        }
        assert_eq!(real, hour);
        assert_eq!(a, b, "{period:?}: один seed — один мир");
        let end: i64 = a.kingdoms.iter().map(|k| k.treasury.gold).sum();
        assert_ne!(start, end, "{period:?}: казна живёт");
        for k in &a.kingdoms {
            assert!((0..=1000).contains(&k.treasury.piety));
            assert!((0..=1000).contains(&k.treasury.books));
        }
        let c = SimWorld::new(wd(), t, period, 8, SimConfig::default());
        assert_ne!(
            SimWorld::new(wd(), t, period, 7, SimConfig::default()).provinces,
            c.provinces,
            "другое зерно — другие города"
        );
    }
    // часы 5,5 с (Q23a) тоже гоняются
    let cfg = SimConfig {
        tick_ms: TICK_MS_CALIBRATED_Q23A,
        ..SimConfig::default()
    };
    let mut w = SimWorld::new(wd(), t, Period::Late, 0, cfg);
    w.run_ticks(t, 100);
    assert_eq!(w.clock.game_ms, 550_000);
}

#[test]
fn tables_from_web_assets_match_docs() {
    assert_eq!(load_tables("web/assets/data").econ, t().econ);
}
