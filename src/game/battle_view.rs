//! Боевой вид (Q16): бой, который ведёт сам игрок. Свиток «Assault» / «I'll Lead» (отчёт 957)
//! открывает боевую сцену поверх стратегической карты: сим Q15 продолжает считать бой раундами,
//! а вид даёт командование — местность, фигурки отрядов, построения, фильтры, медальоны,
//! миникарту, день/ночь и погоду.
//!
//! * **Свиток** ([`WinKind::Lead`]): бой игрока начался и ответ ещё не дан — «Веду сам»
//!   (`Combat.lead` = `Lead`, фаза развёртывания) или «Наблюдать» (`Watch`, авторасчёт Q15
//!   на карте). Вернуться в боевой вид нельзя: один выбор на бой (отчёт 957).
//! * **Сцена**: поле 1024 × 576 между верхней и нижней панелями; фигурки отрядов — лист армий
//!   (`strat/army.png`, 73 px, 8 сторон, перекраска в цвет державы по карте веса W, конвейер
//!   Q14); отряд рисуется стройком фигурок по построению (шеренги / квадрат / клин, плотность);
//!   выбор ЛКМ, перетаскивание ПКМ задаёт место и сторону строя; клавиши I / Q / W — построение,
//!   N / D — плотность, E / R — разворот, G — «Стоять насмерть», F — «Не стрелять» (хуки ядра —
//!   `sim/battle_world.rs`); F5…F9 — фильтры (глобальные окна глушатся, пока вид активен).
//! * **HUD** (руководство с. 19–20, схема `steam-manual_annotated-p19_battle-view-hud.png`):
//!   сверху медальоны маршалов и полосы морали сторон, табличка «Open Battlefield (winning
//!   slightly)», щиты боевых бонусов; справа фильтры и медальон день/ночь; снизу карточка
//!   отряда, команды построений, значки отрядов и ромбовидная миникарта.
//! * **День/ночь и погода**: `Battle.night` / `Battle.weather` (бросок от `Stream::BattleView`);
//!   ночь — тёмная пелена и лунный медальон, дождь и снег — частицы тех же листов
//!   `Defs/Misc/particles.in2`, что над картой (Q26: капли трёх размеров с наклоном по ветру,
//!   снежинки, всплески `plok_z` / `plok_w` по местности), и пелена непогоды; переключатель
//!   «Облака / дождь» гасит их и здесь.
//! * **Shift+G** — отладочный бой сразу в боевом виде (как Shift+B для панели Q15); **Shift+W** в
//!   боевом виде — погода боя ясно → дождь → снег (отладка листов `particles.in2`).

use std::collections::{BTreeSet, HashMap};

use bevy::prelude::*;
use bevy::sprite::Anchor;

use super::assets::RawBytes;
use super::atmosphere::{AtmoAssets, AtmoSettings, SPLASH_FPS, particle_motion, rect, rnd};
use super::battle_rt_view as rt_view;
use super::load::{GameData, Session};
use super::sim::{SimTablesRes, SimWorldRes};
use super::strat::{KingdomArt, StratWorld, anchor, atlas_sprite, sprite_image};
use super::text::{Align, BitmapText};
use super::ui::{OpenWindows, UiPointer, UiWindow, WinKind};
use crate::data::particles::ParticleSheet;
use crate::data::screens::IRect;
use crate::sim::army::{ArmyId, Battle, BattleId, BattleKind, Side, Terrain, Weather};
use crate::sim::battle::{Density, FState, FormKind, LeadChoice, Src};
use crate::sim::battle_rt::Order;
use crate::sim::battle_rt_world::RtOrder;
use crate::view::atmosphere::{MapWeather, battle_weather, field_particle_count, haze};
use crate::view::raster::recolor;
use crate::view::strat::{dir8, percent_hash};
use crate::view::{Place, virtual_to_world};

/// Поле боя между панелями (виртуальные px).
pub const FIELD: IRect = IRect::new(0, 64, 1024, 576);
/// Верхняя панель вида: медальоны, мораль, табличка, щиты.
pub const TOP: IRect = IRect::new(0, 0, 1024, 64);
/// Нижняя панель вида: карточка, команды, значки, миникарта.
pub const BOT: IRect = IRect::new(0, 640, 1024, 128);
/// Свиток «Assault» / «I'll Lead» по центру.
pub const LEAD: IRect = IRect::new(312, 220, 400, 300);
const LEAD_CLOSE: IRect = IRect::new(LEAD.x + LEAD.w - 28, LEAD.y + 4, 24, 24);
/// Слой сцены: над верхней панелью карты и медальонами двора (72), под окнами боя
/// (панель 76, табличка 78, свиток выше).
const Z_SCENE: f32 = 74.0;
/// Деление отряда на фигурки и их пределы в строю.
const MEN_PER_FIG: u32 = 4;
const FIG_MIN: usize = 3;
const FIG_MAX: usize = 14;
/// Шаг фигурок в строю, px.
const STEP: f32 = 15.0;
/// Скорость отряда на поле, виртуальных px/с.
const SPEED: f32 = 90.0;
/// Радиус выбора фигурки и зазор клика, px.
const PICK: f32 = 30.0;
const CLICK_SLOP: f32 = 4.0;
/// Всплесков над полем одновременно (пул).
const FIELD_SPLASHES: usize = 60;
/// Рампа мятежников и лагерей (серая), как у фигур Q14.
const NEUTRAL_COLOR: u8 = 0;

const LIGHT: Color = Color::srgb(0.97, 0.95, 0.80);
const SOFT: Color = Color::srgb(0.70, 0.66, 0.56);
const GREY: Color = Color::srgb(0.50, 0.50, 0.50);
const GOLD: Color = Color::srgb(0.93, 0.80, 0.52);
const RED: Color = Color::srgb(0.95, 0.35, 0.25);
const PARCH: Color = Color::srgb(0.82, 0.75, 0.62);
const INK: Color = Color::srgb(0.25, 0.20, 0.12);
const BACK: Color = Color::srgb(0.09, 0.08, 0.06);
const EDGE: Color = Color::srgba(0.62, 0.50, 0.28, 1.0);
const BTN: Color = Color::srgba(0.18, 0.15, 0.10, 0.95);
const BTN_ON: Color = Color::srgba(0.45, 0.32, 0.10, 0.95);
const ATT: Color = Color::srgb(0.80, 0.18, 0.12);
const DEF: Color = Color::srgb(0.20, 0.38, 0.85);

/// Цвета поля по местности (отчёт 970, руководство с. 40): фон и пятна.
pub fn terrain_shades(t: Terrain) -> [Color; 3] {
    match t {
        Terrain::Plain => [
            Color::srgb(0.34, 0.41, 0.22),
            Color::srgb(0.42, 0.50, 0.27),
            Color::srgb(0.49, 0.58, 0.31),
        ],
        Terrain::Forest => [
            Color::srgb(0.24, 0.31, 0.17),
            Color::srgb(0.30, 0.39, 0.21),
            Color::srgb(0.37, 0.46, 0.26),
        ],
        Terrain::Hills => [
            Color::srgb(0.40, 0.42, 0.23),
            Color::srgb(0.49, 0.51, 0.29),
            Color::srgb(0.57, 0.59, 0.34),
        ],
        Terrain::Mountains => [
            Color::srgb(0.37, 0.34, 0.29),
            Color::srgb(0.46, 0.43, 0.37),
            Color::srgb(0.54, 0.50, 0.43),
        ],
        Terrain::Water => [
            Color::srgb(0.20, 0.31, 0.41),
            Color::srgb(0.25, 0.38, 0.50),
            Color::srgb(0.31, 0.45, 0.58),
        ],
    }
}

/// Цвет поля.
pub fn terrain_color(t: Terrain) -> Color {
    terrain_shades(t)[1]
}

// ---------------------------------------------------------------------------------------------
// фильтры и табличка состояния
// ---------------------------------------------------------------------------------------------

/// Фильтры F5–F9 (руководство с. 20): опыт, выносливость, стрелы, численность, мораль.
/// Выносливости и стрел в данных нет (у отрядов Q14 нет ни HP, ни колчана) — флаги
/// `STAMINA_FILTER` и `ARROWS_FILTER`: выносливость показываем потерями отряда, стрелы —
/// бьёт ли отряд залпами.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Filter {
    Experience,
    Stamina,
    Arrows,
    Men,
    #[default]
    Morale,
}

impl Filter {
    pub const ALL: [Filter; 5] = [
        Filter::Experience,
        Filter::Stamina,
        Filter::Arrows,
        Filter::Men,
        Filter::Morale,
    ];

    /// Клавиши F5…F9.
    pub fn key(self) -> KeyCode {
        match self {
            Filter::Experience => KeyCode::F5,
            Filter::Stamina => KeyCode::F6,
            Filter::Arrows => KeyCode::F7,
            Filter::Men => KeyCode::F8,
            Filter::Morale => KeyCode::F9,
        }
    }

    /// Короткая подпись кнопки фильтра.
    pub fn label(self) -> &'static str {
        match self {
            Filter::Experience => "Опыт",
            Filter::Stamina => "Вынос.",
            Filter::Arrows => "Стрелы",
            Filter::Men => "Люди",
            Filter::Morale => "Мораль",
        }
    }

    /// Строка значения фильтра в карточке отряда.
    pub fn value(self, men: u32, men0: u32, morale: i64, level: u8, ranged: bool) -> String {
        match self {
            Filter::Experience => format!("Опыт: ступень {} из 4", level + 1),
            Filter::Stamina => format!(
                "Выносливость: {} %",
                if men0 > 0 {
                    men as i64 * 100 / men0 as i64
                } else {
                    0
                }
            ),
            Filter::Arrows => {
                if ranged {
                    "Стрелы: бьёт залпами".into()
                } else {
                    "Стрелы: врукопашную".into()
                }
            }
            Filter::Men => format!("Люди: {men} / {men0}"),
            Filter::Morale => format!("Мораль: {morale} / 10"),
        }
    }
}

/// Строка состояния таблички (оригинал: «Open Battlefield (winning slightly)»): доля живых
/// воинов нашей стороны и врага.
pub fn status_ru(mine: u32, theirs: u32) -> &'static str {
    if theirs == 0 {
        return "побеждены";
    }
    let r = mine as f64 / theirs as f64;
    if r >= 2.0 {
        "разгромают врага"
    } else if r >= 1.3 {
        "побеждают уверенно"
    } else if r >= 1.05 {
        "побеждают с перевесом"
    } else if r >= 0.95 {
        "схватка в равной борьбе"
    } else if r >= 0.75 {
        "отступают под натиском"
    } else if r >= 0.5 {
        "отступают крупно"
    } else {
        "разгромлены"
    }
}

// ---------------------------------------------------------------------------------------------
// ресурсы и компоненты
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Phase {
    /// Развёртывание: расстановка отрядов до начала боя (mobygames, фаза развёртывания).
    #[default]
    Deploy,
    Fight,
}

/// Фигурка отряда на поле: место, цель и направление (индекс — боец `Fight.fighters`).
#[derive(Debug, Clone, Copy, Default)]
pub struct Fig {
    pub pos: Vec2,
    pub to: Vec2,
    pub dir: u8,
}

/// Боевой вид: какой бой, фаза, фильтр, выбор, фигурки, перетаскивание.
#[derive(Resource, Default)]
pub struct Scene {
    pub battle: Option<BattleId>,
    pub phase: Phase,
    pub filter: Filter,
    pub selected: Option<usize>,
    pub figs: Vec<Fig>,
    pub drag: Option<(Vec2, Vec2)>,
    pub msg: String,
    /// Бои, из которых уже выходили: вернуться в боевой вид нельзя (отчёт 957).
    pub entered: BTreeSet<BattleId>,
    /// Realtime-бой Q28: поле рисует `battle_rt_view.rs`, приказы идут через `SimWorld::rt_order`.
    pub rt: bool,
    /// Камера поля Q28: px экрана от угла поля до угла окна.
    pub cam: Vec2,
    /// Выбранные отряды игрока (Q28); `selected` — первый из них, его карточка внизу.
    pub group: Vec<usize>,
    /// Отряд под курсором (Q28).
    pub hover: Option<usize>,
}

/// Бой, ждущий ответа на свиток.
#[derive(Resource, Default, Debug)]
pub struct Offer(pub Option<BattleId>);

#[derive(Component)]
pub(super) struct SceneRoot;

/// Ввод сцены (клавиши, HUD) — до ввода поля Q28.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct SceneInput;

/// Рисование сцены — после поля Q28.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct SceneDraw;

#[derive(Component)]
struct DecorRoot;

#[derive(Component)]
struct FigRoot;

#[derive(Component)]
struct FxRoot;

#[derive(Component)]
struct HudRoot;

#[derive(Component)]
struct LeadContent;

/// Фигурка отряда: боец `Fight.fighters` и число фигурок в строю.
#[derive(Component)]
struct SceneFig {
    idx: usize,
    kids: usize,
}

#[derive(Component)]
struct FigPart(usize);

#[derive(Component)]
struct FigBar;

#[derive(Component)]
struct FigBanner;

#[derive(Component)]
struct FigRing;

/// Капля или снежинка над полем (виртуальные px экрана, y вниз) — лист `particles.in2`.
#[derive(Component)]
struct Drop {
    pos: Vec2,
    vel: Vec2,
    /// Снег: амплитуда и фаза покачивания.
    sway: f32,
    phase: f32,
    /// Дождь: где капля «долетает» до земли (y), там — всплеск.
    land_y: f32,
    splash: bool,
}

/// Всплеск из пула поля: кадр столбика `plok_z` (суша) или `plok_w` (вода).
#[derive(Component)]
struct FieldSplash {
    t: f32,
    sheet: usize,
}

/// Пелена непогоды (пасмурность), как над картой.
#[derive(Component)]
struct WeatherVeil;

#[derive(Component)]
struct DragRect;

#[derive(Component)]
struct NightVeil;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Act {
    Lead,
    Watch,
    Filter(Filter),
    Form(FormKind),
    Density(Density),
    Wheel(i8),
    Stand,
    Hold,
    /// К палатке за стрелами (Q28, лагерь).
    Reload,
    Begin,
    Exit,
    /// Значок отряда на нижней панели (Q28).
    Pick(usize),
    /// Отступить с поля (Q28).
    Retreat,
}

#[derive(Clone, Debug)]
struct Hit {
    rect: IRect,
    act: Act,
}

#[derive(Resource, Default)]
pub(super) struct SceneHits {
    lead: Vec<Hit>,
    hud: Vec<Hit>,
}

impl SceneHits {
    /// Точка доски над кнопкой HUD.
    pub(super) fn over(&self, v: Vec2) -> bool {
        self.hud.iter().any(|h| h.rect.contains(v.x, v.y))
    }
}

/// Атласы вида: иконки отрядов (`ui/army/icons.png`), портреты рыцарей и атлас объектов карты.
#[derive(Resource)]
struct ViewArt {
    icons: Handle<Image>,
    icon: HashMap<String, usize>,
    /// Значки боевого вида оригинала (`battle/icons.png`): 41×41, со строки `face_rows` — 31×31.
    faces: Handle<Image>,
    face: HashMap<String, usize>,
    face_rows: usize,
    portraits: Handle<Image>,
    objects: Handle<Image>,
}

#[derive(Resource)]
struct ViewArtPending(Handle<RawBytes>, Handle<RawBytes>);

pub struct BattleViewPlugin;

impl Plugin for BattleViewPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Scene>()
            .init_resource::<Offer>()
            .init_resource::<SceneHits>()
            .add_systems(Startup, (spawn_windows, view_art))
            .add_systems(Update, (view_art_json, hold_world, help_news))
            .add_systems(
                Update,
                (debug_scene, scene_offer, scene_input, lead_clicks)
                    .chain()
                    .in_set(SceneInput)
                    .after(super::army_ui::ArmyUiSet),
            )
            .add_systems(
                Update,
                scene_sync
                    .in_set(SceneDraw)
                    .after(super::army_ui::ArmyUiSet),
            )
            .add_systems(
                Update,
                (scene_hud, rebuild_lead, scene_fx)
                    .chain()
                    .after(scene_sync),
            );
    }
}

/// «Боевая пауза» с экрана новой партии (Q34): пока открыт боевой вид, мир стоит, идёт только этот бой.
fn hold_world(
    scene: Res<Scene>,
    campaign: Res<super::campaign::Campaign>,
    world: Option<ResMut<SimWorldRes>>,
) {
    let Some(mut world) = world else { return };
    let hold = scene.battle.filter(|_| campaign.battle_pause);
    if world.0.combat.hold != hold {
        world.0.combat.hold = hold;
        let what = if hold.is_some() { "стоит" } else { "идёт" };
        info!("бой Q34: мир {what}, время мира {} мс", world.clock.game_ms);
    }
}

/// К бою, который ведёт игрок, подошла армия (Q34) — строка вида и журнал.
fn help_news(
    mut scene: ResMut<Scene>,
    world: Option<Res<SimWorldRes>>,
    mut seen: Local<Option<(BattleId, Vec<ArmyId>, usize)>>,
) {
    let b = (world.as_ref()).and_then(|w| w.armies.battles.get(&scene.battle?));
    let (Some(w), Some(b)) = (&world, b) else {
        *seen = None;
        return;
    };
    let now: Vec<ArmyId> = b.attackers.iter().chain(&b.defenders).copied().collect();
    let coming = w.combat.coming.len();
    if let Some((bid, old, n)) = &*seen
        && *bid == b.id
    {
        if coming > *n
            && let Some(c) = w.combat.coming.last()
        {
            info!("бой Q34: армия {} идёт в бой {} ({:?})", c.army, b.id, c.side);
        }
        for &id in now.iter().filter(|x| !old.contains(x)) {
            let ours = |ids: &[ArmyId]| {
                ids.contains(&id)
                    && (ids.iter().filter_map(|&x| w.armies.get(x))).any(|x| x.owner == w.player)
            };
            scene.msg = if ours(&b.attackers) || ours(&b.defenders) {
                "Подошло подкрепление!"
            } else {
                "К врагу подошло подкрепление!"
            }
            .into();
            info!("бой Q34: армия {id} вступила в бой {}", b.id);
        }
    }
    *seen = Some((b.id, now, coming));
}

fn view_art(mut commands: Commands, assets: Res<AssetServer>) {
    let nearest = |path: String| -> Handle<Image> {
        assets
            .load_builder()
            .with_settings(|s: &mut bevy::image::ImageLoaderSettings| {
                s.sampler = bevy::image::ImageSampler::nearest()
            })
            .load(path)
    };
    commands.insert_resource(ViewArt {
        icons: nearest("ui/army/icons.png".into()),
        icon: HashMap::new(),
        faces: nearest("battle/icons.png".into()),
        face: HashMap::new(),
        face_rows: 0,
        portraits: nearest("ui/court/portraits_large.png".into()),
        objects: nearest("strat/objects.png".into()),
    });
    commands.insert_resource(ViewArtPending(
        assets.load("data/army_ui.json"),
        assets.load("battle/icons.json"),
    ));
}

/// Номера иконок отрядов из `data/army_ui.json` (как в `army_ui.rs`).
fn view_art_json(
    mut commands: Commands,
    raw: Res<Assets<RawBytes>>,
    pending: Option<Res<ViewArtPending>>,
    mut art: ResMut<ViewArt>,
) {
    let Some(pending) = pending else { return };
    let (Some(a), Some(b)) = (raw.get(&pending.0), raw.get(&pending.1)) else {
        return;
    };
    let v: serde_json::Value = serde_json::from_slice(&a.0).unwrap_or_default();
    let f: serde_json::Value = serde_json::from_slice(&b.0).unwrap_or_default();
    commands.remove_resource::<ViewArtPending>();
    let index = |v: &serde_json::Value| {
        v["icons"]
            .as_object()
            .map(|o| {
                o.iter()
                    .filter_map(|(k, n)| Some((k.clone(), n.as_u64()? as usize)))
                    .collect()
            })
            .unwrap_or_default()
    };
    art.icon = index(&v);
    art.face = index(&f);
    art.face_rows = f["rows"].as_u64().unwrap_or(0) as usize;
}

fn spawn_windows(mut commands: Commands) {
    // свиток «Assault» / «I'll Lead»
    let z = Z_SCENE + 55.0;
    let root = commands
        .spawn((
            UiWindow {
                kind: WinKind::Lead,
                rect: LEAD,
                close: Some(LEAD_CLOSE),
            },
            Transform::from_translation(
                virtual_to_world(Vec2::new(LEAD.x as f32, LEAD.y as f32)).extend(z),
            ),
            Visibility::Hidden,
        ))
        .id();
    for (x, y, w, h, c, zz) in [
        (-2, -2, LEAD.w + 4, LEAD.h + 4, EDGE, 0.0),
        (0, 0, LEAD.w, LEAD.h, PARCH, 0.05),
    ] {
        commands.spawn((
            ChildOf(root),
            Sprite::from_color(c, Vec2::new(w as f32, h as f32)),
            Anchor::TOP_LEFT,
            Transform::from_xyz(x as f32, -y as f32, zz),
        ));
    }
    commands.spawn((
        ChildOf(root),
        BitmapText::new("×", "mon_cor_18")
            .color(INK)
            .align(Align::Center)
            .width(24.0),
        Transform::from_xyz((LEAD.w - 28) as f32, -6.0, 0.6),
    ));
    let content = commands
        .spawn((
            ChildOf(root),
            LeadContent,
            Transform::from_xyz(0.0, 0.0, 0.1),
            Visibility::Inherited,
        ))
        .id();
    // корень сцены и слои: декор, фигурки, погода, HUD
    let scene = commands
        .spawn((
            SceneRoot,
            Transform::from_translation(Vec3::new(0.0, 0.0, Z_SCENE)),
            Visibility::Hidden,
        ))
        .id();
    // у слоёв тоже Visibility: наследование видимости не жалуется B0004
    // слои в координатах виртуального экрана 1024×768
    // вокруг доски 1024×768 на большом экране
    commands.spawn((
        ChildOf(scene),
        Sprite::from_color(Color::srgb_u8(0x1c, 0x1d, 0x1a), Vec2::splat(16_384.0)),
        Transform::from_xyz(0.0, 0.0, -0.5),
    ));
    let root_at = |z: f32| virtual_to_world(Vec2::ZERO).extend(z);
    // декор в координатах поля (0…1024, 0…576) под панелью верха
    commands.spawn((
        ChildOf(scene),
        DecorRoot,
        Transform::from_translation(virtual_to_world(Vec2::new(0.0, FIELD.y as f32)).extend(0.0)),
        Visibility::Inherited,
    ));
    let figs = commands
        .spawn((
            ChildOf(scene),
            FigRoot,
            Transform::from_translation(root_at(0.5)),
            Visibility::Inherited,
        ))
        .id();
    commands.spawn((
        ChildOf(scene),
        FxRoot,
        Transform::from_translation(root_at(1.5)),
        Visibility::Inherited,
    ));
    commands.spawn((
        ChildOf(scene),
        HudRoot,
        Transform::from_translation(root_at(2.5)),
        Visibility::Inherited,
    ));
    // прямоугольник перетаскивания построения
    commands.spawn((
        ChildOf(figs),
        DragRect,
        Sprite::from_color(Color::srgba(0.95, 0.85, 0.4, 0.30), Vec2::new(1.0, 1.0)),
        Anchor::TOP_LEFT,
        Transform::from_xyz(0.0, 0.0, 0.4),
        Visibility::Hidden,
    ));
    let _ = content;
}
// ---------------------------------------------------------------------------------------------
// рисование
// ---------------------------------------------------------------------------------------------

struct Paint<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    parent: Entity,
    origin: (i32, i32),
    hits: Vec<Hit>,
    /// Залито прямоугольников: каждый следующий чуть выше прежнего — порядок не зависит от сущностей.
    fills: u16,
}

impl Paint<'_, '_, '_> {
    fn fill(&mut self, color: Color, x: i32, y: i32, w: i32, h: i32) {
        if w <= 0 || h <= 0 {
            return;
        }
        self.fills += 1;
        self.commands.spawn((
            ChildOf(self.parent),
            Sprite::from_color(color, Vec2::new(w as f32, h as f32)),
            Anchor::TOP_LEFT,
            Transform::from_xyz(x as f32, -y as f32, 0.1 + self.fills as f32 * 0.0001),
        ));
    }

    #[allow(clippy::too_many_arguments)]
    fn text(
        &mut self,
        s: impl Into<String>,
        font: &str,
        color: Color,
        x: i32,
        y: i32,
        width: f32,
        align: Align,
    ) {
        self.commands.spawn((
            ChildOf(self.parent),
            BitmapText::new(s, font)
                .color(color)
                .align(align)
                .shadow(Color::BLACK)
                .width(width),
            Transform::from_xyz(x as f32, -y as f32, 0.5),
        ));
    }

    #[allow(clippy::too_many_arguments)]
    fn button(&mut self, label: &str, x: i32, y: i32, w: i32, h: i32, on: bool, act: Act) {
        self.fill(if on { BTN_ON } else { BTN }, x, y, w, h);
        self.fill(if on { GOLD } else { EDGE }, x - 1, y - 1, w + 2, 1);
        self.text(
            label,
            "mon_cor_14",
            if on { GOLD } else { LIGHT },
            x,
            y + (h - 14) / 2 + 1,
            w as f32,
            Align::Center,
        );
        self.hits.push(Hit {
            rect: IRect::new(self.origin.0 + x, self.origin.1 + y, w, h),
            act,
        });
    }
}

/// Портрет рыцаря из `ui/court/portraits_large.png` (86 × 106, 32 в ряду).
fn portrait_src(i: u16) -> [i32; 4] {
    let i = i as i32;
    [(i % 32) * 86, (i / 32) * 106, 86, 106]
}

/// Направлениеfigурки (сторона листа) → единичный вектор поля (y вниз).
fn dir_vec(dir: u8) -> Vec2 {
    let a = dir as f32 * std::f32::consts::FRAC_PI_4;
    Vec2::new(-a.sin(), a.cos())
}

/// Сторона листа для вектора поля.
fn dir_of(v: Vec2) -> u8 {
    dir8(v)
}

/// Позиции фигурок в строю: локально x — поперёк фронта, y — вглубь к врагу.
/// Шеренги — 2–3 ряда по плотности, квадрат — кольцо, клин — клин (V).
pub fn form_layout(kind: FormKind, density: Density, n: usize) -> Vec<(f32, f32)> {
    let n = n.max(1);
    let mut out: Vec<(f32, f32)> = Vec::with_capacity(n);
    match kind {
        FormKind::Line => {
            let ranks = 2 + (density == Density::Narrow) as usize + (n > 10) as usize;
            let per = n.div_ceil(ranks);
            for i in 0..n {
                let r = i / per;
                let c = i % per;
                let rowlen = ((n - r * per).min(per)) as f32;
                let x = (c as f32 - (rowlen - 1.0) / 2.0) * STEP;
                out.push((x, r as f32 * STEP * 1.2));
            }
        }
        FormKind::Square => {
            let side = (n as f32).sqrt().ceil() as usize;
            for (x, y) in ring(side).into_iter().take(n) {
                out.push((x * STEP, y * STEP));
            }
        }
        FormKind::Wedge => {
            for i in 0..n {
                let level = if i == 0 { 0 } else { i.div_ceil(2) } as f32;
                let s = if i % 2 == 0 { 1.0 } else { -1.0 };
                out.push((s * level * STEP * 0.8, level * STEP * 0.7));
            }
        }
    }
    out.truncate(n);
    out
}

/// Кольцо квадрата side × side по периметру.
fn ring(side: usize) -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    let s = side.max(1) as f32;
    for i in 0..side * side {
        let (x, y) = (i % side, i / side);
        let edge = x == 0 || y == 0 || x == side - 1 || y == side - 1;
        if edge {
            out.push((x as f32 - (s - 1.0) / 2.0, y as f32 - (s - 1.0) / 2.0));
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// вход и выход из боевого вида
// ---------------------------------------------------------------------------------------------

/// Начальная точка отряда по типу боя и порядку стороны (руководство с. 37–39).
pub fn start_pos(kind: BattleKind, side: Side, n: usize) -> Vec2 {
    let (ax, dx) = match kind {
        BattleKind::RiverCross => (470.0, 700.0),
        // Q17: защитники за стеной (`siege_ui::WALL_X`), осаждающие — в поле
        BattleKind::TownAssault | BattleKind::Siege => (200.0, 790.0),
        BattleKind::CampAssault | BattleKind::FortifiedCampAssault => (220.0, 600.0),
        _ => (170.0, 640.0),
    };
    let x = if side == Side::Attacker { ax } else { dx };
    let col = (n % 2) as f32;
    let row = (n / 2) as f32;
    Vec2::new(x + col * 90.0, 120.0 + row * 80.0)
}

/// Войти в боевой вид: фаза — развёртывание или бой, фигурки — по бойцам.
fn enter(scene: &mut Scene, w: &crate::sim::SimWorld, bid: BattleId) {
    scene.battle = Some(bid);
    scene.entered.insert(bid);
    scene.selected = None;
    scene.group.clear();
    scene.hover = None;
    scene.figs.clear();
    scene.msg.clear();
    scene.drag = None;
    let deployed = w.combat.fights.get(&bid).is_some_and(|f| f.deployed);
    scene.phase = if deployed {
        Phase::Fight
    } else {
        Phase::Deploy
    };
    info!(
        "бой Q16: боевой вид {bid} — {}",
        if deployed {
            "бой"
        } else {
            "развёртывание"
        }
    );
}

/// Выйти на карту: вернуться нельзя (отчёт 957); если бой идёт на авторасчёте — панель Q15,
/// панель армии возвращается на место.
fn exit_scene(
    scene: &mut Scene,
    w: &crate::sim::SimWorld,
    open: &mut OpenWindows,
    selected: Option<crate::sim::army::ArmyId>,
) {
    let bid = scene.battle;
    scene.battle = None;
    scene.figs.clear();
    scene.drag = None;
    scene.selected = None;
    scene.group.clear();
    scene.rt = false;
    scene.msg.clear();
    if let Some(bid) = bid
        && w.armies.battles.contains_key(&bid)
        && w.combat.lead.get(&bid) == Some(&LeadChoice::Watch)
    {
        open.open(WinKind::Battle);
    }
    if selected.is_some_and(|a| w.armies.get(a).is_some()) {
        open.open(WinKind::Army);
    }
}

// ---------------------------------------------------------------------------------------------
// свиток «I'll Lead»
// ---------------------------------------------------------------------------------------------

/// Бой игрока начался и свиток ещё не отвечен — предлагаем «Веду сам» / «Наблюдать». Свитки
/// боёв — по одному; пока свиток не отвечен, сим держит раунды боя (`SimWorld::lead_pending`).
/// Закрыт без ответа (крестик, Esc) — «Наблюдать»; вытеснен центральным диалогом — вернётся,
/// когда диалог закроют.
fn scene_offer(
    world: Option<ResMut<SimWorldRes>>,
    mut offer: ResMut<Offer>,
    mut open: ResMut<OpenWindows>,
    view: Res<Scene>,
    mut displaced: Local<bool>,
) {
    let Some(mut world) = world else { return };
    // свиток показывает этот вид — бой игрока ждёт ответа (после загрузки флаг ставится снова)
    if !world.0.combat.lead_scroll {
        world.0.combat.lead_scroll = true;
    }
    if let Some(bid) = offer.0 {
        let w = &world.0;
        if !w.armies.battles.contains_key(&bid) || w.combat.lead.contains_key(&bid) {
            offer.0 = None;
            *displaced = false;
            open.close(WinKind::Lead);
        } else if !open.is_open(WinKind::Lead) {
            if open.center_open() {
                *displaced = true;
            } else if *displaced {
                *displaced = false;
                open.open(WinKind::Lead);
            } else {
                info!("бой Q16: свиток {bid} закрыт без ответа — «Наблюдать»");
                world.0.battle_lead(bid, LeadChoice::Watch);
                offer.0 = None;
            }
        }
        return;
    }
    let w = &world.0;
    // Q17: осада — гонка запасов без поля боя; свиток — на штурме или вылазке (Town Assault)
    let Some(bid) = w
        .armies
        .battles
        .keys()
        .copied()
        .find(|&bid| view.battle != Some(bid) && w.lead_pending(bid))
    else {
        return;
    };
    if open.center_open() {
        return;
    }
    offer.0 = Some(bid);
    open.open(WinKind::Lead);
    info!("бой Q16: свиток {bid} — «Веду сам» / «Наблюдать»");
}

/// Кнопки свитка: «Веду сам» — боевой вид, «Наблюдать» — авторасчёт Q15.
#[allow(clippy::too_many_arguments)]
fn lead_clicks(
    pointer: Res<UiPointer>,
    buttons: Res<ButtonInput<MouseButton>>,
    world: Option<ResMut<SimWorldRes>>,
    offer: Res<Offer>,
    hits: Res<SceneHits>,
    mut open: ResMut<OpenWindows>,
    mut scene: ResMut<Scene>,
) {
    if !buttons.just_pressed(MouseButton::Left) {
        return;
    }
    let (Some(v), Some(bid)) = (pointer.at(Place::Center), offer.0) else {
        return;
    };
    let Some(h) = hits.lead.iter().find(|h| h.rect.contains(v.x, v.y)) else {
        return;
    };
    let Some(mut world) = world else { return };
    match h.act {
        Act::Watch => {
            world.0.battle_lead(bid, LeadChoice::Watch);
            open.close(WinKind::Lead);
        }
        Act::Lead => {
            world.0.battle_lead(bid, LeadChoice::Lead);
            open.close(WinKind::Lead);
            // панель армии (z выше сцены) уходит под боевой вид
            open.close(WinKind::Battle);
            open.close(WinKind::Army);
            open.close(WinKind::Recruit);
            // боевой вид — весь экран: панели карты под ним закрыты
            open.0.clear();
            enter(&mut scene, &world.0, bid);
        }
        _ => {}
    }
}

/// Содержимое свитка: тип боя, провинция и две кнопки.
#[allow(clippy::too_many_arguments)]
fn rebuild_lead(
    mut commands: Commands,
    data: Option<Res<GameData>>,
    world: Option<Res<SimWorldRes>>,
    offer: Res<Offer>,
    open: Res<OpenWindows>,
    content: Option<Single<Entity, With<LeadContent>>>,
    mut hits: ResMut<SceneHits>,
) {
    let (Some(data), Some(world), Some(content)) = (data, world, content) else {
        return;
    };
    if !open.is_changed() && !offer.is_changed() {
        return;
    }
    let root = *content;
    commands.entity(root).despawn_children();
    hits.lead.clear();
    // бой мог кончиться, пока свиток ждал ответа
    if !open.is_open(WinKind::Lead)
        || offer
            .0
            .is_some_and(|b| !world.0.armies.battles.contains_key(&b))
    {
        return;
    }
    let mut p = Paint {
        commands: &mut commands,
        parent: root,
        origin: (LEAD.x, LEAD.y),
        hits: Vec::new(),
        fills: 0,
    };
    let (title, sub) = if let Some(bid) = offer.0 {
        let b = &world.0.armies.battles[&bid];
        let prov = data
            .world
            .province(b.province)
            .map_or_else(|| "?".into(), |x| x.name.ru.clone());
        (
            super::battle_ui::title_ru(&world.0, b).to_owned(),
            format!("{prov} · свиток боя"),
        )
    } else {
        ("Свиток боя".to_owned(), "Бой игрока".into())
    };
    p.text(
        title,
        "old_eng_18",
        INK,
        0,
        26,
        LEAD.w as f32,
        Align::Center,
    );
    p.text(sub, "mon_cor_14", INK, 0, 52, LEAD.w as f32, Align::Center);
    p.text(
        "«Веду сам» — боевой вид: развёртывание, построения,\nфильтры и медальоны. «Наблюдать» — авторасчёт\nвойск на карте, как доселе.",
        "arial_10",
        INK,
        24,
        96,
        (LEAD.w - 48) as f32,
        Align::Left,
    );
    p.button("Веду сам", 48, 250, 140, 36, true, Act::Lead);
    p.button("Наблюдать", 212, 250, 140, 36, true, Act::Watch);
    hits.lead = p.hits;
}

// ---------------------------------------------------------------------------------------------
// отладочный бой в боевом виде
// ---------------------------------------------------------------------------------------------

/// Маршал с одной гвардией — в бою смотреть не на что: отладке выдаём по отряду каждого рода войск.
pub(super) fn debug_squads(
    w: &mut crate::sim::SimWorld,
    tables: &crate::sim::SimTables,
    id: crate::sim::army::ArmyId,
) {
    if let Some(x) = w.armies.armies.get_mut(&id)
        && x.squads.is_empty()
    {
        x.squads = ["swordsman", "spearman", "archer", "archer", "cavalry"]
            .iter()
            .filter_map(|u| tables.army.unit(u))
            .map(|u| crate::sim::army::Squad::full(&tables.army, u))
            .collect();
        info!(
            "бой Q16: отладка — королю выдано отрядов {}",
            x.squads.len()
        );
    }
}

/// Shift+G: мятежники у своей армии и бой сразу в боевом виде (как Shift+B для панели Q15);
/// с Alt — на переправе, с Ctrl — у лагеря мятежников. Shift+' — самый большой бой в поле: по 18 отрядов
/// (две полные армии) на сторону, замер кадров.
#[allow(clippy::too_many_arguments)]
fn debug_scene(
    keys: Res<ButtonInput<KeyCode>>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    mut scene: ResMut<Scene>,
    mut open: ResMut<OpenWindows>,
) {
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let big = keys.just_pressed(KeyCode::Quote);
    if !(shift && (big || keys.just_pressed(KeyCode::KeyG))) {
        return;
    }
    let (Some(tables), Some(mut world)) = (tables, world) else {
        return;
    };
    let Some(k) = world.player else { return };
    let own = world
        .armies
        .of_kingdom(k)
        .find(|a| a.in_battle().is_none() && a.pos != [0, 0])
        .map(|a| a.id);
    let Some(id) = own else {
        scene.msg = "Нет свободной армии для отладочного боя.".into();
        return;
    };
    let w = &mut world.0;
    let (prov, pos) = {
        let a = w.armies.get(id).unwrap();
        (a.province, a.pos)
    };
    let tag = crate::sim::army::RebelTag {
        against: k,
        loyalist: false,
        famous: false,
        patron: None,
    };
    let Some(r) = w.spawn_rebel_army(&tables, prov, 6, tag) else {
        scene.msg = "Мятежники не встали (нет отрядов края).".into();
        return;
    };
    if let Some(x) = w.armies.armies.get_mut(&r) {
        x.pos = [pos[0] + 60 * crate::sim::army::MPX, pos[1]];
    }
    debug_squads(w, &tables, id);
    if big {
        for a in [id, r] {
            let Some(x) = w.armies.armies.get_mut(&a) else {
                continue;
            };
            let mut more = ["swordsman", "archer", "spearman", "cavalry"]
                .iter()
                .filter_map(|u| tables.army.unit(u))
                .cycle();
            while x.squads.len() < 2 * crate::sim::army::ARMY_SQUADS {
                let Some(u) = more.next() else { break };
                x.squads
                    .push(crate::sim::army::Squad::full(&tables.army, u));
            }
        }
    }
    w.combat.rules.live = true;
    let alt = keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    // Ctrl+Alt — в лагере стоит сам король
    let (kind, att, def) = match (alt, ctrl) {
        (true, true) => (BattleKind::CampAssault, r, id),
        (true, false) => (BattleKind::RiverCross, id, r),
        (false, true) => (BattleKind::CampAssault, id, r),
        (false, false) => (BattleKind::OpenField, id, r),
    };
    match w.request_battle(&tables, kind, prov, vec![att], vec![def]) {
        Ok(bid) => {
            info!("бой Q16: отладочный бой {bid} в боевом виде");
            w.battle_lead(bid, LeadChoice::Lead);
            enter(&mut scene, w, bid);
            open.0.clear();
        }
        Err(e) => scene.msg = super::army::err_text(&e),
    }
}

// ---------------------------------------------------------------------------------------------
// ввод боевого вида
// ---------------------------------------------------------------------------------------------

/// Команда построения выбранному отряду (хуки ядра — `sim/battle_world.rs`).
fn apply_act(
    w: &mut crate::sim::SimWorld,
    t: &crate::sim::SimTables,
    scene: &mut Scene,
    act: Act,
    add: bool,
) {
    let Some(bid) = scene.battle else { return };
    if w.rt_battle(bid).is_some() && rt_act(w, t, scene, bid, act, add) {
        return;
    }
    match act {
        Act::Filter(f) => scene.filter = f,
        Act::Begin => {
            if scene.phase == Phase::Deploy {
                w.fight_deploy(bid);
                scene.phase = Phase::Fight;
                scene.msg = "Бой начался.".into();
                info!("бой Q16: бой начат {bid}");
            }
        }
        Act::Form(k) => {
            if let Some(sel) = scene.selected
                && let Some(f) = w.battle_formation(bid, sel)
            {
                f.kind = k;
            }
        }
        Act::Density(d) => {
            if let Some(sel) = scene.selected
                && let Some(f) = w.battle_formation(bid, sel)
            {
                f.density = d;
            }
        }
        Act::Wheel(s) => {
            if let Some(sel) = scene.selected
                && let Some(f) = w.battle_formation(bid, sel)
            {
                f.facing = (f.facing as i64 + s as i64).rem_euclid(8) as u8;
            }
        }
        Act::Stand | Act::Hold => {
            let stand = act == Act::Stand;
            if let Some(sel) = scene.selected
                && let Some(f) = w.battle_formation(bid, sel)
            {
                if stand {
                    f.stand_ground = !f.stand_ground;
                } else {
                    f.hold_fire = !f.hold_fire;
                }
            }
        }
        Act::Exit | Act::Lead | Act::Watch | Act::Pick(_) | Act::Retreat | Act::Reload => {}
    }
}

/// Команды выбранным отрядам realtime-боя (Q28). `false` — команда общая (фильтр, начало боя).
fn rt_act(
    w: &mut crate::sim::SimWorld,
    t: &crate::sim::SimTables,
    scene: &mut Scene,
    bid: BattleId,
    act: Act,
    add: bool,
) -> bool {
    let first = scene.group.first().copied();
    let flag = |f: fn(&crate::sim::battle_rt::RtSquad) -> bool| {
        first
            .and_then(|i| w.rt_battle(bid)?.squads.get(i))
            .is_some_and(f)
    };
    let order = match act {
        Act::Form(k) => RtOrder::Form(k),
        Act::Density(Density::Narrow) => RtOrder::Spacing(-1),
        Act::Density(_) => RtOrder::Spacing(1),
        Act::Wheel(k) => RtOrder::Wheel(k as i32),
        Act::Stand => RtOrder::StandGround(!flag(|s| s.stand)),
        Act::Hold => RtOrder::HoldFire(!flag(|s| s.hold)),
        Act::Reload => RtOrder::Reload,
        Act::Pick(i) => {
            if add && !scene.group.contains(&i) {
                scene.group.push(i);
            } else if add {
                scene.group.retain(|&j| j != i);
            } else if scene.group == [i]
                && let Some(rt) = w.rt_battle(bid)
                && let Some(s) = rt.squads.get(i)
            {
                // второй щелчок по значку — камера к отряду
                scene.cam = rt_view::camera_at(
                    rt_view::project(s.pos),
                    rt_view::project(rt.size),
                    rt.diamond,
                );
            } else {
                scene.group = vec![i];
            }
            scene.selected = scene.group.first().copied();
            return true;
        }
        Act::Retreat => {
            let mine: Vec<_> = w
                .armies
                .battles
                .get(&bid)
                .map(|b| [&b.attackers[..], &b.defenders[..]].concat())
                .unwrap_or_default()
                .into_iter()
                .filter(|&a| {
                    w.player.is_some() && w.armies.get(a).is_some_and(|x| x.owner == w.player)
                })
                .collect();
            let n = mine
                .into_iter()
                .filter(|&a| w.battle_retreat(t, a).is_ok())
                .count();
            scene.msg = if n > 0 {
                "Отступаем!"
            } else {
                "Отступить нельзя."
            }
            .into();
            return true;
        }
        _ => return false,
    };
    let group = scene.group.clone();
    let n = w.rt_order(t, bid, &group, order);
    if order == RtOrder::Reload {
        info!("бой Q28: к палаткам за стрелами — отрядов {n}");
    }
    true
}

/// Клавиши и мышь боевого вида: построения, фильтры, выбор, перетаскивание.
/// Клавиши и мышь боевого вида: построения, фильтры, развёртывание, выбор, перетаскивание.
#[allow(clippy::too_many_arguments)]
fn scene_input(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    pointer: Res<UiPointer>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    mut scene: ResMut<Scene>,
    hits: Res<SceneHits>,
    selected: Res<super::army::SelectedArmy>,
    mut press: Local<[Option<(Vec2, f32)>; 2]>,
    mut open: ResMut<OpenWindows>,
) {
    let (Some(tables), Some(mut world), Some(v)) = (tables, world, pointer.at(Place::Center))
    else {
        return;
    };
    let t = &tables.0;
    let Some(bid) = scene.battle else {
        return;
    };
    let w = &mut world.0;
    // Shift+W — отладка: погода боя ясно → дождь → снег (как Shift+W над картой, Q26); клин — W
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let debug_weather = shift && keys.just_pressed(KeyCode::KeyW);
    if debug_weather && let Some(b) = w.armies.battles.get_mut(&bid) {
        b.weather = match b.weather {
            Weather::Clear => Weather::Rain,
            Weather::Rain => Weather::Snow,
            Weather::Snow => Weather::Clear,
        };
        info!("бой Q16: погода боя {bid} — {:?} (Shift+W)", b.weather);
    }
    // клавиши: построения, плотность, разворот, особые приказы, фильтры, развёртывание, выход
    for (key, act) in [
        (KeyCode::KeyI, Act::Form(FormKind::Line)),
        (KeyCode::KeyQ, Act::Form(FormKind::Square)),
        (KeyCode::KeyW, Act::Form(FormKind::Wedge)),
        (KeyCode::KeyN, Act::Density(Density::Narrow)),
        (KeyCode::KeyD, Act::Density(Density::Wide)),
        (KeyCode::KeyE, Act::Wheel(-1)),
        (KeyCode::KeyR, Act::Wheel(1)),
        (KeyCode::KeyG, Act::Stand),
        (KeyCode::KeyF, Act::Hold),
        (KeyCode::KeyT, Act::Reload),
    ] {
        if keys.just_pressed(key) && !(debug_weather && key == KeyCode::KeyW) {
            apply_act(w, t, &mut scene, act, false);
        }
    }
    for f in Filter::ALL {
        if keys.just_pressed(f.key()) {
            scene.filter = f;
        }
    }
    if keys.just_pressed(KeyCode::Space) {
        apply_act(w, t, &mut scene, Act::Begin, false);
    }
    if keys.just_pressed(KeyCode::Escape) {
        exit_scene(&mut scene, w, &mut open, selected.0);
        return;
    }
    // кнопки HUD
    if buttons.just_pressed(MouseButton::Left)
        && let Some(h) = hits.hud.iter().find(|h| h.rect.contains(v.x, v.y))
    {
        if h.act == Act::Exit {
            exit_scene(&mut scene, w, &mut open, selected.0);
        } else {
            apply_act(w, t, &mut scene, h.act, shift);
        }
        return;
    }
    // мышь по полю realtime-боя — `battle_rt_view::rt_input`
    if w.rt_leads(bid) {
        press.fill(None);
        return;
    }
    // мышь по полю: выбор ЛКМ, перетаскивание ПКМ
    let in_field = FIELD.contains(v.x, v.y);
    for (i, b) in [MouseButton::Left, MouseButton::Right]
        .into_iter()
        .enumerate()
    {
        if buttons.just_pressed(b) {
            press[i] = if in_field { Some((v, 0.0)) } else { None };
            if b == MouseButton::Right && in_field {
                scene.drag = Some((v, v));
            }
        }
        if let (Some((_, moved)), Some(c)) = (press[i].as_mut(), pointer.at(Place::Center)) {
            *moved = moved.max((c - v).length());
        }
    }
    if let Some(d) = scene.drag.as_mut()
        && buttons.pressed(MouseButton::Right)
    {
        d.1 = v;
    }
    if buttons.just_released(MouseButton::Left)
        && let Some((p, moved)) = press[0].take()
        && moved < CLICK_SLOP
    {
        // выбор фигурки отряда
        scene.selected = (0..scene.figs.len())
            .map(|i| (i, (scene.figs[i].pos - p).length()))
            .filter(|(_, d)| *d < PICK)
            .min_by(|x, y| x.1.total_cmp(&y.1))
            .map(|(i, _)| i);
    }
    if buttons.just_released(MouseButton::Right)
        && let Some((p, moved)) = press[1].take()
    {
        // перетаскивание: середина прямоугольника и направление строя; клик — просто перейти
        let drag = scene.drag.take();
        let (target, facing) = match drag {
            Some((a, b)) if moved >= CLICK_SLOP => {
                let d = b - a;
                (
                    Vec2::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0),
                    Some(dir_of(d)),
                )
            }
            _ => (p, None),
        };
        let target = Vec2::new(
            target.x.clamp(30.0, 994.0),
            target
                .y
                .clamp(FIELD.y as f32 + 20.0, (FIELD.y + FIELD.h) as f32 - 20.0),
        );
        if let Some(sel) = scene.selected {
            let f = &mut scene.figs[sel];
            f.to = target;
            if let Some(d) = facing
                && let Some(fo) = w.battle_formation(bid, sel)
            {
                f.dir = d;
                fo.facing = d;
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// фигурки на поле
// ---------------------------------------------------------------------------------------------

/// Фигурок в строю отряда: по людям, в пределах 3…14.
fn kids_of(men: u32) -> usize {
    ((men / MEN_PER_FIG).max(FIG_MIN as u32) as usize).min(FIG_MAX)
}

/// Строй: перекрашенный лист армий державы (кэш Q14) или серая рампа мятежников.
fn fig_image(
    art: &mut KingdomArt,
    images: &mut Assets<Image>,
    kingdom: Option<usize>,
    setup: &crate::data::world::PeriodSetup,
) -> Handle<Image> {
    let Some((rgb, w)) = art.army_sheets.as_ref() else {
        return Handle::default();
    };
    let key = kingdom.unwrap_or(usize::MAX);
    if let Some(h) = art.armies.get(&key) {
        return h.clone();
    }
    let color = kingdom
        .and_then(|k| setup.kingdoms.get(k))
        .map_or(NEUTRAL_COLOR, |k| k.color1);
    let img = recolor(rgb, w, &art.ramps[color as usize % art.ramps.len()]);
    let h = images.add(sprite_image(img));
    art.armies.insert(key, h.clone());
    h
}

/// Фигурки отрядов: строй, направление, моральные полоски, знамёна, выбор, перетаскивание.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn scene_sync(
    mut commands: Commands,
    time: Res<Time>,
    data: Option<Res<GameData>>,
    session: Option<Res<Session>>,
    world: Option<Res<SimWorldRes>>,
    tables: Option<Res<SimTablesRes>>,
    mut art: Option<ResMut<KingdomArt>>,
    strat: Option<Res<StratWorld>>,
    mut images: ResMut<Assets<Image>>,
    mut scene: ResMut<Scene>,
    fig_root: Option<Single<Entity, With<FigRoot>>>,
    mut blocks: Query<
        (
            Entity,
            &mut SceneFig,
            &mut Transform,
            &mut Visibility,
            &Children,
        ),
        Without<FigBar>,
    >,
    mut parts: Query<(Entity, &mut FigPart, &mut Transform, &mut Sprite), Without<SceneFig>>,
    // полоска морали, знамя и кольцо выбора одним запросом (у систем не больше 16 параметров)
    mut marks: Query<
        (
            Entity,
            Option<&mut FigBar>,
            Option<&mut FigBanner>,
            Option<&mut FigRing>,
            &mut Sprite,
            &mut Visibility,
        ),
        (
            Or<(With<FigBar>, With<FigBanner>, With<FigRing>)>,
            Without<FigPart>,
            Without<SceneFig>,
        ),
    >,
    mut drag_rect: Query<
        (&mut Sprite, &mut Transform, &mut Visibility),
        (
            With<DragRect>,
            Without<SceneFig>,
            Without<FigPart>,
            Without<FigBar>,
            Without<FigBanner>,
            Without<FigRing>,
        ),
    >,
) {
    let Some(fig_root) = fig_root else { return };
    let fig_root = *fig_root;
    let Some(world) = world else { return };
    let w = &world.0;
    let Some(bid) = scene.battle else {
        // выход на карту: фигурок на поле нет
        for (e, ..) in &mut blocks {
            commands.entity(e).despawn_children();
            commands.entity(e).despawn();
        }
        return;
    };
    let mut gone = |cmds: &mut Commands| {
        for (e, ..) in &mut blocks {
            cmds.entity(e).despawn_children();
            cmds.entity(e).despawn();
        }
    };
    let Some(b) = w.armies.battles.get(&bid) else {
        // бой кончился: табличку исхода открывает Q15
        gone(&mut commands);
        scene.battle = None;
        scene.figs.clear();
        scene.group.clear();
        scene.selected = None;
        scene.rt = false;
        return;
    };
    // realtime-бой рисует `battle_rt_view.rs`: фигурок-отрядов нет
    if w.rt_leads(bid) {
        gone(&mut commands);
        for (_, _, mut vis) in &mut drag_rect {
            vis.set_if_neq(Visibility::Hidden);
        }
        return;
    }
    let (Some(f), Some(art), Some(strat), Some(tables)) = (
        w.combat.fights.get(&bid),
        art.as_deref_mut(),
        strat.as_deref(),
        tables.as_deref(),
    ) else {
        return;
    };
    let (Some(data), Some(session)) = (data.as_deref(), session.as_deref()) else {
        return;
    };
    let setup = data.world.period(session.period);
    let a = &strat.defs.army;
    let levels = &tables.battle.levels;
    let t = time.elapsed_secs();
    let dt = time.delta_secs();
    // фигурки по бойцам (новые бойцы — с начала поля)
    let mut counts = [0usize; 2];
    for (i, _) in f.fighters.iter().enumerate() {
        if scene.figs.len() <= i {
            let side = f.fighters[i].side;
            let n = counts[crate::sim::battle::side_index(side)];
            counts[crate::sim::battle::side_index(side)] += 1;
            let p = start_pos(b.kind, side, n);
            scene.figs.push(Fig {
                pos: p,
                to: p,
                dir: if side == Side::Attacker { 6 } else { 2 },
            });
        }
    }
    // лишние фигурки отрядов
    for (e, fig, ..) in &mut blocks {
        if fig.idx >= f.fighters.len() {
            commands.entity(e).despawn_children();
            commands.entity(e).despawn();
        }
    }
    let mut seen = vec![false; f.fighters.len()];
    for (e, fig, mut tf, mut vis, children) in &mut blocks {
        seen[fig.idx] = true;
        let x = &f.fighters[fig.idx];
        let f0 = &mut scene.figs[fig.idx];
        let d = f0.to - f0.pos;
        let step = SPEED * dt;
        let walking = d.length() > step;
        if walking {
            f0.pos += d.normalize_or_zero() * step;
            f0.dir = dir_of(d.normalize_or_zero());
        } else {
            f0.pos = f0.to;
        }
        tf.translation = Vec3::new(f0.pos.x, -f0.pos.y, 0.5);
        let active = x.state == FState::Fighting && x.men > 0;
        vis.set_if_neq(if active {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        // фигурки в строю: число по людям, место по построению
        let n = kids_of(x.men);
        if fig.kids != n {
            for c in children.iter() {
                if parts.get(c).is_ok() {
                    commands.entity(c).despawn();
                }
            }
            let image = fig_image(
                art,
                &mut images,
                x.src
                    .army()
                    .and_then(|a| w.armies.get(a))
                    .and_then(|a| a.owner),
                setup,
            );
            let layout = art.army_layout.clone().unwrap_or_default();
            for k in 0..n {
                commands.spawn((
                    ChildOf(e),
                    FigPart(k),
                    Sprite::from_atlas_image(
                        image.clone(),
                        TextureAtlas {
                            layout: layout.clone(),
                            index: 0,
                        },
                    ),
                    anchor(a.origin, [0, 0, a.frame[0], a.frame[1]]),
                    Transform::from_xyz(0.0, 0.0, 0.0),
                ));
            }
        }
        let front = dir_vec(f0.dir);
        let right = Vec2::new(-front.y, front.x);
        let layout = form_layout(x.formation.kind, x.formation.density, n);
        let rows = if walking {
            (a.walk_rows, 14.0, 0)
        } else {
            (a.idle_rows, 7.0, a.walk_rows)
        };
        for c in children.iter() {
            let Ok((_, fp, mut pt, mut ps)) = parts.get_mut(c) else {
                continue;
            };
            if fp.0 >= n {
                ps.color = Color::srgba(0.0, 0.0, 0.0, 0.0);
                continue;
            }
            ps.color = Color::WHITE;
            let (lx, ly) = layout[fp.0];
            let off = right * lx + front * ly;
            pt.translation = Vec3::new(off.x, -off.y, ly * 0.0004);
            if let Some(atlas) = ps.texture_atlas.as_mut() {
                let frame = ((t * rows.1) as u32 + fp.0 as u32 * 2) % rows.0.max(1);
                atlas.index = ((rows.2 + frame) * a.dirs + f0.dir as u32) as usize;
            }
        }
        // полоска морали, знамя, кольцо выбора
        let banner = x
            .src
            .army()
            .and_then(|a| w.armies.get(a))
            .and_then(|a| a.owner);
        for c in children.iter() {
            let Ok((_, bar, ban, ring, mut bs, mut bv)) = marks.get_mut(c) else {
                continue;
            };
            if bar.is_some() {
                let m = x.morale.clamp(levels.min, levels.max);
                bs.custom_size = Some(Vec2::new((m as f32 * 4.0).max(1.0), 4.0));
                bs.color = super::battle_ui::morale_color(x.morale, levels);
                bv.set_if_neq(if active {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                });
            }
            if ban.is_some() {
                bv.set_if_neq(if active && banner.is_some() {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                });
            }
            if ring.is_some() {
                bv.set_if_neq(if scene.selected == Some(fig.idx) && active {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                });
            }
        }
    }
    // новые бойцы — фигурки отряда
    for i in (0..f.fighters.len()).rev() {
        if seen[i] {
            continue;
        }
        let x = &f.fighters[i];
        let fig = commands
            .spawn((
                ChildOf(fig_root),
                SceneFig { idx: i, kids: 0 },
                Sprite::from_color(Color::srgba(0.0, 0.0, 0.0, 0.0), Vec2::splat(1.0)),
                Transform::from_translation(Vec3::new(
                    scene.figs[i].pos.x,
                    -scene.figs[i].pos.y,
                    0.5,
                )),
                Visibility::Inherited,
            ))
            .id();
        commands.spawn((
            ChildOf(fig),
            FigBar,
            Sprite::from_color(Color::srgb(0.35, 0.85, 0.3), Vec2::new(4.0, 4.0)),
            Anchor::TOP_LEFT,
            Transform::from_xyz(-20.0, 40.0, 0.05),
        ));
        let banner = x
            .src
            .army()
            .and_then(|a| w.armies.get(a))
            .and_then(|a| a.owner)
            .and_then(|k| art.army_flags.get(&k).cloned());
        let (img, layout) = match (banner, art.banner_layout.clone()) {
            (Some(b), Some(l)) => (b, l),
            _ => (
                fig_image(
                    art,
                    &mut images,
                    x.src
                        .army()
                        .and_then(|a| w.armies.get(a))
                        .and_then(|a| a.owner),
                    setup,
                ),
                art.army_layout.clone().unwrap_or_default(),
            ),
        };
        commands.spawn((
            ChildOf(fig),
            FigBanner,
            Sprite::from_atlas_image(img, TextureAtlas { layout, index: 0 }),
            Transform::from_xyz(6.0, 52.0, 0.04),
            Visibility::Hidden,
        ));
        commands.spawn((
            ChildOf(fig),
            FigRing,
            Sprite::from_color(Color::srgba(0.95, 0.75, 0.2, 0.5), Vec2::splat(30.0)),
            Anchor::CENTER,
            Transform::from_xyz(0.0, -6.0, -0.001),
            Visibility::Hidden,
        ));
    }
    // прямоугольник перетаскивания
    for (mut sp, mut tf, mut vis) in &mut drag_rect {
        match scene.drag {
            Some((a, b)) => {
                let (x0, y0) = (a.x.min(b.x), a.y.min(b.y));
                let (w0, h0) = ((a.x - b.x).abs().max(2.0), (a.y - b.y).abs().max(2.0));
                sp.custom_size = Some(Vec2::new(w0, h0));
                tf.translation = Vec3::new(x0, -y0, 0.4);
                vis.set_if_neq(Visibility::Inherited);
            }
            None => {
                vis.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// HUD вида
// ---------------------------------------------------------------------------------------------

/// Подпись пересборки HUD: бой, фаза, фильтр, выбор, раунд, воины и мораль сторон,
/// построение выбранного, сообщения, карточка, местность и небо. Струкра, а не тупл:
/// у туплов больше двенадцати полей `PartialEq` не выводится.
#[derive(PartialEq)]
struct HudSig {
    battle: Option<BattleId>,
    phase: Phase,
    filter: Filter,
    selected: Option<usize>,
    round: u32,
    att: u32,
    def: u32,
    morale_a: i64,
    morale_d: i64,
    form: (u8, u8, u8, bool, bool, bool),
    msg: i32,
    men: u32,
    terrain: Terrain,
    kind: BattleKind,
    night: bool,
    weather: Weather,
    icons: usize,
    /// Realtime-бой: секунды боя, карточка (выносливость, стрелы, статус) и свои отряды (номер, полоска).
    rt: Option<(u64, [i32; 3], Vec<(usize, i32, bool)>)>,
}

/// Иконка отряда: у гвардии маршала (`knight`, `knight guard`) в `army_ui.json` своей нет (там «?») —
/// берём рыцарей, как на снимках оригинала (карточка «Рыцари»).
fn icon_of<'a>(
    va: &'a ViewArt,
    t: &crate::sim::SimTables,
    unit: crate::sim::army::UnitId,
) -> Option<&'a usize> {
    va.icon.get(t.army.def(unit).id.as_str())
}

/// Ряд значков своих отрядов: до 8 — крупные с шагом 50, больше — мелкие 35×35 в два ряда, как в оригинале
/// (`screenshots/ingame/141_battle_b3.png` и `09_battle-view_town-assault_deployment.png`).
struct Faces {
    big: bool,
    cell: i32,
    step: i32,
    per_row: usize,
}

impl Faces {
    fn of(n: usize) -> Self {
        let big = n <= 8;
        Faces {
            big,
            cell: if big { 41 } else { 31 },
            step: if big { 50 } else { 35 },
            per_row: if big { 8 } else { 12 },
        }
    }

    fn at(&self, n: usize) -> (i32, i32) {
        let (c, r) = (n % self.per_row, n / self.per_row);
        (350 + c as i32 * self.step, 682 + r as i32 * 40)
    }
}

/// Значок отряда боевого вида: `big` — 41×41, иначе 31×31.
fn face(
    va: &ViewArt,
    t: &crate::sim::SimTables,
    unit: crate::sim::army::UnitId,
    big: bool,
) -> Option<Sprite> {
    let n = *va.face.get(t.army.def(unit).id.as_str())?;
    let c = if big { 41.0 } else { 31.0 };
    let row = n / 16 + if big { 0 } else { va.face_rows };
    let p = Vec2::new((n % 16) as f32, row as f32) * 41.0;
    Some(Sprite {
        image: va.faces.clone(),
        rect: Some(Rect::from_corners(p, p + c)),
        ..default()
    })
}

/// Сторона боя игрока (и для курсоров Q25).
pub fn side_of_player(w: &crate::sim::SimWorld, bid: BattleId) -> Option<Side> {
    let k = w.player?;
    let b = w.armies.battles.get(&bid)?;
    let mine = |ids: &[crate::sim::army::ArmyId]| {
        ids.iter()
            .any(|a| w.armies.get(*a).is_some_and(|x| x.owner == Some(k)))
    };
    if b.attacker_kingdom == Some(k) || mine(&b.attackers) {
        Some(Side::Attacker)
    } else if b.defender_kingdom == Some(k) || mine(&b.defenders) {
        Some(Side::Defender)
    } else {
        None
    }
}

#[allow(clippy::too_many_arguments)]
fn scene_hud(
    mut commands: Commands,
    data: Option<Res<GameData>>,
    world: Option<Res<SimWorldRes>>,
    tables: Option<Res<SimTablesRes>>,
    va: Option<Res<ViewArt>>,
    strat: Option<Res<StratWorld>>,
    scene: Res<Scene>,
    hud_root: Option<Single<Entity, With<HudRoot>>>,
    decor_root: Option<Single<Entity, With<DecorRoot>>>,
    mut scene_root: Query<&mut Visibility, With<SceneRoot>>,
    mut hits: ResMut<SceneHits>,
    mut last: Local<Option<HudSig>>,
    mut last_decor: Local<Option<(BattleId, Terrain, BattleKind)>>,
) {
    let (Some(hud_root), Some(decor_root)) = (hud_root, decor_root) else {
        return;
    };
    let hud_root = *hud_root;
    let decor_root = *decor_root;
    let (Some(world), Some(tables), Some(va), Some(strat), Some(data)) =
        (world, tables, va, strat, data)
    else {
        return;
    };
    let w = &world.0;
    for mut v in &mut scene_root {
        v.set_if_neq(if scene.battle.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    let Some(bid) = scene.battle else {
        if last.is_some() {
            *last = None;
            *last_decor = None;
            hits.hud.clear();
            commands.entity(hud_root).despawn_children();
            commands.entity(decor_root).despawn_children();
        }
        return;
    };
    let Some(b) = w.armies.battles.get(&bid) else {
        return;
    };
    let f = w.combat.fights.get(&bid);
    let round = f.map_or(0, |f| f.round);
    let (am, dm) = f.map_or((0, 0), |f| {
        (f.side_men(Side::Attacker), f.side_men(Side::Defender))
    });
    let morale = |s: Side| -> i64 {
        let (m, n) = f.map_or((0, 0), |f| {
            let xs: Vec<&crate::sim::battle::Fighter> = f
                .fighters
                .iter()
                .filter(|x| x.side == s && x.state == FState::Fighting)
                .collect();
            (xs.iter().map(|x| x.morale).sum::<i64>(), xs.len())
        });
        if n > 0 { m / n as i64 } else { 10 }
    };
    let (amor, dmor) = (morale(Side::Attacker), morale(Side::Defender));
    let sel = scene.selected;
    let fsig = sel.and_then(|i| {
        f.and_then(|f| {
            let x = f.fighters.get(i)?;
            Some((
                x.formation.kind as u8,
                x.formation.density as u8,
                x.formation.facing,
                x.formation.stand_ground,
                x.formation.hold_fire,
                false,
            ))
        })
    });
    let card = sel.and_then(|i| f.and_then(|f| f.fighters.get(i)));
    let icons = f.map_or(0, |f| {
        f.fighters
            .iter()
            .filter(|x| x.state == FState::Fighting && x.src.army().is_some())
            .count()
    });
    let rt = w.rt_battle(bid);
    let me = side_of_player(w, bid);
    let own: Vec<usize> = rt.map_or(Vec::new(), |rt| {
        (0..rt.squads.len())
            .filter(|&i| {
                let s = &rt.squads[i];
                s.player && !s.tower && Some(s.side) == me && s.alive > 0 && s.status.on_field()
            })
            .collect()
    });
    let levels = &tables.battle.levels;
    let rsel = sel.and_then(|i| rt?.squads.get(i));
    // у кого в группе есть палатка и колчан: `true` — уже идут за стрелами
    let tents = rt.and_then(|rt| {
        let mut own = scene.group.iter().filter_map(|&i| rt.squads.get(i));
        own.find(|s| s.tent.is_some() && s.arrows_max > 0)
            .map(|s| matches!(s.order, Order::Reload { .. }))
    });
    let rt_sig = rt.map(|rt| {
        (
            if scene.phase == Phase::Fight {
                rt.now() / 1000
            } else {
                0
            },
            rsel.map_or([0; 3], |s| {
                let tent = s.camped as i32 * 16 + s.reloading() as i32 * 32;
                [s.stamina / 10, s.arrows, s.status as i32 + tent]
            }),
            own.iter()
                .map(|&i| {
                    let (k, _) = rt_view::gauge(&rt.squads[i], scene.filter, levels);
                    (i, (k * 26.0).ceil() as i32, scene.group.contains(&i))
                })
                .collect::<Vec<_>>(),
        )
    });
    let sig = HudSig {
        battle: scene.battle,
        phase: scene.phase,
        filter: scene.filter,
        selected: sel,
        round,
        att: am,
        def: dm,
        morale_a: amor,
        morale_d: dmor,
        form: {
            let mut f = fsig.unwrap_or((0, 0, 0, false, false, false));
            f.5 = tents.is_some();
            f
        },
        msg: scene.msg.len() as i32,
        men: card.map_or(0, |x| x.men),
        terrain: b.terrain,
        kind: b.kind,
        night: b.night,
        weather: b.weather,
        icons,
        rt: rt_sig,
    };
    // декор: местность и тип боя
    let dsig = (bid, b.terrain, b.kind);
    if w.rt_leads(bid) {
        // поле рисует `battle_rt_view.rs`
        if last_decor.take().is_some() {
            commands.entity(decor_root).despawn_children();
        }
    } else if *last_decor != Some(dsig) {
        *last_decor = Some(dsig);
        commands.entity(decor_root).despawn_children();
        rebuild_decor(&mut commands, decor_root, b, &strat, &va);
    }
    if last.as_ref() == Some(&sig) {
        return;
    }
    *last = Some(sig);
    commands.entity(hud_root).despawn_children();
    let mut p = Paint {
        commands: &mut commands,
        parent: hud_root,
        origin: (0, 0),
        hits: Vec::new(),
        fills: 0,
    };
    let prov = data
        .world
        .province(b.province)
        .map_or_else(|| "?".into(), |x| x.name.ru.clone());
    // --- верхняя панель: медальоны, мораль, табличка, щиты
    p.fill(BACK, 0, 0, 1024, 64);
    p.fill(EDGE, 0, 63, 1024, 1);
    let marshals = |side: Side| -> (Option<crate::sim::army::ArmyId>, Option<u16>) {
        let ids = match side {
            Side::Attacker => &b.attackers,
            Side::Defender => &b.defenders,
        };
        for &a in ids {
            if let Some(x) = w.armies.get(a)
                && let Some(m) = x.marshal
                && let Some(kn) = x.owner.and_then(|k| w.kingdoms[k].court.get(m))
            {
                return (Some(a), Some(kn.portrait));
            }
        }
        (None, None)
    };
    let portrait = |p: &mut Paint, x: i32, port: Option<u16>| match port {
        Some(i) => {
            let [sx, sy, sw, sh] = portrait_src(i);
            p.commands.spawn((
                ChildOf(p.parent),
                Sprite {
                    image: va.portraits.clone(),
                    rect: Some(Rect::new(
                        sx as f32,
                        sy as f32,
                        (sx + sw) as f32,
                        (sy + sh) as f32,
                    )),
                    custom_size: Some(Vec2::new(48.0, 48.0)),
                    ..default()
                },
                Anchor::TOP_LEFT,
                Transform::from_xyz(x as f32, -8.0, 0.3),
            ));
        }
        None => p.fill(GREY, x, 8, 48, 48),
    };
    let bar = |p: &mut Paint, x: i32, m: i64| {
        let c = super::battle_ui::morale_color(m, levels);
        for i in 0..levels.max.max(1) as i32 {
            p.fill(
                if (i as i64) < m {
                    c
                } else {
                    Color::srgba(0.0, 0.0, 0.0, 0.6)
                },
                x + i * 13,
                22,
                12,
                10,
            );
        }
    };
    let shield = |p: &mut Paint, x: i32, side: Side, army: Option<crate::sim::army::ArmyId>| {
        let bonus = army.and_then(|a| w.combat.edges.get(&a)).map_or(0, |e| {
            e.tactics_pct + e.guard_attack_pct + e.night_attack_pct + e.ranged_damage_pct
        });
        p.fill(
            if side == Side::Attacker { ATT } else { DEF },
            x,
            10,
            36,
            44,
        );
        p.fill(EDGE, x - 1, 9, 38, 1);
        if bonus > 0 {
            p.fill(GOLD, x + 15, 28, 6, 6);
        }
    };
    let (aa, pa) = marshals(Side::Attacker);
    let (ad, pd) = marshals(Side::Defender);
    portrait(&mut p, 8, pa);
    bar(&mut p, 64, amor);
    shield(&mut p, 202, Side::Attacker, aa);
    p.fill(Color::srgba(0.06, 0.05, 0.04, 0.9), 360, 6, 304, 52);
    p.fill(EDGE, 359, 5, 306, 1);
    p.fill(EDGE, 359, 57, 306, 1);
    p.text(
        super::battle_ui::title_ru(w, b).to_owned(),
        "old_eng_18",
        GOLD,
        360,
        14,
        304.0,
        Align::Center,
    );
    let (mine, theirs) = match side_of_player(w, bid) {
        Some(Side::Attacker) => (am, dm),
        _ => (dm, am),
    };
    p.text(
        format!("{} · {}", prov, status_ru(mine, theirs)),
        "arial_10",
        SOFT,
        360,
        38,
        304.0,
        Align::Center,
    );
    shield(&mut p, 684, Side::Defender, ad);
    bar(&mut p, 732, dmor);
    portrait(&mut p, 968, pd);
    // --- правая колонка: выход, день/ночь, фильтры F5…F9
    p.button("Выйти", 8, 70, 52, 20, false, Act::Exit);
    p.fill(EDGE, 984, 68, 34, 34);
    p.fill(
        if b.night {
            Color::srgb(0.75, 0.78, 0.85)
        } else {
            Color::srgb(0.95, 0.80, 0.30)
        },
        986,
        70,
        30,
        30,
    );
    for (i, f) in Filter::ALL.into_iter().enumerate() {
        p.button(
            f.label(),
            982,
            110 + i as i32 * 26,
            38,
            22,
            scene.filter == f,
            Act::Filter(f),
        );
    }
    // --- нижняя панель: карточка, команды, значки, миникарта
    p.fill(BACK, 0, 640, 1024, 128);
    p.fill(EDGE, 0, 640, 1024, 1);
    p.fill(BTN, 4, 644, 202, 120);
    p.fill(EDGE, 4, 644, 202, 1);
    if let Some(x) = card {
        let name = super::battle_ui::fighter_label(&tables, x);
        if let Some(sprite) = face(&va, &tables, x.unit, true) {
            p.commands.spawn((
                ChildOf(p.parent),
                sprite,
                Anchor::TOP_LEFT,
                Transform::from_xyz(12.0, -654.0, 0.3),
            ));
        } else if let Some(&n) = icon_of(&va, &tables, x.unit) {
            p.commands.spawn((
                ChildOf(p.parent),
                Sprite {
                    image: va.icons.clone(),
                    rect: Some(Rect::new(
                        (n % 16) as f32 * 44.0,
                        (n / 16) as f32 * 70.0,
                        ((n % 16) as f32 + 1.0) * 44.0,
                        ((n / 16) as f32 + 1.0) * 70.0,
                    )),
                    custom_size: Some(Vec2::new(44.0, 70.0)),
                    ..default()
                },
                Anchor::TOP_LEFT,
                Transform::from_xyz(10.0, -652.0, 0.3),
            ));
        }
        p.text(name, "mon_cor_14", LIGHT, 62, 650, 138.0, Align::Left);
        // ступени опыта
        for s in 0..4 {
            p.fill(
                if s <= x.level as i32 { GOLD } else { GREY },
                62 + s * 10,
                672,
                7,
                7,
            );
        }
        let m = x.morale.clamp(levels.min, levels.max);
        let c = super::battle_ui::morale_color(x.morale, levels);
        for i in 0..levels.max.max(1) as i32 {
            p.fill(
                if (i as i64) < m {
                    c
                } else {
                    Color::srgba(0.0, 0.0, 0.0, 0.6)
                },
                62 + i * 8,
                690,
                7,
                8,
            );
        }
        let line = match (rsel, scene.filter) {
            (Some(s), Filter::Stamina) => format!("Выносливость: {} %", s.stamina / 10),
            (Some(s), Filter::Arrows) if s.arrows_max > 0 => {
                format!("Стрелы: {} / {}", s.arrows, s.arrows_max)
            }
            (_, f) => f.value(
                x.men,
                x.men0,
                x.morale,
                x.level,
                tables.battle.unit(x.unit).ranged,
            ),
        };
        p.text(line, "arial_10", SOFT, 10, 712, 190.0, Align::Left);
        let st = super::battle_ui::state_ru(x);
        if let Some(s) = rsel.filter(|_| st.is_empty()) {
            p.text(
                format!("{} / {} · {}", s.alive, s.n0, rt_view::status_label(s)),
                "arial_10",
                SOFT,
                10,
                730,
                190.0,
                Align::Left,
            );
        }
        if !st.is_empty() {
            p.text(st, "arial_10", RED, 10, 730, 190.0, Align::Left);
        }
    }
    // команды построений и развёртывания
    let on = |k: FormKind| fsig.is_some_and(|s| s.0 == k as u8);
    let dn = |d: Density| fsig.is_some_and(|s| s.1 == d as u8);
    let st = fsig.is_some_and(|s| s.3);
    let ho = fsig.is_some_and(|s| s.4);
    p.button(
        "I шеренги",
        216,
        650,
        72,
        26,
        on(FormKind::Line),
        Act::Form(FormKind::Line),
    );
    p.button(
        "Q квадрат",
        292,
        650,
        68,
        26,
        on(FormKind::Square),
        Act::Form(FormKind::Square),
    );
    p.button(
        "W клин",
        364,
        650,
        56,
        26,
        on(FormKind::Wedge),
        Act::Form(FormKind::Wedge),
    );
    p.button(
        "N чаще",
        428,
        650,
        56,
        26,
        dn(Density::Narrow),
        Act::Density(Density::Narrow),
    );
    p.button(
        "D реже",
        488,
        650,
        56,
        26,
        dn(Density::Wide),
        Act::Density(Density::Wide),
    );
    p.button("E", 552, 650, 26, 26, false, Act::Wheel(-1));
    p.button("R", 582, 650, 26, 26, false, Act::Wheel(1));
    p.button("G стоять", 616, 650, 66, 26, st, Act::Stand);
    p.button("F молча", 686, 650, 62, 26, ho, Act::Hold);
    if let Some(on) = tents {
        p.button("T стрелы", 752, 650, 66, 26, on, Act::Reload);
    }
    if scene.phase == Phase::Deploy {
        p.button("Начать бой", 216, 684, 120, 28, true, Act::Begin);
    } else {
        let line = match rt {
            Some(rt) => format!("бой {}:{:02}", rt.now() / 60_000, rt.now() / 1000 % 60),
            None => format!("раунд {round}"),
        };
        p.text(line, "mon_cor_14", SOFT, 216, 690, 120.0, Align::Left);
    }
    if rt.is_some() && scene.phase == Phase::Fight {
        p.button("Отступить", 216, 716, 120, 24, false, Act::Retreat);
    }
    if !scene.msg.is_empty() {
        let (x, y) = if rt.is_some() { (70, 74) } else { (346, 692) };
        p.text(
            scene.msg.clone(),
            "arial_10",
            GOLD,
            x,
            y,
            400.0,
            Align::Left,
        );
    }
    // realtime-бой: значки своих отрядов — кнопки выбора с полоской фильтра; миникарта — `battle_rt_view.rs`
    if let Some(rt) = rt {
        let faces = Faces::of(own.len());
        for (n, &i) in own.iter().take(faces.per_row * 2).enumerate() {
            let s = &rt.squads[i];
            let (x0, y0) = faces.at(n);
            let c = faces.cell;
            if scene.group.contains(&i) {
                p.fill(GOLD, x0 - 2, y0 - 2, c + 4, c + 7);
            }
            match face(&va, &tables, s.unit, faces.big) {
                Some(sprite) => {
                    p.commands.spawn((
                        ChildOf(p.parent),
                        sprite,
                        Anchor::TOP_LEFT,
                        Transform::from_xyz(x0 as f32, -y0 as f32, 0.3),
                    ));
                }
                None => p.fill(BTN, x0, y0, c, c),
            }
            let (k, c) = rt_view::gauge(s, scene.filter, levels);
            let w = faces.cell;
            p.fill(Color::BLACK, x0, y0 + w, w, 4);
            p.fill(c, x0, y0 + w + 1, (k * w as f32).ceil() as i32, 2);
            p.hits.push(Hit {
                rect: IRect::new(x0, y0, w, w + 4),
                act: Act::Pick(i),
            });
        }
        hits.hud = p.hits;
        return;
    }
    // значки отрядов и ромбовидная миникарта
    let xs: Vec<(usize, &crate::sim::battle::Fighter)> = f.map_or(Vec::new(), |f| {
        f.fighters
            .iter()
            .enumerate()
            .filter(|(_, x)| {
                x.state == FState::Fighting
                    && x.src.army().is_some()
                    && !matches!(x.src, Src::Guard(_))
            })
            .collect()
    });
    for (n, (i, x)) in xs.iter().take(18).enumerate() {
        let x0 = 764 + (n % 9) as i32 * 29;
        let y0 = 648 + (n / 9) as i32 * 46;
        if scene.selected == Some(*i) {
            p.fill(GOLD, x0 - 1, y0 - 1, 28, 42);
        }
        if let Some(&ic) = icon_of(&va, &tables, x.unit) {
            p.commands.spawn((
                ChildOf(p.parent),
                Sprite {
                    image: va.icons.clone(),
                    rect: Some(Rect::new(
                        (ic % 16) as f32 * 44.0,
                        (ic / 16) as f32 * 70.0,
                        ((ic % 16) as f32 + 1.0) * 44.0,
                        ((ic / 16) as f32 + 1.0) * 70.0,
                    )),
                    custom_size: Some(Vec2::new(26.0, 41.0)),
                    ..default()
                },
                Anchor::TOP_LEFT,
                Transform::from_xyz(x0 as f32, -(y0 + 1) as f32, 0.3),
            ));
        } else {
            p.fill(
                if x.side == Side::Attacker { ATT } else { DEF },
                x0,
                y0,
                26,
                40,
            );
        }
    }
    let c = Vec2::new(932.0, 706.0);
    p.commands.spawn((
        ChildOf(p.parent),
        Sprite::from_color(Color::srgb(0.75, 0.62, 0.35), Vec2::splat(104.0)),
        Anchor::CENTER,
        Transform::from_translation(Vec3::new(c.x, -c.y, 0.15))
            .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)),
    ));
    p.commands.spawn((
        ChildOf(p.parent),
        Sprite::from_color(Color::srgb(0.16, 0.15, 0.12), Vec2::splat(96.0)),
        Anchor::CENTER,
        Transform::from_translation(Vec3::new(c.x, -c.y, 0.16))
            .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)),
    ));
    for (i, x) in &xs {
        let pos = scene.figs.get(*i).map_or(c, |f| f.pos);
        let u = Vec2::new((pos.x - 512.0) / 512.0, (pos.y - 352.0) / 288.0);
        let r = Vec2::new((u.x - u.y) * 36.0, (u.x + u.y) * 36.0);
        p.fill(
            if x.side == Side::Attacker { ATT } else { DEF },
            (c.x + r.x) as i32,
            (c.y + r.y) as i32,
            3,
            3,
        );
    }
    hits.hud = p.hits;
}

// ---------------------------------------------------------------------------------------------
// декор поля и погода
// ---------------------------------------------------------------------------------------------

/// Поле боя: цвет местности, пятна, деревья, река с плotoми, стена, палатки лагеря.
fn rebuild_decor(
    commands: &mut Commands,
    root: Entity,
    b: &crate::sim::army::Battle,
    strat: &StratWorld,
    va: &ViewArt,
) {
    let shades = terrain_shades(b.terrain);
    let base = shades[1];
    let shade = |k: usize| shades[k];
    let mut p = Paint {
        commands,
        parent: root,
        origin: (0, FIELD.y),
        hits: Vec::new(),
        fills: 0,
    };
    p.fill(base, 0, 0, 1024, 576);
    for i in 0..46 {
        let x = percent_hash(i, 7) as i32 % 980;
        let y = percent_hash(i, 13) as i32 % 540;
        let w = 40 + percent_hash(i, 17) as i32 % 70;
        let h = 24 + percent_hash(i, 19) as i32 % 40;
        p.fill(shades[(percent_hash(i, 23) % 3) as usize], x, y, w, h);
    }
    match b.terrain {
        Terrain::Forest => {
            for i in 0..26 {
                let Some(s) = strat.defs.tree_sprite(1, (i % 5) as u8) else {
                    continue;
                };
                let (fw, fh) = (
                    (s.rect[2] / s.cols.max(1)) as f32,
                    (s.rect[3] / s.rows.max(1)) as f32,
                );
                let x = 20 + percent_hash(i, 53) as i32 % 980;
                let y = 80 + percent_hash(i, 59) as i32 % 520;
                p.commands.spawn((
                    ChildOf(root),
                    atlas_sprite(
                        &va.objects,
                        [
                            s.rect[0],
                            s.rect[1],
                            s.rect[2] / s.cols.max(1),
                            s.rect[3] / s.rows.max(1),
                        ],
                    ),
                    anchor(s.origin, [0, 0, fw as u32, fh as u32]),
                    Transform::from_xyz(x as f32, -y as f32, 0.1),
                ));
            }
        }
        Terrain::Hills => {
            for i in 0..12 {
                let x = percent_hash(i, 61) as i32 % 960;
                let y = 70 + percent_hash(i, 67) as i32 % 500;
                p.fill(shade(0), x, y, 60, 26);
            }
        }
        Terrain::Mountains => {
            for i in 0..16 {
                let x = percent_hash(i, 71) as i32 % 960;
                let y = 70 + percent_hash(i, 73) as i32 % 500;
                p.fill(shade(0), x, y, 34, 22);
                p.fill(shade(2), x + 6, y - 6, 22, 10);
            }
        }
        Terrain::Water => {
            for i in 0..20 {
                let x = percent_hash(i, 79) as i32 % 960;
                let y = 70 + percent_hash(i, 83) as i32 % 500;
                p.fill(shade(2), x, y, 46, 6);
            }
        }
        Terrain::Plain => {}
    }
    match b.kind {
        BattleKind::RiverCross => {
            // река поперёк поля, атакующий на плотах посередине
            p.fill(Color::srgb(0.30, 0.45, 0.58), 540, 0, 120, 576);
            p.fill(shade(2), 536, 0, 6, 576);
            p.fill(shade(2), 658, 0, 6, 576);
            for i in 0..6 {
                let x = 452 + (i % 2) * 66;
                let y = 90 + (i / 2) * 150;
                p.fill(Color::srgb(0.45, 0.33, 0.20), x, y, 48, 26);
            }
        }
        // Q17: город, стены по участкам, ворота, башни и машины — слой `siege_ui` по осадным работам
        BattleKind::TownAssault | BattleKind::Siege => {}
        BattleKind::CampAssault | BattleKind::FortifiedCampAssault => {
            // палатки лагеря, укреплённый — с башнями
            for (x, y) in [(640, 110), (780, 250), (660, 410), (840, 470)] {
                p.fill(Color::srgb(0.78, 0.74, 0.62), x, y, 48, 38);
                p.fill(Color::srgb(0.55, 0.50, 0.40), x + 22, y - 8, 4, 10);
            }
            if b.kind == BattleKind::FortifiedCampAssault {
                for y in [80, 480] {
                    p.fill(Color::srgb(0.44, 0.41, 0.36), 596, y, 48, 56);
                    p.fill(GOLD, 616, y - 10, 6, 10);
                }
            }
        }
        _ => {}
    }
}

/// Что пересобирает эффекты поля: бой, его погода, листы загружены, «Облака / дождь».
type FxKey = (Option<BattleId>, Option<Weather>, bool, bool);

/// Погода и ночь: частицы листов `particles.in2` (те же, что над картой, Q26) и тёмная пелена
/// ночи. Переключатель «Облака / дождь» (`AtmoSettings`) гасит и капли над полем.
#[allow(clippy::too_many_arguments)]
fn scene_fx(
    mut commands: Commands,
    time: Res<Time>,
    world: Option<Res<SimWorldRes>>,
    scene: Res<Scene>,
    atmo: Option<Res<AtmoAssets>>,
    settings: Option<Res<AtmoSettings>>,
    fx_root: Option<Single<Entity, With<FxRoot>>>,
    mut drops: Query<(&mut Drop, &mut Transform), Without<FieldSplash>>,
    mut splashes: Query<
        (
            &mut FieldSplash,
            &mut Sprite,
            &mut Transform,
            &mut Visibility,
        ),
        Without<Drop>,
    >,
    mut last: Local<Option<FxKey>>,
    mut seed: Local<u64>,
    mut next: Local<usize>,
) {
    let Some(fx_root) = fx_root else { return };
    if *seed == 0 {
        *seed = 0x51f1_5eed_0b47_71e5;
    }
    let bid = scene.battle;
    let rain_on = settings.as_deref().is_none_or(|s| s.clouds_rain);
    // листы грузятся в фоне: пришли — пересобрать; погода боя меняется отладкой Shift+W
    let weather = bid
        .zip(world.as_deref())
        .and_then(|(bid, w)| w.armies.battles.get(&bid))
        .map(|b| b.weather);
    let key = (bid, weather, atmo.is_some(), rain_on);
    if *last != Some(key) {
        *last = Some(key);
        commands.entity(*fx_root).despawn_children();
        if let (Some(bid), Some(world)) = (bid, world.as_deref())
            && let Some(b) = world.armies.battles.get(&bid)
        {
            spawn_field_fx(
                &mut commands,
                *fx_root,
                b,
                atmo.as_deref().filter(|_| rain_on),
                &mut seed,
            );
        }
    }
    let Some(a) = atmo.as_deref() else { return };
    let dt = time.delta_secs().min(0.1);
    let t = time.elapsed_secs();
    let (top, h) = (FIELD.y as f32, FIELD.h as f32);
    let mut land: Vec<Vec2> = Vec::new();
    for (mut p, mut tf) in &mut drops {
        let v = p.vel;
        p.pos += v * dt;
        let mut x = p.pos.x;
        if p.sway > 0.0 {
            x += (t * 1.3 + p.phase).sin() * p.sway;
        }
        if p.vel.y > 200.0 && p.pos.y > p.land_y {
            if p.splash {
                land.push(p.pos + Vec2::new(4.0, 12.0));
            }
            p.pos.y = top + rnd(&mut seed) * 16.0;
            p.pos.x = rnd(&mut seed) * FIELD.w as f32;
            p.land_y = field_land_y(&mut seed);
        } else if p.pos.y > top + h {
            p.pos.y -= h;
        }
        p.pos.x = p.pos.x.rem_euclid(FIELD.w as f32);
        tf.translation = Vec3::new(x.rem_euclid(FIELD.w as f32), -p.pos.y, tf.translation.z);
    }
    // всплески: пул по кругу (лист выбран по местности при сборке)
    let total = splashes.iter().count();
    for at in land {
        if total == 0 {
            break;
        }
        let idx = *next % total;
        *next += 1;
        if let Some((mut s, mut sprite, mut tf, mut vis)) = splashes.iter_mut().nth(idx) {
            let d = &a.defs.drop_images[s.sheet];
            s.t = 0.0;
            sprite.rect = Some(rect(d.frame_rect(0, 0)));
            tf.translation = Vec3::new(at.x, -at.y.min(top + h - 2.0), tf.translation.z);
            *vis = Visibility::Inherited;
        }
    }
    for (mut s, mut sprite, _, mut vis) in &mut splashes {
        if *vis == Visibility::Hidden {
            continue;
        }
        let d = &a.defs.drop_images[s.sheet];
        s.t += dt;
        let frame = (s.t * SPLASH_FPS) as u32;
        if frame >= d.rows {
            *vis = Visibility::Hidden;
            continue;
        }
        sprite.rect = Some(rect(d.frame_rect(0, frame)));
    }
}

/// Где капля долетает до земли поля (y экрана).
fn field_land_y(seed: &mut u64) -> f32 {
    FIELD.y as f32 + 40.0 + rnd(seed) * (FIELD.h as f32 - 40.0)
}

/// Ночь, пелена непогоды и частицы боя `b`; `atmo` — листы `particles.in2` (нет — без капель:
/// ещё грузятся или «Облака / дождь» выключены).
fn spawn_field_fx(
    commands: &mut Commands,
    root: Entity,
    b: &Battle,
    atmo: Option<&AtmoAssets>,
    seed: &mut u64,
) {
    let field = Vec2::new(FIELD.w as f32, FIELD.h as f32);
    let top = FIELD.y as f32;
    if b.night {
        commands.spawn((
            ChildOf(root),
            NightVeil,
            Sprite::from_color(Color::srgba(0.05, 0.07, 0.16, 0.48), field),
            Anchor::TOP_LEFT,
            Transform::from_xyz(0.0, -top, 1.4),
            Visibility::Inherited,
        ));
    }
    let mw = battle_weather(b.weather);
    if !mw.precipitation() {
        return;
    }
    commands.spawn((
        ChildOf(root),
        WeatherVeil,
        Sprite::from_color(Color::srgba(0.80, 0.82, 0.85, haze(mw)), field),
        Anchor::TOP_LEFT,
        Transform::from_xyz(0.0, -top, 1.2),
        Visibility::Inherited,
    ));
    let Some(a) = atmo else { return };
    let snow = mw == MapWeather::Snow;
    let sheets: Vec<&ParticleSheet> = a.defs.air(snow).collect();
    if sheets.is_empty() {
        return;
    }
    let n = field_particle_count(mw, field.y);
    for i in 0..n {
        // дождь: поровну крупных, средних, мелких; снег — по записям particles.in2
        let k = i % sheets.len();
        let sheet = sheets[k];
        let pos = Vec2::new(rnd(seed) * field.x, top + rnd(seed) * field.y);
        let (vel, r, sway) = particle_motion(sheet, k, snow, seed);
        let mut sprite = atlas_sprite(&a.image(&sheet.file), r);
        sprite.color = Color::srgba(1.0, 1.0, 1.0, sheet.opacity());
        commands.spawn((
            ChildOf(root),
            Drop {
                pos,
                vel,
                sway,
                phase: rnd(seed) * std::f32::consts::TAU,
                land_y: field_land_y(seed),
                splash: !snow && k == 0,
            },
            sprite,
            Anchor::TOP_LEFT,
            Transform::from_xyz(pos.x, -pos.y, 1.3 + 0.01 * (2 - k.min(2)) as f32),
        ));
    }
    // всплески: суша (`plok_z`) или вода (`plok_w`) по местности боя
    if !snow {
        let water = b.terrain == Terrain::Water;
        let mut want: Vec<usize> = (0..a.defs.drop_images.len())
            .filter(|&i| a.defs.drop_images[i].on_water == water)
            .collect();
        if want.is_empty() {
            want = (0..a.defs.drop_images.len()).collect();
        }
        // листов всплесков нет совсем — нет и пула
        let pool = if want.is_empty() { 0 } else { FIELD_SPLASHES };
        for i in 0..pool {
            let sheet = want[i % want.len()];
            let d = &a.defs.drop_images[sheet];
            let mut sprite = atlas_sprite(&a.image(&d.file), d.frame_rect(0, 0));
            sprite.color = Color::srgba(1.0, 1.0, 1.0, d.opacity());
            commands.spawn((
                ChildOf(root),
                FieldSplash { t: 1.0, sheet },
                sprite,
                Transform::from_xyz(0.0, 0.0, 1.25),
                Visibility::Hidden,
            ));
        }
    }
    info!(
        "бой Q16: погода {} — частиц {n} по листам particles.in2",
        mw.ru()
    );
}

// ---------------------------------------------------------------------------------------------
// тесты
// ---------------------------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn status_adverbs_follow_ratio() {
        assert_eq!(status_ru(100, 0), "побеждены");
        assert_eq!(status_ru(200, 100), "разгромают врага");
        assert_eq!(status_ru(140, 100), "побеждают уверенно");
        assert_eq!(status_ru(110, 100), "побеждают с перевесом");
        assert_eq!(status_ru(100, 100), "схватка в равной борьбе");
        assert_eq!(status_ru(80, 100), "отступают под натиском");
        assert_eq!(status_ru(60, 100), "отступают крупно");
        assert_eq!(status_ru(40, 100), "разгромлены");
    }

    #[test]
    fn filters_are_f5_to_f9() {
        assert_eq!(Filter::ALL.len(), 5);
        assert_eq!(Filter::Experience.key(), KeyCode::F5);
        assert_eq!(Filter::Stamina.key(), KeyCode::F6);
        assert_eq!(Filter::Arrows.key(), KeyCode::F7);
        assert_eq!(Filter::Men.key(), KeyCode::F8);
        assert_eq!(Filter::Morale.key(), KeyCode::F9);
        assert!(Filter::ALL.iter().all(|f| !f.label().is_empty()));
        assert_eq!(Filter::default(), Filter::Morale);
        let v = Filter::Morale.value(24, 30, 7, 1, false);
        assert_eq!(v, "Мораль: 7 / 10");
        assert_eq!(
            Filter::Arrows.value(0, 0, 0, 0, true),
            "Стрелы: бьёт залпами"
        );
    }

    #[test]
    fn formation_layout_shapes() {
        // шеренги: ряды по плотности и числу
        let l = form_layout(FormKind::Line, Density::Narrow, 12);
        assert_eq!(l.len(), 12);
        let ys: BTreeSet<i32> = l.iter().map(|&(_, y)| (y / STEP) as i32).collect();
        assert_eq!(ys.len(), 4, "частая застройка — четыре ряда");
        let l2 = form_layout(FormKind::Line, Density::Normal, 6);
        let ys2: BTreeSet<i32> = l2.iter().map(|&(_, y)| (y / STEP) as i32).collect();
        assert_eq!(ys2.len(), 2);
        // квадрат — кольцо
        let sq = form_layout(FormKind::Square, Density::Normal, 8);
        assert_eq!(sq.len(), 8);
        // клин — V: пары симметричны
        let w = form_layout(FormKind::Wedge, Density::Normal, 5);
        assert_eq!(w.len(), 5);
        assert_eq!(w[1].0, -w[2].0);
        assert_eq!(w[3].0, -w[4].0);
        assert!(w[2].1 > 0.0 && w[4].1 > 0.0);
    }

    #[test]
    fn start_pos_puts_attacker_west_of_defender() {
        for k in [
            BattleKind::OpenField,
            BattleKind::Plunder,
            BattleKind::TownAssault,
            BattleKind::Siege,
            BattleKind::RiverCross,
            BattleKind::CampAssault,
            BattleKind::FortifiedCampAssault,
        ] {
            let a = start_pos(k, Side::Attacker, 0);
            let d = start_pos(k, Side::Defender, 0);
            assert!(a.x < d.x, "{k:?}");
        }
    }

    #[test]
    fn kids_clamp_and_terrain_colors() {
        assert_eq!(kids_of(0), FIG_MIN);
        assert_eq!(kids_of(40), 10);
        assert_eq!(kids_of(100_000), FIG_MAX);
        let cs: Vec<Terrain> = [
            Terrain::Plain,
            Terrain::Forest,
            Terrain::Hills,
            Terrain::Mountains,
            Terrain::Water,
        ]
        .into_iter()
        .collect();
        let cols: Vec<Color> = cs.iter().map(|&t| terrain_color(t)).collect();
        for i in 0..cols.len() {
            for j in i + 1..cols.len() {
                assert_ne!(cols[i], cols[j]);
            }
        }
    }
}
