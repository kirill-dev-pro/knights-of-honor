//! Отладочные сцены Q32 для смоука `web/smoke_q32.cjs`: ИИ сам уводит проигрывающую армию и сам ходит морем.
//!
//! * **Alt+Shift+X** — морской бой, как Alt+Shift+B, но враг слаб: его флот должен уйти;
//! * **Alt+Shift+K** — бой в поле с королём соседа: его армия слаба и должна отступить;
//! * **Alt+Shift+Q** — армия чужой державы вторгается за море: к причалу, на корабль, вокруг суши, высадка.
//!   Камера идёт за ней.
//!
//! Сцена только расставляет армии — решения принимает ядро. Ходы ИИ, о которых говорит смоук (ушла из боя,
//! села на корабль, высадилась), пишутся в консоль.

use bevy::prelude::*;

use super::army::{SelectedArmy, err_text, strat_of};
use super::battle_ui::BattleView;
use super::court::KnightTablesRes;
use super::map::MapCam;
use super::ship::set_sail;
use super::sim::{SimTablesRes, SimWorldRes};
use super::ui::{OpenWindows, WinKind};
use crate::data::politmap::ProvinceId;
use crate::sim::ai::Mission;
use crate::sim::army::{ArmyId, BattleKind, MPX, Squad};
use crate::sim::battle::LeadChoice;
use crate::sim::{KnightTables, SimTables, SimWorld};

/// Армия, за которой идёт камера, и что о ней уже сказано: в море ли, где была.
#[derive(Default)]
pub struct Follow {
    army: Option<ArmyId>,
    at_sea: bool,
    retreats: u64,
}

#[allow(clippy::too_many_arguments)]
pub fn debug_q32(
    keys: Res<ButtonInput<KeyCode>>,
    tables: Option<Res<SimTablesRes>>,
    knights: Option<Res<KnightTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    mut selected: ResMut<SelectedArmy>,
    mut view: ResMut<BattleView>,
    mut open: ResMut<OpenWindows>,
    mut cam: ResMut<MapCam>,
    mut follow: Local<Follow>,
) {
    let (Some(tables), Some(knights), Some(mut world)) = (tables, knights, world) else {
        return;
    };
    watch(&world, &mut follow, &mut cam);
    let held = |a, b| keys.any_pressed([a, b]);
    if !held(KeyCode::ShiftLeft, KeyCode::ShiftRight) || !held(KeyCode::AltLeft, KeyCode::AltRight)
    {
        return;
    }
    let w = &mut world.0;
    let done = if keys.just_pressed(KeyCode::KeyX) {
        set_sail(w, &tables, &knights).map(|(own, foe)| {
            uneven(w, &tables, own, foe);
            selected.0 = Some(own);
            open.open(WinKind::Army);
            cam.0.center_on(strat_of(w.armies.get(own).unwrap().pos));
            format!("слабый корабль {foe} идёт к кораблю {own}")
        })
    } else if keys.just_pressed(KeyCode::KeyK) {
        field(w, &tables, &knights).map(|(own, foe, bid)| {
            w.battle_lead(bid, LeadChoice::Watch);
            selected.0 = Some(own);
            view.battle = Some(bid);
            open.open(WinKind::Army);
            open.open(WinKind::Battle);
            cam.0.center_on(strat_of(w.armies.get(own).unwrap().pos));
            format!("бой {bid} в поле: армия {own} против слабой {foe}")
        })
    } else if keys.just_pressed(KeyCode::KeyQ) {
        voyage(w, &tables, &knights).map(|(army, from, to, turns)| {
            *follow = Follow {
                army: Some(army),
                ..default()
            };
            let name = |p: ProvinceId| w.province(p).map_or("?", |x| x.key.as_str()).to_owned();
            format!(
                "вторжение за море: армия {army}, {} — {}, поворотов в пути {turns}",
                name(from),
                name(to)
            )
        })
    } else {
        return;
    };
    match done {
        Ok(s) => info!("сцена Q32: {s}"),
        Err(e) => warn!("сцена Q32: {e}"),
    }
}

fn watch(w: &SimWorld, f: &mut Follow, cam: &mut MapCam) {
    let n = w.ai.stats.retreats;
    if n > f.retreats {
        info!("ИИ Q32: армия ушла из боя, всего {n}");
    }
    f.retreats = n;
    let Some(a) = f.army.and_then(|id| w.armies.get(id)) else {
        return;
    };
    cam.0.center_on(strat_of(a.pos));
    if a.at_sea != f.at_sea {
        let p = w.province(a.province).map_or("?", |x| x.key.as_str());
        let what = if a.at_sea {
            "на корабле"
        } else {
            "на берегу"
        };
        info!("ИИ Q32: армия {} {what} у {p}", a.id);
    }
    f.at_sea = a.at_sea;
}

pub(super) fn squads(t: &SimTables, unit: &str, n: usize) -> Vec<Squad> {
    let u = t.army.unit(unit);
    u.map(|u| vec![Squad::full(&t.army, u); n])
        .unwrap_or_default()
}

/// Своя армия — девять отрядов мечников, чужая — два отряда крестьян.
fn uneven(w: &mut SimWorld, t: &SimTables, own: ArmyId, foe: ArmyId) {
    for (id, unit, n) in [(own, "swordsman", 9), (foe, "peasant", 2)] {
        if let Some(a) = w.armies.armies.get_mut(&id) {
            a.squads = squads(t, unit, n);
            if a.squads.is_empty() {
                a.squads = squads(t, "militia", n);
            }
        }
    }
}

/// Первый маршал державы `k` с армией у провинции `p`.
pub(super) fn marshal_army(
    w: &mut SimWorld,
    t: &SimTables,
    kt: &KnightTables,
    k: usize,
    p: ProvinceId,
) -> Option<ArmyId> {
    let marshal = w.kingdoms[k].court.first_marshal()?;
    let led = w.armies.led_by(k, marshal).map(|a| a.id);
    led.or_else(|| w.create_army(t, kt, k, marshal, p).ok())
}

/// Бой в поле рядом с армией игрока: девять отрядов мечников против слабой армии соседа.
pub(super) fn field(
    w: &mut SimWorld,
    t: &SimTables,
    kt: &KnightTables,
) -> Result<(ArmyId, ArmyId, u32), String> {
    let k = w.player.ok_or("нет игрока")?;
    let (own, p, pos) = (w.armies.of_kingdom(k))
        .find(|a| a.in_battle().is_none() && !a.at_sea && a.pos != [0, 0])
        .map(|a| (a.id, a.province, a.pos))
        .ok_or("нет своей армии")?;
    let foes = w.neighbours(k);
    let (foe, other) = (foes.into_iter())
        .find_map(|o| {
            let cap = w.kingdoms[o].capital?;
            Some((marshal_army(w, t, kt, o, cap)?, o))
        })
        .ok_or("у соседей нет маршала")?;
    uneven(w, t, own, foe);
    for (id, dx) in [(own, 300), (foe, 360)] {
        let a = w.armies.armies.get_mut(&id).unwrap();
        (a.province, a.in_town, a.target) = (p, false, None);
        a.pos = [pos[0] + dx * MPX, pos[1] + 150 * MPX];
        a.path.clear();
        a.state = default();
    }
    if !w.at_war(k, other) {
        w.declare_war(t, k, other);
    }
    let bid = w
        .request_battle(t, BattleKind::OpenField, p, vec![own], vec![foe])
        .map_err(|e| err_text(&e))?;
    Ok((own, foe, bid))
}

/// Держава ИИ с маршалом и берегом, от которого к чужому берегу плыть в обход суши: чем больше поворотов, тем
/// лучше, но не дальше 6000 px.
fn voyage(
    w: &mut SimWorld,
    t: &SimTables,
    kt: &KnightTables,
) -> Result<(ArmyId, ProvinceId, ProvinceId, usize), String> {
    let map = w.army_map().clone();
    let water = map.water.as_ref().ok_or("нет сетки моря")?;
    let owner = |p| w.province(p).and_then(|x| x.owner);
    let mut best: Option<(usize, usize, usize, ProvinceId, ProvinceId)> = None;
    for (p, seas) in map.seas.iter().enumerate() {
        let from = p as ProvinceId;
        let Some(k) = owner(from).filter(|&k| w.is_ai(k)) else {
            continue;
        };
        let busy = w.kingdoms[k].court.first_marshal().is_none() || !w.enemies_of(k).is_empty();
        if busy || !w.has_harbour(t, Some(k), from) {
            continue;
        }
        for l in seas.iter().filter(|l| (3..=5).contains(&l.cost)) {
            let Some(o) = owner(l.to).filter(|&o| o != k && Some(o) != w.player) else {
                continue;
            };
            // по суше — не ближе: иначе пойдут пешком
            let on_foot = map.land_path(from, l.to, &|_| true);
            if on_foot.is_some_and(|v| v.len() <= l.cost as usize) || w.allied(k, o) {
                continue;
            }
            let (Some(a), Some(b)) = (map.berth_of(from), map.berth_of(l.to)) else {
                continue;
            };
            let turns = water.sail(a, b).map_or(0, |v| v.len());
            if best.is_none_or(|x| turns > x.0) {
                best = Some((turns, k, o, from, l.to));
            }
        }
    }
    let (turns, k, o, from, to) = best.ok_or("нет берегов для вторжения")?;
    let id = marshal_army(w, t, kt, k, from).ok_or("король не вывел армию")?;
    let a = w.armies.armies.get_mut(&id).unwrap();
    a.squads = squads(t, "swordsman", 9);
    (a.province, a.in_town, a.target) = (from, false, None);
    a.pos = map.camp_of(from).unwrap_or(a.pos);
    a.path.clear();
    a.state = default();
    w.declare_war(t, k, o);
    w.ai_send(
        t,
        k,
        id,
        Mission::Invade {
            enemy: o,
            target: to,
        },
    )
    .map_err(|e| err_text(&e))?;
    Ok((id, from, to, turns))
}
