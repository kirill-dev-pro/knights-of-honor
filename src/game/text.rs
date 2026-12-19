//! Растровый текст шрифтами `.bft` из RU 1.05: шрифт → атлас глифов (одна текстура),
//! строка → по спрайту на глиф. Цвет задаёт спрайт (атлас белый, альфа = покрытие),
//! тень — второй слой со сдвигом 1,1, как `BL_DRAWSHADOW` оригинала.
//!
//! [`BitmapText`] ставится на сущность, чья `Transform` — левый верхний угол текста в мире;
//! глифы — её дети (других детей у такой сущности быть не должно).

use std::collections::{BTreeMap, HashMap};

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::sprite::Anchor;

use crate::data::bft::BftFont;

/// Шрифты, которые лежат в `web/assets/fonts/` (ключ = имя файла без `.bft`).
pub const FONT_KEYS: [&str; 8] = [
    "old_eng_14",
    "old_eng_18",
    "mon_cor_14",
    "mon_cor_18",
    "tooltips",
    "arial_10",
    "polit_realm",
    "polit_highlight",
];

/// Логическое имя шрифта из `.in2` (`Fonts/fonts.in2`) → один из [`FONT_KEYS`].
/// Своих файлов у ремейка восемь; остальные логические имена сводятся к ближайшему по гарнитуре.
pub fn resolve_font(logical: &str) -> &'static str {
    let l = logical.to_ascii_lowercase();
    if let Some(k) = FONT_KEYS.iter().find(|k| **k == l) {
        return k;
    }
    let size: u32 = l
        .rsplit('_')
        .next()
        .and_then(|s| s.trim_end_matches(char::is_alphabetic).parse().ok())
        .unwrap_or(14);
    match l.as_str() {
        "msg_title" => "old_eng_18",
        "knights_kingdom" => "old_eng_14",
        "toolbar" | "notices" | "arial_10b" | "arial_10ab" => "tooltips",
        "msg_body" | "dipl_state" | "proposal" | "buildings" => "mon_cor_14",
        "window" | "msg_ktitle" | "msg_kname" => "arial_10",
        _ if l.starts_with("old_eng") => {
            if size >= 18 {
                "old_eng_18"
            } else {
                "old_eng_14"
            }
        }
        _ if l.starts_with("arial") || l.starts_with("myr") || l.starts_with("verdana") => {
            "arial_10"
        }
        _ if size >= 17 => "mon_cor_18",
        _ => "mon_cor_14",
    }
}

pub struct LoadedFont {
    pub font: BftFont,
    pub atlas: Handle<Image>,
    pub rects: BTreeMap<char, [u32; 4]>,
}

#[derive(Resource, Default)]
pub struct Fonts(pub HashMap<&'static str, LoadedFont>);

impl Fonts {
    /// Шрифт по логическому имени (см. [`resolve_font`]).
    pub fn get(&self, logical: &str) -> Option<&LoadedFont> {
        self.0.get(resolve_font(logical))
    }

    pub fn measure(&self, logical: &str, text: &str) -> f32 {
        self.get(logical).map_or(0.0, |f| f.font.measure(text))
    }

    pub fn height(&self, logical: &str) -> f32 {
        self.get(logical).map_or(12.0, |f| f.font.height as f32)
    }

    /// Разбор загруженных `.bft` и сборка атласов.
    pub fn build(
        raw: &[(&'static str, &[u8])],
        images: &mut Assets<Image>,
    ) -> Result<Self, String> {
        let mut out = HashMap::new();
        for &(key, bytes) in raw {
            let font = BftFont::parse(bytes).map_err(|e| format!("fonts/{key}.bft: {e}"))?;
            let a = font.build_atlas(512);
            let mut img = Image::new(
                Extent3d {
                    width: a.width,
                    height: a.height,
                    depth_or_array_layers: 1,
                },
                TextureDimension::D2,
                a.rgba,
                TextureFormat::Rgba8UnormSrgb,
                RenderAssetUsages::RENDER_WORLD,
            );
            img.sampler = ImageSampler::nearest();
            out.insert(
                key,
                LoadedFont {
                    font,
                    atlas: images.add(img),
                    rects: a.rects,
                },
            );
        }
        Ok(Self(out))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

/// Текст растровым шрифтом. Позиция сущности — левый верхний угол бокса.
#[derive(Component, Clone, Debug)]
#[require(Transform, Visibility)]
pub struct BitmapText {
    pub text: String,
    /// Логическое имя шрифта (`old_eng_14`, `msg_body`, `toolbar`…).
    pub font: String,
    pub color: Color,
    pub shadow: Option<Color>,
    pub align: Align,
    /// Ширина бокса: перенос по словам и выравнивание внутри. Без неё — одна строка от точки
    /// (для `Center`/`Right` точка — середина/правый край).
    pub width: Option<f32>,
    /// Межстрочный шаг; по умолчанию высота шрифта.
    pub line_height: Option<f32>,
}

impl BitmapText {
    pub fn new(text: impl Into<String>, font: &str) -> Self {
        Self {
            text: text.into(),
            font: font.to_owned(),
            color: Color::BLACK,
            shadow: None,
            align: Align::Left,
            width: None,
            line_height: None,
        }
    }
    pub fn color(mut self, c: Color) -> Self {
        self.color = c;
        self
    }
    pub fn shadow(mut self, c: Color) -> Self {
        self.shadow = Some(c);
        self
    }
    pub fn align(mut self, a: Align) -> Self {
        self.align = a;
        self
    }
    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }
    pub fn line_height(mut self, h: f32) -> Self {
        self.line_height = Some(h);
        self
    }
}

#[derive(Component)]
pub struct GlyphSprite;

/// Пересобирает глифы у изменившихся текстов (и у всех — когда шрифты только что загрузились).
pub fn layout_bitmap_text(
    mut commands: Commands,
    fonts: Option<Res<Fonts>>,
    texts: Query<(Entity, Ref<BitmapText>)>,
) {
    let Some(fonts) = fonts else { return };
    let all = fonts.is_added();
    for (e, t) in &texts {
        if !(all || t.is_changed()) {
            continue;
        }
        commands.entity(e).despawn_children();
        let Some(f) = fonts.get(&t.font) else {
            continue;
        };
        let lines = match t.width {
            Some(w) => f.font.wrap(&t.text, w),
            None => t.text.split('\n').map(str::to_owned).collect(),
        };
        let step = t.line_height.unwrap_or(f.font.height as f32);
        for (li, line) in lines.iter().enumerate() {
            let lw = f.font.measure(line);
            let x0 = match (t.align, t.width) {
                (Align::Left, _) => 0.0,
                (Align::Center, Some(w)) => ((w - lw) / 2.0).floor(),
                (Align::Right, Some(w)) => w - lw,
                (Align::Center, None) => (-lw / 2.0).floor(),
                (Align::Right, None) => -lw,
            };
            let y = (li as f32 * step).round();
            for (ch, gx) in f.font.layout(line) {
                let Some(r) = f.rects.get(&ch) else { continue };
                let rect = Rect::new(
                    r[0] as f32,
                    r[1] as f32,
                    (r[0] + r[2]) as f32,
                    (r[1] + r[3]) as f32,
                );
                let layers = t
                    .shadow
                    .map(|c| (c, 1.0, 0.0))
                    .into_iter()
                    .chain([(t.color, 0.0, 0.01)]);
                for (color, off, z) in layers {
                    commands.spawn((
                        ChildOf(e),
                        GlyphSprite,
                        Sprite {
                            image: f.atlas.clone(),
                            rect: Some(rect),
                            color,
                            ..default()
                        },
                        Anchor::TOP_LEFT,
                        Transform::from_xyz((x0 + gx).round() + off, -y - off, z),
                    ));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logical_fonts_resolve_to_shipped_files() {
        assert_eq!(resolve_font("old_eng_14"), "old_eng_14");
        assert_eq!(resolve_font("old_eng_22"), "old_eng_18");
        assert_eq!(resolve_font("knights_kingdom"), "old_eng_14");
        assert_eq!(resolve_font("toolbar"), "tooltips");
        assert_eq!(resolve_font("mon_cor_20"), "mon_cor_18");
        assert_eq!(resolve_font("mon_cor_13b"), "mon_cor_14");
        assert_eq!(resolve_font("msg_body"), "mon_cor_14");
        assert_eq!(resolve_font("arial_12"), "arial_10");
        assert_eq!(resolve_font("something_else"), "mon_cor_14");
    }
}
