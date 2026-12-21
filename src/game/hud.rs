//! Рамка HUD 1024×768 (верхняя и нижняя каменные панели из `Defs/Screens/PlayWnd`), миникарта
//! с рамкой видимой области, строка состояния. HUD перекрывает карту и «съедает» мышь там, где непрозрачен.

use bevy::image::{ImageLoaderSettings, ImageSampler};
use bevy::prelude::*;
use bevy::sprite::{Anchor, Text2dShadow};

use super::load::{GameData, LoadingLabel, Session};
use super::map::{Hovered, MapCam};
use super::text::BitmapText;
use super::ui::UiPointer;
use crate::view::minimap::{MINIMAP_SIZE, minimap_to_map, viewport_frame};
use crate::view::{BASE_H, BASE_W, virtual_to_world};

/// Слои по z (камера 2D видит z в пределах ±1000).
pub const Z_MAP: f32 = 0.0;
pub const Z_HUD: f32 = 10.0;
pub const Z_HUD_TEXT: f32 = 20.0;

/// Окно миникарты в рамке: `square_minimap.in2` (775,603 254×165), чёрная область внутри —
/// 225×123 с (794,641); ровно размер `Maps/Europe/minimap/mini.bmp`.
pub const MINIMAP_POS: Vec2 = Vec2::new(794.0, 641.0);
/// Цвет подсказок и надписей HUD оригинала (`tt_color = 239,207,146`).
pub const HUD_GOLD: Color = Color::srgb(239.0 / 255.0, 207.0 / 255.0, 146.0 / 255.0);

#[derive(Resource)]
pub struct HudFrame(pub Handle<Image>);

/// Маска непрозрачных пикселей HUD на виртуальном экране: там мышь принадлежит интерфейсу.
#[derive(Resource)]
pub struct HudMask(Vec<bool>);

impl HudMask {
    pub fn covers(&self, v: Vec2) -> bool {
        let (x, y) = (v.x as usize, v.y as usize);
        v.x >= 0.0
            && v.y >= 0.0
            && x < BASE_W as usize
            && y < BASE_H as usize
            && self.0[y * BASE_W as usize + x]
    }
}

/// Строка состояния под верхней панелью: провинция под курсором или сводка.
#[derive(Component)]
pub struct InfoLine;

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
    for i in 0..4 {
        commands.spawn((
            MinimapFrame(i),
            Sprite::from_color(Color::srgb_u8(255, 222, 120), Vec2::ONE),
            Anchor::TOP_LEFT,
            Transform::from_translation(virtual_to_world(MINIMAP_POS).extend(Z_HUD + 2.0)),
        ));
    }

    // пока растровые шрифты не загрузились — шрифт Bevy (и для сообщения об ошибке)
    commands.spawn((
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
    commands.spawn((
        InfoLine,
        BitmapText::new("", "tooltips")
            .color(HUD_GOLD)
            .shadow(Color::BLACK),
        Transform::from_translation(virtual_to_world(Vec2::new(14.0, 96.0)).extend(Z_HUD_TEXT)),
    ));
    commands.spawn((
        HintLine(Timer::from_seconds(HINT_SECS, TimerMode::Once)),
        BitmapText::new(
            "ЛКМ — город или войско · ПКМ — поход · перетаскивание — сдвиг · колесо, +/− — масштаб · F1 — клавиши",
            "arial_10",
        )
        .color(HUD_GOLD)
        .shadow(Color::BLACK),
        Transform::from_translation(virtual_to_world(Vec2::new(14.0, 694.0)).extend(Z_HUD_TEXT)),
    ));
}

/// Подсказка по управлению внизу слева. Там у оригинала лента сообщений поверх карты; постоянная
/// строка налезала на подписи карты (хвост Q3), поэтому она видна только первые [`HINT_SECS`] с.
#[derive(Component)]
pub struct HintLine(Timer);

const HINT_SECS: f32 = 20.0;

pub fn hide_hint(time: Res<Time>, mut commands: Commands, mut q: Query<(Entity, &mut HintLine)>) {
    for (e, mut hint) in &mut q {
        if hint.0.tick(time.delta()).is_finished() {
            commands.entity(e).despawn();
        }
    }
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

/// Нажатие/протяжка левой кнопкой по миникарте — центр карты в эту точку.
pub fn minimap_input(
    pointer: Res<UiPointer>,
    buttons: Res<ButtonInput<MouseButton>>,
    scene: Option<Res<super::battle_view::Scene>>,
    mut held: Local<bool>,
    mut cam: ResMut<MapCam>,
) {
    // под боевой сценой миникарта — ромб вида (Q16)
    if scene.is_some_and(|s| s.battle.is_some()) {
        return;
    }
    let inside = pointer.cursor.and_then(|v| {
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
            .cursor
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

/// Строка состояния: провинция под курсором (RU, EN, владелец) или сводка эпохи.
pub fn update_info_line(
    hovered: Res<Hovered>,
    data: Option<Res<GameData>>,
    session: Option<Res<Session>>,
    mut q: Single<&mut BitmapText, With<InfoLine>>,
) {
    let (Some(data), Some(session)) = (data, session) else {
        return;
    };
    if !hovered.is_changed() && !session.is_changed() && !data.is_added() {
        return;
    }
    let w = &data.world;
    let setup = session.setup(w);
    let text = match hovered.0.and_then(|id| w.province(id)) {
        Some(p) => {
            let owner = setup
                .owner_of(p.id)
                .map(|k| {
                    let lord = k
                        .suzerain
                        .map(|s| format!(", вассал: {}", setup.kingdoms[s].name.ru))
                        .unwrap_or_default();
                    format!(" — {}{lord}", k.name.ru)
                })
                .unwrap_or_default();
            format!("{} ({}){owner}", p.name.ru, p.name.en)
        }
        None => match session.filter.pending_task().filter(|_| session.political) {
            Some(task) => format!(
                "Фильтр «{}»: раскраски пока нет — нужны данные {task}",
                data.ru(session.filter.title_key())
            ),
            None => format!(
                "Европа: {} провинций, {} государств · {}",
                w.provinces.len(),
                setup.landed().count(),
                setup.label.ru
            ),
        },
    };
    if q.text != text {
        q.text = text;
    }
}
