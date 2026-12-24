//! Экраны вне партии (Q4): главное меню, «Один игрок», выбор эпохи и державы (`start.rs`), список
//! сохранений, настройки (заглушка с ползунками), авторы. Пока открыт экран, ввод забирает он
//! ([`capture_input`] в `PreUpdate` очищает клавиши и мышь для карты и окон), а мир стоит на паузе.
//!
//! Раскладки: у главного меню и «Одного игрока» своих `.in2` нет (меню выбито на камне фона) —
//! положения пунктов сняты с кадров VM 01 и 07; «Настройки» — `Defs/Screens/Prefs/prefs.in2`.

use bevy::asset::LoadState;
use bevy::image::{ImageLoaderSettings, ImageSampler};
use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy::window::PrimaryWindow;

use super::assets::RawBytes;
use super::campaign::{Request, Requests, save_list};
use super::load::GameData;
use super::screen::{ScreenFit, cursor_virtual};
use super::text::{Align, BitmapText, Fonts};
use crate::data::screens::{IRect, WindowLayout};
use crate::view::{Place, virtual_to_world};

/// Экраны поверх всего (выше подсказок `Z_TOOLTIP` = 90).
pub const Z_FRONT: f32 = 200.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Main,
    Alone,
    Select,
    Load,
    Prefs,
    Credits,
    /// Концовки и окна партии (Q22, `endgame.rs`): картина концовки, счёт партии, окна «Сохранить игру» и
    /// «Сохраненные игры» поверх карты, подтверждение отставки.
    End,
    Score,
    Save,
    LoadDlg,
    Retire,
}

/// Какой экран открыт; `None` — партия.
#[derive(Resource, Debug)]
pub struct Front {
    screen: Option<Screen>,
    /// Куда вернуться из настроек/загрузки (`None` — в партию).
    back: Option<Screen>,
}

impl Default for Front {
    fn default() -> Self {
        Self {
            screen: (!quick_play()).then_some(Screen::Main),
            back: None,
        }
    }
}

/// Быстрый старт без меню — сразу партия по умолчанию (Англия, Средневековье): `?play` в адресе страницы
/// или `KOH_PLAY=1` у нативной сборки. Для smoke-скриптов окон и карты, которым меню не нужно.
pub fn quick_play() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::window()
            .and_then(|w| w.location().search().ok())
            .is_some_and(|q| q.trim_start_matches('?').split('&').any(|p| p == "play"))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::env::var_os("KOH_PLAY").is_some_and(|v| v != "0")
    }
}

impl Front {
    pub fn visible(&self) -> bool {
        self.screen.is_some()
    }

    pub fn screen(&self) -> Option<Screen> {
        self.screen
    }

    pub fn open(&mut self, s: Screen) {
        if matches!(s, Screen::Prefs | Screen::Load) {
            self.back = self.screen;
        }
        self.screen = Some(s);
    }

    pub fn close(&mut self) {
        self.screen = None;
        self.back = None;
    }

    /// Назад из настроек/загрузки — туда, откуда открыли.
    pub fn go_back(&mut self) {
        self.screen = self.back.take();
    }
}

/// Ввод экрана, снятый до того, как его очистили для карты.
#[derive(Resource, Default, Debug)]
pub struct FrontInput {
    pub cursor: Option<Vec2>,
    pub click: bool,
    pub wheel: f32,
    pub keys: Vec<KeyCode>,
}

impl FrontInput {
    pub fn clicked(&self, r: IRect) -> bool {
        self.click && self.over(r)
    }

    pub fn over(&self, r: IRect) -> bool {
        self.cursor.is_some_and(|v| r.contains(v.x, v.y))
    }
}

/// Раскладки экранов вне партии.
#[derive(Resource)]
pub struct FrontLayouts {
    pub start: WindowLayout,
    pub prefs: WindowLayout,
}

#[derive(Resource)]
struct FrontPending(Vec<Handle<RawBytes>>);

/// Корень текущего экрана; пересобирается при смене экрана.
#[derive(Component)]
pub struct FrontRoot;

/// Пункт меню на камне.
#[derive(Component)]
struct MenuItem {
    rect: IRect,
    action: Action,
    enabled: bool,
    normal: Color,
    hover: Color,
}

#[derive(Clone, Debug, PartialEq)]
enum Action {
    Open(Screen),
    Back,
    Load(String),
    Exit,
    /// Переключатель «Графики» окна настроек (атмосфера Q26) или звука (Q24).
    Toggle(String),
    /// Ползунок громкости окна настроек (Q24): имя `CBScrollBar`, щелчок — стрелки ±шаг или место в полосе.
    Slider(String),
    /// Корень меню: Esc закрывает меню и возвращает на карту (Esc с карты его открывает — симметрия).
    Close,
}

/// Бегунок ползунка громкости: имя контрола и его левый край/ширина в окне (сдвигает `sound::sync_pref_sound`).
#[derive(Component)]
pub struct PrefThumb {
    pub name: String,
    pub x: f32,
    pub w: f32,
}

/// Кружок переключателя окна настроек: имя контрола `prefs.in2` (кадр рисует `atmosphere::sync_pref_radios`).
#[derive(Component)]
pub struct PrefRadio(pub String);

pub struct FrontPlugin;

impl Plugin for FrontPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Front>()
            .init_resource::<FrontInput>()
            .add_systems(Startup, start_front_loading)
            .add_systems(
                PreUpdate,
                capture_input.after(bevy::input::InputSystems),
            )
            .add_systems(
                Update,
                (
                    finish_front_loading,
                    build_screen,
                    fit_covers,
                    menu_input,
                    super::start::select_input,
                    super::start::build_select,
                )
                    .chain()
                    .before(super::campaign::menu_clicks),
            );
    }
}

fn start_front_loading(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(FrontPending(vec![
        assets.load("ui/start/start_europe.in2"),
        assets.load("ui/front/prefs.in2"),
    ]));
}

fn finish_front_loading(
    mut commands: Commands,
    pending: Option<Res<FrontPending>>,
    assets: Res<AssetServer>,
    raw: Res<Assets<RawBytes>>,
) {
    let Some(p) = pending else { return };
    if p.0
        .iter()
        .any(|h| matches!(assets.get_load_state(h), Some(LoadState::Failed(_))))
    {
        error!("экраны меню: раскладки не загрузились");
        commands.remove_resource::<FrontPending>();
        return;
    }
    let Some(b) = p.0.iter().map(|h| raw.get(h)).collect::<Option<Vec<_>>>() else {
        return;
    };
    let (Some(start), Some(prefs)) = (
        WindowLayout::from_bytes(&b[0].0),
        WindowLayout::from_bytes(&b[1].0),
    ) else {
        error!("экраны меню: раскладки не разобрались");
        commands.remove_resource::<FrontPending>();
        return;
    };
    commands.insert_resource(FrontLayouts { start, prefs });
    super::load::stage("меню");
    commands.remove_resource::<FrontPending>();
}

/// Пока открыт экран, ввод — его: снимаем и очищаем, чтобы карта, окна и клавиши партии его не видели.
fn capture_input(
    front: Res<Front>,
    window: Single<&Window, With<PrimaryWindow>>,
    fit: Res<ScreenFit>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut scroll: ResMut<AccumulatedMouseScroll>,
    mut input: ResMut<FrontInput>,
) {
    if !front.visible() {
        *input = FrontInput::default();
        return;
    }
    // экраны вне партии — доска 1024×768 по центру
    input.cursor = cursor_virtual(&window, &fit).map(|v| v - Place::Center.origin(fit.0.screen));
    input.click = mouse.just_pressed(MouseButton::Left);
    input.wheel = scroll.delta.y;
    input.keys = keys.get_just_pressed().copied().collect();
    keys.reset_all();
    mouse.reset_all();
    scroll.delta = Vec2::ZERO;
}

pub fn nearest(assets: &AssetServer, path: &str) -> Handle<Image> {
    assets
        .load_builder()
        .with_settings(|s: &mut ImageLoaderSettings| s.sampler = ImageSampler::nearest())
        .load(path.to_owned())
}

/// Спрайт с левым верхним углом в точке экрана (y вниз).
pub fn screen_sprite(image: Handle<Image>, rect: Option<Rect>, at: Vec2, z: f32) -> impl Bundle {
    (
        Sprite {
            image,
            rect,
            ..default()
        },
        Anchor::TOP_LEFT,
        Transform::from_translation(at.extend(z) * Vec3::new(1.0, -1.0, 1.0)),
    )
}

/// Задник на весь экран: картинка доски, размытая и увеличенная до краёв.
#[derive(Component)]
pub struct Cover;

/// Спрайт под доской 1024×768 экрана: дочерний её корню.
pub fn cover(assets: &AssetServer, name: &str) -> impl Bundle {
    // размытая копия задника 64×48: сглаживание при увеличении обязательно
    let image = assets
        .load_builder()
        .with_settings(|s: &mut ImageLoaderSettings| s.sampler = ImageSampler::linear())
        .load(format!("ui/front/cover_{name}.png"));
    (
        Cover,
        Sprite {
            image,
            custom_size: Some(Vec2::ZERO),
            ..default()
        },
        Transform::from_xyz(512.0, -384.0, -0.5),
    )
}

/// Сплошная заливка всего экрана, дочерняя корню доски 1024×768.
pub fn flood(color: Color, z: f32) -> impl Bundle {
    (
        Sprite::from_color(color, Vec2::splat(16_384.0)),
        Transform::from_xyz(512.0, -384.0, z),
    )
}

fn fit_covers(fit: Res<ScreenFit>, mut covers: Query<&mut Sprite, With<Cover>>) {
    let k = (fit.0.screen / Vec2::new(1024.0, 768.0)).max_element();
    let size = Some(Vec2::new(1024.0, 768.0) * k);
    for mut s in &mut covers {
        if s.custom_size != size {
            s.custom_size = size;
        }
    }
}

/// Текст: `x`, `y` — левый верхний угол поля шириной `w` (y вниз).
pub fn screen_text(text: impl Into<String>, font: &str, color: Color, x: f32, y: f32, w: f32, align: Align) -> impl Bundle {
    (
        BitmapText::new(text, font)
            .color(color)
            .align(align)
            .width(w),
        Transform::from_xyz(x, -y, 1.0),
    )
}

/// Строка меню: сначала строки старта (`campaign.json`), потом общие.
pub fn ru(data: &GameData, reference: &str) -> String {
    data.campaign
        .ru(reference)
        .map_or_else(|| data.ru(reference), str::to_owned)
}

const MAIN_TEXT: Color = Color::srgb(0.90, 0.80, 0.60);
const MAIN_HOVER: Color = Color::srgb(1.0, 0.98, 0.90);
const MAIN_OFF: Color = Color::srgb(0.58, 0.54, 0.46);
const ALONE_TEXT: Color = Color::srgb(0.11, 0.08, 0.05);
const ALONE_HOVER: Color = Color::srgb(0.45, 0.08, 0.04);
const ALONE_OFF: Color = Color::srgb(0.67, 0.71, 0.77);

/// Пересобирает экран при смене (`Front` изменился).
#[allow(clippy::too_many_arguments)]
fn build_screen(
    mut commands: Commands,
    front: Res<Front>,
    data: Option<Res<GameData>>,
    fonts: Option<Res<Fonts>>,
    layouts: Option<Res<FrontLayouts>>,
    assets: Res<AssetServer>,
    roots: Query<Entity, With<FrontRoot>>,
    mut shown: Local<Option<Option<Screen>>>,
) {
    let (Some(data), Some(_fonts)) = (data, fonts) else {
        return;
    };
    if *shown == Some(front.screen) {
        return;
    }
    // выбор державы строит `start.rs` (у него своё состояние) — здесь только корень
    for e in &roots {
        commands.entity(e).despawn();
    }
    *shown = Some(front.screen);
    let Some(screen) = front.screen else { return };
    let root = commands
        .spawn((
            FrontRoot,
            Transform::from_translation(virtual_to_world(Vec2::ZERO).extend(Z_FRONT)),
            Visibility::Inherited,
        ))
        .id();
    let bg = |name: &str| nearest(&assets, &format!("ui/front/{name}.png"));
    match screen {
        Screen::Main => {
            commands.spawn((ChildOf(root), cover(&assets, "main")));
            commands.spawn((ChildOf(root), screen_sprite(bg("main_back"), None, Vec2::ZERO, 0.0)));
            let items: [(&str, Option<Action>); 6] = [
                ("mainwnd;main_single", Some(Action::Open(Screen::Alone))),
                ("mainwnd;main_multip", None),
                ("mainwnd;main_learn", None),
                ("mainwnd;main_prefs", Some(Action::Open(Screen::Prefs))),
                ("mainwnd;main_credits", Some(Action::Open(Screen::Credits))),
                ("mainwnd;main_quit", Some(Action::Exit)),
            ];
            for (i, (key, action)) in items.into_iter().enumerate() {
                // кадр VM 01: пункты по центру x ≈ 890, шаг 42 от y ≈ 271
                let cy = 271.0 + i as f32 * 42.0;
                menu_item(&mut commands, root, &data, key, action, 890.0, cy, MAIN_TEXT, MAIN_HOVER, MAIN_OFF, "mon_cor_18");
            }
            commands.spawn((
                ChildOf(root),
                screen_text(
                    "ремейк: Rust + Bevy → WebAssembly",
                    "arial_10",
                    Color::srgba(1.0, 0.95, 0.85, 0.7),
                    880.0,
                    752.0,
                    140.0,
                    Align::Right,
                ),
            ));
        }
        Screen::Alone | Screen::Load => {
            commands.spawn((ChildOf(root), cover(&assets, "alone")));
            commands.spawn((ChildOf(root), screen_sprite(bg("alone_back"), None, Vec2::ZERO, 0.0)));
            if screen == Screen::Alone {
                let has_saves = !save_list().is_empty();
                let items: [(&str, Option<Action>); 4] = [
                    ("singlewnd;europe", Some(Action::Open(Screen::Select))),
                    (
                        "singlewnd;savedgame",
                        has_saves.then_some(Action::Open(Screen::Load)),
                    ),
                    ("singlewnd;quick_battle", None),
                    ("singlewnd;back", Some(Action::Open(Screen::Main))),
                ];
                for (i, (key, action)) in items.into_iter().enumerate() {
                    // кадр VM 07: центр x ≈ 880, шаг 40 от y ≈ 271
                    let cy = 271.0 + i as f32 * 40.0;
                    menu_item(&mut commands, root, &data, key, action, 880.0, cy, ALONE_TEXT, ALONE_HOVER, ALONE_OFF, "mon_cor_16");
                }
            } else {
                spawn_load_list(&mut commands, root, &data);
            }
        }
        Screen::Prefs => {
            if front.back == Some(Screen::Main) {
                commands.spawn((ChildOf(root), cover(&assets, "main")));
            commands.spawn((ChildOf(root), screen_sprite(bg("main_back"), None, Vec2::ZERO, 0.0)));
            } else {
                // в партии — поверх карты, затемнение
                commands.spawn((ChildOf(root), flood(Color::srgba(0.0, 0.0, 0.0, 0.45), 0.0)));
            }
            if let Some(l) = layouts {
                spawn_prefs(&mut commands, root, &data, &l.prefs, &assets, front.back.is_none());
            }
        }
        Screen::Credits => {
            commands.spawn((ChildOf(root), flood(Color::BLACK, 0.0)));
            let lines = [
                ("Knights of Honor", "old_eng_18", 260.0),
                ("© 2004 Black Sea Studios, Sunflowers", "mon_cor_16", 300.0),
                ("Русская версия 1.05", "mon_cor_14", 330.0),
                ("Ремейк в браузере — личный preservation-проект", "mon_cor_14", 390.0),
                ("данные и графика — с диска оригинала", "mon_cor_14", 412.0),
                ("щелчок — назад", "arial_10", 700.0),
            ];
            for (text, font, y) in lines {
                commands.spawn((
                    ChildOf(root),
                    screen_text(text, font, MAIN_TEXT, 0.0, y, 1024.0, Align::Center),
                ));
            }
            commands.spawn((
                ChildOf(root),
                MenuItem {
                    rect: IRect::new(0, 0, 1024, 768),
                    action: Action::Open(Screen::Main),
                    enabled: true,
                    normal: MAIN_TEXT,
                    hover: MAIN_TEXT,
                },
                Transform::default(),
            ));
        }
        Screen::Select => {
            // содержимое — `start::build_select`, но материалы политкарты готовятся не сразу: пока
            // их нет, под пустым корнем видна карта мира партии — черная подложка, как у Credits
            commands.spawn((ChildOf(root), flood(Color::BLACK, 0.0)));
        }
        Screen::End | Screen::Score | Screen::Save | Screen::LoadDlg | Screen::Retire => {
            // содержимое — `endgame::build_end_screens`
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn menu_item(
    commands: &mut Commands,
    root: Entity,
    data: &GameData,
    key: &str,
    action: Option<Action>,
    cx: f32,
    cy: f32,
    normal: Color,
    hover: Color,
    off: Color,
    font: &str,
) {
    let w = 240.0;
    let enabled = action.is_some();
    commands.spawn((
        ChildOf(root),
        MenuItem {
            rect: IRect::new((cx - w / 2.0) as i32, (cy - 16.0) as i32, w as i32, 32),
            action: action.unwrap_or(Action::Back),
            enabled,
            normal,
            hover,
        },
        BitmapText::new(ru(data, key), font)
            .color(if enabled { normal } else { off })
            .shadow(Color::srgba(0.0, 0.0, 0.0, 0.55))
            .align(Align::Center)
            .width(w),
        Transform::from_xyz(cx - w / 2.0, -(cy - 10.0), 1.0),
    ));
}

/// Список сохранений (на камне «Одного игрока»): новые сверху, щелчок — загрузка.
fn spawn_load_list(commands: &mut Commands, root: Entity, data: &GameData) {
    let x = 712.0;
    let w = 300.0;
    commands.spawn((
        ChildOf(root),
        screen_text(ru(data, "load_dlg;game_load"), "mon_cor_18", ALONE_TEXT, x, 200.0, w, Align::Center),
    ));
    let list = save_list();
    if list.is_empty() {
        commands.spawn((
            ChildOf(root),
            screen_text("Сохранений нет", "mon_cor_14", ALONE_TEXT, x, 250.0, w, Align::Center),
        ));
    }
    for (i, (slot, title)) in list.into_iter().take(10).enumerate() {
        let y = 240.0 + i as f32 * 30.0;
        commands.spawn((
            ChildOf(root),
            MenuItem {
                rect: IRect::new(x as i32, y as i32 - 2, w as i32, 28),
                action: Action::Load(slot),
                enabled: true,
                normal: ALONE_TEXT,
                hover: ALONE_HOVER,
            },
            BitmapText::new(title, "mon_cor_14")
                .color(ALONE_TEXT)
                .align(Align::Center)
                .width(w),
            Transform::from_xyz(x, -y, 1.0),
        ));
    }
    menu_item(commands, root, data, "singlewnd;back", Some(Action::Back), x + w / 2.0, 580.0, ALONE_TEXT, ALONE_HOVER, ALONE_OFF, "mon_cor_16");
}

/// Окно «Настройки» по `prefs.in2`: подписи, радио-кнопки, ползунки громкости, «закрыть». Переключатели
/// «Графики» — `AtmoSettings` (Q26), звук — `sound::SoundSettings` (Q24): строка «Обратить колонки»
/// (`rev_spkrs`, стерео в ремейке не настраивается) отдана под «Голоса» с третьим ползунком.
fn spawn_prefs(
    commands: &mut Commands,
    root: Entity,
    data: &GameData,
    l: &WindowLayout,
    assets: &AssetServer,
    in_game: bool,
) {
    // `outgame_pos` 173,149 / `ingame_pos` 299,99
    let (ox, oy) = if in_game { (299, 99) } else { (l.rect.x, l.rect.y) };
    let win = commands
        .spawn((
            ChildOf(root),
            Transform::from_xyz(ox as f32, -(oy as f32), 1.0),
            Visibility::Inherited,
        ))
        .id();
    let img = |n: &str| nearest(assets, &format!("ui/front/{n}.png"));
    commands.spawn((ChildOf(win), screen_sprite(img("prefs_back"), None, Vec2::ZERO, 0.0)));
    let on = [
        "music",
        "sound_efx",
        "autosave_none",
        "distant_fog",
        "clouds_rain",
        "sea_waves",
        "water_anim",
        "water_light",
        "cl_shades",
    ];
    let mut controls = l.controls.clone();
    if let Some(i) = controls.iter().position(|c| c.name == "rev_spkrs") {
        let mut slider = controls
            .iter()
            .find(|c| c.name == "sound_efx_volume")
            .cloned();
        let row = &mut controls[i];
        row.name = "voices".into();
        if let Some(s) = &mut slider {
            s.name = "voice_volume".into();
            s.rect.y = row.rect.y - 1;
            controls.insert(i + 1, s.clone());
        }
    }
    for c in &controls {
        let r = c.rect;
        let is_radio = c
            .image
            .as_deref()
            .is_some_and(|i| i.to_ascii_lowercase().contains("small_radio"));
        if is_radio {
            let frame = if on.contains(&c.name.as_str()) { 1.0 } else { 0.0 };
            commands.spawn((
                ChildOf(win),
                PrefRadio(c.name.clone()),
                screen_sprite(
                    img("prefs_radio"),
                    Some(Rect::new(0.0, frame * 16.0, 17.0, frame * 16.0 + 16.0)),
                    Vec2::new(r.x as f32, r.y as f32 + 3.0),
                    0.2,
                ),
            ));
            // переключатели «Графики» (Q26), звука (Q24) и интервал автосохранения (Q22)
            // — щелчок по кружку и по подписи
            if super::atmosphere::AtmoSettings::default()
                .get(&c.name)
                .is_some()
                || super::sound::is_sound_switch(&c.name)
                || super::endgame::AutosavePrefs::radio_minutes(&c.name).is_some()
            {
                commands.spawn((
                    ChildOf(root),
                    MenuItem {
                        rect: r.offset(ox, oy),
                        action: Action::Toggle(c.name.clone()),
                        enabled: true,
                        normal: Color::WHITE,
                        hover: Color::WHITE,
                    },
                    Transform::default(),
                ));
            }
        }
        if c.class.eq_ignore_ascii_case("CBScrollBar") {
            // задник 162×20 с контурами стрелок; стрелки и бегунок — по 3 кадра (N R S) 17 и 18 px
            use crate::view::sound::{SLIDER_ARROW as ARR, SLIDER_THUMB as THUMB};
            commands.spawn((
                ChildOf(win),
                screen_sprite(img("prefs_scroll"), None, Vec2::new(r.x as f32, r.y as f32), 0.2),
            ));
            for (n, x) in [("prefs_left", r.x as f32), ("prefs_right", (r.x + r.w) as f32 - ARR)] {
                commands.spawn((
                    ChildOf(win),
                    screen_sprite(img(n), Some(Rect::new(0.0, 0.0, ARR, 20.0)), Vec2::new(x, r.y as f32), 0.3),
                ));
            }
            commands.spawn((
                ChildOf(win),
                PrefThumb {
                    name: c.name.clone(),
                    x: r.x as f32,
                    w: r.w as f32,
                },
                screen_sprite(
                    img("prefs_thumb"),
                    Some(Rect::new(0.0, 0.0, THUMB, 20.0)),
                    Vec2::new(r.x as f32 + r.w as f32 * 0.7, r.y as f32),
                    0.4,
                ),
            ));
            commands.spawn((
                ChildOf(root),
                MenuItem {
                    rect: r.offset(ox, oy),
                    action: Action::Slider(c.name.clone()),
                    enabled: true,
                    normal: Color::WHITE,
                    hover: Color::WHITE,
                },
                Transform::default(),
            ));
        }
        if c.name == "back" {
            commands.spawn((
                ChildOf(win),
                screen_sprite(img("prefs_close"), Some(Rect::new(0.0, 0.0, 35.0, 34.0)), Vec2::new(r.x as f32, r.y as f32), 0.3),
            ));
            commands.spawn((
                ChildOf(root),
                MenuItem {
                    rect: r.offset(ox, oy),
                    action: Action::Back,
                    enabled: true,
                    normal: Color::WHITE,
                    hover: Color::WHITE,
                },
                Transform::default(),
            ));
        }
        let Some(reference) = &c.text else { continue };
        let font = c.font.clone().unwrap_or("tooltips".into());
        let color = c
            .text_color
            .map_or(Color::WHITE, |[r, g, b, a]| Color::srgba_u8(r, g, b, a));
        let dx = if is_radio { 25.0 } else { 0.0 };
        let align = if c.name == "title" { Align::Center } else { Align::Left };
        let label = if c.name == "voices" {
            super::sound::VOICES_LABEL.to_owned()
        } else {
            ru(data, reference)
        };
        let mut t = BitmapText::new(label, &font)
            .color(color)
            .align(align)
            .width(r.w as f32 - dx);
        if let Some([sr, sg, sb, sa]) = c.shadow_color {
            t = t.shadow(Color::srgba_u8(sr, sg, sb, sa));
        }
        commands.spawn((
            ChildOf(win),
            t,
            Transform::from_xyz(r.x as f32 + dx, -(r.y as f32 + 3.0), 0.5),
        ));
    }
}

/// Наведение и щелчки по пунктам меню; Esc — назад.
#[allow(clippy::too_many_arguments)]
fn menu_input(
    input: Res<FrontInput>,
    mut front: ResMut<Front>,
    mut requests: ResMut<Requests>,
    mut items: Query<(&MenuItem, Option<&mut BitmapText>)>,
    mut exit: MessageWriter<AppExit>,
    mut atmo: ResMut<super::atmosphere::AtmoSettings>,
    mut sound: ResMut<super::sound::SoundSettings>,
    mut autosave: ResMut<super::endgame::AutosavePrefs>,
    session: Option<Res<super::load::Session>>,
) {
    let Some(screen) = front.screen else { return };
    if super::endgame::own_screen(screen) || screen == Screen::Select {
        return;
    }
    let mut chosen = None;
    let mut chosen_rect = None;
    for (item, text) in &mut items {
        let over = item.enabled && input.over(item.rect);
        if let Some(mut t) = text
            && item.enabled
        {
            let c = if over { item.hover } else { item.normal };
            if t.color != c {
                t.color = c;
            }
        }
        if over && input.click {
            chosen = Some(item.action.clone());
            chosen_rect = Some(item.rect);
        }
    }
    if input.keys.contains(&KeyCode::Escape) {
        chosen = Some(match screen {
            // корень с идущей партией: Esc с карты открывает меню, из корня закрывает его обратно;
            // с титульного экрана (партии нет) — как было, ничего
            Screen::Main if session.is_some() => Action::Close,
            Screen::Main => return,
            Screen::Alone | Screen::Credits => Action::Open(Screen::Main),
            _ => Action::Back,
        });
    }
    match chosen {
        Some(Action::Open(s)) => front.open(s),
        Some(Action::Back) => {
            if matches!(screen, Screen::Prefs | Screen::Load) {
                front.go_back();
            } else {
                front.open(Screen::Alone);
            }
        }
        Some(Action::Load(slot)) => requests.0.push(Request::Load(slot)),
        Some(Action::Toggle(name)) => {
            if let Some(m) = super::endgame::AutosavePrefs::radio_minutes(&name) {
                autosave.set(m);
            } else if !super::sound::toggle_pref(&mut sound, &name) {
                atmo.toggle(&name);
            }
        }
        Some(Action::Slider(name)) => {
            if let (Some(r), Some(cur)) = (chosen_rect, input.cursor) {
                super::sound::click_slider(&mut sound, &name, cur.x - r.x as f32, r.w as f32);
            }
        }
        Some(Action::Close) => front.close(),
        Some(Action::Exit) => {
            // в браузере выйти некуда — вкладку закрывает игрок
            if cfg!(not(target_arch = "wasm32")) {
                exit.write(AppExit::Success);
            }
        }
        None => {}
    }
}
