//! Стратегическая карта (Q3b): мир 28 672 px в виде сверху под углом, как в оригинале.
//!
//! * **земля** — один квад с шейдером `shaders/strat_ground.wgsl`: сетки мира (`maps/world/*.dt`)
//!   лежат в GPU целиком (≈ 20 МБ), текстуры земли — массивом с мипами; потоковой подгрузки нет;
//! * **деревья** — второй квад, `shaders/strat_trees.wgsl` (дерево в каждой клетке wtrees.dt);
//! * пятна, горы, озёра, зоны, города, флаги, облака, подписи, армии — спрайты Bevy в атласах
//!   `strat/*.png` (собирает `web/prepare_assets.py`), дети [`StratRoot`].
//!
//! Переключение с политкартой — F10 / кнопка `polit_map` ([`sync_view`]): у каждого вида своя камера,
//! центр переносится в ту же точку Европы. Форматы и координаты — `docs/ENGINE.md`, «Стратегическая карта».

use std::collections::HashMap;

use bevy::asset::{LoadState, RenderAssetUsages};
use bevy::image::{
    ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor,
};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat, TextureViewDescriptor,
    TextureViewDimension,
};
use bevy::shader::ShaderRef;
use bevy::sprite::Anchor;
use bevy::sprite_render::{AlphaMode2d, Material2d, MeshMaterial2d};

use super::assets::RawBytes;
use super::hud::Z_MAP;
use super::load::{GameData, Session};
use super::map::{Hovered, MapCam, POLITMAP_SIZE};
use super::screen::ScreenFit;
use super::text::{Align, BitmapText};
use super::campaign::PeriodBound;
use crate::data::politmap::ProvinceId;
use crate::data::strat::StratDefs;
use crate::data::world::{Period, PeriodSetup};
use crate::sim::SimWorld;
use crate::sim::zones::{Zone, ZoneKind};
use crate::data::worldmap::{CELLS, VERTS, WORLD_FILES, WorldGrids};
use crate::view::MapView;
use crate::view::raster::{Rgba, ramps_from};
use crate::view::strat::{
    DEFAULT_ZOOM, MAX_ZOOM, MIN_ZOOM, STRAT_SIZE, castle_culture, castle_world, depth, mip_lod,
    polit_to_strat, strat_local, strat_to_polit, town_level, world_to_strat, zone_culture,
    zone_level,
};
use crate::view::strat_tex::{
    self, ArrayTex, TILE_MIPS, cell_texture, coarse_texture, kingdom_flag, kingdom_lut,
    terrain_arrays, tile_atlas, tree_sheets, vertex_texture,
};

/// Слои внутри [`StratRoot`] (локальный z).
const Z_GROUND: f32 = 0.0;
const Z_PATCH: f32 = 0.1;
const Z_TREES: f32 = 0.2;
/// Объекты, зоны, города, армии: `Z_OBJECT + depth × Z_DEPTH` — ниже на экране рисуется поверх.
pub const Z_OBJECT: f32 = 0.3;
pub const Z_DEPTH: f32 = 0.4;
const Z_CLOUD_SHADOW: f32 = 0.85;
const Z_CLOUD: f32 = 0.9;
const Z_LABEL: f32 = 0.95;
/// Подписи провинций видны начиная с этого зума.
const LABEL_MIN_ZOOM: f32 = 0.3;
/// Кремовые подписи с тёмной тенью (скриншоты 22, 78 оригинала).
const LABEL_COLOR: Color = Color::srgb(0.96, 0.93, 0.80);
const LABEL_SHADOW: Color = Color::srgba(0.05, 0.04, 0.02, 0.9);
/// Облака: сколько вокруг вида, скорость ветра (страт-px/с).
const CLOUDS: usize = 14;
pub const WIND: Vec2 = Vec2::new(14.0, 4.0);
/// Атмосфера (Q26): пена прибоя и маска блика солнца (`web/prepare_atmosphere_assets.py`).
const ATMO_FOAM: &str = "atmo/worldfoam.png";
const ATMO_SUNSHINE: &str = "atmo/sunshine.png";
/// Флаги: кадров и кадров в секунду (`animtime = 66` мс).
pub const FLAG_FPS: f32 = 15.0;

// ---------------------------------------------------------------- материалы

/// Земля: `shaders/strat_ground.wgsl`.
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct GroundMaterial {
    #[texture(0)]
    #[sampler(1)]
    pub vgrid: Handle<Image>,
    #[texture(2)]
    #[sampler(3)]
    pub cgrid: Handle<Image>,
    #[texture(4)]
    #[sampler(5)]
    pub sgrid: Handle<Image>,
    #[texture(6, dimension = "2d_array")]
    #[sampler(7)]
    pub terrain: Handle<Image>,
    #[texture(8, dimension = "2d_array")]
    #[sampler(9)]
    pub water: Handle<Image>,
    #[texture(10)]
    #[sampler(11)]
    pub tiles: Handle<Image>,
    #[texture(12)]
    #[sampler(13)]
    pub lut: Handle<Image>,
    #[uniform(14)]
    pub params: GroundParams,
    /// Пена прибоя `atmo/worldfoam.png` (Q26).
    #[texture(15)]
    #[sampler(16)]
    pub foam: Handle<Image>,
    /// Маска блика солнца `atmo/sunshine.png` (Q26).
    #[texture(17)]
    #[sampler(18)]
    pub sunshine: Handle<Image>,
}

#[derive(ShaderType, Clone, Copy, Debug, Default, PartialEq)]
pub struct GroundParams {
    /// x: время, y: мип, z: полуширина полосы границы (доля клетки), w: границы государств.
    pub a: Vec4,
    /// x: провинция под курсором (−1), y: выбранная, z: мип тайлов.
    pub b: Vec4,
    /// Атмосфера (Q26): x — прибой, y — блик солнца, z — анимация воды, w — пасмурность 0…1.
    pub c: Vec4,
    /// Видимая часть карты в страт-px: левый верхний угол и размер.
    pub d: Vec4,
}

impl Material2d for GroundMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/strat_ground.wgsl".into()
    }
}

/// Деревья: `shaders/strat_trees.wgsl`.
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct TreesMaterial {
    #[texture(0)]
    #[sampler(1)]
    pub cgrid: Handle<Image>,
    #[texture(2, dimension = "2d_array")]
    #[sampler(3)]
    pub sheets: Handle<Image>,
    #[uniform(4)]
    pub params: TreeParams,
}

#[derive(ShaderType, Clone, Copy, Debug, Default, PartialEq)]
pub struct TreeParams {
    /// x: мип листов.
    pub a: Vec4,
    /// Точки привязки наборов 1…5.
    pub origins: [Vec4; 6],
}

impl Material2d for TreesMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/strat_trees.wgsl".into()
    }
    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

// ---------------------------------------------------------------- ресурсы и компоненты

/// Корень стратегической карты: локальные координаты — [`strat_local`], масштаб — зум камеры.
#[derive(Component)]
pub struct StratRoot;

/// Сетки мира и описание ассетов (на CPU: выбор провинции, пути армий).
#[derive(Resource)]
pub struct StratWorld {
    pub grids: WorldGrids,
    pub defs: StratDefs,
}

impl StratWorld {
    /// Провинция в точке стратегической карты (страт-px).
    pub fn province_at(&self, s: Vec2) -> Option<crate::data::politmap::ProvinceId> {
        let w = crate::view::strat::strat_to_world(s);
        self.grids.realms.province_at_world(w.x, w.y)
    }
}

#[derive(Resource)]
pub struct StratLayer {
    pub ground: Handle<GroundMaterial>,
    pub trees: Handle<TreesMaterial>,
    pub lut: Handle<Image>,
}

/// Перекрашенные в цвета государств картинки (флаги замков, знамёна армий, фигуры армий).
#[derive(Resource, Default)]
pub struct KingdomArt {
    pub castle_flags: HashMap<usize, Handle<Image>>,
    pub army_flags: HashMap<usize, Handle<Image>>,
    pub armies: HashMap<usize, Handle<Image>>,
    pub flag_layout: Option<Handle<TextureAtlasLayout>>,
    pub banner_layout: Option<Handle<TextureAtlasLayout>>,
    pub army_layout: Option<Handle<TextureAtlasLayout>>,
    /// Лист армии (RGBA и карта W) и рампы `colorization` — на CPU для перекраски новых армий.
    pub army_sheets: Option<(Rgba, Rgba)>,
    /// Лист флагов (RGBA и карта W) — на CPU для перекраски при старте партии (Q4).
    pub flag_sheets: Option<(Rgba, Rgba)>,
    /// Атласы городов и зон (для расстановки при старте партии).
    pub towns_img: Handle<Image>,
    pub zones_img: Handle<Image>,
    pub ramps: Vec<Vec<[u8; 3]>>,
}

/// Камеры двух видов: активная лежит в [`MapCam`], вторая ждёт здесь.
#[derive(Resource)]
pub struct ViewCams {
    pub polit: MapView,
    pub strat: MapView,
    /// Стратегический вид ещё не показывали: центр — на столице игрока, а не перенос с политкарты.
    pub fresh_strat: bool,
    /// Политкарта, какой её открыли с стратегической: если её не двигали, возвращаемся туда же, где были
    /// (центр политкарты на мелком зуме зажат и не хранит точку).
    pub polit_opened: Option<MapView>,
}

/// Анимация по кадрам атласа (флаги).
#[derive(Component)]
pub struct FrameAnim {
    pub frames: usize,
    pub fps: f32,
    pub phase: f32,
}

#[derive(Component)]
pub struct Cloud {
    vel: Vec2,
    /// Точка облака (тени) в страт-px.
    pos: Vec2,
}

/// Спрайт облака (`shadow: false`) или его тени — для погоды и переключателей «Графики» (Q26).
#[derive(Component)]
pub struct CloudPart {
    pub shadow: bool,
    /// Непрозрачность в ясную погоду.
    pub alpha: f32,
}

/// Загрузка в два шага: сетки и `strat.json`, затем картинки по списку из json.
#[derive(Resource)]
pub struct StratPending {
    raw: Vec<(String, Handle<RawBytes>)>,
    images: Vec<(String, Handle<Image>)>,
    defs: Option<StratDefs>,
}

/// Картинки только для CPU (собираются в массивы текстур / перекрашиваются).
const CPU_IMAGES: [&str; 5] = [
    "strat/army.png",
    "strat/army_w.png",
    "strat/flags.png",
    "strat/flags_w.png",
    "strat/colorization.png",
];

pub fn start_strat_loading(mut commands: Commands, assets: Res<AssetServer>) {
    let mut raw: Vec<(String, Handle<RawBytes>)> = WORLD_FILES
        .iter()
        .map(|f| {
            let p = format!("maps/world/{f}.dt");
            (p.clone(), assets.load(p))
        })
        .collect();
    raw.push(("data/strat.json".into(), assets.load("data/strat.json")));
    commands.insert_resource(StratPending {
        raw,
        images: Vec::new(),
        defs: None,
    });
}

pub(super) fn load_image(assets: &AssetServer, path: &str, cpu_only: bool) -> Handle<Image> {
    let usage = if cpu_only {
        RenderAssetUsages::MAIN_WORLD
    } else {
        RenderAssetUsages::default()
    };
    assets
        .load_builder()
        .with_settings(move |s: &mut ImageLoaderSettings| s.asset_usage = usage)
        .load(path.to_owned())
}

pub(super) fn rgba(images: &Assets<Image>, h: &Handle<Image>) -> Option<Rgba> {
    let img = images.get(h)?;
    let data = img.data.clone()?;
    Rgba::from_raw(img.width(), img.height(), data).ok()
}

/// Ждёт файлы стратегической карты и [`GameData`], собирает текстуры и расставляет всё на карте.
#[allow(clippy::too_many_arguments)]
pub fn strat_loading(
    mut commands: Commands,
    pending: Option<ResMut<StratPending>>,
    assets: Res<AssetServer>,
    raw: Res<Assets<RawBytes>>,
    data: Option<Res<GameData>>,
    session: Option<ResMut<Session>>,
    cam: Res<MapCam>,
    mut images: ResMut<Assets<Image>>,
    mut layouts: ResMut<Assets<TextureAtlasLayout>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut ground_mats: ResMut<Assets<GroundMaterial>>,
    mut tree_mats: ResMut<Assets<TreesMaterial>>,
) {
    let Some(mut pending) = pending else { return };
    for (name, state) in pending
        .raw
        .iter()
        .map(|(n, h)| (n, assets.get_load_state(h)))
        .chain(
            pending
                .images
                .iter()
                .map(|(n, h)| (n, assets.get_load_state(h))),
        )
    {
        if let Some(LoadState::Failed(err)) = state {
            error!("стратегическая карта: не загрузился {name}: {err}");
            commands.remove_resource::<StratPending>();
            return;
        }
    }
    if pending.defs.is_none() {
        let Some(json) = pending
            .raw
            .iter()
            .find(|(n, _)| n.ends_with(".json"))
            .and_then(|(_, h)| raw.get(h))
        else {
            return;
        };
        match StratDefs::from_json(&json.0) {
            Ok(defs) => {
                let mut list: Vec<(String, bool)> = defs
                    .terrain
                    .values()
                    .map(|t| (t.file.clone(), true))
                    .collect();
                list.push((defs.objects_atlas.clone(), false));
                list.push((defs.towns_atlas.clone(), false));
                list.push((defs.zones_atlas.clone(), false));
                list.push((defs.clouds_atlas.clone(), false));
                list.extend(CPU_IMAGES.iter().map(|p| (p.to_string(), true)));
                pending.images = list
                    .into_iter()
                    .map(|(p, cpu)| {
                        let h = load_image(&assets, &p, cpu);
                        (p, h)
                    })
                    .collect();
                // атмосфера (Q26): пена прибоя и маска блика — сырые байты, линейная выборка
                for (p, address) in [
                    (ATMO_FOAM, ImageAddressMode::ClampToEdge),
                    (ATMO_SUNSHINE, ImageAddressMode::MirrorRepeat),
                ] {
                    let h = assets
                        .load_builder()
                        .with_settings(move |s: &mut ImageLoaderSettings| {
                            s.is_srgb = false;
                            s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                                address_mode_u: address,
                                address_mode_v: address,
                                mag_filter: ImageFilterMode::Linear,
                                min_filter: ImageFilterMode::Linear,
                                ..default()
                            });
                        })
                        .load(p.to_owned());
                    pending.images.push((p.to_owned(), h));
                }
                pending.defs = Some(defs);
            }
            Err(e) => {
                error!("{e}");
                commands.remove_resource::<StratPending>();
            }
        }
        return;
    }
    let (Some(data), Some(mut session)) = (data, session) else {
        return;
    };
    if pending.raw.iter().any(|(_, h)| raw.get(h).is_none())
        || pending.images.iter().any(|(_, h)| images.get(h).is_none())
    {
        return;
    }
    let started = bevy::platform::time::Instant::now();
    let files: Vec<&[u8]> = WORLD_FILES
        .iter()
        .map(|f| {
            let p = format!("maps/world/{f}.dt");
            let h = &pending.raw.iter().find(|(n, _)| *n == p).unwrap().1;
            raw.get(h).unwrap().0.as_slice()
        })
        .collect();
    let grids = match WorldGrids::from_files(std::array::from_fn(|i| files[i])) {
        Ok(g) => g,
        Err(e) => {
            error!("стратегическая карта: {e}");
            commands.remove_resource::<StratPending>();
            return;
        }
    };
    let defs = pending.defs.take().unwrap();
    let img = |path: &str| -> Option<Rgba> {
        let h = &pending.images.iter().find(|(n, _)| n == path)?.1;
        rgba(&images, h)
    };
    let handle = |path: &str| -> Handle<Image> {
        pending
            .images
            .iter()
            .find(|(n, _)| n == path)
            .map(|(_, h)| h.clone())
            .unwrap_or_default()
    };
    let built = (|| -> Result<_, String> {
        let (terrain, water, layer_of) = terrain_arrays(&defs, |p| img(p))?;
        let objects = img(&defs.objects_atlas).ok_or("нет атласа объектов")?;
        let tiles = tile_atlas(&defs, &objects);
        let (trees, origins) = tree_sheets(&defs, &objects)?;
        let ramps = ramps_from(&img("strat/colorization.png").ok_or("нет рамп")?);
        let army = (
            img("strat/army.png").ok_or("нет армии")?,
            img("strat/army_w.png").ok_or("нет армии (W)")?,
        );
        let flags = (
            img("strat/flags.png").ok_or("нет флагов")?,
            img("strat/flags_w.png").ok_or("нет флагов (W)")?,
        );
        Ok((
            terrain, water, layer_of, tiles, trees, origins, ramps, army, flags,
        ))
    })();
    let (terrain, water, layer_of, tiles, trees, origins, ramps, army_rgba, flags_rgba) =
        match built {
            Ok(b) => b,
            Err(e) => {
                error!("стратегическая карта: {e}");
                commands.remove_resource::<StratPending>();
                return;
            }
        };

    // --- текстуры в GPU
    let grid = |w: usize, data: Vec<u8>, format: TextureFormat| {
        let mut i = Image::new(
            Extent3d {
                width: w as u32,
                height: w as u32,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            data,
            format,
            RenderAssetUsages::RENDER_WORLD,
        );
        i.sampler = ImageSampler::nearest();
        i
    };
    let vgrid = images.add(grid(
        VERTS,
        vertex_texture(&grids, &layer_of),
        TextureFormat::Rg8Unorm,
    ));
    let cgrid = images.add(grid(CELLS, cell_texture(&grids), TextureFormat::Rgba8Unorm));
    let sgrid = images.add(grid(
        grids.shores.side,
        coarse_texture(&grids),
        TextureFormat::Rgba8Unorm,
    ));
    let terrain = images.add(array_image(terrain, ImageAddressMode::Repeat));
    let water = images.add(array_image(water, ImageAddressMode::Repeat));
    let tiles = images.add(array_image(tiles, ImageAddressMode::ClampToEdge));
    let sheets = images.add(array_image(trees, ImageAddressMode::ClampToEdge));
    let setup = data.world.period(session.period);
    let mut lut = Image::new(
        Extent3d {
            width: 256,
            height: 1,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        kingdom_lut(setup),
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::default(),
    );
    lut.sampler = ImageSampler::nearest();
    let lut = images.add(lut);
    let ground = ground_mats.add(GroundMaterial {
        vgrid,
        cgrid: cgrid.clone(),
        sgrid,
        terrain,
        water,
        tiles,
        lut: lut.clone(),
        params: GroundParams {
            a: Vec4::new(0.0, 0.0, 0.15, 1.0),
            b: Vec4::new(-1.0, -1.0, 0.0, 0.0),
            c: Vec4::new(1.0, 1.0, 1.0, 0.0),
            d: Vec4::new(0.0, 0.0, 1024.0, 768.0),
        },
        foam: handle(ATMO_FOAM),
        sunshine: handle(ATMO_SUNSHINE),
    });
    let mut o = [Vec4::ZERO; 6];
    for (k, v) in origins.iter().enumerate() {
        o[k] = Vec4::new(v[0], v[1], 0.0, 0.0);
    }
    let trees_mat = tree_mats.add(TreesMaterial {
        cgrid,
        sheets,
        params: TreeParams {
            a: Vec4::ZERO,
            origins: o,
        },
    });

    // --- корень, земля, деревья
    let root = commands
        .spawn((
            StratRoot,
            Transform::from_xyz(0.0, 0.0, Z_MAP),
            Visibility::Hidden,
        ))
        .id();
    let quad = meshes.add(Rectangle::new(STRAT_SIZE.x, STRAT_SIZE.y));
    commands.spawn((
        ChildOf(root),
        Mesh2d(quad.clone()),
        MeshMaterial2d(ground.clone()),
        Transform::from_xyz(0.0, 0.0, Z_GROUND),
    ));
    commands.spawn((
        ChildOf(root),
        Mesh2d(quad),
        MeshMaterial2d(trees_mat.clone()),
        Transform::from_xyz(0.0, 0.0, Z_TREES),
    ));

    // --- пятна и объекты (горы, озёра, водопады)
    let objects_img = handle(&defs.objects_atlas);
    for &[n, x, y, patch] in &defs.objects {
        let Some(s) = defs
            .object_names
            .get(n as usize)
            .and_then(|k| defs.sprites.get(k))
        else {
            continue;
        };
        let at = world_to_strat(Vec2::new(x as f32, y as f32));
        let z = if patch != 0 {
            Z_PATCH + depth(at) * 0.05
        } else {
            Z_OBJECT + depth(at) * Z_DEPTH
        };
        commands.spawn((
            ChildOf(root),
            atlas_sprite(&objects_img, s.rect),
            anchor(s.origin, s.rect),
            Transform::from_translation(strat_local(at).extend(z)),
        ));
    }

    // --- раскладки атласов флагов и армий (перекраска в цвета государств — `recolor_flags`, при старте
    // партии: индексы государств у каждой эпохи свои)
    let mut art = KingdomArt::default();
    let fl = &defs.flags;
    let flag_layout = layouts.add(TextureAtlasLayout::from_grid(
        UVec2::new(fl.castle.frame[0], fl.castle.frame[1]),
        1,
        fl.castle.frames,
        None,
        None,
    ));
    art.flag_layout = Some(flag_layout.clone());
    art.banner_layout = Some(layouts.add(TextureAtlasLayout::from_grid(
        UVec2::new(fl.army.frame[0], fl.army.frame[1]),
        1,
        fl.army.frames,
        None,
        None,
    )));
    let a = &defs.army;
    art.army_layout = Some(layouts.add(TextureAtlasLayout::from_grid(
        UVec2::new(a.frame[0], a.frame[1]),
        a.dirs,
        a.walk_rows + a.idle_rows,
        None,
        None,
    )));

    // --- облака вокруг стартового вида
    let clouds_img = handle(&defs.clouds_atlas);
    let player_cap = session
        .player
        .and_then(|i| setup.kingdoms[i].capital)
        .and_then(|c| data.world.province(c))
        .map(|p| world_to_strat(castle_world(p.castle_pt)))
        .unwrap_or(STRAT_SIZE / 2.0);
    for i in 0..CLOUDS {
        let kind = if i % 2 == 0 { "cloud1" } else { "cloud2" };
        let pos = player_cap
            + Vec2::new(
                (crate::view::strat::percent_hash(i as u32, 11) as f32 - 50.0) * 40.0,
                (crate::view::strat::percent_hash(i as u32, 12) as f32 - 50.0) * 30.0,
            );
        spawn_cloud(&mut commands, root, &defs, &clouds_img, kind, pos, i);
    }

    // --- камера стратегического вида: столица игрока, 1:1
    let mut strat = MapView::new(STRAT_SIZE);
    strat.min_zoom = MIN_ZOOM;
    strat.max_zoom = MAX_ZOOM;
    strat.zoom = DEFAULT_ZOOM;
    strat.center_on(player_cap);
    commands.insert_resource(ViewCams {
        polit: cam.0,
        strat,
        fresh_strat: true,
        polit_opened: None,
    });
    // оригинал стартует со стратегической карты
    session.political = false;

    info!(
        "стратегическая карта готова: мир {}×{} клеток, текстур земли {}, объектов {} ({} мс)",
        CELLS,
        CELLS,
        defs.terrain.len(),
        defs.objects.len(),
        started.elapsed().as_millis()
    );
    art.army_sheets = Some(army_rgba);
    art.flag_sheets = Some(flags_rgba);
    art.towns_img = handle(&defs.towns_atlas);
    art.zones_img = handle(&defs.zones_atlas);
    art.ramps = ramps;
    commands.insert_resource(art);
    commands.insert_resource(StratLayer {
        ground,
        trees: trees_mat,
        lut,
    });
    commands.insert_resource(StratWorld { grids, defs });
    commands.remove_resource::<StratPending>();
}

/// Перекраска флагов замков и знамён армий в цвета государств эпохи. Индексы государств у каждой эпохи
/// свои, поэтому при старте партии кэш фигур армий тоже сбрасывается.
pub fn recolor_flags(
    art: &mut KingdomArt,
    defs: &StratDefs,
    setup: &PeriodSetup,
    images: &mut Assets<Image>,
) {
    for h in art
        .castle_flags
        .drain()
        .chain(art.army_flags.drain())
        .chain(art.armies.drain())
        .map(|(_, h)| h)
    {
        images.remove(&h);
    }
    let Some((rgba, w)) = art.flag_sheets.as_ref() else {
        return;
    };
    let fl = &defs.flags;
    let castle_row = (
        fl.castle.y,
        fl.castle.frame[0],
        fl.castle.frame[1] * fl.castle.frames,
        fl.castle.count,
    );
    let army_row = (
        fl.army.y,
        fl.army.frame[0],
        fl.army.frame[1] * fl.army.frames,
        fl.army.count,
    );
    for (ki, k) in setup.kingdoms.iter().enumerate() {
        if k.provinces.is_empty() {
            continue;
        }
        let castle = kingdom_flag(rgba, w, castle_row, &art.ramps, k.color1, k.color2, k.ornament);
        let banner = kingdom_flag(rgba, w, army_row, &art.ramps, k.color1, k.color2, k.ornament);
        art.castle_flags
            .insert(ki, images.add(sprite_image(castle)));
        art.army_flags.insert(ki, images.add(sprite_image(banner)));
    }
}

/// Город провинции на стратегической карте: где подпись (страт-px) — для ряда фигурок населения.
pub struct TownSite {
    pub province: ProvinceId,
    pub title: Vec2,
    pub z: f32,
}

/// Вид объекта карты: из него собирают заново, когда партия его меняет.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TownLook {
    pub owner: Option<usize>,
    level: u8,
    culture: u8,
}

/// Замок, флаги, подпись и ряд населения провинции.
#[derive(Component, Clone, Copy, PartialEq)]
pub struct TownObj(pub ProvinceId, pub TownLook);

/// Спрайт зоны `StratDefs::zone_list[site]`.
#[derive(Component)]
pub struct ZoneObj {
    pub site: usize,
    look: ZoneLook,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct ZoneLook {
    level: u8,
    ruined: bool,
    culture: &'static str,
    kind: Option<ZoneKind>,
}

/// Откуда брать вид карты: партия или (без неё) заглушка по долям `devlevels.ini`.
#[derive(Clone, Copy)]
pub struct MapSource<'a> {
    pub data: &'a GameData,
    pub period: Period,
    pub world: Option<&'a SimWorld>,
    pub defs: &'a StratDefs,
}

impl MapSource<'_> {
    fn owner(&self, pid: ProvinceId) -> Option<usize> {
        match self.world {
            Some(w) => w.provinces.get(pid as usize - 1).and_then(|p| p.owner),
            None => self.data.world.period(self.period).owner_index(pid),
        }
    }

    fn religion(&self, pid: ProvinceId) -> &str {
        if let Some(p) = self.world.and_then(|w| w.province(pid)) {
            return p.faith.id();
        }
        let setup = self.data.world.period(self.period);
        self.data
            .world
            .province(pid)
            .and_then(|p| p.religion.as_deref())
            .or_else(|| self.owner(pid).map(|k| setup.kingdoms[k].religion.as_str()))
            .unwrap_or("catholic")
    }

    pub fn town_look(&self, pid: ProvinceId) -> TownLook {
        let dev = self.defs.devlevels.get(self.period.key());
        TownLook {
            owner: self.owner(pid),
            level: self
                .world
                .and_then(|w| w.provinces.get(pid as usize - 1))
                .map(|sp| sp.town.level.saturating_sub(1).min(11) as u8)
                .or_else(|| dev.map(|d| town_level(pid as u32, d)))
                .unwrap_or(0),
            culture: castle_culture(self.religion(pid), pid as u32),
        }
    }

    /// Вид зоны партии.
    fn zone_look(&self, site: usize, zone: Option<&Zone>) -> ZoneLook {
        let zone_kind = zone.map(|z| z.kind);
        let zone = zone.map(|z| (z.level, z.is_ruined()));
        let dev = self.defs.devlevels.get(self.period.key());
        let (level, ruined) = zone
            .map(|(l, r)| (l.saturating_sub(1).min(2), r))
            .or_else(|| dev.map(|d| (zone_level(site as u32, d), false)))
            .unwrap_or((0, false));
        ZoneLook {
            level,
            ruined,
            culture: zone_culture(self.religion(self.defs.zone_list[site].3)),
            kind: zone_kind,
        }
    }

    /// Ключ спрайта: у деревень 9 видов (6 мусульманских), у ферм 3 — по жребию партии.
    fn zone_art(&self, site: usize, look: &ZoneLook) -> String {
        let (name, n) = match look.kind {
            None => return self.defs.zone_list[site].0.clone(),
            Some(ZoneKind::Harbor) => ("harbor", 1),
            Some(ZoneKind::Monastery) => ("monastery", 1),
            Some(ZoneKind::Farm) => ("farm", 3),
            _ if look.culture == "arab" => ("village", 6),
            _ => ("village", 9),
        };
        let seed = self.world.map_or(0, |w| w.seed);
        let h = (seed ^ (site as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15))
            .wrapping_mul(0xBF58_476D_1CE4_E5B9);
        match (h >> 40) % n {
            0 => format!("{name}_zone"),
            v => format!("{name}_zone_{}", v + 1),
        }
    }
}

/// Зоны, города, флаги на башнях и подписи провинций эпохи — с уровнями из партии (Q4): город —
/// `Town::level` 1…12 → спрайт `castle_<культура>_<уровень−1>`, зона — `Zone::level` 1…3 → спрайт
/// уровня 0…2; зоны `zones.ini` сопоставляются с зонами ядра по провинции и типу в порядке файла.
/// Без мира (`None`) — прежняя заглушка Q3b по долям `devlevels.ini`. Всё помечено [`PeriodBound`].
pub fn spawn_period_objects(
    commands: &mut Commands,
    root: Entity,
    src: MapSource,
    art: &KingdomArt,
) -> Vec<TownSite> {
    // --- зоны: деревни, фермы, монастыри, гавани
    for (site, state) in zone_states(src).into_iter().enumerate() {
        spawn_zone(commands, root, src, art, site, src.zone_look(site, state));
    }
    // --- города, флаги на башнях, подписи
    src.data
        .world
        .provinces
        .iter()
        .filter_map(|p| spawn_town(commands, root, src, art, p.id))
        .collect()
}

/// Зона партии на каждом месте `zone_list`.
fn zone_states<'a>(src: MapSource<'a>) -> Vec<Option<&'a Zone>> {
    super::cursor::site_index(&src.defs.zone_list)
        .into_iter()
        .map(|(p, i)| src.world?.province(p)?.zones.get(i as usize))
        .collect()
}

fn spawn_zone(
    commands: &mut Commands,
    root: Entity,
    src: MapSource,
    art: &KingdomArt,
    site: usize,
    look: ZoneLook,
) {
    let z = &src.defs.zone_list[site];
    let id = src.zone_art(site, &look);
    let Some((_, s)) = src.defs.zone(look.culture, &id, look.level, look.ruined) else {
        return;
    };
    let at = world_to_strat(Vec2::new(z.1 as f32, z.2 as f32));
    commands.spawn((
        ChildOf(root),
        PeriodBound,
        ZoneObj { site, look },
        atlas_sprite(&art.zones_img, s.rect),
        anchor(s.origin, s.rect),
        Transform::from_translation(strat_local(at).extend(Z_OBJECT + depth(at) * Z_DEPTH)),
    ));
}

fn spawn_town(
    commands: &mut Commands,
    root: Entity,
    src: MapSource,
    art: &KingdomArt,
    pid: ProvinceId,
) -> Option<TownSite> {
    let p = src.data.world.province(pid)?;
    let look = src.town_look(pid);
    let obj = TownObj(pid, look);
    let at = world_to_strat(castle_world(p.castle_pt));
    let t = src.defs.town(look.culture, look.level)?;
    let z = Z_OBJECT + depth(at) * Z_DEPTH;
    commands.spawn((
        ChildOf(root),
        PeriodBound,
        obj,
        atlas_sprite(&art.towns_img, t.rect),
        anchor(t.origin, t.rect),
        Transform::from_translation(strat_local(at).extend(z)),
    ));
    if let Some(ki) = look.owner
        && let Some(img) = art.castle_flags.get(&ki)
        && let Some(layout) = art.flag_layout.clone()
    {
        let fl = &src.defs.flags;
        for (fi, f) in t.flags.iter().enumerate() {
            let fat = at + Vec2::new(f[0] as f32, f[1] as f32);
            commands.spawn((
                ChildOf(root),
                PeriodBound,
                obj,
                Sprite::from_atlas_image(
                    img.clone(),
                    TextureAtlas {
                        layout: layout.clone(),
                        index: 0,
                    },
                ),
                anchor(
                    fl.castle.origin,
                    [0, 0, fl.castle.frame[0], fl.castle.frame[1]],
                ),
                FrameAnim {
                    frames: fl.castle.frames as usize,
                    fps: FLAG_FPS,
                    phase: (p.id as f32 * 0.37 + fi as f32 * 0.21).fract(),
                },
                Transform::from_translation(strat_local(fat).extend(z + 0.0001)),
            ));
        }
    }
    let title = at + Vec2::new(t.title[0] as f32, t.title[1] as f32);
    commands.spawn((
        ChildOf(root),
        PeriodBound,
        obj,
        MapMarker {
            min_zoom: LABEL_MIN_ZOOM,
        },
        super::map_layers::Layer::Names,
        BitmapText::new(p.name.ru.clone(), "realm_name")
            .color(LABEL_COLOR)
            .shadow(LABEL_SHADOW)
            .align(Align::Center),
        Transform::from_translation(strat_local(title).extend(Z_LABEL)),
    ));
    Some(TownSite {
        province: p.id,
        title,
        z: Z_LABEL,
    })
}

/// Захваченный, выросший или сменивший веру город и выросшая или разорённая зона — новый вид на карте.
#[allow(clippy::too_many_arguments)]
pub fn sync_period_objects(
    mut commands: Commands,
    data: Option<Res<GameData>>,
    strat: Option<Res<StratWorld>>,
    world: Option<Res<super::sim::SimWorldRes>>,
    art: Option<Res<KingdomArt>>,
    root: Option<Single<Entity, With<StratRoot>>>,
    icons: Res<super::campaign::PopIcons>,
    towns: Query<(Entity, &TownObj)>,
    zones: Query<(Entity, &ZoneObj)>,
    time: Res<Time>,
    mut next: Local<f32>,
) {
    let (Some(data), Some(strat), Some(world), Some(art), Some(root)) =
        (data, strat, world, art, root)
    else {
        return;
    };
    if time.elapsed_secs() < *next || towns.is_empty() {
        return;
    }
    *next = time.elapsed_secs() + 0.5;
    let src = MapSource {
        data: &data,
        period: world.period,
        world: Some(&world.0),
        defs: &strat.defs,
    };
    let mut stale: Vec<ProvinceId> = Vec::new();
    for (e, t) in &towns {
        if src.town_look(t.0) != t.1 {
            commands.entity(e).despawn();
            if !stale.contains(&t.0) {
                stale.push(t.0);
            }
        }
    }
    for p in stale {
        if let Some(site) = spawn_town(&mut commands, *root, src, &art, p) {
            super::campaign::spawn_pop_row(&mut commands, *root, &site, src, &icons);
        }
    }
    let live = zone_states(src);
    for (e, z) in &zones {
        let look = src.zone_look(z.site, live[z.site]);
        if look != z.look {
            commands.entity(e).despawn();
            spawn_zone(&mut commands, *root, src, &art, z.site, look);
        }
    }
}

fn spawn_cloud(
    commands: &mut Commands,
    root: Entity,
    defs: &StratDefs,
    img: &Handle<Image>,
    kind: &str,
    pos: Vec2,
    seed: usize,
) {
    let speed = 0.8 + (seed % 5) as f32 * 0.1;
    let cloud = commands
        .spawn((
            ChildOf(root),
            Cloud {
                vel: WIND * speed,
                pos,
            },
            Transform::from_translation(strat_local(pos).extend(0.0)),
            Visibility::Inherited,
        ))
        .id();
    for (part, z) in [("shadow", Z_CLOUD_SHADOW), ("cloud", Z_CLOUD)] {
        let Some(c) = defs.clouds.get(&format!("{kind}_{part}")) else {
            continue;
        };
        let alpha = if part == "shadow" { 0.55 } else { 0.92 };
        let mut sprite = atlas_sprite(img, c.rect);
        sprite.color = Color::srgba(1.0, 1.0, 1.0, alpha);
        commands.spawn((
            ChildOf(cloud),
            CloudPart {
                shadow: part == "shadow",
                alpha,
            },
            sprite,
            anchor(c.origin, c.rect),
            // y экрана вниз, y Bevy вверх
            Transform::from_xyz(c.offset[0] as f32, -(c.offset[1] as f32), z),
        ));
    }
}

/// Спрайт из атласа по прямоугольнику `[x, y, w, h]`.
pub fn atlas_sprite(img: &Handle<Image>, r: [u32; 4]) -> Sprite {
    Sprite {
        image: img.clone(),
        rect: Some(Rect::new(
            r[0] as f32,
            r[1] as f32,
            (r[0] + r[2]) as f32,
            (r[1] + r[3]) as f32,
        )),
        ..default()
    }
}

/// Точка привязки `origin` (px картинки, y вниз) → якорь Bevy (−0.5…0.5, y вверх).
pub fn anchor(origin: [i32; 2], r: [u32; 4]) -> Anchor {
    Anchor(Vec2::new(
        origin[0] as f32 / r[2].max(1) as f32 - 0.5,
        0.5 - origin[1] as f32 / r[3].max(1) as f32,
    ))
}

/// Картинка спрайта (перекрашенный лист) в GPU.
pub fn sprite_image(r: Rgba) -> Image {
    Image::new(
        Extent3d {
            width: r.w,
            height: r.h,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        r.data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// Массив текстур с мипами (или одна текстура с мипами при `layers = 1`).
fn array_image(t: ArrayTex, address: ImageAddressMode) -> Image {
    let array = t.layers > 1;
    let mut img = Image::new_uninit(
        Extent3d {
            width: t.w,
            height: t.h,
            depth_or_array_layers: t.layers,
        },
        TextureDimension::D2,
        TextureFormat::Rgba8Unorm, // сырые sRGB-байты: шейдер считает в sRGB, как оригинал
        RenderAssetUsages::RENDER_WORLD,
    );
    img.texture_descriptor.mip_level_count = t.mips;
    img.data = Some(t.data);
    if array {
        img.texture_view_descriptor = Some(TextureViewDescriptor {
            dimension: Some(TextureViewDimension::D2Array),
            ..default()
        });
    }
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: address,
        address_mode_v: address,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    });
    img
}

// ---------------------------------------------------------------- переключение видов

/// F10 / кнопка `polit_map`: прячет один корень, показывает другой и меняет камеру,
/// сохраняя точку Европы в центре экрана.
pub fn sync_view(
    session: Option<Res<Session>>,
    cams: Option<ResMut<ViewCams>>,
    mut cam: ResMut<MapCam>,
    mut shown: Local<Option<bool>>,
    mut strat_root: Query<&mut Visibility, With<StratRoot>>,
) {
    let (Some(session), Some(mut cams)) = (session, cams) else {
        return;
    };
    let political = session.political;
    let prev = shown.unwrap_or(true); // до готовности стратегической карты показана политкарта
    if shown.is_some() && prev == political {
        return;
    }
    if prev != political {
        if political {
            cams.strat = cam.0;
            let mut v = cams.polit;
            v.center_on(strat_to_polit(cams.strat.focus(), POLITMAP_SIZE));
            cams.polit_opened = Some(v);
            cam.0 = v;
        } else {
            cams.polit = cam.0;
            let mut v = cams.strat;
            let untouched = cams.polit_opened.take() == Some(cam.0);
            if !cams.fresh_strat && !untouched {
                v.center_on(polit_to_strat(cams.polit.focus(), POLITMAP_SIZE));
            }
            cams.fresh_strat = false;
            cam.0 = v;
        }
    }
    for mut v in &mut strat_root {
        *v = if political {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
    *shown = Some(political);
}

/// Метка на карте (подпись города, ряд населения): живёт в координатах карты, размер на экране постоянный.
#[derive(Component)]
pub struct MapMarker {
    /// Показывать начиная с этого зума.
    pub min_zoom: f32,
}

/// Метки сохраняют экранный размер (обратный масштаб к зуму) и прячутся на мелком зуме и при
/// выключенном слое карты (`map_layers`: «Значки», «Названия»).
pub fn scale_markers(
    cam: Res<MapCam>,
    layers: Option<Res<super::map_layers::MapLayers>>,
    mut markers: Query<(
        &MapMarker,
        Option<&super::map_layers::Layer>,
        &mut Transform,
        &mut Visibility,
    )>,
    added: Query<(), Added<MapMarker>>,
) {
    let layers_moved = layers.as_ref().is_some_and(|l| l.is_changed());
    if !cam.is_changed() && added.is_empty() && !layers_moved {
        return;
    }
    let z = cam.0.zoom;
    for (m, layer, mut t, mut vis) in &mut markers {
        t.scale = Vec3::new(1.0 / z, 1.0 / z, 1.0);
        let shown = match (layer, layers.as_ref()) {
            (Some(l), Some(ls)) => ls.get(*l),
            _ => true,
        };
        *vis = if z >= m.min_zoom && shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

// ---------------------------------------------------------------- кадр

/// Параметры шейдеров: время (анимация воды — 10 кадров/с), мип по зуму, подсветка провинций, LUT владельцев.
#[allow(clippy::too_many_arguments)]
pub fn update_strat_layer(
    layer: Option<Res<StratLayer>>,
    data: Option<Res<GameData>>,
    session: Option<Res<Session>>,
    hovered: Res<Hovered>,
    cam: Res<MapCam>,
    fit: Res<ScreenFit>,
    time: Res<Time>,
    atmo: Option<Res<super::atmosphere::AtmoSettings>>,
    weather: Option<Res<super::atmosphere::WeatherNow>>,
    mut images: ResMut<Assets<Image>>,
    mut ground: ResMut<Assets<GroundMaterial>>,
    mut trees: ResMut<Assets<TreesMaterial>>,
) {
    let (Some(layer), Some(data), Some(session)) = (layer, data, session) else {
        return;
    };
    if session.political {
        return;
    }
    if session.is_changed()
        && !layer.is_added()
        && let Some(mut lut) = images.get_mut(&layer.lut)
    {
        lut.data = Some(kingdom_lut(data.world.period(session.period)));
    }
    let zoom = cam.0.zoom;
    let lod = mip_lod(zoom, fit.0.scale);
    let band = (2.2 / (12.5 * zoom)).clamp(0.05, 0.45);
    let code = |p: Option<u8>| p.map_or(-1.0, |v| v as f32);
    // время квантуется кадрами воды (20 в секунду): материал пересобирается не чаще
    let t = (time.elapsed_secs() * 20.0).floor() / 20.0;
    let params = GroundParams {
        a: Vec4::new(t, lod, band, 1.0),
        b: Vec4::new(
            code(hovered.0),
            code(session.selected),
            lod.min((TILE_MIPS - 1) as f32),
            0.0,
        ),
        c: {
            let a = atmo.as_deref().copied().unwrap_or_default();
            let flag = |on: bool| if on { 1.0 } else { 0.0 };
            let oc = weather.map_or(0.0, |w| w.overcast);
            Vec4::new(
                flag(a.sea_waves),
                flag(a.water_light),
                flag(a.water_anim),
                oc,
            )
        },
        d: {
            let (min, max) = cam.0.visible_rect();
            Vec4::new(min.x, min.y, max.x - min.x, max.y - min.y)
        },
    };
    if ground
        .get(&layer.ground)
        .is_some_and(|m| m.params != params)
        && let Some(mut m) = ground.get_mut(&layer.ground)
    {
        m.params = params;
    }
    let tree_lod = lod.min((strat_tex::TREE_MIPS - 1) as f32);
    if trees
        .get(&layer.trees)
        .is_some_and(|m| m.params.a.x != tree_lod)
        && let Some(mut m) = trees.get_mut(&layer.trees)
    {
        m.params.a.x = tree_lod;
    }
}

/// Кадры флагов.
pub fn animate_frames(time: Res<Time>, mut q: Query<(&FrameAnim, &mut Sprite)>) {
    let t = time.elapsed_secs();
    for (a, mut s) in &mut q {
        let i = ((t * a.fps + a.phase * a.frames as f32) as usize) % a.frames.max(1);
        if let Some(atlas) = s.texture_atlas.as_mut()
            && atlas.index != i
        {
            atlas.index = i;
        }
    }
}

/// Облака плывут по ветру; ушедшее далеко за край вида возвращается с наветренной стороны.
pub fn drift_clouds(
    time: Res<Time>,
    cam: Res<MapCam>,
    session: Option<Res<Session>>,
    mut q: Query<(&mut Cloud, &mut Transform)>,
) {
    if session.is_none_or(|s| s.political) {
        return;
    }
    let dt = time.delta_secs();
    let (min, max) = cam.0.visible_rect();
    let size = max - min;
    let margin = size * 0.5 + Vec2::splat(400.0);
    let (lo, hi) = (min - margin, max + margin);
    for (mut c, mut t) in &mut q {
        let v = c.vel;
        c.pos += v * dt;
        let span = hi - lo;
        // за пределами окрестности вида — перенос на другую сторону (по каждой оси)
        for axis in 0..2 {
            if c.pos[axis] > hi[axis] {
                c.pos[axis] -= span[axis];
            } else if c.pos[axis] < lo[axis] {
                c.pos[axis] += span[axis];
            }
        }
        t.translation = strat_local(c.pos).extend(0.0);
    }
}

#[cfg(test)]
mod tests {
    /// Шейдеры разбираются naga и переводятся в GLSL ES 3.00 (WebGL2) — как это сделает wgpu в браузере.
    fn compile(name: &str) {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("web/assets/shaders")
            .join(name);
        let src = std::fs::read_to_string(path).unwrap();
        let module = naga::front::wgsl::parse_str(&src)
            .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&src)));
        let info = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let mut out = String::new();
        let options = naga::back::glsl::Options {
            version: naga::back::glsl::Version::Embedded {
                version: 300,
                is_webgl: true,
            },
            ..Default::default()
        };
        let pipeline = naga::back::glsl::PipelineOptions {
            shader_stage: naga::ShaderStage::Fragment,
            entry_point: "fragment".into(),
            multiview: None,
        };
        let mut w = naga::back::glsl::Writer::new(
            &mut out,
            &module,
            &info,
            &options,
            &pipeline,
            naga::proc::BoundsCheckPolicies::default(),
        )
        .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        w.write().unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert!(out.contains("void main()"));
    }

    #[test]
    fn ground_shader_compiles_for_webgl2() {
        compile("strat_ground.wgsl");
    }

    #[test]
    fn trees_shader_compiles_for_webgl2() {
        compile("strat_trees.wgsl");
    }

    /// Земля поля боя (Q28, `battle_rt_view.rs`).
    #[test]
    fn battle_ground_shader_compiles_for_webgl2() {
        compile("battle_ground.wgsl");
    }
}
