//! Экономическое ядро (`crate::sim`, Q5) в Bevy: таблицы и мир кампании — два ресурса
//! ([`SimTablesRes`] только для чтения, [`SimWorldRes`]), такт двигается каждый кадр реальным временем
//! (скорость и пауза — часы ядра). Здесь же казна на верхней панели («Сокровищница»: благочестие, книги,
//! золото и сальдо за такт) — чтобы траты окон (стройка, мгновенная постройка, улучшение города) были видны.
//!
//! Клавиши: `P` / `Pause` — пауза, `]` / `[` — быстрее / медленнее (0,5 / 1 / 2 / 4 / 8, как Numpad +/−
//! оригинала: Numpad +/− в ремейке заняты зумом карты), `Numpad *` — 1,0 ↔ 10,0 (Q23c), с других
//! ступеней — сброс на 1,0.

use bevy::asset::LoadState;
use bevy::prelude::*;

use super::assets::RawBytes;
use super::hud::Z_HUD_TEXT;
use super::load::{GameData, Session};
use super::text::{Align, BitmapText};
use crate::sim::clock::SpeedKey;
use crate::sim::{SimConfig, SimEvent, SimSources, SimTables, SimWorld};
use crate::view::virtual_to_world;

/// Зерно мира по умолчанию (особенности провинций и стартовые города — от него; одна партия = один мир).
pub const DEFAULT_SEED: u64 = 0;
/// Больше этого за кадр не отыгрываем (вкладка в фоне, отладчик): иначе после паузы браузера — лавина тактов.
const MAX_FRAME_MS: f64 = 250.0;
/// Сколько последних событий ядра держать для окон.
const LOG_CAP: usize = 64;

/// Таблицы 1.05 для ядра (только чтение).
#[derive(Resource, Deref)]
pub struct SimTablesRes(pub SimTables);

/// Мир кампании.
#[derive(Resource, Deref, DerefMut)]
pub struct SimWorldRes(pub SimWorld);

/// Последние события ядра (стройка готова, зоны выросли, бунт…) — для окон и сообщений.
#[derive(Resource, Default, Debug)]
pub struct SimLog {
    /// (игровое время, событие), новые в конце.
    pub events: Vec<(u64, SimEvent)>,
    /// Сколько событий записано за всё время (читатели помнят своё «прочитано», Q24 звук).
    pub pushed: u64,
}

impl SimLog {
    /// События, записанные после `seen` (из тех, что ещё в журнале); `seen` догоняет.
    pub fn since(&self, seen: &mut u64) -> &[(u64, SimEvent)] {
        let new = self.pushed.saturating_sub(*seen).min(self.events.len() as u64) as usize;
        *seen = self.pushed;
        &self.events[self.events.len() - new..]
    }

    fn push(&mut self, at: u64, e: SimEvent) {
        self.pushed += 1;
        self.events.push((at, e));
        if self.events.len() > LOG_CAP {
            let extra = self.events.len() - LOG_CAP;
            self.events.drain(..extra);
        }
    }
}

#[derive(Resource)]
struct SimPending(Vec<Handle<RawBytes>>);

/// Строки казны на верхней панели (`top_toolbar.in2`: `txt_piety`, `txt_wood` — книги, `txt_gold`).
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum TreasuryField {
    Piety,
    Books,
    Gold,
    Speed,
}

pub struct SimPlugin;

impl Plugin for SimPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SimLog>()
            .add_systems(Startup, start_sim_loading)
            .add_systems(
                Update,
                (
                    finish_sim_loading,
                    spawn_treasury.run_if(resource_added::<SimWorldRes>),
                    sim_keys,
                    advance_sim,
                    update_treasury,
                    speed_note,
                )
                    .chain(),
            );
    }
}

fn start_sim_loading(mut commands: Commands, assets: Res<AssetServer>) {
    let handles = SimSources::FILES
        .iter()
        .map(|f| assets.load(format!("data/{f}")))
        .collect();
    commands.insert_resource(SimPending(handles));
}

/// Когда пришли 9 таблиц и данные мира — строит `SimTables` и стартовый `SimWorld` эпохи партии.
fn finish_sim_loading(
    mut commands: Commands,
    pending: Option<Res<SimPending>>,
    data: Option<Res<GameData>>,
    session: Option<Res<Session>>,
    assets: Res<AssetServer>,
    raw: Res<Assets<RawBytes>>,
) {
    let (Some(pending), Some(data), Some(session)) = (pending, data, session) else {
        return;
    };
    for h in &pending.0 {
        if let Some(LoadState::Failed(err)) = assets.get_load_state(h) {
            error!("таблицы ядра не загрузились: {err}");
            commands.remove_resource::<SimPending>();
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
    commands.remove_resource::<SimPending>();
    let tables = match SimTables::from_sources(&SimSources {
        constants: b[0],
        buildings: b[1],
        goods: b[2],
        advantages: b[3],
        happiness_rebels: b[4],
        religion: b[5],
        skills: b[6],
        units: b[7],
        kingdoms_provinces: b[8],
    }) {
        Ok(t) => t,
        Err(e) => {
            error!("SimTables: {e}");
            return;
        }
    };
    let mut world = SimWorld::new(
        &data.world,
        &tables,
        session.period,
        DEFAULT_SEED,
        SimConfig::default(),
    );
    world.player = session.player;
    world.refresh(&tables);
    info!(
        "экономика: {} построек, {} провинций, держава игрока {:?}, такт {} мс",
        tables.buildings.len(),
        world.provinces.len(),
        world.player.map(|k| world.kingdoms[k].key.clone()),
        world.clock.tick_ms
    );
    commands.insert_resource(SimTablesRes(tables));
    commands.insert_resource(SimWorldRes(world));
}

fn sim_keys(keys: Res<ButtonInput<KeyCode>>, world: Option<ResMut<SimWorldRes>>) {
    let Some(mut world) = world else { return };
    if keys.any_just_pressed([KeyCode::KeyP, KeyCode::Pause]) {
        world.clock.paused = !world.clock.paused;
    }
    for (key, speed) in [
        (KeyCode::BracketRight, SpeedKey::Faster),
        (KeyCode::BracketLeft, SpeedKey::Slower),
        (KeyCode::NumpadMultiply, SpeedKey::Normal),
    ] {
        if keys.just_pressed(key) {
            world.clock.press(speed);
        }
    }
}

/// Реальное время кадра → игровое (скорость, пауза) → такты ядра; события — в [`SimLog`].
fn advance_sim(
    time: Res<Time>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    mut log: ResMut<SimLog>,
    mut carry: Local<f64>,
) {
    let (Some(tables), Some(mut world)) = (tables, world) else {
        return;
    };
    *carry += (time.delta_secs_f64() * 1000.0).min(MAX_FRAME_MS);
    let ms = carry.floor();
    *carry -= ms;
    if ms < 1.0 {
        return;
    }
    // `advance` меняет мир только когда наступил такт — иначе не трогаем `ResMut` (окна перестраиваются по
    // `is_changed`)
    // `SimWorld::advance` — такты и между ними шаги армий (Q14, 100 игровых мс)
    let w = world.bypass_change_detection();
    let ticks = w.advance(&tables, ms as u64);
    let events = w.take_events();
    let now = w.clock.game_ms;
    if ticks > 0 || !events.is_empty() {
        world.set_changed();
    }
    for e in events {
        log.push(now, e);
    }
}

fn spawn_treasury(mut commands: Commands, data: Res<GameData>) {
    let Some(top) = data.layout("top_toolbar") else {
        return;
    };
    let root = commands
        .spawn((
            super::screen::At(crate::view::Place::TopRight),
            Transform::from_translation(virtual_to_world(Vec2::ZERO).extend(Z_HUD_TEXT + 1.0)),
            Visibility::Inherited,
        ))
        .id();
    for (name, field) in [
        ("txt_piety", TreasuryField::Piety),
        ("txt_wood", TreasuryField::Books),
        ("txt_gold", TreasuryField::Gold),
    ] {
        let Some(c) = top.control(name) else { continue };
        commands.spawn((
            ChildOf(root),
            field,
            BitmapText::new("", "notices")
                .color(Color::WHITE)
                .shadow(Color::BLACK),
            Transform::from_xyz(c.rect.x as f32, -(c.rect.y as f32), 0.0),
        ));
    }
    // «ПАУЗА» под табличкой «Сокровищница»
    commands.spawn((
        ChildOf(root),
        TreasuryField::Speed,
        BitmapText::new("", "notices")
            .color(Color::WHITE)
            .shadow(Color::BLACK)
            .align(Align::Right)
            .width(120.0),
        Transform::from_xyz(845.0, -73.0, 0.0),
    ));
    commands.spawn((
        SpeedNote::default(),
        super::screen::At(crate::view::Place::TopLeft),
        BitmapText::new("", "window").color(Color::WHITE),
        Transform::from_translation(
            crate::view::virtual_to_world(Vec2::new(10.0, 101.0)).extend(super::hud::Z_HUD),
        ),
    ));
}

/// «Скорость: 2.0» слева под верхней панелью — на несколько секунд после смены скорости.
#[derive(Component, Default)]
struct SpeedNote {
    pct: u32,
    until: f32,
}

/// Сколько секунд видна надпись.
const SPEED_NOTE_S: f32 = 5.0;

fn speed_note(
    time: Res<Time>,
    world: Option<Res<SimWorldRes>>,
    mut note: Query<(&mut SpeedNote, &mut BitmapText)>,
) {
    let Some(world) = world else { return };
    let pct = world.clock.speed_pct();
    for (mut n, mut t) in &mut note {
        if n.pct != pct {
            if n.pct != 0 {
                n.until = time.elapsed_secs() + SPEED_NOTE_S;
            }
            n.pct = pct;
        }
        let s = if time.elapsed_secs() < n.until {
            format!("Скорость: {:.1}", pct as f32 / 100.0)
        } else {
            String::new()
        };
        if t.text != s {
            t.text = s;
        }
    }
}

fn update_treasury(
    world: Option<Res<SimWorldRes>>,
    mut texts: Query<(&TreasuryField, &mut BitmapText)>,
) {
    let Some(world) = world else { return };
    if !world.is_changed() {
        return;
    }
    let Some(k) = world.player else { return };
    let kd = &world.kingdoms[k];
    for (f, mut t) in &mut texts {
        let s = match f {
            TreasuryField::Piety => kd.treasury.piety.to_string(),
            TreasuryField::Books => kd.treasury.books.to_string(),
            // сальдо такта — зелёным/красным следом (Q25, `tablets.rs`)
            TreasuryField::Gold => kd.treasury.gold.to_string(),
            TreasuryField::Speed => {
                if world.clock.paused {
                    "ПАУЗА".into()
                } else {
                    String::new()
                }
            }
        };
        if t.text != s {
            t.text = s;
        }
    }
}
