//! Рамка HUD 1024×768 (верхняя и нижняя каменные панели из `Defs/Screens/PlayWnd`), миникарта,
//! подписи. Кнопки пока не работают (M1+); HUD перекрывает карту и «съедает» мышь там, где непрозрачен.

use bevy::image::{ImageLoaderSettings, ImageSampler};
use bevy::prelude::*;
use bevy::sprite::{Anchor, Text2dShadow};

use crate::view::{BASE_H, BASE_W, virtual_to_world};

/// Слои по z (камера 2D видит z в пределах ±1000).
pub const Z_MAP: f32 = 0.0;
pub const Z_HUD: f32 = 10.0;
pub const Z_HUD_TEXT: f32 = 20.0;

/// Окно миникарты в рамке: `square_minimap.in2` (775,603 254×165), чёрная область внутри —
/// 225×123 с (794,641); ровно размер `Maps/Europe/minimap/mini.bmp`.
pub const MINIMAP_POS: Vec2 = Vec2::new(794.0, 641.0);

#[derive(Resource)]
pub struct HudFrame(pub Handle<Image>);

/// Маска непрозрачных пикселей HUD на виртуальном экране: там мышь принадлежит интерфейсу.
#[derive(Resource)]
pub struct HudMask(Vec<bool>);

impl HudMask {
    pub fn covers(&self, v: Vec2) -> bool {
        let (x, y) = (v.x as usize, v.y as usize);
        x < BASE_W as usize && y < BASE_H as usize && self.0[y * BASE_W as usize + x]
    }
}

/// Строка состояния под курсором (провинция).
#[derive(Component)]
pub struct HoverLabel;

pub fn spawn_hud(mut commands: Commands, assets: Res<AssetServer>) {
    // HUD масштабируется только целым множителем — без сглаживания
    let nearest = |path: &'static str| -> Handle<Image> {
        assets
            .load_builder()
            .with_settings(|s: &mut ImageLoaderSettings| s.sampler = ImageSampler::nearest())
            .load(path)
    };
    let frame = nearest("ui/hud_frame.png");
    commands.insert_resource(HudFrame(frame.clone()));
    commands.spawn((
        Sprite::from_image(frame),
        Anchor::TOP_LEFT,
        Transform::from_translation(virtual_to_world(Vec2::ZERO).extend(Z_HUD)),
    ));
    commands.spawn((
        Sprite::from_image(nearest("maps/minimap_mini.png")),
        Anchor::TOP_LEFT,
        Transform::from_translation(virtual_to_world(MINIMAP_POS).extend(Z_HUD + 1.0)),
    ));

    let text_color = TextColor(Color::srgb_u8(0xef, 0xcf, 0x92)); // цвет подсказок оригинала
    let shadow = Text2dShadow {
        offset: Vec2::new(1.0, -1.0),
        color: Color::BLACK,
    };
    commands.spawn((
        Text2d::new("Loading Europe..."),
        TextFont::from_font_size(16.0),
        text_color,
        shadow,
        Anchor::TOP_LEFT,
        Transform::from_translation(virtual_to_world(Vec2::new(14.0, 96.0)).extend(Z_HUD_TEXT)),
        HoverLabel,
    ));
    commands.spawn((
        Text2d::new("drag: pan   wheel / +/-: zoom   arrows: scroll"),
        TextFont::from_font_size(12.0),
        text_color,
        shadow,
        Anchor::BOTTOM_LEFT,
        Transform::from_translation(virtual_to_world(Vec2::new(14.0, 700.0)).extend(Z_HUD_TEXT)),
    ));
}

/// Когда картинка рамки загрузилась — строим маску по её альфе.
pub fn build_hud_mask(
    mut commands: Commands,
    frame: Res<HudFrame>,
    images: Res<Assets<Image>>,
    mask: Option<Res<HudMask>>,
) {
    if mask.is_some() {
        return;
    }
    let Some(image) = images.get(&frame.0) else {
        return;
    };
    let (w, h) = (BASE_W as usize, BASE_H as usize);
    let mut covered = vec![false; w * h];
    match image.data.as_deref() {
        Some(rgba) if image.width() as usize == w && image.height() as usize == h => {
            for (i, c) in covered.iter_mut().enumerate() {
                *c = rgba[i * 4 + 3] > 0;
            }
        }
        _ => {
            // на случай другого формата: грубо — верхняя и нижняя полосы
            warn!("HUD: нет RGBA-данных 1024×768, маска по прямоугольникам");
            for y in (0..46).chain(712..h) {
                covered[y * w..(y + 1) * w].fill(true);
            }
        }
    }
    commands.insert_resource(HudMask(covered));
}
