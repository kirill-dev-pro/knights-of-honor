//! Отладочные сцены Q38 для смоука `web/smoke_q38.cjs`:
//!
//! * **Alt+Shift+`** — сосед предлагает договор, на первый отказ прибавит цены, а за ним лежит письмо с угрозой за
//!   разграбленную землю;
//! * **Alt+Shift+\** — наш штурм чужого города, к защитникам на [`HELP_TICK`]-м такте боя приходит армия их короля.
//!
//! Сцена только расставляет — решает ядро; о чём говорит смоук, пишется в консоль.

use bevy::prelude::*;

use super::army::{SelectedArmy, err_text};
use super::battle_ui::BattleView;
use super::court::KnightTablesRes;
use super::q32_debug::{marshal_army, squads};
use super::sim::{SimTablesRes, SimWorldRes};
use super::ui::{OpenWindows, WinKind};
use crate::sim::army::{ArmyId, BattleId, Side};
use crate::sim::diplomacy::{Deed, IncomingOffer, Letter, LetterKind, PlayerDeed, Proposal, Tone};
use crate::sim::{KnightTables, SimTables, SimWorld};

/// Такт поля (100 мс), с которого подмога в бою.
const HELP_TICK: u64 = 30;

/// Бой сцены и армия, что придёт на подмогу.
#[derive(Default)]
pub struct Watch {
    wait: Option<(BattleId, ArmyId)>,
    came: Option<(BattleId, ArmyId)>,
}

#[allow(clippy::too_many_arguments)]
pub fn debug_q38(
    keys: Res<ButtonInput<KeyCode>>,
    tables: Option<Res<SimTablesRes>>,
    knights: Option<Res<KnightTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    mut selected: ResMut<SelectedArmy>,
    mut view: ResMut<BattleView>,
    mut open: ResMut<OpenWindows>,
    mut seen: Local<Watch>,
) {
    let (Some(tables), Some(knights), Some(mut world)) = (tables, knights, world) else {
        return;
    };
    if seen.wait.is_some() || seen.came.is_some() {
        watch(&mut world.0, &tables, &mut seen);
    }
    let held = |a, b| keys.any_pressed([a, b]);
    if !held(KeyCode::ShiftLeft, KeyCode::ShiftRight) || !held(KeyCode::AltLeft, KeyCode::AltRight)
    {
        return;
    }
    let w = &mut world.0;
    let done = if keys.just_pressed(KeyCode::Backquote) {
        scrolls(w, &tables)
    } else if keys.just_pressed(KeyCode::Backslash) {
        assault(w, &tables, &knights).map(|(own, bid, help)| {
            selected.0 = Some(own);
            view.battle = Some(bid);
            open.open(WinKind::Battle);
            seen.wait = Some((bid, help));
            format!("штурм {bid}: армия {own}, на подмогу городу — {help}")
        })
    } else {
        return;
    };
    match done {
        Ok(s) => info!("сцена Q38: {s}"),
        Err(e) => warn!("сцена Q38: {e}"),
    }
}

/// Предложение соседа, который умеет торговаться, и письмо о грабеже.
fn scrolls(w: &mut SimWorld, t: &SimTables) -> Result<String, String> {
    let me = w.player.ok_or("нет игрока")?;
    let near: Vec<usize> = (w.neighbours(me).into_iter())
        .filter(|&k| w.is_ai(k) && !w.at_war(me, k))
        .collect();
    // охладить соседа и дать ему денег, чтобы было чем торговаться
    let mut found = None;
    for (&k, rel) in near.iter().flat_map(|k| [0, 200, -200].map(|r| (k, r))) {
        w.kingdoms[k].treasury.gold = 200_000;
        w.diplomacy.relations.set(me, k, rel);
        let mut kinds = vec![Proposal::NonAggression, Proposal::Alliance];
        if !w.has_trade(me, k) {
            kinds.insert(0, Proposal::Trade);
        }
        found = (kinds.into_iter())
            .find(|p| w.dipl_sweeten(t, k, me, p).is_some())
            .map(|p| (k, p));
        if found.is_some() {
            break;
        }
    }
    let (from, proposal) = found.ok_or("никто не торгуется")?;
    let now = w.tick_time_ms();
    let angry = near.into_iter().find(|&k| k != from).unwrap_or(from);
    w.diplomacy.offers = vec![IncomingOffer {
        from,
        proposal,
        until_ms: now + 200_000,
        extra: None,
        tone: w.dipl_tone(t, from, me),
    }];
    w.diplomacy.letters = vec![Letter {
        from: angry,
        kind: LetterKind::War,
        done: false,
        why: Some(PlayerDeed {
            at_ms: now,
            to: angry,
            v: -200,
            deed: Deed::Plunder,
            about: None,
            place: w.kingdoms[angry].capital,
        }),
        tone: Tone::Strong,
        at_ms: now + 150_000,
        poor: false,
    }];
    Ok(format!(
        "{} предлагает {proposal:?}, {} грозит войной",
        w.kingdoms[from].key, w.kingdoms[angry].key
    ))
}

fn assault(
    w: &mut SimWorld,
    t: &SimTables,
    kt: &KnightTables,
) -> Result<(ArmyId, BattleId, ArmyId), String> {
    let k = w.player.ok_or("нет игрока")?;
    let own = (w.armies.of_kingdom(k))
        .find(|a| a.in_battle().is_none() && !a.at_sea && a.pos != [0, 0])
        .map(|a| a.id)
        .ok_or("нет своей армии")?;
    let bid = w.debug_siege(t, own)?;
    let b = &w.armies.battles[&bid];
    let foe = b.defender_kingdom.ok_or("город ничей")?;
    let home = w.kingdoms[foe].capital.ok_or("у врага нет столицы")?;
    let help = marshal_army(w, t, kt, foe, home).ok_or("маршал врага не вывел армию")?;
    let a = w.armies.armies.get_mut(&help).unwrap();
    a.squads = [
        squads(t, "swordsman", 2),
        squads(t, "archer", 2),
        squads(t, "heavy cavalry", 1),
        squads(t, "cavalry", 1),
    ]
    .concat();
    w.assault_siege(t, bid).map_err(|e| err_text(&e))?;
    Ok((own, bid, help))
}

fn watch(w: &mut SimWorld, t: &SimTables, seen: &mut Watch) {
    let tick = |w: &SimWorld, bid| w.rt_battle(bid).map_or(0, |rt| rt.tick);
    if let Some((bid, id)) = seen.wait
        && tick(w, bid) >= HELP_TICK
    {
        seen.wait = None;
        let r = w.join_battle(t, bid, id, Side::Defender);
        info!("Q38: подмога {id} пришла к бою {bid}: {r:?}");
        seen.came = r.is_ok().then_some((bid, id));
    } else if let Some((bid, id)) = seen.came
        && let Some(rt) = w.rt_battle(bid)
    {
        let mine: Vec<usize> = (0..rt.squads.len())
            .filter(|&i| rt.squads[i].army == Some(id) && !rt.squads[i].engine)
            .collect();
        if mine.is_empty() {
            return;
        }
        let inside = mine.iter().filter(|&&i| rt.in_castle(i)).count();
        let up = mine.iter().filter(|&&i| rt.squads[i].up).count();
        info!(
            "Q38: подмога в городе: отрядов {}, за стенами {inside}, на стене {up}",
            mine.len()
        );
        seen.came = None;
    }
}
