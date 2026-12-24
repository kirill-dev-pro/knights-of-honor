//! Отладочные сцены Q36 для смоука `web/smoke_q36.cjs`:
//!
//! * **Alt+Shift+/** — король-«Адмирал» с армией на берегу: лагерь (Num9) и корабль (Num3);
//! * **Alt+Shift+,** — король соседа осадил нашу столицу, наша армия поодаль: «Снять осаду» на панели боя;
//! * **Alt+Shift+.** — бой в поле без ведущего: «Отступить» — армия стоит, пока бой не закроется.
//!
//! Сцена только расставляет армии — решает ядро; о чём говорит смоук, пишется в консоль.

use bevy::prelude::*;

use super::army::{SelectedArmy, err_text, strat_of};
use super::battle_ui::BattleView;
use super::court::KnightTablesRes;
use super::map::MapCam;
use super::q32_debug::{field, marshal_army, squads};
use super::sim::{SimTablesRes, SimWorldRes};
use super::ui::{OpenWindows, WinKind};
use crate::data::politmap::ProvinceId;
use crate::sim::army::{ArmyId, BattleId, BattleKind, MPX, Target};
use crate::sim::battle::LeadChoice;
use crate::sim::knights::Skill;
use crate::sim::{KnightTables, SimTables, SimWorld};

/// Армия сцены и что о ней уже сказано: стоит ли она с отступлением и с какого времени мира.
#[derive(Default)]
pub struct Watch {
    army: Option<ArmyId>,
    at_sea: bool,
    left_ms: Option<u64>,
    kind: Option<BattleKind>,
}

#[allow(clippy::too_many_arguments)]
pub fn debug_q36(
    keys: Res<ButtonInput<KeyCode>>,
    tables: Option<Res<SimTablesRes>>,
    knights: Option<Res<KnightTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    mut selected: ResMut<SelectedArmy>,
    mut view: ResMut<BattleView>,
    mut open: ResMut<OpenWindows>,
    mut cam: ResMut<MapCam>,
    mut seen: Local<Watch>,
) {
    let (Some(tables), Some(knights), Some(mut world)) = (tables, knights, world) else {
        return;
    };
    watch(&world, &mut seen);
    let held = |a, b| keys.any_pressed([a, b]);
    if !held(KeyCode::ShiftLeft, KeyCode::ShiftRight) || !held(KeyCode::AltLeft, KeyCode::AltRight)
    {
        return;
    }
    let w = &mut world.0;
    let done = if keys.just_pressed(KeyCode::Slash) {
        shore(w, &tables, &knights)
            .map(|id| (id, None, format!("армия {id} с Адмиралом на берегу")))
    } else if keys.just_pressed(KeyCode::Comma) {
        besieged(w, &tables, &knights).map(|(id, bid)| {
            (
                id,
                Some(bid),
                format!("осада {bid} столицы, рядом армия {id}"),
            )
        })
    } else if keys.just_pressed(KeyCode::Period) {
        field(w, &tables, &knights).map(|(own, foe, bid)| {
            w.battle_lead(bid, LeadChoice::Watch);
            // враг силён: уйти должны мы, а не он
            w.armies.armies.get_mut(&foe).unwrap().squads = squads(&tables, "swordsman", 9);
            (
                own,
                Some(bid),
                format!("бой {bid}: армия {own} против {foe}"),
            )
        })
    } else {
        return;
    };
    match done {
        Ok((id, bid, s)) => {
            *seen = Watch {
                army: Some(id),
                ..default()
            };
            selected.0 = Some(id);
            open.open(WinKind::Army);
            let at = bid.and_then(|b| w.armies.battles.get(&b)).map(|b| b.pos);
            if bid.is_some() {
                view.battle = bid;
                open.open(WinKind::Battle);
            }
            cam.0
                .center_on(strat_of(at.unwrap_or(w.armies.get(id).unwrap().pos)));
            info!("сцена Q36: {s}");
        }
        Err(e) => warn!("сцена Q36: {e}"),
    }
}

fn watch(w: &SimWorld, f: &mut Watch) {
    let Some(a) = f.army.and_then(|id| w.armies.get(id)) else {
        return;
    };
    let now = w.armies.time_ms;
    if a.at_sea && !f.at_sea {
        info!("Q36: армия {} на корабле", a.id);
    }
    f.at_sea = a.at_sea;
    let battle = a.in_battle().and_then(|b| w.armies.battles.get(&b));
    let kind = battle.map(|b| b.kind);
    if let Some(k) = kind.filter(|_| kind != f.kind) {
        info!("Q36: армия {} в бою, {k:?}", a.id);
    }
    f.kind = kind;
    match f.left_ms {
        None if w.is_leaving(a.id) => {
            info!("Q36: армия {} отступает и стоит", a.id);
            f.left_ms = Some(now);
        }
        Some(at) if kind.is_none() => {
            info!(
                "Q36: бой закрыт, армия {} уходит через {} мс",
                a.id,
                now - at
            );
            f.left_ms = None;
        }
        _ => {}
    }
}

/// Армия короля игрока, свободная.
fn own_army(
    w: &mut SimWorld,
    t: &SimTables,
    kt: &KnightTables,
    k: usize,
) -> Result<ArmyId, String> {
    let home = w.kingdoms[k].capital.ok_or("нет столицы")?;
    let id = marshal_army(w, t, kt, k, home).ok_or("маршал не вывел армию")?;
    let a = w.armies.armies.get_mut(&id).unwrap();
    if a.in_battle().is_some() || a.at_sea {
        return Err("король занят".into());
    }
    if a.squads.is_empty() {
        a.squads = squads(t, "swordsman", 5);
    }
    Ok(id)
}

/// Армия короля; король — «Адмирал»; место — ближайший берег, где вода не дальше 64 px.
fn shore(w: &mut SimWorld, t: &SimTables, kt: &KnightTables) -> Result<ArmyId, String> {
    let k = w.player.ok_or("нет игрока")?;
    let id = own_army(w, t, kt, k)?;
    let a = w.armies.get(id).unwrap();
    let (m, pos) = (a.marshal.ok_or("армия без маршала")?, a.pos);
    let map = w.army_map();
    let (_, p, at) = (w.provinces.iter())
        .filter(|p| p.owner == Some(k) && map.is_coastal(p.id))
        .filter_map(|p| Some((p.id, map.quay_of(p.id)?)))
        .filter(|&(p, q)| map.water_near(q, p, 64).is_some())
        .map(|(p, q)| ((q[0] - pos[0]).abs() + (q[1] - pos[1]).abs(), p, q))
        .min()
        .ok_or("нет берега у воды")?;
    let kn = w.kingdoms[k].court.get_mut(m).ok_or("нет маршала")?;
    if !kn.skills.iter().any(|s| s.0 == Skill::Admiral) {
        kn.skills.push((Skill::Admiral, 1));
    }
    place(w, id, p, at);
    Ok(id)
}

fn place(w: &mut SimWorld, id: ArmyId, p: ProvinceId, at: [i64; 2]) {
    let a = w.armies.armies.get_mut(&id).unwrap();
    (a.province, a.pos, a.in_town, a.target) = (p, at, false, None);
    a.path.clear();
    a.state = default();
}

/// Король соседа осаждает столицу игрока; наша армия — в 650 px, откуда к городу есть дорога.
fn besieged(
    w: &mut SimWorld,
    t: &SimTables,
    kt: &KnightTables,
) -> Result<(ArmyId, BattleId), String> {
    let k = w.player.ok_or("нет игрока")?;
    let own = own_army(w, t, kt, k)?;
    let p = w.kingdoms[k].capital.ok_or("нет столицы")?;
    let town = w.army_map().camp_of(p).ok_or("у столицы нет места")?;
    let (foe, other) = (w.neighbours(k).into_iter())
        .find_map(|o| {
            let cap = w.kingdoms[o].capital?;
            Some((marshal_army(w, t, kt, o, cap)?, o))
        })
        .ok_or("у соседей нет короля")?;
    for (id, n) in [(own, 9), (foe, 7)] {
        w.armies.armies.get_mut(&id).unwrap().squads = squads(t, "swordsman", n);
    }
    let far = [
        (650, 0),
        (-650, 0),
        (0, 650),
        (0, -650),
        (460, 460),
        (-460, -460),
    ];
    let stands = far.into_iter().any(|(dx, dy)| {
        let at = [town[0] + dx * MPX, town[1] + dy * MPX];
        let on = w.army_map().nav.as_ref().and_then(|n| n.province_at(at));
        let Some(q) = on else { return false };
        place(w, own, q, at);
        w.way_to(own, Target::Point(p, town)).is_ok()
    });
    if !stands {
        return Err("рядом со столицей нет места".into());
    }
    place(w, foe, p, [town[0] - 40 * MPX, town[1]]);
    if !w.at_war(k, other) {
        w.declare_war(t, k, other);
    }
    let bid = w
        .request_battle(t, BattleKind::Siege, p, vec![foe], Vec::new())
        .map_err(|e| err_text(&e))?;
    Ok((own, bid))
}
