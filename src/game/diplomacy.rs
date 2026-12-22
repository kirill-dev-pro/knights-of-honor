//! Дипломатия (Q11) в Bevy: заведение отношений, цель аудиенции (клавиша `D`; само окно —
//! `audience.rs`) и раскраска фильтров политкарты «Отношения» / «Дип. отношения» (Num8 / Num9).

use bevy::prelude::*;

use super::load::{PolitFilter, Politmap, Session};
use super::sim::{SimTablesRes, SimWorldRes};
use super::ui::{OpenWindows, WinKind};
use crate::sim::SimWorld;
use crate::view::polit_lut::LUT_W;

/// Отношение пары держав для раскраски.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Icon {
    War,
    Peace,
    Trade,
    Nap,
    Alliance,
}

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
const SEA_NEIGHBOUR_PX: u32 = 64;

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

/// Состояние пары для значка: война > союз > пакт > торговля > долгий мир.
fn pair_icon(w: &SimWorld, p: usize, k: usize) -> Option<Icon> {
    if w.at_war(p, k) {
        Some(Icon::War)
    } else if w.allied(p, k) {
        Some(Icon::Alliance)
    } else if w.has_nap(p, k) {
        Some(Icon::Nap)
    } else if w.has_trade(p, k) {
        Some(Icon::Trade)
    } else if w.diplomacy.truce_left_ms(p, k, w.tick_time_ms()).is_some() {
        Some(Icon::Peace)
    } else {
        None
    }
}

/// Раскраска LUT политкарты по отношениям к игроку (Num8) или по договорам (Num9); строка 0 — цвет
/// провинции по живому владельцу. Вызывается из `polit::update_polit_layer`.
pub fn recolor_lut(lut: &mut [u8], w: &SimWorld, filter: PolitFilter) {
    let Some(p) = w.player else { return };
    for pr in &w.provinces {
        let id = pr.id as usize;
        if id >= LUT_W {
            continue;
        }
        let Some(k) = pr.owner else { continue };
        let c: [u8; 3] = if k == p {
            [200, 60, 50]
        } else if w.kingdoms[k].suzerain == Some(p) {
            [190, 120, 170]
        } else if filter == PolitFilter::Relation {
            let f = (w.relation(p, k) + 1000) as u32 * 255 / 2000;
            [(230 - f * 150 / 255) as u8, (90 + f * 130 / 255) as u8, 80]
        } else {
            match pair_icon(w, p, k) {
                Some(Icon::War) => [200, 20, 20],
                Some(Icon::Alliance) => [40, 80, 230],
                Some(Icon::Nap) => [80, 175, 235],
                Some(Icon::Trade) => [250, 185, 20],
                Some(Icon::Peace) => [150, 235, 150],
                None => [215, 210, 200],
            }
        };
        let i = id * 4;
        lut[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
    }
}
