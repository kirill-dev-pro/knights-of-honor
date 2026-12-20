//! Старт кампании (Q4): партия (эпоха, держава, сложность, «боевая пауза»), новый мир ядра, пересборка
//! карты под эпоху и сохранения.
//!
//! * Старт — запрос [`Request::Start`] с экрана выбора (`start.rs`): новый `SimWorld` эпохи с зерном
//!   партии, держава игрока, сложность в `SimConfig`, часы пущены — первый такт идёт через ~5,9 с
//!   (`sim.rs`). Сессия (эпоха, игрок) и окна сбрасываются, карта пересобирается.
//! * Пересборка ([`rebuild_view`]) — всё, что зависит от эпохи и партии, помечено [`PeriodBound`]:
//!   гербы и подписи политкарты, зоны/города/флаги/подписи стратегической карты с уровнями **из ядра**
//!   (`strat::spawn_period_objects`), ряды фигурок населения над своими городами, армии (`army.rs`),
//!   LUT держав — по `Session`. Камера — на столицу игрока.
//! * Сохранение — `SaveGame` ядра (`sim/save.rs`) + вид карты в `extras["view"]` (вид, выбор, камеры,
//!   открытые окна); хранилище — `localStorage` браузера (`koh.save.<n>`, оглавление `koh.saves`),
//!   на нативе — файлы `saves/`. Загрузка возвращает мир, сессию, камеру и окна.
//!
//! Фигурки над городом. Бриф Q4 называл ряд над городом «гарнизоном (6 слотов + стража)», но на кадрах VM
//! 22/37 это **население**: 9 мест, заполненных становится больше со временем (5 → 8), фигурка с вилами —
//! недовольный (`pop_angry`), пустые — контуры `World_icons/empty-pop`. Гарнизон 6 слотов — окно замка
//! (`view_garrison.in2`, Q14). Здесь: мест — min(макс. население, 9), занято — население города, с вилами —
//! ⌈население × риск мятежа %⌉ (интерпретация), только у своих городов (туман войны — Q11).

use bevy::image::{ImageLoaderSettings, ImageSampler};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::army::{Army, SelectedArmy};
use super::front::{Front, Screen};
use super::load::{GameData, PolitFilter, Politmap, Session};
use super::map::{MapCam, MapRoot, POLITMAP_SIZE};
use super::polit::{MapMarker, spawn_period_markers};
use super::sim::{SimLog, SimTablesRes, SimWorldRes};
use super::strat::{
    KingdomArt, StratRoot, StratWorld, TownSite, ViewCams, recolor_flags, spawn_period_objects,
};
use super::text::BitmapText;
use super::ui::{OpenWindows, WinKind};
use crate::data::politmap::ProvinceId;
use crate::data::world::Period;
use crate::sim::save::SaveGame;
use crate::sim::tables::Difficulty;
use crate::sim::{SimConfig, SimWorld};
use crate::view::MapView;
use crate::view::strat::{
    DEFAULT_ZOOM, MAX_ZOOM, MIN_ZOOM, STRAT_SIZE, castle_world, strat_local, world_to_strat,
};
use crate::view::virtual_to_world;

/// Мест в ряду населения над городом (кадр VM 22: 9).
pub const POP_SLOTS: i64 = 9;
/// Шаг фигурок, экранные px.
const POP_STEP: f32 = 18.0;
/// Ряд населения виден с этого зума (как подписи — постоянного экранного размера).
const POP_MIN_ZOOM: f32 = 0.45;
/// Хранилище: оглавление и префикс слотов.
const SAVE_INDEX: &str = "koh.saves";
const SAVE_PREFIX: &str = "koh.save.";
/// Сколько сохранений держим (старые вытесняются).
const SAVE_KEEP: usize = 12;

/// Сущность, которая зависит от эпохи/партии: снимается и ставится заново при старте и загрузке.
#[derive(Component)]
pub struct PeriodBound;

/// Партия.
#[derive(Resource, Debug, Clone)]
pub struct Campaign {
    /// Партию начал игрок (а не мир по умолчанию за главным меню).
    pub started: bool,
    pub difficulty: Difficulty,
    /// «Боевая пауза» экрана выбора: битв ещё нет (Q15) — флаг партии, хранится в сохранении.
    pub battle_pause: bool,
    /// Поколение вида: растёт при старте/загрузке; карта пересобирается, пока `built` отстаёт.
    pub generation: u32,
    pub built: u32,
    /// Вид из загруженного сохранения — применить после пересборки.
    pending_view: Option<ViewState>,
}

impl Default for Campaign {
    fn default() -> Self {
        Self {
            started: false,
            difficulty: Difficulty::Normal,
            battle_pause: true,
            // первая сборка — мир по умолчанию (`sim.rs`: High, держава `human = 1`) за главным меню
            generation: 1,
            built: 0,
            pending_view: None,
        }
    }
}

/// Что попросило меню.
#[derive(Debug, Clone)]
pub enum Request {
    Start {
        period: Period,
        kingdom: usize,
        difficulty: Difficulty,
        battle_pause: bool,
    },
    Save,
    /// Окно «Сохранить игру» (Q22): название игрока; `slot` — переписать это сохранение.
    SaveAs {
        name: String,
        slot: Option<String>,
    },
    /// Автосохранение (Q22): свой слот [`storage::AUTOSAVE_SLOT`], переписывается.
    Autosave,
    Load(String),
    /// В главное меню (после счёта партии — Q22).
    ToMenu,
}

#[derive(Resource, Default, Debug)]
pub struct Requests(pub Vec<Request>);

/// Запись оглавления сохранений.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveEntry {
    pub slot: String,
    pub meta: crate::sim::save::SaveMeta,
    /// Держава и эпоха по-русски — для списка.
    pub title: String,
    /// Когда сохранено: местное время, секунды от 1970 (колонка «Дата» окна сохранений, Q22; 0 — старое).
    #[serde(default)]
    pub saved_at: i64,
}

/// Вид карты в сохранении (`extras["view"]`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ViewState {
    pub political: bool,
    pub selected: Option<ProvinceId>,
    /// Активная камера: центр (px карты) и зум.
    pub center: [f32; 2],
    pub zoom: f32,
    /// Открытые окна (`WinKind` по имени), нижнее первым.
    pub windows: Vec<String>,
}

/// Ряд фигурок населения над городом.
#[derive(Component)]
pub struct PopRow(pub ProvinceId);

#[derive(Component)]
pub struct PopSlot(pub usize);

/// Короткая строка внизу экрана («Игра сохранена»).
#[derive(Component)]
pub struct Toast(Timer);

#[derive(Resource)]
pub struct PopIcons(Handle<Image>);

pub struct CampaignPlugin;

impl Plugin for CampaignPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Campaign>()
            .init_resource::<Requests>()
            .add_systems(Startup, load_pop_icons)
            .add_systems(
                Update,
                (
                    menu_clicks,
                    apply_requests,
                    rebuild_view,
                    update_pop_rows,
                    fade_toasts,
                )
                    .chain()
                    .after(super::ui::ui_clicks)
                    .before(super::strat::sync_view),
            );
    }
}

fn load_pop_icons(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(PopIcons(
        assets
            .load_builder()
            .with_settings(|s: &mut ImageLoaderSettings| s.sampler = ImageSampler::nearest())
            .load("strat/pop_icons.png"),
    ));
}

/// Армии ставятся после пересборки (`army::spawn_armies` с этим условием).
pub fn armies_due(c: Option<Res<Campaign>>, mut last: Local<u32>) -> bool {
    match c {
        Some(c) if c.built > 0 && c.built != *last => {
            *last = c.built;
            true
        }
        _ => false,
    }
}

/// Кнопки Esc-меню (`menu.in2`): «Сохранить игру», «Восстановить игру», «Отставка», «Настройки». Сохранение,
/// загрузка и отставка (с подтверждением) — окна Q22 (`endgame.rs`).
pub fn menu_clicks(
    buttons: Res<ButtonInput<MouseButton>>,
    pointer: Res<super::ui::UiPointer>,
    data: Option<Res<GameData>>,
    mut open: ResMut<OpenWindows>,
    mut front: ResMut<Front>,
    wins: Query<&super::ui::UiWindow>,
) {
    if !open.is_open(WinKind::Menu) || !buttons.just_pressed(MouseButton::Left) {
        return;
    }
    let (Some(data), Some(v)) = (data, pointer.cursor) else {
        return;
    };
    let Some(layout) = data.layout("menu") else {
        return;
    };
    let Some(w) = wins.iter().find(|w| w.kind == WinKind::Menu) else {
        return;
    };
    let hit = |name: &str| {
        layout
            .control(name)
            .is_some_and(|c| c.rect.offset(w.rect.x, w.rect.y).contains(v.x, v.y))
    };
    if hit("save") {
        open.close(WinKind::Menu);
        front.open(Screen::Save);
    } else if hit("load") {
        open.close(WinKind::Menu);
        front.open(Screen::LoadDlg);
    } else if hit("retire") {
        open.close(WinKind::Menu);
        front.open(Screen::Retire);
    } else if hit("prefs") {
        open.close(WinKind::Menu);
        front.open(Screen::Prefs);
    }
}

/// Зерно мира новой партии: от реального времени (у оригинала раскладка особенностей случайна на каждую
/// партию — Q23b); сохраняется в партии.
fn new_seed(time: &Time<Real>) -> u64 {
    let t = time.elapsed().as_nanos() as u64;
    t ^ (t >> 29) ^ 0x9e37_79b9_7f4a_7c15
}

#[allow(clippy::too_many_arguments)]
pub fn apply_requests(
    mut commands: Commands,
    mut requests: ResMut<Requests>,
    data: Option<Res<GameData>>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    session: Option<ResMut<Session>>,
    mut log: Option<ResMut<SimLog>>,
    cam: Res<MapCam>,
    mut campaign: ResMut<Campaign>,
    mut open: ResMut<OpenWindows>,
    mut front: ResMut<Front>,
    time: Res<Time<Real>>,
    // события Q20 (Agent K): планировщик едет в `SaveGame.extras`
    mut events: (
        Option<Res<super::events::EventEngineRes>>,
        Option<ResMut<super::events::EventsLoad>>,
    ),
) {
    if requests.0.is_empty() {
        return;
    }
    let (Some(data), Some(tables), Some(mut world), Some(mut session)) =
        (data, tables, world, session)
    else {
        return; // данные ещё грузятся — запросы подождут
    };
    for r in std::mem::take(&mut requests.0) {
        match r {
            Request::Start {
                period,
                kingdom,
                difficulty,
                battle_pause,
            } => {
                let config = SimConfig {
                    difficulty,
                    ..SimConfig::default()
                };
                let seed = new_seed(&time);
                let mut w = SimWorld::new(&data.world, &tables, period, seed, config);
                w.player = Some(kingdom);
                w.refresh(&tables);
                info!(
                    "партия: {} ({}), сложность {:?}, зерно {seed:#x}",
                    data.world.period(period).kingdoms[kingdom].name.ru,
                    period.key(),
                    difficulty
                );
                world.0 = w;
                *session = fresh_session(period, Some(kingdom));
                campaign.started = true;
                campaign.difficulty = difficulty;
                campaign.battle_pause = battle_pause;
                campaign.generation += 1;
                campaign.pending_view = None;
                open.0.clear();
                front.close();
                if let Some(log) = log.as_mut() {
                    log.events.clear();
                }
            }
            r @ (Request::Save | Request::SaveAs { .. } | Request::Autosave) => {
                let (name, slot, auto) = match r {
                    Request::SaveAs { name, slot } => (name, slot, false),
                    Request::Autosave => (
                        format!("Автосохранение: {}", save_name(&data, &world.0)),
                        Some(storage::AUTOSAVE_SLOT.to_owned()),
                        true,
                    ),
                    _ => (save_name(&data, &world.0), None, false),
                };
                if auto {
                    world.0.mark_autosaved();
                }
                let mut save = SaveGame::capture(&world.0, &name, campaign.battle_pause);
                let view = ViewState {
                    political: session.political,
                    selected: session.selected,
                    center: cam.0.center.to_array(),
                    zoom: cam.0.zoom,
                    windows: open.0.iter().map(|k| format!("{k:?}")).collect(),
                };
                save.extras.insert(
                    "view".into(),
                    serde_json::to_value(&view).expect("вид сериализуется"),
                );
                if let Some(e) = &events.0 {
                    save.extras.insert(super::events::SAVE_KEY.into(), e.save_value());
                }
                let msg = match storage::save_to(&save, &data, slot.as_deref()) {
                    Ok(slot) if auto => {
                        info!("автосохранение в {slot}: {}", save.meta.name);
                        save.meta.name.clone()
                    }
                    Ok(slot) => {
                        info!("сохранено в {slot}: {}", save.meta.name);
                        format!("{} — {}", data.ru("menu_dlg_new;game_save"), save.meta.name)
                    }
                    Err(e) => {
                        error!("сохранение: {e}");
                        format!("Не сохранено: {e}")
                    }
                };
                toast(&mut commands, msg);
            }
            Request::Load(slot) => {
                let loaded = storage::read(&slot)
                    .ok_or_else(|| format!("нет сохранения {slot}"))
                    .and_then(|s| SaveGame::from_json(&s).map_err(|e| e.to_string()));
                match loaded {
                    Ok(save) => {
                        let view: Option<ViewState> = save
                            .extras
                            .get("view")
                            .and_then(|v| serde_json::from_value(v.clone()).ok());
                        info!(
                            "загружено {slot}: {} (такт {})",
                            save.meta.name, save.meta.ticks
                        );
                        let mut w = save.world;
                        w.refresh(&tables);
                        w.clock.paused = false;
                        // автосохранение (Q22) отсчитывает интервал от загрузки
                        w.mark_autosaved();
                        world.0 = w;
                        *session = fresh_session(save.meta.period, save.meta.player);
                        campaign.started = true;
                        campaign.difficulty = save.meta.difficulty;
                        campaign.battle_pause = save.meta.battle_pause;
                        campaign.generation += 1;
                        campaign.pending_view = view;
                        if let Some(l) = events.1.as_mut() {
                            l.0 = Some(save.extras.get(super::events::SAVE_KEY).cloned().unwrap_or_default());
                        }
                        open.0.clear();
                        front.close();
                        if let Some(log) = log.as_mut() {
                            log.events.clear();
                        }
                    }
                    Err(e) => {
                        error!("загрузка: {e}");
                        toast(&mut commands, format!("Не загружено: {e}"));
                    }
                }
            }
            Request::ToMenu => {
                open.0.clear();
                front.open(Screen::Main);
            }
        }
    }
    // за меню мир стоит; оконченная партия (Q22) — тоже
    world.0.clock.paused = front.visible() || world.0.game_over().is_some();
}

fn fresh_session(period: Period, player: Option<usize>) -> Session {
    Session {
        period,
        player,
        selected: None,
        political: false,
        fog: false,
        filter: PolitFilter::default(),
    }
}

/// «Англия, Средневековье — такт 12».
pub fn save_name(data: &GameData, w: &SimWorld) -> String {
    let setup = data.world.period(w.period);
    let who = w
        .player
        .map(|p| setup.kingdoms[p].name.ru.clone())
        .unwrap_or_default();
    let era = data.ru(match w.period {
        Period::Early => "start_europe;early",
        Period::High => "start_europe;high",
        Period::Late => "start_europe;late",
    });
    format!("{who}, {era} — такт {}", w.ticks_done)
}

pub fn toast(commands: &mut Commands, text: String) {
    commands.spawn((
        Toast(Timer::from_seconds(4.0, TimerMode::Once)),
        BitmapText::new(text, "mon_cor_14")
            .color(super::hud::HUD_GOLD)
            .shadow(Color::BLACK),
        Transform::from_translation(
            virtual_to_world(Vec2::new(14.0, 672.0)).extend(super::ui::Z_TOOLTIP),
        ),
    ));
}

pub fn fade_toasts(time: Res<Time>, mut commands: Commands, mut q: Query<(Entity, &mut Toast)>) {
    for (e, mut t) in &mut q {
        if t.0.tick(time.delta()).is_finished() {
            commands.entity(e).despawn();
        }
    }
}

/// Пересобирает всё, что зависит от эпохи и партии, когда отстаёт поколение вида.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn rebuild_view(
    mut commands: Commands,
    mut campaign: ResMut<Campaign>,
    (data, pm, strat, world): (
        Option<Res<GameData>>,
        Option<Res<Politmap>>,
        Option<Res<StratWorld>>,
        Option<Res<SimWorldRes>>,
    ),
    (art, session, cams, selected_army): (
        Option<ResMut<KingdomArt>>,
        Option<ResMut<Session>>,
        Option<ResMut<ViewCams>>,
        Option<ResMut<SelectedArmy>>,
    ),
    assets: Res<AssetServer>,
    icons: Res<PopIcons>,
    mut cam: ResMut<MapCam>,
    mut open: ResMut<OpenWindows>,
    mut images: ResMut<Assets<Image>>,
    old: Query<Entity, Or<(With<PeriodBound>, With<Army>)>>,
    (strat_root, map_root): (
        Option<Single<Entity, With<StratRoot>>>,
        Option<Single<Entity, With<MapRoot>>>,
    ),
) {
    if campaign.built == campaign.generation {
        return;
    }
    let (
        Some(data),
        Some(pm),
        Some(strat),
        Some(mut art),
        Some(world),
        Some(mut session),
        Some(mut cams),
        Some(strat_root),
        Some(map_root),
    ) = (
        data, pm, strat, art, world, session, cams, strat_root, map_root,
    )
    else {
        return;
    };
    let started = bevy::platform::time::Instant::now();
    // мир по умолчанию (`sim.rs`) мог собраться не на той эпохе, что сессия, — сессия следует миру
    if world.period != session.period || world.player != session.player {
        session.period = world.period;
        session.player = world.player;
    }
    for e in &old {
        commands.entity(e).despawn();
    }
    if let Some(mut sel) = selected_army {
        sel.0 = None;
    }
    let period = world.period;
    let setup = data.world.period(period);
    recolor_flags(&mut art, &strat.defs, setup, &mut images);
    let sites = spawn_period_objects(
        &mut commands,
        *strat_root,
        &data,
        period,
        Some(&world.0),
        &strat.defs,
        &art,
    );
    spawn_pop_rows(&mut commands, *strat_root, &sites, &world.0, &icons.0);
    spawn_period_markers(&mut commands, &data, &pm, period, &assets, *map_root);

    // камеры: стратегическая — на столицу игрока 1:1, политическая — вся Европа
    let capital = session
        .player
        .and_then(|p| setup.kingdoms[p].capital)
        .and_then(|c| data.world.province(c))
        .map(|p| world_to_strat(castle_world(p.castle_pt)))
        .unwrap_or(STRAT_SIZE / 2.0);
    let mut sv = MapView::new(STRAT_SIZE);
    sv.min_zoom = MIN_ZOOM;
    sv.max_zoom = MAX_ZOOM;
    sv.zoom = DEFAULT_ZOOM;
    sv.center_on(capital);
    let pv = MapView::new(Vec2::splat(POLITMAP_SIZE));
    cams.strat = sv;
    cams.polit = pv;
    cams.polit_opened = None;
    cams.fresh_strat = true;
    // `sync_view` переносит камеры только при смене вида: активную ставим сами
    cam.0 = if session.political { pv } else { sv };

    if let Some(v) = campaign.pending_view.take() {
        session.political = v.political;
        session.selected = v.selected;
        let mut view = if v.political { pv } else { sv };
        view.zoom = v.zoom.clamp(view.min_zoom, view.max_zoom);
        view.center_on(Vec2::from_array(v.center));
        cam.0 = view;
        if v.political {
            cams.polit = view;
        } else {
            cams.strat = view;
        }
        cams.fresh_strat = false;
        open.0 = v
            .windows
            .iter()
            .filter_map(|n| WinKind::ALL.into_iter().find(|k| format!("{k:?}") == *n))
            .collect();
    }
    campaign.built = campaign.generation;
    info!(
        "карта партии: {} {}, городов {}, пересборка {} мс",
        period.key(),
        session
            .player
            .map_or("—".into(), |p| setup.kingdoms[p].name.ru.clone()),
        sites.len(),
        started.elapsed().as_millis()
    );
}

/// Ряды населения над городами игрока (`PopRow` → 9 `PopSlot`; кадры заполняет [`update_pop_rows`]).
fn spawn_pop_rows(
    commands: &mut Commands,
    root: Entity,
    sites: &[TownSite],
    world: &SimWorld,
    icons: &Handle<Image>,
) {
    let Some(player) = world.player else { return };
    for s in sites {
        let Some(p) = world.provinces.get(s.province as usize - 1) else {
            continue;
        };
        if p.owner != Some(player) {
            continue;
        }
        // под подписью провинции (высота строки `tooltips` ≈ 14 px)
        let at = strat_local(s.title) - Vec2::new(0.0, 15.0);
        let row = commands
            .spawn((
                ChildOf(root),
                PeriodBound,
                PopRow(s.province),
                MapMarker {
                    min_zoom: POP_MIN_ZOOM,
                },
                super::map_layers::Layer::Icons,
                Transform::from_translation(at.extend(s.z)),
                Visibility::Inherited,
            ))
            .id();
        for i in 0..POP_SLOTS as usize {
            let x = (i as f32 - (POP_SLOTS as f32 - 1.0) / 2.0) * POP_STEP;
            commands.spawn((
                ChildOf(row),
                PopSlot(i),
                Sprite {
                    image: icons.clone(),
                    rect: Some(pop_frame(2)),
                    ..default()
                },
                bevy::sprite::Anchor::TOP_CENTER,
                Transform::from_xyz(x, 0.0, 0.001),
                Visibility::Hidden,
            ));
        }
    }
}

/// Кадр `strat/pop_icons.png`: 0 — спокойный, 1 — с вилами, 2 — пустое место.
fn pop_frame(i: u32) -> Rect {
    Rect::new(i as f32 * 30.0, 0.0, (i + 1) as f32 * 30.0, 39.0)
}

/// Сколько мест, жителей и недовольных показывать в ряду города.
pub fn pop_row(max_pop: i64, population: i64, risk_pct: i64) -> (usize, usize, usize) {
    let slots = max_pop.clamp(0, POP_SLOTS) as usize;
    let filled = population.clamp(0, slots as i64) as usize;
    let angry = if risk_pct > 0 {
        ((filled as i64 * risk_pct + 99) / 100).min(filled as i64) as usize
    } else {
        0
    };
    (slots, filled, angry)
}

/// Кадры рядов населения — раз в такт (и сразу после пересборки).
pub fn update_pop_rows(
    world: Option<Res<SimWorldRes>>,
    rows: Query<(&PopRow, &Children)>,
    added: Query<(), Added<PopRow>>,
    mut slots: Query<(&PopSlot, &mut Sprite, &mut Visibility)>,
    mut last: Local<u64>,
) {
    let Some(world) = world else { return };
    if added.is_empty() && *last == world.ticks_done + 1 {
        return;
    }
    *last = world.ticks_done + 1;
    for (row, children) in &rows {
        let Some(p) = world.provinces.get(row.0 as usize - 1) else {
            continue;
        };
        let (n, filled, angry) = pop_row(p.output.max_pop, p.town.population(), p.risk);
        for c in children.iter() {
            let Ok((slot, mut sprite, mut vis)) = slots.get_mut(c) else {
                continue;
            };
            let i = slot.0;
            // ряд центрирован по числу мест: сдвиг пустых мест справа не нужен — прячем лишние
            *vis = if i < n {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
            let frame = if i < angry {
                1
            } else if i < filled {
                0
            } else {
                2
            };
            sprite.rect = Some(pop_frame(frame));
        }
    }
}

/// Хранилище сохранений: `localStorage` в браузере, файлы `saves/` на нативе.
pub mod storage {
    use super::{SAVE_INDEX, SAVE_KEEP, SAVE_PREFIX, SaveEntry};
    use crate::game::load::GameData;
    use crate::sim::save::SaveGame;

    #[cfg(target_arch = "wasm32")]
    fn get(key: &str) -> Option<String> {
        let s = web_sys::window()?.local_storage().ok()??;
        s.get_item(key).ok()?
    }

    #[cfg(target_arch = "wasm32")]
    fn set(key: &str, value: &str) -> Result<(), String> {
        let s = web_sys::window()
            .and_then(|w| w.local_storage().ok().flatten())
            .ok_or("нет localStorage")?;
        s.set_item(key, value)
            .map_err(|e| format!("localStorage: {e:?}"))
    }

    #[cfg(target_arch = "wasm32")]
    fn remove(key: &str) {
        if let Some(s) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
            let _ = s.remove_item(key);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn path(key: &str) -> std::path::PathBuf {
        std::path::Path::new("saves").join(format!("{key}.json"))
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn get(key: &str) -> Option<String> {
        std::fs::read_to_string(path(key)).ok()
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn set(key: &str, value: &str) -> Result<(), String> {
        std::fs::create_dir_all("saves").map_err(|e| e.to_string())?;
        std::fs::write(path(key), value).map_err(|e| e.to_string())
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn remove(key: &str) {
        let _ = std::fs::remove_file(path(key));
    }

    /// Оглавление, новые в конце.
    pub fn list() -> Vec<SaveEntry> {
        get(SAVE_INDEX)
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn read(slot: &str) -> Option<String> {
        get(slot)
    }

    /// Слот автосохранения (Q22): один, переписывается.
    pub const AUTOSAVE_SLOT: &str = "koh.save.auto";

    /// Пишет новое сохранение, возвращает слот.
    pub fn save(save: &SaveGame, data: &GameData) -> Result<String, String> {
        save_to(save, data, None)
    }

    /// Пишет сохранение в `slot` (переписать; запись оглавления встаёт в конец — новейшей) или в новый слот.
    pub fn save_to(save: &SaveGame, data: &GameData, slot: Option<&str>) -> Result<String, String> {
        let mut index = list();
        let slot = match slot {
            Some(s) => s.to_owned(),
            None => {
                let n = index
                    .iter()
                    .filter_map(|e| e.slot.strip_prefix(SAVE_PREFIX)?.parse::<u64>().ok())
                    .max()
                    .map_or(1, |m| m + 1);
                format!("{SAVE_PREFIX}{n}")
            }
        };
        index.retain(|e| e.slot != slot);
        set(&slot, &save.to_json())?;
        let setup = data.world.period(save.meta.period);
        let title = save
            .meta
            .player
            .and_then(|p| setup.kingdoms.get(p))
            .map_or_else(String::new, |k| k.name.ru.clone());
        index.push(SaveEntry {
            slot: slot.clone(),
            meta: save.meta.clone(),
            title,
            saved_at: now_local_secs(),
        });
        while index.len() > SAVE_KEEP {
            remove(&index.remove(0).slot);
        }
        set(SAVE_INDEX, &serde_json::to_string(&index).map_err(|e| e.to_string())?)?;
        Ok(slot)
    }

    /// Удаляет сохранение (кнопка «удалить» окна сохранений, Q22).
    pub fn delete(slot: &str) -> Result<(), String> {
        let mut index = list();
        index.retain(|e| e.slot != slot);
        remove(slot);
        set(SAVE_INDEX, &serde_json::to_string(&index).map_err(|e| e.to_string())?)
    }

    /// Строка хранилища вне сохранений (настройки — `koh.prefs`, Q22).
    pub fn get_raw(key: &str) -> Option<String> {
        get(key)
    }

    pub fn set_raw(key: &str, value: &str) -> Result<(), String> {
        set(key, value)
    }

    /// Местное время, секунды от 1970.
    #[cfg(target_arch = "wasm32")]
    pub fn now_local_secs() -> i64 {
        let d = js_sys::Date::new_0();
        (d.get_time() / 1000.0) as i64 - (d.get_timezone_offset() * 60.0) as i64
    }

    /// Время UTC (на нативе часовой пояс без зависимостей не узнать).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn now_local_secs() -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64)
    }
}

/// Список партий для экрана загрузки: (слот, строка).
pub fn save_list() -> Vec<(String, String)> {
    storage::list()
        .into_iter()
        .rev()
        .map(|e| {
            let m = &e.meta;
            let secs = m.game_ms / 1000;
            (
                e.slot,
                format!("{} · {}:{:02}:{:02}", m.name, secs / 3600, secs / 60 % 60, secs % 60),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::pop_row;

    #[test]
    fn pop_row_slots_filled_angry() {
        // Аквитания, кадр VM 22: 9 мест, 5 жителей, один с вилами
        assert_eq!(pop_row(43, 5, 3), (9, 5, 1));
        assert_eq!(pop_row(5, 3, 0), (5, 3, 0));
        assert_eq!(pop_row(9, 12, 100), (9, 9, 9));
        assert_eq!(pop_row(0, 0, 50), (0, 0, 0));
    }
}
