//! Тесты Q5b — «девять дырок Q6» в экономическом ядре: доступность Busy/NoGold, беспорядки и три средства,
//! постройка 0x1f, знаменитые бунтари, династия на всё государство, таблица замков, население, знак риска,
//! подъём уровня города тактами, описания построек в `SimTables`.

use crate::data::politmap::ProvinceId;
use crate::data::world::Period;

use super::economy::SimConfig;
use super::happiness::{
    DynastyEvent, Happiness, RebelArmy, TaxRate, rebels_roll, revolt_risk, revolt_risk_capped,
    risk_pct,
};
use super::power::KpLoss;
use super::rng::{SimRng, Stream};
use super::tests::{high, kingdom, t, wd};
use super::town::{
    Availability, Lock, MAX_TOWN_LEVEL, POP_SCALE, base_max_pop, castle_level_of, start_pop_range,
};
use super::unrest::{
    BEER_BUILDING_ID, BEER_BUILDING_INDEX, DisorderState, Fade, Remedy, famous_rebel_factor,
};
use super::world::{ActionError, SimEvent, SimWorld};

/// Англия и Бордо (столица) в мире «Высокое Средневековье», зерно 0.
fn england() -> (SimWorld, usize, ProvinceId) {
    let w = high();
    let e = kingdom(&w, "England");
    let cap = w.kingdoms[e].capital.expect("столица Англии");
    (w, e, cap)
}

/// Довести настроение столицы до `CapMin`: двойной налог −5, военный налог −5.
fn riot(w: &mut SimWorld, e: usize, cap: ProvinceId) {
    let t = t();
    w.set_tax_rate(t, e, TaxRate::Double);
    w.levy_war_tax(t, e).unwrap();
    let h = w.province(cap).unwrap().happiness.total();
    assert!(h <= t.unrest.cap_min, "настроение Бордо {h}");
    w.run_ticks(t, 1);
    assert_eq!(w.unrest(cap).state, DisorderState::Riot);
}

// ---------------------------------------------------------------------------------------------
// (1) описания построек — в SimTables
// ---------------------------------------------------------------------------------------------

#[test]
fn building_descriptions_live_in_sim_tables() {
    let t = t();
    let inn = &t.buildings[t.b("inn")];
    assert_eq!(inn.name, "Таверна");
    assert!(!inn.description.is_empty());
    let with = t
        .buildings
        .iter()
        .filter(|b| !b.description.is_empty())
        .count();
    assert!(
        with * 10 >= t.buildings.len() * 9,
        "описаний {with} из {}",
        t.buildings.len()
    );
}

// ---------------------------------------------------------------------------------------------
// (2) доступность: Busy и NoGold из ядра
// ---------------------------------------------------------------------------------------------

#[test]
fn build_availability_reports_busy_and_no_gold() {
    let t = t();
    let (mut w, e, cap) = england();
    let b = (0..t.buildings.len())
        .find(|&b| w.availability(t, cap, b) == Availability::Available)
        .expect("в Бордо есть что строить");
    let cost = t.buildings[b].cost_gold;
    w.kingdoms[e].treasury.gold = cost - 1;
    assert_eq!(
        w.build_availability(t, cap, b),
        Availability::Blocked(vec![Lock::NoGold])
    );
    assert_eq!(
        w.start_building(t, cap, b),
        Err(ActionError::NoGold { need: cost })
    );
    w.kingdoms[e].treasury.gold = 100_000;
    assert_eq!(w.build_availability(t, cap, b), Availability::Available);
    w.start_building(t, cap, b).unwrap();
    // занято: другая доступная постройка — Blocked(Busy), сама — UnderConstruction
    let other = (0..t.buildings.len())
        .find(|&x| x != b && w.availability(t, cap, x) == Availability::Available)
        .expect("вторая постройка");
    w.kingdoms[e].treasury.gold = 0;
    assert_eq!(
        w.build_availability(t, cap, other),
        Availability::Blocked(vec![Lock::Busy, Lock::NoGold])
    );
    assert_eq!(w.start_building(t, cap, other), Err(ActionError::Busy));
    assert_eq!(
        w.build_availability(t, cap, b),
        Availability::UnderConstruction
    );
    // структурная доступность (для старта и шаблонов) не знает про золото и занятость
    assert_eq!(w.availability(t, cap, other), Availability::Available);
}

// ---------------------------------------------------------------------------------------------
// (5) беспорядки и три средства
// ---------------------------------------------------------------------------------------------

#[test]
fn unrest_constants_from_hconst() {
    let u = &t().unrest;
    assert_eq!(u.cap_min, -10);
    assert_eq!(u.raise_ind_time, 600_000);
    assert_eq!(u.promise_standby, 600_000);
    assert_eq!(u.kill_pct, 50);
    assert_eq!(u.beer_gold, 5000);
    assert_eq!(u.word_price, 2000);
    assert_eq!(u.kill_mood, (5, 0, 300_000));
    assert_eq!(u.beer_mood, (5, 0, 300_000));
    assert_eq!(u.word_mood, (5, 0, 300_000));
    assert_eq!(u.kill_neighbours_mood, (-3, 0, 300_000));
    assert_eq!(u.famous_exp, 800);
}

#[test]
fn disorder_threshold_stops_taxes() {
    let t = t();
    let (mut w, e, cap) = england();
    assert_eq!(w.unrest(cap).state, DisorderState::Calm);
    riot(&mut w, e, cap);
    assert!(
        w.take_events()
            .iter()
            .any(|ev| matches!(ev, SimEvent::DisorderStarted { province, .. } if *province == cap))
    );
    // Бордо в беспорядках налог не платит (флаг DISORDER_EFFECTS): 100 жителей × 10 на 100 = 10 золота
    w.provinces[cap as usize - 1].town.pop_milli = 100 * POP_SCALE;
    w.refresh(t);
    let riot_taxes = w.kingdoms[e].balance.taxes;
    w.config.unrest.no_taxes = false;
    w.refresh(t);
    let paying = w.kingdoms[e].balance.taxes;
    let risk = risk_pct(w.province(cap).unwrap().risk);
    assert!(
        paying - riot_taxes >= 10 * (100 - risk) / 100 - 1,
        "{paying} vs {riot_taxes}"
    );
    // средства — только в беспорядках
    let calm = w
        .provinces
        .iter()
        .find(|p| p.owner == Some(e) && p.id != cap && p.unrest.state == DisorderState::Calm)
        .map(|p| p.id)
        .expect("спокойная провинция Англии");
    assert_eq!(
        w.remedy_check(t, calm, Remedy::HonestWord),
        Err(ActionError::NothingToDo)
    );
}

#[test]
fn kill_unhappy_costs_one_power_and_half_the_people() {
    let t = t();
    let (mut w, e, cap) = england();
    riot(&mut w, e, cap);
    w.provinces[cap as usize - 1].town.pop_milli = 5 * POP_SCALE;
    let kp = w.kingdoms[e].power;
    let c = w.apply_remedy(t, cap, Remedy::KillUnhappy).unwrap();
    assert_eq!(c.power, KpLoss::KillUnhappy.amount(t));
    assert_eq!(c.power, 1);
    assert_eq!(c.people, 2, "⌊5 × 50 / 100⌋");
    assert_eq!(w.province(cap).unwrap().town.population(), 3);
    assert_eq!(w.kingdoms[e].power, kp - 1);
    assert_eq!(w.unrest(cap).state, DisorderState::Calm);
    // флаг DISORDER_REMEDY_MOOD: +5 к настроению, к нулю за 300 с
    assert_eq!(w.province(cap).unwrap().happiness.remedy, 5);
    // пересчёт в начале такта видит время начала такта — ещё такт сверху
    w.run_ticks(t, 300_000_u64.div_ceil(w.clock.tick_ms) + 1);
    assert_eq!(w.province(cap).unwrap().happiness.remedy, 0);
}

#[test]
fn beer_needs_building_0x1f_inn_and_5000_gold() {
    let t = t();
    // 0x1f = 31-я строка таблицы имён KoH.exe (`econst +0x8bea8`) — «inn»
    assert_eq!(BEER_BUILDING_INDEX, 31);
    assert_eq!(BEER_BUILDING_ID, "inn");
    let inn = t.b("inn");
    let hostel = t.b("hostel");
    assert_eq!(t.buildings[hostel].upgrade_of, Some(inn));
    let (mut w, e, cap) = england();
    riot(&mut w, e, cap);
    let town = &mut w.provinces[cap as usize - 1].town;
    town.built.retain(|&b| b != inn && b != hostel);
    w.kingdoms[e].treasury.gold = 100_000;
    assert_eq!(
        w.remedy_check(t, cap, Remedy::Beer),
        Err(ActionError::NeedBuilding(inn))
    );
    w.provinces[cap as usize - 1].town.complete(t, inn);
    w.kingdoms[e].treasury.gold = 4999;
    assert_eq!(
        w.remedy_check(t, cap, Remedy::Beer),
        Err(ActionError::NoGold { need: 5000 })
    );
    w.kingdoms[e].treasury.gold = 5000;
    let c = w.apply_remedy(t, cap, Remedy::Beer).unwrap();
    assert_eq!(c.gold, 5000);
    assert_eq!(w.kingdoms[e].treasury.gold, 0);
    assert_eq!(w.unrest(cap).state, DisorderState::Calm);
    // гостиница стоит на месте таверны — «пиво» тоже есть (флаг BEER_INN_UPGRADE)
    w.provinces[cap as usize - 1].town.complete(t, hostel);
    assert!(w.has_beer_building(t, cap));
    w.config.unrest.beer_accepts_upgrade = false;
    assert!(!w.has_beer_building(t, cap));
}

#[test]
fn honest_word_buys_ten_minutes() {
    let t = t();
    let (mut w, e, cap) = england();
    riot(&mut w, e, cap);
    w.config.unrest.remedy_mood = false;
    w.kingdoms[e].treasury.gold = 2000;
    let c = w.apply_remedy(t, cap, Remedy::HonestWord).unwrap();
    assert_eq!(c.gold, 2000);
    assert_eq!(w.unrest(cap).state, DisorderState::Promised);
    w.take_events();
    // 600 с слова — беспорядков нет, хотя настроение по-прежнему −10
    let standby = 600_000_u64.div_ceil(w.clock.tick_ms);
    w.run_ticks(t, standby - 1);
    assert_eq!(w.unrest(cap).state, DisorderState::Promised);
    w.run_ticks(t, 1);
    let ev = w.take_events();
    assert!(ev.iter().any(|x| matches!(
        x,
        SimEvent::DisorderEnded {
            remedy: None,
            province,
            ..
        } if *province == cap
    )));
    // военный налог давно выветрился (+1 в минуту); с двойным налогом и без него — −5
    assert!(w.province(cap).unwrap().happiness.total() > t.unrest.cap_min);
    assert_eq!(w.unrest(cap).state, DisorderState::Calm);
}

#[test]
fn disorder_raises_independence_and_rebels_after_ten_minutes() {
    let t = t();
    let (mut w, e, cap) = england();
    // настроение держим на −10 весь срок: без возврата военного налога
    w.set_tax_rate(t, e, TaxRate::Double);
    w.start_disorder(t, cap).unwrap();
    assert_eq!(w.start_disorder(t, cap), Err(ActionError::NothingToDo));
    w.take_events();
    let n = 600_000_u64.div_ceil(w.clock.tick_ms);
    w.run_ticks(t, n);
    let ev = w.take_events();
    assert!(
        ev.iter().any(
            |x| matches!(x, SimEvent::DisorderIndependence { province, .. } if *province == cap)
        )
    );
    assert!(w.unrest(cap).independence_raised);
    // бунтовщики по таблице rconst (лимит — одна армия на провинцию)
    assert!(w.rebels.in_province(cap as u16, false) >= 1);
    // снова не объявляется
    w.run_ticks(t, n);
    assert!(
        !w.take_events()
            .iter()
            .any(|x| matches!(x, SimEvent::DisorderIndependence { .. }))
    );
}

#[test]
fn fade_is_linear_to_zero() {
    let f = Fade::new((5, 0, 300_000), 1000);
    assert_eq!(f.value(1000), 5);
    assert_eq!(f.value(1000 + 150_000), 3); // 5 − 5 × 150/300 = 2.5 → 3 (к нулю)
    assert_eq!(f.value(1000 + 299_999), 1);
    assert_eq!(f.value(1000 + 300_000), 0);
    assert_eq!(Fade::default().value(5), 0);
}

// ---------------------------------------------------------------------------------------------
// (3) знаменитые бунтари
// ---------------------------------------------------------------------------------------------

#[test]
fn famous_rebels_factor_and_promotion() {
    assert_eq!(famous_rebel_factor(0), -1);
    assert_eq!(famous_rebel_factor(500), -5);
    assert_eq!(famous_rebel_factor(999), -9);
    assert_eq!(famous_rebel_factor(1000), -10);
    assert_eq!(famous_rebel_factor(5000), -10);
    let t = t();
    let (mut w, e, cap) = england();
    w.rebels.spawn(RebelArmy {
        province: cap as u16,
        kingdom: e,
        squads: 3,
        loyalist: false,
        famous: false,
        army: None,
    });
    let i = w.rebels.armies.len() - 1;
    assert!(!w.rebels_gain_experience(t, i, 799));
    assert_eq!(w.province(cap).unwrap().happiness.famous_rebels, 0);
    assert!(w.rebels_gain_experience(t, i, 1), "800 опыта — знаменитые");
    assert!(w.rebels.armies[i].famous);
    // −1 − ⌊9 × 800 / 1000⌋ = −8
    assert_eq!(w.province(cap).unwrap().happiness.famous_rebels, -8);
    assert_eq!(w.rebels.famous_rows(cap as u16), vec![-8]);
    // разгром — фактор уходит, опыт не «переезжает» к другой армии
    w.kill_rebels(t, i).unwrap();
    w.refresh(t);
    assert_eq!(w.province(cap).unwrap().happiness.famous_rebels, 0);
    assert_eq!(w.rebels.experience.len(), w.rebels.armies.len());
}

// ---------------------------------------------------------------------------------------------
// (4) династия — на всё государство
// ---------------------------------------------------------------------------------------------

#[test]
fn dynasty_factors_are_per_kingdom() {
    let t = t();
    let (mut w, e, _) = england();
    w.dynasty_event(t, e, DynastyEvent::HeirBorn);
    w.dynasty_event(t, e, DynastyEvent::KingMarried);
    let vals: Vec<i64> = w
        .provinces
        .iter()
        .filter(|p| p.owner == Some(e))
        .map(|p| p.happiness.dynasty)
        .collect();
    assert_eq!(vals.len(), 8);
    assert!(vals.iter().all(|&v| v == 15), "{vals:?}");
    // соседнее государство не затронуто
    let f = kingdom(&w, "France");
    assert!(
        w.provinces
            .iter()
            .filter(|p| p.owner == Some(f))
            .all(|p| p.happiness.dynasty == 0)
    );
}

// ---------------------------------------------------------------------------------------------
// (6) подъём уровня города: в 1.05 ручного нет; в ремейке — по флагу, тактами
// ---------------------------------------------------------------------------------------------

#[test]
fn manual_town_upgrade_is_off_like_1_05() {
    // Q23d: ни в одной вкладке стройки нет пункта уровня города — город растёт сам
    let t = t();
    assert!(!SimConfig::default().manual_town_upgrade);
    let (mut w, e, cap) = england();
    let lvl = w.province(cap).unwrap().town.level;
    let next = t.town_levels[lvl as usize].clone();
    w.provinces[cap as usize - 1].town.food = next.cost_food;
    w.kingdoms[e].treasury.gold = next.cost_gold;
    assert_eq!(w.upgrade_town(t, cap), Err(ActionError::NoManualUpgrade));
    assert_eq!(w.province(cap).unwrap().town.level, lvl);
    assert_eq!(
        w.kingdoms[e].treasury.gold, next.cost_gold,
        "ничего не списано"
    );
    // окно города показывает следующий уровень и его цену
    let n = w.province(cap).unwrap().town.next_level(t).unwrap();
    assert_eq!((n.level, n.cost_gold), (lvl + 1, next.cost_gold));
}

#[test]
fn town_upgrade_takes_ticks_and_can_be_cancelled() {
    let t = t();
    let (mut w, e, cap) = england();
    w.config.manual_town_upgrade = true;
    w.config.town_upgrade_ticks = 3;
    let lvl = w.province(cap).unwrap().town.level;
    assert!(lvl < MAX_TOWN_LEVEL);
    let next = t.town_levels[lvl as usize].clone();
    w.provinces[cap as usize - 1].town.food = next.cost_food;
    w.kingdoms[e].treasury.gold = next.cost_gold;
    assert_eq!(w.upgrade_town(t, cap), Ok(lvl + 1));
    assert_eq!(w.upgrade_town(t, cap), Err(ActionError::Busy));
    assert_eq!(w.province(cap).unwrap().town.level, lvl, "ещё не вырос");
    // отмена возвращает золото и еду
    assert_eq!(
        w.cancel_town_upgrade(t, cap),
        Ok((next.cost_gold, next.cost_food))
    );
    assert!(w.kingdoms[e].treasury.gold >= next.cost_gold);
    w.kingdoms[e].treasury.gold = next.cost_gold;
    w.provinces[cap as usize - 1].town.food = next.cost_food;
    w.upgrade_town(t, cap).unwrap();
    w.take_events();
    w.run_ticks(t, 2);
    assert_eq!(w.province(cap).unwrap().town.level, lvl);
    assert_eq!(
        w.province(cap)
            .unwrap()
            .town
            .upgrade
            .as_ref()
            .unwrap()
            .ticks,
        2
    );
    w.run_ticks(t, 1);
    assert_eq!(w.province(cap).unwrap().town.level, lvl + 1);
    assert!(w.province(cap).unwrap().town.upgrade.is_none());
    assert!(w.take_events().contains(&SimEvent::TownUpgraded {
        province: cap,
        level: lvl + 1
    }));
}

#[test]
fn town_upgrade_default_is_one_tick_zero_is_instant() {
    let t = t();
    assert_eq!(SimConfig::default().town_upgrade_ticks, 1);
    let (mut w, e, cap) = england();
    w.config.manual_town_upgrade = true;
    let lvl = w.province(cap).unwrap().town.level;
    let next = t.town_levels[lvl as usize].clone();
    w.provinces[cap as usize - 1].town.food = next.cost_food;
    w.kingdoms[e].treasury.gold = next.cost_gold;
    w.upgrade_town(t, cap).unwrap();
    w.run_ticks(t, 1);
    assert_eq!(w.province(cap).unwrap().town.level, lvl + 1);
    // 0 — мгновенно (поведение Q5)
    w.config.town_upgrade_ticks = 0;
    let next = t.town_levels[lvl as usize + 1].clone();
    w.provinces[cap as usize - 1].town.food = next.cost_food;
    w.kingdoms[e].treasury.gold = next.cost_gold;
    w.upgrade_town(t, cap).unwrap();
    assert_eq!(w.province(cap).unwrap().town.level, lvl + 2);
}

// ---------------------------------------------------------------------------------------------
// (7) таблица замков и стартовая раскладка
// ---------------------------------------------------------------------------------------------

#[test]
fn castle_table_is_townlevels_in2_for_all_12_levels() {
    let t = t();
    let want = [1, 1, 1, 2, 2, 2, 3, 3, 3, 4, 4, 4];
    for (i, lv) in t.town_levels.iter().enumerate() {
        assert_eq!(lv.level, i as u32 + 1);
        assert_eq!(lv.castle_level, want[i], "townlevels.in2 town{}", i + 1);
        assert_eq!(castle_level_of(lv.level), want[i], "⌈{}/3⌉", lv.level);
        // exe: цитадель = ⌊L/3⌋, L = town − 1 (виртуальная +0x28c замка `FUN_00581960`)
        assert_eq!(i as u32 / 3, want[i] - 1, "цитадель town{}", i + 1);
    }
    assert_eq!(t.town_levels.len(), 12);
}

#[test]
fn realms_ini_castle_level_is_not_the_start_castle() {
    // `realms.ini [castle] level`: 3 у 94 провинций, 0 у 73, 2 у одной (Трансильвания); у всей Англии — 3,
    // а на кадре F8 1.05 (Q23a `46`) замки Англии трёх размеров. Q23d: на старте его код не читает.
    let w = wd();
    let count = |lv: u32| w.provinces.iter().filter(|p| p.castle_level == lv).count();
    assert_eq!((count(3), count(0), count(2)), (94, 73, 1));
    let sim = high();
    let e = kingdom(&sim, "England");
    let mut levels: Vec<u32> = sim
        .provinces
        .iter()
        .filter(|p| p.owner == Some(e))
        .map(|p| {
            assert_eq!(w.province(p.id).unwrap().castle_level, 3, "{}", p.key);
            p.town.level
        })
        .collect();
    assert_eq!(levels.len(), 8);
    levels.dedup();
    assert!(levels.len() > 1, "уровни городов Англии разные: {levels:?}");
}

#[test]
fn start_town_level_follows_template() {
    // Q23d (кампания `n1`, все провинции): town1 без построек 23 %, town2–3 с четырьмя 57 %,
    // town4 с пятью 17 % — веса misery 2/7, small good 4/7, medium 1/7; Рим и Фракия — town9–10.
    // `devlevels.ini` код не читает. Кандидат START_TOWN_LEVEL: подъём до требований построек и
    // не ниже 1 + ⌊n/3⌋…⌊n/2⌋.
    let t = t();
    let tg = t.b("training grounds");
    let (mut l1, mut l23, mut l4, mut all) = (0, 0, 0, 0);
    for seed in 0..6 {
        let w = SimWorld::new(wd(), t, Period::High, seed, SimConfig::default());
        for p in w.provinces.iter().filter(|p| p.owner.is_some()) {
            let n = p.town.built.len();
            let lv = p.town.level;
            all += 1;
            if n == 0 {
                assert_eq!(lv, 1, "{}: без построек — town1", p.key);
            }
            if p.town.has(tg) {
                assert!(lv >= 4, "{}: плац (замок 2) — от town4, а не {lv}", p.key);
            }
            match lv {
                1 => l1 += 1,
                2 | 3 => l23 += 1,
                4 => l4 += 1,
                _ => {}
            }
        }
        let rome = w
            .province_by_key("Rome")
            .or_else(|| w.province_by_key("Roma"));
        if let Some(r) = rome {
            assert!(r.town.level >= 9, "Рим town{}", r.town.level);
        }
    }
    // доли ≈ 2/7, 4/7, 1/7 (± 8 п.п.: именные шаблоны и малое число провинций)
    let pct = |x: i32| x * 100 / all;
    assert!((15..=37).contains(&pct(l1)), "town1 {}%", pct(l1));
    assert!((45..=68).contains(&pct(l23)), "town2–3 {}%", pct(l23));
    assert!((8..=28).contains(&pct(l4)), "town4 {}%", pct(l4));
}

#[test]
fn start_layout_is_a_per_campaign_roll() {
    // 1.05: Бордо в партии «231» (Q23a, кадр `23`) — 4 постройки, в новой партии «236» (Q23d, кадр `125`) —
    // ни одной. Шаблон — взвешенный выбор (`weight`, по умолчанию 0: `small poor` с опечаткой `iweight`
    // не выпадает): misery 200 / small good 400 / medium 100.
    let t = t();
    assert_eq!(t.town_template("misery").unwrap().weight, 200);
    assert_eq!(t.town_template("small poor").unwrap().weight, 0);
    let mut empty = 0;
    let mut built = 0;
    for seed in 0..40 {
        let w = SimWorld::new(wd(), t, Period::High, seed, SimConfig::default());
        let bordeaux = w.province_by_key("Acquitaine").expect("Аквитания");
        if bordeaux.town.built.is_empty() {
            assert_eq!(bordeaux.town.level, 1);
            empty += 1;
        } else {
            built += 1;
        }
    }
    assert!(
        empty > 0 && built > 0,
        "пусто {empty}, с постройками {built}"
    );
}

// ---------------------------------------------------------------------------------------------
// (8) население
// ---------------------------------------------------------------------------------------------

#[test]
fn max_pop_is_3_plus_3l() {
    // Q23d, exe `FUN_00665610`: PopBase + PopInc × L (town1 → 3, town4 → 12, town12 → 36)
    let t = t();
    assert_eq!((t.econ.pop_base, t.econ.pop_inc), (3, 3));
    let got: Vec<i64> = (1..=12).map(|l| base_max_pop(t, l)).collect();
    assert_eq!(got, [3, 6, 9, 12, 15, 18, 21, 24, 27, 30, 33, 36]);
}

#[test]
fn population_start_roll_by_citadel() {
    // exe 0x663f84: `population` из realms.ini (везде 0) → pop_level_<⌊L/3⌋>: min + rand % (max − min + 1)
    let t = t();
    assert_eq!(t.pop_levels, [(2, 3), (3, 5), (5, 7), (7, 10)]);
    assert_eq!(start_pop_range(t, 1), (2, 3)); // кадры `124`/`125`: Бордо town1 — 3 жителя
    assert_eq!(start_pop_range(t, 3), (2, 3));
    assert_eq!(start_pop_range(t, 4), (3, 5)); // кадр `23`: Бордо town4 — 5
    assert_eq!(start_pop_range(t, 10), (7, 10));
    let mut seen = std::collections::BTreeSet::new();
    for seed in [0, 1, 2] {
        let w = SimWorld::new(wd(), t, Period::High, seed, SimConfig::default());
        for p in w.provinces.iter().filter(|p| p.owner.is_some()) {
            let (lo, hi) = start_pop_range(t, p.town.level);
            let pop = p.town.population();
            assert!(
                (lo..=hi).contains(&pop),
                "{}: {pop} вне [{lo}, {hi}]",
                p.key
            );
            assert!(pop <= p.output.max_pop, "{}: {pop} > максимума", p.key);
            assert_eq!(p.town.pop_milli % POP_SCALE, 0);
            seen.insert(pop);
        }
    }
    // Q23d: на старте 1–5 у обычных провинций; больше — только у именных (Рим, Фракия)
    assert!(seen.contains(&2) && seen.contains(&5), "{seen:?}");
    // Q23a: 43 жителя — сумма Англии (8 провинций; военный налог 2150 = 50 × 43) — уже после роста
    let w = high();
    let e = kingdom(&w, "England");
    let (lo, hi) = w
        .provinces
        .iter()
        .filter(|p| p.owner == Some(e))
        .map(|p| start_pop_range(t, p.town.level))
        .fold((0, 0), |a, r| (a.0 + r.0, a.1 + r.1));
    let pop = w.population(e);
    assert!((lo..=hi).contains(&pop), "Англия {pop} вне [{lo}, {hi}]");
}

#[test]
fn population_grows_one_per_100_seconds() {
    // Q23d, exe `FUN_0066fb70`: +GrowthRate (100) в накопитель раз в секунду, при GrowthScale (10 000)
    // — +1 житель, то есть +1 за 100 с игры в каждой провинции; не выше максимума
    let t = t();
    let (mut w, _, cap) = england();
    let i = cap as usize - 1;
    let max = w.provinces[i].output.max_pop;
    w.provinces[i].town.pop_milli = POP_SCALE;
    let ticks = 100_000 / w.clock.tick_ms;
    w.run_ticks(t, ticks - 1);
    assert_eq!(w.provinces[i].town.population(), 1, "ещё нет 100 с");
    w.run_ticks(t, 1);
    assert_eq!(w.provinces[i].town.population(), 2, "100 с — +1");
    // у потолка не растёт
    w.provinces[i].town.pop_milli = max * POP_SCALE;
    w.run_ticks(t, ticks * 3);
    assert_eq!(w.provinces[i].town.population(), max);
}

// ---------------------------------------------------------------------------------------------
// (9) знак риска мятежа
// ---------------------------------------------------------------------------------------------

#[test]
fn revolt_risk_is_signed_like_1_05() {
    // Q23d: базовая формула риска = −Σ факторов настроения (чистая функция, потолки не читает);
    // Q18: в мире риск считается с потолками `rconst RR*` (флаг `REVOLT_RISK_RCONST`)
    // кадр `124`: Бордо без налогов (настроение +5) — «Риск восстания. −5%», зелёный
    assert_eq!(revolt_risk(5), -5);
    // кадр `125`: обычный налог, пустой город — 0%
    assert_eq!(revolt_risk(0), 0);
    // потолков нет: −40 → 40, +40 → −40
    assert_eq!(revolt_risk(-40), 40);
    assert_eq!(revolt_risk(40), -40);
    // полосы и доли берут 0…100
    assert_eq!(risk_pct(-5), 0);
    assert_eq!(risk_pct(24), 24);
    // Q18: потолки вклада — счастье ±10, Сила ±5, вера −3, культура −1, лоялисты −5
    let r = &t().rebels;
    let hap = |plunder: i64, power: i64, rel: i64| Happiness {
        plunder,
        power,
        other_religion: rel,
        ..Default::default()
    };
    // счастье за потолком ±10
    assert_eq!(revolt_risk_capped(&hap(-40, 0, 0), r, false, false), 10);
    assert_eq!(revolt_risk_capped(&hap(40, 0, 0), r, false, false), -10);
    // Сила ±5 сверх счастья: недовольная Сила −15 → +5, разграбление −5 → +5
    assert_eq!(revolt_risk_capped(&hap(-5, -15, 0), r, false, false), 10);
    assert_eq!(revolt_risk_capped(&hap(0, 15, 0), r, false, false), -5);
    // вера −3 (вместо −5 настроения), культура −1, лоялисты −5
    assert_eq!(revolt_risk_capped(&hap(0, 0, -5), r, false, false), 3);
    assert_eq!(revolt_risk_capped(&hap(0, 0, 0), r, true, false), 1);
    assert_eq!(revolt_risk_capped(&hap(0, 0, 0), r, false, true), 5);
    assert_eq!(revolt_risk_capped(&hap(0, 0, -5), r, true, true), 9);
    // мир: без налогов риск в столице Англии отрицательный — капот ±10 и культура −1
    let t = t();
    let (mut w, e, cap) = england();
    w.set_tax_rate(t, e, TaxRate::None);
    let p = w.province(cap).unwrap();
    let cult = p.culture.is_some()
        && w.kingdoms[e].culture.is_some()
        && p.culture != w.kingdoms[e].culture;
    assert!(p.risk < 0);
    assert_eq!(
        p.risk,
        -(p.happiness
            .total()
            .clamp(r.rr_happiness_min, r.rr_happiness_max)
            + cult as i64 * r.rr_dif_culture)
    );
    // Q23d: «Аквитания 3 % = сборщик податей −3» — постройка с настроением −3 даёт +3 к риску
    let before = p.risk;
    let tc = t.b("taxcollector's office");
    let town = &mut w.provinces[cap as usize - 1].town;
    if !town.has(tc) {
        town.complete(t, tc);
        w.refresh(t);
        assert_eq!(w.province(cap).unwrap().risk, before + 3);
    }
}

#[test]
fn rebel_roll_is_risk_plus_one_over_101() {
    // Q23d, exe `FUN_00678470`: `Random(0, 100) > риск` → нет
    let mut rng = SimRng::stream(7, Stream::Rebels, 0);
    let n = 101_000;
    let count = |rng: &mut SimRng, risk: i64| (0..n).filter(|_| rebels_roll(rng, risk)).count();
    assert_eq!(count(&mut rng, 0), 0);
    assert_eq!(count(&mut rng, -5), 0);
    assert_eq!(count(&mut rng, 100), n);
    // риск 9 → 10/101 ≈ 10 000 из 101 000; риск 1 → 2/101 ≈ 2000
    let c9 = count(&mut rng, 9) as i64;
    assert!((c9 - 10_000).abs() < 400, "{c9}");
    let c1 = count(&mut rng, 1) as i64;
    assert!((c1 - 2000).abs() < 200, "{c1}");
}

// ---------------------------------------------------------------------------------------------
// Q23d: доход ИИ и цепочка вассалов
// ---------------------------------------------------------------------------------------------

#[test]
fn ai_bonus_only_on_positive_credit_not_in_book() {
    // exe `FUN_005f65f0`: 100/125/150 % — только положительный прирост при зачислении в казну
    let t = t();
    let mut w = high();
    let e = kingdom(&w, "England");
    let f = kingdom(&w, "France");
    assert_ne!(w.player, Some(f));
    let b = w.kingdoms[f].balance;
    assert_eq!(
        b.income,
        b.base() + b.religion + b.power,
        "в книге строки ИИ нет"
    );
    let m = t.difficulty(w.config.difficulty).ai_income_modifier;
    let want = if b.total > 0 {
        b.total * (m - 100) / 100
    } else {
        0
    };
    assert_eq!(b.ai_bonus, want);
    let gold = w.kingdoms[f].treasury.gold;
    w.run_ticks(t, 1);
    assert_eq!(w.kingdoms[f].treasury.gold, gold + b.total + want);
    // у игрока прибавки нет
    assert_eq!(w.kingdoms[e].balance.ai_bonus, 0);
}

#[test]
fn vassal_of_a_vassal_pays_but_middle_gets_nothing() {
    // exe `FUN_005f79c0`: держава-вассал подношений своих вассалов не получает
    let t = t();
    let mut w = high();
    let (e, wales) = (kingdom(&w, "England"), kingdom(&w, "Wales"));
    let scot = kingdom(&w, "Scotland");
    w.kingdoms[scot].suzerain = Some(wales);
    w.refresh(t);
    assert_eq!(w.kingdoms[wales].balance.vassals, 0);
    let sb = w.kingdoms[scot].balance;
    assert_eq!(sb.tribute_out, sb.income.max(0) * 50 / 100);
    assert_eq!(
        w.kingdoms[e].balance.vassals,
        w.kingdoms[wales].balance.tribute_out
    );
}
