//! Слои стратегической карты — кнопки «Портреты», «Значки», «Названия» над миникартой
//! (`square_minimap.in2`, подсказки `ui_help;08WVInterface;view_morale` / `view_worldicons` /
//! `view_realmnames`). Сверено с оригиналом 1.05 в VM (сохранение «240», 2026-12-20):
//!
//! * **Названия** (по умолчанию вкл.) — подписи городов и провинций; выключение снимает и подпись
//!   «Аквитания», и портрет наместника рядом с ней. В ремейке — подписи городов стратегической карты.
//! * **Значки** (по умолчанию вкл.) — значки населения и производства: ряды фигурок над городами и
//!   значки промыслов. В ремейке — ряды населения (`campaign::PopRow`); значков промыслов на карте нет.
//! * **Портреты** (по умолчанию выкл.) — портреты полководцев и индикаторы боевого духа их армий.
//!   В ремейке — портрет маршала (`ui/court/portraits_normal.png`) и полоска морали над фигурой армии:
//!   в бою — средняя мораль бойцов армии (шкала `morale.in2` 0…10, цвета полоски — пороги `terrible` /
//!   `low` / `average`), вне боя — база 10 (ядро не меняет мораль на марше).
//!
//! Включённый слой держит кадр 1 листа `ui/hud/minimap_buttons.png` (в оригинале — тот же кадр, что и
//! при наведении; нажатый кадр 2 — только у «Политического обзора»). Выбор живёт до конца сеанса
//! (в оригинале хранится в настройках — не перенесено).

use bevy::image::{ImageLoaderSettings, ImageSampler};
use bevy::prelude::*;
use bevy::sprite::Anchor;

use super::army::Army;
use super::sim::SimWorldRes;
use crate::sim::SimWorld;
use crate::sim::army::ArmyId;
use crate::sim::battle::FState;

/// Мораль: шкала `morale.in2 [levels]` (0…10, база 10).
pub const MORALE_MAX: i64 = 10;
/// Портрет `portraits_normal.png` (50 × 63) над армией — в половину.
const PORTRAIT: Vec2 = Vec2::new(50.0, 63.0);
const PORTRAIT_SCALE: f32 = 0.5;
/// Высота значка над точкой фигуры армии, страт-px.
const BADGE_Y: f32 = 64.0;
const BAR: Vec2 = Vec2::new(26.0, 4.0);

/// Слой карты (кнопка над миникартой).
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layer {
    Portraits,
    Icons,
    Names,
}

/// Какие слои показаны.
#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug)]
pub struct MapLayers {
    pub portraits: bool,
    pub icons: bool,
    pub names: bool,
}

impl Default for MapLayers {
    /// Как у оригинала при запуске: названия и значки видны, портретов нет.
    fn default() -> Self {
        Self {
            portraits: false,
            icons: true,
            names: true,
        }
    }
}

impl MapLayers {
    pub fn get(&self, l: Layer) -> bool {
        match l {
            Layer::Portraits => self.portraits,
            Layer::Icons => self.icons,
            Layer::Names => self.names,
        }
    }

    pub fn toggle(&mut self, l: Layer) -> bool {
        let v = match l {
            Layer::Portraits => &mut self.portraits,
            Layer::Icons => &mut self.icons,
            Layer::Names => &mut self.names,
        };
        *v = !*v;
        *v
    }
}

/// Мораль армии для индикатора (0…[`MORALE_MAX`]): в бою — средняя мораль сражающихся бойцов армии,
/// вне боя (или без бойцов) — база.
pub fn army_morale(w: &SimWorld, id: ArmyId) -> i64 {
    let Some(bid) = w.armies.get(id).and_then(|a| a.in_battle()) else {
        return MORALE_MAX;
    };
    let Some(f) = w.combat.fights.get(&bid) else {
        return MORALE_MAX;
    };
    let m: Vec<i64> = f
        .fighters
        .iter()
        .filter(|x| x.src.army() == Some(id) && x.state == FState::Fighting)
        .map(|x| x.morale)
        .collect();
    if m.is_empty() {
        MORALE_MAX
    } else {
        (m.iter().sum::<i64>() / m.len() as i64).clamp(0, MORALE_MAX)
    }
}

/// Цвет полоски морали: красный ≤ 2, оранжевый ≤ 5, жёлтый ≤ 8, иначе зелёный (`morale.in2`).
pub fn morale_rgb(m: i64) -> [u8; 3] {
    match m {
        ..=2 => [200, 30, 20],
        3..=5 => [230, 130, 20],
        6..=8 => [230, 210, 40],
        _ => [60, 190, 40],
    }
}

/// Значок над армией: портрет маршала и полоска морали (слой «Портреты»).
#[derive(Component)]
pub struct ArmyBadge(ArmyId);

#[derive(Component)]
struct BadgePortrait;

#[derive(Component)]
struct MoraleFill;

/// У фигуры армии уже есть значок.
#[derive(Component)]
struct HasBadge;

#[derive(Resource)]
struct BadgeArt(Handle<Image>);

pub struct MapLayersPlugin;

impl Plugin for MapLayersPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MapLayers>()
            .add_systems(Startup, load_art)
            .add_systems(
                Update,
                (spawn_badges, update_badges)
                    .chain()
                    .after(super::army::sync_armies),
            );
    }
}

fn load_art(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(BadgeArt(
        assets
            .load_builder()
            .with_settings(|s: &mut ImageLoaderSettings| s.sampler = ImageSampler::nearest())
            .load("ui/court/portraits_normal.png"),
    ));
}

fn portrait_rect(i: u16) -> Rect {
    let i = i as f32;
    let (col, row) = (i % 32.0, (i / 32.0).floor());
    Rect::new(
        col * PORTRAIT.x,
        row * PORTRAIT.y,
        (col + 1.0) * PORTRAIT.x,
        (row + 1.0) * PORTRAIT.y,
    )
}

/// Значок каждой армии державы (не лагеря, не мятежники без маршала): дочерняя сущность фигуры.
fn spawn_badges(
    mut commands: Commands,
    art: Option<Res<BadgeArt>>,
    layers: Res<MapLayers>,
    world: Option<Res<SimWorldRes>>,
    figs: Query<(Entity, &Army), Without<HasBadge>>,
) {
    let (Some(art), Some(world)) = (art, world) else {
        return;
    };
    for (e, a) in &figs {
        if a.camp {
            continue;
        }
        let Some(sa) = world.0.armies.get(a.id) else {
            continue;
        };
        let portrait = sa
            .owner
            .zip(sa.marshal)
            .and_then(|(k, m)| world.0.kingdoms.get(k)?.court.get(m))
            .map(|kn| kn.portrait);
        commands.entity(e).insert(HasBadge);
        let badge = commands
            .spawn((
                ChildOf(e),
                ArmyBadge(a.id),
                Layer::Portraits,
                Transform::from_xyz(0.0, BADGE_Y, 0.01),
                if layers.portraits {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                },
            ))
            .id();
        let size = PORTRAIT * PORTRAIT_SCALE;
        // рамка и портрет (у мятежников без маршала — только рамка с полоской)
        commands.spawn((
            ChildOf(badge),
            Sprite::from_color(Color::srgb(0.12, 0.1, 0.06), size + 2.0),
            Anchor::BOTTOM_CENTER,
            Transform::from_xyz(0.0, BAR.y + 1.0, 0.0),
        ));
        if let Some(p) = portrait {
            commands.spawn((
                ChildOf(badge),
                BadgePortrait,
                Sprite {
                    image: art.0.clone(),
                    rect: Some(portrait_rect(p)),
                    custom_size: Some(size),
                    ..default()
                },
                Anchor::BOTTOM_CENTER,
                Transform::from_xyz(0.0, BAR.y + 2.0, 0.001),
            ));
        }
        commands.spawn((
            ChildOf(badge),
            Sprite::from_color(Color::BLACK, BAR + 2.0),
            Anchor::BOTTOM_LEFT,
            Transform::from_xyz(-BAR.x / 2.0 - 1.0, -1.0, 0.002),
        ));
        commands.spawn((
            ChildOf(badge),
            MoraleFill,
            Sprite::from_color(Color::srgb_u8(60, 190, 40), BAR),
            Anchor::BOTTOM_LEFT,
            Transform::from_xyz(-BAR.x / 2.0, 0.0, 0.003),
        ));
    }
}

/// Видимость значков по слою и полоска морали по ядру.
fn update_badges(
    layers: Res<MapLayers>,
    world: Option<Res<SimWorldRes>>,
    mut badges: Query<(&ArmyBadge, &Children, &mut Visibility)>,
    mut fills: Query<&mut Sprite, With<MoraleFill>>,
) {
    let Some(world) = world else { return };
    for (b, children, mut vis) in &mut badges {
        vis.set_if_neq(if layers.portraits {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if !layers.portraits {
            continue;
        }
        let m = army_morale(&world.0, b.0);
        let [r, g, bl] = morale_rgb(m);
        let w = BAR.x * m as f32 / MORALE_MAX as f32;
        for c in children.iter() {
            if let Ok(mut s) = fills.get_mut(c) {
                let size = Some(Vec2::new(w.max(1.0), BAR.y));
                if s.custom_size != size {
                    s.custom_size = size;
                }
                s.color = Color::srgb_u8(r, g, bl);
            }
        }
    }
}

/// Строка журнала для смоука: `koh.layers=portraits:0,icons:1,names:1`.
pub fn layers_log(l: &MapLayers) -> String {
    format!(
        "koh.layers=portraits:{},icons:{},names:{}",
        l.portraits as u8, l.icons as u8, l.names as u8
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layers_default_like_original_and_toggle() {
        let mut l = MapLayers::default();
        assert_eq!(
            (
                l.get(Layer::Portraits),
                l.get(Layer::Icons),
                l.get(Layer::Names)
            ),
            (false, true, true)
        );
        assert!(l.toggle(Layer::Portraits));
        assert!(!l.toggle(Layer::Names));
        assert_eq!(layers_log(&l), "koh.layers=portraits:1,icons:1,names:0");
    }

    #[test]
    fn morale_colors_follow_levels() {
        assert_eq!(morale_rgb(0), [200, 30, 20]);
        assert_eq!(morale_rgb(2), [200, 30, 20]);
        assert_eq!(morale_rgb(5), [230, 130, 20]);
        assert_eq!(morale_rgb(8), [230, 210, 40]);
        assert_eq!(morale_rgb(MORALE_MAX), [60, 190, 40]);
        assert_eq!(portrait_rect(33), Rect::new(50.0, 63.0, 100.0, 126.0));
    }
}
