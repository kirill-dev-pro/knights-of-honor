//! События Q20 в Bevy: планировщик (`crate::sim::events*`) поверх [`SimWorldRes`], свиток-пергамент
//! (`message_pic_dlg.in2`: сепиевая иллюстрация слева, красная восковая печать, заголовок, RU-текст с
//! выделением `%5…%`, кнопки выбора с описанием), иконки сообщений 1.05 стопкой справа (новое — с
//! печатью, срок — цифрами) и журнал в духе `logs/events.htm` (клавиша J).
//!
//! Клавиши: `J` — журнал и состояние планировщика, `Esc` — закрыть свиток, `Shift+E` — отладка: следующее
//! событие игроку сейчас (по кругу 14 типов, у воссоединения — по кругу 16 файлов).
//!
//! Данные — `data/events.json` и `ui/events/*.png` (`web/prepare_events_assets.py`).

use std::collections::HashMap;

use bevy::asset::LoadState;
use bevy::image::{ImageLoaderSettings, ImageSampler};
use bevy::prelude::*;
use bevy::sprite::Anchor;

use super::assets::RawBytes;
use super::court::KnightTablesRes;
use super::hud::Z_HUD_TEXT;
use super::load::GameData;
use super::sim::{SimTablesRes, SimWorldRes};
use super::text::{Align, BitmapText, Fonts};
use super::ui::{OpenWindows, UiPointer, Z_TOOLTIP, Z_WINDOW};
use crate::data::screens::IRect;
use crate::data::world::Period;
use crate::sim::events::{
    ChoiceResult, EventEngine, EventError, EventKind, EventTables, Outcome, Phase,
};
use crate::sim::events_text::{
    EventTexts, Scroll, TextCtx, clock, kind_name, markup_rgb, msg_icon, parse_markup, strip_markup,
};
use crate::view::{Place, virtual_to_world};

/// Свиток: `wndrectwh = -1,150,514,500` → по центру экрана 1024.
const SCROLL: IRect = IRect::new(255, 150, 514, 500);
/// Пергамент `msg_back.png` — верхние 432 пикселя окна; ниже висят печать и описание кнопки.
const BACK_H: i32 = 432;
const CLOSE: IRect = IRect::new(462, 24, 26, 24);
/// Правая колонка текста (`message_txt` x = 247, ширина 230).
const COL_X: i32 = 247;
const COL_W: i32 = 230;
/// Описание кнопки под пергаментом (`btn_description` у `questevent_dlg`).
const DESC: IRect = IRect::new(150, 436, 350, 60);

/// Иконки справа: 76×52, шаг 56, от верхней панели до миникарты.
const ICON_X: i32 = 1024 - 76 - 6;
const ICON_Y: i32 = 108;
const ICON_W: i32 = 76;
const ICON_H: i32 = 52;
const ICON_STEP: i32 = 56;
const ICON_MAX: usize = 8;

/// Журнал (J).
const JOURNAL: IRect = IRect::new(96, 104, 832, 540);

const INK: Color = Color::srgb(59.0 / 255.0, 54.0 / 255.0, 24.0 / 255.0);
const INK_DIM: Color = Color::srgb(0.47, 0.42, 0.33);
const TITLE_NEUTRAL: Color = Color::srgb(0.08, 0.06, 0.04);
const TITLE_BAD: Color = Color::srgb(175.0 / 255.0, 34.0 / 255.0, 45.0 / 255.0);
const TITLE_GOOD: Color = Color::srgb(33.0 / 255.0, 136.0 / 255.0, 9.0 / 255.0);
const GOLD: Color = Color::srgb(0.93, 0.80, 0.52);
const PANEL: Color = Color::srgba(0.07, 0.06, 0.04, 0.94);
/// Журнал — непрозрачный: подписи карты под ним не просвечивают.
const JOURNAL_BG: Color = Color::srgb(0.07, 0.06, 0.04);

/// Таблицы событий (`questinfo.ini`, `unite_*.ini`).
#[derive(Resource, Deref)]
pub struct EventTablesRes(pub EventTables);

/// Тексты и оформление свитков.
#[derive(Resource, Deref)]
pub struct EventTextsRes(pub EventTexts);

/// Планировщик партии (сохраняется вместе с миром: [`EventEngine::to_json`]).
/// Ключ планировщика в `SaveGame.extras` (сохранения Q4, `campaign.rs`).
pub const SAVE_KEY: &str = "events";

/// Мост к сохранениям Q4 без зависимости событий от кампании: при загрузке `campaign.rs` кладёт сюда
/// `extras[SAVE_KEY]` (`Null` — в сохранении событий нет), и `sync_engine` поднимает планировщик из него.
#[derive(Resource, Default)]
pub struct EventsLoad(pub Option<serde_json::Value>);

#[derive(Resource)]
pub struct EventEngineRes {
    pub engine: EventEngine,
    /// Мир, для которого создан планировщик: (зерно, эпоха, игрок).
    sig: (u64, Period, Option<usize>),
    /// Сколько строк журнала уже напечатано в консоль.
    printed: usize,
}

#[derive(Resource)]
struct EventsPending(Handle<RawBytes>);

#[derive(Resource)]
struct EventsArt {
    back: Handle<Image>,
    seal: Handle<Image>,
    icons: Handle<Image>,
    ills: HashMap<String, Handle<Image>>,
}

/// Что открыто и что под курсором.
#[derive(Resource, Default)]
struct EventsUi {
    scroll: Option<u32>,
    /// Время открытия (анимация разворота).
    opened: f32,
    hover: Option<u8>,
    journal: bool,
    /// Ответ ядра на последний щелчок (кнопка недоступна…).
    msg: String,
    /// Отладка: следующий квест `Shift+E` и воссоединение `Shift+U`.
    demo: usize,
    demo_unite: usize,
}

#[derive(Clone, Debug, PartialEq)]
enum Act {
    Open(u32),
    Button(u8),
    Close,
    CloseJournal,
}

#[derive(Clone, Debug)]
struct Hit {
    rect: IRect,
    act: Act,
    tip: String,
}

/// Области щелчков (экранные координаты).
#[derive(Resource, Default)]
struct EventHits {
    icons: Vec<Hit>,
    scroll: Vec<Hit>,
    journal: Vec<Hit>,
}

#[derive(Component)]
struct IconsRoot;
#[derive(Component)]
struct ScrollRoot;
#[derive(Component)]
struct JournalRoot;
#[derive(Component)]
struct EventTip;
#[derive(Component)]
struct EventTipBack;

pub struct EventsPlugin;

impl Plugin for EventsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<EventsUi>()
            .init_resource::<EventHits>()
            .add_systems(Startup, start_events_loading)
            .init_resource::<EventsLoad>()
            .add_systems(
                Update,
                (events_pointer, events_escape)
                    .after(super::ui::update_pointer)
                    .before(super::ui::hotkeys),
            )
            .add_systems(
                Update,
                (
                    finish_events_loading,
                    spawn_events_ui.run_if(resource_added::<EventsArt>),
                    sync_engine,
                    run_events,
                    events_keys,
                    events_input,
                    rebuild_icons,
                    rebuild_scroll,
                    rebuild_journal,
                    unroll_scroll,
                    events_tooltip,
                )
                    .chain()
                    .after(super::ui::ui_clicks),
            );
    }
}

// ---------------------------------------------------------------------------------------------
// загрузка и планировщик
// ---------------------------------------------------------------------------------------------

fn start_events_loading(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(EventsPending(assets.load("data/events.json")));
}

fn nearest(assets: &AssetServer, path: &str) -> Handle<Image> {
    assets
        .load_builder()
        .with_settings(|s: &mut ImageLoaderSettings| s.sampler = ImageSampler::nearest())
        .load(path.to_owned())
}

fn finish_events_loading(
    mut commands: Commands,
    pending: Option<Res<EventsPending>>,
    tables: Option<Res<SimTablesRes>>,
    assets: Res<AssetServer>,
    raw: Res<Assets<RawBytes>>,
) {
    let (Some(pending), Some(tables)) = (pending, tables) else {
        return;
    };
    if let Some(LoadState::Failed(err)) = assets.get_load_state(&pending.0) {
        error!("events.json не загрузился: {err}");
        commands.remove_resource::<EventsPending>();
        return;
    }
    let Some(bytes) = raw.get(&pending.0).map(|r| r.0.clone()) else {
        return;
    };
    commands.remove_resource::<EventsPending>();
    let (et, texts) = match (
        EventTables::from_json(&bytes, &tables),
        EventTexts::from_json(&bytes),
    ) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => {
            error!("события: {e}");
            return;
        }
    };
    let ills = texts
        .illustrations
        .values()
        .map(|p| (p.clone(), assets.load(p.clone())))
        .collect();
    commands.insert_resource(EventsArt {
        back: assets.load(texts.back.clone()),
        seal: assets.load(texts.seal.clone()),
        icons: nearest(&assets, &texts.msg_icons),
        ills,
    });
    info!(
        "события: {} типов questinfo, {} воссоединений, {} текстов",
        et.quests.len(),
        et.unite.len(),
        texts.blocks.len()
    );
    commands.insert_resource(EventTablesRes(et));
    commands.insert_resource(EventTextsRes(texts));
}

impl EventEngineRes {
    /// Состояние планировщика для `SaveGame.extras[SAVE_KEY]`.
    pub fn save_value(&self) -> serde_json::Value {
        serde_json::to_value(&self.engine).expect("EventEngine сериализуется")
    }
}

/// Планировщик для текущего мира: новый мир (зерно, эпоха, игрок) — новый планировщик; загруженное
/// сохранение — планировщик из него.
fn sync_engine(
    mut commands: Commands,
    et: Option<Res<EventTablesRes>>,
    world: Option<Res<SimWorldRes>>,
    data: Option<Res<GameData>>,
    engine: Option<Res<EventEngineRes>>,
    mut load: ResMut<EventsLoad>,
    mut ui: ResMut<EventsUi>,
) {
    let (Some(et), Some(world)) = (et, world) else {
        return;
    };
    let sig = (world.seed, world.period, world.player);
    if let Some(v) = load.0.take() {
        let restored = (!v.is_null())
            .then(|| serde_json::from_value::<EventEngine>(v))
            .and_then(|r| {
                r.map_err(|e| warn!("события в сохранении не читаются: {e}"))
                    .ok()
            });
        let engine = match restored {
            Some(e) => {
                info!(
                    "планировщик событий из сохранения: {} активных, {} строк журнала",
                    e.active.len(),
                    e.journal.len()
                );
                e
            }
            None => EventEngine::new(&et, &world, data.as_ref().map(|d| &d.world)),
        };
        *ui = EventsUi::default();
        let printed = engine.journal.len();
        commands.insert_resource(EventEngineRes {
            engine,
            sig,
            printed,
        });
        return;
    }
    if engine.as_ref().is_some_and(|e| e.sig == sig) {
        return;
    }
    let engine = EventEngine::new(&et, &world, data.as_ref().map(|d| &d.world));
    info!(
        "планировщик событий: зерно {}, эпоха {}, игрок {:?}",
        sig.0,
        sig.1.key(),
        sig.2.map(|k| world.kingdoms[k].key.clone())
    );
    *ui = EventsUi::default();
    commands.insert_resource(EventEngineRes {
        engine,
        sig,
        printed: 0,
    });
}

/// Догнать игровое время: проверки раз в 5 с, сроки, ход заданий. Мир помечается изменённым, только если
/// события его тронули (окна перестраиваются по `is_changed`).
#[allow(clippy::too_many_arguments)]
fn run_events(
    tables: Option<Res<SimTablesRes>>,
    et: Option<Res<EventTablesRes>>,
    texts: Option<Res<EventTextsRes>>,
    data: Option<Res<GameData>>,
    kt: Option<Res<KnightTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    engine: Option<ResMut<EventEngineRes>>,
    mut last: Local<u64>,
) {
    let (Some(tables), Some(et), Some(mut world), Some(mut engine)) = (tables, et, world, engine)
    else {
        return;
    };
    let now = world.clock.game_ms;
    if now == *last && !engine.is_changed() {
        return;
    }
    *last = now;
    let res = engine.bypass_change_detection();
    let before = (
        res.engine.journal.len(),
        res.engine.active.len(),
        res.engine.next_id,
    );
    let w = world.bypass_change_detection();
    res.engine.update(&tables, &et, w);
    if let Some(kt) = kt.as_ref() {
        res.engine.name_knights(kt, w);
    }
    let after = (
        res.engine.journal.len(),
        res.engine.active.len(),
        res.engine.next_id,
    );
    if before != after {
        engine.set_changed();
        world.set_changed();
    }
    // журнал — в консоль (сверка расписания, smoke)
    let (Some(texts), Some(data)) = (texts, data) else {
        return;
    };
    let len = engine.engine.journal.len();
    if engine.printed >= len {
        return;
    }
    let lines: Vec<String> = {
        let e = &engine.engine;
        let c = TextCtx {
            t: &tables,
            et: &et,
            texts: &texts,
            decl: &data.declension,
            kt: kt.as_deref().map(|k| &k.0),
            engine: e,
            w: &world,
        };
        e.journal[engine.printed.min(len)..]
            .iter()
            .map(|j| {
                let (cat, _, text) = c.journal_line(j);
                format!("событие {}   {cat}: {text}", clock(j.at_ms))
            })
            .collect()
    };
    for l in lines {
        info!("{l}");
    }
    engine.bypass_change_detection().printed = len;
}

// ---------------------------------------------------------------------------------------------
// ввод
// ---------------------------------------------------------------------------------------------

/// Курсор над иконками, свитком или журналом — карта и армии щелчок не получают.
fn events_pointer(ui: Res<EventsUi>, hits: Res<EventHits>, mut pointer: ResMut<UiPointer>) {
    if (ui.scroll.is_some() && pointer.over(Place::Center, SCROLL))
        || (ui.journal && pointer.over(Place::Center, JOURNAL))
    {
        pointer.claim(Place::Center);
    } else if hits
        .icons
        .iter()
        .any(|h| pointer.over(Place::TopRight, h.rect))
    {
        pointer.claim(Place::TopRight);
    }
}

/// Esc закрывает свиток, затем журнал — и не доходит до `ui::hotkeys` (иначе открылось бы меню).
fn events_escape(mut keys: ResMut<ButtonInput<KeyCode>>, mut ui: ResMut<EventsUi>) {
    if !keys.just_pressed(KeyCode::Escape) {
        return;
    }
    if ui.scroll.is_some() {
        ui.scroll = None;
    } else if ui.journal {
        ui.journal = false;
    } else {
        return;
    }
    keys.clear_just_pressed(KeyCode::Escape);
}

#[allow(clippy::too_many_arguments)]
fn events_keys(
    keys: Res<ButtonInput<KeyCode>>,
    tables: Option<Res<SimTablesRes>>,
    et: Option<Res<EventTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    engine: Option<ResMut<EventEngineRes>>,
    mut open: ResMut<OpenWindows>,
    mut ui: ResMut<EventsUi>,
    time: Res<Time>,
) {
    if keys.just_pressed(KeyCode::KeyJ) {
        ui.journal = !ui.journal;
    }
    // отладка и smoke: Shift+E — 13 квестов по кругу, Shift+U — воссоединения текущей эпохи по кругу
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let quest = shift && keys.just_pressed(KeyCode::KeyE);
    let unite = shift && keys.just_pressed(KeyCode::KeyU);
    if quest || unite {
        let (Some(tables), Some(et), Some(mut world), Some(mut engine)) =
            (tables, et, world, engine)
        else {
            return;
        };
        let (kind, variant) = if quest {
            let kinds = EventKind::QUESTS;
            let n = ui.demo;
            ui.demo += 1;
            (kinds[n % kinds.len()], n / kinds.len())
        } else {
            let mut list: Vec<usize> = (0..et.unite.len())
                .filter(|&i| et.unite[i].periods.contains(&world.period))
                .collect();
            if list.is_empty() {
                list = (0..et.unite.len()).collect();
            }
            let n = ui.demo_unite;
            ui.demo_unite += 1;
            (EventKind::UniteRegion, list[n % list.len()])
        };
        if let Some(id) = engine
            .engine
            .debug_offer(&tables, &et, &mut world, kind, variant)
        {
            ui.scroll = Some(id);
            ui.opened = time.elapsed_secs();
            ui.msg.clear();
            engine.engine.mark_seen(id);
            open.0.clear();
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn events_input(
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    pointer: Res<UiPointer>,
    hits: Res<EventHits>,
    tables: Option<Res<SimTablesRes>>,
    et: Option<Res<EventTablesRes>>,
    kt: Option<Res<KnightTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    engine: Option<ResMut<EventEngineRes>>,
    mut open: ResMut<OpenWindows>,
    mut ui: ResMut<EventsUi>,
    time: Res<Time>,
) {
    // наведение на кнопку свитка — её описание под пергаментом
    let hover = pointer.at(Place::Center).zip(ui.scroll).and_then(|(v, _)| {
        hits.scroll
            .iter()
            .find(|h| h.rect.contains(v.x, v.y))
            .and_then(|h| match h.act {
                Act::Button(b) => Some(b),
                _ => None,
            })
    });
    if ui.hover != hover {
        ui.hover = hover;
    }
    // 1…4 — кнопки открытого свитка по порядку; иначе щелчок
    let digit = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
    ]
    .iter()
    .position(|&k| keys.just_pressed(k));
    let icon = pointer
        .at(Place::TopRight)
        .and_then(|v| hits.icons.iter().find(|h| h.rect.contains(v.x, v.y)))
        .map(|h| h.act.clone());
    let act = match (digit, pointer.at(Place::Center)) {
        (Some(n), _) if ui.scroll.is_some() => hits
            .scroll
            .iter()
            .filter(|h| matches!(h.act, Act::Button(_)))
            .nth(n)
            .map(|h| h.act.clone()),
        (_, Some(v)) if buttons.just_pressed(MouseButton::Left) => {
            let list: &[Hit] = if icon.is_some() {
                &[]
            } else if ui.scroll.is_some() && SCROLL.contains(v.x, v.y) {
                &hits.scroll
            } else if ui.journal && JOURNAL.contains(v.x, v.y) {
                &hits.journal
            } else {
                &[]
            };
            list.iter()
                .find(|h| h.rect.contains(v.x, v.y))
                .map(|h| h.act.clone())
                .or(icon)
        }
        _ => None,
    };
    let Some(act) = act else { return };
    let (Some(tables), Some(et), Some(mut world), Some(mut engine)) = (tables, et, world, engine)
    else {
        return;
    };
    match act {
        Act::Open(id) => {
            if ui.scroll == Some(id) {
                ui.scroll = None;
                return;
            }
            ui.scroll = Some(id);
            ui.opened = time.elapsed_secs();
            ui.msg.clear();
            engine.engine.mark_seen(id);
            // свиток модален: окна под ним закрываются
            open.0.clear();
        }
        Act::Close => ui.scroll = None,
        Act::CloseJournal => ui.journal = false,
        Act::Button(b) => {
            let Some(id) = ui.scroll else { return };
            let res = engine.engine.choose(&tables, &et, &mut world, id, b);
            if let Some(kt) = kt.as_ref() {
                engine.engine.name_knights(kt, &mut world);
            }
            match res {
                Ok(ChoiceResult::Done | ChoiceResult::Running | ChoiceResult::Deferred) => {
                    ui.scroll = None;
                    ui.msg.clear();
                }
                Err(EventError::Disabled(why)) => ui.msg = format!("Нельзя: {why}."),
                Err(EventError::NoEvent) => ui.scroll = None,
                Err(EventError::BadButton) => {}
            }
            world.set_changed();
        }
    }
}

// ---------------------------------------------------------------------------------------------
// рисование
// ---------------------------------------------------------------------------------------------

/// Рисует детей `parent` в его координатах (y вниз) и копит области щелчков в экранных.
struct Paint<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    parent: Entity,
    origin: (i32, i32),
    hits: Vec<Hit>,
}

impl Paint<'_, '_, '_> {
    fn sprite(&mut self, img: &Handle<Image>, src: Option<[i32; 4]>, x: i32, y: i32, z: f32) {
        self.commands.spawn((
            ChildOf(self.parent),
            Sprite {
                image: img.clone(),
                rect: src.map(|[sx, sy, w, h]| {
                    Rect::new(sx as f32, sy as f32, (sx + w) as f32, (sy + h) as f32)
                }),
                ..default()
            },
            Anchor::TOP_LEFT,
            Transform::from_xyz(x as f32, -y as f32, z),
        ));
    }

    fn fill(&mut self, color: Color, x: i32, y: i32, w: i32, h: i32, z: f32) {
        self.commands.spawn((
            ChildOf(self.parent),
            Sprite::from_color(color, Vec2::new(w as f32, h as f32)),
            Anchor::TOP_LEFT,
            Transform::from_xyz(x as f32, -y as f32, z),
        ));
    }

    fn frame(&mut self, color: Color, x: i32, y: i32, w: i32, h: i32, z: f32) {
        self.fill(color, x, y, w, 1, z);
        self.fill(color, x, y + h - 1, w, 1, z);
        self.fill(color, x, y, 1, h, z);
        self.fill(color, x + w - 1, y, 1, h, z);
    }

    #[allow(clippy::too_many_arguments)]
    fn text(
        &mut self,
        s: impl Into<String>,
        font: &str,
        color: Color,
        x: f32,
        y: f32,
        width: Option<f32>,
        align: Align,
        shadow: Option<Color>,
    ) {
        let mut t = BitmapText::new(s, font).color(color).align(align);
        if let Some(w) = width {
            t = t.width(w);
        }
        if let Some(sh) = shadow {
            t = t.shadow(sh);
        }
        self.commands
            .spawn((ChildOf(self.parent), t, Transform::from_xyz(x, -y, 0.6)));
    }

    fn hit(&mut self, x: i32, y: i32, w: i32, h: i32, act: Act, tip: impl Into<String>) {
        self.hits.push(Hit {
            rect: IRect::new(self.origin.0 + x, self.origin.1 + y, w, h),
            act,
            tip: tip.into(),
        });
    }
}

/// Слово цветного текста.
struct Token {
    text: String,
    color: Option<char>,
    space_before: bool,
    newline: bool,
}

fn tokens(s: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let (mut space, mut newline) = (false, false);
    for span in parse_markup(s) {
        let mut word = String::new();
        let mut flush = |word: &mut String, space: &mut bool, newline: &mut bool| {
            if !word.is_empty() {
                out.push(Token {
                    text: std::mem::take(word),
                    color: span.color,
                    space_before: *space,
                    newline: *newline,
                });
                *space = false;
                *newline = false;
            }
        };
        for ch in span.text.chars() {
            if ch.is_whitespace() {
                flush(&mut word, &mut space, &mut newline);
                space = true;
                newline |= ch == '\n';
            } else {
                word.push(ch);
            }
        }
        flush(&mut word, &mut space, &mut newline);
    }
    out
}

/// Строки цветного текста: (цвет, текст, x) кусками одного цвета.
type RichLine = Vec<(Option<char>, String, f32)>;

fn layout_rich(fonts: &Fonts, font: &str, s: &str, width: f32) -> Vec<RichLine> {
    let space = fonts.measure(font, " ").max(3.0);
    let mut lines: Vec<RichLine> = vec![Vec::new()];
    let mut x = 0.0f32;
    for tok in tokens(s) {
        let tw = fonts.measure(font, &tok.text);
        let sw = if tok.space_before && x > 0.0 {
            space
        } else {
            0.0
        };
        // приклеенное слово (`%5Англии%.`) не переносится отдельно
        if tok.newline || (x > 0.0 && tok.space_before && x + sw + tw > width) {
            lines.push(Vec::new());
            x = 0.0;
        }
        let sw = if x > 0.0 && tok.space_before {
            space
        } else {
            0.0
        };
        let line = lines.last_mut().unwrap();
        match line.last_mut() {
            Some((c, text, _)) if *c == tok.color => {
                if sw > 0.0 {
                    text.push(' ');
                }
                text.push_str(&tok.text);
            }
            _ => line.push((tok.color, tok.text.clone(), x + sw)),
        }
        x += sw + tw;
    }
    lines
}

fn markup_color(c: Option<char>, base: Color) -> Color {
    c.and_then(markup_rgb)
        .map_or(base, |[r, g, b]| Color::srgb_u8(r, g, b))
}

/// Цветной текст с переносом; возвращает высоту.
#[allow(clippy::too_many_arguments)]
fn rich(
    p: &mut Paint,
    fonts: &Fonts,
    s: &str,
    font: &str,
    base: Color,
    x: i32,
    y: i32,
    width: i32,
) -> i32 {
    let lh = fonts.height(font);
    let lines = layout_rich(fonts, font, s, width as f32);
    for (i, line) in lines.iter().enumerate() {
        for (c, text, dx) in line {
            p.text(
                text.clone(),
                font,
                markup_color(*c, base),
                x as f32 + dx,
                y as f32 + i as f32 * lh,
                None,
                Align::Left,
                None,
            );
        }
    }
    (lines.len() as f32 * lh).ceil() as i32
}

fn spawn_events_ui(mut commands: Commands) {
    commands.spawn((
        IconsRoot,
        super::screen::At(Place::TopRight),
        Transform::from_translation(virtual_to_world(Vec2::ZERO).extend(Z_HUD_TEXT + 2.0)),
        Visibility::Inherited,
    ));
    commands.spawn((
        ScrollRoot,
        Transform::from_translation(
            virtual_to_world(Vec2::new(SCROLL.x as f32, SCROLL.y as f32)).extend(Z_WINDOW + 40.0),
        ),
        Visibility::Hidden,
    ));
    commands.spawn((
        JournalRoot,
        Transform::from_translation(
            virtual_to_world(Vec2::new(JOURNAL.x as f32, JOURNAL.y as f32)).extend(Z_WINDOW + 36.0),
        ),
        Visibility::Hidden,
    ));
    let tip = commands
        .spawn((
            EventTip,
            super::screen::At(Place::TopRight),
            Transform::from_xyz(0.0, 0.0, Z_TOOLTIP + 2.0),
            Visibility::Hidden,
        ))
        .id();
    commands.spawn((
        ChildOf(tip),
        EventTipBack,
        Sprite::from_color(PANEL, Vec2::ONE),
        Anchor::TOP_LEFT,
        Transform::from_xyz(-5.0, 4.0, 0.0),
    ));
    commands.spawn((
        ChildOf(tip),
        BitmapText::new("", "mon_cor_14")
            .color(GOLD)
            .shadow(Color::BLACK)
            .width(TIP_W),
        Transform::from_xyz(0.0, 0.0, 0.1),
    ));
}

const TIP_W: f32 = 300.0;

/// Контекст текстов (всё, что есть).
macro_rules! text_ctx {
    ($tables:expr, $et:expr, $texts:expr, $data:expr, $kt:expr, $engine:expr, $world:expr) => {
        TextCtx {
            t: &$tables,
            et: &$et,
            texts: &$texts,
            decl: &$data.declension,
            kt: $kt.as_deref().map(|k| &k.0),
            engine: &$engine.engine,
            w: &$world,
        }
    };
}

fn remaining(deadline: u64, now: u64) -> String {
    let s = deadline.saturating_sub(now) / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

/// Стопка иконок справа: старые сверху, новые (с печатью) — пока не открыты.
#[allow(clippy::too_many_arguments)]
fn rebuild_icons(
    mut commands: Commands,
    art: Option<Res<EventsArt>>,
    tables: Option<Res<SimTablesRes>>,
    et: Option<Res<EventTablesRes>>,
    texts: Option<Res<EventTextsRes>>,
    data: Option<Res<GameData>>,
    kt: Option<Res<KnightTablesRes>>,
    world: Option<Res<SimWorldRes>>,
    engine: Option<Res<EventEngineRes>>,
    ui: Res<EventsUi>,
    root: Option<Single<Entity, With<IconsRoot>>>,
    mut hits: ResMut<EventHits>,
    mut last_sec: Local<u64>,
) {
    let (
        Some(art),
        Some(tables),
        Some(et),
        Some(texts),
        Some(data),
        Some(world),
        Some(engine),
        Some(root),
    ) = (art, tables, et, texts, data, world, engine, root)
    else {
        return;
    };
    let sec = world.clock.game_ms / 1000;
    if !(engine.is_changed() || ui.is_changed() || sec != *last_sec) {
        return;
    }
    *last_sec = sec;
    let root = *root;
    commands.entity(root).despawn_children();
    let mut p = Paint {
        commands: &mut commands,
        parent: root,
        origin: (0, 0),
        hits: Vec::new(),
    };
    let Some(player) = world.player else {
        hits.icons.clear();
        return;
    };
    let c = text_ctx!(tables, et, texts, data, kt, engine, world);
    let now = world.clock.game_ms;
    let mine: Vec<_> = engine.engine.for_kingdom(player).collect();
    for (i, ev) in mine.iter().take(ICON_MAX).enumerate() {
        let y = ICON_Y + i as i32 * ICON_STEP;
        let name = msg_icon(ev, &world);
        let [sx, sy, w, _] = texts
            .msg_icon_rects
            .get(name)
            .copied()
            .unwrap_or([0, 0, 76, 104]);
        // низ — с печатью (новое), верх — прочитано
        let half = if ev.seen { 0 } else { ICON_H };
        p.sprite(&art.icons, Some([sx, sy + half, w, ICON_H]), ICON_X, y, 0.0);
        if ui.scroll == Some(ev.id) {
            p.frame(GOLD, ICON_X - 1, y - 1, ICON_W + 2, ICON_H + 2, 0.2);
        }
        let state = match ev.phase {
            Phase::Offer => format!("Ждёт ответа ещё {}", remaining(ev.deadline_ms, now)),
            Phase::Running => format!("Задание: осталось {}", remaining(ev.deadline_ms, now)),
            Phase::Notice(_) => "Сообщение".to_owned(),
        };
        if matches!(ev.phase, Phase::Offer | Phase::Running) {
            p.text(
                remaining(ev.deadline_ms, now),
                "arial_10",
                Color::WHITE,
                (ICON_X + ICON_W - 4) as f32,
                (y + ICON_H - 13) as f32,
                None,
                Align::Right,
                Some(Color::BLACK),
            );
        }
        let title = c
            .block(ev)
            .map_or_else(String::new, |_| strip_markup(&c.scroll(ev).title));
        p.hit(
            ICON_X,
            y,
            ICON_W,
            ICON_H,
            Act::Open(ev.id),
            format!("{title}\n{state}"),
        );
    }
    if mine.len() > ICON_MAX {
        p.text(
            format!("ещё {}", mine.len() - ICON_MAX),
            "arial_10",
            GOLD,
            (ICON_X + ICON_W / 2) as f32,
            (ICON_Y + ICON_MAX as i32 * ICON_STEP) as f32,
            None,
            Align::Center,
            Some(Color::BLACK),
        );
    }
    hits.icons = p.hits;
}

/// Тон заголовка (`dlg_title`: плохие новости — красный, хорошие — зелёный).
fn title_color(sc: &Scroll, phase: Phase) -> Color {
    match phase {
        Phase::Notice(Outcome::Success | Outcome::Info) => TITLE_GOOD,
        Phase::Notice(Outcome::Fail | Outcome::Expire | Outcome::NotTaken | Outcome::Cancel) => {
            if sc.kind == EventKind::Famine {
                TITLE_GOOD
            } else {
                TITLE_BAD
            }
        }
        _ if matches!(
            sc.kind,
            EventKind::Plague | EventKind::Famine | EventKind::Revolt
        ) =>
        {
            TITLE_BAD
        }
        _ => TITLE_NEUTRAL,
    }
}

#[allow(clippy::too_many_arguments)]
fn rebuild_scroll(
    mut commands: Commands,
    art: Option<Res<EventsArt>>,
    fonts: Option<Res<Fonts>>,
    tables: Option<Res<SimTablesRes>>,
    et: Option<Res<EventTablesRes>>,
    texts: Option<Res<EventTextsRes>>,
    data: Option<Res<GameData>>,
    kt: Option<Res<KnightTablesRes>>,
    world: Option<Res<SimWorldRes>>,
    engine: Option<Res<EventEngineRes>>,
    mut ui: ResMut<EventsUi>,
    root: Option<Single<(Entity, &mut Visibility), With<ScrollRoot>>>,
    mut hits: ResMut<EventHits>,
    mut last_sec: Local<u64>,
    mut logged: Local<Option<u32>>,
) {
    let (
        Some(art),
        Some(fonts),
        Some(tables),
        Some(et),
        Some(texts),
        Some(data),
        Some(world),
        Some(engine),
        Some(root),
    ) = (art, fonts, tables, et, texts, data, world, engine, root)
    else {
        return;
    };
    let (root, mut vis) = root.into_inner();
    let ev = ui.scroll.and_then(|id| engine.engine.get(id)).cloned();
    let Some(ev) = ev else {
        if ui.scroll.is_some() {
            // событие ушло (срок, выбор) — свиток закрывается
            ui.scroll = None;
        }
        vis.set_if_neq(Visibility::Hidden);
        if !hits.scroll.is_empty() {
            hits.scroll.clear();
        }
        return;
    };
    let sec = world.clock.game_ms / 1000;
    if !(engine.is_changed() || ui.is_changed() || sec != *last_sec || *vis == Visibility::Hidden) {
        return;
    }
    *last_sec = sec;
    vis.set_if_neq(Visibility::Inherited);
    commands.entity(root).despawn_children();
    let c = text_ctx!(tables, et, texts, data, kt, engine, world);
    let sc = c.scroll(&ev);
    let mut p = Paint {
        commands: &mut commands,
        parent: root,
        origin: (SCROLL.x, SCROLL.y),
        hits: Vec::new(),
    };
    p.sprite(&art.back, None, 0, 0, 0.0);
    if let Some(ill) = sc.illustration.as_ref().and_then(|k| art.ills.get(k)) {
        p.sprite(ill, None, 40, 79, 0.1);
    }
    p.sprite(&art.seal, None, 30, 333, 0.3);
    // заголовок
    p.text(
        strip_markup(&sc.title),
        "msg_title",
        title_color(&sc, ev.phase),
        33.0,
        44.0,
        Some(450.0),
        Align::Center,
        Some(Color::srgba(0.55, 0.47, 0.35, 0.6)),
    );
    p.text(
        "×",
        "old_eng_18",
        INK,
        CLOSE.x as f32 + 6.0,
        CLOSE.y as f32,
        None,
        Align::Left,
        None,
    );
    p.hit(
        CLOSE.x,
        CLOSE.y,
        CLOSE.w,
        CLOSE.h,
        Act::Close,
        "Закрыть (Esc). Событие останется справа.",
    );
    // отправитель
    // от кого свиток; у воссоединения — держава, что воссоединяется (`other`)
    let sender = ev.other.or(Some(ev.kingdom));
    let mut y = 88;
    if let Some(k) = sender {
        let name = if ev.kind == EventKind::UniteRegion {
            c.tag(&ev, "KINGDOM", "").unwrap_or_default()
        } else {
            c.kingdom_form(k, "")
        };
        p.text(
            name,
            "old_eng_14",
            INK,
            COL_X as f32,
            y as f32,
            Some(COL_W as f32),
            Align::Left,
            None,
        );
        let kind = c.kingdom_type(k);
        let hood = texts
            .kinghood
            .get(&kind)
            .and_then(|f| f.get("base"))
            .cloned()
            .unwrap_or(kind);
        p.text(
            hood,
            "arial_10",
            INK_DIM,
            COL_X as f32,
            (y + 18) as f32,
            None,
            Align::Left,
            None,
        );
        y += 38;
    }
    // текст: не влезает с кнопками — мельче
    let btn_font = "msg_body";
    let btn_w = COL_W - 14;
    let btn_h: i32 = sc
        .buttons
        .iter()
        .map(|b| {
            layout_rich(&fonts, btn_font, &b.text, btn_w as f32).len() as i32
                * fonts.height(btn_font) as i32
                + 6
        })
        .sum();
    let mut body_font = "msg_body";
    let body_lines = |f: &str| {
        layout_rich(&fonts, f, &sc.body, COL_W as f32).len() as i32 * fonts.height(f) as i32
    };
    if y + body_lines(body_font) + 10 + btn_h > 412 {
        body_font = "arial_10";
    }
    y += rich(&mut p, &fonts, &sc.body, body_font, INK, COL_X, y, COL_W);
    y += 10;
    // кнопки выбора
    for b in &sc.buttons {
        let h = layout_rich(&fonts, btn_font, &b.text, btn_w as f32).len() as i32
            * fonts.height(btn_font) as i32;
        let hovered = ui.hover == Some(b.index);
        if hovered && b.enabled {
            p.fill(
                Color::srgba(0.55, 0.35, 0.12, 0.22),
                COL_X - 4,
                y - 2,
                COL_W + 8,
                h + 4,
                0.4,
            );
        }
        let color = if b.enabled { INK } else { INK_DIM };
        p.text(
            "•",
            btn_font,
            if b.enabled { TITLE_BAD } else { INK_DIM },
            COL_X as f32,
            y as f32,
            None,
            Align::Left,
            None,
        );
        rich(
            &mut p,
            &fonts,
            &b.text,
            btn_font,
            color,
            COL_X + 12,
            y,
            btn_w,
        );
        p.hit(
            COL_X - 4,
            y - 2,
            COL_W + 8,
            h + 4,
            Act::Button(b.index),
            b.desc.clone(),
        );
        y += h + 6;
    }
    // срок
    if matches!(ev.phase, Phase::Offer | Phase::Running) {
        let label = if ev.phase == Phase::Offer {
            "Ответ нужен через"
        } else {
            "До конца задания"
        };
        p.text(
            format!("{label} {}", remaining(ev.deadline_ms, world.clock.game_ms)),
            "arial_10",
            INK_DIM,
            (COL_X + COL_W) as f32,
            404.0,
            None,
            Align::Right,
            None,
        );
    }
    // описание наведённой кнопки или ответ ядра — под пергаментом
    let desc = ui
        .hover
        .and_then(|h| sc.buttons.iter().find(|b| b.index == h))
        .map(|b| match b.reason {
            Some(r) => format!("{} (Недоступно: {r}.)", strip_markup(&b.desc)),
            None => strip_markup(&b.desc),
        })
        .filter(|s| !s.is_empty())
        .or_else(|| (!ui.msg.is_empty()).then(|| ui.msg.clone()));
    if let Some(d) = desc {
        let lines = fonts
            .get("mon_cor_14")
            .map_or(1, |f| f.font.wrap(&d, (DESC.w - 12) as f32).len()) as i32;
        let h = lines * fonts.height("mon_cor_14") as i32 + 8;
        p.fill(PANEL, DESC.x, DESC.y.min(BACK_H + 4), DESC.w, h, 0.7);
        p.text(
            d,
            "mon_cor_14",
            GOLD,
            (DESC.x + 6) as f32,
            (DESC.y + 4) as f32,
            Some((DESC.w - 12) as f32),
            Align::Left,
            Some(Color::BLACK),
        );
    }
    hits.scroll = p.hits;
    // открытие свитка — в консоль: заголовок и центры кнопок (y экрана 1024×768) — для smoke
    if *logged != Some(sc.id) {
        *logged = Some(sc.id);
        let ys: Vec<String> = hits
            .scroll
            .iter()
            .filter(|h| matches!(h.act, Act::Button(_)))
            .map(|h| (h.rect.y + h.rect.h / 2).to_string())
            .collect();
        info!(
            "свиток #{} «{}»: кнопки y {}",
            sc.id,
            strip_markup(&sc.title),
            ys.join(",")
        );
    }
}

/// Разворот свитка сверху вниз за 0,25 с.
fn unroll_scroll(
    time: Res<Time>,
    ui: Res<EventsUi>,
    root: Option<Single<&mut Transform, With<ScrollRoot>>>,
) {
    let Some(mut tf) = root else { return };
    let t = ((time.elapsed_secs() - ui.opened) / 0.25).clamp(0.0, 1.0);
    let k = 1.0 - (1.0 - t).powi(3);
    let sy = 0.08 + 0.92 * k;
    if (tf.scale.y - sy).abs() > 1e-4 {
        tf.scale.y = sy;
    }
}

#[allow(clippy::too_many_arguments)]
fn rebuild_journal(
    mut commands: Commands,
    tables: Option<Res<SimTablesRes>>,
    et: Option<Res<EventTablesRes>>,
    texts: Option<Res<EventTextsRes>>,
    data: Option<Res<GameData>>,
    kt: Option<Res<KnightTablesRes>>,
    world: Option<Res<SimWorldRes>>,
    engine: Option<Res<EventEngineRes>>,
    ui: Res<EventsUi>,
    root: Option<Single<(Entity, &mut Visibility), With<JournalRoot>>>,
    mut hits: ResMut<EventHits>,
    mut last_sec: Local<u64>,
) {
    let (Some(tables), Some(et), Some(texts), Some(data), Some(world), Some(engine), Some(root)) =
        (tables, et, texts, data, world, engine, root)
    else {
        return;
    };
    let (root, mut vis) = root.into_inner();
    if !ui.journal {
        vis.set_if_neq(Visibility::Hidden);
        hits.journal.clear();
        return;
    }
    let sec = world.clock.game_ms / 1000;
    if !(engine.is_changed() || ui.is_changed() || sec != *last_sec || *vis == Visibility::Hidden) {
        return;
    }
    *last_sec = sec;
    vis.set_if_neq(Visibility::Inherited);
    commands.entity(root).despawn_children();
    let mut p = Paint {
        commands: &mut commands,
        parent: root,
        origin: (JOURNAL.x, JOURNAL.y),
        hits: Vec::new(),
    };
    let (w, h) = (JOURNAL.w, JOURNAL.h);
    p.fill(JOURNAL_BG, 0, 0, w, h, 0.0);
    p.frame(Color::srgb(0.55, 0.45, 0.25), 0, 0, w, h, 0.1);
    p.frame(Color::srgb(0.30, 0.24, 0.13), 3, 3, w - 6, h - 6, 0.1);
    p.text(
        "Журнал событий",
        "old_eng_18",
        GOLD,
        0.0,
        10.0,
        Some(w as f32),
        Align::Center,
        Some(Color::BLACK),
    );
    p.text(
        "×",
        "old_eng_18",
        GOLD,
        (w - 26) as f32,
        8.0,
        None,
        Align::Left,
        None,
    );
    p.hit(w - 30, 6, 26, 24, Act::CloseJournal, "Закрыть (J)");
    let e = &engine.engine;
    let now = world.clock.game_ms;
    let c = text_ctx!(tables, et, texts, data, kt, engine, world);
    // планировщик
    let next = e.next_check_ms.saturating_sub(now) / 1000;
    p.text(
        format!(
            "Время {}   проверок {}   следующая через {} с   активных {}   воссоединений {}   отношений {}",
            clock(now),
            e.checks,
            next,
            e.active.len(),
            e.unite_done.len(),
            world.diplomacy.relations.iter().count()
        ),
        "arial_10",
        GOLD,
        14.0,
        40.0,
        None,
        Align::Left,
        None,
    );
    // таблица типов: ‰, пауза, готов через
    let col = [14.0, 150.0, 190.0, 250.0, 330.0];
    let mut y = 58.0;
    for (i, head) in ["тип", "‰", "пауза", "раньше", "готов через"]
        .iter()
        .enumerate()
    {
        p.text(
            *head,
            "arial_10",
            INK_DIM,
            col[i],
            y,
            None,
            Align::Left,
            None,
        );
    }
    for (k, half) in EventKind::QUESTS.iter().zip(0..) {
        let q = et.quest(*k);
        let ready = (e.last_spawn_ms[k.index()] + q.spawn_ms as i64 - now as i64).max(0) as u64;
        let row = y + 13.0 + (half % 7) as f32 * 13.0;
        let dx = if half >= 7 { 410.0 } else { 0.0 };
        let cells = [
            kind_name(*k).to_owned(),
            q.probability.to_string(),
            format!("{} м", q.spawn_ms / 60_000),
            format!("{} м", q.first_ms / 60_000),
            if ready == 0 {
                "готов".into()
            } else {
                remaining(now + ready, now)
            },
        ];
        for (i, s) in cells.into_iter().enumerate() {
            p.text(
                s,
                "arial_10",
                GOLD,
                dx + col[i],
                row,
                None,
                Align::Left,
                None,
            );
        }
    }
    y += 13.0 * 8.0 + 6.0;
    p.fill(Color::srgb(0.30, 0.24, 0.13), 10, y as i32, w - 20, 1, 0.1);
    y += 6.0;
    // строки журнала — последние снизу
    let lines = c.journal_text();
    let room = ((h as f32 - y - 10.0) / 13.0) as usize;
    let from = lines.len().saturating_sub(room);
    for (i, l) in lines[from..].iter().enumerate() {
        let color = if l.contains("ВОССОЕДИНЕНИЕ") {
            Color::srgb(0.55, 0.85, 0.45)
        } else if l.contains("СМЕРТЬ") {
            Color::srgb(0.95, 0.45, 0.35)
        } else {
            GOLD
        };
        p.text(
            l.clone(),
            "arial_10",
            color,
            14.0,
            y + i as f32 * 13.0,
            None,
            Align::Left,
            None,
        );
    }
    if lines.is_empty() {
        p.text(
            "Пока пусто: первые события — с 10-й минуты (questinfo.ini first_time); Shift+E — квест, Shift+U — воссоединение.",
            "arial_10",
            INK_DIM,
            14.0,
            y,
            None,
            Align::Left,
            None,
        );
    }
    hits.journal = p.hits;
}

/// Подсказка: заголовок и срок у иконки.
#[allow(clippy::type_complexity)]
fn events_tooltip(
    pointer: Res<UiPointer>,
    hits: Res<EventHits>,
    ui: Res<EventsUi>,
    fonts: Option<Res<Fonts>>,
    tip: Option<Single<(&mut Transform, &mut Visibility, &Children, &mut super::screen::At), With<EventTip>>>,
    mut texts: Query<&mut BitmapText>,
    mut backs: Query<&mut Sprite, With<EventTipBack>>,
) {
    let (Some(tip), Some(fonts)) = (tip, fonts) else {
        return;
    };
    let (mut tf, mut vis, children, mut at) = tip.into_inner();
    let over_scroll = ui.scroll.is_some() && pointer.over(Place::Center, SCROLL);
    let find = |list: &[Hit], p: Place| {
        let v = pointer.at(p)?;
        list.iter()
            .find(|h| h.rect.contains(v.x, v.y) && !h.tip.is_empty())
            .map(|h| (h.tip.clone(), v, p))
    };
    let found = if over_scroll {
        None
    } else {
        find(&hits.icons, Place::TopRight).or_else(|| find(&hits.journal, Place::Center))
    };
    let Some((text, v, place)) = found else {
        vis.set_if_neq(Visibility::Hidden);
        return;
    };
    let Some(f) = fonts.get("mon_cor_14") else {
        return;
    };
    let wrapped: Vec<String> = text
        .split('\n')
        .flat_map(|l| f.font.wrap(l, TIP_W))
        .collect();
    let wmax = wrapped
        .iter()
        .map(|l| f.font.measure(l))
        .fold(0.0, f32::max);
    let h = wrapped.len() as f32 * fonts.height("mon_cor_14");
    let x = (v.x - wmax - 20.0).max(4.0);
    let y = (v.y + 8.0).min(760.0 - h);
    tf.translation = virtual_to_world(Vec2::new(x, y)).extend(Z_TOOLTIP + 2.0);
    at.set_if_neq(super::screen::At(place));
    vis.set_if_neq(Visibility::Inherited);
    let joined = wrapped.join("\n");
    for c in children.iter() {
        if let Ok(mut t) = texts.get_mut(c)
            && t.text != joined
        {
            t.text = joined.clone();
        }
        if let Ok(mut s) = backs.get_mut(c) {
            let size = Some(Vec2::new(wmax + 10.0, h + 7.0));
            if s.custom_size != size {
                s.custom_size = size;
            }
        }
    }
}
