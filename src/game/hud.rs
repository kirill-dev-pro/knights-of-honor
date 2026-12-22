//! Рама HUD (верхняя и нижняя каменные панели из `Defs/Screens/PlayWnd`), миникарта
//! с рамкой видимой области, строка состояния. HUD перекрывает карту и «съедает» мышь там, где непрозрачен.

use bevy::image::{ImageLoaderSettings, ImageSampler};
use bevy::prelude::*;
use bevy::sprite::{Anchor, Text2dShadow};

use super::load::LoadingLabel;
use super::map::MapCam;
use super::screen::{At, ScreenFit};
use super::ui::UiPointer;
use crate::view::minimap::{MINIMAP_SIZE, minimap_to_map, viewport_frame};
use crate::view::{Place, screen_to_world, virtual_to_world};

/// Слои по z (камера 2D видит z в пределах ±1000).
pub const Z_MAP: f32 = 0.0;
pub const Z_HUD: f32 = 10.0;
pub const Z_HUD_TEXT: f32 = 20.0;

/// Окно миникарты в рамке: `square_minimap.in2` (775,603 254×165), чёрная область внутри —
/// 225×123 с (794,641); ровно размер `Maps/Europe/minimap/mini.bmp`.
pub const MINIMAP_POS: Vec2 = Vec2::new(794.0, 641.0);
/// Цвет подсказок и надписей HUD оригинала (`tt_color = 239,207,146`).
pub const HUD_GOLD: Color = Color::srgb(239.0 / 255.0, 207.0 / 255.0, 146.0 / 255.0);

/// Верх нижних панелей рамы на доске 1024×768.
const BOTTOM_Y: f32 = 600.0;
/// Высота промежутков рамы: сверху (камень и доска; ниже — тень) и снизу.
const FILL_TOP: f32 = 46.0;
const FILL_BOTTOM: f32 = 59.0;
/// Края рамы: левая табличка, середина верха, правая табличка, панель кнопок, миникарта.
const PARTS: [(&str, Place, f32); 5] = [
    ("top_r", Place::TopRight, 0.0),
    ("top_l", Place::TopLeft, 0.0),
    ("top_c", Place::Top, 0.0),
    ("bottom", Place::BottomLeft, BOTTOM_Y),
    ("minimap", Place::BottomRight, BOTTOM_Y),
];

/// Картинки частей рамы — пока по ним не построена [`HudMask`].
#[derive(Resource)]
pub struct HudFrame(Vec<Handle<Image>>);

struct MaskPart {
    place: Place,
    y: f32,
    size: UVec2,
    solid: Vec<bool>,
}

/// Маска непрозрачных пикселей рамы: там мышь принадлежит интерфейсу.
#[derive(Resource)]
pub struct HudMask(Vec<MaskPart>);

impl HudMask {
    /// Чья часть рамы под точкой экрана: `Some(None)` — камень между частями.
    pub fn place_at(&self, v: Vec2, screen: Vec2) -> Option<Option<Place>> {
        let part = self.0.iter().rev().find(|m| {
            let p = v - m.place.origin(screen) - Vec2::new(0.0, m.y);
            p.x >= 0.0
                && p.y >= 0.0
                && p.x < m.size.x as f32
                && p.y < m.size.y as f32
                && m.solid[p.y as usize * m.size.x as usize + p.x as usize]
        });
        match part {
            Some(m) => Some(Some(m.place)),
            None if v.y < FILL_TOP || v.y >= screen.y - FILL_BOTTOM => Some(None),
            None => None,
        }
    }
}

/// Плитка камня между частями рамы: сверху или снизу, во всю ширину экрана под частями.
#[derive(Component)]
pub struct HudFill {
    bottom: bool,
}

/// Миникарта с рамой: в политическом виде на её месте кнопки фильтров.
#[derive(Component)]
pub struct MinimapPart;

pub fn hide_minimap(
    session: Option<Res<super::load::Session>>,
    mut parts: Query<&mut Visibility, With<MinimapPart>>,
) {
    let v = if session.is_some_and(|s| s.political) {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    };
    for mut p in &mut parts {
        p.set_if_neq(v);
    }
}

/// Рамка видимой области на миникарте (4 линии).
#[derive(Component)]
pub struct MinimapFrame(u8);

pub fn spawn_hud(mut commands: Commands, assets: Res<AssetServer>) {
    // HUD масштабируется только целым множителем — без сглаживания
    let nearest = |path: &'static str| -> Handle<Image> {
        assets
            .load_builder()
            .with_settings(|s: &mut ImageLoaderSettings| s.sampler = ImageSampler::nearest())
            .load(path)
    };
    let mut parts = Vec::new();
    for (i, (name, place, y)) in PARTS.into_iter().enumerate() {
        let image: Handle<Image> = assets
            .load_builder()
            .with_settings(|s: &mut ImageLoaderSettings| s.sampler = ImageSampler::nearest())
            .load(format!("ui/hud/{name}.png"));
        parts.push(image.clone());
        let mut part = commands.spawn((
            At(place),
            Sprite::from_image(image),
            Anchor::TOP_LEFT,
            Transform::from_translation(
                virtual_to_world(Vec2::new(0.0, y)).extend(Z_HUD + i as f32 * 0.02),
            ),
        ));
        if name == "minimap" {
            part.insert(MinimapPart);
        }
    }
    commands.insert_resource(HudFrame(parts));
    for (name, bottom) in [("ui/hud/fill_top.png", false), ("ui/hud/fill_bottom.png", true)] {
        commands.spawn((
            HudFill { bottom },
            Sprite {
                image: nearest(name),
                image_mode: SpriteImageMode::Tiled {
                    tile_x: true,
                    tile_y: false,
                    stretch_value: 1.0,
                },
                ..default()
            },
            if bottom {
                Anchor::BOTTOM_LEFT
            } else {
                Anchor::TOP_LEFT
            },
            Transform::from_xyz(0.0, 0.0, Z_HUD - 0.1),
        ));
    }
    commands.spawn((
        MinimapPart,
        At(Place::BottomRight),
        Sprite::from_image(nearest("maps/minimap_mini.png")),
        Anchor::TOP_LEFT,
        Transform::from_translation(virtual_to_world(MINIMAP_POS).extend(Z_HUD + 1.0)),
    ));
    for i in 0..4 {
        commands.spawn((
            MinimapFrame(i),
            MinimapPart,
            At(Place::BottomRight),
            Sprite::from_color(Color::srgb_u8(255, 222, 120), Vec2::ONE),
            Anchor::TOP_LEFT,
            Transform::from_translation(virtual_to_world(MINIMAP_POS).extend(Z_HUD + 2.0)),
        ));
    }

    // пока растровые шрифты не загрузились — шрифт Bevy (и для сообщения об ошибке)
    commands.spawn((
        At(Place::TopLeft),
        Text2d::new("Loading Europe..."),
        TextFont::from_font_size(16.0),
        TextColor(HUD_GOLD),
        Text2dShadow {
            offset: Vec2::new(1.0, -1.0),
            color: Color::BLACK,
        },
        Anchor::TOP_LEFT,
        Transform::from_translation(virtual_to_world(Vec2::new(14.0, 96.0)).extend(Z_HUD_TEXT)),
        LoadingLabel,
    ));
}

/// Когда картинки рамы загрузились — строим маску по их альфе.
pub fn build_hud_mask(
    mut commands: Commands,
    frame: Res<HudFrame>,
    images: Res<Assets<Image>>,
    mask: Option<Res<HudMask>>,
) {
    if mask.is_some() {
        return;
    }
    let mut parts = Vec::new();
    for (h, (_, place, y)) in frame.0.iter().zip(PARTS) {
        let Some(image) = images.get(h) else { return };
        let solid = image
            .data
            .as_deref()
            .map(|d| d.as_chunks::<4>().0.iter().map(|p| p[3] > 0).collect())
            .unwrap_or_default();
        parts.push(MaskPart {
            place,
            y,
            size: image.size(),
            solid,
        });
    }
    if parts
        .iter()
        .any(|p| p.solid.len() != (p.size.x * p.size.y) as usize)
    {
        warn!("рама HUD: картинки не RGBA");
        parts.clear();
    }
    commands.insert_resource(HudMask(parts));
}

/// Камень между частями рамы — во всю ширину экрана.
pub fn stretch_fill(
    fit: Res<ScreenFit>,
    mut fills: Query<(&HudFill, &mut Sprite, &mut Transform)>,
) {
    if !fit.is_changed() {
        return;
    }
    let s = fit.0.screen;
    for (f, mut sprite, mut t) in &mut fills {
        sprite.custom_size = Some(Vec2::new(s.x, if f.bottom { FILL_BOTTOM } else { 52.0 }));
        let y = if f.bottom { s.y } else { 0.0 };
        let p = screen_to_world(Vec2::new(0.0, y), s);
        t.translation.x = p.x;
        t.translation.y = p.y;
    }
}

/// Нажатие/протяжка левой кнопкой по миникарте — центр карты в эту точку.
pub fn minimap_input(
    pointer: Res<UiPointer>,
    buttons: Res<ButtonInput<MouseButton>>,
    scene: Option<Res<super::battle_view::Scene>>,
    session: Option<Res<super::load::Session>>,
    mut held: Local<bool>,
    mut cam: ResMut<MapCam>,
) {
    // под боевой сценой миникарта — ромб вида (Q16)
    if scene.is_some_and(|s| s.battle.is_some()) || session.is_some_and(|s| s.political) {
        return;
    }
    let inside = pointer.at(Place::BottomRight).and_then(|v| {
        let m = v - MINIMAP_POS;
        (m.x >= 0.0 && m.y >= 0.0 && m.x < MINIMAP_SIZE.x && m.y < MINIMAP_SIZE.y).then_some(m)
    });
    if buttons.just_pressed(MouseButton::Left) {
        *held = inside.is_some();
    }
    // нажатие и отпускание могут прийти в одном кадре (быстрый щелчок при низкой частоте кадров):
    // переход по самому нажатию, потом — пока кнопка держится
    if *held
        && let Some(m) = pointer
            .raw(Place::BottomRight)
            .map(|v| (v - MINIMAP_POS).clamp(Vec2::ZERO, MINIMAP_SIZE))
    {
        let map_size = cam.0.map_size;
        cam.0.center_on(minimap_to_map(m, map_size));
    }
    if !buttons.pressed(MouseButton::Left) {
        *held = false;
    }
}

/// Рамка видимой области на миникарте: 4 линии толщиной 1 px.
pub fn update_minimap_frame(
    cam: Res<MapCam>,
    mut q: Query<(&MinimapFrame, &mut Sprite, &mut Transform)>,
) {
    if !cam.is_changed() {
        return;
    }
    let r = viewport_frame(&cam.0);
    let (a, size) = (
        (MINIMAP_POS + r.min).round(),
        (r.size().round()).max(Vec2::ONE),
    );
    for (side, mut sprite, mut t) in &mut q {
        let (pos, sz) = match side.0 {
            0 => (a, Vec2::new(size.x, 1.0)),
            1 => (a + Vec2::new(0.0, size.y - 1.0), Vec2::new(size.x, 1.0)),
            2 => (a, Vec2::new(1.0, size.y)),
            _ => (a + Vec2::new(size.x - 1.0, 0.0), Vec2::new(1.0, size.y)),
        };
        sprite.custom_size = Some(sz);
        t.translation = virtual_to_world(pos).extend(Z_HUD + 2.0);
    }
}

