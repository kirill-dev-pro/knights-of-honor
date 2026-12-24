//! Двор, планы стройки и маршалы ИИ (Q40).

use super::ai::{AiDifficulty, Mission};
use super::ai_military::MarshalAct;
use super::ai_tests::live;
use super::army::{ArmyState, Order, Squad, Target};
use super::army_tests::war_line;
use super::court::{hire_cost, wage_for};
use super::rng::SimRng;
use super::tables::{Difficulty, Feature, FeatureSet, Profession};
use super::tests::t;
use super::world::SimWorld;
use crate::data::world::Period;

/// Планы стройки — как у игры: живая партия (Высокое Средневековье), память KoH.exe, 168 провинций.
#[test]
fn town_plans_match_the_game() {
    let t = t();
    let mut w = live(Period::High, 1, Difficulty::Normal);
    let rows: Vec<(u32, u32, Vec<usize>, Vec<String>)> =
        serde_json::from_str(include_str!("../../docs/calibration/q40/plans.json")).unwrap();
    assert_eq!(rows.len(), w.provinces.len());
    let mut bad = Vec::new();
    for (p, kind, features, plan) in rows {
        // особенности провинций у партии случайны — берём её
        let ps = &mut w.provinces[p as usize - 1];
        ps.features = FeatureSet::default();
        features
            .iter()
            .for_each(|&f| ps.features.insert(Feature::ALL[f]));
        let (k, ours) = w.ai_town_plan(t, p as _);
        let mut ours: Vec<&str> = ours.iter().map(|&b| t.buildings[b].id.as_str()).collect();
        let mut plan: Vec<&str> = plan.iter().map(|s| s.as_str()).collect();
        ours.sort_unstable();
        plan.sort_unstable();
        if k as u32 != kind || ours != plan {
            let d = |a: &[&str], b: &[&str]| {
                a.iter()
                    .filter(|x| !b.contains(x))
                    .map(|x| x.to_string())
                    .collect::<Vec<_>>()
            };
            bad.push(format!(
                "{} {kind}/{}: лишние {:?}, нет {:?}",
                w.ai_pkey(p as _),
                k as u32,
                d(&ours, &plan),
                d(&plan, &ours)
            ));
        }
    }
    // десяток расходится отрядами держав: списки отрядов у нас из файлов диска
    assert!(bad.len() <= 10, "{} не так:\n{}", bad.len(), bad.join("\n"));
}

/// `x:70b4a0`: рыцаря нанимают, когда есть место, золото и доля жалованья в доходе не выше положенной.
#[test]
fn court_hires_only_what_it_can_afford() {
    let t = t();
    let mut w = live(Period::High, 1, Difficulty::Normal);
    let k = (0..w.kingdoms.len()).find(|&k| w.is_ai(k)).unwrap();
    let spy = Profession::Spy;
    let kd = &mut w.kingdoms[k];
    kd.court.knights.retain(|_, x| x.profession != spy);
    (kd.balance.income, kd.balance.inflation) = (1000, 0);
    kd.treasury.gold = 100_000;
    assert!(w.ai_can_hire(t, k, spy));
    let wage = wage_for(t, spy, 1);
    // на шпиона — не больше десятой дохода, инфляция не в счёт
    w.kingdoms[k].balance.income = wage * 10;
    assert!(w.ai_can_hire(t, k, spy));
    w.kingdoms[k].balance.inflation = 1;
    assert!(!w.ai_can_hire(t, k, spy));
    // дробь отрицательна — проверка проходит
    w.kingdoms[k].balance.inflation = wage * 10 + 1;
    assert!(w.ai_can_hire(t, k, spy));
    w.kingdoms[k].treasury.gold = hire_cost(t, spy) - 1;
    assert!(!w.ai_can_hire(t, k, spy));
}

/// `x:7022e0`, `x:706e80`: цель вторжения решают хеш армии и её провинция, а не жребий.
#[test]
fn invasion_target_is_the_same_while_the_army_stands() {
    let t = t();
    let mut w = live(Period::High, 1, Difficulty::Normal);
    for _ in 0..180 {
        w.advance(t, 1000);
    }
    let mut seen = 0;
    for a in w.armies.armies.values() {
        let Some(k) = a.owner else { continue };
        for e in w.enemies_of(k) {
            let to = w.ai_invade_target(t, k, a.id, e);
            assert_eq!(to, w.ai_invade_target(t, k, a.id, e));
            if let Some(p) = to {
                assert!(w.kingdoms[e].provinces.contains(&p));
                assert!(w.realm_attraction(k, e, p) > 0);
                seen += 1;
            }
        }
    }
    assert!(seen > 10, "{seen}");
}

/// `x:704a30`: лагерь перебивают замок, грабёж и бой; штурм — что угодно: по дороге к замку решают заново.
#[test]
fn camp_and_assault_orders_give_way() {
    let t = t();
    let (mut w, k, _, _, paris, id, _) = war_line();
    let now = w.armies.time_ms;
    let a = w.armies.armies.get_mut(&id).unwrap();
    a.state = ArmyState::Camping { since_ms: now };
    assert_eq!(w.ai_order_level(w.armies.get(id).unwrap()), 2);
    w.armies.armies.get_mut(&id).unwrap().state = ArmyState::Idle;
    assert_eq!(w.ai_order_level(w.armies.get(id).unwrap()), 0);
    w.order_army(t, id, Order::March, Some(Target::Province(paris)))
        .unwrap();
    assert_eq!(w.ai_order_level(w.armies.get(id).unwrap()), 1);
    let a = w.armies.armies.get_mut(&id).unwrap();
    a.target = Some(Target::Town(paris));
    assert_eq!(w.order_code(w.armies.get(id).unwrap()), 0x33);
    assert_eq!(w.ai_order_level(w.armies.get(id).unwrap()), 0);
    assert_eq!(w.armies.get(id).unwrap().owner, Some(k));
}

/// `x:7060b0`, `x:707b10`: лагерь наёмников манит армию, если хоть один отряд дешевле казны.
#[test]
fn mercenaries_are_hired_while_they_are_affordable() {
    let t = t();
    let (mut w, k, _, cap, _, id, _) = war_line();
    let d = AiDifficulty::of(t, Difficulty::Normal);
    w.ai.set_mission(k, id, Mission::Recruit);
    let pos = w.armies.get(id).unwrap().pos;
    let camp = w.add_camp(cap, pos, vec![Squad::full(&t.army, t.army.u("swordsman"))]);
    let hires = |w: &SimWorld| {
        (w.ai_marshal_options(t, &d, k, id, &mut SimRng::new(1))
            .iter())
        .any(|x| x.1 == MarshalAct::Hire(camp))
    };
    w.kingdoms[k].treasury.gold = 100_000;
    assert!(hires(&w));
    w.kingdoms[k].treasury.gold = 1;
    assert!(!hires(&w));
}

/// Первый ход державы — в случайный миг первого такта: не все разом.
#[test]
fn first_turns_are_spread_over_the_tick() {
    let mut w = live(Period::High, 1, Difficulty::Normal);
    let tick = AiDifficulty::of(t(), Difficulty::Normal).military_tick;
    w.advance(t(), 100);
    let at: std::collections::BTreeSet<u64> =
        (w.ai.kingdoms.iter()).map(|x| x.next_mil_ms).collect();
    assert!(at.len() > 20 && at.iter().all(|&x| x <= 2 * tick), "{at:?}");
}
