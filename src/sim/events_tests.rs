//! Тесты событий Q20: таблица `questinfo.ini` (13 по имени), 16 воссоединений по эпохам и условиям,
//! формула ставки «база + % от золота и дохода за 2 мин», эффекты выборов, тексты свитков, журнал,
//! save/load и детерминизм планировщика. Headless: таблицы и мир — с диска.

use std::sync::OnceLock;

use crate::data::declension::Declension;
use crate::data::world::Period;

use super::economy::SimConfig;
use super::events::{
    ActiveEvent, CHECK_PERIOD_MS, ChoiceResult, EventEngine, EventError, EventKind, EventTables,
    INCOME_TICKS, JournalWhat, Outcome, Phase, stake,
};
use super::events_text::{EventTexts, IconKind, TextCtx, parse_markup, strip_markup};
use super::knights::{KnightSources, KnightTables};
use super::tables::{Faith, ReligionState};
use super::tests::{kingdom, read, t, wd};
use super::world::SimWorld;

fn et() -> &'static EventTables {
    static E: OnceLock<EventTables> = OnceLock::new();
    E.get_or_init(|| {
        EventTables::from_json(&read("web/assets/data/events.json"), t()).expect("events.json")
    })
}

fn texts() -> &'static EventTexts {
    static X: OnceLock<EventTexts> = OnceLock::new();
    X.get_or_init(|| EventTexts::from_json(&read("web/assets/data/events.json")).expect("texts"))
}

fn decl() -> &'static Declension {
    static D: OnceLock<Declension> = OnceLock::new();
    D.get_or_init(|| {
        Declension::from_json(&read("web/assets/data/declension.json")).expect("declension")
    })
}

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

fn world(period: Period, seed: u64, player: Option<&str>) -> SimWorld {
    let mut w = SimWorld::new(wd(), t(), period, seed, SimConfig::default());
    w.init_courts(kt(), wd());
    w.player = player.map(|p| kingdom(&w, p));
    w
}

fn ctx<'a>(e: &'a EventEngine, w: &'a SimWorld) -> TextCtx<'a> {
    TextCtx {
        t: t(),
        et: et(),
        texts: texts(),
        decl: decl(),
        kt: Some(kt()),
        engine: e,
        w,
    }
}

/// Один такт мира и догоняющий шаг событий.
fn step(e: &mut EventEngine, w: &mut SimWorld) -> usize {
    w.run_ticks(t(), 1);
    let n = e.update(t(), et(), w);
    e.name_knights(kt(), w);
    n
}

fn run_for(e: &mut EventEngine, w: &mut SimWorld, ms: u64) {
    let end = w.clock.game_ms + ms;
    while w.clock.game_ms < end {
        step(e, w);
    }
}

/// Поставить событие игроку вручную (для проверки выбора).
fn offer(e: &mut EventEngine, mut ev: ActiveEvent, w: &SimWorld) -> u32 {
    ev.id = e.alloc_id();
    ev.started_ms = w.clock.game_ms;
    ev.deadline_ms = w.clock.game_ms + et().quest(ev.kind).init_ms;
    e.active.push(ev);
    e.next_id - 1
}

fn set_faith(w: &mut SimWorld, k: usize, f: Faith) {
    w.kingdoms[k].religion = match f {
        Faith::Catholic => ReligionState::Catholic,
        Faith::Orthodox => ReligionState::OrthodoxIndependent,
        Faith::Muslim => ReligionState::Muslim,
        Faith::Pagan => ReligionState::Pagan,
    };
}

fn give_all(w: &mut SimWorld, from: usize, to: usize) {
    for id in w.kingdoms[from].provinces.clone() {
        let _ = w.conquer(t(), id, to);
    }
}

// ---------------------------------------------------------------------------------------------
// questinfo.ini
// ---------------------------------------------------------------------------------------------

/// `Defs/Quests/questinfo.ini` 1.05: (класс, ‰, spawn мин, first мин, init мин, running мин,
/// gold база, gold %, piety база, piety %). Пропущенные ключи — умолчания из шапки файла.
type QuestRow = (&'static str, i64, u64, u64, u64, u64, i64, i64, i64, i64);
const QUESTINFO: [QuestRow; 13] = [
    ("CQEPlague", 1, 8, 8, 3, 15, 100, 10, 1000, 80),
    ("CQEMarriage", 1, 8, 60, 3, 15, 100, 20, 1000, 80),
    ("CQELosingWar", 20, 45, 45, 3, 15, 1000, 50, 1000, 80),
    ("CQGetRealm", 20, 30, 30, 3, 15, 500, 20, 1000, 80),
    ("CQExiledKnight", 20, 30, 30, 3, 10, 1000, 50, 1000, 80),
    ("CQEDowry", 20, 20, 20, 3, 15, 200, 20, 100, 20),
    ("CQKillKing", 20, 30, 30, 1, 7, 300, 20, 1000, 80),
    ("CQEMinorityPay", 20, 10, 10, 3, 15, 100, 40, 1000, 80),
    ("CQERevolt", 20, 10, 10, 3, 15, 200, 50, 100, 10),
    ("CQGrail", 20, 45, 45, 3, 15, 1000, 50, 200, 30),
    ("CQReligionWar", 20, 40, 40, 2, 12, 800, 20, 1000, 80),
    ("CQFamine", 20, 30, 30, 1, 10, 8000, 0, 500, 20),
    ("CQEStopTrade", 20, 15, 15, 3, 15, 1000, 50, 1000, 80),
];

#[test]
fn questinfo_13_by_name() {
    let et = et();
    assert_eq!(et.quests.len(), 15, "15 секций questinfo.ini");
    for (i, &(class, prob, spawn, first, init, run, gb, gp, pb, pp)) in QUESTINFO.iter().enumerate()
    {
        let kind = EventKind::from_class(class).unwrap_or_else(|| panic!("{class}"));
        assert_eq!(kind, EventKind::QUESTS[i], "{class}: порядок типов");
        assert_eq!(kind.class(), class);
        let q = et.quest(kind);
        let got = (
            q.probability,
            q.spawn_ms / 60_000,
            q.first_ms / 60_000,
            q.init_ms / 60_000,
            q.running_ms / 60_000,
            q.gold_base,
            q.gold_percent,
            q.piety_base,
            q.piety_percent,
        );
        assert_eq!(
            got,
            (prob, spawn, first, init, run, gb, gp, pb, pp),
            "{class}"
        );
        assert_eq!(q.check_ms, 1, "{class}: check_time = 1 мс");
    }
    // воссоединение — единственное, что 1.05 запускает сам: 1000 ‰, без пауз
    let u = et.quest(EventKind::UniteRegion);
    assert_eq!((u.probability, u.spawn_ms, u.first_ms), (1000, 0, 0));
    // задания и события
    let quests: Vec<&str> = EventKind::QUESTS
        .iter()
        .filter(|k| k.is_quest())
        .map(|k| k.key())
        .collect();
    assert_eq!(
        quests,
        [
            "getrealm",
            "exiledknight",
            "killking",
            "grail",
            "religionwar",
            "famine"
        ]
    );
}

/// Сверка с самим `questinfo.ini`, если игра распакована (`extracted/full`).
#[test]
fn questinfo_matches_raw_ini() {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("extracted/full/Defs/Quests/questinfo.ini");
    let Ok(raw) = std::fs::read(&p) else {
        eprintln!("нет {}: сверка пропущена", p.display());
        return;
    };
    let raw = String::from_utf8_lossy(&raw);
    let mut section = String::new();
    let mut checked = 0;
    for line in raw.lines() {
        let line = line.split(';').next().unwrap_or("").trim();
        if let Some(s) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            section = s.to_owned();
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let (k, v) = (k.trim(), v.trim());
        let Ok(v) = v.parse::<i64>() else { continue };
        let Some(kind) = EventKind::from_class(&section) else {
            continue;
        };
        let q = et().quest(kind);
        let got = match k {
            "probability" => q.probability,
            "check_time" => q.check_ms as i64,
            "spawn_time" => (q.spawn_ms / 60_000) as i64,
            "init_time" => (q.init_ms / 60_000) as i64,
            "running_time" => (q.running_ms / 60_000) as i64,
            // 0 — «как spawn_time»
            "first_time" if v == 0 => continue,
            "first_time" => (q.first_ms / 60_000) as i64,
            "gold_base" => q.gold_base,
            "gold_percent" => q.gold_percent,
            "piety_base" => q.piety_base,
            "piety_percent" => q.piety_percent,
            _ => continue,
        };
        assert_eq!(got, v, "{section}.{k}");
        checked += 1;
    }
    assert!(checked >= 60, "сверено {checked} ключей");
}

#[test]
fn stake_is_base_plus_percent_of_gold_and_two_minutes_income() {
    // floor((% × (запас + 15 × доход) / 100 + база) / 100) × 100
    assert_eq!(INCOME_TICKS, 15);
    assert_eq!(stake(10, 100, 5000, 100), 700); // 10 % × 6500 = 650 + 100 = 750 → 700
    assert_eq!(stake(50, 1000, 3000, 40), 2800); // 50 % × 3600 = 1800 + 1000
    // доход < 1 не учитывается
    assert_eq!(stake(40, 100, 2000, -30), 900);
    assert_eq!(stake(0, 8000, 99_999, 999), 8000);
    // Грааль: набожность 200 + 30 %
    let g = et().quest(EventKind::Grail);
    assert_eq!(g.piety_for(500, 4), 300); // 30 % × 560 = 168 + 200 = 368 → 300
    assert_eq!(g.piety_for(0, 0), 200);
    assert_eq!(g.piety_for(1000, 10), 500); // 30 % × 1150 = 345 + 200 = 545 → 500
    // Чума: 100 + 10 % золота
    let p = et().quest(EventKind::Plague);
    assert_eq!(p.gold_for(10_000, 100), 1200); // 10 % × 11500 = 1150 + 100 = 1250 → 1200
}

// ---------------------------------------------------------------------------------------------
// воссоединения
// ---------------------------------------------------------------------------------------------

#[test]
fn unite_16_by_period() {
    let et = et();
    assert_eq!(et.unite.len(), 16);
    let want: [(&str, &[&str]); 16] = [
        ("almohads", &["800"]),
        ("aragon", &["800"]),
        ("bulgaria", &["800", "1000", "1200"]),
        ("burgundy", &["800"]),
        ("byzantia", &["1000"]),
        ("england", &["800"]),
        ("france", &["1200"]),
        ("germany", &["1200"]),
        ("golden horde", &["800"]),
        ("ireland", &["800", "1200"]),
        ("italy", &["1200"]),
        ("ottomans", &["1000"]),
        ("russia", &["800", "1000", "1200"]),
        ("scotland", &["800"]),
        ("serbia", &["800"]),
        ("spain", &["1000", "1200"]),
    ];
    for (key, periods) in want {
        let d = et
            .unite
            .iter()
            .find(|u| u.key == key)
            .unwrap_or_else(|| panic!("unite_{key}"));
        let mut got: Vec<&str> = d.periods.iter().map(|p| p.key()).collect();
        got.sort_by_key(|k| k.parse::<u32>().unwrap());
        assert_eq!(got, periods, "unite_{key}: periods");
    }
    let sc = et.unite.iter().find(|u| u.key == "scotland").unwrap();
    assert_eq!(sc.rename.as_deref(), Some("Scotland"));
    assert_eq!(sc.add_gold, 5000);
    assert_eq!(sc.has_realms, ["Highlands", "Strathclyde"]);
    let ru = et.unite.iter().find(|u| u.key == "russia").unwrap();
    assert_eq!(ru.add_gold, 20_000);
    assert_eq!(ru.religion, [Faith::Orthodox]);
}

/// Каждое воссоединение срабатывает, когда условия выполнены, и только в своей эпохе.
#[test]
fn unite_conditions_all_16() {
    let et = et();
    let mut ready = Vec::new();
    for def in &et.unite {
        let mut hit = None;
        for pk in &def.periods {
            let period = *pk;
            let mut w = world(period, 7, None);
            let e = EventEngine::new(et, &w, Some(wd()));
            let Some(k) = def.calc_for.iter().find_map(|n| {
                e.find_kingdom(&w, n)
                    .filter(|&k| !w.kingdoms[k].provinces.is_empty())
            }) else {
                continue;
            };
            // до: условия ещё не выполнены (кроме уже готовых на старте)
            for r in &def.has_realms {
                if let Some(id) = w.province_by_key(r).map(|p| p.id)
                    && w.province(id).unwrap().owner != Some(k)
                {
                    let _ = w.conquer(t(), id, k);
                }
            }
            for n in &def.kingdoms_not_exist {
                if let Some(j) = e.find_kingdom(&w, n)
                    && j != k
                {
                    give_all(&mut w, j, k);
                }
            }
            if !def.religion.is_empty() && !def.religion.contains(&w.kingdoms[k].religion.faith()) {
                set_faith(&mut w, k, def.religion[0]);
            }
            w.refresh(t());
            let ok = e.unite_ready(def, &w, k);
            // чужая эпоха — не срабатывает
            if let Some(other) = [Period::Early, Period::High, Period::Late]
                .into_iter()
                .find(|p| !def.periods.contains(p))
            {
                let mut w2 = w.clone();
                w2.period = other;
                assert!(
                    !e.unite_ready(def, &w2, k),
                    "unite_{}: не в эпоху {other:?}",
                    def.key
                );
            }
            hit = Some(ok);
            if ok {
                assert!(
                    e.unite_candidates(et, &w, 0)
                        .iter()
                        .any(|&(u, kk)| et.unite[u].key == def.key && kk == k),
                    "unite_{}: в кандидатах",
                    def.key
                );
                break;
            }
        }
        ready.push((def.key.clone(), hit));
    }
    for (key, hit) in &ready {
        if key == "spain" {
            // `Saragossa` в has_realms нет на карте (`Saragosa`): `UNITE_UNKNOWN_REALM`
            assert_eq!(
                *hit,
                Some(false),
                "unite_spain не выполнимо, как и в данных"
            );
        } else {
            assert_eq!(*hit, Some(true), "unite_{key}: {ready:?}");
        }
    }
}

/// Кампания за Хайленд (Тёмные века): собрали Стратклайд, Лотиана нет — свиток, согласие, новое имя.
#[test]
fn unite_scotland_player_campaign() {
    let mut w = world(Period::Early, 3, Some("Highlands"));
    let p = w.player.unwrap();
    let mut e = EventEngine::new(et(), &w, Some(wd()));
    run_for(&mut e, &mut w, 60_000);
    assert!(
        !e.active.iter().any(|x| x.kind == EventKind::UniteRegion),
        "на старте условий нет"
    );
    let strath = w.province_by_key("Strathclyde").unwrap().id;
    if w.province(strath).unwrap().owner != Some(p) {
        w.conquer(t(), strath, p).unwrap();
    }
    let lothian = kingdom(&w, "Lothian");
    give_all(&mut w, lothian, p);
    w.refresh(t());
    // планировщик проверяет раз в 5 с, воссоединение — 1000 ‰
    run_for(&mut e, &mut w, 2 * CHECK_PERIOD_MS);
    let ev = e
        .active
        .iter()
        .find(|x| x.kind == EventKind::UniteRegion && x.kingdom == p)
        .cloned()
        .expect("свиток воссоединения");
    assert_eq!(ev.phase, Phase::Offer);
    let sc = ctx(&e, &w).scroll(&ev);
    assert_eq!(sc.title, "Воссоединение Шотландии");
    assert!(sc.body.contains("Шотландии"), "{}", sc.body);
    assert!(
        sc.buttons[0]
            .text
            .contains("Хайленд будет носить название Шотландия"),
        "{}",
        sc.buttons[0].text
    );
    assert!(
        sc.buttons[0].desc.contains("+5000"),
        "{}",
        sc.buttons[0].desc
    );
    assert_eq!(
        sc.illustration.as_deref(),
        Some("ui/events/ill_biggest_kingom.png")
    );
    let gold = w.kingdoms[p].treasury.gold;
    assert_eq!(
        e.choose(t(), et(), &mut w, ev.id, 0),
        Ok(ChoiceResult::Done)
    );
    assert_eq!(w.kingdoms[p].treasury.gold, gold + 5000);
    assert_eq!(e.display_key(&w, p), "Scotland");
    assert!(e.unite_done.contains("scotland"));
    assert!(e.journal.iter().any(|j| j.what == JournalWhat::United));
    let lines = ctx(&e, &w).journal_text();
    assert!(
        lines
            .iter()
            .any(|l| l.contains("ВОССОЕДИНЕНИЕ: Хайленд отныне носит название Шотландия")),
        "{lines:#?}"
    );
    // один раз за партию
    run_for(&mut e, &mut w, 60_000);
    assert!(
        !e.active
            .iter()
            .any(|x| x.kind == EventKind::UniteRegion && x.phase == Phase::Offer)
    );
}

/// Условия ушли, пока свиток ждал ответа: «принять» недоступно, а свиток остаётся (раньше ядро вынимало
/// событие до проверки — оно пропадало без записи в журнале).
#[test]
fn unite_refused_when_conditions_lost_keeps_scroll() {
    let mut w = world(Period::Early, 3, Some("Highlands"));
    let p = w.player.unwrap();
    let mut e = EventEngine::new(et(), &w, Some(wd()));
    let strath = w.province_by_key("Strathclyde").unwrap().id;
    if w.province(strath).unwrap().owner != Some(p) {
        w.conquer(t(), strath, p).unwrap();
    }
    let lothian = kingdom(&w, "Lothian");
    give_all(&mut w, lothian, p);
    w.refresh(t());
    run_for(&mut e, &mut w, 2 * CHECK_PERIOD_MS);
    let ev = e
        .active
        .iter()
        .find(|x| x.kind == EventKind::UniteRegion && x.kingdom == p)
        .cloned()
        .expect("свиток воссоединения");
    // Стратклайд уходит к другой державе
    let other = (0..w.kingdoms.len())
        .find(|&k| k != p && !w.kingdoms[k].provinces.is_empty())
        .unwrap();
    w.conquer(t(), strath, other).unwrap();
    w.refresh(t());
    assert_eq!(
        e.button_disabled(t(), et(), &w, &ev, 0),
        Some("условия воссоединения больше не выполнены")
    );
    assert!(matches!(
        e.choose(t(), et(), &mut w, ev.id, 0),
        Err(EventError::Disabled(_))
    ));
    assert!(e.get(ev.id).is_some(), "свиток остался");
    assert_eq!(e.display_key(&w, p), "Highlands");
    // отказ проходит всегда
    assert_eq!(
        e.choose(t(), et(), &mut w, ev.id, 1),
        Ok(ChoiceResult::Done)
    );
    assert!(e.get(ev.id).is_none());
}

/// ИИ соглашается сам: Новгород собирает Русь (Тёмные века), игрок — Англия получает «состоялось».
#[test]
fn unite_russia_ai_and_info_scroll() {
    let mut w = world(Period::Early, 5, Some("England"));
    let p = w.player.unwrap();
    let def = et().unite.iter().find(|u| u.key == "russia").unwrap();
    let mut e = EventEngine::new(et(), &w, Some(wd()));
    let k = def
        .calc_for
        .iter()
        .find_map(|n| {
            e.find_kingdom(&w, n)
                .filter(|&k| !w.kingdoms[k].provinces.is_empty())
        })
        .expect("держава Руси в 800");
    for r in &def.has_realms {
        let id = w.province_by_key(r).unwrap().id;
        if w.province(id).unwrap().owner != Some(k) {
            w.conquer(t(), id, k).unwrap();
        }
    }
    set_faith(&mut w, k, Faith::Orthodox);
    w.refresh(t());
    // награду ИИ тут же тратит на Силу и стройки
    w.diplomacy.ai_paused = true;
    let gold = w.kingdoms[k].treasury.gold;
    run_for(&mut e, &mut w, 2 * CHECK_PERIOD_MS);
    assert_eq!(e.display_key(&w, k), "Russia");
    // минус жалованье за секунды прогона
    let got = w.kingdoms[k].treasury.gold - gold;
    assert!((19_900..=20_100).contains(&got), "{got}");
    let info = e
        .active
        .iter()
        .find(|x| x.kingdom == p && x.phase == Phase::Notice(Outcome::Info))
        .cloned()
        .expect("свиток «воссоединение состоялось»");
    let sc = ctx(&e, &w).scroll(&info);
    assert_eq!(sc.title, "Воссоединение России состоялось.");
    assert!(sc.body.contains("Россия"), "{}", sc.body);
    assert_eq!(sc.buttons.len(), 1);
    assert_eq!(
        e.choose(t(), et(), &mut w, info.id, 0),
        Ok(ChoiceResult::Done)
    );
}

// ---------------------------------------------------------------------------------------------
// выборы и эффекты
// ---------------------------------------------------------------------------------------------

#[test]
fn minority_pay_refusal_costs_one_power() {
    let mut w = world(Period::High, 1, Some("England"));
    let p = w.player.unwrap();
    let mut e = EventEngine::new(et(), &w, Some(wd()));
    let fr = kingdom(&w, "France");
    let realm = w.kingdoms[fr].provinces[1];
    e.held_by_player.insert(realm as u16);
    let mut ev = ActiveEvent::blank(EventKind::MinorityPay, p, w.clock.game_ms);
    ev.realm = Some(realm as u16);
    ev.other = Some(fr);
    ev.gold = et()
        .quest(EventKind::MinorityPay)
        .gold_for(w.kingdoms[p].treasury.gold, w.kingdoms[p].balance.total);
    let id = offer(&mut e, ev.clone(), &w);
    let sc = ctx(&e, &w).scroll(e.get(id).unwrap());
    assert!(
        sc.buttons[1].desc.starts_with("Сила державы упадет на 1"),
        "{}",
        sc.buttons[1].desc
    );
    assert!(
        sc.body.contains("Франции") || sc.body.contains("Франц"),
        "{}",
        sc.body
    );
    let kp = w.kingdoms[p].power;
    assert_eq!(e.choose(t(), et(), &mut w, id, 1), Ok(ChoiceResult::Done));
    assert_eq!(w.kingdoms[p].power, kp - 1, "отказ: KP −1");
    assert!(!e.held_by_player.contains(&(realm as u16)));
    assert!(e.get(id).is_none());
    // согласие: золото купцов и война
    let id = offer(&mut e, ev, &w);
    let gold = w.kingdoms[p].treasury.gold;
    assert_eq!(e.choose(t(), et(), &mut w, id, 0), Ok(ChoiceResult::Done));
    assert!(w.at_war(p, fr));
    assert!(w.kingdoms[p].treasury.gold >= gold + e.journal.last().unwrap().ev.gold);
}

#[test]
fn grail_success_piety_200_plus_30_percent() {
    let mut w = world(Period::High, 2, Some("England"));
    let p = w.player.unwrap();
    let mut e = EventEngine::new(et(), &w, Some(wd()));
    let pagan = (0..w.kingdoms.len())
        .find(|&k| {
            k != p
                && !w.kingdoms[k].provinces.is_empty()
                && w.kingdoms[k].religion.faith() == Faith::Pagan
        })
        .expect("языческая держава в 1000");
    w.kingdoms[p].treasury.piety = 500;
    let q = et().quest(EventKind::Grail);
    let mut ev = ActiveEvent::blank(EventKind::Grail, p, w.clock.game_ms);
    ev.other = Some(pagan);
    ev.variant = 4;
    ev.rel = et().rel.honor;
    ev.piety = q.piety_for(500, w.kingdoms[p].piety.total);
    assert_eq!(ev.piety, stake(30, 200, 500, w.kingdoms[p].piety.total));
    assert!(ev.piety >= 300);
    let id = offer(&mut e, ev.clone(), &w);
    let sc = ctx(&e, &w).scroll(e.get(id).unwrap());
    assert_eq!(sc.icon, IconKind::QuestInit);
    assert!(sc.body.contains("священная реликвия"), "{}", sc.body);
    // согласие: монах ко двору и война
    assert_eq!(
        e.choose(t(), et(), &mut w, id, 0),
        Ok(ChoiceResult::Running)
    );
    e.name_knights(kt(), &mut w);
    let run = e.get(id).unwrap().clone();
    assert_eq!(run.phase, Phase::Running);
    let monk = w.kingdoms[p].court.get(run.knight.expect("монах")).unwrap();
    assert!(!monk.name.is_empty(), "монах назван");
    assert!(w.at_war(p, pagan));
    // победа: все земли язычников наши
    give_all(&mut w, pagan, p);
    let piety = w.kingdoms[p].treasury.piety;
    step(&mut e, &mut w);
    let gain = w.kingdoms[p].treasury.piety - piety - w.kingdoms[p].piety.total.max(0);
    assert_eq!(gain, ev.piety.min(1000 - piety), "набожность 200 + 30 %");
    let note = e
        .active
        .iter()
        .find(|x| x.kind == EventKind::Grail && x.phase == Phase::Notice(Outcome::Success))
        .cloned()
        .expect("итог «Грааля»");
    let sc = ctx(&e, &w).scroll(&note);
    assert!(sc.body.contains("деревянную чашу"), "{}", sc.body);
    assert!(
        sc.buttons[0]
            .desc
            .contains(&format!("+{} набожности", ev.piety)),
        "{}",
        sc.buttons[0].desc
    );
    // христиане довольны
    let fr = kingdom(&w, "France");
    assert_eq!(w.diplomacy.relations.get(p, fr), ev.rel as i32);
}

#[test]
fn button_disabled_without_gold() {
    let mut w = world(Period::High, 1, Some("England"));
    let p = w.player.unwrap();
    let mut e = EventEngine::new(et(), &w, Some(wd()));
    let fr = kingdom(&w, "France");
    let mut ev = ActiveEvent::blank(EventKind::Plague, p, 0);
    ev.other = Some(fr);
    ev.gold = 1_000_000;
    ev.rel = 100;
    let id = offer(&mut e, ev, &w);
    let sc = ctx(&e, &w).scroll(e.get(id).unwrap());
    assert!(!sc.buttons[0].enabled);
    assert!(sc.buttons[1].enabled);
    assert!(e.choose(t(), et(), &mut w, id, 0).is_err());
    w.kingdoms[p].treasury.gold = 2_000_000;
    assert_eq!(e.choose(t(), et(), &mut w, id, 0), Ok(ChoiceResult::Done));
    assert_eq!(w.diplomacy.relations.get(p, fr), 100);
}

// ---------------------------------------------------------------------------------------------
// тексты
// ---------------------------------------------------------------------------------------------

/// Все 46 текстов раскрываются без «висящих» тегов на полном «мешке».
#[test]
fn all_texts_resolve_tags() {
    let w = world(Period::High, 1, Some("England"));
    let p = w.player.unwrap();
    let e = EventEngine::new(et(), &w, Some(wd()));
    let c = ctx(&e, &w);
    let fr = kingdom(&w, "France");
    let ge = kingdom(&w, "Germany");
    assert_eq!(
        texts().blocks.len(),
        44,
        "46 ключей = 44 свитка + relics + quest_misc"
    );
    let mut n = 0;
    for kind in EventKind::ALL {
        if kind == EventKind::DiplomacyShift {
            continue;
        }
        let mut ev = ActiveEvent::blank(kind, p, 0);
        ev.other = Some(fr);
        ev.enemy = Some(ge);
        ev.realm = Some(w.kingdoms[ge].provinces[0] as u16);
        ev.realms = w.kingdoms[fr].provinces[..2]
            .iter()
            .map(|&x| x as u16)
            .collect();
        ev.enemies = vec![ge];
        ev.gold = 1200;
        ev.gold2 = 2400;
        ev.piety = 300;
        ev.rel = 100;
        ev.rel2 = 50;
        ev.names = vec!["Richard".into(), "Philip".into(), "Isabel".into()];
        if kind == EventKind::UniteRegion {
            ev.unite = Some(0);
            ev.names = vec!["England".into()];
        }
        let phases: Vec<Phase> = if kind.is_quest() {
            [Phase::Offer, Phase::Running]
                .into_iter()
                .chain(
                    [
                        Outcome::Success,
                        Outcome::Fail,
                        Outcome::Expire,
                        Outcome::NotTaken,
                        Outcome::Cancel,
                    ]
                    .map(Phase::Notice),
                )
                .collect()
        } else {
            vec![Phase::Offer, Phase::Notice(Outcome::Info)]
        };
        for ph in phases {
            for variant in 0..2 {
                ev.phase = ph;
                ev.variant = variant;
                let Some(_) = c.block(&ev) else { continue };
                let sc = c.scroll(&ev);
                for s in [&sc.title, &sc.body]
                    .into_iter()
                    .chain(sc.buttons.iter().flat_map(|b| [&b.text, &b.desc]))
                {
                    assert!(!s.contains('<'), "{}: {s}", ev.text_key(et()));
                }
                n += 1;
            }
        }
    }
    assert!(n >= 40, "проверено {n}");
    // склонение и тип державы
    let mut ev = ActiveEvent::blank(EventKind::Plague, p, 0);
    ev.other = Some(fr);
    let sc = c.scroll(&ev);
    assert_eq!(sc.title, "Чума в Франции");
    assert!(sc.body.starts_with("Из %5"), "{}", sc.body);
    let spans = parse_markup(&sc.body);
    assert!(
        spans
            .iter()
            .any(|s| s.color == Some('5') && s.text == "Черная смерть")
    );
    assert!(!strip_markup(&sc.body).contains('%'));
}

#[test]
fn famine_reason_capitalized_and_relic_names() {
    let w = world(Period::High, 1, Some("England"));
    let p = w.player.unwrap();
    let e = EventEngine::new(et(), &w, Some(wd()));
    let c = ctx(&e, &w);
    let mut ev = ActiveEvent::blank(EventKind::Famine, p, 0);
    ev.phase = Phase::Running;
    ev.variant = 0;
    ev.gold = 8000;
    let sc = c.scroll(&ev);
    assert!(sc.body.starts_with("Засуха свирепствует"), "{}", sc.body);
    assert_eq!(sc.buttons.len(), 3);
    assert_eq!(texts().relics.len(), 5);
}

// ---------------------------------------------------------------------------------------------
// планировщик: расписание, save/load, детерминизм
// ---------------------------------------------------------------------------------------------

/// Отвечает на свитки как простой игрок: первая доступная кнопка, «повременить» не жмёт.
fn auto_answer(e: &mut EventEngine, w: &mut SimWorld) {
    let Some(p) = w.player else { return };
    let ids: Vec<u32> = e
        .active
        .iter()
        .filter(|x| x.kingdom == p && x.phase != Phase::Running)
        .map(|x| x.id)
        .collect();
    for id in ids {
        let Some(ev) = e.get(id).cloned() else {
            continue;
        };
        let n = EventEngine::button_count(&ev);
        for b in 0..n.max(1) {
            if e.button_disabled(t(), et(), w, &ev, b).is_some() {
                continue;
            }
            if let Ok(r) = e.choose(t(), et(), w, id, b)
                && r != ChoiceResult::Deferred
            {
                break;
            }
        }
    }
    e.name_knights(kt(), w);
}

fn campaign(seed: u64, minutes: u64) -> (EventEngine, SimWorld) {
    let mut w = world(Period::High, seed, Some("England"));
    let mut e = EventEngine::new(et(), &w, Some(wd()));
    let end = minutes * 60_000;
    while w.clock.game_ms < end {
        if step(&mut e, &mut w) > 0 {
            auto_answer(&mut e, &mut w);
        }
    }
    (e, w)
}

#[test]
fn campaign_events_fire_on_schedule() {
    let (e, w) = campaign(11, 180);
    let offered: Vec<(u64, EventKind)> = e
        .journal
        .iter()
        .filter(|j| j.what == JournalWhat::Offered && Some(j.ev.kingdom) == w.player)
        .map(|j| (j.at_ms, j.ev.kind))
        .collect();
    let kinds: std::collections::BTreeSet<EventKind> = offered.iter().map(|x| x.1).collect();
    assert!(offered.len() >= 5, "за 3 часа: {offered:?}");
    assert!(kinds.len() >= 3, "{kinds:?}");
    for kind in &kinds {
        let q = et().quest(*kind);
        let times: Vec<u64> = offered
            .iter()
            .filter(|x| x.1 == *kind)
            .map(|x| x.0)
            .collect();
        assert!(times[0] >= q.first_ms, "{kind:?}: не раньше first_time");
        for p in times.windows(2) {
            assert!(p[1] - p[0] >= q.spawn_ms, "{kind:?}: пауза spawn_time");
        }
        // проверки — на сетке 5 с
        assert!(times.iter().all(|t| t % CHECK_PERIOD_MS == 0));
    }
    // журнал по-русски
    let c = ctx(&e, &w);
    let lines = c.journal_text();
    assert!(
        lines.iter().all(|l| l.contains(':') && !l.contains('<')),
        "{lines:#?}"
    );
    let htm = c.journal_htm();
    assert!(htm.starts_with("<html>") && htm.contains("<font color="));
}

#[test]
fn scheduler_save_load_roundtrip() {
    let mut w = world(Period::High, 21, Some("England"));
    let mut a = EventEngine::new(et(), &w, Some(wd()));
    while w.clock.game_ms < 50 * 60_000 {
        if step(&mut a, &mut w) > 0 {
            auto_answer(&mut a, &mut w);
        }
    }
    let saved = a.to_json();
    let mut b = EventEngine::from_json(&saved).expect("load");
    assert_eq!(a, b);
    // мир сохраняет `SaveGame` Q4 (`sim/save.rs`), здесь — копия: проверяется планировщик
    let mut w2: SimWorld = w.clone();
    for (e, w) in [(&mut a, &mut w), (&mut b, &mut w2)] {
        while w.clock.game_ms < 100 * 60_000 {
            if step(e, w) > 0 {
                auto_answer(e, w);
            }
        }
    }
    assert_eq!(a, b, "после загрузки планировщик идёт так же");
    // очередь `SimEvent` — вывод для UI, не состояние: в сохранение не входит
    w.take_events();
    w2.take_events();
    assert_eq!(w, w2);
    assert!(a.checks > 1000);
}

#[test]
fn same_seed_same_journal() {
    let (a, _) = campaign(33, 90);
    let (b, _) = campaign(33, 90);
    assert_eq!(a.journal, b.journal);
    assert_eq!(a.to_json(), b.to_json());
    assert!(!a.journal.is_empty());
}

/// «Проигрываемая война» идёт от состояния войн, а не от таймера: объявление войны пропускает бросок.
#[test]
fn losing_war_fires_from_war_state() {
    let mut w = world(Period::High, 4, Some("England"));
    // Q11: ИИ-дипломатия сама объявляет войны — здесь нужен мир без них
    w.diplomacy.ai_paused = true;
    let p = w.player.unwrap();
    let mut e = EventEngine::new(et(), &w, Some(wd()));
    let q = et().quest(EventKind::LosingWar);
    run_for(&mut e, &mut w, q.first_ms + CHECK_PERIOD_MS);
    assert!(w.wars.is_empty(), "ходы ИИ выключены — войн нет");
    assert!(
        !e.journal.iter().any(|j| j.ev.kind == EventKind::LosingWar),
        "без войн — нет"
    );
    let alive = |w: &SimWorld, k: usize| k != p && !w.kingdoms[k].provinces.is_empty();
    let small = (0..w.kingdoms.len())
        .find(|&k| alive(&w, k) && (2..=3).contains(&w.kingdoms[k].provinces.len()))
        .unwrap();
    let big = (0..w.kingdoms.len())
        .filter(|&k| alive(&w, k))
        .max_by_key(|&k| w.kingdoms[k].provinces.len())
        .unwrap();
    w.declare_war(t(), big, small);
    let mark = e.journal.len();
    run_for(&mut e, &mut w, CHECK_PERIOD_MS);
    let ev = e.journal[mark..]
        .iter()
        .find(|j| j.what == JournalWhat::Offered)
        .map(|j| j.ev.clone())
        .expect("событие войны на ближайшей проверке");
    assert_eq!(ev.kind, EventKind::LosingWar);
    assert_eq!((ev.other, ev.enemy), (Some(small), Some(big)));
    assert_ne!(
        Some(ev.realm.unwrap() as u8),
        w.kingdoms[small].capital,
        "не столица"
    );
    let sc = ctx(&e, &w).scroll(&ev);
    assert!(sc.title.ends_with("просит нас о помощи"), "{}", sc.title);
    // согласие: провинция наша, война с сильным
    let id = e
        .active
        .iter()
        .find(|x| x.kind == EventKind::LosingWar)
        .unwrap()
        .id;
    assert_eq!(e.choose(t(), et(), &mut w, id, 0), Ok(ChoiceResult::Done));
    assert_eq!(w.province(ev.realm.unwrap() as u8).unwrap().owner, Some(p));
    assert!(w.at_war(p, big));
    assert_eq!(w.diplomacy.relations.get(p, small), ev.rel as i32);
}
