//! Тесты ИИ королевств (Q21): таблицы `difficulty.in2` 1.05 и `ai_build.in2`, веса подкрепления и боя,
//! оценка провинций, расписание ходов по сложности, пауза `ai_paused`, найм и стройка, армии и вторжения,
//! война и взятие городов, детерминизм и час кампании × 3 эпохи на настоящей карте.

use std::sync::{Arc, OnceLock};

use super::SimConfig;
use super::ai::{AiDifficulty, Mission, ai_build};
use super::army_map::ArmyMap;
use super::diplomacy::{IncomingOffer, Proposal, RumorKind};
use super::knights::{KnightSources, KnightTables};
use super::save::SaveGame;
use super::tables::{Difficulty, Profession};
use super::tests::{high, kingdom, read, t, wd};
use super::town::POP_SCALE;
use super::world::{KingdomState, ProvinceState, SimWorld};
use crate::data::politmap::PoliticalMap;
use crate::data::world::Period;
use crate::data::worldmap::WorldGrids;

pub(super) fn kt() -> Arc<KnightTables> {
    static K: OnceLock<Arc<KnightTables>> = OnceLock::new();
    K.get_or_init(|| {
        let b: Vec<Vec<u8>> = KnightSources::FILES
            .iter()
            .map(|f| read(&format!("web/assets/data/{f}")))
            .collect();
        Arc::new(
            KnightTables::from_sources(&KnightSources {
                skills: &b[0],
                constants: &b[1],
                spies: &b[2],
                court: &b[3],
            })
            .expect("KnightTables"),
        )
    })
    .clone()
}

/// Соседство по политкарте `realms.bmp` (провинции 1…), стоянки у замков — как `army_tests::real_map`, и море.
pub(super) fn real_map() -> (ArmyMap, Vec<Vec<u16>>) {
    static M: OnceLock<(ArmyMap, Vec<Vec<u16>>)> = OnceLock::new();
    M.get_or_init(|| {
        let pm = PoliticalMap::from_bmp(&read("web/assets/maps/realms.bmp")).expect("realms.bmp");
        let adj = pm.adjacency(3);
        let n = adj.len().max(wd().provinces.len() + 1);
        let mut camp = vec![None; n];
        for p in &wd().provinces {
            camp[p.id as usize] = Some([
                p.castle_pt[0] as i64 * 16 + 8,
                p.castle_pt[1] as i64 * 16 + 8 + 178,
            ]);
        }
        let mut map = ArmyMap::from_points(&adj, &camp);
        // море — как в игре (Q32)
        let files: Vec<Vec<u8>> = crate::data::worldmap::WORLD_FILES
            .iter()
            .map(|f| read(&format!("web/assets/maps/world/{f}.dt")))
            .collect();
        let grids = WorldGrids::from_files(std::array::from_fn(|i| files[i].as_slice())).unwrap();
        let castles: Vec<_> = camp.iter().map(|c| c.map(|[x, y]| [x, y - 178])).collect();
        crate::game::army_map::add_sea(&mut map, &grids, &castles);
        let strat = read("web/assets/data/strat.json");
        map.nav = Some(crate::game::army_map::test_nav(&grids, &strat));
        map.find_quays();

        // смежность Q11: индекс = id − 1
        let dip: Vec<Vec<u16>> = pm
            .diplomacy_adjacency(&adj, crate::game::diplomacy::SEA_NEIGHBOUR_PX)
            .into_iter()
            .take(wd().provinces.len())
            .map(|v| v.iter().map(|&q| q as u16).collect())
            .collect();
        (map, dip)
    })
    .clone()
}

/// Мир эпохи с картой, таблицами двора и смежностью — как в игре.
pub(super) fn live(period: Period, seed: u64, difficulty: Difficulty) -> SimWorld {
    let cfg = SimConfig {
        difficulty,
        ..SimConfig::default()
    };
    let mut w = SimWorld::new(wd(), t(), period, seed, cfg);
    w.init_families(t(), &kt(), wd());
    let (map, adj) = real_map();
    w.set_army_map(map);
    w.set_adjacency(adj);
    w.set_knight_tables(kt());
    w.init_diplomacy(t());
    w.settle_europe(t());
    w
}

pub(super) fn run_min(w: &mut SimWorld, min: u64) {
    let tt = t();
    let n = min * 60_000 / w.clock.tick_ms;
    w.run_ticks(tt, n);
}

// ---------------------------------------------------------------------------------------------
// таблицы
// ---------------------------------------------------------------------------------------------

#[test]
fn difficulty_1_05_all_135_keys() {
    let tt = t();
    let mut keys = 0;
    for d in [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard] {
        keys += tt.difficulty_raw[&d].len();
    }
    // в шапке файла описан ещё `primary_target_weight`, но ни один уровень его не задаёт: 44 × 3
    assert_eq!(keys, 132, "44 ключа × 3 уровня");
    let e = AiDifficulty::of(tt, Difficulty::Easy);
    let n = AiDifficulty::of(tt, Difficulty::Normal);
    let h = AiDifficulty::of(tt, Difficulty::Hard);
    // 1.05 (не демо-числа разбора §«Сложность ИИ»)
    assert_eq!(
        [e.economy_tick, n.economy_tick, h.economy_tick],
        [60_000, 45_000, 30_000]
    );
    assert_eq!(
        [e.military_tick, n.military_tick, h.military_tick],
        [6000, 5000, 3000]
    );
    assert_eq!(
        [
            e.min_invade_army_squads,
            e.min_defend_army_squads,
            e.min_recall_army_squads
        ],
        [6, 4, 5]
    );
    assert_eq!(
        [
            n.min_invade_army_squads,
            n.min_defend_army_squads,
            n.min_recall_army_squads
        ],
        [7, 5, 6]
    );
    assert_eq!(
        [
            h.min_invade_army_squads,
            h.min_defend_army_squads,
            h.min_recall_army_squads
        ],
        [8, 6, 7]
    );
    assert_eq!(
        [
            e.max_invade_armies,
            n.max_invade_armies,
            h.max_invade_armies
        ],
        [10, 20, 50]
    );
    assert_eq!(
        [
            e.conquer_last_realm,
            n.conquer_last_realm,
            h.conquer_last_realm
        ],
        [20, 50, 90]
    );
    assert_eq!(n.invade_levels, vec![(1, 5), (3, 12), (10, 40)]);
    assert_eq!(
        [
            e.ai_income_modifier,
            n.ai_income_modifier,
            h.ai_income_modifier
        ],
        [100, 125, 150]
    );
    assert_eq!(h.empty_castle_weight, 2000);
    assert_eq!(h.reinforce_weight_balanced, 600);
    assert_eq!(n.primary_target_weight, super::ai::PRIMARY_TARGET_DEFAULT);
    // предел вторжения: 1 провинция — 5, 2–3 — 12, 4–10 — min(40, 20), дальше — 20
    assert_eq!(
        [
            n.invade_cap(1),
            n.invade_cap(3),
            n.invade_cap(7),
            n.invade_cap(30)
        ],
        [5, 12, 20, 20]
    );
    assert_eq!(
        [e.invade_cap(2), e.invade_cap(5), e.invade_cap(12)],
        [5, 8, 10]
    );
}

#[test]
fn reinforce_and_fight_weight_curves() {
    let n = AiDifficulty::of(t(), Difficulty::Normal);
    // -100…-85 — 0; -85…-50 — 0…200; -50…0 — 200…400; 0…50 — 400…200; 50…85 — 200…0
    let w: Vec<i64> = [-100, -85, -60, -50, -25, 0, 25, 50, 70, 85, 100]
        .iter()
        .map(|&e| n.reinforce_weight(e))
        .collect();
    assert_eq!(w, vec![0, 0, 142, 200, 300, 400, 300, 200, 86, 0, 0]);
    assert_eq!(AiDifficulty::fight_weight(100, 40), 0);
    assert_eq!(AiDifficulty::fight_weight(100, 75), 50);
    assert_eq!(AiDifficulty::fight_weight(100, 100), 100);
    assert_eq!(AiDifficulty::fight_weight(100, 250), 250);
}

#[test]
fn ai_build_lists_name_real_buildings() {
    let tt = t();
    for list in ai_build::ARMY
        .iter()
        .chain(&ai_build::FORTIFICATIONS)
        .chain(&ai_build::DEVELOPMENT)
    {
        for id in list.iter() {
            assert!(
                tt.building(id).is_some(),
                "ai_build.in2: нет постройки {id}"
            );
        }
    }
}

// ---------------------------------------------------------------------------------------------
// оценка
// ---------------------------------------------------------------------------------------------

#[test]
fn realm_value_neighbours_and_harbour_dominate() {
    let tt = t();
    let mut w = live(Period::High, 0, Difficulty::Normal);
    w.run_ticks(tt, 1);
    let fr = kingdom(&w, "France");
    // провинция у границы Франции ценнее для Франции, чем далёкая провинция той же величины
    let near: Vec<_> = w.kingdoms[fr]
        .provinces
        .iter()
        .flat_map(|&p| w.ai_adjacent(p))
        .filter(|&q| w.province(q).and_then(|x| x.owner) != Some(fr))
        .collect();
    assert!(!near.is_empty());
    let v = w.realm_value(tt, fr, near[0]);
    assert!(
        v.neighbours >= super::ai::realm_mod::NEIGHBOURS / 2,
        "{v:?}"
    );
    let far = w
        .provinces
        .iter()
        .map(|p| p.id)
        .find(|&p| {
            w.ai_adjacent(p)
                .iter()
                .all(|&q| w.province(q).and_then(|x| x.owner) != Some(fr))
        })
        .unwrap();
    assert_eq!(w.realm_value(tt, fr, far).neighbours, 0);
}

#[test]
fn player_threat_grows_with_player_realms() {
    let tt = t();
    let mut w = live(Period::High, 0, Difficulty::Hard);
    let d = w.ai_difficulty(tt);
    let p = w.player.unwrap();
    // Hard: 5…10 провинций — 0…100 %
    w.kingdoms[p].provinces.truncate(4);
    assert_eq!(w.player_threat_pct(&d), 0);
    let all: Vec<_> = w.provinces.iter().map(|x| x.id).take(10).collect();
    w.kingdoms[p].provinces = all;
    assert_eq!(w.player_threat_pct(&d), 100);
}

// ---------------------------------------------------------------------------------------------
// расписание и пауза
// ---------------------------------------------------------------------------------------------

#[test]
fn turns_follow_difficulty_ticks() {
    for (d, econ, mil) in [
        (Difficulty::Easy, 60_000u64, 6000u64),
        (Difficulty::Normal, 45_000, 5000),
        (Difficulty::Hard, 30_000, 3000),
    ] {
        let mut w = live(Period::High, 1, d);
        run_min(&mut w, 10);
        let ai = (0..w.kingdoms.len()).filter(|&k| w.is_ai(k)).count() as u64;
        // Q18: лоялисты меняют ход войн — державы могут погибнуть в прогоне (ходы были, пока живы),
        // поэтому верхняя граница включает и мёртвых
        let dead = (0..w.kingdoms.len()).filter(|&k| !w.alive(k)).count() as u64;
        let s = &w.ai.stats;
        // 10 минут: первый ход в случайный миг первого такта, дальше — раз в такт
        let lo = |tick: u64| ai * (600_000 / tick).saturating_sub(2);
        let hi = |tick: u64| (ai + dead) * (600_000 / tick + 1);
        assert!(
            (lo(econ)..=hi(econ)).contains(&s.econ_turns),
            "{d:?}: эконом. {} при {ai} ИИ",
            s.econ_turns
        );
        assert!(
            (lo(mil)..=hi(mil)).contains(&s.mil_turns),
            "{d:?}: воен. {} при {ai} ИИ",
            s.mil_turns
        );
    }
}

#[test]
fn ai_paused_stops_everything() {
    let tt = t();
    let mut w = live(Period::High, 2, Difficulty::Hard);
    w.diplomacy.ai_paused = true;
    let wars = w.wars.clone();
    run_min(&mut w, 20);
    assert_eq!(w.ai.stats.econ_turns + w.ai.stats.mil_turns, 0);
    // Q18: бунтовщики на карте — не ИИ (риск-бросок идёт своим потоком)
    assert!(
        w.armies
            .armies
            .values()
            .all(|a| a.owner == w.player || a.rebel.is_some())
    );
    // крестовый поход объявляет папа, а не ход ИИ
    let papal = w
        .religion
        .crusade
        .as_ref()
        .map(|c| (c.leader.min(c.target), c.leader.max(c.target)));
    let new: Vec<_> = (w.wars.difference(&wars).copied())
        .filter(|&p| Some(p) != papal)
        .collect();
    assert!(
        new.is_empty() && w.wars.is_superset(&wars),
        "без ИИ новых войн не бывает: {new:?}"
    );
    assert!(
        w.provinces
            .iter()
            .all(|p| p.town.construction.is_none() || p.owner == w.player)
    );
    // сняли паузу — ходы пошли
    w.diplomacy.ai_paused = false;
    run_min(&mut w, 3);
    assert!(w.ai.stats.econ_turns > 0 && w.ai.stats.mil_turns > 0);
    let _ = tt;
}

// ---------------------------------------------------------------------------------------------
// экономика и двор
// ---------------------------------------------------------------------------------------------

#[test]
fn ai_builds_hires_and_raises_armies() {
    let tt = t();
    let mut w = live(Period::High, 3, Difficulty::Normal);
    // казна побогаче, чтобы за 15 минут было видно всё
    for (k, kd) in w.kingdoms.iter_mut().enumerate() {
        if w.player != Some(k) {
            kd.treasury.gold += 20_000;
        }
    }
    run_min(&mut w, 15);
    let s = w.ai.stats.clone();
    assert!(s.builds > 20, "{s:?}");
    assert!(s.hires > 20, "{s:?}");
    assert!(s.armies > 10, "{s:?}");
    assert!(s.recruits > 20, "{s:?}");
    // маршалы ИИ ведут армии, у армий — миссии
    let ai_armies: Vec<_> = w
        .armies
        .armies
        .values()
        .filter(|a| a.owner.is_some_and(|k| w.is_ai(k)))
        .collect();
    assert!(!ai_armies.is_empty());
    for a in &ai_armies {
        let k = a.owner.unwrap();
        assert!(w.ai.mission(k, a.id).is_some(), "армия {} без миссии", a.id);
    }
    // двор ИИ: маршалы наняты по плану
    let fr = kingdom(&w, "France");
    assert!(w.kingdoms[fr].court.paid_count(Profession::Marshal) >= 1);
    let _ = tt;
}

/// Гарнизоны (`x:703e80`, `x:707b10`): держава тратит всегда, крестьян берут, только когда больше некого, и
/// меняют на настоящих солдат, полный гарнизон дорогих отрядов не трогают.
#[test]
fn garrisons_are_hired_as_in_the_exe() {
    let t = t();
    let mut w = live(Period::High, 1, Difficulty::Normal);
    let fr = kingdom(&w, "France");
    w.kingdoms[fr].court.knights.clear();
    let paris = w.kingdoms[fr].capital.unwrap();
    w.kingdoms[fr].provinces = vec![paris];

    let i = paris as usize - 1;
    super::army_tests::arm_town(&mut w, t, paris);
    let spend = |w: &mut SimWorld, seed: u64, gold: i64| {
        w.kingdoms[fr].treasury.gold = gold;
        let mut rng = super::rng::SimRng::stream(seed, super::rng::Stream::Ai, 0);
        w.ai_provinces(t, fr, 0, &mut rng);
    };
    let militia = t.army.u("militia");
    // без маршала и с казной меньше дохода + 1000 не копит
    w.armies.garrisons[i].squads.clear();
    (1..20).for_each(|seed| spend(&mut w, seed, 900));
    assert!(!w.armies.garrisons[i].squads.is_empty());
    let turn = |w: &mut SimWorld, seed: u64| spend(w, seed, 7500);
    w.armies.garrisons[i].squads.clear();
    // гарнизон — одна из трат хода, не обязательно первая
    for seed in 1..40 {
        if w.armies.garrisons[i].squads.is_empty() {
            turn(&mut w, seed);
        }
    }
    let g = &w.armies.garrisons[i].squads;
    assert!(
        (1..=3).contains(&g.len()),
        "до трёх отрядов за ход: {}",
        g.len()
    );
    assert!(
        g.iter().all(|s| s.unit != militia),
        "крестьян — только когда больше некого"
    );
    // крестьяне в полном гарнизоне сменятся солдатами
    w.armies.garrisons[i].squads =
        vec![super::army::Squad::full(&t.army, militia); super::army::GARRISON_SLOTS];
    for seed in 0..40 {
        turn(&mut w, seed);
    }
    let g = &w.armies.garrisons[i].squads;
    assert_eq!(g.len(), super::army::GARRISON_SLOTS);
    assert!(g.iter().all(|s| s.unit != militia));
}

/// Маршал не мечется (`x:412a00`): пока приказ и веса те же, поток случайности ответа не меняет.
#[test]
fn marshal_choice_depends_on_army_and_order_only() {
    let t = t();
    let mut w = live(Period::High, 3, Difficulty::Normal);
    for kd in &mut w.kingdoms {
        kd.treasury.gold += 20_000;
    }
    run_min(&mut w, 10);
    let d = w.ai_difficulty(t);
    let mut chosen = 0;
    for _ in 0..10 {
        run_min(&mut w, 1);
        for a in w.armies.armies.values() {
            let Some(k) = a.owner.filter(|&k| w.is_ai(k)) else {
                continue;
            };
            let rng = |seed| super::rng::SimRng::stream(seed, super::rng::Stream::Ai, 0);
            let pick = |seed| w.ai_marshal_choice(t, &d, k, a.id, &mut rng(seed));
            // сам список вариантов бросок меняет (лагерь на ходу — через раз): сравниваем при равных
            let opts = |seed| w.ai_marshal_options(t, &d, k, a.id, &mut rng(seed));
            let (first, same) = (pick(0), opts(0));
            chosen += first.is_some() as usize;
            assert!(
                (1..5).all(|s| pick(s) == first || opts(s) != same),
                "армия {}",
                a.id
            );
        }
    }
    assert!(chosen > 5, "{chosen}");
}

#[test]
fn ai_hire_opens_spy_infiltration() {
    // шпион игрока ждёт при дворе ИИ — ИИ нанимает, шпион внедряется (Q9 `infiltrate_on_hire`)
    let tt = t();
    let mut w = live(Period::High, 4, Difficulty::Normal);
    let p = w.player.unwrap();
    w.kingdoms[p].treasury.gold = 100_000;
    let spy = w.hire(tt, p, Profession::Spy, 5).unwrap();
    // самому доходному соседу наём по средствам
    let target = (w.neighbours(p).into_iter().filter(|&o| w.is_ai(o)))
        .max_by_key(|&o| w.kingdoms[o].balance.income)
        .unwrap();
    w.infiltrate(p, spy, target).unwrap();
    w.kingdoms[target].treasury.gold += 30_000;
    let hires0 = w.kingdoms[target].court.hires;
    run_min(&mut w, 20);
    assert!(
        w.kingdoms[target].court.hires > hires0,
        "ИИ при дворе цели никого не нанял"
    );
    let placed = w.kingdoms[target]
        .court
        .knights
        .values()
        .any(|kn| kn.spy_of == Some((p, spy)));
    let queued = w.kingdoms[target]
        .court
        .infiltrators
        .iter()
        .any(|i| i.knight == spy);
    // внедрение — с шансом (`INFILTRATE_CHANCE`): шпион либо при дворе под личиной, либо ещё ждёт
    assert!(placed || queued, "шпион пропал");
}

// ---------------------------------------------------------------------------------------------
// война
// ---------------------------------------------------------------------------------------------

#[test]
fn ai_wars_invade_and_take_towns() {
    let mut w = live(Period::High, 5, Difficulty::Hard);
    for (k, kd) in w.kingdoms.iter_mut().enumerate() {
        if w.player != Some(k) {
            kd.treasury.gold += 40_000;
        }
    }
    let owners0: Vec<_> = w.provinces.iter().map(|p| p.owner).collect();
    run_min(&mut w, 45);
    let s = w.ai.stats.clone();
    assert!(s.wars > 0, "ИИ не объявил войн: {s:?}");
    assert!(s.attacks + s.sieges > 0, "ни штурма, ни осады: {s:?}");
    let invading =
        w.ai.kingdoms
            .iter()
            .flat_map(|a| a.missions.iter())
            .any(|(_, m)| matches!(m, Mission::Invade { .. }));
    let changed = w
        .provinces
        .iter()
        .zip(&owners0)
        .filter(|(p, o)| p.owner != **o)
        .count();
    assert!(
        changed > 0 || invading,
        "ни взятых городов, ни вторжений: {s:?}"
    );
    if changed > 0 {
        assert!(
            w.diplomacy
                .rumors
                .iter()
                .any(|r| r.kind == RumorKind::Captured),
            "взятие города — слух в бегущей строке"
        );
    }
    assert!(w.diplomacy.rumors.iter().any(|r| r.kind == RumorKind::War));
}

#[test]
fn invasions_vs_player_capped_by_invade_levels() {
    let tt = t();
    let mut w = live(Period::High, 6, Difficulty::Easy);
    let p = w.player.unwrap();
    for (k, kd) in w.kingdoms.iter_mut().enumerate() {
        if Some(k) != w.player {
            kd.treasury.gold += 60_000;
        }
    }
    // все соседи игрока — в войне с ним
    for o in w.neighbours(p) {
        w.declare_war(tt, p, o);
    }
    let d = w.ai_difficulty(tt);
    for _ in 0..30 {
        run_min(&mut w, 1);
        let cap = d.invade_cap(w.kingdoms[p].provinces.len().max(1));
        assert!(
            w.ai_invasions_vs_player() <= cap.max(1) + 1,
            "вторжений {} при пределе {cap}",
            w.ai_invasions_vs_player()
        );
    }
}

// ---------------------------------------------------------------------------------------------
// детерминизм, сохранение, час кампании
// ---------------------------------------------------------------------------------------------

#[test]
fn same_seed_same_ai_history() {
    let tt = t();
    let mut a = live(Period::High, 9, Difficulty::Normal);
    let mut b = live(Period::High, 9, Difficulty::Normal);
    // a — разом, b — «кадрами» по 50 мс при скорости 10
    run_min(&mut a, 12);
    b.clock.press(super::clock::SpeedKey::Normal);
    while b.clock.game_ms < a.clock.game_ms {
        b.advance(tt, 50);
    }
    // часы `b` могли уйти на шаг дальше — догоняем `a`
    let extra = b.clock.game_ms - a.clock.game_ms;
    if extra > 0 {
        a.clock.advance_game(extra);
        a.run_ticks(tt, 0);
    }
    // турбо-скорость часов `b` — не состояние мира
    b.clock = a.clock.clone();
    if let Some((x, y)) = a.ai.log.iter().zip(&b.ai.log).find(|(x, y)| x != y) {
        panic!("истории разошлись: {x:?} и {y:?}");
    }
    assert_eq!(a.ai, b.ai, "одно зерно — одна история ИИ");
    assert_eq!(a.armies, b.armies);
    assert_eq!(a.wars, b.wars);
    for (x, y) in a.kingdoms.iter().zip(&b.kingdoms) {
        assert_eq!(x, y);
    }
    for (x, y) in a.provinces.iter().zip(&b.provinces) {
        assert_eq!(x, y);
    }
    assert_eq!(a, b);
}

#[test]
fn ai_state_survives_save_load() {
    let tt = t();
    let mut w = live(Period::High, 10, Difficulty::Normal);
    run_min(&mut w, 6);
    let json = SaveGame::capture(&w, "ai", false).to_json();
    let mut back = SaveGame::from_json(&json).unwrap().world;
    assert_eq!(back.ai, w.ai);
    back.set_army_map(real_map().0);
    back.set_knight_tables(kt());
    // дальше идут одинаково
    run_min(&mut w, 3);
    run_min(&mut back, 3);
    assert_eq!(back.ai, w.ai);
    let _ = tt;
}

#[test]
fn hour_of_campaign_three_periods_no_panic_no_mass_starvation() {
    for period in Period::ALL {
        let mut w = live(period, 11, Difficulty::Normal);
        let owners0: Vec<_> = w.provinces.iter().map(|p| p.owner).collect();
        run_min(&mut w, 60);
        let taken = w
            .provinces
            .iter()
            .zip(&owners0)
            .filter(|(p, o)| p.owner != **o)
            .count();
        let s = &w.ai.stats;
        assert!(s.econ_turns > 0 && s.mil_turns > 0, "{period:?}: {s:?}");
        assert!(s.builds > 0, "{period:?}: ИИ ничего не построил: {s:?}");
        let ai: Vec<_> = w
            .armies
            .armies
            .values()
            .filter(|a| a.owner.is_some_and(|k| w.is_ai(k)))
            .collect();
        let hungry = ai.iter().filter(|a| a.hungry).count();
        assert!(
            ai.is_empty() || hungry < ai.len(),
            "{period:?}: голодают все {} армий ИИ",
            ai.len()
        );
        for k in &w.kingdoms {
            assert!(
                k.treasury.gold > -1_000_000,
                "{period:?}: казна {} {}",
                k.key,
                k.treasury.gold
            );
        }
        eprintln!(
            "{period:?}: {s:?}; армий ИИ {}, голодных {hungry}, войн {}, провинций сменило хозяина {taken}",
            ai.len(),
            w.wars.len()
        );
    }
}

#[test]
fn high_campaign_smoke_numbers() {
    let mut w = high();
    // без карты и таблиц двора: ИИ строит и нанимает «голых» рыцарей, армий не выводит
    let tt = t();
    let n = 20 * 60_000 / w.clock.tick_ms;
    w.run_ticks(tt, n);
    assert!(w.ai.stats.econ_turns > 0);
    assert_eq!(w.ai.stats.armies, 0);
}

/// Замер для Q29: держава игрока ничего не делает — сколько провинций остаётся по десяткам минут.
/// `cargo test --release passive_player -- --ignored --nocapture`.
#[test]
#[ignore]
fn passive_player() {
    for (key, peace) in [("France", false), ("England", false), ("France", true)] {
        for seed in 1..=10 {
            let mut w = live(Period::High, seed, Difficulty::Normal);
            let me = w.kingdoms.iter().position(|k| k.key == key).unwrap();
            w.player = Some(me);
            // в игре это делает слой Bevy (`auto_armies`)
            w.raise_armies(t(), &kt(), me);
            let what = if peace { " мирится" } else { "" };
            let mut line = format!("{key}{what} {seed}: {}", w.kingdoms[me].provinces.len());
            for _ in 0..8 {
                for _ in 0..10 {
                    run_min(&mut w, 1);
                    let ask = |o: &IncomingOffer| matches!(o.proposal, Proposal::Peace(_));
                    while let Some(i) = w.diplomacy.offers.iter().position(ask).filter(|_| peace) {
                        let _ = w.answer_offer(t(), i, true);
                    }
                }
                let foes: Vec<_> = w
                    .enemies_of(me)
                    .into_iter()
                    .map(|e| &w.kingdoms[e].key[..2])
                    .collect();
                line += &format!(" {}{foes:?}", w.kingdoms[me].provinces.len());
            }
            eprintln!("{}", line.replace(['"', ' '], " ").replace("[]", ""));
        }
    }
}

/// Замер для Q29: захватов провинций во всём мире за 80 минут. Журнал оригинала (`docs/calibration/events/03`):
/// первый захват на 7-й минуте.
/// `cargo test --release world_pace -- --ignored --nocapture`.
#[test]
#[ignore]
fn world_pace() {
    let seeds = std::env::var("KOH_SEEDS").map_or(20, |x| x.parse().unwrap());
    for seed in 1..=seeds {
        let mut w = live(Period::High, seed, Difficulty::Normal);
        w.player = w.kingdoms.iter().position(|k| k.key == "England");
        let owners = |w: &SimWorld| w.provinces.iter().map(|p| p.owner).collect::<Vec<_>>();
        let (mut last, mut per, mut wars, mut storms) = (owners(&w), vec![], vec![], vec![]);
        // взятые города отдельно от отданных по миру (Q35)
        let (mut taken, mut sallies, mut seen) = (0, 0, 0);
        for _ in 0..8 {
            let (mut n, war, was) = ([0; 2], w.ai.stats.wars, taken);
            for _ in 0..10 {
                run_min(&mut w, 1);
                let now = owners(&w);
                for (a, b) in last.iter().zip(&now) {
                    if a != b {
                        n[b.is_none() as usize] += 1;
                    }
                }
                last = now;
                for x in w.sieges.taken.iter().filter(|x| x.at_ms > seen) {
                    taken += 1;
                    sallies += x.by_sally as u32;
                }
                seen = w.sieges.taken.last().map_or(seen, |x| x.at_ms);
            }
            per.push(n);
            wars.push(w.ai.stats.wars - war);
            storms.push(taken - was);
        }
        let left = |k: &str| {
            let k = w.kingdoms.iter().find(|x| x.key == k);
            k.map_or(0, |k| k.provinces.len())
        };
        let s = &w.ai.stats;
        eprintln!(
            "семя {seed}: захватов/мятежей по 10′ {per:?}, из них взято {taken} {storms:?}, разбив вылазку {sallies}, войн {wars:?}, ушли из боя {}, посадок {}, высадок {}, Франция {}, Германия {}",
            s.retreats,
            s.boardings,
            s.landings,
            left("France"),
            left("Germany")
        );
    }
}

/// Журнал войн и миров одного зерна с доводами сторон (Q35), как `>>> WAR` в журнале exe, и сколько каждая война
/// длилась. `cargo test --release war_journal -- --ignored --nocapture`.
#[test]
#[ignore]
fn war_journal() {
    for seed in 1..=3 {
        let mut w = live(Period::High, seed, Difficulty::Normal);
        w.player = w.kingdoms.iter().position(|k| k.key == "England");
        let pairs = |it: Vec<(u16, u16)>| -> String {
            let name = |(a, b): (u16, u16)| {
                format!(
                    "{}–{}",
                    w.kingdoms[a as usize].key, w.kingdoms[b as usize].key
                )
            };
            it.into_iter().map(name).collect::<Vec<_>>().join(", ")
        };
        let as16 = |&(a, b): &(usize, usize)| (a as u16, b as u16);
        eprintln!(
            "{seed} войны в начале: {}",
            pairs(w.wars.iter().map(as16).collect())
        );
        eprintln!(
            "{seed} торговля: {}",
            pairs(w.trade_agreements.iter().map(as16).collect())
        );
        eprintln!("{seed} пактов: {}", w.diplomacy.relations.pacts().count());
        let mut seen = 0;
        let mut kinds = std::collections::BTreeMap::new();
        for _ in 0..80 {
            run_min(&mut w, 1);
            for n in w.ai.log.iter().filter(|n| n.at_ms > seen) {
                if n.what.starts_with("война") || n.what.starts_with("мир") {
                    let who = &w.kingdoms[n.kingdom].key;
                    eprintln!("{seed} {:>3}′ {who}: {}", n.at_ms / 60_000, n.what);
                }
            }
            seen = w.ai.log.last().map_or(seen, |n| n.at_ms);
            for r in w
                .diplomacy
                .rumors
                .iter()
                .filter(|r| r.at_ms + 60_000 > w.tick_time_ms())
            {
                *kinds.entry(format!("{:?}", r.kind)).or_insert(0) += 1;
                if matches!(r.kind, RumorKind::NonAggression | RumorKind::Alliance) {
                    let (a, b) = (&w.kingdoms[r.a].key, &w.kingdoms[r.b].key);
                    eprintln!(
                        "{seed} {:>3}′ {:?} {a}–{b}, отношение {}",
                        r.at_ms / 60_000,
                        r.kind,
                        w.relation(r.a, r.b)
                    );
                }
            }
        }
        let at = |k: usize| w.kingdoms[k].provinces.len();
        let mut top: Vec<_> = (0..w.kingdoms.len()).map(|k| (at(k), k)).collect();
        top.sort_unstable_by(|a, b| b.cmp(a));
        let names = top
            .iter()
            .take(12)
            .map(|&(n, k)| format!("{} {n}", w.kingdoms[k].key));
        let pacts = w.diplomacy.relations.pacts().count();
        eprintln!("{seed} молва: {kinds:?}");
        eprintln!(
            "{seed} итог: {} | войн идёт {}, договоров {}, торговых {}",
            names.collect::<Vec<_>>().join(", "),
            w.wars.len(),
            pacts,
            w.trade_agreements.len()
        );
    }
}

/// Завоёвывают по кромке (`x:7048c0`): при общей сухопутной границе вглубь врага (через одну) не лезут, а без
/// границы — только через одну.
#[test]
fn conquest_goes_along_the_border() {
    let w = live(Period::High, 1, Difficulty::Normal);
    let map = w.army_map();
    let mut inner = 0;
    for k in 0..w.kingdoms.len() {
        for e in w.neighbours(k) {
            let land = |p: u8| {
                map.links[p as usize].iter().any(|l| {
                    l.kind != crate::sim::army_map::LinkKind::Sea
                        && w.province(l.to).and_then(|x| x.owner) == Some(k)
                })
            };
            let ps = &w.kingdoms[e].provinces;
            if !ps.iter().any(|&p| land(p)) {
                continue;
            }
            for &p in ps {
                let a = w.realm_attraction(k, e, p);
                if land(p) {
                    assert_eq!(a, 100, "{} — {}", w.kingdoms[k].key, w.ai_pkey(p));
                } else {
                    assert!(a <= 30);
                    inner += (a < 2) as u32;
                }
            }
        }
    }
    assert!(inner > 20, "внутренних провинций: {inner}");
}

/// Не больше четырёх армий вторжения на врага (`x:70ffd0`), лагерь держится минуту (`x:705390`).
#[test]
fn four_armies_per_enemy_and_a_minute_in_camp() {
    let (mut camps, mut invading) = (0, 0);
    for seed in 3..6 {
        let mut w = live(Period::High, seed, Difficulty::Normal);
        w.player = None;
        let mut since = std::collections::BTreeMap::new();
        for _ in 0..12 * 40 {
            w.advance(t(), 5000);
            for kd in &w.ai.kingdoms {
                let mut per = std::collections::BTreeMap::new();
                for (_, m) in &kd.missions {
                    if let Mission::Invade { enemy, .. } = m {
                        *per.entry(*enemy).or_insert(0) += 1;
                    }
                }
                for n in per.values() {
                    invading = invading.max(*n);
                }
            }
            let now = w.armies.time_ms;
            for a in w.armies.armies.values() {
                if let super::army::ArmyState::Camping { since_ms } = a.state {
                    since.insert(a.id, since_ms);
                } else if a.state == super::army::ArmyState::Idle && !a.is_marching() {
                    // минута вышла, дела пока нет
                } else if let Some(s) = since.remove(&a.id)
                    && a.is_marching()
                    && let Some(super::army::Target::Province(_)) = a.target
                {
                    // в провинцию по своей воле уходят только с лагеря, простоявшего минуту
                    assert!(now >= s + super::ai_military::AI_CAMP_MS, "{}", a.id);
                    camps += 1;
                }
            }
        }
    }
    assert!(camps >= 3 && invading > 1, "{camps} {invading}");
}

/// Рост войск мира — в той же раскладке, что снимки живой игры (`docs/calibration/q38/`): гарнизоны и
/// полевые армии по числу отрядов, пакты и торговля.
#[test]
#[ignore = "замер, не проверка"]
fn army_growth() {
    let hist = |v: Vec<usize>| {
        let mut m = std::collections::BTreeMap::new();
        v.into_iter().for_each(|n| *m.entry(n).or_insert(0) += 1);
        format!("{m:?}")
    };
    for seed in 1..=3 {
        let mut w = live(Period::High, seed, Difficulty::Normal);
        w.player = w.kingdoms.iter().position(|k| k.key == "England");
        for m in 0..=20 {
            if ![0, 1, 2, 3, 5, 8, 10, 15, 20].contains(&m) {
                run_min(&mut w, 1);
                continue;
            }
            if m > 0 {
                run_min(&mut w, 1);
            }
            let v = w.ai_view(t());
            let mean = |v: &[i64]| v.iter().sum::<i64>() / v.len().max(1) as i64;
            let field: Vec<i64> = v.field.concat().iter().map(|x| x.1).collect();
            let armies = || w.armies.armies.values().filter(|a| a.owner.is_some());
            eprintln!(
                "{seed} {m:>2} мин: гарнизоны {} {} | в поле {} по {} {} | пактов {}, торговли {}, войн {}",
                mean(&v.garrison[1..]),
                hist(w.armies.garrisons.iter().map(|g| g.squads.len()).collect()),
                armies().count(),
                mean(&field),
                hist(armies().map(|a| a.squads.len() + 1).collect()),
                w.diplomacy.relations.pacts().count(),
                w.trade_agreements.len(),
                w.wars.len(),
            );
            let mut kinds = std::collections::BTreeMap::new();
            for s in armies().flat_map(|a| &a.squads) {
                *kinds.entry(t().army.def(s.unit).id.as_str()).or_insert(0) += 1;
            }
            let ai = || w.kingdoms.iter().filter(|k| !k.provinces.is_empty());
            let gold: Vec<i64> = ai().map(|k| k.treasury.gold).collect();
            let marshals: usize = ai().map(|k| k.court.paid_count(Profession::Marshal)).sum();
            eprintln!(
                "{seed} {m:>2} мин: казна {}, маршалов {marshals}, отряды {kinds:?}",
                mean(&gold)
            );
            let militia = t().army.unit("militia");
            let of =
                |v: &[super::army::Squad]| v.iter().filter(|s| Some(s.unit) == militia).count();
            let held = w.provinces.iter().filter(|p| p.owner.is_some());
            let pop: Vec<i64> = held.map(|p| p.town.population()).collect();
            eprintln!(
                "{seed} {m:>2} мин: крестьян в армиях {}, в гарнизонах {}, жителей {:.2}",
                armies().map(|a| of(&a.squads)).sum::<usize>(),
                (w.armies.garrisons.iter())
                    .map(|g| of(&g.squads))
                    .sum::<usize>(),
                pop.iter().sum::<i64>() as f64 / pop.len() as f64,
            );
        }
    }
}

/// Замер Q40: где стоят армии держав (кроме игрока) — в той же раскладке, что записи живой игры
/// (`docs/calibration/q40/`): всего, дома и на чужой земле из 8 отрядов и больше, крестьян и солдат в них.
#[test]
#[ignore = "замер, не проверка"]
fn army_places() {
    let seeds = std::env::var("KOH_SEEDS").map_or(5, |x| x.parse().unwrap());
    let militia = t().army.unit("militia");
    for seed in 1..=seeds {
        let mut w = live(Period::High, seed, Difficulty::Normal);
        w.player = w.kingdoms.iter().position(|k| k.key == "England");
        let mut line = format!("{seed}:");
        for m in 1..=80 {
            run_min(&mut w, 1);
            if m % 5 != 0 {
                continue;
            }
            // дома, дома большие, за границей, за границей большие, в море; миссий: набор, вторжение, оборона
            let (mut n, mut common, mut soldiers) = ([0; 8], 0, 0);
            let mut hist = std::collections::BTreeMap::new();
            for a in w.armies.armies.values() {
                let Some(k) = a.owner.filter(|_| a.owner != w.player) else {
                    continue;
                };
                let low = a.squads.iter().filter(|s| Some(s.unit) == militia).count();
                common += low;
                soldiers += a.squads.len() + a.engines.len() - low;
                *hist.entry(a.squads.len() + a.engines.len()).or_insert(0) += 1;
                let big = (a.squads.len() >= 8) as usize;
                n[match w.province(a.province).and_then(|p| p.owner) {
                    _ if a.at_sea => 4,
                    Some(o) if o == k => big,
                    _ => 2 + big,
                }] += 1;
                n[match w.ai.mission(k, a.id) {
                    Some(Mission::Invade { .. }) => 6,
                    Some(Mission::Recruit | Mission::Recall) | None => 5,
                    _ => 7,
                }] += 1;
            }
            line += &format!(
                "\n  {m:2}′ {n:?} крестьян {common}, солдат {soldiers} {hist:?}, взято {}, войн {}",
                w.sieges.taken.len(),
                w.wars.len()
            );
        }
        let s = &w.ai.stats;
        eprintln!("{line} приказов: на армию {}, осад {}, грабежей {}, боёв {}", s.attacks, s.sieges, s.plunders, s.fights);
    }
}

/// Замер Q40: чем кончаются осады и штурмы ИИ, сколько длятся, и чем заняты большие армии на земле врага.
#[test]
#[ignore = "замер, не проверка"]
fn siege_ends() {
    use super::army::{ArmyState, BattleKind};
    let seeds = std::env::var("KOH_SEEDS").map_or(5, |x| x.parse().unwrap());
    let mut ends: std::collections::BTreeMap<String, Vec<u64>> = Default::default();
    let mut doing: std::collections::BTreeMap<String, usize> = Default::default();
    for seed in 1..=seeds {
        let mut w = live(Period::High, seed, Difficulty::Normal);
        w.player = w.kingdoms.iter().position(|k| k.key == "England");
        let mut open = std::collections::BTreeMap::new();
        for s in 0..80 * 60 {
            w.advance(t(), 1000);
            let now = w.armies.time_ms;
            for (id, b) in &w.armies.battles {
                let d = w.province(b.province).unwrap();
                let food = d.town.food;
                let guard = w.armies.garrison(b.province).map_or(0, |g| g.squads.len());
                let x = open.entry(*id).or_insert((
                    b.kind,
                    now,
                    b.province,
                    d.owner,
                    food,
                    guard,
                    b.attacker_kingdom,
                    b.kind,
                ));
                x.7 = b.kind;
            }
            let gone: Vec<_> = open
                .keys()
                .copied()
                .filter(|x| !w.armies.battles.contains_key(x))
                .collect();
            for id in gone {
                let (kind, since, p, owner, food, guard, att, last) = open.remove(&id).unwrap();
                let took = w.province(p).unwrap().owner != owner;
                let castle = matches!(kind, BattleKind::Siege | BattleKind::TownAssault);
                let key = format!(
                    "{kind:?}→{last:?} {} {}",
                    if took { "взят" } else { "нет" },
                    if att.is_none() {
                        "мятеж"
                    } else {
                        "держава"
                    }
                );
                ends.entry(key).or_default().push((now - since) / 1000);
                if castle && seed == 1 {
                    eprintln!(
                        "{seed} {:>5.1}′ {kind:?}→{last:?} провинция {p} еда {food} гарнизон {guard} взят {took} за {} с",
                        since as f64 / 60000.,
                        (now - since) / 1000
                    );
                }
            }
            if s % 60 == 0 {
                for a in w.armies.armies.values() {
                    let Some(k) = a
                        .owner
                        .filter(|_| a.owner != w.player && a.squads.len() >= 8 && !a.at_sea)
                    else {
                        continue;
                    };
                    let o = w.province(a.province).and_then(|p| p.owner);
                    if o == Some(k) {
                        continue;
                    }
                    let what = match a.state {
                        ArmyState::Camping { .. } => "лагерь".into(),
                        ArmyState::Fortified { .. } => "укреплён".into(),
                        ArmyState::Marching => format!("идёт {:x}", w.order_code(a)),
                        _ => match a.in_battle().and_then(|b| w.armies.battles.get(&b)) {
                            Some(b) => format!("бой {:?}", b.kind),
                            None => format!("стоит {:x}", w.order_code(a)),
                        },
                    };
                    *doing.entry(what).or_insert(0) += 1;
                }
            }
        }
    }
    for (k, v) in &mut ends {
        v.sort_unstable();
        eprintln!(
            "{k}: {:.1} за партию, секунд: медиана {}, {}…{}",
            v.len() as f64 / seeds as f64,
            v[v.len() / 2],
            v[0],
            v[v.len() - 1]
        );
    }
    for (k, n) in doing {
        eprintln!("{k}: {:.2} армии", n as f64 / 80. / seeds as f64);
    }
}

/// Замер Q40: чем заняты армии вторжения на земле своего врага — для сверки с записью приказов живой игры
/// (`tools/mem/orders.ps1`, `tools/mem/orders.py`): время в каждом приказе, переходы, бои по видам. `KOH_MIN` — длина партии.
#[test]
#[ignore = "замер, не проверка"]
fn invader_orders() {
    use super::army::ArmyState;
    use std::collections::BTreeMap;
    /// Зерно, миссия, начало, конец, отрядов, бойцов в начале и в конце.
    type Run = (u64, i32, u64, u64, usize, u32, u32);
    let env = |k: &str, d: u64| std::env::var(k).map_or(d, |x| x.parse().unwrap());
    let (seeds, mins) = (env("KOH_SEEDS", 5), env("KOH_MIN", 37));
    let (mut time, mut turns): (BTreeMap<String, u64>, BTreeMap<_, u64>) = Default::default();
    let mut fights: BTreeMap<String, Vec<u64>> = Default::default();
    let mut squads = Vec::new();
    // время армий по миссии и земле: [всего, по занятиям]
    let mut lands: BTreeMap<String, BTreeMap<String, u64>> = Default::default();
    // миссии и следующая (0 — погибла)
    let mut runs = BTreeMap::new();
    let mut done = Vec::new();
    for seed in 1..=seeds {
        let mut w = live(Period::High, seed, Difficulty::Normal);
        w.player = w.kingdoms.iter().position(|k| k.key == "England");
        let (mut open, mut was) = (BTreeMap::new(), BTreeMap::new());
        for _ in 0..mins * 20 {
            w.advance(t(), 3000);
            let now = w.armies.time_ms;
            for (id, b) in &w.armies.battles {
                open.entry(*id).or_insert((b.kind, now, now)).2 = now;
            }
            for a in w.armies.armies.values() {
                let Some(k) = a.owner.filter(|_| a.owner != w.player) else {
                    continue;
                };
                let owner = w.province(a.province).and_then(|p| p.owner);
                let inv = !a.at_sea
                    && matches!(w.ai.mission(k, a.id), Some(Mission::Invade { enemy, .. }) if owner == Some(enemy));
                let what = match a.state {
                    ArmyState::Camping { .. } => "лагерь".into(),
                    ArmyState::Fortified { .. } => "укреплён".into(),
                    ArmyState::Marching if a.is_fleeing() => "бежит".into(),
                    ArmyState::Marching => format!("{:x}", w.order_code(a)),
                    _ => match a.in_battle().and_then(|b| w.armies.battles.get(&b)) {
                        Some(b) => format!("бой {:?}", b.kind),
                        None => "стоит".into(),
                    },
                };
                let mission = w.ai.mission(k, a.id);
                let land = match owner {
                    _ if a.at_sea => "море",
                    Some(o) if o == k => "своя",
                    _ if inv => "цель",
                    _ => "чужая",
                };
                let m = match mission {
                    Some(Mission::Invade { .. }) => 2,
                    Some(Mission::Defend(_) | Mission::Rebels(_)) => 5,
                    _ => 1,
                };
                let men = a.squads.iter().map(|s| s.men).sum::<u32>() + a.guard;
                let r = runs
                    .entry(a.id)
                    .or_insert((seed, m, now, now, a.squads.len(), men, men));
                if r.0 != seed || r.1 != m || now > r.3 + 3000 {
                    let next = if r.0 == seed && now <= r.3 + 3000 {
                        m
                    } else {
                        0
                    };
                    done.push((*r, next));
                    *r = (seed, m, now, now, a.squads.len(), men, men);
                }
                (r.3, r.6) = (now, men);
                let act = if a.in_battle().is_some() {
                    "бой".into()
                } else {
                    what.clone()
                };
                *lands
                    .entry(format!("{m} {land}"))
                    .or_default()
                    .entry(act)
                    .or_default() += 1;
                if inv {
                    *time.entry(what.clone()).or_default() += 1;
                    squads.push(a.squads.len());
                }
                if let Some((x, i)) = was.insert(a.id, (what.clone(), inv))
                    && x != what
                    && (inv || i)
                {
                    *turns.entry((x, what)).or_default() += 1;
                }
            }
        }
        for (kind, a, b) in open.into_values() {
            fights
                .entry(format!("{kind:?}"))
                .or_default()
                .push((b - a) / 1000);
        }
    }
    let n = seeds as f64;
    done.extend(runs.into_values().map(|r| (r, 0)));
    for m in [1, 2, 5] {
        let r: Vec<_> = done.iter().filter(|x| x.0.1 == m).collect();
        let q = |f: &dyn Fn(&Run) -> u64| {
            let mut v: Vec<_> = r.iter().map(|x| f(&x.0)).collect();
            v.sort_unstable();
            [1, 3, 5, 7, 9].map(|i| v[v.len() * i / 10])
        };
        let mut next = BTreeMap::new();
        r.iter().for_each(|x| *next.entry(x.1).or_insert(0) += 1);
        eprintln!(
            "миссия {m}: {:.0} раз, длится {:?} с, отрядов {:?}, бойцов {:?} → {:?}, дальше {next:?}",
            r.len() as f64 / n,
            q(&|x| (x.3 - x.2) / 1000),
            q(&|x| x.4 as u64),
            q(&|x| x.5 as u64),
            q(&|x| x.6 as u64)
        );
    }
    for (k, v) in lands {
        let sum: u64 = v.values().sum();
        let mut v: Vec<_> = v.into_iter().map(|(a, x)| (100 * x / sum, a)).collect();
        v.sort_unstable_by(|a, b| b.cmp(a));
        v.retain(|x| x.0 > 0);
        eprintln!(
            "миссия {k}: армий {:.1} {v:?}",
            sum as f64 / (n * mins as f64 * 20.)
        );
    }
    let mut time: Vec<_> = time.into_iter().collect();
    time.sort_by_key(|x| std::cmp::Reverse(x.1));
    for (k, v) in time {
        eprintln!("{k}: {:.1} мин", v as f64 * 3. / 60. / n);
    }
    let mut turns: Vec<_> = turns.into_iter().collect();
    turns.sort_by_key(|x| std::cmp::Reverse(x.1));
    for ((a, b), v) in turns.into_iter().take(30) {
        eprintln!("{:.1} {a} → {b}", v as f64 / n);
    }
    for (k, mut v) in fights {
        v.sort_unstable();
        eprintln!(
            "{k}: {:.1}, медиана {} с",
            v.len() as f64 / n,
            v[v.len() / 2]
        );
    }
    squads.sort_unstable();
    eprintln!(
        "отрядов у вторгшихся: медиана {:?}",
        squads.get(squads.len() / 2)
    );
}

/// Замер Q40: бои за города — оценка сил в начале (`+0xa0`) и сменился ли хозяин; живые записи: 126 штурмов за 182
/// минуты, взято 48; оценка в начале отрицательна в 44 % штурмов.
#[test]
#[ignore = "замер, не проверка"]
fn town_fights() {
    use super::army::{ArmyId, BattleKind, Side};
    use super::battle::{FState, Src};
    let env = |k: &str, d: u64| std::env::var(k).map_or(d, |x| x.parse().unwrap());
    let (seeds, mins) = (env("KOH_SEEDS", 5), env("KOH_MIN", 72));
    // ход штурмов: раз в 3 с оценка и бойцы — штурмующих, гарнизона со стражей, армий в городе
    type Step = (i64, [u32; 3], u32, u32);
    let mut runs: std::collections::BTreeMap<_, Vec<Step>> = Default::default();
    for seed in 1..=seeds {
        let mut w = live(Period::High, seed, Difficulty::Normal);
        w.player = w.kingdoms.iter().position(|k| k.key == "England");
        let mut open = std::collections::BTreeMap::new();
        for _ in 0..mins * 20 {
            w.advance(t(), 3000);
            let now = w.armies.time_ms;
            for (id, b) in &w.armies.battles {
                let est = w.battle_advantage(t(), *id);
                if !open.contains_key(id) && b.kind == BattleKind::TownAssault {
                    let f = |ids: &[ArmyId]| -> Vec<_> {
                        (ids.iter().filter_map(|&x| w.armies.get(x)))
                            .map(|a| {
                                (
                                    a.squads.len(),
                                    a.squads.iter().map(|s| s.men).sum::<u32>() + a.guard,
                                    a.food() / 1000,
                                )
                            })
                            .collect()
                    };
                    let g = w.armies.garrison(b.province);
                    let g = g.map_or((0, 0), |g| {
                        (g.squads.len(), g.squads.iter().map(|s| s.men).sum::<u32>())
                    });
                    let (n, m) = (
                        w.guard_squads(t(), b.province),
                        w.town_guard(t(), b.province),
                    );
                    eprintln!(
                        "штурм {seed} {} {:?} {:?} {} {est} атака {:?} гарнизон {:?} защита {:?} игрок {}",
                        now / 1000,
                        b.attacker_kingdom,
                        b.defender_kingdom,
                        b.province,
                        f(&b.attackers),
                        (g.0 + n, g.1 as i64 + m),
                        f(&b.defenders),
                        (b.defender_kingdom == w.player) as u8
                    );
                }
                if b.kind == BattleKind::TownAssault
                    && let Some(f) = w.combat.fights.get(id)
                {
                    let men = |side: Side, town: bool| -> u32 {
                        (f.fighters.iter())
                            .filter(|x| x.side == side && x.state == FState::Fighting)
                            .filter(|x| {
                                !matches!(x.src, Src::Tower(_)) && x.src.army().is_none() == town
                            })
                            .map(|x| x.men)
                            .sum()
                    };
                    let gone = |at| {
                        (f.fighters.iter())
                            .filter(|x| x.state == at)
                            .map(|x| x.men)
                            .sum::<u32>()
                    };
                    let row = [
                        men(Side::Attacker, false),
                        men(Side::Defender, true),
                        men(Side::Defender, false),
                    ];
                    runs.entry((seed, *id)).or_default().push((
                        est,
                        row,
                        gone(FState::Fled),
                        gone(FState::Surrendered),
                    ));
                }
                let e = open.entry(*id).or_insert((
                    b.kind,
                    now,
                    now,
                    b.province,
                    b.attacker_kingdom,
                    b.defender_kingdom,
                    est,
                    est,
                    false,
                ));
                (e.2, e.7) = (now, est);
            }
            for e in open.values_mut() {
                if now <= e.2 + 9000
                    && w.province(e.3).and_then(|p| p.owner) == e.4
                    && e.4.is_some()
                {
                    e.8 = true;
                }
            }
        }
        for (k, a, b, p, x, y, e0, e1, won) in open.into_values() {
            if !matches!(k, BattleKind::OpenField | BattleKind::Plunder) {
                eprintln!(
                    "бой {seed} {k:?} {} {} {p} {x:?} {y:?} {e0} {e1} {}",
                    a / 1000,
                    b / 1000,
                    won as u8
                );
            }
        }
    }
    for ((seed, _), v) in runs {
        let v: Vec<_> = (v.iter())
            .map(|(e, [a, g, d], x, y)| format!("{e}:{a}/{g}+{d}~{x},{y}"))
            .collect();
        eprintln!("ход {seed} {}", v.join(" "));
    }
}

/// Замер Q40: стража и гарнизоны городов против живой игры.
#[test]
#[ignore = "замер, не проверка"]
fn town_guards() {
    let mut w = live(Period::High, 1, Difficulty::Normal);
    w.player = w.kingdoms.iter().position(|k| k.key == "England");
    for m in 0..=60 {
        if [0, 1, 10, 20, 30, 40, 60].contains(&m) {
            let hist = |f: &dyn Fn(&ProvinceState) -> usize| {
                let mut h = std::collections::BTreeMap::new();
                w.provinces
                    .iter()
                    .for_each(|p| *h.entry(f(p)).or_insert(0) += 1);
                h
            };
            let walls = w
                .provinces
                .iter()
                .filter(|p| w.has_walls(t(), p.id))
                .count();
            let men = |p: &ProvinceState| {
                let g = w.armies.garrison(p.id);
                w.town_guard(t(), p.id)
                    + g.map_or(0, |g| g.squads.iter().map(|s| s.men as i64).sum::<i64>())
            };
            let ai = w.provinces.iter().filter(|p| p.owner != w.player);
            let weak: Vec<_> = (ai.filter(|p| men(p) < 100))
                .map(|p| {
                    let k = p.owner.map(|k| &w.kingdoms[k]);
                    let k = k.map(|k| {
                        (
                            k.key.as_str(),
                            k.provinces.len(),
                            k.treasury.gold,
                            k.balance.total,
                        )
                    });
                    (p.id, men(p), p.town.pop_milli / POP_SCALE, k)
                })
                .collect();
            eprintln!("{m}′ слабых у ИИ {} {weak:?}", weak.len());
            eprintln!(
                "{m}′ стража {:?} гарнизоны {:?} стены {walls}",
                hist(&|p| w.guard_squads(t(), p.id)),
                hist(&|p| w.armies.garrison(p.id).map_or(0, |g| g.squads.len())),
            );
        }
        run_min(&mut w, 1);
    }
}

/// Замер Q40: книги держав ИИ и постройки по времени — против `tools/mem/world.ps1`
/// (`docs/calibration/q40/README.md`).
#[test]
#[ignore = "замер, не проверка"]
fn economy_growth() {
    let seeds = std::env::var("KOH_SEEDS").map_or(5, |x| x.parse().unwrap());
    for seed in 1..=seeds {
        let mut w = live(Period::High, seed, Difficulty::Normal);
        w.player = w.kingdoms.iter().position(|k| k.key == "England");
        for m in 0..=80 {
            if m > 0 {
                run_min(&mut w, 1);
            }
            if ![0, 1, 2, 5, 10, 20, 30, 40, 60, 80].contains(&m) {
                continue;
            }
            let ai = w.kingdoms.iter().enumerate();
            let ai: Vec<_> = ai
                .filter(|(i, k)| Some(*i) != w.player && !k.provinces.is_empty())
                .map(|x| x.1)
                .collect();
            let n = ai.len() as f64;
            let mean =
                |f: &dyn Fn(&KingdomState) -> i64| ai.iter().map(|k| f(k)).sum::<i64>() as f64 / n;
            let mut gold: Vec<_> = ai.iter().map(|k| k.treasury.gold).collect();
            gold.sort_unstable();
            let p = w.provinces.len() as f64;
            let built = w
                .provinces
                .iter()
                .map(|p| p.town.built.len())
                .sum::<usize>() as f64
                / p;
            let pop = w
                .provinces
                .iter()
                .map(|p| p.town.pop_milli / POP_SCALE)
                .sum::<i64>() as f64
                / p;
            eprintln!(
                "{seed} {m:>2}′ держав {n} казна {:.0} (медиана {}) доход {:.1} расход {:.1} население {pop:.0} построек {built:.2}",
                mean(&|k| k.treasury.gold),
                gold[gold.len() / 2],
                mean(&|k| k.balance.income),
                mean(&|k| k.balance.income - k.balance.total),
            );
            type Row<'a> = (&'a str, &'a dyn Fn(&KingdomState) -> i64);
            let book: [Row; 10] = [
                ("налоги", &|k| k.balance.taxes),
                ("города", &|k| k.balance.town_tributes),
                ("торговля", &|k| k.balance.trade),
                ("король", &|k| k.balance.king),
                ("сила", &|k| k.balance.power),
                ("вассалы", &|k| k.balance.vassals),
                ("вера", &|k| k.balance.religion),
                ("жалованье", &|k| k.balance.wages),
                ("дань", &|k| k.balance.tribute_out),
                ("инфляция", &|k| k.balance.inflation),
            ];
            let book: Vec<_> = book
                .iter()
                .map(|(n, f)| format!("{n} {:.1}", mean(f)))
                .collect();
            let mut court = std::collections::BTreeMap::new();
            for k in &ai {
                for x in k.court.knights.values() {
                    *court.entry(format!("{:?}", x.profession)).or_insert(0) += 1;
                }
            }
            eprintln!("       {} | двор {court:?}", book.join(", "));
            let level = w.provinces.iter().map(|p| p.town.level as i64).sum::<i64>() as f64 / p;
            let max = w.provinces.iter().map(|p| p.output.max_pop).sum::<i64>() as f64 / p;
            let full = w
                .provinces
                .iter()
                .filter(|p| p.town.pop_milli / POP_SCALE >= p.output.max_pop)
                .count();
            let bare = w
                .provinces
                .iter()
                .filter(|p| p.town.pop_milli < POP_SCALE)
                .count();
            let guard = w
                .armies
                .garrisons
                .iter()
                .map(|g| g.squads.len())
                .sum::<usize>() as f64
                / p;
            let peas = w
                .armies
                .garrisons
                .iter()
                .flat_map(|g| &g.squads)
                .filter(|s| t().army.def(s.unit).id == "peasant")
                .count() as f64
                / p;
            let building = w
                .provinces
                .iter()
                .filter(|p| p.town.construction.is_some())
                .count();
            eprintln!(
                "       город {level:.2}, предел {max:.1}, полных {full}, без жителей {bare}, гарнизон {guard:.1} (крестьян {peas:.1}), строят {building}"
            );
        }
    }
}

/// Замер Q40: Европа на первой секунде и через 20 минут — держав рядом, войн, торговли, пактов. Живая игра
/// (`docs/calibration/q38/`): по две записи начала на эпоху.
#[test]
#[ignore = "замер, не проверка"]
fn settle_counts() {
    let count = |w: &SimWorld| {
        let (n, v) = (w.kingdoms.len(), w.ai_view(t()));
        let near = (0..n).map(|a| (a + 1..n).filter(|&b| v.near(a, b)).count());
        [
            near.sum(),
            w.wars.len(),
            w.trade_agreements.len(),
            w.diplomacy.relations.pacts().count(),
        ]
    };
    let show = |what: &str, rows: &[[usize; 4]]| {
        for (i, name) in ["рядом", "войн", "торговли", "пактов"].iter().enumerate() {
            let c = || rows.iter().map(|r| r[i]);
            let (lo, hi) = (c().min().unwrap(), c().max().unwrap());
            let mean = c().sum::<usize>() as f64 / rows.len() as f64;
            eprintln!("{what} {name}: {mean:.1} ({lo}…{hi})");
        }
    };
    for period in [Period::Early, Period::High, Period::Late] {
        let rows: Vec<_> = (1..=40)
            .map(|seed| count(&live(period, seed, Difficulty::Normal)))
            .collect();
        show(&format!("{period:?} старт"), &rows);
    }
    let rows: Vec<_> = (1..=20)
        .map(|seed| {
            let mut w = live(Period::High, seed, Difficulty::Normal);
            w.player = w.kingdoms.iter().position(|k| k.key == "England");
            run_min(&mut w, 20);
            count(&w)
        })
        .collect();
    show("High 20 мин", &rows);
}
