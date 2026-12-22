//! Двор (Q9): таблицы [`KnightTablesRes`] (`skills.json`, `constants.json`, `spies.json`, `court.json`),
//! имена и навыки королей при старте, время двора (контрразведка) — [`court_time`] каждый кадр.
//! Места и меню на верхней панели рисует `noble_menu.rs`.

use bevy::asset::LoadState;
use bevy::prelude::*;

use super::assets::RawBytes;
use super::load::GameData;
use super::sim::{SimTablesRes, SimWorldRes};
use crate::sim::court::{Knight, Special};
use crate::sim::knights::{KnightSources, KnightTables, profession_key};
use crate::sim::tables::Profession;

/// Шпионы Q13: миссии на карточке, режим «Шпионы», время шпионской службы.
#[path = "spies.rs"]
pub mod spies;

/// Таблицы двора (только чтение).
#[derive(Resource, Deref)]
pub struct KnightTablesRes(pub KnightTables);

#[derive(Resource)]
struct CourtPending(Vec<Handle<RawBytes>>);

pub struct CourtPlugin;

impl Plugin for CourtPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, start_court_loading).add_systems(
            Update,
            (finish_court_loading, init_world_courts, court_time)
                .chain()
                .after(super::ui::ui_clicks),
        );
    }
}

// ---------------------------------------------------------------------------------------------
// загрузка
// ---------------------------------------------------------------------------------------------

fn start_court_loading(mut commands: Commands, assets: Res<AssetServer>) {
    let handles = KnightSources::FILES
        .iter()
        .map(|f| assets.load(format!("data/{f}")))
        .collect();
    commands.insert_resource(CourtPending(handles));
}

fn finish_court_loading(
    mut commands: Commands,
    pending: Option<Res<CourtPending>>,
    assets: Res<AssetServer>,
    raw: Res<Assets<RawBytes>>,
) {
    let Some(pending) = pending else { return };
    for h in &pending.0 {
        if let Some(LoadState::Failed(err)) = assets.get_load_state(h) {
            error!("таблицы двора не загрузились: {err}");
            commands.remove_resource::<CourtPending>();
            return;
        }
    }
    let Some(b) = pending
        .0
        .iter()
        .map(|h| raw.get(h).map(|r| r.0.as_slice()))
        .collect::<Option<Vec<&[u8]>>>()
    else {
        return;
    };
    commands.remove_resource::<CourtPending>();
    let kt = match KnightTables::from_sources(&KnightSources {
        skills: b[0],
        constants: b[1],
        spies: b[2],
        court: b[3],
    }) {
        Ok(t) => t,
        Err(e) => {
            error!("KnightTables: {e}");
            return;
        }
    };
    info!(
        "двор: {} навыков, {} миссий шпионов, {} регионов имён",
        kt.skills.len(),
        kt.missions.len(),
        kt.regions.len()
    );
    commands.insert_resource(KnightTablesRes(kt));
}

/// Имена и навыки королей — один раз, когда есть и мир, и таблицы двора.
fn init_world_courts(
    kt: Option<Res<KnightTablesRes>>,
    data: Option<Res<GameData>>,
    world: Option<ResMut<SimWorldRes>>,
    mut done: Local<bool>,
) {
    if *done {
        return;
    }
    let (Some(kt), Some(data), Some(mut world)) = (kt, data, world) else {
        return;
    };
    world.init_courts(&kt, &data.world);
    *done = true;
}

/// Контрразведка и прочее время двора (после тактов ядра).
fn court_time(
    tables: Option<Res<SimTablesRes>>,
    kt: Option<Res<KnightTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
) {
    let (Some(tables), Some(kt), Some(mut world)) = (tables, kt, world) else {
        return;
    };
    let w = world.bypass_change_detection();
    let n = w.events.len();
    w.court_update(&tables, &kt);
    if w.events.len() != n {
        world.set_changed();
    }
}

pub(super) fn frame_kind(k: &Knight) -> &'static str {
    match k.special {
        Special::Pope => "pope",
        Special::Patriarch => "patriarch",
        Special::Crusader => "crusader",
        Special::None => profession_key(k.profession),
    }
}

/// Вариант рамки 0…5: у маршала — по уровню (каждые 3 уровня), у прочих — по звёздам (флаг
/// `FRAME_GRADE`: в оригинале 6 кадров рамки, правило выбора не замерено).
pub(super) fn frame_cell(kt: &KnightTables, k: &Knight) -> i32 {
    if k.profession == Profession::Marshal {
        (kt.level_for_xp(k.xp) / 3).min(5) as i32
    } else {
        k.stars.min(5) as i32
    }
}

pub(super) fn portrait_src(i: u16, large: bool) -> [i32; 4] {
    let (w, h) = if large { (86, 106) } else { (50, 63) };
    let i = i as i32;
    [(i % 32) * w, (i / 32) * h, w, h]
}
