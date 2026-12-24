//! Q4: инициализация мира по трём эпохам, первый такт, сохранение и загрузка.

use super::economy::SimConfig;
use super::save::{SAVE_VERSION, SaveError, SaveGame};
use super::tables::{Difficulty, Profession};
use super::tests::{kingdom, t, wd};
use super::world::SimWorld;
use crate::data::world::{PROVINCE_COUNT, Period};

fn start(period: Period, player: &str, seed: u64) -> SimWorld {
    let mut w = SimWorld::new(wd(), t(), period, seed, SimConfig::default());
    w.player = Some(kingdom(&w, player));
    w.refresh(t());
    w
}

#[test]
fn init_three_periods_counts() {
    let t = t();
    // (эпоха, вассалов, государств с землёй)
    for (period, vassals, landed) in [
        (Period::Early, 1, 48),
        (Period::High, 13, 54),
        (Period::Late, 5, 61),
    ] {
        let w = SimWorld::new(wd(), t, period, 0, SimConfig::default());
        assert_eq!(w.provinces.len(), PROVINCE_COUNT);
        // у каждой провинции ровно один владелец, и он же числит её за собой
        for p in &w.provinces {
            let k = p.owner.unwrap_or_else(|| panic!("{} {} без владельца", period.key(), p.key));
            let holders = w
                .kingdoms
                .iter()
                .filter(|kd| kd.provinces.contains(&p.id))
                .count();
            assert_eq!(holders, 1, "{} {}", period.key(), p.key);
            assert!(w.kingdoms[k].provinces.contains(&p.id));
            // стартовый город по devlevel эпохи и шаблону: уровень 1…12
            assert!((1..=12).contains(&p.town.level), "{} уровень {}", p.key, p.town.level);
        }
        assert_eq!(
            w.kingdoms.iter().filter(|k| k.suzerain.is_some()).count(),
            vassals,
            "{}",
            period.key()
        );
        assert_eq!(
            w.kingdoms.iter().filter(|k| !k.provinces.is_empty()).count(),
            landed
        );
        // 1015 сельских зон (zones.ini) — во всех эпохах одни и те же
        let zones: usize = w.provinces.iter().map(|p| p.zones.len()).sum();
        assert_eq!(zones, 1015, "{}", period.key());
        // казна: StartGold 1000, StartFaith 0
        for k in &w.kingdoms {
            assert_eq!((k.treasury.gold, k.treasury.piety), (1000, 0), "{}", k.key);
        }
    }
}

#[test]
fn first_tick_balances_book() {
    // Эталон Q23a (кадр VM): Англия 1000 г., «Экономика» 2★, два маршала — доход 66, сальдо 36
    // (2 + 21 + 12 + 16 + вера 15). Ядро на стартовом мире даёт 49 / 19: налоги 1, города 20, дань
    // вассалов 1 (против 12 — калибровка дани Q23d), вера 11. Здесь — то, что от старта зависит:
    // первый такт проходит, казна меняется ровно на сальдо, король/жалованье/вера как в эталоне.
    let t = t();
    let mut w = start(Period::High, "England", 0);
    let e = kingdom(&w, "England");
    w.kingdoms[e].king_economy = 2;
    w.kingdoms[e].treasury.gold = 10_000;
    // первый маршал у державы есть с начала (Q40)
    w.hire(t, e, Profession::Marshal, 0).unwrap();
    w.kingdoms[e].treasury.gold = 1000;
    w.refresh(t);
    let gold0 = w.kingdoms[e].treasury.gold;
    let book = w.kingdoms[e].balance;
    assert_eq!(book.total, book.income - book.expenses() - book.inflation);
    w.run_ticks(t, 1);
    assert_eq!(w.ticks_done, 1);
    // первый такт: казна изменилась ровно на сальдо книги
    assert_eq!(w.kingdoms[e].treasury.gold, gold0 + book.total);
    assert_eq!(w.kingdoms[e].balance, book, "книга после такта та же (ничего не менялось)");
    // эталон Q23a: король 16, жалованье 30, вера +30 %
    assert_eq!((book.king, book.wages, book.religion_pct), (16, 30, 30));
}

#[test]
fn save_round_trip_equals_and_continues_identically() {
    let t = t();
    let mut w = start(Period::Late, "Aragon", 7);
    w.config.difficulty = Difficulty::Hard;
    let a = kingdom(&w, "Aragon");
    w.kingdoms[a].treasury.gold = 5000;
    w.hire(t, a, Profession::Merchant, 0).unwrap();
    w.run_ticks(t, 25);
    let _ = w.take_events();
    let save = SaveGame::capture(&w, "тест", true);
    assert_eq!(save.meta.version, SAVE_VERSION);
    assert_eq!(save.meta.player_key.as_deref(), Some("Aragon"));
    assert_eq!(save.meta.period, Period::Late);
    assert_eq!(save.meta.ticks, 25);
    assert!(save.meta.battle_pause);
    let json = save.to_json();
    let back = SaveGame::from_json(&json).expect("загрузка");
    assert_eq!(back, save);
    assert_eq!(back.world, w, "мир после загрузки равен сохранённому");
    // и дальше живёт так же: ещё 40 тактов на обоих
    let mut loaded = back.world;
    w.run_ticks(t, 40);
    loaded.run_ticks(t, 40);
    let _ = (w.take_events(), loaded.take_events());
    assert_eq!(loaded, w);
    // семьи культур снова указывают на константы таблиц (а не на копии строк)
    let c = w.provinces.iter().find_map(|p| p.culture).unwrap();
    let lc = loaded.provinces.iter().find_map(|p| p.culture).unwrap();
    assert!(std::ptr::eq(c, lc));
}

#[test]
fn save_rejects_other_version_and_wrong_player() {
    let w = start(Period::Early, "England", 0);
    let mut save = SaveGame::capture(&w, "x", false);
    save.meta.version = SAVE_VERSION + 1;
    assert!(matches!(
        SaveGame::from_json(&save.to_json()),
        Err(SaveError::Version(_))
    ));
    let mut save = SaveGame::capture(&w, "x", false);
    save.meta.player_key = Some("France".into());
    assert!(matches!(
        SaveGame::from_json(&save.to_json()),
        Err(SaveError::Player(_))
    ));
    assert!(matches!(
        SaveGame::from_json("{"),
        Err(SaveError::Json(_))
    ));
}
