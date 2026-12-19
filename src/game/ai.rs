//! ИИ королевств в Bevy (Q21): ядро ходит само внутри `SimWorld::advance` (`crate::sim::ai`); здесь —
//! только таблицы двора для найма и армий ИИ ([`crate::sim::SimWorld::set_knight_tables`]) и строка
//! «ИИ: …» в консоль раз в игровую минуту (отладочный флаг «AI tick»; по ней же смотрит смоук).
//! Войны, мир, договоры и взятые города ИИ видны значками Q11 на политкарте и в бегущей строке слухов.

use std::sync::Arc;

use bevy::prelude::*;

use super::court::KnightTablesRes;
use super::sim::SimWorldRes;
use crate::sim::KnightTables;

pub struct AiPlugin;

impl Plugin for AiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (install_knight_tables, ai_tick_log));
    }
}

/// Таблицы двора — в мир (после старта и после загрузки сохранения: `kt` не сохраняется).
fn install_knight_tables(
    kt: Option<Res<KnightTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    mut shared: Local<Option<Arc<KnightTables>>>,
) {
    let (Some(kt), Some(mut world)) = (kt, world) else {
        return;
    };
    if world.ai.kt.0.is_some() {
        return;
    }
    let arc = shared.get_or_insert_with(|| Arc::new(kt.0.clone())).clone();
    world.bypass_change_detection().set_knight_tables(arc);
}

/// Раз в игровую минуту: счётчики ходов ИИ и последние записи журнала.
fn ai_tick_log(
    world: Option<Res<SimWorldRes>>,
    mut last_min: Local<u64>,
    mut last_note: Local<u64>,
) {
    let Some(world) = world else { return };
    let min = world.clock.game_ms / 60_000;
    if min == *last_min {
        return;
    }
    *last_min = min;
    let s = &world.ai.stats;
    let wars = world.wars.len();
    let armies = world
        .armies
        .armies
        .values()
        .filter(|a| a.owner.is_some_and(|k| world.player != Some(k)))
        .count();
    info!(
        "ИИ: минута {min}, ходов {}/{}, построек {}, наймов {}, армий {} (на карте {armies}), отрядов {}, \
         войн объявлено {} (идёт {wars}), штурмов {}, осад {}, грабежей {}, путей {}, предложений мира {}",
        s.econ_turns,
        s.mil_turns,
        s.builds,
        s.hires,
        s.armies,
        s.recruits,
        s.wars,
        s.attacks,
        s.sieges,
        s.plunders,
        s.routes,
        s.peace_offers
    );
    let fresh: Vec<_> = world
        .ai
        .log
        .iter()
        .filter(|n| n.at_ms > *last_note)
        .collect();
    for n in fresh.iter().rev().take(6).rev() {
        let key = world
            .kingdoms
            .get(n.kingdom)
            .map_or("?", |k| k.key.as_str());
        info!("ИИ {key}: {}", n.what);
    }
    if let Some(n) = world.ai.log.last() {
        *last_note = n.at_ms;
    }
}
