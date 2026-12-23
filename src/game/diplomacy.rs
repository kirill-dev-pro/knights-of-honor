//! Дипломатия (Q11) в Bevy: заведение отношений, цель аудиенции (клавиша `D`; само окно —
//! `audience.rs`).

use bevy::prelude::*;

use super::load::{Politmap, Session};
use super::sim::{SimTablesRes, SimWorldRes};
use super::ui::{OpenWindows, WinKind};

/// У кого аудиенция.
#[derive(Resource, Default, Debug)]
pub(super) struct DiploUi {
    target: Option<usize>,
}

impl DiploUi {
    /// Аудиенция у державы `k` (портрет её короля на панели, D).
    pub(super) fn aim(&mut self, k: Option<usize>) {
        self.target = k;
    }

    pub(super) fn target(&self) -> Option<usize> {
        self.target
    }
}

pub struct DiplomacyPlugin;

impl Plugin for DiplomacyPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DiploUi>().add_systems(
            Update,
            (diplomacy_setup, diplomacy_keys)
                .chain()
                .after(super::ui::ui_clicks),
        );
    }
}

/// Максимальная ширина пролива (px политкарты 1400×1400) для морской смежности
/// (`PoliticalMap::sea_adjacency`). Замерено по realms.bmp: Дувр (Kent↔Normandy) ≤16,
/// Дания~Швеция 40, Оранто 48, Крит~Hellas 56–64; при 96 открывается всё Средиземноморье
/// (Сицилия~Тунис, Италия~Тунис), но лезут Каспий с Персидским заливом. 64 — минимум,
/// при котором ни одна провинция не остаётся без соседей (иначе висящий один Крит).
/// Англия и Сицилия в 1000-м и так имеют сухопутных соседей (Нормандия, Апулия),
/// поэтому морская смежность — для Крита, Кипра и морских держав. Число правится
/// калибровкой в VM.
pub const SEA_NEIGHBOUR_PX: u32 = 64;

/// Смежность провинций — в ядро (соседи для ИИ), когда есть и мир, и карта.
fn diplomacy_setup(
    pm: Option<Res<Politmap>>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
) {
    let (Some(pm), Some(tables), Some(mut world)) = (pm, tables, world) else {
        return;
    };
    if world.diplomacy.adjacency.is_empty() {
        // «индекс = id − 1» + морская смежность проливов и островов — иначе островная
        // держава никогда не становится кандидатом ИИ; сдвиг и море — в
        // `PoliticalMap::diplomacy_adjacency` (без сдвига ядро читало соседей
        // предыдущей провинции — off-by-one)
        let adj = pm.map.diplomacy_adjacency(&pm.adjacency, SEA_NEIGHBOUR_PX);
        world.set_adjacency(
            adj.into_iter()
                .map(|v| v.into_iter().map(|p| p as u16).collect())
                .collect(),
        );
    }
    if !world.diplomacy.ready {
        world.init_diplomacy(&tables);
        info!(
            "дипломатия: отношения заведены, держав {}, вассалов {}",
            world.kingdoms.len(),
            (0..world.kingdoms.len())
                .filter(|&k| world.is_vassal(k))
                .count()
        );
    }
    // начало партии (Q35): нужны соседи по карте армий; партию постарше — старое сохранение — не трогаем
    let w = world.bypass_change_detection();
    if !w.diplomacy.memory.settled
        && w.clock.game_ms < 2 * w.clock.tick_ms
        && !w.army_map().is_empty()
    {
        world.settle_europe(&tables);
        info!(
            "дипломатия: Европа к началу партии — войн {}, торговых договоров {}, пактов {}",
            world.wars.len(),
            world.trade_agreements.len(),
            world.diplomacy.relations.pacts().count()
        );
    }
}

fn diplomacy_keys(
    keys: Res<ButtonInput<KeyCode>>,
    world: Option<Res<SimWorldRes>>,
    session: Option<Res<Session>>,
    mut open: ResMut<OpenWindows>,
    mut ui: ResMut<DiploUi>,
) {
    let (Some(world), Some(session)) = (world, session) else {
        return;
    };
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    if !keys.just_pressed(KeyCode::KeyD) || shift || open.is_open(WinKind::Town) {
        return;
    }
    if open.is_open(WinKind::Diplomacy) {
        open.close(WinKind::Diplomacy);
        return;
    }
    let Some(p) = world.player else { return };
    let picked = session
        .selected
        .and_then(|id| world.province(id))
        .and_then(|pr| pr.owner)
        .filter(|&o| o != p && world.alive(o));
    let target = picked
        .or(ui.target.filter(|&k| world.alive(k) && k != p))
        .or_else(|| world.neighbours(p).into_iter().find(|&o| o != p));
    ui.aim(target);
    open.open(WinKind::Diplomacy);
}
