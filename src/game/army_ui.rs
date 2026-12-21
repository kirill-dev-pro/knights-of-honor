//! Панель армии и окно найма (Q14) поверх ядра `crate::sim::army*`.
//!
//! * **Панель армии** ([`WinKind::Army`], ЛКМ по своей или чужой армии) — фон оригинала
//!   `Screens/PlayWnd/Army world/back.rle` 795 × 151 у нижнего края (`bottom_army_world.in2`:
//!   портрет маршала 86 × 106 в (6, 67), отряды `CWASquadHolderWnd` (183, 52): 4 машины в ряд
//!   (10, 33) и 9 отрядов (10, 77) с шагом 44, слот 41 × 41; полоса состояния `pad` (370, 89)
//!   215 × 38 — картинки `army_outside|camp|fort|onship`). Справа — 9 приказов (3 × 3, с цифрой
//!   цифрового блока), над полосой отрядов — «Найм», «Пополнить», «В гарнизон». Обоз — значок
//!   `food.rle` и «еда / 100», при голоде — красным.
//! * **Окно найма** ([`WinKind::Recruit`]) — фон `hire_back.rle` 441 × 258: вкладки «Держава»
//!   (kingdom special), «Край» (regional local), «Особые» (provincial local special, вдвое дороже)
//!   и «Наёмники» (лагерь рядом); строка — иконка `Units/Icons/Small`, имя, золото / еда. Доступное —
//!   светлым, временная причина (нет денег, еды, людей, места) — красным, постоянная (постройка,
//!   товар, вера, культура, Инженерия) — серым; подсказка перечисляет все причины. Слева — гарнизон
//!   города (6 мест, щелчок — забрать в армию), стража замка и куда нанимать (армия / гарнизон).
//!
//! Армии маршалов: у каждого маршала при дворе без армии — армия у столицы ([`auto_armies`]),
//! бонусы навыков маршала ([`crate::sim::army::ArmyBonus`]) пересчитываются каждый кадр.

use std::collections::HashMap;

use bevy::asset::LoadState;
use bevy::image::{ImageLoaderSettings, ImageSampler};
use bevy::prelude::*;
use bevy::sprite::Anchor;

use super::army::{ArmyUi, SelectedArmy, err_text, give_order, order_ru, state_ru};
use super::assets::RawBytes;
use super::court::KnightTablesRes;
use super::load::{GameData, Session};
use super::sim::{SimTablesRes, SimWorldRes};
use super::text::{Align, BitmapText, Fonts};
use super::ui::{OpenWindows, UiPointer, UiWindow, WinKind, Z_TOOLTIP, Z_WINDOW};
use crate::data::screens::IRect;
use crate::sim::SimWorld;
use crate::sim::army::{
    ARMY_ENGINES, ARMY_SQUADS, ArmyState, CampId, GARRISON_SLOTS, Order, Squad, UnitId,
};
use crate::sim::army_world::{RecruitBlock, RecruitInto, RecruitTab, SquadRef};
use crate::sim::court::Task;
use crate::sim::tables::{Faith, Profession};
use crate::view::virtual_to_world;

/// Панель армии: фон 795 × 151 у нижнего края.
pub const PANEL: IRect = IRect::new(0, 617, 795, 151);
/// Окно найма 441 × 258 над панелью справа.
pub const RECRUIT: IRect = IRect::new(560, 300, 441, 258);
const RECRUIT_CLOSE: IRect = IRect::new(RECRUIT.x + 402, RECRUIT.y + 226, 28, 28);
const SLOT: i32 = 41;
const SLOT_STEP: i32 = 44;
const SLOTS_X: i32 = 193;
const ENGINES_Y: i32 = 48;
const SQUADS_Y: i32 = 92;
const PAD: (i32, i32) = (370, 52);
/// Строк списка найма на страницу.
const ROWS: usize = 6;
const TIP_W: f32 = 300.0;

const LIGHT: Color = Color::srgb(0.97, 0.95, 0.80);
const SOFT: Color = Color::srgb(0.70, 0.66, 0.56);
const GREY: Color = Color::srgb(0.50, 0.50, 0.50);
const RED: Color = Color::srgb(0.95, 0.35, 0.25);
const GOLD: Color = Color::srgb(0.93, 0.80, 0.52);
const BTN: Color = Color::srgba(0.10, 0.09, 0.07, 0.85);
const BTN_ON: Color = Color::srgba(0.45, 0.32, 0.10, 0.95);
const SEL: Color = Color::srgba(0.95, 0.75, 0.20, 0.95);

/// Атласы `ui/army/*.png` и номера иконок отрядов (`data/army_ui.json`).
#[derive(Resource)]
struct ArmyArt {
    back: Handle<Image>,
    hire: Handle<Image>,
    icons: Handle<Image>,
    state: Handle<Image>,
    food: Handle<Image>,
    portraits: Handle<Image>,
    icon: HashMap<String, usize>,
    cell: (i32, i32),
    cols: usize,
}

#[derive(Resource)]
struct ArmyArtPending(Handle<RawBytes>);

/// Вкладка окна найма (три вкладки ядра и лагерь наёмников).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Tab {
    #[default]
    Kingdom,
    Local,
    Special,
    Mercs,
}

#[derive(Resource, Default, Debug)]
struct RecruitUi {
    tab: Tab,
    page: usize,
    garrison: bool,
}

#[derive(Clone, PartialEq, Debug)]
enum Act {
    Tip,
    Order(Order),
    Slot(bool, usize),
    OpenRecruit,
    Refill,
    ToGarrison,
    FromGarrison(usize),
    Tab(Tab),
    Page(usize),
    Into(bool),
    Recruit(UnitId),
    Merc(CampId, usize),
}

#[derive(Clone, Debug)]
struct Hit {
    rect: IRect,
    act: Act,
    tip: String,
}

#[derive(Resource, Default)]
struct ArmyHits {
    panel: Vec<Hit>,
    recruit: Vec<Hit>,
}

#[derive(Component)]
struct PanelContent;

#[derive(Component)]
struct RecruitContent;

#[derive(Component)]
struct ArmyTip;

#[derive(Component)]
struct ArmyTipBack;

pub struct ArmyUiPlugin;

/// Системы панели армии (после них — панель боя Q15, `battle_ui.rs`).
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct ArmyUiSet;

impl Plugin for ArmyUiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SelectedArmy>()
            .init_resource::<ArmyUi>()
            .init_resource::<RecruitUi>()
            .init_resource::<ArmyHits>()
            .add_systems(Startup, start_loading)
            .add_systems(
                Update,
                (
                    finish_loading,
                    spawn_windows.run_if(resource_added::<ArmyArt>),
                    super::army_map::install_army_map,
                    auto_armies,
                    super::army::drop_lost_selection,
                    super::army::army_cycle,
                    panel_input,
                    rebuild_panel,
                    rebuild_recruit,
                    army_tooltip,
                )
                    .chain()
                    .in_set(ArmyUiSet)
                    .after(super::ui::ui_clicks),
            );
    }
}

// ---------------------------------------------------------------------------------------------
// загрузка
// ---------------------------------------------------------------------------------------------

fn start_loading(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(ArmyArtPending(assets.load("data/army_ui.json")));
}

fn nearest(assets: &AssetServer, path: &str) -> Handle<Image> {
    assets
        .load_builder()
        .with_settings(|s: &mut ImageLoaderSettings| s.sampler = ImageSampler::nearest())
        .load(path.to_owned())
}

fn finish_loading(
    mut commands: Commands,
    pending: Option<Res<ArmyArtPending>>,
    assets: Res<AssetServer>,
    raw: Res<Assets<RawBytes>>,
) {
    let Some(pending) = pending else { return };
    if let Some(LoadState::Failed(err)) = assets.get_load_state(&pending.0) {
        error!("army_ui.json не загрузился: {err}");
        commands.remove_resource::<ArmyArtPending>();
        return;
    }
    let Some(bytes) = raw.get(&pending.0) else {
        return;
    };
    let v: serde_json::Value = serde_json::from_slice(&bytes.0).unwrap_or_default();
    commands.remove_resource::<ArmyArtPending>();
    let icon = v["icons"]
        .as_object()
        .map(|o| {
            o.iter()
                .filter_map(|(k, n)| Some((k.clone(), n.as_u64()? as usize)))
                .collect()
        })
        .unwrap_or_default();
    let cell = (
        v["cell"][0].as_i64().unwrap_or(44) as i32,
        v["cell"][1].as_i64().unwrap_or(70) as i32,
    );
    commands.insert_resource(ArmyArt {
        back: nearest(&assets, "ui/army/back.png"),
        hire: nearest(&assets, "ui/army/hire.png"),
        icons: nearest(&assets, "ui/army/icons.png"),
        state: nearest(&assets, "ui/army/state.png"),
        food: nearest(&assets, "ui/army/food.png"),
        portraits: nearest(&assets, "ui/court/portraits_large.png"),
        icon,
        cell,
        cols: v["cols"].as_u64().unwrap_or(16) as usize,
    });
}

fn spawn_windows(mut commands: Commands, art: Res<ArmyArt>) {
    let z = Z_WINDOW + 2.0 * WinKind::ALL.len() as f32;
    for (kind, rect, close, back) in [
        (WinKind::Army, PANEL, None, art.back.clone()),
        (
            WinKind::Recruit,
            RECRUIT,
            Some(RECRUIT_CLOSE),
            art.hire.clone(),
        ),
    ] {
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
            Sprite::from_image(back),
            Anchor::TOP_LEFT,
            Transform::from_xyz(0.0, 0.0, 0.0),
        ));
        let content = commands
            .spawn((
                ChildOf(root),
                Transform::from_xyz(0.0, 0.0, 0.5),
                Visibility::Inherited,
            ))
            .id();
        if kind == WinKind::Army {
            commands.entity(content).insert(PanelContent);
        } else {
            commands.entity(content).insert(RecruitContent);
        }
    }
    let tip = commands
        .spawn((
            ArmyTip,
            Transform::from_xyz(0.0, 0.0, Z_TOOLTIP + 1.0),
            Visibility::Hidden,
        ))
        .id();
    commands.spawn((
        ChildOf(tip),
        ArmyTipBack,
        Sprite::from_color(Color::srgba(0.08, 0.07, 0.05, 0.93), Vec2::ONE),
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

// ---------------------------------------------------------------------------------------------
// армии маршалов
// ---------------------------------------------------------------------------------------------

/// Маршал при дворе игрока без армии выводит её у столицы (или в первой своей провинции); бонусы навыков
/// маршалов — заново каждый кадр (навык мог быть выучен в окне двора).
fn auto_armies(
    tables: Option<Res<SimTablesRes>>,
    kt: Option<Res<KnightTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
) {
    let (Some(tables), Some(kt), Some(mut world)) = (tables, kt, world) else {
        return;
    };
    let w = world.bypass_change_detection();
    if w.army_map().is_empty() {
        return;
    }
    let mut todo = Vec::new();
    // только держава игрока: у ИИ своих приказов армиям пока нет (слой ИИ), а стоящая армия
    // ест со склада столицы
    for (k, kd) in w.kingdoms.iter().enumerate() {
        if Some(k) != w.player {
            continue;
        }
        for (&id, kn) in &kd.court.knights {
            if kn.profession == Profession::Marshal
                && kn.task == Task::Court
                && kn.spy_of.is_none()
                && w.armies.led_by(k, id).is_none()
            {
                let home = kd
                    .capital
                    .filter(|&p| w.province(p).is_some_and(|x| x.owner == Some(k)));
                let home = home.or_else(|| {
                    w.provinces
                        .iter()
                        .position(|p| p.owner == Some(k))
                        .map(|i| (i + 1) as crate::data::politmap::ProvinceId)
                });
                if let Some(p) = home {
                    todo.push((k, id, p));
                }
            }
        }
    }
    let changed = !todo.is_empty();
    for (k, id, p) in todo {
        if let Err(e) = w.create_army(&tables, &kt, k, id, p) {
            warn!("армия маршала {id} державы {k}: {e:?}");
        }
    }
    w.refresh_army_bonuses(&kt);
    // Q15: снимки боевых навыков маршалов и отложенный опыт маршалам после боёв
    w.refresh_battle_edges(&kt);
    if changed {
        world.set_changed();
    }
}

// ---------------------------------------------------------------------------------------------
// рисование
// ---------------------------------------------------------------------------------------------

struct Paint<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    parent: Entity,
    origin: (i32, i32),
    hits: Vec<Hit>,
}

impl Paint<'_, '_, '_> {
    #[allow(clippy::too_many_arguments)]
    fn sprite(
        &mut self,
        img: &Handle<Image>,
        src: [i32; 4],
        x: i32,
        y: i32,
        size: Option<Vec2>,
        z: f32,
        color: Color,
    ) {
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
                custom_size: size,
                color,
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

    fn outline(&mut self, color: Color, x: i32, y: i32, w: i32, h: i32) {
        self.fill(color, x - 2, y - 2, w + 4, 2, 0.4);
        self.fill(color, x - 2, y + h, w + 4, 2, 0.4);
        self.fill(color, x - 2, y, 2, h, 0.4);
        self.fill(color, x + w, y, 2, h, 0.4);
    }

    #[allow(clippy::too_many_arguments)]
    fn text(
        &mut self,
        s: impl Into<String>,
        font: &str,
        color: Color,
        x: i32,
        y: i32,
        width: Option<f32>,
        align: Align,
    ) {
        let mut t = BitmapText::new(s, font)
            .color(color)
            .align(align)
            .shadow(Color::BLACK);
        if let Some(w) = width {
            t = t.width(w);
        }
        self.commands.spawn((
            ChildOf(self.parent),
            t,
            Transform::from_xyz(x as f32, -y as f32, 0.6),
        ));
    }

    fn hit(&mut self, x: i32, y: i32, w: i32, h: i32, act: Act, tip: impl Into<String>) {
        self.hits.push(Hit {
            rect: IRect::new(self.origin.0 + x, self.origin.1 + y, w, h),
            act,
            tip: tip.into(),
        });
    }

    /// Кнопка-надпись на тёмной плашке.
    #[allow(clippy::too_many_arguments)]
    fn button(
        &mut self,
        label: &str,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        on: bool,
        enabled: bool,
        act: Act,
        tip: impl Into<String>,
    ) {
        self.fill(if on { BTN_ON } else { BTN }, x, y, w, h, 0.2);
        self.text(
            label,
            "mon_cor_14",
            if enabled { LIGHT } else { GREY },
            x,
            y + (h - 14) / 2,
            Some(w as f32),
            Align::Center,
        );
        self.hit(x, y, w, h, act, tip);
    }

    /// Иконка отряда (лист 44 × 70) в прямоугольнике `w × h` (по высоте, по центру).
    #[allow(clippy::too_many_arguments)]
    fn unit_icon(
        &mut self,
        art: &ArmyArt,
        unit_key: &str,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        color: Color,
    ) {
        let Some(&i) = art.icon.get(unit_key) else {
            self.fill(Color::srgba(0.2, 0.2, 0.2, 0.8), x, y, w, h, 0.25);
            self.text(
                "?",
                "mon_cor_14",
                SOFT,
                x,
                y + h / 2 - 7,
                Some(w as f32),
                Align::Center,
            );
            return;
        };
        let (cw, ch) = art.cell;
        let src = [
            (i % art.cols) as i32 * cw,
            (i / art.cols) as i32 * ch,
            cw,
            ch,
        ];
        let sh = h as f32;
        let sw = sh * cw as f32 / ch as f32;
        let dx = x + ((w as f32 - sw) / 2.0) as i32;
        self.sprite(&art.icons, src, dx, y, Some(Vec2::new(sw, sh)), 0.3, color);
    }
}

/// Подпись кнопки приказа (полное имя — в подсказке).
fn order_short(o: Order) -> &'static str {
    match o {
        Order::Fortify => "Укреп.",
        Order::BoardShip => "На борт",
        Order::Land => "Высад.",
        Order::BuildShip => "Флот",
        _ => order_ru(o),
    }
}

fn faith_ru(f: Faith) -> &'static str {
    match f {
        Faith::Catholic => "католическая вера",
        Faith::Orthodox => "православие",
        Faith::Muslim => "ислам",
        Faith::Pagan => "язычество",
    }
}

fn block_ru(t: &crate::sim::SimTables, b: RecruitBlock) -> String {
    match b {
        RecruitBlock::NeedBuilding(id) => format!("нужна постройка «{}»", t.buildings[id].name),
        RecruitBlock::NeedGood(g) => format!("нужен товар «{}»", t.goods[g as usize].name),
        RecruitBlock::NeedFaith(f) => format!("только для веры: {}", faith_ru(f)),
        RecruitBlock::CultureOnly => "только для Орды".into(),
        RecruitBlock::NeedEngineering(l) => format!("нужна Инженерия маршала {l}-го уровня"),
        RecruitBlock::EngineNeedsArmy => "машины — только в армию".into(),
        RecruitBlock::NoGold => "не хватает золота".into(),
        RecruitBlock::NoFood => "не хватает еды на складе города".into(),
        RecruitBlock::NoPeople => "нет людей в провинции".into(),
        RecruitBlock::Full => "нет места".into(),
    }
}

fn province_ru(data: &GameData, id: crate::data::politmap::ProvinceId) -> String {
    data.world
        .province(id)
        .map_or_else(|| "?".into(), |p| p.name.ru.clone())
}

fn squad_tip(t: &crate::sim::SimTables, s: &Squad) -> String {
    let d = t.army.def(s.unit);
    format!(
        "{}: {} из {} воинов, опыт {}. Скорость {}.",
        d.name, s.men, d.size, s.xp, d.walk
    )
}

/// Слот отряда: иконка, полоска численности, рамка выбора.
#[allow(clippy::too_many_arguments)]
fn draw_squad(
    p: &mut Paint,
    art: &ArmyArt,
    t: &crate::sim::SimTables,
    s: &Squad,
    x: i32,
    y: i32,
    sel: bool,
    act: Act,
) {
    let d = t.army.def(s.unit);
    p.fill(Color::srgba(0.05, 0.05, 0.04, 0.9), x, y, SLOT, SLOT, 0.2);
    p.unit_icon(art, &d.id, x, y, SLOT, SLOT - 4, Color::WHITE);
    let full = (s.men * (SLOT as u32 - 2) / d.size.max(1)) as i32;
    let color = if s.men * 2 >= d.size {
        Color::srgb(0.2, 0.85, 0.2)
    } else if s.men * 4 >= d.size {
        Color::srgb(1.0, 0.7, 0.0)
    } else {
        Color::srgb(0.9, 0.1, 0.1)
    };
    p.fill(color, x + 1, y + SLOT - 4, full, 3, 0.35);
    if sel {
        p.outline(SEL, x, y, SLOT, SLOT);
    }
    p.hit(x, y, SLOT, SLOT, act, squad_tip(t, s));
}

#[allow(clippy::too_many_arguments)]
fn rebuild_panel(
    mut commands: Commands,
    art: Option<Res<ArmyArt>>,
    kt: Option<Res<KnightTablesRes>>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<Res<SimWorldRes>>,
    data: Option<Res<GameData>>,
    session: Option<Res<Session>>,
    open: Res<OpenWindows>,
    selected: Res<SelectedArmy>,
    ui: Res<ArmyUi>,
    content: Option<Single<Entity, With<PanelContent>>>,
    mut hits: ResMut<ArmyHits>,
    mut last_seen: Local<(i64, u32, ArmyState, bool)>,
) {
    let (Some(art), Some(kt), Some(tables), Some(world), Some(data), Some(session), Some(content)) =
        (art, kt, tables, world, data, session, content)
    else {
        return;
    };
    let w = &world.0;
    let army = selected.0.and_then(|id| w.armies.get(id));
    let (true, Some(a)) = (open.is_open(WinKind::Army), army) else {
        if !hits.panel.is_empty() {
            hits.panel.clear();
            commands.entity(*content).despawn_children();
        }
        return;
    };
    // мир меняется каждый кадр (такты): перерисовка — по смене видимого (еда, люди, состояние)
    let sig = (
        a.food() * 1000 + a.squads.len() as i64,
        a.men() + a.province as u32 * 7,
        a.state,
        a.at_sea,
    );
    let visible_changed = sig != *last_seen;
    if !(open.is_changed()
        || selected.is_changed()
        || ui.is_changed()
        || session.is_changed()
        || visible_changed
        || (world.is_changed() && hits.panel.is_empty()))
    {
        return;
    }
    *last_seen = sig;
    let t = &tables.0;
    let root = *content;
    commands.entity(root).despawn_children();
    let mut p = Paint {
        commands: &mut commands,
        parent: root,
        origin: (PANEL.x, PANEL.y),
        hits: Vec::new(),
    };
    let own = a.owner.is_some() && a.owner == w.player;
    // маршал: портрет и имя
    let marshal = a
        .owner
        .zip(a.marshal)
        .and_then(|(k, m)| w.kingdoms[k].court.get(m));
    if let Some(kn) = marshal {
        let i = kn.portrait as i32;
        p.sprite(
            &art.portraits,
            [(i % 32) * 86, (i / 32) * 106, 86, 106],
            6,
            30,
            None,
            0.1,
            Color::WHITE,
        );
        p.text(
            kt.full_name(kn),
            "mon_cor_14",
            LIGHT,
            25,
            8,
            None,
            Align::Left,
        );
    } else {
        let who = if a.rebel.is_some() {
            "Мятежники"
        } else {
            "Отряд без маршала"
        };
        p.text(who, "mon_cor_14", LIGHT, 25, 8, None, Align::Left);
    }
    p.hit(
        6,
        30,
        86,
        106,
        Act::Tip,
        "Маршал армии. Его навыки дают армии бонусы.",
    );
    // сводка справа от портрета
    let kingdom = a
        .owner
        .and_then(|k| session.setup(&data.world).kingdoms.get(k))
        .map_or_else(String::new, |k| k.name.ru.clone());
    let lines = [
        kingdom,
        format!("Воинов: {}", a.men()),
        format!("Отряды: {}/{}", a.squads.len(), ARMY_SQUADS),
        format!("Машины: {}/{}", a.engines.len(), ARMY_ENGINES),
        format!("Скорость: {}", a.map_speed(&t.army, &w.armies.rules)),
    ];
    for (i, l) in lines.iter().enumerate() {
        p.text(
            l.clone(),
            "arial_10",
            LIGHT,
            98,
            34 + i as i32 * 16,
            None,
            Align::Left,
        );
    }
    // машины и отряды
    for i in 0..ARMY_ENGINES {
        let x = SLOTS_X + i as i32 * SLOT_STEP;
        if let Some(s) = a.engines.get(i) {
            draw_squad(
                &mut p,
                &art,
                t,
                s,
                x,
                ENGINES_Y,
                ui.squad == Some((true, i)),
                Act::Slot(true, i),
            );
        } else {
            p.hit(
                x,
                ENGINES_Y,
                SLOT,
                SLOT,
                Act::Tip,
                "Место осадной машины (нанимаются в осадной мастерской).",
            );
        }
    }
    for i in 0..ARMY_SQUADS {
        let x = SLOTS_X + i as i32 * SLOT_STEP;
        if let Some(s) = a.squads.get(i) {
            draw_squad(
                &mut p,
                &art,
                t,
                s,
                x,
                SQUADS_Y,
                ui.squad == Some((false, i)),
                Act::Slot(false, i),
            );
        } else {
            p.hit(x, SQUADS_Y, SLOT, SLOT, Act::Tip, "Свободное место отряда.");
        }
    }
    // состояние
    let row = match a.state {
        _ if a.at_sea => 3,
        ArmyState::Camping { .. } => 1,
        ArmyState::Fortified { .. } => 2,
        _ => 0,
    };
    p.sprite(
        &art.state,
        [0, row * 39, 215, 39],
        PAD.0,
        PAD.1,
        None,
        0.1,
        Color::WHITE,
    );
    p.fill(
        Color::srgba(0.0, 0.0, 0.0, 0.45),
        PAD.0,
        PAD.1 + 2,
        215,
        18,
        0.2,
    );
    let target = a
        .path
        .last()
        .filter(|h| h.to != a.province)
        .map(|h| province_ru(&data, h.to));
    let place = match target {
        Some(to) => format!("{}, цель — {}", province_ru(&data, a.province), to),
        None => province_ru(&data, a.province),
    };
    p.text(
        format!("{}: {}", state_ru(&a.state, a.at_sea), place),
        "mon_cor_14",
        LIGHT,
        PAD.0 + 4,
        PAD.1 + 3,
        Some(207.0),
        Align::Left,
    );
    p.hit(
        PAD.0,
        PAD.1,
        215,
        38,
        Act::Tip,
        "Состояние армии и где она стоит.",
    );
    // обоз
    let food = a.food();
    p.sprite(&art.food, [0, 0, 44, 45], 598, 22, None, 0.1, Color::WHITE);
    p.text(
        format!("{}/{}", food, t.army.c.max_food),
        "mon_cor_14",
        if a.hungry { RED } else { LIGHT },
        588,
        70,
        Some(60.0),
        Align::Center,
    );
    if a.hungry {
        p.text(
            "голод!",
            "mon_cor_14",
            RED,
            588,
            86,
            Some(60.0),
            Align::Center,
        );
    }
    p.hit(
        592,
        20,
        52,
        84,
        Act::Tip,
        format!(
            "Обоз: {food} из {} еды. В своей провинции пополняется со склада города; \
             вне её армия ест (в лагере — вдвое меньше). Пустой обоз — голод: войско тает.",
            t.army.c.max_food
        ),
    );
    // приказы и кнопки — только своей армии
    if own {
        for o in Order::ALL {
            // цифровой блок: 7 8 9 / 4 5 6 / 1 2 3 — так и раскладываем
            let n = o.keys().1 as i32;
            let (c, r) = ((n - 1) % 3, 2 - (n - 1) / 3);
            let (x, y) = (652 + c * 48, 14 + r * 44);
            let pending = ui.pending == Some(o);
            let tip = match o {
                Order::March => "Поход: ПКМ по провинции.",
                Order::Stop => "Стой: остановиться на месте.",
                Order::Camp => "Лагерь: армия ест вдвое меньше.",
                Order::Fortify => "Укрепиться (навык «Тактика»): лагерь с частоколом.",
                Order::Attack => "Атака: ПКМ по вражеской армии или городу (штурм).",
                Order::Siege => "Осада: ПКМ по вражескому городу.",
                Order::BoardShip => "На корабль: в провинции с пристанью или своим кораблём.",
                Order::Land => "Высадка на берег.",
                Order::BuildShip => "Построить корабль (навык «Адмирал»).",
            };
            p.fill(if pending { BTN_ON } else { BTN }, x, y, 46, 40, 0.2);
            p.text(
                order_short(o),
                "arial_10",
                LIGHT,
                x,
                y + 8,
                Some(46.0),
                Align::Center,
            );
            p.text(
                format!("{n}"),
                "arial_10",
                SOFT,
                x,
                y + 23,
                Some(46.0),
                Align::Center,
            );
            p.hit(
                x,
                y,
                46,
                40,
                Act::Order(o),
                format!("{tip} Клавиша: цифра {n} цифрового блока."),
            );
        }
        let standing = !a.is_marching() && a.in_battle().is_none();
        let home = w.province(a.province).is_some_and(|pr| pr.owner == a.owner);
        p.button(
            "Найм",
            190,
            12,
            66,
            24,
            open.is_open(WinKind::Recruit),
            true,
            Act::OpenRecruit,
            "Нанять отряды в городе, где стоит армия (и наёмников из лагеря рядом).",
        );
        let refill_tip = match ui.squad {
            Some((engine, i)) => {
                let r = if engine {
                    SquadRef::Engine(a.id, i)
                } else {
                    SquadRef::Army(a.id, i)
                };
                match a.owner.and_then(|k| w.refill_cost(t, k, a.province, r)) {
                    Some((g, f, double)) => format!(
                        "Пополнить выбранный отряд: {g} золота, {f} еды{}. Новобранцы размывают опыт.",
                        if double {
                            " (чужой отряд — вдвое дороже)"
                        } else {
                            ""
                        }
                    ),
                    None => "Пополнить выбранный отряд.".into(),
                }
            }
            None => "Выберите отряд, затем «Пополнить».".into(),
        };
        p.button(
            "Пополнить",
            260,
            12,
            86,
            24,
            false,
            standing && home,
            Act::Refill,
            refill_tip,
        );
        p.button(
            "В гарнизон",
            350,
            12,
            90,
            24,
            false,
            standing && home && ui.squad.is_some_and(|(e, _)| !e),
            Act::ToGarrison,
            "Оставить выбранный отряд в гарнизоне города (до 6 отрядов).",
        );
        if let Some(o) = ui.pending {
            p.text(
                format!("{}: ПКМ — цель", order_ru(o)),
                "mon_cor_14",
                GOLD,
                446,
                16,
                None,
                Align::Left,
            );
        }
    }
    // «в путь» — пока идёт: дошедшей армии строка не нужна
    let stale = ui.msg.ends_with("в путь.") && a.state != ArmyState::Marching;
    if !ui.msg.is_empty() && own && !stale {
        p.fill(Color::srgba(0.05, 0.04, 0.03, 0.8), 186, -22, 460, 20, 0.2);
        p.text(
            ui.msg.clone(),
            "mon_cor_14",
            GOLD,
            190,
            -19,
            Some(452.0),
            Align::Left,
        );
    }
    hits.panel = p.hits;
}

#[allow(clippy::too_many_arguments)]
fn rebuild_recruit(
    mut commands: Commands,
    art: Option<Res<ArmyArt>>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<Res<SimWorldRes>>,
    data: Option<Res<GameData>>,
    open: Res<OpenWindows>,
    selected: Res<SelectedArmy>,
    rui: Res<RecruitUi>,
    content: Option<Single<Entity, With<RecruitContent>>>,
    mut hits: ResMut<ArmyHits>,
    mut last: Local<(i64, i64, usize)>,
) {
    let (Some(art), Some(tables), Some(world), Some(data), Some(content)) =
        (art, tables, world, data, content)
    else {
        return;
    };
    let w = &world.0;
    let army = selected.0.and_then(|id| w.armies.get(id));
    let (true, Some(a), Some(k)) = (
        open.is_open(WinKind::Recruit),
        army,
        army.and_then(|a| a.owner).filter(|&k| Some(k) == w.player),
    ) else {
        if !hits.recruit.is_empty() {
            hits.recruit.clear();
            commands.entity(*content).despawn_children();
        }
        return;
    };
    let gold = w.kingdoms[k].treasury.gold;
    let town_food = w.province(a.province).map_or(0, |p| p.town.food);
    let sig = (gold, town_food, a.squads.len() + a.engines.len() * 16);
    if !(open.is_changed()
        || selected.is_changed()
        || rui.is_changed()
        || sig != *last
        || (world.is_changed() && hits.recruit.is_empty()))
    {
        return;
    }
    *last = sig;
    let t = &tables.0;
    let root = *content;
    commands.entity(root).despawn_children();
    let mut p = Paint {
        commands: &mut commands,
        parent: root,
        origin: (RECRUIT.x, RECRUIT.y),
        hits: Vec::new(),
    };
    let prov = a.province;
    let home = w.province(prov).is_some_and(|x| x.owner == Some(k));
    p.text(
        format!("Найм — {}", province_ru(&data, prov)),
        "old_eng_14",
        LIGHT,
        120,
        13,
        Some(200.0),
        Align::Center,
    );
    p.text(
        "×",
        "old_eng_18",
        LIGHT,
        404,
        228,
        Some(26.0),
        Align::Center,
    );
    // слева: гарнизон и куда нанимать
    p.fill(
        Color::srgba(0.04, 0.04, 0.03, 0.78),
        18,
        120,
        177,
        108,
        0.15,
    );
    let garrison = w.armies.garrison(prov);
    let guard = w.town_guard(t, prov);
    p.text(
        format!(
            "Гарнизон {}/{} · стража {}",
            garrison.map_or(0, |g| g.squads.len()),
            GARRISON_SLOTS,
            guard
        ),
        "arial_10",
        LIGHT,
        22,
        124,
        Some(170.0),
        Align::Left,
    );
    p.hit(
        18,
        120,
        177,
        16,
        Act::Tip,
        "Гарнизон города: до 6 отрядов без маршала. Стража замка — 10/20/30/40 воинов по уровню замка.",
    );
    for i in 0..GARRISON_SLOTS {
        let (x, y) = (22 + i as i32 * 28, 140);
        p.fill(Color::srgba(0.12, 0.12, 0.1, 0.9), x, y, 26, 40, 0.2);
        if let Some(s) = garrison.and_then(|g| g.squads.get(i)) {
            let d = t.army.def(s.unit);
            p.unit_icon(&art, &d.id, x, y, 26, 40, Color::WHITE);
            p.hit(
                x,
                y,
                26,
                40,
                Act::FromGarrison(i),
                format!("{} Щелчок — забрать в армию.", squad_tip(t, s)),
            );
        }
    }
    p.button(
        "в армию",
        22,
        190,
        82,
        30,
        !rui.garrison,
        true,
        Act::Into(false),
        "Нанимать в армию маршала (машины — только сюда).",
    );
    p.button(
        "в гарнизон",
        108,
        190,
        84,
        30,
        rui.garrison,
        true,
        Act::Into(true),
        "Нанимать в гарнизон города.",
    );
    // справа: вкладки и список
    let camps: Vec<_> = w
        .armies
        .camps
        .iter()
        .filter(|c| c.province == prov)
        .collect();
    let tabs = [
        (
            Tab::Kingdom,
            "Держава",
            "Особые отряды державы (kingdom special).",
        ),
        (Tab::Local, "Край", "Местные отряды края (regional local)."),
        (
            Tab::Special,
            "Особые",
            "Особые отряды провинции (provincial local special) — вдвое дороже.",
        ),
        (
            Tab::Mercs,
            "Наёмн.",
            "Лагерь наёмников рядом: только золото, дешевле своих.",
        ),
    ];
    for (i, (tab, label, tip)) in tabs.iter().enumerate() {
        let x = 214 + i as i32 * 53;
        let enabled = *tab != Tab::Mercs || !camps.is_empty();
        p.button(
            label,
            x,
            44,
            51,
            20,
            rui.tab == *tab,
            enabled,
            Act::Tab(*tab),
            *tip,
        );
    }
    let mut rows: Vec<(String, String, Color, Act, String)> = Vec::new();
    if rui.tab == Tab::Mercs {
        for c in &camps {
            for (i, s) in c.squads.iter().enumerate() {
                let d = t.army.def(s.unit);
                let price = w.merc_price(t, s);
                let color = if gold < price { RED } else { LIGHT };
                rows.push((
                    d.id.clone(),
                    format!("{} ({})", d.name, s.men),
                    color,
                    Act::Merc(c.id, i),
                    format!("{} — {price} золота", squad_tip(t, s)),
                ));
            }
        }
    } else {
        let into = if rui.garrison {
            RecruitInto::Garrison
        } else {
            RecruitInto::Army(a.id)
        };
        let want = match rui.tab {
            Tab::Kingdom => RecruitTab::Kingdom,
            Tab::Local => RecruitTab::Local,
            _ => RecruitTab::LocalSpecial,
        };
        for o in w
            .recruit_options(t, k, prov, into)
            .into_iter()
            .filter(|o| o.tab == want)
        {
            let d = t.army.def(o.unit);
            let color = if o.blocks.iter().any(|b| b.is_hard()) {
                GREY
            } else if o.blocks.is_empty() {
                LIGHT
            } else {
                RED
            };
            let mut tip = format!(
                "{}: {} воинов, {} золота, {} еды со склада города, 1 житель.",
                d.name, o.men, o.gold, o.food
            );
            if !o.blocks.is_empty() {
                tip.push_str(" Нельзя: ");
                tip.push_str(
                    &o.blocks
                        .iter()
                        .map(|&b| block_ru(t, b))
                        .collect::<Vec<_>>()
                        .join("; "),
                );
                tip.push('.');
            }
            rows.push((
                d.id.clone(),
                format!("{} · {}з {}е", d.name, o.gold, o.food),
                color,
                Act::Recruit(o.unit),
                tip,
            ));
        }
    }
    if !home && rui.tab != Tab::Mercs {
        p.text(
            "Армия не в своём городе: нанимать нельзя.",
            "mon_cor_14",
            RED,
            216,
            72,
            Some(205.0),
            Align::Left,
        );
    } else if rows.is_empty() {
        p.text(
            "Здесь некого нанять.",
            "mon_cor_14",
            SOFT,
            216,
            72,
            Some(205.0),
            Align::Left,
        );
    }
    let pages = rows.len().div_ceil(ROWS).max(1);
    let page = rui.page.min(pages - 1);
    let shown = if home || rui.tab == Tab::Mercs {
        &rows[page * ROWS..rows.len().min((page + 1) * ROWS)]
    } else {
        &rows[..0]
    };
    for (i, (key, label, color, act, tip)) in shown.iter().enumerate() {
        let y = 68 + i as i32 * 26;
        p.fill(Color::srgba(0.0, 0.0, 0.0, 0.25), 214, y, 208, 24, 0.15);
        p.unit_icon(
            &art,
            key,
            216,
            y,
            16,
            24,
            if *color == GREY { GREY } else { Color::WHITE },
        );
        p.text(
            label.clone(),
            "arial_10",
            *color,
            236,
            y + 6,
            Some(186.0),
            Align::Left,
        );
        p.hit(214, y, 208, 24, act.clone(), tip.clone());
    }
    if pages > 1 {
        p.button(
            "◄",
            318,
            226,
            24,
            18,
            false,
            page > 0,
            Act::Page(page.saturating_sub(1)),
            "",
        );
        p.text(
            format!("{}/{}", page + 1, pages),
            "arial_10",
            LIGHT,
            344,
            229,
            Some(28.0),
            Align::Center,
        );
        p.button(
            "►",
            374,
            226,
            24,
            18,
            false,
            page + 1 < pages,
            Act::Page((page + 1).min(pages - 1)),
            "",
        );
    }
    hits.recruit = p.hits;
}

// ---------------------------------------------------------------------------------------------
// ввод
// ---------------------------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn panel_input(
    buttons: Res<ButtonInput<MouseButton>>,
    pointer: Res<UiPointer>,
    hits: Res<ArmyHits>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    selected: Res<SelectedArmy>,
    mut open: ResMut<OpenWindows>,
    mut ui: ResMut<ArmyUi>,
    mut rui: ResMut<RecruitUi>,
) {
    if !buttons.just_pressed(MouseButton::Left) {
        return;
    }
    let (Some(tables), Some(mut world), Some(id), Some(v)) =
        (tables, world, selected.0, pointer.cursor)
    else {
        return;
    };
    let list = if open.is_open(WinKind::Recruit) && RECRUIT.contains(v.x, v.y) {
        &hits.recruit
    } else if open.is_open(WinKind::Army) && PANEL.contains(v.x, v.y) {
        &hits.panel
    } else {
        return;
    };
    let Some(hit) = list.iter().find(|h| h.rect.contains(v.x, v.y)).cloned() else {
        return;
    };
    let t = &tables.0;
    let w: &mut SimWorld = &mut world;
    let Some(a) = w.armies.get(id) else { return };
    let (Some(k), prov) = (a.owner.filter(|&k| Some(k) == w.player), a.province) else {
        return;
    };
    let res: Result<String, crate::sim::army_world::ArmyError> = match hit.act {
        Act::Tip => return,
        Act::Order(o) => {
            give_order(w, t, id, o, &mut ui);
            return;
        }
        Act::Slot(engine, i) => {
            ui.squad = if ui.squad == Some((engine, i)) {
                None
            } else {
                Some((engine, i))
            };
            return;
        }
        Act::OpenRecruit => {
            open.toggle(WinKind::Recruit);
            rui.page = 0;
            return;
        }
        Act::Tab(tab) => {
            rui.tab = tab;
            rui.page = 0;
            return;
        }
        Act::Page(pg) => {
            rui.page = pg;
            return;
        }
        Act::Into(g) => {
            rui.garrison = g;
            rui.page = 0;
            return;
        }
        Act::Refill => match ui.squad {
            Some((engine, i)) => {
                let r = if engine {
                    SquadRef::Engine(id, i)
                } else {
                    SquadRef::Army(id, i)
                };
                w.refill(t, k, prov, r)
                    .map(|()| "Отряд пополнен.".to_owned())
            }
            None => Ok("Выберите отряд.".to_owned()),
        },
        Act::ToGarrison => match ui.squad {
            Some((false, i)) => w.to_garrison(id, i).map(|()| {
                ui.squad = None;
                "Отряд оставлен в гарнизоне.".to_owned()
            }),
            _ => Ok("Выберите отряд (не машину).".to_owned()),
        },
        Act::FromGarrison(i) => w
            .from_garrison(id, i)
            .map(|()| "Отряд из гарнизона — в армии.".to_owned()),
        Act::Recruit(u) => {
            let into = if rui.garrison {
                RecruitInto::Garrison
            } else {
                RecruitInto::Army(id)
            };
            let name = t.army.def(u).name.clone();
            w.recruit(t, k, prov, u, into)
                .map(|()| format!("Нанят отряд: {name}."))
        }
        Act::Merc(c, i) => w
            .hire_mercenary(t, id, c, i)
            .map(|g| format!("Наёмники в армии (−{g} золота).")),
    };
    ui.msg = match res {
        Ok(s) => s,
        Err(e) => err_text(&e),
    };
}

#[allow(clippy::type_complexity)]
fn army_tooltip(
    pointer: Res<UiPointer>,
    hits: Res<ArmyHits>,
    open: Res<OpenWindows>,
    fonts: Option<Res<Fonts>>,
    tip: Option<Single<(&mut Transform, &mut Visibility, &Children), With<ArmyTip>>>,
    mut texts: Query<&mut BitmapText>,
    mut backs: Query<&mut Sprite, With<ArmyTipBack>>,
) {
    let (Some(tip), Some(fonts)) = (tip, fonts) else {
        return;
    };
    let (mut tf, mut vis, children) = tip.into_inner();
    let found = pointer.cursor.and_then(|v| {
        let list = if open.is_open(WinKind::Recruit) && RECRUIT.contains(v.x, v.y) {
            &hits.recruit
        } else if open.is_open(WinKind::Army) && PANEL.contains(v.x, v.y) {
            &hits.panel
        } else {
            return None;
        };
        list.iter()
            .find(|h| h.rect.contains(v.x, v.y) && !h.tip.is_empty())
            .map(|h| (h.tip.clone(), v))
    });
    let Some((text, v)) = found else {
        vis.set_if_neq(Visibility::Hidden);
        return;
    };
    let Some(f) = fonts.get("mon_cor_14") else {
        return;
    };
    let wrapped = f.font.wrap(&text, TIP_W);
    let wmax = wrapped
        .iter()
        .map(|l| f.font.measure(l))
        .fold(0.0, f32::max);
    let h = wrapped.len() as f32 * fonts.height("mon_cor_14");
    let x = (v.x + 16.0).min(1024.0 - wmax - 12.0);
    let y = if v.y + 24.0 + h > 760.0 {
        v.y - h - 12.0
    } else {
        v.y + 24.0
    };
    tf.translation = virtual_to_world(Vec2::new(x, y)).extend(Z_TOOLTIP + 1.0);
    vis.set_if_neq(Visibility::Inherited);
    for c in children.iter() {
        if let Ok(mut t) = texts.get_mut(c)
            && t.text != text
        {
            t.text = text.clone();
        }
        if let Ok(mut s) = backs.get_mut(c) {
            let size = Some(Vec2::new(wmax + 10.0, h + 7.0));
            if s.custom_size != size {
                s.custom_size = size;
            }
        }
    }
}
