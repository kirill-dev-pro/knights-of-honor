//! Тесты Q8: товары, заморские редкости и десять преимуществ — наборы против таблицы отчёта
//! («Девятнадцать товаров и семь заморских редкостей открывают десять преимуществ»), правила ввоза
//! (одно адмиралтейство — один товар, 3000 золота, ровно 30 с, содержание 100, потеря провинции → сброс),
//! пересчёт преимуществ при постройке, малая победа, эффекты через ядро.

use super::super::economy::{SimConfig, province_output};
use super::super::tables::{
    Advantage, AdvantageSet, EXOTICS_COUNT, GOODS_COUNT, GoodId, GoodSet, SimTables,
};
use super::super::tests::{high, kingdom, t};
use super::super::town::Town;
use super::super::world::{ActionError, SimEvent, SimWorld};
use super::super::zones::{Zone, ZoneKind};
use super::*;
use crate::data::politmap::ProvinceId;

/// Таблица отчёта: преимущество → товары (+ заморские).
const REPORT_SETS: [(Advantage, &[&str]); 10] = [
    (
        Advantage::GloriousConquest,
        &["leather", "horses", "silver", "dyes", "silk"],
    ),
    (
        Advantage::SecretOrder,
        &["silver", "parchment", "ink", "wine", "clothes", "gems"],
    ),
    (
        Advantage::GreatCathedral,
        &["books", "statues", "silver", "wax", "dyes", "amber", "gems"],
    ),
    (
        Advantage::SilkRoute,
        &[
            "horses", "wool", "hides", "honey", "wax", "linen", "silk", "ivory",
        ],
    ),
    (
        Advantage::AgeOfDiscoveries,
        &["meat", "salt", "tackling", "linen", "wax", "clothes"],
    ),
    (
        Advantage::AgeOfEnlightenment,
        &["books", "ink", "parchment", "ivory", "silk"],
    ),
    (
        Advantage::GreatFortress,
        &["columns", "statues", "silver", "dyes", "ebony", "ivory"],
    ),
    (
        Advantage::CropRotation,
        &["leather", "wax", "salt", "horses"],
    ),
    (
        Advantage::Urbanization,
        &["meat", "clothes", "wax", "linen", "salt", "spices"],
    ),
    (
        Advantage::SpringFestival,
        &["wine", "honey", "meat", "silver", "statues", "sugar"],
    ),
];

/// Таблица отчёта: товар → постройка-производитель (id построек 1.05).
const REPORT_PRODUCERS: [(&str, &str); 19] = [
    ("wine", "winery"),
    ("honey", "hives"),
    ("wax", "wax maker"),
    ("linen", "weaver"),
    ("tackling", "tackling maker"),
    ("clothes", "tailor"),
    ("dyes", "dyes workshop"),
    ("ink", "ink maker"),
    ("salt", "brinepit mine"),
    ("silver", "silver mine"),
    ("hides", "hunters huts"),
    ("meat", "cattle farm"),
    ("leather", "tannery"),
    ("horses", "horse breed"),
    ("wool", "spinnig-wheel"),
    ("parchment", "parchment maker"),
    ("columns", "stonemason"),
    ("statues", "sculptors guild"),
    ("books", "university"),
];

const EXOTICS: [&str; 7] = ["gems", "silk", "ebony", "ivory", "spices", "sugar", "amber"];

fn g(t: &SimTables, id: &str) -> GoodId {
    t.good(id).unwrap_or_else(|| panic!("нет товара {id}"))
}

fn set_of(t: &SimTables, ids: &[&str]) -> GoodSet {
    let mut s = GoodSet::default();
    for id in ids {
        s.insert(g(t, id));
    }
    s
}

fn events(w: &mut SimWorld) -> Vec<SimEvent> {
    w.take_events()
}

/// Свои провинции державы (id).
fn provinces(w: &SimWorld, k: usize) -> Vec<ProvinceId> {
    w.kingdoms[k].provinces.clone()
}

/// Поставить постройку в город провинции минуя требования (как стартовые шаблоны).
fn put(w: &mut SimWorld, t: &SimTables, id: ProvinceId, building: &str) {
    w.provinces[id as usize - 1].town.complete(t, t.b(building));
}

/// Часы игры: `ms` вперёд (такты отыгрываются, как в Bevy-слое), затем доводка ввоза по кадру.
fn play(w: &mut SimWorld, t: &SimTables, ms: u64) {
    let n = w.clock.advance_game(ms);
    for _ in 0..n {
        w.tick(t);
    }
    w.settle_imports(t);
}

#[test]
fn advantage_sets_match_report_table() {
    let t = t();
    for (a, ids) in REPORT_SETS {
        assert_eq!(t.advantage(a).requires, set_of(t, ids), "{}", a.id());
    }
    // десять наборов используют все 19 товаров и все 7 заморских
    let mut union = GoodSet::default();
    for a in &t.advantages {
        union.0 |= a.requires.0;
    }
    assert_eq!(union.len() as usize, GOODS_COUNT + EXOTICS_COUNT);
    // серебро и воск — по пять преимуществ
    for id in ["silver", "wax"] {
        let n = t
            .advantages
            .iter()
            .filter(|a| a.requires.has(g(t, id)))
            .count();
        assert_eq!(n, 5, "{id}");
    }
    // «Севооборот» и «Эпоха открытий» — без заморских
    let exotic = set_of(t, &EXOTICS);
    for a in [Advantage::CropRotation, Advantage::AgeOfDiscoveries] {
        assert_eq!(t.advantage(a).requires.0 & exotic.0, 0, "{}", a.id());
    }
    // и каждое из остальных восьми требует хотя бы один
    let with_exotics = t
        .advantages
        .iter()
        .filter(|a| a.requires.0 & exotic.0 != 0)
        .count();
    assert_eq!(with_exotics, 8);
}

#[test]
fn goods_producers_and_exotics_match_report() {
    let t = t();
    for (good, building) in REPORT_PRODUCERS {
        assert_eq!(
            t.goods[g(t, good) as usize].produced_by,
            vec![t.b(building)],
            "{good}"
        );
        assert!(!t.goods[g(t, good) as usize].exotic);
    }
    for id in EXOTICS {
        let d = &t.goods[g(t, id) as usize];
        assert!(d.exotic && d.produced_by.is_empty(), "{id}");
        assert_eq!((d.cost_gold, d.import_ms), (3000, 30_000), "{id} (1.05)");
    }
    // индекс товара: 19 ходовых, затем 7 заморских (атласы окна преимуществ — в этом порядке)
    for (i, d) in t.goods.iter().enumerate() {
        assert_eq!(d.exotic, i >= GOODS_COUNT, "{}", d.id);
    }
}

#[test]
fn exotic_one_per_admiralty_3000_gold_exactly_30s_upkeep_100() {
    let t = t();
    let mut w = high();
    let e = kingdom(&w, "England");
    let ps = provinces(&w, e);
    assert!(ps.len() >= 2, "Англии нужны две провинции");
    let (a, b) = (ps[0], ps[1]);
    put(&mut w, t, a, "admiralty");
    w.kingdoms[e].treasury.gold = 10_000;
    w.refresh(t);
    let (gems, silk) = (g(t, "gems"), g(t, "silk"));

    assert_eq!(
        w.order_exotic(t, e, gems, b),
        Err(ActionError::NeedAdmiralty)
    );
    assert_eq!(w.order_exotic(t, e, gems, a), Ok(3000));
    assert_eq!(w.kingdoms[e].treasury.gold, 7000, "3000 золота при заказе");
    // одно адмиралтейство — один товар; один товар — одно адмиралтейство
    assert_eq!(w.order_exotic(t, e, silk, a), Err(ActionError::Busy));
    put(&mut w, t, b, "admiralty");
    assert_eq!(w.order_exotic(t, e, gems, b), Err(ActionError::AlreadyHave));

    // в пути: ни товара, ни содержания; полоса идёт по часам игры
    play(&mut w, t, 29_999);
    assert!(!w.kingdoms[e].goods.has(gems));
    assert_eq!(w.kingdoms[e].balance.exotics, 0);
    let imp = w.import_at(e, a).unwrap().clone();
    assert_eq!(w.import_progress(t, &imp), (29_999, 30_000));
    assert!(
        !events(&mut w)
            .iter()
            .any(|ev| matches!(ev, SimEvent::ImportArrived { .. }))
    );
    // ровно 30 с — товар есть, не дожидаясь такта (5,87 с)
    play(&mut w, t, 1);
    assert!(w.kingdoms[e].goods.has(gems));
    assert!(events(&mut w).contains(&SimEvent::ImportArrived {
        kingdom: e,
        good: gems
    }));
    assert_eq!(w.kingdoms[e].balance.exotics, 100, "содержание 100 за такт");
    // второй товар через второе адмиралтейство: 200
    assert_eq!(w.order_exotic(t, e, silk, b), Ok(3000));
    play(&mut w, t, 30_000);
    assert_eq!(w.kingdoms[e].balance.exotics, 200);
    // содержание списывается тактом
    let gold = w.kingdoms[e].treasury.gold;
    let total = w.kingdoms[e].balance.total;
    w.run_ticks(t, 1);
    assert_eq!(w.kingdoms[e].treasury.gold, gold + total);
    // отказ от ввоза: товар и содержание уходят сразу
    w.cancel_exotic(t, e, silk).unwrap();
    assert!(!w.kingdoms[e].goods.has(silk));
    assert_eq!(w.kingdoms[e].balance.exotics, 100);
}

#[test]
fn coast_guard_keeps_admiralty_import() {
    let t = t();
    let mut w = high();
    let e = kingdom(&w, "England");
    let a = provinces(&w, e)[0];
    put(&mut w, t, a, "admiralty");
    put(&mut w, t, a, "coast guard"); // улучшение заменяет адмиралтейство в слоте
    assert!(!w.province(a).unwrap().town.has_id(t, "admiralty"));
    assert!(w.has_admiralty(t, a));
    w.kingdoms[e].treasury.gold = 5000;
    assert_eq!(w.order_exotic(t, e, g(t, "amber"), a), Ok(3000));
    // ввоз через береговую охрану
    play(&mut w, t, 30_000);
    assert!(w.kingdoms[e].goods.has(g(t, "amber")));
}

#[test]
fn losing_admiralty_province_drops_import_and_advantage_at_once() {
    let t = t();
    let mut w = high();
    let e = kingdom(&w, "England");
    let f = kingdom(&w, "France");
    let ps = provinces(&w, e);
    let (home, port) = (ps[0], ps[1]);
    // «Урбанизация»: мясо, одежда, воск, лён, соль + пряности
    for b in [
        "cattle farm",
        "tailor",
        "wax maker",
        "weaver",
        "brinepit mine",
    ] {
        put(&mut w, t, home, b);
    }
    put(&mut w, t, port, "admiralty");
    w.kingdoms[e].treasury.gold = 5000;
    w.order_exotic(t, e, g(t, "spices"), port).unwrap();
    play(&mut w, t, 30_000);
    assert!(w.kingdoms[e].advantages.has(Advantage::Urbanization));
    assert!(events(&mut w).contains(&SimEvent::AdvantageGained {
        kingdom: e,
        advantage: Advantage::Urbanization
    }));
    assert_eq!(w.kingdoms[e].balance.exotics, 100);

    w.conquer(t, port, f).unwrap();
    assert!(
        w.kingdoms[e].imports.is_empty(),
        "ввоз снят с потерей адмиралтейства"
    );
    assert!(!w.kingdoms[e].goods.has(g(t, "spices")));
    assert!(!w.kingdoms[e].advantages.has(Advantage::Urbanization));
    assert_eq!(w.kingdoms[e].balance.exotics, 0, "и содержание тоже");
    assert!(
        w.kingdoms[f].imports.is_empty(),
        "к захватчику ввоз не переходит"
    );
    let ev = events(&mut w);
    assert!(ev.contains(&SimEvent::ImportLost {
        kingdom: e,
        good: g(t, "spices"),
        province: port
    }));
    assert!(ev.contains(&SimEvent::AdvantageLost {
        kingdom: e,
        advantage: Advantage::Urbanization
    }));
}

#[test]
fn producer_building_recomputes_advantage_live() {
    let t = t();
    let mut w = high();
    let e = kingdom(&w, "England");
    let home = provinces(&w, e)[0];
    // «Севооборот»: кожа, воск, соль, лошади — без заморских
    for b in ["tannery", "wax maker", "brinepit mine"] {
        put(&mut w, t, home, b);
    }
    w.refresh(t);
    assert!(!w.kingdoms[e].advantages.has(Advantage::CropRotation));
    let _ = events(&mut w);
    // постройка конного завода дошла тактом — преимущество в том же пересчёте
    let stud = t.b("horse breed");
    {
        let town = &mut w.provinces[home as usize - 1].town;
        town.construction = Some(crate::sim::town::Construction {
            building: stud,
            progress: t.buildings[stud].cost_workers,
        });
    }
    w.run_ticks(t, 1); // без отдельного refresh: такт пересчитывает товары после стройки
    assert!(w.kingdoms[e].goods.has(g(t, "horses")));
    assert!(w.kingdoms[e].advantages.has(Advantage::CropRotation));
    assert!(can_recruit_cavalry(t, w.kingdoms[e].goods));
    let ev = events(&mut w);
    assert!(ev.contains(&SimEvent::AdvantageGained {
        kingdom: e,
        advantage: Advantage::CropRotation
    }));
    // источник товара — постройка в провинции
    assert_eq!(
        w.good_sources(t, e, g(t, "horses")),
        vec![GoodSource::Built {
            province: home,
            building: stud
        }]
    );
    // эффект — сразу в выходе провинции: склад +100
    let base = w.provinces[home as usize - 1].town.base_food_storage(t);
    assert_eq!(
        w.province(home).unwrap().output.food_storage,
        base + 100,
        "CROP_ROTATION_STORAGE"
    );
}

#[test]
fn trade_route_import_is_a_good_source() {
    let t = t();
    let mut w = high();
    let e = kingdom(&w, "England");
    let f = kingdom(&w, "France");
    let fp = provinces(&w, f)[0];
    put(&mut w, t, fp, "winery");
    w.refresh(t);
    let wine = g(t, "wine");
    assert!(w.kingdoms[f].goods.has(wine));
    // путь без соглашения товара не даёт
    w.kingdoms[e].routes.push(TradeRoute {
        partner: f,
        merchant: 0,
        mode: TradeMode::Import(wine),
    });
    w.refresh(t);
    assert!(!w.kingdoms[e].goods.has(wine));
    assert!(w.good_sources(t, e, wine).is_empty());
    w.trade_agreements.insert((e.min(f), e.max(f)));
    w.refresh(t);
    assert!(w.kingdoms[e].goods.has(wine));
    assert_eq!(
        w.good_sources(t, e, wine),
        vec![GoodSource::Route { partner: f }]
    );
}

#[test]
fn all_ten_advantages_offer_minor_victory_once() {
    let t = t();
    let mut w = high();
    let e = kingdom(&w, "England");
    // семь провинций под адмиралтейства: своих не хватит — добираем завоеванием
    let mut ps = provinces(&w, e);
    let mut extra = w
        .provinces
        .iter()
        .filter(|p| p.owner.is_some() && p.owner != Some(e))
        .map(|p| p.id)
        .collect::<Vec<_>>()
        .into_iter();
    while ps.len() < EXOTICS.len() {
        let id = extra.next().unwrap();
        w.conquer(t, id, e).unwrap();
        ps.push(id);
    }
    for (_, b) in REPORT_PRODUCERS {
        put(&mut w, t, ps[0], b);
    }
    w.kingdoms[e].treasury.gold = 7 * 3000;
    for (i, x) in EXOTICS.iter().enumerate() {
        put(&mut w, t, ps[i], "admiralty");
        w.refresh(t);
        w.order_exotic(t, e, g(t, x), ps[i]).unwrap();
    }
    assert_eq!(w.kingdoms[e].treasury.gold, 0);
    let _ = events(&mut w);
    play(&mut w, t, 30_000);
    assert!(w.kingdoms[e].advantages.all_ten());
    assert_eq!(
        w.kingdoms[e].goods.len() as usize,
        GOODS_COUNT + EXOTICS_COUNT
    );
    let ev = events(&mut w);
    let victories = |ev: &[SimEvent]| {
        ev.iter()
            .filter(|x| matches!(x, SimEvent::MinorVictory { kingdom } if *kingdom == e))
            .count()
    };
    assert_eq!(victories(&ev), 1, "малая победа — один раз");
    assert_eq!(w.kingdoms[e].balance.exotics, 700, "7 × 100");
    // пересчёт без изменений — без повторов
    w.refresh(t);
    w.run_ticks(t, 2);
    assert_eq!(victories(&events(&mut w)), 0);
    // потеряли янтарь — минус «Собор», победа снова станет доступна только при всех десяти
    w.cancel_exotic(t, e, g(t, "amber")).unwrap();
    assert_eq!(w.kingdoms[e].advantages.len(), 9);
    let ev = events(&mut w);
    assert!(ev.contains(&SimEvent::AdvantageLost {
        kingdom: e,
        advantage: Advantage::GreatCathedral
    }));
    w.kingdoms[e].treasury.gold = 3000;
    w.order_exotic(t, e, g(t, "amber"), ps[6]).unwrap();
    play(&mut w, t, 30_000);
    assert_eq!(victories(&events(&mut w)), 1);
}

#[test]
fn start_world_has_no_advantage_events() {
    let mut w = high();
    assert!(
        w.take_events().is_empty(),
        "стартовые преимущества — не «получены»"
    );
}

#[test]
fn advantage_effects_match_core() {
    let t = t();
    let all = advantages_for(t, GoodSet((1u32 << (GOODS_COUNT + EXOTICS_COUNT)) - 1));
    let e = advantage_effects(t, all);
    assert_eq!(
        e,
        AdvantageEffects {
            army_morale: 3,
            spy_success_pct: 10,
            cathedral_pct: 200,
            trade_pct: 200,
            coastal_gold: 5,
            university_pct: 200,
            siege_time_pct: 130,
            farm_food: 1,
            food_storage: 100,
            max_pop_pct: 130,
            inn_happiness: 2,
            hostel_happiness: 5,
        }
    );
    assert_eq!(
        advantage_effects(t, AdvantageSet::default()),
        AdvantageEffects::default()
    );

    // ядро Q5 применяет те же числа
    let cfg = SimConfig::default();
    let one = |a: Advantage| {
        let mut s = AdvantageSet::default();
        s.insert(a);
        s
    };
    let zone = |kind, level| Zone {
        kind,
        level,
        growth: 0,
    };
    let zones = vec![
        zone(ZoneKind::Farm, 1),
        zone(ZoneKind::Farm, 2),
        zone(ZoneKind::Harbor, 1),
    ];
    let mut town = Town::new(6);
    for b in ["church", "cathedral", "library", "university"] {
        town.complete(t, t.b(b));
    }
    let none = province_output(t, &cfg, &town, &zones, AdvantageSet::default(), None);
    let crop = province_output(t, &cfg, &town, &zones, one(Advantage::CropRotation), None);
    assert_eq!(
        crop.yield_.food - none.yield_.food,
        e.farm_food * 2,
        "+1 с каждой из 2 ферм"
    );
    assert_eq!(crop.food_storage - none.food_storage, e.food_storage);
    let disc = province_output(
        t,
        &cfg,
        &town,
        &zones,
        one(Advantage::AgeOfDiscoveries),
        None,
    );
    assert_eq!(
        disc.yield_.gold - none.yield_.gold,
        e.coastal_gold,
        "одна прибрежная деревня"
    );
    let urb = province_output(t, &cfg, &town, &zones, one(Advantage::Urbanization), None);
    assert_eq!(urb.max_pop, none.max_pop * e.max_pop_pct / 100);
    let cat = province_output(t, &cfg, &town, &zones, one(Advantage::GreatCathedral), None);
    assert!(none.piety.cathedrals > 0);
    assert_eq!(
        cat.piety.cathedrals,
        none.piety.cathedrals * e.cathedral_pct / 100
    );
    assert_eq!(
        cat.piety.churches, none.piety.churches,
        "церкви не удваиваются"
    );
    let uni = province_output(
        t,
        &cfg,
        &town,
        &zones,
        one(Advantage::AgeOfEnlightenment),
        None,
    );
    assert!(
        uni.yield_.books > none.yield_.books,
        "книги университета ×2"
    );
    let silk = trade_income(t, PartnerStats::default(), 0, true);
    assert_eq!(
        silk,
        trade_income(t, PartnerStats::default(), 0, false) * e.trade_pct / 100
    );
}

#[test]
fn spring_festival_inn_and_hostel_happiness() {
    let t = t();
    let mut w = high();
    let e = kingdom(&w, "England");
    let home = provinces(&w, e)[0];
    put(&mut w, t, home, "inn");
    w.refresh(t);
    let before = w.province(home).unwrap().happiness.festivals;
    assert_eq!(before, 0);
    // вино, мёд, мясо, серебро, скульптуры + сахар
    for b in [
        "winery",
        "hives",
        "cattle farm",
        "silver mine",
        "sculptors guild",
    ] {
        put(&mut w, t, home, b);
    }
    let port = provinces(&w, e)[1];
    put(&mut w, t, port, "admiralty");
    w.kingdoms[e].treasury.gold = 3000;
    w.order_exotic(t, e, g(t, "sugar"), port).unwrap();
    play(&mut w, t, 30_000);
    assert!(w.kingdoms[e].advantages.has(Advantage::SpringFestival));
    let fx = w.advantage_effects(t, e);
    assert_eq!(
        w.province(home).unwrap().happiness.festivals,
        fx.inn_happiness
    );
    put(&mut w, t, home, "hostel"); // гостиница — улучшение таверны
    w.refresh(t);
    assert_eq!(
        w.province(home).unwrap().happiness.festivals,
        fx.hostel_happiness
            + if w.province(home).unwrap().town.has_id(t, "inn") {
                fx.inn_happiness
            } else {
                0
            }
    );
}

/// Отладка и кадры smoke (`Shift+V` / `Shift+I`): производители картины достраиваются, заморские — нет;
/// адмиралтейство — со всей цепочкой, и казны хватает на заказ.
#[test]
fn debug_helpers_earn_a_card_and_prepare_an_import() {
    let t = t();
    let mut w = high();
    let e = kingdom(&w, "England");
    let crop = t.advantage(Advantage::CropRotation).requires;
    assert!(crop.iter().all(|g| !t.goods[g as usize].exotic));
    let done = w.debug_build_producers(t, e, crop);
    assert_eq!(done.len(), crop.len() as usize);
    assert!(w.kingdoms[e].advantages.has(Advantage::CropRotation));
    assert!(events(&mut w).contains(&SimEvent::AdvantageGained {
        kingdom: e,
        advantage: Advantage::CropRotation
    }));
    // повторно — ничего: товары уже есть
    assert!(w.debug_build_producers(t, e, crop).is_empty());
    // «Шёлковый путь»: шёлк и слоновая кость — заморские, их отладка не даёт
    let silk = t.advantage(Advantage::SilkRoute).requires;
    w.debug_build_producers(t, e, silk);
    assert!(!w.kingdoms[e].advantages.has(Advantage::SilkRoute));
    assert!(!w.kingdoms[e].goods.has(g(t, "silk")));

    let port = provinces(&w, e)[0];
    assert!(!w.has_admiralty(t, port));
    assert!(w.debug_admiralty(t, port));
    assert!(w.has_admiralty(t, port));
    assert_eq!(w.order_exotic(t, e, g(t, "silk"), port), Ok(3000));
    // ничья провинция — нет
    let free =
        (1..=w.provinces.len() as ProvinceId).find(|&p| w.province(p).unwrap().owner.is_none());
    if let Some(p) = free {
        assert!(!w.debug_admiralty(t, p));
    }
}
