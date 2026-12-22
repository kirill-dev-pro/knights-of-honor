//! Текстуры политической карты: нарисованный атлас и номера провинций; материал карты экрана выбора
//! державы (`start.rs`). Саму политическую карту рисует `polit_view.rs`.

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat,
};
use bevy::shader::ShaderRef;
use bevy::sprite_render::Material2d;

use super::load::Politmap;
use super::map::POLITMAP_SIZE;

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

/// Атлас Европы 1400×1400 (`base.bmp`): грузится с начала игры, экран загрузки его ждёт.
#[derive(Resource)]
pub struct PolitBase(pub Handle<Image>);

/// Номер провинции каждого пикселя (`realms.bmp`) — текстурой.
#[derive(Resource)]
pub struct PolitIds(pub Handle<Image>);

/// Точка замка провинции в пикселях политкарты.
pub fn castle_px(pm: &Politmap, castle_pt: [u32; 2]) -> Vec2 {
    let (x, y) = pm.map.grid_to_pixel(castle_pt[0], castle_pt[1]);
    Vec2::new(x as f32, y as f32)
}

pub fn load_base(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(PolitBase(assets.load("maps/politmap_base.png")));
}

pub fn build_ids(mut commands: Commands, pm: Res<Politmap>, mut images: ResMut<Assets<Image>>) {
    debug_assert_eq!(pm.map.width() as f32, POLITMAP_SIZE);
    let mut ids = Image::new(
        Extent3d {
            width: pm.map.width(),
            height: pm.map.height(),
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pm.map.ids().to_vec(),
        TextureFormat::R8Unorm,
        RenderAssetUsages::RENDER_WORLD, // один раз в GPU, на CPU не держим
    );
    ids.sampler = ImageSampler::nearest();
    commands.insert_resource(PolitIds(images.add(ids)));
}

#[cfg(test)]
mod tests {
    /// Шейдер разбирается naga и переводится в GLSL ES 3.00 (WebGL2) — как это сделает wgpu в браузере.
    #[test]
    fn politmap_shaders_compile_for_webgl2() {
        for name in ["politmap", "polit_tilt"] {
            check(name);
        }
    }

    fn check(name: &str) {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("web/assets/shaders/{name}.wgsl"));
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
