//! Боевой вид realtime-боя (Q28): сцена на живом поле [`RtBattle`] — бой, который ведёт игрок.
//!
//! * **Поле** — карта-шаблон оригинала (`web/prepare_battle_maps.py`): земля — один квад 1024 × 576 с
//!   шейдером `shaders/battle_ground.wgsl`, деревья, кусты, камни и дома — спрайты. Проекция та же, что у
//!   стратегической карты: экран = (x, y · 9/16), 1 px поля = 1 px экрана, камера [`Scene::cam`].
//! * **Бойцы** — каждый своим спрайтом (`units/<лист>.png`: 8 сторон × кадры, индексы палитры),
//!   перекраска палитрой в цвет державы; место между тиками — по скорости последнего тика. Павшие лежат
//!   столько, сколько длится анимация `die` листа.
//! * **Рисование** — список спрайтов [`Batch`] собирается заново каждый кадр (только то, что в окне поля) и
//!   раскладывается по пулу сущностей: бойцы, снаряды, розетки выбора, вымпелы, полоски, стена, миникарта.
//! * **Приказы** — `SimWorld::rt_order`: ЛКМ — отряд, рамка — несколько, Shift — добавить, двойной щелчок —
//!   все такие же в окне, A — все; ПКМ — идти (дважды — бегом) или бить врага (дважды — натиск), протяжка
//!   ПКМ — место и сторона строя, ПКМ по миникарте — идти туда; S — стой; остальное — клавиши и кнопки `battle_view.rs`.
//!
//! Схема, источники и отступления — `docs/BATTLE-RT.md`.

use std::collections::HashMap;

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageLoaderSettings, ImageSampler};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use bevy::sprite::Anchor;
use bevy::sprite_render::{Material2d, Material2dPlugin, MeshMaterial2d};

use super::assets::RawBytes;
use super::battle_view::{FIELD, Fig, Filter, Phase, Scene, SceneHits, SceneRoot, side_of_player};
use super::load::{GameData, Session};
use super::sim::{SimTablesRes, SimWorldRes};
use super::strat::{KingdomArt, atlas_sprite, rgba, sprite_image};
use super::ui::UiPointer;
use crate::sim::army::{BattleId, Side};
use crate::sim::battle_nav::{Castle, Piece, PieceKind, castle};
use crate::sim::battle_rt::{
    Act, Man, OpeningKind, P, PX, Projectile, RtBattle, RtSquad, STAMINA, Status, dir8,
};
use crate::sim::battle_rt_world::RtOrder;
use crate::sim::siege::{SiegeWorks, WallLevel};
use crate::view::raster::Rgba;
use crate::view::strat_tex::kingdom_flag;
use crate::view::{Place, virtual_to_world};

/// Сжатие по y: 16:9, как у всей графики оригинала.
pub const SQUASH: f32 = 9.0 / 16.0;
/// Окно поля на доске и его середина.
const WIN: Vec2 = Vec2::new(FIELD.w as f32, FIELD.h as f32);
const WIN_AT: Vec2 = Vec2::new(FIELD.x as f32, FIELD.y as f32);
/// Миникарта — ромб 2:1 справа внизу (как в оригинале): середина и полуоси.
pub const MINI: Vec2 = Vec2::new(909.0, 703.0);
pub const MINI_R: Vec2 = Vec2::new(108.0, 54.0);
/// ПКМ по миникарте не дальше этого от метки врага — приказ «бить».
const MINI_SNAP: f32 = 8.0;
/// Прокрутка: px/с и поле у края доски.
const SCROLL: f32 = 900.0;
const EDGE: f32 = 6.0;
/// Попадание в бойца, зазор щелчка, двойной щелчок (с).
const PICK: f32 = 20.0;
const SLOP: f32 = 5.0;
const DOUBLE: f32 = 0.35;
/// Высота тела бойца: середина спрайта над точкой ног, px.
const BODY: f32 = 18.0;
/// Середина высоты стены над землёй, px: куда щёлкают.
const WALL_MID: f32 = 50.0;
/// Настил на своём куске стены стоит перед его зубцами (`CAPS`), но за зубцами следующего к югу.
const CAPS: i64 = 44;
const ON_WALL: i64 = 68;
const ON_TOWER: i64 = 96;
/// Доски настила над зубцами в картинке зубцов южной стены, px.
const BOARDS: i32 = 11;
/// Вымпел над серединой отряда: лист 40 × 80 × 15 кадров по 66 мс, точка древка (18, 76).
const FLAG_W: u32 = 40;
const FLAG_H: u32 = 80;
const FLAG_ROWS: u32 = 15;
const FLAG_MS: u64 = 66;
const FLAG_COLS: u32 = 32;
/// Цвет без державы (мятежники), как у фигур Q14.
const NEUTRAL: u8 = 0;

/// Слои внутри корня (локальный z; корень — [`Z_ROOT`] от сцены).
const Z_ROOT: f32 = 0.35;
const Z_FLAT: f32 = 0.01;
const Z_ROSE: f32 = 0.02;
const Z_DEAD: f32 = 0.03;
/// Стоящее: `Z_STAND + y / размер × Z_SPAN`.
const Z_STAND: f32 = 0.1;
const Z_SPAN: f32 = 0.6;
const Z_AIR: f32 = 0.8;
const Z_BAR: f32 = 0.9;
/// Миникарта — над нижней панелью HUD.
const Z_MINI: f32 = 3.0;
const Z_MASK: f32 = 3.2;

const MINE: Color = Color::srgb(0.25, 0.45, 1.0);
const FOE: Color = Color::srgb(0.95, 0.20, 0.12);
const PICKED: Color = Color::srgb(1.0, 0.95, 0.45);

// ------------------------------------------------------------------------------------- материал земли

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct BattleGround {
    #[texture(0)]
    pub grid: Handle<Image>,
    #[texture(1)]
    pub atlas: Handle<Image>,
    #[uniform(2)]
    pub params: FieldParams,
}

#[derive(ShaderType, Clone, Copy, Debug, PartialEq)]
pub struct FieldParams {
    /// xy — камера, z — кадр воды, w — первая ячейка после воды.
    pub a: Vec4,
    /// xy — окно, z — первая ячейка воды, w — кадров воды.
    pub b: Vec4,
    pub cells: [Vec4; 128],
}

impl Material2d for BattleGround {
    fn fragment_shader() -> ShaderRef {
        "shaders/battle_ground.wgsl".into()
    }
}

// ------------------------------------------------------------------------------------- проекция

/// Точка поля → px экрана от угла поля.
pub fn project(p: P) -> Vec2 {
    Vec2::new(p.x as f32 / PX as f32, p.y as f32 / PX as f32 * SQUASH)
}

/// Обратно: px экрана от угла поля → точка поля.
pub fn unproject(v: Vec2) -> P {
    P::new((v.x * PX as f32) as i64, (v.y / SQUASH * PX as f32) as i64)
}

/// Угол окна с серединой в `c` (px экрана от угла поля); середина не выходит из ромба (`diamond`) или поля.
pub fn camera_at(c: Vec2, size: Vec2, diamond: bool) -> Vec2 {
    let half = size / 2.0;
    let mut u = (c - half) / half;
    if diamond {
        let r = u.x.abs() + u.y.abs();
        if r > 1.0 {
            // ближайшая точка края ромба по осям окна
            let over = (r - 1.0) / 2.0;
            u = Vec2::new(
                u.x.signum() * (u.x.abs() - over).max(0.0),
                u.y.signum() * (u.y.abs() - over).max(0.0),
            );
            let r = u.x.abs() + u.y.abs();
            if r > 1.0 {
                u /= r;
            }
        }
    }
    u = u.clamp(Vec2::splat(-1.0), Vec2::ONE);
    (half + u * half - WIN / 2.0).round()
}

/// Точка поля (доли 0…1 квадрата) → доска миникарты и обратно.
pub fn mini_at(u: Vec2) -> Vec2 {
    MINI + (u * 2.0 - Vec2::ONE) * MINI_R
}

pub fn mini_hit(v: Vec2) -> Option<Vec2> {
    let u = (v - MINI) / MINI_R;
    (u.x.abs() + u.y.abs() <= 1.0).then(|| (u + Vec2::ONE) / 2.0)
}

/// Кадр снаряда из 32: 0 — летит вниз по экрану, дальше против часовой (вправо, вверх, влево).
pub fn shot_dir(v: Vec2) -> usize {
    let a = v.x.atan2(v.y) / std::f32::consts::TAU * 32.0;
    (a.round() as i32).rem_euclid(32) as usize
}

// ------------------------------------------------------------------------------------- листы бойцов

#[derive(Clone, Debug, Default, serde::Deserialize)]
pub struct Anim {
    pub first: usize,
    pub rows: usize,
    pub times: Vec<u64>,
    pub pal: usize,
}

impl Anim {
    /// Ряд (кадр) в момент `ms` от начала; без `looped` — замирает на последнем.
    pub fn row(&self, ms: u64, looped: bool) -> usize {
        let total: u64 = self.times.iter().sum();
        if total == 0 {
            return 0;
        }
        let mut t = if looped { ms % total } else { ms };
        for (i, &d) in self.times.iter().enumerate() {
            if t < d {
                return i;
            }
            t -= d;
        }
        self.times.len() - 1
    }
}

/// Разметка листа `units/<sheet>.json`.
#[derive(Clone, Debug, Default, serde::Deserialize)]
pub struct SheetDef {
    pub anims: HashMap<String, Anim>,
    /// Палитры: 256 × RGBW шестнадцатерично.
    pub palettes: Vec<String>,
    /// x, y, w, h, ox, oy.
    pub frames: Vec<[i32; 6]>,
}

impl SheetDef {
    /// Анимация действия: своя или ближайшая из имеющихся.
    pub fn of(&self, act: Act, var: u8) -> Option<(&'static str, &Anim)> {
        let names: &[&'static str] = match act {
            Act::Stand | Act::Hold | Act::Gone => &["idle"],
            Act::Walk => &["walk"],
            Act::Run => &["run", "walk"],
            Act::Charge => &["charge", "run", "walk"],
            Act::Fight if var > 0 => &["fight1", "fight"],
            Act::Fight => &["fight", "shoot"],
            Act::Shoot => &["shoot", "fight"],
            Act::Die => &["die"],
        };
        names
            .iter()
            .chain(&["idle"])
            .find_map(|n| self.anims.get_key_value(*n).map(|(_, a)| (*n, a)))
    }
}

struct Sheet {
    img: Handle<Image>,
    json: Handle<RawBytes>,
    def: Option<SheetDef>,
    /// Перекрашенные листы по цвету `color1`.
    tint: HashMap<u8, Handle<Image>>,
}

/// Перекраска листа индексов (L — номер цвета, A) палитрами анимаций в рампу державы.
/// `bpp` — байт на px в `src`: 2 (Rg8) или 4 (Rgba8).
fn tint_sheet(
    src: &[u8],
    bpp: usize,
    size: [usize; 2],
    def: &SheetDef,
    ramp: &[[u8; 3]],
) -> Vec<u8> {
    let [w, h] = size;
    let mut out = vec![0u8; w * h * 4];
    let pals: Vec<Vec<[u8; 3]>> = def.palettes.iter().map(|p| tint_palette(p, ramp)).collect();
    for a in def.anims.values() {
        let Some(pal) = pals.get(a.pal) else { continue };
        let count = if def.frames.len() >= a.first + a.rows * 8 {
            a.rows * 8
        } else {
            a.rows
        };
        for f in def.frames.iter().skip(a.first).take(count) {
            for y in f[1].max(0) as usize..((f[1] + f[3]).max(0) as usize).min(h) {
                for x in f[0].max(0) as usize..((f[0] + f[2]).max(0) as usize).min(w) {
                    let i = (y * w + x) * bpp;
                    let (Some(&l), Some(&al)) = (src.get(i), src.get(i + bpp - 1)) else {
                        continue;
                    };
                    if al > 0 {
                        let c = pal[l as usize];
                        let o = (y * w + x) * 4;
                        out[o..o + 4].copy_from_slice(&[c[0], c[1], c[2], al]);
                    }
                }
            }
        }
    }
    out
}

/// Палитра RGBW (hex) в цветах рампы: `rgb·(1−w) + рампа[яркость]·w`, как у фигур Q14.
fn tint_palette(hex: &str, ramp: &[[u8; 3]]) -> Vec<[u8; 3]> {
    let b: Vec<u8> = (0..hex.len() / 2)
        .map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap_or(0))
        .collect();
    let mut out: Vec<[u8; 3]> = b
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| {
            let w = c[3] as u32;
            if w == 0 || ramp.is_empty() {
                return [c[0], c[1], c[2]];
            }
            let lum = (c[0] as u32 * 299 + c[1] as u32 * 587 + c[2] as u32 * 114) / 1000;
            let r = ramp[(lum as usize * ramp.len() / 256).min(ramp.len() - 1)];
            std::array::from_fn(|k| ((c[k] as u32 * (255 - w) + r[k] as u32 * w) / 255) as u8)
        })
        .collect();
    out.resize(256, [0; 3]);
    out
}

// ------------------------------------------------------------------------------------- данные поля

#[derive(serde::Deserialize, Default)]
struct GroundDef {
    cells: Vec<[f32; 4]>,
    water: Vec<usize>,
    frames: usize,
}

#[derive(serde::Deserialize, Default)]
struct ObjectDefs {
    names: Vec<String>,
    /// x, y, w, h, ox, oy, пятно на земле.
    rects: Vec<[i32; 7]>,
}

impl ObjectDefs {
    fn get(&self, name: &str) -> Option<[i32; 7]> {
        let i = self.names.binary_search_by(|n| n.as_str().cmp(name)).ok()?;
        self.rects.get(i).copied()
    }
}

/// Кусок стены в атласе `battle/castle.png`.
#[derive(serde::Deserialize, Clone)]
struct PieceDef {
    /// (`healthpercentage`, номер картинки): берётся первая, до чьей доли прочность ещё не упала.
    steps: Vec<[i64; 2]>,
    /// Зубцы целой стены — поверх бойцов.
    caps: Option<usize>,
    /// Створки ворот: целые и выбитые.
    door: Option<[usize; 2]>,
}

impl PieceDef {
    fn step(&self, pct: i64) -> Option<usize> {
        let s = self.steps.iter().find(|s| pct >= s[0]);
        s.or(self.steps.last()).map(|s| s[1] as usize)
    }
}

/// `battle/castle.json`: наборы `w` / `s` / `b` (частокол, камень, вал), с `a` впереди — арабские.
#[derive(serde::Deserialize, Default)]
struct CastleDef {
    /// x, y, w, h, ox, oy.
    rects: Vec<[i32; 6]>,
    sets: HashMap<String, HashMap<String, PieceDef>>,
}

impl CastleDef {
    fn piece(&self, set: &str, p: &Piece) -> Option<&PieceDef> {
        self.sets.get(set)?.get(&piece_key(p))
    }
}

fn piece_key(p: &Piece) -> String {
    let k = match p.kind {
        PieceKind::Wall => 0,
        PieceKind::RoundTower => 1,
        PieceKind::Tower => 2,
        PieceKind::Corner => 3,
        PieceKind::Gate => 4,
        PieceKind::SmallGate => 5,
        PieceKind::Platform => 6,
    };
    format!("{k}_{}", p.side)
}

/// Набор картинок стены по укреплениям и виду города.
fn wall_set(level: WallLevel, arab: bool) -> &'static str {
    match (level, arab) {
        (WallLevel::Palisade, false) => "w",
        (WallLevel::Palisade, true) => "aw",
        (WallLevel::Bulwark, false) => "b",
        (WallLevel::Bulwark, true) => "ab",
        (_, false) => "s",
        (_, true) => "as",
    }
}

/// Общие картинки боёв: грузятся с первым боем.
struct FieldArt {
    castle: Handle<Image>,
    castle_json: Handle<RawBytes>,
    castle_def: Option<CastleDef>,
    ground: Handle<Image>,
    ground_json: Handle<RawBytes>,
    objects: Handle<Image>,
    objects_json: Handle<RawBytes>,
    flags: Handle<Image>,
    flags_w: Handle<Image>,
    ground_def: Option<GroundDef>,
    object_defs: Option<ObjectDefs>,
}

/// Метка приказа на поле.
struct Mark {
    at: P,
    t: f32,
    attack: bool,
}

/// Состояние вида realtime-боя.
#[derive(Resource, Default)]
pub struct RtView {
    battle: Option<BattleId>,
    art: Option<FieldArt>,
    sheets: HashMap<String, Sheet>,
    /// Вымпелы по (цвет 1, цвет 2, узор).
    pennants: HashMap<(u8, u8, u8), Handle<Image>>,
    grid: Handle<Image>,
    map_json: Handle<RawBytes>,
    root: Option<Entity>,
    material: Handle<BattleGround>,
    mini: Handle<Image>,
    /// Объекты карты расставлены, миникарта собрана.
    placed: bool,
    pool: Vec<Entity>,
    marks: Vec<Mark>,
    /// Упавшие камни: место и время удара (`hit`).
    hits: Vec<(P, u64)>,
    shots_seen: u64,
    /// Первая сшибка уже была (в журнал — раз).
    contact: bool,
    /// Размер поля в px экрана.
    size: Vec2,
    diamond: bool,
    /// Середины отрядов (по живым бойцам), px экрана от угла поля: вымпел, розетка, миникарта.
    mids: Vec<Vec2>,
    /// Подъём середины отряда над землёй (стена, башня), px экрана.
    lifts: Vec<Vec2>,
    /// Настилы стен, площадки башен и ворот.
    decks: Decks,
    /// Рамка выбора: начало и конец на доске.
    band: Option<(Vec2, Vec2)>,
}

impl RtView {
    fn center(&self, scene: &mut Scene, c: Vec2) {
        scene.cam = camera_at(c, self.size, self.diamond);
    }
}

/// Спрайт пула.
#[derive(Component)]
struct RtPart;

/// Объект карты.
#[derive(Component)]
struct RtObject;

/// Корень объектов карты: сдвигается камерой.
#[derive(Component)]
struct RtWorldRoot;

pub struct BattleRtViewPlugin;

impl Plugin for BattleRtViewPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RtView>()
            .add_plugins(Material2dPlugin::<BattleGround>::default())
            .add_systems(
                Update,
                (rt_enter, rt_input, rt_assets, rt_place, rt_draw)
                    .chain()
                    .after(super::battle_view::SceneInput)
                    .before(super::battle_view::SceneDraw),
            );
    }
}

/// Середины отрядов: среднее место живых бойцов, у пустых — место отряда.
fn middles(rt: &RtBattle, place: impl Fn(&Man) -> P) -> Vec<Vec2> {
    let mut sum = vec![(Vec2::ZERO, 0.0f32); rt.squads.len()];
    for m in rt.men.iter().filter(|m| m.alive()) {
        let s = &mut sum[m.squad as usize];
        s.0 += project(place(m));
        s.1 += 1.0;
    }
    sum.iter()
        .zip(&rt.squads)
        .map(|(&(p, n), s)| if n > 0.0 { p / n } else { project(s.pos) })
        .collect()
}

/// Идёт ли в сцене realtime-бой.
fn live<'a>(scene: &Scene, w: &'a crate::sim::SimWorld) -> Option<(BattleId, &'a RtBattle)> {
    let bid = scene.battle?;
    Some((bid, w.rt_battle(bid)?))
}

// ------------------------------------------------------------------------------------- вход и загрузка

fn nearest(
    assets: &AssetServer,
    path: String,
    usage: RenderAssetUsages,
    srgb: bool,
) -> Handle<Image> {
    assets
        .load_builder()
        .with_settings(move |s: &mut ImageLoaderSettings| {
            s.sampler = ImageSampler::nearest();
            s.asset_usage = usage;
            s.is_srgb = srgb;
        })
        .load(path)
}

/// Бой открылся — корень, земля, камера на свои отряды; закрылся — всё убрать.
fn rt_enter(
    mut commands: Commands,
    assets: Res<AssetServer>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    scene_root: Option<Single<Entity, With<SceneRoot>>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<BattleGround>>,
    mut images: ResMut<Assets<Image>>,
    mut scene: ResMut<Scene>,
    mut view: ResMut<RtView>,
) {
    let (Some(tables), Some(mut world), Some(scene_root)) = (tables, world, scene_root) else {
        return;
    };
    // поле открывается сразу, не дожидаясь шага ядра (на паузе он не придёт)
    if let Some(bid) = scene.battle
        && world.rt_battle(bid).is_none()
        && world.rt_leads(bid)
    {
        world.0.rt_begin(&tables, bid);
    }
    let now = live(&scene, &world.0);
    let bid = now.map(|(b, _)| b);
    if scene.rt != bid.is_some() {
        scene.rt = bid.is_some();
    }
    if view.battle == bid {
        return;
    }
    // убрать прежнее поле; листы бойцов остаются, перекраски — нет
    if let Some(root) = view.root.take() {
        commands.entity(root).despawn();
    }
    for s in view.sheets.values_mut() {
        for (_, h) in s.tint.drain() {
            images.remove(&h);
        }
    }
    for (_, h) in view.pennants.drain() {
        images.remove(&h);
    }
    images.remove(&view.mini);
    view.pool.clear();
    view.marks.clear();
    view.hits.clear();
    view.placed = false;
    view.contact = false;
    view.band = None;
    view.battle = bid;
    scene.group.clear();
    scene.hover = None;
    let Some((bid, rt)) = now else { return };
    let both = RenderAssetUsages::default();
    if view.art.is_none() {
        view.art = Some(FieldArt {
            castle: nearest(
                &assets,
                "battle/castle.png".into(),
                RenderAssetUsages::RENDER_WORLD,
                true,
            ),
            castle_json: assets.load("battle/castle.json"),
            castle_def: None,
            ground: nearest(&assets, "battle/ground.png".into(), both, false),
            ground_json: assets.load("battle/ground.json"),
            objects: nearest(
                &assets,
                "battle/objects.png".into(),
                RenderAssetUsages::RENDER_WORLD,
                true,
            ),
            objects_json: assets.load("battle/objects.json"),
            flags: nearest(
                &assets,
                "battle/flags.png".into(),
                RenderAssetUsages::MAIN_WORLD,
                true,
            ),
            flags_w: nearest(
                &assets,
                "battle/flags_w.png".into(),
                RenderAssetUsages::MAIN_WORLD,
                true,
            ),
            ground_def: None,
            object_defs: None,
        });
    }
    view.grid = nearest(&assets, format!("battle/maps/{}.png", rt.map), both, false);
    view.map_json = assets.load(format!("battle/maps/{}.json", rt.map));
    view.size = project(rt.size);
    view.diamond = rt.diamond;
    view.shots_seen = rt.now();
    let me = side_of_player(&world.0, bid).unwrap_or(Side::Attacker);
    let mine: Vec<Vec2> = rt
        .squads
        .iter()
        .filter(|s| s.side == me && !s.tower && s.alive > 0)
        .map(|s| project(s.pos))
        .collect();
    let c = if mine.is_empty() {
        view.size / 2.0
    } else {
        mine.iter().sum::<Vec2>() / mine.len() as f32
    };
    view.center(&mut scene, c);
    let root = commands
        .spawn((
            ChildOf(*scene_root),
            Transform::from_translation(virtual_to_world(Vec2::ZERO).extend(Z_ROOT)),
            Visibility::Inherited,
        ))
        .id();
    view.root = Some(root);
    view.material = mats.add(BattleGround {
        grid: view.grid.clone(),
        atlas: view.art.as_ref().unwrap().ground.clone(),
        params: FieldParams {
            a: Vec4::ZERO,
            b: Vec4::new(WIN.x, WIN.y, 128.0, 1.0),
            cells: [Vec4::ONE; 128],
        },
    });
    // земля, пока грузится, и поля вокруг доски 1024 × 768
    commands.spawn((
        ChildOf(root),
        Sprite::from_color(Color::srgb(0.22, 0.27, 0.13), WIN),
        Transform::from_translation(at(WIN_AT + WIN / 2.0, -0.01)),
    ));
    let dark = Color::srgb_u8(0x1c, 0x1d, 0x1a);
    for (x, y, w, h) in [
        (-8192.0, -8192.0, 8192.0, 17_152.0),
        (1024.0, -8192.0, 8192.0, 17_152.0),
        (0.0, -8192.0, 1024.0, 8192.0),
        (0.0, 768.0, 1024.0, 8192.0),
    ] {
        commands.spawn((
            ChildOf(root),
            Sprite::from_color(dark, Vec2::new(w, h)),
            Anchor::TOP_LEFT,
            Transform::from_translation(at(Vec2::new(x, y), Z_MASK)),
        ));
    }
    commands.spawn((
        ChildOf(root),
        Mesh2d(meshes.add(Rectangle::new(WIN.x, WIN.y))),
        MeshMaterial2d(view.material.clone()),
        Transform::from_translation(at(WIN_AT + WIN / 2.0, 0.0)),
    ));
    info!(
        "бой Q28: поле «{}» {} px, отрядов {}, бойцов {}",
        rt.map,
        rt.size.x / PX,
        rt.squads.len(),
        rt.men.len()
    );
}

/// Точка доски → место в корне.
fn at(v: Vec2, z: f32) -> Vec3 {
    Vec3::new(v.x, -v.y, z)
}

/// Разметка, листы бойцов боя и их перекраска (не больше листа за кадр).
#[allow(clippy::too_many_arguments)]
fn rt_assets(
    assets: Res<AssetServer>,
    raw: Res<Assets<RawBytes>>,
    mut images: ResMut<Assets<Image>>,
    mut mats: ResMut<Assets<BattleGround>>,
    data: Option<Res<GameData>>,
    session: Option<Res<Session>>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<Res<SimWorldRes>>,
    kart: Option<Res<KingdomArt>>,
    scene: Res<Scene>,
    mut view: ResMut<RtView>,
) {
    let (Some(data), Some(session), Some(tables), Some(world), Some(kart)) =
        (data, session, tables, world, kart)
    else {
        return;
    };
    let Some((_, rt)) = live(&scene, &world.0) else {
        return;
    };
    let view = &mut *view;
    let Some(art) = view.art.as_mut() else { return };
    if art.ground_def.is_none()
        && let Some(b) = raw.get(&art.ground_json)
    {
        art.ground_def = Some(serde_json::from_slice(&b.0).unwrap_or_default());
    }
    if art.object_defs.is_none()
        && let Some(b) = raw.get(&art.objects_json)
    {
        art.object_defs = Some(serde_json::from_slice(&b.0).unwrap_or_default());
    }
    if art.castle_def.is_none()
        && let Some(b) = raw.get(&art.castle_json)
    {
        art.castle_def = Some(serde_json::from_slice(&b.0).unwrap_or_else(|e| {
            warn!("бой Q28: атлас стен: {e}");
            CastleDef::default()
        }));
    }
    if let Some(d) = &art.ground_def
        && let Some(mut m) = mats.get_mut(&view.material)
        && m.params.b.z >= 128.0
    {
        for (c, r) in m.params.cells.iter_mut().zip(&d.cells) {
            *c = Vec4::from_array(*r);
        }
        m.params.b.z = d.water.iter().copied().min().unwrap_or(127) as f32;
        m.params.b.w = d.frames.max(1) as f32;
        m.params.a.w = m.params.b.z + (d.water.len() * d.frames) as f32;
    }
    let setup = data.world.period(session.period);
    let mut want: Vec<(String, u8)> = vec![("arrows".into(), NEUTRAL)];
    if !rt.rafts.is_empty() {
        want.push(("raft".into(), NEUTRAL));
    }
    for s in &rt.squads {
        let key = (
            tables.battle.rt(s.unit).sheet.clone(),
            squad_colors(&world.0, setup, scene.battle, s).0,
        );
        if !want.contains(&key) {
            want.push(key);
        }
    }
    for (name, color) in want {
        let sheet = view.sheets.entry(name.clone()).or_insert_with(|| Sheet {
            img: nearest(
                &assets,
                format!("units/{name}.png"),
                RenderAssetUsages::MAIN_WORLD,
                false,
            ),
            json: assets.load(format!("units/{name}.json")),
            def: None,
            tint: HashMap::new(),
        });
        if sheet.def.is_none() {
            let Some(b) = raw.get(&sheet.json) else {
                continue;
            };
            sheet.def = Some(serde_json::from_slice(&b.0).unwrap_or_else(|e| {
                warn!("бой Q28: лист {name}: {e}");
                SheetDef::default()
            }));
        }
        if sheet.tint.contains_key(&color) {
            continue;
        }
        let Some((src, w, h)) = images
            .get(&sheet.img)
            .and_then(|i| Some((i.data.as_ref()?, i.width(), i.height())))
        else {
            continue;
        };
        let bpp = src.len() / (w * h).max(1) as usize;
        let ramp = &kart.ramps[color as usize % kart.ramps.len()];
        let px = tint_sheet(
            src,
            bpp,
            [w as usize, h as usize],
            sheet.def.as_ref().unwrap(),
            ramp,
        );
        let Ok(px) = Rgba::from_raw(w, h, px) else {
            continue;
        };
        let mut img = sprite_image(px);
        img.sampler = ImageSampler::nearest();
        sheet.tint.insert(color, images.add(img));
        break;
    }
    // вымпелы держав
    let (Some(fl), Some(fw)) = (rgba(&images, &art.flags), rgba(&images, &art.flags_w)) else {
        return;
    };
    for s in &rt.squads {
        let key = squad_colors(&world.0, setup, scene.battle, s);
        view.pennants.entry(key).or_insert_with(|| {
            let row = (0, FLAG_W, FLAG_H * FLAG_ROWS, FLAG_COLS);
            let mut img = sprite_image(kingdom_flag(
                &fl,
                &fw,
                row,
                &kart.ramps,
                key.0,
                key.1,
                key.2,
            ));
            img.sampler = ImageSampler::nearest();
            images.add(img)
        });
    }
}

/// Цвета отряда: (color1, color2, узор вымпела) державы; без державы — серая рампа без узора.
fn squad_colors(
    w: &crate::sim::SimWorld,
    setup: &crate::data::world::PeriodSetup,
    bid: Option<BattleId>,
    s: &RtSquad,
) -> (u8, u8, u8) {
    let owner = match s.army {
        Some(a) => w.armies.get(a).and_then(|a| a.owner),
        None => bid
            .and_then(|b| w.armies.battles.get(&b))
            .and_then(|b| match s.side {
                Side::Attacker => b.attacker_kingdom,
                Side::Defender => b.defender_kingdom,
            }),
    };
    owner
        .and_then(|k| setup.kingdoms.get(k))
        .map_or((NEUTRAL, NEUTRAL, u8::MAX), |k| {
            (k.color1, k.color2, k.ornament)
        })
}

/// Объекты карты и миникарта — когда всё загрузилось.
fn rt_place(
    mut commands: Commands,
    raw: Res<Assets<RawBytes>>,
    mut images: ResMut<Assets<Image>>,
    world: Option<Res<SimWorldRes>>,
    scene: Res<Scene>,
    mut view: ResMut<RtView>,
) {
    let Some(world) = world else { return };
    let Some((_, rt)) = live(&scene, &world.0) else {
        return;
    };
    if view.placed {
        return;
    }
    let (Some(root), Some(art)) = (view.root, view.art.as_ref()) else {
        return;
    };
    let (Some(gd), Some(od), Some(map)) =
        (&art.ground_def, &art.object_defs, raw.get(&view.map_json))
    else {
        return;
    };
    let (Some(ground), Some(grid)) = (images.get(&art.ground), images.get(&view.grid)) else {
        return;
    };
    let mini = mini_image(grid, ground, gd);
    let objs: Vec<[i32; 3]> = serde_json::from_slice(&map.0).unwrap_or_default();
    let world_root = commands
        .spawn((
            ChildOf(root),
            RtWorldRoot,
            Transform::from_translation(at(WIN_AT - scene.cam, 0.0)),
            Visibility::Inherited,
        ))
        .id();
    let mut n = 0;
    for [k, x, y] in objs {
        let Some(&[rx, ry, rw, rh, ox, oy, flat]) = od.rects.get(k as usize) else {
            continue;
        };
        let p = Vec2::new(x as f32, y as f32 * SQUASH).round() + Vec2::new(ox as f32, oy as f32);
        let z = if flat == 1 {
            Z_FLAT
        } else {
            stand_z(y as i64 * PX, rt.size.y)
        };
        commands.spawn((
            ChildOf(world_root),
            RtObject,
            atlas_sprite(&art.objects, [rx as u32, ry as u32, rw as u32, rh as u32]),
            Anchor::TOP_LEFT,
            Transform::from_translation(at(p, z)),
        ));
        n += 1;
    }
    view.mini = images.add(mini);
    view.placed = true;
    info!("бой Q28: карта «{}» — объектов {n}", rt.map);
    if let Some(w) = &rt.wall {
        info!(
            "бой Q28: ворота {} {} из {}",
            w.gate.x / PX,
            w.gate.y / PX,
            rt.size.x / PX
        );
    }
}

/// Глубина стоящего на поле: ниже по экрану — ближе.
fn stand_z(y: i64, size: i64) -> f32 {
    Z_STAND + y.clamp(0, size) as f32 / size.max(1) as f32 * Z_SPAN
}

/// Миникарта: средний цвет текстуры каждой вершины × свет, ромб 2:1.
fn mini_image(grid: &Image, ground: &Image, def: &GroundDef) -> Image {
    let (gw, gh) = (grid.width() as usize, grid.height() as usize);
    let aw = ground.width() as usize;
    let empty = Vec::new();
    let g = grid.data.as_ref().unwrap_or(&empty);
    let a = ground.data.as_ref().unwrap_or(&empty);
    let mean: Vec<[f32; 3]> = def
        .cells
        .iter()
        .map(|c| {
            let mut s = [0.0f32; 3];
            let mut n = 0.0;
            for y in (0..c[3] as usize).step_by(9) {
                for x in (0..c[2] as usize).step_by(9) {
                    let i = ((c[1] as usize + y) * aw + c[0] as usize + x) * 4;
                    if let Some(p) = a.get(i..i + 3) {
                        (0..3).for_each(|k| s[k] += p[k] as f32);
                        n += 1.0;
                    }
                }
            }
            s.map(|v| v / f32::max(n, 1.0))
        })
        .collect();
    let (w, h) = ((MINI_R.x * 2.0) as u32, (MINI_R.y * 2.0) as u32);
    let mut out = Rgba::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let u = Vec2::new((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
            let r = (u.x * 2.0 - 1.0).abs() + (u.y * 2.0 - 1.0).abs();
            if r > 1.0 {
                continue;
            }
            let i = ((u.y * (gh - 1) as f32) as usize * gw + (u.x * (gw - 1) as f32) as usize) * 4;
            let Some(v) = g.get(i..i + 2) else { continue };
            let c = mean.get(v[0] as usize).copied().unwrap_or([90.0; 3]);
            let l = v[1] as f32 / 240.0;
            let o = ((y * w + x) * 4) as usize;
            for k in 0..3 {
                out.data[o + k] = (c[k] * l).clamp(0.0, 255.0) as u8;
            }
            if r > 0.96 {
                // кайма ромба — как у рамки HUD
                out.data[o..o + 3].copy_from_slice(&[158, 128, 71]);
            }
            out.data[o + 3] = 255;
        }
    }
    let mut img = sprite_image(out);
    img.sampler = ImageSampler::nearest();
    img
}

// ------------------------------------------------------------------------------------- ввод

/// Мышь удерживает: рамку / место приказа.
#[derive(Default)]
struct Press {
    left: Option<Vec2>,
    right: Option<Vec2>,
    /// Последние щелчки: (время, отряд) и (время, место).
    click: Option<(f32, usize)>,
    order: Option<(f32, Vec2)>,
    mini: bool,
}

/// Отряд под точкой доски: ближайший боец, иначе — вымпел.
fn squad_at(rt: &RtBattle, view: &RtView, cam: Vec2, v: Vec2) -> Option<usize> {
    let p = v - WIN_AT + cam;
    let mut best: Option<(f32, usize)> = None;
    for m in rt.men.iter().filter(|m| m.alive()) {
        let s = &rt.squads[m.squad as usize];
        if !s.status.on_field() {
            continue;
        }
        let up = if s.tower {
            view.lifts
                .get(m.squad as usize)
                .copied()
                .unwrap_or_default()
        } else {
            match view.decks.man(m, m.pos).map(raised) {
                Some(up) => up,
                None => continue,
            }
        };
        let d = (project(m.pos) + up - Vec2::new(0.0, BODY) - p).length();
        if d < PICK && best.is_none_or(|b| d < b.0) {
            best = Some((d, m.squad as usize));
        }
    }
    best.map(|b| b.1).or_else(|| {
        let mids = view.mids.iter().zip(&view.lifts);
        rt.squads.iter().zip(mids).position(|(s, (&c, &up))| {
            let f = p - pennant_at(c + up);
            s.alive > 0
                && s.status.on_field()
                && (0.0..22.0).contains(&f.x)
                && (0.0..50.0).contains(&f.y)
        })
    })
}

/// Левый верхний угол полотнища вымпела отряда с серединой `c` (уже с подъёмом), px экрана от угла поля.
fn pennant_at(c: Vec2) -> Vec2 {
    c - Vec2::new(9.0, 88.0)
}

/// Настилы поля: высота стены и середины площадок выше неё, px экрана.
#[derive(Default)]
struct Decks {
    wall: f32,
    tops: Vec<(P, f32)>,
}

impl Decks {
    fn new(rt: &RtBattle, works: Option<&SiegeWorks>) -> Self {
        let palisade = works.is_some_and(|w| w.walls == WallLevel::Palisade);
        // `height` целого куска в `wallw_*.house` и `wall*.house`
        let wall = if palisade { 80.0 } else { 120.0 };
        let mut tops = Vec::new();
        if let Some(c) = castle(&rt.map).filter(|_| rt.wall.is_some()) {
            for p in &c.pieces {
                let up = top_height(p.kind);
                match p.kind {
                    PieceKind::RoundTower | PieceKind::Tower => tops.push((p.pos, up)),
                    // надвратная площадка тянется вдоль стены; у частокола её нет
                    PieceKind::Gate if !palisade => {
                        let a = p.along();
                        tops.extend([p.pos - a, p.pos, p.pos + a].map(|q| (q, up)));
                    }
                    _ => {}
                }
            }
        }
        Self { wall, tops }
    }

    /// Высота настила под `p`: стена, площадка, ступени между ними — плавно.
    fn lift(&self, p: P) -> f32 {
        let near = |q: P| (q.x - p.x).abs().max((q.y - p.y).abs());
        let top = self.tops.iter().min_by_key(|t| near(t.0));
        top.map_or(self.wall, |&(q, up)| {
            let k = ((88 * PX - near(q)) as f32 / (24 * PX) as f32).clamp(0.0, 1.0);
            self.wall + (up - self.wall) * k
        })
    }

    /// Подъём бойца над землёй: настил, лестница по ходу подъёма. `None` — идёт внутри башни.
    fn man(&self, m: &Man, p: P) -> Option<f32> {
        let Some(c) = m.climb else {
            return Some(if m.up { self.lift(p) } else { 0.0 });
        };
        if !c.ladder {
            return None;
        }
        let whole = c.from.dist(c.to).max(1) as f32;
        let done = (c.from.dist(p) as f32 / whole).clamp(0.0, 1.0);
        let high = if c.up { done } else { 1.0 - done };
        Some(self.wall * (high * 1.25).min(1.0))
    }

    /// На сколько px поля к югу сдвинут в порядке рисования стоящий на высоте `up`.
    fn front(&self, up: f32) -> i64 {
        if up > self.wall {
            ON_TOWER
        } else if up > 0.0 {
            ON_WALL
        } else {
            0
        }
    }
}

/// Площадка башни или ворот над серединой куска, px экрана — по картинкам.
fn top_height(kind: PieceKind) -> f32 {
    match kind {
        PieceKind::RoundTower => 198.0,
        PieceKind::Tower => 223.0,
        PieceKind::Gate => 195.0,
        _ => 120.0,
    }
}

/// Башня отряда: кусок кольца стен, без него — круглая сама по себе.
fn tower_piece(rt: &RtBattle, s: &RtSquad) -> Piece {
    castle(&rt.map)
        .and_then(|c| c.pieces.iter().find(|p| p.pos == s.pos))
        .copied()
        .unwrap_or(Piece {
            kind: PieceKind::RoundTower,
            side: 0,
            pos: s.pos,
        })
}

fn raised(up: f32) -> Vec2 {
    Vec2::new(0.0, -up)
}

#[allow(clippy::too_many_arguments)]
fn rt_input(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    pointer: Res<UiPointer>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<ResMut<SimWorldRes>>,
    hud: Res<SceneHits>,
    mut scene: ResMut<Scene>,
    mut view: ResMut<RtView>,
    mut press: Local<Press>,
) {
    let (Some(tables), Some(mut world)) = (tables, world) else {
        return;
    };
    let t = time.elapsed_secs();
    let dt = time.delta_secs();
    view.marks.retain(|m| t - m.t < 0.8);
    let Some((bid, rt)) = live(&scene, &world.0) else {
        *press = Press::default();
        return;
    };
    // выбранные, которых больше нет в строю, выбывают
    let ok = |i: &usize| {
        rt.squads
            .get(*i)
            .is_some_and(|s| s.alive > 0 && s.status.on_field())
    };
    if scene.group.iter().any(|i| !ok(i)) {
        scene.group.retain(ok);
    }
    if scene.selected.is_some_and(|i| !ok(&i)) {
        scene.selected = scene.group.first().copied();
    }
    let raw = pointer.raw(Place::Center);
    let v = pointer.at(Place::Center);
    // --- камера: стрелки, край доски, миникарта
    let mut d = Vec2::ZERO;
    for (k, x) in [
        (KeyCode::ArrowLeft, Vec2::NEG_X),
        (KeyCode::ArrowRight, Vec2::X),
        (KeyCode::ArrowUp, Vec2::NEG_Y),
        (KeyCode::ArrowDown, Vec2::Y),
    ] {
        if keys.pressed(k) {
            d += x;
        }
    }
    if let Some(v) = raw
        && (0.0..1024.0).contains(&v.x)
        && (0.0..768.0).contains(&v.y)
        && press.left.is_none()
        && press.right.is_none()
    {
        d.x += (v.x >= 1024.0 - EDGE) as i32 as f32 - (v.x < EDGE) as i32 as f32;
        d.y += (v.y >= 768.0 - EDGE) as i32 as f32 - (v.y < EDGE) as i32 as f32;
    }
    if d != Vec2::ZERO {
        let c = scene.cam + WIN / 2.0 + d * SCROLL * dt;
        view.center(&mut scene, c);
    }
    let Some(v) = v else { return };
    if buttons.just_pressed(MouseButton::Left) && mini_hit(v).is_some() {
        press.mini = true;
    }
    if press.mini {
        // щелчок короче кадра тоже считается: отпускание проверяем после сдвига
        press.mini = buttons.pressed(MouseButton::Left);
        let u = ((v - MINI) / MINI_R + Vec2::ONE) / 2.0;
        let c = u * view.size;
        view.center(&mut scene, c);
        return;
    }
    // --- клавиши
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let me = side_of_player(&world.0, bid);
    let mine = |rt: &RtBattle, i: usize| rt.squads[i].player && !rt.squads[i].tower;
    if keys.just_pressed(KeyCode::KeyA) && !shift {
        scene.group = (0..rt.squads.len())
            .filter(|&i| mine(rt, i) && ok(&i))
            .collect();
        scene.selected = scene.group.first().copied();
    }
    let in_field = FIELD.contains(v.x, v.y) && !hud.over(v);
    let hover = in_field
        .then(|| squad_at(rt, &view, scene.cam, v))
        .flatten();
    if scene.hover != hover {
        scene.hover = hover;
    }
    let mut orders: Vec<(RtOrder, Option<Mark>)> = Vec::new();
    if keys.just_pressed(KeyCode::KeyS) && !shift {
        orders.push((RtOrder::Halt, None));
    }
    // --- ЛКМ: отряд или рамка
    if buttons.just_pressed(MouseButton::Left) && in_field {
        press.left = Some(v);
    }
    let dragging = |a: Option<Vec2>| a.filter(|a| (*a - v).length() >= SLOP);
    view.band = dragging(press.left).map(|a| (a, v));
    if buttons.just_released(MouseButton::Left)
        && let Some(a) = press.left.take()
    {
        let picked: Vec<usize> = if (a - v).length() >= SLOP {
            let (lo, hi) = (a.min(v) - WIN_AT + scene.cam, a.max(v) - WIN_AT + scene.cam);
            let mut got: Vec<usize> = rt
                .men
                .iter()
                .filter(|m| m.alive() && mine(rt, m.squad as usize) && ok(&(m.squad as usize)))
                .filter(|m| {
                    let p = project(m.pos) - Vec2::new(0.0, BODY);
                    p.cmpge(lo).all() && p.cmple(hi).all()
                })
                .map(|m| m.squad as usize)
                .collect();
            got.dedup();
            got.sort_unstable();
            got.dedup();
            got
        } else {
            let hit = squad_at(rt, &view, scene.cam, v);
            let double = hit.is_some()
                && press
                    .click
                    .is_some_and(|(at, i)| t - at < DOUBLE && Some(i) == hit);
            press.click = hit.map(|i| (t, i));
            match hit {
                Some(i) if double && mine(rt, i) => (0..rt.squads.len())
                    .filter(|&j| mine(rt, j) && ok(&j) && rt.squads[j].unit == rt.squads[i].unit)
                    .filter(|&j| {
                        let p = project(rt.squads[j].pos) - scene.cam;
                        p.cmpge(Vec2::ZERO).all() && p.cmple(WIN).all()
                    })
                    .collect(),
                Some(i) => vec![i],
                None => Vec::new(),
            }
        };
        view.band = None;
        if shift {
            // Shift: щелчок по выбранному снимает его
            if let [i] = picked[..]
                && scene.group.contains(&i)
            {
                scene.group.retain(|&j| j != i);
            } else {
                for i in picked {
                    if !scene.group.contains(&i) && mine(rt, i) {
                        scene.group.push(i);
                    }
                }
            }
        } else {
            scene.group = picked;
        }
        scene.selected = scene.group.first().copied();
        // чужой отряд — только карточка
        scene.group.retain(|&i| mine(rt, i));
    }
    // --- ПКМ: идти, бить, поставить лицом
    if buttons.just_pressed(MouseButton::Right) && in_field {
        press.right = Some(v);
    }
    scene.drag = dragging(press.right).map(|a| (a, v));
    if buttons.just_released(MouseButton::Right)
        && let Some(a) = press.right.take()
    {
        scene.drag = None;
        let run = press
            .order
            .is_some_and(|(at, p)| t - at < DOUBLE && (p - a).length() < 12.0);
        press.order = Some((t, a));
        let to = unproject(a - WIN_AT + scene.cam);
        let foe = squad_at(rt, &view, scene.cam, a)
            .filter(|&i| me.is_some_and(|m| rt.squads[i].side != m) && rt.squads[i].targetable());
        if (v - a).length() >= SLOP {
            let face = unproject(v - a).unit();
            orders.push((
                RtOrder::Move { to, face, run },
                Some(Mark {
                    at: to,
                    t,
                    attack: false,
                }),
            ));
        } else if let Some(target) = foe {
            orders.push((
                RtOrder::Attack { target, run },
                Some(Mark {
                    at: rt.squads[target].pos,
                    t,
                    attack: true,
                }),
            ));
        } else {
            orders.push((
                RtOrder::Move {
                    to,
                    face: None,
                    run,
                },
                Some(Mark {
                    at: to,
                    t,
                    attack: false,
                }),
            ));
        }
    }
    // ПКМ по миникарте — туда, а у метки врага — бить его
    if buttons.just_pressed(MouseButton::Right)
        && let Some(u) = mini_hit(v)
    {
        let run = press.order.is_some_and(|(at, p)| t - at < DOUBLE && p == v);
        press.order = Some((t, v));
        let foe = (0..rt.squads.len())
            .filter(|&i| me.is_some_and(|m| rt.squads[i].side != m) && rt.squads[i].targetable())
            .map(|i| (i, (mini_at(view.mids[i] / view.size) - v).length()))
            .filter(|&(_, d)| d <= MINI_SNAP)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let (order, at) = match foe {
            Some((target, _)) => (RtOrder::Attack { target, run }, rt.squads[target].pos),
            None => {
                let to = unproject(u * view.size);
                (
                    RtOrder::Move {
                        to,
                        face: None,
                        run,
                    },
                    to,
                )
            }
        };
        let attack = foe.is_some();
        orders.push((order, Some(Mark { at, t, attack })));
    }
    if orders.is_empty() || scene.group.is_empty() {
        return;
    }
    let group = scene.group.clone();
    for (o, mark) in orders {
        let n = world.0.rt_order(&tables, bid, &group, o);
        if n == 0 {
            if scene.phase == Phase::Deploy && matches!(o, RtOrder::Move { .. }) {
                scene.msg = "До начала боя отряды ставят только на своей половине.".into();
            }
            continue;
        }
        if scene.phase == Phase::Deploy {
            scene.msg.clear();
        }
        info!("бой Q28: приказ {o:?} — отрядов {n}");
        // голос отряда (`sound.rs`) отвечает на новую цель
        for &i in &group {
            if let Some(f) = scene.figs.get_mut(i) {
                f.to = Vec2::new(t, i as f32);
            }
        }
        view.marks.extend(mark);
    }
}

// ------------------------------------------------------------------------------------- кадр

/// Спрайт кадра: картинка, часть листа, левый верхний угол на доске, слой, цвет, размер.
struct Bit {
    img: Handle<Image>,
    rect: Option<Rect>,
    at: Vec2,
    z: f32,
    color: Color,
    size: Option<Vec2>,
}

#[derive(Default)]
struct Batch(Vec<Bit>);

impl Batch {
    fn fill(&mut self, at: Vec2, size: Vec2, z: f32, color: Color) {
        self.0.push(Bit {
            img: Handle::default(),
            rect: None,
            at,
            z,
            color,
            size: Some(size),
        });
    }

    /// Прямоугольник `r` листа с левым верхним углом в `at` (px от угла поля минус камера), если он в окне.
    fn cut(&mut self, img: &Handle<Image>, r: [i32; 4], at: Vec2, z: f32, color: Color) {
        let p = at.round();
        if r[2] <= 0
            || r[3] <= 0
            || p.x >= WIN.x
            || p.y >= WIN.y
            || p.x + r[2] as f32 <= 0.0
            || p.y + r[3] as f32 <= 0.0
        {
            return;
        }
        self.0.push(Bit {
            img: img.clone(),
            rect: Some(Rect::new(
                r[0] as f32,
                r[1] as f32,
                (r[0] + r[2]) as f32,
                (r[1] + r[3]) as f32,
            )),
            at: p + WIN_AT,
            z,
            color,
            size: None,
        });
    }

    /// Рамка толщиной 1 px.
    fn frame(&mut self, lo: Vec2, hi: Vec2, z: f32, color: Color) {
        let s = hi - lo;
        self.fill(lo, Vec2::new(s.x, 1.0), z, color);
        self.fill(lo, Vec2::new(1.0, s.y), z, color);
        self.fill(Vec2::new(lo.x, hi.y), Vec2::new(s.x + 1.0, 1.0), z, color);
        self.fill(Vec2::new(hi.x, lo.y), Vec2::new(1.0, s.y), z, color);
    }
}

/// Доля и цвет полоски отряда под фильтр F5…F9.
pub fn gauge(s: &RtSquad, f: Filter, levels: &crate::sim::battle::MoraleLevels) -> (f32, Color) {
    let k = match f {
        Filter::Experience => (s.level as f32 + 1.0) / 4.0,
        Filter::Stamina => s.stamina as f32 / STAMINA as f32,
        Filter::Arrows if s.arrows_max > 0 => s.arrows as f32 / s.arrows_max as f32,
        Filter::Arrows => 0.0,
        Filter::Men => s.alive as f32 / s.n0.max(1) as f32,
        Filter::Morale => s.morale as f32 / levels.max.max(1) as f32,
    }
    .clamp(0.0, 1.0);
    let c = match f {
        Filter::Morale => super::battle_ui::morale_color(s.morale, levels),
        Filter::Experience => Color::srgb(0.95, 0.80, 0.30),
        Filter::Stamina => Color::srgb(0.30, 0.65, 0.95),
        Filter::Arrows => Color::srgb(0.90, 0.88, 0.75),
        Filter::Men if k > 0.5 => Color::srgb(0.30, 0.85, 0.30),
        Filter::Men if k > 0.25 => Color::srgb(0.95, 0.75, 0.20),
        Filter::Men => Color::srgb(0.95, 0.30, 0.20),
    };
    (k, c)
}

/// Фаза петли анимации бойца, мс: строй не шагает в ногу.
fn phase_of(i: usize) -> u64 {
    crate::view::strat::percent_hash(i as u32, 91) as u64 * 17
}

#[allow(clippy::too_many_arguments)]
fn rt_draw(
    mut commands: Commands,
    time: Res<Time>,
    data: Option<Res<GameData>>,
    session: Option<Res<Session>>,
    tables: Option<Res<SimTablesRes>>,
    world: Option<Res<SimWorldRes>>,
    mut mats: ResMut<Assets<BattleGround>>,
    mut scene: ResMut<Scene>,
    mut view: ResMut<RtView>,
    mut parts: Query<(&mut Sprite, &mut Transform, &mut Visibility), With<RtPart>>,
    mut world_root: Query<&mut Transform, (With<RtWorldRoot>, Without<RtPart>)>,
) {
    let (Some(data), Some(session), Some(tables), Some(world)) = (data, session, tables, world)
    else {
        return;
    };
    let w = &world.0;
    let Some((bid, rt)) = live(&scene, w) else {
        return;
    };
    let view = &mut *view;
    let (Some(root), Some(art)) = (view.root, view.art.as_ref()) else {
        return;
    };
    let setup = data.world.period(session.period);
    let cam = scene.cam;
    let anim_ms = w.clock.game_ms;
    // между тиками: доля пройденного шага
    let into = w.clock.game_ms.saturating_sub(w.armies.time_ms).min(100);
    let back = (100 - into) as i64;
    let deployed = scene.phase == Phase::Fight;
    let now = if deployed {
        (rt.now() + into).saturating_sub(100)
    } else {
        rt.now()
    };
    if let Some(mut m) = mats.get_mut(&view.material) {
        let a = Vec4::new(cam.x, cam.y, (anim_ms / 250 % 60) as f32, m.params.a.w);
        if m.params.a != a {
            m.params.a = a;
        }
    }
    for mut t in &mut world_root {
        let p = at(WIN_AT - cam, 0.0);
        if t.translation != p {
            t.translation = p;
        }
    }
    let place = |m: &Man| {
        if deployed {
            m.pos - P::new(m.vel.x * back / 100, m.vel.y * back / 100)
        } else {
            m.pos
        }
    };
    view.mids = middles(rt, place);
    let cd = art.castle_def.as_ref();
    if view.decks.wall == 0.0 {
        view.decks = Decks::new(rt, w.siege_works(bid));
    }
    view.lifts = rt
        .squads
        .iter()
        .zip(&view.mids)
        .map(|(s, &c)| {
            if s.tower {
                raised(top_height(tower_piece(rt, s).kind))
            } else if s.up {
                raised(view.decks.lift(unproject(c)))
            } else {
                Vec2::ZERO
            }
        })
        .collect();
    if !view.contact && rt.squads.iter().any(|s| s.contact_ms > 0) {
        view.contact = true;
        info!("бой Q28: контакт на {} с", rt.now() / 1000);
    }
    let mut b = Batch::default();
    let od = art.object_defs.as_ref();
    let colors: Vec<(u8, u8, u8)> = rt
        .squads
        .iter()
        .map(|s| squad_colors(w, setup, Some(bid), s))
        .collect();

    // --- плоты переправы: под бойцами и под телами
    if let Some(sheet) = view.sheets.get("raft")
        && let (Some(def), Some(img)) = (&sheet.def, sheet.tint.get(&NEUTRAL))
        && let Some(a) = def.anims.get("idle")
    {
        for (i, r) in rt.rafts.iter().enumerate() {
            let back = if deployed { back } else { 0 };
            let pos = r.pos - P::new(r.vel.x * back / 100, r.vel.y * back / 100);
            let row = a.row(anim_ms + i as u64 * 170, true);
            let Some(f) = def.frames.get(a.first + row * 8 + dir8(r.face) as usize) else {
                continue;
            };
            b.cut(
                img,
                [f[0], f[1], f[2], f[3]],
                project(pos) - cam + Vec2::new(f[4] as f32, f[5] as f32),
                Z_FLAT + (stand_z(pos.y, rt.size.y) - Z_STAND) * 0.01,
                Color::WHITE,
            );
        }
    }

    // --- бойцы
    for (i, m) in rt.men.iter().enumerate() {
        if m.act == Act::Gone {
            continue;
        }
        let k = m.squad as usize;
        let s = &rt.squads[k];
        let pos = place(m);
        let mut p = project(pos) - cam;
        if p.x < -90.0 || p.y < -130.0 || p.x > WIN.x + 90.0 || p.y > WIN.y + 300.0 {
            continue;
        }
        let mut z;
        if s.tower {
            p += view.lifts[k];
            z = stand_z(pos.y + ON_TOWER * PX, rt.size.y);
        } else {
            let Some(up) = view.decks.man(m, pos) else {
                continue; // внутри башни
            };
            p += raised(up);
            z = stand_z(pos.y + view.decks.front(up) * PX, rt.size.y);
        }
        let Some(sheet) = view.sheets.get(&tables.battle.rt(s.unit).sheet) else {
            continue;
        };
        let (Some(def), Some(img)) = (&sheet.def, sheet.tint.get(&colors[k].0)) else {
            continue;
        };
        let Some((name, a)) = def.of(m.act, m.var) else {
            continue;
        };
        let loops = matches!(name, "idle" | "walk" | "run" | "charge");
        let ms = if loops {
            anim_ms + phase_of(i)
        } else {
            now.saturating_sub(m.t0)
        };
        let row = a.row(ms, loops);
        let Some(f) = def.frames.get(a.first + row * 8 + (m.face & 7) as usize) else {
            continue;
        };
        // упавший — под живыми, как только лёг
        if m.act == Act::Die && now.saturating_sub(m.t0) > 1500 {
            z = Z_DEAD + (z - Z_STAND) * 0.1;
        }
        b.cut(
            img,
            [f[0], f[1], f[2], f[3]],
            p + Vec2::new(f[4] as f32, f[5] as f32),
            z,
            Color::WHITE,
        );
    }

    // --- снаряды и упавшие камни
    for s in &rt.shots {
        if s.kind == Projectile::Stone && s.t0 >= view.shots_seen {
            view.hits.push((s.to, s.land));
        }
    }
    view.shots_seen = view
        .shots_seen
        .max(rt.shots.iter().map(|s| s.t0 + 1).max().unwrap_or(0));
    if let Some(sheet) = view.sheets.get("arrows")
        && let (Some(def), Some(img)) = (&sheet.def, sheet.tint.get(&NEUTRAL))
    {
        for s in &rt.shots {
            if now < s.t0 || now > s.land {
                continue;
            }
            let k = (now - s.t0) as f32 / (s.land - s.t0).max(1) as f32;
            let (p0, p1) = (project(s.from), project(s.to));
            // стреляют со стены и по стене
            let from = if rt.squads[s.by as usize].tower {
                view.lifts[s.by as usize]
            } else if rt.squads[s.by as usize].up {
                raised(view.decks.lift(s.from))
            } else {
                Vec2::ZERO
            };
            let to = if s.up {
                raised(view.decks.lift(s.to))
            } else {
                Vec2::ZERO
            };
            // навес: стрелы и камни дугой, болты — почти по прямой
            let arc = (p1 - p0).length()
                * match s.kind {
                    Projectile::Arrow => 0.22,
                    Projectile::Bolt => 0.06,
                    Projectile::Stone => 0.45,
                };
            let spot = |k: f32| {
                p0.lerp(p1, k) + from.lerp(to, k) - Vec2::new(0.0, BODY + arc * 4.0 * k * (1.0 - k))
            };
            let p = spot(k);
            let (name, n) = match s.kind {
                Projectile::Arrow => ("arrow_archer", shot_dir(spot(k + 0.02) - p)),
                Projectile::Bolt => ("arrow_ballista", shot_dir(spot(k + 0.02) - p)),
                Projectile::Stone => ("treb_projectile", ((now - s.t0) / 60 % 10) as usize),
            };
            if let Some(f) = def
                .anims
                .get(name)
                .and_then(|a| def.frames.get(a.first + n))
            {
                b.cut(
                    img,
                    [f[0], f[1], f[2], f[3]],
                    p - cam + Vec2::new(f[4] as f32, f[5] as f32),
                    Z_AIR,
                    Color::WHITE,
                );
            }
        }
        if let Some(a) = def.anims.get("hit") {
            let total: u64 = a.times.iter().sum();
            view.hits.retain(|h| now < h.1 + total);
            for &(to, land) in view.hits.iter().filter(|h| now >= h.1) {
                if let Some(f) = def.frames.get(a.first + a.row(now - land, false)) {
                    b.cut(
                        img,
                        [f[0], f[1], f[2], f[3]],
                        project(to) - cam + Vec2::new(f[4] as f32, f[5] as f32),
                        stand_z(to.y, rt.size.y),
                        Color::WHITE,
                    );
                }
            }
        }
    }

    // --- стена штурма и башни
    if let Some(cd) = cd {
        draw_wall(
            &mut b,
            rt,
            w.siege_works(bid),
            cd,
            &art.castle,
            cam,
            view.decks.wall,
        );
    }

    // --- розетки выбора, вымпелы и полоски
    let levels = &tables.battle.levels;
    let rose = od.and_then(|o| o.get("sel_battle"));
    for (i, s) in rt.squads.iter().enumerate() {
        if s.alive == 0 || !s.status.on_field() {
            continue;
        }
        let picked = scene.group.contains(&i) || scene.selected == Some(i);
        let c = view.mids[i] - cam;
        if picked && let Some(r) = rose {
            b.cut(
                &art.objects,
                [r[0], r[1], r[2], r[3]],
                c + Vec2::new(r[4] as f32, r[5] as f32),
                Z_ROSE,
                if s.player {
                    Color::srgba(1.0, 1.0, 1.0, 0.75)
                } else {
                    Color::srgba(1.0, 0.45, 0.35, 0.75)
                },
            );
        }
        let f = pennant_at(view.mids[i] + view.lifts[i]) - cam;
        if let Some(img) = view.pennants.get(&colors[i]) {
            let row = ((anim_ms + i as u64 * 130) / FLAG_MS % FLAG_ROWS as u64) as i32;
            b.cut(
                img,
                [0, row * FLAG_H as i32, FLAG_W as i32, FLAG_H as i32],
                f - Vec2::new(9.0, 15.0),
                Z_BAR,
                Color::WHITE,
            );
        }
        // полоска 30 × 4 из десяти делений над вымпелом
        let o = (f + Vec2::new(-6.0, -8.0)).round() + WIN_AT;
        if o.x > -32.0 && o.x < 1024.0 && o.y > WIN_AT.y - 8.0 && o.y < WIN_AT.y + WIN.y {
            let (k, col) = gauge(s, scene.filter, levels);
            let edge = if picked { PICKED } else { Color::BLACK };
            b.fill(o - Vec2::ONE, Vec2::new(32.0, 6.0), Z_BAR + 0.01, edge);
            b.fill(
                o,
                Vec2::new(30.0, 4.0),
                Z_BAR + 0.011,
                Color::srgb(0.1, 0.1, 0.08),
            );
            for n in 0..(k * 10.0).ceil() as i32 {
                b.fill(
                    o + Vec2::new(n as f32 * 3.0, 0.0),
                    Vec2::new(2.0, 4.0),
                    Z_BAR + 0.012,
                    col,
                );
            }
        }
    }

    // --- приказы: метки, стрелка разворота, рамка
    let t = time.elapsed_secs();
    for m in &view.marks {
        let k = ((t - m.t) / 0.8).clamp(0.0, 1.0);
        let c = project(m.at) - cam + WIN_AT;
        let r = Vec2::new(26.0, 15.0) * (1.0 - k * 0.6);
        let col = if m.attack { FOE } else { PICKED }.with_alpha(1.0 - k);
        for d in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
            b.fill(
                (c + d * r - Vec2::ONE).round(),
                Vec2::splat(4.0),
                Z_BAR,
                col,
            );
        }
    }
    if let Some((a, e)) = scene.drag {
        let n = ((e - a).length() / 9.0) as i32;
        for k in 0..=n {
            let p = a.lerp(e, k as f32 / n.max(1) as f32);
            let s = if k == n { 6.0 } else { 3.0 };
            b.fill(
                (p - Vec2::splat(s / 2.0)).round(),
                Vec2::splat(s),
                Z_BAR,
                PICKED,
            );
        }
    }
    if let Some((a, e)) = view.band {
        let (lo, hi) = (
            a.min(e).max(WIN_AT).round(),
            a.max(e).min(WIN_AT + WIN - Vec2::ONE).round(),
        );
        b.fill(lo, hi - lo, Z_BAR, Color::srgba(1.0, 0.95, 0.45, 0.12));
        b.frame(lo, hi, Z_BAR + 0.02, PICKED);
    }

    // --- миникарта
    if view.placed {
        let lo = MINI - MINI_R;
        b.0.push(Bit {
            img: view.mini.clone(),
            rect: None,
            at: lo,
            z: Z_MINI,
            color: Color::WHITE,
            size: Some(MINI_R * 2.0),
        });
    }
    if rt.wall.is_some()
        && let Some(c) = castle(&rt.map)
    {
        for p in &c.pieces {
            let col = if p.is_gate() {
                Color::srgb(0.55, 0.38, 0.18)
            } else {
                Color::srgb(0.75, 0.72, 0.65)
            };
            b.fill(
                (mini_at(project(p.pos) / view.size) - Vec2::ONE).round(),
                Vec2::splat(2.0),
                Z_MINI + 0.01,
                col,
            );
        }
    }
    let me = side_of_player(w, bid);
    for (i, s) in rt.squads.iter().enumerate() {
        if s.alive == 0 || !s.status.on_field() {
            continue;
        }
        let u = view.mids[i] / view.size;
        let col = if scene.group.contains(&i) {
            PICKED
        } else if Some(s.side) == me {
            MINE
        } else {
            FOE
        };
        b.fill(
            (mini_at(u) - Vec2::ONE).round(),
            Vec2::splat(3.0),
            Z_MINI + 0.02,
            col,
        );
    }
    let (lo, hi) = (mini_at(cam / view.size), mini_at((cam + WIN) / view.size));
    b.frame(lo.round(), hi.round(), Z_MINI + 0.03, Color::WHITE);

    // --- фигуры сцены: места для курсора и звука
    if scene.figs.len() != rt.squads.len() {
        scene.figs.resize(rt.squads.len(), Fig::default());
    }
    for ((f, s), &c) in scene.figs.iter_mut().zip(&rt.squads).zip(&view.mids) {
        f.pos = c - cam + WIN_AT;
        f.dir = crate::sim::battle_rt::dir8(s.face);
    }

    // --- разложить по пулу
    while view.pool.len() < b.0.len() {
        view.pool.push(
            commands
                .spawn((
                    ChildOf(root),
                    RtPart,
                    Sprite::default(),
                    Anchor::TOP_LEFT,
                    Transform::default(),
                    Visibility::Hidden,
                ))
                .id(),
        );
    }
    let used = b.0.len();
    for (&e, bit) in view.pool.iter().zip(b.0) {
        let Ok((mut sp, mut tf, mut vis)) = parts.get_mut(e) else {
            continue;
        };
        sp.image = bit.img;
        sp.rect = bit.rect;
        sp.color = bit.color;
        sp.custom_size = bit.size;
        tf.translation = at(bit.at, bit.z);
        vis.set_if_neq(Visibility::Inherited);
    }
    for &e in view.pool.iter().skip(used) {
        if let Ok((_, _, mut vis)) = parts.get_mut(e) {
            vis.set_if_neq(Visibility::Hidden);
        }
    }
}

/// Прочность куска стены, %: место пролома — по своему участку Q17, куски рядом — вполовину.
fn piece_health(c: &Castle, works: &SiegeWorks, i: usize) -> i64 {
    let share = |v: i64, max: i64| v.max(0) * 100 / max.max(1);
    let p = &c.pieces[i];
    if i == c.gate {
        return share(works.gate, works.gate_max);
    }
    if p.kind != PieceKind::Wall {
        return 100;
    }
    (0..works.segments.len().min(c.breaches.len()))
        .map(|k| {
            let pct = share(works.segments[k], works.segment_max);
            let d = c.pieces[c.breaches[k][1]].pos.dist(p.pos);
            if c.breaches[k].contains(&i) {
                pct
            } else if d < 160 * PX {
                (100 + pct) / 2
            } else {
                100
            }
        })
        .min()
        .unwrap_or(100)
}

/// Кольцо стен города со ступенями разрушения, ворота, лестницы и башни.
fn draw_wall(
    b: &mut Batch,
    rt: &RtBattle,
    works: Option<&SiegeWorks>,
    cd: &CastleDef,
    img: &Handle<Image>,
    cam: Vec2,
    deck: f32,
) {
    let put = |b: &mut Batch, i: usize, p: P, z: f32| {
        if let Some(r) = cd.rects.get(i) {
            let at = project(p) - cam + Vec2::new(r[4] as f32, r[5] as f32);
            b.cut(img, [r[0], r[1], r[2], r[3]], at, z, Color::WHITE);
        }
    };
    let ring = castle(&rt.map).filter(|_| rt.wall.is_some());
    let (Some(wall), Some(c), Some(works)) = (&rt.wall, ring, works) else {
        // башни без стен
        for s in rt.squads.iter().filter(|s| s.tower && s.alive > 0) {
            let p = tower_piece(rt, s);
            if let Some(i) = cd.piece("s", &p).and_then(|d| d.step(100)) {
                put(b, i, p.pos, stand_z(p.pos.y, rt.size.y));
            }
        }
        return;
    };
    let set = wall_set(works.walls, c.arab);
    for (i, p) in c.pieces.iter().enumerate() {
        let v = project(p.pos) - cam;
        if v.x < -260.0 || v.y < -260.0 || v.x > WIN.x + 260.0 || v.y > WIN.y + 400.0 {
            continue;
        }
        let Some(d) = cd.piece(set, p) else { continue };
        let pct = piece_health(c, works, i);
        let z = stand_z(p.pos.y, rt.size.y);
        // у выбитых ворот сам дом стоит — нет створок
        let shell = if p.is_gate() { 30 + pct * 7 / 10 } else { pct };
        if let Some(k) = d.step(shell) {
            put(b, k, p.pos, z);
        }
        if let Some(door) = d.door {
            put(b, door[(pct == 0) as usize], p.pos, z + 0.00001);
        }
        if let Some(k) = d.caps.filter(|_| d.step(shell) == d.step(100)) {
            put(b, k, p.pos, stand_z(p.pos.y + CAPS * PX, rt.size.y));
            // зубцы южной стены — перед стоящими на ней: низ той же картинки, без досок настила
            if p.side == 1
                && let Some(r) = cd.rects.get(k)
            {
                let at = project(p.pos) - cam + Vec2::new(r[4] as f32, (r[5] + BOARDS) as f32);
                let cut = [r[0], r[1] + BOARDS, r[2], r[3] - BOARDS];
                let z = stand_z(p.pos.y + (ON_WALL + 24) * PX, rt.size.y);
                b.cut(img, cut, at, z, Color::WHITE);
            }
        }
    }
    let ladders = wall
        .openings
        .iter()
        .filter(|o| o.kind == OpeningKind::Ladder);
    for o in ladders {
        draw_ladder(b, rt, o.pos, o.out, cam, deck);
    }
}

/// Лестница: от земли перед стеной до настила.
fn draw_ladder(b: &mut Batch, rt: &RtBattle, pos: P, out: P, cam: Vec2, deck: f32) {
    let foot = project(pos + out.along(60 * PX)) - cam + WIN_AT;
    let top = project(pos + out.along(20 * PX)) - cam + WIN_AT - Vec2::new(0.0, deck + 8.0);
    let side = project(out.right().along(7 * PX));
    let z = stand_z(pos.y + 26 * PX, rt.size.y);
    let wood = Color::srgb(0.47, 0.33, 0.18);
    let dark = Color::srgb(0.33, 0.22, 0.11);
    let mut dot = |p: Vec2, size: Vec2, col: Color, dz: f32| {
        if FIELD.contains(p.x, p.y) {
            b.fill(p.round(), size, z + dz, col);
        }
    };
    let n = 24;
    for r in 0..=n {
        let p = foot.lerp(top, r as f32 / n as f32);
        for s in [-1.0, 1.0] {
            dot(p + side * s, Vec2::new(2.0, 6.0), wood, 0.00002);
        }
        if r % 2 == 1 {
            for k in -3..=3 {
                dot(
                    p + side * (k as f32 / 3.5),
                    Vec2::new(3.0, 2.0),
                    dark,
                    0.00001,
                );
            }
        }
    }
}

/// Стена под точкой доски: (ворота ли, есть ли там проход).
pub fn wall_under(rt: &RtBattle, cam: Vec2, v: Vec2) -> Option<(bool, bool)> {
    let wall = rt.wall.as_ref()?;
    let c = castle(&rt.map)?;
    // стена — от земли до настила: точка относится к куску под ней
    let p = unproject(v - WIN_AT + cam + Vec2::new(0.0, WALL_MID));
    let gate = p.dist(wall.gate) < 110 * PX;
    if !gate && c.pieces.iter().all(|q| q.pos.dist(p) > 60 * PX) {
        return None;
    }
    let open = wall
        .openings
        .iter()
        .any(|o| o.kind != OpeningKind::Ladder && o.pos.dist(p) <= o.half + 40 * PX);
    Some((gate, open))
}

/// Состояние отряда словами — карточка HUD.
pub fn status_label(s: &RtSquad) -> &'static str {
    match s.status {
        Status::Moving if s.camped => "идёт к палатке",
        Status::Idle if s.camped && s.reloading() => "пополняет стрелы",
        Status::Idle if s.camped => "в палатке",
        Status::Idle if s.regroup => "строится",
        Status::Idle => "стоит",
        Status::Moving => "идёт",
        Status::Engaging => "сближается",
        Status::Fighting => "бьётся",
        Status::Retreating => "отходит",
        Status::Fleeing => "бежит",
        Status::Surrendered => "сдался",
        Status::Gone => "ушёл с поля",
        Status::Dead => "перебит",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projection_round_trips_and_squashes() {
        let p = P::px(1600, 3200);
        assert_eq!(project(p), Vec2::new(1600.0, 1800.0));
        let q = unproject(project(p));
        assert!((q.x - p.x).abs() <= PX && (q.y - p.y).abs() <= PX);
    }

    #[test]
    fn camera_center_stays_in_the_diamond() {
        let size = Vec2::new(10_240.0, 5760.0);
        let mid = |cam: Vec2| (cam + WIN / 2.0 - size / 2.0) / (size / 2.0);
        // внутри — как просили
        assert_eq!(camera_at(size / 2.0, size, true), size / 2.0 - WIN / 2.0);
        for c in [
            Vec2::ZERO,
            size,
            Vec2::new(0.0, size.y),
            Vec2::new(-9e4, 2880.0),
        ] {
            let u = mid(camera_at(c, size, true));
            assert!(u.x.abs() + u.y.abs() <= 1.001, "{c}: {u}");
        }
        let u = mid(camera_at(Vec2::ZERO, size, false));
        assert!((u - Vec2::splat(-1.0)).length() < 0.001);
    }

    #[test]
    fn minimap_is_the_field_diamond() {
        assert_eq!(mini_at(Vec2::splat(0.5)), MINI);
        assert_eq!(mini_hit(MINI), Some(Vec2::splat(0.5)));
        assert_eq!(
            mini_at(Vec2::new(0.0, 0.5)),
            MINI - Vec2::new(MINI_R.x, 0.0)
        );
        assert_eq!(
            mini_hit(MINI + MINI_R * 0.8),
            None,
            "угол квадрата вне ромба"
        );
        // ромб целиком на нижней панели
        const { assert!(MINI.y - MINI_R.y >= 640.0 && MINI.y + MINI_R.y <= 768.0) };
        const { assert!(MINI.x + MINI_R.x <= 1024.0) };
    }

    #[test]
    fn shots_turn_counter_clockwise_from_down() {
        assert_eq!(shot_dir(Vec2::Y), 0);
        assert_eq!(shot_dir(Vec2::X), 8);
        assert_eq!(shot_dir(Vec2::NEG_Y), 16);
        assert_eq!(shot_dir(Vec2::NEG_X), 24);
    }

    #[test]
    fn frames_loop_or_freeze() {
        let a = Anim {
            first: 0,
            rows: 3,
            times: vec![100, 200, 5000],
            pal: 0,
        };
        assert_eq!(
            [0, 99, 100, 300, 5299].map(|t| a.row(t, false)),
            [0, 0, 1, 2, 2]
        );
        assert_eq!(a.row(9999, false), 2);
        assert_eq!(a.row(5300, true), 0);
        assert_eq!(Anim::default().row(5, true), 0);
    }

    /// Листы всех отрядов: разметка читается, у действий есть кадры, палитры полные.
    #[test]
    fn every_unit_sheet_draws_every_act() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("web/assets");
        let units: HashMap<String, serde_json::Value> =
            serde_json::from_slice(&std::fs::read(root.join("data/battle_units.json")).unwrap())
                .unwrap();
        let mut seen = 0;
        for (id, u) in &units {
            let sheet = u["sheet"].as_str().unwrap();
            let def: SheetDef = serde_json::from_slice(
                &std::fs::read(root.join(format!("units/{sheet}.json"))).unwrap(),
            )
            .unwrap();
            for act in [
                Act::Stand,
                Act::Walk,
                Act::Run,
                Act::Charge,
                Act::Fight,
                Act::Shoot,
            ] {
                let (_, a) = def.of(act, 0).unwrap_or_else(|| panic!("{id}: {act:?}"));
                assert!(a.first + a.rows * 8 <= def.frames.len(), "{id}: {act:?}");
                assert_eq!(a.times.len(), a.rows, "{id}: {act:?}");
                assert_eq!(def.palettes[a.pal].len(), 2048, "{id}");
            }
            seen += 1;
        }
        assert!(seen > 40);
    }

    #[test]
    fn tint_uses_the_kingdom_ramp_by_weight() {
        let ramp: Vec<[u8; 3]> = (0..=255).map(|i| [i, 0, 0]).collect();
        // цвет 0 — без веса, цвет 1 — целиком цвет державы (яркость 100)
        let hex = "0a141e00646464ff";
        let p = tint_palette(hex, &ramp);
        assert_eq!(p[0], [10, 20, 30]);
        assert_eq!(p[1], [100, 0, 0]);
        assert_eq!(p.len(), 256);
        let def = SheetDef {
            anims: HashMap::from([(
                "idle".to_owned(),
                Anim {
                    first: 0,
                    rows: 1,
                    times: vec![100],
                    pal: 0,
                },
            )]),
            palettes: vec![hex.to_owned()],
            frames: vec![[0, 0, 2, 1, 0, 0]],
        };
        assert_eq!(
            tint_sheet(&[1, 255, 0, 0], 2, [2, 1], &def, &ramp),
            [100, 0, 0, 255, 0, 0, 0, 0]
        );
    }

    fn walls() -> CastleDef {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("web/assets/battle");
        serde_json::from_slice(&std::fs::read(root.join("castle.json")).unwrap()).unwrap()
    }

    #[test]
    fn walls_crumble_by_the_original_steps() {
        let cd = walls();
        let stage = |set: &str, pct| {
            let d = &cd.sets[set]["0_4"];
            let k = d.step(pct).unwrap() as i64;
            d.steps.iter().position(|s| s[1] == k).unwrap()
        };
        assert_eq!([100, 79, 40, 1, 0].map(|p| stage("s", p)), [0, 1, 3, 5, 6]);
        assert_eq!([100, 50, 1, 0].map(|p| stage("w", p)), [0, 1, 2, 3]);
        // место пролома рушится целиком, соседи — вполовину, прочее кольцо цело
        let c = castle("castle_2_8").unwrap();
        let mut works = SiegeWorks {
            segments: vec![100; 6],
            segment_max: 100,
            gate: 40,
            gate_max: 80,
            ..Default::default()
        };
        works.segments[1] = 0;
        let hp: Vec<i64> = (0..c.pieces.len())
            .map(|i| piece_health(c, &works, i))
            .collect();
        assert!(c.breaches[1].iter().all(|&i| hp[i] == 0));
        assert!(c.breaches[0].iter().all(|&i| hp[i] > 0));
        assert_eq!(hp[c.gate], 50);
        assert_eq!(hp.iter().filter(|&&h| h == 0).count(), 3);
        assert!(hp.iter().filter(|&&h| h == 100).count() > c.pieces.len() / 2);
    }

    /// Все спрайты, которые вид берёт по имени, есть в атласах; разметка земли влезает в шейдер.
    #[test]
    fn field_atlases_have_the_named_sprites() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("web/assets/battle");
        let od: ObjectDefs =
            serde_json::from_slice(&std::fs::read(root.join("objects.json")).unwrap()).unwrap();
        assert!(od.get("sel_battle").is_some());
        // каждый кусок каждого города нарисован во всех трёх наборах стен
        let cd = walls();
        let maps = crate::sim::battle_rt_world::battle_maps();
        for (slug, c) in maps
            .iter()
            .filter_map(|m| Some((&m.slug, castle(&m.slug)?)))
        {
            for level in [WallLevel::Palisade, WallLevel::Stone, WallLevel::Bulwark] {
                let set = wall_set(level, c.arab);
                for p in &c.pieces {
                    let d = cd
                        .piece(set, p)
                        .unwrap_or_else(|| panic!("{slug} {set} {p:?}"));
                    let used = d.steps.iter().map(|s| s[1] as usize);
                    assert!(
                        used.chain(d.caps)
                            .chain(d.door.into_iter().flatten())
                            .all(|i| i < cd.rects.len())
                    );
                }
            }
        }
        let gd: GroundDef =
            serde_json::from_slice(&std::fs::read(root.join("ground.json")).unwrap()).unwrap();
        assert!(gd.cells.len() <= 128);
        // вода — подряд до конца первой группы: шейдер берёт кадр сдвигом
        let first = gd.water[0];
        assert!(
            gd.water
                .iter()
                .enumerate()
                .all(|(i, &c)| c == first + i * gd.frames)
        );
    }
}
