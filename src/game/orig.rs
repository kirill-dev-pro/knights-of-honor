//! Набор для панелей оригинала: картинки `ui/orig/**` и строки `data/orig_texts.json`
//! (`web/prepare_orig_assets.py`), холст панели [`Canvas`] с кадрами кнопок N/R/S/D и общая подсказка
//! 1.05 — плашка `TileWnd/tooltip.rle` шириной 431 с x = 297.
//!
//! Панель каждый кадр собирает список команд, [`Surface::show`] пересоздаёт только изменившиеся.

use std::collections::HashMap;
use std::sync::Mutex;

use bevy::asset::LoadState;
use bevy::image::{ImageLoaderSettings, ImageSampler};
use bevy::prelude::*;
use bevy::sprite::{Anchor, BorderRect, SliceScaleMode, SpriteImageMode, TextureSlicer};

use super::assets::RawBytes;
use super::load::GameData;
use super::screen::At;
use super::text::{Align, BitmapText, Fonts, layout_bitmap_text};
use super::ui::{UiPointer, UiWindow, WinKind, Z_TOOLTIP};
use crate::data::screens::IRect;
use crate::view::{Place, virtual_to_world};

/// Шаг глубины между командами холста.
const DZ: f32 = 0.004;
const TIP_X: f32 = 297.0;
const TIP_W: f32 = 431.0;
/// Низ подсказок нижних панелей и верх подсказок верхней панели.
const TIP_BOTTOM: f32 = 598.0;
const TIP_TOP: f32 = 182.0;

pub const WHITE: Color = Color::WHITE;
pub const BLACK: Color = Color::BLACK;

pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::srgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}

// ---------------------------------------------------------------------------------------------
// картинки и строки
// ---------------------------------------------------------------------------------------------

/// Картинки `ui/orig/<имя>.png`: грузятся при первом обращении.
#[derive(Resource)]
pub struct OrigArt {
    assets: AssetServer,
    cache: Mutex<HashMap<String, Handle<Image>>>,
}

impl OrigArt {
    /// `castle/back` → `ui/orig/castle/back.png`; имя с `ui/` — путь от корня ассетов.
    pub fn get(&self, name: &str) -> Handle<Image> {
        let Ok(mut cache) = self.cache.lock() else {
            return Handle::default();
        };
        if let Some(h) = cache.get(name) {
            return h.clone();
        }
        let path = if name.starts_with("ui/") {
            format!("{name}.png")
        } else {
            format!("ui/orig/{name}.png")
        };
        let h: Handle<Image> = self
            .assets
            .load_builder()
            .with_settings(|s: &mut ImageLoaderSettings| s.sampler = ImageSampler::nearest())
            .load(path);
        cache.insert(name.to_owned(), h.clone());
        h
    }

    /// Картинка, собранная на месте (перекраска в цвет державы), — под своим именем.
    pub fn put(&self, name: String, image: Handle<Image>) {
        if let Ok(mut cache) = self.cache.lock() {
            cache.insert(name, image);
        }
    }
}

/// Строки оригинала: «таблица;ключ» → варианты.
#[derive(Resource, Default)]
pub struct OrigTexts(HashMap<String, Vec<String>>);

impl OrigTexts {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        serde_json::from_slice(bytes)
            .map(Self)
            .map_err(|e| format!("orig_texts.json: {e}"))
    }

    pub fn all(&self, key: &str) -> &[String] {
        self.0.get(key).map_or(&[], Vec::as_slice)
    }

    /// Вариант строки по числу (`seed` берётся по модулю).
    pub fn pick(&self, key: &str, seed: usize) -> Option<&str> {
        let v = self.all(key);
        (!v.is_empty()).then(|| v[seed % v.len()].as_str())
    }

    pub fn one(&self, key: &str) -> String {
        self.pick(key, 0).unwrap_or_default().to_owned()
    }

    /// Подсказка `ui_help;<key>` с описанием `<key>_d`.
    pub fn tip(&self, key: &str) -> Tip {
        Tip::new(
            self.one(&format!("ui_help;{key}")),
            self.one(&format!("ui_help;{key}_d")),
        )
    }
}

/// Подставить теги `<ИМЯ:падеж>`, выбрать вариант `{a|b}` по `seed`, снять разметку `%1…%` и `&`.
pub fn expand(text: &str, seed: usize, tag: impl Fn(&str, &str) -> Option<String>) -> String {
    let mut s = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find('{') {
        s.push_str(&rest[..i]);
        let Some(j) = rest[i..].find('}') else { break };
        let opts: Vec<&str> = rest[i + 1..i + j].split('|').collect();
        s.push_str(opts[seed % opts.len()].trim());
        rest = &rest[i + j + 1..];
    }
    s.push_str(rest);
    let mut out = String::with_capacity(s.len());
    let mut rest = s.as_str();
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        let Some(j) = rest[i..].find('>') else {
            out.push_str(&rest[i..]);
            rest = "";
            break;
        };
        let t = &rest[i + 1..i + j];
        let (name, case) = t.split_once(':').unwrap_or((t, ""));
        match tag(name.trim(), case.trim()) {
            Some(v) => out.push_str(&v),
            None => out.push_str(&rest[i..=i + j]),
        }
        rest = &rest[i + j + 1..];
    }
    out.push_str(rest);
    plain(&out)
}

/// Снять разметку строк оригинала: `%1текст%`, `&` горячей клавиши.
pub fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    let mut open = false;
    while let Some(c) = it.next() {
        match c {
            '&' => {}
            '%' if it.peek().is_some_and(char::is_ascii_digit) && !open => {
                it.next();
                open = true;
            }
            '%' if open => open = false,
            _ => out.push(c),
        }
    }
    out
}

pub fn upper_first(s: &str) -> String {
    let mut it = s.chars();
    it.next()
        .map(|c| c.to_uppercase().chain(it).collect())
        .unwrap_or_default()
}

#[derive(Resource)]
struct TextsPending(Handle<RawBytes>);

// ---------------------------------------------------------------------------------------------
// подсказка
// ---------------------------------------------------------------------------------------------

/// Подсказка: заголовок, строки (плохие — красным), значок 45×48 слева.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Tip {
    pub title: String,
    pub lines: Vec<(String, bool)>,
    /// Картинка и её кадр.
    pub icon: Option<(String, IRect)>,
    /// Под верхней панелью, а не над нижней.
    pub top: bool,
}

impl Tip {
    pub fn new(title: impl Into<String>, body: impl Into<String>) -> Self {
        let body = body.into();
        Self {
            title: title.into(),
            lines: if body.is_empty() {
                vec![]
            } else {
                vec![(body, false)]
            },
            ..default()
        }
    }

    pub fn line(mut self, s: impl Into<String>, bad: bool) -> Self {
        self.lines.push((s.into(), bad));
        self
    }

    pub fn at_top(mut self) -> Self {
        self.top = true;
        self
    }

    /// Подставить теги во все строки.
    pub fn fill(mut self, tag: impl Fn(&str, &str) -> Option<String>) -> Self {
        self.title = expand(&self.title, 0, &tag);
        for (l, _) in &mut self.lines {
            *l = expand(l, 0, &tag);
        }
        self
    }

    pub fn is_empty(&self) -> bool {
        self.title.is_empty() && self.lines.is_empty()
    }
}

/// Подсказка этого кадра: панели кладут свою, рисует [`show_tip`].
#[derive(Resource, Default)]
pub struct TipOut(pub Option<Tip>);

#[derive(Component)]
struct TipRoot;

// ---------------------------------------------------------------------------------------------
// холст
// ---------------------------------------------------------------------------------------------

#[derive(Clone, PartialEq, Debug)]
enum Cmd {
    Image {
        img: Handle<Image>,
        src: Option<IRect>,
        at: (i32, i32),
        size: Option<(i32, i32)>,
        color: Color,
        /// Плашка из девяти частей: ширина края.
        slice: Option<u8>,
    },
    Fill {
        r: IRect,
        color: Color,
    },
    Text {
        s: String,
        font: String,
        color: Color,
        shadow: Option<Color>,
        at: (i32, i32),
        align: Align,
        width: Option<f32>,
    },
}

/// Активная область панели (координаты экрана).
#[derive(Clone, Debug)]
pub struct Hit<A> {
    pub rect: IRect,
    pub act: Option<A>,
}

/// Корень панели и то, что на нём сейчас нарисовано.
#[derive(Component, Default)]
pub struct Surface {
    shown: Vec<(Cmd, Entity)>,
}

impl Surface {
    fn show(&mut self, commands: &mut Commands, root: Entity, cmds: Vec<Cmd>) {
        for (i, cmd) in cmds.iter().enumerate() {
            if self.shown.get(i).is_some_and(|(c, _)| c == cmd) {
                continue;
            }
            let e = spawn_cmd(commands, root, cmd, i);
            if let Some(old) = self.shown.get_mut(i) {
                commands.entity(old.1).despawn();
                *old = (cmd.clone(), e);
            } else {
                self.shown.push((cmd.clone(), e));
            }
        }
        for (_, e) in self.shown.drain(cmds.len()..) {
            commands.entity(e).despawn();
        }
    }
}

fn spawn_cmd(commands: &mut Commands, root: Entity, cmd: &Cmd, i: usize) -> Entity {
    let z = i as f32 * DZ;
    match cmd {
        Cmd::Image {
            img,
            src,
            at,
            size,
            color,
            slice,
        } => commands
            .spawn((
                ChildOf(root),
                Sprite {
                    image: img.clone(),
                    rect: src.map(|r| {
                        Rect::new(
                            r.x as f32,
                            r.y as f32,
                            (r.x + r.w) as f32,
                            (r.y + r.h) as f32,
                        )
                    }),
                    custom_size: size.map(|(w, h)| Vec2::new(w as f32, h as f32)),
                    color: *color,
                    image_mode: if let Some(b) = *slice {
                        SpriteImageMode::Sliced(TextureSlicer {
                            border: BorderRect::all(b as f32),
                            center_scale_mode: SliceScaleMode::Tile { stretch_value: 1.0 },
                            sides_scale_mode: SliceScaleMode::Tile { stretch_value: 1.0 },
                            max_corner_scale: 1.0,
                        })
                    } else {
                        SpriteImageMode::Auto
                    },
                    ..default()
                },
                Anchor::TOP_LEFT,
                Transform::from_xyz(at.0 as f32, -at.1 as f32, z),
            ))
            .id(),
        Cmd::Fill { r, color } => commands
            .spawn((
                ChildOf(root),
                Sprite::from_color(*color, Vec2::new(r.w as f32, r.h as f32)),
                Anchor::TOP_LEFT,
                Transform::from_xyz(r.x as f32, -r.y as f32, z),
            ))
            .id(),
        Cmd::Text {
            s,
            font,
            color,
            shadow,
            at,
            align,
            width,
        } => {
            let mut t = BitmapText::new(s.clone(), font).color(*color).align(*align);
            t.shadow = *shadow;
            t.width = *width;
            commands
                .spawn((
                    ChildOf(root),
                    t,
                    Transform::from_xyz(at.0 as f32, -at.1 as f32, z),
                ))
                .id()
        }
    }
}

/// Холст кадра: команды рисования и активные области; координаты — от начала окна.
pub struct Canvas<'a, A> {
    pub art: &'a OrigArt,
    pub fonts: &'a Fonts,
    /// Начало окна на экране.
    pub origin: (i32, i32),
    /// Курсор над этой панелью (экран) и зажата ли левая кнопка.
    pub cursor: Option<Vec2>,
    pub down: bool,
    cmds: Vec<Cmd>,
    pub hits: Vec<Hit<A>>,
    pub tip: Option<Tip>,
}

impl<'a, A> Canvas<'a, A> {
    pub fn new(
        art: &'a OrigArt,
        fonts: &'a Fonts,
        origin: (i32, i32),
        cursor: Option<Vec2>,
        down: bool,
    ) -> Self {
        Self {
            art,
            fonts,
            origin,
            cursor,
            down,
            cmds: Vec::new(),
            hits: Vec::new(),
            tip: None,
        }
    }

    pub fn finish(self, commands: &mut Commands, root: Entity, s: &mut Surface) -> Vec<Hit<A>> {
        s.show(commands, root, self.cmds);
        self.hits
    }

    pub fn hover(&self, r: IRect) -> bool {
        let r = r.offset(self.origin.0, self.origin.1);
        self.cursor.is_some_and(|v| r.contains(v.x, v.y))
    }

    pub fn image(&mut self, name: &str, x: i32, y: i32) {
        self.image_ex(name, None, x, y, None, WHITE);
    }

    /// Часть картинки (`src` — в её пикселях).
    pub fn part(&mut self, name: &str, src: IRect, x: i32, y: i32) {
        self.image_ex(name, Some(src), x, y, None, WHITE);
    }

    pub fn image_ex(
        &mut self,
        name: &str,
        src: Option<IRect>,
        x: i32,
        y: i32,
        size: Option<(i32, i32)>,
        color: Color,
    ) {
        let img = self.art.get(name);
        self.cmds.push(Cmd::Image {
            img,
            src,
            at: (x, y),
            size,
            color,
            slice: None,
        });
    }

    /// Плашка из картинки 30×30 с краями по 10 px.
    pub fn slice(&mut self, name: &str, r: IRect) {
        self.nine(name, r, 10);
    }

    /// Плашка из девяти частей с краями `border`.
    pub fn nine(&mut self, name: &str, r: IRect, border: u8) {
        let img = self.art.get(name);
        self.cmds.push(Cmd::Image {
            img,
            src: None,
            at: (r.x, r.y),
            size: Some((r.w, r.h)),
            color: WHITE,
            slice: Some(border),
        });
    }

    pub fn fill(&mut self, r: IRect, color: Color) {
        if r.w > 0 && r.h > 0 {
            self.cmds.push(Cmd::Fill { r, color });
        }
    }

    /// Надпись от точки; `width` — перенос и бокс выравнивания.
    #[allow(clippy::too_many_arguments)]
    pub fn text(
        &mut self,
        s: impl Into<String>,
        font: &str,
        color: Color,
        shadow: Option<Color>,
        x: i32,
        y: i32,
        align: Align,
        width: Option<i32>,
    ) {
        self.cmds.push(Cmd::Text {
            s: s.into(),
            font: font.to_owned(),
            color,
            shadow,
            at: (x, y),
            align,
            width: width.map(|w| w as f32),
        });
    }

    /// Подпись контрола: по центру прямоугольника (`textoffset = -1,-1`).
    pub fn label(
        &mut self,
        s: impl Into<String>,
        font: &str,
        color: Color,
        shadow: Option<Color>,
        r: IRect,
    ) {
        let s = s.into();
        let lines = self
            .fonts
            .get(font)
            .map_or(1, |f| f.font.wrap(&s, r.w as f32).len()) as f32;
        let h = self.fonts.height(font) * lines;
        let y = r.y + ((r.h as f32 - h) / 2.0).round() as i32;
        self.text(s, font, color, shadow, r.x, y, Align::Center, Some(r.w));
    }

    /// Подпись со сдвигом слева (`textoffset = dx,-1`): по высоте — середина контрола.
    #[allow(clippy::too_many_arguments)]
    pub fn left(
        &mut self,
        s: impl Into<String>,
        font: &str,
        color: Color,
        shadow: Option<Color>,
        r: IRect,
        dx: i32,
    ) {
        let y = r.y + ((r.h as f32 - self.fonts.height(font)) / 2.0).round() as i32;
        self.text(s, font, color, shadow, r.x + dx, y, Align::Left, None);
    }

    /// Активная область; подсказка — если курсор на ней.
    pub fn hit(&mut self, r: IRect, act: Option<A>, tip: impl FnOnce() -> Tip) {
        if self.hover(r) {
            self.tip = Some(tip());
        }
        self.hits.push(Hit {
            rect: r.offset(self.origin.0, self.origin.1),
            act,
        });
    }

    /// Кнопка-полоса из `frames` кадров `w × h`: 0 N, 1 R (наведение), 2 S (нажата), 3 D (недоступна).
    #[allow(clippy::too_many_arguments)]
    pub fn button(
        &mut self,
        name: &str,
        r: IRect,
        frames: i32,
        on: bool,
        enabled: bool,
        act: A,
        tip: impl FnOnce() -> Tip,
    ) {
        let f = self.frame_of(r, frames, on, enabled);
        self.part(name, IRect::new(f * r.w, 0, r.w, r.h), r.x, r.y);
        self.hit(r, enabled.then_some(act), tip);
    }

    pub fn frame_of(&self, r: IRect, frames: i32, on: bool, enabled: bool) -> i32 {
        let f = if !enabled {
            3
        } else if on || (self.hover(r) && self.down) {
            2
        } else if self.hover(r) {
            1
        } else {
            0
        };
        if f < frames { f } else { 0 }
    }
}

/// Верхняя область под точкой: последняя нарисованная.
pub fn hit_at<A>(hits: &[Hit<A>], v: Vec2) -> Option<&Hit<A>> {
    hits.iter().rev().find(|h| h.rect.contains(v.x, v.y))
}

/// Окно панели с корнем-холстом `marker`.
pub fn spawn_panel<M: Component>(
    commands: &mut Commands,
    kind: WinKind,
    rect: IRect,
    z: f32,
    marker: M,
) -> Entity {
    commands
        .spawn((
            UiWindow {
                kind,
                rect,
                close: None,
            },
            Surface::default(),
            marker,
            Transform::from_translation(
                virtual_to_world(Vec2::new(rect.x as f32, rect.y as f32)).extend(z),
            ),
            Visibility::Hidden,
        ))
        .id()
}

// ---------------------------------------------------------------------------------------------
// плагин
// ---------------------------------------------------------------------------------------------

/// Системы, рисующие панели оригинала: до подсказки и раскладки текста.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct OrigDraw;

pub struct OrigPlugin;

impl Plugin for OrigPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TipOut>()
            .init_resource::<OrigTexts>()
            .add_systems(PreStartup, start)
            .configure_sets(
                Update,
                OrigDraw
                    .after(super::map::hover_province)
                    .before(layout_bitmap_text),
            )
            .add_systems(
                Update,
                (
                    load_texts,
                    show_tip.after(OrigDraw).before(layout_bitmap_text),
                ),
            );
    }
}

fn start(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(OrigArt {
        assets: assets.clone(),
        cache: Mutex::default(),
    });
    commands.insert_resource(TextsPending(assets.load("data/orig_texts.json")));
    commands.spawn((
        TipRoot,
        At(Place::BottomLeft),
        Surface::default(),
        Transform::from_translation(virtual_to_world(Vec2::ZERO).extend(Z_TOOLTIP + 2.0)),
        Visibility::Inherited,
    ));
}

fn load_texts(
    mut commands: Commands,
    pending: Option<Res<TextsPending>>,
    assets: Res<AssetServer>,
    raw: Res<Assets<RawBytes>>,
    mut texts: ResMut<OrigTexts>,
) {
    let Some(p) = pending else { return };
    if let Some(LoadState::Failed(e)) = assets.get_load_state(&p.0) {
        error!("строки оригинала не загрузились: {e}");
        commands.remove_resource::<TextsPending>();
        return;
    }
    let Some(bytes) = raw.get(&p.0) else { return };
    match OrigTexts::parse(&bytes.0) {
        Ok(t) => {
            info!("строки оригинала: {}", t.0.len());
            *texts = t;
        }
        Err(e) => error!("{e}"),
    }
    commands.remove_resource::<TextsPending>();
}

fn show_tip(
    mut commands: Commands,
    art: Res<OrigArt>,
    fonts: Option<Res<Fonts>>,
    _data: Option<Res<GameData>>,
    pointer: Res<UiPointer>,
    mut out: ResMut<TipOut>,
    root: Single<(Entity, &mut Surface, &mut At), With<TipRoot>>,
) {
    let tip = out.bypass_change_detection().0.take();
    let (e, mut surface, mut at) = root.into_inner();
    let Some(fonts) = fonts else { return };
    let mut c: Canvas<()> = Canvas::new(&art, &fonts, (0, 0), None, false);
    if let Some(t) = tip.filter(|t| !t.is_empty()) {
        // подсказка — на доске той панели, над которой курсор
        if let Some(p) = pointer.place {
            at.set_if_neq(At(p));
        }
        draw_tip(&mut c, &t);
    }
    c.finish(&mut commands, e, &mut surface);
}

fn draw_tip(c: &mut Canvas<()>, t: &Tip) {
    let fonts = c.fonts;
    let tx = t.icon.as_ref().map_or(10, |(_, r)| r.w + 14);
    let tw = TIP_W as i32 - tx - 10;
    let (th, bh) = (
        fonts.height("tooltips") as i32,
        fonts.height("roll_descr") as i32,
    );
    let rows = |s: &str| {
        fonts
            .get("roll_descr")
            .map_or(1, |f| f.font.wrap(s, tw as f32).len()) as i32
    };
    let body: i32 = t.lines.iter().map(|(l, _)| rows(l) * bh).sum();
    let icon_h = t.icon.as_ref().map_or(0, |(_, r)| r.h + 10);
    let h = (th + 3 + body + 12).max(icon_h);
    let top = if t.top {
        TIP_TOP as i32
    } else {
        TIP_BOTTOM as i32 - h
    };
    let x = TIP_X as i32;
    c.slice("tile/tooltip", IRect::new(x, top, TIP_W as i32, h));
    if let Some((name, r)) = &t.icon {
        c.part(name, *r, x + 6, top + 5);
    }
    let shadow = Some(BLACK);
    c.text(
        t.title.clone(),
        "tooltips",
        WHITE,
        shadow,
        x + tx,
        top + 6,
        Align::Left,
        Some(tw),
    );
    let mut y = top + 6 + th + 3;
    for (l, bad) in &t.lines {
        let color = if *bad {
            rgb(226, 100, 100)
        } else {
            rgb(226, 226, 226)
        };
        c.text(
            l.clone(),
            "roll_descr",
            color,
            shadow,
            x + tx,
            y,
            Align::Left,
            Some(tw),
        );
        y += rows(l) * bh;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expand_tags_choices_and_markup() {
        let f = |t: &str, c: &str| (t == "K").then(|| format!("[{c}]"));
        assert_eq!(
            expand("{a|<K:gen>} — %1слово% <X> &Да", 1, f),
            "[gen] — слово <X> Да"
        );
        assert_eq!(expand("{a|b}", 0, f), "a");
        assert_eq!(plain("50%"), "50%");
    }

    #[test]
    fn shipped_texts_have_panel_strings() {
        let p = concat!(env!("CARGO_MANIFEST_DIR"), "/web/assets/data/orig_texts.json");
        let t = OrigTexts::parse(&std::fs::read(p).unwrap()).unwrap();
        for k in [
            "castle_world_view;buy_army_caption",
            "ui_help;worldviewbottom_rr_d",
            "conv_normal;greet",
            "conv_weak;greet",
            "relations;rel10",
            "ai decline normal;default/no_reason",
        ] {
            assert!(!t.all(k).is_empty(), "{k}");
        }
        assert_eq!(t.tip("worldviewbottom_rr").title, "Настроения.");
    }
}
