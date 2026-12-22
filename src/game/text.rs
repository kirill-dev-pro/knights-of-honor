//! Растровый текст шрифтами `.bft` из RU 1.05: шрифт → атлас глифов (одна текстура),
//! строка → по спрайту на глиф. Цвет задаёт спрайт (атлас белый, альфа = покрытие),
//! тень — второй слой со сдвигом 1,1, как `BL_DRAWSHADOW` оригинала.
//!
//! [`BitmapText`] ставится на сущность, чья `Transform` — левый верхний угол текста в мире;
//! глифы — её дети (других детей у такой сущности быть не должно).

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::sprite::Anchor;

use crate::data::bft::BftFont;

/// Шрифты набора `web/assets/fonts/fonts.dat` (`web/prepare_assets.py`, `FONTS`).
pub const FONT_KEYS: [&str; 35] = [
    "arial_6", "arial_6b", "arial_8", "arial_8b", "arial_8i", "arial_10", "arial_10b", "arial_10i",
    "arial_12", "verdana_8", "verdana_10b", "mon_cor_10", "mon_cor_12", "mon_cor_13", "mon_cor_13b",
    "mon_cor_14", "mon_cor_14b", "mon_cor_16", "mon_cor_17", "mon_cor_18", "mon_cor_18b",
    "mon_cor_20", "mon_cor_24", "old_eng_12", "old_eng_14", "old_eng_16", "old_eng_18", "old_eng_20",
    "old_eng_22", "morpheus_16", "morpheus_20", "merced_14", "gill_10", "cel_gara_11", "cel_gara_14",
];

/// Логическое имя шрифта `.in2` → шрифт набора: таблица `Fonts/fonts.in2` RUS 1.05.
pub fn resolve_font(logical: &str) -> &'static str {
    let l = logical.to_ascii_lowercase();
    if let Some(k) = FONT_KEYS.iter().find(|k| **k == l) {
        return k;
    }
    match l.as_str() {
        "window" | "vbt_font1" => "verdana_8",
        "vbt_font2" | "view_strings" => "verdana_10b",
        "tooltips" | "toolbar" | "arial_10ab" | "arial_10abi" | "zone_name" => "arial_10b",
        "arial_10a" | "tut_desc" | "myr_10" => "arial_10",
        "roll_descr" => "arial_10i",
        "myr_12" | "myr_13" | "myr_14" => "arial_12",
        "arial_8ai" | "notices_i" => "arial_8i",
        "notices" => "arial_8b",
        "msg_ktitle" | "knights_title" | "army_noble_name" => "arial_8",
        "polit_realm" => "arial_6",
        "polit_highlight" => "arial_6b",
        "mon_cor_8" | "mon_cor_8b" | "castle_small" => "mon_cor_10",
        "rebels" | "spy_1" | "dipl_pers" | "inscribed" | "missionary_1" => "mon_cor_12",
        "dipl_title" | "adv_13" | "tax_13" => "mon_cor_13",
        "adv_13b" => "mon_cor_13b",
        "proposalb" => "mon_cor_14b",
        "happy_1" | "dipl_name" => "mon_cor_16",
        "dipl_state" => "mon_cor_20",
        "msg_title" => "old_eng_22",
        "knights_kingdom" => "old_eng_14",
        "happy_2" => "gill_10",
        "realm_name" => "morpheus_16",
        "loadsavedlg" | "rndmapdlg" | "editwnd" | "playwnd" | "custommapwnd" | "loginwnd"
        | "prefswnd" => "morpheus_20",
        "msg_options" | "msg_optionsrel" | "msg_kname" | "dipl_14" | "dipl_20" => "merced_14",
        "mainwnd" => "cel_gara_11",
        // proposal, msg_body, dipl_btns, zone_1, spy_2, missionary_2, knights_listbox — Corsiva 14
        _ => "mon_cor_14",
    }
}

/// Разобрать `fonts.dat`: серые пиксели — байты набора (число, имена, смещения, файлы `.bft`).
pub fn unpack_fonts(png: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    use bevy::image::{CompressedImageFormats, ImageType};
    let img = Image::from_buffer(
        png,
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        false,
        ImageSampler::nearest(),
        RenderAssetUsages::MAIN_WORLD,
    )
    .map_err(|e| format!("fonts.dat: {e}"))?;
    // Bevy разворачивает серое в RGBA — берём по байту на пиксель
    let step = {
        let s = img.texture_descriptor.size;
        let n = img.data.as_ref().map_or(0, Vec::len);
        (n / (s.width * s.height) as usize).max(1)
    };
    let raw: Vec<u8> = img
        .data
        .ok_or("fonts.dat: пусто")?
        .into_iter()
        .step_by(step)
        .collect();
    let u = |o: usize| -> Option<usize> {
        Some(u32::from_le_bytes(raw.get(o..o + 4)?.try_into().ok()?) as usize)
    };
    (0..u(0).unwrap_or(0))
        .map(|i| {
            let o = 4 + i * 32;
            let name = raw.get(o..o + 24)?;
            let (at, len) = (u(o + 24)?, u(o + 28)?);
            let name = String::from_utf8_lossy(name).trim_end_matches('\0').to_owned();
            Some((name, raw.get(at..at + len)?.to_vec()))
        })
        .collect::<Option<_>>()
        .ok_or_else(|| "fonts.dat обрезан".into())
}

pub struct LoadedFont {
    pub font: BftFont,
    /// Атлас для тёмного текста и для светлого (см. [`gamma_alpha`]).
    pub atlas_dark: Handle<Image>,
    pub atlas_light: Handle<Image>,
    pub rects: BTreeMap<char, [u32; 4]>,
    /// Атласы собираются при первой надписи этим шрифтом (тёмный, светлый).
    built: [AtomicBool; 2],
}

impl LoadedFont {
    /// Атлас под цвет надписи: тёмный текст — с утолщённым покрытием, светлый — с утончённым.
    pub fn atlas_for(&self, color: Color, images: &mut Assets<Image>) -> Handle<Image> {
        let c = color.to_srgba();
        let lum = 0.299 * c.red + 0.587 * c.green + 0.114 * c.blue;
        let dark = lum < 0.5;
        let h = if dark {
            &self.atlas_dark
        } else {
            &self.atlas_light
        };
        if !self.built[dark as usize].swap(true, Ordering::Relaxed) {
            let a = self.font.build_atlas(512);
            let mut rgba = a.rgba;
            for px in rgba.as_chunks_mut::<4>().0 {
                px[3] = gamma_alpha(px[3], dark);
            }
            let mut img = Image::new(
                Extent3d {
                    width: a.width,
                    height: a.height,
                    depth_or_array_layers: 1,
                },
                TextureDimension::D2,
                rgba,
                TextureFormat::Rgba8UnormSrgb,
                RenderAssetUsages::RENDER_WORLD,
            );
            img.sampler = ImageSampler::nearest();
            let _ = images.insert(h, img);
        }
        h.clone()
    }
}

/// Покрытие глифа под смешивание Bevy. Оригинал смешивает в гамма-пространстве (sRGB-байты), Bevy —
/// в линейном (цель sRGB), и тонкие сглаженные штрихи чёрного текста там бледнеют: заголовок Mistral
/// на металлической плашке выходил серым (хвост Q3 «бледные заголовки»). При гамме 2.2 смешивание
/// в линейном пространстве даёт тот же результат, что и в гамма-пространстве, для чёрного текста при
/// α' = 1 − (1 − α)^2.2 и для белого при α' = α^2.2 — на любом фоне; цветной текст — по яркости.
pub fn gamma_alpha(a: u8, dark: bool) -> u8 {
    let a = a as f32 / 255.0;
    let v = if dark {
        1.0 - (1.0 - a).powf(2.2)
    } else {
        a.powf(2.2)
    };
    (v * 255.0).round() as u8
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

    /// Разбор набора `fonts.dat`.
    pub fn build(png: &[u8], images: &Assets<Image>) -> Result<Self, String> {
        let mut out = HashMap::new();
        for (name, bytes) in unpack_fonts(png)? {
            let Some(key) = FONT_KEYS.iter().copied().find(|k| *k == name) else {
                continue;
            };
            let font = BftFont::parse(&bytes).map_err(|e| format!("шрифт {key}: {e}"))?;
            out.insert(
                key,
                LoadedFont {
                    rects: font.atlas_rects(512),
                    font,
                    atlas_dark: images.reserve_handle(),
                    atlas_light: images.reserve_handle(),
                    built: Default::default(),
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
    mut images: ResMut<Assets<Image>>,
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
                            image: f.atlas_for(color, &mut images),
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
    fn gamma_alpha_matches_srgb_blending() {
        // чёрный текст α = 0,5 на сером 150: в гамма-пространстве — 75; в линейном с α' — столько же
        let lin = |v: f32| (v / 255.0).powf(2.2);
        let a = gamma_alpha(128, true) as f32 / 255.0;
        let got = (lin(150.0) * (1.0 - a)).powf(1.0 / 2.2) * 255.0;
        assert!((got - 150.0 * (1.0 - 128.0 / 255.0)).abs() < 1.5, "{got}");
        assert_eq!((gamma_alpha(0, true), gamma_alpha(255, true)), (0, 255));
        assert_eq!((gamma_alpha(0, false), gamma_alpha(255, false)), (0, 255));
        assert!(gamma_alpha(128, false) < 128 && gamma_alpha(128, true) > 128);
    }

    #[test]
    fn logical_fonts_resolve_to_shipped_files() {
        for (logical, key) in [
            ("old_eng_14", "old_eng_14"),
            ("msg_title", "old_eng_22"),
            ("toolbar", "arial_10b"),
            ("roll_descr", "arial_10i"),
            ("castle_small", "mon_cor_10"),
            ("rebels", "mon_cor_12"),
            ("dipl_title", "mon_cor_13"),
            ("msg_body", "mon_cor_14"),
            ("something_else", "mon_cor_14"),
        ] {
            assert_eq!(resolve_font(logical), key, "{logical}");
        }
    }
}
