//! Товары и преимущества державы (Q8, веха M2) в Bevy.
//!
//! * Окно «Преимущества державы» (F7, кнопка нижней панели; фон и подписи — общий `WinKind::Advantages`):
//!   десять картин `advantages.in2` — цветная с галочкой, если преимущество получено, сепия-«силуэт», если
//!   нет; над/под картиной — значки нужных товаров (цвет — есть, сепия — нет, золотая подложка — редкие).
//!   Полоса посередине (`roll_title`, `roll_text`, `roll_image`) — подсказка картины (имя RU/EN, эффект,
//!   чего не хватает) или товара (большая картинка, описание, «кто производит»). Внизу — счётчик
//!   «X из 10» и, со всеми десятью, «Принять малую победу».
//! * Импорт редких товаров: щелчок по адмиралтейству (или береговой охране) в окне города открывает
//!   табличку `bottom_wnd_importexotics_world.in2` (7 ячеек, полоса ввоза до правого края ячейки) и панель
//!   с ценой, сроком и содержанием; щелчок по ячейке — заказ / отмена (`SimWorld::order_exotic`,
//!   `cancel_exotic`). На слоте адмиралтейства — значок ввозимого товара и ход ввоза.
//! * Диалог «Малая победа» (`message_advcomplete.in2`) — сам, когда получено десятое преимущество; «Принять»
//!   ставит флаг [`MinorVictory`] (экран итогов — Q22).
//! * Сообщения вверху экрана: преимущество получено / утрачено, редкий товар прибыл / ввоз потерян.
//!
//! Товар приходит ровно через 30 с: [`SimWorld::settle_imports`] — каждый кадр. Строки и геометрия —
//! чистая модель [`model`]; ассеты — `web/prepare_advantages_assets.py`.
//!
//! Отладка и кадры smoke: `Shift+V` над картиной — достроить производителей её товаров, `Shift+I` в окне
//! своего города — адмиралтейство и казна на заказ (на старте ни у кого нет ни товаров, ни адмиралтейств).

pub mod model;

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use bevy::asset::LoadState;
use bevy::image::{ImageLoaderSettings, ImageSampler};
use bevy::prelude::*;
use bevy::sprite::Anchor;

use self::model::{
    AdvTexts, CardGeo, CellState, DialogGeo, GOOD_L, GOODS_L_PER_ROW, ImportGeo, Names, Tone,
    admiralty_slot, button_label, card_geometry, card_lines, cell_lines, cell_state, counter_line,
    dialog_geometry, good_lines, import_geometry, is_exotic, parse_markup, plain, roll_geometry,
    wrap_runs,
};
use super::assets::RawBytes;
use super::load::{GameData, Session};
use super::sim::{SimTablesRes, SimWorldRes};
use super::text::{Align, BitmapText, Fonts, layout_bitmap_text};
use super::town::model::{action_error_ru, slot_icon};
use super::town::{Page, TownUi};
use super::ui::{OpenWindows, UiPointer, WinKind, Z_TOOLTIP, Z_WINDOW, refresh_windows};
use crate::data::politmap::ProvinceId;
use crate::data::screens::{IRect, WindowLayout};
use crate::sim::tables::{Advantage, AdvantageSet, EXOTICS_COUNT, GOODS_COUNT, GoodId, SimTables};
use crate::sim::{ActionError, SimWorld};
use crate::view::virtual_to_world;

/// Слой окна города (`town::TOWN_Z`): значок ввоза на слоте адмиралтейства — над слотом, под попапом.
const SLOT_MARK_Z: f32 = Z_WINDOW + 17.9;
/// Попап импорта — над окном города и его попапом.
const IMPORT_Z: f32 = Z_WINDOW + 30.0;
/// Диалог «Малая победа» — над всеми окнами, под подсказками.
const DIALOG_Z: f32 = Z_TOOLTIP - 6.0;
const TOAST_Z: f32 = Z_TOOLTIP + 0.4;

/// Попап импорта: левее — закладки страниц окна города (250…296).
const IMPORT_X: i32 = 304;
const PANEL_GAP: i32 = 4;
const PANEL_W: i32 = 330;
/// Правая колонка полосы подсказки (свободная часть пергамента справа от `roll_text`).
const RIGHT_COL: IRect = IRect::new(684, 312, 296, 148);
/// Внизу, на раме: счётчик слева от «Закрыть», кнопка малой победы справа.
const COUNTER_AT: (i32, i32) = (40, 743);
const VICTORY_BTN: IRect = IRect::new(640, 737, 250, 25);
const TOAST_Y: i32 = 108;
const TOAST_SECS: f32 = 5.0;
const MSG_SECS: f32 = 4.0;

const INK: Color = Color::BLACK;
const HL: Color = Color::srgb(40.0 / 255.0, 105.0 / 255.0, 20.0 / 255.0);
const TITLE_INK: Color = Color::srgb(80.0 / 255.0, 0.0, 0.0);
const DIM_INK: Color = Color::srgb(0.36, 0.30, 0.22);
const BAD_INK: Color = Color::srgb(0.55, 0.10, 0.06);
const LIGHT: Color = Color::srgb(230.0 / 255.0, 220.0 / 255.0, 190.0 / 255.0);
const GOLD: Color = Color::srgb(0.93, 0.80, 0.52);
const GREEN: Color = Color::srgb(160.0 / 255.0, 195.0 / 255.0, 70.0 / 255.0);
const RED: Color = Color::srgb(235.0 / 255.0, 95.0 / 255.0, 80.0 / 255.0);
const GRAY: Color = Color::srgb(0.62, 0.60, 0.55);
/// Подложка подсказок окна города (`town::TIP_BACK`).
const PANEL_BACK: Color = Color::srgb(14.0 / 255.0, 60.0 / 255.0, 66.0 / 255.0);
const PANEL_EDGE: Color = Color::srgba(0.62, 0.56, 0.38, 0.9);
const PLATE: Color = Color::srgba(0.09, 0.07, 0.05, 0.82);

const TEXT_FONT: &str = "mon_cor_14";
const TITLE_FONT: &str = "mon_cor_18";
const SMALL_FONT: &str = "tooltips";

// ---------------------------------------------------------------------------------------------
// ресурсы и компоненты
// ---------------------------------------------------------------------------------------------

/// Картинки `ui/advantages/*.png`.
#[derive(Resource)]
struct AdvArt {
    cards: Handle<Image>,
    goods: Handle<Image>,
    goods_l: Handle<Image>,
    exotics_sw: Handle<Image>,
    select: Handle<Image>,
    tick: Handle<Image>,
    table: Handle<Image>,
    rollover: Handle<Image>,
    complete: Handle<Image>,
}

#[derive(Resource)]
struct AdvPending([Handle<RawBytes>; 3]);

/// Строки и раскладки окна преимуществ, таблички импорта и диалога малой победы.
#[derive(Resource)]
pub struct AdvData {
    pub texts: AdvTexts,
    import: ImportGeo,
    dialog: DialogGeo,
}

/// Попап импорта редких товаров (адмиралтейство провинции `at`).
#[derive(Resource, Default, Debug)]
pub struct ImportUi {
    pub at: Option<ProvinceId>,
    /// Итог последнего щелчка: текст, удача, сколько секунд ещё показывать.
    msg: Option<(String, bool, f32)>,
    /// Ввоз, отменённый щелчком (не «потерян»), — без сообщения о потере.
    cancelled: Vec<GoodId>,
}

/// Малая победа (все десять преимуществ). `accepted` — флаг концовки: `endgame::watch_ending` (Q22)
/// заканчивает партию и сбрасывает его.
#[derive(Resource, Default, Debug)]
pub struct MinorVictory {
    /// Диалог «Малая победа» на экране.
    pub dialog: bool,
    /// Игрок принял малую победу (концовка партии — Q22).
    pub accepted: bool,
}

struct Toast {
    text: String,
    good: bool,
    left: f32,
}

/// Сообщения вверху экрана.
#[derive(Resource, Default)]
struct Toasts(Vec<Toast>);

impl Toasts {
    fn push(&mut self, text: String, good: bool) {
        // и в консоль: журнал партии, smoke ждёт по ней прибытия товара
        info!("сообщение: {text}");
        self.0.push(Toast {
            text,
            good,
            left: TOAST_SECS,
        });
        if self.0.len() > 4 {
            self.0.remove(0);
        }
    }
}

/// Где на экране попап импорта и слот адмиралтейства (для щелчков и `over_ui`).
#[derive(Resource, Default)]
struct ImportHits {
    /// Провинция и прямоугольник слота адмиралтейства в колонке города.
    slot: Option<(ProvinceId, IRect)>,
    /// Табличка + панель.
    popup: Option<IRect>,
    /// Ячейки (экран) → товар.
    cells: Vec<(IRect, GoodId)>,
}

#[derive(Component)]
struct AdvRoot;

#[derive(Component)]
struct ImportRoot;

#[derive(Component)]
struct SlotMarkRoot;

#[derive(Component)]
struct DialogRoot;

#[derive(Component)]
struct ToastRoot;

pub struct AdvantagesPlugin;

impl Plugin for AdvantagesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ImportUi>()
            .init_resource::<MinorVictory>()
            .init_resource::<Toasts>()
            .init_resource::<ImportHits>()
            .add_systems(Startup, start_adv_loading)
            .add_systems(
                Update,
                (
                    finish_adv_loading,
                    adv_time,
                    adv_watch,
                    adv_keys
                        .after(super::ui::update_pointer)
                        .before(super::ui::hotkeys),
                    adv_pointer
                        .after(super::ui::update_pointer)
                        .before(super::ui::ui_clicks),
                    adv_clicks
                        .after(adv_pointer)
                        .after(adv_keys)
                        .before(super::ui::ui_clicks),
                    adv_debug.after(super::ui::update_pointer),
                    (
                        import_follow,
                        rebuild_window,
                        rebuild_import,
                        rebuild_dialog,
                        rebuild_toasts,
                    )
                        .chain()
                        .after(refresh_windows)
                        .before(layout_bitmap_text),
                ),
            );
    }
}

// ---------------------------------------------------------------------------------------------
// загрузка
// ---------------------------------------------------------------------------------------------

fn start_adv_loading(mut commands: Commands, assets: Res<AssetServer>) {
    let img = |name: &str| -> Handle<Image> {
        assets
            .load_builder()
            .with_settings(|s: &mut ImageLoaderSettings| s.sampler = ImageSampler::nearest())
            .load(format!("ui/advantages/{name}.png"))
    };
    commands.insert_resource(AdvArt {
        cards: img("cards"),
        goods: img("goods"),
        goods_l: img("goods_l"),
        exotics_sw: img("exotics_sw"),
        select: img("advselect"),
        tick: img("tick"),
        table: img("exotics_table"),
        rollover: img("exotics_rollover"),
        complete: img("complete_back"),
    });
    commands.insert_resource(AdvPending([
        assets.load("data/advantages_texts.json"),
        assets.load("ui/advantages/importexotics.in2"),
        assets.load("ui/advantages/advcomplete.in2"),
    ]));
    let at = |z: f32| Transform::from_translation(virtual_to_world(Vec2::ZERO).extend(z));
    // над фоном и подписями общего окна `WinKind::Advantages` (его слой — `Z_WINDOW + 2·индекс`)
    let adv_z = Z_WINDOW
        + 2.0
            * WinKind::ALL
                .iter()
                .position(|k| *k == WinKind::Advantages)
                .unwrap_or(4) as f32
        + 1.0;
    commands.spawn((AdvRoot, at(adv_z), Visibility::Hidden));
    commands.spawn((ImportRoot, at(IMPORT_Z), Visibility::Inherited));
    commands.spawn((SlotMarkRoot, at(SLOT_MARK_Z), Visibility::Inherited));
    commands.spawn((DialogRoot, at(DIALOG_Z), Visibility::Inherited));
    commands.spawn((ToastRoot, at(TOAST_Z), Visibility::Inherited));
}

fn finish_adv_loading(
    mut commands: Commands,
    pending: Option<Res<AdvPending>>,
    assets: Res<AssetServer>,
    raw: Res<Assets<RawBytes>>,
    tables: Option<Res<SimTablesRes>>,
) {
    let Some(p) = pending else { return };
    for h in &p.0 {
        if let Some(LoadState::Failed(e)) = assets.get_load_state(h) {
            error!("окно преимуществ: файл не загрузился: {e}");
            commands.remove_resource::<AdvPending>();
            return;
        }
    }
    // сверка строк с таблицами ядра — когда загружены и они
    let Some(tables) = tables else { return };
    let Some(b) =
        p.0.iter()
            .map(|h| raw.get(h).map(|r| r.0.as_slice()))
            .collect::<Option<Vec<&[u8]>>>()
    else {
        return;
    };
    commands.remove_resource::<AdvPending>();
    let texts = match AdvTexts::parse(b[0]) {
        Ok(t) => t,
        Err(e) => {
            error!("окно преимуществ: {e}");
            return;
        }
    };
    if let Err(e) = texts.check(&tables) {
        error!("окно преимуществ: строки не сходятся с таблицами ядра: {e}");
    }
    let (Some(import), Some(dialog)) = (
        WindowLayout::from_bytes(b[1]),
        WindowLayout::from_bytes(b[2]),
    ) else {
        error!("окно преимуществ: нет [window] в importexotics.in2 / advcomplete.in2");
        return;
    };
    info!(
        "преимущества: {} строк, {} товаров",
        texts.strings.len(),
        texts.goods_order.len()
    );
    commands.insert_resource(AdvData {
        texts,
        import: import_geometry(&import),
        dialog: dialog_geometry(&dialog),
    });
}

// ---------------------------------------------------------------------------------------------
// время и наблюдение за ядром
// ---------------------------------------------------------------------------------------------

/// Каждый кадр: редкий товар приходит ровно в срок; таймеры сообщений.
fn adv_time(
    time: Res<Time>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    mut ui: ResMut<ImportUi>,
    mut toasts: ResMut<Toasts>,
) {
    if let (Some(t), Some(mut w)) = (tables, world)
        && w.bypass_change_detection().settle_imports(&t)
    {
        w.set_changed();
    }
    let dt = time.delta_secs();
    if ui.msg.is_some() {
        let left = ui.msg.as_mut().map_or(0.0, |m| {
            m.2 -= dt;
            m.2
        });
        if left <= 0.0 {
            ui.msg = None;
        }
    }
    if !toasts.0.is_empty() {
        toasts.0.retain_mut(|t| {
            t.left -= dt;
            t.left > 0.0
        });
    }
}

/// Что было на прошлом кадре — для сообщений «получено / утрачено / прибыл / потерян».
struct Seen {
    game_ms: u64,
    player: usize,
    adv: AdvantageSet,
    imports: Vec<(GoodId, u16, bool)>,
}

/// Сравнивает державу игрока с прошлым кадром: сообщения, диалог малой победы на десятом преимуществе.
/// Новая партия или загрузка (часы назад или скачок больше минуты, другой игрок) — без сообщений.
#[allow(clippy::too_many_arguments)]
fn adv_watch(
    world: Option<Res<SimWorldRes>>,
    data: Option<Res<AdvData>>,
    gd: Option<Res<GameData>>,
    mut toasts: ResMut<Toasts>,
    mut victory: ResMut<MinorVictory>,
    mut open: ResMut<OpenWindows>,
    mut ui: ResMut<ImportUi>,
    mut seen: Local<Option<Seen>>,
) {
    let (Some(world), Some(data)) = (world, data) else {
        return;
    };
    let Some(k) = world.player else {
        *seen = None;
        return;
    };
    let kd = &world.kingdoms[k];
    let now = Seen {
        game_ms: world.clock.game_ms,
        player: k,
        adv: kd.advantages,
        imports: kd
            .imports
            .iter()
            .map(|i| (i.good, i.province, i.active()))
            .collect(),
    };
    let Some(prev) = seen.as_ref() else {
        *seen = Some(now);
        return;
    };
    let jumped = now.player != prev.player
        || now.game_ms < prev.game_ms
        || now.game_ms > prev.game_ms + 60_000;
    if jumped {
        *victory = MinorVictory::default();
        ui.cancelled.clear();
        *seen = Some(now);
        return;
    }
    let x = &data.texts;
    if now.adv != prev.adv {
        for a in Advantage::ALL {
            match (prev.adv.has(a), now.adv.has(a)) {
                (false, true) => toasts.push(
                    format!("Получено преимущество державы: «{}»", x.adv_name(a)),
                    true,
                ),
                (true, false) => toasts.push(
                    format!("Утрачено преимущество державы: «{}»", x.adv_name(a)),
                    false,
                ),
                _ => {}
            }
        }
        if now.adv.all_ten() && !prev.adv.all_ten() && !victory.accepted {
            victory.dialog = true;
            open.0.retain(|w| *w == WinKind::Advantages);
            ui.at = None;
        }
    }
    if now.imports != prev.imports {
        let prov = |p: u16| {
            gd.as_ref()
                .and_then(|d| d.world.province(p as ProvinceId))
                .map_or_else(|| format!("#{p}"), |p| p.name.ru.clone())
        };
        for &(g, p, arrived) in &now.imports {
            if arrived && !prev.imports.contains(&(g, p, true)) {
                toasts.push(
                    format!(
                        "Прибыл редкий товар: {} (адмиралтейство: {})",
                        x.good_name(g),
                        prov(p)
                    ),
                    true,
                );
            }
        }
        for &(g, p, _) in &prev.imports {
            if !now.imports.iter().any(|i| i.0 == g && i.1 == p) && !ui.cancelled.contains(&g) {
                toasts.push(
                    format!(
                        "Ввоз прекращён: {} — адмиралтейство {} потеряно",
                        x.good_name(g),
                        prov(p)
                    ),
                    false,
                );
            }
        }
        ui.cancelled.clear();
    }
    *seen = Some(now);
}

// ---------------------------------------------------------------------------------------------
// ввод
// ---------------------------------------------------------------------------------------------

/// Esc: сначала диалог малой победы («Продолжать игру»), затем попап импорта.
fn adv_keys(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut victory: ResMut<MinorVictory>,
    mut ui: ResMut<ImportUi>,
) {
    if !keys.just_pressed(KeyCode::Escape) {
        return;
    }
    if victory.dialog {
        victory.dialog = false;
        keys.clear_just_pressed(KeyCode::Escape);
    } else if ui.at.is_some() {
        ui.at = None;
        keys.clear_just_pressed(KeyCode::Escape);
    }
}

/// Диалог — модальный (весь экран), попап импорта — интерфейс: карта под ними щелчков не получает.
fn adv_pointer(
    victory: Res<MinorVictory>,
    ui: Res<ImportUi>,
    hits: Res<ImportHits>,
    mut pointer: ResMut<UiPointer>,
) {
    let Some(v) = pointer.cursor else { return };
    let on_popup = ui.at.is_some() && hits.popup.is_some_and(|r| r.contains(v.x, v.y));
    if (victory.dialog || on_popup) && !pointer.over_ui {
        pointer.over_ui = true;
    }
}

fn import_error_ru(e: &ActionError) -> String {
    match e {
        ActionError::NeedAdmiralty => "Нужно адмиралтейство: его строят на месте гавани.".into(),
        ActionError::Busy => {
            "Адмиралтейство уже ввозит товар: одно адмиралтейство — один товар.".into()
        }
        ActionError::AlreadyHave => "Этот товар уже ввозится через другое адмиралтейство.".into(),
        e => action_error_ru(e),
    }
}

#[allow(clippy::too_many_arguments)]
fn adv_clicks(
    mut buttons: ResMut<ButtonInput<MouseButton>>,
    pointer: Res<UiPointer>,
    open: Res<OpenWindows>,
    hits: Res<ImportHits>,
    data: Option<Res<AdvData>>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    mut victory: ResMut<MinorVictory>,
    mut ui: ResMut<ImportUi>,
    mut town_ui: ResMut<TownUi>,
    mut toasts: ResMut<Toasts>,
) {
    if !buttons.just_pressed(MouseButton::Left) {
        return;
    }
    let Some(v) = pointer.cursor else { return };
    let (Some(data), Some(tables), Some(mut world)) = (data, tables, world) else {
        return;
    };
    // диалог малой победы: щелчок мимо кнопок — ничего (окно модальное)
    if victory.dialog {
        let d = &data.dialog;
        if d.accept.contains(v.x, v.y) {
            victory.dialog = false;
            victory.accepted = true;
            // концовку ставит `endgame::watch_ending` (Q22): картина, затем счёт партии
            toasts.push("Малая победа принята.".into(), true);
        } else if d.decline.contains(v.x, v.y) {
            victory.dialog = false;
        }
        buttons.clear_just_pressed(MouseButton::Left);
        return;
    }
    let Some(k) = world.player else { return };
    let t: &SimTables = &tables;
    // попап импорта
    if let Some(at) = ui.at
        && hits.popup.is_some_and(|r| r.contains(v.x, v.y))
    {
        if let Some(&(_, g)) = hits.cells.iter().find(|(r, _)| r.contains(v.x, v.y)) {
            let name = data.texts.good_name(g);
            let r: Result<String, String> = match cell_state(t, &world, k, at, g) {
                CellState::Free => world
                    .order_exotic(t, k, g, at)
                    .map(|cost| {
                        format!(
                            "Заказано: {name} (−{cost} золота), прибудет через {} с.",
                            t.goods[g as usize].import_ms / 1000
                        )
                    })
                    .map_err(|e| import_error_ru(&e)),
                CellState::Here { .. } => world
                    .cancel_exotic(t, k, g)
                    .map(|_| {
                        ui.cancelled.push(g);
                        format!("Ввоз прекращён: {name}.")
                    })
                    .map_err(|e| import_error_ru(&e)),
                CellState::Elsewhere(_) => Err(import_error_ru(&ActionError::AlreadyHave)),
                CellState::Busy => Err(import_error_ru(&ActionError::Busy)),
            };
            ui.msg = Some(match r {
                Ok(s) => (s, true, MSG_SECS),
                Err(s) => (s, false, MSG_SECS),
            });
        }
        buttons.clear_just_pressed(MouseButton::Left);
        return;
    }
    // слот адмиралтейства в окне города
    if open.is_open(WinKind::Town)
        && let Some((pid, r)) = hits.slot
        && r.contains(v.x, v.y)
    {
        ui.at = if ui.at == Some(pid) { None } else { Some(pid) };
        ui.msg = None;
        town_ui.popup = None;
        buttons.clear_just_pressed(MouseButton::Left);
        return;
    }
    // щелчок мимо попапа закрывает его (и идёт дальше)
    if ui.at.is_some() {
        ui.at = None;
    }
    // «Принять малую победу» в окне преимуществ
    let kd = &world.kingdoms[k];
    if open.is_open(WinKind::Advantages)
        && kd.advantages.all_ten()
        && !victory.accepted
        && VICTORY_BTN.contains(v.x, v.y)
    {
        victory.dialog = true;
        buttons.clear_just_pressed(MouseButton::Left);
    }
}

/// Отладка и кадры smoke (как `Shift+E` у событий): `Shift+V` над картиной окна преимуществ — достроить
/// производителей её товаров ([`SimWorld::debug_build_producers`], заморские — нет); `Shift+I` в окне
/// города своей провинции — адмиралтейство с цепочкой и казна на заказ ([`SimWorld::debug_admiralty`]).
#[allow(clippy::too_many_arguments)]
fn adv_debug(
    keys: Res<ButtonInput<KeyCode>>,
    pointer: Res<UiPointer>,
    open: Res<OpenWindows>,
    gd: Option<Res<GameData>>,
    session: Option<Res<Session>>,
    data: Option<Res<AdvData>>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    mut toasts: ResMut<Toasts>,
) {
    let (v_key, i_key) = (
        keys.just_pressed(KeyCode::KeyV),
        keys.just_pressed(KeyCode::KeyI),
    );
    // Shift мог отпуститься в том же кадре (быстрое нажатие сочетания) — тогда он «только что нажат»
    let shift = [KeyCode::ShiftLeft, KeyCode::ShiftRight];
    if !(v_key || i_key) || !(keys.any_pressed(shift) || keys.any_just_pressed(shift)) {
        return;
    }
    let (Some(gd), Some(session), Some(data), Some(tables), Some(mut world)) =
        (gd, session, data, tables, world)
    else {
        return;
    };
    let Some(k) = world.player else { return };
    let t: &SimTables = &tables;
    if v_key
        && open.is_open(WinKind::Advantages)
        && let Some(layout) = gd.layout("advantages")
        && let Some(v) = pointer.cursor
        && let Some(Hover::Card(i) | Hover::Good(i, _)) =
            adv_hover(&card_geometry(layout), &data.texts, v)
    {
        let a = Advantage::ALL[i];
        let done = world.debug_build_producers(t, k, t.advantage(a).requires);
        let text = format!(
            "Отладка: «{}» — достроено производителей: {}.",
            data.texts.adv_name(a),
            done.len()
        );
        toasts.push(text, true);
    }
    if i_key
        && open.is_open(WinKind::Town)
        && let Some(pid) = session.selected
        && world.province(pid).is_some_and(|p| p.owner == Some(k))
        && world.debug_admiralty(t, pid)
    {
        // номер слота в колонке города (с 1) — по нему smoke-скрипт щёлкает адмиралтейство
        let slot = world
            .province(pid)
            .and_then(|p| admiralty_slot(t, &p.town))
            .map_or(0, |i| i + 1);
        let text = format!(
            "Отладка: адмиралтейство в провинции {} (слот {slot}), казна — на заказ редкости.",
            province_ru(&gd, pid)
        );
        toasts.push(text, true);
    }
}

/// Попап импорта живёт, пока открыто окно города своей провинции с адмиралтейством на странице построек.
fn import_follow(
    open: Res<OpenWindows>,
    session: Option<Res<Session>>,
    town_ui: Res<TownUi>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<Res<SimWorldRes>>,
    mut ui: ResMut<ImportUi>,
) {
    let Some(at) = ui.at else { return };
    let ok = open.is_open(WinKind::Town)
        && town_ui.page == Page::Buildings
        && town_ui.popup.is_none()
        && session.is_some_and(|s| s.selected == Some(at))
        && match (tables, world) {
            (Some(t), Some(w)) => {
                w.player.is_some()
                    && w.province(at).is_some_and(|p| p.owner == w.player)
                    && w.has_admiralty(&t, at)
            }
            _ => false,
        };
    if !ok {
        ui.at = None;
        ui.msg = None;
    }
}

// ---------------------------------------------------------------------------------------------
// рисование
// ---------------------------------------------------------------------------------------------

fn sig(h: impl Hash) -> u64 {
    let mut s = DefaultHasher::new();
    h.hash(&mut s);
    s.finish()
}

/// Рисует детей `parent` в координатах экрана (корень — в левом верхнем углу экрана).
struct Pen<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    parent: Entity,
    fonts: &'a Fonts,
}

impl Pen<'_, '_, '_> {
    fn sprite(&mut self, img: &Handle<Image>, src: [i32; 4], dst: IRect, color: Color, z: f32) {
        let [sx, sy, w, h] = src;
        self.commands.spawn((
            ChildOf(self.parent),
            Sprite {
                image: img.clone(),
                rect: Some(Rect::new(
                    sx as f32,
                    sy as f32,
                    (sx + w) as f32,
                    (sy + h) as f32,
                )),
                custom_size: Some(Vec2::new(dst.w as f32, dst.h as f32)),
                color,
                ..default()
            },
            Anchor::TOP_LEFT,
            Transform::from_xyz(dst.x as f32, -dst.y as f32, z),
        ));
    }

    fn fill(&mut self, color: Color, r: IRect, z: f32) {
        self.commands.spawn((
            ChildOf(self.parent),
            Sprite::from_color(color, Vec2::new(r.w as f32, r.h as f32)),
            Anchor::TOP_LEFT,
            Transform::from_xyz(r.x as f32, -r.y as f32, z),
        ));
    }

    fn outline(&mut self, color: Color, r: IRect, t: i32, z: f32) {
        self.fill(color, IRect::new(r.x - t, r.y - t, r.w + 2 * t, t), z);
        self.fill(color, IRect::new(r.x - t, r.y + r.h, r.w + 2 * t, t), z);
        self.fill(color, IRect::new(r.x - t, r.y, t, r.h), z);
        self.fill(color, IRect::new(r.x + r.w, r.y, t, r.h), z);
    }

    #[allow(clippy::too_many_arguments)]
    fn text(
        &mut self,
        s: impl Into<String>,
        font: &str,
        color: Color,
        shadow: Option<Color>,
        x: i32,
        y: i32,
        width: Option<i32>,
        align: Align,
        z: f32,
    ) {
        let mut t = BitmapText::new(s, font).color(color).align(align);
        if let Some(w) = width {
            t = t.width(w as f32);
        }
        if let Some(c) = shadow {
            t = t.shadow(c);
        }
        self.commands.spawn((
            ChildOf(self.parent),
            t,
            Transform::from_xyz(x as f32, -y as f32, z),
        ));
    }

    fn height(&self, font: &str) -> i32 {
        self.fonts.height(font).round() as i32
    }

    /// Сколько строк займёт `s` в ширину `w`.
    fn wrapped(&self, s: &str, font: &str, w: i32) -> usize {
        self.fonts
            .get(font)
            .map_or(1, |f| f.font.wrap(s, w as f32).len().max(1))
    }

    /// Строка с разметкой `%4…%`: перенос в `w`, не ниже `max_y`; возвращает низ текста.
    #[allow(clippy::too_many_arguments)]
    fn rich(
        &mut self,
        s: &str,
        font: &str,
        (ink, hl): (Color, Color),
        shadow: Option<Color>,
        r: IRect,
        center: bool,
        z: f32,
    ) -> i32 {
        let fonts = self.fonts;
        let lines = wrap_runs(&parse_markup(s), r.w as f32, |s| fonts.measure(font, s));
        let lh = self.height(font);
        let mut y = r.y;
        for l in lines {
            if y + lh > r.y + r.h {
                break;
            }
            let x0 = if center {
                r.x as f32 + ((r.w as f32 - l.width) / 2.0).floor()
            } else {
                r.x as f32
            };
            for p in l.pieces {
                self.text(
                    p.text,
                    font,
                    if p.hl { hl } else { ink },
                    shadow,
                    (x0 + p.x).round() as i32,
                    y,
                    None,
                    Align::Left,
                    z,
                );
            }
            y += lh;
        }
        y
    }

    /// Строки подсказки с тонами; перенос в `w`, не ниже `max_y`; возвращает низ.
    #[allow(clippy::too_many_arguments)]
    fn lines(
        &mut self,
        lines: &[(String, Tone)],
        font: &str,
        palette: fn(Tone) -> Color,
        shadow: Option<Color>,
        x: i32,
        y: i32,
        w: i32,
        max_y: i32,
        z: f32,
    ) -> i32 {
        let lh = self.height(font);
        let mut y = y;
        for (s, tone) in lines {
            let n = self.wrapped(s, font, w) as i32;
            if y + n * lh > max_y {
                break;
            }
            self.text(
                s.clone(),
                font,
                palette(*tone),
                shadow,
                x,
                y,
                Some(w),
                Align::Left,
                z,
            );
            y += n * lh;
        }
        y
    }
}

/// Тона на пергаменте окна преимуществ.
fn parchment(t: Tone) -> Color {
    match t {
        Tone::Head => TITLE_INK,
        Tone::Text => INK,
        Tone::Good => HL,
        Tone::Bad => BAD_INK,
        Tone::Dim => DIM_INK,
    }
}

/// Тона на тёмной панели (как подсказки окна города).
fn panel(t: Tone) -> Color {
    match t {
        Tone::Head => GOLD,
        Tone::Text => LIGHT,
        Tone::Good => GREEN,
        Tone::Bad => RED,
        Tone::Dim => GRAY,
    }
}

fn kingdom_ru(data: &GameData, session: &Session, k: usize) -> String {
    session
        .setup(&data.world)
        .kingdoms
        .get(k)
        .map_or_else(|| format!("#{k}"), |x| x.name.ru.clone())
}

fn province_ru(data: &GameData, id: ProvinceId) -> String {
    data.world
        .province(id)
        .map_or_else(|| format!("#{id}"), |p| p.name.ru.clone())
}

/// Что под курсором в окне преимуществ.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Hover {
    Card(usize),
    Good(usize, GoodId),
    Victory,
}

fn adv_hover(cards: &[CardGeo], x: &AdvTexts, v: Vec2) -> Option<Hover> {
    for (i, (c, a)) in cards.iter().zip(Advantage::ALL).enumerate() {
        if c.image.contains(v.x, v.y) {
            return Some(Hover::Card(i));
        }
        for (j, g) in x.requires(a).into_iter().enumerate() {
            if c.val_rect(j).contains(v.x, v.y) {
                return Some(Hover::Good(i, g));
            }
        }
    }
    VICTORY_BTN.contains(v.x, v.y).then_some(Hover::Victory)
}

/// Окно «Преимущества державы»: картины, значки, полоса подсказки, счётчик, малая победа.
#[allow(clippy::too_many_arguments)]
fn rebuild_window(
    mut commands: Commands,
    art: Option<Res<AdvArt>>,
    data: Option<Res<AdvData>>,
    gd: Option<Res<GameData>>,
    session: Option<Res<Session>>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<Res<SimWorldRes>>,
    fonts: Option<Res<Fonts>>,
    open: Res<OpenWindows>,
    pointer: Res<UiPointer>,
    victory: Res<MinorVictory>,
    root: Option<Single<(Entity, &mut Visibility), With<AdvRoot>>>,
    mut last: Local<u64>,
) {
    let (
        Some(art),
        Some(data),
        Some(gd),
        Some(session),
        Some(tables),
        Some(world),
        Some(fonts),
        Some(root),
    ) = (art, data, gd, session, tables, world, fonts, root)
    else {
        return;
    };
    let (root, mut vis) = root.into_inner();
    let shown = open.is_open(WinKind::Advantages) && !victory.dialog;
    vis.set_if_neq(if open.is_open(WinKind::Advantages) {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    let Some(layout) = gd.layout("advantages") else {
        return;
    };
    let Some(k) = world.player.filter(|_| open.is_open(WinKind::Advantages)) else {
        if *last != 0 {
            commands.entity(root).despawn_children();
            *last = 0;
        }
        return;
    };
    let t: &SimTables = &tables;
    let w: &SimWorld = &world;
    let x = &data.texts;
    let cards = card_geometry(layout);
    let hover = pointer
        .cursor
        .filter(|_| shown)
        .and_then(|v| adv_hover(&cards, x, v));
    let kd = &w.kingdoms[k];
    let imports: Vec<(GoodId, u16, u64)> = kd
        .imports
        .iter()
        .map(|i| (i.good, i.province, w.import_progress(t, i).0 / 1000))
        .collect();
    let s = sig((
        k,
        kd.goods.0,
        kd.advantages.0,
        hover,
        &imports,
        kd.routes.len(),
        kd.balance.exotics,
        victory.accepted,
        fonts.0.len(),
    ))
    .max(1);
    if s == *last {
        return;
    }
    *last = s;
    commands.entity(root).despawn_children();
    let mut pen = Pen {
        commands: &mut commands,
        parent: root,
        fonts: &fonts,
    };
    // картины и значки товаров
    for (i, (c, a)) in cards.iter().zip(Advantage::ALL).enumerate() {
        let earned = kd.advantages.has(a);
        let src = [
            i as i32 * model::CARD_W,
            if earned { 0 } else { model::CARD_H },
            model::CARD_W,
            model::CARD_H,
        ];
        pen.sprite(&art.cards, src, c.image, Color::WHITE, 0.1);
        if earned {
            pen.sprite(
                &art.tick,
                [0, 0, 18, 17],
                IRect::new(
                    c.image.x + c.image.w - 22,
                    c.image.y + c.image.h - 21,
                    18,
                    17,
                ),
                Color::WHITE,
                0.3,
            );
        }
        if hover == Some(Hover::Card(i)) {
            pen.sprite(
                &art.select,
                [0, 0, model::SELECT_W, model::SELECT_H],
                c.select_rect(),
                Color::WHITE,
                0.4,
            );
        }
        for (j, g) in x.requires(a).into_iter().enumerate() {
            let r = c.val_rect(j);
            let row = if kd.goods.has(g) { 0 } else { model::VAL_SIZE };
            pen.sprite(
                &art.goods,
                [
                    g as i32 * model::VAL_SIZE,
                    row,
                    model::VAL_SIZE,
                    model::VAL_SIZE,
                ],
                r,
                Color::WHITE,
                0.2,
            );
            if hover == Some(Hover::Good(i, g)) {
                pen.outline(GOLD, r, 2, 0.3);
            }
        }
    }
    // полоса посередине
    let roll = roll_geometry(layout);
    let prov = |id: ProvinceId| province_ru(&gd, id);
    let king = |i: usize| kingdom_ru(&gd, &session, i);
    let names = Names {
        province: &prov,
        kingdom: &king,
    };
    let title = |pen: &mut Pen, s: String| {
        pen.text(
            s,
            TITLE_FONT,
            TITLE_INK,
            None,
            roll.title.x,
            roll.title.y + 2,
            Some(roll.title.w),
            Align::Center,
            0.5,
        );
    };
    let col = RIGHT_COL;
    let max_y = col.y + col.h;
    match hover {
        Some(Hover::Card(i)) => {
            let a = Advantage::ALL[i];
            title(&mut pen, x.adv_name(a));
            pen.rich(
                &x.adv_desc(a),
                TEXT_FONT,
                (INK, HL),
                None,
                roll.text,
                false,
                0.5,
            );
            let mut lines = vec![(x.adv_en(a), Tone::Dim)];
            lines.extend(card_lines(t, w, x, k, a));
            pen.lines(
                &lines, TEXT_FONT, parchment, None, col.x, col.y, col.w, max_y, 0.5,
            );
        }
        Some(Hover::Good(_, g)) => {
            // большая картинка товара: цветная, если он есть, бледная — если нет
            let (gx, gy) = (g as i32 % GOODS_L_PER_ROW, g as i32 / GOODS_L_PER_ROW);
            let img = IRect::new(
                roll.image.x + (roll.image.w - GOOD_L) / 2,
                roll.image.y + (roll.image.h - GOOD_L) / 2,
                GOOD_L,
                GOOD_L,
            );
            let tint = if kd.goods.has(g) {
                Color::WHITE
            } else {
                Color::srgba(1.0, 1.0, 1.0, 0.45)
            };
            pen.sprite(
                &art.goods_l,
                [gx * GOOD_L, gy * GOOD_L, GOOD_L, GOOD_L],
                img,
                tint,
                0.5,
            );
            title(&mut pen, x.good_name(g));
            pen.rich(
                &x.good_desc(g),
                TEXT_FONT,
                (INK, HL),
                None,
                roll.text,
                false,
                0.5,
            );
            let kind = if is_exotic(g) {
                "редкий товар"
            } else {
                "ходовой товар"
            };
            let mut lines = vec![(format!("{} — {kind}", x.good_en(g)), Tone::Dim)];
            lines.extend(good_lines(t, w, x, k, g, &names));
            pen.lines(
                &lines, TEXT_FONT, parchment, None, col.x, col.y, col.w, max_y, 0.5,
            );
        }
        Some(Hover::Victory) | None => {
            title(
                &mut pen,
                format!(
                    "{}: {} из {}",
                    x.s("advantages_dlg;advantages_caption"),
                    kd.advantages.len(),
                    Advantage::ALL.len()
                ),
            );
            let body = IRect::new(
                roll.image.x,
                roll.text.y,
                RIGHT_COL.x + RIGHT_COL.w - roll.image.x,
                roll.text.h,
            );
            let text = x.s("what is a kingdom advantage;body");
            pen.rich(&text, TEXT_FONT, (INK, HL), None, body, true, 0.5);
        }
    }
    // низ: счётчик и малая победа
    pen.text(
        counter_line(w, k),
        SMALL_FONT,
        LIGHT,
        Some(Color::BLACK),
        COUNTER_AT.0,
        COUNTER_AT.1,
        None,
        Align::Left,
        0.5,
    );
    let b = VICTORY_BTN;
    if victory.accepted {
        pen.text(
            "Малая победа принята",
            TEXT_FONT,
            GOLD,
            Some(Color::BLACK),
            b.x,
            b.y + 4,
            Some(b.w),
            Align::Center,
            0.5,
        );
    } else if kd.advantages.all_ten() {
        pen.fill(PLATE, b, 0.4);
        pen.outline(
            if hover == Some(Hover::Victory) {
                GOLD
            } else {
                PANEL_EDGE
            },
            b,
            1,
            0.45,
        );
        pen.text(
            button_label(&x.s("advantagescomplete;accept")),
            TEXT_FONT,
            if hover == Some(Hover::Victory) {
                GOLD
            } else {
                LIGHT
            },
            Some(Color::BLACK),
            b.x,
            b.y + 4,
            Some(b.w),
            Align::Center,
            0.5,
        );
    } else if kd.balance.exotics > 0 {
        pen.text(
            format!(
                "Содержание редких товаров: {} золота за такт",
                kd.balance.exotics
            ),
            SMALL_FONT,
            LIGHT,
            Some(Color::BLACK),
            b.x,
            b.y + 6,
            None,
            Align::Left,
            0.5,
        );
    }
}

/// Попап импорта и значок ввоза на слоте адмиралтейства.
#[allow(clippy::too_many_arguments)]
fn rebuild_import(
    mut commands: Commands,
    art: Option<Res<AdvArt>>,
    data: Option<Res<AdvData>>,
    gd: Option<Res<GameData>>,
    session: Option<Res<Session>>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<Res<SimWorldRes>>,
    fonts: Option<Res<Fonts>>,
    open: Res<OpenWindows>,
    town_ui: Res<TownUi>,
    pointer: Res<UiPointer>,
    ui: Res<ImportUi>,
    mut hits: ResMut<ImportHits>,
    roots: Option<Single<Entity, With<ImportRoot>>>,
    marks: Option<Single<Entity, With<SlotMarkRoot>>>,
    mut last: Local<u64>,
) {
    let (
        Some(art),
        Some(data),
        Some(gd),
        Some(session),
        Some(tables),
        Some(world),
        Some(fonts),
        Some(root),
        Some(mark),
    ) = (art, data, gd, session, tables, world, fonts, roots, marks)
    else {
        return;
    };
    let (root, mark) = (*root, *mark);
    let t: &SimTables = &tables;
    let w: &SimWorld = &world;
    // слот адмиралтейства своей провинции на странице построек окна города
    let slot = match (world.player, session.selected) {
        (Some(k), Some(pid))
            if open.is_open(WinKind::Town)
                && town_ui.page == Page::Buildings
                && w.province(pid).is_some_and(|p| p.owner == Some(k)) =>
        {
            // `slot_icon` — от угла окна города (`buildings.in2`, (0, 51)) — переводим в экран
            let win = gd
                .layout(WinKind::Town.asset())
                .map_or(IRect::new(0, 51, 250, 588), |l| WinKind::Town.rect(l));
            w.province(pid)
                .and_then(|p| admiralty_slot(t, &p.town))
                .map(|i| (k, pid, slot_icon(i).offset(win.x, win.y)))
        }
        _ => None,
    };
    let popup_at = slot.filter(|(_, pid, _)| ui.at == Some(*pid));
    let g = data.import;
    let origin = popup_at.map(|(_, _, r)| (IMPORT_X, (r.y - 24).clamp(56, 768 - 230)));
    let hover_cell = match (origin, pointer.cursor) {
        (Some((ox, oy)), Some(v)) => {
            (0..EXOTICS_COUNT).find(|&i| g.cell(i).offset(ox, oy).contains(v.x, v.y))
        }
        _ => None,
    };
    let state: Vec<(GoodId, u16, u64, bool)> = slot
        .map(|(k, _, _)| {
            w.kingdoms[k]
                .imports
                .iter()
                .map(|i| {
                    let (done, total) = w.import_progress(t, i);
                    // полоса — по 1/32 ячейки
                    (i.good, i.province, done * 32 / total.max(1), i.active())
                })
                .collect()
        })
        .unwrap_or_default();
    let s = sig((
        slot.map(|(k, p, r)| (k, p, r.x, r.y)),
        ui.at,
        hover_cell,
        &state,
        ui.msg.as_ref().map(|m| (&m.0, m.1)),
        slot.map(|(k, _, _)| {
            (
                w.kingdoms[k].treasury.gold / 100,
                w.kingdoms[k].balance.exotics,
            )
        }),
        fonts.0.len(),
    ))
    .max(1);
    if s == *last {
        return;
    }
    *last = s;
    commands.entity(root).despawn_children();
    commands.entity(mark).despawn_children();
    hits.slot = slot.map(|(_, pid, r)| (pid, r));
    hits.popup = None;
    hits.cells.clear();
    let Some((k, pid, slot_r)) = slot else {
        return;
    };
    let x = &data.texts;
    // значок ввоза на слоте и полоса хода
    {
        let mut pen = Pen {
            commands: &mut commands,
            parent: mark,
            fonts: &fonts,
        };
        if let Some(i) = w.import_at(k, pid) {
            let e = i.good as i32 - GOODS_COUNT as i32;
            let r = IRect::new(slot_r.x + slot_r.w - 24, slot_r.y + 2, 22, 22);
            pen.fill(
                Color::BLACK,
                IRect::new(r.x - 1, r.y - 1, r.w + 2, r.h + 2),
                0.0,
            );
            pen.sprite(
                &art.exotics_sw,
                [e * 32 + 1, 1, 30, 30],
                r,
                Color::WHITE,
                0.01,
            );
            if !i.active() {
                let (done, total) = w.import_progress(t, i);
                let frac = done as f32 / total.max(1) as f32;
                let bar = IRect::new(slot_r.x, slot_r.y + slot_r.h - 4, slot_r.w, 4);
                pen.fill(Color::srgba(0.0, 0.0, 0.0, 0.7), bar, 0.0);
                pen.fill(
                    GREEN,
                    IRect::new(bar.x, bar.y + 1, (bar.w as f32 * frac).round() as i32, 2),
                    0.01,
                );
            }
        }
        if popup_at.is_some() {
            pen.outline(GOLD, slot_r, 2, 0.02);
        }
    }
    let Some((ox, oy)) = origin else {
        return;
    };
    let mut pen = Pen {
        commands: &mut commands,
        parent: root,
        fonts: &fonts,
    };
    // табличка 143×96 и подпись
    pen.sprite(
        &art.table,
        [0, 0, g.w, g.h],
        IRect::new(ox, oy, g.w, g.h),
        Color::WHITE,
        0.0,
    );
    let caption = x.s("exoticswnd;caption");
    let font = if fonts.measure(TEXT_FONT, &caption) <= (g.title.w - 6) as f32 {
        TEXT_FONT
    } else {
        SMALL_FONT
    };
    pen.text(
        caption,
        font,
        INK,
        Some(Color::srgba(0.7, 0.7, 0.7, 0.5)),
        ox + g.title.x,
        oy + g.title.y + (g.title.h - pen.height(font)) / 2,
        Some(g.title.w),
        Align::Center,
        0.1,
    );
    for i in 0..EXOTICS_COUNT {
        let gid = (GOODS_COUNT + i) as GoodId;
        let cell = g.cell(i).offset(ox, oy);
        let st = cell_state(t, w, k, pid, gid);
        let grey = matches!(st, CellState::Elsewhere(_) | CellState::Busy);
        let icon = g.icon.offset(cell.x, cell.y);
        pen.sprite(
            &art.exotics_sw,
            [i as i32 * 32 + 1, if grey { 33 } else { 1 }, 30, 30],
            icon,
            Color::WHITE,
            0.1,
        );
        // рамка ячейки: R — наведение, S — ввозится здесь
        let frame = match st {
            CellState::Here { .. } => Some(2),
            _ if hover_cell == Some(i) => Some(1),
            _ => None,
        };
        if let Some(f) = frame {
            pen.sprite(&art.rollover, [f * 32, 0, 32, 32], cell, Color::WHITE, 0.2);
        }
        if let CellState::Here { done, total } = st
            && done < total
        {
            let frac = done as f32 / total.max(1) as f32;
            let full = g.bar(i, 1.0).offset(ox, oy);
            pen.fill(
                Color::srgba(0.0, 0.0, 0.0, 0.75),
                IRect::new(full.x - 1, full.y - 1, full.w + 2, full.h + 2),
                0.25,
            );
            pen.fill(GREEN, g.bar(i, frac).offset(ox, oy), 0.3);
        }
        hits.cells.push((cell, gid));
    }
    // панель справа: адмиралтейство, что ввозится, что будет по щелчку, содержание
    let prov = |id: ProvinceId| province_ru(&gd, id);
    let king = |i: usize| kingdom_ru(&gd, &session, i);
    let names = Names {
        province: &prov,
        kingdom: &king,
    };
    let mut lines = vec![(format!("Адмиралтейство: {}", prov(pid)), Tone::Head)];
    match w.import_at(k, pid) {
        Some(i) if i.active() => lines.push((
            format!("Ввозится: {} — товар доставлен.", x.good_name(i.good)),
            Tone::Good,
        )),
        Some(i) => {
            let (done, total) = w.import_progress(t, i);
            lines.push((
                format!(
                    "Ввозится: {} — {} из {} с.",
                    x.good_name(i.good),
                    done / 1000,
                    total / 1000
                ),
                Tone::Text,
            ));
        }
        None => lines.push((
            "Ничего не ввозит. Одно адмиралтейство — один редкий товар.".into(),
            Tone::Dim,
        )),
    }
    lines.push((String::new(), Tone::Text));
    match hover_cell {
        Some(i) => lines.extend(cell_lines(
            t,
            w,
            x,
            k,
            pid,
            (GOODS_COUNT + i) as GoodId,
            &names,
        )),
        None => lines.push((
            "Наведите на товар; щелчок — заказать или прекратить ввоз.".into(),
            Tone::Dim,
        )),
    }
    let kd = &w.kingdoms[k];
    if kd.balance.exotics > 0 {
        lines.push((
            format!(
                "Содержание редких товаров: {} золота за такт.",
                kd.balance.exotics
            ),
            Tone::Dim,
        ));
    }
    if let Some((m, ok, _)) = &ui.msg {
        lines.push((m.clone(), if *ok { Tone::Good } else { Tone::Bad }));
    }
    let lh = pen.height(TEXT_FONT);
    let pad = 6;
    let px = ox + g.w + PANEL_GAP;
    let tw = PANEL_W - 2 * pad;
    let n: i32 = lines
        .iter()
        .map(|(s, _)| pen.wrapped(s, TEXT_FONT, tw) as i32)
        .sum();
    let ph = (n * lh + 2 * pad).max(g.h);
    let panel_r = IRect::new(px, oy, PANEL_W, ph);
    pen.fill(PANEL_BACK, panel_r, 0.0);
    pen.outline(PANEL_EDGE, panel_r, 1, 0.05);
    pen.lines(
        &lines,
        TEXT_FONT,
        panel,
        None,
        px + pad,
        oy + pad,
        tw,
        oy + ph,
        0.1,
    );
    hits.popup = Some(IRect::new(ox, oy, px + PANEL_W - ox, ph.max(g.h)));
}

/// Диалог «Малая победа».
#[allow(clippy::too_many_arguments)]
fn rebuild_dialog(
    mut commands: Commands,
    art: Option<Res<AdvArt>>,
    data: Option<Res<AdvData>>,
    fonts: Option<Res<Fonts>>,
    pointer: Res<UiPointer>,
    victory: Res<MinorVictory>,
    root: Option<Single<Entity, With<DialogRoot>>>,
    mut last: Local<u64>,
) {
    let (Some(art), Some(data), Some(fonts), Some(root)) = (art, data, fonts, root) else {
        return;
    };
    let root = *root;
    let d = data.dialog;
    let hover = pointer
        .cursor
        .filter(|_| victory.dialog)
        .map(|v| (d.accept.contains(v.x, v.y), d.decline.contains(v.x, v.y)));
    let s = sig((victory.dialog, hover, fonts.0.len()));
    if s == *last {
        return;
    }
    *last = s;
    commands.entity(root).despawn_children();
    if !victory.dialog {
        return;
    }
    let x = &data.texts;
    let mut pen = Pen {
        commands: &mut commands,
        parent: root,
        fonts: &fonts,
    };
    pen.fill(
        Color::srgba(0.0, 0.0, 0.0, 0.45),
        IRect::new(0, 0, 1024, 768),
        0.0,
    );
    pen.sprite(
        &art.complete,
        [0, 0, d.rect.w, d.rect.h],
        d.rect,
        Color::WHITE,
        0.1,
    );
    pen.text(
        x.s("advantagescomplete;title"),
        "old_eng_18",
        INK,
        Some(Color::srgba(0.7, 0.7, 0.7, 0.4)),
        d.title.x,
        d.title.y + 8,
        Some(d.title.w),
        Align::Center,
        0.2,
    );
    let body = plain(&x.s("advantagescomplete;text")).replace("\n\n", "\n");
    pen.rich(
        &body,
        "old_eng_14",
        (Color::srgb_u8(230, 200, 150), Color::srgb_u8(230, 200, 150)),
        Some(Color::BLACK),
        IRect::new(d.text.x + 20, d.text.y, d.text.w - 40, d.text.h + 40),
        true,
        0.2,
    );
    let (acc, dec) = hover.unwrap_or((false, false));
    for (r, key, hot) in [
        (d.decline, "advantagescomplete;decline", dec),
        (d.accept, "advantagescomplete;accept", acc),
    ] {
        pen.fill(PLATE, r, 0.2);
        pen.outline(if hot { GOLD } else { PANEL_EDGE }, r, 1, 0.25);
        pen.text(
            button_label(&x.s(key)),
            TEXT_FONT,
            if hot { GOLD } else { LIGHT },
            Some(Color::BLACK),
            r.x,
            r.y + (r.h - pen.height(TEXT_FONT)) / 2,
            Some(r.w),
            Align::Center,
            0.3,
        );
    }
}

/// Сообщения вверху экрана.
fn rebuild_toasts(
    mut commands: Commands,
    toasts: Res<Toasts>,
    fonts: Option<Res<Fonts>>,
    root: Option<Single<Entity, With<ToastRoot>>>,
    mut last: Local<u64>,
) {
    let (Some(fonts), Some(root)) = (fonts, root) else {
        return;
    };
    let root = *root;
    let s = sig((
        toasts
            .0
            .iter()
            .map(|t| (&t.text, t.good))
            .collect::<Vec<_>>(),
        fonts.0.len(),
    ));
    if s == *last {
        return;
    }
    *last = s;
    commands.entity(root).despawn_children();
    let mut pen = Pen {
        commands: &mut commands,
        parent: root,
        fonts: &fonts,
    };
    let lh = pen.height(TEXT_FONT);
    for (i, t) in toasts.0.iter().enumerate() {
        let w = fonts.measure(TEXT_FONT, &t.text).ceil() as i32;
        let y = TOAST_Y + i as i32 * (lh + 8);
        let r = IRect::new(512 - w / 2 - 8, y - 3, w + 16, lh + 6);
        pen.fill(PLATE, r, 0.0);
        pen.outline(if t.good { GREEN } else { RED }, r, 1, 0.05);
        pen.text(
            t.text.clone(),
            TEXT_FONT,
            if t.good { GOLD } else { RED },
            Some(Color::BLACK),
            r.x + 8,
            y,
            None,
            Align::Left,
            0.1,
        );
    }
}
