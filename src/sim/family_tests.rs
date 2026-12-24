//! Тесты королевской семьи (Q10): возраст и смерть от старости, наследование (сын, наследник, спор
//! рыцарей двора 18 против 5★, случайный рыцарь, штрафы KP), браки и родство, таблица `claim.in2`
//! построчно, «Экономика» короля × звёзды, счастье от рождений и свадеб, король при дворе без детей,
//! служба членов семьи. Числа — `family.json` (claim.in2, kage.tsv), `constants.json` и `KoH.exe`
//! (`docs/SIM-FAMILY.md`).

use std::sync::OnceLock;

use super::court::{Knight, RoyalRole};
use super::family::*;
use super::family_world::Post;
use super::happiness::DynastyEvent;
use super::knights::{KnightSources, KnightTables, MAX_LEVEL};
use super::knights_world::DeathCause;
use super::power::KpLoss;
use super::rng::{SimRng, Stream};
use super::tables::Profession;
use super::tests::{high, kingdom, read, t, wd};
use super::world::{SimEvent, SimWorld};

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

fn ft() -> &'static FamilyTables {
    static F: OnceLock<FamilyTables> = OnceLock::new();
    F.get_or_init(|| {
        FamilyTables::from_json(&read("web/assets/data/family.json"), Some(wd())).expect("family.json")
    })
}

/// Высокое Средневековье (1000 г.: Англия — Ричард I, королева Марфа, принцесса Алиса) с семьями.
fn world() -> SimWorld {
    let mut w = high();
    w.init_families(t(), kt(), wd());
    w.take_events();
    w
}

fn fam(w: &SimWorld, k: usize) -> &Family {
    &w.kingdoms[k].court.family
}

fn fam_mut(w: &mut SimWorld, k: usize) -> &mut Family {
    &mut w.kingdoms[k].court.family
}

fn family_events(w: &mut SimWorld) -> Vec<FamilyEvent> {
    w.take_events()
        .into_iter()
        .filter_map(|e| match e {
            SimEvent::Family(f) => Some(f),
            _ => None,
        })
        .collect()
}

/// Сдвинуть игровое время и прогнать время семьи.
fn advance(w: &mut SimWorld, ms: u64) {
    w.clock.game_ms += ms;
    w.family_update(t(), ft(), kt());
}

fn dyn_value(w: &SimWorld, k: usize, e: DynastyEvent) -> i64 {
    w.kingdoms[k].mood.dynasty[e as usize].value
}

/// Взрослый член семьи с рыцарем в резерве (сын) или без (дочь).
fn add_child(w: &mut SimWorld, k: usize, sex: Sex, name: &str, born_ms: i64) -> MemberId {
    let f = fam_mut(w, k);
    let id = f.alloc_id();
    f.children.push(Member {
        id,
        sex,
        name: name.into(),
        portrait: 3,
        born_ms,
        die_ms: born_ms + LIFE_BASE_MS,
        talents: [1, 1, 1, 1, 1],
        origin: None,
        spouse: None,
        grown: true,
    });
    if sex == Sex::Male {
        w.kingdoms[k].court.reserve.push(Knight {
            royal: true,
            royal_role: Some(RoyalRole::Prince(0)),
            name: name.into(),
            title: "prince".into(),
            member: Some(id),
            royal_blood: true,
            ..Knight::new(Profession::Marshal, 0)
        });
    }
    id
}

/// Убрать всех детей (и рыцарей принцев).
fn no_children(w: &mut SimWorld, k: usize) {
    fam_mut(w, k).children.clear();
    w.kingdoms[k].court.reserve.retain(|kn| kn.royal_role != Some(RoyalRole::Prince(0))
        && !matches!(kn.royal_role, Some(RoyalRole::Prince(_))));
}

fn king_name(w: &SimWorld, k: usize) -> String {
    fam(w, k).king.as_ref().unwrap().name.clone()
}

// ---------------------------------------------------------------------------------------------
// таблицы
// ---------------------------------------------------------------------------------------------

#[test]
fn family_tables_load_1_05() {
    let f = ft();
    assert_eq!(f.ages.len(), 8);
    assert_eq!(f.age(0, "base"), "младенец");
    assert_eq!(f.age(2, "cap"), "Недоросль");
    assert_eq!(f.age(7, "base"), "Старец");
    assert_eq!(f.talents[0].name, "Экономика");
    assert_eq!(f.talents[4].name, "Религия");
    assert_eq!(f.text("royalfamilywnd;claim"), Some("Заявить о своих правах"));
    assert_eq!(f.text("royalfamilywnd;wnd_title"), Some("Правящая династия"));
    assert_eq!(f.texts["family;king_dies"].len(), 7);
    assert!(f.text("family;inh_noble").unwrap().contains("<HEIRNAME>"));
    // культурные титулы: Германия — император, Русь — князь
    let g = f.kingdom_titles(crate::data::world::Period::High, "Germany");
    assert_eq!((g.title.as_str(), g.king.as_str(), g.queen.as_str()), ("empire", "emperor", "empress"));
    assert_eq!(f.title("emperor", "base"), "император");
    assert_eq!(f.kinghood("empire", "base"), "Империя");
    assert_eq!(f.kingdom_titles(crate::data::world::Period::High, "England").king, "king");
    assert_eq!(f.title("tzarina", "base"), "царица");
    assert!(f.castle_pt.len() > 100);
}

#[test]
fn claim_chances_match_econst() {
    let f = ft();
    for (s, ai, pl) in [
        (Stance::War, "ClaimAIWarChance", "ClaimPlayerWarChance"),
        (Stance::Peace, "ClaimAIPeaceChance", "ClaimPlayerPeaceChance"),
        (Stance::Nap, "ClaimAINAPChance", "ClaimPlayerNAPChance"),
        (Stance::Alliance, "ClaimAIAllianceChance", "ClaimPlayerAllianceChance"),
    ] {
        assert_eq!(f.claim_row(true, s).chance, econst(t(), ai), "{s:?}");
        assert_eq!(f.claim_row(false, s).chance, econst(t(), pl), "{s:?}");
    }
}

// ---------------------------------------------------------------------------------------------
// claim.in2 построчно: 4 отношения × 3 исхода (не настаивать / уступить / отказать)
// ---------------------------------------------------------------------------------------------

fn pair(action: Option<ClaimAction>, relation: i64) -> ClaimPair {
    ClaimPair { action, relation }
}

#[test]
fn claim_table_rows_4x3() {
    use ClaimAction::{Peace, War};
    let f = ft();
    // претендент ИИ: (chance, ai_no — не стал настаивать, player_yes — игрок уступил, player_no — отказал)
    let ai = [
        (Stance::War, 100, pair(None, 500), pair(Some(Peace), 0), pair(None, -1000)),
        (Stance::Peace, 80, pair(None, 500), pair(None, 500), pair(Some(War), 0)),
        (Stance::Nap, 65, pair(None, 500), pair(None, 500), pair(Some(War), 0)),
        (Stance::Alliance, 50, pair(None, 500), pair(None, 1000), pair(Some(War), 0)),
    ];
    for (s, chance, dropped, yielded, refused) in ai {
        let r = f.claim_row(true, s);
        assert_eq!(r.chance, chance, "ai {s:?}");
        assert_eq!(r.ai_no, dropped, "ai {s:?} не настаивает");
        assert_eq!(r.player_yes, yielded, "ai {s:?} игрок уступил");
        assert_eq!(r.player_no, refused, "ai {s:?} игрок отказал");
        // настаивает, если Random(0, 99) > chance
        assert!(!ai_presses_claim(&r, chance.min(99) as u64), "{s:?}");
        if chance < 99 {
            assert!(ai_presses_claim(&r, chance as u64 + 1), "{s:?}");
        }
    }
    // на войне ИИ не настаивает никогда: 100 > любого броска 0…99
    assert!((0..100).all(|x| !ai_presses_claim(&f.claim_row(true, Stance::War), x)));
    // претендент игрок: (chance, player_no — передумал, ai_yes — ИИ уступил, ai_no — ИИ отказал)
    let pl = [
        (Stance::War, 70, pair(Some(Peace), 0), pair(Some(Peace), 0), pair(None, -500)),
        (Stance::Peace, 70, pair(None, 500), pair(None, -500), pair(Some(War), 0)),
        (Stance::Nap, 70, pair(None, 500), pair(None, -500), pair(Some(War), 0)),
        (Stance::Alliance, 50, pair(None, 1000), pair(None, -1000), pair(Some(War), 0)),
    ];
    for (s, chance, dropped, yielded, refused) in pl {
        let r = f.claim_row(false, s);
        assert_eq!(r.chance, chance, "player {s:?}");
        assert_eq!(r.player_no, dropped, "player {s:?} передумал");
        assert_eq!(r.ai_yes, yielded, "player {s:?} ИИ уступил");
        assert_eq!(r.ai_no, refused, "player {s:?} ИИ отказал");
        // уступает, если Random(0, 99) ≤ chance
        assert!(ai_yields_claim(&r, chance as u64));
        assert!(!ai_yields_claim(&r, chance as u64 + 1));
    }
}

#[test]
fn claim_count_one_to_three_never_last_province_of_player() {
    assert_eq!(claim_count(10, 5, 6, false), 1);
    assert_eq!(claim_count(25, 5, 6, false), 2);
    assert_eq!(claim_count(39, 5, 6, false), 3);
    assert_eq!(claim_count(39, 2, 3, false), 2, "не больше доступных");
    assert_eq!(claim_count(39, 3, 3, true), 2, "игроку оставить последнюю");
    assert_eq!(claim_count(39, 3, 3, false), 3);
}

/// Родство: принцесса Англии (игрок) замужем за принцем Франции; Франция теряет короля.
fn kin_setup() -> (SimWorld, usize, usize) {
    let mut w = world();
    let e = kingdom(&w, "England");
    let fr = kingdom(&w, "France");
    w.player = Some(e);
    let alice = fam(&w, e).daughters().next().unwrap().id;
    let prince = add_child(&mut w, fr, Sex::Male, "Louis.m", -100_000);
    w.marry(t(), e, alice, fr, prince).unwrap();
    w.take_events();
    (w, e, fr)
}

#[test]
fn relative_king_death_offers_claim_to_player() {
    let (mut w, e, fr) = kin_setup();
    assert!(w.kin(e, fr) && w.kin(fr, e));
    no_children(&mut w, fr); // у Франции не будет сына — неважно: претензия при любой смерти короля
    assert!(w.king_dies(t(), ft(), kt(), fr, DeathCause::Battle));
    let claims = &fam(&w, e).claims;
    assert_eq!(claims.len(), 1, "претензия родственного дома");
    let c = claims[0].clone();
    assert!(c.by_player && c.claimant == e && c.split == fr);
    assert!((1..=3).contains(&c.provinces.len()));
    let cap = w.kingdoms[fr].capital;
    assert!(c.provinces.iter().all(|p| Some(*p) != cap), "столицу не требуют");
    assert!(c.provinces.iter().all(|p| w.province(*p).unwrap().owner == Some(fr)));
    // отказ претендента в мире: отношения +500 (player_no), земли на месте
    w.take_events();
    assert_eq!(w.answer_claim(t(), ft(), 0, false), Ok(ClaimOutcome::Dropped));
    let ev = family_events(&mut w);
    assert!(ev.contains(&FamilyEvent::Relation { a: e, b: fr, delta: 500 }));
    assert!(fam(&w, e).claims.is_empty());
}

#[test]
fn player_claim_yes_yields_or_refuses_by_table() {
    for stance in Stance::ALL {
        let (mut w, e, fr) = kin_setup();
        let provs: Vec<_> = w.kingdoms[fr]
            .provinces
            .iter()
            .copied()
            .filter(|p| Some(*p) != w.kingdoms[fr].capital)
            .take(2)
            .collect();
        let mut rng = SimRng::stream(1, Stream::Family, 0);
        w.start_claim(t(), ft(), e, fr, provs.clone(), stance, "Philip.m", &mut rng);
        assert_eq!(fam(&w, e).claims.len(), 1, "{stance:?}: диалог игроку");
        w.take_events();
        let out = w.answer_claim(t(), ft(), 0, true).unwrap();
        let row = ft().claim_row(false, stance);
        let ev = family_events(&mut w);
        let rel: i64 = ev
            .iter()
            .filter_map(|e| match e {
                FamilyEvent::Relation { delta, .. } => Some(*delta),
                _ => None,
            })
            .sum();
        match out {
            ClaimOutcome::Yielded => {
                assert_eq!(rel, row.ai_yes.relation, "{stance:?}");
                assert!(provs.iter().all(|p| w.province(*p).unwrap().owner == Some(e)));
            }
            ClaimOutcome::Refused => {
                assert_eq!(rel, row.ai_no.relation, "{stance:?}");
                assert!(provs.iter().all(|p| w.province(*p).unwrap().owner == Some(fr)));
                // мир/ненападение/союз — отказ означает войну
                assert_eq!(w.at_war(e, fr), row.ai_no.action == Some(ClaimAction::War));
            }
            ClaimOutcome::Dropped => panic!("игрок сказал «да»"),
        }
    }
}

#[test]
fn ai_claim_on_player_lands_yield_or_refuse() {
    // ИИ-Франция требует земли Англии (игрока); в мире настаивает с шансом 19 % — перебираем зёрна
    let mut seen_dialog = false;
    for seed in 0..64u64 {
        let mut w = world();
        let e = kingdom(&w, "England");
        let fr = kingdom(&w, "France");
        w.player = Some(e);
        let provs: Vec<_> = w.kingdoms[e]
            .provinces
            .iter()
            .copied()
            .filter(|p| Some(*p) != w.kingdoms[e].capital)
            .take(1)
            .collect();
        let mut rng = SimRng::stream(seed, Stream::Family, 7);
        w.start_claim(t(), ft(), fr, e, provs.clone(), Stance::Peace, "Richard I.m", &mut rng);
        if fam(&w, e).claims.is_empty() {
            // не стал настаивать: +500
            let ev = family_events(&mut w);
            assert!(ev.contains(&FamilyEvent::Relation { a: fr, b: e, delta: 500 }));
            continue;
        }
        seen_dialog = true;
        let c = &fam(&w, e).claims[0];
        assert!(!c.by_player);
        let mut w2 = w.clone();
        // уступить: +500, провинция уходит
        assert_eq!(w.answer_claim(t(), ft(), 0, true), Ok(ClaimOutcome::Yielded));
        assert_eq!(w.province(provs[0]).unwrap().owner, Some(fr));
        // отказать: война
        assert_eq!(w2.answer_claim(t(), ft(), 0, false), Ok(ClaimOutcome::Refused));
        assert!(w2.at_war(fr, e));
        assert_eq!(w2.province(provs[0]).unwrap().owner, Some(e));
        break;
    }
    assert!(seen_dialog, "за 64 зерна ИИ ни разу не настоял (шанс 19 %)");
}

// ---------------------------------------------------------------------------------------------
// старт, возраст, смерть от старости
// ---------------------------------------------------------------------------------------------

#[test]
fn start_families_from_kings_files() {
    let w = world();
    assert!(w.families_ready());
    let e = kingdom(&w, "England");
    let f = fam(&w, e);
    let king = f.king.as_ref().unwrap();
    assert_eq!(king.name, "Richard I.m");
    assert_eq!(f.queen.as_ref().unwrap().name, "Martha.f");
    assert_eq!(f.daughters().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["Alice.f"]);
    assert_eq!(f.sons().count(), 0);
    // рыцарь короля связан с членом семьи
    let mut court = w.kingdoms[e].court.clone();
    assert_eq!(court.king(), None, "король на старте не служит (Q40)");
    assert_eq!(court.king_knight_mut().unwrap().member, Some(king.id));
    // на старте стадия 1…4, срок 90…150 минут, таланты 0…3
    for k in 0..w.kingdoms.len() {
        let f = fam(&w, k);
        for m in f.king.iter().chain(f.children.iter()) {
            let life = m.die_ms - m.born_ms;
            assert!((5_400_000..=9_000_000).contains(&life), "{}", m.name);
            assert!((1..=4).contains(&m.stage(0)), "{} стадия {}", m.name, m.stage(0));
            assert!(m.talents.iter().all(|&s| s <= 3));
            assert!(m.grown);
        }
        // принцы на старте — рыцари резерва
        for s in f.sons() {
            assert!(matches!(w.member_post(k, s.id), Some(Post::Reserve(_))), "{}", s.name);
        }
        // «Экономика» короля — бонус городов
        assert_eq!(w.kingdoms[k].king_economy, w.king_talent(k, Talent::Economy));
    }
    // Англия 1200: принц Ричард II с навыком «Лидерство» 1
    let mut w = SimWorld::new(wd(), t(), crate::data::world::Period::Late, 0, Default::default());
    w.init_families(t(), kt(), wd());
    let e = kingdom(&w, "England");
    let p = fam(&w, e).sons().next().unwrap().clone();
    assert_eq!(p.name, "Richard II.m");
    let kn = w.member_knight(e, p.id).unwrap();
    assert_eq!(kn.skills.len(), 1);
    assert!(kn.royal && kn.royal_blood && kn.member == Some(p.id));
}

#[test]
fn age_stages_from_birth_to_term() {
    // 8 стадий: (сейчас − рождение)·8 / срок
    let (b, d) = (0, 8_000_000);
    assert_eq!(age_stage(b, d, 0), 0);
    assert_eq!(age_stage(b, d, 999_999), 0);
    assert_eq!(age_stage(b, d, 1_000_000), 1);
    assert_eq!(age_stage(b, d, 4_500_000), 4);
    assert_eq!(age_stage(b, d, 7_999_999), 7);
    assert_eq!(age_stage(b, d, 20_000_000), 7, "после срока — старец");
    // срок жизни 90…150 минут
    let mut rng = SimRng::stream(0, Stream::Family, 0);
    for _ in 0..200 {
        let l = roll_lifespan(&mut rng);
        assert!((90 * 60_000..=150 * 60_000).contains(&l));
        assert_eq!((l - LIFE_BASE_MS) % LIFE_STEP_MS, 0);
    }
    assert_eq!(born_at_stage(1_000_000, 8_000_000, 3), (-2_000_000, 6_000_000));
}

#[test]
fn king_dies_of_old_age_and_queen_does_not() {
    let mut w = world();
    let e = kingdom(&w, "England");
    w.player = Some(e);
    let now = w.clock.game_ms as i64;
    // королева «старше» срока — не умирает; король — умирает
    fam_mut(&mut w, e).queen.as_mut().unwrap().die_ms = now - 1;
    fam_mut(&mut w, e).king.as_mut().unwrap().die_ms = now + 30_000;
    let power = w.kingdoms[e].power;
    advance(&mut w, FAMILY_TICK_MS);
    let ev = family_events(&mut w);
    assert!(ev.iter().any(|x| matches!(x, FamilyEvent::KingDied { kingdom, cause: DeathCause::Age, .. } if *kingdom == e)));
    assert!(ev.iter().any(|x| matches!(x, FamilyEvent::Crowned { kingdom, .. } if *kingdom == e)));
    assert_ne!(king_name(&w, e), "Richard I.m");
    // старость — без KPDKingKilled; без сына — KPDNoHeirs
    assert_eq!(w.kingdoms[e].power, (power - KpLoss::NoHeirs.amount(t())).max(-5));
    assert_eq!(dyn_value(&w, e, DynastyEvent::KingDied), -10);
    // принцесса Алиса не дочь нового короля — ушла из семьи, королевы у нового короля нет
    assert!(fam(&w, e).children.is_empty());
    assert!(fam(&w, e).queen.is_none());
    // новому королю — стадия 1…4
    let m = fam(&w, e).king.clone().unwrap();
    assert!((1..=4).contains(&m.stage(w.clock.game_ms)));
    assert_eq!(fam(&w, e).reigns, 2);
}

#[test]
fn children_grow_into_princes_with_knights() {
    let mut w = world();
    let e = kingdom(&w, "England");
    w.player = Some(e);
    let id = w.royal_birth(t(), kt(), e, Some(Sex::Male)).unwrap();
    assert_eq!(dyn_value(&w, e, DynastyEvent::HeirBorn), 5, "рождение: dynbb +5");
    let c = fam(&w, e).child(id).unwrap().clone();
    assert!(!c.grown);
    assert_eq!(w.member_post(e, id), None, "младенец — не рыцарь");
    // через L/8 — входит в возраст: рыцарь в резерве
    let eighth = ((c.die_ms - c.born_ms) / 8) as u64;
    w.take_events();
    advance(&mut w, eighth + FAMILY_TICK_MS);
    assert!(fam(&w, e).child(id).unwrap().grown);
    assert!(matches!(w.member_post(e, id), Some(Post::Reserve(_))));
    let ev = family_events(&mut w);
    assert!(ev.iter().any(|x| matches!(x, FamilyEvent::Grown { member, sex: Sex::Male, .. } if *member == id)));
    // вести игрока
    assert!(fam(&w, e).notices.iter().any(|(_, n)| matches!(n, FamilyEvent::Born { .. })));
}

#[test]
fn birth_sex_rule_three_and_three() {
    assert_eq!(birth_sex(50, 0, 0), Some(Sex::Male));
    assert_eq!(birth_sex(51, 0, 0), Some(Sex::Female));
    assert_eq!(birth_sex(90, 0, 3), Some(Sex::Male), "три дочери — сын");
    assert_eq!(birth_sex(10, 3, 0), Some(Sex::Female), "три сына — дочь");
    assert_eq!(birth_sex(10, 3, 3), None);
    // расписание: 1…6 рождений в окне [сейчас + 3 мин, срок − 11¼ мин]
    let mut rng = SimRng::stream(3, Stream::Family, 3);
    for _ in 0..100 {
        let v = schedule_births(&mut rng, 0, 6_000_000);
        assert!((1..=6).contains(&v.len()));
        assert!(v.windows(2).all(|p| p[0] <= p[1]));
        assert!(v.iter().all(|&b| (FIRST_BIRTH_MS..=6_000_000 - LAST_BIRTH_MS).contains(&b)));
    }
    // бездетность объявляется ближе к старости: [срок − 2L/8, срок − L/8)
    let a = infertile_announce_ms(0, 8_000_000, 12345);
    assert!((6_000_000..7_000_000).contains(&a));
}

#[test]
fn king_at_court_does_not_conceive() {
    let mut w = world();
    let e = kingdom(&w, "England");
    let now = w.clock.game_ms as i64;
    let before = fam(&w, e).children.len();
    {
        let f = fam_mut(&mut w, e);
        f.fertility = Fertility::Decided;
        f.births = vec![now + 1];
    }
    // король служит при дворе (маршал) — рождение пропадает
    super::army_tests::seat_king(&mut w, e);
    assert!(matches!(
        w.member_post(e, fam(&w, e).king.as_ref().unwrap().id),
        Some(Post::Court(_))
    ));
    advance(&mut w, FAMILY_TICK_MS);
    assert_eq!(fam(&w, e).children.len(), before);
    assert!(fam(&w, e).births.is_empty());
    // отозван в резерв — дети рождаются
    let king = fam(&w, e).king.as_ref().unwrap().id;
    w.recall_family(t(), e, king).unwrap();
    let now = w.clock.game_ms as i64;
    fam_mut(&mut w, e).births = vec![now + 1];
    advance(&mut w, FAMILY_TICK_MS);
    assert_eq!(fam(&w, e).children.len(), before + 1);
    // без королевы — тоже нет детей
    fam_mut(&mut w, e).queen = None;
    fam_mut(&mut w, e).crowned_ms = w.clock.game_ms; // чтобы не женился сам
    let now = w.clock.game_ms as i64;
    fam_mut(&mut w, e).births = vec![now + 1];
    advance(&mut w, FAMILY_TICK_MS);
    assert_eq!(fam(&w, e).children.len(), before + 1);
}

#[test]
fn bachelor_king_automarries_after_ten_minutes() {
    let mut w = world();
    let e = kingdom(&w, "England");
    fam_mut(&mut w, e).queen = None;
    fam_mut(&mut w, e).crowned_ms = w.clock.game_ms;
    advance(&mut w, AUTOMARRY_MS - FAMILY_TICK_MS);
    assert!(fam(&w, e).queen.is_none());
    w.take_events();
    advance(&mut w, 2 * FAMILY_TICK_MS);
    let q = fam(&w, e).queen.clone().expect("женился");
    assert_eq!(q.origin, None, "знатная девица своей державы");
    assert!(q.name.ends_with(".f"));
    let ev = family_events(&mut w);
    assert!(ev.iter().any(|x| matches!(x, FamilyEvent::Married { b: None, king: true, .. })));
    assert_eq!(dyn_value(&w, e, DynastyEvent::KingMarried), 10, "свадьба короля: dynkm +10");
}

// ---------------------------------------------------------------------------------------------
// наследование
// ---------------------------------------------------------------------------------------------

#[test]
fn eldest_son_inherits_and_designated_heir_wins() {
    for (heir_younger, expect) in [(false, Accession::Eldest), (true, Accession::Heir)] {
        let mut w = world();
        let e = kingdom(&w, "England");
        w.player = Some(e);
        let elder = add_child(&mut w, e, Sex::Male, "Henry.m", -3_000_000);
        let younger = add_child(&mut w, e, Sex::Male, "John.m", -1_000_000);
        if heir_younger {
            w.set_heir(e, younger).unwrap();
        }
        let power = w.kingdoms[e].power;
        assert!(w.king_dies(t(), ft(), kt(), e, DeathCause::Battle));
        let want = if heir_younger { "John.m" } else { "Henry.m" };
        assert_eq!(king_name(&w, e), want);
        let ev = family_events(&mut w);
        assert!(ev.iter().any(|x| matches!(x, FamilyEvent::Crowned { how, .. } if *how == expect)));
        // убит, но сын — только KPDKingKilled (1.05: 1)
        assert_eq!(w.kingdoms[e].power, power - KpLoss::KingKilled.amount(t()));
        // рыцарь сына стал королём; брат — ушёл из семьи (в резерве — уходит совсем)
        let king = fam(&w, e).king.clone().unwrap();
        let kn = w.member_knight(e, king.id).unwrap();
        assert_eq!(kn.royal_role, Some(RoyalRole::King));
        let other = if heir_younger { elder } else { younger };
        assert_eq!(w.member_post(e, other), None);
        assert!(fam(&w, e).children.is_empty());
    }
    // единственный сын
    let mut w = world();
    let e = kingdom(&w, "England");
    add_child(&mut w, e, Sex::Male, "Henry.m", -3_000_000);
    w.king_dies(t(), ft(), kt(), e, DeathCause::Age);
    let ev = family_events(&mut w);
    assert!(ev.iter().any(|x| matches!(x, FamilyEvent::Crowned { how: Accession::OnlySon, .. })));
}

#[test]
fn serving_brother_stays_as_paid_knight() {
    let mut w = world();
    let e = kingdom(&w, "England");
    w.player = Some(e);
    let _elder = add_child(&mut w, e, Sex::Male, "Henry.m", -3_000_000);
    let younger = add_child(&mut w, e, Sex::Male, "John.m", -1_000_000);
    let kid = w.assign_family(t(), kt(), e, younger, Profession::Merchant).unwrap();
    // брат-мятежник (20 %) — зерно подобрано так, чтобы мятежа не было; иначе он уходит из двора
    w.king_dies(t(), ft(), kt(), e, DeathCause::Age);
    let ev = family_events(&mut w);
    let rebelled = ev.iter().any(|x| matches!(x, FamilyEvent::BrothersRebel { .. }));
    match w.kingdoms[e].court.get(kid) {
        Some(kn) => {
            assert!(!rebelled);
            assert!(!kn.royal && kn.member.is_none() && kn.royal_role.is_none());
            assert!(kn.royal_blood, "королевская кровь остаётся (+10 в споре о троне)");
            assert_eq!(w.kingdoms[e].court.paid_count(Profession::Merchant), 1, "теперь с жалованьем");
        }
        None => assert!(rebelled, "брат исчез без мятежа"),
    }
}

/// Двор без сыновей: маршал уровня `lvl` и купец `stars`★.
fn dispute(player: bool, lvl: u32, stars: u8) -> (SimWorld, usize, String) {
    let mut w = world();
    let e = kingdom(&w, "England");
    w.player = if player { Some(e) } else { None };
    no_children(&mut w, e);
    let m = Knight {
        name: "Jehan.m".into(),
        xp: kt().xp_for_level(lvl),
        ..Knight::new(Profession::Marshal, 0)
    };
    let c = Knight {
        name: "Gaston.m".into(),
        ..Knight::new(Profession::Merchant, stars)
    };
    w.kingdoms[e].court.knights.clear();
    w.kingdoms[e].court.add(m).unwrap();
    w.kingdoms[e].court.add(c).unwrap();
    (w, e, String::new())
}

#[test]
fn throne_dispute_marshal_18_beats_5_stars() {
    assert_eq!(MAX_LEVEL, 18);
    assert_eq!(throne_score(Some(18), 0, false, false), 18);
    assert_eq!(throne_score(None, 5, false, false), 15);
    assert_eq!(throne_score(None, 2, true, true), 19, "+10 крови, +3 наместнику");
    // игрок: маршал 18 > купец 5★
    let (mut w, e, _) = dispute(true, 18, 5);
    let power = w.kingdoms[e].power;
    w.king_dies(t(), ft(), kt(), e, DeathCause::Battle);
    assert_eq!(king_name(&w, e), "Jehan.m");
    let ev = family_events(&mut w);
    assert!(ev.iter().any(|x| matches!(x, FamilyEvent::Crowned { how: Accession::Noble, .. })));
    // убит и без сына: KPDKingKilled + KPDNoHeirs (1.05: 1 + 2)
    let loss = KpLoss::KingKilled.amount(t()) + KpLoss::NoHeirs.amount(t());
    assert_eq!(loss, 3);
    assert_eq!(w.kingdoms[e].power, (power - loss).max(-5));
    // рыцарь стал королём: без жалованья, член семьи
    let (_, kn) = w.king_knight(e).unwrap();
    assert!(kn.royal && kn.member.is_some() && kn.name == "Jehan.m");
    // игрок: маршал 14 < купец 5★ (15)
    let (mut w, e, _) = dispute(true, 14, 5);
    w.king_dies(t(), ft(), kt(), e, DeathCause::Age);
    assert_eq!(king_name(&w, e), "Gaston.m");
    // ИИ: порядок обратный (1.05) — меньше очков
    let (mut w, e, _) = dispute(false, 18, 5);
    let order = w.throne_candidates(kt(), e);
    assert_eq!(order.iter().map(|c| c.1).collect::<Vec<_>>(), [15, 18]);
    w.king_dies(t(), ft(), kt(), e, DeathCause::Age);
    assert_eq!(king_name(&w, e), "Gaston.m");
}

#[test]
fn former_prince_first_in_dispute() {
    let (mut w, e, _) = dispute(true, 10, 1);
    let bro = Knight {
        name: "Edmund.m".into(),
        royal_blood: true,
        ..Knight::new(Profession::Builder, 1)
    };
    w.kingdoms[e].court.add(bro).unwrap();
    // 3 + 10 = 13 > маршал 10 > купец 3
    w.king_dies(t(), ft(), kt(), e, DeathCause::Age);
    assert_eq!(king_name(&w, e), "Edmund.m");
}

#[test]
fn nobody_at_court_random_knight_takes_throne() {
    let mut w = world();
    let e = kingdom(&w, "England");
    w.player = Some(e);
    no_children(&mut w, e);
    w.kingdoms[e].court.knights.clear();
    w.king_dies(t(), ft(), kt(), e, DeathCause::Age);
    let ev = family_events(&mut w);
    assert!(ev.iter().any(|x| matches!(x, FamilyEvent::Crowned { how: Accession::Random, .. })));
    let king = fam(&w, e).king.clone().unwrap();
    assert!(matches!(w.member_post(e, king.id), Some(Post::Reserve(_))));
    assert_eq!(w.kingdoms[e].king_economy, king.talent(Talent::Economy));
}

#[test]
fn spinoff_and_rebellion_thresholds() {
    assert_eq!(spinoff_threshold(Accession::Random, 0), 50);
    assert_eq!(spinoff_threshold(Accession::Noble, 3), 20);
    assert_eq!(spinoff_threshold(Accession::Noble, 1), 5);
    assert_eq!(brothers_rebel_pct(0), 0);
    assert_eq!(brothers_rebel_pct(1), 20);
    assert_eq!(brothers_rebel_pct(2), 40);
    assert_eq!(spinoff_text_key(1, false), "family;spin1");
    assert_eq!(spinoff_text_key(5, false), "family;spinseveral");
    assert_eq!(spinoff_text_key(12, false), "family;spinmany");
    assert_eq!(spinoff_text_key(20, false), "family;spinvast");
    assert_eq!(spinoff_text_key(20, true), "family;spineur");
}

#[test]
fn spinoff_loses_foreign_provinces_only() {
    // Англия: завоёванные провинции (ностальгия) отпадают при смуте; столица — никогда
    let mut seen = false;
    for seed in 0..40u64 {
        let mut w = high();
        w.seed = seed;
        w.init_families(t(), kt(), wd());
        let e = kingdom(&w, "England");
        no_children(&mut w, e);
        let cap = w.kingdoms[e].capital.unwrap();
        let foreign: Vec<_> = w.kingdoms[e].provinces.iter().copied().filter(|&p| p != cap).take(3).collect();
        for &p in &foreign {
            w.provinces.iter_mut().find(|x| x.id == p).unwrap().mood.loyalists_ms = 60_000;
        }
        // чужие для державы: другая вера или культура, сторонники прежнего хозяина, ностальгия
        let (faith, culture) = (w.kingdoms[e].religion.faith(), w.kingdoms[e].culture);
        let expected: Vec<_> = w.kingdoms[e]
            .provinces
            .iter()
            .copied()
            .filter(|&id| id != cap)
            .filter(|&id| {
                let p = w.province(id).unwrap();
                p.faith != faith
                    || p.culture != culture
                    || p.mood.loyalists_ms > 0
                    || p.mood.nostalgia.value > 0
            })
            .collect();
        assert!(foreign.iter().all(|p| expected.contains(p)));
        w.take_events();
        w.king_dies(t(), ft(), kt(), e, DeathCause::Age); // никого при дворе → случайный рыцарь → 50 %
        let ev = family_events(&mut w);
        if let Some(FamilyEvent::Spinoff { provinces, .. }) =
            ev.iter().find(|x| matches!(x, FamilyEvent::Spinoff { .. }))
        {
            seen = true;
            assert!(!provinces.contains(&cap));
            assert_eq!(provinces, &expected, "отпадают ровно чужие провинции");
            assert!(provinces.iter().all(|p| w.province(*p).unwrap().owner != Some(e)));
            assert!(w.kingdoms[e].provinces.contains(&cap));
            break;
        }
    }
    assert!(seen, "смута при случайном рыцаре (50 %) не случилась за 40 зёрен");
}

// ---------------------------------------------------------------------------------------------
// браки, родство, таланты
// ---------------------------------------------------------------------------------------------

#[test]
fn marriage_makes_kin_relation_plus_100_and_happiness() {
    let mut w = world();
    let e = kingdom(&w, "England");
    let fr = kingdom(&w, "France");
    let alice = fam(&w, e).daughters().next().unwrap().id;
    let louis = add_child(&mut w, fr, Sex::Male, "Louis.m", -100_000);
    assert!(!w.kin(e, fr));
    assert!(w.marriage_candidates(e, alice).contains(&(fr, louis)));
    w.marry(t(), e, alice, fr, louis).unwrap();
    assert!(w.kin(e, fr) && w.kin(fr, e));
    let ev = family_events(&mut w);
    assert!(ev.contains(&FamilyEvent::Relation { a: e, b: fr, delta: 100 }), "RelMarriage +100");
    assert_eq!(econst(t(), "RelMarriage"), 100);
    // брак детей: dynpm +10 обеим державам
    assert_eq!(dyn_value(&w, e, DynastyEvent::ChildMarried), 10);
    assert_eq!(dyn_value(&w, fr, DynastyEvent::ChildMarried), 10);
    // голос на выборах +5 родне (Q19)
    assert_eq!(w.vote_marriage_bonus(t(), fr, e), 5);
    assert_eq!(w.vote_marriage_bonus(t(), fr, kingdom(&w, "Scotland")), 0);
    // принцесса за границей: шпионам Англии во Франции +10 % сверх Разведки короля
    let base = 5 * w.king_talent(e, Talent::Espionage) as i64;
    assert!(w.princess_abroad(e, fr));
    assert!(!w.princess_abroad(fr, e));
    assert_eq!(w.espionage_bonus_pct(e, Some(fr)), base + PRINCESS_SPY_PCT);
    assert_eq!(w.espionage_bonus_pct(e, None), base);
    // повторно выдать нельзя
    assert!(w.marry(t(), e, alice, fr, louis).is_err());
}

#[test]
fn princess_becomes_foreign_queen() {
    let mut w = world();
    let e = kingdom(&w, "England");
    let sc = kingdom(&w, "Scotland");
    fam_mut(&mut w, sc).queen = None;
    let scot_king = fam(&w, sc).king.as_ref().unwrap().id;
    let alice = fam(&w, e).daughters().next().unwrap().id;
    w.marry(t(), sc, scot_king, e, alice).unwrap();
    let q = fam(&w, sc).queen.clone().unwrap();
    assert_eq!(q.name, "Alice.f");
    assert_eq!(q.origin, Some(e), "королева родом из Англии");
    assert_eq!(dyn_value(&w, sc, DynastyEvent::KingMarried), 10);
    assert!(w.kin(e, sc));
    // сын шотландского короля унаследует — королева остаётся родом из Англии, родство живо
    let _ = add_child(&mut w, sc, Sex::Male, "Malcolm.m", -2_000_000);
    w.king_dies(t(), ft(), kt(), sc, DeathCause::Age);
    assert!(w.princess_abroad(e, sc) || !fam(&w, sc).queen.is_some());
}

#[test]
fn ai_marriage_acceptance_interim() {
    let w = world();
    let e = kingdom(&w, "England");
    let fr = kingdom(&w, "France");
    assert!(w.marriage_accepted(e, fr));
    let mut w2 = w.clone();
    w2.wars.insert((e.min(fr), e.max(fr)));
    assert!(!w2.marriage_accepted(e, fr), "на войне — отказ");
    assert_eq!(marriage_score(1, 10, 0, 0), 10);
    assert_eq!(marriage_score(1, 10, 3, 0), 55);
}

#[test]
fn economy_talent_multiplies_king_town_bonus() {
    let mut w = world();
    let e = kingdom(&w, "England");
    let towns = w.kingdoms[e].provinces.len() as i64;
    for stars in 0..=3u8 {
        fam_mut(&mut w, e).king.as_mut().unwrap().talents[Talent::Economy.index()] = stars;
        w.apply_king_talents(t(), e);
        assert_eq!(w.kingdoms[e].king_economy, stars);
        assert_eq!(
            w.kingdoms[e].balance.king,
            t().king_economy.town_gold(stars) * towns,
            "{stars}★"
        );
    }
    assert_eq!(t().king_economy.town_gold(1) * 2, t().king_economy.town_gold(2));
    assert_eq!(t().king_economy.town_gold(1) * 3, t().king_economy.town_gold(3));
}

#[test]
fn religion_and_warfare_hooks_per_star() {
    let mut w = world();
    let e = kingdom(&w, "England");
    fam_mut(&mut w, e).king.as_mut().unwrap().talents = [0, 0, 3, 0, 2];
    let r = w.king_religion_bonus(t(), e);
    assert_eq!(r.missionary_fail_pct, 10);
    assert_eq!(r.missionary_kill_pct, 20);
    assert_eq!(r.pagan_join_pct, 20);
    assert_eq!(r.conversion_pct, 40);
    assert_eq!(w.army_morale_bonus(e), 3);
}

#[test]
fn child_death_and_wedding_happiness_factors() {
    let mut w = world();
    let e = kingdom(&w, "England");
    let p = add_child(&mut w, e, Sex::Male, "Henry.m", -2_000_000);
    let id = w.assign_family(t(), kt(), e, p, Profession::Marshal).unwrap();
    w.knight_killed(t(), e, id, DeathCause::Battle);
    advance(&mut w, 1);
    assert!(fam(&w, e).child(p).is_none());
    assert_eq!(dyn_value(&w, e, DynastyEvent::ChildDied), -5, "dynpd −5");
    assert_eq!(w.kingdoms[e].mood.dynasty[DynastyEvent::ChildDied as usize].value, -5);
    // знатная невеста принца: брак детей +10
    let q = add_child(&mut w, e, Sex::Male, "Edmund.m", -2_000_000);
    w.marry_noble(t(), kt(), e, q).unwrap();
    assert_eq!(dyn_value(&w, e, DynastyEvent::ChildMarried), 10);
    assert_eq!(fam(&w, e).child(q).unwrap().spouse.as_ref().unwrap().kingdom, None);
}

// ---------------------------------------------------------------------------------------------
// служба при дворе
// ---------------------------------------------------------------------------------------------

#[test]
fn family_serves_free_with_talent_stars() {
    let mut w = world();
    let e = kingdom(&w, "England");
    let p = add_child(&mut w, e, Sex::Male, "Henry.m", -2_000_000);
    fam_mut(&mut w, e).child_mut(p).unwrap().talents = [2, 0, 3, 1, 0];
    let id = w.assign_family(t(), kt(), e, p, Profession::Merchant).unwrap();
    let kn = w.kingdoms[e].court.get(id).unwrap();
    assert_eq!(kn.stars, 2, "купец — Экономика 2★");
    assert_eq!(kn.profession, Profession::Merchant);
    assert_eq!(w.kingdoms[e].court.paid_count(Profession::Merchant), 0, "семья служит бесплатно");
    assert!(matches!(w.member_post(e, p), Some(Post::Court(_))));
    // отозвать — резерв; маршалом — уровень по Стратегии (3)
    w.recall_family(t(), e, p).unwrap();
    assert!(matches!(w.member_post(e, p), Some(Post::Reserve(_))));
    let id = w.assign_family(t(), kt(), e, p, Profession::Marshal).unwrap();
    assert_eq!(w.knight_level(kt(), e, id), 3);
    assert_eq!(service_stars(&[2, 0, 3, 1, 0], Profession::Spy), 1);
    assert_eq!(service_stars(&[2, 0, 3, 1, 3], Profession::Cleric), 3);
    // уже служит — назначить нельзя
    assert!(w.assign_family(t(), kt(), e, p, Profession::Spy).is_err());
}

#[test]
fn heir_crown_toggles_on_sons_only() {
    let mut w = world();
    let e = kingdom(&w, "England");
    let alice = fam(&w, e).daughters().next().unwrap().id;
    assert!(w.set_heir(e, alice).is_err());
    let p = add_child(&mut w, e, Sex::Male, "Henry.m", 0);
    w.set_heir(e, p).unwrap();
    assert_eq!(fam(&w, e).heir, Some(p));
    w.set_heir(e, p).unwrap();
    assert_eq!(fam(&w, e).heir, None);
}

#[test]
fn foreign_spy_crowned_makes_puppet() {
    let mut w = world();
    let e = kingdom(&w, "England");
    let fr = kingdom(&w, "France");
    w.player = Some(e);
    no_children(&mut w, e);
    let puppet = Knight {
        name: "Renaud.m".into(),
        spy_of: Some((fr, 1)),
        xp: kt().xp_for_level(18),
        ..Knight::new(Profession::Marshal, 0)
    };
    w.kingdoms[e].court.add(puppet).unwrap();
    w.king_dies(t(), ft(), kt(), e, DeathCause::Age);
    let ev = family_events(&mut w);
    assert!(ev.contains(&FamilyEvent::SpyCrowned { kingdom: e, spy_owner: fr }));
}

#[test]
fn family_tick_runs_for_an_hour_without_panics() {
    let mut w = world();
    let e = kingdom(&w, "England");
    w.player = Some(e);
    let start: Vec<String> = (0..w.kingdoms.len()).filter_map(|k| fam(&w, k).king.as_ref().map(|m| m.name.clone())).collect();
    for _ in 0..180 {
        advance(&mut w, 60_000);
    }
    let ev = family_events(&mut w);
    let born = ev.iter().filter(|x| matches!(x, FamilyEvent::Born { .. })).count();
    let died = ev.iter().filter(|x| matches!(x, FamilyEvent::KingDied { .. })).count();
    assert!(born > 0, "за 3 часа никто не родился");
    assert!(died > 0, "за 3 часа ни один король не умер (срок 90…150 мин)");
    let now: Vec<String> = (0..w.kingdoms.len()).filter_map(|k| fam(&w, k).king.as_ref().map(|m| m.name.clone())).collect();
    assert_ne!(start, now);
    // семья в пределах: не больше 3 + 3 детей, у каждой живой державы король
    for k in 0..w.kingdoms.len() {
        let f = fam(&w, k);
        assert!(f.sons().count() <= 3 && f.daughters().count() <= 3);
        if !w.kingdoms[k].provinces.is_empty() {
            assert!(f.king.is_some(), "{}", w.kingdoms[k].key);
        }
    }
    // сохранение: семья сериализуется
    let j = serde_json::to_string(fam(&w, e)).unwrap();
    let back: Family = serde_json::from_str(&j).unwrap();
    assert_eq!(&back, fam(&w, e));
}

#[test]
fn kings_without_files_get_regional_names() {
    let w = world();
    let mut names = Vec::new();
    for k in 0..w.kingdoms.len() {
        let Some(king) = fam(&w, k).king.as_ref() else {
            continue;
        };
        // имя рыцаря короля и члена семьи — одно
        let mut court = w.kingdoms[k].court.clone();
        assert_eq!(court.king_knight_mut().unwrap().name, king.name);
        names.push(king.name.clone());
    }
    let otto = names.iter().filter(|n| *n == "Otto.m").count();
    assert!(otto * 10 < names.len(), "заглушка «Otto» у {otto} из {} королей", names.len());
    let mut distinct = names.clone();
    distinct.sort();
    distinct.dedup();
    assert!(distinct.len() * 10 >= names.len() * 7, "имён {} на {} королей", distinct.len(), names.len());
}

#[test]
fn papacy_stays_out_of_marriages() {
    let mut w = world();
    let e = kingdom(&w, "England");
    let pa = kingdom(&w, "Papacy");
    assert!(w.celibate(pa) && !w.celibate(e));
    let alice = fam(&w, e).daughters().next().unwrap().id;
    let cands = w.marriage_candidates(e, alice);
    assert!(!cands.is_empty());
    assert!(cands.iter().all(|&(o, _)| o != pa), "Папа не жених");
    let pope = fam(&w, pa).king.as_ref().unwrap().id;
    assert!(w.propose_marriage(t(), e, alice, pa, pope).is_err());
    // холостой Папа не женится и через 10 минут после коронации
    fam_mut(&mut w, pa).queen = None;
    advance(&mut w, AUTOMARRY_MS + 2 * FAMILY_TICK_MS);
    assert!(fam(&w, pa).king.is_some());
    assert!(fam(&w, pa).queen.is_none());
}
