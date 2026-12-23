//! Отладочная сцена Q34 для смоука `web/smoke_q34.cjs`: подмога к бою, который ведёт игрок.
//!
//! **Alt+Shift+;** — бой в поле с королём соседа, рядом свободная армия его маршала. Бой ждёт свитка; дальше
//! решает ядро: мир стоит, через десять секунд боя сосед зовёт маршала, и тот появляется на поле.

use bevy::prelude::*;

use super::battle_ui::BattleView;
use super::court::KnightTablesRes;
use super::q32_debug::{field, squads};
use super::sim::{SimTablesRes, SimWorldRes};
use crate::sim::army::{ArmyId, BattleId, MPX, Target};
use crate::sim::tables::Profession;
use crate::sim::{KnightTables, SimTables, SimWorld};

pub fn debug_q34(
    keys: Res<ButtonInput<KeyCode>>,
    tables: Option<Res<SimTablesRes>>,
    knights: Option<Res<KnightTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    mut view: ResMut<BattleView>,
) {
    let held = |a, b| keys.any_pressed([a, b]);
    if !keys.just_pressed(KeyCode::Semicolon)
        || !held(KeyCode::ShiftLeft, KeyCode::ShiftRight)
        || !held(KeyCode::AltLeft, KeyCode::AltRight)
    {
        return;
    }
    let (Some(tables), Some(knights), Some(mut world)) = (tables, knights, world) else {
        return;
    };
    match help_near(&mut world.0, &tables, &knights) {
        Ok((bid, id)) => {
            view.battle = Some(bid);
            let far = {
                let pos = |a: [i64; 2]| [a[0] / MPX, a[1] / MPX];
                let w = &world.0;
                (
                    pos(w.armies.battles[&bid].pos),
                    pos(w.armies.get(id).unwrap().pos),
                )
            };
            info!("сцена Q34: бой {bid}, рядом свободная армия врага {id}: {far:?}");
        }
        Err(e) => warn!("сцена Q34: {e}"),
    }
}

fn help_near(
    w: &mut SimWorld,
    t: &SimTables,
    kt: &KnightTables,
) -> Result<(BattleId, ArmyId), String> {
    let (_, foe, bid) = field(w, t, kt)?;
    let k = w.armies.get(foe).and_then(|a| a.owner).ok_or("нет врага")?;
    let p = w.armies.battles[&bid].province;
    w.armies.armies.get_mut(&foe).unwrap().squads = squads(t, "swordsman", 9);
    w.kingdoms[k].treasury.gold += 50_000;
    let m = (w.hire(t, k, Profession::Marshal, 0)).map_err(|e| format!("маршал: {e:?}"))?;
    let home = w.kingdoms[k].capital.ok_or("нет столицы")?;
    let id = (w.create_army(t, kt, k, m, home)).map_err(|e| format!("армия: {e:?}"))?;
    let a = w.armies.armies.get_mut(&id).unwrap();
    a.squads = squads(t, "spearman", 9);
    a.in_town = false;
    // встаёт в 850 px от боя, откуда к нему есть дорога
    let pos = w.armies.battles[&bid].pos;
    let far = [
        (850, 0),
        (-850, 0),
        (0, 850),
        (0, -850),
        (600, 600),
        (-600, -600),
    ];
    let stands = far.into_iter().any(|(dx, dy)| {
        let at = [pos[0] + dx * MPX, pos[1] + dy * MPX];
        let on = w.army_map().nav.as_ref().and_then(|n| n.province_at(at));
        let Some(q) = on else { return false };
        let a = w.armies.armies.get_mut(&id).unwrap();
        (a.province, a.pos) = (q, at);
        w.way_to(id, Target::Point(p, pos)).is_ok()
    });
    if !stands {
        return Err("рядом с боем нет места".into());
    }
    if w.side_to_help(bid, id).is_none() {
        return Err("маршалу не за кого вступить".into());
    }
    Ok((bid, id))
}
