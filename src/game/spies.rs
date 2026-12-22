//! Шпионская служба (Q13): проверки миссий, таймеры и решения о пленниках. Сим —
//! [`crate::sim::spies_world`], [`crate::sim::spies_ai`]; приказы — `noble_menu.rs`.
//!
//! Отладка (smoke Q13): **Shift+H** — держава выбранной на карте провинции нанимает купца (найма у ИИ
//! пока нет — Q18); если наш шпион ждёт там найма и не занял место по шансу Q9, он занимает его
//! принудительно. **Shift+T** — шпион державы выбранной провинции схвачен при нашем дворе (пленник для
//! пытки и выкупа). **Shift+J** — только в консоль: чья провинция выбрана.

use bevy::prelude::*;

use super::{KnightTablesRes, court_time};
use crate::game::load::Session;
use crate::game::sim::{SimTablesRes, SimWorldRes};
use crate::sim::court::{KnightId, Task};
use crate::sim::tables::Profession;

pub struct SpiesPlugin;

impl Plugin for SpiesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (spies_time.after(court_time), spies_debug));
    }
}

/// ИИ-проверки миссий, таймеры и решения о пленниках — после времени двора.
fn spies_time(
    tables: Option<Res<SimTablesRes>>,
    kt: Option<Res<KnightTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
) {
    let (Some(tables), Some(kt), Some(mut world)) = (tables, kt, world) else {
        return;
    };
    let w = world.bypass_change_detection();
    let n = (w.events.len(), w.spies.log.len(), w.clock.game_ms / 1000);
    w.spies_update(&tables, &kt);
    if (w.events.len(), w.spies.log.len()) != (n.0, n.1) {
        if let Some(last) = w.spies.log.last() {
            info!("шпионы: {:?} ({} → {})", last.kind, last.owner, last.target);
        }
        world.set_changed();
    }
}

/// Отладка для smoke: Shift+H — найм у державы выбранной провинции, Shift+T — поймать её шпиона у нас.
fn spies_debug(
    keys: Res<ButtonInput<KeyCode>>,
    tables: Option<Res<SimTablesRes>>,
    kt: Option<Res<KnightTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    session: Option<Res<Session>>,
) {
    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    if !shift {
        return;
    }
    let (h, t_key) = (
        keys.just_pressed(KeyCode::KeyH),
        keys.just_pressed(KeyCode::KeyT),
    );
    let probe = keys.just_pressed(KeyCode::KeyJ);
    if !(h || t_key || probe) {
        return;
    }
    let (Some(tables), Some(kt), Some(mut world), Some(session)) = (tables, kt, world, session)
    else {
        return;
    };
    let Some(p) = world.player else { return };
    if probe {
        let sel = session.selected;
        let owner = sel
            .and_then(|pid| world.province(pid))
            .and_then(|pr| pr.owner);
        let whose = match owner {
            Some(o) if o == p => "своя",
            Some(_) => "чужая",
            None => "ничья",
        };
        info!("шпионы: выбрана провинция {sel:?}, владелец {owner:?} ({whose})");
        return;
    }
    let Some(e) = session
        .selected
        .and_then(|pid| world.province(pid))
        .and_then(|pr| pr.owner)
        .filter(|&o| o != p)
    else {
        info!("шпионы: отладка — выберите провинцию чужой державы");
        return;
    };
    let t = &tables.0;
    let w = &mut **world;
    w.kingdoms[e].treasury.gold += 2000;
    if h {
        let waiting: Vec<KnightId> = w.kingdoms[e]
            .court
            .infiltrators
            .iter()
            .filter(|i| i.kingdom == p)
            .map(|i| i.knight)
            .collect();
        // купец: у личины-торговца больше всего миссий (кража казны, скандал, аннексия, город)
        let prof = Profession::Merchant;
        match w.hire_knight(t, &kt, e, prof, 0, None) {
            Ok(id) => {
                if let Some(&spy) = waiting.first()
                    && w.spy_cover(p, spy).is_none()
                    && w.kingdoms[e]
                        .court
                        .get(id)
                        .is_some_and(|kn| kn.spy_of.is_none())
                {
                    w.kingdoms[e]
                        .court
                        .infiltrators
                        .retain(|i| !(i.kingdom == p && i.knight == spy));
                    w.kingdoms[e].court.get_mut(id).unwrap().spy_of = Some((p, spy));
                    w.kingdoms[p].court.get_mut(spy).unwrap().task = Task::Infiltrated {
                        target: e,
                        puppet: id,
                    };
                    info!("шпионы: отладка — шпион внедрён принудительно");
                }
                let placed = waiting.iter().any(|&s| w.spy_cover(p, s).is_some());
                info!(
                    "шпионы: отладка — держава {e} наняла рыцаря {id}; наш шпион внедрён: {placed}"
                );
            }
            Err(err) => info!("шпионы: отладка — найм не удался: {err:?}"),
        }
    }
    if t_key {
        match w.hire_knight(t, &kt, e, Profession::Spy, 0, None) {
            Ok(spy) => {
                let face = w.kingdoms[e].court.get(spy).cloned().unwrap_or_default();
                let now = w.clock.game_ms;
                w.jail_spy(t, p, e, spy, face, now);
                info!("шпионы: отладка — шпион державы {e} схвачен при нашем дворе");
            }
            Err(err) => info!("шпионы: отладка — найм шпиона не удался: {err:?}"),
        }
    }
    w.refresh(t);
}
