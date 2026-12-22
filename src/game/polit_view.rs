//! Политическая карта (F10): краски по фильтру, имена и границы — `view/polit_paint.rs`, наклонная
//! плоскость с дымкой — `shaders/polit_tilt.wgsl`, значки `Images/3dmapicons` стоят на ней вертикально.
//! Кнопки, легенды и панели фильтров — `polit_ui.rs`.

use std::collections::{BTreeSet, HashMap};

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat,
};
use bevy::shader::ShaderRef;
use bevy::sprite::Anchor;
use bevy::sprite_render::{Material2d, Material2dPlugin, MeshMaterial2d};

use super::assets::RawBytes;
use super::hud::Z_MAP;
use super::load::{GameData, PolitFilter, Politmap, Session};
use super::map::{Hovered, MapCam, POLITMAP_SIZE};
use super::polit::{PolitBase, castle_px};
use super::polit_ui::{Asset, PolitUi};
use super::sim::{SimTablesRes, SimWorldRes};
use super::text::Fonts;
use super::ui::{OpenWindows, WinKind};
use crate::data::politmap::ProvinceId;
use crate::sim::army::{MPX, UnitId};
use crate::sim::army_world::{RecruitBlock, RecruitInto};
use crate::sim::court::RoyalRole;
use crate::sim::tables::{BuildingId, Faith, ReligionState};
use crate::sim::town::Availability;
use crate::sim::{SimTables, SimWorld};
use crate::view::polit_paint::{
    Label, Painter, Rgb, Shade, kingdom_font, kingdom_seat, parse_name_positions, relation_shade,
    risk_shade,
};
use crate::view::screen_to_world;
use crate::view::strat::WORLD_PX;

/// Доля размера значка от масштаба карты под ним (по скриншотам 54 и 57).
const MARK_K: f32 = 0.77;
/// Как часто карта следит за миром, с.
const REFRESH_S: f32 = 0.5;

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct TiltMaterial {
    #[texture(0)]
    #[sampler(1)]
    pub map: Handle<Image>,
    #[uniform(2)]
    pub params: TiltParams,
}

#[derive(ShaderType, Clone, Copy, Debug, Default, PartialEq)]
pub struct TiltParams {
    /// xy: точка карты у ближнего края, zw: размер виртуального экрана.
    pub view: Vec4,
    /// xy: размер карты.
    pub map: Vec4,
}

impl Material2d for TiltMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/polit_tilt.wgsl".into()
    }
}

/// Точки имён провинций (`politmap/namepos.in2`).
#[derive(Resource)]
struct NamesPending(Handle<RawBytes>);

#[derive(Resource)]
struct PolitCanvas {
    painter: Painter,
    names: Vec<Option<[f32; 2]>>,
    image: Handle<Image>,
    material: Handle<TiltMaterial>,
    /// Краски и границы без имён — чтобы наведение не перекрашивало всю карту.
    plain: Vec<u8>,
    ground: Option<Ground>,
    labels: Vec<Label>,
}

#[derive(Component)]
struct TiltPlane;

/// Значок на карте: левый нижний угол в пикселях карты.
#[derive(Component)]
struct Mark {
    at: Vec2,
    size: Vec2,
    /// Кадров в столбце и время кадра, с.
    frames: u32,
    frame_s: f32,
    /// Сдвиг накладки от угла значка, px картинки.
    z: f32,
}

#[derive(Clone, PartialEq, Debug)]
struct MarkSpec {
    art: MarkArt,
    at: Vec2,
    size: Vec2,
    frames: u32,
    frame_s: f32,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum MarkArt {
    File(String),
    /// Полководец с гербом державы: картинка и номер герба.
    Shield(&'static str, u16),
}

/// Картинки значков.
#[derive(Resource, Default)]
struct MarkImages {
    files: HashMap<String, Handle<Image>>,
    shields: HashMap<(&'static str, u16), Handle<Image>>,
}

pub struct PolitViewPlugin;

impl Plugin for PolitViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(Material2dPlugin::<TiltMaterial>::default())
            .init_resource::<MarkImages>()
            .add_systems(Startup, load_names)
            .add_systems(
                Update,
                (setup, repaint, aim, spawn_marks, place_marks)
                    .chain()
                    .after(super::map::hover_province),
            );
    }
}

fn load_names(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(NamesPending(assets.load("maps/namepos.in2")));
}

#[allow(clippy::too_many_arguments)]
fn setup(
    mut commands: Commands,
    pending: Option<Res<NamesPending>>,
    raw: Res<Assets<RawBytes>>,
    pm: Option<Res<Politmap>>,
    base: Option<Res<PolitBase>>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<TiltMaterial>>,
) {
    let (Some(pending), Some(pm), Some(base)) = (pending, pm, base) else {
        return;
    };
    let (Some(names), Some(data)) = (
        raw.get(&pending.0),
        images.get(&base.0).and_then(|i| i.data.clone()),
    ) else {
        return;
    };
    commands.remove_resource::<NamesPending>();
    let (w, h) = (pm.map.width(), pm.map.height());
    let plain = data.clone();
    let Some(painter) = Painter::new(w, h, data, pm.map.ids().to_vec()) else {
        error!("политическая карта: атлас не {w}×{h} RGBA");
        return;
    };
    let mut img = Image::new(
        Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        plain.clone(),
        TextureFormat::Rgba8Unorm, // сырые байты sRGB: смешивает и сглаживает их шейдер
        RenderAssetUsages::default(),
    );
    img.sampler = ImageSampler::linear();
    let image = images.add(img);
    let material = materials.add(TiltMaterial {
        map: image.clone(),
        params: TiltParams {
            map: Vec4::new(w as f32, h as f32, 0.0, 0.0),
            ..default()
        },
    });
    commands.spawn((
        TiltPlane,
        Mesh2d(meshes.add(Rectangle::new(1.0, 1.0))),
        MeshMaterial2d(material.clone()),
        Transform::from_xyz(0.0, 0.0, Z_MAP),
        Visibility::Hidden,
    ));
    commands.insert_resource(PolitCanvas {
        painter,
        names: parse_name_positions(&String::from_utf8_lossy(&names.0)),
        image,
        material,
        plain,
        ground: None,
        labels: Vec::new(),
    });
}

// ---------------------------------------------------------------------------------------------
// что нарисовать
// ---------------------------------------------------------------------------------------------

/// Краски и границы.
#[derive(Clone, PartialEq, Debug)]
struct Ground {
    shades: Vec<Shade>,
    borders: Borders,
}

#[derive(Clone, PartialEq, Debug)]
enum Borders {
    /// Между державами, кроме сюзерена с вассалом.
    Kingdoms {
        owner: Vec<Option<usize>>,
        bound: BTreeSet<(usize, usize)>,
    },
    /// Только вокруг своих земель.
    Mine(Vec<bool>),
}

impl Borders {
    fn between(&self, a: u8, b: u8) -> bool {
        let (a, b) = (a as usize, b as usize);
        match self {
            Borders::Kingdoms { owner, bound } => match (owner[a], owner[b]) {
                (Some(x), Some(y)) => x != y && !bound.contains(&(x.min(y), x.max(y))),
                (x, y) => x != y,
            },
            Borders::Mine(mine) => mine[a] != mine[b],
        }
    }
}

const GREEN: Rgb = [0, 255, 0];
const DARK_GREEN: Rgb = [0, 125, 0];
const FEATURE: Rgb = [0, 93, 0];
const GOOD: Rgb = [0, 73, 255];
const MAGENTA: Rgb = [222, 0, 222];

fn faith_color(st: ReligionState) -> Rgb {
    match st {
        ReligionState::Catholic => [0, 0, 255],
        ReligionState::CatholicExcommunicated => [0, 0, 132],
        ReligionState::OrthodoxDependent => MAGENTA,
        ReligionState::OrthodoxIndependent => [115, 0, 115],
        ReligionState::Muslim => [0, 125, 0],
        ReligionState::Pagan => [255, 125, 0],
    }
}

/// Доступен ли отряд или постройка: есть, может появиться, нет.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reach {
    Now,
    Could,
    No,
}

pub fn unit_reach(w: &SimWorld, t: &SimTables, k: usize, p: ProvinceId, u: UnitId) -> Reach {
    let Some(o) = w
        .recruit_options(t, k, p, RecruitInto::Garrison)
        .into_iter()
        .find(|o| o.unit == u)
    else {
        return Reach::No;
    };
    let mut hard = o.blocks.iter().filter(|b| b.is_hard()).peekable();
    if hard.peek().is_none() {
        return Reach::Now;
    }
    let could = hard.all(|b| match *b {
        RecruitBlock::NeedBuilding(b) => !matches!(w.availability(t, p, b), Availability::Never(_)),
        RecruitBlock::NeedGood(_) => true,
        _ => false,
    });
    if could { Reach::Could } else { Reach::No }
}

/// Ленты — где уже есть всё, что постройке нужно. На скриншоте 61 у Дозорной башни, которой не нужно
/// ничего, лент нет ни в одной провинции без неё.
pub fn building_reach(w: &SimWorld, t: &SimTables, p: ProvinceId, b: BuildingId) -> Reach {
    let d = &t.buildings[b];
    match w.availability(t, p, b) {
        Availability::Built | Availability::Upgraded => Reach::Now,
        Availability::Available if !(d.requires.is_empty() && d.requires_features.is_empty()) => {
            Reach::Could
        }
        _ => Reach::No,
    }
}

fn reach_shade(r: Reach, mine: bool) -> Shade {
    let c = if mine { GREEN } else { DARK_GREEN };
    match r {
        Reach::Now => Shade::solid(c, 22, 2),
        Reach::Could => Shade::stripes(c, 22, 2),
        Reach::No => Shade::default(),
    }
}

fn asset_shade(w: &SimWorld, t: &SimTables, p: ProvinceId, a: Asset) -> Shade {
    let Some(pr) = w.province(p) else {
        return Shade::default();
    };
    match a {
        Asset::Feature(f) if pr.features.has(f) => Shade::solid(FEATURE, 24, 2),
        Asset::Feature(_) => Shade::default(),
        Asset::Good(g) if t.goods[g as usize].exotic => {
            let here = pr.owner.is_some_and(|k| {
                w.kingdoms[k]
                    .imports
                    .iter()
                    .any(|i| i.good == g && i.province == p as u16)
            });
            if here {
                Shade::solid(MAGENTA, 22, 2)
            } else {
                Shade::default()
            }
        }
        Asset::Good(g) => {
            let by = &t.goods[g as usize].produced_by;
            if by.iter().any(|&b| pr.town.has(b)) {
                Shade::solid(GOOD, 21, 2)
            } else if by
                .iter()
                .any(|&b| building_reach(w, t, p, b) == Reach::Could)
            {
                Shade::stripes(GOOD, 21, 2)
            } else {
                Shade::default()
            }
        }
    }
}

struct Scene<'a> {
    w: &'a SimWorld,
    t: &'a SimTables,
    data: &'a GameData,
    filter: PolitFilter,
    ui: &'a PolitUi,
    /// Чужая держава, чья панель открыта.
    picked: Option<usize>,
}

impl Scene<'_> {
    fn color(&self, k: usize) -> Rgb {
        let setup = self.data.world.period(self.w.period);
        setup.kingdoms.get(k).map_or([128; 3], |x| x.polit_color)
    }

    fn shade(&self, p: ProvinceId) -> Shade {
        let w = self.w;
        let Some(pr) = w.province(p) else {
            return Shade::default();
        };
        let mine = pr.owner.is_some() && pr.owner == w.player;
        if self.filter == PolitFilter::Assets {
            return self.ui.asset.map_or_else(Shade::default, |a| {
                asset_shade(w, self.t, p, a)
            });
        }
        let Some(k) = pr.owner else {
            return Shade::default();
        };
        let me = w.player;
        match self.filter {
            PolitFilter::Vassals => {
                let keep = if self.picked == Some(k) { 13 } else { 24 };
                let over = w.kingdoms[k].suzerain.map(|s| self.color(s));
                Shade::solid(self.color(k), keep, 2).with_hatch(over, 1)
            }
            PolitFilter::Relation | PolitFilter::Stance if mine => {
                Shade::solid(self.color(k), 13, 1)
            }
            PolitFilter::Relation => {
                me.map_or_else(Shade::default, |m| relation_shade(w.relation(m, k)))
            }
            PolitFilter::Stance => {
                let Some(m) = me else {
                    return Shade::default();
                };
                let c = if w.at_war(m, k) {
                    [255, 0, 0]
                } else if w.allied(m, k) {
                    GREEN
                } else if w.has_nap(m, k) {
                    DARK_GREEN
                } else if w.has_trade(m, k) {
                    [250, 219, 0]
                } else {
                    return Shade::default();
                };
                Shade::solid(c, 28, 1)
            }
            PolitFilter::Religion => {
                let st = w.kingdoms[k].religion;
                let other = (pr.faith != st.faith())
                    .then(|| faith_color(ReligionState::initial(pr.faith)));
                Shade::solid(faith_color(st), 18, 1).with_hatch(other, 0)
            }
            PolitFilter::RevoltRisk if mine => risk_shade(pr.risk),
            PolitFilter::RevoltRisk | PolitFilter::Assets => Shade::default(),
            PolitFilter::Units => self.ui.unit.map_or_else(Shade::default, |u| {
                reach_shade(unit_reach(w, self.t, k, p, u), mine)
            }),
            PolitFilter::Buildings => self.ui.picked_building().map_or_else(Shade::default, |b| {
                reach_shade(building_reach(w, self.t, p, b), mine)
            }),
        }
    }

    fn ground(&self) -> Ground {
        let w = self.w;
        let shades = (0..=255u8).map(|p| self.shade(p)).collect();
        let owner: Vec<Option<usize>> = (0..=255u8)
            .map(|p| w.province(p).and_then(|x| x.owner))
            .collect();
        let borders = if self.filter == PolitFilter::Vassals {
            let bound = w
                .kingdoms
                .iter()
                .enumerate()
                .filter_map(|(k, x)| x.suzerain.map(|s| (k.min(s), k.max(s))))
                .collect();
            Borders::Kingdoms { owner, bound }
        } else {
            Borders::Mine(
                owner
                    .iter()
                    .map(|o| o.is_some() && *o == w.player)
                    .collect(),
            )
        };
        Ground { shades, borders }
    }

    fn kingdom_names(&self) -> bool {
        matches!(
            self.filter,
            PolitFilter::Vassals
                | PolitFilter::Relation
                | PolitFilter::Stance
                | PolitFilter::Religion
        )
    }

    fn labels(
        &self,
        names: &[Option<[f32; 2]>],
        adjacency: &[Vec<ProvinceId>],
        hovered: Option<ProvinceId>,
    ) -> Vec<Label> {
        let w = self.w;
        if !self.kingdom_names() {
            return w
                .provinces
                .iter()
                .filter_map(|p| {
                    let bright = hovered == Some(p.id);
                    let [x, y] = (*names.get(p.id as usize)?)?;
                    Some(Label {
                        text: self.data.world.province(p.id)?.name.ru.clone(),
                        font: "arial_8i",
                        at: [x + 10.0, y + 3.0],
                        bright,
                    })
                })
                .collect();
        }
        let setup = self.data.world.period(w.period);
        (0..w.kingdoms.len())
            .filter(|&k| w.alive(k))
            .filter_map(|k| {
                Some(Label {
                    text: setup.kingdoms.get(k)?.name.ru.clone(),
                    font: kingdom_font(w.kingdoms[k].provinces.len()),
                    at: seat(w, names, adjacency, k)?,
                    bright: self.picked == Some(k),
                })
            })
            .collect()
    }
}

fn seat(
    w: &SimWorld,
    names: &[Option<[f32; 2]>],
    adjacency: &[Vec<ProvinceId>],
    k: usize,
) -> Option<[f32; 2]> {
    let at = |p: u8| names.get(p as usize).copied().flatten();
    // столица — первая в списке: у держав в одну-две провинции имя стоит над ней
    let mut own = w.kingdoms[k].provinces.clone();
    if let Some(i) = own.iter().position(|&p| Some(p) == w.kingdoms[k].capital) {
        own[..=i].rotate_right(1);
    }
    kingdom_seat(&own, adjacency, at).and_then(at)
}

/// Чужая держава, чья панель открыта.
fn picked_kingdom(w: &SimWorld, session: &Session, open: &OpenWindows) -> Option<usize> {
    session
        .selected
        .filter(|_| open.is_open(WinKind::Foreign))
        .and_then(|p| w.province(p))
        .and_then(|p| p.owner)
        .filter(|&k| Some(k) != w.player)
}

#[allow(clippy::too_many_arguments)]
fn repaint(
    canvas: Option<ResMut<PolitCanvas>>,
    (data, pm, fonts, tables): (
        Option<Res<GameData>>,
        Option<Res<Politmap>>,
        Option<Res<Fonts>>,
        Option<Res<SimTablesRes>>,
    ),
    session: Option<Res<Session>>,
    world: Option<Res<SimWorldRes>>,
    ui: Res<PolitUi>,
    open: Res<OpenWindows>,
    hovered: Res<Hovered>,
    time: Res<Time<Real>>,
    mut next: Local<f32>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<TiltMaterial>>,
) {
    let (Some(mut canvas), Some(data), Some(pm), Some(fonts), Some(tables)) =
        (canvas, data, pm, fonts, tables)
    else {
        return;
    };
    let (Some(session), Some(world)) = (session, world) else {
        return;
    };
    if !session.political {
        return;
    }
    let now = time.elapsed_secs();
    let asked = session.is_changed() || ui.is_changed() || open.is_changed();
    if !asked && !hovered.is_changed() && now < *next {
        return;
    }
    let scene = Scene {
        w: &world.0,
        t: &tables.0,
        data: &data,
        filter: session.filter,
        ui: &ui,
        picked: picked_kingdom(&world.0, &session, &open),
    };
    let canvas = canvas.bypass_change_detection();
    let mut dirty = false;
    if asked || now >= *next || canvas.ground.is_none() {
        *next = now + REFRESH_S;
        let ground = scene.ground();
        if canvas.ground.as_ref() != Some(&ground) {
            canvas.plain = canvas
                .painter
                .paint(&ground.shades, |a, b| ground.borders.between(a, b));
            canvas.ground = Some(ground);
            dirty = true;
        }
    }
    let labels = scene.labels(&canvas.names, &pm.adjacency, hovered.0);
    if !dirty && labels == canvas.labels {
        return;
    }
    let mut out = canvas.plain.clone();
    // выделенное имя — поверх соседних
    for l in labels.iter().filter(|l| !l.bright).chain(labels.iter().filter(|l| l.bright)) {
        if let Some(f) = fonts.get(l.font) {
            canvas.painter.label(&mut out, &f.font, l);
        }
    }
    canvas.labels = labels;
    if let Some(mut img) = images.get_mut(&canvas.image) {
        img.data = Some(out);
    }
    // текстура пересоздана — материал собирает привязку заново
    let _ = materials.get_mut(&canvas.material);
}

/// Плоскость на весь экран; камера — в шейдере.
fn aim(
    canvas: Option<Res<PolitCanvas>>,
    session: Option<Res<Session>>,
    cam: Res<MapCam>,
    mut plane: Query<(&mut Transform, &mut Visibility), With<TiltPlane>>,
    mut materials: ResMut<Assets<TiltMaterial>>,
) {
    let Some(canvas) = canvas else { return };
    let on = session.is_some_and(|s| s.political) && cam.0.tilt;
    for (mut t, mut v) in &mut plane {
        v.set_if_neq(if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        t.set_if_neq(
            Transform::from_xyz(0.0, 0.0, Z_MAP).with_scale(cam.0.screen.extend(1.0)),
        );
    }
    if !on {
        return;
    }
    let view = cam.0.center.extend(cam.0.screen.x).extend(cam.0.screen.y);
    if materials
        .get(&canvas.material)
        .is_some_and(|m| m.params.view != view)
        && let Some(mut m) = materials.get_mut(&canvas.material)
    {
        m.params.view = view;
    }
}

// ---------------------------------------------------------------------------------------------
// значки
// ---------------------------------------------------------------------------------------------

fn still(name: &str, at: Vec2, w: f32, h: f32) -> MarkSpec {
    MarkSpec {
        art: MarkArt::File(name.to_owned()),
        at,
        size: Vec2::new(w, h),
        frames: 1,
        frame_s: 1.0,
    }
}

fn anim(name: &str, at: Vec2, w: f32, h: f32, frames: u32, ms: f32) -> MarkSpec {
    MarkSpec {
        frames,
        frame_s: ms / 1000.0,
        ..still(name, at, w, h)
    }
}

fn army_px(pos: [i64; 2]) -> Vec2 {
    Vec2::new(pos[0] as f32, pos[1] as f32) / MPX as f32 * (POLITMAP_SIZE / WORLD_PX)
}

fn marks(s: &Scene, canvas: &PolitCanvas, pm: &Politmap) -> Vec<MarkSpec> {
    let (w, data) = (s.w, s.data);
    let mut out = Vec::new();
    let castle = |p: ProvinceId| data.world.province(p).map(|x| castle_px(pm, x.castle_pt));
    let name = |p: ProvinceId| canvas.names[p as usize].map(Vec2::from_array);
    for b in w.armies.battles.values() {
        let at = army_px(b.pos) + Vec2::new(10.0 - 27.5, 10.0);
        out.push(anim("pmap/battle", at, 55.0, 95.0, 16, 100.0));
    }
    for p in &w.provinces {
        if p.unrest.in_riot()
            && let Some(at) = castle(p.id)
        {
            let at = at + Vec2::new(14.0 - 44.0, 18.0);
            out.push(anim("pmap/firemap", at, 88.0, 86.0, 16, 100.0));
        }
    }
    match s.filter {
        PolitFilter::Vassals => {
            let setup = data.world.period(w.period);
            for a in w.armies.armies.values().filter(|a| a.pos != [0, 0] && !a.in_town) {
                let at = army_px(a.pos);
                if a.rebel.is_some() {
                    let at = at - Vec2::new(13.0, 0.0);
                    out.push(anim("pmap/rebel", at, 26.0, 52.0, 10, 130.0));
                } else if let Some(k) = a.owner {
                    let role = a
                        .marshal
                        .and_then(|m| w.kingdoms[k].court.get(m))
                        .and_then(|m| m.royal_role);
                    let pic = match role {
                        Some(RoyalRole::King) => "king",
                        Some(RoyalRole::Prince(_)) => "prince",
                        None => "knight",
                    };
                    let shield = setup.kingdoms.get(k).map_or(0, |x| x.shield as u16);
                    out.push(MarkSpec {
                        art: MarkArt::Shield(pic, shield),
                        ..still("", at + Vec2::new(5.0 - 27.0, 3.0), 54.0, 55.0)
                    });
                }
            }
        }
        PolitFilter::Relation => {
            let Some(me) = w.player else { return out };
            for k in (0..w.kingdoms.len()).filter(|&k| k != me && w.alive(k)) {
                let Some(at) = seat(w, &canvas.names, &pm.adjacency, k) else {
                    continue;
                };
                let at = Vec2::from_array(at);
                if w.diplomacy.relations.married(me, k) {
                    out.push(still("pmap/marriage", at + Vec2::new(-14.5, 41.0), 29.0, 28.0));
                } else {
                    let (prince, princess) = w.marriage_prospects(k);
                    let both = prince && princess;
                    let mut put = |pic: &str, dx: f32| {
                        let d = if both {
                            Vec2::new(dx, 29.0)
                        } else {
                            Vec2::new(-10.0, 26.0)
                        };
                        out.push(still(pic, at + d, 28.0, 16.0));
                    };
                    if prince {
                        put("pmap/princeicon", -20.0);
                    }
                    if princess {
                        put("pmap/princessicon", 0.0);
                    }
                }
                let pic = if w.at_war(me, k) {
                    "pmap/war"
                } else if w.allied(me, k) {
                    "pmap/alliance"
                } else if w.has_nap(me, k) {
                    "pmap/na"
                } else if w.has_trade(me, k) {
                    "pmap/trade"
                } else {
                    continue;
                };
                out.push(still(pic, at + Vec2::new(-14.0, -8.0), 49.0, 33.0));
            }
        }
        PolitFilter::Religion => {
            for c in &w.religion.conversions {
                let pic = match c.faith {
                    Faith::Catholic => "pmap/catholic",
                    Faith::Orthodox => "pmap/orthodox",
                    Faith::Muslim => "pmap/muslim",
                    Faith::Pagan => continue,
                };
                if let Some(at) = name(c.province as ProvinceId) {
                    let at = at + Vec2::new(7.0 - 34.0, -3.0);
                    out.push(anim(pic, at, 68.0, 68.0, 10, 100.0));
                }
            }
        }
        PolitFilter::RevoltRisk => {
            for p in w.provinces.iter().filter(|p| p.owner.is_some()) {
                if let Some(at) = name(p.id) {
                    let pic = format!("pcastle/castle{}", p.town.level.clamp(1, 12));
                    out.push(still(&pic, at + Vec2::new(9.0 - 24.0, -3.0), 42.0, 21.0));
                }
            }
        }
        PolitFilter::Buildings => {
            let pick = s.ui.picked_building();
            for p in &w.provinces {
                if pick.is_some()
                    && p.town.construction.as_ref().map(|c| c.building) == pick
                    && let Some(at) = name(p.id)
                {
                    let at = at + Vec2::new(7.0 - 23.5, -3.0);
                    out.push(anim("pmap/worker", at, 47.0, 51.0, 10, 100.0));
                }
            }
        }
        PolitFilter::Stance | PolitFilter::Assets | PolitFilter::Units => {}
    }
    out.sort_by(|a, b| a.at.y.total_cmp(&b.at.y));
    out
}

/// Полководец с гербом: чёрное поле щита (x 22…36, y 25…46) заполняет маленький герб державы.
fn with_shield(pic: &Image, shields: &Image, cell: [u32; 2], col: u32, row: u32) -> Option<Image> {
    let (w, sw) = (pic.width() as usize, shields.width() as usize);
    let mut out = pic.data.clone()?;
    let src = shields.data.as_deref()?;
    let (fw, fh) = (15, 22);
    for y in 0..fh {
        for x in 0..fw {
            let o = ((y + 25) * w + x + 22) * 4;
            let Some(px) = out.get_mut(o..o + 4) else {
                continue;
            };
            if px[..3] != [0; 3] || px[3] < 128 {
                continue;
            }
            // среднее по пикселям герба, попавшим в точку
            let span = |i: usize, n: usize, c: u32| {
                let c = c as usize;
                (i * c / n)..((i + 1) * c).div_ceil(n)
            };
            let (mut sum, mut n) = ([0u32; 3], 0u32);
            for sy in span(y, fh, cell[1]) {
                for sx in span(x, fw, cell[0]) {
                    let i = ((row * cell[1]) as usize + sy) * sw + (col * cell[0]) as usize + sx;
                    if let Some(s) = src.get(i * 4..i * 4 + 4).filter(|s| s[3] >= 128) {
                        for (a, b) in sum.iter_mut().zip(s) {
                            *a += *b as u32;
                        }
                        n += 1;
                    }
                }
            }
            for (a, b) in px.iter_mut().zip(sum) {
                *a = b.checked_div(n).map_or(*a, |v| v as u8);
            }
        }
    }
    let mut img = pic.clone();
    img.data = Some(out);
    img.sampler = ImageSampler::linear();
    Some(img)
}

#[allow(clippy::too_many_arguments)]
fn spawn_marks(
    mut commands: Commands,
    canvas: Option<Res<PolitCanvas>>,
    (data, pm, tables, world, session): (
        Option<Res<GameData>>,
        Option<Res<Politmap>>,
        Option<Res<SimTablesRes>>,
        Option<Res<SimWorldRes>>,
        Option<Res<Session>>,
    ),
    ui: Res<PolitUi>,
    assets: Res<AssetServer>,
    mut art: ResMut<MarkImages>,
    mut images: ResMut<Assets<Image>>,
    old: Query<Entity, With<Mark>>,
    mut shown: Local<Vec<MarkSpec>>,
) {
    let (Some(canvas), Some(data), Some(pm), Some(tables), Some(world), Some(session)) =
        (canvas, data, pm, tables, world, session)
    else {
        return;
    };
    let specs = if session.political {
        if !world.is_changed() && !session.is_changed() && !ui.is_changed() && !shown.is_empty() {
            return;
        }
        let scene = Scene {
            w: &world.0,
            t: &tables.0,
            data: &data,
            filter: session.filter,
            ui: &ui,
            picked: None,
        };
        marks(&scene, &canvas, &pm)
    } else {
        Vec::new()
    };
    if *shown == specs {
        return;
    }
    let mut file = |name: &str| {
        art.files
            .entry(name.to_owned())
            .or_insert_with(|| assets.load(format!("{name}.png")))
            .clone()
    };
    // картинки для гербов — на CPU; пока не загрузились, значки подождут
    let mut ready = Vec::new();
    for s in &specs {
        ready.push(match &s.art {
            MarkArt::File(n) => Some(file(&format!("ui/orig/{n}"))),
            MarkArt::Shield(pic, _) => {
                file(&format!("ui/orig/pmap/{pic}"));
                file("ui/shields_small");
                None
            }
        });
    }
    for (s, h) in specs.iter().zip(&mut ready) {
        let MarkArt::Shield(pic, shield) = s.art else {
            continue;
        };
        let key = (pic, shield);
        if let Some(x) = art.shields.get(&key) {
            *h = Some(x.clone());
            continue;
        }
        let grid = data.world.shield_atlas.small;
        let made = (|| {
            let p = images.get(art.files.get(&format!("ui/orig/pmap/{pic}"))?)?;
            let a = images.get(art.files.get("ui/shields_small")?)?;
            let n = shield as u32;
            with_shield(p, a, grid.cell, n % grid.cols, n / grid.cols)
        })();
        let Some(img) = made else { return };
        let x = images.add(img);
        art.shields.insert(key, x.clone());
        *h = Some(x);
    }
    for e in &old {
        commands.entity(e).despawn();
    }
    for (i, (s, h)) in specs.iter().zip(ready).enumerate() {
        let Some(image) = h else { continue };
        commands.spawn((
            Mark {
                at: s.at,
                size: s.size,
                frames: s.frames,
                frame_s: s.frame_s,
                z: Z_MAP + 0.1 + i as f32 * 0.002,
            },
            Sprite {
                image,
                rect: (s.frames > 1).then(|| Rect::from_corners(Vec2::ZERO, s.size)),
                ..default()
            },
            Anchor::BOTTOM_LEFT,
            Transform::default(),
        ));
    }
    *shown = specs;
}

/// Значки стоят на плоскости: ширина — по дальности, высота чуть сплюснута, как в оригинале.
fn place_marks(
    cam: Res<MapCam>,
    time: Res<Time>,
    mut marks: Query<(&Mark, &mut Sprite, &mut Transform)>,
) {
    let v = cam.0;
    for (m, mut s, mut t) in &mut marks {
        if m.frames > 1 {
            let f = (time.elapsed_secs() / m.frame_s) as u32 % m.frames;
            let top = f as f32 * m.size.y;
            let r = Rect::new(0.0, top, m.size.x, top + m.size.y);
            if s.rect != Some(r) {
                s.rect = Some(r);
            }
        }
        let k = v.scale_at(m.at);
        let size = Vec2::new(m.size.x, m.size.y * 0.93) * k * MARK_K;
        if s.custom_size != Some(size) {
            s.custom_size = Some(size);
        }
        t.set_if_neq(Transform::from_translation(
            screen_to_world(v.map_to_virtual(m.at), v.screen).extend(m.z),
        ));
    }
}
