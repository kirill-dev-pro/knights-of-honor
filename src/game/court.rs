//! Двор (Q9) в Bevy: девять мест на верхней панели (`top_toolbar.in2 [kingdom_nobility]`) и окно двора
//! (K или щелчок по месту): сетка мест, карточка рыцаря (портрет, звёзды, опыт, навыки с подсказками,
//! приказы `menu.in2`, бонусы наместника), найм (профессия, цена, жалованье, три кандидата), пленники и
//! отозванная королевская семья.
//!
//! Сим — `crate::sim::knights*` поверх [`SimWorldRes`] (Q6); свои таблицы — [`KnightTablesRes`]
//! (`skills.json`, `constants.json`, `spies.json`, `court.json`). Атласы — `ui/court/*.png`
//! (`web/prepare_court_assets.py`). Время двора (контрразведка) — [`court_time`] каждый кадр.

use std::collections::HashMap;

use bevy::asset::LoadState;
use bevy::image::{ImageLoaderSettings, ImageSampler};
use bevy::prelude::*;
use bevy::sprite::Anchor;
use serde_json::Value;

use super::assets::RawBytes;
use super::hud::Z_HUD;
use super::load::{GameData, Session};
use super::sim::{SimTablesRes, SimWorldRes};
use super::text::{Align, BitmapText, Fonts};
use super::ui::{OpenWindows, UiPointer, UiWindow, WinKind, Z_TOOLTIP, Z_WINDOW};
use crate::data::screens::IRect;
use crate::sim::court::{COURT_SLOTS, Knight, KnightId, Special, Task, hire_cost, wage_for};
use crate::sim::knights::{
    KnightSources, KnightTables, MAX_SKILL_LEVEL, MAX_SKILLS, Skill, governor_bonus_lines,
    profession_key, skill_tooltip,
};
use crate::sim::knights_world::can_govern;
use crate::sim::tables::Profession;
use crate::sim::{ActionError, SimWorld};
use crate::view::virtual_to_world;

/// Шпионы Q13: миссии на карточке, режим «Шпионы», время шпионской службы.
#[path = "spies.rs"]
pub mod spies;

/// Места на верхней панели: 9 × (59 + 1) от (244, 23), высота 74.
pub const BAR: IRect = IRect::new(244, 23, 600, 74);
const SLOT_STEP: i32 = 60;
/// Окно двора (фон `ui/court/back.png`).
pub const WIN: IRect = IRect::new(132, 104, 760, 540);
const CLOSE: IRect = IRect::new(WIN.x + WIN.w - 34, WIN.y + 10, 24, 22);

const INK: Color = Color::srgb(0.12, 0.08, 0.04);
const INK_SOFT: Color = Color::srgb(0.38, 0.30, 0.22);
const INK_RED: Color = Color::srgb(0.55, 0.10, 0.06);
const GOLD: Color = Color::srgb(0.93, 0.80, 0.52);
const SEL: Color = Color::srgba(0.85, 0.62, 0.15, 0.9);

/// Таблицы двора (только чтение).
#[derive(Resource, Deref)]
pub struct KnightTablesRes(pub KnightTables);

#[derive(Resource)]
struct CourtPending(Vec<Handle<RawBytes>>);

/// Атласы `ui/court/*.png` и прямоугольники значков.
#[derive(Resource)]
struct CourtArt {
    portraits: Handle<Image>,
    large: Handle<Image>,
    frames: Handle<Image>,
    actions: Handle<Image>,
    skills: Handle<Image>,
    icons: Handle<Image>,
    back: Handle<Image>,
    icon: HashMap<String, [i32; 4]>,
    frame_kinds: Vec<String>,
    action_names: Vec<String>,
}

impl CourtArt {
    fn icon(&self, name: &str) -> [i32; 4] {
        self.icon.get(name).copied().unwrap_or([0, 0, 1, 1])
    }
    fn action_row(&self, name: &str) -> Option<i32> {
        self.action_names
            .iter()
            .position(|n| n == name)
            .map(|i| i as i32)
    }
    fn frame_row(&self, kind: &str) -> i32 {
        self.frame_kinds
            .iter()
            .position(|n| n == kind)
            .unwrap_or(self.frame_kinds.len().saturating_sub(1)) as i32
    }
}

/// Что выбрано в окне двора.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Sel {
    Knight(KnightId),
    Prisoner(usize),
    Reserve(usize),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Mode {
    #[default]
    Card,
    Hire,
    /// Q13: шпионы за границей, пойманные чужие, журнал.
    Spies,
}

/// Состояние окна двора.
#[derive(Resource, Debug)]
struct CourtUi {
    sel: Option<Sel>,
    mode: Mode,
    hire: Profession,
    pick: usize,
    /// Итог последнего действия (ошибка или «готово»).
    msg: String,
}

impl Default for CourtUi {
    fn default() -> Self {
        Self {
            sel: None,
            mode: Mode::Card,
            hire: Profession::Marshal,
            pick: 0,
            msg: String::new(),
        }
    }
}

/// Действие по щелчку.
#[derive(Clone, PartialEq, Debug)]
enum Act {
    /// Только подсказка.
    Tip,
    Bar(usize),
    Select(Sel),
    HireMode,
    HireProf(Profession),
    Pick(usize),
    Hire,
    Learn(Skill),
    Order(String),
    Assign(usize, Profession),
    /// Q13: режим «Шпионы».
    SpiesMode,
}

#[derive(Clone, Debug)]
struct Hit {
    rect: IRect,
    act: Act,
    tip: String,
}

/// Области щелчков и подсказок: верхняя панель и окно (в экранных координатах).
#[derive(Resource, Default)]
struct CourtHits {
    bar: Vec<Hit>,
    win: Vec<Hit>,
}

#[derive(Component)]
struct BarRoot;

#[derive(Component)]
struct WinContent;

#[derive(Component)]
struct CourtTip;

#[derive(Component)]
struct CourtTipBack;

pub struct CourtPlugin;

impl Plugin for CourtPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CourtUi>()
            .init_resource::<CourtHits>()
            .add_systems(Startup, start_court_loading)
            .add_systems(
                Update,
                (
                    finish_court_loading,
                    init_world_courts,
                    spawn_court_ui.run_if(resource_added::<CourtArt>),
                    court_time,
                    court_input,
                    rebuild_bar,
                    rebuild_window,
                    court_tooltip,
                )
                    .chain()
                    .after(super::ui::ui_clicks),
            );
    }
}

// ---------------------------------------------------------------------------------------------
// загрузка
// ---------------------------------------------------------------------------------------------

fn start_court_loading(mut commands: Commands, assets: Res<AssetServer>) {
    let handles = KnightSources::FILES
        .iter()
        .map(|f| assets.load(format!("data/{f}")))
        .collect();
    commands.insert_resource(CourtPending(handles));
}

fn nearest(assets: &AssetServer, path: &str) -> Handle<Image> {
    assets
        .load_builder()
        .with_settings(|s: &mut ImageLoaderSettings| s.sampler = ImageSampler::nearest())
        .load(path.to_owned())
}

fn finish_court_loading(
    mut commands: Commands,
    pending: Option<Res<CourtPending>>,
    assets: Res<AssetServer>,
    raw: Res<Assets<RawBytes>>,
) {
    let Some(pending) = pending else { return };
    for h in &pending.0 {
        if let Some(LoadState::Failed(err)) = assets.get_load_state(h) {
            error!("таблицы двора не загрузились: {err}");
            commands.remove_resource::<CourtPending>();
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
    commands.remove_resource::<CourtPending>();
    let kt = match KnightTables::from_sources(&KnightSources {
        skills: b[0],
        constants: b[1],
        spies: b[2],
        court: b[3],
    }) {
        Ok(t) => t,
        Err(e) => {
            error!("KnightTables: {e}");
            return;
        }
    };
    let court: Value = serde_json::from_slice(b[3]).unwrap_or(Value::Null);
    let atlas = &court["atlas"];
    let icon = atlas["icons"]
        .as_object()
        .map(|o| {
            o.iter()
                .filter_map(|(k, v)| {
                    let a: Vec<i32> = v
                        .as_array()?
                        .iter()
                        .filter_map(|x| x.as_i64().map(|n| n as i32))
                        .collect();
                    (a.len() == 4).then(|| (k.clone(), [a[0], a[1], a[2], a[3]]))
                })
                .collect()
        })
        .unwrap_or_default();
    let strs = |v: &Value| -> Vec<String> {
        v.as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|s| s.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default()
    };
    commands.insert_resource(CourtArt {
        portraits: nearest(&assets, "ui/court/portraits_normal.png"),
        large: nearest(&assets, "ui/court/portraits_large.png"),
        frames: nearest(&assets, "ui/court/frames.png"),
        actions: nearest(&assets, "ui/court/actions.png"),
        skills: nearest(&assets, "ui/court/skills.png"),
        icons: nearest(&assets, "ui/court/icons.png"),
        back: nearest(&assets, "ui/court/back.png"),
        icon,
        frame_kinds: strs(&atlas["frames"]["kinds"]),
        action_names: strs(&atlas["actions"]["names"]),
    });
    info!(
        "двор: {} навыков, {} миссий шпионов, {} регионов имён",
        kt.skills.len(),
        kt.missions.len(),
        kt.regions.len()
    );
    commands.insert_resource(KnightTablesRes(kt));
}

/// Имена и навыки королей — один раз, когда есть и мир, и таблицы двора.
fn init_world_courts(
    kt: Option<Res<KnightTablesRes>>,
    data: Option<Res<GameData>>,
    world: Option<ResMut<SimWorldRes>>,
    mut done: Local<bool>,
) {
    if *done {
        return;
    }
    let (Some(kt), Some(data), Some(mut world)) = (kt, data, world) else {
        return;
    };
    world.init_courts(&kt, &data.world);
    *done = true;
}

/// Контрразведка и прочее время двора (после тактов ядра).
fn court_time(
    tables: Option<Res<SimTablesRes>>,
    kt: Option<Res<KnightTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
) {
    let (Some(tables), Some(kt), Some(mut world)) = (tables, kt, world) else {
        return;
    };
    let w = world.bypass_change_detection();
    let n = w.events.len();
    w.court_update(&tables, &kt);
    if w.events.len() != n {
        world.set_changed();
    }
}

fn spawn_court_ui(mut commands: Commands, art: Res<CourtArt>) {
    commands.spawn((
        BarRoot,
        Transform::from_translation(virtual_to_world(Vec2::ZERO).extend(Z_HUD + 3.0)),
        Visibility::Inherited,
    ));
    // окно: прямоугольник для захвата мыши и закрытия — общий `UiWindow` (видимость — `ui::refresh_windows`)
    let root = commands
        .spawn((
            UiWindow {
                kind: WinKind::Court,
                rect: WIN,
                close: Some(CLOSE),
            },
            Transform::from_translation(
                virtual_to_world(Vec2::new(WIN.x as f32, WIN.y as f32))
                    .extend(Z_WINDOW + 2.0 * WinKind::ALL.len() as f32),
            ),
            Visibility::Hidden,
        ))
        .id();
    commands.spawn((
        ChildOf(root),
        Sprite::from_image(art.back.clone()),
        Anchor::TOP_LEFT,
        Transform::from_xyz(0.0, 0.0, 0.0),
    ));
    commands.spawn((
        ChildOf(root),
        WinContent,
        Transform::from_xyz(0.0, 0.0, 0.5),
        Visibility::Inherited,
    ));
    let tip = commands
        .spawn((
            CourtTip,
            Transform::from_xyz(0.0, 0.0, Z_TOOLTIP + 1.0),
            Visibility::Hidden,
        ))
        .id();
    commands.spawn((
        ChildOf(tip),
        CourtTipBack,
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

const TIP_W: f32 = 330.0;

// ---------------------------------------------------------------------------------------------
// рисование
// ---------------------------------------------------------------------------------------------

/// Рисует детей `parent` в координатах относительно `origin` (экран) и копит области щелчков.
struct Paint<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    parent: Entity,
    origin: (i32, i32),
    hits: Vec<Hit>,
}

impl Paint<'_, '_, '_> {
    fn sprite(&mut self, img: &Handle<Image>, src: [i32; 4], x: i32, y: i32, z: f32) {
        self.sprite_sized(img, src, x, y, None, z);
    }

    fn sprite_sized(
        &mut self,
        img: &Handle<Image>,
        src: [i32; 4],
        x: i32,
        y: i32,
        size: Option<Vec2>,
        z: f32,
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

    /// Рамка в 2 пикселя.
    fn outline(&mut self, color: Color, x: i32, y: i32, w: i32, h: i32, z: f32) {
        self.fill(color, x - 2, y - 2, w + 4, 2, z);
        self.fill(color, x - 2, y + h, w + 4, 2, z);
        self.fill(color, x - 2, y, 2, h, z);
        self.fill(color, x + w, y, 2, h, z);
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
        let mut t = BitmapText::new(s, font).color(color).align(align);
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
}

/// Место двора: рыцарь или чужой пленник.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Slot {
    Knight(KnightId),
    Prisoner(usize),
}

fn slots(w: &SimWorld, k: usize) -> Vec<Slot> {
    let c = &w.kingdoms[k].court;
    c.knights
        .keys()
        .map(|&id| Slot::Knight(id))
        .chain((0..c.prisoners.len()).map(Slot::Prisoner))
        .collect()
}

fn frame_kind(k: &Knight) -> &'static str {
    match k.special {
        Special::Pope => "pope",
        Special::Patriarch => "patriarch",
        Special::Crusader => "crusader",
        Special::None => profession_key(k.profession),
    }
}

/// Вариант рамки 0…5: у маршала — по уровню (каждые 3 уровня), у прочих — по звёздам (флаг
/// `FRAME_GRADE`: в оригинале 6 кадров рамки, правило выбора не замерено).
fn frame_cell(kt: &KnightTables, k: &Knight) -> i32 {
    if k.profession == Profession::Marshal {
        (kt.level_for_xp(k.xp) / 3).min(5) as i32
    } else {
        k.stars.min(5) as i32
    }
}

fn portrait_src(i: u16, large: bool) -> [i32; 4] {
    let (w, h) = if large { (86, 106) } else { (50, 63) };
    let i = i as i32;
    [(i % 32) * w, (i / 32) * h, w, h]
}

/// Портрет в рамке профессии (59 × 66) с отметками: корона, наместник, глаз, клетка; звёзды под рамкой.
#[allow(clippy::too_many_arguments)]
fn draw_slot(
    p: &mut Paint,
    art: &CourtArt,
    kt: &KnightTables,
    w: &SimWorld,
    k: usize,
    kn: &Knight,
    id: Option<KnightId>,
    prisoner: bool,
    x: i32,
    y: i32,
) {
    p.sprite(
        &art.portraits,
        portrait_src(kn.portrait, false),
        x + 5,
        y + 2,
        0.1,
    );
    let row = art.frame_row(frame_kind(kn));
    let c = frame_cell(kt, kn);
    p.sprite(
        &art.frames,
        [(c % 3) * 59, row * 132 + (c / 3) * 66, 59, 66],
        x,
        y,
        0.2,
    );
    if kn.royal_role.is_some() {
        let crown = if kn.royal_role == Some(crate::sim::court::RoyalRole::King) {
            "king_crown"
        } else {
            "prince_crown"
        };
        p.sprite(&art.icons, art.icon(crown), x + 1, y - 3, 0.3);
    }
    if let Some(id) = id {
        if w.governed_by(k, id).is_some() {
            let r = art.icon("governor");
            p.sprite_sized(
                &art.icons,
                r,
                x + 34,
                y + 40,
                Some(Vec2::new(26.0, 26.0)),
                0.3,
            );
        }
        if matches!(
            kn.task,
            Task::Infiltrating { .. } | Task::Infiltrated { .. }
        ) {
            p.sprite(&art.icons, art.icon("infiltrating"), x + 17, y + 44, 0.3);
        }
    }
    if prisoner || matches!(kn.task, Task::Imprisoned { .. }) {
        let r = art.icon("cage");
        p.sprite_sized(
            &art.icons,
            r,
            x + 3,
            y + 6,
            Some(Vec2::new(53.0, 54.0)),
            0.35,
        );
    }
    // звёзды образования под рамкой
    if kn.profession != Profession::Marshal && !prisoner {
        for s in 0..kn.stars.min(5) as i32 {
            p.sprite_sized(
                &art.icons,
                art.icon("star_gold"),
                x + 5 + s * 10,
                y + 64,
                Some(Vec2::new(10.0, 10.0)),
                0.4,
            );
        }
    }
}

fn kingdom_ru(data: &GameData, session: &Session, k: usize) -> String {
    session
        .setup(&data.world)
        .kingdoms
        .get(k)
        .map_or_else(|| "?".into(), |x| x.name.ru.clone())
}

fn province_ru(data: &GameData, id: crate::data::politmap::ProvinceId) -> String {
    data.world
        .province(id)
        .map_or_else(|| "?".into(), |p| p.name.ru.clone())
}

/// Город провинции по-русски (`eu_towns`); у провинций без города — имя провинции.
fn town_ru(kt: &KnightTables, data: &GameData, id: crate::data::politmap::ProvinceId) -> String {
    data.world
        .province(id)
        .and_then(|p| p.town.as_ref())
        .and_then(|t| kt.text(&format!("eu_towns;{}", t.to_lowercase())))
        .map_or_else(|| province_ru(data, id), str::to_owned)
}

/// Подсказка к месту: «граф Джехан, полководец» + строка состояния (`cmddescr`).
fn knight_tip(
    kt: &KnightTables,
    data: &GameData,
    session: &Session,
    w: &SimWorld,
    k: usize,
    id: KnightId,
    kn: &Knight,
) -> String {
    let head = format!("{}, {}", kt.full_name(kn), kt.work_title(kn, "base"));
    let gov = w.governed_by(k, id);
    let key = match kn.task {
        Task::Infiltrating { .. } => "cmddescr;s_inflitrating",
        Task::Infiltrated { .. } => "cmddescr;s_infiltrated",
        Task::Imprisoned { .. } => "cmddescr;pr_theirprisoner",
        Task::Court if gov.is_some() => "cmddescr;govern",
        Task::Court => match kn.profession {
            Profession::Spy => "cmddescr;s_idle",
            Profession::Merchant if w.kingdoms[k].routes.iter().any(|r| r.merchant == id) => {
                "cmddescr;t_trading"
            }
            _ => "cmddescr;idle",
        },
    };
    let target = match kn.task {
        Task::Infiltrating { target, .. } | Task::Infiltrated { target, .. } => Some(target),
        Task::Imprisoned { by } => Some(by),
        Task::Court => None,
    };
    let body = kt.knight_text(key, kn, |n, c| match n {
        "KINGDOM" => target.map(|t| spies::kingdom_case(data, session, w, t, c)),
        "REALM" => gov.map(|p| province_ru(data, p)),
        "TOWN" => gov.map(|p| town_ru(kt, data, p)),
        other => spies::puppet_tag(w, kt, data, session, k, id, other, c),
    });
    match body {
        Some(b) => format!("{head}\n{b}"),
        None => head,
    }
}

#[allow(clippy::too_many_arguments)]
fn rebuild_bar(
    mut commands: Commands,
    art: Option<Res<CourtArt>>,
    kt: Option<Res<KnightTablesRes>>,
    world: Option<Res<SimWorldRes>>,
    data: Option<Res<GameData>>,
    session: Option<Res<Session>>,
    ui: Res<CourtUi>,
    root: Option<Single<Entity, With<BarRoot>>>,
    mut hits: ResMut<CourtHits>,
) {
    let (Some(art), Some(kt), Some(world), Some(data), Some(session), Some(root)) =
        (art, kt, world, data, session, root)
    else {
        return;
    };
    if !(world.is_changed() || ui.is_changed() || art.is_added() || kt.is_added()) {
        return;
    }
    let Some(k) = world.player else { return };
    let root = *root;
    commands.entity(root).despawn_children();
    let mut p = Paint {
        commands: &mut commands,
        parent: root,
        origin: (0, 0),
        hits: Vec::new(),
    };
    let list = slots(&world, k);
    for i in 0..COURT_SLOTS {
        let x = BAR.x + i as i32 * SLOT_STEP;
        let y = BAR.y;
        match list.get(i) {
            Some(&Slot::Knight(id)) => {
                let kn = world.kingdoms[k].court.get(id).unwrap();
                draw_slot(&mut p, &art, &kt, &world, k, kn, Some(id), false, x, y);
                if ui.sel == Some(Sel::Knight(id)) {
                    p.outline(SEL, x + 1, y + 1, 57, 64, 0.5);
                }
                let tip = knight_tip(&kt, &data, &session, &world, k, id, kn);
                p.hit(x, y, 59, 74, Act::Bar(i), tip);
            }
            Some(&Slot::Prisoner(pi)) => {
                let pr = &world.kingdoms[k].court.prisoners[pi];
                draw_slot(&mut p, &art, &kt, &world, k, &pr.knight, None, true, x, y);
                let tip = format!(
                    "{}\n{}",
                    kt.full_name(&pr.knight),
                    kt.knight_text("cmddescr;pr_ourprisoner", &pr.knight, |_, _| None)
                        .unwrap_or_default()
                );
                p.hit(x, y, 59, 74, Act::Bar(i), tip);
            }
            None => {
                let tip = kt
                    .text("ui_help;noble_place")
                    .unwrap_or("Свободное место")
                    .to_owned()
                    + "\nЩелкните, чтобы нанять рыцаря (1000 золотых).";
                p.hit(x, y, 59, 74, Act::Bar(i), tip);
            }
        }
    }
    hits.bar = p.hits;
}

/// Кнопка-действие 33 × 33 из атласа `actions.png` (состояния: обычная, наведение, нажата, недоступна).
#[allow(clippy::too_many_arguments)]
fn action_button(
    p: &mut Paint,
    art: &CourtArt,
    name: &str,
    x: i32,
    y: i32,
    enabled: bool,
    act: Act,
    tip: String,
) {
    let Some(row) = art.action_row(name) else {
        return;
    };
    let state = if enabled { 0 } else { 3 };
    p.sprite(&art.actions, [state * 33, row * 33, 33, 33], x, y, 0.3);
    p.hit(x, y, 33, 33, if enabled { act } else { Act::Tip }, tip);
}

/// Текстовая кнопка на тёмной плашке.
#[allow(clippy::too_many_arguments)]
fn text_button(
    p: &mut Paint,
    label: &str,
    x: i32,
    y: i32,
    w: i32,
    enabled: bool,
    act: Act,
    tip: &str,
) {
    let bg = if enabled {
        Color::srgb(0.30, 0.20, 0.10)
    } else {
        Color::srgb(0.45, 0.42, 0.38)
    };
    p.fill(bg, x, y, w, 24, 0.2);
    p.outline(Color::srgb(0.62, 0.48, 0.22), x, y, w, 24, 0.25);
    p.text(
        label,
        "mon_cor_14",
        if enabled {
            GOLD
        } else {
            Color::srgb(0.8, 0.78, 0.72)
        },
        x,
        y + 4,
        Some(w as f32),
        Align::Center,
    );
    p.hit(x, y, w, 24, if enabled { act } else { Act::Tip }, tip);
}

fn order_tip(
    kt: &KnightTables,
    kn: &Knight,
    order: &str,
    extra: &dyn Fn(&str, &str) -> Option<String>,
) -> String {
    // в 1.05 у части приказов вместо подсказки заглушка «TBD ?»
    let real = |t: String| (!t.is_empty() && !t.starts_with("TBD")).then_some(t);
    let head = kt
        .knight_text(&format!("ui_help;{order}"), kn, extra)
        .and_then(real)
        .unwrap_or_else(|| order_fallback(order).to_owned());
    match kt
        .knight_text(&format!("ui_help;{order}_d"), kn, extra)
        .and_then(real)
    {
        Some(d) => format!("{head}\n{d}"),
        None => head,
    }
}

/// Название приказа, если в текстах игры его нет.
fn order_fallback(order: &str) -> &str {
    match order {
        "imprison" => "Заключить в темницу",
        o => o,
    }
}

/// Почему приказ пока не работает (очередь задач).
fn pending_reason(order: &str) -> Option<&'static str> {
    Some(match order {
        "goto" | "withdraw" => "Будет с армиями на карте (Q14).",
        "preach_crusade" | "excomunicate" | "convert" | "adopt" | "get_out_of_my_court" => {
            "Будет с религией (Q12)."
        }
        "trade" => "Будет с дипломатией: выбор торгового партнёра (Q11).",
        "imprison" => "В версии 1.05 не работает («TBD»).",
        _ => return None,
    })
}

#[allow(clippy::too_many_arguments)]
fn rebuild_window(
    mut commands: Commands,
    art: Option<Res<CourtArt>>,
    kt: Option<Res<KnightTablesRes>>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<Res<SimWorldRes>>,
    data: Option<Res<GameData>>,
    session: Option<Res<Session>>,
    open: Res<OpenWindows>,
    ui: Res<CourtUi>,
    content: Option<Single<Entity, With<WinContent>>>,
    mut hits: ResMut<CourtHits>,
) {
    let (Some(art), Some(kt), Some(tables), Some(world), Some(data), Some(session), Some(content)) =
        (art, kt, tables, world, data, session, content)
    else {
        return;
    };
    if !open.is_open(WinKind::Court) {
        if !hits.win.is_empty() {
            hits.win.clear();
        }
        return;
    }
    if !(open.is_changed() || world.is_changed() || ui.is_changed() || session.is_changed()) {
        return;
    }
    let Some(k) = world.player else { return };
    let root = *content;
    commands.entity(root).despawn_children();
    let mut p = Paint {
        commands: &mut commands,
        parent: root,
        origin: (WIN.x, WIN.y),
        hits: Vec::new(),
    };
    let w = &**world;
    let court = &w.kingdoms[k].court;
    // заголовок
    p.text(
        format!("Королевский двор — {}", kingdom_ru(&data, &session, k)),
        "old_eng_18",
        GOLD,
        0,
        13,
        Some(WIN.w as f32),
        Align::Center,
    );
    p.text("×", "old_eng_18", GOLD, WIN.w - 30, 10, None, Align::Left);
    // сетка мест 3 × 3
    p.text(
        format!("Места при дворе: {} из {}", court.occupied(), COURT_SLOTS),
        "mon_cor_14",
        INK_SOFT,
        24,
        50,
        None,
        Align::Left,
    );
    let list = slots(w, k);
    for i in 0..COURT_SLOTS {
        let (cx, cy) = (24 + (i as i32 % 3) * 76, 72 + (i as i32 / 3) * 84);
        match list.get(i) {
            Some(&Slot::Knight(id)) => {
                let kn = court.get(id).unwrap();
                draw_slot(&mut p, &art, &kt, w, k, kn, Some(id), false, cx, cy);
                if ui.sel == Some(Sel::Knight(id)) && ui.mode == Mode::Card {
                    p.outline(SEL, cx + 1, cy + 1, 57, 64, 0.5);
                }
                let tip = knight_tip(&kt, &data, &session, w, k, id, kn);
                p.hit(cx, cy, 59, 74, Act::Select(Sel::Knight(id)), tip);
            }
            Some(&Slot::Prisoner(pi)) => {
                let pr = &court.prisoners[pi];
                draw_slot(&mut p, &art, &kt, w, k, &pr.knight, None, true, cx, cy);
                if ui.sel == Some(Sel::Prisoner(pi)) && ui.mode == Mode::Card {
                    p.outline(SEL, cx + 1, cy + 1, 57, 64, 0.5);
                }
                p.hit(
                    cx,
                    cy,
                    59,
                    74,
                    Act::Select(Sel::Prisoner(pi)),
                    kt.full_name(&pr.knight),
                );
            }
            None => {
                p.fill(Color::srgba(0.25, 0.2, 0.15, 0.25), cx, cy, 59, 66, 0.1);
                p.text(
                    "+",
                    "old_eng_18",
                    INK_SOFT,
                    cx,
                    cy + 22,
                    Some(59.0),
                    Align::Center,
                );
                p.hit(
                    cx,
                    cy,
                    59,
                    66,
                    Act::HireMode,
                    kt.text("ui_help;noble_place")
                        .unwrap_or("Свободное место")
                        .to_owned()
                        + "\nЩелкните, чтобы нанять рыцаря.",
                );
            }
        }
    }
    // отозванная королевская семья
    let ry = 330;
    if !court.reserve.is_empty() {
        p.text(
            "Вне двора:",
            "mon_cor_14",
            INK_SOFT,
            24,
            ry,
            None,
            Align::Left,
        );
        for (ri, kn) in court.reserve.iter().enumerate() {
            let x = 24 + ri as i32 * 56;
            p.sprite(
                &art.portraits,
                portrait_src(kn.portrait, false),
                x,
                ry + 20,
                0.1,
            );
            if ui.sel == Some(Sel::Reserve(ri)) {
                p.outline(SEL, x, ry + 20, 50, 63, 0.5);
            }
            p.hit(
                x,
                ry + 20,
                50,
                63,
                Act::Select(Sel::Reserve(ri)),
                kt.full_name(kn),
            );
        }
    }
    // найм
    let can_hire = !court.is_full();
    text_button(
        &mut p,
        "Нанять рыцаря",
        24,
        470,
        220,
        can_hire,
        Act::HireMode,
        if can_hire {
            "Новый рыцарь при дворе: 1000 золотых."
        } else {
            "Все девять мест заняты."
        },
    );
    spies::spies_button(&mut p);
    // правая часть
    match (ui.mode, ui.sel) {
        (Mode::Hire, _) => draw_hire(&mut p, &art, &kt, &tables, w, &data, &session, &ui, k),
        (Mode::Spies, _) => spies::draw_spies(&mut p, &art, &kt, w, &data, &session, k, &ui),
        (Mode::Card, Some(Sel::Knight(id))) if court.get(id).is_some() => {
            draw_card(&mut p, &art, &kt, &tables, w, &data, &session, k, id)
        }
        (Mode::Card, Some(Sel::Prisoner(pi))) if pi < court.prisoners.len() => {
            draw_prisoner(&mut p, &art, &kt, &tables, w, &data, &session, k, pi)
        }
        (Mode::Card, Some(Sel::Reserve(ri))) if ri < court.reserve.len() => {
            draw_reserve(&mut p, &art, &kt, w, k, ri)
        }
        _ => {
            p.text(
                "Выберите рыцаря слева или наймите нового.",
                "mon_cor_14",
                INK_SOFT,
                280,
                60,
                Some(450.0),
                Align::Left,
            );
        }
    }
    if !ui.msg.is_empty() {
        p.text(
            ui.msg.clone(),
            "mon_cor_14",
            INK_RED,
            280,
            508,
            Some(450.0),
            Align::Left,
        );
    }
    hits.win = p.hits;
}

const RX: i32 = 280;

/// Большой портрет с рамкой и имя.
fn draw_head(p: &mut Paint, art: &CourtArt, kt: &KnightTables, kn: &Knight, sub: String) {
    p.sprite(&art.large, portrait_src(kn.portrait, true), RX + 6, 56, 0.1);
    p.sprite_sized(
        &art.icons,
        art.icon("frame_large"),
        RX,
        48,
        Some(Vec2::new(98.0, 121.0)),
        0.2,
    );
    p.text(
        kt.full_name(kn),
        "old_eng_18",
        INK,
        RX + 110,
        52,
        Some(340.0),
        Align::Left,
    );
    p.text(
        sub,
        "mon_cor_14",
        INK_SOFT,
        RX + 110,
        78,
        Some(340.0),
        Align::Left,
    );
}

fn stars_row(p: &mut Paint, art: &CourtArt, stars: u8, x: i32, y: i32) {
    for s in 0..5 {
        let icon = if s < stars { "star_gold" } else { "star_grey" };
        p.sprite(&art.icons, art.icon(icon), x + s as i32 * 16, y, 0.3);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_card(
    p: &mut Paint,
    art: &CourtArt,
    kt: &KnightTables,
    t: &crate::sim::SimTables,
    w: &SimWorld,
    data: &GameData,
    session: &Session,
    k: usize,
    id: KnightId,
) {
    let kn = w.kingdoms[k].court.get(id).unwrap();
    let mut sub = kt.work_title(kn, "cap");
    if kn.royal {
        sub += " · королевская семья";
    }
    draw_head(p, art, kt, kn, sub);
    let status = knight_tip(kt, data, session, w, k, id, kn);
    let status = status.split_once('\n').map_or("", |(_, b)| b).to_owned();
    let mut y = 100;
    if kn.profession == Profession::Marshal {
        let lvl = kt.level_for_xp(kn.xp);
        let next = kt.xp_for_level(lvl + 1);
        p.text(
            format!(
                "Уровень {lvl} · опыт {} / {}",
                kn.xp,
                if lvl >= 18 { kn.xp } else { next }
            ),
            "mon_cor_14",
            INK,
            RX + 110,
            y,
            None,
            Align::Left,
        );
        y += 20;
    } else {
        stars_row(p, art, kn.stars, RX + 110, y + 2);
        p.hit(
            RX + 110,
            y,
            80,
            16,
            Act::Tip,
            format!("Образование: {} из 5", kn.stars),
        );
        y += 20;
    }
    p.text(
        status,
        "arial_10",
        INK_SOFT,
        RX + 110,
        y + 2,
        Some(340.0),
        Align::Left,
    );

    // навыки маршала
    let mut by = 186;
    if kn.profession == Profession::Marshal {
        p.text("Навыки", "mon_cor_14", INK, RX, by, None, Align::Left);
        for i in 0..MAX_SKILLS {
            let x = RX + i as i32 * 76;
            match kn.skills.get(i) {
                Some(&(s, l)) => {
                    let col = s.index() as i32;
                    p.sprite(
                        &art.skills,
                        [col * 69, (l.clamp(1, 3) as i32 - 1) * 57, 69, 57],
                        x,
                        by + 20,
                        0.2,
                    );
                    let name = &kt.skill(s).name;
                    let tip = format!("{name} (уровень {l})\n{}", skill_tooltip(kt, s, l));
                    p.hit(x, by + 20, 69, 57, Act::Tip, tip);
                }
                None => {
                    p.sprite(&art.skills, [23 * 69, 0, 69, 57], x, by + 20, 0.2);
                }
            }
        }
        by += 84;
        let points = w.skill_points(kt, k, id);
        if points > 0 {
            p.text(
                format!("Новый уровень! Выберите навык (свободных уровней: {points}):"),
                "mon_cor_14",
                INK_RED,
                RX,
                by,
                Some(450.0),
                Align::Left,
            );
            for (i, s) in w.skill_choices(kt, k, id).into_iter().enumerate() {
                let x = RX + i as i32 * 60;
                let lvl = kn.skill_level(s);
                p.sprite_sized(
                    &art.skills,
                    [
                        s.index() as i32 * 69,
                        lvl.min(MAX_SKILL_LEVEL - 1) as i32 * 57,
                        69,
                        57,
                    ],
                    x,
                    by + 20,
                    Some(Vec2::new(52.0, 43.0)),
                    0.2,
                );
                let name = &kt.skill(s).name;
                let what = if lvl == 0 {
                    "новый навык".to_owned()
                } else {
                    format!("уровень {} → {}", lvl, lvl + 1)
                };
                let tip = format!("{name}: {what}\n{}", skill_tooltip(kt, s, lvl + 1));
                p.hit(x, by + 20, 52, 43, Act::Learn(s), tip);
            }
        }
    } else if !matches!(kn.profession, Profession::Spy) {
        // наместник
        let gov = w.governed_by(k, id);
        let head = match gov {
            Some(pid) => format!("Наместник провинции {}", province_ru(data, pid)),
            None => "Не наместник. Бонусы наместника по звёздам:".to_owned(),
        };
        p.text(head, "mon_cor_14", INK, RX, by, Some(450.0), Align::Left);
        let mut ly = by + 20;
        for line in governor_bonus_lines(t, kn.profession) {
            let active = gov.is_some() && line.star <= kn.stars;
            let color = if active { INK } else { INK_SOFT };
            // «N★»: звезды нет в шрифтах — значок из атласа
            p.text(
                line.star.to_string(),
                "arial_10",
                color,
                RX + 6,
                ly,
                None,
                Align::Left,
            );
            p.sprite_sized(
                &art.icons,
                art.icon(if active { "star_gold" } else { "star_grey" }),
                RX + 14,
                ly,
                Some(Vec2::new(11.0, 11.0)),
                0.3,
            );
            p.text(
                line.text,
                "arial_10",
                color,
                RX + 30,
                ly,
                Some(420.0),
                Align::Left,
            );
            ly += 14;
        }
    }

    // приказы
    let orders: Vec<String> = spies::card_orders(w, kt, k, id, kn);
    let sel_prov = session.selected;
    let sel_owner = sel_prov
        .and_then(|pid| w.province(pid))
        .and_then(|p| p.owner);
    let extra = |n: &str, c: &str| -> Option<String> {
        match n {
            "KINGDOM" => sel_owner.map(|o| spies::kingdom_case(data, session, w, o, c)),
            "REALM" => sel_prov.map(|pid| province_ru(data, pid)),
            "TOWN" => sel_prov.map(|pid| town_ru(kt, data, pid)),
            other => spies::puppet_tag(w, kt, data, session, k, id, other, c),
        }
    };
    let gov = w.governed_by(k, id);
    let trading = w.kingdoms[k].routes.iter().any(|r| r.merchant == id);
    let abroad = matches!(
        kn.task,
        Task::Infiltrating { .. } | Task::Infiltrated { .. }
    );
    p.text("Приказы", "mon_cor_14", INK, RX, 444, None, Align::Left);
    for (i, o) in orders.iter().enumerate() {
        let x = RX + i as i32 * 38;
        let mut tip = order_tip(kt, kn, o, &extra);
        let enabled = match o.as_str() {
            "exile" => !kn.royal,
            "back_to_court" => {
                if kn.royal {
                    tip += "\nКороль и принцы отзываются из двора и могут быть назначены снова.";
                    kn.at_court()
                } else {
                    gov.is_some() || trading || abroad
                }
            }
            "educate" => match kt.educate_cost(kn) {
                Some(c) => {
                    tip += &format!(
                        "\nЦена: {c} книг (в казне {}).",
                        w.kingdoms[k].treasury.books
                    );
                    !matches!(kn.task, Task::Imprisoned { .. })
                }
                None => {
                    tip += "\nОбразование уже полное (5 звёзд).";
                    false
                }
            },
            "assign_governor" => {
                let ok = can_govern(kn)
                    && sel_prov
                        .is_some_and(|pid| w.province(pid).is_some_and(|p| p.owner == Some(k)));
                if !ok {
                    tip += "\nВыберите на карте свою провинцию.";
                }
                ok
            }
            "take_governor" => gov.is_some(),
            "stop_trade" => trading,
            "infiltrate_spy" => {
                let ok = kn.at_court() && sel_owner.is_some_and(|o| o != k);
                if !ok {
                    tip += "\nВыберите на карте провинцию чужой державы.";
                }
                ok
            }
            "defiltrate_spy" => abroad,
            "abandon_prisoner" | "offer_ransom_prisoner" => {
                matches!(kn.task, Task::Imprisoned { .. })
            }
            other => {
                if let Some((ok, extra)) = spies::order_state(w, t, kt, session, k, id, other) {
                    tip += &extra;
                    ok
                } else {
                    if let Some(r) = pending_reason(other) {
                        tip += &format!("\n{r}");
                    }
                    false
                }
            }
        };
        action_button(p, art, o, x, 464, enabled, Act::Order(o.clone()), tip);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_prisoner(
    p: &mut Paint,
    art: &CourtArt,
    kt: &KnightTables,
    t: &crate::sim::SimTables,
    w: &SimWorld,
    data: &GameData,
    session: &Session,
    k: usize,
    pi: usize,
) {
    let pr = &w.kingdoms[k].court.prisoners[pi];
    let who = match (pr.revealed, pr.origin) {
        (true, Some((o, _))) => format!("Пленник из державы {}", kingdom_ru(data, session, o)),
        (_, None) => "Пленник: держава от него отказалась".to_owned(),
        (false, _) => "Пленник: откуда он — неизвестно".to_owned(),
    };
    draw_head(p, art, kt, &pr.knight, who);
    let what = if pr.spy {
        "Пойман как шпион."
    } else {
        "Взят в плен в бою."
    };
    p.text(
        what,
        "mon_cor_14",
        INK_SOFT,
        RX + 110,
        100,
        Some(340.0),
        Align::Left,
    );
    let price = w.spy_ransom_price(t, kt, pr);
    let tortured = w.tortures_of(k, pi);
    p.text(
        format!(
            "Выкуп: {price} золотых\nПыток: {tortured} из 10. Смерть 9,9 % (10-я — наверняка){}",
            if w.prisoner_is_disguise(pr) {
                ", признание 29,7 %"
            } else {
                ""
            }
        ),
        "mon_cor_14",
        INK,
        RX + 110,
        120,
        None,
        Align::Left,
    );
    p.text("Приказы", "mon_cor_14", INK, RX, 444, None, Align::Left);
    let known = pr.revealed && pr.origin.is_some();
    for (i, o) in kt.prisoner_orders().iter().enumerate() {
        let mut tip = order_tip(kt, &pr.knight, o, &|_, _| None);
        let enabled = match o.as_str() {
            "declare_war_prisoner" => {
                let ok = known && !pr.origin.is_some_and(|(o, _)| w.at_war(k, o));
                if !ok {
                    tip += "\nНеизвестно, откуда пленник (или уже война).";
                }
                ok
            }
            "ask_ransom_prisoner" => {
                if !known {
                    tip += "\nНеизвестно, к кому обращаться за выкупом.";
                }
                known
            }
            _ => true,
        };
        action_button(
            p,
            art,
            o,
            RX + i as i32 * 38,
            464,
            enabled,
            Act::Order(o.clone()),
            tip,
        );
    }
}

fn draw_reserve(
    p: &mut Paint,
    art: &CourtArt,
    kt: &KnightTables,
    w: &SimWorld,
    k: usize,
    ri: usize,
) {
    let kn = &w.kingdoms[k].court.reserve[ri];
    draw_head(p, art, kt, kn, "Королевская семья, вне двора".into());
    let free = !w.kingdoms[k].court.is_full();
    p.text(
        "Назначить ко двору (опыт и навыки сохраняются):",
        "mon_cor_14",
        INK,
        RX,
        186,
        Some(450.0),
        Align::Left,
    );
    for (i, prof) in Profession::ALL.into_iter().enumerate() {
        let name = format!("promote_{}", profession_key(prof));
        let tip = kt
            .text(&format!("ui_help;{name}"))
            .unwrap_or(&name)
            .replace("Нанять", "Назначить");
        let tip = if free {
            tip
        } else {
            format!("{tip}\nВсе места заняты.")
        };
        action_button(
            p,
            art,
            &name,
            RX + i as i32 * 40,
            210,
            free,
            Act::Assign(ri, prof),
            tip,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_hire(
    p: &mut Paint,
    art: &CourtArt,
    kt: &KnightTables,
    t: &crate::sim::SimTables,
    w: &SimWorld,
    data: &GameData,
    session: &Session,
    ui: &CourtUi,
    k: usize,
) {
    let cost = hire_cost(t, ui.hire);
    p.text(
        format!("Нанять рыцаря — {cost} золотых"),
        "old_eng_18",
        INK,
        RX,
        52,
        Some(450.0),
        Align::Left,
    );
    // профессии
    for (i, prof) in Profession::ALL.into_iter().enumerate() {
        let name = format!("promote_{}", profession_key(prof));
        let x = RX + i as i32 * 42;
        if let Some(row) = art.action_row(&name) {
            let state = if prof == ui.hire { 2 } else { 0 };
            p.sprite(&art.actions, [state * 33, row * 33, 33, 33], x, 80, 0.3);
        }
        if prof == ui.hire {
            p.outline(SEL, x, 80, 33, 33, 0.4);
        }
        let tip = format!(
            "{} ({cost})\n{}",
            kt.text(&format!("ui_help;{name}")).unwrap_or(&name),
            kt.text(&format!("ui_help;{name}_d")).unwrap_or("")
        );
        p.hit(x, 80, 33, 33, Act::HireProf(prof), tip);
    }
    // жалованье: лестница кумулятивная, торговцы бесплатны (Q23b)
    let n = w.kingdoms[k].court.paid_count(ui.hire);
    let wage = if ui.hire == Profession::Merchant && !w.config.traders_pay_wages {
        "Жалованья нет (торговцы бесплатны).".to_owned()
    } else {
        let (a, b) = (wage_for(t, ui.hire, n), wage_for(t, ui.hire, n + 1));
        format!(
            "Жалованье {} за такт: было {a}, станет {b} (+{}).",
            kt.title(profession_key(ui.hire), "gen"),
            b - a
        )
    };
    p.text(wage, "mon_cor_14", INK, RX, 122, Some(450.0), Align::Left);
    let own_sel = session
        .selected
        .filter(|pid| w.province(*pid).is_some_and(|p| p.owner == Some(k)));
    let place = own_sel
        .or(w.kingdoms[k].capital)
        .map_or_else(|| "—".to_owned(), |pid| province_ru(data, pid));
    p.text(
        format!("Появится в провинции: {place}"),
        "mon_cor_14",
        INK_SOFT,
        RX,
        142,
        Some(450.0),
        Align::Left,
    );
    // кандидаты
    let cands = w.hire_candidates(kt, k, ui.hire, own_sel);
    for (i, c) in cands.iter().enumerate() {
        let x = RX + i as i32 * 150;
        let y = 170;
        p.sprite(
            &art.large,
            portrait_src(c.portrait, true),
            x + 6,
            y + 6,
            0.1,
        );
        if i == ui.pick {
            p.outline(SEL, x + 6, y + 6, 86, 106, 0.4);
        }
        let mut kn = Knight::new(ui.hire, c.stars);
        kn.name = c.name.clone();
        kn.title = c.title.clone();
        p.text(
            kt.full_name(&kn),
            "mon_cor_14",
            INK,
            x,
            y + 118,
            Some(140.0),
            Align::Left,
        );
        p.hit(
            x + 6,
            y + 6,
            86,
            106,
            Act::Pick(i),
            format!("{}: выбрать", kt.full_name(&kn)),
        );
    }
    let court = &w.kingdoms[k].court;
    let gold = w.kingdoms[k].treasury.gold;
    let ok = !court.is_full() && gold >= cost;
    let why = if court.is_full() {
        "Все девять мест заняты.".to_owned()
    } else if gold < cost {
        format!("Не хватает золота: нужно {cost}, в казне {gold}.")
    } else {
        format!("Нанять за {cost} золотых.")
    };
    text_button(
        p,
        &format!("Нанять ({cost})"),
        RX,
        464,
        160,
        ok,
        Act::Hire,
        &why,
    );
}

// ---------------------------------------------------------------------------------------------
// ввод
// ---------------------------------------------------------------------------------------------

fn err_text(e: &ActionError) -> String {
    match e {
        ActionError::NoGold { need } => format!("Не хватает золота: нужно {need}."),
        ActionError::NoBooks { need } => format!("Не хватает книг: нужно {need}."),
        ActionError::CourtFull => "Все девять мест заняты.".into(),
        ActionError::WrongProfession => "Этому рыцарю такой приказ не подходит.".into(),
        ActionError::Busy => "Рыцарь занят.".into(),
        ActionError::MaxLevel => "Уже максимум.".into(),
        ActionError::AtWar => "Уже война.".into(),
        e => format!("Нельзя: {e:?}"),
    }
}

#[allow(clippy::too_many_arguments)]
fn court_input(
    buttons: Res<ButtonInput<MouseButton>>,
    pointer: Res<UiPointer>,
    hits: Res<CourtHits>,
    kt: Option<Res<KnightTablesRes>>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    session: Option<Res<Session>>,
    mut open: ResMut<OpenWindows>,
    mut ui: ResMut<CourtUi>,
    scene: Option<Res<super::battle_view::Scene>>,
) {
    // боевой вид закрывает рамку с полоской двора (Q25)
    if !buttons.just_pressed(MouseButton::Left) || scene.is_some_and(|s| s.battle.is_some()) {
        return;
    }
    let (Some(kt), Some(tables), Some(mut world), Some(session)) = (kt, tables, world, session)
    else {
        return;
    };
    let Some(v) = pointer.cursor else { return };
    let in_win = open.is_open(WinKind::Court) && WIN.contains(v.x, v.y);
    let list = if in_win {
        &hits.win
    } else if BAR.contains(v.x, v.y) {
        &hits.bar
    } else {
        return;
    };
    let Some(hit) = list.iter().find(|h| h.rect.contains(v.x, v.y)).cloned() else {
        return;
    };
    let Some(k) = world.player else { return };
    let t = &tables.0;
    let res: Result<String, ActionError> = match hit.act {
        Act::Tip => return,
        Act::Bar(i) => {
            let sl = slots(&world, k);
            match sl.get(i) {
                Some(&Slot::Knight(id)) => {
                    ui.sel = Some(Sel::Knight(id));
                    ui.mode = Mode::Card;
                }
                Some(&Slot::Prisoner(pi)) => {
                    ui.sel = Some(Sel::Prisoner(pi));
                    ui.mode = Mode::Card;
                }
                None => {
                    ui.mode = Mode::Hire;
                    ui.pick = 0;
                }
            }
            ui.msg.clear();
            open.open(WinKind::Court);
            return;
        }
        Act::Select(s) => {
            ui.sel = Some(s);
            ui.mode = Mode::Card;
            ui.msg.clear();
            return;
        }
        Act::HireMode => {
            ui.mode = Mode::Hire;
            ui.pick = 0;
            ui.msg.clear();
            return;
        }
        Act::SpiesMode => {
            ui.mode = Mode::Spies;
            ui.msg.clear();
            return;
        }
        Act::HireProf(p) => {
            ui.hire = p;
            ui.pick = 0;
            ui.msg.clear();
            return;
        }
        Act::Pick(i) => {
            ui.pick = i;
            return;
        }
        Act::Hire => {
            let prov = session
                .selected
                .filter(|pid| world.province(*pid).is_some_and(|p| p.owner == Some(k)));
            let (prof, pick) = (ui.hire, ui.pick);
            world.hire_knight(t, &kt, k, prof, pick, prov).map(|id| {
                ui.sel = Some(Sel::Knight(id));
                ui.mode = Mode::Card;
                "Рыцарь нанят.".to_owned()
            })
        }
        Act::Learn(s) => match ui.sel {
            Some(Sel::Knight(id)) => world
                .learn_skill(&kt, k, id, s)
                .map(|l| format!("{}: уровень {l}.", kt.skill(s).name)),
            _ => return,
        },
        Act::Assign(ri, prof) => world.assign_royal(t, k, ri, prof).map(|id| {
            ui.sel = Some(Sel::Knight(id));
            "Назначен ко двору.".to_owned()
        }),
        Act::Order(o) => match ui.sel {
            Some(Sel::Knight(id)) => order(&mut world, t, &kt, &session, k, id, &o, &mut ui),
            Some(Sel::Prisoner(pi)) => prisoner_order(&mut world, t, &kt, k, pi, &o, &mut ui),
            _ => return,
        },
    };
    ui.msg = match res {
        Ok(s) => s,
        Err(e) => err_text(&e),
    };
}

#[allow(clippy::too_many_arguments)]
fn order(
    w: &mut SimWorld,
    t: &crate::sim::SimTables,
    kt: &KnightTables,
    session: &Session,
    k: usize,
    id: KnightId,
    o: &str,
    ui: &mut CourtUi,
) -> Result<String, ActionError> {
    let royal = w.kingdoms[k].court.get(id).is_some_and(|kn| kn.royal);
    match o {
        "exile" => w.exile(t, k, id).map(|_| {
            ui.sel = None;
            "Рыцарь покинул двор.".to_owned()
        }),
        "back_to_court" if royal => w.recall_royal(t, k, id).map(|_| {
            ui.sel = Some(Sel::Reserve(w.kingdoms[k].court.reserve.len() - 1));
            "Отозван из двора.".to_owned()
        }),
        "back_to_court" => w
            .back_to_court(t, k, id)
            .map(|_| "Вернулся ко двору.".to_owned()),
        "educate" => w
            .educate(t, kt, k, id)
            .map(|s| format!("Образование: {s} из 5.")),
        "assign_governor" => {
            let pid = session.selected.ok_or(ActionError::NoProvince)?;
            w.appoint_governor(t, pid, Some(id))
                .map(|_| "Назначен наместником.".to_owned())
        }
        "take_governor" => {
            let pid = w.governed_by(k, id).ok_or(ActionError::NothingToDo)?;
            w.appoint_governor(t, pid, None)
                .map(|_| "Снят с наместничества.".to_owned())
        }
        "stop_trade" => w
            .stop_trade(t, k, id)
            .map(|_| "Торговля остановлена.".to_owned()),
        "infiltrate_spy" => {
            let pid = session.selected.ok_or(ActionError::NoProvince)?;
            let target = w
                .province(pid)
                .and_then(|p| p.owner)
                .ok_or(ActionError::NotOwner)?;
            // Q13: повторная засылка ко двору, где шпион уже попадался, — арест 74 % (Q23e)
            w.send_spy(t, k, id, target).map(|ok| {
                if ok {
                    "Шпион отправился ко двору чужой державы.".to_owned()
                } else {
                    "Шпиона схватили на месте за прежние преступления!".to_owned()
                }
            })
        }
        "defiltrate_spy" => w.defiltrate(t, k, id).map(|_| "Шпион отозван.".to_owned()),
        "offer_ransom_prisoner" => w
            .spy_offer_ransom(t, kt, k, id)
            .map(|g| format!("Выкуплен за {g} золотых.")),
        "abandon_prisoner" => w.abandon_prisoner(t, k, id).map(|_| {
            ui.sel = None;
            "Вы отказались от пленника.".to_owned()
        }),
        other => spies::run_order(w, t, kt, session, k, id, other)
            .unwrap_or(Err(ActionError::NothingToDo)),
    }
}

fn prisoner_order(
    w: &mut SimWorld,
    t: &crate::sim::SimTables,
    kt: &KnightTables,
    k: usize,
    pi: usize,
    o: &str,
    ui: &mut CourtUi,
) -> Result<String, ActionError> {
    let before = w.kingdoms[k].court.prisoners.len();
    let r = match o {
        // Q13: пытка и выкуп по замерам Q23e (`spy_torture`, `spy_ask_ransom`)
        "torture_prisoner" => w.spy_torture(t, k, pi).map(|r| match r {
            (true, _) => "Пленник умер под пыткой.".to_owned(),
            (false, true) => "Пленник признался.".to_owned(),
            (false, false) => "Пленник молчит.".to_owned(),
        }),
        "declare_war_prisoner" => w
            .declare_war_prisoner(t, k, pi)
            .map(|_| "Война объявлена.".to_owned()),
        "ask_ransom_prisoner" => w
            .spy_ask_ransom(t, kt, k, pi)
            .map(|g| format!("Получен выкуп: {g} золотых.")),
        "free_prisoner" => w
            .free_prisoner(t, k, pi)
            .map(|_| "Пленник отпущен.".to_owned()),
        "execute_prisoner" => w
            .execute_prisoner(t, k, pi)
            .map(|_| "Пленник казнён.".to_owned()),
        _ => Err(ActionError::NothingToDo),
    };
    if w.kingdoms[k].court.prisoners.len() != before {
        ui.sel = None;
    }
    r
}

/// Подсказка над местом или кнопкой двора.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn court_tooltip(
    pointer: Res<UiPointer>,
    hits: Res<CourtHits>,
    open: Res<OpenWindows>,
    fonts: Option<Res<Fonts>>,
    tip: Option<Single<(&mut Transform, &mut Visibility, &Children), With<CourtTip>>>,
    mut texts: Query<&mut BitmapText>,
    mut backs: Query<&mut Sprite, With<CourtTipBack>>,
    scene: Option<Res<super::battle_view::Scene>>,
) {
    let (Some(tip), Some(fonts)) = (tip, fonts) else {
        return;
    };
    let (mut tf, mut vis, children) = tip.into_inner();
    let battle = scene.is_some_and(|s| s.battle.is_some());
    let found = pointer.cursor.filter(|_| !battle).and_then(|v| {
        let in_win = open.is_open(WinKind::Court) && WIN.contains(v.x, v.y);
        let list = if in_win {
            &hits.win
        } else if BAR.contains(v.x, v.y) {
            &hits.bar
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
    let lines = fonts
        .get("mon_cor_14")
        .map_or(1, |f| f.font.wrap(&text, TIP_W).len()) as f32;
    let wmax = fonts.get("mon_cor_14").map_or(TIP_W, |f| {
        f.font
            .wrap(&text, TIP_W)
            .iter()
            .map(|l| f.font.measure(l))
            .fold(0.0, f32::max)
    });
    let h = lines * fonts.height("mon_cor_14");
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
