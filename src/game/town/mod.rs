//! Окно города (Q6, веха M2) поверх экономического ядра: колонка слева (`buildings.in2`, место
//! [`WinKind::Town`]) с тремя страницами — «Улучшения города» (3 особенности + 18 слотов, панель стройки),
//! «Город» (уровень, склад, население, доход, наместник, зоны) и «Настроения» (`happiness.in2`: 13
//! факторов `hconst` по 7 группам, риск мятежа) — и попап «Доступные улучшения» (`elui.in2`, три
//! вкладки). Подсказки — внизу над картой, как `rollbuildings.in2`.
//!
//! Открывается клавишей B, выбором своей провинции на карте, H — сразу страница настроений. Действия —
//! вызовы [`crate::sim::SimWorld`]: `start_building`, `cancel_building`, `finish_instantly`,
//! `upgrade_town`, `appoint_governor`. Сноса построек в 1.05 нет — и здесь нет.
//!
//! Геометрия, слоты, ячейки и тексты подсказок — чистая модель [`model`] (с тестами).

pub mod model;

use std::collections::HashMap;

use bevy::asset::LoadState;
use bevy::image::{ImageLoaderSettings, ImageSampler};
use bevy::prelude::*;
use bevy::sprite::Anchor;

use self::model::{
    Ink, Line, Seg, SlotView, Sym, Tab, Tip, TipCtx, TipIcon, mood, popup, progress,
};
use super::assets::RawBytes;
use super::load::{GameData, Session};
use super::sim::{SimTablesRes, SimWorldRes};
use super::text::{Align, BitmapText, Fonts, layout_bitmap_text};
use super::ui::{OpenWindows, UiPointer, WinKind, Z_TOOLTIP, Z_WINDOW, refresh_windows};
use crate::data::politmap::ProvinceId;
use crate::data::screens::IRect;
use crate::sim::tables::{BuildingId, Faith, Feature, SimTables};
use crate::sim::town::Availability;
use crate::sim::unrest::{DisorderState, Remedy};
use crate::sim::world::{ProvinceState, SimWorld};
use crate::view::{Place, virtual_to_world};

/// Над фоном окна города (`Z_WINDOW + 8·2`), под соседними центральными окнами.
const TOWN_Z: f32 = Z_WINDOW + 17.0;
/// Попап — поверх колонки и боковых панелей.
const POPUP_DZ: f32 = 10.0;
/// Сообщение о результате действия.
const FLASH_SECS: f32 = 3.5;
/// Подсказка `rollbuildings.in2`: x = −1 от края карты слева, ширина 431; низ — над нижней панелью.
const TIP_X: f32 = 297.0;
const TIP_W: f32 = 431.0;
const TIP_BOTTOM: f32 = 598.0;

const LIGHT: Color = Color::srgb(230.0 / 255.0, 220.0 / 255.0, 190.0 / 255.0);
const GREEN: Color = Color::srgb(160.0 / 255.0, 195.0 / 255.0, 70.0 / 255.0);
const RED: Color = Color::srgb(235.0 / 255.0, 45.0 / 255.0, 60.0 / 255.0);
const GRAY: Color = Color::srgb(180.0 / 255.0, 180.0 / 255.0, 180.0 / 255.0);
/// `building_txt` «Строим:».
const BUILD_TXT: Color = Color::srgb(220.0 / 255.0, 250.0 / 255.0, 85.0 / 255.0);
/// Фон подсказки: тёмная бирюза отчёта (#0e3c42), полупрозрачная — как в 1.05.
const TIP_BACK: Color = Color::srgba(14.0 / 255.0, 60.0 / 255.0, 66.0 / 255.0, 0.88);
const TIP_EDGE: Color = Color::srgba(0.62, 0.56, 0.38, 0.9);

/// Страница колонки.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Page {
    #[default]
    Buildings,
    Mood,
}

/// Состояние окна города.
#[derive(Resource, Default, Debug)]
pub struct TownUi {
    pub page: Page,
    /// Открыт попап «Доступные улучшения» со слота `.1`.
    pub popup: Option<(Tab, usize)>,
    /// Последняя вкладка попапа.
    pub tab: Tab,
}

/// Сообщение о результате действия (над картой справа от колонки).
#[derive(Resource, Default)]
struct Flash(Option<(String, bool, Timer)>);

/// Картинки окна (`web/prepare_town_assets.py`).
#[derive(Resource)]
struct TownArt {
    images: HashMap<&'static str, Handle<Image>>,
}

impl TownArt {
    fn get(&self, key: &str) -> Handle<Image> {
        self.images.get(key).cloned().unwrap_or_default()
    }
}

const ART: &[&str] = &[
    "buildings",
    "buildings_l",
    "features",
    "castle",
    "symbols",
    "eui_back",
    "tab_left",
    "tab_middle",
    "tab_right",
    "sel_frame",
    "close",
    "buy",
    "cancel",
    "upg",
    "pbar_back",
    "pbar_full",
    "happiness_back",
    "small_bullet",
    "separator",
    "face_happy",
    "face_sad",
    "pbar_food_back",
    "hap_kingdom",
    "hap_dynasty",
    "hap_rebels",
    "hap_townimp",
    "hap_religion_c",
    "hap_religion_ce",
    "hap_religion_od",
    "hap_religion_oi",
    "hap_religion_m",
    "hap_religion_p",
    "hap_taxes",
    "hap_wars",
];

/// Строки окна (`data/town_texts.json` — артефакт сборки `web/prepare_town_assets.py`: подписи, ui_help,
/// настроения). Описания построек — из ядра (`SimTables::buildings[..].description`, Q5b).
#[derive(Resource, Default)]
pub(super) struct TownTexts {
    strings: HashMap<String, String>,
}

impl TownTexts {
    /// RU-имя города по латинскому (`eu_towns.tsv`).
    pub(super) fn town_ru(&self, town: &str) -> Option<&str> {
        self.strings
            .get(&format!("eu_towns;{}", town.to_lowercase()))
            .map(String::as_str)
    }

    /// Название особенности провинции и её описание (`assets.ini`).
    pub(super) fn feature_ru(&self, id: &str) -> (String, String) {
        let get = |k: String| self.strings.get(&k).cloned().unwrap_or_default();
        (
            get(format!("assets;{id}")),
            model::strip_markup(&get(format!("assets;{id}_desc"))),
        )
    }

    fn parse(texts: &[u8]) -> Result<Self, String> {
        let v: serde_json::Value = serde_json::from_slice(texts).map_err(|e| e.to_string())?;
        let strings = v["strings"]
            .as_object()
            .ok_or("town_texts.json: нет strings")?
            .iter()
            .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned())))
            .collect();
        Ok(Self { strings })
    }
}

#[derive(Resource)]
struct TownPending(Handle<RawBytes>);

#[derive(Component)]
struct TownRoot;

#[derive(Component)]
struct TipRoot;

#[derive(Component)]
struct FlashRoot;

/// Действие по щелчку.
#[derive(Clone, Debug, PartialEq)]
enum Act {
    OpenPopup(usize),
    ClosePopup,
    Tab(Tab),
    Build(BuildingId),
    Cancel,
    Buy,
    /// Q5b: средство от беспорядков.
    Remedy(Remedy),
}

/// Активная область (координаты экрана): щелчок и/или подсказка. Из нескольких под курсором берётся
/// старший `layer`: 0 — колонка, 1 — кнопка улучшения на слоте, 2 — подложка попапа, 3 — его ячейки.
#[derive(Component)]
struct Hot {
    rect: IRect,
    layer: u8,
    act: Option<Act>,
    tip: Option<Tip>,
}

/// Спрайт, меняющий кадр при наведении (`None` — скрыт).
#[derive(Component)]
struct HoverLook {
    rect: IRect,
    layer: u8,
    normal: Option<Rect>,
    hover: Option<Rect>,
}

pub struct TownPlugin;

impl Plugin for TownPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TownUi>()
            .init_resource::<Flash>()
            .add_systems(Startup, start_town_loading)
            .add_systems(
                Update,
                (
                    finish_town_loading,
                    town_keys.before(super::ui::hotkeys),
                    town_console.before(super::ui::hotkeys),
                    town_pointer
                        .after(super::ui::update_pointer)
                        .before(super::ui::ui_clicks),
                    town_clicks
                        .after(town_pointer)
                        .before(super::map::map_input),
                    town_follow_selection
                        .after(super::map::map_input)
                        .before(refresh_windows),
                    (town_rebuild, town_hover, town_flash)
                        .chain()
                        .after(refresh_windows)
                        .before(layout_bitmap_text),
                ),
            );
    }
}

fn start_town_loading(mut commands: Commands, assets: Res<AssetServer>) {
    let mut images = HashMap::new();
    for &key in ART {
        images.entry(key).or_insert_with(|| {
            assets
                .load_builder()
                .with_settings(|s: &mut ImageLoaderSettings| s.sampler = ImageSampler::nearest())
                .load(format!("ui/town/{key}.png"))
        });
    }
    commands.insert_resource(TownArt { images });
    commands.insert_resource(TownPending(assets.load("data/town_texts.json")));
    let at = |z: f32| Transform::from_translation(virtual_to_world(Vec2::ZERO).extend(z));
    let left = super::screen::At(Place::TopLeft);
    commands.spawn((TownRoot, left, at(TOWN_Z), Visibility::Inherited));
    commands.spawn((TipRoot, left, at(Z_TOOLTIP + 1.0), Visibility::Hidden));
    commands.spawn((FlashRoot, left, at(Z_TOOLTIP + 0.5), Visibility::Hidden));
}

fn finish_town_loading(
    mut commands: Commands,
    pending: Option<Res<TownPending>>,
    assets: Res<AssetServer>,
    raw: Res<Assets<RawBytes>>,
) {
    let Some(p) = pending else { return };
    if let Some(LoadState::Failed(e)) = assets.get_load_state(&p.0) {
        error!("окно города: строки не загрузились: {e}");
        commands.remove_resource::<TownPending>();
        return;
    }
    let Some(texts) = raw.get(&p.0) else {
        return;
    };
    match TownTexts::parse(&texts.0) {
        Ok(t) => {
            info!("окно города: {} строк", t.strings.len());
            commands.insert_resource(t);
        }
        Err(e) => {
            error!("окно города: {e}");
            commands.insert_resource(TownTexts::default());
        }
    }
    commands.remove_resource::<TownPending>();
}

/// Esc закрывает сначала попап; B — «Строительство», H — «Настроения» выбранного своего города.
fn town_keys(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    session: Option<Res<Session>>,
    world: Option<Res<SimWorldRes>>,
    mut open: ResMut<OpenWindows>,
    mut ui: ResMut<TownUi>,
) {
    if keys.just_pressed(KeyCode::Escape) && ui.popup.is_some() && open.is_open(WinKind::Town) {
        ui.popup = None;
        keys.clear_just_pressed(KeyCode::Escape);
    }
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let own = || {
        let (id, w) = (session.as_ref()?.selected?, world.as_ref()?);
        let owner = w.province(id)?.owner;
        (owner.is_some() && owner == w.player).then_some(())
    };
    for (key, page) in [
        (KeyCode::KeyB, Page::Buildings),
        (KeyCode::KeyH, Page::Mood),
    ] {
        if shift || !keys.just_pressed(key) || own().is_none() {
            continue;
        }
        if open.is_open(WinKind::Town) && ui.page == page {
            open.close(WinKind::Town);
        } else {
            ui.page = page;
            ui.popup = None;
            open.open(WinKind::Castle);
            open.open(WinKind::Town);
        }
    }
    // попап живёт только вместе с окном
    if ui.popup.is_some() && !open.is_open(WinKind::Town) {
        ui.popup = None;
    }
}

/// Q5b: Shift+D при открытом окне своего города — аналог консольной команды 1.05 `disorder`
/// (`FUN_006595c0`; естественного порога беспорядков в 1.05 нет): город впадает в беспорядки, кнопки
/// средств на странице настроений оживают. Shift+F — +5000 золота в казну владельца (средства стоят
/// 2000/5000 при стартовых 1000; своей консольной команды казны в 1.05 не нашлось, это ключ ремейка).
/// Для проверки и smoke.
fn town_console(
    keys: Res<ButtonInput<KeyCode>>,
    open: Res<OpenWindows>,
    session: Option<Res<Session>>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    mut flash: ResMut<Flash>,
) {
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let riot = keys.just_pressed(KeyCode::KeyD);
    let gold = keys.just_pressed(KeyCode::KeyF);
    if !shift || !(riot || gold) || !open.is_open(WinKind::Town) {
        return;
    }
    let (Some(session), Some(tables), Some(mut world)) = (session, tables, world) else {
        return;
    };
    let Some(pid) = session.selected else { return };
    if gold {
        let Some(k) = world.province(pid).and_then(|p| p.owner) else {
            return;
        };
        world.kingdoms[k].treasury.gold += 5000;
        // книга баланса (инфляция зависит от казны) — сразу, а не со следующим тактом
        world.refresh(&tables);
        let total = world.kingdoms[k].treasury.gold;
        flash.0 = Some((
            format!("Казна +5000 золота (ключ smoke): {total}."),
            true,
            Timer::from_seconds(FLASH_SECS, TimerMode::Once),
        ));
        return;
    }
    let (text, ok) = match world.start_disorder(&tables, pid) {
        Ok(()) => ("Беспорядки в городе (консоль disorder).".to_string(), true),
        Err(e) => (model::action_error_ru(&e), false),
    };
    flash.0 = Some((text, ok, Timer::from_seconds(FLASH_SECS, TimerMode::Once)));
}

/// Попап — тоже интерфейс (карта под ними щелчков не получает).
fn town_pointer(open: Res<OpenWindows>, ui: Res<TownUi>, mut pointer: ResMut<UiPointer>) {
    if open.is_open(WinKind::Town)
        && !pointer.over_ui
        && ui.popup.is_some()
        && pointer.over(Place::TopLeft, popup::RECT)
    {
        pointer.claim(Place::TopLeft);
    }
}

fn hovered<'a>(
    hots: impl Iterator<Item = (Entity, &'a Hot)>,
    v: Vec2,
) -> Option<(Entity, &'a Hot)> {
    hots.filter(|(_, h)| h.rect.contains(v.x, v.y))
        .max_by_key(|(_, h)| h.layer)
}

#[allow(clippy::too_many_arguments)]
fn town_clicks(
    pointer: Res<UiPointer>,
    buttons: Res<ButtonInput<MouseButton>>,
    open: Res<OpenWindows>,
    hots: Query<(Entity, &Hot)>,
    session: Option<Res<Session>>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    mut ui: ResMut<TownUi>,
    mut flash: ResMut<Flash>,
) {
    if !buttons.just_pressed(MouseButton::Left) || !open.is_open(WinKind::Town) {
        return;
    }
    let Some(v) = pointer.at(Place::TopLeft) else { return };
    let hit = hovered(hots.iter(), v).and_then(|(_, h)| h.act.clone());
    let Some(act) = hit else {
        // щелчок мимо попапа закрывает его
        if ui.popup.is_some() && !popup::RECT.contains(v.x, v.y) {
            ui.popup = None;
        }
        return;
    };
    let (Some(session), Some(tables), Some(mut world)) = (session, tables, world) else {
        return;
    };
    let Some(pid) = session.selected else { return };
    let t: &SimTables = &tables;
    let mut say = |r: Result<String, crate::sim::ActionError>| {
        flash.0 = Some(match r {
            Ok(s) => (s, true, Timer::from_seconds(FLASH_SECS, TimerMode::Once)),
            Err(e) => (
                model::action_error_ru(&e),
                false,
                Timer::from_seconds(FLASH_SECS, TimerMode::Once),
            ),
        });
    };
    match act {
        Act::OpenPopup(slot) => {
            let tab = ui.tab;
            ui.popup = Some((tab, slot));
        }
        Act::ClosePopup => ui.popup = None,
        Act::Tab(tab) => {
            ui.tab = tab;
            if let Some(p) = &mut ui.popup {
                p.0 = tab;
            }
        }
        Act::Build(b) => {
            let r = world.start_building(t, pid, b);
            if r.is_ok() {
                ui.popup = None;
            }
            say(r.map(|_| {
                format!(
                    "Заложено: {} (−{} золота).",
                    t.buildings[b].name, t.buildings[b].cost_gold
                )
            }));
        }
        Act::Cancel => {
            let r = world.cancel_building(t, pid);
            say(r.map(|g| format!("Стройка отменена, в казну вернулось {g} золота.")));
        }
        Act::Buy => {
            let name = world
                .province(pid)
                .and_then(|p| p.town.construction.as_ref())
                .map(|c| t.buildings[c.building].name.clone())
                .unwrap_or_default();
            let r = world.finish_instantly(t, pid);
            say(r.map(|g| format!("Достроено: {name} (−{g} золота).")));
        }
        Act::Remedy(rm) => {
            let r = world.apply_remedy(t, pid, rm);
            say(r.map(|c| match rm {
                Remedy::KillUnhappy => format!(
                    "Недовольные казнены (погибших: {}), Сила державы −{}.",
                    c.people, c.power
                ),
                Remedy::Beer => format!("Горожане пьют за короля (−{} золота).", c.gold),
                Remedy::HonestWord => format!(
                    "Король дал слово (−{} золота): город ждёт 10 минут.",
                    c.gold
                ),
            }));
        }
    }
}

/// Другая провинция — попап закрывается; колонку показывает панель города (`castle.rs`).
fn town_follow_selection(
    session: Option<Res<Session>>,
    mut ui: ResMut<TownUi>,
    mut last: Local<Option<ProvinceId>>,
) {
    let Some(session) = session else { return };
    if session.selected != *last {
        *last = session.selected;
        if ui.popup.is_some() {
            ui.popup = None;
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Рисование
// ---------------------------------------------------------------------------------------------

/// Перо: сущности — дети корня в координатах экрана (x вправо, y вниз) от начала `o`.
struct Pen<'a, 'w, 's> {
    c: &'a mut Commands<'w, 's>,
    root: Entity,
    art: &'a TownArt,
    fonts: &'a Fonts,
    o: (i32, i32),
    z: f32,
    layer: u8,
}

#[allow(clippy::too_many_arguments)]
impl Pen<'_, '_, '_> {
    fn tf(&self, x: f32, y: f32, dz: f32) -> Transform {
        Transform::from_xyz(self.o.0 as f32 + x, -(self.o.1 as f32 + y), self.z + dz)
    }

    fn abs(&self, r: IRect) -> IRect {
        r.offset(self.o.0, self.o.1)
    }

    fn image(&mut self, key: &str, src: Option<Rect>, x: f32, y: f32, dz: f32) -> Entity {
        let image = self.art.get(key);
        let tf = self.tf(x, y, dz);
        self.c
            .spawn((
                ChildOf(self.root),
                Sprite {
                    image,
                    rect: src,
                    ..default()
                },
                Anchor::TOP_LEFT,
                tf,
            ))
            .id()
    }

    fn frame(&mut self, key: &str, fx: f32, fy: f32, w: f32, h: f32, x: f32, y: f32, dz: f32) {
        self.image(key, Some(Rect::new(fx, fy, fx + w, fy + h)), x, y, dz);
    }

    fn fill(&mut self, color: Color, x: f32, y: f32, w: f32, h: f32, dz: f32) {
        let tf = self.tf(x, y, dz);
        self.c.spawn((
            ChildOf(self.root),
            Sprite::from_color(color, Vec2::new(w.max(0.0), h.max(0.0))),
            Anchor::TOP_LEFT,
            tf,
        ));
    }

    fn frame_box(&mut self, color: Color, x: f32, y: f32, w: f32, h: f32, dz: f32) {
        self.fill(color, x, y, w, 1.0, dz);
        self.fill(color, x, y + h - 1.0, w, 1.0, dz);
        self.fill(color, x, y, 1.0, h, dz);
        self.fill(color, x + w - 1.0, y, 1.0, h, dz);
    }

    fn text(&mut self, t: BitmapText, x: f32, y: f32, dz: f32) {
        let tf = self.tf(x, y, dz);
        self.c.spawn((ChildOf(self.root), t, tf));
    }

    /// Текст с тенью; `w` — бокс выравнивания.
    fn say(
        &mut self,
        s: impl Into<String>,
        font: &str,
        color: Color,
        x: f32,
        y: f32,
        w: f32,
        a: Align,
    ) {
        let t = BitmapText::new(s, font)
            .color(color)
            .shadow(Color::BLACK)
            .align(a)
            .width(w);
        self.text(t, x, y, 0.3);
    }

    fn hot(&mut self, r: IRect, act: Option<Act>, tip: Option<Tip>) {
        let rect = self.abs(r);
        let layer = self.layer;
        self.c.spawn((
            ChildOf(self.root),
            Hot {
                rect,
                layer,
                act,
                tip,
            },
        ));
    }

    /// Кадр-подсветка при наведении (рамка `sel_frame`, кадр R кнопок).
    fn hover(&mut self, key: &str, r: IRect, normal: Option<Rect>, hover: Option<Rect>, dz: f32) {
        let e = self.image(key, normal.or(hover), r.x as f32, r.y as f32, dz);
        let rect = self.abs(r);
        let layer = self.layer;
        self.c.entity(e).insert((
            HoverLook {
                rect,
                layer,
                normal,
                hover,
            },
            if normal.is_some() {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            },
        ));
    }

    fn sym(&mut self, s: Sym, x: f32, y: f32) {
        let f = s.frame() as f32 * 18.0;
        self.frame("symbols", f, 0.0, 18.0, 16.0, x, y, 0.3);
    }

    /// Иконка постройки 66×41, кадр `f` полосы.
    fn building(&mut self, b: BuildingId, f: u32, x: f32, y: f32, dz: f32) {
        let (col, row) = ((b % 17) as f32, (b / 17) as f32);
        self.frame(
            "buildings",
            col * 66.0,
            row * 205.0 + f as f32 * 41.0,
            66.0,
            41.0,
            x,
            y,
            dz,
        );
    }

    /// Строка со значками; возвращает ширину.
    fn rich(&mut self, segs: &[Seg], font: &str, x: f32, y: f32) -> f32 {
        let h = self.fonts.height(font);
        let mut cx = x;
        for s in segs {
            match s {
                Seg::Text(t, ink) => {
                    let w = self.fonts.measure(font, t);
                    self.text(
                        BitmapText::new(t.clone(), font)
                            .color(ink_color(*ink))
                            .shadow(Color::BLACK),
                        cx,
                        y,
                        0.3,
                    );
                    cx += w;
                }
                Seg::Sym(sym) => {
                    self.sym(*sym, cx + 1.0, y + ((h - 16.0) / 2.0).round().max(0.0));
                    cx += 20.0;
                }
            }
        }
        cx - x
    }

    fn button(&mut self, label: &str, r: IRect, enabled: bool, act: Option<Act>, tip: Tip) {
        let (x, y, w, h) = (r.x as f32, r.y as f32, r.w as f32, r.h as f32);
        self.fill(Color::srgba(0.07, 0.07, 0.06, 0.85), x, y, w, h, 0.1);
        let edge = if enabled {
            Color::srgb(0.78, 0.66, 0.36)
        } else {
            Color::srgb(0.35, 0.33, 0.30)
        };
        self.frame_box(edge, x, y, w, h, 0.15);
        let fh = self.fonts.height("rebels");
        self.say(
            label,
            "rebels",
            if enabled { LIGHT } else { GRAY },
            x,
            y + ((h - fh) / 2.0).floor(),
            w,
            Align::Center,
        );
        self.hot(r, act.filter(|_| enabled), Some(tip));
    }
}

fn ink_color(i: Ink) -> Color {
    match i {
        Ink::Title => Color::WHITE,
        Ink::Text => Color::srgb(226.0 / 255.0, 226.0 / 255.0, 226.0 / 255.0),
        Ink::Dim => Color::srgb(0.62, 0.64, 0.62),
        Ink::Bad => Color::srgb(226.0 / 255.0, 100.0 / 255.0, 100.0 / 255.0),
        Ink::Good => GREEN,
    }
}

/// Всё, что нужно страницам.
struct Cx<'a> {
    data: &'a GameData,
    texts: &'a TownTexts,
    t: &'a SimTables,
    w: &'a SimWorld,
    pid: ProvinceId,
    p: &'a ProvinceState,
    /// Провинция игрока (можно строить); чужая — только смотреть.
    own: bool,
    faith: Faith,
    gold: i64,
}

impl Cx<'_> {
    fn ru(&self, key: &str) -> String {
        self.texts
            .strings
            .get(key)
            .map(|s| s.replace('&', ""))
            .unwrap_or_else(|| self.data.ru(key))
    }

    fn realm_key(&self) -> Option<&str> {
        self.data.world.province(self.pid).map(|p| p.key.as_str())
    }

    fn tip_ctx<R>(&self, f: impl FnOnce(&TipCtx) -> R) -> R {
        let ru = |k: &str| self.ru(k);
        let describe = |b: BuildingId| self.t.buildings.get(b).map(|d| d.description.clone());
        let en = |b: BuildingId| {
            self.data
                .world
                .names
                .get("buildings", &self.t.buildings[b].id)
                .map(|n| n.en.clone())
        };
        f(&TipCtx {
            ru: &ru,
            describe: &describe,
            en: &en,
            faith: self.faith,
            treasury: self.gold,
        })
    }

    /// Описание постройки (без разметки `%1…%`).
    fn desc_line(&self, b: BuildingId) -> Option<Line> {
        self.t
            .buildings
            .get(b)
            .map(|d| &d.description)
            .filter(|d| !d.is_empty())
            .map(|d| Line::Plain(model::strip_markup(d), Ink::Text))
    }

    fn busy(&self) -> Option<BuildingId> {
        self.p.town.construction.as_ref().map(|c| c.building)
    }
}

#[allow(clippy::too_many_arguments)]
fn town_rebuild(
    mut commands: Commands,
    open: Res<OpenWindows>,
    ui: Res<TownUi>,
    data: Option<Res<GameData>>,
    session: Option<Res<Session>>,
    fonts: Option<Res<Fonts>>,
    texts: Option<Res<TownTexts>>,
    art: Res<TownArt>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<Res<SimWorldRes>>,
    root: Single<Entity, With<TownRoot>>,
) {
    let (Some(data), Some(session), Some(fonts), Some(texts)) = (data, session, fonts, texts)
    else {
        return;
    };
    let sim_changed = world.as_ref().is_some_and(|w| w.is_changed())
        || tables.as_ref().is_some_and(|t| t.is_added());
    if !(open.is_changed()
        || ui.is_changed()
        || session.is_changed()
        || texts.is_added()
        || fonts.is_added()
        || sim_changed)
    {
        return;
    }
    let root = *root;
    commands.entity(root).despawn_children();
    if !open.is_open(WinKind::Town) {
        return;
    }
    let win = data
        .layout(WinKind::Town.asset())
        .map_or(IRect::new(0, 51, 250, 588), |l| WinKind::Town.rect(l));
    let mut pen = Pen {
        c: &mut commands,
        root,
        art: &art,
        fonts: &fonts,
        o: (win.x, win.y),
        z: 0.0,
        layer: 0,
    };
    let (Some(tables), Some(world), Some(pid)) = (tables, world, session.selected) else {
        pen.say(
            "Экономика загружается…",
            "rebels",
            LIGHT,
            0.0,
            100.0,
            250.0,
            Align::Center,
        );
        return;
    };
    let Some(p) = world.province(pid) else { return };
    let owner = p.owner;
    let cx = Cx {
        data: &data,
        texts: &texts,
        t: &tables,
        w: &world,
        pid,
        p,
        own: owner.is_some() && owner == world.player,
        faith: owner.map_or(p.faith, |k| world.kingdoms[k].religion.faith()),
        gold: owner.map_or(0, |k| world.kingdoms[k].treasury.gold),
    };
    match ui.page {
        Page::Buildings => draw_buildings(&mut pen, &cx, &ui),
        Page::Mood => draw_mood(&mut pen, &cx),
    }
    if ui.page == Page::Buildings
        && cx.own
        && let Some((tab, _)) = ui.popup
    {
        pen.o = (popup::RECT.x, popup::RECT.y);
        pen.z = POPUP_DZ;
        pen.layer = 3;
        draw_popup(&mut pen, &cx, tab);
    }
}

/// Заголовок колонки: Monotype Corsiva, как `[title]` раскладок (`buildings.in2` — `happy_1` = Corsiva 16,
/// у ремейка ближайший по кеглю на кадре VM 89 — 18; `happiness.in2` — `proposal` = Corsiva 14), чёрный
/// с серой тенью 1,1. Не Mistral (`old_eng_*`): на кадрах 1.05 заголовок колонки — Corsiva.
fn title(pen: &mut Pen, s: &str, font: &str) {
    let font = if pen.fonts.measure(font, s) > 240.0 {
        "proposal"
    } else {
        font
    };
    let r = model::TITLE;
    let h = pen.fonts.height(font);
    let t = BitmapText::new(s, font)
        .color(Color::BLACK)
        .shadow(Color::srgba(
            180.0 / 255.0,
            180.0 / 255.0,
            180.0 / 255.0,
            0.31,
        ))
        .align(Align::Center)
        .width(r.w as f32);
    pen.text(
        t,
        r.x as f32,
        (r.y as f32 + (r.h as f32 - h) / 2.0).floor(),
        0.3,
    );
}

fn draw_buildings(pen: &mut Pen, cx: &Cx, ui: &TownUi) {
    let t = cx.t;
    title(pen, &cx.ru("buildingsui;wndtxt"), "mon_cor_18");
    // особенности провинции
    for (i, f) in cx.p.features.iter().take(model::FEATURE_SLOTS).enumerate() {
        let r = model::feature_rect(i);
        let fi = Feature::ALL.iter().position(|x| *x == f).unwrap_or(0);
        pen.frame(
            "features",
            fi as f32 * 58.0,
            0.0,
            58.0,
            58.0,
            r.x as f32,
            r.y as f32,
            0.1,
        );
        let key = format!("assets;{}", f.id());
        let mut tip = Tip::text(
            cx.ru(&key),
            model::strip_markup(&cx.ru(&format!("{key}_desc"))),
        );
        tip.icon = Some(TipIcon::Feature(fi));
        pen.hot(r, None, Some(tip));
    }
    // 18 слотов
    let busy = cx.busy();
    for (i, s) in model::slots(t, &cx.p.town).into_iter().enumerate() {
        let ic = model::slot_icon(i);
        let (x, y) = (ic.x as f32, ic.y as f32);
        match s {
            SlotView::Empty => {
                let open_here = ui.popup.is_some_and(|(_, slot)| slot == i);
                if open_here {
                    pen.image("sel_frame", None, x, y, 0.2);
                } else if cx.own {
                    pen.hover(
                        "sel_frame",
                        ic,
                        None,
                        Some(Rect::new(0.0, 0.0, 66.0, 41.0)),
                        0.2,
                    );
                }
                pen.hot(
                    ic,
                    cx.own.then_some(Act::OpenPopup(i)),
                    Some(Tip::text(
                        cx.ru("buildingsui;empty_title"),
                        if cx.own {
                            cx.ru("buildingsui;empty_description")
                        } else {
                            String::new()
                        },
                    )),
                );
            }
            SlotView::Built {
                building,
                upgrade,
                upgrading,
            } => {
                if let (Some(pct), Some(up)) = (upgrading, busy) {
                    pen.building(up, model::FRAME_BUILDING, x, y, 0.1);
                    percent(pen, i, pct);
                    let tip = construction_tip(cx, up, "buildingsui;upgrading event icon");
                    pen.hot(ic, None, Some(tip));
                    continue;
                }
                pen.building(building, model::FRAME_NORMAL, x, y, 0.1);
                let mut tip = Tip {
                    icon: Some(TipIcon::Building(building, 0)),
                    title: vec![Seg::Text(t.buildings[building].name.clone(), Ink::Title)],
                    lines: cx.tip_ctx(|tc| model::building_lines(t, building, None, tc)),
                };
                if !cx.own {
                    tip.lines.truncate(2);
                }
                // Q8: щелчок по адмиралтейству (береговой охране) открывает импорт — `advantages::adv_clicks`
                if cx.own && super::advantages::model::is_import_building(t, building) {
                    tip.lines.push(Line::Plain(
                        "Щелчок — импорт редких товаров.".into(),
                        Ink::Good,
                    ));
                }
                pen.hot(ic, None, Some(tip));
                // кнопка улучшения на слоте предшественника
                if let Some(up) = upgrade.filter(|_| cx.own) {
                    let a = cx.w.build_availability(t, cx.pid, up);
                    if matches!(
                        a,
                        Availability::Available
                            | Availability::Locked(_)
                            | Availability::Blocked(_)
                    ) {
                        let look = model::cell_look(
                            &a,
                            busy.is_some(),
                            t.buildings[up].cost_gold <= cx.gold,
                        );
                        let r = model::slot_upgrade(i);
                        let frame = |k: f32| Some(Rect::new(k * 19.0, 0.0, k * 19.0 + 19.0, 19.0));
                        pen.layer = 1;
                        if look.clickable() {
                            pen.hover("upg", r, frame(0.0), frame(1.0), 0.4);
                        } else {
                            pen.image("upg", frame(3.0), r.x as f32, r.y as f32, 0.4);
                        }
                        let prefix = format!(
                            "{} ",
                            cx.ru("buildingsui;help_upgrade_title")
                                .split('<')
                                .next()
                                .unwrap_or("Улучшить до:")
                                .trim()
                        );
                        let tip = cx.tip_ctx(|tc| model::build_tip(t, up, &a, busy, &prefix, tc));
                        // кнопка поверх слота (layer 1), у слота — своя подсказка
                        pen.hot(r, look.clickable().then_some(Act::Build(up)), Some(tip));
                        pen.layer = 0;
                    }
                }
            }
            SlotView::Constructing { building, pct } => {
                pen.building(building, model::FRAME_BUILDING, x, y, 0.1);
                percent(pen, i, pct);
                let tip = construction_tip(cx, building, "buildingsui;building event icon");
                pen.hot(ic, None, Some(tip));
            }
        }
    }
    draw_progress(pen, cx);
}

fn percent(pen: &mut Pen, slot: usize, pct: u32) {
    let r = model::slot_percent(slot);
    let h = pen.fonts.height("tooltips");
    pen.say(
        format!("{pct}%"),
        "tooltips",
        Color::WHITE,
        r.x as f32,
        r.y as f32 + ((r.h as f32 - h) / 2.0).floor(),
        r.w as f32,
        Align::Center,
    );
}

/// «Идет строительство: Конюшня» + молоты.
fn construction_tip(cx: &Cx, b: BuildingId, key: &str) -> Tip {
    let t = cx.t;
    let name = &t.buildings[b].name;
    let title = cx.ru(key).replace("<BUILDING_NAME>", name);
    let c = cx.p.town.construction.as_ref();
    let done = c.map_or(0, |c| c.progress);
    let mut tip = Tip {
        icon: Some(TipIcon::Building(b, model::FRAME_BUILDING)),
        title: vec![Seg::Text(title, Ink::Title)],
        lines: vec![Line::Rich(vec![
            Seg::Text(format!("{done}/{}", t.buildings[b].cost_workers), Ink::Text),
            Seg::Sym(Sym::Workers),
            Seg::Text(
                format!("  +{} за такт", cx.p.output.yield_.workers.max(0)),
                Ink::Text,
            ),
        ])],
    };
    tip.lines.extend(cx.desc_line(b));
    tip
}

/// Нижняя панель стройки: иконка, «+4 ⚒», «8/500 ⚒», полоса, отмена, «молния», «Строим: …».
fn draw_progress(pen: &mut Pen, cx: &Cx) {
    let Some(c) = cx.p.town.construction.as_ref() else {
        return;
    };
    let t = cx.t;
    let b = c.building;
    let def = &t.buildings[b];
    let fr = |r: IRect| (r.x as f32, r.y as f32, r.w as f32, r.h as f32);
    // фон панели поверх рельефа города
    pen.fill(
        Color::srgba(0.13, 0.13, 0.12, 0.93),
        6.0,
        466.0,
        238.0,
        114.0,
        0.05,
    );
    let (x, y, _, _) = fr(progress::ICON);
    pen.frame(
        "buildings_l",
        (b % 17) as f32 * 89.0,
        (b / 17) as f32 * 56.0,
        89.0,
        56.0,
        x,
        y,
        0.1,
    );
    pen.hot(
        progress::ICON,
        None,
        Some(Tip::text(
            def.name.clone(),
            cx.ru("ui_help;happinesswnd_progress_building_icon_d"),
        )),
    );
    let font = "mon_cor_10";
    let (x, y, w, _) = fr(progress::WORKERS_TXT);
    pen.say(
        format!("+{}", cx.p.output.yield_.workers.max(0)),
        font,
        Color::WHITE,
        x - 4.0,
        y,
        w + 4.0,
        Align::Right,
    );
    let (x, y, _, _) = fr(progress::WORKERS_ICON);
    pen.sym(Sym::Workers, x, y);
    let (x, y, w, _) = fr(progress::DONE_TXT);
    pen.say(
        format!("{}/{}", c.progress, def.cost_workers),
        font,
        Color::WHITE,
        x,
        y,
        w - 2.0,
        Align::Right,
    );
    let (x, y, _, _) = fr(progress::DONE_ICON);
    pen.sym(Sym::Workers, x, y);
    let serfs = Tip::text(
        cx.ru("ui_help;happinesswnd_progress_building_serfs"),
        cx.ru("ui_help;happinesswnd_progress_building_serfs_d"),
    );
    pen.hot(IRect::new(4, 506, 60, 22), None, Some(serfs.clone()));
    pen.hot(IRect::new(146, 506, 100, 22), None, Some(serfs));
    // полоса: красная подложка, зелёная заливка
    let (x, y, w, h) = fr(progress::BAR);
    pen.image("pbar_back", None, x, y, 0.1);
    let fill = (w * model::pct(c.progress, def.cost_workers) as f32 / 100.0).round();
    if fill > 0.0 {
        pen.frame("pbar_full", 0.0, 0.0, fill, h, x, y, 0.15);
    }
    pen.hot(
        progress::BAR,
        None,
        Some(Tip::text(
            cx.ru("ui_help;happinesswnd_progress_building_text"),
            cx.ru("ui_help;happinesswnd_progress_building_text_d"),
        )),
    );
    let upgrade = def.upgrade_of.is_some();
    // отмена: всё золото назад, молоты пропадают (Q23b)
    if cx.own {
        let f = |k: f32| Some(Rect::new(k * 40.0, 0.0, k * 40.0 + 40.0, 31.0));
        pen.hover("cancel", progress::CANCEL, f(0.0), f(1.0), 0.3);
        let key = if upgrade {
            "buildingsui;help_cancelupgrade_title"
        } else {
            "buildingsui;help_delete_title"
        };
        let mut tip = Tip::text(
            cx.ru(key).replace("<BUILDING_NAME>", &def.name),
            format!(
                "Стройка отменяется: в казну вернётся {} золота, вложенные {} молотов пропадут.",
                def.cost_gold, c.progress
            ),
        );
        tip.icon = Some(TipIcon::Building(b, model::FRAME_BUILDING));
        pen.hot(progress::CANCEL, Some(Act::Cancel), Some(tip));
        // мгновенная постройка: 30 × недостающие молоты (Q23a)
        let cost = cx.p.town.instant_cost(t).unwrap_or(0);
        let afford = cost <= cx.gold;
        let f = |k: f32| Some(Rect::new(k * 43.0, 0.0, k * 43.0 + 43.0, 31.0));
        if afford {
            pen.hover("buy", progress::BUY, f(0.0), f(1.0), 0.3);
        } else {
            let (x, y, _, _) = fr(progress::BUY);
            pen.image("buy", f(3.0), x, y, 0.3);
        }
        let head = cx
            .ru("buildingsui;help_fb_title")
            .replace("<BUILDING_NAME>", &def.name)
            .replace("<BUILDING_COST>", "")
            .trim_end()
            .to_owned();
        let mut title = vec![Seg::Text(head, Ink::Title)];
        title.extend([
            Seg::Text(" (".into(), Ink::Title),
            Seg::Text(cost.to_string(), if afford { Ink::Title } else { Ink::Bad }),
            Seg::Sym(Sym::Gold),
            Seg::Text(")".into(), Ink::Title),
        ]);
        let mut lines: Vec<Line> = cx.desc_line(b).into_iter().collect();
        lines.push(Line::Plain(
            format!(
                "30 золота за каждый недостающий молот: {} × 30.",
                (def.cost_workers - c.progress).max(0)
            ),
            Ink::Dim,
        ));
        if !afford {
            lines.push(Line::Plain(
                format!("Не хватает золота: в казне {}.", cx.gold),
                Ink::Bad,
            ));
        }
        pen.hot(
            progress::BUY,
            Some(Act::Buy),
            Some(Tip {
                icon: Some(TipIcon::Building(b, model::FRAME_BUILDING)),
                title,
                lines,
            }),
        );
    }
    let (x, y, w, _) = fr(progress::LABEL);
    let key = if upgrade {
        "buildingsui;upgrading txt"
    } else {
        "buildingsui;building txt"
    };
    pen.say(cx.ru(key), "dipl_title", BUILD_TXT, x, y, w, Align::Center);
    let (x, y, w, _) = fr(progress::NAME);
    pen.say(
        def.name.clone(),
        "rebels",
        Color::WHITE,
        x,
        y,
        w,
        Align::Left,
    );
}

fn draw_popup(pen: &mut Pen, cx: &Cx, tab: Tab) {
    let t = cx.t;
    pen.image("eui_back", None, 0.0, 0.0, 0.0);
    let r = popup::TITLE;
    let h = pen.fonts.height("proposal");
    let tt = BitmapText::new(cx.ru("buildingsui;wndavailtxt"), "proposal")
        .color(Color::BLACK)
        .align(Align::Center)
        .width(r.w as f32);
    pen.text(
        tt,
        r.x as f32,
        r.y as f32 + ((r.h as f32 - h) / 2.0).floor(),
        0.3,
    );
    // вкладки: полоса 3×2 кадра — верхний ряд обычный/наведение, нижний — выбранная
    for (i, (tb, key)) in Tab::ALL
        .into_iter()
        .zip(["tab_left", "tab_middle", "tab_right"])
        .enumerate()
    {
        let r = popup::TABS[i];
        let (w, h) = (r.w as f32, r.h as f32);
        if tb == tab {
            pen.frame(key, 0.0, h, w, h, r.x as f32, r.y as f32, 0.1);
        } else {
            pen.hover(
                key,
                r,
                Some(Rect::new(0.0, 0.0, w, h)),
                Some(Rect::new(w, 0.0, 2.0 * w, h)),
                0.1,
            );
        }
        pen.hot(r, Some(Act::Tab(tb)), Some(Tip::text(tb.title(), "")));
    }
    let busy = cx.busy();
    for (ci, b) in model::popup_cells(t, tab, cx.faith).into_iter().enumerate() {
        let Some(b) = b else { continue };
        let a = cx.w.build_availability(t, cx.pid, b);
        let look = model::cell_look(&a, busy.is_some(), t.buildings[b].cost_gold <= cx.gold);
        let Some(frame) = look.frame() else { continue };
        let r = popup::cell(ci);
        pen.building(b, frame, r.x as f32, r.y as f32, 0.1);
        pen.hover(
            "sel_frame",
            r,
            None,
            Some(Rect::new(0.0, 0.0, 66.0, 41.0)),
            0.2,
        );
        let tip = cx.tip_ctx(|tc| model::build_tip(t, b, &a, busy, "", tc));
        pen.hot(r, look.clickable().then_some(Act::Build(b)), Some(tip));
    }
    let f = |k: f32| Some(Rect::new(k * 26.0, 0.0, k * 26.0 + 26.0, 25.0));
    pen.hover("close", popup::CLOSE, f(0.0), f(1.0), 0.2);
    pen.hot(
        popup::CLOSE,
        Some(Act::ClosePopup),
        Some(Tip::text("Закрыть", "Esc")),
    );
    // весь попап — интерфейс: пустые места тоже «съедают» подсказки колонки
    pen.layer = 2;
    pen.hot(IRect::new(0, 0, popup::RECT.w, popup::RECT.h), None, None);
    pen.layer = 3;
}

fn draw_mood(pen: &mut Pen, cx: &Cx) {
    let p = cx.p;
    pen.image("happiness_back", None, 0.0, 0.0, 0.0);
    let realm = cx.realm_key();
    let head = cx
        .data
        .declension
        .expand(&cx.ru("happiness;wndtxt"), None, realm);
    title(pen, &head, "proposal");
    // риск восстания
    let rc = mood::RISK_CAPTION;
    let h = pen.fonts.height("happy_1");
    pen.say(
        cx.ru("happiness;rrcaption"),
        "happy_1",
        Color::WHITE,
        rc.x as f32,
        rc.y as f32 + ((rc.h as f32 - h) / 2.0).floor(),
        rc.w as f32,
        Align::Left,
    );
    let rp = mood::RISK_PERC;
    // Q5b: риск со знаком, как в 1.05 (кадр `124`: «Риск восстания. −5%», значок зелёный)
    let risk_color = if p.risk >= 50 {
        RED
    } else if p.risk > 0 {
        Color::srgb(0.95, 0.80, 0.35)
    } else {
        GREEN
    };
    pen.say(
        format!("{}%", p.risk),
        "happy_1",
        risk_color,
        rp.x as f32,
        rp.y as f32 + ((rp.h as f32 - h) / 2.0).floor() - 2.0,
        rp.w as f32,
        Align::Center,
    );
    pen.hot(
        IRect::new(rc.x, rc.y, rc.w, rc.h),
        None,
        Some(Tip::text(
            cx.ru("happiness;rrcaption"),
            cx.ru("happiness;rrcaption_desc"),
        )),
    );
    // группы
    let dynasty = p.owner.map_or([0; 5], |k| {
        let d = &cx.w.kingdoms[k].mood.dynasty;
        [d[0].value, d[1].value, d[2].value, d[3].value, d[4].value]
    });
    let buildings: Vec<(String, i64)> = p
        .town
        .built
        .iter()
        .map(|&b| &cx.t.buildings[b])
        .filter(|d| d.happiness != 0)
        .map(|d| (d.name.clone(), d.happiness))
        .collect();
    let religion = p
        .owner
        .map_or(crate::sim::tables::ReligionState::initial(p.faith), |k| {
            cx.w.kingdoms[k].religion
        });
    let ru = |k: &str| cx.ru(k);
    let famous = cx.w.rebels.famous_rows(p.id as u16);
    let groups = model::mood_groups(&p.happiness, dynasty, &famous, &buildings, religion, &ru);
    let list = mood::LIST;
    // низ списка — над итогом и средствами от беспорядков
    let bottom = 430.0_f32.min((list.y + list.h) as f32);
    let mut y = list.y as f32;
    let value_color = |v: i64| match v.signum() {
        1 => GREEN,
        -1 => RED,
        _ => GRAY,
    };
    let fmt = |v: i64| {
        if v == 0 {
            "0".to_string()
        } else {
            format!("{v:+}")
        }
    };
    let rh = pen.fonts.height("rebels");
    for g in &groups {
        if y + mood::ROW_H as f32 > bottom + 8.0 {
            break;
        }
        let x = list.x as f32;
        pen.frame(
            g.icon,
            0.0,
            0.0,
            42.0,
            30.0,
            x + mood::ICON.0 as f32,
            y + mood::ICON.1 as f32,
            0.1,
        );
        let cap = cx.ru(&format!("happiness;parenttxt{}", g.key));
        let ty = y + ((mood::ROW_H as f32 - rh) / 2.0).floor();
        pen.say(
            cap.clone(),
            "rebels",
            LIGHT,
            x + mood::TEXT_X as f32,
            ty,
            120.0,
            Align::Left,
        );
        pen.say(
            fmt(g.total),
            "tooltips",
            value_color(g.total),
            x + mood::QTY.0 as f32,
            ty + 1.0,
            mood::QTY.1 as f32,
            Align::Center,
        );
        if g.total != 0 {
            let face = if g.total > 0 {
                "face_happy"
            } else {
                "face_sad"
            };
            pen.image(
                face,
                None,
                x + mood::FACE.0 as f32,
                y + mood::FACE.1 as f32,
                0.1,
            );
        }
        let mut tip = Tip::text(cap, cx.ru(&format!("happiness;parenttxt{}_desc", g.key)));
        // Q5b/Q23d: династия (типы 20/21) и Сила (90) — в списке державы, не провинции
        if matches!(g.key, "06" | "07") {
            tip.lines.push(Line::Plain(
                "Фактор всей державы: одинаков во всех её провинциях.".into(),
                Ink::Dim,
            ));
        }
        for it in &g.items {
            tip.lines.push(Line::Plain(
                format!("{} {}", it.label, fmt(it.value)),
                if it.value > 0 { Ink::Good } else { Ink::Bad },
            ));
        }
        pen.hot(
            IRect::new(list.x, y as i32, 240, mood::ROW_H),
            None,
            Some(tip),
        );
        y += mood::ROW_H as f32;
        for it in &g.items {
            if y + 15.0 > bottom {
                break;
            }
            pen.image("small_bullet", None, x + 50.0, y + 4.0, 0.1);
            pen.say(
                it.label.clone(),
                "arial_10",
                LIGHT,
                x + 62.0,
                y,
                104.0,
                Align::Left,
            );
            pen.say(
                fmt(it.value),
                "arial_10",
                value_color(it.value),
                x + mood::QTY.0 as f32,
                y,
                mood::QTY.1 as f32,
                Align::Center,
            );
            let desc = it.desc.as_deref().map(|k| cx.ru(k)).unwrap_or_default();
            pen.hot(
                IRect::new(list.x + 46, y as i32, 194, 15),
                None,
                Some(Tip::text(it.label.clone(), desc)),
            );
            y += 15.0;
        }
    }
    // итог
    let h = &p.happiness;
    let segs = vec![
        Seg::Text("Довольны ".into(), Ink::Text),
        Seg::Text(format!("{}", h.happy_pct()), Ink::Good),
        Seg::Text(" · недовольны ".into(), Ink::Text),
        Seg::Text(format!("{}", h.unhappy_pct()), Ink::Bad),
        Seg::Text(format!(" · итог {}", fmt(h.total())), Ink::Text),
    ];
    let mut segs = segs;
    match p.unrest.state {
        DisorderState::Riot => segs.push(Seg::Text(" · беспорядки!".into(), Ink::Bad)),
        DisorderState::Promised => segs.push(Seg::Text(" · дано слово".into(), Ink::Text)),
        DisorderState::Calm => {}
    }
    pen.rich(&segs, "arial_10", 14.0, 436.0);
    draw_disorder_remedies(pen, cx, 456);
    // индикаторы внизу фона: бунтарь и лоялисты
    let (rebel_key, loyal_key) = (
        "ui_help;happiness_local_disabled",
        if p.mood.loyalists_ms > 0 {
            "ui_help;happiness_loyalists"
        } else {
            "ui_help;happiness_loyalists_disabled"
        },
    );
    pen.hot(
        IRect::new(26, 490, 92, 58),
        None,
        Some(Tip::text(
            cx.ru("ui_help;happiness_local"),
            cx.ru(rebel_key),
        )),
    );
    pen.hot(
        IRect::new(140, 490, 96, 58),
        None,
        Some(Tip::text(
            cx.ru("ui_help;happiness_loyalists"),
            cx.ru(loyal_key),
        )),
    );
}

/// Средства от беспорядков (`castle_disorder_world.in2`: `kill`, `beer`, `promise`; Q5b — ядро
/// `crate::sim::unrest`). Кнопки активны, только пока в городе беспорядки и средство по карману.
fn draw_disorder_remedies(pen: &mut Pen, cx: &Cx, y: i32) {
    let t = cx.t;
    let k = &t.unrest;
    let u = cx.p.unrest;
    let now = cx.w.tick_time_ms();
    let secs = |ms: u64| ms.div_ceil(1000);
    let state = match u.state {
        DisorderState::Calm => Line::Plain(
            format!(
                "В городе спокойно. Беспорядки начинаются, когда настроение опускается до {} \
                 (CapMin; флаг DISORDER_TRIGGER — в 1.05 их включала только консоль).",
                k.cap_min
            ),
            Ink::Dim,
        ),
        DisorderState::Riot => {
            let el = now.saturating_sub(u.since_ms);
            Line::Plain(
                if u.independence_raised {
                    format!(
                        "В городе беспорядки {} с: провинция грозит отложиться.",
                        secs(el)
                    )
                } else {
                    format!(
                        "В городе беспорядки {} с; через {} с провинция пригрозит отложиться \
                         и поднимутся бунтовщики. Налог город не платит.",
                        secs(el),
                        secs(k.raise_ind_time.saturating_sub(el))
                    )
                },
                Ink::Bad,
            )
        }
        DisorderState::Promised => Line::Plain(
            format!(
                "Король дал слово: беспорядки отложены ещё на {} с.",
                secs(
                    k.promise_standby
                        .saturating_sub(now.saturating_sub(u.since_ms))
                )
            ),
            Ink::Text,
        ),
    };
    let mood = |(a, b, d): (i64, i64, u64)| {
        Line::Plain(
            if cx.w.config.unrest.remedy_mood {
                format!(
                    "Настроение {a:+}, к {b} за {} с (ключи TD* из hconst; флаг DISORDER_REMEDY_MOOD).",
                    d / 1000
                )
            } else {
                "Настроение не меняется (как в 1.05).".into()
            },
            Ink::Text,
        )
    };
    let people = cx.p.town.population() * k.kill_pct / 100;
    let beer_where = if cx.w.config.unrest.beer_accepts_upgrade {
        "таверна или гостиница"
    } else {
        "таверна"
    };
    let rows: [(&str, &str, Remedy, Vec<Line>); 3] = [
        (
            "Казнить",
            "Казнить недовольных",
            Remedy::KillUnhappy,
            vec![
                Line::Plain(
                    format!(
                        "Цена: {} очко Силы державы (KPDKillUnhappy).",
                        crate::sim::power::KpLoss::KillUnhappy.amount(t)
                    ),
                    Ink::Text,
                ),
                Line::Plain(
                    format!(
                        "Гибнет {}% жителей (TDKUPercentage; сейчас {people}), беспорядки снимаются.",
                        k.kill_pct
                    ),
                    Ink::Text,
                ),
                mood(k.kill_mood),
            ],
        ),
        (
            "Пиво",
            "Выкатить пиво",
            Remedy::Beer,
            vec![
                Line::Rich(vec![
                    Seg::Text(format!("Цена: {}", k.beer_gold), Ink::Text),
                    Seg::Sym(Sym::Gold),
                    Seg::Text(" (TDBBPrice), беспорядки снимаются.".into(), Ink::Text),
                ]),
                Line::Plain(
                    format!("Нужна {beer_where} (постройка № 0x1f в KoH.exe — таверна).",),
                    Ink::Text,
                ),
                mood(k.beer_mood),
            ],
        ),
        (
            "Слово",
            "Дать честное слово",
            Remedy::HonestWord,
            vec![
                Line::Rich(vec![
                    Seg::Text(format!("Цена: {}", k.word_price), Ink::Text),
                    Seg::Sym(Sym::Gold),
                    Seg::Text(
                        " (TDHWPrice «2000m»: в 1.05 — слава державы; флаг HONEST_WORD_PRICE)."
                            .into(),
                        Ink::Text,
                    ),
                ]),
                Line::Plain(
                    format!(
                        "Беспорядки откладываются на {} с (TDHWStandByTime).",
                        k.promise_standby / 1000
                    ),
                    Ink::Text,
                ),
                mood(k.word_mood),
            ],
        ),
    ];
    for (i, (label, head, remedy, mut lines)) in rows.into_iter().enumerate() {
        let check = cx.w.remedy_check(t, cx.pid, remedy);
        lines.push(state.clone());
        if u.state == DisorderState::Riot
            && let Err(e) = &check
        {
            lines.push(Line::Plain(model::action_error_ru(e), Ink::Bad));
        }
        let tip = Tip {
            icon: None,
            title: vec![Seg::Text(head.into(), Ink::Title)],
            lines,
        };
        pen.button(
            label,
            IRect::new(14 + i as i32 * 76, y, 72, 20),
            cx.own && check.is_ok(),
            Some(Act::Remedy(remedy)),
            tip,
        );
    }
}

// ---------------------------------------------------------------------------------------------
// Наведение: подсветки и подсказка
// ---------------------------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn town_hover(
    mut commands: Commands,
    pointer: Res<UiPointer>,
    open: Res<OpenWindows>,
    hots: Query<(Entity, &Hot)>,
    mut looks: Query<(&HoverLook, &mut Sprite, &mut Visibility), Without<TipRoot>>,
    tip_root: Single<(Entity, &mut Visibility), With<TipRoot>>,
    fonts: Option<Res<Fonts>>,
    art: Res<TownArt>,
    mut last: Local<Option<Entity>>,
) {
    let v = pointer.at(Place::TopLeft).filter(|_| open.is_open(WinKind::Town));
    // верхняя область под курсором закрывает подсветки ниже (попап над колонкой)
    let top = v.and_then(|v| hovered(hots.iter(), v));
    let top_layer = top.map(|(_, h)| h.layer);
    for (l, mut sprite, mut vis) in &mut looks {
        let over = v.is_some_and(|v| l.rect.contains(v.x, v.y))
            && top_layer.is_none_or(|tl| tl <= l.layer);
        let want = if over { l.hover } else { l.normal };
        match want {
            Some(r) => {
                if sprite.rect != Some(r) {
                    sprite.rect = Some(r);
                }
                vis.set_if_neq(Visibility::Inherited);
            }
            None => {
                vis.set_if_neq(Visibility::Hidden);
            }
        }
    }
    let (tip_e, mut tip_vis) = tip_root.into_inner();
    let target = top.filter(|(_, h)| h.tip.is_some()).map(|(e, _)| e);
    if target == *last {
        return;
    }
    *last = target;
    commands.entity(tip_e).despawn_children();
    let (Some(e), Some(fonts)) = (target, fonts) else {
        tip_vis.set_if_neq(Visibility::Hidden);
        return;
    };
    let Some(tip) = hots.get(e).ok().and_then(|(_, h)| h.tip.as_ref()) else {
        tip_vis.set_if_neq(Visibility::Hidden);
        return;
    };
    let mut pen = Pen {
        c: &mut commands,
        root: tip_e,
        art: &art,
        fonts: &fonts,
        o: (0, 0),
        z: 0.0,
        layer: 0,
    };
    draw_tip(&mut pen, tip);
    tip_vis.set_if_neq(Visibility::Inherited);
}

const TIP_TITLE_FONT: &str = "tooltips";
const TIP_BODY_FONT: &str = "roll_descr";

fn draw_tip(pen: &mut Pen, tip: &Tip) {
    let fonts = pen.fonts;
    let (tx, icon_h) = match tip.icon {
        Some(TipIcon::Building(..)) => (80.0, 52.0),
        Some(TipIcon::Feature(_)) => (72.0, 68.0),
        None => (8.0, 0.0),
    };
    let tw = TIP_W - tx - 8.0;
    let th = fonts.height(TIP_TITLE_FONT).max(16.0);
    let bh = fonts.height(TIP_BODY_FONT);
    let line_h = |l: &Line| match l {
        Line::Plain(s, _) => {
            fonts
                .get(TIP_BODY_FONT)
                .map_or(1, |f| f.font.wrap(s, tw).len().max(1)) as f32
                * bh
        }
        Line::Rich(_) => bh.max(17.0),
    };
    let text_h = th + 2.0 + tip.lines.iter().map(line_h).sum::<f32>();
    let h = (text_h + 10.0).max(icon_h);
    let top = (TIP_BOTTOM - h).max(4.0);
    pen.fill(TIP_BACK, TIP_X, top, TIP_W, h, 0.0);
    pen.frame_box(TIP_EDGE, TIP_X, top, TIP_W, h, 0.05);
    match tip.icon {
        Some(TipIcon::Building(b, f)) => pen.building(b, f, TIP_X + 5.0, top + 5.0, 0.1),
        Some(TipIcon::Feature(i)) => pen.frame(
            "features",
            i as f32 * 58.0,
            0.0,
            58.0,
            58.0,
            TIP_X + 6.0,
            top + 5.0,
            0.1,
        ),
        None => {}
    }
    let mut y = top + 5.0;
    pen.rich(&tip.title, TIP_TITLE_FONT, TIP_X + tx, y);
    y += th + 2.0;
    for l in &tip.lines {
        match l {
            Line::Plain(s, ink) => {
                let t = BitmapText::new(s.clone(), TIP_BODY_FONT)
                    .color(ink_color(*ink))
                    .shadow(Color::BLACK)
                    .width(tw);
                pen.text(t, TIP_X + tx, y, 0.3);
            }
            Line::Rich(segs) => {
                pen.rich(segs, TIP_BODY_FONT, TIP_X + tx, y);
            }
        }
        y += line_h(l);
    }
}

/// Сообщение о результате действия: справа от колонки, гаснет через несколько секунд.
fn town_flash(
    mut commands: Commands,
    time: Res<Time>,
    mut flash: ResMut<Flash>,
    fonts: Option<Res<Fonts>>,
    art: Res<TownArt>,
    root: Single<(Entity, &mut Visibility), With<FlashRoot>>,
) {
    let (e, mut vis) = root.into_inner();
    let fresh = flash.is_changed();
    let expired = flash
        .0
        .as_mut()
        .is_some_and(|(_, _, t)| t.tick(time.delta()).is_finished());
    if expired {
        flash.0 = None;
    }
    if !(fresh || expired) {
        return;
    }
    commands.entity(e).despawn_children();
    let (Some((msg, ok, _)), Some(fonts)) = (flash.0.as_ref(), fonts) else {
        vis.set_if_neq(Visibility::Hidden);
        return;
    };
    let mut pen = Pen {
        c: &mut commands,
        root: e,
        art: &art,
        fonts: &fonts,
        o: (0, 0),
        z: 0.0,
        layer: 0,
    };
    let w = fonts.measure("tooltips", msg).min(420.0) + 16.0;
    let h = fonts.height("tooltips") + 10.0;
    let (x, y) = (300.0, 104.0);
    pen.fill(TIP_BACK, x, y, w, h, 0.0);
    pen.frame_box(if *ok { GREEN } else { RED }, x, y, w, h, 0.05);
    pen.say(
        msg.clone(),
        "tooltips",
        if *ok {
            Color::WHITE
        } else {
            ink_color(Ink::Bad)
        },
        x + 8.0,
        y + 5.0,
        w - 16.0,
        Align::Left,
    );
    vis.set_if_neq(Visibility::Inherited);
}
