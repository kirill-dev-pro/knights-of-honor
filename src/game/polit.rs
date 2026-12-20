//! Политический слой карты: шейдер по id-текстуре (`realms.bmp`) + LUT владельцев,
//! гербы на точках замков и подписи. Раскраска меняется переписыванием LUT 256×4 (4 КБ),
//! текстуры 1400×1400 загружаются в GPU один раз.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageLoaderSettings, ImageSampler};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat,
};
use bevy::shader::ShaderRef;
use bevy::sprite::Anchor;
use bevy::sprite_render::{Material2d, MeshMaterial2d};

use super::campaign::PeriodBound;
use super::load::{GameData, PolitFilter, Politmap, Session};
use super::map::{Hovered, MapCam, MapRoot, POLITMAP_SIZE};
use super::text::BitmapText;
use crate::data::politmap::ProvinceId;
use crate::view::polit_lut::{self, Highlight, LUT_ROWS, LUT_W};

/// Материал политкарты (`web/assets/shaders/politmap.wgsl`).
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct PolitMaterial {
    #[texture(0)]
    #[sampler(1)]
    pub base: Handle<Image>,
    #[texture(2)]
    #[sampler(3)]
    pub ids: Handle<Image>,
    #[texture(4)]
    #[sampler(5)]
    pub lut: Handle<Image>,
    #[uniform(6)]
    pub params: PolitParams,
}

#[derive(ShaderType, Clone, Copy, Debug, Default, PartialEq)]
pub struct PolitParams {
    /// x: раскраска по владельцам, y: туман, z: штриховка вассалов, w: время.
    pub flags: Vec4,
    /// xy: размер карты в текселях, z: зум, w: 1 — карта экрана выбора державы (Q4, `start.rs`).
    pub view: Vec4,
}

impl Material2d for PolitMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/politmap.wgsl".into()
    }
}

#[derive(Resource)]
pub struct PolitLayer {
    pub material: Handle<PolitMaterial>,
    pub lut: Handle<Image>,
}

/// Метка на карте (герб, подпись): живёт в координатах карты, размер на экране постоянный.
#[derive(Component)]
pub struct MapMarker {
    /// Показывать начиная с этого зума.
    pub min_zoom: f32,
}

/// Подпись провинции под курсором (`polit_highlight`).
#[derive(Component)]
pub struct HoverName;

/// Пиксель политкарты (y вниз) → локальные координаты `MapRoot` (центр, y вверх).
pub fn map_local(p: Vec2) -> Vec2 {
    Vec2::new(p.x - POLITMAP_SIZE / 2.0, POLITMAP_SIZE / 2.0 - p.y)
}

/// Точка замка провинции в пикселях политкарты.
pub fn castle_px(pm: &Politmap, castle_pt: [u32; 2]) -> Vec2 {
    let (x, y) = pm.map.grid_to_pixel(castle_pt[0], castle_pt[1]);
    Vec2::new(x as f32, y as f32)
}

/// Создаёт меш с материалом поверх подложки, когда данные загружены.
pub fn spawn_polit_layer(
    mut commands: Commands,
    pm: Res<Politmap>,
    root: Single<(Entity, &Sprite), With<MapRoot>>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<PolitMaterial>>,
) {
    let (root, sprite) = *root;
    let (w, h) = (pm.map.width(), pm.map.height());
    let mut ids = Image::new(
        Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pm.map.ids().to_vec(),
        TextureFormat::R8Unorm,
        RenderAssetUsages::RENDER_WORLD, // один раз в GPU, на CPU не держим
    );
    ids.sampler = ImageSampler::nearest();
    let mut lut = Image::new_fill(
        Extent3d {
            width: LUT_W as u32,
            height: LUT_ROWS as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[0, 0, 0, 0],
        TextureFormat::Rgba8Unorm, // сырые байты: шейдер сам знает, что это sRGB
        RenderAssetUsages::default(),
    );
    lut.sampler = ImageSampler::nearest();
    let lut = images.add(lut);
    let material = materials.add(PolitMaterial {
        base: sprite.image.clone(),
        ids: images.add(ids),
        lut: lut.clone(),
        params: PolitParams {
            flags: Vec4::new(1.0, 0.0, 1.0, 0.0),
            view: Vec4::new(w as f32, h as f32, 1.0, 0.0),
        },
    });
    commands.spawn((
        ChildOf(root),
        Mesh2d(meshes.add(Rectangle::new(POLITMAP_SIZE, POLITMAP_SIZE))),
        MeshMaterial2d(material.clone()),
        Transform::from_xyz(0.0, 0.0, 0.1),
    ));
    commands.insert_resource(PolitLayer { material, lut });
}

/// Переписывает LUT при смене наведения, выбора, игрока, тумана; параметры шейдера — при смене зума и флагов.
#[allow(clippy::too_many_arguments)]
pub fn update_polit_layer(
    layer: Option<Res<PolitLayer>>,
    data: Option<Res<GameData>>,
    pm: Option<Res<Politmap>>,
    session: Option<Res<Session>>,
    hovered: Res<Hovered>,
    cam: Res<MapCam>,
    world: Option<Res<super::sim::SimWorldRes>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<PolitMaterial>>,
    mut authority: Local<u64>,
) {
    let (Some(layer), Some(data), Some(pm), Some(session)) = (layer, data, pm, session) else {
        return;
    };
    let fresh = layer.is_added();
    // фильтры Q11 красят по живым отношениям — пересчёт и при каждом шаге мира
    let dipl = matches!(session.filter, PolitFilter::Relation | PolitFilter::Stance);
    // Q12: религиозный вид красится по живой вере — тоже на каждом шаге мира
    let live = dipl || session.filter == PolitFilter::Religion;
    let world_moved = live && world.as_ref().is_some_and(|w| w.is_changed());
    // Q17: взятые города (живой владелец) и «взятие власти» (фиолетовый) — в обычном виде
    let auth = match world.as_ref() {
        Some(w) if !live && w.is_changed() => super::siege_ui::authority_sig(w),
        _ => *authority,
    };
    let auth_moved = auth != *authority;
    *authority = auth;
    if fresh || hovered.is_changed() || session.is_changed() || world_moved || auth_moved {
        let setup = data.world.period(session.period);
        let visible = session
            .player
            .filter(|_| session.fog)
            .map(|p| polit_lut::fog_visibility(setup, p, &pm.adjacency));
        let mut bytes = polit_lut::build(
            setup,
            Highlight {
                hovered: hovered.0,
                selected: session.selected,
                player: session.player,
            },
            visible.as_deref(),
        );
        if session.filter == PolitFilter::Religion {
            match world.as_ref() {
                // Q12: живая вера — состояние державы (отлучение, автокефалия) и вера жителей
                Some(w) => super::religion::recolor_lut(&mut bytes, w),
                None => polit_lut::recolor_religion(&mut bytes, setup, |id| {
                    data.world
                        .province(id as ProvinceId)
                        .and_then(|p| p.religion.clone())
                }),
            }
        }
        if let (true, Some(w)) = (dipl, world.as_ref()) {
            super::diplomacy::recolor_lut(&mut bytes, w, session.filter);
        }
        if let (false, Some(w)) = (live, world.as_ref()) {
            super::siege_ui::recolor_authority(
                &mut bytes,
                w,
                &|k| setup.kingdoms.get(k).map(|x| x.polit_color),
                &|id| setup.owner.get(id).copied().flatten(),
            );
        }
        if let Some(mut img) = images.get_mut(&layer.lut) {
            img.data = Some(bytes);
        }
    }
    if fresh || hovered.is_changed() || session.is_changed() || cam.is_changed() {
        let params = PolitParams {
            flags: Vec4::new(
                session.political as u8 as f32,
                session.fog as u8 as f32,
                1.0,
                0.0,
            ),
            view: Vec4::new(
                pm.map.width() as f32,
                pm.map.height() as f32,
                cam.0.zoom,
                0.0,
            ),
        };
        // get_mut помечает материал изменённым: bind group пересобирается вместе с новой LUT
        if let Some(mut m) = materials.get_mut(&layer.material) {
            m.params = params;
        }
    }
}

/// Гербы государств на столицах (и у всех замков при приближении), подписи государств и провинций —
/// для эпохи партии; ставит `campaign` при старте (метка [`PeriodBound`]: при смене партии снимаются).
pub fn spawn_period_markers(
    commands: &mut Commands,
    data: &GameData,
    pm: &Politmap,
    period: crate::data::world::Period,
    assets: &AssetServer,
    root: Entity,
) {
    let atlas_img: Handle<Image> = assets
        .load_builder()
        .with_settings(|s: &mut ImageLoaderSettings| s.sampler = ImageSampler::nearest())
        .load("ui/shields_small.png");
    let w = &data.world;
    let grid = w.shield_atlas.small;
    let setup = w.period(period);
    let cell = Vec2::new(grid.cell[0] as f32, grid.cell[1] as f32);
    for p in &w.provinces {
        let Some(ki) = setup.owner_index(p.id) else {
            continue;
        };
        let k = &setup.kingdoms[ki];
        let capital = k.capital == Some(p.id);
        let at = map_local(castle_px(pm, p.castle_pt));
        let (col, row) = (k.shield as u32 % grid.cols, k.shield as u32 / grid.cols);
        let rect = Rect::new(
            col as f32 * cell.x,
            row as f32 * cell.y,
            (col + 1) as f32 * cell.x,
            (row + 1) as f32 * cell.y,
        );
        commands.spawn((
            ChildOf(root),
            PeriodBound,
            MapMarker {
                min_zoom: if capital { 0.0 } else { 1.6 },
            },
            Sprite {
                image: atlas_img.clone(),
                rect: Some(rect),
                ..default()
            },
            Anchor::BOTTOM_CENTER,
            Transform::from_translation(at.extend(1.0)),
        ));
        // подпись: государство — у столицы, провинция — у замка при приближении
        let (text, font, min_zoom, dy) = if capital {
            (k.name.ru.clone(), "mon_cor_14", 0.0, 2.0)
        } else {
            (p.name.ru.clone(), "polit_realm", 1.2, 2.0)
        };
        commands.spawn((
            ChildOf(root),
            PeriodBound,
            MapMarker { min_zoom },
            BitmapText::new(text, font)
                .color(Color::BLACK)
                .shadow(Color::srgba(1.0, 0.95, 0.8, 0.45))
                .align(super::text::Align::Center),
            Transform::from_translation((at - Vec2::new(0.0, dy)).extend(1.5)),
        ));
    }
}

/// Подпись провинции под курсором (одна на всё время).
pub fn spawn_hover_name(mut commands: Commands, root: Single<Entity, With<MapRoot>>) {
    commands.spawn((
        ChildOf(*root),
        HoverName,
        // жирный 6-px шрифт: тень заливает просветы букв, поэтому без неё
        BitmapText::new("", "polit_highlight")
            .color(Color::srgb_u8(20, 14, 6))
            .align(super::text::Align::Center),
        Transform::from_xyz(0.0, 0.0, 2.0),
        Visibility::Hidden,
    ));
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

/// Имя провинции под курсором у её замка.
pub fn update_hover_name(
    hovered: Res<Hovered>,
    cam: Res<MapCam>,
    data: Option<Res<GameData>>,
    pm: Option<Res<Politmap>>,
    mut q: Query<(&mut BitmapText, &mut Transform, &mut Visibility), With<HoverName>>,
) {
    let (Some(data), Some(pm)) = (data, pm) else {
        return;
    };
    if !hovered.is_changed() && !cam.is_changed() {
        return;
    }
    for (mut text, mut t, mut vis) in &mut q {
        match hovered.0.and_then(|id| data.world.province(id)) {
            Some(p) => {
                let at = map_local(castle_px(&pm, p.castle_pt));
                let z = cam.0.zoom;
                t.translation = (at + Vec2::new(0.0, 36.0 / z)).extend(2.0);
                t.scale = Vec3::new(1.0 / z, 1.0 / z, 1.0);
                if text.text != p.name.ru {
                    text.text = p.name.ru.clone();
                }
                *vis = Visibility::Inherited;
            }
            None => *vis = Visibility::Hidden,
        }
    }
}

#[cfg(test)]
mod tests {
    /// Шейдер разбирается naga и переводится в GLSL ES 3.00 (WebGL2) — как это сделает wgpu в браузере.
    #[test]
    fn politmap_shader_compiles_for_webgl2() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("web/assets/shaders/politmap.wgsl");
        let src = std::fs::read_to_string(path).unwrap();
        let module = naga::front::wgsl::parse_str(&src)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&src)));
        let info = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{e:?}"));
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
        .unwrap_or_else(|e| panic!("{e:?}"));
        w.write().unwrap_or_else(|e| panic!("{e:?}"));
        assert!(out.contains("void main()"));
    }
}
