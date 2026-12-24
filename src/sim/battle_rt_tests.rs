//! Тесты realtime-боя Q28 (`docs/BATTLE-RT.md`): движок на голом поле и мост с миром.

use super::army::{ArmyId, BattleId, BattleKind, MPX, RebelTag, Side, Squad};
use super::army_tests::{add_squads, kt, war_line};
use super::battle::{FormKind, LeadChoice, Src};
use super::battle_nav::{Nav, Pass, castle};
use super::battle_rt::*;
use super::battle_rt_world::{RtOrder, battle_maps, ladder_spots, pick_map};
use super::rng::{SimRng, Stream};
use super::save::SaveGame;
use super::siege::KINDS;
use super::tests::t;
use super::world::SimWorld;

fn env(forest: bool, height: i64) -> RtEnv<'static> {
    RtEnv {
        bt: &t().battle,
        seed: 7,
        battle: 1,
        forest,
        height,
    }
}

fn squad(rt: &mut RtBattle, side: Side, unit: &str, men: u32, x: i64, y: i64) -> usize {
    let face = match side {
        Side::Attacker => P::new(DIR, 0),
        Side::Defender => P::new(-DIR, 0),
    };
    rt.add_squad(
        &t().battle,
        NewSquad {
            side,
            unit: t().army.u(unit),
            level: 0,
            men,
            army: Some(if side == Side::Attacker { 1 } else { 2 }),
            player: true,
            guard: false,
            king: false,
            prince: false,
            tower: false,
            engine: false,
            pos: P::px(x, y),
            face,
            ctx: SquadCtx {
                morale: 10,
                ..Default::default()
            },
        },
    )
}

fn run(rt: &mut RtBattle, ticks: u64, mut stop: impl FnMut(&RtBattle) -> bool) {
    for _ in 0..ticks {
        if stop(rt) {
            return;
        }
        rt.step(&env(false, 0));
    }
}

fn noted(rt: &RtBattle, i: usize, n: RtNote) -> bool {
    rt.notes.iter().any(|x| x.1 as usize == i && x.2 == n)
}

// ---------------------------------------------------------------------------------------------
// данные, строй, движение
// ---------------------------------------------------------------------------------------------

#[test]
fn unit_numbers_come_from_the_original() {
    let bt = &t().battle;
    let r = |id: &str| bt.rt(t().army.u(id)).clone();
    let (s, c, a) = (r("swordsman"), r("cavalry"), r("archer"));
    // спека §3: пехота 30 / 60 / 80, конница 70 / 120 / 160
    assert_eq!((s.walk, s.run, s.charge), (30, 60, 80));
    assert_eq!((c.walk, c.run, c.charge), (70, 120, 160));
    assert_eq!((s.spacing, c.spacing), (28, 40));
    assert!(c.mounted && !s.mounted);
    // §6: лучник 250…700
    assert_eq!((a.min_range, a.max_range), (250, 700));
    assert!(a.ranged && !s.ranged);
    // §5: мечник — две анимации удара, 12 × 70 и 9 × 70 мс
    let ms: Vec<u64> = s.fights.iter().map(|f| f.ms).collect();
    assert_eq!(ms, [840, 630]);
}

#[test]
fn forms_have_original_shape() {
    // 30 человек: квадрат 5 в ряд, линия 10, клин 1-2-3…
    assert_eq!(form_rows(FORM_SQUARE, 30), vec![5; 6]);
    assert_eq!(form_rows(FORM_LINE, 30), vec![10; 3]);
    assert_eq!(form_rows(FORM_WEDGE, 10), vec![1, 2, 3, 4]);
    for form in [FORM_SQUARE, FORM_LINE, FORM_WEDGE] {
        let s = form_slots(form, 30, 28, 0, 1);
        assert_eq!(s.len(), 30);
        for (i, a) in s.iter().enumerate() {
            for b in &s[i + 1..] {
                let d = P::new((a.0 - b.0) as i64, (a.1 - b.1) as i64).norm();
                assert!(d >= 27 * PX, "форма {form}: места ближе шага: {a:?} {b:?}");
            }
        }
    }
}

#[test]
fn squads_march_at_unit_speed_and_form_up() {
    let bt = &t().battle;
    for (unit, men, run_, v) in [
        ("swordsman", 30, false, 30),
        ("swordsman", 30, true, 60),
        ("cavalry", 15, false, 70),
    ] {
        let mut rt = RtBattle::new(4000);
        let a = squad(&mut rt, Side::Attacker, unit, men, 1000, 2000);
        rt.order_move(bt, a, P::px(1600, 2000), Some(P::new(0, DIR)), run_);
        let mut at = 0;
        run(&mut rt, 600, |r| {
            at = r.now();
            r.tick > 1 && r.squads[a].order == Order::None
        });
        let want = 600_000 / v;
        assert!(
            (at as i64 - want).abs() < want / 5,
            "{unit}: 600 px за {at} мс, ждали {want}"
        );
        run(&mut rt, 100, |_| false);
        let s = &rt.squads[a];
        assert_eq!(dir8(s.face), 0, "развернулись на юг");
        for m in &rt.men {
            assert!(m.pos.dist(s.slot_pos(m.slot as usize)) <= 3 * PX);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// схватка
// ---------------------------------------------------------------------------------------------

#[test]
fn equal_squads_grind_each_other_down() {
    let bt = &t().battle;
    let (mut wins, mut lost) = ([0; 2], [0u32; 2]);
    for seed in 0..12 {
        let mut rt = RtBattle::new(4000);
        let a = squad(&mut rt, Side::Attacker, "swordsman", 30, 1600, 2000);
        let b = squad(&mut rt, Side::Defender, "swordsman", 30, 2100, 2000);
        rt.order_attack(bt, a, b, false);
        rt.order_attack(bt, b, a, false);
        for _ in 0..3000 {
            rt.step(&RtEnv {
                seed,
                ..env(false, 0)
            });
            if rt
                .squads
                .iter()
                .any(|s| matches!(s.status, Status::Retreating) || !s.targetable())
            {
                break;
            }
        }
        let s = [&rt.squads[a], &rt.squads[b]];
        assert!(rt.now() > 15_000, "схватка — не мгновенна: {}", rt.now());
        assert!(rt.now() < 300_000, "схватка кончается");
        wins[(s[0].alive < s[1].alive) as usize] += 1;
        for k in 0..2 {
            lost[k] += 30 - s[k].alive;
        }
    }
    assert!(wins.iter().all(|&w| w >= 2), "силы равны: {wins:?}");
    let (lo, hi) = (lost[0].min(lost[1]), lost[0].max(lost[1]));
    assert!(hi < lo * 3 / 2, "потери сравнимы: {lost:?}");
}

#[test]
fn flank_and_rear_strikes_are_deadlier() {
    let mut rt = RtBattle::new(4000);
    // цель смотрит на запад (−x)
    let b = squad(&mut rt, Side::Defender, "swordsman", 1, 2000, 2000);
    let front = squad(&mut rt, Side::Attacker, "swordsman", 1, 1960, 2000);
    let flank = squad(&mut rt, Side::Attacker, "swordsman", 1, 2000, 1960);
    let rear = squad(&mut rt, Side::Attacker, "swordsman", 1, 2040, 2000);
    let man = |i: usize| rt.squads[i].first as usize;
    let e = env(false, 0);
    let c = |i| rt.melee_chance(&e, man(i), man(b));
    let f = c(front);
    assert_eq!(f, 60, "мечник по мечнику — 60 ‰");
    assert_eq!(c(flank), f * 11 / 10);
    assert_eq!(c(rear), f * 12 / 10);
}

#[test]
fn charge_multiplies_the_blow_and_burns_out() {
    let bt = &t().battle;
    let mut rt = RtBattle::new(4000);
    let a = squad(&mut rt, Side::Attacker, "cavalry", 15, 1400, 2000);
    let b = squad(&mut rt, Side::Defender, "swordsman", 30, 2100, 2000);
    rt.order_attack(bt, a, b, true);
    assert_eq!(rt.squads[a].gait, GAIT_CHARGE);
    let e = env(false, 0);
    let (ma, mb) = (rt.squads[a].first as usize, rt.squads[b].first as usize);
    let calm = {
        let mut x = rt.clone();
        x.squads[a].gait = GAIT_WALK;
        x.melee_chance(&e, ma, mb)
    };
    // `x:6bd140`: v ≤ 500 → + 2v %, дальше + 2(1000 − v) %: пик ×11
    for (v, pct) in [(500, 1000), (400, 800), (750, 500), (1000, 0)] {
        rt.squads[a].charge = v;
        rt.squads[a].enemy = Some(b as u16);
        assert_eq!(
            rt.melee_chance(&e, ma, mb),
            calm * (100 + pct) / 100,
            "запас {v}"
        );
    }
    rt.squads[a].charge = 0;
    run(&mut rt, 400, |r| noted(r, a, RtNote::Clash));
    assert!(noted(&rt, a, RtNote::Clash));
    assert!(rt.squads[a].stamina < 1000, "натиск ест выносливость");
    run(&mut rt, 400, |r| r.squads[a].gait != GAIT_CHARGE);
    assert_ne!(rt.squads[a].gait, GAIT_CHARGE, "натиск выдыхается");
}

#[test]
fn spears_beat_cavalry_more_often_than_swords() {
    let bt = &t().battle;
    let cav_left = |foot: &str| -> u32 {
        (0..8)
            .map(|seed| {
                let mut rt = RtBattle::new(4000);
                let a = squad(&mut rt, Side::Attacker, "cavalry", 15, 1700, 2000);
                let b = squad(&mut rt, Side::Defender, foot, 30, 2100, 2000);
                rt.order_attack(bt, a, b, false);
                for _ in 0..250 {
                    rt.step(&RtEnv {
                        seed,
                        ..env(false, 0)
                    });
                }
                rt.squads[a].alive
            })
            .sum()
    };
    let (spear, sword) = (cav_left("spearman"), cav_left("swordsman"));
    assert!(
        spear < sword,
        "конницы осталось: копья {spear}, мечи {sword}"
    );
}

// ---------------------------------------------------------------------------------------------
// стрельба
// ---------------------------------------------------------------------------------------------

#[test]
fn archers_volley_in_range_until_the_quiver_is_empty() {
    let mut rt = RtBattle::new(4000);
    let a = squad(&mut rt, Side::Attacker, "archer", 20, 1500, 2000);
    let far = squad(&mut rt, Side::Defender, "swordsman", 30, 2400, 2000);
    let full = rt.squads[a].arrows;
    assert_eq!(full, 400, "20 стрел на лучника");
    run(&mut rt, 100, |_| false);
    assert_eq!(rt.squads[a].arrows, full, "900 px — дальше 700");
    rt.place(&t().battle, far, P::px(2100, 2000), None);
    rt.squads[a].hold = true;
    run(&mut rt, 100, |_| false);
    assert_eq!(rt.squads[a].arrows, full, "Hold Fire");
    rt.squads[a].hold = false;
    run(&mut rt, 100, |_| false);
    assert!(rt.squads[a].arrows < full);
    assert!(noted(&rt, a, RtNote::Volley));
    let before = rt.squads[far].alive;
    run(&mut rt, 600, |_| false);
    assert!(rt.squads[far].alive < before, "стрелы убивают");
    // последние стрелы
    rt.squads[a].arrows = 5;
    run(&mut rt, 300, |r| r.squads[a].arrows == 0);
    assert_eq!(rt.squads[a].arrows, 0);
    run(&mut rt, 50, |_| false);
    assert!(noted(&rt, a, RtNote::NoArrows));
    assert!(rt.shots.is_empty(), "без стрел не стреляют");
}

// ---------------------------------------------------------------------------------------------
// мораль и выносливость
// ---------------------------------------------------------------------------------------------

#[test]
fn stamina_drains_in_charge_and_returns_at_rest() {
    let bt = &t().battle;
    let mut rt = RtBattle::new(8000);
    let a = squad(&mut rt, Side::Attacker, "swordsman", 30, 1000, 2000);
    rt.order_move(bt, a, P::px(7000, 2000), None, true);
    run(&mut rt, 100, |_| false);
    let tired = rt.squads[a].stamina;
    assert!(tired < 1000);
    rt.order_halt(a);
    run(&mut rt, 100, |_| false);
    assert!(rt.squads[a].stamina > tired);
}

#[test]
fn low_morale_retreats_then_surrenders() {
    let mut rt = RtBattle::new(4000);
    let a = squad(&mut rt, Side::Attacker, "swordsman", 30, 2000, 2000);
    let b = squad(&mut rt, Side::Defender, "swordsman", 30, 2060, 2000);
    let lv = t().battle.levels;
    rt.squads[b].ctx.morale = lv.retreat;
    run(&mut rt, 600, |r| noted(r, b, RtNote::Retreat));
    assert!(noted(&rt, b, RtNote::Retreat));
    assert_eq!(rt.squads[b].status, Status::Retreating);
    let x = rt.squads[b].pos.x;
    run(&mut rt, 20, |_| false);
    assert!(rt.squads[b].pos.x > x, "отходит от врага");
    rt.squads[b].ctx.morale = -10;
    run(&mut rt, 1500, |r| !r.squads[b].targetable());
    assert!(
        matches!(rt.squads[b].status, Status::Surrendered | Status::Dead),
        "{:?}",
        rt.squads[b].status
    );
    assert!(rt.squads[a].alive > 0);
}

#[test]
fn fleeing_army_runs_off_the_field() {
    let mut rt = RtBattle::new(4000);
    let a = squad(&mut rt, Side::Attacker, "swordsman", 30, 700, 2000);
    squad(&mut rt, Side::Defender, "swordsman", 30, 3000, 2000);
    rt.army_leaves(1);
    assert_eq!(rt.squads[a].status, Status::Fleeing);
    run(&mut rt, 600, |r| r.squads[a].status == Status::Gone);
    assert_eq!(rt.squads[a].status, Status::Gone);
    assert_eq!(rt.squads[a].alive, 30, "ушли живыми");
}

/// `sq_idle.s`, `x:699d9e`: без приказа отряд идёт лишь на врага, чья середина в 100 px от его места.
#[test]
fn stand_ground_keeps_the_place() {
    let place = |stand: bool, far: i64| {
        let mut rt = RtBattle::new(4000);
        let a = squad(&mut rt, Side::Attacker, "swordsman", 30, 2000, 2000);
        squad(&mut rt, Side::Defender, "spearman", 30, 2000 + far, 2000);
        rt.squads[a].stand = stand;
        let p = rt.squads[a].pos;
        run(&mut rt, 80, |_| false);
        rt.squads[a].pos.dist(p)
    };
    assert_eq!(place(true, 95), 0);
    assert!(place(false, 95) > 0, "идёт на близкого врага");
    assert_eq!(place(false, 150), 0, "дальнего ждёт на месте");
}

/// Лагерь застали врасплох: отряд в палатке врага не ищет и не стреляет, бьют его вдвое; приказ поднимает.
#[test]
fn camped_squad_is_caught_unaware() {
    let mut rt = RtBattle::new(4096);
    let a = squad(&mut rt, Side::Attacker, "swordsman", 24, 1000, 1000);
    let b = squad(&mut rt, Side::Defender, "archer", 24, 1500, 1000);
    let e = env(false, 0);
    let (ma, mb) = (rt.squads[a].first as usize, rt.squads[b].first as usize);
    let plain = rt.melee_chance(&e, ma, mb);
    rt.camp(&t().battle, b, P::px(1500, 1000), P::new(-DIR, 0));
    assert_eq!(rt.melee_chance(&e, ma, mb), plain * 2);
    // нападение на лагерь — ещё ×3/2, на укреплённый — ×⅔
    rt.squads[a].ctx.kind_pct = 50;
    assert_eq!(rt.melee_chance(&e, ma, mb), plain * 2 * 150 / 100);
    rt.squads[a].ctx.kind_pct = -33;
    assert_eq!(rt.melee_chance(&e, ma, mb), plain * 2 * 67 / 100);
    rt.squads[a].ctx.kind_pct = 0;
    run(&mut rt, 100, |_| false);
    assert_eq!(rt.squads[b].status, Status::Idle);
    assert!(rt.squads[b].camped && !noted(&rt, b, RtNote::Volley));
    // приказ — и стрелки бьют залпом
    rt.order_attack(&t().battle, b, a, false);
    assert!(!rt.squads[b].camped);
    run(&mut rt, 100, |rt| noted(rt, b, RtNote::Volley));
    assert!(noted(&rt, b, RtNote::Volley));
}

/// «Пополнить стрелы»: к своей палатке, 6 с там — полный колчан, и назад.
#[test]
fn tent_refills_the_quiver() {
    let mut rt = RtBattle::new(4096);
    let b = squad(&mut rt, Side::Defender, "archer", 24, 2000, 2000);
    let bt = &t().battle;
    assert!(!rt.order_reload(b), "палатки нет");
    let tent = P::px(2000, 2000);
    rt.camp(bt, b, tent, P::new(-DIR, 0));
    let post = P::px(1800, 2000);
    rt.order_move(bt, b, post, None, false);
    run(&mut rt, 300, |rt| rt.squads[b].order == Order::None);
    assert!(!rt.squads[b].camped);
    assert!(!rt.order_reload(b), "колчаны полны");
    rt.squads[b].arrows = 0;
    assert!(rt.order_reload(b));
    run(&mut rt, 300, |rt| rt.squads[b].reloading());
    assert!(rt.squads[b].pos.dist(tent) <= 32 * PX);
    let t0 = rt.now();
    run(&mut rt, 300, |rt| noted(rt, b, RtNote::Reloaded));
    assert!((6000..6300).contains(&(rt.now() - t0)), "{}", rt.now() - t0);
    let s = &rt.squads[b];
    assert_eq!((s.arrows, s.camped), (s.arrows_max, false));
    run(&mut rt, 300, |rt| rt.squads[b].order == Order::None);
    assert!(rt.squads[b].pos.dist(post) <= 32 * PX);
}

// ---------------------------------------------------------------------------------------------
// ИИ
// ---------------------------------------------------------------------------------------------

fn ai_squad(rt: &mut RtBattle, unit: &str, men: u32, x: i64, y: i64, guard: bool) -> usize {
    let i = squad(rt, Side::Defender, unit, men, x, y);
    rt.squads[i].player = false;
    rt.squads[i].guard = guard;
    i
}

/// `x:694bb0` «Hold ...»: конница стоит, пока пехота не подойдёт так близко, чтобы ударить вместе; маршал остаётся
/// позади (`x:6a7e80`).
#[test]
fn ai_cavalry_holds_for_infantry_and_marshal_follows() {
    let mut rt = RtBattle::new(10240);
    let foe = squad(&mut rt, Side::Attacker, "swordsman", 30, 2000, 5000);
    let foot: Vec<usize> = (0..2)
        .map(|k| ai_squad(&mut rt, "swordsman", 30, 7000, 4700 + k * 300, false))
        .collect();
    let horse = ai_squad(&mut rt, "cavalry", 15, 7000, 4300, false);
    let marshal = ai_squad(&mut rt, "knight", 10, 7300, 5000, true);
    let x = |rt: &RtBattle, i: usize| rt.squads[i].pos.x / PX;
    run(&mut rt, 22, |_| false);
    let (h, f) = (x(&rt, horse), x(&rt, foot[0]));
    run(&mut rt, 400, |_| false);
    assert_eq!(x(&rt, horse), h, "конница стоит");
    assert!(x(&rt, foot[0]) < f - 1000, "пехота идёт");
    run(&mut rt, 500, |_| false);
    assert_eq!(
        rt.squads[horse].order,
        Order::Attack { squad: foe as u16 },
        "и всё же идёт"
    );
    // маршал идёт за своими (`GetSupportPos`, `x:6967f0`), не подходя к врагу
    let front = foot.iter().map(|&i| x(&rt, i)).min().unwrap();
    let m = x(&rt, marshal);
    assert!(
        m < 7300 && m > front + 200 && m > 3400,
        "маршал позади строя: {m}, строй {front}"
    );
}

/// Порядок задач (`x:6aa2e0`): удар по маршалу, дальше отряды его кучки, а не ближние; каждому — по отряду.
#[test]
fn ai_picks_the_marshal_and_his_bunch_first() {
    let mut rt = RtBattle::new(10240);
    let near = squad(&mut rt, Side::Attacker, "swordsman", 30, 4000, 3000);
    let marshal = squad(&mut rt, Side::Attacker, "knight", 10, 2000, 5000);
    rt.squads[marshal].guard = true;
    let bunch = squad(&mut rt, Side::Attacker, "swordsman", 30, 2000, 5400);
    let ai: Vec<usize> = (0..7)
        .map(|k| ai_squad(&mut rt, "swordsman", 30, 7000, 3500 + k * 400, false))
        .collect();
    run(&mut rt, 15, |_| false);
    let on = |j: usize| {
        ai.iter()
            .filter(|&&i| rt.squads[i].order == Order::Attack { squad: j as u16 })
            .count()
    };
    assert_eq!((on(marshal), on(bunch), on(near)), (5, 1, 1));
}

/// Обход «FLANK» (`x:694bb0`): под прикрытием своих отряд идёт к открытому флангу стоящего врага.
#[test]
fn ai_goes_round_to_the_open_flank() {
    let mut rt = RtBattle::new(10240);
    let foe = squad(&mut rt, Side::Attacker, "spearman", 30, 4000, 5000);
    // слабее того, кто перед ним: в лоб не идёт
    let weak = ai_squad(&mut rt, "militia", 10, 4950, 5000, false);
    run(&mut rt, 15, |_| false);
    let way = &rt.squads[weak].detour;
    assert!(!way.is_empty(), "обхода нет");
    let to = *way.last().unwrap();
    let t = &rt.squads[foe];
    let off = to - t.pos;
    assert!((off.norm() - 400 * PX).abs() < 2 * PX, "{off:?}");
    assert!(quarter(off, t.face) >= 2, "сбоку");
}

/// Цель за чужим строем не берут (`x:6aab40`).
#[test]
fn ai_does_not_target_through_the_enemy_line() {
    let mut rt = RtBattle::new(10240);
    let line = squad(&mut rt, Side::Attacker, "spearman", 30, 4000, 5000);
    let behind = squad(&mut rt, Side::Attacker, "knight", 10, 3400, 5000);
    rt.squads[behind].guard = true;
    let a = ai_squad(&mut rt, "swordsman", 30, 4700, 5000, false);
    run(&mut rt, 40, |_| false);
    assert_eq!(rt.squads[a].order, Order::Attack { squad: line as u16 });
}

/// Путь ИИ обходит чужую силу (`x:622f50`, `693b40`). Запись `field-idle-2`: тамплиеры идут на маршала игрока за его
/// строем — вниз вдоль x = 7548 (середина блока 256 px): y = 6384, 6688, 6984 на 10-й, 20-й и 30-й секунде.
#[test]
fn ai_path_goes_round_the_enemy_force() {
    let json = include_str!("../../docs/calibration/battle-rt/field-idle-2.json");
    let mut rt = vm_setup(json, false, "");
    let templar = t().army.u("templar");
    let i = rt.squads.iter().position(|s| s.unit == templar).unwrap();
    for y in [6384, 6688, 6984] {
        run(&mut rt, 100, |_| false);
        let p = rt.squads[i].pos;
        assert!((p.x / PX - 7548).abs() <= 1);
        assert!((p.y / PX - y).abs() < 40, "{} вместо {y}", p.y / PX);
    }
}

/// Свои отряды, идущие на одного врага, не запирают друг друга (затор до правки `collide`).
#[test]
fn converging_friends_do_not_jam() {
    let mut rt = RtBattle::new(10240);
    let foe = squad(&mut rt, Side::Attacker, "spearman", 30, 3000, 5000);
    for (k, u) in ["swordsman", "spearman", "swordsman", "archer", "archer"]
        .iter()
        .enumerate()
    {
        ai_squad(
            &mut rt,
            u,
            25,
            4500 + k as i64 % 2 * 80,
            4800 + k as i64 * 90,
            false,
        );
    }
    run(&mut rt, 1500, |r| !r.squads[foe].targetable());
    assert!(!rt.squads[foe].targetable(), "{:?}", rt.squads[foe].status);
}

// ---------------------------------------------------------------------------------------------
// мир
// ---------------------------------------------------------------------------------------------

const LINE: [&str; 6] = [
    "swordsman",
    "swordsman",
    "spearman",
    "archer",
    "archer",
    "cavalry",
];

/// Англия (игрок, атакует) против Франции; свиток «Веду сам» принят, отряды расставлены.
fn led_field() -> (SimWorld, BattleId, ArmyId, ArmyId) {
    let t = t();
    let (mut w, k, _, cap, _, a, b) = war_line();
    w.combat.rules.live = true;
    w.player = Some(k);
    add_squads(&mut w, a, &LINE);
    add_squads(&mut w, b, &LINE);
    w.refresh_battle_edges(kt());
    let id = w
        .request_battle(t, BattleKind::OpenField, cap, vec![a], vec![b])
        .unwrap();
    w.battle_lead(id, LeadChoice::Lead);
    w.advance(t, 100);
    assert!(w.rt_battle(id).is_some());
    (w, id, a, b)
}

fn mine(w: &SimWorld, id: BattleId) -> Vec<usize> {
    let rt = w.rt_battle(id).unwrap();
    (0..rt.squads.len())
        .filter(|&i| rt.squads[i].player && rt.squads[i].alive > 0)
        .collect()
}

fn finish(w: &mut SimWorld, id: BattleId, secs: u64) -> u64 {
    for i in 0..secs * 10 {
        if !w.armies.battles.contains_key(&id) {
            return i / 10;
        }
        w.advance(t(), 100);
    }
    secs
}

#[test]
fn only_a_led_battle_is_realtime() {
    let t = t();
    for (choice, rt) in [(LeadChoice::Lead, true), (LeadChoice::Watch, false)] {
        let (mut w, k, _, cap, _, a, b) = war_line();
        w.combat.rules.live = true;
        w.player = Some(k);
        add_squads(&mut w, a, &LINE);
        add_squads(&mut w, b, &LINE);
        let id = w
            .request_battle(t, BattleKind::OpenField, cap, vec![a], vec![b])
            .unwrap();
        w.battle_lead(id, choice);
        w.advance(t, 200);
        assert_eq!(w.rt_battle(id).is_some(), rt, "{choice:?}");
    }
    // без флага-кандидата — раунды Q15 и у ведомого боя
    let (mut w, k, _, cap, _, a, b) = war_line();
    w.combat.rules.live = true;
    w.combat.rules.realtime_lead = false;
    w.player = Some(k);
    let id = w
        .request_battle(t, BattleKind::OpenField, cap, vec![a], vec![b])
        .unwrap();
    w.battle_lead(id, LeadChoice::Lead);
    w.advance(t, 200);
    assert!(w.rt_battle(id).is_none());
}

#[test]
fn deployment_then_battle_then_report() {
    let t = t();
    let (mut w, id, a, b) = led_field();
    // до «В бой!» время поля стоит, `Move` сразу ставит отряд — но лишь на своей половине
    w.advance(t, 5000);
    assert_eq!(w.rt_battle(id).unwrap().tick, 0);
    let me = mine(&w, id);
    let to = P::px(3000, 4000);
    let mv = |to| RtOrder::Move {
        to,
        face: None,
        run: false,
    };
    assert_eq!(w.rt_order(t, id, &me[1..2], mv(to)), 1);
    assert_eq!(w.rt_battle(id).unwrap().squads[me[1]].pos, to);
    assert_eq!(w.rt_order(t, id, &me[1..2], mv(P::px(8000, 4000))), 0);
    // чужим отрядам не прикажешь
    let foe = (0..w.rt_battle(id).unwrap().squads.len())
        .find(|i| !me.contains(i))
        .unwrap();
    assert_eq!(w.rt_order(t, id, &[foe], RtOrder::Halt), 0);
    w.fight_deploy(id);
    w.advance(t, 1000);
    assert_eq!(w.rt_battle(id).unwrap().tick, 10);

    let men = |w: &SimWorld, a: ArmyId| -> u32 {
        w.armies
            .armies
            .get(&a)
            .map_or(0, |x| x.squads.iter().map(|s| s.men).sum())
    };
    let (a0, b0) = (men(&w, a), men(&w, b));
    for &i in &me {
        let n = w.rt_order(
            t,
            id,
            &[i],
            RtOrder::Attack {
                target: foe,
                run: false,
            },
        );
        assert_eq!(n, 1);
    }
    let secs = finish(&mut w, id, 900);
    assert!(secs > 30 && secs < 900, "бой длился {secs} с");
    let r = w.combat.reports.last().unwrap();
    assert_eq!(r.battle, id);
    assert!(r.sides[0].killed + r.sides[1].killed > 20);
    // потери дошли до армий стратегической карты
    assert!(men(&w, a) + men(&w, b) + 10 < a0 + b0);
    assert!(w.rt_battle(id).is_none());
}

#[test]
fn player_orders_change_the_squad() {
    let t = t();
    let (mut w, id, ..) = led_field();
    w.fight_deploy(id);
    let i = mine(&w, id)[1];
    let sq = |w: &SimWorld| w.rt_battle(id).unwrap().squads[i].clone();
    let s0 = sq(&w);
    w.rt_order(t, id, &[i], RtOrder::Form(FormKind::Line));
    assert_eq!(sq(&w).form, FORM_LINE);
    w.rt_order(t, id, &[i], RtOrder::Spacing(1));
    assert_eq!(sq(&w).spacing, s0.spacing + 8);
    w.rt_order(t, id, &[i], RtOrder::Spacing(-9));
    assert_eq!(sq(&w).spacing, 16, "не теснее 16 px");
    w.rt_order(t, id, &[i], RtOrder::Wheel(2));
    assert_eq!(dir8(sq(&w).face), (dir8(s0.face) + 2) % 8);
    w.rt_order(t, id, &[i], RtOrder::StandGround(true));
    w.rt_order(t, id, &[i], RtOrder::HoldFire(true));
    assert!(sq(&w).stand && sq(&w).hold);
    // бойцы боя Q15 (карточки) видят то же
    w.advance(t, 100);
    let f = &w.combat.fights[&id].fighters[i].formation;
    assert!(f.stand_ground && f.hold_fire);
    assert_eq!(f.kind, FormKind::Line);
    w.rt_order(
        t,
        id,
        &[i],
        RtOrder::Move {
            to: P::px(3200, 5000),
            face: None,
            run: true,
        },
    );
    assert!(matches!(sq(&w).order, Order::Move { .. }));
    w.rt_order(t, id, &[i], RtOrder::Halt);
    assert_eq!(sq(&w).order, Order::None);
}

#[test]
fn realtime_battle_is_deterministic_and_survives_save() {
    let t = t();
    let start = || {
        let (mut w, id, ..) = led_field();
        w.fight_deploy(id);
        let me = mine(&w, id);
        w.rt_order(
            t,
            id,
            &me,
            RtOrder::Move {
                to: P::px(5000, 5100),
                face: Some(P::new(DIR, 0)),
                run: false,
            },
        );
        (w, id)
    };
    let (mut w1, id) = start();
    let (mut w2, _) = start();
    for _ in 0..900 {
        w1.advance(t, 100);
    }
    // шаг кадра не важен
    for _ in 0..180 {
        w2.advance(t, 500);
    }
    assert!(
        w1.rt_battle(id)
            .is_some_and(|r| r.squads.iter().any(|s| s.contact_ms > 0))
    );
    assert_eq!(w1.combat, w2.combat);
    let json = SaveGame::capture(&w1, "q28", false).to_json();
    let mut w3 = SaveGame::from_json(&json).unwrap().world;
    assert_eq!(w3.combat, w1.combat);
    w3.set_army_map(w1.army_map().clone());
    finish(&mut w1, id, 900);
    finish(&mut w3, id, 900);
    assert_eq!(w1.combat.reports, w3.combat.reports);
    assert_eq!(w1.armies.armies, w3.armies.armies);
}

#[test]
fn retreat_order_walks_the_army_off() {
    let t = t();
    let (mut w, id, a, _) = led_field();
    w.fight_deploy(id);
    w.advance(t, 1000);
    w.battle_retreat(t, a).unwrap();
    assert!(w.armies.battles.contains_key(&id), "сперва надо убежать");
    let secs = finish(&mut w, id, 300);
    assert!((5..300).contains(&secs), "{secs}");
    let r = w.combat.reports.last().unwrap();
    assert_eq!(r.winner, Side::Defender);
    assert!(w.armies.armies.contains_key(&a), "армия цела");
}

#[test]
fn marshal_falls_with_his_guard() {
    let t = t();
    let (mut w, id, a, _) = led_field();
    w.fight_deploy(id);
    w.advance(t, 1000);
    let f = w.combat.fights.get_mut(&id).unwrap();
    let g = f
        .fighters
        .iter()
        .position(|x| x.src == Src::Guard(a))
        .unwrap();
    let rt = f.rt.as_mut().unwrap();
    let first = rt.squads[g].first as usize;
    for m in &mut rt.men[first..first + 10] {
        m.act = Act::Die;
    }
    rt.squads[g].alive = 0;
    rt.squads[g].status = Status::Dead;
    w.advance(t, 200);
    let f = &w.combat.fights[&id];
    assert!(f.army(a).unwrap().fallen);
    assert!(
        f.rt.as_ref()
            .unwrap()
            .squads
            .iter()
            .filter(|s| s.army == Some(a) && s.alive > 0)
            .all(|s| s.status == Status::Fleeing),
        "без маршала армия бежит"
    );
}

// ---------------------------------------------------------------------------------------------
// виды боя
// ---------------------------------------------------------------------------------------------

/// Англия (игрок) бьётся у Парижа: `walls` — постройки, гарнизон — ополчение.
fn at_paris(kind: BattleKind, walls: &[&str], engines: &[&str]) -> (SimWorld, BattleId) {
    let t = t();
    let (mut w, k, _, _, paris, a, b) = war_line();
    w.combat.rules.live = true;
    w.player = Some(k);
    w.disband_army(b).unwrap();
    let ix = paris as usize - 1;
    for id in walls {
        w.provinces[ix].town.complete(t, t.b(id));
    }
    w.provinces[ix].town.food = 100;
    w.armies.garrisons[ix].squads = vec![Squad::full(&t.army, t.army.u("militia")); 2];
    add_squads(&mut w, a, &["swordsman"; 6]);
    for id in engines {
        let s = Squad::full(&t.army, t.army.u(id));
        w.armies.armies.get_mut(&a).unwrap().engines.push(s);
    }
    let foes = if kind == BattleKind::TownAssault {
        vec![]
    } else {
        let tag = RebelTag {
            against: w.provinces[ix].owner.unwrap(),
            loyalist: false,
            famous: false,
            patron: None,
        };
        vec![w.spawn_rebel_army(t, paris, 2, tag).unwrap()]
    };
    w.refresh_battle_edges(kt());
    let id = w.request_battle(t, kind, paris, vec![a], foes).unwrap();
    w.battle_lead(id, LeadChoice::Lead);
    w.advance(t, 100);
    (w, id)
}

/// Все отряды игрока, кроме маршала (без него армия бежит), — на ближайших врагов.
fn attack_all(w: &mut SimWorld, id: BattleId) {
    let me = mine(w, id);
    for i in me {
        let rt = w.rt_battle(id).unwrap();
        if rt.squads[i].engine || rt.squads[i].guard || rt.squads[i].order != Order::None {
            continue;
        }
        let foe = (0..rt.squads.len())
            .filter(|&j| rt.squads[j].side != rt.squads[i].side && rt.squads[j].targetable())
            .min_by_key(|&j| rt.gap(i, j));
        if let Some(target) = foe {
            w.rt_order(t(), id, &[i], RtOrder::Attack { target, run: false });
        }
    }
}

#[test]
fn every_land_battle_kind_can_be_led_to_the_end() {
    for kind in KINDS {
        if kind.auto_only() || kind == BattleKind::Siege {
            continue;
        }
        let (mut w, id) = at_paris(kind, &["palisade"], &[]);
        let rt = w
            .rt_battle(id)
            .unwrap_or_else(|| panic!("{kind:?}: не realtime"));
        assert_eq!(
            rt.ground().is_some_and(|n| !n.landings.is_empty()),
            kind == BattleKind::RiverCross
        );
        assert_eq!(rt.wall.is_some(), kind == BattleKind::TownAssault);
        assert!(rt.squads.iter().any(|s| s.side == Side::Defender));
        w.fight_deploy(id);
        let mut secs = 0;
        while secs < 1200 && w.armies.battles.contains_key(&id) {
            if w.rt_battle(id).is_some() {
                attack_all(&mut w, id);
            }
            w.advance(t(), 1000);
            secs += 1;
        }
        assert!(
            !w.armies.battles.contains_key(&id),
            "{kind:?} не кончился за {secs} с"
        );
        let r = w.combat.reports.last().unwrap();
        assert_eq!(r.winner, Side::Attacker, "{kind:?}: {r:?}");
        assert!(w.sieges.works.is_empty(), "{kind:?}: работы закрыты");
    }
}

/// `x:566690`, `x:559ea0` (Q38): подмога защитникам штурма выходит внутри города, как и те, кто был там с начала боя:
/// пехота — на стену, конница и маршал — за воротами.
#[test]
fn help_to_the_defenders_enters_inside_the_town() {
    let t = t();
    let (mut w, id) = at_paris(BattleKind::TownAssault, &["palisade"], &[]);
    w.fight_deploy(id);
    w.advance(t, 5_000);
    let paris = w.armies.battles[&id].province;
    let tag = RebelTag {
        against: w.provinces[paris as usize - 1].owner.unwrap(),
        loyalist: false,
        famous: false,
        patron: None,
    };
    let help = w.spawn_rebel_army(t, paris, 2, tag).unwrap();
    add_squads(&mut w, help, &["archer", "swordsman", "feudal knight"]);
    let from = w.rt_battle(id).unwrap().squads.len();
    w.join_battle(t, id, help, Side::Defender).unwrap();
    w.advance(t, 100);
    let rt = w.rt_battle(id).unwrap();
    let c = castle(&rt.map).unwrap();
    let new = &rt.squads[from..];
    assert!(new.len() >= 4 && new.iter().all(|s| s.army == Some(help)));
    for s in new {
        let foot = !t.battle.rt(s.unit).mounted && !s.guard;
        assert_eq!(s.up, foot, "{}", t.army.def(s.unit).id);
        // конница — за воротами или за проломом: в глубине от ближнего прохода
        let way = (c.breaches.iter().map(|b| b[1]))
            .chain([c.gate])
            .map(|n| &c.pieces[n])
            .min_by_key(|p| p.pos.dist(s.pos))
            .unwrap();
        let far = (s.pos - way.pos).dot(way.out());
        assert!(s.up || far < 0, "{}: перед стеной", t.army.def(s.unit).id);
    }
}

/// `x:5684b0`, `x:566690`: в поле подмога выходит с той стороны, откуда подошла на карте мира, — в четверти поля
/// от середины, лицом к ней.
#[test]
fn help_enters_the_field_from_where_it_came() {
    let t = t();
    // [куда сдвинута армия от боя по оси «нападающий → защитник», поперёк неё вправо]
    for (along, right) in [(-1, 0), (0, 1), (0, -1), (1, 1)] {
        let (mut w, id) = at_paris(BattleKind::OpenField, &[], &[]);
        w.fight_deploy(id);
        w.advance(t, 1000);
        let b = w.armies.battles[&id].clone();
        let (a, d) = (b.attackers[0], b.defenders[0]);
        let at = w.armies.get(a).unwrap().pos;
        w.armies.armies.get_mut(&d).unwrap().pos = [at[0] + 20 * MPX, at[1]];
        let tag = RebelTag {
            against: b.defender_kingdom.unwrap_or(0),
            loyalist: false,
            famous: false,
            patron: None,
        };
        let help = w.spawn_rebel_army(t, b.province, 2, tag).unwrap();
        w.armies.armies.get_mut(&help).unwrap().pos = [
            at[0] + 10 * MPX + along * 60 * MPX,
            at[1] + right * 60 * MPX,
        ];
        let from = w.rt_battle(id).unwrap().squads.len();
        w.join_battle(t, id, help, Side::Defender).unwrap();
        w.advance(t, 100);
        let rt = w.rt_battle(id).unwrap();
        let new = &rt.squads[from..];
        assert!(new.len() >= 2);
        let mid = P::new(rt.size.x / 2, rt.size.y / 2);
        let want = P::new(along, right).unit().unwrap();
        for s in new {
            let v = s.pos - mid;
            let l = v.norm();
            assert!(
                (rt.size.x / 6..rt.size.x / 2).contains(&l),
                "{along} {right}: {l}"
            );
            assert!(v.dot(want) > l * DIR * 8 / 10, "{along} {right}: {v:?}");
            assert!(s.face.dot(want) < 0, "лицом к середине");
        }
    }
}

/// Нападение на лагерь: защитники — в палатках карты, каждый в своей, маршал — в `tent_noble`; к началу боя
/// ИИ их поднимает, когда враг близко.
#[test]
fn camp_defenders_sleep_in_the_tents() {
    for (kind, pct) in [
        (BattleKind::CampAssault, 50),
        (BattleKind::FortifiedCampAssault, -33),
    ] {
        let (mut w, id) = at_paris(kind, &[], &[]);
        let rt = w.rt_battle(id).unwrap();
        let tents = crate::sim::battle_nav::tents(&rt.map);
        assert!(tents.len() >= 12);
        let mut seen = std::collections::BTreeSet::new();
        for s in rt.squads.iter().filter(|s| !s.tower) {
            if s.side == Side::Attacker {
                assert_eq!((s.ctx.kind_pct, s.tent), (pct, None));
                continue;
            }
            let n = tents.iter().position(|x| Some(x.pos) == s.tent).unwrap();
            assert!(s.camped && seen.insert(n), "{kind:?}: палатка {n}");
            assert!(!s.guard || tents[n].noble);
            assert!(s.pos.dist(tents[n].pos) <= 64 * PX, "{kind:?}: {:?}", s.pos);
        }
        assert!(!seen.is_empty());
        w.fight_deploy(id);
        for _ in 0..240 {
            if w.rt_battle(id).is_none_or(|rt| {
                rt.squads
                    .iter()
                    .any(|s| s.side == Side::Defender && !s.camped)
            }) {
                break;
            }
            attack_all(&mut w, id);
            w.advance(t(), 1000);
        }
        assert!(w.rt_battle(id).is_none_or(|rt| {
            rt.squads
                .iter()
                .any(|s| s.side == Side::Defender && !s.camped)
        }));
    }
}

/// Стена держит, пока цела: внутрь — только проломом, воротами или по лестнице.
#[test]
fn wall_is_crossed_only_through_openings() {
    let t = t();
    let (mut w, id) = at_paris(
        BattleKind::TownAssault,
        &["palisade", "stone wall"],
        &["catapult", "catapult"],
    );
    let wall = w.rt_battle(id).unwrap().wall.clone().unwrap();
    assert!(wall.openings.is_empty());
    assert!(wall.bombard.is_some());
    w.fight_deploy(id);
    let inside = |rt: &RtBattle| {
        let nav = rt.ground().expect("сетка карты");
        rt.men
            .iter()
            .filter(|m| rt.squads[m.squad as usize].side == Side::Attacker)
            .filter(|m| !m.up && nav.inside(m.pos))
            .count()
    };
    let mut breached = false;
    for _ in 0..6000 {
        w.advance(t, 100);
        let Some(rt) = w.rt_battle(id) else { break };
        let open = !rt.wall.as_ref().unwrap().openings.is_empty();
        breached |= open;
        if !breached {
            assert_eq!(inside(rt), 0, "сквозь целую стену не ходят");
        }
        let nav = rt.ground().unwrap();
        let out = |s: &RtSquad| {
            s.side == Side::Defender && s.status == Status::Idle && !s.up && !nav.inside(s.pos)
        };
        assert!(!rt.squads.iter().any(out), "гарнизон отходит в город");
        if rt.tick % 10 == 0 {
            attack_all(&mut w, id);
        }
    }
    assert!(breached, "катапульты делают пролом");
    assert!(!w.armies.battles.contains_key(&id), "штурм кончился");
    assert_eq!(w.combat.reports.last().unwrap().winner, Side::Attacker);
}

fn wall_of(slug: &str, openings: Vec<Opening>) -> Wall {
    let g = castle(slug).unwrap().gate_piece();
    Wall {
        gate: g.pos,
        gate_out: g.out(),
        openings,
        bombard: None,
        ladders: vec![],
    }
}

/// Кольцо каждой карты `castle assault` замкнуто; каждый проход его открывает, лестница — только пешим.
#[test]
fn castle_rings_open_only_where_they_should() {
    let maps: Vec<_> = battle_maps()
        .iter()
        .filter(|m| m.kind == "castle assault")
        .collect();
    assert_eq!(maps.len(), 7);
    for m in maps {
        let slug = m.slug.as_str();
        let c = castle(slug).unwrap_or_else(|| panic!("{slug}: нет кольца"));
        assert!(c.breaches.len() >= 6, "{slug}: {}", c.breaches.len());
        let gate = c.gate_piece();
        let out = P::new(c.west() - 600 * PX, gate.pos.y);
        let all = [Pass::Foot, Pass::Heavy, Pass::Town];
        // за воротами, на площади
        let town = |n: &Nav| {
            let p = gate.pos - gate.out().along(200 * PX);
            n.near((p, false), Pass::Town, 0, Some(true))
                .map(|p| (p, false))
                .unwrap_or_else(|| panic!("{slug}: негде стоять"))
        };
        let joined = |n: &Nav, p: Pass| {
            let z = n.zone((out, false), p);
            z != 0 && z == n.zone(town(n), p)
        };
        let shut = Nav::build(slug, Some(&wall_of(slug, vec![]))).unwrap();
        assert!(!shut.inside(out) && shut.inside(town(&shut).0));
        assert_eq!(
            all.map(|p| joined(&shut, p)),
            [false, false, true],
            "{slug}: целая стена"
        );
        let hole = |kind, i: usize, half| {
            let p = &c.pieces[i];
            let o = Opening {
                pos: p.pos,
                out: p.out(),
                half: half * PX,
                kind,
            };
            Nav::build(slug, Some(&wall_of(slug, vec![o]))).unwrap()
        };
        let n = hole(OpeningKind::Gate, c.gate, 40);
        assert_eq!(all.map(|p| joined(&n, p)), [true; 3], "{slug}: ворота");
        for (k, b) in c.breaches.iter().take(6).enumerate() {
            let n = hole(OpeningKind::Breach, b[1], 72);
            assert_eq!(all.map(|p| joined(&n, p)), [true; 3], "{slug}: пролом {k}");
            assert!(
                !n.path((out, false), town(&n), Pass::Heavy, 40_000)
                    .is_empty(),
                "{slug}: пути через пролом {k} нет"
            );
        }
        let spots = ladder_spots(slug, c);
        assert_eq!(spots.len(), 8, "{slug}: лестницы");
        for i in spots {
            let n = hole(OpeningKind::Ladder, i, 12);
            assert_eq!(
                all.map(|p| joined(&n, p)),
                [true, false, true],
                "{slug}: лестница у куска {i}"
            );
        }
    }
}

/// Поле штурма: целая стена `castle_arab_1` с лестницами у неё или без.
fn castle_field(openings: Vec<Opening>) -> RtBattle {
    let mut rt = RtBattle::new(10240);
    rt.map = "castle_arab_1".into();
    rt.diamond = true;
    rt.wall = Some(wall_of(&rt.map, openings));
    rt.defends = Some(Side::Defender);
    rt.nav_sync();
    rt
}

fn opening(n: usize, half: i64, kind: OpeningKind) -> Opening {
    let c = castle("castle_arab_1").unwrap();
    Opening {
        pos: c.pieces[n].pos,
        out: c.pieces[n].out(),
        half: half * PX,
        kind,
    }
}

/// По стене ходят верхом и сходят внутрь города лестницей; обрушенный кусок губит стоящих на нём (VM).
#[test]
fn garrison_walks_the_wall_and_dies_with_it() {
    let bt = &t().battle;
    let mut rt = castle_field(vec![]);
    let c = castle(&rt.map).unwrap();
    let from = c.front[0];
    let a = c.pieces[from].pos;
    let to = c.front.iter().map(|&n| c.pieces[n].pos);
    let b = to
        .filter(|p| (400 * PX..700 * PX).contains(&p.dist(a)))
        .min_by_key(|p| p.dist(a))
        .expect("кусок стены поодаль");
    let i = squad(&mut rt, Side::Defender, "archer", 20, a.x / PX, a.y / PX);
    rt.set_post(bt, i, a, c.pieces[from].out());
    assert!(rt.squads[i].up && rt.men_of(i).all(|m| rt.men[m].up));
    rt.order_move(bt, i, b, None, false);
    run(&mut rt, 900, |r| {
        let nav = r.ground().unwrap();
        let on = |m: usize| r.men[m].up && nav.deck(r.men[m].pos);
        assert!(r.men_of(i).all(on), "с настила не сходят");
        r.tick > 1 && r.squads[i].order == Order::None
    });
    assert!(rt.squads[i].pos.dist(b) < 100 * PX, "дошли поверху");
    // в город
    let inside = a - c.pieces[from].out().along(500 * PX);
    let who = Pass::Town;
    let inside = rt
        .ground()
        .unwrap()
        .near((inside, false), who, 0, Some(true));
    rt.order_move(bt, i, inside.unwrap(), None, false);
    run(&mut rt, 1500, |r| {
        r.tick > 1 && r.squads[i].order == Order::None
    });
    assert!(
        !rt.squads[i].up && rt.men_of(i).all(|m| !rt.men[m].up),
        "сошли"
    );
    assert_eq!(rt.squads[i].alive, 20);
    // второй отряд — на куске, который рушат
    let k = squad(&mut rt, Side::Defender, "archer", 20, a.x / PX, a.y / PX);
    rt.set_post(bt, k, a, c.pieces[from].out());
    rt.wall = Some(wall_of(
        &rt.map,
        vec![opening(from, 72, OpeningKind::Breach)],
    ));
    run(&mut rt, 3, |_| false);
    assert!(rt.squads[k].alive < 20, "стена рухнула — на ней гибнут");
    assert_eq!(rt.squads[i].alive, 20, "внизу целы");
}

/// Пехота обороны встаёт на стену и держит верх лестниц; осаждающие лезут по лестницам, конница — нет
/// (`x:6abc60`, `x:6a7e80`).
#[test]
fn ladders_draw_both_sides() {
    let c = castle("castle_arab_1").unwrap();
    let spots = ladder_spots("castle_arab_1", c);
    let up = spots.iter().map(|&n| opening(n, 12, OpeningKind::Ladder));
    let mut rt = castle_field(up.collect());
    let at = c.pieces[spots[0]].pos;
    let out = c.pieces[spots[0]].out();
    let foot = at + out.along(1200 * PX);
    let mut mk = |side, unit: &str, p: P| {
        let i = squad(&mut rt, side, unit, 30, p.x / PX, p.y / PX);
        rt.squads[i].player = false;
        i
    };
    let climb = mk(Side::Attacker, "swordsman", foot);
    let horse = mk(Side::Attacker, "cavalry", foot + out.along(300 * PX));
    let hold = mk(Side::Defender, "swordsman", at - out.along(500 * PX));
    let (mut on_top, mut held) = (false, false);
    run(&mut rt, 1200, |r| {
        let nav = r.ground().unwrap();
        on_top |= r.men_of(climb).any(|m| r.men[m].up);
        held |= r.squads[hold].up;
        let rides = |m: usize| r.men[m].up || nav.inside(r.men[m].pos);
        assert!(!r.men_of(horse).any(rides), "конница по лестнице не лезет");
        on_top && held
    });
    assert!(on_top, "штурмующие на стене");
    assert!(held, "оборона поднялась к лестницам");
}

/// Вылазка (`x:6a9bd0`): целую стену ИИ города покидает только с перевесом больше 24 %.
#[test]
fn garrison_sallies_only_with_an_edge() {
    for (squads, goes) in [(1, false), (3, true)] {
        let mut rt = castle_field(vec![]);
        let c = castle(&rt.map).unwrap();
        let gate = c.gate_piece();
        let (at, out) = (gate.pos, gate.out());
        let p = at + out.along(900 * PX);
        squad(&mut rt, Side::Attacker, "swordsman", 30, p.x / PX, p.y / PX);
        let q = at - out.along(400 * PX);
        let ours: Vec<usize> = (0..squads)
            .map(|k| ai_squad(&mut rt, "swordsman", 30, q.x / PX, q.y / PX + k * 80, false))
            .collect();
        run(&mut rt, 600, |r| {
            let nav = r.ground().unwrap();
            ours.iter()
                .any(|&i| !r.squads[i].up && !nav.inside(r.squads[i].pos))
        });
        let nav = rt.ground().unwrap();
        let left = ours
            .iter()
            .any(|&i| !rt.squads[i].up && !nav.inside(rt.squads[i].pos));
        assert_eq!((rt.sally, left), (goes, goes), "отрядов {squads}");
    }
}

/// Идущие рядом свои расходятся: перескок отряда вбок и вперёд вместе с бойцами (`x:694280`).
#[test]
fn friends_on_the_march_step_aside() {
    let bt = &t().battle;
    let mut rt = RtBattle::new(10240);
    let a = squad(&mut rt, Side::Attacker, "swordsman", 30, 2000, 5000);
    let b = squad(&mut rt, Side::Attacker, "swordsman", 30, 2010, 5010);
    for i in [a, b] {
        rt.order_move(bt, i, P::px(6000, 5000), None, false);
    }
    run(&mut rt, 200, |_| false);
    let d = rt.squads[a].pos.dist(rt.squads[b].pos);
    assert!(d >= 90 * PX, "расстояние {} px", d / PX);
    for i in [a, b] {
        let s = &rt.squads[i];
        let far = |m: usize| rt.men[m].pos.dist(s.slot_pos(rt.men[m].slot as usize));
        assert!(rt.men_of(i).all(|m| far(m) < 120 * PX), "бойцы — с отрядом");
    }
}

/// Великая держава (`x:574030`, `x:5722f0`): враг ИИ из первой пятёрки бьёт слабее — × 100 / (100 + %),
/// остальные и держава игрока прибавки не имеют.
#[test]
fn great_nations_are_harder_to_hurt() {
    let t = t();
    let (mut w, id, a, b) = led_field();
    let (us, foe) = (
        w.armies.get(a).unwrap().kingdom().unwrap(),
        w.armies.get(b).unwrap().kingdom().unwrap(),
    );
    let pct = |w: &SimWorld, side: Side| {
        let rt = w.rt_battle(id).unwrap();
        rt.squads
            .iter()
            .find(|s| s.side == side)
            .unwrap()
            .ctx
            .kind_pct
    };
    let bonus = w.ai_difficulty(t).great_nation_defence_bonus;
    assert!(bonus > 0);
    for rank in [1, 9] {
        let r = &mut w.diplomacy.power.ratings;
        r.resize(40, 0);
        for (k, v) in r.iter_mut().enumerate() {
            *v = 1000 - k as i64;
        }
        r[foe] = if rank == 1 { 9000 } else { 0 };
        r[us] = 8000;
        w.advance(t, 1100);
        let want = if rank == 1 {
            10_000 / (100 + bonus) - 100
        } else {
            0
        };
        assert_eq!(pct(&w, Side::Attacker), want, "место {rank}");
        assert_eq!(pct(&w, Side::Defender), 0, "игроку прибавки нет");
    }
}

/// Дом на прямой обходят: ни одного бойца на занятой клетке, отряд дошёл.
#[test]
fn squads_walk_around_houses() {
    let slug = "castle_2_8";
    let nav = Nav::build(slug, None).unwrap();
    let c = castle(slug).unwrap();
    // прямая сквозь город, на которой стоят дома
    let (a, b) = (0..40)
        .map(|k| c.center.y + (k - 20) * 40 * PX)
        .map(|y| {
            (
                P::new(c.center.x - 1500 * PX, y),
                P::new(c.center.x + 1500 * PX, y),
            )
        })
        .find(|&(a, b)| {
            let z = |p| nav.zone((p, false), Pass::Foot);
            z(a) != 0 && z(a) == z(b) && !nav.clear(a, b, false, Pass::Foot)
        })
        .expect("в городе есть дома");
    let mut rt = RtBattle::new(10240);
    rt.map = slug.into();
    rt.nav_sync();
    let i = squad(&mut rt, Side::Attacker, "swordsman", 25, a.x / PX, a.y / PX);
    let far = (b - a).x;
    rt.order_move(&t().battle, i, b, None, false);
    let mut stuck = 0;
    run(&mut rt, 3000, |rt| {
        let bad = rt.men.iter().filter(|m| !nav.free(m.spot(), Pass::Foot));
        stuck += bad.count();
        rt.squads[i].order == Order::None
    });
    assert_eq!(stuck, 0, "по домам не ходят");
    let end = rt.squads[i].pos.dist(b);
    assert!(end < 120 * PX, "не дошёл {} px из {}", end / PX, far / PX);
}

/// Переправа: отряд плывёт на плоту 50 px/с, бойцы стоят на своих местах плота; сходит у места высадки, плот
/// остаётся; назад пускает только отход.
#[test]
fn rafts_carry_the_crossing() {
    let bt = &t().battle;
    let mut rt = RtBattle::new(8192);
    rt.map = "river_crossing_2".into();
    rt.axis = P::new(0, -DIR);
    rt.nav_sync();
    let a = squad(&mut rt, Side::Attacker, "swordsman", 30, 4000, 6400);
    assert!(rt.in_water(rt.squads[a].pos));
    // расстановка: плот под отрядом сразу и переезжает с ним
    rt.place(bt, a, P::px(4000, 6350), None);
    assert_eq!((rt.rafts.len(), rt.rafts[0].squad), (1, Some(a as u16)));
    rt.place(bt, a, P::px(4000, 6400), None);
    assert_eq!((rt.rafts.len(), rt.rafts[0].pos), (1, rt.squads[a].pos));
    assert!(
        rt.men_of(a)
            .all(|m| { rt.men[m].pos.dist(rt.rafts[0].pos) < 90 * PX })
    );
    rt.order_move(bt, a, P::px(4000, 4300), None, false);
    run(&mut rt, 10, |_| false);
    assert_eq!(rt.rafts.len(), 1);
    let (y, t0) = (rt.squads[a].pos.y, rt.now());
    run(&mut rt, 100, |rt| {
        let s = &rt.squads[a];
        for m in rt.men_of(a) {
            let x = &rt.men[m];
            assert!(
                x.pos.dist(s.slot_pos(x.slot as usize)) <= 8 * PX,
                "боец на месте"
            );
            assert!(x.pos.dist(rt.rafts[0].pos) < 90 * PX, "все на плоту");
        }
        false
    });
    let v = (y - rt.squads[a].pos.y) / PX * 1000 / (rt.now() - t0) as i64;
    assert!((40..=51).contains(&v), "плот {v} px/с");
    run(&mut rt, 1200, |rt| rt.squads[a].order == Order::None);
    let s = &rt.squads[a];
    assert!(s.pos.dist(P::px(4000, 4300)) < 100 * PX, "{:?}", s.pos);
    assert!(rt.men_of(a).all(|m| !rt.in_water(rt.men[m].pos)));
    assert_eq!(
        (rt.rafts.len(), rt.rafts[0].squad),
        (1, None),
        "плот у берега"
    );
    assert!(rt.in_water(rt.rafts[0].pos));
    // своей волей на воду не вернуться
    rt.order_move(bt, a, P::px(4000, 6400), None, false);
    run(&mut rt, 400, |rt| rt.squads[a].order == Order::None);
    assert!(!rt.in_water(rt.squads[a].pos));
    // бегут — к плоту
    rt.flee(a);
    run(&mut rt, 1500, |rt| rt.rafts[0].squad == Some(a as u16));
    assert_eq!(rt.rafts[0].squad, Some(a as u16));
    run(&mut rt, 1500, |rt| !rt.squads[a].status.on_field());
    assert_eq!(rt.squads[a].status, Status::Gone);
}

/// Поле боя мира — ромб в квадрате `size`: никто не выходит за край, беглецы уходят через ближнюю
/// сторону ромба, а не через угол квадрата.
#[test]
fn the_field_is_a_diamond() {
    let mut rt = RtBattle::new(4000);
    rt.diamond = true;
    let c = 2000 * PX;
    let out = |p: P| (p.x - c).abs() + (p.y - c).abs() - c;
    assert!(out(rt.inside(P::px(100, 100), 0)) <= 0);
    assert_eq!(rt.inside(P::px(1500, 2100), 0), P::px(1500, 2100));
    let i = squad(&mut rt, Side::Attacker, "swordsman", 30, 1500, 1000);
    squad(&mut rt, Side::Defender, "swordsman", 30, 3000, 2000);
    rt.flee(i);
    // край ромба на высоте y = 1000 — x = 1000
    assert!((rt.squads[i].away.x - 1000 * PX).abs() < 3 * PX);
    run(&mut rt, 600, |rt| {
        assert!(
            rt.men
                .iter()
                .filter(|m| m.alive())
                .all(|m| out(m.pos) <= PX)
        );
        rt.squads[i].status == Status::Gone
    });
    assert_eq!(rt.squads[i].status, Status::Gone);
}

/// Карты боя — шаблоны оригинала: размеры из `map.ini`, у переправы жива только `river crossing 2` (8192),
/// южные провинции воюют на арабских полях.
#[test]
fn battle_maps_come_from_the_templates() {
    let pick = |kind, province: &str, squads, n| {
        pick_map(
            kind,
            province,
            squads,
            &mut SimRng::stream(1, Stream::BattleMap, n),
        )
    };
    let count = |size| battle_maps().iter().filter(|m| m.size == size).count();
    assert_eq!(
        (count(10240), count(9216), count(8192), count(6144)),
        (45, 6, 1, 0)
    );
    let mut seen = std::collections::BTreeSet::new();
    for n in 0..200 {
        let m = pick(BattleKind::OpenField, "Paris", 9, n);
        assert_eq!(
            (
                m.kind.as_str(),
                m.region.as_str(),
                m.climate.as_str(),
                m.size
            ),
            ("open field", "", "", 10240)
        );
        seen.insert(m.slug.clone());
        assert_eq!(pick(BattleKind::RiverCross, "Paris", 9, n).size, 8192);
        assert_eq!(
            pick(BattleKind::CampAssault, "Paris", 1, n).name,
            "camp attack1_1"
        );
    }
    assert!(seen.len() > 10, "карты разные: {seen:?}");
    // город: ближайший уровень карты; климат юга — арабский замок
    assert_eq!(
        pick(BattleKind::TownAssault, "Paris", 1, 0).slug,
        "castle_1"
    );
    let big = pick(BattleKind::TownAssault, "Paris", 40, 0);
    assert_eq!(big.kind, "castle assault");
    let most = battle_maps().iter().filter(|m| m.kind == "castle assault");
    assert_eq!(big.level, most.map(|m| m.level).max().unwrap());
    let south = battle_maps()
        .iter()
        .filter(|m| m.drawn && m.climate == "desert")
        .count();
    assert_eq!(south, 3);
}

// ---------------------------------------------------------------------------------------------
// сверка с живым боем в VM (`docs/calibration/battle-rt/`, `tools/mem/battle_rt_fixture.py`)
// ---------------------------------------------------------------------------------------------

/// Армии живого боя: 0 — ИИ, 1 — игрок, который не даёт приказов. Поле голое, если карты нет ни в `map`, ни в записи.
fn vm_setup(json: &str, siege: bool, map: &str) -> RtBattle {
    let v: serde_json::Value = serde_json::from_str(json).expect("запись боя");
    let int = |x: &serde_json::Value| x.as_i64().unwrap_or(0);
    let bt = &t().battle;
    let mut rt = RtBattle::new(10240);
    rt.diamond = true;
    let map = match map {
        "" => v["map"].as_str().unwrap_or(""),
        x => x,
    };
    if !map.is_empty() {
        rt.map = map.into();
        rt.nav_sync();
    }
    // запись с самого начала боя
    if v["start"].as_bool() == Some(true) {
        rt.calm = CALM_TICKS;
    }
    if siege {
        rt.map = "castle_arab_1".into();
        let c = castle(&rt.map).unwrap();
        let mut wall = wall_of(&rt.map, vec![]);
        for n in ladder_spots(&rt.map, c) {
            wall.ladders.push((c.pieces[n].pos, c.pieces[n].out()));
        }
        rt.wall = Some(wall);
        rt.nav_sync();
    }
    // мост пишет отряды с последнего созданного, а порядок задач ИИ — с первого
    let mut sq: Vec<_> = v["squads"].as_array().expect("отряды").iter().collect();
    sq.reverse();
    for &s in &sq {
        // в поле запись начата с армии ИИ, у штурма первой — оборона игрока
        let ai = (int(&s["army"]) == 0) != siege;
        let guard = s["marshal"].as_bool().unwrap_or(false);
        let unit = t().army.u(s["unit"].as_str().expect("род"));
        rt.add_squad(
            bt,
            NewSquad {
                side: if ai { Side::Attacker } else { Side::Defender },
                unit,
                level: int(&s["level"]) as u8,
                men: int(&s["men"]) as u32,
                army: Some(if ai { 1 } else { 2 }),
                player: !ai,
                guard,
                king: false,
                prince: false,
                tower: false,
                engine: ai && int(&s["morale"]) == 0,
                pos: P::px(int(&s["x"]), int(&s["y"])),
                face: match s["face"].as_f64().map(f64::to_radians) {
                    Some(a) => P::new((a.cos() * DIR as f64) as i64, (a.sin() * DIR as f64) as i64),
                    None => P::new(if ai != siege { -DIR } else { DIR }, 0),
                },
                ctx: SquadCtx {
                    morale: int(&s["morale"]),
                    ..Default::default()
                },
            },
        );
    }
    if siege {
        for (i, s) in sq.iter().enumerate().filter(|(_, s)| int(&s["layer"]) > 0) {
            let at = P::px(int(&s["x"]), int(&s["y"]));
            let out = (at - castle(&rt.map).unwrap().center).unit().unwrap();
            rt.set_post(bt, i, at, out);
        }
        // башни замка (`CTower`) — последними: номера отрядов те же
        for at in v["towers"].as_array().into_iter().flatten() {
            let pos = P::px(int(&at[0]), int(&at[1]));
            let out = (pos - castle(&rt.map).unwrap().center).unit().unwrap();
            let i = rt.add_squad(
                bt,
                NewSquad {
                    side: Side::Defender,
                    unit: bt.tower.expect("башня"),
                    level: 0,
                    men: 1,
                    army: None,
                    player: true,
                    guard: false,
                    king: false,
                    prince: false,
                    tower: true,
                    engine: false,
                    pos,
                    face: out,
                    ctx: SquadCtx::default(),
                },
            );
            rt.men[rt.squads[i].first as usize].pos = pos;
        }
    }
    // запись начата на ходу: у отрядов ИИ уже есть цели
    for (i, s) in sq.iter().enumerate() {
        if let (false, Some(j)) = (rt.squads[i].player, s["target"].as_u64()) {
            let j = sq.len() - 1 - j as usize;
            rt.squads[i].duty = Some(j as u16);
            rt.order_attack(bt, i, j, false);
        }
    }
    rt
}

fn vm_battle(
    json: &str,
    siege: bool,
    seed: u64,
    ticks: u64,
) -> (RtBattle, Vec<[i64; 3]>, Vec<[i64; 3]>) {
    let track: Option<Vec<usize>> = std::env::var("KOH_TRACK")
        .ok()
        .map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect());
    let v: serde_json::Value = serde_json::from_str(json).expect("запись боя");
    let int = |x: &serde_json::Value| x.as_i64().unwrap_or(0);
    let bt = &t().battle;
    let mut rt = vm_setup(json, siege, "");
    let row = |x: &serde_json::Value| [int(&x[0]), int(&x[1]), int(&x[2])];
    let vm: Vec<[i64; 3]> = v["curve"]
        .as_array()
        .expect("потери")
        .iter()
        .map(row)
        .collect();
    let mut us = Vec::new();
    let mut gone = [false; 2];
    for k in 0..ticks {
        if k % 10 == 0 {
            let men = |side: Side| {
                rt.squads
                    .iter()
                    .filter(|s| s.side == side && !s.tower && s.status.active())
                    .map(|s| s.alive as i64)
                    .sum()
            };
            us.push([k as i64 / 10, men(Side::Attacker), men(Side::Defender)]);
        }
        if let Some(tr) = &track
            && seed == 1
            && k % 100 == 0
        {
            for &n in tr.iter().filter(|&&n| n < rt.squads.len()) {
                let of = |i: usize| rt.squads.iter().filter(|s| !s.tower).count() - 1 - i;
                let i = of(n);
                let s = &rt.squads[i];
                println!(
                    "{:3} [{n}]{} {:?} n{} {:?} ход {} враг {:?} вын {} мораль {} ({},{})",
                    k / 10,
                    if s.up { "^" } else { "" },
                    t().army.def(s.unit).id,
                    s.alive,
                    s.status,
                    s.gait,
                    s.enemy.map(|e| of(e as usize)),
                    s.stamina,
                    s.morale,
                    s.pos.x / PX,
                    s.pos.y / PX
                );
            }
        }
        // требушет игры на 74-й секунде рушит башню с ополчением
        if siege && k == 741 {
            let mut wall = rt.wall.clone().unwrap();
            let c = castle(&rt.map).unwrap();
            let at = P::px(3988, 4852);
            let p = c.pieces.iter().min_by_key(|p| p.pos.dist(at)).unwrap();
            wall.openings.push(Opening {
                pos: p.pos,
                out: (p.pos - c.center).unit().unwrap(),
                half: 72 * PX,
                kind: OpeningKind::Breach,
            });
            rt.wall = Some(wall);
        }
        // лестницы у стены на 45-й секунде, как в мосте
        if siege && k == 450 {
            let c = castle(&rt.map).unwrap();
            let up = |n: usize| Opening {
                pos: c.pieces[n].pos,
                out: c.pieces[n].out(),
                half: 12 * PX,
                kind: OpeningKind::Ladder,
            };
            let ladders = ladder_spots(&rt.map, c).into_iter().map(up).collect();
            rt.wall = Some(wall_of(&rt.map, ladders));
        }
        rt.step(&RtEnv {
            bt,
            seed,
            battle: 1,
            forest: false,
            height: 0,
        });
        // пал маршал — армия уходит с поля
        for (a, g) in gone.iter_mut().enumerate() {
            let army = a as ArmyId + 1;
            let fallen = rt.squads.iter().any(|s| {
                s.guard && s.army == Some(army) && !s.status.active() && s.status != Status::Fleeing
            });
            if fallen && !*g {
                *g = true;
                rt.army_leaves(army);
            }
        }
    }
    (rt, vm, us)
}

const VM_FIELD_1: &str = include_str!("../../docs/calibration/battle-rt/field-idle-1.json");

/// `cargo test vm_curves -- --ignored --nocapture`: потери по времени рядом с оригиналом.
#[test]
#[ignore = "печатает кривые потерь для сверки"]
fn vm_curves() {
    let second = include_str!("../../docs/calibration/battle-rt/field-idle-2.json");
    let siege = include_str!("../../docs/calibration/battle-rt/siege-idle-1.json");
    for (name, json, wall) in [
        ("поле 1", VM_FIELD_1, false),
        ("поле 2", second, false),
        ("штурм", siege, true),
    ] {
        let runs: Vec<_> = (1..=4).map(|s| vm_battle(json, wall, s, 2400)).collect();
        println!("{name}: сек |  VM: ИИ игрок | у нас, 4 зерна");
        for k in 0..48 {
            let at = k as i64 * 5;
            let vm = runs[0].1.iter().rfind(|r| r[0] <= at).unwrap();
            let (ai, own) = if wall { (vm[2], vm[1]) } else { (vm[1], vm[2]) };
            let us: Vec<String> = runs
                .iter()
                .map(|r| format!("{:4} {:4}", r.2[at as usize][1], r.2[at as usize][2]))
                .collect();
            println!("{at:3} | {ai:4} {own:4} | {}", us.join(" | "));
        }
    }
}

/// `cargo test siege_remainder -- --ignored --nocapture`: штурм против VM, 20 зёрен, в секунды самой записи — её шаг 5 с,
/// и между 71-й и 76-й падает башня: «на 75-й» сравнивать нельзя.
#[test]
#[ignore = "печатает замер штурма"]
fn siege_remainder() {
    let json = include_str!("../../docs/calibration/battle-rt/siege-idle-1.json");
    let runs: Vec<_> = (1..=20).map(|s| vm_battle(json, true, s, 2500).2).collect();
    let v: serde_json::Value = serde_json::from_str(json).unwrap();
    let (mut miss, mut n) = ([0f64; 2], 0f64);
    println!("сек |  VM: ИИ игрок | у нас, среднее (крайние)");
    for vm in v["curve"].as_array().unwrap() {
        let vm: Vec<i64> = vm
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_i64().unwrap())
            .collect();
        let col = |k: usize| {
            let mut x: Vec<i64> = runs.iter().map(|r| r[vm[0] as usize][k]).collect();
            x.sort_unstable();
            (x.iter().sum::<i64>() / 20, x[0], x[19])
        };
        let (a, d) = (col(1), col(2));
        println!(
            "{:3} | {:4} {:4} | {:3} ({}…{}) | {:3} ({}…{})",
            vm[0], vm[2], vm[1], a.0, a.1, a.2, d.0, d.1, d.2
        );
        if vm[0] > 50 {
            miss[0] += ((a.0 - vm[2]) as f64).powi(2);
            miss[1] += ((d.0 - vm[1]) as f64).powi(2);
            n += 1.;
        }
    }
    let mut ends: Vec<i64> = runs
        .iter()
        .map(|r| {
            r.iter()
                .find(|x| x[2] == 0 || x[1] == 0)
                .map_or(999, |x| x[0])
        })
        .collect();
    ends.sort_unstable();
    let won = runs.iter().filter(|r| r.last().unwrap()[2] == 0).count();
    println!(
        "отклонение после 50-й с: ИИ {:.0}, игрок {:.0}; конец {ends:?}, город взят в {won} из 20",
        (miss[0] / n).sqrt(),
        (miss[1] / n).sqrt()
    );
}

/// `cargo test field_remainder -- --ignored --nocapture`: чем поле расходится с VM — разброс зёрен, обходы,
/// повороты, удары в бок и тыл, настоящие карты. Замер Q33, 20 зёрен.
#[test]
#[ignore = "печатает замер остатка поля"]
fn field_remainder() {
    let second = include_str!("../../docs/calibration/battle-rt/field-idle-2.json");
    let bt = &t().battle;
    let maps = ["field_1", "field_16", "field_20_plain", "field_5"];
    for (name, json, at) in [
        ("поле 1", VM_FIELD_1, [850, 1250]),
        ("поле 2", second, [800, 1000]),
    ] {
        println!(
            "{name}: люди ИИ / игрока на {}-й и {}-й с",
            at[0] / 10,
            at[1] / 10
        );
        for mode in 0..3 {
            let mut men: [[Vec<i64>; 2]; 2] = Default::default();
            // то же через 30 с после первой потери: сдвиг начала боя сюда не входит
            let mut since: [Vec<i64>; 2] = Default::default();
            let (mut first, mut detours, mut leaps, mut leap_px) = (0, 0, 0, 0);
            let mut from = [[0u64; 4]; 2];
            for seed in 1..=20u64 {
                let map = if mode == 2 {
                    maps[seed as usize % 4]
                } else {
                    ""
                };
                let mut rt = vm_setup(json, false, map);
                let count = |rt: &RtBattle, side: Side| -> i64 {
                    let on = rt
                        .squads
                        .iter()
                        .filter(|s| s.side == side && s.status.active());
                    on.map(|s| s.alive as i64).sum()
                };
                let full = [Side::Attacker, Side::Defender].map(|s| count(&rt, s));
                let (mut gone, mut hit) = ([false; 2], None);
                for k in 0..=at[1].max(1300) {
                    let now = [Side::Attacker, Side::Defender].map(|s| count(&rt, s));
                    if hit.is_none() && now != full {
                        hit = Some(k);
                        first += k;
                    }
                    if hit.is_some_and(|h| k == h + 300) {
                        since[0].push(now[0]);
                        since[1].push(now[1]);
                    }
                    if let Some(n) = at.iter().position(|&x| x == k) {
                        men[n][0].push(now[0]);
                        men[n][1].push(now[1]);
                    }
                    let was: Vec<_> = rt.squads.iter().map(|s| (s.pos, s.detour.len())).collect();
                    let time = rt.now();
                    rt.step(&RtEnv {
                        bt,
                        seed,
                        battle: 1,
                        forest: false,
                        height: 0,
                    });
                    if mode == 1 {
                        rt.squads.iter_mut().for_each(|s| s.detour.clear());
                    }
                    for (s, &(pos, len)) in rt.squads.iter().zip(&was) {
                        if s.side == Side::Attacker {
                            detours += (len == 0 && s.detour.len() == 2) as u32;
                            let d = s.pos.dist(pos) / PX;
                            leaps += (d > 40) as u32;
                            leap_px += if d > 40 { d } else { 0 };
                        }
                        // раз в секунду: откуда бьют того, с кем дерутся врукопашную
                        let near = s.enemy.map(|e| &rt.squads[e as usize]);
                        if let Some(e) = near
                            && k % 10 == 0
                            && s.status.active()
                            && s.contact_ms > 0
                            && time.saturating_sub(s.contact_ms) < 1000
                            && s.pos.dist(e.pos) < 200 * PX
                        {
                            let q = quarter(s.pos - e.pos, e.face) as usize;
                            from[(s.side == Side::Defender) as usize][q] += s.alive as u64;
                        }
                    }
                    for (a, g) in gone.iter_mut().enumerate() {
                        let army = a as ArmyId + 1;
                        let fallen = rt.squads.iter().any(|s| {
                            s.guard
                                && s.army == Some(army)
                                && !s.status.active()
                                && s.status != Status::Fleeing
                        });
                        if fallen && !*g {
                            *g = true;
                            rt.army_leaves(army);
                        }
                    }
                }
            }
            let show = |v: &mut Vec<i64>| {
                v.sort_unstable();
                let mean = v.iter().sum::<i64>() / v.len() as i64;
                format!("{mean} ({}…{}…{})", v[0], v[v.len() / 2], v[v.len() - 1])
            };
            let [a, b] = &mut men;
            println!(
                "  {}: {} / {}; {} / {}; +30 с {} / {}",
                ["как есть", "без обходов", "на картах"][mode],
                show(&mut a[0]),
                show(&mut a[1]),
                show(&mut b[0]),
                show(&mut b[1]),
                show(&mut since[0]),
                show(&mut since[1]),
            );
            let pct = |q: [u64; 4]| q.map(|x| x * 100 / q.iter().sum::<u64>().max(1));
            println!(
                "    первая потеря {} с, обходов {} и рывков {} (по {} px) на бой, ИИ бьёт фронт/тыл/лево/право {:?} %, игрок {:?} %",
                first / 200,
                detours / 20,
                leaps / 20,
                leap_px / leaps.max(1) as i64,
                pct(from[0]),
                pct(from[1]),
            );
        }
    }
}

/// Игрок стоит без приказов против четырёх отрядов бунтовщиков (проба Q36): бой `seed`.
fn idle_against_rebels(seed: u64) -> (SimWorld, BattleId) {
    let t = t();
    let (mut w, k, _, cap, _, a, _) = war_line();
    w.seed = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    w.combat.rules.live = true;
    w.player = Some(k);
    add_squads(&mut w, a, &["militia"; 4]);
    let tag = RebelTag {
        against: k,
        loyalist: false,
        famous: false,
        patron: None,
    };
    let r = w.spawn_rebel_army(t, cap, 4, tag).unwrap();
    w.refresh_battle_edges(kt());
    let id = w
        .request_battle(t, BattleKind::OpenField, cap, vec![a], vec![r])
        .unwrap();
    w.battle_lead(id, LeadChoice::Lead);
    w.combat.hold = Some(id);
    w.advance(t, 100);
    w.fight_deploy(id);
    (w, id)
}

/// Проба: сколько длится бой с бунтовщиками, если игрок не отдаёт приказов (200 боёв, предел 3000 с).
#[test]
#[ignore]
fn idle_battles_length() {
    let mut all: Vec<_> = (0..200)
        .map(|seed| {
            let (mut w, id) = idle_against_rebels(seed);
            (finish(&mut w, id, 3000), seed)
        })
        .collect();
    all.sort();
    eprintln!("секунды, посев: {all:?}");
}

/// Те же бои, что прежде не кончались: 0, 25, 29, 51 — отход от одного касания; 139 — двое бойцов застряли в
/// чужом строю и держали отряд; 178 и 113 — ИИ без конца менял цель; 192 — стрелки встали там, откуда не
/// достают; 293 — центр отряда шагал в угол дома и назад.
#[test]
fn idle_battles_end() {
    for seed in [0, 25, 29, 51, 139, 178, 113, 192, 293] {
        let (mut w, id) = idle_against_rebels(seed);
        let s = finish(&mut w, id, 2000);
        assert!(s < 2000, "посев {seed}: бой не кончился");
    }
}

/// Отряд `i` перебит на месте.
fn wipe(rt: &mut RtBattle, i: usize) {
    for m in rt.men_of(i) {
        rt.men[m].act = Act::Gone;
    }
    rt.squads[i].alive = 0;
    rt.squads[i].status = Status::Dead;
}

#[test]
fn army_without_a_marshal_falls_with_its_first_squad() {
    // (чей отряд перебит, кончился ли бой): у бунтовщиков головной и второй, у игрока с маршалом — первый
    for (k, over) in [(5, true), (6, false), (1, false)] {
        let (mut w, id) = idle_against_rebels(1);
        let rebels = w.armies.battles[&id].defenders[0];
        wipe(
            w.combat.fights.get_mut(&id).unwrap().rt.as_mut().unwrap(),
            k,
        );
        assert_eq!(finish(&mut w, id, 10) < 10, over, "отряд {k}");
        if over {
            // остальные три ушли живыми, бой сам не начинается снова
            assert_eq!(w.armies.get(rebels).unwrap().squads.len(), 3);
            w.advance(t(), 5000);
            assert!(w.armies.get(rebels).unwrap().in_battle().is_none());
        }
    }
}

#[test]
fn low_morale_alone_is_no_retreat() {
    // `x:69cc80`: отходят, лишь если за последние 2 с кого-то убили; касания мало
    let mut rt = RtBattle::new(4000);
    squad(&mut rt, Side::Attacker, "swordsman", 30, 1000, 2000);
    let b = squad(&mut rt, Side::Defender, "swordsman", 30, 1700, 2000);
    rt.squads[b].ctx.morale = t().battle.levels.retreat;
    run(&mut rt, 40, |_| false);
    rt.squads[b].contact_ms = rt.now();
    run(&mut rt, 20, |_| false);
    assert!(rt.squads[b].morale <= t().battle.levels.retreat);
    assert!(!noted(&rt, b, RtNote::Retreat));
    let now = rt.now();
    rt.squads[b].losses.push(now);
    run(&mut rt, 11, |_| false);
    assert!(noted(&rt, b, RtNote::Retreat));
}

#[test]
fn archers_step_closer_to_a_thinned_enemy() {
    // центры в дальности (700), а живы у врага лишь двое в заднем ряду: стоять без выстрела нельзя
    let mut rt = RtBattle::new(4000);
    let a = squad(&mut rt, Side::Attacker, "archer", 20, 1000, 2000);
    let b = squad(&mut rt, Side::Defender, "militia", 40, 1670, 2000);
    let mut men: Vec<_> = rt.men_of(b).collect();
    men.sort_by_key(|&m| -rt.men[m].pos.x);
    for &m in &men[2..] {
        rt.men[m].act = Act::Gone;
    }
    rt.squads[b].alive = 2;
    rt.squads[b].stand = true;
    rt.order_attack(&t().battle, a, b, false);
    run(&mut rt, 100, |r| !r.shots.is_empty());
    assert!(!rt.shots.is_empty(), "{:?}", rt.squads[a].status);
}

/// `x:69cc80` + `GetCastleIn`: в замке и на его стене не отходят и при свежих потерях, снаружи — отходят.
#[test]
fn nobody_retreats_inside_the_castle() {
    let c = castle("castle_arab_1").unwrap();
    let gate = &c.pieces[c.front[0]];
    for (off, goes) in [(-500, false), (900, true)] {
        let mut rt = castle_field(vec![]);
        let p = gate.pos + gate.out().along(off * PX);
        let q = p + P::new(-gate.out().y, gate.out().x).along(500 * PX);
        let i = squad(&mut rt, Side::Attacker, "swordsman", 30, p.x / PX, p.y / PX);
        squad(&mut rt, Side::Defender, "swordsman", 30, q.x / PX, q.y / PX);
        rt.squads[i].ctx.morale = t().battle.levels.retreat;
        run(&mut rt, 40, |_| false);
        let now = rt.now();
        rt.squads[i].losses.push(now);
        run(&mut rt, 11, |_| false);
        assert!(rt.squads[i].morale <= t().battle.levels.retreat);
        assert_eq!(noted(&rt, i, RtNote::Retreat), goes, "{off}");
    }
}

/// `x:6999d0`: пехота на стене не замечает врага под ней, стрелки — замечают.
#[test]
fn foot_on_the_wall_ignores_the_enemy_below() {
    let c = castle("castle_arab_1").unwrap();
    let w = &c.pieces[c.front[0]];
    for (unit, sees) in [("swordsman", false), ("archer", true)] {
        let mut rt = castle_field(vec![opening(c.front[0], 12, OpeningKind::Ladder)]);
        let i = squad(
            &mut rt,
            Side::Defender,
            unit,
            20,
            w.pos.x / PX,
            w.pos.y / PX,
        );
        rt.set_post(&t().battle, i, w.pos, w.out());
        rt.squads[i].hold = true;
        let p = w.pos + w.out().along(90 * PX);
        squad(&mut rt, Side::Attacker, "militia", 20, p.x / PX, p.y / PX);
        run(&mut rt, 15, |_| false);
        assert_eq!(rt.squads[i].enemy.is_some(), sees, "{unit}");
    }
}

/// VM: центр идёт своим шагом, даже когда бойцы отстали на сотни пикселей.
#[test]
fn the_centre_does_not_wait_for_the_men() {
    let mut rt = RtBattle::new(10240);
    let i = squad(&mut rt, Side::Attacker, "swordsman", 30, 2000, 5000);
    rt.order_move(&t().battle, i, P::px(8000, 5000), None, false);
    run(&mut rt, 20, |_| false);
    let men: Vec<_> = rt.men_of(i).collect();
    for m in men {
        rt.men[m].pos = rt.men[m].pos - P::px(400, 0);
    }
    let x = rt.squads[i].pos.x;
    run(&mut rt, 20, |_| false);
    assert!(rt.squads[i].pos.x > x + 50 * PX);
}

/// Раздача целей (`x:6a8470`) на записи `field-idle-2`: на маршала идут те же отряды, что в VM, и у каждой другой
/// цели их столько же — последнего отряда у задачи не отнимают.
#[test]
fn ai_targets_match_the_original() {
    let json = include_str!("../../docs/calibration/battle-rt/field-idle-2.json");
    let mut rt = vm_setup(json, false, "");
    let duty = |rt: &RtBattle| -> Vec<_> { rt.squads.iter().map(|s| s.duty).collect() };
    let vm = duty(&rt);
    run(&mut rt, 15, |_| false);
    let us = duty(&rt);
    let marshal = rt.squads.iter().position(|s| s.player && s.guard);
    let marshal = marshal.map(|j| j as u16);
    for (i, (a, b)) in vm.iter().zip(&us).enumerate() {
        assert_eq!(*a == marshal, *b == marshal, "отряд {i}: {a:?} и {b:?}");
    }
    let all = |mut d: Vec<Option<u16>>| {
        d.sort_unstable();
        d
    };
    assert_eq!(all(us), all(vm), "те же цели по стольку же отрядов");
}

/// `x:69e1e0`: на повороте центр уходит вперёд по всему пути, а не только до ближайшей его точки.
#[test]
fn the_leap_follows_the_whole_path() {
    let slug = "castle_2_8";
    let nav = Nav::build(slug, None).unwrap();
    let c = castle(slug).unwrap();
    let side = |k: i64| P::px(k * 1500, 0);
    let (path, b) = (0..40)
        .map(|k| c.center + P::px(0, (k - 20) * 40))
        .map(|p| (p + side(-1), p + side(1)))
        .filter(|&(a, _)| nav.zone((a, false), Pass::Foot) != 0)
        .map(|(a, b)| (nav.path((a, false), (b, false), Pass::Foot, usize::MAX), b))
        .find(|(w, _)| w.len() > 2 && w[0].0.dist(w[1].0) > 150 * PX)
        .expect("путь с поворотом");
    let (p, q) = (path[0].0, path[1].0);
    let on = (q - p).unit().unwrap();
    // в 40 px перед поворотом, лицом назад; один из бойцов — уже за поворотом
    let at = p + side(-1).unit().unwrap().along(40 * PX);
    let mut rt = RtBattle::new(10240);
    rt.map = slug.into();
    rt.nav_sync();
    let i = squad(
        &mut rt,
        Side::Attacker,
        "swordsman",
        30,
        at.x / PX,
        at.y / PX,
    );
    rt.order_move(&t().battle, i, b, None, false);
    rt.squads[i].face = P::new(-DIR, 0);
    let m = rt.men_of(i).next().unwrap();
    rt.men[m].pos = p + on.along(100 * PX);
    run(&mut rt, 1, |_| false);
    let far = rt.squads[i].pos.dist(p + on.along(100 * PX));
    assert!(far < 20 * PX, "{}", far / PX);
}

const STARTS: [&str; 2] = [
    include_str!("../../docs/calibration/battle-rt/field-start-1.json"),
    include_str!("../../docs/calibration/battle-rt/field-start-2.json"),
];

/// Начало боя (`field-start-1`, `-2`): к концу 10 с покоя цели всех 15 отрядов ИИ те же, что в VM, и лишь потом
/// они трогаются.
#[test]
fn first_targets_match_the_original_after_the_calm() {
    for json in STARTS {
        let v: serde_json::Value = serde_json::from_str(json).unwrap();
        let mut rt = vm_setup(json, false, "");
        let last = rt.squads.len() - 1;
        let (mut early, mut late) = (0, 0);
        for k in 0..160 {
            run(&mut rt, 1, |_| false);
            let go = rt.squads.iter().filter(|s| s.order != Order::None).count();
            *(if k < 99 { &mut early } else { &mut late }) += go;
            if k == 98 {
                for (i, goal) in v["goals"].as_array().unwrap().iter().enumerate() {
                    let us = rt.squads[last - i].duty.map(|j| last as u64 - j as u64);
                    assert_eq!(us, goal.as_u64(), "отряд {i}");
                }
            }
        }
        assert_eq!(early, 0, "покой");
        assert!(late > 0);
    }
}

/// Прямая по клеткам 8 px (`x:63f080`) узнаёт дерево, которого нет на клетках 32 px: в `field-start-1` отряды 0 и 6
/// идут к своим целям по блокам, а в `field-start-2` отряды 0 и 3 — прямо.
#[test]
fn a_single_tree_bends_the_straight_path() {
    for (json, pairs, free) in [
        (STARTS[0], [(0, 28), (6, 31)], false),
        (STARTS[1], [(0, 31), (3, 31)], true),
    ] {
        let rt = vm_setup(json, false, "");
        let nav = rt.ground().unwrap();
        let last = rt.squads.len() - 1;
        for (a, b) in pairs {
            let (a, b) = (rt.squads[last - a].pos, rt.squads[last - b].pos);
            assert_eq!(nav.straight(a, b, Pass::Foot), free);
            assert!(nav.clear(a, b, false, Pass::Foot));
        }
    }
}

/// `x:695470`, `56c630`: начатый бой не бросают ради новой задачи — стрелки добивают цель на стене, хотя встали
/// лестницы.
#[test]
fn a_fight_is_not_dropped_for_a_new_task() {
    let bt = &t().battle;
    let c = castle("castle_arab_1").unwrap();
    let n = ladder_spots("castle_arab_1", c)[0];
    let (at, out) = (c.pieces[n].pos, c.pieces[n].out());
    let mut rt = castle_field(vec![]);
    let foe = squad(&mut rt, Side::Defender, "archer", 40, at.x / PX, at.y / PX);
    rt.set_post(bt, foe, at, out);
    rt.squads[foe].player = true;
    let p = at + out.along(500 * PX);
    let i = squad(&mut rt, Side::Attacker, "archer", 40, p.x / PX, p.y / PX);
    rt.squads[i].player = false;
    run(&mut rt, 200, |r| r.squads[i].status == Status::Fighting);
    assert_eq!(rt.squads[i].enemy, Some(foe as u16));
    // маршал города вышел из него — задача первее
    let q = at + out.along(200 * PX) + out.right().along(500 * PX);
    let m = squad(&mut rt, Side::Defender, "knight", 10, q.x / PX, q.y / PX);
    rt.squads[m].guard = true;
    rt.wall = Some(wall_of(&rt.map, vec![opening(n, 12, OpeningKind::Ladder)]));
    run(&mut rt, 40, |_| false);
    assert!(rt.squads[foe].alive > 0);
    assert_eq!(rt.squads[i].duty, Some(m as u16), "задача новая");
    assert_eq!(rt.squads[i].enemy, Some(foe as u16), "а бой прежний");
}

/// `x:695db0`: отряд без задачи полсекунды стоит под башней замка — и уходит из-под неё.
#[test]
fn an_idle_squad_backs_off_from_the_tower() {
    let bt = &t().battle;
    let mut rt = RtBattle::new(10240);
    let u = bt.tower.unwrap();
    let w = squad(&mut rt, Side::Defender, "archer", 1, 5000, 5000);
    rt.squads[w].unit = u;
    rt.squads[w].tower = true;
    let i = squad(&mut rt, Side::Attacker, "swordsman", 30, 5300, 5000);
    rt.squads[i].player = false;
    run(&mut rt, 300, |_| false);
    let x = rt.squads[i].pos.x / PX;
    assert!(x > 5000 + bt.rt(u).max_range, "{x}");
}

/// Штурм `siege-idle-1`. До лестниц запас без задачи стоит вне досягаемости города, как в VM (отряды 10, 12, 13, 29); город
/// держится не меньше, чем до 110-й секунды, и падает (VM — 153-я).
#[test]
fn siege_reserves_stand_and_the_town_holds_out() {
    let json = include_str!("../../docs/calibration/battle-rt/siege-idle-1.json");
    let mut rt = vm_setup(json, true, "");
    let last = rt.squads.iter().filter(|s| !s.tower).count() - 1;
    let was: Vec<P> = rt.squads.iter().map(|s| s.pos).collect();
    run(&mut rt, 300, |_| false);
    for n in [10, 12, 13, 29] {
        let i = last - n;
        let d = rt.squads[i].pos.dist(was[i]) / PX;
        assert!(d < 150, "отряд {n} ушёл на {d}");
    }
    let ends: Vec<i64> = (1..=3)
        .map(|seed| {
            let us = vm_battle(json, true, seed, 2000).2;
            us.iter().find(|r| r[2] == 0).map_or(999, |r| r[0])
        })
        .collect();
    assert!(ends.iter().all(|e| (110..200).contains(e)), "{ends:?}");
}

/// `cargo test start_remainder -- --ignored --nocapture`: поле с самого начала против VM. Восемь боёв, места
/// отрядов сдвинуты на ±6 px: от таких мелочей исход зависит больше, чем от зерна.
#[test]
#[ignore = "печатает замер поля с начала боя"]
fn start_remainder() {
    for (n, json) in STARTS.iter().enumerate() {
        let runs: Vec<_> = (1..=8u32)
            .map(|k| {
                let mut v: serde_json::Value = serde_json::from_str(json).unwrap();
                for (i, s) in v["squads"].as_array_mut().unwrap().iter_mut().enumerate() {
                    for (c, key) in ["x", "y"].into_iter().enumerate() {
                        let off = ((k * 7919 + i as u32 * 104_729 + c as u32 * 31) % 1009 % 13)
                            as i64
                            - 6;
                        s[key] = (s[key].as_i64().unwrap() + off).into();
                    }
                }
                vm_battle(&v.to_string(), false, 1, 1650)
            })
            .collect();
        let lost = |us: &[[i64; 3]], least: i64| {
            let all = us[0][1] + us[0][2];
            us.iter()
                .find(|r| all - r[1] - r[2] >= least)
                .map_or(999, |r| r[0])
        };
        let vm = &runs[0].1;
        println!("поле {}: первая потеря, минус 40", n + 1);
        println!("  VM {} {}", lost(vm, 1), lost(vm, 40));
        for r in &runs {
            println!("  мы {} {}", lost(&r.2, 1), lost(&r.2, 40));
        }
        println!("сек | VM: ИИ игрок | мы, среднее (крайние)");
        for row in vm.iter().filter(|r| r[0] >= 75 && r[0] < 165) {
            let col = |k: usize| {
                let mut x: Vec<i64> = runs.iter().map(|r| r.2[row[0] as usize][k]).collect();
                x.sort_unstable();
                format!("{} ({}…{})", x.iter().sum::<i64>() / 8, x[0], x[7])
            };
            println!(
                "{:3} | {} {} | {} / {}",
                row[0],
                row[1],
                row[2],
                col(1),
                col(2)
            );
        }
    }
}
