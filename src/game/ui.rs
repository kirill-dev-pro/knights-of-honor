//! Основа оконной системы: окна по раскладкам `Defs/Screens/**/*.in2` (геометрия, подписи, шрифты),
//! фоны — готовые PNG из `art`-компоновщика; кнопки нижней панели с подсказками; горячие клавиши
//! (F1–F10 по руководству); захват мыши интерфейсом. Наполнение окон — [`super::windows`].

use bevy::image::{ImageLoaderSettings, ImageSampler};
use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy::window::PrimaryWindow;

use super::hud::{HUD_GOLD, HudMask, Z_HUD_TEXT};
use super::load::{GameData, PolitFilter, Session};
use super::map::MapCam;
use super::screen::{At, ScreenFit, cursor_virtual};
use super::text::{Align, BitmapText, Fonts};
use super::windows;
use crate::data::screens::{IRect, WindowLayout};
use crate::view::{Place, virtual_to_world};

pub const Z_WINDOW: f32 = 30.0;
pub const Z_TOOLTIP: f32 = 90.0;

/// Точка доски, которой нет ни в одной панели: курсор сейчас не на этой доске.
const AWAY: Vec2 = Vec2::splat(-10_000.0);

/// Курсор на экране, чья панель под ним и занят ли он интерфейсом (HUD, открытые окна).
#[derive(Resource, Default, Debug)]
pub struct UiPointer {
    /// Точка виртуального экрана — для карты.
    pub screen: Option<Vec2>,
    /// Доска панели под курсором (`None` — под ним карта).
    pub place: Option<Place>,
    pub over_ui: bool,
    /// Прочие занятые интерфейсом места вне окон (вести о боях Q15, `battle_ui.rs`).
    pub blocks: Vec<(Place, IRect)>,
    /// Размер виртуального экрана.
    size: Vec2,
}

impl UiPointer {
    /// Курсор в координатах доски 1024×768 места `p`: точка вне панелей, если он на другой доске;
    /// `None` — курсор вне окна.
    pub fn at(&self, p: Place) -> Option<Vec2> {
        self.screen.map(|_| {
            if self.place == Some(p) {
                self.raw(p).unwrap_or(AWAY)
            } else {
                AWAY
            }
        })
    }

    /// То же без оглядки на то, чья панель под курсором (протяжка за край, поиск панели).
    pub fn raw(&self, p: Place) -> Option<Vec2> {
        self.screen.map(|v| v - p.origin(self.size))
    }

    /// Курсор над прямоугольником доски `p`, если его не занял кто-то другой.
    pub fn over(&self, p: Place, r: IRect) -> bool {
        self.raw(p).is_some_and(|v| r.contains(v.x, v.y))
    }

    /// Курсор над окном `w`.
    pub fn on(&self, w: &UiWindow) -> bool {
        self.at(w.kind.place())
            .is_some_and(|v| w.rect.contains(v.x, v.y))
    }

    /// Курсор принадлежит панели на доске `p`.
    pub fn claim(&mut self, p: Place) {
        self.place = Some(p);
        self.over_ui = true;
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum WinKind {
    /// Панель провинции (клик по карте).
    Province,
    /// F6 «Казна державы» (заглушка под экономику).
    Economy,
    /// F8 «Обзор провинций».
    Overview,
    /// F5 «Правящая династия».
    Dynasty,
    /// F7 «Преимущества державы».
    Advantages,
    /// F9 «Ранжировка держав».
    Ranking,
    /// F1 «Королевская библиотека» (пока — список клавиш).
    Library,
    /// Esc.
    Menu,
    /// B / клик по своему городу: окно города (Q6, `town/`).
    Town,
    /// Выпадающее меню двора под местами рыцарей (`noble_menu.rs`).
    Court,
    /// Num7: легенда политического вида.
    Legend,
    /// Num4: легенда фильтра «Религии».
    LegendReligion,
    /// D: аудиенция (Q11, `diplomacy.rs`).
    Diplomacy,
    /// Shift+F7: слухи (Q11, `diplomacy.rs`).
    /// Свиток предложения державы (`audience.rs`).
    Offer,
    /// Панель выбранной армии внизу экрана (`army_ui.rs`).
    Army,
    /// Диалоги панели города: наём, осадные машины, ввоз (`castle.rs`).
    Recruit,
    /// Y / начало выборов: выборы императора (Q19, `elections.rs`).
    Election,
    /// C: церковь — вера державы, провинции, папа/патриарх, джихад (Q12, `religion.rs`).
    Religion,
    /// Панель идущего боя (Q15, `battle_ui.rs`).
    Battle,
    /// Табличка исхода боя (Q15, `battle_ui.rs`).
    BattleResult,
    /// Свиток «Assault» / «I'll Lead» (Q16, `battle_view.rs`).
    Lead,
    /// Панель чужой провинции и державы внизу экрана (`foreign.rs`).
    Foreign,
    /// Свиток этой панели: экономика, слухи, дипломатический статус.
    ForeignScroll,
    /// Панель своего города внизу экрана (`castle.rs`).
    Castle,
    /// Деревня, ферма, гавань, монастырь внизу экрана (`zones_ui.rs`).
    Zone,
    /// Лагерь наёмников и наём в нём (`army_ui.rs`).
    Camp,
    Hire,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slot {
    Left,
    Right,
    /// Нижние панели (город, армия, чужая земля, лагерь) сменяют друг друга.
    Bottom,
    Center,
    /// Поверх всего, никого не вытесняет (бой Q15); закрывают центральные диалоги.
    Free,
}

impl WinKind {
    pub const ALL: [WinKind; 27] = [
        WinKind::Province,
        WinKind::Economy,
        WinKind::Overview,
        WinKind::Dynasty,
        WinKind::Advantages,
        WinKind::Ranking,
        WinKind::Library,
        WinKind::Menu,
        WinKind::Town,
        WinKind::Court,
        WinKind::Legend,
        WinKind::LegendReligion,
        WinKind::Diplomacy,
        WinKind::Offer,
        WinKind::Army,
        WinKind::Recruit,
        WinKind::Election,
        WinKind::Religion,
        WinKind::Battle,
        WinKind::BattleResult,
        WinKind::Lead,
        WinKind::Foreign,
        WinKind::ForeignScroll,
        WinKind::Castle,
        WinKind::Zone,
        WinKind::Camp,
        WinKind::Hire,
    ];

    /// Ключ фона `ui/windows/<key>.png` и раскладки `ui/screens/<key>.in2`.
    pub fn asset(self) -> &'static str {
        match self {
            WinKind::Province => "province",
            WinKind::Economy | WinKind::Overview => "kingdom_info",
            WinKind::Dynasty => "royal_family",
            WinKind::Advantages => "advantages",
            WinKind::Ranking => "ranking",
            WinKind::Library
            | WinKind::Court
            | WinKind::Diplomacy
            | WinKind::Offer
            | WinKind::Election
            | WinKind::Religion => "court",
            WinKind::Menu => "menu",
            WinKind::Town => "buildings",
            WinKind::Legend => "legend",
            WinKind::LegendReligion => "legend_religion",
            WinKind::Army
            | WinKind::Recruit
            | WinKind::Battle
            | WinKind::BattleResult
            | WinKind::Lead
            | WinKind::Foreign
            | WinKind::ForeignScroll
            | WinKind::Castle
            | WinKind::Zone
            | WinKind::Camp
            | WinKind::Hire => "army",
        }
    }

    /// Прямоугольник окна на экране: из раскладки; панель провинции — справа под верхней панелью.
    pub fn rect(self, layout: &WindowLayout) -> IRect {
        match self {
            WinKind::Province => {
                IRect::new(1024 - layout.rect.w - 6, 82, layout.rect.w, layout.rect.h)
            }
            _ => layout.rect,
        }
    }

    /// Место окна на экране больше 1024×768.
    pub fn place(self) -> Place {
        match self {
            WinKind::Province => Place::TopRight,
            WinKind::Town => Place::TopLeft,
            WinKind::Legend | WinKind::LegendReligion => Place::BottomRight,
            WinKind::Court => Place::Top,
            WinKind::Castle
            | WinKind::Zone
            | WinKind::Army
            | WinKind::Foreign
            | WinKind::ForeignScroll
            | WinKind::Camp
            | WinKind::Recruit
            | WinKind::Hire => Place::BottomLeft,
            _ => Place::Center,
        }
    }

    pub fn slot(self) -> Slot {
        match self {
            WinKind::Province | WinKind::Legend | WinKind::LegendReligion => Slot::Right,
            WinKind::Town => Slot::Left,
            WinKind::Castle
            | WinKind::Zone
            | WinKind::Army
            | WinKind::Foreign
            | WinKind::Camp => Slot::Bottom,
            WinKind::Recruit
            | WinKind::Diplomacy
            | WinKind::Offer
            | WinKind::Court
            | WinKind::Hire
            | WinKind::Battle
            | WinKind::BattleResult
            | WinKind::Lead
            | WinKind::ForeignScroll => Slot::Free,
            _ => Slot::Center,
        }
    }

    /// Подпись `title` из .in2 заменяется своей (у окон, собранных на чужом фоне).
    pub fn own_title(self) -> bool {
        matches!(self, WinKind::Province | WinKind::Overview)
    }
}

/// Открытые окна; последнее — верхнее. Центральные диалоги взаимоисключающие и закрывают боковые
/// панели; боковые (провинция, легенда, город) вытесняют только соседа по своему месту.
#[derive(Resource, Default, Debug)]
pub struct OpenWindows(pub Vec<WinKind>);

impl OpenWindows {
    pub fn is_open(&self, k: WinKind) -> bool {
        self.0.contains(&k)
    }

    pub fn open(&mut self, k: WinKind) {
        if self.0.last() == Some(&k) {
            return;
        }
        let slot = k.slot();
        // свободные окна (бой) никого не вытесняют и вытесняются только центральными диалогами
        self.0.retain(|&o| {
            o != k
                && (slot == Slot::Free
                    || o.slot() == Slot::Free && slot != Slot::Center
                    || o.slot() != slot && !(slot == Slot::Center || o.slot() == Slot::Center))
        });
        self.0.push(k);
    }

    /// Открыт центральный диалог (он вытесняет свободные окна боя — свиток, панель).
    pub fn center_open(&self) -> bool {
        self.0.iter().any(|k| k.slot() == Slot::Center)
    }

    pub fn close(&mut self, k: WinKind) {
        if self.is_open(k) {
            self.0.retain(|&o| o != k);
        }
    }

    pub fn toggle(&mut self, k: WinKind) {
        if self.is_open(k) {
            self.close(k);
        } else {
            self.open(k);
        }
    }
}

#[derive(Component)]
pub struct UiWindow {
    pub kind: WinKind,
    pub rect: IRect,
    /// Кнопка закрытия (в координатах экрана), если есть.
    pub close: Option<IRect>,
}

/// Контейнер динамического содержимого окна (пересобирается при открытии/смене выбора).
#[derive(Component)]
pub struct WindowContent(pub WinKind);

/// Кнопка нижней панели (`main_world.in2`).
#[derive(Component)]
pub struct HudButton {
    pub name: String,
    pub rect: IRect,
    pub tooltip: String,
}

#[derive(Component)]
pub struct Tooltip;

#[derive(Component)]
pub struct TooltipBack;

/// Название вида на верхней панели (`top_toolbar.in2 [view_title]`).
#[derive(Component)]
pub struct ViewTitle;

fn hotkey(name: &str) -> &'static str {
    match name {
        "menu" => "Esc",
        "help" => "F1",
        "dynasty" => "F5",
        "economy" => "F6",
        "advantages" => "F7",
        "realms" => "F8",
        "ranking" => "F9",
        "polit_map" => "F10",
        _ => "",
    }
}

fn button_action(name: &str) -> Option<WinKind> {
    Some(match name {
        "menu" => WinKind::Menu,
        "help" => WinKind::Library,
        "dynasty" => WinKind::Dynasty,
        "economy" => WinKind::Economy,
        "advantages" => WinKind::Advantages,
        "realms" => WinKind::Overview,
        "ranking" => WinKind::Ranking,
        _ => return None,
    })
}

fn rgba(c: Option<[u8; 4]>, default: Color) -> Color {
    c.map_or(default, |[r, g, b, a]| Color::srgba_u8(r, g, b, a))
}

/// Подписи из .in2 (ссылки на строки → RU) в прямоугольниках контролов. Возвращает сущности.
#[allow(clippy::too_many_arguments)]
pub fn spawn_layout_labels(
    commands: &mut Commands,
    parent: Entity,
    layout: &WindowLayout,
    data: &GameData,
    fonts: &Fonts,
    default_color: Color,
    skip: &[&str],
    align: Align,
) {
    for c in layout.labels() {
        if skip.iter().any(|s| c.name.eq_ignore_ascii_case(s)) {
            continue;
        }
        let Some(reference) = &c.text else { continue };
        let text = data.ru(reference);
        let font = c
            .font
            .clone()
            .or(layout.font.clone())
            .unwrap_or("toolbar".into());
        let color = rgba(c.text_color, default_color);
        let r = c.rect;
        let lines = fonts
            .get(&font)
            .map_or(1, |f| f.font.wrap(&text, r.w as f32).len()) as f32;
        let h = fonts.height(&font);
        let y = (r.y as f32 + ((r.h as f32 - h * lines) / 2.0).max(0.0)).round();
        let mut t = BitmapText::new(text, &font)
            .color(color)
            .align(align)
            .width(r.w as f32);
        if let Some(s) = c.shadow_color.filter(|_| c.style.contains("BL_DRAWSHADOW")) {
            t = t.shadow(rgba(Some(s), Color::BLACK));
        } else if c.style.contains("BL_DRAWSHADOW") {
            t = t.shadow(Color::srgba(0.0, 0.0, 0.0, 0.8));
        }
        commands.spawn((ChildOf(parent), t, Transform::from_xyz(r.x as f32, -y, 0.3)));
    }
}

/// Окна, кнопки, подписи панелей — когда данные загружены.
pub fn spawn_ui(
    mut commands: Commands,
    data: Res<GameData>,
    fonts: Res<Fonts>,
    assets: Res<AssetServer>,
) {
    let nearest = |path: String| -> Handle<Image> {
        assets
            .load_builder()
            .with_settings(|s: &mut ImageLoaderSettings| s.sampler = ImageSampler::nearest())
            .load(path)
    };
    // окна (двор рисует `court::CourtPlugin` — свой фон и `UiWindow`)
    for (i, kind) in WinKind::ALL.into_iter().enumerate() {
        // свои фоны и `UiWindow`: двор — `court.rs`, аудиенция и предложения — `audience.rs`,
        // армия и найм — `army_ui.rs`, выборы — `elections.rs`, церковь — `religion.rs`,
        // бой и табличка — `battle_ui.rs`
        if matches!(
            kind,
            WinKind::Court
                | WinKind::Diplomacy
                | WinKind::Offer
                | WinKind::Army
                | WinKind::Recruit
                | WinKind::Election
                | WinKind::Religion
                | WinKind::Battle
                | WinKind::BattleResult
                | WinKind::Lead
                | WinKind::Foreign
                | WinKind::ForeignScroll
                | WinKind::Castle
                | WinKind::Camp
                | WinKind::Hire
        ) {
            continue;
        }
        let Some(layout) = data.layout(kind.asset()) else {
            warn!("нет раскладки окна {}", kind.asset());
            continue;
        };
        let rect = kind.rect(layout);
        let close = layout.close_button().map(|c| c.rect.offset(rect.x, rect.y));
        let z = Z_WINDOW + i as f32 * 2.0;
        let root = commands
            .spawn((
                UiWindow { kind, rect, close },
                Transform::from_translation(
                    virtual_to_world(Vec2::new(rect.x as f32, rect.y as f32)).extend(z),
                ),
                Visibility::Hidden,
            ))
            .id();
        commands.spawn((
            ChildOf(root),
            Sprite::from_image(nearest(format!("ui/windows/{}.png", kind.asset()))),
            Anchor::TOP_LEFT,
            Transform::from_xyz(0.0, 0.0, 0.0),
        ));
        let mut skip = vec![];
        if kind.own_title() {
            skip.push("title");
        }
        if kind == WinKind::Library {
            skip.push("goto"); // «Где?» свитка сообщения — к двору и библиотеке не относится
        }
        let align = if matches!(kind, WinKind::Legend | WinKind::LegendReligion) {
            Align::Left
        } else {
            Align::Center
        };
        let default_color = match kind {
            WinKind::Dynasty | WinKind::Menu | WinKind::Legend | WinKind::LegendReligion => {
                Color::srgb_u8(230, 220, 190)
            }
            _ => Color::BLACK,
        };
        spawn_layout_labels(
            &mut commands,
            root,
            layout,
            &data,
            &fonts,
            default_color,
            &skip,
            align,
        );
        commands.spawn((
            ChildOf(root),
            WindowContent(kind),
            Transform::from_xyz(0.0, 0.0, 0.5),
            Visibility::Inherited,
        ));
    }

    // кнопки нижней панели: подсветка R-кадром полосы N/R/S, подсказка
    if let Some(main) = data.layout("main_world") {
        for c in main.controls.iter().filter(|c| c.tooltip.is_some()) {
            let rect = c.rect.offset(main.rect.x, main.rect.y);
            let key = hotkey(&c.name);
            let mut tooltip = data.ru(c.tooltip.as_deref().unwrap_or_default());
            if !key.is_empty() {
                tooltip = format!("{tooltip} ({key})");
            }
            commands.spawn((
                At(Place::BottomLeft),
                HudButton {
                    name: c.name.clone(),
                    rect,
                    tooltip,
                },
                Sprite {
                    image: nearest(format!("ui/buttons/{}.png", c.name)),
                    rect: Some(Rect::new(0.0, 0.0, rect.w as f32, rect.h as f32)),
                    ..default()
                },
                Anchor::TOP_LEFT,
                Transform::from_translation(
                    virtual_to_world(Vec2::new(rect.x as f32, rect.y as f32))
                        .extend(Z_HUD_TEXT - 1.0),
                ),
                Visibility::Hidden,
            ));
        }
    }
    // подписи верхней панели («Сила державы», «Сокровищница») и название вида
    if let Some(top) = data.layout("top_toolbar") {
        let mut root = |p: Place| {
            commands
                .spawn((
                    At(p),
                    Transform::from_translation(virtual_to_world(Vec2::ZERO).extend(Z_HUD_TEXT)),
                    Visibility::Inherited,
                ))
                .id()
        };
        let (left, mid, right) = (root(Place::TopLeft), root(Place::Top), root(Place::TopRight));
        for (parent, skip) in [
            (left, ["txt_resources", "view_title"]),
            (right, ["txt_power", "view_title"]),
        ] {
            spawn_layout_labels(
                &mut commands,
                parent,
                top,
                &data,
                &fonts,
                HUD_GOLD,
                &skip,
                Align::Center,
            );
        }
        let root = mid;
        if let Some(v) = top.control("view_title") {
            commands.spawn((
                ChildOf(root),
                ViewTitle,
                BitmapText::new("", "notices")
                    .color(Color::BLACK)
                    .shadow(Color::srgba(253.0 / 255.0, 233.0 / 255.0, 150.0 / 255.0, 60.0 / 255.0))
                    .align(Align::Center)
                    .width(v.rect.w as f32),
                Transform::from_xyz(v.rect.x as f32, -(v.rect.y as f32 + 1.0), 0.3),
            ));
        }
    }
    // подсказка
    let tip = commands
        .spawn((
            Tooltip,
            At(Place::BottomLeft),
            Transform::from_xyz(0.0, 0.0, Z_TOOLTIP),
            Visibility::Hidden,
        ))
        .id();
    commands.spawn((
        ChildOf(tip),
        TooltipBack,
        Sprite::from_color(Color::srgba(0.08, 0.07, 0.05, 0.9), Vec2::ONE),
        Anchor::TOP_LEFT,
        Transform::from_xyz(-4.0, 3.0, 0.0),
    ));
    commands.spawn((
        ChildOf(tip),
        BitmapText::new("", "knights_kingdom")
            .color(HUD_GOLD)
            .shadow(Color::BLACK),
        Transform::from_xyz(0.0, 0.0, 0.1),
    ));
}

/// Курсор и признак «над интерфейсом» — первым делом в кадре. Верхнее окно важнее рамы под ним.
pub fn update_pointer(
    window: Single<&Window, With<PrimaryWindow>>,
    fit: Res<ScreenFit>,
    mask: Option<Res<HudMask>>,
    open: Res<OpenWindows>,
    wins: Query<&UiWindow>,
    scene: Option<Res<super::battle_view::Scene>>,
    mut pointer: ResMut<UiPointer>,
) {
    pointer.screen = cursor_virtual(&window, &fit);
    pointer.size = fit.0.screen;
    pointer.place = None;
    pointer.over_ui = false;
    let Some(v) = pointer.screen else { return };
    let window = open.0.iter().rev().find_map(|&k| {
        wins.iter()
            .any(|w| w.kind == k && pointer.over(k.place(), w.rect))
            .then_some(k.place())
    });
    // боевая сцена — весь экран (Q16)
    let battle = scene
        .is_some_and(|s| s.battle.is_some())
        .then_some(Place::Center);
    let block = || {
        pointer
            .blocks
            .iter()
            .find(|(p, r)| pointer.over(*p, *r))
            .map(|(p, _)| *p)
    };
    let hud = || mask.as_ref().and_then(|m| m.place_at(v, fit.0.screen));
    match window.or(battle).or_else(block) {
        Some(p) => pointer.claim(p),
        None => {
            if let Some(p) = hud() {
                pointer.place = p;
                pointer.over_ui = true;
            }
        }
    }
}

/// Окна встают на доски своих мест.
pub fn place_windows(mut commands: Commands, wins: Query<(Entity, &UiWindow), Added<UiWindow>>) {
    for (e, w) in &wins {
        commands.entity(e).insert(At(w.kind.place()));
    }
}

/// Клики по интерфейсу: закрытие окон, кнопки панели, двор на верхней панели.
#[allow(clippy::too_many_arguments)]
pub fn ui_clicks(
    pointer: Res<UiPointer>,
    buttons: Res<ButtonInput<MouseButton>>,
    wins: Query<&UiWindow>,
    hud_buttons: Query<&HudButton>,
    data: Option<Res<GameData>>,
    session: Option<ResMut<Session>>,
    scene: Option<Res<super::battle_view::Scene>>,
    mut open: ResMut<OpenWindows>,
) {
    if !buttons.just_pressed(MouseButton::Left) {
        return;
    }
    if pointer.screen.is_none() {
        return;
    }
    // верхнее открытое окно под курсором
    let top = open
        .0
        .iter()
        .rev()
        .copied()
        .find_map(|k| wins.iter().find(|w| w.kind == k && pointer.on(w)));
    if let Some(w) = top {
        let v = pointer.at(w.kind.place()).unwrap_or(AWAY);
        let on_close = w.close.is_some_and(|c| c.contains(v.x, v.y));
        let back = w.kind == WinKind::Menu
            && data
                .as_ref()
                .and_then(|d| d.layout("menu"))
                .and_then(|l| l.control("back"))
                .is_some_and(|b| b.rect.offset(w.rect.x, w.rect.y).contains(v.x, v.y));
        // свиток без кнопки закрытия закрывается щелчком
        let scroll = w.kind == WinKind::Library;
        if on_close || back || scroll {
            open.close(w.kind);
        }
        return;
    }
    // кнопки нижней панели под боевой сценой не кликаются (Q16)
    if scene.is_none_or(|s| s.battle.is_none())
        && let Some(v) = pointer.at(Place::BottomLeft)
        && let Some(b) = hud_buttons.iter().find(|b| b.rect.contains(v.x, v.y))
    {
        if b.name == "polit_map" {
            if let Some(mut s) = session {
                s.political = !s.political;
            }
        } else if let Some(k) = button_action(&b.name) {
            open.toggle(k);
        }
    }
    // места двора на верхней панели — `court::court_input`
}

/// Горячие клавиши стратегического/политического вида (руководство, раздел Controls).
pub fn hotkeys(
    keys: Res<ButtonInput<KeyCode>>,
    data: Option<Res<GameData>>,
    pm: Option<Res<super::load::Politmap>>,
    session: Option<ResMut<Session>>,
    scene: Option<Res<super::battle_view::Scene>>,
    mut open: ResMut<OpenWindows>,
    mut cam: ResMut<MapCam>,
) {
    let (Some(data), Some(pm), Some(mut session)) = (data, pm, session) else {
        return;
    };
    // боевой вид глушит глобальные хоткеи: F5…F9 там фильтры (Q16)
    if scene.is_some_and(|s| s.battle.is_some()) {
        return;
    }
    // Shift+F7 — слухи (Q11, `diplomacy.rs`), F7 без Shift — преимущества
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    for (key, kind) in [
        (KeyCode::F1, WinKind::Library),
        (KeyCode::F5, WinKind::Dynasty),
        (KeyCode::F6, WinKind::Economy),
        (KeyCode::F7, WinKind::Advantages),
        (KeyCode::F8, WinKind::Overview),
        (KeyCode::F9, WinKind::Ranking),
    ] {
        if keys.just_pressed(key) && !(shift && key == KeyCode::F7) {
            open.toggle(kind);
        }
    }
    // фильтры политического вида: цифровой блок повторяет сетку кнопок politmapbtnswnd.in2;
    // нажатие включает политический вид, повторное — у фильтра с легендой — прячет легенду
    for (key, filter) in [
        (KeyCode::Numpad7, PolitFilter::Vassals),
        (KeyCode::Numpad8, PolitFilter::Relation),
        (KeyCode::Numpad9, PolitFilter::Stance),
        (KeyCode::Numpad4, PolitFilter::Religion),
        (KeyCode::Numpad5, PolitFilter::RevoltRisk),
        (KeyCode::Numpad6, PolitFilter::Assets),
        (KeyCode::Numpad1, PolitFilter::Units),
        (KeyCode::Numpad2, PolitFilter::Buildings),
    ] {
        if !keys.just_pressed(key) {
            continue;
        }
        let legend = match filter {
            PolitFilter::Vassals => Some(WinKind::Legend),
            PolitFilter::Religion => Some(WinKind::LegendReligion),
            _ => None,
        };
        let same = session.political && session.filter == filter;
        session.political = true;
        session.filter = filter;
        match legend {
            Some(l) if same => open.toggle(l),
            Some(l) => open.open(l),
            None => {
                open.close(WinKind::Legend);
                open.close(WinKind::LegendReligion);
            }
        }
    }
    if keys.just_pressed(KeyCode::Escape) {
        match open.0.last().copied() {
            Some(k) => open.close(k),
            None => open.open(WinKind::Menu),
        }
        bevy::prelude::info!("ui: esc → stack={:?}", open.0);
    }
    if keys.any_just_pressed([KeyCode::F10, KeyCode::Numpad3]) {
        session.political = !session.political;
    }
    if keys.just_pressed(KeyCode::KeyG) {
        session.fog = !session.fog;
    }
    // Shift+B — отладочный бой Q15 (`battle_ui.rs`)
    if keys.just_pressed(KeyCode::KeyM) {
        let size = cam.0.map_size;
        cam.0.zoom = cam.0.min_zoom;
        cam.0.center_on(size / 2.0);
    }
    // Пробел: своё государство — выбрать столицу и показать её
    if keys.just_pressed(KeyCode::Space)
        && let Some(cap) = session
            .player
            .and_then(|p| session.setup(&data.world).kingdoms[p].capital)
        && let Some(p) = data.world.province(cap)
    {
        session.selected = Some(cap);
        open.open(WinKind::Castle);
        cam.0
            .center_on(super::map::province_point(p, session.political, &pm));
    }
}

/// Наибольшая ширина строки подсказки, px.
const TIP_MAX_W: f32 = 420.0;

/// Подсветка кнопок панели (R — наведение, S — окно открыто) и подсказка над кнопкой.
#[allow(clippy::too_many_arguments)]
pub fn hud_buttons_hover(
    pointer: Res<UiPointer>,
    open: Res<OpenWindows>,
    session: Option<Res<Session>>,
    fonts: Option<Res<Fonts>>,
    scene: Option<Res<super::battle_view::Scene>>,
    mut buttons: Query<(&HudButton, &mut Sprite, &mut Visibility), Without<Tooltip>>,
    mut tip: Single<(&mut Transform, &mut Visibility, &Children, &mut At), With<Tooltip>>,
    mut tip_text: Query<&mut BitmapText>,
    mut tip_back: Query<&mut Sprite, (With<TooltipBack>, Without<HudButton>)>,
    wins: Query<&UiWindow>,
    hot: Option<Res<super::tablets::HudHotspots>>,
) {
    // кнопка под открытым окном (панель армии лежит поверх нижней панели) не подсвечивается;
    // под боевой сценой кнопки скрыты (Q16)
    let v = pointer
        .at(Place::BottomLeft)
        .filter(|_| scene.is_none_or(|s| s.battle.is_none()))
        .filter(|_| !wins.iter().any(|w| open.is_open(w.kind) && pointer.on(w)));
    let mut hovered: Option<(String, IRect)> = None;
    for (b, mut sprite, mut vis) in &mut buttons {
        let over = v.is_some_and(|v| b.rect.contains(v.x, v.y));
        let active = button_action(&b.name).is_some_and(|k| open.is_open(k))
            || (b.name == "polit_map" && session.as_ref().is_some_and(|s| s.political));
        let frame = if over {
            1.0
        } else if active {
            2.0
        } else {
            -1.0
        };
        let new_vis = if frame < 0.0 {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        vis.set_if_neq(new_vis);
        if frame >= 0.0 {
            let w = b.rect.w as f32;
            let r = Some(Rect::new(
                frame * w,
                0.0,
                (frame + 1.0) * w,
                b.rect.h as f32,
            ));
            if sprite.rect != r {
                sprite.rect = r;
            }
        }
        if over {
            hovered = Some((b.tooltip.clone(), b.rect));
        }
    }
    // таблички верхней панели и кнопки миникарты (Q25, `tablets.rs`)
    if hovered.is_none() {
        hovered = hot.and_then(|h| h.tip.clone());
    }
    let (t, vis, children, at) = &mut *tip;
    // подсказка — на доске того места, над которым курсор
    if hovered.is_some()
        && let Some(p) = pointer.place
    {
        at.set_if_neq(At(p));
    }
    match hovered {
        Some((text, rect)) => {
            // длинные подсказки (описания `ui_help`) — в несколько строк до 420 px
            let text = fonts.as_ref().map_or(text.clone(), |f| {
                f.get("knights_kingdom")
                    .map_or(text.clone(), |lf| lf.font.wrap(&text, TIP_MAX_W).join("\n"))
            });
            let width = fonts.as_ref().map_or(100.0, |f| {
                text.lines()
                    .map(|l| f.measure("knights_kingdom", l))
                    .fold(0.0, f32::max)
            });
            let lines = text.lines().count().max(1) as f32;
            let height = fonts.as_ref().map_or(16.0, |f| f.height("knights_kingdom")) * lines;
            let x = (rect.x as f32).clamp(6.0, 1024.0 - width - 10.0);
            let y = if rect.y > 400 {
                rect.y as f32 - height - 8.0
            } else {
                // под местом (таблички верхней панели), а не поверх него
                rect.y as f32 + rect.h as f32 + 4.0
            };
            t.translation = virtual_to_world(Vec2::new(x, y)).extend(Z_TOOLTIP);
            vis.set_if_neq(Visibility::Inherited);
            for c in children.iter() {
                if let Ok(mut bt) = tip_text.get_mut(c)
                    && bt.text != text
                {
                    bt.text = text.clone();
                }
                if let Ok(mut s) = tip_back.get_mut(c) {
                    s.custom_size = Some(Vec2::new(width + 8.0, height + 5.0));
                }
            }
        }
        None => {
            vis.set_if_neq(Visibility::Hidden);
        }
    }
}

/// Показывает/прячет окна и пересобирает содержимое открытых при смене выбора/окон/вида.
#[allow(clippy::too_many_arguments)]
pub fn refresh_windows(
    mut commands: Commands,
    open: Res<OpenWindows>,
    data: Option<Res<GameData>>,
    session: Option<Res<Session>>,
    fonts: Option<Res<Fonts>>,
    assets: Res<AssetServer>,
    mut wins: Query<(&UiWindow, &mut Visibility)>,
    contents: Query<(Entity, &WindowContent)>,
    mut view_title: Query<&mut BitmapText, With<ViewTitle>>,
    world: Option<Res<super::sim::SimWorldRes>>,
    mut shown_owner: Local<Option<windows::OwnerView>>,
) {
    let (Some(data), Some(session), Some(fonts)) = (data, session, fonts) else {
        return;
    };
    let world = world.as_deref().map(|w| &w.0);
    // окно провинции следит за живым владельцем: взятие замка меняет его при открытом окне
    let owner = session
        .selected
        .filter(|_| open.is_open(WinKind::Province))
        .and_then(|id| windows::province_owner(session.setup(&data.world), world, id));
    let owner_moved = owner != *shown_owner;
    *shown_owner = owner;
    let fresh = data.is_added();
    if !fresh && !open.is_changed() && !session.is_changed() && !owner_moved {
        return;
    }
    for (w, mut vis) in &mut wins {
        vis.set_if_neq(if open.is_open(w.kind) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    for (e, c) in &contents {
        commands.entity(e).despawn_children();
        if open.is_open(c.0) {
            windows::fill(
                &mut commands,
                e,
                c.0,
                &data,
                &session,
                world,
                &fonts,
                &assets,
            );
        }
    }
    let title = if session.political {
        match session.filter {
            PolitFilter::Vassals => data.ru("main_game_toolbar;pol_map"),
            f => data.ru(f.title_key()),
        }
    } else {
        // стратегический вид: как в оригинале (скриншоты 22, 39, 75) — «Придворные рыцари Англии»
        let setup = session.setup(&data.world);
        let player = session.player.map(|i| setup.kingdoms[i].key.as_str());
        data.ru_for("top_toolbar;view_knights", player, None)
    };
    for mut t in &mut view_title {
        if t.text != title {
            t.text = title.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Нижняя панель (`main_world.in2`): Esc-меню, 6 кнопок F1, F5–F9 (руководство с. 17) и F10;
    /// каждая открывает своё окно, все внутри полосы 0…789 нижней рамки.
    #[test]
    fn bottom_panel_six_f_buttons() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/web/assets/ui/screens/main_world.in2"
        );
        let text = crate::data::defs::decode_text(&std::fs::read(path).unwrap());
        let main = WindowLayout::parse(&text).unwrap();
        let named: Vec<&str> = main
            .controls
            .iter()
            .filter(|c| c.tooltip.is_some())
            .map(|c| c.name.as_str())
            .collect();
        assert_eq!(
            named,
            [
                "menu",
                "help",
                "dynasty",
                "economy",
                "advantages",
                "realms",
                "ranking",
                "polit_map"
            ]
        );
        let f: Vec<(&str, Option<WinKind>)> = named
            .iter()
            .filter(|n| hotkey(n).starts_with('F') && hotkey(n) != "F10")
            .map(|n| (hotkey(n), button_action(n)))
            .collect();
        assert_eq!(
            f,
            [
                ("F1", Some(WinKind::Library)),
                ("F5", Some(WinKind::Dynasty)),
                ("F6", Some(WinKind::Economy)),
                ("F7", Some(WinKind::Advantages)),
                ("F8", Some(WinKind::Overview)),
                ("F9", Some(WinKind::Ranking)),
            ]
        );
        assert_eq!(hotkey("menu"), "Esc");
        assert_eq!(hotkey("polit_map"), "F10");
        for c in main.controls.iter().filter(|c| c.tooltip.is_some()) {
            let r = c.rect.offset(main.rect.x, main.rect.y);
            assert!(
                r.x >= 0 && r.x + r.w <= 789 && r.y >= 700 && r.y + r.h <= 769,
                "{}: {r:?}",
                c.name
            );
        }
    }

    #[test]
    fn window_slots() {
        use WinKind::*;
        let mut o = OpenWindows::default();
        // панель города и колонка слева — вместе; соседняя нижняя панель сменяет панель города
        o.open(Castle);
        o.open(Town);
        assert_eq!(o.0, vec![Castle, Town]);
        o.open(Army);
        assert_eq!(o.0, vec![Town, Army]);
        o.open(Dynasty); // центральный диалог закрывает всё
        assert_eq!(o.0, vec![Dynasty]);
        o.open(Ranking);
        assert_eq!(o.0, vec![Ranking]);
        o.open(Castle);
        assert_eq!(o.0, vec![Castle]);
        // меню двора и бой — поверх панелей, центральный диалог закрывает и их
        for k in [Court, Battle, BattleResult, Recruit] {
            o.open(k);
        }
        assert_eq!(o.0, vec![Castle, Court, Battle, BattleResult, Recruit]);
        o.open(Dynasty);
        assert_eq!(o.0, vec![Dynasty]);
        o.toggle(Dynasty);
        assert!(o.0.is_empty());
    }
}
