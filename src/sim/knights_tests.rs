//! Тесты двора (Q9): таблицы рыцарей, жалованье через найм, опыт и навыки, обучение, наместники,
//! короли, шпионы, пленники. Числа — `skills.json`, `constants.json`, `spies.json`, `court.json`
//! и замеры Q23a/Q23b (`docs/calibration.md`).

use std::sync::OnceLock;

use super::court::{COURT_SLOTS, Knight, RoyalRole, Task};
use super::knights::{
    KnightSources, KnightTables, MAX_LEVEL, MAX_SKILLS, Skill, governor_bonus_lines, skill_tooltip,
};
use super::knights_skills::{BattleContext, MarshalBonuses, SiegeEngines};
use super::knights_spies::{SpyRole, missions_for};
use super::knights_world::{CourtEvent, DeathCause, can_govern};
use super::power::KP_MIN;
use super::tables::Profession;
use super::tests::{high, kingdom, read, t, wd};
use super::world::{ActionError, SimEvent, SimWorld};

fn kt() -> &'static KnightTables {
    static K: OnceLock<KnightTables> = OnceLock::new();
    K.get_or_init(|| {
        let b: Vec<Vec<u8>> = KnightSources::FILES
            .iter()
            .map(|f| read(&format!("web/assets/data/{f}")))
            .collect();
        KnightTables::from_sources(&KnightSources {
            skills: &b[0],
            constants: &b[1],
            spies: &b[2],
            court: &b[3],
        })
        .expect("KnightTables")
    })
}

/// Таблицы с правилами, где шанс задан явно (интерим-числа не влияют на проверку механики).
fn kt_with(f: impl FnOnce(&mut KnightTables)) -> KnightTables {
    let mut k = kt().clone();
    f(&mut k);
    k
}

/// Высокое Средневековье с именами королей.
fn world() -> SimWorld {
    let mut w = high();
    w.init_courts(kt(), wd());
    w
}

fn court_events(w: &mut SimWorld) -> Vec<CourtEvent> {
    w.take_events()
        .into_iter()
        .filter_map(|e| match e {
            SimEvent::Court(c) => Some(c),
            _ => None,
        })
        .collect()
}

fn rich(w: &mut SimWorld, k: usize) {
    w.kingdoms[k].treasury.gold = 100_000;
    w.kingdoms[k].treasury.books = 100_000;
}

// ---------------------------------------------------------------------------------------------
// таблицы
// ---------------------------------------------------------------------------------------------

#[test]
fn knight_tables_load_1_05() {
    let k = kt();
    assert_eq!(k.skills.len(), 23);
    assert_eq!(Skill::ALL.len(), 23);
    for s in Skill::ALL {
        assert_eq!(k.skill(s).skill, s);
        assert!(!k.skill(s).name.is_empty(), "{:?}", s);
        assert_eq!(Skill::parse(s.id()), Some(s));
    }
    assert_eq!(k.skill(Skill::Leadership).params, [1, 2, 3]);
    assert_eq!(k.skill(Skill::Ballistics).params, [10, 20, 40]);
    assert!(k.skill(Skill::Engineering).params.is_empty());
    assert_eq!((k.mxp_base, k.mxp_inc), (500, 250));
    assert_eq!(k.xp_kill, [300, 500, 1000]);
    for (pi, p) in Profession::ALL.iter().enumerate() {
        let want = if *p == Profession::Marshal {
            [0; 5]
        } else {
            [1000; 5]
        };
        assert_eq!(k.educate[pi], want, "{p:?}");
    }
    assert_eq!(k.fame, [2, 6, 12]);
    assert_eq!(k.governor_common, [100, 300, 500]);
    assert_eq!(
        k.menus["marshal"],
        [
            "preach_crusade",
            "goto",
            "imprison",
            "exile",
            "back_to_court"
        ]
    );
    assert_eq!(k.menus["prisoner_here"].len(), 5);
    assert_eq!(k.missions.len(), 20);
    assert_eq!(k.regions.len(), 22);
    let p = &k.portraits;
    assert_eq!(p.euro_noble, (0, 308));
    assert_eq!(p.arab_noble, (308, 100));
    assert_eq!(p.arab_lady.0 + p.arab_lady.1, 538, "538 лиц");
    assert!(k.text("ui_help;promote_marshal").is_some());
    assert_eq!(k.text("skills;basic"), Some("Уровень 1:"));
    // имена королей в падежах (eu_knights.tsv)
    assert_eq!(k.name("Richard I.m", "base"), "Ричард I");
    assert_eq!(k.title("count", "base"), "граф");
    assert_eq!(Skill::parse("logistic"), Some(Skill::Logistics));
    assert_eq!(Skill::parse("engineer"), Some(Skill::Engineering));
    assert_eq!(Skill::parse("craftsman"), None, "навык короля, не маршала");
}

#[test]
fn marshal_xp_levels_500_plus_250() {
    let k = kt();
    assert_eq!(k.xp_step(1), 500);
    assert_eq!(k.xp_step(2), 750);
    assert_eq!(k.xp_step(3), 1000);
    assert_eq!(k.xp_for_level(0), 0);
    assert_eq!(k.xp_for_level(3), 2250);
    assert_eq!(k.level_for_xp(499), 0);
    assert_eq!(k.level_for_xp(500), 1);
    assert_eq!(k.level_for_xp(1249), 1);
    assert_eq!(k.level_for_xp(1250), 2);
    assert_eq!(MAX_LEVEL, 18);
    // 18 × 500 + 250 × (0 + 1 + … + 17)
    assert_eq!(k.xp_for_level(18), 18 * 500 + 250 * 153);
    assert_eq!(k.level_for_xp(u32::MAX / 2), 18);
}

// ---------------------------------------------------------------------------------------------
// найм и жалованье
// ---------------------------------------------------------------------------------------------

#[test]
fn hire_marshals_wages_10_then_30() {
    let (t, k) = (t(), kt());
    let mut w = world();
    let e = kingdom(&w, "England");
    w.kingdoms[e].treasury.gold = 5000;
    // маршал, с которым держава начинает, — на жалованье (память игры, Q40)
    assert_eq!(w.kingdoms[e].balance.wages, 10);
    super::army_tests::seat_king(&mut w, e);
    w.refresh(t);
    assert_eq!(w.kingdoms[e].balance.wages, 0, "король не считается");
    w.hire_knight(t, k, e, Profession::Marshal, 0, None)
        .unwrap();
    assert_eq!(w.kingdoms[e].treasury.gold, 4000, "найм — 1000");
    assert_eq!(w.kingdoms[e].balance.wages, 10);
    w.hire_knight(t, k, e, Profession::Marshal, 0, None)
        .unwrap();
    assert_eq!(
        w.kingdoms[e].balance.wages, 30,
        "Q23a: второй — сальдо −20, в книге 30"
    );
    // торговцы бесплатны, шпион — своя лестница
    w.hire_knight(t, k, e, Profession::Merchant, 0, None)
        .unwrap();
    assert_eq!(w.kingdoms[e].balance.wages, 30);
    w.kingdoms[e].treasury.gold = 5000;
    w.hire_knight(t, k, e, Profession::Spy, 0, None).unwrap();
    assert_eq!(w.kingdoms[e].balance.wages, 40);
    let ev = court_events(&mut w);
    assert_eq!(
        ev.iter()
            .filter(|e| matches!(e, CourtEvent::Hired { .. }))
            .count(),
        4
    );
}

#[test]
fn hire_needs_gold_and_free_slot() {
    let (t, k) = (t(), kt());
    let mut w = world();
    let e = kingdom(&w, "England");
    w.kingdoms[e].treasury.gold = 999;
    assert_eq!(
        w.hire_knight(t, k, e, Profession::Builder, 0, None),
        Err(ActionError::NoGold { need: 1000 })
    );
    rich(&mut w, e);
    for _ in 1..COURT_SLOTS {
        w.hire_knight(t, k, e, Profession::Builder, 0, None)
            .unwrap();
    }
    assert_eq!(w.free_slots(e), 0);
    assert_eq!(
        w.hire_knight(t, k, e, Profession::Builder, 0, None),
        Err(ActionError::CourtFull)
    );
    assert_eq!(
        w.hire(t, e, Profession::Builder, 0),
        Err(ActionError::CourtFull)
    );
}

#[test]
fn candidates_named_by_province_region() {
    let k = kt();
    let w = world();
    let e = kingdom(&w, "England");
    let aq = w.province_by_key("Acquitaine").unwrap().id;
    assert_eq!(w.hire_region(k, e, Some(aq)), "france");
    let c = w.hire_candidates(k, e, Profession::Marshal, Some(aq));
    assert_eq!(c.len(), 3);
    let france = &k.regions["france"];
    for x in &c {
        let base = x.name.trim_end_matches(".m");
        assert!(
            france.male.iter().any(|n| n == base),
            "{base} не из Франции"
        );
        assert_eq!(x.title, "count", "Q23a: «граф Джехан» в Аквитании");
        assert_eq!(x.stars, 0);
        assert!(x.portrait < 308, "европейское лицо");
    }
    assert_ne!(c[0].name, c[1].name);
    assert_ne!(c[0].portrait, c[1].portrait);
    // детерминированно
    assert_eq!(
        c,
        world().hire_candidates(k, e, Profession::Marshal, Some(aq))
    );
    // другая профессия — другой список
    assert_ne!(c, w.hire_candidates(k, e, Profession::Spy, Some(aq)));
    // арабы: эмиры, арабские лица
    let ar = w.kingdom_index("Fatimids").unwrap();
    let c = w.hire_candidates(k, ar, Profession::Marshal, None);
    assert_eq!(c[0].title, "emir");
    assert!(c.iter().all(|x| (308..408).contains(&x.portrait)));
}

#[test]
fn hired_knight_has_name_and_portrait() {
    let (t, k) = (t(), kt());
    let mut w = world();
    let e = kingdom(&w, "England");
    rich(&mut w, e);
    let aq = w.province_by_key("Acquitaine").unwrap().id;
    let pick = w.hire_candidates(k, e, Profession::Marshal, Some(aq))[1].clone();
    let id = w
        .hire_knight(t, k, e, Profession::Marshal, 1, Some(aq))
        .unwrap();
    let kn = w.kingdoms[e].court.get(id).unwrap();
    assert_eq!(kn.name, pick.name);
    assert_eq!(kn.portrait, pick.portrait);
    assert!(k.full_name(kn).starts_with("граф "));
    assert_eq!(k.work_title(kn, "base"), "полководец");
    assert!(!kn.ages(), "нанятые не стареют");
    // следующий найм — новый список
    assert_ne!(
        w.hire_candidates(k, e, Profession::Marshal, Some(aq))[1],
        pick
    );
}

// ---------------------------------------------------------------------------------------------
// короли и королевская семья
// ---------------------------------------------------------------------------------------------

#[test]
fn kings_named_with_family_skills() {
    let k = kt();
    let w = world();
    let e = kingdom(&w, "England");
    let mut court = w.kingdoms[e].court.clone();
    let first = court.first_marshal().and_then(|id| court.get(id)).unwrap();
    assert!(!first.royal && !first.name.is_empty() && first.skills.is_empty());
    let king = &*court.king_knight_mut().unwrap();
    assert_eq!(king.name, "Richard I.m");
    assert_eq!(king.title, "king");
    assert_eq!(king.royal_role, Some(RoyalRole::King));
    assert!(king.royal && king.ages());
    assert_eq!(king.skill_level(Skill::Conqueror), 2);
    assert_eq!(king.skill_level(Skill::Dread), 2);
    assert_eq!(king.spent_levels(), 4);
    assert_eq!(k.level_for_xp(king.xp), 4);
    assert_eq!(k.full_name(king), "король Ричард I");
    let b = MarshalBonuses::of(k, king);
    assert_eq!(b.enemy_morale, -2);
    assert_eq!(b.morale_enemy_land, 2);
    assert_eq!(
        b.morale_in(BattleContext {
            enemy_territory: true,
            ..Default::default()
        }),
        2
    );
    // повторный вызов ничего не меняет
    let mut w2 = w.clone();
    w2.init_courts(k, wd());
    assert_eq!(w2.kingdoms, w.kingdoms);
    // у всех держав король с именем и портретом в атласе
    for kd in &w.kingdoms {
        let mut court = kd.court.clone();
        let kn = court.king_knight_mut().unwrap();
        assert!(!kn.name.is_empty());
        assert!(kn.portrait < 538);
    }
}

#[test]
fn royals_recalled_and_reassigned_keep_xp() {
    let (t, k) = (t(), kt());
    let mut w = world();
    let e = kingdom(&w, "England");
    super::army_tests::seat_king(&mut w, e);
    let (id, king) = w.king_knight(e).unwrap();
    let xp = king.xp;
    assert_eq!(w.exile(t, e, id), Err(ActionError::WrongProfession));
    w.recall_royal(t, e, id).unwrap();
    assert_eq!(w.kingdoms[e].court.occupied(), 0);
    assert_eq!(w.kingdoms[e].court.reserve.len(), 1);
    let id2 = w.assign_royal(t, e, 0, Profession::Builder).unwrap();
    let kn = w.kingdoms[e].court.get(id2).unwrap();
    assert_eq!(kn.profession, Profession::Builder);
    assert_eq!(kn.xp, xp);
    assert_eq!(w.kingdoms[e].balance.wages, 0, "король бесплатен");
    // нанятый — не королевский
    rich(&mut w, e);
    let m = w
        .hire_knight(t, k, e, Profession::Marshal, 0, None)
        .unwrap();
    assert_eq!(w.recall_royal(t, e, m), Err(ActionError::WrongProfession));
}

// ---------------------------------------------------------------------------------------------
// опыт и навыки
// ---------------------------------------------------------------------------------------------

#[test]
fn marshal_levels_up_and_picks_skills() {
    let (t, k) = (t(), kt());
    let mut w = world();
    let e = kingdom(&w, "England");
    rich(&mut w, e);
    let m = w
        .hire_knight(t, k, e, Profession::Marshal, 0, None)
        .unwrap();
    court_events(&mut w);
    assert_eq!(w.skill_points(k, e, m), 0);
    assert!(w.skill_choices(k, e, m).is_empty());
    assert_eq!(w.add_marshal_xp(k, e, m, 499), None);
    assert_eq!(w.add_marshal_xp(k, e, m, 1), Some(1));
    assert!(matches!(
        court_events(&mut w)[..],
        [CourtEvent::LevelUp { level: 1, .. }]
    ));
    let ch = w.skill_choices(k, e, m);
    assert_eq!(ch.len(), 3, "три новых навыка");
    assert_eq!(ch, world_choices(m));
    let first = ch[0];
    let outside = Skill::ALL.into_iter().find(|s| !ch.contains(s)).unwrap();
    assert_eq!(w.learn_skill(k, e, m, outside), Err(ActionError::MaxLevel));
    assert_eq!(w.learn_skill(k, e, m, first), Ok(1));
    assert_eq!(w.learn_skill(k, e, m, first), Err(ActionError::NothingToDo));
    // до потолка: 18 уровней = 6 навыков × 3
    w.add_marshal_xp(k, e, m, 1_000_000);
    assert_eq!(w.knight_level(k, e, m), 18);
    while let Some(&s) = w.skill_choices(k, e, m).first() {
        w.learn_skill(k, e, m, s).unwrap();
    }
    let kn = w.kingdoms[e].court.get(m).unwrap();
    assert_eq!(kn.skills.len(), MAX_SKILLS);
    assert!(kn.skills.iter().all(|&(_, l)| l == 3));
    assert_eq!(kn.spent_levels(), 18);
    assert_eq!(
        kn.xp,
        k.xp_for_level(18),
        "опыт не растёт выше 18-го уровня"
    );
    // не маршал опыта не получает
    let b = w
        .hire_knight(t, k, e, Profession::Builder, 0, None)
        .unwrap();
    assert_eq!(w.add_marshal_xp(k, e, b, 5000), None);
}

/// Предложение навыков в свежем мире для того же рыцаря — то же.
fn world_choices(m: u32) -> Vec<Skill> {
    let (t, k) = (t(), kt());
    let mut w = world();
    let e = kingdom(&w, "England");
    rich(&mut w, e);
    let m2 = w
        .hire_knight(t, k, e, Profession::Marshal, 0, None)
        .unwrap();
    assert_eq!(m, m2);
    w.add_marshal_xp(k, e, m2, 500);
    w.skill_choices(k, e, m2)
}

#[test]
fn learning_skill_speeds_marshal_xp() {
    let k = kt();
    let mut kn = Knight::new(Profession::Marshal, 0);
    assert_eq!(MarshalBonuses::of(k, &kn).scaled_xp(1000), 1000);
    kn.skills.push((Skill::Learning, 1));
    assert_eq!(MarshalBonuses::of(k, &kn).scaled_xp(1000), 1200);
    kn.skills[0].1 = 3;
    assert_eq!(MarshalBonuses::of(k, &kn).scaled_xp(1000), 2000);
}

#[test]
fn skill_bonuses_from_params() {
    let k = kt();
    let mut kn = Knight::new(Profession::Marshal, 0);
    let b = MarshalBonuses::of(k, &kn);
    assert_eq!(
        b,
        MarshalBonuses {
            engines: SiegeEngines::for_level(0),
            plunder_gold: 300,
            ..Default::default()
        }
    );
    assert!(b.engines.ladders && !b.engines.ram);
    kn.skills = vec![
        (Skill::Engineering, 2),
        (Skill::Ballistics, 3),
        (Skill::Archer, 3),
        (Skill::Admiral, 1),
        (Skill::Enforcer, 2),
        (Skill::Tactics, 1),
    ];
    let b = MarshalBonuses::of(k, &kn);
    assert!(b.engines.ballista && b.engines.ram && b.engines.catapult && !b.engines.trebuchet);
    assert_eq!(b.ranged_damage_pct, 40);
    assert_eq!((b.unit_xp_pct[1], b.arrows_pct), (200, 50));
    assert!(b.archers_no_friendly_fire);
    assert_eq!(
        (b.sea_battle_pct, b.morale_at_sea, b.sea_speed_pct),
        (25, 2, 10)
    );
    assert!(b.can_build_ships);
    assert_eq!((b.plunder_speed_pct, b.plunder_gold), (50, 1000));
    assert!(b.can_fortify);
    assert_eq!(b.tactics_pct, 50);
    let ctx = BattleContext {
        tactical: true,
        at_sea: true,
        ..Default::default()
    };
    assert_eq!(b.attack_pct_in(ctx), 75);
    assert_eq!(b.morale_in(ctx), 2);
}

#[test]
fn skill_tooltips_substitute_levels() {
    let k = kt();
    let s = skill_tooltip(k, Skill::Leadership, 2);
    assert!(
        s.contains("Уровень 1: боевой дух армии повышается: +1"),
        "{s}"
    );
    assert!(s.contains("» Уровень 2:"), "{s}");
    assert!(!s.contains('<'), "{s}");
    let s = skill_tooltip(k, Skill::Enforcer, 0);
    assert!(s.contains("добыча 700 золотых"), "{s}");
    for sk in Skill::ALL {
        assert!(!skill_tooltip(k, sk, 1).contains("<P"), "{sk:?}");
    }
}

// ---------------------------------------------------------------------------------------------
// обучение и наместники
// ---------------------------------------------------------------------------------------------

#[test]
fn educate_costs_books_up_to_five_stars() {
    let (t, k) = (t(), kt());
    let mut w = world();
    let e = kingdom(&w, "England");
    w.kingdoms[e].treasury.gold = 5000;
    let b = w
        .hire_knight(t, k, e, Profession::Builder, 0, None)
        .unwrap();
    let m = w
        .hire_knight(t, k, e, Profession::Marshal, 0, None)
        .unwrap();
    w.kingdoms[e].treasury.books = 999;
    assert_eq!(
        w.educate(t, k, e, b),
        Err(ActionError::NoBooks { need: 1000 })
    );
    assert_eq!(w.educate(t, k, e, m), Err(ActionError::WrongProfession));
    w.kingdoms[e].treasury.books = 5000;
    for s in 1..=5 {
        assert_eq!(w.educate(t, k, e, b), Ok(s));
    }
    assert_eq!(w.kingdoms[e].treasury.books, 0);
    w.kingdoms[e].treasury.books = 5000;
    assert_eq!(w.educate(t, k, e, b), Err(ActionError::MaxLevel));
}

#[test]
fn governors_not_marshal_or_spy() {
    let (t, k) = (t(), kt());
    let mut w = world();
    let e = kingdom(&w, "England");
    rich(&mut w, e);
    let m = w
        .hire_knight(t, k, e, Profession::Marshal, 0, None)
        .unwrap();
    let s = w.hire_knight(t, k, e, Profession::Spy, 0, None).unwrap();
    let b = w
        .hire_knight(t, k, e, Profession::Builder, 0, None)
        .unwrap();
    let c = w.hire_knight(t, k, e, Profession::Cleric, 0, None).unwrap();
    let p = w.kingdoms[e].provinces[0];
    assert_eq!(
        w.appoint_governor(t, p, Some(m)),
        Err(ActionError::WrongProfession)
    );
    assert_eq!(
        w.appoint_governor(t, p, Some(s)),
        Err(ActionError::WrongProfession)
    );
    assert_eq!(w.governor_candidates(e), [b, c]);
    w.appoint_governor(t, p, Some(b)).unwrap();
    assert_eq!(w.governed_by(e, b), Some(p));
    // «вернуть ко двору» снимает наместника
    w.back_to_court(t, e, b).unwrap();
    assert_eq!(w.governed_by(e, b), None);
    // шпион за границей / пленник — не наместник
    let mut kn = Knight::new(Profession::Builder, 3);
    assert!(can_govern(&kn));
    kn.task = Task::Imprisoned { by: 0 };
    assert!(!can_govern(&kn));
}

#[test]
fn governor_bonus_lines_follow_econst() {
    let t = t();
    let b = governor_bonus_lines(t, Profession::Builder);
    assert!(b.iter().any(|l| {
        l.star == 2
            && l.text
                .contains(&format!("{}", t.econ.builder2_zones_upgrade))
    }));
    assert!(b.windows(2).all(|w| w[0].star <= w[1].star));
    let c = governor_bonus_lines(t, Profession::Cleric);
    assert!(c.iter().any(|l| l.star == 4 && l.text.contains("счастью")));
    for p in [Profession::Landlord, Profession::Merchant] {
        assert!(!governor_bonus_lines(t, p).is_empty());
    }
    assert!(governor_bonus_lines(t, Profession::Marshal).is_empty());
    assert!(governor_bonus_lines(t, Profession::Spy).is_empty());
}

// ---------------------------------------------------------------------------------------------
// шпионы
// ---------------------------------------------------------------------------------------------

#[test]
fn spy_missions_from_spies_json() {
    let k = kt();
    let sp = k.missions.iter().find(|m| m.id == "sign_peace").unwrap();
    assert_eq!((sp.c1, sp.c2), (30, 5));
    assert_eq!(sp.catch_pct(0), 30);
    assert_eq!(sp.catch_pct(3), 15);
    assert_eq!(sp.catch_pct(9), 0);
    assert_eq!(sp.check_interval_ms, 60_000);
    assert_eq!(sp.param("a1"), 20);
    assert_eq!(sp.param("ai1"), 10_000);
    let ids: Vec<&str> = missions_for(&k.missions, SpyRole::Marshal)
        .iter()
        .map(|m| m.id.as_str())
        .collect();
    assert_eq!(ids, ["sign_peace", "army_revolt", "defect"]);
    assert_eq!(missions_for(&k.missions, SpyRole::Spy).len(), 4);
    let mut puppet = Knight::new(Profession::Merchant, 2);
    assert_eq!(SpyRole::of(&puppet), SpyRole::Trader);
    puppet.royal_role = Some(RoyalRole::King);
    assert_eq!(SpyRole::of(&puppet), SpyRole::King);
    assert_eq!(SpyRole::King.menu_key(), "spy_king");
    assert!(k.menus.contains_key(&SpyRole::Trader.menu_key()));
}

/// Англия и Франция, у Франции шпион в очереди при английском дворе.
fn spy_setup(k: &KnightTables) -> (SimWorld, usize, usize, u32) {
    let t = t();
    let mut w = world();
    let e = kingdom(&w, "England");
    let f = kingdom(&w, "France");
    rich(&mut w, e);
    rich(&mut w, f);
    let spy = w.hire_knight(t, k, f, Profession::Spy, 0, None).unwrap();
    w.infiltrate(f, spy, e).unwrap();
    assert!(w.is_waiting_spy(f, spy));
    assert_eq!(w.kingdoms[e].court.infiltrators.len(), 1);
    (w, e, f, spy)
}

#[test]
fn spy_takes_place_of_next_hire_but_not_first_marshal() {
    let t = t();
    let k = kt_with(|k| k.rules.infiltrate_base_pct = 100);
    let (mut w, e, f, spy) = spy_setup(&k);
    w.clock.game_ms += k.rules.infiltrate_min_wait_ms;
    // первый маршал кампании гарантированно чист
    let m1 = w
        .hire_knight(t, &k, e, Profession::Marshal, 0, None)
        .unwrap();
    assert_eq!(w.kingdoms[e].court.get(m1).unwrap().spy_of, None);
    // следующий найм — шпион
    let m2 = w
        .hire_knight(t, &k, e, Profession::Marshal, 0, None)
        .unwrap();
    assert_eq!(w.kingdoms[e].court.get(m2).unwrap().spy_of, Some((f, spy)));
    assert_eq!(
        w.kingdoms[f].court.get(spy).unwrap().task,
        Task::Infiltrated {
            target: e,
            puppet: m2
        }
    );
    assert!(w.kingdoms[e].court.infiltrators.is_empty());
    assert!(court_events(&mut w).contains(&CourtEvent::SpyPlaced {
        kingdom: f,
        knight: spy,
        target: e
    }));
    // отзыв: личина исчезает, место освобождается
    let occ = w.kingdoms[e].court.occupied();
    w.defiltrate(t, f, spy).unwrap();
    assert_eq!(w.kingdoms[e].court.occupied(), occ - 1);
    assert!(w.kingdoms[f].court.get(spy).unwrap().at_court());
}

#[test]
fn spy_waits_before_taking_place() {
    let t = t();
    let k = kt_with(|k| k.rules.infiltrate_base_pct = 100);
    let (mut w, e, _, _) = spy_setup(&k);
    w.hire_knight(t, &k, e, Profession::Marshal, 0, None)
        .unwrap();
    let id = w
        .hire_knight(t, &k, e, Profession::Builder, 0, None)
        .unwrap();
    assert_eq!(
        w.kingdoms[e].court.get(id).unwrap().spy_of,
        None,
        "ещё не дождался (`INFILTRATE_WAIT`)"
    );
    let k0 = kt_with(|k| k.rules.infiltrate_base_pct = 0);
    w.clock.game_ms += k.rules.infiltrate_min_wait_ms;
    let id = w
        .hire_knight(t, &k0, e, Profession::Builder, 0, None)
        .unwrap();
    assert_eq!(w.kingdoms[e].court.get(id).unwrap().spy_of, None, "шанс 0");
}

#[test]
fn counter_spy_five_stars_catches_all() {
    let t = t();
    let k = kt_with(|k| k.rules.infiltrate_base_pct = 100);
    let (mut w, e, f, spy) = spy_setup(&k);
    w.clock.game_ms += k.rules.infiltrate_min_wait_ms;
    w.hire_knight(t, &k, e, Profession::Marshal, 0, None)
        .unwrap();
    let puppet = w
        .hire_knight(t, &k, e, Profession::Builder, 0, None)
        .unwrap();
    assert!(w.kingdoms[e].court.get(puppet).unwrap().spy_of.is_some());
    assert_eq!(w.counter_spy_pct(&k, e), 0);
    let guard = w.hire_knight(t, &k, e, Profession::Spy, 0, None).unwrap();
    assert_eq!(w.counter_spy_pct(&k, e), k.rules.counter_pct[0]);
    w.kingdoms[e].court.get_mut(guard).unwrap().stars = 5;
    assert_eq!(w.counter_spy_pct(&k, e), 100, "FAQ: шпион 5★ ловит всех");
    let occ = w.kingdoms[e].court.occupied();
    w.court_update(t, &k);
    w.clock.game_ms += k.rules.counter_check_ms;
    w.court_update(t, &k);
    let c = &w.kingdoms[e].court;
    assert!(c.get(puppet).is_none());
    assert_eq!(c.prisoners.len(), 1);
    assert!(c.prisoners[0].spy && !c.prisoners[0].revealed);
    assert_eq!(c.prisoners[0].origin, Some((f, spy)));
    assert_eq!(c.occupied(), occ, "пленник занимает место личины");
    let s = w.kingdoms[f].court.get(spy).unwrap();
    assert_eq!(s.task, Task::Imprisoned { by: e });
    assert_eq!(s.burned, [e]);
    let ev = court_events(&mut w);
    assert!(ev.contains(&CourtEvent::CaughtSpy { kingdom: e }));
    assert!(ev.contains(&CourtEvent::SpyCaught {
        kingdom: f,
        knight: spy,
        target: e
    }));
}

#[test]
fn torture_reveals_spy_then_war_and_ransom() {
    let t = t();
    let k = kt_with(|k| {
        k.rules.infiltrate_base_pct = 100;
        k.rules.torture_death_pct = 0;
        k.rules.torture_confess_pct = 100;
    });
    let (mut w, e, f, spy) = spy_setup(&k);
    let guard = w.hire_knight(t, &k, e, Profession::Spy, 0, None).unwrap();
    w.kingdoms[e].court.get_mut(guard).unwrap().stars = 5;
    w.court_update(t, &k);
    w.clock.game_ms += k.rules.counter_check_ms;
    w.court_update(t, &k);
    assert_eq!(w.kingdoms[e].court.prisoners.len(), 1, "пойман в очереди");
    assert_eq!(
        w.declare_war_prisoner(t, e, 0),
        Err(ActionError::NothingToDo),
        "хозяин неизвестен"
    );
    let power = w.kingdoms[e].power;
    w.torture_prisoner(t, &k, e, 0).unwrap();
    assert!(w.kingdoms[e].court.prisoners[0].revealed);
    assert_eq!(w.kingdoms[e].power, (power - 1).max(KP_MIN));
    assert!(court_events(&mut w).contains(&CourtEvent::Tortured {
        kingdom: e,
        died: false,
        confessed: Some(f)
    }));
    w.declare_war_prisoner(t, e, 0).unwrap();
    assert!(w.at_war(e, f));
    let price = w.ransom_price(t, &k, &w.kingdoms[e].court.prisoners[0]);
    assert_eq!(price, 1000);
    let (ge, gf) = (w.kingdoms[e].treasury.gold, w.kingdoms[f].treasury.gold);
    assert_eq!(w.ask_ransom_prisoner(t, &k, e, 0), Ok(1000));
    assert_eq!(w.kingdoms[e].treasury.gold, ge + 1000);
    assert_eq!(w.kingdoms[f].treasury.gold, gf - 1000);
    assert!(w.kingdoms[e].court.prisoners.is_empty());
    assert!(w.kingdoms[f].court.get(spy).unwrap().at_court());
}

#[test]
fn torture_can_kill() {
    let t = t();
    let k = kt_with(|k| k.rules.torture_death_pct = 100);
    let mut w = world();
    let e = kingdom(&w, "England");
    let f = kingdom(&w, "France");
    rich(&mut w, f);
    let m = w
        .hire_knight(t, &k, f, Profession::Marshal, 0, None)
        .unwrap();
    assert!(w.capture_knight(t, f, m, e));
    w.torture_prisoner(t, &k, e, 0).unwrap();
    assert!(w.kingdoms[e].court.prisoners.is_empty());
    assert!(w.kingdoms[f].court.get(m).is_none());
    assert!(court_events(&mut w).iter().any(|ev| matches!(
        ev,
        CourtEvent::Died {
            cause: DeathCause::Tortured,
            ..
        }
    )));
}

// ---------------------------------------------------------------------------------------------
// пленники (крючки боя)
// ---------------------------------------------------------------------------------------------

#[test]
fn captured_marshal_killed_when_no_room() {
    let (t, k) = (t(), kt());
    let mut w = world();
    let e = kingdom(&w, "England");
    let f = kingdom(&w, "France");
    rich(&mut w, e);
    let m = w.kingdoms[f].court.first_marshal().unwrap();
    // есть место — в плену, клетка на портрете, место у хозяина сохраняется
    assert!(w.capture_knight(t, f, m, e));
    assert_eq!(
        w.kingdoms[f].court.get(m).unwrap().task,
        Task::Imprisoned { by: e }
    );
    assert_eq!(w.kingdoms[e].court.prisoners.len(), 1);
    assert!(w.kingdoms[e].court.prisoners[0].revealed);
    assert_eq!(
        w.kingdoms[f].balance.wages, 10,
        "флаг PRISONER_WAGES: платим и за пленного"
    );
    // выкуп хозяином
    assert_eq!(w.offer_ransom(t, k, f, m), Ok(1000));
    assert!(w.kingdoms[f].court.get(m).unwrap().at_court());
    // мест нет — убит
    while w.free_slots(e) > 0 {
        w.hire_knight(t, k, e, Profession::Builder, 0, None)
            .unwrap();
    }
    assert!(!w.capture_knight(t, f, m, e));
    assert!(w.kingdoms[f].court.get(m).is_none());
    assert!(court_events(&mut w).iter().any(|ev| matches!(
        ev,
        CourtEvent::Died {
            cause: DeathCause::NoRoom,
            ..
        }
    )));
}

#[test]
fn prisoner_free_execute_abandon() {
    let (t, k) = (t(), kt());
    let mut w = world();
    let e = kingdom(&w, "England");
    let f = kingdom(&w, "France");
    rich(&mut w, f);
    let a = w
        .hire_knight(t, k, f, Profession::Marshal, 0, None)
        .unwrap();
    let b = w
        .hire_knight(t, k, f, Profession::Marshal, 0, None)
        .unwrap();
    let c = w
        .hire_knight(t, k, f, Profession::Marshal, 0, None)
        .unwrap();
    for id in [a, b, c] {
        assert!(w.capture_knight(t, f, id, e));
    }
    w.free_prisoner(t, e, 0).unwrap();
    assert!(w.kingdoms[f].court.get(a).unwrap().at_court());
    w.execute_prisoner(t, e, 0).unwrap();
    assert!(w.kingdoms[f].court.get(b).is_none());
    // хозяин отказался: место у него свободно, пленник остаётся без хозяина
    let occ = w.kingdoms[f].court.occupied();
    w.abandon_prisoner(t, f, c).unwrap();
    assert_eq!(w.kingdoms[f].court.occupied(), occ - 1);
    assert_eq!(w.kingdoms[e].court.prisoners[0].origin, None);
    assert_eq!(
        w.ask_ransom_prisoner(t, k, e, 0),
        Err(ActionError::NothingToDo)
    );
    w.execute_prisoner(t, e, 0).unwrap();
    assert!(w.kingdoms[e].court.prisoners.is_empty());
}

#[test]
fn exile_frees_slot_and_spy_cover() {
    let t = t();
    let k = kt_with(|k| k.rules.infiltrate_base_pct = 100);
    let (mut w, e, f, spy) = spy_setup(&k);
    w.clock.game_ms += k.rules.infiltrate_min_wait_ms;
    w.hire_knight(t, &k, e, Profession::Marshal, 0, None)
        .unwrap();
    let puppet = w
        .hire_knight(t, &k, e, Profession::Builder, 0, None)
        .unwrap();
    assert!(w.kingdoms[e].court.get(puppet).is_some());
    w.exile(t, f, spy).unwrap();
    assert!(w.kingdoms[e].court.get(puppet).is_none(), "личина исчезла");
    assert!(w.kingdoms[f].court.get(spy).is_none());
}

#[test]
fn infiltrate_rules() {
    let (t, k) = (t(), kt());
    let mut w = world();
    let e = kingdom(&w, "England");
    let f = kingdom(&w, "France");
    rich(&mut w, e);
    let m = w
        .hire_knight(t, k, e, Profession::Marshal, 0, None)
        .unwrap();
    let s = w.hire_knight(t, k, e, Profession::Spy, 0, None).unwrap();
    assert_eq!(w.infiltrate(e, m, f), Err(ActionError::WrongProfession));
    assert_eq!(w.infiltrate(e, s, e), Err(ActionError::NothingToDo));
    w.infiltrate(e, s, f).unwrap();
    assert_eq!(w.infiltrate(e, s, f), Err(ActionError::Busy));
    assert_eq!(w.educate(t, k, e, s), Ok(1), "учится и за границей");
    w.back_to_court(t, e, s).unwrap();
    assert!(w.kingdoms[f].court.infiltrators.is_empty());
    assert!(w.kingdoms[e].court.get(s).unwrap().at_court());
}

#[test]
fn orders_from_menu_in2() {
    let k = kt();
    let mut kn = Knight::new(Profession::Merchant, 0);
    assert!(k.orders(&kn).contains(&"stop_trade".to_owned()));
    kn.task = Task::Imprisoned { by: 1 };
    assert_eq!(k.orders(&kn), ["abandon_prisoner", "offer_ransom_prisoner"]);
    let mut kn = Knight::new(Profession::Cleric, 0);
    kn.special = super::court::Special::Pope;
    assert_eq!(k.orders(&kn), ["excomunicate", "get_out_of_my_court"]);
    assert_eq!(k.prisoner_orders().len(), 5);
}

#[test]
fn texts_fill_knight_tags() {
    use super::knights::fill_tags;
    let k = kt();
    let mut kn = Knight::new(Profession::Builder, 2);
    kn.name = "Jehan.m".into();
    let s = k.knight_text("cmddescr;idle", &kn, |_, _| None).unwrap();
    assert!(s.starts_with("Ваш зодчий, граф Джехан, ждет"), "{s}");
    assert!(!s.contains('%') && !s.contains('<'), "{s}");
    let s = k.knight_text("ui_help;educate", &kn, |_, _| None).unwrap();
    assert_eq!(s, "Зодчий: дать образование");
    let s = fill_tags("при дворе %1<KINGDOM:gen>%, 50%% <X>", |n, c| {
        (n == "KINGDOM").then(|| format!("[{c}]"))
    });
    assert_eq!(s, "при дворе [gen], 50% <X>");
}
