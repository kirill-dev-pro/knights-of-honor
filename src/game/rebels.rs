//! Бунтовщики и лоялисты (Q18) в Bevy-слое: отладочные клавиши смоука.
//!
//! * **Shift+N** — мятеж в провинции: есть бунтовщики (не лоялисты) → каждому +800 опыта
//!   (знаменитость, звёзды, элитные отряды); нет → принудительный бунт по таблице риска
//!   (`Rebels::SpawnPerc/Count`).
//! * **Shift+L** — лоялисты в провинции: окно 30 мин, покровитель — владелец, 3 отряда.
//!
//! Провинция — выбранная (`Session::selected`), иначе своя с наибольшим риском. Ответ — строка
//! `q18: …` в [`BattleView::msg`] (канал отладочных сообщений Q15) и в консоль; кадр
//! `docs/smoke/q18/` снимает `web/smoke_q18.cjs`.

use bevy::prelude::*;

use super::battle_ui::BattleView;
use super::load::Session;
use super::sim::{SimTablesRes, SimWorldRes};

pub struct RebelsPlugin;

impl Plugin for RebelsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, debug_rebels);
    }
}

fn debug_rebels(
    keys: Res<ButtonInput<KeyCode>>,
    session: Option<Res<Session>>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    mut view: ResMut<BattleView>,
) {
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let loyalists = shift && keys.just_pressed(KeyCode::KeyL);
    let rebels = shift && keys.just_pressed(KeyCode::KeyN);
    if !loyalists && !rebels {
        return;
    }
    let (Some(tables), Some(mut world)) = (tables, world) else {
        return;
    };
    // выбранная провинция, иначе своя с наибольшим риском
    let pid = session.as_ref().and_then(|s| s.selected).or_else(|| {
        let k = world.0.player?;
        world
            .0
            .provinces
            .iter()
            .filter(|p| p.owner == Some(k))
            .max_by_key(|p| p.risk)
            .map(|p| p.id)
    });
    let Some(pid) = pid else {
        view.msg = "q18: нет провинции для бунта.".into();
        return;
    };
    let msg = if loyalists {
        world.0.debug_loyalists(&tables, pid)
    } else {
        world.0.debug_rebels(&tables, pid)
    };
    info!("{msg}");
    view.msg = msg;
}
